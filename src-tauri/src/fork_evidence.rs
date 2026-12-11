//! fork: the evidence recorder (see FORK.md: "أدوات التشخيص"; the core's fork/evidence.rs). While its switch is on
//! (fork-settings.json: `evidence`, off by default), the frames the app read in the last few seconds are kept in
//! memory — the captured frames themselves, about three a second, no copy — with every state the TVs are sent.
//! A moment marked (the app's button, the home-network page's 🚩) saves them, and those of the 2 s after it, in a
//! folder of its own:
//!
//!   <data folder>\fork-evidence\<session>\<NN>_<HH-MM-SS>_<who>\
//!     frame_<unix ms>_<seq>.png   each frame as the app read it (the picture the reading got, after any cut)
//!     tv_states.json              each state the TVs were sent around the moment: when (Unix ms), and all of it —
//!                                 the TV page draws it again exactly (with its icons, avatars and emojis)
//!     note.json                   when, who marked it, the frames' list, the source and this copy's switches
//!
//! The three pictures of a moment are then told apart and lined up by the time: the Xbox's own screenshot (the
//! console's clock), the frame the app read (`frame_…`), and what the TV drew (`tv_states.json`, drawn again by the
//! TV page). Nothing of this changes what the app reads, translates or shows.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::{AppHandle, Emitter};
use vi_translator_core::config::Config;
use vi_translator_core::fork::{evidence, linelog, settings};

use crate::capture::{FrameData, Shared};

/// Frames kept before a moment, and saved after it.
const BEFORE_MS: u64 = 5000;
const AFTER_MS: u64 = 2000;
/// One frame kept every so often (about three a second).
const FRAME_EVERY_MS: u64 = 300;
/// States kept (a state can stay up long before the moment: the last one before the frames is kept too).
const STATES_MS: u64 = 15000;
/// Two moments marked at least this far apart (a tap twice is one moment).
const MARK_GAP_MS: u64 = 3000;

#[derive(Default)]
struct Recorder {
    frames: VecDeque<(u64, Arc<FrameData>)>,
    states: VecDeque<(u64, Value)>,
    last_state: String,
    last_seq: u64,
    last_frame_at: u64,
    session: Option<PathBuf>,
    /// Moments marked, waiting for the frames after them: when, its number, who, its folder.
    pending: Vec<(u64, u64, String, PathBuf)>,
    last_mark: u64,
}

fn now_ms() -> u64 {
    linelog::unix_ms()
}

/// "HH-MM-SS" (UTC, as the log's times) of a Unix ms time.
fn clock(ms: u64) -> String {
    let s = (ms / 1000) % 86_400;
    format!("{:02}-{:02}-{:02}", s / 3600, (s / 60) % 60, s % 60)
}

/// Who marked a moment, as a folder name's part.
fn tag(who: &str) -> String {
    who.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).take(24).collect()
}

impl Recorder {
    fn clear(&mut self) {
        self.frames.clear();
        self.states.clear();
        self.last_state.clear();
        self.last_seq = 0;
    }

    /// Keep this frame (if it's new and one is due) and this state (if it changed), and let old ones go.
    fn tick(&mut self, now: u64, frame: Option<Arc<FrameData>>, state: Option<Value>) {
        if let Some(f) = frame.filter(|f| f.seq != self.last_seq && now.saturating_sub(self.last_frame_at) >= FRAME_EVERY_MS) {
            self.last_seq = f.seq;
            self.last_frame_at = now;
            self.frames.push_back((now, f));
        }
        if let Some(s) = state {
            let text = s.to_string();
            if text != self.last_state {
                self.last_state = text;
                self.states.push_back((now, s));
            }
        }
        // (frames as far back as a moment waiting for its after-frames needs, or the usual 5 s)
        let keep_from = self.pending.iter().map(|p| p.0.saturating_sub(BEFORE_MS)).min().unwrap_or(u64::MAX).min(now.saturating_sub(BEFORE_MS));
        while self.frames.front().is_some_and(|(t, _)| *t < keep_from) {
            self.frames.pop_front();
        }
        // (states: the last one before the window stays, the one up then)
        let states_from = now.saturating_sub(STATES_MS).min(keep_from);
        while self.states.len() > 1 && self.states.get(1).is_some_and(|(t, _)| *t < states_from) {
            self.states.pop_front();
        }
    }

