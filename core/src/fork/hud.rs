//! This copy's own overlays on Xbox, beside the subtitles (see FORK.md: "أوامر التفاعل وبطاقات المركبات"), each under
//! its own switch and drawn by this copy's own drawing in the TV page (`state["fork_hud"]`). Not a page: a page pauses
//! the subtitles' reading while it's up, and these come and go while people talk.
//!
//! - The prompts in the scene ("Ⓨ ⋮ FRIDGE", "Ⓧ COFFEE": a button by an object, its words right of it): looked for a
//!   few times a second with the Xbox icon finder (fork/xbox_icons.rs), their letters read alone (white on black) when
//!   their places change, translated as the buttons are; drawn just past the game's words. Not while a page or the
//!   phone is up.
//! - A vehicle's card (`xbox_vehicle`): the panel over the BACK prompt when a vehicle or a jet ski is looked at — its
//!   name (kept as the game writes it), rows of a title and a value ("ACCESS — REGISTERED", "SEATS — 2"), a value's
//!   coloured icon — drawn again beside the game's, translated. A dark panel or a light one; one row or several; each
//!   of its pages (the stick flips them) read when its letters change.
//! - The prompts at the bottom right ("GREET Ⓐ", "TAUNT Ⓧ"), as 1.6.5 found and read them: drawn only when the
//!   original's buttons page (with the Xbox layer) shows none — the two never drawn together; kept until the page is
//!   shown to read them all as well.
//!
//! A prompt at the bottom right is a line of text with a button just right of it: a solid light shape, about square,
//! taller than the letters, with a dark mark in it (the original's own test for a button's icon in a line, ocr.rs
//! `text_with_icons`, at the stream's levels). The text is read only when the buttons' places change (the scene behind
//! them moves all the time; the buttons don't), and translated like a page's words (the translation memory, the
//! session's translations, else the translator: shown once it comes). The prompts' switch (fork-settings.json:
//! `xbox_prompts`) covers the scene's and the bottom right's; with the Xbox layer on.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::contain::{self, Part};
use super::xbox_icons;
use super::xbox_pages;
use crate::frame::FrameData;
use crate::ocr::{Crop, Ocr, Word};

static PROMPTS_ON: AtomicBool = AtomicBool::new(false);
static VEHICLE_ON: AtomicBool = AtomicBool::new(false);
/// The switches as the reader last logged them (its two, and the Xbox layer's on an Xbox source): `u8::MAX` before.
static SWITCHES: AtomicU8 = AtomicU8::new(u8::MAX);

/// The vehicle card's switch (fork-settings.json: `xbox_vehicle`).
pub fn set_vehicle(on: bool) {
    VEHICLE_ON.store(on, Ordering::Relaxed);
}

fn vehicle_on() -> bool {
    VEHICLE_ON.load(Ordering::Relaxed) && xbox_pages::active()
}

/// The switch (fork-settings.json: `xbox_prompts`).
pub fn set_prompts(on: bool) {
    PROMPTS_ON.store(on, Ordering::Relaxed);
}

/// (with the Xbox layer on, whether this copy's fixes are or not: the fixes' own switch, `xbox_fixes_off`, is for
/// comparing the fixes with the layer's own way; these are features of their own, each under its own switch)
fn prompts_on() -> bool {
    PROMPTS_ON.load(Ordering::Relaxed) && xbox_pages::active()
}

/// The prompts looked for: for themselves, or for the vehicle's card over their BACK button. Each drawn, and its words
/// translated, under its own switch only (the card's switch alone drew the prompts too: no longer).
fn scanning() -> bool {
    prompts_on() || vehicle_on()
}

type Box4 = (u32, u32, u32, u32);

/// A prompt read: its word(s), where they are, its button (frame pixels), the word's colour, and the button's picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Prompt {
    pub en: String,
    pub text: Box4,
    pub icon: Box4,
    pub fg: [u8; 3],
    pub png: Option<String>,
}

/// The prompts up now and what they were read from (their buttons' places), the Arabic for each when known.
#[derive(Default)]
struct State {
    buttons: Vec<Box4>,
    read_at: Option<Instant>,
    /// the bottom right's prompts read again a second on, the same buttons where they were (their words settled)
    settled: bool,
    prompts: Vec<Prompt>,
    layout: Option<Value>,
    card: Option<Card>,
    card_layout: Option<Value>,
    /// the card's white letters when it was read (see `card_letters`), or when a read found none and when
    card_seen: Option<(Vec<bool>, Instant)>,
    /// the reader's last pass over a frame (the overlays drawn only while it's going on: see `into_state`)
    stepped: Option<Instant>,
    /// the scene's prompts: when they were last looked for and last found, as read, and their layout
    scene_at: Option<Instant>,
    scene_seen: Option<Instant>,
    scene: Vec<ScenePrompt>,
    scene_layout: Option<Value>,
    /// (where the scene's prompts were found when they were read — their icons and words — and when)
    scene_places: Vec<(Box4, Box4)>,
    scene_read_at: Option<Instant>,
}

/// A prompt in the scene, read: its words, where they are, its icons (the button, a "⋮"), the words' colour.
#[derive(Clone, Debug, PartialEq)]
pub struct ScenePrompt {
    pub en: String,
    pub text: Box4,
    pub icon: Box4,
    pub fg: [u8; 3],
}

static STATE: Mutex<State> = Mutex::new(State {
    buttons: Vec::new(),
    read_at: None,
    settled: false,
    prompts: Vec::new(),
    layout: None,
    card: None,
    card_layout: None,
    card_seen: None,
    stepped: None,
    scene_at: None,
    scene_seen: None,
    scene: Vec::new(),
    scene_layout: None,
    scene_places: Vec::new(),
    scene_read_at: None,
});

/// How long the overlays last with no pass of the reader over a frame (frames stopped, a page up: its pass ends
/// before this one's): the prompts of a moment ago are not drawn over the next thing.
const STALE: Duration = Duration::from_millis(1500);

/// A vehicle's card read: its name (kept as the game writes it), its rows (a title and its value, the value's icon cut
/// from the frame), where it is (frame pixels).
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub name: String,
    pub rows: Vec<(String, String, Option<String>)>,
    pub rect: Box4,
}

/// A vehicle's card from the words read over the BACK button (frame pixels; `back`: the button): its name, the lines
/// over its rows, and each row a title at its left and a value at its right — two groups of capitals or figures with a
/// wide gap between them, as the game draws "ACCESS ............ KEY CLONER", "SEATS .......... 2". At least
/// `min_rows` rows (one only under a name: a car's card can have one, "ACCESS — REGISTERED"), their titles on one left
/// edge and their values against one right edge, under a name of three lines at most that starts at that left edge
/// (not the pages' dots and the stick's icon over the card); or none.
pub fn card(words: &[Word], back: Box4, min_rows: usize) -> Option<(String, Vec<(String, String, Box4)>, Box4)> {
    // (a card's words: capitals and figures — "JASON'S '70 GANADO", "SEATS 2", "2010s MODERN")
    let caps = |t: &str| {
        let core = t.trim_matches(|c: char| !c.is_alphanumeric());
        let decade = core.strip_suffix('s').is_some_and(|d| d.len() >= 2 && d.chars().all(|c| c.is_ascii_digit()));
        !core.is_empty() && (decade || !core.chars().any(char::is_lowercase))
    };
    let mut ws: Vec<&Word> = words.iter().filter(|w| caps(&w.text) && w.rect.1 + w.rect.3 <= back.1).collect();
    if ws.len() < 3 {
        return None;
    }
    ws.sort_by_key(|w| w.rect.1 + w.rect.3 / 2);
    let mut lines: Vec<Vec<&Word>> = Vec::new();
    for w in ws {
        match lines.last_mut() {
            Some(l) if (w.rect.1 + w.rect.3 / 2).abs_diff(l[0].rect.1 + l[0].rect.3 / 2) * 2 <= l[0].rect.3 => l.push(w),
            _ => lines.push(vec![w]),
        }
    }
    // (each word as a prompt's: the marks the reading adds at its ends left out, "KEY, CLONER", "ACCESS:")
    let text = |ws: &[&Word]| {
        ws.iter().map(|w| w.text.trim_matches(|c: char| !c.is_alphanumeric() && c != '&' && c != '\'')).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ")
    };
    let span = |ws: &[&Word]| -> Box4 {
        let (x0, y0) = (ws.iter().map(|w| w.rect.0).min().unwrap_or(0), ws.iter().map(|w| w.rect.1).min().unwrap_or(0));
        let (x1, y1) = (ws.iter().map(|w| w.rect.0 + w.rect.2).max().unwrap_or(0), ws.iter().map(|w| w.rect.1 + w.rect.3).max().unwrap_or(0));
        (x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0))
    };
    let mut rows = Vec::new();
    // (each row's title's left and its value's right: the card's own edges; and each row's box)
    let mut edges: Vec<(u32, u32, u32)> = Vec::new();
    let mut boxes: Vec<Box4> = Vec::new();
    // (the lines before the rows: the vehicle's name, and what's over the card)
    let mut heads: Vec<(String, Box4)> = Vec::new();
    for mut l in lines {
        l.sort_by_key(|w| w.rect.0);
        let h = l.iter().map(|w| w.rect.3).max().unwrap_or(1);
        // (the widest gap between two words of the line: a row's title and value are far apart)
        let gap = l.windows(2).enumerate().map(|(i, p)| (i, p[1].rect.0.saturating_sub(p[0].rect.0 + p[0].rect.2))).max_by_key(|g| g.1);
        match gap {
            Some((i, g)) if g > h * 3 => {
                let (a, b) = l.split_at(i + 1);
                let r = b.last().map(|w| w.rect).unwrap_or_default();
                rows.push((text(a), text(b), (b[0].rect.0, r.1, r.0 + r.2 - b[0].rect.0, r.3)));
                edges.push((a[0].rect.0, r.0 + r.2, h));
                boxes.push(span(&l));
            }
            _ if rows.is_empty() => heads.push((text(&l), span(&l))),
            _ => {}
        }
    }
    if rows.len() < min_rows.max(1) {
        return None;
    }
    // (a card's rows line up: their titles on its left edge, their values against its right — a page's text over a
    // BACK, read as rows, doesn't (the photo studio's, in the user's pictures); and its name is a line or two at that
    // left edge, not a page's paragraph)
    let h = edges.iter().map(|e| e.2).max().unwrap_or(1).max(6);
    let lined = |k: fn(&(u32, u32, u32)) -> u32| {
        let (lo, hi) = (edges.iter().map(k).min().unwrap_or(0), edges.iter().map(k).max().unwrap_or(0));
        hi - lo <= h
    };
    let left = edges.iter().map(|e| e.0).min().unwrap_or(0);
    let name: Vec<&(String, Box4)> = heads.iter().filter(|(_, b)| b.0.abs_diff(left) <= h * 2).collect();
    if name.len() > 3 || (rows.len() < 2 && name.is_empty()) || !lined(|e| e.0) || !lined(|e| e.1) {
        return None;
    }
    let all: Vec<Box4> = boxes.iter().copied().chain(name.iter().map(|(_, b)| *b)).collect();
    let (x0, y0) = (all.iter().map(|b| b.0).min().unwrap_or(0), all.iter().map(|b| b.1).min().unwrap_or(0));
    let (x1, y1) = (all.iter().map(|b| b.0 + b.2).max().unwrap_or(0), all.iter().map(|b| b.1 + b.3).max().unwrap_or(0));
    Some((name.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>().join(" "), rows, (x0, y0, x1 - x0, y1 - y0)))
}

