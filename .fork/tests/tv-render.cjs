// This copy's test of the TV page on 2.0.3, phase 1 (see FORK.md: "الانتقال إلى 2.0.3"): core/web/tv.html drawn in
// Chromium as a TV draws it, with the state the app makes (its own defaults: `cargo run --example fork_tv_state`) and
// long Arabic subtitles and a help line, then a page — checked for Arabic right to left, the original's text off the
// screen, and page errors; and this copy's measurement hooks in the page:
//   - while the PC's log is on (`X-Ack: 1` on the state), each state drawn is said back (`tv/drawn`, with the time from
//     its arrival to its paint and the drawing's own time);
//   - with the log off, nothing is said;
//   - a fault while drawing a state is said (`tv/drawn?…&error=`) before the page clears and asks again, as ever.
// And (phase 3) a phone held up over the subtitles' line: 2.0.3's own bubbles, and with this copy's part in its reading —
// the chat's header drawn whole (its name and picture, or its name alone), no bubble meeting the line or cut off; chats
// twice and three times as long as their column drawn whole, none left out, their latest message in, twice over in
// letters still clear; and each phone's fit said back with the state (`phone=` in `tv/drawn`, the log on).
// At 1920 × 1080 and 1280 × 720. Nothing here comes from the user's sessions: the words are made up. (This copy's own
// overlays — the prompts, the vehicle's card — come back with their phases, with their checks here.)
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

