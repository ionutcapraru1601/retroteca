// Jocul pornește de unde a rămas: starea întreagă a mașinii se păstrează singură la ieșire și din când în când.
// Lângă ea stă salvarea făcută de jucător. Aplicația le ține pe disc, site-ul la cont, iar fără cont rămân în browser.
import { desktop, savePut, saveGet } from "./api.js";
import { t, toast, fail } from "./util.js";

/** Cheia jocului vine din conținutul lui: aceeași în aplicație și pe site. `salt` desparte mașinile care nu își pot citi salvările. */
export function keyOf(b, salt = 0) {
  const s = [0x9e3779b9, 0x243f6a88, 0xb7e15162 ^ salt, b.length >>> 0];
  for (let i = 0; i < b.length; i++) {
    const k = i & 3;
    s[k] = Math.imul(s[k] ^ b[i], 0x01000193) >>> 0;
    s[(k + 1) & 3] = (s[(k + 1) & 3] + ((s[k] << 13) | (s[k] >>> 19))) >>> 0;
  }
  for (let r = 0; r < 8; r++) s[r & 3] = (Math.imul(s[r & 3] ^ (s[(r + 3) & 3] >>> 15), 0x85ebca6b) ^ s[(r + 1) & 3]) >>> 0;
  return s.map((x) => x.toString(16).padStart(8, "0")).join("");
}

const through = async (b, s) => new Uint8Array(await new Response(new Blob([b]).stream().pipeThrough(s)).arrayBuffer());

/** Fișierul: „RTSV”, ora Unix (u32), apoi gzip peste [lungimea antetului][antet JSON][octeții stării]. */
export async function pack(head, body, at = Math.floor(Date.now() / 1000)) {
  const j = new TextEncoder().encode(JSON.stringify(head)), raw = new Uint8Array(4 + j.length + body.length);
  new DataView(raw.buffer).setUint32(0, j.length, true);
  raw.set(j, 4);
  raw.set(body, 4 + j.length);
  const z = await through(raw, new CompressionStream("gzip")), out = new Uint8Array(8 + z.length);
  out.set([82, 84, 83, 86]);
  new DataView(out.buffer).setUint32(4, at, true);
  out.set(z, 8);
  return out;
}
export async function unpack(f) {
  const raw = await through(f.subarray(8), new DecompressionStream("gzip")), n = new DataView(raw.buffer).getUint32(0, true);
  return { at: when(f), head: JSON.parse(new TextDecoder().decode(raw.subarray(4, 4 + n))), body: raw.slice(4 + n) };
}
const ok = (f) => f?.length > 8 && f[0] === 82 && f[1] === 84 && f[2] === 83 && f[3] === 86;
const when = (f) => new DataView(f.buffer, f.byteOffset).getUint32(4, true);

// Browserul are o bază mică, a lui: salvările celor fără cont și capturile de ecran.
export const local = (mode, f, store = "saves") => new Promise((done, no) => {
  const o = indexedDB.open("retroteca", 2);
  o.onupgradeneeded = () => { for (const s of ["saves", "shots"]) if (!o.result.objectStoreNames.contains(s)) o.result.createObjectStore(s); };
  o.onerror = () => no(o.error);
  o.onsuccess = () => { const tx = o.result.transaction(store, mode), r = f(tx.objectStore(store)); tx.oncomplete = () => { o.result.close(); done(r.result); }; tx.onerror = tx.onabort = () => { o.result.close(); no(tx.error); }; };
});

async function get(key, user) {
  if (desktop) return saveGet(key);
  const all = (await Promise.all([local("readonly", (s) => s.get(key)).catch(() => null), user ? saveGet(key) : null])).filter(ok);
  return all.sort((a, b) => when(b) - when(a))[0] ?? null;
}
async function put(key, f, user) {
  // Fără internet, salvarea așteaptă în browser.
  if (desktop || user) { try { return await savePut(key, f); } catch (e) { if (desktop) throw e; } }
  await local("readwrite", (s) => s.put(f, key));
}

// Salvarea de la ieșire se scrie după ce jocul a dispărut de pe ecran; o pornire imediată o așteaptă.
const writing = new Map();
const twin = (key) => key.slice(16) + key.slice(0, 16);
const EVERY = 90000;

/** Salvările unui joc. `save` este starea din care se pornește (cea mai nouă) sau null. */
export async function keeper(run, key, core, fits = () => true) {
  await writing.get(key);
  const read = async (k) => {
    const f = await get(k, run.user).catch(() => null), s = ok(f) ? await unpack(f).catch(() => null) : null;
    return s?.head.core === core && fits(s) ? s : null;
  };
  let [auto, mine] = await Promise.all([read(key), read(twin(key))]);
  let take, timer, busy = false, mute = false;
  const grab = async () => { const s = await take(); return s && { head: { ...s.head, core, tally: run.tally?.() }, body: s.body }; };
  const write = async (k, s) => { const f = await pack(s.head, s.body); await put(k, f, run.user); return { at: when(f), ...s }; };
  const now = async () => {
    if (busy || !take || mute) return;
    busy = true;
    try { const s = await grab(); if (s) await write(key, s); } catch (e) { console.warn(e); } finally { busy = false; }
  };
  // Ecranul ascuns poate fi închis oricând de telefon sau de browser.
  const away = () => { if (document.hidden) now(); };
  return {
    save: !mine || (auto && auto.at >= mine.at) ? auto : mine,
    /** Scorul numărat până la salvare; o salvare făcută de jucător nu îl duce mai departe. */
    get tally() { return this.save && this.save === auto ? auto.head.tally : null; },
    /** Butoanele „Salvează” și „Revino”. get() dă {head, body} sau null, cât se încarcă banda; restore(salvare) o pune la loc. */
    arm({ btn, get, restore }) {
      take = get;
      timer = setInterval(now, EVERY);
      document.addEventListener("visibilitychange", away);
      const back = btn(t("sv_back"), () => restore(mine).catch(fail), { disabled: !mine });
      const save = btn(t("sv_save"), async () => {
        save.disabled = true;
        try {
          const s = await grab();
          if (!s) return toast(t("sv_tape"));
          mine = await write(twin(key), s);
          back.disabled = false;
          toast(t(desktop || run.user ? "sv_ok" : "sv_ok_here", { b: t("sv_back") }));
        } catch (e) { fail(e); } finally { save.disabled = false; }
      });
      return [save, back];
    },
    /** Oaspetele joacă pe starea altuia: a lui se păstrează cum era înainte de întâlnire. */
    async guest(on) { const last = on ? now() : null; mute = on; await last; },
    /** La ieșire: starea se ia acum, scrierea continuă în spate. */
    async end() {
      clearInterval(timer);
      document.removeEventListener("visibilitychange", away);
      const s = take && !mute && (await grab().catch(() => null));
      take = null;
      if (!s) return;
      const w = write(key, s).catch(fail).finally(() => writing.get(key) === w && writing.delete(key));
      writing.set(key, w);
      // Aplicația se poate închide îndată după joc.
      if (desktop) await w;
    },
  };
}
