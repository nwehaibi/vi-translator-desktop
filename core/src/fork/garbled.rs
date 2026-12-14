//! A subtitle's misreading left out, on an Xbox (see FORK.md: «قراءة الحوار المشوهة»). Now and then the reader takes a
//! subtitle on a frame it can't read well (the line fading in, bright ground behind it) for other words: "staff Men be
//! Hey no" for "Staff Member: Hey, no", "J3 on Hey What gon ono" for "Jason: Hey. What's goin' on?". Read twice the
//! same, the original sends it to the translator like any new line, and its nonsense translation goes up for a moment
//! (12-12's session: three of the 58 lines sent). GTA VI's subtitles begin with the speaker's name and its colon, and
//! the reader keeps their marks: such a reading has lost both, its first word cut (a small letter first) or garbled (a
//! digit in it), the reader isn't sure of it and the memory doesn't know it. With this switch on (fork-settings.json:
//! `subtitles_misread_filter`, on by default) and the picture from an Xbox, a subtitle's reading with all of that is no
//! line on that pass: never sent, never a new line in place of the one up; the line is read again on the next frames.
//! The area still counts as having text then, as the original counts any reading: a line up isn't gone for a
//! misreading of it (with the quick clear's 70 ms it went down after one pass and came back on the next, a blink).
//! Never a reading the reader is sure of, one the memory knows, one with a name's colon or any mark, or one whose first
//! word is whole ("Locals Yo shut up Shut up" kept: a line some sessions read no better). Off, or any other source: the
//! original's way.

use std::sync::atomic::{AtomicBool, Ordering};

static ON: AtomicBool = AtomicBool::new(true);

