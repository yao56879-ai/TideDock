//! Premultiplied BGRA surfaces shared between GDI+ and UpdateLayeredWindow.
//! Every native resource has one owner. Graphics borrows its backing bitmap.
use crate::store::wide;
use anyhow::{Result, ensure};
use std::result::Result::Ok;
use std::{
    io,
    marker::PhantomData,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, SIZE},
    Graphics::{Gdi::*, GdiPlus::*},
    UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow},
};

pub struct Engine(usize);
impl Engine {
    pub fn start() -> Result<Self> {
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            DebugEventCallback: 0,
            SuppressBackgroundThread: 0,
            SuppressExternalCodecs: 1,
        };
        let mut token = 0;
        ensure!(
            unsafe { GdiplusStartup(&mut token, &input, null_mut()) } == 0,
            "无法启动 Windows 图形服务"
        );
        Ok(Self(token))
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        unsafe { GdiplusShutdown(self.0) }
    }
}

pub fn alpha(c: u32, a: u8) -> u32 {
    (c & 0xff_ffff) | ((a as u32) << 24)
}
pub fn rgb(c: u32) -> u32 {
    c | 0xff00_0000
}

fn info(w: i32, h: i32) -> BITMAPINFO {
    let mut info: BITMAPINFO = unsafe { zeroed() };
    info.bmiHeader = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as _,
        biWidth: w,
        biHeight: -h,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB,
        ..info.bmiHeader
    };
    info
}
pub struct Bitmap {
    pub w: i32,
    pub h: i32,
    dc: HDC,
    dib: HBITMAP,
    previous: HGDIOBJ,
    bits: *mut u8,
    image: *mut GpImage,
}
impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe {
            if !self.image.is_null() {
                GdipDisposeImage(self.image);
            }
            if !self.previous.is_null() {
                SelectObject(self.dc, self.previous);
            }
            if !self.dib.is_null() {
                DeleteObject(self.dib);
            }
            if !self.dc.is_null() {
                DeleteDC(self.dc);
            }
        }
    }
}
const PARGB32: i32 = 0xE200B;
impl Bitmap {
    pub fn new(w: i32, h: i32) -> Result<Self> {
        ensure!(
            w > 0 && h > 0 && i64::from(w) * i64::from(h) < 100_000_000,
            "画面尺寸异常"
        );
        unsafe {
            let mut b = Self {
                w,
                h,
                dc: CreateCompatibleDC(null_mut()),
                dib: null_mut(),
                previous: null_mut(),
                bits: null_mut(),
                image: null_mut(),
            };
            ensure!(!b.dc.is_null(), "无法创建绘图设备");
            let mut bits = null_mut();
            b.dib = CreateDIBSection(b.dc, &info(w, h), DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            ensure!(!b.dib.is_null() && !bits.is_null(), "无法创建绘图表面");
            b.bits = bits.cast();
            b.previous = SelectObject(b.dc, b.dib);
            let mut image = null_mut();
            ensure!(
                GdipCreateBitmapFromScan0(w, h, w * 4, PARGB32, b.bits, &mut image) == 0,
                "无法建立图形缓存"
            );
            b.image = image.cast();
            Ok(b)
        }
    }
    pub fn data(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.bits, (self.w * self.h * 4) as usize) }
    }
    fn pixels(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize) }
    }
    #[cfg(test)]
    pub fn opaque(&mut self) {
        // The classic EDIT control draws opaque RGB data and leaves alpha undefined.
        for pixel in self.pixels().as_chunks_mut::<4>().0 {
            pixel[3] = 255
        }
    }
    pub fn png(&self) -> Result<Vec<u8>> {
        let mut pixels = self.data().to_vec();
        for p in pixels.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
            let a = p[3] as u32;
            if a > 0 && a < 255 {
                for v in &mut p[..3] {
                    *v = ((*v as u32 * 255 + a / 2) / a).min(255) as u8
                }
            }
        }
        let mut bytes = vec![];
        {
            let mut enc = png::Encoder::new(&mut bytes, self.w as u32, self.h as u32);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header()?.write_image_data(&pixels)?;
        }
        Ok(bytes)
    }
    pub fn from_png(data: &[u8]) -> Result<Self> {
        let mut dec = png::Decoder::new(data);
        dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = dec.read_info()?;
        let (w, h) = reader.info().size();
        ensure!(w <= 2048 && h <= 2048, "图标分辨率过高");
        let mut decoded = vec![0; reader.output_buffer_size()];
        let frame = reader.next_frame(&mut decoded)?;
        let channels = frame.color_type.samples();
        let mut img = Self::new(w as i32, h as i32)?;
        for (p, src) in img
            .pixels()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(decoded.chunks_exact(channels))
        {
            let (r, g, b, a) = match *src {
                [r, g, b, a] => (r, g, b, a),
                [r, g, b] => (r, g, b, 255),
                [v, a] => (v, v, v, a),
                [v] => (v, v, v, 255),
                _ => anyhow::bail!("无法解析 PNG"),
            };
            let premul = |c: u8| ((c as u16 * a as u16 + 127) / 255) as u8;
            p.copy_from_slice(&[premul(b), premul(g), premul(r), a]);
        }
        Ok(img)
    }
    pub fn from_file(path: &std::path::Path) -> Result<Self> {
        // Render once and release the file handle so the source can be moved afterwards.
        unsafe {
            let mut image = null_mut();
            ensure!(
                GdipCreateBitmapFromFile(wide(path).as_ptr(), &mut image) == 0,
                "无法读取图片"
            );
            let raw = image.cast();
            let result = (|| -> Result<Self> {
                let (mut w, mut h) = (0u32, 0u32);
                GdipGetImageWidth(raw, &mut w);
                GdipGetImageHeight(raw, &mut h);
                ensure!(w > 0 && h > 0, "图像没有内容");
                let scale = 248. / w.max(h) as f32;
                let (w, h) = (w as f32 * scale, h as f32 * scale);
                let mut bitmap = Self::new(256, 256)?;
                {
                    let g = bitmap.canvas()?;
                    g.clear(0);
                    ensure!(
                        GdipDrawImageRect(g.raw, raw, (256. - w) / 2., (256. - h) / 2., w, h) == 0,
                        "转换图标失败"
                    );
                }
                Ok(bitmap)
            })();
            GdipDisposeImage(raw);
            result
        }
    }
    pub fn shell(path: &str) -> Result<Self> {
        let hb = crate::desktop::shell_bitmap(path)?.0;
        unsafe {
            let result = (|| -> Result<Self> {
                let mut spec: BITMAP = zeroed();
                ensure!(
                    GetObjectW(hb, size_of::<BITMAP>() as _, (&raw mut spec).cast()) != 0,
                    "无法读取图标"
                );
                let b = Self::new(spec.bmWidth, spec.bmHeight.abs())?;
                ensure!(
                    GetDIBits(
                        b.dc,
                        hb,
                        0,
                        b.h as _,
                        b.bits.cast(),
                        &mut info(b.w, b.h),
                        DIB_RGB_COLORS
                    ) != 0,
                    "图标读取失败"
                );
                Ok(b)
            })();
            DeleteObject(hb);
            result
        }
    }
    pub fn canvas(&mut self) -> Result<Canvas<'_>> {
        unsafe {
            let mut g = null_mut();
            ensure!(
                GdipGetImageGraphicsContext(self.image, &mut g) == 0,
                "无法启动绘制"
            );
            GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            GdipSetPixelOffsetMode(g, PixelOffsetModeHighQuality);
            GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
            GdipSetTextRenderingHint(g, TextRenderingHintAntiAliasGridFit);
            GdipSetPageUnit(g, UnitPixel);
            let mut family = null_mut();
            if GdipCreateFontFamilyFromName(
                wide("Microsoft YaHei UI").as_ptr(),
                null_mut(),
                &mut family,
            ) != 0
            {
                GdipGetGenericFontFamilySansSerif(&mut family);
            }
            Ok(Canvas {
                raw: g,
                family,
                _borrow: PhantomData,
            })
        }
    }
    pub fn present(&self, hwnd: HWND, x: i32, y: i32) -> Result<()> {
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        if unsafe {
            UpdateLayeredWindow(
                hwnd,
                null_mut(),
                &POINT { x, y },
                &SIZE {
                    cx: self.w,
                    cy: self.h,
                },
                self.dc,
                &POINT { x: 0, y: 0 },
                0,
                &blend,
                ULW_ALPHA,
            )
        } == 0
        {
            return Err(io::Error::last_os_error().into());
        }
        Ok(())
    }
    pub fn dc(&self) -> HDC {
        self.dc
    }
}

