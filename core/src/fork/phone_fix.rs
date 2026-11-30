//! The phone on Xbox (see FORK.md: "الهاتف على Xbox"): four fixes over the original's own reading of GTA VI's phone,
//! each from something measured, while this copy's Xbox fixes are on (`xbox_pages::fixes`):
//!
//! - **Found in a scene's light.** The phone in the hand is a lit object: its white screen takes the scene's light. The
//!   original finds it by cells "near-white and colourless" (its channels at most 30 apart); in the user's own
//!   screenshot (daylight, a warm cast) the screen measured (227, 209, 199), 31 apart at the median — so it was never
//!   found there, and only now and then on the stream. When the original finds no screen, it looks again with a cast
//!   allowed: channels a fifth of the brightest apart (45 at 227; still far from any coloured surface's), every one of
//!   its own checks (size, shape, upright, clear of the picture's edges) the same.
//! - **A steady size.** The screen's box found from one frame to the next moves a few pixels (the stream's compression:
//!   432 to 462 px wide, 690 to 702 tall, the same picture compressed six ways), and the original takes a bigger box at
//!   once — the Arabic phone grew and shrank with it. Its box is kept while the one found is within a few pixels of it;
//!   a change takes once seen on two reads in a row; a phone moved or turned (its middle or size much changed) at once.
//! - **Its colours as the TV shows the game.** The TV shows the console's own picture (HDMI), the app reads the stream's:
//!   its levels dimmer (white 252 → 205, dark grey 90 → 59: `xbox_pages::on_the_stream`). The Arabic phone was drawn in
//!   the stream's colours, greyer than the phone beside it; for the TV, they're taken back to the console's levels.
//! - **No shapes for words.** The reading took the chat's back arrow, its contact's picture and the phone's edge for
//!   short words far taller than the text; they joined the contact's name to the screen's edge and to the first
//!   message, and both were dropped. Such "words" are left out (see `drop_shapes`).
//! - **A message kept while it's there.** The original keeps a message a read missed for 0.6 s; a bubble the stream's
//!   picture makes hard to read was missed longer, and went. A message stays while its place on the screen shows the
//!   same picture as when it was read; scrolled, changed or gone, it goes at once.

use std::cell::Cell;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::contain::{self, Part};
use super::xbox_pages;
use crate::phone::Piece;

// ------------------------------------------------------------------------------------- found in a scene's light

thread_local! {
    /// The original's search run again with a scene's colour cast allowed (see `tinted`).
    static TINT: Cell<bool> = const { Cell::new(false) };
    /// The last light shaped like a phone under a cast (see `cast_phone`), whether a search found a phone in it, and
    /// when (the reading's own thread: see `tinted_in`).
    static TINT_LAST: Cell<Option<(Box4, bool, Instant)>> = const { Cell::new(None) };
}

/// How long a light shaped like a phone that a search found no phone in (a lit doorway, a pane) is not searched again
/// while it stays where it is.
const TINT_AGAIN: Duration = Duration::from_millis(2000);

/// How far apart a light cell's channels can be (phone.rs `find_screen_at`): the original's 30, or a third of its
/// brightest while `tinted` runs the search (a warm cast of the user's chat 31 apart, a sunset's twice as warm 66).
pub fn light_spread(hi: i32) -> i32 {
    if TINT.with(Cell::get) { 30.max(hi / 3) } else { 30 }
}

