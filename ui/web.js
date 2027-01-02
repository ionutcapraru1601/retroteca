// Retroteca pe web: colecția liberă, raftul fiecăruia, contul și BBS-ul din browser.
import { http } from "./api.js";
import { h, t, num, setLang, lang, LANGS, toast, fail, dialog, confirmBox } from "./util.js";
import { grid, keys, glide, center, air, shot, cover, story, facts, viewSeg, parts, machineName, PLAY } from "./shelf.js";
import { isModern, looks } from "./pages.js";
import { play, playing, quit } from "./player.js";
import { coarse } from "./touch.js";
import { room } from "./room.js";
import { icon } from "./icons.js";
import { foot } from "./foot.js";
import * as diary from "./diary.js";
import * as shots from "./shots.js";
import * as gamepad from "./gamepad.js";
import * as tv from "./tv.js";
import { own } from "./guides.js";
import { dial } from "./line.js";

let main, side, me = { user: null }, view = "", closeBbs = null, visits = null;
const post = (url, body, method = "POST") => http(url, { method, headers: { "Content-Type": "application/json" }, body: JSON.stringify(body ?? {}) });
const btn = (text, onclick, cls = "") => h("button.btn" + cls, { type: "button", onclick }, text);

// Serverul trimite pagina direct în limba și în tema alese.
const note = (k, v) => { document.cookie = `${k}=${v}; path=/; max-age=31536000; samesite=lax`; };

// Tema și limba sunt ale browserului, nu ale contului. Site-ul este în română până se alege altă limbă, din bară sau prin ?lang= în adresă.
const load = () => {
  let s = {};
  try { s = JSON.parse(localStorage.retroteca ?? "{}"); } catch { /* fără stocare */ }
  const asked = new URLSearchParams(location.search).get("lang");
  s.lang = LANGS[asked] ? asked : LANGS[s.lang] ? s.lang : "ro";
  if (s.lang === asked) { note("limba", asked); try { localStorage.retroteca = JSON.stringify(s); } catch { /* fără stocare */ } }
  return s;
};
const app = {
  state: { settings: { theme: "dark", layout: "auto", ...load() } },
  modern() { return isModern(this.state.settings.theme); },
  mode() { const s = this.state.settings; return s.layout === "auto" ? (this.modern() ? "room" : "list") : s.layout; },
  async set(v) {
    Object.assign(this.state.settings, v);
    if (v.lang) {
      note("limba", v.lang);
      const u = new URL(location.href);
      if (u.searchParams.has("lang")) { u.searchParams.delete("lang"); history.replaceState(history.state, "", u); }
    }
    try { localStorage.retroteca = JSON.stringify(this.state.settings); } catch { /* fără stocare: ține până la închidere */ }
    await look();
  },
};

async function look() {
  const s = app.state.settings;
  if (document.documentElement.dataset.theme !== s.theme) { document.documentElement.dataset.theme = s.theme; note("tema", s.theme); }
  document.body.classList.toggle("list-nav", !isModern(s.theme));
  document.body.classList.toggle("modern", isModern(s.theme));
  room.mount(isModern(s.theme) ? s.theme : null);
  if (view) room.go(DESK[view] ?? view);
  await setLang(s.lang);
  nav();
  foot(visits);
  document.querySelector("meta[name=theme-color]").content = getComputedStyle(document.body).backgroundColor;
}

const PAGES = { free: freePage, shelf: shelfPage, diary: diaryPage, bbs: bbsPage, account: accountPage, looks: looksPage, app: appPage, game: gamePage };
const NAME = { free: "w_free", shelf: "w_shelf", diary: "j_t", bbs: "w_bbs", account: "w_account", looks: "t_look", app: "w_app" };

// Biroul la care se oprește camera pentru fiecare pagină.
const DESK = { free: "games", shelf: "games", game: "games", app: "settings" };
const desk = (x) => (x.section === "pc" ? "games" : x.section);

