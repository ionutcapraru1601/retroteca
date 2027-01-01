; STELE — joc pentru Commodore 64, în cod mașină 6502. Retroteca 2027, CC0 1.0.
; Nu cheamă nicio rutină din ROM: citește singur joystickul și tastele, își scrie singur ecranul
; și sunetul. Din ROM ia numai forma literelor.
;   node scripts/asm6502.mjs catalog/src/stele.asm catalog/files/stele.prg

; ---- memoria video ----
SCR   = $0400
COL   = $d800
FONT  = $3000           ; copia literelor, plus desenele noastre
SPR   = $3800           ; opt desene mobile: $e0..$e7
SKY0  = 106             ; prima linie a cerului colorat
SKY1  = 234             ; linia pământului

; ---- pagina zero ----
p     = $02
q     = $04
r     = $06
col   = $08
tmp   = $09
frames = $0a
seed  = $0b             ; doi octeți
demo  = $0d             ; 1 = pe ecranul de început ariciul joacă singur
two   = $0e             ; 1 = joacă doi
who   = $0f             ; cine a prins steaua
fire  = $10
star  = $11
last  = $12             ; locul stelei dinainte
timer = $13             ; cadre până la steaua următoare
gap   = $14             ; pauza dintre stele
spdl  = $15
spdh  = $16
level = $17
count = $18             ; stele prinse la nivelul acesta
missed = $19
fxt   = $1a             ; scânteia sau praful: timp, loc, desen
fxx   = $1b
fxy   = $1c
fxg   = $1d
msb   = $1e
note  = $1f             ; muzica
tempo = $20
sp    = $21             ; efectul sonor
st    = $22
sw    = $23
combo = $24
banner = $25            ; cât mai stă scris nivelul
oldf  = $26
prio  = $27
best  = $28
sx    = $30             ; patru stele
sy    = $34
sf    = $38
son   = $3c
sc    = $40
score = $44             ; patru cifre, apoi alte patru ale celui de-al doilea
hi    = $4c
nx    = $50             ; plasele, în pași de doi pixeli
dir   = $52
run   = $54             ; de câte cadre ține mersul

  .org $0801
  .word basend
  .word 2027
  .byte $9e,"2061",0
basend: .word 0

; ---- pornirea ----
start: sei
  cld
  ldx #$ff
  txs
  lda #$7f
  sta $dc0d
  sta $dd0d
  lda $dc0d
  lda $dd0d
  lda #0
  sta $d01a
  sta $d015
  sta $d020
  sta $d021
  ldx #$54
clrzp: sta $01,x
  dex
  bne clrzp
  lda #$33              ; literele se văd de procesor
  sta $01
  ldx #0
font: lda $d000,x
  sta FONT,x
  lda $d100,x
  sta FONT+$100,x
  inx
  bne font
  lda #$35              ; fără ROM, cu circuitele la vedere
  sta $01
  lda #<back
  sta $fffa
  sta $fffe
  lda #>back
  sta $fffb
  sta $ffff
  ldx #0
glyphs: lda tiles,x
  sta FONT+$308,x       ; codurile 97..104
  inx
  cpx #64
  bne glyphs
  ldx #0
spr: lda g_netl,x
  sta SPR,x
  lda g_netl+$100,x
  sta SPR+$100,x
  inx
  bne spr
  ldx #63
spr2: lda g_net,x
  sta SPR+$200,x
  dex
  bpl spr2
  ldx #0
  lda #$ff
  sta $dc02
  stx $dc03
  lda $dd00
  ora #3
  sta $dd00
  lda #$1b
  sta $d011
  lda #$08
  sta $d016
  lda #$1c
  sta $d018
  lda #0
  sta $d017
  sta $d01b
  sta $d025             ; ochii
  lda #15
  sta $d026             ; fața
  ldx #$18
  lda #0
sid: sta $d400,x
  dex
  bpl sid
  lda #$0c
  sta $d418
  lda #$0a
  sta $d405             ; vocea 1: melodia
  lda #$68
  sta $d406
  lda #$08
  sta $d40c             ; vocea 2: acompaniamentul
  lda #$00
  sta $d40d
  lda #$08
  sta $d40a
  lda #$09
  sta $d413             ; vocea 3: efectele
  lda #$a7
  sta seed
  lda $d012
  sta seed+1
  lda #1
  sta tempo

