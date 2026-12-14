//! Evidence for the field tests (see FORK.md: "أدوات التشخيص"): what the app read, what it decided and what a
//! TV was sent, put side by side so a problem seen on the TV can be traced to the step it came from — the
//! picture's region found, the reading, the lines grouped, the translation, or the drawing.
//!
//! Two parts, both for measurements only (they change nothing the app reads, translates or shows):
//! - in the measurement log (while it's on): the state each TV is sent, short (`tv_state`: each piece's
//!   English and Arabic, its icons counted, its pictures left out); a followed page's checks (`page_check`:
//!   what the original's own tests found changed on screen, and by how much); a page's layout as it goes up
//!   (`page_layout`); which page each TV got (`tv_page`: the one for old browsers or the usual); the phone's pieces as
//!   read and as shown (`phone_state`: the English read next to the
//!   Arabic, where only the Arabic goes to the TV) and its screen's box, found and kept (`phone_box`); (2.0.3) the
//!   phone read whole once still (`phone_whole`: its time, reader, lines and pieces) and the buttons that make a
//!   phone-shaped screen a phone or not (`phone_buttons`);
//! - a moment marked (the app's button, the home-network page's 🚩, or a check of the app's own): the app
//!   saves the frames it read around it and the states the TVs were sent (src-tauri's fork_evidence.rs),
//!   while this copy's switch for it is on (fork-settings.json: `evidence`, off by default).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use serde_json::{json, Value};

use crate::frame::FrameData;
use crate::screens::{self, Rect, ScreenLayout};

use super::linelog;

// ------------------------------------------------------------------------------------- marking a moment

static ON: AtomicBool = AtomicBool::new(false);

/// What saves the evidence of a moment marked (the app's recorder): told who marked it ("app", "phone",
/// "auto:<what>"), it answers the moment's number in this session, or why there's none.
pub type Marker = Box<dyn Fn(&str) -> Result<u64, String> + Send + Sync>;
static MARKER: Mutex<Option<Marker>> = Mutex::new(None);

/// The switch (fork-settings.json: `evidence`).
pub fn set_on(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// The app's recorder (None: none).
pub fn set_marker(m: Option<Marker>) {
    *MARKER.lock().unwrap() = m;
}

/// A moment marked by `who`: the recorder saves what was on screen around it.
pub fn mark(who: &str) -> Result<u64, String> {
    if !on() {
        return Err("the evidence recorder is off".into());
    }
    let m = MARKER.lock().unwrap();
    let r = match m.as_ref() {
        Some(f) => f(who),
        None => Err("no recorder".into()),
    };
    if let Ok(n) = r {
        linelog::emit("evidence", json!({ "n": n, "by": who }));
    }
    r
}

/// The home-network page's 🚩 (`POST /fork/mark`): its answer (status line, JSON).
pub fn mark_from_page() -> (&'static str, String) {
    match mark("phone") {
        Ok(n) => ("200 OK", json!({ "ok": true, "n": n }).to_string()),
        Err(e) => ("409 Conflict", json!({ "ok": false, "error": e }).to_string()),
    }
}

/// The home-network page's state (`/live.json`): its 🚩 shows while the recorder is on.
pub fn lan_status(body: &mut Value) {
    body["fork_mark"] = Value::Bool(on());
}

// ------------------------------------------------------------------------------------- short states

/// A state with its pictures left out (PNG data URLs, a game icon's segment): "data:<type>;<length>".
pub fn strip(v: &Value) -> Value {
    match v {
        Value::String(s) if s.starts_with("data:") || s.starts_with("icon:") => {
            let kind = s.split([';', ',']).next().unwrap_or("data:");
            Value::String(format!("{kind};{}", s.len()))
        }
        Value::Array(a) => Value::Array(a.iter().map(strip).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), strip(x))).collect()),
        other => other.clone(),
    }
}

/// A translation's segments as one text, each game icon a 🎮 (and how many there are).
fn segments_text(segs: &Value) -> (String, usize) {
    let mut text = String::new();
    let mut icons = 0;
    for s in segs.as_array().into_iter().flatten() {
        let t = s.get(0).and_then(Value::as_str).unwrap_or("");
        let c = s.get(1).and_then(Value::as_str).unwrap_or("");
        if c.starts_with("icon:") {
            icons += 1;
            text.push('🎮');
        } else {
            text.push_str(t);
        }
    }
    (text, icons)
}

fn ex(v: &Value) -> Value {
    Value::String(linelog::excerpt(v.as_str().unwrap_or("")))
}

