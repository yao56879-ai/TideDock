//! Keyboard and pointer share one menu model. Only the first panel takes focus.
use crate::{
    coast::{Coast, Phase, Scene},
    desktop,
    geometry::{Rect, Screen},
    graphics::{Align, Bitmap, Canvas, Shape, rgb},
    icon::Item,
    theme::Theme,
    weather::{self, City, Sky},
    win::{self, Layer},
};
use anyhow::Result;
use std::collections::HashSet;
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    UI::Input::KeyboardAndMouse::*,
};

#[derive(Clone)]
pub enum Action {
    Open(usize, bool),
    Manage(Option<usize>, bool),
    Mode(String),
    City(City),
    Search,
    Colors(String),
    Icons,
    Smart,
    Show,
    Exit,
}
#[derive(Clone)]
pub struct Row {
    name: String,
    value: String,
    icon: &'static str,
    checked: bool,
    action: Option<Action>,
    children: Vec<Row>,
}
impl Row {
    fn new(name: impl Into<String>, icon: &'static str) -> Self {
        Self {
            name: name.into(),
            value: String::new(),
            icon,
            checked: false,
            action: None,
            children: vec![],
        }
    }
    fn value(mut self, text: impl Into<String>) -> Self {
        self.value = text.into();
        self
    }
    fn act(mut self, action: Action) -> Self {
        self.action = Some(action);
        self
    }
    fn group(mut self, children: Vec<Self>) -> Self {
        self.children = children;
        self
    }
    fn check(mut self, b: bool) -> Self {
        self.checked = b;
        self
    }
    fn sep() -> Self {
        Self::new("", "sep")
    }
    fn note(text: impl Into<String>) -> Self {
        Self::new(text, "note")
    }
    fn enabled(&self) -> bool {
        self.action.is_some() || !self.children.is_empty()
    }
    fn height(&self, main: bool) -> f32 {
        match self.icon {
            "head" => 66.,
            "sep" => 13.,
            "note" => 31.,
            _ if main => 38.,
            _ => 36.,
        }
    }
}
pub fn rows(
    coast: &Coast,
    items: &[Item],
    target: Option<usize>,
    smart: bool,
    screens: usize,
) -> Vec<Row> {
    let count = if screens == 2 {
        "双屏同步".to_owned()
    } else {
        format!("{screens} 块屏幕")
    };
    let mut all =
        vec![Row::new("潮汐 Dock", "head").value(format!("{} 个图标   ·   {count}", items.len()))];
    if let Some(i) = target {
        let item = &items[i];
        all.push(Row::new(format!("打开 {}", item.name), "tile").act(Action::Open(i, false)));
        if item.window != 0 {
            all.push(Row::new("再次启动", "again").act(Action::Open(i, true)))
        }
    }
    all.push(Row::new("管理图标…", "manage").act(Action::Manage(target, false)));
    if target.is_some() {
        all.push(Row::new("从侧栏移除…", "remove").act(Action::Manage(target, true)))
    }
    all.push(Row::sep());
    let opt = &coast.options;
    let mut wall = vec![
        Row::note(format!("{}  ·  {}", opt.city.name, coast.status())),
        Row::sep(),
    ];
    for (mode, label) in [
        ("auto", "跟随时间和天气"),
        ("time", "只跟随时间"),
        ("pause", "暂停，保留当前壁纸"),
    ] {
        wall.push(
            Row::new(label, "")
                .check(opt.mode == mode)
                .act(Action::Mode(mode.into())),
        );
    }
    wall.push(Row::sep());
    for phase in Phase::ALL {
        let choices = Sky::ALL
            .into_iter()
            .map(|sky| {
                let key = Scene { phase, sky }.name();
                Row::new(sky.label(), "")
                    .check(opt.mode == key)
                    .act(Action::Mode(key))
            })
            .collect();
        wall.push(Row::new(format!("固定为{}", phase.label()), "").group(choices));
    }
    wall.extend([
        Row::sep(),
        Row::new("立即更新天气", "").act(Action::Mode("auto".into())),
        Row::note("天气数据  ·  Open-Meteo"),
    ]);
    all.push(
        Row::new("桌面壁纸", "wall")
            .value(coast.label())
            .group(wall),
    );
    let mut seen = HashSet::new();
    let mut cities = Vec::new();
    let common = weather::common();
    for city in std::iter::once(&opt.city).chain(&opt.recent).chain(&common) {
        let key = city.key();
        if !seen.insert(key.clone()) {
            continue;
        }
        let title = if common.iter().any(|c| c.key() == key) {
            city.name.clone()
        } else {
            city.title()
        };
        cities.push(
            Row::new(title, "")
                .check(key == opt.city.key())
                .act(Action::City(city.clone())),
        );
    }
    cities.extend([
        Row::sep(),
        Row::new("搜索其他城市…", "").act(Action::Search),
    ]);
    all.push(
        Row::new("天气城市", "pin")
            .value(&opt.city.name)
            .group(cities),
    );
    let color_row = |label: &str, mode: &str| {
        Row::new(label, "")
            .check(opt.color_mode == mode)
            .act(Action::Colors(mode.into()))
    };
    let mut colors = vec![color_row("跟随壁纸", "follow"), Row::sep()];
    for phase in Phase::ALL {
        colors.push(color_row(&format!("固定为{}", phase.tone()), phase.name()))
    }
    colors.extend([Row::sep(), color_row("关闭联动并还原配色", "off")]);
    all.push(
        Row::new("任务栏和开始菜单", "color")
            .value(coast.color_label())
            .group(colors),
    );
    all.push(Row::sep());
    if let Ok(hidden) = desktop::hidden() {
        all.push(
            Row::new(
                if hidden {
                    "显示桌面图标"
                } else {
                    "收起桌面图标"
                },
                if hidden { "eye" } else { "hide" },
            )
            .act(Action::Icons),
        );
    }
    all.push(
        Row::new("窗口最大化时自动收起", "smart")
            .check(smart)
            .act(Action::Smart),
    );
    all.push(
        Row::new(
            match screens {
                1 => "展开侧栏",
                2 => "展开两屏侧栏",
                _ => "展开所有侧栏",
            },
            "screens",
        )
        .act(Action::Show),
    );
    all.push(Row::sep());
    all.push(
        Row::new("退出潮汐 Dock", "power")
            .value("恢复桌面图标")
            .act(Action::Exit),
    );
    all
}

