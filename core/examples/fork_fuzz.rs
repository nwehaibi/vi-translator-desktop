//! This copy's tool (see FORK.md: "احتواء الأعطال"): this copy's work on each frame and each TV request, run on odd
//! pictures and odd boxes, for any fault (a panic) in it — the faults its parts are held apart from the reading for are
//! looked for here, the hold turned on or not. Frames of every size down to 1 × 1, black, white, noise, warm light, a
//! phone and the prompts' buttons drawn against the picture's edges; the words the reading gives anywhere in its crop
//! and a few pixels past it; and real frames given (`<frame>…`, kept out of the repository) as they are, cut so the
//! prompts, the card or the phone are against the edge, and at odd sizes. The original's own functions only with what
//! the reading can give them (a phone's box from its search, in the frame or a few pixels past it: a box kept steady).
//! Exits 1 on a fault, with where it was (Fork guard runs it on the made-up frames).
//!
//! cargo run --release --manifest-path core/Cargo.toml --example fork_fuzz -- [rounds] [frame.png|jpg]...
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};

use vi_translator_core::fork::{evidence, hud, phone_fix, presence, xbox_pages};
use vi_translator_core::frame::FrameData;
use vi_translator_core::ocr::{Ocr, RawWord, TextEngine, Word};
use vi_translator_core::phone::{self, Piece};
use vi_translator_core::screens::{self, Rect};

static READS: AtomicU64 = AtomicU64::new(0);
static COVER: std::sync::Mutex<std::collections::BTreeMap<&'static str, u32>> = std::sync::Mutex::new(std::collections::BTreeMap::new());
fn hit(what: &'static str) {
    *COVER.lock().unwrap().entry(what).or_default() += 1;
}
static SEED: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);

fn next() -> u64 {
    let mut x = SEED.load(Ordering::Relaxed);
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    SEED.store(x, Ordering::Relaxed);
    x
}
fn below(n: u32) -> u32 {
    if n == 0 { 0 } else { (next() % n as u64) as u32 }
}
fn span(lo: i64, hi: i64) -> i64 {
    if hi <= lo { lo } else { lo + (next() % (hi - lo + 1) as u64) as i64 }
}

const TEXTS: &[&str] = &["BACK", "LOREM", "IPSUM", "@", "©", "A", "DOLOR SIT", "ACCESS:", "KEY,", "lower", "x1", "", "  ", "...", "ÉTÉ", "١٢٣", "AMET", "CONSECTETUR"];

/// Words anywhere in the picture and a little past its edges.
struct FuzzText;
impl TextEngine for FuzzText {
    fn read(&self, _: &[u8], w: u32, h: u32) -> anyhow::Result<Vec<RawWord>> {
        READS.fetch_add(1, Ordering::Relaxed);
        let n = below(7);
        Ok((0..n)
            .map(|_| {
                let text = TEXTS[below(TEXTS.len() as u32) as usize].to_string();
                if below(2) == 0 {
                    // (a prompt's word as a line's crop has it: at its right, on its middle — and past its edges at times)
                    let (ww, hh) = ((w * 3 / 10).max(1), (h / 2).max(1));
                    RawWord { line: 0, text, x: span((w * 6 / 10) as i64, (w - ww + 3) as i64) as f64, y: span((h / 4) as i64 - 2, (h / 4) as i64 + 3) as f64, w: ww as f64, h: hh as f64 }
                } else {
                    RawWord {
                        line: below(3),
                        text,
                        x: span(-3, w as i64 + 3) as f64,
                        y: span(-3, h as i64 + 3) as f64,
                        w: span(0, (w / 2 + 5) as i64) as f64,
                        h: span(0, (h + 5) as i64) as f64,
                    }
                }
            })
            .collect())
    }
}

