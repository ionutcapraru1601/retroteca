// Asamblor mic pentru 6502, cât îi trebuie jocurilor din catalog.
//   node scripts/asm6502.mjs catalog/src/stele.asm catalog/files/stele.prg
// Directive: .org .byte .word .fill .text (coduri de ecran) .pix (un pixel pe caracter) .mc (doi biți pe caracter).
import { readFileSync, writeFileSync } from "node:fs";

const MODES = ["imp", "imm", "zp", "zpx", "zpy", "abs", "abx", "aby", "ind", "izx", "izy", "rel"];
// Codurile în ordinea de mai sus; „--” = nu există.
const OPS = Object.fromEntries(`
adc -- 69 65 75 -- 6d 7d 79 -- 61 71 --
and -- 29 25 35 -- 2d 3d 39 -- 21 31 --
asl 0a -- 06 16 -- 0e 1e -- -- -- -- --
bit -- -- 24 -- -- 2c -- -- -- -- -- --
cmp -- c9 c5 d5 -- cd dd d9 -- c1 d1 --
cpx -- e0 e4 -- -- ec -- -- -- -- -- --
cpy -- c0 c4 -- -- cc -- -- -- -- -- --
dec -- -- c6 d6 -- ce de -- -- -- -- --
eor -- 49 45 55 -- 4d 5d 59 -- 41 51 --
inc -- -- e6 f6 -- ee fe -- -- -- -- --
jmp -- -- -- -- -- 4c -- -- 6c -- -- --
jsr -- -- -- -- -- 20 -- -- -- -- -- --
lda -- a9 a5 b5 -- ad bd b9 -- a1 b1 --
ldx -- a2 a6 -- b6 ae -- be -- -- -- --
ldy -- a0 a4 b4 -- ac bc -- -- -- -- --
lsr 4a -- 46 56 -- 4e 5e -- -- -- -- --
ora -- 09 05 15 -- 0d 1d 19 -- 01 11 --
rol 2a -- 26 36 -- 2e 3e -- -- -- -- --
ror 6a -- 66 76 -- 6e 7e -- -- -- -- --
sbc -- e9 e5 f5 -- ed fd f9 -- e1 f1 --
sta -- -- 85 95 -- 8d 9d 99 -- 81 91 --
stx -- -- 86 -- 96 8e -- -- -- -- -- --
sty -- -- 84 94 -- 8c -- -- -- -- -- --`.trim().split("\n").map((l) => { const [n, ...c] = l.split(" "); return [n, Object.fromEntries(c.map((x, i) => [MODES[i], x]).filter((x) => x[1] !== "--").map(([m, x]) => [m, parseInt(x, 16)]))]; }));
for (const [n, c] of Object.entries({ bpl: 0x10, bmi: 0x30, bvc: 0x50, bvs: 0x70, bcc: 0x90, bcs: 0xb0, bne: 0xd0, beq: 0xf0 })) OPS[n] = { rel: c };
for (const [n, c] of Object.entries({ clc: 0x18, sec: 0x38, cli: 0x58, sei: 0x78, cld: 0xd8, tax: 0xaa, txa: 0x8a, tay: 0xa8, tya: 0x98, tsx: 0xba, txs: 0x9a, inx: 0xe8, iny: 0xc8, dex: 0xca, dey: 0x88, pha: 0x48, pla: 0x68, php: 0x08, plp: 0x28, rts: 0x60, rti: 0x40, nop: 0xea })) OPS[n] = { imp: c };

export const screen = (c) => { const n = c.charCodeAt(0); return n >= 64 && n < 96 ? n - 64 : n; };
/** Împarte la virgulele din afara ghilimelelor. */
const parts = (s) => s.match(/("[^"]*"|'.'|[^,"])+/g)?.map((x) => x.trim()) ?? [];

