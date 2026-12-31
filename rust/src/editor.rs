//! The editing session is a private copy. Only the Save command leaves this module.
use crate::{
    catalog::{self, Catalog, Link},
    desktop,
    graphics::Bitmap,
    icon,
    weather::{self, City},
};
use anyhow::Result;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::mpsc::{Receiver, TryRecvError},
};

pub const LEFT: usize = 11;
pub const RIGHT: usize = 6;
pub const CITY: usize = 5;
pub fn reveal(first: &mut usize, i: usize, count: usize, rows: usize) {
    *first = (*first)
        .clamp((i + 1).saturating_sub(rows), i)
        .min(count.saturating_sub(rows));
}
pub fn scroll(first: &mut usize, delta: isize, count: usize, rows: usize) {
    *first = first
        .saturating_add_signed(delta)
        .min(count.saturating_sub(rows));
}
type Discovery = Receiver<Result<(Vec<Link>, bool)>>;
pub struct Editor {
    pub pins: Vec<Link>,
    pub index: usize,
    pub start: usize,
    pub available: Vec<Link>,
    pub filtered: Vec<usize>,
    pub query: String,
    pub from: usize,
    pub result: Option<usize>,
    pub replacing: bool,
    pub notice: String,
    pub error: bool,
    pub loading: Option<Discovery>,
    pub images: HashMap<String, Bitmap>,
}
impl Editor {
    pub fn draft(links: &[Link], selection: Option<usize>) -> Self {
        let mut e = Self {
            pins: links.to_vec(),
            index: 0,
            start: 0,
            available: vec![],
            filtered: vec![],
            query: String::new(),
            from: 0,
            result: None,
            replacing: false,
            notice: "只改侧栏，不卸载软件".into(),
            error: false,
            loading: None,
            images: HashMap::new(),
        };
        e.select(selection.unwrap_or(0));
        e
    }
    pub fn new(
        catalog: &Catalog,
        links: &[Link],
        selection: Option<usize>,
        remove: bool,
        recovered: bool,
    ) -> Self {
        let mut e = Self::draft(links, selection);
        if remove {
            e.remove()
        }
        if recovered {
            e.note("配置有误，已读取备份或默认排列", true)
        }
        e.available = catalog.defaults();
        e.filter();
        let folders = catalog.folders.clone();
        e.loading = Some(weather::worker(move || {
            let _com = desktop::Apartment::new()?;
            Ok(Catalog::new(folders).choices())
        }));
        e
    }
    pub fn poll(&mut self) -> bool {
        let Some(channel) = &self.loading else {
            return false;
        };
        let complete = match channel.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Ok(Ok((list, complete))) => {
                self.available = list;
                self.filter();
                complete
            }
            _ => false,
        };
        self.loading = None;
        if !complete {
            self.note("部分应用未列出，可从文件添加", true)
        }
        true
    }
    pub fn prepare(&mut self, catalog: &Catalog) -> Result<()> {
        // Decode only visible rows. Reuse the same tile for the preview and the list.
        let visible = self
            .pins
            .iter()
            .skip(self.start)
            .take(LEFT)
            .chain(self.pins.get(self.index))
            .chain(
                self.filtered
                    .iter()
                    .skip(self.from)
                    .take(RIGHT)
                    .map(|&i| &self.available[i]),
            );
        for link in visible {
            if !self.images.contains_key(&link.id) {
                self.images
                    .insert(link.id.clone(), icon::tile(link, &catalog.source(link))?);
            }
        }
        Ok(())
    }
    pub fn note(&mut self, s: &str, error: bool) {
        self.notice = s.into();
        self.error = error;
    }
    pub fn current(&self) -> Option<&Link> {
        self.pins.get(self.index)
    }
    pub fn valid(&self) -> bool {
        self.pins.iter().all(|p| !p.name.trim().is_empty())
    }
    pub fn rename(&mut self, name: String) {
        if let Some(p) = self.pins.get_mut(self.index) {
            p.name = name;
            if !self.valid() {
                self.note("请填写显示名称", true)
            } else {
                self.note("保存后同步到两块屏幕", false)
            }
        }
    }
    pub fn picture(&mut self, icon: Option<String>) {
        if let Some(p) = self.pins.get_mut(self.index) {
            self.images.remove(&p.id);
            p.picture = icon;
            self.note("只改变侧栏里的图标", false)
        }
    }
    pub fn filter(&mut self) {
        self.filtered = catalog::filter(&self.available, &self.pins, &self.query);
        self.from = 0;
        self.result = None;
    }
    pub fn select(&mut self, i: usize) {
        self.index = i.min(self.pins.len().saturating_sub(1));
        self.replacing = false;
        reveal(&mut self.start, self.index, self.pins.len(), LEFT);
    }
    pub fn move_to(&mut self, i: usize) {
        if i < self.pins.len() && i != self.index {
            let p = self.pins.remove(self.index);
            self.pins.insert(i, p);
            self.select(i);
            self.note("顺序已调整，保存后生效", false);
        }
    }
    pub fn remove(&mut self) {
        if self.current().is_none() {
            return;
        }
        let p = self.pins.remove(self.index);
        self.images.remove(&p.id);
        self.select(self.index);
        self.filter();
        self.note(
            if p.id == "sys:desktop" {
                "保存后还原收起的桌面图标"
            } else {
                "已移除，保存后生效"
            },
            false,
        );
    }
    pub fn reset(&mut self, catalog: &Catalog) {
        self.pins = catalog.defaults();
        self.images.clear();
        self.query.clear();
        self.filter();
        self.select(0);
        self.note("默认排列已载入，保存后生效", false)
    }
    pub fn toggle_replace(&mut self) {
        self.replacing = !self.replacing && self.current().is_some();
        self.note(
            if self.replacing {
                "选择新应用，位置和分隔线不变"
            } else {
                "只改侧栏，不卸载软件"
            },
            false,
        )
    }
    pub fn pick(&mut self, mut item: Link) {
        if let Some(i) = catalog::position(&self.pins, &item) {
            if self.replacing {
                self.note("此应用已在侧栏，请选其他应用", true)
            } else {
                self.select(i);
                self.note("已定位到这个图标", false)
            }
            return;
        }
        if self.replacing {
            let old = &self.pins[self.index];
            self.images.remove(&old.id);
            item.divider = old.divider;
            self.pins[self.index] = item;
            self.replacing = false;
            self.note("已替换，保存后生效", false);
        } else {
            item.divider = false;
            self.pins.push(item);
            self.select(self.pins.len() - 1);
            self.note("已添加到末尾，可拖动排序", false);
        }
        self.filter()
    }
    pub fn choose(&mut self, i: usize) {
        if let Some(&pos) = self.filtered.get(i) {
            self.pick(self.available[pos].clone())
        }
    }
    pub fn files(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        if self.replacing && paths.len() != 1 {
            self.note("替换时请选择一个文件", true);
            return;
        }
        let mut skipped = false;
        for path in paths {
            match Link::file(&path) {
                Ok(l) => self.pick(l),
                Err(_) => skipped = true,
            }
        }
        if skipped {
            self.note("只接受本机 EXE 或 LNK 文件", true)
        }
    }
}
pub struct Cities {
    pub active: String,
    pub query: String,
    pub list: Vec<City>,
    pub index: usize,
    pub from: usize,
    pub lookup: Option<Receiver<Result<Vec<City>>>>,
    pub note: String,
}
impl Cities {
    pub fn new(current: &City) -> Self {
        Self {
            active: current.name.clone(),
            query: String::new(),
            list: weather::common(),
            index: 0,
            from: 0,
            lookup: None,
            note: "输入市名或区县，按省份和地区区分同名结果。".into(),
        }
    }
    pub fn search(&mut self) {
        let q = self.query.trim().to_owned();
        if q.is_empty() {
            self.note = "请输入地名。".into();
            return;
        }
        self.list.clear();
        self.index = 0;
        self.from = 0;
        self.note = "正在查找城市…".into();
        self.lookup = Some(weather::worker(move || weather::search(&q)));
    }
    pub fn poll(&mut self) -> bool {
        let Some(channel) = &self.lookup else {
            return false;
        };
        match channel.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Ok(Ok(rows)) => {
                self.list = rows;
                self.note = if self.list.is_empty() {
                    "未找到该地名，可以试试市名或拼音。".into()
                } else {
                    format!("找到 {} 个结果，选择后点「使用此城市」。", self.list.len())
                };
            }
            _ => self.note = "暂时连不上地名服务，当前城市已保留。".into(),
        }
        self.lookup = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn draft_changes_are_reversible() {
        let links = (0..29)
            .map(|i| Link::new(format!("app:{i}"), format!("测试 {i}")))
            .collect::<Vec<_>>();
        let mut e = Editor::draft(&links, Some(21));
        assert_eq!(e.start, 11);
        e.move_to(2);
        assert_eq!(e.index, 2);
        assert_eq!(e.pins[2].id, "app:21");
        e.rename("  ".into());
        assert!(!e.valid());
        e.rename("我的快捷方式".into());
        assert!(e.valid());
        e.pins[2].divider = true;
        e.toggle_replace();
        e.pick(links[0].clone());
        assert!(e.replacing && e.error);
        e.pick(Link::new("sys:desktop", "桌面文件"));
        assert_eq!(e.pins.len(), 29);
        assert!(e.pins[2].divider && !e.replacing);
        e.picture(Some("image".into()));
        assert_eq!(e.current().unwrap().picture.as_deref(), Some("image"));
        e.picture(None);
        e.remove();
        assert_eq!(e.pins.len(), 28);
        assert!(e.notice.contains("还原"));
        e.pick(links[0].clone());
        assert_eq!(e.index, 0);
        while !e.pins.is_empty() {
            e.remove()
        }
        e.pick(links[2].clone());
        assert_eq!(e.index, 0);
        assert_eq!(e.start, 0);
        assert_eq!(links[21].name, "测试 21");
        assert_eq!(links.len(), 29);
    }
}
