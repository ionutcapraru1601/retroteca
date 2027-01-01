// Un font TrueType mic, făcut din cod: blocurile și chenarele BBS-ului umplu exact celula,
// cu aceleași măsuri ca JetBrains Mono, deci desenele nu au dungi între semne.

const W = 600, TOP = 1020, LOW = -300, MID = 360, CX = 300, OVER = 60, T = 45;
// Semnele trec puțin peste marginea celulei, ca vecinii să se atingă și la margini netezite.
const L = -25, R = W + 25, UP = TOP + OVER, DOWN = LOW - OVER;
const q = { tl: [L, MID, CX, UP], tr: [CX, MID, R, UP], bl: [L, DOWN, CX, MID], br: [CX, DOWN, R, MID] };
const quad = (...k) => k.map((x) => q[x]);
const arm = { l: [L, MID - T, CX + T, MID + T], r: [CX - T, MID - T, R, MID + T], u: [CX - T, MID - T, CX + T, UP], d: [CX - T, DOWN, CX + T, MID + T] };
const box = (s) => [...s].map((x) => arm[x]);
const GLYPHS = {
  "█": [[L, DOWN, R, UP]], "▀": [[L, MID, R, UP]], "▄": [[L, DOWN, R, MID]], "▌": [[L, DOWN, CX, UP]], "▐": [[CX, DOWN, R, UP]],
  "▖": quad("bl"), "▗": quad("br"), "▘": quad("tl"), "▝": quad("tr"), "▚": quad("tl", "br"), "▞": quad("tr", "bl"),
  "▙": quad("tl", "bl", "br"), "▛": quad("tl", "tr", "bl"), "▜": quad("tl", "tr", "br"), "▟": quad("tr", "bl", "br"),
  "─": [[L, MID - T, R, MID + T]], "│": [[CX - T, DOWN, CX + T, UP]],
  "┌": box("rd"), "┐": box("ld"), "└": box("ru"), "┘": box("lu"), "├": box("udr"), "┤": box("udl"), "┬": box("lrd"), "┴": box("lru"), "┼": box("lrud"),
};

const u16 = (...v) => v.flatMap((x) => [(x >> 8) & 255, x & 255]);
const u32 = (...v) => v.flatMap((x) => [(x >>> 24) & 255, (x >>> 16) & 255, (x >>> 8) & 255, x & 255]);
const pad = (a) => { while (a.length % 4) a.push(0); return a; };

function glyph(rects) {
  const xs = rects.flatMap((r) => [r[0], r[2]]), ys = rects.flatMap((r) => [r[1], r[3]]);
  const pts = rects.flatMap(([a, b, c, d]) => [[a, b], [a, d], [c, d], [c, b]]);
  const delta = (i) => pts.flatMap((p, n) => u16(p[i] - (n ? pts[n - 1][i] : 0)));
  return pad([...u16(rects.length, Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)),
    ...u16(...rects.map((_, i) => i * 4 + 3)), ...u16(0), ...pts.map(() => 1), ...delta(0), ...delta(1)]);
}