/// The zone the prompts are in (frame pixels): the picture's bottom right.
fn zone(w: u32, h: u32) -> Box4 {
    let (x0, y0) = (w * 80 / 100, h * 62 / 100);
    (x0, y0, w * 995 / 1000 - x0, h * 99 / 100 - y0)
}

fn lum(f: &FrameData, x: u32, y: u32) -> u8 {
    let i = ((y * f.w + x) * 4) as usize;
    f.rgba[i].max(f.rgba[i + 1]).max(f.rgba[i + 2])
}

/// The buttons in the zone: solid light shapes, about square, a dark mark inside (the original's icon test at the
/// stream's levels), as tall as a button can be at this size of picture. And a button held (a ring round it, the
/// game's "hold" prompt) whose own mark is too faint to tell: a trigger's "LT" on the stream, letters 20 to 35 levels
/// under its light, where a lamp's glow varies as much — the ring is the button then, a thin light ring about square
/// with a solid light shape in its middle. (In the user's 53 pictures and the 9 made from one, every such ring was a
/// button's: "TOURISTS" and "LOCAL" with LT, and the PlayStation's ◯ in older ones.)
pub fn buttons(f: &FrameData) -> Vec<Box4> {
    let (zx, zy, zw, zh) = zone(f.w, f.h);
    // (the stream's levels: these are on an Xbox only)
    let thr = xbox_pages::on_the_stream(200);
    // (a button is taller than the letters beside it: 27 px at 1080p, 41 with a hold's ring, the letters 18 — an outlined
    // letter's light part is about as square as a button's, but no taller than a letter)
    let (min_h, max_h) = ((f.h * 22 / 1000).max(8), f.h * 45 / 1000);
    let mut seen = vec![false; (zw * zh) as usize];
    let at = |x: u32, y: u32| ((y - zy) * zw + (x - zx)) as usize;
    let mut out = Vec::new();
    // (every light shape a ring's middle could be: its box and its pixels)
    let mut shapes: Vec<(Box4, u32)> = Vec::new();
    for y in zy..zy + zh {
        for x in zx..zx + zw {
            if seen[at(x, y)] || lum(f, x, y) <= thr {
                continue;
            }
            seen[at(x, y)] = true;
            let mut stack = vec![(x, y)];
            let (mut x0, mut y0, mut x1, mut y1, mut n) = (x, y, x, y, 0u32);
            while let Some((cx, cy)) = stack.pop() {
                (x0, y0, x1, y1, n) = (x0.min(cx), y0.min(cy), x1.max(cx), y1.max(cy), n + 1);
                for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                    let (nx, ny) = (cx as i32 + dx, cy as i32 + dy);
                    if nx < zx as i32 || ny < zy as i32 || nx >= (zx + zw) as i32 || ny >= (zy + zh) as i32 {
                        continue;
                    }
                    let (nx, ny) = (nx as u32, ny as u32);
                    if !seen[at(nx, ny)] && lum(f, nx, ny) > thr {
                        seen[at(nx, ny)] = true;
                        stack.push((nx, ny));
                    }
                }
            }
            let (bw, bh) = (x1 - x0 + 1, y1 - y0 + 1);
            if bh >= min_h / 3 && bh <= max_h * 2 {
                shapes.push(((x0, y0, bw, bh), n));
            }
            let ratio = bw as f64 / bh as f64;
            if bh < min_h || bh > max_h || !(0.75..=1.6).contains(&ratio) {
                continue;
            }
            let fill = n as f64 / (bw * bh) as f64;
            if !(0.42..=0.95).contains(&fill) {
                continue;
            }
            // (a dark mark inside: the letter or symbol of a button; a lamp or a sign's patch has none)
            let (ix0, ix1, iy0, iy1) = (x0 + bw / 5, x1 - bw / 5, y0 + bh / 5, y1 - bh / 5);
            let inner = ((ix1 - ix0 + 1) * (iy1 - iy0 + 1)).max(1) as f64;
            let dark = (iy0..=iy1).flat_map(|yy| (ix0..=ix1).map(move |xx| (xx, yy))).filter(|&(xx, yy)| lum(f, xx, yy) < 110).count() as f64;
            if dark < 0.04 * inner {
                continue;
            }
            out.push((x0, y0, bw, bh));
        }
    }
    // the held buttons: a ring with a solid shape in its middle, no button found in it already
    for &(r, n) in &shapes {
        let ratio = r.2 as f64 / r.3 as f64;
        let fill = n as f64 / (r.2 * r.3) as f64;
        if r.3 < min_h || r.3 > max_h * 11 / 10 || !(0.8..=1.25).contains(&ratio) || !(0.12..=0.40).contains(&fill) {
            continue;
        }
        let inside = |b: &Box4| b.0 > r.0 && b.1 > r.1 && b.0 + b.2 < r.0 + r.2 && b.1 + b.3 < r.1 + r.3;
        if out.iter().any(inside) {
            continue;
        }
        let (cx, cy) = (r.0 * 2 + r.2, r.1 * 2 + r.3);
        let middle = shapes.iter().any(|&(b, bn)| {
            inside(&b)
                && (b.0 * 2 + b.2).abs_diff(cx) * 5 <= r.2 * 2
                && (b.1 * 2 + b.3).abs_diff(cy) * 5 <= r.3 * 2
                && bn * 10 >= b.2 * b.3 * 6
                && b.3 * 10 >= r.3 * 4
        });
        if middle {
            out.push(r);
        }
    }
    out.sort_by_key(|b| (b.1, b.0));
    out
}

/// The prompts: each button with a line of words just left of it, its words as the reading gives them. `words` are in
/// frame pixels.
pub fn prompts(f: &FrameData, buttons: &[Box4], words: &[Word]) -> Vec<Prompt> {
    let mut out = Vec::new();
    for &b in buttons {
        let mid = b.1 + b.3 / 2;
        // the line's words: centred on the button's middle, ending within a button's width left of it — not a button
        // read as a "word" ("@", "©": the reading takes the buttons too)
        let on_a_button = |w: &Word| {
            buttons.iter().any(|o| {
                let ix = (w.rect.0 + w.rect.2).min(o.0 + o.2).saturating_sub(w.rect.0.max(o.0));
                let iy = (w.rect.1 + w.rect.3).min(o.1 + o.3).saturating_sub(w.rect.1.max(o.1));
                ix * iy * 2 > w.rect.2 * w.rect.3
            })
        };
        let mut line: Vec<&Word> = words
            .iter()
            .filter(|w| {
                let wm = w.rect.1 + w.rect.3 / 2;
                wm.abs_diff(mid) * 2 <= b.3 && w.rect.0 + w.rect.2 <= b.0 && w.rect.3 * 10 <= b.3 * 13 && !on_a_button(w)
            })
            .collect();
        line.sort_by_key(|w| w.rect.0);
        // (the words next to each other up to the button: what's further left is other text, or another button's —
        // a row of a page's buttons, "STUDIO Ⓐ SELECT Ⓑ BACK": each its own word)
        let mut keep: Vec<&Word> = Vec::new();
        let mut edge = b.0;
        for w in line.iter().rev() {
            let gap = edge.saturating_sub(w.rect.0 + w.rect.2);
            let between = buttons.iter().any(|o| *o != b && o.0 >= w.rect.0 + w.rect.2 && o.0 + o.2 <= edge && o.1 < b.1 + b.3 && b.1 < o.1 + o.3);
            if gap > b.3 * 3 / 2 || between {
                break;
            }
            keep.push(w);
            edge = w.rect.0;
        }
        keep.reverse();
        let en = keep.iter().map(|w| w.text.trim_matches(|c: char| !c.is_alphanumeric() && c != '&' && c != '\'')).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
        let letters = en.chars().filter(|c| c.is_alphabetic()).count();
        // (a prompt's words: capitals, two letters at the least)
        if letters < 2 || en.chars().any(|c| c.is_lowercase()) {
            continue;
        }
        let x0 = keep.iter().map(|w| w.rect.0).min().unwrap_or(0);
        let y0 = keep.iter().map(|w| w.rect.1).min().unwrap_or(0);
        let x1 = keep.iter().map(|w| w.rect.0 + w.rect.2).max().unwrap_or(0);
        let y1 = keep.iter().map(|w| w.rect.1 + w.rect.3).max().unwrap_or(0);
        let text = (x0, y0, x1 - x0, y1 - y0);
        out.push(Prompt { en, text, icon: b, fg: words_fg(f, text), png: None });
    }
    out.sort_by_key(|p| p.icon.1);
    out
}

