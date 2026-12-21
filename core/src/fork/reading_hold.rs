//! A dialogue line's Arabic kept up for its reading time on an Xbox (see FORK.md: «مهلة قراءة الحوار»). GTA VI's
//! subtitles go fast: in the 12-18 field session the English of a line was up 1.6 s at the median and 0.5 s at p10, and
//! its Arabic left with it (`follow`, and quick_clear.rs on an Xbox) — about as long as the English was up, too short to
//! read many lines while playing. With this switch on (fork-settings.json: `subtitles_reading_hold`) and the picture
//! from an Xbox, a stacked area's line (the subtitles) whose English has gone stays up until it has been up for its
//! reading time (a character every `MS_PER_CHAR`, `MIN_MS` at the least), never more than `CAP_MS` after it would have
//! gone: only when its English left with nothing in its place. Nothing else changes:
//! - a line waiting to go up is never held up by it (the presenter asks only when none waits: the next line goes up
//!   the moment it's ready, as before);
//! - a newer line read in the area (another English up, its translation not yet come) ends it `GRACE_MS` after that
//!   English appeared, or the moment it's read when it took longer to read: the old Arabic stays under another English
//!   no longer than it could before, `GRACE_MS` at the most;
//! - a page taking over still clears everything at once (the presenter's `clear_all`);
//! - the other areas (instructions, help), any other source, or the switch off: the original's time, to the instant.
//!
//! The switch off, nothing of it runs: each of its three hooks (the reading's line read, the present loop's line up, the
//! presenter's time) reads the switch and does nothing else, keeps nothing, takes no lock; what it kept is let go when
//! it's turned off (engine.rs's `fork_the_reading_hold_off_the_presenter_acts_as_9a05cffs`: 9a05cff's acts, to the ms).

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

static ON: AtomicBool = AtomicBool::new(true);

/// A character's reading time (ms): 15 characters a second, spaces and marks counted as subtitle guides count them.
pub const MS_PER_CHAR: u64 = 67;
/// The least a line's reading time (ms).
pub const MIN_MS: u64 = 1000;
/// The most a line stays after its English left (ms).
pub const CAP_MS: u64 = 1500;
/// The most a line stays after a newer line of its area appeared (ms): about a memory line's time to be read and go up.
pub const GRACE_MS: u64 = 150;

/// Each area as the reading and the presenter told it.
#[derive(Default, Clone, Copy)]
struct Area {
    /// its lines stack up (the subtitles)
    stacks: bool,
    /// the newest line read in it, and when its English appeared
    sent: Option<(u64, Instant)>,
    /// the line up, and its reading time
    shown: Option<(u64, Duration)>,
}

static AREAS: Mutex<Option<HashMap<String, Area>>> = Mutex::new(None);

fn with<R>(area: &str, f: impl FnOnce(&mut Area) -> R) -> R {
    let mut g = AREAS.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(HashMap::new).entry(area.to_string()).or_default())
}

