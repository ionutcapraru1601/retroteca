// Ecranul BBS-ului: terminalul și legătura cu serverul. Îl folosesc site-ul (web.js) și pagina care intră în alte site-uri (bbs.js).
import { h, t, lang } from "./util.js";
import { icon } from "./icons.js";
import { modem } from "./modem.js";
import { coarse } from "./touch.js";

const btn = (text, onclick) => h("button.btn", { type: "button", onclick }, text);

/** Sună la BBS și arată ecranul lui după `ready`. Întoarce funcția care închide legătura; `left` se cheamă o dată, la sfârșit. `full` = fereastra lui, care trece pe tot ecranul la prima apăsare. */
export async function dial(ready, left, full = false) {
  let close, ws, term;
  // Pe telefon, butoanele din bară sunt pictograme, ca să încapă pe un rând.
  const tool = (name, text, f) => { const b = btn(coarse.matches ? "" : text, f); if (coarse.matches) { b.setAttribute("aria-label", text); b.append(icon(name)); } return b; };
  const box = h("div.bbs"), done = tool("close", t("w_disconnect"), () => close?.());
  const line = h("div", { id: "line" }, h("div.ctl", h("b", "BBS Retrolab"), box.requestFullscreen && tool("full", t("p_full"), () => { (document.fullscreenElement ? document.exitFullscreen() : line.requestFullscreen()).catch(() => {}); term?.focus(); }), done), box);
  if (!document.querySelector("link[href='vendor/xterm/xterm.css']")) document.head.append(h("link", { rel: "stylesheet", href: "vendor/xterm/xterm.css" }));
  const { Terminal } = await import("./vendor/xterm/xterm.mjs");
  const font = '"JetBrains Mono", "Retroteca Blocks", Consolas, "DejaVu Sans Mono", monospace';
  await document.fonts.load(`17px ${font}`, "Aăîșț█─→").catch(() => {});
  await ready;
  document.body.append(line);
  // Ecranul BBS are mereu 24 de rânduri; literele cresc cât încape fereastra.
  const cols = box.clientWidth < 560 ? 40 : 80;
  const probe = h("span", { style: `position:absolute;visibility:hidden;white-space:pre;font:100px/normal ${font}` }, "MMMMMMMMMM");
  box.append(probe);
  const cell = [probe.offsetWidth / 1000, probe.offsetHeight / 100];
  probe.remove();
  // O celulă are mereu un număr întreg de pixeli, altfel desenele ar avea dungi.
  const fitted = () => {
    const dpr = devicePixelRatio || 1, f = Math.min((box.clientWidth - 16) / (cols * cell[0]), (box.clientHeight - 12) / (24 * cell[1]), 44);
    return Math.max(4, Math.floor(f * cell[0] * dpr)) / dpr / cell[0];
  };
  term = new Terminal({ cols, rows: 24, scrollback: 0, fontFamily: font, fontSize: fitted(), cursorBlink: true, theme: { background: "#000000", foreground: "#D0D0D0" }, screenReaderMode: true });
  // BBS-ul poate cere deschiderea unui articol de pe site, după ce vizitatorul apasă tasta O.
  term.parser.registerOscHandler(777, (u) => { if (/^https?:\/\//.test(u)) window.open(u, "_blank", "noopener"); return true; });
  // Pozele vin întregi și stau peste caracterele desenate în locul lor; lista goală le scoate pe toate.
  const shots = h("div.shots", { "aria-hidden": "true" });
  term.parser.registerOscHandler(778, (list) => {
    shots.replaceChildren(...list.split(";").filter(Boolean).map((s) => {
      const [x, y, w, tall, data] = s.split(",");
      return h("img", { alt: "", src: `data:image/png;base64,${data}`, style: `left:${x / cols * 100}%;top:${y / 24 * 100}%;width:${w / cols * 100}%;height:${tall / 24 * 100}%` });
    }));
    return true;
  });
  term.open(box);
  term.element.querySelector(".xterm-screen").append(shots);
  const size = new ResizeObserver(() => { const f = fitted(); if (f !== term.options.fontSize) term.options.fontSize = f; });
  size.observe(box);
  const call = modem(term, cols, full);
  line.querySelector("b").after(call.control);
  // Browserul dă ecranul complet numai după o apăsare.
  const grow = () => { if (full && !document.fullscreenElement) line.requestFullscreen().catch(() => {}); full = false; };
  line.addEventListener("keydown", grow, true);
  box.addEventListener("pointerup", grow);
  const connect = () => {
    ws = new WebSocket(new URL(`bbs?lang=${lang}&cols=${cols}`, document.baseURI).href.replace(/^http/, "ws"));
    ws.binaryType = "arraybuffer";
    ws.onopen = () => term.reset();
    ws.onmessage = (e) => term.write(new Uint8Array(e.data));
    // Ultimul ecran, cel de rămas bun, se mai vede o clipă.
    ws.onclose = () => setTimeout(close, 2200);
  };
  const send = (d) => (ws ? ws.readyState === 1 && ws.send(d) : call.key());
  term.onData(send);
  // Telefonul: tastele care lipsesc din tastatura lui stau sub terminal, iar ecranul încape deasupra ei.
  const eye = coarse.matches && window.visualViewport;
  const see = () => { line.style.top = `${eye.offsetTop}px`; line.style.height = `${eye.height}px`; line.style.bottom = "auto"; };
  if (coarse.matches) {
    const key = (text, code, cls = "", label = text) => h("button" + cls, { type: "button", tabindex: -1, "aria-label": label, onpointerdown: (e) => e.preventDefault(), onclick: () => (code ? send(code) : document.activeElement === term.textarea ? term.blur() : term.focus()) }, text);
    const kb = key("", "", ".kb", t("p_mode_key"));
    kb.append(icon("keyboard"));
    line.append(h("div.bkeys", key("ESC", "\x1b"), key("◀", "\x1b[D", "", "←"), key("▲", "\x1b[A", "", "↑"), key("▼", "\x1b[B", "", "↓"), key("▶", "\x1b[C", "", "→"), key("SPACE", " "), key("ENTER", "\r", ".go"), kb));
  }
  if (eye) { eye.addEventListener("resize", see); eye.addEventListener("scroll", see); see(); }
  box.addEventListener("pointerup", () => { if (!ws) call.key(); });
  // Cu cititorul de ecran pornit, terminalul lasă pe dinafară textul dictat sau pus din panoul de semne.
  let typed = false;
  term.textarea.addEventListener("keydown", () => { typed = true; }, true);
  term.textarea.addEventListener("keyup", () => { typed = false; }, true);
  term.textarea.addEventListener("input", (e) => { if (!typed && e.inputType === "insertText" && e.data && !e.isComposing) send(e.data); });
  let over = false;
  close = () => { if (over) return; over = true; eye?.removeEventListener("resize", see); eye?.removeEventListener("scroll", see); call.stop(); ws?.close(); size.disconnect(); term.dispose(); if (document.fullscreenElement) document.exitFullscreen().catch(() => {}); line.remove(); left(); };
  call.done.then(() => over || connect());
  term.focus();
  return close;
}
