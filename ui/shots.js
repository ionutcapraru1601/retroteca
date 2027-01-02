// Capturile de ecran: poza făcută din joc, rândul de poze din fișa titlului și fereastra în care se văd mari.
// Aplicația le ține ca fișiere PNG, site-ul numai în browserul acesta.
import { call, desktop, invoke, shotPut, shotUrl } from "./api.js";
import { h, t, toast, fail, dialog, confirmBox } from "./util.js";
import { local } from "./saves.js";
import { icon } from "./icons.js";

const two = (n) => String(n).padStart(2, "0");
/** Ora locală, așa cum intră în numele fișierului: „2027-01-02 14.33.05”. */
const stamp = (d) => `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}.${two(d.getMinutes())}.${two(d.getSeconds())}`;
const windows = desktop && /windows/i.test(navigator.userAgent);

// ---------- Poza ----------

/** Ecranul mașinii, mărit cu pixeli întregi; la PC și la X16, adus la forma unui monitor de atunci. */
function enlarge(c, tube) {
  const k = tube ? Math.max(1, Math.round(1280 / c.width)) : Math.max(1, Math.round(960 / c.height)), W = c.width * k, H = tube ? Math.round(W * 0.75) : c.height * k;
  const draw = (from, w, hh, smooth) => { const o = h("canvas", { width: w, height: hh }), g = o.getContext("2d", { willReadFrequently: true }); g.imageSmoothingEnabled = smooth; g.imageSmoothingQuality = "high"; g.drawImage(from, 0, 0, w, hh); return o; };
  const big = draw(c, W, c.height * Math.ceil(H / c.height), false);
  return big.height === H ? big : draw(big, W, H, true);
}
/** O poză de o singură culoare nu arată nimic din joc. */
function bare(c) {
  const d = new Uint32Array(c.getContext("2d").getImageData(0, 0, c.width, c.height).data.buffer);
  return d.every((v) => v === d[0]);
}

/** Face poza jocului deschis. `api.screen(f)` cheamă f(pânza) când imaginea este întreagă. */
export async function take(run, api) {
  let pic;
  for (let n = 0; !pic || (bare(pic) && n < 6); n++) { if (n) await new Promise((r) => setTimeout(r, 50)); pic = await api.screen((c) => enlarge(c, !!api.tube)); }
  if (bare(pic)) return { ok: false, text: t("sh_bare") };
  const png = await new Promise((ok) => pic.toBlob(ok, "image/png")), now = new Date();
  if (desktop) await shotPut(run.id, stamp(now), new Uint8Array(await png.arrayBuffer()));
  else await local("readwrite", (s) => s.put({ png, name: run.name }, `${run.id}|${now.getTime()}`), "shots");
  redraw(run.id);
  return { ok: true, text: t("sh_ok") };
}

// ---------- Păstrare ----------

/** [{key, at, url(), blob()}], cele mai noi întâi. */
async function list(id) {
  if (desktop) return (await call("shots", { id })).map((s) => ({ key: s.file, at: s.at * 1000, file: s.file, url: () => shotUrl(id, s.file) }));
  const keys = await local("readonly", (s) => s.getAllKeys(IDBKeyRange.bound(id + "|", id + "|~")), "shots").catch(() => []);
  return keys.map((key) => ({ key, at: +key.split("|")[1] })).sort((a, b) => b.at - a.at).map((s) => ({ ...s, blob: () => local("readonly", (st) => st.get(s.key), "shots") }));
}
const drop = (id, s) => (desktop ? call("shot_drop", { id, file: s.file }) : local("readwrite", (st) => st.delete(s.key), "shots"));
const redraw = (id) => document.querySelectorAll(`[data-shots="${CSS.escape(id)}"]`).forEach((e) => e.redraw?.());

