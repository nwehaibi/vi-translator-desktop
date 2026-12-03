//! fork: the dialogue reference and the session's measurement against it (Proposal A; FORK.md «عيّنات منطقة الحوار»).
//! Command line only, on the PC the session was played on: the samples never leave it.
//!
//! - `--fork-dialogue-reference <session folder> [--paddle [models]] [--out reference.json]`: the English lines that
//!   were on screen, from a dialogue sampler's session (fork_sampler.rs), read independently of the app's reading: each
//!   saved picture read by the reader the app does NOT read its subtitles with (PaddleOCR, the app reading them with
//!   the system's by default; the system's if the player chose PaddleOCR for them), with neither the app's filters
//!   nor its steadying; the other reader reads each new line too, as a check — its words over the line, in up to
//!   `CHECKS` pictures until it agrees. A line is a subtitle when it is centred in the frame, at the subtitles' size, in
//!   light letters (`subtitle_lines`). It is followed from picture to picture by its text: it was up from the first
//!   frame it was read in to the last frame known to show it (a picture with it, or a frame the same as one). Across a
//!   stretch the sampler didn't cover, `CARRY_MS` at the most, the same text is the same line (its time unseen said
//!   with it); a longer one ends it. A line next to a stretch not seen, or at the session's ends, says the earliest it
//!   may have come up and the latest it may have gone (`from_ms`, `until_ms`): the report looks for it in the log
//!   that far, and doesn't measure what wasn't seen of it. A subtitle wrapped onto two lines is one (`subtitles_of`).
//!   Where the two readers disagree, or the first one read it differently from picture to picture, or it is higher
//!   than subtitles are, the line is marked for review — review.html, with its pictures, next to the reference.
//!   Times: the frames' publish times (Unix ms), the measurement log's clock.
//! - `--fork-dialogue-report <session folder> --log <the session's lines log, any part> [--reference reference.json]
//!   [--out <folder>]`: the app's log of the session measured against the reference (replay.rs `evaluate`: each line
//!   detected, translated, shown in time or late, how well it was read, why it was lost; translations shown for
//!   nothing on screen), within the time the sampler covered, its uncovered stretches listed with their causes; on all
//!   the reference's lines, and on the ones not marked for review alone. report.json and report-ar.txt.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use vi_translator_core::config::Config;
use vi_translator_core::fork::linelog;
use vi_translator_core::ocr::{self, Crop, Ocr, Prep, Word};

use crate::ocr_engine::PlatformOcr;

/// The fork's dialogue tools: Some(exit code) when one was asked for.
pub fn cli(args: &[String]) -> Option<i32> {
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).filter(|v| !v.starts_with("--")).cloned();
    let finish = |r: anyhow::Result<()>| match r {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("error: {e:#}");
            1
        }
    };
    if let Some(session) = opt("--fork-dialogue-reference") {
        let out = opt("--out").map(PathBuf::from).unwrap_or_else(|| Path::new(&session).join("reference.json"));
        let models = opt("--paddle").map(PathBuf::from).unwrap_or_else(|| crate::data_dir().join("ocr-models").join("pp-ocrv6-medium"));
        return Some(finish(reference(Path::new(&session), &out, &models)));
    }
    if let Some(session) = opt("--fork-dialogue-report") {
        let Some(log) = opt("--log") else {
            eprintln!("usage: --fork-dialogue-report <session folder> --log <lines log> [--reference reference.json] [--out <folder>]");
            return Some(2);
        };
        let reference = opt("--reference").map(PathBuf::from).unwrap_or_else(|| Path::new(&session).join("reference.json"));
        let out = opt("--out").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(&session));
        return Some(finish(report(Path::new(&session), Path::new(&log), &reference, &out)));
    }
    None
}

// ------------------------------------------------------------------------------------- the session's index

/// A picture saved, and when the frames the same as it were published.
struct Picture {
    file: String,
    t: u64,
    /// the frame's size, and the region the picture is of (fractions of the frame)
    frame: (u32, u32),
    region: [f64; 4],
    /// frames the same as this picture after it (their times)
    same: Vec<u64>,
}

/// A session's index read: its pictures, its uncovered stretches, its start and end.
pub struct Index {
    pictures: Vec<Picture>,
    pub uncovered: Vec<Value>,
    pub start: Value,
    pub end: Value,
    pub first_t: Option<u64>,
    pub last_t: Option<u64>,
}

