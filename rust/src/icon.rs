use crate::{
    catalog::{Catalog, Link, Source},
    graphics::{Bitmap, Shape, alpha, rgb},
};
use anyhow::Result;
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{fs, path::Path};

pub fn embedded(kind: &str) -> Result<Bitmap> {
    let data: &[u8] = match kind {
        "pc" => include_bytes!("../assets/pc.png"),
        "files" => include_bytes!("../assets/files.png"),
        "bin" => include_bytes!("../assets/bin.png"),
        "settings" => include_bytes!("../assets/settings.png"),
        "next" => include_bytes!("../assets/next.png"),
        "add" => include_bytes!("../assets/add.png"),
        "portrait" => include_bytes!("../assets/Portrait.png"),
        _ => include_bytes!("../assets/dock.png"),
    };
    Bitmap::from_png(data)
}
fn ico(path: &Path) -> Option<Bitmap> {
    let bytes = fs::read(path).ok()?;
    let count = u16::from_le_bytes(bytes.get(4..6)?.try_into().ok()?);
    for record in bytes
        .get(6..)?
        .as_chunks::<16>()
        .0
        .iter()
        .take(count as usize)
    {
        if record[0] != 0 {
            continue;
        }
        let size = u32::from_le_bytes(record[8..12].try_into().ok()?) as usize;
        let start = u32::from_le_bytes(record[12..16].try_into().ok()?) as usize;
        if let Ok(image) = Bitmap::from_png(bytes.get(start..start + size)?) {
            return Some(image);
        }
    }
    None
}
pub fn picture(path: &Path) -> Result<String> {
    let b = if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("ico"))
    {
        match ico(path) {
            Some(img) => img,
            None => Bitmap::from_file(path)?,
        }
    } else {
        Bitmap::from_file(path)?
    };
    Ok(STANDARD.encode(b.png()?))
}
fn application(source: &Source) -> Result<Bitmap> {
    let input = if source.image.to_lowercase().ends_with(".ico") {
        ico(Path::new(&source.image))
    } else {
        None
    };
    let app = match input {
        Some(i) => i,
        None => Bitmap::shell(&source.image)?,
    };
    let mut tile = Bitmap::new(256, 256)?;
    {
        let g = tile.canvas()?;
        g.clear(0);
        let (top, base, size) = match source.art {
            "raw" => (0, 0, 266.),
            "wechat" => (0, 0, 248.),
            "pet" => (0xfff7f0, 0xffc1bb, 227.),
            "codex" => (0xe2fbff, 0x9bd7f5, 212.),
            _ => (0xffffff, 0xdbe8fa, 204.),
        };
        if top != 0 {
            let shape = Shape::round(5., 5., 246., 246., 61.);
            g.gradient(&shape, rgb(top), rgb(base));
            g.stroke(
                &Shape::round(7., 7., 242., 242., 60.),
                alpha(0xffffff, 125),
                3.,
            );
        }
        let off = (256. - size) / 2.;
        g.draw(&app, off, off, size, size);
    }
    Ok(tile)
}
pub fn tile(link: &Link, source: &Source) -> Result<Bitmap> {
    if let Some(pic) = link.picture.as_ref()
        && let Ok(bytes) = STANDARD.decode(pic)
        && let Ok(image) = Bitmap::from_png(&bytes)
    {
        return Ok(image);
    }
    if link.id.starts_with("sys:") {
        return embedded(source.art);
    }
    application(source).or_else(|_| embedded("dock"))
}
pub struct Item {
    pub name: String,
    pub split: bool,
    pub process: String,
    pub window: isize,
    pub icon: Bitmap,
}
impl Item {
    pub fn build(pins: &[Link], catalog: &Catalog) -> Result<Vec<Self>> {
        pins.iter()
            .map(|p| {
                let source = catalog.source(p);
                Ok(Item {
                    name: p.name.clone(),
                    split: p.divider,
                    icon: tile(p, &source)?,
                    process: source.process,
                    window: 0,
                })
            })
            .collect()
    }
    pub fn control(name: String, kind: &str) -> Result<Self> {
        Ok(Self {
            name,
            split: kind == "next",
            icon: embedded(kind)?,
            process: String::new(),
            window: 0,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::Engine;
    #[test]
    fn round_trip() -> Result<()> {
        let _gdip = Engine::start()?;
        for style in [
            "pc", "files", "settings", "bin", "portrait", "add", "next", "dock",
        ] {
            let icon = embedded(style)?;
            let again = Bitmap::from_png(&icon.png()?)?;
            assert_eq!(again.data().len(), icon.data().len());
            assert!(again.data().as_chunks::<4>().0.iter().any(|p| p[3] == 255));
        }
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(r"assets\Tide.ico");
        assert!(picture(&path)?.starts_with("iVBOR"));
        assert!(picture(&path.with_file_name("pc.png"))?.starts_with("iVBOR"));
        Ok(())
    }
}