function nav() {
  // Pe ecrane mici, numele scurt; pe telefon, paginile stau jos, sub deget.
  const item = (id, text, short, href = "#" + id, cls = "") => h("a.nav" + cls, { href, "aria-current": view === id ? "page" : null }, icon(id), h("span.long", text), h("span.brief", short ?? text));
  side.setAttribute("aria-label", "Retroteca");
  side.replaceChildren(h("a", { id: "brand", href: "./" }, h("img", { src: "icon.svg", alt: "", width: 32, height: 32 }), "Retroteca"),
    h("div.group", item("free", t("w_free"), t("n_free")), item("shelf", t("w_shelf"), t("n_shelf")), item("diary", t("j_t"), t("j_t"), "#diary", ".high"), item("bbs", "BBS Retrolab", "BBS"), item("app", t("w_app"), t("n_app"), "aplicatia"), item("looks", t("t_look"), t("t_look"), "#looks", ".low")),
    h("div.foot", me.user ? item("account", me.user.name) : btn(t("w_signin"), () => signIn(false)), item("looks", t("t_look"), t("t_look"), "#looks", ".high"), langs()));
}
function langs() {
  const s = h("select", { "aria-label": t("t_lang"), title: t("t_lang"), onchange: () => app.set({ lang: s.value }).then(route).then(() => side.querySelector(".langs select").focus()).catch(fail) },
    Object.entries(LANGS).map(([k, n]) => h("option", { value: k, lang: k === "zh" ? "zh-Hans" : k, selected: k === lang }, n)));
  // Pe telefon rămâne numai prescurtarea, cu lista întreagă la atingere.
  return h("label.langs", h("b", { "aria-hidden": "true" }, lang === "zh" ? "中" : lang.toUpperCase()), s);
}

/** Jocurile și aplicația au adresa lor; restul paginilor stau după #. */
function where() {
  const game = location.pathname.match(/\/joc\/([\w-]+)\/?$/)?.[1], tag = location.hash.slice(1);
  return game ? ["game", game] : /\/aplicatia\/?$/.test(location.pathname) ? ["app"] : [NAME[tag] && tag !== "app" ? tag : "free"];
}
async function route() {
  closeBbs?.();
  closeBbs = null;
  const [to, id] = where();
  view = to;
  nav();
  document.body.classList.toggle("flat", !["bbs", "game"].includes(view));
  if (!DESK[view]) room.go(view);
  if (view !== "game") document.title = `${view === "bbs" ? "BBS Retrolab" : t(NAME[view])} · Retroteca`;
  main.scrollTop = 0;
  await PAGES[view](id);
}
/** Linkurile din site schimbă pagina fără reîncărcare. */
function follow(e) {
  const a = e.target.closest?.("a[href]");
  if (!a || a.target || a.hasAttribute("download") || e.button || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey || a.origin !== location.origin) return;
  if (!/^\/(joc\/[\w-]+|aplicatia)?\/?$/.test(a.pathname)) return;
  e.preventDefault();
  if (a.href !== location.href) history.pushState(null, "", a.href);
  route().catch(fail);
}
const reload = async () => { me = await http("api/me"); await diary.open(me.user).catch(console.warn); await route(); };

// ---------- Cont ----------

function signIn(fresh) {
  return dialog(t(fresh ? "w_signup" : "w_signin"), (close) => {
    const name = h("input.field", { name: "username", autocomplete: "username", required: true, minlength: 3, maxlength: 20 });
    const pass = h("input.field", { type: "password", name: "password", autocomplete: fresh ? "new-password" : "current-password", required: true, minlength: fresh ? 10 : null });
    const ok = h("button.btn.main", { type: "submit" }, t(fresh ? "w_signup" : "w_signin"));
    return h("form", { onsubmit: async (e) => {
      e.preventDefault();
      ok.disabled = true;
      try { await post(fresh ? "api/signup" : "api/login", { name: name.value.trim(), pass: pass.value }); close(true); if (fresh) await diary.adopt().catch(console.warn); await reload(); toast(t("w_welcome", { n: me.user.name })); } catch (x) { ok.disabled = false; fail(x); }
    } }, h("label.f", t("w_user"), name), h("label.f", t("w_pass"), pass, fresh && h("span.mute", t("w_pass2"))),
    h("div.acts", h("button.btn.plain", { type: "button", style: "margin-right:auto", onclick: () => { close(); signIn(!fresh); } }, t(fresh ? "w_signin" : "w_signup")), btn(t("cancel"), () => close()), ok));
  });
}

