//! Native surface captures for inspection, isolated from the real desktop.
use crate::{
    catalog::{Catalog, Icons},
    clock::Face,
    coast::{Phase, Scene},
    desktop::{Apartment, Folders},
    geometry::{Rect, Screen},
    graphics::{Bitmap, Engine},
    icon::Item,
    lens::{Lens, Page},
    weather::Sky,
};
use anyhow::Result;
use chrono::NaiveDate;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::POINT;
fn draft() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(r"target\previews")
}
fn save(bitmap: &Bitmap, name: &str) -> Result<()> {
    std::fs::write(draft().join(name), bitmap.png()?)?;
    Ok(())
}

#[test]
#[ignore = "uses the installed application catalog and wallpaper directory"]
fn live_render() -> Result<()> {
    std::fs::create_dir_all(draft())?;
    let _com = Apartment::new()?;
    let _engine = Engine::start()?;
    let catalog = Catalog::new(Folders::read()?);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let (_, links) = Icons::load(&root.join("Dock"), &catalog);
    let items = Item::build(&links, &catalog)?;
    let coast = crate::coast::Coast::load(&root.join("Dock"))?;
    crate::menu::samples(
        &coast,
        &items,
        &crate::icon::embedded("portrait")?,
        &draft(),
    )?;
    let page = Page::new(items.len(), 0)?;
    let visible = page.visible(&items);
    for (i, (x, height, full, dpi)) in [(0, 1392, 1440, 96), (2560, 1528, 1600, 144)]
        .into_iter()
        .enumerate()
    {
        let screen = Screen {
            bounds: Rect::new(x, 0, 2560, full),
            work: Rect::new(x, 0, 2560, height),
            dpi,
            primary: i == 0,
        };
        let face = Face::new(screen.work);
        let mut clock = Bitmap::new(face.rect.w, face.rect.h)?;
        let mut lens = Lens::new(screen, &visible, 0);
        let mut dock = Bitmap::new(lens.rect.w, lens.rect.h)?;
        let mut frame = Bitmap::new(2560, height)?;
        let mut small = Bitmap::new(1280, height / 2)?;
        let t = NaiveDate::from_ymd_opt(2026, 12, 31)
            .unwrap()
            .and_hms_opt(17, 18, 0)
            .unwrap();
        face.draw(&mut clock, t)?;
        let scene = Scene {
            phase: Phase::Eve,
            sky: Sky::Clear,
        };
        lens.paint(&mut dock, &visible, scene.phase.theme())?;
        {
            let g = frame.canvas()?;
            g.wallpaper(&scene.paths(root)[i], 2560., full as f32)?;
            g.draw(
                &clock,
                (face.rect.x - x) as f32,
                face.rect.y as f32,
                clock.w as f32,
                clock.h as f32,
            );
            g.draw(
                &dock,
                (lens.rect.x - x) as f32,
                lens.rect.y as f32,
                dock.w as f32,
                dock.h as f32,
            );
        }
        small
            .canvas()?
            .draw(&frame, 0., 0., 1280., height as f32 / 2.);
        save(&small, &format!("screen-{i}.png"))?;
        println!("Screen {i} dpi={dpi} rect={:?}", lens.rect);
        if i == 0 {
            let index = visible.iter().position(|a| a.name == "Codex").unwrap_or(0);
            let pt = POINT {
                x: lens.rect.right() - 50,
                y: lens.anchor(index),
            };
            for t in 0..30 {
                lens.tick(pt, 16 * t, false, false);
            }
            let mut strip = Bitmap::new(dock.w * 3, dock.h)?;
            for (j, phase) in Phase::ALL.into_iter().enumerate() {
                lens.paint(&mut dock, &visible, phase.theme())?;
                strip.canvas()?.draw(
                    &dock,
                    dock.w as f32 * j as f32,
                    0.,
                    dock.w as f32,
                    dock.h as f32,
                );
            }
            save(&strip, "hover.png")?;
        }
    }
    Ok(())
}
