// BBS-ul singur pe pagină, pentru chenarul de pe retrolab.ro: se conectează la deschidere. Limba vine din ?lang=.
import { h, t, setLang, LANGS } from "./util.js";
import { dial } from "./line.js";

const main = document.getElementById("main"), asked = new URLSearchParams(location.search).get("lang");
const again = () => { main.replaceChildren(h("h1", "BBS Retrolab"), h("button.btn.main", { type: "button", onclick: () => call() }, t("w_connect"))); main.querySelector("button").focus({ preventScroll: true }); };
const call = () => { main.replaceChildren(); dial(null, again).catch(again); };
await setLang(LANGS[asked] ? asked : "ro");
call();
// Pagina din jur dă chenarului tastatura; de aici ajunge la terminal.
addEventListener("focus", () => document.querySelector("#line textarea")?.focus({ preventScroll: true }));
