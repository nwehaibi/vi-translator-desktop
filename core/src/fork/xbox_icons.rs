//! fork: Xbox's button icons as the game draws them on an Xbox picture (see FORK.md: "أوامر التفاعل على Xbox"), for
//! the game's buttons page (gta6_buttons, the Xbox layer's own reading of it) and the prompts over the scene.
//!
//! The game draws every button icon the same way on Xbox: a light shape closed in by a thin black outline — a disc
//! with its letter in black (Ⓐ Ⓑ Ⓧ Ⓨ, a stick's L or R on a grey disc), a bumper (LB RB: a light tab, its letters
//! in black, wider than tall), the D-pad (a cross), a trigger, and a ring round one of them while it is to be held.
//! A greyed-out one is the same in grey. The outline keeps the shape apart from whatever is behind it, light or dark
//! (the bathroom's white wall behind "SCRUB ⓇⓉ" in the player's frames): so a shape here is a light part of the
//! picture, at one of three levels, that touches nothing light outside its outline; and an icon is such a shape of
//! an icon's size and form, never a letter's (the letters beside it have outlines too, but are a letter's height,
//! 0.0176 of the picture's, and narrow; a disc is 0.025, a ring 0.038, a bumper 0.015 high and nearly twice as wide).
//! The PlayStation's icons and the app's carried pictures are none of this: the original's way (game_icons.rs) stays
//! as it is, for a PlayStation.
//!
//! Measured on the player's frames of the Phase 4 cases (the shapes at 1080p): a disc 27 px, its letter 6 to 35 in a
//! hundred of it; a ring 40 to 42, its inner outline a dark circle at 0.30 to 0.42 of its height from the middle; a
//! bumper 27 x 15 or 16; the D-pad 26 to 28, a cross; letters 17 to 19 high, no wider than 0.8 of that.
//!
//! It only looks: what it finds is for the layer's script (the buttons page) and this copy's prompts.

use crate::frame::FrameData;

/// A rectangle in frame pixels: x, y, w, h.
pub type Rect = (u32, u32, u32, u32);

/// What kind of icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Ⓐ Ⓑ Ⓧ Ⓨ, a stick (its letter on a grey disc), View, Menu: a light disc, a dark mark in it
    Disc,
    /// a button to be held: a ring round its icon
    Ring,
    /// LB, RB: a light tab wider than tall, its letters in it
    Bumper,
    /// the D-pad: a light cross
    Dpad,
    /// LT, RT on their own: a light rounded square, its letters in it
    Trigger,
    /// a coloured disc beside a prompt's button (what it does: the coffee's green ⚡, the purple eye); not a button
    Badge,
}

impl Kind {
    /// The name the script is given (`f.gameIconAt`'s answer: anything but "" is an icon).
    pub fn name(self) -> &'static str {
        match self {
            Kind::Disc => "XBOX_DISC",
            Kind::Ring => "XBOX_RING",
            Kind::Bumper => "XBOX_BUMPER",
            Kind::Dpad => "XBOX_DPAD",
            Kind::Trigger => "XBOX_TRIGGER",
            Kind::Badge => "XBOX_BADGE",
        }
    }

    /// A button's icon (a badge isn't one).
    pub fn button(self) -> bool {
        self != Kind::Badge
    }
}

/// An icon found: where (frame pixels), what kind, the level it was told apart at, its own light (the median of
/// its brightest channel: ~200 white, ~130 greyed out or a ring's grey).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Icon {
    pub rect: Rect,
    pub kind: Kind,
    pub level: u8,
    pub light: u8,
}

/// The levels a shape is looked for at: a pixel is light at a level when its brightest channel is at it or over. The
/// outline is dark at the first on a dark picture; over a light wall its blurred edge is up to ~110, so the next ones
/// keep the shape apart there; a greyed-out icon (~125) is whole at the first.
pub const LEVELS: [u8; 3] = [90, 125, 160];

/// The letters' height beside the icons at 1080p (the game's buttons' words: the official script's `f.h * 0.0176`).
const LETTER_H: f64 = 19.0;

/// A part of the picture: its pixels' brightest channel (a pixel's colour is read from the frame when needed).
struct Area<'a> {
    f: &'a FrameData,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    lum: Vec<u8>,
}

impl<'a> Area<'a> {
    fn of(f: &'a FrameData, r: Rect) -> Option<Area<'a>> {
        let (x0, y0) = (r.0.min(f.w), r.1.min(f.h));
        let (x1, y1) = (r.0.saturating_add(r.2).min(f.w), r.1.saturating_add(r.3).min(f.h));
        if x1 < x0 + 8 || y1 < y0 + 8 || f.rgba.len() < (f.w as usize) * (f.h as usize) * 4 {
            return None;
        }
        let (w, h) = (x1 - x0, y1 - y0);
        let mut lum = vec![0u8; (w * h) as usize];
        for (y, out) in (y0..y1).zip(lum.chunks_exact_mut(w as usize)) {
            let i = (y as usize) * (f.w as usize) + x0 as usize;
            for (d, p) in out.iter_mut().zip(f.rgba[i * 4..(i + w as usize) * 4].chunks_exact(4)) {
                *d = p[0].max(p[1]).max(p[2]);
            }
        }
        Some(Area { f, x: x0, y: y0, w, h, lum })
    }

    #[inline]
    fn at(&self, x: u32, y: u32) -> u8 {
        self.lum[(y * self.w + x) as usize]
    }

    /// A pixel's colour: its brightest channel less its darkest (area coordinates).
    fn colour(&self, x: u32, y: u32) -> u8 {
        let i = (((self.y + y) as usize) * (self.f.w as usize) + (self.x + x) as usize) * 4;
        let p = &self.f.rgba[i..i + 3];
        p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2])
    }
}

/// A part of an area, in its coordinates: x0, y0, x1, y1 (past it).
type Span = (u32, u32, u32, u32);

/// No run (the end of a shape's list of them).
const NONE: u32 = u32::MAX;

/// A light shape at a level: its pixels' count, its box (x1, y1 past it) in the area, and the first of its runs (see
/// `Shapes`).
#[derive(Clone, Copy, Debug)]
struct Comp {
    n: u32,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    first: u32,
}

impl Comp {
    fn w(&self) -> u32 {
        self.x1 - self.x0
    }
    fn h(&self) -> u32 {
        self.y1 - self.y0
    }
    /// Its box touches the edge of the part looked at: it may go on outside it (the wall, a letter cut off), not one
    /// closed in.
    fn on_edge(&self, s: Span) -> bool {
        self.x0 <= s.0 || self.y0 <= s.1 || self.x1 >= s.2 || self.y1 >= s.3
    }
}

/// The light shapes of a part of an area at a level: their pixels as runs along rows (y, x0, x1 past it), each run
/// linked to the next of its shape (no list of its own for each of the hundreds of specks a lit scene has).
struct Shapes {
    runs: Vec<(u32, u32, u32)>,
    next: Vec<u32>,
    comps: Vec<Comp>,
}

impl Shapes {
    /// A shape's pixels over its box, row by row.
    /// A shape's colour: the mean of its pixels in the frame (`a`: the part it was found in).
    fn ink(&self, a: &Area, c: &Comp) -> [f64; 3] {
        let (mut sum, mut n) = ([0f64; 3], 0f64);
        let mut i = c.first;
        while i != NONE {
            let (y, x0, x1) = self.runs[i as usize];
            let row = ((a.y + y) * a.f.w + a.x) as usize;
            for p in a.f.rgba[(row + x0 as usize) * 4..(row + x1 as usize) * 4].chunks_exact(4) {
                (0..3).for_each(|k| sum[k] += p[k] as f64);
                n += 1.0;
            }
            i = self.next[i as usize];
        }
        sum.map(|v| v / n.max(1.0))
    }

    fn mask(&self, c: &Comp) -> Vec<bool> {
        let w = c.w();
        let mut m = vec![false; (w * c.h()) as usize];
        let mut i = c.first;
        while i != NONE {
            let (y, a, b) = self.runs[i as usize];
            let row = ((y - c.y0) * w) as usize;
            m[row + (a - c.x0) as usize..row + (b - c.x0) as usize].fill(true);
            i = self.next[i as usize];
        }
        m
    }
}

