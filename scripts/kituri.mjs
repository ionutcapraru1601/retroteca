// Kiturile unei versiuni, și pe GitHub Releases: descărcarea merge și când serverul site-ului este oprit.
//   node scripts/kituri.mjs scrie     scrie catalog/release.json după kiturile din dist/
//   node scripts/kituri.mjs proba     aduce kiturile de pe site și le verifică, fără să publice
//   node scripts/kituri.mjs publica   la fel, apoi face pagina versiunii; rulează în GitHub Actions (.github/workflows/kituri.yml)
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), ".."), list = join(root, "catalog", "release.json");
const SITE = "https://retroteca.retrolab.ro/descarca/", GIT = "https://github.com/ionutcapraru1601/retroteca/releases/";
const sum = (b) => createHash("sha256").update(b).digest("hex"), what = process.argv[2];

if (what === "scrie") {
  const { version } = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
  const files = [["windows", "instalare.exe"], ["windows", "windows-x64.zip"], ["linux", "linux-x64.deb"], ["linux", "linux-x64.tar.gz"]].map(([os, end]) => {
    const name = `Retroteca-${version}-${end}`, b = readFileSync(join(root, "dist", name));
    return JSON.stringify({ os, name, size: b.length, sha256: sum(b), url: SITE + name });
  });
  writeFileSync(list, `{\n "version": "${version}",\n "mirror": "${GIT}tag/v${version}",\n "files": [\n  ${files.join(",\n  ")}\n ]\n}\n`);
  console.log(readFileSync(list, "utf8"));
} else if (what === "proba" || what === "publica") {
  const { version, files } = JSON.parse(readFileSync(list, "utf8")), dir = mkdtempSync(join(tmpdir(), "kituri-"));
  const got = await Promise.all(files.map(async (f) => {
    const r = await fetch(f.url), b = Buffer.from(await r.arrayBuffer());
    if (!r.ok || b.length !== f.size || sum(b) !== f.sha256) throw new Error(`${f.name}: răspuns ${r.status}, ${b.length} octeți; nu este fișierul din catalog/release.json`);
    writeFileSync(join(dir, f.name), b);
    console.log(`${f.name}  ${b.length}  ${f.sha256}`);
    return join(dir, f.name);
  }));
  // Textul paginii: ce scrie în NOUTATI.md despre versiunea aceasta.
  const part = readFileSync(join(root, "NOUTATI.md"), "utf8").replaceAll("\r", "").split(/^## /m).find((p) => p.startsWith(version + ","));
  if (!part) throw new Error(`NOUTATI.md nu are versiunea ${version}`);
  const notes = join(dir, "noutati.md"), sums = join(dir, "SHA256SUMS.txt"), of = (end) => `\`Retroteca-${version}-${end}\``;
  // GitHub păstrează capetele de rând din text, deci rândurile rupte se lipesc la loc.
  writeFileSync(notes, `${part.slice(part.indexOf("\n")).trim().replace(/\n {2}(?=\S)/g, " ")}\n\n**Windows 10 și 11:** ${of("instalare.exe")} se instalează, ${of("windows-x64.zip")} merge fără instalare. Kitul nu are încă semnătură digitală, așa că Windows poate afișa un avertisment.\n\n**Linux pe 64 de biți:** ${of("linux-x64.deb")} pentru Ubuntu 22.04 și Debian 12 sau mai noi, ${of("linux-x64.tar.gz")} pentru celelalte.\n\nPagina aplicației: https://retroteca.retrolab.ro/aplicatia\n`);
  writeFileSync(sums, files.map((f) => `${f.sha256}  ${f.name}\n`).join(""));
  if (what === "proba") console.log("\n" + readFileSync(notes, "utf8") + "\nNepublicat: " + dir);
  else execFileSync("gh", ["release", "create", "v" + version, ...got, sums, "--verify-tag", "--latest", "--title", "Retroteca " + version, "--notes-file", notes], { cwd: root, stdio: "inherit" });
} else {
  console.error("node scripts/kituri.mjs scrie | proba | publica");
  process.exit(1);
}
