//! GTA VI's help box on Xbox known by its own letters, not by the scene under it (see FORK.md: «صندوق المساعدة: يُعرف
//! من حروفه»): read once, its translation up as long as its letters are where they were, and off with them.
//!
//! 2.0.3 (engine.rs, the help box): `helpbox::find` on each pass (the box's first row dark, with light letters on it), and
//! the box read again whenever the picture of its zone changed — a zone from the box's top down 30% of the picture, most
//! of it the scene under the box. So the camera moving had the box read again on every pass while it was up, each read
//! PaddleOCR's by default, on the reading thread: on the player's computer the translation came very late, or not before
//! the box had gone. A read that came out a little different, not translated yet, took the translation off while the box
//! stayed. A box shown again was read again. Gone: 400 ms after it was last seen, seen once a pass.
//!
//! Here, while the Xbox layer's fixes are on (`xbox_pages::fixes`; VI_FORK_HELP=original: the original's way, to
//! compare):
//! - the box's letters: a grid of cells over it, each its lightest pixel. The box's ground is 81–98% opaque (web/
//!   common.js `renderHelp`, fitted on the game's frames): the scene through it never lights it past about 70, so its
//!   dark cells stay dark and none of them lights up to a letter's light whatever moves behind it. Its letters are
//!   told by their own light (the stream's white is about 205 on Xbox, 250 in a console's own picture). The box gone,
//!   or another in its place: its letters dark or dim, or its dark ground light, or letters where it had none;
//! - the box up while its letters are where they were (its icons left out: a button's sign may pulse): not read again,
//!   and its translation kept up over a frame `find` missed it in (a bright scene past a short box's first row);
//! - a box read before, seen again (its letters, and it ends where it ended — not a longer box in its place): its
//!   reading at once, no read (the last 16);
//! - a new box read once it's all there (the rows above its first line, over its text, as dark as the box's ground
//!   gets — not while it fades in over a light part of the scene, a dark part beside it or not; over a dark scene
//!   `find` sees it only then), in its own rows only, not the scene under it (`tight`: less for the reader to read);
//!   read again if its letters light up well past what they were;
//! - only the box's own part compared: no further than its text's end and its padding, nor its ground's end (the
//!   reader's box can run on into the scene, a shape there taken for an icon; the scene moving there isn't the box);
//! - its letters gone, or another box's: its translation off at the next pass (`grace`), not 400 ms later;
//! - and on each frame the capture takes (`watch`, the capture's thread), not only on the reading's pass (a pass can
//!   take a second or more on a slow computer, its help step's frame as old): the TV given the box's translation while
//!   its letters are there on the latest frame (`into_state`), off on the first frame they aren't, and a box whose
//!   translation it was given before on the first frame its letters are there again — no read, no pass waited for.
//!
//! Translations themselves were kept already: the memory, and the texts the translator gave in this session.

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::json;

use crate::frame::FrameData;
use crate::helpbox::HelpBox;

use super::contain::{self, Part};
use super::{linelog, xbox_pages};

/// A part of the picture, in its pixels: left, top, width, height.
pub type Zone = (u32, u32, u32, u32);

// (the original's, helpbox.rs: the box's widest at 1080p, a line's pitch, the room under its text)
const WIDEST: f64 = 445.0;
const PITCH: f64 = 33.0;
const UNDER: f64 = 11.0;

/// The box's dark ground, and as light as it gets while it's the same box (the stream's noise).
const DARK: u8 = 110;
const DARK_KEPT: u8 = 130;
/// A letter's light: 85% of the letters' own, from 150, at most 190 (as `find` counts letters); 20 less while it's
/// the same box.
const LIT_LEAST: u8 = 150;
const LIT_MOST: u8 = 190;
const LIT_SLACK: u8 = 20;
/// The letters lit up past what they were when read (read while fading in): read again.
const BRIGHTER: u8 = 30;
/// The box all there: the rows above its first line, over its text, as dark as its ground gets over any scene (81% opaque
/// at its right end: 21 and a fifth of the scene, 70 over the lightest; fading in over a light scene, lighter).
const ALL_THERE: u8 = 80;
/// Its left padding past it, under it, as dark as its own ground there (the stream's noise).
const GROUND_SLACK: u8 = 12;
/// Its own ground at its left all there: 98% opaque, a few levels over any scene (8 over the lightest, and the stream's
/// noise); fading in, lighter — till its letters are as light as letters (three quarters of the way in over a scene
/// lighter than this).
const BOX_IN: u8 = 16;
/// Its text's end: a gap wider than a word's space (6 px at 1080p) — the box's padding past its text is 14 px.
const GAP: f64 = 12.0;
/// A box `find` misses for its letters' light alone (`find_dim`): a letter as light as `LIT_LEAST`, and this much over
/// the box's ground, at most `find`'s own 190. On the player's 12-18 stream the box's letters were 170 to 189 at 1080p
/// and dimmer at 720p: `find` counted 0 to 3 of its 12 and the box went untranslated; 76 to 195 of them here.
const DIM_OVER: u8 = 100;
/// ... and its left padding its own ground, as the box's ground is and nothing else there is: as dark as this (98%
/// opaque: the 12-12 stream's 16 at most, the 12-18 stream's 27 to 29, at 1080p and 720p), even (`GROUND_SLACK`: the
/// scene's never more than a few levels through it) and grey (its colour within this: 2 to 8 on the player's frames;
/// the Xbox guide's panel there, as even and 42 dark, is slate blue, 14 to 15).
const PAD_MOST: u8 = 35;
const PAD_GREY: u8 = 10;
const PADDING_IN: f64 = 11.0;
/// Cells turned from a letter to the dark ground or back, for another box (a letter is 10 to 15 cells).
const FLIPS: usize = 8;
/// Of a line's letters, and of the box's dark ground, how much the same still (in tenths).
const KEPT_TENTHS: usize = 7;
/// A line with fewer lit cells than this isn't compared alone.
const FEW: usize = 6;
/// The boxes read before that are known again by their letters.
const REMEMBERED: usize = 16;
/// A new box waits this long at most to be all there before it's read.
const SETTLE: Duration = Duration::from_millis(300);
/// Its translation off once its letters are gone, at the next pass after this (the original: 400 ms).
const GRACE: Duration = Duration::from_millis(50);
const ORIGINAL_GRACE: Duration = Duration::from_millis(400);

/// A grid over a part of the picture: each cell's lightest pixel.
#[derive(Clone, Debug, PartialEq)]
struct Letters {
    size: (u32, u32),
    rect: Zone,
    /// cells across, and a cell's side in pixels
    nx: u32,
    cell: u32,
    cells: Vec<u8>,
}

/// A box's letters as they were, to tell them again.
#[derive(Clone, Debug)]
struct Ref {
    letters: Letters,
    /// its letters' own light (`peak`), and the light that's a letter's (`lit_level`)
    peak: u8,
    hi: u8,
    /// a line's pitch, in cells (each line compared on its own)
    band: u32,
    /// cells left out: its icons
    skip: Vec<bool>,
}

/// A box as read: its letters then, its first line's alone, and what was read (None: what `find` took for a box
/// wasn't one).
#[derive(Clone, Debug)]
struct Seen {
    whole: Ref,
    head: Ref,
    pitch: u32,
    /// a dark ground with letters' light in it past its right or bottom edge when it was read (a scene's lights at
    /// night): it isn't watched for growing
    past: bool,
    /// its own ground at its left (`left_ground`)
    ground: u8,
    hb: Option<HelpBox>,
    zone: Zone,
}

impl Seen {
    fn en(&self) -> Option<&str> {
        self.hb.as_ref().map(|h| h.en.as_str())
    }
}

/// A new box found, not all there yet: since when.
#[derive(Debug)]
struct Waiting {
    since: Instant,
}

#[derive(Default, Debug)]
struct State {
    /// the box read last
    up: Option<Seen>,
    /// boxes read before, the latest first
    kept: Vec<Seen>,
    waiting: Option<Waiting>,
    /// when the help step last waited for a new box's letters to settle (`fresh`)
    settled: Option<Instant>,
    /// what the log was told last (an event a change)
    told: &'static str,
}

// (the app's one; in tests each test's thread its own)
#[cfg(not(test))]
static STATE: std::sync::Mutex<Option<State>> = std::sync::Mutex::new(None);
#[cfg(test)]
thread_local! {
    static STATE: std::cell::RefCell<Option<State>> = const { std::cell::RefCell::new(None) };
}

fn with<T>(work: impl FnOnce(&mut State) -> T) -> T {
    #[cfg(not(test))]
    {
        let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
        work(g.get_or_insert_with(State::default))
    }
    #[cfg(test)]
    {
        STATE.with(|s| work(s.borrow_mut().get_or_insert_with(State::default)))
    }
}

/// What this copy makes of the help box on the frame.
#[derive(Debug)]
pub enum Look {
    /// The original's way (the Xbox layer's fixes off).
    Original,
    /// No box (or the box up gone).
    Nothing,
    /// A new box still lighting up: read on a later pass.
    Wait,
    /// The box up, or one read before: its reading (no read), and where it is.
    Known(Option<HelpBox>, Zone),
    /// A new box, its letters settled: read it.
    Read(Zone),
}

impl Look {
    /// Where to look for the box this pass: the original's `find`, or this copy's (the box up kept over a frame `find`
    /// missed it in; none while a new one lights up).
    pub fn zone(&self, found: Option<Zone>) -> Option<Zone> {
        match self {
            Look::Original => found,
            Look::Nothing | Look::Wait => None,
            Look::Known(_, z) | Look::Read(z) => Some(*z),
        }
    }

    /// The original's "the box's zone as it was when read" (`original`): on Xbox, the box known by its letters — its
    /// reading put in the original's memo (`memo`, with the zone's picture `sig` as the original keeps it), not read
    /// again; a new box read.
    pub fn same(&self, original: bool, memo: &mut Option<(Vec<u8>, Option<HelpBox>)>, sig: &[u8]) -> bool {
        match self {
            Look::Known(hb, _) => {
                *memo = Some((sig.to_vec(), hb.clone()));
                true
            }
            Look::Read(_) => false,
            Look::Original | Look::Nothing | Look::Wait => original,
        }
    }
}

/// This copy's way with the box on now: the Xbox layer's fixes on, and not VI_FORK_HELP=original.
fn on() -> bool {
    static ORIGINAL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let original = *ORIGINAL.get_or_init(|| std::env::var("VI_FORK_HELP").is_ok_and(|v| v == "original"));
    xbox_pages::fixes() && !original
}

fn scale(f: &FrameData) -> f64 {
    f.h as f64 / 1080.0
}

fn lum(f: &FrameData, x: u32, y: u32) -> u8 {
    let i = ((y * f.w + x) * 4) as usize;
    ((f.rgba[i] as u32 * 299 + f.rgba[i + 1] as u32 * 587 + f.rgba[i + 2] as u32 * 114) / 1000) as u8
}

/// `r` within the picture.
fn clip(f: &FrameData, (x, y, w, h): Zone) -> Zone {
    let (x, y) = (x.min(f.w), y.min(f.h));
    (x, y, w.min(f.w - x), h.min(f.h - y))
}

/// The cells over `rect`: about 3 × 3 pixels at 1080p, each its lightest pixel.
fn letters(f: &FrameData, rect: Zone) -> Letters {
    let cell = ((3.0 * scale(f)).round() as u32).max(2);
    let rect = clip(f, rect);
    let (x0, y0, w, h) = rect;
    let (nx, ny) = (w / cell, h / cell);
    let mut cells = Vec::with_capacity((nx * ny) as usize);
    for cy in 0..ny {
        for cx in 0..nx {
            let mut m = 0;
            for y in y0 + cy * cell..y0 + (cy + 1) * cell {
                for x in x0 + cx * cell..x0 + (cx + 1) * cell {
                    m = m.max(lum(f, x, y));
                }
            }
            cells.push(m);
        }
    }
    Letters { size: (f.w, f.h), rect, nx, cell, cells }
}

/// The letters' own light: the 90th percentile of the cells from 150 (0: hardly any).
fn peak(l: &Letters) -> u8 {
    let mut v: Vec<u8> = l.cells.iter().copied().filter(|&c| c >= LIT_LEAST).collect();
    if v.len() < FEW {
        return 0;
    }
    v.sort_unstable();
    v[v.len() * 9 / 10]
}

fn lit_level(peak: u8) -> u8 {
    ((peak as u32 * 85 / 100) as u8).clamp(LIT_LEAST, LIT_MOST)
}

