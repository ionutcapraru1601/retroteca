// Face arhivele gata de folosit din target/release: aplicația portabilă și serverul web.
// `npm run pack -- aplicatia` face numai aplicația. Arhiva serverului are și ROM-urile Commodore din roms/: nu este de publicat.
// Rulează întâi `npm run assets`, `npm run kit`, `npx tauri build --no-bundle` și `cargo build --release -p retroteca-server`.
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { licences } from "./licences.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), ".."), dist = join(root, "dist");
const { version } = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
const win = process.platform === "win32", exe = win ? ".exe" : "", sys = `${win ? "windows" : "linux"}-${process.arch}`;

// Jocurile altor autori au voie numai pe site-uri gratuite, nu și în arhive de descărcat.
const guest = (f) => /[\\/]catalog[\\/](invitati\.json|files[\\/]zx-[^\\/]*)$/.test(f);
function pack(name, files) {
  const top = `${name}-${version}-${sys}`, dir = join(dist, top);
  const all = { ...files, ...Object.fromEntries(Object.entries(licences(root)).map(([k, v]) => [`licente/${k}`, v])) };
  for (const f of Object.values(all)) if (!existsSync(f)) throw new Error(`lipsește ${f}`);
  rmSync(dir, { recursive: true, force: true });
  for (const [to, from] of Object.entries(all)) { mkdirSync(dirname(join(dir, to)), { recursive: true }); cpSync(from, join(dir, to), { recursive: true, filter: (f) => !guest(f) }); }
  const out = join(dist, top + (win ? ".zip" : ".tar.gz"));
  rmSync(out, { force: true });
  execFileSync(win ? join(process.env.SystemRoot, "System32", "tar.exe") : "tar", ["-a", "-cf", out, "-C", dist, top]);
  console.log(`${out}  ${(statSync(out).size / 1048576).toFixed(1)} MB`);
}

const bin = (n) => join(root, "target", "release", n + exe);
pack("Retroteca", { ["Retroteca" + exe]: bin("retroteca"), "CITESTE.md": join(root, "README.md"), ...(win ? { engines: join(root, "kit", "engines") } : {}) });
if (!process.argv.includes("aplicatia")) pack("Retroteca-web", { ["retroteca-server" + exe]: bin("retroteca-server"), ui: join(root, "ui"), catalog: join(root, "catalog"), roms: join(root, "roms"), "CITESTE.md": join(root, "README.md"), docs: join(root, "docs"), ...(win ? {} : { deploy: join(root, "deploy") }) });

// Kitul de instalare, dacă a fost făcut cu `npx tauri build`.
const setup = join(root, "target", "release", "bundle", "nsis", `Retroteca_${version}_x64-setup.exe`);
if (win && existsSync(setup)) { cpSync(setup, join(dist, `Retroteca-${version}-instalare.exe`)); console.log(join(dist, `Retroteca-${version}-instalare.exe`)); }