/// The switch, as fork-settings.json has it (at the start, and whenever it's changed).
pub fn set_on(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// The subtitles' reading `text` (`stacks`: the area's lines stack up; `sure`: the reader's own verdict) a misreading
/// to leave out (`known`: the memory knows it, asked last, only of a reading that looks like one).
pub fn misread(stacks: bool, sure: bool, text: &str, known: impl FnOnce(&str) -> bool) -> bool {
    stacks && ON.load(Ordering::Relaxed) && super::xbox_pages::on_xbox() && looks_misread(sure, text) && !known(text)
}

/// The marks a subtitle has (a name's colon, the sentence's marks, an apostrophe).
const MARKS: [char; 10] = ['.', ',', '!', '?', ';', ':', '\'', '’', '"', '…'];

fn looks_misread(sure: bool, text: &str) -> bool {
    let Some(first) = text.split_whitespace().next() else { return false };
    !sure
        && !text.contains(MARKS)
        && (first.chars().next().is_some_and(char::is_lowercase) || first.chars().any(|c| c.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::looks_misread;

    #[test]
    fn fork_a_subtitle_misread_without_its_name_marks_or_whole_first_word_is_left_out_a_real_line_never() {
        // (12-12's three misreadings, the reader not sure of them)
        for t in ["staff Men be Hey no", "J3 on Hey What gon ono", "da o Yeah fuck you come on"] {
            assert!(looks_misread(false, t), "{t}");
        }
        // (the lines read with their name's colon or a mark, cut or not; a reading the reader is sure of)
        for t in ["taff Member: Bro. employees only. You gotta go", "ason: Yeah fuck you, come on!", "Staff Member: Hey, no", "Nagrant: Hmph... How do l..."] {
            assert!(!looks_misread(false, t), "{t}");
        }
        assert!(!looks_misread(true, "staff Men be Hey no"), "the reader sure of it");
        // (a whole first word: real lines some sessions read no better, their marks lost)
        for t in ["Locals Yo shut up Shut up", "Locals Okay Literally pathet c", "Jason Shut up", "What was hat", "St a ge Shut up", "PICK UP LOOT"] {
            assert!(!looks_misread(false, t), "{t}");
        }
        assert!(!looks_misread(false, ""));
    }

    #[test]
    fn fork_a_misreading_is_left_out_only_on_an_xbox_with_the_switch_on_and_the_memory_not_knowing_it() {
        let misread = |stacks, known: bool| super::misread(stacks, false, "staff Men be Hey no", |_| known);
        crate::fork::xbox_pages::test_xbox(Some(true));
        assert!(misread(true, false));
        assert!(!misread(true, true), "the memory knows it");
        assert!(!misread(false, false), "not the subtitles");
        crate::fork::xbox_pages::test_xbox(Some(false));
        assert!(!misread(true, false), "another source");
        crate::fork::xbox_pages::test_xbox(None);
    }

    /// The engine itself, on an Xbox with the quick clear on too (fork/quick_clear.rs: a subtitle gone after Clear
    /// after's 70 ms): a misreading of the line up, now and then among its readings, neither goes up nor takes the line
    /// down. (The original keeps a line up while its area has any text, a misreading too; left out, the misreading
    /// still counts as text there — else the line went down after one pass and came back on the next, a blink.)
    #[test]
    fn fork_a_misreading_of_the_line_up_neither_goes_up_nor_takes_it_down_with_the_quick_clear_on() {
        // (the reader's passes are the measurement log's figures of each second, the whole process's: one at a time with
        // its tests, as theirs count only their own passes)
        let _g = crate::fork::linelog::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use crate::config::Config;
        use crate::engine::{self, AreaRead, Context, Input};
        use crate::live::Live;
        use crate::memory::Memory;
        use crate::ocr::{Crop, Word};
        use crate::{Paths, Sink};
        use std::collections::HashMap;
        use std::sync::{Arc, Mutex};
        use std::time::{Duration, Instant};

        const LINE: &str = "Meet me at the docks.";
        const ARABIC: &str = "قابلني عند الأرصفة.";
        const MISREAD: &str = "eet ne ai tne dacks";

        /// What the app was told to show: (area, English, translation) of each "translation" event.
        #[derive(Default)]
        struct Shown(Mutex<Vec<(String, String, String)>>);
        impl Sink for Shown {
            fn emit(&self, event: &str, payload: serde_json::Value) {
                if event == "translation" {
                    let text: String = payload["segments"].as_array().map(|s| s.iter().filter_map(|seg| seg[0].as_str()).collect()).unwrap_or_default();
                    self.0.lock().unwrap().push((payload["area"].as_str().unwrap_or("").to_string(), payload["en"].as_str().unwrap_or("").to_string(), text));
                }
            }
        }

        let dir = std::env::temp_dir().join(format!("vit-fork-garbled-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = Paths { data: dir.join("data"), db: dir.join("db"), config: dir.join("config.json") };
        std::fs::create_dir_all(&paths.data).unwrap();
        std::fs::create_dir_all(&paths.db).unwrap();
        let mut memory = Memory::load(paths.db.clone(), "ar");
        memory.put(LINE, &vec![(ARABIC.to_string(), None)], "reviewed");
        assert!(!memory.knows(MISREAD), "a misreading the memory doesn't know");
        // (the user's timing: 16 / 0 / 70)
        let mut cfg = Config::default();
        cfg.timing_custom = Some(true);
        (cfg.interval_ms, cfg.stable_ms, cfg.clear_after_ms) = (16, 0, 70);
        assert_eq!(cfg.timing().2, 70);
        let area = cfg.areas.iter().find(|a| a.id == "subtitles").expect("the subtitles' area").clone();
        assert!(cfg.fx(&area.id).stacks(&area.id), "the subtitles' lines stack up");
        let shown = Arc::new(Shown::default());
        let ctx = Context { cfg: Arc::new(Mutex::new(cfg)), live: Arc::new(Live::default()), memory: Arc::new(Mutex::new(memory)), sink: shown.clone(), paths };
        // (the area as the host reads it: its crop, the line centred at its bottom, GTA VI's line 1)
        let (w, h) = (1920u32, 1080u32);
        let crop = Crop::from_frame(&vec![0u8; (w * h * 4) as usize], w, h, area.x, area.y, area.w, area.h).expect("the area's crop");
        let words_of = |text: &str| -> Vec<Word> {
            let ws: Vec<&str> = text.split(' ').collect();
            let (ww, lh) = (crop.w as f64 * 0.05, 24.0);
            let start = crop.w as f64 / 2.0 - ww * ws.len() as f64 / 2.0;
            ws.iter()
                .enumerate()
                .map(|(i, t)| Word { text: t.to_string(), rect: ((start + i as f64 * ww) as u32, (crop.h as f64 - lh * 1.5) as u32, (ww * 0.9) as u32, lh as u32), line: 0 })
                .collect()
        };
        let read = |text: Option<(&str, bool)>| {
            let mut reads = HashMap::new();
            if let Some((t, sure)) = text {
                reads.insert("subtitles".to_string(), AreaRead { crop: Crop { w: crop.w, h: crop.h, rgba: crop.rgba.clone() }, words: words_of(t), sure });
            }
            Input::Areas { w, h, reads }
        };
        crate::fork::xbox_pages::test_xbox(Some(true));
        let mut reader = engine::start(ctx);
        let subs = |s: &Arc<Shown>| s.0.lock().unwrap().iter().filter(|(a, _, _)| a == "subtitles").cloned().collect::<Vec<_>>();
        // (the line up until its translation is shown)
        let start = Instant::now();
        while !subs(&shown).iter().any(|(_, _, t)| t == ARABIC) {
            assert!(start.elapsed() < Duration::from_secs(20), "the line's translation never shown: {:?}", subs(&shown));
            let _ = reader.step(read(Some((LINE, true))));
            std::thread::sleep(Duration::from_millis(100));
        }
        let up = subs(&shown).len();
        // (a pass every 100 ms, the user's capture: the line, misread on every third, for 1.2 s)
        for i in 0..12 {
            let _ = reader.step(read(Some(if i % 3 == 1 { (MISREAD, false) } else { (LINE, true) })));
            std::thread::sleep(Duration::from_millis(100));
        }
        std::thread::sleep(Duration::from_millis(200));
        let after = subs(&shown)[up..].to_vec();
        assert!(after.iter().all(|(_, en, t)| !t.is_empty() && !en.contains("dacks")), "the line taken down, or the misreading up: {after:?}");
        // (the line gone: down after Clear after, the quick clear's)
        let gone = Instant::now();
        while !subs(&shown).last().is_some_and(|(_, _, t)| t.is_empty()) {
            assert!(gone.elapsed() < Duration::from_secs(5), "the line never taken down: {:?}", subs(&shown));
            let _ = reader.step(read(None));
            std::thread::sleep(Duration::from_millis(100));
        }
        crate::fork::xbox_pages::test_xbox(None);
        drop(reader);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