const ONES: u64 = 0x0101_0101_0101_0101;
const HIGH: u64 = 0x8080_8080_8080_8080;
const LOW7: u64 = 0x7F7F_7F7F_7F7F_7F7F;

/// Of eight pixels' lights (a word, the first pixel's lowest), those at `level` or over: each one's top bit. (Its
/// low seven bits plus what takes `level` to 128 never carry into the next.)
#[inline]
fn at_least(x: u64, level: u8) -> u64 {
    if level <= 128 {
        ((x & LOW7).wrapping_add((128 - level as u64) * ONES) | x) & HIGH
    } else {
        (x & LOW7).wrapping_add((256 - level as u64) * ONES) & x & HIGH
    }
}

#[inline]
fn word(row: &[u8], x: usize) -> u64 {
    u64::from_le_bytes(row[x..x + 8].try_into().expect("eight pixels"))
}

/// The runs of a row's pixels at `level` or over: each one's start and end (past it). Eight pixels at a time up to
/// where the row turns light, or dark (a dark scene's rows are crossed a word at a time, a lit wall's too).
fn runs_of(row: &[u8], level: u8, mut push: impl FnMut(usize, usize)) {
    let n = row.len();
    let mut x = 0;
    loop {
        while x + 8 <= n {
            let m = at_least(word(row, x), level);
            if m != 0 {
                x += (m.trailing_zeros() / 8) as usize;
                break;
            }
            x += 8;
        }
        while x < n && row[x] < level {
            x += 1;
        }
        if x >= n {
            return;
        }
        let start = x;
        while x + 8 <= n {
            let m = !at_least(word(row, x), level) & HIGH;
            if m != 0 {
                x += (m.trailing_zeros() / 8) as usize;
                break;
            }
            x += 8;
        }
        while x < n && row[x] >= level {
            x += 1;
        }
        push(start, x);
    }
}

fn find_root(parent: &mut [u32], mut i: u32) -> u32 {
    while parent[i as usize] != i {
        parent[i as usize] = parent[parent[i as usize] as usize];
        i = parent[i as usize];
    }
    i
}

/// The light shapes of a part of an area at a level (four neighbours): runs of light pixels along each row, joined
/// with the runs they touch in the row over them.
fn shapes(a: &Area, s: Span, level: u8) -> Shapes {
    let mut runs: Vec<(u32, u32, u32)> = Vec::new();
    let mut parent: Vec<u32> = Vec::new();
    let mut prev = 0..0;
    for y in s.1..s.3 {
        let start = runs.len();
        let row = &a.lum[(y * a.w + s.0) as usize..(y * a.w + s.2) as usize];
        runs_of(row, level, |x0, x1| {
            parent.push(runs.len() as u32);
            runs.push((y, s.0 + x0 as u32, s.0 + x1 as u32));
        });
        // (each run with those over it it overlaps: both rows in order along x)
        let mut j = prev.start;
        for i in start..runs.len() {
            let (_, a0, a1) = runs[i];
            while j < prev.end && runs[j].2 <= a0 {
                j += 1;
            }
            let mut k = j;
            while k < prev.end && runs[k].1 < a1 {
                let (ri, rk) = (find_root(&mut parent, i as u32), find_root(&mut parent, k as u32));
                if ri != rk {
                    parent[ri.max(rk) as usize] = ri.min(rk);
                }
                k += 1;
            }
        }
        prev = start..runs.len();
    }
    // (a shape for each root, its runs linked top to bottom)
    let mut index: Vec<u32> = vec![NONE; runs.len()];
    let mut next: Vec<u32> = vec![NONE; runs.len()];
    let mut last: Vec<u32> = Vec::new();
    let mut comps: Vec<Comp> = Vec::new();
    for (i, &(y, x0, x1)) in runs.iter().enumerate() {
        let r = find_root(&mut parent, i as u32) as usize;
        if index[r] == NONE {
            index[r] = comps.len() as u32;
            comps.push(Comp { n: 0, x0, y0: y, x1, y1: y + 1, first: i as u32 });
            last.push(i as u32);
        } else {
            let k = index[r] as usize;
            next[last[k] as usize] = i as u32;
            last[k] = i as u32;
        }
        let c = &mut comps[index[r] as usize];
        c.n += x1 - x0;
        c.x0 = c.x0.min(x0);
        c.x1 = c.x1.max(x1);
        c.y1 = c.y1.max(y + 1);
    }
    Shapes { runs, next, comps }
}

/// A shape's measures: its filled outline (holes: the pixels of its box that its outside can't reach — a disc's
/// letter, a ring's middle), and what's in it.
struct Measures {
    /// filled: per pixel of the box, row by row
    filled: Vec<bool>,
    /// its pixels over its box's
    fill: f64,
    /// its holes over its filled outline
    holes: f64,
    /// light pixels (at the level) in its holes: another shape inside (a ring's button)
    inner_light: u32,
    /// its own light and colour (medians)
    light: u8,
    colour: u8,
}

fn measure(a: &Area, sh: &Shapes, c: &Comp, level: u8) -> Measures {
    let (w, h) = (c.w(), c.h());
    let own = sh.mask(c);
    let (bw, bh) = (w + 2, h + 2);
    let mine = |bx: u32, by: u32| bx >= 1 && by >= 1 && bx <= w && by <= h && own[((by - 1) * w + bx - 1) as usize];
    let mut outside = vec![false; (bw * bh) as usize];
    let mut stack = vec![0u32];
    outside[0] = true;
    while let Some(i) = stack.pop() {
        let (x, y) = (i % bw, i / bw);
        let mut go = |nx: u32, ny: u32| {
            let k = (ny * bw + nx) as usize;
            if !outside[k] && !mine(nx, ny) {
                outside[k] = true;
                stack.push(ny * bw + nx);
            }
        };
        if x > 0 {
            go(x - 1, y);
        }
        if x + 1 < bw {
            go(x + 1, y);
        }
        if y > 0 {
            go(x, y - 1);
        }
        if y + 1 < bh {
            go(x, y + 1);
        }
    }
    let mut filled = Vec::with_capacity((w * h) as usize);
    let (mut area, mut holes, mut inner_light) = (0u32, 0u32, 0u32);
    let mut lights = Vec::with_capacity(c.n as usize);
    let mut colours = Vec::with_capacity(c.n as usize);
    for by in 1..=h {
        for bx in 1..=w {
            let inside = !outside[(by * bw + bx) as usize];
            filled.push(inside);
            if !inside {
                continue;
            }
            area += 1;
            let (x, y) = (c.x0 + bx - 1, c.y0 + by - 1);
            if mine(bx, by) {
                lights.push(a.at(x, y));
                colours.push(a.colour(x, y));
            } else {
                holes += 1;
                if a.at(x, y) >= level {
                    inner_light += 1;
                }
            }
        }
    }
    let median = |v: &mut Vec<u8>| {
        if v.is_empty() {
            return 0;
        }
        let m = v.len() / 2;
        *v.select_nth_unstable(m).1
    };
    Measures {
        filled,
        fill: area as f64 / (w * h) as f64,
        holes: holes as f64 / area.max(1) as f64,
        inner_light,
        light: median(&mut lights),
        colour: median(&mut colours),
    }
}

/// How much of each corner of a filled shape's box (a square `k` of its sides) is filled: a disc's are nearly empty,
/// a square's full.
fn corners(m: &Measures, w: u32, h: u32, k: f64) -> [f64; 4] {
    let (a, b) = (((h as f64 * k).round() as u32).max(1), ((w as f64 * k).round() as u32).max(1));
    let share = |x0: u32, y0: u32| {
        let mut n = 0;
        for y in y0..y0 + a {
            for x in x0..x0 + b {
                n += u32::from(m.filled[(y * w + x) as usize]);
            }
        }
        n as f64 / (a * b) as f64
    };
    [share(0, 0), share(w - b, 0), share(0, h - a), share(w - b, h - a)]
}

