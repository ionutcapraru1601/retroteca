// Un Commander X16 curat pentru fiecare joc: pagina aceasta trăiește cât jocul.
// Fișierele vin de la player.js, apoi pornește emulatorul oficial (vendor/x16).
"use strict";
const canvas = document.getElementById("canvas"), tell = (m) => parent.postMessage({ x16: m }, location.origin);

/** Aceeași împachetare ca `media::x16_pack`. */
function unpack(buf) {
  const v = new DataView(buf), out = [];
  for (let at = 0; at < buf.byteLength; ) {
    const n = v.getUint16(at, true), name = new TextDecoder().decode(new Uint8Array(buf, at + 2, n)), len = v.getUint32(at + 2 + n, true);
    out.push([name, new Uint8Array(buf, at + 6 + n, len)]);
    at += 6 + n + len;
  }
  return out;
}

globalThis.wake = () => { for (const a of [globalThis.Module?.SDL2?.audioContext, globalThis.SDL2?.audioContext]) if (a?.state === "suspended") a.resume(); };
addEventListener("pointerdown", () => { canvas.focus(); globalThis.wake(); });
addEventListener("keydown", globalThis.wake, true);

addEventListener("message", (e) => {
  if (e.origin !== location.origin || !e.data?.files || globalThis.Module) return;
  const files = unpack(e.data.files), [first] = files[0];
  globalThis.Module = {
    canvas,
    arguments: ["-rtc", /\.crt$/i.test(first) ? "-cart" : "-prg", first, ...(/\.crt$/i.test(first) ? [] : ["-run"])],
    locateFile: (f) => "vendor/x16/" + f,
    preRun: [() => {
      const { ENV, FS } = globalThis;
      if (ENV) ENV.SDL_EMSCRIPTEN_KEYBOARD_ELEMENT = "#canvas";
      for (const [name, data] of files) {
        const dir = name.includes("/") && name.slice(0, name.lastIndexOf("/"));
        if (dir) FS.mkdirTree("/" + dir);
        FS.writeFile("/" + name, data);
      }
    }],
    postRun: [() => {
      canvas.focus();
      try { Module.ccall("j2c_start_audio", "void", ["bool"], [true]); } catch (x) { console.warn(x); }
      tell("ready");
    }],
    print: () => {},
    printErr: (...a) => console.warn(...a),
    onExit: () => tell("exit"),
    onAbort: (x) => tell("abort: " + x),
  };
  const s = document.createElement("script");
  s.src = "vendor/x16/x16emu.js";
  s.onerror = () => tell("abort: x16emu.js");
  document.body.append(s);
});
tell("open");
