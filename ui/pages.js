// Sesiuni libere, atelierul AI și setările aplicației de desktop.
import { call, invoke, listen, pick, openUrl, desktop } from "./api.js";
import { h, t, num, lang, LANGS, toast, fail, dialog, confirmBox, engineName, WIN, errText } from "./util.js";
import { play } from "./player.js";
import { postcard, room } from "./room.js";
import * as diary from "./diary.js";
import * as gamepad from "./gamepad.js";
import { seg, scanFolder, watch, PLAY } from "./shelf.js";

export const THEMES = { dark: 1, light: 1, beige: 1, ember: 0, green: 0, dos: 0, commodore: 0, spectrum: 0 };
export const isModern = (th) => !!THEMES[th];

const btn = (text, onclick, cls = "") => h("button.btn" + cls, { type: "button", onclick }, text);
const tail = (p) => p.split(/[\\/]/).filter(Boolean).pop();

// ---------- Sesiuni ----------

export function sessionsPage(app, main) {
  const S = app.state, s = S.settings;
  const go = (cmd, args) => call(cmd, args).then((r) => (r.mode === "builtin" ? play({ ...r, intro: room.enter(), onend: () => room.leave() }) : watch(app, r.status))).catch(fail);
  const again = () => app.refresh().then(() => sessionsPage(app, main));
  const DOS = ["286-12", "386dx-33", "486dx2-66", "p133", "p200mmx"];
  const machine = h("select.field", { id: "dosm", style: "width:auto", onchange: (e) => app.set({ dos_preset: e.target.value }).catch(fail) },
    S.presets.filter((p) => DOS.includes(p.id) || p.id === s.dos_preset).map((p) => h("option", { value: p.id, selected: p.id === s.dos_preset }, `${p.cpu.replace("Intel ", "")} · ${p.mhz} MHz · ${p.ram} MB`)));
  const folder = async () => { const p = await pick("folder", t("dos_pick")).catch(fail); if (p) app.set({ dos_folder: p }).then(again).catch(fail); };
  const dos = h("section.box", h("h2", t("dos_t")), h("div.row", h("label", { for: "dosm" }, t("machine")), machine),
    h("p.soft", s.dos_folder ? t("dos_d") : t("dos_none")), s.dos_folder && h("p.path", "D: = " + s.dos_folder),
    h("div.row", btn(t("dos_pick"), folder), s.dos_folder && btn(t("dos_clear"), () => app.set({ dos_folder: null }).then(again).catch(fail), ".plain")),
    h("button.btn.main.play", { type: "button", onclick: () => go("session_dos", {}) }, PLAY(), t("start_dos")));
  const wins = Object.keys(WIN).map((v) => {
    const vm = s.vms.find((m) => m.version === v);
    return h("div.item", h("div.grow.col", { style: "gap:2px" }, h("b", WIN[v]), h("span.soft", vm ? t(vm.attached ? "win_attached" : "win_ready") : t("win_not")), vm && h("span.path", vm.path)),
      vm && btn(t("win_forget"), async () => { if (await confirmBox(t("win_forget") + ": " + WIN[v], t("win_forget2"), t("win_forget"))) call("windows_forget", { version: v }).then(again).catch(fail); }, ".plain"),
      vm ? btn(t("win_start"), () => go("session_windows", { version: v }), ".main") : btn(t("win_prepare"), () => prepare(v, again)));
  });
  main.replaceChildren(h("div.page", h("h1", t("s_title")), h("p.soft", t("s_lead")), h("div.grid2", dos, h("section.box", h("h2", t("windows")), h("p.soft", t("win_d")), h("div", wins)))));
}

