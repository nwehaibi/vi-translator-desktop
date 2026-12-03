//! fork: the dialogue sampler (Proposal A; FORK.md, «عيّنات منطقة الحوار»): a gray picture of the dialogue region of
//! the frames the capture publishes, kept in a folder of its own, so that what was on screen can be measured against
//! what the app read, translated and showed — with no video, nothing for the player to do, and nothing asked of the
//! app's reading: a frame is sampled whether or not its text was found, read or translated.
//!
//! - Frames are taken where the capture publishes them (capture.rs `Shared::put_full`, every source; the replay tool's
//!   decoder too), handed over as they are — the frame's `Arc`, nothing copied — to a keeper the sampler takes them
//!   from. The capture never waits for the sampler: the keeper is only tried (taken by the sampler that very moment,
//!   the frame isn't handed over), and a full one — the sampler held up — lets one of the frames waiting go to make
//!   room: not the sampler's next, but the one whose going leaves the shortest stretch between the others and the new
//!   one, so that what waits stays spread over the time the sampler is held up (a stall costs a coarser look at that
//!   time, not the end of it). Off (the default), the hook is one atomic load.
//! - The sampler's own thread, at the lowest priority, takes them: the dialogue region — the dialogue areas as the app
//!   reads them, grown up for stacked lines, with the game's own dialogue place whatever the areas are set to — in
//!   gray, at most `MAX_H` lines of the frame high. The frame is let go as soon as its region is copied. The picture is
//!   saved (JPEG) when it changed since the last one saved and at least `MIN_GAP_MS` after it: with frames at most
//!   150 ms apart, every line up for 300 ms is in a saved picture.
//! - `index.jsonl` in the session's folder: every frame (saved; the same as the last one saved; changed but too soon
//!   after it; not kept, and why), the frames the queue dropped, the time with no frames from the source, and every
//!   stretch of more than `UNCOVERED_MS` with no picture kept and its causes. A session takes every frame offered to it
//!   before it ends (switched off, the frames still waiting are its own): its index goes to the last frame captured
//!   while it was on. A time that isn't covered by the index is no evidence of anything.
//! - Within limits: a storage limit for the whole samples folder (all sessions), a floor of free disk space, the frames
//!   waiting `HELD` bytes at the most (`KEEP`: 2 to 8 of them, whatever their size) and the one being sampled. Nothing
//!   leaves the PC.

use std::collections::VecDeque;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, TryLockError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use vi_translator_core::config::{self, Config};
use vi_translator_core::fork::linelog;
use vi_translator_core::frame::FrameData;

/// The samples' folder in the data folder: a folder per session in it.
pub const DIR: &str = "dialogue-samples";
/// The frames waiting for the sampler: this many bytes of them at the most, and whatever their size at least and at
/// most this many (1920 × 1080: 8; 2564 × 1580: 4; 3840 × 2160: 2). A full keeper lets one go (`thin_at`): the capture
/// never waits. 8: the sampler held up 1.2 s (as on CI's Windows machine, its cores taken by threads of a higher
/// priority), the frames it then gets are 226 ms apart at the most, under the 300 ms a line is promised by
/// (`fork_a_held_up_sampler_…`).
const HELD: usize = 64 << 20;
const KEEP: (usize, usize) = (2, 8);
/// A changed picture is saved this long after the last one saved at the least.
pub const MIN_GAP_MS: u64 = 150;
/// The most the mean gray of any 16 × 16 block may differ from the last picture saved, for a picture to be the same: the
/// blocks' means from every other pixel (`frame_signature`). 3, not the 4 every pixel would be judged by: on the player's
/// frames (462, 452 pairs one after the other), no pair every pixel calls changed is called the same at 3, for 8 pairs
/// more called changed (2 %); at 4, two changes lost (`fork_sampler_over_saved_frames`).
pub const SAME_LEVEL: f32 = 3.0;
/// What every pixel of the picture would be judged by: the yardstick the sampled means are measured against (tests).
#[cfg(test)]
const EVERY_PIXEL_LEVEL: f32 = 4.0;
const BLOCK: usize = 16;
/// A frame taller than this has its region shrunk to this many lines of its height.
pub const MAX_H: u32 = 1080;
const QUALITY: u8 = 85;
/// Longer than this between two pictures kept (saved, or the same as one saved): a line up that long may be missing.
pub const UNCOVERED_MS: u64 = 300;
/// Frames further apart than this: no frames from the source for a while.
pub const GAP_MS: u64 = 400;
/// The settings' areas are looked at again after this long (from the capture's thread, never waiting for them).
const REGION_EVERY_MS: u64 = 1000;
/// Saving stops while the disk has less free space than this, and starts again with this and 256 MB more.
const FREE_FLOOR: u64 = 2 << 30;
const FREE_EVERY_MS: u64 = 10_000;
/// Around the areas, of the frame's width and height.
const MARGIN: f32 = 0.01;
/// Errors in a row before saving stops for a while (and then is tried again).
const ERRORS_IN_ROW: u32 = 5;
const RETRY_MS: u64 = 30_000;
/// The storage limit's range (MB) and default.
pub const CAP_MB: (u32, u32, u32) = (512, 3072, 65_536);

/// A part of the picture, in fractions of the frame (left, top, right, bottom).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

/// The game's dialogue place with nothing else to go by (GTA VI's subtitles grown up for stacked lines: x 0.10–0.90,
/// y 0.80 + 0.118 − 0.46 to 0.918).
pub const DEFAULT: Region = Region { x0: 0.10, y0: 0.458, x1: 0.90, y1: 0.918 };

impl Region {
    fn of(a: &config::Area) -> Region {
        Region { x0: a.x as f32, y0: a.y as f32, x1: (a.x + a.w) as f32, y1: (a.y + a.h) as f32 }
    }
    fn union(self, o: Region) -> Region {
        Region { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }
    fn pack(self) -> u64 {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 65535.0).round() as u64;
        q(self.x0) | q(self.y0) << 16 | q(self.x1) << 32 | q(self.y1) << 48
    }
    fn unpack(p: u64) -> Option<Region> {
        let g = |s: u32| ((p >> s) & 0xFFFF) as f32 / 65535.0;
        (p != 0).then(|| Region { x0: g(0), y0: g(16), x1: g(32), y1: g(48) })
    }
    fn json(self) -> Value {
        let r = |v: f32| (v * 10_000.0).round() / 10_000.0;
        json!([r(self.x0), r(self.y0), r(self.x1), r(self.y1)])
    }
}

/// The dialogue region of the settings `c`: the enabled dialogue areas (the subtitles, and any whose lines stack up,
/// grown up as the reading grows them), with the game's own subtitles grown up whatever the areas are set to (a
/// misplaced or disabled area must not hide dialogue from the measurement), and a margin.
pub fn region_of(c: &Config) -> Region {
    let mut r: Option<Region> = None;
    let mut add = |g: Region| r = Some(r.map_or(g, |r| r.union(g)));
    let game = c.game();
    for p in c.builtins.iter().filter(|p| p.id == game) {
        for a in p.areas.iter().filter(|a| a.id == "subtitles") {
            add(Region::of(&config::stack_grown(a, true)));
        }
    }
    for a in c.areas.iter().filter(|a| a.enabled) {
        let stacks = c.fx(&a.id).stacks(&a.id);
        if a.id == "subtitles" || stacks {
            add(Region::of(&config::stack_grown(a, stacks)));
        }
    }
    let r = r.unwrap_or(DEFAULT);
    Region { x0: (r.x0 - MARGIN).max(0.0), y0: (r.y0 - MARGIN).max(0.0), x1: (r.x1 + MARGIN).min(1.0), y1: (r.y1 + MARGIN).min(1.0) }
}

// ------------------------------------------------------------------------------------- the hook

/// A frame handed over: the frame, when it was published (Unix ms) and the region then (`Region::pack`).
struct Item {
    f: Arc<FrameData>,
    t: u64,
    region: u64,
    /// the session it was offered to (`GEN` then)
    of: u64,
}

/// The frames waiting for the sampler, the oldest first: the hook puts them in, the sampler's thread takes them out.
struct Keeper {
    q: Mutex<VecDeque<Item>>,
    /// the frames waiting now, and the most there were since the last per-second readings
    now: AtomicU32,
    most: AtomicU32,
    /// frames let go from a full keeper, and frames not put in (the sampler taking one that very moment), since then
    thinned: AtomicU64,
    unhanded: AtomicU64,
}

impl Keeper {
    const fn new() -> Keeper {
        Keeper {
            q: Mutex::new(VecDeque::new()),
            now: AtomicU32::new(0),
            most: AtomicU32::new(0),
            thinned: AtomicU64::new(0),
            unhanded: AtomicU64::new(0),
        }
    }

    /// A frame in, with `keep` frames waiting at the most. Never waits: the keeper taken by the sampler that very
    /// moment, the frame isn't put in (false). Full, waiting frames are let go first (`thin_at`), and freed only after the
    /// keeper is let go of.
    fn put(&self, it: Item, keep: usize) -> bool {
        let mut gone: Vec<Item> = Vec::new();
        let mut q = match self.q.try_lock() {
            Ok(q) => q,
            Err(TryLockError::Poisoned(p)) => p.into_inner(),
            Err(TryLockError::WouldBlock) => {
                self.unhanded.fetch_add(1, Ordering::Relaxed);
                return false;
            }
        };
        #[cfg(test)]
        if NEWEST_DROPPED.load(Ordering::Relaxed) && q.len() >= 2 {
            // (the queue of 2 frames this keeper replaced, for the tests' comparison: the newest dropped when full)
            self.thinned.fetch_add(1, Ordering::Relaxed);
            drop(q);
            return false;
        }
        while q.len() >= keep.max(1) {
            let i = thin_at(q.len(), |i| q[i].t, it.t);
            gone.extend(q.remove(i));
            self.thinned.fetch_add(1, Ordering::Relaxed);
        }
        q.push_back(it);
        let n = q.len() as u32;
        self.now.store(n, Ordering::Relaxed);
        self.most.fetch_max(n, Ordering::Relaxed);
        drop(q);
        drop(gone);
        true
    }

    /// The oldest frame waiting (the sampler's thread: it may wait a moment for the keeper; the hook never does).
    fn take(&self) -> Option<Item> {
        let mut q = self.q.lock().unwrap_or_else(|e| e.into_inner());
        let it = q.pop_front();
        self.now.store(q.len() as u32, Ordering::Relaxed);
        it
    }

    /// The most frames waiting since it was last asked (and from now on, as many as wait now); the frames let go and
    /// not put in since then.
    fn readings(&self) -> (u64, u64, u64) {
        let most = self.most.swap(self.now.load(Ordering::Relaxed), Ordering::Relaxed) as u64;
        (most, self.thinned.swap(0, Ordering::Relaxed), self.unhanded.swap(0, Ordering::Relaxed))
    }
}

