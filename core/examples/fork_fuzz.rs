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
// (on 2.0.3, this copy's parts come back phase by phase, each with its own checks here: the phone's (phase 3) are back,
// with the Xbox layer's fixes on; the prompts and the card's (phase 4) to come — the pictures, boxes and words made for
// them are kept for them meanwhile)
#![allow(dead_code, unused_imports, unused_variables)]
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};

use vi_translator_core::fork::{evidence, help_fix, phone_fix, presence};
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

/// A line as the reading gives it: anywhere in a picture `w` × `h` and past it, level or slanted, of any height (none,
/// a pixel, a picture's), now and then backwards (its right end before its left).
fn odd_line(w: u32, h: u32) -> vi_translator_core::ocr::TextLine {
    let (x, y) = (span(-40, w as i64 + 40) as f64, span(-40, h as i64 + 40) as f64);
    let len = span(-20, w as i64) as f64;
    vi_translator_core::ocr::TextLine { t: TEXTS[below(TEXTS.len() as u32) as usize].to_string(), l: [x, y], r: [x + len, y + span(-30, 30) as f64], h: [0.0, 1.0, span(2, 80) as f64, h as f64][below(4) as usize] }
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
    let ocr = Ocr::with_engine(Box::new(FuzzText));
    // (this copy's fixes for the phone on an Xbox: on, as on the user's Xbox — the switch on, an Xbox the source)
    vi_translator_core::fork::xbox_pages::set_switch(true);
    vi_translator_core::fork::xbox_pages::follow("xbox:probe");
    assert!(vi_translator_core::fork::xbox_pages::fixes(), "the Xbox layer's fixes didn't turn on");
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
                // (the original's phone search on these frames, as the reading gives them)
                check("phone::find_screen (original)", &mut || {
                    let _ = phone::find_screen(&f.rgba, w, h);
                });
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
                // phase 3, the phone on an Xbox (fork/phone_fix.rs), with the fixes on: a phone or not by its buttons and
                // its screen's shape; a message's notice cut off the box under it; a map pin's card under the chat's bar;
                // the chat's picture at the bar's end — on the original's phone search's box (or a box anywhere, past the
                // edges) and its own picture to read, the lines the reading gives anywhere in it and past it
                check("phone_fix::is_phone", &mut || {
                    for _ in 0..3 {
                        let buttons: Vec<_> = (0..below(4)).map(|_| (a_box(w, h), TEXTS[below(TEXTS.len() as u32) as usize].to_string())).collect();
                        // (the original's own search's box, or a box anywhere: with its buttons a phone's or not)
                        let scr = if below(2) == 0 { phone::find_phone(&f.rgba, w, h).unwrap_or_else(|| a_box(w, h)) } else { a_box(w, h) };
                        // (its detail anywhere — none, the pause menu's blur, a soft stream's, 2.0.3's least and more — and a
                        // phone up or not)
                        let detail = [0.0, 0.00005, 0.0003, 0.002, 0.0179, 0.018, 0.05][below(7) as usize];
                        let up = below(2) == 0;
                        let _ = phone_fix::detail_ok(detail, up);
                        if phone_fix::is_phone(below(2) == 0, &buttons, scr, f, detail, up) {
                            hit("phone_fix::is_phone: a phone");
                        }
                    }
                });
                check("phone_fix::bubble_alone", &mut || {
                    for _ in 0..3 {
                        let _ = phone_fix::bubble_alone(&f.rgba, w, h, a_box(w, h));
                    }
                });
                check("phone_fix::pin_under_the_bar", &mut || {
                    for _ in 0..3 {
                        let (bar, line) = (odd_line(w, h), odd_line(w, h));
                        let ink = |_: &vi_translator_core::ocr::TextLine| ["#41afd1", "#fcfcfc", "", "#zz", "#4"][below(5) as usize].to_string();
                        let emojis = vec![Some(vi_translator_core::phone_read::EmojiAt { x: span(-50, w as i64 * 2) as f64, y: span(-50, h as i64 * 2) as f64, w: below(80) as f64, h: below(80) as f64, img: String::new(), ch: None }), None];
                        let _ = phone_fix::pin_under_the_bar(&bar, &line, span(-5, 60) as f64, &ink, &emojis);
                    }
                });
                check("phone_fix::tv_phone (the chat's picture)", &mut || {
                    let scr = if below(2) == 0 { phone::find_phone(&f.rgba, w, h) } else { Some(a_box(w, h)) };
                    let Some(scr) = scr else { return };
                    let Some(shot) = vi_translator_core::phone_read::shot(f, scr) else { return };
                    for title in ["Donnie", "@ShirleyBaker", "", "Moses Watkins, Ja…", "A"] {
                        let mut lines: Vec<_> = (0..below(4)).map(|_| odd_line(shot.crop.w, shot.crop.h)).collect();
                        if let Some(l) = lines.first_mut() {
                            l.t = title.to_string();
                        }
                        let lines = phone_fix::lines_for_the_picture(&lines);
                        let _ = phone_fix::tv_phone(f, scr, &shot, &lines, title, "ar");
                    }
                    // and a chat's bar drawn on the frame: its name's line where the reading would give it (level or
                    // slanted, of any height), a round picture at the bar's end — anywhere about the box, against the
                    // picture's edges and past them, so the picture's own search and its cut-out are reached
                    let (lh, slant) = (span(1, 60) as f64, span(-15, 15) as f64 / 100.0);
                    let end = (scr.0 + scr.2) as f64;
                    let (xa, xb) = (scr.0 as f64 + scr.2 as f64 * 0.4, scr.0 as f64 + scr.2 as f64 * 0.6);
                    let ya = span(scr.1 as i64 - 20, (scr.1 + scr.3) as i64 + 20) as f64;
                    let (cx, cy, r) = (end - 1.5 * lh, ya + slant * (end - 1.5 * lh - (xa + xb) / 2.0), lh * (0.3 + below(70) as f64 / 100.0));
                    let mut rgba = f.rgba.clone();
                    for y in 0..h {
                        for x in 0..w {
                            let (fx, fy) = (x as f64, y as f64);
                            let on_bar = fx >= scr.0 as f64 && fx < end && (fy - (ya + slant * (fx - (xa + xb) / 2.0))).abs() < lh;
                            let on_disk = (fx - cx).powi(2) + (fy - cy).powi(2) < r * r;
                            if on_bar || on_disk {
                                let i = ((y * w + x) * 4) as usize;
                                rgba[i..i + 3].copy_from_slice(if on_disk { &[120, 70, 40] } else { &[200, 200, 205] });
                            }
                        }
                    }
                    let g = FrameData { w, h, rgba, seq: 1 };
                    let Some(shot) = vi_translator_core::phone_read::shot(&g, scr) else { return };
                    let (x0, y0, k) = (shot.frame_x(0.0), shot.frame_y(0.0), 1.0 / (shot.frame_x(1.0) - shot.frame_x(0.0)));
                    let ys = |x: f64| ya + slant * (x - (xa + xb) / 2.0);
                    let bar = vi_translator_core::ocr::TextLine { t: "Donnie".into(), l: [(xa - x0) * k, (ys(xa) - y0) * k], r: [(xb - x0) * k, (ys(xb) - y0) * k], h: lh * k };
                    let lines = phone_fix::lines_for_the_picture(&[bar]);
                    if let Some(v) = phone_fix::tv_phone(&g, scr, &shot, &lines, "Donnie", ["ar", "en", "fr"][below(3) as usize]) {
                        if !v["header"].is_null() {
                            hit("phone_fix::tv_phone: a chat's picture found (a made-up bar)");
                        }
                    }
                });
                // #32, GTA VI's help box on an Xbox (fork/help_fix.rs), with the fixes on: what's known of the box on
                // each frame (the box up by its letters, one read before, a new one), its own rows to read, and a box as
                // the reading gives it remembered — on the original's `find` (on a picture it can be given: from 360
                // tall) or a zone anywhere and past the edges; the box's place, icons and pitch anywhere; the state kept
                // from frame to frame (the picture's size changing under a box up). And the TV's watch on each frame
                // taken (the capture's thread), the pass's translation for the box, the help step not run, the TV's
                // state: frames numbered at random (older, newer, the same)
                check("help_fix (the help box by its letters)", &mut || {
                    let taken = std::sync::Arc::new(FrameData { w, h, rgba: f.rgba.clone(), seq: 1 + below(1000) as u64 });
                    help_fix::watch(&taken);
                    for _ in 0..3 {
                        let found = match below(3) {
                            0 if h >= 360 => vi_translator_core::helpbox::find(&f.rgba, w, h),
                            1 => None,
                            _ => Some(a_box(w, h)),
                        };
                        let look = help_fix::look(f, found);
                        if matches!(look, help_fix::Look::Known(..)) {
                            hit("help_fix: a box known by its letters");
                        }
                        let mut memo = None;
                        let _ = look.same(below(2) == 0, &mut memo, &[1, 2, 3]);
                        let Some(z) = look.zone(found) else { continue };
                        let _ = help_fix::tight(f, z);
                        let hb = vi_translator_core::helpbox::HelpBox {
                            rect: a_box(w, h),
                            en: TEXTS[below(TEXTS.len() as u32) as usize].to_string(),
                            rows: Vec::new(),
                            icons: (0..below(3)).map(|_| a_box(w, h)).collect(),
                            fg: [205, 205, 205],
                            pitch: [0, 1, 2, 33, h][below(5) as usize],
                        };
                        help_fix::read(f, z, (below(4) != 0).then_some(&hb));
                        hit("help_fix: a box read");
                        let v = (below(3) != 0).then(|| serde_json::json!({ "ar": "نص", "rect": [0.1, 0.2, 0.3, 0.1] }));
                        help_fix::shown(&taken, v.as_ref());
                        help_fix::watch(&taken);
                    }
                    if below(5) == 0 {
                        help_fix::off();
                    }
                    let mut state = serde_json::json!({ "help": null, "screen": null });
                    help_fix::into_state(&mut state);
                    if !state["help"].is_null() {
                        hit("help_fix: the TV given a box's translation");
                    }
                    let _ = help_fix::grace();
                });
                check("evidence::region_diff", &mut || {
                    for _ in 0..3 {
                        let r = Rect { x: (below(1200) as f64 - 100.0) / 1000.0, y: (below(1200) as f64 - 100.0) / 1000.0, w: below(1100) as f64 / 1000.0, h: below(1100) as f64 / 1000.0 };
                        let sig = screens::region_sig(&f, &r);
                        let _ = evidence::region_diff(&f, &r, &sig);
                    }
                });
            }
        }
    }
    println!("{runs} runs, {} kinds of panic; the reading asked {} times", fails.len(), READS.load(Ordering::Relaxed));
    for (k, n) in COVER.lock().unwrap().iter() {
        println!("  covered: {k}: {n}");
    }
    for p in [vi_translator_core::fork::contain::Part::Hud, vi_translator_core::fork::contain::Part::Phone, vi_translator_core::fork::contain::Part::Pages, vi_translator_core::fork::contain::Part::TvLevels, vi_translator_core::fork::contain::Part::Help] {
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
