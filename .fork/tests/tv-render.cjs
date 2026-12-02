// This copy's test of the TV page on 2.0.3, phase 1 (see FORK.md: "الانتقال إلى 2.0.3"): core/web/tv.html drawn in
// Chromium as a TV draws it, with the state the app makes (its own defaults: `cargo run --example fork_tv_state`) and
// long Arabic subtitles and a help line, then a page — checked for Arabic right to left, the original's text off the
// screen, and page errors; and this copy's measurement hooks in the page:
//   - while the PC's log is on (`X-Ack: 1` on the state), each state drawn is said back (`tv/drawn`, with the time from
//     its arrival to its paint and the drawing's own time);
//   - with the log off, nothing is said;
//   - a fault while drawing a state is said (`tv/drawn?…&error=`) before the page clears and asks again, as ever.
// At 1920 × 1080 and 1280 × 720. Nothing here comes from the user's sessions: the words are made up. (This copy's own
// overlays — the prompts, the vehicle's card — and its phone come back with their phases, with their checks here.)
//
//   NODE_PATH=$(npm root -g) node .fork/tests/tv-render.cjs <state.json> [<screenshots dir>]
//   (TV_PAGE=legacy: the page for old TVs' browsers, web/legacy/tv.html)
const fs = require("fs");
const path = require("path");
const { chromium } = require("playwright");

const WEB = path.join(__dirname, "..", "..", "core", "web");
const base = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
const shots = process.argv[3] || "";
const LONG = "هذا نص تجريبي طويل لاختبار التفاف الأسطر في العرض على التلفاز دون أي اقتطاع للكلمات أو خروجها عن الشاشة";
const PNG = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAgAAAAICAYAAADED76LAAAAG0lEQVR4nGP8z8DwnwEJMDEgAUYmBhQwqAAAJ3YCAZ0fJwYAAAAASUVORK5CYII=";

function lines() {
  const s = JSON.parse(JSON.stringify(base));
  delete s.fork_prompts_template;
  s.shown = {
    subtitles: { area: "subtitles", en: "x", segments: [["المتحدث: ", "name:#c89632"], [LONG, null]], en_segments: [["x", null]], line_h: 0.032, at: 1 },
    help: { area: "help", en: "x", segments: [["اضغط ", null], ["", "icon:" + PNG], [" " + LONG, null]], en_segments: [["x", null]], line_h: 0.026, at: 1 },
  };
  return s;
}

function paged() {
  const s = lines();
  const tpl = base.fork_prompts_template;
  s.screen = Object.assign(JSON.parse(JSON.stringify(tpl)), { id: "lorem_page", title_en: "LOREM", title_ar: "صفحة", title: { x: 0.1, y: 0.1, w: 0.2, h: 0.04 }, title_color: "#ffffff" });
  return s;
}

