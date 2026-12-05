//! The colours measured from an Xbox's stream, at the console's levels on the TV (see FORK.md: "ألوان التلفاز").
//!
//! The TV shows the console's own picture (HDMI); the app reads the stream's, whose levels are dimmer — white 252 is
//! 205 there, a dark grey 90 is 59 (`xbox_pages::on_the_stream`). Every colour the app measures in the stream and the
//! TV draws over the game — a page's replicas (a tab's box, a menu's text, a card's backdrop and its gradient, a
//! button's word, a title), a subtitle's highlighted words and speaker's name, the phone — was drawn dimmer than the
//! game beside it. In the TV's state only (the app's window draws over the stream itself, at its levels), they're
//! taken back to the console's levels. Not the colours the pages script writes as they are (its constants: a title's
//! red, a white, a fallback grey — chosen as they're to be drawn), not the user's own style, not this copy's own
//! overlays (already at the console's levels). Only on an Xbox with the fixes on (`xbox_pages::fixes`).

use std::collections::HashSet;
use std::sync::RwLock;

use serde_json::Value;

use super::xbox_pages;

/// The colours the pages script (and the layer) write as they are: "#rrggbb", lower-case.
static CONSTANTS: RwLock<Option<HashSet<String>>> = RwLock::new(None);

/// The colours written in a pages script's text (with the layer): kept as they are on the TV.
pub fn script_constants(script: &str) {
    *CONSTANTS.write().unwrap() = Some(constants_in(script));
}

/// A stream's level at the console's (the inverse of `xbox_pages::on_the_stream`, as measured on the user's console).
pub fn on_the_console(level: u8) -> u8 {
    ((level as f64 + 12.0) / 0.86).round().clamp(0.0, 255.0) as u8
}

