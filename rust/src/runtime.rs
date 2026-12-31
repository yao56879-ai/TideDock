//! One GUI thread owns all native handles, icons and per-screen views.
//! Only weather and app discovery run in the background.
use crate::{
    catalog::{Catalog, Icons, Link},
    clock::Face,
    coast::{Coast, Phase},
    colors,
    desktop::{self, Folders},
    dialog::{Dialog, Response},
    geometry::Screen,
    graphics::Bitmap,
    icon::{self, Item},
    instance::{Command, Instance},
    lens::{self, Lens, Page},
    menu::{self, Action, Menu, Select},
    shelf::Shelf,
    store,
    win::{self, Layer},
};
use anyhow::{Context, Result, ensure};
use chrono::Local;
use std::{
    fs, io,
    mem::zeroed,
    path::{Path, PathBuf},
    ptr::null_mut,
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::ClientToScreen,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

struct View {
    screen: Screen,
    lens: Lens,
    dock: Layer,
    face: Face,
    clock: Layer,
    full: bool,
    max: bool,
    minute: i64,
}
impl View {
    fn make(screens: &[Screen], page: &Page, items: &[Item], now: u64) -> Result<Vec<Self>> {
        ensure!(!screens.is_empty(), "找不到可用屏幕");
        let visible = page.visible(items);
        screens
            .iter()
            .enumerate()
            .map(|(i, &screen)| {
                let lens = Lens::new(screen, &visible, now);
                let face = Face::new(screen.work);
                let dock = Layer::new(
                    &format!("潮汐 Dock {}", i + 1),
                    lens.rect,
                    true,
                    true,
                    false,
                )?;
                let clock = Layer::new(
                    &format!("潮汐 桌面时钟 {}", i + 1),
                    face.rect,
                    false,
                    true,
                    true,
                )?;
                Ok(Self {
                    screen,
                    lens,
                    dock,
                    face,
                    clock,
                    full: false,
                    max: false,
                    minute: -1,
                })
            })
            .collect()
    }
    fn sync_clock(&mut self, snapshot: &win::Windows) -> Result<()> {
        (self.full, self.max) = win::obstruction(self.screen);
        let window = &self.clock.window;
        let blocked = self.full || snapshot.covers.iter().any(|r| self.face.ink.intersects(*r));
        if blocked {
            if window.visible() {
                window.hide()
            }
        } else {
            let time = Local::now();
            let minute = time.timestamp() / 60;
            if self.minute != minute || !window.visible() {
                self.face.draw(&mut self.clock.buf, time.naive_local())?;
                self.clock.update()?;
                self.minute = minute;
            }
            if !window.visible() {
                window.show(false)
            }
        }
        Ok(())
    }
}
fn has_shelf(pins: &[Link]) -> bool {
    pins.iter().any(|x| x.id == "sys:desktop")
}

struct App {
    dir: PathBuf,
    catalog: Catalog,
    settings: Icons,
    pins: Vec<Link>,
    items: Vec<Item>,
    page: Page,
    views: Vec<View>,
    coast: Coast,
    phase: Phase,
    portrait: Bitmap,
    smart: bool,
    menu: Option<Menu>,
    shelf: Option<Shelf>,
    dialog: Option<Dialog>,
    owner: usize,
    refresh: u64,
    scan: u64,
    last_point: POINT,
    closing: bool,
}
impl App {
    fn new(dir: &Path) -> Result<Self> {
        let catalog = Catalog::new(Folders::read()?);
        let (settings, pins) = Icons::load(dir, &catalog);
        let items = Item::build(&pins, &catalog)?;
        let page = Page::new(items.len(), 0)?;
        let smart = !fs::read_to_string(dir.join("always-visible.txt"))
            .is_ok_and(|s| s.trim_start_matches('\u{feff}').trim() == "1");
        let mut coast = Coast::load(dir)?;
        let views = View::make(&win::displays(), &page, &items, 0)?;
        coast.screens(views.len());
        Ok(Self {
            dir: dir.into(),
            catalog,
            settings,
            pins,
            items,
            page,
            views,
            smart,
            phase: coast.theme,
            coast,
            portrait: icon::embedded("portrait")?,
            menu: None,
            shelf: None,
            dialog: None,
            owner: 0,
            scan: 0,
            refresh: 0,
            last_point: win::cursor(),
            closing: false,
        })
    }
    fn pop(&mut self, now: u64) {
        for v in &mut self.views {
            v.lens.pop(now)
        }
        self.refresh = 0;
        self.scan = 0;
    }
    fn dismiss(&mut self) {
        if let Some(mut m) = self.menu.take() {
            m.close()
        }
        self.shelf = None;
    }
    fn screens(&self) -> Vec<Screen> {
        self.views.iter().map(|v| v.screen).collect()
    }
    fn sync(&mut self, now: u64) -> Result<()> {
        let scan = now >= self.scan;
        if scan {
            let screens = win::displays();
            if !screens.is_empty() && screens != self.screens() {
                let views = View::make(&screens, &self.page, &self.items, now)?;
                self.dismiss();
                self.views = views;
                self.owner = 0;
                self.coast.screens(screens.len())
            }
            self.scan = now + 1100;
        }
        let snapshot = win::Windows::inspect(scan);
        if scan {
            let mut changed = false;
            for item in &mut self.items {
                let found = item
                    .process
                    .split('|')
                    .find_map(|p| snapshot.apps.get(p))
                    .copied()
                    .unwrap_or(0);
                changed |= (item.window == 0) != (found == 0);
                item.window = found;
            }
            if changed {
                for v in &mut self.views {
                    v.lens.dirty = true
                }
            }
        }
        let old = self.menu.as_ref().map(|_| {
            (
                self.coast.label(),
                self.coast.status(),
                self.coast.color_label(),
            )
        });
        self.coast.tick();
        if let (Some(state), Some(m)) = (old, &mut self.menu)
            && state
                != (
                    self.coast.label(),
                    self.coast.status(),
                    self.coast.color_label(),
                )
        {
            m.update(menu::rows(
                &self.coast,
                &self.items,
                m.target,
                self.smart,
                self.views.len(),
            ));
        }
        for v in &mut self.views {
            v.sync_clock(&snapshot)?;
        }
        self.refresh = now + 270;
        Ok(())
    }
    fn paint(&mut self, now: u64) -> Result<u32> {
        if now >= self.refresh {
            self.sync(now)?;
        }
        let pt = win::cursor();
        let moved = (pt.x, pt.y) != (self.last_point.x, self.last_point.y);
        self.last_point = pt;
        let t = self.coast.theme.theme();
        if self.phase != self.coast.theme {
            self.phase = self.coast.theme;
            for v in &mut self.views {
                v.lens.dirty = true;
            }
            if let Some(s) = &mut self.shelf {
                s.dirty = true
            }
        }
        if let Some(m) = &mut self.menu {
            if m.lost(pt) {
                self.dismiss()
            } else {
                m.hover(pt, now)?;
                m.paint(t, &self.portrait, &self.items)?;
            }
        }
        if let Some(s) = &mut self.shelf {
            if s.lost(pt, self.views[self.owner].lens.hit(pt).is_some()) {
                self.shelf = None
            } else {
                if moved {
                    s.hover(pt, now);
                }
                s.paint(t)?;
                s.tooltip(t, now)?;
            }
        }
        if let Some(d) = &mut self.dialog {
            d.tick(&self.catalog)?;
        }
        let mut fast = false;
        let overlay = self.menu.is_some() || self.shelf.is_some();
        let mut shown = None;
        for (i, v) in self.views.iter_mut().enumerate() {
            let bar = &v.dock.window;
            if v.full {
                if bar.visible() {
                    bar.hide()
                }
                continue;
            }
            let hold = overlay && self.owner == i;
            fast |= v.lens.tick(pt, now, v.max && self.smart, hold);
            if v.lens.dirty {
                let visible = shown.get_or_insert_with(|| self.page.visible(&self.items));
                v.lens.paint(&mut v.dock.buf, visible, t)?;
                v.dock.update()?;
                v.lens.dirty = false;
            }
            if !bar.visible() {
                bar.show(true)
            }
        }
        Ok(if fast {
            15
        } else if overlay || self.dialog.is_some() {
            32
        } else {
            72
        })
    }
    fn apply(&mut self, pins: Vec<Link>, focus: usize, now: u64) -> Result<()> {
        // Validate and allocate the complete replacement before committing the JSON.
        let items = Item::build(&pins, &self.catalog)?;
        let page = Page::new(items.len(), Page::for_focus(focus))?;
        let views = View::make(&self.screens(), &page, &items, now)?;
        self.settings.save(&pins)?;
        let before = has_shelf(&self.pins);
        let after = has_shelf(&pins);
        self.items = items;
        self.page = page;
        self.views = views;
        self.pins = pins;
        self.dialog = None;
        self.pop(now);
        if before && !after {
            desktop::restore_icons(&self.dir)?;
        }
        if !before && after {
            desktop::hide_icons(&self.dir)?;
        }
        Ok(())
    }
    fn open(&mut self, i: usize, again: bool) -> Result<()> {
        let link = &self.pins[i];
        let window = self.items[i].window as HWND;
        if link.id == "sys:desktop" {
            let v = &self.views[self.owner];
            let mut shelf = Shelf::new(
                &self.catalog.folders.desktop,
                &self.pins,
                v.screen,
                v.lens.scale,
                v.lens.anchor(i - self.page.start),
            )?;
            shelf.paint(self.coast.theme.theme())?;
            self.shelf = Some(shelf);
        } else if !again && win::can_switch(window) {
            win::switch(window);
        } else {
            ensure!(
                !link.missing(),
                "找不到「{}」，可在管理图标中替换应用。",
                link.name
            );
            desktop::launch(&link.target(&self.catalog.folders))?;
        }
        Ok(())
    }
    fn action(&mut self, act: Action, now: u64) -> Result<()> {
        let screen = self.views[self.owner].screen;
        match act {
            Action::Open(i, again) => self.open(i, again)?,
            Action::Manage(i, remove) => {
                self.dialog = Some(Dialog::editor(
                    screen,
                    &self.catalog,
                    &self.pins,
                    i,
                    remove,
                    self.settings.recovered,
                )?);
            }
            Action::Mode(mode) => self.coast.mode(&mode),
            Action::City(city) => self.coast.city(city),
            Action::Search => self.dialog = Some(Dialog::city(screen, &self.coast.options.city)?),
            Action::Colors(mode) => self.coast.colors(&mode),
            Action::Icons => desktop::toggle(&self.dir)?,
            Action::Smart => {
                store::save(
                    &self.dir.join("always-visible.txt"),
                    if self.smart { b"1" } else { b"0" },
                    None,
                )?;
                self.smart = !self.smart;
                self.pop(now)
            }
            Action::Show => self.pop(now),
            Action::Exit => self.closing = true,
        }
        Ok(())
    }
    fn click(&mut self, hit: usize, now: u64) -> Result<()> {
        if let Some(i) = self.page.actual(hit) {
            return self.open(i, win::down(VK_SHIFT));
        }
        if self.items.is_empty() {
            return self.action(Action::Manage(None, false), now);
        }
        let page = Page::new(self.items.len(), (self.page.number() + 1) % self.page.total)?;
        self.views = View::make(&self.screens(), &page, &self.items, now)?;
        self.page = page;
        self.pop(now);
        Ok(())
    }

    fn message(&mut self, msg: &MSG, now: u64) -> Result<bool> {
        let h = msg.hwnd;
        let code = msg.message;
        let key = msg.wParam as u16;
        if code == win::SHUTDOWN {
            self.closing = true;
            return Ok(true);
        }
        if code == win::DISPLAY {
            self.scan = 0;
            self.refresh = 0;
            return Ok(true);
        }
        if let Some(d) = &mut self.dialog
            && d.owns(h)
        {
            match d.event(msg, &self.catalog)? {
                Response::Pass => return Ok(false),
                Response::Keep => (),
                Response::Cancel => self.dialog = None,
                Response::Save(links, i) => self.apply(links, i, now)?,
                Response::City(c) => {
                    self.dialog = None;
                    self.coast.city(c)
                }
            }
            return Ok(true);
        }
        let point = || {
            let mut p = POINT {
                x: msg.lParam as i16 as i32,
                y: (msg.lParam >> 16) as i16 as i32,
            };
            unsafe {
                ClientToScreen(h, &mut p);
            }
            p
        };
        if let Some(m) = &mut self.menu
            && m.owns(h)
        {
            let selected = match code {
                WM_LBUTTONUP => m.click(point())?,
                WM_RBUTTONUP | win::CLOSE => Select::Close,
                WM_KEYDOWN => m.key(key)?,
                _ => return Ok(false),
            };
            match selected {
                Select::Keep => (),
                Select::Run(act) => {
                    self.menu = None;
                    self.action(act, now)?;
                }
                Select::Close => self.dismiss(),
            }
            return Ok(true);
        }
        if let Some(s) = &mut self.shelf
            && s.layer.window.0 == h
        {
            let entry = match code {
                WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                    s.press(point());
                    None
                }
                WM_LBUTTONUP => s.release(point()),
                WM_RBUTTONUP | win::CLOSE => {
                    self.shelf = None;
                    None
                }
                WM_KEYDOWN if key == VK_ESCAPE => {
                    self.shelf = None;
                    None
                }
                WM_KEYDOWN => s.key(key, now),
                _ => return Ok(false),
            };
            if let Some(path) = entry {
                self.shelf = None;
                desktop::launch(&path)?;
            }
            return Ok(true);
        }
        let Some(index) = self.views.iter().position(|v| v.dock.window.0 == h) else {
            return Ok(false);
        };
        if code == win::CLOSE {
            self.closing = true;
            return Ok(true);
        }
        if !matches!(
            code,
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP | WM_RBUTTONUP | WM_CAPTURECHANGED
        ) {
            return Ok(false);
        }
        if let Some(d) = &self.dialog {
            d.activate();
            return Ok(true);
        }
        let pt = point();
        let v = &mut self.views[index];
        let hit = v.lens.hit(pt);
        match code {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                v.lens.down = hit;
                v.lens.dirty = true;
                if hit.is_some() {
                    v.dock.window.capture();
                }
                let toggle = self.shelf.is_some()
                    && self.owner == index
                    && hit
                        .and_then(|i| self.page.actual(i))
                        .is_some_and(|i| self.pins[i].id == "sys:desktop");
                if toggle {
                    v.lens.down = None;
                    v.dock.window.release();
                }
                self.dismiss();
                self.owner = index;
            }
            WM_LBUTTONUP => {
                let down = v.lens.down.take();
                v.dock.window.release();
                v.lens.dirty = true;
                if let Some(i) = down
                    && hit == down
                {
                    self.click(i, now)?;
                }
            }
            WM_CAPTURECHANGED => {
                v.lens.down = None;
                v.lens.dirty = true;
            }
            WM_RBUTTONUP => {
                self.dismiss();
                self.owner = index;
                let v = &self.views[index];
                let target = hit.and_then(|i| self.page.actual(i));
                let rows = menu::rows(
                    &self.coast,
                    &self.items,
                    target,
                    self.smart,
                    self.views.len(),
                );
                let edge = v.screen.work.right() - (lens::EDGE * v.lens.scale).ceil() as i32;
                let mut menu = Menu::new(rows, target, v.screen, pt, edge)?;
                menu.paint(self.coast.theme.theme(), &self.portrait, &self.items)?;
                self.menu = Some(menu);
            }
            _ => (),
        }
        Ok(true)
    }
}