function prepare(v, done) {
  return dialog(`${t("win_prepare")}: ${WIN[v]}`, (close) => {
    const files = { iso: null, floppy: null };
    const line = (k, label, ext) => { const p = h("span.path.grow", t("chosen_none")); return h("div.item", h("div.grow.col", { style: "gap:2px" }, h("b", label), p), btn(t("choose"), async () => { const f = await pick("file", label, ext).catch(fail); if (f) { files[k] = f; p.textContent = f; ok.disabled = !files.iso; } })); };
    const ok = btn(t("prepare_go"), () => { ok.disabled = true; call("windows_prepare", { version: v, ...files }).then(() => { close(); done(); }).catch((e) => { ok.disabled = false; fail(e); }); }, ".main");
    ok.disabled = true;
    return [h("p", t("win_how")), h("div", line("iso", t("win_iso"), ["iso"]), v !== "win2000" && v !== "winxp" && line("floppy", t("win_floppy"), ["img", "ima"])),
      h("div.acts", v !== "win2000" && v !== "winxp" && h("button.btn", { type: "button", style: "margin-right:auto", onclick: async () => { const p = await pick("folder", t("win_attach")).catch(fail); if (p) call("windows_attach", { path: p }).then((r) => { close(); toast(t("win_copied", { v: WIN[r.version] })); done(); }).catch(fail); } }, t("win_attach")), btn(t("cancel"), () => close()), ok)];
  });
}

// ---------- Atelier ----------

const st = { system: "zx", code: "", name: "", idea: "", about: "", problems: null, busy: "" };
let aiView = null;
if (desktop) listen("ai", (m) => aiView?.(m));

export function studioPage(app, main) {
  const s = app.state.settings, sys = { zx: "ZX Spectrum 48K", c64: "Commodore 64" };
  const draw = () => studioPage(app, main);
  const code = h("textarea.field.code", { spellcheck: "false", autocomplete: "off", "aria-label": t("st_code"), value: st.code, readonly: !!st.busy, oninput: () => { st.code = code.value; clearTimeout(timer); timer = setTimeout(check, 400); } });
  const idea = h("textarea.field", { rows: 5, placeholder: t(st.code ? "st_change_ph" : "st_idea_ph"), value: st.idea, oninput: () => { st.idea = idea.value; make.disabled = !st.idea.trim(); } });
  const name = h("input.field", { value: st.name, maxlength: 60, placeholder: "AVENTURA", oninput: () => (st.name = name.value) });
  const list = h("div.problems", { role: "status" });
  let timer;
  const check = async () => {
    if (!st.code.trim()) { st.problems = null; return show(); }
    st.problems = (await call("studio_check", { system: st.system, code: st.code }).catch(() => null))?.problems ?? null;
    show();
  };
  const show = () => {
    const p = st.problems;
    run.disabled = !!st.busy || !st.code.trim() || !!p?.length;
    list.replaceChildren(...(!p ? [] : !p.length ? [h("span.ok", "✓ " + t("st_clean"))] : [h("b.bad", t("st_problems", { n: p.length })), ...p.slice(0, 40).map((x) => h("span", `${t("st_line", { l: x.line })}: ${t("b_" + x.code, { d: x.detail })}`))]));
  };
  const gen = async () => {
    st.busy = "write";
    let text = "";
    const before = st.code;
    draw();
    try {
      const r = await new Promise((ok, no) => {
        aiView = (m) => {
          const area = document.querySelector(".studio .code"), note = document.getElementById("ai-note");
          if (m.phase) { st.busy = m.phase; text = ""; if (note) note.textContent = t("st_" + m.phase); }
          if (m.text) { text += m.text; if (area) { area.value = text; area.scrollTop = area.scrollHeight; } }
        };
        invoke("ai_generate", { system: st.system, prompt: st.idea, code: before }).then(ok, no);
      });
      Object.assign(st, { code: r.code, about: r.about, problems: r.problems, idea: "" });
      if (!st.name) st.name = (/"\s*([A-Z][A-Z0-9 ]{3,24}?)\s*"/.exec(r.code)?.[1] ?? "").trim();
    } catch (e) { st.code = before; fail(e); }
    aiView = null;
    st.busy = "";
    if (app.view === "studio") draw();
  };
  const make = btn(t(st.code ? "st_apply" : "st_make"), gen, ".main");
  make.disabled = !st.idea.trim() || !!st.busy;
  const run = h("button.btn.main.play", { type: "button", onclick: async () => {
    try {
      const r = await call("studio_build", { system: st.system, name: st.name.trim() || "JOC NOU", code: st.code });
      if (!r.ok) { st.problems = r.problems; return show(); }
      await app.refresh();
      toast(t("st_saved"));
      app.launch(r.id);
    } catch (e) { fail(e); }
  } }, PLAY(), t("st_run"));
  const ready = s.ai_model || s.ai_provider === "anthropic";
  main.replaceChildren(h("div.page.fixed",
    h("div.bar", h("h1", t("st_title")), ready && btn(engineLabel(s), () => aiDialog(app, draw)), st.code && !st.busy && btn(t("st_new"), async () => { if (await confirmBox(t("st_new"), t("st_replace"), t("st_new"))) { Object.assign(st, { code: "", name: "", idea: "", about: "", problems: null }); draw(); } })),
    h("p.soft", t("st_lead")),
    h("div.studio",
      h("div.col.scroll", { style: "padding:4px;gap:16px" },
        h("div.col", h("span.soft", t("st_sys")), seg(t("st_sys"), Object.entries(sys), st.system, (v) => { st.system = v; draw(); check(); }),
          st.system === "c64" && !(app.state.c64_roms.basic && app.state.c64_roms.kernal) && h("p.soft", t("st_roms"))),
        !ready && h("div.box", h("b", t("st_setup")), h("p.soft", t("st_setup2")), btn(t("st_setup"), () => aiDialog(app, draw))),
        h("label.f", t(st.code ? "st_change" : "st_idea"), idea),
        st.busy ? h("div.row", h("span.ok", { id: "ai-note", role: "status" }, t("st_" + st.busy)), btn(t("st_stop"), () => invoke("ai_stop"))) : make,
        st.about && h("p.about", st.about),
        h("label.f", t("st_name"), name), list, run),
      code)));
  show();
  if (st.code && !st.problems && !st.busy) check();
}
const engineLabel = (s) => (s.ai_provider === "anthropic" ? `${t("ai_claude")} · ${s.ai_model || "claude-opus-5-6"}` : s.ai_model);

