//! fork: the measurement tools (Phases 0.2 and 0.3 of the fork's plan; see FORK.md). Command line only;
//! nothing here runs in the app itself.
//!
//! - `--replay-video <video> [--fps 30] [--rate 1.0] [--tail 5] [--engine <id>] [--gold gold.json]
//!   [--report report.json] [--data <folder>] [--db <folder>] [--work <folder>]`: the video played
//!   through the app's own reading, as if it were captured live (frames at their own pace, the reading
//!   taking the newest one, the app's timing, translator and presenter), with the measurement log
//!   collecting every line's way. On a working copy of the app's data and translation memory (or of the
//!   folders given: a frozen copy, for runs to compare): the originals are only read, never changed. The
//!   cached downloads (shared translations, layout words) are used as the app uses them; nothing is
//!   downloaded. With `--gold`, measured against the lines really on screen. With `--sampler <folder>`, the dialogue
//!   sampler on (fork_sampler.rs), its session in that folder: what it costs the reading, measured.
//! - `--replay-frames <timeline.json>` in place of `--replay-video`: saved frames played the same way, each at its own
//!   size and on screen for its own time (`{"frames": [{"file", "at_ms"}…], "end_ms"}`, see `Timeline`), the capture
//!   taking whatever is on screen at Capture FPS; the run starts once the reading is ready. A `replay_frame` event
//!   each time the captures take another saved frame.
//! - `--tv <file>` with either: the app's own TV server too, a TV paired with a key made up for the run, and the
//!   TV page's address written to `<file>` for a browser to open (the run waits up to `--tv-wait` seconds, 60, for the
//!   page's first drawing, and writes `<file>.done` when it's over): what the app sends the TV and when the page says
//!   it drew it (`tv_state`, `tv_sent`, `tv_drawn`) in the run's events — the whole way, to the TV's drawing.
//! - Either reads with the game pages' reader (PaddleOCR) as the app does — what the app reads with it on the PC: the
//!   map's cards and place box, the instructions, the help box, the phone — when its models are in `--paddle <folder>`
//!   (else the data folder's `ocr-models/pp-ocrv6-medium`); nothing is downloaded. Without them, the system's reader
//!   reads those too (`replay_reader` in the events says which). `--paddle-slow <k>`: each of its reads `k` times as
//!   long, waited on the reading's thread — a slower computer's PaddleOCR (see `SlowPaddle`).
//! - `--evaluate <events.jsonl> --gold gold.json [--report report.json]`: the same measurement of a log
//!   written before (a replay's events, or the app's own lines.log from a recorded session, with
//!   `--start <video start, Unix ms>`).
//! - `--gold-draft <video> --out draft.json [--fps 10]`: a first draft of the reference: every line read
//!   in the enabled areas, with when it was on screen — short lines included — to check by hand.
//! - `--advise [<log, any part of a session, or a folder>] [--tz +3] [--out <folder>]`: the log's analyzer
//!   (core: fork::advise): the sync of the Arabic with the English, lines lost and why, misreadings,
//!   flicker, and advice on the five timing settings with how sure each is; written as advice-ar.txt,
//!   advice.json and lines-review.csv. Without a log: the app's sessions folder.
//!
//! The reference (gold.json): a list of {id, area, start_ms, end_ms, text, short?} in the video's time.
//! A line counts as detected when a reading of it (≥ 85 % alike, as a part of a stacked block too) was
//! seen while it was up (from 200 ms before to 2.5 s after); translated when its line got a translation;
//! shown when that translation was up for at least `--min-visible` ms (300).

use std::collections::{BTreeMap, HashMap};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Value, json};
use vi_translator_core::config::{self, Config};
use vi_translator_core::engine::{self, Context, Input};
use vi_translator_core::fork::linelog;
use vi_translator_core::frame::FrameData;
use vi_translator_core::live::Live;
use vi_translator_core::memory::Memory;
use vi_translator_core::ocr::{self, Crop, Ocr};
use vi_translator_core::{NoSink, Paths, Sink, sync};

use crate::ocr_engine::PlatformOcr;

/// The fork's measurement commands: Some(exit code) when one was given.
pub fn cli(args: &[String]) -> Option<i32> {
    // `--fork-new-translations` / `--fork-merge-translations`: the lines translated during an isolated trial, for review, and into a memory only when asked (fork_isolated.rs)
    if let Some(code) = crate::fork_isolated::cli(args) {
        return Some(code);
    }
    // `--fork-dialogue-reference` / `--fork-dialogue-report`: the dialogue samples' reference, and a session measured against it (fork_dialogue.rs)
    if let Some(code) = crate::fork_dialogue::cli(args) {
        return Some(code);
    }
    // `--fork-xbox-layer`, with the original's own tools (`--read-pages <folder> [--paddle] [--full]`): the game's pages
    // read as the app reads them on an Xbox — this copy's layer on, an Xbox the source — to compare a script with it and
    // without it on the same saved frames (then on to the original's tool)
    if args.iter().any(|a| a == "--fork-xbox-layer") {
        vi_translator_core::fork::xbox_pages::set_switch(true);
        vi_translator_core::fork::xbox_pages::follow("xbox:probe");
    }
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let num = |name: &str, def: f64| opt(name).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite() && *v > 0.0).unwrap_or(def);
    let finish = |r: anyhow::Result<()>| match r {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("error: {e:#}");
            1
        }
    };
    // `--fork-hud <frames>… [--paddle <folder>]`, `--fork-hud-steps <frames>… [--paddle <folder>]`: this copy's own
    // overlays on Xbox (fork/hud.rs) on saved frames (a folder's, or files): what's read, and what each pass costs
    for (flag, steps) in [("--fork-hud", false), ("--fork-hud-steps", true)] {
        if args.iter().any(|a| a == flag) {
            let files = frame_files(args.iter().skip_while(|a| *a != flag).skip(1).take_while(|a| !a.starts_with("--")));
            if files.is_empty() {
                eprintln!("usage: {flag} <frame.png|jpg|folder>... [--paddle <folder>]");
                return Some(2);
            }
            if let Some(dir) = opt("--paddle") {
                start_page_reader(Path::new(&dir));
            }
            return Some(finish(if steps { hud_steps(&files) } else { hud_probe(&files) }));
        }
    }
    let source = opt("--replay-video").map(Source::Video).or_else(|| opt("--replay-frames").map(|t| Source::Frames(PathBuf::from(t))));
    if let Some(source) = source {
        let sets = match settings_given(args) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("error: {e:#}");
                return Some(2);
            }
        };
        let o = ReplayOptions {
            fps: opt("--fps").and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite() && *v > 0.0),
            sets,
            rate: num("--rate", 1.0),
            tail_s: num("--tail", 5.0),
            engine: opt("--engine"),
            gold: opt("--gold").map(PathBuf::from),
            report: opt("--report").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("replay-report.json")),
            work: opt("--work").map(PathBuf::from),
            data: opt("--data").map(PathBuf::from).unwrap_or_else(crate::data_dir),
            db: opt("--db").map(PathBuf::from).unwrap_or_else(crate::db_dir),
            min_visible_ms: num("--min-visible", 300.0) as u64,
            sampler: opt("--sampler").map(PathBuf::from),
            tv: opt("--tv").map(PathBuf::from),
            tv_wait_s: num("--tv-wait", 60.0),
            paddle: opt("--paddle").map(PathBuf::from),
            paddle_slow: num("--paddle-slow", 1.0),
        };
        return Some(finish(replay(&source, &o)));
    }
    if let Some(events) = opt("--evaluate") {
        let Some(gold) = opt("--gold") else {
            eprintln!("usage: --evaluate <events.jsonl> --gold gold.json [--report report.json] [--start <Unix ms>] [--rate 1]");
            return Some(2);
        };
        let report = opt("--report").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("evaluation.json"));
        let start = opt("--start").and_then(|v| v.parse::<u64>().ok());
        return Some(finish(evaluate_files(Path::new(&events), Path::new(&gold), &report, start, num("--rate", 1.0), num("--min-visible", 300.0) as u64)));
    }
    if let Some(plan) = opt("--sweep") {
        let out = opt("--out-dir").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("sweep"));
        return Some(finish(sweep(Path::new(&plan), &out)));
    }
    if let Some(log) = opt("--summarize") {
        let report = opt("--report").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("session-summary.json"));
        let (from, to) = (opt("--from").and_then(|v| v.parse::<u64>().ok()), opt("--to").and_then(|v| v.parse::<u64>().ok()));
        return Some(finish(summarize(Path::new(&log), from, to, &report)));
    }
    if args.iter().any(|a| a == "--advise") {
        let given = opt("--advise").filter(|v| !v.starts_with("--"));
        let paths = vec![given.map(PathBuf::from).unwrap_or_else(|| crate::data_dir().join(linelog::DIR))];
        let out = opt("--out").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("advice"));
        let mut o = vi_translator_core::fork::advise::Options::default();
        if let Some(tz) = opt("--tz").and_then(|v| v.replace('+', "").parse::<f64>().ok()) {
            o.tz_minutes = (tz * 60.0) as i32;
        }
        return Some(finish(vi_translator_core::fork::advise::run(&paths, &out, &o).map(|(j, a, c)| {
            eprint!("{}", std::fs::read_to_string(&a).unwrap_or_default());
            eprintln!("\n→ {}\n→ {}\n→ {}", a.display(), j.display(), c.display());
        })));
    }
    // (on 2.0.3: --fork-hud, --fork-hud-words, --fork-hud-steps and --fork-phone come back with the prompts' and the
    // phone's phases, made for 2.0.3's own reading)
    if let Some(video) = opt("--gold-draft") {
        let Some(out) = opt("--out") else {
            eprintln!("usage: --gold-draft <video> --out draft.json [--fps 10]");
            return Some(2);
        };
        return Some(finish(gold_draft(&video, Path::new(&out), num("--fps", 10.0))));
    }
    None
}

struct ReplayOptions {
    /// frames a second from the video (None: the capture rate in use, Capture FPS, as the capture would)
    fps: Option<f64>,
    /// the timing settings changed for this run (`--set key=value`)
    sets: Vec<(String, u64)>,
    rate: f64,
    tail_s: f64,
    engine: Option<String>,
    gold: Option<PathBuf>,
    report: PathBuf,
    work: Option<PathBuf>,
    /// the folders copied for the run (the app's own, unless given)
    data: PathBuf,
    db: PathBuf,
    min_visible_ms: u64,
    /// the dialogue sampler on, into this folder (`--sampler <folder>`: to measure what it costs; off otherwise)
    sampler: Option<PathBuf>,
    /// a TV too: its page's address written to this file (`--tv <file>`), and how long to wait for the page
    tv: Option<PathBuf>,
    tv_wait_s: f64,
    /// the game pages' reader's models (`--paddle <folder>`; else the data folder's own, when they're there)
    paddle: Option<PathBuf>,
    /// its reads this many times as long (`--paddle-slow <k>`, 1: as fast as here; see `SlowPaddle`)
    paddle_slow: f64,
}

/// PaddleOCR as a slower computer's (`--paddle-slow <k>`): each read takes `k` times as long — the read, then `k − 1`
/// times its time waited, on the thread that read (the reading's: the phone's whole screen, the map's cards, the help
/// box are read there). A slow computer where it was seen to tell: the player's PaddleOCR reads are slower than here,
/// and how they hold the reading's thread up is what's to be measured. Not by taking the CPU away: busy loops on every
/// core starved the whole run (one read took 62 s), and fewer cores (taskset) left PaddleOCR's reads as fast — ONNX
/// Runtime pins its own threads. The rest of the app (the system's reader, the translator, the TV) as fast as here.
struct SlowPaddle(f64);

impl SlowPaddle {
    fn slowed<T>(&self, read: impl FnOnce() -> T) -> T {
        let t0 = Instant::now();
        let out = read();
        std::thread::sleep(t0.elapsed().mul_f64(self.0 - 1.0));
        out
    }
}

impl ocr::TextEngine for SlowPaddle {
    fn read(&self, bgra: &[u8], w: u32, h: u32) -> anyhow::Result<Vec<ocr::RawWord>> {
        self.slowed(|| ocr::TextEngine::read(&crate::ocr_paddle::Engine, bgra, w, h))
    }
    fn max_dim(&self) -> u32 {
        ocr::TextEngine::max_dim(&crate::ocr_paddle::Engine)
    }
    fn read_lines(&self, bgra: &[u8], w: u32, h: u32) -> anyhow::Result<Vec<ocr::TextLine>> {
        self.slowed(|| ocr::TextEngine::read_lines(&crate::ocr_paddle::Engine, bgra, w, h))
    }
    fn ready(&self) -> bool {
        ocr::TextEngine::ready(&crate::ocr_paddle::Engine)
    }
    fn read_rows(&self, bgra: &[u8], w: u32, h: u32, rows: &[(u32, u32, u32, u32)]) -> Option<anyhow::Result<Vec<ocr::RawWord>>> {
        self.slowed(|| ocr::TextEngine::read_rows(&crate::ocr_paddle::Engine, bgra, w, h, rows))
    }
}

