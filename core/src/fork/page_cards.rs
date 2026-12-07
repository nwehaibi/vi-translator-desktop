//! The map's cards watched as the original watches a page's lines, on Xbox (see FORK.md: "بطاقات الخريطة: متابعة البطاقة").
//!
//! 2.0.3 reads a followed page (the pause menu's MAP tab, `follow: "menu"`) again when one of its text boxes, its tabs
//! or its button row changes picture, when its whole content area changes a lot (`content_changed_in`), and every 3 s.
//! Its cards (`ScreenLayout::cards`: the mission's objective card, the box of the place under the cursor — one panel
//! on the right of the map) are none of these, so a card that changed waited: in the player's frames KENTON's card
//! gave way to LEROY'S box and the new card reached the TV 3.7–4.0 s later, the old one's Arabic shown till then; a
//! place looked at for a second or two never got its translation; a card gone from the map stayed up until a read
//! found it gone.
//!
//! The original's own rule for a page's lines, for its cards: each card's picture when it was read (`taken`, beside
//! the original's `take_sigs`); a card whose picture changed since (`changed`) makes the page changed in the
//! original's sense, and the page is read again — at once when its tabs are where they were, else on the next pass.
//! What's shown stays until that read replaces it (another card, or none): the card's panel is see-through, and the
//! map moving behind the same card changed its picture as much as another card did (the end of the player's case 16:
//! 184–322 points from one frame to the next under "LA MEDUSA"; KENTON to LEROY'S: 445) — dropped at once, a card
//! left as it was blinked off for the length of a read.
//!
//! The picture: the original's fine one (`screens::content_sig_in`, 64 × 32 points), a point changed when it moved
//! more than 40 levels (the original's measure), the card changed when 16 points did; a card left as it was, the map
//! still, moved 0–3 from one frame to the next. Not across a change of the picture's size: the Xbox player's stream
//! changes its own (1280 to 2560 wide, 1920 to 2560, within the player's cases), and every point moves with it — the
//! card's picture is taken again then, nothing read. Only while the Xbox layer's fixes are on (`xbox_pages::fixes`):
//! the original's way for everything else.

use std::collections::HashMap;
use std::sync::Mutex;

use serde_json::json;

use crate::frame::FrameData;
use crate::screens::{self, Rect, ScreenLayout};

use super::contain::{self, Part};
use super::{linelog, xbox_pages};

/// Points (of 64 × 32) that moved more than `LEVELS` for a card to have changed.
const POINTS: usize = 16;
const LEVELS: u8 = 40;

/// Each page's cards as read: the picture's size, where each card was, and its picture then (one reader at a time: the
/// app's).
type Taken = ((u32, u32), Vec<(Rect, Vec<u8>)>);
static TAKEN: Mutex<Option<HashMap<String, Taken>>> = Mutex::new(None);

/// How many of the card's points moved since `sig` was taken.
fn moved(frame: &FrameData, r: &Rect, sig: &[u8]) -> usize {
    let now = screens::content_sig_in(frame, r);
    if now.len() != sig.len() {
        return now.len();
    }
    now.iter().zip(sig).filter(|(a, b)| a.abs_diff(**b) > LEVELS).count()
}

/// A page just read from `frame` (pagescript.rs `to_layout`, beside the original's `take_sigs`): its cards' pictures.
pub fn taken(frame: &FrameData, l: &ScreenLayout) {
    if !xbox_pages::fixes() {
        return;
    }
    contain::run(Part::Pages, || (), || {
        let mut t = TAKEN.lock().unwrap();
        let map = t.get_or_insert_with(HashMap::new);
        if l.cards.is_empty() {
            map.remove(&l.id);
        } else {
            map.insert(l.id.clone(), ((frame.w, frame.h), l.cards.iter().map(|c| (c.rect.clone(), screens::content_sig_in(frame, &c.rect))).collect()));
        }
    })
}

/// The cards of the page on screen whose picture changed since they were read: their places in `l.cards`, and how
/// many points moved. (The picture's size changed: each card's picture taken again from this one, none changed.)
fn changed_cards(frame: &FrameData, l: &ScreenLayout) -> Vec<(usize, usize)> {
    let mut t = TAKEN.lock().unwrap();
    let Some((size, seen)) = t.as_mut().and_then(|m| m.get_mut(&l.id)) else { return Vec::new() };
    if *size != (frame.w, frame.h) {
        *size = (frame.w, frame.h);
        for (r, sig) in seen.iter_mut() {
            *sig = screens::content_sig_in(frame, r);
        }
        return Vec::new();
    }
    l.cards
        .iter()
        .enumerate()
        .filter_map(|(i, c)| seen.iter().find(|(r, _)| *r == c.rect).map(|(r, sig)| (i, moved(frame, r, sig))))
        .filter(|(_, n)| *n >= POINTS)
        .collect()
}