async function aiDialog(app, done) {
  const s = app.state.settings;
  let prov = s.ai_provider;
  const has = await invoke("ai_key_status").catch(() => false);
  await dialog(t("ai_t"), (close) => {
    const url = h("input.field", { type: "url", value: s.ai_url }), key = h("input.field", { type: "password", autocomplete: "off", placeholder: t("ai_key_ph") });
    const model = h("select.field"), note = h("span.mute", { role: "status" });
    const fill = (list) => { const cur = prov === s.ai_provider ? s.ai_model : ""; if (cur && !list.includes(cur)) list = [cur, ...list]; model.replaceChildren(...list.map((m) => h("option", { value: m, selected: m === cur }, m))); };
    const find = async () => {
      try { await app.set({ ai_provider: prov, ai_url: url.value.trim() }); const l = await invoke("ai_models"); fill(l); if (prov !== "anthropic") note.textContent = t("ai_found", { n: l.length }); } catch (e) { fill([]); note.textContent = errText(e); }
    };
    const body = h("div.col");
    const draw = () => {
      note.textContent = "";
      body.replaceChildren(...(prov === "anthropic"
        ? [h("label.f", t("ai_key"), key), has ? h("div.row", h("span.ok", "✓ " + t("ai_key_ok")), btn(t("forget"), () => invoke("ai_key_set", { key: "" }).then(() => close(true)).catch(fail), ".plain")) : "", h("p.mute", t("ai_note"))]
        : [h("label.f", t("ai_url"), url), h("div.row", btn(t("ai_find"), find), note)]), h("label.f", t("ai_model"), model));
      find();
    };
    draw();
    return [h("p.soft", t("st_setup2")), seg(t("ai_t"), [["openai", t("ai_local")], ["anthropic", t("ai_claude")]], prov, (v) => { prov = v; draw(); }), body,
      h("div.acts", btn(t("close"), () => close()), btn(t("save"), async () => {
        try { if (prov === "anthropic" && key.value.trim()) await invoke("ai_key_set", { key: key.value }); await app.set({ ai_provider: prov, ai_url: url.value.trim(), ai_model: model.value }); close(true); } catch (e) { fail(e); }
      }, ".main"))];
  });
  done();
}