/// A ring's inner outline: from its middle outwards, a dark dip at 0.28 to 0.44 of its height, lighter both inside it
/// and in the ring's band after it — on most of eight rays (the ring held round "SCRUB ⓇⓉ" is one shape with what's
/// in it at every level, its inner outline broken in places; a round lamp has no such circle).
fn inner_outline(a: &Area, c: &Comp) -> bool {
    let h = c.h() as f64;
    let (cx, cy) = ((c.x0 + c.x1) as f64 / 2.0, (c.y0 + c.y1) as f64 / 2.0);
    let mut rays = 0;
    for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (0.707, 0.707), (0.707, -0.707), (-0.707, 0.707), (-0.707, -0.707)] {
        let at = |r: f64| -> Option<u8> {
            let (x, y) = ((cx + dx * r).floor(), (cy + dy * r).floor());
            (x >= 0.0 && y >= 0.0 && (x as u32) < a.w && (y as u32) < a.h).then(|| a.at(x as u32, y as u32))
        };
        let span = |lo: f64, hi: f64| -> Vec<u8> {
            let (mut out, mut r) = (Vec::new(), lo * h);
            while r <= hi * h {
                if let Some(v) = at(r) {
                    out.push(v);
                }
                r += 0.5;
            }
            out
        };
        let dip = span(0.28, 0.44).into_iter().min().unwrap_or(255) as f64;
        let inner = span(0.0, 0.30).into_iter().max().unwrap_or(0) as f64;
        let band = span(0.38, 0.50).into_iter().max().unwrap_or(0) as f64;
        if dip <= 0.62 * inner && dip <= 0.62 * band {
            rays += 1;
        }
    }
    rays >= 6
}

/// The kind of icon a shape is, if it is one (`s`: the picture's height over 1080).
fn kind_of(a: &Area, sh: &Shapes, c: &Comp, level: u8, s: f64) -> Option<(Kind, u8)> {
    let (w, h) = (c.w(), c.h());
    let hf = h as f64;
    let r = w as f64 / hf;
    let m = measure(a, sh, c, level);
    let cn = corners(&m, w, h, 0.2);
    let round = cn.iter().all(|&v| v <= 0.45);
    let size = |lo: f64, hi: f64| hf >= lo * s && hf <= hi * s;
    // (a coloured disc: what a prompt does, beside its button — not a button)
    if m.colour > 40 {
        return (size(22.0, 36.0) && (0.85..=1.18).contains(&r) && round).then_some((Kind::Badge, m.light));
    }
    if size(36.0, 48.0) && (0.85..=1.18).contains(&r) && round && ((m.holes >= 0.4 && m.inner_light > 0) || inner_outline(a, c)) {
        return Some((Kind::Ring, m.light));
    }
    if size(21.0, 34.0) && (0.85..=1.18).contains(&r) {
        let at = |x: u32, y: u32| m.filled[(y * w + x) as usize];
        let (t3, l3) = (h / 3, w / 3);
        let mut mid = 0;
        for y in t3..h - t3 {
            for x in l3..w - l3 {
                mid += u32::from(at(x, y));
            }
        }
        let mid = mid as f64 / ((h - 2 * t3) * (w - 2 * l3)).max(1) as f64;
        let arms = at(1, h / 2) && at(w - 2, h / 2) && at(w / 2, 1) && at(w / 2, h - 2);
        if corners(&m, w, h, 0.28).iter().all(|&v| v <= 0.15) && mid >= 0.9 && arms && m.holes <= 0.08 {
            return Some((Kind::Dpad, m.light));
        }
        if round && (0.06..=0.45).contains(&m.holes) && m.fill >= 0.6 {
            return Some((Kind::Disc, m.light));
        }
        if cn.iter().all(|&v| v >= 0.5) && (0.04..=0.45).contains(&m.holes) && m.fill >= 0.8 {
            return Some((Kind::Trigger, m.light));
        }
    }
    if size(12.0, 19.5) && (1.45..=2.2).contains(&r) && m.fill >= 0.7 && (0.08..=0.55).contains(&m.holes) {
        return Some((Kind::Bumper, m.light));
    }
    None
}

/// What one look over an area found: icons, letter-sized shapes, and dots (a few pixels: a "⋮"'s), frame pixels.
struct Look {
    icons: Vec<Icon>,
    letters: Vec<Rect>,
    /// (each letter's colour)
    inks: Vec<[f64; 3]>,
    dots: Vec<Rect>,
}

/// Every shape of an area at its first level; at the next levels, only where a shape was too big to be one (the light
/// wall an icon's outline touches there) or was an icon's size but none (its letter blurred into it): a dark picture
/// is looked at once.
fn look(a: &Area, levels: &[u8], badges: bool, want_letters: bool) -> Look {
    let s = a.f.h as f64 / 1080.0;
    let l = LETTER_H * s;
    let mut out = Look { icons: Vec::new(), letters: Vec::new(), inks: Vec::new(), dots: Vec::new() };
    let mut todo: Vec<Span> = vec![(0, 0, a.w, a.h)];
    for &level in levels {
        let mut next: Vec<Span> = Vec::new();
        for &part in &todo {
            let sh = shapes(a, part, level);
            for c in &sh.comps {
                let (w, h) = (c.w() as f64, c.h() as f64);
                let edge = c.on_edge(part) && part != (0, 0, a.w, a.h) || c.on_edge((0, 0, a.w, a.h));
                let mut again = || next.push((c.x0.saturating_sub(3), c.y0.saturating_sub(3), (c.x1 + 3).min(a.w), (c.y1 + 3).min(a.h)));
                if h > 50.0 * s || w > 120.0 * s {
                    again();
                    continue;
                }
                if want_letters && !edge && (3.0 * s..=8.0 * s).contains(&h) && (3.0 * s..=8.0 * s).contains(&w) {
                    out.dots.push((a.x + c.x0, a.y + c.y0, c.w(), c.h()));
                }
                if edge || h < 11.0 * s {
                    continue;
                }
                if want_letters && h >= 0.72 * l && h <= 1.35 * l && w <= 1.15 * h {
                    out.letters.push((a.x + c.x0, a.y + c.y0, c.w(), c.h()));
                    out.inks.push(sh.ink(a, c));
                }
                if w > 2.4 * h || w < 0.7 * h {
                    continue;
                }
                match kind_of(a, &sh, c, level, s) {
                    Some((Kind::Badge, _)) if !badges => {}
                    Some((kind, light)) => out.icons.push(Icon { rect: (a.x + c.x0, a.y + c.y0, c.w(), c.h()), kind, level, light }),
                    None if h >= 20.0 * s => again(),
                    None => {}
                }
            }
        }
        // (overlapping parts looked at once)
        next.sort_unstable();
        let mut merged: Vec<Span> = Vec::new();
        for p in next {
            match merged.iter_mut().find(|m| p.0 < m.2 && m.0 < p.2 && p.1 < m.3 && m.1 < p.3) {
                Some(m) => *m = (m.0.min(p.0), m.1.min(p.1), m.2.max(p.2), m.3.max(p.3)),
                None => merged.push(p),
            }
        }
        todo = merged;
        if todo.is_empty() {
            break;
        }
    }
    out.icons = keep_one(out.icons);
    (out.letters, out.inks) = once_with(out.letters, out.inks);
    out.dots = once(out.dots);
    out
}

/// Shapes found at several levels, kept once: each whose middle no shape kept before has.
fn once(found: Vec<Rect>) -> Vec<Rect> {
    let n = found.len();
    once_with(found, vec![(); n]).0
}

/// `once`, with what goes with each shape (`with`, as many).
fn once_with<T>(found: Vec<Rect>, with: Vec<T>) -> (Vec<Rect>, Vec<T>) {
    let (mut kept, mut kept_with): (Vec<Rect>, Vec<T>) = (Vec::new(), Vec::new());
    for (r, t) in found.into_iter().zip(with) {
        let (cx, cy) = (r.0 * 2 + r.2, r.1 * 2 + r.3);
        if !kept.iter().any(|o| o.0 * 2 <= cx && cx <= (o.0 + o.2) * 2 && o.1 * 2 <= cy && cy <= (o.1 + o.3) * 2) {
            kept.push(r);
            kept_with.push(t);
        }
    }
    (kept, kept_with)
}

