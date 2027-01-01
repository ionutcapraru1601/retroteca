// Emulatoarele din interfață: ZX Spectrum (JSSpeccy), Commodore 64 (c64-ready), MS-DOS (js-dos).
import { mediaFile, bytes, c64Roms, dosDisks, dosSave, desktop, beforeClose, invoke } from "./api.js";
import { h, t, errText, fail, toast } from "./util.js";
import { keyOf, keeper } from "./saves.js";
import { follow } from "./scores.js";

const script = (src) => new Promise((ok, no) => {
  if (document.querySelector(`script[src="${src}"]`)) return ok();
  document.head.append(h("script", { src, onload: ok, onerror: () => no(new Error(src)) }));
});

// Pe Linux, unele versiuni de WebKitGTK se închid când pagina cere ecranul complet; acolo se mărește fereastra.
const ownFull = desktop && /linux/i.test(navigator.userAgent);

let stop = null;
export const playing = () => !!stop;
if (desktop) beforeClose(async () => { await stop?.(); });

/** run = {core: "zx"|"c64"|"x16"|"dos", machine, discs, name, id, conf?, keys?, score?, user?} */
export async function play(run) {
  await stop?.();
  const box = document.getElementById("play");
  // Tastele merg la joc, nu la butonul apăsat înainte; la ieșire revin la el.
  const from = document.activeElement;
  from?.blur?.();
  const stage = h("div.stage", h("p.msg", t("starting", { n: run.name })));
  const ctl = h("div.ctl", h("b", run.name));
  const pad = h("div.pad");
  box.replaceChildren(ctl, stage, pad);
  box.hidden = false;
  // Cât camera intră în ecran, jocul se încarcă nevăzut.
  box.classList.toggle("dim", !!run.intro);
  Promise.resolve(run.intro).finally(() => box.classList.remove("dim"));
  const btn = (text, onclick, attrs = {}) => h("button.btn", { type: "button", ...attrs, onclick: async (e) => { const b = e.currentTarget; await onclick(e); b.blur(); api?.focus?.(); } }, text);
  const end = async () => {
    const s = stop; stop = null;
    if (!s) return;
    document.removeEventListener("fullscreenchange", fit);
    await small();
    try { await api?.keep?.end(); await count?.stop(); await s.core?.(); } catch (e) { console.warn(e); fail(e); }
    box.hidden = true;
    box.replaceChildren();
    from?.focus?.();
    run.onend?.();
  };
  const fit = () => api?.fit?.();
  stop = Object.assign(end, { core: null });
  let api, count;
  // Pe tot ecranul, Esc ajunge la joc; ținut apăsat, iese din ecranul complet.
  let esc = 0;
  const hold = (e) => {
    if (e.key !== "Escape") return;
    if (e.type === "keyup") { clearTimeout(esc); esc = 0; } else esc ||= setTimeout(small, 1200);
  };
  const big = async () => {
    await invoke("big", { on: true });
    box.classList.add("full");
    window.addEventListener("keydown", hold, true);
    window.addEventListener("keyup", hold, true);
    const tip = h("p.tip", { onanimationend: () => tip.remove() }, t("p_esc"));
    box.append(tip);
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
    if (document.fullscreenElement) await document.exitFullscreen().catch(() => {});
    if (!box.classList.contains("full")) return;
    clearTimeout(esc); esc = 0;
    window.removeEventListener("keydown", hold, true);
    window.removeEventListener("keyup", hold, true);
    document.exitPointerLock?.();
    box.classList.remove("full");
    box.querySelector(".tip")?.remove();
    await invoke("big", { on: false }).catch(console.warn);
    fit();
  };
  if (run.full && !run.install) full().catch(console.warn);
  try {
    api = await (run.core === "zx" ? zx : run.core === "c64" ? c64 : run.core === "x16" ? x16 : dos)(run, stage, btn, pad, end);
    if (!stop) return void api.close(); // închis în timpul încărcării
    stop.core = api.close;
    if (run.score && api.peek) count = follow(run, api, api.keep?.tally);
    if (api.keep?.save) toast(t("sv_on", { r: t("p_restart") }));
    document.addEventListener("fullscreenchange", fit);
  } catch (e) {
    console.error(e);
    stage.replaceChildren(h("p.msg", { role: "alert" }, t("p_fail", { e: e?.code ? errText(e) : e?.message ?? e })));
  }
  ctl.append(...(api?.controls ?? []), btn(t("p_full"), () => (document.fullscreenElement || box.classList.contains("full") ? small() : full()).catch(console.warn)), btn(t("close"), end));
}

