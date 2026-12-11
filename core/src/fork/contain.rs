//! This copy's parts on the reading's own path held apart from it (see FORK.md: "احتواء الأعطال"): a fault in one of
//! them (a panic) turns that part off for the rest of the session, logged, and the reading goes on as the original's.
//!
//! The reader is one thread the app starts once (main.rs `ocr_loop`), with nothing round it: a panic in it ended it,
//! and the translation stopped until the app was restarted. A panic in the prompts' pass did more: their state, locked
//! through it, failed every TV request after it (a prompt's word at the picture's bottom edge did both, before
//! `hud::prompts` read its colour within the frame). Not a way round faults — each one found is fixed — but a fault in
//! this copy's Xbox additions, on a picture no test had, costs that addition only, not the original's translation.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::json;

/// This copy's parts on the reading's path and the TV's requests, each turned off alone.
#[derive(Clone, Copy, Debug)]
pub enum Part {
    /// The interaction prompts and the vehicle's card (`hud`): read on the reader's pass, drawn on the TV's requests.
    Hud = 0,
    /// The phone on an Xbox (`phone_fix`): its search under a cast, its box, its words and colours, messages kept.
    Phone = 1,
    /// A page's fixed words kept from one read to the next (`page_keep`).
    Pages = 2,
    /// The TV's colours of a page and of a line (`tv_levels`).
    TvLevels = 3,
    /// GTA VI's help box known by its letters (`help_fix`).
    Help = 4,
    /// (the tests' own)
    #[cfg(test)]
    Test = 31,
}

// (the session's: one for the whole app — the TV's requests see a part the reader turned off. In tests, each test's
// thread its own: a test that makes a part fail turns it off for itself only)
#[cfg(not(test))]
static DOWN: AtomicU32 = AtomicU32::new(0);
#[cfg(test)]
thread_local! {
    static DOWN: AtomicU32 = const { AtomicU32::new(0) };
}

fn bits() -> u32 {
    #[cfg(not(test))]
    let b = DOWN.load(Ordering::Relaxed);
    #[cfg(test)]
    let b = DOWN.with(|d| d.load(Ordering::Relaxed));
    b
}

fn turn_off(part: Part) {
    #[cfg(not(test))]
    let _ = DOWN.fetch_or(1 << part as u32, Ordering::Relaxed);
    #[cfg(test)]
    let _ = DOWN.with(|d| d.fetch_or(1 << part as u32, Ordering::Relaxed));
}

/// The part was turned off by a fault this session.
pub fn down(part: Part) -> bool {
    bits() & (1 << part as u32) != 0
}

/// `work` with `part` on; `original` (the original's way: what the part changes left as it was) when it's off, or
/// when `work` failed — the part off from then on, and the fault in the measurement log.
pub fn run<T>(part: Part, original: impl FnOnce() -> T, work: impl FnOnce() -> T) -> T {
    if down(part) {
        return original();
    }
    match catch_unwind(AssertUnwindSafe(work)) {
        Ok(v) => v,
        Err(e) => {
            turn_off(part);
            let why = e.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| e.downcast_ref::<String>().cloned()).unwrap_or_default();
            eprintln!("fork: {part:?} turned off for this session after a fault: {why}");
            super::linelog::emit("fork_part_off", json!({ "part": format!("{part:?}"), "why": why }));
            original()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fork_a_part_that_fails_is_turned_off_and_the_original_goes_on() {
        let mut ran = 0;
        // on: its work's own answer
        assert_eq!(run(Part::Test, || 0, || 7), 7);
        // a fault: the original's answer, not the panic, and the part off
        assert_eq!(
            run(Part::Test, || 0, || {
                ran += 1;
                panic!("a fault")
            }),
            0
        );
        assert!(down(Part::Test));
        // off: its work not run again
        assert_eq!(
            run(Part::Test, || 0, || {
                ran += 1;
                7
            }),
            0
        );
        assert_eq!(ran, 1);
        // the other parts as they were
        assert!(!down(Part::Hud) && !down(Part::Phone) && !down(Part::Pages) && !down(Part::TvLevels));
    }
}