/// What a replay plays: a video (`--replay-video`), or saved frames on a timeline (`--replay-frames`).
enum Source {
    Video(String),
    Frames(PathBuf),
}

impl Source {
    fn name(&self) -> String {
        match self {
            Source::Video(v) => v.clone(),
            Source::Frames(t) => t.display().to_string(),
        }
    }
}

// ------------------------------------------------------------------------------------- settings

/// The five timing settings (Source → Timing), with the ranges of their sliders (ui/app.js renderTiming).
pub const TIMING_KEYS: [(&str, u64, u64); 5] =
    [("capture_fps", 1, 60), ("preview_fps", 5, 60), ("interval_ms", 16, 1000), ("stable_ms", 0, 1500), ("clear_after_ms", 50, 3000)];

/// The `--set key=value` given (each a timing setting, within its slider's range).
fn settings_given(args: &[String]) -> anyhow::Result<Vec<(String, u64)>> {
    let mut out = Vec::new();
    for (i, a) in args.iter().enumerate() {
        if a != "--set" {
            continue;
        }
        let kv = args.get(i + 1).ok_or_else(|| anyhow::anyhow!("--set needs key=value"))?;
        let (k, v) = kv.split_once('=').ok_or_else(|| anyhow::anyhow!("--set {kv}: key=value"))?;
        let Some((_, lo, hi)) = TIMING_KEYS.iter().find(|(name, _, _)| *name == k) else {
            anyhow::bail!("--set {k}: one of {}", TIMING_KEYS.map(|t| t.0).join(", "));
        };
        let n: u64 = v.trim().parse().map_err(|_| anyhow::anyhow!("--set {kv}: a whole number"))?;
        if n < *lo || n > *hi {
            anyhow::bail!("--set {kv}: from {lo} to {hi} (the slider's range)");
        }
        out.push((k.to_string(), n));
    }
    Ok(out)
}

/// Change the settings as moving their sliders does: the three reading timings become the player's own
/// (timing_custom), starting from those in use (the game's, from its layout, where it has them).
fn apply_settings(cfg: &mut Config, sets: &[(String, u64)]) {
    if sets.iter().any(|(k, _)| matches!(k.as_str(), "interval_ms" | "stable_ms" | "clear_after_ms")) && cfg.timing_custom != Some(true) {
        let (i, s, c) = cfg.timing();
        (cfg.interval_ms, cfg.stable_ms, cfg.clear_after_ms) = (i, s, c);
        cfg.timing_custom = Some(true);
    }
    for (k, v) in sets {
        match k.as_str() {
            "capture_fps" => cfg.capture_fps = *v as u32,
            "preview_fps" => cfg.preview_fps = *v as u32,
            "interval_ms" => cfg.interval_ms = *v,
            "stable_ms" => cfg.stable_ms = *v,
            "clear_after_ms" => cfg.clear_after_ms = *v,
            _ => {}
        }
    }
}

/// The timing in use (what a report says the run had).
fn settings_in_use(cfg: &Config) -> Value {
    let (interval, stable, clear) = cfg.timing();
    json!({
        "capture_fps": cfg.capture_fps, "preview_fps": cfg.preview_fps, "interval_ms": interval, "stable_ms": stable,
        "clear_after_ms": clear, "timing_custom": cfg.timing_custom == Some(true),
    })
}

// ------------------------------------------------------------------------------------- video

/// A video's picture size (ffprobe).
fn video_size(file: &str) -> anyhow::Result<(u32, u32)> {
    let probe = std::process::Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height", "-of", "csv=p=0", file])
        .output()
        .map_err(|e| anyhow::anyhow!("ffprobe ({e}): install FFmpeg and put it on the PATH"))?;
    let dims = String::from_utf8_lossy(&probe.stdout).trim().to_string();
    dims.split_once(',')
        .and_then(|(a, b)| Some((a.trim().parse::<u32>().ok()?, b.trim().parse::<u32>().ok()?)))
        .ok_or_else(|| anyhow::anyhow!("no video size in {dims:?}"))
}

/// The video's frames as RGBA, `fps` a second (ffmpeg).
fn decode(file: &str, fps: f64) -> anyhow::Result<(std::process::Child, std::process::ChildStdout)> {
    let mut child = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-i", file, "-an", "-vf", &format!("fps={fps}"), "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| anyhow::anyhow!("ffmpeg ({e}): install FFmpeg and put it on the PATH"))?;
    let pipe = child.stdout.take().ok_or_else(|| anyhow::anyhow!("no ffmpeg output"))?;
    Ok((child, pipe))
}

// ------------------------------------------------------------------------------------- working copy

/// A working folder's mark: only a folder with it is emptied for a new run.
const MARK: &str = ".vit-replay";

/// The app's data and translation memory (`data`, `db`) copied into `work` (the models linked, not
/// copied, where the system allows): what the replay reads and may change. The originals are only read.
fn working_copy(work: &Path, data: &Path, db: &Path) -> anyhow::Result<Paths> {
    let (wdata, wdb) = (work.join("data"), work.join("db"));
    // (a folder of something else is never emptied)
    let used = std::fs::read_dir(work).map(|mut d| d.next().is_some()).unwrap_or(false);
    if used && !work.join(MARK).exists() {
        anyhow::bail!("{} isn't empty and isn't a replay's working folder: choose another (--work)", work.display());
    }
    let _ = std::fs::remove_dir_all(work);
    std::fs::create_dir_all(&wdata)?;
    std::fs::create_dir_all(&wdb)?;
    std::fs::write(work.join(MARK), b"")?;
    // the data folder's own files (not the logs, not other folders: the Xbox player's browser profile …)
    for e in std::fs::read_dir(&data).into_iter().flatten().flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if p.is_file() && !name.ends_with(".log") && !name.ends_with(".log.1") {
            std::fs::copy(&p, wdata.join(&name))?;
        }
    }
    // the offline translator's models: linked (read only), else copied
    link_tree(&data.join("models"), &wdata.join("models"))?;
    // (and the game pages' reader's, the same way: see `start_page_reader`)
    link_tree(&data.join("ocr-models"), &wdata.join("ocr-models"))?;
    for e in std::fs::read_dir(&db).into_iter().flatten().flatten() {
        if e.path().is_file() {
            std::fs::copy(e.path(), wdb.join(e.file_name()))?;
        }
    }
    Ok(Paths { data: wdata.clone(), db: wdb, config: wdata.join("config.json") })
}

fn link_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    if !from.is_dir() {
        return Ok(());
    }
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let (p, q) = (e.path(), to.join(e.file_name()));
        if p.is_dir() {
            link_tree(&p, &q)?;
        } else if std::fs::hard_link(&p, &q).is_err() {
            std::fs::copy(&p, &q)?;
        }
    }
    Ok(())
}

// ------------------------------------------------------------------------------------- saved frames, a TV

/// Saved frames to replay (`--replay-frames <timeline.json>`): each on screen from its `at_ms` (the game's time, from
/// the start) until the next one's, the last until `end_ms` (a second after it when not given). A frame's file is
/// relative to the timeline's folder. Any other keys (what a frame is expected to show) are for whoever checks the run.
#[derive(Deserialize)]
struct Timeline {
    frames: Vec<TimelineFrame>,
    #[serde(default)]
    end_ms: Option<u64>,
}

#[derive(Deserialize)]
struct TimelineFrame {
    file: PathBuf,
    at_ms: u64,
}

/// A saved frame decoded: its size, its pixels (RGBA) and its file's name.
struct Still {
    w: u32,
    h: u32,
    rgba: Vec<u8>,
    name: String,
}

/// The most a timeline's frames may take decoded (each file once).
const STILLS_MAX_BYTES: usize = 8 << 30;

/// A timeline's frames decoded (each file once), in order, each with when it goes on screen; and when the last goes.
fn load_timeline(path: &Path) -> anyhow::Result<(Vec<(u64, Arc<Still>)>, u64)> {
    let t: Timeline = serde_json::from_slice(&std::fs::read(path)?).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
    anyhow::ensure!(!t.frames.is_empty(), "{}: no frames", path.display());
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut decoded: HashMap<PathBuf, Arc<Still>> = HashMap::new();
    let (mut out, mut bytes, mut last) = (Vec::with_capacity(t.frames.len()), 0usize, 0u64);
    for f in &t.frames {
        anyhow::ensure!(f.at_ms >= last, "{}: the frames must be in time order ({} ms after {} ms)", path.display(), f.at_ms, last);
        last = f.at_ms;
        let file = if f.file.is_absolute() { f.file.clone() } else { dir.join(&f.file) };
        let still = match decoded.get(&file) {
            Some(s) => s.clone(),
            None => {
                let img = image::open(&file).map_err(|e| anyhow::anyhow!("{}: {e}", file.display()))?.to_rgba8();
                let (w, h) = img.dimensions();
                bytes += img.as_raw().len();
                anyhow::ensure!(bytes <= STILLS_MAX_BYTES, "{}: its frames take more than {} GB decoded: split it", path.display(), STILLS_MAX_BYTES >> 30);
                let name = file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let s = Arc::new(Still { w, h, rgba: img.into_raw(), name });
                decoded.insert(file, s.clone());
                s
            }
        };
        out.push((f.at_ms, still));
    }
    let end = t.end_ms.unwrap_or(last + 1000).max(last + 1);
    Ok((out, end))
}

/// The capture over saved frames: once `go` (the reading ready), at Capture FPS (× `rate`), whatever saved frame is on
/// screen then, as a new frame each time (as the capture copies the window's picture each time), until `end_ms`; then
/// the tail (`play_tail`). Each time the captures take another saved frame: a `replay_frame` event (and one, `tail`,
/// when the tail starts). The frames played, the tail's aside.
#[allow(clippy::too_many_arguments)]
fn play_stills(
    stills: Vec<(u64, Arc<Still>)>,
    end_ms: u64,
    fps: f64,
    rate: f64,
    tail_s: f64,
    go: Arc<AtomicBool>,
    latest: Arc<Mutex<Option<Arc<FrameData>>>>,
    done: Arc<AtomicBool>,
    start_unix: Arc<AtomicU64>,
) -> std::thread::JoinHandle<u64> {
    std::thread::spawn(move || {
        while !go.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(5));
        }
        let t0 = Instant::now();
        start_unix.store(linelog::unix_ms(), Ordering::Relaxed);
        let (mut n, mut on) = (0u64, None::<usize>);
        loop {
            // (the n-th capture, in the game's time)
            let at = n as f64 * 1000.0 / fps;
            if at >= end_ms as f64 {
                break;
            }
            let due = t0 + Duration::from_secs_f64(n as f64 / (fps * rate));
            if let Some(wait) = due.checked_duration_since(Instant::now()) {
                std::thread::sleep(wait);
            }
            let i = stills.partition_point(|(a, _)| (*a as f64) <= at).saturating_sub(1);
            let s = &stills[i].1;
            n += 1;
            if on != Some(i) {
                on = Some(i);
                linelog::emit("replay_frame", json!({ "i": i, "at_ms": stills[i].0, "file": s.name, "w": s.w, "h": s.h, "seq": n }));
            }
            linelog::note_captured(n, s.w, s.h);
            let frame = Arc::new(FrameData { w: s.w, h: s.h, rgba: s.rgba.clone(), seq: n });
            crate::fork_sampler::offer(&frame);
            vi_translator_core::fork::help_fix::watch(&frame);
            vi_translator_core::fork::page_follow::watch(&frame);
            *latest.lock().unwrap() = Some(frame);
        }
        let last = stills.last().map(|(_, s)| (s.w, s.h)).unwrap_or((0, 0));
        linelog::emit("replay_frame", json!({ "i": stills.len(), "at_ms": end_ms, "file": "", "w": last.0, "h": last.1, "seq": n + 1, "tail": true }));
        let played = n;
        play_tail(&mut n, t0, fps, rate, tail_s, last, &latest);
        done.store(true, Ordering::Relaxed);
        played
    })
}

/// After the last picture (a video's, a timeline's): black pictures, taken at the same pace for `tail_s` (the lines up
/// end as when the game takes them away), as the capture takes any other. (Before, the tail went black and the last
/// picture in turn, as fast as the reading asked: what was up at the very end came back in it.)
fn play_tail(n: &mut u64, t0: Instant, fps: f64, rate: f64, tail_s: f64, (w, h): (u32, u32), latest: &Mutex<Option<Arc<FrameData>>>) {
    let black = vec![0u8; (w * h * 4) as usize];
    for _ in 0..(tail_s * fps).ceil() as u64 {
        let due = t0 + Duration::from_secs_f64(*n as f64 / (fps * rate));
        if let Some(wait) = due.checked_duration_since(Instant::now()) {
            std::thread::sleep(wait);
        }
        *n += 1;
        linelog::note_captured(*n, w, h);
        let frame = Arc::new(FrameData { w, h, rgba: black.clone(), seq: *n });
        crate::fork_sampler::offer(&frame);
        vi_translator_core::fork::help_fix::watch(&frame);
        vi_translator_core::fork::page_follow::watch(&frame);
        *latest.lock().unwrap() = Some(frame);
    }
}

