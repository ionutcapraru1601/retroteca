// Desene proprii, în pixeli: fiecare titlu fără copertă primește o scenă a lui, în culorile mașinii pe care rulează.

export const hash = (s) => { let a = 2166136261; for (const c of s) { a ^= c.codePointAt(0); a = Math.imul(a, 16777619); } return a >>> 0; };
export const rng = (seed) => () => { seed = (seed + 0x6d2b79f5) | 0; let z = Math.imul(seed ^ (seed >>> 15), 1 | seed); z = (z + Math.imul(z ^ (z >>> 7), 61 | z)) ^ z; return ((z ^ (z >>> 14)) >>> 0) / 4294967296; };
const hex = (s) => s.match(/.{6}/g).map((c) => [parseInt(c.slice(0, 2), 16), parseInt(c.slice(2, 4), 16), parseInt(c.slice(4, 6), 16)]);

export const PALETTES = {
  c64: hex("000000FFFFFF68372B70A4B26F3D86588D43352879B8C76F6F4F254339009A67594444446C6C6C9AD2846C5EB5959595"),
  zx: hex("0000000000D7D70000D700D700D70000D7D7D7D700D7D7D70000FFFF0000FF00FF00FF0000FFFFFFFF00FFFFFF"),
  ega: hex("0000000000AA00AA0000AAAAAA0000AA00AAAA5500AAAAAA5555555555FF55FF5555FFFFFF5555FF55FFFFFF55FFFFFF"),
  dos: hex("0000000000540000A80000FC5454FC00A8A8A8A8A8FFFFFFFFFF54"),
  ember: hex("120B024A2E046E4504A86C00D98E00FFB000FFD978"),
  green: hex("020A04053A17006B2B009C4000C85300E060A8FFC6"),
};
export const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5].map((v) => (v + 0.5) / 16 - 0.5);

/** Reduce imaginea la culorile unei mașini, cu punctarea din epocă. Fără paletă: cele 256 de culori VGA. */
export function quantize(ctx, w, h, pal, force = 1) {
  const im = ctx.getImageData(0, 0, w, h), d = im.data;
  const amp = pal ? 54 * force : 44, lift = pal === PALETTES.zx ? 1.3 : 1;
  for (let y = 0, i = 0; y < h; y++) for (let x = 0; x < w; x++, i += 4) {
    const b = BAYER[(y & 3) * 4 + (x & 3)] * amp, r = d[i] * lift + b, g = d[i + 1] * lift + b, l = d[i + 2] * lift + b;
    if (!pal) { d[i] = Math.round(r / 51) * 51; d[i + 1] = Math.round(g / 42.5) * 42.5; d[i + 2] = Math.round(l / 51) * 51; continue; }
    let best = 1e9, p = pal[0];
    for (const c of pal) { const e = (r - c[0]) ** 2 * 0.3 + (g - c[1]) ** 2 * 0.59 + (l - c[2]) ** 2 * 0.11; if (e < best) { best = e; p = c; } }
    d[i] = p[0]; d[i + 1] = p[1]; d[i + 2] = p[2];
  }
  ctx.putImageData(im, 0, 0);
}

const WORDS = [
  ["space", /\bstar|\bstel|\bnav[ae]|space|spa[țt]i|galax|cosm|alien|orbit|rocket|rachet|planet|luna|moon|astro|xenon|invader|uridium/i],
  ["road", /rac(e|ing)|rally|driv|curs[aă]|speed|vitez|motor|prix|\bcar\b|bike|kart|road|[sș]osea/i],
  ["sea", /\bsea\b|ship|pirat|corab|\bm[aă]r(ii|ilor)\b|marea|ocean|submarin|marin|sail|navy|fish/i],
  ["dungeon", /dungeon|maze|labirint|tomb|crypt|catacomb|cave|cavern|pe[șs]ter|mine\b|miner/i],
  ["castle", /cast(le|el)|dragon|dracul|vamp|knight|cavaler|magi|wizard|night|noapte|ghost|goblin|sword|sabi/i],
  ["city", /city|ora[șs]|street|polic|ninja|cop\b|urban|metro|tower/i],
  ["snow", /\bice\b|snow|ghea[țt]|winter|iarn|\bski|munte|mountain|arctic|frost/i],
  ["desert", /egypt|pyramid|piramid|desert|de[șs]ert|sahara|pharao|sand/i],
  ["jungle", /jungl|jump|bitu|caset|monkey|forest|p[aă]dur|livad|garden|island|insul/i],
];
const GAME = ["space", "road", "castle", "sea", "dungeon", "city", "snow", "jungle", "desert"], APP = ["cube", "bars", "type"];
export const sceneOf = (x) => (x.kind === "app" ? APP[hash(x.name) % APP.length] : WORDS.find(([, re]) => re.test(x.name))?.[0] ?? GAME[hash(x.name) % GAME.length]);
export const paletteOf = (x) => (x.section === "spectrum" ? PALETTES.zx : x.section === "commodore" ? (x.machine === "x16" ? null : PALETTES.c64) : x.year && x.year < 1990 ? PALETTES.ega : null);

