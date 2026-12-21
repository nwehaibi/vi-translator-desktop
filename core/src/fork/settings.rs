//! The fork's switches, in their own file (`fork-settings.json` in the app's data folder), not in the
//! app's settings: the original app's settings file and its code stay as they are, and a switch can be
//! turned off again (or the file deleted) to get the original behaviour back.
//!
//! Every switch is off by default. A missing or unreadable file means the defaults; an unreadable one
//! is never written over until a switch is changed from the app.

use std::path::{Path, PathBuf};
use std::sync::RwLock;

use serde::{Deserialize, Serialize};

/// The file's name in the data folder.
pub const FILE: &str = "fork-settings.json";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ForkSettings {
    /// The per-line measurement log (a file per session in `lines/` in the data folder): off by default.
    pub line_log: bool,
    /// The size of a part of a session's file, in MB (a full part goes on in the next one; nothing is
    /// deleted): 16 to 64.
    pub line_log_mb: u32,
    /// Install updates of the original app from the update banner. Off: the banner only tells that a
    /// new original version is out (installing it would replace this build and its Xbox support).
    pub install_upstream_updates: bool,
    /// The Xbox window's game picture kept at 1920 × 1080 (the app's own window with Microsoft's player:
    /// its inner area that size, the frame cut to it; src-tauri's fork_picture.rs). Off: the app's own way —
    /// the window as the player leaves it, the part of it chosen in Source.
    pub xbox_picture_1080: bool,
    /// The game's pages on Xbox (fork/xbox_pages.rs: the Xbox layer over the game's pages script, while the
    /// picture comes from an Xbox). Off: the script alone, as the original app loads it.
    pub xbox_pages: bool,
    /// The evidence recorder (fork/evidence.rs, src-tauri's fork_evidence.rs): the frames the app read in the
    /// last few seconds kept in memory, saved with what the TVs were sent when a moment is marked (the app's
    /// button, the home-network page's 🚩). Off: nothing kept.
    pub evidence: bool,
    /// For comparing, on an Xbox: this copy's fixes over the Xbox layer turned off (a page's title, tabs and buttons
    /// kept while their picture is the same; a white button in a help line found at the stream's levels; a selected tab
    /// read as another word named by its neighbours; the map's buttons with Xbox's own icons). Off: the fixes on.
    pub xbox_fixes_off: bool,
    /// On an Xbox: the game's interaction prompts, in the scene ("Ⓨ ⋮ FRIDGE") and at the bottom right when the buttons
    /// page reads none, translated beside them (fork/hud.rs). Off: not looked for. On by default, acting only with the
    /// Xbox layer's switch (`xbox_pages`) on an Xbox source: off by default, 1.6.5's session never drew them (FORK.md).
    pub xbox_prompts: bool,
    /// On an Xbox: a vehicle's card (over BACK, when a vehicle is looked at) translated beside the game's (fork/hud.rs).
    /// On by default, as the prompts.
    pub xbox_vehicle: bool,
    /// On an Xbox: a subtitle's Arabic gone with its English, Clear after itself applying to the subtitles, not the
    /// original's 250 ms floor (fork/quick_clear.rs). On by default; off: the original's floor.
    pub subtitles_quick_clear: bool,
    /// On an Xbox: the subtitles read first on each frame, before the pages, the phone and the help box, none while a
    /// page is up (fork/subs_first.rs). Off by default (the original's order): where the subtitles' area held other text
    /// its reading held up the phone, the help box and the pause menu after it (FORK.md: «الحوار: الإضافات الثلاث»).
    pub subtitles_first: bool,
    /// On an Xbox: a subtitle's misreading left out (its name, marks and first word lost, the reader not sure of it, the
    /// memory not knowing it: fork/garbled.rs). On by default; off: sent as the original sends any reading.
    pub subtitles_misread_filter: bool,
    /// On an Xbox: a stacked subtitle block a line of which left (the top one, as a rule) is a new block, its translation
    /// up at once, not the block still up by the original's rules (its top speaker's name faded out, a word of it not
    /// read: fork/stack_top.rs). On by default; off: the original's rules.
    pub subtitles_top_gone: bool,
    /// On an Xbox: a subtitle's Arabic up for its reading time once its English left with nothing in its place (at
    /// most 1.5 s after it; the next line and a page take its place at once, as before: fork/reading_hold.rs). On by
    /// default; off: it goes with its English.
    pub subtitles_reading_hold: bool,
    /// The dialogue sampler (src-tauri's fork_sampler.rs): a gray picture of the dialogue region of the frames captured,
    /// whenever it changed (at most every 150 ms), in `dialogue-samples` in the data folder, to measure what was on screen
    /// against what the app translated. Off: nothing taken.
    pub dialogue_sampler: bool,
    /// The most the dialogue samples' folder may hold (all its sessions), in MB: 512 to 65536.
    pub dialogue_sampler_mb: u32,
}

