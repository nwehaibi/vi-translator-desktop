// fork: the Xbox copy's layer over the game's pages script (see FORK.md: "Game pages on Xbox"). The app adds it
// after the game's own script — the one it carries, or a signed download once its signature is checked — and only
// while the picture comes from an Xbox (the Xbox window, or the app's own Xbox player) with its switch on
// (fork-settings.json: xbox_pages). The script's pages, words and look stay its own; on an Xbox picture:
// - the Back / Exit button is told by Xbox's Ⓑ as well as PlayStation's ◎;
// - the picture's levels are Xbox's: its whites dimmer (the stream's ~205 where the game's are 255), the menus'
//   dark see-through bars lighter, its pink paler. The script's own pixel rules are kept, each threshold moved to
//   Xbox's levels while its pages are looked at and read;
// - the buttons are Xbox's, never PlayStation's: their pictures cut from the screen as the game draws them (the map's
//   own column: Xbox's icons carried here, cut clean from the console's pictures), a button written out by its Xbox
//   name (Ⓐ Ⓑ Ⓧ Ⓨ, LB RB LT RT, LS RS, View, Menu);
// - a selected tab read as another word is named by the tabs either side, or the map by its buttons;
// - a mission's title on the map's box the script takes for a place's name (its first word a verb the script's list
//   hasn't: "WORK FOR KENTON") is translated, as the script's other missions' are.
// Whatever of the script it doesn't find (a later version with other names) it leaves as the script has it.
(function () {
  "use strict";
  // ---- Xbox's Ⓑ: the Back / Exit button bottom right (cut from the game at 1080p)
  pages.image("xbox_b", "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");
  if (typeof backIcon === "function" && typeof pxRect === "function") {
    const dev = backIcon;
    backIcon = function (f) {
      // (the script's ◎ by its picture, a match with its score. Since its pages-version 41 the script also takes any
      // controller's round button there by its shape, a box without a score: on an Xbox the Ⓧ of a "PUT DOWN Ⓧ" as
      // much as the Ⓑ, so that one is left to the Ⓑ's own check below, which tells them apart)
      const ps = dev(f);
      if (ps && typeof ps.score === "number") return ps;
      const s = f.h / 1080, zone = pxRect(f, { x: 0.952, y: 0.93, w: 0.04, h: 0.06 });
      const b = f.find(zone, "xbox_b", { scales: [s * 0.95, s, s * 1.05], step: 1, min: 0.75 });
      // (a Ⓑ only a little like it has to be more like Ⓑ than like Ⓧ or Ⓐ, the console's own icons below: the round Ⓧ
      // of a "PUT DOWN Ⓧ" there is as like it as 0.67 to 0.80, the game's Ⓑ 0.90 to 1. Measured on the player's
      // frames: the Ⓑ 0.15 to 0.25 more like Ⓑ than like the others, that Ⓧ 0.09 to 0.17 less)
      if (!b || b.score >= 0.9) return b;
      const like = (name) => {
        const r = f.find(zone, name, { scales: [s * 0.475, s * 0.5, s * 0.525], step: 1 });
        return r ? r.score : 0;
      };
      return b.score >= Math.max(like("xbox_x"), like("xbox_a")) + 0.05 ? b : null;
    };
  }

  // ---- Xbox's levels: a pixel rule's thresholds moved to them while a page is looked at and read
  // (whites: the stream's are ~205, so a white is 190 and up; a colour as much dimmer, so a colourful one is one
  // four fifths as colourful; the menus' dark bars: up to 50 lighter; the menu's pink — the selected tab, a
  // mission's line — told by its hue, as Xbox's is paler and lighter: pinker than it is green by 35, bluer than
  // green by 20, and not dark; a white letter's edges over the bluish bar are none of it)
  const FULL = { white: 190, colour: 0.8, dark: 50, pink: true };
  // (the weapon wheel and the notices: their whites and colours only — their dark parts are as dark as
  // PlayStation's)
  const WHITES = { white: 190, colour: 0.8, dark: 0, pink: true };
  // (the map's info box — the place under the cursor — found as the script finds it, by its dark rows, at levels of
  // its own, measured on the player's stream: its dark rows up to 120, not the menus' 150, as its see-through part
  // over light water is up to 110 and a night town beside it is ~120; and its bluish rule's red under its blue by up
  // to 40, its see-through part's ~30, where the map's fog is by 42 to 44: lighter, the town ran on into the box,
  // and its left edge was lost; with the fog in, the fog's ragged edge took the four places the script tries. Its
  // colour checked as Xbox's box, below)
  const BOX = { white: 190, colour: 0.8, dark: 20, rb: 16, pink: true, box: true };
  let profile = null;
  const moved = (json, p) => {
    let o;
    try { o = JSON.parse(json); } catch (e) { return json; }
    if (!o || typeof o !== "object" || Array.isArray(o)) return json;
    let changed = false;
    for (const k of ["bright", "low"]) {
      const v = o[k];
      if (Array.isArray(v) && v.length === 2 && v[0] >= 150 && v[0] > p.white) { o[k] = [p.white, v[1]]; changed = true; }
    }
    const sp = o.spread;
    if (p.colour && Array.isArray(sp) && sp.length === 2 && sp[0] >= 30 && sp[1] >= 200) { o.spread = [Math.round(sp[0] * p.colour), sp[1]]; changed = true; }
    const b = o.bright;
    if (p.dark && Array.isArray(b) && b.length === 2 && b[0] === 0 && b[1] <= 110) {
      o.bright = [0, b[1] + p.dark];
      if (p.rb && Array.isArray(o.rb) && o.rb.length === 2 && o.rb[0] < 0) o.rb = [o.rb[0] - p.rb, o.rb[1]];
      changed = true;
    }
    const n = o.near;
    if (p.pink && Array.isArray(n) && n.length === 3 && n[0] - n[1] >= 60 && n[2] - n[1] >= 20) {
      delete o.near;
      delete o.tol;
      Object.assign(o, { rg: [35, 255], gb: [-255, -20], bright: [150, 255] });
      changed = true;
    }
    return changed ? JSON.stringify(o) : json;
  };
  for (const name of ["__pixels", "__runs", "__blobs", "__profile", "__median", "__run", "__mean"]) {
    const dev = globalThis[name];
    if (typeof dev === "function") globalThis[name] = (r, o) => dev(r, profile ? moved(o, profile) : o);
  }
  // (the one fixed colour the menu's script checks: the map's info box, its solid left part [21, 20, 34] — a narrow
  // column's median, measured every row, every other one down. Xbox's box is lighter: ~[45, 46, 61] on the player's
  // stream, day or night, at 720p to 1440p, [64–67, 64–67, 89] in the console's own pictures — its red and green
  // alike, its blue 15 to 25 above them. Told so, and solid: nearly all its column that colour, as the box's left part
  // hides what is behind it. Then answered as the script's own colour, so its check, and all the rest of how it finds
  // the box, stays the script's; and not the box otherwise, whatever the script's own check would say: the night
  // map's fog, [10, 10, 33], solid too, is in it, and the fog's edge blends into the box's colour in places, a column
  // of it never solid (60 to 82 in a hundred, the box's 96 to 100). Each measured on the player's frames.)
  const devMedian = globalThis.__median, devPixels = globalThis.__pixels;
  if (typeof devMedian === "function" && typeof devPixels === "function") {
    globalThis.__median = (r, o) => {
      const got = devMedian(r, o);
      if (!profile || !profile.box || o !== '{"step_x":1,"step_y":2}') return got;
      let c;
      try { c = JSON.parse(got); } catch (e) { return got; }
      if (!c) return got;
      const colour = c.r >= 30 && c.r <= 90 && Math.abs(c.r - c.g) <= 5 && c.b - c.r >= 8 && c.b - c.r <= 30 && c.b <= 120;
      let solid = false;
      if (colour) {
        try {
          const all = JSON.parse(devPixels(r, '{"step":2}')).count;
          const near = JSON.parse(devPixels(r, JSON.stringify({ step: 2, near: [c.r, c.g, c.b], tol: 8 }))).count;
          solid = all > 0 && near >= all * 0.9;
        } catch (e) { solid = false; }
      }
      return colour && solid ? JSON.stringify({ r: 21, g: 20, b: 34 }) : "null";
    };
  }
  const under = (p, fn) => function () {
    const was = profile;
    profile = p;
    try { return fn.apply(this, arguments); } finally { profile = was; }
  };
  const page = (id) => (typeof __pages !== "undefined" && __pages.get(id)) || null;
  for (const [id, p] of [["gta6_pause", FULL], ["gta6_wheel", WHITES], ["gta6_controller", WHITES]]) {
    const pg = page(id);
    if (pg) for (const m of ["present", "read", "reread", "same"]) if (typeof pg[m] === "function") pg[m] = under(p, pg[m]);
  }
  if (typeof infoBox === "function") infoBox = under(BOX, infoBox);
  // (the selected tab's pill, white at the menu's top, told from a patch of sky: at Xbox's levels — a white 190 and up
  // — the bright sky between a tree's branches over the game, with a vehicle's card's BACK Ⓑ, made a page of tabs out
  // of the game, read for nothing every frame. The pill a closed shape, nothing white just over or under it, its name
  // in dark letters inside; measured: the settings' pill nothing white over or under it, a third of its middle dark;
  // the sky's white over and under it — 80 to 100 in a hundred — and nothing dark inside)
  if (typeof pillTab === "function" && typeof P_WHITE === "object") {
    const dev = pillTab;
    pillTab = function (f) {
      const p = dev(f);
      if (!p || !profile || !profile.white) return p;
      const share = (r, rule) => {
        const all = f.pixels(r, { step: 1 }).count;
        return all ? f.pixels(r, Object.assign({ step: 1 }, rule)).count / all : 1;
      };
      if (p.y < 4) return null;
      if (share({ x: p.x, y: p.y - 4, w: p.w, h: 3 }, P_WHITE) >= 0.3 || share({ x: p.x, y: p.y + p.h + 1, w: p.w, h: 3 }, P_WHITE) >= 0.3) return null;
      // (the letters' dark, as it is at any level: [0, 119] isn't one the levels move)
      const inside = { x: p.x + 4, y: p.y + Math.floor(p.h / 4), w: Math.max(1, p.w - 8), h: Math.max(1, Math.floor(p.h / 2)) };
      return share(inside, { bright: [0, 119] }) >= 0.05 ? p : null;
    };
  }

  // ---- the selected tab read as another word (Xbox's dimmer picture: the map's "MAP" read "HAP", the translator's
  // «هاب» shown for it, and the map read as an ordinary page — its places, its distances and the mission's card each a
  // box of its own): named as the script names a selected tab it couldn't read, by the tabs either side (byNeighbours,
  // the script's own); the hub's tab still unnamed, the map when its column of buttons is there (mapPieces, as the
  // script names the map whose tab is hidden under Remote Play's notice). A tab read right, or one of the row's
  // names, stays as read: the page's own tab changes at once.
  const nameSelected = (labels, names, f) => {
    if (!Array.isArray(labels) || !Array.isArray(names) || typeof byNeighbours !== "function" || typeof TAB_ROWS === "undefined") return labels;
    const i = labels.findIndex((l) => l && l.selected);
    if (i < 0 || names.includes(labels[i].en)) return labels;
    const order = labels.map((_, j) => j).sort((a, b) => ((labels[a].rect || {}).x || 0) - ((labels[b].rect || {}).x || 0));
    const at = order.indexOf(i);
    let en = byNeighbours(order.map((j) => (j === i ? null : labels[j].en)), at, TAB_ROWS);
    if (!en && f && typeof TAB_NAMES !== "undefined" && names === TAB_NAMES && typeof mapPieces === "function") {
      try {
        if ((mapPieces(f) || []).length >= 2) en = "MAP";
      } catch (e) {}
    }
    if (en && names.includes(en)) Object.assign(labels[i], { en, ar: typeof ownWord === "function" ? ownWord(en) || labels[i].ar : labels[i].ar });
    return labels;
  };
  globalThis.__fork_name_selected = nameSelected; // (for this copy's tests)
  // (this copy's fixes over the layer: on unless turned off for comparing, fork-settings.json's xbox_fixes_off)
  const fixes = typeof __fork_fixes === "undefined" || __fork_fixes !== false;
  // (the map's index found by its pixels has its title read to make sure, by the reader of the pages — PaddleOCR:
  // about a second on a slower computer, again every two seconds while a look-alike stays, dark leaves with the sky
  // between them. With the help box all there at the top left — black where the index has its column of filters
  // (fork/help_fix.rs) — it isn't the index: its title isn't read, and the help box's translation doesn't wait for it)
  if (fixes && typeof pauseWords === "function" && typeof __fork_help_box === "function") {
    const dev = pauseWords;
    pauseWords = function (f, k, page) {
      if (k && k.kind === "mapindex" && __fork_help_box()) return false;
      return dev.apply(this, arguments);
    };
  }
  // (Xbox's bumpers either side of a row of tabs, "LB" and "RB", and its triggers, "LT" and "RT": a PlayStation's L1
  // and R1 are pictures there, Xbox's are their letters, read as two more tabs — and drawn so on the TV. No tab of
  // the game's is named so)
  const notBumpers = (tabs) => (Array.isArray(tabs) ? tabs.filter((t) => !(t && typeof t.en === "string" && ["LB", "RB", "LT", "RT"].includes(t.en.trim().toUpperCase()))) : tabs);
  globalThis.__fork_not_bumpers = notBumpers; // (for this copy's tests)
  if (fixes && typeof readTabs === "function") {
    const dev = readTabs;
    readTabs = function (f, area, tabBox, selected, names) {
      return nameSelected(notBumpers(dev.apply(this, arguments)), names, f);
    };
  }

  // ---- the map's buttons with Xbox's own icons, by each button's name, as the script gives a PlayStation the app's
  // carried ones: cut clean from the console's own 4K pictures (the settings' controller page: X, A, the left stick
  // pressed; the menu's first page: B; the right stick pressed, the left one's shape with the right one's letter, as the
  // game draws the two), never a square cut from the map behind them (the word's letters, the map's roads). A button the
  // game greys out is darkened to its word's grey by the TV page, as the script's own icons are.
  const XBOX_ICONS = {
    LS_PRESS: "data:image/png;base64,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",
    RS_PRESS: "data:image/png;base64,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",
    X: "data:image/png;base64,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",
    A: "data:image/png;base64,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",
    B: "data:image/png;base64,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",
  };
  // (Ⓧ and Ⓐ, the console's own, for telling the Back button's Ⓑ from them, above: at 2160p, half their size at 1080p)
  for (const [name, key] of [["xbox_x", "X"], ["xbox_a", "A"]]) {
    const u = XBOX_ICONS[key];
    if (typeof u === "string" && u.indexOf(",") > 0) pages.image(name, u.slice(u.indexOf(",") + 1));
  }
  const MAP_XBOX = { RECENTER: "LS_PRESS", "2D VIEW": "RS_PRESS", "3D VIEW": "RS_PRESS", "ADD MARKER": "X", "REMOVE MARKER": "X", "SET DESTINATION": "A", EXIT: "B", "CLOSE MENU": "B" };
  const mapIcons = (out) => {
    if (!Array.isArray(out)) return out;
    for (const b of out) {
      const icon = b && b.icon_rect && XBOX_ICONS[MAP_XBOX[b.en]];
      if (icon) b.icon = icon;
    }
    return out;
  };
  globalThis.__fork_map_icons = mapIcons; // (for this copy's tests)
  if (fixes && typeof mapPieces === "function") {
    const dev = mapPieces;
    mapPieces = function () {
      return mapIcons(dev.apply(this, arguments));
    };
  }

  // ---- a task's title the script takes for a place's name: the map's box keeps a place's or vehicle's name in English
  // and has a mission's translated, telling them by the title's first word — a verb (the script's TASK_VERBS). "WORK
  // FOR KENTON" (the player's frames: the map's card of the mission) starts with one the script hasn't, and stayed in
  // English. Its title the app's to translate, as the script's other tasks' are; a name ("LEROY'S", "LA MEDUSA"), a
  // name with "&" after its first word, and a title the script translates already: as the script has them
  const MORE_TASK_VERBS = /^(work)\b(?!\s*[&\-–])/i;
  const taskTitle = (out) => {
    if (out && out.title_fixed && MORE_TASK_VERBS.test(String(out.title_en || "").trim())) {
      out.title_fixed = false;
      out.title_ar = "";
    }
    return out;
  };
  globalThis.__fork_task_title = taskTitle; // (for this copy's tests)
  if (fixes && typeof infoCard === "function") {
    const dev = infoCard;
    infoCard = function () {
      return taskTitle(dev.apply(this, arguments));
    };
  }

  // ---- the buttons at the bottom right as Xbox draws them, found in Rust (fork/xbox_icons.rs): the script looks for
  // PlayStation's pictures there, and its column search's shapes run into a light wall. The right edge's column
  // ("SCRUB ⓇⓉ" over "BACK Ⓑ", the shower's; "DEPOSIT ($788) Ⓐ", the bank's) and the bottom row: each prompt its
  // icons — a held button's ring, two bumpers "LB RB" as one — and the words left of them, as many letters as Rust
  // counted. The page's key is theirs (where each is, where its words start); its read the script's own way: the
  // words read by OCR in one go, each given to its prompt, the script's word for a button it knows and the app's
  // translation for the rest, a word it doesn't know kept when it is the game's capitals (an Xbox icon is beside it).
  // A count or an amount after the words, "(0/3)", "($788)", goes with them. None found: the script's page, as it is.
  const xboxPrompts = (f) => {
    const got = [];
    if (typeof __fork_xbox_prompts !== "function" || typeof pxRect !== "function") return got;
    for (const z of [{ x: 0.88, y: 0.45, w: 0.115, h: 0.545 }, { x: 0.45, y: 0.9, w: 0.45, h: 0.095 }]) {
      let ps = [];
      try { ps = JSON.parse(__fork_xbox_prompts(JSON.stringify(pxRect(f, z)), '{"side":"left"}')) || []; } catch (e) { ps = []; }
      for (const p of ps) {
        if (!p.words || p.letters < 2) continue;
        const cx = p.x + p.w / 2, cy = p.y + p.h / 2;
        if (!got.some((o) => cx >= o.x && cx <= o.x + o.w && cy >= o.y && cy <= o.y + o.h)) got.push(p);
      }
    }
    return faded(f, got);
  };
  // (a prompt the icons' search misses for a frame or two — the shower's "MOVE HANDS Ⓛ" pulses: its letters dark, then
  // white, then its icon faded — kept, as the app keeps the whole page a frame its icons blur in: else its row went for
  // the next read, 0.8 s on the TV. Kept while its words are still there: their dark outlines column by column, in six
  // parts along them and in how much they change from column to column, within two fifths of what they were when it was
  // last found (whichever of its looks that was: the app's reader skips frames while it's busy, and the dark letters have
  // more of them); its words gone, or the wall they were on alone, dark or light, don't count. A second and a half at
  // most, and while another prompt is still found. In order of place, the page's key the same while one is kept)
  let XBOX_FOUND = [];
  const inkOf = (f, w) => {
    const c = f.profile(w, { axis: "cols", step: 1, bright: [0, 70] }) || [];
    const parts = [0, 1, 2, 3, 4, 5].map((i) => c.slice(Math.floor((c.length * i) / 6), Math.floor((c.length * (i + 1)) / 6)).reduce((s, n) => s + n, 0));
    let change = 0;
    for (let i = 1; i < c.length; i++) change += Math.abs(c[i] - c[i - 1]);
    return parts.concat(change);
  };
  const near = (a, b) => Math.abs(a - b) <= Math.max(Math.max(a, b) * 0.4, 6);
  const faded = (f, got) => {
    const now = Date.now();
    const at = (p) => got.some((o) => Math.abs(o.x + o.w / 2 - (p.x + p.w / 2)) <= Math.max(o.w, p.w) / 2 && Math.abs(o.y + o.h / 2 - (p.y + p.h / 2)) <= Math.max(o.h, p.h) / 2);
    const held = got.length ? XBOX_FOUND.filter((k) => !at(k.p) && now - k.at <= 1500 && k.ink[6] >= 24 && inkOf(f, k.p.words).every((n, i) => near(n, k.ink[i]))) : [];
    XBOX_FOUND = got.map((p) => ({ p, ink: inkOf(f, p.words), at: now })).concat(held);
    const step = Math.max(f.w * 0.01, 4);
    return got.concat(held.map((k) => k.p)).sort((u, v) => Math.round((u.y + u.h / 2) / step) - Math.round((v.y + v.h / 2) / step) || u.x - v.x);
  };
  // (by each prompt's middle — a held button's ring and the button alone share it — and where its words start)
  const xboxKey = (f, ps) => {
    const step = Math.max(f.w * 0.01, 4), wide = Math.max(f.w * 0.015, 6);
    return "xbox " + ps.map((p) => Math.round((p.x + p.w / 2) / step) + "/" + Math.round((p.y + p.h / 2) / step) + "/" + Math.round(p.words.x / wide)).join(" ");
  };
  const COUNT = /\s*\(\s*(\d+?)\s*[\/|1Il]\s*(\d+)\s*\)?\s*$/;
  const MONEY = /\s*\(\s*[$S]\s*([\d,.]+)\s*\)?\s*$/;
  // (a prompt's words, read one prompt at a time: first its letters alone — Rust tells them from the wall by their
  // outlines and draws them white on black; the shower's white letters on white tiles read as noise in a plain crop —
  // then, when that gave no word the script knows nor as many letters as Rust counted, the crop itself up to its
  // icons, plain and brightened. Of the reads: a word the script knows, else the one nearest Rust's count)
  const readWords = (f, p) => {
    const m = Math.round(f.h * 0.006), w = p.words;
    const x0 = Math.max(w.x - m, 0), x1 = Math.min(w.x + w.w + m, p.x - 1);
    const area = { x: x0, y: Math.max(w.y - m, 0), w: Math.max(x1 - x0, 1), h: w.h + 2 * m };
    const parse = (text) => {
      text = String(text || "").replace(/\s+/g, " ").trim();
      if (!text) return null;
      const count = COUNT.exec(text), money = count ? null : MONEY.exec(text);
      const tail = count ? `(${count[1]}/${count[2]})` : money ? `($${money[1]})` : "";
      const cut = count || money;
      const word = (cut ? text.slice(0, cut.index) : text).trim().replace(/(?<=[A-Z])0|0(?=[A-Z])/g, "O");
      const hit = known(word, BUTTON_NAMES);
      const caps = (word.match(/[A-Z]/g) || []).length, small = (word.match(/[a-z]/g) || []).length;
      const other = !hit && caps >= 3 && small <= caps / 4 && /^[A-Za-z0-9 &'\-\/]+$/.test(word);
      if (!(hit && !hit.cut) && !other) return null;
      const en = hit ? hit.en : word;
      return { en, tail, hit: !!hit, off: Math.abs((en + tail).replace(/\s/g, "").length - p.letters) };
    };
    const got = [];
    const good = () => got.some((c) => c.hit || c.off === 0);
    if (typeof __fork_xbox_words === "function") {
      let r = null;
      try { r = JSON.parse(__fork_xbox_words(JSON.stringify(area), '{"scale":2}')); } catch (e) { r = null; }
      const c = r && parse(r.text);
      if (c) got.push(c);
    }
    for (const opts of [{ scale: 2 }, { scale: 2, boost: 2 }]) {
      if (good()) break;
      const words = [].concat(...segments(f, area, opts, 1.2).map((sg) => sg.words)).sort((u, v) => u.x - v.x);
      const c = parse(words.map((o) => o.text).join(" "));
      if (c) got.push(c);
    }
    got.sort((u, v) => (v.hit ? 1 : 0) - (u.hit ? 1 : 0) || u.off - v.off);
    return got[0] || null;
  };
  const readXbox = (f, ps) => {
    const column = ps.length > 1 && Math.max(...ps.map((p) => p.y)) - Math.min(...ps.map((p) => p.y)) > Math.min(...ps.map((p) => p.h));
    const out = [];
    for (const p of ps) {
      const c = readWords(f, p);
      if (!c) continue;
      const { en, tail } = c;
      const t = vi.buttonWord(en);
      const own = (t && t[1]) || ownWord(en) || "";
      const w = p.words;
      const ink = f.pixels({ x: w.x, y: w.y, w: w.w, h: w.h }, { step: 1, bright: [95, 255], spread: [0, 28], median: true });
      const back = f.median({ x: w.x, y: w.y - 2, w: w.w, h: w.h + 4 }, { step_x: 2, step_y: 1, exclude: [w.x, w.y, w.x + w.w, w.y + w.h] }) || { r: 0, g: 0, b: 0 };
      const fg = (ink.box && ink.median) || f.contrast({ x: w.x, y: w.y, w: w.w, h: w.h }, back, 0.12) || { r: 255, g: 255, b: 255 };
      const th = Math.round(f.h * 0.0176);
      let tx0 = w.x, tx1 = w.x + w.w, ty = Math.round(w.y + w.h / 2 - th / 2);
      const key = "xbox:" + en;
      const was = BUTTON_AT[key];
      if (was && Math.abs(was.x1 - tx1) <= 4 && Math.abs(was.ty - ty) <= 4) (tx0 = was.x0), (tx1 = was.x1), (ty = was.ty);
      else BUTTON_AT[key] = { x0: tx0, x1: tx1, ty };
      const b = { en: tail ? en + " " + tail : en, ar: own ? (tail ? own + " " + tail : own) : "", fg: hex(fg), text_rect: f.box(tx0, ty, tx1 - tx0, th) };
      // (its icons cut from the frame as the game shows them: whole — the ring, the bumpers' pair, a greyed one — or
      // the light shape alone)
      const dim = Math.max(fg.r, fg.g, fg.b) < 200;
      const whole = dim || p.icons.length > 1 || p.icons.some((ic) => ic.kind === "XBOX_RING");
      const icon = f.icon({ x: p.x, y: p.y, w: p.w, h: p.h }, whole ? 0 : 140);
      b.icon_rect = f.box(p.x, Math.round(ty + th / 2 - p.h / 2), p.w, p.h);
      if (icon) b.icon = icon;
      if (column) b.beside = true;
      out.push(Object.assign(b, { x0: tx0 }));
    }
    out.sort((a, b) => a.x0 - b.x0);
    for (const b of out) delete b.x0;
    return out.reverse();
  };
  globalThis.__fork_xbox_buttons = (f) => xboxKey(f, xboxPrompts(f)); // (for this copy's tests)
  const buttonsPage = page("gta6_buttons");
  if (fixes && buttonsPage && typeof buttonsPage.present === "function" && typeof buttonsPage.read === "function" && typeof segments === "function" && typeof known === "function" && typeof BUTTON_NAMES !== "undefined" && typeof BUTTON_AT === "object") {
    const devPresent = buttonsPage.present, devRead = buttonsPage.read;
    buttonsPage.present = function (f) {
      const ps = xboxPrompts(f);
      if (!ps.length) return devPresent.apply(this, arguments);
      // (the place lookup's legend: that page's, with its other lines, as the script has it)
      if ((typeof vi.on !== "function" || vi.on("place_lookup")) && typeof lookUp === "function" && lookUp(f)) return null;
      return { key: xboxKey(f, ps) };
    };
    buttonsPage.read = function (f) {
      const ps = xboxPrompts(f);
      if (!ps.length) return devRead.apply(this, arguments);
      const buttons = readXbox(f, ps);
      if (!buttons.length) return null;
      return { id: "gta6_buttons", title: { x: 0, y: 0, w: 0, h: 0 }, menu: [], buttons, buttons_row: buttonsRow(buttons) };
    };
  }

  // ---- Xbox's buttons: none of the app's PlayStation pictures (each cut from the screen instead, as the game
  // draws it), and a button the script writes out by its Xbox name
  globalThis.__game_icon_at = () => "";
  globalThis.__game_icon_scores = () => "[]";
  globalThis.__game_icon = () => "";
  if (typeof BUTTON_TEXT === "object" && BUTTON_TEXT) {
    Object.assign(BUTTON_TEXT, { X: "Ⓐ", CIRCLE: "Ⓑ", SQUARE: "Ⓧ", TRIANGLE: "Ⓨ", L1: "LB", R1: "RB", L2: "LT", R2: "RT", L3: "LS", R3: "RS" });
  }
  if (typeof SCRIPT_WORDS === "object" && SCRIPT_WORDS && SCRIPT_WORDS.ar) {
    Object.assign(SCRIPT_WORDS.ar, { TOUCHPAD: "«زر العرض»", OPTIONS: "«زر القائمة»" });
  }
  // (the notice when the controller goes: no DualSense on an Xbox)
  if (typeof CONTROLLER_GONE === "object" && CONTROLLER_GONE && Array.isArray(CONTROLLER_GONE.ar)) {
    CONTROLLER_GONE.ar[1] = "وصّل وحدة التحكم لتلعب.";
  }
})();