/// Each "#rrggbb" in a CSS colour (a gradient's stops too) at the console's levels, but the script's own.
pub fn css_on_the_console(css: &str, constants: &HashSet<String>) -> String {
    let b = css.as_bytes();
    let mut out = String::with_capacity(css.len());
    let mut i = 0;
    while i < b.len() {
        let hex = b[i] == b'#' && i + 7 <= b.len() && b[i + 1..i + 7].iter().all(u8::is_ascii_hexdigit) && b.get(i + 7).is_none_or(|c| !c.is_ascii_alphanumeric());
        if hex {
            let h = css[i..i + 7].to_ascii_lowercase();
            if constants.contains(&h) {
                out.push_str(&css[i..i + 7]);
            } else {
                let c = |k: usize| on_the_console(u8::from_str_radix(&h[k..k + 2], 16).unwrap_or(0));
                out.push_str(&format!("#{:02x}{:02x}{:02x}", c(1), c(3), c(5)));
            }
            i += 7;
        } else {
            let ch = css[i..].chars().next().unwrap_or(' ');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

/// A page's colour fields (screens.rs: `ScreenLayout`, its labels, buttons, menu text and cards).
const PAGE_KEYS: &[&str] = &["title_color", "bg", "fg", "border", "head_bg", "value_fg"];

fn page(v: &mut Value, constants: &HashSet<String>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m.iter_mut() {
                match x {
                    Value::String(s) if PAGE_KEYS.contains(&k.as_str()) => *s = css_on_the_console(s, constants),
                    // (pictures and words are no colours: only what's under objects and arrays)
                    Value::Object(_) | Value::Array(_) => page(x, constants),
                    _ => {}
                }
            }
        }
        Value::Array(a) => a.iter_mut().for_each(|x| page(x, constants)),
        _ => {}
    }
}

/// A line's segments ([text, colour]): a highlighted word's "#rrggbb", a speaker's "name:#rrggbb".
fn segments(v: &mut Value, constants: &HashSet<String>) {
    let Some(a) = v.as_array_mut() else { return };
    for seg in a {
        let Some(c) = seg.get_mut(1) else { continue };
        let Some(s) = c.as_str() else { continue };
        let now = if let Some(name) = s.strip_prefix("name:") {
            format!("name:{}", css_on_the_console(name, constants))
        } else if s.starts_with('#') {
            css_on_the_console(s, constants)
        } else {
            continue;
        };
        *c = Value::String(now);
    }
}

/// The TV's state (`live::overlay_state`): its page and its lines' measured colours at the console's levels.
pub fn apply(state: &mut Value) {
    if !xbox_pages::fixes() {
        return;
    }
    // (held apart from the TV's request: a fault here turns this off, not the TV — contain.rs)
    super::contain::run(super::contain::Part::TvLevels, || (), || {
        let constants = CONSTANTS.read().unwrap_or_else(std::sync::PoisonError::into_inner).clone().unwrap_or_default();
        apply_with(state, &constants);
    })
}

fn apply_with(state: &mut Value, constants: &HashSet<String>) {
    if let Some(screen) = state.get_mut("screen").filter(|s| !s.is_null()) {
        page(screen, constants);
    }
    // the phone (2.0.3's): the message bubble's grey, its text's and its name's (chat.rs), a group chat's senders'
    // names (its read's pieces), the screen's own — all measured in the stream, none the script's
    if let Some(phone) = state.get_mut("phone").filter(|p| !p.is_null()) {
        let measured = |v: &mut Value, keys: &[&str]| {
            for k in keys {
                if let Some(s) = v.get_mut(*k).and_then(|x| match x {
                    Value::String(s) => Some(s),
                    _ => None,
                }) {
                    *s = css_on_the_console(s, &HashSet::new());
                }
            }
        };
        measured(phone, &["screen_bg"]);
        if let Some(chat) = phone.get_mut("chat").filter(|c| !c.is_null()) {
            measured(chat, &["bg", "fg", "name_fg"]);
        }
        if let Some(items) = phone.get_mut("read").and_then(|r| r.get_mut("items")).and_then(Value::as_array_mut) {
            for it in items {
                measured(it, &["color"]);
            }
        }
    }
    if let Some(shown) = state.get_mut("shown").and_then(Value::as_object_mut) {
        for line in shown.values_mut() {
            if let Some(s) = line.get_mut("segments") {
                segments(s, constants);
            }
            if let Some(s) = line.get_mut("en_segments") {
                segments(s, constants);
            }
        }
    }
}

/// The colours written in a script's text ("#rrggbb", lower-case).
fn constants_in(script: &str) -> HashSet<String> {
    let mut set = HashSet::new();
    let b = script.as_bytes();
    for i in 0..b.len().saturating_sub(6) {
        if b[i] == b'#' && b[i + 1..i + 7].iter().all(u8::is_ascii_hexdigit) && b.get(i + 7).is_none_or(|c| !c.is_ascii_alphanumeric()) {
            set.insert(String::from_utf8_lossy(&b[i..i + 7]).to_ascii_lowercase());
        }
    }
    set
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fork_a_pages_measured_colours_at_the_consoles_levels_its_own_as_written() {
        let constants = constants_in("const FAILED_RED = \"#eb2537\"; const W = \"#ffffff\"; bg: \"#202020\"; // #abcdefg is no colour");
        assert_eq!(constants.len(), 3, "{constants:?}");
        let mut state = json!({
            "style": { "text_color": "#cdcdcd" },
            "screen": {
                "title_color": "#eb2537",
                "labels": [{ "en": "MAP", "bg": "#3b3b3b", "fg": "#cdcdcd", "rect": [0.1, 0.1, 0.1, 0.05] }],
                "buttons": [{ "en": "Back", "fg": "#ffffff", "icon": "data:image/png;base64,AB12CD#123456" }],
                "cards": [{ "bg": "linear-gradient(90deg, #1e1e2c 0%, #202020 50%)", "border": "#d27493", "head_bg": "rgba(18, 17, 32, 0.97)" }],
            },
            "shown": { "subtitles": {
                "segments": [["Lorem ", "name:#c89632"], ["ipsum", "#5a8cc8"], ["dolor", "dim"], ["", "icon:data:image/png;base64,QQ"], ["sit", null]],
                "en_segments": [["Lorem ipsum", null]],
            } },
            "fork_hud": [{ "fg": "#cdcdcd" }],
        });
        let before = state.clone();
        xbox_pages::test_active(Some(false));
        apply(&mut state);
        assert_eq!(state, before, "only on an Xbox with the fixes on");
        xbox_pages::test_active(None);
        apply_with(&mut state, &constants);
        let s = &state["screen"];
        // the script's own: as written
        assert_eq!(s["title_color"], "#eb2537");
        assert_eq!(s["buttons"][0]["fg"], "#ffffff");
        // measured: the stream's 205 is the console's 252
        assert_eq!(s["labels"][0]["fg"], "#fcfcfc");
        assert_eq!(s["labels"][0]["bg"], "#535353");
        assert_eq!(s["cards"][0]["bg"], "linear-gradient(90deg, #313141 0%, #202020 50%)");
        assert_eq!(s["cards"][0]["border"], "#ff95b9");
        assert_eq!(s["cards"][0]["head_bg"], "rgba(18, 17, 32, 0.97)");
        // (no colour field: a picture's text untouched)
        assert_eq!(s["buttons"][0]["icon"], "data:image/png;base64,AB12CD#123456");
        let seg = &state["shown"]["subtitles"]["segments"];
        assert_eq!(seg[0][1], "name:#f7bc48");
        assert_eq!(seg[1][1], "#77b1f7");
        assert_eq!(seg[2][1], "dim");
        assert_eq!(seg[3][1], "icon:data:image/png;base64,QQ");
        assert!(seg[4][1].is_null());
        // the user's style and this copy's own overlays: as they are
        assert_eq!(state["style"], before["style"]);
        assert_eq!(state["fork_hud"], before["fork_hud"]);
    }

    #[test]
    fn fork_the_phones_measured_colours_at_the_consoles_levels() {
        // a message sent's notice as measured in case 14 (its blue-grey #959eac on the stream), and a phone read whole
        // with a group chat's sender's name in colour, one with none
        let mut state = json!({
            "phone": {
                "chat": { "ar": "تم تسليم الطرد", "name": "جيسون", "bg": "#959eac", "fg": "#29303f", "name_fg": "#262c3b",
                          "avatar": "data:image/png;base64,AB#123456", "rect": [0.865, 0.828, 0.116, 0.094] },
                "screen": [0.36, 0.17, 0.24, 0.65], "screen_bg": "#cdcdcd",
                "read": { "items": [{ "k": "msg", "from": "Lucia", "color": "#5a8cc8", "text": "…" }, { "k": "me", "from": "", "color": "" }] },
            },
        });
        let before = state.clone();
        xbox_pages::test_active(Some(false));
        apply(&mut state);
        assert_eq!(state, before, "only on an Xbox with the fixes on");
        xbox_pages::test_active(None);
        apply_with(&mut state, &HashSet::new());
        let c = &state["phone"]["chat"];
        assert_eq!(c["bg"], "#bbc6d6");
        assert_eq!(c["fg"], "#3e4657");
        assert_eq!(c["name_fg"], "#3a4153");
        assert_eq!(state["phone"]["screen_bg"], "#fcfcfc");
        assert_eq!(state["phone"]["read"]["items"][0]["color"], "#77b1f7");
        // (no colour: as it is; words and pictures untouched)
        assert_eq!(state["phone"]["read"]["items"][1]["color"], "");
        assert_eq!(c["avatar"], before["phone"]["chat"]["avatar"]);
        assert_eq!(c["ar"], before["phone"]["chat"]["ar"]);
    }
}
