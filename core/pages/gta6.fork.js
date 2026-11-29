// fork: the Xbox copy's layer over the game's pages script (see FORK.md: "Game pages on Xbox"). The app adds it
// after the game's own script — the one it carries, or a signed download once its signature is checked — and only
// while the picture comes from an Xbox (the Xbox window, or the app's own Xbox player) with its switch on
// (fork-settings.json: xbox_pages). The script's pages, words and look stay its own; on an Xbox picture:
// - the Back / Exit button is told by Xbox's Ⓑ as well as PlayStation's ◎;
// - the picture's levels are Xbox's: its whites dimmer (the stream's ~205 where the game's are 255), the menus'
//   dark see-through bars lighter, its pink paler. The script's own pixel rules are kept, each threshold moved to
//   Xbox's levels while its pages are looked at and read;
// - the buttons are Xbox's, never PlayStation's: their pictures cut from the screen as the game draws them, a
//   button written out by its Xbox name (Ⓐ Ⓑ Ⓧ Ⓨ, LB RB LT RT, LS RS, View, Menu).
// Whatever of the script it doesn't find (a later version with other names) it leaves as the script has it.
(function () {
  "use strict";
  // ---- Xbox's Ⓑ: the Back / Exit button bottom right (cut from the game at 1080p)
  pages.image("xbox_b", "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");
  if (typeof backIcon === "function" && typeof pxRect === "function") {
    const dev = backIcon;
    backIcon = function (f) {
      const s = f.h / 1080;
      return dev(f) || f.find(pxRect(f, { x: 0.952, y: 0.93, w: 0.04, h: 0.06 }), "xbox_b", { scales: [s * 0.95, s, s * 1.05], step: 1, min: 0.75 });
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
      // (a dark box told from the map's deep blue by its colour: Xbox's box is bluer, red under blue by 25–40
      // where PlayStation's is by up to 24; the deep blue's by 60)
      if (Array.isArray(o.rb) && o.rb.length === 2 && o.rb[0] < 0) o.rb = [o.rb[0] - 20, o.rb[1]];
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
  // column's median, measured every row, every other one down. Xbox's box is lighter and bluer, [64, 64, 89] in the
  // console's pictures, ~[45, 45, 59] in the stream's: answered as the script's own colour, so its check, and all
  // the rest of how it finds the box, stays the script's. The map's deep blue, its fog, is bluer still: not it.)
  const devMedian = globalThis.__median;
  if (typeof devMedian === "function") {
    globalThis.__median = (r, o) => {
      const got = devMedian(r, o);
      if (!profile || !profile.dark || o !== '{"step_x":1,"step_y":2}') return got;
      let c;
      try { c = JSON.parse(got); } catch (e) { return got; }
      const boxLike = c && c.r >= 25 && Math.max(c.r, c.g, c.b) <= 125 && Math.abs(c.r - c.g) <= 10 && c.b - c.r >= 8 && c.b - c.r <= 45;
      return boxLike ? JSON.stringify({ r: 21, g: 20, b: 34 }) : got;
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
