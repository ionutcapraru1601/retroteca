// Camera: fundalul viu al temelor moderne. Fiecare secțiune are biroul ei, cu calculatorul potrivit, iar titlul ales se vede pe ecranul lui.
import { h } from "./util.js";
import { BAYER, paint, tone, quantize, PALETTES, rng } from "./art.js";

const rgb = (c) => [parseInt(c.slice(1, 3), 16), parseInt(c.slice(3, 5), 16), parseInt(c.slice(5, 7), 16)];
const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
const calm = matchMedia("(prefers-reduced-motion: reduce)");

/** O pânză de pixeli cu umbre: culoarea obiectelor, fără lumină. */
class Px {
  constructor(w, h) { this.w = w; this.h = h; this.c = new Float32Array(w * h * 3); this.s = new Float32Array(w * h).fill(1); }
  rect(x, y, w, h, col) { const [r, g, b] = typeof col === "string" ? rgb(col) : col; x = Math.round(x); y = Math.round(y); w = Math.round(w); h = Math.round(h); for (let j = Math.max(0, y); j < Math.min(this.h, y + h); j++) for (let i = Math.max(0, x); i < Math.min(this.w, x + w); i++) { const k = (j * this.w + i) * 3; this.c[k] = r; this.c[k + 1] = g; this.c[k + 2] = b; } }
  /** Trecere între culori, cu punctare; `side` = pe orizontală. */
  grad(x, y, w, h, cols, side = false) { const C = cols.map(rgb), n = C.length - 1; x = Math.round(x); y = Math.round(y); w = Math.round(w); h = Math.round(h); for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) { const X = x + i, Y = y + j; if (X < 0 || Y < 0 || X >= this.w || Y >= this.h) continue; const f = clamp((side ? i / w : j / h) * n * 3 + BAYER[(Y & 3) * 4 + (X & 3)] * 0.9, 0, n * 3) / 3, a = Math.min(n - 1, Math.floor(f)), q = Math.round((f - a) * 3) / 3, k = (Y * this.w + X) * 3; for (let m = 0; m < 3; m++) this.c[k + m] = C[a][m] + (C[a + 1][m] - C[a][m]) * q; } }
  mix(x, y, w, h, k) { for (let j = Math.max(0, Math.round(y)); j < Math.min(this.h, Math.round(y + h)); j++) for (let i = Math.max(0, Math.round(x)); i < Math.min(this.w, Math.round(x + w)); i++) { const q = (j * this.w + i) * 3; this.c[q] *= k; this.c[q + 1] *= k; this.c[q + 2] *= k; } }
  /** Cutie de plastic sau lemn: muchie luminată sus și în stânga, umbră jos și în dreapta. */
  box(x, y, w, h, col, e = 1) { this.rect(x + 1, y, w - 2, h, col); this.rect(x, y + 1, w, h - 2, col); this.mix(x + 1, y, w - 2, e, 1.22); this.mix(x, y + 1, e, h - 2, 1.1); this.mix(x + w - e, y + 1, e, h - 2, 0.74); this.mix(x + 1, y + h - e, w - 2, e, 0.62); }
  disc(cx, cy, rx, ry, col) { const c = rgb(col); for (let j = Math.floor(cy - ry); j <= cy + ry; j++) for (let i = Math.floor(cx - rx); i <= cx + rx; i++) if (((i + 0.5 - cx) / rx) ** 2 + ((j + 0.5 - cy) / ry) ** 2 <= 1) this.rect(i, j, 1, 1, c); }
  line(x0, y0, x1, y1, col, w = 1) { const n = Math.max(Math.abs(x1 - x0), Math.abs(y1 - y0), 1); for (let i = 0; i <= n; i++) this.rect(x0 + ((x1 - x0) * i) / n, y0 + ((y1 - y0) * i) / n, w, w, col); }
  /** Umbră moale în jurul unui dreptunghi. */
  shade(x, y, w, h, r, k) { for (let j = Math.max(0, Math.floor(y - r)); j < Math.min(this.h, y + h + r); j++) for (let i = Math.max(0, Math.floor(x - r)); i < Math.min(this.w, x + w + r); i++) { const dx = Math.max(x - i, 0, i - x - w), dy = Math.max(y - j, 0, j - y - h), d = Math.sqrt(dx * dx + dy * dy); if (d < r) { const q = j * this.w + i; this.s[q] = Math.min(this.s[q], 1 - k * (1 - d / r)); } } }
}

const SEG = { 0: [7, 5, 5, 5, 7], 1: [2, 6, 2, 2, 7], 2: [7, 1, 7, 4, 7], 3: [7, 1, 7, 1, 7], 4: [5, 5, 7, 1, 1], 5: [7, 4, 7, 1, 7], 6: [7, 4, 7, 5, 7], 7: [7, 1, 1, 2, 2], 8: [7, 5, 7, 5, 7], 9: [7, 5, 7, 1, 7], ":": [0, 2, 0, 2, 0] };
const digits = (g, x, y, text, col) => { g.fillStyle = col; for (const ch of String(text)) { const s = SEG[ch]; if (s) s.forEach((row, j) => { for (let i = 0; i < 3; i++) if (row & (4 >> i)) g.fillRect(x + i, y + j, 1, 1); }); x += ch === ":" ? 3 : 4; } };

const HOUR = {
  dark: { sky: ["#070B24", "#14204E", "#3A3A72", "#6A4A7A"], amb: [0.2, 0.23, 0.4], sun: null, lamp: [1.0, 0.66, 0.34], crt: 0.95, city: "#0C1028", lit: 0.42, night: true },
  light: { sky: ["#4FA8E8", "#8CCBF2", "#CFE9F2", "#F2F0DC"], amb: [0.74, 0.77, 0.8], sun: [0.52, 0.46, 0.34], lamp: [0, 0, 0], crt: 0.42, city: "#8FA6BE", lit: 0.02, night: false },
  beige: { sky: ["#3A2A6A", "#A8406A", "#F0784A", "#FFC878"], amb: [0.5, 0.36, 0.42], sun: [0.95, 0.5, 0.2], lamp: [0.62, 0.38, 0.18], crt: 0.7, city: "#3A1E48", lit: 0.2, night: false },
};

// ---------- Birourile ----------
// Coordonatele pornesc din mijlocul ecranului (cx) și din marginea din spate a biroului (d).

