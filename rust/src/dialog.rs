use crate::{
    catalog::{Catalog, Link},
    editor::{self, CITY, Cities, Editor, LEFT, RIGHT},
    geometry::{Rect, Screen},
    graphics::Bitmap,
    icon,
    panel::{self, Hit},
    store::{string, wide},
    weather::City,
    win::{self, Window},
};
use anyhow::{Result, ensure};
use std::{
    ffi::OsString,
    io,
    mem::{size_of, zeroed},
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{
            Controls::{Dialogs::*, EM_SETCUEBANNER, EM_SETLIMITTEXT, EM_SETSEL},
            HiDpi::AdjustWindowRectExForDpi,
            Input::KeyboardAndMouse::*,
            Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

pub enum Response {
    Keep,
    Pass,
    Cancel,
    Save(Vec<Link>, usize),
    City(City),
}
enum Model {
    Editor(Editor),
    City(Cities),
}
struct Font(HFONT);
impl Drop for Font {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.0);
        }
    }
}
fn text(h: HWND) -> String {
    let mut chars = [0u16; 1024];
    unsafe { GetWindowTextW(h, chars.as_mut_ptr(), chars.len() as _) };
    string(&chars)
}
fn put(h: HWND, value: &str) {
    if text(h) != value {
        unsafe {
            SetWindowTextW(h, wide(value).as_ptr());
        }
    }
}
fn focus(h: HWND) {
    unsafe {
        SetFocus(h);
        SendMessageW(h, EM_SETSEL, 0, -1);
    }
}
fn edit(owner: HWND, id: usize, font: HFONT, r: [f32; 4], s: f32, cue: &str) -> Result<HWND> {
    let [x, y, width, height] = r;
    let px = |v: f32| (v * s).round() as i32;
    let h = unsafe {
        CreateWindowExW(
            0,
            w!("EDIT"),
            null(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
            px(x + 11.),
            px(y + 10.),
            px(width - 22.),
            px(height - 18.),
            owner,
            id as HMENU,
            null_mut(),
            null(),
        )
    };
    if h.is_null() {
        return Err(io::Error::last_os_error().into());
    }
    unsafe {
        SendMessageW(h, WM_SETFONT, font as usize, 1);
        SendMessageW(h, EM_SETLIMITTEXT, if id == 1 { 256 } else { 128 }, 0);
        SendMessageW(h, EM_SETCUEBANNER, 1, wide(cue).as_ptr() as isize);
    }
    Ok(h)
}
fn file_picker(owner: HWND, picture: bool, replace: bool) -> Result<Vec<PathBuf>> {
    let title = wide(if picture {
        "选择图标图片"
    } else if replace {
        "选择替换应用"
    } else {
        "选择应用或快捷方式"
    });
    let filter = wide(if picture {
        "图标和图片\0*.ico;*.png;*.jpg;*.jpeg\0"
    } else {
        "程序和快捷方式\0*.exe;*.lnk\0应用程序\0*.exe\0快捷方式\0*.lnk\0"
    });
    let mut buffer = vec![0u16; 65536];
    let mut flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_NODEREFERENCELINKS;
    if !replace && !picture {
        flags |= OFN_ALLOWMULTISELECT
    }
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as _,
        hwndOwner: owner,
        lpstrTitle: title.as_ptr(),
        lpstrFilter: filter.as_ptr(),
        lpstrFile: buffer.as_mut_ptr(),
        nFilterIndex: 1,
        nMaxFile: buffer.len() as _,
        Flags: flags,
        ..unsafe { zeroed() }
    };
    if unsafe { GetOpenFileNameW(&mut dialog) } == 0 {
        ensure!(
            unsafe { CommDlgExtendedError() } == 0,
            "文件选择失败，请减少一次选择的数量。"
        );
        return Ok(vec![]);
    }
    let mut parts = buffer
        .split(|&n| n == 0)
        .take_while(|s| !s.is_empty())
        .map(|c| PathBuf::from(OsString::from_wide(c)));
    let Some(first) = parts.next() else {
        return Ok(vec![]);
    };
    let paths = parts.map(|s| first.join(s)).collect::<Vec<_>>();
    Ok(if paths.is_empty() { vec![first] } else { paths })
}
fn dropped(drop: HDROP) -> Vec<PathBuf> {
    unsafe {
        let count = DragQueryFileW(drop, u32::MAX, null_mut(), 0);
        let mut files = Vec::new();
        for i in 0..count {
            let n = DragQueryFileW(drop, i, null_mut(), 0);
            let mut chars = vec![0; n as usize + 1];
            if DragQueryFileW(drop, i, chars.as_mut_ptr(), n + 1) > 0 {
                files.push(PathBuf::from(OsString::from_wide(&chars[..n as usize])));
            }
        }
        DragFinish(drop);
        files
    }
}