fn frame(w: u32, h: u32, kind: u32) -> FrameData {
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let (r, g, b) = match kind {
                0 => (0, 0, 0),
                1 => (255, 255, 255),
                2 => (below(256) as u8, below(256) as u8, below(256) as u8),
                3 => (230, 150 + (x % 40) as u8, 60),
                4 => if (x / 3 + y / 3) % 2 == 0 { (250, 250, 250) } else { (10, 10, 10) },
                _ => ((x * 255 / w.max(1)) as u8, (y * 255 / h.max(1)) as u8, 128),
            };
            rgba[i..i + 4].copy_from_slice(&[r, g, b, 255]);
        }
    }
    // buttons: light squares with a dark mark, and rings, in the prompts' zone and against the edges
    if kind >= 2 && w >= 16 && h >= 16 {
        let side = (h * 27 / 1000).max(8);
        for k in 0..6 {
            let (bx, by) = match k {
                0 => (w.saturating_sub(side), h.saturating_sub(side)),
                1 => (w.saturating_sub(side + 1), h * 62 / 100),
                2 => (w * 80 / 100, h.saturating_sub(side / 2)),
                _ => (w * 80 / 100 + below(w / 5 + 1), h * 62 / 100 + below(h * 37 / 100 + 1)),
            };
            for yy in by..(by + side).min(h) {
                for xx in bx..(bx + side).min(w) {
                    let i = ((yy * w + xx) * 4) as usize;
                    let mark = xx > bx + side / 3 && xx < bx + side * 2 / 3 && yy > by + side / 3 && yy < by + side * 2 / 3;
                    let ring = k == 3 && xx > bx + 2 && xx + 2 < bx + side && yy > by + 2 && yy + 2 < by + side && !mark;
                    let v = if mark { 20 } else if ring { 30 } else { 250 };
                    rgba[i..i + 3].copy_from_slice(&[v, v, v]);
                }
            }
            // a dark panel above the last (a card)
            if k == 0 {
                for yy in (h * 40 / 100)..by.min(h) {
                    for xx in (w * 70 / 100)..w {
                        let i = ((yy * w + xx) * 4) as usize;
                        let v = if (xx + yy) % 9 == 0 { 220 } else { 20 };
                        rgba[i..i + 3].copy_from_slice(&[v, v, v]);
                    }
                }
            }
        }
    }
    // a phone: a light screen in a dark frame, sometimes against the picture's edges
    if kind >= 3 && w >= 40 && h >= 40 {
        let (pw, ph) = (w / 4 + below(w / 8 + 1), h / 2 + below(h / 3 + 1));
        let px = if below(2) == 0 { w.saturating_sub(pw) } else { below(w.saturating_sub(pw) + 1) };
        let py = if below(2) == 0 { h.saturating_sub(ph) } else { below(h.saturating_sub(ph) + 1) };
        for yy in py..(py + ph).min(h) {
            for xx in px..(px + pw).min(w) {
                let i = ((yy * w + xx) * 4) as usize;
                let edge = xx < px + 4 || yy < py + 4 || xx + 4 >= px + pw || yy + 4 >= py + ph;
                let v: [u8; 3] = if edge { [15, 15, 15] } else if (yy / 12) % 5 == 0 && (xx / 7) % 3 != 0 { [30, 30, 30] } else { [235, 225, 210] };
                rgba[i..i + 3].copy_from_slice(&v);
            }
        }
    }
    FrameData { w, h, rgba, seq: 1 }
}

/// A box in the picture, against its edges, or a little past them.
fn a_box(w: u32, h: u32) -> (u32, u32, u32, u32) {
    match below(4) {
        0 => {
            let (x, y) = (below(w), below(h));
            (x, y, below(w - x + 1), below(h - y + 1))
        }
        1 => {
            let (bw, bh) = (below(w / 2 + 2), below(h / 2 + 2));
            (w.saturating_sub(bw), h.saturating_sub(bh), bw, bh)
        }
        2 => {
            let (x, y) = (below(w + 3), below(h + 3));
            (x, y, below(w / 3 + 4), below(h / 3 + 4))
        }
        _ => (0, 0, w, h),
    }
}

fn words(w: u32, h: u32, n: u32) -> Vec<Word> {
    (0..n)
        .map(|_| {
            let r = a_box(w, h);
            Word { text: TEXTS[below(TEXTS.len() as u32) as usize].to_string(), rect: (r.0, r.1, r.2.max(1), r.3.max(1)), line: below(4) }
        })
        .collect()
}

static WHERE: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

fn run(name: &str, f: impl FnOnce()) -> bool {
    let before = WHERE.lock().unwrap().len();
    let ok = catch_unwind(AssertUnwindSafe(f)).is_ok();
    let w = WHERE.lock().unwrap();
    for at in &w[before..] {
        println!("PANIC ({}) in {name}: {at}", if ok { "contained" } else { "out" });
    }
    ok && w.len() == before
}

