//! A stacked subtitle block whose top line left, not taken for the block still up, on an Xbox (see FORK.md: «الكتلة
//! الثنائية: ذهاب السطر الأعلى»). GTA VI's subtitles stack up, two speakers' lines one above the other, and the top one
//! leaves first: the lines left are a new block, its translation put up at once (the presenter's own case, "the top one
//! gone": Presenter::ready_now). Before that, two of the original's rules take a reading of fewer words for the block
//! still up (engine.rs, one after the other):
//!  - "the same line, its pale coloured name faded out first or not read this time": the block without its name and
//!    any language tag, alike the reading. With a top line of a word or two, the rest of the block is all but the lines
//!    left: 12-18's block 274, "Zeek: In Creole: Later!" over Boobie's two lines — "Later! Boobie: Ay, driver, …" is
//!    0.91 alike "Boobie: Ay, driver, …" (0.85 is alike) — so Boobie's lines alone were taken for the block still up,
//!    never a new block, and Zeek's Arabic stayed 3.9 s after his line had gone, until Boobie's left too;
//!  - "the same line with a word or two not read this time" (words_dropped): the same name, and the reading's words
//!    the block's, in order, at least half of them. Two speakers of one name, or one speaker's two lines, the bottom
//!    one the longer: 12-18's block 169, one security guard's "I'm will stomp your head wide open!" over another's "You
//!    want a broken jaw? I'll give you one to go!" — the bottom one alone is 11 of the block's 20 words, the block
//!    still up (in the field a stray "j" read with it broke the rule).
//!
//! A name fading or a word missed leaves its line where it was: the rules stay for a reading with the block's lines,
//! one for one, and a reading of stacked lines with fewer is a line gone — the top one, as a rule, or a short one under
//! a longer one — a new block like any other. With this
//! switch on (fork-settings.json: `subtitles_top_gone`, on by default) and the picture from an Xbox. Off, or any other
//! source: the original's way. The measurement log says each time (`top_gone`, with the rule), with the switch off
//! what it would have done.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

static ON: AtomicBool = AtomicBool::new(true);

/// The switch, as fork-settings.json has it (at the start, and whenever it's changed).
pub fn set_on(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// The original's two rules that take a reading of fewer words for the block still up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rule {
    /// "the same line, its pale coloured name faded out first or not read this time"
    NameFaded,
    /// "the same line with a word or two not read this time"
    WordsDropped,
}

impl Rule {
    fn name(self) -> &'static str {
        match self {
            Rule::NameFaded => "name_faded",
            Rule::WordsDropped => "words_dropped",
        }
    }
}

/// Whether the original's `rule` may take a reading of stacked lines (`reading`, top to bottom; none in an area whose
/// lines don't stack) for the block read before it (`block`'s lines), still up. (Asked only once the rule has matched
/// them.)
pub fn may_keep(rule: Rule, reading: &[String], block: &[String]) -> bool {
    if !(super::xbox_pages::on_xbox() && top_gone(reading, block)) {
        return true;
    }
    let on = ON.load(Ordering::Relaxed);
    note(rule, on, reading, block);
    !on
}

/// The measurement log (`top_gone`): each reading one of the original's rules took for the block still up that had
/// fewer lines than the block — what this changed, or with the switch off would have — once for each rule, block and
/// reading.
fn note(rule: Rule, on: bool, reading: &[String], block: &[String]) {
    use super::linelog::{emit, excerpt, norm};
    if !super::linelog::on() {
        return;
    }
    static LAST: [Mutex<String>; 2] = [Mutex::new(String::new()), Mutex::new(String::new())];
    let (block, reading) = (block.join(" "), reading.join(" "));
    let key = format!("{}|{}", norm(&block), norm(&reading));
    {
        let mut last = LAST[usize::from(rule == Rule::WordsDropped)].lock().unwrap_or_else(|e| e.into_inner());
        if *last == key {
            return;
        }
        *last = key;
    }
    emit("top_gone", serde_json::json!({ "rule": rule.name(), "on": on, "block": excerpt(&block), "reading": excerpt(&reading) }));
}

