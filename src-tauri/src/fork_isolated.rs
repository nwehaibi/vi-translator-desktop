//! fork: this experimental build run on a data folder of its own, never the everyday copy's (see FORK.md:
//! "تشغيل النسخة التجريبية بمجلد بيانات معزول").
//!
//! `--fork-data <folder>`: every place the app writes is under that folder —
//! - its settings, models, the Xbox player's and PSN's own webview data (`%APPDATA%`): `<folder>\AppData\Roaming`;
//! - the main window's webview data, Tauri's local data, caches and logs (`%LOCALAPPDATA%`): `<folder>\AppData\Local`;
//! - the translation memory and the measurement log (Documents): `<folder>\Documents`;
//! - saved frames (Pictures): `<folder>\Pictures`;
//! - temporary files: `<folder>\Temp`.
//!
//! The folder is made ready at the very start, before anything reads or writes: each part made, written to and read
//! back. If any part can't be, the app says so and stops: it never falls back to the everyday folders. While it's set:
//! - no other VI Translator may be running (the everyday copy's data isn't touched by this one, but two copies at once
//!   would share the TV's port, the console and the capture), and only one isolated copy at a time;
//! - no update installed (the original's program in its place would know nothing of the folder);
//! - the window says it's the experimental copy.
//!
//! Started without it, the app moves none of the everyday folders from their old names (`may_move_old_folders`: the
//! original does that first thing, before the window is refused).
//!
//! This experimental build won't open its window without it (`REQUIRE`): started any other way, it says how to start
//! it (the launcher next to it, `.fork/isolated/`), so an experimental build can't run on the everyday data by mistake.
//! The command-line tools (`--read-pages` and the rest) are as they were.
//!
//! Also here: `--fork-isolation-selftest` (the paths the app uses, each written to, all under the folder: CI runs it on
//! Windows), `--fork-new-translations` (the lines translated during a trial, read from copies, for review) and
//! `--fork-merge-translations` (those lines into a memory, only when asked: never by the launcher).
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The experimental build opens its window only on a folder of its own (see the module's notes). Turned off only when a
/// build is adopted as the everyday one, with its owner's approval.
pub const REQUIRE: bool = true;

/// The app's own identifier (main.rs: `IDENTIFIER`), as its folders are named.
const IDENTIFIER: &str = "com.vitranslator.app";

static ROOT: OnceLock<PathBuf> = OnceLock::new();

/// The isolated folder, when the app was started with one.
pub fn root() -> Option<&'static PathBuf> {
    ROOT.get()
}

/// The app's folders from before their renaming moved to their names now (main.rs: `move_old_folders`): only inside
/// the isolated folder. The experimental build started without one (it then stops, `gui_may_start`, or runs a tool)
/// leaves the everyday folders as they are.
pub fn may_move_old_folders() -> bool {
    root().is_some() || !REQUIRE
}

/// An update installed in place of the program (main.rs: `install_update`): never on an isolated folder — the
/// program put in its place, the original's, would know nothing of the folder, and the launcher would start it on the
/// everyday data.
pub fn installs_updates() -> bool {
    root().is_none()
}

/// The parts of the isolated folder, each standing for one of the everyday places.
fn parts(root: &Path) -> [(&'static str, PathBuf); 5] {
    [
        ("AppData\\Roaming", root.join("AppData").join("Roaming")),
        ("AppData\\Local", root.join("AppData").join("Local")),
        ("Documents", root.join("Documents")),
        ("Pictures", root.join("Pictures")),
        ("Temp", root.join("Temp")),
    ]
}

/// `%APPDATA%` while isolated.
pub fn app_data_root() -> Option<PathBuf> {
    root().map(|r| r.join("AppData").join("Roaming"))
}

/// The Documents folder while isolated.
pub fn documents() -> Option<PathBuf> {
    root().map(|r| r.join("Documents"))
}

/// The Pictures folder while isolated.
pub fn pictures() -> Option<PathBuf> {
    root().map(|r| r.join("Pictures"))
}

/// The value of `--name <value>` in the arguments.
fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).filter(|v| !v.starts_with("--")).cloned()
}

