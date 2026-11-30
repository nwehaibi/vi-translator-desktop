//! This copy's own overlays on Xbox, beside the subtitles (see FORK.md: "خيارات التفاعل"): the game's interaction
//! prompts at the bottom right — "GREET Ⓐ", "TAUNT Ⓧ", "LOCALS LT", as many as the game shows — each word's Arabic
//! drawn just left of it with its own button, as the original draws a map's buttons (the TV page's
//! `AS.renderScreen`, a layout of buttons "beside" their words). Not a page: a page pauses the subtitles' reading
//! while it's up, and the prompts come and go while people talk.
//!
//! A prompt is a line of text at the picture's bottom right with a button just right of it: a solid light shape,
//! about square, taller than the letters, with a dark mark in it (the original's own test for a button's icon in a
//! line, ocr.rs `text_with_icons`, at the stream's levels). Background text has no such shape at its end; the
//! phone's own buttons there are the phone's (its translation draws them). The text is read only when the buttons'
//! places change (the scene behind them moves all the time; the buttons don't), and translated like a page's words
//! (the translation memory, the session's translations, else the translator: shown once it comes).
//! While its switch (fork-settings.json: `xbox_prompts`) and this copy's Xbox fixes are on.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::xbox_pages;
use crate::frame::FrameData;
use crate::ocr::{Crop, Ocr, Word};

static PROMPTS_ON: AtomicBool = AtomicBool::new(false);

/// The switch (fork-settings.json: `xbox_prompts`).
pub fn set_prompts(on: bool) {
    PROMPTS_ON.store(on, Ordering::Relaxed);
}

fn prompts_on() -> bool {
    PROMPTS_ON.load(Ordering::Relaxed) && xbox_pages::fixes()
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
    prompts: Vec<Prompt>,
    layout: Option<Value>,
}

static STATE: Mutex<State> = Mutex::new(State { buttons: Vec::new(), read_at: None, prompts: Vec::new(), layout: None });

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
/// stream's levels), as tall as a button can be at this size of picture.
pub fn buttons(f: &FrameData) -> Vec<Box4> {
    let (zx, zy, zw, zh) = zone(f.w, f.h);
    let thr = xbox_pages::icon_light(200);
    // (a button is taller than the letters beside it: 27 px at 1080p, 41 with a hold's ring, the letters 18 — an outlined
    // letter's light part is about as square as a button's, but no taller than a letter)
    let (min_h, max_h) = ((f.h * 22 / 1000).max(8), f.h * 45 / 1000);
    let mut seen = vec![false; (zw * zh) as usize];
    let at = |x: u32, y: u32| ((y - zy) * zw + (x - zx)) as usize;
    let mut out = Vec::new();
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
    out
}

