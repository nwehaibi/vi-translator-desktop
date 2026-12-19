//! The phone on Xbox, over 2.0.3's own phone (read whole, `engine.rs` `phone_whole`; see FORK.md: "الهاتف على Xbox
//! (2.0.3)"), while this copy's Xbox fixes are on (`xbox_pages::fixes`). Each fix from something measured, and none of
//! them changes the original's reading of a phone it takes for one:
//!
//! - **"BACK" alone makes a phone only of a light shaped like a phone's screen.** 2.0.3 takes a light found where a
//!   phone may be for a phone when the buttons at the bottom right are a phone's ("SCROLL", "SEND", "OPTIONS",
//!   "VIEW COMMENTS", "SELECT" with "BACK") or "BACK" alone (a short chat has no "SCROLL"). But "BACK" is in many of
//!   the game's own pages on an Xbox — a vehicle's card ("SCRAP", "BACK"), the stash ("AMOUNT", "DEPOSIT", "BACK"),
//!   a vehicle's registration ("REGISTERED", "BACK") — and with a vehicle's card up, the sky and the trees down the
//!   picture's left side were found as a "screen" (90–94 % of the picture's height, 2.4 times as tall as wide), in 4
//!   of the case's 23 frames: a phone for 2.0.3, its whole-screen PaddleOCR read on the reading's thread, the message
//!   bubble's search off and the subtitles' stack held short while it was "up". With "BACK" alone, the light must be
//!   shaped like a phone's screen: at most `TALLEST` times as tall as wide.
//! - **A screen 2.0.3's surest search finds is a phone with a word read on its buttons, a phone's or not.** 2.0.3 wants
//!   the phone's buttons read as a phone's for every light it finds, by the system's reader; where it didn't make them
//!   out, no phone — 1.6.5 took such a screen for one without them. Shaped like a phone's screen, with its detail,
//!   found by `find_screen` itself, and a word read where its buttons are: a phone (`sure_screen`). Nothing read there:
//!   no phone (the sky through a garage, a wall, a vehicle's card over the minimap: 12-18).
//! - **A message's notice as narrow as its words.** The game's notice of a message sent at the picture's bottom right
//!   (the sender's picture and name, "✓✓", the message — "Jason ✓✓ / Package dropped" — and under it a box with the
//!   one it went to, "→ Brian") is as wide as its words: 0.113 to 0.119 of the picture for a short one, where 2.0.3's
//!   bubble (chat.rs `find_bubble`) is 0.13 at the least, so it was never found. Its blue-grey on an Xbox's stream
//!   (its lowest channel ~145, its channels 26 apart for half its pixels) is just outside both of 2.0.3's lights (a
//!   grey's channels within 25; a tint from 152 up), so with the frames' scene behind it the box was found too empty
//!   in a quarter of them; and in its first frames the box under it ("→ Brian") is joined to it by its tail, one
//!   box with both. With the fixes on: `NARROWEST` at the least, a grey's channels within `GREY_SPREAD`, and the box
//!   under a bubble cut off it (`bubble_alone`).
//! - **A map pin's card scrolled up under the chat's bar.** 2.0.3 takes a short line under the chat's bar for the bar's
//!   note ("3 Members", under a group's names), a label the TV doesn't draw: case 03's "Pelican Valley" — the place
//!   Donnie sent, its pin before it — was dropped, or read as a message where it was a little off the bar's middle.
//!   Well under the bar's name, with a colourful icon before its words: a card (`pin_under_the_bar`).
//! - **The chat's name and picture on the TV, its bubbles clear of the dialogue and whole.** 2.0.3's reading of the
//!   phone whole draws its bubbles alone (its title emptied); its other path, the pieces, has the header's picture.
//!   Found and cut out here as that path does (`chat_header`), drawn over the bubbles with the chat's name — the name
//!   alone where there's no picture to be found. And the TV page's bubbles (web/common.js `forkPhoneMakeWay`) kept
//!   above the dialogue's line under them and fitted whole: 2.0.3's fit, measured by `scrollHeight` on a column set at
//!   its bottom, doesn't count what's over its top — a long chat's oldest bubbles were cut off unseen, and the column
//!   ran over the subtitles below it. None of the phone's messages is left out: its letters smaller down to a size
//!   that stays clear, then the column taller and wider, and only then smaller still.
//! - **A phone through a soft stream, not the pause menu's blur.** 2.0.3 reads on a light only with
//!   `phone_read::DETAIL_MIN` of detail (0.018) — the phone behind the pause menu is a blur, 0.00 — and so drops a real
//!   phone in a soft stream's frames: a key frame at a low rate, the hand's sway, a 720p stream drawn in a bigger
//!   window (in that one, no frame of three of the session's four chats reached it: no phone at all). The two are far
//!   apart: the blur 0.000064 at the most, a soft stream's phone 0.0010 at the least (`SOFT_MIN` says where measured).
//!   With the fixes on, a light between `SOFT_MIN` and 2.0.3's least is read on (`detail_ok`) — a phone up now, its
//!   buttons deciding as in any frame; none, the phone's own among them (`PHONE_OWN`, `soft_phone`).

use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::contain::{self, Part};
use super::xbox_pages;

/// The most a phone's screen is as tall as wide (its box as found, frame pixels). 2.0.3 says its screen is "1.6–1.7
/// times as tall as wide" (phone.rs `find_screen_as`, which takes 1.25 at the least, for a tilt or a scroll — a tilt
/// makes its box wider, never taller). As found in every picture of a phone this copy has (the 20 cases' 93 frames
/// with a phone, the user's earlier screenshots, the stream at 720p to 1440p and six compressions): 1.46 to 1.73. And
/// every light shaped otherwise that 2.0.3's search found where there was no phone: 2.07 to 2.59 (a wall beside a
/// door, the pause menu's side panel, a sign, the sky down the picture's side) — or wider than a screen (1.27, 1.29),
/// which 2.0.3's own detail check turns down. Half way between the two.
pub const TALLEST: f64 = 1.9;

/// A light found where a phone may be, shaped like a phone's screen: at most `TALLEST` times as tall as wide.
pub fn screen_shaped(screen: (u32, u32, u32, u32)) -> bool {
    screen.2 > 0 && screen.3 as f64 <= screen.2 as f64 * TALLEST
}

/// 2.0.3's decision that the light found is a phone (`original`: its buttons a phone's, or "BACK" among them), as it is
/// unless the fixes are on and
/// - "BACK" alone made it one of a light not shaped like a phone's screen: no phone (logged, `phone_refused`);
/// - its buttons weren't read as a phone's, where 2.0.3's surest search finds a phone's screen and a word was read on
///   them (`sure_screen`): a phone (logged, `phone_sure`; with nothing read there, `phone_refused`).
///
/// - its detail under 2.0.3's least (`detail`, a soft stream's frame let through by `detail_ok`): `soft_phone` decides.
///
/// `f`: the frame the light was found in (its detail already checked: `detail_ok`). `up`: a phone up now (`detail_ok`).
pub fn is_phone(original: bool, buttons: &[((u32, u32, u32, u32), String)], screen: (u32, u32, u32, u32), f: &crate::frame::FrameData, detail: f64, up: bool) -> bool {
    if !xbox_pages::fixes() {
        return original;
    }
    if detail < crate::phone_read::DETAIL_MIN {
        return contain::run(Part::Phone, || false, || soft_phone(original, buttons, screen, detail, up));
    }
    if !original {
        return contain::run(Part::Phone, || false, || sure_screen(buttons, screen, f));
    }
    contain::run(Part::Phone, || original, || {
        if crate::phone::phone_buttons(buttons) || screen_shaped(screen) {
            return true;
        }
        super::linelog::emit(
            "phone_refused",
            serde_json::json!({
                "why": "back_alone_not_a_screen",
                "screen": [screen.0, screen.1, screen.2, screen.3],
                "tall": ((screen.3 as f64 / screen.2.max(1) as f64) * 100.0).round() / 100.0,
                "buttons": buttons.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>(),
            }),
        );
        false
    })
}

/// A light found where a phone may be, its buttons not read as a phone's: still a phone when it's shaped like a phone's
/// screen (`screen_shaped`) and 2.0.3's surest search (phone.rs `find_screen`: the largest bright, colourless region
/// shaped like a phone held upright, filled for the most part — the first of `find_phone`'s searches) finds it, most
/// of it the same box. As 1.6.5 took a screen it found so, with no buttons read; 2.0.3 wants them for every light.
///
/// The buttons are read by the system's reader (Windows' own on Windows). The words are clear on the picture, but a
/// reader may not make them out: Linux's (Tesseract), in this copy's tests, read the gravel round them as letters —
/// "SS", "TS DYNA", "BET PD BIC", "SEQ SCROLL", "AO MBACK", "NTS / BACK BACK" — in a phone held 2 and 3 degrees
/// tilted (the whole picture turned, its buttons with it), the stream made 720p and back, two of six compressions of
/// it, and a screenshot; 2.0.3 had no phone in any (1.6.5 one in each). PaddleOCR read them all. Windows' read every
/// one the TV was sent in the user's session of 1 December (43 of 43, a chat, a profile, a chat with "SEND").
/// Measured on every picture this copy has (the 20 cases' 462 frames, 133 earlier pictures, 10 made of a phone's):
/// 6 phones more, and no light that isn't one — the lights found where there was no phone are 2.0.3's later, looser
/// searches (cases 06, 08, 14), not shaped like a screen (case 20, 2.36 to 2.46 times as tall as wide), or with too
/// little detail on them (a lit wall, a menu: 0.002, 0.007), which 2.0.3 turns down before this.
///
/// And a word read where its buttons are (`a_word_read`): with nothing read there, no phone. In the user's session of
/// 18 December this took 11 lights for a phone, none of them one — the sky through a garage, a wall, a vehicle's card
/// over the minimap ("JASON'S '55 STANIER") — with nothing read on their buttons, and three of them started a whole
/// screen's read with PaddleOCR (1.15–1.25 s, the reading held up behind it: a line of dialogue hidden 1.75 s late).
/// Every phone it took on 12 December had a word read there ("REMINDERS", "SELECT", "EXIT", 17 of 17); the four
/// frames there with nothing read were a phone coming up, taken by its words one read of its buttons later (0.41 to
/// 0.78 s; a phone with nothing read on it is nothing on the TV), and two more were a light moving across the scene.
fn sure_screen(buttons: &[((u32, u32, u32, u32), String)], screen: (u32, u32, u32, u32), f: &crate::frame::FrameData) -> bool {
    let read = a_word_read(buttons);
    // (nothing read: no phone, its search not run — but for the measurement log, to tell where it would have been one)
    if !read && !super::linelog::on() {
        return false;
    }
    if !screen_shaped(screen) {
        return false;
    }
    let Some(sure) = crate::phone::find_screen(&f.rgba, f.w, f.h) else { return false };
    if !mostly_same(sure, screen) {
        return false;
    }
    super::linelog::emit(
        if read { "phone_sure" } else { "phone_refused" },
        serde_json::json!({
            "why": if read { "sure_screen_buttons_unread" } else { "sure_screen_nothing_read" },
            "screen": [screen.0, screen.1, screen.2, screen.3],
            "tall": ((screen.3 as f64 / screen.2.max(1) as f64) * 100.0).round() / 100.0,
            "buttons": buttons.iter().map(|(_, t)| super::linelog::excerpt(t)).collect::<Vec<_>>(),
        }),
    );
    read
}