/// Make the folder ready: each part made, written to and read back. The folder, absolute, or why it can't be used.
pub fn prepare(folder: &Path) -> Result<PathBuf, String> {
    let root = std::path::absolute(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    for (name, dir) in parts(&root) {
        std::fs::create_dir_all(&dir).map_err(|e| format!("{name} ({}): {e}", dir.display()))?;
        let probe = dir.join(".fork-isolated-probe");
        let wrote = std::fs::write(&probe, b"ok").and_then(|_| std::fs::read(&probe));
        let _ = std::fs::remove_file(&probe);
        match wrote {
            Ok(b) if b == b"ok" => {}
            Ok(_) => return Err(format!("{name} ({}): read back something else", dir.display())),
            Err(e) => return Err(format!("{name} ({}): {e}", dir.display())),
        }
    }
    Ok(root)
}

/// Say why the app can't start, and stop (never on to the everyday folders).
fn fail(msg: &str) -> ! {
    let text = format!(
        "النسخة التجريبية لا تبدأ:\n{msg}\n\nThis experimental VI Translator won't start:\n{msg}\n\nابدأها من ملف التشغيل المرفق بها (VI-Translator-Test.cmd)، وأغلق أي نسخة أخرى من VI Translator أولًا."
    );
    eprintln!("{text}");
    // (no dialog where no one can answer it: CI sets VIT_FORK_NO_DIALOG)
    #[cfg(windows)]
    if std::env::var_os("VIT_FORK_NO_DIALOG").is_none() {
        message("VI Translator (تجريبية)", &text);
    }
    std::process::exit(2);
}

#[cfg(windows)]
fn message(title: &str, text: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MB_OK, MessageBoxW};
    use windows::core::HSTRING;
    unsafe {
        let _ = MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(title), MB_OK | MB_ICONWARNING);
    }
}

/// At the very start, before anything reads or writes (main.rs): with `--fork-data`, the folder made ready and the
/// app's places moved under it, or the app stops. Without it, nothing changes here (see `gui_may_start`).
pub fn begin() {
    let args: Vec<String> = std::env::args().collect();
    let Some(folder) = arg(&args, "--fork-data") else {
        if args.iter().any(|a| a == "--fork-data") {
            fail("--fork-data بلا مجلد / --fork-data without a folder");
        }
        return;
    };
    let root = prepare(Path::new(&folder)).unwrap_or_else(|e| fail(&format!("المجلد المعزول غير متاح / the isolated folder can't be used: {e}")));
    let temp = root.join("Temp");
    // SAFETY: the first thing the process does (main.rs), before any other thread is started: nothing reads the
    // environment while it's changed.
    unsafe {
        std::env::set_var("TEMP", &temp);
        std::env::set_var("TMP", &temp);
        // (elsewhere than Windows, where the temporary folder is TMPDIR's)
        std::env::set_var("TMPDIR", &temp);
    }
    let _ = ROOT.set(root);
}

/// Before the window opens (main.rs): the experimental build only on a folder of its own; and, on one, no other copy
/// of the app running.
pub fn gui_may_start() {
    let Some(root) = root() else {
        if REQUIRE {
            fail("بُدئت دون مجلد بيانات معزول (--fork-data) / started without an isolated data folder (--fork-data)");
        }
        return;
    };
    #[cfg(windows)]
    {
        if !only_isolated_copy() {
            fail("نسخة تجريبية معزولة أخرى تعمل / another isolated experimental copy is running");
        }
        let others = others_running();
        if !others.is_empty() {
            fail(&format!("نسخة أخرى من VI Translator تعمل / another VI Translator is running: {}", others.join(", ")));
        }
    }
    eprintln!("fork: isolated data folder {}", root.display());
}

/// The one isolated copy at a time: a named mutex held for the process's life.
#[cfg(windows)]
fn only_isolated_copy() -> bool {
    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::core::w;
    unsafe {
        match CreateMutexW(None, true, w!("Local\\VITranslatorForkIsolated")) {
            Ok(h) => {
                if GetLastError() == ERROR_ALREADY_EXISTS {
                    return false;
                }
                // (held until the process ends: a HANDLE isn't closed when it goes out of scope, and this one never is)
                let _ = h;
                true
            }
            Err(_) => false,
        }
    }
}

