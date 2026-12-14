//! A subtitle's Arabic gone with its English, on an Xbox (see FORK.md: «الحوار يختفي مع إنجليزيته»). The original
//! counts a line that stacks up (the subtitles) as gone only once it has been missed for 250 ms at the least
//! (`engine::DROPOUT_FLOOR_MS`, from 1.5.0 on), whatever Clear after says: with Clear after at 70 its Arabic stayed up
//! about three reading passes after its English had gone. With this switch on (fork-settings.json:
//! `subtitles_quick_clear`, on by default) and the picture from an Xbox, Clear after itself applies to the subtitles,
//! as it did before 1.5.0. Off, or any other source: the original's floor. An instruction keeps the original's 350 ms,
//! and a picture missing altogether the original's floor (a stream's gap isn't the game taking its text away).

use std::sync::atomic::{AtomicBool, Ordering};

static ON: AtomicBool = AtomicBool::new(true);

/// The switch, as fork-settings.json has it (at the start, and whenever it's changed).
pub fn set_on(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// When an area's English counts as gone (ms): `original` (the original's `clear_ms_for`), or Clear after itself for
/// the subtitles on an Xbox with the switch on.
pub fn clear_ms(stacks: bool, clear_after_ms: u64, original: u64) -> u64 {
    pick(stacks, ON.load(Ordering::Relaxed), super::xbox_pages::on_xbox(), clear_after_ms, original)
}

fn pick(stacks: bool, on: bool, xbox: bool, clear_after_ms: u64, original: u64) -> u64 {
    if stacks && on && xbox { clear_after_ms } else { original }
}

#[cfg(test)]
mod tests {
    use super::pick;
    use crate::engine::clear_ms_for;

    #[test]
    fn fork_a_subtitle_is_gone_after_clear_after_itself_on_an_xbox_with_the_switch_on_the_floor_else() {
        // (the user's Clear after: 70)
        assert_eq!(pick(true, true, true, 70, clear_ms_for(true, 70)), 70);
        // (switch off, or another source: the original's floor)
        assert_eq!(pick(true, false, true, 70, clear_ms_for(true, 70)), 250);
        assert_eq!(pick(true, true, false, 70, clear_ms_for(true, 70)), 250);
        // (an instruction: the original's 350 ms whatever the switch)
        assert_eq!(pick(false, true, true, 70, clear_ms_for(false, 70)), 350);
        // (a Clear after above the floor: as the original has it either way)
        assert_eq!(pick(true, true, true, 300, clear_ms_for(true, 300)), 300);
    }
}