fn symbol(g: &Canvas, symbol: &str, x: f32, y: f32, size: f32, c: u32) {
    let save = g.save();
    g.translate(x, y);
    g.scale(size / 24.);
    let line = |a, b, d, e| g.line(a, b, d, e, c, 1.8);
    let rect = |x, y, w, h, r| g.stroke(&Shape::round(x, y, w, h, r), c, 1.8);
    let oval = |x, y, w, h| {
        let p = Shape::new();
        p.oval(x, y, w, h);
        g.stroke(&p, c, 1.8)
    };
    let path = Shape::new();
    let mut weight = 1.8;
    match symbol {
        "manage" => {
            for a in [3., 14.] {
                for b in [3., 14.] {
                    rect(a, b, 7., 7., 1.7)
                }
            }
        }
        "remove" => {
            oval(3., 3., 18., 18.);
            line(8., 12., 16., 12.)
        }
        "again" => {
            rect(3., 6., 15., 15., 3.);
            line(7., 3., 20., 3.);
            line(20., 3., 20., 16.);
            line(10.5, 10., 10.5, 17.);
            line(7., 13.5, 14., 13.5)
        }
        "wall" => {
            rect(2., 4., 20., 16., 3.);
            oval(6., 7., 3., 3.);
            line(3., 17., 8., 13.);
            line(8., 13., 11., 16.);
            line(11., 16., 16., 10.);
            line(16., 10., 22., 16.)
        }
        "pin" => {
            path.arc([4., 2., 16., 16.], 180., 180.);
            path.bez([20., 10., 20., 14., 15., 20., 12., 22.]);
            path.bez([12., 22., 9., 20., 4., 14., 4., 10.]);
            oval(9., 7., 6., 6.);
        }
        "color" => {
            path.bez([12., 2., 6., 2., 2., 6., 2., 12.]);
            path.bez([2., 12., 2., 18., 6., 22., 11., 22.]);
            path.bez([11., 22., 16., 22., 10., 15., 16., 15.]);
            path.bez([16., 15., 21., 15., 22., 14., 22., 11.]);
            path.bez([22., 11., 22., 6., 18., 2., 12., 2.]);
            for (x, y) in [(6.5, 12.), (9., 7.4), (14., 6.6), (18., 10.)] {
                g.dot(x, y, 2.7, c)
            }
        }
        "eye" | "hide" => {
            path.bez([1.5, 12., 7., 2., 17., 2., 22.5, 12.]);
            path.bez([22.5, 12., 17., 22., 7., 22., 1.5, 12.]);
            oval(9., 9., 6., 6.);
            if symbol == "hide" {
                line(3., 3., 21., 21.)
            }
        }
        "smart" => {
            rect(2., 4., 20., 16., 3.);
            line(16., 4., 16., 20.);
            line(8., 9., 11., 12.);
            line(11., 12., 8., 15.)
        }
        "screens" => {
            rect(2., 4., 15., 12., 2.);
            line(20., 8., 22., 8.);
            line(22., 8., 22., 19.);
            line(22., 19., 12., 19.);
            line(7., 16., 7., 20.);
            line(4., 20., 10., 20.)
        }
        "power" => {
            path.arc([3.5, 3.5, 17., 17.], -58., 296.);
            line(12., 2., 12., 11.)
        }
        "check" => {
            weight = 2.6;
            path.line(4., 12., 10., 18.);
            path.line(10., 18., 20., 6.)
        }
        "chevron" => {
            weight = 2.1;
            path.line(9., 5., 16., 12.);
            path.line(16., 12., 9., 19.)
        }
        _ => (),
    }
    g.stroke(&path, c, weight);
    g.restore(save);
}
fn head(g: &Canvas, t: Theme, r: &Row, w: f32, y: f32, face: &Bitmap) {
    g.draw(face, 17., y + 11., 44., 44.);
    g.text(
        &r.name,
        [70., y + 7., w - 145., 28.],
        17.,
        t.ink,
        true,
        Align::Left,
    );
    g.text(
        &r.value,
        [70., y + 34., w - 145., 22.],
        13.,
        t.hint,
        false,
        Align::Left,
    );
    let state = g.save();
    g.translate(w - 72., y + 14.);
    let crest = Shape::new();
    crest.bez([2., 24., 15., 24., 18., 15., 31., 20.]);
    crest.bez([31., 20., 40., 24., 46., 24., 53., 20.]);
    g.stroke(&crest, t.accent, 1.45);
    let wave = Shape::new();
    wave.bez([9., 31., 23., 31., 26., 24., 39., 28.]);
    wave.bez([39., 28., 43., 29., 46., 30., 49., 29.]);
    g.stroke(&wave, t.wave, 1.45);
    let star = Shape::new();
    star.bez([37., 0., 38., 6., 39., 7., 45., 8.]);
    star.bez([45., 8., 39., 9., 38., 10., 37., 16.]);
    star.bez([37., 16., 36., 10., 35., 9., 29., 8.]);
    star.bez([29., 8., 35., 7., 36., 6., 37., 0.]);
    g.fill(&star, t.accent);
    g.dot(19., 10., 2.6, t.accent);
    g.restore(state);
}

