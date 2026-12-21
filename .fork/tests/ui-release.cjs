// fork: the measurement tools are in the app's window in a release build too (see FORK.md).
//
// The original shows its Debugging section in development builds only (app.js: dev_build), and this
// copy's builds are release ones: the measurement log's switch, once put inside Debugging, could not be
// seen in them. This test opens the real window (ui/index.html and every script of it) in Chromium, the
// app's commands answered by a stand-in for the app, with dev_build false (a release build) and true (a
// development build), in English and in Arabic, and checks:
// - the app started (it asked dev_build), and left Debugging hidden in a release build, shown in a
//   development one (the original's behaviour, unchanged);
// - the fork's section "Measurement (this copy)" is not inside Debugging, is there once, and can be seen
//   on the Show on tab, with the log's switch, its size and its folder button, in both builds;
// - the switch saves the fork's setting; the section is in the window's language;
// - with an update of the original out: its banner only announces it (the release page), and "Update
//   now" doesn't install it (Phase 1.1);
// - Source → "Game picture 1920 × 1080 (this copy)": there for the Xbox window only, under "Part of the
//   window"; its switch saves and sets; the stream's own resolution and the picture the reading gets told
//   apart; "all checked" only when the app says so — a check that couldn't be made is said; a part of the
//   window chosen by hand turns it off (the window keeping its size);
// - the dialogue sampler (fork_sampler.rs): off by default, its switch and limit saved, its folder asked for, what it saved
//   said under it;
// - Game pages → the Xbox layer's switch above the game's own, and the dialogue's reading hold (fork/reading_hold.rs) on
//   by default right under the quick clear's switch, saved off when turned off.
//
//   node .fork/tests/ui-release.cjs <fixture.json>
// fixture.json: `cargo run -q --manifest-path core/Cargo.toml --example fork_window_fixture` (the app's default
// settings and languages, as the app sends them). Needs the playwright package (NODE_PATH) and Chromium.
const path = require("path");
const fs = require("fs");
const { chromium } = require("playwright");

const UI = path.resolve(__dirname, "../../ui/index.html");
// (the window's shared pages and files — common.js, i18n.js, the fonts — are the core's since 1.6.0, core/web: the
// app's build copies them into ui/, src-tauri/build.rs; with no build here, copied the same way first)
(function copyShared(from, to) {
  for (const e of fs.readdirSync(from, { withFileTypes: true })) {
    const src = path.join(from, e.name), dst = path.join(to, e.name);
    if (e.isDirectory()) {
      fs.mkdirSync(dst, { recursive: true });
      copyShared(src, dst);
    } else fs.copyFileSync(src, dst);
  }
})(path.resolve(__dirname, "../../core/web"), path.dirname(UI));
const fixture = JSON.parse(fs.readFileSync(process.argv[2] || "", "utf8"));

let failures = 0;
function check(ok, what) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) failures++;
}

const XBOX = "Xbox — VI Translator";
/// The app's picture state (fork_picture_status) as it sends it: the switch off, the window at its own size.
const picture = (over = {}) => ({
  available: true, title: XBOX, target: [1920, 1080], on: false, source_is_xbox: true,
  window: { inner: [2560, 1520], scale: 2, visible: true, minimized: false, maximized: false, fullscreen: false },
  keep: null, raw: [2564, 1580], crop: null, in_effect: false, reader: [2564, 1580],
  page: { stream: [1920, 1080], view: [2560, 1520], drawn: [0, 40, 2560, 1440], scale: 1.333, bars: [0, 40, 0, 40], cut: [0, 0, 0, 0], videos: 1, verdict: "bars" },
  page_age_s: 2, image: null, image_age_s: null, verdict: "off", reasons: [], changes: { resizes: 0, crop: 0, moves: 0 },
  ...over,
});
/// …once set: the window and the frame read 1920 × 1080, the page filling it one for one, the picture still.
const set = picture({
  on: true, window: { inner: [1920, 1080], scale: 2, visible: true, minimized: false, maximized: false, fullscreen: false }, keep: "kept",
  raw: [1924, 1140], crop: { x: 2, y: 58, w: 1920, h: 1080, missing: 0, kind: "window" }, in_effect: true, reader: [1920, 1080],
  page: { stream: [1920, 1080], view: [1920, 1080], drawn: [0, 0, 1920, 1080], scale: 1, bars: [0, 0, 0, 0], cut: [0, 0, 0, 0], videos: 1, verdict: "fills" },
  image: { result: "still", size: [1920, 1080], margins: [0, 0, 0, 0] }, image_age_s: 1, verdict: "unverified", reasons: ["image_still"], changes: { resizes: 1, crop: 2, moves: 0 },
});
const checked = { ...set, image: { result: "reaches", size: [1920, 1080], margins: [0, 0, 0, 0] }, verdict: "ok", reasons: [] };

