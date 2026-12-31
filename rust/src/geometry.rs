use windows_sys::Win32::Foundation::{POINT, RECT};
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(self) -> i32 {
        self.y + self.h
    }
    pub fn center_y(self) -> i32 {
        self.y + self.h / 2
    }
    pub fn contains(self, pt: POINT) -> bool {
        pt.x >= self.x && pt.y >= self.y && pt.x < self.right() && pt.y < self.bottom()
    }
    pub fn intersects(self, r: Rect) -> bool {
        r.x < self.right() && r.right() > self.x && r.y < self.bottom() && r.bottom() > self.y
    }
    pub fn covers(self, r: Rect) -> bool {
        self.x <= r.x && self.y <= r.y && self.right() >= r.right() && self.bottom() >= r.bottom()
    }
    pub fn local(self, p: POINT, scale: f32) -> (f32, f32) {
        ((p.x - self.x) as f32 / scale, (p.y - self.y) as f32 / scale)
    }
    pub fn fit(&mut self, area: Rect, margin: i32) {
        self.x = self
            .x
            .min(area.right() - margin - self.w)
            .max(area.x + margin);
        self.y = self
            .y
            .min(area.bottom() - margin - self.h)
            .max(area.y + margin)
    }
}
impl From<RECT> for Rect {
    fn from(r: RECT) -> Self {
        Self::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Screen {
    pub bounds: Rect,
    pub work: Rect,
    pub dpi: u32,
    pub primary: bool,
}
impl Screen {
    pub fn factor(self) -> f32 {
        self.dpi as f32 / 96.
    }
}
pub fn inside(rect: [f32; 4], x: f32, y: f32) -> bool {
    let [l, t, w, h] = rect;
    x >= l && y >= t && x < l + w && y < t + h
}