const TAU = Math.PI * 2;
const wave = (a, b, x) => Math.sin(x * a + b);

/** Desenează scena titlului `x` la momentul `t` (secunde). */
export function scene(ctx, w, h, x, t = 0) {
  const r = rng(hash(x.name)), R = (a, b, c, d, col) => { ctx.fillStyle = col; ctx.fillRect(Math.round(a), Math.round(b), Math.max(1, Math.round(c)), Math.max(1, Math.round(d))); };
  const sky = (...c) => { const g = ctx.createLinearGradient(0, 0, 0, h); c.forEach((k, i) => g.addColorStop(i / (c.length - 1), k)); ctx.fillStyle = g; ctx.fillRect(0, 0, w, h); };
  const disc = (cx, cy, rad, col) => { ctx.fillStyle = col; ctx.beginPath(); ctx.arc(cx, cy, rad, 0, TAU); ctx.fill(); };
  const poly = (col, ...p) => { ctx.fillStyle = col; ctx.beginPath(); for (let i = 0; i < p.length; i += 2) ctx.lineTo(p[i], p[i + 1]); ctx.fill(); };
  const stars = (n, v = 0, to = h) => { for (let i = 0; i < n; i++) { const s = 1 + (i % 3), px = (((r() * w - t * v * s) % w) + w) % w, py = r() * to, on = Math.sin(t * 2 + i) > -0.8; if (on) R(px, py, 1, 1, ["#FFFFFF", "#9FB4E8", "#C9A0E0"][i % 3]); } };
  const ridge = (base, amp, f, col, off = 0) => { const a = r() * 9, b = r() * 9; ctx.fillStyle = col; for (let i = 0; i < w; i++) { const y = base - amp * (0.55 + 0.45 * wave(f, a + off, i)) - amp * 0.35 * wave(f * 2.7, b + off * 2, i); ctx.fillRect(i, Math.round(y), 1, h); } };
  const hue = Math.floor(r() * 4), u = w / 80, m = Math.min(w, h), low = h * 0.72;

  const S = {
    space() {
      sky("#05040F", ["#1A0B3A", "#06243F", "#2C0A22", "#0B2A22"][hue], "#05040F"); stars(70, 5);
      const pr = m * (0.24 + r() * 0.1), px = w * 0.7, py = h * 0.36, c = [["#F2A65A", "#7A2E1D"], ["#7FD6E8", "#123F6B"], ["#E88AA8", "#5A1740"], ["#A8E07A", "#1D5A3A"]][hue];
      const g = ctx.createRadialGradient(px - pr * 0.45, py - pr * 0.45, 1, px, py, pr); g.addColorStop(0, c[0]); g.addColorStop(1, c[1]); ctx.fillStyle = g; ctx.beginPath(); ctx.arc(px, py, pr, 0, TAU); ctx.fill();
      ctx.save(); ctx.beginPath(); ctx.arc(px, py, pr, 0, TAU); ctx.clip(); for (let i = 0; i < 5; i++) R(px - pr, py - pr + r() * pr * 2, pr * 2, 1 + r() * 2, c[1] + "88"); ctx.restore();
      ctx.strokeStyle = c[0]; ctx.lineWidth = Math.max(1, u * 1.6); ctx.beginPath(); ctx.ellipse(px, py, pr * 1.7, pr * 0.38, -0.35, -0.3, Math.PI + 0.3); ctx.stroke();
      const sx = w * 0.3 + Math.sin(t * 0.7) * 3, sy = low + Math.sin(t * 1.3) * 3, k = m / 60;
      poly("#C9D4E6", sx - 9 * k, sy - 5 * k, sx + 12 * k, sy, sx - 9 * k, sy + 5 * k, sx - 5 * k, sy); poly("#6F7FA0", sx - 9 * k, sy + 5 * k, sx + 12 * k, sy, sx - 5 * k, sy); R(sx - 1 * k, sy - 2 * k, 4 * k, 2 * k, "#3FD0FF");
      R(sx - (14 + (Math.floor(t * 12) % 3) * 2) * k, sy - 1 * k, 6 * k, 2 * k, "#FFC04A");
      const z = (t * 46) % (w * 1.1); R(sx + 12 * k + z, sy, 7 * k, 1, "#FF5A5A");
    },
    road() {
      sky(...[["#24104F", "#C2385A", "#FFB25A"], ["#0A2A5E", "#4FA3D8", "#F4E3B0"], ["#14052E", "#5A1D6B", "#F0785A"], ["#0B3040", "#2FA08A", "#F2D27A"]][hue]);
      const hz = h * 0.5; disc(w * 0.5, hz - 2, m * 0.15, "#FFE58A"); ridge(hz + 1, h * 0.13, 0.13, "#3A1A4A", t * 0.1);
      for (let y = Math.floor(hz); y < h; y++) {
        const z = 1 / ((y - hz + 1.2) / (h - hz)), band = Math.floor(z * 3 + t * 9) & 1, rw = (w * 0.62) / z, c = w / 2 + Math.sin(t * 0.5) * z * 3;
        R(0, y, w, 1, band ? "#2F7A3A" : "#276A32"); R(c - rw * 0.58, y, rw * 1.16, 1, band ? "#E8E8E8" : "#C8362E"); R(c - rw / 2, y, rw, 1, "#3C3F49"); if (band) R(c - rw * 0.02, y, rw * 0.04 + 1, 1, "#F2F2F2");
      }
      const k = m / 60, cx = w * 0.5 + Math.sin(t * 0.9) * 5 * k, cy = h - 13 * k, body = ["#D8342C", "#2C6BD8", "#E8B020", "#D8D8E0"][hue];
      R(cx - 11 * k, cy + 6 * k, 6 * k, 5 * k, "#15151A"); R(cx + 5 * k, cy + 6 * k, 6 * k, 5 * k, "#15151A"); R(cx - 10 * k, cy + 1 * k, 20 * k, 7 * k, body); poly(body, cx - 7 * k, cy + 1 * k, cx - 5 * k, cy - 4 * k, cx + 5 * k, cy - 4 * k, cx + 7 * k, cy + 1 * k); R(cx - 4 * k, cy - 3 * k, 8 * k, 3 * k, "#1E2A40"); R(cx - 9 * k, cy + 3 * k, 3 * k, 2 * k, "#FF7A5A"); R(cx + 6 * k, cy + 3 * k, 3 * k, 2 * k, "#FF7A5A");
    },
    castle() {
      sky(...[["#070A26", "#2A2466", "#8A4A86"], ["#04141F", "#124A5A", "#5AA08A"], ["#16041A", "#5A1436", "#D0603A"], ["#050818", "#1C3A7A", "#9AA8D8"]][hue]); stars(36, 0, h * 0.55);
      disc(w * 0.74, h * 0.24, m * 0.14, "#F4EBC8"); disc(w * 0.74 - m * 0.04, h * 0.24 - m * 0.03, m * 0.028, "#D9CDA0"); ridge(h * 0.72, h * 0.16, 0.09, "#1B1640");
      const k = m / 60, c = "#0B0920", bx = w * 0.4, by = h * 0.8, tower = (x0, tw, th) => { R(x0, by - th, tw, th + h, c); for (let i = 0; i < tw; i += 4 * k) R(x0 + i, by - th - 2 * k, 2 * k, 3 * k, c); };
      tower(bx - 22 * k, 9 * k, 22 * k); tower(bx - 13 * k, 26 * k, 14 * k); tower(bx + 12 * k, 10 * k, 30 * k); tower(bx - 5 * k, 8 * k, 36 * k);
      poly(c, bx - 7 * k, by - 37 * k, bx - 1 * k, by - 50 * k, bx + 5 * k, by - 37 * k); poly(c, bx + 11 * k, by - 31 * k, bx + 17 * k, by - 41 * k, bx + 23 * k, by - 31 * k);
      for (const [a, b] of [[-19, 14], [-2, 28], [-2, 19], [15, 22], [15, 12], [4, 7]]) if (Math.sin(t * 3 + a * 7) > -0.93) R(bx + a * k, by - b * k, 2 * k, 3 * k, "#FFC65A");
      R(bx - 3 * k, by - 6 * k, 6 * k, 8 * k, "#3A1E12"); ridge(h * 0.93, h * 0.08, 0.07, "#06040F");
      for (let i = 0; i < 4; i++) { const px = ((r() * w + t * (7 + i * 3)) % (w + 12)) - 6, py = h * (0.18 + r() * 0.25) + Math.sin(t * 2 + i) * 2, f = Math.sin(t * 9 + i * 2) > 0 ? -1 : 1; R(px, py, 1, 1, c); R(px - 2, py + f, 2, 1, c); R(px + 1, py + f, 2, 1, c); }
    },
    sea() {
      sky(...[["#10204F", "#D0605A", "#FFC878"], ["#0A3A6A", "#5AB0DC", "#DFF2F0"], ["#04081E", "#1D2F66", "#4A6AA8"], ["#3A1030", "#C04A4A", "#F0B050"]][hue]); const hz = h * 0.56; disc(w * 0.28, hz - m * 0.05, m * 0.13, "#FFF0B0");
      const g = ctx.createLinearGradient(0, hz, 0, h); g.addColorStop(0, "#2E7FA8"); g.addColorStop(1, "#06243F"); ctx.fillStyle = g; ctx.fillRect(0, hz, w, h);
      for (let y = Math.floor(hz) + 1; y < h; y += 2) { const d = (y - hz) / (h - hz); for (let i = 0; i < 7; i++) R((((r() * w + t * (4 + d * 14) * (i % 2 ? 1 : -1)) % w) + w) % w, y, 2 + d * 8, 1, i % 3 ? "#5FB4D0" : "#F2D89A"); }
      const k = m / 60, sx = w * 0.6, sy = hz + 5 * k + Math.sin(t * 1.2) * 1.4; poly("#4A2412", sx - 19 * k, sy - 2 * k, sx + 21 * k, sy - 4 * k, sx + 14 * k, sy + 6 * k, sx - 14 * k, sy + 6 * k); R(sx - 17 * k, sy, 34 * k, 1, "#C98A3A");
      for (const [a, b, c] of [[-11, 21, 9], [1, 29, 12], [13, 20, 8]]) { R(sx + a * k, sy - b * k, 1 * k, b * k, "#2A140A"); poly("#F2E6C8", sx + (a - c * 0.5) * k, sy - (b - 3) * k, sx + (a + c * 0.5) * k, sy - (b - 3) * k, sx + (a + c * 0.72) * k, sy - 6 * k, sx + (a - c * 0.35) * k, sy - 6 * k); R(sx + (a - c * 0.4) * k, sy - b * 0.5 * k, c * k, 1 * k, "#C8362E"); }
      poly("#1A1A22", sx + 1 * k, sy - 29 * k, sx + 10 * k, sy - (27 + Math.sin(t * 5)) * k, sx + 1 * k, sy - 25 * k);
    },
    dungeon() {
      sky("#08060C", "#08060C"); const cx = w / 2, cy = h * 0.47, tones = [["#6A5A7A", "#4C3F5E"], ["#7A6248", "#58442F"], ["#4F6E62", "#37503F"], ["#5A6A8A", "#3F4C68"]][hue], flick = 0.86 + 0.14 * Math.sin(t * 11) * Math.sin(t * 7.3);
      for (let i = 0; i < 6; i++) { const a = Math.pow(0.66, i), b = a * 0.66, sh = Math.max(0.1, (1 - i * 0.17) * flick), side = (s, c) => poly(c, cx + s * w * 0.62 * a, cy - h * 0.6 * a, cx + s * w * 0.62 * b, cy - h * 0.6 * b, cx + s * w * 0.62 * b, cy + h * 0.6 * b, cx + s * w * 0.62 * a, cy + h * 0.6 * a);
        ctx.globalAlpha = sh; side(-1, tones[0]); side(1, tones[1]); poly("#2E2836", cx - w * 0.62 * a, cy + h * 0.6 * a, cx + w * 0.62 * a, cy + h * 0.6 * a, cx + w * 0.62 * b, cy + h * 0.6 * b, cx - w * 0.62 * b, cy + h * 0.6 * b); poly("#1C1826", cx - w * 0.62 * a, cy - h * 0.6 * a, cx + w * 0.62 * a, cy - h * 0.6 * a, cx + w * 0.62 * b, cy - h * 0.6 * b, cx - w * 0.62 * b, cy - h * 0.6 * b);
        ctx.strokeStyle = "#0A080E"; ctx.lineWidth = 1; for (let j = 1; j < 5; j++) for (const s of [-1, 1]) { const f = -0.6 + j * 0.24; ctx.beginPath(); ctx.moveTo(cx + s * w * 0.62 * a, cy + h * f * a); ctx.lineTo(cx + s * w * 0.62 * b, cy + h * f * b); ctx.stroke(); } ctx.globalAlpha = 1; }
      const k = m / 60; for (const s of [-1, 1]) { const tx = cx + s * w * 0.31, ty = cy - 3 * k; const g = ctx.createRadialGradient(tx, ty, 0, tx, ty, 17 * k * flick); g.addColorStop(0, "rgba(255,180,70,.85)"); g.addColorStop(1, "rgba(255,120,30,0)"); ctx.fillStyle = g; ctx.fillRect(0, 0, w, h); R(tx - 1 * k, ty, 2 * k, 7 * k, "#5A3A1E"); R(tx - 2 * k, ty - 4 * k, 4 * k, 4 * k, "#FF9A2A"); R(tx - 1 * k, ty - (6 + (Math.floor(t * 9) % 2)) * k, 2 * k, 4 * k, "#FFE88A"); }
      const gx = cx + Math.sin(t) * 2, gy = cy + 3 * k; R(gx - 4 * k, gy - 6 * k, 8 * k, 9 * k, "#B8E0D8"); R(gx - 3 * k, gy - 7 * k, 6 * k, 1 * k, "#B8E0D8"); for (let i = 0; i < 4; i += 2) R(gx + (i - 4 + (Math.floor(t * 5) % 2)) * k + 1, gy + 3 * k, 2 * k, 2 * k, "#B8E0D8"); R(gx - 2 * k, gy - 4 * k, 1.4 * k, 2 * k, "#101018"); R(gx + 1 * k, gy - 4 * k, 1.4 * k, 2 * k, "#101018");
    },
    city() {
      sky(...[["#08061E", "#3A1F6A", "#E0607A"], ["#03121E", "#0F4A66", "#6AC0B0"], ["#120818", "#58203A", "#F09040"], ["#050A20", "#24408A", "#B8A0E0"]][hue]); stars(24, 0, h * 0.4);
      for (let l = 0; l < 3; l++) { let px = -((t * (2 + l * 4)) % 26) - 26; const col = ["#2A2050", "#1A1438", "#0B0920"][l]; for (let i = 0; i < 40 && px < w; i++) { const q = rng(hash(x.name) + l * 99 + i + Math.floor((t * (2 + l * 4)) / 26) * 1), bw = 7 + q() * 11, bh = h * (0.24 + q() * 0.34 - l * 0.05), y0 = h - bh - h * (0.14 - l * 0.07); R(px, y0, bw, h, col); if (q() > 0.6) R(px + bw / 2, y0 - 4, 1, 4, col); for (let yy = y0 + 3; yy < h; yy += 4) for (let xx = px + 2; xx < px + bw - 2; xx += 3) if (q() > 0.62) R(xx, yy, 1, 2, ["#8A70C8", "#FFC65A", "#FFE9A8"][l]); px += bw + 1; } }
      const k = m / 60, sx = w * (0.5 + 0.28 * Math.sin(t * 0.5)), sy = h * 0.24 + Math.sin(t * 1.7) * 2; poly("rgba(190,255,220,.22)", sx - 4 * k, sy, sx + 4 * k, sy, sx + 15 * k, h, sx - 15 * k, h); ctx.fillStyle = "#C8D4E0"; ctx.beginPath(); ctx.ellipse(sx, sy, 12 * k, 3.4 * k, 0, 0, TAU); ctx.fill(); disc(sx, sy - 2 * k, 5 * k, "#6AD0E8"); for (let i = -1; i < 2; i++) R(sx + i * 7 * k - 1, sy, 2 * k, 1 * k, (Math.floor(t * 5) + i) % 3 ? "#FF6A5A" : "#FFF0A0");
    },
    snow() {
      sky(...[["#122A5A", "#6AA0D8", "#F4E8E0"], ["#1E1440", "#8A5AA0", "#FFC8A8"], ["#06182E", "#2E6A90", "#BFE8F0"], ["#2A1038", "#C85A70", "#FFE0B0"]][hue]); ridge(h * 0.62, h * 0.34, 0.075, "#7C90BC"); ridge(h * 0.74, h * 0.28, 0.1, "#4A5E92"); ridge(h * 0.86, h * 0.12, 0.06, "#DCE8F6");
      const k = m / 60; for (let i = 0; i < 9; i++) { const px = r() * w, py = h * (0.8 + r() * 0.14); for (let j = 0; j < 4; j++) poly(j % 2 ? "#1C4A40" : "#163A34", px - (7 - j * 1.5) * k, py - j * 4 * k, px, py - (j * 4 + 8) * k, px + (7 - j * 1.5) * k, py - j * 4 * k); R(px - 1, py, 2, 3 * k, "#3A2418"); }
      const sx = ((t * 15) % (w * 1.3)) - w * 0.15, sy = h * 0.9 + Math.sin(t * 2) * 1.5; R(sx - 7 * k, sy + 3 * k, 15 * k, 1, "#20304A"); R(sx - 1.5 * k, sy - 6 * k, 4 * k, 6 * k, "#D8342C"); R(sx - 1.5 * k, sy, 4 * k, 3 * k, "#20304A"); R(sx - 1 * k, sy - 9 * k, 3 * k, 3 * k, "#F0C8A0"); R(sx - 1 * k, sy - 10 * k, 3 * k, 1 * k, "#F0C020");
      for (let i = 0; i < 60; i++) R((((r() * w + Math.sin(t + i) * 3 - t * 5) % w) + w) % w, (r() * h + t * (9 + (i % 4) * 5)) % h, 1, 1, "#FFFFFF");
    },
    jungle() {
      sky(...[["#2A7AC8", "#8AD0F0"], ["#1A4A5A", "#F0C070"], ["#3A2A7A", "#F08A9A"], ["#1C5A4A", "#C0E8A0"]][hue]); const k = m / 60; for (let i = 0; i < 4; i++) { const px = ((r() * w * 1.4 - t * 3 + w * 2) % (w * 1.4)) - w * 0.2, py = h * (0.1 + r() * 0.2); R(px, py, 16 * k, 4 * k, "#F4FAFF"); R(px + 4 * k, py - 3 * k, 8 * k, 4 * k, "#F4FAFF"); } ridge(h * 0.72, h * 0.18, 0.09, "#2F8A5A"); ridge(h * 0.82, h * 0.14, 0.14, "#1F6A44");
      const plat = (px, py, n) => { for (let i = 0; i < n; i++) { R(px + i * 7 * k, py, 7 * k - 1, 3 * k, "#7AD04A"); R(px + i * 7 * k, py + 3 * k, 7 * k - 1, 4 * k, "#8A5A2E"); R(px + i * 7 * k + 1, py + 4 * k, 2 * k, 1 * k, "#B07A44"); } };
      plat(0, h - 7 * k, 14); plat(0, h - 7 * k, Math.ceil(w / (7 * k))); plat(w * 0.1, h * 0.66, 3); plat(w * 0.5, h * 0.5, 4); plat(w * 0.72, h * 0.72, 3);
      for (let i = 0; i < 3; i++) { const c = Math.abs(Math.sin(t * 4 + i)); R(w * 0.53 + i * 9 * k - 2 * k * c, h * 0.5 - 8 * k, 4 * k * c + 1, 5 * k, "#FFD84A"); }
      const px = w * 0.32 + Math.sin(t * 0.9) * w * 0.14, j = Math.abs(Math.sin(t * 2.6)) * 15 * k, py = h - 7 * k - j; R(px - 4 * k, py - 9 * k, 8 * k, 6 * k, "#E8EEF4"); R(px - 3 * k, py - 7.6 * k, 6 * k, 3 * k, "#16324A"); R(px - 2 * k, py - 7 * k, 1.4 * k, 1.6 * k, "#5AF0FF"); R(px + 1 * k, py - 7 * k, 1.4 * k, 1.6 * k, "#5AF0FF"); R(px - 3 * k, py - 3 * k, 6 * k, 2 * k, "#E8902A"); R(px - 4 * k, py - 1 * k, 3 * k, 1.4 * k, "#3A4658"); R(px + 1 * k, py - 1 * k, 3 * k, 1.4 * k, "#3A4658"); R(px, py - 12 * k, 1, 3 * k, "#3A4658");
    },
    desert() {
      sky(...[["#2A2A7A", "#F0705A", "#FFD88A"], ["#1A6AA8", "#A8D8E0", "#F8E0A8"], ["#060A2A", "#3A2A6A", "#C07A7A"], ["#4A1030", "#E05A3A", "#FFC85A"]][hue]); disc(w * 0.68, h * 0.34, m * 0.11, "#FFF2C0"); const k = m / 60;
      const pyr = (cx, s, y) => { poly("#E8B45A", cx - s, y, cx, y - s * 0.9, cx + s * 0.25, y); poly("#9A5A30", cx, y - s * 0.9, cx + s, y, cx + s * 0.25, y); for (let i = 1; i < 6; i++) R(cx - (s * i) / 6, y - s * 0.9 + (s * 0.9 * i) / 6, (s * i) / 5, 1, "#C08A40"); };
      pyr(w * 0.72, 18 * k, h * 0.76); pyr(w * 0.34, 29 * k, h * 0.78); ridge(h * 0.86, h * 0.1, 0.07, "#D89A4A"); ridge(h * 0.97, h * 0.1, 0.05, "#B0702E");
      for (let i = 0; i < 3; i++) { const px = ((t * 5 + i * 15 * k) % (w * 1.4)) - w * 0.1, py = h * 0.83 + Math.sin(px * 0.07) * 2, l = Math.floor(t * 4 + i) % 2; R(px - 4 * k, py - 3 * k, 8 * k, 3 * k, "#3A1E10"); R(px - 1 * k, py - 5 * k, 3 * k, 2 * k, "#3A1E10"); R(px + 4 * k, py - 7 * k, 1.4 * k, 5 * k, "#3A1E10"); R(px + 4 * k, py - 8 * k, 3 * k, 1.5 * k, "#3A1E10"); R(px - 3 * k - l, py, 1, 4 * k, "#3A1E10"); R(px + 3 * k + l - 1, py, 1, 4 * k, "#3A1E10"); }
    },
    cube() {
      sky(...[["#0B2A4A", "#1F6A8A"], ["#2A1A3A", "#8A3A5A"], ["#12352A", "#3A8A5A"], ["#3A2410", "#B06A2A"]][hue]); ctx.strokeStyle = "rgba(255,255,255,.14)"; ctx.lineWidth = 1; for (let i = 0; i < w + h; i += 9) { ctx.beginPath(); ctx.moveTo(i, 0); ctx.lineTo(i - h * 0.6, h); ctx.stroke(); }
      const a = t * 0.8 + 0.6, b = 0.5 + Math.sin(t * 0.4) * 0.2, s = m * 0.27, P = []; for (const X of [-1, 1]) for (const Y of [-1, 1]) for (const Z of [-1, 1]) { const x1 = X * Math.cos(a) - Z * Math.sin(a), z1 = X * Math.sin(a) + Z * Math.cos(a), y1 = Y * Math.cos(b) - z1 * Math.sin(b), z2 = Y * Math.sin(b) + z1 * Math.cos(b), d = 3.4 / (4 + z2); P.push([w / 2 + x1 * s * d, h * 0.44 + y1 * s * d, z2]); }
      const F = [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]].map((f) => [f, f.reduce((q, i) => q + P[i][2], 0)]).sort((p, q) => q[1] - p[1]); F.slice(3).forEach(([f], i) => poly(["#F2C14A", "#4AC0D8", "#F0705A"][(f[1] + f[2]) % 3], ...f.flatMap((j) => P[j].slice(0, 2)))); void F;
    },
    bars() {
      sky(...[["#102A3A", "#1E5A6A"], ["#2A1030", "#6A2A5A"], ["#1A2A10", "#4A6A2A"], ["#101A3A", "#2A3A8A"]][hue]); const n = 7, bw = w / (n + 2), base = h * 0.84; for (let i = 0; i < 5; i++) R(bw, base - (i * h * 0.6) / 4, w - bw * 2, 1, "rgba(255,255,255,.16)");
      for (let i = 0; i < n; i++) { const v = (0.3 + 0.7 * r()) * (0.82 + 0.18 * Math.sin(t * 1.4 + i)) * h * 0.58, px = bw * (i + 1.1), c = [["#F2C14A", "#B07A1E", "#FFE39A"], ["#4AC0D8", "#1E7088", "#A8ECF8"], ["#F0705A", "#983020", "#FFB8A8"]][i % 3], e = bw * 0.24; R(px, base - v, bw * 0.62, v, c[0]); poly(c[1], px + bw * 0.62, base - v, px + bw * 0.62 + e, base - v - e, px + bw * 0.62 + e, base - e, px + bw * 0.62, base); poly(c[2], px, base - v, px + e, base - v - e, px + bw * 0.62 + e, base - v - e, px + bw * 0.62, base - v); }
    },
    type() {
      sky(...[["#1C2F6A", "#1C2F6A"], ["#0F4A44", "#0F4A44"], ["#4A1C2A", "#4A1C2A"], ["#3A3A44", "#3A3A44"]][hue]); const k = m / 60; R(w * 0.14, h * 0.12, w * 0.76, h * 0.8, "#00000066"); R(w * 0.1, h * 0.08, w * 0.76, h * 0.8, "#F2EEDF"); R(w * 0.1, h * 0.08, w * 0.76, 5 * k, "#C8362E"); R(w * 0.82, h * 0.08 + 1 * k, 3 * k, 3 * k, "#F2EEDF");
      let left = (t * 16) % 150; for (let l = 0; l < 9 && left > 0; l++) { let px = w * 0.15; const y = h * 0.2 + l * h * 0.07; while (px < w * 0.78 && left > 0) { const n = 2 + Math.floor(r() * 7), q = Math.min(n, left); R(px, y, q * k, 2 * k, l % 4 ? "#3A3A48" : "#2C5AA8"); px += (n + 2) * k; left -= n; } if (left <= 0 && Math.floor(t * 3) % 2) R(px, y - 1, 3 * k, 3 * k, "#C8362E"); }
    },
  };
  S[sceneOf(x)]();
}

/** Scena, gata redusă la culorile mașinii. */
export function paint(canvas, x, t = 0, pal = paletteOf(x)) {
  const ctx = canvas.getContext("2d", { willReadFrequently: true });
  scene(ctx, canvas.width, canvas.height, x, t);
  quantize(ctx, canvas.width, canvas.height, pal);
}

/** Culoarea care dă tonul unei imagini: lumina ecranului și a butoanelor. */
export function tone(ctx, w, h) {
  const d = ctx.getImageData(0, 0, w, h).data;
  let r = 0, g = 0, b = 0, n = 0.001;
  for (let i = 0; i < d.length; i += 16) { const hi = Math.max(d[i], d[i + 1], d[i + 2]), lo = Math.min(d[i], d[i + 1], d[i + 2]), k = ((hi - lo) / 255) ** 1.5 * hi + 0.4; r += d[i] * k; g += d[i + 1] * k; b += d[i + 2] * k; n += k; }
  const c = [r / n, g / n, b / n], m = Math.max(...c, 1);
  return c.map((v) => Math.round((v / m) * 255));
}