/// A word read where a phone's buttons are: two letters at the least. Each of a phone's buttons has a word of more
/// ("BACK", "SELECT", "EXIT", "SCROLL", "REMINDERS"), and so did each of Tesseract's misreadings of them that
/// `sure_screen` took for a phone in this copy's tests ("SS", "TS DYNA", "BET PD BIC", "NTS / BACK BACK",
/// "SEQ SCROLL"); a mark read off a scene ("|", "1", "-") is none.
fn a_word_read(buttons: &[((u32, u32, u32, u32), String)]) -> bool {
    buttons.iter().any(|(_, t)| t.split_whitespace().any(|w| w.chars().filter(|c| c.is_alphabetic()).count() >= 2))
}

/// Two boxes most of the smaller one in both (eight tenths): the screen as found now and as made steady (phone.rs
/// `steady_screen` keeps the last box while a smaller one inside it is found).
fn mostly_same(a: (u32, u32, u32, u32), b: (u32, u32, u32, u32)) -> bool {
    let (x0, y0) = (a.0.max(b.0) as u64, a.1.max(b.1) as u64);
    let (x1, y1) = ((a.0 as u64 + a.2 as u64).min(b.0 as u64 + b.2 as u64), (a.1 as u64 + a.3 as u64).min(b.1 as u64 + b.3 as u64));
    let smaller = (a.2 as u64 * a.3 as u64).min(b.2 as u64 * b.3 as u64);
    x1 > x0 && y1 > y0 && smaller > 0 && (x1 - x0) * (y1 - y0) * 10 >= smaller * 8
}

/// The least detail (`phone_read::sig`) of a light read on as a phone with the fixes on (`detail_ok`): under it, the
/// blur behind the pause menu. Measured on the user's session of 1 December (four chats, a profile: 73 pictures of a
/// phone) and pictures made of them:
/// - the blur behind the pause menu: 0 in the session's own three frames of it; 0.000064 at the most in 730 made — each
///   phone blurred as the menu does, by 2 to 8 pixels, dimmed or not;
/// - a real phone through a stream: 0.0041 at the least in the app's own player (1080p at 2 Mbps, its key frame; 720p
///   streams' frames, as it hands them over, 0.0061), 0.0010 in a 720p stream at 1.5 Mbps drawn in a 1080p window (its
///   key frame) — where 2.0.3's 0.018 wasn't reached by a single frame of three of the four chats;
/// - lights that aren't a phone, as low as a soft phone's: a menu's panel 0.0023, a lit facade 0.0067, a dim wall
///   0.0022 to 0.0118. Their buttons decide (`soft_phone`).
///
/// Between the blur and the stream, as far from each (four and a half times over the blur, three and a half under the
/// stream). Softer pictures than any stream makes — a blur of 1.5 pixels over the whole picture, a 432p one drawn at
/// 1080p — can be as low as the blur: not read, as 2.0.3 has them. VI_FORK_PHONE_SOFT sets another, to compare
/// (2.0.3's 0.018 or more: none of this).
pub const SOFT_MIN: f64 = 0.0003;

fn soft_min() -> f64 {
    static SET: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *SET.get_or_init(|| std::env::var("VI_FORK_PHONE_SOFT").ok().and_then(|v| v.parse().ok()).unwrap_or(SOFT_MIN))
}

/// The time the phone's read whole took on the reading's thread, not counted as the phone put away. 2.0.3 takes a
/// phone not seen for 3 s, or without its buttons for 3 s, for one put away and raised again: read and placed anew,
/// the reading on its way let go (`engine.rs` `phone_whole`). Its "seen" is the start of the pass that saw it, and
/// that pass read the phone too, in one go — so a read of 3 s or more (PaddleOCR on a slow computer) came back to a
/// phone taken for raised again: each reading let go before it was shown, read anew, let go again — the phone never
/// translated with PaddleOCR, in the player's own test (with the system's reader, a tenth of a second, it was). With
/// the fixes on: how long it took, for the phone's "seen" and "buttons seen" to move on by — the 3 s, and the 0.7 s
/// a phone missed in a frame is held, counted from the read's end, as they are from its start on a fast computer;
/// none with them off, or with VI_FORK_PHONE_READ_TIME=original (to compare: 2.0.3's own).
pub fn reader_time(took: Duration) -> Option<Duration> {
    slow_reader_fixes().then_some(took)
}

/// Is the phone to be read again in this pass? Not, with the fixes on, in the pass a reading came in or went up (one
/// held back for `SHOWN_FOR`): 2.0.3 puts what's shown on the TV at the end of the pass, after the phone's read — and
/// the read is due again by then (2.5 s since the last was asked for, a slow computer's read longer than that), so a
/// reading that came waited for the whole of the next read before it was shown: in this copy's test with PaddleOCR
/// three times as slow as here, the chat's first reading came 5.0 s after the phone was up and went to the TV at 8.5 s,
/// when the next one was done — the phone had been put away at 7.2 s. Shown now, the phone read in the next pass.
/// (`shown_changed`: what's shown isn't what it was when the pass began.)
pub fn read_now(shown_changed: bool) -> bool {
    !(shown_changed && slow_reader_fixes())
}

/// `reader_time` and `read_now` on: the Xbox layer's fixes on, and not VI_FORK_PHONE_READ_TIME=original (to compare:
/// 2.0.3's own).
fn slow_reader_fixes() -> bool {
    static ORIGINAL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let original = *ORIGINAL.get_or_init(|| std::env::var("VI_FORK_PHONE_READ_TIME").is_ok_and(|v| v == "original"));
    xbox_pages::fixes() && !original
}

/// The phone's own buttons — a chat's "SCROLL", "SEND"; a post's "OPTIONS", "VIEW COMMENTS"; a profile's "VIEW BIO" —
/// which no other page of the game has: a phone first found in a soft frame wants one (`soft_phone`). Not "SELECT"
/// and "BACK", 2.0.3's other phone: they're the pause menu's too ("SELECT BACK" under it in the session's case 06), and
/// a chat list isn't read.
pub const PHONE_OWN: [&str; 5] = ["SCROLL", "SEND", "OPTIONS", "VIEW COMMENTS", "VIEW BIO"];

/// The light found read on (engine.rs `phone_whole`): 2.0.3's `detail >= phone_read::DETAIL_MIN`, as it is unless the
/// fixes are on and its detail is under that but `SOFT_MIN` at the least — a soft stream's frame, not the pause menu's
/// blur:
/// - a phone up now (`up`: seen in the last 0.7 s, as 2.0.3 holds one over frames it misses): read on, its buttons
///   deciding as in a frame with its detail (`is_phone`);
/// - none: its buttons read, no more than once in 0.3 s (as 2.0.3 reads a phone's that's up: a soft light that isn't a
///   phone isn't read every frame) — a phone with the phone's own among them (`is_phone`).
pub fn detail_ok(detail: f64, up: bool) -> bool {
    if detail >= crate::phone_read::DETAIL_MIN {
        return true;
    }
    if !xbox_pages::fixes() || detail < soft_min() {
        return false;
    }
    up || contain::run(Part::Phone, || false, || {
        static TRIED: Mutex<Option<Instant>> = Mutex::new(None);
        let mut tried = TRIED.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        let due = soft_due(*tried, now);
        if due {
            *tried = Some(now);
        }
        due
    })
}

/// A soft light's buttons read again (`detail_ok`, no phone up): none read yet, or 0.3 s ago.
fn soft_due(last: Option<Instant>, now: Instant) -> bool {
    last.is_none_or(|t| now.saturating_duration_since(t) >= Duration::from_millis(300))
}

/// A light found in a soft frame (`detail_ok`), its buttons read: a phone when it's shaped like a phone's screen
/// (`screen_shaped`) and
/// - one is up: its buttons as 2.0.3 takes them (`original`), the phone going on;
/// - none is: the phone's own among them (`PHONE_OWN`).
///
/// Not the surest search's word (`sure_screen`): a light with no text on it is as low as a soft phone. Logged
/// (`phone_soft`) either way.
fn soft_phone(original: bool, buttons: &[((u32, u32, u32, u32), String)], screen: (u32, u32, u32, u32), detail: f64, up: bool) -> bool {
    let own = buttons.iter().any(|(_, t)| PHONE_OWN.contains(&t.as_str()));
    let taken = screen_shaped(screen) && if up { original } else { own };
    super::linelog::emit(
        "phone_soft",
        serde_json::json!({
            "detail": (detail * 1e6).round() / 1e6,
            "up": up,
            "taken": taken,
            "screen": [screen.0, screen.1, screen.2, screen.3],
            "tall": ((screen.3 as f64 / screen.2.max(1) as f64) * 100.0).round() / 100.0,
            "buttons": buttons.iter().map(|(_, t)| super::linelog::excerpt(t)).collect::<Vec<_>>(),
        }),
    );
    taken
}

/// The narrowest a message's bubble is with the fixes on, in hundredths of the picture's width (2.0.3's: 13): the
/// notice of a short message sent ("Package dropped": 0.113 to 0.119 on the stream), with room for a shorter one.
pub const NARROWEST: u32 = 9;

/// The least a bubble narrower than 2.0.3's is tall, in hundredths of the picture's height: two rows, the sender's
/// picture and name over the message (0.094 on the stream). Not a box with one row in it, as the one under a message
/// sent with the one it went to ("→ Brian": 0.044 to 0.05 tall, 0.087 wide, its width the name's), 2.0.3's own
/// shortest bubble (0.05) — half way between the two.
pub const NARROW_SHORTEST: u32 = 7;

/// How far apart a bubble's grey's channels may be: 2.0.3's own, or with the fixes on, a message sent's blue-grey on
/// an Xbox's stream. Of its pixels in the case's 16 frames it was found in alone (74,982 light ones): 81.3 % within
/// 2.0.3's 25, 95.5 % within 26, 98.6 % within 28, 99.0 % within 30. It's see-through: over a scene in colour, its
/// channels further apart.
pub const GREY_SPREAD: u8 = 30;

/// A light region found where a message's bubble is (chat.rs `find_bubble`, `bw` × `bh` in a picture `fw` × `fh`)
/// wide enough for one: as 2.0.3 has it (0.13 of the picture's width), or with the fixes on, narrower down to
/// `NARROWEST` when it's two rows tall (`NARROW_SHORTEST`).
pub fn bubble_wide_enough(bw: u32, bh: u32, fw: u32, fh: u32) -> bool {
    let original = bw * 100 >= fw * 13;
    if original || !xbox_pages::fixes() {
        return original;
    }
    bw * 100 >= fw * NARROWEST && bh * 100 >= fh * NARROW_SHORTEST
}

/// How far apart a bubble's grey's channels may be (chat.rs `light`).
pub fn bubble_grey_spread(original: u8) -> u8 {
    if xbox_pages::fixes() { GREY_SPREAD } else { original }
}

/// A light pixel of a bubble, as chat.rs `light` takes one (its levels on the stream and its grey's spread).
fn bubble_px_light(p: [u8; 3]) -> bool {
    let (lo, hi) = (*p.iter().min().unwrap(), *p.iter().max().unwrap());
    let (grey, tinted) = xbox_pages::bubble_light(140, 195);
    (lo >= grey && hi - lo <= bubble_grey_spread(25)) || (lo >= tinted && hi - lo <= 60)
}

