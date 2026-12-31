use crate::{
    coast::Phase,
    graphics::{alpha, rgb},
};
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub paper: u32,
    pub ink: u32,
    pub hint: u32,
    pub accent: u32,
    pub danger: u32,
    pub rule: u32,
    pub hover: u32,
    pub pressed: u32,
    pub mark: u32,
    pub danger_bg: u32,
    pub off: u32,
    pub wave: u32,
    pub glass_top: u32,
    pub glass_base: u32,
    pub edge: u32,
}
impl Phase {
    pub fn theme(self) -> Theme {
        let values = match self {
            Self::Day => [
                0xf3f9fe, 0x16314a, 0x405b72, 0x095b82, 0xa33237, 0xccdfeb, 0xdbedf9, 0xcfe5f4,
                0x395f79, 0xfce3e2, 0x6c8294, 0x689bb3, 0xfafdff, 0xc5e2f5, 0xffffff,
            ],
            Self::Eve => [
                0xfff0e2, 0x462531, 0x735041, 0x8b3617, 0xa12336, 0xedcebe, 0xffdac1, 0xffd1b2,
                0x885042, 0xffdccf, 0x8f6965, 0xd1774a, 0xffe8cc, 0xf2ae93, 0xfff1d4,
            ],
            Self::Night => [
                0x102846, 0xf0f7ff, 0xb4cce7, 0xffdba3, 0xffbdb4, 0x314c6c, 0x204268, 0x294d76,
                0xc4def7, 0x523345, 0x778fae, 0x87bfe9, 0x234e7f, 0x0c2345, 0xb9dcff,
            ],
        };
        let [
            paper,
            ink,
            hint,
            accent,
            danger,
            rule,
            hover,
            pressed,
            mark,
            danger_bg,
            off,
            wave,
            top,
            base,
            edge,
        ] = values.map(rgb);
        Theme {
            paper,
            ink,
            hint,
            accent,
            danger,
            rule,
            hover,
            pressed,
            mark,
            danger_bg,
            off,
            wave,
            glass_top: alpha(top, 222),
            glass_base: alpha(base, 213),
            edge,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn luminance(c: u32) -> f32 {
        let linear = |v: u32| {
            let x = (v & 255) as f32 / 255.;
            if x < 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        linear(c >> 16) * 0.2126 + linear(c >> 8) * 0.7152 + linear(c) * 0.0722
    }
    #[test]
    fn contrast() {
        for phase in Phase::ALL {
            let t = phase.theme();
            let ratio = |a, b| {
                let a = luminance(a);
                let b = luminance(b);
                (a.max(b) + 0.05) / (a.min(b) + 0.05)
            };
            for fg in [t.ink, t.hint, t.accent] {
                for bg in [t.paper, t.hover, t.pressed] {
                    assert!(ratio(fg, bg) >= 4.5);
                }
            }
            assert!(ratio(t.danger, t.danger_bg) >= 4.5 && ratio(t.off, rgb(0xffffff)) >= 3.);
        }
    }
}
