// Apelarea dinaintea BBS-ului: un program de terminal dă comanda ATDT, iar modemul formează numărul și negociază, ca pe vremuri.
// Sunetele se fac pe loc, cu Web Audio. Browserul le lasă numai după ce vizitatorul a apăsat ceva; până atunci apelul merge mut.
import { h, t } from "./util.js";

const DTMF = { 1: [697, 1209], 2: [697, 1336], 3: [697, 1477], 4: [770, 1209], 5: [770, 1336], 6: [770, 1477], 7: [852, 1209], 8: [852, 1336], 9: [852, 1477], 0: [941, 1336] };
const NUMBER = "19946400", TONE = 2.9, DIAL = 3.6, RING = 5.1, SHAKE = 6.5, END = 10.6;

/** Toate sunetele apelului, așezate față de clipa `t0`. Ce a trecut deja se sare, ca sunetul pornit mai târziu să cadă la locul lui. */
function score(ac, out, t0) {
  const voice = (from, dur, vol, nodes) => {
    const a = Math.max(t0 + from, ac.currentTime + 0.01), b = t0 + from + dur;
    if (b - a < 0.02) return;
    const g = new GainNode(ac, { gain: 0 });
    g.gain.setValueAtTime(0, a);
    g.gain.linearRampToValueAtTime(vol, a + 0.008);
    g.gain.setValueAtTime(vol, b - 0.008);
    g.gain.linearRampToValueAtTime(0, b);
    g.connect(out);
    for (const n of nodes(g)) { n.start(a); n.stop(b); }
  };
  const tone = (from, dur, vol, ...hz) => voice(from, dur, vol, (g) => hz.map((frequency) => { const o = new OscillatorNode(ac, { frequency }); o.connect(g); return o; }));
  // Biți trimiși prin schimbarea înălțimii sunetului.
  const warble = (from, dur, vol, mid, shift, rate) => voice(from, dur, vol, (g) => {
    const o = new OscillatorNode(ac, { frequency: mid }), bits = new OscillatorNode(ac, { type: "square", frequency: rate }), depth = new GainNode(ac, { gain: shift });
    bits.connect(depth).connect(o.frequency);
    o.connect(g);
    return [o, bits];
  });
  const hiss = new AudioBuffer({ length: ac.sampleRate, sampleRate: ac.sampleRate }), d = hiss.getChannelData(0);
  for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
  const noise = (from, dur, vol, frequency, Q) => voice(from, dur, vol, (g) => {
    const s = new AudioBufferSourceNode(ac, { buffer: hiss, loop: true });
    s.connect(new BiquadFilterNode(ac, { type: "bandpass", frequency, Q })).connect(g);
    return [s];
  });
  tone(TONE, DIAL - TONE - 0.1, 0.3, 425);
  [...NUMBER].forEach((n, i) => tone(DIAL + i * 0.15, 0.1, 0.25, ...DTMF[n]));
  tone(RING, 1, 0.25, 425);
  noise(RING, END - RING, 0.02, 1500, 0.5);
  // Tonul de răspuns, cu faza întoarsă la jumătate, apoi cele două modemuri se măsoară unul pe altul.
  tone(SHAKE, 0.45, 0.3, 2100);
  tone(SHAKE + 0.45, 0.45, 0.3, 2100);
  tone(SHAKE + 1, 0.2, 0.2, 1375, 2002);
  tone(SHAKE + 1.2, 0.2, 0.2, 1529, 2225);
  warble(SHAKE + 1.45, 0.35, 0.28, 1080, 100, 150);
  warble(SHAKE + 1.8, 0.35, 0.28, 1750, 100, 150);
  tone(SHAKE + 2.2, 0.3, 0.18, 1200, 2400);
  noise(SHAKE + 2.5, 0.55, 0.9, 1800, 0.8);
  tone(SHAKE + 2.5, 0.55, 0.1, 1800);
  noise(SHAKE + 3.1, 0.75, 1.1, 1700, 0.5);
  noise(SHAKE + 3.85, 0.2, 0.5, 2400, 1.5);
}

/**
 * Apelul pe ecranul `term`. `full` cere ecranul complet la prima apăsare.
 * Întoarce {done, key, stop, control}: `done` se împlinește la CONNECT, `key` se cheamă la orice tastă sau atingere.
 */