// ---------- Setări ----------

export function looks(app, redraw) {
  const s = app.state.settings;
  const sample = { dark: ["games", "Corabia"], light: ["apps", "Tabel"], beige: ["commodore", "Raliul"], ember: ["games", "Castelul"], green: ["apps", "Nava"], dos: ["games", "Labirint"], commodore: ["commodore", "Nava"], spectrum: ["spectrum", "Livada"] };
  const pv = (k) => { const c = h("canvas", { width: 210, height: 138, "aria-hidden": "true" }), [place, name] = sample[k]; postcard(c, place, { name, kind: place === "apps" && k === "light" ? "app" : "game", section: place === "apps" || place === "games" ? "pc" : place, year: 1994, machine: "" }, null, k); return c; };
  return [
    h("section.col", h("h2", t("t_look")), h("p.soft", t("t_look2")), h("div.themes", Object.keys(THEMES).map((k) => h("button.theme", { type: "button", "aria-pressed": String(k === s.theme), onclick: () => app.set({ theme: k }).then(redraw).catch(fail) }, pv(k), h("b", t("th_" + k)))))),
    h("section.row", { style: "gap:24px;align-items:end" },
      h("label.f", t("t_lang"), h("select.field", { onchange: (e) => app.set({ lang: e.target.value }).then(redraw).catch(fail) }, Object.entries(LANGS).map(([k, n]) => h("option", { value: k, lang: k, selected: k === document.documentElement.lang.slice(0, 2) }, n)))),
      h("div.col", { style: "gap:6px" }, h("span.soft", t("t_view")), seg(t("t_view"), [["auto", t("t_auto")], ["tiles", t("view_tiles")], ["list", t("view_list")]], s.layout, (v) => app.set({ layout: v }).catch(fail)))),
  ];
}

/** Aduce titlurile de pe raftul contului. La pornire tace dacă nu a venit nimic. */
export async function siteSync(app, quiet) {
  const r = await call("site_sync", { lang });
  await diary.refresh();
  if (r.came) { await app.refresh(); app.reload?.(); }
  if (r.came || !quiet) toast([t(r.came ? "c_came" : "c_none", { n: num(r.came) }), !quiet && r.left ? t("c_left", { n: num(r.left) }) : ""].filter(Boolean).join(" "));
}
function account(app, again) {
  const { url, user } = app.state.site;
  if (user) {
    const sync = btn(t("c_sync"), async () => { sync.disabled = true; try { await siteSync(app); } catch (e) { fail(e); } sync.disabled = false; });
    return [h("p", t("c_as", { n: user })), h("div.row", sync, btn(t("w_out"), () => invoke("site_logout").then(again).catch(fail), ".plain"))];
  }
  const name = h("input.field", { autocomplete: "username", required: true, minlength: 3, maxlength: 20 }), pass = h("input.field", { type: "password", autocomplete: "current-password", required: true });
  const ok = h("button.btn.main", { type: "submit" }, t("w_signin"));
  return [h("form.row.sign", { onsubmit: async (e) => {
    e.preventDefault();
    ok.disabled = true;
    try { await invoke("site_login", { name: name.value.trim(), pass: pass.value }); await again(); await siteSync(app); } catch (x) { ok.disabled = false; fail(x); }
  } }, h("label.f", t("w_user"), name), h("label.f", t("w_pass"), pass), ok, btn(t("w_signup"), () => openUrl(`${url}/?lang=${lang}#account`).catch(fail), ".plain"))];
}