async function accountPage() {
  if (!me.user) return needLogin(t("w_account"));
  const old = h("input.field", { type: "password", autocomplete: "current-password" }), neu = h("input.field", { type: "password", autocomplete: "new-password", minlength: 10, required: true });
  main.replaceChildren(h("div.page", { style: "gap:26px" }, h("div.bar", h("h1", me.user.name), btn(t("w_out"), () => post("api/logout").then(reload).catch(fail))),
    h("p.soft.num", t("w_used", { a: num(Math.ceil(me.used / 1048576)), b: num(me.quota / 1048576) })),
    h("div.grid2",
      h("section.box", h("h2", t("w_bbs_code")), h("p.soft", t("w_bbs_code2")), h("div", btn(t("w_new_code"), async () => {
        try { const r = await post("api/code"); await dialog(t("w_bbs_code"), (close) => [h("p", { style: "font:700 34px var(--head);letter-spacing:.12em;user-select:all" }, r.code), h("p", t("w_once")), h("div.acts", btn(t("close"), () => close(), ".main"))]); } catch (e) { fail(e); }
      }))),
      h("form.box", { onsubmit: async (e) => { e.preventDefault(); try { await post("api/password", { old: old.value, new: neu.value }); e.target.reset(); toast(t("w_passok")); me = await http("api/me"); } catch (x) { fail(x); } } },
        h("h2", t("w_change")), me.pass && h("label.f", t("w_oldpass"), old), h("label.f", t("w_newpass"), neu, h("span.mute", t("w_pass2"))), h("div", h("button.btn", { type: "submit" }, t("w_change")))),
      h("section.box", h("h2", t("w_delacc")), h("p.soft", t("w_delacc2")), h("div", btn(t("w_delacc"), () => dialog(t("w_delacc"), (close) => {
        const p = h("input.field", { type: "password", autocomplete: "current-password" });
        return [h("p", t("w_delacc2")), me.pass && h("label.f", t("w_pass"), p), h("div.acts", btn(t("cancel"), () => close()), btn(t("w_delacc"), () => post("api/me", { name: "", pass: p.value }, "DELETE").then(() => { close(); location.hash = "free"; return reload(); }).catch(fail), ".main"))];
      })))))));
}

const needLogin = (title, text = t("w_login_need")) => main.replaceChildren(h("div.page", h("h1", title), h("div.empty", h("p", text), h("div.row", btn(t("w_signin"), () => signIn(false), ".main"), btn(t("w_signup"), () => signIn(true))))));

function looksPage() {
  main.replaceChildren(h("div.page", { style: "gap:30px" }, h("h1", t("t_look")), looks(app, looksPage), gamepad.padBox()));
}

// ---------- Colecție și raft ----------

// Butonul Înapoi al telefonului închide jocul, nu pagina din spatele lui.
let back = false;
const leaveGame = () => { if (history.state?.joc) { back = true; history.back(); } };
/** Pornește un titlu de pe site. */
const begin = (x, onend, join) => (history.state?.joc || history.pushState({ joc: 1 }, ""), timed(x.id, onend, (onend) => play({ core: x.machine === "x16" ? "x16" : { spectrum: "zx", commodore: "c64", pc: "dos" }[x.section], machine: x.machine, discs: x.discs, name: x.name, id: x.id, conf: x.conf, keys: x.keys, press: x.press, score: x.score, user: !!me.user, site: x.free, join, intro: room.enter(), onend }).catch(fail)));
/** Timpul jucat se numără de la pornire până la ieșire. */
const timed = (id, after, run) => { const stop = diary.clock(id); return run(() => { leaveGame(); room.leave(); Promise.resolve(stop()).finally(() => document.getElementById("tv")?.refresh()); after?.(); }); };

