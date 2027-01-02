// Comenzile de pe ecran, pentru telefon și tabletă: joystickul, focul și tastatura mașinii.
// Tastele poartă numele din browser („Digit1”, „KeyA”); fiecare emulator le traduce în codurile lui.
import { h, t } from "./util.js";

export const coarse = matchMedia("(pointer: coarse)");

/** Un rând de litere sau cifre, cu semnul de pe aceeași tastă. */
const abc = (s, signs = "") => [...s].map((c, i) => [(c < "A" ? "Digit" : "Key") + c, c, signs[i]?.trim()]);
const MODS = ["ShiftLeft", "ControlLeft", "AltLeft", "MetaLeft"];
// Un rând = [numele tastei, ce scrie pe ea, semnul mic, lățimea].
export const BOARDS = {
  zx: [abc("1234567890", "!@#$%&'()_"), abc("QWERTYUIOP", "≤≠≥<>   ;\""), [...abc("ASDFGHJKL", "     ↑-+="), ["Enter", "ENTER"]],
    [["ShiftLeft", "CAPS"], ...abc("ZXCVBNM", ":£?/*,."), ["ControlLeft", "SYM"], ["Space", "SPACE"]]],
  c64: [[["F1", "F1"], ["F3", "F3"], ["F5", "F5"], ["F7", "F7"], ["Escape", "STOP"], ["Home", "HOME"], ["PageUp", "RESTORE", "", 1.6], ["Backspace", "DEL"]], abc("1234567890", "!\"#$%&'() "), abc("QWERTYUIOP"),
    [...abc("ASDFGHJKL"), ["Enter", "RETURN", "", 1.5]], [["ShiftLeft", "SHIFT", "", 1.4], ...abc("ZXCVBNM"), ["Comma", ",", "<"], ["Period", ".", ">"]],
    [["ControlLeft", "CTRL", "", 1.3], ["MetaLeft", "C="], ["Semicolon", ":", "["], ["Space", "SPACE", "", 4], ["Minus", "-"], ["Equal", "+"], ["Slash", "/", "?"]]],
  pc: [[["Escape", "ESC"], ..."1234567890".split("").map((c, i) => ["F" + (i + 1), "F" + (i + 1)])], abc("1234567890", "!@#$%^&*()"), abc("QWERTYUIOP"),
    [...abc("ASDFGHJKL"), ["Enter", "ENTER", "", 1.5]], [["ShiftLeft", "SHIFT", "", 1.4], ...abc("ZXCVBNM"), ["Backspace", "DEL", "", 1.4]],
    [["ControlLeft", "CTRL", "", 1.3], ["AltLeft", "ALT", "", 1.2], ["Tab", "TAB", "", 1.2], ["Space", "SPACE", "", 2.6], ["Comma", ",", "<"], ["Period", ".", ">"], ["Semicolon", ";", ":"], ["Slash", "/", "?"], ["Backslash", "\\", "|"], ["Minus", "-", "_"]]],
};
// Lângă foc stau tastele cerute cel mai des.
const QUICK = { zx: ["Enter", "Space"], c64: ["Space", "F1"], pc: ["Enter", "Space", "Escape"] };
const LEAST = 80; // O atingere scurtă ține destul cât să o vadă mașina, care citește tastele o dată pe cadru.

const buzz = () => { try { navigator.vibrate?.(8); } catch { /* fără vibrații */ } };

/** Ține minte apăsarea fiecărui deget pe un buton. */
function hold(el, down, up) {
  let t0 = 0, late = 0, on = false;
  const end = () => { late = 0; if (!on) return; on = false; el.classList.remove("on"); up(); };
  const start = () => { if (late) { clearTimeout(late); end(); } t0 = performance.now(); on = true; el.classList.add("on"); down(); };
  const stop = () => { if (!on || late) return; const left = LEAST - (performance.now() - t0); if (left > 0) late = setTimeout(end, left); else end(); };
  el.addEventListener("pointerdown", (e) => { e.preventDefault(); if (e.button) return; el.setPointerCapture(e.pointerId); buzz(); start(); });
  for (const k of ["pointerup", "pointercancel", "lostpointercapture"]) el.addEventListener(k, stop);
  // Cititoarele de ecran apasă butonul fără deget.
  el.addEventListener("click", (e) => { if (!e.detail && !on) { start(); stop(); } });
  return () => { clearTimeout(late); end(); };
}

/** Joystickul: degetul alunecă de pe o direcție pe alta, iar între două direcții le apasă pe amândouă. */
function stick(dir) {
  const arms = Object.fromEntries([["up", "▲"], ["left", "◀"], ["right", "▶"], ["down", "▼"]].map(([k, c]) => [k, h("i." + k, c)]));
  const el = h("div.dir", { role: "group", "aria-label": t("k_dir") }, Object.values(arms));
  let on = {}, id = null, t0 = 0, late = 0;
  const set = (now) => { for (const k in arms) if (!!on[k] !== !!now[k]) { dir(k, !!now[k]); arms[k].classList.toggle("on", !!now[k]); } on = now; };
  const at = (e) => {
    const r = el.getBoundingClientRect(), x = (e.clientX - r.left) / r.width * 2 - 1, y = (e.clientY - r.top) / r.height * 2 - 1, w = Math.abs(x), v = Math.abs(y);
    if (Math.hypot(x, y) < 0.2) return set({});
    set({ left: x < 0 && w > v * 0.51, right: x > 0 && w > v * 0.51, up: y < 0 && v > w * 0.51, down: y > 0 && v > w * 0.51 });
  };
  el.addEventListener("pointerdown", (e) => { e.preventDefault(); if (id !== null) return; clearTimeout(late); id = e.pointerId; t0 = performance.now(); el.setPointerCapture(id); at(e); });
  el.addEventListener("pointermove", (e) => { if (e.pointerId === id) at(e); });
  const stop = (e) => { if (e.pointerId !== id) return; id = null; const left = LEAST - (performance.now() - t0); if (left > 0) late = setTimeout(() => set({}), left); else set({}); };
  for (const k of ["pointerup", "pointercancel", "lostpointercapture"]) el.addEventListener(k, stop);
  return [el, () => { clearTimeout(late); id = null; set({}); }];
}