/// A TV for a replay (`--tv <file>`): the app's own TV server on a free port, a TV paired with a key made up for the
/// run (in the working copy's tvs.json), the TV page's address written to `file` for a browser to open; then a wait,
/// up to `wait_s`, until the page says it drew its first state. What the app sends the TV, and when the page drew it,
/// are then in the run's events (`tv_state`, `tv_sent`, `tv_drawn`).
fn tv_for_replay(paths: &Paths, cfg: &Arc<Mutex<Config>>, live: &Arc<Live>, file: &Path, wait_s: f64, events: &Arc<Mutex<Vec<Value>>>) -> anyhow::Result<vi_translator_core::tv_server::TvServer> {
    let _ = std::fs::remove_file(done_file(file));
    let key = uuid::Uuid::new_v4().simple().to_string();
    let list = paths.data.join("tvs.json");
    std::fs::write(&list, serde_json::to_vec_pretty(&json!([{ "id": "replay-tv", "name": "Replay TV", "token": key, "off": false }]))?)?;
    live.tvs.load(list);
    let server = vi_translator_core::tv_server::TvServer::start(0, cfg.clone(), live.clone(), None)?;
    let url = format!("http://127.0.0.1:{}/tv?t={key}", server.port);
    std::fs::write(file, &url)?;
    eprintln!("replay: the TV page's address is in {}: waiting for it (up to {wait_s} s)", file.display());
    let until = Instant::now() + Duration::from_secs_f64(wait_s);
    while !events.lock().unwrap().iter().any(|e| e["ev"] == "tv_drawn") {
        anyhow::ensure!(Instant::now() < until, "the TV page didn't draw anything in {wait_s} s (open the address in {})", file.display());
        std::thread::sleep(Duration::from_millis(50));
    }
    eprintln!("replay: the TV page is drawing");
    Ok(server)
}

/// The game pages' reader (PaddleOCR: the pages' words, the map's cards, the phone), started as the app starts it when
/// its reading starts (main.rs `ocr_loop`), from `dir` — only when its files are all there: a replay downloads nothing.
/// Without them the pages are read without it (as every replay before this did). Whether it's on.
fn start_page_reader(dir: &Path) -> bool {
    // (ocr_paddle.rs's files, by name and size)
    const FILES: [(&str, u64); 3] = [("pp-ocrv6_medium_det.onnx", 62_032_837), ("pp-ocrv6_medium_rec.onnx", 76_554_979), ("ppocrv6_dict.txt", 74_947)];
    if !FILES.iter().all(|(f, n)| dir.join(f).metadata().is_ok_and(|m| m.len() == *n)) {
        eprintln!("replay: the game pages' reader isn't on (its models aren't in {}: --paddle <folder>)", dir.display());
        return false;
    }
    crate::ocr_paddle::start(dir.to_path_buf(), |m| eprintln!("replay: {m}"));
    crate::ocr_paddle::wait()
}

/// Written when a replay with a TV is over (`<file>.done`): the page's recorder stops then.
fn done_file(file: &Path) -> PathBuf {
    let mut f = file.as_os_str().to_owned();
    f.push(".done");
    PathBuf::from(f)
}

// ------------------------------------------------------------------------------------- replay

fn replay(source: &Source, o: &ReplayOptions) -> anyhow::Result<()> {
    let video = &source.name();
    // (saved frames: decoded before anything starts, so decoding takes nothing from the run)
    let mut stills = match source {
        Source::Frames(t) => Some(load_timeline(t)?),
        Source::Video(_) => None,
    };
    // (the size of the black picture after the end: the video's, or the last saved frame's)
    let (w, h) = match (source, &stills) {
        (Source::Video(v), _) => video_size(v)?,
        (_, Some((s, _))) => s.last().map(|(_, s)| (s.w, s.h)).expect("a timeline has frames"),
        _ => unreachable!("frames are loaded"),
    };
    let work = o.work.clone().unwrap_or_else(|| std::env::temp_dir().join(format!("vit-replay-{}", std::process::id())));
    let paths = working_copy(&work, &o.data, &o.db)?;
    // (this copy's switches as the app applies them at start: the Xbox layer, its fixes; the log is the collector's)
    let mut fork = vi_translator_core::fork::settings::load(&paths.data);
    fork.line_log = false;
    // (the dialogue sampler only when asked, with `--sampler`: not because the copied settings have it on)
    fork.dialogue_sampler = false;
    crate::fork_cmds::apply(&paths.data, &fork);
    let mut cfg = Config::load(&paths.config);
    // (nothing downloaded: the cached downloads only)
    cfg.server_url = "http://127.0.0.1:9".into();
    cfg.debug_save_frames = false;
    if let Some(e) = &o.engine {
        cfg.engine = e.clone();
    }
    if !matches!(cfg.engine.as_str(), "local") {
        eprintln!("note: lines the memory doesn't have go to \"{}\", as in the app (an online service is billed as when playing)", cfg.engine);
    }
    let lang = cfg.target_lang.clone();
    let engine_id = cfg.engine.clone();
    let cfg = Arc::new(Mutex::new(cfg));
    crate::fork_sampler::watch(cfg.clone());
    if let Some(dir) = &o.sampler {
        crate::fork_sampler::configure(Some(dir.clone()), crate::fork_sampler::CAP_MB.2);
    }
    let memory = Arc::new(Mutex::new(Memory::load(paths.db.clone(), &lang)));
    let sink: Arc<dyn Sink> = Arc::new(NoSink);
    let events = Arc::new(Mutex::new(Vec::new()));
    linelog::set_collector(Some(events.clone()));
    {
        // the cached downloads, as the app applies them at start (then it would download: nowhere to here)
        let (s, c, m, p) = (sink.clone(), cfg.clone(), memory.clone(), paths.clone());
        std::thread::spawn(move || sync::run(s, c, m, p));
        std::thread::sleep(Duration::from_secs(3));
    }
    // the settings for this run, over what the layout set (as the player's sliders over the game's timing)
    let (fps, settings) = {
        let mut c = cfg.lock().unwrap();
        apply_settings(&mut c, &o.sets);
        if o.sets.iter().any(|(k, _)| k == "preview_fps") {
            eprintln!("note: Preview FPS changes nothing here (no preview while replaying): measure it in the app");
        }
        (o.fps.unwrap_or(f64::from(c.capture_fps.clamp(1, 60))), settings_in_use(&c))
    };
    eprintln!("replay: {video} ({w}x{h}, {fps} fps, ×{}), settings {settings}, working copy in {}", o.rate, work.display());
    // (a TV too, with `--tv`: the app's server, and the run waits for the page)
    let live = Arc::new(Live::default());
    let tv = match &o.tv {
        Some(file) => Some(tv_for_replay(&paths, &cfg, &live, file, o.tv_wait_s, &events)?),
        None => None,
    };
    let (cpu0, wall0) = (vi_translator_core::fork::cpu::now(), Instant::now());

    // frames at their own pace, the newest kept (as the capture does)
    let latest: Arc<Mutex<Option<Arc<FrameData>>>> = Arc::new(Mutex::new(None));
    let done = Arc::new(AtomicBool::new(false));
    let start_unix = Arc::new(AtomicU64::new(0));
    // (saved frames start once the reading is ready, below: a video's as it always has)
    let go = Arc::new(AtomicBool::new(matches!(source, Source::Video(_))));
    let (decoder, mut child) = match source {
        Source::Video(_) => {
            let (child, mut pipe) = decode(video, fps)?;
            let (latest, done, start_unix) = (latest.clone(), done.clone(), start_unix.clone());
            let (rate, tail_s) = (o.rate, o.tail_s);
            let decoder = std::thread::spawn(move || {
                let mut n = 0u64;
                let mut t0 = None::<Instant>;
                loop {
                    let mut buf = vec![0u8; (w * h * 4) as usize];
                    if pipe.read_exact(&mut buf).is_err() {
                        break;
                    }
                    let t0 = *t0.get_or_insert_with(|| {
                        start_unix.store(linelog::unix_ms(), Ordering::Relaxed);
                        Instant::now()
                    });
                    let due = t0 + Duration::from_secs_f64(n as f64 / (fps * rate));
                    if let Some(wait) = due.checked_duration_since(Instant::now()) {
                        std::thread::sleep(wait);
                    }
                    n += 1;
                    linelog::note_captured(n, w, h);
                    let frame = Arc::new(FrameData { w, h, rgba: buf, seq: n });
                    // (the dialogue sampler as at the capture's publish point: on with `--sampler`, to measure what it costs)
                    crate::fork_sampler::offer(&frame);
                    vi_translator_core::fork::help_fix::watch(&frame);
                    vi_translator_core::fork::page_follow::watch(&frame);
                    *latest.lock().unwrap() = Some(frame);
                }
                let played = n;
                if let Some(t0) = t0 {
                    play_tail(&mut n, t0, fps, rate, tail_s, (w, h), &latest);
                }
                done.store(true, Ordering::Relaxed);
                played
            });
            (decoder, Some(child))
        }
        Source::Frames(_) => {
            let (stills, end_ms) = stills.take().expect("loaded above");
            (play_stills(stills, end_ms, fps, o.rate, o.tail_s, go.clone(), latest.clone(), done.clone(), start_unix.clone()), None)
        }
    };
    linelog::emit("replay", json!({ "video": video, "fps": fps, "rate": o.rate, "engine": engine_id, "app": vi_translator_core::VERSION, "settings": settings }));

    // the reading, as the app's (main.rs ocr_loop): the game pages' reader (on the PC: the map's cards and place box,
    // the instructions, the help box, the phone's chats and bubble — config.rs `default_reader_paddle`), then the
    // newest frame, the wait the reading asks for
    Ocr::init_thread();
    let page_reader = start_page_reader(&o.paddle.clone().unwrap_or_else(|| paths.data.join("ocr-models").join("pp-ocrv6-medium")));
    linelog::emit("replay_reader", json!({ "page_reader": page_reader, "paddle_slow": o.paddle_slow }));
    let ocr = Ocr::new()?;
    // (a slower computer's PaddleOCR in its place: see `SlowPaddle`)
    let ocr = if o.paddle_slow > 1.0 { ocr.with_pages_where_asked(Box::new(SlowPaddle(o.paddle_slow))) } else { ocr };
    let ctx = Context { cfg: cfg.clone(), live: live.clone(), memory: memory.clone(), sink, paths: paths.clone() };
    let mut reader = engine::start(ctx);
    go.store(true, Ordering::Release);
    let mut last_seq = 0u64;
    loop {
        let mut frame = latest.lock().unwrap().clone();
        let give_up = Instant::now() + Duration::from_millis(120);
        while frame.as_ref().is_some_and(|f| f.seq == last_seq) && Instant::now() < give_up && !done.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(2));
            frame = latest.lock().unwrap().clone();
        }
        // (over once the tail's black pictures are taken too — `play_tail` — and there's nothing new to read)
        if done.load(Ordering::Relaxed) && frame.as_ref().is_none_or(|f| f.seq == last_seq) {
            break;
        }
        let wait = match &frame {
            Some(f) => {
                last_seq = f.seq;
                reader.step(Input::Frame(f, &ocr))
            }
            None => reader.step(Input::Nothing),
        };
        std::thread::sleep(wait);
    }
    let frames = decoder.join().unwrap_or(0);
    if let Some(c) = child.as_mut() {
        let _ = c.wait();
    }
    // (the TV: a moment for its last drawing to be said, then its page told the run is over)
    if let (Some(server), Some(file)) = (tv, &o.tv) {
        std::thread::sleep(Duration::from_millis(1500));
        server.stop();
        let _ = std::fs::write(done_file(file), b"");
    }
    // (the sampler's session ended — it says so in its index — before the CPU is read: what it did is in the run's)
    if o.sampler.is_some() {
        crate::fork_sampler::configure(None, crate::fork_sampler::CAP_MB.2);
        std::thread::sleep(Duration::from_millis(600));
    }
    // the CPU over the run: this app's (the reading, the translator, taking the frames) and everything's
    // (ffmpeg's decoding too, standing in for the capture)
    let wall_ms = wall0.elapsed().as_secs_f64() * 1000.0;
    let cpu = match (cpu0, vi_translator_core::fork::cpu::now()) {
        (Some(a), Some(b)) => {
            let (app, all) = vi_translator_core::fork::cpu::share(&a, &b).unwrap_or((0.0, 0.0));
            json!({ "app_pct": app, "all_pct": all, "app_core_pct": ((b.process_ms - a.process_ms) / wall_ms * 1000.0).round() / 10.0 })
        }
        _ => Value::Null,
    };
    // (when the video's first frame was taken: the reference's times count from it)
    let start = start_unix.load(Ordering::Relaxed);
    linelog::emit("replay_end", json!({ "frames": frames, "start_unix_ms": start }));
    drop(reader);
    std::thread::sleep(Duration::from_millis(300));
    linelog::set_collector(None);
    let events = std::mem::take(&mut *events.lock().unwrap());

    // the events, one per line, next to the report
    let events_file = o.report.with_extension("events.jsonl");
    std::fs::write(&events_file, events.iter().map(|e| format!("{e}\n")).collect::<String>())?;
    eprintln!("replay: {frames} frames, {} events → {}", events.len(), events_file.display());
    let mut report = json!({
        "video": video, "fps": fps, "rate": o.rate, "engine": engine_id, "app": vi_translator_core::VERSION, "start_unix_ms": start,
        "settings": settings, "cpu": cpu, "reads": reads_summary(&events),
    });
    if o.sampler.is_some() {
        report["sampler"] = crate::fork_sampler::status();
    }
    if let Some(gold) = &o.gold {
        let gold = load_gold(gold)?;
        let ev = evaluate(&events, &gold, start, o.rate, o.min_visible_ms);
        print_summary(&ev);
        report["evaluation"] = ev;
    }
    std::fs::write(&o.report, serde_json::to_string_pretty(&report)?)?;
    eprintln!("replay: report → {}", o.report.display());
    // (a working folder of its own goes; one given is kept, to look into)
    if o.work.is_none() {
        let _ = std::fs::remove_dir_all(&work);
    }
    Ok(())
}

