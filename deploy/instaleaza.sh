#!/bin/bash
# Pune Retroteca web pe un server cu Debian sau Ubuntu, ori o aduce la zi.
#   sudo ./instaleaza.sh retroteca.exemplu.ro bbs.exemplu.ro NumeleTau
#   ./instaleaza.sh --proba retroteca.exemplu.ro bbs.exemplu.ro NumeleTau    arată ce ar face, fără să schimbe nimic
set -euo pipefail

proba=; [ "${1:-}" = --proba ] && { proba=1; shift; }
site=${1:-}; bbs=${2:-$site}; gazda=${3:-}
aici=$(cd "$(dirname "$0")" && pwd)
[ -x "$aici/retroteca-server" ] || aici=$(dirname "$aici")

spune() { printf '\n• %s\n' "$*"; }
opreste() { echo "Eroare: $*" >&2; exit 1; }
[[ $site =~ ^[a-z0-9.-]+\.[a-z]+$ && $bbs =~ ^[a-z0-9.-]+$ ]] || opreste "scrie adresa site-ului, de pildă: sudo ./instaleaza.sh retroteca.exemplu.ro bbs.exemplu.ro NumeleTau"
[[ -z $gazda || $gazda =~ ^[A-Za-z0-9_-]{2,20}$ ]] || opreste "numele gazdei are litere, cifre, - și _"
[ -x "$aici/retroteca-server" ] || opreste "nu găsesc retroteca-server lângă acest fișier"
[ "$aici" != /opt/retroteca ] || opreste "despachetează arhiva în alt loc decât /opt/retroteca, de pildă în dosarul tău"
"$aici/retroteca-server" --version >/dev/null 2>&1 || opreste "programul nu pornește pe acest server: $("$aici/retroteca-server" --version 2>&1 | head -1)"

if [ -n "$proba" ]; then
  R=$(mktemp -d); fa() { echo "  ar rula: $*"; }
  spune "Probă: fișierele de configurare sunt scrise în $R"
else
  [ "$(id -u)" = 0 ] || opreste "rulează cu sudo"
  R=; fa() { "$@"; }
fi
mkdir -p "$R/etc/systemd/system" "$R/opt/retroteca"

spune "Programul, în /opt/retroteca"
id retroteca >/dev/null 2>&1 || fa useradd --system --home-dir /var/lib/retroteca --shell /usr/sbin/nologin retroteca
fa systemctl stop retroteca 2>/dev/null || true
for f in retroteca-server ui catalog roms licente docs CITESTE.md; do
  [ -e "$aici/$f" ] || continue
  fa rm -rf "/opt/retroteca/$f"
  fa cp -r "$aici/$f" "/opt/retroteca/$f"
done
fa chown -R root:root /opt/retroteca

# La o actualizare, setările existente rămân neatinse.
if [ ! -f "$R/etc/retroteca.env" ]; then
  spune "Setările, în /etc/retroteca.env"
  ( umask 077; cat > "$R/etc/retroteca.env" <<ENV
RETROTECA_HTTP=127.0.0.1:8080
RETROTECA_BBS=0.0.0.0:23,0.0.0.0:6400
RETROTECA_BBS_HOST=$bbs:6400
RETROTECA_URL=https://$site
RETROTECA_DATA=/var/lib/retroteca
RETROTECA_UI=/opt/retroteca/ui
RETROTECA_CATALOG=/opt/retroteca/catalog
RETROTECA_C64_ROMS=/opt/retroteca/roms
RETROTECA_PROXY=1
RETROTECA_HTTPS=1
RETROTECA_ADMINS=$gazda
RETROTECA_SSO_SECRET=$(od -An -tx1 -N32 /dev/urandom | tr -d ' \n')
ENV
  )
  # Portul 23 poate fi luat de alt program; rămâne atunci numai 6400.
  if command -v ss >/dev/null && ss -Hltn 'sport = :23' | grep -q .; then sed -i 's/0.0.0.0:23,//' "$R/etc/retroteca.env"; fi
fi

# Setări apărute mai târziu: o instalare veche le primește la prima actualizare.
if [ -z "$proba" ] && ! grep -q '^RETROTECA_URL=' "$R/etc/retroteca.env"; then echo "RETROTECA_URL=https://$site" >> "$R/etc/retroteca.env"; fi
if [ -z "$proba" ] && ! grep -q '^RETROTECA_C64_ROMS=' "$R/etc/retroteca.env"; then echo 'RETROTECA_C64_ROMS=/opt/retroteca/roms' >> "$R/etc/retroteca.env"; fi

spune "Pornirea odată cu serverul"
cat > "$R/etc/systemd/system/retroteca.service" <<'UNIT'
[Unit]
Description=Retroteca web si BBS Retrolab
After=network-online.target
Wants=network-online.target