/// Other VI Translator processes running: by their program's name, and by their window's title (a renamed program
/// still has it, its window hidden in the tray too).
#[cfg(windows)]
fn others_running() -> Vec<String> {
    let mut found = Vec::new();
    let me = std::process::id();
    if let Ok(out) = std::process::Command::new("tasklist").args(["/FO", "CSV", "/NH"]).output() {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let cols: Vec<&str> = line.split("\",\"").map(|c| c.trim_matches('"')).collect();
            let (Some(name), Some(pid)) = (cols.first(), cols.get(1).and_then(|p| p.parse::<u32>().ok())) else { continue };
            let lower = name.to_lowercase();
            if pid != me && (lower.contains("vi-translator") || lower.contains("vi translator")) {
                found.push(format!("{name} ({pid})"));
            }
        }
    }
    for (title, pid) in windows_titled() {
        if pid != me && !found.iter().any(|f| f.ends_with(&format!("({pid})"))) {
            found.push(format!("«{title}» ({pid})"));
        }
    }
    found
}

/// The app's window title: "VI Translator 1.6.5", "VI Translator 2.0.3 — …" (a version after the name); not a folder
/// named "VI Translator…" open in Explorer, whose window is titled with the folder's name.
#[cfg_attr(not(windows), allow(dead_code))]
fn app_title(title: &str) -> bool {
    title.strip_prefix("VI Translator ").is_some_and(|rest| rest.trim_start_matches('v').starts_with(|c: char| c.is_ascii_digit()))
}

/// Top-level windows (hidden ones too: the app in the tray) titled as the app's (`app_title`), and their process;
/// Explorer's windows aside.
#[cfg(windows)]
fn windows_titled() -> Vec<(String, u32)> {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetClassNameW, GetWindowTextW, GetWindowThreadProcessId};
    use windows::core::BOOL;
    unsafe extern "system" fn each(hwnd: HWND, lp: LPARAM) -> BOOL {
        let list = unsafe { &mut *(lp.0 as *mut Vec<(String, u32)>) };
        let mut buf = [0u16; 256];
        let n = unsafe { GetWindowTextW(hwnd, &mut buf) };
        if n > 0 {
            let title = String::from_utf16_lossy(&buf[..n as usize]);
            let mut class = [0u16; 64];
            let c = unsafe { GetClassNameW(hwnd, &mut class) };
            let class = String::from_utf16_lossy(&class[..c.max(0) as usize]);
            if app_title(&title) && class != "CabinetWClass" && class != "ExploreWClass" {
                let mut pid = 0u32;
                unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
                list.push((title, pid));
            }
        }
        BOOL(1)
    }
    let mut list: Vec<(String, u32)> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut list as *mut Vec<(String, u32)> as isize));
    }
    list
}

/// Tauri's own app folders (the main window's webview data among them) under the isolated folder, as the app's own.
pub fn context<R: tauri::Runtime>(mut ctx: tauri::Context<R>) -> tauri::Context<R> {
    if let Some(root) = root() {
        use tauri::utils::config::{AppDirectoriesOverride, AppDirectoryOverrides};
        let roaming = root.join("AppData").join("Roaming").join(IDENTIFIER);
        let local = root.join("AppData").join("Local").join(IDENTIFIER);
        ctx.config_mut().app.app_directories_override = Some(AppDirectoriesOverride::Directories(AppDirectoryOverrides {
            config: Some(roaming.clone()),
            data: Some(roaming),
            local_data: Some(local.clone()),
            cache: Some(local.join("caches")),
            log: Some(local.join("logs")),
        }));
    }
    ctx
}

/// The window's title, saying it's the experimental copy on a folder of its own.
pub fn title(base: &str) -> String {
    if root().is_some() { format!("{base} — تجريبية معزولة") } else { base.to_string() }
}