let picked = null, mark = "";
function shelfView(title, lead, data, empty, extra = []) {
  const list = h("div.scroll"), card = h("aside", { "aria-label": t("about") }), hero = h("section.hero", { "aria-live": "polite" });
  let items = [];
  const sift = () => { items = data.items.filter((i) => diary.marked(i.id, mark)); if (!items.some((i) => i.id === picked)) picked = items[0]?.id ?? null; };
  const start = (id) => begin(items.find((i) => i.id === id));
  const details = (on) => { page.classList.toggle("det", on); if (on) card.querySelector("button")?.focus(); else hero.querySelector(".info")?.focus(); };
  const select = (id, smooth = true) => {
    picked = id;
    list.querySelectorAll("[data-id]").forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.id === id)));
    center(list, id, smooth);
    const x = items.find((i) => i.id === id);
    air(x, data.presets);
    room.go(desk(x));
    drawCard(card, hero, x, data.presets, start, details);
    // Pe telefon, fișa stă deasupra cutiilor: la alegere se aduce la vedere.
    if (smooth && coarse.matches && app.mode() === "tiles" && innerWidth <= 820) card.scrollIntoView({ behavior: "smooth", block: "start" });
  };
  const draw = () => {
    const mode = app.mode(), scene = mode === "room" && items.length > 0;
    page.className = "page " + (scene ? "scene" : "fixed");
    document.body.classList.toggle("flat", !scene);
    hero.hidden = !scene;
    card.hidden = !items.length;
    list.replaceChildren(items.length ? grid(items, data.presets, mode === "room" ? "room" : mode === "tiles", picked, select, start) : data.items.length ? h("div.empty", h("p", t("j_none"))) : empty);
    if (items.length) select(picked, false);
    else { room.go("games"); room.show(null); }
  };
  const page = h("div.page", h("div.bar.tools", h("h1", title), data.items.length ? h("span.mute.num", t("count", { n: num(data.items.length) })) : "", h("span.soft.lead", lead), h("span.gap"), data.items.length > 0 && [diary.filter(mark, false, (v) => { mark = v; sift(); draw(); }), diary.dice(() => diary.today(data.items.filter((i) => i.kind === "game"), data.presets, (x) => begin(x), (x) => { if (!items.some((i) => i.id === x.id)) { mark = ""; page.querySelector(".tools select").value = ""; sift(); draw(); } select(x.id); details(true); }).catch(fail)), viewSeg(app, draw)], h("a.btn.low", { href: "#diary", title: t("j_t"), "aria-label": t("j_t") }, icon("diary")), ...extra), hero, h("div.shelf", list, card));
  page.addEventListener("keydown", (e) => { if (e.key === "Escape" && page.classList.contains("det")) details(false); });
  main.replaceChildren(page);
  sift();
  keys(list, start);
  glide(list);
  draw();
}

/** Datele unui joc din colecție; un joc fără editor este publicat chiar de autorul lui. */
const about = (x) => facts({ ...x, publisher: t("f_self"), link: /^https:/.test(x.source ?? "") && h("a", { href: x.source, target: "_blank", rel: "noopener" }, new URL(x.source).hostname.replace(/^www\./, "")) });

