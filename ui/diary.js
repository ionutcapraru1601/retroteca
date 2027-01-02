// Jurnalul jucătorului: favorite, starea jocului, nota, însemnările, timpul jucat și „Ce joc azi?”.
// Aplicația îl ține pe disc, site-ul la cont, iar fără cont rămâne în browser.
import { call, desktop, http, coverUrl } from "./api.js";
import { h, t, num, toast, fail, dialog } from "./util.js";
import { cover, machineName, seg, PLAY } from "./shelf.js";
import { icon } from "./icons.js";

const HERE = "retroteca-jurnal", SHORT = 20, KEEP = 1000;
const blank = () => ({ notes: {}, time: {}, log: [], names: {} });
const secs = () => Math.floor(Date.now() / 1000);
let D = blank(), user = false;

// ---------- Păstrare ----------

const stored = () => { try { return { ...blank(), ...JSON.parse(localStorage[HERE] ?? "{}") }; } catch { return blank(); } };
const keep = () => { try { localStorage[HERE] = JSON.stringify({ notes: D.notes, log: D.log.slice(0, KEEP) }); } catch { /* fără stocare: ține până la închidere */ } };
const tally = (d) => { d.time = {}; for (const [id, , s] of d.log) { const x = (d.time[id] ??= [0, 0]); x[0] += s; x[1]++; } return d; };

/** Jurnalul celui care este în cont acum. */
export async function open(who) {
  user = !!who;
  D = desktop ? await call("diary") : { ...blank(), ...(user ? await http("api/diary") : tally(stored())) };
}
/** Reia jurnalul de pe disc, după un joc pornit în fereastra lui sau după ce a venit ceva din cont. */
export async function refresh() {
  await open(user);
  document.querySelectorAll("[data-note]").forEach((e) => e.redraw?.());
}
const send = (body, last) => http("api/diary", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body), keepalive: !!last });
/** Un cont abia făcut pornește cu ce s-a strâns în browser. */
export async function adopt() {
  const d = stored();
  if (Object.keys(d.notes).length + d.log.length) await send({ notes: d.notes, log: d.log });
  delete localStorage[HERE];
}
/** Titlul a fost șters: pleacă și însemnările lui. */
export const forget = (id) => { delete D.notes[id]; D.log = D.log.filter((p) => p[0] !== id); tally(D); if (!desktop && !user) keep(); };

export const of = (id) => D.notes[id] ?? {};
export const marked = (id, m) => !m || (m === "fav" ? !!of(id).fav : of(id).state === m);

/** Fiecare semn de pe pagină care arată o însemnare se schimbă odată cu ea. */
export const live = (e, id, draw) => { e.dataset.note = id; e.redraw = draw; draw(); return e; };
const redraw = (id) => document.querySelectorAll(`[data-note="${CSS.escape(id)}"]`).forEach((e) => e.redraw?.());

export async function note(id, patch) {
  const old = D.notes[id];
  D.notes[id] = { ...old, ...patch, at: secs() };
  redraw(id);
  try {
    if (desktop) await call("note", { id, ...patch });
    else if (user) await send({ notes: { [id]: patch } });
    else keep();
  } catch (e) {
    if (old) D.notes[id] = old; else delete D.notes[id];
    redraw(id);
    fail(e);
  }
}

async function played(id, at, s, last) {
  const p = D.log.find((p) => p[0] === id && p[1] === at), x = (D.time[id] ??= [0, 0]);
  x[0] += s - (p?.[2] ?? 0);
  if (p) p[2] = s; else { D.log.unshift([id, at, s]); x[1]++; if (of(id).state === "todo") { D.notes[id].state = "now"; if (!desktop) note(id, { state: "now" }); } }
  redraw(id);
  if (desktop) await call("played", { id, at, secs: s });
  else if (user) await send({ log: [[id, at, s]] }, last);
  else keep();
}