/**
 * Pune comenzile în `pad`. `board` = tastatura (zx, c64, pc); dir(direcție, apăsat) primește joystickul, cu „fire” și, dacă jocul are al doilea buton, `second`;
 * key(nume, apăsat) primește tastele; `press` = tasta cu care începe jocul.
 */
export function deck(box, pad, { board, dir, key, press, second }) {
  const free = [], stuck = new Map(), rows = BOARDS[board], names = Object.fromEntries(rows.flat().map(([k, n]) => [k, n]));
  const loose = (k) => { const b = stuck.get(k); if (!b) return; stuck.delete(k); b.setAttribute("aria-pressed", "false"); key(k, false); };
  const tap = (el, k) => free.push(hold(el, () => { stuck.forEach((b) => { b.used = b.held; }); box.querySelectorAll(".hint").forEach((x) => x.dataset.k === k && x.classList.remove("hint")); key(k, true); }, () => {
    key(k, false);
    stuck.forEach((b, m) => b.held || loose(m));
  }));
  // SHIFT, CTRL și celelalte rămân apăsate până la tasta următoare; ținute cu degetul, se poartă ca pe tastatura adevărată.
  const mod = (el, k) => {
    let t0 = 0, was = false;
    el.setAttribute("aria-pressed", "false");
    hold(el, () => {
      t0 = performance.now(); el.held = true; el.used = false;
      was = stuck.has(k);
      if (!was) { stuck.set(k, el); el.setAttribute("aria-pressed", "true"); key(k, true); }
      // La Spectrum, amândouă deodată schimbă modul literelor; apoi se ridică singure.
      if (board === "zx" && stuck.size === 2) setTimeout(() => { loose("ShiftLeft"); loose("ControlLeft"); }, 120);
    }, () => { el.held = false; if (was || el.used || performance.now() - t0 > 400) loose(k); });
    free.push(() => loose(k));
  };
  const button = ([k, name, sign, wide], cls = "") => {
    const el = h("button" + cls, { type: "button", tabindex: -1, "data-k": k, style: wide ? `flex-grow:${wide}` : null, class: name.length > 1 ? "word" : null }, name, sign ? h("small", { "aria-hidden": "true" }, sign) : "");
    if (k === press) el.classList.add("hint");
    (MODS.includes(k) ? mod : tap)(el, k);
    return el;
  };
  const [cross, drop] = stick(dir);
  free.push(drop);
  const shot = (k, text, cls) => { const el = h("button.fire" + cls, { type: "button", tabindex: -1, "aria-label": `${t("k_fire")} ${text}`.trim() }, text); free.push(hold(el, () => dir(k, true), () => dir(k, false))); return el; };
  const quick = QUICK[board].filter((k) => k !== press).map((k) => button([k, names[k]]));
  if (press) { const el = h("button.start.hint", { type: "button", tabindex: -1, "data-k": press }, t("k_start", { k: names[press] })); tap(el, press); quick.unshift(el); }
  pad.replaceChildren(h("div.keys." + board, { role: "group", "aria-label": t("p_mode_key") }, rows.map((r) => h("div", r.map((k) => button(k))))), cross, h("div.quick", quick), h("div.fires", second ? shot("second", "B", ".b") : "", shot("fire", second ? "A" : "", "")));

  // Tastatura stă sub joc cât are loc; pe telefonul culcat vine numai la cerere.
  const tall = () => innerHeight > innerWidth ? innerHeight >= (board === "zx" ? 480 : 640) : innerHeight >= 700;
  let want = true, now = false;
  try { want = localStorage.getItem("taste") !== "nu"; } catch { /* fără stocare */ }
  const shown = () => (tall() ? want : now);
  const place = () => { const on = shown(); box.classList.toggle("kb", on); toggle.setAttribute("aria-pressed", String(on)); };
  const toggle = h("button.btn.only", { type: "button", "aria-label": t("p_mode_key"), title: t("p_mode_key"), onclick: () => {
    if (tall()) { want = !want; try { localStorage.setItem("taste", want ? "da" : "nu"); } catch { /* fără stocare */ } } else now = !now;
    lift(); place();
  } });
  const lift = () => free.forEach((f) => f());
  // O tastă rămasă apăsată cât pagina este ascunsă ar juca singură.
  const away = () => document.hidden && lift();
  addEventListener("resize", place);
  document.addEventListener("visibilitychange", away);
  place();
  return { toggle, lift, board, dir, key, press, off: () => { lift(); removeEventListener("resize", place); document.removeEventListener("visibilitychange", away); } };
}
