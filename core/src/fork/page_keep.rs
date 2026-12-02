//! A followed page's fixed words kept from one read to the next on Xbox (see FORK.md: "ثبات الصفحات").
//!
//! The original app reads a followed page (`follow: "menu"`: the pause menu's pages) again when part of it
//! changes, and every 3 s to be safe, and the new read takes the old one's place. Its own steadiness covers
//! the page's text boxes (`menu`): a line read a bit differently keeps its Arabic while its picture is the
//! same, and a line a read missed comes back from the tab's earlier state. A page's fixed words — its title,
//! its tabs (`labels`), its buttons — have none of that: whatever the new read made of them shows, and a
//! title read differently (or not found) on one read shows in English until a read gets it right again. The
//! Xbox's stream (dimmer, compressed) makes such reads far more common than the PS5's picture: SETTINGS
//! went English for 3 s and Arabic for 3 s, read after read, while the page's lines kept their Arabic.
//!
//! The same rule the original keeps for the lines, for these: what a read made of a title, a tab or the
//! button row is the earlier read's — its English, its translation, its place — as long as the picture
//! there is still what it was when the earlier read found it (`screens::region_same`, the original's own
//! test). Anything whose picture changed (another title, the selection moved to another tab, other buttons)
//! takes the new read at once. Only while the Xbox layer is on (`xbox_pages::active`): the original's way for
//! everything else.

use std::sync::Mutex;

use serde_json::json;

use crate::frame::FrameData;
use crate::screens::{self, Rect, ScreenLayout};

use super::contain::{self, Part};
use super::{linelog, xbox_pages};

/// The title's picture when it was read: the page, its English, where it was, and its picture. A script
/// can't take pictures, and the layout keeps none of its title: kept here.
#[derive(Default)]
pub struct Title(Option<(String, String, Rect, Vec<u8>)>);

/// The reader's (one reader at a time: the app's).
static TITLE: Mutex<Title> = Mutex::new(Title(None));

/// What a read of a page kept from the read before it (for the measurement log).
#[derive(Default, Debug, PartialEq)]
pub struct Kept {
    pub title: bool,
    pub labels: usize,
    pub buttons: bool,
}

/// Two places of one piece of the page: the same place, give or take OCR's few pixels (as the original's
/// own test for its lines: a quarter of the line's height, a hundredth of the picture's width).
fn near(a: &Rect, b: &Rect) -> bool {
    (a.y - b.y).abs() < a.h.min(b.h).max(0.001) * 0.25 && (a.x - b.x).abs() < 0.01
}

/// Translated: its Arabic is up (what isn't keeps the English).
fn translated(ar: &str, en: &str) -> bool {
    !ar.is_empty() && ar != en
}

/// The page just read (`new`, from `frame`) keeps what the page up before it (`old`) had, where the picture
/// shows it still: its title, its tabs and its button row (see the module's notes). Called with every read
/// of a page; does nothing unless the Xbox layer is on and it's the same page, followed like a menu.
pub fn stabilize(frame: &FrameData, old: Option<&ScreenLayout>, new: Option<&mut ScreenLayout>) {
    let Some(new) = new else { return };
    if !xbox_pages::fixes() {
        return;
    }
    // (held apart from the reading: a fault here turns this off, not the translation — contain.rs)
    contain::run(Part::Pages, || (), || {
        let kept = read_again(&mut TITLE.lock().unwrap_or_else(std::sync::PoisonError::into_inner), frame, old, new);
        if linelog::on() && kept != Kept::default() {
            linelog::emit("page_kept", json!({ "page": new.id, "title": kept.title, "labels": kept.labels, "buttons": kept.buttons }));
        }
    })
}

/// One read of a page (`new`, off `frame`), the page up before it `old`: what it keeps of it, and its
/// title's picture remembered.
pub fn read_again(title: &mut Title, frame: &FrameData, old: Option<&ScreenLayout>, new: &mut ScreenLayout) -> Kept {
    let kept = match old {
        Some(old) if old.id == new.id && screens::menu_rects(old).is_some() => keep(title, frame, old, new),
        _ => Kept::default(),
    };
    // (the title's picture, taken off the frame its English was read from: a title kept keeps the one it
    // was read with)
    if !kept.title {
        title.0 = (!new.title_en.is_empty() && new.title.w > 0.0 && new.title.h > 0.0)
            .then(|| (new.id.clone(), new.title_en.clone(), new.title.clone(), screens::region_sig(frame, &new.title)));
    }
    kept
}

