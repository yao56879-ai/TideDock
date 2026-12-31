//! Preserve a user's palette and never undo a later manual Windows choice.
use crate::{coast::Phase, store};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    mem::{size_of, zeroed},
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows_sys::Win32::UI::{
    Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
    WindowsAndMessaging::*,
};
use winreg::{RegKey, RegValue, enums::*};

const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const ACCENT: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";

pub fn high_contrast() -> bool {
    unsafe {
        let mut setting: HIGHCONTRASTW = zeroed();
        setting.cbSize = size_of::<HIGHCONTRASTW>() as u32;
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            setting.cbSize,
            (&raw mut setting).cast(),
            0,
        ) != 0
            && setting.dwFlags & HCF_HIGHCONTRASTON != 0
    }
}
fn broadcast() {
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            store::wide("ImmersiveColorSet").as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            90,
            null_mut(),
        );
    }
}
#[derive(Serialize, Deserialize, PartialEq, Debug, Clone)]
#[serde(rename_all = "PascalCase")]
struct Palette {
    light: u32,
    show: u32,
    main: i32,
    start: i32,
    colors: [u8; 32],
}
impl Palette {
    fn validate(&self) -> Result<()> {
        ensure!(
            self.light <= 1 && self.show <= 1,
            "无法识别当前 Windows 配色"
        );
        Ok(())
    }
    fn read() -> Result<Self> {
        let user = RegKey::predef(HKEY_CURRENT_USER);
        let personal = user.open_subkey(PERSONALIZE)?;
        let accent = user.open_subkey(ACCENT)?;
        let bytes = accent.get_raw_value("AccentPalette")?;
        ensure!(bytes.vtype == REG_BINARY, "无法识别系统强调色");
        let palette = Self {
            light: personal.get_value("SystemUsesLightTheme")?,
            show: personal.get_value("ColorPrevalence")?,
            main: accent.get_value::<u32, _>("AccentColorMenu")? as i32,
            start: accent.get_value::<u32, _>("StartColorMenu")? as i32,
            colors: bytes.bytes.as_slice().try_into()?,
        };
        palette.validate()?;
        Ok(palette)
    }
    fn themed(&self, phase: Phase) -> Self {
        let mut out = self.clone();
        let ramp: [u32; 4] = match phase {
            Phase::Day => {
                out.light = 1;
                out.show = 0;
                return out;
            }
            Phase::Eve => [0xba5931, 0x954123, 0x79351f, 0x632a1b],
            Phase::Night => [0x2a639e, 0x1b4174, 0x15335f, 0x10264b],
        };
        out.light = 0;
        out.show = 1;
        for (bytes, rgb) in out.colors[12..28]
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(ramp)
        {
            bytes[..3].copy_from_slice(&rgb.to_be_bytes()[1..]);
        }
        let pack =
            |i| i32::from_le_bytes([out.colors[i], out.colors[i + 1], out.colors[i + 2], 255]);
        out.main = pack(12);
        out.start = pack(16);
        out
    }
    fn owns(&self, current: &Self) -> bool {
        Phase::ALL.into_iter().any(|p| self.themed(p) == *current)
    }
    fn write(&self, from: &Self) -> Result<()> {
        let user = RegKey::predef(HKEY_CURRENT_USER);
        let p = user.open_subkey_with_flags(PERSONALIZE, KEY_SET_VALUE)?;
        let a = user.open_subkey_with_flags(ACCENT, KEY_SET_VALUE)?;
        if self.colors != from.colors {
            a.set_raw_value(
                "AccentPalette",
                &RegValue {
                    bytes: self.colors.to_vec(),
                    vtype: REG_BINARY,
                },
            )?;
        }
        if self.start != from.start {
            a.set_value("StartColorMenu", &(self.start as u32))?;
        }
        if self.main != from.main {
            a.set_value("AccentColorMenu", &(self.main as u32))?;
        }
        if self.show != from.show {
            p.set_value("ColorPrevalence", &self.show)?;
        }
        if self.light != from.light {
            p.set_value("SystemUsesLightTheme", &self.light)?;
        }
        Ok(())
    }
    fn apply(&self, from: &Self, sync: bool) -> Result<()> {
        if self == from {
            return Ok(());
        }
        if let Err(e) = self.write(from) {
            from.write(&Self::read()?)?;
            return Err(e);
        }
        if sync {
            broadcast()
        } else {
            std::thread::spawn(broadcast);
        }
        Ok(())
    }
}
pub fn inverse() -> Result<Phase> {
    Ok(if Palette::read()?.light == 1 {
        Phase::Night
    } else {
        Phase::Day
    })
}
pub struct ShellColors {
    path: PathBuf,
    pub last: Option<Phase>,
}
impl ShellColors {
    pub fn new(dir: &Path) -> Self {
        Self {
            path: dir.join("配色还原.json"),
            last: None,
        }
    }
    fn backup(&self) -> Result<Option<Palette>> {
        if !self.path.exists() {
            return Ok(None);
        }
        let before: Option<Palette> = store::read(&self.path)?;
        if let Some(p) = before.as_ref() {
            p.validate()?
        }
        Ok(before)
    }
    pub fn restore(&mut self, sync: bool) -> Result<()> {
        if let Some(before) = self.backup()? {
            let now = Palette::read()?;
            if before.owns(&now) {
                before.apply(&now, sync)?
            }
            store::save(&self.path, b"null", None)?;
        }
        self.last = None;
        Ok(())
    }
    pub fn set(&mut self, phase: Phase, sync: bool) -> Result<()> {
        if high_contrast() || self.last == Some(phase) {
            return Ok(());
        }
        let now = Palette::read()?;
        let backup = self.backup()?.filter(|p| p.owns(&now));
        let target = backup.as_ref().unwrap_or(&now).themed(phase);
        if now != target {
            if backup.is_none() {
                store::write(&self.path, &now, None)?
            }
            target.apply(&now, sync)?;
        }
        self.last = Some(phase);
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn palette_contract() {
        let base = Palette {
            light: 1,
            show: 0,
            main: -42,
            start: -43,
            colors: std::array::from_fn(|i| i as u8),
        };
        assert_eq!(base.themed(Phase::Day), base);
        for (phase, main, start) in [
            (Phase::Eve, 0xff3159ba_u32, 0xff234195_u32),
            (Phase::Night, 0xff9e632a, 0xff74411b),
        ] {
            let now = base.themed(phase);
            assert!(base.owns(&now));
            assert_eq!((now.main as u32, now.start as u32), (main, start));
            assert_eq!(&now.colors[..12], &base.colors[..12]);
            assert_eq!(&now.colors[28..], &base.colors[28..]);
            let mut manual = now;
            manual.main = -7;
            assert!(!base.owns(&manual));
        }
        let saved = serde_json::to_string(&base).unwrap();
        assert!(saved.contains("\"Main\":-42"));
        assert_eq!(serde_json::from_str::<Palette>(&saved).unwrap(), base);
    }
}
