//! The game's pages on Xbox (see FORK.md: "Game pages on Xbox"): the Xbox layer, `pages/gta6.fork.js`, added
//! after the game's pages script — the one the app carries, or a signed download once the app has checked its
//! signature as it always does — while the picture comes from an Xbox and the switch is on (fork-settings.json:
//! `xbox_pages`, off by default). The script, its check and the app's own way for every other source, or with the
//! switch off, stay exactly as they are: the script alone, as the original app loads it.

use std::sync::atomic::{AtomicBool, Ordering};

/// The layer, and the game it's written for.
const LAYER: &str = include_str!("../../pages/gta6.fork.js");
const GAME: &str = "gta6";
/// The app's own Xbox window, as Source names it (src-tauri's `xbox::TITLE`: a test there checks they agree).
pub const XBOX_WINDOW: &str = "Xbox — VI Translator";

static SWITCH: AtomicBool = AtomicBool::new(false);
static XBOX: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicBool = AtomicBool::new(false);

/// A source (`Config::window_title`) that is an Xbox: the app's own Xbox player (`xbox:…`), or its Xbox window
/// (Microsoft's player in the app's window).
pub fn is_xbox(source: &str) -> bool {
    source.starts_with("xbox:") || source == XBOX_WINDOW
}

/// The switch, as fork-settings.json has it (at the start, and whenever it's changed).
pub fn set_switch(on: bool) {
    SWITCH.store(on, Ordering::Relaxed);
    update();
}

/// The source in use (each reading pass: two comparisons).
pub fn follow(source: &str) {
    XBOX.store(is_xbox(source), Ordering::Relaxed);
    update();
}

/// The layer on now: the switch on and an Xbox the source.
pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

fn wanted(switch: bool, source_is_xbox: bool) -> bool {
    switch && source_is_xbox
}

fn update() {
    let now = wanted(SWITCH.load(Ordering::Relaxed), XBOX.load(Ordering::Relaxed));
    if ACTIVE.swap(now, Ordering::Relaxed) != now {
        // (the reader loads the game's script again when its generation moves on: with the layer, or without)
        crate::pagescript::GENERATION.fetch_add(1, Ordering::Relaxed);
    }
}

/// A light level of the game's picture as an Xbox's stream shows it: its levels dimmer (~0.86 × the game's, less
/// 12: the same menu measured in the console's own picture and in the stream, white 252 → 205, dark grey 90 → 59),
/// a few below that for a margin.
fn on_the_stream(level: u8) -> u8 {
    ((level as f64 * 0.86 - 12.0).floor() as i32 - 3).clamp(0, 255) as u8
}

/// The message bubble's light grey (chat.rs): its two thresholds as the original has them, or, while the layer is
/// on, as an Xbox's stream shows them (its grey, 140 to 230 over any scene in the game's own picture, is ~108 to
/// 186 there).
pub fn bubble_light(grey: u8, tinted: u8) -> (u8, u8) {
    if active() { (on_the_stream(grey), on_the_stream(tinted)) } else { (grey, tinted) }
}

/// The app's own PlayStation pictures for the game's icons in a line read (ocr.rs): not on an Xbox (its own
/// buttons cut from the line instead, as the game draws them).
pub fn carried_icons() -> bool {
    !active()
}

/// The script with the layer after it (the script's first lines — its version, the app version it needs — as
/// they are).
pub fn with_layer(script: &str) -> String {
    format!("{script}\n;\n{LAYER}")
}

/// The game's pages with the layer, while it's on and for its game: the script the app chose and checked, then
/// the layer. None — the app's own way, the script alone — otherwise, or if the two together don't load (a later
/// script the layer doesn't fit: said in the app's log, and the script works as the original's).
pub fn load(game: &str, script: &str, origin: &str) -> Option<crate::pagescript::Pages> {
    load_if(active(), game, script, origin)
}