function wall(p, d, a, b, motif) {
  const [A, B] = [rgb(a), rgb(b)];
  for (let y = 0; y < d; y++) for (let x = 0; x < p.w; x++) { const on = motif(x, y), c = on ? B : A, k = (y * p.w + x) * 3; p.c[k] = c[0]; p.c[k + 1] = c[1]; p.c[k + 2] = c[2]; }
}
function desk(p, d, cols) {
  p.grad(0, d, p.w, 26, cols.slice(0, 2)); const r = rng(5);
  for (let i = 0; i < 90; i++) { const x = r() * p.w, y = d + 1 + r() * 24; p.mix(x, y, 14 + r() * 60, 1, r() > 0.5 ? 0.9 : 1.08); }
  p.rect(0, d, p.w, 1, cols[2]); p.rect(0, d + 26, p.w, 2, cols[2]); p.grad(0, d + 28, p.w, p.h - d - 28, [cols[3], cols[3]]);
}
function windowFrame(p, x, y, w, hh, frame, curtain) {
  p.shade(x - 4, y - 4, w + 8, hh + 12, 7, 0.35); p.box(x - 5, y - 5, w + 10, hh + 10, frame, 1); p.rect(x - 9, y + hh + 5, w + 18, 4, frame); p.mix(x - 9, y + hh + 8, w + 18, 1, 0.6);
  const cut = { x, y, w, h: hh, bars: [Math.round(w / 2)], frame };
  for (const s of [0, 1]) for (let i = 0; i < 17; i++) { const X = s ? x + w + 8 - i : x - 9 + i, f = 0.72 + 0.34 * Math.abs(Math.sin(i * 0.75)); p.rect(X, y - 10, 1, hh + 24 + Math.round(Math.sin(i) * 1.5), rgb(curtain).map((v) => v * f)); }
  p.rect(x - 14, y - 12, w + 28, 3, "#6A4426"); p.disc(x - 15, y - 10.5, 3, 3, "#8A5A30"); p.disc(x + w + 15, y - 10.5, 3, 3, "#8A5A30");
  cut.l = 8; cut.r = 8; return cut;
}
function radiator(p, x, y, w, hh) { for (let i = 0; i < w; i += 8) { p.box(x + i, y, 7, hh, "#D8D2C4"); p.mix(x + i + 3, y + 3, 1, hh - 6, 0.82); } p.rect(x - 3, y + hh - 8, w + 6, 2, "#B8B2A4"); }
function books(p, x, y, w, seed) { const r = rng(seed); let i = x; while (i < x + w - 4) { const bw = 3 + Math.floor(r() * 5), bh = 15 + Math.floor(r() * 9), c = ["#A83A32", "#2F5A8A", "#D8A83A", "#3A7A5A", "#7A4A8A", "#D8D0BC", "#B8602A"][Math.floor(r() * 7)]; p.box(i, y - bh, bw, bh, c); if (bw > 4) p.mix(i + 2, y - bh + 4, bw - 4, 3, 1.5); i += bw; } }
function plank(p, x, y, w) { p.shade(x, y + 4, w, 4, 8, 0.35); p.rect(x, y, w, 4, "#8A5A32"); p.mix(x, y, w, 1, 1.25); p.mix(x, y + 3, w, 1, 0.6); }
function lampDesk(p, x, d) { p.shade(x - 9, d + 1, 20, 4, 5, 0.4); p.disc(x, d + 2, 10, 3, "#3A4A52"); p.line(x, d, x - 9, d - 30, "#5A6A72", 2); p.line(x - 9, d - 30, x + 8, d - 52, "#5A6A72", 2); for (let i = 0; i < 11; i++) p.rect(x + 8 - i * 0.35 - 2, d - 56 + i, 6 + i * 1.25, 1, "#D0402E"); p.mix(x + 5, d - 56, 2, 11, 1.3); return { x: x + 11, y: d - 44 }; }
function mug(p, x, y, col) { p.box(x, y - 9, 8, 9, col); p.rect(x + 8, y - 7, 2, 1, col); p.rect(x + 9, y - 7, 1, 5, col); p.rect(x + 8, y - 3, 2, 1, col); }
function floppies(p, x, y, n) { for (let i = 0; i < n; i++) { const c = ["#22252C", "#2C5AA8", "#B8342C", "#D8A83A", "#2F7A5A"][i % 5], o = (i * 5) % 4; p.box(x + o, y - 3 - i * 3, 21, 3, c); p.rect(x + o + 6, y - 2 - i * 3, 8, 1, "#D8D8D8"); } }
function keyboard(p, x, y, w, base, key, rows = 4) { p.shade(x, y + 2, w, rows * 3, 5, 0.45); for (let j = 0; j < rows * 3 + 3; j++) p.rect(x - j * 0.5, y + j, w + j, 1, base); p.mix(x, y, w, 1, 1.2); p.rect(x - rows * 1.5 - 1, y + rows * 3 + 3, w + rows * 3 + 3, 2, base); p.mix(x - rows * 1.5 - 1, y + rows * 3 + 3, w + rows * 3 + 3, 2, 0.66); for (let j = 0; j < rows; j++) { const ox = x + 3 - j * 1.5, ww = w - 6 + j * 3, last = j === rows - 1; for (let i = 0; i < ww - 2; i += 4) if (!last || i < 10 || i > ww - 14) p.rect(ox + i, y + 2 + j * 3, 3, 2, key); if (last) p.rect(ox + 12, y + 2 + j * 3, ww - 26, 2, key); } }
function tube(p, x, y, w, hh, rim) { p.box(x - 5, y - 5, w + 10, hh + 10, rim); p.mix(x - 5, y - 5, w + 10, 2, 0.7); p.rect(x - 2, y - 2, w + 4, hh + 4, "#0A0C10"); return { x, y, w, h: hh }; }