/// The "⋮" just past a prompt's icons `b` (frame pixels), if there is one: three light dots in a column, evenly
/// spaced, the middle one on the icons' middle line, in a dark disc as tall as the button ("Ⓨ ⋮ FRIDGE": more can be
/// done there). Its disc's box.
fn more_mark(dots: &[Rect], b: &Rect, s: f64) -> Option<Rect> {
    let (h, mid, right) = (b.3 as f64, b.1 as f64 + b.3 as f64 / 2.0, (b.0 + b.2) as f64);
    let c = |d: &Rect| (d.0 as f64 + d.2 as f64 / 2.0, d.1 as f64 + d.3 as f64 / 2.0);
    let middle = |d: &&Rect| {
        let (x, y) = c(d);
        (y - mid).abs() <= 0.15 * h && x >= right + 0.2 * h && x <= right + 1.3 * h
    };
    dots.iter().filter(middle).find_map(|m| {
        let (mx, my) = c(m);
        let apart = |d: &Rect, up: bool| {
            let (x, y) = c(d);
            let gap = if up { my - y } else { y - my };
            ((x - mx).abs() <= 2.0 * s && (5.0 * s..=12.0 * s).contains(&gap)).then_some(gap)
        };
        let over = dots.iter().find_map(|d| apart(d, true))?;
        let under = dots.iter().find_map(|d| apart(d, false))?;
        ((over - under).abs() <= 2.0 * s).then(|| ((mx - h / 2.0).round() as u32, (mid - h / 2.0).round() as u32, b.3, b.3))
    })
}

/// The icons in `r` (frame pixels), at the given levels: the same icon found at several kept once (the biggest: a
/// ring over the button in it). Top to bottom, left to right. `badges`: the coloured discs too.
pub fn find(f: &FrameData, r: Rect, levels: &[u8], badges: bool) -> Vec<Icon> {
    Area::of(f, r).map(|a| look(&a, levels, badges, false).icons).unwrap_or_default()
}

/// Of icons found more than once (several levels, overlapping areas): the biggest, at the first level it was found.
fn keep_one(mut found: Vec<Icon>) -> Vec<Icon> {
    found.sort_by_key(|i| (std::cmp::Reverse(i.rect.2 * i.rect.3), i.level));
    let mut keep: Vec<Icon> = Vec::new();
    for i in found {
        let (cx, cy) = (i.rect.0 * 2 + i.rect.2, i.rect.1 * 2 + i.rect.3);
        let inside = |k: &Icon| k.rect.0 * 2 <= cx && cx <= (k.rect.0 + k.rect.2) * 2 && k.rect.1 * 2 <= cy && cy <= (k.rect.1 + k.rect.3) * 2;
        if !keep.iter().any(inside) {
            keep.push(i);
        }
    }
    keep.sort_by_key(|i| (i.rect.1, i.rect.0));
    keep
}

/// The icon at `r` (a shape the script found, frame pixels): one found around it whose box has `r`'s middle, or that
/// `r` holds most of (the script's box can be a ring's button, or a ring and a little of its word).
pub fn at(f: &FrameData, r: Rect) -> Option<Icon> {
    let m = (r.2.max(r.3) / 2).max(6);
    let around = (r.0.saturating_sub(m), r.1.saturating_sub(m), r.2 + 2 * m, r.3 + 2 * m);
    let (cx, cy) = (r.0 * 2 + r.2, r.1 * 2 + r.3);
    find(f, around, &LEVELS, false).into_iter().find(|i| {
        let holds_middle = i.rect.0 * 2 <= cx && cx <= (i.rect.0 + i.rect.2) * 2 && i.rect.1 * 2 <= cy && cy <= (i.rect.1 + i.rect.3) * 2;
        let ix = (i.rect.0 + i.rect.2).min(r.0 + r.2).saturating_sub(i.rect.0.max(r.0));
        let iy = (i.rect.1 + i.rect.3).min(r.1 + r.3).saturating_sub(i.rect.1.max(r.1));
        holds_middle || ix * iy * 10 >= i.rect.2 * i.rect.3 * 7
    })
}

/// Which side of its icons a prompt's words are: left (the buttons bottom right, "SCRUB ⓇⓉ"), or right (a prompt
/// over the scene, "Ⓨ ⋮ FRIDGE").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// A prompt: its icons side by side (a button, two bumpers "LB RB", a button and its badges), and the words beside
/// them as their letters' shapes show them (pixels only: where they are, not what they say), if any.
#[derive(Clone, Debug, PartialEq)]
pub struct Prompt {
    pub icons: Vec<Icon>,
    pub rect: Rect,
    pub words: Option<Rect>,
    pub letters: u32,
}

/// How far from its icons a prompt's words may go (a fraction of the picture's width): the longest the player's
/// frames show is "LEAVE AND DRESS", 0.09.
const WORDS_W: f64 = 0.3;