/// Words' colour (frame pixels: their box): their light ink — white, or a greyed-out prompt's grey — at the console's
/// levels.
fn words_fg(f: &FrameData, text: Box4) -> [u8; 3] {
    let mut ink: Vec<u8> = Vec::new();
    // (within the frame: the reading's boxes are a pixel taller than the letters, past the picture's edge at its
    // bottom — read there, the reading's thread went down)
    for y in (text.1..(text.1 + text.3).min(f.h)).step_by(2) {
        for x in (text.0..(text.0 + text.2).min(f.w)).step_by(2) {
            let l = lum(f, x, y);
            if l > 120 {
                ink.push(l);
            }
        }
    }
    ink.sort_unstable();
    let g = ink.get(ink.len() * 3 / 4).copied().unwrap_or(205);
    let g = ((g as f64 + 12.0) / 0.86).round().clamp(0.0, 255.0) as u8;
    [g, g, g]
}

/// A button's picture cut from the frame, its shape only (the original's `icon_png`), at the stream's levels.
fn button_png(f: &FrameData, b: Box4) -> Option<String> {
    let pad = 4;
    let (x0, y0) = (b.0.saturating_sub(pad), b.1.saturating_sub(pad));
    let (x1, y1) = ((b.0 + b.2 + pad).min(f.w), (b.1 + b.3 + pad).min(f.h));
    let crop = Crop::from_frame(&f.rgba, f.w, f.h, x0 as f64 / f.w as f64, y0 as f64 / f.h as f64, (x1 - x0) as f64 / f.w as f64, (y1 - y0) as f64 / f.h as f64)?;
    crate::ocr::icon_png(&crop, (b.0 - x0, b.1 - y0, b.2, b.3), xbox_pages::on_the_stream(200))
}

/// The layout the TV page draws (a page's buttons, each beside its word), from the prompts and their Arabic: the
/// original's own `ScreenLayout`, so it has every part its drawing reads.
fn layout(f: &FrameData, prompts: &[Prompt], arabic: &dyn Fn(&str) -> Option<String>) -> Option<Value> {
    use crate::screens::{Button, Rect, ScreenLayout};
    let (w, h) = (f.w as f64, f.h as f64);
    let frac = |r: Box4| Rect { x: r.0 as f64 / w, y: r.1 as f64 / h, w: r.2 as f64 / w, h: r.3 as f64 / h };
    let buttons: Vec<Button> = prompts
        .iter()
        .filter_map(|p| {
            let ar = arabic(&p.en)?;
            Some(Button {
                en: p.en.clone(),
                ar,
                icon: p.png.clone(),
                icon_rect: Some(frac(p.icon)),
                text_rect: frac(p.text),
                fg: format!("#{:02x}{:02x}{:02x}", p.fg[0], p.fg[1], p.fg[2]),
                beside: true,
                outline: true,
                ..Default::default()
            })
        })
        .collect();
    (!buttons.is_empty()).then(|| serde_json::to_value(ScreenLayout { id: "fork_prompts".into(), buttons, ..Default::default() }).unwrap_or_default())
}

/// The words the reading finds in the prompts' zone (frame pixels).
pub fn zone_words(f: &FrameData, ocr: &Ocr) -> Vec<Word> {
    let (zx, zy, zw, zh) = zone(f.w, f.h);
    Crop::from_frame(&f.rgba, f.w, f.h, zx as f64 / f.w as f64, zy as f64 / f.h as f64, zw as f64 / f.w as f64, zh as f64 / f.h as f64)
        .and_then(|c| ocr.recognize(&c).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|w| Word { rect: (w.rect.0 + zx, w.rect.1 + zy, w.rect.2, w.rect.3), ..w })
        .collect()
}

/// A button's line read on its own (frame pixels): the crop left of it — up to twelve buttons' heights, a little taller
/// than it, short of its ring — read for white letters (`Prep::WhiteOrColour`), else, when that reading makes no
/// prompt of it, with the crop's own white letters cut out and made three times bigger. The whole zone read at once
/// (the scene behind, the other buttons, a ring beside a word) lost a prompt's word one time in three; each line on its
/// own, read so, lost 1 in 36 in the user's pictures and the 9 made from one, and costs less (three small crops, 10
/// ms each here, where the zone took 50 to 90).
fn line_words(f: &FrameData, ocr: &Ocr, b: Box4) -> Vec<Word> {
    let (x1, y0, y1) = (b.0.saturating_sub(2), b.1.saturating_sub(b.3 / 4), (b.1 + b.3 + b.3 / 4).min(f.h));
    let x0 = x1.saturating_sub(b.3 * 12);
    if x1 <= x0 + 8 || y1 <= y0 + 8 {
        return Vec::new();
    }
    let Some(crop) = Crop::from_frame(&f.rgba, f.w, f.h, x0 as f64 / f.w as f64, y0 as f64 / f.h as f64, (x1 - x0) as f64 / f.w as f64, (y1 - y0) as f64 / f.h as f64) else {
        return Vec::new();
    };
    let at = |ws: Vec<Word>, k: u32| -> Vec<Word> { ws.into_iter().map(|w| Word { rect: (w.rect.0 / k + x0, w.rect.1 / k + y0, (w.rect.2 / k).max(1), (w.rect.3 / k).max(1)), ..w }).collect() };
    let first = at(ocr.recognize_with(&crop, crate::ocr::Prep::WhiteOrColour).unwrap_or_default(), 1);
    if !prompts(f, &[b], &first).is_empty() {
        return first;
    }
    // (the crop's white letters: its brightest channel against its own light, black on white, three times bigger)
    let mut v: Vec<u8> = crop.rgba.chunks(4).map(|p| p[0].max(p[1]).max(p[2])).collect();
    v.sort_unstable();
    let cut = ((v[v.len() * 97 / 100] as u32 * 80 / 100).max(140)) as u8;
    let mut white = crop.rgba.clone();
    for p in white.chunks_mut(4) {
        let o = if p[0].max(p[1]).max(p[2]) >= cut { 255 } else { 0 };
        p[..3].copy_from_slice(&[o, o, o]);
    }
    let Some(img) = image::RgbaImage::from_raw(crop.w, crop.h, white) else { return first };
    let img = image::imageops::resize(&img, crop.w * 3, crop.h * 3, image::imageops::FilterType::Triangle);
    let big = Crop { w: img.width(), h: img.height(), rgba: img.into_raw() };
    let second = at(ocr.recognize_with(&big, crate::ocr::Prep::Brightest).unwrap_or_default(), 3);
    if prompts(f, &[b], &second).is_empty() { first } else { second }
}

/// The prompts on a frame, read now (their words, colours and buttons' pictures): each button's line on its own.
fn read_prompts(f: &FrameData, ocr: &Ocr, found: &[Box4]) -> Vec<Prompt> {
    let mut words: Vec<Word> = Vec::new();
    for &b in found {
        for w in line_words(f, ocr, b) {
            // (a row of buttons: a word read in two lines' crops, once)
            let again = words.iter().any(|o| {
                let ix = (w.rect.0 + w.rect.2).min(o.rect.0 + o.rect.2).saturating_sub(w.rect.0.max(o.rect.0));
                let iy = (w.rect.1 + w.rect.3).min(o.rect.1 + o.rect.3).saturating_sub(w.rect.1.max(o.rect.1));
                ix * iy * 2 > w.rect.2.min(o.rect.2) * w.rect.3.min(o.rect.3)
            });
            if !again {
                words.push(w);
            }
        }
    }
    let mut ps = prompts(f, found, &words);
    for p in &mut ps {
        p.png = button_png(f, p.icon);
    }
    ps
}

/// The vehicle's card over a BACK button, read now (each row's value with its icon, when it has one). `min_rows`: see
/// `card`. Its words read by the game pages' reader (2.0.3's PaddleOCR once it's ready, as the pages and the map's cards
/// are; the system's until then).
fn read_card(f: &FrameData, ocr: &Ocr, back: Box4, min_rows: usize) -> Option<Card> {
    let words = card_words(f, ocr, back);
    card(&words, back, min_rows).map(|(name, rows, rect)| Card {
        name,
        rows: rows.into_iter().map(|(t, v, vr)| (t, v, icon_near(f, vr, back).and_then(|b| button_png(f, b)))).collect(),
        rect,
    })
}

/// The words over a BACK button where a vehicle's card is (frame pixels), as the game pages' reader reads them: from a
/// quarter of the picture's width left of the button's right edge (the card is a fifth of it wide, against that edge),
/// and from 55 % of its height down to the button. (A third of what 1.6.5 read, left of the card: the reader's time
/// goes with the area it looks over.)
pub fn card_words(f: &FrameData, ocr: &Ocr, back: Box4) -> Vec<Word> {
    let x1 = (back.0 + back.2 + 4).min(f.w);
    let (x0, y0) = (x1.saturating_sub(f.w * 26 / 100), f.h * 55 / 100);
    let (zw, zh) = (x1.saturating_sub(x0), back.1.saturating_sub(y0));
    if zw == 0 || zh == 0 {
        return Vec::new();
    }
    Crop::from_frame(&f.rgba, f.w, f.h, x0 as f64 / f.w as f64, y0 as f64 / f.h as f64, zw as f64 / f.w as f64, zh as f64 / f.h as f64)
        .and_then(|c| ocr.pages().recognize(&c).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|w| Word { rect: (w.rect.0 + x0, w.rect.1 + y0, w.rect.2, w.rect.3), ..w })
        .collect()
}