/// `rect`'s letters as they are now, to tell them again (`icons` left out).
fn reference(f: &FrameData, rect: Zone, icons: &[Zone], pitch: u32) -> Ref {
    let letters = letters(f, rect);
    let peak = peak(&letters);
    let band = (pitch / letters.cell).max(1);
    let mut skip = vec![false; letters.cells.len()];
    if letters.nx > 0 {
        let (x0, y0, _, _) = letters.rect;
        let (c, nx, ny) = (letters.cell as i64, letters.nx as i64, (letters.cells.len() as u32 / letters.nx) as i64);
        for &(ix, iy, iw, ih) in icons {
            // (with a cell round it)
            let cx0 = ((ix as i64 - x0 as i64) / c - 1).max(0);
            let cx1 = ((ix as i64 + iw as i64 - x0 as i64) / c + 1).min(nx - 1);
            let cy0 = ((iy as i64 - y0 as i64) / c - 1).max(0);
            let cy1 = ((iy as i64 + ih as i64 - y0 as i64) / c + 1).min(ny - 1);
            for cy in cy0..=cy1 {
                for cx in cx0..=cx1 {
                    skip[(cy * nx + cx) as usize] = true;
                }
            }
        }
    }
    Ref { hi: lit_level(peak), peak, band, skip, letters }
}

/// Are these `r`'s letters still (the same place, the same picture size)? Few cells turned from a letter to the dark
/// ground or back; on each line, most of its letters lit (from 20 under their light); most of the dark ground dark; and
/// no lighter than they were.
fn still(r: &Ref, now: &Letters) -> bool {
    let then = &r.letters;
    if then.size != now.size || then.rect != now.rect || then.cells.len() != now.cells.len() || then.nx == 0 {
        return false;
    }
    let rows = then.cells.len() as u32 / then.nx;
    let mut lit = vec![0usize; rows.div_ceil(r.band) as usize];
    let mut lit_kept = lit.clone();
    let (mut flips, mut dark, mut dark_kept) = (0, 0, 0);
    let kept_at = r.hi.saturating_sub(LIT_SLACK);
    for (i, (&a, &b)) in then.cells.iter().zip(&now.cells).enumerate() {
        if r.skip[i] {
            continue;
        }
        if a >= r.hi {
            let line = (i as u32 / then.nx / r.band) as usize;
            lit[line] += 1;
            lit_kept[line] += (b >= kept_at) as usize;
            flips += (b <= DARK) as usize;
        } else if a <= DARK {
            dark += 1;
            dark_kept += (b <= DARK_KEPT) as usize;
            flips += (b >= r.hi) as usize;
        }
    }
    lit.iter().sum::<usize>() >= FEW
        && flips < FLIPS
        && lit.iter().zip(&lit_kept).all(|(&n, &k)| n < FEW || k * 10 >= n * KEPT_TENTHS)
        && dark_kept * 10 >= dark * KEPT_TENTHS
        && peak(now) <= r.peak.saturating_add(BRIGHTER)
}

/// Light on a dark ground in `r`, as `find` tells the box's first row: its median at most 90, `need` samples or more as
/// light as letters.
fn lit_on_dark(f: &FrameData, r: Zone, hi: u8, need: usize) -> bool {
    let (x0, y0, w, h) = clip(f, r);
    if w < 8 || h < 8 {
        return false;
    }
    let (mut ground, mut lit) = (Vec::new(), 0);
    for y in (y0 + 1..y0 + h).step_by(2) {
        for x in (x0 + 1..x0 + w).step_by(3) {
            let l = lum(f, x, y);
            ground.push(l);
            lit += (l >= hi) as usize;
        }
    }
    ground.sort_unstable();
    ground[ground.len() / 2] <= 90 && lit >= need
}

/// `need` or more of `r`'s pixels as light as letters.
fn lit_in(f: &FrameData, r: Zone, need: usize) -> bool {
    let (x0, y0, w, h) = clip(f, r);
    let mut n = 0;
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            if lum(f, x, y) >= LIT_LEAST {
                n += 1;
                if n >= need {
                    return true;
                }
            }
        }
    }
    false
}

/// The box's own ground at its left in `rect` (its left padding: no letters there), 98% opaque — the scene's never more
/// than a few levels through it, whatever is behind: the 95th percentile of it.
fn left_ground(f: &FrameData, rect: Zone) -> u8 {
    let s = scale(f);
    let (x0, y0, _, h) = clip(f, rect);
    let mut v: Vec<u8> = Vec::new();
    for y in (y0 + 2..(y0 + h).saturating_sub(2)).step_by(2) {
        for x in (x0 + (3.0 * s) as u32..(x0 + (11.0 * s) as u32).min(f.w)).step_by(2) {
            v.push(lum(f, x, y));
        }
    }
    v.sort_unstable();
    v.get(v.len() * 95 / 100).copied().unwrap_or(0)
}

/// All but a few of `r`'s samples at most `level`.
fn dark_as(f: &FrameData, r: Zone, level: u8) -> bool {
    let (x0, y0, w, h) = clip(f, r);
    let (mut n, mut dark) = (0usize, 0usize);
    for y in (y0..y0 + h).step_by(2) {
        for x in (x0..x0 + w).step_by(2) {
            n += 1;
            dark += (lum(f, x, y) <= level) as usize;
        }
    }
    n > 0 && dark * 100 >= n * 95
}

/// Does a box go on past `rect` (a box's, its own ground at its left `ground`), under it or right of it — its own
/// ground there, and letters? Under it: its left padding on down as dark as its own (the scene's never more than a few
/// levels through it there: a dark scene's own shades, leaves at dusk, are lighter), and a line's letters; right of
/// it: the rows above its first line on as dark as its ground gets over any scene, and letters, just past it (a longer
/// line's next word a word's space past its end).
fn continues(f: &FrameData, rect: Zone, hi: u8, pitch: u32, ground: u8) -> bool {
    let s = scale(f);
    let (x0, y0, w, h) = rect;
    let (a, b) = ((3.0 * s) as u32, (11.0 * s) as u32);
    let under = dark_as(f, (x0 + a, y0 + h + 1, b - a, (16.0 * s) as u32), ground.saturating_add(GROUND_SLACK)) && lit_on_dark(f, (x0, y0 + h, w, pitch), hi, 12);
    let span = (24.0 * s) as u32;
    let right = dark_as(f, (x0 + w, y0 + 1, span, ((6.0 * s) as u32).max(2)), ALL_THERE) && lit_on_dark(f, (x0 + w, y0, span, h), hi, 6);
    under || right
}

/// A box's first line's row in `zone` (the left of it, as `find` looks).
fn first_row(f: &FrameData, zone: Zone) -> Zone {
    let s = scale(f);
    (zone.0, zone.1, ((WIDEST * 0.6 * s) as u32).min(zone.2), (PITCH * s) as u32)
}

/// Where the box's text ends on the right, from its left edge `x0` and top `y0`: on each of its `lines` (a line's
/// height, `pitch`, from under the row above it), the last column with a letter's light (or an icon's place: a
/// button's sign may be dim, or pulse) before a gap wider than a word's space (past an icon, twice that: its sign's
/// own room round it). A light in the scene past the box is its padding away at least (14 px), so not the text's.
/// None: no letters.
fn text_end(f: &FrameData, (x0, y0): (u32, u32), lines: u32, pitch: u32, to: u32, icons: &[Zone]) -> Option<u32> {
    let s = scale(f);
    let gap = (GAP * s).ceil() as u32;
    let to = to.min(f.w);
    let mut end: Option<u32> = None;
    for i in 0..lines.max(1) {
        let (ya, yb) = (y0 + i * pitch + (6.0 * s) as u32, (y0 + (i + 1) * pitch).min(f.h));
        if ya >= yb {
            break;
        }
        let icon = |x: u32| icons.iter().any(|&(ix, iy, iw, ih)| (ix..ix + iw).contains(&x) && iy < yb && iy + ih > ya);
        let mut last: Option<(u32, bool)> = None;
        for x in x0..to {
            let at_icon = icon(x);
            if at_icon || (ya..yb).any(|y| lum(f, x, y) >= LIT_LEAST) {
                last = Some((x, at_icon));
            } else if last.is_some_and(|(l, after_icon)| x - l > if after_icon { 2 * gap } else { gap }) {
                break;
            }
        }
        if let Some((l, _)) = last {
            end = Some(end.map_or(l, |e| e.max(l)));
        }
    }
    end
}

/// Is the box in `zone` all there: the rows above its first line (no letters there), over its first line's text
/// (and its first 120 px at 1080p, the box's even in the shortest), as dark as its ground gets over any scene? Fading
/// in over a light part of the scene they're lighter — a dark part beside it or not (`find` sees the box from about 70%
/// of the way in over a light scene); over a dark one `find` sees it only once its letters are nearly as light as they
/// get.
fn all_there(f: &FrameData, zone: Zone) -> bool {
    let s = scale(f);
    let (x0, y0, w, _) = clip(f, zone);
    let pitch = ((PITCH * s) as u32).max(4);
    let end = text_end(f, (x0, y0), 1, pitch, x0 + w, &[]).unwrap_or(0).max(x0 + (120.0 * s) as u32).min(x0 + w);
    let rows: Vec<u32> = (y0 + 2..(y0 + (7.0 * s).ceil() as u32).max(y0 + 3)).filter(|&y| y < f.h).collect();
    if rows.is_empty() {
        return false;
    }
    let (mut n, mut dark) = (0usize, 0usize);
    let mut v: Vec<u8> = Vec::with_capacity(rows.len());
    for x in (x0 + (4.0 * s) as u32..end).step_by(2) {
        v.clear();
        v.extend(rows.iter().map(|&y| lum(f, x, y)));
        v.sort_unstable();
        n += 1;
        dark += (v[v.len() / 2] <= ALL_THERE) as usize;
    }
    n > 0 && dark * 10 >= n * 9
}

/// The box's own part of `rect` (a box as read, its `lines` `pitch` apart, its `icons`): no further than its text's
/// end and the padding past it, nor than where its ground ends by the rows above its first line and under its last (no
/// letters there; an icon may stand out of one of them, not both). The reader's box can run on past it into the scene
/// (a shape there taken for an icon), and the scene moving there isn't the box changing.
fn own(f: &FrameData, rect: Zone, lines: u32, pitch: u32, icons: &[Zone]) -> Zone {
    let s = scale(f);
    let (x0, y0, w, h) = clip(f, rect);
    let mut right = x0 + w;
    // (a row of its padding at least, however small the picture)
    let pad = ((6.0 * s).ceil() as u32).max(2);
    if h >= 4 * pad && w >= 12 {
        let median = |x: u32, ys: std::ops::Range<u32>| {
            let mut v: Vec<u8> = ys.map(|y| lum(f, x, y)).collect();
            v.sort_unstable();
            v[v.len() / 2]
        };
        let ground_ends = |x: u32| median(x, y0 + 1..y0 + pad) > 90 && median(x, y0 + h - pad..y0 + h - 1) > 90;
        let from = x0 + (40.0 * s) as u32;
        if let Some(x) = (from..x0 + w.saturating_sub(2)).find(|&x| ground_ends(x) && ground_ends(x + 1) && ground_ends(x + 2)) {
            right = x;
        }
    }
    if let Some(e) = text_end(f, (x0, y0), lines, pitch, right, icons) {
        right = right.min(e + 1 + (PADDING_IN * s) as u32);
    }
    (x0, y0, right.saturating_sub(x0), h)
}

/// A box as read from `f`: its letters (its own part of `rect`), and whether a dark ground with letters went on past
/// it.
fn seen(f: &FrameData, rect: Zone, hb: Option<&HelpBox>, zone: Zone) -> Seen {
    let pitch = hb.map(|h| h.pitch).filter(|&p| p > 1).unwrap_or((PITCH * scale(f)) as u32).max(2);
    let icons = hb.map(|h| h.icons.as_slice()).unwrap_or(&[]);
    let rect = match hb {
        Some(h) => own(f, rect, h.rows.len().max(1) as u32, pitch, icons),
        None => rect,
    };
    let whole = reference(f, rect, icons, pitch);
    let head = reference(f, (rect.0, rect.1, rect.2, rect.3.min(pitch)), icons, pitch);
    let ground = left_ground(f, rect);
    let past = hb.is_none() || continues(f, whole.letters.rect, whole.hi, pitch, ground);
    Seen { whole, head, pitch, past, ground, hb: hb.cloned(), zone }
}