    /// A moment marked now by `who`: its number, or why not.
    fn mark(&mut self, now: u64, who: &str, base: &Path) -> Result<(u64, PathBuf), String> {
        if self.last_mark != 0 && now.saturating_sub(self.last_mark) < MARK_GAP_MS {
            return Err("a moment was marked less than 3 s ago".into());
        }
        self.last_mark = now;
        let session = self.session.get_or_insert_with(|| base.join(crate::debug_frames::timestamp())).clone();
        let n = evidence::next_mark();
        let dir = session.join(format!("{n:02}_{}_{}", clock(now), tag(who)));
        self.pending.push((now, n, who.to_string(), dir.clone()));
        Ok((n, dir))
    }

    /// The moments whose after-frames are in: taken out, with their frames and states.
    fn due(&mut self, now: u64) -> Vec<Moment> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < self.pending.len() {
            if now < self.pending[i].0 + AFTER_MS {
                i += 1;
                continue;
            }
            let (at, n, who, dir) = self.pending.remove(i);
            let (from, to) = (at.saturating_sub(BEFORE_MS), at + AFTER_MS);
            let frames: Vec<_> = self.frames.iter().filter(|(t, _)| *t >= from && *t <= to).cloned().collect();
            // (the state up when the frames start, and every one after it)
            let first = self.states.iter().rposition(|(t, _)| *t <= from).unwrap_or(0);
            let states: Vec<_> = self.states.iter().skip(first).filter(|(t, _)| *t <= to).cloned().collect();
            out.push(Moment { at, n, who, dir, frames, states });
        }
        out
    }
}

struct Moment {
    at: u64,
    n: u64,
    who: String,
    dir: PathBuf,
    frames: Vec<(u64, Arc<FrameData>)>,
    states: Vec<(u64, Value)>,
}

/// Save a moment's evidence in its folder (on a thread of its own: PNGs take a moment).
fn save(m: &Moment, source: &str) -> anyhow::Result<usize> {
    std::fs::create_dir_all(&m.dir)?;
    let mut frames = Vec::new();
    for (t, f) in &m.frames {
        // (when the frame was captured, while the measurement log is on: the time the log has for it)
        let captured = linelog::captured_of(f.seq);
        let file = format!("frame_{}_{}.png", captured.unwrap_or(*t), f.seq);
        crate::debug_frames::save_png_fast(f, &m.dir.join(&file))?;
        frames.push(json!({ "file": file, "kept_unix_ms": t, "captured_unix_ms": captured, "seq": f.seq, "w": f.w, "h": f.h }));
    }
    let states: Vec<Value> = m.states.iter().map(|(t, s)| json!({ "unix_ms": t, "utc": linelog::utc_stamp(*t), "state": s })).collect();
    std::fs::write(m.dir.join("tv_states.json"), serde_json::to_vec(&states)?)?;
    let note = json!({
        "n": m.n, "by": m.who, "marked_unix_ms": m.at, "marked_utc": linelog::utc_stamp(m.at),
        "frames": frames, "states": states.len(),
        "source": linelog::source_kind(source),
        "app": env!("CARGO_PKG_VERSION"),
        "fork_settings": settings::get(),
        "about": "frame_*.png: each frame as the app read it; tv_states.json: each state the TVs were sent (when, and all of it); the Xbox's own screenshots and photos of the TV are lined up with them by the time (Unix ms, UTC)",
    });
    std::fs::write(m.dir.join("note.json"), serde_json::to_vec_pretty(&note)?)?;
    Ok(frames.len())
}

/// The folder the evidence goes to (in the data folder: next to the measurement log's `lines`).
pub fn folder(data_dir: &Path) -> PathBuf {
    data_dir.join("fork-evidence")
}

/// The recorder: its thread, and the core's marker (the app's button and the home-network page's 🚩 mark through it).
pub fn start(app: AppHandle, cfg: Arc<Mutex<Config>>, shared: Arc<Shared>, data_dir: PathBuf) {
    let rec = Arc::new(Mutex::new(Recorder::default()));
    let base = folder(&data_dir);
    {
        let (rec, base) = (rec.clone(), base.clone());
        evidence::set_marker(Some(Box::new(move |who: &str| rec.lock().unwrap().mark(now_ms(), who, &base).map(|(n, _)| n))));
    }
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(100));
        if !evidence::on() {
            let mut r = rec.lock().unwrap();
            if !r.frames.is_empty() || !r.states.is_empty() {
                r.clear();
            }
            continue;
        }
        let t = Instant::now();
        let mut state = vi_translator_core::live::overlay_state(&cfg, &shared.live);
        // (the help box's translation as the TVs are given it: on the latest frame, #32)
        vi_translator_core::fork::help_fix::into_state(&mut state);
        let now = now_ms();
        let moments = {
            let mut r = rec.lock().unwrap();
            r.tick(now, shared.latest(), Some(state));
            r.due(now)
        };
        let source = cfg.lock().unwrap().window_title.clone();
        for m in moments {
            let app = app.clone();
            let source = source.clone();
            std::thread::spawn(move || {
                let r = save(&m, &source);
                let dir = m.dir.display().to_string();
                match r {
                    Ok(frames) => {
                        linelog::emit("evidence_saved", json!({ "n": m.n, "frames": frames, "states": m.states.len(), "folder": dir }));
                        let _ = app.emit("fork-evidence", json!({ "n": m.n, "frames": frames, "folder": dir }));
                    }
                    Err(e) => {
                        let _ = app.emit("fork-evidence", json!({ "n": m.n, "error": format!("{e:#}"), "folder": dir }));
                    }
                }
            });
        }
        // (its own cost, kept small: a state built and compared ten times a second)
        let _ = t.elapsed();
    });
}