/// `--fork-isolation-selftest` (with `--fork-data`): each place the app writes (main.rs gives them) written to and read
/// back, and all under the isolated folder. Some(exit code) when asked.
pub fn selftest(places: &[(&str, PathBuf)]) -> Option<i32> {
    if !std::env::args().any(|a| a == "--fork-isolation-selftest") {
        return None;
    }
    let Some(root) = root() else {
        eprintln!("selftest: no isolated folder (--fork-data)");
        return Some(2);
    };
    let mut bad = 0;
    let mut check = |name: &str, dir: &Path| {
        let under = dir.starts_with(root);
        let probe = dir.join(".fork-isolated-selftest");
        let wrote = std::fs::create_dir_all(dir).and_then(|_| std::fs::write(&probe, name.as_bytes())).and_then(|_| std::fs::read(&probe));
        let ok = under && wrote.as_deref().is_ok_and(|b| b == name.as_bytes());
        let _ = std::fs::remove_file(&probe);
        println!("{} {name}: {}", if ok { "ok  " } else { "FAIL" }, dir.display());
        if !ok {
            bad += 1;
        }
    };
    for (name, dir) in places {
        check(name, dir);
    }
    // (Tauri's own folders, as `context` sets them)
    let roaming = root.join("AppData").join("Roaming").join(IDENTIFIER);
    let local = root.join("AppData").join("Local").join(IDENTIFIER);
    check("tauri data", &roaming);
    check("tauri local data (the main window's webview)", &local);
    if bad > 0 {
        println!("{bad} failed");
        return Some(1);
    }
    println!("all under {}", root.display());
    Some(0)
}

/// `--fork-new-translations <baseline memory folder> <memory folder after> [--lang ar] [--out file.jsonl]`: the lines
/// translated during a trial — those the memory takes after it and didn't before — each `{"en", "ar", "source"}`, for
/// review. Both read only (their files read, nothing written to them); nothing merged anywhere.
///
/// `--fork-merge-translations <file.jsonl> <memory folder> [--lang ar] [--apply]`: those lines into a memory, only when
/// its owner asks (`--apply`; without it, what it would do, each line's fate, and nothing written). With `--apply`: no
/// VI Translator running, the memory's file copied aside first (`memory-<lang>.dat.before-merge-<time>`), the lines
/// added to its end as the app adds them, then read back.
pub fn cli(args: &[String]) -> Option<i32> {
    if let Some(i) = args.iter().position(|a| a == "--fork-merge-translations") {
        return Some(merge_cli(args, i));
    }
    let i = args.iter().position(|a| a == "--fork-new-translations")?;
    let (Some(before), Some(after)) = (args.get(i + 1), args.get(i + 2)) else {
        eprintln!("usage: --fork-new-translations <baseline memory folder> <memory folder after> [--lang ar] [--out file.jsonl]");
        return Some(2);
    };
    let lang = arg(args, "--lang").unwrap_or_else(|| "ar".into());
    match new_translations(Path::new(before), Path::new(after), &lang) {
        Ok(lines) => {
            let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
            match arg(args, "--out") {
                Some(out) => {
                    if let Err(e) = std::fs::write(&out, text) {
                        eprintln!("error: {out}: {e}");
                        return Some(1);
                    }
                    eprintln!("{} new or changed lines → {out}", lines.len());
                }
                None => print!("{text}"),
            }
            Some(0)
        }
        Err(e) => {
            eprintln!("error: {e}");
            Some(1)
        }
    }
}

use vi_translator_core::memory::Entry;

/// How much the memory trusts each source: a better-trusted translation is never replaced by a less trusted one.
/// memory.rs's own `rank` (private there), in the same order: the tests check it against the memory itself.
fn rank(source: &str) -> u8 {
    match source {
        "reviewed" => 6,
        "phrasebook" => 5,
        "claude" | "openai" => 4,
        "deepl" | "azure" | "google" => 3,
        "libre" => 2,
        _ => 1,
    }
}

