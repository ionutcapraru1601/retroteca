// Emulatoarele din interfață: ZX Spectrum (JSSpeccy), Commodore 64 (c64-ready), MS-DOS (js-dos).
import { mediaFile, bytes, c64Roms, dosDisks, dosSave, desktop, beforeClose, invoke } from "./api.js";
import { h, t, errText, fail, toast } from "./util.js";
import { keyOf, keeper } from "./saves.js";
import { follow } from "./scores.js";
import { duo } from "./duo.js";
import { deck, coarse } from "./touch.js";
import * as gamepad from "./gamepad.js";
import { take } from "./shots.js";
import { icon } from "./icons.js";

const script = (src) => new Promise((ok, no) => {
  if (document.querySelector(`script[src="${src}"]`)) return ok();
  document.head.append(h("script", { src, onload: ok, onerror: () => no(new Error(src)) }));
});

// Pe Linux, unele versiuni de WebKitGTK se închid când pagina cere ecranul complet; acolo se mărește fereastra.
const ownFull = desktop && /linux/i.test(navigator.userAgent);

let stop = null;
export const playing = () => !!stop;
/** Închide jocul, de pildă la butonul Înapoi al telefonului. */
export const quit = () => stop?.();
if (desktop) beforeClose(async () => { await stop?.(); });

