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
// And (phase 4) this copy's own overlays on an Xbox (`fork_hud`): a prompt in the scene drawn just right of the game's word
// (left of its button at the right edge), hidden where it would meet the subtitles' words; a vehicle's card just left of
// the game's, whole, its icons in, moved up above the subtitles' words it meets and left out with no room above; the bottom
// right's prompts as the buttons page draws its own, drawn beside a short subtitle (its words only where they are) and
// hidden under a long one's words; all at once with the buttons page up, none over another or the page; none with a page
// up; and what was drawn said back (`hud=` in `tv/drawn`).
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
    // 6. this copy's overlays on an Xbox (phase 4: fork/hud.rs, `fork_hud` in the state) — the prompts in the scene, a
    // vehicle's card, the bottom right's prompts when the buttons page shows none: each where it belongs beside the game's
    // own, right to left and on the screen; out of the way of the original's text (a prompt meeting a line hidden, the card
    // moved up above the line it meets, left out with no room above); none over another or the buttons page; none while a
    // page is up; and what was drawn said back (`hud=` in `tv/drawn`, the log on)
    const overlays = () =>
      page.evaluate(() => {
        const texty = (e) => [...e.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim());
        const seen = (e) => getComputedStyle(e).visibility !== "hidden" && e.getBoundingClientRect().width > 0;
        const box = (e) => { const r = e.getBoundingClientRect(); return { l: r.left, t: r.top, r: r.right, b: r.bottom }; };
        const of = (kind) => [...document.querySelectorAll(`[data-fork="${kind}"] *`)].filter(texty).map((e) => ({ text: e.textContent.trim(), shown: seen(e), box: box(e), rtl: getComputedStyle(e).direction === "rtl" }));
        const card = document.querySelector('[data-fork="vehicle"] > div');
        // (the original's words where they are drawn — each line's own box — and its pictures)
        const rects = (e) => { const r = document.createRange(); r.selectNodeContents(e); return [...r.getClientRects()].filter((q) => q.width && q.height).map((q) => ({ l: q.left, t: q.top, r: q.right, b: q.bottom })); };
        const theirs = [];
        for (const e of document.querySelectorAll("#areas *")) {
          if (e.closest("[data-fork]") || !seen(e)) continue;
          if (e.tagName === "IMG") theirs.push({ text: e.tagName, box: box(e) });
          else for (const n of e.childNodes) if (n.nodeType === 3 && n.textContent.trim()) for (const q of rects(n)) theirs.push({ text: n.textContent.trim().slice(0, 16), box: q });
        }
        // (the subtitles' words, all their lines: the line the speaker's name starts)
        const said = [...document.querySelectorAll("#areas *")].find((e) => texty(e) && !e.closest("[data-fork]") && e.textContent.trim().startsWith("المتحدث"));
        const sub = said ? rects(said).reduce((u, q) => (u ? { l: Math.min(u.l, q.l), t: Math.min(u.t, q.t), r: Math.max(u.r, q.r), b: Math.max(u.b, q.b) } : q), null) : null;
        return {
          layers: document.querySelectorAll("[data-fork]").length,
          scene: of("scene"), prompts: of("prompts"), vehicle: of("vehicle"), theirs, sub,
          card: card ? { box: box(card), shown: seen(card), rtl: getComputedStyle(card).direction === "rtl", imgs: card.querySelectorAll("img").length } : null,
        };
      });
    const meets = (a, b) => Math.min(a.r, b.r) - Math.max(a.l, b.l) > 1 && Math.min(a.b, b.b) - Math.max(a.t, b.t) > 1;
    const onScreen = (b) => b.l >= -1 && b.t >= -1 && b.r <= W + 1 && b.b <= H + 1;
    const hudOf = (v) => { const q = saidFor(v).find((x) => x.hud !== undefined); return q ? q.hud : null; };
    const hudded = (list, s = lines()) => { s.fork_hud = list; return s; };
    const scene = (ar, x, y, icon) => ({ fork_kind: "scene", id: "fork_scene", items: [{ en: "LOREM", ar, text_rect: { x, y, w: 0.04, h: 0.02 }, icon_rect: icon || { x: x - 0.025, y: y - 0.005, w: 0.02, h: 0.03 }, fg: "#ffffff" }] });
    const ROWS = [["LOREM", "لوريم", "IPSUM DOLOR", "إيبسوم دولور", true], ["SIT", "سيت", "AMET", "أميت", false], ["CONSECTETUR", "كونسيكتيتور", "2", "2", false], ["ADIPISCING", "أديبيسينغ", "4", "4", false], ["ELIT SED", "إليت سيد", "TEMPOR", "تيمبور", true]];
    const vehicle = (rect) => ({ fork_kind: "vehicle", id: "fork_vehicle", name: "LOREM IPSUM", rect, rows: ROWS.map(([en, ar, value_en, value_ar, icon]) => ({ en, ar, value_en, value_ar, icon: icon ? PNG : null })) });
    const CARD_TEXTS = 1 + 2 * ROWS.length, CARD_ICONS = ROWS.filter((r) => r[4]).length, pad = H * 0.012, gap = H * 0.008;
    const hudFails = (what, o, list) => { if (list.length) fails.push(`${W}×${H} (overlays: ${what}) ${list.join("; ")}: ${JSON.stringify(o)}`); };
    // (a) a prompt in the scene, clear of the lines: its Arabic just right of the game's word, level with it
    const va = await show(hudded([scene("لوريم", 0.45, 0.35)]));
    const oa = await overlays();
    await page.waitForTimeout(300);
    const sa = oa.scene[0];
    const line = oa.sub;
    hudFails("a prompt in the scene", oa, [
      !sa || !sa.shown ? "not drawn" : "",
      sa && (sa.box.l < 0.49 * W - 1 || sa.box.l > 0.49 * W + gap + 2) ? `not just right of the game's word (left ${sa.box.l.toFixed(1)}, the word's right ${(0.49 * W).toFixed(1)})` : "",
      sa && Math.abs((sa.box.t + sa.box.b) / 2 - 0.36 * H) > 2 ? "not level with the game's word" : "",
      sa && !sa.rtl ? "not right to left" : "",
      sa && !onScreen(sa.box) ? "off the screen" : "",
      sa && oa.theirs.some((t) => meets(sa.box, t.box)) ? "meeting a line" : "",
      hudOf(va) !== "scene:1/1" ? `said back as ${hudOf(va)}` : "",
      !line ? "(the subtitles' line not found)" : "",
    ].filter(Boolean));
    // (a2) where 2.0.3 paints its cover over the game's English as a line comes (no Arabic yet: the original's subtitles
    // reader took the prompt's words for a line, as in the kitchen): the prompt still drawn — it gives way to the line
    // once that's up (the server leaves it out then: fork/hud.rs), no moment with neither
    const cov = hudded([{ fork_kind: "scene", id: "fork_scene", items: [{ en: "LOREM", ar: "لوريم", text_rect: { x: 0.5742, y: 0.8368, w: 0.0723, h: 0.0174 }, icon_rect: { x: 0.507, y: 0.825, w: 0.06, h: 0.041 }, fg: "#ffffff" }] }]);
    cov.shown = {};
    // (the game's profile drawing its cover over the game's own words, as the user's does)
    cov.profile_opts = Object.assign({}, base.profile_opts, { more: Object.assign({}, (base.profile_opts || {}).more, { translation_cover: true }) });
    cov.covers = { subtitles: { game_box: [0.5668, 0.8042, 0.0871, 0.0576], text_box: [0.5742, 0.8368, 0.0727, 0.0181], line_h: 0.0181, seq: 0 } };
    const vcov = await show(cov);
    const ocov = await overlays();
    const bands = await page.evaluate(() => document.querySelectorAll("#areas .band").length);
    await page.waitForTimeout(300);
    hudFails("a prompt in the scene where 2.0.3 paints its cover", ocov, [
      !bands ? "(the cover not drawn)" : "",
      !ocov.scene[0] || !ocov.scene[0].shown ? "hidden" : "",
      hudOf(vcov) !== "scene:1/1" ? `said back as ${hudOf(vcov)}` : "",
    ].filter(Boolean));
    // (b) at the right edge: left of its button instead
    const vb = await show(hudded([scene("لوريم إيبسوم", 0.955, 0.35, { x: 0.93, y: 0.345, w: 0.02, h: 0.03 })]));
    const ob = await overlays();
    const sb = ob.scene[0];
    hudFails("a prompt in the scene at the right edge", ob, [
      !sb || !sb.shown ? "not drawn" : "",
      sb && sb.box.r > 0.93 * W - gap + 1 ? "not left of its button" : "",
      sb && !onScreen(sb.box) ? "off the screen" : "",
    ].filter(Boolean));
    // (c) a prompt whose Arabic would meet the subtitles' line: hidden (the game's own is there in English), said so
    let vc = "";
    if (line) {
      vc = await show(hudded([scene("لوريم", (line.l + line.r) / 2 / W - 0.05, (line.t + line.b) / 2 / H - 0.01)]));
      const oc = await overlays();
      await page.waitForTimeout(300);
      hudFails("a prompt in the scene over the subtitles' line", oc, [
        oc.scene.length !== 1 || oc.scene[0].shown ? "not hidden" : "",
        hudOf(vc) !== "scene:0/1" ? `said back as ${hudOf(vc)}` : "",
      ].filter(Boolean));
    }
    // (d) a vehicle's card, nothing under it: just left of the game's, level with it, whole, right to left, its icons in
    const rect = { x: 0.766, y: 0.3, w: 0.217, h: 0.3 };
    const noLines = lines();
    noLines.shown = {};
    const vd = await show(hudded([vehicle(rect)], noLines));
    const od = await overlays();
    await page.waitForTimeout(300);
    const cd = od.card;
    hudFails("a vehicle's card", od, [
      !cd || !cd.shown ? "not drawn" : "",
      cd && Math.abs(cd.box.r - (rect.x * W - pad)) > 2 ? `not just left of the game's (right ${cd.box.r.toFixed(1)}, the game's left ${(rect.x * W).toFixed(1)})` : "",
      cd && Math.abs(cd.box.t - rect.y * H) > 2 ? "not level with the game's" : "",
      cd && !cd.rtl ? "not right to left" : "",
      cd && !onScreen(cd.box) ? "off the screen" : "",
      cd && cd.imgs !== CARD_ICONS ? `${cd.imgs} icons of ${CARD_ICONS}` : "",
      od.vehicle.length !== CARD_TEXTS || od.vehicle.some((t) => !t.shown) ? `${od.vehicle.filter((t) => t.shown).length} of its ${CARD_TEXTS} words shown` : "",
      hudOf(vd) !== `vehicle:${CARD_TEXTS}/${CARD_TEXTS}` ? `said back as ${hudOf(vd)}` : "",
    ].filter(Boolean));
    // (e) the card over the subtitles' line, room above it: moved up above the line, whole and on the screen; (f) no room
    // above: left out, said so
    let ve = "", vf = "", oe = null;
    if (line) {
      const at = { x: ((line.l + line.r) / 2 + 0.1 * W + pad) / W, w: 0.217, h: 0.3 };
      const sub = lines();
      delete sub.shown.help;
      ve = await show(hudded([vehicle(Object.assign({ y: line.t / H - 0.2 }, at))], sub));
      oe = await overlays();
      const ce = oe.card;
      hudFails("a vehicle's card over the subtitles' line", oe, [
        !ce || !ce.shown ? "left out" : "",
        ce && ce.box.t > (line.t / H - 0.2) * H - 1 ? "not moved up" : "",
        ce && oe.theirs.some((t) => meets(ce.box, t.box)) ? "meeting a line" : "",
        ce && !onScreen(ce.box) ? "off the screen" : "",
      ].filter(Boolean));
      const sub2 = lines();
      delete sub2.shown.help;
      vf = await show(hudded([vehicle(Object.assign({ y: 0.02 }, at, { h: 1 }))], sub2));
      const of2 = await overlays();
      await page.waitForTimeout(300);
      hudFails("a vehicle's card over the line with no room above", of2, [
        of2.card && of2.card.shown ? "not left out" : "",
        hudOf(vf) !== `vehicle:0/${CARD_TEXTS}` ? `said back as ${hudOf(vf)}` : "",
      ].filter(Boolean));
    }
    // (g) the bottom right's prompts, the buttons page showing none: drawn as the buttons page draws its own — the Arabic
    // just left of the game's word; beside a short subtitle centred under it, drawn too (the line's words are where they
    // are, the rest of its area free); under a long one's words, hidden
    const tpl = base.fork_prompts_template, tb = tpl.buttons[0];
    const withPrompts = (segments) => {
      const s = lines();
      delete s.shown.help;
      if (segments) s.shown.subtitles.segments = segments;
      else delete s.shown.subtitles;
      return hudded([JSON.parse(JSON.stringify(tpl))], s);
    };
    const vg = await show(withPrompts(null));
    const og = await overlays();
    await page.waitForTimeout(300);
    const pg = og.prompts.find((t) => t.text === tb.ar);
    hudFails("the bottom right's prompts", og, [
      !pg || !pg.shown ? "not drawn" : "",
      pg && pg.box.r > tb.text_rect.x * W + 1 ? "not left of the game's word" : "",
      pg && !pg.rtl ? "not right to left" : "",
      pg && !onScreen(pg.box) ? "off the screen" : "",
      hudOf(vg) !== "prompts:1/1" ? `said back as ${hudOf(vg)}` : "",
    ].filter(Boolean));
    const vg2 = await show(withPrompts([["المتحدث: ", "name:#c89632"], ["نعم.", null]]));
    const og2 = await overlays();
    await page.waitForTimeout(300);
    const pg2 = og2.prompts.find((t) => t.text === tb.ar);
    hudFails("the bottom right's prompts beside a short subtitle", og2, [
      !og2.sub ? "(the subtitle not drawn)" : "",
      !pg2 || !pg2.shown ? "hidden" : "",
      pg2 && og2.theirs.some((t) => meets(pg2.box, t.box)) ? "meeting a line" : "",
      hudOf(vg2) !== "prompts:1/1" ? `said back as ${hudOf(vg2)}` : "",
    ].filter(Boolean));
    const vg3 = await show(withPrompts([["المتحدث: ", "name:#c89632"], [LONG, null]]));
    const og3 = await overlays();
    await page.waitForTimeout(300);
    const pg3 = og3.prompts.find((t) => t.text === tb.ar);
    const under = pg3 && og3.theirs.some((t) => meets(pg3.box, t.box));
    hudFails("the bottom right's prompts under a long subtitle's words", og3, [
      !pg3 ? "not drawn" : "",
      pg3 && pg3.shown && under ? "drawn over the words" : "",
      pg3 && !under && !pg3.shown ? "hidden, though clear of the words" : "",
      hudOf(vg3) !== `prompts:${pg3 && pg3.shown ? 1 : 0}/1` ? `said back as ${hudOf(vg3)}` : "",
    ].filter(Boolean));
    // (h) all at once, with the buttons page up (the server leaves out the prompts then: fork/hud.rs): none over another,
    // the buttons page or a line. (The prompt well clear of the card: at 0.45 its Arabic met the card by 2 px with the
    // CI's fonts, and was left out — as it should be, a test of no room, not this one)
    const all = hudded([scene("إيبسوم", 0.30, 0.35), vehicle(rect)]);
    all.buttons = Object.assign(JSON.parse(JSON.stringify(tpl)), { id: "lorem_buttons" });
    const vh = await show(all);
    const oh = await overlays();
    await page.waitForTimeout(300);
    const ours = oh.scene.concat(oh.vehicle).filter((t) => t.shown);
    const over = [];
    ours.forEach((a, i) => ours.slice(i + 1).forEach((b) => { if (meets(a.box, b.box)) over.push(`${a.text} / ${b.text}`); }));
    ours.forEach((a) => oh.theirs.forEach((b) => { if (meets(a.box, b.box)) over.push(`${a.text} / ${b.text}`); }));
    hudFails("all at once, the buttons page up", oh, [
      ours.length !== 1 + CARD_TEXTS ? `${ours.length} of ${1 + CARD_TEXTS} shown` : "",
      !oh.theirs.some((t) => t.text === tb.ar) ? "the buttons page not drawn" : "",
      over.length ? `over one another: ${over.join(", ")}` : "",
      hudOf(vh) !== `scene:1/1,vehicle:${CARD_TEXTS}/${CARD_TEXTS}` ? `said back as ${hudOf(vh)}` : "",
    ].filter(Boolean));
    if (shots) await page.screenshot({ path: path.join(shots, `tv-hud-${W}.png`) });
    // (i) a page up: none of them
    const pagedHud = hudded([scene("لوريم", 0.45, 0.35), vehicle(rect)], paged());
    const vi = await show(pagedHud);
    const oi = await overlays();
    await page.waitForTimeout(300);
    if (oi.layers || hudOf(vi) !== null) fails.push(`${W}×${H} (overlays: a page up) drawn anyway: ${oi.layers} layers, said back as ${hudOf(vi)}`);
    if (errors.length) fails.push(`${W}×${H} page errors: ${errors.join(" | ")}`);
    console.log(`${W}×${H}: ${a.n} texts drawn (off the screen ${a.off.length}, not RTL ${a.ltr.length}); said back: lines ${d1.length} (draw ${d1[0] && d1[0].draw} ms, js ${d1[0] && d1[0].js} ms), page ${saidFor(v2).length}, fault ${d3.length}, log off ${saidFor(v4).length}`);
    console.log(`${W}×${H}: the overlays — in the scene ${sa && sa.shown ? "drawn" : "not drawn"} at ${sa ? Math.round(sa.box.l) : "?"} px (the word's right ${Math.round(0.49 * W)}), at the right edge ${sb && sb.shown ? `left of its button (${Math.round(sb.box.r)} ≤ ${Math.round(0.93 * W - gap)})` : "not drawn"}, over the line ${hudOf(vc)}; the card ${cd && cd.shown ? `drawn (${od.vehicle.filter((t) => t.shown).length} words, ${cd.imgs} icons)` : "not drawn"}, over the line ${oe && oe.card && oe.card.shown ? `moved up to ${Math.round(oe.card.box.b)} px (the line at ${Math.round(line.t)})` : "left out"}, no room ${hudOf(vf)}; the bottom right's ${hudOf(vg)}, beside a short subtitle ${hudOf(vg2)}, under a long one's words ${hudOf(vg3)} (${under ? "under them" : "clear of them"}); all at once ${hudOf(vh)}, ${over.length} over one another; a page up ${oi.layers} layers`);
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
