//! This copy's tool (see FORK.md: "العرض على التلفاز"): the TV's state as the app makes it (`live::overlay_state`)
//! with the app's own defaults — its areas, style and look — for the TV page's tests to draw lines, a phone, a page
//! and this copy's overlays on (`.fork/tests/tv-render.cjs`); and, as `fork_prompts_template`, the prompts' layout
//! as this copy makes it (the original's `ScreenLayout`, a button beside its word: fork/hud.rs), every part in it.
//!
//! cargo run --release --manifest-path core/Cargo.toml --example fork_tv_state > state.json

use vi_translator_core::screens::{Button, Rect, ScreenLayout};

fn main() {
    let cfg = std::sync::Mutex::new(vi_translator_core::config::Config::default());
    let live = vi_translator_core::live::Live::default();
    let mut state = vi_translator_core::live::overlay_state(&cfg, &live);
    let button = Button {
        en: "LOREM".into(),
        ar: "لوريم".into(),
        icon_rect: Some(Rect { x: 0.964, y: 0.8, w: 0.014, h: 0.025 }),
        text_rect: Rect { x: 0.906, y: 0.804, w: 0.052, h: 0.017 },
        fg: "#ffffff".into(),
        beside: true,
        outline: true,
        ..Default::default()
    };
    state["fork_prompts_template"] = serde_json::to_value(ScreenLayout { id: "fork_prompts".into(), buttons: vec![button], ..Default::default() }).unwrap_or_default();
    println!("{state}");
}
