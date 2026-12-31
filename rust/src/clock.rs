use crate::{
    geometry::Rect,
    graphics::{Bitmap, Canvas, Shape, alpha, rgb},
};
use anyhow::Result;
use chrono::{Datelike, NaiveDateTime, Timelike};

pub struct Face {
    pub rect: Rect,
    pub ink: Rect,
    scale: f32,
}
impl Face {
    pub fn new(work: Rect) -> Self {
        let s = (work.w as f32 / 1920.).min(work.h as f32 / 1000.);
        let w = 2 * (315. * s).round() as i32;
        let rect = Rect::new(
            work.x + (work.w - w) / 2,
            work.y + (106. * s).round() as i32,
            w,
            (236. * s).ceil() as i32,
        );
        let ink = Rect::new(
            rect.x + (84. * s) as i32,
            rect.y + (10. * s) as i32,
            (462. * s).ceil() as i32,
            (206. * s).ceil() as i32,
        );
        Self {
            rect,
            ink,
            scale: s,
        }
    }
    pub fn draw(&self, buf: &mut Bitmap, time: NaiveDateTime) -> Result<()> {
        let g = buf.canvas()?;
        g.clear(0);
        g.translate(self.rect.w as f32 / 2., 0.);
        g.scale(self.scale);
        let ivory = rgb(0xfff9eb);
        date_line(&g, time, ivory);
        let (h, m) = (time.hour(), time.minute());
        let figures = Shape::new();
        for (digit, x) in [h / 10, h % 10, m / 10, m % 10]
            .into_iter()
            .zip([-174., -73., 73., 174.])
        {
            let p = figure(if digit == 9 { 6 } else { digit });
            p.shift(x, 143., digit == 9);
            figures.add(&p);
        }
        g.translate(0., 2.5);
        for i in 0..4 {
            g.stroke(&figures, alpha(0x2f112e, 15), 15. + 2. * i as f32)
        }
        g.translate(0., -2.5);
        g.stroke(&figures, ivory, 14.5);
        for y in [118., 168.] {
            g.dot(0., y, 18., ivory)
        }
        Ok(())
    }
}
fn date_line(g: &Canvas, t: NaiveDateTime, ivory: u32) {
    let date = g.letters(&format!("{}月{}日", t.month(), t.day()), 26.);
    let (x, y, w, h) = date.bounds();
    date.shift(-24. - x - w, 32. - y - h / 2., false);
    let gap = ((w - 25.) / 2.).clamp(30., 34.);
    let inset = 36.5 + (w - 25. - 2. * gap) * 0.5;
    let day =
        ["一", "二", "三", "四", "五", "六", "日"][t.weekday().num_days_from_monday() as usize];
    for (i, ch) in ["星", "期", day].iter().enumerate() {
        let glyph = g.letters(ch, 26.);
        let (x, y, w, h) = glyph.bounds();
        glyph.shift(inset + gap * i as f32 - x - w / 2., 32. - y - h / 2., false);
        date.add(&glyph);
    }
    g.translate(0., 1.5);
    g.fill(&date, alpha(0x2c1333, 68));
    g.translate(0., -1.5);
    g.fill(&date, ivory);
    let star = Shape::new();
    star.bez([0., 22., 1., 29., 2., 31., 9., 32.]);
    star.bez([9., 32., 2., 33., 1., 35., 0., 42.]);
    star.bez([0., 42., -1., 35., -2., 33., -9., 32.]);
    star.bez([-9., 32., -2., 31., -1., 29., 0., 22.]);
    g.fill(&star, rgb(0xffd592));
}
// The original rounded, monoline numerals, including a rotated 6 for 9.
fn figure(d: u32) -> Shape {
    let p = Shape::new();
    match d {
        0 => {
            p.bez([-36., 0., -36., -38., -22., -56., 0., -56.]);
            p.bez([0., -56., 22., -56., 36., -38., 36., 0.]);
            p.bez([36., 0., 36., 38., 22., 56., 0., 56.]);
            p.bez([0., 56., -22., 56., -36., 38., -36., 0.]);
            p.close();
        }
        1 => {
            p.line(-24., -34., 6., -56.);
            p.line(6., -56., 6., 56.);
        }
        2 => {
            p.bez([-34., -27., -30., -64., 30., -68., 33., -31.]);
            p.bez([33., -31., 36., -7., 7., 12., -35., 55.]);
            p.line(-35., 55., 36., 55.);
        }
        3 => {
            p.bez([-32., -31., -28., -65., 30., -64., 31., -31.]);
            p.bez([31., -31., 32., -12., 16., -3., -3., -3.]);
            p.bez([-3., -3., 19., -3., 36., 5., 36., 25.]);
            p.bez([36., 25., 36., 64., -27., 67., -35., 31.]);
        }
        4 => {
            p.line(20., 56., 20., -55.);
            p.line(20., -55., 14., -55.);
            p.line(14., -55., -39., 20.);
            p.line(-39., 20., 39., 20.);
        }
        5 => {
            p.line(31., -55., -26., -55.);
            p.line(-26., -55., -31., 0.);
            p.bez([-31., 0., -9., -30., 35., -15., 35., 19.]);
            p.bez([35., 19., 35., 61., -20., 70., -34., 33.]);
        }
        6 => {
            p.bez([31., -35., 19., -66., -40., -75., -36., 13.]);
            p.bez([-36., 13., -35., 41., -20., 56., 1., 56.]);
            p.bez([1., 56., 21., 56., 36., 40., 36., 20.]);
            p.bez([36., 20., 36., 0., 21., -16., 1., -16.]);
            p.bez([1., -16., -18., -16., -35., -1., -36., 16.]);
        }
        7 => {
            p.line(-37., -55., 36., -55.);
            p.line(36., -55., -17., 56.);
        }
        8 => {
            p.oval(-31., -56., 62., 52.);
            p.oval(-36., -4., 72., 60.);
        }

        _ => unreachable!(),
    }
    p
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::Engine;
    use chrono::NaiveDate;
    #[test]
    fn date_and_time_share_axis() -> Result<()> {
        let _engine = Engine::start()?;
        for area in [
            Rect::new(0, 0, 2560, 1392),
            Rect::new(2560, 0, 2560, 1528),
            Rect::new(-1920, 0, 1920, 1032),
        ] {
            let clock = Face::new(area);
            let rect = clock.rect;
            assert_eq!(rect.x + rect.w / 2, area.x + area.w / 2);
            let mut buf = Bitmap::new(rect.w, rect.h)?;
            for (month, day, h, m) in [
                (1, 1, 0, 5),
                (12, 31, 17, 18),
                (3, 14, 11, 11),
                (10, 1, 23, 59),
            ] {
                clock.draw(
                    &mut buf,
                    NaiveDate::from_ymd_opt(2026, month, day)
                        .unwrap()
                        .and_hms_opt(h, m, 0)
                        .unwrap(),
                )?;
                for y in [32., 118., 168.] {
                    let at = (clock.scale * y).round() as i32;
                    let xs: Vec<_> = (-20..=20)
                        .filter(|x| {
                            buf.data()[((at * rect.w + rect.w / 2 + x) * 4 + 3) as usize] > 180
                        })
                        .collect();
                    assert!(xs.len() > 4);
                    assert!((xs[0] + xs[xs.len() - 1]).abs() <= 2);
                }
            }
        }
        Ok(())
    }
}
