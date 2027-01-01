// Pregătește ui/vendor: fonturile și emulatoarele din browser. Se rulează cu `npm run assets`.
import { blocksFont } from "./blocks.mjs";
import { pixel8x8, pixelFont } from "./pixel.mjs";
import { unpack } from "./archive.mjs";
import { swap } from "./c64rom.mjs";
import { patch } from "./jsspeccy.mjs";
import { cpSync, existsSync, mkdirSync, readdirSync, rmSync, utimesSync, writeFileSync, readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const nm = join(root, "node_modules");
const out = join(root, "ui", "vendor");
const cp = (a, b) => { mkdirSync(dirname(b), { recursive: true }); cpSync(a, b, { recursive: true }); };

// Fonturi: latin și latin-ext, pentru diacriticele românești.
const fonts = { inter: ["Inter", [400, 500, 600, 700]], "space-grotesk": ["Space Grotesk", [500, 700]], "jetbrains-mono": ["JetBrains Mono", [400, 700]] };
const ranges = { "latin-ext": "U+0100-02BA,U+1E00-1E9F,U+1EF2-1EFF,U+2020,U+20A0-20AB", latin: "U+0000-00FF,U+0131,U+0152-0153,U+2000-206F,U+20AC,U+2122,U+2190-2193,U+2212" };
let css = "";
for (const [pkg, [family, weights]] of Object.entries(fonts))
  for (const w of weights)
    for (const [sub, range] of Object.entries(ranges)) {
      const f = `${pkg}-${sub}-${w}-normal.woff2`;
      const src = join(nm, "@fontsource", pkg, "files", f);
      if (!existsSync(src)) continue;
      cp(src, join(out, "fonts", f));
      css += `@font-face{font-family:"${family}";font-weight:${w};font-display:swap;src:url("${f}") format("woff2");unicode-range:${range}}\n`;
    }
css += `@font-face{font-family:"Retroteca Blocks";src:url("blocks.ttf") format("truetype");unicode-range:U+2500-259F}\n`;
css += `@font-face{font-family:"Retroteca Pixel";src:url("pixel.ttf") format("truetype")}\n`;
writeFileSync(join(out, "fonts", "blocks.ttf"), blocksFont());
writeFileSync(join(out, "fonts", "pixel.ttf"), pixelFont());
// Literele meniului C64 Ultimate, incluse în program (crates/core/src/ue2.rs).
writeFileSync(join(root, "crates", "core", "data", "chars.bin"), pixel8x8());
writeFileSync(join(out, "fonts", "fonts.css"), css);
for (const pkg of Object.keys(fonts)) cp(join(nm, "@fontsource", pkg, "LICENSE"), join(out, "fonts", `LICENSE-${pkg}.txt`));

// C64: numai playerul și nucleul, fără cartușele comerciale din pachet.
const c64 = join(nm, "c64-ready");
for (const d of ["player", "emulator", "types"]) cpSync(join(c64, "dist-ts", d), join(out, "c64", d), { recursive: true, filter: (f) => !/\.(map|d\.ts)$/.test(f) });
cp(join(c64, "public", "audio-worklet-processor.js"), join(out, "c64", "audio-worklet-processor.js"));
// Modificare față de original: ROM-urile Commodore sunt scoase, iar în locul lor vin Open ROMs. Vezi scripts/open-roms.
{
  const free = (f) => readFileSync(join(root, "scripts", "open-roms", f));
  const { clean, map, original } = swap(readFileSync(join(c64, "public", "c64.wasm")), { basic: free("basic_ultimate64.rom"), chargen: free("chargen_openroms.rom"), kernal: free("kernal_ultimate64.rom") });
  writeFileSync(join(out, "c64", "c64.wasm"), clean);
  writeFileSync(join(out, "c64", "roms.json"), JSON.stringify(map));
  // Cele originale stau deoparte, numai pentru server (RETROTECA_C64_ROMS); nu intră nici în aplicație, nici în codul sursă.
  mkdirSync(join(root, "roms"), { recursive: true });
  for (const [k, b] of Object.entries(original)) writeFileSync(join(root, "roms", k + ".bin"), b);
}
for (const f of ["LICENSE", "NOTICE"]) cp(join(c64, f), join(out, "c64", f));

// DOS: js-dos.
for (const f of ["emulators.js", "wdosbox.js", "wdosbox.wasm", "wdosbox-x.js", "wdosbox-x.wasm", "wlibzip.js", "wlibzip.wasm"]) cp(join(nm, "emulators", "dist", f), join(out, "dos", f));
cp(join(nm, "emulators", "LICENSE"), join(out, "dos", "LICENSE"));
// Modificare față de original: modulul se încarcă prin <script>, nu prin eval, ca politica de securitate (CSP) să rămână strictă.
{
  const f = join(out, "dos", "emulators.js"), was = "eval.call(window,p)", s = readFileSync(f, "utf8");
  if (s.split(was).length !== 2) throw new Error("js-dos s-a schimbat: nu mai găsesc " + was);
  writeFileSync(f, "/* js-dos, modificat de Retroteca: fără eval. Vezi scripts/assets.mjs. */\n" + s.replace(was, 'await new Promise((a,b)=>{const c=document.createElement("script");c.src=e;c.onload=a;c.onerror=b;document.head.append(c)})'));
}

// Commander X16: versiunea oficială pentru browser, fără pagina ei.
{
  const tmp = join(root, ".cache", "x16"), x = { file: "x16emu_wasm-r49.zip", sha256: "9711036cf5b33504815b278fa872b8ec20aef9cb609fd7b17f3685d91312628f", url: "https://github.com/X16Community/x16-emulator/releases/tag/r49" };
  rmSync(tmp, { recursive: true, force: true });
  unpack(root, x, tmp);
  for (const f of ["x16emu.js", "x16emu.wasm", "x16emu.data"]) cp(join(tmp, f), join(out, "x16", f));
  // Cu data de azi, altfel cargo nu observă că emulatorul a apărut (crates/core/build.rs).
  utimesSync(join(out, "x16", "x16emu.js"), new Date(), new Date());
  for (const f of ["x16-emulator.txt", "x16-rom.txt"]) cp(join(root, "scripts", "licente", f), join(out, "x16", f));
}

// ZX Spectrum: JSSpeccy vine numai ca sursă, deci se compilează o dată, cu modificările din jsspeccy.mjs.
const zx = join(out, "zx"), ours = join(root, "scripts", "jsspeccy.mjs"), copy = join(zx, "modificari.mjs");
if (!existsSync(copy) || readFileSync(copy, "utf8") !== readFileSync(ours, "utf8")) {
  const b = join(root, ".cache", "jsspeccy");
  rmSync(b, { recursive: true, force: true });
  cp(join(nm, "jsspeccy"), b);
  patch(b);
  mkdirSync(join(b, "build"), { recursive: true });
  mkdirSync(join(b, "dist", "jsspeccy"), { recursive: true });
  const node = (...a) => execFileSync(process.execPath, a, { cwd: b, stdio: "inherit" });
  node("generator/gencore.js", "generator/core.ts.in", "build/core.ts");
  node(join(nm, "assemblyscript", "bin", "asc"), "build/core.ts", "--target", "release");
  node(join(nm, "webpack-cli", "bin", "cli.js"));
  for (const f of readdirSync(join(b, "dist", "jsspeccy"))) if (!f.endsWith(".map")) cp(join(b, "dist", "jsspeccy", f), join(zx, f));
  for (const d of ["roms", "tapeloaders"]) cp(join(b, "static", d), join(zx, d));
  cp(join(b, "COPYING"), join(zx, "COPYING"));
  // Licența cere ca modificările să însoțească programul.
  cp(ours, copy);
}

// Terminalul BBS-ului din browser.
for (const [a, b] of [["xterm/lib/xterm.mjs", "xterm.mjs"], ["xterm/css/xterm.css", "xterm.css"], ["xterm/LICENSE", "LICENSE"]]) cp(join(nm, "@xterm", a), join(out, "xterm", b));
console.log("ui/vendor este gata");