/// What the readings took over the run (from the log's `reads` events).
fn reads_summary(events: &[Value]) -> Value {
    let (mut n, mut ocr, mut ocr_max, mut passes, mut pass, mut pass_max, mut suppressed) = (0f64, 0f64, 0f64, 0f64, 0f64, 0f64, 0u64);
    for e in events.iter().filter(|e| e["ev"] == "reads") {
        let (en, pn) = (e["n"].as_f64().unwrap_or(0.0), e["pass_n"].as_f64().unwrap_or(0.0));
        n += en;
        ocr += en * e["ocr_avg"].as_f64().unwrap_or(0.0);
        ocr_max = ocr_max.max(e["ocr_max"].as_f64().unwrap_or(0.0));
        passes += pn;
        pass += pn * e["pass_avg"].as_f64().unwrap_or(0.0);
        pass_max = pass_max.max(e["pass_max"].as_f64().unwrap_or(0.0));
        suppressed += e["suppressed"].as_u64().unwrap_or(0);
    }
    let avg = |t: f64, n: f64| if n > 0.0 { (t / n * 10.0).round() / 10.0 } else { 0.0 };
    // (each second's: this app's share of the machine, everything's, frames captured)
    let per_second = |k: &str| {
        let v: Vec<f64> = events.iter().filter(|e| e["ev"] == "reads").filter_map(|e| e[k].as_f64()).collect();
        spread(&v)
    };
    json!({
        "area_reads": n, "ocr_avg_ms": avg(ocr, n), "ocr_max_ms": ocr_max, "passes": passes, "pass_avg_ms": avg(pass, passes), "pass_max_ms": pass_max,
        "filtered_suppressed": suppressed, "cpu_app_pct": per_second("cpu_app"), "cpu_all_pct": per_second("cpu_all"), "fps": per_second("fps"),
    })
}

/// {p50, p90, max, avg, n} of some values (nulls when there are none).
fn spread(v: &[f64]) -> Value {
    if v.is_empty() {
        return json!({ "p50": null, "p90": null, "max": null, "avg": null, "n": 0 });
    }
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let pct = |p: f64| s[((s.len() as f64 - 1.0) * p).round() as usize];
    let r = |x: f64| (x * 10.0).round() / 10.0;
    json!({ "p50": r(pct(0.5)), "p90": r(pct(0.9)), "max": r(s[s.len() - 1]), "avg": r(s.iter().sum::<f64>() / s.len() as f64), "n": s.len() })
}

// ------------------------------------------------------------------------------------- evaluation

#[derive(Deserialize, Clone, Debug)]
pub struct GoldLine {
    #[serde(default)]
    pub id: Value,
    pub area: String,
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    #[serde(default)]
    pub short: Option<bool>,
    /// A line whose start or end wasn't seen (fork_dialogue: a stretch the sampler didn't cover before or after it,
    /// or the session's ends): the earliest it may have come up and the latest it may have gone. Its window is
    /// widened to them; its time to show isn't measured, nor whether shown in time while it may still have been up.
    #[serde(default)]
    pub from_ms: Option<u64>,
    #[serde(default)]
    pub until_ms: Option<u64>,
}

fn load_gold(path: &Path) -> anyhow::Result<Vec<GoldLine>> {
    let v: Vec<GoldLine> = serde_json::from_slice(&std::fs::read(path)?).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
    Ok(v)
}

fn evaluate_files(events: &Path, gold: &Path, report: &Path, start: Option<u64>, rate: f64, min_visible_ms: u64) -> anyhow::Result<()> {
    let text = std::fs::read_to_string(events)?;
    let events: Vec<Value> = text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    // (a replay's events say when its video started: its first frame's capture)
    let start = start
        .or_else(|| events.iter().find(|e| e["ev"] == "replay_end").and_then(|e| e["start_unix_ms"].as_u64()).filter(|t| *t > 0))
        .ok_or_else(|| anyhow::anyhow!("when did the video start? give --start <Unix ms>"))?;
    let ev = evaluate(&events, &load_gold(gold)?, start, rate, min_visible_ms);
    print_summary(&ev);
    std::fs::write(report, serde_json::to_string_pretty(&json!({ "start_unix_ms": start, "rate": rate, "reads": reads_summary(&events), "evaluation": ev }))?)?;
    eprintln!("evaluation → {}", report.display());
    Ok(())
}

/// Similarity of two normalised texts, 0..1 (1 − edit distance / the longer's length).
fn similarity(a: &str, b: &str) -> f64 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.is_empty() || b.is_empty() {
        return if a == b { 1.0 } else { 0.0 };
    }
    1.0 - edit_distance(&a, &b) as f64 / a.len().max(b.len()) as f64
}

fn edit_distance(a: &[char], b: &[char]) -> usize {
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + usize::from(a[i - 1] != b[j - 1]));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// How well `line` is found in `text` (a reading, maybe a block of stacked lines), 0..1: the best of
/// the whole text and every run of about as many words.
pub(crate) fn found_in(text: &str, line: &str) -> f64 {
    let (t, l) = (linelog::norm(text), linelog::norm(line));
    if l.is_empty() || t.is_empty() {
        return 0.0;
    }
    // (whole words: "no" is not in "now")
    if format!(" {t} ").contains(&format!(" {l} ")) {
        return 1.0;
    }
    let mut best = similarity(&t, &l);
    let words: Vec<&str> = t.split(' ').collect();
    let n = l.split(' ').count();
    for size in n.saturating_sub(1).max(1)..=(n + 1) {
        for start in 0..words.len().saturating_sub(size - 1) {
            let end = (start + size).min(words.len());
            best = best.max(similarity(&words[start..end].join(" "), &l));
        }
    }
    best
}

const ALIKE: f64 = 0.85;

/// The measurement: each reference line's way through the app, and the totals.
pub fn evaluate(events: &[Value], gold: &[GoldLine], start_unix: u64, rate: f64, min_visible_ms: u64) -> Value {
    let at = |video_ms: u64| start_unix + (video_ms as f64 / rate) as u64;
    let of = |kind: &'static str| events.iter().filter(move |e| e["ev"] == kind);
    let t = |e: &Value| e["t"].as_u64().unwrap_or(0);
    let mut lines = Vec::new();
    let mut reasons: BTreeMap<String, u64> = BTreeMap::new();
    for g in gold {
        let (earliest, latest) = (g.from_ms.map_or(g.start_ms, |f| f.min(g.start_ms)), g.until_ms.map_or(g.end_ms, |u| u.max(g.end_ms)));
        let (from, to) = (at(earliest).saturating_sub(200), at(latest) + 2500);
        let within = |ms: u64| ms >= from && ms <= to;
        let seen = of("seen").any(|e| e["area"] == g.area.as_str() && within(e["captured"].as_u64().unwrap_or(t(e))) && found_in(e["text"].as_str().unwrap_or(""), &g.text) >= ALIKE);
        // its line sent: the whole text or one of its parts
        let sent: Vec<&Value> = of("sent")
            .filter(|e| e["area"] == g.area.as_str() && within(e["at"].as_u64().unwrap_or(t(e))))
            .filter(|e| {
                let parts = e["parts"].as_array().cloned().unwrap_or_default();
                found_in(e["en"].as_str().unwrap_or(""), &g.text) >= ALIKE || parts.iter().any(|p| found_in(p.as_str().unwrap_or(""), &g.text) >= ALIKE)
            })
            .collect();
        let seqs: Vec<u64> = sent.iter().filter_map(|e| e["seq"].as_u64()).collect();
        let by_seq = |kind: &'static str| of(kind).filter(|e| e["area"] == g.area.as_str() && e["seq"].as_u64().is_some_and(|s| seqs.contains(&s))).cloned().collect::<Vec<_>>();
        let translated_ok = by_seq("translated").iter().any(|e| e["ok"] == true);
        let errors: Vec<String> = by_seq("translated").iter().filter(|e| e["ok"] == false).filter_map(|e| e["error_kind"].as_str().map(String::from)).collect();
        // shown: up long enough to be read (its hidden event, or still up at the end)
        let hidden = by_seq("hidden");
        let mut shown: Vec<(u64, u64, bool)> = by_seq("shown")
            .iter()
            .map(|e| {
                let (seq, up) = (e["seq"].as_u64().unwrap_or(0), t(e));
                let dur = hidden.iter().find(|x| x["seq"].as_u64() == Some(seq)).and_then(|x| x["shown_ms"].as_u64()).unwrap_or(u64::MAX);
                (up, dur, e["late"] == true)
            })
            .collect();
        shown.sort_by_key(|s| s.0);
        let visible = shown.iter().find(|s| s.1 >= min_visible_ms).copied();
        let reason: Option<String> = if visible.is_some() {
            None
        } else if let Some(s) = shown.first() {
            Some(if s.2 { "presenter:late_hidden" } else { "presenter:too_short" }.into())
        } else if translated_ok {
            if by_seq("replaced").iter().any(|_| true) {
                Some("presenter:replaced_before_show".into())
            } else if by_seq("dropped").iter().any(|_| true) {
                Some("presenter:cleared".into())
            } else {
                Some("presenter:not_shown".into())
            }
        } else if let Some(kind) = errors.first() {
            Some(format!("translate:{kind}"))
        } else if !sent.is_empty() {
            Some(if by_seq("skipped").is_empty() { "translate:pending" } else { "skipped:superseded" }.into())
        } else {
            // never sent: a filter that left it out, else read but never settled, else never read
            let filtered = of("filtered")
                .filter(|e| e["area"] == g.area.as_str() && within(t(e)) && found_in(e["text"].as_str().unwrap_or(""), &g.text) >= ALIKE)
                .find_map(|e| e["reason"].as_str().map(|r| format!("filtered:{r}")));
            Some(filtered.unwrap_or_else(|| if seen { "not_settled".into() } else { "not_seen".into() }))
        };
        if let Some(r) = &reason {
            *reasons.entry(r.clone()).or_default() += 1;
        }
        // (its start seen: the time to show it; its end seen: how long it stayed after, and whether shown in time — shown
        // while it may have been up still, unknown)
        let latency = visible.filter(|_| g.from_ms.is_none()).map(|s| s.0.saturating_sub(at(g.start_ms)));
        let on_time = visible.and_then(|s| if s.0 <= at(g.end_ms) { Some(true) } else if s.0 <= at(latest) { None } else { Some(false) });
        // how long its translation stayed after the English went (negative: taken down before, by the next line)
        let linger = visible.filter(|s| s.1 != u64::MAX && g.until_ms.is_none()).map(|s| (s.0 + s.1) as i64 - at(g.end_ms) as i64);
        // how well it was read: the closest reading sent of it
        let cer = sent
            .iter()
            .flat_map(|e| {
                let mut texts = vec![e["en"].as_str().unwrap_or("").to_string()];
                texts.extend(e["parts"].as_array().into_iter().flatten().filter_map(|p| p.as_str().map(String::from)));
                texts
            })
            .map(|text| {
                let (r, l): (Vec<char>, Vec<char>) = (linelog::norm(&text).chars().collect(), linelog::norm(&g.text).chars().collect());
                edit_distance(&r, &l) as f64 / l.len().max(1) as f64
            })
            .fold(None, |best: Option<f64>, c| Some(best.map_or(c, |b| b.min(c))));
        let short = g.short.unwrap_or_else(|| g.text.chars().filter(|c| c.is_alphabetic()).count() < 4);
        lines.push(json!({
            "id": g.id, "area": g.area, "text": g.text, "short": short, "start_ms": g.start_ms, "end_ms": g.end_ms,
            "detected": seen || !sent.is_empty(), "translated": translated_ok, "shown": visible.is_some(),
            "on_time": on_time, "latency_ms": latency, "start_seen": g.from_ms.is_none(), "end_seen": g.until_ms.is_none(),
            "shown_ms": visible.map(|s| if s.1 == u64::MAX { Value::Null } else { json!(s.1) }), "reason": reason,
            "cer": cer.map(|c| (c * 1000.0).round() / 1000.0), "seqs": seqs,
            "linger_ms": linger, "sends": sent.len(), "shows": shown.len(),
        }));
    }
    // shown lines out of order (an older line's translation after a newer one's), by area
    let mut violations = Vec::new();
    let mut last: HashMap<String, u64> = HashMap::new();
    let mut shown_all: Vec<&Value> = of("shown").collect();
    shown_all.sort_by_key(|e| t(e));
    for e in &shown_all {
        let (area, seq) = (e["area"].as_str().unwrap_or("").to_string(), e["seq"].as_u64().unwrap_or(0));
        if let Some(prev) = last.get(&area).copied().filter(|p| seq < *p) {
            violations.push(json!({ "area": area, "seq": seq, "after": prev, "t": t(e) }));
        }
        let entry = last.entry(area).or_insert(seq);
        *entry = (*entry).max(seq);
    }
    // translations shown for something not in the reference (in the reference's areas, while it covers)
    let areas: std::collections::HashSet<&str> = gold.iter().map(|g| g.area.as_str()).collect();
    let (gold_from, gold_to) = (gold.iter().map(|g| at(g.start_ms)).min().unwrap_or(0), gold.iter().map(|g| at(g.end_ms)).max().unwrap_or(0) + 3000);
    let wrong: Vec<Value> = shown_all
        .iter()
        .filter(|e| areas.contains(e["area"].as_str().unwrap_or("")) && t(e) >= gold_from && t(e) <= gold_to)
        .filter(|e| {
            let en = e["en"].as_str().unwrap_or("");
            let when = e["at"].as_u64().unwrap_or(t(e));
            !gold.iter().any(|g| {
                let (earliest, latest) = (g.from_ms.map_or(g.start_ms, |f| f.min(g.start_ms)), g.until_ms.map_or(g.end_ms, |u| u.max(g.end_ms)));
                g.area == e["area"].as_str().unwrap_or("") && when + 500 >= at(earliest) && when <= at(latest) + 3000 && found_in(en, &g.text) >= ALIKE
            })
        })
        .map(|e| json!({ "area": e["area"], "seq": e["seq"], "en": e["en"], "t": e["t"] }))
        .collect();
    let totals = |pick: &dyn Fn(&Value) -> bool| {
        let sel: Vec<&Value> = lines.iter().filter(|l| pick(l)).collect();
        let n = sel.len() as f64;
        let count = |k: &str| sel.iter().filter(|l| l[k] == true).count() as f64;
        let rate = |c: f64| if n > 0.0 { (c / n * 1000.0).round() / 1000.0 } else { 0.0 };
        let mut lat: Vec<u64> = sel.iter().filter_map(|l| l["latency_ms"].as_u64()).collect();
        lat.sort_unstable();
        let pct = |p: f64| lat.get(((lat.len() as f64 - 1.0) * p).round() as usize).copied();
        let cers: Vec<f64> = sel.iter().filter_map(|l| l["cer"].as_f64()).collect();
        json!({
            "lines": n, "D": rate(count("detected")), "T": rate(count("translated")), "S": rate(count("shown")),
            "S_on_time": rate(sel.iter().filter(|l| l["on_time"] == true).count() as f64),
            "S_late": rate(sel.iter().filter(|l| l["on_time"] == false).count() as f64),
            "S_timing_unknown": rate(sel.iter().filter(|l| l["shown"] == true && l["on_time"].is_null()).count() as f64),
            "latency_ms": { "p50": pct(0.5), "p90": pct(0.9), "n": lat.len() },
            "cer_avg": if cers.is_empty() { Value::Null } else { json!((cers.iter().sum::<f64>() / cers.len() as f64 * 1000.0).round() / 1000.0) },
            // (after the English went; sent to the translator and shown, a line: more than once is a line
            // sent half-read, or blinking off and on)
            "linger_ms": spread(&sel.iter().filter_map(|l| l["linger_ms"].as_f64()).collect::<Vec<_>>()),
            "sends_avg": avg_of(&sel, "sends"), "shows_avg": avg_of(&sel, "shows"),
        })
    };
    let mut by_area = serde_json::Map::new();
    for a in &areas {
        let a = a.to_string();
        by_area.insert(a.clone(), totals(&|l: &Value| l["area"] == a.as_str()));
    }
    json!({
        "summary": totals(&|_| true),
        "by_area": by_area,
        "short_lines": totals(&|l: &Value| l["short"] == true),
        "long_lines": totals(&|l: &Value| l["short"] == false),
        "order_violations": violations.len(), "violations": violations,
        "wrong_displays": wrong.len(), "wrong": wrong,
        "loss_reasons": reasons,
        "min_visible_ms": min_visible_ms,
        "lines": lines,
    })
}

