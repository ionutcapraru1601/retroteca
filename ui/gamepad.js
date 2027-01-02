// Gamepadul: în joc este joystickul mașinii, iar în rest umblă prin raft, prin ferestre și prin modul televizor.
import { call, desktop } from "./api.js";
import { h, t, toast, fail, dialog } from "./util.js";
import { BOARDS } from "./touch.js";

const DEAD = 0.5, WAIT = 380, AGAIN = 110, TURBO = 60, KEEP = "retroteca-gamepad";
const DIRS = ["up", "down", "left", "right"];
/** Ce face fiecare buton într-un joc, până îl schimbă jucătorul. Numerele sunt cele din browser: 0 este butonul de jos. */
const BASE = {
  zx: { 0: "fire", 1: "Space", 2: "up", 3: "Enter", 5: "turbo", 7: "fire", 8: "menu", 9: "start", 11: "shot" },
  c64: { 0: "fire", 1: "Space", 2: "up", 3: "F1", 5: "turbo", 7: "fire", 8: "menu", 9: "start", 11: "shot" },
  pc: { 0: "fire", 1: "second", 2: "Space", 3: "Enter", 4: "Escape", 5: "turbo", 7: "fire", 8: "menu", 9: "start", 11: "shot" },
};
const NAMES = {
  xbox: ["A", "B", "X", "Y", "LB", "RB", "LT", "RT", "View", "Menu", "L3", "R3"],
  sony: ["✕", "○", "□", "△", "L1", "R1", "L2", "R2", "Share", "Options", "L3", "R3"],
  nintendo: ["B", "A", "Y", "X", "L", "R", "ZL", "ZR", "−", "+", "L3", "R3"],
};