pub struct Content {
    rows: Vec<Row>,
    main: bool,
    hot: Option<usize>,
    w: f32,
    h: f32,
}
impl Content {
    pub fn new(rows: Vec<Row>, main: bool) -> Self {
        let h = rows.iter().map(|r| r.height(main)).sum::<f32>() + 18.;
        let w = if main {
            320.
        } else {
            rows.iter()
                .map(|r| {
                    r.name
                        .chars()
                        .map(|c| if c.is_ascii() { 8. } else { 15. })
                        .sum::<f32>()
                        + if r.enabled() { 62. } else { 37. }
                })
                .fold(238., f32::max)
                .min(360.)
        };
        Self {
            rows,
            main,
            hot: None,
            w,
            h,
        }
    }
    fn y(&self, i: usize) -> f32 {
        8. + self.rows[..i]
            .iter()
            .map(|r| r.height(self.main))
            .sum::<f32>()
    }
    fn hit(&self, y: f32) -> Option<usize> {
        let mut cursor = 8.;
        for (i, row) in self.rows.iter().enumerate() {
            let base = cursor;
            cursor += row.height(self.main);
            if y >= base && y < cursor {
                return row.enabled().then_some(i);
            }
        }
        None
    }
    fn step(&mut self, next: bool) {
        let n = self.rows.len();
        let mut i = self.hot.unwrap_or(if next { n - 1 } else { 0 });
        for _ in 0..n {
            i = if next { (i + 1) % n } else { (i + n - 1) % n };
            if self.rows[i].enabled() {
                self.hot = Some(i);
                break;
            }
        }
    }
    pub fn draw(
        &self,
        b: &mut Bitmap,
        scale: f32,
        t: Theme,
        face: &Bitmap,
        items: &[Item],
    ) -> Result<()> {
        let g = b.canvas()?;
        g.clear(0);
        g.scale(scale);
        let w = self.w;
        g.rect(
            0.,
            0.,
            w,
            self.h,
            if self.main { 15. } else { 12. },
            t.paper,
        );
        let mut y = 8.;
        let checks = self.rows.iter().any(|r| r.checked);
        for (i, r) in self.rows.iter().enumerate() {
            let h = r.height(self.main);
            let cy = y + h / 2.;
            let top = y;
            y += h;
            match r.icon {
                "head" => {
                    head(&g, t, r, w, top, face);
                    continue;
                }
                "sep" => {
                    g.line(18., cy, w - 18., cy, t.rule, 1.);
                    continue;
                }
                "note" => {
                    g.text(
                        &r.name,
                        [16., top, w - 32., h],
                        13.,
                        t.hint,
                        false,
                        Align::Left,
                    );
                    continue;
                }
                _ => (),
            }
            let hot = self.hot == Some(i);
            let danger = r.icon == "remove";
            let accent = if danger {
                t.danger
            } else if hot {
                t.accent
            } else {
                t.mark
            };
            let text = if danger {
                t.danger
            } else if !self.main && r.checked {
                t.accent
            } else {
                t.ink
            };
            if hot {
                g.rect(
                    7.,
                    top + 1.,
                    w - 14.,
                    h - 2.,
                    8.,
                    if danger { t.danger_bg } else { t.hover },
                )
            }
            let mut right = w - 18.;
            let left = if self.main {
                45.
            } else if checks {
                38.
            } else {
                18.
            };
            if r.icon == "tile" {
                if let Some(Action::Open(slot, _)) = r.action
                    && let Some(item) = items.get(slot)
                {
                    g.draw(&item.icon, 16., cy - 11., 22., 22.)
                }
            } else if !r.icon.is_empty() {
                symbol(&g, r.icon, 17., cy - 10., 20., accent);
            } else if r.checked {
                symbol(&g, "check", 15., cy - 9., 18., t.accent)
            }
            if !r.children.is_empty() {
                symbol(&g, "chevron", w - 33., cy - 8., 16., accent);
                right = w - 39.;
            }
            if r.icon == "smart" {
                g.rect(
                    w - 53.,
                    cy - 9.,
                    34.,
                    18.,
                    9.,
                    if r.checked { t.accent } else { t.off },
                );
                g.dot(
                    w - if r.checked { 28. } else { 44. },
                    cy,
                    12.,
                    if r.checked { t.paper } else { rgb(0xffffff) },
                );
                right = w - 62.;
            }
            if !r.value.is_empty() {
                let x = left + g.measure(&r.name, 14.5) + 15.;
                g.text(
                    &r.value,
                    [x, top, right - x, h],
                    13.,
                    if hot { t.accent } else { t.hint },
                    false,
                    Align::Right,
                );
                right = x - 6.;
            }
            g.text(
                &r.name,
                [left, top, right - left, h],
                14.5,
                text,
                false,
                Align::Left,
            );
        }
        Ok(())
    }
}