function pc(p, cx, d, o = {}) {
  const off = o.office;
  if (off) wall(p, d, "#8FA39A", "#869A91", (x, y) => y % 34 === 0 || (x + (Math.floor(y / 34) % 2) * 22) % 44 === 0); else wall(p, d, "#5F8C96", "#578290", (x, y) => x % 16 < 1 || ((x + 8) % 16 === 0 && y % 12 < 3) || ((x + 7) % 16 === 0 && y % 12 === 1) || ((x + 9) % 16 === 0 && y % 12 === 1));
  const win = windowFrame(p, cx + 94, 34, Math.max(64, Math.min(104, p.w - cx - 112)), 82, off ? "#C8CCC8" : "#E4DCC8", off ? "#7A8A9A" : "#C8553A"); radiator(p, cx + 92, 130, 104, d - 130);
  if (!off) { plank(p, cx - 206, 62, 92); books(p, cx - 202, 62, 46, 11); p.box(cx - 150, 41, 14, 21, "#D8A83A"); p.box(cx - 134, 46, 16, 16, "#3A6AB0"); p.disc(cx - 126, 53, 4, 4, "#F0E0A0"); }
  else { p.shade(cx - 190, 34, 72, 50, 6, 0.3); p.box(cx - 190, 34, 72, 50, "#8A5A32", 2); p.rect(cx - 187, 37, 66, 44, "#C89A5A"); const r = rng(7); for (let i = 0; i < 7; i++) { const x = cx - 183 + (i % 4) * 16, y = 40 + Math.floor(i / 4) * 20; p.box(x, y, 12, 14, ["#F2E68A", "#E8E8E0", "#F0A8B8", "#A8D8E8"][Math.floor(r() * 4)]); p.mix(x + 2, y + 4, 8, 1, 0.6); p.mix(x + 2, y + 7, 6, 1, 0.6); p.rect(x + 5, y, 2, 2, "#C8302A"); } }
  desk(p, d, ["#A87444", "#8A5A32", "#5A361C", "#3A2212"]);
  const b = "#D9CFB4", bd = "#C6BA9C";
  p.shade(cx - 78, d - 30, 156, 34, 12, 0.55); p.shade(cx - 64, d - 134, 128, 106, 14, 0.45);
  // carcasa culcată, cu unitățile ei
  p.box(cx - 78, d - 30, 156, 31, b, 2); p.rect(cx - 74, d - 1, 148, 3, "#4A4434"); p.rect(cx - 78, d - 9, 156, 1, bd);
  p.box(cx + 18, d - 26, 52, 8, bd); p.rect(cx + 22, d - 23, 44, 2, "#1C1A16"); p.rect(cx + 60, d - 21, 5, 2, "#3A3628"); p.box(cx + 34, d - 16, 36, 6, bd); p.rect(cx + 38, d - 14, 26, 1, "#1C1A16"); p.rect(cx + 60, d - 12, 5, 1, "#5A5442");
  p.box(cx - 72, d - 25, 21, 11, "#15170F"); for (let i = 0; i < 3; i++) p.box(cx - 46 + i * 9, d - 23, 7, 6, i === 1 ? "#B8342C" : "#8A8270"); for (let i = 0; i < 9; i++) p.rect(cx - 18 + i * 3, d - 25, 1, 13, "#A89C80");
  // monitorul
  p.rect(cx - 24, d - 34, 48, 5, bd); p.mix(cx - 24, d - 31, 48, 2, 0.6); p.box(cx - 64, d - 134, 128, 101, b, 2); p.rect(cx - 62, d - 47, 124, 1, bd); for (let i = 0; i < 4; i++) p.box(cx + 18 + i * 7, d - 42, 5, 3, bd); p.box(cx + 50, d - 43, 8, 5, bd); for (let i = 0; i < 8; i++) p.rect(cx - 30 + i * 8, d - 134, 5, 1, "#A89C80");
  const scr = tube(p, cx - 51, d - 126, 102, 74, "#B8AC8C");
  keyboard(p, cx - 56, d + 5, 104, "#D2C8AC", "#F0EAD8"); p.shade(cx + 62, d + 8, 12, 12, 5, 0.4); p.rect(cx + 56, d + 6, 30, 16, "#3A5A7A"); p.box(cx + 66, d + 9, 10, 9, "#E8E0CA"); p.rect(cx + 70, d + 9, 1, 4, "#A89C80"); p.line(cx + 70, d + 9, cx + 74, d - 1, "#8A8270");
  if (off) { const x = cx + 92; p.shade(x, d - 20, 74, 24, 9, 0.5); p.box(x, d - 20, 74, 23, "#C8C2B0", 2); p.rect(x + 6, d - 17, 54, 4, "#1C1E22"); p.box(x + 64, d - 16, 6, 4, "#5A8A5A"); }
  else for (const s of [-1, 1]) { const x = s < 0 ? cx - 104 : cx + 84; p.shade(x, d - 42, 20, 44, 7, 0.45); p.box(x, d - 42, 20, 45, b, 1); p.rect(x + 3, d - 38, 14, 28, "#4A4434"); for (let i = 0; i < 9; i++) p.mix(x + 3, d - 37 + i * 3, 14, 1, 1.5); p.disc(x + 10, d - 24, 5, 5, "#2E2A20"); }
  const lamp = lampDesk(p, cx - 128, d + 4);
  if (off) { mug(p, cx - 96, d + 12, "#E8E0D0"); } else { floppies(p, cx - 98, d + 17, 4); mug(p, cx - 142, d + 17, "#D8A83A"); }
  const ck = { x: cx + 110, y: d + 6 }; if (!off) { p.shade(ck.x, ck.y, 27, 10, 4, 0.4); p.box(ck.x, ck.y, 27, 11, "#2A1E1A"); p.rect(ck.x + 3, ck.y + 2, 21, 7, "#140806"); }
  const tr = rng(3);
  return { scr, win, lamp, live(g, t, s) {
    const on = Math.sin(t * 7) + Math.sin(t * 3.3) > 0.3; g.fillStyle = "#4AFF6A"; g.fillRect(cx + 54, d - 41, 2, 1); g.fillRect(cx - 46 + 3, d - 15, 2, 1); g.fillStyle = on || s.busy ? "#FFB02A" : "#4A2A0A"; g.fillRect(cx - 34, d - 15, 2, 1);
    const mhz = String(s.mhz ?? 66).slice(0, 4); digits(g, cx - 62 + (2 - Math.min(mhz.length, 3)) * 2 - 6, d - 22, mhz.slice(0, 4), "#FF4A2A");
    if (s.busy) { g.fillStyle = Math.floor(t * 9) % 2 ? "#4AFF6A" : "#0A3A12"; g.fillRect(cx + 64, d - 24, 2, 1); }
    if (off) { const k = (t * 5) % 40, x = cx + 98; g.fillStyle = "#F4F2E8"; g.fillRect(x, d - 18 - 18, 50, 18 + 1); g.fillStyle = "#DCE8DC"; for (let y = 0; y < 4; y++) g.fillRect(x + 2, d - 34 + y * 5, 46, 2); g.fillStyle = "#8A8A90"; for (let y = 0; y < 4; y++) { const q = rng(y + Math.floor(t / 8) * 9); g.fillRect(x + 5, d - 33 + y * 5, 12 + q() * 26, 1); } g.fillStyle = "#2A2C30"; g.fillRect(x + (k > 20 ? 40 - k : k) * 2 + 2, d - 18, 7, 3); void tr; }
    else { const n = new Date(); digits(g, ck.x + 4, ck.y + 3, `${String(n.getHours()).padStart(2, "0")}${n.getSeconds() % 2 ? ":" : ":"}${String(n.getMinutes()).padStart(2, "0")}`, "#FF3A2A"); }
  } };
}

