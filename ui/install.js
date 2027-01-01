// Instalarea ca pe vremuri: alegi instalatorul, parcurgi pașii lui, jocul apare pe raft.
import { call, pick, openUrl } from "./api.js";
import { h, t, lang, en, toast, fail, dialog, engineName, WIN, errText } from "./util.js";
import { play } from "./player.js";
import { watch, added, scanFolder, showOnShelf } from "./shelf.js";

const KIT = ["exe", "com", "bat", "msi", "iso", "cue", "img", "ima", "vfd", "zip"];
export const MICRO_EXT = ["tap", "tzx", "z80", "sna", "szx", "trd", "scl", "dsk", "nex", "d64", "d71", "d81", "g64", "t64", "prg", "p00", "crt", "tcrt", "reu"];
const btn = (text, onclick, cls = "") => h("button.btn" + cls, { type: "button", onclick }, text);

export const installPick = (app, kind) => pick("file", t("in_pick"), KIT).then((p) => p && install(app, p, kind)).catch(fail);

/** `extra`: `way` = mașina cerută, `direct` = fără instalator. `old` = titlul pe care îl înlocuiește. */
export async function install(app, path, kind = "game", extra = {}, old) {
  try {
    const args = { path, kind, ...extra }, look = await call("install_look", args);
    if (look.need === "windows" || look.need === "windows_setup") return void (await needWindows(app, look, args, old));
    if (look.need) return void (await needEngine(app, look, args));
    toast(t("in_open", { n: look.name }));
    // Mesajul ajunge într-un Windows vechi, care nu are litere chinezești.
    const r = await call("install_start", { ...args, ask: lang === "zh" ? en.in_ask : t("in_ask") });
    if (old) look.old = old;
    if (r.mode === "ready") return void (await shelved(app, r.installed, old));
    if (r.mode === "builtin") return void (await play({ ...r, onend: () => call("install_rescan").then((s) => finished(app, s, args, look)).catch(fail) }));
    watch(app, r.status, (s) => finished(app, s, args, look));
  } catch (e) { fail(e); }
}

async function shelved(app, ids, old) {
  if (old && !ids.includes(old)) await call("remove", { id: old }).catch(console.warn);
  const d = await showOnShelf(app, ids[0]);
  toast(t("in_done", { n: d.title.name }), { label: t("play"), run: () => app.launch(ids[0]) });
}

async function finished(app, s, args, look) {
  if (s.installed.length) return shelved(app, s.installed, look.old);
  return dialog(t("in_none_t"), (close) => {
    const go = (f) => () => { close(); f(); };
    return [h("p", t("in_none", { n: look.name })), h("div.acts",
      btn(t("close"), () => close()),
      btn(t("in_again"), go(() => call("install_rescan").then((r) => (r.installed.length ? shelved(app, r.installed, look.old) : toast(t("in_none_t")))).catch(fail))),
      look.playable && btn(t("in_direct"), go(() => install(app, args.path, args.kind, { direct: true }))),
      btn(t("in_retry"), go(() => install(app, args.path, args.kind, { way: args.way })), ".main"))];
  });
}

function needEngine(app, look, args) {
  const n = engineName(look.need);
  return dialog(t("in_need", { n }), (close) => [h("p", t("in_need2", { n, j: look.name })), h("div.acts",
    btn(t("cancel"), () => close()),
    look.ways.includes("host") && look.way !== "host" && btn(t("in_host"), () => { close(); install(app, args.path, args.kind, { ...args, way: "host" }); }),
    btn(t("pick_exe"), () => { close(); app.go("settings"); }),
    btn(t("get"), () => openUrl(app.state.engines.find((e) => e.id === look.need)?.site).catch(fail), ".main"))]);
}

function needWindows(app, look, args, old) {
  if (look.need === "windows_setup") return dialog(t("in_win_t", { n: look.name }), (close) => [h("p", t("x_win_not_ready")), h("div.acts", btn(t("cancel"), () => close()), btn(t("windows"), () => { close(); app.go("sessions"); }, ".main"))]);
  return dialog(t("in_win_t", { n: look.name }), (close) => {
    const note = h("p.soft", { role: "status" }, look.seen.length ? t("in_use2") : t("in_win_none"));
    const use = (v) => async (e) => {
      e.target.closest("dialog").querySelectorAll("button").forEach((b) => (b.disabled = true));
      note.textContent = t("in_copying");
      try { await call("windows_attach", { path: v.path }); await app.refresh(); close(); install(app, args.path, args.kind, args, old); } catch (x) { close(); fail(x); }
    };
    return [h("p", t("in_win")),
      look.seen.length > 0 && h("div", look.seen.map((v, i) => h("div.item", h("div.grow.col", { style: "gap:2px" }, h("b", v.name), h("span.soft", WIN[v.version]), h("span.path", v.path)), btn(t("in_use"), use(v), i ? "" : ".main")))),
      note,
      h("div.acts", look.ways.includes("host") && h("button.btn.plain", { type: "button", style: "margin-right:auto", onclick: () => { close(); install(app, args.path, args.kind, { ...args, way: "host" }); } }, t("in_host")),
        btn(t("cancel"), () => close()), btn(t("in_own"), () => { close(); app.go("sessions"); }, look.seen.length ? "" : ".main"))];
  });
}

/** Ceva tras în fereastră sau deschis din Explorer. */
export async function openPath(app, path) {
  const micro = ["spectrum", "commodore"].includes(app.view), kind = app.view === "apps" ? "app" : "game";
  const ext = path.split(/[\\/]/).pop().split(".").slice(1).pop()?.toLowerCase() ?? "";
  try {
    if ((await call("path_kind", { path })) === "folder") return micro ? await scanFolder(app, null, path) : await install(app, path, kind);
    if (MICRO_EXT.includes(ext)) return await added(app, path, "game");
    if (ext !== "zip") return await install(app, path, kind);
    // O arhivă poate fi un joc de casetă sau un kit de PC.
    try { return await added(app, path, "game"); } catch (e) { if (micro || !["bad_archive", "unknown_format", "no_program"].includes(e?.code)) throw e; }
    await install(app, path, kind);
  } catch (e) { toast(errText(e)); }
}

/** Trage un fișier oriunde în fereastră. */
export function dropZone(app, listen) {
  const veil = h("div", { id: "drop", hidden: true }, h("b"));
  document.body.append(veil);
  const hide = () => (veil.hidden = true);
  listen("tauri://drag-enter", () => { if (!document.querySelector("dialog[open]")) { veil.firstChild.textContent = t("in_drop"); veil.hidden = false; } });
  listen("tauri://drag-leave", hide);
  listen("tauri://drag-drop", (p) => { hide(); if (p.paths?.[0] && !document.querySelector("dialog[open]")) openPath(app, p.paths[0]); });
}