; ---- ecranul de început ----
title: lda #1
  sta demo
  lsr a
  sta two
  jsr scene
  lda #<t_keys
  ldy #>t_keys
  jsr print
  lda #<t_rule
  ldy #>t_rule
  jsr print
  lda #<t_white
  ldy #>t_white
  jsr print
  lda #<t_best
  ldy #>t_best
  jsr print
  lda #<t_two
  ldy #>t_two
  jsr print
  ldx #3
tbest: lda hi,x
  ora #$30
  sta SCR+480+21,x
  lda #7
  sta COL+480+21,x
  dex
  bpl tbest
  ldx #28               ; numele mare
name: lda n1,x
  sta SCR+120+5,x
  lda n2,x
  sta SCR+160+5,x
  lda n3,x
  sta SCR+200+5,x
  lda n4,x
  sta SCR+240+5,x
  lda n5,x
  sta SCR+280+5,x
  dex
  bpl name
  jsr reset
tloop: jsr frame
  jsr shine
  lda #<t_fire          ; „apasă foc” clipește
  ldy #>t_fire
  jsr print
  lda frames
  and #$20
  beq tshow
  ldx #29
  lda #32
tdark: sta SCR+680+5,x
  dex
  bpl tdark
tshow: jsr input
  jsr step
  jsr newfire
  beq tloop

; ---- jocul ----
  lda $dc01             ; focul din portul 1 cheamă și al doilea jucător
  and #$10
  bne single
  inc two
single: lda #0
  sta demo
  jsr scene
  jsr reset
  lda #<t_hud
  ldy #>t_hud
  jsr print
  lda two
  beq hudok
  lda #<t_hud2
  ldy #>t_hud2
  jsr print
hudok:
  jsr hud
  lda #s_level-sfxtab
  jsr sfx
  jsr showlevel
loop: jsr frame
  jsr input
  jsr step
  lda banner
  beq nobann
  dec banner
  bne nobann
  ldx #9
  lda #32
unbann: sta SCR+320+15,x
  dex
  bpl unbann
nobann: lda missed
  cmp #3
  bne loop

; ---- gata ----
  ldx #0
  lda two
  beq cmphi
cmp2: lda score,x       ; cine a prins mai multe
  cmp score+4,x
  bcc second
  bne first
  inx
  cpx #4
  bne cmp2
  lda #<t_tie
  ldy #>t_tie
  jmp over
first: lda #<t_win1
  ldy #>t_win1
  jmp over
second: lda #<t_win2
  ldy #>t_win2
  jmp over
cmphi: lda score,x
  cmp hi,x
  bcc nohi
  bne newhi
  inx
  cpx #4
  bne cmphi
nohi: lda #<t_over
  ldy #>t_over
  jmp over
newhi: ldx #3
sethi: lda score,x
  sta hi,x
  dex
  bpl sethi
  jsr hud
  lda #<t_newhi
  ldy #>t_newhi
over: jsr print
  lda #s_over-sfxtab
  jsr sfx
  ldx #3
  lda #0
offst: sta son,x
  dex
  bpl offst
  lda #60
  sta banner
wait: jsr frame
  jsr sprites
  jsr newfire
  ldx banner
  beq canend
  dec banner
  bpl wait
canend: cmp #0
  beq wait
  jmp title

back: rti

; ---- un cadru: cerul, apoi muzica și sclipirile ----
frame: ldx #SKY0-1
fwait: cpx $d012
  bne fwait
skyl: ldy sky-SKY0+1,x
skyw: cpx $d012         ; culoarea se schimbă în margine, înainte să se vadă
  bcs skyw
  sty $d021
  inx
  cpx #SKY1-1
  bne skyl
  ldx #241
fgrass: cpx $d012
  bcs fgrass
  lda #0
  sta $d021
  inc frames
  jsr music
  jsr effect
  jsr random            ; o stea de pe cer își schimbă lumina
  and #31
  tax
  lda dots_lo,x
  sta p
  lda dots_hi,x
  sta p+1
  ldy #0
  lda (p),y
  cmp #100              ; nu și unde este scris ceva
  bne fend
  lda p+1
  clc
  adc #$d4
  sta p+1
  lda seed+1
  and #3
  tax
  lda glow,x
  sta (p),y
fend: rts

; ---- comenzile: dir = $ff stânga, 0, 1 dreapta; fire = 1 ----
input: lda #$ff
  sta $dc00
  ldx #0
  stx fire
  lda $dc01
  sta tmp
  and #4                ; al doilea jucător, din portul 1
  bne p2left
  dex
p2left: lda tmp
  and #8
  bne p2right
  inx
p2right: stx dir+1
  ldx #0
  lda $dc00
  and tmp
  and #$10
  bne nofire
  inc fire