/// A row's icon by its value (frame pixels; `vr`: the value's box — the pages' reader's box can take the icon in — and
/// `back`, the BACK button the card stands over): the coloured points' bounds from the value's middle to the card's
/// right edge (the button's), made square; none when under an eighth of a line's square is coloured (the card's
/// letters and panel are grey, its icons teal, orange, red; the scene right of the card never looked at).
fn icon_near(f: &FrameData, vr: Box4, back: Box4) -> Option<Box4> {
    let lh = vr.3.max(4);
    let x0 = (vr.0 + vr.2 / 2).min(f.w);
    let x1 = (vr.0 + vr.2 + lh * 5 / 2).min(back.0 + back.2 + 2).min(f.w);
    let (y0, y1) = (vr.1.saturating_sub(lh / 2), (vr.1 + vr.3 + lh / 2).min(f.h));
    let (mut b, mut n) = ((u32::MAX, u32::MAX, 0u32, 0u32), 0u32);
    for y in y0..y1 {
        for x in x0..x1 {
            let k = ((y * f.w + x) * 4) as usize;
            let p = &f.rgba[k..k + 3];
            if p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2]) > 60 {
                b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
                n += 1;
            }
        }
    }
    if n * 8 < lh * lh {
        return None;
    }
    let (bw, bh) = (b.2 - b.0 + 1, b.3 - b.1 + 1);
    let side = bw.max(bh);
    Some(((b.0 + bw / 2).saturating_sub(side / 2), (b.1 + bh / 2).saturating_sub(side / 2), side, side))
}

/// Where a vehicle's card is over its BACK button (frame pixels): a fifth of the picture's width left of the button's
/// right edge, from a fifth of its height above the button to just over it.
fn card_band(f: &FrameData, back: Box4) -> Box4 {
    let x1 = (back.0 + back.2).min(f.w);
    let (x0, y0, y1) = (x1.saturating_sub(f.w * 19 / 100), back.1.saturating_sub(f.h * 20 / 100), back.1.saturating_sub(f.h * 3 / 100));
    (x0, y0, x1 - x0, y1.saturating_sub(y0).max(1))
}

/// How much of a box (frame pixels) is one grey panel, on a grid: points of little colour (channels within 30) within
/// 35 levels of the box's middle brightness. A vehicle's card is a panel, dark or light with the scene behind it — 85 to
/// 92 % in the session's pictures of a car's and a jet ski's (the jet ski's lighter one only 58 % dark: the darkness
/// 1.6.5 asked for, 60 %, missed it); 44 to 51 % where a BACK had no card over it (the bank's deposit, 94 % dark).
fn panel(f: &FrameData, b: Box4) -> f64 {
    let mut pts: Vec<(u8, u8)> = Vec::with_capacity(512);
    for j in 0..16u32 {
        for i in 0..32u32 {
            let (x, y) = ((b.0 + b.2 * (2 * i + 1) / 64).min(f.w - 1), (b.1 + b.3 * (2 * j + 1) / 32).min(f.h - 1));
            let k = ((y * f.w + x) * 4) as usize;
            let p = &f.rgba[k..k + 3];
            let (hi, lo) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
            pts.push((hi, hi - lo));
        }
    }
    let mut ls: Vec<u8> = pts.iter().map(|p| p.0).collect();
    ls.sort_unstable();
    let mid = ls[ls.len() / 2];
    pts.iter().filter(|(l, c)| *c <= 30 && l.abs_diff(mid) <= 35).count() as f64 / pts.len() as f64
}

/// A card's panel (see `panel`): at least this share.
const PANEL: f64 = 0.7;

/// A card's white letters (frame pixels: its box), on a grid of 64 × 32: what changes when another vehicle is looked
/// at, and not with the world round the card.
fn card_letters(f: &FrameData, b: Box4) -> Vec<bool> {
    let mut out = Vec::with_capacity(64 * 32);
    for j in 0..32u32 {
        for i in 0..64u32 {
            let (x, y) = ((b.0 + b.2 * (2 * i + 1) / 128).min(f.w - 1), (b.1 + b.3 * (2 * j + 1) / 64).min(f.h - 1));
            out.push(lum(f, x, y) > 160);
        }
    }
    out
}

/// The same letters: under 2 % of the grid's points differ (a letter changed is more; the stream's noise, less).
fn same_letters(a: &[bool], b: &[bool]) -> bool {
    a.len() == b.len() && a.iter().zip(b).filter(|(x, y)| x != y).count() * 50 < a.len()
}

/// A frame read as the reader reads it, all at once, for the tools (`--fork-hud`): its buttons, its prompts, and the
/// vehicle's card over their BACK. Whatever the switches.
pub fn read_frame(f: &FrameData, ocr: &Ocr) -> (Vec<Box4>, Vec<Prompt>, Option<Card>) {
    let found = buttons(f);
    let ps = if found.is_empty() { Vec::new() } else { read_prompts(f, ocr, &found) };
    let card = ps.iter().find(|p| p.en == "BACK").and_then(|p| read_card(f, ocr, p.icon, if panel(f, card_band(f, p.icon)) >= PANEL { 1 } else { 2 }));
    (found, ps, card)
}

/// A word's Arabic as the buttons page has it (engine.rs' marked hook): the original's menu words, the session's
/// translations of the pages' words, else the memory's (its terms kept).
pub fn known_word(en: &str, cache: &std::collections::HashMap<String, String>, memory: &Mutex<crate::memory::Memory>) -> Option<String> {
    crate::screens::menu_word(en).map(String::from).or_else(|| cache.get(en).cloned()).or_else(|| {
        let m = memory.lock().ok()?;
        m.get(en, &[], &[]).map(|(segs, _)| segs.iter().map(|s| s.0.as_str()).collect::<String>()).filter(|ar| !ar.trim().is_empty() && crate::translate::keeps_terms(en, ar))
    })
}

/// One pass of the reader: the overlays on this frame (`ocr` reads their words, when their places changed), their
/// Arabic from `known` (the memory, the session's translations, the layout's words), the others asked of the
/// translator with `ask`. `phone`: the phone is up (its buttons are the phone's); `page`: a game's page is up (its
/// buttons are the original's, and nothing of the scene shows past it); `official`: the original's buttons page is on
/// the TV (its prompts drawn, ours not: read again only when their places change, for the card's BACK).
pub fn step(f: &FrameData, ocr: &Ocr, known: &dyn Fn(&str) -> Option<String>, ask: &mut dyn FnMut(&str), phone: bool, page: bool, official: bool) {
    // (held apart from the reading: a fault here turns these overlays off, not the translation — contain.rs)
    contain::run(Part::Hud, || (), || pass(f, ocr, known, ask, phone, page, official))
}

/// (the bottom right's prompts and the card, gone)
fn clear_bottom(s: &mut State) {
    (s.buttons, s.read_at, s.prompts, s.layout) = (Vec::new(), None, Vec::new(), None);
    (s.card, s.card_layout, s.card_seen) = (None, None, None);
}

/// The diagnostic log's record of an overlay changed (fork/linelog.rs, while it's on): what was found and read, what
/// it will be drawn with.
fn log(what: &str, fields: Value) {
    if crate::fork::linelog::on() {
        let mut v = json!({ "what": what });
        if let (Some(o), Value::Object(m)) = (v.as_object_mut(), fields) {
            o.extend(m);
        }
        crate::fork::linelog::emit("hud", v);
    }
}

/// The log's record of the switches as the reader sees them, when they change (and first, once the log is on): the
/// prompts', the card's, and whether the Xbox layer is on with an Xbox source. (The overlays not drawn in a session
/// because their switches were off, its log says so: the previous session's didn't.)
fn note_switches() {
    if !crate::fork::linelog::on() {
        return;
    }
    let now = PROMPTS_ON.load(Ordering::Relaxed) as u8 | (VEHICLE_ON.load(Ordering::Relaxed) as u8) << 1 | (xbox_pages::active() as u8) << 2;
    if SWITCHES.swap(now, Ordering::Relaxed) != now {
        log("switches", json!({ "prompts": now & 1 != 0, "vehicle": now & 2 != 0, "xbox_layer": now & 4 != 0 }));
    }
}