/// The average of a count over lines that were detected (a lost line's zero would hide the extra ones).
fn avg_of(lines: &[&Value], key: &str) -> Value {
    let v: Vec<f64> = lines.iter().filter(|l| l["detected"] == true).filter_map(|l| l[key].as_f64()).collect();
    if v.is_empty() { Value::Null } else { json!((v.iter().sum::<f64>() / v.len() as f64 * 100.0).round() / 100.0) }
}

fn print_summary(ev: &Value) {
    let s = &ev["summary"];
    eprintln!(
        "reference lines: {} · detected {} · translated {} · shown {} (on time {}, late {}) · latency p50 {} ms p90 {} ms · stays after the English p50 {} ms · sent {}× shown {}× a line · order violations {} · wrong displays {} · CER {}",
        s["lines"], s["D"], s["T"], s["S"], s["S_on_time"], s["S_late"], s["latency_ms"]["p50"], s["latency_ms"]["p90"], s["linger_ms"]["p50"], s["sends_avg"], s["shows_avg"],
        ev["order_violations"], ev["wrong_displays"], s["cer_avg"]
    );
    if let Some(r) = ev["loss_reasons"].as_object() {
        for (k, v) in r {
            eprintln!("  lost: {k} × {v}");
        }
    }
}

// ------------------------------------------------------------------------------------- sweep

/// `--sweep plan.json --out-dir <folder>`: the same video replayed with each run's settings, every run
/// `repeat` times, in a shuffled order each round (a slow drift — the PC warming up — spread over every
/// run, not on the last ones), with a pause between runs for the PC to cool down. Each run is a process
/// of its own (nothing carried over), its report kept in the folder (a sweep stopped part-way goes on
/// where it stopped when started again); then a table of them all: sweep.json and sweep.csv.
///
/// ```json
/// { "video": "calibration.mp4", "gold": "calibration-gold.json", "data": "frozen/data", "db": "frozen/db",
///   "repeat": 2, "cooldown_s": 30, "base": { "preview_fps": 30 },
///   "runs": [ { "name": "current" }, { "name": "interval-100", "set": { "interval_ms": 100 } } ] }
/// ```
/// (paths from the plan's folder; `data`, `db` optional: the app's own folders, copied for each run)
#[derive(Deserialize)]
struct SweepPlan {
    video: String,
    gold: String,
    #[serde(default)]
    data: Option<String>,
    #[serde(default)]
    db: Option<String>,
    #[serde(default)]
    repeat: Option<u32>,
    #[serde(default)]
    cooldown_s: Option<u64>,
    #[serde(default)]
    tail_s: Option<f64>,
    #[serde(default)]
    base: BTreeMap<String, u64>,
    runs: Vec<SweepRun>,
}

#[derive(Deserialize, Clone)]
struct SweepRun {
    name: String,
    #[serde(default)]
    set: BTreeMap<String, u64>,
}

/// A run's settings checked as `--set` checks them.
fn check_settings(name: &str, set: &BTreeMap<String, u64>) -> anyhow::Result<()> {
    for (k, v) in set {
        let Some((_, lo, hi)) = TIMING_KEYS.iter().find(|(key, _, _)| key == k) else {
            anyhow::bail!("run {name}: {k} is not one of {}", TIMING_KEYS.map(|t| t.0).join(", "));
        };
        if v < lo || v > hi {
            anyhow::bail!("run {name}: {k} {v} is outside {lo}..{hi} (the slider's range)");
        }
    }
    Ok(())
}

/// The order of the runs in round `round` (the same every time: a sweep can be repeated or resumed).
fn shuffled(n: usize, round: u32) -> Vec<usize> {
    let mut order: Vec<usize> = (0..n).collect();
    let mut x = 0x9E37_79B9_7F4A_7C15u64 ^ (u64::from(round) + 1).wrapping_mul(0xD1B5_4A32_D192_ED03);
    for i in (1..n).rev() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        order.swap(i, (x % (i as u64 + 1)) as usize);
    }
    order
}

fn sweep(plan_file: &Path, out: &Path) -> anyhow::Result<()> {
    let plan: SweepPlan = serde_json::from_slice(&std::fs::read(plan_file)?).map_err(|e| anyhow::anyhow!("{}: {e}", plan_file.display()))?;
    let here = plan_file.parent().map(Path::to_path_buf).unwrap_or_default();
    let at = |p: &str| if Path::new(p).is_absolute() { PathBuf::from(p) } else { here.join(p) };
    let (video, gold) = (at(&plan.video), at(&plan.gold));
    anyhow::ensure!(video.is_file(), "no video {}", video.display());
    anyhow::ensure!(gold.is_file(), "no reference {}", gold.display());
    anyhow::ensure!(!plan.runs.is_empty(), "no runs");
    check_settings("base", &plan.base)?;
    let mut names = std::collections::HashSet::new();
    for r in &plan.runs {
        anyhow::ensure!(!r.name.is_empty() && r.name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)), "run name {:?}: letters, digits, - _ . only", r.name);
        anyhow::ensure!(names.insert(r.name.clone()), "run name {} twice", r.name);
        check_settings(&r.name, &r.set)?;
    }
    std::fs::create_dir_all(out)?;
    let exe = std::env::current_exe()?;
    let (repeat, cooldown) = (plan.repeat.unwrap_or(1).clamp(1, 20), Duration::from_secs(plan.cooldown_s.unwrap_or(30).min(600)));
    let total = plan.runs.len() * repeat as usize;
    let mut done = 0;
    for round in 0..repeat {
        for i in shuffled(plan.runs.len(), round) {
            let run = &plan.runs[i];
            done += 1;
            let report = out.join(format!("{}.{}.json", run.name, round + 1));
            if report.is_file() {
                eprintln!("sweep {done}/{total}: {} (round {}) done before", run.name, round + 1);
                continue;
            }
            // (the run's own settings over the base)
            let mut set = plan.base.clone();
            set.extend(run.set.clone());
            eprintln!("sweep {done}/{total}: {} (round {}) {set:?}", run.name, round + 1);
            let mut cmd = std::process::Command::new(&exe);
            cmd.arg("--replay-video").arg(&video).arg("--gold").arg(&gold).arg("--report").arg(&report);
            if let Some(d) = &plan.data {
                cmd.arg("--data").arg(at(d));
            }
            if let Some(d) = &plan.db {
                cmd.arg("--db").arg(at(d));
            }
            if let Some(t) = plan.tail_s {
                cmd.arg("--tail").arg(t.to_string());
            }
            for (k, v) in &set {
                cmd.arg("--set").arg(format!("{k}={v}"));
            }
            let status = cmd.status()?;
            if !status.success() {
                eprintln!("sweep: {} (round {}) failed ({status}): left out", run.name, round + 1);
                let _ = std::fs::remove_file(&report);
            }
            if done < total {
                std::thread::sleep(cooldown);
            }
        }
    }
    // the table: every run, then each run's average over the rounds
    let mut rows = Vec::new();
    for round in 0..repeat {
        for run in &plan.runs {
            let report = out.join(format!("{}.{}.json", run.name, round + 1));
            if let Some(r) = std::fs::read(&report).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
                rows.push(sweep_row(&run.name, round + 1, &r));
            }
        }
    }
    let averages: Vec<Value> = plan.runs.iter().filter_map(|run| average_rows(&run.name, &rows.iter().filter(|r| r["name"] == run.name.as_str()).collect::<Vec<_>>())).collect();
    std::fs::write(out.join("sweep.json"), serde_json::to_string_pretty(&json!({ "plan": plan_file.display().to_string(), "averages": averages, "runs": rows }))?)?;
    std::fs::write(out.join("sweep.csv"), to_csv(&averages))?;
    eprintln!("\n{:<22} {:>5} {:>5} {:>5} {:>4} {:>6} {:>7} {:>7} {:>7} {:>7} {:>7}", "run", "int", "stab", "clear", "fps", "S", "p50", "p90", "stays", "cpuApp", "cpuAll");
    for a in &averages {
        let n = |k: &str| a[k].as_f64().map(|v| format!("{v}")).unwrap_or_else(|| "-".into());
        eprintln!(
            "{:<22} {:>5} {:>5} {:>5} {:>4} {:>6} {:>7} {:>7} {:>7} {:>7} {:>7}",
            a["name"].as_str().unwrap_or(""), n("interval_ms"), n("stable_ms"), n("clear_after_ms"), n("capture_fps"), n("S"), n("latency_p50"), n("latency_p90"), n("linger_p50"), n("cpu_app_pct"), n("cpu_all_pct")
        );
    }
    eprintln!("sweep: {} runs → {}", rows.len(), out.join("sweep.csv").display());
    Ok(())
}