pub fn read_index(session: &Path) -> anyhow::Result<Index> {
    let text = std::fs::read_to_string(session.join("index.jsonl")).map_err(|e| anyhow::anyhow!("{}: {e}", session.join("index.jsonl").display()))?;
    let mut pictures: Vec<Picture> = Vec::new();
    let mut by_file: HashMap<String, usize> = HashMap::new();
    let (mut frame, mut region) = ((0u32, 0u32), [0.0f64; 4]);
    let (mut uncovered, mut start, mut end) = (Vec::new(), Value::Null, Value::Null);
    let (mut first_t, mut last_t) = (None, None);
    for v in text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        let t = v["t"].as_u64().unwrap_or(0);
        match (v["ev"].as_str(), v["k"].as_str()) {
            (Some("start"), _) => start = v,
            (Some("end"), _) => end = v,
            (Some("size"), _) => frame = (v["w"].as_u64().unwrap_or(0) as u32, v["h"].as_u64().unwrap_or(0) as u32),
            (Some("region"), _) => {
                if let Some(r) = v["region"].as_array() {
                    let g = |i: usize| r.get(i).and_then(Value::as_f64).unwrap_or(0.0);
                    region = [g(0), g(1), g(2), g(3)];
                }
            }
            (Some("uncovered"), _) => uncovered.push(v),
            (None, Some(k)) => {
                first_t.get_or_insert(t);
                last_t = Some(t);
                match k {
                    "saved" => {
                        let file = v["f"].as_str().unwrap_or_default().to_string();
                        by_file.insert(file.clone(), pictures.len());
                        pictures.push(Picture { file, t, frame, region, same: Vec::new() });
                    }
                    "same" => {
                        if let Some(&i) = v["of"].as_str().and_then(|f| by_file.get(f)) {
                            pictures[i].same.push(t);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    Ok(Index { pictures, uncovered, start, end, first_t, last_t })
}

// ------------------------------------------------------------------------------------- reading a picture

/// A line of text read in a picture: its text, its letters' top and bottom in the frame (fractions of its height), and
/// its letters' box in the picture (pixels: left, top, right, bottom).
#[derive(Clone, Debug)]
struct Read {
    text: String,
    top: f64,
    bottom: f64,
    letters: [u32; 4],
}

/// The light pixels of a picture: the letters of GTA VI's subtitles, white over their dark edge.
const LIGHT: u8 = 170;
/// Light letters: the share of the letters' box that is light at the least. On the player's frames a subtitle's line
/// measured 13.7 % to 25 % (and 16.6 % at the least on the replayed clip); the dark letters left — a menu's on a light
/// ground, a phone's reply, a dark scene read as words — 2 % to 5.5 %.
const LIGHT_SHARE: f64 = 0.08;
/// How far from the frame's centre a subtitle's line may be centred (a fraction of the frame's width).
const CENTRE: f64 = 0.015;

/// The picture's lines that look like subtitles, measured by their letters themselves — the light pixels within the
/// reader's box, which is padded (PaddleOCR's box of a short word, "Okay.", nearly twice its letters' height):
/// - a word of two letters at the least ("No." is one; "1f", "x 115m" — a floor's, a marker's — aren't);
/// - centred in the frame within `CENTRE` of its width, by the reader's box or by the letters (a speaker's name darker
///   than `LIGHT` moves the letters' centre; a stray word on the line, the box's). GTA VI's subtitles are centred to
///   0.001 of the frame on the player's frames; a phone's text in the middle of the picture is 0.018 off and more;
/// - 1.4 % to 6 % of the frame's height high;
/// - light: the letters across at least half the reader's box, and `LIGHT_SHARE` of the letters' box light.
///
/// The letters' rows are the run of rows with light pixels at the middle of the reader's box (its box is about the
/// letters, its padding around them): a bright ground the box reaches past the subtitle's dark edge (a light shirt
/// behind it, on the player's frames) is not the letters, the dark edge's rows between them.
fn subtitle_lines(words: &[Word], pic: &image::GrayImage, p: &Picture) -> Vec<Read> {
    let (pw, ph) = (pic.width() as f64, pic.height() as f64);
    let [x0, y0, x1, y1] = p.region;
    // (VIT_DIALOGUE_DEBUG: each line read, and why it isn't taken: to review a reference)
    let debug = std::env::var_os("VIT_DIALOGUE_DEBUG").is_some();
    let mut by_line: BTreeMap<u32, Vec<&Word>> = BTreeMap::new();
    for w in words {
        by_line.entry(w.line).or_default().push(w);
    }
    let mut out = Vec::new();
    for ws in by_line.values() {
        let mut ws = ws.clone();
        ws.sort_by_key(|w| w.rect.0);
        let text = ocr::fix_contractions(&ws.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "));
        if !text.split_whitespace().any(|w| w.chars().filter(|c| c.is_alphabetic()).count() >= 2) {
            if debug {
                eprintln!("  {}: {text:?} no word of two letters", p.file);
            }
            continue;
        }
        // the reader's box, in the picture
        let l = ws.iter().map(|w| w.rect.0).min().unwrap_or(0).min(pic.width());
        let t = ws.iter().map(|w| w.rect.1).min().unwrap_or(0).min(pic.height());
        let r = ws.iter().map(|w| w.rect.0 + w.rect.2).max().unwrap_or(0).min(pic.width());
        let b = ws.iter().map(|w| w.rect.1 + w.rect.3).max().unwrap_or(0).min(pic.height());
        // the letters' box: the light pixels in it, in the run of rows at the middle of the reader's box (or the nearest)
        let rows: Vec<usize> = (t..b).map(|y| (l..r).filter(|&x| pic.get_pixel(x, y).0[0] > LIGHT).count()).collect();
        let mid = rows.len() / 2;
        let at = (0..rows.len()).filter(|&i| rows[i] > 0).min_by_key(|&i| i.abs_diff(mid)).unwrap_or(mid.min(rows.len().saturating_sub(1)));
        let (mut ly0, mut ly1) = (t + at as u32, t + at as u32 + 1);
        while ly0 > t && rows[(ly0 - 1 - t) as usize] > 0 {
            ly0 -= 1;
        }
        while ly1 < b && rows[(ly1 - t) as usize] > 0 {
            ly1 += 1;
        }
        let (mut lx0, mut lx1) = (u32::MAX, 0);
        for y in ly0..ly1 {
            for x in l..r {
                if pic.get_pixel(x, y).0[0] > LIGHT {
                    (lx0, lx1) = (lx0.min(x), lx1.max(x + 1));
                }
            }
        }
        if lx0 == u32::MAX || (lx1 - lx0) * 2 < r - l {
            if debug {
                eprintln!("  {}: {text:?} no light letters across it", p.file);
            }
            continue;
        }
        // (in the frame: the picture is the region, shrunk or not)
        let in_frame = |a: u32, b: u32| x0 + (f64::from(a + b) / 2.0 / pw) * (x1 - x0);
        let (cx_box, cx_letters) = (in_frame(l, r), in_frame(lx0, lx1));
        let cx = if (cx_box - 0.5).abs() < (cx_letters - 0.5).abs() { cx_box } else { cx_letters };
        let top = y0 + (f64::from(ly0) / ph) * (y1 - y0);
        let h = (f64::from(ly1 - ly0) / ph) * (y1 - y0);
        if (cx - 0.5).abs() > CENTRE || !(0.014..=0.06).contains(&h) {
            if debug {
                eprintln!("  {}: {text:?} not a subtitle's place (centre {cx:.3}, height {h:.4})", p.file);
            }
            continue;
        }
        // light letters: their share of the letters' box
        let area = f64::from((lx1 - lx0) * (ly1 - ly0));
        let light = (ly0..ly1).flat_map(|y| (lx0..lx1).map(move |x| (x, y))).filter(|&(x, y)| pic.get_pixel(x, y).0[0] > LIGHT).count() as f64 / area;
        if light < LIGHT_SHARE {
            if debug {
                eprintln!("  {}: {text:?} not light letters ({:.1} % light)", p.file, light * 100.0);
            }
            continue;
        }
        if debug {
            eprintln!("  {}: {text:?} a subtitle (centre {cx:.3}, height {h:.4}, {:.1} % light)", p.file, light * 100.0);
        }
        out.push(Read { text, top, bottom: top + h, letters: [lx0, ly0, lx1, ly1] });
    }
    out
}

/// The other reader's reading of a line: its words over the line's letters (their middle within the letters' rows, and
/// across them give or take a letter's height), in their order — whatever it read beside the line left out, and with
/// none of the rules that took the line (they were the first reader's: a word read in the line's dark edge makes the
/// other reader's line wider than its letters).
fn check_text(words: &[Word], r: &Read) -> String {
    let [x0, y0, x1, y1] = r.letters;
    let hh = y1 - y0;
    let mut over: Vec<&Word> = words
        .iter()
        .filter(|w| {
            let (cx, cy) = (w.rect.0 + w.rect.2 / 2, w.rect.1 + w.rect.3 / 2);
            (y0..y1).contains(&cy) && (x0.saturating_sub(hh)..x1 + hh).contains(&cx)
        })
        .collect();
    over.sort_by_key(|w| w.rect.0);
    ocr::fix_contractions(&over.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "))
}

/// How many pictures of a line the other reader reads at the most, until it agrees (the first one it is up in, and the
/// next ones read anew: a reading spoiled by what is behind the line in one picture isn't in the next).
const CHECKS: u8 = 3;

fn read_with(ocr: &Ocr, pic: &image::GrayImage) -> anyhow::Result<Vec<Word>> {
    let rgba: Vec<u8> = pic.as_raw().iter().flat_map(|&v| [v, v, v, 255]).collect();
    let crop = Crop { w: pic.width(), h: pic.height(), rgba };
    ocr.recognize_with(&crop, Prep::Brightest)
}

/// The bright letters' layout of a picture (4 × 4 blocks with more than 3 pixels over 190): two pictures with the same
/// layout show the same text, whatever the ground behind it did — read once.
fn bright_layout(pic: &image::GrayImage) -> Vec<bool> {
    let (bw, bh) = (pic.width().div_ceil(4), pic.height().div_ceil(4));
    let mut n = vec![0u8; (bw * bh) as usize];
    for (x, y, p) in pic.enumerate_pixels() {
        if p.0[0] > 190 {
            let i = ((y / 4) * bw + x / 4) as usize;
            n[i] = n[i].saturating_add(1);
        }
    }
    n.into_iter().map(|c| c > 3).collect()
}

fn same_layout(a: &[bool], b: &[bool]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let (mut on, mut differ) = (0usize, 0usize);
    for (x, y) in a.iter().zip(b) {
        on += usize::from(*x || *y);
        differ += usize::from(x != y);
    }
    differ <= 2 || (on > 0 && differ * 100 <= on * 2)
}

// ------------------------------------------------------------------------------------- the reference

/// A line followed from picture to picture.
struct Open {
    key: String,
    texts: HashMap<String, u32>,
    /// the other reader's reading of it that agrees best, how well, and in how many pictures it was read
    check: String,
    agree: f64,
    tries: u8,
    start: u64,
    last: u64,
    gone_by: Option<u64>,
    /// its start or end not seen (a stretch not covered next to it, or the session's ends): the earliest it may have
    /// come up, the latest it may have gone
    from: Option<u64>,
    until: Option<u64>,
    pictures: Vec<String>,
    top: f64,
    bottom: f64,
}

fn similarity(a: &str, b: &str) -> f64 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.is_empty() || b.is_empty() {
        return if a == b { 1.0 } else { 0.0 };
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + usize::from(a[i - 1] != b[j - 1]));
        }
        prev = cur;
    }
    1.0 - prev[b.len()] as f64 / a.len().max(b.len()) as f64
}

const ALIKE: f64 = 0.85;
/// A short stretch not seen, that the same text across it is the same line (ms).
const CARRY_MS: u64 = 2000;
/// A line whose letters' top is higher than this (a fraction of the frame's height) is marked for review: GTA VI's
/// subtitles sit at the bottom, a stack of them reaching 0.77 with four lines (a frame whose picture isn't the game's
/// alone — a title bar, bars — moves them up: kept, and reviewed, not left out).
const HIGH: f64 = 0.70;
/// How long before it was first seen a line may have come up, or after it was last seen gone, when that time wasn't
/// seen (ms): a subtitle is up for seconds — its window in the log no wider than that.
const UNSURE_MS: u64 = 10_000;
/// Lines of one subtitle go together (ms): a subtitle wrapped onto two lines.
const TOGETHER_MS: u64 = 500;

/// How well the other reader's reading `check` agrees with `text`: the whole of it, or `text` found in it (a reading of
/// the line with something read beside it).
fn agreement(text: &str, check: &str) -> f64 {
    similarity(&linelog::norm(text), &linelog::norm(check)).max(crate::replay::found_in(check, text))
}

/// When a line first read in a picture at `t` may have come up: in the session's first picture (`prev`, the frame before
/// it known, none), or after a stretch not seen since `prev`, before it was read — from then, `UNSURE_MS` at the most;
/// otherwise when it was read (None).
fn came_up_from(prev: Option<u64>, t: u64, breaks: &[(u64, u64)]) -> Option<u64> {
    match prev {
        None => Some(t.saturating_sub(UNSURE_MS)),
        Some(pt) if breaks.iter().any(|&(a, b)| b > pt && a < t) => Some(pt.max(t.saturating_sub(UNSURE_MS))),
        Some(_) => None,
    }
}

/// When a line last seen at `last`, and gone in the picture at `gone`, may have gone: any time until then if a stretch
/// between wasn't seen; otherwise when it was last seen (None).
fn went_until(last: u64, gone: u64, breaks: &[(u64, u64)]) -> Option<u64> {
    breaks.iter().any(|&(a, b)| b > last && a < gone).then_some(gone)
}

/// The subtitles: a subtitle wrapped onto two lines (or more) is one — lines that came up in the same picture, one right
/// under the other (less than a line's height between), and went together (`TOGETHER_MS`): the app reads it as one, and
/// translates it as one. Top to bottom, by when they came up.
fn subtitles_of(mut lines: Vec<Open>) -> Vec<Vec<Open>> {
    lines.sort_by(|a, b| a.start.cmp(&b.start).then(a.top.total_cmp(&b.top)));
    let mut blocks: Vec<Vec<Open>> = Vec::new();
    for o in lines {
        if let Some(block) = blocks.last_mut() {
            let above = block.last().expect("a block has a line");
            if above.start == o.start && o.top > above.top && o.top - above.bottom < above.bottom - above.top && above.last.abs_diff(o.last) <= TOGETHER_MS {
                block.push(o);
                continue;
            }
        }
        blocks.push(vec![o]);
    }
    blocks
}

fn most(m: &HashMap<String, u32>) -> String {
    m.iter().max_by_key(|(t, c)| (**c, t.len())).map(|(t, _)| t.clone()).unwrap_or_default()
}

fn reference(session: &Path, out: &Path, models: &Path) -> anyhow::Result<()> {
    let idx = read_index(session)?;
    anyhow::ensure!(!idx.pictures.is_empty(), "no saved pictures in {}", session.display());
    // (the app's own reader for the subtitles, as the settings say: the reference reads with the other one)
    let cfg = Config::load(&crate::config_path());
    let app_paddle = cfg.reader_paddle("area:subtitles");
    Ocr::init_thread();
    let ocr = Ocr::new()?;
    crate::ocr_paddle::start(models.to_path_buf(), |m| eprintln!("{m}"));
    anyhow::ensure!(crate::ocr_paddle::wait(), "PaddleOCR isn't available (its models: {})", models.display());
    let (paddle, system) = (ocr.pages(), &ocr);
    let (first, second, first_name, second_name) =
        if app_paddle { (system, paddle, "system", "paddle") } else { (paddle, system, "paddle", "system") };
    eprintln!("reference: {} pictures, read with {first_name} (the app reads its subtitles with {}), checked with {second_name}", idx.pictures.len(), if app_paddle { "paddle" } else { "system" });
    // the stretches the sampler didn't see: a long one ends the lines open across it, where they were last seen (the same
    // text after it may be another line); across a short one (`CARRY_MS` at the most) the same text is the same line —
    // not a line cut in two, counted twice — and its time unseen is said with it
    let breaks: Vec<(u64, u64)> = idx.uncovered.iter().map(|u| (u["t0"].as_u64().unwrap_or(0), u["t1"].as_u64().unwrap_or(0))).collect();
    let mut open: Vec<Open> = Vec::new();
    let mut done: Vec<Open> = Vec::new();
    let mut last_layout: Option<Vec<bool>> = None;
    let mut last_reads: Vec<Read> = Vec::new();
    let (mut read_n, mut reused) = (0usize, 0usize);
    let started = std::time::Instant::now();
    for (i, p) in idx.pictures.iter().enumerate() {
        let pic = image::open(session.join(&p.file)).map_err(|e| anyhow::anyhow!("{}: {e}", p.file))?.to_luma8();
        // a long stretch not covered since the last picture: what was open ends where it was last seen
        let prev_t = i.checked_sub(1).map(|j| idx.pictures[j].same.last().copied().unwrap_or(idx.pictures[j].t));
        if prev_t.is_some_and(|pt| breaks.iter().any(|&(a, b)| a >= pt.saturating_sub(1) && b <= p.t + 1 && b > a + CARRY_MS)) {
            for o in &mut open {
                o.until = Some(p.t.min(o.last + UNSURE_MS));
            }
            done.append(&mut open);
        }
        let layout = bright_layout(&pic);
        let debug = std::env::var_os("VIT_DIALOGUE_DEBUG").is_some();
        // (read anew, or the same letters as the picture before: not read again, nor checked again)
        let fresh = !last_layout.as_ref().is_some_and(|l| same_layout(l, &layout));
        let reads = if !fresh {
            reused += 1;
            if debug {
                eprintln!("{}: the same letters as the picture before (not read again)", p.file);
            }
            last_reads.clone()
        } else {
            read_n += 1;
            let words = read_with(first, &pic)?;
            if debug {
                eprintln!("{}: {first_name} read {:?}", p.file, words.iter().map(|w| (w.text.as_str(), w.line)).collect::<Vec<_>>());
            }
            subtitle_lines(&words, &pic, p)
        };
        last_layout = Some(layout);
        last_reads = reads.clone();
        let seen_until = p.same.last().copied().unwrap_or(p.t);
        let mut still = vec![false; open.len()];
        let mut new_lines: Vec<Read> = Vec::new();
        // (lines up that the other reader hasn't agreed with yet: read again in a picture read anew)
        let mut recheck: Vec<(usize, Read)> = Vec::new();
        for r in &reads {
            let key = linelog::norm(&r.text);
            if key.is_empty() {
                continue;
            }
            match open.iter().position(|o| similarity(&o.key, &key) >= ALIKE) {
                Some(k) => {
                    let o = &mut open[k];
                    o.last = seen_until;
                    *o.texts.entry(r.text.clone()).or_default() += 1;
                    if o.pictures.len() < 8 {
                        o.pictures.push(p.file.clone());
                    }
                    still[k] = true;
                    if fresh && o.agree < 0.9 && o.tries < CHECKS {
                        recheck.push((k, r.clone()));
                    }
                }
                None => new_lines.push(r.clone()),
            }
        }
        // the other reader, in this picture: for the new lines, and the ones it hasn't agreed with yet
        let other = if new_lines.is_empty() && recheck.is_empty() { Vec::new() } else { read_with(second, &pic)? };
        for (k, r) in recheck {
            let o = &mut open[k];
            let c = check_text(&other, &r);
            let a = agreement(&r.text, &c);
            o.tries += 1;
            if a > o.agree {
                (o.check, o.agree) = (c, a);
            }
        }
        // lines no longer up: gone by this picture
        let mut k = 0;
        open.retain_mut(|o| {
            let keep = still[k];
            k += 1;
            if !keep {
                o.gone_by = Some(p.t);
                o.until = went_until(o.last, p.t, &breaks);
            }
            keep || {
                done.push(Open { key: std::mem::take(&mut o.key), texts: std::mem::take(&mut o.texts), check: std::mem::take(&mut o.check), pictures: std::mem::take(&mut o.pictures), ..*o });
                false
            }
        });
        // new lines: read by the other reader too, in this picture
        let from = came_up_from(prev_t, p.t, &breaks);
        for r in new_lines {
            let check = check_text(&other, &r);
            let agree = if check.is_empty() { 0.0 } else { agreement(&r.text, &check) };
            if std::env::var_os("VIT_DIALOGUE_DEBUG").is_some() {
                eprintln!("  {}: {:?} checked by {second_name}: {check:?} ({agree:.3})", p.file, r.text);
            }
            open.push(Open {
                key: linelog::norm(&r.text),
                texts: HashMap::from([(r.text.clone(), 1)]),
                check,
                agree,
                tries: 1,
                start: p.t,
                last: seen_until,
                gone_by: None,
                from,
                until: None,
                pictures: vec![p.file.clone()],
                top: r.top,
                bottom: r.bottom,
            });
        }
        if (i + 1) % 500 == 0 {
            eprintln!("reference: {}/{} pictures ({:.0} s)", i + 1, idx.pictures.len(), started.elapsed().as_secs_f64());
        }
    }
    // (up when the session ended: its end not seen)
    for o in &mut open {
        o.until = Some(o.last + UNSURE_MS);
    }
    done.append(&mut open);
    let blocks = subtitles_of(done);
    let mut lines = Vec::new();
    let mut review = Vec::new();
    for (i, block) in blocks.iter().enumerate() {
        let first = &block[0];
        let texts: Vec<String> = block.iter().map(|o| most(&o.texts)).collect();
        let text = texts.join(" ");
        // (the other reader, line by line: the least it agreed; none if it didn't read one of them)
        let agrees: Vec<Option<f64>> = block.iter().zip(&texts).map(|(o, t)| (!o.check.is_empty()).then(|| agreement(t, &o.check))).collect();
        let agree = if agrees.iter().any(Option::is_none) { None } else { agrees.iter().flatten().copied().reduce(f64::min) };
        let check = block.iter().map(|o| o.check.as_str()).filter(|c| !c.is_empty()).collect::<Vec<_>>().join(" ");
        // (the first reader read it differently from one picture to the next)
        let varied = block.iter().any(|o| o.texts.keys().any(|t| similarity(&linelog::norm(t), &o.key) < 0.9));
        let (start, last) = (first.start, block.iter().map(|o| o.last).max().unwrap_or(first.start));
        // (the time within it the sampler didn't see)
        let unseen: u64 = breaks.iter().filter(|&&(a, z)| z > start && a < last).map(|&(a, z)| z.min(last) - a.max(start)).sum();
        let reasons: Vec<&str> = [
            (agree.is_none(), "the other reader didn't read it"),
            (agree.is_some_and(|a| a < 0.9), "the two readers disagree"),
            (varied, "read differently from picture to picture"),
            (first.top < HIGH, "above where subtitles are"),
        ]
        .into_iter()
        .filter_map(|(c, r)| c.then_some(r))
        .collect();
        let short = text.chars().filter(|c| c.is_alphabetic()).count() < 4;
        let line = json!({
            "id": i + 1, "area": "subtitles", "start_ms": start, "end_ms": last, "from_ms": first.from, "until_ms": block.iter().filter_map(|o| o.until).max(),
            "gone_by_ms": block.iter().filter_map(|o| o.gone_by).max(), "unseen_ms": unseen, "top": (first.top * 1000.0).round() / 1000.0,
            "screen_lines": block.len(), "text": text, "short": short,
            "check": check, "agree": agree.map(|a| (a * 1000.0).round() / 1000.0), "review": !reasons.is_empty(), "why": reasons,
            "readings": block.iter().map(|o| o.texts.values().sum::<u32>()).min(), "pictures": first.pictures,
        });
        if !reasons.is_empty() {
            review.push(line.clone());
        }
        lines.push(line);
    }
    let sizes: std::collections::BTreeSet<String> = idx.pictures.iter().map(|p| format!("{}x{}", p.frame.0, p.frame.1)).collect();
    let summary = json!({
        "session": session.display().to_string(), "pictures": idx.pictures.len(), "frame_sizes": sizes, "read": read_n, "reused": reused,
        "reader": first_name, "check_reader": second_name, "app_reader": if app_paddle { "paddle" } else { "system" },
        "lines": lines.len(), "to_review": review.len(), "uncovered": idx.uncovered.len(), "seconds": started.elapsed().as_secs(),
    });
    std::fs::write(out, serde_json::to_string_pretty(&lines)?)?;
    std::fs::write(out.with_extension("summary.json"), serde_json::to_string_pretty(&summary)?)?;
    std::fs::write(out.with_file_name("review.html"), review_page(&review, session))?;
    eprintln!("reference: {} lines ({} to review) → {}  ({summary})", lines.len(), review.len(), out.display());
    Ok(())
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The lines to review, each with its first pictures and both readers' readings (a page on this PC: its pictures are
/// the session's own files).
fn review_page(lines: &[Value], session: &Path) -> String {
    let mut s = String::from("<!doctype html><meta charset=\"utf-8\"><title>Dialogue reference: lines to review</title>\n<style>body{font:15px system-ui;margin:16px;background:#111;color:#eee}div{margin:14px 0;padding:10px;border:1px solid #444}img{max-width:100%;display:block;margin:6px 0}code{color:#9cf}</style>\n");
    s.push_str(&format!("<h1>{} lines to review</h1><p>{}</p>\n", lines.len(), esc(&session.display().to_string())));
    for l in lines {
        s.push_str(&format!(
            "<div><b>#{}</b> {}–{} · {}<br>reader: <code>{}</code><br>check: <code>{}</code>\n",
            l["id"],
            l["start_ms"],
            l["end_ms"],
            esc(&l["why"].as_array().map(|w| w.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("; ")).unwrap_or_default()),
            esc(l["text"].as_str().unwrap_or("")),
            esc(l["check"].as_str().unwrap_or("")),
        ));
        for f in l["pictures"].as_array().into_iter().flatten().take(2).filter_map(Value::as_str) {
            s.push_str(&format!("<img src=\"{}\" loading=\"lazy\">", esc(f)));
        }
        s.push_str("</div>\n");
    }
    s
}

// ------------------------------------------------------------------------------------- the report

fn report(session: &Path, log: &Path, reference: &Path, out: &Path) -> anyhow::Result<()> {
    let idx = read_index(session)?;
    let all: Vec<Value> = serde_json::from_slice(&std::fs::read(reference)?).map_err(|e| anyhow::anyhow!("{}: {e}", reference.display()))?;
    let lines_of = |v: Vec<Value>| -> anyhow::Result<Vec<crate::replay::GoldLine>> { v.into_iter().map(|l| serde_json::from_value(l).map_err(|e| anyhow::anyhow!("{}: {e}", reference.display()))).collect() };
    // (the lines the two readers agree on and nothing else marks for review: the measure on them alone, beside the
    // measure on all of them — a line left to review may be read wrong in the reference, not in the app)
    let certain = lines_of(all.iter().filter(|l| l["review"] != true).cloned().collect())?;
    let gold = lines_of(all)?;
    let files = linelog::session_files(log);
    anyhow::ensure!(!files.is_empty(), "no log at {}", log.display());
    let mut events: Vec<Value> = Vec::new();
    for f in &files {
        events.extend(std::fs::read_to_string(f)?.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()));
    }
    let stretches: Vec<(u64, u64)> = idx.uncovered.iter().map(|u| (u["t0"].as_u64().unwrap_or(0), u["t1"].as_u64().unwrap_or(0))).collect();
    let (from, to) = (idx.first_t.unwrap_or(0), idx.last_t.unwrap_or(u64::MAX));
    let unseen = |t: u64| t < from || t > to || stretches.iter().any(|&(a, b)| t > a && t < b);
    // every event measures the reference's lines (a line's translation shown while the sampler saw nothing is still
    // its translation shown); only "shown for nothing on screen" can't be said of a translation shown then
    let judge = |gold: &[crate::replay::GoldLine]| {
        let mut ev = crate::replay::evaluate(&events, gold, 0, 1.0, 300);
        if let Some(w) = ev["wrong"].as_array().cloned() {
            let (judged, unjudged): (Vec<Value>, Vec<Value>) = w.into_iter().partition(|e| !unseen(e["t"].as_u64().unwrap_or(0)));
            ev["wrong_displays"] = json!(judged.len());
            ev["wrong"] = json!(judged);
            ev["wrong_unjudged"] = json!(unjudged.len());
        }
        ev
    };
    let ev = judge(&gold);
    let ev_certain = judge(&certain);
    let covered_ms = to.saturating_sub(from);
    let uncovered_ms: u64 = stretches.iter().map(|(a, b)| b - a).sum();
    let mut causes: BTreeMap<String, u64> = BTreeMap::new();
    for u in &idx.uncovered {
        for c in u["causes"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            *causes.entry(c.to_string()).or_default() += 1;
        }
    }
    let coverage = json!({
        "from": from, "to": to, "minutes": (covered_ms as f64 / 60_000.0 * 10.0).round() / 10.0,
        "uncovered": stretches.len(), "uncovered_s": (uncovered_ms as f64 / 100.0).round() / 10.0, "uncovered_causes": causes,
        "share_covered": if covered_ms > 0 { ((1.0 - uncovered_ms as f64 / covered_ms as f64) * 1000.0).round() / 1000.0 } else { 0.0 },
    });
    let reference_summary = std::fs::read(reference.with_extension("summary.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).unwrap_or(Value::Null);
    // (the sampler's settings and totals, as its index says them)
    let sampler = json!({ "start": idx.start, "end": idx.end });
    let report = json!({
        "session": session.display().to_string(), "log": files, "coverage": coverage, "sampler": sampler, "reference": reference_summary,
        "reference_lines": gold.len(), "evaluation": ev, "certain_lines": certain.len(), "evaluation_certain": ev_certain,
    });
    std::fs::create_dir_all(out)?;
    std::fs::write(out.join("report.json"), serde_json::to_string_pretty(&report)?)?;
    let ar = report_ar(&report);
    std::fs::write(out.join("report-ar.txt"), &ar)?;
    eprint!("{ar}");
    Ok(())
}

fn pct(v: &Value) -> String {
    v.as_f64().map(|x| format!("{:.1}%", x * 100.0)).unwrap_or_else(|| "—".into())
}

/// The report in Arabic: what the reference covers, what the app did with its lines, and the limits of the measurement.
fn report_ar(r: &Value) -> String {
    let c = &r["coverage"];
    let mut out = String::new();
    out.push_str("تقرير اكتمال ترجمة الحوار (عيّنات منطقة الحوار)\n\n");
    out.push_str(&format!(
        "التغطية: {} دقيقة، منها {} فترة غير مغطاة ({} ثانية). أسبابها: {}.\nالحوار في الفترات غير المغطاة غير معروف، ولا يُعدّ مترجمًا ولا مفقودًا.\n\n",
        c["minutes"], c["uncovered"], c["uncovered_s"], c["uncovered_causes"]
    ));
    out.push_str(&format!(
        "المرجع: {} سطرًا، منها {} للمراجعة (قارئ المرجع {}، والتحقق {}، وقارئ التطبيق {}).\n",
        r["reference_lines"], r["reference"]["to_review"], r["reference"]["reader"], r["reference"]["check_reader"], r["reference"]["app_reader"]
    ));
    // (on all the reference's lines, and on the ones no one need review: a line to review may be the reference's mistake)
    for (title, key) in [("على كل أسطر المرجع", "evaluation"), ("على الأسطر المؤكدة وحدها (لا تحتاج مراجعة)", "evaluation_certain")] {
        let e = &r[key];
        let s = &e["summary"];
        let n = s["lines"].as_f64().unwrap_or(0.0);
        let count = |k: &str| (s[k].as_f64().unwrap_or(0.0) * n).round();
        // (the time to show, of the lines whose start was seen; whether shown in time, of those whose end was)
        let lat = &s["latency_ms"];
        let latency = if lat["n"].as_u64().unwrap_or(0) == 0 {
            "لا يُقاس: لم تُرَ بداية أي سطر (بدأ قبل أول صورة أو في فترة غير مغطاة)".to_string()
        } else {
            format!("{}/{} مللي ثانية (لـ {} سطرًا رُئيت بدايته)", lat["p50"], lat["p90"], lat["n"])
        };
        out.push_str(&format!(
            "\n{title} ({n} سطرًا):\n- اكتُشف: {} ({})\n- تُرجم: {} ({})\n- عُرض 300 مللي ثانية على الأقل: {} ({})\n  - في وقته (قبل اختفاء الإنجليزية): {}\n  - متأخرًا: {}\n  - لا يُحكم على توقيته (عُرض بعد آخر صورة فيها السطر وقبل أن يُرى غيابه): {}\n- زمن الظهور p50/p90: {latency}\n- متوسط خطأ القراءة (CER) لما أُرسل: {}\n- ترجمات عُرضت لنص غير موجود على الشاشة: {} (وعُرضت {} في فترات غير مغطاة، فلا يُحكم عليها)\n- انتهاكات الترتيب: {}\n- أسباب الفقد: {}\n",
            count("D"), pct(&s["D"]), count("T"), pct(&s["T"]), count("S"), pct(&s["S"]), pct(&s["S_on_time"]), pct(&s["S_late"]), pct(&s["S_timing_unknown"]),
            s["cer_avg"], e["wrong_displays"], e["wrong_unjudged"], e["order_violations"], e["loss_reasons"]
        ));
    }
    out.push_str("\nالحدود: «الخاطئ» هنا ترجمةٌ عُرضت لقراءة خاطئة أو لنص لم يكن على الشاشة، وخطأ القراءة؛ أما صحة العربية نفسها فلا تُقاس آليًا. والأسطر المعلّمة للمراجعة قد يكون نصها في المرجع خاطئًا حتى تُراجع.\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fork_the_same_letters_are_read_once_whatever_the_ground() {
        // a line of white letters over a ground that changes: the same layout
        let mut a = image::GrayImage::from_pixel(200, 40, image::Luma([40]));
        for x in (20..180).step_by(6) {
            for y in 15..25 {
                a.put_pixel(x, y, image::Luma([240]));
                a.put_pixel(x + 1, y, image::Luma([240]));
            }
        }
        let mut b = a.clone();
        for (x, _, p) in b.enumerate_pixels_mut() {
            if p.0[0] < 100 {
                p.0[0] = 60 + (x % 50) as u8;
            }
        }
        assert!(same_layout(&bright_layout(&a), &bright_layout(&b)));
        // another line: not the same
        let mut c = image::GrayImage::from_pixel(200, 40, image::Luma([40]));
        for x in (30..120).step_by(9) {
            for y in 15..25 {
                c.put_pixel(x, y, image::Luma([240]));
            }
        }
        assert!(!same_layout(&bright_layout(&a), &bright_layout(&c)));
    }

    #[test]
    fn fork_a_short_line_is_measured_by_its_letters_not_the_readers_box() {
        // the region's picture of a 1080p frame: "Okay." in light letters 37 px high, centred (as in the replayed clip)
        let letters = |v: u8| {
            let mut pic = image::GrayImage::from_pixel(1574, 518, image::Luma([34]));
            for x in 735..836 {
                for y in 451..488 {
                    if (x / 3 + y / 4) % 3 == 0 {
                        pic.put_pixel(x, y, image::Luma([v]));
                    }
                }
            }
            pic
        };
        let p = Picture { file: "t.jpg".into(), t: 0, frame: (1920, 1080), region: [0.09, 0.448, 0.91, 0.928], same: vec![] };
        // the reader's box nearly twice the letters' height, and wider: as PaddleOCR boxes a short word (its height alone
        // was 6.3 % of the frame, its brightest tenth 159: "Okay." and "Sure." left out of the reference)
        let padded = || vec![Word { text: "Okay.".into(), rect: (715, 432, 141, 70), line: 0 }];
        let got = subtitle_lines(&padded(), &letters(250), &p);
        assert_eq!(got.len(), 1, "a short line in a padded box is a subtitle");
        assert_eq!((got[0].letters[1], got[0].letters[3]), (451, 488), "its letters' rows");
        // dark letters with a light speck: not a subtitle
        let mut dark = letters(120);
        dark.put_pixel(780, 470, image::Luma([250]));
        assert!(subtitle_lines(&padded(), &dark, &p).is_empty());
        // light letters as big as a title's (a 70 px line): not a subtitle's size
        let mut big = image::GrayImage::from_pixel(1574, 518, image::Luma([34]));
        for x in 700..870 {
            for y in 400..470 {
                if (x / 4 + y / 5) % 3 == 0 {
                    big.put_pixel(x, y, image::Luma([250]));
                }
            }
        }
        assert!(subtitle_lines(&[Word { text: "WASTED".into(), rect: (690, 390, 190, 90), line: 0 }], &big, &p).is_empty());
    }

    fn line(text: &str, start: u64, last: u64, top: f64) -> Open {
        Open {
            key: linelog::norm(text),
            texts: HashMap::from([(text.to_string(), 1)]),
            check: String::new(),
            agree: 0.0,
            tries: 1,
            start,
            last,
            gone_by: None,
            from: None,
            until: None,
            pictures: vec![],
            top,
            bottom: top + 0.02,
        }
    }

    #[test]
    fn fork_a_subtitle_wrapped_onto_two_lines_is_one() {
        // as on the player's frames: a subtitle on two lines (tops 0.862 and 0.895, 0.0204 high), then a line under it
        // that came up later (the next speaker's), and one alone
        let blocks = subtitles_of(vec![
            line("so we finish it tonight.", 3635, 6660, 0.895),
            line("Lucia: Listen to me carefully. We didn't plan this one,", 3635, 6660, 0.862),
            line("Jason: Yeah?", 5000, 6660, 0.928),
            line("Okay.", 9000, 9900, 0.895),
        ]);
        let texts: Vec<Vec<String>> = blocks.iter().map(|b| b.iter().map(|o| most(&o.texts)).collect()).collect();
        assert_eq!(texts, vec![
            vec!["Lucia: Listen to me carefully. We didn't plan this one,".to_string(), "so we finish it tonight.".into()],
            vec!["Jason: Yeah?".into()],
            vec!["Okay.".into()],
        ]);
        // two lines one under the other that went apart (one a second later): two subtitles
        assert_eq!(subtitles_of(vec![line("Lucia: Sure.", 0, 2000, 0.862), line("Jason: Go.", 0, 3000, 0.895)]).len(), 2);
        // nor two lines far apart (a line between them, unread)
        assert_eq!(subtitles_of(vec![line("Lucia: Sure.", 0, 2000, 0.80), line("Jason: Go.", 0, 2000, 0.895)]).len(), 2);
    }

    #[test]
    fn fork_a_line_next_to_a_stretch_not_seen_says_when_it_may_have_come_and_gone() {
        let breaks = [(10_000, 14_000)];
        // first read in the session's first picture: it may have been up before
        assert_eq!(came_up_from(None, 2_000, &breaks), Some(0));
        // first read right after the stretch not seen (the frame before it at 9 900): any time since
        assert_eq!(came_up_from(Some(9_900), 14_100, &breaks), Some(9_900));
        // and no earlier than `UNSURE_MS` before it was read
        assert_eq!(came_up_from(Some(1_000), 30_000, &[(1_000, 29_000)]), Some(20_000));
        // the frame before it seen: it came up when read
        assert_eq!(came_up_from(Some(14_100), 14_200, &breaks), None);
        // gone in the picture after the stretch: it may have gone any time in it
        assert_eq!(went_until(9_900, 14_100, &breaks), Some(14_100));
        assert_eq!(went_until(14_100, 14_200, &breaks), None);
    }

    #[test]
    fn fork_a_light_ground_past_the_subtitles_edge_is_not_its_letters() {
        // a long line's light letters (25 px high) on the subtitle's dark edge, and a light shirt behind it that the
        // reader's box reaches past that edge (3 dark rows between): on the player's frames, the letters' box taken
        // with the shirt was half as high again, 9.5 % light, and the line left out of two pictures in the middle of it
        let mut pic = image::GrayImage::from_pixel(1574, 518, image::Luma([34]));
        for x in 420..1150 {
            for y in 440..465 {
                if (x / 2 + y / 3) % 4 == 0 {
                    pic.put_pixel(x, y, image::Luma([235]));
                }
            }
            for y in 425..437 {
                if (x / 5 + y) % 2 == 0 {
                    pic.put_pixel(x, y, image::Luma([200]));
                }
            }
        }
        let p = Picture { file: "t.jpg".into(), t: 0, frame: (1920, 1080), region: [0.09, 0.448, 0.91, 0.928], same: vec![] };
        let got = subtitle_lines(&[Word { text: "Lucia: Listen to me carefully, all of you.".into(), rect: (410, 425, 750, 48), line: 0 }], &pic, &p);
        assert_eq!(got.len(), 1, "the line is a subtitle");
        assert_eq!((got[0].letters[1], got[0].letters[3]), (440, 465), "its letters' rows, not the shirt's");
        assert!((got[0].top - (0.448 + 440.0 / 518.0 * 0.48)).abs() < 0.001, "its letters' top: {}", got[0].top);
    }

    #[test]
    fn fork_the_index_gives_the_pictures_and_what_was_the_same_as_them() {
        let dir = std::env::temp_dir().join(format!("vit-dialogue-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("index.jsonl"),
            [
                r#"{"ev":"start","t":1000}"#,
                r#"{"ev":"size","t":1000,"seq":1,"w":1920,"h":1080}"#,
                r#"{"ev":"region","t":1000,"seq":1,"region":[0.09,0.448,0.91,0.928]}"#,
                r#"{"seq":1,"t":1000,"k":"saved","f":"m000/d_1000_1.jpg"}"#,
                r#"{"seq":2,"t":1100,"k":"same","of":"m000/d_1000_1.jpg"}"#,
                r#"{"seq":3,"t":1200,"k":"wait"}"#,
                r#"{"ev":"uncovered","t":1900,"t0":1100,"t1":1900,"ms":800,"causes":["busy"]}"#,
                r#"{"seq":9,"t":1900,"k":"saved","f":"m000/d_1900_9.jpg"}"#,
                r#"{"ev":"end","t":2000}"#,
            ]
            .join("\n"),
        )
        .unwrap();
        let idx = read_index(&dir).unwrap();
        assert_eq!(idx.pictures.len(), 2);
        assert_eq!(idx.pictures[0].same, vec![1100]);
        assert_eq!(idx.pictures[0].frame, (1920, 1080));
        assert!((idx.pictures[1].region[1] - 0.448).abs() < 1e-9);
        assert_eq!(idx.uncovered.len(), 1);
        assert_eq!((idx.first_t, idx.last_t), (Some(1000), Some(1900)));
        let _ = std::fs::remove_dir_all(dir);
    }
}
