//! When a TV was sent the overlays' state and when it drew it (the fork's Phase 0.4).
//!
//! - `tv_sent`: the moment the PC wrote a `/tv.json` answer (its state version, and the lines it shows).
//! - `tv_drawn`: the TV page answers back after drawing that state (`/tv/drawn?h=<version>&draw=<ms>`,
//!   sent after two animation frames: once the page has painted). `draw` is the TV's own time from the
//!   answer's arrival to the paint. On this PC's clock the paint was then at about
//!   `sent + (recv − sent − draw) / 2 + draw`: half of the rest is the network one way.
//!
//! This is when the TV's browser drew the line, not when its panel lit up (the screen's own processing
//! comes after; only a camera filming the TV measures that). Both only while the measurement log is on.

use std::sync::Mutex;

use serde_json::json;

use super::linelog;

/// A TV by a short tag of its key (the key itself never goes into the log).
pub fn tv_tag(token: &str) -> String {
    use sha2::Digest as _;
    let h = sha2::Sha256::digest(token.as_bytes());
    h.iter().take(4).map(|b| format!("{b:02x}")).collect()
}

/// When each TV was last sent each state version (Unix ms), for its `tv_drawn`: a few per TV.
static SENT: Mutex<Vec<(String, String, u64)>> = Mutex::new(Vec::new());

