# Legarea cu retrolab.ro

Retroteca web rulează ca program separat, pe un server al ei. Instalarea este în [server.md](server.md).
Site-ul rămâne cum este; primește doar o pagină mică de trecere. Nimic din ce urmează nu este instalat pe retrolab.ro.

Secretul comun este rândul `RETROTECA_SSO_SECRET` din `/etc/retroteca.env`.

## Intrarea cu contul de pe retrolab.ro

Site-ul trimite browserul, prin POST, la `/sso` cu cinci câmpuri:

| Câmp | Conținut |
|---|---|
| `id` | numărul contului pe retrolab.ro; nu se schimbă niciodată |
| `user` | numele afișat; dacă este deja luat, primește un sufix |
| `exp` | ora Unix la care expiră, cel mult peste 10 minute |
| `nonce` | text aleator, altul la fiecare intrare |
| `sig` | HMAC-SHA256 cu secretul comun peste `id\|user\|exp\|nonce`, în hexazecimal |

O semnătură este bună o singură dată. `id`, `user` și `nonce` au cel mult 100 de octeți și nu conțin `|`.

Opțional, câmpul `raft` cu id-ul unui joc din colecție îl pune pe raft și îi deschide pagina.

Pe site, pagina de trecere citește contul din sesiune, face semnătura și trimite formularul singură.

La prima intrare se creează contul și raftul. Pentru BBS, membrul își face un cod separat din pagina contului:
legătura telnet nu este criptată, deci parola site-ului nu trece prin ea.

## Un buton spre BBS

Pe retrolab.ro ajunge o legătură către `https://retroteca.retrolab.ro/#bbs`.

## Înainte de publicare

ROM-urile Commodore 64 au încă proprietar. În arhiva serverului stau separat, în dosarul `roms`, și ajung la fiecare
vizitator care pornește un titlu de C64. Un site public are nevoie de acord pentru asta.

Până vine acordul, pune `RETROTECA_C64_ROMS=off` în `/etc/retroteca.env`, apoi `sudo systemctl restart retroteca`.
Site-ul rămâne cu ROM-uri libere: „Stele” și celelalte programe în cod mașină merg, iar la cele în BASIC și la dischete
apare o explicație. Setarea se păstrează la actualizări. Dosarul `/opt/retroteca/roms` se poate șterge.
