// Raftul: dale sau listă, fișa titlului, adăugare și scanare.
import { call, coverUrl, pick, openUrl, invoke, desktop } from "./api.js";
import { h, t, num, lang, toast, sticky, fail, dialog, confirmBox, engineName, WIN, errText } from "./util.js";
import { play } from "./player.js";
import { installPick, install, MICRO_EXT } from "./install.js";
import { paint, hash } from "./art.js";
import { room, postcard } from "./room.js";
import { icon } from "./icons.js";

export const MODELS = {
  spectrum: { zx48: "48K", zx128: "128K", zxplus2: "+2", zxplus3: "+3", zxpentagon: "Pentagon", zxnext: "Next" },
  commodore: { c64: "C64", c64u: "C64 Ultimate", x16: "Commander X16", c128: "C128", vic20: "VIC-20" },
};
const FILTERS = { spectrum: ["zx48", "zx128", "zxnext"], commodore: ["c64", "c64u", "x16"] };
const ERA = ["c0", "c1", "c2", "c3", "c4", "c5"];
const hue = (s) => [...s].reduce((a, c) => (a * 31 + c.charCodeAt(0)) >>> 0, 7) % 6;

export function machineName(x, presets) {
  const p = presets?.find((p) => p.id === x.machine);
  if (p) return `${p.cpu.replace("Intel ", "")} · ${num(p.mhz)} MHz`;
  return MODELS[x.section]?.[x.machine] ?? x.machine;
}
const color = (x, presets) => `--c:var(--${ERA[presets?.find((p) => p.id === x.machine)?.era ?? hue(x.name)]})`;

// Cutiile fără copertă își primesc desenul pe rând, ca derularea să rămână lină.
const todo = [];
let drawing = 0;
const drawNext = () => { const end = performance.now() + 7; while (todo.length && performance.now() < end) { const [c, x] = todo.shift(); if (c.isConnected) paint(c, x, hash(x.name) % 9); } drawing = todo.length ? requestAnimationFrame(drawNext) : 0; };
const later = (c, x) => { todo.push([c, x]); drawing ||= requestAnimationFrame(drawNext); };

const scenery = (front, x) => { const c = h("canvas", { width: 60, height: 80, "aria-hidden": "true" }); front.prepend(c); later(c, x); };

function art(x, cls, alt = "") {
  return h("img", {
    src: coverUrl(x.id), alt, loading: "lazy", decoding: "async", class: cls,
    // O imagine lată, de pildă un ecran din joc, se lipește pe cutia desenată.
    onload: (e) => { const i = e.target, f = i.closest(".front"), wide = i.naturalWidth > i.naturalHeight * 1.15; if (!f) return; if (wide) scenery(f, x); f.parentNode.classList.add(wide ? "pic" : "has"); },
    onerror: (e) => { const i = e.target, f = i.closest(".front"); if (f) { scenery(f, x); i.nextElementSibling?.remove(); } i.remove(); },
  });
}
/** Coperta, gata de desenat pe ecranul din cameră; null dacă nu există. */
const picture = (id) => new Promise((ok) => { const i = new Image(); i.crossOrigin = "anonymous"; i.onload = () => ok(i); i.onerror = () => ok(null); i.src = coverUrl(id); });

