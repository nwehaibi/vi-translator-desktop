// This copy's recorder of the TV page during a replay (see FORK.md: "بطاقة الخريطة عبر الدورة الكاملة"): the app's own TV
// page, served by the app's own TV server in a replay run with `--tv <file>` (src-tauri/src/replay.rs), opened in
// Chromium as a TV opens it (1920 × 1080), and what it draws kept while the replay runs: each change of the text it
// shows, with when (Date.now(): this machine's clock, the replay's events' too), until the replay writes <file>.done.
// With a folder for pictures, the page (its background see-through, as over the game) a moment after each change.
// With `--payloads <file>`, what the app sent the page each time (each tv.json answer, one per line, with when it came:
// what the page was given, beside what it drew). What the page shows is the app's: nothing of it is made here.
//
//   NODE_PATH=$(npm root -g) node .fork/tests/tv-cycle.cjs <address file> <out.json> [<pictures folder>] [--max-s 900]
//     [--payloads <file>]
//
// out.json: {"url_port", "changes": [{"t", "text"}…], "shots": [{"t", "file"}…], "errors": [...]}. The page's key is
// never written out.
const fs = require("fs");
const path = require("path");
const { chromium } = require("playwright");

const args = process.argv.slice(2);
const flag = (name, def) => {
  const i = args.indexOf(name);
  if (i < 0) return def;
  const v = args[i + 1];
  args.splice(i, 2);
  return v;
};
const maxS = Number(flag("--max-s", "900"));
const payloadsFile = flag("--payloads", "");
const [addressFile, outFile, shotsDir] = args;
if (!addressFile || !outFile) {
  console.error("usage: node tv-cycle.cjs <address file> <out.json> [<pictures folder>] [--max-s 900]");
  process.exit(2);
}
const doneFile = addressFile + ".done";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

(async () => {
  // (the replay writes the address once its TV server is up)
  const t0 = Date.now();
  while (!fs.existsSync(addressFile)) {
    if (Date.now() - t0 > 600_000) throw new Error(`no address in ${addressFile} after 10 minutes`);
    await sleep(100);
  }
  await sleep(50);
  const url = fs.readFileSync(addressFile, "utf8").trim();
  if (shotsDir) fs.mkdirSync(shotsDir, { recursive: true });

  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1920, height: 1080 } });
  const errors = [];
  page.on("pageerror", (e) => errors.push({ t: Date.now(), error: String(e) }));
  // (each state the app sent: when it came, and what it was — the address, with its key, isn't kept)
  const payloads = [];
  if (payloadsFile) {
    page.on("response", async (r) => {
      if (new URL(r.url()).pathname !== "/tv.json" || r.status() !== 200) return;
      const t = Date.now();
      try {
        payloads.push(JSON.stringify({ t, body: JSON.parse(await r.text()) }));
      } catch (e) {
        payloads.push(JSON.stringify({ t, error: String(e) }));
      }
    });
  }
  // each frame the page paints, its text as shown (hidden parts aside); a change kept with when it was painted
  await page.addInitScript(() => {
    window.__changes = [];
    let last = null;
    const tick = () => {
      const text = document.body ? document.body.innerText : "";
      if (text !== last) {
        last = text;
        window.__changes.push({ t: Date.now(), text });
      }
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  });
  await page.goto(url);

  const changes = [];
  const shots = [];
  let pendingShot = 0;
  const pull = async () => {
    const got = await page.evaluate(() => window.__changes.splice(0));
    for (const c of got) changes.push(c);
    return got.length;
  };
  const end = Date.now() + maxS * 1000;
  while (!fs.existsSync(doneFile) && Date.now() < end) {
    if ((await pull()) > 0) pendingShot = Date.now() + 300;
    // (a picture once what it shows has been the same a moment: fonts and pictures in)
    if (shotsDir && pendingShot && Date.now() >= pendingShot) {
      pendingShot = 0;
      const t = Date.now();
      const file = path.join(shotsDir, `tv-${t}.png`);
      await page.screenshot({ path: file, omitBackground: true });
      shots.push({ t, file: path.basename(file) });
    }
    await sleep(100);
  }
  await pull();
  await browser.close();
  if (payloadsFile) fs.writeFileSync(payloadsFile, payloads.join("\n") + "\n");
  const port = (url.match(/:(\d+)\//) || [])[1] || "";
  fs.writeFileSync(outFile, JSON.stringify({ url_port: port, done: fs.existsSync(doneFile), changes, shots, errors }, null, 1));
  console.log(`tv-cycle: ${changes.length} changes, ${shots.length} pictures, ${errors.length} page errors → ${outFile}`);
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
