//! This copy's tool (see FORK.md: "كلفة إضافات Xbox"): what each of this copy's Xbox additions costs per call, on
//! saved frames, with its switches on — the reading's own work beside it for scale. Nothing is read with OCR here
//! (its calls are counted, not timed: the engine on the user's machine is another one).
//!
//! cargo run --release --manifest-path core/Cargo.toml --example fork_perf -- <state.json> <frame.png|jpg>...

use std::time::Instant;

use serde_json::Value;
use vi_translator_core::fork::{hud, phone_fix, tv_levels, xbox_pages};
use vi_translator_core::frame::FrameData;
use vi_translator_core::phone;

/// The median time of `n` runs of `f`, in microseconds.
fn time(n: usize, mut f: impl FnMut()) -> f64 {
    let mut v: Vec<f64> = (0..n)
        .map(|_| {
            let t = Instant::now();
            f();
            t.elapsed().as_secs_f64() * 1e6
        })
        .collect();
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    xbox_pages::set_switch(true);
    xbox_pages::follow("xbox:perf");
    hud::set_prompts(true);
    hud::set_vehicle(true);
    // `--cycle <state.json> <frames>…`: the reading's own pace (ten passes a second, a pause between them, as on the
    // user's machine at 12 frames a second): each of this copy's parts in a pass, beside the original's phone search
    if args.first().is_some_and(|a| a == "--cycle") {
        return cycle(&args[1..]);
    }
    let (state_file, frames) = args.split_first().ok_or_else(|| anyhow::anyhow!("usage: <state.json> <frames>..."))?;
    let state: Value = serde_json::from_str(&std::fs::read_to_string(state_file)?)?;
    let size = serde_json::to_string(&state)?.len();
    let us = time(200, || {
        let mut s = state.clone();
        tv_levels::apply(&mut s);
        phone_fix::tv_colours(&mut s);
    });
    let clone_us = time(200, || {
        let _ = state.clone();
    });
    println!("tv state ({} KB): colours {:.0} µs (of which the copy {:.0} µs) per TV request", size / 1024, us, clone_us);
    let text_us = time(100, || {
        let _ = serde_json::to_string(&state);
    });
    println!("tv state as text (the evidence recorder, every 100 ms while on): {text_us:.0} µs");
    for file in frames {
        let img = image::open(file)?.to_rgba8();
        let (w, h) = img.dimensions();
        let f = FrameData { w, h, rgba: img.into_raw(), seq: 1 };
        let name = std::path::Path::new(file).file_name().and_then(|n| n.to_str()).unwrap_or("?");
        let b = time(20, || {
            let _ = hud::buttons(&f);
        });
        let found = time(10, || {
            let _ = phone::find_screen(&f.rgba, w, h);
        });
        print!("{name} {w}x{h}: prompts' buttons {b:.0} µs a read · the original's phone search {found:.0} µs");
        let screen = phone::find_screen(&f.rgba, w, h).or_else(|| phone_fix::tinted(|| phone::find_screen(&f.rgba, w, h)));
        match screen {
            Some(scr) => {
                let tinted = time(10, || {
                    let _ = phone_fix::tinted(|| phone::find_screen(&f.rgba, w, h));
                });
                let corners = time(10, || {
                    let _ = phone::screen_quad(&f.rgba, w, h, scr);
                });
                let rows = time(50, || {
                    let _ = phone_fix::letters_rows(&f.rgba, w, h, (scr.0 + scr.2 / 3, scr.1 + 10, scr.2 / 4, 47));
                });
                let look = phone::look_of(&f.rgba, w, h, (scr.0 + 40, scr.1 + scr.3 / 2, scr.2 * 3 / 5, 44), scr);
                let mut pieces = vec![phone::Piece { rect: (scr.0 + 40, scr.1 + scr.3 / 2, scr.2 * 3 / 5, 44), en: "x".into(), title: false, name: None, look, split: None, avatar: None, preview: None, badge: None, emoji: Vec::new(), bubble: None }; 6];
                let colours = time(20, || {
                    phone_fix::text_colours(&mut pieces, &f.rgba, w, h);
                });
                println!(" · phone {scr:?}: the tinted search again {tinted:.0} µs (no phone found first only), its corners {corners:.0} µs (twice a tilted read), a word's letters {rows:.0} µs, six bubbles' colours {colours:.0} µs");
            }
            None => {
                // (the reading's phone stage on frames without a phone, ten a second as on the user's machine: the
                // original's search alone, and with this copy's search with a cast after it)
                // (this copy's part alone, timed: the search with a cast after the original's found nothing)
                let alone = time(10, || {
                    let _ = phone::find_screen(&f.rgba, w, h);
                });
                let shaped = time(20, || {
                    let _ = phone_fix::cast_phone(&f.rgba, w, h);
                });
                print!(" · a phone-shaped warm light looked for: {shaped:.0} µs ({})", if phone_fix::cast_phone(&f.rgba, w, h).is_some() { "one there" } else { "none" });
                phone_fix::tint_afresh();
                let (mut added, n) = (0.0, 50);
                for _ in 0..n {
                    let t = Instant::now();
                    let _ = phone_fix::tinted_in(&f.rgba, w, h, || phone::find_screen(&f.rgba, w, h));
                    added += t.elapsed().as_secs_f64() * 1e6;
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                let added = added / n as f64;
                println!(" · no phone: the original's phone stage {alone:.0} µs a read, this copy's {added:.0} µs more on average at ten reads a second (+{:.0}%)", added / alone * 100.0);
            }
        }
    }
    Ok(())
}

/// See `--cycle` above: 60 passes over each frame, 100 ms apart; the mean time of each part in a pass (µs).
fn cycle(args: &[String]) -> anyhow::Result<()> {
    let (state_file, frames) = args.split_first().ok_or_else(|| anyhow::anyhow!("usage: --cycle <state.json> <frames>..."))?;
    let state: Value = serde_json::from_str(&std::fs::read_to_string(state_file)?)?;
    println!("frame | the original's phone search | this copy: phone (cast) | prompts' buttons | TV colours (×3 requests) | this copy in all");
    for file in frames {
        let img = image::open(file)?.to_rgba8();
        let (w, h) = img.dimensions();
        let f = FrameData { w, h, rgba: img.into_raw(), seq: 1 };
        phone_fix::tint_afresh();
        let (mut dev, mut cast, mut btn, mut tv) = (0.0, 0.0, 0.0, 0.0);
        let n = 60;
        let us = |t: Instant| t.elapsed().as_secs_f64() * 1e6;
        for _ in 0..n {
            let t = Instant::now();
            let found = phone::find_screen(&f.rgba, w, h);
            dev += us(t);
            let t = Instant::now();
            if found.is_none() {
                let _ = phone_fix::tinted_in(&f.rgba, w, h, || phone::find_screen(&f.rgba, w, h));
            }
            cast += us(t);
            let t = Instant::now();
            let _ = hud::buttons(&f);
            btn += us(t);
            let t = Instant::now();
            for _ in 0..3 {
                let mut s = state.clone();
                tv_levels::apply(&mut s);
                phone_fix::tv_colours(&mut s);
            }
            tv += us(t);
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let m = |x: f64| x / n as f64;
        let name = std::path::Path::new(file).file_stem().and_then(|n| n.to_str()).unwrap_or("?");
        println!("{name} {w}x{h} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0}", m(dev), m(cast), m(btn), m(tv), m(cast + btn + tv));
    }
    Ok(())
}