struct Pane {
    content: Content,
    layer: Layer,
    dirty: bool,
}
impl Pane {
    fn new(
        content: Content,
        area: Rect,
        scale: f32,
        right: i32,
        y: i32,
        level: usize,
    ) -> Result<Self> {
        let w = (content.w * scale).ceil() as i32;
        let h = (content.h * scale).ceil() as i32;
        let mut rect = Rect::new(right - w, y, w, h);
        rect.fit(area, 6);
        let layer = Layer::new(
            &format!("潮汐 · 菜单 {}", level + 1),
            rect,
            true,
            level > 0,
            false,
        )?;
        Ok(Self {
            content,
            layer,
            dirty: true,
        })
    }
}
pub struct Menu {
    panes: Vec<Pane>,
    scale: f32,
    screen: Screen,
    previous: HWND,
    pending: Option<(usize, usize, u64)>,
    pub target: Option<usize>,
    last_point: POINT,
    focus_at_open: Option<HWND>,
}
pub enum Select {
    Keep,
    Close,
    Run(Action),
}
impl Menu {
    pub fn new(
        rows: Vec<Row>,
        target: Option<usize>,
        screen: Screen,
        pt: POINT,
        edge: i32,
    ) -> Result<Self> {
        let prev = win::foreground();
        let area = screen.work;
        let mut scale = screen.factor().min((area.h - 36) as f32 / 548.);
        let root = Content::new(rows, true);
        scale = scale.min((edge - area.x - 18) as f32 / 870.);
        let right = (pt.x - 1).min(edge - (10. * scale) as i32);
        let pane = Pane::new(root, area, scale, right, pt.y - (89. * scale) as i32, 0)?;
        Ok(Self {
            panes: vec![pane],
            previous: prev,
            scale,
            screen,
            pending: None,
            target,
            last_point: pt,
            focus_at_open: None,
        })
    }
    pub fn owns(&self, h: HWND) -> bool {
        self.panes.iter().any(|p| p.layer.window.0 == h)
    }
    fn locate(&self, p: POINT) -> Option<(usize, Option<usize>)> {
        self.panes
            .iter()
            .enumerate()
            .rev()
            .find(|(_, a)| a.layer.rect.contains(p))
            .map(|(i, a)| (i, a.content.hit((p.y - a.layer.rect.y) as f32 / self.scale)))
    }
    pub fn lost(&mut self, point: POINT) -> bool {
        // A non-activating dock can open a popup while Windows keeps focus
        // in the previous application. Only an actual change dismisses it.
        let current = win::foreground();
        if self.owns(current) {
            self.focus_at_open = Some(current)
        }
        self.focus_at_open
            .is_some_and(|h| !current.is_null() && current != h)
            || (self.locate(point).is_none() && (win::down(VK_LBUTTON) || win::down(VK_RBUTTON)))
    }
    pub fn update(&mut self, rows: Vec<Row>) {
        let mut data = rows;
        for pane in &mut self.panes {
            if data.is_empty() {
                break;
            }
            let n = pane.content.hot.filter(|i| *i < data.len());
            let mut fresh = Content::new(data, pane.content.main);
            fresh.hot = n;
            data = n.map_or_else(Vec::new, |i| fresh.rows[i].children.clone());
            pane.content = fresh;
            pane.dirty = true;
        }
    }
    pub fn paint(&mut self, theme: Theme, portrait: &Bitmap, items: &[Item]) -> Result<()> {
        for p in self.panes.iter_mut().filter(|p| p.dirty) {
            p.content
                .draw(&mut p.layer.buf, self.scale, theme, portrait, items)?;
            p.layer.update()?;
            if !p.layer.window.visible() {
                p.layer.window.show(true)
            }
            p.dirty = false;
        }
        if self.focus_at_open.is_none() {
            self.panes[0].layer.window.active();
            self.focus_at_open = Some(win::foreground());
        }
        Ok(())
    }
    pub fn close(&mut self) {
        if self.owns(win::foreground()) && !self.previous.is_null() {
            win::switch(self.previous)
        }
        self.panes.clear();
    }
    fn open(&mut self, level: usize, i: usize, keyboard: bool) -> Result<()> {
        self.pending = None;
        self.panes.truncate(level + 1);
        let pane = &self.panes[level];
        let mut content = Content::new(pane.content.rows[i].children.clone(), false);
        if content.rows.is_empty() {
            return Ok(());
        }
        if keyboard {
            content.step(true)
        }
        let mut right = pane.layer.rect.x + 1;
        if right - ((content.w * self.scale) as i32) < self.screen.work.x {
            right = pane.layer.rect.right() + (content.w * self.scale) as i32;
        }
        let y = pane.layer.rect.y + ((pane.content.y(i) - 8.) * self.scale) as i32;
        self.panes.push(Pane::new(
            content,
            self.screen.work,
            self.scale,
            right,
            y,
            level + 1,
        )?);
        Ok(())
    }
    fn select(&mut self, level: usize, i: usize, keyboard: bool) -> Result<Select> {
        let row = &self.panes[level].content.rows[i];
        if let Some(action) = row.action.clone() {
            return Ok(Select::Run(action));
        }
        if !row.children.is_empty() {
            self.open(level, i, keyboard)?;
        }
        Ok(Select::Keep)
    }
    pub fn click(&mut self, pt: POINT) -> Result<Select> {
        if let Some((level, Some(i))) = self.locate(pt) {
            self.panes[level].content.hot = Some(i);
            self.panes[level].dirty = true;
            return self.select(level, i, false);
        }
        Ok(Select::Keep)
    }
    pub fn hover(&mut self, pt: POINT, now: u64) -> Result<()> {
        if pt.x != self.last_point.x || pt.y != self.last_point.y {
            self.last_point = pt;
            if let Some((level, hot)) = self.locate(pt) {
                if self.panes[level].content.hot != hot {
                    self.pending = None;
                    if hot.is_some() || self.panes.len() == level + 1 {
                        self.panes.truncate(level + 1);
                        let pane = &mut self.panes[level];
                        pane.content.hot = hot;
                        pane.dirty = true;
                        if let Some(i) = hot
                            && !pane.content.rows[i].children.is_empty()
                        {
                            self.pending = Some((level, i, now + 175))
                        }
                    }
                }
            } else {
                self.pending = None;
            }
        }
        if let Some((level, i, when)) = self.pending
            && now >= when
        {
            self.open(level, i, false)?
        }
        Ok(())
    }
    pub fn key(&mut self, key: u16) -> Result<Select> {
        self.pending = None;
        let level = self.panes.len() - 1;
        let pane = &mut self.panes[level];
        match key {
            VK_ESCAPE | VK_RIGHT => {
                if level == 0 {
                    return Ok(Select::Close);
                }
                self.panes.pop();
            }
            VK_UP | VK_DOWN | VK_TAB => {
                pane.content.step(key != VK_UP);
                pane.dirty = true
            }
            VK_RETURN | VK_SPACE | VK_LEFT => {
                if let Some(i) = pane.content.hot
                    && (key != VK_LEFT || !pane.content.rows[i].children.is_empty())
                {
                    return self.select(level, i, true);
                }
            }
            _ => {}
        }
        Ok(Select::Keep)
    }
}

