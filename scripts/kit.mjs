// Pregătește dosarul kit/: mașinile care pleacă odată cu aplicația de Windows și licențele.
import { cpSync, mkdirSync, renameSync, rmSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { unpack } from "./archive.mjs";
import { licences } from "./licences.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), ".."), kit = join(root, "kit");
const ENGINES = [
  // Programele Windows pe 16 biți, direct în Windows-ul de azi.
  { to: "otvdm", file: "otvdm-v0.9.0.zip", top: "otvdm-v0.9.0", sha256: "842b11aed5fa81f3e1d4272e0ee7d37f1a5a8f936de825309dda672835e16fd4",
    url: "https://github.com/otya128/winevdm/releases/tag/v0.9.0", drop: ["install (no console).lnk", "install.lnk", "install.inf", "installw.inf", "uninstall.reg"] },
  // Commodore 64 Ultimate.
  { to: "ue2emu", file: "ue2emu-0.8.3-windows-x86_64.zip", top: "ue2emu-0.8.3-windows-x86_64", sha256: "595e732cc830a6563169c33f859509f1dd1b27e12f6b0d05b73e60a87143da30",
    url: "https://github.com/Jondalar/UE2-C64U-Emulator/releases", drop: ["ue2-mcp.exe"] },
];

rmSync(kit, { recursive: true, force: true });
mkdirSync(join(kit, "engines"), { recursive: true });
mkdirSync(join(kit, "licente"));
for (const e of ENGINES) {
  unpack(root, e, join(kit, "engines"));
  renameSync(join(kit, "engines", e.top), join(kit, "engines", e.to));
  for (const f of e.drop) rmSync(join(kit, "engines", e.to, f), { force: true });
  console.log(`engines/${e.to}`);
}
for (const [to, from] of Object.entries(licences(root))) cpSync(from, join(kit, "licente", to));
