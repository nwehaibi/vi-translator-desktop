//! fork: the Xbox window's game picture at exactly 1920 × 1080 (see FORK.md, "صورة 1920 × 1080").
//!
//! The app's own window with Microsoft's player (xbox.rs) is read by the window capture, and Windows
//! Graphics Capture gives the whole window, its title bar and frame too: the capture library takes the
//! title bar off at 100% only (on a screen scaled further it reckons the inner area's height, in real
//! pixels already, scaled again, finds no title bar and leaves it on). The part of the window chosen in
//! Source is kept as fractions of that frame: any change of the window's size moves it off the picture.
//!
//! With the switch on (fork-settings.json, off by default), while the source is that window:
//! - the window's inner area (the page, without the title bar and the frame) is kept at 1920 × 1080 real
//!   pixels: the player draws the stream at that size — nothing is scaled by this app;
//! - the frame read is cut to that inner area where Windows says it is in the frame (its frame's bounds
//!   and its inner area: not where the picture looks to be, so any scene, paused or dark), through the
//!   app's own crop (Shared::source_crop), the moment the frame changes size;
//! - checked, and told apart: the stream's own size and where the page draws it (its video element, read
//!   by a script that changes nothing), the frame the reading gets after the cut, and the moving picture
//!   reaching that frame's edges (the app's own picture finder, picture_find.rs): the picture whole, no
//!   black edges, nothing cut off — or, what couldn't be checked, said so;
//! - kept and restored by itself: when the window opens (each start of the app), after a change of the
//!   screen's scale or of the window's size — once the change has stopped, never while the window is
//!   dragged, nor while it's minimised, maximised or full screen, and no more than three tries for a size
//!   Windows keeps. Every change of the size and of the cut is counted, shown and logged.
//! Off: the app's own way — the part of the window chosen in Source (never written here: kept as it was),
//! and the window's size from before this copy changed it (in this run) back.
//!
//! The reading, the translating, the memory and the timing are not touched; nor the app's own Xbox player
//! (xbox_native.rs, another source) nor the game's pages.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use vi_translator_core::config::Config;
use vi_translator_core::fork::{linelog, settings};

use crate::capture::{FrameData, Shared};

/// The game picture's size: the Xbox stream's own (1080p), one pixel of the frame read for each of its.
pub const TARGET: (u32, u32) = (1920, 1080);
/// The moving picture may stop this far from an edge of the frame read: the picture finder's blocks.
const EDGE_SLACK: u32 = 8;
/// The page's picture may be off by this much, in real pixels (a screen scaled 175% has fractions).
const PAGE_SLACK: f64 = 1.0;
/// A size change must have stopped this long before the window is set back (a drag let go, Windows done).
const SETTLE: Duration = Duration::from_millis(1200);
/// Tries for one size Windows keeps (a screen too small for the window) before giving up on it.
const TRIES: u32 = 3;
/// How often the page is asked where it draws the stream, while it matters.
const PAGE_EVERY: Duration = Duration::from_secs(5);
/// How often the moving picture is checked again, while that check hasn't come out whole yet.
const IMAGE_EVERY: Duration = Duration::from_secs(60);

/// Can this build keep the picture? (Windows: its capture and its windows' measures.)
pub const fn available() -> bool {
    cfg!(windows)
}

// ------------------------------------------------------------------------------------- where the picture is

/// A rectangle (x, y, width, height) in screen pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// How a frame of the window was taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FrameKind {
    /// Windows Graphics Capture: the window with its frame (and its title bar, but at 100%)
    Window,
    /// the compatibility capture (GDI): the inner area alone
    Inner,
}

/// The window's inner area in a frame of it (the frame's pixels), and how many of its rows the frame hasn't.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Placed {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub missing: u32,
    pub kind: FrameKind,
}

impl Placed {
    /// The crop (x, y, w, h fractions) for a frame of `raw` size, None for the whole frame. Exact: the
    /// capture's `crop_px` gives these very pixels back (see the tests).
    pub fn crop(&self, raw: (u32, u32)) -> Option<[f64; 4]> {
        if (self.x, self.y, self.w, self.h) == (0, 0, raw.0, raw.1) {
            return None;
        }
        let (rw, rh) = (f64::from(raw.0), f64::from(raw.1));
        Some([f64::from(self.x) / rw, f64::from(self.y) / rh, f64::from(self.w) / rw, f64::from(self.h) / rh])
    }
}

/// Where the window's inner area `client` is in a frame of `raw` size taken of the window, its visible
/// frame being `bounds` on screen (DWM's extended frame bounds: what Graphics Capture takes).
pub fn place(raw: (u32, u32), bounds: Rect, client: Rect) -> Result<Placed, &'static str> {
    let (rw, rh) = (i64::from(raw.0), i64::from(raw.1));
    if rw <= 0 || rh <= 0 || client.w <= 0 || client.h <= 0 {
        return Err("empty");
    }
    // the compatibility capture: the inner area itself
    if (rw, rh) == (i64::from(client.w), i64::from(client.h)) {
        return Ok(Placed { x: 0, y: 0, w: raw.0, h: raw.1, missing: 0, kind: FrameKind::Inner });
    }
    // Graphics Capture: the window's visible frame, less the rows the capture library took off its top
    // (its title bar at 100%; none on a screen scaled further)
    if rw != i64::from(bounds.w) || rh > i64::from(bounds.h) {
        return Err("frame_not_window");
    }
    let taken_off = i64::from(bounds.h) - rh;
    let x0 = i64::from(client.x) - i64::from(bounds.x);
    let y0 = i64::from(client.y) - i64::from(bounds.y) - taken_off;
    if x0 < 0 || x0 + i64::from(client.w) > rw {
        return Err("inner_outside");
    }
    // (rows of the inner area above the frame's top — taken off with the title bar — or below its bottom)
    let (top, bottom) = (y0.max(0), (y0 + i64::from(client.h)).min(rh));
    if bottom <= top {
        return Err("inner_outside");
    }
    let h = bottom - top;
    Ok(Placed { x: x0 as u32, y: top as u32, w: client.w as u32, h: h as u32, missing: (i64::from(client.h) - h) as u32, kind: FrameKind::Window })
}

// ------------------------------------------------------------------------------------- keeping the size

/// The Xbox window as the keeper sees it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct WinState {
    /// its inner area, real pixels
    pub inner: (u32, u32),
    pub visible: bool,
    pub minimized: bool,
    pub maximized: bool,
    pub fullscreen: bool,
    /// being dragged or sized by the player now (Windows' move/size loop)
    pub moving: bool,
}

/// What the keeper does about the window's size now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Wait(Hold),
    Resize,
    GiveUp,
}

/// Why the keeper leaves the window as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Hold {
    /// at 1920 × 1080
    Kept,
    Hidden,
    Minimized,
    Maximized,
    Fullscreen,
    /// dragged or sized by the player
    Moving,
    /// a change of its size not over yet
    Settling,
    /// Windows keeps another size (three tries): until its size changes, or the button is pressed
    GaveUp,
}

/// Keeps the window's inner area at TARGET: sets it back once a change has stopped (SETTLE), no more than
/// TRIES times for a size Windows keeps; never while it's dragged, hidden, minimised, maximised or full screen.
#[derive(Clone, Copy, Debug, Default)]
pub struct Keeper {
    last: Option<(u32, u32)>,
    since: Option<Instant>,
    tries: u32,
    gave_up: Option<(u32, u32)>,
}

impl Keeper {
    pub const fn new() -> Self {
        Self { last: None, since: None, tries: 0, gave_up: None }
    }

    /// The button pressed: tried afresh, whatever happened before.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub fn decide(&mut self, s: &WinState, now: Instant) -> Act {
        if s.inner == TARGET {
            *self = Self { last: Some(s.inner), since: Some(now), tries: 0, gave_up: None };
            return Act::Wait(Hold::Kept);
        }
        let hold = if !s.visible {
            Some(Hold::Hidden)
        } else if s.minimized {
            Some(Hold::Minimized)
        } else if s.maximized {
            Some(Hold::Maximized)
        } else if s.fullscreen {
            Some(Hold::Fullscreen)
        } else {
            None
        };
        if let Some(h) = hold {
            // (out of that, its size counts as a new one)
            self.last = None;
            return Act::Wait(h);
        }
        if s.moving || self.last != Some(s.inner) {
            if self.gave_up.is_some_and(|g| g != s.inner) {
                self.tries = 0;
                self.gave_up = None;
            }
            self.last = Some(s.inner);
            self.since = Some(now);
            return Act::Wait(if s.moving { Hold::Moving } else { Hold::Settling });
        }
        if self.since.is_some_and(|t| now.duration_since(t) < SETTLE) {
            return Act::Wait(Hold::Settling);
        }
        if self.gave_up == Some(s.inner) {
            return Act::Wait(Hold::GaveUp);
        }
        if self.tries >= TRIES {
            self.gave_up = Some(s.inner);
            return Act::GiveUp;
        }
        self.tries += 1;
        self.since = Some(now);
        Act::Resize
    }
}

