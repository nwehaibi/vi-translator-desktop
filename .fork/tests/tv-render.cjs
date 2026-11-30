// This copy's test of the TV page (see FORK.md: "العرض على التلفاز"): core/web/tv.html drawn in Chromium, as the TV
// draws it, with states the app makes (its own defaults: `cargo run --example fork_tv_state`) and long Arabic in every
// part — the subtitles, a help line, the phone, this copy's prompts and vehicle card, a page — checked for:
//   text cut off by a box it overflows, or off the screen; Arabic not written right to left; this copy's overlays over
//   the subtitles or the phone; this copy's overlays still drawn once their state is gone, or over a page.
// At 1920 × 1080 and 1280 × 720. Nothing here comes from the user's sessions: the words are made up.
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
const f = (x, y, w, h) => [x / 1920, y / 1080, w / 1920, h / 1080];

function full() {
  const s = JSON.parse(JSON.stringify(base));
  delete s.fork_prompts_template;
  s.shown = {
    subtitles: { area: "subtitles", en: "x", segments: [["المتحدث: ", "name:#c89632"], [LONG, null]], en_segments: [["x", null]], line_h: 0.032, at: 1 },
    help: { area: "help", en: "x", segments: [["اضغط ", null], ["", "icon:" + PNG], [" " + LONG, null]], en_segments: [["x", null]], line_h: 0.026, at: 1 },
  };
  const screen = [696, 192, 462, 696];
  const piece = (y, h, ar, extra) => Object.assign({ rect: f(780, y, 300, h), uv: [0.18, (y - 192) / 696, 0.65, h / 696], box_uv: null, ar, name: null, bg: "#bcae9f", fg: "#57493b", label: false, end: false, edge: null, boxed: false, avatar: null, preview: null, badge: null, emoji: [] }, extra || {});
  s.phone = {
    screen: f(...screen), screen_bg: "#e0cebf", list: false, buttons: [], turn: 4.9, slant: 0.0, screen_own: f(743, 198, 358, 673),
    quad: [[800 / 1920, 187 / 1080], [1154 / 1920, 203 / 1080], [1056 / 1920, 889 / 1080], [694 / 1920, 841 / 1080]],
    photos: [], stickers: [],
    pieces: [
      Object.assign(piece(211, 18, "اسم جهة الاتصال"), { title: true, avatar: PNG }),
      piece(251, 121, LONG),
      piece(413, 46, "رسالة قصيرة"),
      piece(501, 41, LONG, { emoji: [PNG] }),
      piece(755, 72, LONG + " " + LONG, { end: true, bg: "#3a7bd5", fg: "#ffffff" }),
    ],
  };
  // (the prompts' layout as this copy makes it: the original's ScreenLayout, from the state tool)
  const tpl = base.fork_prompts_template;
  const button = (y, ar) => Object.assign(JSON.parse(JSON.stringify(tpl.buttons[0])), { ar, icon: PNG, icon_rect: { x: 1852 / 1920, y: y / 1080, w: 27 / 1920, h: 27 / 1080 }, text_rect: { x: 1740 / 1920, y: (y + 4) / 1080, w: 100 / 1920, h: 18 / 1080 } });
  s.fork_hud = [
    Object.assign(JSON.parse(JSON.stringify(tpl)), { buttons: [button(860, "نزع"), button(910, "استفزاز"), button(960, "التفاعل مع السكان المحليين في المنطقة المجاورة")] }),
    { fork_kind: "vehicle", id: "fork_vehicle", name: "LOREM IPSUM", rect: { x: 1545 / 2000, y: 809 / 1125, w: 369 / 2000, h: 209 / 1125 },
      rows: [ { en: "A", ar: "الوصول", value_en: "B", value_ar: "مستنسخ المفاتيح", icon: PNG }, { en: "C", ar: "الأمان", value_en: "D", value_ar: "إنذار", icon: PNG },
              { en: "E", ar: "التتبع", value_en: "F", value_ar: "نظام تتبع متطور جدًا عبر الأقمار الصناعية مع إنذار صوتي", icon: PNG } ] },
  ];
  return s;
}