/// A full keeper, a frame published at `t` to come in: which of the `n` frames waiting (the times `at`) to let go. Never
/// the first, the sampler's next (where a stretch it is held up starts); of the others, the one whose going leaves the
/// shortest time between the frames either side of it, the new one counted — the first of them, if more than one.
/// What waits stays spread over the time the sampler is held up, rather than the first frames of it kept and the rest
/// of it lost.
fn thin_at(n: usize, at: impl Fn(usize) -> u64, t: u64) -> usize {
    let at = |i: usize| if i < n { at(i) } else { t };
    (1..n).min_by_key(|&i| at(i + 1).saturating_sub(at(i - 1))).unwrap_or(0)
}

/// How many frames of `bytes` each may wait.
fn keep_for(bytes: usize) -> usize {
    (HELD / bytes.max(1)).clamp(KEEP.0, KEEP.1)
}

static ON: AtomicBool = AtomicBool::new(false);
static KEEPER: Keeper = Keeper::new();
/// (the tests' comparison: the keeper as the 2 frames' queue it replaced, the newest dropped when full)
#[cfg(test)]
static NEWEST_DROPPED: AtomicBool = AtomicBool::new(false);
/// the sampler's thread, woken when a frame comes in
static SAMPLER: OnceLock<std::thread::Thread> = OnceLock::new();
/// the region (packed) and when it was taken from the settings
static REGION: AtomicU64 = AtomicU64::new(0);
static REGION_AT: AtomicU64 = AtomicU64::new(0);
static CFG: OnceLock<Arc<Mutex<Config>>> = OnceLock::new();
static CAP: AtomicU32 = AtomicU32::new(CAP_MB.1);

/// The app's settings, for the dialogue areas (at start; the replay tool's own).
pub fn watch(cfg: Arc<Mutex<Config>>) {
    let _ = CFG.set(cfg);
}

/// A full frame was published (the capture's hook): handed to the sampler if it's on — never waiting, nothing copied.
pub fn offer(f: &Arc<FrameData>) {
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    let Some(sampler) = SAMPLER.get() else { return };
    let t = linelog::unix_ms();
    let region = region_now(t);
    let of = GEN.load(Ordering::Acquire);
    if KEEPER.put(Item { f: f.clone(), t, region, of }, keep_for(f.rgba.len())) {
        sampler.unpark();
    }
    // (a frame not put in, or let go from the keeper: the sampler sees its number missing and says so)
}

/// The region now: the settings' areas looked at again once a second, only when no one else holds them (the capture
/// never waits on the settings); until then, the last one.
fn region_now(t: u64) -> u64 {
    let cur = REGION.load(Ordering::Relaxed);
    if cur != 0 && t.saturating_sub(REGION_AT.load(Ordering::Relaxed)) < REGION_EVERY_MS {
        return cur;
    }
    let fresh = match CFG.get() {
        Some(cfg) => match cfg.try_lock() {
            Ok(c) => Some(region_of(&c).pack()),
            Err(_) => None,
        },
        None => Some(DEFAULT.pack()),
    };
    match fresh {
        Some(r) => {
            REGION.store(r, Ordering::Relaxed);
            REGION_AT.store(t, Ordering::Relaxed);
            r
        }
        None if cur != 0 => cur,
        None => DEFAULT.pack(),
    }
}

// ------------------------------------------------------------------------------------- switching

#[derive(Clone, PartialEq)]
struct Want {
    dir: PathBuf,
}

/// What the sampler should do (None: nothing), and how many times that changed.
static WANT: Mutex<(u64, Option<Want>)> = Mutex::new((0, None));
static GEN: AtomicU64 = AtomicU64::new(0);

/// Sample into the folder `dir` (None: stop), keeping the whole folder within `cap_mb` MB. On, a new session's folder in
/// it; the same folder again: the session goes on (a new limit applies to it at once).
pub fn configure(dir: Option<PathBuf>, cap_mb: u32) {
    CAP.store(cap_mb.clamp(CAP_MB.0, CAP_MB.2), Ordering::Relaxed);
    let want = dir.map(|dir| Want { dir });
    let mut w = WANT.lock().unwrap();
    if w.1 == want {
        return;
    }
    if want.is_some() && thread().is_none() {
        set_status(json!({ "error": "the sampler's thread could not be started" }));
        return;
    }
    ON.store(false, Ordering::Relaxed);
    w.0 += 1;
    w.1 = want;
    GEN.store(w.0, Ordering::Release);
    // (frames offered from now on belong to the new session: the sampler takes it up before any of them)
    ON.store(w.1.is_some(), Ordering::Relaxed);
}

/// The sampler's thread (one for the program's life, started the first time it's turned on).
fn thread() -> Option<&'static std::thread::Thread> {
    if let Some(t) = SAMPLER.get() {
        return Some(t);
    }
    let h = std::thread::Builder::new().name("dialogue-sampler".into()).spawn(run).ok()?;
    let _ = SAMPLER.set(h.thread().clone());
    SAMPLER.get()
}

/// The lowest priority for this thread: the capture, the reading and the translator first.
fn lower_priority() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_LOWEST};
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST);
    }
    // (Linux, where the tests run: the thread's nice value at its highest, the same said the Linux way)
    #[cfg(target_os = "linux")]
    unsafe {
        unsafe extern "C" {
            fn setpriority(which: i32, who: u32, prio: i32) -> i32;
            fn gettid() -> i32;
        }
        // (PRIO_PROCESS with a thread's id: that thread alone)
        let _ = setpriority(0, gettid() as u32, 19);
    }
}

/// The next frame waiting, waiting `wait` for one at the most (woken when one comes in).
fn next(wait: Duration) -> Option<Item> {
    if let Some(it) = KEEPER.take() {
        return Some(it);
    }
    // (a frame put in between the two: the wake-up it brings is kept for this, which then returns at once)
    std::thread::park_timeout(wait);
    KEEPER.take()
}

fn run() {
    lower_priority();
    // the session now (`GEN` when it started), and a frame taken that is a later one's
    let mut seen = 0u64;
    let mut session: Option<Session> = None;
    let mut later: Option<Item> = None;
    loop {
        match later.take().or_else(|| next(Duration::from_millis(250))) {
            // a frame offered while the session now was on is its own, even after it was switched off or changed: it
            // takes every one of them before it ends (what waited for it, up to the last frame offered, is in its index)
            Some(it) if it.of == seen => {
                if let Some(s) = session.as_mut() {
                    // (how long after it was published the sampler took it up: how far behind it is)
                    let lag = linelog::unix_ms().saturating_sub(it.t);
                    s.frame_after(it.f, it.t, Region::unpack(it.region), lag);
                }
                continue;
            }
            // (a session switched again before the sampler got to it, never started: no one's)
            Some(it) if it.of < seen => continue,
            // a later session's: this one's are all taken (the keeper keeps the order frames came in)
            Some(it) => later = Some(it),
            None => {
                if let Some(s) = session.as_mut() {
                    s.idle(linelog::unix_ms());
                }
            }
        }
        let g = GEN.load(Ordering::Acquire);
        if g != seen {
            seen = g;
            if let Some(s) = session.take() {
                s.end("off", linelog::unix_ms());
            }
            let want = WANT.lock().unwrap().1.clone();
            // (the keeper's readings from before are not the new session's)
            let _ = KEEPER.readings();
            session = want.and_then(|w| match Session::start(&w.dir, linelog::unix_ms(), free_bytes) {
                Ok(s) => Some(s),
                Err(e) => {
                    set_status(json!({ "error": format!("{e:#}") }));
                    None
                }
            });
            if later.as_ref().is_some_and(|it| it.of != seen) {
                later = None;
            }
        }
    }
}

// ------------------------------------------------------------------------------------- status

static STATUS: Mutex<Option<Value>> = Mutex::new(None);

fn set_status(v: Value) {
    *STATUS.lock().unwrap() = Some(v);
}

/// What the sampler is doing (the window shows it): on, its session's folder, pictures saved, bytes, stretches not
/// covered, why it isn't saving if it isn't, its last error.
pub fn status() -> Value {
    let mut v = STATUS.lock().unwrap().clone().unwrap_or_else(|| json!({}));
    v["on"] = json!(ON.load(Ordering::Relaxed));
    v
}

// ------------------------------------------------------------------------------------- the pictures