/** run = {core: "zx"|"c64"|"x16"|"dos", machine, discs, name, id, conf?, keys?, press?, score?, user?, site?, join?, part?}; join = codul primit pentru jocul în doi, part = caseta sau fața ei, la jocurile ZX în mai multe părți */
export async function play(run) {
  await stop?.();
  const box = document.getElementById("play");
  // Tastele merg la joc, nu la butonul apăsat înainte; la ieșire revin la el.
  const from = document.activeElement;
  from?.blur?.();
  const stage = h("div.stage", h("p.msg", t("starting", { n: run.name })));
  const ctl = h("div.ctl", h("b", run.name));
  const pad = h("div.pad"), touch = coarse.matches;
  // Din modul televizor, jocul umple fereastra care este deja pe tot ecranul, iar la ieșire ea rămâne așa.
  const tv = !!document.getElementById("tv");
  box.replaceChildren(ctl, stage, pad);
  box.hidden = false;
  box.classList.toggle("touch", touch);
  // Browserul telefonului dă voie sunetului abia după o atingere; prima care vine îl pornește.
  const sound = () => api?.wake?.();
  for (const k of ["pointerup", "touchend"]) box.addEventListener(k, sound, true);
  // Cât camera intră în ecran, jocul se încarcă nevăzut.
  box.classList.toggle("dim", !!run.intro);
  Promise.resolve(run.intro).finally(() => box.classList.remove("dim"));
  const btn = (text, onclick, attrs = {}) => h("button.btn", { type: "button", ...attrs, onclick: async (e) => { const b = e.currentTarget; await onclick(e); b.blur(); api?.focus?.(); } }, text);
  const tool = (name, label, f) => { const b = btn("", f, { "aria-label": label, title: label }); b.append(icon(name)); return b; };
  const end = async () => {
    const s = stop; stop = null;
    if (!s) return;
    document.removeEventListener("fullscreenchange", fit);
    for (const k of ["pointerup", "touchend"]) box.removeEventListener(k, sound, true);
    api?.deck?.off();
    unpad?.();
    ear(window, false);
    await small();
    if (tv) { document.exitPointerLock?.(); box.classList.remove("full"); }
    run.pair?.leave();
    try { await api?.keep?.end(); await count?.stop(); await s.core?.(); } catch (e) { console.warn(e); fail(e); }
    box.hidden = true;
    box.classList.remove("touch", "kb");
    box.replaceChildren();
    from?.focus?.();
    await run.onend?.();
  };
  const fit = () => api?.fit?.();
  stop = Object.assign(end, { core: null });
  let api, count, unpad;
  if (touch) ctl.prepend(tool("close", t("close"), end));
  /** O vorbă scurtă peste joc; se vede și când jocul ocupă tot ecranul. */
  const say = (text) => { box.querySelector(":scope > .tip")?.remove(); const tip = h("p.tip", { role: "status", onanimationend: () => tip.remove() }, text); box.append(tip); };
  // Pe tot ecranul, Esc ajunge la joc; ținut apăsat, iese din ecranul complet. F12 face o captură; în browser, tasta este a lui.
  let esc = 0;
  const hear = (e) => {
    if (desktop && e.code === "F12") { e.preventDefault(); e.stopImmediatePropagation(); if (e.type === "keydown" && !e.repeat) snap(); return; }
    if (e.key !== "Escape") return;
    if (e.type === "keyup" || !box.classList.contains("full")) { clearTimeout(esc); esc = 0; } else esc ||= setTimeout(() => (tv ? end() : small()), 1200);
  };
  const ear = (w, on = true) => { for (const k of ["keydown", "keyup"]) w[on ? "addEventListener" : "removeEventListener"](k, hear, true); };
  ear(window);
  run.ear = ear;
  let busy = false;
  const snap = async () => {
    if (busy || !api?.screen || !run.id || run.shell || run.install) return;
    busy = true;
    try {
      const r = await take(run, api);
      if (r.ok) { const f = h("i.flash", { "aria-hidden": "true", onanimationend: () => f.remove() }); box.append(f); }
      say(r.text);
    } catch (e) { console.warn(e); say(errText(e)); }
    busy = false;
  };
  const big = async () => {
    await invoke("big", { on: true });
    box.classList.add("full");
    say(t("p_esc"));
    fit();
  };
  const full = async () => {
    if (ownFull) return big();
    try { await box.requestFullscreen(); } catch (e) {
      // Refuzat de browser (de pildă, altă fereastră este în față): se mărește fereastra aplicației.
      if (!desktop) throw e;
      return big();
    }
    await navigator.keyboard?.lock?.(["Escape"]).catch(() => {});
  };
  const small = async () => {
    clearTimeout(esc); esc = 0;
    if (box.contains(document.fullscreenElement)) await document.exitFullscreen().catch(() => {});
    if (tv || !box.classList.contains("full")) return;
    document.exitPointerLock?.();
    box.classList.remove("full");
    await invoke("big", { on: false }).catch(console.warn);
    fit();
  };
  if (tv) { box.classList.add("full"); say(t("tv_esc")); } else if (run.full && !run.install) full().catch(console.warn);
  try {
    api = await (run.core === "zx" ? zx : run.core === "c64" ? c64 : run.core === "x16" ? x16 : dos)(run, stage, btn, pad, end);
    if (!stop) return void api.close(); // închis în timpul încărcării
    stop.core = api.close;
    if (run.score && api.peek) count = follow(run, api, api.keep?.tally);
    if (api.duo) run.pair = duo(run, api, btn, {
      start: (host) => { box.classList.add("duo"); box.classList.toggle("guest", !host); if (!host) run.parked = api.keep.guest(true); },
      stop: () => box.classList.remove("duo", "guest"),
    });
    if (api.keep?.save && !run.join) toast(t("sv_on", { r: t("p_restart") }));
    unpad = api.deck && gamepad.enter({ id: run.id, board: api.deck.board, dir: api.deck.dir, dir2: api.dir2, key: api.deck.key, press: api.deck.press, shot: snap, focus: () => api.focus?.(),
      menu: () => [...ctl.querySelectorAll("button, select")].find((b) => b.offsetParent && !b.disabled)?.focus() });
    document.addEventListener("fullscreenchange", fit);
  } catch (e) {
    console.error(e);
    stage.replaceChildren(h("p.msg", { role: "alert" }, t("p_fail", { e: e?.code ? errText(e) : e?.message ?? e })));
  }
  const wide = () => (document.fullscreenElement || box.classList.contains("full") ? small() : full()).catch(console.warn);
  const buttons = api?.deck && gamepad.connected() && !run.shell && btn("Gamepad", () => gamepad.mapping({ x: run, board: api.deck.board }).catch(fail));
  const photo = api?.screen && run.id && !run.shell && !run.install && btn(t("p_shot"), snap, desktop ? { title: "F12" } : {});
  const [chip, pair] = run.pair?.controls ?? [], items = [...(api?.controls ?? []), photo, buttons, pair].filter(Boolean);
  if (!touch) return void ctl.append(...items.slice(0, pair ? -1 : undefined), ...[chip, pair, !tv && btn(t("p_full"), wide)].filter(Boolean), btn(t("close"), end));
  // Pe telefon bara are un singur rând; comenzile rare stau în lista de sub cele trei puncte.
  const list = h("div.sheet", { hidden: true, onclick: (e) => { if (e.target.closest("button")) list.hidden = true; }, onchange: () => { list.hidden = true; } }, items);
  const more = items.length ? tool("more", t("k_more"), () => { list.hidden = !list.hidden; }) : null, kb = api?.deck?.toggle;
  kb?.append(icon("keyboard"));
  stage.addEventListener("pointerdown", () => { list.hidden = true; });
  // iPhone-ul nu dă ecranul complet paginilor.
  ctl.append(...[chip, kb, box.requestFullscreen && !tv && tool("full", t("p_full"), wide), more, list].filter(Boolean));
}

// Ce taste primește jocul pentru săgeți și foc: joystick cursor, joystick Sinclair sau literele lui. Joystickul Kempston nu are taste.
const ARROWS = { cursor: { up: 55, down: 54, left: 53, right: 56, fire: 48 }, sinclair: { up: 57, down: 56, left: 54, right: 55, fire: 48 }, sinclair2: { up: 52, down: 51, left: 49, right: 50, fire: 53 }, qaop: { up: 81, down: 65, left: 79, right: 80, fire: 32 }, ioqa: { up: 81, down: 65, left: 73, right: 79, fire: 32 }, kempston: {} };
const KEMPSTON = { right: 1, left: 2, down: 4, up: 8, fire: 16 };

/** La jocul în doi, o comandă dată de gazdă îi aduce pe amândoi în aceeași stare. */
const both = (run, f) => (run.pair?.on ? run.pair.again(f) : f());
/** Cine pornește jocul din nou, de unul singur, își primește înapoi salvările și scorul. */
const alone = (run, keep) => { if (run.duo && !run.pair?.on) { run.duo = false; keep.guest(false); } run.reset?.(); };
/** Amprenta unei stări. */
const sum = (b) => { let h = b.length; for (let i = 0; i < b.length; i++) h = Math.imul(h ^ b[i], 0x01000193) + (h >>> 15) | 0; return h >>> 0; };
const mark = (e, cls) => { e.classList.add(cls); return e; };