nofire: lda $dc00
  ldy two
  bne own
  and tmp               ; de unul singur merge oricare dintre joystickuri
own: sta tmp
  ldy demo
  bne auto
  lda tmp
  and #4
  bne noleft
  dex
noleft: lda tmp
  and #8
  bne noright
  inx
noright: lda $dc01      ; cu joystickul 1 apăsat, tastele nu se pot citi
  cmp #$ff
  bne keyend
  lda #$fd              ; A
  sta $dc00
  lda $dc01
  and #4
  bne nokeya
  dex
nokeya: lda #$fb        ; D
  sta $dc00
  lda $dc01
  and #4
  bne keyend
  inx
keyend: stx dir
space: lda #$7f         ; spațiu
  sta $dc00
  lda $dc01
  and #$10
  bne nospace
  lda #1
  sta fire
nospace: lda #$ff
  sta $dc00
  rts
auto: lda #0            ; ariciul caută steaua cea mai de jos
  sta tmp
  ldy #$ff
  ldx #3
aulook: lda son,x
  beq aunext
  lda sy,x
  cmp tmp
  bcc aunext
  sta tmp
  txa
  tay
aunext: dex
  bpl aulook
  ldx #0
  cpy #$ff
  beq keyend
  lda sx,y
  sec
  sbc #6
  cmp nx
  bcc auleft
  sbc nx
  cmp #4                ; destul de aproape
  bcc keyend
  inx
  bne keyend
auleft: sbc nx
  cmp #$fc
  bcs keyend
  dex
  bne keyend

; întoarce 1 numai la apăsarea nouă a butonului
newfire: lda demo
  bne nfread
  jsr input
nfread: lda fire
  ldx oldf
  sta oldf
  cpx #0
  beq nfend
  lda #0
nfend: cmp #0
  rts

; ---- mersul jocului ----
step: ldx two
walks: lda dir,x
  beq still
  inc run,x
  ldy #1                ; pornește încet, apoi aleargă
  lda run,x
  cmp #4
  bcc walk
  ldy #2
  lda #4
  sta run,x
walk: lda dir,x
  bmi left
right: lda nx,x
  cmp #148
  bcs moved
  inc nx,x
  dey
  bne right
  beq moved
left: lda nx,x
  cmp #13
  bcc moved
  dec nx,x
  dey
  bne left
  beq moved
still: lda #0
  sta run,x
moved: dex
  bpl walks
  dec timer
  bne fall
  lda gap
  sta timer
  jsr spawn
fall: ldx #3
fl: lda son,x
  beq flnext
  clc
  lda sf,x
  adc spdl
  sta sf,x
  lda sy,x
  adc spdh
  sta sy,x
  cmp #190
  bcc flnext
  cmp #207
  bcs low
  lda frames            ; steaua disputată merge când la unul, când la celălalt
  and two
  tay
  jsr near
  bcc got
  lda two
  beq flnext
  tya
  eor #1
  tay
  jsr near
  bcs flnext
got: sty who
  jsr caught
  jmp flnext
low: cmp #217
  bcc flnext
  jsr lost
flnext: dex
  bpl fl
  ldx fxt
  beq sprites
  dec fxt

; steaua X este în plasa lui Y? C = 0 dacă da
near: lda sx,x
  sec
  sbc nx,y
  clc
  adc #7                ; de la -7 până la 19
  cmp #27
  rts

; ---- desenele mobile ----
sprites: lda #0
  sta msb
  sta prio
  lda two
  beq alone
  lda #3                ; în doi, plasa fiecăruia este un singur desen, lățit
  sta $d01d
  lda #$0c
  sta $d01c
  ldx #1
pair: lda nx,x
  ldy #201
  jsr place
  lda #$e8
  sta SCR+$3f8,x
  lda cnet,x
  sta $d027,x
  stx star
  jsr feet
  sta SCR+$3fa,x
  lda chog,x
  sta $d029,x
  clc
  lda nx,x
  adc #6
  inx
  inx
  ldy #217
  jsr place
  ldx star
  dex
  bpl pair
  lda #$0f
  bne stars
alone: sta $d01d
  lda #$04              ; ariciul are mai multe culori
  sta $d01c
  lda nx                ; plasa are două jumătăți
  ldx #0
  ldy #201
  jsr place
  clc
  lda nx
  adc #12
  ldx #1
  jsr place
  clc
  lda nx
  adc #6
  ldx #2
  ldy #217
  jsr place
  lda #$e0
  sta SCR+$3f8
  lda #$e1
  sta SCR+$3f9
  ldx #0
  jsr feet
  sta SCR+$3fa
  lda #1
  sta $d027
  sta $d028
  lda #9
  sta $d029
  lda #$07