const list = () => { try { return [...(navigator.getGamepads?.() ?? [])].filter((p) => p?.connected); } catch { return []; } };
const clean = (id) => id.replace(/\s*\(.*$/, "").replace(/^[\da-f]{4}-[\da-f]{4}-/i, "").trim() || "Gamepad";
/** Numele scrise pe butoanele gamepadului conectat. */
export function labels() {
  const p = list()[0], id = p?.id ?? "";
  if (p && p.mapping !== "standard") return Array.from({ length: 12 }, (_, i) => String(i + 1));
  return /054c|playstation|dual ?(shock|sense)|^wireless controller/i.test(id) ? NAMES.sony : /057e|nintendo|switch|joy-con/i.test(id) ? NAMES.nintendo : NAMES.xbox;
}

// ---------- Citirea ----------

/** Ce este apăsat acum: direcțiile, cu numele lor, și butoanele, cu numărul. */
function read(p) {
  const on = new Set(), [x = 0, y = 0] = p.axes, std = p.mapping === "standard";
  const put = (k, v) => { if (v) on.add(k); };
  put("left", x < -DEAD); put("right", x > DEAD); put("up", y < -DEAD); put("down", y > DEAD);
  p.buttons.forEach((b, i) => { if (b.pressed || b.value > 0.5) { if (i < 12) on.add(i); else if (std && i < 16) on.add(DIRS[i - 12]); } });
  if (!std && p.axes.length > 9) {
    // Crucea gamepadurilor vechi vine pe o singură axă, în opt pași; în repaus iese din scară.
    const v = p.axes[9], i = Math.round((v + 1) * 3.5);
    if (v && Math.abs(v) < 1.01) { put("up", i === 7 || i < 2); put("right", i > 0 && i < 4); put("down", i > 2 && i < 6); put("left", i > 4); }
  } else if (!std && p.axes.length > 7) { const [a, b] = p.axes.slice(6); put("left", a < -DEAD); put("right", a > DEAD); put("up", b < -DEAD); put("down", b > DEAD); }
  return on;
}

let raf = 0, game = null, edit = null, tvOpen = null, seen = new Set();
const was = new Map(), down = new Map(), peeks = new Set();
let rep = { k: null, at: 0 };

const lift = () => { for (const f of down.values()) f(); down.clear(); rep.k = null; };
function tick(now) {
  raf = 0;
  const pads = list();
  if (!pads.length) { lift(); was.clear(); return; }
  raf = requestAnimationFrame(tick);
  // Cât altă fereastră este în față, de pildă un joc pornit separat, gamepadul este al ei.
  if (!document.hasFocus()) { lift(); for (const p of pads) was.set(p.index, read(p)); return; }
  pads.forEach((p, n) => {
    const on = read(p), old = was.get(p.index) ?? new Set();
    was.set(p.index, on);
    for (const k of old) if (!on.has(k)) event(p.index, n, k, false);
    for (const k of on) if (!old.has(k)) event(p.index, n, k, true, now);
    const y = p.mapping === "standard" ? p.axes[3] ?? 0 : 0;
    if (Math.abs(y) > 0.25 && !live()) scroller()?.scrollBy(0, y * 20);
  });
  if (rep.k && now > rep.at && !live()) { rep.at = now + AGAIN; menu(rep.k); }
}
const wake = () => { raf ||= requestAnimationFrame(tick); };

/** Jocul primește butoanele, dacă nu este deschisă o fereastră ori bara lui. */
const live = () => game && !document.querySelector("dialog[open]") && !document.activeElement?.closest?.("#play :is(.ctl, .ask)");
function event(pad, n, k, on, now) {
  const id = `${pad}:${k}`;
  if (!on) { down.get(id)?.(); down.delete(id); if (rep.k === k) rep.k = null; return; }
  peeks.forEach((f) => f(k));
  // Cât se aleg butoanele, apăsarea lor numai le arată în listă; umblă doar crucea și butonul de ales.
  if (peeks.size && !DIRS.includes(k) && k !== 0 && !edit) return;
  if (live()) { const up = press(k, n); if (up) down.set(id, up); return; }
  if (DIRS.includes(k)) rep = { k, at: now + WAIT };
  menu(k);
}

// ---------- În joc ----------

let maps = {};
const mapOf = (id, board) => ({ ...BASE[board], ...maps["*"], ...maps[id] });
/** Apasă ce ține de buton și întoarce funcția care îi dă drumul. */
function press(k, n) {
  const g = game, to = DIRS.includes(k) ? g.map[k] ?? k : g.map[k];
  if (!to) return null;
  if (to === "menu" || to === "shot") { g[to]?.(); return null; }
  const dir = (n && g.dir2) || g.dir;
  const hold = (f, v) => { f(v, true); return () => f(v, false); };
  if (to === "turbo") {
    let on = true;
    dir("fire", true);
    const timer = setInterval(() => dir("fire", (on = !on)), TURBO);
    return () => { clearInterval(timer); dir("fire", false); };
  }
  if (to === "start") return hold(g.key, g.press ?? "Enter");
  return DIRS.includes(to) || to === "fire" || to === "second" ? hold(dir, to) : hold(g.key, to);
}
/** g = {id, board, dir, dir2?, key, press?, menu}. Întoarce funcția de la ieșirea din joc. */
export function enter(g) {
  lift();
  game = { ...g, map: mapOf(g.id, g.board) };
  const mine = game;
  return () => { if (game === mine) { lift(); game = null; } };
}

// ---------- În afara jocului ----------

const shown = (e) => !e.disabled && e.tabIndex >= 0 && (e.checkVisibility?.({ visibilityProperty: true }) ?? e.offsetParent) && e.getBoundingClientRect().width > 0;
const first = (...q) => q.flatMap((s) => [...document.querySelectorAll(s)]).find(shown);
const layer = () => [...document.querySelectorAll("dialog[open]")].pop() ?? document.querySelector("#play:not([hidden])") ?? document.getElementById("tv") ?? document.getElementById("curtain") ?? document.body;
const key = (el, k) => { const e = new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true }); e.pad = true; return el.dispatchEvent(e); };
const ARROW = { up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight" };

function scroller() {
  for (let e = document.activeElement; e && e !== document.body; e = e.parentElement) if (e.scrollHeight > e.clientHeight + 2 && /auto|scroll/.test(getComputedStyle(e).overflowY)) return e;
  return [...layer().querySelectorAll("aside.card, .page, .scroll")].find((e) => e.scrollHeight > e.clientHeight + 2 && /auto|scroll/.test(getComputedStyle(e).overflowY) && e.getBoundingClientRect().width) ?? document.scrollingElement;
}
/** Cel mai apropiat buton în direcția cerută. */
function near(from, dir, top) {
  const a = from.getBoundingClientRect(), across = dir === "left" || dir === "right", sign = dir === "left" || dir === "up" ? -1 : 1;
  const mid = (r) => (across ? r.left + r.right : r.top + r.bottom) / 2;
  let best = null, least = Infinity;
  for (const e of top.querySelectorAll('a[href], button, input, select, textarea, summary, video, [tabindex="0"]')) {
    if (e === from || !shown(e)) continue;
    const r = e.getBoundingClientRect(), far = (mid(r) - mid(a)) * sign;
    if (far < 2) continue;
    const gap = Math.max(0, sign > 0 ? (across ? r.left - a.right : r.top - a.bottom) : across ? a.left - r.right : a.top - r.bottom);
    const off = Math.max(0, across ? Math.max(r.top - a.bottom, a.top - r.bottom) : Math.max(r.left - a.right, a.left - r.right));
    const skew = Math.abs(across ? (r.top + r.bottom - a.top - a.bottom) / 2 : (r.left + r.right - a.left - a.right) / 2);
    const score = gap + off * 4 + skew * 0.15 + far * 0.1;
    if (score < least) { least = score; best = e; }
  }
  return best;
}
const go = (e) => { if (!e) return; e.focus(); e.scrollIntoView({ block: "nearest", inline: "nearest" }); };
function move(dir, top) {
  const on = document.activeElement, from = on && on !== document.body && top.contains(on) ? on : null;
  // Raftul își știe săgețile.
  if (top === document.body && !key(from ?? document.body, ARROW[dir])) return;
  if (!from) return go(top === document.body ? first('[data-id][aria-pressed="true"]', "main .btn.play", "main button, main a[href]") : [...top.querySelectorAll("button, select, input, a[href]")].find(shown));
  let to = near(from, dir, top);
  // În raft se intră pe titlul ales.
  if (to?.dataset.id && !from.dataset.id) to = to.parentElement.querySelector('[aria-pressed="true"]') ?? to;
  go(to);
}
function turn(sel, step) {
  const n = Math.min(sel.options.length - 1, Math.max(0, sel.selectedIndex + step));
  if (n === sel.selectedIndex) return;
  sel.selectedIndex = n;
  for (const e of ["input", "change"]) sel.dispatchEvent(new Event(e, { bubbles: true }));
}
const done = () => { edit?.classList.remove("edit"); edit = null; };
const tab = (step) => { const all = [...document.querySelectorAll("#side .nav")].filter(shown), i = all.findIndex((b) => b.getAttribute("aria-current")); all[(i + step + all.length) % all.length]?.click(); };

function menu(k) {
  document.body.classList.add("by-pad");
  const top = layer(), on = document.activeElement;
  if (edit && !(edit.isConnected && edit === on)) done();
  if (edit) { if (DIRS.includes(k)) turn(edit, k === "down" || k === "right" ? 1 : -1); else if (k === 0 || k === 1) done(); return; }
  if (top.id === "tv") return k === 8 ? tvOpen?.() : void key(top, ARROW[k] ?? { 0: "Enter", 1: "Escape", 2: "d", 3: "f", 4: "PageUp", 5: "PageDown", 9: "Enter" }[k] ?? "");
  if (DIRS.includes(k)) return move(k, top);
  if (k === 0) {
    if (!on || on === document.body || !top.contains(on)) return first("main .btn.play")?.click();
    if (on.tagName === "SELECT") { edit = on; on.classList.add("edit"); return; }
    return void (on.dataset.id ? key(on, "Enter") : on.click());
  }
  if (k === 1) {
    if (top.tagName === "DIALOG") return void top.dispatchEvent(new Event("cancel", { cancelable: true }));
    if (game) { on?.blur(); return game.focus?.(); }
    if (top.id === "play") return void [...top.querySelectorAll(".ctl .btn")].pop()?.click();
    return void key(on ?? document.body, "Escape");
  }
  if (top !== document.body) { if (k === 8 && game) { on?.blur(); game.focus?.(); } return; }
  if (k === 2) return (first(".page.det .card .shut") ?? first(".hero .info"))?.click();
  if (k === 3) return first(".hero .heart", ".card .heart")?.click();
  if (k === 4 || k === 5) return tab(k === 4 ? -1 : 1);
  if (k === 9) return first("main .btn.play")?.click();
  if (k === 8) tvOpen?.();
}

// ---------- Butoanele alese de jucător ----------

async function keep(id, map) {
  const was = maps[id];
  if (map) maps[id] = map; else delete maps[id];
  try {
    if (desktop) await call("pad_set", { id, map: map ?? null });
    else localStorage[KEEP] = JSON.stringify(maps);
  } catch (e) { if (was) maps[id] = was; else delete maps[id]; throw e; }
  if (game) game.map = mapOf(game.id, game.board);
}
/** Alegerea butoanelor pentru un joc (`x` = {id, name}) sau pentru toate. `out` = jocul rulează în fereastra lui. */
export async function mapping({ x, board = "pc", out }) {
  const names = labels(), now = mapOf(x?.id ?? "*", board), base = { ...BASE[board], ...(x ? maps["*"] : {}) };
  const keys = [...new Map([...BOARDS[board].flat(), ...(board === "pc" ? [["ArrowUp", "↑"], ["ArrowDown", "↓"], ["ArrowLeft", "←"], ["ArrowRight", "→"]] : [])].map(([k, n]) => [k, n]))];
  const joy = [["", "gp_none"], ...(out ? [] : [["fire", "gp_fire"], ["turbo", "gp_turbo"], ...(board === "pc" ? [["second", "gp_second"]] : []), ["up", "gp_up"], ["down", "gp_down"], ["left", "gp_left"], ["right", "gp_right"], ["start", "gp_start"], ["menu", "gp_menu"]]), ["shot", "p_shot"]];
  // Un program din fereastra lui primește numai taste.
  const PLAIN = { fire: "ControlLeft", second: "AltLeft", turbo: "ControlLeft", start: "Enter", menu: "", up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight" };
  const plain = (v) => (out ? PLAIN[v] ?? v : v);
  await dialog(x ? t("gp_for", { n: x.name }) : t("gp_all"), (close) => {
    const pick = (k, label) => {
      const cur = plain(now[k] ?? (DIRS.includes(k) ? k : ""));
      const s = h("select.field", { "data-k": k }, h("optgroup", { label: t("gp_joy") }, joy.map(([v, n]) => h("option", { value: v, selected: v === cur }, t(n)))), h("optgroup", { label: t("p_mode_key") }, keys.map(([v, n]) => h("option", { value: v, selected: v === cur }, n))));
      return h("label.gp", { "data-k": k }, h("b", label), s);
    };
    const rows = [...DIRS.map((d, i) => pick(d, "↑↓←→"[i])), ...names.map((n, i) => pick(i, n))], box = h("div.gps", rows);
    // Butonul apăsat se aprinde în listă, ca să se știe care este.
    const show = (k) => { const r = box.querySelector(`.gp[data-k="${k}"]`); if (!r) return; r.classList.remove("on"); void r.offsetWidth; r.classList.add("on"); };
    peeks.add(show);
    const end = (v) => { peeks.delete(show); close(v); };
    const save = async (id) => {
      const m = {};
      for (const s of box.querySelectorAll("select")) { const k = s.dataset.k, v = s.value; if (out || v !== plain(base[k] ?? (DIRS.includes(k) ? k : ""))) m[k] = v; }
      try { await keep(id, Object.keys(m).length ? m : null); end(); toast(t("gp_saved")); } catch (e) { fail(e); }
    };
    setTimeout(() => box.closest("dialog")?.addEventListener("close", () => peeks.delete(show)));
    return [h("p.soft", t(out ? "gp_out" : "gp_text")), box, h("div.acts",
      maps[x?.id ?? "*"] && h("button.btn.plain", { type: "button", style: "margin-right:auto", onclick: () => keep(x?.id ?? "*", null).then(() => { end(); toast(t("gp_saved")); }).catch(fail) }, t("gp_reset")),
      h("button.btn", { type: "button", onclick: () => end() }, t("cancel")), h("button.btn.main", { type: "button", onclick: () => save(x?.id ?? "*") }, t("save")))];
  });
}

/** Secțiunea din setări: ce fac butoanele și ce gamepad este conectat. */
export function padBox() {
  const say = h("p.ok", { role: "status" }), ways = h("dl.parts.keys-of");
  const draw = () => {
    const p = list(), n = labels();
    say.textContent = p.length ? "✓ " + p.map((x) => clean(x.id)).join(", ") : t("gp_off");
    say.className = p.length ? "ok" : "soft";
    ways.replaceChildren(...[[n[0], "gp_a"], [n[1], "gp_b"], [n[2], "details"], [n[3], "j_fav1"], [`${n[4]} / ${n[5]}`, "gp_lb"], [n[8], "tv_t"]].map(([b, k]) => h("div", h("dt", b), h("dd", t(k)))));
  };
  draw();
  const timer = setInterval(() => (say.isConnected ? draw() : clearInterval(timer)), 1500);
  return h("section.col", h("h2", "Gamepad"), h("p.soft", t("gp_lead")), say, ways, h("div", h("button.btn", { type: "button", onclick: () => mapping({}).catch(fail) }, t("gp_all"))));
}
export const connected = () => list().length > 0;

/** Butoanele alese, de pe disc sau din browser; se recitesc după ce o copie a bibliotecii este pusă la loc. */
export async function load() { try { maps = (desktop ? await call("pads") : JSON.parse(localStorage[KEEP] ?? "{}")) ?? {}; } catch (e) { console.warn(e); } }
/** `tv` deschide și închide modul televizor. */
export async function start(tv) {
  tvOpen = tv;
  await load();
  addEventListener("gamepadconnected", (e) => {
    wake();
    if (!seen.has(e.gamepad.id)) { seen.add(e.gamepad.id); toast(t("gp_on", { n: clean(e.gamepad.id) })); }
  });
  addEventListener("gamepaddisconnected", lift);
  document.addEventListener("visibilitychange", () => document.hidden && lift());
  // Cu mausul sau cu degetul, chenarul butonului ales dispare.
  addEventListener("pointerdown", () => { done(); document.body.classList.remove("by-pad"); }, true);
  if (list().length) wake();
}
