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

use super::xbox_pages;
use crate::phone::Piece;

// ------------------------------------------------------------------------------------- found in a scene's light

thread_local! {
    /// The original's search run again with a scene's colour cast allowed (see `tinted`).
    static TINT: Cell<bool> = const { Cell::new(false) };
}

/// How far apart a light cell's channels can be (phone.rs `find_screen_at`): the original's 30, or a fifth of its
/// brightest while `tinted` runs the search.
pub fn light_spread(hi: i32) -> i32 {
    if TINT.with(Cell::get) { 30.max(hi / 5) } else { 30 }
}

/// The original's search (`find`) once more with a colour cast allowed: only on an Xbox with its fixes on.
pub fn tinted<T>(find: impl FnOnce() -> Option<T>) -> Option<T> {
    if !xbox_pages::fixes() {
        return None;
    }
    TINT.with(|t| t.set(true));
    let r = find();
    TINT.with(|t| t.set(false));
    r
}

// ------------------------------------------------------------------------------------- shapes read as words

/// A phone's screen read (phone.rs `read_screen_at`): the shapes the reading took for words — a letter or three over
/// a box far taller than the text (the chat's "<" back arrow, its contact's picture and the phone's edge, each read as a
/// letter or two 41, 42 and 68 px tall over text 15 px tall) — left out. They joined the title's line to the screen's top edge and
/// to the first message under it, and the original's rule for a line its edge cuts dropped them both: no contact's
/// name, no first message. Only on an Xbox with the fixes on.
pub fn drop_shapes(words: &mut Vec<crate::ocr::Word>) {
    if !xbox_pages::fixes() || words.len() < 3 {
        return;
    }
    let mut hs: Vec<u32> = words.iter().filter(|w| w.text.chars().filter(|c| c.is_alphanumeric()).count() >= 3).map(|w| w.rect.3).collect();
    if hs.len() < 3 {
        return;
    }
    hs.sort_unstable();
    let lh = hs[hs.len() / 2].max(6);
    words.retain(|w| {
        let chars = w.text.chars().filter(|c| c.is_alphanumeric()).count() as u32;
        // (a letter or three over a box far taller than the text: a picture, an arrow, the phone's edge)
        let shape = chars <= 3 && w.rect.3 > lh * 2;
        // (a "word" stretched far past its letters, or far taller than a line: a bubble's or a card's edge the stream's
        // compression made letters of — ten letters 316 px wide and 35 tall over the last message, seven 254 px wide
        // under it, where a letter is 9 px and a line 15: they joined the message's lines and broke it in two)
        let stretched = chars >= 1 && w.rect.2 * 2 > chars * lh * 3;
        let tall = w.rect.3 > lh * 2 && w.rect.3 > 24;
        !(shape || stretched || tall)
    });
}

/// A phone's pieces (frame pixels, after the original found each one's emojis): the letters the reading made of an
/// emoji left out of the message's words ("4", "#2", "$3", "42" read where a picture is, in the middle of a message or
/// at its end, sent to the translator as words). Each emoji keeps its own place in the translation, as
/// the original gives it. `words`: the screen's words as read (the screen's crop pixels, at `sx`, `sy`).
pub fn emoji_words(pieces: &mut [Piece], words: &[crate::ocr::Word], sx: u32, sy: u32) {
    if !xbox_pages::fixes() {
        return;
    }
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
    STEADY.lock().unwrap().take(found, now)
}

// ------------------------------------------------------------------------------------- its colours on the TV

/// A light level of the stream back at the console's (the inverse of `xbox_pages::on_the_stream`, without its margin).
fn on_the_console(level: u8) -> u8 {
    ((level as f64 + 12.0) / 0.86).round().clamp(0.0, 255.0) as u8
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
    if !xbox_pages::fixes() {
        return pieces;
    }
    KEPT.lock().unwrap().keep(rgba, w, h, screen, pieces)
}

/// The phone gone: nothing kept for the next one.
pub fn gone() {
    let mut k = KEPT.lock().unwrap();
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
        assert_eq!(tinted(|| Some(light_spread(227))), Some(45));
        assert_eq!(light_spread(227), 30, "only while the search runs");
        xbox_pages::test_active(None);
    }
}