export function tile(x, presets, on, pickIt, start) {
  let live = 0;
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  return h("button.tile." + x.section, { type: "button", title: x.name, style: color(x, presets), "aria-pressed": String(on), "data-id": x.id, onclick: () => pickIt(x.id), ondblclick: () => start(x.id),
    // Sub maus, scena de pe cutie prinde viață.
    onpointerenter: (e) => { const c = e.currentTarget.querySelector("canvas"); if (c && !calm) { const t0 = performance.now(), from = hash(x.name) % 9; clearInterval(live); live = setInterval(() => (c.isConnected ? paint(c, x, from + (performance.now() - t0) / 1000) : clearInterval(live)), 80); } },
    onpointerleave: () => clearInterval(live) },
    h("span.edge", { "aria-hidden": "true" }), face(x, presets));
}
/** Fața cutiei: coperta sau, până se găsește una, desenul ei. */
const face = (x, presets) => h("span.front", h("span.nm", h("b", { style: `--n:${Math.min(13, Math.max(...x.name.split(/[\s-]+/).map((w) => w.length)))}` }, x.name), h("small", machineName(x, presets))), art(x), h("span.cap", { "aria-hidden": "true" }, x.name));
/** Coperta pe toată lățimea fișei, netăiată; fără copertă, cutia desenată. */
export const cover = (x, presets) => h("img.cover", { src: coverUrl(x.id), alt: "", onerror: (e) => e.target.replaceWith(h("div.cover.tile." + x.section, { "aria-hidden": "true", style: color(x, presets) }, face(x, presets))) });
export function row(x, presets, on, pickIt, start) {
  return h("button.it", { type: "button", "aria-pressed": String(on), "data-id": x.id, onclick: () => pickIt(x.id), ondblclick: () => start(x.id) },
    h("span.num", x.year ?? "—"), h("span", { title: x.name }, x.name), h("span", machineName(x, presets)), h("span.k", t(x.kind)));
}
export const grid = (items, presets, tiles, sel, pickIt, start) =>
  tiles ? h("div.tiles" + (tiles === "room" ? ".strip" : ""), items.map((x) => tile(x, presets, x.id === sel, pickIt, start)))
    : h("div.list", h("div.head", { "aria-hidden": "true" }, h("span", t("year")), h("span", t("name")), h("span", t("machine")), h("span.k", t("kind"))), items.map((x) => row(x, presets, x.id === sel, pickIt, start)));

/** Săgețile, Enter și tastarea în raft. */
export function keys(box, start) {
  box.addEventListener("keydown", (e) => {
    const all = [...box.querySelectorAll("[data-id]")], i = all.indexOf(document.activeElement);
    if (i < 0) return;
    const cols = box.querySelector(".strip") ? 0 : all.filter((x) => x.offsetTop === all[0].offsetTop).length;
    const d = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: cols, ArrowUp: -cols, Home: -i, End: all.length - 1 - i }[e.key];
    if (d != null) { e.preventDefault(); const n = all[Math.min(all.length - 1, Math.max(0, i + d))]; n.focus(); n.click(); }
    else if (e.key === "Enter") { e.preventDefault(); start(all[i].dataset.id); }
  });
}

const seg = (label, opts, cur, set) => {
  const box = h("div.seg", { role: "group", "aria-label": label }, opts.map(([v, txt]) => h("button", { type: "button", "aria-pressed": String(v === cur), onclick: (e) => { box.querySelectorAll("button").forEach((b) => b.setAttribute("aria-pressed", String(b === e.currentTarget))); set(v); } }, txt)));
  return box;
};
export { seg };

const mem = {}; // ce era ales în fiecare secțiune

/** Felul în care se vede raftul: din cameră, pe tot ecranul sau ca listă. */
export const viewSeg = (app, redraw) => seg(t("view"), [...(app.modern() ? [["room", "view_room", "games"]] : []), ["tiles", "view_tiles", "tiles"], ["list", "view_list", "list"]].map(([v, k, i]) => [v, h("span", { title: t(k) }, icon(i), h("span.sr", t(k)))]), app.mode(), (v) => app.set({ layout: v === "room" || (v === "list" && !app.modern()) ? "auto" : v }).then(redraw));

/** Rotița mausului derulează cutiile de pe birou; aproape de capăt se aduc altele. */
export function glide(list, more) {
  list.addEventListener("wheel", (e) => { if (list.querySelector(".strip") && !e.shiftKey && Math.abs(e.deltaY) > Math.abs(e.deltaX)) { e.preventDefault(); list.scrollLeft += e.deltaY * 1.4; } }, { passive: false });
  list.addEventListener("scroll", () => { if (list.scrollWidth - list.scrollLeft - list.clientWidth + (list.scrollHeight - list.scrollTop - list.clientHeight) < 700) more?.(); }, { passive: true });
}
export const center = (list, id, smooth = true) => { const b = list.querySelector(`.strip [data-id="${CSS.escape(id)}"]`); if (b) list.scrollTo({ left: b.offsetLeft - list.clientWidth / 2 + b.offsetWidth / 2, behavior: smooth && !matchMedia("(prefers-reduced-motion: reduce)").matches ? "smooth" : "instant" }); };