const DIRS = [["", "", ""], ["up", "▲", "ArrowUp"], ["", "", ""], ["left", "◀", "ArrowLeft"], ["", "", ""], ["right", "▶", "ArrowRight"], ["", "", ""], ["down", "▼", "ArrowDown"], ["", "", ""]];
function touchPad(pad, set) {
  const hold = (k, label, cls) => h("button" + (cls ?? ""), { type: "button", "aria-label": k, onpointerdown: (e) => { e.target.setPointerCapture(e.pointerId); set(k, true); }, onpointerup: () => set(k, false), onpointercancel: () => set(k, false) }, label);
  pad.replaceChildren(h("div.dir", DIRS.map(([k, l]) => (k ? hold(k, l) : h("span")))), hold("fire", "●", ".fire"));
}

// Ce taste primește jocul pentru săgeți și foc: joystick cursor, joystick Sinclair sau tastele O, P, Q, A.
const ARROWS = { cursor: { up: 55, down: 54, left: 53, right: 56, fire: 48 }, sinclair: { up: 57, down: 56, left: 54, right: 55, fire: 48 }, qaop: { up: 81, down: 65, left: 79, right: 80, fire: 32 } };

async function zx(run, stage, btn, pad) {
  await script("vendor/zx/jsspeccy.js");
  const f = await mediaFile(run.id, 0), key = keyOf(await bytes(f.url));
  const keep = await keeper(run, key, "zx", (s) => s.head.zx?.pages?.length * 16384 === s.body.length), save = keep.save;
  const host = h("div");
  stage.replaceChildren(host);
  const zoom = () => Math.max(1, Math.floor(Math.min(stage.clientWidth / 320, stage.clientHeight / 240) * 4) / 4);
  const state = ({ head: { zx: s }, body }) => ({ ...s, memoryPages: Object.fromEntries(s.pages.map((p, i) => [p, body.slice(i * 16384, (i + 1) * 16384)])) });
  const open = (from) => window.JSSpeccy(host, { autoStart: true, autoLoadTapes: !from, state: from && state(from), machine: run.machine === "zx48" ? 48 : run.machine === "zxpentagon" ? 5 : 128, openUrl: f.url, zoom: zoom(), sandbox: true, uiEnabled: false });
  let emu = open(save);
  // JSSpeccy ascultă tastele numai pe elementul lui.
  const root = () => host.querySelector("[tabindex]");
  const send = (code, on) => {
    const e = new KeyboardEvent(on ? "keydown" : "keyup", { bubbles: true });
    Object.defineProperty(e, "keyCode", { value: code });
    root()?.dispatchEvent(e);
  };
  const memo = "zxkeys:" + key;
  let joy = [localStorage.getItem(memo), run.keys].find((k) => ARROWS[k]) ?? "cursor";
  const DIR = { ArrowUp: "up", ArrowDown: "down", ArrowLeft: "left", ArrowRight: "right" };
  const swap = (e) => {
    if (!e.isTrusted || joy === "cursor" || !DIR[e.code]) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    if (!e.repeat) send(ARROWS[joy][DIR[e.code]], e.type === "keydown");
  };
  host.addEventListener("keydown", swap, true);
  host.addEventListener("keyup", swap, true);
  touchPad(pad, (k, on) => send(ARROWS[joy][k], on));
  const fit = () => emu.setZoom(zoom());
  const ro = new ResizeObserver(fit);
  ro.observe(stage);
  const names = () => t("p_arrows", { k: { cursor: "cursor", sinclair: "Sinclair", qaop: "O P Q A" }[joy] });
  const turn = btn(names(), () => { const all = Object.keys(ARROWS); joy = all[(all.indexOf(joy) + 1) % all.length]; try { localStorage.setItem(memo, joy); } catch { /* fără stocare: ține până la închidere */ } turn.textContent = names(); }, { title: t("p_arrows2") });
  const again = (from) => { emu.exit(); host.replaceChildren(); emu = open(from); };
  return {
    fit,
    focus: () => root()?.focus(),
    peek: (addr, n) => emu.peek(addr, n),
    keep,
    controls: [turn, ...keep.arm({
      btn,
      get: async () => {
        const s = await emu.saveState();
        // BASIC-ul oprit cu un mesaj (BREAK, o eroare) nu este un loc din care să reiei jocul.
        if (!s || (s.registers.IY === 23610 && s.registers.PC < 16384 && s.memoryPages[5][23610 - 16384] !== 255)) return null;
        const { memoryPages, ...rest } = s, pages = Object.keys(memoryPages).map(Number), body = new Uint8Array(pages.length * 16384);
        pages.forEach((p, i) => body.set(memoryPages[p], i * 16384));
        return { head: { zx: { ...rest, pages } }, body };
      },
      restore: async (s) => { await emu.loadState(state(s)); run.reset?.(); },
    }), btn(t("p_restart"), () => { again(); run.reset?.(); })],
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

async function c64(run, stage, btn, pad, end) {
  const { C64Player, CanvasRenderer } = await import("./vendor/c64/player/index.js");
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
  let canvas;
  const start = async (from) => {
    await player?.destroy();
    const g = from ? { name: "stare", type: "snapshot", data: from.body } : await load(disc);
    canvas = h("canvas", { width: 384, height: 272 });
    stage.replaceChildren(canvas);
    player = new C64Player({ wasmUrl: core.url, gameUrl: "", gameData: g.data, gameType: g.type, gameSource: g.name, renderer: new CanvasRenderer(canvas), audio: { workletUrl: new URL("vendor/c64/audio-worklet-processor.js", document.baseURI).href } });
    await player.start();
    player.setKeyboardJoystickPort(port);
    player.setInputMode("mixed");
  };
  // Un program încape întreg în stare; discheta și cartușul se pun întâi în mașină.
  const whole = !["d64", "crt"].includes(first.type);
  const restore = async (s) => {
    if (s.head.c64.disc !== disc) { disc = s.head.c64.disc; await start(); }
    player.emulator.loadGame({ type: "snapshot", data: s.body });
    run.reset?.();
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
  const held = { up: false, down: false, left: false, right: false, fire: false };
  touchPad(pad, (k, on) => {
    held[k] = on;
    const e = new KeyboardEvent(on ? "keydown" : "keyup", { code: { up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight", fire: "ControlLeft" }[k], bubbles: true });
    window.dispatchEvent(e);
  });
  const controls = [info, btn(t("p_port", { p: 1 }), (e) => {
    port = 3 - port;
    player.setKeyboardJoystickPort(port);
    info.textContent = t("p_keys_c64", { p: port });
    e.currentTarget.textContent = t("p_port", { p: 3 - port });
  })];
  if (run.discs > 1) controls.push(h("select.field", { style: "width:auto", "aria-label": t("media"), onchange: async (e) => { disc = +e.target.value; e.target.blur(); const g = await load(disc); await player.loadGameData(g.data, g.type, g.name); } }, Array.from({ length: run.discs }, (_, i) => h("option", { value: i }, t("p_disc", { n: i + 1 })))));
  let fast = false;
  const speed = btn(t("p_fast"), () => { fast = !fast; player.setFastForwardSpeed(fast ? 300 : 100); speed.setAttribute("aria-pressed", String(fast)); }, { "aria-pressed": "false" });
  controls.push(speed, ...keep.arm({
    btn, restore,
    get: async () => ({ head: { c64: { disc } }, body: player.getSnapshot() }),
  }), btn(t("p_restart"), async () => { await start(); run.reset?.(); fast = false; speed.setAttribute("aria-pressed", "false"); }));
  const wake = () => player?.audio.resume();
  stage.addEventListener("pointerdown", wake);
  return { controls, keep, peek: async (addr, n) => Array.from({ length: n }, (_, i) => player.ramRead(addr + i)), close: () => { core.drop(); return player?.destroy(); } };
}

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
      if (m === "open") frame.contentWindow.postMessage({ files }, location.origin);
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
  const KEYS = { up: ["ArrowUp", 38], down: ["ArrowDown", 40], left: ["ArrowLeft", 37], right: ["ArrowRight", 39], fire: ["KeyX", 88] };
  touchPad(pad, (k, on) => key(KEYS[k], on));
  return { focus: () => { frame.focus(); frame.contentDocument?.getElementById("canvas")?.focus(); }, controls: [btn(t("p_restart"), open)], close: () => { off(); frame.remove(); } };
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