/// The prompts: each button with a line of words just left of it, its words as the reading gives them. `words` are in
/// frame pixels.
pub fn prompts(f: &FrameData, buttons: &[Box4], words: &[Word]) -> Vec<Prompt> {
    let mut out = Vec::new();
    for &b in buttons {
        let mid = b.1 + b.3 / 2;
        // the line's words: centred on the button's middle, ending within a button's width left of it
        let mut line: Vec<&Word> = words
            .iter()
            .filter(|w| {
                let wm = w.rect.1 + w.rect.3 / 2;
                wm.abs_diff(mid) * 2 <= b.3 && w.rect.0 + w.rect.2 <= b.0 && w.rect.3 * 10 <= b.3 * 13
            })
            .collect();
        line.sort_by_key(|w| w.rect.0);
        // (the words next to each other up to the button: what's further left is other text)
        let mut keep: Vec<&Word> = Vec::new();
        let mut edge = b.0;
        for w in line.iter().rev() {
            let gap = edge.saturating_sub(w.rect.0 + w.rect.2);
            if gap > b.3 * 3 / 2 {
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
        // the word's colour: its light ink (white, or a greyed-out prompt's grey), at the console's levels
        let mut ink: Vec<u8> = Vec::new();
        for y in (text.1..text.1 + text.3).step_by(2) {
            for x in (text.0..text.0 + text.2).step_by(2) {
                let l = lum(f, x, y);
                if l > 120 {
                    ink.push(l);
                }
            }
        }
        ink.sort_unstable();
        let g = ink.get(ink.len() * 3 / 4).copied().unwrap_or(205);
        let g = ((g as f64 + 12.0) / 0.86).round().clamp(0.0, 255.0) as u8;
        out.push(Prompt { en, text, icon: b, fg: [g, g, g], png: None });
    }
    out.sort_by_key(|p| p.icon.1);
    out
}

/// A button's picture cut from the frame, its shape only (the original's `icon_png`), at the stream's levels.
fn button_png(f: &FrameData, b: Box4) -> Option<String> {
    let pad = 4;
    let (x0, y0) = (b.0.saturating_sub(pad), b.1.saturating_sub(pad));
    let (x1, y1) = ((b.0 + b.2 + pad).min(f.w), (b.1 + b.3 + pad).min(f.h));
    let crop = Crop::from_frame(&f.rgba, f.w, f.h, x0 as f64 / f.w as f64, y0 as f64 / f.h as f64, (x1 - x0) as f64 / f.w as f64, (y1 - y0) as f64 / f.h as f64)?;
    crate::ocr::icon_png(&crop, (b.0 - x0, b.1 - y0, b.2, b.3), xbox_pages::icon_light(200))
}

/// The layout the TV page draws (a page's buttons, each beside its word), from the prompts and their Arabic.
fn layout(f: &FrameData, prompts: &[Prompt], arabic: &dyn Fn(&str) -> Option<String>) -> Option<Value> {
    let (w, h) = (f.w as f64, f.h as f64);
    let frac = |r: Box4| json!({ "x": r.0 as f64 / w, "y": r.1 as f64 / h, "w": r.2 as f64 / w, "h": r.3 as f64 / h });
    let buttons: Vec<Value> = prompts
        .iter()
        .filter_map(|p| {
            let ar = arabic(&p.en)?;
            Some(json!({
                "en": p.en, "ar": ar, "fg": format!("#{:02x}{:02x}{:02x}", p.fg[0], p.fg[1], p.fg[2]),
                "text_rect": frac(p.text), "icon_rect": frac(p.icon), "icon": p.png, "beside": true, "outline": true,
            }))
        })
        .collect();
    (!buttons.is_empty()).then(|| json!({ "id": "fork_prompts", "buttons": buttons, "menu": [], "labels": [], "cards": [] }))
}

/// One pass of the reader: the prompts on this frame (`ocr` reads their words, when their buttons moved), their Arabic
/// from `known` (the memory, the session's translations, the layout's words), the others asked of the translator with
/// `ask`. `phone`: the phone is up (its buttons are the phone's).
pub fn step(f: &FrameData, ocr: &Ocr, known: &dyn Fn(&str) -> Option<String>, ask: &mut dyn FnMut(&str), phone: bool) {
    let mut s = STATE.lock().unwrap();
    if !prompts_on() || phone {
        *s = State::default();
        return;
    }
    let found = buttons(f);
    // (the same buttons in the same places, read less than a second ago: the same prompts)
    let near = |a: &Box4, b: &Box4| a.0.abs_diff(b.0) <= 4 && a.1.abs_diff(b.1) <= 4 && a.2.abs_diff(b.2) <= 4 && a.3.abs_diff(b.3) <= 4;
    let same = found.len() == s.buttons.len() && found.iter().zip(&s.buttons).all(|(a, b)| near(a, b));
    if found.is_empty() {
        *s = State::default();
        return;
    }
    if !same || s.read_at.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
        let (zx, zy, zw, zh) = zone(f.w, f.h);
        let words: Vec<Word> = Crop::from_frame(&f.rgba, f.w, f.h, zx as f64 / f.w as f64, zy as f64 / f.h as f64, zw as f64 / f.w as f64, zh as f64 / f.h as f64)
            .and_then(|c| ocr.recognize(&c).ok())
            .unwrap_or_default()
            .into_iter()
            .map(|w| Word { rect: (w.rect.0 + zx, w.rect.1 + zy, w.rect.2, w.rect.3), ..w })
            .collect();
        let mut ps = prompts(f, &found, &words);
        for p in &mut ps {
            p.png = button_png(f, p.icon);
        }
        s.prompts = ps;
        s.buttons = found;
        s.read_at = Some(Instant::now());
    }
    for p in &s.prompts {
        if known(&p.en).is_none() {
            ask(&p.en);
        }
    }
    s.layout = layout(f, &s.prompts, known);
}

/// The overlays for a TV's state (`state["fork_hud"]`: layouts the TV page draws as a page's, beside the subtitles).
pub fn into_state(state: &mut Value) {
    let s = STATE.lock().unwrap();
    let list: Vec<Value> = s.layout.iter().cloned().collect();
    if !list.is_empty() {
        state["fork_hud"] = Value::Array(list);
    }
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
