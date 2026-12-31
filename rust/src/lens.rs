//! Right-edge magnification. Solve in resting coordinates so the hovered icon
//! stays under the pointer while both neighbours move out of its way.
use crate::{
    geometry::{Rect, Screen},
    graphics::{Align, Bitmap, Shape, alpha},
    icon::Item,
    theme::Theme,
};
use anyhow::Result;
use std::f32::consts::PI;
use windows_sys::Win32::Foundation::POINT;

const BASE: f32 = 50.;
const GAP: f32 = 11.;
const SPLIT: f32 = 16.;
const PAD: f32 = 12.;
const GLASS: f32 = 76.;
const INSET: f32 = 11.;
const LINE: f32 = INSET + 13.;
const WIDTH: f32 = 300.;
pub const EDGE: f32 = INSET + GLASS;
const COUNT: usize = 19;

pub struct Page {
    pub start: usize,
    pub total: usize,
    pub count: usize,
    pub extra: Option<Item>,
}
impl Page {
    pub fn new(count: usize, index: usize) -> Result<Self> {
        let total = if count <= COUNT + 1 {
            1
        } else {
            count.div_ceil(COUNT)
        };
        let page = index.min(total - 1);
        let start = page * COUNT;
        let extra = if count == 0 {
            Some(Item::control("管理图标".into(), "add")?)
        } else if total > 1 {
            Some(Item::control(
                format!("下一页  ·  {} / {total}", page + 1),
                "next",
            )?)
        } else {
            None
        };
        Ok(Self {
            start,
            total,
            count: if total > 1 {
                (count - start).min(COUNT)
            } else {
                count
            },
            extra,
        })
    }
    pub fn number(&self) -> usize {
        self.start / COUNT
    }
    pub fn for_focus(n: usize) -> usize {
        n / COUNT
    }
    pub fn visible<'a>(&'a self, items: &'a [Item]) -> Vec<&'a Item> {
        items[self.start..self.start + self.count]
            .iter()
            .chain(self.extra.iter())
            .collect()
    }
    pub fn actual(&self, i: usize) -> Option<usize> {
        (i < self.count).then_some(i + self.start)
    }
}
#[derive(Clone, Copy, Default)]
struct Cell {
    rest: f32,
    center: f32,
    size: f32,
    split: bool,
}