stars: sta tmp
  ldx #3
sl: lda son,x
  beq slnext
  stx star
  txa                   ; desenul mobil al stelei
  clc
  adc two
  adc #3
  tay
  lda sc,x
  sta $d027,y
  txa                   ; steaua se rotește
  asl a
  asl a
  clc
  adc frames
  and #8
  beq turn
  lda #1
turn: ora #$e4
  sta SCR+$3f8,y
  lda sy,x
  sta r
  cmp #62               ; sus trece pe după scris
  bcs front
  lda bits,y
  ora prio
  sta prio
front: lda bits,y
  ora tmp
  sta tmp
  lda sx,x
  sty q
  ldx q
  ldy r
  jsr place
  ldx star
slnext: dex
  bpl sl
  lda fxt
  beq nofx
  lda fxg
  sta SCR+$3ff
  lda #7
  sta $d02e
  lda fxx
  ldy fxy
  ldx #7
  jsr place
  lda tmp
  ora #$80
  sta tmp
nofx: lda tmp
  sta $d015
  lda msb
  sta $d010
  lda prio
  sta $d01b
  rts

; pașii ariciului X
feet: lda run,x
  beq stand
  lda frames
  and #4
  beq stand
  lda #1
stand: ora #$e2
  rts

; desenul X la A (pași de doi pixeli), Y; X și Y rămân
place: sty col
  asl a
  pha
  bcc plow
  lda bits,x
  ora msb
  sta msb
plow: txa
  asl a
  tay
  pla
  sta $d000,y
  lda col
  sta $d001,y
  ldy col
  rts

; ---- o stea nouă, mereu destul de aproape ca să poată fi prinsă ----
spawn: lda #3            ; în doi încap numai trei stele
  sec
  sbc two
  tax
sfind: lda son,x
  beq sfree
  dex
  bpl sfind
  rts
sfree: jsr random
  and #$7f
  sta tmp
  lda seed+1
  and #15
  clc
  adc tmp
  adc #14
  sta tmp
  lda gap               ; cât poate alerga ariciul între două stele
  lsr a
  clc
  adc gap
  sta col
  lda tmp
  sec
  sbc last
  bcc sleft
  cmp col
  bcc sgood
  lda last
  clc
  adc col
  jmp sset
sleft: eor #$ff
  adc #1
  cmp col
  bcc sgood
  lda last
  sec
  sbc col
  jmp sset
sgood: lda tmp
sset: sta sx,x
  sta last
  lda #34
  sta sy,x
  lda #0
  sta sf,x
  inc son,x
  jsr random
  and #7
  tay
  lda hues,y
  sta sc,x
  rts

; ---- prinsă, scăpată ----
caught: lda #0
  sta son,x
  lda sx,x
  sta fxx
  lda #192
  sta fxy
  lda #$e6
  sta fxg
  lda #10
  sta fxt
  lda demo
  bne cend
  stx tmp
  ldy #1
  lda sc,x              ; steaua albă face cât cinci
  cmp #1
  bne one
  ldy #5
one: ldx #3
  lda who
  beq carry
  ldx #7
carry: inc score,x
  lda score,x
  cmp #10
  bcc cdone
  lda #0
  sta score,x
  dex
  bpl carry
cdone: dey
  bne one
  ldx combo             ; tot mai sus, cât nu scapi niciuna
  lda climb,x
  cpx #5
  beq top
  inc combo
top: jsr sfx
  inc count
  lda count
  cmp #10
  bne chud
  lda #0
  sta count
  jsr harder
chud: jsr hud
  ldx tmp
cend: rts

lost: lda #0
  sta son,x
  lda sx,x
  sta fxx
  lda #217
  sta fxy
  lda #$e7
  sta fxg
  lda #16
  sta fxt
  lda demo
  bne cend
  stx tmp
  inc missed
  lda #0
  sta combo
  lda #s_lost-sfxtab
  jsr sfx
  jmp chud

harder: lda level
  cmp #9
  beq hmax
  inc level
  clc                   ; mai repede, mai des
  lda spdl
  adc #$30
  sta spdl
  bcc hgap
  inc spdh
hgap: lda gap
  sec
  sbc #6
  sta gap
hmax: lda #s_level-sfxtab
  jsr sfx
showlevel: lda #<t_level
  ldy #>t_level
  jsr print
  lda level
  ora #$30
  sta SCR+320+24
  lda #75
  sta banner
  rts