fn main() {
    std::panic::set_hook(Box::new(|info| {
        let at = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let msg = info.payload().downcast_ref::<String>().cloned().or_else(|| info.payload().downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
        WHERE.lock().unwrap().push(format!("{at} {msg}"));
    }));
    xbox_pages::set_switch(true);
    xbox_pages::follow("xbox:fuzz");
    hud::set_prompts(true);
    hud::set_vehicle(true);
    let ocr = Ocr::with_engine(Box::new(FuzzText));
    let sizes = [(1u32, 1u32), (2, 2), (7, 5), (8, 8), (16, 9), (33, 17), (64, 36), (100, 1), (1, 100), (120, 90), (320, 180), (641, 359), (1280, 720), (1790, 1024), (1920, 1080)];
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rounds: u32 = args.first().and_then(|a| a.parse().ok()).unwrap_or(3);
    // real frames (`<rounds> <frame>…`): each as it is, cut so its bottom right (the prompts, the card) or a side is
    // against the picture's edge, and at odd sizes
    let real: Vec<String> = args.iter().skip(1).cloned().collect();
    let mut fails = std::collections::BTreeMap::<String, u32>::new();
    let mut runs = 0u32;
    for round in 0..rounds {
        // (made one at a time: the real ones are big)
        let mut jobs: Vec<Box<dyn Fn() -> Vec<(String, FrameData)>>> = Vec::new();
        for &(w, h) in &sizes {
            jobs.push(Box::new(move || (0..6).map(|kind| (format!("{w}x{h} kind {kind}"), frame(w, h, kind))).collect()));
        }
        for (n, path) in real.iter().enumerate() {
            let path = path.clone();
            jobs.push(Box::new(move || {
                let Ok(img) = image::open(&path).map(|i| i.to_rgba8()) else { return Vec::new() };
                let (iw, ih) = img.dimensions();
                let mut out = Vec::new();
                let mut add = |label: &str, i: image::RgbaImage| {
                    let (w, h) = i.dimensions();
                    out.push((format!("real {n} {label} {w}x{h}"), FrameData { w, h, rgba: i.into_raw(), seq: 1 }));
                };
                add("as is", img.clone());
                // its right and bottom cut off by a little: the prompts' buttons, the card, the phone against the edge
                let (cw, ch) = (iw - below(iw / 12 + 1), ih - below(ih / 12 + 1));
                add("cut right and bottom", image::imageops::crop_imm(&img, 0, 0, cw, ch).to_image());
                let (x0, y0) = (below(iw / 3 + 1), below(ih / 3 + 1));
                add("cut left and top", image::imageops::crop_imm(&img, x0, y0, iw - x0, ih - y0).to_image());
                let (sw, sh) = ((iw * (50 + below(60))) / 100, (ih * (50 + below(60))) / 100);
                add("odd size", image::imageops::resize(&img, sw.max(8) | 1, sh.max(8) | 1, image::imageops::FilterType::Triangle));
                out
            }));
        }
        for (label, f) in jobs.iter().flat_map(|j| j()) {
            let f = &f;
            let (w, h) = (f.w, f.h);
            {
                let kind = label;
                let mut check = |name: &str, g: &mut dyn FnMut()| {
                    runs += 1;
                    if !run(&format!("{name} [{kind}] round {round}"), g) {
                        *fails.entry(name.to_string()).or_default() += 1;
                    }
                };
                let found = std::cell::RefCell::new(Vec::new());
                check("hud::buttons", &mut || *found.borrow_mut() = hud::buttons(&f));
                if !found.borrow().is_empty() {
                    hit("frames with buttons found");
                }
                let mut bs = found.borrow().clone();
                bs.extend((0..3).map(|_| a_box(w, h)));
                let ws = words(w, h, 8);
                check("hud::prompts", &mut || {
                    let _ = hud::prompts(&f, &bs, &ws);
                });
                check("hud::card", &mut || {
                    let _ = hud::card(&ws, a_box(w, h));
                });
                for _ in 0..3 {
                    check("hud::step", &mut || hud::step(&f, &ocr, &|en: &str| (en.len() % 2 == 0).then(|| "عربي".to_string()), &mut |_| {}, false));
                    check("hud::into_state", &mut || {
                        let mut s = serde_json::json!({});
                        hud::into_state(&mut s);
                        for o in s["fork_hud"].as_array().into_iter().flatten() {
                            hit(if o["id"] == "fork_vehicle" { "TV states with a vehicle card" } else { "TV states with prompts" });
                        }
                    });
                }
                check("hud::read_frame", &mut || {
                    let (_, ps, card) = hud::read_frame(&f, &ocr);
                    if !ps.is_empty() {
                        hit("read_frame: prompts made");
                    }
                    if ps.iter().any(|p| p.en == "BACK") {
                        hit("read_frame: a BACK prompt");
                    }
                    if card.is_some() {
                        hit("read_frame: a card made");
                    }
                });
                check("phone_fix::cast_phone", &mut || {
                    let _ = phone_fix::cast_phone(&f.rgba, w, h);
                });
                check("phone::find_screen (original)", &mut || {
                    let _ = phone::find_screen(&f.rgba, w, h);
                });
                check("phone_fix::tinted_in", &mut || {
                    phone_fix::tint_afresh();
                    let _ = phone_fix::tinted_in(&f.rgba, w, h, || phone::find_screen(&f.rgba, w, h));
                });
                let mut screens_: Vec<(u32, u32, u32, u32)> = if w < 48 || h < 48 {
                    Vec::new()
                } else {
                    (0..3)
                        .map(|_| {
                            let (sw, sh) = ((w / 8).max(24) + below(w * 3 / 8 + 1), (h / 4).max(24) + below(h * 13 / 20 + 1));
                            let (sw, sh) = (sw.min(w), sh.min(h));
                            let x = match below(3) { 0 => w - sw, 1 => w - sw + below(5), _ => below(w - sw + 1) };
                            let y = match below(3) { 0 => h - sh, 1 => h - sh + below(5), _ => below(h - sh + 1) };
                            (x, y, sw, sh)
                        })
                        .collect()
                };
                if let Some(s) = phone::find_screen(&f.rgba, w, h) {
                    hit("frames with a phone found (the original's search)");
                    screens_.push(s);
                }
                if let Some(s) = phone_fix::cast_phone(&f.rgba, w, h) {
                    hit("frames with a phone-shaped warm light");
                    screens_.push(s);
                }
                for scr in screens_ {
                    let inside = scr.0 + scr.2 <= w && scr.1 + scr.3 <= h;
                    let tag = if inside { "" } else { " (box past the edge)" };
                    check(&format!("phone::screen_quad (original){tag}"), &mut || {
                        let _ = phone::screen_quad(&f.rgba, w, h, scr);
                    });
                    let q = if inside { phone::screen_quad(&f.rgba, w, h, scr) } else { None };
                    hit(if inside { "screens in the frame" } else { "screens a few pixels past its edge" });
                    if phone_fix::corners(&f.rgba, w, h, scr).is_some() {
                        hit("screens with corners found (words, left side worked on)");
                    }
                    check(&format!("phone_fix::seed_corners/corners{tag}"), &mut || {
                        phone_fix::seed_corners(&f.rgba, w, h, scr, q);
                        let _ = phone_fix::corners(&f.rgba, w, h, scr);
                    });
                    check(&format!("phone_fix::screen_left{tag}"), &mut || {
                        for y in [0, h / 2, h.saturating_sub(1), h, h + 2, scr.1, scr.1 + scr.3] {
                            let _ = phone_fix::screen_left(&f.rgba, w, h, scr, y);
                        }
                    });
                    check(&format!("phone::screen_bg (original, with this copy's hook){tag}"), &mut || {
                        let (y0, y1) = (scr.1 + scr.3 / 4, scr.1 + scr.3 / 2);
                        let _ = phone::screen_bg(&f.rgba, w, h, scr, y0, y1);
                    });
                    check(&format!("phone_fix::letters_rows{tag}"), &mut || {
                        for _ in 0..4 {
                            let _ = phone_fix::letters_rows(&f.rgba, w, h, a_box(w, h));
                        }
                    });
                    let mut ws2 = words(w, h, 10);
                    check(&format!("phone_fix::screen_words{tag}"), &mut || phone_fix::screen_words(&mut ws2, &f.rgba, w, h, scr));
                    let mut ws3 = words(w, h, 10);
                    check(&format!("phone_fix::tight_boxes{tag}"), &mut || phone_fix::tight_boxes(&mut ws3, &f.rgba, w, h, scr));
                    let mut ws4 = words(w, h, 10);
                    check("phone_fix::drop_shapes", &mut || phone_fix::drop_shapes(&mut ws4));
                    let mut ws5 = words(w, h, 10);
                    let quad = [(scr.0 as f64, scr.1 as f64), ((scr.0 + scr.2) as f64, scr.1 as f64 + 3.0), ((scr.0 + scr.2) as f64, (scr.1 + scr.3) as f64), (scr.0 as f64 + 2.0, (scr.1 + scr.3) as f64)];
                    check("phone_fix::off_screen", &mut || phone_fix::off_screen(&mut ws5, quad, scr));
                    let mut ws6 = words(w, h, 10);
                    check("phone_fix::apart_from_title", &mut || phone_fix::apart_from_title(&mut ws6));
                    let pieces: Vec<Piece> = (0..4)
                        .map(|_| {
                            let r = a_box(w, h);
                            let look = if inside && r.0 + r.2 <= w && r.1 + r.3 <= h { phone::look_of(&f.rgba, w, h, r, scr) } else { Default::default() };
                            Piece { rect: r, en: "LOREM".into(), title: below(2) == 0, name: None, look, split: None, avatar: None, preview: None, badge: None, emoji: Vec::new(), bubble: None }
                        })
                        .collect();
                    let mut p1 = pieces.clone();
                    check(&format!("phone_fix::text_colours{tag}"), &mut || phone_fix::text_colours(&mut p1, &f.rgba, w, h));
                    let mut p2 = pieces.clone();
                    let ws7 = words(w, h, 6);
                    check("phone_fix::emoji_words", &mut || phone_fix::emoji_words(&mut p2, &ws7, scr.0, scr.1));
                    let p3 = pieces.clone();
                    check(&format!("phone_fix::keep_pieces{tag}"), &mut || {
                        let _ = phone_fix::keep_pieces(&f.rgba, w, h, scr, p3.clone());
                        let _ = phone_fix::keep_pieces(&f.rgba, w, h, scr, p3.clone());
                    });
                    check("phone_fix::steady_box", &mut || {
                        let _ = phone_fix::steady_box(scr, std::time::Instant::now());
                    });
                }
                check("presence::text_in (the measurement log's unread-text finder)", &mut || {
                    for centred in [false, true] {
                        for _ in 0..3 {
                            let r = [(below(1300) as f64 - 150.0) / 1000.0, (below(1300) as f64 - 150.0) / 1000.0, below(1200) as f64 / 1000.0, below(1200) as f64 / 1000.0];
                            let _ = presence::text_in(f, r, centred);
                        }
                        let _ = presence::text_in(f, [0.1, 0.8, 0.8, 0.2], centred);
                        let _ = presence::text_in(f, [0.0, 0.0, 1.0, 1.0], centred);
                    }
                });
                check("evidence::region_diff", &mut || {
                    for _ in 0..3 {
                        let r = Rect { x: (below(1200) as f64 - 100.0) / 1000.0, y: (below(1200) as f64 - 100.0) / 1000.0, w: below(1100) as f64 / 1000.0, h: below(1100) as f64 / 1000.0 };
                        let sig = screens::region_sig(&f, &r);
                        let _ = evidence::region_diff(&f, &r, &sig);
                    }
                });
                phone_fix::gone();
            }
        }
    }
    println!("{runs} runs, {} kinds of panic; the reading asked {} times", fails.len(), READS.load(Ordering::Relaxed));
    for (k, n) in COVER.lock().unwrap().iter() {
        println!("  covered: {k}: {n}");
    }
    for p in [vi_translator_core::fork::contain::Part::Hud, vi_translator_core::fork::contain::Part::Phone, vi_translator_core::fork::contain::Part::Pages, vi_translator_core::fork::contain::Part::TvLevels] {
        println!("  {p:?} turned off: {}", vi_translator_core::fork::contain::down(p));
    }
    for (k, n) in &fails {
        println!("  {k}: {n}");
    }
    let faults = WHERE.lock().unwrap().len();
    if faults > 0 || !fails.is_empty() {
        println!("{faults} faults");
        std::process::exit(1);
    }
}
