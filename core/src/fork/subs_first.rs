//! The subtitles read first on each frame, on an Xbox (see FORK.md: «الحوار أولًا في دورة القراءة»). The original's
//! pass reads a frame's parts in turn: the game's pages (the pause menu's, the buttons'…), then the phone, the help
//! box, and the areas last. A subtitle that had just come waited for all of them on each frame: on the user's PC, about
//! 50 ms of the pass's 83 (12-12's session: the pages 36, the phone 15). With this switch on (fork-settings.json:
//! `subtitles_first`, off by default) and the picture from an Xbox, a pass on a frame starts with a pass of its own over
//! the same frame that reads only the areas whose lines stack up (the subtitles). The rest of the pass then goes on as
//! the original's, the subtitles left out of it: the pages, the phone, the help box, the other areas.
//!
//! The menu's guard kept as far as it goes: no early reading while a page is up (the pass before found one, and the
//! original reads no area then). On the very frame a menu opens, a new line goes to the translator only if it was read
//! on a frame before too or the memory knows it (the original's own rule for a new line), and the page found later in
//! the same pass clears what was sent, as the original's does. Off, or any other source: the original's order.
//!
//! Off by default: where the subtitles' area held other text (a vehicle's card, a menu, the scene behind the phone) its
//! reading took 100–900 ms, and the phone, the help box and the pause menu waited for it on each frame (the replays
//! before the build: the phone's message 0.32–0.37 s later on the TV, the help box 37–88 ms at the median, the pause
//! menu found 60–310 ms later). Kept behind its switch for a later look, bounded to cheap readings.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

static ON: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// The part of the pass going on on this thread: 0 the original's whole pass, 1 the early one (the subtitles
    /// alone), 2 the rest of the pass after it.
    static PHASE: Cell<u8> = const { Cell::new(0) };
    /// When the early part began (the pass's start for the rest of it).
    static T0: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// The switch, as fork-settings.json has it (at the start, and whenever it's changed).
pub fn set_on(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// A pass on a frame begins (`no_page`: no page up as the pass before left it): true when the subtitles are to be
/// read first, in an early pass of their own. Never within the early pass itself.
pub fn begin(no_page: bool) -> bool {
    begin_as(no_page, ON.load(Ordering::Relaxed) && super::xbox_pages::on_xbox())
}

/// `begin`, with the switch on and an Xbox the source (`here`) or not.
fn begin_as(no_page: bool, here: bool) -> bool {
    if early() {
        return false;
    }
    let go = no_page && here;
    set(if go { 1 } else { 0 }, go.then(Instant::now));
    go
}

/// The early pass is over: the rest of the pass goes on, on the same frame.
pub fn after() {
    PHASE.with(|p| p.set(2));
}

/// Within the early pass (the subtitles alone): the pages, the phone and the help box wait for the rest of the pass.
pub fn early() -> bool {
    PHASE.with(|p| p.get()) == 1
}

/// The rest of a pass whose subtitles were read first: one pass for the measurement log, begun with the early part.
pub fn continuing() -> bool {
    PHASE.with(|p| p.get()) == 2
}

/// When the pass began: for the rest of a pass whose subtitles were read first, when its early part began.
pub fn t0() -> Instant {
    if continuing() { T0.with(|t| t.get()).unwrap_or_else(Instant::now) } else { Instant::now() }
}

/// An area read in this part of the pass (`stacks`: its lines stack up, the subtitles): in the early part those
/// alone, in the rest all but those, in the original's whole pass every area.
pub fn reads(stacks: bool) -> bool {
    match PHASE.with(|p| p.get()) {
        1 => stacks,
        2 => !stacks,
        _ => true,
    }
}

fn set(phase: u8, t0: Option<Instant>) {
    PHASE.with(|p| p.set(phase));
    T0.with(|t| t.set(t0));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fork_the_subtitles_are_read_first_in_a_pass_of_their_own_then_the_rest_never_while_a_page_is_up() {
        // (a page up as the pass before left it: the original's whole pass)
        assert!(!begin_as(false, true));
        assert!(!early() && !continuing() && reads(true) && reads(false));
        // (none: the subtitles alone first, then the rest without them, timed from the early part's start)
        assert!(begin_as(true, true));
        let start = T0.with(|t| t.get()).expect("the early part's start");
        assert!(early() && reads(true) && !reads(false));
        assert!(!begin_as(true, true), "never within the early pass itself");
        after();
        assert!(continuing() && !reads(true) && reads(false));
        assert_eq!(t0(), start);
        // (the switch off, or another source: the original's order)
        assert!(!begin_as(true, false));
        assert!(!early() && !continuing() && reads(true) && reads(false));
        // (the switch off by default: the original's order, an Xbox the source or not)
        assert!(!begin(true));
        crate::fork::xbox_pages::test_xbox(Some(true));
        assert!(!begin(true) && !early() && reads(true) && reads(false));
        crate::fork::xbox_pages::test_xbox(None);
        set(0, None);
    }
}