/// One run of a sweep as a row of numbers (the settings it had, how it did, what it cost).
fn sweep_row(name: &str, round: u32, r: &Value) -> Value {
    let (st, ev, s) = (&r["settings"], &r["evaluation"], &r["evaluation"]["summary"]);
    let mut row = json!({
        "name": name, "round": round,
        "capture_fps": st["capture_fps"], "interval_ms": st["interval_ms"], "stable_ms": st["stable_ms"], "clear_after_ms": st["clear_after_ms"],
        "D": s["D"], "T": s["T"], "S": s["S"], "S_on_time": s["S_on_time"], "S_late": s["S_late"],
        "latency_p50": s["latency_ms"]["p50"], "latency_p90": s["latency_ms"]["p90"],
        "linger_p50": s["linger_ms"]["p50"], "linger_p90": s["linger_ms"]["p90"], "sends_avg": s["sends_avg"], "shows_avg": s["shows_avg"],
        "short_S": ev["short_lines"]["S"], "cer_avg": s["cer_avg"], "order_violations": ev["order_violations"], "wrong_displays": ev["wrong_displays"],
        "cpu_app_pct": r["cpu"]["app_pct"], "cpu_all_pct": r["cpu"]["all_pct"], "cpu_app_core_pct": r["cpu"]["app_core_pct"],
        "ocr_avg_ms": r["reads"]["ocr_avg_ms"], "pass_avg_ms": r["reads"]["pass_avg_ms"], "fps_p50": r["reads"]["fps"]["p50"],
    });
    // each area's shown share (the dialogue's subtitles first of all)
    if let (Some(by_area), Some(obj)) = (ev["by_area"].as_object(), row.as_object_mut()) {
        for (area, t) in by_area {
            obj.insert(format!("S_{area}"), t["S"].clone());
            obj.insert(format!("latency_p50_{area}"), t["latency_ms"]["p50"].clone());
        }
    }
    row
}

/// A run's rounds averaged (numbers only; the lowest and highest latency and CPU kept too).
fn average_rows(name: &str, rows: &[&Value]) -> Option<Value> {
    let first = rows.first()?;
    let mut out = serde_json::Map::new();
    out.insert("name".into(), json!(name));
    out.insert("rounds".into(), json!(rows.len()));
    for (k, _) in first.as_object()?.iter().filter(|(k, _)| *k != "name" && *k != "round") {
        let v: Vec<f64> = rows.iter().filter_map(|r| r[k].as_f64()).collect();
        let avg = if v.is_empty() { Value::Null } else { json!((v.iter().sum::<f64>() / v.len() as f64 * 1000.0).round() / 1000.0) };
        out.insert(k.clone(), avg);
        if matches!(k.as_str(), "latency_p50" | "latency_p90" | "cpu_app_pct" | "cpu_all_pct") && !v.is_empty() {
            let (lo, hi) = v.iter().fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(*x), hi.max(*x)));
            out.insert(format!("{k}_min"), json!(lo));
            out.insert(format!("{k}_max"), json!(hi));
        }
    }
    Some(Value::Object(out))
}

/// Rows as CSV: the run and its settings first, then how it did and what it cost, then the rest.
fn to_csv(rows: &[Value]) -> String {
    const FIRST: [&str; 18] = [
        "name", "rounds", "interval_ms", "stable_ms", "clear_after_ms", "capture_fps", "S", "S_on_time", "S_late", "D", "T",
        "latency_p50", "latency_p90", "linger_p50", "linger_p90", "cpu_app_pct", "cpu_all_pct", "cpu_app_core_pct",
    ];
    let Some(keys) = rows.first().and_then(|r| r.as_object()).map(|o| o.keys().cloned().collect::<Vec<_>>()) else { return String::new() };
    let mut cols: Vec<String> = FIRST.iter().filter(|k| keys.iter().any(|x| x == *k)).map(|k| k.to_string()).collect();
    cols.extend(keys.into_iter().filter(|k| !FIRST.contains(&k.as_str())));
    let cell = |v: &Value| match v {
        Value::Null => String::new(),
        Value::String(s) => format!("\"{}\"", s.replace('"', "\"\"")),
        other => other.to_string(),
    };
    let mut out = cols.join(",") + "\n";
    for r in rows {
        out += &cols.iter().map(|c| cell(&r[c.as_str()])).collect::<Vec<_>>().join(",");
        out += "\n";
    }
    out
}

// ------------------------------------------------------------------------------------- a session's log

/// `--summarize lines.log [--from <Unix ms>] [--to <Unix ms>] [--report out.json]`: what the
/// measurement log says about a session played with the app (no reference needed): how fast lines went
/// up after their English appeared, what the CPU did (this app and the whole PC, the Xbox player's
/// video included), each second's reading times and frames, the TV's drawing, what was left out and
/// why — over the whole session and minute by minute (a PC slowing down as it warms up shows there).
fn summarize(log: &Path, from: Option<u64>, to: Option<u64>, report: &Path) -> anyhow::Result<()> {
    // every file of the session, in order (a session's parts; or the older single file's older copy first)
    let mut events: Vec<Value> = Vec::new();
    for f in linelog::session_files(log) {
        if let Ok(text) = std::fs::read_to_string(&f) {
            events.extend(text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()));
        }
    }
    let t = |e: &Value| e["t"].as_u64().unwrap_or(0);
    events.retain(|e| from.is_none_or(|f| t(e) >= f) && to.is_none_or(|x| t(e) <= x));
    events.sort_by_key(|e| t(e));
    anyhow::ensure!(!events.is_empty(), "no events in {} (is the measurement log on?)", log.display());
    let summary = session_summary(&events);
    eprintln!(
        "session: {} min · lines shown {} (late {}) · English → Arabic p50 {} ms p90 {} ms · CPU this app p50 {} % · the whole PC p50 {} % p90 {} % · frames {} /s · reading pass p50 {} ms",
        summary["minutes"], summary["counts"]["shown"], summary["counts"]["late"], summary["latency_ms"]["p50"], summary["latency_ms"]["p90"],
        summary["cpu_app_pct"]["p50"], summary["cpu_all_pct"]["p50"], summary["cpu_all_pct"]["p90"], summary["fps"]["p50"], summary["pass_avg_ms"]["p50"]
    );
    std::fs::write(report, serde_json::to_string_pretty(&summary)?)?;
    eprintln!("session summary → {}", report.display());
    Ok(())
}

pub fn session_summary(events: &[Value]) -> Value {
    let t = |e: &Value| e["t"].as_u64().unwrap_or(0);
    let of = |kind: &'static str| events.iter().filter(move |e| e["ev"] == kind);
    let nums = |kind: &'static str, f: &dyn Fn(&Value) -> Option<f64>| of(kind).filter_map(f).collect::<Vec<f64>>();
    let (t0, t1) = (events.first().map(t).unwrap_or(0), events.last().map(t).unwrap_or(0));
    let count = |kind: &'static str| of(kind).count();
    let mut reasons: BTreeMap<String, u64> = BTreeMap::new();
    for e in of("filtered") {
        *reasons.entry(e["reason"].as_str().unwrap_or("?").to_string()).or_default() += 1;
    }
    let latency = |e: &Value| Some(t(e).checked_sub(e["at"].as_u64()?)? as f64);
    // minute by minute: the CPU, the reading, the lines and how fast they went up
    #[derive(Default)]
    struct Minute {
        app: Vec<f64>,
        all: Vec<f64>,
        pass: Vec<f64>,
        preview: Vec<f64>,
        latency: Vec<f64>,
    }
    let mut minutes: BTreeMap<u64, Minute> = BTreeMap::new();
    for e in events {
        let m = (t(e).saturating_sub(t0)) / 60_000;
        let slot = minutes.entry(m).or_default();
        if e["ev"] == "reads" {
            slot.app.extend(e["cpu_app"].as_f64());
            slot.all.extend(e["cpu_all"].as_f64());
            slot.pass.extend(e["pass_avg"].as_f64());
            slot.preview.extend(e["preview_fps"].as_f64());
        } else if e["ev"] == "shown" {
            slot.latency.extend(latency(e));
        }
    }
    let avg = |v: &[f64]| if v.is_empty() { Value::Null } else { json!((v.iter().sum::<f64>() / v.len() as f64 * 10.0).round() / 10.0) };
    let timeline: Vec<Value> = minutes
        .iter()
        .map(|(m, x)| {
            json!({
                "minute": m, "cpu_app_pct": avg(&x.app), "cpu_all_pct": avg(&x.all), "pass_avg_ms": avg(&x.pass),
                "preview_fps": avg(&x.preview), "shown": x.latency.len(), "latency_ms_avg": avg(&x.latency),
            })
        })
        .collect();
    // the settings in use, each from when it was (the log says them when it starts and when they change)
    let settings: Vec<Value> = of("settings")
        .map(|e| {
            let mut v = e.clone();
            if let Some(o) = v.as_object_mut() {
                o.remove("ev");
            }
            v
        })
        .collect();
    let stages: serde_json::Map<String, Value> = {
        let mut parts: BTreeMap<String, Vec<f64>> = BTreeMap::new();
        for e in of("reads") {
            for (k, v) in e["stages"].as_object().into_iter().flatten() {
                parts.entry(k.clone()).or_default().extend(v.as_f64());
            }
        }
        parts.iter().map(|(k, v)| (k.clone(), spread(v))).collect()
    };
    // the sizes read for text (the game window's)
    let mut sizes: BTreeMap<String, u64> = BTreeMap::new();
    for e in of("reads") {
        if let (Some(w), Some(h)) = (e["frame_w"].as_u64(), e["frame_h"].as_u64()) {
            *sizes.entry(format!("{w}x{h}")).or_default() += 1;
        }
    }
    json!({
        "from_unix_ms": t0, "to_unix_ms": t1, "minutes": ((t1 - t0) as f64 / 60_000.0 * 10.0).round() / 10.0,
        "counts": {
            "seen": count("seen"), "sent": count("sent"), "translated": count("translated"),
            "from_memory": of("translated").filter(|e| e["hit"] == true).count(), "shown": count("shown"),
            "late": of("shown").filter(|e| e["late"] == true).count(), "skipped": count("skipped"),
            "replaced": count("replaced"), "dropped": count("dropped"), "hidden": count("hidden"),
        },
        // (from the English appearing — as first read — to its Arabic up)
        "latency_ms": spread(&nums("shown", &latency)),
        // (from the frame's capture to its first reading: the frame's age and the reading)
        "first_read_ms": spread(&nums("seen", &|e| Some(t(e).checked_sub(e["captured"].as_u64()?)? as f64))),
        "translate_ms": {
            "memory": spread(&nums("translated", &|e| (e["hit"] == true).then(|| e["ms"].as_f64()).flatten())),
            "translator": spread(&nums("translated", &|e| (e["hit"] == false && e["ok"] == true).then(|| e["ms"].as_f64()).flatten())),
        },
        "shown_ms": spread(&nums("hidden", &|e| e["shown_ms"].as_f64())),
        "cpu_app_pct": spread(&nums("reads", &|e| e["cpu_app"].as_f64())),
        "cpu_all_pct": spread(&nums("reads", &|e| e["cpu_all"].as_f64())),
        "fps": spread(&nums("reads", &|e| e["fps"].as_f64())),
        // (the picture in the app's window: 0 while it isn't watched)
        "preview_fps": spread(&nums("reads", &|e| e["preview_fps"].as_f64())),
        "preview_on_seconds": of("reads").filter(|e| e["preview_fps"].as_f64().is_some_and(|p| p > 0.0)).count(),
        "frame_sizes_seconds": sizes,
        "settings": settings,
        "pass_avg_ms": spread(&nums("reads", &|e| e["pass_avg"].as_f64())),
        // (where a pass's time goes: each part's ms a pass, over the seconds that have it)
        "stages_ms": stages,
        "ocr_avg_ms": spread(&nums("reads", &|e| e["ocr_avg"].as_f64())),
        "tv": {
            "sent_to_drawn_ms": spread(&nums("tv_drawn", &|e| Some(e["est"].as_f64()? - e["sent"].as_f64()?))),
            "draw_ms": spread(&nums("tv_drawn", &|e| e["draw_ms"].as_f64())),
        },
        "filtered": reasons,
        "timeline": timeline,
    })
}