function spectrum(p, cx, d) {
  wall(p, d, "#B98F5E", "#A97C4C", (x, y) => { const u = (x % 28) - 14, v = (y % 28) - 14, q = ((x + 14) % 28) - 14, z = ((y + 14) % 28) - 14; return (u * u + v * v < 80 && u * u + v * v > 42) || (q * q + z * z < 16); });
  // covorul de pe perete
  const X = cx - 96, W = 178, Y = 20, H = d - 46; p.shade(X, Y, W, H, 7, 0.35); p.rect(X, Y, W, H, "#7A2622");
  for (let i = 0; i < W; i++) for (let j = 0; j < H; j++) { const e = Math.min(i, j, W - 1 - i, H - 1 - j), m = (Math.abs((i % 18) - 9) + Math.abs((j % 18) - 9)); if (e > 2 && e < 5) p.rect(X + i, Y + j, 1, 1, "#E2C88A"); else if (e >= 6 && e < 15 && (i + j) % 10 < 5) p.rect(X + i, Y + j, 1, 1, (i + j) % 20 < 10 ? "#1E2A4A" : "#C88A3A"); else if (e === 15 || e === 16) p.rect(X + i, Y + j, 1, 1, "#E2C88A"); else if (e > 17) { if (m === 7 || m === 8) p.rect(X + i, Y + j, 1, 1, "#C88A3A"); else if (m < 4) p.rect(X + i, Y + j, 1, 1, "#1E2A4A"); } }
  for (let i = 0; i < W; i += 3) p.rect(X + i, Y + H, 1, 5, "#E2C88A");
  const win = windowFrame(p, cx + 106, 34, Math.max(50, Math.min(92, p.w - cx - 122)), 82, "#E4DCC8", "#E8DCC0"); radiator(p, cx + 104, 130, 96, d - 130);
  desk(p, d, ["#8A4E2A", "#6E3A1E", "#3E1E0E", "#2A140A"]);
  p.shade(cx - 80, d - 106, 160, 108, 14, 0.55); for (const s of [-66, 58]) p.rect(cx + s, d - 6, 8, 8, "#2A140A");
  p.box(cx - 80, d - 108, 160, 103, "#8A4E26", 2); const r = rng(9); for (let i = 0; i < 46; i++) p.mix(cx - 78 + r() * 130, d - 106 + r() * 98, 12 + r() * 34, 1, r() > 0.5 ? 0.86 : 1.1); p.rect(cx - 74, d - 102, 148, 91, "#2A2420"); p.mix(cx - 74, d - 102, 148, 2, 0.6);
  const scr = tube(p, cx - 66, d - 95, 102, 76, "#1E1A18");
  p.box(cx + 46, d - 97, 25, 80, "#4A4038"); for (const y of [-88, -69]) { p.disc(cx + 58, d + y, 7, 7, "#C8C0B0"); p.disc(cx + 58, d + y, 5, 5, "#8A8274"); p.rect(cx + 58, d + y - 6, 1, 5, "#F0E8D8"); } for (let i = 0; i < 9; i++) p.rect(cx + 50, d - 55 + i * 3, 17, 1, "#1E1A18"); for (let i = 0; i < 3; i++) p.box(cx + 50 + i * 6, d - 25, 5, 4, i ? "#C8C0B0" : "#C8442E");
  // mileul și peștele de sticlă
  const lace = (x, y, w) => { for (let j = 0; j < 15; j++) for (let i = j * 1.9; i < w - j * 1.9; i++) if (!((Math.floor(i) % 4 === 1 && j % 4 === 2) || (j % 4 === 0 && Math.floor(i) % 4 === 3))) p.rect(x + i, y + j, 1, 1, "#F4EEDF"); }; lace(cx - 42, d - 109, 62);
  const fx = cx - 12, fy = d - 121; for (let i = 0; i < 26; i++) { const q = Math.sin((i / 26) * Math.PI) * 7; p.rect(fx - 13 + i, fy - q + 1, 1, q * 2, i < 7 ? "#F0A03A" : i < 17 ? "#E8602A" : "#2FA8B0"); p.rect(fx - 13 + i, fy - q + 1, 1, 2, "#FFE0A0"); } for (let i = 0; i < 9; i++) p.rect(fx + 12 + i, fy - i * 0.9 - 1, 1, 3 + i * 1.3, "#3AC0C0"); p.rect(fx - 8, fy - 2, 2, 2, "#101418"); p.rect(fx - 6, fy - 10, 9, 3, "#3AC0C0"); p.disc(fx, d - 111, 8, 3, "#9AD8E0");
  p.line(cx + 44, d - 109, cx + 20, d - 148, "#C8CCD0"); p.line(cx + 50, d - 109, cx + 78, d - 146, "#C8CCD0"); p.box(cx + 40, d - 113, 15, 5, "#22252C");
  // calculatorul, casetofonul, casetele
  const kx = cx - 54, ky = d + 4; p.shade(kx, ky, 92, 18, 7, 0.55); for (let j = 0; j < 19; j++) p.rect(kx - j * 0.4, ky + j, 88 + j * 0.8, 1, "#1B1C20"); p.rect(kx, ky, 88, 1, "#4A4C54"); p.rect(kx - 8, ky + 19, 104, 2, "#0A0A0C"); for (let j = 0; j < 4; j++) for (let i = 0; i < 10; i++) { p.rect(kx + 4 - j + i * 7, ky + 4 + j * 3.4, 5, 2, "#8E96A4"); p.mix(kx + 4 - j + i * 7, ky + 5 + j * 3.4, 5, 1, 0.75); } for (let i = 0; i < 4; i++) for (let j = 0; j < 15; j++) p.rect(kx + 80 + i * 3 - j * 0.55, ky + 2 + j, 3, 1, ["#D8342C", "#E8C82A", "#3AA84A", "#3AA0D8"][i]);
  const tx = cx + 58; p.shade(tx, d - 4, 62, 20, 7, 0.5); p.box(tx, d - 6, 62, 24, "#3A3E46", 1); p.box(tx + 5, d - 3, 36, 13, "#14161A"); for (let i = 0; i < 5; i++) p.box(tx + 5 + i * 8, d + 12, 7, 4, i === 1 ? "#C8442E" : "#B8BCC4"); for (let i = 0; i < 6; i++) p.rect(tx + 46, d - 2 + i * 2, 11, 1, "#14161A");
  for (let i = 0; i < 4; i++) { p.box(cx - 104 + ((i * 3) % 5), d + 14 - i * 5, 32, 5, ["#D8342C", "#2C6BB8", "#E8C030", "#E8E4D8"][i]); p.rect(cx - 98 + ((i * 3) % 5), d + 16 - i * 5, 18, 1, "#22222A"); }
  const lx = cx - 138; p.rect(lx, d - 88, 2, 90, "#6A4A22"); for (let i = 0; i < 26; i++) p.rect(lx - 9 - i * 0.55, d - 114 + i, 20 + i * 1.1, 1, i % 6 === 5 ? "#C86A2A" : "#F0A85A"); for (let i = -23; i < 26; i += 2) p.rect(lx + i, d - 88, 1, 5, "#C86A2A");
  return { scr, win, lamp: { x: lx + 1, y: d - 92, all: true }, live(g, t, s) {
    g.fillStyle = "#FF4A3A"; g.fillRect(cx + 63, d - 12, 2, 2); const a = t * (s.busy ? 7 : 1.1);
    for (const o of [14, 31]) { const x = tx + o, y = d + 3; g.fillStyle = "#E8E4D8"; g.fillRect(x - 3, y - 3, 7, 7); g.fillStyle = "#14161A"; for (let i = 0; i < 3; i++) g.fillRect(Math.round(x + Math.cos(a + i * 2.09) * 2), Math.round(y + Math.sin(a + i * 2.09) * 2), 1, 1); g.fillRect(x, y, 1, 1); }
  } };
}