reset: lda #0
  ldx #3
rs: sta son,x
  sta score,x
  sta score+4,x
  dex
  bpl rs
  sta missed
  sta count
  sta combo
  sta fxt
  sta run
  sta run+1
  sta banner
  lda #1
  sta spdh
  sta level
  sta oldf
  lda #$40
  sta spdl
  lda #30
  sta timer
  lda #84
  sta gap
  lda #80
  sta nx
  sta last
  ldx two
  beq rsend
  lda #110              ; fiecare pe partea lui, cu stele mai dese
  sta nx+1
  lda #50
  sta nx
  lda #66
  sta gap
rsend: rts

; ---- scrisul ----
hud: ldx #3
hdig: lda score,x
  ora #$30
  sta SCR+7,x
  lda hi,x
  ldy two
  beq hone
  lda score+4,x
hone: ora #$30
  sta SCR+21,x
  lda #1
  sta COL+7,x
  lda cnet,y
  sta COL+21,x
  dex
  bpl hdig
  ldx #2                ; se umple câte o stea roșie
hlife: lda #101
  ldy #10
  cpx missed
  bcc hput
  lda #102
  ldy #12
hput: sta SCR+36,x
  tya
  sta COL+36,x
  dex
  bpl hlife
  rts

; A, Y = textul: adresa pe ecran, culoarea, literele, $ff
print: sta p
  sty p+1
  ldy #0
  lda (p),y
  sta q
  sta r
  iny
  lda (p),y
  sta q+1
  clc
  adc #$d4
  sta r+1
  iny
  lda (p),y
  sta col
  clc
  lda p
  adc #3
  sta p
  bcc pgo
  inc p+1
pgo: ldy #0
ploop: lda (p),y
  cmp #$ff
  beq pend
  sta (q),y
  lda col
  sta (r),y
  iny
  bne ploop
pend: rts

; lumina care trece peste numele mare
shine: ldx #28
shl: txa
  clc
  adc frames
  lsr a
  and #31
  tay
  lda wave,y
  sta COL+120+5,x
  sta COL+160+5,x
  sta COL+200+5,x
  sta COL+240+5,x
  sta COL+280+5,x
  dex
  bpl shl
  rts

; cerul gol, stelele mici, dealurile și pământul
scene: lda #0
  sta $d015
  ldx #0
  lda #32
scl: sta SCR,x
  sta SCR+$100,x
  sta SCR+$200,x
  sta SCR+$2e8,x
  inx
  bne scl
  ldx #31
sdot: lda dots_lo,x
  sta p
  sta q
  lda dots_hi,x
  sta p+1
  clc
  adc #$d4
  sta q+1
  ldy #0
  lda #100
  sta (p),y
  lda #12
  sta (q),y
  dex
  bpl sdot
  ldx #39
shill: lda hills,x
  sta SCR+800,x
  lda hills+40,x
  sta SCR+840,x
  lda hills+80,x
  sta SCR+880,x
  lda #103
  sta SCR+920,x
  lda #97
  sta SCR+960,x
  lda #11
  sta COL+800,x
  sta COL+840,x
  sta COL+880,x
  lda #5
  sta COL+920,x
  lda #9
  sta COL+960,x
  dex
  bpl shill
  rts

; ---- întâmplarea ----
random: ldy #5
rl: lsr seed+1
  ror seed
  bcc rn
  lda seed+1
  eor #$b4
  sta seed+1
rn: dey
  bne rl
  lda seed
  eor frames
  rts

; ---- sunetul ----
music: dec tempo
  bne mend
  lda #9
  sta tempo
  ldx note
  lda tune,x
  beq mhold
  tay
  lda #$10
  sta $d404
  lda freq_lo-1,y
  sta $d400
  lda freq_hi-1,y
  sta $d401
  lda #$11
  sta $d404
mhold: txa              ; patru note de acord, de două ori pe măsură
  and #3
  sta tmp
  txa
  lsr a
  and #$1c
  ora tmp
  tay
  lda chords,y
  tay
  lda #$40
  sta $d40b
  lda freq_lo-1,y
  sta $d407
  lda freq_hi-1,y
  sta $d408
  lda #$41
  sta $d40b
  inx
  txa
  and #63
  sta note
mend: rts

; A = locul efectului în tabel: forma undei, apoi notele, apoi 0
sfx: tay
  lda sfxtab,y
  sta sw
  iny
  sty sp
  lda #1
  sta st
  rts