/** Pune titlul pe ecranul din cameră. */
let onAir = 0;
export async function air(x, presets) {
  const my = ++onAir, mhz = presets?.find((p) => p.id === x.machine)?.mhz;
  if (!room.on) return;
  const img = await Promise.race([picture(x.id), new Promise((r) => setTimeout(r, 90, 0))]);
  if (my !== onAir) return;
  room.show(x, img || null, mhz);
  if (img === 0) { const late = await picture(x.id); if (late && my === onAir) room.show(x, late, mhz); }
}
/** În temele retro: calculatorul cu titlul pe ecran, în culorile temei. */
export function shot(x, place) {
  const c = h("canvas.shot", { width: 236, height: 150, "aria-hidden": "true" });
  const th = document.documentElement.dataset.theme;
  let tick = postcard(c, place, x, null, th);
  picture(x.id).then((img) => { if (img) tick = postcard(c, place, x, img, th); });
  if (!matchMedia("(prefers-reduced-motion: reduce)").matches) { const go = setInterval(() => { if (!c.isConnected) return clearInterval(go); if (!document.hidden) tick?.(); }, 125); }
  return c;
}

/** view = {id, section, kind?, title} */
export async function shelfPage(app, main, view) {
  const S = app.state, m = (mem[view.id] ??= { q: "", sort: view.section === "pc" ? "year" : "name", sel: null, machine: "" });
  const list = h("div.scroll"), card = h("aside", { "aria-label": t("about") }), total = h("span.mute.num"), hero = h("section.hero", { "aria-live": "polite" });
  let items = [], count = 0, seq = 0, timer, busy = false;
  const start = (id) => app.launch(id);
  const select = async (id, smooth = true) => {
    m.sel = id;
    list.querySelectorAll("[data-id]").forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.id === id)));
    center(list, id, smooth);
    const x = items.find((i) => i.id === id);
    if (x) air(x, S.presets);
    await titleCard(app, card, id, () => load(true), { hero: app.mode() === "room" ? hero : null, place: view.id, more: () => details(true), less: () => details(false) });
  };
  const details = (on) => { page.classList.toggle("det", on); if (on) card.querySelector("button")?.focus(); else hero.querySelector(".info")?.focus(); };
  const draw = () => {
    const mode = app.mode(), scene = mode === "room" && count > 0;
    page.classList.toggle("scene", scene);
    page.classList.toggle("fixed", !scene);
    page.classList.remove("det");
    document.body.classList.toggle("flat", !scene);
    hero.hidden = !scene;
    const more = items.length < count && !scene && h("button.btn", { type: "button", style: "margin:16px 4px", onclick: () => load(false, items.length) }, t("more"));
    list.replaceChildren(items.length ? grid(items, S.presets, mode === "room" ? "room" : mode === "tiles", m.sel, select, start) : empty(app, view, m), more || "");
    total.textContent = count ? t("count", { n: num(count) }) : "";
    card.hidden = !items.length;
  };
  const load = async (keep, offset = 0) => {
    const my = ++seq;
    const r = await call("list", { section: view.section, kind: view.kind, q: m.q, sort: m.sort, machine: m.machine, offset, limit: offset ? 200 : Math.max(200, keep ? items.length : 0) });
    if (my !== seq) return;
    items = offset ? [...items, ...r.items] : r.items;
    count = r.total;
    if (!items.some((x) => x.id === m.sel)) m.sel = items[0]?.id ?? null;
    const [x, y] = [list.scrollLeft, list.scrollTop];
    draw();
    if (keep || offset) { list.scrollLeft = x; list.scrollTop = y; }
    if (m.sel && !offset) await select(m.sel, false);
    else if (!m.sel) room.show(null);
  };
  const f = FILTERS[view.section], pc = view.section === "pc";
  const page = h("div.page.fixed",
    h("div.bar.tools", h("h1", view.title), total,
      h("input.field.search", { type: "search", placeholder: t("search"), "aria-label": t("search"), value: m.q, oninput: (e) => { m.q = e.target.value; clearTimeout(timer); timer = setTimeout(() => load().catch(fail), 120); } }),
      h("select.field", { style: "width:auto", "aria-label": t("sort"), onchange: (e) => { m.sort = e.target.value; load().catch(fail); } }, ["name", "year", "played", "added"].map((s) => h("option", { value: s, selected: s === m.sort }, t("sort_" + s)))),
      f && seg(t("machine"), [["", t("all")], ...f.map((x) => [x, MODELS[view.section][x]])], m.machine, (v) => { m.machine = v; load().catch(fail); }),
      h("span.gap"),
      viewSeg(app, () => { draw(); if (m.sel) select(m.sel, false); }),
      h("button.btn" + (pc ? "" : ".main"), { type: "button", onclick: () => addDialog(app, view.section) }, t("add")),
      pc && h("button.btn.main", { type: "button", onclick: () => installPick(app, view.kind) }, t(view.id === "apps" ? "install_app" : "install"))),
    hero, h("div.shelf", list, card));
  page.addEventListener("keydown", (e) => { if (e.key === "Escape" && page.classList.contains("det")) details(false); });
  main.replaceChildren(page);
  keys(list, start);
  glide(list, () => { if (!busy && items.length < count) { busy = true; load(false, items.length).catch(fail).finally(() => (busy = false)); } });
  app.reload = () => load(true);
  await load();
}