pub struct Shape(*mut GpPath);
impl Shape {
    pub fn close(&self) {
        unsafe {
            GdipClosePathFigure(self.0);
        }
    }
    pub fn new() -> Self {
        let mut p = null_mut();
        unsafe {
            GdipCreatePath(FillModeAlternate, &mut p);
        }
        Self(p)
    }
    pub fn round(x: f32, y: f32, w: f32, h: f32, r: f32) -> Self {
        let p = Self::new();
        let d = (r * 2.).min(w).min(h);
        unsafe {
            if d <= 0. {
                GdipAddPathRectangle(p.0, x, y, w, h);
            } else {
                for (a, b, ang) in [
                    (x, y, 180.),
                    (x + w - d, y, 270.),
                    (x + w - d, y + h - d, 0.),
                    (x, y + h - d, 90.),
                ] {
                    GdipAddPathArc(p.0, a, b, d, d, ang, 90.);
                }
                GdipClosePathFigure(p.0);
            }
        }
        p
    }
    pub fn line(&self, x: f32, y: f32, x2: f32, y2: f32) {
        unsafe {
            GdipAddPathLine(self.0, x, y, x2, y2);
        }
    }
    pub fn bez(&self, b: [f32; 8]) {
        unsafe {
            GdipAddPathBezier(self.0, b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]);
        }
    }
    pub fn arc(&self, rect: [f32; 4], from: f32, span: f32) {
        unsafe {
            GdipAddPathArc(self.0, rect[0], rect[1], rect[2], rect[3], from, span);
        }
    }
    pub fn oval(&self, x: f32, y: f32, w: f32, h: f32) {
        unsafe {
            GdipAddPathEllipse(self.0, x, y, w, h);
        }
    }
    pub fn add(&self, other: &Self) {
        unsafe {
            GdipAddPathPath(self.0, other.0, 0);
        }
    }
    pub fn shift(&self, x: f32, y: f32, flip: bool) {
        unsafe {
            let mut m = null_mut();
            let s = if flip { -1. } else { 1. };
            GdipCreateMatrix2(s, 0., 0., s, x, y, &mut m);
            GdipTransformPath(self.0, m);
            GdipDeleteMatrix(m);
        }
    }
    pub fn bounds(&self) -> (f32, f32, f32, f32) {
        unsafe {
            let mut b = zeroed();
            GdipGetPathWorldBounds(self.0, &mut b, null(), null());
            (b.X, b.Y, b.Width, b.Height)
        }
    }
}
impl Drop for Shape {
    fn drop(&mut self) {
        unsafe {
            GdipDeletePath(self.0);
        }
    }
}