// ------------------------------------------------------------------------------------- reference draft

struct Open {
    area: String,
    key: String,
    texts: HashMap<String, u32>,
    start_ms: u64,
    last_ms: u64,
    frames: u32,
}

/// A first draft of the reference: each line read in the enabled areas (stacked subtitles line by line,
/// short ones too), with when it was on screen. To check by hand: a reading is not the truth.
fn gold_draft(video: &str, out: &Path, fps: f64) -> anyhow::Result<()> {
    let cfg = Config::load(&crate::config_path());
    let areas: Vec<config::Area> = cfg.areas.iter().filter(|a| a.enabled).cloned().collect();
    let (w, h) = video_size(video)?;
    let (mut child, mut pipe) = decode(video, fps)?;
    Ocr::init_thread();
    let ocr = Ocr::new()?;
    let step_ms = (1000.0 / fps) as u64;
    let mut frame = vec![0u8; (w * h * 4) as usize];
    let (mut open, mut done): (Vec<Open>, Vec<Open>) = (Vec::new(), Vec::new());
    let mut n = 0u64;
    while pipe.read_exact(&mut frame).is_ok() {
        let t = n * 1000 / fps.max(0.001) as u64;
        let t = if fps.fract() == 0.0 { t } else { (n as f64 * 1000.0 / fps) as u64 };
        n += 1;
        for area in &areas {
            for text in read_lines(&ocr, &cfg, area, &frame, w, h) {
                let key = linelog::norm(&text);
                if key.is_empty() {
                    continue;
                }
                match open.iter_mut().find(|o| o.area == area.id && similarity(&o.key, &key) >= ALIKE) {
                    Some(o) => {
                        o.last_ms = t;
                        o.frames += 1;
                        *o.texts.entry(text).or_default() += 1;
                    }
                    None => open.push(Open { area: area.id.clone(), key, texts: HashMap::from([(text, 1)]), start_ms: t, last_ms: t, frames: 1 }),
                }
            }
        }
        // gone for two frames: closed
        let (keep, gone): (Vec<Open>, Vec<Open>) = open.into_iter().partition(|o| o.last_ms + 2 * step_ms >= t);
        open = keep;
        done.extend(gone);
        if n % 600 == 0 {
            eprintln!("gold-draft: {:.0} min", t as f64 / 60000.0);
        }
    }
    let _ = child.wait();
    done.extend(open);
    done.sort_by_key(|o| (o.start_ms, o.area.clone()));
    let lines: Vec<Value> = done
        .iter()
        .filter(|o| o.frames >= 2 || fps < 4.0)
        .enumerate()
        .map(|(i, o)| {
            // the reading seen most often
            let text = o.texts.iter().max_by_key(|(t, c)| (**c, t.len())).map(|(t, _)| t.clone()).unwrap_or_default();
            let short = text.chars().filter(|c| c.is_alphabetic()).count() < 4;
            json!({ "id": i + 1, "area": o.area, "start_ms": o.start_ms, "end_ms": o.last_ms + step_ms, "text": text, "short": short, "frames": o.frames, "check": true })
        })
        .collect();
    std::fs::write(out, serde_json::to_string_pretty(&lines)?)?;
    eprintln!("gold-draft: {} lines → {} (check each: text, times; delete what isn't the game's line; add missed ones)", lines.len(), out.display());
    Ok(())
}

/// The lines read in an area of a frame, as the reading takes them (stacked areas line by line), without
/// the reading's own filters: a short line ("No.") is kept for the reference.
fn read_lines(ocr: &Ocr, cfg: &Config, area: &config::Area, frame: &[u8], w: u32, h: u32) -> Vec<String> {
    let join = |words: &[ocr::Word]| ocr::fix_contractions(&words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "));
    let letters = |t: &str| t.chars().any(|c| c.is_alphabetic());
    if cfg.fx(&area.id).stacks(&area.id) {
        // (as the app reads them since 1.6.5: the profile's taller stacks, and a block a place up read too)
        let grown = config::stack_grown(area, cfg.tall_stacks());
        let (crop, all, _) = engine::read_stacked(ocr, frame, w, h, area, &grown);
        let Some(crop) = crop else { return Vec::new() };
        let mut words = ocr::bottom_stack(&all, crop.h as f64);
        if words.is_empty() {
            words = ocr::lifted_stack(&all, crop.h as f64);
        }
        let n = words.iter().map(|w| w.line + 1).max().unwrap_or(0);
        return (0..n)
            .map(|l| join(&words.iter().filter(|w| w.line == l).cloned().collect::<Vec<_>>()))
            .filter(|t| letters(t) && ocr::looks_like_words(t))
            .collect();
    }
    let Some(crop) = Crop::from_frame(frame, w, h, area.x, area.y, area.w, area.h) else { return Vec::new() };
    let Ok((mut words, _)) = ocr.recognize_checked(&crop) else { return Vec::new() };
    if area.centered_only {
        words = ocr::centered_words(&words, area.x.clamp(0.0, 1.0) * w as f64, w as f64);
    }
    let text = join(&words);
    if letters(&text) && ocr::looks_like_words(&text) { vec![text] } else { Vec::new() }
}

/// The frames named (`.png`/`.jpg` files, and those in the folders named, sorted by name).
fn frame_files<'a>(args: impl Iterator<Item = &'a String>) -> Vec<PathBuf> {
    let pic = |p: &Path| p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("png") || e.eq_ignore_ascii_case("jpg"));
    let mut out = Vec::new();
    for a in args {
        let p = PathBuf::from(a);
        if p.is_dir() {
            let mut inside: Vec<PathBuf> = std::fs::read_dir(&p).map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).filter(|f| pic(f)).collect()).unwrap_or_default();
            inside.sort();
            out.extend(inside);
        } else if pic(&p) {
            out.push(p);
        }
    }
    out
}

/// A saved frame as the capture gives it.
fn frame_of(file: &Path) -> anyhow::Result<FrameData> {
    let img = image::open(file)?.to_rgba8();
    let (w, h) = img.dimensions();
    Ok(FrameData { w, h, rgba: img.into_raw(), seq: 1 })
}

/// `--fork-hud <frames>…`: this copy's overlays on Xbox (fork/hud.rs) on saved frames, as the reader reads them with
/// their switches on: the bottom right's buttons and their prompts, a vehicle's card, the prompts in the scene.
fn hud_probe(files: &[PathBuf]) -> anyhow::Result<()> {
    use vi_translator_core::fork::{hud, xbox_pages};
    xbox_pages::set_switch(true);
    xbox_pages::follow("xbox:probe");
    Ocr::init_thread();
    let ocr = Ocr::new()?;
    for file in files {
        let f = frame_of(file)?;
        let t = Instant::now();
        let (buttons, prompts, card) = hud::read_frame(&f, &ocr);
        let bottom_ms = t.elapsed().as_millis();
        let t = Instant::now();
        let (found, scene) = hud::read_scene_frame(&f, &ocr);
        let scene_ms = t.elapsed().as_millis();
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("?");
        println!("== {name} {}x{}: {} buttons, {} prompts ({bottom_ms} ms); scene {found} found, {} read ({scene_ms} ms)", f.w, f.h, buttons.len(), prompts.len(), scene.len());
        for p in &prompts {
            println!("   prompt {:?} at {:?} button {:?}", p.en, p.text, p.icon);
        }
        if let Some(c) = card {
            println!("   card {:?} at {:?}: {:?}", c.name, c.rect, c.rows.iter().map(|(t, v, i)| (t.as_str(), v.as_str(), i.is_some())).collect::<Vec<_>>());
        }
        // (`VIT_HUD_WORDS`: the words read where a card would be, over the BACK button)
        if std::env::var_os("VIT_HUD_WORDS").is_some() {
            if let Some(back) = prompts.iter().find(|p| p.en == "BACK") {
                for w in hud::card_words(&f, &ocr, back.icon) {
                    println!("   word {:?} at {:?}", w.text, w.rect);
                }
            }
        }
        for p in &scene {
            println!("   scene {:?} at {:?} button {:?} fg {:?}", p.en, p.text, p.icon, p.fg);
        }
    }
    Ok(())
}