/** list = [[cod, dreptunghiuri, lățime]]; m = {name, up, low, width, mono, x, cap, bounds} */
export function ttf(list, m) {
  list = [...list].sort((a, b) => a[0] - b[0]);
  const TOP = m.up, LOW = m.low, W = m.width, NAME = m.name, [L, DOWN, R, UP] = m.bounds;
  // Primul desen este cel pentru semnele lipsă.
  const glyphs = [glyph([[60, 0, 540, 700]]), ...list.map((g) => (g[1].length ? glyph(g[1]) : []))], n = glyphs.length, most = Math.max(4, ...list.map((g) => g[1].length));
  const loca = [0];
  for (const g of glyphs) loca.push(loca.at(-1) + g.length);
  // Câte un segment pentru fiecare semn, plus cel de încheiere.
  const segs = [...list.map((g, i) => [g[0], i + 1]), [0xffff, 0]], k = segs.length, p = 2 ** Math.floor(Math.log2(k));
  const sub = [...u16(k * 2, p * 2, Math.log2(p), (k - p) * 2), ...u16(...segs.map((s) => s[0])), ...u16(0), ...u16(...segs.map((s) => s[0])), ...u16(...segs.map((s) => (s[1] ? s[1] - s[0] : 1))), ...u16(...segs.map(() => 0))];
  const names = [[1, NAME], [2, "Regular"], [3, NAME + " 1"], [4, NAME], [5, "Version 1.0"], [6, NAME.replace(/ /g, "")]].map(([id, s]) => [id, [...s].flatMap((c) => u16(c.charCodeAt(0)))]);
  let at = 0;
  const records = names.flatMap(([id, b]) => { const r = u16(3, 1, 0x409, id, b.length, at); at += b.length; return r; });
  const tables = {
    "OS/2": [...u16(4, W, 400, 5, 0, 650, 600, 0, 75, 650, 600, 0, 350, 50, 300, 0), ...Array(10).fill(0), ...u32(0, 1 << 5, 0, 0), ...[..."RTCA"].map((c) => c.charCodeAt(0)), ...u16(0x40, list[0][0], list.at(-1)[0], TOP, LOW, 0, TOP, -LOW), ...u32(1, 0), ...u16(550, 730, 0, 32, 0)],
    cmap: [...u16(0, 1, 3, 1), ...u32(12), ...u16(4, sub.length + 6, 0), ...sub],
    glyf: glyphs.flat(),
    head: [...u32(0x10000, 0x10000, 0, 0x5f0f3cf5), ...u16(3, 1000), ...u32(0, 0, 0, 0), ...u16(L, DOWN, R, UP, 0, 8, 2, 1, 0)],
    hhea: [...u32(0x10000), ...u16(TOP, LOW, 0, W, 0, 0, R, 1, 0, 0, 0, 0, 0, 0, 0, n)],
    hmtx: glyphs.flatMap((g, i) => [...u16(i ? list[i - 1][2] : W), g[2] ?? 0, g[3] ?? 0]),
    loca: u32(...loca),
    maxp: [...u32(0x10000), ...u16(n, most * 4, most, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0)],
    name: [...u16(0, names.length, 6 + names.length * 12), ...records, ...names.flatMap((x) => x[1])],
    post: [...u32(0x30000, 0), ...u16(-100, 50), ...u32(m.mono ? 1 : 0, 0, 0, 0, 0)],
  };
  const tags = Object.keys(tables).sort(), e = Math.floor(Math.log2(tags.length)), s = 16 * 2 ** e;
  const sum = (a) => { let t = 0; for (let i = 0; i < a.length; i += 4) t = (t + ((a[i] << 24) | (a[i + 1] << 16) | (a[i + 2] << 8) | a[i + 3])) >>> 0; return t; };
  let offset = 12 + tags.length * 16;
  const dir = [], body = [];
  for (const t of tags) {
    const len = tables[t].length, b = pad(tables[t]);
    dir.push(...[...t].map((c) => c.charCodeAt(0)), ...u32(sum(b), offset, len));
    for (const x of b) body.push(x);
    offset += b.length;
  }
  const font = Buffer.from([...u32(0x10000), ...u16(tags.length, s, e, tags.length * 16 - s), ...dir, ...body]);
  // Suma întregului fișier intră în tabelul „head”.
  const head = font.readUInt32BE(12 + tags.indexOf("head") * 16 + 8);
  font.writeUInt32BE((0xb1b0afba - sum([...font])) >>> 0, head + 8);
  return font;
}

export const blocksFont = () => ttf(Object.entries(GLYPHS).map(([c, r]) => [c.codePointAt(0), r, W]), { name: "Retroteca Blocks", up: TOP, low: LOW, width: W, mono: true, bounds: [L, DOWN, R, UP] });