effect: ldx sp
  beq eend
  dec st
  bne eend
  lda sw
  and #$fe
  sta $d412
  lda sfxtab,x
  beq eoff
  tay
  lda freq_lo-1,y
  sta $d40e
  lda freq_hi-1,y
  sta $d40f
  lda sw
  sta $d412
  inc sp
  lda #4
  sta st
eend: rts
eoff: sta sp
  rts

; ---- tabele ----
bits: .byte 1,2,4,8,16,32,64,128
cnet: .byte 1,3
chog: .byte 9,8
hues: .byte 7,3,13,14,7,10,7,1
glow: .byte 15,1,12,11
wave: .byte 7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,13,3,1,1,1,13,7,7,7,7,7,7
climb: .byte s_c1-sfxtab,s_c2-sfxtab,s_c3-sfxtab,s_c4-sfxtab,s_c5-sfxtab,s_c6-sfxtab
sfxtab: .byte 0
s_c1: .byte $11,28,32,0
s_c2: .byte $11,30,35,0
s_c3: .byte $11,32,37,0
s_c4: .byte $11,35,40,0
s_c5: .byte $11,37,42,0
s_c6: .byte $11,40,44,47,0
s_level: .byte $11,28,32,35,40,0
s_lost: .byte $21,13,10,6,1,0
s_over: .byte $21,25,25,20,20,16,16,13,13,13,0
; nota 1 = la din octava mare; 0 = ține nota dinainte
tune: .byte 25,0,0,28,27,0,25,0, 28,0,0,0,25,0,21,0
  .byte 23,0,0,20,23,0,28,0, 27,0,0,0,30,0,0,0
  .byte 32,0,0,28,25,0,28,0, 30,0,28,0,25,0,0,0
  .byte 27,0,0,23,27,0,30,0, 28,0,0,0,0,0,0,0
chords: .byte 1,8,13,16, 9,13,16,21, 4,11,16,20, 11,15,18,23
  .byte 1,8,13,16, 9,13,16,21, 11,15,18,23, 4,11,16,20

n1: .text " aaaa aaaaa aaaaa a     aaaaa"
n2: .text "a       a   a     a     a    "
n3: .text " aaa    a   aaaa  a     aaaa "
n4: .text "    a   a   a     a     a    "
n5: .text "aaaa    a   aaaaa aaaaa aaaaa"

t_hud: .word SCR
  .byte 15
  .text "PUNCTE        RECORD        SCAPATE"
  .byte $ff
t_hud2: .word SCR
  .byte 15
  .text "UNU           DOI   "
  .byte $ff
t_rule: .word SCR+360+7
  .byte 1
  .text "PRINDE STELELE CU PLASA TA"
  .byte $ff
t_white: .word SCR+400+7
  .byte 3
  .text "STEAUA ALBA FACE CAT CINCI"
  .byte $ff
t_best: .word SCR+480+14
  .byte 15
  .text "RECORD"
  .byte $ff
t_keys: .word SCR+560+5
  .byte 1
  .text "JOYSTICK 2 SAU TASTELE A SI D"
  .byte $ff
t_two: .word SCR+600+6
  .byte 3
  .text "IN DOI: FOC DIN JOYSTICKUL 1"
  .byte $ff
t_fire: .word SCR+680+5
  .byte 7
  .text "    APASA FOC SAU SPATIU"
  .byte $ff
t_level: .word SCR+320+15
  .byte 7
  .text " NIVELUL 1"
  .byte $ff
t_over: .word SCR+320+10
  .byte 7
  .text " GATA. APASA FOC "
  .byte $ff
t_win1: .word SCR+320+8
  .byte 7
  .text " A CASTIGAT UNU! FOC... "
  .byte $ff
t_win2: .word SCR+320+8
  .byte 3
  .text " A CASTIGAT DOI! FOC... "
  .byte $ff
t_tie: .word SCR+320+9
  .byte 7
  .text " EGALITATE! APASA FOC "
  .byte $ff
t_newhi: .word SCR+320+8
  .byte 7
  .text " RECORD NOU! APASA FOC "
  .byte $ff

; desenele de un pătrățel: plin, pantă, pantă, stea mică, stea, stea scăpată, iarbă, gol
tiles: .fill 8,$ff
  .byte $01,$03,$07,$0f,$1f,$3f,$7f,$ff
  .byte $80,$c0,$e0,$f0,$f8,$fc,$fe,$ff
  .byte 0,0,0,$10,0,0,0,0
  .byte $10,$10,$7c,$fe,$7c,$38,$6c,$44
  .byte $10,$28,$c6,$44,$28,$54,$6c,$44
  .byte $24,$b5,$ff,$ff,$ff,$ff,$ff,$ff
  .fill 8,0