function drawCard(box, hero, x, presets, start, details) {
  const mine = myShelf.has(x.id), scene = app.mode() === "room";
  const toggle = async () => { if (!me.user) return signIn(false); try { await post("api/shelf/" + x.id, null, mine ? "DELETE" : "POST"); await route(); } catch (e) { fail(e); } };
  const drop = async () => { if (await confirmBox(t("w_delete"), t("w_delete2", { n: x.name }), t("w_delete"))) http("api/files/" + x.id, { method: "DELETE" }).then(() => { diary.forget(x.id); return route(); }).catch(fail); };
  const d = { title: { ...x, opts: {}, media: Array(x.discs).fill("x." + x.ext), path: "x." + x.ext }, engine: "builtin" };
  const sub = [x.year, t(x.kind), machineName(x, presets)].filter(Boolean).join(" · ");
  const go = () => h("button.btn.main.play", { type: "button", onclick: () => start(x.id) }, PLAY(), t("play")), keep = () => x.free && btn(t(mine ? "w_off_shelf" : "w_to_shelf"), toggle, ".keep");
  if (scene) hero.replaceChildren(h("h2", x.name), h("p.meta", sub), x.about ? h("p.about", x.about) : "", h("div.row", go(), h("button.btn.info", { type: "button", onclick: () => details(true) }, icon("info"), t("details")), diary.heart(x.id), keep() || ""));
  box.className = "card";
  box.style.cssText = document.querySelector(`[data-id="${x.id}"]`)?.style.cssText || "--c:var(--c2)";
  box.replaceChildren(scene ? h("button.btn.shut", { type: "button", onclick: () => details(false) }, t("close")) : "", cover(x, presets),
    h("div.top", h("h2", x.name), h("span.mute", sub), diary.heart(x.id)),
    h("div.in", h("p.ok", "✓ " + t("auto_ok")),
      x.free ? h("div.col", h("h3", t("f_t")), story(x.story), about(x)) : h("p.mute", t("w_private")),
      x.free ? [h("a.btn", { href: "joc/" + x.id }, t("g_page")), keep()] : btn(t("w_delete"), drop, ".plain"),
      diary.panel(x), own(x), shots.strip(x),
      h("h3", t("f_hw")), parts(d, presets)),
    h("div.go", go()));
}

let myShelf = new Set();
async function freePage() {
  const [data, own, week] = await Promise.all([http("api/catalog?lang=" + lang), me.user ? http("api/shelf?lang=" + lang) : { items: [] }, http("api/challenge?lang=" + lang).catch(() => null)]);
  myShelf = new Set(own.items.map((i) => i.id));
  shelfView(t("w_free"), t("w_free2"), data, h("div.empty", h("p", t("w_free0"))), week ? [h("a.btn.week", { href: "joc/" + week.id }, icon("cup"), h("span", h("span.wide", t("ch_t") + ": "), h("b", week.name)))] : []);
}

// ---------- Pagina unui joc ----------

/** Modul televizor pe site: ce ai început, favoritele, raftul tău și colecția, pe sisteme. */
let presets = [];
async function tvRows() {
  const [all, own] = await Promise.all([http("api/catalog?lang=" + lang), me.user ? http("api/shelf?lang=" + lang) : { items: [] }]);
  presets = all.presets;
  const every = [...new Map([...own.items, ...all.items].map((x) => [x.id, x])).values()], last = (x) => diary.last(x.id) ?? 0;
  return [["tv_go", every.filter(last).sort((a, b) => last(b) - last(a)).slice(0, 30)], ["j_fav", every.filter((x) => diary.marked(x.id, "fav"))], ["j_todo", every.filter((x) => diary.marked(x.id, "todo"))], ["w_shelf", own.items], ...["spectrum", "commodore", "pc"].map((s) => [s === "pc" ? "games" : s, all.items.filter((x) => x.section === s)])].map(([k, items]) => ({ title: t(k), items }));
}
tv.setup({ rows: tvRows, presets: () => presets, start: (x) => begin(x), about: (x) => x.about,
  details: (x) => h("div.both", cover(x, presets), h("div.col", x.free ? [h("h3", t("f_t")), story(x.story), about(x)] : h("p.mute", t("w_private")), diary.panel(x), own(x), shots.strip(x))) });