async function zx(run, stage, btn, pad) {
  await script("vendor/zx/jsspeccy.js");
  const f = await mediaFile(run.id, run.part ?? 0), key = keyOf(await bytes(f.url));
  const keep = await keeper(run, key, "zx", (s) => s.head.zx?.pages?.length * 16384 === s.body.length), save = keep.save;
  const host = h("div");
  stage.replaceChildren(host);
  // Pe telefon pixelii sunt atât de mici încât imaginea poate umple tot locul.
  const zoom = () => { const z = Math.min(stage.clientWidth / 320, stage.clientHeight / 240); return coarse.matches ? Math.max(0.4, z) : Math.max(1, Math.floor(z * 4) / 4); };
  const state = ({ head: { zx: s }, body }) => ({ ...s, memoryPages: Object.fromEntries(s.pages.map((p, i) => [p, body.slice(i * 16384, (i + 1) * 16384)])) });
  // Tastele apăsate aici, pe rândurile Spectrumului: la jocul în doi pleacă odată cu cadrul.
  const live = new Uint8Array(8);
  const sink = (row, mask, on) => { live[row] = on ? live[row] | mask : live[row] & ~mask; };
  const open = (from, gate) => window.JSSpeccy(host, { gate, sink: gate && sink, autoStart: true, autoLoadTapes: !from, state: from && state(from), machine: run.machine === "zx48" ? 48 : run.machine === "zxpentagon" ? 5 : 128, openUrl: f.url, zoom: zoom(), sandbox: true, uiEnabled: false });
  let emu = open(save);
  // JSSpeccy ascultă tastele numai pe elementul lui.
  const root = () => host.querySelector("[tabindex]");
  const send = (code, on) => {
    if (!code) return;
    const e = new KeyboardEvent(on ? "keydown" : "keyup", { bubbles: true });
    Object.defineProperty(e, "keyCode", { value: code });
    root()?.dispatchEvent(e);
  };
  const memo = "zxkeys:" + key;
  let joy = [localStorage.getItem(memo), run.keys].find((k) => ARROWS[k]) ?? "cursor";
  // Săgețile și Ctrl mișcă și joystickul Kempston, ca jocul să meargă orice ai alege în meniul lui. Jocul în doi trimite numai taste, deci acolo el lipsește.
  let stick = 0;
  const kempston = (k, on) => { if (run.pair?.on) return; stick = on ? stick | KEMPSTON[k] : stick & ~KEMPSTON[k]; emu.kempston(stick); };
  const held = () => ARROWS[run.pair?.on && joy === "kempston" ? "cursor" : joy];
  const DIR = { ArrowUp: "up", ArrowDown: "down", ArrowLeft: "left", ArrowRight: "right", ControlLeft: "fire", ControlRight: "fire" };
  const swap = (e) => {
    const k = DIR[e.code];
    if (!e.isTrusted || !k) return;
    if (!e.repeat) kempston(k, e.type === "keydown");
    // În doi, săgețile nu mai apasă și CAPS SHIFT, iar Ctrl este focul.
    if (!run.pair?.on && (joy === "cursor" || (k === "fire" && joy !== "kempston"))) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    if (!e.repeat) send(held()[k], e.type === "keydown");
  };
  host.addEventListener("keydown", swap, true);
  host.addEventListener("keyup", swap, true);
  const CODES = { Enter: 13, Space: 32, ShiftLeft: 16, ControlLeft: 17 };
  const pads = deck(stage.parentNode, pad, { board: "zx", press: run.press, dir: (k, on) => { kempston(k, on); send(held()[k], on); }, key: (k, on) => send(CODES[k] ?? k.charCodeAt(k.length - 1), on) });
  const fit = () => emu.setZoom(zoom());
  const ro = new ResizeObserver(fit);
  ro.observe(stage);
  const JOY = { cursor: "cursor", sinclair: "Sinclair 1", sinclair2: "Sinclair 2", qaop: "O P Q A", ioqa: "I O Q A", kempston: "Kempston" };
  const names = () => t("p_arrows", { k: JOY[joy] });
  const turn = btn(names(), () => { const all = Object.keys(ARROWS).filter((k) => k !== "kempston" || !run.pair?.on); pads.lift(); live.fill(0); joy = all[(all.indexOf(joy) + 1) % all.length]; try { if (!run.duo) localStorage.setItem(memo, joy); } catch { /* fără stocare: ține până la închidere */ } turn.textContent = names(); }, { title: t("p_arrows2") });
  // O mașină abia pornită nu are încă o stare de dat.
  const now = async () => { const e = emu; await new Promise((ok) => e.onReady(ok)); return e.saveState(); };
  const packed = ({ memoryPages, ...rest }) => {
    const pages = Object.keys(memoryPages).map(Number), body = new Uint8Array(pages.length * 16384);
    pages.forEach((p, i) => body.set(memoryPages[p], i * 16384));
    return { head: { zx: { ...rest, pages } }, body };
  };
  // Altă parte este alt program, cu salvarea lui: jucătorul pornește din nou.
  const parts = run.discs > 1 && h("select.field.solo", { style: "width:auto", "aria-label": t("media"), onchange: async (e) => {
    const onend = run.onend;
    run.onend = null;
    await play({ ...run, part: +e.target.value, intro: null, join: null, onend });
  } }, Array.from({ length: run.discs }, (_, i) => h("option", { value: i, selected: i === (run.part ?? 0) }, t("p_part", { n: i + 1 }))));
  const again = (from, gate) => { emu.exit(); host.replaceChildren(); live.fill(0); emu = open(from, gate); };
  return {
    fit, deck: pads,
    // Al doilea gamepad joacă pe celălalt joystick Sinclair.
    dir2: (k, on) => (run.pair?.on ? pads.dir : (d, v) => send(ARROWS[joy === "sinclair" ? "sinclair2" : "sinclair"][d], v))(k, on),
    wake: () => emu.wake()?.catch(() => {}),
    focus: () => root()?.focus(),
    peek: (addr, n) => emu.peek(addr, n),
    screen: (f) => f(host.querySelector("canvas")),
    keep,
    controls: [turn, parts, ...keep.arm({
      btn,
      get: async () => {
        const s = await now();
        // BASIC-ul oprit cu un mesaj (BREAK, o eroare) nu este un loc din care să reiei jocul.
        return !s || (s.registers.IY === 23610 && s.registers.PC < 16384 && s.memoryPages[5][23610 - 16384] !== 255) ? null : packed(s);
      },
      restore: (s) => both(run, async () => { await emu.loadState(state(s)); alone(run, keep); }),
    }).map((b) => mark(b, "lead")), mark(btn(t("p_restart"), () => both(run, async () => { again(); alone(run, keep); })), "lead")],
    duo: {
      key, size: 8,
      mine: () => live,
      hi: () => ({ joy }),
      // Oaspetele primește alte taste decât gazda, dacă nu și-a ales deja altele.
      meet: (peer, host) => { if (!host && peer.joy === joy) { joy = joy === "sinclair2" ? "sinclair" : "sinclair2"; turn.textContent = names(); } },
      hint: () => t("duo_go", { k: names() }),
      state: async () => { const s = await now(); return s && packed(s); },
      begin: async (s, gate) => { await run.parked; again(s, gate); root()?.focus(); },
      end: () => { live.fill(0); emu.duo(null, null); emu.pace(20); emu.poke(); },
      poke: () => emu.poke(),
      pace: (ms) => emu.pace(ms),
      hash: () => emu.hash(),
    },
    close: () => { ro.disconnect(); emu.exit(); },
  };
}