fn pass(f: &FrameData, ocr: &Ocr, known: &dyn Fn(&str) -> Option<String>, ask: &mut dyn FnMut(&str), phone: bool, page: bool, official: bool) {
    note_switches();
    let mut s = STATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if !scanning() || phone || page {
        if s.layout.is_some() || s.card_layout.is_some() || s.scene_layout.is_some() {
            log("off", json!({ "phone": phone, "page": page, "prompts_on": prompts_on(), "vehicle_on": vehicle_on() }));
        }
        *s = State::default();
        return;
    }
    s.stepped = Some(Instant::now());
    if prompts_on() {
        scene_pass(f, ocr, &mut s, known, ask);
    } else {
        (s.scene, s.scene_layout, s.scene_places, s.scene_at, s.scene_seen, s.scene_read_at) = (Vec::new(), None, Vec::new(), None, None, None);
    }
    let found = buttons(f);
    if found.is_empty() {
        if !s.buttons.is_empty() {
            log("prompts", json!({ "en": [] }));
        }
        clear_bottom(&mut s);
        return;
    }
    // (the same buttons in the same places, read less than a second ago: the same prompts. The original's buttons
    // page on the TV: read again once a second on — their words settled, a word misread as they came in read right,
    // as the page reads again once still — then only when they move: each second's read cost the reader 60–180 ms,
    // measured, for prompts the TV doesn't draw. BACK among them is the card's)
    let near = |a: &Box4, b: &Box4| a.0.abs_diff(b.0) <= 4 && a.1.abs_diff(b.1) <= 4 && a.2.abs_diff(b.2) <= 4 && a.3.abs_diff(b.3) <= 4;
    let same = found.len() == s.buttons.len() && found.iter().zip(&s.buttons).all(|(a, b)| near(a, b));
    let due = s.read_at.is_none_or(|t| t.elapsed() > Duration::from_secs(1));
    if !same || (due && !(official && s.settled)) {
        let t = Instant::now();
        let ps = read_prompts(f, ocr, &found);
        if !same || ps.iter().map(|p| &p.en).ne(s.prompts.iter().map(|p| &p.en)) {
            log("prompts", json!({ "en": ps.iter().map(|p| p.en.clone()).collect::<Vec<_>>(), "buttons": found.len(), "ms": t.elapsed().as_millis() as u64 }));
        }
        s.prompts = ps;
        s.buttons = found;
        s.read_at = Some(Instant::now());
        s.settled = same;
    }
    if prompts_on() {
        for p in &s.prompts {
            if known(&p.en).is_none() {
                ask(&p.en);
            }
        }
        let l = layout(f, &s.prompts, known);
        if l != s.layout {
            log("prompts_ar", json!({ "ar": l.as_ref().and_then(|l| l["buttons"].as_array()).map(|a| a.iter().map(|b| json!([b["en"], b["ar"]])).collect::<Vec<_>>()) }));
        }
        s.layout = l;
    } else {
        s.layout = None;
    }
    // the vehicle's card, over the BACK button: read when a panel is there and its letters changed (see `card_band`,
    // `panel`, `card_letters`) — not each pass a BACK is up with no card over it (130 ms a read, measured: each pass
    // while it was up, before)
    if vehicle_on() {
        match s.prompts.iter().find(|p| p.en == "BACK").map(|p| p.icon) {
            Some(back) if panel(f, card_band(f, back)) >= PANEL => {
                let area = s.card.as_ref().map(|c| c.rect).unwrap_or_else(|| card_band(f, back));
                let letters = card_letters(f, area);
                let again = match (&s.card, &s.card_seen) {
                    // (a card read: again when its letters changed — another vehicle, another of its pages)
                    (Some(_), Some((old, _))) => !same_letters(old, &letters),
                    // (none found there: again when its letters changed — a card fading in —, or 5 s on: a read takes
                    // the pages' reader half a second here, a BACK over a grey panel with no card read every 1.5 s, as
                    // in 1.6.5, would take a third of the reading's time)
                    (None, Some((old, at))) => !same_letters(old, &letters) || at.elapsed() >= Duration::from_secs(5),
                    _ => true,
                };
                if again {
                    let t = Instant::now();
                    s.card = read_card(f, ocr, back, 1);
                    let area = s.card.as_ref().map(|c| c.rect).unwrap_or(area);
                    s.card_seen = Some((card_letters(f, area), Instant::now()));
                    log("card", json!({
                        "name": s.card.as_ref().map(|c| c.name.clone()),
                        "rows": s.card.as_ref().map(|c| c.rows.iter().map(|(t, v, i)| json!([t, v, i.is_some()])).collect::<Vec<_>>()),
                        "ms": t.elapsed().as_millis() as u64,
                    }));
                }
            }
            _ => {
                if s.card.is_some() {
                    log("card", json!({ "name": null }));
                }
                s.card = None;
                s.card_seen = None;
            }
        }
        // (a value of figures alone, "2", kept as it is: nothing to translate)
        let value_ar = |v: &str| if v.chars().any(char::is_alphabetic) { known(v) } else { Some(v.to_string()) };
        let l = s.card.as_ref().map(|c| {
            let (w, h) = (f.w as f64, f.h as f64);
            for (t, v, _) in &c.rows {
                for en in [t, v] {
                    if en.chars().any(char::is_alphabetic) && known(en).is_none() {
                        ask(en);
                    }
                }
            }
            json!({
                "fork_kind": "vehicle", "id": "fork_vehicle", "name": c.name,
                "rect": { "x": c.rect.0 as f64 / w, "y": c.rect.1 as f64 / h, "w": c.rect.2 as f64 / w, "h": c.rect.3 as f64 / h },
                "rows": c.rows.iter().map(|(t, v, icon)| json!({ "en": t, "ar": known(t), "value_en": v, "value_ar": value_ar(v), "icon": icon })).collect::<Vec<_>>(),
            })
        });
        if l != s.card_layout && l.is_some() {
            log("card_ar", json!({ "rows": l.as_ref().and_then(|l| l["rows"].as_array()).map(|a| a.iter().map(|r| json!([r["en"], r["ar"], r["value_en"], r["value_ar"]])).collect::<Vec<_>>()) }));
        }
        s.card_layout = l;
    } else {
        s.card = None;
        s.card_layout = None;
    }
}

/// Where the scene's prompts are looked for (frame pixels): the picture's middle — the bottom right's buttons, the
/// dialogue's lines and the help box at the top left out.
fn scene_zone(w: u32, h: u32) -> Box4 {
    (w / 10, h * 12 / 100, w * 8 / 10, h * 78 / 100)
}

/// How often the scene is looked at for its prompts (a look: 2.7 ms here at p50, about 13 on the user's PC).
const SCENE_EVERY: Duration = Duration::from_millis(300);
/// How long the scene's prompts stay once not found (an icon fading for a frame, the camera passing by).
const SCENE_KEEP: Duration = Duration::from_millis(700);

/// The scene's prompts on this pass: looked for every `SCENE_EVERY`, read when their places changed (or one was not
/// read, again after a second and a half), their Arabic from `known`, the others asked.
fn scene_pass(f: &FrameData, ocr: &Ocr, s: &mut State, known: &dyn Fn(&str) -> Option<String>, ask: &mut dyn FnMut(&str)) {
    let now = Instant::now();
    if s.scene_at.is_none_or(|t| now.duration_since(t) >= SCENE_EVERY) {
        s.scene_at = Some(now);
        let found: Vec<xbox_icons::Prompt> =
            xbox_icons::prompts(f, scene_zone(f.w, f.h), xbox_icons::Side::Right, &xbox_icons::LEVELS).into_iter().filter(|p| p.words.is_some() && p.letters >= 2).collect();
        if found.is_empty() {
            if !s.scene_places.is_empty() && s.scene_seen.is_none_or(|t| now.duration_since(t) >= SCENE_KEEP) {
                (s.scene, s.scene_places, s.scene_read_at) = (Vec::new(), Vec::new(), None);
                log("scene", json!({ "en": [] }));
            }
        } else {
            s.scene_seen = Some(now);
            let d = (f.h / 270).max(4);
            let near = |a: Box4, b: Box4| a.0.abs_diff(b.0) <= d && a.1.abs_diff(b.1) <= d && a.2.abs_diff(b.2) <= d && a.3.abs_diff(b.3) <= d;
            let places: Vec<(Box4, Box4)> = found.iter().map(|p| (p.rect, p.words.unwrap_or_default())).collect();
            let same = places.len() == s.scene_places.len() && places.iter().zip(&s.scene_places).all(|(a, b)| near(a.0, b.0) && near(a.1, b.1));
            let unread = s.scene.len() < places.len() && s.scene_read_at.is_none_or(|t| now.duration_since(t) >= Duration::from_millis(1500));
            if !same || unread {
                let t = Instant::now();
                s.scene = found.iter().filter_map(|p| read_scene(f, ocr, p)).collect();
                (s.scene_places, s.scene_read_at) = (places, Some(now));
                log("scene", json!({ "en": s.scene.iter().map(|p| p.en.clone()).collect::<Vec<_>>(), "found": found.len(), "ms": t.elapsed().as_millis() as u64 }));
            }
        }
    }
    for p in &s.scene {
        if known(&p.en).is_none() {
            ask(&p.en);
        }
    }
    let l = scene_layout(f, &s.scene, known);
    if l != s.scene_layout && l.is_some() {
        log("scene_ar", json!({ "ar": l.as_ref().and_then(|l| l["items"].as_array()).map(|a| a.iter().map(|b| json!([b["en"], b["ar"]])).collect::<Vec<_>>()) }));
    }
    s.scene_layout = l;
}

/// A scene's prompt read: its letters alone (`xbox_icons::letters_image`: white on black, the wall and the icons left
/// out) at twice their size, by the game pages' reader (as the card); capitals, two letters at the least.
fn read_scene(f: &FrameData, ocr: &Ocr, p: &xbox_icons::Prompt) -> Option<ScenePrompt> {
    let w = p.words?;
    let m = ((f.h as f64 * 0.006).round() as u32).max(2);
    let x0 = w.0.saturating_sub(m).max(p.rect.0 + p.rect.2 + 1);
    let y0 = w.1.saturating_sub(m);
    let r = (x0, y0, (w.0 + w.2 + m).min(f.w).saturating_sub(x0), (w.1 + w.3 + m).min(f.h).saturating_sub(y0));
    let (lw, lh, rgba, _) = xbox_icons::letters_image(f, r, &xbox_icons::LEVELS)?;
    let img = image::RgbaImage::from_raw(lw, lh, rgba)?;
    let img = image::imageops::resize(&img, lw * 2, lh * 2, image::imageops::FilterType::Triangle);
    let words = ocr.pages().recognize(&Crop { w: lw * 2, h: lh * 2, rgba: img.into_raw() }).ok()?;
    let en = words.iter().map(|t| t.text.trim_matches(|c: char| !c.is_alphanumeric() && c != '&' && c != '\'')).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
    (en.chars().filter(|c| c.is_alphabetic()).count() >= 2 && !en.chars().any(char::is_lowercase)).then(|| ScenePrompt { en, text: w, icon: p.rect, fg: words_fg(f, w) })
}