thread_local! {
    /// The key of the TV whose `/tv.json` this thread is answering (see `for_tv`).
    static TV: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Each TV's last answer to its `/tv.json` (Unix ms): the gap to its next request (`tv_gap`).
static LAST_ANSWER: Mutex<Vec<(String, u64)>> = Mutex::new(Vec::new());

/// A TV asks again within a second or so of its last answer (its page asks anew as soon as it has drawn, and the
/// PC answers within a second): a longer gap is the TV busy — drawing a heavy state, its browser stalled — or the
/// network. Said in the log (`tv_gap`) from this long on.
pub const TV_GAP_MS: u64 = 2500;

/// Answer a TV's `/tv.json` (`f`) knowing which TV it is (its key), so `sent_now` can say; while the log is on, a gap
/// of `TV_GAP_MS` or more since this TV's last answer is said first (`tv_gap`).
pub fn for_tv<R>(token: &str, f: impl FnOnce() -> R) -> R {
    let on = linelog::on();
    if on {
        let tv = tv_tag(token);
        let now = linelog::unix_ms();
        let last = LAST_ANSWER.lock().unwrap().iter().find(|(t, _)| *t == tv).map(|(_, at)| *at);
        if let Some(gap) = last.map(|at| now.saturating_sub(at)).filter(|g| *g >= TV_GAP_MS) {
            linelog::emit("tv_gap", json!({ "tv": tv, "gap_ms": gap }));
        }
    }
    TV.with(|t| *t.borrow_mut() = Some(token.to_string()));
    let r = f();
    TV.with(|t| *t.borrow_mut() = None);
    if on {
        let tv = tv_tag(token);
        let mut last = LAST_ANSWER.lock().unwrap();
        last.retain(|(t, _)| *t != tv);
        last.push((tv, linelog::unix_ms()));
        if last.len() > 16 {
            last.remove(0);
        }
    }
    r
}

/// The state `version` was just written to the TV this thread answers (see `for_tv`): the lines up now
/// were sent to it.
/// `off` (1.5.0): this TV is switched off in the app (or, for this device's own viewer, its overlays are):
/// it was sent the state with the overlays off, and draws nothing of it.
/// `state`: what it was sent (logged short when what it shows changed: see `evidence::tv_sent`).
/// `bytes` (2.0.3 diagnostics): the answer's size — a heavy state (a page's pictures) takes a TV longer to draw.
pub fn sent_now(version: &str, live: &crate::live::Live, off: bool, state: &serde_json::Value, bytes: usize) {
    if !linelog::on() {
        return;
    }
    let Some(token) = TV.with(|t| t.borrow().clone()) else { return };
    if !off {
        super::evidence::tv_sent(&tv_tag(&token), state);
    }
    // the lines up: by area, each line's `at` (when its English appeared: the line's key in the log); none
    // on a TV switched off
    let shown: serde_json::Map<String, serde_json::Value> =
        if off { serde_json::Map::new() } else { live.shown.lock().unwrap().iter().map(|(a, ev)| (a.clone(), ev["at"].clone())).collect() };
    sent_with(&token, version, shown, off, Some(bytes));
}

/// The state `version` (showing `shown`: area → line's `at`) was written to the TV with key `token`.
pub fn sent(token: &str, version: &str, shown: serde_json::Map<String, serde_json::Value>) {
    sent_as(token, version, shown, false);
}

fn sent_as(token: &str, version: &str, shown: serde_json::Map<String, serde_json::Value>, off: bool) {
    sent_with(token, version, shown, off, None);
}

fn sent_with(token: &str, version: &str, shown: serde_json::Map<String, serde_json::Value>, off: bool, bytes: Option<usize>) {
    if !linelog::on() {
        return;
    }
    let tv = tv_tag(token);
    let now = linelog::unix_ms();
    {
        let mut s = SENT.lock().unwrap();
        s.retain(|(t, v, _)| !(*t == tv && v == version));
        s.push((tv.clone(), version.to_string(), now));
        if s.len() > 64 {
            s.remove(0);
        }
    }
    let mut e = json!({ "tv": tv, "version": version, "shown": shown });
    if off {
        e["off"] = json!(true);
    }
    if let Some(b) = bytes {
        e["bytes"] = json!(b);
    }
    linelog::emit("tv_sent", e);
}

/// The TV with key `token` drew state `version`, `draw_ms` after it arrived (the TV's own clock).
pub fn drawn(token: &str, version: &str, draw_ms: u64) {
    if !linelog::on() {
        return;
    }
    let tv = tv_tag(token);
    let recv = linelog::unix_ms();
    let sent = SENT.lock().unwrap().iter().rev().find(|(t, v, _)| *t == tv && v == version).map(|(_, _, at)| *at);
    let est = sent.map(|s| estimate(s, recv, draw_ms));
    linelog::emit("tv_drawn", json!({ "tv": tv, "version": version, "sent": sent, "recv": recv, "draw_ms": draw_ms, "est": est }));
}

/// What the TV page said back about state `version` (the query of its `/tv/drawn`): drawn, `draw` ms after it arrived
/// and `js` ms of it in the drawing itself (2.0.3 diagnostics); or `error`, a fault while drawing it — the page then
/// clears and asks again a second later, as it does when the app is gone (`tv_draw_error`: a state sent and never
/// drawn, and why). And `phone`, with a phone's bubbles drawn (this copy's fitting, web/common.js `forkPhoneMakeWay`):
/// "fs,first,clear,tall,wide" — their letters' size in the page's pixels, 2.0.3's first one, the smallest still clear;
/// the column's height and width to as 2.0.3 put it (`tv_phone_fit`, `under_clear` when the letters went smaller than
/// clear: all the phone's messages are in, whatever their size). And `hud`, with this copy's own overlays in the state
/// (fork/hud.rs, the page's `forkHudSaid`): "kind:shown/sent,…" — each kind's words the TV drew, of those it was sent
/// (the others gave way to the dialogue): `tv_hud_drawn`.
pub fn drawn_said(token: &str, version: &str, draw: &str, js: &str, error: &str, phone: &str, hud: &str) {
    if !linelog::on() {
        return;
    }
    if !error.is_empty() {
        let tv = tv_tag(token);
        let sent = SENT.lock().unwrap().iter().rev().find(|(t, v, _)| *t == tv && v == version).map(|(_, _, at)| *at);
        linelog::emit("tv_draw_error", json!({ "tv": tv, "version": version, "sent": sent, "error": linelog::excerpt(&decoded(error)) }));
        return;
    }
    drawn(token, version, number(draw));
    if !js.is_empty() {
        linelog::emit("tv_draw_js", json!({ "tv": tv_tag(token), "version": version, "js_ms": number(js) }));
    }
    if let Some(fit) = phone_fit(phone) {
        let mut e = json!({ "tv": tv_tag(token), "version": version });
        for (k, v) in ["fs", "first", "clear", "tall", "wide"].into_iter().zip(fit) {
            e[k] = json!(v);
        }
        e["under_clear"] = json!(fit[0] < fit[2] - 0.05);
        linelog::emit("tv_phone_fit", e);
    }
    if let Some(kinds) = hud_drawn(hud) {
        linelog::emit("tv_hud_drawn", json!({ "tv": tv_tag(token), "version": version, "drawn": kinds }));
    }
}

/// The TV page's "kind:shown/sent,…" (`drawn_said`): each overlay kind (a word, at most 16 letters) with two counts, or
/// none of it.
fn hud_drawn(v: &str) -> Option<serde_json::Map<String, serde_json::Value>> {
    let v = decoded(v);
    if v.is_empty() {
        return None;
    }
    let mut out = serde_json::Map::new();
    for part in v.split(',') {
        let (kind, counts) = part.split_once(':')?;
        let (shown, sent) = counts.split_once('/')?;
        let (shown, sent) = (shown.trim().parse::<u32>().ok()?, sent.trim().parse::<u32>().ok()?);
        if kind.is_empty() || kind.len() > 16 || !kind.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || shown > sent {
            return None;
        }
        out.insert(kind.to_string(), json!([shown, sent]));
    }
    Some(out)
}

/// The TV page's "fs,first,clear,tall,wide" (`drawn_said`): five numbers, none less than nothing, or none of it.
fn phone_fit(v: &str) -> Option<[f64; 5]> {
    let n: Vec<f64> = decoded(v).split(',').map(|x| x.trim().parse::<f64>()).collect::<Result<_, _>>().ok()?;
    let fit: [f64; 5] = n.try_into().ok()?;
    fit.iter().all(|x| x.is_finite() && *x >= 0.0).then_some(fit)
}

/// A query value as the page encoded it (encodeURIComponent): its %XX bytes as they were (UTF-8).
pub fn decoded(v: &str) -> String {
    let b = v.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        match (b[i], b.get(i + 1).copied().and_then(hex), b.get(i + 2).copied().and_then(hex)) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            (c, _, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// When the TV drew it, on this PC's clock: half the time not spent drawing is the way there.
pub fn estimate(sent: u64, recv: u64, draw_ms: u64) -> u64 {
    let network = recv.saturating_sub(sent).saturating_sub(draw_ms);
    sent + network / 2 + draw_ms
}

/// A query's value as a number (0 when it isn't one).
pub fn number(v: &str) -> u64 {
    v.parse::<f64>().ok().filter(|n| n.is_finite() && *n >= 0.0).map(|n| n.round() as u64).unwrap_or(0).min(60_000)
}

/// Kept so the TV page knows to answer back (`X-Ack: 1` on its state while the log is on).
pub fn ack_header() -> &'static str {
    if linelog::on() { "X-Ack: 1\r\n" } else { "" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn fork_tv_page_values_are_decoded_as_the_page_encoded_them() {
        assert_eq!(decoded("Cannot%20read%20properties%20of%20undefined%20(reading%20'x')"), "Cannot read properties of undefined (reading 'x')");
        assert_eq!(decoded("%D8%B1%D8%B3%D9%85"), "رسم");
        assert_eq!(decoded("50%"), "50%");
        assert_eq!(decoded("%zz"), "%zz");
    }

    #[test]
    fn fork_tv_draw_faults_gaps_and_sizes_are_logged() {
        let _g = linelog::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let collected = std::sync::Arc::new(Mutex::new(Vec::new()));
        linelog::set_collector(Some(collected.clone()));
        // a state sent (its size said), drawn with its drawing's own time, another that failed to draw
        for_tv("fork-key-diag", || sent_with("fork-key-diag", "v1", serde_json::Map::new(), false, Some(4321)));
        drawn_said("fork-key-diag", "v1", "35", "12", "", "", "");
        drawn_said("fork-key-diag", "v2", "", "", "TypeError%3A%20x%20is%20undefined", "", "");
        // a phone's bubbles drawn: fitted at 2.0.3's first size; and a long chat, its letters smaller than clear
        drawn_said("fork-key-diag", "v3", "30", "9", "", "26.8,26.8,22.2,1.00,1.00", "");
        drawn_said("fork-key-diag", "v4", "31", "10", "", "18.5%2C26.8%2C22.2%2C1.10%2C1.60", "");
        drawn_said("fork-key-diag", "v5", "32", "11", "", "26.8,x,22.2,1,1", "");
        // this copy's overlays drawn: the scene's prompt and the card shown, one bottom-right prompt of two gave way;
        // and a report that isn't one
        drawn_said("fork-key-diag", "v6", "33", "12", "", "", "scene%3A1%2F1%2Cvehicle%3A9%2F9%2Cprompts%3A1%2F2");
        drawn_said("fork-key-diag", "v7", "33", "12", "", "", "scene:2/1");
        // the TV's next request long after its last answer: a gap
        LAST_ANSWER.lock().unwrap().iter_mut().filter(|(t, _)| *t == tv_tag("fork-key-diag")).for_each(|(_, at)| *at -= TV_GAP_MS + 500);
        for_tv("fork-key-diag", || ());
        // and right after: none
        for_tv("fork-key-diag", || ());
        linelog::set_collector(None);
        let v = collected.lock().unwrap().clone();
        let tag = tv_tag("fork-key-diag");
        let sent = v.iter().find(|e| e["ev"] == "tv_sent" && e["version"] == "v1").expect("sent");
        assert_eq!(sent["bytes"], 4321);
        let js = v.iter().find(|e| e["ev"] == "tv_draw_js").expect("the drawing's own time");
        assert_eq!((js["version"].as_str(), js["js_ms"].as_u64()), (Some("v1"), Some(12)));
        assert!(v.iter().any(|e| e["ev"] == "tv_drawn" && e["version"] == "v1" && e["draw_ms"] == 35));
        let fits: Vec<&Value> = v.iter().filter(|e| e["ev"] == "tv_phone_fit").collect();
        assert_eq!(fits.len(), 2, "not a fit, none: {fits:?}");
        assert_eq!((fits[0]["version"].as_str(), fits[0]["fs"].as_f64(), fits[0]["under_clear"].as_bool()), (Some("v3"), Some(26.8), Some(false)));
        assert_eq!((fits[1]["fs"].as_f64(), fits[1]["clear"].as_f64(), fits[1]["wide"].as_f64(), fits[1]["under_clear"].as_bool()), (Some(18.5), Some(22.2), Some(1.6), Some(true)));
        assert!(phone_fit("1,2,3,4").is_none() && phone_fit("1,2,3,4,-5").is_none() && phone_fit("").is_none());
        let hud: Vec<&Value> = v.iter().filter(|e| e["ev"] == "tv_hud_drawn").collect();
        assert_eq!(hud.len(), 1, "{hud:?}");
        assert_eq!((hud[0]["version"].as_str(), &hud[0]["drawn"]), (Some("v6"), &json!({ "scene": [1, 1], "vehicle": [9, 9], "prompts": [1, 2] })));
        assert!(hud_drawn("").is_none() && hud_drawn("scene:1").is_none() && hud_drawn("a b:1/1").is_none());
        let err = v.iter().find(|e| e["ev"] == "tv_draw_error").expect("the fault");
        assert_eq!((err["tv"].as_str(), err["version"].as_str(), err["error"].as_str()), (Some(tag.as_str()), Some("v2"), Some("TypeError: x is undefined")));
        let gaps: Vec<&Value> = v.iter().filter(|e| e["ev"] == "tv_gap").collect();
        assert_eq!(gaps.len(), 1, "{gaps:?}");
        assert!(gaps[0]["gap_ms"].as_u64().unwrap_or(0) >= TV_GAP_MS, "{gaps:?}");
    }

    #[test]
    fn fork_tv_drawn_time_is_the_network_halved_plus_the_drawing() {
        // sent at 1000, the answer back at 1100, 40 ms of it drawing: 30 ms each way
        assert_eq!(estimate(1000, 1100, 40), 1070);
        // a TV clock that says it took longer than the whole round trip: no network time
        assert_eq!(estimate(1000, 1020, 50), 1050);
        assert_eq!(number("12.6"), 13);
        assert_eq!(number("-3"), 0);
        assert_eq!(number("x"), 0);
    }

    #[test]
    fn fork_tv_sent_and_drawn_are_logged_for_a_connected_tv_only() {
        use std::io::{Read, Write};
        use std::net::TcpStream;
        use std::sync::Arc;
        let _g = linelog::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let get = |port: u16, target: &str| -> String {
            let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
            c.write_all(format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n").as_bytes()).unwrap();
            let mut all = Vec::new();
            c.read_to_end(&mut all).unwrap();
            String::from_utf8_lossy(&all).to_string()
        };
        let dir = std::env::temp_dir().join(format!("vit-fork-tv-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let live = Arc::new(crate::live::Live::default());
        live.tvs.load(dir.join("tvs.json"));
        live.tvs.add(crate::tv::PairedTv { id: "tv-fork".into(), name: "TV".into(), token: "fork-key-1".into(), off: false });
        let server = crate::tv_server::TvServer::start(0, Arc::new(Mutex::new(crate::config::Config::default())), live.clone(), None).unwrap();
        // with the log off, the page isn't asked to answer back
        assert!(!get(server.port, "/tv.json?t=fork-key-1&h=").contains("X-Ack"));
        let collected = Arc::new(Mutex::new(Vec::new()));
        linelog::set_collector(Some(collected.clone()));
        let answer = get(server.port, "/tv.json?t=fork-key-1&h=");
        assert!(answer.contains("X-Ack: 1\r\n"), "{answer}");
        let version = answer.lines().find_map(|l| l.strip_prefix("X-State: ")).unwrap().trim().to_string();
        assert!(get(server.port, &format!("/tv/drawn?t=fork-key-1&h={version}&draw=12")).starts_with("HTTP/1.1 200"));
        // another key gets nothing, and logs nothing
        assert!(get(server.port, "/tv/drawn?t=wrong&h=x&draw=1").starts_with("HTTP/1.1 403"));
        // (1.5.0) the TV switched off in the app: sent the overlays off, it draws nothing — said so, no line on it
        live.shown.lock().unwrap().insert("subtitles".into(), serde_json::json!({ "at": 1234 }));
        live.tvs.set_on("tv-fork", false);
        let off = get(server.port, &format!("/tv.json?t=fork-key-1&h={version}"));
        let off_version = off.lines().find_map(|l| l.strip_prefix("X-State: ")).unwrap().trim().to_string();
        linelog::set_collector(None);
        server.stop();
        let events = collected.lock().unwrap().clone();
        let tag = tv_tag("fork-key-1");
        assert!(events.iter().any(|e| e["ev"] == "tv_sent" && e["tv"] == tag.as_str() && e["version"] == version.as_str()));
        let drawn = events.iter().find(|e| e["ev"] == "tv_drawn" && e["tv"] == tag.as_str()).expect("tv_drawn");
        assert_eq!(drawn["draw_ms"], 12);
        assert!(drawn["est"].as_u64().unwrap() >= drawn["sent"].as_u64().unwrap() + 12);
        let sent_off = events.iter().find(|e| e["ev"] == "tv_sent" && e["version"] == off_version.as_str()).expect("the state sent switched off");
        assert_eq!((sent_off["off"].as_bool(), sent_off["shown"].as_object().map(|m| m.len())), (Some(true), Some(0)), "{sent_off}");
        assert!(!events.iter().any(|e| e.to_string().contains("fork-key-1")), "the key never goes into the log");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn fork_tv_keys_never_go_into_the_log() {
        let tag = tv_tag("secret-key-123");
        assert_eq!(tag.len(), 8);
        assert!(!tag.contains("secret"));
        assert_eq!(tag, tv_tag("secret-key-123"));
    }
}