/// The prompts in `r`: its button icons (and badges, with `side` Right) grouped side by side, each with the words
/// beside it on `side` (looked for up to `WORDS_W` from it, in a band of its line: past `r` too): letters on the
/// icons' middle line, each close to the next, up to the first wide gap or another prompt's icon. A group with no
/// button (badges alone) is none. Over the scene (`side` Right) a prompt's words may come after a "⋮" (a badge
/// then), and a prompt is its words: a button-like shape with none beside it there is a round light, a wheel's hub.
pub fn prompts(f: &FrameData, r: Rect, side: Side, levels: &[u8]) -> Vec<Prompt> {
    let icons = find(f, r, levels, side == Side::Right);
    let s = f.h as f64 / 1080.0;
    let l = LETTER_H * s;
    // icons on one line, each close to the next: one prompt's (a bumper's gap to the next is its width's, ~18 px of 27)
    let mut groups: Vec<Vec<Icon>> = Vec::new();
    let mut by_x = icons;
    by_x.sort_by_key(|i| i.rect.0);
    for i in by_x {
        let mid = i.rect.1 as f64 + i.rect.3 as f64 / 2.0;
        let near = groups.iter_mut().find(|g| {
            let last = g.last().expect("a group has an icon");
            let gm = last.rect.1 as f64 + last.rect.3 as f64 / 2.0;
            let gap = i.rect.0 as f64 - (last.rect.0 + last.rect.2) as f64;
            let size = last.rect.3.max(last.rect.2).max(i.rect.3).max(i.rect.2) as f64;
            (mid - gm).abs() <= 0.3 * last.rect.3.max(i.rect.3) as f64 && gap <= 0.9 * size
        });
        match near {
            Some(g) => g.push(i),
            None => groups.push(vec![i]),
        }
    }
    groups.retain(|g| g.iter().any(|i| i.kind.button()));
    let boxes: Vec<Rect> = groups.iter().map(|g| union(g.iter().map(|i| i.rect))).collect();
    let mut out = Vec::new();
    for (mut g, b) in groups.into_iter().zip(&boxes) {
        let mid = b.1 as f64 + b.3 as f64 / 2.0;
        let reach = (WORDS_W * f.w as f64) as u32;
        let (top, bottom) = ((mid - 1.0 * l).max(0.0) as u32, ((mid + 1.0 * l) as u32).min(f.h));
        let band = match side {
            Side::Left => (b.0.saturating_sub(reach), top, b.0.min(reach), bottom - top),
            Side::Right => (b.0 + b.2, top, reach.min(f.w.saturating_sub(b.0 + b.2)), bottom - top),
        };
        let (lets, inks, dots) = Area::of(f, band).map(|a| look(&a, levels, false, true)).map(|k| (k.letters, k.inks, k.dots)).unwrap_or_default();
        let ink_of: Vec<(Rect, [f64; 3])> = lets.iter().copied().zip(inks).collect();
        let mut rect = *b;
        let on_line: Vec<Rect> = lets.into_iter().filter(|t| (t.1 as f64 + t.3 as f64 / 2.0 - mid).abs() <= 0.45 * l).collect();
        let other_icon = |x0: u32, x1: u32| boxes.iter().any(|o| o != b && o.0 < x1 && x0 < o.0 + o.2 && (o.1 as f64 + o.3 as f64 / 2.0 - mid).abs() <= 0.6 * l);
        let mut taken: Vec<Rect> = Vec::new();
        match side {
            Side::Left => {
                let mut edge = b.0 as f64;
                let mut left: Vec<Rect> = on_line.iter().copied().filter(|t| t.0 + t.2 <= b.0 + 1).collect();
                left.sort_by_key(|t| std::cmp::Reverse(t.0 + t.2));
                for t in left {
                    let gap = edge - (t.0 + t.2) as f64;
                    let limit = if taken.is_empty() { 1.4 * l } else { 1.0 * l };
                    if gap > limit || other_icon(t.0 + t.2, edge as u32) {
                        break;
                    }
                    taken.push(t);
                    edge = edge.min(t.0 as f64);
                }
            }
            Side::Right => {
                let mut edge = (b.0 + b.2) as f64;
                if let Some(m) = more_mark(&dots, b, s) {
                    let (cx, cy) = (m.0 + m.2 / 2, m.1 + m.3 / 2);
                    let i = ((cy.min(f.h - 1) * f.w + cx.min(f.w - 1)) * 4) as usize;
                    let light = f.rgba[i].max(f.rgba[i + 1]).max(f.rgba[i + 2]);
                    g.push(Icon { rect: m, kind: Kind::Badge, level: levels.first().copied().unwrap_or(LEVELS[0]), light });
                    rect = union([rect, m].into_iter());
                    edge = (m.0 + m.2) as f64;
                }
                let mut right: Vec<Rect> = on_line.iter().copied().filter(|t| t.0 + 1 >= b.0 + b.2).collect();
                right.sort_by_key(|t| t.0);
                for t in right {
                    let gap = t.0 as f64 - edge;
                    let limit = if taken.is_empty() { 1.4 * l } else { 1.0 * l };
                    if gap > limit || other_icon(edge as u32, t.0) {
                        break;
                    }
                    taken.push(t);
                    edge = edge.max((t.0 + t.2) as f64);
                }
            }
        }
        let words = (!taken.is_empty()).then(|| union(taken.iter().copied()));
        if side == Side::Right && (words.is_none() || !capitals(&taken, l)) {
            continue;
        }
        let lines = reach_lines(&taken.iter().map(|t| (t.1, t.1 + t.3)).collect::<Vec<_>>(), l);
        let inked = same_ink(&taken.iter().map(|t| ink_of.iter().find(|(r, _)| r == t).map(|(_, k)| *k).unwrap_or_default()).collect::<Vec<_>>());
        let letters = lines.iter().zip(&inked).filter(|(a, b)| **a && **b).count() as u32;
        out.push(Prompt { icons: g, rect, words, letters });
    }
    out.sort_by_key(|p| (p.rect.1, p.rect.0));
    out
}

/// Letters that are capitals of a prompt's size (`l`: a capital's height here): as tall as one, their tops and their
/// bottoms on two lines. A card's sentence beside a round letter ("Quayside bar" past its "Q", on the map) has short
/// letters and tall ones.
fn capitals(letters: &[Rect], l: f64) -> bool {
    let mut hs: Vec<u32> = letters.iter().map(|t| t.3).collect();
    let mut tops: Vec<u32> = letters.iter().map(|t| t.1).collect();
    let mut bottoms: Vec<u32> = letters.iter().map(|t| t.1 + t.3).collect();
    let median = |v: &mut Vec<u32>| {
        v.sort_unstable();
        v.get(v.len() / 2).copied().unwrap_or(0) as f64
    };
    let (h, top, bottom) = (median(&mut hs), median(&mut tops), median(&mut bottoms));
    let on = letters.iter().filter(|t| (t.1 as f64 - top).abs() <= 0.15 * l && ((t.1 + t.3) as f64 - bottom).abs() <= 0.15 * l).count();
    (0.85 * l..=1.25 * l).contains(&h) && on * 5 >= letters.len() * 4
}

/// Of letters (their tops and bottoms), which reach from the capitals' top line to their bottom line (the medians, within
/// 0.15 of a capital's height `l`): a capital, a figure, a bracket or a "$" (taller) — not a sliver of the wall between
/// two words' outlines ("PUT DOWN" over the kitchen's wall).
fn reach_lines(tb: &[(u32, u32)], l: f64) -> Vec<bool> {
    let median = |mut v: Vec<u32>| {
        v.sort_unstable();
        v.get(v.len() / 2).copied().unwrap_or(0) as f64
    };
    let (top, bottom) = (median(tb.iter().map(|t| t.0).collect()), median(tb.iter().map(|t| t.1).collect()));
    tb.iter().map(|&(t, b)| t as f64 <= top + 0.15 * l && b as f64 >= bottom - 0.15 * l).collect()
}

/// Of letters' colours, which are the prompt's ink: within 32 of their median in each channel — not a sliver of a
/// coloured wall between two words' outlines (the kitchen's sand-coloured one, past "PUT").
fn same_ink(inks: &[[f64; 3]]) -> Vec<bool> {
    let med: Vec<f64> = (0..3)
        .map(|k| {
            let mut v: Vec<f64> = inks.iter().map(|c| c[k]).collect();
            v.sort_by(|a, b| a.total_cmp(b));
            v.get(v.len() / 2).copied().unwrap_or(0.0)
        })
        .collect();
    inks.iter().map(|c| (0..3).all(|k| (c[k] - med[k]).abs() <= 32.0)).collect()
}

fn union(rs: impl Iterator<Item = Rect>) -> Rect {
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for r in rs {
        x0 = x0.min(r.0);
        y0 = y0.min(r.1);
        x1 = x1.max(r.0 + r.2);
        y1 = y1.max(r.1 + r.3);
    }
    if x1 <= x0 || y1 <= y0 {
        return (0, 0, 0, 0);
    }
    (x0, y0, x1 - x0, y1 - y0)
}

/// A prompt's words as their letters alone (`r`: where they are, frame pixels): each letter-sized light shape there,
/// at the first of `levels` it stands apart at — its dark outline keeps it from a light wall at one — drawn white on
/// black, with a margin, the rest left out (the wall, an icon's edge). For OCR: the game's white letters on the shower's
/// white tiles read as noise in a plain crop. Its width, height and pixels (RGBA), and where it starts in the frame.
pub fn letters_image(f: &FrameData, r: Rect, levels: &[u8]) -> Option<(u32, u32, Vec<u8>, (u32, u32))> {
    let a = Area::of(f, r)?;
    let s = f.h as f64 / 1080.0;
    let l = LETTER_H * s;
    let mut kept: Vec<(Comp, Vec<bool>, [f64; 3])> = Vec::new();
    for &level in levels {
        let sh = shapes(&a, (0, 0, a.w, a.h), level);
        for c in &sh.comps {
            let (w, h) = (c.w() as f64, c.h() as f64);
            if c.on_edge((0, 0, a.w, a.h)) || h < 0.72 * l || h > 1.35 * l || w > 1.15 * h {
                continue;
            }
            let (cx, cy) = (c.x0 + c.x1, c.y0 + c.y1);
            if kept.iter().any(|(o, _, _)| o.x0 * 2 <= cx && cx <= o.x1 * 2 && o.y0 * 2 <= cy && cy <= o.y1 * 2) {
                continue;
            }
            kept.push((*c, sh.mask(c), sh.ink(&a, c)));
        }
    }
    let on = reach_lines(&kept.iter().map(|(c, _, _)| (c.y0, c.y0 + c.h())).collect::<Vec<_>>(), l);
    let inked = same_ink(&kept.iter().map(|(_, _, k)| *k).collect::<Vec<_>>());
    let kept: Vec<(Comp, Vec<bool>)> = kept.into_iter().zip(on.into_iter().zip(inked)).filter_map(|((c, m, _), (on, inked))| (on && inked).then_some((c, m))).collect();
    if kept.is_empty() {
        return None;
    }
    let pad = (4.0 * s).round().max(2.0) as u32;
    let (w, h) = (a.w + 2 * pad, a.h + 2 * pad);
    let mut rgba = [0u8, 0, 0, 255].repeat((w * h) as usize);
    for (c, m) in &kept {
        for y in 0..c.h() {
            for x in 0..c.w() {
                if m[(y * c.w() + x) as usize] {
                    let i = (((c.y0 + y + pad) * w + c.x0 + x + pad) * 4) as usize;
                    rgba[i..i + 3].copy_from_slice(&[255, 255, 255]);
                }
            }
        }
    }
    Some((w, h, rgba, (a.x.saturating_sub(pad), a.y.saturating_sub(pad))))
}

