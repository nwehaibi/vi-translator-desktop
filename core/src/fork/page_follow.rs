//! A page followed like a menu read slowly, on Xbox (see FORK.md: «الصفحة المتابَعة حين تطول قراءتها»).
//!
//! 2.0.3 follows such a page (`hold.follow`: the pause menu, its map) on the reading's own pass: its boxes, tabs and
//! buttons watched on each frame; read again when one of them changes, when the picture behind it moves (at most once a
//! second), and every 3 s to be safe. Its reads take a tenth to a few tenths of a second with the system's reader, and
//! the rules are made for that. With PaddleOCR they took 5–7 s on the map in the player's 12-12 session (every part of
//! the pause menu is read with it once one switch of the page is set to it — the player's "Help pages" — the map's
//! column of buttons twice, 1.6–1.9 s each), the reading's pass waiting the whole time:
//! - the 3 s counted from a read's start: a read longer than that was due again the moment it ended — a still map read
//!   back to back as long as it was open (`page_check`: gone false, changed false, due true, then 5–7 s of OCR again);
//! - a page closed during a read stayed on the TV till the read ended, and that read's layout of the page as it was went
//!   out once more: 4.6 s and 6.6 s in the player's cases 4 and 6 (both reads of the 3 s alone, on a still map).
//!
//! While the Xbox layer's fixes are on (`xbox_pages::fixes`):
//! - `hold`: after a read of the page that took a second or more, it isn't read again for its picture moving until as
//!   long again has passed, nor for the 3 s alone until three times as long (never sooner than the original's 1 s and
//!   3 s). One of its boxes, tabs, buttons or cards changing has it read at once, as the original does.
//! - `read`: a read of a page that's up is watched on each frame the capture takes meanwhile (`watch`, on the capture's
//!   thread; it never waits): the page's tabs, lines and buttons, as they were when the read began. Most of them changed
//!   a lot — the page closed, another tab came — and the rest of the read's OCR is skipped (`aborted`) and what it read
//!   is dropped; nearly all of them changed very much, and the page is also taken off the TV that moment. The next pass
//!   asks the script, as the original does (`same`): the page gone, the original takes it down; still up (the picture
//!   behind it moved a lot), it's back on the TV at once (`checked`) and read again by the original's rules.
//!
//! The first read of a page (`timed`): nothing of it is on the TV yet, and nothing tells where its regions are before
//! it's read — when it ends, they're looked at on the newest frame the capture took: changed very much since the read
//! began (the page closed meanwhile: the player's map read in 4.9 s in the replay of case 4, closed after 1.9 s, its
//! translation then on the TV for 0.12 s), the read is dropped.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::frame::FrameData;
use crate::live::Live;
use crate::screens::{self, Rect, ScreenLayout};
use crate::Sink;

use super::contain::{self, Part};
use super::{linelog, xbox_pages};

/// A read this long or longer is a slow one (the original's reads: a tenth to a few tenths of a second).
const SLOW: Duration = Duration::from_secs(1);
/// A region of the page changed this much — the mean change of its 24 × 6 points, the original's `region_same` measure
/// (unchanged 0–1, changed 6 and up; the map's see-through tabs over the map moving: 6–15 in the player's session;
/// the map closed: 22–60) — in `SHARE` of the page's regions: the read is stopped.
const MOVED: u32 = 20;
/// …this much in `SHARE` of them: the page is taken off the TV too (closed in the player's frames: 43–57 on the first
/// frame after, every tab).
const GONE: u32 = 30;
const SHARE: f64 = 0.8;
/// Fewer regions than this: not watched (too little to tell a page closing from one line changing).
const MIN_REGIONS: usize = 3;

/// Each page's last read: how long it took, when it ended.
static LAST: Mutex<Option<HashMap<String, (Duration, Instant)>>> = Mutex::new(None);
/// The hold logged for the read that ended then (once a read).
static HOLD_LOGGED: Mutex<Option<Instant>> = Mutex::new(None);

/// A read under way, watched: the page, its regions and their pictures when it began.
struct Watch {
    page: String,
    regions: Vec<(Rect, Vec<u8>)>,
    started: Instant,
    seq: u64,
    thread: ThreadId,
    live: Arc<Live>,
    sink: Arc<dyn Sink>,
}

