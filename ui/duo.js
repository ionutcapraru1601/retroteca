// Jocul în doi prin internet. Cele două calculatoare rulează același joc, pornit din aceeași stare, cadru cu cadru;
// între ele trec numai tastele. Fiecare cadru așteaptă tastele celuilalt, deci nimeni nu vede altceva.
import { desktop, duoUrl, SITE } from "./api.js";
import { h, t, toast, dialog } from "./util.js";
import { pack, unpack } from "./saves.js";

const KEYS = 1, HASH = 2, STATE = 3, READY = 4, DELAY = 5, PING = 6, PONG = 7;
const FRAME = 20, CHECK = 50, LEAST = 2, MOST = 15;
const nap = (ms) => new Promise((r) => setTimeout(r, ms));
const clamp = (x, a, b) => Math.min(b, Math.max(a, x));

/**
 * Legătura dintre cei doi. `core` este mașina: {key, size, state(), begin(stare, gate), end(), poke(), pace(ms), hash(), mine(), hi()}.
 * `tell(ce, valoare)` anunță: code, sync, on, stall, end.
 */
export function link(core, code, tell) {
  const ws = new WebSocket(duoUrl), host = !code;
  ws.binaryType = "arraybuffer";
  let over = false, running = false, epoch = 0, n = 0, total = 0, sent = 0, delay = 4, rtt = 0, pings = 0, trips = [];
  let mine = new Map(), theirs = new Map(), out = [], hashes = new Map(), ready = [false, false], peer = null;
  let stalled = 0, late = 0, margin = Infinity, since = 0, drift = [], heard = performance.now();

  const text = (v) => ws.readyState === 1 && ws.send(JSON.stringify(v));
  const bin = (kind, body = [], ...u32) => {
    if (ws.readyState !== 1) return;
    const b = new Uint8Array(2 + 4 * u32.length + body.length), d = new DataView(b.buffer);
    b[0] = kind; b[1] = epoch;
    u32.forEach((v, i) => d.setUint32(2 + 4 * i, v, true));
    b.set(body, 2 + 4 * u32.length);
    ws.send(b);
  };
  const end = (why) => {
    if (over) return;
    over = true; running = false;
    clearInterval(beat);
    ws.close();
    core.end();
    tell("end", why);
  };

  // ---------- Cadrele ----------
  const flush = () => {
    if (!out.length) return;
    const b = new Uint8Array(out.length * core.size);
    out.forEach((k, i) => b.set(k, i * core.size));
    bin(KEYS, b, sent - out.length, n);
    out = [];
  };
  /** Tastele amândurora pentru cadrul următor; null = ale celuilalt nu au ajuns. */
  const gate = () => {
    if (!running) return null;
    const now = performance.now();
    while (sent <= n + delay) { const k = core.mine().slice(); mine.set(sent++, k); out.push(k); }
    const a = mine.get(n), b = theirs.get(n);
    if (out.length > 1 || !b) flush();
    if (!b) { stalled ||= now; return null; }
    if (stalled) {
      if (now - stalled > 12) late++;
      if (now - stalled > 1500) tell("on", rtt);
      stalled = 0;
    }
    margin = Math.min(margin, theirs.size);
    mine.delete(n); theirs.delete(n);
    // Amprenta se cere aici, înaintea cadrului, ca amândoi să o ia în aceeași clipă a jocului.
    if (n && n % CHECK === 0) { const at = n, e = epoch; Promise.resolve(core.hash()).then((v) => e === epoch && running && (host ? compare(at, v, 0) : bin(HASH, [], at, v))); }
    n++; total++;
    return a.map((v, i) => v | b[i]);
  };
  const compare = (at, v, who) => {
    const two = hashes.get(at) ?? [];
    two[who] = v;
    hashes.set(at, two);
    if (two[0] === undefined || two[1] === undefined) return;
    hashes.delete(at);
    if (two[0] === two[1]) return;
    // Mașinile nu mai sunt la fel: gazda trimite din nou starea ei.
    console.warn("jocul în doi: stări diferite la cadrul", at);
    const now = performance.now();
    drift = [...drift.filter((x) => now - x < 60000), now];
    drift.length > 4 ? (text({ bye: "diff" }), end("diff")) : sync();
  };

  // ---------- Pornirea din aceeași stare ----------
  const fresh = (e) => { epoch = e; n = sent = 0; mine = new Map(); theirs = new Map(); hashes = new Map(); out = []; ready = [false, false]; stalled = late = 0; margin = Infinity; since = performance.now(); };
  const go = () => { if (ready[0] && ready[1] && !over && !running) { running = true; since = performance.now(); tell("on", rtt); core.poke(); } };
  // Mașinile se pun în funcțiune pe rând, chiar dacă vine repede încă o stare.
  let line = Promise.resolve();
  const load = (s) => (line = line.then(async () => {
    const e = epoch;
    if (over) return;
    await core.begin(s, gate);
    if (over) return core.end();
    if (e !== epoch) return;
    ready[0] = true;
    bin(READY);
    go();
  }));
  async function sync() {
    running = false;
    tell("sync");
    let s;
    while (!(s = await core.state())) { await nap(400); if (over) return; }
    const f = await pack(s.head, s.body);
    if (over) return;
    fresh((epoch + 1) & 255);
    bin(STATE, f);
    await load(s);
  }
  const lost = (e) => { console.warn(e); end("lost"); };

  ws.onopen = () => text(host ? { join: "" } : { join: code });
  ws.onclose = () => end(peer ? "lost" : "net");
  ws.onmessage = ({ data }) => {
    heard = performance.now();
    if (typeof data === "string") {
      const m = JSON.parse(data);
      if (m.code) tell("code", m.code);
      else if (m.err) end(m.err);
      else if (m.peer) { peer = {}; tell("sync"); text({ hi: { v: 1, key: core.key, ...core.hi() } }); ping(); }
      else if (m.bye) end(m.bye === true ? "bye" : m.bye);
      else if (m.wait) tell("sync");
      else if (m.hi) {
        if (m.hi.v !== 1 || m.hi.key !== core.key) { text({ bye: "diff" }); return end("diff"); }
        peer = m.hi;
        core.meet(peer, host);
        start();
      }
      return;
    }
    const b = new Uint8Array(data), d = new DataView(data);
    if (b[0] === PING) { b[0] = PONG; ws.send(b); }
    else if (b[0] === PONG) { trips = [...trips.slice(-4), performance.now() - d.getFloat64(2, true)]; pings++; rtt = Math.min(...trips); start(); }
    else if (b[0] === STATE && !host) { running = false; tell("sync"); fresh(b[1]); const e = epoch; unpack(b.slice(2)).then((s) => e === epoch && load(s)).catch(lost); }
    else if (b[1] !== epoch) return;
    else if (b[0] === READY) { ready[1] = true; go(); }
    else if (b[0] === DELAY) delay = clamp(delay + b[2] - 16, LEAST, MOST);
    else if (b[0] === HASH && host) compare(d.getUint32(2, true), d.getUint32(6, true), 1);
    else if (b[0] === KEYS) {
      const first = d.getUint32(2, true), at = d.getUint32(6, true);
      for (let i = 10, k = first; i + core.size <= b.length; i += core.size, k++) if (k >= n && k < n + 500) theirs.set(k, b.slice(i, i + core.size));
      // Cine a luat-o înainte încetinește puțin, ca să nu se oprească tot timpul.
      const lead = n - (at + rtt / 2 / FRAME);
      core.pace(FRAME * (1 + clamp(lead - 1, 0, 6) * 0.01));
      core.poke();
    }
  };
  let begun = false;
  const start = () => { if (begun || !peer?.key || pings < 4) return; begun = true; delay = clamp(Math.ceil(rtt / 2 / FRAME) + 2, LEAST, MOST); if (host) sync().catch(lost); };
  const ping = () => { const b = new Uint8Array(10); b[0] = PING; new DataView(b.buffer).setFloat64(2, performance.now(), true); if (ws.readyState === 1) ws.send(b); };
  let turn = 0;
  const beat = setInterval(() => {
    if (!peer) return;
    const now = performance.now();
    if (pings < 6 || ++turn % 8 === 0) ping();
    if (now - heard > 20000) return end("lost");
    if (!running || now - since < 1000) { late = 0; return; }
    if (stalled && now - stalled > 1500) tell("stall");
    // Tastele celuilalt ajung târziu: îi cerem să le trimită mai devreme; dacă tot prisosesc, mai aproape de clipa apăsării.
    if (late > 1) { bin(DELAY, [17]); late = 0; margin = Infinity; since = now - 500; }
    else if (turn % 12 === 0) { if (margin > 3 && margin < Infinity) bin(DELAY, [16 - Math.ceil((margin - 3) / 2)]); margin = Infinity; }
    if (turn % 8 === 0 && !stalled) tell("on", rtt);
  }, 250);

  return { host, leave: () => end("me"), again: (f) => (async () => { running = false; tell("sync"); text({ wait: 1 }); await f(); if (!over) await sync(); })().catch(lost), get stats() { return { n, total, sent, delay, rtt, epoch, running, drift: drift.length, buffered: theirs.size }; } };
}