/// `__fork_xbox_words(rect, opts)`: the words of `letters_image` read by OCR, enlarged `scale` times (2): `{text,
/// words: [{text, x, y, w, h}]}`, frame pixels.
pub fn script_words(f: &FrameData, ocr: &crate::ocr::Ocr, rect: &str, opts: &str) -> String {
    #[derive(serde::Deserialize, Default)]
    struct O {
        scale: Option<u32>,
    }
    let none = || r#"{"text":"","words":[]}"#.to_string();
    let o: O = serde_json::from_str(opts).unwrap_or_default();
    let Some(r) = rect_of(rect) else { return none() };
    let Some((w, h, rgba, (x0, y0))) = letters_image(f, r, &LEVELS) else { return none() };
    let k = o.scale.unwrap_or(2).clamp(1, 4);
    let img = image::RgbaImage::from_raw(w, h, rgba).expect("its size");
    let img = if k > 1 { image::imageops::resize(&img, w * k, h * k, image::imageops::FilterType::Triangle) } else { img };
    let crop = crate::ocr::Crop { w: w * k, h: h * k, rgba: img.into_raw() };
    let Ok(words) = ocr.recognize(&crop) else { return none() };
    let ws: Vec<serde_json::Value> = words
        .iter()
        .map(|t| serde_json::json!({ "text": t.text, "x": x0 + t.rect.0 / k, "y": y0 + t.rect.1 / k, "w": t.rect.2 / k, "h": t.rect.3 / k }))
        .collect();
    let text = words.iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join(" ");
    serde_json::json!({ "text": text, "words": ws }).to_string()
}

/// A button's words and the count or amount after them, "DEPOSIT ($788)": ("DEPOSIT", "($788)") — a bracket at the
/// end with no letters in it, words before it. None otherwise.
pub fn tail(en: &str) -> Option<(&str, &str)> {
    let t = en.trim_end();
    let open = t.rfind('(')?;
    let (base, tail) = (t[..open].trim_end(), &t[open..]);
    (t.ends_with(')') && base.chars().filter(|c| c.is_alphabetic()).count() >= 2 && !tail.chars().any(char::is_alphabetic)).then_some((base, tail))
}

/// `tail`, while the Xbox layer's fixes are on (engine.rs' marked hook: a button's translation).
pub fn tail_on_xbox(en: &str) -> Option<(&str, &str)> {
    (crate::fork::xbox_pages::active() && crate::fork::xbox_pages::fixes()).then(|| tail(en)).flatten()
}

// ---- for the layer's script (pagescript.rs' marked hooks: `__fork_xbox_icons`, `__fork_xbox_icon_at`,
// `__fork_xbox_prompts`), the rectangles as the script's, {x, y, w, h} in frame pixels

#[derive(serde::Deserialize)]
struct PxRect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

fn rect_of(json: &str) -> Option<Rect> {
    let r: PxRect = serde_json::from_str(json).ok()?;
    (r.w.is_finite() && r.h.is_finite() && r.w >= 1.0 && r.h >= 1.0 && r.x.is_finite() && r.y.is_finite()).then(|| (r.x.max(0.0) as u32, r.y.max(0.0) as u32, r.w as u32, r.h as u32))
}

fn icon_json(i: &Icon) -> serde_json::Value {
    serde_json::json!({ "x": i.rect.0, "y": i.rect.1, "w": i.rect.2, "h": i.rect.3, "kind": i.kind.name(), "level": i.level, "light": i.light })
}

#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct ScriptOpts {
    badges: bool,
    side: Option<String>,
    levels: Option<Vec<u8>>,
}

fn levels_of(o: &ScriptOpts) -> Vec<u8> {
    o.levels.clone().filter(|l| !l.is_empty() && l.len() <= 4).unwrap_or_else(|| LEVELS.to_vec())
}

/// `__fork_xbox_icons(rect, opts)`: the icons in a rectangle, as JSON (`[{x, y, w, h, kind, level, light}]`).
pub fn script_icons(f: &FrameData, rect: &str, opts: &str) -> String {
    let o: ScriptOpts = serde_json::from_str(opts).unwrap_or_default();
    let Some(r) = rect_of(rect) else { return "[]".into() };
    serde_json::Value::Array(find(f, r, &levels_of(&o), o.badges).iter().map(icon_json).collect()).to_string()
}

/// `__fork_xbox_icon_at(rect)`: the kind of Xbox icon at a shape the script found, or "".
pub fn script_icon_at(f: &FrameData, rect: &str) -> String {
    rect_of(rect).and_then(|r| at(f, r)).map(|i| i.kind.name().to_string()).unwrap_or_default()
}

/// `__fork_xbox_prompts(rect, opts)`: the prompts in a rectangle (`opts.side`: "left", the default, or "right"), as
/// JSON (`[{x, y, w, h, icons: [...], words: {x, y, w, h} | null, letters}]`).
pub fn script_prompts(f: &FrameData, rect: &str, opts: &str) -> String {
    let o: ScriptOpts = serde_json::from_str(opts).unwrap_or_default();
    let Some(r) = rect_of(rect) else { return "[]".into() };
    let side = if o.side.as_deref() == Some("right") { Side::Right } else { Side::Left };
    let out: Vec<serde_json::Value> = prompts(f, r, side, &levels_of(&o))
        .iter()
        .map(|p| {
            serde_json::json!({
                "x": p.rect.0, "y": p.rect.1, "w": p.rect.2, "h": p.rect.3,
                "icons": p.icons.iter().map(icon_json).collect::<Vec<_>>(),
                "words": p.words.map(|w| serde_json::json!({ "x": w.0, "y": w.1, "w": w.2, "h": w.3 })),
                "letters": p.letters,
            })
        })
        .collect();
    serde_json::Value::Array(out).to_string()
}

#[cfg(test)]
pub(crate) mod tests {
    //! Made-up pictures only: icons drawn here the way the game draws them (a light shape, a black outline, its
    //! letter in black), at 1080p, over light and dark backgrounds.
    use super::*;

    pub(crate) struct Canvas {
        pub f: FrameData,
    }