#[cfg(test)]
pub fn samples(
    coast: &Coast,
    items: &[Item],
    portrait: &Bitmap,
    dir: &std::path::Path,
) -> Result<()> {
    let mut root = rows(coast, items, items.get(2).map(|_| 2), true, 2);
    let wall = root.iter().position(|r| r.icon == "wall").unwrap();
    let color = root.iter().position(|r| r.icon == "color").unwrap();
    let mut comp = Bitmap::new(980, 514)?;
    comp.canvas()?.clear(rgb(0xe9d9d2));
    for (n, phase) in Phase::ALL.into_iter().enumerate() {
        root[wall].value = Scene {
            phase,
            sky: Sky::Clear,
        }
        .label();
        root[color].value = phase.tone().into();
        let mut content = Content::new(root.clone(), true);
        content.hot = Some(wall);
        let mut b = Bitmap::new(content.w as i32, content.h as i32)?;
        content.draw(&mut b, 1., phase.theme(), portrait, items)?;
        if n == 0 {
            std::fs::write(dir.join("menu.png"), b.png()?)?;
        }
        comp.canvas()?.draw(
            &b,
            6. + (n as f32 * 324.),
            ((514 - b.h) / 2) as f32,
            b.w as f32,
            b.h as f32,
        );
    }
    std::fs::write(dir.join("menu-phases.png"), comp.png()?)?;
    let mut sub = Content::new(root[wall].children.clone(), false);
    let index = sub
        .rows
        .iter()
        .position(|r| r.name == "固定为夜间")
        .unwrap();
    sub.hot = Some(index);
    let mut b = Bitmap::new((sub.w * 1.5).ceil() as i32, (sub.h * 1.5).ceil() as i32)?;
    sub.draw(&mut b, 1.5, Phase::Night.theme(), portrait, items)?;
    std::fs::write(dir.join("submenu.png"), b.png()?)?;
    Ok(())
}