async function run(browser, { dev, lang, update = null, source = "" }) {
  const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
  const errors = [];
  // (each error with where it came from: the fork's script, or the rest of the window with this stand-in)
  page.on("pageerror", (e) => errors.push(`${e.message} @ ${(e.stack || "").split("\n").slice(1, 2).join("").trim()}`));
  const config = { ...fixture.config, ui_lang: lang, window_title: source };
  await page.addInitScript(
    ({ dev, config, langs, schema, update, pictures }) => {
      window.__calls = [];
      let fork = { line_log: false, line_log_mb: 16, install_upstream_updates: false, xbox_picture_1080: false, xbox_pages: false, dialogue_sampler: false, dialogue_sampler_mb: 3072 };
      let pic = pictures.off;
      const answers = {
        get_config: config,
        settings_schema: schema,
        dev_build: dev,
        app_version: "1.4.4",
        has_offline: true,
        update_status: update,
        fork_open_update_page: null,
        install_update: null,
        list_langs: langs,
        list_fonts: [],
        list_windows: [],
        list_screens: [],
        // (as the app answers them: an object of lists, the Xbox player's window among the sources)
        list_sources: { windows: [], devices: [], obs: { ok: false, error: "OBS is not running" }, screens: [], xbox: "Xbox — VI Translator", ps5: "ps5:" },
        page_options: { pages: [], options: [] },
        list_tvs: [],
        find_tvs: [],
        get_screen: { layout: null, reason: [] },
        frame_saver_status: { on: false, count: 0, folder: null },
        perf_status: null,
        sound_inputs: [],
        sound_status: "",
        vcam_status: "",
        fork_settings_get: () => fork,
        fork_settings_set: (a) => (fork = { ...a.value }),
        fork_open_log_folder: "C:/data",
        fork_evidence_mark: 1,
        fork_open_evidence_folder: "C:/data/fork-evidence",
        // (the dialogue sampler: on once its switch is, a session's pictures counted)
        fork_sampler_status: () => (fork.dialogue_sampler ? { on: true, folder: "C:/data/dialogue-samples/2026-12-03_06-00-00Z", saved: 1234, bytes: 70 * 1048576, uncovered: 2, stopped: null } : { on: false }),
        fork_open_samples_folder: "C:/data/dialogue-samples",
        fork_picture_status: () => pic,
        fork_picture_set: (a) => {
          fork = { ...fork, xbox_picture_1080: !!a.on };
          return (pic = a.on ? pictures.set : pictures.off);
        },
        fork_picture_check: () => (pic = pictures.checked),
        window_still: null,
      };
      const reply = (cmd, args) => {
        window.__calls.push([cmd, args || null]);
        const a = answers[cmd];
        return typeof a === "function" ? a(args) : a === undefined ? null : a;
      };
      const win = { setFullscreen: async () => {}, isFullscreen: async () => false, listen: async () => () => {}, onResized: async () => () => {} };
      window.__TAURI__ = {
        core: { invoke: async (cmd, args) => reply(cmd, args) },
        event: { listen: async () => () => {}, emit: async () => {} },
        window: { getCurrentWindow: () => win },
        webviewWindow: { getCurrentWebviewWindow: () => win },
      };
    },
    { dev, config, langs: fixture.langs, schema: fixture.schema || null, update, pictures: { off: picture(), set, checked } },
  );
  await page.goto("file://" + UI);
  const label = `${dev ? "development" : "release"} build, ${lang}${update ? ", an update of the original out" : ""}`;
  // the app started: it asked whether this is a development build (and has answered it by now)
  const started = await page
    .waitForFunction(() => window.__calls.some((c) => c[0] === "dev_build"), null, { timeout: 20000 })
    .then(() => true)
    .catch(() => false);
  check(started, `${label}: the app started (asked dev_build)`);
  await page.waitForTimeout(500);
  // (2.0.3: the original's Debugging is a tab of its own, its button in the rail there in development builds — or with
  // its developer mode turned on, Ctrl+Shift+Alt+D)
  const debugHidden = await page.evaluate(() => document.getElementById("rail-debug")?.hidden);
  check(debugHidden === !dev, `${label}: the original's Debug tab is ${dev ? "shown" : "hidden"}, as the original does`);
  const where = await page.evaluate(() => {
    const sec = document.getElementById("fork-measure");
    const debug = document.getElementById("tab-debug");
    return { sections: document.querySelectorAll("#fork-measure").length, switches: document.querySelectorAll("#fork-log").length, inDebug: !!(sec && debug && debug.contains(sec)) };
  });
  check(where.sections === 1 && where.switches === 1, `${label}: the measurement section and its switch are there once`);
  check(!where.inDebug, `${label}: the measurement section is not inside Debugging`);
  // on the Show on tab (the app's own tab button)
  await page.click('.tabs button[data-tab="show"]').catch(() => {});
  for (const id of ["#fork-measure h3", "#fork-log", "#fork-log-mb", "#fork-log-open"]) {
    check(await page.isVisible(id), `${label}: ${id} can be seen on the Show on tab`);
  }
  const title = await page.evaluate(() => document.querySelector("#fork-measure h3")?.textContent || "");
  check(lang === "ar" ? title.includes("القياس") : title.includes("Measurement"), `${label}: the section is in the window's language (${title.trim()})`);
  // the switch saves the fork's setting
  await page.click("#fork-log", { timeout: 3000 }).catch(() => {});
  const saved = await page
    .waitForFunction(() => window.__calls.some((c) => c[0] === "fork_settings_set" && c[1] && c[1].value && c[1].value.line_log === true), null, { timeout: 5000 })
    .then(() => true)
    .catch(() => false);
  check(saved, `${label}: the switch saves the measurement log's setting`);
  // a part of a session's log is 16 MB at the least (nothing is deleted when one is full)
  const mb = await page.evaluate(() => { const i = document.getElementById("fork-log-mb"); return i ? [i.min, i.value] : null; });
  check(mb && mb[0] === "16" && Number(mb[1]) >= 16, `${label}: a log part is 16 MB at the least (${mb})`);
  // the evidence recorder (fork-settings.json: evidence): its switch saves it, its button marks a moment, and the
  // original's frame saver is driven through its own controls (Debugging's, hidden in a release build)
  for (const id of ["#fork-ev", "#fork-ev-mark", "#fork-ev-open", "#fork-frames", "#fork-frames-s", "#fork-frames-open"]) {
    check(await page.isVisible(id), `${label}: ${id} can be seen on the Show on tab`);
  }
  check(await page.isDisabled("#fork-ev-mark"), `${label}: no moment can be marked with the recorder off`);
  await page.click("#fork-ev", { timeout: 3000 }).catch(() => {});
  const evSaved = await page
    .waitForFunction(() => window.__calls.some((c) => c[0] === "fork_settings_set" && c[1] && c[1].value && c[1].value.evidence === true), null, { timeout: 5000 })
    .then(() => true)
    .catch(() => false);
  check(evSaved, `${label}: the switch saves the evidence recorder's setting`);
  await page.waitForFunction(() => !document.getElementById("fork-ev-mark").disabled, null, { timeout: 3000 }).catch(() => {});
  await page.click("#fork-ev-mark", { timeout: 3000 }).catch(() => {});
  const marked = await page.waitForFunction(() => window.__calls.some((c) => c[0] === "fork_evidence_mark"), null, { timeout: 3000 }).then(() => true).catch(() => false);
  check(marked, `${label}: the button marks a moment`);
  // the dialogue sampler: its switch saves it (off by default), its limit is kept within 0.5 to 64 GB and saved in MB,
  // its folder button asks the app, and once on, what it has saved is said under it
  for (const id of ["#fork-ds", "#fork-ds-gb", "#fork-ds-open"]) {
    check(await page.isVisible(id), `${label}: ${id} can be seen on the Show on tab`);
  }
  check(!(await page.isChecked("#fork-ds")), `${label}: the dialogue samples are off by default`);
  await page.click("#fork-ds", { timeout: 3000 }).catch(() => {});
  const dsSaved = await page
    .waitForFunction(() => window.__calls.some((c) => c[0] === "fork_settings_set" && c[1] && c[1].value && c[1].value.dialogue_sampler === true), null, { timeout: 5000 })
    .then(() => true)
    .catch(() => false);
  check(dsSaved, `${label}: the switch saves the dialogue samples' setting`);
  const dsLine = await page
    .waitForFunction(() => /1234/.test(document.getElementById("fork-ds-status")?.textContent || ""), null, { timeout: 5000 })
    .then(() => page.evaluate(() => document.getElementById("fork-ds-status").textContent))
    .catch(() => "");
  check(dsLine.includes("1234") && dsLine.includes("70") && (lang === "ar" ? dsLine.includes("صورة") : dsLine.includes("pictures")), `${label}: what the sampler saved is said (${dsLine.trim()})`);
  await page.fill("#fork-ds-gb", "100");
  await page.dispatchEvent("#fork-ds-gb", "change");
  const dsMb = await page
    .waitForFunction(() => window.__calls.some((c) => c[0] === "fork_settings_set" && c[1] && c[1].value && c[1].value.dialogue_sampler_mb === 65536), null, { timeout: 5000 })
    .then(() => true)
    .catch(() => false);
  check(dsMb, `${label}: the samples' limit is kept at 64 GB at the most, saved in MB`);
  await page.click("#fork-ds-open", { timeout: 3000 }).catch(() => {});
  const dsOpen = await page.waitForFunction(() => window.__calls.some((c) => c[0] === "fork_open_samples_folder"), null, { timeout: 3000 }).then(() => true).catch(() => false);
  check(dsOpen, `${label}: the folder button asks the app to open the samples' folder`);
  await page.click("#fork-ds", { timeout: 3000 }).catch(() => {});
  await page.click("#fork-frames", { timeout: 3000 }).catch(() => {});
  const frames = await page.evaluate(() => [!!document.getElementById("dbg-save")?.checked, typeof cfg === "object" && cfg ? cfg.debug_save_frames : null]);
  check(frames[0] === true && frames[1] === true, `${label}: the frame saver's switch is the original's own (${frames})`);
  await page.click("#fork-frames", { timeout: 3000 }).catch(() => {});
  // an update of the original: announced only
  if (update) {
    const bar = await page.waitForFunction(() => !document.getElementById("update-bar").classList.contains("hidden") && /1\.4\.5/.test(document.getElementById("update-text").textContent) && document.getElementById("update-now").textContent !== "Update now", null, { timeout: 5000 }).then(() => true).catch(() => false);
    const text = await page.evaluate(() => document.getElementById("update-text").textContent);
    check(bar, `${label}: the original's update is announced (${text.trim()})`);
    await page.click("#update-now", { timeout: 3000 }).catch(() => {});
    await page.waitForTimeout(300);
    const calls = await page.evaluate(() => window.__calls.map((c) => c[0]));
    check(calls.includes("fork_open_update_page") && !calls.includes("install_update"), `${label}: "Update now" opens the release page and installs nothing`);
  }
  // (on 2.0.3: the Xbox window's 1920 × 1080 picture comes back with its phase, made for 2.0.3's own reading and proven
  // first: not offered meanwhile, its switch kept as it is)
  await page.click('.tabs button[data-tab="source"]').catch(() => {});
  await page.waitForTimeout(1800);
  const picThere = await page.evaluate(() => !!document.getElementById("fork-picture"));
  check(!picThere, `${label}: the 1920 × 1080 picture isn't offered yet (it comes back with its phase)`);
  // Game pages → the Xbox layer's switch, above the game's own switches; whether the source is an Xbox said
  await page.click('.tabs button[data-tab="pages"]').catch(() => {});
  await page.waitForTimeout(500);
  const xp = await page.evaluate(() => {
    const sec = document.getElementById("fork-xbox-pages"), form = document.getElementById("pages-form");
    return { n: document.querySelectorAll("#fork-xbox-pages-on").length, above: !!sec && !!form && sec.nextElementSibling === form, now: (document.getElementById("fork-xbox-pages-now") || {}).textContent || "" };
  });
  check(xp.n === 1 && xp.above, `${label}: the game pages on Xbox switch is there once, above the game's own switches`);
  check(await page.isVisible("#fork-xbox-pages-on"), `${label}: #fork-xbox-pages-on can be seen on the Game pages tab`);
  const xbox = source === XBOX, ar = lang === "ar";
  check(xbox ? xp.now.includes(ar ? "المصدر الآن Xbox" : "The source now is an Xbox") : xp.now.includes(ar ? "ليس Xbox" : "isn't an Xbox"), `${label}: the source said to be ${xbox ? "" : "no "}Xbox (${xp.now.trim()})`);
  await page.click("#fork-xbox-pages-on", { timeout: 3000 }).catch(() => {});
  const xpSaved = await page
    .waitForFunction(() => window.__calls.some((c) => c[0] === "fork_settings_set" && c[1] && c[1].value && c[1].value.xbox_pages === true), null, { timeout: 5000 })
    .then(() => true)
    .catch(() => false);
  check(xpSaved, `${label}: the switch saves the game pages on Xbox setting`);
  // the dialogue's reading hold (fork-settings.json: subtitles_reading_hold): on by default, right under the quick
  // clear's switch and its note, and turned off it saves off
  const rh = await page.evaluate(() => {
    const box = document.getElementById("fork-xbox-reading-hold"), qc = document.getElementById("fork-xbox-quick-clear");
    const qcLabel = qc && qc.closest("label"), rhLabel = box && box.closest("label");
    const under = !!qcLabel && !!rhLabel && !!qcLabel.nextElementSibling && qcLabel.nextElementSibling.nextElementSibling === rhLabel;
    return { n: document.querySelectorAll("#fork-xbox-reading-hold").length, on: !!box && box.checked, under };
  });
  check(rh.n === 1 && rh.on && rh.under, `${label}: the dialogue's reading hold switch is there once, on by default, right under the quick clear's`);
  await page.click("#fork-xbox-reading-hold", { timeout: 3000 }).catch(() => {});
  const rhSaved = await page
    .waitForFunction(() => window.__calls.some((c) => c[0] === "fork_settings_set" && c[1] && c[1].value && c[1].value.subtitles_reading_hold === false), null, { timeout: 5000 })
    .then(() => true)
    .catch(() => false);
  check(rhSaved, `${label}: the reading hold switch saves it off`);
  const forkErrors = errors.filter((e) => e.includes("fork.js"));
  check(forkErrors.length === 0, `${label}: no error from the fork's script${forkErrors.length ? ": " + forkErrors.join(" | ") : ""}`);
  for (const e of errors.filter((e) => !e.includes("fork.js"))) console.log(`     (the window, with this stand-in for the app: ${e})`);
  await page.close();
}

(async () => {
  const browser = await chromium.launch();
  try {
    await run(browser, { dev: false, lang: "en" });
    await run(browser, { dev: true, lang: "en" });
    await run(browser, { dev: false, lang: "ar" });
    // (an update of the original is out)
    const update = { version: "1.4.5", notes: "", page: "https://github.com/vi-translator/vi-translator-desktop/releases/tag/v1.4.5", app_bundle: false };
    await run(browser, { dev: false, lang: "ar", update });
    // (the Xbox window as the source: the 1920 × 1080 picture)
    await run(browser, { dev: false, lang: "en", source: XBOX });
    await run(browser, { dev: false, lang: "ar", source: XBOX });
  } finally {
    await browser.close();
  }
  console.log(failures ? `${failures} failed` : "all passed");
  process.exit(failures ? 1 : 0);
})().catch((e) => {
  console.error(e);
  process.exit(2);
});