struct Timer {
    handle: usize,
    ms: u32,
}
impl Timer {
    fn interval(&mut self, ms: u32) -> Result<()> {
        if self.ms == ms {
            return Ok(());
        }
        let id = unsafe { SetTimer(null_mut(), self.handle, ms, None) };
        ensure!(id != 0, "无法启动界面计时器");
        self.handle = id;
        self.ms = ms;
        Ok(())
    }
}
impl Drop for Timer {
    fn drop(&mut self) {
        if self.handle != 0 {
            unsafe {
                KillTimer(null_mut(), self.handle);
            }
        }
    }
}
pub fn run(dir: &Path, signal: &Instance) -> Result<()> {
    let start = Instant::now();
    let mut app = App::new(dir).context("侧栏初始化失败")?;
    let mut timer = Timer { handle: 0, ms: 0 };
    timer.interval(app.paint(0)?)?;
    if has_shelf(&app.pins) {
        desktop::hide_icons(dir)?;
    }
    while !app.closing {
        let mut msg: MSG = unsafe { zeroed() };
        let result = unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) };
        if result == 0 {
            break;
        }
        if result < 0 {
            return Err(io::Error::last_os_error().into());
        }
        let now = start.elapsed().as_millis() as u64;
        if msg.message == WM_TIMER && msg.hwnd.is_null() && msg.wParam == timer.handle {
            match signal.receive()? {
                Some(Command::Quit) => break,
                Some(Command::Show) => app.pop(now),
                Some(Command::Toggle) => app.coast.colors(colors::inverse()?.name()),
                None => (),
            }
            timer.interval(app.paint(now)?)?;
        } else {
            match app.message(&msg, now) {
                Ok(false) => unsafe {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                },
                Ok(true) => {
                    if !app.closing {
                        timer.interval(app.paint(now)?)?
                    }
                }
                Err(err) => win::warning(&format!("{err:#}")),
            }
        }
    }
    Ok(())
}