impl Default for ForkSettings {
    fn default() -> Self {
        Self {
            line_log: false,
            line_log_mb: 16,
            install_upstream_updates: false,
            xbox_picture_1080: false,
            xbox_pages: false,
            evidence: false,
            xbox_fixes_off: false,
            xbox_prompts: true,
            xbox_vehicle: true,
            subtitles_quick_clear: true,
            subtitles_first: false,
            subtitles_misread_filter: true,
            subtitles_top_gone: true,
            subtitles_reading_hold: true,
            dialogue_sampler: false,
            dialogue_sampler_mb: 3072,
        }
    }
}

impl ForkSettings {
    /// Kept within what the app uses (a hand-edited file can hold anything).
    pub fn sanitize(&mut self) {
        // (16 at the least: a session's file was 1 MB before parts, an older settings file keeps that)
        self.line_log_mb = self.line_log_mb.clamp(16, 64);
        self.dialogue_sampler_mb = self.dialogue_sampler_mb.clamp(512, 65_536);
    }
}

/// The settings in use and the folder they're kept in (None before `load`: the defaults).
static CURRENT: RwLock<Option<(PathBuf, ForkSettings)>> = RwLock::new(None);

/// The settings file in a data folder.
pub fn file(data_dir: &Path) -> PathBuf {
    data_dir.join(FILE)
}

/// Read the settings from `data_dir` (the defaults when there are none), and keep them there from now on.
pub fn load(data_dir: &Path) -> ForkSettings {
    let mut s: ForkSettings = std::fs::read(file(data_dir))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    s.sanitize();
    *CURRENT.write().unwrap() = Some((data_dir.to_path_buf(), s.clone()));
    s
}

/// The settings in use (the defaults before `load`).
pub fn get() -> ForkSettings {
    CURRENT.read().unwrap().as_ref().map(|(_, s)| s.clone()).unwrap_or_default()
}

/// Change the settings and save them (whole or not at all) where `load` read them.
pub fn save(mut s: ForkSettings) -> anyhow::Result<ForkSettings> {
    s.sanitize();
    let mut cur = CURRENT.write().unwrap();
    let dir = cur.as_ref().map(|(d, _)| d.clone()).ok_or_else(|| anyhow::anyhow!("the fork's settings were never loaded"))?;
    crate::config::write_atomic(&file(&dir), serde_json::to_string_pretty(&s)?.as_bytes())?;
    *cur = Some((dir, s.clone()));
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fork_settings_are_off_by_default_and_kept_in_their_own_file() {
        let dir = std::env::temp_dir().join(format!("vit-fork-settings-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        // nothing there: everything off
        let s = load(&dir);
        assert_eq!(s, ForkSettings::default());
        assert!(!s.line_log && !s.install_upstream_updates && !s.xbox_picture_1080 && !s.xbox_pages && !s.dialogue_sampler);
        assert_eq!(s.dialogue_sampler_mb, 3072);
        // (the dialogue's: its Arabic gone with its English, its misreadings left out and a block's top line gone a new
        // block, on; read first, off)
        assert!(s.subtitles_quick_clear && s.subtitles_misread_filter && s.subtitles_top_gone && !s.subtitles_first);
        assert!(!file(&dir).exists(), "loading writes nothing");
        // a switch turned on is saved and read back
        let saved = save(ForkSettings { line_log: true, line_log_mb: 500, ..s }).unwrap();
        assert_eq!(saved.line_log_mb, 64, "kept within range");
        assert_eq!(load(&dir), saved);
        assert_eq!(save(ForkSettings { line_log_mb: 1, ..saved.clone() }).unwrap().line_log_mb, 16, "16 MB a part at the least");
        // a file from before a switch was added: the switch off, the others as they were
        std::fs::write(file(&dir), br#"{"line_log": true, "line_log_mb": 32, "install_upstream_updates": false}"#).unwrap();
        let old = load(&dir);
        assert!(old.line_log && old.line_log_mb == 32 && !old.xbox_picture_1080);
        assert!(!old.dialogue_sampler && old.dialogue_sampler_mb == 3072, "the sampler off, its limit the default");
        assert_eq!(save(ForkSettings { dialogue_sampler_mb: 10, ..old.clone() }).unwrap().dialogue_sampler_mb, 512, "512 MB at the least");
        // and a file with a switch this build doesn't know (a later copy's) still reads
        std::fs::write(file(&dir), br#"{"line_log": true, "xbox_picture_1080": true, "a_later_switch": 7}"#).unwrap();
        let later = load(&dir);
        assert!(later.line_log && later.xbox_picture_1080);
        // a broken file reads as the defaults
        std::fs::write(file(&dir), b"{not json").unwrap();
        assert_eq!(load(&dir), ForkSettings::default());
        let _ = std::fs::remove_dir_all(dir);
    }
}
