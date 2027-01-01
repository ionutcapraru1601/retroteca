// Ce schimbă Retroteca în JSSpeccy (GPL 3) înainte de compilare: salvarea și reluarea stării mașinii,
// citirea memoriei, pentru recorduri, și un indicator citit greșit din fotografiile .szx.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const CORE = [
  ["let borderColour:u8 = 0;", `let borderColour:u8 = 0;
let pagingFlags:u8 = 0;
export const AY_REGISTERS:usize = (&ayRegisters);
export function getBorderColour():u8 { return borderColour; }
export function getPagingFlags():u8 { return pagingFlags; }
export function getSelectedAYRegister():u8 { return selectedAYRegister; }
export function getOpcodePrefix():u8 { return opcodePrefix; }
export function setOpcodePrefix(val:u8):void { opcodePrefix = val; }`],
  ["pagingLocked = bool(val & 0x20);", "pagingLocked = bool(val & 0x20);\n            pagingFlags = val;"],
  ["    screenPageIndex = 5;\n    t = 0;", "    screenPageIndex = 5;\n    pagingFlags = 0;\n    t = 0;"],
];

const WORKER = [
  ["const trapTapeLoad = () => {", `// Starea întreagă, între două cadre. Cât se aude banda nu se poate salva: semnalul nu are stare.
const REGS = ['AF', 'BC', 'DE', 'HL', 'AF_', 'BC_', 'DE_', 'HL_', 'IX', 'IY', 'SP', 'IR'];
const saveState = (model) => {
    if (tapeIsPlaying) return null;
    const registers = { PC: core.getPC(), iff1: core.getIFF1(), iff2: core.getIFF2(), im: core.getIM() };
    REGS.forEach((r, i) => { registers[r] = registerPairs[i]; });
    const memoryPages = {};
    for (const p of model == 48 ? [0, 2, 5] : [0, 1, 2, 3, 4, 5, 6, 7]) {
        memoryPages[p] = memoryData.slice(core.MACHINE_MEMORY + p * 0x4000, core.MACHINE_MEMORY + (p + 1) * 0x4000);
    }
    return {
        model, registers, memoryPages, halted: !!core.getHalted(), tstates: core.getTStates(), prefix: core.getOpcodePrefix(),
        ulaState: { borderColour: core.getBorderColour(), pagingFlags: core.getPagingFlags() },
        ay: [core.getSelectedAYRegister(), ...memoryData.slice(core.AY_REGISTERS, core.AY_REGISTERS + 14)],
        tape: tape && { nextBlockIndex: tape.nextBlockIndex, loopToBlockIndex: tape.loopToBlockIndex, repeatCount: tape.repeatCount, callStack: tape.callStack },
    };
};
const loadState = (s) => {
    loadSnapshot(s);
    s.ay.slice(1).forEach((v, i) => { core.writePort(0xfffd, i); core.writePort(0xbffd, v); });
    core.writePort(0xfffd, s.ay[0]);
    core.setOpcodePrefix(s.prefix);
    // Scrierile de mai sus au mișcat ceasul.
    core.setTStates(s.tstates);
    if (tape && s.tape) for (const k in s.tape) if (s.tape[k] !== undefined) tape[k] = s.tape[k];
};

const trapTapeLoad = () => {`],
  ["        case 'openTAPFile':", `        case 'saveState':
            postMessage({ message: 'reply', id: e.data.id, value: saveState(e.data.model) });
            break;
        case 'loadState':
            loadState(e.data.state);
            postMessage({ message: 'reply', id: e.data.id });
            break;
        case 'peek':
            postMessage({ message: 'reply', id: e.data.id, value: Array.from({ length: e.data.length }, (_, i) => core.peek(e.data.addr + i & 0xffff)) });
            break;
        case 'openTAPFile':`],
];

const MAIN = [
  ["                                alert(err);\n                            }).then(() => {\n                                if (opts.autoStart) this.start();", `                                alert(err);
                            }).then(async () => {
                                if (opts.state) await this.loadState(opts.state);
                                if (opts.autoStart) this.start();`],
  ["                case 'playingTape':\n                    this.tapeIsPlaying = true;", "                case 'reply':\n                    this.fileOpenPromiseResolutions[e.data.id](e.data.value);\n                    delete this.fileOpenPromiseResolutions[e.data.id];\n                    break;\n                case 'playingTape':\n                    this.tapeIsPlaying = true;"],
  ["    openTAPFile(data) {", `    ask(message, args) {
        const id = this.nextFileOpenID++;
        this.worker.postMessage({ message, id, ...args });
        return new Promise((resolve) => { this.fileOpenPromiseResolutions[id] = resolve; });
    }
    saveState() {
        return this.ask('saveState', { model: this.machineType });
    }
    loadState(state) {
        this.machineType = state.model;
        return this.ask('loadState', { state });
    }
    peek(addr, length) {
        return this.ask('peek', { addr, length });
    }

    openTAPFile(data) {`],
  ["        exit: () => {exit();},", "        exit: () => {exit();},\n        saveState: () => emu.saveState(),\n        loadState: (state) => emu.loadState(state),\n        peek: (addr, length) => emu.peek(addr, length),"],
  ["        openUrl: opts.openUrl,", "        openUrl: opts.openUrl,\n        state: opts.state,"],
];

// În blocul Z80R, chFlags stă la 34. La 37 începe deja blocul următor, așa că procesorul părea oprit în HALT
// și sărea un octet la prima întrerupere: unele casete se stricau la încărcare.
const SNAPSHOT = [["file.getUint8(offset + 37) & 0x02", "file.getUint8(offset + 34) & 0x02"]];

export function patch(dir) {
  for (const [file, list] of [["runtime/snapshot.js", SNAPSHOT], ["generator/core.ts.in", CORE], ["runtime/worker.js", WORKER], ["runtime/jsspeccy.js", MAIN]]) {
    const f = join(dir, file);
    let s = readFileSync(f, "utf8").replaceAll("\r\n", "\n");
    for (const [was, now] of list) {
      if (s.split(was).length !== 2) throw new Error(`JSSpeccy s-a schimbat: ${file} nu mai are o dată „${was.slice(0, 60)}”`);
      s = s.replace(was, () => now);
    }
    writeFileSync(f, s);
  }
}