static WATCH: Mutex<Option<Watch>> = Mutex::new(None);
/// The read under way is to stop (its OCR skipped, on the thread that reads it).
static ABORT: AtomicBool = AtomicBool::new(false);
static ABORT_THREAD: Mutex<Option<ThreadId>> = Mutex::new(None);
/// The last watched read was stopped (the page closed, or another came, meanwhile).
static CLOSED: AtomicBool = AtomicBool::new(false);
/// A read of this pass was dropped (`timed`, `read`): the pass's frame is from before the page closed.
static DROPPED: AtomicBool = AtomicBool::new(false);
/// The page the watch took off the TV, and what went with it (its private boxes, its reason): put back if it's up.
type TakenOff = (String, Vec<[f64; 4]>, Value);
static TAKEN_OFF: Mutex<Option<TakenOff>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn note_read(page: &str, took: Duration) {
    lock(&LAST).get_or_insert_with(HashMap::new).insert(page.to_string(), (took, Instant::now()));
}

/// The newest frame the capture took (kept by `watch` while the Xbox layer's fixes are on).
static LATEST: Mutex<Option<Arc<FrameData>>> = Mutex::new(None);

/// The first read of a page (the reading's pass found it on `frame`): timed, for the page's next reads (`hold`); None
/// when the page as read is no longer on the newest frame (closed while it was read).
pub fn timed(page: &str, frame: &FrameData, read: impl FnOnce() -> Option<ScreenLayout>) -> Option<ScreenLayout> {
    if !xbox_pages::fixes() {
        return read();
    }
    let start = Instant::now();
    let got = read()?;
    let took = start.elapsed();
    let gone = contain::run(Part::Pages, || None, || {
        note_read(page, took);
        let latest = lock(&LATEST).clone().filter(|l| l.seq > frame.seq)?;
        let buttons = got.buttons_rect.clone().unwrap_or_default();
        let regions = regions(frame, &got, &buttons);
        let d = changes(&latest, &regions);
        (verdict(&d) == Some(true)).then_some((latest.seq, d))
    });
    if let Some((seq, d)) = gone {
        DROPPED.store(true, Ordering::Relaxed);
        linelog::emit("page_read_dropped", json!({ "page": page, "read_ms": took.as_millis() as u64, "first": true, "frame": seq, "d": d }));
        return None;
    }
    Some(got)
}

/// Not read again yet (with the original's own `settling`): the page's last read was slow, and only its picture moved
/// (`changed`) or the 3 s passed (`due`) since. Never when one of its boxes, tabs, buttons or cards changed (`gone`).
pub fn hold(page: &str, gone: bool, changed: bool, due: bool) -> bool {
    if gone || !(changed || due) || !xbox_pages::fixes() {
        return false;
    }
    contain::run(Part::Pages, || false, || {
        let Some((took, end)) = lock(&LAST).as_ref().and_then(|m| m.get(page).copied()) else { return false };
        if took < SLOW {
            return false;
        }
        let wait = if changed { took.max(Duration::from_secs(1)) } else { (took * 3).max(Duration::from_secs(3)) };
        let held = end.elapsed() < wait;
        if held && linelog::on() {
            let mut logged = lock(&HOLD_LOGGED);
            if *logged != Some(end) {
                *logged = Some(end);
                linelog::emit(
                    "page_hold",
                    json!({ "page": page, "why": if changed { "moved" } else { "3s" }, "read_ms": took.as_millis() as u64, "for_ms": wait.as_millis() as u64 }),
                );
            }
        }
        held
    })
}

/// The regions of a page that's up a read is watched by: its tabs, its lines and its buttons, each with its picture on
/// `frame` (the read's).
fn regions(frame: &FrameData, old: &ScreenLayout, buttons: &Rect) -> Vec<(Rect, Vec<u8>)> {
    old.labels
        .iter()
        .map(|l| &l.rect)
        .chain(old.menu.iter().map(|m| &m.rect))
        .chain(std::iter::once(buttons))
        .filter(|r| r.w > 0.0 && r.h > 0.0)
        .map(|r| (r.clone(), screens::region_sig(frame, r)))
        .collect()
}