function empty(app, view, m) {
  if (m.q) return h("div.empty", h("p", t("e_search", { q: m.q })));
  if (m.machine) return h("div.empty", h("p", t("e_model")));
  const pc = view.section === "pc";
  return h("div.empty", h("h2", t(pc ? "e_" + view.id : "e_micro")), h("p.soft", t(pc ? `e_${view.id}2` : "e_micro2")),
    h("div.row", pc ? [h("button.btn.main", { type: "button", onclick: () => installPick(app, view.kind) }, t(view.id === "apps" ? "install_app" : "install")), h("button.btn", { type: "button", onclick: () => addPc(app, view.id === "apps") }, t("add_folder"))] : h("button.btn.main", { type: "button", onclick: () => scanFolder(app) }, t("scan_folder")),
      !pc && h("button.btn", { type: "button", onclick: () => addFile(app) }, t("add_file"))));
}

// ---------- Fișa titlului ----------

const SOUND = { sb16: "Sound Blaster 16", sbpro: "Sound Blaster Pro", gus: "Gravis Ultrasound", adlib: "AdLib", speaker: "PC Speaker" };
const VIDEO = { vga: "VGA", svga: "SVGA", ega: "EGA", cga: "CGA", "3dfx": "3dfx Voodoo", voodoo: "3dfx Voodoo", pal: "PAL", ntsc: "NTSC" };
const MICRO = {
  zx48: ["Z80A, 3,5 MHz", "48 KB", "beeper"], zx128: ["Z80A, 3,5 MHz", "128 KB", "AY-3-8912"], zxplus2: ["Z80A, 3,5 MHz", "128 KB", "AY-3-8912"], zxplus3: ["Z80A, 3,5 MHz", "128 KB", "AY-3-8912"], zxpentagon: ["Z80A, 3,5 MHz", "128 KB", "AY-3-8912"], zxnext: ["Z80N, 28 MHz", "2 MB", "3 × AY, DAC"],
  c64: ["6510, 1 MHz", "64 KB", "SID"], c64u: ["6510, 1–64 MHz", "64 KB + REU", "SID, Ultimate Audio"], x16: ["65C02, 8 MHz", "512 KB – 2 MB", "YM2151, VERA"], c128: ["8502, 2 MHz", "128 KB", "SID"], vic20: ["6502, 1 MHz", "5 KB", "VIC"],
};
const mediaKind = (x) => {
  const e = (x.media[0] ?? x.path).split(".").pop().toLowerCase();
  return `${t({ tap: "tape", tzx: "tape", t64: "tape", cdt: "tape", d64: "disk", d71: "disk", d81: "disk", g64: "disk", dsk: "disk", trd: "disk", scl: "disk", img: "disk", crt: "cart", bin: "cart", rom: "cart", z80: "snapshot", sna: "snapshot", szx: "snapshot", vsf: "snapshot" }[e] ?? "file")} (.${e})`;
};