/// The scene's prompts for the TV page (`fork_kind` "scene"): each translated one, where the game's words and icons are
/// (fractions of the picture), its words' colour.
fn scene_layout(f: &FrameData, scene: &[ScenePrompt], arabic: &dyn Fn(&str) -> Option<String>) -> Option<Value> {
    let (w, h) = (f.w as f64, f.h as f64);
    let frac = |r: Box4| json!({ "x": r.0 as f64 / w, "y": r.1 as f64 / h, "w": r.2 as f64 / w, "h": r.3 as f64 / h });
    let items: Vec<Value> = scene
        .iter()
        .filter_map(|p| {
            let ar = arabic(&p.en)?;
            Some(json!({ "en": p.en, "ar": ar, "text_rect": frac(p.text), "icon_rect": frac(p.icon), "fg": format!("#{:02x}{:02x}{:02x}", p.fg[0], p.fg[1], p.fg[2]) }))
        })
        .collect();
    (!items.is_empty()).then(|| json!({ "fork_kind": "scene", "id": "fork_scene", "items": items }))
}

/// The scene's prompts found and read on a frame, for the tools (`--fork-hud`): whatever the switches.
pub fn read_scene_frame(f: &FrameData, ocr: &Ocr) -> (usize, Vec<ScenePrompt>) {
    let found: Vec<xbox_icons::Prompt> =
        xbox_icons::prompts(f, scene_zone(f.w, f.h), xbox_icons::Side::Right, &xbox_icons::LEVELS).into_iter().filter(|p| p.words.is_some() && p.letters >= 2).collect();
    (found.len(), found.iter().filter_map(|p| read_scene(f, ocr, p)).collect())
}

/// The overlays for a TV's state (`state["fork_hud"]`: layouts the TV page draws beside the subtitles).
pub fn into_state(state: &mut Value) {
    contain::run(Part::Hud, || (), || overlays_into(state))
}

fn overlays_into(state: &mut Value) {
    let s = STATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    // (a game's page up: its own buttons are drawn by the original, translated, and nothing of the scene shows past
    // it; the reader's last pass long ago — frames stopped —: the overlays of a moment ago not drawn over the next
    // thing)
    if state.get("screen").is_some_and(|v| !v.is_null()) || s.stepped.is_none_or(|t| t.elapsed() > STALE) {
        return;
    }
    // (the original's buttons page showing the bottom right's prompts, translated: this copy's own not drawn too)
    let official = state.get("buttons").is_some_and(|v| !v.is_null());
    let (p, v) = (prompts_on(), vehicle_on());
    let scene = s.scene_layout.as_ref().filter(|_| p).and_then(|l| not_said(l, state));
    let list: Vec<Value> = s.layout.iter().filter(|_| p && !official).chain(s.card_layout.iter().filter(|_| v)).cloned().chain(scene).collect();
    if !list.is_empty() {
        state["fork_hud"] = Value::Array(list);
    }
}

/// The scene's prompts the original doesn't show already (`state`: what the TV is sent): one whose words a subtitle
/// line has — a prompt low in the middle is where the subtitles are read, and the original shows it as one when its
/// memory knows it — or a button of its buttons page has, left out: each translation drawn once, the original's. None
/// left: none.
fn not_said(l: &Value, state: &Value) -> Option<Value> {
    let key = |t: &str| t.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_uppercase).collect::<String>();
    let mut said: Vec<String> = state["shown"].as_object().map(|m| m.values().filter_map(|v| v["en"].as_str()).map(key).collect()).unwrap_or_default();
    said.extend(state["buttons"]["buttons"].as_array().into_iter().flatten().filter_map(|b| b["en"].as_str()).map(key));
    let mut l = l.clone();
    if let Some(items) = l["items"].as_array_mut() {
        items.retain(|i| i["en"].as_str().map(key).is_none_or(|k| k.is_empty() || !said.iter().any(|s| s.contains(&k))));
        if items.is_empty() {
            return None;
        }
    }
    Some(l)
}

#[cfg(test)]
mod tests {
    use super::*;

