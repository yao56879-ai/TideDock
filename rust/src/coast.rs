use crate::{
    colors::{self, ShellColors},
    desktop, store,
    weather::{self, City, Report, Sky},
};
use anyhow::Result;
use chrono::{Local, Timelike};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, TryRecvError},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Day,
    Eve,
    Night,
}
impl Phase {
    pub const ALL: [Phase; 3] = [Self::Day, Self::Eve, Self::Night];
    pub fn at(minutes: u32) -> Self {
        match minutes {
            360..990 => Self::Day,
            990..1140 => Self::Eve,
            _ => Self::Night,
        }
    }
    pub fn name(self) -> &'static str {
        ["Day", "Eve", "Night"][self as usize]
    }
    pub fn label(self) -> &'static str {
        ["白天", "傍晚", "夜间"][self as usize]
    }
    pub fn tone(self) -> &'static str {
        ["晨光浅色", "晚霞暖色", "夜海深蓝"][self as usize]
    }
    pub fn parse(s: &str) -> Option<Phase> {
        Self::ALL.into_iter().find(|p| p.name() == s)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scene {
    pub phase: Phase,
    pub sky: Sky,
}
impl Scene {
    pub fn name(self) -> String {
        format!("{}{}", self.sky.prefix(), self.phase.name())
    }
    pub fn label(self) -> String {
        format!("{} · {}", self.phase.label(), self.sky.label())
    }
    pub fn parse(s: &str) -> Option<Self> {
        let phase = Phase::ALL.into_iter().find(|p| s.ends_with(p.name()))?;
        let prefix = s.strip_suffix(phase.name())?;
        let sky = Sky::ALL.into_iter().find(|t| t.prefix() == prefix)?;
        Some(Self { phase, sky })
    }
    pub fn paths(self, root: &Path) -> [PathBuf; 2] {
        let gallery = root.join("海岸四时").join("海岸日记");
        ["主屏", "副屏"].map(|mon| gallery.join(mon).join(format!("{}.png", self.name())))
    }
    fn active(root: &Path) -> Option<Self> {
        let path = desktop::current_paper().ok()??;
        let scene = Self::parse(path.file_stem()?.to_str()?)?;
        path.to_string_lossy()
            .eq_ignore_ascii_case(&scene.paths(root)[0].to_string_lossy())
            .then_some(scene)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "PascalCase")]
pub struct Settings {
    pub mode: String,
    pub color_mode: String,
    pub city: City,
    pub recent: Vec<City>,
    pub weather: Option<Report>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: "auto".into(),
            color_mode: "follow".into(),
            city: weather::common().remove(0),
            recent: vec![],
            weather: None,
        }
    }
}
impl Settings {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let mut cfg: Self = store::read(path)?;
        if !cfg.city.valid() {
            cfg.city = Self::default().city;
            cfg.weather = None
        }
        cfg.recent.retain(City::valid);
        if !matches!(cfg.mode.as_str(), "auto" | "time" | "pause")
            && Scene::parse(&cfg.mode).is_none()
        {
            cfg.mode = "auto".into()
        }
        if !matches!(cfg.color_mode.as_str(), "follow" | "off")
            && Phase::parse(&cfg.color_mode).is_none()
        {
            cfg.color_mode = "follow".into()
        }
        Ok(cfg)
    }
    pub fn scene(&self, minutes: u32, now: i64) -> Option<Scene> {
        let sky = match self.mode.as_str() {
            "pause" => return None,
            "auto" => self.weather.and_then(|w| w.sky(now)).unwrap_or(Sky::Clear),
            "time" => Sky::Clear,
            s => return Scene::parse(s),
        };
        Some(Scene {
            phase: Phase::at(minutes),
            sky,
        })
    }
    pub fn select(&mut self, city: City) {
        self.recent.retain(|c| c.key() != city.key());
        self.recent.insert(0, city.clone());
        self.recent.truncate(5);
        self.city = city;
        self.weather = None;
        self.mode = "auto".into();
    }
}
pub struct Coast {
    root: PathBuf,
    path: PathBuf,
    pub options: Settings,
    pub theme: Phase,
    current: Option<Scene>,
    pub shell: ShellColors,
    monitors: usize,
    fetching: Option<Receiver<Result<Report>>>,
    next: i64,
    last: i64,
    offline: bool,
    wall_error: bool,
    save_error: bool,
    color_error: bool,
}
impl Coast {
    pub fn load(dir: &Path) -> Result<Self> {
        let root = dir.parent().unwrap_or(dir).to_path_buf();
        let path = dir.join("海岸设置.json");
        let options = Settings::load(&path)?;
        let current = Scene::active(&root);
        let theme = current
            .map(|s| s.phase)
            .unwrap_or_else(|| Phase::at(Local::now().num_seconds_from_midnight() / 60));
        Ok(Self {
            root,
            path,
            options,
            theme,
            current,
            shell: ShellColors::new(dir),
            monitors: 0,
            fetching: None,
            next: 0,
            last: 0,
            offline: false,
            wall_error: false,
            save_error: false,
            color_error: false,
        })
    }
    pub fn screens(&mut self, n: usize) {
        self.monitors = n;
        self.last = 0;
    }
    fn save(&mut self) {
        self.save_error = store::write(&self.path, &self.options, None).is_err();
    }
    pub fn mode(&mut self, mode: &str) {
        self.options.mode = mode.to_owned();
        // Dropping the receiver prevents a late response overwriting a new city.
        self.fetching = None;
        self.next = 0;
        self.last = 0;
        self.offline = false;
        self.wall_error = false;
        self.save();
        self.tick()
    }
    pub fn city(&mut self, city: City) {
        self.options.select(city);
        self.mode("auto")
    }
    pub fn colors(&mut self, mode: &str) {
        self.options.color_mode = mode.to_owned();
        self.save();
        self.shell.last = None;
        self.sync_colors();
    }
    fn sync_colors(&mut self) {
        let action = match self.options.color_mode.as_str() {
            "off" => self.shell.restore(false),
            "follow" => self
                .current
                .map_or(Ok(()), |s| self.shell.set(s.phase, false)),
            fixed => Phase::parse(fixed).map_or(Ok(()), |p| self.shell.set(p, false)),
        };
        self.color_error = action.is_err();
    }
    pub fn tick(&mut self) {
        let local = Local::now();
        let now = local.timestamp();
        if self.last == now {
            return;
        }
        if now < self.last {
            self.next = 0
        }
        let force = self.last == 0;
        let mut update = now / 60 != self.last / 60;
        self.last = now;
        if self.options.mode == "pause" {
            if update {
                self.current = Scene::active(&self.root);
                if let Some(s) = self.current {
                    self.theme = s.phase
                }
                self.sync_colors();
            }
            return;
        }
        if let Some(fetch) = self.fetching.as_ref() {
            match fetch.try_recv() {
                Err(TryRecvError::Empty) => {}
                response => {
                    self.fetching = None;
                    update = true;
                    if let Ok(Ok(w)) = response {
                        self.options.weather = Some(w);
                        self.offline = false;
                        self.next = now + 1800;
                        self.save()
                    } else {
                        self.offline = true;
                        self.next = now + 600;
                    }
                }
            }
        }
        if self.options.mode == "auto" && self.fetching.is_none() && now >= self.next {
            let city = self.options.city.clone();
            self.fetching = Some(weather::worker(move || weather::current(city)));
        }
        if !update {
            return;
        }
        if self.fetching.is_some() && self.options.weather.and_then(|w| w.sky(now)).is_none() {
            return;
        }
        let Some(target) = self
            .options
            .scene(local.num_seconds_from_midnight() / 60, now)
        else {
            return;
        };
        if force || self.current != Some(target) || self.wall_error {
            self.wall_error =
                desktop::apply_papers(&target.paths(&self.root), self.monitors).is_err();
            if self.wall_error {
                return;
            }
            self.current = Some(target);
            self.theme = target.phase;
        }
        self.sync_colors();
    }
    pub fn label(&self) -> String {
        if self.options.mode == "pause" {
            return "已暂停".into();
        }
        self.current
            .map(Scene::label)
            .unwrap_or_else(|| "正在更新".into())
    }
    pub fn color_label(&self) -> &'static str {
        if self.color_error {
            "暂未生效"
        } else if colors::high_contrast() {
            "高对比度"
        } else if self.options.color_mode == "off" {
            "已关闭"
        } else {
            self.shell.last.map_or("等待壁纸", Phase::tone)
        }
    }
    pub fn status(&self) -> String {
        if self.wall_error {
            return "壁纸不可用，请检查图片目录".into();
        }
        if self.save_error {
            return "设置暂未保存".into();
        }
        match self.options.mode.as_str() {
            "time" => "仅按时间".into(),
            "pause" => "已暂停".into(),
            "auto" => {
                if let Some(w) = self
                    .options
                    .weather
                    .filter(|w| w.sky(Local::now().timestamp()).is_some())
                {
                    format!("{}{}", w.label(), if self.offline { "  缓存" } else { "" })
                } else if self.fetching.is_some() {
                    "正在更新天气".into()
                } else {
                    "天气暂不可用，按时间切换".into()
                }
            }
            _ => "固定画面".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transitions() {
        let codes = [
            0, 1, 2, 3, 45, 48, 51, 53, 55, 56, 57, 61, 63, 65, 66, 67, 71, 73, 75, 77, 80, 81, 82,
            85, 86, 95, 96, 97, 99,
        ];
        let mut opt = Settings::default();
        let mut all = std::collections::HashSet::new();
        for m in 0..1440 {
            let time = if m < 360 {
                "Night"
            } else if m < 990 {
                "Day"
            } else if m < 1140 {
                "Eve"
            } else {
                "Night"
            };
            for code in codes {
                opt.weather = Some(Report {
                    time: 9000,
                    weather_code: Some(code),
                });
                let sky = match code {
                    0..=2 => "",
                    3 | 45 | 48 => "Mist",
                    71..=77 | 85 | 86 => "Snow",
                    _ => "Rain",
                };
                opt.mode = "auto".to_owned();
                let scene = opt.scene(m, 9600).unwrap();
                let key = format!("{sky}{time}");
                assert_eq!(scene.name(), key);
                assert_eq!(opt.scene(m, 16200).unwrap().name(), time);
                opt.mode = key.clone();
                assert_eq!(opt.scene((m + 690) % 1440, 17000), Some(scene));
                all.insert(key);
                opt.mode = "time".to_owned();
                assert_eq!(opt.scene(m, 9600).unwrap().name(), time);
                opt.mode = "pause".to_owned();
                assert_eq!(opt.scene(m, 9600), None);
            }
        }
        assert_eq!(all.len(), 12);
        println!("41760 minute/weather combinations, 12 scene keys");
    }
    #[test]
    fn recent_cities() {
        let mut opt = Settings::default();
        for c in weather::common() {
            opt.select(c)
        }
        opt.select(weather::common().remove(3));
        assert_eq!(opt.recent.len(), 5);
        assert_eq!(opt.recent[0].name, "北京");
        assert_eq!(opt.recent.iter().filter(|c| c.name == "北京").count(), 1);
    }
    #[test]
    fn installed_gallery() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        for phase in Phase::ALL {
            for sky in Sky::ALL {
                let s = Scene { phase, sky };
                for (i, p) in s.paths(root).iter().enumerate() {
                    let reader = png::Decoder::new(std::fs::File::open(p).unwrap())
                        .read_info()
                        .unwrap();
                    let (w, h) = reader.info().size();
                    assert!((w as f32 / h as f32 - [16. / 9., 1.6][i]).abs() < 0.025);
                }
            }
        }
        let current = Settings::load(&root.join(r"Dock\海岸设置.json")).unwrap();
        let cfg: Settings = serde_json::from_slice(&serde_json::to_vec(&current).unwrap()).unwrap();
        assert_eq!(cfg, current);
        assert!(cfg.city.valid());
    }
}