export function assemble(source) {
  const sym = {}, wide = new Set(), lines = source.split(/\r?\n/).map((raw, i) => ({ n: i + 1, text: raw.replace(/;(?=(?:[^"]*"[^"]*")*[^"]*$).*/, "").trimEnd() }));
  let out, pc, pass;
  const fail = (l, m) => { throw new Error(`rândul ${l.n}: ${m}: ${l.text.trim()}`); };
  const value = (s, l) => {
    let known = true;
    const js = s.replace(/'(.)'/g, (_, c) => c.charCodeAt(0)).replace(/\$([0-9a-f]+)/gi, "0x$1").replace(/%([01]+)/g, "0b$1").replace(/\*(?=\s*([-+]|$))/g, () => pc)
      .replace(/\b[a-z_][a-z0-9_]*\b/gi, (w) => { if (/^0[xb]/i.test(w)) return w; if (w in sym) return sym[w]; known = false; return 0; });
    if (!known && pass === 2) fail(l, "nume necunoscut");
    const lo = /^[<>]/.exec(js)?.[0], body = lo ? js.slice(1) : js;
    if (!/^[\s0-9a-fxb+\-*/&|()]+$/i.test(body)) fail(l, "expresie greșită");
    const v = Math.trunc(Function(`"use strict";return (${body})`)());
    return { v: lo === "<" ? v & 255 : lo === ">" ? (v >> 8) & 255 : v, known };
  };
  const put = (...b) => { for (const x of b) { if (pass === 2) out.push([pc, x & 255]); pc++; } };
  for (pass = 1; pass <= 2; pass++) {
    out = []; pc = 0;
    for (const l of lines) {
      let s = l.text.trim(), m;
      if ((m = /^([a-z_]\w*)\s*=\s*(.+)$/i.exec(s))) { sym[m[1]] = value(m[2], l).v; continue; }
      if ((m = /^([a-z_]\w*):\s*/i.exec(s))) { if (pass === 1 && m[1] in sym) fail(l, "nume dublu"); sym[m[1]] = pc; s = s.slice(m[0].length); }
      if (!s) continue;
      const [, op, arg] = /^(\S+)\s*(.*)$/.exec(s);
      if (op[0] === ".") {
        if (op === ".org") { pc = value(arg, l).v; continue; }
        if (op === ".fill") { const [n, v] = parts(arg); put(...Array(value(n, l).v).fill(v ? value(v, l).v : 0)); continue; }
        if (op === ".pix" || op === ".mc") { const t = arg.slice(1, -1), k = op === ".pix" ? 8 : 4; for (let i = 0; i < t.length; i += k) put([...t.slice(i, i + k)].reduce((a, c) => (k === 8 ? a * 2 + (c !== "." ? 1 : 0) : a * 4 + (c === "." ? 0 : +c)), 0)); continue; }
        for (const p of parts(arg)) {
          if (p[0] === '"') put(...[...p.slice(1, -1)].map(op === ".text" ? screen : (c) => c.charCodeAt(0)));
          else { const { v } = value(p, l); op === ".word" ? put(v, v >> 8) : put(v); }
        }
        continue;
      }
      const o = OPS[op.toLowerCase()];
      if (!o) fail(l, "instrucțiune necunoscută");
      let mode, v = 0;
      if (!arg || /^a$/i.test(arg)) mode = "imp";
      else if (o.rel !== undefined) { mode = "rel"; v = value(arg, l).v - pc - 2; if (pass === 2 && (v < -128 || v > 127)) fail(l, "salt prea lung"); }
      else if (arg[0] === "#") { mode = "imm"; v = value(arg.slice(1), l).v; }
      else {
        const [body, kind] = (m = /^\((.+)\),\s*y$/i.exec(arg)) ? [m[1], "izy"] : (m = /^\((.+),\s*x\)$/i.exec(arg)) ? [m[1], "izx"] : (m = /^\(([^()]+)\)$/.exec(arg)) ? [m[1], "ind"] : (m = /^(.+),\s*([xy])$/i.exec(arg)) ? [m[1], m[2].toLowerCase()] : [arg, ""];
        const e = value(body, l);
        v = e.v;
        if (!e.known) wide.add(l.n);
        const zp = v >= 0 && v < 256 && !wide.has(l.n);
        mode = ["izx", "izy", "ind"].includes(kind) ? kind : zp && o["zp" + kind] !== undefined ? "zp" + kind : "ab" + (kind || "s");
      }
      if (o[mode] === undefined) fail(l, "mod de adresare nepermis");
      put(o[mode], ...(mode === "imp" ? [] : ["abs", "abx", "aby", "ind"].includes(mode) ? [v, v >> 8] : [v]));
    }
  }
  const from = Math.min(...out.map((x) => x[0])), to = Math.max(...out.map((x) => x[0])), prg = new Uint8Array(to - from + 3);
  prg.set([from & 255, from >> 8]);
  for (const [a, b] of out) prg[a - from + 2] = b;
  return { prg, sym };
}

if (process.argv[1]?.endsWith("asm6502.mjs") && process.argv[3]) {
  const { prg } = assemble(readFileSync(process.argv[2], "utf8"));
  writeFileSync(process.argv[3], prg);
  console.log(`${process.argv[3]}: ${prg.length} octeți`);
}