pub struct Lens {
    pub rect: Rect,
    pub scale: f32,
    cells: Vec<Cell>,
    rest: f32,
    length: f32,
    pub hot: Option<usize>,
    pub down: Option<usize>,
    progress: f32,
    zoom: f32,
    hovered: bool,
    position: f32,
    opened: u64,
    revealed_until: u64,
    last: u64,
    pub dirty: bool,
}
impl Lens {
    pub fn new(screen: Screen, items: &[&Item], now: u64) -> Self {
        let mut offset = PAD;
        let mut cells = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let split = i > 0 && item.split;
            if split {
                offset += SPLIT
            }
            cells.push(Cell {
                rest: offset + BASE / 2.,
                split,
                ..Cell::default()
            });
            offset += BASE + GAP;
        }
        let rest = offset - GAP + PAD;
        for c in &mut cells {
            c.rest -= rest / 2.
        }
        let length = rest + 160.;
        let work = screen.work;
        let scale = screen
            .factor()
            .min((work.h - 28) as f32 / length)
            .min(work.h as f32 * 0.728 / rest);
        let w = (scale * WIDTH).ceil() as i32;
        let h = (scale * length).ceil() as i32;
        let rect = Rect::new(work.right() - w, work.y + (work.h - h) / 2, w, h);
        let mut lens = Self {
            rect,
            scale,
            cells,
            rest,
            length: rest,
            hot: None,
            down: None,
            progress: 1.,
            zoom: 0.,
            hovered: false,
            position: 0.,
            opened: now,
            revealed_until: now,
            last: now,
            dirty: true,
        };
        lens.layout(0., 0.);
        lens
    }
    fn layout(&mut self, x: f32, weight: f32) -> f32 {
        self.length = self.rest;
        for c in &mut self.cells {
            let d = (c.rest - x).abs() / 146.;
            c.size = BASE
                + if d >= 1. {
                    0.
                } else {
                    20.5 * weight * (1. + (d * PI).cos())
                };
            self.length += c.size - BASE
        }
        let mut cursor = PAD - self.length / 2.;
        for c in &mut self.cells {
            if c.split {
                cursor += SPLIT
            }
            c.center = cursor + c.size / 2.;
            cursor += c.size + GAP;
        }
        let i = self.cells.partition_point(|c| c.rest <= x);
        if i == 0 || i == self.cells.len() {
            let c = self.cells[i.saturating_sub(1)];
            return c.center + x - c.rest;
        }
        let a = self.cells[i - 1];
        let b = self.cells[i];
        a.center + (x - a.rest) * (b.center - a.center) / (b.rest - a.rest)
    }
    fn arrange(&mut self, mouse: f32, zoom: f32) {
        self.zoom = zoom;
        if zoom < 0.001 {
            self.layout(0., 0.);
            return;
        }
        let mut hi = self.rest / 2. + 80.;
        let mut lo = -hi;
        for _ in 0..14 {
            let mid = (lo + hi) / 2.;
            if self.layout(mid, zoom) < mouse {
                lo = mid
            } else {
                hi = mid
            }
        }
        self.layout((lo + hi) / 2., zoom);
    }
    fn coord(&self, p: POINT) -> (f32, f32) {
        (
            ((p.y - self.rect.y) as f32 - self.rect.h as f32 / 2.) / self.scale,
            (self.rect.right() - p.x) as f32 / self.scale,
        )
    }
    pub fn anchor(&self, i: usize) -> i32 {
        self.rect.center_y() + (self.cells[i].rest * self.scale).round() as i32
    }
    pub fn hit(&self, p: POINT) -> Option<usize> {
        let (x, y) = self.coord(p);
        if self.progress < 0.82 || !(INSET..=LINE + 103.).contains(&y) {
            return None;
        }
        self.cells.iter().position(|c| {
            (x - c.center).abs() <= (c.size + GAP) / 2. && y <= EDGE.max(LINE + c.size + 6.)
        })
    }
    pub fn pop(&mut self, time: u64) {
        self.opened = time;
        self.dirty = true
    }
    pub fn tick(&mut self, p: POINT, now: u64, hide: bool, in_menu: bool) -> bool {
        let dt = now.saturating_sub(self.last).clamp(1, 32) as f32 * 0.001;
        self.last = now;
        let (x, y) = self.coord(p);
        let wake = x.abs() < 80. && (0.0..14.).contains(&y);
        let over = self.progress > 0.85
            && ((x.abs() < self.length / 2. + 2. && (INSET - 1.0..=EDGE).contains(&y))
                || self.hit(p).is_some());
        let keep = self.hovered
            && (INSET - 4.0..LINE + 101.).contains(&y)
            && x.abs() < self.length / 2. + 5.;
        let active = (over || keep) && !in_menu;
        if wake
            || active
            || in_menu
            || (self.progress < 1.
                && now < self.revealed_until
                && x.abs() < self.rest / 2.
                && (0.0..=EDGE).contains(&y))
        {
            self.revealed_until = now + 750
        }
        let to =
            if hide && now > self.revealed_until && now > self.opened + 9500 && self.down.is_none()
            {
                0.
            } else {
                1.
            };
        let ease = |v: f32, end: f32, rate: f32| {
            let n = end + (v - end) * (-dt * rate).exp();
            if (n - end).abs() < 0.005 { end } else { n }
        };
        if self.progress != to {
            self.progress = ease(self.progress, to, 21.);
            self.dirty = true;
        }
        let z = if active { 1. } else { 0. };
        if self.zoom != z || (active && (self.position - x).abs() > 0.01) {
            if active {
                self.position = x
            }
            self.arrange(
                self.position,
                ease(self.zoom, z, if active { 28. } else { 22. }),
            );
            self.dirty = true;
        }
        self.hovered = active;
        let hot = if active { self.hit(p) } else { None };
        if hot != self.hot {
            self.hot = hot;
            self.dirty = true
        }
        self.progress != to || self.zoom != z || active || wake
    }
}