/** Numără timpul petrecut într-un joc deschis aici. Cât fereastra este ascunsă, ceasul stă. */
export function clock(id) {
  const at = secs();
  let n = 0, last = performance.now(), on = !document.hidden, sent = 0;
  const beat = () => {
    const now = performance.now();
    // Un pas lung înseamnă că a dormit calculatorul.
    if (on) n += Math.min((now - last) / 1000, 15);
    last = now;
    on = !document.hidden;
  };
  const tell = (end) => { const s = Math.floor(n); if (s < SHORT || s <= sent) return; sent = s; return played(id, at, s, end).catch(console.warn); };
  const timer = setInterval(() => { beat(); if (n >= sent + 60) tell(); }, 10000);
  const away = () => { beat(); if (document.hidden) tell(true); };
  document.addEventListener("visibilitychange", away);
  return async () => { clearInterval(timer); document.removeEventListener("visibilitychange", away); beat(); await tell(); };
}

// ---------- Cuvinte ----------

// Simbolurile sunt aceleași în toate limbile noastre, în afară de chineză.
const SIGN = { hour: ["h", "小时"], minute: ["min", "分钟"], second: ["s", "秒"] };
const unit = (n, u) => `${num(n)} ${SIGN[u][+document.documentElement.lang.startsWith("zh")]}`;
/** „2 h 15 min”; sub un minut, secunde. */
export const span = (s) => { const m = Math.round(s / 60), H = Math.floor(m / 60); return s < 60 ? unit(Math.round(s), "second") : [H && unit(H, "hour"), (m % 60 || !H) && unit(m % 60, "minute")].filter(Boolean).join(" "); };
const midnight = (d) => new Date(d.getFullYear(), d.getMonth(), d.getDate());
const ago = (at) => Math.round((midnight(new Date()) - midnight(new Date(at * 1000))) / 864e5);
const day = (at) => { const n = ago(at); return n >= 0 && n < 7 ? new Intl.RelativeTimeFormat(document.documentElement.lang, { numeric: "auto" }).format(-n, "day") : new Date(at * 1000).toLocaleDateString(document.documentElement.lang, { day: "numeric", month: "long", year: "numeric" }); };
export const last = (id) => D.log.find((p) => p[0] === id)?.[1];

// ---------- Semnele de pe raft și din fișă ----------

/** Pe cutie și în listă: inima favoritelor și bifa jocurilor terminate. */
export function badge(id) {
  const e = h("span.mk");
  return live(e, id, () => e.replaceChildren(...[["heart", of(id).fav, "j_fav1"], ["check", of(id).state === "done", "j_done"]].filter((x) => x[1]).map(([i, , k]) => h("i." + i, { title: t(k) }, icon(i, 14), h("span.sr", t(k))))));
}

export const love = (id) => note(id, { fav: !of(id).fav });
export function heart(id) {
  const b = h("button.btn.heart", { type: "button", onclick: () => love(id) }, icon("heart"));
  return live(b, id, () => { const on = !!of(id).fav, k = t(on ? "j_fav_off" : "j_fav_on"); b.setAttribute("aria-pressed", String(on)); b.setAttribute("aria-label", k); b.title = k; });
}

/** Starea, nota, însemnările și timpul unui titlu. */
export function panel(x) {
  const id = x.id;
  const state = h("div.seg", { role: "group", "aria-label": t("j_state") }, ["todo", "now", "done"].map((s) => h("button", { type: "button", "data-v": s, onclick: () => note(id, { state: of(id).state === s ? "" : s }) }, t("j_" + s))));
  live(state, id, () => state.childNodes.forEach((b) => b.setAttribute("aria-pressed", String(of(id).state === b.dataset.v))));
  const stars = h("div.stars", { role: "group", "aria-label": t("j_stars") }, [1, 2, 3, 4, 5].map((n) => h("button", { type: "button", title: t("j_star", { n }), "aria-label": t("j_star", { n }), onclick: () => note(id, { stars: of(id).stars === n ? 0 : n }) }, icon("star", 24))));
  live(stars, id, () => stars.childNodes.forEach((b, i) => { b.classList.toggle("on", i < (of(id).stars ?? 0)); b.setAttribute("aria-pressed", String(of(id).stars === i + 1)); }));
  let timer;
  const save = () => { clearTimeout(timer); if (text.value.trimEnd() !== (of(id).text ?? "")) note(id, { text: text.value.trimEnd() }); };
  const text = h("textarea.field", { rows: 3, maxlength: 4000, "aria-label": t("j_text"), placeholder: t("j_text_ph"), oninput: () => { clearTimeout(timer); timer = setTimeout(save, 900); }, onchange: save });
  text.value = of(id).text ?? "";
  const time = h("p.mute.num");
  live(time, id, () => { const [s, n] = D.time[id] ?? [0, 0]; time.textContent = s ? t("j_time", { d: span(s), n: num(n), w: day(last(id) ?? secs()) }) : t("j_never"); });
  return h("section.mine", h("h3", t("j_mine")), x.kind !== "app" && state, h("div.row", h("span.soft", t("j_stars")), stars), text, time);
}