export function parts(d, presets) {
  const x = d.title, o = x.opts, p = presets?.find((p) => p.id === x.machine), out = [];
  if (p) {
    out.push([t("cpu"), `${p.cpu}, ${num(p.mhz)} MHz`], [t("mem"), `${num(o.ram ?? p.ram)} MB`], [t("video"), VIDEO[o.vid ?? "vga"] ?? o.vid]);
    if ((o.os ?? "dos") === "dos" || o.snd) out.push([t("sound"), SOUND[o.snd ?? "sb16"] ?? o.snd]);
    out.push([t("os"), WIN[o.os] ?? "MS-DOS"]);
    if (x.exe) out.push([t("program"), x.exe]);
  } else {
    const c = MICRO[x.machine];
    if (c) out.push([t("cpu"), c[0]], [t("mem"), c[1]], [t("sound"), c[2]]);
    if (o.video) out.push([t("video"), VIDEO[o.video] ?? o.video]);
    out.push([t("media"), mediaKind(x) + (x.media.length > 1 ? `, ${t(x.section === "spectrum" ? "parts" : "discs", { n: x.media.length })}` : "")]);
  }
  return h("dl.parts", out.map(([k, v]) => h("div", h("dt", k), h("dd", v))));
}

export const PLAY = () => { const e = document.createElementNS("http://www.w3.org/2000/svg", "svg"); e.setAttribute("viewBox", "0 0 22 24"); e.setAttribute("width", "16"); e.setAttribute("height", "18"); e.setAttribute("aria-hidden", "true"); e.innerHTML = '<path fill="currentColor" d="M2 1.5v21L21 12z"/>'; return e; };

let cardSeq = 0;
async function titleCard(app, box, id, changed, ui = {}) {
  const my = ++cardSeq;
  let d;
  try { d = await call("title", { id }); } catch (e) { return fail(e); }
  if (my !== cardSeq) return;
  const x = d.title, more = h("div.col"), others = d.programs.filter((p) => p !== x.exe).slice(0, 6);
  const sub = [x.year, t(x.kind), machineName(x, app.state.presets)].filter(Boolean).join(" · ");
  const status = () => (!d.exists ? h("p.bad", { role: "alert" }, errText({ code: "file_missing", detail: x.path })) : d.parts ? h("p.ok", "✓ " + t("part_auto", { s: Math.max(1, Math.round(d.parts / 1048576)) })) : d.ready ? h("p.ok", "✓ " + t("auto_ok")) : h("div.col", h("p.bad", errText({ code: "engine_missing", detail: d.engine })), h("div.row", h("button.btn", { type: "button", onclick: () => openUrl(app.state.engines.find((e) => e.id === d.engine)?.site).catch(fail) }, t("get")), h("button.btn", { type: "button", onclick: () => app.go("settings") }, t("pick_exe")))));
  const playBtn = () => h("button.btn.main.play", { type: "button", onclick: () => app.launch(id) }, PLAY(), t("play"));
  const say = h("p.about");
  const up = () => app.state.site?.user && x.section !== "pc" && x.media.length < 2 && h("button.btn", { type: "button", onclick: async (e) => { const b = e.currentTarget; b.disabled = true; try { toast(t((await call("site_send", { id })).already ? "c_already" : "c_sent", { n: x.name })); } catch (er) { fail(er); } b.disabled = false; } }, t("c_send"));
  ui.hero?.replaceChildren(h("h2", x.name), h("p.meta", sub), say, !d.exists || d.parts || !d.ready ? status() : "", h("div.row", playBtn(), h("button.btn.info", { type: "button", onclick: ui.more }, icon("info"), t("details"))));
  box.className = "card";
  box.style.cssText = color(x, app.state.presets);
  box.replaceChildren(
    ui.hero ? h("button.btn.shut", { type: "button", onclick: ui.less }, t("close")) : "",
    app.modern() ? art(x, "art") : cover(x, app.state.presets),
    h("div.top", h("h2", x.name), h("span.mute", sub)),
    h("div.in",
      status(),
      app.modern() ? playBtn() : more,
      parts(d, app.state.presets),
      others.length > 0 && h("div.col", { style: "gap:6px" }, h("span.mute", t("other_progs")), h("div.row", others.map((p) => h("button.btn.small", { type: "button", title: p, onclick: () => app.launch(id, p) }, p.split(/[\\/]/).pop())))),
      up(),
      h("button.btn.plain", { type: "button", onclick: () => editDialog(app, d, changed) }, t("advanced")),
      app.modern() ? more : ""),
    app.modern() ? "" : h("div.go", playBtn()));
  infoBlock(more, x, () => my === cardSeq, false, (i) => { say.textContent = i.about ?? ""; });
}

