//! fork: the dialogue reference and the session's measurement against it (Proposal A; FORK.md «عيّنات منطقة الحوار»).
//! Command line only, on the PC the session was played on: the samples never leave it.
//!
//! - `--fork-dialogue-reference <session folder> [--paddle [models]] [--out reference.json]`: the English lines that
//!   were on screen, from a dialogue sampler's session (fork_sampler.rs), read independently of the app's reading: each
//!   saved picture read by the reader the app does NOT read its subtitles with (PaddleOCR, the app reading them with
//!   the system's by default; the system's if the player chose PaddleOCR for them), with neither the app's filters
//!   nor its steadying; the other reader reads each new line too, as a check. A line is a subtitle when it is centred
//!   in the frame, at the subtitles' size, in light letters. It is followed from picture to picture by its text: it
//!   was up from the first frame it was read in to the last frame known to show it (a picture with it, or a frame the
//!   same as one); a stretch the sampler didn't cover ends it. Where the two readers disagree, or the first one read
//!   it differently from picture to picture, the line is marked for review — review.html, with its pictures, next to
//!   the reference. Times: the frames' publish times (Unix ms), the measurement log's clock.
//! - `--fork-dialogue-report <session folder> --log <the session's lines log, any part> [--reference reference.json]
//!   [--out <folder>]`: the app's log of the session measured against the reference (replay.rs `evaluate`: each line
//!   detected, translated, shown in time or late, how well it was read, why it was lost; translations shown for
//!   nothing on screen), within the time the sampler covered, its uncovered stretches listed with their causes.
//!   report.json and report-ar.txt.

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

/// A line of text read in a picture: its text, and where it is in the frame (fractions: top, height).
#[derive(Clone, Debug)]
struct Read {
    text: String,
    top: f64,
    h: f64,
}

