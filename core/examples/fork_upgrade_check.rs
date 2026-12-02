//! This copy's tool (see FORK.md: "الانتقال إلى 2.0.3"): the move from this copy's 1.6.5 to its 2.0.3 and back, on a
//! made-up data folder (never the player's own): the same file built with each version's core (it uses only what both
//! have), each step run by its own version, as the app does at its start and when it saves:
//! - `make <dir>` (1.6.5): the settings as the player has them — Capture 12, Preview 60, Reading interval 16, Text
//!   stability 0, Clear after 70, their own timing, 4K off — this copy's switches as they set them, and a memory;
//! - `use <dir>` (2.0.3): the settings loaded as the app loads them at its start (saved again when the version moved a
//!   default, as the app does), saved again as after a change; this copy's switches read and saved; the memory read,
//!   and lines translated after the update kept in it;
//! - `back <dir>` (1.6.5 again): the timing, the switches, the memory's lines from before and from after the update.
//! Each step says what it found and exits 1 when anything isn't as it was.
//!
//! cargo run --release --manifest-path core/Cargo.toml --example fork_upgrade_check -- make|use|back <dir>
use std::path::{Path, PathBuf};

use vi_translator_core::config::Config;
use vi_translator_core::fork::settings;
use vi_translator_core::memory::Memory;

/// The player's timing, as they set it (FORK.md: the approved values) and the frame rates with it.
const TIMING: (u32, u32, u64, u64, u64) = (12, 60, 16, 0, 70);
/// Lines in the memory before the update, and lines translated after it.
const BEFORE: [(&str, &str); 3] = [("Meet me at the docks.", "قابلني عند الأرصفة."), ("Get in the car.", "اركب السيارة."), ("Lose the cops.", "تخلّص من الشرطة.")];
const AFTER: [(&str, &str); 2] = [("You're late again.", "تأخرت مرة أخرى."), ("Drive to the marina.", "قد إلى المرسى.")];

fn seg(t: &str) -> Vec<(String, Option<String>)> {
    vec![(t.to_string(), None)]
}

struct Check(u32);
impl Check {
    fn that(&mut self, ok: bool, what: String) {
        println!("{} {what}", if ok { "ok  " } else { "FAIL" });
        if !ok {
            self.0 += 1;
        }
    }
}

fn timing_of(c: &Config) -> String {
    let (i, s, a) = c.timing();
    format!(
        "capture {} · preview {} · interval {} · stability {} · clear after {} (in use {i}/{s}/{a}) · own timing {:?} · 4K {} · defaults {}",
        c.capture_fps, c.preview_fps, c.interval_ms, c.stable_ms, c.clear_after_ms, c.timing_custom, c.picture_4k, c.defaults_version
    )
}

fn timing_kept(c: &Config) -> bool {
    let (cap, prev, i, s, a) = TIMING;
    c.capture_fps == cap && c.preview_fps == prev && c.timing_custom == Some(true) && !c.picture_4k && c.timing() == (i, s, a) && (c.interval_ms, c.stable_ms, c.clear_after_ms) == (i, s, a)
}

fn switches_kept(s: &settings::ForkSettings) -> bool {
    s.line_log && s.line_log_mb == 16 && s.evidence && s.xbox_pages && s.xbox_prompts && s.xbox_vehicle && !s.xbox_fixes_off && !s.install_upstream_updates && !s.xbox_picture_1080
}