/// A picture in gray, a byte a pixel.
pub struct Gray {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

#[inline]
fn luma(p: &[u8]) -> u32 {
    (77 * p[0] as u32 + 150 * p[1] as u32 + 29 * p[2] as u32 + 128) >> 8
}

/// Where the region is in a frame (pixels: `x0..x1`, `y0..y1`), and the size of its picture (`ow` × `oh`: the region's,
/// shrunk to `MAX_H` lines of the frame's height if it's taller).
pub struct Place {
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
    pub ow: usize,
    pub oh: usize,
}

/// The region `r` in the frame. None: no frame, or a region of less than 8 pixels a side.
pub fn place_of(f: &FrameData, r: Region) -> Option<Place> {
    let (fw, fh) = (f.w as usize, f.h as usize);
    if fw == 0 || fh == 0 || f.rgba.len() < fw * fh * 4 {
        return None;
    }
    let at = |v: f32, n: usize| ((f64::from(v) * n as f64).round().max(0.0) as usize).min(n);
    let (x0, x1, y0, y1) = (at(r.x0, fw), at(r.x1, fw), at(r.y0, fh), at(r.y1, fh));
    if x1 < x0 + 8 || y1 < y0 + 8 {
        return None;
    }
    let (sw, sh) = (x1 - x0, y1 - y0);
    let (ow, oh) = if f.h > MAX_H {
        let s = f64::from(MAX_H) / f64::from(f.h);
        (((sw as f64 * s).round() as usize).max(1), ((sh as f64 * s).round() as usize).max(1))
    } else {
        (sw, sh)
    };
    Some(Place { x0, x1, y0, y1, ow, oh })
}

/// The region `r` of the frame in gray, shrunk to `MAX_H` lines of the frame's height if it's taller (each pixel the
/// mean of the ones it covers). None: no frame, or a region of less than 8 pixels a side.
pub fn gray_region(f: &FrameData, r: Region) -> Option<Gray> {
    let fw = f.w as usize;
    let Place { x0, x1, y0, y1, ow, oh } = place_of(f, r)?;
    let (sw, sh) = (x1 - x0, y1 - y0);
    let mut out = vec![0u8; ow * oh];
    if (ow, oh) == (sw, sh) {
        for y in 0..oh {
            let row = &f.rgba[((y0 + y) * fw + x0) * 4..((y0 + y) * fw + x1) * 4];
            for (o, p) in out[y * ow..(y + 1) * ow].iter_mut().zip(row.chunks_exact(4)) {
                *o = luma(p) as u8;
            }
        }
    } else {
        let cols: Vec<usize> = (0..=ow).map(|i| i * sw / ow).collect();
        let mut acc = vec![0u32; sw];
        for oy in 0..oh {
            let ya = y0 + oy * sh / oh;
            let yb = (y0 + (oy + 1) * sh / oh).max(ya + 1);
            acc.fill(0);
            for y in ya..yb {
                let row = &f.rgba[(y * fw + x0) * 4..(y * fw + x1) * 4];
                for (a, p) in acc.iter_mut().zip(row.chunks_exact(4)) {
                    *a += luma(p);
                }
            }
            let rows = (yb - ya) as u32;
            for ox in 0..ow {
                let (xa, xb) = (cols[ox], cols[ox + 1].max(cols[ox] + 1));
                let n = rows * (xb - xa) as u32;
                let s: u32 = acc[xa..xb].iter().sum();
                out[oy * ow + ox] = ((s + n / 2) / n) as u8;
            }
        }
    }
    Some(Gray { w: ow, h: oh, px: out })
}

/// The mean gray of each 16 × 16 block of the region's picture (row by row), from the frame itself: every other pixel
/// both ways (in a frame taller than `MAX_H`, every `step`-th, the same share of each block) — a quarter of the pixels,
/// and no picture made: the picture is made only for a frame saved. (What it's measured against, the mean of every
/// pixel of the picture, on the player's frames: the test `fork_sampler_over_saved_frames`.)
pub fn frame_signature(f: &FrameData, p: &Place) -> Vec<f32> {
    let fw = f.w as usize;
    let (sw, sh) = (p.x1 - p.x0, p.y1 - p.y0);
    let (bw, bh) = (p.ow.div_ceil(BLOCK), p.oh.div_ceil(BLOCK));
    let step = ((2 * sh) as f64 / p.oh as f64).round().max(2.0) as usize;
    // (the columns read, each with its block's column)
    let cols: Vec<(usize, usize)> = (0..sw).step_by(step).map(|x| ((p.x0 + x) * 4, ((x * p.ow / sw) / BLOCK).min(bw - 1))).collect();
    let mut sum = vec![0u32; bw * bh];
    let mut n = vec![0u32; bw * bh];
    for y in (0..sh).step_by(step) {
        let base = ((y * p.oh / sh) / BLOCK).min(bh - 1) * bw;
        let row = &f.rgba[(p.y0 + y) * fw * 4..(p.y0 + y + 1) * fw * 4];
        for &(i, bx) in &cols {
            sum[base + bx] += luma(&row[i..i + 4]);
            n[base + bx] += 1;
        }
    }
    sum.iter().zip(&n).map(|(&s, &c)| if c > 0 { s as f32 / c as f32 } else { 0.0 }).collect()
}

/// The mean gray of each 16 × 16 block (row by row) of a picture, every pixel of it: what `frame_signature` stands for.
#[cfg(test)]
fn signature(g: &Gray) -> Vec<f32> {
    let bw = g.w.div_ceil(BLOCK);
    let bh = g.h.div_ceil(BLOCK);
    let mut sum = vec![0u32; bw * bh];
    for y in 0..g.h {
        let base = (y / BLOCK) * bw;
        for (bx, chunk) in g.px[y * g.w..(y + 1) * g.w].chunks(BLOCK).enumerate() {
            sum[base + bx] += chunk.iter().map(|&v| u32::from(v)).sum::<u32>();
        }
    }
    let mut out = Vec::with_capacity(bw * bh);
    for by in 0..bh {
        let rows = (g.h - by * BLOCK).min(BLOCK);
        for bx in 0..bw {
            let cols = (g.w - bx * BLOCK).min(BLOCK);
            out.push(sum[by * bw + bx] as f32 / (rows * cols) as f32);
        }
    }
    out
}

fn max_diff(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max)
}

fn encode(g: &Gray) -> anyhow::Result<Vec<u8>> {
    let mut out = Vec::with_capacity(g.w * g.h / 6);
    jpeg_encoder::Encoder::new(&mut out, QUALITY).encode(&g.px, g.w as u16, g.h as u16, jpeg_encoder::ColorType::Luma)?;
    Ok(out)
}

// ------------------------------------------------------------------------------------- the disk

/// The free space for this user on the disk of `dir` (None: not known).
pub fn free_bytes(dir: &Path) -> Option<u64> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetDiskFreeSpaceExW(dir: *const u16, avail: *mut u64, total: *mut u64, free: *mut u64) -> i32;
        }
        let w: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
        let (mut avail, mut total, mut free) = (0u64, 0u64, 0u64);
        let ok = unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut avail, &mut total, &mut free) } != 0;
        ok.then_some(avail)
    }
    #[cfg(not(windows))]
    {
        let _ = dir;
        None
    }
}

/// The bytes in a folder and its folders.
fn folder_size(dir: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    rd.flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => folder_size(&e.path()),
            Ok(_) => e.metadata().map(|m| m.len()).unwrap_or(0),
            Err(_) => 0,
        })
        .sum()
}

// ------------------------------------------------------------------------------------- a session

/// Why pictures aren't saved now.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Blocked {
    /// the samples' folder is at its storage limit
    Cap,
    /// the disk has less free space than the floor
    Floor,
    /// writing failed again and again (tried again after a while)
    Errors,
}

impl Blocked {
    fn word(self) -> &'static str {
        match self {
            Blocked::Cap => "cap",
            Blocked::Floor => "floor",
            Blocked::Errors => "err",
        }
    }
}

/// What happened since the last picture kept (an uncovered stretch's causes).
#[derive(Default)]
struct Since {
    dropped: u64,
    max_interval: u64,
    waited: u32,
    blocked: [u32; 3],
    no_region: u32,
}

#[derive(Default)]
struct Counts {
    frames: u64,
    saved: u64,
    same: u64,
    waited: u64,
    dropped: u64,
    not_kept: u64,
    bytes: u64,
    uncovered: u64,
    uncovered_ms: u64,
    ms_sum: f64,
    ms_max: f64,
    /// how long after they were published frames were taken up (ms: the sum, the most)
    lag_sum: u64,
    lag_max: u64,
    /// the longest a picture took to make into JPEG, and to write (ms)
    encode_max: f64,
    write_max: f64,
    /// the most frames waiting; frames let go from a full keeper; frames not put in
    queue_max: u64,
    thinned: u64,
    unhanded: u64,
}

#[derive(Clone, Copy)]
struct Last {
    seq: u64,
    t: u64,
    w: u32,
    h: u32,
    region: Option<Region>,
}

struct Kept {
    w: usize,
    h: usize,
    sig: Vec<f32>,
    file: String,
}

/// A session: its folder, `index.jsonl` in it, and its pictures (`mNNN/d_<t>_<seq>.jpg`, a folder per minute).
pub struct Session {
    dir: PathBuf,
    root: PathBuf,
    index: std::io::BufWriter<std::fs::File>,
    started: u64,
    used_before: u64,
    free: fn(&Path) -> Option<u64>,
    free_at: u64,
    free_last: Option<u64>,
    /// the storage limit for this session alone (tests); None: the switch's (`CAP`), as it is now
    cap: Option<u64>,
    blocked: Option<Blocked>,
    blocked_at: u64,
    errors: u32,
    last: Option<Last>,
    kept: Option<Kept>,
    /// when the last picture was saved, and when the last one was kept (saved or the same)
    saved_t: Option<u64>,
    kept_t: Option<u64>,
    first_kept: Option<u64>,
    since: Since,
    total: Counts,
    second: Counts,
    second_at: u64,
    minutes: std::collections::HashSet<u64>,
}

impl Session {
    /// A new session in `root` (made if missing), at `now` (Unix ms), with the disk's free space from `free`.
    pub fn start(root: &Path, now: u64, free: fn(&Path) -> Option<u64>) -> anyhow::Result<Session> {
        Self::start_with(root, now, free, None)
    }

    fn start_with(root: &Path, now: u64, free: fn(&Path) -> Option<u64>, cap: Option<u64>) -> anyhow::Result<Session> {
        std::fs::create_dir_all(root)?;
        let used_before = folder_size(root);
        let base = linelog::utc_stamp(now);
        let mut dir = root.join(&base);
        let mut n = 2;
        while dir.exists() {
            dir = root.join(format!("{base}-{n}"));
            n += 1;
        }
        std::fs::create_dir(&dir)?;
        let index = std::io::BufWriter::with_capacity(64 * 1024, std::fs::File::create_new(dir.join("index.jsonl"))?);
        let mut s = Session {
            dir,
            root: root.to_path_buf(),
            index,
            started: now,
            used_before,
            free,
            free_at: now,
            free_last: free(root),
            cap,
            blocked: None,
            blocked_at: 0,
            errors: 0,
            last: None,
            kept: None,
            saved_t: None,
            kept_t: None,
            first_kept: None,
            since: Since::default(),
            total: Counts::default(),
            second: Counts::default(),
            second_at: now,
            minutes: Default::default(),
        };
        let free_now = s.free_last;
        let cpus = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(0);
        s.line(json!({
            "ev": "start", "t": now, "app": vi_translator_core::VERSION, "format": 1,
            "region": "the enabled dialogue areas (grown up for stacked lines as the reading grows them) and the game's own subtitles grown up, with 1 % around",
            "gray": true, "quality": QUALITY, "max_h": MAX_H, "block": BLOCK, "same_level": SAME_LEVEL, "min_gap_ms": MIN_GAP_MS,
            "uncovered_ms": UNCOVERED_MS, "gap_ms": GAP_MS, "keep": [KEEP.0, KEEP.1], "held_mb": HELD >> 20,
            "cap_mb": s.cap_bytes() >> 20, "used_mb_before": used_before / (1 << 20), "free_mb": free_now.map(|b| b / (1 << 20)), "floor_mb": FREE_FLOOR / (1 << 20),
            "cpus": cpus, "pid": std::process::id(),
        }));
        s.check_room(now);
        s.publish();
        Ok(s)
    }

    fn line(&mut self, v: Value) {
        let mut s = v.to_string();
        s.push('\n');
        if self.index.write_all(s.as_bytes()).is_ok() {
            self.total.bytes += s.len() as u64;
            self.second.bytes += s.len() as u64;
        }
    }

    fn cap_bytes(&self) -> u64 {
        self.cap.unwrap_or_else(|| u64::from(CAP.load(Ordering::Relaxed)) << 20)
    }