/// A page as it's shown, short: its title, tabs, lines, buttons and boxes, each in English and Arabic.
pub fn page_summary(s: &Value) -> Value {
    if s.is_null() {
        return Value::Null;
    }
    let pairs = |k: &str, n: usize| -> Value {
        s[k].as_array()
            .map(|a| a.iter().take(n).map(|x| json!([ex(&x["en"]), ex(&x["ar"]), x["selected"].as_bool().unwrap_or(false)])).collect())
            .unwrap_or_default()
    };
    let rect = |r: &Value| -> Value { json!([r["x"], r["y"], r["w"], r["h"]]) };
    json!({
        "id": s["id"],
        "title": [ex(&s["title_en"]), ex(&s["title_ar"])],
        "labels": pairs("labels", 24),
        "menu": s["menu"].as_array().map(|a| a.iter().take(60).map(|m| json!([ex(&m["en"]), ex(&m["ar"]), rect(&m["rect"]), m["icons"].as_array().map_or(0, Vec::len)])).collect::<Vec<_>>()).unwrap_or_default(),
        "buttons": pairs("buttons", 12),
        "cards": s["cards"].as_array().map(|a| a.iter().map(|c| json!({
            "rect": rect(&c["rect"]), "title": [ex(&c["title_en"]), ex(&c["title_ar"])], "text": [ex(&c["text_en"]), ex(&c["text_ar"])],
            "rows": c["rows"].as_array().map(|r| r.iter().map(|x| json!([ex(&x["en"]), ex(&x["ar"]), ex(&x["value_en"]), ex(&x["value_ar"])])).collect::<Vec<_>>()).unwrap_or_default(),
            // (its short lines after their icons — "EMPTY PARKING SPOT" under a garage's name, the card's only words —
            // and its heading: without them a card of short lines was logged empty, 12-12 18:31)
            "sub": c["sub"].as_array().map(|r| r.iter().map(|x| json!([ex(&x["en"]), ex(&x["ar"]), x["icon"].as_str().is_some_and(|i| !i.is_empty())])).collect::<Vec<_>>()).unwrap_or_default(),
            "head": [ex(&c["head_en"]), ex(&c["head_ar"])],
        })).collect::<Vec<_>>()).unwrap_or_default(),
    })
}

/// The phone as it's shown, short: where its screen is, and each piece's Arabic (with what else it has).
pub fn phone_summary(p: &Value) -> Value {
    if p.is_null() {
        return Value::Null;
    }
    let piece = |x: &Value| {
        json!({
            "ar": ex(&x["ar"]), "name": x["name"], "rect": x["rect"], "pending": x["pending"].as_bool().unwrap_or(false),
            "avatar": !x["avatar"].is_null(), "emoji": x["emoji"].as_array().map_or(0, Vec::len), "title": x["title"].as_bool().unwrap_or(false),
        })
    };
    if !p["chat"].is_null() {
        return json!({ "chat": piece(&p["chat"]) });
    }
    json!({
        "screen": p["screen"], "list": p["list"], "turn": p["turn"],
        "pieces": p["pieces"].as_array().map(|a| a.iter().map(piece).collect::<Vec<_>>()).unwrap_or_default(),
        "photos": p["photos"].as_array().map_or(0, Vec::len), "stickers": p["stickers"].as_array().map_or(0, Vec::len),
    })
}

/// The state a TV is sent (`live::overlay_state`), short: what it shows.
pub fn tv_summary(state: &Value) -> Value {
    let shown: serde_json::Map<String, Value> = state["shown"]
        .as_object()
        .map(|m| {
            m.iter()
                .map(|(area, ev)| {
                    let (ar, icons_ar) = segments_text(&ev["segments"]);
                    let (_, icons_en) = segments_text(&ev["en_segments"]);
                    (area.clone(), json!({ "en": ex(&ev["en"]), "ar": linelog::excerpt(&ar), "icons_en": icons_en, "icons_ar": icons_ar, "at": ev["at"] }))
                })
                .collect()
        })
        .unwrap_or_default();
    json!({
        "overlays": state["overlays"],
        "shown": shown,
        "covers": state["covers"].as_object().map(|m| m.keys().cloned().collect::<Vec<_>>()).unwrap_or_default(),
        "screen": page_summary(&state["screen"]),
        "reason": strip(&state["reason"]),
        "phone": phone_summary(&state["phone"]),
        // (the buttons page beside the others, the bottom right's: 2.0.3's own; and this copy's own overlays, fork/hud.rs)
        "buttons": page_summary(&state["buttons"]),
        "fork_hud": hud_summary(&state["fork_hud"]),
        // (2.0.3's help box, top left: its Arabic as sent — when it reached the TV, beside `help_read`)
        "help": ex(&state["help"]["ar"]),
    })
}