// ------------------------------------------------------------------------------------- the page's own word

/// What the Xbox page says of its video (`PAGE_SCRIPT`: read only).
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct PageInfo {
    pub dpr: f64,
    pub iw: f64,
    pub ih: f64,
    /// videos playing in it
    #[serde(default)]
    pub n: u32,
    pub video: Option<PageVideo>,
}

/// The biggest video playing in the page: its own size, its box (CSS pixels, in the view) and its fit.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct PageVideo {
    pub vw: f64,
    pub vh: f64,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    #[serde(default)]
    pub fit: String,
    #[serde(default)]
    pub pos: String,
    #[serde(default)]
    pub hidden: bool,
}

/// Run in the page (WebView2's ExecuteScript): where the stream's video is drawn, and its own size.
/// It reads only; the page's frames of its own origin too.
#[cfg_attr(not(windows), allow(dead_code))]
pub const PAGE_SCRIPT: &str = r#"(() => {
  const docs = [[document, 0, 0]];
  for (const f of document.querySelectorAll("iframe")) {
    try { const d = f.contentDocument; if (d) { const r = f.getBoundingClientRect(); docs.push([d, r.left + f.clientLeft, r.top + f.clientTop]); } } catch (e) {}
  }
  let best = null, n = 0;
  for (const [d, ox, oy] of docs) {
    for (const v of d.querySelectorAll("video")) {
      if (!(v.videoWidth > 0 && v.videoHeight > 0)) continue;
      n++;
      const r = v.getBoundingClientRect();
      if (!(r.width > 0 && r.height > 0)) continue;
      const cs = (v.ownerDocument.defaultView || window).getComputedStyle(v);
      const c = { vw: v.videoWidth, vh: v.videoHeight, x: r.left + ox, y: r.top + oy, w: r.width, h: r.height, fit: cs.objectFit, pos: cs.objectPosition,
        hidden: cs.visibility === "hidden" || cs.display === "none" || Number(cs.opacity) === 0 };
      if (!best || c.w * c.h > best.w * best.h) best = c;
    }
  }
  return { dpr: window.devicePixelRatio, iw: window.innerWidth, ih: window.innerHeight, n, video: best };
})()"#;

/// What the page's picture comes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PageVerdict {
    /// the whole picture, filling the view
    Fills,
    /// black edges round it
    Bars,
    /// part of it outside the view (or its box)
    Cut,
    /// drawn at another shape than the stream's
    Stretched,
    /// no video playing in the page (not streaming yet)
    NoVideo,
    /// the page couldn't be asked
    Unreadable,
}

/// Where the page draws the stream, in real pixels of its view (the window's inner area).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PageCheck {
    /// the stream's own size (its video's), None without a video playing
    pub stream: Option<(u32, u32)>,
    /// the view, real pixels
    pub view: (u32, u32),
    /// the stream's picture as drawn there (x, y, w, h)
    pub drawn: Option<[f64; 4]>,
    /// how much bigger than the stream's own pixels it's drawn (1: one for one)
    pub scale: Option<f64>,
    /// black edges round it in the view (left, top, right, bottom)
    pub bars: [f64; 4],
    /// its parts not shown: outside the view or its box (left, top, right, bottom)
    pub cut: [f64; 4],
    pub videos: u32,
    pub verdict: PageVerdict,
}

impl PageCheck {
    fn unreadable() -> Self {
        Self { stream: None, view: (0, 0), drawn: None, scale: None, bars: [0.0; 4], cut: [0.0; 4], videos: 0, verdict: PageVerdict::Unreadable }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pos {
    Frac(f64),
    Px(f64),
}

/// `object-position` as the page computes it ("50% 50%", "0px 0px"): left and top.
fn object_position(s: &str) -> (Pos, Pos) {
    let one = |t: &str| {
        if let Some(p) = t.strip_suffix('%') {
            p.parse::<f64>().ok().map(|v| Pos::Frac(v / 100.0))
        } else if let Some(p) = t.strip_suffix("px") {
            p.parse::<f64>().ok().map(Pos::Px)
        } else {
            None
        }
    };
    let mut it = s.split_whitespace().map(one);
    (it.next().flatten().unwrap_or(Pos::Frac(0.5)), it.next().flatten().unwrap_or(Pos::Frac(0.5)))
}

/// The page's picture, from what the page says: the stream's size, where it's drawn, and what of the view
/// it fills (CSS's object-fit and object-position, as a browser places a video in its box).
pub fn page_check(p: &PageInfo) -> PageCheck {
    let dpr = if p.dpr > 0.0 { p.dpr } else { 1.0 };
    let view = ((p.iw * dpr).round().max(0.0) as u32, (p.ih * dpr).round().max(0.0) as u32);
    let mut out = PageCheck { stream: None, view, drawn: None, scale: None, bars: [0.0; 4], cut: [0.0; 4], videos: p.n, verdict: PageVerdict::NoVideo };
    let Some(v) = p.video.as_ref().filter(|v| v.vw > 0.0 && v.vh > 0.0 && v.w > 0.0 && v.h > 0.0 && !v.hidden) else {
        return out;
    };
    out.stream = Some((v.vw.round() as u32, v.vh.round() as u32));
    // the picture in its box (CSS pixels)
    let contain = (v.w / v.vw).min(v.h / v.vh);
    let (cw, ch) = match v.fit.as_str() {
        "contain" => (v.vw * contain, v.vh * contain),
        "cover" => {
            let s = (v.w / v.vw).max(v.h / v.vh);
            (v.vw * s, v.vh * s)
        }
        "none" => (v.vw, v.vh),
        "scale-down" => {
            let s = contain.min(1.0);
            (v.vw * s, v.vh * s)
        }
        // fill: the box itself
        _ => (v.w, v.h),
    };
    let (px, py) = object_position(&v.pos);
    let at = |free: f64, p: Pos| match p {
        Pos::Frac(k) => free * k,
        Pos::Px(x) => x,
    };
    let (cx, cy) = (v.x + at(v.w - cw, px), v.y + at(v.h - ch, py));
    // in real pixels
    let (dx, dy, dw, dh) = (cx * dpr, cy * dpr, cw * dpr, ch * dpr);
    out.drawn = Some([dx, dy, dw, dh]);
    out.scale = Some(dw / v.vw);
    // what of it is shown: inside its box and the view
    let (bx0, by0, bx1, by1) = (v.x * dpr, v.y * dpr, (v.x + v.w) * dpr, (v.y + v.h) * dpr);
    let (vx1, vy1) = (f64::from(view.0), f64::from(view.1));
    let (sx0, sy0) = (dx.max(bx0).max(0.0), dy.max(by0).max(0.0));
    let (sx1, sy1) = ((dx + dw).min(bx1).min(vx1), (dy + dh).min(by1).min(vy1));
    out.cut = [(sx0 - dx).max(0.0), (sy0 - dy).max(0.0), (dx + dw - sx1).max(0.0), (dy + dh - sy1).max(0.0)];
    out.bars = [sx0, sy0, (vx1 - sx1).max(0.0), (vy1 - sy1).max(0.0)];
    let stretched = !matches!(v.fit.as_str(), "contain" | "cover" | "none" | "scale-down") && ((v.w / v.h) / (v.vw / v.vh) - 1.0).abs() > 0.005;
    out.verdict = if out.cut.iter().any(|c| *c > PAGE_SLACK) {
        PageVerdict::Cut
    } else if stretched {
        PageVerdict::Stretched
    } else if out.bars.iter().any(|b| *b > PAGE_SLACK) {
        PageVerdict::Bars
    } else {
        PageVerdict::Fills
    };
    out
}

// ------------------------------------------------------------------------------------- the picture's own word

/// What the moving picture in the frames read comes to (the app's picture finder).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageResult {
    /// the moving picture reaches every edge of the frame read (to within the finder's blocks)
    Reaches,
    /// it stops short of an edge: still or black there (black edges, or a dark or still part of the scene)
    Margins,
    /// too little moved to tell (paused, a still menu)
    Still,
    /// no frames to look at
    NoFrames,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ImageCheck {
    pub result: ImageResult,
    /// the frames' size
    pub size: (u32, u32),
    /// how far the moving picture stops from each edge (left, top, right, bottom), pixels
    pub margins: [u32; 4],
}

/// The moving picture in `frames` (the frames read, after the cut), by the app's own picture finder.
pub fn image_check(frames: &[&FrameData]) -> ImageCheck {
    let size = frames.first().map(|f| (f.w, f.h)).unwrap_or((0, 0));
    let none = |result| ImageCheck { result, size, margins: [0; 4] };
    if frames.len() < 2 || frames.iter().any(|f| (f.w, f.h) != size) {
        return none(ImageResult::NoFrames);
    }
    let Some(r) = crate::picture_find::moving_part(frames) else { return none(ImageResult::Still) };
    let (w, h) = (f64::from(size.0), f64::from(size.1));
    let (x0, y0) = ((r[0] * w).round(), (r[1] * h).round());
    let (x1, y1) = (((r[0] + r[2]) * w).round(), ((r[1] + r[3]) * h).round());
    let margins = [x0, y0, w - x1, h - y1].map(|v| v.max(0.0) as u32);
    let result = if margins.iter().all(|m| *m <= EDGE_SLACK) { ImageResult::Reaches } else { ImageResult::Margins };
    ImageCheck { result, size, margins }
}

// ------------------------------------------------------------------------------------- the verdict

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// the switch is off: the app's own way
    Off,
    /// all checked: 1920 × 1080 read, the picture whole, no black edges, nothing cut
    Ok,
    /// nothing wrong found, but not all of it could be checked (said which)
    Unverified,
    /// something isn't as it should be (said what)
    Problem,
}

/// What's known, for the verdict.
#[derive(Clone, Copy, Debug, Default)]
pub struct Facts<'a> {
    pub on: bool,
    pub source_is_xbox: bool,
    pub window: Option<&'a WinState>,
    pub keep: Option<Hold>,
    pub crop: Option<&'a Placed>,
    pub in_effect: bool,
    pub reader: Option<(u32, u32)>,
    pub page: Option<&'a PageCheck>,
    pub image: Option<&'a ImageCheck>,
}