    /// Room to save: the storage limit (at every frame) and the disk's free space (looked at every 10 s).
    fn check_room(&mut self, t: u64) {
        if t.saturating_sub(self.free_at) >= FREE_EVERY_MS {
            self.free_at = t;
            self.free_last = (self.free)(&self.root);
        }
        let cap = self.cap_bytes();
        let used = self.used_before + self.total.bytes;
        let was = self.blocked;
        // (started again only with 256 MB more than the floor: not on and off at its edge)
        let floor = FREE_FLOOR + if was == Some(Blocked::Floor) { 256 << 20 } else { 0 };
        self.blocked = if used >= cap {
            Some(Blocked::Cap)
        } else if self.free_last.is_some_and(|f| f < floor) {
            Some(Blocked::Floor)
        } else if was == Some(Blocked::Errors) && t.saturating_sub(self.blocked_at) < RETRY_MS {
            Some(Blocked::Errors)
        } else {
            None
        };
        if self.blocked != was {
            self.blocked_at = t;
            if was == Some(Blocked::Errors) {
                self.errors = 0;
            }
            let free = self.free_last.map(|f| f >> 20);
            match self.blocked {
                Some(b) => self.line(json!({ "ev": "stopped", "t": t, "why": b.word(), "used_mb": used >> 20, "cap_mb": cap >> 20, "free_mb": free })),
                None => self.line(json!({ "ev": "resumed", "t": t, "used_mb": used >> 20, "cap_mb": cap >> 20, "free_mb": free })),
            }
        }
    }

    /// A frame (published at `t`, Unix ms), with the region then (None: none). (The tests' way in: the sampler's thread
    /// says how late it took the frame up, `frame_after`.)
    #[cfg(test)]
    pub fn frame(&mut self, f: Arc<FrameData>, t: u64, region: Option<Region>) {
        self.frame_after(f, t, region, 0);
    }

    /// The same, taken up `lag` ms after it was published (the sampler's thread).
    fn frame_after(&mut self, f: Arc<FrameData>, t: u64, region: Option<Region>, lag: u64) {
        let t0 = Instant::now();
        let (seq, w, h) = (f.seq, f.w, f.h);
        if t.saturating_sub(self.second_at) >= 1000 {
            self.per_second(t);
        }
        for c in [&mut self.total, &mut self.second] {
            c.frames += 1;
            c.lag_sum += lag;
            c.lag_max = c.lag_max.max(lag);
        }
        // what was lost before it
        match self.last {
            Some(l) => {
                let interval = t.saturating_sub(l.t);
                if seq > l.seq + 1 {
                    let n = seq - l.seq - 1;
                    self.total.dropped += n;
                    self.second.dropped += n;
                    self.since.dropped += n;
                    self.line(json!({ "ev": "dropped", "t": t, "from_seq": l.seq + 1, "to_seq": seq - 1, "n": n, "t0": l.t, "t1": t, "cause": "busy", "lag_ms": lag }));
                } else if seq <= l.seq {
                    self.line(json!({ "ev": "renumbered", "t": t, "seq": seq, "was": l.seq }));
                } else {
                    // (the time between two frames the source sent one after the other: its own)
                    self.since.max_interval = self.since.max_interval.max(interval);
                    if interval > GAP_MS {
                        self.line(json!({ "ev": "gap", "t": t, "t0": l.t, "t1": t, "ms": interval, "cause": "source" }));
                    }
                }
                if (w, h) != (l.w, l.h) {
                    self.line(json!({ "ev": "size", "t": t, "seq": seq, "w": w, "h": h, "was": [l.w, l.h] }));
                }
                if region != l.region {
                    self.line(json!({ "ev": "region", "t": t, "seq": seq, "region": region.map(|r| r.json()) }));
                }
            }
            None => {
                self.line(json!({ "ev": "size", "t": t, "seq": seq, "w": w, "h": h }));
                self.line(json!({ "ev": "region", "t": t, "seq": seq, "region": region.map(|r| r.json()) }));
            }
        }
        self.last = Some(Last { seq, t, w, h, region });
        self.check_room(t);
        if let Some(b) = self.blocked {
            self.since.blocked[b as usize] += 1;
            self.not_kept(seq, t, b.word(), t0);
            return;
        }
        let Some((r, place)) = region.and_then(|r| Some((r, place_of(&f, r)?))) else {
            self.since.no_region += 1;
            self.not_kept(seq, t, "no_region", t0);
            return;
        };
        let sig = frame_signature(&f, &place);
        let d = match &self.kept {
            Some(k) if (k.w, k.h) == (place.ow, place.oh) => Some(max_diff(&k.sig, &sig)),
            _ => None,
        };
        let dj = d.map(|d| (d * 10.0).round() / 10.0);
        if let (Some(d), Some(k)) = (d, &self.kept) {
            if d < SAME_LEVEL {
                let of = k.file.clone();
                self.total.same += 1;
                self.second.same += 1;
                self.kept_now(t);
                let ms = self.took(t0);
                self.line(json!({ "seq": seq, "t": t, "k": "same", "d": dj, "of": of, "ms": ms }));
                return;
            }
        }
        if self.saved_t.is_some_and(|s| t.saturating_sub(s) < MIN_GAP_MS) {
            self.total.waited += 1;
            self.second.waited += 1;
            self.since.waited += 1;
            let ms = self.took(t0);
            self.line(json!({ "seq": seq, "t": t, "k": "wait", "d": dj, "ms": ms }));
            return;
        }
        // (the picture: made only now, to be saved; the frame's memory back to the capture's as soon as it is)
        let Some(g) = gray_region(&f, r) else {
            self.since.no_region += 1;
            self.not_kept(seq, t, "no_region", t0);
            return;
        };
        drop(f);
        let minute = t.saturating_sub(self.started) / 60_000;
        let file = format!("m{minute:03}/d_{t}_{seq}.jpg");
        let te = Instant::now();
        let jpeg = encode(&g);
        let tw = Instant::now();
        let saved = jpeg.and_then(|jpeg| {
            if self.minutes.insert(minute) {
                std::fs::create_dir_all(self.dir.join(format!("m{minute:03}")))?;
            }
            std::fs::write(self.dir.join(&file), &jpeg)?;
            Ok(jpeg.len() as u64)
        });
        let (enc, wr) = ((tw - te).as_secs_f64() * 1000.0, tw.elapsed().as_secs_f64() * 1000.0);
        for c in [&mut self.total, &mut self.second] {
            c.encode_max = c.encode_max.max(enc);
            c.write_max = c.write_max.max(wr);
        }
        match saved {
            Ok(b) => {
                self.errors = 0;
                self.total.saved += 1;
                self.second.saved += 1;
                self.total.bytes += b;
                self.second.bytes += b;
                self.saved_t = Some(t);
                self.kept_now(t);
                self.kept = Some(Kept { w: g.w, h: g.h, sig, file: file.clone() });
                let ms = self.took(t0);
                self.line(json!({ "seq": seq, "t": t, "k": "saved", "d": dj, "f": file, "w": g.w, "h": g.h, "b": b, "ms": ms }));
            }
            Err(e) => {
                self.errors += 1;
                self.since.blocked[Blocked::Errors as usize] += 1;
                self.line(json!({ "ev": "error", "t": t, "seq": seq, "error": format!("{e:#}") }));
                set_status(json!({ "error": format!("{e:#}"), "folder": self.dir.display().to_string() }));
                if self.errors >= ERRORS_IN_ROW {
                    self.blocked = Some(Blocked::Errors);
                    self.blocked_at = t;
                    self.line(json!({ "ev": "stopped", "t": t, "why": "err", "errors": self.errors }));
                }
                self.not_kept(seq, t, "err", t0);
            }
        }
    }

    fn not_kept(&mut self, seq: u64, t: u64, why: &str, t0: Instant) {
        self.total.not_kept += 1;
        self.second.not_kept += 1;
        let ms = self.took(t0);
        self.line(json!({ "seq": seq, "t": t, "k": why, "ms": ms }));
    }

    fn took(&mut self, t0: Instant) -> f64 {
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        for c in [&mut self.total, &mut self.second] {
            c.ms_sum += ms;
            c.ms_max = c.ms_max.max(ms);
        }
        (ms * 100.0).round() / 100.0
    }

    /// A picture kept at `t` (saved, or the same as the last saved): the stretch since the last one, if too long.
    fn kept_now(&mut self, t: u64) {
        if let Some(k) = self.kept_t {
            let ms = t.saturating_sub(k);
            if ms > UNCOVERED_MS {
                let causes = self.causes();
                self.total.uncovered += 1;
                self.total.uncovered_ms += ms;
                self.line(json!({ "ev": "uncovered", "t": t, "t0": k, "t1": t, "ms": ms, "causes": causes, "dropped": self.since.dropped, "max_interval_ms": self.since.max_interval }));
            }
        }
        self.first_kept.get_or_insert(t);
        self.kept_t = Some(t);
        self.since = Since::default();
    }

