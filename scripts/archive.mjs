// Arhivele oficiale stau în .cache/engines. Fiecare este verificată înainte de despachetare.
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

export function unpack(root, { file, sha256, url }, dest) {
  const zip = join(root, ".cache", "engines", file);
  if (!existsSync(zip)) throw new Error(`lipsește ${zip}; ia-l de la ${url}`);
  const sum = createHash("sha256").update(readFileSync(zip)).digest("hex");
  if (sum !== sha256) throw new Error(`${file} nu este arhiva așteptată (${sum})`);
  mkdirSync(dest, { recursive: true });
  execFileSync(process.platform === "win32" ? join(process.env.SystemRoot, "System32", "tar.exe") : "bsdtar", ["-xf", zip, "-C", dest]);
}