/// The picture's lines that look like subtitles: centred in the frame (±6 % of its width), 1.4 % to 6 % of its
/// height high, with letters, and light (its brightest tenth of pixels over 170).
fn subtitle_lines(words: &[Word], pic: &image::GrayImage, p: &Picture) -> Vec<Read> {
    let (pw, ph) = (pic.width() as f64, pic.height() as f64);
    let [x0, y0, x1, y1] = p.region;
    let mut by_line: BTreeMap<u32, Vec<&Word>> = BTreeMap::new();
    for w in words {
        by_line.entry(w.line).or_default().push(w);
    }
    let mut out = Vec::new();
    for ws in by_line.values() {
        let mut ws = ws.clone();
        ws.sort_by_key(|w| w.rect.0);
        let text = ocr::fix_contractions(&ws.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "));
        if !text.chars().any(char::is_alphabetic) {
            continue;
        }
        let (l, t) = (ws.iter().map(|w| w.rect.0).min().unwrap_or(0), ws.iter().map(|w| w.rect.1).min().unwrap_or(0));
        let r = ws.iter().map(|w| w.rect.0 + w.rect.2).max().unwrap_or(0);
        let b = ws.iter().map(|w| w.rect.1 + w.rect.3).max().unwrap_or(0);
        // (in the frame: the picture is the region, shrunk or not)
        let cx = x0 + (f64::from(l + r) / 2.0 / pw) * (x1 - x0);
        let top = y0 + (f64::from(t) / ph) * (y1 - y0);
        let h = (f64::from(b.saturating_sub(t)) / ph) * (y1 - y0);
        if (cx - 0.5).abs() > 0.06 || !(0.014..=0.06).contains(&h) {
            continue;
        }
        // light letters: the brightest tenth of the line's pixels
        let mut px: Vec<u8> = Vec::new();
        for y in t..b.min(pic.height()) {
            for x in l..r.min(pic.width()) {
                px.push(pic.get_pixel(x, y).0[0]);
            }
        }
        if px.is_empty() {
            continue;
        }
        px.sort_unstable();
        if px[px.len() * 9 / 10] <= 170 {
            continue;
        }
        out.push(Read { text, top, h });
    }
    out
}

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
    /// the other reader's readings of it, where it read it at the same place
    check: HashMap<String, u32>,
    start: u64,
    last: u64,
    gone_by: Option<u64>,
    pictures: Vec<String>,
    top: f64,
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
    // uncovered stretches end the lines open across them
    let breaks: Vec<(u64, u64)> = idx.uncovered.iter().map(|u| (u["t0"].as_u64().unwrap_or(0), u["t1"].as_u64().unwrap_or(0))).collect();
    let mut open: Vec<Open> = Vec::new();
    let mut done: Vec<Open> = Vec::new();
    let mut last_layout: Option<Vec<bool>> = None;
    let mut last_reads: Vec<Read> = Vec::new();
    let (mut read_n, mut reused) = (0usize, 0usize);
    let started = std::time::Instant::now();
    for (i, p) in idx.pictures.iter().enumerate() {
        let pic = image::open(session.join(&p.file)).map_err(|e| anyhow::anyhow!("{}: {e}", p.file))?.to_luma8();
        // a stretch not covered since the last picture: what was open ends where it was last seen
        let prev_t = i.checked_sub(1).map(|j| idx.pictures[j].same.last().copied().unwrap_or(idx.pictures[j].t));
        if prev_t.is_some_and(|pt| breaks.iter().any(|&(a, b)| a >= pt.saturating_sub(1) && b <= p.t + 1 && b > a)) {
            done.append(&mut open);
        }
        let layout = bright_layout(&pic);
        let reads = if last_layout.as_ref().is_some_and(|l| same_layout(l, &layout)) {
            reused += 1;
            last_reads.clone()
        } else {
            read_n += 1;
            subtitle_lines(&read_with(first, &pic)?, &pic, p)
        };
        last_layout = Some(layout);
        last_reads = reads.clone();
        let seen_until = p.same.last().copied().unwrap_or(p.t);
        let mut still = vec![false; open.len()];
        let mut new_lines: Vec<Read> = Vec::new();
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
                }
                None => new_lines.push(r.clone()),
            }
        }
        // lines no longer up: gone by this picture
        let mut k = 0;
        open.retain_mut(|o| {
            let keep = still[k];
            k += 1;
            if !keep {
                o.gone_by = Some(p.t);
            }
            keep || {
                done.push(Open { key: std::mem::take(&mut o.key), texts: std::mem::take(&mut o.texts), check: std::mem::take(&mut o.check), pictures: std::mem::take(&mut o.pictures), ..*o });
                false
            }
        });
        // new lines: read by the other reader too, in this picture
        if !new_lines.is_empty() {
            let checks = subtitle_lines(&read_with(second, &pic)?, &pic, p);
            for r in new_lines {
                let mut check = HashMap::new();
                if let Some(c) = checks.iter().filter(|c| (c.top - r.top).abs() < r.h.max(c.h) * 0.6).max_by(|a, b| similarity(&linelog::norm(&a.text), &linelog::norm(&r.text)).total_cmp(&similarity(&linelog::norm(&b.text), &linelog::norm(&r.text)))) {
                    check.insert(c.text.clone(), 1);
                }
                open.push(Open {
                    key: linelog::norm(&r.text),
                    texts: HashMap::from([(r.text.clone(), 1)]),
                    check,
                    start: p.t,
                    last: seen_until,
                    gone_by: None,
                    pictures: vec![p.file.clone()],
                    top: r.top,
                });
            }
        }
        if (i + 1) % 500 == 0 {
            eprintln!("reference: {}/{} pictures ({:.0} s)", i + 1, idx.pictures.len(), started.elapsed().as_secs_f64());
        }
    }
    done.append(&mut open);
    done.sort_by(|a, b| a.start.cmp(&b.start).then(b.top.total_cmp(&a.top)));
    let mut lines = Vec::new();
    let mut review = Vec::new();
    for (i, o) in done.iter().enumerate() {
        let text = most(&o.texts);
        let check = most(&o.check);
        let agree = if check.is_empty() { None } else { Some(similarity(&linelog::norm(&text), &linelog::norm(&check))) };
        // (the first reader read it differently from one picture to the next)
        let varied = o.texts.keys().any(|t| similarity(&linelog::norm(t), &o.key) < 0.9);
        let reasons: Vec<&str> = [
            (agree.is_none(), "the other reader didn't read it"),
            (agree.is_some_and(|a| a < 0.9), "the two readers disagree"),
            (varied, "read differently from picture to picture"),
        ]
        .into_iter()
        .filter_map(|(c, r)| c.then_some(r))
        .collect();
        let short = text.chars().filter(|c| c.is_alphabetic()).count() < 4;
        let line = json!({
            "id": i + 1, "area": "subtitles", "start_ms": o.start, "end_ms": o.last, "gone_by_ms": o.gone_by, "text": text, "short": short,
            "check": check, "agree": agree.map(|a| (a * 1000.0).round() / 1000.0), "review": !reasons.is_empty(), "why": reasons,
            "readings": o.texts.values().sum::<u32>(), "pictures": o.pictures,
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
    let gold: Vec<crate::replay::GoldLine> = serde_json::from_slice(&std::fs::read(reference)?).map_err(|e| anyhow::anyhow!("{}: {e}", reference.display()))?;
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
    let mut ev = crate::replay::evaluate(&events, &gold, 0, 1.0, 300);
    if let Some(w) = ev["wrong"].as_array().cloned() {
        let (judged, unjudged): (Vec<Value>, Vec<Value>) = w.into_iter().partition(|e| !unseen(e["t"].as_u64().unwrap_or(0)));
        ev["wrong_displays"] = json!(judged.len());
        ev["wrong"] = json!(judged);
        ev["wrong_unjudged"] = json!(unjudged.len());
    }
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
    let report = json!({ "session": session.display().to_string(), "log": files, "coverage": coverage, "sampler": sampler, "reference": reference_summary, "reference_lines": gold.len(), "evaluation": ev });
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
    let s = &r["evaluation"]["summary"];
    let n = s["lines"].as_f64().unwrap_or(0.0);
    let count = |k: &str| (s[k].as_f64().unwrap_or(0.0) * n).round();
    let mut out = String::new();
    out.push_str("تقرير اكتمال ترجمة الحوار (عيّنات منطقة الحوار)\n\n");
    out.push_str(&format!(
        "التغطية: {} دقيقة، منها {} فترة غير مغطاة ({} ثانية). أسبابها: {}.\nالحوار في الفترات غير المغطاة غير معروف، ولا يُعدّ مترجمًا ولا مفقودًا.\n\n",
        c["minutes"], c["uncovered"], c["uncovered_s"], c["uncovered_causes"]
    ));
    out.push_str(&format!("المرجع: {} سطرًا، منها {} للمراجعة (قارئ المرجع {}، والتحقق {}، وقارئ التطبيق {}).\n\n", n, r["reference"]["to_review"], r["reference"]["reader"], r["reference"]["check_reader"], r["reference"]["app_reader"]));
    out.push_str(&format!(
        "- اكتُشف: {} ({})\n- تُرجم: {} ({})\n- عُرض 300 مللي ثانية على الأقل: {} ({})\n  - في وقته (قبل اختفاء الإنجليزية): {}\n  - متأخرًا: {}\n- زمن الظهور p50/p90: {}/{} مللي ثانية\n- متوسط خطأ القراءة (CER) لما أُرسل: {}\n- ترجمات عُرضت لنص غير موجود على الشاشة: {} (وعُرضت {} في فترات غير مغطاة، فلا يُحكم عليها)\n- انتهاكات الترتيب: {}\n",
        count("D"), pct(&s["D"]), count("T"), pct(&s["T"]), count("S"), pct(&s["S"]), pct(&s["S_on_time"]), pct(&s["S_late"]),
        s["latency_ms"]["p50"], s["latency_ms"]["p90"], s["cer_avg"], r["evaluation"]["wrong_displays"], r["evaluation"]["wrong_unjudged"], r["evaluation"]["order_violations"]
    ));
    out.push_str(&format!("\nأسباب الفقد: {}\n", r["evaluation"]["loss_reasons"]));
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