    /// Why nothing was kept for a while: frames dropped by the queue (the sampler behind: "busy"), no frames from the source
    /// ("source", over 400 ms; "slow", frames over 150 ms apart), saving stopped ("cap", "floor", "err"), no region.
    fn causes(&self) -> Vec<&'static str> {
        let s = &self.since;
        let mut c = Vec::new();
        if s.dropped > 0 {
            c.push("busy");
        }
        if s.max_interval > GAP_MS {
            c.push("source");
        } else if s.max_interval > MIN_GAP_MS {
            c.push("slow");
        }
        for b in [Blocked::Cap, Blocked::Floor, Blocked::Errors] {
            if s.blocked[b as usize] > 0 {
                c.push(b.word());
            }
        }
        if s.no_region > 0 {
            c.push("no_region");
        }
        if c.is_empty() && s.waited > 0 {
            c.push("wait");
        }
        c
    }

    /// The keeper's readings since they were last taken (the frames waiting at the most, let go, not put in), counted.
    fn keeper_readings(&mut self) {
        let (most, thinned, unhanded) = KEEPER.readings();
        for c in [&mut self.total, &mut self.second] {
            c.queue_max = c.queue_max.max(most);
            c.thinned += thinned;
            c.unhanded += unhanded;
        }
    }

    fn per_second(&mut self, t: u64) {
        self.keeper_readings();
        let s = std::mem::take(&mut self.second);
        let n = s.frames.max(1) as f64;
        let r2 = |v: f64| (v * 100.0).round() / 100.0;
        self.line(json!({
            "ev": "stats", "t": t, "ms": t.saturating_sub(self.second_at), "frames": s.frames, "saved": s.saved, "same": s.same, "wait": s.waited,
            "dropped": s.dropped, "not_kept": s.not_kept, "bytes": s.bytes, "proc_ms_avg": r2(s.ms_sum / n),
            "proc_ms_max": r2(s.ms_max), "queue_max": s.queue_max, "thinned": s.thinned, "unhanded": s.unhanded,
            "lag_ms_avg": r2(s.lag_sum as f64 / n), "lag_ms_max": s.lag_max, "encode_ms_max": r2(s.encode_max), "write_ms_max": r2(s.write_max),
            "session_mb": ((self.total.bytes as f64) / 1048576.0 * 10.0).round() / 10.0,
        }));
        self.second_at = t;
        let _ = self.index.flush();
        self.publish();
    }

    fn publish(&self) {
        set_status(json!({
            "folder": self.dir.display().to_string(), "since": self.started, "frames": self.total.frames, "saved": self.total.saved,
            "same": self.total.same, "dropped": self.total.dropped, "bytes": self.total.bytes, "uncovered": self.total.uncovered,
            "uncovered_ms": self.total.uncovered_ms, "stopped": self.blocked.map(|b| b.word()),
        }));
    }

    /// Nothing for a while (the queue empty): the index written out.
    pub fn idle(&mut self, t: u64) {
        if t.saturating_sub(self.second_at) >= 1000 {
            self.per_second(t);
        }
    }

    /// The session ends (`why`): what it covered.
    pub fn end(mut self, why: &str, t: u64) {
        let last = self.last.as_ref().map(|l| l.t);
        // (a stretch after the last picture kept, to the last frame: as long as any other)
        if let (Some(k), Some(l)) = (self.kept_t, last) {
            if l.saturating_sub(k) > UNCOVERED_MS {
                let causes = self.causes();
                self.total.uncovered += 1;
                self.total.uncovered_ms += l - k;
                self.line(json!({ "ev": "uncovered", "t": t, "t0": k, "t1": l, "ms": l - k, "causes": causes, "dropped": self.since.dropped, "max_interval_ms": self.since.max_interval, "at_end": true }));
            }
        }
        self.keeper_readings();
        let c = &self.total;
        let r2 = |v: f64| (v * 100.0).round() / 100.0;
        let n = c.frames.max(1) as f64;
        let v = json!({
            "ev": "end", "t": t, "why": why, "frames": c.frames, "saved": c.saved, "same": c.same, "wait": c.waited, "dropped": c.dropped,
            "not_kept": c.not_kept, "bytes": c.bytes, "uncovered": c.uncovered, "uncovered_ms": c.uncovered_ms,
            "covered_from": self.first_kept, "covered_to": self.kept_t, "last_frame": last,
            "proc_ms_avg": r2(c.ms_sum / n), "proc_ms_max": r2(c.ms_max), "queue_max": c.queue_max, "thinned": c.thinned, "unhanded": c.unhanded,
            "lag_ms_avg": r2(c.lag_sum as f64 / n), "lag_ms_max": c.lag_max, "encode_ms_max": r2(c.encode_max), "write_ms_max": r2(c.write_max),
        });
        self.line(v);
        let _ = self.index.flush();
        self.publish();
    }

    /// The session's folder (the tests').
    #[cfg(test)]
    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

