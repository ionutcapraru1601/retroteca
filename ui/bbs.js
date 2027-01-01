// BBS-ul singur pe pagină: în chenarul de pe retrolab.ro sau, cu ?fereastra, în fereastra lui. Sună la deschidere. Limba vine din ?lang=.
import { h, t, setLang, LANGS } from "./util.js";
import { dial } from "./line.js";

const main = document.getElementById("main"), q = new URLSearchParams(location.search), asked = q.get("lang"), own = q.has("fereastra") && window.top === window;
const again = () => { main.replaceChildren(h("h1", "BBS Retrolab"), h("button.btn.main", { type: "button", onclick: () => call() }, t("w_connect")), own && h("button.btn", { type: "button", onclick: () => window.close() }, t("m_close"))); main.querySelector("button").focus({ preventScroll: true }); };
const call = () => { main.replaceChildren(); dial(null, again, own).catch(again); };
await setLang(LANGS[asked] ? asked : "ro");
call();
// Pagina din jur dă chenarului tastatura; de aici ajunge la terminal.
addEventListener("focus", () => document.querySelector("#line textarea")?.focus({ preventScroll: true }));