fn memory_has(m: &Memory, lines: &[(&str, &str)]) -> Vec<String> {
    lines.iter().filter(|(en, ar)| m.get(en, &[], &[]).map(|(segs, _)| segs.iter().map(|s| s.0.as_str()).collect::<String>()) != Some(ar.to_string())).map(|(en, _)| en.to_string()).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(step), Some(dir)) = (args.first(), args.get(1)) else {
        eprintln!("usage: fork_upgrade_check make|use|back <dir>");
        std::process::exit(2);
    };
    let dir = PathBuf::from(dir);
    let config = dir.join("config.json");
    let memory = dir.join("memory");
    let mut check = Check(0);
    match step.as_str() {
        "make" => {
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&memory).expect("the folder");
            let mut c = Config::default();
            let (cap, prev, i, s, a) = TIMING;
            (c.capture_fps, c.preview_fps, c.interval_ms, c.stable_ms, c.clear_after_ms) = (cap, prev, i, s, a);
            c.timing_custom = Some(true);
            c.picture_4k = false;
            c.target_lang = "ar".into();
            c.save(&config).expect("saved");
            let mut f = settings::load(&dir);
            (f.line_log, f.line_log_mb, f.evidence, f.xbox_pages, f.xbox_prompts, f.xbox_vehicle) = (true, 16, true, true, true, true);
            settings::save(f).expect("switches saved");
            {
                let mut m = Memory::load(memory.clone(), "ar");
                for (en, ar) in BEFORE {
                    m.put(en, &seg(ar), "local");
                }
            }
            let c = Config::load(&config);
            check.that(timing_kept(&c), format!("1.6.5 made the settings: {}", timing_of(&c)));
            check.that(switches_kept(&settings::load(&dir)), "1.6.5 made this copy's switches".into());
            let missing = memory_has(&Memory::load(memory.clone(), "ar"), &BEFORE);
            check.that(missing.is_empty(), format!("1.6.5 made the memory ({} lines; missing {missing:?})", BEFORE.len()));
        }
        "use" => {
            // (the app at its start: loaded, and saved when the version moved one of its defaults)
            let c = Config::load(&config);
            let moved = c.defaults_moved;
            if moved {
                c.save(&config).expect("saved at the start");
            }
            check.that(timing_kept(&c), format!("2.0.3 loaded the settings (a default moved: {moved}): {}", timing_of(&c)));
            // (and saved again, as after a change in the window)
            c.save(&config).expect("saved");
            let c = Config::load(&config);
            check.that(timing_kept(&c), format!("2.0.3 saved them again: {}", timing_of(&c)));
            let f = settings::load(&dir);
            check.that(switches_kept(&f), format!("2.0.3 read this copy's switches as they were: {f:?}"));
            settings::save(f).expect("switches saved");
            check.that(switches_kept(&settings::load(&dir)), "2.0.3 saved them as they were".into());
            {
                let mut m = Memory::load(memory.clone(), "ar");
                let missing = memory_has(&m, &BEFORE);
                check.that(missing.is_empty(), format!("2.0.3 reads the memory from before (missing {missing:?})"));
                for (en, ar) in AFTER {
                    m.put(en, &seg(ar), "local");
                }
            }
            let missing = memory_has(&Memory::load(memory.clone(), "ar"), &AFTER);
            check.that(missing.is_empty(), format!("2.0.3 kept the lines translated after the update (missing {missing:?})"));
        }
        "back" => {
            let c = Config::load(&config);
            if c.defaults_moved {
                c.save(&config).expect("saved at the start");
            }
            check.that(timing_kept(&c), format!("back on 1.6.5, the settings: {}", timing_of(&c)));
            check.that(switches_kept(&settings::load(&dir)), "back on 1.6.5, this copy's switches as they were".into());
            let m = Memory::load(memory.clone(), "ar");
            let (before, after) = (memory_has(&m, &BEFORE), memory_has(&m, &AFTER));
            check.that(before.is_empty(), format!("back on 1.6.5, the lines from before the update (missing {before:?})"));
            check.that(after.is_empty(), format!("back on 1.6.5, the lines translated on 2.0.3 (missing {after:?})"));
        }
        _ => {
            eprintln!("usage: fork_upgrade_check make|use|back <dir>");
            std::process::exit(2);
        }
    }
    let _ = Path::new(&dir);
    if check.0 > 0 {
        println!("{} failed", check.0);
        std::process::exit(1);
    }
}