/// The verdict and its reasons (words the window says in its language: ui/fork.js). Never "ok" from the
/// sizes alone: the page must say the picture fills the view, whole, and the moving picture reach the
/// frame's edges.
pub fn verdict(f: &Facts) -> (Verdict, Vec<&'static str>) {
    if !f.on {
        return (Verdict::Off, Vec::new());
    }
    let (mut problems, mut unchecked) = (Vec::new(), Vec::new());
    if !f.source_is_xbox {
        problems.push("not_source");
    }
    match f.window {
        None => problems.push("window_missing"),
        Some(w) if w.minimized => problems.push("minimized"),
        Some(w) if w.maximized => problems.push("maximized"),
        Some(w) if w.fullscreen => problems.push("fullscreen"),
        Some(w) if w.inner != TARGET => problems.push(if f.keep == Some(Hold::GaveUp) { "window_kept_other" } else { "window_size" }),
        Some(_) => {}
    }
    match f.crop {
        Some(c) if f.in_effect => {
            if c.missing > 0 {
                problems.push("rows_missing");
            }
        }
        _ => problems.push("no_crop"),
    }
    if f.reader != Some(TARGET) {
        problems.push("reader_size");
    }
    match f.page.map(|p| p.verdict) {
        Some(PageVerdict::Fills) => {
            if f.page.is_some_and(|p| p.view.0.abs_diff(TARGET.0) > 1 || p.view.1.abs_diff(TARGET.1) > 1) {
                problems.push("page_view");
            }
        }
        Some(PageVerdict::Bars) => problems.push("page_bars"),
        Some(PageVerdict::Cut) => problems.push("page_cut"),
        Some(PageVerdict::Stretched) => problems.push("page_stretched"),
        Some(PageVerdict::NoVideo) => unchecked.push("page_no_video"),
        Some(PageVerdict::Unreadable) => unchecked.push("page_unreadable"),
        None => unchecked.push("page_not_read"),
    }
    match f.image {
        Some(i) if Some(i.size) != f.reader => unchecked.push("image_not_run"),
        Some(i) => match i.result {
            ImageResult::Reaches => {}
            ImageResult::Margins => unchecked.push("image_margins"),
            ImageResult::Still => unchecked.push("image_still"),
            ImageResult::NoFrames => unchecked.push("image_not_run"),
        },
        None => unchecked.push("image_not_run"),
    }
    if !problems.is_empty() {
        problems.extend(unchecked);
        (Verdict::Problem, problems)
    } else if !unchecked.is_empty() {
        (Verdict::Unverified, unchecked)
    } else {
        (Verdict::Ok, Vec::new())
    }
}

// ------------------------------------------------------------------------------------- the running state

/// Changes made since the app started (to tell none happen over and over during play).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Changes {
    /// the window's size set by this copy
    pub resizes: u32,
    /// the cut (its pixels) changed
    pub crop: u32,
    /// the window moved back onto the screen after a resize
    pub moves: u32,
}

struct State {
    /// the cut in use (this copy's) and the frame size it's for
    crop: Option<(Placed, (u32, u32))>,
    /// it's this copy's cut the capture uses now (not the part chosen in Source)
    in_effect: bool,
    changes: Changes,
    keeper: Keeper,
    keep: Option<Hold>,
    /// the window's inner size before this copy first set it, this run (put back when the switch goes off)
    before: Option<(u32, u32)>,
    window: Option<(WinState, f64)>,
    /// the last answer of the page, and the window's inner size it was asked at
    page: Option<(Instant, PageCheck, (u32, u32))>,
    /// this copy set the window's size: once Windows has sized it, it's brought back onto the screen
    onscreen_pending: bool,
    /// the last check of the moving picture, and the cut it was made with
    image: Option<(Instant, ImageCheck, Option<(Placed, (u32, u32))>)>,
    /// the window's Source tab asked lately (the page is asked while it shows)
    ui_asked: Option<Instant>,
    /// what the log was last told, and whether it was on
    logged: Option<Value>,
    log_was_on: bool,
}

impl State {
    const fn new() -> Self {
        Self {
            crop: None,
            in_effect: false,
            changes: Changes { resizes: 0, crop: 0, moves: 0 },
            keeper: Keeper::new(),
            keep: None,
            before: None,
            window: None,
            page: None,
            onscreen_pending: false,
            image: None,
            ui_asked: None,
            logged: None,
            log_was_on: false,
        }
    }

    /// The cut for a frame of `raw` size, if this copy has one for that size.
    fn crop_for(&self, raw: (u32, u32)) -> Option<Option<[f64; 4]>> {
        self.crop.filter(|(_, r)| *r == raw).map(|(p, r)| p.crop(r))
    }

    fn set_crop(&mut self, p: Placed, raw: (u32, u32)) {
        if self.crop != Some((p, raw)) {
            self.crop = Some((p, raw));
            self.changes.crop += 1;
        }
    }
}

/// The app's own frames (its Shared): another capture's (the still for choosing a part) are left alone.
static MAIN: AtomicUsize = AtomicUsize::new(0);
/// The last full frame's size before its cut (w << 32 | h).
static RAW: AtomicU64 = AtomicU64::new(0);
/// The switch is on and the source is the Xbox window: the cut is this copy's.
static ACTIVE: AtomicBool = AtomicBool::new(false);
static STATE: Mutex<State> = Mutex::new(State::new());

fn unpack(v: u64) -> (u32, u32) {
    ((v >> 32) as u32, v as u32)
}

fn is_main(shared: &Shared) -> bool {
    MAIN.load(Ordering::Relaxed) == shared as *const Shared as usize
}

/// This copy's cut for the window being captured (`hwnd`) and a frame of `raw` size: Some(None) for the
/// whole frame, None when there's none (the window's measures and the frame don't agree, mid-change: the
/// last cut for a frame of that size, if any).
fn ours(st: &mut State, hwnd: isize, raw: (u32, u32)) -> Option<Option<[f64; 4]>> {
    if raw.0 == 0 || raw.1 == 0 {
        return None;
    }
    let Some(g) = platform::geometry(hwnd) else { return st.crop_for(raw) };
    match place(raw, g.bounds, g.client) {
        Ok(p) => {
            st.set_crop(p, raw);
            Some(p.crop(raw))
        }
        Err(_) => st.crop_for(raw),
    }
}

// ------------------------------------------------------------------------------------- the capture's hooks

/// fork hook (capture.rs, Shared::put_full): a full frame of `w` × `h` is about to be cut and stored. Its
/// size changed with this copy's cut in use: the cut for its new size now, before this frame is cut. (One
/// atomic operation otherwise.)
pub fn note_raw(shared: &Shared, w: u32, h: u32) {
    if !is_main(shared) {
        return;
    }
    let packed = (u64::from(w) << 32) | u64::from(h);
    if RAW.swap(packed, Ordering::Relaxed) == packed || !ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    let hwnd = shared.hwnd.load(Ordering::Relaxed);
    let mut st = STATE.lock().unwrap();
    match ours(&mut st, hwnd, (w, h)) {
        Some(c) => {
            st.in_effect = true;
            *shared.source_crop.lock().unwrap() = c;
        }
        // (the window's handle not stored yet: the capture has just started; the next frame tries again)
        None if hwnd == 0 => RAW.store(0, Ordering::Relaxed),
        None => {}
    }
}

/// fork hook (capture.rs, run_manager, every second): the cut the capture uses — this copy's while the
/// switch is on and the source is the Xbox window, else the part chosen in Source (`saved`), as the app does.
pub fn source_crop(shared: &Shared, want: &str, saved: Option<[f64; 4]>) -> Option<[f64; 4]> {
    MAIN.store(shared as *const Shared as usize, Ordering::Relaxed);
    let active = available() && want == crate::xbox::TITLE && settings::get().xbox_picture_1080;
    ACTIVE.store(active, Ordering::Relaxed);
    let mut st = STATE.lock().unwrap();
    if !active {
        st.in_effect = false;
        return saved;
    }
    let raw = unpack(RAW.load(Ordering::Relaxed));
    match ours(&mut st, shared.hwnd.load(Ordering::Relaxed), raw) {
        Some(c) => {
            st.in_effect = true;
            c
        }
        None => {
            st.in_effect = false;
            saved
        }
    }
}