impl Lens {
    pub fn paint(&self, buf: &mut Bitmap, items: &[&Item], t: Theme) -> Result<()> {
        let g = buf.canvas()?;
        g.clear(0);
        if self.zoom > 0. && self.zoom < 1. {
            g.fast()
        }
        g.translate(self.rect.w as f32, self.rect.h as f32 / 2.);
        g.scale(self.scale);
        let p = self.progress;
        if p < 0.999 {
            let h = 84. + 24. * p;
            g.rect(
                -7.,
                -h / 2. - 1.,
                5.,
                h + 2.,
                2.5,
                alpha(t.accent, (195. * (1. - p)) as u8),
            );
            g.rect(
                -6.,
                -h / 2.,
                3.,
                h,
                1.5,
                alpha(t.paper, (242. * (1. - p)) as u8),
            );
            if p < 0.002 {
                return Ok(());
            }
            g.clip(-WIDTH, -self.rest / 2. - 80., WIDTH - 8., self.rest + 160.);
        }
        g.translate((EDGE + 11.) * (1. - p), 0.);
        let left = -EDGE;
        let top = -self.length / 2.;
        for k in 1..=8 {
            let i = k as f32;
            g.rect(
                left - i + 1.,
                top - i + 3.,
                GLASS + 2. * i,
                self.length + 2. * i,
                25. + i,
                alpha(0x020a16, 14 - k),
            );
        }
        let bar = Shape::round(left, top, GLASS, self.length, 25.);
        g.gradient(&bar, t.glass_top, t.glass_base);
        g.stroke(&bar, alpha(t.edge, 168), 1.2);
        g.stroke(
            &Shape::round(left + 1., top + 1., GLASS - 2., self.length - 2., 24.),
            alpha(t.edge, 55),
            1.1,
        );
        for (i, (c, item)) in self.cells.iter().zip(items).enumerate() {
            let cy = c.center;
            if c.split {
                let dy = cy - c.size / 2. - (GAP + SPLIT) / 2.;
                g.line(
                    left + 14.,
                    dy,
                    left + GLASS - 14.,
                    dy,
                    alpha(t.mark, 109),
                    1.1,
                );
            }
            let size = if self.down == Some(i) {
                c.size * 0.91
            } else {
                c.size
            };
            let x = -LINE - (c.size - BASE) * 0.10 - (c.size + size) * 0.5;
            g.rect(
                x + size * 0.033,
                cy - size * 0.418,
                size * 0.934,
                size * 0.932,
                size * 0.24,
                alpha(0x020713, 64),
            );
            g.draw(&item.icon, x, cy - size / 2., size, size);
            if item.window != 0 {
                g.dot(left + GLASS - 6.65, cy, 4.3, t.accent)
            }
        }
        if let Some(i) = self.hot
            && self.zoom > 0.5
            && p > 0.98
        {
            let cell = self.cells[i];
            let label = &items[i].name;
            let w = (WIDTH - LINE - cell.size - 20.).min(g.measure(label, 13.) + 24.);
            let x = -LINE - cell.size - 15. - w;
            let y = cell.center - 15.5;
            let tag = Shape::round(x, y, w, 31., 10.);
            g.fill(&tag, alpha(t.paper, 249));
            g.stroke(&tag, alpha(t.rule, 180), 1.);
            g.text(
                label,
                [x + 4., y, w - 8., 31.],
                13.,
                t.ink,
                false,
                Align::Center,
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{coast::Phase, graphics::Engine};
    #[test]
    fn edges_clicks_hide_and_pages() -> Result<()> {
        let _gdip = Engine::start()?;
        let items = (0..41)
            .map(|i| Item::control(i.to_string(), if i % 3 == 0 { "next" } else { "add" }))
            .collect::<Result<Vec<_>>>()?;
        for n in [0, 1, 16, 19, 20, 21, 38, 40, 41] {
            let first = Page::new(n, 0)?;
            let mut count = 0;
            for number in 0..first.total {
                let page = Page::new(n, number)?;
                let visible = page.visible(&items[..n]);
                assert!((1..=20).contains(&visible.len()));
                count += page.count;
                for (left, height, dpi) in [(0, 1392, 96), (2560, 1528, 144), (-1600, 728, 120)] {
                    let area = Rect::new(left, 0, 1600, height);
                    let screen = Screen {
                        bounds: area,
                        work: area,
                        dpi,
                        primary: left == 0,
                    };
                    let mut lens = Lens::new(screen, &visible, 0);
                    assert!(area.covers(lens.rect));
                    assert_eq!(lens.rect.right(), area.right());
                    for i in 0..visible.len() {
                        let p = POINT {
                            x: area.right() - (50. * lens.scale).round() as i32,
                            y: lens.anchor(i),
                        };
                        lens.arrange(lens.coord(p).0, 1.);
                        assert_eq!(lens.hit(p), Some(i));
                        assert!(lens.cells[i].size >= 80.);
                        assert!(
                            lens.cells
                                .iter()
                                .all(|c| (c.center.abs() + c.size / 2.) * lens.scale
                                    < lens.rect.h as f32 / 2.)
                        );
                    }
                    let mut clock = 10000;
                    for _ in 0..28 {
                        clock += 24;
                        lens.tick(POINT { x: left, y: 10 }, clock, true, false);
                    }
                    assert_eq!(lens.progress, 0.);
                    for _ in 0..28 {
                        clock += 24;
                        lens.tick(
                            POINT {
                                x: area.right() - 1,
                                y: height / 2,
                            },
                            clock,
                            true,
                            false,
                        );
                    }
                    assert_eq!(lens.progress, 1.);
                }
            }
            assert_eq!(count, n);
        }
        let s = Screen {
            bounds: Rect::new(0, 0, 2560, 1440),
            work: Rect::new(0, 0, 2560, 1392),
            dpi: 96,
            primary: true,
        };
        let refs: Vec<_> = items[..16].iter().collect();
        let lens = Lens::new(s, &refs, 0);
        let mut buf = Bitmap::new(lens.rect.w, lens.rect.h)?;
        lens.paint(&mut buf, &refs, Phase::Day.theme())?;
        assert!(buf.data().as_chunks::<4>().0.iter().any(|x| x[3] > 235));
        Ok(())
    }
}