const kb = (n) => `${num(Math.max(1, Math.round(n / 1024)))} KB`;
async function share(x) {
  const url = new URL("joc/" + x.id, document.baseURI).href;
  // Pe telefon se deschide lista lui de aplicații; altundeva se copiază adresa.
  if (navigator.share && matchMedia("(pointer: coarse)").matches) return navigator.share({ title: x.name, url }).catch(() => {});
  await navigator.clipboard.writeText(url);
  toast(t("g_copied"));
}

function board(title, list, x, again) {
  const drop = (n) => post("api/scores/" + x.id, { name: n }, "DELETE").then(again).catch(fail);
  return h("div", h("h3", title), list.length ? h("ol.board", list.map((r) => h("li", { class: r.name === me.user?.name ? "me" : null }, h("span", r.name), h("b.num", num(r.score)), me.user?.admin && h("button.btn.plain.small", { type: "button", title: t("g_drop", { n: r.name }), "aria-label": t("g_drop", { n: r.name }), onclick: () => drop(r.name) }, "×")))) : h("p.mute", t("g_none")));
}

async function gamePage(id) {
  const r = await http(`api/game/${id}?lang=${lang}`).catch((e) => { if (e.code === "not_found") return null; throw e; });
  if (!r) return main.replaceChildren(h("div.page", h("h1", "Retroteca"), h("div.empty", h("p", t("g_lost")), h("a.btn.main", { href: "#free" }, t("w_free")))));
  const x = r.item, best = h("section.box"), day = new Date(x.ends * 1000 - 1000).toLocaleDateString(document.documentElement.lang, { weekday: "long", day: "numeric", month: "long" });
  document.title = `${x.name} · Retroteca`;
  const scores = async () => {
    const s = await http("api/scores/" + id);
    best.replaceChildren(...[h("h2", t("g_best")), x.week && h("p.soft", t("ch_d", { d: day })), h("div.grid2", board(t("g_week"), s.week, x, scores), board(t("g_ever"), s.all, x, scores))].filter(Boolean));
  };
  const keep = btn("", async () => { if (!me.user) return signIn(false); try { await post("api/shelf/" + id, null, x.mine ? "DELETE" : "POST"); x.mine = !x.mine; name(); } catch (e) { fail(e); } });
  const name = () => { keep.textContent = t(x.mine ? "w_off_shelf" : "w_to_shelf"); };
  name();
  // Invitat la un joc în doi: butonul mare duce la prietenul care așteaptă, o singură dată.
  let call = new URLSearchParams(location.search).get("doi");
  const go = () => { const code = call; if (call) { call = null; history.replaceState(null, "", location.pathname); wait.remove(); word.textContent = t("play"); } begin(x, () => x.score && scores().catch(fail), code); };
  const wait = h("p.week", t("duo_call")), word = h("span", t(call ? "duo_enter" : "play"));
  const d = { title: { ...x, opts: {}, media: Array(x.discs).fill("x." + x.ext), path: "x." + x.ext }, engine: "builtin" };
  room.go(desk(x));
  air(x, r.presets);
  main.replaceChildren(h("div.page.game",
    h("section.hero", !app.modern() && cover(x, r.presets), x.week && h("p.week", icon("cup"), t("ch_t")), h("h1", x.name), h("p.meta", [x.year, machineName(x, r.presets), x.author].filter(Boolean).join(" · ")), h("p.about", x.about), call && wait,
      h("div.row", h("button.btn.main.play", { type: "button", onclick: go }, PLAY(), word), diary.heart(id), keep, btn(t("g_share"), () => share(x).catch(fail)))),
    h("section.box.tale", app.modern() && cover(x, r.presets), h("div.col", h("h2", t("f_t")), story(x.story), about(x), x.twin && h("a", { href: "joc/" + x.twin.id }, t("g_twin", { n: x.twin.name })))),
    h("div.grid2", x.score && best, h("div.box", diary.panel(x)), h("div.box", own(x)), h("div.box", shots.strip(x)),
      h("section.box", h("h2", t("g_real")), h("p.soft", t("g_real2")), h("div.links", x.downloads.map((f) => h("a", { href: `file/${id}/${encodeURIComponent(f.name)}`, download: f.name }, h("span", kb(f.size)), f.name)))),
      h("section.box", h("h2", t("f_hw")), parts(d, r.presets)))));
  if (x.score) await scores();
}

