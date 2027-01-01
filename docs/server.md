# Retroteca și BBS Retrolab pe un server

Ce rezultă: un site cu colecția liberă, rafturi și conturi, plus un BBS la care se intră din browser, dintr-un
Commodore 64, de pe un PC cu DOS sau dintr-un terminal.

## Ce îți trebuie

- **Un VPS cu Ubuntu 24.04**, procesor obișnuit (x86, nu ARM). Ajunge cel mai mic plan: programul cere sub 1 GB de memorie.
  Merg și Ubuntu 22.04, 26.04 sau Debian 12 și 13. O găzduire partajată, cum pare cea pe care stă acum retrolab.ro, nu poate
  ține un program pornit permanent și nici deschide portul de telnet.
- **Două subdomenii**: `retroteca.retrolab.ro` pentru site și `bbs.retrolab.ro` pentru BBS. Site-ul retrolab.ro rămâne unde este.
- Arhiva `Retroteca-web-1.0.0-linux-x64.tar.gz` din dosarul `dist`.

În comenzile de mai jos înlocuiește `IP-VPS` cu adresa serverului și `NumeleTau` cu numele tău de gazdă pe site
(litere, cifre, `-` și `_`).

## Pas cu pas

### 1. Închiriază serverul

Alege Ubuntu 24.04 simplu, fără panou de administrare: un panou ocupă porturile site-ului. Ia un centru de date din Europa.
Păstrează adresa IPv4 și parola de `root`.

### 2. Adaugă subdomeniile

Domeniul folosește serverele DNS ale Hostinger, deci se face în hPanel: **Domains → DNS → retrolab.ro → DNS records**.

| Type | Name | Value | TTL |
|---|---|---|---|
| A | `retroteca` | `IP-VPS` | cel propus |
| A | `bbs` | `IP-VPS` | cel propus |

Nu schimba celelalte rânduri și nu adăuga rânduri AAAA: BBS-ul răspunde numai pe IPv4.

Verifică din PowerShell. Când ambele arată adresa VPS-ului, treci mai departe; poate dura de la câteva minute la 24 de ore.

```powershell
nslookup retroteca.retrolab.ro
nslookup bbs.retrolab.ro
```

### 3. Urcă arhiva

Din PowerShell, în dosarul `dist`. Parola cerută este cea de `root`; nu se vede când o scrii.

```powershell
scp Retroteca-web-1.0.0-linux-x64.tar.gz root@IP-VPS:
ssh root@IP-VPS
```

### 4. Instalează

Pe server, rând cu rând:

```bash
apt update && apt install -y nginx certbot python3-certbot-nginx
tar -xzf Retroteca-web-1.0.0-linux-x64.tar.gz && cd Retroteca-web-1.0.0-linux-x64
./deploy/instaleaza.sh retroteca.retrolab.ro bbs.retrolab.ro NumeleTau
certbot --nginx -d retroteca.retrolab.ro -d bbs.retrolab.ro
```

**Pe Google Cloud** intri ca utilizator obișnuit, deci pui `sudo` înaintea comenzilor `apt`, `instaleaza.sh` și `certbot`.
Porturile se deschid din consolă: o regulă *VPC firewall* de intrare pentru TCP 80, 443, 23 și 6400, legată de mașină
printr-o etichetă de rețea. Adresa mașinii se schimbă la oprire dacă nu este rezervată ca adresă fixă (*IP addresses →
Promote to static*).

Mașina vine cu agentul de supraveghere Google (*Ops Agent*), de care site-ul nu are nevoie. Dacă nu are drept de scriere,
reîncearcă fără oprire și trimite zeci de GB pe lună. Îl oprești cu `sudo systemctl disable --now google-cloud-ops-agent`.

Certbot îți cere o adresă de e-mail și acordul pentru condițiile Let's Encrypt. Certificatul se reînnoiește singur.
Dacă vrei să vezi întâi ce ar face instalarea, pune `--proba` înaintea adreselor: nu schimbă nimic.

### 5. Fă-ți contul de gazdă

Imediat după instalare, deschide `https://retroteca.retrolab.ro` și fă-ți contul cu exact `NumeleTau`.
Drepturile de gazdă merg după nume, deci fă-l înainte să dai adresa altora.

Dacă între instalare și cont trece timp, lasă rândul `RETROTECA_ADMINS=` gol în `/etc/retroteca.env` și scrie numele abia
după ce ai contul, apoi `systemctl restart retroteca`.

### 6. Verifică BBS-ul

```powershell
Test-NetConnection bbs.retrolab.ro -Port 6400
Test-NetConnection bbs.retrolab.ro -Port 23
```

`TcpTestSucceeded : True` înseamnă că se poate intra. În browser, `bbs.retrolab.ro` duce la BBS-ul din pagină.

## Dacă ceva nu merge

- **Un port răspunde `False`.** Dacă ai pornit firewall-ul din panoul Hostinger, el blochează tot ce nu are o regulă.
  Adaugă reguli *accept*, TCP, pentru 22, 80, 443, 23 și 6400. Fără 22 nu mai poți intra pe server.
- **Certbot dă eroare.** De obicei subdomeniile nu arată încă spre VPS; repetă pasul 2, apoi comanda `certbot`.
- **Programul nu răspunde.** `systemctl status retroteca` și `journalctl -u retroteca -n 50` spun de ce.

## Versiune nouă și copie de siguranță