/// `--fork-hud-steps <frames>…`: the reader's own pass over each frame ten times, 100 ms apart, both switches on: the
/// time of each pass (the first reads; the others look, as on a still picture), and the overlays a TV is then sent.
fn hud_steps(files: &[PathBuf]) -> anyhow::Result<()> {
    use vi_translator_core::fork::{hud, xbox_pages};
    xbox_pages::set_switch(true);
    xbox_pages::follow("xbox:probe");
    hud::set_prompts(true);
    hud::set_vehicle(true);
    Ocr::init_thread();
    let ocr = Ocr::new()?;
    let known = |en: &str| Some(format!("ar:{en}"));
    for file in files {
        let f = frame_of(file)?;
        let mut times = Vec::new();
        for _ in 0..10 {
            let t = Instant::now();
            hud::step(&f, &ocr, &known, &mut |_| {}, false, false, false);
            times.push(t.elapsed().as_millis());
            std::thread::sleep(Duration::from_millis(100));
        }
        let mut st = json!({});
        hud::into_state(&mut st);
        let drawn: Vec<String> = st["fork_hud"]
            .as_array()
            .map(|a| a.iter().map(|x| format!("{}:{}", x["id"].as_str().unwrap_or(""), x["items"].as_array().map_or(x["rows"].as_array().map_or(0, |r| r.len()), |i| i.len()))).collect())
            .unwrap_or_default();
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("?");
        println!("{name}: passes {times:?} ms; drawn {drawn:?}");
        // (the next frame from nothing: the phone up puts them all away)
        hud::step(&f, &ocr, &known, &mut |_| {}, true, false, false);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(kind: &str, fields: Value) -> Value {
        let mut v = fields;
        v["ev"] = json!(kind);
        v
    }

    #[test]
    fn fork_settings_are_set_as_their_sliders_set_them() {
        let args: Vec<String> = ["x", "--set", "interval_ms=100", "--set", "capture_fps=12"].iter().map(|s| s.to_string()).collect();
        let sets = settings_given(&args).unwrap();
        assert_eq!(sets, vec![("interval_ms".to_string(), 100), ("capture_fps".to_string(), 12)]);
        // (outside a slider's range, or not a setting: refused)
        for bad in ["interval_ms=5", "clear_after_ms=4000", "speed=3", "stable_ms=abc", "stable_ms"] {
            let a: Vec<String> = ["x", "--set", bad].iter().map(|s| s.to_string()).collect();
            assert!(settings_given(&a).is_err(), "{bad}");
        }
        // the game's timing in use (its layout's): moving one slider keeps the other two as they were in use
        let mut c = Config::default();
        c.timing_custom = Some(false);
        let gta = c.builtins.iter_mut().find(|p| p.id == c.profile).expect("the profile in use");
        gta.timing = config::Timing { interval_ms: 40, stable_ms: 200, clear_after_ms: 500 };
        apply_settings(&mut c, &sets);
        assert_eq!(c.timing(), (100, 200, 500));
        assert_eq!((c.timing_custom, c.capture_fps), (Some(true), 12));
        assert_eq!(settings_in_use(&c)["interval_ms"], 100);
    }

    #[test]
    fn fork_a_sweep_shuffles_each_round_the_same_way_every_time() {
        for round in 0..4 {
            let a = shuffled(7, round);
            assert_eq!(a, shuffled(7, round), "the same order every time");
            let mut sorted = a.clone();
            sorted.sort_unstable();
            assert_eq!(sorted, (0..7).collect::<Vec<_>>(), "every run once");
        }
        assert_ne!(shuffled(7, 0), shuffled(7, 1), "another order each round");
        // the rounds averaged, the spread of latency and CPU kept
        let rows = [json!({ "name": "a", "round": 1, "S": 0.9, "latency_p50": 150.0, "cpu_app_pct": 20.0 }), json!({ "name": "a", "round": 2, "S": 0.8, "latency_p50": 170.0, "cpu_app_pct": 30.0 })];
        let avg = average_rows("a", &rows.iter().collect::<Vec<_>>()).unwrap();
        assert_eq!((avg["S"].as_f64(), avg["latency_p50"].as_f64(), avg["latency_p50_min"].as_f64(), avg["cpu_app_pct_max"].as_f64()), (Some(0.85), Some(160.0), Some(150.0), Some(30.0)));
        assert_eq!(to_csv(&[avg]).lines().count(), 2);
    }

    #[test]
    fn fork_the_example_sweep_plan_is_one_the_sweep_takes() {
        let plan: SweepPlan = serde_json::from_str(include_str!("../../.fork/sweep-plan.example.json")).expect("the plan reads");
        check_settings("base", &plan.base).unwrap();
        for r in &plan.runs {
            check_settings(&r.name, &r.set).unwrap();
        }
        assert!(plan.runs.iter().any(|r| r.set.is_empty()), "the settings in use, to compare with");
    }

    #[test]
    fn fork_a_sessions_log_is_summed_up() {
        let s = 2_000_000u64;
        let events = vec![
            ev("settings", json!({ "capture_fps": 12, "preview_fps": 60, "picture_4k": true, "interval_ms": 16, "stable_ms": 0, "clear_after_ms": 70, "timing_custom": false, "t": s })),
            ev("reads", json!({ "cpu_app": 20.0, "cpu_all": 60.0, "fps": 12.0, "preview_fps": 58.0, "frame_w": 2560, "frame_h": 1600, "pass_avg": 90.0, "ocr_avg": 30.0, "t": s })),
            ev("seen", json!({ "area": "subtitles", "captured": s + 900, "t": s + 1000 })),
            ev("translated", json!({ "area": "subtitles", "seq": 1, "ok": true, "hit": true, "ms": 0.4, "t": s + 1010 })),
            ev("shown", json!({ "area": "subtitles", "seq": 1, "at": s + 1000, "late": false, "t": s + 1150 })),
            ev("filtered", json!({ "area": "subtitles", "reason": "clean", "t": s + 2000 })),
            ev("reads", json!({ "cpu_app": 40.0, "cpu_all": 80.0, "fps": 12.0, "preview_fps": 0.0, "frame_w": 2560, "frame_h": 1600, "pass_avg": 110.0, "ocr_avg": 35.0, "t": s + 61_000 })),
            ev("tv_drawn", json!({ "sent": (s + 1200) as f64, "est": (s + 1260) as f64, "draw_ms": 30.0, "t": s + 1300 })),
        ];
        let r = session_summary(&events);
        assert_eq!(r["counts"]["shown"], 1);
        assert_eq!(r["latency_ms"]["p50"], 150.0);
        assert_eq!(r["first_read_ms"]["p50"], 100.0);
        assert_eq!(r["cpu_all_pct"]["max"], 80.0);
        assert_eq!(r["tv"]["sent_to_drawn_ms"]["p50"], 60.0);
        assert_eq!(r["filtered"]["clean"], 1);
        assert_eq!(r["timeline"].as_array().map(Vec::len), Some(2), "minute by minute");
        assert_eq!(r["settings"][0]["picture_4k"], true);
        assert_eq!(r["preview_on_seconds"], 1, "the preview made frames one second of two");
        assert_eq!(r["frame_sizes_seconds"]["2560x1600"], 2);
        assert_eq!(r["timeline"][0]["preview_fps"], 58.0);
    }

    #[test]
    fn fork_a_line_is_found_in_a_block_and_in_a_misreading() {
        assert_eq!(found_in("Tourist: Eyes on the road! Lucia: No.", "No."), 1.0);
        assert!(found_in("Meet me at the dacks.", "Meet me at the docks.") >= ALIKE);
        assert!(found_in("Get in the car.", "Meet me at the docks.") < ALIKE);
        // (whole words: "No." is not in "now")
        assert!(found_in("Get in the car, now!", "No.") < ALIKE);
    }

    #[test]
    fn fork_the_measurement_follows_each_reference_line() {
        let s = 1_000_000u64; // the video's start (Unix ms)
        let gold = vec![
            GoldLine { id: json!(1), area: "subtitles".into(), start_ms: 1000, end_ms: 3000, text: "Meet me at the docks.".into(), short: None, from_ms: None, until_ms: None },
            GoldLine { id: json!(2), area: "subtitles".into(), start_ms: 4000, end_ms: 4600, text: "No.".into(), short: None, from_ms: None, until_ms: None },
            GoldLine { id: json!(3), area: "subtitles".into(), start_ms: 5000, end_ms: 6000, text: "Get in the car, now!".into(), short: None, from_ms: None, until_ms: None },
        ];
        let events = vec![
            ev("seen", json!({ "area": "subtitles", "text": "Meet me at the docks.", "captured": s + 1050, "t": s + 1100 })),
            ev("sent", json!({ "area": "subtitles", "seq": 1, "en": "Meet me at the docks.", "parts": [], "at": s + 1050, "t": s + 1200 })),
            ev("translated", json!({ "area": "subtitles", "seq": 1, "ok": true, "hit": true, "t": s + 1210 })),
            ev("shown", json!({ "area": "subtitles", "seq": 1, "en": "Meet me at the docks.", "at": s + 1050, "late": false, "t": s + 1250 })),
            ev("hidden", json!({ "area": "subtitles", "seq": 1, "shown_ms": 1800, "t": s + 3050 })),
            // "No." read, but left out for being too short
            ev("filtered", json!({ "area": "subtitles", "reason": "clean", "text": "No.", "t": s + 4100 })),
            // the third: sent, translated late, its English gone: up for 40 ms
            ev("sent", json!({ "area": "subtitles", "seq": 3, "en": "Get in the car, now!", "parts": [], "at": s + 5050, "t": s + 5150 })),
            ev("translated", json!({ "area": "subtitles", "seq": 3, "ok": true, "hit": false, "t": s + 6400 })),
            ev("shown", json!({ "area": "subtitles", "seq": 3, "en": "Get in the car, now!", "at": s + 5050, "late": true, "t": s + 6420 })),
            ev("hidden", json!({ "area": "subtitles", "seq": 3, "shown_ms": 40, "t": s + 6460 })),
            // something shown that isn't on screen, and after a newer line (seq 3): out of order
            ev("shown", json!({ "area": "subtitles", "seq": 2, "en": "Grrr bzzt", "at": s + 4500, "late": false, "t": s + 6500 })),
        ];
        let r = evaluate(&events, &gold, s, 1.0, 300);
        assert_eq!(r["summary"]["lines"], 3.0);
        assert_eq!(r["summary"]["S"], 0.333);
        assert_eq!(r["lines"][0]["latency_ms"], 250);
        assert_eq!(r["lines"][0]["on_time"], true);
        assert_eq!(r["lines"][1]["reason"], "filtered:clean");
        assert_eq!(r["lines"][1]["short"], true);
        assert_eq!(r["lines"][2]["reason"], "presenter:late_hidden");
        assert_eq!(r["loss_reasons"]["filtered:clean"], 1);
        // seq 2 shown after seq 3: an order violation
        assert_eq!(r["order_violations"], 1);
        assert_eq!(r["wrong_displays"], 1);
        assert_eq!(r["short_lines"]["lines"], 1.0);
        // its Arabic stayed 50 ms after the English went (up at 1250 for 1800 ms; the English gone at 3000)
        assert_eq!(r["lines"][0]["linger_ms"], 50);
        assert_eq!((r["lines"][0]["sends"].as_u64(), r["lines"][0]["shows"].as_u64()), (Some(1), Some(1)));
        assert_eq!(r["summary"]["sends_avg"], 1.0);
    }

    #[test]
    fn fork_a_line_whose_start_or_end_wasnt_seen_is_measured_within_what_is_known() {
        let s = 1_000_000u64;
        // first seen at 5000, after a stretch not seen from 2000; last seen at 7000, then not seen again until 9000
        let unsure = |from_ms, until_ms| {
            vec![GoldLine { id: json!(1), area: "subtitles".into(), start_ms: 5000, end_ms: 7000, text: "Let me make something clear.".into(), short: None, from_ms, until_ms }]
        };
        let events = vec![
            // the app saw it at 3500, before the reference did: it was up then
            ev("seen", json!({ "area": "subtitles", "text": "Let me make something clear.", "captured": s + 3500, "t": s + 3550 })),
            ev("sent", json!({ "area": "subtitles", "seq": 1, "en": "Let me make something clear.", "parts": [], "at": s + 3500, "t": s + 3560 })),
            ev("translated", json!({ "area": "subtitles", "seq": 1, "ok": true, "hit": false, "t": s + 7600 })),
            ev("shown", json!({ "area": "subtitles", "seq": 1, "en": "Let me make something clear.", "at": s + 3500, "late": false, "t": s + 7620 })),
            ev("hidden", json!({ "area": "subtitles", "seq": 1, "shown_ms": 900, "t": s + 8520 })),
        ];
        let r = evaluate(&events, &unsure(Some(2000), Some(9000)), s, 1.0, 300);
        let l = &r["lines"][0];
        assert_eq!((l["detected"].as_bool(), l["shown"].as_bool()), (Some(true), Some(true)), "found where it may have been up");
        assert!(l["latency_ms"].is_null() && l["linger_ms"].is_null(), "its start and end unknown: no time to show, no time after");
        assert!(l["on_time"].is_null(), "shown after it was last seen, while it may have been up still: not judged");
        assert_eq!(r["summary"]["S_timing_unknown"], 1.0);
        assert_eq!(r["wrong_displays"], 0);
        // the same, all of it seen: the app's reading before it came up isn't its; shown after it went, late
        let r = evaluate(&events, &unsure(None, None), s, 1.0, 300);
        assert_eq!((r["lines"][0]["detected"].as_bool(), r["lines"][0]["shown"].as_bool()), (Some(false), Some(false)));
        assert_eq!(r["lines"][0]["reason"], "not_seen");
    }

    /// `--replay-frames`: each file decoded once (two moments of the same frame share it), relative to the timeline's
    /// folder, each frame at its own size; the last up a second when no end is given, never past its own start; the
    /// frames in time order, else nothing is played.
    #[test]
    fn fork_a_timelines_frames_are_decoded_once_and_played_in_time_order() {
        let dir = std::env::temp_dir().join(format!("vit-timeline-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        image::RgbaImage::from_pixel(4, 2, image::Rgba([200, 10, 10, 255])).save(dir.join("a.png")).unwrap();
        image::RgbaImage::from_pixel(3, 3, image::Rgba([10, 10, 200, 255])).save(dir.join("b.png")).unwrap();
        let write = |name: &str, v: Value| {
            let p = dir.join(name);
            std::fs::write(&p, serde_json::to_vec(&v).unwrap()).unwrap();
            p
        };
        let frames = json!([{ "file": "a.png", "at_ms": 0 }, { "file": "b.png", "at_ms": 300, "card": "what a check expects" }, { "file": "a.png", "at_ms": 600 }]);
        let (stills, end) = load_timeline(&write("t.json", json!({ "frames": frames }))).unwrap();
        assert_eq!(stills.iter().map(|(at, s)| (*at, s.w, s.h)).collect::<Vec<_>>(), vec![(0, 4, 2), (300, 3, 3), (600, 4, 2)]);
        assert!(Arc::ptr_eq(&stills[0].1, &stills[2].1), "the same file is decoded once");
        assert_eq!(&stills[0].1.rgba[..4], &[200, 10, 10, 255]);
        assert_eq!(stills[1].1.name, "b.png");
        assert_eq!(end, 1600, "the last frame up a second when no end is given");
        assert_eq!(load_timeline(&write("t2.json", json!({ "frames": frames, "end_ms": 650 }))).unwrap().1, 650);
        assert_eq!(load_timeline(&write("t3.json", json!({ "frames": frames, "end_ms": 100 }))).unwrap().1, 601, "never before the last frame's start");
        let late = load_timeline(&write("t4.json", json!({ "frames": [{ "file": "a.png", "at_ms": 300 }, { "file": "b.png", "at_ms": 0 }] })));
        assert!(late.is_err_and(|e| e.to_string().contains("time order")));
        assert!(load_timeline(&write("t5.json", json!({ "frames": [] }))).is_err());
        assert!(load_timeline(&write("t6.json", json!({ "frames": [{ "file": "c.png", "at_ms": 0 }] }))).is_err(), "a missing file");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// After the last picture: black pictures of its size, numbered on from it, taken at the capture's pace (not as
    /// fast as the reading asks, and never the last picture again).
    #[test]
    fn fork_the_replays_tail_is_black_pictures_at_the_capture_pace() {
        let latest = Mutex::new(Some(Arc::new(FrameData { w: 8, h: 4, rgba: vec![255; 8 * 4 * 4], seq: 10 })));
        // (the capture at 50 a second, 10 pictures taken already: the tail's 6 are due 200, 220 … 300 ms after t0)
        let (t0, mut n) = (Instant::now(), 10u64);
        play_tail(&mut n, t0, 50.0, 1.0, 0.11, (8, 4), &latest);
        let took = t0.elapsed();
        assert_eq!(n, 16, "ceil(0.11 s × 50) pictures");
        assert!(took >= Duration::from_millis(300), "at the capture's pace: {took:?}");
        let last = latest.lock().unwrap().clone().unwrap();
        assert_eq!((last.w, last.h, last.seq), (8, 4, 16));
        assert!(last.rgba.iter().all(|&b| b == 0), "black");
        // (and at twice the rate, twice as fast)
        let (t0, mut n) = (Instant::now(), 0u64);
        play_tail(&mut n, t0, 50.0, 2.0, 0.1, (8, 4), &latest);
        assert_eq!(n, 5);
        assert!(t0.elapsed() >= Duration::from_millis(40) && t0.elapsed() < Duration::from_millis(2000));
    }
}