// ---------- Jurnal ----------

async function diaryPage() {
  await diary.open(me.user);
  const [all, own] = await Promise.all([http("api/catalog?lang=" + lang), me.user ? http("api/shelf?lang=" + lang) : { items: [] }]), by = new Map([...all.items, ...own.items].map((x) => [x.id, x]));
  diary.page(main, { again: diaryPage, names: (id) => by.get(id), presets: all.presets, go: (x) => { if (x.free) { history.pushState(null, "", "joc/" + x.id); route().catch(fail); } else { picked = x.id; mark = ""; location.hash = "shelf"; } },
    guest: !me.user && h("div.row", h("p.soft.grow", t("js_guest")), h("div.row", btn(t("w_signin"), () => signIn(false)), btn(t("w_signup"), () => signIn(true)))) });
}

// ---------- Aplicația de desktop ----------

async function appPage() {
  const r = await http("api/release").catch(() => null), os = /linux/i.test(navigator.userAgent) && !/android/i.test(navigator.userAgent) ? "linux" : "windows";
  const SYS = { windows: "Windows", linux: "Linux" }, film = lang === "ro" ? "ro" : "en";
  const kits = (o) => (r?.files ?? []).filter((f) => f.os === o && f.url);
  const load = (o, main) => { const k = kits(o); return k.length ? k.map((f, i) => h("a.btn" + (main && !i ? ".main" : ""), { href: f.url, title: f.name }, t("a_get", { o: SYS[o] + (k.length > 1 ? ` (${f.name.match(/\.(tar\.)?\w+$/)[0]})` : "") }), f.size ? h("span.mute.num", ` ${num(Math.round(f.size / 1048576))} MB`) : "")) : h("p.soon", t("a_soon", { o: SYS[o] })); };
  const all = [os, os === "linux" ? "windows" : "linux"];
  main.replaceChildren(h("div.page.app", h("section.hero", h("h1", t("a_t")), h("p.about", t("a_d")), h("div.row", all.map((o, i) => load(o, !i))), r?.version && h("p.meta2", t("a_ver", { v: r.version }), r.mirror && [" · ", h("a", { href: r.mirror }, t("a_git"))])),
    h("video.film", { src: `film/${film}.mp4`, poster: `film/${film}.jpg`, controls: true, preload: "none", playsinline: true, width: 1280, height: 720, "aria-label": t("a_film") }),
    h("div.feats", [1, 2, 3, 8, 9, 7, 4, 5, 6].map((n) => h("section.box", h("h2", t("a_" + n)), h("p", t(`a_${n}d`))))),
    h("h2.look", t("a_look")), looks(app, appPage)[0]));
}

async function shelfPage() {
  if (!me.user) return needLogin(t("w_shelf"));
  const data = await http("api/shelf?lang=" + lang);
  myShelf = new Set(data.items.map((i) => i.id));
  const file = h("input", { type: "file", multiple: true, hidden: true, accept: ".tap,.tzx,.z80,.sna,.szx,.d64,.t64,.prg,.p00,.crt,.zip", onchange: () => send([...file.files]) });
  const send = async (list) => {
    for (const f of list) {
      toast(t("w_uploading", { n: f.name }));
      try { picked = (await http("api/upload?name=" + encodeURIComponent(f.name), { method: "POST", headers: { "Content-Type": "application/octet-stream" }, body: f })).id; toast(t("added", { n: f.name })); } catch (e) { fail(e.code === "net" && f.size > 16e6 ? { code: "too_big" } : e); }
    }
    await route();
  };
  const up = () => file.click();
  shelfView(t("w_shelf"), t("w_drop") + " " + t("w_rights"), data, h("div.empty", h("h2", t("w_shelf0")), h("p.soft", t("w_shelf2")), h("div.row", btn(t("w_upload"), up, ".main"), h("a.btn", { href: "#free" }, t("w_free")))), [btn(t("w_upload"), up, ".main"), file]);
  const page = main.firstChild;
  page.addEventListener("dragover", (e) => e.preventDefault());
  page.addEventListener("drop", (e) => { e.preventDefault(); send([...e.dataTransfer.files]); });
}

