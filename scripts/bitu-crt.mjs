// Caseta lui Bitu pentru C64, mutată de pe dischetă pe cartuș (Magic Desk), ca să meargă și fără ROM-ul unității 1541.
//   node scripts/bitu-crt.mjs catalog/files/CasetaLuiBitu-C64-RO.d64 catalog/files/CasetaLuiBitu-C64-RO.crt "CASETA LUI BITU"
// Banca 0 pornește jocul, băncile 1-6 țin programul, băncile 7-9 nivelurile, câte 1 KB fiecare.
import { readFileSync, writeFileSync } from "node:fs";
import { assemble } from "./asm6502.mjs";

const BANK = 8192, BANKS = 16, LEVELS = 20, FIRST_LEVEL_BANK = 7, BIGGEST = 553;
const [, , from, to, title] = process.argv;
const disk = readFileSync(from);

const sector = (t, s) => {
  let n = s;
  for (let i = 1; i < t; i++) n += i < 18 ? 21 : i < 25 ? 19 : i < 31 ? 18 : 17;
  return disk.subarray(n * 256, n * 256 + 256);
};
const chain = (t, s) => {
  const out = [];
  while (t) { const b = sector(t, s); out.push(b.subarray(2, b[0] ? 256 : b[1] + 1)); [t, s] = b; }
  return Buffer.concat(out);
};
const files = new Map();
for (let t = 18, s = 1; t;) {
  const b = sector(t, s);
  for (let i = 0; i < 256; i += 32) if (b[i + 2] === 0x82) files.set(b.subarray(i + 5, i + 21).toString("latin1").replace(/\xa0+$/, ""), chain(b[i + 3], b[i + 4]));
  [t, s] = b;
}

const [main] = [...files.values()];
if (main.readUInt16LE(0) !== 0x0801) throw new Error("programul nu începe la $0801");
const prog = Buffer.from(main.subarray(2)), at = (a) => a - 0x0801;

// Rutina care citea nivelul cu LOAD-ul din KERNAL se schimbă cu una care îl copiază din cartuș.
const KLOAD = 0x3912, END = 0x3995;
if (prog.subarray(at(KLOAD), at(KLOAD) + 11).toString("hex") !== "78a9008d1ad0a9ff8d19d0") throw new Error("rutina de încărcare nu este unde o știam");
const irq = prog.readUInt16LE(at(END) - 5);
if (prog[at(END) - 6] !== 0x20) throw new Error("rutina de încărcare are alt sfârșit");
const kload = assemble(`
        .org ${KLOAD}
        sei
        lda #0
        sta $d01a
        lda #$ff
        sta $d019
        lda #$37
        sta $01
        lda $38             ; nivelul, de la 0
        lsr
        lsr
        lsr
        clc
        adc #${FIRST_LEVEL_BANK}
        sta $de00
        lda $38
        and #7
        asl
        asl
        clc
        adc #$80
        tax
        stx p0+2
        inx
        stx p1+2
        inx
        stx p2+2
        ldx #0
p0:     lda $8000,x
        sta $f000,x
p1:     lda $8100,x
        sta $f100,x
        inx
        bne p0
p2:     lda $8200,x
        sta $f200,x
        inx
        cpx #${BIGGEST - 512}
        bne p2
        lda #$80            ; cartușul se ascunde la loc
        sta $de00
        lda #$35
        sta $01
        jsr ${irq}
        clc
        cli
        rts
`).prg.subarray(2);
if (kload.length > END - KLOAD) throw new Error("rutina nouă nu încape");
prog.set(kload, at(KLOAD));

const mover = assemble(`
        .org $c800
        lda bank
next:   sta $de00
        lda #$80
        sta src+2
        ldy #32
        ldx #0
src:    lda $8000,x
dst:    sta $0801,x
        inx
        bne src
        inc src+2
        inc dst+2
        dec left
        beq done
        dey
        bne src
        inc bank
        lda bank
        jmp next
done:   lda #$80
        sta $de00
        jmp $080d
left:   .byte ${Math.ceil(prog.length / 256)}
bank:   .byte 1
`).prg.subarray(2);

const rom = Buffer.alloc(BANK * BANKS, 0xff);
const boot = assemble(`
        .org $8000
        .word boot, boot
        .byte $c3, $c2, $cd, $38, $30
boot:   sei
        cld
        ldx #$ff
        txs
        lda #$2f
        sta $00
        lda #$37
        sta $01
        jsr $ff84           ; IOINIT
        jsr $ff87           ; RAMTAS
        jsr $ff8a           ; RESTOR
        jsr $ff81           ; CINT
        sei
        ldx #0
copy:   lda $8100,x
        sta $c800,x
        inx
        bne copy
        jmp $c800
`).prg.subarray(2);
rom.set(boot);
rom.set(mover, 0x100);
if (prog.length > (FIRST_LEVEL_BANK - 1) * BANK) throw new Error("programul nu încape");
rom.set(prog, BANK);
for (let i = 0; i < LEVELS; i++) {
  const f = files.get(`L${String(i + 1).padStart(2, "0")}`);
  if (f?.readUInt16LE(0) !== 0xf000 || f.length - 2 > BIGGEST) throw new Error(`nivelul ${i + 1} lipsește sau este prea mare`);
  rom.set(f.subarray(2), FIRST_LEVEL_BANK * BANK + i * 1024);
}

const head = Buffer.alloc(64);
head.write("C64 CARTRIDGE   ");
head.writeUInt32BE(64, 16);
head.writeUInt16BE(0x0100, 20);
head.writeUInt16BE(19, 22); // Magic Desk
head[24] = 0; // EXROM
head[25] = 1; // GAME
head.write(title.slice(0, 31), 32);
const chips = Array.from({ length: BANKS }, (_, i) => {
  const c = Buffer.alloc(16);
  c.write("CHIP");
  c.writeUInt32BE(BANK + 16, 4);
  c.writeUInt16BE(i, 10);
  c.writeUInt16BE(0x8000, 12);
  c.writeUInt16BE(BANK, 14);
  return Buffer.concat([c, rom.subarray(i * BANK, (i + 1) * BANK)]);
});
writeFileSync(to, Buffer.concat([head, ...chips]));
console.log(`${to}: ${files.size} fișiere, rutina nouă are ${kload.length} octeți din ${END - KLOAD}`);
