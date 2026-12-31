use crate::{
    desktop::{self, Folders},
    store,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "PascalCase")]
pub struct Link {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub divider: bool,
    #[serde(default)]
    pub picture: Option<String>,
}
impl Link {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            divider: false,
            picture: None,
        }
    }
    pub fn file(path: &Path) -> Result<Self> {
        let s = path.to_string_lossy();
        ensure!(
            program_path(&s) && path.is_file(),
            "请选择本机 EXE 或 LNK 文件"
        );
        Ok(Self::new(
            format!("file:{s}"),
            path.file_stem().unwrap_or_default().to_string_lossy(),
        ))
    }
    pub fn path(&self) -> Option<&Path> {
        self.id.strip_prefix("file:").map(Path::new)
    }
    pub fn missing(&self) -> bool {
        self.path().is_some_and(|p| !p.is_file())
    }
    pub fn source(&self) -> &'static str {
        if self.id.starts_with("app:") {
            "Windows 应用"
        } else if self.id.starts_with("sys:") {
            "系统入口"
        } else if self.id.to_lowercase().ends_with(".lnk") {
            "快捷方式"
        } else {
            "本地程序"
        }
    }
    pub fn target(&self, folders: &Folders) -> PathBuf {
        match self.id.as_str() {
            "sys:pc" => "shell:MyComputerFolder".into(),
            "sys:bin" => "shell:RecycleBinFolder".into(),
            "sys:settings" => "ms-settings:".into(),
            "sys:desktop" => folders.desktop.clone(),
            s if s.starts_with("app:") => format!(r"shell:AppsFolder\{}", &s[4..]).into(),
            _ => self.path().unwrap_or(Path::new("")).to_owned(),
        }
    }
}
fn program_path(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() > 4
        && b[0].is_ascii_alphabetic()
        && b[1..3] == *b":\\"
        && !s.contains('\0')
        && Path::new(s)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("exe") || e.eq_ignore_ascii_case("lnk"))
}
fn valid(links: &[Link]) -> Result<()> {
    let mut ids = HashSet::new();
    for l in links {
        ensure!(
            !l.name.trim().is_empty() && ids.insert(l.id.to_lowercase()),
            "请检查空白名称或重复的入口"
        );
        let system = matches!(
            l.id.as_str(),
            "sys:pc" | "sys:desktop" | "sys:settings" | "sys:bin"
        );
        let app =
            l.id.strip_prefix("app:")
                .is_some_and(|a| !a.is_empty() && !a.contains('\0'));
        ensure!(
            system || app || l.id.strip_prefix("file:").is_some_and(program_path),
            "不支持的应用入口"
        )
    }
    Ok(())
}
pub struct Icons {
    file: PathBuf,
    pub recovered: bool,
}
impl Icons {
    pub fn load(dir: &Path, catalog: &Catalog) -> (Self, Vec<Link>) {
        let file = dir.join("侧栏图标.json");
        let mut recovered = false;
        for path in [&file, &file.with_added_extension("bak")] {
            if !path.exists() {
                continue;
            }
            if let Ok(items) = store::read::<Vec<Link>>(path)
                && valid(&items).is_ok()
            {
                return (
                    Self {
                        file: file.clone(),
                        recovered,
                    },
                    items,
                );
            }
            recovered = true;
        }
        (Self { file, recovered }, catalog.defaults())
    }
    pub fn save(&mut self, links: &[Link]) -> Result<()> {
        valid(links)?;
        store::write(
            &self.file,
            links,
            Some(
                &self
                    .file
                    .with_added_extension(if self.recovered { "invalid" } else { "bak" }),
            ),
        )?;
        self.recovered = false;
        Ok(())
    }
}