/// A light in the frame shaped like a phone's screen under a colour cast (frame pixels), looked for cheaply on a grid
/// of every 16th pixel (every 8th decided the same in all the user's pictures, at four times the reads), as the
/// original looks for a screen (brighter lights first: 175, 150, 130, 115, 100): pixels
/// lit and at most a third of their brightest channel apart, joined, as wide as an eighth to half the frame, at least
/// as tall as wide, filled half and more, and a third of them and more apart by more than the original's 30 (a
/// colourless one the original's own search looked at already). In the user's pictures: the phone in all four that
/// need it (the console's, the user's own, a brighter and a twice warmer one), and something else in 3 of 51 with no
/// phone.
pub fn cast_phone(rgba: &[u8], fw: u32, fh: u32) -> Option<Box4> {
    const STEP: u32 = 16;
    let (gw, gh) = (fw / STEP, fh / STEP);
    if gw < 16 || gh < 16 {
        return None;
    }
    // (each grid point's darkest channel and its channels' spread, and whether that spread is a cast's)
    let n = (gw * gh) as usize;
    let (mut lo, mut ok, mut cast) = (vec![0u8; n], vec![false; n], vec![false; n]);
    for gy in 0..gh {
        for gx in 0..gw {
            let i = (((gy * STEP) * fw + gx * STEP) * 4) as usize;
            let (r, g, b) = (rgba[i] as i32, rgba[i + 1] as i32, rgba[i + 2] as i32);
            let (l, h) = (r.min(g).min(b), r.max(g).max(b));
            let k = (gy * gw + gx) as usize;
            lo[k] = l as u8;
            ok[k] = h - l <= 30.max(h / 3);
            cast[k] = h - l > 30;
        }
    }
    // (too few lit pixels under a cast for any such light: most frames, looked at no further)
    if (0..n).filter(|&k| ok[k] && cast[k] && lo[k] >= 100).count() < 3 {
        return None;
    }
    let mut seen = vec![false; n];
    for t in [175u8, 150, 130, 115, 100] {
        let lit = |k: usize| ok[k] && lo[k] >= t;
        if (0..n).filter(|&k| lit(k)).count() < 10 {
            continue;
        }
        seen.iter_mut().for_each(|s| *s = false);
        for start in 0..n {
            if seen[start] || !lit(start) {
                continue;
            }
            seen[start] = true;
            let mut stack = vec![start];
            let (mut x0, mut y0, mut x1, mut y1, mut cells, mut casts) = (u32::MAX, u32::MAX, 0u32, 0u32, 0u32, 0u32);
            while let Some(k) = stack.pop() {
                let (x, y) = (k as u32 % gw, k as u32 / gw);
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                cells += 1;
                casts += cast[k] as u32;
                for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    if nx < 0 || ny < 0 || nx >= gw as i32 || ny >= gh as i32 {
                        continue;
                    }
                    let j = (ny as u32 * gw + nx as u32) as usize;
                    if !seen[j] && lit(j) {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
            let (bw, bh) = (x1 - x0 + 1, y1 - y0 + 1);
            if cells >= 10 && bw * 8 >= gw && bw * 2 <= gw && bh >= bw && bh * 100 <= gh * 95 && cells * 2 >= bw * bh && casts * 10 >= cells * 3 {
                return Some((x0 * STEP, y0 * STEP, bw * STEP, bh * STEP));
            }
        }
    }
    None
}

/// The original's search once more with a colour cast allowed (`tinted`), when the frame has a light shaped like a
/// phone under a cast (`cast_phone`) — and not again for that light while it stays where it was a moment ago with no
/// phone found in it. Most of the game's frames have none: no search (7 ms a 1080p frame), and no wait either — a phone
/// brought up is looked for on the first frame it's there (a wait of a second after each search that found none kept
/// the cost down before, a phone found up to a second late in a warm scene).
pub fn tinted_in<T>(rgba: &[u8], fw: u32, fh: u32, find: impl FnOnce() -> Option<T>) -> Option<T> {
    if !xbox_pages::fixes() {
        return None;
    }
    // (held apart from the reading: a fault here turns this copy's phone parts off, not the translation — contain.rs)
    contain::run(Part::Phone, || None, || search_in_cast(rgba, fw, fh, find))
}

fn search_in_cast<T>(rgba: &[u8], fw: u32, fh: u32, find: impl FnOnce() -> Option<T>) -> Option<T> {
    let Some(c) = cast_phone(rgba, fw, fh) else {
        TINT_LAST.with(|l| l.set(None));
        return None;
    };
    let near = |a: Box4, b: Box4| a.0.abs_diff(b.0) <= 32 && a.1.abs_diff(b.1) <= 32 && a.2.abs_diff(b.2) <= 32 && a.3.abs_diff(b.3) <= 32;
    if TINT_LAST.with(Cell::get).is_some_and(|(b, found, at)| !found && near(b, c) && at.elapsed() < TINT_AGAIN) {
        return None;
    }
    let r = tinted(find);
    TINT_LAST.with(|l| l.set(Some((c, r.is_some(), Instant::now()))));
    r
}

/// A search with a cast now looked for again at once, whatever the last one found (frames read one by one, each on
/// its own: the tools, not the reading).
pub fn tint_afresh() {
    TINT_LAST.with(|l| l.set(None));
}

/// The original's search (`find`) once more with a colour cast allowed: only on an Xbox with its fixes on.
pub fn tinted<T>(find: impl FnOnce() -> Option<T>) -> Option<T> {
    if !xbox_pages::fixes() {
        return None;
    }
    // (the cast's flag off again after the search whatever happens in it: a fault in it left the original's own
    // searches under a cast from then on)
    struct Off;
    impl Drop for Off {
        fn drop(&mut self) {
            TINT.with(|t| t.set(false));
        }
    }
    TINT.with(|t| t.set(true));
    let _off = Off;
    find()
}

// ------------------------------------------------------------------------------------- shapes read as words

/// A phone's screen read (phone.rs `read_screen_at`): the shapes the reading took for words left out. Only on an
/// Xbox with the fixes on.
///
/// - **A letter or three over a box far taller than its line's text, apart from any word:** the phone's corner, its
///   contact's picture, the phone's edge — 41, 42 and 68 px tall over text 15 px tall, 47 px and more from the nearest
///   word. They joined the title's line to the screen's top edge and to the first message under it, and the original's
///   rule for a line its edge cuts dropped them both: no contact's name, no first message. (Its line's text: the words
///   of three letters and more on the same line, else the screen's — a picture blurred, the reading gives a whole
///   line's words a box two lines tall, and its short words are text like the rest; a short word beside an emoji has a
///   box as tall as the emoji's, and a word beside it.)
/// - **A "word" stretched far past its characters:** a bubble's or a card's edge the stream's compression made letters
///   of — ten letters 316 px wide and 35 tall over the last message, seven 254 px wide under it, where a letter is 9 px
///   and a line 15. They joined the message's lines and broke it in two. Every character counts (a "?" is as wide as
///   a letter); a word's box as tall as it is stays (a title, its box taken with the picture beside it, is a title).
pub fn drop_shapes(words: &mut Vec<crate::ocr::Word>) {
    if !xbox_pages::fixes() || words.len() < 3 {
        return;
    }
    let alnum = |w: &crate::ocr::Word| w.text.chars().filter(|c| c.is_alphanumeric()).count() as u32;
    let median = |mut hs: Vec<u32>| -> Option<u32> {
        hs.sort_unstable();
        hs.get(hs.len() / 2).copied()
    };
    let all: Vec<u32> = words.iter().filter(|w| alnum(w) >= 3).map(|w| w.rect.3).collect();
    if all.len() < 3 {
        return;
    }
    let lh = median(all).unwrap_or(15).max(6);
    let mut by_line: std::collections::HashMap<u32, Vec<u32>> = std::collections::HashMap::new();
    for w in words.iter().filter(|w| alnum(w) >= 3) {
        by_line.entry(w.line).or_default().push(w.rect.3);
    }
    let line_h: std::collections::HashMap<u32, u32> = by_line.into_iter().filter_map(|(l, hs)| median(hs).map(|h| (l, h.max(lh)))).collect();
    // (a word beside it on its line, less than a line's height away: a short word's box made tall by an emoji next to
    // it is a word; the shapes stood apart, 47 px and more from any word)
    let beside = |w: &crate::ocr::Word| {
        words.iter().any(|o| {
            !std::ptr::eq(o, w)
                && alnum(o) >= 1
                && o.rect.1 < w.rect.1 + w.rect.3
                && w.rect.1 < o.rect.1 + o.rect.3
                && (o.rect.0 + o.rect.2 + lh > w.rect.0 && w.rect.0 + w.rect.2 + lh > o.rect.0)
        })
    };
    let debug = std::env::var_os("VIT_DISK_DEBUG").is_some();
    let keep: Vec<bool> = words
        .iter()
        .map(|w| {
            let chars = alnum(w);
            let glyphs = w.text.chars().filter(|c| !c.is_whitespace()).count() as u32;
            let own = line_h.get(&w.line).copied().unwrap_or(lh);
            let shape = chars <= 3 && w.rect.3 > own * 2 && !beside(w);
            let stretched = chars >= 1 && w.rect.2 * 2 > glyphs * lh * 3;
            if debug && (shape || stretched) {
                eprintln!("[fork-shape] {:?} at {:?} (line {lh}, its line {own}): shape {shape} stretched {stretched}", w.text, w.rect);
            }
            !(shape || stretched)
        })
        .collect();
    let mut k = keep.iter();
    words.retain(|_| *k.next().unwrap_or(&true));
}

/// A phone's pieces (frame pixels, after the original found each one's emojis): the letters the reading made of an
/// emoji left out of the message's words ("4", "#2", "$3", "42" read where a picture is, in the middle of a message or
/// at its end, sent to the translator as words). Each emoji keeps its own place in the translation, as
/// the original gives it. `words`: the screen's words as read (the screen's crop pixels, at `sx`, `sy`).
pub fn emoji_words(pieces: &mut [Piece], words: &[crate::ocr::Word], sx: u32, sy: u32) {
    if !xbox_pages::fixes() {
        return;
    }
    contain::run(Part::Phone, || (), || emojis_out(pieces, words, sx, sy))
}

fn emojis_out(pieces: &mut [Piece], words: &[crate::ocr::Word], sx: u32, sy: u32) {
    for p in pieces.iter_mut().filter(|p| !p.emoji.is_empty()) {
        for w in words {
            let chars = w.text.chars().filter(|c| c.is_alphanumeric()).count();
            if chars > 3 || w.text.chars().filter(|c| c.is_alphabetic()).count() > 1 {
                continue;
            }
            let r = (w.rect.0 + sx, w.rect.1 + sy, w.rect.2, w.rect.3);
            let (cx, cy) = (r.0 + r.2 / 2, r.1 + r.3 / 2);
            let on_emoji = p.emoji.iter().any(|e| cx + 2 >= e.0 && cx <= e.0 + e.2 + 2 && cy + 2 >= e.1 && cy <= e.1 + e.3 + 2);
            if !on_emoji {
                continue;
            }
            // (the token as it is in the message: its first whole occurrence)
            let toks: Vec<&str> = p.en.split(' ').collect();
            if let Some(i) = toks.iter().position(|t| *t == w.text) {
                let kept: Vec<&str> = toks.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, t)| *t).collect();
                p.en = kept.join(" ");
            }
        }
    }
}

// ------------------------------------------------------------------------------------- words off the screen

/// How far a point is in from a screen's sides, with corners `q` (top left, top right, bottom right, bottom left: the
/// same frame as the point): the nearer of its distances to the left and right sides, below 0 outside. (Not the top
/// and bottom: a chat's photo as wide as the screen can split its light in two, and the corners found are then those
/// of one part — its sides still the screen's.)
pub fn in_from_sides(q: [(f64, f64); 4], x: f64, y: f64) -> f64 {
    [1usize, 3]
        .iter()
        .map(|&k| {
            let (a, b) = (q[k], q[(k + 1) % 4]);
            let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt().max(1.0);
            // (the sides clockwise as the frame's rows go down: the inside on each one's right)
            ((b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0)) / len
        })
        .fold(f64::MAX, f64::min)
}

/// A phone's screen read (`words` in the crop of `screen`; `q`: the screen's own corners, in the frame): the words off
/// the screen itself, at its sides, left out. A phone held tilted is read in the box round it
/// — upright, the box takes in the phone's frame and what's behind it at each side — and the reading made letters of
/// them: on the title's line (the title then no title: no contact's name), between a message's words (two letters
/// from the phone's frame in the middle of its line).
/// The screen's own corners are the original's (`phone::screen_quad`, in the frame being read). Measured on the user's
/// chat held at three angles and on the console's picture: those letters' middles were 6 px in from a side at most
/// (most outside it), the screen's own words 22 px and more (its title 25, a message's line 45). A word of a letter
/// or three stays while its middle is a line in from the sides, a longer one half a line.
pub fn off_screen(words: &mut Vec<crate::ocr::Word>, q: [(f64, f64); 4], screen: Box4) {
    let q = q.map(|(x, y)| (x - screen.0 as f64, y - screen.1 as f64));
    let chars = |w: &crate::ocr::Word| w.text.chars().filter(|c| c.is_alphanumeric()).count();
    let mut hs: Vec<u32> = words.iter().filter(|w| chars(w) >= 3).map(|w| w.rect.3).collect();
    hs.sort_unstable();
    let lh = hs.get(hs.len() / 2).copied().unwrap_or(15).clamp(6, 60) as f64;
    let debug = std::env::var_os("VIT_DISK_DEBUG").is_some();
    words.retain(|w| {
        let d = in_from_sides(q, w.rect.0 as f64 + w.rect.2 as f64 / 2.0, w.rect.1 as f64 + w.rect.3 as f64 / 2.0);
        let need = if chars(w) <= 3 { lh } else { lh / 2.0 };
        if debug {
            eprintln!("[fork-inside] {:?} {d:.1} (line {lh}, needs {need})", w.text);
        }
        d >= need
    });
}

