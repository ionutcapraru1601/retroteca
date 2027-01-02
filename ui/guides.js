// Codurile și ghidurile puse de jucător la un titlu: adrese, documente de pe calculatorul lui sau texte scrise de el.
// Stau în jurnal, lângă însemnări, și îl urmează la fel: pe disc, la cont sau în browser.
import { desktop, invoke, openUrl, pick } from "./api.js";
import { h, t, toast, fail, dialog } from "./util.js";
import { seg } from "./shelf.js";
import * as diary from "./diary.js";

const CHEATS = 60, GUIDES = 30;
const DOCS = ["pdf", "txt", "htm", "html", "md", "doc", "docx", "rtf", "odt", "epub", "png", "jpg", "jpeg", "gif", "webp"];
const small = (text, onclick, a = {}) => h("button.btn.plain.small", { type: "button", ...a, onclick }, text);
const tail = (p) => p.split(/[\\/]/).filter(Boolean).pop();
const site = (u) => { try { return new URL(u).hostname.replace(/^www\./, ""); } catch { return u; } };
const name = (g) => g.title || (g.url ? site(g.url) : g.file ? tail(g.file) : g.text.split("\n")[0].slice(0, 60));

const copy = (s) => navigator.clipboard.writeText(s).then(() => toast(t("gd_copied"))).catch(fail);
/** Scoate un rând; mesajul dă voie să fie pus la loc. */
function drop(id, kind, i) {
  const was = diary.of(id)[kind] ?? [];
  diary.note(id, { [kind]: was.filter((_, n) => n !== i) });
  toast(t("gd_gone"), { label: t("gd_undo"), run: () => diary.note(id, { [kind]: was }) });
}
/** Scrie rândul `i`; fără el, adaugă unul nou. */
function put(id, kind, i, v) {
  const all = [...(diary.of(id)[kind] ?? [])];
  if (i == null) all.push(v); else all[i] = v;
  return diary.note(id, { [kind]: all });
}

const form = (title, build) => dialog(title, (close) => {
  const { body, get } = build();
  return h("form", { onsubmit: (e) => { e.preventDefault(); const v = get(); if (v) close(v); } }, body,
    h("div.acts", h("button.btn", { type: "button", onclick: () => close() }, t("cancel")), h("button.btn.main", { type: "submit" }, t("save"))));
});

async function editCheat(id, i) {
  const old = i == null ? {} : diary.of(id).cheats[i];
  const v = await form(t(i == null ? "gd_cheat_add" : "gd_edit"), () => {
    const effect = h("input.field", { maxlength: 160, value: old.effect ?? "", placeholder: t("gd_effect_ph"), autofocus: true }), code = h("textarea.field.mono", { rows: 2, maxlength: 400, value: old.code ?? "", placeholder: "POKE 35136,0", spellcheck: "false" });
    return { body: [h("label.f", t("gd_effect"), effect), h("label.f", t("gd_code"), code)], get: () => { const v = { effect: effect.value.trim(), code: code.value.trim() }; if (!v.effect && !v.code) { code.focus(); return null; } return v; } };
  });
  if (v) put(id, "cheats", i, v);
}

async function editGuide(id, i) {
  const old = i == null ? {} : diary.of(id).guides[i];
  const v = await form(t(i == null ? "gd_add" : "gd_edit"), () => {
    let kind = old.text ? "text" : old.file ? "file" : "url", file = old.file ?? "";
    const title = h("input.field", { maxlength: 160, value: old.title ?? "" }), url = h("input.field", { type: "url", maxlength: 600, value: old.url ?? "", placeholder: "https://" }), text = h("textarea.field", { rows: 9, maxlength: 12000, value: old.text ?? "" });
    const path = h("span.path.grow", file || t("chosen_none")), part = h("div.col");
    const draw = () => part.replaceChildren(...{
      url: () => [h("label.f", t("gd_url"), url)],
      file: () => [h("div.row", path, h("button.btn", { type: "button", onclick: async () => { const p = await pick("file", t("gd_file"), DOCS).catch(fail); if (p) { file = p; path.textContent = p; } } }, t("choose"))), h("p.mute", t("gd_file2"))],
      text: () => [h("label.f", t("gd_text"), text)],
    }[kind]());
    draw();
    const get = () => {
      const out = { title: title.value.trim() }, link = url.value.trim();
      if (kind === "url") { out.url = /^https?:\/\//i.test(link) ? link : link && !/^[a-z]+:/i.test(link) ? "https://" + link : ""; if (!out.url) { url.focus(); return null; } } else if (kind === "file") { out.file = file; if (!file) return null; } else { out.text = text.value.trimEnd(); if (!out.text) { text.focus(); return null; } }
      return out;
    };
    // O adresă scrisă fără „https://” este completată la salvare, deci browserul nu o refuză.
    url.type = "text";
    return { body: [seg(t("gd_kind"), [["url", t("gd_url")], ...(desktop ? [["file", t("gd_file")]] : []), ["text", t("gd_text")]], kind, (v) => { kind = v; draw(); }), part, h("label.f", t("gd_title"), title)], get };
  });
  if (v) put(id, "guides", i, v);
}

const open = (id, g) => (g.text ? dialog(name(g), (close) => [h("div.about.read", { tabindex: 0 }, g.text), h("div.acts", h("button.btn", { type: "button", onclick: () => copy(g.text) }, t("gd_copy")), h("button.btn.main", { type: "button", onclick: () => close() }, t("close")))]) : (g.file ? invoke("open_doc", { id, file: g.file }) : Promise.resolve(/^https?:\/\//i.test(g.url) && openUrl(g.url))).catch(fail));

/** Secțiunea din fișa titlului. */
export function own(x) {
  const id = x.id, box = h("section.own");
  return diary.live(box, id, () => {
    const { cheats = [], guides = [] } = diary.of(id);
    box.replaceChildren(h("h3", t("gd_t")), !cheats.length && !guides.length ? h("p.mute", t("gd_none")) : "",
      guides.length ? h("div", guides.map((g, i) => h("div.cheat", h("button.btn.plain.to", { type: "button", onclick: () => open(id, g) }, name(g)), h("span.mute", t(g.url ? "gd_url" : g.file ? "gd_file" : "gd_text") + (g.url && g.title ? ` · ${site(g.url)}` : "")), h("span.row", small(t("gd_edit"), () => editGuide(id, i)), small(t("gd_drop"), () => drop(id, "guides", i)))))) : "",
      cheats.length ? h("div", cheats.map((c, i) => h("div.cheat", c.effect && h("span", c.effect), c.code && h("code", c.code), h("span.row", c.code && small(t("gd_copy"), () => copy(c.code)), small(t("gd_edit"), () => editCheat(id, i)), small(t("gd_drop"), () => drop(id, "cheats", i)))))) : "",
      h("div.row", cheats.length < CHEATS && h("button.btn", { type: "button", onclick: () => editCheat(id) }, t("gd_cheat_add")), guides.length < GUIDES && h("button.btn", { type: "button", onclick: () => editGuide(id) }, t("gd_add"))));
  });
}