/// The zone cut to the box's own rows: down from its top while a line's row is the box's dark ground (as `find` tells
/// its first; its ground stays dark over any scene) and, the box all there, its left padding as dark as in its first
/// line's row (a dark scene under it is lighter there: night, dusk) or letters where a line starts; then the room under
/// its text. The scene under it isn't read (where it's as dark as the box's own ground, it is, as before). With the
/// fixes off: the zone as it is.
pub fn tight(f: &FrameData, zone: Zone) -> Zone {
    if !on() {
        return zone;
    }
    contain::run(Part::Help, || zone, || {
        let s = scale(f);
        let pitch = ((PITCH * s) as u32).max(4);
        let (x0, y0, w, h) = clip(f, zone);
        let dark_row = |top: u32| {
            let mut ground: Vec<u8> = Vec::new();
            for y in (top + 2..(top + pitch).min(y0 + h)).step_by(2) {
                for x in (x0 + 2..x0 + w * 6 / 10).step_by(3) {
                    ground.push(lum(f, x, y));
                }
            }
            ground.sort_unstable();
            !ground.is_empty() && ground[ground.len() / 2] <= 90
        };
        // (its own ground at its left, in its first line's row; a row's lower half there — under its last line the
        // scene's, the room under its text being above it; and a line's first letters)
        let own = left_ground(f, (x0, y0, w, pitch.min(h)));
        let (a, b) = ((3.0 * s) as u32, ((11.0 * s) as u32).max((3.0 * s) as u32 + 2));
        let (start, end) = ((14.0 * s) as u32, (60.0 * s) as u32);
        let below = (6.0 * s) as u32;
        let its_row = |top: u32| {
            own > BOX_IN
                || dark_as(f, (x0 + a, top + pitch / 2, b - a, pitch - pitch / 2), own.saturating_add(GROUND_SLACK))
                || lit_in(f, (x0 + start, top + below, end - start, pitch.saturating_sub(below)), FEW)
        };
        let mut rows = 1;
        while (rows + 1) * pitch <= h {
            if !dark_row(y0 + rows * pitch) || !its_row(y0 + rows * pitch) {
                let cut = rows * pitch + (UNDER * s) as u32 + (6.0 * s) as u32;
                return (x0, y0, w, cut.min(h));
            }
            rows += 1;
        }
        (x0, y0, w, h)
    })
}

/// How long the box's translation stays up after the box was last seen: the original's 400 ms; on Xbox the next pass
/// (its letters tell a frame `find` missed it in, so it's gone when they are).
pub fn grace() -> Duration {
    if on() {
        GRACE
    } else {
        ORIGINAL_GRACE
    }
}

fn tell(st: &mut State, what: &'static str, en: Option<&str>, more: serde_json::Value) {
    if st.told == what && what != "read" {
        return;
    }
    st.told = what;
    if linelog::on() {
        linelog::emit("help_box", json!({ "what": what, "en": en.map(linelog::excerpt), "more": more }));
    }
}

/// Each pass with the help box's switch on and no page up: what's known of the box on `f` (`found`: the original's
/// `find`).
pub fn look(f: &FrameData, found: Option<Zone>) -> Look {
    if !on() {
        return Look::Original;
    }
    contain::run(Part::Help, || Look::Original, || with(|st| look_in(st, f, found)))
}

/// The help box all there at the top left of `f`: `find` sees a box, and its left padding is its own ground — 98%
/// opaque, black (`BOX_IN`). For the Xbox layer's map index (gta6.fork.js): where the box's padding is, the index has
/// its column of filters, dark blue with icons (71 there on the player's frame of an index, 120 to 125 on the original's
/// frames of the map), never this dark. Dark leaves with the sky between them pass the index's pixel checks, and its title is then read to make sure
/// — about a second on a slower computer, the help box's translation waiting behind it. Nothing while the fixes are
/// off; nothing kept.
pub fn box_up(f: &FrameData) -> bool {
    on() && contain::run(Part::Help, || false, || find_any(f).is_some_and(|z| left_ground(f, first_row(f, z)) <= BOX_IN))
}

/// The help box where `find` (helpbox.rs) misses it for its letters' light alone — dimmer than its 190 (the stream's
/// white dimmed: a weak picture, 720p): `find`'s own look otherwise (its grid over the box's first row, its ground
/// dark, 12 letters at least), a letter as light as 150 and `DIM_OVER` over the ground, and the box's left padding its
/// own ground — dark, even and grey (`PAD_MOST`, `GROUND_SLACK`, `PAD_GREY`). `find`'s zone, or None; None while the
/// fixes are off (the original's way). For the help step (engine.rs), after `find`.
pub fn find_dim(f: &FrameData) -> Option<Zone> {
    if !on() {
        return None;
    }
    contain::run(Part::Help, || None, || dim_box(f))
}

/// `find`, or a box it misses for its letters' light alone (`find_dim`): each look for the box here.
fn find_any(f: &FrameData) -> Option<Zone> {
    crate::helpbox::find(&f.rgba, f.w, f.h).or_else(|| dim_box(f))
}

fn dim_box(f: &FrameData) -> Option<Zone> {
    // (`find`'s grid, as it looks: its left, its top, its widest, the first line's height)
    let s = scale(f);
    let (x0, y0) = ((32.0 * s) as u32, (288.0 * s) as u32);
    let (w, h) = ((WIDEST * s) as u32, (f.h as f64 * 0.045) as u32);
    if x0 + w >= f.w || y0 + h >= f.h {
        return None;
    }
    let mut ground: Vec<u8> = Vec::new();
    for y in (y0 + 2..y0 + h).step_by(2) {
        for x in (x0 + 2..x0 + (w * 6 / 10)).step_by(3) {
            ground.push(lum(f, x, y));
        }
    }
    ground.sort_unstable();
    let mid = *ground.get(ground.len() / 2)?;
    if mid > 90 {
        return None;
    }
    let light = mid.saturating_add(DIM_OVER).clamp(LIT_LEAST, LIT_MOST);
    if ground.iter().filter(|&&l| l >= light).count() < 12 {
        return None;
    }
    // (its left padding, in its first line's row, as `left_ground` looks: its lightness and its colour)
    let (mut v, mut tint): (Vec<u8>, Vec<u8>) = (Vec::new(), Vec::new());
    for y in (y0 + 2..(y0 + (PITCH * s) as u32).saturating_sub(2)).step_by(2) {
        for x in (x0 + (3.0 * s) as u32..(x0 + (11.0 * s) as u32).min(f.w)).step_by(2) {
            let i = ((y * f.w + x) * 4) as usize;
            let (r, g, b) = (f.rgba[i], f.rgba[i + 1], f.rgba[i + 2]);
            v.push(lum(f, x, y));
            tint.push(r.max(g).max(b) - r.min(g).min(b));
        }
    }
    if v.is_empty() {
        return None;
    }
    v.sort_unstable();
    tint.sort_unstable();
    let at = |s: &[u8], p: usize| s[(s.len() * p / 100).min(s.len() - 1)];
    let (dark, light, grey) = (at(&v, 5), at(&v, 95), at(&tint, 95));
    (light <= PAD_MOST && light - dark <= GROUND_SLACK && grey <= PAD_GREY).then_some((x0, y0, w, (f.h as f64 * 0.3) as u32))
}

/// Waiting at most this long for the capture's next frame (`fresh`).
const NEXT_FRAME: Duration = Duration::from_millis(120);
/// At most one wait for a new box's letters in this long (`fresh`): a scene changing under `find` doesn't hold the
/// reading up again and again.
const SETTLE_EVERY: Duration = Duration::from_secs(3);

/// The frame the help step looks at (engine.rs): the latest the capture took (`watch`), not the pass's — a pass can
/// take a second or more on a slower computer, its frame as old. And a new box to read whose letters aren't settled —
/// its first row's lit cells not as many as on the frame taken before, within a quarter: fading in, or in the place of
/// a scene `find` took for a box (dark leaves with the sky between them) — read on the first frame they're settled on,
/// the capture's next frames waited for (at most `SETTLE` in all, once in `SETTLE_EVERY`), not on a frame it comes out
/// garbled from, read again only a pass later. The pass's frame while the fixes are off, or no newer one of its size.
pub fn fresh(f: &Arc<FrameData>) -> Arc<FrameData> {
    if !on() {
        return f.clone();
    }
    contain::run(Part::Help, || f.clone(), || settle(f))
}

fn settle(f: &Arc<FrameData>) -> Arc<FrameData> {
    let size = (f.w, f.h);
    let (latest, before) = watching(true, |w| (w.latest.clone(), w.before.clone())).unwrap_or((None, None));
    let mut cur = latest.filter(|l| l.seq > f.seq && (l.w, l.h) == size).unwrap_or_else(|| f.clone());
    let Some(z) = find_any(&cur) else {
        return cur;
    };
    let row = first_row(&cur, z);
    let mut now = lit(&letters(&cur, row));
    let then = before.filter(|b| b.seq < cur.seq && (b.w, b.h) == size).map(|b| lit(&letters(&b, row)));
    if then.is_none_or(|t| alike_lit(t, now)) || !with(|st| st.settled.is_none_or(|t| t.elapsed() >= SETTLE_EVERY) && new_box(st, &cur, z)) {
        return cur;
    }
    let start = Instant::now();
    with(|st| st.settled = Some(start));
    let mut frames = 0;
    while start.elapsed() < SETTLE {
        let Some(next) = next_frame(&cur, NEXT_FRAME.min(SETTLE.saturating_sub(start.elapsed()))) else {
            break;
        };
        if (next.w, next.h) != size {
            break;
        }
        let was = now;
        now = lit(&letters(&next, row));
        cur = next;
        frames += 1;
        if alike_lit(was, now) || find_any(&cur).is_none() {
            break;
        }
    }
    if linelog::on() {
        linelog::emit("help_box", json!({ "what": "settled", "en": null, "more": { "waited_ms": start.elapsed().as_millis() as u64, "frames": frames, "lit": now } }));
    }
    cur
}

/// The cells of `l` as light as a letter's.
fn lit(l: &Letters) -> usize {
    l.cells.iter().filter(|&&c| c >= LIT_LEAST).count()
}

/// Two frames' lit cells in a box's first row the same within a quarter of the more (`FLIPS` at least: the stream's
/// noise, a scene moving a little under a look-alike).
fn alike_lit(a: usize, b: usize) -> bool {
    a.abs_diff(b) < FLIPS.max(a.max(b) / 4)
}

/// Would `look_in` read a box at `z` on `f`: not the box up still there (and not grown), nor one read before seen again.
fn new_box(st: &State, f: &FrameData, z: Zone) -> bool {
    if let Some(up) = &st.up {
        let kept = still(&up.whole, &letters(f, up.whole.letters.rect));
        if kept && (up.past || !continues(f, up.whole.letters.rect, up.whole.hi, up.pitch, up.ground)) {
            return false;
        }
    }
    !st.kept.iter().any(|k| {
        k.zone == z
            && still(&k.head, &letters(f, k.head.letters.rect))
            && still(&k.whole, &letters(f, k.whole.letters.rect))
            && !continues(f, k.whole.letters.rect, k.whole.hi, k.pitch, k.ground)
    })
}