    impl Canvas {
        pub(crate) fn new(w: u32, h: u32, bg: u8) -> Canvas {
            Canvas { f: FrameData { w, h, rgba: [bg, bg, bg, 255].repeat((w * h) as usize), seq: 1 } }
        }
        pub(crate) fn put(&mut self, x: i64, y: i64, v: [u8; 3]) {
            if x >= 0 && y >= 0 && (x as u32) < self.f.w && (y as u32) < self.f.h {
                let i = ((y as u32 * self.f.w + x as u32) * 4) as usize;
                self.f.rgba[i..i + 3].copy_from_slice(&v);
            }
        }
        /// A filled disc (centre, radius), in a colour, with a black outline `ring` thick round it.
        pub(crate) fn disc(&mut self, cx: f64, cy: f64, r: f64, fill: [u8; 3], outline: f64) {
            let e = (r + outline + 1.0) as i64;
            for y in (cy as i64 - e)..=(cy as i64 + e) {
                for x in (cx as i64 - e)..=(cx as i64 + e) {
                    let d = ((x as f64 + 0.5 - cx).powi(2) + (y as f64 + 0.5 - cy).powi(2)).sqrt();
                    if d <= r {
                        self.put(x, y, fill);
                    } else if d <= r + outline {
                        self.put(x, y, [10, 10, 10]);
                    }
                }
            }
        }
        /// A ring (between two radii), outlined both sides.
        pub(crate) fn ring(&mut self, cx: f64, cy: f64, r0: f64, r1: f64, fill: [u8; 3], outline: f64) {
            let e = (r1 + outline + 1.0) as i64;
            for y in (cy as i64 - e)..=(cy as i64 + e) {
                for x in (cx as i64 - e)..=(cx as i64 + e) {
                    let d = ((x as f64 + 0.5 - cx).powi(2) + (y as f64 + 0.5 - cy).powi(2)).sqrt();
                    if d >= r0 && d <= r1 {
                        self.put(x, y, fill);
                    } else if (d >= r0 - outline && d < r0) || (d > r1 && d <= r1 + outline) {
                        self.put(x, y, [10, 10, 10]);
                    }
                }
            }
        }
        /// A filled rectangle.
        pub(crate) fn rect(&mut self, x: i64, y: i64, w: i64, h: i64, v: [u8; 3]) {
            for yy in y..y + h {
                for xx in x..x + w {
                    self.put(xx, yy, v);
                }
            }
        }
        /// A rectangle outlined in black, `o` thick, filled.
        pub(crate) fn boxed(&mut self, x: i64, y: i64, w: i64, h: i64, v: [u8; 3], o: i64) {
            self.rect(x - o, y - o, w + 2 * o, h + 2 * o, [10, 10, 10]);
            self.rect(x, y, w, h, v);
        }
        /// A made-up capital: a light outlined block, a letter's size (h 18 at 1080p), with a dark bar in it as a
        /// letter's counter.
        pub(crate) fn letter(&mut self, x: i64, y: i64, v: [u8; 3]) {
            self.boxed(x, y, 10, 18, v, 2);
            self.rect(x + 4, y + 5, 2, 8, [10, 10, 10]);
        }
        pub(crate) fn word(&mut self, x: i64, y: i64, n: i64, v: [u8; 3]) -> i64 {
            for k in 0..n {
                self.letter(x + k * 14, y, v);
            }
            x + n * 14 - 4
        }
        /// A disc button with its letter (a dark bar, a letter's stroke).
        pub(crate) fn button(&mut self, cx: f64, cy: f64, v: [u8; 3]) {
            self.disc(cx, cy, 12.5, v, 2.0);
            self.rect(cx as i64 - 4, cy as i64 - 6, 3, 12, [10, 10, 10]);
            self.rect(cx as i64 - 4, cy as i64 - 1, 8, 3, [10, 10, 10]);
        }
    }

    fn kinds(icons: &[Icon]) -> Vec<Kind> {
        icons.iter().map(|i| i.kind).collect()
    }

    #[test]
    fn a_disc_its_letter_in_it_on_dark_and_on_a_light_wall() {
        for bg in [40u8, 222] {
            let mut c = Canvas::new(1920, 1080, bg);
            c.button(200.0, 150.0, [205, 205, 205]);
            let got = find(&c.f, (100, 80, 200, 140), &LEVELS, false);
            assert_eq!(kinds(&got), vec![Kind::Disc], "over {bg}");
            let (x, y, w, h) = got[0].rect;
            assert!((186..=189).contains(&x) && (136..=139).contains(&y) && (24..=27).contains(&w) && (24..=27).contains(&h), "{:?}", got[0].rect);
        }
    }

    #[test]
    fn a_greyed_out_disc_is_one_too() {
        let mut c = Canvas::new(1920, 1080, 30);
        c.button(200.0, 150.0, [126, 126, 126]);
        assert_eq!(kinds(&find(&c.f, (100, 80, 200, 140), &LEVELS, false)), vec![Kind::Disc]);
    }

    #[test]
    fn letters_and_a_solid_round_light_are_not_icons() {
        let mut c = Canvas::new(1920, 1080, 30);
        c.word(60, 140, 6, [205, 205, 205]);
        // (a lamp: a solid light disc, no letter, no outline circle in it — at a disc's size and at a ring's)
        c.disc(250.0, 150.0, 13.0, [230, 230, 230], 2.0);
        c.disc(330.0, 150.0, 20.0, [230, 230, 230], 2.0);
        assert!(find(&c.f, (20, 60, 370, 200), &LEVELS, true).is_empty());
    }

    #[test]
    fn a_held_buttons_ring_with_its_button_in_it() {
        let mut c = Canvas::new(1920, 1080, 222);
        c.ring(200.0, 150.0, 17.0, 20.5, [210, 210, 210], 1.5);
        c.button(200.0, 150.0, [205, 205, 205]);
        let got = find(&c.f, (100, 80, 200, 140), &LEVELS, false);
        assert_eq!(kinds(&got), vec![Kind::Ring], "{got:?}");
        assert!((40..=44).contains(&got[0].rect.3));
        // (the script's box of the button in it: the ring there)
        assert_eq!(at(&c.f, (188, 138, 25, 25)).map(|i| i.kind), Some(Kind::Ring));
    }

    #[test]
    fn a_ring_whose_inside_joins_it_told_by_its_inner_outline() {
        // (its inner outline broken in four places: one shape at every level, as round "SCRUB ⓇⓉ")
        let mut c = Canvas::new(1920, 1080, 222);
        c.ring(200.0, 150.0, 17.0, 20.5, [212, 212, 212], 1.5);
        c.disc(200.0, 150.0, 14.5, [200, 200, 200], 0.0);
        // (the gaps between the eight rays looked along: at 22.5°, 112.5°, 202.5° and 292.5°)
        for deg in [22.5f64, 112.5, 202.5, 292.5] {
            let (x, y) = (200.0 + 16.25 * deg.to_radians().cos(), 150.0 + 16.25 * deg.to_radians().sin());
            c.rect(x as i64 - 1, y as i64 - 1, 3, 3, [205, 205, 205]);
        }
        let got = find(&c.f, (100, 80, 200, 140), &LEVELS, false);
        assert_eq!(kinds(&got), vec![Kind::Ring], "{got:?}");
    }

    #[test]
    fn bumpers_and_the_dpad() {
        let mut c = Canvas::new(1920, 1080, 35);
        for x0 in [100i64, 150] {
            c.boxed(x0, 140, 27, 16, [200, 200, 200], 2);
            c.rect(x0 + 5, 143, 3, 10, [10, 10, 10]);
            c.rect(x0 + 15, 143, 3, 10, [10, 10, 10]);
        }
        // (the cross: arms 8 wide, 27 long, outlined)
        c.rect(244, 128, 12, 31, [10, 10, 10]);
        c.rect(234, 138, 31, 12, [10, 10, 10]);
        c.rect(246, 130, 8, 27, [205, 205, 205]);
        c.rect(236, 140, 27, 8, [205, 205, 205]);
        let got = find(&c.f, (60, 100, 260, 100), &LEVELS, false);
        assert_eq!(kinds(&got), vec![Kind::Dpad, Kind::Bumper, Kind::Bumper], "{got:?}");
    }

    #[test]
    fn the_buttons_prompts_words_left_of_their_icons() {
        // a column: "WORD Ⓑ" over "WORDS ⓁⒷⓇⒷ" (two bumpers, one prompt), and "BACK"'s letters with no icon (not one)
        let mut c = Canvas::new(1920, 1080, 35);
        let end = c.word(400, 200, 5, [205, 205, 205]);
        c.button(end as f64 + 12.0 + 13.0, 209.0, [205, 205, 205]);
        let end2 = c.word(380, 150, 4, [205, 205, 205]);
        for k in 0..2i64 {
            let x0 = end2 + 10 + k * 34;
            c.boxed(x0, 151, 27, 16, [200, 200, 200], 2);
            c.rect(x0 + 5, 154, 3, 10, [10, 10, 10]);
            c.rect(x0 + 15, 154, 3, 10, [10, 10, 10]);
        }
        c.word(300, 280, 4, [205, 205, 205]);
        let got = prompts(&c.f, (250, 100, 380, 250), Side::Left, &LEVELS);
        assert_eq!(got.len(), 2, "{got:?}");
        assert_eq!(kinds(&got[0].icons), vec![Kind::Bumper, Kind::Bumper]);
        assert_eq!(got[0].letters, 4);
        assert_eq!(got[0].words.map(|w| w.0), Some(380));
        assert_eq!(kinds(&got[1].icons), vec![Kind::Disc]);
        assert_eq!(got[1].letters, 5);
        assert_eq!(got[1].words.map(|w| w.0), Some(400));
    }