/// A bubble's box (chat.rs `find_bubble`) without a box under it joined to it: the notice of a message sent has the
/// one it went to in a box under it ("→ Brian"), joined to it by the bubble's tail in its first frames, one box with
/// both — and the reading of both, "Package dropped Brian". Cut at the first band of rows across it, a bubble's
/// height down at the least, where its left edge isn't (the scene between the two: the bubble's own rows have its
/// light down their left edge, beside its words and picture) and there's little light across, when under that band
/// there's another light box. The box as it is otherwise (a bubble on its own, a box too short for two), and with the
/// fixes off.
pub fn bubble_alone(rgba: &[u8], fw: u32, fh: u32, rect: (u32, u32, u32, u32)) -> (u32, u32, u32, u32) {
    if !xbox_pages::fixes() {
        return rect;
    }
    contain::run(Part::Phone, || rect, || cut_off_below(rgba, fw, fh, rect).unwrap_or(rect))
}

fn cut_off_below(rgba: &[u8], fw: u32, fh: u32, rect: (u32, u32, u32, u32)) -> Option<(u32, u32, u32, u32)> {
    let (x, y, w, h) = rect;
    // (2.0.3's shortest bubble; a box with two in it is taller than two of them)
    let shortest = fh * 5 / 100;
    if w < 20 || h < shortest * 2 || x + w > fw || y + h > fh || rgba.len() < (fw * fh * 4) as usize {
        return None;
    }
    let edge = (w / 10).max(4);
    let light = |xx: u32, yy: u32| {
        let i = ((yy * fw + xx) * 4) as usize;
        bubble_px_light([rgba[i], rgba[i + 1], rgba[i + 2]])
    };
    // (a row's light down the box's left edge and across it)
    let row = |yy: u32| {
        let left = (x..x + edge).filter(|&xx| light(xx, yy)).count() as f64 / edge as f64;
        let all = (x..x + w).step_by(2).filter(|&xx| light(xx, yy)).count() as f64 / w.div_ceil(2) as f64;
        (left, all)
    };
    let band = (fh / 360).max(2);
    let mut run = 0;
    let mut cut = None;
    for yy in y + shortest..y + h {
        let (left, all) = row(yy);
        if left < 0.2 && all < 0.35 {
            run += 1;
            if run >= band {
                cut = Some(yy + 1 - run);
                break;
            }
        } else {
            run = 0;
        }
    }
    let cut = cut?;
    // another light box under the band: rows with light across, 0.03 of the picture's height at the least
    let below = (cut..y + h).filter(|&yy| row(yy).1 >= 0.35).count() as u32;
    (below * 100 >= fh * 3).then_some((x, y, w, cut - y))
}

/// How far under the chat's bar's own line (its name) the first piece scrolled up to the bar is, at the least, for a map
/// pin's card: in lines' heights (the reading's middle one), middle to middle. The bar's note is just under its name —
/// "3 Members", 1.1 in the original's own test; "Pelican Valley", the card under Donnie's bar in case 03, 2.45 to 2.56 in
/// its 23 frames (a social page's count under its name, "392" in case 05, 2.6 to 2.7: told apart by its icon).
pub const UNDER_THE_BAR: f64 = 1.8;

/// An attachment's icon just before its words: its colour's channels at least this far apart (`Shot::ink` over the
/// icon's place, as on white). The map pin's teal in case 03: 128 to 146, in all 23 frames; before every other line
/// read in the 106 frames with a phone (the 20 cases', the earlier pictures'), a bar's, a count's, a message's start:
/// at most 20 — but a reply's own blue box (135), a social page's orange (138) and a sender's picture, none of them a
/// line under the bar.
pub const ICON_SPREAD: i32 = 60;

/// 2.0.3's decision on the first piece under a chat's bar (`phone_read::page`): the bar's note ("3 Members") — a label,
/// which the TV doesn't draw — unless its words are "Map Pin …". As it is, unless the fixes are on and it's a map pin's
/// card scrolled up to the bar, its bubble's top under it (case 03: Donnie's "Pelican Valley", the pin before it): well
/// under the bar's name (`UNDER_THE_BAR`), a place's name (a few words, each starting with a capital or a digit, no
/// sentence's end), a colourful icon just before its words (`ICON_SPREAD`) that isn't an emoji found there. Then a
/// card, at any place across the bar: 2.0.3 took it for the bar's note in 14 of the case's 23 frames and, where its
/// middle was a little further from the name's (1.5 lines' heights), for a message — "Pelican Valley" translated as
/// words — in the 9 others.
pub fn pin_under_the_bar(bar: &crate::ocr::TextLine, line: &crate::ocr::TextLine, h: f64, ink: &dyn Fn(&crate::ocr::TextLine) -> String, emojis: &[Option<crate::phone_read::EmojiAt>]) -> bool {
    if !xbox_pages::fixes() {
        return false;
    }
    contain::run(Part::Phone, || false, || is_pin_under_the_bar(bar, line, h, ink, emojis))
}

fn is_pin_under_the_bar(bar: &crate::ocr::TextLine, l: &crate::ocr::TextLine, h: f64, ink: &dyn Fn(&crate::ocr::TextLine) -> String, emojis: &[Option<crate::phone_read::EmojiAt>]) -> bool {
    let mid = |l: &crate::ocr::TextLine| (l.l[1] + l.r[1]) / 2.0;
    let t = l.t.trim().trim_start_matches(['•', ' ']);
    let words = t.split_whitespace().count();
    let a_name = (1..=5).contains(&words) && t.split_whitespace().all(|w| w.starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit())) && !t.ends_with(['.', '?', '!', ',', ';', ':', '…']);
    if !(a_name && h > 0.0 && l.h > 0.0 && mid(l) - mid(bar) >= UNDER_THE_BAR * h) {
        return false;
    }
    // the icon's place: from 1.6 to 0.4 of the line's height before its words, along its slant (the phone tilted)
    let slant = (l.r[1] - l.l[1]) / (l.r[0] - l.l[0]).max(1.0);
    let at = |x: f64| [x, l.l[1] + slant * (x - l.l[0])];
    let (from, to) = (l.l[0] - 1.6 * l.h, l.l[0] - 0.4 * l.h);
    // (an emoji there: a message's start, not an attachment's icon)
    let (top, bottom) = (l.l[1].min(l.r[1]) - l.h, l.l[1].max(l.r[1]) + l.h);
    if emojis.iter().flatten().any(|e| e.x < to && e.x + e.w > from && e.y < bottom && e.y + e.h > top) {
        return false;
    }
    let c = ink(&crate::ocr::TextLine { t: String::new(), l: at(from), r: at(to), h: l.h });
    let v = |i: usize| i32::from_str_radix(c.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0);
    let (r, g, b) = (v(1), v(3), v(5));
    c.len() == 7 && r.max(g).max(b) - r.min(g).min(b) >= ICON_SPREAD
}

/// The lines read off the phone, kept for `chat_picture` (the reading takes them): on an Xbox with the fixes on only.
pub fn lines_for_the_picture(lines: &[crate::ocr::TextLine]) -> Vec<crate::ocr::TextLine> {
    if xbox_pages::fixes() { lines.to_vec() } else { Vec::new() }
}

/// This copy's part in a phone's reading for the TV, on an Xbox with the fixes on (None else: 2.0.3's own drawing):
/// `{"header": …}`, the chat's header (`chat_header`) or null — and, there at all, the TV page's bubbles kept clear of
/// the dialogue's line under them and fitted whole (web/common.js `forkPhoneMakeWay`).
pub fn tv_phone(f: &crate::frame::FrameData, scr: (u32, u32, u32, u32), shot: &crate::phone_read::Shot, lines: &[crate::ocr::TextLine], title: &str, lang: &str) -> Option<serde_json::Value> {
    if !xbox_pages::fixes() {
        return None;
    }
    Some(serde_json::json!({ "header": chat_header(f, scr, shot, lines, title, lang) }))
}

/// The chat's header for the TV — its name, and its picture as the phone's bar shows it at its end (a contact's, a
/// group's) when there's one: `{"name", "picture"}`, the picture a PNG "data:" URL 56 px tall or null. 2.0.3's reading
/// of the phone whole draws neither (its TV draws the bubbles alone, its title emptied), where its other path — the
/// pieces — has the header's picture (phone.rs `disk_from`, going right from the chat's name, and `part_png`): found
/// and cut out here as it does, and the name written as 2.0.3 writes the speakers' (and its emptied title's:
/// `speaker::name_in`). On an Xbox with the fixes on, for a chat: a name in the bar (2.0.3's reading's title: a few
/// words, no sentence's end — phone_read.rs `page`), not a social page's ("@…"). The name with no picture too: one
/// not found (a picture as light as the bar, a chat with none) is no reason to leave out who the chat is with.
pub fn chat_header(f: &crate::frame::FrameData, scr: (u32, u32, u32, u32), shot: &crate::phone_read::Shot, lines: &[crate::ocr::TextLine], title: &str, lang: &str) -> Option<serde_json::Value> {
    if !xbox_pages::fixes() {
        return None;
    }
    let bare = title.trim().trim_end_matches(['…', '.']).trim();
    if bare.is_empty() || bare.starts_with('@') {
        return None;
    }
    let picture = chat_picture(f, scr, shot, lines, title);
    // (a group's chat is its people's names, each written as the speakers' are — "Moses Watkins, Jason, L…": as
    // 2.0.3's own phone_page does its title, before emptying it)
    let name = title
        .split(',')
        .map(|n| n.trim())
        .filter(|n| !n.is_empty())
        .map(|n| match n.strip_suffix('…') {
            Some(cut) => format!("{}…", crate::speaker::name_in(lang, cut, None)),
            None => crate::speaker::name_in(lang, n, None),
        })
        .collect::<Vec<_>>()
        .join(if crate::langs::get(lang).rtl { "، " } else { ", " });
    Some(serde_json::json!({ "name": name, "picture": picture }))
}

/// The chat's picture alone (`chat_header`'s): on an Xbox with the fixes on, when there's a round one at the bar's end.
pub fn chat_picture(f: &crate::frame::FrameData, scr: (u32, u32, u32, u32), shot: &crate::phone_read::Shot, lines: &[crate::ocr::TextLine], title: &str) -> Option<String> {
    if !xbox_pages::fixes() || lines.is_empty() {
        return None;
    }
    contain::run(Part::Phone, || None, || picture_at_the_bar(f, scr, shot, lines, title))
}