/** Filtrul raftului: favorite sau una dintre stări. */
export const filter = (cur, apps, set) => h("select.field", { style: "width:auto", "aria-label": t("j_show"), title: t("j_show"), onchange: (e) => set(e.target.value) },
  [["", apps ? "all" : "j_any"], ["fav", "j_fav"], ...(apps ? [] : [["todo", "j_todo"], ["now", "j_now"], ["done", "j_dones"]])].map(([v, k]) => h("option", { value: v, selected: v === cur }, t(k))));

// ---------- „Ce joc azi?” ----------

export const dice = (run) => h("button.btn.dice", { type: "button", title: t("td_t"), onclick: run }, icon("dice"), h("span", t("td_t")));

/** Alege un joc: mai des unul început sau pus pe listă, dar și unul uitat. `pool` = jocurile din care se alege. */
function choose(pool, seen) {
  const left = pool.filter((x) => !seen.has(x.id)), at = (x) => last(x.id) ?? 0, fresh = (x) => secs() - at(x) > 6 * 3600;
  const sets = [["td_now", 3, (x) => of(x.id).state === "now"], ["td_todo", 3, (x) => of(x.id).state === "todo"], ["td_fav", 2, (x) => of(x.id).fav && of(x.id).state !== "done"], ["td_new", 3, (x) => !at(x) && !of(x.id).state], ["", 1, (x) => at(x) && !of(x.id).state]]
    .map(([why, w, is]) => ({ why, w, list: left.filter((x) => is(x) && fresh(x)) })).filter((s) => s.list.length);
  let r = Math.random() * sets.reduce((a, s) => a + s.w, 0);
  const s = sets.find((s) => (r -= s.w) < 0) ?? { why: "", list: left };
  const x = s.list[Math.floor(Math.random() * s.list.length)];
  return x && { x, why: s.why ? t(s.why) : at(x) ? t("td_last", { w: day(at(x)) }) : "" };
}

export async function today(pool, presets, start, show) {
  const seen = new Set();
  if (!pool.length) return dialog(t("td_t"), (close) => [h("p", t("td_none")), h("div.acts", h("button.btn.main", { type: "button", onclick: () => close() }, t("close")))]);
  await dialog(t("td_t"), (close) => {
    const box = h("div.today");
    const turn = () => {
      let got = choose(pool, seen);
      if (!got) { seen.clear(); got = choose(pool, seen); }
      const { x, why } = got;
      seen.add(x.id);
      box.replaceChildren(h("div.face", cover(x, presets)), h("div.col", h("h3", x.name), h("p.mute", [x.year, machineName(x, presets)].filter(Boolean).join(" · ")), why && h("p", why)),
        h("div.acts", pool.length > 1 && h("button.btn", { type: "button", onclick: () => { turn(); box.querySelector(".acts .btn").focus(); } }, icon("dice"), t("td_other")), h("button.btn", { type: "button", onclick: () => { close(); show(x); } }, t("details")), h("button.btn.main", { type: "button", autofocus: true, onclick: () => { close(); start(x); } }, PLAY(), t("play"))));
    };
    turn();
    return [h("button.btn.plain.shut", { type: "button", "aria-label": t("close"), title: t("close"), onclick: () => close() }, icon("close")), box];
  });
}

// ---------- Pagina jurnalului ----------

const LANG = () => document.documentElement.lang;
/** Zilele ultimei luni sau lunile ultimului an, cu timpul jucat în fiecare. */
function buckets(year) {
  const now = new Date(), out = [];
  for (let i = year ? 11 : 29; i >= 0; i--) {
    const d = year ? new Date(now.getFullYear(), now.getMonth() - i, 1) : new Date(now.getFullYear(), now.getMonth(), now.getDate() - i);
    out.push({ d, s: 0, name: d.toLocaleDateString(LANG(), year ? { month: "long", year: "numeric" } : { weekday: "long", day: "numeric", month: "long" }), tick: year ? d.toLocaleDateString(LANG(), { month: "short" }) : (29 - i) % 7 === 1 || i === 0 ? d.toLocaleDateString(LANG(), { day: "numeric", month: "short" }) : "" });
  }
  for (const [, at, s] of D.log) { const d = new Date(at * 1000), i = out.findLastIndex((b) => b.d <= d); if (i >= 0) out[i].s += s; }
  return out;
}