/** Nucleul C64, cu ROM-urile utilizatorului puse peste cele libere. `have` spune ce a adus el. */
async function c64core() {
  const url = new URL("vendor/c64/c64.wasm", document.baseURI).href, own = await c64Roms();
  if (!own) return { url, have: {}, drop() {} };
  const [wasm, map] = await Promise.all([fetch(url).then((r) => r.arrayBuffer()), fetch("vendor/c64/roms.json").then((r) => r.json())]);
  const b = new Uint8Array(wasm), have = {};
  for (const [k, { at, from, size }] of Object.entries(map)) {
    const rom = own.subarray(from, from + size);
    if (rom.some(Boolean)) { b.set(rom, at); have[k] = true; }
  }
  const mine = URL.createObjectURL(new Blob([b], { type: "application/wasm" }));
  return { url: mine, have, drop: () => URL.revokeObjectURL(mine) };
}

/** Ce nu merge cu ROM-urile libere: dischetele ("disk") și programele în BASIC ("basic"). */
export function c64Needs({ type, data: d }, have) {
  if (type === "d64") return have.kernal && have.dos ? null : "disk";
  if (have.basic || type !== "prg" || d[0] !== 1 || d[1] !== 8) return null;
  // Un program în cod mașină are la început numai comentarii și un SYS.
  for (let i = 2, n = 0; n < 20 && d[i + 1]; n++) {
    let k = i + 4;
    while (d[k] === 32 || d[k] === 58) k++;
    if (d[k] === 0x9e) return null;
    if (d[k] !== 0x8f) return "basic";
    while (d[k]) k++;
    i = k + 1;
  }
  return null;
}

