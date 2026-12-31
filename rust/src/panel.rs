//! Dialog controls share one set of rectangles for hit testing and drawing.
//! Text input itself is a real Windows edit control, with IME and clipboard support.
use crate::{
    editor::{CITY, Cities, Editor, LEFT, RIGHT},
    geometry::inside,
    graphics::{Align::*, Canvas, Shape},
};

const PLUM: u32 = 0xff33293f;
const INK: u32 = 0xff302538;
const QUIET: u32 = 0xff756679;
const RULE: u32 = 0xffe7dcdb;
const ACCENT: u32 = 0xff684362;
const RED: u32 = 0xffa13446;
const WHITE: u32 = 0xffffffff;
const PAPER: u32 = 0xfffcf9f6;
const PEACH: u32 = 0xffffdbb9;

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum Hit {
    None,
    Pin(usize),
    App(usize),
    Town(usize),
    Track(bool),
    Up,
    Down,
    Remove,
    Replace,
    Divider,
    Image,
    Clear,
    Files,
    Reset,
    Cancel,
    Save,
    Search,
    Use,
}
use Hit::*;
type Box4 = [f32; 4];

pub const NAME: Box4 = [415., 86., 282., 40.];
pub const QUERY: Box4 = [328., 251., 540., 40.];
pub const LOCATION: Box4 = [22., 57., 291., 40.];
pub const LTRACK: Box4 = [276., 89., 16., 484.];
pub const RTRACK: Box4 = [852., 301., 16., 276.];
pub const CTRACK: Box4 = [393., 139., 16., 178.];