    #[test]
    fn a_prompt_over_the_scene_its_words_right_of_its_button_and_badge() {
        let mut c = Canvas::new(1920, 1080, 60);
        c.button(200.0, 180.0, [215, 215, 215]);
        // (a badge: a coloured disc, a mark in it)
        c.disc(234.0, 180.0, 13.0, [60, 200, 170], 2.0);
        c.rect(232, 172, 4, 14, [20, 60, 50]);
        c.word(256, 171, 6, [215, 215, 215]);
        let got = prompts(&c.f, (100, 100, 400, 160), Side::Right, &LEVELS);
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(kinds(&got[0].icons), vec![Kind::Disc, Kind::Badge]);
        assert_eq!(got[0].letters, 6);
        // (a badge alone is no prompt)
        let mut c = Canvas::new(1920, 1080, 60);
        c.disc(234.0, 180.0, 13.0, [60, 200, 170], 2.0);
        c.rect(232, 172, 4, 14, [20, 60, 50]);
        c.word(256, 171, 6, [215, 215, 215]);
        assert!(prompts(&c.f, (100, 100, 400, 160), Side::Right, &LEVELS).is_empty());
        // (a button-like light with no words beside it, over the scene: a lamp, not a prompt)
        let mut c = Canvas::new(1920, 1080, 60);
        c.button(200.0, 180.0, [215, 215, 215]);
        assert!(prompts(&c.f, (100, 100, 400, 160), Side::Right, &LEVELS).is_empty());
        assert_eq!(prompts(&c.f, (100, 100, 400, 160), Side::Left, &LEVELS).len(), 1);
    }

    #[test]
    fn a_prompt_over_the_scene_its_words_past_a_more_mark() {
        // "Ⓨ ⋮ FRIDGE": the button, a dark disc as tall with three light dots in a column, then the words
        let mut c = Canvas::new(1920, 1080, 50);
        c.button(200.0, 180.0, [215, 215, 215]);
        c.disc(234.0, 180.0, 13.0, [72, 72, 72], 1.0);
        for y in [172, 180, 188] {
            c.disc(234.0, y as f64, 2.5, [213, 213, 213], 0.0);
        }
        c.word(260, 171, 6, [215, 215, 215]);
        let got = prompts(&c.f, (100, 100, 400, 160), Side::Right, &LEVELS);
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(kinds(&got[0].icons), vec![Kind::Disc, Kind::Badge]);
        assert_eq!(got[0].letters, 6);
        assert_eq!(got[0].words.map(|w| w.0), Some(260));
        // (two dots, or three not in a column, are no "⋮": the words are too far then)
        let mut c = Canvas::new(1920, 1080, 50);
        c.button(200.0, 180.0, [215, 215, 215]);
        c.disc(234.0, 180.0, 13.0, [72, 72, 72], 1.0);
        for (x, y) in [(234.0, 172.0), (240.0, 180.0), (234.0, 188.0)] {
            c.disc(x, y, 2.5, [213, 213, 213], 0.0);
        }
        c.word(260, 171, 6, [215, 215, 215]);
        assert!(prompts(&c.f, (100, 100, 400, 160), Side::Right, &LEVELS).is_empty());
        // (a round shape and a sentence past it: short letters and tall ones, no prompt over the scene)
        let mut c = Canvas::new(1920, 1080, 50);
        c.button(200.0, 180.0, [215, 215, 215]);
        for k in 0..6 {
            let (y, h) = if k % 3 == 1 { (165, 24) } else { (173, 15) };
            c.boxed(220 + k * 14, y, 10, h, [215, 215, 215], 2);
            c.rect(220 + k * 14 + 4, y + 4, 2, h - 8, [10, 10, 10]);
        }
        assert!(prompts(&c.f, (100, 100, 400, 160), Side::Right, &LEVELS).is_empty());
    }

    #[test]
    fn a_buttons_amount_or_count_after_its_words() {
        assert_eq!(tail("DEPOSIT ($788)"), Some(("DEPOSIT", "($788)")));
        assert_eq!(tail("TAKE AMMO PACK (0/3)"), Some(("TAKE AMMO PACK", "(0/3)")));
        assert_eq!(tail("SAVE (PHOTO)"), None);
        assert_eq!(tail("($5)"), None);
        assert_eq!(tail("BACK"), None);
    }

    #[test]
    fn at_720p_the_sizes_follow_the_picture() {
        // (a disc two thirds of 1080p's, on a 720p picture)
        let mut big = Canvas::new(1280, 720, 30);
        big.disc(640.0, 360.0, 8.5, [205, 205, 205], 1.5);
        big.rect(638, 356, 2, 8, [10, 10, 10]);
        big.rect(638, 359, 6, 2, [10, 10, 10]);
        assert_eq!(kinds(&find(&big.f, (560, 300, 160, 120), &LEVELS, false)), vec![Kind::Disc]);
    }

    #[test]
    fn the_scripts_calls_answer_json() {
        let mut c = Canvas::new(1920, 1080, 30);
        c.button(200.0, 150.0, [205, 205, 205]);
        let v: serde_json::Value = serde_json::from_str(&script_icons(&c.f, r#"{"x":100,"y":80,"w":200,"h":140}"#, "{}")).unwrap();
        assert_eq!(v[0]["kind"], "XBOX_DISC");
        assert_eq!(script_icon_at(&c.f, r#"{"x":187,"y":137,"w":26,"h":26}"#), "XBOX_DISC");
        assert_eq!(script_icon_at(&c.f, r#"{"x":20,"y":20,"w":26,"h":26}"#), "");
        assert_eq!(script_icons(&c.f, "nonsense", "{}"), "[]");
        assert_eq!(script_icons(&c.f, r#"{"x":-50,"y":1e9,"w":10,"h":10}"#, "{}"), "[]");
        let p: serde_json::Value = serde_json::from_str(&script_prompts(&c.f, r#"{"x":100,"y":80,"w":200,"h":140}"#, r#"{"side":"left"}"#)).unwrap();
        assert_eq!(p[0]["icons"][0]["kind"], "XBOX_DISC");
        assert!(p[0]["words"].is_null());
    }

    #[test]
    fn a_prompts_letters_alone_white_on_black_over_a_light_wall() {
        // (the shower's: light letters in their dark outlines on white tiles — the wall left out, each letter whole)
        let mut c = Canvas::new(400, 1080, 235);
        let right = c.word(100, 500, 5, [250, 250, 250]);
        // (and slivers of the wall in the outlines past them: not letters — one short, one a letter's height in the
        // wall's colour)
        c.rect(right + 2, 498, 8, 22, [10, 10, 10]);
        c.rect(right + 5, 504, 3, 15, [240, 240, 240]);
        c.rect(right + 10, 498, 8, 22, [10, 10, 10]);
        c.rect(right + 13, 500, 3, 18, [200, 170, 130]);
        let aw = (right + 20 - 90) as u32;
        let (w, h, rgba, (x0, y0)) = letters_image(&c.f, (90, 490, aw, 38), &LEVELS).expect("its letters");
        assert_eq!((x0, y0, w, h), (86, 486, aw + 8, 46));
        let white = |x: u32, y: u32| rgba[((y * w + x) * 4) as usize] == 255;
        assert_eq!(rgba.chunks_exact(4).filter(|p| p[0] == 255).count(), 5 * (10 * 18 - 2 * 8));
        assert!(white(101 - x0, 501 - y0) && !white(104 - x0, 506 - y0) && !white(95 - x0, 495 - y0));
        assert!(letters_image(&c.f, (10, 10, 60, 38), &LEVELS).is_none());
    }
}