/** Un singur șir de bare; valoarea fiecăreia apare sub maus, la tastatură și în tabelul pentru cititoarele de ecran. */
function chart(year) {
  const all = buckets(year), most = Math.max(...all.map((b) => b.s)), STEP = [300, 600, 900, 1800, 3600, 7200, 14400, 28800, 57600, 115200, 230400];
  const step = STEP.find((s) => s * 2 >= most) ?? Math.ceil(most / 7200) * 3600, top = step * 2;
  const tip = h("div.tip", { hidden: true }, h("b"), h("span"));
  const say = (e, b) => { tip.hidden = false; tip.children[0].textContent = b.s ? span(b.s) : "0"; tip.children[1].textContent = b.name; const r = e.currentTarget.getBoundingClientRect(), o = box.getBoundingClientRect(), x = r.left + r.width / 2 - o.left; tip.style.left = `${Math.max(tip.offsetWidth / 2, Math.min(o.width - tip.offsetWidth / 2, x))}px`; };
  const hush = () => { tip.hidden = true; };
  const box = h("div.chart" + (year ? ".year" : ""), { role: "group", "aria-label": t("js_total") },
    [2, 1, 0].map((n) => h("div.line", { style: `bottom:${n * 50}%` }, h("span.num", n ? span(step * n) : "0"))),
    h("div.cols", { onpointerleave: hush }, all.map((b) => h("button.slot", { type: "button", "aria-label": `${b.name}: ${b.s ? span(b.s) : 0}`, onpointerenter: (e) => say(e, b), onfocus: (e) => say(e, b), onblur: hush }, h("i", { style: `height:${b.s ? Math.max(1.5, (b.s / top) * 100) : 0}%` }), b.tick && h("small", b.tick)))), tip);
  return h("div", box, h("table.sr", h("tbody", all.filter((b) => b.s).map((b) => h("tr", h("th", b.name), h("td", span(b.s)))))));
}

