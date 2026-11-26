//! Local mod tool: stitch the client's minimap tiles into one PNG, optionally with points drawn on
//! top, to read a zone's layout (roads, rivers, lakes, towns) while designing routes.
//!
//! ```text
//! cargo run -q --profile play -p benilla-formats --example minimap_stitch -- \
//!     Azeroth 30 36 47 51 out.png [points.txt]
//! ```
//!
//! Tiles `map<X>_<Y>` for X in x0..=x1, Y in y0..=y1, 256 px each (533.33 yd). `points.txt`:
//! one point per line, `wowX wowY r g b [size]` (WoW coordinates); `#` starts a comment.
//! Output is Blizzard art: keep it local, never commit or share it.

use std::collections::HashMap;

const TILE_YD: f32 = 533.333_3;
const PX: u32 = 256;

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 6 {
        anyhow::bail!("usage: minimap_stitch <dir> <x0> <x1> <y0> <y1> <out.png> [points.txt]");
    }
    let dir = &a[0];
    let (x0, x1, y0, y1): (u32, u32, u32, u32) = (a[1].parse()?, a[2].parse()?, a[3].parse()?, a[4].parse()?);
    let data = benilla_formats::wow_data().ok_or_else(|| anyhow::anyhow!("set WOW_DATA"))?;
    let mut chain = benilla_formats::open_chain(&data)?;
    let trs = chain.read_file("textures\\Minimap\\md5translate.trs")?;
    let mut names: HashMap<String, String> = HashMap::new();
    for line in String::from_utf8_lossy(&trs).lines() {
        if let Some((k, v)) = line.split_once('\t') {
            names.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    let (w, h) = ((x1 - x0 + 1) * PX, (y1 - y0 + 1) * PX);
    let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba([20, 30, 60, 255]));
    for ty in y0..=y1 {
        for tx in x0..=x1 {
            let key = format!("{dir}\\map{tx}_{ty}.blp").to_ascii_lowercase();
            let Some(hash) = names.get(&key) else { continue };
            let Ok(bytes) = chain.read_file(&format!("textures\\Minimap\\{hash}")) else {
                eprintln!("missing {key}");
                continue;
            };
            let blp = benilla_blp::decode(&bytes)?;
            let m = &blp.mips[0];
            for py in 0..m.height.min(PX) {
                for px in 0..m.width.min(PX) {
                    let i = ((py * m.width + px) * 4) as usize;
                    let c = &m.rgba[i..i + 4];
                    img.put_pixel(
                        (tx - x0) * PX + px,
                        (ty - y0) * PX + py,
                        image::Rgba([c[0], c[1], c[2], 255]),
                    );
                }
            }
        }
    }
    // Faint tile borders, so tile names can be read off the picture.
    for x in (0..w).step_by(PX as usize) {
        for y in 0..h {
            img.put_pixel(x, y, image::Rgba([255, 255, 255, 90]));
        }
    }
    for y in (0..h).step_by(PX as usize) {
        for x in 0..w {
            img.put_pixel(x, y, image::Rgba([255, 255, 255, 90]));
        }
    }
    if let Some(path) = a.get(6) {
        for line in std::fs::read_to_string(path)?.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            let v: Vec<f32> = line.split_whitespace().filter_map(|t| t.parse().ok()).collect();
            if v.len() < 5 {
                continue;
            }
            let size = v.get(5).copied().unwrap_or(3.0) as i32;
            // ADT column from WoW Y, row from WoW X.
            let fx = (32.0 - v[1] / TILE_YD - x0 as f32) * PX as f32;
            let fy = (32.0 - v[0] / TILE_YD - y0 as f32) * PX as f32;
            for dy in -size..=size {
                for dx in -size..=size {
                    if dx * dx + dy * dy > size * size {
                        continue;
                    }
                    let (px, py) = (fx as i32 + dx, fy as i32 + dy);
                    if px >= 0 && py >= 0 && (px as u32) < w && (py as u32) < h {
                        img.put_pixel(px as u32, py as u32, image::Rgba([v[2] as u8, v[3] as u8, v[4] as u8, 255]));
                    }
                }
            }
        }
    }
    img.save(&a[5])?;
    println!("wrote {} ({w}x{h})", a[5]);
    Ok(())
}