export function modem(term, cols, full) {
  const t0 = performance.now(), timers = [], wide = cols >= 80, still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  let finish, over = false, ac, ready = false, want = true;
  const done = new Promise((ok) => { finish = ok; });
  try { want = localStorage.getItem("bbs-sunet") !== "nu"; } catch { /* fără stocare: sunetul rămâne pornit */ }

  const quiet = () => { const a = ac; ac = null; ready = false; a?.close().catch(() => {}); };
  const sound = () => {
    if (!want || ac || over) return;
    try { ac = new AudioContext(); } catch { return; }
    const mine = ac, start = () => {
      if (mine !== ac || ready || mine.state !== "running") return;
      ready = true;
      // Linia telefonică lasă să treacă numai mijlocul sunetului.
      const low = new BiquadFilterNode(mine, { type: "highpass", frequency: 300 }), high = new BiquadFilterNode(mine, { type: "lowpass", frequency: 3400 });
      low.connect(high).connect(new GainNode(mine, { gain: 0.22 })).connect(mine.destination);
      score(mine, low, mine.currentTime - (performance.now() - t0) / 1000);
      hint();
    };
    mine.onstatechange = start;
    start();
  };
  const control = h("button.btn", { type: "button", onclick: () => {
    want = !want;
    try { localStorage.setItem("bbs-sunet", want ? "da" : "nu"); } catch { /* fără stocare */ }
    want ? sound() : quiet();
    ac?.resume().catch(() => {});
    label();
    hint();
    term.focus();
  } });
  const label = () => { control.textContent = t(want ? "m_on" : "m_off"); control.setAttribute("aria-pressed", String(want)); };

  const put = (s) => { if (!over) term.write(s); };
  const at = (sec, f) => timers.push(setTimeout(() => { if (!over) f(); }, Math.max(0, sec * 1000 - (performance.now() - t0))));
  const row = (y, s) => put(`\x1b7\x1b[${y};1H\x1b[2K${s}\x1b8`);
  const hint = () => row(24, `\x1b[93m${t(full ? "m_full" : want && !ready ? "m_tap" : "m_skip")}\x1b[0m`);
  const lit = new Set(["MR", "TR"]);
  const lamps = (...on) => { on.forEach((x) => lit.add(x)); row(22, ["HS", "AA", "CD", "OH", "RD", "SD", "TR", "MR"].map((x) => `${lit.has(x) ? "\x1b[91m■" : "\x1b[31m·"}\x1b[37m${x}`).join(wide ? "   " : "  ") + "\x1b[0m"); };
  const type = (from, s) => [...s].forEach((c, i) => at(from + i * 0.06, () => put(c)));

  const bar = wide ? " RetroLab Terminal 1.0   COM1   57600 8N1   ANSI-BBS" : " RetroLab Terminal   57600 8N1";
  put(`\x1b[2J\x1b[H\x1b[44;97m${bar.padEnd(cols)}\x1b[0m\r\n\r\n`);
  lamps();
  label();
  hint();
  sound();
  type(0.5, "ATZ");
  at(0.8, () => put("\r\n"));
  at(1.1, () => put("\x1b[92mOK\x1b[0m\r\n\r\n"));
  type(1.5, "ATDT bbs.retrolab.ro");
  at(TONE, () => { put("\r\n"); lamps("OH", "SD"); });
  at(RING, () => put("\r\n\x1b[93mRINGING\x1b[0m\r\n\r\n"));
  at(SHAKE, () => lamps("HS", "RD"));
  // Cât negociază modemurile, linia se vede fierbând.
  if (!still) for (let x = SHAKE + 0.1; x < END - 0.3; x += 0.1) at(x, () => put(`\r\x1b[36m${Array.from({ length: Math.min(cols - 2, 38) }, () => "·░▒▓█"[Math.floor(Math.random() * 5 * Math.min(1, (x - SHAKE) / 2.6))]).join("")}\x1b[0m`));
  at(END - 0.2, () => { put(`\r\x1b[2K\x1b[97mCONNECT 57600${wide ? "/ARQ/V90/LAPM/V42BIS" : "/ARQ/V90"}\x1b[0m\r\n`); lamps("CD"); });
  at(END + 0.5, () => stop());

  const stop = () => { if (over) return; over = true; timers.forEach(clearTimeout); quiet(); control.remove(); finish(); };
  /** Prima apăsare dă drumul la sunet; următoarea sare peste apel. */
  const key = () => {
    const first = full || (want && !ready);
    full = false;
    if (want && !ready) { sound(); ac?.resume().catch(() => {}); }
    if (first) hint(); else stop();
  };
  return { done, key, stop, control };
}