; ---- desenele mobile, în ordinea $e0..$e7 ----
g_netl:
  .pix "XXXXXXXXXXXXXXXXXXXXXXXX"
  .pix ".XX.X.X.X.X.X.X.X.X.X.X."
  .pix ".XXXXXXXXXXXXXXXXXXXXXXX"
  .pix ".XXX....XX....XX....XX.."
  .pix "..XX....XX....XX....XX.."
  .pix "..XXX..X..X..X..X..X..X."
  .pix "...XXXX....XX....XX....X"
  .pix "....XXX....XX....XX....X"
  .pix ".....XXX..X..X..X..X..X."
  .pix ".....XX.XX....XX....XX.."
  .pix "......XXXX....XX....XX.."
  .pix ".......XX.X..X..X..X..X."
  .pix "........XX.XX....XX....X"
  .pix "..........XXX....XX....X"
  .pix "...........XXX..X..X..X."
  .pix "............XXXXXXXXXXXX"
  .pix ".............XXXXXXXXXXX"
  .pix "........................"
  .pix "........................"
  .pix "........................"
  .pix "........................"
  .byte 0
g_netr:
  .pix "XXXXXXXXXXXXXXXXXXXXXXXX"
  .pix "X.X.X.X.X.X.X.X.X.X.XXX."
  .pix "XXXXXXXXXXXXXXXXXXXXXXX."
  .pix "..XX....XX....XX....XXX."
  .pix "..XX....XX....XX....XX.."
  .pix ".X..X..X..X..X..X..XXX.."
  .pix "X....XX....XX....XXXX..."
  .pix "X....XX....XX....XXX...."
  .pix ".X..X..X..X..X..XXX....."
  .pix "..XX....XX....XX.XX....."
  .pix "..XX....XX....XXXX......"
  .pix ".X..X..X..X..X.XX......."
  .pix "X....XX....XX.XX........"
  .pix "X....XX....XXX.........."
  .pix ".X..X..X..XXX..........."
  .pix "XXXXXXXXXXXX............"
  .pix "XXXXXXXXXXX............."
  .pix "........................"
  .pix "........................"
  .pix "........................"
  .pix "........................"
  .byte 0
g_hog1:
  .mc "............"
  .mc "...2..22..2."
  .mc ".2.22.22.22."
  .mc ".2222222222."
  .mc "222222222222"
  .mc "222222222222"
  .mc "222223322222"
  .mc ".2233333322."
  .mc "222333333222"
  .mc "223313313322"
  .mc ".2331331332."
  .mc "223333333322"
  .mc "222331133222"
  .mc ".2233333322."
  .mc "222333333222"
  .mc ".2222222222."
  .mc "..22222222.."
  .mc "..33....33.."
  .mc ".333....33.."
  .mc "............"
  .mc "............"
  .byte 0
g_hog2:
  .mc "............"
  .mc "...2..22..2."
  .mc ".2.22.22.22."
  .mc ".2222222222."
  .mc "222222222222"
  .mc "222222222222"
  .mc "222223322222"
  .mc ".2233333322."
  .mc "222333333222"
  .mc "223313313322"
  .mc ".2331331332."
  .mc "223333333322"
  .mc "222331133222"
  .mc ".2233333322."
  .mc "222333333222"
  .mc ".2222222222."
  .mc "..22222222.."
  .mc "..33....33.."
  .mc "..33....333."
  .mc "............"
  .mc "............"
  .byte 0
g_star1:
  .pix "........................"
  .pix "........................"
  .pix "...........XX..........."
  .pix "...........XX..........."
  .pix "..........XXX..........."
  .pix "..........XXXX.........."
  .pix "..........XXXX.........."
  .pix "....XXXXXXXXXXXXXXXX...."
  .pix "...XXXXXXXXXXXXXXXXXX..."
  .pix ".....XXXXXXXXXXXXXX....."
  .pix "......XXXXXXXXXXXX......"
  .pix ".......XXXXXXXXXX......."
  .pix "........XXXXXXXX........"
  .pix "........XXXXXXXX........"
  .pix ".......XXXXXXXXXX......."
  .pix ".......XXXX..XXXX......."
  .pix ".......XXX....XXX......."
  .pix "......XX........XX......"
  .pix "......X..........X......"
  .pix "........................"
  .pix "........................"
  .byte 0