/// This copy's own overlays as sent (fork/hud.rs, `state["fork_hud"]`), short: each one's kind and its words, English
/// and Arabic (a card's name and rows).
pub fn hud_summary(v: &Value) -> Value {
    let Some(list) = v.as_array() else { return Value::Null };
    let pairs = |a: &Value| -> Vec<Value> { a.as_array().map(|a| a.iter().take(12).map(|x| json!([ex(&x["en"]), ex(&x["ar"])])).collect()).unwrap_or_default() };
    list.iter()
        .map(|l| match l["fork_kind"].as_str() {
            Some("vehicle") => json!({
                "kind": "vehicle", "name": ex(&l["name"]),
                "rows": l["rows"].as_array().map(|r| r.iter().take(12).map(|x| json!([ex(&x["en"]), ex(&x["ar"]), ex(&x["value_en"]), ex(&x["value_ar"])])).collect::<Vec<_>>()).unwrap_or_default(),
            }),
            Some("scene") => json!({ "kind": "scene", "items": pairs(&l["items"]) }),
            _ => json!({ "kind": "prompts", "items": pairs(&l["buttons"]) }),
        })
        .collect()
}

/// A TV's page asked for (`/tv`): which page it got — the one made for old browsers (Chromium 83 and older: LG webOS 3
/// to 6, since 1.6.5) or the usual — and its browser's Chromium version, so a problem on one page can be told from the
/// other. The TV by its tag, never its key; nothing else of the user agent.
pub fn tv_page(token: &str, user_agent: &str, legacy: bool) {
    if !linelog::on() {
        return;
    }
    let chromium = user_agent.split("Chrome/").nth(1).and_then(|v| v.split('.').next()).and_then(|v| v.parse::<u32>().ok());
    let webos = user_agent.contains("Web0S") || user_agent.contains("webOS");
    linelog::emit("tv_page", json!({ "tv": super::tv_timing::tv_tag(token), "legacy": legacy, "chromium": chromium, "webos": webos }));
}

/// The last state logged (its text): one `tv_state` per change.
static LAST_TV: Mutex<String> = Mutex::new(String::new());

/// A TV (`tv`: its tag) was just sent `state`: logged when what it shows changed.
pub fn tv_sent(tv: &str, state: &Value) {
    if !linelog::on() {
        return;
    }
    let s = tv_summary(state);
    let text = s.to_string();
    {
        let mut last = LAST_TV.lock().unwrap();
        if *last == text {
            return;
        }
        *last = text;
    }
    linelog::emit("tv_state", json!({ "tv": tv, "state": s }));
}

// ------------------------------------------------------------------------------------- a followed page

/// How much a region's picture changed since `sig` was taken: the original's own measure
/// (`screens::region_same`: under 6 is the same).
pub fn region_diff(f: &FrameData, r: &Rect, sig: &[u8]) -> u32 {
    if sig.is_empty() {
        return 0;
    }
    let now = screens::region_sig(f, r);
    now.iter().zip(sig).map(|(a, b)| a.abs_diff(*b) as u32).sum::<u32>() / sig.len() as u32
}

static PAGE_CHECK: Mutex<Option<(Instant, String)>> = Mutex::new(None);