/// The rule itself, for one page read again (`old` the page up, `new` this read of it).
pub fn keep(title: &Title, frame: &FrameData, old: &ScreenLayout, new: &mut ScreenLayout) -> Kept {
    let mut kept = Kept::default();
    // the title: read differently this time (or not at all), its picture unchanged
    if translated(&old.title_ar, &old.title_en) && new.title_en != old.title_en {
        let sig = title.0.as_ref().filter(|(id, en, r, _)| *id == old.id && *en == old.title_en && *r == old.title).map(|(_, _, _, s)| s);
        if sig.is_some_and(|s| screens::region_same(frame, &old.title, s)) {
            (new.title, new.title_color, new.title_en, new.title_ar) = (old.title.clone(), old.title_color.clone(), old.title_en.clone(), old.title_ar.clone());
            kept.title = true;
        }
    }
    // the tabs: each where it was, its picture unchanged (a tab the selection moved onto or off changes it)
    for nl in new.labels.iter_mut() {
        if let Some(ol) = old.labels.iter().find(|ol| near(&ol.rect, &nl.rect) && ol.selected == nl.selected) {
            if translated(&ol.ar, &ol.en) && nl.en != ol.en && screens::region_same(frame, &ol.rect, &ol.sig) {
                *nl = ol.clone();
                kept.labels += 1;
            }
        }
    }
    // (and a tab this read missed, still there)
    let missed: Vec<_> = old
        .labels
        .iter()
        .filter(|ol| translated(&ol.ar, &ol.en) && !new.labels.iter().any(|nl| near(&ol.rect, &nl.rect)) && screens::region_same(frame, &ol.rect, &ol.sig))
        .cloned()
        .collect();
    kept.labels += missed.len();
    new.labels.extend(missed);
    // the button row: unchanged, its buttons are the ones read before
    let row = screens::menu_rects(old).map(|(_, b)| b).unwrap_or_default();
    let read_else = new.buttons.len() != old.buttons.len() || new.buttons.iter().zip(&old.buttons).any(|(n, o)| n.en != o.en);
    if read_else && !old.buttons.is_empty() && !old.buttons_sig.is_empty() && row.w > 0.0 && row.h > 0.0 && screens::region_same(frame, &row, &old.buttons_sig) {
        (new.buttons, new.buttons_row, new.buttons_sig) = (old.buttons.clone(), old.buttons_row.clone(), old.buttons_sig.clone());
        if let Some(r) = old.buttons_rect.clone() {
            new.buttons_rect = Some(r);
        }
        kept.buttons = true;
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::{Button, Label};

    // A grey picture with a few white bars: `marks` (x, y, w, h in pixels) drawn white.
    fn frame(marks: &[(u32, u32, u32, u32)]) -> FrameData {
        let (w, h) = (400u32, 200u32);
        let mut rgba = vec![40u8; (w * h * 4) as usize];
        for &(x, y, mw, mh) in marks {
            for yy in y..y + mh {
                for xx in x..x + mw {
                    let i = ((yy * w + xx) * 4) as usize;
                    rgba[i..i + 3].copy_from_slice(&[205, 205, 205]);
                }
            }
        }
        FrameData { w, h, rgba, seq: 1 }
    }

    fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect { x, y, w, h }
    }

    // The page read off `f`: a title over two tabs (the first selected) and a button row.
    fn page(f: &FrameData, title: &str, tabs: [&str; 2], buttons: &[&str]) -> ScreenLayout {
        let mut l = ScreenLayout {
            id: "gta6_pause".into(),
            follow: "menu".into(),
            title: rect(0.05, 0.05, 0.3, 0.1),
            title_en: title.into(),
            labels: vec![
                Label { en: tabs[0].into(), rect: rect(0.05, 0.25, 0.15, 0.08), selected: true, ..Default::default() },
                Label { en: tabs[1].into(), rect: rect(0.25, 0.25, 0.15, 0.08), ..Default::default() },
            ],
            buttons: buttons.iter().map(|b| Button { en: b.to_string(), ..Default::default() }).collect(),
            buttons_rect: Some(rect(0.7, 0.85, 0.25, 0.1)),
            ..Default::default()
        };
        screens::take_sigs(f, &mut l);
        l
    }

    // The page as shown: translated.
    fn shown(mut l: ScreenLayout) -> ScreenLayout {
        l.title_ar = format!("ع {}", l.title_en);
        for x in l.labels.iter_mut() {
            x.ar = format!("ع {}", x.en);
        }
        for b in l.buttons.iter_mut() {
            b.ar = format!("ع {}", b.en);
        }
        l
    }

    const SETTINGS: &[(u32, u32, u32, u32)] = &[(30, 14, 90, 14), (24, 52, 50, 10), (104, 52, 40, 10), (290, 172, 70, 12)];

    #[test]
    fn a_title_or_tab_read_differently_keeps_its_arabic_while_its_picture_is_the_same() {
        let mut t = Title::default();
        let f = frame(SETTINGS);
        let first = shown(page(&f, "SETTINGS", ["DISPLAY", "AUDIO"], &["Back"]));
        read_again(&mut t, &f, None, &mut first.clone());
        // the same picture read again: the title misread, a tab read differently, the buttons not found
        let mut again = page(&f, "SETTlNGS", ["DISPLAY", "AUDlO"], &[]);
        let kept = read_again(&mut t, &f, Some(&first), &mut again);
        assert_eq!(kept, Kept { title: true, labels: 1, buttons: true });
        assert_eq!((again.title_en.as_str(), again.title_ar.as_str()), ("SETTINGS", "ع SETTINGS"));
        assert_eq!((again.labels[1].en.as_str(), again.labels[1].ar.as_str()), ("AUDIO", "ع AUDIO"));
        assert_eq!(again.buttons.len(), 1);
        assert_eq!(again.buttons[0].ar, "ع Back");
        // a title not found at all, read after read: still the one read first
        for _ in 0..3 {
            let mut none = page(&f, "", ["DISPLAY", "AUDIO"], &["Back"]);
            read_again(&mut t, &f, Some(&first), &mut none);
            assert_eq!(none.title_ar, "ع SETTINGS");
        }
        // a tab the read missed, still there
        let mut missed = page(&f, "SETTINGS", ["DISPLAY", "AUDIO"], &["Back"]);
        missed.labels.pop();
        read_again(&mut t, &f, Some(&first), &mut missed);
        assert!(missed.labels.iter().any(|l| l.en == "AUDIO" && l.ar == "ع AUDIO"));
        // read right: nothing to keep, as read
        let mut right = page(&f, "SETTINGS", ["DISPLAY", "AUDIO"], &["Back"]);
        assert_eq!(read_again(&mut t, &f, Some(&first), &mut right), Kept::default());
    }

    #[test]
    fn what_changed_on_screen_takes_the_new_read_at_once() {
        let mut t = Title::default();
        let f = frame(SETTINGS);
        let first = shown(page(&f, "SETTINGS", ["DISPLAY", "AUDIO"], &["Back"]));
        read_again(&mut t, &f, None, &mut first.clone());
        // another title (its picture another), the selection moved to the second tab, other buttons
        let g = frame(&[(30, 14, 50, 14), (24, 52, 50, 10), (100, 48, 48, 18), (200, 172, 45, 12)]);
        let mut next = page(&g, "HELP", ["DISPLAY", "AUDIO"], &["Select", "Back"]);
        next.labels[0].selected = false;
        next.labels[1].selected = true;
        assert_eq!(read_again(&mut t, &g, Some(&first), &mut next), Kept::default());
        assert_eq!(next.title_en, "HELP");
        assert!(next.title_ar.is_empty(), "translated by the app afterwards, not kept from SETTINGS");
        assert_eq!(next.labels.len(), 2);
        assert!(next.labels.iter().all(|l| l.ar.is_empty()));
        assert_eq!(next.buttons.len(), 2);
        // the title gone from the picture (the page's own read finds none): none kept
        let gone = frame(&SETTINGS[1..]);
        let mut empty = page(&gone, "", ["DISPLAY", "AUDIO"], &["Back"]);
        read_again(&mut t, &f, None, &mut first.clone());
        assert!(!read_again(&mut t, &gone, Some(&first), &mut empty).title);
        assert!(empty.title_ar.is_empty());
        // another page: nothing kept
        let mut other = page(&f, "SETTlNGS", ["DISPLAY", "AUDlO"], &[]);
        other.id = "gta6_wheel".into();
        assert_eq!(read_again(&mut t, &f, Some(&first), &mut other), Kept::default());
        assert_eq!(other.title_en, "SETTlNGS");
        // an untranslated title is never kept (nothing to keep)
        let mut bare = page(&f, "SETTINGS", ["DISPLAY", "AUDIO"], &["Back"]);
        bare.title_ar.clear();
        read_again(&mut t, &f, None, &mut bare.clone());
        let mut misread = page(&f, "SETTlNGS", ["DISPLAY", "AUDIO"], &["Back"]);
        assert!(!read_again(&mut t, &f, Some(&bare), &mut misread).title);
    }

    #[test]
    fn nothing_changes_without_the_xbox_layer() {
        // (the switch is off unless the app turns it on: no test here turns it on)
        assert!(!xbox_pages::active() && !xbox_pages::fixes());
        let f = frame(SETTINGS);
        let first = shown(page(&f, "SETTINGS", ["DISPLAY", "AUDIO"], &["Back"]));
        let mut again = page(&f, "SETTlNGS", ["DISPLAY", "AUDlO"], &[]);
        let before = again.clone();
        stabilize(&f, Some(&first), Some(&mut again));
        assert_eq!(again, before);
    }
}
