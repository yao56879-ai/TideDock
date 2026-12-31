//! Windows Shell integration. COM pointers stay in their originating apartment.
use crate::store;
use anyhow::{Result, ensure};
use std::{
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows::{
    Win32::{
        Foundation::{E_FAIL, SIZE},
        System::Com::*,
        UI::Shell::*,
    },
    core::{GUID, Interface, PCWSTR, PWSTR, VARIANT},
};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};

pub struct Apartment;
impl Apartment {
    pub fn new() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

// Shell allocates the returned strings with the COM task allocator.
fn take(ptr: PWSTR) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe {
        let s = String::from_utf16_lossy(ptr.as_wide());
        CoTaskMemFree(Some(ptr.0.cast()));
        s
    }
}

fn folder(id: &GUID) -> Result<PathBuf> {
    Ok(take(unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)? }).into())
}
#[derive(Clone)]
pub struct Folders {
    pub desktop: PathBuf,
    pub public: PathBuf,
    pub pins: PathBuf,
}
impl Folders {
    pub fn read() -> Result<Self> {
        Ok(Self {
            desktop: folder(&FOLDERID_Desktop)?,
            public: folder(&FOLDERID_PublicDesktop)?,
            pins: folder(&FOLDERID_RoamingAppData)?
                .join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"),
        })
    }
}

fn grid() -> Result<IFolderView2> {
    unsafe {
        let shell: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        let mut handle = 0;
        let desktop = shell.FindWindowSW(
            &VARIANT::from(0i32),
            &VARIANT::default(),
            SWC_DESKTOP,
            &mut handle,
            SWFO_NEEDDISPATCH,
        )?;
        let services: IServiceProvider = desktop.cast()?;
        let browser: IShellBrowser = services.QueryService(&SID_STopLevelBrowser)?;
        Ok(browser.QueryActiveShellView()?.cast()?)
    }
}
pub fn hidden() -> Result<bool> {
    Ok(unsafe { grid()?.GetCurrentFolderFlags()? } & (FWF_NOICONS.0 as u32) != 0)
}
fn visibility(dir: &Path, hide: bool) -> Result<()> {
    let flags = FWF_NOICONS.0 as u32;
    let view = grid()?;
    let marker = dir.join("icons.state");
    if hide {
        store::save(&marker, b"restore-visible", None)?;
    }
    unsafe {
        view.SetCurrentFolderFlags(flags, if hide { flags } else { 0 })?;
        ensure!(
            (view.GetCurrentFolderFlags()? & flags != 0) == hide,
            "桌面图标未成功切换"
        );
    }
    if !hide {
        store::save(&marker, b"restored", None)?
    }
    Ok(())
}
pub fn toggle(dir: &Path) -> Result<()> {
    visibility(dir, !hidden()?)
}
pub fn hide_icons(dir: &Path) -> Result<()> {
    if !hidden()? {
        visibility(dir, true)?
    }
    Ok(())
}
pub fn restore_icons(dir: &Path) -> Result<()> {
    let marker = dir.join("icons.state");
    if marker.is_file() && std::fs::read_to_string(&marker)?.trim() == "restore-visible" {
        if hidden()? {
            visibility(dir, false)?
        } else {
            store::save(&marker, b"restored", None)?
        }
    }
    Ok(())
}

struct Display {
    device: Vec<u16>,
    primary: bool,
    current: PathBuf,
}
fn displays() -> Result<(IDesktopWallpaper, Vec<Display>)> {
    let mut displays = Vec::new();
    unsafe {
        let shell: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        for index in 0..shell.GetMonitorDevicePathCount()? {
            let device = store::wide(take(shell.GetMonitorDevicePathAt(index)?));
            let id = PCWSTR(device.as_ptr());
            let r = match shell.GetMonitorRECT(id) {
                Err(e) if e.code() == E_FAIL => continue,
                other => other?,
            };
            if r.right <= r.left || r.bottom <= r.top {
                continue;
            }
            let current = take(shell.GetWallpaper(id)?).into();
            displays.push(Display {
                device,
                primary: r.left == 0 && r.top == 0,
                current,
            });
        }
        Ok((shell, displays))
    }
}
pub fn current_paper() -> Result<Option<PathBuf>> {
    Ok(displays()?
        .1
        .into_iter()
        .find(|d| d.primary)
        .map(|d| d.current))
}
fn set_wallpaper(shell: &IDesktopWallpaper, d: &Display, path: &Path) -> Result<()> {
    let id = PCWSTR(d.device.as_ptr());
    unsafe {
        shell.SetWallpaper(id, PCWSTR(store::wide(path).as_ptr()))?;
        let actual = take(shell.GetWallpaper(id)?);
        ensure!(
            actual.eq_ignore_ascii_case(&path.to_string_lossy()),
            "Windows 未切换壁纸"
        );
    }
    Ok(())
}
pub fn apply_papers(pair: &[PathBuf; 2], monitors: usize) -> Result<()> {
    ensure!(pair.iter().all(|p| p.is_file()), "海岸壁纸文件不完整");
    let (shell, displays) = displays()?;
    ensure!(
        !displays.is_empty() && displays.len() >= monitors,
        "等待显示器就绪"
    );
    let mut changed = Vec::<&Display>::new();
    for d in &displays {
        let path = &pair[usize::from(!d.primary)];
        if path
            .to_string_lossy()
            .eq_ignore_ascii_case(&d.current.to_string_lossy())
        {
            continue;
        }
        if let Err(err) = set_wallpaper(&shell, d, path) {
            for prev in changed {
                if prev.current.is_file() {
                    let _ = set_wallpaper(&shell, prev, &prev.current);
                }
            }
            return Err(err);
        }
        changed.push(d);
    }
    Ok(())
}