function commodore(p, cx, d) {
  wall(p, d, "#D8C8A4", "#D2C09A", (x, y) => (x * 7 + y * 13) % 31 === 0);
  // dungile anilor '70, trase pe tot peretele
  const band = [["#6A3A22", 0], ["#B8482A", 9], ["#E08A2E", 18], ["#F0C05A", 27]]; for (const [c, o] of band) { p.rect(0, 78 + o, cx - 118 - o, 9, c); for (let a = 0; a <= 90; a++) { const q = (a * Math.PI) / 180; for (let k = 0; k < 9; k++) { const R = 30 + o + 0 + k, x = cx - 118 - 36, y = 78 - 30; p.rect(x + 36 - o + Math.sin(q) * (36 - 0 - k) - 0, y + 30 + o + k - (1 - Math.cos(q)) * 36, 1.5, 1.5, c); void R; } } p.rect(cx - 82 - o - 9 + 9, 0, 9, 46 + o, c); }
  const win = windowFrame(p, cx + 98, 34, Math.max(58, Math.min(100, p.w - cx - 114)), 82, "#F0EAD8", "#3A6AA8"); radiator(p, cx + 96, 130, 100, d - 130);
  desk(p, d, ["#D0A878", "#B08858", "#6A4A2A", "#4A301A"]);
  const b = "#E2DAC4", bd = "#CDC3A8"; p.shade(cx - 68, d - 118, 136, 120, 14, 0.5);
  p.rect(cx - 50, d - 4, 100, 5, "#5A5442"); p.box(cx - 68, d - 120, 136, 116, b, 2); p.rect(cx - 66, d - 26, 132, 1, bd); p.box(cx - 60, d - 22, 82, 13, bd); for (let i = 0; i < 7; i++) p.box(cx - 54 + i * 10, d - 18, 7, 5, "#8A8270"); p.box(cx + 42, d - 21, 15, 10, "#3A3A40"); for (let i = 0; i < 10; i++) p.rect(cx - 50 + i * 10, d - 120, 6, 1, "#A89C80");
  const scr = tube(p, cx - 52, d - 110, 104, 76, "#3A3A40");
  // tastatura-calculator
  const kx = cx - 62, ky = d + 2; p.shade(kx, ky, 122, 22, 8, 0.5); for (let j = 0; j < 23; j++) p.rect(kx - j * 0.4 + (j < 2 ? 2 - j : 0), ky + j, 120 + j * 0.8 - (j < 2 ? 4 - j * 2 : 0), 1, j < 5 ? "#B8A888" : "#A89878"); p.mix(kx + 2, ky, 116, 1, 1.25); p.rect(kx - 9, ky + 23, 138, 3, "#7A6C50"); for (let j = 0; j < 4; j++) for (let i = 0; i < 16; i++) { p.rect(kx + 8 - j + i * 5.6, ky + 7 + j * 3.6, 4, 3, "#4A3A2C"); p.mix(kx + 8 - j + i * 5.6, ky + 7 + j * 3.6, 4, 1, 1.5); } for (let j = 0; j < 4; j++) p.rect(kx + 104, ky + 7 + j * 3.6, 8, 3, "#8A7A62"); p.rect(kx + 90, ky + 2, 14, 2, "#6A5A42");
  // unitatea de dischetă și manșa
  const fx = cx + 78; p.shade(fx, d - 20, 50, 24, 8, 0.5); p.box(fx, d - 22, 50, 26, b, 2); p.rect(fx + 4, d - 13, 42, 4, "#1C1A16"); p.box(fx + 20, d - 16, 9, 9, "#3A3A40"); p.rect(fx + 4, d - 18, 16, 2, "#8A8270");
  const jx = cx - 100; p.shade(jx - 11, d + 6, 24, 10, 6, 0.5); p.box(jx - 12, d + 6, 25, 11, "#1E1E24"); p.rect(jx - 9, d + 7, 5, 3, "#D8342C"); p.line(jx + 2, d + 6, jx - 1, d - 11, "#2A2A32", 3); p.disc(jx, d - 13, 4, 4, "#D8342C"); p.rect(jx - 2, d - 16, 2, 1, "#FF9A8A");
  p.box(cx - 150, d - 8, 32, 20, "#3A3F4A"); for (let i = 0; i < 5; i++) p.box(cx - 147 + i * 5, d - 15 + (i % 2), 4, 9, ["#E8E4D8", "#E0A83A", "#D8D0BC", "#C85A3A", "#8AB0C8"][i]);
  const lamp = lampDesk(p, cx - 172, d + 3);
  return { scr, win, lamp, live(g, t, s) { g.fillStyle = "#FF3A2A"; g.fillRect(kx + 110, ky + 3, 3, 1); g.fillRect(cx + 48, d - 17, 2, 2); g.fillStyle = "#3AFF5A"; g.fillRect(fx + 6, d - 4, 3, 1); g.fillStyle = s.busy || Math.sin(t * 2.1) * Math.sin(t * 5.7) > 0.45 ? "#FF4A2A" : "#4A120A"; g.fillRect(fx + 12, d - 4, 3, 1); } };
}

function bench(p, cx, d) {
  wall(p, d, "#9A7A52", "#5E4528", (x, y) => x % 9 === 4 && y % 9 === 4); p.rect(0, 0, p.w, 14, "#6A4A2C");
  const tool = (x, y, f) => { p.rect(x, y - 3, 1, 3, "#D8D8DC"); f(x, y); };
  tool(cx - 180, 40, (x, y) => { p.rect(x - 1, y, 3, 22, "#B8BCC4"); p.box(x - 3, y + 22, 7, 17, "#D8342C"); }); tool(cx - 158, 40, (x, y) => { p.rect(x - 1, y, 3, 26, "#B8BCC4"); p.box(x - 3, y + 26, 7, 15, "#E8B02A"); }); tool(cx - 134, 38, (x, y) => { p.line(x - 4, y, x + 2, y + 18, "#8A8E98", 2); p.line(x + 5, y, x - 1, y + 18, "#8A8E98", 2); p.box(x - 7, y + 18, 4, 20, "#2C6BB8"); p.box(x + 3, y + 18, 4, 20, "#2C6BB8"); }); tool(cx - 106, 36, (x, y) => { p.box(x - 10, y, 21, 9, "#6A6E78"); p.rect(x - 1, y + 9, 4, 30, "#A8743F"); });
  const win = windowFrame(p, cx + 110, 34, Math.max(46, Math.min(88, p.w - cx - 126)), 78, "#C8C2B0", "#5A7A5A"); radiator(p, cx + 108, 130, 92, d - 130);
  desk(p, d, ["#7A8A7A", "#5E6E60", "#3A463C", "#2A322C"]);
  p.shade(cx - 66, d - 110, 132, 112, 14, 0.5); p.box(cx - 66, d - 112, 132, 112, "#4A525C", 2); for (let i = 0; i < 6; i++) { p.rect(cx - 62, d - 20 + i * 3, 70, 1, "#2E343C"); } for (const o of [22, 38, 54]) { p.disc(cx + o, d - 11, 5, 5, "#C8CCD4"); p.rect(cx + o, d - 15, 1, 4, "#22252C"); }
  const scr = tube(p, cx - 52, d - 104, 104, 76, "#22262C");
  keyboard(p, cx - 52, d + 5, 96, "#C8C2B0", "#F0EAD8");
  const ox = cx + 78; p.shade(ox, d - 52, 70, 54, 9, 0.5); p.box(ox, d - 54, 70, 56, "#8AA0A8", 2); p.rect(ox + 5, d - 48, 38, 32, "#06140C"); for (const [a, b2] of [[52, -42], [62, -42], [52, -28], [62, -28], [52, -12], [62, -12]]) p.disc(ox + a, d + b2, 3, 3, "#2A343A");
  const sx = cx - 104; p.shade(sx - 24, d + 4, 44, 12, 6, 0.4); p.box(sx - 26, d + 8, 40, 9, "#2F7A4A"); const r = rng(4); for (let i = 0; i < 9; i++) p.rect(sx - 24 + r() * 34, d + 9 + r() * 5, 3 + r() * 4, 2, r() > 0.5 ? "#14161A" : "#D8C060"); p.line(sx + 8, d + 7, sx + 24, d - 6, "#2C6BB8", 3); p.line(sx + 4, d + 10, sx + 8, d + 7, "#D8D8DC");
  const lamp = lampDesk(p, cx - 150, d + 3);
  return { scr, win, lamp, live(g, t) { g.fillStyle = "#123A22"; for (let i = 0; i < 38; i += 8) g.fillRect(ox + 5 + i, d - 48, 1, 32); for (let j = 0; j < 32; j += 8) g.fillRect(ox + 5, d - 48 + j, 38, 1); g.fillStyle = "#5AFF8A"; for (let i = 0; i < 38; i++) g.fillRect(ox + 5 + i, Math.round(d - 32 + Math.sin(i * 0.33 + t * 5) * 9 * Math.cos(i * 0.06 + t * 0.7)), 1, 1);
    for (let i = 0; i < 9; i++) { const a = (t * 0.45 + i / 9) % 1; g.fillStyle = `rgba(210,220,235,${0.34 * (1 - a)})`; g.fillRect(Math.round(sx + 4 + Math.sin(a * 7 + t) * 3 * a), Math.round(d + 8 - a * 46), 1 + Math.floor(a * 3), 1 + Math.floor(a * 3)); } } };
}