/// Each region's change on `f` since the read began (the original's `region_same` measure).
fn changes(f: &FrameData, regions: &[(Rect, Vec<u8>)]) -> Vec<u32> {
    regions
        .iter()
        .map(|(r, sig)| {
            let now = screens::region_sig(f, r);
            now.iter().zip(sig).map(|(a, b)| a.abs_diff(*b) as u32).sum::<u32>() / sig.len().max(1) as u32
        })
        .collect()
}

/// What the change says: None (the page is as it was, or only parts of it changed), Some(false) (most of it changed a
/// lot: stop the read), Some(true) (nearly all of it, very much: off the TV too).
fn verdict(d: &[u32]) -> Option<bool> {
    let need = (d.len() as f64 * SHARE).ceil() as usize;
    if d.len() < MIN_REGIONS {
        None
    } else if d.iter().filter(|&&v| v >= GONE).count() >= need {
        Some(true)
    } else if d.iter().filter(|&&v| v >= MOVED).count() >= need {
        Some(false)
    } else {
        None
    }
}

/// A read of a page that's up (`old`), watched while it runs: None when the page closed (or another came) meanwhile —
/// what it read is of a page no longer there. Its time is kept for `hold`.
pub fn read<T>(frame: &FrameData, old: &ScreenLayout, buttons: &Rect, live: &Arc<Live>, sink: &Arc<dyn Sink>, read: impl FnOnce() -> Option<T>) -> Option<T> {
    CLOSED.store(false, Ordering::Relaxed);
    if !xbox_pages::fixes() {
        return read();
    }
    let armed = contain::run(Part::Pages, || false, || {
        let regions = regions(frame, old, buttons);
        if regions.len() < MIN_REGIONS {
            return false;
        }
        *lock(&TAKEN_OFF) = None;
        let thread = std::thread::current().id();
        *lock(&ABORT_THREAD) = Some(thread);
        ABORT.store(false, Ordering::SeqCst);
        *lock(&WATCH) = Some(Watch { page: old.id.clone(), regions, started: Instant::now(), seq: frame.seq, thread, live: live.clone(), sink: sink.clone() });
        true
    });
    let start = Instant::now();
    let got = read();
    let took = start.elapsed();
    let stopped = armed && {
        let _w = lock(&WATCH).take();
        ABORT.swap(false, Ordering::SeqCst)
    };
    if stopped {
        CLOSED.store(true, Ordering::Relaxed);
        DROPPED.store(true, Ordering::Relaxed);
        linelog::emit("page_read_dropped", json!({ "page": old.id, "read_ms": took.as_millis() as u64, "had": got.is_some() }));
        return None;
    }
    if got.is_some() {
        contain::run(Part::Pages, || (), || note_read(&old.id, took));
    }
    got
}

/// The last watched read was stopped: the page closed (or another came) while it was read.
pub fn closed() -> bool {
    CLOSED.load(Ordering::Relaxed)
}

/// This pass read a page that closed meanwhile (`timed`, `read`): the rest of the pass would read its frame, from
/// before — the page still on it, its column of buttons put on the TV again for a second after the page closed (the
/// replay of the player's case 4) — so the pass ends there, and the next one reads a new frame at once. Asked once a
/// pass (it forgets).
pub fn dropped() -> bool {
    DROPPED.swap(false, Ordering::Relaxed)
}

/// The page's read under way is stopped (pagescript.rs `helper_ocr`: the rest of its OCR skipped). Only on the thread
/// that reads it.
pub fn aborted() -> bool {
    ABORT.load(Ordering::Relaxed) && *lock(&ABORT_THREAD) == Some(std::thread::current().id())
}

