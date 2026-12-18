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
static FIXES_OFF: AtomicBool = AtomicBool::new(false);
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

/// The fixes over the layer turned off for comparing (fork-settings.json: `xbox_fixes_off`): the layer's own way then.
pub fn set_fixes_off(off: bool) {
    if FIXES_OFF.swap(off, Ordering::Relaxed) != off {
        // (the layer's own fixes are in its script: loaded again with them on or off)
        crate::pagescript::GENERATION.fetch_add(1, Ordering::Relaxed);
    }
}

/// The layer on, with this copy's fixes over it (page_keep, a help line's icons at the stream's levels, a misread tab
/// named, the map's own icons): all but while they're turned off for comparing.
pub fn fixes() -> bool {
    active() && !FIXES_OFF.load(Ordering::Relaxed)
}

/// The source in use (each reading pass: two comparisons).
pub fn follow(source: &str) {
    XBOX.store(is_xbox(source), Ordering::Relaxed);
    update();
}

/// The source in use an Xbox, as the reading pass last saw it (whatever the switch).
pub fn on_xbox() -> bool {
    // (in a test: as the test's own thread sets it, else not, whatever source another test's thread follows)
    #[cfg(test)]
    return TEST_XBOX.with(|c| c.get()).unwrap_or(false);
    #[cfg(not(test))]
    XBOX.load(Ordering::Relaxed)
}

/// The layer on now: the switch on and an Xbox the source.
pub fn active() -> bool {
    #[cfg(test)]
    if let Some(on) = TEST_ACTIVE.with(|c| c.get()) {
        return on;
    }
    ACTIVE.load(Ordering::Relaxed)
}