/** Copia bibliotecii: un fișier făcut la cerere, plus cele făcute singure în fiecare zi. */
function backups(app, redraw) {
  const all = h("div"), LANG = () => document.documentElement.lang, day = (at) => new Date(at * 1000).toLocaleString(LANG(), { dateStyle: "long", timeStyle: "short" }), size = (n) => new Intl.NumberFormat(LANG(), { style: "unit", unit: n < 1e6 ? "kilobyte" : "megabyte", maximumFractionDigits: n < 1e6 ? 0 : 1 }).format(n / (n < 1e6 ? 1e3 : 1e6));
  const back = async (path) => {
    let i;
    try { i = await call("backup_look", { path }); } catch (e) { return fail(e); }
    let whole = false;
    await dialog(t("bk_back"), (close) => {
      const say = h("p.soft", t("bk_add2"));
      const ok = btn(t("bk_put"), async () => {
        ok.disabled = true;
        try {
          const r = await call("backup_restore", { path, all: whole });
          await Promise.all([diary.open(), gamepad.load(), app.refresh()]);
          // Limba și tema pot fi altele acum.
          await app.set({});
          close();
          redraw();
          toast(t("bk_done", { n: num(r.titles) }));
        } catch (e) { ok.disabled = false; fail(e); }
      }, ".main");
      return [h("p", t("bk_has", { d: day(i.at), n: num(i.titles), m: num(i.new), s: num(i.saves), p: num(i.shots) })), seg(t("bk_back"), [[false, t("bk_add")], [true, t("bk_all")]], whole, (v) => { whole = v; say.textContent = t(v ? "bk_all2" : "bk_add2"); }), say, h("div.acts", btn(t("cancel"), () => close()), ok)];
    });
  };
  const make = btn(t("bk_make"), async () => {
    const d = new Date(), name = `Retroteca ${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}.zip`;
    try { const p = await pick("save", t("bk_make"), ["zip"], name); if (!p) return; make.disabled = true; const r = await call("backup", { path: p }); toast(t("bk_made", { n: size(r.size) })); } catch (e) { fail(e); }
    make.disabled = false;
  });
  call("backups").then((v) => all.replaceChildren(...(v.length ? [h("details", h("summary", h("b", `${t("bk_auto")} (${v.length})`)), h("p.mute", t("bk_auto2")), v.map((b) => h("div.item", h("span.grow.num", day(b.at)), h("span.mute.num", size(b.size)), btn(t("bk_put"), () => back(b.path), ".plain"))))] : []))).catch(console.warn);
  return h("section.col", h("h2", t("bk_t")), h("p.soft", t("bk_text")), h("div.row", make, btn(t("bk_back"), async () => { const p = await pick("file", t("bk_back"), ["zip"]).catch(fail); if (p) back(p); })), all);
}