/// fork hook (capture.rs, run_manager, after the overlays' window is set): with this copy's cut in use and
/// the Arabic drawn over the source window, the frame read is that window's whole inner area — the
/// overlays' part of it is all of it (the part chosen in Source is of the frame with the title bar).
pub fn overlay_crop(shared: &Shared, overlay_window: &str) {
    if overlay_window.is_empty() && ACTIVE.load(Ordering::Relaxed) && STATE.lock().unwrap().in_effect {
        *shared.overlay_crop.lock().unwrap() = None;
    }
}

// ------------------------------------------------------------------------------------- the platform

/// A window's measures from Windows.
pub struct Geometry {
    /// its visible frame on screen (DWM's extended frame bounds: what Graphics Capture takes)
    pub bounds: Rect,
    /// its inner area on screen
    pub client: Rect,
}

#[cfg(windows)]
mod platform {
    use super::{Geometry, Rect};
    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
    use windows::Win32::Graphics::Gdi::{ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
    use windows::Win32::UI::WindowsAndMessaging::{GUI_INMOVESIZE, GUITHREADINFO, GetClientRect, GetGUIThreadInfo, GetWindowThreadProcessId, IsWindow};

    fn hwnd(h: isize) -> HWND {
        HWND(h as *mut _)
    }

    fn rect(r: RECT) -> Rect {
        Rect { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top }
    }

    pub fn geometry(h: isize) -> Option<Geometry> {
        if h == 0 {
            return None;
        }
        let h = hwnd(h);
        unsafe {
            if !IsWindow(Some(h)).as_bool() {
                return None;
            }
            let mut b = RECT::default();
            DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut b as *mut RECT as *mut _, std::mem::size_of::<RECT>() as u32).ok()?;
            let mut c = RECT::default();
            GetClientRect(h, &mut c).ok()?;
            let mut p = POINT { x: 0, y: 0 };
            if !ClientToScreen(h, &mut p).as_bool() {
                return None;
            }
            Some(Geometry { bounds: rect(b), client: Rect { x: p.x, y: p.y, w: c.right - c.left, h: c.bottom - c.top } })
        }
    }

    /// The player is dragging or sizing the window now: Windows' move/size loop runs on its thread.
    pub fn moving(h: isize) -> bool {
        if h == 0 {
            return false;
        }
        unsafe {
            let thread = GetWindowThreadProcessId(hwnd(h), None);
            let mut g = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
            GetGUIThreadInfo(thread, &mut g).is_ok() && (g.flags.0 & GUI_INMOVESIZE.0) != 0
        }
    }

    /// The work area (without the taskbar) of the screen the window is on.
    pub fn work_area(h: isize) -> Option<Rect> {
        unsafe {
            let m = MonitorFromWindow(hwnd(h), MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            GetMonitorInfoW(m, &mut mi).as_bool().then(|| rect(mi.rcWork))
        }
    }

    /// What the page says of its video: `PAGE_SCRIPT` run in it (on the window's own thread; its answer
    /// comes back there), waited for here — never from that thread.
    pub fn page_info(w: &tauri::WebviewWindow) -> Result<super::PageInfo, String> {
        use windows::core::HSTRING;
        let (tx, rx) = std::sync::mpsc::channel::<Result<String, String>>();
        let tx2 = tx.clone();
        w.with_webview(move |pw| {
            let started = (|| -> windows::core::Result<()> {
                unsafe {
                    let core = pw.controller().CoreWebView2()?;
                    let done = tx.clone();
                    let handler = webview2_com::ExecuteScriptCompletedHandler::create(Box::new(move |r: windows::core::Result<()>, json: String| {
                        let _ = done.send(r.map(|_| json).map_err(|e| e.to_string()));
                        Ok(())
                    }));
                    core.ExecuteScript(&HSTRING::from(super::PAGE_SCRIPT), &handler)?;
                }
                Ok(())
            })();
            if let Err(e) = started {
                let _ = tx2.send(Err(e.to_string()));
            }
        })
        .map_err(|e| e.to_string())?;
        let json = rx.recv_timeout(std::time::Duration::from_secs(3)).map_err(|_| "the page didn't answer".to_string())??;
        serde_json::from_str(&json).map_err(|e| format!("{e}: {json}"))
    }
}

#[cfg(not(windows))]
mod platform {
    use super::{Geometry, Rect};

    pub fn geometry(_h: isize) -> Option<Geometry> {
        None
    }

    pub fn moving(_h: isize) -> bool {
        false
    }

    pub fn work_area(_h: isize) -> Option<Rect> {
        None
    }