/// Has a card of the page on screen changed since it was read? (Each frame, with the original's other checks.)
pub fn changed(frame: &FrameData, old: &ScreenLayout) -> bool {
    if !xbox_pages::fixes() || old.cards.is_empty() {
        return false;
    }
    contain::run(Part::Pages, || false, || {
        let got = changed_cards(frame, old);
        if !got.is_empty() && linelog::on() {
            linelog::emit("page_card_changed", json!({ "page": old.id, "cards": got.iter().map(|(i, n)| json!({ "title": old.cards[*i].title_en, "points": n })).collect::<Vec<_>>() }));
        }
        !got.is_empty()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::Card;

    /// A 1920 × 1080 frame: dark, its card panel where the map's is, with `text` light strokes in it (one per entry:
    /// a stroke's left edge, as a share of the panel's width).
    fn frame(text: &[f64], noise: u8) -> FrameData {
        let (w, h) = (1920u32, 1080u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for (k, px) in rgba.chunks_mut(4).enumerate() {
            let v = 20 + (k as u32 % 7) as u8 * noise;
            px.copy_from_slice(&[v, v, v, 255]);
        }
        let (x0, y0, cw, ch) = (1030u32, 441u32, 536u32, 197u32);
        for &at in text {
            let sx = x0 + (at * cw as f64) as u32;
            for y in y0 + 20..y0 + ch - 20 {
                for x in sx..(sx + 40).min(x0 + cw) {
                    let i = ((y * w + x) * 4) as usize;
                    rgba[i..i + 3].copy_from_slice(&[230, 230, 230]);
                }
            }
        }
        FrameData { w, h, rgba, seq: 1 }
    }

    fn page(id: &str) -> ScreenLayout {
        let rect = Rect { x: 0.5364, y: 0.408, w: 0.2791, h: 0.1825 };
        ScreenLayout { id: id.into(), cards: vec![Card { rect, title_en: "WORK FOR KENTON".into(), ..Default::default() }], ..Default::default() }
    }

    #[test]
    fn fork_a_maps_card_that_changed_has_the_page_read_again_and_one_left_as_it_was_does_not() {
        xbox_pages::test_active(Some(true));
        let l = page("cards_test_a");
        taken(&frame(&[0.1, 0.5], 0), &l);
        // (the same card, the stream's noise over it: not changed)
        assert!(!changed(&frame(&[0.1, 0.5], 1), &l));
        // (another place's box in the panel: changed)
        let other = frame(&[0.3, 0.7], 0);
        assert!(changed(&other, &l));
        // (the panel gone from the map: changed too)
        assert!(changed(&frame(&[], 0), &l));
        // (read again: the new card's picture taken, nothing changed any more)
        taken(&other, &l);
        assert!(!changed(&other, &l));
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_a_maps_card_is_not_changed_by_the_streams_size_changing() {
        xbox_pages::test_active(Some(true));
        let l = page("cards_test_c");
        taken(&frame(&[0.1, 0.5], 0), &l);
        // (the stream went from 1920 to 2560 wide: every point moved, the card is the same — its picture taken again)
        let big = scaled(&frame(&[0.1, 0.5], 0), 2560, 1440);
        assert!(!changed(&big, &l));
        assert!(!changed(&big, &l));
        // (and a change after that, at the new size, is one)
        assert!(changed(&scaled(&frame(&[0.3, 0.7], 0), 2560, 1440), &l));
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_a_maps_card_is_the_originals_way_with_the_xbox_layer_off() {
        xbox_pages::test_active(Some(false));
        let l = page("cards_test_b");
        taken(&frame(&[0.1], 0), &l);
        assert!(!changed(&frame(&[0.6], 0), &l));
        xbox_pages::test_active(None);
    }

    /// `f` drawn again at `w` × `h` (nearest pixel), as the stream sends it at another size.
    fn scaled(f: &FrameData, w: u32, h: u32) -> FrameData {
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let (sx, sy) = (x * f.w / w, y * f.h / h);
                let (i, j) = (((y * w + x) * 4) as usize, ((sy * f.w + sx) * 4) as usize);
                rgba[i..i + 4].copy_from_slice(&f.rgba[j..j + 4]);
            }
        }
        FrameData { w, h, rgba, seq: f.seq + 1 }
    }
}