pub struct Canvas<'a> {
    raw: *mut GpGraphics,
    family: *mut GpFontFamily,
    _borrow: PhantomData<&'a mut Bitmap>,
}
impl Drop for Canvas<'_> {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteFontFamily(self.family);
            GdipDeleteGraphics(self.raw);
        }
    }
}
#[derive(Clone, Copy)]
pub enum Align {
    Left,
    Center,
    Right,
}
impl Canvas<'_> {
    pub fn clear(&self, c: u32) {
        unsafe {
            GdipGraphicsClear(self.raw, c);
        }
    }
    pub fn translate(&self, x: f32, y: f32) {
        unsafe {
            GdipTranslateWorldTransform(self.raw, x, y, MatrixOrderPrepend);
        }
    }
    pub fn scale(&self, dpi: f32) {
        unsafe {
            GdipScaleWorldTransform(self.raw, dpi, dpi, MatrixOrderPrepend);
        }
    }
    pub fn save(&self) -> u32 {
        let mut state = 0;
        unsafe {
            GdipSaveGraphics(self.raw, &mut state);
        }
        state
    }
    pub fn restore(&self, state: u32) {
        unsafe {
            GdipRestoreGraphics(self.raw, state);
        }
    }
    pub fn clip(&self, x: f32, y: f32, w: f32, h: f32) {
        unsafe {
            GdipSetClipRect(self.raw, x, y, w, h, CombineModeIntersect);
        }
    }
    pub fn fast(&self) {
        unsafe {
            GdipSetInterpolationMode(self.raw, InterpolationModeBilinear);
        }
    }
    pub fn draw(&self, b: &Bitmap, x: f32, y: f32, w: f32, h: f32) {
        unsafe {
            GdipDrawImageRect(self.raw, b.image, x, y, w, h);
        }
    }
    pub fn fill(&self, p: &Shape, c: u32) {
        unsafe {
            let mut brush = null_mut();
            GdipCreateSolidFill(c, &mut brush);
            GdipFillPath(self.raw, brush.cast(), p.0);
            GdipDeleteBrush(brush.cast());
        }
    }
    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: u32) {
        self.fill(&Shape::round(x, y, w, h, r), c)
    }
    pub fn dot(&self, x: f32, y: f32, d: f32, c: u32) {
        let p = Shape::new();
        p.oval(x - d / 2., y - d / 2., d, d);
        self.fill(&p, c);
    }
    pub fn gradient(&self, p: &Shape, top: u32, base: u32) {
        let (x, y, w, h) = p.bounds();
        unsafe {
            let mut brush = null_mut();
            GdipCreateLineBrush(
                &PointF { X: x, Y: y - 1. },
                &PointF {
                    X: x + w * 0.1,
                    Y: y + h + 1.,
                },
                top,
                base,
                WrapModeTileFlipXY,
                &mut brush,
            );
            GdipFillPath(self.raw, brush.cast(), p.0);
            GdipDeleteBrush(brush.cast());
        }
    }
    pub fn stroke(&self, p: &Shape, c: u32, weight: f32) {
        unsafe {
            let mut pen = null_mut();
            GdipCreatePen1(c, weight, UnitWorld, &mut pen);
            GdipSetPenLineCap197819(pen, LineCapRound, LineCapRound, DashCapRound);
            GdipSetPenLineJoin(pen, LineJoinRound);
            GdipDrawPath(self.raw, pen, p.0);
            GdipDeletePen(pen);
        }
    }
    pub fn line(&self, x: f32, y: f32, xx: f32, yy: f32, c: u32, weight: f32) {
        let p = Shape::new();
        p.line(x, y, xx, yy);
        self.stroke(&p, c, weight);
    }
    pub fn letters(&self, text: &str, size: f32) -> Shape {
        let p = Shape::new();
        unsafe {
            let mut fmt = null_mut();
            GdipStringFormatGetGenericTypographic(&mut fmt);
            GdipAddPathString(
                p.0,
                wide(text).as_ptr(),
                -1,
                self.family,
                0,
                size,
                &zeroed(),
                fmt,
            );
            GdipDeleteStringFormat(fmt);
        }
        p
    }
    pub fn measure(&self, text: &str, size: f32) -> f32 {
        self.letters(text, size).bounds().2
    }
    pub fn text(&self, text: &str, box_: [f32; 4], size: f32, c: u32, bold: bool, align: Align) {
        if text.is_empty() || box_[2] <= 0. {
            return;
        }
        let [x, y, w, h] = box_;
        unsafe {
            let mut font = null_mut();
            let mut fmt = null_mut();
            let mut brush = null_mut();
            GdipCreateFont(self.family, size, bold as i32, UnitPixel, &mut font);
            GdipCreateStringFormat(StringFormatFlagsNoWrap, 0, &mut fmt);
            GdipSetStringFormatAlign(fmt, align as i32);
            GdipSetStringFormatLineAlign(fmt, StringAlignmentCenter);
            GdipSetStringFormatTrimming(fmt, StringTrimmingEllipsisCharacter);
            GdipCreateSolidFill(c, &mut brush);
            GdipDrawString(
                self.raw,
                wide(text).as_ptr(),
                -1,
                font,
                &RectF {
                    X: x,
                    Y: y,
                    Width: w,
                    Height: h,
                },
                fmt,
                brush.cast(),
            );
            GdipDeleteFont(font);
            GdipDeleteStringFormat(fmt);
            GdipDeleteBrush(brush.cast());
        }
    }
}

#[cfg(test)]
impl Canvas<'_> {
    pub fn wallpaper(&self, path: &std::path::Path, w: f32, h: f32) -> Result<()> {
        unsafe {
            let mut src = null_mut();
            ensure!(
                GdipCreateBitmapFromFile(wide(path).as_ptr(), &mut src) == 0,
                "壁纸不可读"
            );
            let (mut iw, mut ih) = (0, 0);
            GdipGetImageWidth(src.cast(), &mut iw);
            GdipGetImageHeight(src.cast(), &mut ih);
            let zoom = (w / iw as f32).max(h / ih as f32);
            let (iw, ih) = (iw as f32 * zoom, ih as f32 * zoom);
            let code =
                GdipDrawImageRect(self.raw, src.cast(), (w - iw) / 2., (h - ih) / 2., iw, ih);
            GdipDisposeImage(src.cast());
            ensure!(code == 0, "壁纸绘制失败");
        }
        Ok(())
    }
}