/// Each frame the capture takes (its thread; the replay's): while a read of a page that's up is under way, the page
/// looked at on it — closed, the read stopped and the page taken off the TV at once. One lock and nothing else when no
/// read is watched; never waits for the read.
pub fn watch(f: &Arc<FrameData>) {
    if xbox_pages::fixes() {
        *lock(&LATEST) = Some(f.clone());
    }
    let mut w = lock(&WATCH);
    let Some(watch) = w.as_mut() else { return };
    if f.seq == watch.seq || ABORT.load(Ordering::Relaxed) {
        return;
    }
    watch.seq = f.seq;
    let Some((strong, d)) = contain::run(Part::Pages, || None, || {
        let d = changes(f, &watch.regions);
        verdict(&d).map(|s| (s, d))
    }) else {
        return;
    };
    let _ = watch.thread;
    ABORT.store(true, Ordering::SeqCst);
    if strong {
        // (taken off as the original's `hide_screen` takes it off; what went with it kept for `checked`)
        let private = std::mem::take(&mut *lock(&watch.live.screen_private));
        let reason = std::mem::replace(&mut *lock(&watch.live.screen_reason), json!([]));
        *lock(&watch.live.screen) = None;
        watch.live.screen_active.store(false, Ordering::Relaxed);
        watch.sink.emit("screen", Value::Null);
        *lock(&TAKEN_OFF) = Some((watch.page.clone(), private, reason));
    }
    if linelog::on() {
        linelog::emit(
            "page_watch",
            json!({ "page": watch.page, "off": strong, "after_ms": watch.started.elapsed().as_millis() as u64, "frame": f.seq, "d": d }),
        );
    }
}