fn picture_at_the_bar(f: &crate::frame::FrameData, scr: (u32, u32, u32, u32), shot: &crate::phone_read::Shot, lines: &[crate::ocr::TextLine], title: &str) -> Option<String> {
    use base64::Engine as _;
    let name = title.trim().trim_end_matches(['…', '.']).trim();
    if name.is_empty() || name.starts_with('@') {
        return None;
    }
    // the bar's line: the topmost read with the chat's name (its back arrow, a mark, read with it or not)
    let bar = lines
        .iter()
        .filter(|l| l.t.trim().trim_start_matches(['‹', '<', '(', '•', ' ']).starts_with(name))
        .min_by(|a, b| a.l[1].total_cmp(&b.l[1]))?;
    // (in the frame's pixels: the name's ends, its letters' height, its slant — a phone held tilted)
    let (x0, x1) = (shot.frame_x(bar.l[0]), shot.frame_x(bar.r[0]));
    let (y0, y1) = (shot.frame_y(bar.l[1]), shot.frame_y(bar.r[1]));
    let lh = shot.frame_y(bar.h) - shot.frame_y(0.0);
    let end = (scr.0 + scr.2) as f64;
    if x1 <= x0 + 1.0 || lh < 6.0 || x0 < 0.0 || x1 + lh >= end {
        return None;
    }
    let slant = (y1 - y0) / (x1 - x0);
    // (the bar's own light, round the name — as the original's measures a header's. What's unlike it is the
    // picture; not the screen's colour as well, as the original's: that's measured along the screen's left
    // edge, and with a phone held tilted in a warm room it's the table beside it — a brown as the picture's own)
    let top = (y0.min(y1) - lh / 2.0).max(0.0);
    let name_box = (x0 as u32, top as u32, (x1 - x0) as u32, ((y1 - y0).abs() + lh) as u32);
    if name_box.1.saturating_add(name_box.3) >= f.h {
        return None;
    }
    let bg = crate::phone::look_of(&f.rgba, f.w, f.h, name_box, scr).bg;
    // (looked for across the bar at the height its picture's middle is: at the bar's end, along the slant —
    // the name's middle's height there, held tilted, is off it by more than its thin top)
    let cy = (y0 + y1) / 2.0 + slant * (end - 1.5 * lh - (x0 + x1) / 2.0);
    if cy < 0.0 || cy >= f.h as f64 {
        return None;
    }
    let (cx, cy, d) = crate::phone::disk_from(&f.rgba, f.w, f.h, x1 as u32, cy as u32, bg, bg, (lh * 1.5) as u32, 1, (end - x1) as i32)?;
    // (what's unlike the bar in it: all of it, or the face only of a picture as light as the bar round it —
    // from three fifths of a header picture's size to twice; cut out as the whole picture, round its middle)
    let (c, cy, r) = (cx as f64, cy as f64, (d as f64).max(lh * PICTURE) / 2.0);
    if (d as f64) < lh * 0.6 || (d as f64) > lh * 2.0 || c >= end || c - r < x1 + lh / 2.0 {
        return None;
    }
    // (its middle on the screen — the screen's box found is a few pixels short of its edge at times, in a frame
    // squeezed hard — past the name, and the bar's light on either side of it: not the phone's edge and the
    // ground past it, held tilted)
    let band = (lh * 0.2).max(3.0);
    if !bar_beside(f, (c - r - 2.0 - band, c - r - 2.0), cy, r, bg) || !bar_beside(f, (c + r + 2.0, c + r + 2.0 + band), cy, r, bg) {
        return None;
    }
    let s = (r * 2.0 * 1.15).round() as u32;
    let png = crate::phone::part_png(&f.rgba, f.w, f.h, (0, 0, 0, 0), ((c - s as f64 / 2.0) as i32, (cy - s as f64 / 2.0) as i32, s, s), 56)?;
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)))
}

/// A chat's header picture's size to its name's letters' height (PaddleOCR's line's): measured, Donnie's 30 px to
/// 23.5, Brian's 28 to 22, Shirley's 29 to 23.
pub const PICTURE: f64 = 1.27;

/// Whether a band across (`xs`, frame pixels), half a picture tall round `cy`, is the bar's light (`bg`): seven
/// tenths of it within 40 of it.
fn bar_beside(f: &crate::frame::FrameData, xs: (f64, f64), cy: f64, r: f64, bg: [u8; 3]) -> bool {
    let (x0, x1) = (xs.0.max(0.0) as u32, (xs.1.max(0.0) as u32).min(f.w));
    let (y0, y1) = ((cy - r / 2.0).max(0.0) as u32, ((cy + r / 2.0).max(0.0) as u32).min(f.h));
    let (mut n, mut like) = (0u32, 0u32);
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * f.w + x) * 4) as usize;
            let Some(p) = f.rgba.get(i..i + 3) else { continue };
            n += 1;
            if (0..3).all(|c| (p[c] as i32 - bg[c] as i32).abs() <= 40) {
                like += 1;
            }
        }
    }
    n > 0 && like * 10 >= n * 7
}

/// The message bubble last found (chat.rs `find_bubble`, with a translation up): the inside of its box and its
/// picture there (screens.rs `region_sig`), for the frames its search misses it.
static BUBBLE_AT: Mutex<Option<(crate::screens::Rect, Vec<u8>)>> = Mutex::new(None);

/// The inside of a bubble's box, its picture taken there: the box as found takes in some of the scene round it, up to
/// 18 px (a box 198 to 216 wide for the same notice), and the scene moves. Measured on the field's notice
/// ("Lucia / Couple mins!", 23 frames driving, FORK.md #33): at the box of its last finding, the picture differed by 5
/// to 12 in the frames the search missed it, and by 0 to 2 inside.
const INSIDE_X: f64 = 0.12;
const INSIDE_Y: f64 = 0.15;

fn bubble_inside(f: &crate::frame::FrameData, r: (u32, u32, u32, u32)) -> crate::screens::Rect {
    let (w, h) = (f.w.max(1) as f64, f.h.max(1) as f64);
    let (x, y, bw, bh) = (r.0 as f64 / w, r.1 as f64 / h, r.2 as f64 / w, r.3 as f64 / h);
    crate::screens::Rect { x: x + bw * INSIDE_X, y: y + bh * INSIDE_Y, w: bw * (1.0 - 2.0 * INSIDE_X), h: bh * (1.0 - 2.0 * INSIDE_Y) }
}

/// The letters of the bubble last found: the inside of its box (as `BUBBLE_AT`) and which of its cells have a letter
/// in them (`letter_cells`), for the frames its search misses it — where its picture there changed with the scene
/// behind it.
static LETTERS_AT: Mutex<Option<(crate::screens::Rect, Vec<bool>)>> = Mutex::new(None);
/// The bubble its letters last kept up (`bubble_still_there`), logged once a bubble.
static LETTERS_LOGGED: Mutex<bool> = Mutex::new(false);

/// The cells across and down the inside of a bubble's box, its letters in them: 3 × 4.4 px for the 12-18 notice at
/// 720p (Kenton's, its inside 185 × 106), 2.5 × 3 for the 12-12 one at 1080p ("Couple mins!", 150 × 71).
const CELLS_X: u32 = 60;
const CELLS_Y: u32 = 24;
/// A cell with a letter: its darkest pixel this much under the bubble's light (the inside's 80th percentile: the
/// bubble's grey round its words). The notices' words are 90–120 under their grey, see-through over any scene.
const INK_UNDER: i32 = 60;
/// The fewest cells with a letter for a bubble's letters to be kept: 423 in the 12-18 notice, 340 in the 12-12 one.
const FEWEST_LETTERS: usize = 20;
/// The same letters: the cells with one now and when the bubble was found, this much of the cells with one in either
/// (their Jaccard). Measured with the two notices as found against: the frames they were up in, over the scene behind
/// them moving (the 12-18 one's 17 frames, a grey road, a yellow car and a house front: 0.946 at the least; the 12-12
/// one's 21: 0.991); the stream's picture going from 720p to 1080p or 1440p and back under them, made here (0.767 to
/// 0.928); and 690 other frames there (the two bundles' frames after their notice went, 12-01's, 12-12's and 12-18's
/// frames — a phone up, its chats, the other notice, the map, scenes): 0.333 at the most.
const LETTERS_SAME: f64 = 0.6;

/// Which cells of the inside of a bubble's box (`r`, the picture's fractions) have a letter in them, row by row: a
/// pixel in it `INK_UNDER` darker than the bubble's light there. None where the inside is under a cell a cell.
fn letter_cells(f: &crate::frame::FrameData, r: &crate::screens::Rect) -> Option<Vec<bool>> {
    let (fw, fh) = (f.w as f64, f.h as f64);
    let (x0, y0) = ((r.x.max(0.0) * fw) as u32, (r.y.max(0.0) * fh) as u32);
    let (x1, y1) = ((((r.x + r.w) * fw) as u32).min(f.w), (((r.y + r.h) * fh) as u32).min(f.h));
    if x1 < x0 + CELLS_X || y1 < y0 + CELLS_Y || f.rgba.len() < (f.w as usize) * (f.h as usize) * 4 {
        return None;
    }
    let luma = |x: u32, y: u32| {
        let i = ((y * f.w + x) * 4) as usize;
        ((f.rgba[i] as u32 * 3 + f.rgba[i + 1] as u32 * 6 + f.rgba[i + 2] as u32) / 10) as i32
    };
    let mut seen = [0u32; 256];
    for y in y0..y1 {
        for x in x0..x1 {
            seen[luma(x, y) as usize] += 1;
        }
    }
    let n = (x1 - x0) * (y1 - y0);
    let (mut light, mut under) = (255i32, 0u32);
    for (v, k) in seen.iter().enumerate() {
        under += k;
        if under * 5 >= n * 4 {
            light = v as i32;
            break;
        }
    }
    let mut cells = Vec::with_capacity((CELLS_X * CELLS_Y) as usize);
    for j in 0..CELLS_Y {
        let ys = y0 + j * (y1 - y0) / CELLS_Y;
        let ye = (y0 + (j + 1) * (y1 - y0) / CELLS_Y).max(ys + 1);
        for i in 0..CELLS_X {
            let xs = x0 + i * (x1 - x0) / CELLS_X;
            let xe = (x0 + (i + 1) * (x1 - x0) / CELLS_X).max(xs + 1);
            let darkest = (ys..ye).flat_map(|y| (xs..xe).map(move |x| (x, y))).map(|(x, y)| luma(x, y)).min().unwrap_or(255);
            cells.push(light - darkest >= INK_UNDER);
        }
    }
    Some(cells)
}

/// The cells with a letter now and then: what they share, of the cells with one in either.
fn letters_alike(now: &[bool], then: &[bool]) -> f64 {
    let both = now.iter().zip(then).filter(|(a, b)| **a && **b).count();
    let either = now.iter().zip(then).filter(|(a, b)| **a || **b).count();
    if either == 0 { 0.0 } else { both as f64 / either as f64 }
}

/// A bubble found in this frame, its translation up (engine.rs): its picture kept, and its letters. Nothing with the
/// fixes off.
pub fn bubble_found(f: &crate::frame::FrameData, rect: Option<(u32, u32, u32, u32)>) {
    let Some(r) = rect.filter(|_| xbox_pages::fixes()) else { return };
    contain::run(Part::Phone, || (), || {
        let inside = bubble_inside(f, r);
        let sig = crate::screens::region_sig(f, &inside);
        let letters = letter_cells(f, &inside).filter(|c| c.iter().filter(|&&on| on).count() >= FEWEST_LETTERS);
        *LETTERS_AT.lock().unwrap() = letters.map(|c| (inside.clone(), c));
        *BUBBLE_AT.lock().unwrap() = Some((inside, sig));
        *LETTERS_LOGGED.lock().unwrap() = false;
    })
}

/// The bubble its search missed in this frame still in its place: the picture inside its box as when it was last
/// found (screens.rs `region_same`, 2.0.3's own measure of a region unchanged: under 6), or its letters there as then
/// (`LETTERS_SAME` of the cells with one). 2.0.3 puts a bubble away 300 ms after its search last found it (engine.rs),
/// and its search finds the grey notice on an Xbox's stream in few frames (4 of the 23, the scene's light joined to
/// it: FORK.md #33) — the translation went off and on every 0.3–0.6 s with the notice steady. Still there, it's seen,
/// and put away 300 ms after it's gone (the notice's own fading took 0.3 s). The notice is see-through: with the scene
/// moving behind it, its picture there changes up to that measure's limit and past it — 12-18, Kenton's notice, a
/// yellow car going by behind it: 4 to 6 against its first frame there from 05:34:53.99 to 55.24 (0 to 2 over the road
/// before), and its translation went at 54.12 with the notice up for 2.4 s more — where its letters stayed as they
/// were (0.946 alike at the least). False with the fixes off: 2.0.3's way.
pub fn bubble_still_there(f: &crate::frame::FrameData) -> bool {
    if !xbox_pages::fixes() {
        return false;
    }
    contain::run(Part::Phone, || false, || {
        if BUBBLE_AT.lock().unwrap().as_ref().is_some_and(|(r, sig)| crate::screens::region_same(f, r, sig)) {
            return true;
        }
        let alike = LETTERS_AT.lock().unwrap().as_ref().and_then(|(r, then)| letter_cells(f, r).map(|now| letters_alike(&now, then)));
        let kept = alike.is_some_and(|a| a >= LETTERS_SAME);
        if kept && super::linelog::on() {
            let mut logged = LETTERS_LOGGED.lock().unwrap();
            if !*logged {
                *logged = true;
                super::linelog::emit("bubble_letters", serde_json::json!({ "alike": (alike.unwrap_or(0.0) * 1000.0).round() / 1000.0 }));
            }
        }
        kept
    })
}

