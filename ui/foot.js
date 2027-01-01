// Subsolul: cine a făcut aplicația și, pe site, câți au trecut pe aici.
import { openUrl, desktop } from "./api.js";
import { h, t, num, fail } from "./util.js";

const HOME = "https://programart.ro/";

/** visits = {total, today} numai pe site. */
export function foot(visits) {
  const n = visits && String(visits.total).padStart(6, "0");
  document.getElementById("foot").replaceChildren(
    h("a", { href: HOME, target: "_blank", rel: "noopener", title: "programart.ro", onclick: (e) => { if (desktop) { e.preventDefault(); openUrl(HOME).catch(fail); } } },
      h("span.sigla", { role: "img", "aria-label": "programART Entertainment" }), h("span", `© ${new Date().getFullYear()} programART Entertainment`)),
    h("span", t("made_by", { n: "Ionuț Căpraru" })),
    visits ? h("span.visits", { title: t("visits_today", { n: num(visits.today) }) }, t("visits"), h("span.odo", { role: "img", "aria-label": num(visits.total) }, [...n].map((c) => h("i", c)))) : "");
}