/// The lines of a file, or none when there's no such file.
fn file_lines(path: &Path) -> Result<Vec<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(t) => Ok(t.lines().map(String::from).collect()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// The memory as the app takes it when it loads (memory.rs: `Memory::load`), its files only read: its sealed file
/// (`memory-<lang>.dat`), the plain one from before encryption, and for Arabic `reviewed.jsonl`; a later line wins
/// unless a better-trusted one is there already. Each key's line, with its place among them.
fn effective(dir: &Path, lang: &str) -> Result<std::collections::HashMap<String, (usize, Entry)>, String> {
    let kind = format!("memory/{lang}");
    let mut lines: Vec<Entry> = file_lines(&dir.join(format!("memory-{lang}.dat")))?
        .iter()
        .filter_map(|l| vi_translator_core::secure::open(&kind, l))
        .filter_map(|j| serde_json::from_str::<Entry>(&j).ok())
        .collect();
    let legacy = if lang == "ar" { dir.join("memory.jsonl") } else { dir.join(format!("memory-{lang}.jsonl")) };
    lines.extend(file_lines(&legacy)?.iter().filter_map(|l| serde_json::from_str::<Entry>(l).ok()));
    if lang == "ar" {
        lines.extend(file_lines(&dir.join("reviewed.jsonl"))?.iter().filter_map(|l| serde_json::from_str::<Entry>(l).ok()).map(|mut e| {
            e.source = "reviewed".into();
            e.en = vi_translator_core::memory::key_of(&e.en);
            e
        }));
    }
    let mut map = std::collections::HashMap::new();
    for (i, e) in lines.into_iter().enumerate() {
        let keep_old = map.get(&e.en).is_some_and(|(_, old): &(usize, Entry)| rank(&old.source) > rank(&e.source));
        if !keep_old {
            map.insert(e.en.clone(), (i, e));
        }
    }
    Ok(map)
}

/// The lines the memory after takes and the memory before didn't (a new line, or another Arabic or source for the
/// same), in the order they were added; as JSON lines. Both memories only read.
pub fn new_translations(before: &Path, after: &Path, lang: &str) -> Result<Vec<String>, String> {
    let old = effective(before, lang)?;
    let mut out: Vec<(usize, String)> = effective(after, lang)?
        .into_values()
        .filter(|(_, e)| old.get(&e.en).is_none_or(|(_, o)| o.ar != e.ar || o.source != e.source))
        .map(|(i, e)| (i, serde_json::json!({ "en": e.en, "ar": e.ar, "source": e.source }).to_string()))
        .collect();
    out.sort();
    Ok(out.into_iter().map(|(_, l)| l).collect())
}

/// What a merge does with each line of the trial: added (new to the memory), in place of the memory's (the same or a
/// better-trusted source: the app would take it too), the same as the memory's already, or the memory's kept (its
/// own is better trusted).
#[derive(Default)]
pub struct MergePlan {
    pub add: Vec<Entry>,
    pub replace: Vec<(Entry, Entry)>,
    pub same: usize,
    pub kept: Vec<(Entry, Entry)>,
}

/// What merging these lines (`--fork-new-translations`'s) into the memory in `dir` would do; nothing written.
pub fn merge_plan(jsonl: &str, dir: &Path, lang: &str) -> Result<MergePlan, String> {
    let now = effective(dir, lang)?;
    let mut plan = MergePlan::default();
    for (n, line) in jsonl.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let mut e: Entry = serde_json::from_str(line).map_err(|err| format!("line {}: {err}", n + 1))?;
        e.en = vi_translator_core::memory::key_of(&e.en);
        if e.en.is_empty() || e.ar.trim().is_empty() {
            continue;
        }
        match now.get(&e.en) {
            None => plan.add.push(e),
            Some((_, old)) if old.ar == e.ar && old.source == e.source => plan.same += 1,
            Some((_, old)) if rank(&old.source) > rank(&e.source) => plan.kept.push((old.clone(), e)),
            Some((_, old)) => plan.replace.push((old.clone(), e)),
        }
    }
    Ok(plan)
}