/// The bubble put away: its picture and letters not kept.
pub fn bubble_gone() {
    *BUBBLE_AT.lock().unwrap() = None;
    *LETTERS_AT.lock().unwrap() = None;
    *READ_AT.lock().unwrap() = None;
}

/// Where the bubble's read was taken: its box as found then, the inside of that box and its picture there.
type ReadAt = ((u32, u32, u32, u32), crate::screens::Rect, Vec<u8>);
static READ_AT: Mutex<Option<ReadAt>> = Mutex::new(None);
/// The box a read was last kept for (`bubble_unmoved`), logged once a box.
static KEPT_FOR: Mutex<Option<(u32, u32, u32, u32)>> = Mutex::new(None);

/// The bubble was just read (engine.rs, 2.0.3's own read of it): where, and its picture inside the box then. Nothing
/// with the fixes off.
pub fn bubble_read(f: &crate::frame::FrameData, r: (u32, u32, u32, u32)) {
    if !xbox_pages::fixes() {
        return;
    }
    contain::run(Part::Phone, || (), || {
        let inside = bubble_inside(f, r);
        let sig = crate::screens::region_sig(f, &inside);
        *READ_AT.lock().unwrap() = Some((r, inside, sig));
        *KEPT_FOR.lock().unwrap() = None;
    })
}

/// A bubble found in a box other than the one it was read in, the same message all the same: 2.0.3 reads it again
/// when its box as found moved more than 12 px or the picture in it changed (engine.rs), and the box its search
/// finds on an Xbox's stream takes in some of the light round it — the player's long message from Lucia (12-12,
/// 18:20:15–22, the same words each time) was found 390 wide and 192, 210, 198 and 222 high, its top from 828 to 858,
/// and read again with PaddleOCR at each (1.4–1.6 s each, the reading's pass waiting). Still the message read when
/// the inside of the box it was read in shows what it did then (`region_same`, as `bubble_still_there`) and the box
/// found now is about the same place (their insides 80% the same): its read kept. A message that changed, another
/// bubble, or one somewhere else: read again, as 2.0.3 does. `read_in`: the box the kept read was taken in, while it
/// read something (a read that found nothing is tried again 2.0.3's way). False with the fixes off: 2.0.3's way.
pub fn bubble_unmoved(f: &crate::frame::FrameData, found: (u32, u32, u32, u32), read_in: Option<(u32, u32, u32, u32)>) -> bool {
    let Some(read_in) = read_in.filter(|_| xbox_pages::fixes()) else { return false };
    contain::run(Part::Phone, || false, || {
        let kept = READ_AT.lock().unwrap().as_ref().is_some_and(|(r, inside, sig)| {
            *r == read_in && same_place(inside, &bubble_inside(f, found)) && crate::screens::region_same(f, inside, sig)
        });
        if kept && super::linelog::on() {
            let mut logged = KEPT_FOR.lock().unwrap();
            if *logged != Some(found) {
                *logged = Some(found);
                super::linelog::emit("bubble_kept", serde_json::json!({ "read_in": [read_in.0, read_in.1, read_in.2, read_in.3], "found": [found.0, found.1, found.2, found.3] }));
            }
        }
        kept
    })
}