// ---------- Ce vede jucătorul ----------

/** Butonul „În doi” și starea legăturii. `hooks`: start(rol), stop(). */
export function duo(run, api, btn, hooks) {
  const core = api.duo;
  let l = null, shut = null, say = null, met = false;
  const chip = h("span.duo", { role: "status", hidden: true });
  const open = btn(t("duo"), () => (l ? l.leave() : invite()));
  const label = (s) => { chip.textContent = s; chip.hidden = !s; };
  const connect = (code) => {
    if (l) return;
    met = false;
    open.textContent = t("duo_leave");
    label(t(code ? "duo_sync" : "duo_wait"));
    l = link(core, code, (what, v) => {
      if (what === "code") say?.(v);
      else if (what === "sync") { shut?.(); if (!met) { met = true; run.duo = true; hooks.start(l?.host ?? !code); } label(t("duo_sync")); }
      else if (what === "on") { label(t("duo_on", { ms: Math.round(v) })); if (l && !l.told) { l.told = true; toast(core.hint()); } }
      else if (what === "stall") label(t("duo_stall"));
      else {
        shut?.();
        l = null;
        label("");
        open.textContent = t("duo");
        if (met) hooks.stop();
        if (v !== "me") toast(t("duo_" + v));
      }
    });
    window.__duo = l;
  };
  const invite = () => dialog(t("duo_t"), (close) => {
    const box = h("div.duo-box");
    shut = () => { shut = say = null; close(); };
    const cancel = h("button.btn", { type: "button", onclick: () => { l?.leave(); shut?.(); } }, t("cancel"));
    const field = h("input.field", { maxlength: 5, autocomplete: "off", autocapitalize: "characters", spellcheck: "false", "aria-label": t("duo_have"), placeholder: "•••••" });
    const join = (e) => { e.preventDefault(); const c = field.value.trim(); if (c.length !== 5) return field.focus(); const go = shut; go(); connect(c); };
    const make = () => {
      say = (code) => {
        const url = !desktop && run.site ? `${SITE}/joc/${run.id}?doi=${code}` : "", copy = url && h("button.btn", { type: "button", onclick: async () => { await navigator.clipboard.writeText(url).catch(() => {}); copy.textContent = t("duo_copied"); } }, t("duo_copy"));
        box.replaceChildren(h("p", t("duo_give")), h("p.code", code), ...(url ? [h("p.soft", t("duo_link")), h("p.link", url)] : []), h("p.soft", t("duo_wait")), h("div.acts", cancel, copy));
      };
      box.replaceChildren(h("p.soft", t("duo_wait")), h("div.acts", cancel));
      connect("");
    };
    box.append(h("p", t("duo_d")), h("button.btn.main", { type: "button", onclick: make }, t("duo_new")), h("form.row", { onsubmit: join }, h("label", t("duo_have")), field, h("button.btn", { type: "submit" }, t("duo_join"))), h("div.acts", cancel));
    return box;
  }).then(() => { if (shut) { shut = say = null; if (!met) l?.leave(); } });
  if (run.join) connect(run.join);
  return { controls: [chip, open], leave: () => l?.leave(), again: (f) => (l ? l.again(f) : f()), get on() { return !!l && met; } };
}
