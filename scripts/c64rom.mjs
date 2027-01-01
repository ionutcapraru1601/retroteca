// Nucleul C64 vine cu ROM-urile Commodore în el. Aici este făcută copia fără niciun octet din ele, cu Open ROMs în loc.
import { createHash } from "node:crypto";

/** Locul fiecărui ROM în memoria nucleului și suma celui găsit în pachet. Ordinea este cea din pachetul de ROM-uri al aplicației. */
export const PARTS = [
  ["basic", 0x1b50, 8192, "89878cea0a268734696de11c4bae593eaaa506465d2029d619c0e0cbccdfa62d"],
  ["chargen", 0x3b50, 4096, "fd0d53b8480e86163ac98998976c72cc58d5dd8eb824ed7b829774e74213b420"],
  ["kernal", 0x4b50, 8192, "83c60d47047d7beab8e5b7bf6f67f80daa088b7a6a27de0d7e016f6484042721"],
  ["dos", 0xaca0, 32768, null], // două imagini de 16 KB ale unității 1541
];

const uleb = (n) => { const r = []; do { const b = n & 127; n >>>= 7; r.push(n ? b | 128 : b); } while (n); return r; };
const sleb = (n) => { const r = []; for (;;) { const b = n & 127; n >>= 7; if ((n === 0 && !(b & 64)) || (n === -1 && b & 64)) { r.push(b); return r; } r.push(b | 128); } };
function reader(d) {
  const r = { p: 0, u() { let v = 0, s = 0, b; do { b = d[r.p++]; v |= (b & 127) << s; s += 7; } while (b & 128); return v >>> 0; }, s() { let v = 0, s = 0, b; do { b = d[r.p++]; v |= (b & 127) << s; s += 7; } while (b & 128); return b & 64 ? v | (-1 << s) : v; } };
  return r;
}

/** wasm = octeții din pachet, free = {basic, chargen, kernal}. Întoarce {clean, map, original}. */
export function swap(wasm, free) {
  const d = Buffer.from(wasm), r = reader(d), sections = [], segs = [];
  for (r.p = 8; r.p < d.length;) {
    const id = d[r.p++], n = r.u(), at = r.p;
    sections.push([id, at, n]);
    if (id === 11) {
      const k = r.u();
      sections.at(-1).push(k, r.p);
      for (let i = 0; i < k; i++) {
        if (r.u() !== 0 || d[r.p++] !== 0x41) throw new Error("c64.wasm: segment necunoscut");
        const a = r.s();
        if (d[r.p++] !== 0x0b) throw new Error("c64.wasm: segment necunoscut");
        const len = r.u();
        segs.push([a, len, r.p]);
        r.p += len;
      }
    }
    r.p = at + n;
  }
  const original = {};
  for (const [name, at, size, sha] of PARTS) {
    const b = (original[name] = Buffer.alloc(size));
    for (const [a, len, off] of segs) {
      const s = Math.max(a, at), e = Math.min(a + len, at + size);
      if (s < e) { d.copy(b, s - at, off + s - a, off + e - a); d.fill(0, off + s - a, off + e - a); }
    }
    if (sha ? createHash("sha256").update(b).digest("hex") !== sha : b.readUInt16LE(0x3ffc) !== 0xeaa0 || b.readUInt16LE(0x7ffc) !== 0xeaa0) throw new Error(`c64-ready s-a schimbat: nu mai găsesc ROM-ul ${name}`);
  }
  // Un segment întreg pentru fiecare ROM, ca interfața să le poată înlocui cu ale utilizatorului.
  const out = [d.subarray(0, 8)], map = {};
  let len = 8, from = 0;
  const push = (b) => { out.push(Buffer.from(b)); len += b.length; };
  for (const [id, at, n, k, body] of sections) {
    if (id === 12) { const x = uleb(segs.length + PARTS.length); push([12, ...uleb(x.length), ...x]); continue; }
    if (id !== 11) { push([id, ...uleb(n)]); push(d.subarray(at, at + n)); continue; }
    const extra = PARTS.map(([name, a, size]) => { const b = free[name] ?? Buffer.alloc(size); if (b.length !== size) throw new Error(`${name}: lungime greșită`); return [name, [0, 0x41, ...sleb(a), 0x0b, ...uleb(size)], b]; });
    const head = uleb(k + PARTS.length), old = d.subarray(body, at + n);
    push([11, ...uleb(head.length + old.length + extra.reduce((s, [, h, b]) => s + h.length + b.length, 0)), ...head]);
    push(old);
    for (const [name, h, b] of extra) { push(h); map[name] = { at: len, from, size: b.length }; from += b.length; push(b); }
  }
  const clean = Buffer.concat(out);
  // Nicio bucată de 12 octeți din ROM-urile originale nu a rămas (în afara celor comune cu ROM-urile libere).
  const ours = Buffer.concat(Object.values(free));
  for (const [name, b] of Object.entries(original))
    for (let i = 0; i + 12 <= b.length; i += 4) { const w = b.subarray(i, i + 12); if (new Set(w).size > 4 && clean.includes(w) && !ours.includes(w)) throw new Error(`a rămas ceva din ROM-ul ${name}, la ${i}`); }
  return { clean, map, original };
}