const named = (at) => new Date(at).toLocaleString(document.documentElement.lang, { dateStyle: "long", timeStyle: "short" });
function image(s, alt) {
  const i = h("img", { alt, loading: "lazy", decoding: "async" });
  if (s.url) i.src = s.url();
  else s.blob().then((v) => { if (!v) return; const u = URL.createObjectURL(v.png); i.onload = () => URL.revokeObjectURL(u); i.src = u; }).catch(console.warn);
  return i;
}

// ---------- Fișa titlului ----------

/** Rândul de poze. `inside` = jocul se deschide în Retroteca, deci are butonul „Captură”. */
export function strip(x, inside = true) {
  // Programele din fereastra lor pot fi fotografiate numai pe Windows.
  if (!inside && !windows) return "";
  const box = h("section.snaps", { "data-shots": x.id });
  box.redraw = async () => {
    const all = await list(x.id).catch(() => []);
    box.replaceChildren(h("h3", t("sh_t")), all.length
      ? h("div.pics", all.slice(0, 12).map((s, i) => h("button", { type: "button", "aria-label": named(s.at), title: named(s.at), onclick: () => view(x, all, i) }, image(s, ""), i === 11 && all.length > 12 && h("b", `+${all.length - 12}`))))
      : h("p.mute", t(!inside ? "sh_f12" : windows || desktop ? "sh_both" : "sh_none", { b: t("p_shot") })));
  };
  box.redraw();
  return box;
}

/** Poza mare, cu celelalte la stânga și la dreapta. */
function view(x, all, at) {
  return dialog(`${x.name}: ${t("sh_t")}`, (close) => {
    const pic = h("div.big"), when = h("p.soft.grow.num", { role: "status" }), prev = h("button.btn", { type: "button", "aria-label": t("sh_prev"), title: t("sh_prev"), onclick: () => turn(-1) }, icon("left")), next = h("button.btn", { type: "button", "aria-label": t("sh_next"), title: t("sh_next"), onclick: () => turn(1) }, icon("right"));
    const draw = () => { const s = all[at]; pic.replaceChildren(image(s, `${x.name}, ${named(s.at)}`)); when.textContent = `${named(s.at)} · ${at + 1} / ${all.length}`; prev.disabled = !at; next.disabled = at === all.length - 1; };
    const turn = (d) => { if (all[at + d]) { at += d; draw(); } };
    const erase = async () => {
      if (!(await confirmBox(t("sh_drop"), t("sh_drop2"), t("sh_drop")))) return;
      try { await drop(x.id, all[at]); } catch (e) { return fail(e); }
      all.splice(at, 1);
      redraw(x.id);
      if (!all.length) return close();
      at = Math.min(at, all.length - 1);
      draw();
    };
    const save = async () => {
      const s = all[at], v = await s.blob(), url = URL.createObjectURL(v.png);
      h("a", { href: url, download: `${x.name.replace(/[\\/:*?"<>|]/g, " ").trim()} ${stamp(new Date(s.at))}.png` }).click();
      setTimeout(() => URL.revokeObjectURL(url), 30000);
    };
    const box = h("div.view", { onkeydown: (e) => { const d = { ArrowLeft: -1, ArrowRight: 1 }[e.key]; if (d && !e.pad) { e.preventDefault(); turn(d); } } },
      pic, h("div.row", prev, next, when,
        desktop && h("button.btn", { type: "button", onclick: () => call("shot_cover", { id: x.id, file: all[at].file }).then(() => { toast(t("sh_cover_ok")); close(); window.dispatchEvent(new CustomEvent("covers")); }).catch(fail) }, t("sh_cover")),
        desktop ? h("button.btn", { type: "button", onclick: () => invoke("shot_folder", { id: x.id }).catch(fail) }, t("sh_folder")) : h("button.btn", { type: "button", onclick: () => save().catch(fail) }, t("sh_save")),
        h("button.btn", { type: "button", onclick: erase }, t("sh_drop")), h("button.btn.main", { type: "button", autofocus: true, onclick: () => close() }, t("close"))));
    draw();
    return box;
  });
}