/// A followed page checked on this frame (the original's tests: `gone` — a line, a tab or the button row
/// changed; `changed` — the content area; `due` — the 3 s read; `known` — an earlier state of the tab):
/// logged when it leads anywhere, with each part found changed and by how much.
#[allow(clippy::too_many_arguments)]
pub fn page_check(f: &FrameData, old: &ScreenLayout, buttons_rect: &Rect, gone: bool, changed: bool, due: bool, settling: bool, known: bool) {
    if !linelog::on() || !(gone || changed || due) {
        return;
    }
    let mut parts = Vec::new();
    for (i, m) in old.menu.iter().enumerate() {
        let d = region_diff(f, &m.rect, &m.sig);
        if d >= 6 {
            parts.push(json!({ "k": "menu", "i": i, "en": linelog::excerpt(&m.en), "d": d }));
        }
    }
    for (i, l) in old.labels.iter().enumerate() {
        let d = region_diff(f, &l.rect, &l.sig);
        if d >= 6 {
            parts.push(json!({ "k": "label", "i": i, "en": linelog::excerpt(&l.en), "d": d }));
        }
    }
    let d = region_diff(f, buttons_rect, &old.buttons_sig);
    if d >= 6 {
        parts.push(json!({ "k": "buttons", "d": d }));
    }
    // (once in a quarter of a second, unless what changed is another set of parts)
    let key = format!("{gone}{changed}{due}{known}{}", parts.iter().map(|p| format!("{}{}", p["k"], p["i"])).collect::<String>());
    {
        let mut last = PAGE_CHECK.lock().unwrap();
        if last.as_ref().is_some_and(|(t, k)| *k == key && t.elapsed().as_millis() < 250) {
            return;
        }
        *last = Some((Instant::now(), key));
    }
    let tab = screens::selected_tab_name(old).unwrap_or("");
    linelog::emit(
        "page_check",
        json!({ "page": old.id, "tab": linelog::excerpt(tab), "frame": f.seq, "gone": gone, "changed": changed, "due": due, "settling": settling, "known": known, "parts": parts }),
    );
}

/// A page's layout as it goes up (or changes): logged short.
pub fn page_layout(l: &ScreenLayout) {
    if !linelog::on() {
        return;
    }
    let v = serde_json::to_value(l).unwrap_or_default();
    linelog::emit("page_layout", json!({ "page": page_summary(&v) }));
}

// ------------------------------------------------------------------------------------- the phone

/// The phone's state sent to the window and the TVs (`v`), and its pieces as read (`read`: each one's
/// English and what was found with it): logged together, the English next to the Arabic.
pub fn phone_state(v: &Value, read: Vec<Value>) {
    if !linelog::on() {
        return;
    }
    linelog::emit("phone_state", json!({ "shown": phone_summary(v), "read": read }));
}

/// A piece of the phone as read, for `phone_state`.
pub fn phone_piece(en: &str, rect: (u32, u32, u32, u32), title: bool, avatar: bool, emoji: usize) -> Value {
    json!({ "en": linelog::excerpt(en), "rect": [rect.0, rect.1, rect.2, rect.3], "title": title, "avatar": avatar, "emoji": emoji })
}

static PHONE_BOX: Mutex<Option<(Instant, [u32; 8])>> = Mutex::new(None);

/// The phone's screen this pass: the box found (`found`) and the one kept (`kept`, made steady by the original's
/// `phone::steady_screen`): logged when either changes (at most every 100 ms), so a phone growing and shrinking
/// shows which of the two moved.
pub fn phone_box(found: (u32, u32, u32, u32), kept: (u32, u32, u32, u32)) {
    if !linelog::on() {
        return;
    }
    let now = [found.0, found.1, found.2, found.3, kept.0, kept.1, kept.2, kept.3];
    {
        let mut last = PHONE_BOX.lock().unwrap();
        if last.as_ref().is_some_and(|(t, b)| *b == now || t.elapsed().as_millis() < 100) {
            return;
        }
        *last = Some((Instant::now(), now));
    }
    linelog::emit("phone_box", json!({ "found": &now[..4], "kept": &now[4..] }));
}

// ------------------------------------------------------------------------------------- 2.0.3: the phone read whole

/// (2.0.3) GTA VI's phone read whole (the original's `engine::phone_whole`, once the screen is still): how long the read
/// took and with which reader, its lines, the chat's name and what was made of them — each piece's kind, sender,
/// English and emojis — before their translation (on its own thread) and the TV.
pub fn phone_whole(took: std::time::Duration, paddle: bool, lines: usize, title: &str, items: &[(&str, &str, &str, usize)]) {
    if !linelog::on() {
        return;
    }
    let ms = (took.as_secs_f64() * 10_000.0).round() / 10.0;
    let items: Vec<Value> = items.iter().map(|(k, from, en, emojis)| json!({ "k": k, "from": linelog::excerpt(from), "en": linelog::excerpt(en), "emojis": emojis })).collect();
    linelog::emit("phone_whole", json!({ "ms": ms, "reader": if paddle { "paddle" } else { "system" }, "lines": lines, "title": linelog::excerpt(title), "items": items }));
}

/// (2.0.3) A failure of the phone's read or of its translation (the original's "Phone: …" status line, which shows for
/// a moment in the app only): logged, so a phone that never got translated says why.
pub fn phone_error(e: &str) {
    if !linelog::on() {
        return;
    }
    linelog::emit("phone_error", json!({ "error": linelog::excerpt(e) }));
}