pub struct Dialog {
    // Drop the HWND (including its edit controls) before the backing DIB and font.
    window: Window,
    buf: Bitmap,
    _font: Font,
    name: HWND,
    query: HWND,
    scale: f32,
    model: Model,
    hot: Hit,
    pressed: Hit,
    dirty: bool,
    focused: HWND,
}
impl Dialog {
    pub fn editor(
        screen: Screen,
        catalog: &Catalog,
        pins: &[Link],
        index: Option<usize>,
        remove: bool,
        recovered: bool,
    ) -> Result<Self> {
        let draft = Editor::new(catalog, pins, index, remove, recovered);
        let mut d = Self::make(screen, Model::Editor(draft))?;
        d.sync_name();
        d.tick(catalog)?;
        d.activate();
        Ok(d)
    }
    pub fn city(screen: Screen, active: &City) -> Result<Self> {
        let d = Self::make(screen, Model::City(Cities::new(active)))?;
        d.activate();
        focus(d.query);
        Ok(d)
    }
    fn make(screen: Screen, model: Model) -> Result<Self> {
        let editor = matches!(model, Model::Editor(_));
        let (w, h, title) = if editor {
            (896., 666., "潮汐 Dock · 管理图标")
        } else {
            (431., 386., "潮汐 · 天气城市")
        };
        let area = screen.work;
        let scale = screen
            .factor()
            .min((area.w - 36) as f32 / w)
            .min((area.h - 74) as f32 / h);
        let buf = Bitmap::new((w * scale).round() as i32, (h * scale).round() as i32)?;
        let mut frame = RECT {
            left: 0,
            top: 0,
            right: buf.w,
            bottom: buf.h,
        };
        let style = WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
        unsafe {
            AdjustWindowRectExForDpi(&mut frame, style, 0, 0, screen.dpi);
        }
        let mut r: Rect = frame.into();
        r.x = area.x + (area.w - r.w) / 2;
        r.y = area.y + (area.h - r.h) / 2;
        let font = Font(unsafe {
            CreateFontW(
                -(14.5 * scale).round() as i32,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                w!("Microsoft YaHei UI"),
            )
        });
        let window = Window::new(title, r, style, 0)?;
        unsafe {
            SetWindowLongPtrW(window.0, GWLP_USERDATA, buf.dc() as isize);
        }
        let (name, query) = if editor {
            unsafe {
                DragAcceptFiles(window.0, 1);
            }
            (
                edit(window.0, 1, font.0, panel::NAME, scale, "显示名称")?,
                edit(
                    window.0,
                    2,
                    font.0,
                    panel::QUERY,
                    scale,
                    "搜索本机应用、快捷方式或系统入口",
                )?,
            )
        } else {
            (
                null_mut(),
                edit(
                    window.0,
                    2,
                    font.0,
                    panel::LOCATION,
                    scale,
                    "输入城市名或区县",
                )?,
            )
        };
        Ok(Self {
            window,
            buf,
            _font: font,
            name,
            query,
            scale,
            model,
            hot: Hit::None,
            pressed: Hit::None,
            dirty: true,
            focused: null_mut(),
        })
    }
    pub fn activate(&self) {
        self.window.show(false);
        self.window.active();
    }
    pub fn owns(&self, h: HWND) -> bool {
        self.window.0 == h || self.query == h || (!self.name.is_null() && self.name == h)
    }
    fn sync_name(&self) {
        let Model::Editor(e) = &self.model else {
            return;
        };
        let active = e.current();
        put(self.name, active.map_or("", |l| l.name.as_str()));
        unsafe {
            ShowWindow(
                self.name,
                if active.is_some() { SW_SHOWNA } else { SW_HIDE },
            );
        }
    }
    fn sync_text(&mut self) {
        let query = text(self.query);
        match &mut self.model {
            Model::Editor(e) => {
                let name = text(self.name);
                if e.current().is_some_and(|l| l.name != name) {
                    e.rename(name);
                    self.dirty = true
                }
                if e.query != query {
                    e.query = query;
                    e.filter();
                    self.dirty = true
                }
            }
            Model::City(c) => {
                if c.query != query {
                    c.query = query;
                    c.list.clear();
                    c.from = 0;
                    c.index = 0;
                    c.lookup = None;
                    c.note = "按回车搜索，再选择匹配的城市。".into();
                    self.dirty = true
                }
            }
        }
    }
    pub fn tick(&mut self, catalog: &Catalog) -> Result<()> {
        let h = unsafe { GetFocus() };
        if h != self.focused {
            self.focused = h;
            self.dirty = true
        }
        self.dirty |= match &mut self.model {
            Model::Editor(e) => e.poll(),
            Model::City(c) => c.poll(),
        };
        if !self.dirty {
            return Ok(());
        }
        {
            let g = self.buf.canvas()?;
            g.scale(self.scale);
            match &mut self.model {
                Model::Editor(e) => {
                    e.prepare(catalog)?;
                    panel::paint_editor(
                        &g,
                        e,
                        self.hot,
                        if h == self.name {
                            1
                        } else if h == self.query {
                            2
                        } else {
                            0
                        },
                    )
                }
                Model::City(c) => panel::paint_city(&g, c, self.hot, h == self.query),
            }
        }
        unsafe {
            InvalidateRect(self.window.0, null(), 0);
            UpdateWindow(self.window.0);
        }
        self.dirty = false;
        Ok(())
    }
    fn hit(&self, x: f32, y: f32) -> Hit {
        match &self.model {
            Model::Editor(e) => panel::editor_hit(e, x, y),
            Model::City(c) => panel::city_hit(c, x, y),
        }
    }
    fn scroll(&mut self, left: bool, delta: isize) {
        match &mut self.model {
            Model::Editor(e) if left => editor::scroll(&mut e.start, delta, e.pins.len(), LEFT),
            Model::Editor(e) => editor::scroll(&mut e.from, delta, e.filtered.len(), RIGHT),
            Model::City(c) => editor::scroll(&mut c.from, delta, c.list.len(), CITY),
        }
        self.dirty = true;
    }
    fn drag(&mut self, y: f32) {
        let bar = |r: [f32; 4], n: usize, rows: usize| {
            (((y - r[1]) / r[3] * n as f32 - rows as f32 / 2.).round() as usize)
                .min(n.saturating_sub(rows))
        };
        match (&mut self.model, self.pressed) {
            (Model::Editor(e), Hit::Pin(_)) => {
                let offset = ((y - 89.) / 44.).floor() as isize;
                let i = e
                    .start
                    .saturating_add_signed(offset)
                    .min(e.pins.len().saturating_sub(1));
                if i == e.index {
                    return;
                }
                e.move_to(i)
            }
            (Model::Editor(e), Hit::Track(true)) => {
                e.start = bar(panel::LTRACK, e.pins.len(), LEFT)
            }
            (Model::Editor(e), Hit::Track(false)) => {
                e.from = bar(panel::RTRACK, e.filtered.len(), RIGHT)
            }
            (Model::City(c), Hit::Track(_)) => c.from = bar(panel::CTRACK, c.list.len(), CITY),
            _ => return,
        }
        self.dirty = true
    }