// ------------------------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vit-sampler-{name}-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn no_free(_: &Path) -> Option<u64> {
        None
    }
    fn plenty(_: &Path) -> Option<u64> {
        Some(500 << 30)
    }
    fn little(_: &Path) -> Option<u64> {
        Some(1 << 30)
    }

    fn read_index(dir: &Path) -> Vec<Value> {
        std::fs::read_to_string(dir.join("index.jsonl")).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    #[test]
    fn fork_the_region_is_the_dialogues_whatever_the_areas_say() {
        let mut c = Config::default();
        c.profile = "gta6".into();
        c.normalize();
        let r = region_of(&c);
        // GTA VI's subtitles, grown up for stacked lines, with 1 % around
        assert!((r.x0 - 0.09).abs() < 1e-4 && (r.x1 - 0.91).abs() < 1e-4, "{r:?}");
        assert!((r.y0 - 0.448).abs() < 1e-3 && (r.y1 - 0.928).abs() < 1e-3, "{r:?}");
        // the areas turned off: the game's own place still
        let mut off = c.clone();
        off.areas.iter_mut().for_each(|a| a.enabled = false);
        assert_eq!(region_of(&off), r);
        // a subtitles area moved lower and wider by the player: the region grows to take it in too
        let mut moved = c.clone();
        moved.areas.push(config::Area { id: "subtitles".into(), enabled: true, x: 0.02, y: 0.90, w: 0.96, h: 0.08, ..Default::default() });
        let m = region_of(&moved);
        assert!(m.x0 <= 0.011 && m.x1 >= 0.989 && m.y1 >= 0.989 && m.y0 <= r.y0 + 1e-6, "{m:?}");
        // packing keeps it to 1/65535
        let p = Region::unpack(r.pack()).unwrap();
        assert!((p.x0 - r.x0).abs() < 2e-5 && (p.y1 - r.y1).abs() < 2e-5);
    }

    #[test]
    fn fork_the_picture_is_the_region_in_gray_at_most_1080_high() {
        // a 2560 × 1440 frame: red left half, blue right half
        let (w, h) = (2560u32, 1440u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h as usize {
            for x in 0..w as usize {
                let i = (y * w as usize + x) * 4;
                if x < w as usize / 2 {
                    rgba[i] = 200;
                } else {
                    rgba[i + 2] = 200;
                }
                rgba[i + 3] = 255;
            }
        }
        let f = FrameData { w, h, rgba, seq: 1 };
        let g = gray_region(&f, Region { x0: 0.25, y0: 0.5, x1: 0.75, y1: 1.0 }).unwrap();
        assert_eq!((g.w, g.h), (960, 540), "shrunk by 1080/1440");
        assert_eq!(g.px[10], ((77 * 200 + 128) >> 8) as u8, "red in gray");
        assert_eq!(g.px[g.w - 10], ((29 * 200 + 128) >> 8) as u8, "blue in gray");
        // a 1080p frame: its own size
        let f = FrameData { w: 1920, h: 1080, rgba: vec![255; 1920 * 1080 * 4], seq: 2 };
        let g = gray_region(&f, DEFAULT).unwrap();
        assert_eq!((g.w, g.h), (1536, 496));
        assert!(g.px.iter().all(|&v| v == 255));
        // nothing to sample
        assert!(gray_region(&FrameData { w: 0, h: 0, rgba: vec![], seq: 3 }, DEFAULT).is_none());
        assert!(gray_region(&f, Region { x0: 0.5, y0: 0.5, x1: 0.501, y1: 0.6 }).is_none());
    }

    // ------------------------------------------------------------------ the 300 ms promise, on made-up play

    /// A made-up game picture: a moving, flickering ground (driving, lights) and, while a line is up, its own pattern of
    /// white letter-like strokes in the subtitles' place — a pattern each line has alone, to find it in a saved picture.
    struct Scene {
        w: u32,
        h: u32,
    }

    fn pattern_bit(line: u32, i: u32) -> bool {
        (line.wrapping_mul(2_654_435_761).rotate_left(i % 31) ^ i.wrapping_mul(40_503)) & 1 == 1
    }

    impl Scene {
        /// The frame at `ms`, with `line` up (if any), the ground's light at `light` (0–1).
        fn frame(&self, seq: u64, ms: u64, line: Option<u32>, light: f32) -> FrameData {
            let (w, h) = (self.w as usize, self.h as usize);
            let mut rgba = vec![0u8; w * h * 4];
            let shift = (ms / 7) as usize;
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) * 4;
                    let v = ((((x + shift) / 24 + y / 24) % 2) as f32 * 60.0 + 40.0) * light;
                    rgba[i] = v as u8;
                    rgba[i + 1] = (v * 0.9) as u8;
                    rgba[i + 2] = (v * 0.8) as u8;
                    rgba[i + 3] = 255;
                }
            }
            if let Some(l) = line {
                // 40 "letters" in a row at 0.86 of the height, each 0.012 of the width; 2 rows (two speakers) for odd lines
                let rows = if l % 2 == 1 { 2 } else { 1 };
                for row in 0..rows {
                    let cy = (0.86 - row as f32 * 0.035) * h as f32;
                    let (lh, lw) = ((0.022 * h as f32) as usize, (0.012 * w as f32) as usize);
                    for k in 0..40u32 {
                        if !pattern_bit(l * 7 + row, k) {
                            continue;
                        }
                        let x0 = (0.25 * w as f32) as usize + k as usize * (lw + lw / 3);
                        for y in cy as usize - lh / 2..cy as usize + lh / 2 {
                            for x in x0..x0 + lw {
                                let i = (y * w + x) * 4;
                                rgba[i..i + 3].copy_from_slice(&[235, 235, 235]);
                            }
                        }
                    }
                }
            }
            FrameData { w: self.w, h: self.h, rgba, seq }
        }
    }

    /// Does the saved picture show `line`'s pattern? (Its letters' places white, the gaps between them not.)
    fn shows(pic: &image::GrayImage, scene: &Scene, region: Region, line: u32) -> bool {
        let (w, h) = (scene.w as f32, scene.h as f32);
        let s = if scene.h > MAX_H { MAX_H as f32 / scene.h as f32 } else { 1.0 };
        let to = |x: f32, y: f32| (((x - region.x0 * w) * s).round() as u32, ((y - region.y0 * h) * s).round() as u32);
        let rows = if line % 2 == 1 { 2 } else { 1 };
        let mut good = 0;
        let mut all = 0;
        for row in 0..rows {
            let cy = (0.86 - row as f32 * 0.035) * h;
            let lw = (0.012 * w) as usize;
            for k in 0..40u32 {
                let cx = (0.25 * w) as usize as f32 + (k as usize * (lw + lw / 3)) as f32 + lw as f32 / 2.0;
                let (px, py) = to(cx, cy);
                if px >= pic.width() || py >= pic.height() {
                    return false;
                }
                let v = pic.get_pixel(px, py).0[0];
                all += 1;
                if (v > 180) == pattern_bit(line * 7 + row, k) {
                    good += 1;
                }
            }
        }
        good == all
    }

    struct Play {
        /// (line, from ms, to ms)
        lines: Vec<(u32, u64, u64)>,
        /// frame times, ms
        frames: Vec<u64>,
    }

    /// Lines of 300 to 2000 ms with gaps of 0 to 700 ms between them (back to back too), frames every `period` ms ±
    /// `jitter`.
    fn play(seed: u64, n_lines: u32, period: u64, jitter: u64) -> Play {
        let mut r = seed;
        let mut next = move |m: u64| {
            r ^= r << 13;
            r ^= r >> 7;
            r ^= r << 17;
            r % m
        };
        let mut lines = Vec::new();
        let mut t = 500;
        for l in 1..=n_lines {
            let gap = if l % 3 == 0 { 0 } else { next(700) };
            let dur = 300 + if l % 4 == 0 { 0 } else { next(1700) };
            t += gap;
            lines.push((l, t, t + dur));
            t += dur;
        }
        let end = t + 600;
        let mut frames = Vec::new();
        let mut ft = next(period);
        while ft < end {
            frames.push(ft);
            ft += period - jitter + next(2 * jitter + 1);
        }
        Play { lines, frames }
    }

    /// Run a session over `play` on `scene` (sizes changing at the times given, the light going down and up), and say
    /// which lines are in a saved picture.
    fn run_play(name: &str, p: &Play, scenes: &[(u64, Scene)], light: impl Fn(u64) -> f32) -> (PathBuf, Vec<u32>, Vec<Value>) {
        let root = temp(name);
        let t0 = 1_800_000_000_000u64;
        let mut s = Session::start(&root, t0, plenty).unwrap();
        let region = DEFAULT;
        let mut shown_in: std::collections::HashMap<u64, u32> = Default::default();
        for (i, &ms) in p.frames.iter().enumerate() {
            let scene = &scenes.iter().rev().find(|(from, _)| ms >= *from).unwrap().1;
            let line = p.lines.iter().find(|(_, a, b)| ms >= *a && ms < *b).map(|l| l.0);
            if let Some(l) = line {
                shown_in.insert(i as u64 + 1, l);
            }
            s.frame(Arc::new(scene.frame(i as u64 + 1, ms, line, light(ms))), t0 + ms, Some(region));
        }
        let dir = s.dir().to_path_buf();
        s.end("test", t0 + p.frames.last().unwrap() + 1);
        let idx = read_index(&dir);
        let mut found = Vec::new();
        for v in idx.iter().filter(|v| v["k"] == "saved") {
            let seq = v["seq"].as_u64().unwrap();
            if let Some(&l) = shown_in.get(&seq) {
                let ms = v["t"].as_u64().unwrap() - t0;
                let scene = &scenes.iter().rev().find(|(from, _)| ms >= *from).unwrap().1;
                let pic = image::open(dir.join(v["f"].as_str().unwrap())).unwrap().to_luma8();
                assert!(shows(&pic, scene, region, l), "the saved picture of frame {seq} doesn't show line {l}");
                found.push(l);
            }
        }
        found.sort_unstable();
        found.dedup();
        (root, found, idx)
    }

    #[test]
    fn fork_every_line_up_300_ms_is_in_a_saved_picture() {
        // 1080p, frames as the capture sends them at Capture FPS 12 on a 30 fps stream (≈ 100 ms, 67–133)
        let p = play(7, 120, 100, 33);
        let (root, found, idx) = run_play("promise", &p, &[(0, Scene { w: 1920, h: 1080 })], |_| 1.0);
        let missing: Vec<_> = p.lines.iter().filter(|l| !found.contains(&l.0)).collect();
        assert!(missing.is_empty(), "lines up ≥ 300 ms not in any saved picture: {missing:?}");
        // and nothing uncovered was said: frames ≤ 150 ms apart
        assert_eq!(idx.iter().filter(|v| v["ev"] == "uncovered").count(), 0);
        let end = idx.iter().find(|v| v["ev"] == "end").unwrap();
        assert_eq!(end["dropped"], 0);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn fork_the_promise_holds_through_size_and_light_changes() {
        // the stream's size changing (720p, 1440p shrunk to 1080 lines, 1080p) and the light going down to a third and back
        let p = play(11, 150, 95, 40);
        let scenes = [(0, Scene { w: 1280, h: 720 }), (20_000, Scene { w: 2560, h: 1440 }), (45_000, Scene { w: 1920, h: 1080 })];
        let light = |ms: u64| 0.35 + 0.65 * (((ms as f32) / 9000.0).sin() * 0.5 + 0.5);
        let (root, found, idx) = run_play("sizes", &p, &scenes, light);
        let missing: Vec<_> = p.lines.iter().filter(|l| !found.contains(&l.0)).collect();
        assert!(missing.is_empty(), "lines not in any saved picture: {missing:?}");
        assert!(idx.iter().filter(|v| v["ev"] == "size").count() >= 3, "each size change in the index");
        assert_eq!(idx.iter().filter(|v| v["ev"] == "uncovered").count(), 0);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn fork_a_stretch_the_sampler_could_not_see_is_said_with_its_cause() {
        let root = temp("gaps");
        let t0 = 1_800_000_000_000u64;
        let scene = Scene { w: 1280, h: 720 };
        let mut s = Session::start(&root, t0, plenty).unwrap();
        let mut seq = 0;
        let mut at = |s: &mut Session, ms: u64, skip: u64, line: Option<u32>| {
            seq += 1 + skip;
            s.frame(Arc::new(scene.frame(seq, ms, line, 1.0)), t0 + ms, Some(DEFAULT));
        };
        for ms in (0..1000).step_by(100) {
            at(&mut s, ms, 0, Some(1));
        }
        // the queue dropped 6 frames (the sampler behind)
        at(&mut s, 1700, 6, Some(2));
        // the source sent nothing for 900 ms
        at(&mut s, 2600, 0, Some(3));
        // frames 250 ms apart (a slow source)
        for ms in [2850, 3100, 3350] {
            at(&mut s, ms, 0, Some(4 + (ms / 250) as u32));
        }
        let dir = s.dir().to_path_buf();
        s.end("test", t0 + 3400);
        let idx = read_index(&dir);
        let unc: Vec<_> = idx.iter().filter(|v| v["ev"] == "uncovered").collect();
        let has = |c: &str| unc.iter().any(|v| v["causes"].as_array().unwrap().iter().any(|x| x == c));
        assert!(has("busy") && has("source"), "{unc:?}");
        assert!(idx.iter().any(|v| v["ev"] == "dropped" && v["n"] == 6 && v["cause"] == "busy"));
        assert!(idx.iter().any(|v| v["ev"] == "gap" && v["ms"] == 900 && v["cause"] == "source"));
        // every uncovered stretch is longer than 300 ms, and the frames 250 ms apart left none
        assert!(unc.iter().all(|v| v["ms"].as_u64().unwrap() > UNCOVERED_MS));
        assert_eq!(unc.len(), 2);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn fork_the_same_picture_is_not_saved_again_and_a_still_screen_costs_little() {
        let root = temp("same");
        let t0 = 1_800_000_000_000u64;
        let scene = Scene { w: 1920, h: 1080 };
        let mut s = Session::start(&root, t0, plenty).unwrap();
        // a still picture (a menu, a paused scene) with a line up for 10 s: one picture, then "the same"
        let still = Arc::new(scene.frame(1, 0, Some(5), 1.0));
        for i in 0..100u64 {
            let f = Arc::new(FrameData { w: still.w, h: still.h, rgba: still.rgba.clone(), seq: i + 1 });
            s.frame(f, t0 + i * 100, Some(DEFAULT));
        }
        let dir = s.dir().to_path_buf();
        s.end("test", t0 + 10_000);
        let idx = read_index(&dir);
        assert_eq!(idx.iter().filter(|v| v["k"] == "saved").count(), 1);
        assert_eq!(idx.iter().filter(|v| v["k"] == "same").count(), 99);
        assert!(idx.iter().filter(|v| v["k"] == "same").all(|v| v["of"] == idx.iter().find(|v| v["k"] == "saved").unwrap()["f"]));
        assert_eq!(idx.iter().filter(|v| v["ev"] == "uncovered").count(), 0, "the same picture is kept: covered");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn fork_the_sampler_keeps_to_its_storage_limit_and_the_disks_floor() {
        let t0 = 1_800_000_000_000u64;
        let scene = Scene { w: 1280, h: 720 };
        // the folder at its limit already (another session's 2 MB, a limit of 2 MB): nothing saved, every frame said not kept
        let root = temp("cap");
        std::fs::create_dir_all(root.join("old")).unwrap();
        std::fs::write(root.join("old/big"), vec![0u8; 2 << 20]).unwrap();
        let mut s = Session::start_with(&root, t0, plenty, Some(2 << 20)).unwrap();
        for i in 0..10u64 {
            s.frame(Arc::new(scene.frame(i + 1, i * 100, Some(1), 1.0)), t0 + i * 100, Some(DEFAULT));
        }
        let dir = s.dir().to_path_buf();
        s.end("test", t0 + 1000);
        let idx = read_index(&dir);
        assert!(idx.iter().any(|v| v["ev"] == "stopped" && v["why"] == "cap"));
        assert_eq!(idx.iter().filter(|v| v["k"] == "saved").count(), 0);
        assert_eq!(idx.iter().filter(|v| v["k"] == "cap").count(), 10);
        let _ = std::fs::remove_dir_all(&root);
        // room for a few pictures (8 MB): saved until the limit, then stopped, and said so
        let root = temp("cap2");
        let mut s = Session::start_with(&root, t0, plenty, Some(8 << 20)).unwrap();
        for i in 0..400u64 {
            s.frame(Arc::new(scene.frame(i + 1, i * 200, Some(1 + i as u32), 1.0)), t0 + i * 200, Some(DEFAULT));
        }
        let dir = s.dir().to_path_buf();
        s.end("test", t0 + 80_000);
        let idx = read_index(&dir);
        let saved = idx.iter().filter(|v| v["k"] == "saved").count();
        assert!(saved > 10 && saved < 400, "{saved}");
        assert!(idx.iter().any(|v| v["ev"] == "stopped" && v["why"] == "cap"));
        assert!(folder_size(&root) < (8 << 20) + (256 << 10), "{} bytes", folder_size(&root));
        let _ = std::fs::remove_dir_all(&root);
        // little free space on the disk (1 GB, under the 2 GB floor): nothing saved
        let root = temp("floor");
        let mut s = Session::start(&root, t0, little).unwrap();
        for i in 0..5u64 {
            s.frame(Arc::new(scene.frame(i + 1, i * 100, Some(1), 1.0)), t0 + i * 100, Some(DEFAULT));
        }
        let dir = s.dir().to_path_buf();
        s.end("test", t0 + 500);
        let idx = read_index(&dir);
        assert!(idx.iter().any(|v| v["ev"] == "stopped" && v["why"] == "floor"));
        assert_eq!(idx.iter().filter(|v| v["k"] == "floor").count(), 5);
        let _ = std::fs::remove_dir_all(&root);
        // free space unknown (not Windows): the storage limit alone
        let root = temp("nofree");
        let mut s = Session::start(&root, t0, no_free).unwrap();
        s.frame(Arc::new(scene.frame(1, 0, Some(1), 1.0)), t0, Some(DEFAULT));
        let dir = s.dir().to_path_buf();
        s.end("test", t0 + 100);
        assert_eq!(read_index(&dir).iter().filter(|v| v["k"] == "saved").count(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The sampler as the app runs it — its own thread at the lowest priority, frames handed over at the capture's pace
    /// (≈ 100 ms, 67–133) from another thread through `offer` — with the machine's cores kept busy by other threads at
    /// normal priority: none, all but one, all of them. Every line up 300 ms must be in a saved picture or inside a
    /// stretch the index says it couldn't see (with its cause); with a core to spare, every one in a saved picture.
    /// What `offer` costs the capture's thread, and the sampler's own time, measured. With `VIT_SAMPLER_BASELINE` set,
    /// the loads are run again with the 2 frames' queue the keeper replaced (the newest dropped when full), to compare —
    /// nothing asked of those; with `VIT_SAMPLER_LOADS`, some of the loads only. (Run by hand and in CI's measuring step: `cargo test --release fork_sampler_in_real_time
    /// -- --ignored --nocapture`.)
    #[test]
    #[ignore]
    fn fork_sampler_in_real_time_under_cpu_pressure() {
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2);
        let compare = std::env::var_os("VIT_SAMPLER_BASELINE").is_some();
        let mut report = Vec::new();
        let mut runs = Vec::new();
        // (`VIT_SAMPLER_LOADS`: some of the loads only, by name, `,` between them)
        let only = std::env::var("VIT_SAMPLER_LOADS").ok();
        for (name, busy) in [("none", 0), ("all_but_one", cores.saturating_sub(1)), ("all", cores)] {
            if only.as_ref().is_some_and(|o| !o.split(',').any(|n| n.trim() == name)) {
                continue;
            }
            runs.push((name, busy, false));
            if compare && busy > 0 {
                runs.push((name, busy, true));
            }
        }
        for (name, busy, baseline) in runs {
            NEWEST_DROPPED.store(baseline, Ordering::Relaxed);
            let name = if baseline { format!("{name} (newest dropped)") } else { name.to_string() };
            let root = temp(&format!("rt-{busy}-{baseline}"));
            let p = play(23 + busy as u64, 60, 100, 33);
            let scene = Scene { w: 1920, h: 1080 };
            // (the ground's frames made beforehand, a few of them in turn: making them must not be what's measured)
            let grounds: Vec<FrameData> = (0..6u64).map(|k| scene.frame(0, k * 100, None, 1.0)).collect();
            let lines: Vec<(u32, u64, u64)> = p.lines.clone();
            // (each line's letters: the bytes they cover)
            let letters: std::collections::HashMap<u32, Vec<usize>> =
                lines.iter().map(|&(l, _, _)| (l, scene.frame(0, 0, Some(l), 1.0).rgba.iter().enumerate().filter(|(_, v)| **v == 235).map(|(i, _)| i).collect())).collect();
            let stop = Arc::new(AtomicBool::new(false));
            let spinners: Vec<_> = (0..busy)
                .map(|_| {
                    let stop = stop.clone();
                    std::thread::spawn(move || {
                        let mut x = 1u64;
                        while !stop.load(Ordering::Relaxed) {
                            for _ in 0..10_000 {
                                x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                            }
                            std::hint::black_box(x);
                        }
                    })
                })
                .collect();
            configure(Some(root.clone()), CAP_MB.2);
            let start = Instant::now();
            let t0 = linelog::unix_ms();
            let mut offer_ns: Vec<u64> = Vec::new();
            // (the same, in this thread's CPU time: its own work, without the time other threads had the core)
            let mut offer_cpu_ns: Vec<u64> = Vec::new();
            let mut shown_in: std::collections::HashMap<u64, u32> = Default::default();
            // (when each line's frames were handed over, Unix ms from t0)
            let mut handed: std::collections::HashMap<u32, Vec<u64>> = Default::default();
            for (i, &ms) in p.frames.iter().enumerate() {
                if let Some(wait) = Duration::from_millis(ms).checked_sub(start.elapsed()) {
                    std::thread::sleep(wait);
                }
                let line = lines.iter().find(|(_, a, b)| ms >= *a && ms < *b).map(|l| l.0);
                let seq = 1_000_000 + i as u64;
                if let Some(l) = line {
                    shown_in.insert(seq, l);
                }
                let mut f = FrameData { w: scene.w, h: scene.h, rgba: grounds[i % grounds.len()].rgba.clone(), seq };
                if let Some(l) = line {
                    for &k in &letters[&l] {
                        f.rgba[k] = 235;
                    }
                }
                let f = Arc::new(f);
                if let Some(l) = line {
                    handed.entry(l).or_default().push(linelog::unix_ms() - t0);
                }
                let (t, c) = (Instant::now(), thread_cpu_ns());
                offer(&f);
                offer_ns.push(t.elapsed().as_nanos() as u64);
                if let (Some(c0), Some(c1)) = (c, thread_cpu_ns()) {
                    offer_cpu_ns.push(c1.saturating_sub(c0));
                }
            }
            std::thread::sleep(Duration::from_millis(400));
            configure(None, CAP_MB.2);
            std::thread::sleep(Duration::from_millis(700));
            stop.store(true, Ordering::Relaxed);
            for s in spinners {
                let _ = s.join();
            }
            // the session's index once it has ended — every frame offered to it taken first — which lines are in a saved
            // picture, which inside a stretch said to be uncovered
            let dir = std::fs::read_dir(&root).unwrap().flatten().map(|e| e.path()).find(|p| p.is_dir()).unwrap();
            let waited = Instant::now();
            let mut idx = read_index(&dir);
            while !idx.iter().any(|v| v["ev"] == "end") && waited.elapsed() < Duration::from_secs(30) {
                std::thread::sleep(Duration::from_millis(100));
                idx = read_index(&dir);
            }
            assert!(idx.iter().any(|v| v["ev"] == "end"), "{name}: the session didn't end within 30 s of being switched off");
            let ended_ms = waited.elapsed().as_millis() as u64 + 700;
            let mut found = std::collections::BTreeSet::new();
            for v in idx.iter().filter(|v| v["k"] == "saved") {
                if let Some(&l) = shown_in.get(&v["seq"].as_u64().unwrap()) {
                    let pic = image::open(dir.join(v["f"].as_str().unwrap())).unwrap().to_luma8();
                    assert!(shows(&pic, &scene, DEFAULT, l), "{name}: the saved picture of {} doesn't show line {l}", v["seq"]);
                    found.insert(l);
                }
            }
            let unc: Vec<(u64, u64)> = idx.iter().filter(|v| v["ev"] == "uncovered").map(|v| (v["t0"].as_u64().unwrap() - t0, v["t1"].as_u64().unwrap() - t0)).collect();
            let mut missed_said = 0;
            let mut missed_unsaid = Vec::new();
            for &(l, a, b) in &lines {
                if found.contains(&l) {
                    continue;
                }
                // (all the line's frames handed over between two pictures kept further apart than 300 ms: a stretch said
                // not covered; a line with no frame handed over at all — the "capture" late — by its own times)
                let (first, last) = handed.get(&l).map_or((a, b), |v| (v[0], *v.last().unwrap()));
                if unc.iter().any(|&(u0, u1)| u0 < first + 1 && last < u1 + 1) {
                    missed_said += 1;
                } else {
                    missed_unsaid.push((l, a, b, first, last));
                }
            }
            let end = idx.iter().find(|v| v["ev"] == "end").cloned().unwrap_or(Value::Null);
            offer_ns.sort_unstable();
            offer_cpu_ns.sort_unstable();
            let pct = |q: f64| offer_ns[((offer_ns.len() - 1) as f64 * q) as usize];
            let cpu = |q: f64| (!offer_cpu_ns.is_empty()).then(|| offer_cpu_ns[((offer_cpu_ns.len() - 1) as f64 * q) as usize]);
            let line = json!({
                "load": name, "busy_threads": busy, "cores": cores, "lines": lines.len(), "in_a_picture": found.len(), "missed_said": missed_said,
                "missed_unsaid": missed_unsaid.len(), "dropped": end["dropped"], "uncovered": end["uncovered"], "uncovered_ms": end["uncovered_ms"],
                "proc_ms_avg": end["proc_ms_avg"], "proc_ms_max": end["proc_ms_max"], "saved": end["saved"], "frames": end["frames"],
                "thinned": end["thinned"], "unhanded": end["unhanded"], "lag_ms_avg": end["lag_ms_avg"], "lag_ms_max": end["lag_ms_max"],
                "encode_ms_max": end["encode_ms_max"], "write_ms_max": end["write_ms_max"],
                "offer_ns_p50": pct(0.5), "offer_ns_p99": pct(0.99), "offer_ns_max": offer_ns.last(),
                "offer_cpu_ns_p50": cpu(0.5), "offer_cpu_ns_p99": cpu(0.99), "offer_cpu_ns_max": cpu(1.0),
                "queue_max": end["queue_max"], "keep": if baseline { 2 } else { keep_for(scene.w as usize * scene.h as usize * 4) },
                "policy": if baseline { "newest_dropped" } else { "keeper" }, "ended_ms_after_off": ended_ms,
                "last_frame_ms": end["last_frame"].as_u64().map(|l| l.saturating_sub(t0)), "last_offered_ms": p.frames.last(),
            });
            println!("{line}");
            // (what happened around any stretch not covered, to tell why: the sampler behind — frames taken up late, `lag_ms`
            // — or slow to save — `encode_ms_max`, `write_ms_max` — and the seconds it happened in; at most 40 lines)
            let late = |v: &Value| v["lag_ms_max"].as_u64().is_some_and(|l| l > UNCOVERED_MS) || v["thinned"].as_u64().is_some_and(|n| n > 0) || v["unhanded"].as_u64().is_some_and(|n| n > 0);
            for v in idx.iter().filter(|v| v["ev"] == "uncovered" || v["ev"] == "dropped" || (v["ev"] == "stats" && late(v))).take(40) {
                println!("  {name}: {v}");
            }
            report.push(line);
            let _ = std::fs::remove_dir_all(&root);
            if baseline {
                continue;
            }
            assert!(missed_unsaid.is_empty(), "{name}: lines missed with nothing said: {missed_unsaid:?}");
            if busy < cores {
                assert_eq!(found.len(), lines.len(), "{name}: a core to spare, every line in a saved picture");
            }
        }
        NEWEST_DROPPED.store(false, Ordering::Relaxed);
        if let Ok(out) = std::env::var("VIT_SAMPLER_REPORT") {
            let _ = std::fs::write(out, serde_json::to_string_pretty(&report).unwrap());
        }
    }

    /// This thread's CPU time in ns (Linux; None elsewhere: Windows counts it by the clock's tick, too coarse here).
    fn thread_cpu_ns() -> Option<u64> {
        #[cfg(target_os = "linux")]
        unsafe {
            #[repr(C)]
            struct Ts {
                s: i64,
                ns: i64,
            }
            unsafe extern "C" {
                fn clock_gettime(clock: i32, ts: *mut Ts) -> i32;
            }
            let mut ts = Ts { s: 0, ns: 0 };
            // (CLOCK_THREAD_CPUTIME_ID)
            if clock_gettime(3, &mut ts) == 0 {
                return Some(ts.s as u64 * 1_000_000_000 + ts.ns as u64);
            }
        }
        None
    }

    /// The sampler over frames the app saved (debug frames, `frame_<Unix ms>_<seq>.png`, in a folder and the folders in
    /// it), in their order and at their times, with the dialogue region of GTA VI's default layout: what it would have
    /// kept of them, a session for the reference (fork_dialogue.rs) to read. Measuring only, by hand:
    /// `VIT_SAMPLER_FRAMES=<folder> VIT_SAMPLER_OUT=<folder> cargo test --release fork_sampler_over_saved_frames -- --ignored`.
    /// (The frames stay where they are: a player's own, never in the repository. They're numbered here one after the
    /// other — the app saves some of the frames it reads, not each one published — so a time between two of them shows
    /// as a gap in the source, which it is: no frame given then.)
    #[test]
    #[ignore]
    fn fork_sampler_over_saved_frames() {
        let (Ok(frames), Ok(out)) = (std::env::var("VIT_SAMPLER_FRAMES"), std::env::var("VIT_SAMPLER_OUT")) else {
            eprintln!("VIT_SAMPLER_FRAMES and VIT_SAMPLER_OUT not set: nothing done");
            return;
        };
        let mut found: Vec<(u64, PathBuf)> = Vec::new();
        let mut folders = vec![PathBuf::from(frames)];
        while let Some(d) = folders.pop() {
            for p in std::fs::read_dir(&d).unwrap().flatten().map(|e| e.path()) {
                if p.is_dir() {
                    folders.push(p);
                    continue;
                }
                let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string();
                if let Some(t) = name.strip_prefix("frame_").and_then(|r| r.split('_').next()).and_then(|t| t.parse::<u64>().ok()) {
                    found.push((t, p));
                }
            }
        }
        found.sort();
        found.dedup_by_key(|f| f.0);
        assert!(!found.is_empty(), "no frame_<ms>_<seq> pictures");
        let mut c = Config::default();
        c.profile = "gta6".into();
        c.normalize();
        let region = region_of(&c);
        let mut s = Session::start_with(Path::new(&out), found[0].0, plenty, None).unwrap();
        let dir = s.dir().to_path_buf();
        // (beside it: the sampled signature the sampler compares frames by, against every pixel's — the difference each
        // makes between one frame and the next, whether they call them the same, and what each takes)
        let (mut agree, mut differ, mut worst, mut pairs) = (0u32, Vec::new(), 0.0f32, Vec::new());
        let (mut fast_ms, mut full_ms) = (0.0f64, 0.0f64);
        let mut prev: Option<(Vec<f32>, Vec<f32>, (usize, usize))> = None;
        for (i, (t, p)) in found.iter().enumerate() {
            let img = image::open(p).unwrap().to_rgba8();
            let (w, h) = img.dimensions();
            let frame = Arc::new(FrameData { w, h, rgba: img.into_raw(), seq: i as u64 + 1 });
            let place = place_of(&frame, region).unwrap();
            let c = Instant::now();
            let fast = frame_signature(&frame, &place);
            fast_ms += c.elapsed().as_secs_f64() * 1000.0;
            let c = Instant::now();
            let full = signature(&gray_region(&frame, region).unwrap());
            full_ms += c.elapsed().as_secs_f64() * 1000.0;
            if let Some((pf, pq, size)) = &prev {
                if *size == (place.ow, place.oh) {
                    let (a, b) = (max_diff(pf, &full), max_diff(pq, &fast));
                    pairs.push((a, b));
                    worst = worst.max((a - b).abs());
                    if (a < EVERY_PIXEL_LEVEL) == (b < SAME_LEVEL) {
                        agree += 1;
                    } else {
                        differ.push((*t, a, b));
                    }
                }
            }
            prev = Some((full, fast, (place.ow, place.oh)));
            s.frame(frame, *t, Some(region));
        }
        s.end("off", found.last().unwrap().0 + 1);
        let near = pairs.iter().filter(|(a, _)| (EVERY_PIXEL_LEVEL / 2.0..EVERY_PIXEL_LEVEL * 2.0).contains(a)).count();
        // (at other levels for the sampled one: pairs every pixel calls changed and it would call the same — a save lost —
        // and the other way round — a save more)
        let levels: Vec<Value> = [2.0f32, 2.5, 3.0, 3.5, 4.0]
            .iter()
            .map(|&l| {
                let lost = pairs.iter().filter(|(a, b)| *a >= EVERY_PIXEL_LEVEL && *b < l).count();
                let more = pairs.iter().filter(|(a, b)| *a < EVERY_PIXEL_LEVEL && *b >= l).count();
                json!({ "level": l, "saves_lost": lost, "saves_more": more })
            })
            .collect();
        println!("{}", json!({ "sampled_at_other_levels": levels, "every_pixel_changed": pairs.iter().filter(|(a, _)| *a >= EVERY_PIXEL_LEVEL).count() }));
        let n = found.len() as f64;
        println!(
            "{}",
            json!({
                "frames": found.len(), "pairs": pairs.len(), "same_decision": agree, "different_decision": differ,
                "near_the_level": near, "largest_gap_between_the_two": (worst * 100.0).round() / 100.0,
                "sampled_ms_avg": (fast_ms / n * 1000.0).round() / 1000.0, "every_pixel_ms_avg": (full_ms / n * 1000.0).round() / 1000.0,
            })
        );
        eprintln!("{} frames → {}", found.len(), dir.display());
    }

    /// The sampler held up (as on CI's Windows machine, all_but_one: 1.2 s, its cores taken by threads of a higher
    /// priority, 10 frames dropped and a line lost with the 2 frames that waited then): the frames that wait now are
    /// spread over that time, within the keeper's limit, every frame let go counted, and the one waiting when it was held
    /// up kept. The longest stretch between two frames the sampler then gets, against the newest dropped (2 waiting):
    /// held up 0.6 s, none longer than the frames' own (113 ms; 544); 1.2 s, 226 ms (1155) — under 300, every line up
    /// 300 ms seen; 1.8 s, 385 (1766); 4 s, 883 (3984) — those said uncovered, "busy".
    #[test]
    fn fork_a_held_up_sampler_gets_frames_spread_over_the_time_it_was_held_up() {
        let f = Arc::new(FrameData { w: 1920, h: 1080, rgba: vec![0; 1920 * 1080 * 4], seq: 0 });
        let keep = keep_for(f.rgba.len());
        assert_eq!(keep, 8);
        // frames 67–133 ms apart, as the capture's (12 a second asked, 10 got)
        let ts: Vec<u64> = (0..60u64).map(|i| i * 100 + (i * 7919 % 67)).collect();
        let own = ts.windows(2).map(|w| w[1] - w[0]).max().unwrap();
        for (stall, most) in [((1000, 1600), own), ((1000, 2200), 250), ((1000, 2800), 400), ((300, 4300), 900)] {
            let k = Keeper::new();
            let mut got = Vec::new();
            for &t in &ts {
                // (the sampler free: it takes all that waits before the next frame comes)
                if !(stall.0..stall.1).contains(&t) {
                    while let Some(it) = k.take() {
                        got.push(it.t);
                    }
                }
                assert!(k.put(Item { f: f.clone(), t, region: 0, of: 0 }, keep));
                assert!(k.now.load(Ordering::Relaxed) as usize <= keep);
            }
            while let Some(it) = k.take() {
                got.push(it.t);
            }
            let (q, thinned, unhanded) = k.readings();
            assert!(q as usize <= keep && thinned as usize == ts.len() - got.len() && unhanded == 0, "{q} {thinned} {unhanded}");
            assert!(got.windows(2).all(|w| w[0] < w[1]), "in order");
            // (the frame waiting when the sampler was held up is kept: where the stretch starts)
            let first = *ts.iter().rev().find(|&&t| t < stall.0).unwrap();
            assert!(got.contains(&first));
            let gap = got.windows(2).map(|w| w[1] - w[0]).max().unwrap();
            eprintln!("held up {stall:?}: the longest stretch between frames taken {gap} ms");
            assert!(gap <= most, "held up {stall:?}: a stretch of {gap} ms between frames taken");
            // (the newest dropped instead, as the 2 frames' queue did: the stall's time all but lost)
            let mut q = Vec::new();
            let mut got_old = Vec::new();
            for &t in &ts {
                if !(stall.0..stall.1).contains(&t) {
                    got_old.append(&mut q);
                }
                if q.len() < 2 {
                    q.push(t);
                }
            }
            got_old.append(&mut q);
            let old = got_old.windows(2).map(|w| w[1] - w[0]).max().unwrap();
            eprintln!("  the newest dropped instead: {old} ms");
            assert!(gap * 4 < old, "{gap} against {old}");
        }
        // the limit whatever the frame's size: 64 MB at the most, 2 at the least
        for (w, h, n) in [(1920, 1080, 8), (1790, 1024, 8), (2564, 1580, 4), (3840, 2160, 2), (640, 360, 8)] {
            let b = w * h * 4;
            assert_eq!(keep_for(b), n, "{w}×{h}");
            assert!(n == KEEP.0 || n * b <= HELD);
        }
    }

    /// The hook never waits for the keeper: taken by the sampler that very moment, the frame isn't put in, and that is
    /// counted (the sampler then sees its number missing, as any frame let go).
    #[test]
    fn fork_the_hook_never_waits_for_the_keeper() {
        let k = Keeper::new();
        let f = Arc::new(FrameData { w: 64, h: 36, rgba: vec![0; 64 * 36 * 4], seq: 1 });
        let held = k.q.lock().unwrap();
        assert!(!k.put(Item { f: f.clone(), t: 1, region: 0, of: 0 }, 8));
        drop(held);
        assert!(k.put(Item { f: f.clone(), t: 2, region: 0, of: 0 }, 8));
        assert_eq!(k.readings(), (1, 0, 1));
        assert_eq!(k.take().map(|it| it.t), Some(2));
        // (and what waits is freed when taken or let go: nothing kept beyond)
        assert_eq!(Arc::strong_count(&f), 1);
    }

    #[test]
    fn fork_off_the_hook_does_nothing_and_costs_nothing() {
        // off (nothing configured in the tests): nothing queued, and the hook is an atomic load
        assert!(!ON.load(Ordering::Relaxed));
        let f = Arc::new(FrameData { w: 1920, h: 1080, rgba: vec![0; 1920 * 1080 * 4], seq: 1 });
        let was = Arc::strong_count(&f);
        let t = Instant::now();
        for _ in 0..1_000_000 {
            offer(std::hint::black_box(&f));
        }
        let per = t.elapsed().as_nanos() as f64 / 1e6;
        assert_eq!(Arc::strong_count(&f), was, "nothing kept");
        // (an atomic load: a few ns; a loose bound for a busy test machine)
        assert!(per < 200.0, "{per} ns a frame off");
    }
}