/// A phone's screen read (phone.rs `read_screen_at`; `words` in the crop of `screen`, the box round the screen in
/// `rgba`, the frame being read), on a screen with its own corners: the shapes read as words left out (`drop_shapes`),
/// the words off the screen (`off_screen`), a word alone on its line given the box of its own letters (`tight_boxes`),
/// and the marks far from it on its line left out (`apart_from_title`). Only on an Xbox with the fixes on.
pub fn screen_words(words: &mut Vec<crate::ocr::Word>, rgba: &[u8], fw: u32, fh: u32, screen: Box4) {
    if !xbox_pages::fixes() || words.is_empty() {
        return;
    }
    contain::run(Part::Phone, || (), || words_on_screen(words, rgba, fw, fh, screen))
}

fn words_on_screen(words: &mut Vec<crate::ocr::Word>, rgba: &[u8], fw: u32, fh: u32, screen: Box4) {
    // (a screen with its own corners only — a phone's shape: a light sign or a doorway taken for a screen has none,
    // and its words are left as the original reads them. On one such, in the user's pictures, the words left once
    // its stretched letters went made a title: a chat, the original's own check for a phone, where there was none)
    let Some(q) = corners(rgba, fw, fh, screen) else { return };
    drop_shapes(words);
    off_screen(words, q, screen);
    tight_boxes(words, rgba, fw, fh, screen);
    apart_from_title(words);
}

/// The screen's top word alone on its line (a chat's title) and the letter or two far from it on that line — the
/// contact's picture or the back arrow read as letters, two of them in the user's pictures — left out: they joined
/// the title, its box reached over the picture, and the original's look for the picture started past it. Further than
/// two lines' height from the word (the original drops such a mark from a name's end too: "no part of the name").
/// The messages' lines as read.
pub fn apart_from_title(words: &mut Vec<crate::ocr::Word>) {
    let alnum = |w: &crate::ocr::Word| w.text.chars().filter(|c| c.is_alphanumeric()).count();
    let mut hs: Vec<u32> = words.iter().filter(|w| alnum(w) >= 3).map(|w| w.rect.3).collect();
    hs.sort_unstable();
    let Some(&lh) = hs.get(hs.len() / 2) else { return };
    // (the screen's top line only: the chat's header — its title, the picture and the arrow beside it)
    let Some(top) = words.iter().filter(|w| alnum(w) >= 3).min_by_key(|w| w.rect.1).cloned() else { return };
    if words.iter().filter(|w| alnum(w) >= 3 && w.line == top.line).count() != 1 {
        return;
    }
    let titles = [top];
    let debug = std::env::var_os("VIT_DISK_DEBUG").is_some();
    words.retain(|w| {
        let n = alnum(w);
        if n == 0 || n > 2 {
            return true;
        }
        let apart = titles.iter().any(|t| {
            let same_line = t.line == w.line || (w.rect.1 < t.rect.1 + t.rect.3 && t.rect.1 < w.rect.1 + w.rect.3);
            let gap = if w.rect.0 >= t.rect.0 + t.rect.2 { w.rect.0 - (t.rect.0 + t.rect.2) } else { t.rect.0.saturating_sub(w.rect.0 + w.rect.2) };
            same_line && gap > lh * 2
        });
        if debug && apart {
            eprintln!("[fork-apart] {:?} at {:?}", w.text, w.rect);
        }
        !apart
    });
}

/// The rows of a box's letters (frame pixels): the rows unlike the box's own colour (its pixels' median: mostly the
/// background), the run of them with the most such pixels (gaps of two rows within it), with a row round it. None
/// when the box has no such run, or its run is the whole box.
pub fn letters_rows(rgba: &[u8], fw: u32, fh: u32, b: Box4) -> Option<(u32, u32)> {
    let (x0, y0) = (b.0.min(fw), b.1.min(fh));
    let (x1, y1) = ((b.0 + b.2).min(fw), (b.1 + b.3).min(fh));
    if x1 <= x0 + 2 || y1 <= y0 + 4 {
        return None;
    }
    let lum = |x: u32, y: u32| {
        let i = ((y * fw + x) * 4) as usize;
        (rgba[i] as i32 * 3 + rgba[i + 1] as i32 * 6 + rgba[i + 2] as i32) / 10
    };
    let mut all: Vec<i32> = Vec::with_capacity(((x1 - x0) * (y1 - y0)) as usize);
    for y in y0..y1 {
        for x in x0..x1 {
            all.push(lum(x, y));
        }
    }
    all.sort_unstable();
    let bg = all[all.len() / 2];
    let least = 2.max((x1 - x0) / 30);
    let ink: Vec<u32> = (y0..y1).map(|y| (x0..x1).filter(|&x| (lum(x, y) - bg).abs() > 40).count() as u32).collect();
    // (runs of rows with letters in them, a gap of two rows bridged: the best, by its pixels)
    let mut best: Option<(u32, u32, u32)> = None; // (first row, last row, pixels)
    let mut run: Option<(u32, u32, u32)> = None;
    for (i, &n) in ink.iter().enumerate() {
        let i = i as u32;
        if n >= least {
            run = Some(match run {
                Some((a, last, sum)) if i <= last + 3 => (a, i, sum + n),
                Some(r) => {
                    if best.is_none_or(|bb| r.2 > bb.2) {
                        best = Some(r);
                    }
                    (i, i, n)
                }
                None => (i, i, n),
            });
        }
    }
    if let Some(r) = run {
        if best.is_none_or(|bb| r.2 > bb.2) {
            best = Some(r);
        }
    }
    let (a, z, _) = best?;
    let (a, z) = (a.saturating_sub(1), (z + 1).min(y1 - y0 - 1));
    if a == 0 && z + 1 >= y1 - y0 {
        return None;
    }
    Some((y0 + a, z - a + 1))
}

/// A word alone on its line (the only one of three letters and more: a chat's title, a contact's name) given the box
/// of its own letters, when the reading's box for it is far taller: the title's box taken down to the header's lower
/// edge (47 px over letters 14 tall in the console's picture) left 9 px between it and the first message, under the
/// original's gap for a new piece, and the title went as the message's name — the chat no chat, its phone not shown.
/// Its middle as the letters', its sides as read. (Only boxes half again as tall as the letters' rows and more — a
/// title's box 36 px over letters 19 tall made the original look for a contact's picture twice as big as it is, and
/// it went unfound — and letters two thirds of a line's height to two lines: not a picture with a word on it.)
pub fn tight_boxes(words: &mut [crate::ocr::Word], rgba: &[u8], fw: u32, fh: u32, screen: Box4) {
    let long = |w: &crate::ocr::Word| w.text.chars().filter(|c| c.is_alphanumeric()).count() >= 3;
    let mut hs: Vec<u32> = words.iter().filter(|w| long(w)).map(|w| w.rect.3).collect();
    hs.sort_unstable();
    let Some(&lh) = hs.get(hs.len() / 2) else { return };
    let mut per_line: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
    for w in words.iter().filter(|w| long(w)) {
        *per_line.entry(w.line).or_default() += 1;
    }
    let debug = std::env::var_os("VIT_DISK_DEBUG").is_some();
    for w in words.iter_mut().filter(|w| long(w) && per_line.get(&w.line) == Some(&1)) {
        let frame_box = (w.rect.0 + screen.0, w.rect.1 + screen.1, w.rect.2, w.rect.3);
        let Some((y, h)) = letters_rows(rgba, fw, fh, frame_box) else { continue };
        if h * 3 > w.rect.3 * 2 || h * 3 < lh * 2 || h > lh * 2 {
            continue;
        }
        if debug {
            eprintln!("[fork-tight] {:?} at {:?}: rows {} to {}", w.text, w.rect, y - screen.1, y - screen.1 + h);
        }
        w.rect.1 = y - screen.1;
        w.rect.3 = h;
    }
}

// ------------------------------------------------------------------------------------- the screen's own corners, once a frame

thread_local! {
    /// The last screen's corners found (the original's `screen_quad`), with what they were found in: the frame's
    /// buffer, its size, the box, a few of its pixels — the same frame and box, the same corners.
    static CORNERS: std::cell::RefCell<Option<((usize, u32, u32, Box4, u64), Option<[(f64, f64); 4]>)>> = const { std::cell::RefCell::new(None) };
}

/// The corners the original found for a frame and a box (phone.rs `read_screen_any`), kept for `corners`: the same
/// search not made twice on one frame (2 to 8 ms, measured).
pub fn seed_corners(rgba: &[u8], fw: u32, fh: u32, screen: Box4, q: Option<[(f64, f64); 4]>) {
    if xbox_pages::fixes() {
        contain::run(Part::Phone, || (), || {
            let key = corners_key(rgba, fw, fh, screen);
            CORNERS.with(|c| *c.borrow_mut() = Some((key, q)));
        })
    }
}