/// The next pass's look at the page (the script's `same`, as the original asks it: `present`): a page the watch took off
/// the TV is put back at once when it's still up — and when it's gone, the original takes it down.
pub fn checked(present: bool, old: &ScreenLayout, live: &Live, sink: &dyn Sink) {
    let Some((page, private, reason)) = lock(&TAKEN_OFF).take() else { return };
    if !present || page != old.id {
        return;
    }
    contain::run(Part::Pages, || (), || {
        *lock(&live.screen_private) = private;
        *lock(&live.screen_reason) = reason;
        *lock(&live.screen) = serde_json::to_value(old).ok();
        sink.emit("screen", serde_json::to_value(Some(old)).unwrap_or_default());
        live.screen_active.store(true, Ordering::Relaxed);
        linelog::emit("page_back", json!({ "page": page }));
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::Label;

    struct Seen(Mutex<Vec<(String, Value)>>);
    impl Sink for Seen {
        fn emit(&self, event: &str, payload: Value) {
            self.0.lock().unwrap().push((event.to_string(), payload));
        }
    }

    const TABS: [(f64, f64); 4] = [(0.3646, 0.0885), (0.4698, 0.0302), (0.5188, 0.0365), (0.5740, 0.0625)];
    const BUTTONS: Rect = Rect { x: 0.82, y: 0.74, w: 0.165, h: 0.245 };

    /// A 1920 × 1080 map as the pause menu shows it: the picture (`ground`, its level), its dark bar on top with the four
    /// tabs' light letters, the column of buttons' letters bottom right.
    fn frame(ground: u8, seq: u64) -> FrameData {
        let (w, h) = (1920u32, 1080u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for (k, px) in rgba.chunks_mut(4).enumerate() {
            let (x, y) = (k as u32 % w, k as u32 / w);
            let v = if y < 92 { 40u8.saturating_add(ground / 8) } else { ground.saturating_add(((x / 40 + y / 40) % 3) as u8 * 6) };
            px.copy_from_slice(&[v, v, v, 255]);
        }
        let mut letters = |x0: u32, y0: u32, x1: u32, y1: u32| {
            for y in y0..y1 {
                for x in (x0..x1).filter(|x| x % 9 < 4) {
                    let i = ((y * w + x) * 4) as usize;
                    rgba[i..i + 3].copy_from_slice(&[235, 235, 235]);
                }
            }
        };
        for (x, tw) in TABS {
            letters((x * 1920.0) as u32 + 4, 38, ((x + tw) * 1920.0) as u32 - 4, 66);
        }
        for row in 0..5 {
            letters(1600, 820 + row * 52, 1880, 840 + row * 52);
        }
        FrameData { w, h, rgba, seq }
    }

    /// The map's page as the original keeps it: its four tabs, no lines, the column of buttons.
    fn map(f: &FrameData) -> ScreenLayout {
        let labels = TABS
            .iter()
            .map(|&(x, w)| {
                let rect = Rect { x, y: 0.0296, w, h: 0.0370 };
                Label { en: "TAB".into(), sig: screens::region_sig(f, &rect), rect, ..Default::default() }
            })
            .collect();
        ScreenLayout { id: "gta6_pause".into(), labels, buttons_sig: screens::region_sig(f, &BUTTONS), ..Default::default() }
    }

    /// The map closed: the game's scene where it was (brighter, another pattern, no bar, no letters).
    fn scene(seq: u64) -> FrameData {
        let mut f = frame(0, seq);
        for (k, px) in f.rgba.chunks_mut(4).enumerate() {
            let (x, y) = (k as u32 % 1920, k as u32 / 1920);
            let v = 120 + ((x / 64 + y / 64) % 4) as u8 * 20;
            px.copy_from_slice(&[v, v.saturating_sub(10), v / 2, 255]);
        }
        f
    }

    /// A bright flash over the whole picture, the page's letters too (they can't get brighter than white).
    fn flash(seq: u64, add: u8) -> FrameData {
        let mut f = frame(90, seq);
        for px in f.rgba.chunks_mut(4) {
            for c in &mut px[..3] {
                *c = c.saturating_add(add);
            }
        }
        f
    }

    fn up(live: &Live, l: &ScreenLayout) {
        *live.screen.lock().unwrap() = serde_json::to_value(l).ok();
        live.screen_active.store(true, Ordering::Relaxed);
        *live.screen_private.lock().unwrap() = vec![[0.1, 0.2, 0.3, 0.04]];
    }

    #[test]
    fn fork_a_page_read_slowly_isnt_read_again_for_its_picture_moving_or_the_3s_alone_that_soon() {
        xbox_pages::test_active(Some(true));
        // (read in 5 s, ended now)
        note_read("follow_test_slow", Duration::from_secs(5));
        assert!(hold("follow_test_slow", false, false, true), "the 3 s alone: not for 15 s");
        assert!(hold("follow_test_slow", false, true, false), "its picture moving: not for 5 s");
        assert!(!hold("follow_test_slow", true, false, true), "a tab, a line, a button or a card changed: read at once");
        assert!(!hold("follow_test_slow", false, false, false), "nothing to read it for");
        // (a read as the original's: its rules as they are)
        note_read("follow_test_fast", Duration::from_millis(200));
        assert!(!hold("follow_test_fast", false, false, true));
        assert!(!hold("follow_test_fast", false, true, false));
        // (a slow read long past: read again)
        lock(&LAST).get_or_insert_with(HashMap::new).insert("follow_test_old".into(), (Duration::from_secs(2), Instant::now() - Duration::from_secs(7)));
        assert!(!hold("follow_test_old", false, false, true), "2 s read, 6 s waited: due");
        assert!(!hold("follow_test_old", false, true, false));
        // (the Xbox layer off: the original's way)
        xbox_pages::test_active(Some(false));
        assert!(!hold("follow_test_slow", false, false, true));
        xbox_pages::test_active(None);
    }

    /// (one test: the watch is the app's one reading's)
    #[test]
    fn fork_a_page_closed_while_its_read_runs_is_off_the_tv_at_once_and_its_read_dropped() {
        xbox_pages::test_active(Some(true));
        let live = Arc::new(Live::default());
        let seen = Arc::new(Seen(Mutex::new(Vec::new())));
        let sink: Arc<dyn Sink> = seen.clone();
        let open = frame(90, 1);
        let l = map(&open);

        // The map closes during the read: off the TV on the first frame after, the read's OCR skipped from then on, its
        // result dropped.
        up(&live, &l);
        let got = read(&open, &l, &BUTTONS, &live, &sink, || {
            watch(&Arc::new(frame(90, 2)));
            assert!(!aborted(), "the map as it was: the read goes on");
            assert!(live.screen_active.load(Ordering::Relaxed));
            watch(&Arc::new(scene(3)));
            assert!(aborted(), "closed: the rest of the read's OCR skipped");
            assert!(!live.screen_active.load(Ordering::Relaxed) && live.screen.lock().unwrap().is_none(), "closed: off the TV that frame");
            assert_eq!(seen.0.lock().unwrap().last().map(|(e, p)| (e.as_str(), p.is_null())), Some(("screen", true)));
            Some(l.clone())
        });
        assert!(got.is_none() && closed(), "what the read found is of a page gone");
        assert!(!aborted(), "the next read reads");
        assert!(dropped() && !dropped(), "the pass ends there (asked once)");
        // (the next pass: the script says it's gone — the original takes it down; nothing put back)
        checked(false, &l, &live, &*sink);
        assert!(live.screen.lock().unwrap().is_none());

        // The picture behind the page moving while it's read (the map's see-through tabs over it): the read is kept.
        up(&live, &l);
        let got = read(&open, &l, &BUTTONS, &live, &sink, || {
            watch(&Arc::new(frame(100, 4)));
            watch(&Arc::new(frame(76, 5)));
            assert!(!aborted());
            Some(l.clone())
        });
        assert!(got.is_some() && !closed() && live.screen_active.load(Ordering::Relaxed));

        // Most of it changed a lot, not very much (a bright flash: 20–24 everywhere): the read stopped, the page left on
        // the TV.
        let got = read(&open, &l, &BUTTONS, &live, &sink, || {
            watch(&Arc::new(flash(6, 24)));
            assert!(aborted());
            Some(l.clone())
        });
        assert!(got.is_none() && closed() && dropped());
        assert!(live.screen_active.load(Ordering::Relaxed), "not taken off the TV for that");

        // Taken off, but the script says it's still up on the next pass: back on the TV at once, as it was.
        up(&live, &l);
        let got = read(&open, &l, &BUTTONS, &live, &sink, || {
            watch(&Arc::new(scene(7)));
            Some(l.clone())
        });
        assert!(got.is_none() && !live.screen_active.load(Ordering::Relaxed) && dropped());
        checked(true, &l, &live, &*sink);
        assert!(live.screen_active.load(Ordering::Relaxed));
        assert_eq!(*live.screen.lock().unwrap(), serde_json::to_value(&l).ok());
        assert_eq!(*live.screen_private.lock().unwrap(), vec![[0.1, 0.2, 0.3, 0.04]], "its private boxes back with it");
        assert_eq!(seen.0.lock().unwrap().last().map(|(e, p)| (e.as_str(), p.is_null())), Some(("screen", false)));

        // No read watched: frames pass by.
        watch(&Arc::new(scene(8)));
        assert!(!aborted() && live.screen_active.load(Ordering::Relaxed));

        // A page's first read, the page closed while it ran: its result dropped, the pass ended; the page still there
        // on the newest frame (only the picture behind it moved): kept.
        assert!(!dropped());
        let first = timed("gta6_pause", &open, || {
            watch(&Arc::new(scene(10)));
            Some(l.clone())
        });
        assert!(first.is_none() && dropped());
        let first = timed("gta6_pause", &open, || {
            watch(&Arc::new(frame(100, 11)));
            Some(l.clone())
        });
        assert!(first.is_some() && !dropped());

        // The Xbox layer off: the original's way (the read as it is, not watched).
        xbox_pages::test_active(Some(false));
        let got = read(&open, &l, &BUTTONS, &live, &sink, || {
            watch(&Arc::new(scene(9)));
            assert!(!aborted());
            Some(l.clone())
        });
        assert!(got.is_some() && live.screen_active.load(Ordering::Relaxed));
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_the_watch_tells_a_page_closing_from_its_picture_moving_by_the_players_numbers() {
        // (the player's 12-12 checks: the map moving behind its tabs, and closed; each tab, then the buttons)
        assert_eq!(verdict(&[6, 7, 11, 6, 14]), None, "18:16:21, the map moved under the tabs");
        assert_eq!(verdict(&[7, 6, 13, 7, 12]), None, "18:31:28");
        assert_eq!(verdict(&[21, 24, 22, 22, 11]), Some(false), "18:16:37, the bar bright behind: the read stopped, nothing taken off");
        assert_eq!(verdict(&[56, 43, 53, 57, 103]), Some(true), "case 4, the first frame closed");
        assert_eq!(verdict(&[53, 43, 52, 56, 94]), Some(true), "case 6, the first frame closed");
        assert_eq!(verdict(&[45, 53, 45, 50, 67]), Some(true), "18:18:50");
        assert_eq!(verdict(&[40, 40]), None, "too few regions to tell");
    }
}