// ---------- BBS ----------

const STRIPE = ["#35D6F2", "#2F6BFF", "#FFD23F", "#FF8A2A", "#F0402E"];
/** Ce se vede pe monitor înainte de conectare. */
function teaser(g, w, hh, tm) {
  g.fillStyle = "#04060E"; g.fillRect(0, 0, w, hh);
  for (let i = 0; i < 60; i++) { const z = 1 + (i % 3), x = (((i * 53) % w) - tm * 7 * z) % w; g.fillStyle = ["#3A4A7A", "#8A9AD0", "#FFFFFF"][i % 3]; g.fillRect(Math.round((x + w) % w), (i * 37) % hh, 1, 1); }
  g.textAlign = "center"; g.textBaseline = "alphabetic";
  g.font = '20px "Retroteca Pixel"'; g.fillStyle = "#1B4FD0"; g.fillText("BBS", w / 2 + 1, 31); g.fillStyle = "#7DE8FA"; g.fillText("BBS", w / 2, 30);
  [..."RETROLAB"].forEach((c, i) => { const x = w / 2 - 49 + i * 14, y = 52 + Math.round(Math.sin(tm * 3 + i * 0.6) * 2.4); g.fillStyle = "#7A2A12"; g.fillText(c, x + 1, y + 1); g.fillStyle = ["#FFE27A", "#FFD23F", "#FFB52E"][Math.floor(tm * 4 + i) % 3]; g.fillText(c, x, y); });
  STRIPE.forEach((c, i) => { g.fillStyle = c; const o = Math.max(0, 1 - tm % 6) * (i % 2 ? w : -w); g.fillRect(Math.round(8 + o), 60 + i * 2, w - 16, 2); });
  g.font = '10px "Retroteca Pixel"'; g.fillStyle = "#4AFF7A"; const s = "ATDT RETROLAB".slice(0, Math.floor(tm * 7) % 26); g.textAlign = "left"; g.fillText(s + (Math.floor(tm * 3) % 2 ? "_" : ""), 10, 86);
}

async function bbsPage() {
  document.fonts.load('20px "Retroteca Pixel"', "BBS RETROLAB").catch(() => {});
  room.show(teaser);
  const go = h("button.btn.main.play", { type: "button", onclick: () => connect().catch(fail) }, PLAY(), t("w_connect"));
  const ways = await http("api/bbs").catch(() => null);
  main.replaceChildren(h("div.page.scene", h("span"), h("section.hero", h("h1", "BBS Retrolab"), h("p.about", t("w_bbs2")),
    h("div.row", go), ways?.addr && h("dl.ways", h("dt", "Telnet, Commodore 64"), h("dd", ways.addr))), h("span")));
  if (!app.modern()) main.querySelector(".hero").prepend(shot({ name: "BBS Retrolab", section: "pc", kind: "game", year: 1994, machine: "" }, "bbs"));
}

async function connect() {
  if (document.getElementById("line")) return;
  closeBbs = await dial(room.enter(), () => { closeBbs = null; room.leave(); });
}

export async function boot(m, s) {
  [main, side] = [m, s];
  document.body.classList.add("web");
  const who = http("api/me");
  who.catch(() => {});
  await look();
  if (history.state?.joc) history.replaceState(null, "");
  addEventListener("popstate", () => {
    if (back) { back = false; return; }
    if (playing()) return void quit();
    route().catch(fail);
  });
  document.addEventListener("click", follow);
  me = await who;
  await diary.open(me.user).catch(console.warn);
  gamepad.start(tv.toggle).catch(console.warn);
  post("api/visit").then((v) => foot((visits = v))).catch(() => {});
  await route();
}
