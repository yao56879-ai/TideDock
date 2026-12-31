#![windows_subsystem = "windows"]
mod catalog;
mod clock;
mod coast;
mod colors;
mod desktop;
mod dialog;
mod editor;
mod geometry;
mod graphics;
mod icon;
mod instance;
mod lens;
mod menu;
mod panel;
mod runtime;
mod shelf;
mod store;
mod theme;
#[cfg(test)]
mod visual;
mod weather;
mod win;
use anyhow::{Context, Result};
use instance::{Command, Instance};
use std::path::Path;

fn restore(dir: &Path) -> Result<()> {
    let icons = desktop::restore_icons(dir);
    let colors = colors::ShellColors::new(dir).restore(true);
    icons.context("桌面图标未能还原，请在桌面右键选择「查看 → 显示桌面图标」。")?;
    colors.context("配色未能还原，可再次运行退出脚本。")
}
fn run() -> Result<()> {
    let cmd = if std::env::args_os().any(|a| a == "--exit") {
        Command::Quit
    } else if std::env::args_os().any(|a| a == "--toggle-colors") {
        Command::Toggle
    } else {
        Command::Show
    };
    let Some(signal) = Instance::claim(cmd)? else {
        return Ok(());
    };
    let exe = std::env::current_exe()?;
    let dir = exe.parent().context("未找到潮汐目录")?;
    let _com = desktop::Apartment::new()?;
    match cmd {
        Command::Quit => restore(dir),
        Command::Toggle => colors::ShellColors::new(dir).set(colors::inverse()?, true),
        Command::Show => {
            let _graphics = graphics::Engine::start()?;
            win::register()?;
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                runtime::run(dir, &signal)
            }));
            let recovered = restore(dir);
            result.map_err(|_| anyhow::anyhow!("侧栏异常中止，已尝试还原桌面。"))??;
            recovered
        }
    }
}
fn main() {
    if let Err(e) = run() {
        win::warning(&format!("潮汐 Dock 无法完成操作。\n{e:#}"))
    }
}
