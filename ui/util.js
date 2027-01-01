import ro from "./lang/ro.js";
import en from "./lang/en.js";
export { en };

export const LANGS = { ro: "Română", en: "English", de: "Deutsch", fr: "Français", es: "Español", zh: "简体中文" };
const loaded = { ro, en };
let cur = ro;
export let lang = "ro";

export async function setLang(l) {
  if (!LANGS[l]) l = pickLang();
  if (!loaded[l]) loaded[l] = (await import(`./lang/${l}.js`)).default;
  cur = loaded[l];
  lang = l;
  document.documentElement.lang = l === "zh" ? "zh-Hans" : l;
}
const pickLang = () => navigator.languages.map((x) => x.slice(0, 2)).find((x) => LANGS[x]) ?? "en";

export function t(k, v) {
  const s = cur[k] ?? en[k] ?? k;
  return v ? s.replace(/\{(\w+)\}/g, (m, n) => v[n] ?? m) : s;
}
export const num = (n) => Number(n).toLocaleString(document.documentElement.lang);

/** h("button.btn", {onclick}, "text", nod, [noduri]) */
export function h(tag, attrs, ...kids) {
  const [name, ...cls] = tag.split(".");
  const e = document.createElement(name || "div");
  if (cls.length) e.className = cls.join(" ");
  if (attrs && (typeof attrs !== "object" || attrs.nodeType || Array.isArray(attrs))) { kids.unshift(attrs); attrs = null; }
  for (const [k, v] of Object.entries(attrs ?? {})) {
    if (v == null || v === false) continue;
    if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (k === "style") e.style.cssText = v;
    else if (k === "value" || k === "checked" || k === "disabled") e[k] = v;
    else e.setAttribute(k, v === true ? "" : v);
  }
  e.append(...kids.flat(9).filter((x) => x != null && x !== false));
  return e;
}

const ENGINE = { "dosbox-staging": "DOSBox", dosbox: "DOSBox", "dosbox-x": "DOSBox-X", "86box": "86Box", winevdm: "winevdm", qemu: "QEMU", wine: "Wine", fuse: "Fuse", zesarux: "ZEsarUX", cspect: "CSpect", vice: "VICE", ue2: "UE2", x16: "x16-emulator" };
export const WIN = { win31: "Windows 3.1", win95: "Windows 95", win98: "Windows 98 SE", win2000: "Windows 2000", winxp: "Windows XP" };
export const engineName = (id) => ENGINE[id] ?? t(id === "native" ? "native" : "builtin");

export function errText(e) {
  const c = e?.code ?? "other";
  const k = "x_" + c;
  const d = c === "engine_missing" ? engineName(e.detail) : c === "vm_missing" ? WIN[e.detail] : (e?.detail ?? (typeof e === "string" ? e : e?.message) ?? "");
  return t(k) === k ? t("x_other", { c, d }) : t(k, { d }).trim();
}

/** Ecranul de pornire pleacă abia când literele și imaginile de la vedere sunt gata, ca pagina să apară întreagă. */
export async function reveal() {
  const b = document.getElementById("boot");
  if (!b || b.className) return;
  b.className = "on";
  await Promise.race([new Promise((r) => setTimeout(r, 2500)), (async () => {
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    await document.fonts.ready;
    const seen = [...document.querySelectorAll("#main img")].filter((i) => { const r = i.getBoundingClientRect(); return r.width && r.top < innerHeight && r.left < innerWidth; });
    await Promise.all(seen.map((i) => i.decode().catch(() => {})));
  })()]);
  document.body.classList.remove("boot");
  b.className = "gone";
  setTimeout(() => b.remove(), 400);
}

let timer;
export function toast(text, action) {
  const box = document.getElementById("toast");
  clearTimeout(timer);
  box.replaceChildren(h("span", text), action ? h("button", { type: "button", onclick: () => { box.hidden = true; action.run(); } }, action.label) : "");
  box.hidden = false;
  timer = setTimeout(() => (box.hidden = true), action ? 12000 : 5000);
}
/** Mesaj care rămâne până îl schimbă altul. */
export function sticky(...nodes) {
  const box = document.getElementById("toast");
  clearTimeout(timer);
  box.replaceChildren(...nodes);
  box.hidden = false;
}
export const fail = (e) => {
  const fix = e?.code === "engine_missing" || e?.code === "ue2_firmware" ? "settings" : ["vm_missing", "win_not_ready"].includes(e?.code) ? "sessions" : null;
  toast(errText(e), fix && window.goTo ? { label: t(fix === "settings" ? "settings" : "windows"), run: () => window.goTo(fix) } : null);
};

/** Dialog nativ; `build(close)` întoarce conținutul. */
export function dialog(title, build) {
  return new Promise((done) => {
    const d = h("dialog", { "aria-label": title });
    const close = (v) => { d.close(); d.remove(); done(v); };
    d.addEventListener("cancel", (e) => { e.preventDefault(); close(); });
    d.append(h("div.body", h("h2", title), build(close)));
    document.body.append(d);
    d.showModal();
  });
}
export const confirmBox = (title, text, yes) =>
  dialog(title, (close) => [h("p", text), h("div.acts", h("button.btn", { type: "button", onclick: () => close(false) }, t("cancel")), h("button.btn.main", { type: "button", onclick: () => close(true) }, yes))]);
