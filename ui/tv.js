// Modul televizor: raftul pe tot ecranul, cu litere mari, pentru gamepad sau tastatură, privit de pe canapea.
import { desktop, invoke, coverUrl } from "./api.js";
import { h, t, fail, dialog } from "./util.js";
import { tile, machineName, PLAY } from "./shelf.js";
import { icon } from "./icons.js";
import * as diary from "./diary.js";
import * as gamepad from "./gamepad.js";

let src = null, leave = null;
/** Aplicația și site-ul dau fiecare: rows() → [{title, items, total?, more?(de la)}], presets(), start(titlu), about(titlu), details(titlu). */
export const setup = (s) => { src = s; };
export const toggle = () => (leave ? leave() : open().catch(fail));

const STEP = 24;
async function open() {
  // Peste un joc deschis, peste BBS sau peste o fereastră de dialog nu se intră.
  if (!src || document.querySelector("#play:not([hidden]), #line, #curtain, dialog[open]")) return;
  const from = document.activeElement, page = document.getElementById("app");
  let rows = [], r = 0, seq = 0, timer, over = false;
  const now = h("span.num"), back = h("img.back", { alt: "", "aria-hidden": "true", onload: () => back.classList.add("in"), onerror: () => back.classList.remove("in") });
  const name = h("h1"), marks = h("span.marks"), meta = h("p.meta"), about = h("p.about"), list = h("div.rows"), foot = h("footer");
  const el = h("div", { id: "tv", role: "region", "aria-label": t("tv_t"), tabindex: -1 }, back,
    h("header", h("img", { src: "icon.svg", alt: "" }), h("b", "Retroteca"), h("span.gap"), now, h("button.btn", { type: "button", tabindex: -1, "aria-label": t("close"), title: t("close"), onclick: () => close() }, icon("close", 28))),
    h("section.now", { "aria-live": "polite" }, h("div.row", name, marks), meta, about), list, foot);

  const row = () => rows[r], x = () => row()?.items[row().at];
  const start = () => { const it = x(); if (it) src.start(it); };
  /** Pune în rând cutiile până la numărul cerut; cele de mai departe vin când te apropii de ele. */
  const fill = (w, n) => { for (; w.done < Math.min(n, w.items.length); w.done++) { const c = w.done, b = tile(w.items[c], src.presets(), false, () => (row() === w && w.at === c ? start() : go(rows.indexOf(w), c)), () => {}); b.tabIndex = -1; w.strip.append(b); } };
  const grow = async (w) => {
    if (!w.busy && w.more && w.items.length < w.total && w.done + STEP > w.items.length) { w.busy = true; try { w.items.push(...(await w.more(w.items.length))); } catch (e) { console.warn(e); w.total = w.items.length; } w.busy = false; }
    if (!over) fill(w, w.done + STEP);
  };
  const go = (to, c, smooth = true) => {
    const w = rows[Math.max(0, Math.min(rows.length - 1, to))];
    if (!w) return;
    list.querySelector(".tile.on")?.classList.remove("on");
    r = rows.indexOf(w);
    w.at = Math.max(0, Math.min(w.items.length - 1, c ?? w.at));
    fill(w, w.at + STEP / 2);
    if (w.at > w.done - STEP / 2) grow(w);
    const b = w.strip.children[w.at], behavior = smooth && !matchMedia("(prefers-reduced-motion: reduce)").matches ? "smooth" : "instant";
    rows.forEach((o) => o.el.classList.toggle("on", o === w));
    b.classList.add("on");
    b.focus({ preventScroll: true });
    w.strip.scrollTo({ left: b.offsetLeft - w.strip.clientWidth * 0.3, behavior });
    list.scrollTo({ top: w.el.offsetTop, behavior });
    tell(w.items[w.at], b);
  };
  const tell = (it, b) => {
    const my = ++seq;
    el.style.setProperty("--c", b.style.getPropertyValue("--c"));
    name.textContent = it.name;
    marks.replaceChildren(diary.badge(it.id));
    meta.textContent = [it.year, t(it.kind), machineName(it, src.presets())].filter(Boolean).join(" · ");
    about.textContent = "";
    clearTimeout(timer);
    // Cât treci repede peste titluri, nu se caută nimic.
    timer = setTimeout(async () => { if (my !== seq) return; back.classList.remove("in"); back.src = coverUrl(it.id); const s = await Promise.resolve(src.about(it)).catch(() => ""); if (my === seq) about.textContent = s ?? ""; }, 300);
  };
  const details = () => { const it = x(); if (it) dialog(it.name, (shut) => h("div.tvinfo", h("div.acts", h("button.btn.main.play", { type: "button", autofocus: true, onclick: () => { shut(); src.start(it); } }, PLAY(), t("play")), h("button.btn", { type: "button", onclick: () => shut() }, t("close"))), src.details(it))); };
  const hints = () => { const n = gamepad.connected() && gamepad.labels(), k = n ? [n[0], n[2], n[3], n[1]] : ["Enter", "D", "F", "Esc"]; foot.replaceChildren(...[["play"], ["details"], ["j_fav1"], ["tv_leave"]].map(([w], i) => h("span", h("kbd", k[i]), t(w)))); };
  // Fereastra cu detalii crește odată cu ecranul, ca să se citească de la distanță.
  const scale = () => document.documentElement.style.setProperty("--tz", Math.min(3, Math.max(1, Math.min(innerHeight / 860, innerWidth / 1280))).toFixed(2));
  const tick = () => { now.textContent = new Date().toLocaleTimeString(document.documentElement.lang, { hour: "2-digit", minute: "2-digit" }); };

  /** La început și după fiecare joc: „Continuă” se schimbă, iar titlul ales rămâne ales. */
  const load = async (first) => {
    const was = x()?.id, title = row()?.title, got = (await src.rows()).filter((w) => w.items.length);
    if (over) return;
    rows = got.map((w) => ({ total: w.items.length, ...w, at: 0, done: 0, strip: h("div.boxes") }));
    for (const w of rows) { w.el = h("section", h("h2", w.title), w.strip); w.strip.addEventListener("scroll", () => w.strip.scrollLeft + w.strip.clientWidth * 2 > w.strip.scrollWidth && w.done < w.total && grow(w), { passive: true }); fill(w, STEP); }
    list.replaceChildren(...(rows.length ? rows.map((w) => w.el) : [h("p.none", t("tv_none"))]));
    if (!rows.length) { name.textContent = "Retroteca"; return el.focus(); }
    const same = Math.max(0, first ? 0 : rows.findIndex((w) => w.title === title)), c = rows[same].items.findIndex((i) => i.id === was);
    const keep = document.activeElement, busy = !first && keep?.closest("dialog[open], #play:not([hidden])");
    go(same, Math.max(0, c), false);
    // O fereastră deschisă între timp își păstrează locul.
    if (busy) keep.focus();
  };
  el.refresh = () => load(false).catch(console.warn);

  const close = () => {
    if (over) return;
    over = true; leave = null;
    clearInterval(clock); clearTimeout(timer);
    for (const k of ["gamepadconnected", "gamepaddisconnected"]) removeEventListener(k, hints);
    removeEventListener("resize", scale);
    el.remove();
    page.inert = false;
    if (desktop) invoke("big", { on: false }).catch(console.warn);
    else { navigator.keyboard?.unlock?.(); if (document.fullscreenElement === document.documentElement) document.exitFullscreen().catch(() => {}); }
    from?.isConnected && from.focus?.();
  };
  el.addEventListener("keydown", (e) => {
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    const w = row(), wide = () => Math.max(1, Math.floor(w.strip.clientWidth / (w.strip.firstChild.offsetWidth * 1.15)) - 1);
    const f = { ArrowLeft: () => go(r, w.at - 1), ArrowRight: () => go(r, w.at + 1), ArrowUp: () => go(r - 1), ArrowDown: () => go(r + 1), PageUp: () => go(r, w.at - wide()), PageDown: () => go(r, w.at + wide()), Home: () => go(r, 0), End: () => go(r, w.items.length - 1),
      Enter: () => !e.repeat && start(), " ": () => !e.repeat && start(), d: details, f: () => x() && diary.love(x().id) }[e.key.length === 1 ? e.key.toLowerCase() : e.key];
    if (e.key === "Escape" || e.key === "Backspace") { e.preventDefault(); return close(); }
    if (!f) return;
    e.preventDefault();
    e.stopPropagation();
    if (w) f();
  });
  const clock = setInterval(tick, 5000);
  for (const k of ["gamepadconnected", "gamepaddisconnected"]) addEventListener(k, hints);
  addEventListener("resize", scale);
  tick(); hints(); scale();
  leave = close;
  page.inert = true;
  document.body.append(el);
  el.focus();
  if (desktop) invoke("big", { on: true }).catch(console.warn);
  // Un buton de gamepad nu dă voie browserului să treacă pe tot ecranul; atunci modul rămâne în fereastră.
  else document.documentElement.requestFullscreen?.().then(() => navigator.keyboard?.lock?.(["Escape"])).catch(() => {});
  try { await load(true); } catch (e) { close(); throw e; }
}