async function main() {
  const browser = await chromium.launch();
  const fails = [];
  for (const [W, H] of [[1920, 1080], [1280, 720]]) {
    const page = await browser.newPage({ viewport: { width: W, height: H } });
    let current = lines(), version = 1, served = 0, ack = true;
    const said = []; // each `tv/drawn` the page sent: its query
    await page.route("http://tv.test/**", async (route) => {
      const url = new URL(route.request().url());
      if (url.pathname.startsWith("/tv.json")) {
        const h = url.searchParams.get("h") || "";
        if (h === String(version)) {
          await new Promise((r) => setTimeout(r, 200));
          return route.fulfill({ status: 204, body: "" });
        }
        served++;
        const headers = { "X-State": String(version) };
        if (ack) headers["X-Ack"] = "1";
        return route.fulfill({ status: 200, contentType: "application/json", headers, body: JSON.stringify(current) });
      }
      if (url.pathname.startsWith("/tv/drawn")) {
        said.push(Object.fromEntries(url.searchParams.entries()));
        return route.fulfill({ status: 200, contentType: "text/plain", body: "ok" });
      }
      const file = path.join(WEB, decodeURIComponent(url.pathname === "/tv.html" && process.env.TV_PAGE === "legacy" ? "/legacy/tv.html" : url.pathname));
      if (fs.existsSync(file) && fs.statSync(file).isFile()) return route.fulfill({ path: file });
      return route.fulfill({ status: 404, body: "" });
    });
    const errors = [];
    page.on("pageerror", (e) => errors.push(String(e)));
    // (TV_PAGE=legacy: the page for old TVs' browsers, made from the same sources with Babel — served at tv.html, as
    // the app serves it to them)
    await page.goto("http://tv.test/tv.html?t=test");
    const show = async (s) => {
      current = s;
      version++;
      const want = served + 1;
      for (let i = 0; i < 50 && served < want; i++) await page.waitForTimeout(100);
      await page.waitForTimeout(400);
      return String(version);
    };
    const check = () =>
      page.evaluate(() => {
        const W = window.innerWidth, H = window.innerHeight, out = { off: [], ltr: [], n: 0 };
        const arabic = /[؀-ۿ]/;
        const shown = (e) => getComputedStyle(e).visibility !== "hidden";
        const texts = [...document.querySelectorAll("#areas *, #screen *")].filter((e) => [...e.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim()) && shown(e));
        out.n = texts.length;
        for (const e of texts) {
          const t = e.textContent.trim().slice(0, 30);
          const r = e.getBoundingClientRect();
          if (r.width && (r.left < -1 || r.top < -1 || r.right > W + 1 || r.bottom > H + 1)) out.off.push(t);
          if (arabic.test(e.textContent) && getComputedStyle(e).direction !== "rtl") out.ltr.push(t);
        }
        return out;
      });
    const report = (what, list) => { if (list.length) fails.push(`${W}×${H} ${what}: ${[...new Set(list)].join(" | ")}`); };
    const saidFor = (v) => said.filter((q) => q.h === v);
    // 1. lines up, the log on: drawn and said, with both times
    const v1 = await show(lines());
    const a = await check();
    if (shots) await page.screenshot({ path: path.join(shots, `tv-${W}.png`) });
    if (a.n < 2) fails.push(`${W}×${H}: the lines weren't drawn (${a.n} texts)`);
    report("off the screen", a.off);
    report("Arabic not right to left", a.ltr);
    const d1 = saidFor(v1);
    if (d1.length !== 1 || !/^\d+$/.test(d1[0].draw || "") || !/^\d+$/.test(d1[0].js || "") || d1[0].error) fails.push(`${W}×${H}: state ${v1} drawn, said back as ${JSON.stringify(d1)}: once, with its two times, expected`);
    // 2. a page up: drawn and said
    const v2 = await show(paged());
    const b = await check();
    report("(a page) Arabic not right to left", b.ltr);
    if (saidFor(v2).length !== 1) fails.push(`${W}×${H}: the page's state ${v2} said back ${saidFor(v2).length} times, once expected`);
    // 3. a fault while drawing a state: said, with the fault, before the page clears as ever
    await page.evaluate(() => { window.__forkKeep = AS.renderScreen; AS.renderScreen = () => { throw new Error("fork test: a drawing fault"); }; });
    const faulty = paged();
    faulty.screen.title_ar = "صفحة أخرى";
    const v3 = await show(faulty);
    await page.waitForTimeout(400);
    const d3 = saidFor(v3).filter((q) => q.error);
    if (d3.length < 1 || !String(d3[0].error).includes("a drawing fault")) fails.push(`${W}×${H}: the fault drawing state ${v3} not said (${JSON.stringify(saidFor(v3))})`);
    await page.evaluate(() => { AS.renderScreen = window.__forkKeep; });
    // (the page clears and asks again a second later: drawn then as ever)
    for (let i = 0; i < 30 && !saidFor(v3).some((q) => !q.error); i++) await page.waitForTimeout(100);
    if (!saidFor(v3).some((q) => !q.error)) fails.push(`${W}×${H}: after the fault, state ${v3} wasn't drawn again`);
    // 4. the log off: nothing said
    ack = false;
    const v4 = await show(lines());
    await page.waitForTimeout(300);
    if (saidFor(v4).length) fails.push(`${W}×${H}: with the log off, state ${v4} was said back anyway`);
    if (errors.length) fails.push(`${W}×${H} page errors: ${errors.join(" | ")}`);
    console.log(`${W}×${H}: ${a.n} texts drawn (off the screen ${a.off.length}, not RTL ${a.ltr.length}); said back: lines ${d1.length} (draw ${d1[0] && d1[0].draw} ms, js ${d1[0] && d1[0].js} ms), page ${saidFor(v2).length}, fault ${d3.length}, log off ${saidFor(v4).length}`);
    await page.close();
  }
  await browser.close();
  if (fails.length) {
    console.log("FAILED:\n  " + fails.join("\n  "));
    process.exit(1);
  }
  console.log("tv render: all passed");
}
main().catch((e) => { console.error(e); process.exit(2); });