/// The capture's next frame after `cur` (`watch`), waited for at most `most`.
fn next_frame(cur: &Arc<FrameData>, most: Duration) -> Option<Arc<FrameData>> {
    let start = Instant::now();
    loop {
        if let Some(l) = watching(true, |w| w.latest.clone()).flatten().filter(|l| l.seq > cur.seq) {
            return Some(l);
        }
        if start.elapsed() >= most {
            return None;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
}

fn look_in(st: &mut State, f: &FrameData, found: Option<Zone>) -> Look {
    // the box up, its letters where they were (`find` may have missed it on this frame), and it hasn't grown
    if let Some(up) = st.up.take() {
        let kept = still(&up.whole, &letters(f, up.whole.letters.rect)) && (up.hb.is_some() || found.is_some());
        let grown = kept && !up.past && continues(f, up.whole.letters.rect, up.whole.hi, up.pitch, up.ground);
        if kept && !grown {
            tell(st, "up", up.en(), json!(null));
            let l = Look::Known(up.hb.clone(), found.unwrap_or(up.zone));
            st.up = Some(up);
            return l;
        }
        if up.hb.is_some() {
            tell(st, if grown { "grown" } else { "gone" }, up.en(), json!({ "found": found.is_some() }));
        }
    }
    let Some(z) = found else {
        st.waiting = None;
        if st.told != "gone" {
            tell(st, "none", None, json!(null));
        }
        return Look::Nothing;
    };
    // a box read before, seen again: its first line's letters, all its letters, and it ends where it ended
    let known = st.kept.iter().position(|k| {
        k.zone == z
            && still(&k.head, &letters(f, k.head.letters.rect))
            && still(&k.whole, &letters(f, k.whole.letters.rect))
            && !continues(f, k.whole.letters.rect, k.whole.hi, k.pitch, k.ground)
    });
    if let Some(i) = known {
        let k = st.kept.remove(i);
        st.kept.insert(0, k.clone());
        st.waiting = None;
        tell(st, "known", k.en(), json!(null));
        let l = Look::Known(k.hb.clone(), z);
        st.up = Some(k);
        return l;
    }
    // a new box: read once it's all there (not while it fades in over a light scene), or after SETTLE
    if all_there(f, z) || st.waiting.as_ref().is_some_and(|w| w.since.elapsed() >= SETTLE) {
        let waited = st.waiting.take().map(|w| w.since.elapsed().as_millis() as u64).unwrap_or(0);
        tell(st, "read", None, json!({ "waited_ms": waited }));
        return Look::Read(z);
    }
    let since = st.waiting.as_ref().map(|w| w.since).unwrap_or_else(Instant::now);
    st.waiting = Some(Waiting { since });
    tell(st, "wait", None, json!(null));
    Look::Wait
}

/// A box's translation as the TV is given it (the original's `v`), and the box it's for (its letters as read).
#[derive(Debug)]
struct Shown {
    seen: Seen,
    v: serde_json::Value,
}

/// What the TV is given of the help box, decided on each frame the capture takes (`watch`), not only on the reading's
/// pass.
#[derive(Default)]
struct Watch {
    /// the reading's help step ran on its last pass (not: a page up, the help area off — the original's way then)
    live: bool,
    /// the box the reading's last pass gave a translation for
    proposed: Option<Arc<Shown>>,
    /// what the TV is given now
    shown: Option<Arc<Shown>>,
    /// the latest frame taken, and the latest decided on
    latest: Option<Arc<FrameData>>,
    /// the frame taken before the latest (`fresh`: a new box's letters still lighting up)
    before: Option<Arc<FrameData>>,
    seq: u64,
    /// boxes given a translation before, the latest first
    known: Vec<Arc<Shown>>,
}

// (the app's one: the capture's thread, the reading's, the TV's requests; in tests each test's thread its own)
#[cfg(not(test))]
static WATCH: std::sync::Mutex<Option<Watch>> = std::sync::Mutex::new(None);
#[cfg(test)]
thread_local! {
    static WATCH: std::cell::RefCell<Option<Watch>> = const { std::cell::RefCell::new(None) };
}

/// `work` on the watch; `wait`: false on the capture's thread — a frame passed by rather than the capture held up while
/// another thread has it (the next frame decides).
fn watching<T>(wait: bool, work: impl FnOnce(&mut Watch) -> T) -> Option<T> {
    #[cfg(not(test))]
    {
        let mut g = if wait {
            WATCH.lock().unwrap_or_else(|e| e.into_inner())
        } else {
            match WATCH.try_lock() {
                Ok(g) => g,
                Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
                Err(std::sync::TryLockError::WouldBlock) => return None,
            }
        };
        Some(work(g.get_or_insert_with(Watch::default)))
    }
    #[cfg(test)]
    {
        let _ = wait;
        WATCH.with(|s| Some(work(s.borrow_mut().get_or_insert_with(Watch::default))))
    }
}

/// The box `s` on `f`: its letters where they were when read.
fn there(f: &FrameData, s: &Seen) -> bool {
    still(&s.whole, &letters(f, s.whole.letters.rect))
}

/// What the TV is given on `f` (the latest frame): the box the reading's last pass gave a translation for, while its
/// letters are there; else the one given now, while they are (a pass that read nothing new, its frame older); else a
/// box given a translation before whose letters are there again (as the pass knows it again: `find` sees a box, its
/// first line's letters, all its letters, and it ends where it ended); else nothing.
fn decide(w: &mut Watch, f: &FrameData) {
    let mut next = w.proposed.clone().filter(|p| there(f, &p.seen));
    if next.is_none() {
        next = w.shown.clone().filter(|s| there(f, &s.seen));
    }
    // (`find` only on a picture it can look in: the original's fails on a small one)
    if next.is_none() && !w.known.is_empty() && f.h >= 360 {
        if let Some(z) = find_any(f) {
            next = w
                .known
                .iter()
                .find(|k| {
                    k.seen.zone == z
                        && still(&k.seen.head, &letters(f, k.seen.head.letters.rect))
                        && there(f, &k.seen)
                        && !continues(f, k.seen.whole.letters.rect, k.seen.whole.hi, k.seen.pitch, k.seen.ground)
                })
                .cloned();
        }
    }
    w.seq = f.seq;
    let other = match (&next, &w.shown) {
        (Some(a), Some(b)) => !alike(&a.seen, &b.seen),
        (None, None) => false,
        _ => true,
    };
    if other && linelog::on() {
        let en = next.as_ref().and_then(|n| n.seen.en()).map(linelog::excerpt);
        linelog::emit("help_tv", json!({ "what": if next.is_some() { "on" } else { "off" }, "en": en, "seq": f.seq }));
    }
    w.shown = next;
}

/// The same box: the same reading, in the same place.
fn alike(a: &Seen, b: &Seen) -> bool {
    a.en() == b.en() && a.whole.letters.rect == b.whole.letters.rect
}

/// The box `seen` given the translation `v` by the reading: kept with the boxes given one before (the latest first;
/// one for each box — its translation drawn again, its icons' pictures new, the latest).
fn remember(w: &mut Watch, seen: Seen, v: &serde_json::Value) -> Arc<Shown> {
    let p = match w.known.iter().position(|k| alike(&k.seen, &seen)) {
        Some(i) if w.known[i].v == *v => w.known.remove(i),
        Some(i) => {
            w.known.remove(i);
            Arc::new(Shown { seen, v: v.clone() })
        }
        None => Arc::new(Shown { seen, v: v.clone() }),
    };
    w.known.insert(0, p.clone());
    w.known.truncate(REMEMBERED);
    p
}

/// Each frame the capture takes (its thread; the replay's): the box's translation on the TV decided on it — off on the
/// first frame the box's letters aren't there, a box given a translation before on the first frame they're there
/// again. While the reading's help step runs (`shown`), and only then; a frame passed by, not waited for, while
/// another thread decides.
pub fn watch(f: &Arc<FrameData>) {
    if !on() {
        return;
    }
    contain::run(Part::Help, || (), || {
        let _ = watching(false, |w| {
            if w.latest.as_ref().is_none_or(|l| l.seq != f.seq) {
                w.before = w.latest.replace(f.clone());
            }
            // (each frame once: the reading's pass may have decided on it already)
            if w.live && f.seq != w.seq {
                decide(w, f);
            }
        });
    })
}

/// Each pass of the reading's help step (the original's `v`: the translation it has for the box on `f`, None: none):
/// the box it's for proposed to the TV, and decided on now, on the latest frame — the pass's, or a newer one the
/// capture took meanwhile.
pub fn shown(f: &Arc<FrameData>, v: Option<&serde_json::Value>) {
    if !on() {
        return;
    }
    contain::run(Part::Help, || (), || {
        // (the box `v` is for: the one read, or known, on this pass)
        let seen = v.and_then(|_| with(|st| st.up.clone().filter(|u| u.hb.is_some())));
        let _ = watching(true, |w| {
            w.proposed = match (v, seen) {
                (Some(v), Some(seen)) => Some(remember(w, seen, v)),
                _ => None,
            };
            w.live = true;
            let latest = w.latest.clone().filter(|l| l.seq > f.seq).unwrap_or_else(|| f.clone());
            decide(w, &latest);
        });
    })
}

/// The reading's help step not run this pass (a page up, the help area off, no frame): the original's way — its
/// translation taken off by the original, as it was.
pub fn off() {
    let _ = watching(true, |w| {
        if w.live || w.shown.is_some() {
            w.live = false;
            w.proposed = None;
            w.shown = None;
        }
    });
}

/// The TV's state (`live::overlay_state`): while the reading's help step runs on an Xbox, the help box's translation as
/// decided on the latest frame (`watch`), not as the reading's last pass left it.
pub fn into_state(state: &mut serde_json::Value) {
    if !on() {
        return;
    }
    contain::run(Part::Help, || (), || {
        let _ = watching(true, |w| {
            if w.live {
                state["help"] = w.shown.as_ref().map(|s| s.v.clone()).unwrap_or(serde_json::Value::Null);
            }
        });
    })
}

/// The box just read from `f` in `zone` (the original's read; None: not a box): its letters remembered with it.
pub fn read(f: &FrameData, zone: Zone, hb: Option<&HelpBox>) {
    if !on() {
        return;
    }
    contain::run(Part::Help, || (), || {
        with(|st| {
            let s = seen(f, hb.map(|h| h.rect).unwrap_or_else(|| first_row(f, zone)), hb, zone);
            if let Some(h) = hb {
                st.kept.retain(|k| k.hb.as_ref().is_none_or(|kh| kh.en != h.en || kh.rect != h.rect));
                st.kept.insert(0, s.clone());
                st.kept.truncate(REMEMBERED);
            }
            st.up = Some(s);
            st.waiting = None;
            if linelog::on() {
                linelog::emit("help_box", json!({ "what": if hb.is_some() { "read_box" } else { "read_none" }, "en": hb.map(|h| linelog::excerpt(&h.en)), "rows": zone.3 }));
            }
        })
    })
}

// ------------------------------------------------- 12-12: a word's own letters taken for an icon in it (C3)

/// What one read of the box saw of its icons (`reading`, the help step's thread, while `helpbox::read` runs): the
/// frame, the reader's words line by line, and each shape the original took for an icon.
struct Reading {
    f: Arc<FrameData>,
    words: Vec<(String, Zone)>,
    icons: Vec<Candidate>,
}

/// A shape `helpbox::read` took for an icon: where, which of its tests it passed (solid, coloured, a tall side, where
/// the reader read no word, dim colour, grey), and what this copy made of it — inside a word: the word, the Xbox
/// button found there, whether the word has room for it, kept or not.
struct Candidate {
    rect: Zone,
    why: [bool; 6],
    fill: f64,
    word: Option<String>,
    button: Option<&'static str>,
    room: Option<bool>,
    outside: Option<u32>,
    kept: bool,
}

thread_local! {
    static READING: std::cell::RefCell<Option<Reading>> = const { std::cell::RefCell::new(None) };
}

/// Each box's picture logged once (its words with it), at most this many a session: the log stays light.
const CROPS: usize = 40;

/// The original's read of the box in `f` (`read`): its icons as this copy has them (`icons_in_words`), and what it saw
/// of them logged — the reader's words and their boxes, each shape taken for an icon and why, and the box's picture
/// (once a box) — whenever one was.
pub fn reading(f: &Arc<FrameData>, read: impl FnOnce() -> Option<HelpBox>) -> Option<HelpBox> {
    READING.with(|r| *r.borrow_mut() = Some(Reading { f: f.clone(), words: Vec::new(), icons: Vec::new() }));
    let hb = read();
    let seen = READING.with(|r| r.borrow_mut().take());
    if let Some(s) = seen.filter(|s| !s.icons.is_empty() && linelog::on()) {
        contain::run(Part::Help, || (), || log_icons(&s, hb.as_ref()));
    }
    hb
}

/// A shape `helpbox::read` took for an icon, and why (evidence only).
pub fn why(rect: Zone, why: [bool; 6], fill: f64) {
    READING.with(|r| {
        if let Some(s) = r.borrow_mut().as_mut() {
            s.icons.push(Candidate { rect, why, fill, word: None, button: None, room: None, outside: None, kept: true });
        }
    });
}

/// The icons `helpbox::read` found on the line at `t` whose words are `words` (frame pixels), before it splits a word
/// one is in ("Crouchand": the reader ran a word across an icon). On Xbox the stream's letters are soft and run into
/// each other, and a line with no letter below it has its height from its capitals' top to its foot: a word's own
/// letters there — "th|is", "veh|icle", "h|ere", "M|oses", seen in the player's 12-12 session — make a shape a line
/// high, with a letter's stem down all of it (the original's "a button's solid side"), and are taken for an icon. The
/// box then had an icon's slot in its words and no translation. So here a shape inside a word the reader read whole
/// (two letters or more, the shape not most of it) is an icon only if it is an Xbox button's (`xbox_icons::at`, the
/// game's way of drawing them: a light shape closed in by a black outline) or the word is wider than its letters by
/// most of the shape (an icon the reader ran its word across). The rest as the original has them: a shape between
/// words, or a word the shape is most of.
pub fn icons_in_words(icons: &mut Vec<Zone>, t: u32, words: &[crate::ocr::Word]) {
    let dropped = READING.with(|cell| {
        let mut cell = cell.borrow_mut();
        let Some(s) = cell.as_mut() else { return Vec::new() };
        s.words.extend(words.iter().map(|w| (w.text.clone(), w.rect)));
        if !on() {
            return Vec::new();
        }
        contain::run(Part::Help, Vec::new, || in_words(s, icons, t, words))
    });
    if !dropped.is_empty() {
        icons.retain(|r| !dropped.contains(r));
    }
}

/// The icons `helpbox::read` kept, its lines read (`lines`, frame pixels): on Xbox, a shape that starts past the box's
/// end is the scene's, not an icon. The game draws the box round its text, 14 px past its longest line (1080p), its
/// ground 81–98% opaque: nothing of the scene through it is light enough for a shape — but the original reads on to a
/// line's pitch past the text where it found no edge of the box, and the stream's soft edge, over a scene about as dark
/// as the box, shows none: shapes of the scene there were taken for icons (the player's "stamina ⟦1⟧", "oses ⟦6⟧ ⟦7⟧";
/// the help replay's "map ⟦1⟧" and "destination. ⟦2⟧" over a dark red wall, "stamina. ⟦4⟧ ⟦5⟧" over trees). The box's
/// text ends at its lines' last words (two letters or more, on lines of four letters or more: not the scene's specks the
/// reader read); then each shape from left to right: one starting further past it than a word's space and a little (11
/// px) is outside the box unless it is an Xbox button's — one inside takes the box's end on past it (two icons ending a
/// line).
pub fn icons_past_box(icons: &mut Vec<Zone>, lines: &[Vec<crate::ocr::Word>]) {
    let dropped = READING.with(|cell| {
        let mut cell = cell.borrow_mut();
        let Some(s) = cell.as_mut() else { return Vec::new() };
        if !on() || icons.is_empty() {
            return Vec::new();
        }
        contain::run(Part::Help, Vec::new, || past_box(s, icons, lines))
    });
    if !dropped.is_empty() {
        icons.retain(|r| !dropped.contains(r));
    }
}

/// The icons past the box's end (see `icons_past_box`), each noted in `s`.
fn past_box(s: &mut Reading, icons: &[Zone], lines: &[Vec<crate::ocr::Word>]) -> Vec<Zone> {
    let letters = |t: &str| t.chars().filter(|c| c.is_alphanumeric()).count();
    let text = lines.iter().filter(|l| l.iter().map(|w| letters(&w.text)).sum::<usize>() >= 4).flatten().filter(|w| letters(&w.text) >= 2);
    let Some(mut end) = text.map(|w| w.rect.0 + w.rect.2).max() else { return Vec::new() };
    let pad = (PADDING_IN * scale(&s.f)).round() as u32;
    let mut order = icons.to_vec();
    order.sort_by_key(|r| r.0);
    let mut dropped = Vec::new();
    for r in order {
        if r.0 < end + pad {
            end = end.max(r.0 + r.2);
            continue;
        }
        let button = super::xbox_icons::at(&s.f, r).filter(|i| i.kind.button()).map(|i| i.kind.name());
        if let Some(c) = s.icons.iter_mut().find(|c| c.rect == r) {
            (c.button, c.outside, c.kept) = (button, Some(end + pad), button.is_some());
        }
        match button {
            Some(_) => end = end.max(r.0 + r.2),
            None => dropped.push(r),
        }
    }
    dropped
}

/// A word's letters, as wide as letters go (a mark half a letter).
fn letters_in(text: &str) -> f64 {
    text.chars().map(|c| if c.is_alphanumeric() { 1.0 } else if c.is_whitespace() { 0.0 } else { 0.5 }).sum()
}

/// The icons of the line at `t` this copy doesn't take (see `icons_in_words`), each noted in `s`.
fn in_words(s: &mut Reading, icons: &[Zone], t: u32, words: &[crate::ocr::Word]) -> Vec<Zone> {
    let mid = |r: &Zone| r.0 + r.2 / 2;
    let holds = |w: &crate::ocr::Word, r: &Zone| mid(r) > w.rect.0 && mid(r) < w.rect.0 + w.rect.2;
    let line: Vec<&Zone> = icons.iter().filter(|r| r.1 == t).collect();
    // (a letter's width on this line: its words with no shape in them; too few letters for it, none)
    let plain: Vec<&crate::ocr::Word> = words.iter().filter(|w| !line.iter().any(|r| holds(w, r))).collect();
    let (wide, n) = plain.iter().fold((0.0, 0.0), |(a, b), w| (a + w.rect.2 as f64, b + letters_in(&w.text)));
    let per_letter = (n >= 8.0).then(|| wide / n);
    let mut dropped = Vec::new();
    for r in line {
        let Some(wd) = words.iter().find(|w| holds(w, r)) else { continue };
        let letters = wd.text.chars().filter(|c| c.is_alphanumeric()).count();
        // (the original's: a word the shape is most of, or a letter, is the reader's sign for an icon — it goes)
        if r.2 * 10 >= wd.rect.2 * 6 || letters <= 1 {
            continue;
        }
        let button = super::xbox_icons::at(&s.f, *r).filter(|i| i.kind.button()).map(|i| i.kind.name());
        let room = per_letter.is_some_and(|p| wd.rect.2 as f64 - letters_in(&wd.text) * p >= 0.8 * r.2 as f64);
        let kept = button.is_some() || room;
        if let Some(c) = s.icons.iter_mut().find(|c| c.rect == *r) {
            (c.word, c.button, c.room, c.kept) = (Some(wd.text.clone()), button, Some(room), kept);
        }
        if !kept {
            dropped.push(*r);
        }
    }
    dropped
}

/// The `help_icons` event: the box's English as read, the reader's words and their boxes, each shape taken for an
/// icon (why, and what this copy made of it), and — the first time this English is read, `CROPS` a session at most —
/// the box's picture (a PNG, frame pixels at `crop`'s place): what to look at when an icon's slot is where none is.
fn log_icons(s: &Reading, hb: Option<&HelpBox>) {
    static LOGGED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    let words: Vec<serde_json::Value> = s.words.iter().map(|(t, r)| json!([linelog::excerpt(t), [r.0, r.1, r.2, r.3]])).collect();
    let icons: Vec<serde_json::Value> = s
        .icons
        .iter()
        .map(|c| {
            let why: Vec<&str> = ["solid", "colour", "tall", "loose", "dim", "grey"].iter().zip(c.why).filter(|(_, on)| *on).map(|(n, _)| *n).collect();
            json!({ "rect": [c.rect.0, c.rect.1, c.rect.2, c.rect.3], "why": why, "fill": (c.fill * 100.0).round() / 100.0, "word": c.word, "button": c.button, "room": c.room, "outside": c.outside, "kept": c.kept })
        })
        .collect();
    let en = hb.map(|h| h.en.clone()).unwrap_or_default();
    let key = s.words.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>().join(" ");
    let first = {
        let mut logged = LOGGED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let first = logged.len() < CROPS && !logged.contains(&key);
        if first {
            logged.push(key);
        }
        first
    };
    // (the words' and shapes' place, a little round it)
    let all = s.words.iter().map(|(_, r)| *r).chain(s.icons.iter().map(|c| c.rect));
    let (x0, y0, x1, y1) = all.fold((u32::MAX, u32::MAX, 0, 0), |(a, b, c, d), r| (a.min(r.0), b.min(r.1), c.max(r.0 + r.2), d.max(r.1 + r.3)));
    let pad = (8.0 * scale(&s.f)).round() as u32;
    let crop = (x0.saturating_sub(pad), y0.saturating_sub(pad), (x1 + pad).min(s.f.w).saturating_sub(x0.saturating_sub(pad)), (y1 + pad).min(s.f.h).saturating_sub(y0.saturating_sub(pad)));
    let png = (first && x1 > x0 && y1 > y0)
        .then(|| crate::phone::part_png(&s.f.rgba, s.f.w, s.f.h, crop, (0, 0, crop.2, crop.3), crop.3))
        .flatten()
        .map(|p| {
            use base64::Engine as _;
            format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(p))
        });
    linelog::emit(
        "help_icons",
        json!({ "en": linelog::excerpt(&en), "seq": s.f.seq, "frame": [s.f.w, s.f.h], "words": words, "icons": icons, "crop": [crop.0, crop.1, crop.2, crop.3], "png": png }),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reset() {
        STATE.with(|s| *s.borrow_mut() = None);
        WATCH.with(|s| *s.borrow_mut() = None);
    }

    /// The scene: a level, rising by `ramp` a row (mod 60), its texture shifted by `shift` (the camera moving).
    fn scene(ground: u8, ramp: u32, shift: u32) -> FrameData {
        let (w, h) = (1920u32, 1080u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let v = ground.saturating_add((((y + shift) * ramp + (x + shift) % 7 * ramp) % 60) as u8);
                let i = ((y * w + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        FrameData { w, h, rgba, seq: 1 }
    }

    /// The game's box over `f` where the game puts it: its ground as `renderHelp` draws it (fitted on the game's
    /// frames: 98% to 81% opaque, left to right), `rows` lines of strokes at `words` (a stroke's left edge from the
    /// text's start, 3 px wide, 18 tall), its letters `ink` light; at `fade` (0–1) of the way in. And an icon (a lit
    /// square) at the first line's start when `icon` is Some (its light).
    fn boxed(mut f: FrameData, words: &[u32], rows: u32, ink: u8, width: u32, fade: f64, icon: Option<u8>) -> FrameData {
        let (bx, by, bh) = (32u32, 288u32, rows * 33 + 20);
        let w = f.w;
        // (the pixel at x, y on its way from what it was to what `to` makes of it)
        let mut put = |x: u32, y: u32, to: &dyn Fn(f64) -> f64| {
            let i = ((y * w + x) * 4) as usize;
            let old = f.rgba[i] as f64;
            let n = (old + (to(old) - old) * fade).round().clamp(0.0, 255.0) as u8;
            f.rgba[i..i + 3].copy_from_slice(&[n, n, n]);
        };
        for y in by..by + bh {
            for x in bx..bx + width {
                let t = (x - bx) as f64 / width as f64;
                let (a, c) = (0.98 - 0.17 * t, 3.0 + 23.0 * t);
                put(x, y, &|under| c * a + under * (1.0 - a));
            }
        }
        let start = if icon.is_some() { 40 } else { 0 };
        for r in 0..rows {
            for &at in words {
                for y in by + 9 + r * 33..by + 27 + r * 33 {
                    for x in bx + 14 + start + at..(bx + 14 + start + at + 3).min(bx + width - 10) {
                        put(x, y, &|_| ink as f64);
                    }
                }
            }
        }
        if let Some(l) = icon {
            for y in by + 7..by + 29 {
                for x in bx + 14..bx + 36 {
                    put(x, y, &|_| l as f64);
                }
            }
        }
        f
    }

    fn the_box(en: &str, rows: u32, width: u32, icon: bool) -> HelpBox {
        let icons = if icon { vec![(46, 295, 22, 22)] } else { Vec::new() };
        HelpBox { rect: (32, 288, width, rows * 33 + 20), en: en.into(), rows: (0..rows).map(|_| en.into()).collect(), icons, fg: [205, 205, 205], pitch: 33 }
    }

    const ZONE: Zone = (32, 288, 445, 324);
    // (letters' strokes 2 or 3 px apart, a word's space 6 px between words, as the game writes)
    const WORDS: [u32; 36] = [
        0, 5, 10, 16, 25, 30, 36, 41, 47, 56, 61, 67, 76, 81, 86, 92, 97, 106, 111, 117, 122, 131, 137, 142, 148, 153, 162, 167, 173, 182, 187,
        193, 198, 204, 209, 215,
    ];
    const OTHER: [u32; 35] = [
        3, 8, 13, 22, 28, 33, 39, 48, 53, 59, 64, 70, 79, 84, 90, 99, 105, 110, 116, 125, 130, 136, 145, 150, 156, 161, 167, 176, 182, 187, 196,
        201, 207, 212, 218,
    ];
    // (more of a line: on past WORDS, as densely)
    const MORE: [u32; 12] = [224, 230, 236, 245, 251, 257, 266, 272, 278, 287, 293, 299];
    // (the Xbox stream's white)
    const INK: u8 = 205;

    fn known_en(l: &Look) -> Option<String> {
        match l {
            Look::Known(Some(hb), _) => Some(hb.en.clone()),
            _ => None,
        }
    }

    /// A new box looked at until it's to be read (at most 3 passes), then read as `hb`.
    fn read_in(f: &FrameData, hb: HelpBox) {
        for _ in 0..3 {
            if matches!(look(f, Some(ZONE)), Look::Read(_)) {
                read(f, ZONE, Some(&hb));
                return;
            }
        }
        panic!("not read");
    }

    /// The map's index where the help box would be: its column of filters, dark blue, with an icon (a lit square), its
    /// panel, and a row's words in it.
    fn filters() -> FrameData {
        let mut f = scene(30, 1, 0);
        let w = f.w;
        {
            let mut put = |(x0, y0, x1, y1): (u32, u32, u32, u32), c: [u8; 3]| {
                for y in y0..y1 {
                    for x in x0..x1 {
                        let i = ((y * w + x) * 4) as usize;
                        f.rgba[i..i + 3].copy_from_slice(&c);
                    }
                }
            };
            put((17, 100, 88, 520), [22, 28, 52]);
            put((115, 100, 500, 970), [22, 28, 52]);
            put((44, 292, 68, 316), [230, 230, 230]);
            for at in WORDS {
                put((150 + at, 297, 153 + at, 315), [230, 230, 230]);
            }
        }
        f
    }

    /// Pixels only: no text read.
    struct NoText;
    impl crate::ocr::TextEngine for NoText {
        fn read(&self, _: &[u8], _: u32, _: u32) -> anyhow::Result<Vec<crate::ocr::RawWord>> {
            Ok(Vec::new())
        }
    }

    #[test]
    fn fork_the_help_box_all_there_is_up_and_the_map_index_title_isnt_read_under_it() {
        xbox_pages::test_active(Some(true));
        // up: the box all there, over a dark, a mid or a light scene. Not: the scene alone, the box halfway in over a
        // light scene, the map index's column of filters in its place (`find` sees a box there)
        for ground in [20u8, 120, 190] {
            assert!(box_up(&boxed(scene(ground, 1, 0), &WORDS, 2, 205, 445, 1.0, None)), "{ground}");
            assert!(!box_up(&scene(ground, 1, 0)), "{ground}");
        }
        assert!(!box_up(&boxed(scene(190, 1, 0), &WORDS, 2, 205, 445, 0.5, None)));
        let index = filters();
        assert!(crate::helpbox::find(&index.rgba, index.w, index.h).is_some());
        assert!(!box_up(&index));
        // the Xbox layer's map index: its title isn't read under the box (none kept of it), and is as the script has it
        // otherwise (read, nothing found: a look-alike)
        let probe = r#";pages.add({ id: "t_words", present(f) {
            const page = {};
            return { ok: !!pauseWords(f, { kind: "mapindex" }, page), read: !!page.words };
        } });"#;
        let pages = crate::pagescript::Pages::load(&format!("{}\n{probe}", xbox_pages::with_layer(include_str!("../../pages/gta6.js")))).expect("loads");
        let ocr = crate::ocr::Ocr::with_engine(Box::new(NoText));
        let words = |f: &FrameData| pages.present("t_words", f, &ocr).expect("the probe");
        let up = boxed(scene(120, 1, 0), &WORDS, 2, 205, 445, 1.0, None);
        assert_eq!(words(&up), json!({ "ok": false, "read": false }));
        assert_eq!(words(&scene(120, 1, 0)), json!({ "ok": false, "read": true }));
        assert_eq!(words(&index), json!({ "ok": false, "read": true }));
        // the fixes off: the script's way
        xbox_pages::test_active(Some(false));
        assert!(!box_up(&up));
        assert_eq!(words(&up), json!({ "ok": false, "read": true }));
        xbox_pages::test_active(None);
    }

    /// A box whose letters the stream dimmed (the player's 12-18 stream: 170 to 189 at 1080p, dimmer at 720p) over a
    /// dark, a mid and a light scene: `find` misses it, `find_dim` sees it where `find` sees a box, and it's read and
    /// known by its letters as any box. Not in its place: the scene alone; dim words on the Xbox guide's slate-blue
    /// panel (its colour), on an even grey panel lighter than the box's ground (its lightness), or straight on a dark
    /// scene (uneven at the box's left); a box `find` sees (`find`'s); and nothing with the fixes off.
    #[test]
    fn fork_a_help_box_with_dim_letters_is_found_and_its_look_alikes_are_not() {
        xbox_pages::test_active(Some(true));
        let words_on = |mut f: FrameData, ink: [u8; 3]| {
            let w = f.w;
            for r in 0..2u32 {
                for &at in &WORDS {
                    for y in 288 + 9 + r * 33..288 + 27 + r * 33 {
                        for x in 32 + 14 + at..32 + 14 + at + 3 {
                            let i = ((y * w + x) * 4) as usize;
                            f.rgba[i..i + 3].copy_from_slice(&ink);
                        }
                    }
                }
            }
            f
        };
        let panel = |c: [u8; 3]| {
            let mut f = scene(120, 1, 0);
            let w = f.w;
            for y in 280..420u32 {
                for x in 20..520u32 {
                    let i = ((y * w + x) * 4) as usize;
                    f.rgba[i..i + 3].copy_from_slice(&c);
                }
            }
            words_on(f, [175, 175, 175])
        };
        for ground in [20u8, 120, 190] {
            let dim = boxed(scene(ground, 1, 0), &WORDS, 2, 175, 445, 1.0, None);
            assert!(crate::helpbox::find(&dim.rgba, dim.w, dim.h).is_none(), "{ground}: `find` sees it");
            assert_eq!(find_dim(&dim), Some(ZONE), "{ground}");
            assert!(box_up(&dim), "{ground}");
            assert!(find_dim(&scene(ground, 1, 0)).is_none(), "{ground}: the scene alone");
            let bright = boxed(scene(ground, 1, 0), &WORDS, 2, INK, 445, 1.0, None);
            assert_eq!(crate::helpbox::find(&bright.rgba, bright.w, bright.h), Some(ZONE), "{ground}");
        }
        // (read once, then known by its letters over a frame neither sees it in; off with it)
        reset();
        let dim = boxed(scene(150, 1, 0), &WORDS, 2, 175, 445, 1.0, None);
        assert!(matches!(look(&dim, find_dim(&dim)), Look::Read(_)));
        read(&dim, ZONE, Some(&the_box("Save found accessories at your wardrobe.", 2, 445, false)));
        let moved = boxed(scene(60, 3, 17), &WORDS, 2, 172, 445, 1.0, None);
        assert_eq!(known_en(&look(&moved, find_dim(&moved))).as_deref(), Some("Save found accessories at your wardrobe."));
        assert_eq!(known_en(&look(&moved, None)).as_deref(), Some("Save found accessories at your wardrobe."));
        assert!(matches!(look(&scene(150, 1, 5), None), Look::Nothing));
        // (the look-alikes: the Xbox guide's panel as it was on the player's stream, and as dark as the box; an even
        // grey; a dark scene's own shades)
        assert!(find_dim(&panel([41, 41, 55])).is_none(), "the Xbox guide's panel");
        assert!(find_dim(&panel([20, 20, 34])).is_none(), "a slate-blue panel as dark as the box");
        assert!(find_dim(&panel([45, 45, 45])).is_none(), "an even grey panel");
        assert!(find_dim(&panel([24, 24, 24])).is_some(), "(the same, as dark as the box's ground)");
        assert!(find_dim(&words_on(scene(20, 4, 0), [175, 175, 175])).is_none(), "a dark scene's shades");
        // the fixes off: the original's way
        xbox_pages::test_active(Some(false));
        assert!(find_dim(&dim).is_none());
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_the_help_box_up_is_known_by_its_letters_not_the_scene_under_it() {
        xbox_pages::test_active(Some(true));
        reset();
        let f = boxed(scene(150, 1, 0), &WORDS, 1, INK, 260, 1.0, None);
        // (new, all there: read at once)
        assert!(matches!(look(&f, Some(ZONE)), Look::Read(_)));
        read(&f, ZONE, Some(&the_box("Press A to jump.", 1, 260, false)));
        // (the scene under it and through it moving, dark or light, and the stream's noise on its letters: the same
        // box, not read again)
        for (k, g) in [20u8, 90, 160, 230, 60, 200].iter().enumerate() {
            let ink = INK - (k as u8 % 3) * 6;
            let moved = boxed(scene(*g, 3, 17 * k as u32), &WORDS, 1, ink, 260, 1.0, None);
            assert_eq!(known_en(&look(&moved, Some(ZONE))).as_deref(), Some("Press A to jump."), "scene {g}");
            // (a frame `find` missed it in: kept up)
            assert_eq!(known_en(&look(&moved, None)).as_deref(), Some("Press A to jump."), "scene {g}, not found");
        }
        // (gone, the scene grey, light or dark where it was: off)
        for g in [150u8, 230, 15] {
            let shown = boxed(scene(150, 1, 0), &WORDS, 1, INK, 260, 1.0, None);
            assert!(known_en(&look(&shown, Some(ZONE))).is_some());
            assert!(matches!(look(&scene(g, 1, 5), None), Look::Nothing), "scene {g}");
        }
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_the_help_box_fading_out_is_off_before_it_is_gone() {
        xbox_pages::test_active(Some(true));
        reset();
        let f = boxed(scene(40, 1, 0), &WORDS, 2, INK, 260, 1.0, None);
        read_in(&f, the_box("Hold B to crouch.", 2, 260, false));
        // (its letters dimming over a dark scene: the same box a quarter of the way out — the stream's light varies as
        // much — and off by 45%)
        let out = |fade: f64| boxed(scene(40, 1, 0), &WORDS, 2, INK, 260, fade, None);
        assert!(known_en(&look(&out(0.75), Some(ZONE))).is_some());
        assert!(known_en(&look(&out(0.55), Some(ZONE))).is_none());
        // (over a light scene: its ground lightening, off by half way)
        reset();
        let f = boxed(scene(220, 1, 0), &WORDS, 2, INK, 260, 1.0, None);
        read_in(&f, the_box("Hold B to crouch.", 2, 260, false));
        let out = boxed(scene(220, 1, 0), &WORDS, 2, INK, 260, 0.5, None);
        assert!(known_en(&look(&out, None)).is_none());
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_a_help_box_read_before_is_known_again_and_another_is_read() {
        xbox_pages::test_active(Some(true));
        reset();
        let f = boxed(scene(170, 1, 0), &WORDS, 2, INK, 260, 1.0, None);
        read_in(&f, the_box("Kenton has sent you a text.", 2, 260, false));
        assert!(matches!(look(&scene(170, 1, 0), None), Look::Nothing));
        // (the same box again, over another scene: its reading at once)
        let again = boxed(scene(60, 2, 31), &WORDS, 2, INK, 260, 1.0, None);
        assert_eq!(known_en(&look(&again, Some(ZONE))).as_deref(), Some("Kenton has sent you a text."));
        assert!(matches!(look(&scene(170, 1, 0), None), Look::Nothing));
        // (another box in its place: read, not taken for it)
        let other = boxed(scene(170, 1, 0), &OTHER, 2, INK, 260, 1.0, None);
        assert!(known_en(&look(&other, Some(ZONE))).is_none());
        // (a longer box with the same first lines, or a wider one: not taken for the other, over a light scene or a
        // dark one)
        for g in [200u8, 30] {
            assert!(matches!(look(&scene(170, 1, 0), None), Look::Nothing));
            let longer = boxed(scene(g, 1, 0), &WORDS, 3, INK, 260, 1.0, None);
            assert!(known_en(&look(&longer, Some(ZONE))).is_none(), "scene {g}");
            let wider = boxed(scene(g, 1, 0), &[WORDS.as_slice(), &MORE].concat(), 2, INK, 340, 1.0, None);
            assert!(matches!(look(&scene(170, 1, 0), None), Look::Nothing));
            assert!(known_en(&look(&wider, Some(ZONE))).is_none(), "scene {g}");
        }
        xbox_pages::test_active(None);
    }

    /// A scene at dusk: leaves dark but for a few levels under 50 (lighter than the box's own ground), sunlit spots in
    /// them under the box, and a porch's railing right of it (light posts on a dark ground).
    fn dusk() -> FrameData {
        let mut f = scene(30, 0, 0);
        let w = f.w;
        let mut put = |x: u32, y: u32, v: u8| {
            let i = ((y * w + x) * 4) as usize;
            f.rgba[i..i + 3].copy_from_slice(&[v, v, v]);
        };
        for y in 370..460 {
            for x in 20..480 {
                put(x, y, 30 + ((x * 7 + y * 13) % 17) as u8);
            }
        }
        for y in 380..400 {
            for x in (60..300).step_by(11) {
                put(x, y, 240);
                put(x + 1, y, 240);
            }
        }
        for y in 250..460 {
            for x in (300..480).step_by(10) {
                for d in 0..3 {
                    put(x + d, y, 220);
                }
            }
        }
        f
    }

    #[test]
    fn fork_a_help_box_read_before_is_known_again_over_a_dusk_scene_with_lights_round_it() {
        xbox_pages::test_active(Some(true));
        reset();
        let v = serde_json::json!({ "ar": "اضغط باستمرار على العصا اليسرى للركض." });
        let f = taken(boxed(scene(170, 1, 0), &WORDS, 2, INK, 260, 1.0, None), 1);
        read_in(&f, the_box("Hold the left stick to sprint.", 2, 260, false));
        shown(&f, Some(&v));
        assert!(matches!(look(&scene(170, 1, 0), None), Look::Nothing));
        watch(&taken(scene(170, 1, 0), 2));
        assert_eq!(tv(), serde_json::Value::Null);
        // (back over leaves at dusk, lights under it and a railing right of it: not taken for a longer or a wider box)
        let again = taken(boxed(dusk(), &WORDS, 2, INK, 260, 1.0, None), 3);
        watch(&again);
        assert_eq!(tv(), v);
        assert_eq!(known_en(&look(&again, found(&again))).as_deref(), Some("Hold the left stick to sprint."));
        // (and a longer box over it all the same: not)
        assert!(matches!(look(&dusk(), None), Look::Nothing));
        let longer = boxed(dusk(), &WORDS, 3, INK, 260, 1.0, None);
        assert!(known_en(&look(&longer, found(&longer))).is_none());
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_a_help_box_that_grows_while_up_is_read_again() {
        xbox_pages::test_active(Some(true));
        reset();
        let f = boxed(scene(170, 1, 0), &WORDS, 2, INK, 260, 1.0, None);
        read_in(&f, the_box("Kenton has sent you a text.", 2, 260, false));
        assert!(known_en(&look(&f, Some(ZONE))).is_some());
        let longer = boxed(scene(170, 1, 0), &WORDS, 3, INK, 260, 1.0, None);
        assert!(known_en(&look(&longer, Some(ZONE))).is_none());
        // (but a scene's lights at night under a box read so aren't it growing: not read again for them)
        reset();
        let mut night = boxed(scene(15, 0, 0), &WORDS, 2, INK, 260, 1.0, None);
        for y in 380..400 {
            for x in (60..250).step_by(9) {
                let i = ((y * night.w + x) * 4) as usize;
                night.rgba[i..i + 3].copy_from_slice(&[240, 240, 240]);
            }
        }
        read_in(&night, the_box("Kenton has sent you a text.", 2, 260, false));
        assert!(known_en(&look(&night, Some(ZONE))).is_some());
        xbox_pages::test_active(None);
    }

    /// The original's `find` on the frame, as the engine gives it.
    fn found(f: &FrameData) -> Option<Zone> {
        crate::helpbox::find(&f.rgba, f.w, f.h)
    }

    #[test]
    fn fork_a_new_help_box_is_read_once_it_is_all_there() {
        xbox_pages::test_active(Some(true));
        // (fading in over a light scene: `find` sees it from about 70% of the way in; read once it's all there, on the
        // first frame it is)
        reset();
        let light = |fade: f64| boxed(scene(215, 1, 0), &WORDS, 2, INK, 260, fade, None);
        assert!(found(&light(0.5)).is_none());
        assert!(found(&light(0.8)).is_some());
        assert!(matches!(look(&light(0.8), found(&light(0.8))), Look::Wait));
        assert!(matches!(look(&light(0.9), found(&light(0.9))), Look::Read(_)));
        // (fading in over a scene dark on the left — its first words read already — light on the right: not all there)
        reset();
        let half = |fade: f64| {
            let mut f = scene(215, 1, 0);
            for y in 0..f.h {
                for x in 0..150 {
                    let i = ((y * f.w + x) * 4) as usize;
                    f.rgba[i..i + 3].copy_from_slice(&[25, 25, 25]);
                }
            }
            boxed(f, &WORDS, 2, INK, 260, fade, None)
        };
        for k in [0.5, 0.6, 0.7] {
            assert!(matches!(look(&half(k), Some(ZONE)), Look::Wait), "{k}");
        }
        assert!(matches!(look(&half(1.0), Some(ZONE)), Look::Read(_)));
        // (over a dark scene `find` sees it only once its letters are nearly as light as they get: read then)
        reset();
        let dark = |fade: f64| boxed(scene(30, 1, 0), &WORDS, 2, INK, 260, fade, None);
        assert!(found(&dark(0.8)).is_none());
        let at = (5..=10).map(|k| k as f64 / 10.0).find(|&k| found(&dark(k)).is_some()).unwrap();
        assert!(at >= 0.9, "{at}");
        assert!(matches!(look(&dark(at), found(&dark(at))), Look::Read(_)));
        // (one read too early all the same — after SETTLE —, its letters lighting up well past what they were: read
        // again)
        reset();
        read(&dark(0.6), ZONE, Some(&the_box("Hold B to crou.", 2, 260, false)));
        assert!(known_en(&look(&dark(1.0), found(&dark(1.0)))).is_none());
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_the_help_step_looks_at_the_latest_frame_a_new_box_once_its_letters_settle() {
        xbox_pages::test_active(Some(true));
        let dark = |fade: f64, seq: u64| taken(boxed(scene(30, 1, 0), &WORDS, 2, INK, 260, fade, None), seq);
        let waited = || with(|st| st.settled.is_some());
        // (the box all there on the capture's last two frames: the latest, no wait)
        reset();
        let pass = dark(1.0, 1);
        watch(&dark(1.0, 2));
        watch(&dark(1.0, 3));
        assert_eq!(fresh(&pass).seq, 3);
        assert!(!waited());
        // (no box on the latest: the latest, no wait)
        reset();
        watch(&taken(scene(30, 1, 0), 2));
        watch(&taken(scene(30, 1, 0), 3));
        assert_eq!(fresh(&pass).seq, 3);
        assert!(!waited());
        // (a new box's letters lighting up between the last two frames: the capture's next frame waited for — none
        // comes here: NEXT_FRAME, not more —, then the latest)
        reset();
        watch(&dark(0.4, 2));
        watch(&dark(1.0, 3));
        let start = Instant::now();
        assert_eq!(fresh(&pass).seq, 3);
        let took = start.elapsed();
        assert!(waited());
        assert!(took >= NEXT_FRAME && took < SETTLE + Duration::from_secs(2), "{took:?}");
        // (again within SETTLE_EVERY: not waited for again)
        let once = with(|st| st.settled);
        assert_eq!(fresh(&pass).seq, 3);
        assert_eq!(with(|st| st.settled), once);
        // (the box up, read: known, not waited for)
        reset();
        read_in(&pass, the_box("Hold B to crouch.", 2, 260, false));
        watch(&dark(0.4, 2));
        watch(&dark(1.0, 3));
        assert_eq!(fresh(&pass).seq, 3);
        assert!(!waited());
        // (only a frame of the pass's size)
        reset();
        watch(&taken(FrameData { w: 1280, h: 720, rgba: vec![0; 1280 * 720 * 4], seq: 3 }, 3));
        assert_eq!(fresh(&pass).seq, 1);
        // (the Xbox layer off: the pass's frame, nothing kept)
        reset();
        xbox_pages::test_active(Some(false));
        watch(&dark(1.0, 3));
        assert!(Arc::ptr_eq(&fresh(&pass), &pass));
        assert!(WATCH.with(|s| s.borrow().is_none()));
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_only_the_help_box_s_own_part_is_compared() {
        xbox_pages::test_active(Some(true));
        reset();
        // (the reader's box 80 px past the game's, into a light scene with shapes that move: still the box up)
        let f = boxed(scene(170, 9, 0), &WORDS, 2, INK, 260, 1.0, None);
        read_in(&f, the_box("Kenton has sent you a text.", 2, 340, false));
        for k in 1..6 {
            let moved = boxed(scene(170, 9, 13 * k), &WORDS, 2, INK, 260, 1.0, None);
            assert_eq!(known_en(&look(&moved, found(&moved))).as_deref(), Some("Kenton has sent you a text."), "{k}");
        }
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_the_help_box_with_a_pulsing_icon_is_the_same_box() {
        xbox_pages::test_active(Some(true));
        reset();
        let f = boxed(scene(150, 1, 0), &WORDS, 1, INK, 300, 1.0, Some(230));
        read_in(&f, the_box("Press [A] to jump.", 1, 300, true));
        for l in [20u8, 120, 230, 60] {
            let pulsed = boxed(scene(150, 1, 0), &WORDS, 1, INK, 300, 1.0, Some(l));
            assert_eq!(known_en(&look(&pulsed, Some(ZONE))).as_deref(), Some("Press [A] to jump."), "icon {l}");
        }
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_the_help_box_is_read_in_its_own_rows() {
        xbox_pages::test_active(Some(true));
        reset();
        // (two rows over a light scene: those rows and the room under their letters — the second's end 60 px down)
        let (_, _, _, h) = tight(&boxed(scene(170, 1, 0), &WORDS, 2, INK, 260, 1.0, None), ZONE);
        assert!((71..=140).contains(&h), "{h}");
        // (over a dark scene too — night, dusk: lighter than the box's own ground at its left — and three rows as well)
        for g in [16, 25, 40] {
            let (_, _, _, h) = tight(&boxed(scene(g, 1, 0), &WORDS, 2, INK, 260, 1.0, None), ZONE);
            assert!((71..=110).contains(&h), "scene {g}: {h}");
            let (_, _, _, h) = tight(&boxed(scene(g, 1, 0), &WORDS, 3, INK, 260, 1.0, None), ZONE);
            assert!((104..=143).contains(&h), "scene {g}, three rows: {h}");
        }
        // (lights under it where a line would start: read on, as before)
        let mut lit = boxed(scene(25, 1, 0), &WORDS, 2, INK, 260, 1.0, None);
        for y in 380..390 {
            for x in 50..60 {
                let i = ((y * lit.w + x) * 4) as usize;
                lit.rgba[i..i + 3].copy_from_slice(&[230, 230, 230]);
            }
        }
        assert!(tight(&lit, ZONE).3 > 110);
        // (a scene as dark as the box under it: the zone as the original reads it)
        assert_eq!(tight(&boxed(scene(4, 0, 0), &WORDS, 2, INK, 260, 1.0, None), ZONE).3, ZONE.3);
        // (the box fading in, its own ground not yet all there: as before — its rows while the ground is dark)
        assert_eq!(tight(&boxed(scene(40, 0, 0), &WORDS, 2, INK, 260, 0.5, None), ZONE).3, ZONE.3);
        xbox_pages::test_active(None);
    }

    /// A frame as the capture takes it (its number `seq`).
    fn taken(mut f: FrameData, seq: u64) -> Arc<FrameData> {
        f.seq = seq;
        Arc::new(f)
    }

    /// What the TV is given of the help box (`into_state` over the original's: "theirs").
    fn tv() -> serde_json::Value {
        let mut state = serde_json::json!({ "help": "theirs" });
        into_state(&mut state);
        state["help"].clone()
    }

    #[test]
    fn fork_the_tv_takes_the_help_box_off_on_the_first_frame_its_letters_are_gone() {
        xbox_pages::test_active(Some(true));
        reset();
        let v = serde_json::json!({ "ar": "اضغط A للقفز." });
        let f = taken(boxed(scene(150, 1, 0), &WORDS, 1, INK, 260, 1.0, None), 1);
        read_in(&f, the_box("Press A to jump.", 1, 260, false));
        // (before the help step's first pass: the original's)
        assert_eq!(tv(), serde_json::json!("theirs"));
        shown(&f, Some(&v));
        assert_eq!(tv(), v);
        // (the scene moving under it and through it, frame by frame, no pass: still given it)
        for k in 2..6u64 {
            watch(&taken(boxed(scene(150, 3, 11 * k as u32), &WORDS, 1, INK, 260, 1.0, None), k));
            assert_eq!(tv(), v, "{k}");
        }
        // (gone on the next frame: off, no pass waited for)
        watch(&taken(scene(150, 3, 70), 6));
        assert_eq!(tv(), serde_json::Value::Null);
        // (a pass on an older frame, the box on it: not given it again — the latest frame has none)
        shown(&f, Some(&v));
        assert_eq!(tv(), serde_json::Value::Null);
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_a_help_box_given_before_is_on_the_tv_on_the_first_frame_it_is_back() {
        xbox_pages::test_active(Some(true));
        reset();
        let v = serde_json::json!({ "ar": "كنتون أرسل لك رسالة." });
        let f = taken(boxed(scene(170, 1, 0), &WORDS, 2, INK, 260, 1.0, None), 1);
        read_in(&f, the_box("Kenton has sent you a text.", 2, 260, false));
        shown(&f, Some(&v));
        watch(&taken(scene(170, 1, 0), 2));
        assert_eq!(tv(), serde_json::Value::Null);
        // (back, over another scene: given it on that frame — no pass, no read)
        watch(&taken(boxed(scene(60, 2, 31), &WORDS, 2, INK, 260, 1.0, None), 3));
        assert_eq!(tv(), v);
        // (another box in its place, or a longer one: not given its translation)
        watch(&taken(scene(170, 1, 0), 4));
        watch(&taken(boxed(scene(170, 1, 0), &OTHER, 2, INK, 260, 1.0, None), 5));
        assert_eq!(tv(), serde_json::Value::Null);
        watch(&taken(boxed(scene(170, 1, 0), &WORDS, 3, INK, 260, 1.0, None), 6));
        assert_eq!(tv(), serde_json::Value::Null);
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_the_tv_is_given_the_latest_reading_of_the_box_up() {
        xbox_pages::test_active(Some(true));
        reset();
        let (v1, v2) = (serde_json::json!({ "ar": "١" }), serde_json::json!({ "ar": "٢" }));
        let f = taken(boxed(scene(150, 1, 0), &WORDS, 1, INK, 260, 1.0, None), 1);
        read_in(&f, the_box("Press A to jump.", 1, 260, false));
        shown(&f, Some(&v1));
        assert_eq!(tv(), v1);
        // (a pass with no translation for it while it's there: kept)
        shown(&f, None);
        assert_eq!(tv(), v1);
        // (another box in its place: nothing of the last one's; its own translation once the pass has it)
        let g = taken(boxed(scene(150, 1, 0), &OTHER, 1, INK, 260, 1.0, None), 2);
        watch(&g);
        assert_eq!(tv(), serde_json::Value::Null);
        read_in(&g, the_box("Hold B to crouch.", 1, 260, false));
        shown(&g, None);
        assert_eq!(tv(), serde_json::Value::Null);
        shown(&g, Some(&v2));
        assert_eq!(tv(), v2);
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_the_tv_is_the_originals_while_the_help_step_does_not_run_or_the_xbox_layer_is_off() {
        xbox_pages::test_active(Some(true));
        reset();
        let v = serde_json::json!({ "ar": "اضغط A للقفز." });
        let f = taken(boxed(scene(150, 1, 0), &WORDS, 1, INK, 260, 1.0, None), 1);
        read_in(&f, the_box("Press A to jump.", 1, 260, false));
        shown(&f, Some(&v));
        assert_eq!(tv(), v);
        // (a page up: the original's — it takes the box's translation off itself)
        off();
        assert_eq!(tv(), serde_json::json!("theirs"));
        watch(&taken(boxed(scene(150, 1, 0), &WORDS, 1, INK, 260, 1.0, None), 2));
        assert_eq!(tv(), serde_json::json!("theirs"));
        // (the Xbox layer off: nothing of this copy's)
        reset();
        xbox_pages::test_active(Some(false));
        watch(&f);
        shown(&f, Some(&v));
        assert_eq!(tv(), serde_json::json!("theirs"));
        assert!(WATCH.with(|s| s.borrow().is_none()));
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_the_help_box_is_the_originals_way_with_the_xbox_layer_off() {
        xbox_pages::test_active(Some(false));
        reset();
        let f = boxed(scene(150, 1, 0), &WORDS, 1, INK, 260, 1.0, None);
        assert!(matches!(look(&f, Some(ZONE)), Look::Original));
        assert_eq!(tight(&f, ZONE), ZONE);
        assert_eq!(grace(), ORIGINAL_GRACE);
        read(&f, ZONE, Some(&the_box("Press A to jump.", 1, 260, false)));
        assert!(STATE.with(|s| s.borrow().is_none()));
        xbox_pages::test_active(None);
    }

    /// A reader that reads the words given (frame pixels), in the picture it is given of `zone` (scale 1 there).
    struct Reads(Vec<(&'static str, Zone)>, Zone);
    impl crate::ocr::TextEngine for Reads {
        fn read(&self, _: &[u8], _: u32, _: u32) -> anyhow::Result<Vec<crate::ocr::RawWord>> {
            let z = self.1;
            Ok(self.0.iter().map(|(t, r)| crate::ocr::RawWord { line: 0, text: t.to_string(), x: (r.0 - z.0) as f64, y: (r.1 - z.1) as f64, w: r.2 as f64, h: r.3 as f64 }).collect())
        }
    }

    /// The help box (as `boxed` draws its ground) with letters as the stream's soft letters make them: each letter a
    /// stroke 3 px wide (a capital or tall letter 18 px, the others 11, on one foot line: no letter below it), 3 px
    /// apart; an "h" a line high and 10 wide (its stem, its arch and its second stem run into one shape). The words
    /// at `y` from `x`, 9 px apart; each word's box (the reader's: tight round its letters).
    fn letters(c: &mut crate::fork::xbox_icons::tests::Canvas, x: u32, y: u32, words: &[&'static str]) -> (Vec<(&'static str, Zone)>, u32) {
        let mut at = x;
        let mut out = Vec::new();
        for w in words {
            let start = at;
            for ch in w.chars() {
                if ch == 'h' {
                    c.rect(at as i64, y as i64, 3, 18, [INK; 3]);
                    c.rect(at as i64 + 3, y as i64 + 7, 4, 3, [INK; 3]);
                    c.rect(at as i64 + 7, y as i64 + 7, 3, 11, [INK; 3]);
                    at += 13;
                } else {
                    let tall = ch.is_uppercase() || "tlkdbf'".contains(ch);
                    c.rect(at as i64, y as i64 + if tall { 0 } else { 7 }, 3, if tall { 18 } else { 11 }, [INK; 3]);
                    at += 6;
                }
            }
            out.push((*w, (start, y, at - 3 - start, 18)));
            at += 6;
        }
        (out, at)
    }

    #[test]
    fn fork_a_words_own_letters_are_not_taken_for_an_icon_in_it_an_xbox_button_is() {
        let _g = linelog::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // the box, its first line as the player's 12-12 one (no letter below the line: its height a capital's, an "h"'s
        // stem all of it), its second with the game's Xbox buttons: one the reader ran its word across ("Crouchand"),
        // one between words
        let mut c = crate::fork::xbox_icons::tests::Canvas::new(1920, 1080, 60);
        c.rect(32, 288, 445, 86, [20; 3]);
        let (mut words, _) = letters(&mut c, 46, 297, &["You", "can't", "store", "this", "vehicle", "here"]);
        let (crouch, end) = letters(&mut c, 46, 330, &["Crouch"]);
        c.button(end as f64 + 12.5, 339.0, [205; 3]);
        let (and, end) = letters(&mut c, end + 31, 330, &["and"]);
        c.button(end as f64 + 15.5, 339.0, [205; 3]);
        let (rest, _) = letters(&mut c, end + 37, 330, &["to", "jump"]);
        let (a, b) = (crouch[0].1, and[0].1);
        words.push(("Crouchand", (a.0, a.1, b.0 + b.2 - a.0, 18)));
        words.extend(rest);
        let f = Arc::new(c.f);
        let ocr = crate::ocr::Ocr::with_engine(Box::new(Reads(words, ZONE)));
        let c = Arc::new(std::sync::Mutex::new(Vec::new()));
        linelog::set_collector(Some(c.clone()));
        let read_it = || reading(&f, || crate::helpbox::read(&ocr, &f.rgba, f.w, f.h, ZONE)).map(|hb| (hb.en, hb.icons.len()));
        // the original's: an icon in "this", "vehicle", "here" — the player's "th ⟦1⟧ is … h ⟦4⟧ ere" — and in "Crouch"
        xbox_pages::test_active(Some(false));
        let (en, n) = read_it().expect("read");
        assert!(en.contains("th ⟦1⟧ is") && en.contains("h ⟦3⟧ ere") && n == 6, "{en}");
        // here: those are letters; the buttons are icons, the word the reader ran across one split where it is
        xbox_pages::test_active(Some(true));
        let (en, n) = read_it().expect("read");
        assert_eq!((en.as_str(), n), ("You can't store this vehicle here Crouch ⟦1⟧ and ⟦2⟧ to jump", 2));
        linelog::set_collector(None);
        // logged, each read: the reader's words and boxes, each shape taken for an icon, why and what was made of it;
        // the box's picture the first time only
        let v = c.lock().unwrap().clone();
        let logged: Vec<&serde_json::Value> = v.iter().filter(|e| e["ev"] == "help_icons").collect();
        assert_eq!(logged.len(), 2);
        let last = logged[1];
        assert_eq!((last["words"][3][0].as_str(), last["words"][3][1][0].as_u64()), (Some("this"), Some(142)));
        let icons = last["icons"].as_array().unwrap();
        assert_eq!(icons.len(), 6);
        let this = icons.iter().find(|i| i["word"] == "this").expect("this");
        assert_eq!((this["why"].as_array().unwrap().contains(&json!("tall")), this["button"].is_null(), this["kept"].as_bool()), (true, true, Some(false)));
        // (in "Crouchand": its "h", letters; then the button)
        let crouch: Vec<_> = icons.iter().filter(|i| i["word"] == "Crouchand").map(|i| (i["button"].as_str(), i["kept"].as_bool())).collect();
        assert_eq!(crouch, [(None, Some(false)), (Some("XBOX_DISC"), Some(true))]);
        assert!(logged[0]["png"].as_str().is_some_and(|p| p.starts_with("data:image/png;base64,")) && logged[1]["png"].is_null());
        // a word wider than its letters by most of a shape in it keeps it as an icon (an icon the reader ran its word
        // across, not an Xbox button's); a word as wide as its letters doesn't
        let blank = Arc::new(FrameData { w: 1920, h: 1080, rgba: vec![20; 1920 * 1080 * 4], seq: 1 });
        let mut r = Reading { f: blank, words: Vec::new(), icons: Vec::new() };
        let wd = |t: &str, x: u32, w: u32| crate::ocr::Word { text: t.into(), rect: (x, 297, w, 18), line: 0 };
        let line = [wd("You", 46, 15), wd("can't", 67, 27), wd("store", 100, 27), wd("Pressand", 133, 80), wd("this", 219, 28)];
        let icons = [(170, 297, 26, 18), (225, 297, 10, 18)];
        assert_eq!(in_words(&mut r, &icons, 297, &line), vec![(225, 297, 10, 18)]);
        // the layer off: as the original
        xbox_pages::test_active(Some(false));
        let mut kept = icons.to_vec();
        READING.with(|cell| *cell.borrow_mut() = Some(Reading { f: Arc::new(FrameData { w: 8, h: 8, rgba: vec![0; 256], seq: 1 }), words: Vec::new(), icons: Vec::new() }));
        icons_in_words(&mut kept, 297, &line);
        READING.with(|cell| *cell.borrow_mut() = None);
        assert_eq!(kept, icons.to_vec());
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_a_shape_past_the_box_s_end_is_the_scene_not_an_icon() {
        let _g = linelog::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // the scene about as dark as the box (the original finds no edge of it), a light in the scene just past the
        // box's end on its first line's row; its second line shorter, an Xbox button ending it inside the box
        let mut c = crate::fork::xbox_icons::tests::Canvas::new(1920, 1080, 24);
        c.rect(32, 288, 133, 86, [20; 3]);
        let (mut words, _) = letters(&mut c, 46, 297, &["Sprint", "to", "your", "car"]);
        let (press, _) = letters(&mut c, 46, 330, &["Press"]);
        c.button(91.5, 339.0, [205; 3]);
        c.rect(168, 299, 16, 17, [205; 3]);
        words.extend(press);
        let f = Arc::new(c.f);
        let ocr = crate::ocr::Ocr::with_engine(Box::new(Reads(words, ZONE)));
        let c = Arc::new(std::sync::Mutex::new(Vec::new()));
        linelog::set_collector(Some(c.clone()));
        let read_it = || reading(&f, || crate::helpbox::read(&ocr, &f.rgba, f.w, f.h, ZONE)).map(|hb| (hb.en, hb.icons.len()));
        // the original's: the light taken for an icon ending the first line
        xbox_pages::test_active(Some(false));
        let (en, n) = read_it().expect("read");
        assert_eq!((en.as_str(), n), ("Sprint to your car ⟦1⟧ Press ⟦2⟧", 2));
        // here: the scene's; the button inside the box an icon
        xbox_pages::test_active(Some(true));
        let (en, n) = read_it().expect("read");
        assert_eq!((en.as_str(), n), ("Sprint to your car Press ⟦1⟧", 1));
        linelog::set_collector(None);
        let v = c.lock().unwrap().clone();
        let last = v.iter().filter(|e| e["ev"] == "help_icons").last().expect("logged");
        let out: Vec<_> = last["icons"].as_array().unwrap().iter().filter(|i| i["kept"] == false).map(|i| (i["rect"][0].as_u64(), i["outside"].as_u64())).collect();
        // (the box's text to 152: the reader's box a pixel past "car"; 11 px on)
        assert_eq!(out, [(Some(168), Some(163))]);
        // two icons ending the longest line: the box's end on past each; a shape well past the last, the scene's
        let blank = Arc::new(FrameData { w: 1920, h: 1080, rgba: vec![20; 1920 * 1080 * 4], seq: 1 });
        let mut r = Reading { f: blank, words: Vec::new(), icons: Vec::new() };
        let wd = |t: &str, x: u32, w: u32| crate::ocr::Word { text: t.into(), rect: (x, 297, w, 18), line: 0 };
        let lines = [vec![wd("Hold", 46, 40), wd("down", 92, 208)]];
        let icons = [(306, 297, 25, 18), (337, 297, 25, 18), (380, 297, 20, 18)];
        assert_eq!(past_box(&mut r, &icons, &lines), vec![(380, 297, 20, 18)]);
        xbox_pages::test_active(None);
    }
}
