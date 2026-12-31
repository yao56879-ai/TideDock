//! Thin Win32 boundary. Window callbacks never borrow the app model: synchronous
//! notifications queue a message for the single owning event loop.
use crate::{
    geometry::{Rect, Screen},
    graphics::Bitmap,
    store::{string, wide},
};
use anyhow::{Result, ensure};
use std::{
    collections::HashMap,
    io,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::{LibraryLoader::GetModuleHandleW, Threading::*},
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use windows_sys::core::w;

pub const CLOSE: u32 = WM_APP + 1;
pub const COMMAND: u32 = WM_APP + 2;
pub const DROP: u32 = WM_APP + 3;
pub const DISPLAY: u32 = WM_APP + 4;
pub const SHUTDOWN: u32 = WM_APP + 5;
const CLASS: *const u16 = w!("TideDock.Native.4");

pub fn cursor() -> POINT {
    unsafe {
        let mut p = zeroed();
        GetCursorPos(&mut p);
        p
    }
}
pub fn foreground() -> HWND {
    unsafe { GetForegroundWindow() }
}
pub fn can_switch(h: HWND) -> bool {
    unsafe { !h.is_null() && IsWindowVisible(h) != 0 }
}
pub fn switch(h: HWND) {
    if can_switch(h) {
        unsafe {
            if IsIconic(h) != 0 {
                ShowWindowAsync(h, SW_RESTORE);
            }
            SetForegroundWindow(h);
        }
    }
}
pub fn down(key: u16) -> bool {
    unsafe { GetAsyncKeyState(key as i32) < 0 }
}
pub fn warning(msg: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(msg).as_ptr(),
            w!("潮汐 Dock"),
            MB_OK | MB_ICONWARNING | MB_SETFOREGROUND,
        );
    }
}
pub fn displays() -> Vec<Screen> {
    unsafe extern "system" fn monitor(h: HMONITOR, _: HDC, _: *mut RECT, param: LPARAM) -> i32 {
        unsafe {
            let out = &mut *(param as *mut Vec<Screen>);
            let mut info: MONITORINFO = zeroed();
            info.cbSize = size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(h, &mut info) != 0 {
                let mut dpi = 96;
                if GetDpiForMonitor(h, MDT_EFFECTIVE_DPI, &mut dpi, &mut 0) < 0 {
                    dpi = 96
                }
                let work: Rect = info.rcWork.into();
                if work.w > 0 && work.h > 0 {
                    out.push(Screen {
                        work,
                        bounds: info.rcMonitor.into(),
                        dpi,
                        primary: info.dwFlags & 1 != 0,
                    });
                }
            }
            1
        }
    }
    let mut screens: Vec<Screen> = Vec::new();
    unsafe {
        EnumDisplayMonitors(null_mut(), null(), Some(monitor), &raw mut screens as isize);
    }
    screens.sort_by_key(|s| (!s.primary, s.bounds.x, s.bounds.y));
    screens
}
fn class(hwnd: HWND) -> String {
    let mut name = [0u16; 128];
    unsafe {
        GetClassNameW(hwnd, name.as_mut_ptr(), name.len() as _);
    }
    string(&name)
}
fn system(name: &str) -> bool {
    matches!(
        name,
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    )
}
fn bounds(h: HWND) -> Option<Rect> {
    let mut r: RECT = unsafe { zeroed() };
    (unsafe { GetWindowRect(h, &mut r) } != 0).then(|| r.into())
}
pub fn obstruction(screen: Screen) -> (bool, bool) {
    let h = foreground();
    let Some(r) = bounds(h) else {
        return (false, false);
    };
    let name = class(h);
    if system(&name) || name == "Windows.UI.Core.CoreWindow" || name == "TideDock.Native.4" {
        return (false, false);
    }
    let max = unsafe { IsZoomed(h) != 0 };
    let b = screen.bounds;
    (
        !max && r.covers(b),
        max && r.contains(POINT {
            x: b.right() - 80,
            y: b.center_y(),
        }),
    )
}
fn cloaked(h: HWND) -> bool {
    let mut v = 0i32;
    unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, (&raw mut v).cast(), 4) == 0 && v != 0 }
}
fn process_name(pid: u32) -> String {
    unsafe {
        let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if proc.is_null() {
            return String::new();
        }
        let mut path = [0u16; 2048];
        let mut len = path.len() as u32;
        let ok = QueryFullProcessImageNameW(proc, 0, path.as_mut_ptr(), &mut len);
        CloseHandle(proc);
        if ok == 0 {
            return String::new();
        }
        std::path::Path::new(&string(&path))
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
    }
}
#[derive(Default)]
pub struct Windows {
    pub covers: Vec<Rect>,
    pub apps: HashMap<String, isize>,
}
impl Windows {
    pub fn inspect(with_apps: bool) -> Self {
        struct Snapshot {
            result: Windows,
            names: HashMap<u32, String>,
            with_apps: bool,
        }
        unsafe extern "system" fn visit(h: HWND, ctx: LPARAM) -> i32 {
            unsafe {
                if IsWindowVisible(h) == 0 {
                    return 1;
                }
                let style = GetWindowLongW(h, GWL_EXSTYLE) as u32;
                let name = class(h);
                if system(&name)
                    || matches!(name.as_str(), "tooltips_class32" | "#32768" | "SysShadow")
                    || cloaked(h)
                {
                    return 1;
                }
                let snap = &mut *(ctx as *mut Snapshot);
                let overlay = WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TOOLWINDOW;
                let passive = style & overlay == overlay || name == "Windows.UI.Core.CoreWindow";
                if style & WS_EX_TRANSPARENT == 0
                    && (!passive || h == GetForegroundWindow())
                    && IsIconic(h) == 0
                    && let Some(r) = bounds(h)
                {
                    snap.result.covers.push(r);
                }
                if snap.with_apps
                    && style & WS_EX_TOOLWINDOW == 0
                    && GetWindow(h, GW_OWNER).is_null()
                {
                    let mut pid = 0;
                    GetWindowThreadProcessId(h, &mut pid);
                    let app = snap.names.entry(pid).or_insert_with(|| process_name(pid));
                    if !app.is_empty() && (app != "explorer" || name == "CabinetWClass") {
                        snap.result.apps.entry(app.clone()).or_insert(h as isize);
                    }
                }
                1
            }
        }
        let mut data = Snapshot {
            result: Self::default(),
            names: HashMap::new(),
            with_apps,
        };
        unsafe {
            EnumWindows(Some(visit), &raw mut data as isize);
        }
        data.result
    }
}