async function infoBlock(box, x, alive, refresh = false, done) {
  box.replaceChildren(h("p.mute", { role: "status" }, t("searching")));
  let i;
  try { i = await call("info", { id: x.id, refresh, lang }); } catch (e) { box.lastChild.textContent = errText(e); return; }
  if (!alive()) return;
  done?.(i);
  const open = (l) => (l.file ? invoke("open_doc", { id: x.id, file: l.file }) : openUrl(l.url)).catch(fail);
  const facts = [[t("author"), i.authors.join(", ")], [t("publisher"), i.publisher]].filter((f) => f[1]);
  box.replaceChildren(...[
    h("h3", t("about")),
    i.about ? h("p.about", i.about) : h("p.mute", t("no_info")),
    i.source && h("p.mute", i.source_url ? h("button.btn.plain", { type: "button", style: "padding:0;min-height:32px", onclick: () => openUrl(i.source_url).catch(fail) }, t("source", { s: i.source })) : t("source", { s: i.source })),
    facts.length && h("dl.parts", facts.map(([k, v]) => h("div", h("dt", k), h("dd", v)))),
    i.links.length && h("h3", t("manuals")),
    i.links.length && h("div.links", i.links.map((l) => h("button", { type: "button", onclick: () => open(l) }, h("span", t("l_" + l.kind)), l.title))),
    i.cheats.length && h("details", h("summary", h("b", `${t("cheats")} (${i.cheats.length})`)), i.cheats.map((c) => h("div.cheat", h("span", c.effect), c.code && h("code", c.code)))),
    desktop && !i.ours && h("button.btn.plain", { type: "button", style: "align-self:flex-start;padding:0", onclick: () => infoBlock(box, x, alive, true) }, t("refresh")),
  ].filter(Boolean));
}

function editDialog(app, d, changed) {
  const x = d.title, pc = x.section === "pc", S = app.state;
  const f = {};
  const field = (k, label, el) => ((f[k] = el), h("label.f", label, el));
  const sel = (opts, cur) => h("select.field", opts.map(([v, txt]) => h("option", { value: v, selected: v === (cur ?? "") }, txt)));
  const txt = (v, a = {}) => h("input.field", { value: v ?? "", ...a });
  return dialog(t("edit", { n: x.name }), (close) => h("form", {
    onsubmit: async (e) => {
      e.preventDefault();
      const v = (k) => f[k]?.value ?? "";
      const a = { id: x.id, name: v("name"), year: v("year") ? +v("year") : 0, kind: v("kind"), machine: v("machine"), engine: v("engine"), opts: pc ? { cycles: v("cycles"), args: v("args"), snd: v("snd"), os: v("os") } : x.section === "commodore" ? { video: v("video"), sid: v("sid"), ...(f.reu ? { reu: v("reu") } : {}) } : {} };
      if (f.exe && v("exe")) a.exe = v("exe");
      if (f.copy && v("copy") !== x.path) a.copy = v("copy");
      try { await call("update", a); close(true); changed(); } catch (e) { fail(e); }
    },
  },
    h("div.grid2", { style: "gap:14px;grid-template-columns:repeat(auto-fit,minmax(220px,1fr))" },
      field("name", t("name"), txt(x.name, { required: true, maxlength: 120 })), field("year", t("year"), txt(x.year, { type: "number", min: 1970, max: 2099 })),
      field("kind", t("kind"), sel([["game", t("game")], ["app", t("app")]], x.kind)),
      field("machine", t("machine"), sel(pc ? S.presets.map((p) => [p.id, `${p.cpu}, ${p.mhz} MHz`]) : Object.entries(MODELS[x.section]), x.machine)),
      field("engine", t("engine_pick"), sel([["", t("auto")], ...d.engines.map((e) => [e, engineName(e)])], x.engine)),
      pc && field("os", t("os"), sel([["", "MS-DOS"], ...Object.entries(WIN)], x.opts.os === "dos" ? "" : x.opts.os)),
      pc && field("snd", t("sound_card"), sel([["", t("auto")], ...Object.entries(SOUND)], x.opts.snd)),
      pc && field("cycles", t("cycles"), txt(x.opts.cycles, { inputmode: "numeric", placeholder: t("auto") })),
      pc && field("args", t("args"), txt(x.opts.args)),
      pc && d.programs.length > 0 && field("exe", t("program"), sel([...new Set([x.exe, ...d.programs])].filter(Boolean).map((p) => [p, p]), x.exe)),
      x.section === "commodore" && field("video", t("video_std"), sel([["", "PAL"], ["ntsc", "NTSC"]], x.opts.video)),
      x.section === "commodore" && field("sid", t("sid"), sel([["", t("auto")], ["6581", "6581"], ["8580", "8580"]], x.opts.sid)),
      x.section === "commodore" && field("reu", t("reu"), sel([["", t("auto")], ["0", "–"], ["512", "512 KB"], ["2048", "2 MB"], ["16384", "16 MB"]], x.opts.reu)),
      x.alts.length > 0 && field("copy", t("copy"), sel([x.path, ...x.alts].map((p) => [p, p.split(/[\\/]/).pop()]), x.path))),
    h("div.col", h("span.soft", t("cover")), h("div.row", h("button.btn", { type: "button", onclick: async () => { try { const p = await pick("file", t("cover_pick"), ["png", "jpg", "jpeg", "webp", "gif"]); if (p) { await call("cover_set", { id: x.id, path: p }); close(true); changed(); } } catch (e) { fail(e); } } }, t("cover_pick")))),
    h("p.path", x.path),
    h("div.acts", h("button.btn", { type: "button", style: "margin-right:auto", onclick: async () => { if (await confirmBox(t("remove") + ": " + x.name, t("remove2"), t("remove"))) { try { await call("remove", { id: x.id }); close(true); toast(t("removed", { n: x.name })); app.refresh().catch(fail); changed(); } catch (e) { fail(e); } } } }, t("remove")),
      h("button.btn", { type: "button", onclick: () => close() }, t("cancel")), h("button.btn.main", { type: "submit" }, t("save")))));
}