// -------------------------------------------------------------------------------------------- 2.0.3: the help box

/// (2.0.3) GTA VI's help box read (the original's, once its picture changed — `helpbox::find` saw its first line's row
/// dark with light letters): how long the read took and with which reader, and its English — none when nothing was
/// read there (a scene's lights on a dark ground taken for its row). With `tv_state`'s `help`, when its Arabic went up.
pub fn help_read(took: std::time::Duration, paddle: bool, en: Option<&str>) {
    if !linelog::on() {
        return;
    }
    let ms = (took.as_secs_f64() * 10_000.0).round() / 10.0;
    linelog::emit("help_read", json!({ "ms": ms, "reader": if paddle { "paddle" } else { "system" }, "en": en.map(linelog::excerpt) }));
}

static PHONE_BUTTONS: Mutex<Option<(Vec<String>, bool)>> = Mutex::new(None);

/// (2.0.3) The buttons read at the bottom right while a phone-shaped screen is found, and whether the original took them
/// for a phone's (`is_phone`): logged when either changes — a sign, a card or a page with "BACK" taken for a phone shows
/// here, and a phone missed for its buttons too.
pub fn phone_buttons(read: &[((u32, u32, u32, u32), String)], is_phone: bool) {
    if !linelog::on() {
        return;
    }
    let words: Vec<String> = read.iter().map(|(_, t)| linelog::excerpt(t)).collect();
    {
        let mut last = PHONE_BUTTONS.lock().unwrap();
        if last.as_ref().is_some_and(|(w, p)| *w == words && *p == is_phone) {
            return;
        }
        *last = Some((words.clone(), is_phone));
    }
    linelog::emit("phone_buttons", json!({ "buttons": words, "is_phone": is_phone }));
}

static MARKS: AtomicU64 = AtomicU64::new(0);