/// A reading of stacked lines with fewer lines than the block: a line of it gone (the top one, as a rule), not its name
/// faded or a word missed.
fn top_gone(reading: &[String], block: &[String]) -> bool {
    !reading.is_empty() && reading.len() < block.len()
}

#[cfg(test)]
mod tests {
    use super::{may_keep, top_gone, Rule};

    fn lines(l: &[&str]) -> Vec<String> {
        l.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn fork_a_stacked_blocks_top_line_gone_is_a_new_block_not_its_name_faded_out() {
        // (12-18's block 274, and Boobie's lines left when Zeek's had gone)
        let block = lines(&["Zeek: In Creole: Later!", "Boobie: Ay, driver, Rockridge. Take us over by", "North West 5th street."]);
        let left = lines(&["Boobie: Ay, driver, Rockridge. Take us over by", "North West 5th street."]);
        // the original's rule takes them for the block, its name faded: without "Zeek:" and "In Creole:", 0.91 alike
        let whole = block.join(" ");
        let rest = crate::speaker::without_name(&whole).expect("a name and a language tag");
        assert_eq!(rest, "Later! Boobie: Ay, driver, Rockridge. Take us over by North West 5th street.");
        assert!(crate::ocr::similar(rest, &left.join(" ")), "the original's rule matches the lines left");
        assert!(top_gone(&left, &block), "a line fewer: the top one gone");
        // a name faded out: its line still there, the rule as it was
        let faded = lines(&["In Creole: Later!", "Boobie: Ay, driver, Rockridge. Take us over by", "North West 5th street."]);
        assert!(!top_gone(&faded, &block));
        let one = lines(&["Zeek: In Creole: Later!"]);
        assert!(!top_gone(&lines(&["In Creole: Later!"]), &one));
        // an area whose lines don't stack (no lines kept): the original's rule
        assert!(!top_gone(&[], &[]));
        assert!(!top_gone(&[], &block));
        // a line come under the block: not this case
        assert!(!top_gone(&block, &left));
    }

    #[test]
    fn fork_a_stacked_blocks_top_line_gone_is_a_new_block_not_a_word_missed() {
        // (12-18's block 169: two security guards, and the bottom one's line left when the top one's had gone — the
        // original's words_dropped takes it for the block, its words 11 of the block's 20, in order, the same name)
        let block = lines(&["Security Guard: I'm will stomp your head wide open!", "Security Guard: You want a broken jaw? I'll give you one to go!"]);
        let left = lines(&["Security Guard: You want a broken jaw? I'll give you one to go!"]);
        assert!(top_gone(&left, &block), "a line fewer: the top one gone");
        // a word missed ("Boobie: yo!" of "Boobie: 'Ey, yo!"): its line still there, the rule as it was
        assert!(!top_gone(&lines(&["Boobie: yo!"]), &lines(&["Boobie: 'Ey, yo!"])));
        let missed = lines(&["Security Guard: I'm will stomp your head open!", "Security Guard: You want a broken jaw? I'll give you one to go!"]);
        assert!(!top_gone(&missed, &block));
    }

    #[test]
    fn fork_the_original_rules_as_they_were_off_an_xbox() {
        let block = lines(&["Zeek: In Creole: Later!", "Boobie: Ay, driver, Rockridge. Take us over by", "North West 5th street."]);
        let left = lines(&["Boobie: Ay, driver, Rockridge. Take us over by", "North West 5th street."]);
        crate::fork::xbox_pages::test_xbox(Some(true));
        for rule in [Rule::NameFaded, Rule::WordsDropped] {
            assert!(!may_keep(rule, &left, &block), "on an Xbox (the switch on, as by default): a new block");
            assert!(may_keep(rule, &block, &block), "its lines all there: the original's rule");
        }
        crate::fork::xbox_pages::test_xbox(Some(false));
        for rule in [Rule::NameFaded, Rule::WordsDropped] {
            assert!(may_keep(rule, &left, &block), "another source: the original's rule");
        }
        crate::fork::xbox_pages::test_xbox(None);
    }
}
