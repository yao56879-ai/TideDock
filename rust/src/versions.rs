//! An optional, separate version switcher. It never writes user settings.
#![windows_subsystem = "windows"]
use anyhow::{Context, Result, ensure};
use std::{env, fs, io, path::Path, process::Command, ptr::null, thread, time::Duration};
use windows_sys::{
    Win32::{
        Foundation::*,
        Storage::FileSystem::{MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW},
        System::Threading::*,
        UI::WindowsAndMessaging::*,
    },
    core::w,
};

fn prompt(s: &str, flags: u32) -> i32 {
    let message: Vec<_> = s.encode_utf16().chain([0]).collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            message.as_ptr(),
            w!("潮汐 Dock · 切换版本"),
            flags | MB_SETFOREGROUND,
        )
    }
}
fn stop_if_running(exe: &Path) -> Result<bool> {
    unsafe {
        let h = FindWindowW(null(), w!("潮汐 Dock 1"));
        if h.is_null() {
            return Ok(false);
        }
        ensure!(
            FindWindowW(null(), w!("潮汐 Dock · 管理图标")).is_null()
                && FindWindowW(null(), w!("潮汐 · 天气城市")).is_null(),
            "请先保存修改并关闭潮汐设置窗口。"
        );
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        let process = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid,
        );
        ensure!(!process.is_null(), "无法检查当前潮汐进程。");
        let result = (|| -> Result<bool> {
            let mut path = vec![0u16; 32768];
            let mut size = path.len() as u32;
            ensure!(
                QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut size) != 0,
                "无法获取程序路径。"
            );
            let active = String::from_utf16(&path[..size as usize])?;
            ensure!(
                fs::canonicalize(active)? == fs::canonicalize(exe)?,
                "正在运行其他位置的潮汐，请先退出该版本。"
            );
            // Let the running version restore its own Shell state.
            Command::new(exe).arg("--exit").spawn()?;
            ensure!(
                WaitForSingleObject(process, 12000) == WAIT_OBJECT_0,
                "潮汐仍在运行，未替换程序。"
            );
            Ok(true)
        })();
        CloseHandle(process);
        result
    }
}
fn install(exe: &Path, data: &[u8]) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let staged = exe.with_extension("next");
    fs::write(&staged, data)?;
    ensure!(fs::read(&staged)? == data, "校验失败，原程序未改动。");
    if unsafe {
        MoveFileExW(
            wide(&staged).as_ptr(),
            wide(exe).as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    } == 0
    {
        return Err(io::Error::last_os_error().into());
    }
    Ok(())
}
fn run() -> Result<()> {
    let tool = env::current_exe()?;
    let dir = tool.parent().context("请将工具放在 Dock 文件夹中。")?;
    let exe = dir.join("TideDock.exe");
    let old = fs::read(dir.join("版本/3.6.1.bin"))?;
    let rust = fs::read(dir.join("版本/4.0.0.bin"))?;
    let current = fs::read(&exe)?;
    let (label, next, flag) = if current == old {
        ("Rust 4.0", &rust, "--rust")
    } else if current == rust {
        ("经典版 3.6.1", &old, "--classic")
    } else {
        anyhow::bail!("当前程序已经更新，为保留你的新版，本次未切换。")
    };
    ensure!(
        next.starts_with(b"MZ") && next.len() > 100000,
        "备份文件不完整。"
    );
    match env::args_os().nth(1) {
        None => {
            if prompt(
                &format!(
                    "切换到{label}？\n\n图标和天气设置将保留。正在运行的潮汐会正常退出，再打开所选版本。"
                ),
                MB_YESNO | MB_ICONQUESTION,
            ) != IDYES
            {
                return Ok(());
            }
        }
        Some(s) if s != flag => return Ok(()),
        _ => (),
    }
    let restart = stop_if_running(&exe)?;
    if let Err(e) = install(&exe, next) {
        if restart {
            Command::new(&exe).spawn()?;
        }
        return Err(e);
    }
    if restart {
        let mut child = Command::new(&exe).spawn()?;
        for _ in 0..80 {
            let mut pid = 0;
            unsafe {
                GetWindowThreadProcessId(FindWindowW(null(), w!("潮汐 Dock 1")), &mut pid);
            }
            if pid == child.id() {
                return Ok(());
            }
            if child.try_wait()?.is_some() {
                install(&exe, &current)?;
                Command::new(&exe).spawn()?;
                anyhow::bail!("新版未能启动，已切回之前的程序。")
            }
            thread::sleep(Duration::from_millis(100));
        }
        anyhow::bail!("程序已经替换，暂未检测到侧栏，请检查潮汐窗口。")
    }
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        prompt(&format!("{error:#}"), MB_OK | MB_ICONWARNING);
        std::process::exit(1)
    }
}