/// The switch, as fork-settings.json has it (at the start, and whenever it's changed). Off: what it kept let go.
pub fn set_on(on: bool) {
    ON.store(on, Ordering::Relaxed);
    if !on {
        *AREAS.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

/// The switch on: the hooks ask this first, and do nothing else while it's off.
pub fn on() -> bool {
    // (in a test: as the test's own thread sets it, other tests' threads untouched)
    #[cfg(test)]
    if let Some(on) = TEST_ON.with(|c| c.get()) {
        return on;
    }
    ON.load(Ordering::Relaxed)
}

#[cfg(test)]
thread_local! {
    static TEST_ON: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// A test's own thread as if the switch were on or off (`on`).
#[cfg(test)]
pub(crate) fn test_on(on: Option<bool>) {
    TEST_ON.with(|c| c.set(on));
}

/// The reading: a new line in the area (its seq), its English up since `at`, whether the area's lines stack up.
pub fn sent(area: &str, seq: u64, stacks: bool, at: Instant) {
    if !on() {
        return;
    }
    with(area, |a| {
        a.stacks = stacks;
        a.sent = Some((seq, at));
    });
}

/// The presenter: the line `seq` up in the area now, its Arabic `ar`.
pub fn shown(area: &str, seq: u64, ar: &str) {
    if !on() {
        return;
    }
    let need = reading_time(ar);
    with(area, |a| a.shown = Some((seq, need)));
}

/// A line's reading time: `MS_PER_CHAR` a character, `MIN_MS` at the least.
pub fn reading_time(ar: &str) -> Duration {
    let chars = ar.trim().chars().filter(|c| !c.is_control()).count() as u64;
    Duration::from_millis((chars * MS_PER_CHAR).max(MIN_MS))
}

/// When the line `seq` up in the area since `shown_at` goes, its time by the original's rules ending at `due`: later,
/// for its reading time, on an Xbox with the switch on (see the module's note); `due` otherwise.
pub fn due(area: &str, seq: u64, shown_at: Instant, due: Instant) -> Instant {
    if !on() || !super::xbox_pages::on_xbox() {
        return due;
    }
    let a = with(area, |a| *a);
    hold(a.stacks, a.shown, a.sent, seq, shown_at, due)
}

fn hold(stacks: bool, shown: Option<(u64, Duration)>, sent: Option<(u64, Instant)>, seq: u64, shown_at: Instant, due: Instant) -> Instant {
    let Some((_, need)) = shown.filter(|&(s, _)| stacks && s == seq) else { return due };
    let mut until = (shown_at + need).min(due + Duration::from_millis(CAP_MS));
    if let Some((_, at)) = sent.filter(|&(s, _)| s > seq) {
        until = until.min(at + Duration::from_millis(GRACE_MS));
    }
    due.max(until)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn fork_a_line_stays_its_reading_time_at_most_the_cap_after_its_english() {
        let t = Instant::now();
        // (30 characters: 2010 ms to read; up at 0.2 s, its English gone by 1.0 s: up until 2.21 s)
        let ar = "لوسيا: حسنًا، أحب هذه القصة كثيرًا";
        let need = reading_time(ar);
        assert_eq!(need, ms(ar.chars().count() as u64 * MS_PER_CHAR));
        assert_eq!(hold(true, Some((5, need)), Some((5, t)), 5, t + ms(200), t + ms(1000)), t + ms(200) + need);
        // (its English up long enough: as before)
        assert_eq!(hold(true, Some((5, need)), Some((5, t)), 5, t + ms(200), t + ms(4000)), t + ms(4000));
        // (a long line: never more than CAP_MS after its English left)
        let long = "ب".repeat(120);
        assert_eq!(hold(true, Some((5, reading_time(&long))), Some((5, t)), 5, t, t + ms(1000)), t + ms(1000 + CAP_MS));
        // (a short one: MIN_MS)
        assert_eq!(reading_time("نعم."), ms(MIN_MS));
    }

    #[test]
    fn fork_a_newer_line_read_ends_the_hold_and_other_areas_lines_are_as_before() {
        let t = Instant::now();
        let need = ms(2500);
        // (a newer line read, its English up since 1.2 s, its translation not come: the old one goes GRACE_MS after
        // that at the most — or the moment that line's read, when that's later: the presenter's next look)
        assert_eq!(hold(true, Some((5, need)), Some((6, t + ms(1200))), 5, t, t + ms(1000)), t + ms(1200 + GRACE_MS));
        // (a newer English up before the old one's left: the original's time)
        assert_eq!(hold(true, Some((5, need)), Some((6, t + ms(500))), 5, t, t + ms(1000)), t + ms(1000));
        // (not a stacked area, or not the line up: the original's time)
        assert_eq!(hold(false, Some((5, need)), Some((5, t)), 5, t, t + ms(1000)), t + ms(1000));
        assert_eq!(hold(true, Some((4, need)), Some((5, t)), 5, t, t + ms(1000)), t + ms(1000));
        assert_eq!(hold(true, None, Some((5, t)), 5, t, t + ms(1000)), t + ms(1000));
    }

    #[test]
    fn fork_off_or_not_an_xbox_the_original_time() {
        // (this test's thread: not an Xbox, whatever the switch)
        let t = Instant::now();
        test_on(Some(true));
        sent("fork-test-hold-area", 9, true, t);
        shown("fork-test-hold-area", 9, &"ب".repeat(60));
        assert_eq!(due("fork-test-hold-area", 9, t, t + ms(300)), t + ms(300));
        test_on(None);
    }

    #[test]
    fn fork_the_switch_off_it_keeps_nothing_and_gives_the_original_time_on_an_xbox_too() {
        const AREA: &str = "fork-test-hold-off-area";
        let kept = || AREAS.lock().unwrap().as_ref().is_some_and(|m| m.contains_key(AREA));
        let t = Instant::now();
        super::super::xbox_pages::test_xbox(Some(true));
        test_on(Some(false));
        sent(AREA, 3, true, t);
        shown(AREA, 3, &"ب".repeat(60));
        assert!(!kept(), "nothing kept with the switch off");
        assert_eq!(due(AREA, 3, t, t + ms(300)), t + ms(300));
        // (on, the same calls: held; off again: the original's time at once)
        test_on(Some(true));
        sent(AREA, 3, true, t);
        shown(AREA, 3, &"ب".repeat(60));
        assert!(kept());
        assert_eq!(due(AREA, 3, t, t + ms(300)), t + ms(300 + CAP_MS));
        test_on(Some(false));
        assert_eq!(due(AREA, 3, t, t + ms(300)), t + ms(300));
        test_on(None);
        super::super::xbox_pages::test_xbox(None);
    }
}