/// A frame's and a box's key for the corners kept: the frame's buffer, its size, the box, a few of its pixels.
fn corners_key(rgba: &[u8], fw: u32, fh: u32, screen: Box4) -> (usize, u32, u32, Box4, u64) {
    let mut h: u64 = 1469598103934665603;
    for k in 0..16u32 {
        let (x, y) = ((screen.0 + screen.2 * (k % 4 + 1) / 5).min(fw - 1), (screen.1 + screen.3 * (k / 4 + 1) / 5).min(fh - 1));
        let i = ((y * fw + x) * 4) as usize;
        for c in 0..3 {
            h = (h ^ rgba[i + c] as u64).wrapping_mul(1099511628211);
        }
    }
    (rgba.as_ptr() as usize, fw, fh, screen, h)
}

/// The screen's own corners in a frame (the original's `phone::screen_quad`), found once for the same frame and box:
/// the reading asks for them on each of its rows' colours.
pub fn corners(rgba: &[u8], fw: u32, fh: u32, screen: Box4) -> Option<[(f64, f64); 4]> {
    let key = corners_key(rgba, fw, fh, screen);
    if let Some(q) = CORNERS.with(|c| c.borrow().as_ref().filter(|(k, _)| *k == key).map(|(_, q)| *q)) {
        return q;
    }
    let q = crate::phone::screen_quad(rgba, fw, fh, screen);
    CORNERS.with(|c| *c.borrow_mut() = Some((key, q)));
    q
}

/// Where the screen itself starts on row `y` (phone.rs `screen_bg`, frame pixels): its own left side, from its
/// corners. The original looks for the screen's colour from the left of the box round it, the first light pixel:
/// held tilted and read upright, the box takes in the phone's frame — light grey on the user's phone — and the
/// "screen's colour" was the frame's. Then the contact's picture beside the title, as unlike the frame as the screen,
/// went unfound (in 11 of 12 pictures), a label was told from a bubble by the frame's colour, and the TV's phone was
/// drawn the frame's grey. None (as the original) with no corners, or with the box the screen itself.
pub fn screen_left(rgba: &[u8], fw: u32, fh: u32, screen: Box4, y: u32) -> Option<u32> {
    if !xbox_pages::fixes() {
        return None;
    }
    contain::run(Part::Phone, || None, || left_side(rgba, fw, fh, screen, y))
}

fn left_side(rgba: &[u8], fw: u32, fh: u32, screen: Box4, y: u32) -> Option<u32> {
    let q = corners(rgba, fw, fh, screen)?;
    let (a, b) = (q[3], q[0]);
    let t = if (a.1 - b.1).abs() < 1.0 { 0.0 } else { (y as f64 - a.1) / (b.1 - a.1) };
    let x = a.0 + (b.0 - a.0) * t.clamp(0.0, 1.0);
    let x = x.round().max(0.0) as u32;
    (x > screen.0 + 2 && x < screen.0 + screen.2 / 3).then_some(x)
}

// ------------------------------------------------------------------------------------- a message's text colour

/// A phone's pieces (frame pixels, as the original measured each one's look; before it looks for their emojis): the
/// text's colour taken again from its neutral ink, when an emoji's took its place. The original takes the third of
/// the ink furthest from the bubble: in a short message an emoji's darkest pixels are most of it — a dark grey text
/// measured brown (128, 90, 49), and the emoji then went unfound, its pixels the "text's" colour; the Arabic drawn
/// brown on the TV. Only a neutral bubble with a coloured text so measured, while most of its ink is neutral (a
/// coloured text of its own — a link — stays as measured). Only on an Xbox with the fixes on.
pub fn text_colours(pieces: &mut [Piece], rgba: &[u8], fw: u32, fh: u32) {
    if !xbox_pages::fixes() {
        return;
    }
    contain::run(Part::Phone, || (), || colours_from_ink(pieces, rgba, fw, fh))
}

fn colours_from_ink(pieces: &mut [Piece], rgba: &[u8], fw: u32, fh: u32) {
    let sat = |p: [u8; 3]| (*p.iter().max().unwrap_or(&0) as i32) - (*p.iter().min().unwrap_or(&0) as i32);
    let dist = |a: [u8; 3], b: [u8; 3]| (0..3).map(|c| (a[c] as i32 - b[c] as i32).abs()).max().unwrap_or(0);
    for p in pieces.iter_mut().filter(|p| !p.title) {
        let (bg, fg) = (p.look.bg, p.look.fg);
        if sat(bg) > 45 || sat(fg) <= 45 {
            continue;
        }
        let (x, y, w, h) = p.rect;
        let (mut all, mut neutral): (u32, Vec<[u8; 3]>) = (0, Vec::new());
        for yy in y..(y + h).min(fh) {
            for xx in (x..(x + w).min(fw)).step_by(2) {
                let i = ((yy * fw + xx) * 4) as usize;
                let c = [rgba[i], rgba[i + 1], rgba[i + 2]];
                if dist(c, bg) > 70 {
                    all += 1;
                    if sat(c) <= 45 {
                        neutral.push(c);
                    }
                }
            }
        }
        if neutral.len() < 20 || (neutral.len() as u32) * 10 < all * 4 {
            continue;
        }
        // (as the original: the third furthest from the bubble, its median channel by channel)
        neutral.sort_by_key(|c| std::cmp::Reverse(dist(*c, bg)));
        neutral.truncate((neutral.len() / 3).max(1));
        let mid = |k: usize| {
            let mut v: Vec<u8> = neutral.iter().map(|c| c[k]).collect();
            v.sort_unstable();
            v[v.len() / 2]
        };
        let now = [mid(0), mid(1), mid(2)];
        if std::env::var_os("VIT_DISK_DEBUG").is_some() {
            eprintln!("[fork-colour] {:?}: text {fg:?} -> {now:?} ({} of {all} ink neutral)", p.rect, neutral.len() * 3);
        }
        p.look.fg = now;
    }
}

// ------------------------------------------------------------------------------------- a steady size

type Box4 = (u32, u32, u32, u32);

/// The screen's box kept, a change waiting to be seen again, and when a box was last found.
#[derive(Default)]
pub struct Steady {
    kept: Option<Box4>,
    waiting: Option<Box4>,
    seen: Option<Instant>,
}

static STEADY: Mutex<Steady> = Mutex::new(Steady { kept: None, waiting: None, seen: None });

fn close(a: Box4, b: Box4) -> bool {
    // (a few pixels, or 3 % of the size: what the stream's compression moves an edge by)
    let tx = 8u32.max(a.2 * 3 / 100);
    let ty = 8u32.max(a.3 * 3 / 100);
    a.0.abs_diff(b.0) <= tx && (a.0 + a.2).abs_diff(b.0 + b.2) <= tx && a.1.abs_diff(b.1) <= ty && (a.1 + a.3).abs_diff(b.1 + b.3) <= ty
}

fn moved(a: Box4, b: Box4) -> bool {
    // (its middle by more than a tenth of its size, or a tenth bigger or smaller: moved, turned, brought closer)
    let (ax, ay) = (a.0 as i64 * 2 + a.2 as i64, a.1 as i64 * 2 + a.3 as i64);
    let (bx, by) = (b.0 as i64 * 2 + b.2 as i64, b.1 as i64 * 2 + b.3 as i64);
    (ax - bx).abs() > a.2 as i64 / 5 || (ay - by).abs() > a.3 as i64 / 5 || a.2.abs_diff(b.2) * 10 > a.2 || a.3.abs_diff(b.3) * 10 > a.3
}

impl Steady {
    /// The box to use for the box found now (`found`, after the original's own steadying).
    pub fn take(&mut self, found: Box4, now: Instant) -> Box4 {
        // (a phone put away a moment and back: a new one)
        if self.seen.is_some_and(|t| now.saturating_duration_since(t) > Duration::from_millis(1000)) {
            (self.kept, self.waiting) = (None, None);
        }
        self.seen = Some(now);
        let out = match self.kept {
            None => found,
            Some(k) if close(k, found) => k,
            Some(_) if self.kept.is_some_and(|k| moved(k, found)) => found,
            Some(k) => match self.waiting {
                Some(w) if close(w, found) => found,
                _ => {
                    self.waiting = Some(found);
                    return k;
                }
            },
        };
        self.waiting = None;
        self.kept = Some(out);
        out
    }
}

/// The screen's box from one read to the next, steady (see `Steady`): as found unless the fixes are on.
pub fn steady_box(found: Box4, now: Instant) -> Box4 {
    if !xbox_pages::fixes() {
        return found;
    }
    contain::run(Part::Phone, || found, || STEADY.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take(found, now))
}

// ------------------------------------------------------------------------------------- its colours on the TV

/// A light level of the stream back at the console's (the inverse of `xbox_pages::on_the_stream`, without its margin).
fn on_the_console(level: u8) -> u8 {
    super::tv_levels::on_the_console(level)
}

