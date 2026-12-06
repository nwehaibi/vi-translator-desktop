//! fork: `cargo run --release --example fork_xbox_icons -- <frames folder> [buttons|scene]`: what the Xbox icon finder
//! (fork/xbox_icons.rs) finds on each frame of a folder (PNG), at the script's size (a picture taller than 1200 at
//! 1080p, as the pages script is given it): the buttons' places (`buttons`: the bottom row and the right column, words
//! left of their icons) or the scene's middle (`scene`: a prompt's words right of its icons); and how long each frame
//! took. For checking it on a player's frames, which stay where they are (nothing is written). `letters <out>`: each
//! button's words as the layer gives them to OCR (`letters_image`) and as they are in the frame, as PNG in `<out>`.

use std::path::PathBuf;
use std::time::Instant;

use vi_translator_core::fork::xbox_icons::{find, letters_image, prompts, Side, LEVELS};
use vi_translator_core::frame::FrameData;

fn load(p: &std::path::Path) -> anyhow::Result<FrameData> {
    let img = image::open(p)?.to_rgba8();
    let img = if img.height() > 1200 {
        let w = (img.width() as u64 * 1080 / img.height() as u64) as u32;
        image::imageops::resize(&img, w, 1080, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    Ok(FrameData { w: img.width(), h: img.height(), rgba: img.into_raw(), seq: 0 })
}

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let dir = PathBuf::from(a.get(1).ok_or_else(|| anyhow::anyhow!("a folder of frames"))?);
    let mode = a.get(2).map(String::as_str).unwrap_or("buttons");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|e| e == "png")).collect();
    files.sort();
    let mut times = Vec::new();
    for p in files {
        let f = load(&p)?;
        let (w, h) = (f.w as f64, f.h as f64);
        let r = |x0: f64, y0: f64, x1: f64, y1: f64| ((w * x0) as u32, (h * y0) as u32, (w * (x1 - x0)) as u32, (h * (y1 - y0)) as u32);
        if mode == "cost" {
            // (where a search of the scene's middle spends its time: reading the pixels alone — a level nothing reaches —,
            // the first level, all three)
            let scene = r(0.1, 0.12, 0.9, 0.9);
            let mut line = Vec::new();
            for levels in [&[255u8][..], &[90], &LEVELS] {
                let t = Instant::now();
                let n = find(&f, scene, levels, true).len();
                line.push(format!("{:?} {:.2} ms ({n})", levels, t.elapsed().as_secs_f64() * 1000.0));
            }
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            println!("{name}: {}", line.join(", "));
            continue;
        }
        let t = Instant::now();
        let found = match mode {
            "scene" => prompts(&f, r(0.1, 0.12, 0.9, 0.9), Side::Right, &LEVELS),
            _ => {
                let mut v = prompts(&f, r(0.88, 0.45, 0.995, 0.995), Side::Left, &LEVELS);
                for p in prompts(&f, r(0.45, 0.9, 0.9, 0.995), Side::Left, &LEVELS) {
                    let (cx, cy) = (p.rect.0 * 2 + p.rect.2, p.rect.1 * 2 + p.rect.3);
                    if !v.iter().any(|o| o.rect.0 * 2 <= cx && cx <= (o.rect.0 + o.rect.2) * 2 && o.rect.1 * 2 <= cy && cy <= (o.rect.1 + o.rect.3) * 2) {
                        v.push(p);
                    }
                }
                v
            }
        };
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        times.push(ms);
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if mode == "letters" {
            let out = PathBuf::from(a.get(3).ok_or_else(|| anyhow::anyhow!("a folder to write to"))?);
            let m = (f.h as f64 * 0.006).round() as u32;
            for (i, q) in found.iter().enumerate() {
                let Some(wr) = q.words else { continue };
                let x0 = wr.0.saturating_sub(m);
                let x1 = (wr.0 + wr.2 + m).min(q.rect.0.saturating_sub(1));
                let rect = (x0, wr.1.saturating_sub(m), x1.saturating_sub(x0).max(1), wr.3 + 2 * m);
                if let Some((lw, lh, rgba, _)) = letters_image(&f, rect, &LEVELS) {
                    image::RgbaImage::from_raw(lw, lh, rgba).expect("its size").save(out.join(format!("{name}_{i}_letters.png")))?;
                }
                let img = image::RgbaImage::from_raw(f.w, f.h, f.rgba.clone()).expect("its size");
                image::imageops::crop_imm(&img, rect.0, rect.1, rect.2, rect.3).to_image().save(out.join(format!("{name}_{i}_crop.png")))?;
            }
        }
        let desc: Vec<String> = found
            .iter()
            .map(|p| {
                let icons: Vec<String> = p.icons.iter().map(|i| format!("{}@{},{},{}x{}/{}", i.kind.name().trim_start_matches("XBOX_").to_lowercase(), i.rect.0, i.rect.1, i.rect.2, i.rect.3, i.level)).collect();
                let words = p.words.map(|w| format!("words {}..{} ({} letters)", w.0, w.0 + w.2, p.letters)).unwrap_or_else(|| "no words".into());
                format!("[{} | {}]", icons.join(" "), words)
            })
            .collect();
        println!("{name} {}x{} {:.1} ms: {}", f.w, f.h, ms, desc.join(" "));
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    if !times.is_empty() {
        eprintln!("{} frames: p50 {:.1} ms, p90 {:.1} ms, max {:.1} ms", times.len(), times[times.len() / 2], times[times.len() * 9 / 10], times[times.len() - 1]);
    }
    Ok(())
}