g_star2:
  .pix "........................"
  .pix "..............X........."
  .pix "..............X........."
  .pix ".............XX........."
  .pix "............XXX........."
  .pix "....XX.....XXXX........."
  .pix ".....XXXXX.XXXX........."
  .pix ".....XXXXXXXXXX........."
  .pix "......XXXXXXXXXX........"
  .pix ".......XXXXXXXXXXXX....."
  .pix ".......XXXXXXXXXXXXXXX.."
  .pix ".......XXXXXXXXXXXXX...."
  .pix ".......XXXXXXXXXX......."
  .pix "......XXXXXXXXXX........"
  .pix ".....XXXXXXXXXXX........"
  .pix ".....XXXX..XXXXX........"
  .pix "....XX......XXXX........"
  .pix ".............XXX........"
  .pix "..............XX........"
  .pix "...............X........"
  .pix "...............X........"
  .byte 0
g_spark:
  .pix "...........X............"
  .pix "........................"
  .pix "........................"
  .pix "....X......X.......X...."
  .pix "........................"
  .pix "......X..........X......"
  .pix "............X..........."
  .pix "........X......X........"
  .pix "........................"
  .pix "........................"
  .pix ".X.X...X........X...X.X."
  .pix "........................"
  .pix "........................"
  .pix "........X......X........"
  .pix "............X..........."
  .pix "......X..........X......"
  .pix "........................"
  .pix "....X.......X......X...."
  .pix "........................"
  .pix "........................"
  .pix "............X..........."
  .byte 0
g_splash:
  .pix "........................"
  .pix "........................"
  .pix "........................"
  .pix "........................"
  .pix "........................"
  .pix "........................"
  .pix "........................"
  .pix "........................"
  .pix "........................"
  .pix "...........XX..........."
  .pix "...........X............"
  .pix "........................"
  .pix "........X......X........"
  .pix ".......X........X......."
  .pix "........................"
  .pix "...........XX..........."
  .pix "....X.....X..X.....X...."
  .pix "...X................X..."
  .pix "......XX........XX......"
  .pix "..X........XX........X.."
  .pix "........................"
  .byte 0
g_net:
  .pix "XXXXXXXXXXXXXXXXXXXXXXXX"
  .pix ".X.X.X.X.X.X.X.X.X.X.XXX"
  .pix "XXXXXXXXXXXXXXXXXXXXXXX."
  .pix ".X..X..X..X..X..X..X..XX"
  .pix ".X..X..X..X..X..X..X..X."
  .pix ".X.X.X...X.X...X.X...XX."
  .pix "..X...X.X...X.X...X.XXX."
  .pix "..XX.X...X.X...X.X...X.."
  .pix "..XX..X.X...X.X...X.X..."
  .pix "...XX..X..X..X..X..X.X.."
  .pix "...XX..X..X..X..X..XX..."
  .pix "...X.X...X.X...X.X.X...."
  .pix "....X.X.X...X.X...XX...."
  .pix ".....X...X.X...X.XX....."
  .pix "......X.X...X.X..XX....."
  .pix "......XXXXXXXXXXXX......"
  .pix "......XXXXXXXXXXX......."
  .pix "........................"
  .pix "........................"
  .pix "........................"
  .pix "........................"
  .byte 0
hills:
  .text "        bc           bc         bc      "
  .text "   bc  baac    bc   baac  bc   baac  bc "
  .text "  baacbaaaac  baac baaaacbaac baaaacbaac"
dots_lo: .byte 81,84,107,114,133,146,151,164,177,190,195,197,209,219,226,229,76,78,82,98,106,111,123,171,186,194,206,230,239,53,74,93,139,149,157,160,164,166,169,180
dots_hi: .byte 4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,5,5,5,5,5,5,5,5,5,5,5,5,5,6,6,6,6,6,6,6,6,6,6,6
freq_lo: .byte 81,193,55,180,56,196,89,247,157,78,10,208,162,129,109,103,112,137,178,237,59,156,19,160,69,2,218,206,224,17,100,218,118,57,38,64,137,4,180,156,192,35,200,180,235,114,76,128
freq_hi: .byte 7,7,8,8,9,9,10,10,11,12,13,13,14,15,16,17,18,19,20,21,23,24,26,27,29,31,32,34,36,39,41,43,46,49,52,55,58,62,65,69,73,78,82,87,92,98,104,110
sky:
  .byte 0,0,0,0,0,0,0,0,6,6,6,0,0,6,0,0,6,6,6,0,6,6,0,0,6,6,6,6,6,6,6,6
  .byte 6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,4,4,4,6,4,4,6,6
  .byte 4,4,4,4,4,4,6,6,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,4,10,10,4,4
  .byte 10,10,10,4,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10