    pub fn page_info(_w: &tauri::WebviewWindow) -> Result<super::PageInfo, String> {
        Err("Windows only".into())
    }
}

// ------------------------------------------------------------------------------------- the window

/// The Xbox player's window (xbox.rs: the one titled as the source).
fn xbox_window(app: &tauri::AppHandle) -> Option<tauri::WebviewWindow> {
    use tauri::Manager;
    if let Some(w) = app.get_webview_window("xbox").filter(|w| w.title().is_ok_and(|t| t == crate::xbox::TITLE)) {
        return Some(w);
    }
    app.webview_windows().into_values().find(|w| w.title().is_ok_and(|t| t == crate::xbox::TITLE))
}

fn window_hwnd(w: &tauri::WebviewWindow) -> isize {
    #[cfg(windows)]
    {
        w.hwnd().map(|h| h.0 as isize).unwrap_or(0)
    }
    #[cfg(not(windows))]
    {
        let _ = w;
        0
    }
}

fn win_state(w: &tauri::WebviewWindow) -> Option<(WinState, f64)> {
    let inner = w.inner_size().ok()?;
    let s = WinState {
        inner: (inner.width, inner.height),
        visible: w.is_visible().unwrap_or(false),
        minimized: w.is_minimized().unwrap_or(false),
        maximized: w.is_maximized().unwrap_or(false),
        fullscreen: w.is_fullscreen().unwrap_or(false),
        moving: platform::moving(window_hwnd(w)),
    };
    Some((s, w.scale_factor().unwrap_or(1.0)))
}

/// Set the window's inner area to `size` (counted and logged); `why`: "button", "keep" or "off". (Never
/// with the state locked: the window's calls wait for its own thread, which may be waiting for the state.)
fn resize(w: &tauri::WebviewWindow, size: (u32, u32), why: &str) {
    let now = w.inner_size().ok().map(|s| (s.width, s.height));
    let ok = w.set_size(tauri::PhysicalSize::new(size.0, size.1)).is_ok();
    let resizes = {
        let mut st = STATE.lock().unwrap();
        if size == TARGET && st.before.is_none() {
            st.before = now.filter(|n| *n != TARGET);
        }
        if ok {
            st.changes.resizes += 1;
            st.onscreen_pending = size == TARGET;
        }
        st.changes.resizes
    };
    if ok {
        linelog::emit("picture_resize", json!({ "why": why, "w": size.0, "h": size.1, "from_w": now.map(|n| n.0), "from_h": now.map(|n| n.1), "resizes": resizes }));
    }
}

/// After a resize: the window's visible frame back inside the screen's work area if it has gone past it
/// (counted). (Not with the state locked, as `resize`.)
fn keep_on_screen(w: &tauri::WebviewWindow) {
    let h = window_hwnd(w);
    let (Some(g), Some(work)) = (platform::geometry(h), platform::work_area(h)) else { return };
    let b = g.bounds;
    let dx = if b.x + b.w > work.x + work.w { (work.x + work.w) - (b.x + b.w) } else { 0 };
    let dy = if b.y + b.h > work.y + work.h { (work.y + work.h) - (b.y + b.h) } else { 0 };
    // (too big for it: its top left corner in it, the title bar to be seen)
    let dx = if b.x + dx < work.x { work.x - b.x } else { dx };
    let dy = if b.y + dy < work.y { work.y - b.y } else { dy };
    if dx == 0 && dy == 0 {
        return;
    }
    let moved = w.outer_position().is_ok_and(|p| w.set_position(tauri::PhysicalPosition::new(p.x + dx, p.y + dy)).is_ok());
    if moved {
        STATE.lock().unwrap().changes.moves += 1;
    }
}

// ------------------------------------------------------------------------------------- the status

/// What the window's Source tab shows, and the log is told.
#[derive(Clone, Debug, Serialize)]
pub struct Status {
    pub available: bool,
    pub title: &'static str,
    pub target: (u32, u32),
    pub on: bool,
    pub source_is_xbox: bool,
    pub window: Option<WindowInfo>,
    pub keep: Option<Hold>,
    /// the frame captured, before the cut
    pub raw: Option<(u32, u32)>,
    /// the cut, in that frame's pixels
    pub crop: Option<Placed>,
    pub in_effect: bool,
    /// the frame the reading gets, after the cut
    pub reader: Option<(u32, u32)>,
    pub page: Option<PageCheck>,
    pub page_age_s: Option<u64>,
    pub image: Option<ImageCheck>,
    pub image_age_s: Option<u64>,
    pub verdict: Verdict,
    pub reasons: Vec<&'static str>,
    pub changes: Changes,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct WindowInfo {
    pub inner: (u32, u32),
    pub scale: f64,
    pub visible: bool,
    pub minimized: bool,
    pub maximized: bool,
    pub fullscreen: bool,
}

fn status_of(st: &State, shared: &Shared, cfg: &Mutex<Config>) -> Status {
    let on = settings::get().xbox_picture_1080;
    let source_is_xbox = cfg.lock().unwrap().window_title == crate::xbox::TITLE;
    let raw = Some(unpack(RAW.load(Ordering::Relaxed))).filter(|r| r.0 > 0 && r.1 > 0);
    let reader = shared.latest().map(|f| (f.w, f.h));
    let in_effect = st.in_effect && ACTIVE.load(Ordering::Relaxed);
    // (the cut this copy has, shown only while it's the one in use: off, the part chosen in Source is)
    let crop = st.crop.filter(|(_, r)| in_effect && Some(*r) == raw).map(|(p, _)| p);
    let window = st.window;
    // (a check of the moving picture made with another cut tells nothing of this one)
    let image = st.image.filter(|(_, _, c)| *c == st.crop).map(|(t, i, _)| (t, i));
    // (and the page's answer at another size of the window, nothing of this one)
    let page = st.page.as_ref().filter(|(_, _, at)| window.is_some_and(|(w, _)| w.inner == *at)).map(|(t, p, _)| (*t, p));
    let (v, reasons) = verdict(&Facts {
        on,
        source_is_xbox,
        window: window.as_ref().map(|(w, _)| w),
        keep: st.keep,
        crop: crop.as_ref(),
        in_effect,
        reader,
        page: page.map(|(_, p)| p),
        image: image.as_ref().map(|(_, i)| i),
    });
    Status {
        available: available(),
        title: crate::xbox::TITLE,
        target: TARGET,
        on,
        source_is_xbox,
        window: window.map(|(w, scale)| WindowInfo { inner: w.inner, scale, visible: w.visible, minimized: w.minimized, maximized: w.maximized, fullscreen: w.fullscreen }),
        keep: st.keep,
        raw,
        crop,
        in_effect,
        reader,
        page: page.map(|(_, p)| p.clone()),
        page_age_s: page.map(|(t, _)| t.elapsed().as_secs()),
        image: image.map(|(_, i)| i),
        image_age_s: image.map(|(t, _)| t.elapsed().as_secs()),
        verdict: v,
        reasons,
        changes: st.changes,
    }
}

/// The log is told the picture's state when it changes (or the log has just started): the stream's own
/// size, the frame before and after the cut, the window, the verdict, and the changes made.
fn log_state(st: &mut State, s: &Status) {
    let on = linelog::on();
    let started = on && !st.log_was_on;
    st.log_was_on = on;
    if !on || !(s.on || s.source_is_xbox) {
        return;
    }
    let p = s.page.as_ref();
    let now = json!({
        "on": s.on, "active": s.in_effect, "source_is_xbox": s.source_is_xbox,
        "window_w": s.window.map(|w| w.inner.0), "window_h": s.window.map(|w| w.inner.1), "scale": s.window.map(|w| w.scale),
        "keep": s.keep,
        "raw_w": s.raw.map(|r| r.0), "raw_h": s.raw.map(|r| r.1),
        "crop": s.crop.map(|c| [c.x, c.y, c.w, c.h]), "crop_missing": s.crop.map(|c| c.missing),
        "reader_w": s.reader.map(|r| r.0), "reader_h": s.reader.map(|r| r.1),
        "stream_w": p.and_then(|p| p.stream).map(|v| v.0), "stream_h": p.and_then(|p| p.stream).map(|v| v.1),
        "stream_scale": p.and_then(|p| p.scale).map(|v| (v * 1000.0).round() / 1000.0),
        "page": p.map(|p| p.verdict), "page_bars": p.map(|p| p.bars.map(|b| b.round())), "page_cut": p.map(|p| p.cut.map(|c| c.round())),
        "image": s.image.map(|i| i.result), "image_margins": s.image.map(|i| i.margins),
        "verdict": s.verdict, "reasons": s.reasons,
        "resizes": s.changes.resizes, "crop_changes": s.changes.crop, "moves": s.changes.moves,
    });
    if started || st.logged.as_ref() != Some(&now) {
        st.logged = Some(now.clone());
        linelog::emit("picture", now);
    }
}

// ------------------------------------------------------------------------------------- checking

/// Check the moving picture in the frames read now: three frames, ~0.6 s apart (the app's own "Find").
fn check_image(shared: &Shared) -> ImageCheck {
    let mut frames: Vec<Arc<FrameData>> = Vec::new();
    let end = Instant::now() + Duration::from_secs(4);
    let mut last_at = Instant::now() - Duration::from_secs(1);
    while frames.len() < 3 && Instant::now() < end {
        if let Some(f) = shared.latest() {
            if frames.last().is_none_or(|l| l.seq != f.seq) && last_at.elapsed() >= Duration::from_millis(600) {
                frames.push(f);
                last_at = Instant::now();
            }
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    let refs: Vec<&FrameData> = frames.iter().map(|f| f.as_ref()).collect();
    image_check(&refs)
}

fn refresh_page(w: &tauri::WebviewWindow) -> PageCheck {
    match platform::page_info(w) {
        Ok(p) => page_check(&p),
        Err(_) => PageCheck::unreadable(),
    }
}

/// Wait (up to `secs`) for the cut to be this copy's for a frame of the window's size now, and the reading
/// to get a frame of the cut's size.
fn wait_settled(shared: &Shared, secs: u64) {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        let raw = unpack(RAW.load(Ordering::Relaxed));
        let ok = {
            let st = STATE.lock().unwrap();
            st.in_effect && st.crop.is_some_and(|(p, r)| r == raw && shared.latest().is_some_and(|f| (f.w, f.h) == (p.w, p.h)))
        };
        if ok {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The window set to TARGET now (the button): out of minimised, maximised or full screen, the keeper
/// tried afresh.
fn fit_now(app: &tauri::AppHandle, shared: &Shared, cfg: &Mutex<Config>) {
    let source_is_xbox = cfg.lock().unwrap().window_title == crate::xbox::TITLE;
    ACTIVE.store(source_is_xbox, Ordering::Relaxed);
    // (another source: the Xbox window isn't what's read — left as it is)
    if !source_is_xbox {
        return;
    }
    let Some(w) = xbox_window(app) else { return };
    if w.is_minimized().unwrap_or(false) {
        let _ = w.unminimize();
    }
    if w.is_fullscreen().unwrap_or(false) {
        let _ = w.set_fullscreen(false);
    }
    if w.is_maximized().unwrap_or(false) {
        let _ = w.unmaximize();
        std::thread::sleep(Duration::from_millis(300));
    }
    STATE.lock().unwrap().keeper.reset();
    if w.inner_size().is_ok_and(|s| (s.width, s.height) != TARGET) {
        resize(&w, TARGET, "button");
        // (Windows sizes it a moment later)
        let end = Instant::now() + Duration::from_secs(4);
        while Instant::now() < end && w.inner_size().is_ok_and(|s| (s.width, s.height) != TARGET) {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    keep_on_screen(&w);
    STATE.lock().unwrap().onscreen_pending = false;
    wait_settled(shared, 4);
}

/// The switch off (the button): the cut goes back to the part chosen in Source now — as the capture's
/// every second does it, for the Xbox window (a window source) — and the window's size from before this
/// copy set it is put back, if it's still the one this copy set (`keep_size`: not — the player is about
/// to choose a part of the window as it is now).
fn off_now(app: &tauri::AppHandle, shared: &Shared, cfg: &Mutex<Config>, keep_size: bool) {
    ACTIVE.store(false, Ordering::Relaxed);
    let (source_is_xbox, saved, overlay_own) = {
        let c = cfg.lock().unwrap();
        (c.window_title == crate::xbox::TITLE, c.source_crop, !c.overlay_window.is_empty())
    };
    let before = {
        let mut st = STATE.lock().unwrap();
        st.in_effect = false;
        st.before.take().filter(|_| !keep_size)
    };
    if source_is_xbox {
        *shared.source_crop.lock().unwrap() = saved;
        if !overlay_own {
            *shared.overlay_crop.lock().unwrap() = saved;
        }
    }
    let Some(w) = xbox_window(app) else { return };
    let at_target = w.inner_size().is_ok_and(|s| (s.width, s.height) == TARGET);
    if let Some(before) = before {
        if at_target && !w.is_maximized().unwrap_or(false) && !w.is_fullscreen().unwrap_or(false) {
            resize(&w, before, "off");
        }
    }
}

/// Check all of it now (the button, or "Check now"): the page, then the moving picture.
fn check_now(app: &tauri::AppHandle, shared: &Shared, cfg: &Mutex<Config>) -> Status {
    if let Some(w) = xbox_window(app) {
        let ws = win_state(&w);
        let page = refresh_page(&w);
        let mut st = STATE.lock().unwrap();
        st.window = ws;
        st.page = ws.map(|(s, _)| (Instant::now(), page, s.inner));
    }
    let crop = STATE.lock().unwrap().crop;
    let image = check_image(shared);
    let mut st = STATE.lock().unwrap();
    // (the cut unchanged meanwhile: else the check tells nothing of the one now)
    if st.crop == crop {
        st.image = Some((Instant::now(), image, crop));
    }
    let s = status_of(&st, shared, cfg);
    log_state(&mut st, &s);
    s
}

// ------------------------------------------------------------------------------------- the keeper's thread

/// Start keeping the picture (Windows; nothing elsewhere): a thread of its own, twice a second.
pub fn start(app: tauri::AppHandle, cfg: Arc<Mutex<Config>>, shared: Arc<Shared>) {
    MAIN.store(Arc::as_ptr(&shared) as usize, Ordering::Relaxed);
    if !available() {
        return;
    }
    let _ = std::thread::Builder::new().name("fork-picture".into()).spawn(move || run(app, cfg, shared));
}

fn run(app: tauri::AppHandle, cfg: Arc<Mutex<Config>>, shared: Arc<Shared>) {
    let mut page_at: Option<Instant> = None;
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let on = settings::get().xbox_picture_1080;
        let source_is_xbox = cfg.lock().unwrap().window_title == crate::xbox::TITLE;
        let w = xbox_window(&app);
        let ws = w.as_ref().and_then(win_state);
        // what to do about the window's size: decided with the state locked, done without it
        let act = {
            let mut st = STATE.lock().unwrap();
            st.window = ws;
            if w.is_none() {
                st.page = None;
            }
            match ws {
                Some((s, _)) if on && source_is_xbox => {
                    let a = st.keeper.decide(&s, Instant::now());
                    st.keep = Some(match a {
                        Act::Wait(h) => h,
                        Act::Resize => Hold::Settling,
                        Act::GiveUp => Hold::GaveUp,
                    });
                    let onscreen = a == Act::Wait(Hold::Kept) && std::mem::take(&mut st.onscreen_pending);
                    Some((a, s, onscreen))
                }
                _ => {
                    st.keep = None;
                    None
                }
            }
        };
        if let (Some((act, s, onscreen)), Some(w)) = (act, &w) {
            match act {
                Act::Resize => resize(w, TARGET, "keep"),
                Act::GiveUp => {
                    let resizes = STATE.lock().unwrap().changes.resizes;
                    linelog::emit("picture_resize", json!({ "why": "gave_up", "w": s.inner.0, "h": s.inner.1, "resizes": resizes }));
                }
                Act::Wait(_) if onscreen => keep_on_screen(w),
                Act::Wait(_) => {}
            }
        }
        // the page, every few seconds while it matters (the switch on, the log on, or the Source tab showing
        // it), and at once after the window's size changed
        if let (Some(w), Some((s, _))) = (&w, ws) {
            let ui = STATE.lock().unwrap().ui_asked.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
            let stale = STATE.lock().unwrap().page.as_ref().is_none_or(|(_, _, at)| *at != s.inner);
            if (on || linelog::on() || ui) && (stale || page_at.is_none_or(|t| t.elapsed() >= PAGE_EVERY)) {
                page_at = Some(Instant::now());
                let page = refresh_page(w);
                STATE.lock().unwrap().page = Some((Instant::now(), page, s.inner));
            }
        }
        // the moving picture: once the cut has stayed a moment, and again now and then until it's whole
        if on && source_is_xbox {
            let due = {
                let st = STATE.lock().unwrap();
                let made_for_this = st.image.as_ref().filter(|(_, _, c)| *c == st.crop);
                st.in_effect
                    && st.keep == Some(Hold::Kept)
                    && match made_for_this {
                        None => true,
                        // (the last check, the button's too)
                        Some((t, i, _)) => i.result != ImageResult::Reaches && t.elapsed() >= IMAGE_EVERY,
                    }
            };
            if due {
                std::thread::sleep(Duration::from_secs(2));
                let crop = STATE.lock().unwrap().crop;
                let image = check_image(&shared);
                let mut st = STATE.lock().unwrap();
                if st.crop == crop {
                    st.image = Some((Instant::now(), image, crop));
                }
            }
        }
        let mut st = STATE.lock().unwrap();
        let s = status_of(&st, &shared, &cfg);
        log_state(&mut st, &s);
    }
}

// ------------------------------------------------------------------------------------- the commands

/// The picture's state now (the Source tab asks while it shows; the page is asked meanwhile too).
#[tauri::command]
pub async fn fork_picture_status(webview: tauri::Webview, state: tauri::State<'_, crate::AppState>) -> Result<Status, String> {
    crate::main_only(&webview)?;
    let mut st = STATE.lock().unwrap();
    st.ui_asked = Some(Instant::now());
    Ok(status_of(&st, &state.shared, &state.cfg))
}

/// The switch (saved in fork-settings.json): on — the window set to 1920 × 1080 now and all of it checked;
/// off — the app's own way back (`keep_size`: the window left at its size, for a part of it chosen by hand
/// now). The state after it.
#[tauri::command]
pub async fn fork_picture_set(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    state: tauri::State<'_, crate::AppState>,
    on: bool,
    keep_size: Option<bool>,
) -> Result<Status, String> {
    crate::main_only(&webview)?;
    if on && !available() {
        return Err("Windows only".into());
    }
    let s = settings::save(settings::ForkSettings { xbox_picture_1080: on, ..settings::get() }).map_err(|e| format!("{e:#}"))?;
    linelog::emit("picture_switch", json!({ "on": s.xbox_picture_1080 }));
    let (shared, cfg) = (state.shared.clone(), state.cfg.clone());
    tauri::async_runtime::spawn_blocking(move || {
        if on {
            fit_now(&app, &shared, &cfg);
            check_now(&app, &shared, &cfg)
        } else {
            off_now(&app, &shared, &cfg, keep_size.unwrap_or(false));
            let mut st = STATE.lock().unwrap();
            let s = status_of(&st, &shared, &cfg);
            log_state(&mut st, &s);
            s
        }
    })
    .await
    .map_err(|e| e.to_string())
}

/// Check all of it now: the page, the frame read, the moving picture.
#[tauri::command]
pub async fn fork_picture_check(app: tauri::AppHandle, webview: tauri::Webview, state: tauri::State<'_, crate::AppState>) -> Result<Status, String> {
    crate::main_only(&webview)?;
    let (shared, cfg) = (state.shared.clone(), state.cfg.clone());
    tauri::async_runtime::spawn_blocking(move || check_now(&app, &shared, &cfg)).await.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window at 200% (the user's MacBook): its visible frame 2 px each side and at the bottom, its title
    /// bar 58 px; the capture library leaves the title bar on.
    fn at_200() -> (Rect, Rect) {
        (Rect { x: 318, y: 10, w: 1924, h: 1140 }, Rect { x: 320, y: 68, w: 1920, h: 1080 })
    }

    #[test]
    fn fork_picture_finds_the_inner_area_in_a_frame_with_its_title_bar() {
        let (bounds, client) = at_200();
        let p = place((1924, 1140), bounds, client).unwrap();
        assert_eq!((p.x, p.y, p.w, p.h, p.missing, p.kind), (2, 58, 1920, 1080, 0, FrameKind::Window));
        // the cut, through the capture's own crop, is those very pixels
        let c = p.crop((1924, 1140)).unwrap();
        assert_eq!(crate::capture::crop_px(1924, 1140, c), (2, 58, 1920, 1080));
    }

    #[test]
    fn fork_picture_at_100_percent_says_the_row_the_capture_library_takes_off() {
        // 1 px frame, 30 px title bar: the library takes the frame's height less the inner area's off the
        // top (32 rows): one row of the inner area with them
        let bounds = Rect { x: 100, y: 50, w: 1922, h: 1112 };
        let client = Rect { x: 101, y: 81, w: 1920, h: 1080 };
        let p = place((1922, 1080), bounds, client).unwrap();
        assert_eq!((p.x, p.y, p.w, p.h, p.missing), (1, 0, 1920, 1079, 1));
    }

    #[test]
    fn fork_picture_takes_a_compatibility_frame_whole_and_refuses_one_that_doesnt_fit() {
        let (bounds, client) = at_200();
        let p = place((1920, 1080), bounds, client).unwrap();
        assert_eq!((p.x, p.y, p.w, p.h, p.kind), (0, 0, 1920, 1080, FrameKind::Inner));
        assert_eq!(p.crop((1920, 1080)), None, "the whole frame: no cut");
        // mid-resize: the frame of another size than the window's
        assert!(place((2564, 1580), bounds, client).is_err());
        assert!(place((1924, 1200), bounds, client).is_err());
        assert!(place((0, 0), bounds, client).is_err());
    }

    #[test]
    fn fork_picture_cuts_are_exact_for_every_size() {
        // (a simple generator: the same numbers each run)
        let mut seed = 0x2545F4914F6CDD1Du64;
        let mut next = |n: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % u64::from(n)) as u32
        };
        for _ in 0..200_000 {
            let (rw, rh) = (64 + next(4000), 64 + next(2400));
            let (x, y) = (next(rw / 4), next(rh / 4));
            let (w, h) = (1 + next(rw - x), 1 + next(rh - y));
            let p = Placed { x, y, w, h, missing: 0, kind: FrameKind::Window };
            match p.crop((rw, rh)) {
                Some(c) => assert_eq!(crate::capture::crop_px(rw, rh, c), (x, y, w, h), "{rw}x{rh} {p:?}"),
                None => assert_eq!((x, y, w, h), (0, 0, rw, rh)),
            }
        }
    }

    fn ws(inner: (u32, u32)) -> WinState {
        WinState { inner, visible: true, ..Default::default() }
    }

    #[test]
    fn fork_picture_keeper_sets_the_size_back_once_and_leaves_it() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut k = Keeper::new();
        // the window opens at its own size: left alone until the size has stayed, then set once
        assert_eq!(k.decide(&ws((2560, 1520)), at(0)), Act::Wait(Hold::Settling));
        assert_eq!(k.decide(&ws((2560, 1520)), at(500)), Act::Wait(Hold::Settling));
        assert_eq!(k.decide(&ws((2560, 1520)), at(1300)), Act::Resize);
        // Windows has sized it: kept, and nothing more, however long it plays
        for i in 0..2000 {
            assert_eq!(k.decide(&ws(TARGET), at(1800 + i * 500)), Act::Wait(Hold::Kept));
        }
    }

    #[test]
    fn fork_picture_keeper_never_fights_the_player() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut k = Keeper::new();
        assert_eq!(k.decide(&ws(TARGET), at(0)), Act::Wait(Hold::Kept));
        // dragged bigger: nothing while the drag lasts, however long
        for i in 1..20 {
            let s = WinState { moving: true, ..ws((1920 + i * 10, 1080 + i * 5)) };
            assert_eq!(k.decide(&s, at(i as u64 * 500)), Act::Wait(Hold::Moving));
        }
        // let go: set back once the size has stayed
        let s = ws((2110, 1175));
        assert_eq!(k.decide(&s, at(10_000)), Act::Wait(Hold::Settling));
        assert_eq!(k.decide(&s, at(11_300)), Act::Resize);
        // maximised, minimised, full screen, hidden: left as the player made it
        for s in [
            WinState { maximized: true, ..ws((2560, 1460)) },
            WinState { minimized: true, ..ws((2560, 1460)) },
            WinState { fullscreen: true, ..ws((2560, 1600)) },
            WinState { visible: false, ..ws((2560, 1460)) },
        ] {
            for i in 0..10 {
                assert!(matches!(k.decide(&s, at(20_000 + i * 2000)), Act::Wait(_)), "{s:?}");
            }
        }
    }

    #[test]
    fn fork_picture_keeper_gives_up_on_a_size_windows_keeps() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut k = Keeper::new();
        // the screen too small: Windows keeps 1920 × 1010 however often it's asked
        let s = ws((1920, 1010));
        let mut resizes = 0;
        let mut gave_up = false;
        for i in 0..200 {
            match k.decide(&s, at(i * 500)) {
                Act::Resize => resizes += 1,
                Act::GiveUp => gave_up = true,
                Act::Wait(_) => {}
            }
        }
        assert_eq!((resizes, gave_up), (TRIES, true));
        assert_eq!(k.decide(&s, at(200_000)), Act::Wait(Hold::GaveUp));
        // another size (the player changed it): tried afresh
        let s2 = ws((1700, 950));
        assert_eq!(k.decide(&s2, at(201_000)), Act::Wait(Hold::Settling));
        assert_eq!(k.decide(&s2, at(202_500)), Act::Resize);
        // the button: afresh too
        k.reset();
        assert_eq!(k.decide(&s, at(203_000)), Act::Wait(Hold::Settling));
    }

    fn page(vw: f64, vh: f64, x: f64, y: f64, w: f64, h: f64, fit: &str) -> PageInfo {
        PageInfo { dpr: 2.0, iw: 960.0, ih: 540.0, n: 1, video: Some(PageVideo { vw, vh, x, y, w, h, fit: fit.into(), pos: "50% 50%".into(), hidden: false }) }
    }

    #[test]
    fn fork_picture_page_says_the_stream_fills_the_window_one_for_one() {
        let c = page_check(&page(1920.0, 1080.0, 0.0, 0.0, 960.0, 540.0, "contain"));
        assert_eq!(c.verdict, PageVerdict::Fills);
        assert_eq!(c.stream, Some((1920, 1080)));
        assert_eq!(c.view, (1920, 1080));
        assert_eq!(c.scale, Some(1.0));
        // a 720p stream: whole and filling too, drawn half as big again (the browser's, not this app's)
        let c = page_check(&page(1280.0, 720.0, 0.0, 0.0, 960.0, 540.0, "contain"));
        assert_eq!((c.verdict, c.stream, c.scale), (PageVerdict::Fills, Some((1280, 720)), Some(1.5)));
    }

    #[test]
    fn fork_picture_page_tells_black_edges_cuts_and_stretching() {
        // a 4:3 stream in the 16:9 view: black edges left and right, 240 px each
        let c = page_check(&page(1440.0, 1080.0, 0.0, 0.0, 960.0, 540.0, "contain"));
        assert_eq!(c.verdict, PageVerdict::Bars);
        assert_eq!(c.bars.map(|b| b.round()), [240.0, 0.0, 240.0, 0.0]);
        // the video's box smaller than the view, with a 30 px band above it
        let c = page_check(&page(1920.0, 1080.0, 0.0, 15.0, 960.0, 525.0, "contain"));
        assert_eq!(c.verdict, PageVerdict::Bars);
        // covering a box of another shape: its sides cut off
        let c = page_check(&page(1920.0, 1080.0, 0.0, 0.0, 960.0, 600.0, "cover"));
        assert_eq!(c.verdict, PageVerdict::Cut);
        // the box bigger than the view: its bottom outside it
        let c = page_check(&page(1920.0, 1080.0, 0.0, 0.0, 960.0, 600.0, "fill"));
        assert!(matches!(c.verdict, PageVerdict::Cut | PageVerdict::Stretched), "{c:?}");
        // filled at another shape
        let c = page_check(&PageInfo { ih: 600.0, ..page(1920.0, 1080.0, 0.0, 0.0, 960.0, 600.0, "fill") });
        assert_eq!(c.verdict, PageVerdict::Stretched);
        // no video yet (signing in, choosing the console)
        let c = page_check(&PageInfo { dpr: 2.0, iw: 960.0, ih: 540.0, n: 0, video: None });
        assert_eq!((c.verdict, c.stream), (PageVerdict::NoVideo, None));
        // what the page's script sends back reads
        let p: PageInfo = serde_json::from_str(r#"{"dpr":2,"iw":960,"ih":540,"n":1,"video":{"vw":1920,"vh":1080,"x":0,"y":0,"w":960,"h":540,"fit":"contain","pos":"50% 50%","hidden":false}}"#).unwrap();
        assert_eq!(page_check(&p).verdict, PageVerdict::Fills);
        let p: PageInfo = serde_json::from_str(r#"{"dpr":2,"iw":960,"ih":540,"n":0,"video":null}"#).unwrap();
        assert_eq!(page_check(&p).verdict, PageVerdict::NoVideo);
    }

    /// A `w` × `h` frame: a moving "game", with black bands `bar` rows high at the top and bottom.
    fn frame_of(w: u32, h: u32, t: u8, bar: u32) -> FrameData {
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let v = if y < bar || y >= h - bar { 0 } else { 40u8.wrapping_add(t.wrapping_mul(50)).wrapping_add(((x / 8 + y / 8) % 7) as u8 * 20) };
                let i = ((y * w + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        FrameData { w, h, rgba, seq: u64::from(t) }
    }

    /// 320 × 176: whole blocks of the finder's 8 pixels, as 1920 × 1080 is.
    fn frame(t: u8, bar: u32) -> FrameData {
        frame_of(320, 176, t, bar)
    }

    #[test]
    fn fork_picture_moving_picture_reaches_the_edges_or_says_where_it_stops() {
        let (a, b, c) = (frame(0, 0), frame(1, 0), frame(2, 0));
        let i = image_check(&[&a, &b, &c]);
        assert_eq!((i.result, i.margins), (ImageResult::Reaches, [0, 0, 0, 0]));
        // (a height that isn't whole blocks: the finder leaves the last rows out — within its blocks, whole)
        let (a, b, c) = (frame_of(320, 180, 0, 0), frame_of(320, 180, 1, 0), frame_of(320, 180, 2, 0));
        let i = image_check(&[&a, &b, &c]);
        assert_eq!((i.result, i.margins), (ImageResult::Reaches, [0, 0, 0, 4]));
        // black bands of 20 rows: told, not taken for a whole picture
        let (a, b, c) = (frame(0, 20), frame(1, 20), frame(2, 20));
        let i = image_check(&[&a, &b, &c]);
        assert_eq!(i.result, ImageResult::Margins);
        assert!(i.margins[1] >= 16 && i.margins[3] >= 16, "{i:?}");
        // still: can't tell
        let (a, b) = (frame(0, 0), frame(0, 0));
        assert_eq!(image_check(&[&a, &b]).result, ImageResult::Still);
        assert_eq!(image_check(&[&a]).result, ImageResult::NoFrames);
    }

    #[test]
    fn fork_picture_is_never_called_right_from_the_sizes_alone() {
        let w = ws(TARGET);
        let p = Placed { x: 2, y: 58, w: 1920, h: 1080, missing: 0, kind: FrameKind::Window };
        let fills = page_check(&page(1920.0, 1080.0, 0.0, 0.0, 960.0, 540.0, "contain"));
        let reaches = ImageCheck { result: ImageResult::Reaches, size: TARGET, margins: [0; 4] };
        let all = Facts { on: true, source_is_xbox: true, window: Some(&w), keep: Some(Hold::Kept), crop: Some(&p), in_effect: true, reader: Some(TARGET), page: Some(&fills), image: Some(&reaches) };
        assert_eq!(verdict(&all), (Verdict::Ok, vec![]));
        // the sizes right, the page not asked or showing no video, or the picture still: not "ok", and said why
        assert_eq!(verdict(&Facts { page: None, ..all }), (Verdict::Unverified, vec!["page_not_read"]));
        let novideo = page_check(&PageInfo { dpr: 2.0, iw: 960.0, ih: 540.0, n: 0, video: None });
        assert_eq!(verdict(&Facts { page: Some(&novideo), ..all }).0, Verdict::Unverified);
        let still = ImageCheck { result: ImageResult::Still, ..reaches };
        assert_eq!(verdict(&Facts { image: Some(&still), ..all }), (Verdict::Unverified, vec!["image_still"]));
        let margins = ImageCheck { result: ImageResult::Margins, margins: [0, 40, 0, 40], ..reaches };
        assert_eq!(verdict(&Facts { image: Some(&margins), ..all }), (Verdict::Unverified, vec!["image_margins"]));
        // a check made on frames of another size tells nothing of these
        let other = ImageCheck { size: (1790, 1024), ..reaches };
        assert_eq!(verdict(&Facts { image: Some(&other), ..all }), (Verdict::Unverified, vec!["image_not_run"]));
        // black edges in the page, a row missing, the frame read of another size, the window maximised
        let bars = page_check(&page(1440.0, 1080.0, 0.0, 0.0, 960.0, 540.0, "contain"));
        assert_eq!(verdict(&Facts { page: Some(&bars), ..all }).1, vec!["page_bars"]);
        let short = Placed { missing: 1, h: 1079, ..p };
        assert!(verdict(&Facts { crop: Some(&short), ..all }).1.contains(&"rows_missing"));
        assert!(verdict(&Facts { reader: Some((1919, 1080)), ..all }).1.contains(&"reader_size"));
        let max = WinState { maximized: true, ..ws((2560, 1460)) };
        assert_eq!(verdict(&Facts { window: Some(&max), ..all }).0, Verdict::Problem);
        // the part chosen in Source in use, not this copy's cut
        assert!(verdict(&Facts { in_effect: false, ..all }).1.contains(&"no_crop"));
        // off: the app's own way, nothing to say
        assert_eq!(verdict(&Facts { on: false, ..all }), (Verdict::Off, vec![]));
    }

    #[test]
    fn fork_picture_counts_a_change_of_the_cut_only_when_it_changes() {
        // the capture asks every second, and on each frame of a new size: the same cut is no change
        let mut st = State::new();
        let p = Placed { x: 2, y: 58, w: 1920, h: 1080, missing: 0, kind: FrameKind::Window };
        for _ in 0..3600 {
            st.set_crop(p, (1924, 1140));
        }
        assert_eq!(st.changes.crop, 1);
        assert_eq!(st.crop_for((1924, 1140)), Some(p.crop((1924, 1140))));
        assert_eq!(st.crop_for((2564, 1580)), None, "no cut of this copy's for a frame of another size");
        // the window at another size and back: two changes, no more
        let q = Placed { x: 2, y: 58, w: 2560, h: 1520, ..p };
        st.set_crop(q, (2564, 1580));
        st.set_crop(p, (1924, 1140));
        assert_eq!(st.changes.crop, 3);
    }

    #[test]
    fn fork_picture_only_cuts_the_apps_own_frames() {
        // another capture's frames (the still for choosing a part: a Shared of its own) are never cut here
        let main = Shared::default();
        let other = Shared::default();
        MAIN.store(&main as *const Shared as usize, Ordering::Relaxed);
        assert!(is_main(&main) && !is_main(&other));
        ACTIVE.store(true, Ordering::Relaxed);
        note_raw(&other, 1924, 1140);
        assert!(other.source_crop.lock().unwrap().is_none());
        ACTIVE.store(false, Ordering::Relaxed);
        // switched off, the part chosen in Source is the capture's, as the app does
        let saved = Some([0.1, 0.1, 0.8, 0.8]);
        assert_eq!(source_crop(&main, "Some other window", saved), saved);
        assert!(!ACTIVE.load(Ordering::Relaxed));
        MAIN.store(0, Ordering::Relaxed);
    }
}

/// The cut found in a real window's real capture, as the app takes it (Windows Graphics Capture, its title
/// bar left on or taken off by the capture library as the screen's scale goes): run by the Windows build.
#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Graphics::Gdi::CreateSolidBrush;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, RegisterClassW, TranslateMessage, WINDOW_EX_STYLE, WNDCLASSW,
        WS_OVERLAPPEDWINDOW, WS_VISIBLE,
    };
    use windows::core::{HSTRING, w};

    extern "system" fn window_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        unsafe { DefWindowProcW(h, m, wp, lp) }
    }

    /// A window painted magenta inside, its frame and title bar not: the cut is the magenta, to the pixel.
    #[test]
    fn fork_picture_cut_is_a_real_windows_inner_area_to_the_pixel() {
        unsafe {
            let module = GetModuleHandleW(None).expect("the module");
            let class = w!("vit-fork-picture-test");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: module.into(),
                lpszClassName: class,
                hbrBackground: CreateSolidBrush(COLORREF(0x00FF_00FF)),
                ..Default::default()
            };
            RegisterClassW(&wc);
            let title = "VIT fork picture test 7f3a";
            let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), class, &HSTRING::from(title), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 100, 100, 660, 420, None, None, Some(module.into()), None)
                .expect("a window");
            // the capture on a thread of its own; this one runs the window's messages (it paints itself)
            let t = title.to_string();
            let grab = std::thread::spawn(move || crate::capture::grab_once(&t));
            // (the capture asks Windows for borderless capture first: up to 3 s; then up to 5 s for a frame)
            let end = Instant::now() + Duration::from_secs(20);
            let mut msg = MSG::default();
            while !grab.is_finished() && Instant::now() < end {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            let g = platform::geometry(hwnd.0 as isize).expect("its measures");
            let frame = if grab.is_finished() { grab.join().ok() } else { None };
            let _ = DestroyWindow(hwnd);
            let Some(Ok(f)) = frame else {
                eprintln!("skipped: no window capture in this session");
                return;
            };
            let p = place((f.w, f.h), g.bounds, g.client).unwrap_or_else(|e| panic!("{e}: a frame of {}x{}, the window's frame {:?}, its inner area {:?}", f.w, f.h, g.bounds, g.client));
            eprintln!("the cut {p:?} in a frame of {}x{} (the window's frame {:?}, its inner area {:?})", f.w, f.h, g.bounds, g.client);
            let magenta = |x: u32, y: u32| {
                let i = ((y * f.w + x) * 4) as usize;
                f.rgba[i] > 200 && f.rgba[i + 1] < 60 && f.rgba[i + 2] > 200
            };
            let (mx, my) = (p.x + p.w / 2, p.y + p.h / 2);
            // inside the cut, at each of its edges and its middle: the inner area
            for (x, y) in [(p.x, my), (p.x + p.w - 1, my), (mx, p.y), (mx, p.y + p.h - 1), (mx, my)] {
                assert!(magenta(x, y), "inside the cut at ({x}, {y}): {p:?} in {}x{}", f.w, f.h);
            }
            // right outside it: the window's frame or title bar
            if p.x > 0 {
                assert!(!magenta(p.x - 1, my), "left of the cut");
            }
            if p.y > 0 {
                assert!(!magenta(mx, p.y - 1), "above the cut");
            }
            if p.x + p.w < f.w {
                assert!(!magenta(p.x + p.w, my), "right of the cut");
            }
            if p.y + p.h < f.h {
                assert!(!magenta(mx, p.y + p.h), "below the cut");
            }
            // and the app's crop of it is those very pixels
            if let Some(c) = p.crop((f.w, f.h)) {
                assert_eq!(crate::capture::crop_px(f.w, f.h, c), (p.x, p.y, p.w, p.h));
            }
        }
    }
}