// (a test's own thread as if the layer were on or off, other tests untouched: each test runs on a thread of its own)
#[cfg(test)]
thread_local! {
    static TEST_ACTIVE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
pub(crate) fn test_active(on: Option<bool>) {
    TEST_ACTIVE.with(|c| c.set(on));
}

#[cfg(test)]
thread_local! {
    static TEST_XBOX: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// A test's own thread as if the source were an Xbox or not (`on_xbox`).
#[cfg(test)]
pub(crate) fn test_xbox(on: Option<bool>) {
    TEST_XBOX.with(|c| c.set(on));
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
pub fn on_the_stream(level: u8) -> u8 {
    ((level as f64 * 0.86 - 12.0).floor() as i32 - 3).clamp(0, 255) as u8
}

/// The message bubble's light grey (chat.rs): its two thresholds as the original has them, or, while the layer is
/// on, as an Xbox's stream shows them (its grey, 140 to 230 over any scene in the game's own picture, is ~108 to
/// 186 there).
pub fn bubble_light(grey: u8, tinted: u8) -> (u8, u8) {
    if active() { (on_the_stream(grey), on_the_stream(tinted)) } else { (grey, tinted) }
}

/// A light level the engine's own icon checks in a line read (ocr.rs: a solid bright shape between the words, an
/// OCR "word" that is a solid shape) count as an icon from: as the original has it, or, while the layer is on, as an
/// Xbox's stream shows it. The game draws its Xbox buttons white (255): on the stream they are ~205, under every
/// level the original's checks start from (220 to 245, and 200), so no white button in a line was ever found by its
/// shape on an Xbox (only one in a space wide enough between two words, cut as it is).
pub fn icon_light(level: u8) -> u8 {
    if fixes() { on_the_stream(level) } else { level }
}

/// The app's own PlayStation pictures for the game's icons in a line read (ocr.rs): not on an Xbox (its own
/// buttons cut from the line instead, as the game draws them).
pub fn carried_icons() -> bool {
    !active()
}

/// The script with the layer after it (the script's first lines — its version, the app version it needs — as
/// they are).
pub fn with_layer(script: &str) -> String {
    // (the colours the script and the layer write as they are: drawn so on the TV, see tv_levels)
    super::tv_levels::script_constants(&format!("{script}\n{LAYER}"));
    // (the layer's own fixes, on unless turned off for comparing: see `fixes`)
    format!("{script}\n;\nglobalThis.__fork_fixes = {};\n{LAYER}", !FIXES_OFF.load(Ordering::Relaxed))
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

    /// The game's info box in the original's frame "map_box.png" (720p): x 687 … 1043, y 291 … 427.
    const BOX_720: (u32, u32, u32, u32) = (687, 291, 1044, 428);

    /// The box's dark pixels (not its words, not its line) in `rect`, each given `colour(pixel, row)`.
    fn paint_box(f: &mut FrameData, (x0, y0, x1, y1): (u32, u32, u32, u32), colour: impl Fn([u8; 3], u32) -> [u8; 3]) {
        for y in y0..y1 {
            for x in x0..x1 {
                let i = ((y * f.w + x) * 4) as usize;
                let px = [f.rgba[i], f.rgba[i + 1], f.rgba[i + 2]];
                if px.iter().max().copied().unwrap_or(0) < 150 {
                    f.rgba[i..i + 3].copy_from_slice(&colour(px, y));
                }
            }
        }
    }

    /// The box as an Xbox draws it, lighter than PlayStation's (its solid part (21, 20, 34)): each of its dark pixels
    /// lifted by `lift`.
    fn xbox_box(f: &mut FrameData, lift: [u8; 3]) {
        paint_box(f, BOX_720, |px, _| [px[0].saturating_add(lift[0]), px[1].saturating_add(lift[1]), px[2].saturating_add(lift[2])]);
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
    fn fork_a_selected_tab_read_as_another_word_is_named_by_its_neighbours() {
        // the hub's row read with its selected tab "HAP" (the map's "MAP" on an Xbox picture; the translator made it
        // «هاب», and the map was read as an ordinary page): named MAP by the tabs either side, as the script names a
        // selected tab it couldn't read; a tab read right stays; too few tabs read either side: left as read
        let test = r#";pages.add({ id: "t_tabs", present(f) {
            const row = (sel, names) => names.map((en, i) => ({ en, ar: "", rect: { x: 0.3 + i * 0.1 }, selected: i === sel }));
            const misread = __fork_name_selected(row(1, ["JASON & LUCIA", "HAP", "BRIEF", "PROGRESS"]), TAB_NAMES, null);
            const right = __fork_name_selected(row(2, ["JASON & LUCIA", "MAP", "BRIEF", "PROGRESS"]), TAB_NAMES, null);
            const alone = __fork_name_selected(row(0, ["HAP", "BRIEF"]), TAB_NAMES, null);
            const settings = __fork_name_selected(row(2, ["CONTROL SCHEME", "CONTROLLER", "GAMEPIAY", "DISPLAY"]), TAB_NAMES, null);
            // (Xbox's bumpers read with the hub's row, its letters: not tabs; the selected tab stays the selected one)
            const bumpers = __fork_not_bumpers(row(2, ["LB", "JASON & LUCIA", "MAP", "BRIEF", "PROGRESS", "RB"]));
            return { misread: misread[1].en, ar: misread[1].ar, mapAr: ownWord("MAP"), right: right[2].en, alone: alone[0].en, settings: settings[2].en,
                     bumpers: bumpers.map((t) => t.en).join("|"), selected: (bumpers.find((t) => t.selected) || {}).en,
                     wrapped: typeof readTabs === "function" && String(readTabs).includes("nameSelected") && String(readTabs).includes("notBumpers") };
        } });"#;
        let p = Pages::load(&format!("{}\n{test}", with_layer(SCRIPT))).expect("loads");
        let f = FrameData { w: 64, h: 36, rgba: vec![0; 64 * 36 * 4], seq: 1 };
        let k = present(&p, "t_tabs", &f).expect("probed");
        assert_eq!(k["misread"], "MAP", "{k}");
        // (its Arabic the script's own word for the tab, in the app's language: none in a test's English)
        assert_eq!(k["ar"], k["mapAr"], "{k}");
        assert_eq!(k["right"], "BRIEF");
        assert_eq!(k["alone"], "HAP", "too few neighbours read: as read");
        assert_eq!(k["settings"], "GAMEPLAY", "{k}");
        assert_eq!((k["bumpers"].as_str(), k["selected"].as_str()), (Some("JASON & LUCIA|MAP|BRIEF|PROGRESS"), Some("MAP")), "{k}");
        assert_eq!(k["wrapped"], true);
    }

    #[test]
    fn fork_a_missions_title_the_script_took_for_a_place_is_translated() {
        // the map's box of "WORK FOR KENTON" (the player's frames): its title kept in English by the script, as a
        // place's name, "WORK" not among its verbs. With the layer: the app's to translate (no Arabic, not fixed). A
        // place's name, a name with "&" after its first word, a longer word, a title already translated: as they were
        let test = r#";pages.add({ id: "t_title", present(f) {
            const card = (en, ar, fixed) => __fork_task_title({ title_en: en, title_ar: ar, title_fixed: fixed, text_en: "x" });
            const pick = (c) => [c.title_ar, !!c.title_fixed];
            return {
                kenton: pick(card("WORK FOR KENTON", "WORK FOR KENTON", true)),
                lower: pick(card("Work for Kenton", "Work for Kenton", true)),
                leroys: pick(card("LEROY'S", "LEROY'S", true)),
                medusa: pick(card("LA MEDUSA", "LA MEDUSA", true)),
                workshop: pick(card("WORKSHOP", "WORKSHOP", true)),
                and: pick(card("WORK & PLAY", "WORK & PLAY", true)),
                done: pick(card("WORK FOR KENTON", "اعمل لدى كنتون", false)),
                none: __fork_task_title(null),
                script: typeof isPlaceName === "function" && isPlaceName("WORK FOR KENTON") && !isPlaceName("PICK UP ANOTHER GUN"),
                wrapped: typeof infoCard === "function" && String(infoCard).includes("taskTitle"),
            };
        } });"#;
        let p = Pages::load(&format!("{}\n{test}", with_layer(SCRIPT))).expect("loads");
        let f = FrameData { w: 64, h: 36, rgba: vec![0; 64 * 36 * 4], seq: 1 };
        let k = present(&p, "t_title", &f).expect("probed");
        // (the script's own rule, as it is: why the title stayed English)
        assert_eq!(k["script"], true, "{k}");
        assert_eq!(k["kenton"], serde_json::json!(["", false]), "{k}");
        assert_eq!(k["lower"], serde_json::json!(["", false]), "{k}");
        assert_eq!(k["leroys"], serde_json::json!(["LEROY'S", true]), "{k}");
        assert_eq!(k["medusa"], serde_json::json!(["LA MEDUSA", true]), "{k}");
        assert_eq!(k["workshop"], serde_json::json!(["WORKSHOP", true]), "{k}");
        assert_eq!(k["and"], serde_json::json!(["WORK & PLAY", true]), "{k}");
        assert_eq!(k["done"], serde_json::json!(["اعمل لدى كنتون", false]), "{k}");
        assert!(k["none"].is_null(), "{k}");
        assert_eq!(k["wrapped"], true, "{k}");
    }

    #[test]
    fn fork_the_maps_buttons_get_xboxs_own_icons_by_name() {
        let test = r#";pages.add({ id: "t_map", present(f) {
            const out = __fork_map_icons([
                { en: "EXIT", icon_rect: { x: 0.9, y: 0.9, w: 0.02, h: 0.03 }, icon: "data:image/png;base64,CUT" },
                { en: "2D VIEW", icon_rect: { x: 0.9, y: 0.8, w: 0.02, h: 0.03 } },
                { en: "RECENTER", icon_rect: { x: 0.9, y: 0.7, w: 0.02, h: 0.03 } },
                { en: "SET DESTINATION", icon_rect: { x: 0.9, y: 0.85, w: 0.02, h: 0.03 } },
                { en: "ADD MARKER", icon_rect: { x: 0.9, y: 0.75, w: 0.02, h: 0.03 } },
                { en: "LEGEND", icon_rect: { x: 0.9, y: 0.6, w: 0.02, h: 0.03 }, icon: "data:image/png;base64,KEPT" },
                { en: "EXIT" },
            ]);
            return { icons: out.map((b) => b.icon || null), wrapped: typeof mapPieces === "function" && String(mapPieces).includes("mapIcons") };
        } });"#;
        let p = Pages::load(&format!("{}\n{test}", with_layer(SCRIPT))).expect("loads");
        let f = FrameData { w: 64, h: 36, rgba: vec![0; 64 * 36 * 4], seq: 1 };
        let k = present(&p, "t_map", &f).expect("probed");
        let icons: Vec<Option<String>> = k["icons"].as_array().unwrap().iter().map(|v| v.as_str().map(String::from)).collect();
        // each its own Xbox icon, a real picture of the game's size (B, the right stick pressed, the left stick pressed, A, X)
        let pics: Vec<image::RgbaImage> = icons[..5]
            .iter()
            .map(|u| {
                let u = u.as_deref().expect("an icon");
                assert!(u.starts_with("data:image/png;base64,"), "{u}");
                use base64::Engine as _;
                image::load_from_memory(&base64::engine::general_purpose::STANDARD.decode(&u[22..]).unwrap()).unwrap().to_rgba8()
            })
            .collect();
        assert!(pics.iter().all(|p| (55..=66).contains(&p.width()) && (55..=66).contains(&p.height())));
        // (five different pictures; see-through round them, solid in the middle)
        for (i, a) in pics.iter().enumerate() {
            assert_eq!(a.get_pixel(0, 0)[3], 0, "corner of icon {i}");
            assert_eq!(a.get_pixel(a.width() / 2, a.height() / 2)[3], 255, "middle of icon {i}");
            for b in &pics[i + 1..] {
                assert!(a.as_raw() != b.as_raw());
            }
        }
        // what isn't the map's own buttons: as the script made it; a button with no place for an icon: none
        assert_eq!(icons[5].as_deref(), Some("data:image/png;base64,KEPT"));
        assert_eq!(icons[6], None);
        assert_eq!(k["wrapped"], true);
    }

    #[test]
    fn fork_a_white_button_in_a_help_line_is_found_at_an_xboxs_levels() {
        use crate::ocr::{text_with_icons, Crop, Word};
        // a line on the help box's dark grey at an Xbox stream's levels (white 205): "ⓧ Press hold button", the
        // button a white disc with a dark mark at the line's start (a line wrapped before it): no word on its left,
        // so the original's search in a space between two words can't find it — only its shape can
        let (w, h) = (320u32, 60u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for p in rgba.chunks_mut(4) {
            p.copy_from_slice(&[45, 45, 45, 255]);
        }
        let mut put = |x: u32, y: u32, v: u8| {
            let i = ((y * w + x) * 4) as usize;
            rgba[i..i + 3].copy_from_slice(&[v, v, v]);
        };
        let words = [("Press", 40u32, 80u32), ("hold", 130, 60), ("button", 200, 90)];
        for &(_, x, ww) in &words {
            for y in 18..42 {
                for xx in (x..x + ww).step_by(3) {
                    put(xx, y, 205);
                }
            }
        }
        // the button: a disc 18 px across centred at (21, 30), a dark mark in its middle
        for y in 21..39u32 {
            for x in 12..30u32 {
                let (dx, dy) = (x as f64 + 0.5 - 21.0, y as f64 + 0.5 - 30.0);
                if dx * dx + dy * dy <= 81.0 {
                    put(x, y, if dx.abs() < 2.5 && dy.abs() < 5.0 { 20 } else { 205 });
                }
            }
        }
        let c = Crop { w, h, rgba };
        let ws: Vec<Word> = words.iter().map(|&(t, x, ww)| Word { text: t.into(), rect: (x, 18, ww, 24), line: 0 }).collect();
        // the original's levels: the button never found (its whites under 220)
        test_active(Some(false));
        let (text, icons, _) = text_with_icons(&c, &ws);
        assert_eq!((text.as_str(), icons.len()), ("Press hold button", 0));
        // on an Xbox: found where it is, before "Press", and cut out
        test_active(Some(true));
        let (text, icons, _) = text_with_icons(&c, &ws);
        test_active(None);
        assert_eq!(text, "⟦1⟧ Press hold button");
        assert_eq!(icons.len(), 1);
        assert!(icons[0].contains("data:image/png;base64,"), "{}", &icons[0][..icons[0].len().min(60)]);
    }

    #[test]
    fn fork_the_streams_levels_for_the_engines_own_checks() {
        // (the bubble's grey, 140 to 230 in the game's own picture: ~108 to 186 on the stream)
        assert_eq!((on_the_stream(140), on_the_stream(195)), (105, 152));
        assert!(on_the_stream(230) >= 180 && on_the_stream(0) == 0 && on_the_stream(255) <= 207);
        // (the icon checks in a line: the original's levels unless the layer is on)
        test_active(Some(false));
        assert_eq!((icon_light(220), icon_light(200)), (220, 200));
        test_active(Some(true));
        assert_eq!((icon_light(220), icon_light(245), icon_light(200)), (174, 195, 157));
        test_active(None);
    }

    #[test]
    fn fork_the_map_at_an_xbox_streams_levels_is_found_with_the_layer() {
        let alone = Pages::load(SCRIPT).unwrap();
        let with = Pages::load(&with_layer(SCRIPT)).unwrap();
        // the original's own frame, its map with a mission's box: the script alone finds it (its own test)
        let k = present(&alone, "gta6_pause", &frame("map_box.png", false)).expect("found");
        assert_eq!(k["kind"], "hub", "{k}");
        // at an Xbox stream's levels (its whites 205), the box as Xbox draws it (lighter than PlayStation's: its solid
        // part (45, 46, 61) on the player's stream): the script alone doesn't find the menu's bar (its whites 210 and
        // up); with the layer, the map and its box, where the game draws it
        let mut x = frame("map_box.png", true);
        xbox_box(&mut x, [24, 26, 27]);
        let alone_k = present(&alone, "gta6_pause", &x);
        assert!(alone_k.as_ref().is_none_or(|k| k["kind"] != "hub" || k["box"].is_null()), "{alone_k:?}");
        let the_box = |f: &FrameData, what: &str| {
            let k = present(&with, "gta6_pause", f).unwrap_or_else(|| panic!("{what}: the map, found with the layer"));
            assert_eq!(k["kind"], "hub", "{what}: {k}");
            let s = 1080.0 / 720.0;
            let b = &k["box"];
            let at = |n: &str| b[n].as_f64().unwrap_or(f64::NAN) * s;
            // (the game's box: x 1031 … 1565, y 437 … 641 at 1080p)
            assert!((at("x0") - 1031.0).abs() <= 6.0 && (at("x1") - 1565.0).abs() <= 6.0, "{what}: {k}");
            assert!((at("y0") - 437.0).abs() <= 8.0 && (at("y1") - 641.0).abs() <= 6.0, "{what}: {k}");
            assert!(b["line"]["colour"].is_string(), "{what}, the mission's line: {k}");
        };
        the_box(&x, "the stream's box");
        // the console's own pictures, its box lighter still ((64–67, 64–67, 89)): the same box
        let mut c = frame("map_box.png", true);
        xbox_box(&mut c, [45, 47, 55]);
        the_box(&c, "the console's box");
        // a look-alike in its place, with the box's straight edges and its words: not the box. The night map's fog
        // (10, 10, 33), solid (the script's own colour check takes it); the fog's edge, blending into the box's colour
        // in places, never solid down a column
        let no_box = |f: &FrameData, what: &str| {
            let k = present(&with, "gta6_pause", f).unwrap_or_else(|| panic!("{what}: the map, found with the layer"));
            assert!(k["kind"] == "hub" && k["box"].is_null(), "{what}: {k}");
        };
        let mut fog = frame("map_box.png", true);
        paint_box(&mut fog, BOX_720, |_, _| [10, 10, 33]);
        no_box(&fog, "the night's fog");
        let mut edge = frame("map_box.png", true);
        paint_box(&mut edge, BOX_720, |_, y| if (y / 3) % 2 == 0 { [40, 40, 59] } else { [28, 38, 70] });
        no_box(&edge, "the fog's edge");
        // the map with no box, and the index open: as the original's own tests have them
        let k = present(&with, "gta6_pause", &frame("map_plain.png", true)).expect("the map");
        assert!(k["kind"] == "hub" && k["box"].is_null(), "{k}");
        let k = present(&with, "gta6_pause", &frame("map_index_box.png", true)).expect("the index");
        assert_eq!(k["kind"], "mapindex", "{k}");
    }

    #[test]
    fn fork_the_help_box_isnt_up_on_the_originals_map_frames() {
        // (the layer's map index has its title read as the script has it there: its column of filters where the help
        // box's padding would be, never black — fork/help_fix.rs's box_up)
        test_active(Some(true));
        for name in ["map_box.png", "map_index_box.png", "map_index_fog.png", "map_plain.png"] {
            for xbox in [false, true] {
                assert!(!crate::fork::help_fix::box_up(&frame(name, xbox)), "{name}, the Xbox's levels: {xbox}");
            }
        }
        test_active(None);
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
        // (the script alone: since its pages-version 41, any controller's round button there by its shape — a box,
        // no picture's score; with the layer, Xbox's Ⓑ by its picture, told from Ⓧ and Ⓐ)
        assert!(alone["back"].is_object() && alone["back"]["score"].is_null(), "the script's round button: {alone}");
        assert!(with["back"]["score"].as_f64().unwrap_or(0.0) >= 0.9, "{with}");
        // PlayStation's own pictures and names on the original's way; none of them with the layer
        assert!(alone["icon"].as_str().unwrap_or("").starts_with("data:image/png"), "{alone}");
        assert_eq!((alone["x"].as_str(), alone["o"].as_str()), (Some("✕"), Some("○")));
        assert_eq!((with["icon"].as_str(), with["at"].as_str()), (Some(""), Some("")), "{with}");
        assert_eq!((with["x"].as_str(), with["o"].as_str(), with["l1"].as_str()), (Some("Ⓐ"), Some("Ⓑ"), Some("LB")));
    }

    #[test]
    fn fork_xboxs_x_where_the_b_would_be_is_no_back_button() {
        // "PUT DOWN Ⓧ" bottom right, where a Back's Ⓑ would be: the console's own Ⓧ (the layer's), at 1080p's size and
        // the stream's levels — as like the Ⓑ as the stream's Ⓧ is (0.80; the stream's 0.67 to 0.80), more like Ⓧ
        use base64::Engine as _;
        let at = LAYER.find("    X: \"data:image/png;base64,").expect("the console's Ⓧ in the layer") + "    X: \"data:image/png;base64,".len();
        let png = base64::engine::general_purpose::STANDARD.decode(&LAYER[at..at + LAYER[at..].find('"').unwrap()]).unwrap();
        let icon = image::load_from_memory(&png).unwrap().to_rgba8();
        let mut on = image::RgbaImage::from_pixel(icon.width(), icon.height(), image::Rgba([30, 30, 45, 255]));
        image::imageops::overlay(&mut on, &icon, 0, 0);
        let mut x = image::imageops::resize(&on, 29, 29, image::imageops::FilterType::Lanczos3);
        for p in x.pixels_mut() {
            for c in &mut p.0[..3] {
                *c = dim(*c);
            }
        }
        let (w, h) = (1920u32, 1080u32);
        let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba([30, 30, 45, 255]));
        image::imageops::overlay(&mut img, &x, 1852, 1023);
        let f = FrameData { w, h, rgba: img.into_raw(), seq: 1 };
        let with = present(&probe(true), "t_probe", &f).unwrap();
        assert!(with["back"].is_null(), "Ⓧ taken for Ⓑ: {with}");
    }

    #[test]
    fn fork_a_patch_of_sky_is_no_tab_and_the_menus_pill_is_one() {
        // a frame at 1080p with Xbox's Ⓑ bottom right — a vehicle's card's BACK in the game, a menu's Back —
        // and, at the top where a menu's tabs are, `top` drawn
        let with = Pages::load(&with_layer(SCRIPT)).unwrap();
        let shot = |bg: [u8; 3], top: &dyn Fn(&mut image::RgbaImage)| {
            let (w, h) = (1920u32, 1080u32);
            let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba([bg[0], bg[1], bg[2], 255]));
            top(&mut img);
            image::imageops::overlay(&mut img, &xbox_b(), 1852, 1023);
            FrameData { w, h, rgba: img.into_raw(), seq: 1 }
        };
        let fill = |img: &mut image::RgbaImage, (x0, y0, x1, y1): (u32, u32, u32, u32), c: [u8; 3]| {
            for y in y0..y1 {
                for x in x0..x1 {
                    img.put_pixel(x, y, image::Rgba([c[0], c[1], c[2], 255]));
                }
            }
        };
        // the game, a bright sky between a tree's branches at the top (the stream's white, ~205): no menu
        let sky = shot([60, 70, 60], &|img| fill(img, (1100, 0, 1200, 100), [205, 205, 205]));
        let k = present(&with, "gta6_pause", &sky);
        assert!(k.as_ref().is_none_or(|k| k["kind"] != "tabs"), "{k:?}");
        // a menu's selected tab, its pill: white on the menu's dark, its name in dark letters
        let pill = shot([30, 30, 45], &|img| {
            fill(img, (81, 77, 274, 111), [205, 205, 205]);
            for i in 0..9 {
                fill(img, (95 + i * 19, 85, 107 + i * 19, 103), [35, 35, 40]);
            }
        });
        let k = present(&with, "gta6_pause", &pill).expect("the menu");
        assert_eq!(k["kind"], "tabs", "{k}");
    }

    #[test]
    fn fork_a_prompt_whose_icon_fades_a_moment_keeps_its_row() {
        // the buttons page's column at the bottom right (made-up words, the shower's way): "WORDS Ⓑ" over "WORDSS Ⓑ".
        // The game fades the second one's icon a moment, its words as they were: the row kept, the page's key the same
        // (nothing read again, nothing gone from the TV). Its words gone too: gone at once.
        use crate::fork::xbox_icons::tests::Canvas;
        let p = Pages::load(&with_layer(SCRIPT)).expect("the script and the layer");
        let draw = |icon: bool, words: bool| {
            let mut c = Canvas::new(1920, 1080, 35);
            let end = c.word(1720, 860, 5, [205, 205, 205]);
            c.button(end as f64 + 25.0, 869.0, [205, 205, 205]);
            if words {
                let end = c.word(1706, 900, 6, [205, 205, 205]);
                if icon {
                    c.button(end as f64 + 25.0, 909.0, [205, 205, 205]);
                }
            }
            c.f
        };
        let key = |f: &FrameData| present(&p, "gta6_buttons", f).map(|v| v["key"].as_str().unwrap_or("").to_string());
        let both = key(&draw(true, true)).expect("the page");
        assert_eq!(both.split(' ').count(), 3, "two prompts: {both}");
        assert_eq!(key(&draw(false, true)).as_deref(), Some(both.as_str()), "the icon faded");
        assert_eq!(key(&draw(true, true)).as_deref(), Some(both.as_str()));
        let one = key(&draw(false, false)).expect("the first prompt still there");
        assert_eq!(one.split(' ').count(), 2, "its words gone: {one}");
    }

    #[test]
    fn fork_a_prompt_kept_through_a_look_the_reader_skipped() {
        // On a light wall: the second prompt found with its letters grey (the game darkens them a moment), then — the app's
        // reader busy, the frames between skipped — its letters white and its icon faded: still the same words (their
        // outlines where they were), the row kept. Its words gone, the wall alone: gone.
        use crate::fork::xbox_icons::tests::Canvas;
        let p = Pages::load(&with_layer(SCRIPT)).expect("the script and the layer");
        let draw = |letters: [u8; 3], icon: bool, words: bool| {
            let mut c = Canvas::new(1920, 1080, 200);
            let end = c.word(1720, 860, 5, [235, 235, 235]);
            c.button(end as f64 + 25.0, 869.0, [235, 235, 235]);
            if words {
                let end = c.word(1706, 900, 6, letters);
                if icon {
                    c.button(end as f64 + 25.0, 909.0, [235, 235, 235]);
                }
            }
            c.f
        };
        let key = |f: &FrameData| present(&p, "gta6_buttons", f).map(|v| v["key"].as_str().unwrap_or("").to_string());
        let grey = key(&draw([140, 140, 140], true, true)).expect("the page");
        assert_eq!(grey.split(' ').count(), 3, "two prompts: {grey}");
        assert_eq!(key(&draw([235, 235, 235], false, true)).as_deref(), Some(grey.as_str()), "white letters, the icon faded");
        let one = key(&draw([235, 235, 235], false, false)).expect("the first prompt still there");
        assert_eq!(one.split(' ').count(), 2, "its words gone: {one}");
    }
}