/// The plan carried out: the memory's file copied aside, then the lines added to its end (sealed, as the app adds
/// them), then read back. The copy's path.
pub fn merge_apply(plan: &MergePlan, dir: &Path, lang: &str) -> Result<Option<PathBuf>, String> {
    let lines: Vec<&Entry> = plan.add.iter().chain(plan.replace.iter().map(|(_, e)| e)).collect();
    if lines.is_empty() {
        return Ok(None);
    }
    let path = dir.join(format!("memory-{lang}.dat"));
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let aside = dir.join(format!("memory-{lang}.dat.before-merge-{stamp}"));
    if path.exists() {
        std::fs::copy(&path, &aside).map_err(|e| format!("{}: {e}", aside.display()))?;
    } else {
        std::fs::write(&aside, b"").map_err(|e| format!("{}: {e}", aside.display()))?;
    }
    let kind = format!("memory/{lang}");
    // (a file whose last line wasn't ended: the first line added on a line of its own)
    let unended = std::fs::read(&path).is_ok_and(|b| b.last().is_some_and(|&c| c != b'\n'));
    let body: String = (if unended { "\n" } else { "" }).to_string()
        + &lines.iter().map(|e| vi_translator_core::secure::seal(&kind, &serde_json::to_string(e).unwrap_or_default()) + "\n").collect::<String>();
    use std::io::Write;
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .and_then(|mut f| f.write_all(body.as_bytes()).and_then(|_| f.flush()))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let after = effective(dir, lang)?;
    let missing = lines.iter().filter(|e| after.get(&e.en).is_none_or(|(_, a)| a.ar != e.ar || a.source != e.source)).count();
    if missing > 0 {
        return Err(format!("{missing} lines not taken after the merge: the memory before it is {}", aside.display()));
    }
    Ok(Some(aside))
}