    // A dark picture at 1080p with prompts at the bottom right as the game draws them at the stream's levels: each a
    // word (light letters) and, a little right of it, a light disc with a dark letter in it.
    fn frame(rows: &[(&str, u32)]) -> (FrameData, Vec<Word>) {
        let (w, h) = (1920u32, 1080u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for p in rgba.chunks_mut(4) {
            p.copy_from_slice(&[50, 60, 40, 255]);
        }
        let mut put = |x: u32, y: u32, v: u8| {
            let i = ((y * w + x) * 4) as usize;
            rgba[i..i + 3].copy_from_slice(&[v, v, v]);
        };
        let mut words = Vec::new();
        for &(t, y) in rows {
            // the button: a disc 30 px across at x 1846, its middle at y; a dark letter in it
            let (cx, cy) = (1861.0, y as f64);
            for yy in y - 16..y + 16 {
                for xx in 1844..1878u32 {
                    let (dx, dy) = (xx as f64 + 0.5 - cx, yy as f64 + 0.5 - cy);
                    if dx * dx + dy * dy <= 225.0 {
                        put(xx, yy, if dx.abs() < 3.0 && dy.abs() < 6.0 { 15 } else { 205 });
                    }
                }
            }
            // the word: letters 18 px tall ending 14 px left of the button (thin strokes, as letters)
            let ww = 16 * t.len() as u32;
            let x0 = 1830 - ww;
            for yy in y - 9..y + 9 {
                for xx in (x0..1830).step_by(4) {
                    put(xx, yy, 205);
                }
            }
            words.push(Word { text: t.into(), rect: (x0, y - 9, ww, 18), line: 0 });
        }
        (FrameData { w, h, rgba, seq: 1 }, words)
    }

    #[test]
    fn fork_the_prompts_are_their_words_and_buttons_at_the_bottom_right() {
        xbox_pages::test_active(Some(true));
        let (f, words) = frame(&[("GREET", 900), ("TAUNT", 960), ("LOCALS", 1020)]);
        let bs = buttons(&f);
        assert_eq!(bs.len(), 3, "{bs:?}");
        let ps = prompts(&f, &bs, &words);
        assert_eq!(ps.iter().map(|p| p.en.as_str()).collect::<Vec<_>>(), ["GREET", "TAUNT", "LOCALS"]);
        // white at the console's levels, each word left of its button
        assert!(ps.iter().all(|p| p.fg[0] >= 250 && p.text.0 + p.text.2 <= p.icon.0));
        // the layout the TV page draws: each Arabic beside its word, with its button, only once translated
        let l = layout(&f, &ps, &|en| (en != "LOCALS").then(|| format!("ع {en}"))).expect("a layout");
        let b = l["buttons"].as_array().unwrap();
        assert_eq!(b.len(), 2);
        assert_eq!((b[0]["ar"].as_str(), b[0]["beside"].as_bool(), b[0]["outline"].as_bool()), (Some("ع GREET"), Some(true), Some(true)));
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_a_vehicles_card_is_its_name_and_rows_of_a_title_and_a_value() {
        // the card read over BACK (1080p, as in the user's own screenshot): the name on two lines, three rows
        let w = |t: &str, x: u32, y: u32, ww: u32| Word { text: t.into(), rect: (x, y, ww, 18), line: 0 };
        let words = vec![
            w("GALLIVANTER", 1330, 760, 120), w("BALLER", 1330, 786, 70),
            w("ACCESS:", 1330, 835, 70), w("KEY,", 1700, 835, 40), w("CLONER", 1745, 835, 75),
            w("SECURITY", 1330, 880, 90), w("ALARMED", 1735, 880, 85),
            w("TRACKER", 1330, 925, 85), w("STANDARD", 1725, 925, 95),
            w("a", 1400, 700, 10),
        ];
        let (name, rows, rect) = card(&words, (1853, 1024, 27, 27), 2).expect("a card");
        assert_eq!(name, "GALLIVANTER BALLER");
        assert_eq!(rows.iter().map(|r| (r.0.as_str(), r.1.as_str())).collect::<Vec<_>>(), [("ACCESS", "KEY CLONER"), ("SECURITY", "ALARMED"), ("TRACKER", "STANDARD")]);
        assert!(rect.0 == 1330 && rect.0 + rect.2 >= 1820);
        // a single row (a line of text with a gap, over a BACK): no card
        assert!(card(&words[2..5], (1853, 1024, 27, 27), 2).is_none());
        assert!(card(&words[2..5], (1853, 1024, 27, 27), 1).is_none(), "one row under no name");
        // a page's text over a BACK, read as rows: its "titles" and "values" on no edge of a card's
        let page = vec![
            w("LOREM", 1330, 835, 70), w("IPSUM", 1600, 835, 70),
            w("DOLOR", 1410, 880, 70), w("SIT", 1745, 880, 40),
            w("AMET", 1350, 925, 70), w("ELIT", 1660, 925, 50),
        ];
        assert!(card(&page, (1853, 1024, 27, 27), 2).is_none());
    }

    #[test]
    fn fork_a_jet_skis_card_has_figures_and_a_cars_card_one_row() {
        // the session's jet ski (1080p): its name on two lines, five rows, two of them figures and one a decade; over
        // the card its pages' dots and the stick's icon, read as an "R" at its right
        let w = |t: &str, x: u32, y: u32, ww: u32| Word { text: t.into(), rect: (x, y, ww, 16), line: 0 };
        let words = vec![
            w("R", 1830, 628, 14),
            w("SEASHARK", 1385, 680, 80), w("HYDROBLAST", 1385, 702, 100),
            w("TYPE", 1385, 755, 40), w("PERSONAL", 1690, 755, 80), w("WATERCRAFT", 1775, 755, 100),
            w("ERA", 1385, 803, 30), w("2010s", 1765, 803, 50), w("MODERN", 1820, 803, 55),
            w("SEATS", 1385, 851, 50), w("2", 1865, 851, 10),
            w("STORAGE", 1385, 899, 70), w("4", 1865, 899, 10),
            w("BODY", 1385, 947, 45), w("CONDITION", 1435, 947, 90), w("SCRAP", 1825, 947, 50),
        ];
        let (name, rows, rect) = card(&words, (1853, 1024, 27, 27), 2).expect("the jet ski's card");
        assert_eq!(name, "SEASHARK HYDROBLAST");
        assert_eq!(
            rows.iter().map(|r| (r.0.as_str(), r.1.as_str())).collect::<Vec<_>>(),
            [("TYPE", "PERSONAL WATERCRAFT"), ("ERA", "2010s MODERN"), ("SEATS", "2"), ("STORAGE", "4"), ("BODY CONDITION", "SCRAP")]
        );
        assert_eq!(rect.1, 680, "from its name down, not its pages' dots");
        // the session's car: one row under its name — a card on a panel only
        let car = vec![w("VAPID", 1385, 795, 50), w("JASON'S", 1385, 817, 70), w("'70", 1460, 817, 30), w("GANADO", 1495, 817, 65), w("ACCESS", 1385, 873, 60), w("REGISTERED", 1700, 873, 100)];
        let (name, rows, _) = card(&car, (1853, 1024, 27, 27), 1).expect("the car's card");
        assert_eq!((name.as_str(), rows.len()), ("VAPID JASON'S '70 GANADO", 1));
        assert!(card(&car, (1853, 1024, 27, 27), 2).is_none());
    }

    #[test]
    fn fork_a_cards_panel_dark_or_light_and_not_the_scene() {
        let frame = |paint: &dyn Fn(u32, u32) -> [u8; 3]| {
            let (w, h) = (1920u32, 1080u32);
            let mut rgba = vec![255u8; (w * h * 4) as usize];
            for y in 0..h {
                for x in 0..w {
                    let i = ((y * w + x) * 4) as usize;
                    rgba[i..i + 3].copy_from_slice(&paint(x, y));
                }
            }
            FrameData { w, h, rgba, seq: 1 }
        };
        let back = (1853, 1023, 27, 28);
        // (a panel with rows of white letters on it, every 48 px a line of them)
        let letters = |x: u32, y: u32| y % 48 < 14 && x % 9 < 3 && (1400..1820).contains(&x);
        for grey in [62u8, 85, 140] {
            let f = frame(&|x, y| if letters(x, y) { [235, 235, 235] } else { [grey, grey, grey + 6] });
            assert!(panel(&f, card_band(&f, back)) >= PANEL, "a panel of {grey}");
        }
        // the scene: a street's colours and the bank's dark wood, uneven
        let f = frame(&|x, y| [((x * 7 + y * 3) % 160) as u8, ((x * 3 + y * 11) % 120) as u8, ((x + y * 5) % 90) as u8]);
        assert!(panel(&f, card_band(&f, back)) < PANEL);
        // a value's icon by it, found whole — the reader's box for the value without it, or with it in —; nothing right of
        // the card (a red scene there)
        let f = frame(&|x, y| if (1844..1874).contains(&x) && (900..930).contains(&y) { [40, 190, 170] } else if x > 1882 { [200, 40, 40] } else { [235, 235, 235] });
        assert_eq!(icon_near(&f, (1730, 905, 108, 20), back), Some((1844, 900, 30, 30)));
        assert_eq!(icon_near(&f, (1730, 905, 145, 20), back), Some((1844, 900, 30, 30)));
        let f = frame(&|x, _| if x > 1882 { [200, 40, 40] } else { [235, 235, 235] });
        assert_eq!(icon_near(&f, (1760, 905, 112, 20), back), None);
    }

    /// A reading that reads the same words whatever it is given.
    struct Says(&'static str);
    impl crate::ocr::TextEngine for Says {
        fn read(&self, _: &[u8], w: u32, h: u32) -> anyhow::Result<Vec<crate::ocr::RawWord>> {
            Ok(vec![crate::ocr::RawWord { line: 0, text: self.0.into(), x: 2.0, y: 2.0, w: (w as f64 - 4.0).max(1.0), h: (h as f64 - 4.0).max(1.0) }])
        }
    }

    #[test]
    fn fork_a_prompt_in_the_scene_read_and_drawn_with_its_arabic() {
        let _one = SWITCHES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        xbox_pages::test_active(Some(true));
        set_prompts(true);
        *STATE.lock().unwrap() = State::default();
        // "Ⓨ ⋮ FRIDGE" by the fridge (1080p): the button, a dark disc with three light dots, then the word
        let mut c = crate::fork::xbox_icons::tests::Canvas::new(1920, 1080, 50);
        c.button(500.0, 400.0, [215, 215, 215]);
        c.disc(534.0, 400.0, 13.0, [72, 72, 72], 1.0);
        for y in [392, 400, 408] {
            c.disc(534.0, y as f64, 2.5, [213, 213, 213], 0.0);
        }
        c.word(560, 391, 6, [215, 215, 215]);
        let mut asked = Vec::new();
        let ocr = Ocr::with_engine(Box::new(Says("FRIDGE")));
        // (the Arabic not known yet: asked of the translator, nothing drawn)
        step(&c.f, &ocr, &|_| None, &mut |en| asked.push(en.to_string()), false, false, false);
        assert_eq!(asked, ["FRIDGE"]);
        let mut st = json!({});
        into_state(&mut st);
        assert!(st.get("fork_hud").is_none());
        // (known: drawn just past the game's word, where it is)
        step(&c.f, &ocr, &|en| (en == "FRIDGE").then(|| "الثلاجة".to_string()), &mut |_| {}, false, false, false);
        let mut st = json!({ "buttons": null });
        into_state(&mut st);
        let l = &st["fork_hud"][0];
        assert_eq!((l["id"].as_str(), l["items"][0]["en"].as_str(), l["items"][0]["ar"].as_str()), (Some("fork_scene"), Some("FRIDGE"), Some("الثلاجة")));
        assert!((l["items"][0]["text_rect"]["x"].as_f64().unwrap() - 560.0 / 1920.0).abs() < 0.002);
        // a page up, or the phone: none of the scene's
        step(&c.f, &ocr, &|_| Some("الثلاجة".into()), &mut |_| {}, false, true, false);
        let mut st = json!({});
        into_state(&mut st);
        assert!(st.get("fork_hud").is_none());
        set_prompts(false);
        *STATE.lock().unwrap() = State::default();
        xbox_pages::test_active(None);
    }

    /// A reading that counts how often it is asked.
    struct Counts(std::sync::Arc<std::sync::atomic::AtomicUsize>);
    impl crate::ocr::TextEngine for Counts {
        fn read(&self, _: &[u8], w: u32, h: u32) -> anyhow::Result<Vec<crate::ocr::RawWord>> {
            self.0.fetch_add(1, Ordering::Relaxed);
            Ok(vec![crate::ocr::RawWord { line: 0, text: "GREET".into(), x: 2.0, y: 2.0, w: (w as f64 - 4.0).max(1.0), h: (h as f64 - 4.0).max(1.0) }])
        }
    }

    #[test]
    fn fork_the_prompts_not_read_again_each_second_while_the_originals_page_is_on_the_tv() {
        let _one = SWITCHES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        xbox_pages::test_active(Some(true));
        set_prompts(true);
        *STATE.lock().unwrap() = State::default();
        let (f, _) = frame(&[("GREET", 960)]);
        let n = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let ocr = Ocr::with_engine(Box::new(Counts(n.clone())));
        let known = |_: &str| Some("ع".to_string());
        step(&f, &ocr, &known, &mut |_| {}, false, false, true);
        let first = n.load(Ordering::Relaxed);
        assert!(first > 0, "read once found");
        // (a second and more later, the same buttons where they were: the original's page on the TV, read again once —
        // their words settled — then not again; off the TV, read again each second)
        let ago = || STATE.lock().unwrap().read_at = Instant::now().checked_sub(Duration::from_millis(1500));
        ago();
        step(&f, &ocr, &known, &mut |_| {}, false, false, true);
        let settled = n.load(Ordering::Relaxed);
        assert!(settled > first, "read again once, settled");
        ago();
        step(&f, &ocr, &known, &mut |_| {}, false, false, true);
        assert_eq!(n.load(Ordering::Relaxed), settled, "not read again");
        ago();
        step(&f, &ocr, &known, &mut |_| {}, false, false, false);
        assert!(n.load(Ordering::Relaxed) > settled, "read again");
        set_prompts(false);
        *STATE.lock().unwrap() = State::default();
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_a_held_buttons_ring_is_its_button_when_its_own_mark_is_faint() {
        xbox_pages::test_active(Some(true));
        // a held trigger (1080p, at the stream's levels): a ring 40 px across, 4 thick; in its middle a light box 22 tall
        // whose letters are only 25 levels under it; a word left of the ring
        let (w, h) = (1920u32, 1080u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for p in rgba.chunks_mut(4) {
            p.copy_from_slice(&[50, 60, 40, 255]);
        }
        let mut put = |x: u32, y: u32, v: u8| {
            let i = ((y * w + x) * 4) as usize;
            rgba[i..i + 3].copy_from_slice(&[v, v, v]);
        };
        let (cx, cy) = (1860.0, 1000.0);
        for yy in 975..1025u32 {
            for xx in 1835..1885u32 {
                let d = ((xx as f64 + 0.5 - cx).powi(2) + (yy as f64 + 0.5 - cy).powi(2)).sqrt();
                if (16.0..=20.0).contains(&d) {
                    put(xx, yy, 210);
                }
            }
        }
        for yy in 989..1011u32 {
            for xx in 1849..1871u32 {
                let letter = (1854..1857).contains(&xx) || (1862..1865).contains(&xx) || (1005..1008).contains(&yy);
                put(xx, yy, if letter { 185 } else { 210 });
            }
        }
        for yy in 991..1009u32 {
            for xx in (1700..1830).step_by(4) {
                put(xx, yy, 205);
            }
        }
        let f = FrameData { w, h, rgba, seq: 1 };
        let bs = buttons(&f);
        assert_eq!(bs, [(1840, 980, 40, 40)], "the ring, its box");
        let words = [Word { text: "LOREM".into(), rect: (1700, 991, 130, 18), line: 0 }];
        let ps = prompts(&f, &bs, &words);
        assert_eq!(ps.iter().map(|p| p.en.as_str()).collect::<Vec<_>>(), ["LOREM"]);
        // a ring with nothing in its middle (a sign's outline, a wheel's rim): no button
        let mut empty = f;
        for yy in 989..1011u32 {
            for xx in 1849..1871u32 {
                let i = ((yy * w + xx) * 4) as usize;
                empty.rgba[i..i + 3].copy_from_slice(&[50, 60, 40]);
            }
        }
        assert!(buttons(&empty).is_empty());
        xbox_pages::test_active(None);
    }

    /// (the tests that turn the switches on and hold the prompts' state, one at a time: the app's, shared)
    static SWITCHES: Mutex<()> = Mutex::new(());

    #[test]
    fn fork_each_overlay_under_its_own_switch() {
        let _one = SWITCHES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        xbox_pages::test_active(Some(true));
        {
            let mut s = STATE.lock().unwrap();
            s.layout = Some(json!({ "id": "fork_prompts" }));
            s.card_layout = Some(json!({ "id": "fork_vehicle" }));
            s.scene_layout = Some(json!({ "id": "fork_scene" }));
            s.stepped = Some(Instant::now());
        }
        let ids = |p: bool, v: bool| {
            set_prompts(p);
            set_vehicle(v);
            let mut st = json!({});
            into_state(&mut st);
            st["fork_hud"].as_array().map(|a| a.iter().map(|x| x["id"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>()).unwrap_or_default()
        };
        assert_eq!(ids(true, true), ["fork_prompts", "fork_vehicle", "fork_scene"]);
        // the card's switch alone: the card, not the prompts (looked for all the same, for the card's BACK)
        assert_eq!(ids(false, true), ["fork_vehicle"]);
        assert!(scanning());
        assert_eq!(ids(true, false), ["fork_prompts", "fork_scene"]);
        assert!(ids(false, false).is_empty());
        assert!(!scanning());
        // a game's page up: none (its own buttons are the original's); the reader's last pass long ago: none
        set_prompts(true);
        set_vehicle(true);
        let mut with_page = json!({ "screen": { "id": "gta6_pause" } });
        into_state(&mut with_page);
        assert!(with_page.get("fork_hud").is_none());
        // the original's buttons page showing the bottom right's prompts: this copy's own not drawn too, the rest drawn
        let mut with_buttons = json!({ "buttons": { "id": "gta6_buttons" } });
        into_state(&mut with_buttons);
        let got: Vec<&str> = with_buttons["fork_hud"].as_array().unwrap().iter().filter_map(|x| x["id"].as_str()).collect();
        assert_eq!(got, ["fork_vehicle", "fork_scene"]);
        // a prompt in the scene the original shows already — as a subtitle line, or one of its buttons —: left out, the
        // others drawn; none left, no scene layer
        STATE.lock().unwrap().scene_layout = Some(json!({ "id": "fork_scene", "items": [{ "en": "REFILL COFFEE" }, { "en": "FRIDGE" }] }));
        let scene_items = |st: &Value| -> Vec<String> {
            st["fork_hud"].as_array().into_iter().flatten().filter(|x| x["id"] == "fork_scene").flat_map(|x| x["items"].as_array().cloned().unwrap_or_default()).filter_map(|i| i["en"].as_str().map(String::from)).collect()
        };
        let mut said = json!({ "shown": { "subtitles": { "en": "Refill coffee" } } });
        into_state(&mut said);
        assert_eq!(scene_items(&said), ["FRIDGE"]);
        let mut both = json!({ "shown": { "subtitles": { "en": "REFILL COFFEE" } }, "buttons": { "id": "gta6_buttons", "buttons": [{ "en": "FRIDGE" }] } });
        into_state(&mut both);
        assert!(scene_items(&both).is_empty());
        assert_eq!(both["fork_hud"].as_array().map(|a| a.len()), Some(1), "the card alone");
        STATE.lock().unwrap().stepped = Some(Instant::now() - STALE - Duration::from_millis(10));
        assert!(ids(true, true).is_empty());
        set_prompts(false);
        set_vehicle(false);
        *STATE.lock().unwrap() = State::default();
        xbox_pages::test_active(None);
    }

    /// A reading that fails (a fault in it, as a fault in this copy's own work on what it read).
    struct Faulty;
    impl crate::ocr::TextEngine for Faulty {
        fn read(&self, _: &[u8], _: u32, _: u32) -> anyhow::Result<Vec<crate::ocr::RawWord>> {
            panic!("a fault in the prompts' reading")
        }
    }

    #[test]
    fn fork_a_fault_in_the_prompts_pass_leaves_the_reading_and_the_tv() {
        let _one = SWITCHES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        xbox_pages::test_active(Some(true));
        set_prompts(true);
        let (f, _) = frame(&[("LOREM", 1000)]);
        assert!(!buttons(&f).is_empty(), "a prompt there, read on the pass");
        // the pass: its fault held in it (the reader's pass goes on), the prompts and the card off for the session
        step(&f, &Ocr::with_engine(Box::new(Faulty)), &|_| None, &mut |_| {}, false, false, false);
        assert!(contain::down(Part::Hud));
        // the TV's requests after it: the original's state, none of this copy's, and no fault on the state the pass
        // held when it failed
        let mut st = json!({ "lines": [] });
        into_state(&mut st);
        assert_eq!(st, json!({ "lines": [] }));
        set_prompts(false);
        STATE.clear_poison();
        *STATE.lock().unwrap() = State::default();
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_a_prompt_at_the_pictures_bottom_edge_is_read_within_it() {
        xbox_pages::test_active(Some(true));
        // a button against the picture's bottom, its word's box (as the reading gives it) a few pixels past it
        let (f, _) = frame(&[]);
        let b = (1844u32, 1058u32, 22u32, 22u32);
        let words = [Word { text: "LOREM".into(), rect: (1700, 1062, 120, 22), line: 0 }];
        let ps = prompts(&f, &[b], &words);
        xbox_pages::test_active(None);
        assert_eq!(ps.iter().map(|p| p.en.as_str()).collect::<Vec<_>>(), ["LOREM"]);
    }

    #[test]
    fn fork_a_row_of_buttons_each_its_own_word() {
        xbox_pages::test_active(Some(true));
        // a page's row at the bottom right: "STUDIO Ⓐ SELECT Ⓑ BACK Ⓧ", each button 28 px, its word 10 px left of it
        let (f, _) = frame(&[]);
        let b = |x: u32| (x, 1040u32, 28u32, 28u32);
        let bs = [b(1600), b(1720), b(1860)];
        let w = |t: &str, x: u32, ww: u32| Word { text: t.into(), rect: (x, 1045, ww, 18), line: 0 };
        // (each button read as a "word" too, as the reading does)
        let words = [w("STUDIO", 1510, 80), Word { text: "@".into(), rect: b(1600), line: 0 }, w("SELECT", 1638, 72), Word { text: "©".into(), rect: b(1720), line: 0 }, w("BACK", 1800, 50)];
        let ps = prompts(&f, &bs, &words);
        xbox_pages::test_active(None);
        assert_eq!(ps.iter().map(|p| p.en.as_str()).collect::<Vec<_>>(), ["STUDIO", "SELECT", "BACK"]);
    }

    #[test]
    fn fork_no_prompt_without_a_button_or_with_words_that_are_no_prompt() {
        xbox_pages::test_active(Some(true));
        // text at the bottom right with no button: nothing
        let (mut f, words) = frame(&[("GREET", 900)]);
        for y in 880..920 {
            for x in 1840..1880u32 {
                let i = ((y * f.w + x) * 4) as usize;
                f.rgba[i..i + 3].copy_from_slice(&[50, 60, 40]);
            }
        }
        assert!(buttons(&f).is_empty());
        // a button with a line of lower-case words (a sign, a subtitle's end): no prompt
        let (f, mut words2) = frame(&[("GREET", 900)]);
        words2[0].text = "Greet".into();
        assert!(prompts(&f, &buttons(&f), &words2).is_empty());
        let _ = words;
        // off: no buttons looked for at the stream's levels (the original's 200 and up: these 205 discs barely pass, a
        // test of its own); the step does nothing
        xbox_pages::test_active(None);
    }
}