    fn click(&mut self, hit: Hit, catalog: &Catalog) -> Result<Response> {
        self.dirty = true;
        if hit == Hit::Cancel {
            return Ok(Response::Cancel);
        }
        match &mut self.model {
            Model::Editor(e) => {
                match hit {
                    Hit::Pin(i) => e.select(i),
                    Hit::App(i) => e.choose(i),
                    Hit::Up => e.move_to(e.index.saturating_sub(1)),
                    Hit::Down => e.move_to(e.index + 1),
                    Hit::Remove => e.remove(),
                    Hit::Replace => {
                        e.toggle_replace();
                        if e.replacing {
                            focus(self.query)
                        }
                    }
                    Hit::Divider => {
                        if let Some(p) = e.pins.get_mut(e.index) {
                            p.divider = !p.divider
                        }
                    }
                    Hit::Clear => e.picture(None),
                    Hit::Image => {
                        if let Some(path) = file_picker(self.window.0, true, false)?.first() {
                            match icon::picture(path) {
                                Ok(pic) => e.picture(Some(pic)),
                                Err(_) => e.note("无法读取图片，请换一张", true),
                            }
                        }
                    }
                    Hit::Files => e.files(file_picker(self.window.0, false, e.replacing)?),
                    Hit::Reset => {
                        e.reset(catalog);
                        put(self.query, "");
                    }
                    Hit::Save => {
                        if let Some(i) = e.pins.iter().position(|l| l.name.trim().is_empty()) {
                            e.select(i);
                            e.note("请填写显示名称", true);
                        } else {
                            let mut pins = e.pins.clone();
                            for pin in &mut pins {
                                pin.name = pin.name.trim().into();
                            }
                            return Ok(Response::Save(pins, e.index));
                        }
                    }
                    _ => (),
                }
                self.sync_name()
            }
            Model::City(c) => match hit {
                Hit::Town(i) => c.index = i,
                Hit::Search => {
                    if c.lookup.is_none() {
                        c.search()
                    }
                }
                Hit::Use => {
                    if let Some(city) = c.list.get(c.index) {
                        return Ok(Response::City(city.clone()));
                    }
                }
                _ => (),
            },
        }
        Ok(Response::Keep)
    }
    fn key(&mut self, h: HWND, key: u16, alt: bool, catalog: &Catalog) -> Result<Response> {
        if key == VK_ESCAPE {
            return Ok(Response::Cancel);
        }
        if key == VK_TAB {
            if h == self.query {
                unsafe {
                    SetFocus(self.window.0);
                }
            } else if h != self.name
                && !self.name.is_null()
                && unsafe { IsWindowVisible(self.name) } != 0
            {
                focus(self.name)
            } else {
                focus(self.query)
            }
            return Ok(Response::Keep);
        }
        let ctrl = win::down(VK_CONTROL);
        let delta = if key == VK_UP { -1 } else { 1 };
        let input = h == self.query || h == self.name;
        let action = match &mut self.model {
            Model::Editor(e) => match key {
                VK_S if ctrl => Hit::Save,
                VK_F if ctrl => {
                    focus(self.query);
                    Hit::None
                }
                VK_F2 if e.current().is_some() => {
                    focus(self.name);
                    Hit::None
                }
                VK_UP | VK_DOWN if alt => {
                    if delta < 0 {
                        Hit::Up
                    } else {
                        Hit::Down
                    }
                }
                VK_DELETE if !input => Hit::Remove,
                VK_UP | VK_DOWN if h == self.query => {
                    if !e.filtered.is_empty() {
                        let i = e
                            .result
                            .map_or(0, |i| i.saturating_add_signed(delta))
                            .min(e.filtered.len() - 1);
                        e.result = Some(i);
                        editor::reveal(&mut e.from, i, e.filtered.len(), RIGHT)
                    }
                    Hit::None
                }
                VK_UP | VK_DOWN if !input => Hit::Pin(e.index.saturating_add_signed(delta)),
                VK_RETURN if h == self.query => Hit::App(e.result.unwrap_or(0)),
                VK_RETURN => Hit::Save,
                _ => return Ok(Response::Pass),
            },
            Model::City(c) => match key {
                VK_UP | VK_DOWN => {
                    c.index = c
                        .index
                        .saturating_add_signed(delta)
                        .min(c.list.len().saturating_sub(1));
                    editor::reveal(&mut c.from, c.index, c.list.len(), CITY);
                    Hit::None
                }
                VK_RETURN if c.list.is_empty() => Hit::Search,
                VK_RETURN => Hit::Use,
                _ => return Ok(Response::Pass),
            },
        };
        self.click(action, catalog)
    }
    pub fn event(&mut self, msg: &MSG, catalog: &Catalog) -> Result<Response> {
        let code = msg.message;
        if code == win::CLOSE {
            return Ok(Response::Cancel);
        }
        if code == win::COMMAND {
            if msg.wParam >> 16 == EN_CHANGE as usize {
                self.sync_text()
            }
            return Ok(Response::Keep);
        }
        if code == win::DROP {
            let files = dropped(msg.wParam as HDROP);
            if let Model::Editor(e) = &mut self.model {
                e.files(files);
                self.sync_name();
                self.dirty = true;
            }
            return Ok(Response::Keep);
        }
        if code == WM_KEYDOWN || code == WM_SYSKEYDOWN {
            self.sync_text();
            return self.key(
                msg.hwnd,
                msg.wParam as u16,
                code == WM_SYSKEYDOWN || win::down(VK_MENU),
                catalog,
            );
        }
        let mut p = POINT {
            x: msg.lParam as i16 as i32,
            y: (msg.lParam >> 16) as i16 as i32,
        };
        if code == WM_MOUSEWHEEL {
            unsafe {
                ScreenToClient(self.window.0, &mut p);
            }
            let delta = (msg.wParam >> 16) as i16;
            self.scroll(
                (p.x as f32) < 300. * self.scale,
                if delta > 0 { -3 } else { 3 },
            );
            return Ok(Response::Keep);
        }
        if msg.hwnd != self.window.0 {
            return Ok(Response::Pass);
        }
        let x = p.x as f32 / self.scale;
        let y = p.y as f32 / self.scale;
        match code {
            WM_MOUSEMOVE => {
                let target = self.hit(x, y);
                if self.hot != target {
                    self.hot = target;
                    self.dirty = true
                }
                self.drag(y);
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                self.sync_text();
                unsafe {
                    SetFocus(self.window.0);
                }
                self.pressed = self.hit(x, y);
                self.hot = self.pressed;
                if code == WM_LBUTTONDBLCLK && matches!(self.pressed, Hit::Town(_)) {
                    return self.click(Hit::Use, catalog);
                }
                self.window.capture();
                if matches!(self.pressed, Hit::Pin(_) | Hit::Town(_)) {
                    return self.click(self.pressed, catalog);
                }
                self.drag(y);
            }
            WM_LBUTTONUP => {
                let pressed = self.pressed;
                self.pressed = Hit::None;
                self.window.release();
                if pressed == self.hit(x, y)
                    && !matches!(
                        pressed,
                        Hit::Pin(_) | Hit::Town(_) | Hit::Track(_) | Hit::None
                    )
                {
                    return self.click(pressed, catalog);
                }
            }
            _ => return Ok(Response::Pass),
        }
        Ok(Response::Keep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        catalog::Icons,
        desktop::{Apartment, Folders},
        graphics::Engine,
    };
    use std::{
        fs,
        path::Path,
        thread,
        time::{Duration, Instant},
    };
    fn capture(d: &Dialog, out: &Path) -> Result<()> {
        let mut copy = Bitmap::new(d.buf.w, d.buf.h)?;
        unsafe {
            // EDIT suppresses painting under an invisible parent. Keep the
            // temporary tool window off-screen and never activate it.
            SetWindowLongW(d.window.0, GWL_EXSTYLE, WS_EX_TOOLWINDOW as i32);
            SetWindowPos(
                d.window.0,
                HWND_BOTTOM,
                -30000,
                -30000,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            UpdateWindow(d.window.0);
            BitBlt(copy.dc(), 0, 0, d.buf.w, d.buf.h, d.buf.dc(), 0, 0, SRCCOPY);
            for h in [d.name, d.query] {
                if h.is_null() {
                    continue;
                }
                let mut p = POINT { x: 0, y: 0 };
                ClientToScreen(h, &mut p);
                ScreenToClient(d.window.0, &mut p);
                let state = SaveDC(copy.dc());
                SetViewportOrgEx(copy.dc(), p.x, p.y, null_mut());
                let mut r = zeroed();
                GetClientRect(h, &mut r);
                IntersectClipRect(copy.dc(), 0, 0, r.right, r.bottom);
                SendMessageW(
                    h,
                    WM_PRINT,
                    copy.dc() as usize,
                    (PRF_CLIENT | PRF_ERASEBKGND) as _,
                );
                RestoreDC(copy.dc(), state);
            }
            GdiFlush();
            d.window.hide();
        }
        copy.opaque();
        fs::write(out, copy.png()?)?;
        Ok(())
    }
    fn mouse(d: &mut Dialog, cat: &Catalog, message: u32, x: f32, y: f32) -> Result<Response> {
        let lp = (((y * d.scale).round() as isize) << 16) | (x * d.scale).round() as isize;
        d.event(
            &MSG {
                hwnd: d.window.0,
                message,
                lParam: lp,
                ..unsafe { zeroed() }
            },
            cat,
        )
    }
    fn click(d: &mut Dialog, cat: &Catalog, x: f32, y: f32) -> Result<Response> {
        mouse(d, cat, WM_LBUTTONDOWN, x, y)?;
        mouse(d, cat, WM_LBUTTONUP, x, y)
    }
    #[test]
    #[ignore = "build native controls on the interactive desktop without showing the windows"]
    fn live_panels() -> Result<()> {
        let _com = Apartment::new()?;
        let _engine = Engine::start()?;
        win::register()?;
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dest = root.join(r"target\previews");
        fs::create_dir_all(&dest)?;
        let cat = Catalog::new(Folders::read()?);
        let (_, installed) = Icons::load(&root.join(r"..\Dock"), &cat);
        let pins = if installed.len() >= 6 && !installed.iter().any(|p| p.name == "计算器") {
            installed.clone()
        } else {
            cat.defaults()
        };
        for (no, screen) in win::displays().into_iter().enumerate() {
            let mut draft = Editor::draft(&pins, Some(2));
            draft.available = cat.choices().0;
            draft.filter();
            let mut d = Dialog::make(screen, Model::Editor(draft))?;
            d.sync_name();
            put(d.query, "计算器");
            d.sync_text();
            d.tick(&cat)?;
            assert_eq!(text(d.name), pins[2].name);
            capture(&d, &dest.join(format!("editor-{no}.png")))?;
            let Model::Editor(e) = &d.model else {
                unreachable!()
            };
            assert!(!e.filtered.is_empty());
            let chosen = e.available[e.filtered[0]].id.clone();
            click(&mut d, &cat, 795., 39.)?;
            click(&mut d, &cat, 824., 325.)?;
            put(d.name, "龙娘的计算器");
            d.sync_text();
            let Model::Editor(e) = &d.model else {
                unreachable!()
            };
            assert_eq!(e.pins[2].id, chosen);
            assert_eq!(e.pins[2].divider, pins[2].divider);
            assert_eq!(e.pins.len(), pins.len());
            mouse(&mut d, &cat, WM_LBUTTONDOWN, 73., 199.)?;
            mouse(&mut d, &cat, WM_MOUSEMOVE, 73., 331.)?;
            mouse(&mut d, &cat, WM_LBUTTONUP, 73., 331.)?;
            click(&mut d, &cat, 731., 105.)?;
            let Response::Save(list, i) = click(&mut d, &cat, 809., 624.)? else {
                anyhow::bail!("save failed")
            };
            assert_eq!(i, 5);
            assert_eq!(list[i].name, "龙娘的计算器");
            assert_ne!(list[i].divider, pins[2].divider);
            click(&mut d, &cat, 236., 625.)?;
            assert!(matches!(click(&mut d, &cat, 696., 623.)?, Response::Cancel));
            let mut c = Dialog::make(
                screen,
                Model::City(Cities::new(&crate::weather::common()[0])),
            )?;
            c.tick(&cat)?;
            capture(&c, &dest.join(format!("cities-{no}.png")))?;
            put(c.query, "杭州市");
            c.sync_text();
            click(&mut c, &cat, 361., 76.)?;
            let begin = Instant::now();
            while matches!(&c.model,Model::City(a) if a.lookup.is_some()) {
                ensure!(begin.elapsed() < Duration::from_secs(5), "地名查询超时");
                thread::yield_now();
                c.tick(&cat)?;
            }
            let Response::City(city) = click(&mut c, &cat, 343., 361.)? else {
                anyhow::bail!("city not selected")
            };
            assert_eq!(city.name, "杭州");
            println!(
                "Screen {no} dpi={} passed native edit, drag, replace, rename, checkbox, delete, cancel, save, city",
                screen.dpi
            );
        }
        let (_, original) = Icons::load(&root.join(r"..\Dock"), &cat);
        assert_eq!(installed, original);
        Ok(())
    }
}