fn merge_cli(args: &[String], i: usize) -> i32 {
    let (Some(file), Some(dir)) = (args.get(i + 1), args.get(i + 2)) else {
        eprintln!("usage: --fork-merge-translations <new-translations.jsonl> <memory folder> [--lang ar] [--apply]");
        return 2;
    };
    let lang = arg(args, "--lang").unwrap_or_else(|| "ar".into());
    let apply = args.iter().any(|a| a == "--apply");
    let dir = Path::new(dir);
    let plan = match std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}")).and_then(|t| merge_plan(&t, dir, &lang)) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            return 1;
        }
    };
    let json = |action: &str, e: &Entry, was: Option<&Entry>| {
        let mut v = serde_json::json!({ "action": action, "en": e.en, "ar": e.ar, "source": e.source });
        if let Some(w) = was {
            v["memory_ar"] = w.ar.clone().into();
            v["memory_source"] = w.source.clone().into();
        }
        v.to_string()
    };
    for e in &plan.add {
        println!("{}", json("add", e, None));
    }
    for (old, e) in &plan.replace {
        println!("{}", json("replace", e, Some(old)));
    }
    for (old, e) in &plan.kept {
        println!("{}", json("keep-memory", e, Some(old)));
    }
    eprintln!(
        "{} new, {} in place of the memory's, {} the same already, {} kept as the memory has them (better trusted)",
        plan.add.len(),
        plan.replace.len(),
        plan.same,
        plan.kept.len()
    );
    if !apply {
        eprintln!("nothing written (--apply to merge)");
        return 0;
    }
    #[cfg(windows)]
    {
        let others = others_running();
        if !others.is_empty() {
            eprintln!("error: close VI Translator first: {}", others.join(", "));
            return 1;
        }
    }
    match merge_apply(&plan, dir, &lang) {
        Ok(Some(aside)) => {
            eprintln!("merged; the memory before it: {}", aside.display());
            0
        }
        Ok(None) => {
            eprintln!("nothing to merge");
            0
        }
        Err(e) => {
            eprintln!("error: {e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vi_translator_core::memory::{Memory, key_of};

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fork-isolated-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Lines written into a memory's file as the app writes them, in this order (whatever their sources).
    fn write_lines(dir: &Path, lines: &[(&str, &str, &str)]) {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("memory-ar.dat")).unwrap();
        for (en, ar, source) in lines {
            let e = Entry { en: key_of(en), ar: ar.to_string(), source: source.to_string(), ..Default::default() };
            writeln!(f, "{}", vi_translator_core::secure::seal("memory/ar", &serde_json::to_string(&e).unwrap())).unwrap();
        }
    }

    #[test]
    fn fork_the_isolated_folder_is_made_ready_or_refused() {
        let base = temp("ready");
        let root = prepare(&base.join("trial")).expect("a folder that can be made");
        for (_, dir) in parts(&root) {
            assert!(dir.is_dir() && dir.starts_with(&root), "{}", dir.display());
        }
        // (a file where the folder should be: refused, not used)
        std::fs::write(base.join("not-a-folder"), b"x").unwrap();
        assert!(prepare(&base.join("not-a-folder")).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The trial's memory read as the app reads it: whatever two sources one line has, in either order, the one the
    /// memory itself takes (memory.rs's `rank`, checked here through the memory's own loading).
    #[test]
    fn fork_the_memory_is_read_as_the_app_reads_it() {
        let sources = ["reviewed", "phrasebook", "claude", "openai", "deepl", "azure", "google", "libre", "local", "other"];
        let base = temp("rank");
        for (i, a) in sources.iter().enumerate() {
            for (j, b) in sources.iter().enumerate() {
                let dir = base.join(format!("{i}-{j}"));
                std::fs::create_dir_all(&dir).unwrap();
                write_lines(&dir, &[("Get in the car.", "اركب", a), ("Get in the car.", "ادخل", b)]);
                let mine = effective(&dir, "ar").unwrap();
                let (_, e) = &mine[&key_of("Get in the car.")];
                let (segs, source) = Memory::load(dir.clone(), "ar").get("Get in the car.", &[], &[]).unwrap();
                let ar: String = segs.iter().map(|s| s.0.as_str()).collect();
                assert_eq!((e.ar.as_str(), e.source.as_str()), (ar.as_str(), source.as_str()), "{a} then {b}");
            }
        }
        // (and the reviewed file, in place of the memory's own)
        let dir = base.join("reviewed");
        std::fs::create_dir_all(&dir).unwrap();
        write_lines(&dir, &[("Lose the cops.", "تخلّص من الشرطة", "claude")]);
        std::fs::write(dir.join("reviewed.jsonl"), "{\"en\":\"Lose the cops.\",\"ar\":\"اهرب من الشرطة\",\"source\":\"x\"}\n").unwrap();
        let (_, e) = &effective(&dir, "ar").unwrap()[&key_of("Lose the cops.")];
        assert_eq!((e.ar.as_str(), e.source.as_str()), ("اهرب من الشرطة", "reviewed"));
        let (segs, source) = Memory::load(dir.clone(), "ar").get("Lose the cops.", &[], &[]).unwrap();
        assert_eq!((segs.iter().map(|s| s.0.as_str()).collect::<String>().as_str(), source.as_str()), ("اهرب من الشرطة", "reviewed"));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn fork_the_new_translations_are_those_added_after_the_copy() {
        let base = temp("new");
        let (before, after) = (base.join("before"), base.join("after"));
        let seg = |t: &str| vec![(t.to_string(), None)];
        {
            let mut m = Memory::load(before.clone(), "ar");
            m.put("Get in the car.", &seg("اركب السيارة."), "local");
            m.put("Lose the cops.", &seg("تخلّص من الشرطة."), "local");
            m.put("Follow him.", &seg("اتبعه."), "reviewed");
            m.put("Wait here.", &seg("انتظر هنا."), "local");
        }
        std::fs::create_dir_all(&after).unwrap();
        std::fs::copy(before.join("memory-ar.dat"), after.join("memory-ar.dat")).unwrap();
        {
            let mut m = Memory::load(after.clone(), "ar");
            m.put("Meet me at the docks.", &seg("قابلني عند الأرصفة."), "local");
            m.put("Lose the cops.", &seg("اهرب من الشرطة."), "reviewed");
        }
        // (a line the memory doesn't take — a reviewed one is there — and a line changed and changed back)
        write_lines(&after, &[("Follow him.", "الحقه.", "local"), ("Wait here.", "قف هنا.", "local"), ("Wait here.", "انتظر هنا.", "local")]);
        let size_before = std::fs::metadata(before.join("memory-ar.dat")).unwrap().len();
        let lines = new_translations(&before, &after, "ar").unwrap();
        assert_eq!(lines.len(), 2, "{lines:?}");
        let key = |en: &str| serde_json::json!(key_of(en)).to_string();
        assert!(lines[0].contains(&key("Meet me at the docks.")) && lines[0].contains("قابلني"), "{lines:?}");
        assert!(lines[1].contains(&key("Lose the cops.")) && lines[1].contains("اهرب") && lines[1].contains("reviewed"), "{lines:?}");
        // (the baseline only read)
        assert_eq!(std::fs::metadata(before.join("memory-ar.dat")).unwrap().len(), size_before);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The trial's lines into the everyday memory only when asked: before that, nothing written; then its file kept
    /// aside first, the new lines taken, a better-trusted line of its own kept.
    #[test]
    fn fork_the_trial_lines_go_into_the_memory_only_when_asked() {
        let base = temp("merge");
        let (everyday, trial) = (base.join("everyday"), base.join("trial"));
        std::fs::create_dir_all(&everyday).unwrap();
        std::fs::create_dir_all(&trial).unwrap();
        write_lines(&everyday, &[("Follow him.", "اتبعه.", "reviewed"), ("Wait here.", "انتظر هنا.", "local")]);
        std::fs::copy(everyday.join("memory-ar.dat"), trial.join("memory-ar.dat")).unwrap();
        let baseline = base.join("baseline");
        std::fs::create_dir_all(&baseline).unwrap();
        std::fs::copy(everyday.join("memory-ar.dat"), baseline.join("memory-ar.dat")).unwrap();
        write_lines(&trial, &[("Meet me at the docks.", "قابلني عند الأرصفة.", "local"), ("Wait here.", "قف هنا.", "claude")]);
        // (meanwhile reviewed in the everyday copy: its own stays)
        write_lines(&everyday, &[("Meet me at the docks.", "لاقني عند الميناء.", "reviewed")]);
        let jsonl = new_translations(&baseline, &trial, "ar").unwrap().join("\n");
        let bytes = std::fs::read(everyday.join("memory-ar.dat")).unwrap();
        let plan = merge_plan(&jsonl, &everyday, "ar").unwrap();
        assert_eq!((plan.add.len(), plan.replace.len(), plan.same, plan.kept.len()), (0, 1, 0, 1));
        assert_eq!(std::fs::read(everyday.join("memory-ar.dat")).unwrap(), bytes, "the plan writes nothing");
        let aside = merge_apply(&plan, &everyday, "ar").unwrap().expect("a line merged");
        assert_eq!(std::fs::read(&aside).unwrap(), bytes, "the memory before the merge, kept aside");
        let m = Memory::load(everyday.clone(), "ar");
        let text = |en: &str| m.get(en, &[], &[]).map(|(s, src)| (s.iter().map(|x| x.0.as_str()).collect::<String>(), src));
        assert_eq!(text("Wait here."), Some(("قف هنا.".to_string(), "claude".to_string())));
        assert_eq!(text("Meet me at the docks."), Some(("لاقني عند الميناء.".to_string(), "reviewed".to_string())));
        assert_eq!(text("Follow him."), Some(("اتبعه.".to_string(), "reviewed".to_string())));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn fork_the_window_says_it_is_the_experimental_copy_only_when_isolated() {
        // (the process's own isolated folder isn't set in tests)
        assert_eq!(title("VI Translator 2.0.3"), "VI Translator 2.0.3");
    }

    /// Another copy of the app by its window's title; not a folder of that name open in Explorer.
    #[test]
    fn fork_another_copy_is_told_by_its_title_not_by_a_folders() {
        for t in ["VI Translator 1.6.5", "VI Translator 2.0.3 — تجريبية معزولة", "VI Translator v1.4.4"] {
            assert!(app_title(t), "{t}");
        }
        for t in ["VI Translator", "VI Translator Test", "VI Translator - Xbox", "My VI Translator 1.6.5"] {
            assert!(!app_title(t), "{t}");
        }
    }
}