async function main() {
  const browser = await chromium.launch();
  const fails = [];
  for (const [W, H] of [[1920, 1080], [1280, 720]]) {
    const page = await browser.newPage({ viewport: { width: W, height: H } });
    let current = full(), version = 1, served = 0;
    await page.route("http://tv.test/**", async (route) => {
      const url = new URL(route.request().url());
      if (url.pathname.startsWith("/tv.json")) {
        const h = url.searchParams.get("h") || "";
        if (h === String(version)) {
          await new Promise((r) => setTimeout(r, 200));
          return route.fulfill({ status: 204, body: "" });
        }
        served++;
        return route.fulfill({ status: 200, contentType: "application/json", headers: { "X-State": String(version) }, body: JSON.stringify(current) });
      }
      const page = url.pathname === "/tv.html" && process.env.TV_PAGE === "legacy" ? "/legacy/tv.html" : url.pathname;
      const file = path.join(WEB, decodeURIComponent(page));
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
      await page.waitForTimeout(300);
    };
    const check = () =>
      page.evaluate(() => {
        const W = window.innerWidth, H = window.innerHeight, out = { clipped: [], theirs: [], off: [], ltr: [], over: [], fork: 0 };
        const arabic = /[؀-ۿ]/;
        // (what's shown: an element left out — visibility hidden, its own or an ancestor's — is no text on the TV)
        const shown = (e) => getComputedStyle(e).visibility !== "hidden";
        const texts = [...document.querySelectorAll("#areas *, #screen *")].filter((e) => [...e.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim()) && shown(e));
        for (const e of texts) {
          const t = e.textContent.trim().slice(0, 30);
          // (cut by a box round it that hides what overflows)
          for (let a = e; a && a !== document.body; a = a.parentElement) {
            const cs = getComputedStyle(a);
            if (/(hidden|clip)/.test(cs.overflowX + cs.overflowY) && (a.scrollWidth > a.clientWidth + 1 || a.scrollHeight > a.clientHeight + 1)) {
              (e.closest("[data-fork]") ? out.clipped : out.theirs).push(t);
              break;
            }
          }
          const r = e.getBoundingClientRect();
          if (r.width && (r.left < -1 || r.top < -1 || r.right > W + 1 || r.bottom > H + 1)) out.off.push(t);
          if (arabic.test(e.textContent) && getComputedStyle(e).direction !== "rtl") out.ltr.push(t);
        }
        const forks = [...document.querySelectorAll("[data-fork] *")].filter((e) => [...e.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim()) && shown(e));
        out.forkTexts = forks.length;
        out.fork = document.querySelectorAll("[data-fork]").length;
        const others = texts.filter((e) => !e.closest("[data-fork]"));
        // (this copy's overlays against each other too: the card and a prompt's Arabic)
        const pairs = forks.map((a) => [a, others.concat(forks.filter((b) => b.closest("[data-fork]") !== a.closest("[data-fork]")))]);
        for (const [a, against] of pairs) {
          const ra = a.getBoundingClientRect();
          for (const b of against) {
            const rb = b.getBoundingClientRect();
            const x = Math.min(ra.right, rb.right) - Math.max(ra.left, rb.left), y = Math.min(ra.bottom, rb.bottom) - Math.max(ra.top, rb.top);
            if (x > 1 && y > 1) out.over.push(a.textContent.trim().slice(0, 20) + " ⟂ " + b.textContent.trim().slice(0, 20));
          }
        }
        return out;
      });
    // 1. everything up
    await show(full());
    const a = await check();
    if (shots) await page.screenshot({ path: path.join(shots, `tv-${W}.png`) });
    const report = (what, list) => { if (list.length) fails.push(`${W}×${H} ${what}: ${[...new Set(list)].join(" | ")}`); };
    report("cut off (this copy's)", a.clipped);
    if (a.theirs.length) console.log(`${W}×${H} note, the original's drawing cut off: ${[...new Set(a.theirs)].join(" | ")}`);
    report("off the screen", a.off);
    report("Arabic not right to left", a.ltr);
    report("this copy's overlays over other text", a.over);
    if (a.fork !== 2) fails.push(`${W}×${H}: ${a.fork} of this copy's overlays drawn, 2 expected`);
    // 2. their state gone: none left
    const gone = full();
    delete gone.fork_hud;
    await show(gone);
    const b = await check();
    if (b.fork !== 0) fails.push(`${W}×${H}: this copy's overlays still drawn with no state for them (${b.fork})`);
    // 3. a page up: none over it
    const paged = full();
    paged.screen = Object.assign(JSON.parse(JSON.stringify(base.fork_prompts_template)), { id: "lorem_page", title_en: "LOREM", title_ar: "صفحة", title: { x: 0.1, y: 0.1, w: 0.2, h: 0.04 }, title_color: "#ffffff" });
    await show(paged);
    const c = await check();
    if (c.fork !== 0) fails.push(`${W}×${H}: this copy's overlays drawn over a page (${c.fork})`);
    if (errors.length) fails.push(`${W}×${H} page errors: ${errors.join(" | ")}`);
    // 4. a layout of this copy's that can't be drawn: left out, the subtitles and the phone as ever
    const broken = full();
    broken.fork_hud = [{ id: "fork_prompts", buttons: [{ en: "X", ar: "س" }] }].concat(broken.fork_hud.slice(1));
    await show(broken);
    const d = await page.evaluate(() => ({ bands: document.querySelectorAll("#areas .band").length, forks: document.querySelectorAll("[data-fork]").length }));
    if (d.bands < 2 || d.forks !== 1) fails.push(`${W}×${H}: a broken overlay of this copy's took the rest with it (bands ${d.bands}, overlays ${d.forks})`);
    // 5. no line in the way: this copy's overlays all shown
    const quiet = full();
    quiet.shown = {};
    delete quiet.phone;
    quiet.fork_hud[0].buttons = quiet.fork_hud[0].buttons.slice(0, 2);
    await show(quiet);
    const e = await check();
    if (shots) await page.screenshot({ path: path.join(shots, `tv-${W}-quiet.png`) });
    report("(no lines) cut off", e.clipped);
    report("(no lines) overlapping", e.over);
    if (e.forkTexts < 8) fails.push(`${W}×${H}: with no line in the way, only ${e.forkTexts} of this copy's texts shown`);
    console.log(`${W}×${H}: drawn ${a.fork} overlays; cut off ${a.clipped.length}, off the screen ${a.off.length}, not RTL ${a.ltr.length}, overlapping ${a.over.length}; after: ${b.fork}, over a page: ${c.fork}; with no lines ${e.forkTexts} texts shown`);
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
