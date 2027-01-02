import { call, desktop, invoke, listen, openUrl } from "./api.js";
import { h, t, num, lang, setLang, toast, fail, reveal } from "./util.js";
import { shelfPage, diaryPage, launch, watch, tvDetails } from "./shelf.js";
import { playing } from "./player.js";
import * as gamepad from "./gamepad.js";
import * as tv from "./tv.js";
import * as diary from "./diary.js";
import { dropZone, openPath } from "./install.js";
import { icon } from "./icons.js";
import { foot } from "./foot.js";
import { room } from "./room.js";
import { sessionsPage, studioPage, settingsPage, siteSync, isModern } from "./pages.js";

const main = document.getElementById("main"), side = document.getElementById("side");
const SECTIONS = { games: { section: "pc", kind: "game" }, apps: { section: "pc", kind: "app" }, spectrum: { section: "spectrum" }, commodore: { section: "commodore" } };

export const app = {
  state: null, view: "games", reload: null,
  modern() { return isModern(this.state.settings.theme); },
  mode() { const s = this.state.settings; return s.layout === "auto" ? (this.modern() ? "room" : "list") : s.layout; },
  launch(id, exe) { return launch(this, id, exe); },
  async refresh() { this.state = await call("state"); nav(); },
  async set(v) { this.state.settings = await call("settings_set", v); await look(); },
  go(view) {
    this.view = view;
    this.reload = null;
    nav();
    document.body.classList.toggle("flat", !SECTIONS[view] || this.mode() !== "room");
    room.go(view);
    const page = SECTIONS[view] ? shelfPage(this, main, { id: view, title: t(view), ...SECTIONS[view] }) : { diary: diaryPage, sessions: sessionsPage, studio: studioPage, settings: settingsPage }[view](this, main);
    Promise.resolve(page).catch(fail);
    document.title = `${t({ sessions: "s_title", diary: "j_t" }[view] ?? view)} · Retroteca`;
  },
};
window.goTo = (v) => app.go(v);

async function look() {
  const s = app.state.settings, lang = document.documentElement.lang;
  document.documentElement.dataset.theme = s.theme;
  document.body.classList.toggle("list-nav", !isModern(s.theme));
  document.body.classList.toggle("modern", isModern(s.theme));
  room.mount(isModern(s.theme) ? s.theme : null);
  if (isModern(s.theme)) room.go(app.view);
  await setLang(s.lang);
  nav();
  foot();
  if (lang !== document.documentElement.lang) document.title = "Retroteca";
}

function nav() {
  const c = app.state.counts;
  const item = (id, text) => h("button.nav", { type: "button", "aria-current": app.view === id ? "page" : null, title: c[id] ? t("count", { n: num(c[id]) }) : null, onclick: () => app.go(id) }, icon(id), text);
  side.setAttribute("aria-label", "Retroteca");
  side.replaceChildren(h("span", { id: "brand" }, h("img", { src: "icon.svg", alt: "", width: 32, height: 32 }), "Retroteca"),
    h("div.group", item("games", t("games")), item("apps", t("apps")), item("spectrum", t("spectrum")), item("commodore", t("commodore"))),
    h("div.foot", item("diary", t("j_t")), item("sessions", t("s_title")), item("studio", t("studio")), item("settings", t("settings"))));
}

async function boot() {
  if (!desktop) return (await import("./web.js")).boot(main, side);
  await app.refresh();
  await look();
  // Jocurile noastre care au text vin în limba aplicației.
  await call("welcome", { lang }).then(() => app.refresh()).catch(console.warn);
  await diary.open().catch(console.warn);
  const c = app.state.counts;
  app.go(["games", "spectrum", "commodore", "apps"].find((v) => c[v]) ?? "games");
  const s = await call("launch_status");
  if (s && !["ended", "error"].includes(s.phase)) watch(app, s);
  dropZone(app, listen);
  gamepad.start(tv.toggle).catch(console.warn);
  const opened = () => invoke("opened").then((p) => p && openPath(app, p));
  listen("opened", opened);
  await opened();
  news().catch(console.warn);
}
/** Rândurile din modul televizor: ce ai început, ce îți place, apoi toată biblioteca. */
async function tvRows() {
  const ask = async (title, a) => { const get = (offset) => call("list", { limit: 90, ...a, offset }), r = await get(0); return { title: t(title), items: r.items, total: r.total, more: (n) => get(n).then((r) => r.items) }; };
  const [last, ...rest] = await Promise.all([call("list", { sort: "played", limit: 30 }), ask("j_fav", { mark: "fav" }), ask("j_todo", { mark: "todo" }), ...Object.entries(SECTIONS).sort(([a], [b]) => (a === "apps") - (b === "apps")).map(([k, a]) => ask(k, a))]);
  return [{ title: t("tv_go"), items: last.items.filter((x) => x.played) }, ...rest];
}
tv.setup({ rows: tvRows, presets: () => app.state.presets, start: (x) => app.launch(x.id), about: (x) => call("info", { id: x.id, lang }).then((i) => i.about), details: (x) => tvDetails(app, x) });
addEventListener("covers", () => app.reload?.());
addEventListener("keydown", (e) => { if (desktop && e.key === "F11") { e.preventDefault(); if (!playing() && !e.repeat) tv.toggle(); } });

/** După pornire, fără grabă: ce s-a adunat pe raftul de pe site și dacă a apărut o versiune nouă. */
async function news() {
  if (app.state.site.user) await siteSync(app, true).catch(console.warn);
  app.newer = await call("release");
  if (app.newer) toast(t("u_new", { v: app.newer.version }), { label: t("u_get"), run: () => openUrl(`${app.newer.url}?lang=${lang}`).catch(fail) });
}
addEventListener("contextmenu", (e) => { if (desktop && !e.target.closest("input,textarea,.about,.cheat")) e.preventDefault(); });
boot().then(reveal, (e) => { reveal(); console.error(e); main.replaceChildren(h("p.page.bad", { role: "alert" }, e?.message ?? `${e?.code} ${e?.detail ?? ""}`)); });
