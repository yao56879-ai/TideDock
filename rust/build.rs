use std::{env, path::PathBuf, process::Command};

fn main() {
    // The .rc has no preprocessor directives. Reuse this build tool to feed it
    // verbatim to windres, so a second C compiler / SDK isn't necessary.
    if env::args_os().len() > 1 {
        print!("{}", include_str!("assets/tide.rc"));
        return;
    }
    println!("cargo:rerun-if-changed=assets");
    let object = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("tide.o");
    let status = Command::new("windres")
        .args(["--codepage=65001", "--target=pe-x86-64"])
        .arg(format!(
            "--preprocessor={}",
            env::current_exe().unwrap().display()
        ))
        .args(["-J", "rc", "-O", "coff", "-i", "assets/tide.rc", "-o"])
        .arg(&object)
        .status()
        .expect("需要 MinGW 的 windres");
    assert!(status.success(), "无法编译 Windows 图标资源");
    println!("cargo:rustc-link-arg-bin=TideDock={}", object.display());
}
