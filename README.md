# Retroteca

Jocuri și programe vechi, la un click: PC de la 286 la Pentium 4, ZX Spectrum și Commodore.
Aplicație pentru Windows și Linux, plus o versiune web cu conturi, rafturi și BBS.

**[Joacă în browser](https://retroteca.retrolab.ro)** · **[Descarcă aplicația](https://retroteca.retrolab.ro/aplicatia)**, și [de pe GitHub](https://github.com/ionutcapraru1601/retroteca/releases/latest) · BBS: `telnet bbs.retrolab.ro`

![Camera Retroteca](ui/art/share.jpg)

## Cum se folosește

**Un joc de PC.** Apasă *Instalează un joc* și alege kitul lui, imaginea de CD sau dischetele, ori trage fișierul peste fereastră.
Instalarea merge ca pe vremuri, apoi jocul apare pe raft și pornește la dublu-click.

**ZX Spectrum și Commodore.** *Adaugă → Scanează un dosar* găsește toate casetele, dischetele și cartușele, cu subdosare.

**De la prima pornire** sunt pe raft trei jocuri făcute de noi: „Caseta lui Bitu” și „Livada” (ZX Spectrum) și „Stele” (Commodore 64).
Vin în program, din `catalog/`; dacă le scoți, nu se mai întorc.

**Jocul pornește de unde ai rămas.** La Spectrum 48K și 128K și la Commodore 64, starea jocului se păstrează singură la
ieșire. *Repornește* începe un joc nou, iar *Salvează* și *Revino la salvare* țin un loc ales de tine.

**În doi, prin internet.** La aceleași mașini, butonul *În doi* dă un cod de cinci semne; prietenul deschide același joc și
îl scrie, pe site sau în aplicație. Serverul trece numai tastele de la unul la altul și nu păstrează nimic.

**Jurnalul.** În fișa fiecărui joc sunt inima pentru favorite, starea (de jucat, în curs, terminat), nota și însemnările tale.
Timpul jucat se ține singur, iar pagina *Jurnal* îl arată pe zile și pe luni. *Ce joc azi?* alege când nu te hotărăști.

**De pe canapea.** Gamepadul merge singur, în meniuri și în jocuri, iar butoanele se pot schimba pentru fiecare joc. *Modul
televizor* (F11 sau butonul View) umple ecranul cu raftul tău, cu litere mari. În joc, F12 sau *Captură* face o poză, care
rămâne în fișa jocului. Tot acolo îți ții codurile, hărțile și paginile care te ajută.

**Copia bibliotecii.** Aplicația face singură cel mult o copie pe zi a listei, a setărilor, a jurnalului și a salvărilor, iar
din setări o salvezi sau o pui la loc oriunde vrei. Jocurile nu sunt copiate. Pe site, jurnalul se descarcă din pagina lui.

**Contul Retroteca**, din *Teme și setări*, leagă aplicația de raftul de pe site: aceleași titluri de Spectrum și
Commodore, aceleași salvări, același jurnal și aceeași listă de recorduri. Fără cont, totul rămâne pe calculatorul tău.

Coperțile, descrierile, manualele și soluțiile se caută singure pe internet. Se trimite numai numele titlului. La pornire, aplicația întreabă site-ul dacă a apărut o versiune nouă. Amândouă se opresc din *Teme și setări*.

## Cum pornește un titlu

| Fel | Cum rulează |
|---|---|
| DOS | chiar în fereastra Retroteca |
| Windows 95 – XP | direct în Windows-ul calculatorului, cu opțiuni de compatibilitate încercate pe rând; pe Linux prin Wine sau Proton |
| Windows, când pornirea directă nu reușește | într-un Windows de rezervă, pregătit o singură dată din discul tău de instalare și ascuns vederii |
| ZX Spectrum 48K și 128K, Commodore 64 | chiar în fereastra Retroteca |
| ZX Spectrum Next, C64 Ultimate | pe tot ecranul, fără meniuri și fără numele emulatorului; Alt+F4 închide jocul; mașina care lipsește se aduce singură la prima pornire |
| Commander X16 | chiar în fereastra Retroteca |

Jocurile cu protecție veche la copiere (SafeDisc, SecuROM) nu pornesc direct în Windows-ul de azi.

## Compilare

Rust stabil, Node 20 sau mai nou. Pe Linux și `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `librsvg2-dev`.

```
npm ci
npm run assets                                  # fonturile și emulatoarele din ui/vendor
npm run kit                                     # mașinile și licențele din kitul de Windows
npx tauri dev                                   # aplicația, în lucru
npx tauri build                                 # kitul de instalare
npx tauri build --no-bundle
cargo build --release -p retroteca-server
npm run pack                                    # arhivele portabile din dist/
scripts/deb.sh target/release/retroteca dist    # kitul de Linux: .deb și arhivă
```

Versiunea se schimbă în `Cargo.toml`, `package.json`, `src-tauri/tauri.conf.json` și `catalog/release.json`, de unde află
și aplicația că a apărut una nouă. Noutățile sunt în [NOUTATI.md](NOUTATI.md).

Kiturile stau în două locuri, pe site și pe GitHub Releases. `node scripts/kituri.mjs scrie` trece în `catalog/release.json`
mărimile și sumele kiturilor din `dist/`. După ce kiturile sunt pe site și eticheta `v1.2.3` este urcată, GitHub le ia de acolo,
le verifică și face singur pagina versiunii.

Kitul de Linux se compilează pe Ubuntu 22.04, ca să meargă și pe sistemele mai noi, cu
`cargo build --release -p retroteca --features tauri/custom-protocol`. Merge pe Ubuntu 22.04 și 24.04 și pe Debian 12;
pentru celelalte distribuții este arhiva, cu `instaleaza.sh` înăuntru.

`npm run assets` cere în `.cache/engines` arhiva oficială `x16emu_wasm-r49.zip` (Commander X16) și îi verifică suma.

`npm run kit` cere în `.cache/engines` arhivele oficiale otvdm 0.9.0 și UE2 0.8.3 pentru Windows și le verifică suma.

Teste: `cargo test -p retroteca-core -p retroteca-server`.

Datele stau în `%APPDATA%\Retroteca` sau `~/.local/share/retroteca`; `RETROTECA_HOME` alege alt dosar.

## Versiunea web

`npm run web` o pornește pe calculatorul tău, la `http://127.0.0.1:8080`, cu BBS-ul pe portul 6400.

| Variabilă | Implicit | Rol |
|---|---|---|
| `RETROTECA_HTTP` | `127.0.0.1:8080` | adresa site-ului |
| `RETROTECA_BBS` | `127.0.0.1:6400` | adresa BBS-ului, sau mai multe despărțite prin virgulă; `off` îl oprește |
| `RETROTECA_FRAME` | `https://retrolab.ro https://www.retrolab.ro` | site-urile care pot arăta BBS-ul în paginile lor, prin `/bbs.html` |
| `RETROTECA_URL` | adresa din cerere | adresa publică a site-ului, pentru paginile jocurilor și motoarele de căutare |
| `RETROTECA_BBS_HOST` | – | adresa BBS-ului arătată pe site, de exemplu `bbs.retrolab.ro:6400` |
| `RETROTECA_NEWS` | `https://retrolab.ro` | de unde vin știrile, revista, recenziile și jocurile; `off` le oprește |
| `RETROTECA_DATA` | `data` | baza de date și fișierele membrilor |
| `RETROTECA_UI`, `RETROTECA_CATALOG` | `ui`, `catalog` | interfața și colecția liberă |
| `RETROTECA_C64_ROMS` | `roms` | ROM-urile Commodore 64 pentru emulatorul din browser; `off` = numai cele libere |
| `RETROTECA_HTTPS` | `0` | `1` când site-ul este servit prin HTTPS |
| `RETROTECA_PROXY` | `0` | `1` când în față stă nginx sau Apache |
| `RETROTECA_ADMINS` | – | numele administratorilor, despărțite prin virgulă |
| `RETROTECA_SSO_SECRET` | – | intrarea cu contul altui site, cel puțin 32 de caractere |

Creează conturile de administrator înainte de a deschide site-ul pentru alții: drepturile merg după nume.

Punerea pe un server și intrarea în BBS de pe calculatoare vechi: [docs/server.md](docs/server.md).
Legarea cu conturile retrolab.ro: [docs/retrolab.md](docs/retrolab.md).

## Ce vine din altă parte

| Componentă | Licență | Observații |
|---|---|---|
| js-dos (DOSBox) | GPL-2.0 | `scripts/assets.mjs` schimbă felul în care se încarcă; [sursa](https://github.com/js-dos/emulators) |
| JSSpeccy 3 | GPL-3.0 | conține ROM-urile ZX Spectrum; [sursa](https://github.com/gasman/jsspeccy3) |
| c64-ready | GPL-3.0 sau mai nouă | `scripts/c64rom.mjs` scoate ROM-urile Commodore din `c64.wasm` și pune în loc Open ROMs; [sursa](https://github.com/jaammees/lvllvl) |
| MEGA65 Open ROMs DEV.210823 | LGPL-3.0, părți MIT | BASIC, KERNAL și litere libere pentru Commodore 64; [sursa](https://github.com/MEGA65/open-roms) |
| xterm.js | MIT | |
| otvdm (winevdm) 0.9.0 | GPL-2.0 | programele Windows pe 16 biți; [sursa](https://github.com/otya128/winevdm) |
| x16-emulator r49 | BSD-2 | Commander X16; [sursa](https://github.com/X16Community/x16-emulator) |
| X16 ROM r49 | licențe mixte | KERNAL și BASIC au licență numai pentru folosirea în Commander X16 ([detalii](https://github.com/X16Community/x16-rom/blob/r49/LICENSE.md)) |
| UE2 0.8.3 | GPL-3.0 | Commodore 64 Ultimate; [sursa](https://github.com/Jondalar/UE2-C64U-Emulator) |
| ZEsarUX 13.0 | GPL-3.0 | ZX Spectrum Next; nu este în kit, se aduce la prima pornire a unui joc Next; [sursa](https://github.com/chernandezba/zesarux) |
| Inter, Space Grotesk, JetBrains Mono | OFL-1.1 | |

Firmware-ul C64 Ultimate 1.2.1 nu este în kit: aplicația îl ia de pe pagina Commodore la prima pornire a unui titlu. KERNAL, BASIC și unitatea 1541 sunt în el, deci nu mai trebuie niciun ROM.

Windows și jocurile comerciale nu sunt incluse. Le aduce fiecare pe ale lui.

### ROM-urile Commodore 64

Aplicația de desktop vine numai cu Open ROMs. Cu ele merg programele în cod mașină și o parte din cartușe. Programele în
BASIC, și cele făcute în Atelier, și dischetele D64 au nevoie de ROM-urile originale, care au încă proprietar. Cine le are
le adaugă o singură dată, din *Teme și setări → ROM-uri Commodore 64*: un dosar, un fișier sau o arhivă zip. Aplicația le
recunoaște după conținut și păstrează o copie în dosarul ei de date (`roms/c64.rom`), numai pe acel calculator.

Site-ul le citește din dosarul `roms` de lângă server. Înainte de a-l deschide pentru public, vezi
[docs/retrolab.md](docs/retrolab.md).

## Drepturi

© 2027 programART Entertainment. Creat de Ionuț Căpraru.

Codul Retroteca este liber, sub licența [GPL-3.0](LICENSE): poate fi folosit, schimbat și dat mai departe, cu aceeași licență
și cu sursa la vedere. Vine fără nicio garanție. Sursa este la <https://github.com/ionutcapraru1601/retroteca>; în kituri,
textele licențelor sunt în dosarul `licente`.

Nu intră sub această licență și rămân ale autorului lor, Ionuț Căpraru (programART Entertainment, RetroLab): jocurile
„Caseta lui Bitu” (*Bitu's Tape*) și „Bitu și casetele pierdute” (*Bitu and the Lost Tapes*), cu imaginile lor, filmul de
prezentare, numele și siglele programART și Retroteca. Componentele din tabelul de mai sus își păstrează licențele.
