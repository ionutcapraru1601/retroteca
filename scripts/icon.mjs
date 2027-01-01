// Iconița Retroteca: un monitor cu butonul de pornire, desenat din pătrate.
// node scripts/icon.mjs, apoi npx tauri icon ui/icon.svg
import { writeFileSync } from "node:fs";
const C = { L: "#FFF3D2", B: "#E2D0A6", D: "#9A845C", K: "#141B36", k: "#243056", Y: "#FFC93C", y: "#F09A28", G: "#5CE08A", 1: "#6FD3EC", 2: "#4468F2", 3: "#F5D44E", 4: "#EA9238", 5: "#DB5236" };
const ART = [
  ".LLLLLLLLLLLLLL.",
  "LBBBBBBBBBBBBBBD",
  "LBDKKKKKKKKKKDBD",
  "LBKkkkKKKKKKKKBD",
  "LBKkkYYKKKKKKKBD",
  "LBKkKYYYYKKKKKBD",
  "LBKKKYYYYYYKKKBD",
  "LBKKKyyyyKKKKKBD",
  "LBKKKyyKKKKKKKBD",
  "LBKKKKKKKKKKKKBD",
  "LBDKKKKKKKKKKDBD",
  "LBBBBBBBBBBGGBBD",
  ".DDDDDDDDDDDDDD.",
  "....DBBBBBBD....",
  "1112223333444555",
  "1112223333444555",
];
let s = "";
ART.forEach((r, y) => { for (let x = 0; x < 16; ) { const c = r[x]; let n = 1; while (r[x + n] === c) n++; if (c !== ".") s += `<path fill="${C[c]}" d="M${x} ${y}h${n}v1h-${n}z"/>`; x += n; } });
writeFileSync(new URL("../ui/icon.svg", import.meta.url), `<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 16 16" shape-rendering="crispEdges">${s}</svg>\n`);
