// Aceeași interfață pe desktop (Tauri) și pe web (HTTP).
const T = window.__TAURI__;
export const desktop = !!T;
const scheme = navigator.userAgent.includes("Windows") ? "http://retro.localhost/" : "retro://localhost/";

/** Site-ul, și pentru aplicație: acolo se întâlnesc cei care joacă în doi. */
export const SITE = T ? "https://retroteca.retrolab.ro" : location.origin;
export const duoUrl = new URL("duo", T ? SITE : document.baseURI).href.replace(/^http/, "ws");

export async function http(path, opts = {}) {
  let r;
  try { r = await fetch(path, { credentials: "same-origin", ...opts }); } catch { throw { code: "net" }; }
  const j = await r.json().catch(() => ({ code: "net" }));
  if (!r.ok) throw j;
  return j;
}

export const call = (cmd, args = {}) =>
  T ? T.core.invoke("api", { cmd, args }) : http("api/" + cmd, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(args) });
export const invoke = (cmd, args = {}) => T.core.invoke(cmd, args);
export const listen = (ev, f) => T.event.listen(ev, (e) => f(e.payload));
/** kind: "file", "folder" sau "save"; la salvare, `name` este numele propus. */
export const pick = (kind, title, ext = [], name = null) => T.core.invoke("pick", { kind, title, ext, name });
export const openUrl = (url) => (T ? T.core.invoke("open_url", { url }) : void window.open(url, "_blank", "noopener"));

/** ROM-urile C64 aduse de utilizator (pe web: de gazdă); null = emulatorul rămâne cu cele libere. */
export async function c64Roms() {
  const r = await fetch(`${T ? scheme : ""}c64-roms`).catch(() => null);
  const b = r?.ok ? new Uint8Array(await r.arrayBuffer()) : [];
  return b.length ? b : null;
}

export const dosDisks = () => fetch(`${scheme}dos`);
export const dosSave = (zip) => T.core.invoke("dos_save", zip);
/** Închiderea ferestrei așteaptă ca jocul deschis să fie salvat. */
export const beforeClose = (f) => T?.window.getCurrentWindow().onCloseRequested(f);

const base = T ? scheme : "";

// Salvările: fișierul unui joc, după cheia lui. null = nu există.
export async function saveGet(key) {
  const r = await fetch(`${T ? scheme : "api/"}save/${key}`).catch(() => null);
  return r?.ok ? new Uint8Array(await r.arrayBuffer()) : null;
}
export const savePut = (key, f) =>
  T ? T.core.invoke("save_put", f, { headers: { key } }) : http("api/save/" + key, { method: "PUT", headers: { "Content-Type": "application/octet-stream" }, body: f });
/** Scorul merge pe lista comună cu BBS-ul. Întoarce locul, sau {guest: true} fără cont. */
export const scorePut = (id, score) => (T ? T.core.invoke("api", { cmd: "score", args: { id, score } }) : http("api/score", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ id, score }) }));
// După o copertă nouă adresa se schimbă; altfel unele browsere o arată pe cea veche până la repornire.
let fresh = "";
export const renew = () => { fresh = "?" + Date.now().toString(36); };
addEventListener("covers", renew);
export const coverUrl = (id) => `${base}cover/${id}${fresh}`;
// Capturile, în aplicație: fișiere PNG în dosarul fiecărui titlu.
export const shotUrl = (id, f) => `${base}shot/${id}/${encodeURIComponent(f)}`;
export const shotPut = (id, when, png) => T.core.invoke("shot_put", png, { headers: { id, when } });
/** Adresa fișierului, cu numele la sfârșit: emulatoarele recunosc formatul după extensie. */
export async function mediaFile(id, n) {
  const r = await fetch(`${base}media-name/${id}/${n}`).catch(() => null);
  if (!r?.ok) throw { code: "file_missing", detail: "" };
  const name = await r.json();
  return { name, url: new URL(`${base}media/${id}/${n}/${encodeURIComponent(name)}`, document.baseURI).href };
}
/** Conținutul unui fișier; un răspuns de eroare nu trece drept fișier gol. */
export async function bytes(url) {
  const r = await fetch(url).catch(() => null);
  if (!r?.ok) throw { code: "file_missing", detail: "" };
  return new Uint8Array(await r.arrayBuffer());
}
