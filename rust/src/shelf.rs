use crate::{
    catalog::{Link, shown_file},
    geometry::{Rect, Screen, inside},
    graphics::{Align, Shape, rgb},
    theme::Theme,
    win::{self, Layer},
};
use anyhow::Result;
use std::{
    cmp::Reverse,
    fs,
    path::{Path, PathBuf},
};
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    UI::Input::KeyboardAndMouse::*,
};

#[derive(PartialEq, Eq)]
enum Kind {
    Folder,
    Document,
    All,
}
struct Row {
    path: PathBuf,
    label: String,
    rect: [f32; 4],
    kind: Kind,
}
pub struct Shelf {
    pub layer: Layer,
    rows: Vec<Row>,
    scale: f32,
    area: Rect,
    folders: usize,
    files: usize,
    top: f32,
    height: f32,
    hot: Option<usize>,
    press: Option<usize>,
    tip: Option<Layer>,
    since: u64,
    focus_at_open: HWND,
    pub dirty: bool,
}
fn priority(p: &Path) -> usize {
    let name = p
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    ["project", "组会", "网盘", "game"]
        .iter()
        .position(|s| *s == name)
        .unwrap_or(4)
}
impl Shelf {
    pub fn new(
        dir: &Path,
        pins: &[Link],
        screen: Screen,
        dock_scale: f32,
        anchor: i32,
    ) -> Result<Self> {
        let entries = fs::read_dir(dir)?.flatten().map(|x| x.path()).filter(|p| {
            shown_file(p)
                && !pins.iter().filter_map(Link::path).any(|q| {
                    q.to_string_lossy()
                        .eq_ignore_ascii_case(&p.to_string_lossy())
                })
        });
        let (mut dirs, mut docs): (Vec<_>, Vec<_>) = entries.partition(|p| p.is_dir());
        dirs.sort_by_cached_key(|p| (priority(p), p.clone()));
        docs.sort_by_cached_key(|p| Reverse(p.metadata().and_then(|s| s.modified()).ok()));
        let (folders, files) = (dirs.len(), docs.len());
        let mut rows = vec![];
        let label = |p: &Path| {
            p.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        };
        for (i, path) in dirs.into_iter().take(6).enumerate() {
            let rect = [
                16. + 173. * (i % 2) as f32,
                61. + 53. * (i / 2) as f32,
                165.,
                45.,
            ];
            rows.push(Row {
                rect,
                label: label(&path),
                path,
                kind: Kind::Folder,
            });
        }
        let top = 70. + rows.len().div_ceil(2) as f32 * 53.;
        let mut y = top + 32.;
        for path in docs.into_iter().take(7) {
            rows.push(Row {
                rect: [12., y, 346., 44.],
                label: label(&path),
                path,
                kind: Kind::Document,
            });
            y += 46.;
        }
        if files == 0 {
            y += 35.
        }
        rows.push(Row {
            rect: [12., y + 12., 346., 42.],
            label: "打开桌面文件夹".into(),
            path: dir.to_owned(),
            kind: Kind::All,
        });
        let height = y + 66.;
        let area = screen.work;
        let scale = screen
            .factor()
            .min((area.h - 32) as f32 / height)
            .min((area.w as f32 - 140. * dock_scale) / 370.);
        let w = (370. * scale).ceil() as i32;
        let mut rect = Rect::new(
            area.right() - (103. * dock_scale).round() as i32 - w,
            anchor - (76. * scale) as i32,
            w,
            (height * scale).ceil() as i32,
        );
        rect.fit(area, 12);
        let layer = Layer::new("潮汐 · 桌面文件", rect, true, false, false)?;
        Ok(Self {
            layer,
            rows,
            folders,
            files,
            scale,
            area,
            top,
            height,
            hot: None,
            press: None,
            tip: None,
            since: 0,
            focus_at_open: win::foreground(),
            dirty: true,
        })
    }
    pub fn paint(&mut self, t: Theme) -> Result<()> {
        if !self.dirty {
            return Ok(());
        }
        {
            let g = self.layer.buf.canvas()?;
            g.clear(0);
            g.scale(self.scale);
            let panel = Shape::round(0.7, 0.7, 368.6, self.height - 1.4, 20.);
            g.fill(&panel, t.paper);
            g.stroke(&panel, t.rule, 1.4);
            g.text(
                "桌面文件",
                [18., 12., 170., 39.],
                19.,
                t.ink,
                true,
                Align::Left,
            );
            let count = if self.folders > 6 {
                "前 6 个文件夹".into()
            } else {
                format!("共 {} 个文件夹", self.folders)
            };
            g.text(
                &count,
                [225., 16., 125., 32.],
                12.,
                t.hint,
                false,
                Align::Right,
            );
            let count = if self.files > 7 {
                format!("最近修改 · 7 / {}", self.files)
            } else {
                format!("文件  ·  {}", self.files)
            };
            g.text(
                &count,
                [18., self.top - 3., 300., 28.],
                13.,
                t.hint,
                true,
                Align::Left,
            );
            if self.files == 0 {
                g.text(
                    "暂无散放的文件",
                    [18., self.top + 30., 300., 30.],
                    14.,
                    t.hint,
                    false,
                    Align::Left,
                )
            }
            for (i, r) in self.rows.iter().enumerate() {
                let [left, top, w, h] = r.rect;
                let x = left + 12.;
                let cy = top + h / 2.;
                let hot = Some(i) == self.hot;
                if hot || r.kind == Kind::Folder {
                    g.rect(left, top, w, h, 10., if hot { t.pressed } else { t.hover });
                }
                match r.kind {
                    Kind::All => {
                        g.line(20., top - 6., 350., top - 6., t.rule, 1.);
                        g.text(
                            &r.label,
                            [x - 4., top, 275., h],
                            14.,
                            t.accent,
                            true,
                            Align::Left,
                        );
                        for (x1, y1) in [(325., cy), (334., cy - 6.), (334., cy + 6.)] {
                            g.line(x1, y1, 340., cy, t.accent, 1.8)
                        }
                    }
                    Kind::Folder => {
                        g.rect(x, cy - 10., 13., 8., 3., rgb(0xf7a935));
                        g.rect(x, cy - 7., 25., 17., 3., rgb(0xf7a935));
                        g.rect(x, cy - 4., 25., 15., 3., rgb(0xffdb7c));
                        g.text(
                            &r.label,
                            [x + 34., top, w - 54., h],
                            15.,
                            t.ink,
                            false,
                            Align::Left,
                        );
                    }
                    Kind::Document => {
                        let ext = r
                            .path
                            .extension()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_lowercase();
                        let (fg, mark) = match ext.as_str() {
                            "docx" | "doc" => (0x256bca, "W"),
                            "pptx" | "ppt" => (0xc55334, "P"),
                            "xlsx" | "xls" => (0x178064, "X"),
                            "pdf" => (0xcf4544, "PDF"),
                            _ => (0x467d98, "···"),
                        };
                        g.rect(x, cy - 13., 27., 27., 6., rgb(fg));
                        g.text(
                            mark,
                            [x - 1., cy - 13., 29., 27.],
                            if mark.len() == 1 { 14. } else { 10. },
                            rgb(0xffffff),
                            true,
                            Align::Center,
                        );
                        g.text(
                            &r.label,
                            [x + 37., top, w - 55., h],
                            14.,
                            t.ink,
                            false,
                            Align::Left,
                        );
                    }
                }
            }
        }
        self.layer.update()?;
        if !self.layer.window.visible() {
            self.layer.window.active();
            self.focus_at_open = win::foreground();
        }
        self.dirty = false;
        Ok(())
    }
    fn hit(&self, p: POINT) -> Option<usize> {
        let (x, y) = self.layer.rect.local(p, self.scale);
        self.rows.iter().position(|r| inside(r.rect, x, y))
    }
    fn select(&mut self, i: Option<usize>, now: u64) {
        if self.hot != i {
            self.hot = i;
            self.tip = None;
            self.since = now;
            self.dirty = true;
        }
    }
    pub fn hover(&mut self, pt: POINT, now: u64) {
        self.select(self.hit(pt), now)
    }
    pub fn tooltip(&mut self, t: Theme, now: u64) -> Result<()> {
        let Some(i) = self.hot else { return Ok(()) };
        let row = &self.rows[i];
        if self.tip.is_some() || row.kind == Kind::All || now < self.since + 450 {
            return Ok(());
        }
        let s = self.scale;
        let w = (self.layer.buf.canvas()?.measure(&row.label, 14.) + 28.)
            .min((self.area.w - 24) as f32 / s);
        let width = (w * s).ceil() as i32;
        let mut rect = Rect::new(
            self.layer.rect.x - width - 6,
            self.layer.rect.y + (row.rect[1] * s) as i32,
            width,
            (36. * s).ceil() as i32,
        );
        rect.fit(self.area, 8);
        let mut tip = Layer::new("潮汐 · 文件名", rect, true, true, true)?;
        {
            let g = tip.buf.canvas()?;
            g.clear(0);
            g.scale(s);
            g.rect(0., 0., w, 36., 8., t.paper);
            g.text(
                &row.label,
                [7., 0., w - 14., 36.],
                14.,
                t.ink,
                false,
                Align::Center,
            );
        }
        tip.update()?;
        tip.window.show(true);
        self.tip = Some(tip);
        Ok(())
    }
    pub fn press(&mut self, p: POINT) {
        self.press = self.hit(p)
    }
    pub fn release(&mut self, p: POINT) -> Option<PathBuf> {
        let index = self.press.take()?;
        (self.hit(p) == Some(index)).then(|| self.rows[index].path.clone())
    }
    pub fn key(&mut self, k: u16, now: u64) -> Option<PathBuf> {
        let n = self.rows.len();
        match k {
            VK_RETURN | VK_SPACE => return self.hot.map(|i| self.rows[i].path.clone()),
            VK_UP | VK_LEFT => self.select(Some((self.hot.unwrap_or(0) + n - 1) % n), now),
            VK_TAB | VK_DOWN | VK_RIGHT => {
                self.select(Some((self.hot.unwrap_or(n - 1) + 1) % n), now)
            }
            _ => (),
        }
        None
    }
    pub fn lost(&mut self, p: POINT, dock: bool) -> bool {
        let h = win::foreground();
        if h == self.layer.window.0 {
            self.focus_at_open = h
        }
        (!h.is_null() && h != self.focus_at_open)
            || (!dock
                && !self.layer.rect.contains(p)
                && (win::down(VK_LBUTTON) || win::down(VK_RBUTTON)))
    }
}