/// "#rrggbb" at the console's levels.
fn console_hex(s: &str) -> Option<String> {
    let h = s.strip_prefix('#').filter(|h| h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit()))?;
    let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok().map(on_the_console);
    Some(format!("#{:02x}{:02x}{:02x}", c(0)?, c(2)?, c(4)?))
}

/// The phone's colours in a TV's state (its screen, its bubbles and names, the message bubble) at the console's
/// levels, as the TV shows the game: only on an Xbox with its fixes on (`state` as `live::overlay_state` makes it).
pub fn tv_colours(state: &mut Value) {
    if !xbox_pages::fixes() {
        return;
    }
    contain::run(Part::Phone, || (), || phone_on_the_tv(state))
}

fn phone_on_the_tv(state: &mut Value) {
    let fix = |v: &mut Value, keys: &[&str]| {
        for k in keys {
            if let Some(c) = v.get(*k).and_then(Value::as_str).and_then(console_hex) {
                v[*k] = Value::String(c);
            }
        }
    };
    let phone = &mut state["phone"];
    if phone.is_null() {
        return;
    }
    fix(phone, &["screen_bg"]);
    if let Some(pieces) = phone.get_mut("pieces").and_then(Value::as_array_mut) {
        for p in pieces {
            fix(p, &["bg", "fg", "edge"]);
        }
    }
    if phone.get("chat").is_some_and(|c| !c.is_null()) {
        fix(&mut phone["chat"], &["bg", "fg", "name_fg"]);
    }
}

// ------------------------------------------------------------------------------------- a message kept while it's there

/// A small picture of a part of the screen (the frame's pixels `rgba`, `w` wide): 16 × 4 grey samples.
fn sig(rgba: &[u8], w: u32, h: u32, r: Box4) -> Vec<u8> {
    let mut out = Vec::with_capacity(64);
    for j in 0..4u32 {
        for i in 0..16u32 {
            let x = (r.0 + (2 * i + 1) * r.2 / 32).min(w.saturating_sub(1));
            let y = (r.1 + (2 * j + 1) * r.3 / 8).min(h.saturating_sub(1));
            let k = ((y * w + x) * 4) as usize;
            out.push(((rgba[k] as u32 * 3 + rgba[k + 1] as u32 * 6 + rgba[k + 2] as u32) / 10) as u8);
        }
    }
    out
}

/// The same picture (the original's measure for a page's line: under 6 apart on average).
fn same(a: &[u8], b: &[u8]) -> bool {
    !a.is_empty() && a.len() == b.len() && a.iter().zip(b).map(|(x, y)| x.abs_diff(*y) as u32).sum::<u32>() / (a.len() as u32) < 6
}

/// The messages shown last, each where it is on the screen and its picture then.
#[derive(Default)]
pub struct Kept {
    shown: Vec<(Piece, (i32, i32), Vec<u8>)>,
    screen: Option<Box4>,
}

static KEPT: Mutex<Kept> = Mutex::new(Kept { shown: Vec::new(), screen: None });

impl Kept {
    /// The pieces to show (`pieces`: the original's for this read, steady), the screen at `screen`, the picture the
    /// pieces' places are in `rgba` (`w` × `h`): a message shown last time and missing now stays while its place shows
    /// the same picture.
    pub fn keep(&mut self, rgba: &[u8], w: u32, h: u32, screen: Box4, mut pieces: Vec<Piece>) -> Vec<Piece> {
        // (another screen: nothing kept from the last one)
        if self.screen.is_some_and(|s| moved(s, screen)) {
            self.shown.clear();
        }
        let (sx, sy) = (screen.0 as i32, screen.1 as i32);
        let in_rows = |p: &Piece, q: &Piece| p.rect.1 < q.rect.1 + q.rect.3 && q.rect.1 < p.rect.1 + p.rect.3;
        let mut add = Vec::new();
        for (p, at, s) in &self.shown {
            if p.title || pieces.iter().any(|q| in_rows(q, p) || q.en == p.en) {
                continue;
            }
            let x = (sx + at.0).max(0) as u32;
            let y = (sy + at.1).max(0) as u32;
            if x + p.rect.2 > w || y + p.rect.3 > h {
                continue;
            }
            let rect = (x, y, p.rect.2, p.rect.3);
            if same(s, &sig(rgba, w, h, rect)) {
                add.push(Piece { rect, ..p.clone() });
            }
        }
        pieces.extend(add);
        pieces.sort_by_key(|p| p.rect.1);
        self.shown = pieces.iter().map(|p| (p.clone(), (p.rect.0 as i32 - sx, p.rect.1 as i32 - sy), sig(rgba, w, h, p.rect))).collect();
        self.screen = Some(screen);
        pieces
    }
}

/// The phone's pieces for this read, with the messages still on the screen kept (see `Kept`): as they are unless the
/// fixes are on.
pub fn keep_pieces(rgba: &[u8], w: u32, h: u32, screen: Box4, pieces: Vec<Piece>) -> Vec<Piece> {
    if !xbox_pages::fixes() || contain::down(Part::Phone) {
        return pieces;
    }
    // (a fault: this read's pieces lost — the next reads the original's)
    contain::run(Part::Phone, Vec::new, || KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner).keep(rgba, w, h, screen, pieces))
}