// ---------- Adăugare și scanare ----------

export function addDialog(app, section) {
  return dialog(t("add_t"), (close) => {
    const isApp = h("input", { type: "checkbox" }), pc = h("input", { type: "checkbox" });
    const opt = (title, text, btn, run, extra) => h("div.item", h("div.grow.col", { style: "gap:4px" }, h("b", title), h("span.soft", text), extra), h("button.btn", { type: "button", onclick: () => { close(); run(); } }, btn));
    const list = [
      opt(t("add_scan"), t("add_scan2"), t("scan_folder"), () => scanFolder(app, pc.checked), h("label.check", pc, t("with_pc"))),
      opt(t("add_micro"), t("add_micro2"), t("add_file"), () => addFile(app)),
      opt(t("add_pc"), t("add_pc2"), t("add_folder"), () => addPc(app, isApp.checked), h("label.check", isApp, t("is_app"))),
    ];
    return [h("div", section === "pc" ? list.reverse() : list), h("div.acts", h("button.btn", { type: "button", onclick: () => close() }, t("cancel")))];
  });
}
export async function added(app, path, kind) {
  const r = await call("add", { path, kind });
  toast(t("added", { n: (await showOnShelf(app, r.id)).title.name }));
}
/** Deschide raftul potrivit cu titlul ales. */
export async function showOnShelf(app, id) {
  const d = await call("title", { id }), x = d.title;
  const view = x.section === "pc" ? (x.kind === "game" ? "games" : "apps") : x.section;
  // Un filtru rămas de dinainte nu ascunde titlul nou.
  mem[view] = { q: "", sort: mem[view]?.sort ?? (x.section === "pc" ? "year" : "name"), machine: "", sel: x.id };
  await app.refresh();
  app.go(view);
  return d;
}
export const addPc = (app, isApp) => pick("folder", t("add_folder")).then((p) => p && added(app, p, isApp ? "app" : "game")).catch(fail);
export const addFile = (app) => pick("file", t("add_file"), [...MICRO_EXT, "zip"]).then((p) => p && added(app, p, "game")).catch(fail);