let engOpen = false;
export function settingsPage(app, main) {
  const S = app.state, s = S.settings, y = main.firstChild?.scrollTop ?? 0;
  const redraw = () => settingsPage(app, main);
  const again = () => app.refresh().then(redraw);
  const check = (k, label, hint) => h("label.check", h("input", { type: "checkbox", checked: s[k], onchange: (e) => app.set({ [k]: e.target.checked }).catch(fail) }), h("span", label, hint && h("span.soft", h("br"), hint)));
  const roots = s.roots.map((r) => h("div.item", h("div.grow.path", r.path), btn(t("rescan"), () => scanFolder(app, null, r.path).then(again)), btn(t("forget_root"), async () => { if (await confirmBox(t("forget_root") + ": " + tail(r.path), t("remove2"), t("forget_root"))) call("root_remove", { path: r.path }).then(again).catch(fail); }, ".plain")));
  const engines = S.engines.filter((e) => S.os === "windows" ? e.id !== "wine" : e.id !== "winevdm" && (e.id !== "cspect" || e.path)).map((e) => h("div.item",
    h("div.grow.col", { style: "gap:2px" }, h("span", h("b", e.name), " ", h(e.path ? "span.ok" : "span.mute", t(e.path ? "found" : "missing"))), h("span.soft", e.runs), e.path && h("span.path", e.path)),
    !e.path && btn(t("get"), () => openUrl(e.site).catch(fail), ".plain"),
    btn(t("pick_exe"), async () => { try { const p = await pick("file", e.name, S.os === "windows" ? ["exe"] : []); if (p) { await call("engine_set", { id: e.id, path: p }); again(); } } catch (x) { fail(x); } }),
    e.manual && btn(t("reset"), () => call("engine_set", { id: e.id }).then(again).catch(fail), ".plain")));
  const ue = (k, label, kind, ext) => h("div.item", h("div.grow.col", { style: "gap:2px" }, h("b", label), h("span.path", s[k] ?? t("chosen_none"))), btn(t("choose"), async () => { try { const p = await pick(kind, label, ext); if (p) { await app.set({ [k]: p }); again(); } } catch (e) { fail(e); } }));
  const roms = async (kind) => { try { const p = await pick(kind, t("t_roms")); if (p) { await call("c64_roms_add", { path: p }); toast(t("rom_ok")); again(); } } catch (e) { fail(e); } };
  const ueOk = !S.ue2_missing && S.engines.find((e) => e.id === "ue2")?.path;
  main.replaceChildren(h("div.page", { style: "gap:30px" }, h("h1", t("settings")), looks(app, redraw),
    h("section.col", h("h2", t("t_general")), check("online", t("t_online"), t("t_online2")), check("fullscreen", t("t_full"))),
    gamepad.padBox(),
    h("section.col", h("h2", t("c_title")), h("p.soft", t("c_text")), account(app, again)),
    backups(app, redraw),
    h("section.col", h("div.row", h("h2.grow", t("t_folders")), btn(t("scan_folder"), () => scanFolder(app).then(again))), roots.length ? h("div", roots) : h("p.mute", t("t_folders0"))),
    h("section.col", h("h2", t("t_c64u")), h("p.soft", t("t_c64u2")), h("div", ue("ue2_firmware", t("ue2_fw"), "file", ["ue2"])), ueOk && h("p.ok", "✓ " + t("ue2_ok"))),
    h("section.col", { id: "c64-roms" }, h("h2", t("t_roms")), h("p.soft", t("t_roms2")),
      h("div", ["basic", "kernal", "chargen", "dos"].map((k) => h("div.item", h("b.grow", t("rom_" + k)), S.c64_roms[k] ? h("span.ok", "✓ " + t("rom_yours")) : h("span.mute", t(k === "dos" ? "missing" : "rom_free"))))),
      S.c64_roms.basic !== S.c64_roms.kernal && h("p.soft", { role: "status" }, t("rom_pair")),
      h("div.row", btn(t("rom_folder"), () => roms("folder")), btn(t("rom_file"), () => roms("file")), Object.values(S.c64_roms).some(Boolean) && btn(t("rom_drop"), async () => { if (await confirmBox(t("rom_drop"), t("rom_drop2"), t("rom_drop"))) call("c64_roms_forget").then(again).catch(fail); }, ".plain"))),
    h("details.col", { open: engOpen, ontoggle: (e) => (engOpen = e.target.open) }, h("summary", h("h2", t("t_engines"))), h("div.row", h("p.soft.grow", t("t_engines2")), btn(t("redetect"), () => call("engine_detect").then(again).catch(fail))), h("div", engines)),
    h("div.row", h("span.mute", `Retroteca ${S.version}`), app.newer && [h("b", t("u_new", { v: app.newer.version })), btn(t("u_get"), () => openUrl(`${app.newer.url}?lang=${lang}`).catch(fail))])));
  main.firstChild.scrollTop = y;
}