// Copia jurnalului de pe site: un fișier JSON, adăugat la loc peste ce este acum.
const some = (v, n) => (typeof v === "string" ? v.slice(0, n) : "");
const sound = (n) => ({ fav: !!n?.fav, state: ["todo", "now", "done"].includes(n?.state) ? n.state : "", stars: Math.min(5, Math.max(0, Math.round(+n?.stars) || 0)), text: some(n?.text, 4000), at: Math.min(secs(), +n?.at || 0),
  cheats: (Array.isArray(n?.cheats) ? n.cheats : []).slice(0, 60).map((c) => ({ effect: some(c?.effect, 160), code: some(c?.code, 400) })),
  guides: (Array.isArray(n?.guides) ? n.guides : []).slice(0, 30).map((g) => ({ title: some(g?.title, 160), ...(/^https?:\/\//i.test(g?.url) ? { url: some(g.url, 600) } : { text: some(g?.text, 12000) }) })).filter((g) => g.url || g.text) });
function save() {
  const url = URL.createObjectURL(new Blob([JSON.stringify({ app: "Retroteca", kind: "jurnal", at: secs(), notes: D.notes, log: D.log })], { type: "application/json" }));
  h("a", { href: url, download: `Retroteca ${t("j_t")} ${new Date().toISOString().slice(0, 10)}.json` }).click();
  setTimeout(() => URL.revokeObjectURL(url), 30000);
}
async function bring(file) {
  const d = file.size < 2e7 ? await file.text().then(JSON.parse).catch(() => null) : null;
  if (d?.app !== "Retroteca" || d.kind !== "jurnal" || !d.notes || !Array.isArray(d.log)) return toast(t("js_in_bad"));
  const notes = Object.entries(d.notes).filter(([id]) => /^[\w-]{1,64}$/.test(id)).map(([id, n]) => [id, sound(n)]), log = d.log.filter((p) => Array.isArray(p) && /^[\w-]{1,64}$/.test(p[0]) && p[1] > 0 && p[2] > 0).map(([id, at, s]) => [id, Math.floor(at), Math.floor(s)]);
  if (user) {
    for (let i = 0; i < notes.length; i += 50) await send({ notes: Object.fromEntries(notes.slice(i, i + 50)) });
    for (let i = 0; i < log.length; i += 1500) await send({ log: log.slice(i, i + 1500) });
  } else {
    for (const [id, n] of notes) if (n.at > (D.notes[id]?.at ?? -1)) D.notes[id] = n;
    for (const p of log) { const was = D.log.find((x) => x[0] === p[0] && x[1] === p[1]); if (was) was[2] = Math.max(was[2], p[2]); else D.log.push(p); }
    D.log.sort((a, b) => b[1] - a[1]);
    tally(D);
    keep();
  }
  toast(t("js_in_ok"));
}
function copyBox(again) {
  const file = h("input", { type: "file", hidden: true, accept: ".json,application/json", onchange: async () => { const f = file.files[0]; file.value = ""; if (f) try { await bring(f); await again(); } catch (e) { fail(e); } } });
  return h("section.box", h("h2", t("js_copy")), h("p.soft", t("js_copy2")), h("div.row", h("button.btn", { type: "button", onclick: save }, t("js_out")), h("button.btn", { type: "button", onclick: () => file.click() }, t("js_in")), file));
}

let year = false;
/** `names(id)` = {name, section, machine, kind, id?} sau null; `go(titlu)` deschide titlul pe raftul lui; `again` redesenează pagina (pe site). */
export function page(main, { names, presets, go, guest, again }) {
  const title = (id) => names(id) ?? D.names[id], known = Object.keys(D.time).filter(title);
  const sum = (v) => v.reduce((a, b) => a + b, 0), week = sum(D.log.filter((p) => ago(p[1]) < 7).map((p) => p[2]));
  const mark = (m) => Object.keys(D.notes).filter((id) => title(id) && marked(id, m)).length;
  const stat = (k, v) => h("div.box.stat", h("span.soft", t(k)), h("b", v));
  const line = (id, side, under) => {
    const x = title(id), open = x.section && go;
    return h(open ? "button.past" : "div.past", open ? { type: "button", onclick: () => go({ id, ...x }) } : {}, x.section ? h("img", { src: coverUrl(id), alt: "", loading: "lazy", onerror: (e) => { e.target.style.visibility = "hidden"; } }) : h("span"), h("span.grow", h("b", x.name), under), h("span.num.soft", side));
  };
  const most = known.sort((a, b) => D.time[b][0] - D.time[a][0]).slice(0, 8), max = D.time[most[0]]?.[0];
  const graph = h("div", chart(year));
  const days = [];
  for (const p of D.log.filter((p) => title(p[0])).slice(0, 40)) { const d = day(p[1]); if (days.at(-1)?.[0] !== d) days.push([d, []]); days.at(-1)[1].push(p); }
  const clockAt = (at) => new Date(at * 1000).toLocaleTimeString(LANG(), { hour: "2-digit", minute: "2-digit" });
  main.replaceChildren(h("div.page.diary", h("h1", t("j_t")), guest,
    h("div.stats", stat("js_total", span(sum(known.map((id) => D.time[id][0])))), stat("js_week", span(week)), stat("js_games", num(known.length)), stat("j_dones", num(mark("done"))), stat("j_fav", num(mark("fav")))),
    !known.length ? h("div.box", h("p", t("js_empty"))) : [
      h("section.box", h("div.row", h("h2.grow", t("js_total")), seg(t("js_total"), [[false, t("js_30")], [true, t("js_12")]], year, (v) => { year = v; graph.replaceChildren(chart(v)); })), graph),
      h("div.grid2",
        h("section.box", h("h2", t("sort_time")), h("div", most.map((id) => line(id, span(D.time[id][0]), h("span.meter", h("i", { style: `width:${(D.time[id][0] / max) * 100}%` })))))),
        h("section.box", h("h2", t("js_last")), days.map(([d, list]) => h("div", h("h3.soft", d), list.map((p) => line(p[0], span(p[2]), h("span.mute.num", clockAt(p[1]))))))))], again && copyBox(again)));
}