unsafe extern "system" fn window_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let send = |m| {
            PostMessageW(h, m, wp, lp);
            0
        };
        match msg {
            WM_CLOSE => send(CLOSE),
            WM_QUERYENDSESSION => 1,
            WM_ENDSESSION if wp != 0 => send(SHUTDOWN),
            WM_COMMAND => send(COMMAND),
            WM_DROPFILES => send(DROP),
            WM_DISPLAYCHANGE | WM_DPICHANGED => send(DISPLAY),
            WM_MOUSEACTIVATE if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE != 0 => {
                MA_NOACTIVATE as isize
            }
            WM_ERASEBKGND => 1,
            WM_PAINT if GetWindowLongPtrW(h, GWLP_USERDATA) != 0 => {
                let mut ps: PAINTSTRUCT = zeroed();
                let dc = BeginPaint(h, &mut ps);
                let src = GetWindowLongPtrW(h, GWLP_USERDATA) as HDC;
                let r = ps.rcPaint;
                BitBlt(
                    dc,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    src,
                    r.left,
                    r.top,
                    SRCCOPY,
                );
                EndPaint(h, &ps);
                0
            }
            _ => DefWindowProcW(h, msg, wp, lp),
        }
    }
}
pub fn register() -> Result<()> {
    unsafe {
        let module = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            style: CS_DBLCLKS,
            hInstance: module,
            lpszClassName: CLASS,
            lpfnWndProc: Some(window_proc),
            hIcon: LoadIconW(module, 1usize as _),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..zeroed()
        };
        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(io::Error::last_os_error().into());
        }
    }
    Ok(())
}
pub struct Window(pub HWND);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            SetWindowLongPtrW(self.0, GWLP_USERDATA, 0);
            DestroyWindow(self.0);
        }
    }
}
impl Window {
    pub fn new(title: &str, r: Rect, style: u32, ex: u32) -> Result<Self> {
        let h = unsafe {
            CreateWindowExW(
                ex,
                CLASS,
                wide(title).as_ptr(),
                style,
                r.x,
                r.y,
                r.w,
                r.h,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        if h.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        Ok(Self(h))
    }
    pub fn active(&self) {
        unsafe {
            SetWindowPos(
                self.0,
                null_mut(),
                0,
                0,
                0,
                0,
                SWP_SHOWWINDOW | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
            );
            SetForegroundWindow(self.0);
            SetFocus(self.0);
        }
    }
    pub fn hide(&self) {
        unsafe {
            ShowWindow(self.0, SW_HIDE);
        }
    }
    pub fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.0) != 0 }
    }
    pub fn show(&self, top: bool) {
        unsafe {
            SetWindowPos(
                self.0,
                if top { HWND_TOPMOST } else { HWND_TOP },
                0,
                0,
                0,
                0,
                SWP_SHOWWINDOW | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
    pub fn capture(&self) {
        unsafe {
            SetCapture(self.0);
        }
    }
    pub fn release(&self) {
        unsafe {
            if GetCapture() == self.0 {
                ReleaseCapture();
            }
        }
    }
}
pub struct Layer {
    pub window: Window,
    pub buf: Bitmap,
    pub rect: Rect,
}
impl Layer {
    pub fn new(name: &str, rect: Rect, top: bool, passive: bool, through: bool) -> Result<Self> {
        ensure!(rect.w > 0 && rect.h > 0, "窗口大小不可用");
        let mut ex = WS_EX_TOOLWINDOW | WS_EX_LAYERED;
        if top {
            ex |= WS_EX_TOPMOST
        }
        if passive {
            ex |= WS_EX_NOACTIVATE
        }
        if through {
            ex |= WS_EX_TRANSPARENT
        }
        let window = Window::new(name, rect, WS_POPUP, ex)?;
        Ok(Self {
            window,
            rect,
            buf: Bitmap::new(rect.w, rect.h)?,
        })
    }
    pub fn update(&self) -> Result<()> {
        self.buf.present(self.window.0, self.rect.x, self.rect.y)
    }
}