struct Preset {
    link: Link,
    style: &'static str,
    process: &'static str,
}
pub struct Catalog {
    pub folders: Folders,
    stock: Vec<Preset>,
}
pub struct Source {
    pub process: String,
    pub art: &'static str,
    pub image: String,
}
fn exe_name(s: &str) -> String {
    if !s.to_lowercase().ends_with(".exe") {
        return String::new();
    }
    let n = Path::new(s)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    match n.as_str() {
        "explorer" | "python" | "pythonw" | "cmd" | "powershell" | "pwsh" | "wscript"
        | "rundll32" | "tidedock" => String::new(),
        _ => n,
    }
}
pub fn normalized(s: &str) -> String {
    s.replace([' ', '·', '-'], "").to_lowercase()
}
fn name_key(s: &str) -> String {
    let n = normalized(s);
    match n.as_str() {
        "microsoftedge" => "edge".into(),
        "设置" => "系统设置".into(),
        "codextoken统计" => "token统计".into(),
        "wechat" => "微信".into(),
        _ => n,
    }
}
pub fn filter(list: &[Link], pins: &[Link], query: &str) -> Vec<usize> {
    let query = normalized(query.trim());
    let alias = name_key(&query);
    let mut rows: Vec<_> = list
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            query.is_empty() || normalized(&l.name).contains(&query) || name_key(&l.name) == alias
        })
        .map(|(i, _)| i)
        .collect();
    rows.sort_by_key(|i| position(pins, &list[*i]).is_some());
    rows
}
pub fn position(links: &[Link], item: &Link) -> Option<usize> {
    links
        .iter()
        .position(|l| l.id.eq_ignore_ascii_case(&item.id))
}
pub fn shown_file(path: &Path) -> bool {
    !path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .starts_with("~$")
        && path.metadata().is_ok_and(|m| m.file_attributes() & 6 == 0)
}
impl Catalog {
    pub fn new(folders: Folders) -> Self {
        let desk = &folders.desktop;
        let public = &folders.public;
        let pins = &folders.pins;
        let project = desk.join("project");
        let mut stock = Vec::new();
        let mut add = |name: &str, id: String, style, process, divider| {
            stock.push(Preset {
                link: Link {
                    id,
                    name: name.into(),
                    picture: None,
                    divider,
                },
                style,
                process,
            });
        };
        let f = |p: PathBuf| format!("file:{}", p.display());
        add("此电脑", "sys:pc".into(), "pc", "", false);
        add("桌面文件", "sys:desktop".into(), "files", "", false);
        let edge = public.join("Microsoft Edge.lnk");
        add(
            "Edge",
            f(if edge.is_file() {
                edge
            } else {
                pins.join("Microsoft Edge.lnk")
            }),
            "light",
            "msedge",
            true,
        );
        add(
            "Clash Verge",
            f(public.join("Clash Verge.lnk")),
            "light",
            "clash-verge",
            false,
        );
        add(
            "微信",
            f(public.join("微信.lnk")),
            "wechat",
            "weixin",
            false,
        );
        add("QQ", f(public.join("QQ.lnk")), "light", "qq", false);
        add(
            "腾讯会议",
            f(public.join("腾讯会议.lnk")),
            "light",
            "wemeetapp",
            false,
        );
        add(
            "WPS Office",
            f(pins.join("WPS Office.lnk")),
            "light",
            "wps|wpp|et|wpscloudsvr|ksolaunch",
            false,
        );
        add(
            "Codex",
            f(desk.join("Codex.lnk")),
            "codex",
            "chatgpt|codex",
            true,
        );
        add("GPT 龙娘", f(desk.join("GPT龙娘.lnk")), "pet", "", false);
        add(
            "Token 统计",
            f(project.join("Codex Token 统计.lnk")),
            "raw",
            "",
            false,
        );
        if project.join("星栈.lnk").is_file() {
            add("星栈", f(project.join("星栈.lnk")), "raw", "", false);
        } else {
            add(
                "实践操作库",
                f(project.join("实践操作库.lnk")),
                "light",
                "qownnotes",
                false,
            );
        }
        add(
            "LogiCell · Gazebo",
            f(desk.join("LogiCell - Gazebo.lnk")),
            "raw",
            "",
            false,
        );
        add(
            "LogiCell · 快速演示",
            f(desk.join("LogiCell - 快速演示.lnk")),
            "raw",
            "",
            false,
        );
        add(
            "系统设置",
            "sys:settings".into(),
            "settings",
            "systemsettings",
            true,
        );
        add("回收站", "sys:bin".into(), "bin", "", false);
        Self { folders, stock }
    }
    pub fn defaults(&self) -> Vec<Link> {
        self.stock
            .iter()
            .filter(|p| !p.link.missing())
            .map(|p| p.link.clone())
            .collect()
    }
    pub fn source(&self, link: &Link) -> Source {
        let preset = self
            .stock
            .iter()
            .find(|p| p.link.id.eq_ignore_ascii_case(&link.id));
        let art = preset.map_or("light", |p| p.style);
        let mut process = preset.map_or("", |p| p.process).to_owned();
        let mut image = String::new();
        if let Some(app) = link.id.strip_prefix("app:") {
            if program_path(app) {
                process = exe_name(app)
            }
            image = format!(r"shell:AppsFolder\{app}");
        } else if let Some(file) = link.id.strip_prefix("file:") {
            image = file.to_owned();
            if preset.is_none() {
                process = exe_name(file)
            }
            if file.to_lowercase().ends_with(".lnk")
                && Path::new(file).is_file()
                && let Ok(lnk) = desktop::shortcut(file)
            {
                if preset.is_none() && !lnk.has_args {
                    process = exe_name(&lnk.target)
                }
                let prefer_target =
                    preset.is_some_and(|p| matches!(p.link.name.as_str(), "Edge" | "WPS Office"));
                let icon = lnk.icon.trim_matches('"');
                if !prefer_target
                    && icon.to_lowercase().ends_with(".ico")
                    && Path::new(icon).is_file()
                {
                    image = icon.into()
                } else if (preset.is_some() || icon.is_empty()) && Path::new(&lnk.target).is_file()
                {
                    image = lnk.target
                }
            }
        }
        Source {
            art,
            image,
            process,
        }
    }
    pub fn choices(&self) -> (Vec<Link>, bool) {
        let mut out = self.defaults();
        let mut ids: HashSet<_> = out.iter().map(|l| l.id.to_lowercase()).collect();
        let mut names: HashSet<_> = out.iter().map(|l| name_key(&l.name)).collect();
        let mut extra = Vec::new();
        let mut push = |l: Link| {
            if l.name != "潮汐 Dock"
                && ids.insert(l.id.to_lowercase())
                && names.insert(name_key(&l.name))
            {
                extra.push(l)
            }
        };
        let d = &self.folders.desktop;
        for dir in [d, &self.folders.public, &d.join("project")] {
            if let Ok(entries) = fs::read_dir(dir) {
                for path in entries.flatten().map(|f| f.path()) {
                    if path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
                        && shown_file(&path)
                        && let Ok(link) = Link::file(&path)
                    {
                        push(link)
                    }
                }
            }
        }
        let apps = desktop::apps();
        let complete = apps.is_ok();
        for (id, name) in apps.unwrap_or_default() {
            if !Path::new(&id).is_absolute() || program_path(&id) {
                push(Link::new(format!("app:{id}"), name))
            }
        }
        extra.sort_by_cached_key(|l| l.name.to_lowercase());
        out.extend(extra);
        (out, complete)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn allow_list() {
        for value in [
            r"file:C:\Windows\bin.bat",
            "file:../foo.exe",
            r"file:\\server\foo.exe",
            "sys:shell",
            "powershell",
            "app:",
        ] {
            assert!(valid(&[Link::new(value, "X")]).is_err())
        }
        let a = Link::new(r"file:E:\A.lnk", "软件");
        let mut b = a.clone();
        b.id.make_ascii_lowercase();
        assert!(valid(&[a.clone(), b]).is_err());
        assert!(valid(&[a]).is_ok());
        assert!(valid(&[]).is_ok());
    }
    #[test]
    fn legacy_configuration() -> Result<()> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures");
        let pins: Vec<Link> = store::read(&dir.join("icons-v3.json"))?;
        valid(&pins)?;
        let new = serde_json::to_vec(&pins)?;
        assert_eq!(serde_json::from_slice::<Vec<Link>>(&new)?, pins);
        assert!(filter(&[Link::new("sys:settings", "系统设置")], &[], "设置") == [0]);
        Ok(())
    }
}

#[cfg(test)]
mod persistence {
    use super::*;
    #[test]
    fn save_recover_and_backup() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(r"target\test-config");
        fs::create_dir_all(&path)?;
        let file = path.join("侧栏图标.json");
        let catalog = Catalog::new(Folders {
            desktop: path.clone(),
            public: path.clone(),
            pins: path.clone(),
        });
        let updated = [Link {
            picture: Some("YWJj".into()),
            ..Link::new("sys:pc", "电脑")
        }];
        let mut s = Icons {
            file: file.clone(),
            recovered: false,
        };
        s.save(&updated)?;
        s.save(&[])?;
        assert!(Icons::load(&path, &catalog).1.is_empty());
        fs::write(&file, b"[")?;
        let (mut s, data) = Icons::load(&path, &catalog);
        assert!(s.recovered);
        assert_eq!(data, updated);
        s.save(&data)?;
        assert_eq!(fs::read(file.with_added_extension("invalid"))?, b"[");
        assert_eq!(Icons::load(&path, &catalog).1, updated);
        Ok(())
    }
}