/// Beside a frame the original's frame saver keeps (debug_frames.rs, "Save frames to disk"): the state the TVs
/// were sent then, with when — "<stem>_tv.json" (the saver's own "<stem>.json" has the areas and the page only).
pub fn beside_saved_frame(cfg: &Mutex<Config>, shared: &Shared, folder: &Path, stem: &str, frame: &FrameData) {
    let now = now_ms();
    let mut state = vi_translator_core::live::overlay_state(cfg, &shared.live);
    vi_translator_core::fork::help_fix::into_state(&mut state);
    let note = json!({
        "unix_ms": now, "utc": linelog::utc_stamp(now), "seq": frame.seq, "captured_unix_ms": linelog::captured_of(frame.seq),
        "state": state,
    });
    let _ = std::fs::write(folder.join(format!("{stem}_tv.json")), serde_json::to_vec(&note).unwrap_or_default());
}

/// The app's button: a moment marked now.
#[tauri::command]
pub fn fork_evidence_mark(webview: tauri::Webview) -> Result<u64, String> {
    crate::main_only(&webview)?;
    evidence::mark("app")
}

/// Open the evidence folder.
#[tauri::command]
pub fn fork_open_evidence_folder(webview: tauri::Webview) -> Result<String, String> {
    crate::main_only(&webview)?;
    let dir = folder(&crate::data_dir());
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    crate::debug_frames::open_folder(&dir).map_err(|e| e.to_string())?;
    Ok(dir.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(seq: u64) -> Arc<FrameData> {
        Arc::new(FrameData { w: 4, h: 2, rgba: vec![seq as u8; 32], seq })
    }

    #[test]
    fn fork_a_moment_keeps_the_frames_around_it_and_the_states_up_then() {
        let mut r = Recorder::default();
        let base = std::env::temp_dir().join("fork-evidence-test");
        let t0 = 1_000_000u64;
        // 10 s of frames, one every 100 ms (a new one each time), a state change every 2 s
        for i in 0..100u64 {
            let t = t0 + i * 100;
            r.tick(t, Some(frame(i + 1)), Some(json!({ "n": i / 20 })));
            if i == 70 {
                assert!(r.mark(t, "phone", &base).is_ok());
                // (a second tap right after: the same moment)
                assert!(r.mark(t + 500, "phone", &base).is_err());
            }
            for m in r.due(t) {
                let at = t0 + 70 * 100;
                assert_eq!(m.at, at);
                assert!(m.frames.iter().all(|(ft, _)| *ft >= at - BEFORE_MS && *ft <= at + AFTER_MS));
                // (about three a second, over the 7 s)
                assert!((18..=26).contains(&m.frames.len()), "{}", m.frames.len());
                // the state up when the frames start (changed at 2 s, 4 s, 6 s …) and each one after
                assert_eq!(m.states.first().unwrap().1["n"], 1, "{:?}", m.states);
                assert!(m.states.iter().any(|(_, s)| s["n"] == 4));
                assert!(m.dir.to_string_lossy().contains("_phone"));
                return;
            }
        }
        panic!("the moment was never saved");
    }

    #[test]
    fn fork_without_moments_only_the_last_seconds_are_kept() {
        let mut r = Recorder::default();
        for i in 0..200u64 {
            r.tick(i * 100, Some(frame(i + 1)), Some(json!(i)));
        }
        assert!(r.frames.len() <= (BEFORE_MS / FRAME_EVERY_MS + 2) as usize, "{}", r.frames.len());
        assert!(r.states.len() <= (STATES_MS / 100 + 2) as usize);
        // the same frame again (no new one captured): not kept twice
        let last = r.frames.back().unwrap().1.clone();
        r.tick(20_400, Some(last.clone()), None);
        assert_eq!(r.frames.iter().filter(|(_, f)| f.seq == last.seq).count(), 1);
        // switched off: nothing kept
        r.clear();
        assert!(r.frames.is_empty() && r.states.is_empty());
    }
}