// (phase 3: a phone held up — its bubbles beside it, as 2.0.3 draws them — with the subtitles' line under it; `fork`: this
// copy's part in its reading, on an Xbox with the fixes on — the chat's header, the bubbles clear of the line and whole;
// `times`: the messages that many times over, a chat longer than its column; `picture`: the header's, or its name alone)
const MSGS = [
  ["msg", "مرحبا، هل أنت قادم الليلة؟"],
  ["me", "نعم، سأكون هناك بعد قليل"],
  ["msg", LONG],
  ["me", "حسنا"],
  ["msg", "لا تتأخر هذه المرة من فضلك، الجميع ينتظرونك منذ وقت طويل"],
];
function phoned(fork, times, picture = PNG) {
  const s = lines();
  delete s.help;
  const items = [];
  for (let i = 0; i < (times || 1); i++) for (const [k, text] of MSGS) items.push({ k, from: "", color: "", en: "x", text, failed: false, emojis: [], y: 0, x: 0 });
  const read = { title: "", items, tilt: 0, box: [0.36, 0.18, 0.24, 0.65] };
  if (fork) read.fork = { header: { name: "مايا", picture } };
  s.phone = { screen: [0.36, 0.12, 0.24, 0.76], screen_bg: "#e6e6eb", read, wait: false };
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
    // 5. a phone held up over the subtitles' line (phase 3). The phone's column: its bubbles and this copy's header tag; each
    // drawn one in the column, none meeting the line, the header's picture in it — or, without `fork`, 2.0.3's own: no tag
    const phone = () =>
      page.evaluate(() => {
        const list = [...document.querySelectorAll("#areas div")].find((d) => d.style.flexDirection === "column" && d.style.overflow === "hidden" && d.style.pointerEvents === "none");
        if (!list) return null;
        const L = list.getBoundingClientRect();
        const kids = [...list.children].filter((k) => k.style.display !== "none");
        const meets = (a, b) => Math.min(a.right, b.right) - Math.max(a.left, b.left) > 1 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 1;
        const line = [...document.querySelectorAll("#areas .band *")].filter((e) => [...e.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim())).map((e) => e.getBoundingClientRect());
        const tag = [...list.children].find((k) => k.style.borderRadius === "1.2em");
        return {
          drawn: kids.length,
          left: list.children.length - kids.length,
          cut: kids.filter((k) => { const r = k.getBoundingClientRect(); return r.top < L.top - 1 || r.bottom > L.bottom + 1; }).length,
          meet: kids.filter((k) => line.some((b) => meets(k.getBoundingClientRect(), b))).length,
          tag: !!tag,
          tagIn: !!tag && tag.getBoundingClientRect().top >= L.top - 1,
          tagName: tag ? tag.textContent.trim() : "",
          tagImg: !!tag && !!tag.querySelector("img"),
          last: kids.length ? kids[kids.length - 1].textContent.trim().slice(0, 12) : "",
          fs: parseFloat(list.style.fontSize),
          box: [L.left, L.top, L.width, L.height].map(Math.round),
          offScreen: L.left < -1 || L.right > innerWidth + 1 || L.top < -1,
        };
      });
    // (the log on again: each phone drawn said back with how its bubbles were fitted — `phone=fs,first,clear,tall,wide`)
    ack = true;
    const first = 0.058 * 0.24 * W, clear = Math.min(first, Math.max(first * Math.pow(0.94, 3), 0.0115 * W));
    const fitOf = (v) => {
      const q = saidFor(v).find((x) => x.phone);
      return q ? q.phone.split(",").map(Number) : null;
    };
    const v5 = await show(phoned(false));
    const p0 = await phone();
    if (!p0 || !p0.drawn) fails.push(`${W}×${H}: the phone's bubbles weren't drawn (${JSON.stringify(p0)})`);
    else if (p0.tag) fails.push(`${W}×${H}: without this copy's part, a header tag was drawn`);
    await page.waitForTimeout(300);
    if (fitOf(v5)) fails.push(`${W}×${H}: 2.0.3's own bubbles said back as fitted by this copy (${JSON.stringify(saidFor(v5))})`);
    const v6 = await show(phoned(true));
    const p1 = await phone();
    const c1 = await check();
    if (!p1 || !p1.tag || !p1.tagIn || !p1.tagImg || !p1.tagName.includes("مايا")) fails.push(`${W}×${H}: the chat's header not drawn whole in the column, its name and picture (${JSON.stringify(p1)})`);
    if (p1 && (p1.cut || p1.meet || p1.left)) fails.push(`${W}×${H}: the phone's bubbles cut off (${p1.cut}), meeting the subtitles' line (${p1.meet}) or left out (${p1.left})`);
    report("(the phone) off the screen", c1.off);
    report("(the phone) Arabic not right to left", c1.ltr);
    await page.waitForTimeout(300);
    const f6 = fitOf(v6);
    if (!f6 || f6.length !== 5 || Math.abs(f6[0] - p1.fs) > 0.06 || f6[0] < clear - 0.05) fails.push(`${W}×${H}: a short chat's fit said back as ${JSON.stringify(f6)}, at ${p1 && p1.fs} px (clear ${clear.toFixed(1)})`);
    // (the chat's name alone, no picture found: the tag with the name)
    await show(phoned(true, 1, null));
    const p1b = await phone();
    if (!p1b || !p1b.tag || !p1b.tagIn || p1b.tagImg || !p1b.tagName.includes("مايا") || p1b.cut || p1b.left) fails.push(`${W}×${H}: the chat's name alone not drawn whole in the column (${JSON.stringify(p1b)})`);
    // (chats longer than the column — twice and three times its messages: none left out or cut across, the latest in, none
    // meeting the line or off the screen; twice over, the letters no smaller than clear — the column taller and wider)
    const longs = [];
    for (const times of [2, 3]) {
      const v = await show(phoned(true, times));
      const p = await phone();
      await page.waitForTimeout(300);
      const f = fitOf(v);
      longs.push({ times, p, f });
      if (!p || p.left || p.cut || p.meet || p.offScreen || p.drawn !== MSGS.length * times + 1 || p.last !== MSGS[MSGS.length - 1][1].slice(0, 12)) fails.push(`${W}×${H}: a chat ${times} times over not drawn whole (${JSON.stringify(p)})`);
      if (!f || Math.abs(f[0] - p.fs) > 0.06) fails.push(`${W}×${H}: a chat ${times} times over said back as ${JSON.stringify(f)}`);
      if (times === 2 && p && p.fs < clear - 0.05) fails.push(`${W}×${H}: a chat twice over in letters smaller than clear (${p.fs} px, ${clear.toFixed(1)}): ${JSON.stringify(f)}`);
    }
    const p2 = longs[1].p;
    if (shots) await page.screenshot({ path: path.join(shots, `tv-phone-${W}.png`) });
    if (errors.length) fails.push(`${W}×${H} page errors: ${errors.join(" | ")}`);
    console.log(`${W}×${H}: ${a.n} texts drawn (off the screen ${a.off.length}, not RTL ${a.ltr.length}); said back: lines ${d1.length} (draw ${d1[0] && d1[0].draw} ms, js ${d1[0] && d1[0].js} ms), page ${saidFor(v2).length}, fault ${d3.length}, log off ${saidFor(v4).length}`);
    console.log(`${W}×${H}: the phone — 2.0.3's own ${p0 && p0.drawn} bubbles; with this copy's part ${p1 && p1.drawn} (header ${p1 && p1.tag}, its name alone ${p1b && p1b.tag && !p1b.tagImg}, cut ${p1 && p1.cut}, meeting the line ${p1 && p1.meet}) at ${p1 && p1.fs.toFixed(1)} px of ${first.toFixed(1)}, clear ${clear.toFixed(1)}; long chats ${longs.map((l) => `×${l.times}: ${l.p && l.p.drawn} drawn, ${l.p && l.p.left} left out, at ${l.p && l.p.fs.toFixed(1)} px, the column ${l.f ? l.f[3].toFixed(2) : "?"} as tall and ${l.f ? l.f[4].toFixed(2) : "?"} as wide`).join("; ")}`);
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