Pentru o versiune nouă, urcă arhiva ei, despachetează și rulează din nou `instaleaza.sh` cu aceleași adrese.
Setările, conturile și rafturile rămân.

Copia de siguranță se face singură în fiecare noapte, la 3:30 ora României, fără să oprească site-ul. Cuprinde conturile,
rafturile, mesajele, fișierele membrilor și setările. Stă în `/var/backups/retroteca`: ultimele 7 zile și câte una din
ultimele 4 duminici.

```bash
sudo retroteca-copie                  # o copie acum
sudo retroteca-copie lista            # ce copii există
sudo retroteca-copie ia               # pune ultima copie în dosarul tău, ca s-o poți descărca
sudo retroteca-copie pune ARHIVA      # o pune la loc; datele de dinainte rămân alături
systemctl list-timers retroteca-copie.timer
```

Copiile stau pe același disc cu site-ul, deci nu ajută dacă se pierde serverul. Adu din când în când una pe calculatorul
tău: din PowerShell ca mai jos, iar pe Google Cloud din fereastra serverului, cu *Download file* și calea scrisă de
`retroteca-copie ia`. Arhiva conține conturile și secretul site-ului, deci nu o da altcuiva.

```powershell
scp root@IP-VPS:retroteca-20*.tar.gz .
```

Pe un server nou: instalezi, urci arhiva și rulezi `sudo retroteca-copie pune` cu numele ei.

### Jocurile altor autori

`catalog/catalog.json` are jocurile noastre, care merg și în kituri. Jocurile altora, permise numai pe site-uri gratuite, stau în
`catalog/invitati.json`, cu aceleași câmpuri, iar fișierele lor în `catalog/files/`, cu numele începând cu `zx-`. Serverul le
adaugă la colecție dacă fișierul există. Git și `npm run pack` le lasă pe dinafară.

### Kiturile aplicației

Butoanele de pe pagina *Aplicația* apar când `catalog/release.json` cuprinde versiunea și fișierele ei. Pe
retroteca.retrolab.ro kiturile stau în `/srv/retroteca-kituri`, iar nginx le dă de la `/descarca/`:

```nginx
location = /descarca/ { return 302 /aplicatia; }
location /descarca/ {
    alias /srv/retroteca-kituri/;
    add_header Cache-Control "public, max-age=3600";
    add_header X-Content-Type-Options nosniff;
}
```

La o versiune nouă urcă întâi kiturile, apoi arhiva site-ului cu noul `release.json`.

## Cum se intră în BBS

| De pe | Cum |
|---|---|
| Browser | butonul *Conectează* din pagina *BBS Retrolab* sau direct pe `retrolab.ro/bbs.php`: maus, toate culorile și pozele întregi |
| Commodore 64 Ultimate, 1541 Ultimate, C64 cu modem WiFi | un terminal precum CCGMS sau UltimateTerm, 40 de coloane, color: `ATDT bbs.retrolab.ro:6400`, apoi **DEL** |
| PC 286 – Pentium cu MS-DOS | un client telnet cu ANSI, de pildă cel din mTCP: `telnet bbs.retrolab.ro`, apoi **ENTER** |
| Windows 95 – XP | SyncTERM sau NetRunner pentru toate culorile; merge și `telnet.exe` |
| xterm, PuTTY, terminalul din Linux sau macOS | `telnet bbs.retrolab.ro 6400`, apoi **ENTER** |

BBS-ul recunoaște singur terminalul: PETSCII pe 40 de coloane pentru Commodore, ANSI cu 16 culori pentru DOS și Windows
vechi, 256 de culori pentru xterm. Un program care nu răspunde la recunoaștere primește o întrebare cu două variante.

Cine nu are cont scrie **NOU** la nume și și-l face pe loc; **ENTER** fără nume înseamnă vizitator. Codul pentru BBS se ia
din *Contul meu*, cu *Cod nou*, și se arată o singură dată.

Legătura telnet nu este criptată, de aceea membrii își fac pentru BBS un cod separat de parola contului.

## Ce vine singur de pe retrolab.ro

Știrile RetroLab, știrile retro din lume, revista, recenziile fondatorilor și jocurile programART se citesc din paginile
publice la fiecare jumătate de oră, în română și engleză. Nimic nu se scrie pe site. Ultima copie bună se păstrează, deci
BBS-ul le arată și când site-ul nu răspunde. `RETROTECA_NEWS=off` oprește citirea. Pozele se iau numai de pe retrolab.ro și de
pe Wikimedia Commons; tasta **P** arată poza pe tot ecranul.

## Contorul de vizite

Numără fiecare vizitator o singură dată pe zi. Adresa lui nu se păstrează: până la miezul nopții rămâne o amprentă
amestecată cu o cheie aleatoare, apoi dispar amândouă și rămâne numai totalul. Roboții de căutare nu sunt numărați.

## Setările

Stau în `/etc/retroteca.env`; după o schimbare, `sudo systemctl restart retroteca`. Lista lor este în [README](../README.md).

## Înainte să faci site-ul public

Emulatorul de Commodore 64 din browser folosește ROM-urile Commodore din dosarul `roms`, care au încă proprietar. Până ai
acordul lui, pornește site-ul numai cu ROM-uri libere:

```bash
sed -i 's|^RETROTECA_C64_ROMS=.*|RETROTECA_C64_ROMS=off|' /etc/retroteca.env; systemctl restart retroteca
```

Detalii în [retrolab.md](retrolab.md).