/// A number for the next moment marked in this session (the recorder's).
pub fn next_mark() -> u64 {
    MARKS.fetch_add(1, Ordering::Relaxed) + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fork_the_phone_read_whole_and_its_buttons_are_logged() {
        let _g = linelog::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let c = std::sync::Arc::new(Mutex::new(Vec::new()));
        linelog::set_collector(Some(c.clone()));
        let b = |t: &str| ((1u32, 2u32, 3u32, 4u32), t.to_string());
        // the buttons: logged once, again when they or the verdict change
        phone_buttons(&[b("BACK"), b("SCRAP")], true);
        phone_buttons(&[b("BACK"), b("SCRAP")], true);
        phone_buttons(&[b("BACK"), b("SCRAP")], false);
        phone_buttons(&[b("SELECT"), b("BACK")], false);
        phone_whole(std::time::Duration::from_millis(1234), true, 7, "Brian", &[("msg", "Brian", "Package dropped", 1), ("me", "", "ok", 0)]);
        linelog::set_collector(None);
        let v = c.lock().unwrap().clone();
        let buttons: Vec<&Value> = v.iter().filter(|e| e["ev"] == "phone_buttons").collect();
        assert_eq!(buttons.len(), 3, "{buttons:?}");
        assert_eq!(buttons[0]["buttons"], json!(["BACK", "SCRAP"]));
        assert_eq!((buttons[0]["is_phone"].as_bool(), buttons[1]["is_phone"].as_bool()), (Some(true), Some(false)));
        let w = v.iter().find(|e| e["ev"] == "phone_whole").expect("the read whole");
        assert_eq!((w["ms"].as_f64(), w["reader"].as_str(), w["lines"].as_u64(), w["title"].as_str()), (Some(1234.0), Some("paddle"), Some(7), Some("Brian")));
        assert_eq!(w["items"][0], json!({ "k": "msg", "from": "Brian", "en": "Package dropped", "emojis": 1 }));
        assert_eq!(w["items"].as_array().map(Vec::len), Some(2));
    }

    #[test]
    fn fork_a_cards_short_lines_and_heading_are_logged_with_its_page() {
        // (the player's garage at 18:31: its name, no sentence, one short line after its icon)
        let card = crate::screens::Card {
            title_en: "PORT GELLHORN STATION GARAGE".into(),
            title_ar: "PORT GELLHORN STATION GARAGE".into(),
            sub: vec![crate::screens::CardLine { en: "EMPTY PARKING SPOT".into(), ar: "مكان وقوف سيارات شاغر".into(), icon: "data:image/png;base64,AA".into(), ..Default::default() }],
            head_en: "DUNK'S ROBBERY TIPS".into(),
            ..Default::default()
        };
        let l = crate::screens::ScreenLayout { id: "gta6_pause".into(), cards: vec![card], ..Default::default() };
        let v = page_summary(&serde_json::to_value(&l).unwrap());
        assert_eq!(v["cards"][0]["text"], json!(["", ""]));
        assert_eq!(v["cards"][0]["sub"], json!([["EMPTY PARKING SPOT", "مكان وقوف سيارات شاغر", true]]));
        assert_eq!(v["cards"][0]["head"], json!(["DUNK'S ROBBERY TIPS", ""]));
    }

    #[test]
    fn fork_a_tv_state_short_keeps_the_text_and_counts_the_icons() {
        let state = json!({
            "overlays": true,
            "shown": { "help": {
                "en": "Press and hold the ⟦1⟧ button", "at": 5,
                "en_segments": [["Press and hold the ", null], ["", "icon:data:image/png;base64,AAAA"], [" button", null]],
                "segments": [["اضغط باستمرار على زر", null]],
            } },
            "covers": { "help": { "seq": 3 } },
            "screen": { "id": "gta6_pause", "title_en": "SETTINGS", "title_ar": "الإعدادات", "labels": [{ "en": "DISPLAY", "ar": "العرض", "selected": true }], "menu": [], "buttons": [{ "en": "Back", "ar": "رجوع", "icon": "data:image/png;base64,QUFB" }] },
            "phone": { "screen": [0.3, 0.2, 0.2, 0.6], "pieces": [{ "ar": "رسالة للاختبار", "rect": [0.31, 0.3, 0.1, 0.05], "emoji": ["data:image/png;base64,QQ=="], "avatar": null }] },
        });
        let s = tv_summary(&state);
        assert_eq!(s["shown"]["help"]["icons_en"], 1);
        assert_eq!(s["shown"]["help"]["icons_ar"], 0, "{s}");
        assert_eq!(s["shown"]["help"]["ar"], "اضغط باستمرار على زر");
        assert_eq!(s["covers"], json!(["help"]));
        assert_eq!(s["screen"]["title"], json!(["SETTINGS", "الإعدادات"]));
        assert_eq!(s["screen"]["labels"][0], json!(["DISPLAY", "العرض", true]));
        assert_eq!(s["phone"]["pieces"][0]["emoji"], 1);
        // (no picture in it)
        assert!(!s.to_string().contains("base64"), "{s}");
    }

    #[test]
    fn fork_pictures_are_left_out_of_a_state_with_their_size() {
        let (a, b) = ("data:image/png;base64,AAAA", "icon:data:image/png;base64,BB");
        let v = strip(&json!({ "a": a, "b": [b, "text"], "c": 3 }));
        assert_eq!(v, json!({ "a": format!("data:image/png;{}", a.len()), "b": [format!("icon:data:image/png;{}", b.len()), "text"], "c": 3 }));
    }

    #[test]
    fn fork_a_moment_is_marked_only_while_the_recorder_is_on() {
        set_marker(Some(Box::new(|who: &str| if who == "phone" { Ok(7) } else { Err("no".into()) })));
        set_on(false);
        assert!(mark("phone").is_err());
        assert_eq!(mark_from_page().0, "409 Conflict");
        set_on(true);
        assert_eq!(mark("phone"), Ok(7));
        assert_eq!(mark_from_page(), ("200 OK", json!({ "ok": true, "n": 7 }).to_string()));
        let mut body = json!({});
        lan_status(&mut body);
        assert_eq!(body["fork_mark"], true);
        set_on(false);
        set_marker(None);
    }

    #[test]
    fn fork_a_regions_change_is_the_originals_measure() {
        let (w, h) = (100u32, 50u32);
        let mut f = FrameData { w, h, rgba: vec![40u8; (w * h * 4) as usize], seq: 1 };
        let r = Rect { x: 0.1, y: 0.1, w: 0.5, h: 0.5 };
        let sig = screens::region_sig(&f, &r);
        assert_eq!(region_diff(&f, &r, &sig), 0);
        assert!(screens::region_same(&f, &r, &sig));
        for p in f.rgba.chunks_mut(4) {
            p[0] = 200;
            p[1] = 200;
            p[2] = 200;
        }
        assert!(region_diff(&f, &r, &sig) >= 6 && !screens::region_same(&f, &r, &sig));
    }
}