pub fn apps() -> Result<Vec<(String, String)>> {
    let mut items = Vec::new();
    unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let list: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut next = [None];
            list.Next(&mut next, None)?;
            let Some(item) = next[0].take() else { break };
            let Ok(name) = item.GetDisplayName(SIGDN_NORMALDISPLAY) else {
                continue;
            };
            let name = take(name);
            let Ok(id) = item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING) else {
                continue;
            };
            let id = take(id);
            if !id.is_empty() && !name.trim().is_empty() {
                items.push((id, name))
            }
        }
    }
    Ok(items)
}
pub struct Shortcut {
    pub target: String,
    pub icon: String,
    pub has_args: bool,
}
pub fn shortcut(path: &str) -> Result<Shortcut> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let file: IPersistFile = link.cast()?;
        file.Load(PCWSTR(store::wide(path).as_ptr()), STGM_READ)?;
        let mut buf = [0u16; 2048];
        link.GetPath(&mut buf, null_mut(), 0)?;
        let target = store::string(&buf);
        buf[0] = 0;
        let has_args = link.GetArguments(&mut buf).is_err() || buf[0] != 0;
        buf[0] = 0;
        let icon = if link.GetIconLocation(&mut buf, &mut 0).is_ok() {
            store::string(&buf)
        } else {
            String::new()
        };
        Ok(Shortcut {
            target,
            icon,
            has_args,
        })
    }
}
pub fn shell_bitmap(path: &str) -> Result<windows::Win32::Graphics::Gdi::HBITMAP> {
    unsafe {
        let image: IShellItemImageFactory =
            SHCreateItemFromParsingName(PCWSTR(store::wide(path).as_ptr()), None)?;
        Ok(image.GetImage(
            SIZE { cx: 160, cy: 160 },
            SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK,
        )?)
    }
}
// The AppsFolder identity is not necessarily a filesystem path. Resolve and
// verify the Shell item, then invoke its default verb (including packaged apps).
fn registered_app(id: &str) -> Result<IShellItem> {
    let location = store::wide(format!(r"shell:AppsFolder\{id}"));
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(location.as_ptr()), None)?;
        let identity = take(item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING)?);
        ensure!(
            identity.eq_ignore_ascii_case(id),
            "Windows 应用入口已改变，请重新选择。"
        );
        Ok(item)
    }
}
fn launch_app(id: &str) -> Result<()> {
    use windows_sys::Win32::UI::Shell::{SHELLEXECUTEINFOW, ShellExecuteExW};
    let item = registered_app(id)?;
    unsafe {
        let pidl = SHGetIDListFromObject(&item)?;
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as _,
            fMask: SEE_MASK_INVOKEIDLIST,
            lpIDList: pidl.cast(),
            nShow: SW_SHOWNORMAL,
            ..std::mem::zeroed()
        };
        let ok = ShellExecuteExW(&mut info);
        CoTaskMemFree(Some(pidl.cast()));
        ensure!(ok != 0, "无法启动此 Windows 应用，请检查是否仍已安装。");
    }
    Ok(())
}
pub fn launch(path: &Path) -> Result<()> {
    if let Some(id) = path
        .to_str()
        .and_then(|s| s.strip_prefix(r"shell:AppsFolder\"))
    {
        return launch_app(id);
    }
    let result = unsafe {
        ShellExecuteW(
            null_mut() as HWND,
            std::ptr::null(),
            store::wide(path).as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    ensure!(result as isize > 32, "未能打开该项目，请确认它仍在原处。");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "reads the interactive Windows desktop"]
    fn live_desktop() -> Result<()> {
        let _com = Apartment::new()?;
        let f = Folders::read()?;
        let entry = shortcut(&f.desktop.join("潮汐 Dock.lnk").to_string_lossy())?;
        assert!(entry.target.ends_with("TideDock.exe"));
        assert!(!entry.has_args);
        let (_, all) = displays()?;
        println!("active displays={} hidden={}", all.len(), hidden()?);
        assert!(all.iter().any(|d| d.primary));
        for d in all {
            println!(
                "wallpaper primary={} file={:?}",
                d.primary,
                d.current.file_name()
            );
        }
        let list = apps()?;
        println!("Windows apps found={}", list.len());
        assert!(list.len() > 10);
        let mut resolved = 0;
        for (id, _) in &list {
            if let Ok(item) = registered_app(id) {
                unsafe {
                    let pidl = SHGetIDListFromObject(&item)?;
                    ensure!(!pidl.is_null(), "Windows 返回空的应用入口");
                    CoTaskMemFree(Some(pidl.cast()));
                }
                resolved += 1;
            }
        }
        println!(
            "Resolved {resolved}/{} application IDs without launching them",
            list.len()
        );
        assert_eq!(resolved, list.len());
        let app = list
            .iter()
            .find(|(id, _)| id.contains('!'))
            .expect("packaged app");
        let bmp = shell_bitmap(&format!(r"shell:AppsFolder\{}", app.0))?;
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::DeleteObject(bmp);
        }
        Ok(())
    }
}