/// Two insides of a box about the same place: what they share 80% or more of the smaller.
fn same_place(a: &crate::screens::Rect, b: &crate::screens::Rect) -> bool {
    let w = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
    let h = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
    let smaller = (a.w * a.h).min(b.w * b.h);
    w > 0.0 && h > 0.0 && smaller > 0.0 && w * h >= 0.8 * smaller
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A light's detail as 2.0.3 reads on (a chat's 0.05 and up).
    const SHARP: f64 = 0.05;

    fn words(w: &[&str]) -> Vec<((u32, u32, u32, u32), String)> {
        w.iter().enumerate().map(|(i, t)| ((1650, 940 + 30 * i as u32, 120, 24), t.to_string())).collect()
    }

    /// A 1080p picture made here: a dark scene (30), and a light box in it (`light`, in `colour`) when given.
    fn scene(light: Option<((u32, u32, u32, u32), [u8; 3])>) -> crate::frame::FrameData {
        let (w, h) = (1920u32, 1080u32);
        let mut rgba = vec![30u8; (w * h * 4) as usize];
        if let Some(((x0, y0, bw, bh), c)) = light {
            for y in y0..y0 + bh {
                for x in x0..x0 + bw {
                    let i = ((y * w + x) * 4) as usize;
                    rgba[i..i + 3].copy_from_slice(&c);
                }
            }
        }
        crate::frame::FrameData { w, h, rgba, seq: 1 }
    }

    #[test]
    fn fork_back_alone_makes_a_phone_only_of_a_light_shaped_like_a_screen() {
        // (a phone's screen as found in a chat, a profile, a post: 461 × 702, 403 × 583, 403 × 672, the narrowest
        // found 1.73; a strip of sky down the picture's side, a wall beside a door, the pause menu's side panel)
        let phones = [(691, 184, 461, 702), (1114, 216, 403, 583), (1114, 216, 403, 672), (720, 216, 412, 713)];
        let not = [(23, 54, 407, 995), (474, 119, 252, 540), (540, 551, 197, 497), (31, 36, 415, 1015)];
        let dark = scene(None);
        xbox_pages::test_active(Some(true));
        for s in phones {
            assert!(screen_shaped(s), "{s:?}");
            assert!(is_phone(true, &words(&["VIEW BIO", "BACK"]), s, &dark, SHARP, false), "a profile's buttons, a phone's screen: {s:?}");
            assert!(is_phone(true, &words(&["BACK"]), s, &dark, SHARP, false), "a short chat: {s:?}");
        }
        for s in not {
            assert!(!screen_shaped(s), "{s:?}");
            assert!(!is_phone(true, &words(&["SCRAP", "BACK"]), s, &dark, SHARP, false), "a vehicle's card over the sky: {s:?}");
            assert!(!is_phone(true, &words(&["AMOUNT", "DEPOSIT", "BACK"]), s, &dark, SHARP, false), "the stash: {s:?}");
            // (a phone's own buttons: 2.0.3's decision, whatever the shape)
            assert!(is_phone(true, &words(&["SCROLL", "BACK"]), s, &dark, SHARP, false), "{s:?}");
            assert!(is_phone(true, &words(&["SELECT", "BACK"]), s, &dark, SHARP, false), "{s:?}");
            assert!(is_phone(true, &words(&["OPTIONS", "VIEW COMMENTS", "BACK"]), s, &dark, SHARP, false), "{s:?}");
        }
        // (no phone for 2.0.3, and no screen in the picture: none here either)
        assert!(!is_phone(false, &words(&["BACK"]), phones[0], &dark, SHARP, false));
        // (the fixes off — not an Xbox, the layer off, or turned off to compare: 2.0.3's decision as it is)
        xbox_pages::test_active(Some(false));
        for s in not {
            assert!(is_phone(true, &words(&["SCRAP", "BACK"]), s, &dark, SHARP, false));
        }
        assert!(!is_phone(false, &words(&["SCROLL"]), phones[0], &dark, SHARP, false));
        xbox_pages::test_active(None);
        // (a box with no width, which no search returns: not a screen, and no division by nothing)
        assert!(!screen_shaped((10, 10, 0, 500)));
    }

    #[test]
    fn fork_a_screen_the_surest_search_finds_is_a_phone_with_its_buttons_unread() {
        // a phone's screen, white and 1.55 times as tall as wide, in a dark scene: 2.0.3's surest search finds it; its
        // buttons read as the gravel round them was ("SS"), or as a phone's buttons that aren't 2.0.3's ("REMINDERS")
        let phone = scene(Some(((690, 185, 460, 715), [215, 214, 210])));
        let found = crate::phone::find_screen(&phone.rgba, phone.w, phone.h).expect("2.0.3's surest search finds the screen");
        assert_eq!(crate::phone::find_phone(&phone.rgba, phone.w, phone.h), Some(found), "find_phone's first search");
        xbox_pages::test_active(Some(true));
        assert!(is_phone(false, &words(&["SS"]), found, &phone, SHARP, false));
        assert!(is_phone(false, &words(&["REMINDERS", "SELECT", "EXIT"]), found, &phone, SHARP, false));
        // nothing read where its buttons are, or a mark only: no phone (12-18: 11 lights found so, none a phone)
        assert!(!is_phone(false, &[], found, &phone, SHARP, false));
        assert!(!is_phone(false, &words(&["|", "1"]), found, &phone, SHARP, false));
        assert!(!is_phone(false, &words(&["  "]), found, &phone, SHARP, false));
        // (as made steady: the last box, a little bigger, round the one found now)
        let held = (found.0 - 6, found.1 - 6, found.2 + 12, found.3 + 12);
        assert!(is_phone(false, &words(&["TS DYNA"]), held, &phone, SHARP, false), "{held:?}");
        // (the light the reading found elsewhere: not the screen this search finds)
        assert!(!is_phone(false, &[], (100, 185, 460, 715), &phone, SHARP, false));
        // a strip of light down the picture's side, 2.4 times as tall as wide: no phone without its buttons
        let strip = scene(Some(((30, 50, 410, 990), [215, 214, 210])));
        let s = crate::phone::find_phone(&strip.rgba, strip.w, strip.h).expect("2.0.3 finds the strip");
        assert!(!screen_shaped(s), "{s:?}");
        assert!(!is_phone(false, &words(&["SCRAP"]), s, &strip, SHARP, false));
        // a light coloured by a street lamp (a screen under it, or a lit wall), which only 2.0.3's later, looser
        // searches find: its buttons wanted, as 2.0.3 has it
        let tinted = scene(Some(((690, 185, 460, 715), [205, 175, 135])));
        assert!(crate::phone::find_screen(&tinted.rgba, tinted.w, tinted.h).is_none());
        let t = crate::phone::find_phone(&tinted.rgba, tinted.w, tinted.h).expect("2.0.3's search for a tinted screen finds it");
        assert!(screen_shaped(t), "{t:?}");
        assert!(!is_phone(false, &[], t, &tinted, SHARP, false));
        // (the fixes off: 2.0.3's decision as it is)
        xbox_pages::test_active(Some(false));
        assert!(!is_phone(false, &words(&["SS"]), found, &phone, SHARP, false));
        xbox_pages::test_active(None);
        // (boxes: most of the smaller one in both, or not; and none with nothing in it)
        assert!(mostly_same((0, 0, 100, 100), (5, 5, 100, 100)));
        assert!(!mostly_same((0, 0, 100, 100), (50, 0, 100, 100)));
        assert!(!mostly_same((0, 0, 0, 100), (0, 0, 0, 100)));
    }

    #[test]
    fn fork_a_strip_of_light_down_the_side_found_by_2_0_3_is_no_phone_with_back_alone() {
        // 2.0.3's own search on a picture made here: a dark scene, and down its left side a light strip as tall as most
        // of the picture (the sky and the trees beside a vehicle's card in the case it was seen in), clear of the edges.
        let (w, h) = (1920u32, 1080u32);
        let mut f = vec![30u8; (w * h * 4) as usize];
        let fill = |f: &mut Vec<u8>, x0: u32, y0: u32, x1: u32, y1: u32, c: [u8; 3]| {
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = ((y * w + x) * 4) as usize;
                    f[i..i + 3].copy_from_slice(&c);
                }
            }
        };
        fill(&mut f, 30, 50, 440, 1040, [215, 214, 210]);
        let found = crate::phone::find_phone(&f, w, h).expect("2.0.3 finds the strip");
        assert!(found.3 as f64 > found.2 as f64 * 2.2, "{found:?}");
        let strip = crate::frame::FrameData { w, h, rgba: f, seq: 1 };
        xbox_pages::test_active(Some(true));
        assert!(!is_phone(true, &words(&["SCRAP", "BACK"]), found, &strip, SHARP, false));
        assert!(is_phone(true, &words(&["SCROLL", "BACK"]), found, &strip, SHARP, false), "a phone's own buttons: as 2.0.3 decides");
        // a phone's screen in the same scene, 1.55 times as tall as wide: a phone with "BACK" alone, as before
        let mut p = vec![30u8; (w * h * 4) as usize];
        fill(&mut p, 690, 185, 1150, 900, [215, 214, 210]);
        let found = crate::phone::find_phone(&p, w, h).expect("2.0.3 finds the screen");
        let phone = crate::frame::FrameData { w, h, rgba: p, seq: 1 };
        assert!(is_phone(true, &words(&["BACK"]), found, &phone, SHARP, false), "{found:?}");
        xbox_pages::test_active(None);
    }

    /// A 1080p picture made here: a dark scene, and at its bottom right a message's bubble (`bubble`, in `colour`) with
    /// its sender's picture, name and "✓✓" over its message (thin dark lines, as the stream draws letters), and a box
    /// under it (`under`, light grey, a name's line in it) joined to it by the bubble's tail at its bottom right.
    fn notice(bubble: (u32, u32, u32, u32), colour: [u8; 3], under: Option<(u32, u32, u32, u32)>) -> Vec<u8> {
        let fw = 1920u32;
        let mut f = vec![40u8; (fw * 1080 * 4) as usize];
        let fill = |f: &mut Vec<u8>, r: (u32, u32, u32, u32), c: [u8; 3]| {
            for y in r.1..r.1 + r.3 {
                for x in r.0..r.0 + r.2 {
                    let i = ((y * fw + x) * 4) as usize;
                    f[i..i + 3].copy_from_slice(&c);
                }
            }
        };
        let (x, y, w, h) = bubble;
        fill(&mut f, bubble, colour);
        fill(&mut f, (x + 18, y + 12, 30, 30), [170, 110, 90]); // the sender's picture
        fill(&mut f, (x + 62, y + 24, 64, 3), [45, 48, 60]); // the name
        fill(&mut f, (x + w - 44, y + 26, 24, 3), [95, 100, 115]); // "✓✓"
        fill(&mut f, (x + 20, y + 64, w - 46, 3), [45, 48, 60]); // the message
        fill(&mut f, (x + 20, y + 76, w - 60, 3), [45, 48, 60]);
        if let Some(u) = under {
            fill(&mut f, (x + w - 20, y + h, 14, u.1 - (y + h)), colour); // the tail
            fill(&mut f, u, [185, 185, 188]);
            fill(&mut f, (u.0 + 50, u.1 + 22, 64, 3), [45, 48, 60]);
        }
        f
    }

    #[test]
    fn fork_a_message_sent_as_narrow_as_its_words_is_a_bubble() {
        // "Jason ✓✓ / Package dropped" as the stream shows it: 0.116 of the picture wide (2.0.3: 0.13 at the least), its
        // blue-grey's channels 26 apart (2.0.3's grey: within 25)
        let (fw, fh) = (1920u32, 1080u32);
        let sent = notice((1662, 894, 222, 102), [147, 155, 173], None);
        xbox_pages::test_active(Some(true));
        assert_eq!(crate::chat::find_bubble(&sent, fw, fh), Some((1662, 894, 222, 102)));
        // (not an Xbox, the layer off, or the fixes off: 2.0.3's search as it is — nothing found)
        xbox_pages::test_active(Some(false));
        assert_eq!(crate::chat::find_bubble(&sent, fw, fh), None);
        // the box under a message sent on its own ("→ Brian": one row, 0.087 wide): no bubble
        let mut alone = vec![40u8; (fw * fh * 4) as usize];
        for y in 1004..1054u32 {
            for x in 1716..1884u32 {
                let i = ((y * fw + x) * 4) as usize;
                alone[i..i + 3].copy_from_slice(&[185, 185, 188]);
            }
        }
        for x in 1766..1830u32 {
            let i = ((1026 * fw + x) * 4) as usize;
            alone[i..i + 3].copy_from_slice(&[45, 48, 60]);
        }
        xbox_pages::test_active(Some(true));
        assert_eq!(crate::chat::find_bubble(&alone, fw, fh), None);
        // a bubble 2.0.3 finds, as it finds it
        let wide = notice((1494, 924, 390, 132), [190, 190, 194], None);
        for on in [true, false] {
            xbox_pages::test_active(Some(on));
            assert_eq!(crate::chat::find_bubble(&wide, fw, fh), Some((1494, 924, 390, 132)), "fixes {on}");
        }
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_the_box_under_a_message_sent_is_cut_off_its_bubble() {
        let (fw, fh) = (1920u32, 1080u32);
        // the notice in its first frames: the box under it ("→ Brian") joined to it by its tail, one box with both
        let sent = notice((1662, 894, 222, 102), [147, 155, 173], Some((1716, 1004, 168, 50)));
        xbox_pages::test_active(Some(true));
        assert_eq!(crate::chat::find_bubble(&sent, fw, fh), Some((1662, 894, 222, 102)));
        // a bubble in 2.0.3's grey with a box under it: 2.0.3 takes both for its box; with the fixes on, the bubble alone
        let grey = notice((1614, 894, 270, 102), [180, 180, 184], Some((1716, 1004, 168, 50)));
        xbox_pages::test_active(Some(false));
        assert_eq!(crate::chat::find_bubble(&grey, fw, fh), Some((1614, 894, 270, 162)));
        xbox_pages::test_active(Some(true));
        assert_eq!(crate::chat::find_bubble(&grey, fw, fh), Some((1614, 894, 270, 102)));
        // a tall bubble with a picture across it, its own light down its left edge beside it: as it is
        let mut photo = notice((1494, 800, 390, 220), [190, 190, 194], None);
        for y in 850..900u32 {
            for x in 1530..1830u32 {
                let i = ((y * fw + x) * 4) as usize;
                photo[i..i + 3].copy_from_slice(&[60, 80, 50]);
            }
        }
        let as_found = {
            xbox_pages::test_active(Some(false));
            crate::chat::find_bubble(&photo, fw, fh)
        };
        assert!(as_found.is_some_and(|r| r.3 == 222), "{as_found:?}");
        xbox_pages::test_active(Some(true));
        assert_eq!(crate::chat::find_bubble(&photo, fw, fh), as_found);
        // (a box that isn't in the picture, or too short for two: as it is)
        assert_eq!(bubble_alone(&photo, fw, fh, (1900, 1000, 100, 200)), (1900, 1000, 100, 200));
        assert_eq!(bubble_alone(&photo, fw, fh, (1662, 894, 222, 102)), (1662, 894, 222, 102));
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_a_map_pins_card_under_the_chats_bar_is_a_card() {
        use crate::ocr::TextLine as Line;
        use crate::phone_read::{page, EmojiAt};
        let line = |t: &str, l: [f64; 2], r: [f64; 2], h: f64| Line { t: t.into(), l, r, h };
        // case 03's lines as PaddleOCR read them (the picture's pixels, twice the frame's): Donnie's bar, the place he
        // sent under it, its pin before it, and his messages
        let bar = line("Donnie", [657.0, 435.0], [789.0, 443.0], 46.0);
        let at = |x: f64| line("Pelican Valley", [x, 547.0], [x + 244.0, 564.0], 48.0);
        // (the pin's teal over its place, `Shot::ink` as measured there; white or grey elsewhere)
        let pin = |l: &Line| if l.t.is_empty() && l.l[0] > 450.0 && l.r[0] < 520.0 { "#41afd1".to_string() } else { "#fcfcfc".to_string() };
        let plain = |_: &Line| "#fcfcfc".to_string();
        xbox_pages::test_active(Some(true));
        assert!(pin_under_the_bar(&bar, &at(532.0), 47.0, &pin, &[]));
        // not without its icon (a social page's count under its name, "392"), nor an emoji's place, nor just under the
        // bar's name (its note, "3 Members"), nor a sentence, nor words that aren't a place's name
        assert!(!pin_under_the_bar(&bar, &at(532.0), 47.0, &plain, &[]));
        let emoji = EmojiAt { x: 470.0, y: 530.0, w: 40.0, h: 40.0, img: String::new(), ch: None };
        assert!(!pin_under_the_bar(&bar, &at(532.0), 47.0, &pin, &[Some(emoji)]));
        let note = line("3 Members", [600.0, 487.0], [760.0, 490.0], 44.0);
        let pin_near = |l: &Line| if l.t.is_empty() && l.l[0] > 520.0 && l.r[0] < 590.0 { "#41afd1".to_string() } else { "#fcfcfc".to_string() };
        assert!(!pin_under_the_bar(&bar, &note, 47.0, &pin_near, &[]));
        let pin_at = |x: f64| move |l: &Line| if l.t.is_empty() && l.l[0] > x - 80.0 && l.r[0] < x { "#41afd1".to_string() } else { "#fcfcfc".to_string() };
        assert!(!pin_under_the_bar(&bar, &line("See you there.", [532.0, 547.0], [800.0, 560.0], 48.0), 47.0, &pin_at(532.0), &[]));
        assert!(!pin_under_the_bar(&bar, &line("on my way", [532.0, 547.0], [760.0, 560.0], 48.0), 47.0, &pin_at(532.0), &[]));
        // the fixes off: 2.0.3's own
        xbox_pages::test_active(Some(false));
        assert!(!pin_under_the_bar(&bar, &at(532.0), 47.0, &pin, &[]));

        // the whole page, as 2.0.3 reads it: the card centred under the bar (14 of the case's frames) and a little off its
        // middle (the 9 others) — a label and a message for 2.0.3, a card with the fixes on
        let read = |x: f64| {
            let lines = vec![
                bar.clone(),
                at(x),
                line("Good work covering with Brian", [406.0, 702.0], [927.0, 740.0], 46.0),
                line("b4. Were in this 2gether", [397.0, 751.0], [806.0, 782.0], 45.0),
                line("I mean. That shit was wild", [350.0, 1019.0], [789.0, 1060.0], 44.0),
                line("huh????", [342.0, 1069.0], [495.0, 1083.0], 47.0),
            ];
            let pin = move |l: &Line| if l.t.is_empty() && l.l[0] > x - 80.0 && l.r[0] < x { "#41afd1".to_string() } else { "#5a595e".to_string() };
            let (title, items) = page(lines, (184.0, 1108.0), 1900.0, &|_| 5.0, &pin, &|_| false, &|_, _| (Vec::new(), Vec::new()));
            (title, items.into_iter().map(|i| (i.k, i.en)).collect::<Vec<_>>())
        };
        let first = |x: f64| read(x).1[0].clone();
        xbox_pages::test_active(Some(false));
        assert_eq!(read(545.0).0, "Donnie");
        assert_eq!(first(545.0), ("label", "Pelican Valley".to_string()));
        assert_eq!(first(520.0).0, "msg");
        xbox_pages::test_active(Some(true));
        assert_eq!(first(545.0), ("card", "Pelican Valley".to_string()));
        assert_eq!(first(520.0), ("card", "Pelican Valley".to_string()));
        // (the rest as 2.0.3 reads it)
        xbox_pages::test_active(Some(false));
        let off = read(545.0).1;
        xbox_pages::test_active(Some(true));
        assert_eq!(read(545.0).1[1..], off[1..]);
        xbox_pages::test_active(None);
    }

    /// The chat's header for the TV: its picture found at the bar's end going right from the name — along the bar's
    /// slant, a phone held tilted — and cut out round its middle, the name written as the speakers' are; none with no
    /// picture there, on a social page, or with the fixes off.
    #[test]
    fn fork_the_chats_picture_at_its_bars_end() {
        use crate::frame::FrameData;
        use crate::ocr::TextLine as Line;
        // a 1920 × 1080 frame: dark round a phone's light screen (700 to 1160 across, 200 to 900 down), its bar a grey
        // to 262 down (lower to the right by `slant` a pixel), and a contact's picture at the bar's end (a brown disk 30
        // px across, its name's letters 24 px tall — as case 03's: Donnie's 30 to 23.5)
        let (fw, fh, scr) = (1920u32, 1080u32, (700u32, 200u32, 460u32, 700u32));
        let frame = |picture: bool, slant: f64| {
            let (cx, cy) = (1125.0, 231.0 + slant * (1125.0 - 930.0));
            let mut rgba = vec![0u8; (fw * fh * 4) as usize];
            for y in 0..fh {
                for x in 0..fw {
                    let (xf, yf) = (x as f64, y as f64);
                    let c: [u8; 3] = if picture && (xf - cx).powi(2) + (yf - cy).powi(2) <= 15.0f64.powi(2) {
                        [110, 70, 40]
                    } else if (700..1160).contains(&x) && (200..900).contains(&y) {
                        if yf < 262.0 + slant * (xf - 700.0) { [200, 200, 205] } else { [235, 235, 240] }
                    } else {
                        [20, 18, 16]
                    };
                    let i = ((y * fw + x) * 4) as usize;
                    rgba[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
                }
            }
            FrameData { w: fw, h: fh, rgba, seq: 0 }
        };
        // the bar's name as PaddleOCR reads it, in the picture read's pixels (from 880 to 980 across, its middle 231 down
        // and lower to the right as the bar)
        let name_line = |shot: &crate::phone_read::Shot, t: &str, slant: f64| {
            let (x0, y0) = (shot.frame_x(0.0), shot.frame_y(0.0));
            let k = 1.0 / (shot.frame_x(1.0) - x0);
            let at = |x: f64, y: f64| [(x - x0) * k, (y - y0) * k];
            Line { t: t.into(), l: at(880.0, 231.0), r: at(980.0, 231.0 + slant * 100.0), h: 24.0 * k }
        };
        let header = |picture: bool, slant: f64, title: &str| {
            let f = frame(picture, slant);
            let shot = crate::phone_read::shot(&f, scr).unwrap();
            let lines = lines_for_the_picture(&[name_line(&shot, title, slant)]);
            chat_header(&f, scr, &shot, &lines, title, "ar")
        };
        xbox_pages::test_active(Some(true));
        for slant in [0.0, 0.1] {
            let h = header(true, slant, "Donnie").unwrap_or_else(|| panic!("no picture at a slant of {slant}"));
            assert_eq!(h["name"], crate::speaker::name_in("ar", "Donnie", None));
            // (the picture in its middle, the bar's grey at its corners: cut out round it)
            let url = h["picture"].as_str().unwrap();
            let png = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, url.strip_prefix("data:image/png;base64,").unwrap()).unwrap();
            let img = image::load_from_memory(&png).unwrap().to_rgb8();
            assert_eq!(img.height(), 56);
            let (m, corner) = (img.get_pixel(img.width() / 2, 28).0, img.get_pixel(1, 1).0);
            assert!(m[0] < 140 && m[2] < 80, "the picture's middle at a slant of {slant}: {m:?}");
            assert!(corner.iter().all(|&c| c > 180), "the bar at its corner at a slant of {slant}: {corner:?}");
        }
        // (a phone held tilted: looked for across the bar at its name's middle's height, the picture would be missed —
        // that's under the picture's middle by more than its half here)
        assert!(0.1 * (1125.0 - 930.0) > 15.0);
        // the name alone: no picture there, or the bar's name not among the lines read (none found where to look)
        let alone = header(false, 0.0, "Donnie").expect("the chat's name with no picture");
        assert_eq!(alone["name"], crate::speaker::name_in("ar", "Donnie", None));
        assert!(alone["picture"].is_null());
        let f = frame(true, 0.0);
        let shot = crate::phone_read::shot(&f, scr).unwrap();
        let unread = chat_header(&f, scr, &shot, &[name_line(&shot, "Pelican Valley", 0.0)], "Donnie", "ar").expect("the chat's name");
        assert!(unread["picture"].is_null());
        // (a group's names, each written as the speakers' are, one cut short as the bar does)
        let group = chat_header(&f, scr, &shot, &[], "Moses Watkins, Jason, L…", "ar").expect("a group's names");
        assert!(group["picture"].is_null());
        assert_eq!(group["name"], format!("{}، {}، {}…", crate::speaker::name_in("ar", "Moses Watkins", None), crate::speaker::name_in("ar", "Jason", None), crate::speaker::name_in("ar", "L", None)));
        // none: a social page (its name "@…"), no name in the bar, or with the fixes off
        assert!(header(true, 0.0, "@ShirleyBaker").is_none());
        assert!(chat_header(&f, scr, &shot, &[], "", "ar").is_none());
        assert!(chat_header(&f, scr, &shot, &[], " … ", "ar").is_none());
        // (the bar's light beside the picture, not the ground past the phone)
        assert!(bar_beside(&f, (1095.0, 1100.0), 231.0, 15.0, [200, 200, 205]));
        assert!(!bar_beside(&f, (1165.0, 1170.0), 231.0, 15.0, [200, 200, 205]));
        xbox_pages::test_active(Some(false));
        assert!(lines_for_the_picture(&[name_line(&shot, "Donnie", 0.0)]).is_empty());
        assert!(chat_header(&f, scr, &shot, &[name_line(&shot, "Donnie", 0.0)], "Donnie", "ar").is_none());
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_a_soft_streams_phone_is_read_on_not_the_pause_menus_blur() {
        let screen = (690, 185, 461, 702);
        let strip = (30, 50, 410, 990);
        let dark = scene(None);
        let soft = 0.005;
        // (2.0.3's least and over it: read on, the fixes on or off)
        xbox_pages::test_active(Some(false));
        assert!(detail_ok(crate::phone_read::DETAIL_MIN, false) && detail_ok(SHARP, true));
        // (the fixes off: 2.0.3's as it is — a soft frame isn't read, a phone up or not)
        assert!(!detail_ok(soft, true) && !detail_ok(soft, false));
        assert!(is_phone(true, &words(&["BACK"]), screen, &dark, soft, true), "2.0.3's decision as it is");
        xbox_pages::test_active(Some(true));
        // (the pause menu's blur: never, a phone up or not)
        assert!(!detail_ok(0.0, true) && !detail_ok(0.000064, true) && !detail_ok(SOFT_MIN / 2.0, true));
        // (a soft frame with a phone up: read on, whatever was read a moment ago)
        assert!(detail_ok(soft, true) && detail_ok(SOFT_MIN, true));
        // (none up: its buttons read once in 0.3 s at the most)
        let t = Instant::now();
        assert!(soft_due(None, t));
        assert!(!soft_due(Some(t), t + Duration::from_millis(100)));
        assert!(soft_due(Some(t), t + Duration::from_millis(300)));
        // a phone first found in a soft frame: its own buttons wanted, and a phone's screen's shape
        for w in [&["SCROLL", "BACK"][..], &["SEND"], &["OPTIONS", "VIEW COMMENTS", "BACK"], &["VIEW BIO", "BACK"]] {
            assert!(is_phone(true, &words(w), screen, &dark, soft, false), "{w:?}");
            assert!(!is_phone(true, &words(w), strip, &dark, soft, false), "not shaped like a screen: {w:?}");
        }
        // (the pause menu's buttons, a chat list's; "BACK" alone, a page's own; a lit facade's; a menu's)
        for w in [&["SELECT", "BACK"][..], &["SELECT BACK"], &["BACK"], &["DEFUSE", "PROVOKE"], &["SELECT EXIT"], &[]] {
            let original = crate::phone::phone_buttons(&words(w)) || w.contains(&"BACK");
            assert!(!is_phone(original, &words(w), screen, &dark, soft, false), "{w:?}");
        }
        // a phone up: going on with its buttons as 2.0.3 takes them — a short chat's "BACK", its list's "SELECT", "BACK"
        assert!(is_phone(true, &words(&["BACK"]), screen, &dark, soft, true));
        assert!(is_phone(true, &words(&["SELECT", "BACK"]), screen, &dark, soft, true));
        assert!(!is_phone(true, &words(&["BACK"]), strip, &dark, soft, true), "not shaped like a screen");
        assert!(!is_phone(false, &words(&["DEFUSE", "PROVOKE"]), screen, &dark, soft, true));
        // (and not the surest search's word in a soft frame: a light with no text on it is as low)
        let phone = scene(Some(((690, 185, 460, 715), [215, 214, 210])));
        let found = crate::phone::find_screen(&phone.rgba, phone.w, phone.h).expect("2.0.3's surest search finds the screen");
        // (its buttons misread, "SS": at the detail 2.0.3 reads on, a phone; in a soft frame, not)
        assert!(is_phone(false, &words(&["SS"]), found, &phone, SHARP, false), "its detail as 2.0.3 reads on: a phone");
        assert!(!is_phone(false, &words(&["SS"]), found, &phone, soft, false) && !is_phone(false, &words(&["SS"]), found, &phone, soft, true));
        assert!(!is_phone(false, &[], found, &phone, soft, false) && !is_phone(false, &[], found, &phone, soft, true));
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_the_detail_tells_a_soft_stream_from_the_pause_menus_blur() {
        // a phone's screen made here, 1080p: light (232), its messages in rows of dark strokes as wide as a stream draws
        // a letter's (2 pixels, 14 tall, 3 apart, a word's gap after five), in a dim scene
        let (w, h) = (1920usize, 1080usize);
        let scr = (690u32, 185u32, 461u32, 702u32);
        let mut lum = vec![35f64; w * h];
        for y in scr.1 as usize..(scr.1 + scr.3) as usize {
            for x in scr.0 as usize..(scr.0 + scr.2) as usize {
                let (rx, ry) = (x - scr.0 as usize, y - scr.1 as usize);
                let row = ry % 46;
                let letter = rx > 30 && rx < 420 && (14..28).contains(&row) && rx % 5 < 2 && (rx / 5) % 6 != 5;
                lum[y * w + x] = if letter { 60.0 } else { 232.0 };
            }
        }
        let detail = |l: &[f64], fw: usize, fh: usize, s: (u32, u32, u32, u32)| {
            let rgba: Vec<u8> = l.iter().flat_map(|&v| {
                let v = v.round().clamp(0.0, 255.0) as u8;
                [v, v, v, 255]
            }).collect();
            crate::phone_read::sig(&rgba, fw as u32, fh as u32, crate::phone_read::corners(s)).1
        };
        // (each pixel the mean of those within `r` of it, across then down, `n` times: a blur 0.8 pixels wide once with
        // `r` 1, 2.4 three times with 2 — the pause menu's are 2 to 8)
        let blur = |l: &[f64], r: usize, n: usize| {
            let mut a = l.to_vec();
            for _ in 0..n {
                let mut b = a.clone();
                for y in 0..h {
                    for x in 0..w {
                        let (x0, x1) = (x.saturating_sub(r), (x + r).min(w - 1));
                        b[y * w + x] = (x0..=x1).map(|i| a[y * w + i]).sum::<f64>() / (x1 - x0 + 1) as f64;
                    }
                }
                for y in 0..h {
                    for x in 0..w {
                        let (y0, y1) = (y.saturating_sub(r), (y + r).min(h - 1));
                        a[y * w + x] = (y0..=y1).map(|i| b[i * w + x]).sum::<f64>() / (y1 - y0 + 1) as f64;
                    }
                }
            }
            a
        };
        // (these letters' edges are sharper than a stream's: a stream's softness takes less of their detail than of a
        // real phone's — 0.10 to 0.07 to 0.17 here, 0.026 to 0.001 there, SOFT_MIN says. What's the same: the pause
        // menu's blur leaves none, a stream's softness some)
        let sharp = detail(&lum, w, h, scr);
        assert!(sharp >= crate::phone_read::DETAIL_MIN, "sharp {sharp}");
        for (r, n) in [(1, 1), (1, 2)] {
            let soft = detail(&blur(&lum, r, n), w, h, scr);
            assert!(soft >= SOFT_MIN, "a stream's softness ({r}, {n}): {soft}");
        }
        for (r, n) in [(2, 3), (4, 3)] {
            let paused = detail(&blur(&lum, r, n), w, h, scr);
            assert!(paused < SOFT_MIN, "the pause menu's blur ({r}, {n}): {paused}");
        }
    }

    #[test]
    fn fork_the_phones_read_time_is_not_counted_as_the_phone_put_away() {
        // (with the fixes on: the read's whole time moves the phone's "seen" on — a 4 s read leaves it seen a moment
        // ago, not 4 s ago, and 2.0.3's 3 s doesn't take it for put away and raised again)
        xbox_pages::test_active(Some(true));
        let took = Duration::from_millis(4000);
        assert_eq!(reader_time(took), Some(took));
        let start = Instant::now();
        let mut seen = start;
        seen += reader_time(took).unwrap();
        assert!((start + took + Duration::from_millis(100)).saturating_duration_since(seen) < Duration::from_secs(3));
        // (off: 2.0.3's own, nothing moved)
        xbox_pages::test_active(Some(false));
        assert_eq!(reader_time(took), None);
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_a_phones_reading_that_came_is_shown_before_the_phone_is_read_again() {
        // (with the fixes on: not read in the pass a reading came or went up — it's put on the TV first; read in any
        // other pass it's due in)
        xbox_pages::test_active(Some(true));
        assert!(!read_now(true));
        assert!(read_now(false));
        // (off: 2.0.3's own, read whenever it's due)
        xbox_pages::test_active(Some(false));
        assert!(read_now(true) && read_now(false));
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_a_bubble_its_search_missed_is_seen_while_it_stays_in_its_place() {
        // (a grey notice at the bottom right over a road, its words dark across it: as the field's "Couple mins!")
        let bubble = (1686u32, 948u32, 198u32, 108u32);
        let frame = |road: u8, with_bubble: bool| {
            let mut f = scene(None);
            for p in f.rgba.chunks_mut(4) {
                p[..3].copy_from_slice(&[road, road, road.saturating_sub(10)]);
            }
            if with_bubble {
                let (x0, y0, bw, bh) = bubble;
                for y in y0..y0 + bh {
                    for x in x0..x0 + bw {
                        let words = (y - y0) % 36 > 20 && (x - x0) % 14 < 6 && x > x0 + 20;
                        let c = if words { 70 } else { 196 };
                        let i = ((y * f.w + x) * 4) as usize;
                        f.rgba[i..i + 3].copy_from_slice(&[c, c, c]);
                    }
                }
            }
            f
        };
        xbox_pages::test_active(Some(true));
        bubble_gone();
        let found = frame(120, true);
        assert!(!bubble_still_there(&found), "nothing kept before a bubble was found");
        bubble_found(&found, Some(bubble));
        // (the scene round it moved: still there; its box with the road in it, a moment later, or another scene: gone)
        assert!(bubble_still_there(&frame(150, true)), "the scene round it changed, the notice steady");
        assert!(!bubble_still_there(&frame(120, false)), "the notice gone");
        assert!(!bubble_still_there(&frame(30, false)), "another scene");
        bubble_gone();
        assert!(!bubble_still_there(&found), "put away: nothing kept");

        // Found again in another box (the light round it taken in, as the player's long message: 12 to 30 px more or
        // less), the same message: its read kept; its words changed, another bubble, or put away: read again.
        assert!(!bubble_unmoved(&found, (1686, 936, 210, 120), Some(bubble)), "nothing read yet");
        bubble_read(&found, bubble);
        for other in [(1686, 936, 210, 120), (1692, 954, 198, 102), (1680, 930, 216, 126), (1686, 918, 198, 138)] {
            assert!(bubble_unmoved(&frame(150, true), other, Some(bubble)), "{other:?}: the same message, the road round it moved");
        }
        assert!(!bubble_unmoved(&found, (1686, 936, 210, 120), Some((1686, 936, 210, 120))), "a read taken in another box");
        assert!(!bubble_unmoved(&found, (1686, 936, 210, 120), None), "the read found nothing: tried again");
        assert!(!bubble_unmoved(&found, (1400, 948, 198, 108), Some(bubble)), "a bubble somewhere else");
        let mut changed = frame(120, true);
        for y in 960..1040 {
            for x in 1700..1870 {
                let i = ((y * changed.w + x) * 4) as usize;
                let c = if (x / 7 + y / 9) % 2 == 0 { 70 } else { 196 };
                changed.rgba[i..i + 3].copy_from_slice(&[c, c, c]);
            }
        }
        assert!(!bubble_unmoved(&changed, (1686, 936, 210, 120), Some(bubble)), "its words changed: read again");
        assert!(!bubble_unmoved(&frame(120, false), (1686, 936, 210, 120), Some(bubble)), "the notice gone");
        bubble_gone();
        assert!(!bubble_unmoved(&found, (1686, 936, 210, 120), Some(bubble)), "put away: read again");

        // (with the fixes off, 2.0.3's way: put away 300 ms after its search last found it, read again in each box)
        xbox_pages::test_active(Some(false));
        bubble_found(&found, Some(bubble));
        assert!(!bubble_still_there(&found));
        bubble_read(&found, bubble);
        assert!(!bubble_unmoved(&found, (1686, 936, 210, 120), Some(bubble)));
        xbox_pages::test_active(None);
    }

    #[test]
    fn fork_a_see_through_bubble_is_seen_by_its_letters_with_the_scene_moving_behind_it() {
        // (12-18's notice, Kenton's, at 1080p: a grey a quarter see-through, four lines of dark words; `message` 1 its
        // words, 2 another message's — its lines where the first one's gaps are; the picture `w` × `h`)
        let frame = |w: u32, h: u32, scene: [u8; 3], message: u8| {
            let s = w as f64 / 1920.0;
            let (x0, y0, bw, bh) = ((1524.0 * s) as u32, (852.0 * s) as u32, (366.0 * s) as u32, (228.0 * s) as u32);
            let mut rgba = vec![0u8; (w * h * 4) as usize];
            for p in rgba.chunks_mut(4) {
                p[..3].copy_from_slice(&scene);
            }
            if message > 0 {
                for y in y0..y0 + bh {
                    for x in x0..x0 + bw {
                        let (u, v) = ((x - x0) as f64 / bw as f64, (y - y0) as f64 / bh as f64);
                        let line = (v * 5.7 + if message == 2 { 0.45 } else { 0.0 }).fract();
                        let words = (0.6..0.9).contains(&line) && (u * 30.0).fract() < 0.42 && (u * 30.0) as u32 % 6 != 5 && (0.08..0.92).contains(&u);
                        let i = ((y * w + x) * 4) as usize;
                        for c in 0..3 {
                            rgba[i + c] = if words { 60 } else { ((196 * 3 + scene[c] as u32) / 4) as u8 };
                        }
                    }
                }
            }
            crate::frame::FrameData { w, h, rgba, seq: 1 }
        };
        let bubble = (1524u32, 852u32, 366u32, 228u32);
        let (road, car, house) = ([120u8, 120, 110], [230u8, 190, 40], [60u8, 50, 45]);
        xbox_pages::test_active(Some(true));
        bubble_gone();
        let found = frame(1920, 1080, road, 1);
        bubble_found(&found, Some(bubble));
        // the car and the house behind it: 2.0.3's measure of its picture there says it changed; its letters, the same
        let inside = bubble_inside(&found, bubble);
        let sig = crate::screens::region_sig(&found, &inside);
        for (name, scene) in [("a yellow car", car), ("a dark house front", house)] {
            let now = frame(1920, 1080, scene, 1);
            assert!(!crate::screens::region_same(&now, &inside, &sig), "{name}: its picture changed");
            assert!(bubble_still_there(&now), "{name}: the notice steady, seen by its letters");
        }
        // (the stream's picture smaller or bigger under it: the same letters)
        assert!(bubble_still_there(&frame(1280, 720, car, 1)), "at 720p");
        assert!(bubble_still_there(&frame(2560, 1440, house, 1)), "at 1440p");
        // gone, over any scene; another message there; a dark pattern where it was
        for scene in [road, car, house] {
            assert!(!bubble_still_there(&frame(1920, 1080, scene, 0)), "gone over {scene:?}");
        }
        assert!(!bubble_still_there(&frame(1920, 1080, road, 2)), "another message in its place");
        let mut stripes = frame(1920, 1080, car, 0);
        for y in 852..1080u32 {
            for x in 1524..1890u32 {
                if (x + y) % 16 < 5 {
                    let i = ((y * 1920 + x) * 4) as usize;
                    stripes.rgba[i..i + 3].copy_from_slice(&[40, 35, 30]);
                }
            }
        }
        assert!(!bubble_still_there(&stripes), "a car's grille where it was");
        // put away: nothing kept; a notice with too few letters to tell (none here): its picture alone, as before
        bubble_gone();
        assert!(!bubble_still_there(&frame(1920, 1080, car, 1)), "put away");
        bubble_found(&frame(1920, 1080, road, 0), Some(bubble));
        assert!(LETTERS_AT.lock().unwrap().is_none(), "no letters: none kept");
        bubble_gone();
        // (the fixes off: 2.0.3's way)
        xbox_pages::test_active(Some(false));
        bubble_found(&found, Some(bubble));
        assert!(!bubble_still_there(&frame(1920, 1080, car, 1)));
        xbox_pages::test_active(None);
    }
}