/// The phone gone: nothing kept for the next one.
pub fn gone() {
    let mut k = KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    k.shown.clear();
    k.screen = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fork_a_box_moving_a_few_pixels_keeps_its_size_and_a_real_change_takes() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut s = Steady::default();
        let first = (696, 192, 462, 696);
        assert_eq!(s.take(first, at(0)), first);
        // the stream's compression: 432 to 462 wide, 690 to 702 tall, the same picture
        for (i, b) in [(696, 186, 450, 702), (696, 198, 462, 690), (696, 186, 432, 702), (700, 190, 458, 700)].into_iter().enumerate() {
            assert_eq!(s.take(b, at(100 * (i as u64 + 1))), first, "{b:?}");
        }
        // a change seen once: not yet; seen again: taken
        let grown = (690, 180, 480, 730);
        assert_eq!(s.take(grown, at(600)), first);
        assert_eq!(s.take(grown, at(700)), grown);
        // the phone brought up the screen (its middle moved a lot): at once
        let up = (650, 60, 470, 720);
        assert_eq!(s.take(up, at(800)), up);
        // put away and out again elsewhere: as found
        let other = (900, 300, 400, 640);
        assert_eq!(s.take(other, at(3000)), other);
    }

    #[test]
    fn fork_the_phones_colours_go_back_to_the_consoles_levels() {
        // the stream's white 205 is the console's 252 or so; its screen (181, 165, 152) the console's (227, 209, 199)
        assert!(on_the_console(205) >= 252);
        assert_eq!(console_hex("#b5a598").as_deref(), Some("#e0cebf"));
        assert_eq!(console_hex("nope"), None);
        let mut state = serde_json::json!({ "phone": { "screen_bg": "#b5a598", "pieces": [{ "bg": "#a19c9e", "fg": "#3c3731", "ar": "x" }], "chat": null } });
        let before = state.clone();
        // (only on an Xbox with the fixes on)
        xbox_pages::test_active(Some(false));
        tv_colours(&mut state);
        assert_eq!(state, before);
        xbox_pages::test_active(Some(true));
        tv_colours(&mut state);
        xbox_pages::test_active(None);
        assert_eq!(state["phone"]["screen_bg"], "#e0cebf");
        assert_eq!(state["phone"]["pieces"][0]["bg"], "#c9c3c6");
        assert_eq!(state["phone"]["pieces"][0]["ar"], "x");
    }

    fn piece(en: &str, rect: Box4) -> Piece {
        Piece { rect, en: en.into(), title: false, name: None, look: Default::default(), split: None, avatar: None, preview: None, badge: None, emoji: Vec::new(), bubble: None }
    }

    #[test]
    fn fork_a_message_missed_stays_while_its_place_shows_it_and_goes_when_it_changes() {
        let (w, h) = (200u32, 300u32);
        let mut rgba = vec![200u8; (w * h * 4) as usize];
        // two bubbles: dark text marks in each
        let mark = |rgba: &mut Vec<u8>, r: Box4, v: u8| {
            for y in r.1..r.1 + r.3 {
                for x in (r.0..r.0 + r.2).step_by(3) {
                    let k = ((y * w + x) * 4) as usize;
                    rgba[k..k + 3].copy_from_slice(&[v, v, v]);
                }
            }
        };
        let (a, b) = ((20, 40, 150, 30), (20, 120, 150, 30));
        mark(&mut rgba, a, 40);
        mark(&mut rgba, b, 60);
        let screen = (10, 10, 180, 280);
        let mut k = Kept::default();
        let both = k.keep(&rgba, w, h, screen, vec![piece("first", a), piece("second", b)]);
        assert_eq!(both.len(), 2);
        // the second missed by the reading, its bubble still there: kept, in its place
        let again = k.keep(&rgba, w, h, screen, vec![piece("first", a)]);
        assert_eq!(again.iter().map(|p| p.en.as_str()).collect::<Vec<_>>(), ["first", "second"]);
        // its bubble changed (scrolled, another message there): gone at once
        mark(&mut rgba, b, 150);
        let changed = k.keep(&rgba, w, h, screen, vec![piece("first", a)]);
        assert_eq!(changed.len(), 1);
        // another screen: nothing kept from the last
        let moved_screen = k.keep(&rgba, w, h, (60, 60, 120, 200), vec![]);
        assert!(moved_screen.is_empty());
    }

    #[test]
    fn fork_shapes_read_as_words_are_left_out_of_a_phones_reading() {
        use crate::ocr::Word;
        // a chat on Xbox read upright (a real reading's boxes, its words replaced): the header's "<", the contact's
        // picture and the phone's edge read as words
        let w = |t: &str, r: Box4, line: u32| Word { text: t.into(), rect: r, line };
        let mut words = vec![
            w("ut", (8, 5, 34, 41), 0), w("Eiusmod", (214, 19, 58, 18), 0), w("et", (383, 3, 14, 42), 0), w("I", (444, 0, 15, 68), 0),
            w("Ad", (105, 64, 21, 14), 1), w("ex", (132, 66, 12, 11), 1), w("lorem???", (180, 60, 74, 19), 1), w("Sit", (260, 59, 32, 15), 1), w("amet", (308, 60, 47, 13), 1),
            w("ea??", (103, 87, 39, 19), 2), w("elit", (198, 86, 36, 13), 2), w("ipsum", (284, 88, 44, 17), 2), w("Nostrud", (333, 91, 65, 21), 2),
        ];
        let original = crate::phone::pieces(&words, 462, 696);
        // (the original: one piece from the screen's top, name and message together)
        assert_eq!(original.len(), 1);
        assert_eq!(original[0].rect.1, 0);
        xbox_pages::test_active(Some(true));
        drop_shapes(&mut words);
        xbox_pages::test_active(None);
        assert_eq!(words.iter().map(|w| w.text.as_str()).take(2).collect::<Vec<_>>(), ["Eiusmod", "Ad"]);
        let now = crate::phone::pieces(&words, 462, 696);
        assert_eq!(now.len(), 2, "{now:?}");
        assert!(now[0].title && now[0].en == "Eiusmod", "{:?}", now[0]);
        assert!(now[1].en.starts_with("Ad ex lorem??? Sit amet"), "{:?}", now[1]);
    }

    #[test]
    fn fork_a_bubbles_edge_read_as_letters_no_longer_splits_the_last_message() {
        use crate::ocr::Word;
        // a chat compressed as a weak stream would (JPEG 35), read upright (a real reading's boxes, its words replaced)
        let w = |t: &str, r: Box4, line: u32| Word { text: t.into(), rect: r, line };
        let mut words = vec![w("Eiusmod", (213, 15, 59, 36), 0), w("&", (386, 13, 28, 25), 0), w("/", (443, 0, 16, 73), 0), w("Ad", (105, 70, 21, 15), 1), w("ex", (131, 72, 12, 12), 1), w("in", (149, 71, 11, 12), 1), w("a", (165, 72, 9, 11), 1), w("lorem???", (179, 66, 74, 20), 1), w("Sit", (259, 65, 32, 15), 1), w("amet", (307, 66, 47, 12), 1), w("ea??", (103, 94, 38, 18), 2), w("I'd", (147, 94, 23, 13), 2), w("elit", (176, 95, 36, 12), 2), w("sit", (227, 94, 29, 12), 2), w("ipsum", (262, 90, 43, 15), 2), w("Nostrud", (311, 84, 65, 27), 2), w("dolor", (101, 120, 43, 14), 3), w("sed", (150, 118, 24, 15), 3), w("re", (180, 120, 18, 12), 3), w("enim...|", (204, 116, 54, 15), 3), w("qui", (264, 118, 35, 15), 3), w("se", (304, 115, 21, 14), 3), w("est", (331, 114, 25, 14), 3), w("vel", (99, 145, 26, 14), 4), w("I", (131, 144, 4, 14), 4), w("sit", (141, 146, 28, 12), 4), w("magna", (175, 142, 28, 15), 4), w("nec", (208, 143, 28, 17), 4), w("minim", (242, 141, 47, 15), 4), w("tempor", (295, 140, 37, 15), 4), w("quis", (338, 140, 34, 17), 4), w("me", (98, 172, 19, 14), 5), w("sed", (123, 169, 24, 14), 5), w("a", (152, 172, 9, 11), 5), w("per", (166, 169, 30, 17), 5), w("irure!!", (202, 167, 55, 15), 5), w("Nisi!", (263, 166, 47, 15), 5), w("Cum", (99, 229, 33, 16), 6), w("ha'c", (136, 229, 25, 15), 6), w("duis", (164, 228, 33, 20), 6), w("te", (202, 231, 25, 16), 6), w("labore", (232, 227, 50, 16), 6), w("Nam.", (287, 227, 32, 16), 6), w("Au'te", (325, 227, 50, 15), 6), w("ullamco", (97, 254, 58, 19), 7), w("velit", (159, 254, 45, 15), 7), w("nulla.", (209, 256, 60, 17), 7), w("Ab", (87, 315, 23, 16), 8), w("culp'a", (117, 316, 46, 15), 8), w("esse", (168, 319, 34, 12), 8), w("sub.", (208, 316, 31, 15), 8), w("fusc'e", (249, 316, 50, 15), 8), w("vix", (305, 319, 30, 15), 8), w("a", (341, 319, 9, 12), 8), w("tempor", (85, 342, 35, 14), 9), w("est", (126, 342, 25, 14), 9), w("sed", (157, 341, 23, 15), 9), w("sint??", (187, 341, 54, 16), 9), w("&", (253, 344, 13, 13), 9), w("sunt", (81, 403, 35, 15), 10), w("sub", (122, 404, 30, 14), 10), w("te", (189, 408, 24, 14), 10), w("rem", (219, 408, 32, 11), 10), w("ex", (257, 408, 13, 12), 10), w("dolore", (277, 405, 57, 16), 10), w("laboris", (79, 431, 64, 13), 11), w("de", (149, 431, 16, 13), 11), w("3", (171, 429, 10, 16), 11), w("aliqua", (187, 431, 57, 15), 11), w("ANIM", (250, 431, 52, 16), 11), w("@", (85, 477, 29, 30), 12), w("Justo", (127, 485, 50, 16), 12), w("Aliqua", (183, 486, 60, 17), 12), w("Veniam", (249, 488, 57, 19), 12), w("adipiscing", (53, 547, 316, 35), 13), w("res", (69, 569, 24, 15), 14), w("u", (98, 574, 10, 11), 14), w("lacus", (114, 572, 40, 14), 14), w("quo", (160, 572, 27, 15), 14), w("aliquip", (193, 576, 67, 14), 14), w("dis", (265, 578, 27, 16), 14), w("Incididunt?", (67, 597, 105, 16), 15), w("*", (185, 602, 4, 4), 15), w("in", (209, 602, 11, 13), 15), w("ante", (225, 601, 26, 15), 15), w("cillum", (257, 603, 46, 19), 15), w("arcu", (309, 604, 36, 19), 15), w("eam", (65, 622, 26, 14), 16), w("ne", (98, 622, 10, 14), 16), w("u", (114, 627, 9, 11), 16), w("si.", (129, 624, 24, 15), 16), w("ANIM", (160, 625, 51, 16), 16), w("commodo", (40, 654, 254, 15), 17), w("I", (345, 657, 18, 14), 17)];
        let msg = |ps: &[Piece]| ps.iter().find(|p| p.en.contains("arcu")).map(|p| p.en.clone()).unwrap_or_default();
        let before = msg(&crate::phone::pieces(&words, 462, 708));
        xbox_pages::test_active(Some(true));
        drop_shapes(&mut words);
        xbox_pages::test_active(None);
        let after = msg(&crate::phone::pieces(&words, 462, 708));
        assert!(!words.iter().any(|w| w.text == "adipiscing" || w.text == "commodo"));
        // (the original's: the edge's letters on the message's first line, "adipiscing res u lacus…", or the line lost)
        assert!(!before.starts_with("res u lacus quo aliquip dis"), "before: {before:?}");
        // the last message whole, its first line with it
        assert!(after.starts_with("res u lacus quo aliquip dis") && after.contains("ANIM"), "before: {before:?} after: {after:?}");
    }

    #[test]
    fn fork_an_emoji_read_as_a_letter_leaves_the_message() {
        use crate::ocr::Word;
        let mut p = piece("sunt sub 4 te rem ex dolore laboris", (700, 500, 260, 50));
        p.emoji = vec![(770, 502, 23, 24)];
        let words = vec![Word { text: "4".into(), rect: (72, 304, 12, 16), line: 0 }, Word { text: "te".into(), rect: (95, 304, 20, 16), line: 0 }];
        let mut ps = vec![p.clone()];
        emoji_words(&mut ps, &words, 700, 200);
        assert_eq!(ps[0].en, p.en, "only on an Xbox with the fixes on");
        xbox_pages::test_active(Some(true));
        emoji_words(&mut ps, &words, 700, 200);
        xbox_pages::test_active(None);
        assert_eq!(ps[0].en, "sunt sub te rem ex dolore laboris");
    }

    #[test]
    fn fork_the_tinted_search_only_on_an_xbox_with_its_fixes() {
        xbox_pages::test_active(Some(false));
        assert_eq!(tinted(|| Some(light_spread(227))), None);
        assert_eq!(light_spread(227), 30);
        xbox_pages::test_active(Some(true));
        assert_eq!(tinted(|| Some(light_spread(227))), Some(75));
        assert_eq!(light_spread(227), 30, "only while the search runs");
        xbox_pages::test_active(None);
    }

    /// A dark frame (960 × 540) with a warm light shaped like a phone's screen at `at` (frame pixels), or none.
    fn warm_frame(at: Option<Box4>) -> Vec<u8> {
        let (w, h) = (960u32, 540u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for (k, px) in rgba.chunks_mut(4).enumerate() {
            let (x, y) = (k as u32 % w, k as u32 / w);
            let inside = at.is_some_and(|r| x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3);
            px.copy_from_slice(&if inside { [210, 178, 143, 255] } else { [60, 50, 45, 255] });
        }
        rgba
    }

    #[test]
    fn fork_a_fault_in_this_copys_phone_parts_leaves_the_originals_reading() {
        xbox_pages::test_active(Some(true));
        tint_afresh();
        let phone = warm_frame(Some((400, 100, 160, 260)));
        // a fault in the search under a cast (the original's search, with this copy's cast allowed): no phone, the fault
        // held in it, and the cast's flag off again (the original's own searches as they were)
        assert_eq!(tinted_in(&phone, 960, 540, || -> Option<i32> { panic!("a fault in the search") }), None);
        assert_eq!(light_spread(227), 30);
        // this copy's phone parts off from then on: the original's way for each
        assert!(contain::down(Part::Phone));
        tint_afresh();
        assert_eq!(tinted_in(&phone, 960, 540, || Some(1)), None);
        let b = (400, 100, 160, 260);
        assert_eq!(steady_box(b, Instant::now()), b);
        assert_eq!(screen_left(&phone, 960, 540, b, 200), None);
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_a_search_with_a_cast_only_where_a_phone_shaped_warm_light_is() {
        xbox_pages::test_active(Some(true));
        tint_afresh();
        let mut searched = 0;
        // (none: no search, no wait)
        let none = warm_frame(None);
        assert_eq!(tinted_in(&none, 960, 540, || { searched += 1; None::<i32> }), None);
        assert_eq!(searched, 0);
        // a phone-shaped light twice as warm as the user's chat (66 apart): looked in at once
        let phone = warm_frame(Some((400, 100, 160, 260)));
        assert_eq!(cast_phone(&phone, 960, 540).map(|b| (b.2, b.3)), Some((160, 256)));
        assert_eq!(tinted_in(&phone, 960, 540, || { searched += 1; None::<i32> }), None);
        assert_eq!(searched, 1);
        // no phone found in it: the same light not searched again a moment on…
        assert_eq!(tinted_in(&phone, 960, 540, || { searched += 1; Some(1) }), None);
        assert_eq!(searched, 1);
        // …but elsewhere, at once
        let moved = warm_frame(Some((200, 150, 160, 260)));
        assert_eq!(tinted_in(&moved, 960, 540, || { searched += 1; Some(2) }), Some(2));
        assert_eq!(searched, 2);
        // found: looked for on every frame
        assert_eq!(tinted_in(&moved, 960, 540, || { searched += 1; Some(3) }), Some(3));
        assert_eq!(searched, 3);
        // a wide warm light (a wall, the sky): no phone's shape, no search
        let wall = warm_frame(Some((0, 0, 960, 200)));
        assert!(cast_phone(&wall, 960, 540).is_none());
        tint_afresh();
        xbox_pages::test_active(None);
    }

    /// A frame (w × h) of a dark scene with a phone's light screen in it (`screen`, frame pixels), dark marks in it
    /// where `marks` are (frame pixels: letters' rows, a bubble's text).
    fn phone_frame(w: u32, h: u32, screen: Box4, marks: &[Box4]) -> Vec<u8> {
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let inside = x >= screen.0 && x < screen.0 + screen.2 && y >= screen.1 && y < screen.1 + screen.3;
                let mark = marks.iter().any(|m| x >= m.0 && x < m.0 + m.2 && y >= m.1 && y < m.1 + m.3 && (x + y) % 3 != 0);
                let v = if mark { 40 } else if inside { 225 } else { 45 };
                let k = ((y * w + x) * 4) as usize;
                rgba[k..k + 4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        rgba
    }

    fn word(t: &str, rect: Box4, line: u32) -> crate::ocr::Word {
        crate::ocr::Word { text: t.into(), rect, line }
    }

    fn view(ws: &[crate::ocr::Word]) -> Vec<(String, Box4, u32)> {
        ws.iter().map(|w| (w.text.clone(), w.rect, w.line)).collect()
    }

    #[test]
    fn fork_a_point_in_from_a_screens_sides() {
        // a screen slanted as a phone held in the hand is: its left side from (100, 60) down to (80, 340)
        let q = [(100.0, 60.0), (260.0, 60.0), (240.0, 340.0), (80.0, 340.0)];
        assert!((in_from_sides(q, 150.0, 200.0) - 59.9).abs() < 0.5, "{}", in_from_sides(q, 150.0, 200.0));
        assert!(in_from_sides(q, 85.0, 70.0) < 0.0, "off the screen at its left");
        // (above or under it, its sides' own measure: a photo as wide as the screen can split its light in two)
        assert!(in_from_sides(q, 180.0, 20.0) > 50.0);
    }

    #[test]
    fn fork_the_words_off_a_tilted_phones_screen_are_left_out() {
        // the box round the screen (as the screen of a phone held tilted is read, upright: the phone's frame at its sides)
        let (fw, fh) = (400u32, 400u32);
        let light = (100, 60, 160, 280);
        let rgba = phone_frame(fw, fh, light, &[]);
        let screen = (80, 50, 200, 300);
        let mut words = vec![
            word("Contact", (60, 22, 52, 15), 0),
            // (the phone's frame read as letters, in the box at the screen's left: 6 px out and 4 px in)
            word("ae", (8, 101, 20, 15), 1),
            word("Lorem", (44, 101, 40, 15), 1),
            word("ipsum", (88, 101, 40, 15), 1),
            word("fy", (20, 130, 12, 15), 2),
            word("dolor", (44, 130, 40, 15), 2),
        ];
        let before = view(&words);
        let texts = |ws: &[crate::ocr::Word]| crate::phone::pieces(ws, screen.2, screen.3).into_iter().map(|p| p.en).collect::<Vec<_>>();
        // (the original's: the frame's letters in the message)
        assert!(texts(&words).iter().any(|t| t.contains("ae Lorem")), "{:?}", texts(&words));
        screen_words(&mut words, &rgba, fw, fh, screen);
        assert_eq!(view(&words), before, "only on an Xbox with the fixes on");
        xbox_pages::test_active(Some(true));
        screen_words(&mut words, &rgba, fw, fh, screen);
        assert_eq!(words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(), ["Contact", "Lorem", "ipsum", "dolor"]);
        assert!(texts(&words).iter().any(|t| t.starts_with("Lorem ipsum")), "{:?}", texts(&words));
        // a screen with no corners of its own (a light sign, a doorway taken for one): its words as the original reads them
        let flat = vec![200u8; (fw * fh * 4) as usize];
        let mut on_a_sign: Vec<crate::ocr::Word> = before.iter().map(|(t, r, l)| word(t, *r, *l)).collect();
        screen_words(&mut on_a_sign, &flat, fw, fh, screen);
        xbox_pages::test_active(None);
        assert_eq!(view(&on_a_sign), before);
    }

    #[test]
    fn fork_a_lone_words_box_taken_down_to_its_header_is_its_letters() {
        let (fw, fh) = (400u32, 400u32);
        let light = (100, 60, 160, 280);
        let screen = (100, 60, 160, 280);
        // the title's letters at rows 76 to 89 (frame pixels); the reading's box for it from 70 down to 117, the
        // header's lower edge, 9 px over the first message's line at 126
        let rgba = phone_frame(fw, fh, light, &[(160, 76, 40, 14), (120, 126, 120, 15), (120, 150, 120, 15)]);
        let mut words = vec![
            word("Contact", (60, 10, 40, 47), 0),
            word("Lorem", (20, 66, 50, 15), 1),
            word("ipsum", (74, 66, 50, 15), 1),
            word("dolor", (20, 90, 50, 15), 2),
            word("magna", (74, 90, 50, 15), 2),
        ];
        let lines = |ws: &[crate::ocr::Word]| ws.iter().map(|w| (w.rect.1, w.rect.3)).collect::<Vec<_>>();
        let before = lines(&words);
        // (the original's: the title taken as the first message's name, no chat's title)
        let original = crate::phone::pieces(&words, screen.2, screen.3);
        assert!(!original.iter().any(|p| p.title), "{:?}", original.iter().map(|p| (p.title, p.en.as_str(), p.name.as_deref())).collect::<Vec<_>>());
        xbox_pages::test_active(Some(true));
        screen_words(&mut words, &rgba, fw, fh, screen);
        xbox_pages::test_active(None);
        // the title: its letters' rows, a row round them; the words on lines of their own unchanged
        let (y, h) = (words[0].rect.1, words[0].rect.3);
        assert!((14..=16).contains(&y) && (14..=18).contains(&h), "{:?}", words[0].rect);
        assert_eq!(lines(&words)[1..], before[1..]);
        // the original's pieces now: the title its own piece, over the first message
        let ps = crate::phone::pieces(&words, screen.2, screen.3);
        assert!(ps[0].title && ps[0].en == "Contact", "{:?}", ps.iter().map(|p| (p.title, p.en.as_str())).collect::<Vec<_>>());
    }

    #[test]
    fn fork_a_short_word_by_an_emoji_or_on_a_blurred_line_is_a_word() {
        xbox_pages::test_active(Some(true));
        // a blurred line: the reading's boxes for all its words two lines tall
        let mut blurred = vec![
            word("Lorem", (20, 10, 50, 15), 0),
            word("ipsum", (74, 10, 50, 15), 0),
            word("dolor", (128, 10, 50, 15), 0),
            word("Ut", (20, 40, 20, 39), 1),
            word("enim", (44, 40, 40, 39), 1),
            word("ad", (88, 40, 20, 39), 1),
            word("minim", (112, 40, 50, 39), 1),
        ];
        drop_shapes(&mut blurred);
        assert_eq!(blurred.len(), 7, "{:?}", view(&blurred));
        // a short word's box as tall as the emoji beside it, a word 8 px after it; and a word's "??" counted
        let mut by_emoji = vec![
            word("Lorem", (20, 10, 50, 15), 0),
            word("ipsum", (74, 10, 50, 15), 0),
            word("dolor", (128, 10, 50, 15), 0),
            word("ut", (20, 34, 14, 31), 1),
            word("sit", (42, 40, 24, 15), 1),
            word("ad??", (70, 40, 37, 15), 1),
        ];
        drop_shapes(&mut by_emoji);
        assert_eq!(by_emoji.len(), 6, "{:?}", view(&by_emoji));
        // and a shape: a letter or two as tall, apart from any word
        let mut shape = by_emoji.clone();
        shape.push(word("os", (300, 0, 14, 42), 0));
        drop_shapes(&mut shape);
        xbox_pages::test_active(None);
        assert_eq!(shape.len(), 6);
    }

    #[test]
    fn fork_a_texts_colour_is_its_own_not_its_emojis() {
        let (fw, fh) = (300u32, 120u32);
        let mut rgba = vec![0u8; (fw * fh * 4) as usize];
        let mut put = |x: u32, y: u32, c: [u8; 3]| {
            let k = ((y * fw + x) * 4) as usize;
            rgba[k..k + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        };
        for y in 0..fh {
            for x in 0..fw {
                put(x, y, [230, 214, 200]);
            }
        }
        // a short message's two lines, grey (the stream softens thin letters: 120 from the bubble at most, where the
        // emoji's brown is 180 — as measured, 103 and 133); an emoji at the second's end
        for line in [20u32, 50] {
            for x in (12..190).step_by(6) {
                for y in line..line + 14 {
                    put(x, y, [110, 100, 90]);
                    put(x + 1, y, [110, 100, 90]);
                }
            }
        }
        for y in 45..71 {
            for x in 200..226 {
                put(x, y, if (x + y) % 2 == 0 { [120, 80, 20] } else { [180, 130, 30] });
            }
        }
        let (rect, screen, lh) = ((10, 18, 230, 56), (0, 0, fw, fh), 23);
        let area = (rect.0 - 2, rect.1 - 2, rect.2 + 4, rect.3 + lh + 4);
        let sat = |c: [u8; 3]| *c.iter().max().unwrap() as i32 - *c.iter().min().unwrap() as i32;
        let look = crate::phone::look_of(&rgba, fw, fh, rect, screen);
        // (the original's: the emoji's colour taken for the text's, and the emoji then unfound)
        assert!(sat(look.fg) > 45, "{:?}", look.fg);
        assert!(crate::chat::emoji_in(&rgba, fw, fh, area, look.bg, look.fg, lh).is_empty());
        let mut ps = vec![piece("lorem ipsum dolor", rect)];
        ps[0].look = look.clone();
        text_colours(&mut ps, &rgba, fw, fh);
        assert_eq!(ps[0].look.fg, look.fg, "only on an Xbox with the fixes on");
        xbox_pages::test_active(Some(true));
        text_colours(&mut ps, &rgba, fw, fh);
        assert_eq!(ps[0].look.fg, [110, 100, 90]);
        assert_eq!(crate::chat::emoji_in(&rgba, fw, fh, area, ps[0].look.bg, ps[0].look.fg, lh).len(), 1);
        // a text coloured all through (a link): as measured
        let mut link = vec![piece("lorem ipsum", rect)];
        link[0].look.bg = [230, 214, 200];
        link[0].look.fg = [40, 90, 200];
        let mut blue = vec![0u8; (fw * fh * 4) as usize];
        for (k, px) in blue.chunks_mut(4).enumerate() {
            let (x, y) = (k as u32 % fw, k as u32 / fw);
            let ink = (20..34).contains(&y) && (12..190).contains(&x) && x % 6 < 2;
            px.copy_from_slice(&if ink { [40, 90, 200, 255] } else { [230, 214, 200, 255] });
        }
        text_colours(&mut link, &blue, fw, fh);
        xbox_pages::test_active(None);
        assert_eq!(link[0].look.fg, [40, 90, 200]);
    }

    #[test]
    fn fork_the_screens_colour_is_the_screens_not_its_frames() {
        // a phone held tilted, read upright in the box round it: its light grey frame, a dark ring, the screen
        let (fw, fh) = (360u32, 400u32);
        let mut rgba = vec![0u8; (fw * fh * 4) as usize];
        for (k, px) in rgba.chunks_mut(4).enumerate() {
            let (x, y) = (k as u32 % fw, k as u32 / fw);
            let c = if (100..260).contains(&x) && (60..340).contains(&y) {
                [225, 210, 198]
            } else if (97..263).contains(&x) && (57..343).contains(&y) {
                [30, 30, 30]
            } else if (90..270).contains(&x) && (50..350).contains(&y) {
                [170, 170, 170]
            } else {
                [40, 45, 40]
            };
            px.copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
        let boxed = (80, 50, 200, 300);
        // (the original's: the frame's colour)
        assert_eq!(crate::phone::screen_bg(&rgba, fw, fh, boxed, 100, 140), [170, 170, 170]);
        xbox_pages::test_active(Some(true));
        assert_eq!(crate::phone::screen_bg(&rgba, fw, fh, boxed, 100, 140), [225, 210, 198]);
        // the box the screen itself (a phone held upright): as the original
        assert_eq!(screen_left(&rgba, fw, fh, (100, 60, 160, 280), 120), None);
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_marks_far_from_a_chats_title_on_its_line_are_left_out() {
        let mut words = vec![
            word("al", (5, 12, 30, 20), 0),
            word("Contact", (100, 10, 58, 18), 0),
            word("o&", (230, 12, 29, 22), 0),
            word("Lorem", (20, 60, 50, 15), 1),
            word("a", (200, 60, 9, 12), 1),
            word("ipsum", (20, 84, 50, 15), 2),
        ];
        apart_from_title(&mut words);
        assert_eq!(words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(), ["Contact", "Lorem", "a", "ipsum"]);
        // a name of two words, the second short and near: a name
        let mut name = vec![word("Uncle", (100, 10, 50, 18), 0), word("Jo", (156, 10, 20, 18), 0), word("Lorem", (20, 60, 50, 15), 1)];
        apart_from_title(&mut name);
        assert_eq!(name.len(), 3);
    }
}