/** Ecranul C64 pentru jocul în doi: mașina înaintează numai cu tastele amândurora, câte 20 ms o dată. */
function inStep(r, live, gate) {
  // Viteza, paletele și rata sunetului ar despărți cele două mașini.
  const LOCKED = ["setDebugSpeed", "mousePosition", "setMousePortEnabled", "setSampleRate"];
  const STEP = 20, was = new Uint8Array(live.length), real = {};
  let em, ms = STEP, due = 0, waiting = false;
  const press = (i, b, on) => (i < 9 ? real[on ? "keyDown" : "keyUp"](i * 8 + b) : real[on ? "joystickPush" : "joystickRelease"](i - 8, 1 << b));
  const step = () => {
    const k = gate ? gate() : live;
    waiting = !k;
    if (!k) return false;
    for (let i = 0; i < k.length; i++) {
      for (let b = 0, d = k[i] ^ was[i]; d; b++, d >>= 1) if (d & 1) press(i, b, !!(k[i] & (1 << b)));
      was[i] = k[i];
    }
    em.tick(STEP);
    // Citirea sunetului mișcă și cipul SID, deci se face la fiecare pas, nu când o cere placa de sunet.
    r.sound = em.constructor.prototype.getSidBuffer.call(em);
    return true;
  };
  const poke = () => { if (waiting && step()) due = performance.now() + ms; };
  r.attachTo = (e) => {
    em = r.attachedEmulator = e;
    for (const k of ["keyDown", "keyUp", "joystickPush", "joystickRelease"]) real[k] = e[k].bind(e);
    const set = (i, bits, on) => { live[i] = on ? live[i] | bits : live[i] & ~bits; };
    e.keyDown = (k) => set(k >> 3, 1 << (k & 7), true);
    e.keyUp = (k) => set(k >> 3, 1 << (k & 7), false);
    e.joystickPush = (p, d) => set(8 + p, d, true);
    e.joystickRelease = (p, d) => set(8 + p, d, false);
    e.setSampleRate(44100);
    for (const k of LOCKED) e[k] = () => {};
    e.getSidBuffer = () => r.sound;
    e.onFrame = (f) => r.render(f);
    const loop = () => {
      r.animationFrameId = requestAnimationFrame(loop);
      const now = performance.now();
      if (now - due > 200) due = now;
      while (now >= due && step()) due += ms;
    };
    r.animationFrameId = requestAnimationFrame(loop);
  };
  // După întâlnire, mașina merge mai departe singură.
  return Object.assign(r, { poke, pace: (x) => { ms = x; }, free: () => { gate = null; ms = STEP; for (const k of LOCKED) delete em?.[k]; poke(); } });
}

const DIGITS = ["ZERO", "ONE", "TWO", "THREE", "FOUR", "FIVE", "SIX", "SEVEN", "EIGHT", "NINE"];
const C64_KEYS = { F1: "F1", F3: "F3", F5: "F5", F7: "F7", Escape: "RUN_STOP", Home: "CLEAR_HOME", PageUp: "RESTORE", Backspace: "INS_DEL", Enter: "RETURN", Space: "SPACE", ShiftLeft: "SHIFT_LEFT", ControlLeft: "CTRL", MetaLeft: "COMMODORE", Comma: "COMMA", Period: "PERIOD", Semicolon: "COLON", Minus: "MINUS", Equal: "PLUS", Slash: "SLASH" };