function phone(p, cx, d) {
  const o = pc(p, cx, d, { office: false }), x = cx - 102, y = d - 2;
  // modemul și telefonul acoperă boxa din stânga
  p.box(x - 4, y - 46, 30, 50, "#A87444"); p.shade(x - 8, y - 12, 40, 14, 6, 0.5); p.box(x - 8, y - 12, 40, 14, "#22262C"); p.box(x - 5, y - 30, 34, 18, "#B8342C", 1); p.disc(x + 12, y - 20, 7, 7, "#F0E8D8"); p.disc(x + 12, y - 20, 3, 3, "#B8342C"); p.box(x - 9, y - 38, 42, 7, "#B8342C"); p.box(x - 10, y - 36, 9, 8, "#98281F"); p.box(x + 25, y - 36, 9, 8, "#98281F");
  const live = o.live; o.live = (g, t, s) => { live(g, t, s); for (let i = 0; i < 7; i++) { const on = i < 2 || Math.sin(t * (5 + i * 2.3) + i) > (s.busy ? -0.2 : 0.5); g.fillStyle = on ? (i === 1 ? "#4AFF6A" : "#FF4A2A") : "#3A0E08"; g.fillRect(x - 4 + i * 5, y - 7, 2, 2); } }; return o;
}

const PLACES = { games: pc, apps: (p, c, d) => pc(p, c, d, { office: true }), spectrum, commodore, sessions: (p, c, d) => pc(p, c, d, { office: true }), studio: bench, settings: bench, free: pc, shelf: spectrum, bbs: phone, account: bench, looks: bench };
const ORDER = ["games", "free", "apps", "shelf", "spectrum", "bbs", "commodore", "account", "sessions", "looks", "studio", "settings"];

// ---------- Lumina și orașul de afară ----------

/** Îmbină obiectele cu lumina orei și întoarce două imagini: camera și ce adaugă ecranul aprins. */
function light(p, o, H) {
  const { w, h } = p, base = new ImageData(w, h), glow = new Float32Array(w * h), L = o.lamp, s = o.scr, sx = s.x + s.w / 2, sy = s.y + s.h / 2, W = o.win;
  for (let y = 0, i = 0; y < h; y++) for (let x = 0; x < w; x++, i++) {
    const dth = BAYER[(y & 3) * 4 + (x & 3)];
    let lr = H.amb[0], lg = H.amb[1], lb = H.amb[2];
    const dx = x - L.x, dy = y - L.y, dist = Math.sqrt(dx * dx * 0.8 + dy * dy), cone = L.all ? 1 : dy > 0 ? clamp(1.25 - Math.abs(dx) / (dy * 1.35 + 10)) : 0.13;
    const q = clamp(Math.round((clamp(1.18 - dist / (L.all ? 128 : 112)) ** 1.5 * (0.18 + 0.95 * cone)) * 12 + dth * 0.95) / 12, 0, 1.15);
    lr += H.lamp[0] * q; lg += H.lamp[1] * q; lb += H.lamp[2] * q;
    if (H.sun) { const a = x - (W.x - (y - W.y) * 0.95), on = a > 0 && a < W.w && y > W.y + 8 && Math.abs(a - W.w / 2) > 2 && y < W.y + W.h + 110, k = on ? 1 : 0.1; lr += H.sun[0] * k; lg += H.sun[1] * k; lb += H.sun[2] * k; }
    const sh = p.s[i], k = i * 3; base.data[i * 4] = p.c[k] * lr * sh; base.data[i * 4 + 1] = p.c[k + 1] * lg * sh; base.data[i * 4 + 2] = p.c[k + 2] * lb * sh; base.data[i * 4 + 3] = 255;
    const ex = Math.max(Math.abs(x - sx) - s.w / 2, 0), ey = Math.max(Math.abs(y - sy) - s.h / 2, 0), e = Math.sqrt(ex * ex + ey * ey), front = 0.62 + 0.63 * clamp((y - s.y - s.h + 34) / 68);
    glow[i] = e === 0 ? 0 : clamp(Math.round((clamp(1 - e / 105) ** 1.7 * front) * 14 + dth) / 14) * (0.55 + 0.45 * sh);
  }
  return { base, glow };
}