const BUTTONS: [(Hit, Box4); 11] = [
    (Up, [19., 606., 79., 37.]),
    (Down, [109., 606., 79., 37.]),
    (Remove, [199., 606., 79., 37.]),
    (Replace, [757., 18., 111., 38.]),
    (Divider, [717., 87., 153., 38.]),
    (Image, [415., 135., 109., 37.]),
    (Clear, [533., 135., 109., 37.]),
    (Files, [738., 201., 130., 37.]),
    (Reset, [320., 606., 91., 37.]),
    (Cancel, [663., 606., 87., 37.]),
    (Save, [763., 606., 105., 37.]),
];
const CITY_BUTTONS: [(Hit, Box4); 3] = [
    (Search, [324., 57., 85., 40.]),
    (Cancel, [192., 339., 79., 37.]),
    (Use, [282., 339., 127., 37.]),
];
pub fn editor_hit(e: &Editor, x: f32, y: f32) -> Hit {
    if inside([10., 89., 266., 484.], x, y) {
        let i = e.start + ((y - 89.) / 44.) as usize;
        if i < e.pins.len() {
            return Pin(i);
        }
    }
    if inside([328., 301., 524., 276.], x, y) {
        let i = e.from + ((y - 301.) / 46.) as usize;
        if i < e.filtered.len() {
            return App(i);
        }
    }
    if inside(LTRACK, x, y) && e.pins.len() > LEFT {
        return Track(true);
    }
    if inside(RTRACK, x, y) && e.filtered.len() > RIGHT {
        return Track(false);
    }
    for (id, rect) in BUTTONS {
        if enabled(e, id) && inside(rect, x, y) {
            return id;
        }
    }
    None
}
pub fn city_hit(c: &Cities, x: f32, y: f32) -> Hit {
    if inside([22., 138., 371., 180.], x, y) {
        let i = c.from + ((y - 138.) / 36.) as usize;
        if i < c.list.len() {
            return Town(i);
        }
    }
    if inside(CTRACK, x, y) && c.list.len() > CITY {
        return Track(false);
    }
    for (id, rect) in CITY_BUTTONS {
        if inside(rect, x, y)
            && (id != Use || !c.list.is_empty())
            && (id != Search || c.lookup.is_none())
        {
            return id;
        }
    }
    None
}
fn enabled(e: &Editor, h: Hit) -> bool {
    match h {
        Up => e.index > 0,
        Down => e.index + 1 < e.pins.len(),
        Remove | Replace | Divider | Image => e.current().is_some(),
        Clear => e.current().is_some_and(|l| l.picture.is_some()),
        Save => e.valid(),
        _ => true,
    }
}
fn input(g: &Canvas, r: Box4, focused: bool) {
    let [x, y, w, h] = r;
    let line = Shape::round(x, y, w, h, 8.);
    g.fill(&line, WHITE);
    g.stroke(
        &line,
        if focused { ACCENT } else { 0xffddcece },
        if focused { 1.7 } else { 1.1 },
    );
}
fn button(g: &Canvas, label: &str, r: Box4, id: Hit, hot: Hit, enabled: bool) {
    let [x, y, w, h] = r;
    let hover = hot == id && enabled;
    let primary = matches!(id, Save | Use | Search);
    let (bg, fg) = if matches!(id, Up | Down | Remove) {
        if !enabled {
            (0xff43374f, 0xffaca1b4)
        } else if id == Remove {
            if hover {
                (0xff83485e, WHITE)
            } else {
                (0xff533e58, 0xffffd5d7)
            }
        } else if hover {
            (0xff735976, WHITE)
        } else {
            (0xff51405c, WHITE)
        }
    } else if !enabled {
        (0xfff4efed, 0xff9f959a)
    } else if primary {
        (if hover { 0xff815677 } else { ACCENT }, WHITE)
    } else if id == Reset && !hover {
        (PAPER, ACCENT)
    } else {
        (if hover { 0xffe8dadd } else { 0xfff1e9e7 }, ACCENT)
    };
    g.rect(x, y, w, h, 8., bg);
    g.text(label, r, 13.5, fg, primary, Center);
}
fn track(g: &Canvas, r: Box4, start: usize, n: usize, rows: usize, dark: bool) {
    if n <= rows {
        return;
    }
    let [x, y, _, h] = r;
    let length = (h * rows as f32 / n as f32).max(24.);
    let top = y + (h - length) * start as f32 / (n - rows) as f32;
    g.rect(
        x + 6.,
        y,
        4.,
        h,
        2.,
        if dark { 0xff45384e } else { 0xfff1eae7 },
    );
    g.rect(
        x + 6.,
        top,
        4.,
        length,
        2.,
        if dark { 0xffac98b1 } else { 0xffb499ab },
    );
}
pub fn paint_editor(g: &Canvas, e: &Editor, hot: Hit, focus: usize) {
    g.clear(PAPER);
    g.rect(-5., -6., 305., 678., 1., PLUM);
    g.text("侧栏图标", [24., 14., 186., 40.], 21., WHITE, true, Left);
    g.text(
        &format!("{} 项", e.pins.len()),
        [195., 17., 79., 35.],
        14.,
        PEACH,
        true,
        Right,
    );
    g.text(
        "拖动排序，双屏共用",
        [25., 49., 245., 27.],
        13.,
        0xffdecfe2,
        false,
        Left,
    );
    if e.pins.is_empty() {
        g.text(
            "从右侧添加第一个应用",
            [12., 265., 276., 44.],
            15.,
            0xffeee2ee,
            false,
            Center,
        );
    }
    for (row, p) in e.pins.iter().skip(e.start).take(LEFT).enumerate() {
        let i = e.start + row;
        let y = 89. + row as f32 * 44.;
        let selected = e.index == i;
        if selected || hot == Pin(i) {
            g.rect(
                12.,
                y + 1.,
                262.,
                42.,
                9.,
                if selected { 0xff644c68 } else { 0xff493952 },
            )
        }
        if p.divider && i > 0 {
            g.line(24., y, 263., y, 0xff8a738f, 1.);
        }
        if let Some(img) = e.images.get(&p.id) {
            g.draw(img, 23., y + 7., 30., 30.)
        }
        let blank = p.name.trim().is_empty();
        g.text(
            if blank { "请填写名称" } else { &p.name },
            [64., y, 177., 44.],
            14.,
            if blank { PEACH } else { WHITE },
            selected,
            Left,
        );
        for a in [0., 5.] {
            for b in [-5., 0., 5.] {
                g.dot(
                    251. + a,
                    y + 22. + b,
                    1.9,
                    if selected { PEACH } else { 0xffa490ad },
                )
            }
        }
    }
    track(g, LTRACK, e.start, e.pins.len(), LEFT, true);
    g.text(
        if e.pins.is_empty() {
            "侧栏为空"
        } else {
            "编辑图标"
        },
        [328., 14., 260., 40.],
        21.,
        INK,
        true,
        Left,
    );
    if let Some(p) = e.current() {
        if let Some(img) = e.images.get(&p.id) {
            g.draw(img, 330., 68., 66., 66.)
        }
        let source = if p.missing() {
            "找不到文件，请替换应用"
        } else {
            p.source()
        };
        g.text(
            &format!("显示名称   ·   {source}"),
            [415., 54., 390., 30.],
            13.,
            if p.missing() { RED } else { QUIET },
            false,
            Left,
        );
        input(g, NAME, focus == 1);
        let box_ = Shape::round(727., 98., 16., 16., 4.);
        if p.divider {
            g.fill(&box_, ACCENT);
            g.line(730., 105., 734., 109., WHITE, 1.8);
            g.line(734., 109., 740., 102., WHITE, 1.8);
        } else {
            g.fill(&box_, WHITE);
            g.stroke(&box_, if hot == Divider { ACCENT } else { 0xffbba6b1 }, 1.4)
        }
        g.text(
            "上方加分隔线",
            [750., 87., 125., 38.],
            13.5,
            INK,
            false,
            Left,
        );
    } else {
        g.text(
            "保存空侧栏后，点右边的「＋」可重新添加图标。",
            [328., 63., 530., 49.],
            15.,
            QUIET,
            false,
            Left,
        )
    }
    g.line(328., 188., 868., 188., RULE, 1.);
    g.text(
        if e.replacing {
            "选择替换应用"
        } else {
            "添加应用"
        },
        [328., 199., 238., 40.],
        21.,
        INK,
        true,
        Left,
    );
    let count = if e.loading.is_some() {
        "正在读取…".into()
    } else {
        format!("{} 个结果", e.filtered.len())
    };
    g.text(&count, [540., 201., 178., 37.], 13., QUIET, false, Right);
    input(g, QUERY, focus == 2);
    if e.filtered.is_empty() {
        g.text(
            if e.loading.is_some() {
                "正在读取本机应用…"
            } else {
                "没有匹配结果，试试其他名称或从文件添加。"
            },
            [328., 357., 540., 81.],
            15.,
            QUIET,
            false,
            Center,
        )
    }
    for (row, &j) in e.filtered.iter().skip(e.from).take(RIGHT).enumerate() {
        let p = &e.available[j];
        let i = e.from + row;
        let pinned = crate::catalog::position(&e.pins, p).is_some();
        let y = 301. + 46. * row as f32;
        if hot == App(i) || e.result == Some(i) {
            g.rect(328., y + 1., 524., 44., 8., 0xfff1e6e7)
        }
        if let Some(img) = e.images.get(&p.id) {
            g.draw(img, 340., y + 8., 30., 30.)
        }
        g.text(&p.name, [381., y, 360., 46.], 14., INK, false, Left);
        let text = if pinned {
            "已添加"
        } else if e.replacing {
            "替换"
        } else {
            "＋ 添加"
        };
        g.text(
            text,
            [739., y, 101., 46.],
            13.5,
            if pinned { QUIET } else { ACCENT },
            !pinned,
            Right,
        );
        g.line(341., y + 46., 842., y + 46., RULE, 1.);
    }
    track(g, RTRACK, e.from, e.filtered.len(), RIGHT, false);
    g.line(300., 589., 896., 589., RULE, 1.);
    g.text(
        &e.notice,
        [423., 605., 232., 39.],
        12.8,
        if e.error { RED } else { QUIET },
        false,
        Left,
    );
    for (id, r) in BUTTONS {
        let label = match id {
            Up => "上移",
            Down => "下移",
            Remove => "移除",
            Replace => {
                if e.replacing {
                    "取消替换"
                } else {
                    "替换应用"
                }
            }
            Image => "更换图标…",
            Clear if enabled(e, id) => "还原图标",
            Files => {
                if e.replacing {
                    "从文件替换…"
                } else {
                    "从文件添加…"
                }
            }
            Reset => "恢复默认",
            Cancel => "取消",
            Save => "保存",
            _ => continue,
        };
        if e.current().is_none() && matches!(id, Image | Replace) {
            continue;
        }
        button(g, label, r, id, hot, enabled(e, id));
    }
}
pub fn paint_city(g: &Canvas, c: &Cities, hot: Hit, focus: bool) {
    g.clear(PAPER);
    g.text("选择天气城市", [22., 8., 204., 42.], 20., INK, true, Left);
    g.text(
        &format!("当前  ·  {}", c.active),
        [219., 10., 190., 40.],
        13.,
        QUIET,
        false,
        Right,
    );
    input(g, LOCATION, focus);
    g.text(&c.note, [23., 100., 387., 36.], 12.7, QUIET, false, Left);
    for (row, p) in c.list.iter().skip(c.from).take(CITY).enumerate() {
        let i = c.from + row;
        let y = 138. + 36. * row as f32;
        if i == c.index || hot == Town(i) {
            g.rect(
                22.,
                y + 1.,
                369.,
                34.,
                7.,
                if i == c.index { 0xffeadde2 } else { 0xfff4ecec },
            )
        }
        g.text(
            &p.title(),
            [33., y, 349., 36.],
            14.,
            INK,
            i == c.index,
            Left,
        );
    }
    track(g, CTRACK, c.from, c.list.len(), CITY, false);
    g.line(22., 328., 409., 328., RULE, 1.);
    g.text(
        "数据来自 Open-Meteo",
        [22., 336., 165., 20.],
        12.,
        QUIET,
        false,
        Left,
    );
    g.text(
        "只使用城市级位置",
        [22., 355., 165., 20.],
        12.,
        QUIET,
        false,
        Left,
    );
    for (id, r) in CITY_BUTTONS {
        let label = match id {
            Search => "搜索",
            Use => "使用此城市",
            _ => "取消",
        };
        button(
            g,
            label,
            r,
            id,
            hot,
            (id != Use || !c.list.is_empty()) && (id != Search || c.lookup.is_none()),
        )
    }
}