fn load_if(on: bool, game: &str, script: &str, origin: &str) -> Option<crate::pagescript::Pages> {
    if !on || game != GAME {
        return None;
    }
    match crate::pagescript::Pages::load(&with_layer(script)) {
        Ok(mut p) => {
            p.version = crate::pagescript::version_of(script);
            p.origin = format!("{origin}, version {}, with the Xbox layer", p.version);
            Some(p)
        }
        Err(e) => {
            eprintln!("[pages] {game}: the Xbox layer doesn't load with the script ({origin}): {e:#}; the script alone");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::FrameData;
    use crate::ocr::{Ocr, RawWord, TextEngine};
    use crate::pagescript::Pages;
    use std::path::Path;

    /// The game's script the app carries.
    const SCRIPT: &str = include_str!("../../pages/gta6.js");

    /// Pixels only: these checks need no text read.
    struct NoText;
    impl TextEngine for NoText {
        fn read(&self, _: &[u8], _: u32, _: u32) -> anyhow::Result<Vec<RawWord>> {
            Ok(Vec::new())
        }
    }

    /// The stream's levels: an Xbox's whites at ~205 where the game's are 255, its darks as they are.
    fn dim(c: u8) -> u8 {
        if c <= 60 { c } else { (60.0 + (c as f64 - 60.0) * 145.0 / 195.0).round() as u8 }
    }

    /// One of the original's own test frames (tests/frames, 720p, from its PlayStation), as is or at an Xbox
    /// stream's levels.
    fn frame(name: &str, xbox: bool) -> FrameData {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/frames").join(name);
        let img = image::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())).to_rgba8();
        let (w, h) = img.dimensions();
        let mut rgba = img.into_raw();
        if xbox {
            for px in rgba.chunks_mut(4) {
                for c in &mut px[..3] {
                    *c = dim(*c);
                }
            }
        }
        FrameData { w, h, rgba, seq: 1 }
    }

    /// The layer's own Ⓑ (its PNG, from the layer's text).
    fn xbox_b() -> image::RgbaImage {
        use base64::Engine as _;
        let at = LAYER.find("pages.image(\"xbox_b\", \"").expect("the Ⓑ in the layer") + "pages.image(\"xbox_b\", \"".len();
        let b64 = &LAYER[at..at + LAYER[at..].find('"').unwrap()];
        image::load_from_memory(&base64::engine::general_purpose::STANDARD.decode(b64).unwrap()).unwrap().to_rgba8()
    }

    /// What a page's `present` says of a frame.
    fn present(p: &Pages, id: &str, f: &FrameData) -> Option<serde_json::Value> {
        p.present(id, f, &Ocr::with_engine(Box::new(NoText)))
    }

    #[test]
    fn fork_the_layer_loads_with_the_game_script_and_adds_no_page_or_switch() {
        let alone = Pages::load(SCRIPT).expect("the script");
        let with = Pages::load(&with_layer(SCRIPT)).expect("the script and the layer");
        let ids = |p: &Pages| p.list.iter().map(|i| i.id.clone()).collect::<Vec<_>>();
        let opts = |p: &Pages| p.options.iter().map(|o| (o.id.clone(), o.on, o.inherits.clone())).collect::<Vec<_>>();
        assert_eq!(ids(&alone), ids(&with));
        assert_eq!(opts(&alone), opts(&with));
        // (its first lines as the script's: the version a download is compared by, the app version it needs)
        assert_eq!(crate::pagescript::version_of(&with_layer(SCRIPT)), crate::pagescript::version_of(SCRIPT));
        assert!(with_layer(SCRIPT).starts_with(SCRIPT));
    }

    #[test]
    fn fork_the_layer_only_for_an_xbox_with_its_switch_on() {
        assert!(is_xbox("xbox:") && is_xbox("xbox:FD00AB12") && is_xbox(XBOX_WINDOW));
        assert!(!is_xbox("ps5:") && !is_xbox("PS Remote Play") && !is_xbox("screen:0") && !is_xbox("Xbox") && !is_xbox(""));
        assert!(wanted(true, true) && !wanted(false, true) && !wanted(true, false) && !wanted(false, false));
        // off, or another game: the app's own way (None: the script alone)
        assert!(load_if(false, "gta6", SCRIPT, "built in").is_none());
        assert!(load_if(true, "gta5", SCRIPT, "built in").is_none());
        let p = load_if(true, "gta6", SCRIPT, "built in").expect("with the layer");
        assert_eq!(p.version, crate::pagescript::version_of(SCRIPT));
        assert!(p.origin.contains("with the Xbox layer"), "{}", p.origin);
        // a script the layer doesn't load with: the script alone (None here)
        assert!(load_if(true, "gta6", "// pages-version: 99\nthis is not a script", "downloaded").is_none());
    }

    #[test]
    fn fork_the_streams_levels_for_the_engines_own_checks() {
        // (the bubble's grey, 140 to 230 in the game's own picture: ~108 to 186 on the stream)
        assert_eq!((on_the_stream(140), on_the_stream(195)), (105, 152));
        assert!(on_the_stream(230) >= 180 && on_the_stream(0) == 0 && on_the_stream(255) <= 207);
    }

    #[test]
    fn fork_the_map_at_an_xbox_streams_levels_is_found_with_the_layer() {
        let alone = Pages::load(SCRIPT).unwrap();
        let with = Pages::load(&with_layer(SCRIPT)).unwrap();
        // the original's own frame, its map with a mission's box: the script alone finds it (its own test)
        let k = present(&alone, "gta6_pause", &frame("map_box.png", false)).expect("found");
        assert_eq!(k["kind"], "hub", "{k}");
        // at an Xbox stream's levels (its whites 205): the script alone doesn't find the menu's bar (its whites
        // 210 and up); with the layer, the map and its box, where the game draws it
        let x = frame("map_box.png", true);
        let alone_k = present(&alone, "gta6_pause", &x);
        assert!(alone_k.as_ref().is_none_or(|k| k["kind"] != "hub" || k["box"].is_null()), "{alone_k:?}");
        let k = present(&with, "gta6_pause", &x).expect("found with the layer");
        assert_eq!(k["kind"], "hub", "{k}");
        let s = 1080.0 / 720.0;
        let b = &k["box"];
        let at = |n: &str| b[n].as_f64().unwrap_or(f64::NAN) * s;
        // (the game's box: x 1031 … 1565, y 437 … 641 at 1080p)
        assert!((at("x0") - 1031.0).abs() <= 6.0 && (at("x1") - 1565.0).abs() <= 6.0, "{k}");
        assert!((at("y0") - 437.0).abs() <= 8.0 && (at("y1") - 641.0).abs() <= 6.0, "{k}");
        assert!(b["line"]["colour"].is_string(), "the mission's line: {k}");
        // the map with no box, and the index open: as the original's own tests have them
        let k = present(&with, "gta6_pause", &frame("map_plain.png", true)).expect("the map");
        assert!(k["kind"] == "hub" && k["box"].is_null(), "{k}");
        let k = present(&with, "gta6_pause", &frame("map_index_box.png", true)).expect("the index");
        assert_eq!(k["kind"], "mapindex", "{k}");
    }

    /// The layer's checks, by name, from a page of the test's own.
    fn probe(layer: bool) -> Pages {
        let test = r#";pages.add({ id: "t_probe", present(f) {
            const s = f.h / 1080;
            return { back: backIcon(f), at: f.gameIconAt({ x: 0, y: 0, w: 40, h: 40 }), icon: vi.gameIcon("X"), x: BUTTON_TEXT.X, o: BUTTON_TEXT.CIRCLE, l1: BUTTON_TEXT.L1 };
        } });"#;
        let script = if layer { with_layer(SCRIPT) } else { SCRIPT.to_string() };
        Pages::load(&format!("{script}\n{test}")).expect("loads")
    }

    #[test]
    fn fork_xboxs_b_is_the_back_button_and_its_buttons_are_xboxs() {
        // a dark menu at 1080p with Xbox's Ⓑ where the game draws Back / Exit, bottom right
        let (w, h) = (1920u32, 1080u32);
        let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba([30, 30, 45, 255]));
        let b = xbox_b();
        image::imageops::overlay(&mut img, &b, 1852, 1023);
        let f = FrameData { w, h, rgba: img.into_raw(), seq: 1 };
        let alone = present(&probe(false), "t_probe", &f).unwrap();
        let with = present(&probe(true), "t_probe", &f).unwrap();
        assert!(alone["back"].is_null(), "PlayStation's ◎ only: {alone}");
        assert!(with["back"]["score"].as_f64().unwrap_or(0.0) >= 0.9, "{with}");
        // PlayStation's own pictures and names on the original's way; none of them with the layer
        assert!(alone["icon"].as_str().unwrap_or("").starts_with("data:image/png"), "{alone}");
        assert_eq!((alone["x"].as_str(), alone["o"].as_str()), (Some("✕"), Some("○")));
        assert_eq!((with["icon"].as_str(), with["at"].as_str()), (Some(""), Some("")), "{with}");
        assert_eq!((with["x"].as_str(), with["o"].as_str(), with["l1"].as_str()), (Some("Ⓐ"), Some("Ⓑ"), Some("LB")));
    }
}