function outside(g, W, H, t, seed = 1) {
  const { x, y, w, h } = W; g.save(); g.beginPath(); g.rect(x + W.l, y, w - W.l - W.r, h); g.clip();
  const gr = g.createLinearGradient(0, y, 0, y + h); H.sky.forEach((c, i) => gr.addColorStop(i / (H.sky.length - 1), c)); g.fillStyle = gr; g.fillRect(x, y, w, h);
  const r = rng(seed);
  if (H.night) { for (let i = 0; i < 26; i++) { const a = r(), b = r(); g.fillStyle = Math.sin(t * (1 + a * 2) + i) > -0.6 ? "#E8ECFF" : "#5A6AA0"; g.fillRect(Math.round(x + a * w), Math.round(y + b * h * 0.6), 1, 1); } g.fillStyle = "#F4ECC8"; g.beginPath(); g.arc(x + w * 0.66, y + 17, 7, 0, 7); g.fill(); g.fillStyle = H.sky[1]; g.beginPath(); g.arc(x + w * 0.66 + 3.4, y + 15, 6, 0, 7); g.fill();
    const m = t % 19; if (m < 0.7) { g.fillStyle = "#FFFFFF"; for (let i = 0; i < 7; i++) g.fillRect(Math.round(x + w * 0.15 + m * 60 - i * 2), Math.round(y + 8 + m * 24 - i * 0.8), 1, 1); } }
  else { g.fillStyle = "rgba(255,255,255,.75)"; for (let i = 0; i < 4; i++) { const px = ((r() * w * 1.6 + t * (1 + i * 0.4)) % (w * 1.6)) - w * 0.3, py = y + 6 + r() * h * 0.36; g.fillRect(Math.round(x + px), Math.round(py), 20, 3); g.fillRect(Math.round(x + px + 4), Math.round(py - 2), 11, 3); } }
  // blocurile din cartier
  for (let l = 0; l < 2; l++) { let bx = x - 4; let n = 0; while (bx < x + w) { const bw = 15 + Math.floor(r() * 15), bh = Math.floor(h * (l ? 0.22 + r() * 0.24 : 0.36 + r() * 0.24)), by = y + h - bh; g.fillStyle = l ? H.city : H.night ? "#171D44" : H.sun && H.amb[0] < 0.6 ? "#6A3458" : "#A8BCCE"; g.fillRect(bx, by, bw, bh); if (r() > 0.5) g.fillRect(bx + bw / 2, by - 5, 1, 5);
    for (let j = 3; j < bh; j += 4) for (let i = 2; i < bw - 2; i += 3) { const q = r(), on = q < H.lit && Math.sin(t * 0.05 + q * 900) > -0.7; g.fillStyle = on ? (q * 50) % 1 > 0.8 ? "#8AC8FF" : "#FFC86A" : H.night ? "#0A0E26" : "rgba(40,50,80,.35)"; if (on || (i + j) % 2) g.fillRect(bx + i, by + j, 2, 2); } bx += bw + 1; n++; } void n; }
  g.fillStyle = W.frame; for (const b of W.bars) { g.globalAlpha = H.night ? 0.4 : 1; g.fillRect(x + b - 1, y, 3, h); g.fillRect(x, y + h * 0.3, w, 2); g.globalAlpha = 1; } g.restore();
}

// ---------- Ecranul și mișcarea camerei ----------

let el, cv, g, crt, pic, pg, W = 0, H = 0, P = 3, raf = 0, last = 0, theme = "dark", now = null, old = null, pan = 1, shown = null, shot = null, col = [120, 190, 255], sw = 0, hiss = false, busy = false, mhz = 66, ready = null;
const places = new Map(), stagebox = document.getElementById("play");
export const room = {
  /** Pornește fundalul pentru una dintre temele moderne; fără temă îl oprește. */
  mount(th) {
    if (!th) { cancelAnimationFrame(raf); raf = 0; el?.remove(); el = null; now = null; return; }
    if (th !== theme) { theme = th; places.clear(); }
    if (!el) {
      cv = h("canvas", { "aria-hidden": "true" }); pic = h("canvas", { width: 120, height: 90 }); crt = h("div.crt", { "aria-hidden": "true" }, pic, h("i"), h("u"));
      el = h("div", { id: "room" }, h("div.cam", cv, crt), h("div.veil")); document.getElementById("app").prepend(el);
      g = cv.getContext("2d"); pg = pic.getContext("2d", { willReadFrequently: true });
      new ResizeObserver(size).observe(el); size();
    } else if (now) now = { ...build(now.id), id: now.id };
    if (!raf) raf = requestAnimationFrame(frame);
  },
  get on() { return !!el; },
  go(id) { ready = id; if (!el || !W) return; if (now?.id === id) return; const n = build(id); old = now; now = { ...n, id }; pan = old && !calm.matches ? 0 : 1; if (old) old.dir = ORDER.indexOf(id) >= ORDER.indexOf(old.id) ? 1 : -1; place(); },
  /** Titlul de pe ecran. `img` = coperta adevărată, dacă există. */
  show(x, img, speed) { shown = x; shot = img ?? null; if (speed) mhz = speed; sw = performance.now(); if (!el) return; draw(0); tint(); },
  get tone() { return col; },
  busy(v) { busy = v; },
  /** Camera intră în ecran; la sfârșit, jocul este deja în față. */
  async enter() { if (!el || calm.matches || !now) return; const s = now.scr, z = Math.min(innerWidth / (s.w * P), innerHeight / (s.h * P)) * 1.12, cam = el.querySelector(".cam"); cam.style.transformOrigin = `${(s.x + s.w / 2) * P}px ${(s.y + s.h / 2) * P}px`; document.body.classList.add("diving"); const dx = innerWidth / 2 - (s.x + s.w / 2) * P, dy = innerHeight / 2 - (s.y + s.h / 2) * P; await cam.animate([{ transform: "none" }, { transform: `translate(${dx}px,${dy}px) scale(${z})` }], { duration: 760, easing: "cubic-bezier(.6,0,.3,1)", fill: "forwards" }).finished.catch(() => {}); },
  leave() { if (!el) return; document.body.classList.remove("diving"); for (const a of el.querySelector(".cam").getAnimations()) { a.reverse(); a.finished.then(() => a.cancel()).catch(() => {}); } },
};

function size() { if (!el) return; const r = el.getBoundingClientRect(); if (!r.width || !r.height) return; P = Math.max(2, r.height > r.width ? Math.floor(Math.min(r.width / 170, r.height / 250)) : Math.round(r.height / 262)); const w = Math.ceil(r.width / P), hh = Math.ceil(r.height / P); if (w === W && hh === H) return; W = w; H = hh; cv.width = W; cv.height = H; cv.style.width = W * P + "px"; cv.style.height = H * P + "px"; places.clear(); if (now) { now = { ...build(now.id), id: now.id }; old = null; pan = 1; crt.classList.remove("off"); place(); } else if (ready) room.go(ready); }
function build(id) {
  let o = places.get(id); if (o) return o;
  const wide = W > 300; let p = new Px(W, H), d = Math.max(wide ? Math.min(H - 78, 184) : 140, 140);
  const cx = wide ? Math.round(Math.min(W * 0.64, W - 128)) : Math.round(W / 2);
  let s = (PLACES[id] ?? pc)(p, cx, d);
  // Pe ecranele în picioare, calculatorul coboară cât să nu intre sub bara de sus.
  for (let i = 0; i < 6 && !wide && s.scr.y < 64 / P; i++) { p = new Px(W, H); d += Math.max(6, Math.ceil(64 / P) - s.scr.y); s = (PLACES[id] ?? pc)(p, cx, d); }
  const { base, glow } = light(p, s, HOUR[theme]), b = new OffscreenCanvas(W, H); b.getContext("2d").putImageData(base, 0, 0);
  o = { ...s, d, base: b, glow, albedo: p.c, lit: new OffscreenCanvas(W, H), seed: ORDER.indexOf(id) + 3 }; places.set(id, o); if (places.size > 4) places.delete(places.keys().next().value); o.fresh = true; return o;
}
function tintOf(o) { const im = new ImageData(W, H), k = HOUR[theme].crt / 255; for (let i = 0; i < o.glow.length; i++) { const q = o.glow[i] * k; if (!q) continue; im.data[i * 4] = o.albedo[i * 3] * col[0] * q; im.data[i * 4 + 1] = o.albedo[i * 3 + 1] * col[1] * q; im.data[i * 4 + 2] = o.albedo[i * 3 + 2] * col[2] * q; im.data[i * 4 + 3] = 255; } o.lit.getContext("2d").putImageData(im, 0, 0); o.fresh = false; }
function tint() { { col = tone(pg, pic.width, pic.height); document.documentElement.style.setProperty("--ray", `rgb(${col.join(",")})`); } if (now) tintOf(now); }
function place() { if (!now || !crt) return; const s = now.scr; document.documentElement.style.setProperty("--tube", `${Math.round((s.y + s.h) * P)}px`); document.documentElement.style.setProperty("--desk", `${now.d * P}px`); crt.style.cssText = `left:${s.x * P}px;top:${s.y * P}px;width:${s.w * P}px;height:${s.h * P}px`; if (now.fresh) tintOf(now); if (pan === 1) { composite(now, 0, performance.now() / 1000); if (!shot) draw(1); } }