async function c64(run, stage, btn, pad, end) {
  const [{ C64Player, CanvasRenderer }, { C64_KEY }] = await Promise.all([import("./vendor/c64/player/index.js"), import("./vendor/c64/emulator/c64-keys.js")]);
  const core = await c64core();
  let player, port = 2, disc = 0;
  const load = async (n) => {
    const f = await mediaFile(run.id, n);
    return { name: f.name, type: f.name.split(".").pop().toLowerCase(), data: await bytes(f.url) };
  };
  const first = await load(0), key = keyOf(first.data, (core.have.basic ? 1 : 0) + (core.have.kernal ? 2 : 0) + (core.have.dos ? 4 : 0)), needs = c64Needs(first, core.have);
  if (needs) await new Promise((go) => stage.replaceChildren(h("div.msg.ask", h("p", t(`rom_need_${needs}`)), h("p.soft", t(desktop ? "rom_bring" : "rom_site")),
    h("div.acts", desktop && btn(t("rom_open"), async () => { await end(); window.goTo("settings"); document.getElementById("c64-roms")?.scrollIntoView({ block: "center" }); }), btn(t("rom_try"), go), btn(t("close"), end)))));
  const keep = await keeper(run, key, "c64", (s) => s.head.c64?.disc < run.discs), save = keep.save;
  let canvas, screen, fast = false, speed;
  // Tastele (65 de biți) și cele două joystickuri, așa cum pleacă la celălalt jucător.
  const live = new Uint8Array(11);
  let last = null;
  const start = async (from, gate) => {
    await player?.destroy();
    live.fill(0);
    last = null;
    fast = false;
    speed?.setAttribute("aria-pressed", "false");
    const g = from ? {} : await load(disc);
    canvas = h("canvas", { width: 384, height: 272 });
    stage.replaceChildren(canvas);
    screen = new CanvasRenderer(canvas);
    if (gate) inStep(screen, live, gate);
    player = new C64Player({ wasmUrl: core.url, gameUrl: "", gameData: g.data, gameType: g.type, gameSource: g.name, renderer: screen, audio: { workletUrl: new URL("vendor/c64/audio-worklet-processor.js", document.baseURI).href } });
    await player.start();
    // Pe o mașină abia făcută, starea se pune direct: încă o inițializare ar ține pagina pe loc peste o secundă.
    if (from) { const e = player.emulator, at = e.wasm.allocAndWrite(from.body); e.loadSnapshotData(at, from.body.length); e.wasm.free(at); }
    player.setKeyboardJoystickPort(port);
    player.setInputMode("mixed");
    // Gamepadul îl citim noi, la fel pentru toate mașinile.
    const own = player.inputHandler?.emulatorInput;
    if (own) { own.step = () => {}; own.releaseAllGamepadButtons(); own.cancelUpdate(); }
  };
  // Un program încape întreg în stare; discheta și cartușul se pun întâi în mașină.
  const whole = !["d64", "crt"].includes(first.type);
  const state = async () => ({ head: { c64: { disc } }, body: player.getSnapshot() });
  const restore = async (s) => {
    if (s.head.c64.disc !== disc) { disc = s.head.c64.disc; await start(); }
    player.emulator.loadGame({ type: "snapshot", data: s.body });
  };
  if (save) disc = save.head.c64.disc;
  try {
    await start(whole ? save : null);
    if (save && !whole) await restore(save);
  } catch (e) {
    if (!save) throw e;
    // O stare făcută de o altă versiune a emulatorului: jocul pornește de la început.
    console.warn(e);
    keep.save = null;
    await start();
  }
  const info = h("span", t("p_keys_c64", { p: port }));
  const pads = deck(stage.parentNode, pad, {
    board: "c64", press: run.press,
    dir: (k, on) => window.dispatchEvent(new KeyboardEvent(on ? "keydown" : "keyup", { code: { up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight", fire: "ControlLeft" }[k], bubbles: true })),
    key: (k, on) => { const i = C64_KEY[C64_KEYS[k] ?? (k.startsWith("Digit") ? DIGITS[+k.slice(5)] : k.slice(3))]; if (player?.emulator) player.emulator[on ? "keyDown" : "keyUp"](i); },
  });
  const turn = () => {
    port = 3 - port;
    live.fill(0, 9);
    player.setKeyboardJoystickPort(port);
    info.textContent = t("p_keys_c64", { p: port });
    other.textContent = t("p_port", { p: 3 - port });
  };
  const other = btn(t("p_port", { p: 1 }), turn), controls = [info, other];
  if (run.discs > 1) controls.push(h("select.field.solo", { style: "width:auto", "aria-label": t("media"), onchange: async (e) => { disc = +e.target.value; e.target.blur(); const g = await load(disc); await player.loadGameData(g.data, g.type, g.name); } }, Array.from({ length: run.discs }, (_, i) => h("option", { value: i }, t("p_disc", { n: i + 1 })))));
  speed = mark(btn(t("p_fast"), () => { fast = !fast; player.setFastForwardSpeed(fast ? 300 : 100); speed.setAttribute("aria-pressed", String(fast)); }, { "aria-pressed": "false" }), "solo");
  controls.push(speed, ...keep.arm({
    btn,
    restore: (s) => both(run, async () => { await restore(s); alone(run, keep); }),
    // În doi, o stare luată numai de unul îi desparte: se păstrează cea de la ultima amprentă, de acum cel mult o secundă.
    get: async () => (run.pair?.on && last) || state(),
  }).map((b) => mark(b, "lead")),
  // Cât citește de pe dischetă, mașina nu are o stare de trimis celuilalt.
  mark(btn(t("p_restart"), () => both(run, async () => { await start(); alone(run, keep); })), whole ? "lead" : "solo"));
  const wake = () => player?.audio.resume();
  const duo = {
    key, size: live.length,
    mine: () => live,
    hi: () => ({ port }),
    meet: (peer, host) => { if (!host && peer.port === port) turn(); },
    hint: () => t("duo_go", { k: t("p_keys_c64", { p: port }) }),
    state,
    begin: async (s, gate) => {
      await run.parked;
      disc = s.head.c64.disc;
      await start(s, gate);
      if (whole) return;
      // Nimic nu a mers încă: discheta sau cartușul intră în mașină, apoi starea se pune la loc.
      const g = await load(disc);
      player.emulator.loadGame({ type: g.type, data: g.data });
      player.emulator.loadGame({ type: "snapshot", data: s.body });
    },
    end: () => { live.fill(0); screen.free?.(); },
    poke: () => screen.poke?.(),
    pace: (ms) => screen.pace?.(ms),
    hash: () => { const body = player.getSnapshot(); last = { head: { c64: { disc } }, body }; return sum(body); },
  };
  stage.addEventListener("pointerdown", wake);
  // Al doilea gamepad joacă la celălalt port.
  const JOY = { up: 1, down: 2, left: 4, right: 8, fire: 16 };
  const dir2 = (k, on) => (run.pair?.on ? pads.dir(k, on) : player?.emulator?.[on ? "joystickPush" : "joystickRelease"](3 - port, JOY[k]));
  return { controls, keep, duo, wake, deck: pads, dir2, screen: (f) => f(canvas), peek: async (addr, n) => Array.from({ length: n }, (_, i) => player.ramRead(addr + i)), close: () => { core.drop(); return player?.destroy(); } };
}

const SDL = { Escape: 27, Enter: 13, Space: 32, Backspace: 8, Tab: 9, ShiftLeft: 16, ControlLeft: 17, AltLeft: 18, Comma: 188, Period: 190, Semicolon: 186, Slash: 191, Backslash: 220, Minus: 189 };
/** Commander X16 stă într-un cadru al lui, ca fiecare joc să găsească o mașină curată. */
async function x16(run, stage, btn, pad, end) {
  const files = (await bytes((await mediaFile(run.id, 0)).url)).buffer;
  let frame, off = () => {};
  const open = () => new Promise((ok, no) => {
    off();
    frame = h("iframe", { src: "x16.html", title: run.name, allow: "autoplay; gamepad; fullscreen" });
    const hear = (e) => {
      if (e.source !== frame.contentWindow || e.origin !== location.origin) return;
      const m = e.data?.x16;
      if (m === "open") { run.ear?.(frame.contentWindow); frame.contentWindow.postMessage({ files }, location.origin); }
      else if (m === "ready") { frame.focus(); ok(); }
      else if (m === "exit") end();
      else if (m) no(new Error(m));
    };
    addEventListener("message", hear);
    off = () => removeEventListener("message", hear);
    stage.replaceChildren(frame);
  });
  await open();
  const key = (k, on) => frame.contentDocument.getElementById("canvas").dispatchEvent(new frame.contentWindow.KeyboardEvent(on ? "keydown" : "keyup", { code: k[0], key: k[0], keyCode: k[1], bubbles: true }));
  const KEYS = { up: ["ArrowUp", 38], down: ["ArrowDown", 40], left: ["ArrowLeft", 37], right: ["ArrowRight", 39], fire: ["KeyX", 88], second: ["KeyZ", 90] };
  const pads = deck(stage.parentNode, pad, { board: "pc", press: run.press, second: true, dir: (k, on) => key(KEYS[k], on), key: (k, on) => key([k, SDL[k] ?? (/^F\d/.test(k) ? 111 + +k.slice(1) : k.charCodeAt(k.length - 1))], on) });
  // Imaginea lui se poate citi numai în clipa în care este desenată.
  const screen = (f) => new Promise((ok, no) => frame.contentWindow.requestAnimationFrame(() => { try { ok(f(frame.contentDocument.getElementById("canvas"))); } catch (e) { no(e); } }));
  return { deck: pads, tube: true, screen, wake: () => frame.contentWindow?.wake?.(), focus: () => { frame.focus(); frame.contentDocument?.getElementById("canvas")?.focus(); }, controls: [btn(t("p_restart"), open)], close: () => { off(); frame.remove(); } };
}

// Codurile de taste ale js-dos.
const KBD = { Escape: 256, Enter: 257, NumpadEnter: 335, Tab: 258, Backspace: 259, Insert: 260, Delete: 261, ArrowRight: 262, ArrowLeft: 263, ArrowDown: 264, ArrowUp: 265, PageUp: 266, PageDown: 267, Home: 268, End: 269, CapsLock: 280, ShiftLeft: 340, ControlLeft: 341, AltLeft: 342, ShiftRight: 344, ControlRight: 345, AltRight: 346, Space: 32, Quote: 39, Comma: 44, Minus: 45, Period: 46, Slash: 47, Semicolon: 59, Equal: 61, BracketLeft: 91, Backslash: 92, BracketRight: 93, Backquote: 96 };
const kbd = (c) => KBD[c] ?? (/^Key[A-Z]$/.test(c) ? c.charCodeAt(3) : /^Digit\d$/.test(c) ? c.charCodeAt(5) : /^F\d+$/.test(c) ? 289 + +c.slice(1) : /^Numpad\d$/.test(c) ? 320 + +c.slice(6) : 0);

const nap = (ms) => new Promise((r) => setTimeout(r, ms));
async function dos(run, stage, btn, pad, end) {
  await script("vendor/dos/emulators.js");
  const em = window.emulators;
  em.pathPrefix = new URL("vendor/dos/", document.baseURI).href;
  const src = desktop ? await dosDisks() : await fetch((await mediaFile(run.id, 0)).url);
  if (!src.ok) throw { code: "file_missing", detail: run.name };
  // Varianta DOSBox-X știe să schimbe dischetele unui set; cealaltă pornește mai repede.
  const ci = await em[run.floppies > 1 ? "dosboxXWorker" : "dosboxWorker"]([new Uint8Array(await src.arrayBuffer()), { dosboxConf: run.conf, jsdosConf: { version: "8" } }]);
  // Salvările merg pe disc la ieșire și din când în când, ca o pană de curent să nu le piardă.
  let busy = null;
  const save = () => (busy ??= (async () => { try { const z = await ci.persist(true); if (z?.length) await dosSave(z); } finally { busy = null; } })());
  const timers = [];
  if (desktop) {
    timers.push(setInterval(() => save().catch(console.warn), 60000));
    // FIN este programul pornit după joc: jocul s-a închis, deci ne întoarcem la raft.
    timers.push(setInterval(async () => { if (timers.length && /^(x:\\)?fin(\.com)?$/i.test((await ci.getRunningProgram()).trim())) { stopTimers(); end(); } }, 400));
  }
  // Pregătirea discurilor nu se vede: ecranul apare odată cu programul.
  const t0 = Date.now(), first = (await ci.getRunningProgram().catch(() => "")).trim();
  const reveal = setInterval(async () => { const p = (await ci.getRunningProgram().catch(() => "")).trim(); if (p !== first || Date.now() - t0 > 2500) { clearInterval(reveal);
    // Terminalul începe cu ecranul curat, fără mesajul de întâmpinare al motorului.
    if (run.shell) { for (const c of [67, 76, 83, 257]) { ci.sendKeyEvent(c, true); await nap(40); ci.sendKeyEvent(c, false); await nap(40); } await nap(250); }
    wait.remove(); canvas.style.visibility = ""; canvas.focus(); } }, 150);
  const stopTimers = () => timers.splice(0).forEach(clearInterval);
  const canvas = h("canvas.dos", { tabindex: 0, width: 640, height: 400 });
  const ctx = canvas.getContext("2d");
  const wait = h("p.msg.over", t("starting", { n: run.name }));
  canvas.style.visibility = "hidden";
  stage.replaceChildren(canvas, wait);
  let img = null;
  const size = (w, hh) => { canvas.width = w; canvas.height = hh; img = ctx.createImageData(w, hh); };
  size(ci.width() || 640, ci.height() || 400);
  ci.events().onFrameSize(size);
  ci.events().onFrame((rgb, rgba) => {
    if (rgba) img.data.set(rgba.subarray(0, img.data.length));
    else if (rgb) for (let i = 0, j = 0; j < img.data.length; i += 3, j += 4) { img.data[j] = rgb[i]; img.data[j + 1] = rgb[i + 1]; img.data[j + 2] = rgb[i + 2]; img.data[j + 3] = 255; }
    if (rgba) for (let j = 3; j < img.data.length; j += 4) img.data[j] = 255;
    ctx.putImageData(img, 0, 0);
  });
  // Sunetul vine în bucăți; fiecare este programată imediat după cea dinainte.
  const ac = new AudioContext();
  ac.resume().catch(() => {});
  let at = 0;
  ci.events().onSoundPush((s) => {
    if (ac.state !== "running" || !s.length) return;
    const b = ac.createBuffer(1, s.length, ci.soundFrequency());
    b.copyToChannel(s, 0);
    const n = ac.createBufferSource();
    n.buffer = b;
    n.connect(ac.destination);
    if (at < ac.currentTime || at > ac.currentTime + 0.4) at = ac.currentTime + 0.06;
    n.start(at);
    at += b.duration;
  });
  const key = (on) => (e) => {
    if (e.target.closest?.(".ctl")) return;
    const k = kbd(e.code);
    if (!k) return;
    e.preventDefault();
    if (ac.state === "suspended") ac.resume();
    if (!e.repeat) ci.sendKeyEvent(k, on);
  };
  const dn = key(true), up = key(false);
  window.addEventListener("keydown", dn);
  window.addEventListener("keyup", up);
  const PADS = { up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight", fire: "ControlLeft", second: "AltLeft" };
  const pads = deck(stage.parentNode, pad, { board: "pc", press: run.press, second: true, dir: (k, on) => ci.sendKeyEvent(kbd(PADS[k]), on), key: (k, on) => ci.sendKeyEvent(kbd(k), on) });
  // Mausul prins în joc: un ecran întreg înseamnă 640 × 400 de pași, ca la mausul de atunci.
  const rest = [0, 0];
  const pos = (e) => {
    const r = canvas.getBoundingClientRect();
    if (document.pointerLockElement === canvas) {
      rest[0] += (e.movementX * 640) / r.width;
      rest[1] += (e.movementY * 400) / r.height;
      const [x, y] = rest.map(Math.trunc);
      rest[0] -= x; rest[1] -= y;
      if (x || y) ci.sendMouseRelativeMotion(x, y);
      return;
    }
    ci.sendMouseMotion(Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)), Math.min(1, Math.max(0, (e.clientY - r.top) / r.height)));
  };
  canvas.addEventListener("pointermove", pos);
  canvas.addEventListener("pointerdown", (e) => { ac.resume(); canvas.focus(); if ((document.fullscreenElement || canvas.closest(".full")) && !document.pointerLockElement) canvas.requestPointerLock(); pos(e); ci.sendMouseButton(e.button === 2 ? 1 : 0, true); });
  canvas.addEventListener("pointerup", (e) => ci.sendMouseButton(e.button === 2 ? 1 : 0, false));
  canvas.addEventListener("contextmenu", (e) => e.preventDefault());
  canvas.focus();
  // Trece la discheta următoare din set.
  let disk = 1;
  const next = () => t("p_floppy", { n: (disk % run.floppies) + 1, t: run.floppies });
  const swap = run.floppies > 1 && btn(next(), (e) => { ci.sendBackendEvent({ type: "wc-trigger-event", event: "hand_swapimg" }); disk = (disk % run.floppies) + 1; e.currentTarget.textContent = next(); });
  return {
    deck: pads, tube: true,
    screen: (f) => f(canvas),
    wake: () => ac.state === "suspended" && ac.resume(),
    focus: () => canvas.focus(),
    controls: [run.install && h("span", t("in_run", { n: run.name })), run.floppies > 1 && swap].filter(Boolean),
    close: async () => {
      stopTimers();
      clearInterval(reveal);
      window.removeEventListener("keydown", dn);
      window.removeEventListener("keyup", up);
      try { if (desktop) { await busy; await save(); } } finally { await ac.close(); await ci.exit(); }
    },
  };
}