[Service]
User=retroteca
EnvironmentFile=/etc/retroteca.env
ExecStart=/opt/retroteca/retroteca-server
StateDirectory=retroteca
StateDirectoryMode=0700
WorkingDirectory=/var/lib/retroteca
Restart=always
RestartSec=3
AmbientCapabilities=CAP_NET_BIND_SERVICE
CapabilityBoundingSet=CAP_NET_BIND_SERVICE
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=yes
PrivateTmp=yes
PrivateDevices=yes
ProtectKernelTunables=yes
ProtectKernelModules=yes
ProtectControlGroups=yes
RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX
LockPersonality=yes
MemoryMax=1G

[Install]
WantedBy=multi-user.target
UNIT
fa systemctl daemon-reload
fa systemctl enable --now retroteca

spune "Copia de siguranță, în fiecare noapte, în /var/backups/retroteca"
fa install -D -m755 "$aici/deploy/retroteca-copie" /usr/local/sbin/retroteca-copie
cat > "$R/etc/systemd/system/retroteca-copie.service" <<'UNIT'
[Unit]
Description=Copia de siguranta Retroteca

[Service]
Type=oneshot
ExecStart=/usr/local/sbin/retroteca-copie
Nice=19
IOSchedulingClass=idle
UNIT
cat > "$R/etc/systemd/system/retroteca-copie.timer" <<'UNIT'
[Unit]
Description=Copia de siguranta Retroteca, in fiecare noapte

[Timer]
OnCalendar=*-*-* 03:30 Europe/Bucharest
RandomizedDelaySec=10m
Persistent=true

[Install]
WantedBy=timers.target
UNIT
command -v python3 >/dev/null || spune "Copia are nevoie de python3: apt install -y python3"
fa systemctl daemon-reload
fa systemctl enable --now retroteca-copie.timer

if [ -n "$proba" ] || [ -d /etc/nginx ]; then
  conf=/etc/nginx/conf.d/retroteca.conf
  if [ -f "$R$conf" ]; then
    spune "nginx este deja configurat în $conf; îl las neschimbat"
  else
    spune "nginx, în $conf"
    mkdir -p "$R/etc/nginx/conf.d"
    cat > "$R$conf" <<NGINX
server {
    listen 80;
    listen [::]:80;
    server_name $site;
    client_max_body_size 17m;
    # Programele jocurilor ajung la vizitator cam de trei ori mai mici. Răspunsurile cu datele conturilor nu se comprimă.
    gzip on;
    gzip_proxied any;
    gzip_vary on;
    gzip_comp_level 5;
    gzip_min_length 1024;
    gzip_types application/wasm text/javascript application/javascript text/css image/svg+xml;
    # Kiturile aplicației, puse de mână în /srv/retroteca-kituri; adresele lor sunt în catalog/release.json.
    location = /descarca/ { return 302 /aplicatia; }
    location /descarca/ {
        alias /srv/retroteca-kituri/;
        add_header Cache-Control "public, max-age=3600";
        add_header X-Content-Type-Options nosniff;
    }
    location / {
        proxy_pass http://127.0.0.1:8080;
        proxy_set_header Host \$host;
        # O singură adresă, cea reală: de ea depind contorul de vizite și limitele de încercări.
        proxy_set_header X-Forwarded-For \$remote_addr;
        # BBS-ul din browser folosește WebSocket.
        proxy_http_version 1.1;
        proxy_set_header Upgrade \$http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_read_timeout 1h;
    }
}
NGINX
    # Cine scrie adresa BBS-ului în browser ajunge la BBS-ul din pagină.
    [ "$bbs" = "$site" ] || cat >> "$R$conf" <<NGINX

server {
    listen 80;
    listen [::]:80;
    server_name $bbs;
    location / {
        return 302 \$scheme://$site/#bbs;
    }
}
NGINX
    if [ -z "$proba" ] && ! nginx -t; then rm -f "$conf"; opreste "nginx refuză configurarea; am scos fișierul $conf"; fi
    fa systemctl reload nginx
  fi
else
  spune "Nu găsesc nginx. Instalează-l cu: apt update && apt install -y nginx certbot python3-certbot-nginx, apoi rulează din nou acest fișier"
fi

if command -v ufw >/dev/null && { [ -n "$proba" ] || ufw status | grep -q '^Status: active'; }; then
  spune "Deschid în firewall porturile site-ului și ale BBS-ului"
  for port in 80 443 23 6400; do fa ufw allow $port/tcp; done
fi

nume="-d $site"; [ "$bbs" = "$site" ] || nume="$nume -d $bbs"
spune "Gata. La prima instalare mai rămân:"
cat <<FINAL
  1. La furnizorul domeniului: $site și $bbs trimise către adresa acestui server.
  2. Certificatul HTTPS:  certbot --nginx $nume
     Fără el intrarea în cont nu merge, fiindcă sesiunea se trimite numai prin HTTPS.
  3. În panoul furnizorului de server: porturile 80, 443, 23 și 6400 deschise.
  4. Fă-ți contul ${gazda:-de gazdă} pe https://$site înainte să dai adresa altora: drepturile merg după nume.

  BBS-ul răspunde la:  telnet $bbs 6400   sau   ATDT $bbs:6400
  Jurnalul:            journalctl -u retroteca -f
  Copie de siguranță:  în fiecare noapte, în /var/backups/retroteca; acum: sudo retroteca-copie
FINAL