function draw(t) {
  const w = pic.width, hh = pic.height;
  if (shot) { pg.fillStyle = "#000"; pg.fillRect(0, 0, w, hh); const k = Math.max(w / shot.width, hh / shot.height), a = shot.width / shot.height, f = a > 1.15 ? k : Math.min(w / shot.width, hh / shot.height); pg.imageSmoothingEnabled = true; if (a <= 1.15) { pg.globalAlpha = 0.4; pg.drawImage(shot, (w - shot.width * k) / 2, (hh - shot.height * k) / 2, shot.width * k, shot.height * k); pg.globalAlpha = 1; } pg.drawImage(shot, (w - shot.width * f) / 2, (hh - shot.height * f) / 2, shot.width * f, shot.height * f); }
  else if (typeof shown === "function") shown(pg, w, hh, t);
  else if (shown) paint(pic, shown, t);
  else { pg.fillStyle = "#06080C"; pg.fillRect(0, 0, w, hh); pg.fillStyle = "#3AFF7A"; if (Math.floor(t * 2) % 2) pg.fillRect(12, 14, 7, 9); }
}
function composite(o, x, t) {
  const H0 = HOUR[theme]; g.setTransform(1, 0, 0, 1, Math.round(x), 0); g.drawImage(o.base, 0, 0);
  const fl = calm.matches ? 1 : 0.94 + 0.06 * Math.sin(t * 13) * Math.sin(t * 5.1); g.globalCompositeOperation = "lighter"; g.globalAlpha = (pan < 1 && o === now ? pan : 1) * fl; g.drawImage(o.lit, 0, 0);
  if (H0.lamp[0]) { const L = o.lamp, gr = g.createRadialGradient(L.x, L.y, 1, L.x, L.y, 20); gr.addColorStop(0, `rgba(255,210,140,${0.75 * H0.lamp[0]})`); gr.addColorStop(1, "rgba(255,170,80,0)"); g.globalAlpha = 1; g.fillStyle = gr; g.fillRect(L.x - 20, L.y - 20, 40, 40); }
  g.globalCompositeOperation = "source-over"; g.globalAlpha = 1; outside(g, o.win, H0, t, o.seed); o.live(g, t, { busy, mhz });
  // praful din lumină
  if (!calm.matches) { const r = rng(77); for (let i = 0; i < 16; i++) { const a = r() * 6.28, q = (t * (0.016 + r() * 0.02) + r()) % 1; g.fillStyle = `rgba(255,230,190,${0.34 * Math.sin(q * Math.PI)})`; g.fillRect(Math.round(o.lamp.x - 30 + r() * 90 + Math.sin(t * 0.4 + a) * 9), Math.round(o.lamp.y + 70 - q * 80), 1, 1); } }
}
function frame(ms) {
  raf = requestAnimationFrame(frame); if (document.hidden || !now || ms - last < (calm.matches ? 1000 : 40) || (!stagebox.hidden && !stagebox.classList.contains("dim"))) return;
  const dt = Math.min(0.1, (ms - last) / 1000); last = ms; const t = ms / 1000;
  if (pan < 1) { pan = Math.min(1, pan + dt / 0.72); const e = pan < 0.5 ? 4 * pan ** 3 : 1 - (-2 * pan + 2) ** 3 / 2; composite(old, -old.dir * e * W, t); composite(now, old.dir * (1 - e) * W, t); g.setTransform(1, 0, 0, 1, 0, 0); crt.classList.add("off"); if (pan === 1) { old = null; crt.classList.remove("off"); sw = ms; } }
  else composite(now, 0, t);
  // comutarea canalului: o clipă de purici
  if (ms - sw < 210 && !calm.matches) { hiss = true; const im = pg.createImageData(pic.width, pic.height); for (let i = 0; i < im.data.length; i += 4) { const v = Math.random() * 190; im.data[i] = v; im.data[i + 1] = v; im.data[i + 2] = v * 1.1; im.data[i + 3] = 255; } pg.putImageData(im, 0, 0); }
  else if (!shot || hiss || ms - sw < 400) { hiss = false; draw(t); }
}

/** Calculatorul secțiunii cu titlul pe ecran, în culorile unei teme. Întoarce funcția care mișcă imaginea de pe ecran. */
const cards = new Map();
export function postcard(canvas, id, x, img, th) {
  const w = canvas.width, hh = canvas.height, key = [id, th, w, hh].join(), c = canvas.getContext("2d", { willReadFrequently: true }), H0 = HOUR[th] ?? { ...HOUR.dark, amb: [0.46, 0.46, 0.52] };
  const pal = { ember: PALETTES.ember, green: PALETTES.green, dos: PALETTES.dos, commodore: PALETTES.c64, spectrum: PALETTES.zx }[th];
  let k = cards.get(key);
  if (!k) { const p = new Px(w, hh), o = (PLACES[id] ?? pc)(p, Math.round(w / 2), hh - 27); k = { o, im: light(p, o, H0).base }; cards.set(key, k); if (cards.size > 12) cards.delete(cards.keys().next().value); }
  const { o, im } = k, s = new OffscreenCanvas(o.scr.w, o.scr.h), q = s.getContext("2d", { willReadFrequently: true });
  const screen = (t) => { if (img) { const f = Math.max(s.width / img.width, s.height / img.height); q.drawImage(img, (s.width - img.width * f) / 2, (s.height - img.height * f) / 2, img.width * f, img.height * f); } else if (x) paint(s, x, t, undefined); if (pal) quantize(q, s.width, s.height, pal, 0.8); c.drawImage(s, o.scr.x, o.scr.y); };
  c.putImageData(im, 0, 0); outside(c, o.win, H0, 1, 4); o.live(c, 1, { mhz }); if (pal) quantize(c, w, hh, pal, 0.8);
  screen(2); const t0 = performance.now(); return img ? null : () => screen(2 + (performance.now() - t0) / 1000);
}