export async function scanFolder(app, pc = false, path) {
  try {
    path ??= await pick("folder", t("scan_folder"));
    if (!path) return;
    await call("scan_start", pc == null ? { path } : { path, pc });
    await dialog(t("scan_folder"), (close) => {
      const text = h("p.num", { role: "status" }, t("scanning", { f: 0, n: 0 }));
      const btn = h("button.btn", { type: "button", onclick: () => call("scan_cancel") }, t("stop"));
      const tick = async () => {
        const s = await call("scan_status").catch(() => null);
        if (s?.running) { text.textContent = t("scanning", { f: num(s.files), n: num(s.found) }); return setTimeout(tick, 200); }
        const r = s?.result;
        text.textContent = r?.titles ? t("scan_done", { n: num(r.titles), a: num(r.spectrum), b: num(r.commodore), c: num(r.pc), d: num(r.new) }) : t("scan_none", { f: num(r?.files ?? 0) });
        btn.replaceWith(h("button.btn.main", { type: "button", onclick: () => close() }, t("close")));
        await app.refresh();
        if (r?.titles && ["games", "apps", "spectrum", "commodore"].includes(app.view) && !app.state.counts[app.view]) app.go(r.spectrum >= r.commodore ? "spectrum" : "commodore");
      };
      tick();
      return [h("p.path", path), text, h("div.acts", btn)];
    });
  } catch (e) { fail(e); }
}

/** Pornește un titlu și urmărește emulatorul până se închide. */
export async function launch(app, id, exe) {
  try {
    const r = await call("launch", exe ? { id, exe } : { id });
    if (r.mode === "builtin") return void (await play({ ...r, id, intro: room.enter(), onend: () => { room.leave(); app.reload?.(); } }));
    room.busy(true);
    watch(app, r.status, null, id);
  } catch (e) { if (e?.code === "needs_vm") backup(app, id); else fail(e); }
}

/** Jocul nu merge direct: se instalează în Windows-ul de rezervă, apoi titlul vechi pleacă de pe raft. */
async function backup(app, id) {
  const x = (await call("title", { id }).catch(() => null))?.title;
  if (!x) return;
  const src = x.opts.src || x.path;
  await dialog(t("cr_t", { n: x.name }), (close) => [h("p", t("cr_d")), h("div.acts", h("button.btn", { type: "button", onclick: () => close() }, t("close")),
    h("button.btn.main", { type: "button", onclick: () => { close(); install(app, src, x.kind, { way: "vm", direct: !x.opts.src }, id); } }, t("cr_go")))]);
}

/** Cât pornește și cât se închide Windows-ul de rezervă, se vede numai acest ecran. */
function curtain(app, s) {
  let el = document.getElementById("curtain");
  const on = s && s.curtain && s.phase !== "running" && s.phase !== "error" && s.phase !== "ended";
  if (on && !el) document.body.append(el = h("div", { id: "curtain", role: "status" }, h("b", s.title), h("i", { "aria-hidden": "true" }), h("span"), h("button.btn", { type: "button", onclick: () => call("launch_stop").catch(fail) }, t("stop"))));
  if (on) el.children[2].textContent = t(s.phase !== "finishing" ? "starting" : s.install ? "in_finish" : "closing", { n: s.title });
  else el?.remove();
  return invoke("curtain", { mode: on ? "down" : s?.curtain && s.phase === "running" ? "up" : "off" }).catch(console.warn);
}
let watching = false;
export async function watch(app, s, onInstall, id) {
  const say = { fetching: "fetching", setting_up: "setting_up", preparing: "preparing", starting: "starting", loading: "loading", running: "running", finishing: "in_finish" };
  const box = document.getElementById("toast");
  const show = (s) => { if (s.curtain) { box.hidden = true; return curtain(app, s); } sticky(h("span", t(s.install && s.phase === "running" ? "in_run" : s.phase === "finishing" && !s.install ? "closing" : say[s.phase], { n: s.title, p: s.progress ?? 0 })), h("button", { type: "button", onclick: () => call("launch_stop").catch(fail) }, t("stop"))); };
  show(s);
  if (watching) return;
  watching = true;
  const seen = (s) => s.phase + (s.progress ?? "");
  let last = seen(s);
  for (;;) {
    await new Promise((r) => setTimeout(r, 500));
    s = await call("launch_status").catch(() => null);
    if (!s || !say[s.phase]) break;
    if (seen(s) !== last) show(s);
    last = seen(s);
  }
  watching = false;
  room.busy(false);
  if (s?.curtain) await curtain(app, s);
  if (s?.phase === "error" && id && ["crashed", "missing_dll", "needs_vm"].includes(s.error?.code)) { box.hidden = true; backup(app, id); }
  else if (s?.phase === "error") fail(s.error);
  else if (s?.install) { box.hidden = true; return onInstall?.(s); }
  else if (s) toast(t("ended", { n: s.title }));
  app.reload?.();
}
