// Textele licențelor pentru tot ce intră în arhive și în kitul de instalare.
import { join } from "node:path";

export const licences = (root) => {
  const nm = (...p) => join(root, "node_modules", ...p), vendor = (...p) => join(root, "ui", "vendor", ...p);
  return {
    "CITESTE.txt": join(root, "scripts", "licente", "retroteca.txt"), "retroteca.txt": join(root, "LICENSE"),
    "js-dos.txt": nm("emulators", "LICENSE"), "jsspeccy.txt": nm("jsspeccy", "COPYING"), "c64-ready.txt": nm("c64-ready", "LICENSE"), "c64-ready-NOTICE.txt": nm("c64-ready", "NOTICE"), "xterm.txt": nm("@xterm", "xterm", "LICENSE"),
    "open-roms.txt": join(root, "scripts", "open-roms", "LICENTA.txt"),
    "x16-emulator.txt": join(root, "scripts", "licente", "x16-emulator.txt"), "x16-rom.txt": join(root, "scripts", "licente", "x16-rom.txt"),
    ...Object.fromEntries(["inter", "space-grotesk", "jetbrains-mono"].map((f) => [`font-${f}.txt`, vendor("fonts", `LICENSE-${f}.txt`)])),
  };
};
