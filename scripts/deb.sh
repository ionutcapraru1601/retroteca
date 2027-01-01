#!/bin/bash
# Kitul de Linux: un pachet .deb pentru Ubuntu 22.04+, Debian 12+ și sistemele făcute din ele, plus o arhivă pentru restul.
#   scripts/deb.sh <retroteca compilat pe Linux> <dosarul pentru rezultat>
# Programul se compilează pe cel mai vechi sistem susținut, cu: cargo build --release -p retroteca --features tauri/custom-protocol
set -euo pipefail
bin=$(realpath "$1"); out=$(realpath "$2"); root=$(cd "$(dirname "$0")/.." && pwd)
ver=$(grep -m1 '^version' "$root/Cargo.toml" | cut -d'"' -f2); w=$(mktemp -d); trap 'rm -rf "$w"' EXIT
licente() { # aceleași fișiere ca în scripts/licences.mjs, strânse de `npm run kit`
  install -d "$1"; install -m644 "$root"/kit/licente/*.txt "$1/"
}

# ---------- .deb ----------
d=$w/deb; doc=$d/usr/share/doc/retroteca
install -Dm755 "$bin" "$d/usr/bin/retroteca"
for s in 32 64 128; do install -Dm644 "$root/src-tauri/icons/${s}x${s}.png" "$d/usr/share/icons/hicolor/${s}x${s}/apps/retroteca.png"; done
install -Dm644 "$root/src-tauri/icons/128x128@2x.png" "$d/usr/share/icons/hicolor/256x256/apps/retroteca.png"
install -d "$d/usr/share/applications" "$doc" "$d/DEBIAN"
desktop() {
  cat <<D
[Desktop Entry]
Type=Application
Name=Retroteca
Comment=Retro games and programs, one click away
Comment[ro]=Jocuri și programe retro la un click
Comment[de]=Retro-Spiele und -Programme mit einem Klick
Comment[fr]=Jeux et programmes rétro en un clic
Comment[es]=Juegos y programas retro con un clic
Comment[zh_CN]=一键运行复古游戏和程序
Exec=$1 %f
Icon=$2
Categories=Game;Emulator;
StartupWMClass=retroteca
Terminal=false
$(grep '^MimeType=' "$root/src-tauri/retroteca.desktop")
D
}
desktop retroteca retroteca > "$d/usr/share/applications/retroteca.desktop"
licente "$doc/licente"
cp "$root/README.md" "$doc/CITESTE.md"
cat > "$doc/copyright" <<C
Retroteca, © programART Entertainment. Creat de Ionuț Căpraru.
Codul este sub licența GPL-3.0 (licente/retroteca.txt); sursa: https://github.com/ionutcapraru1601/retroteca
Componentele altor autori și licențele lor sunt în /usr/share/doc/retroteca/licente.
C
chmod -R u=rwX,go=rX "$d"
cat > "$d/DEBIAN/control" <<C
Package: retroteca
Version: $ver
Architecture: amd64
Maintainer: programART Entertainment <https://programart.ro>
Installed-Size: $(du -sk "$d/usr" | cut -f1)
Depends: libc6 (>= 2.35), libwebkit2gtk-4.1-0, libgtk-3-0t64 | libgtk-3-0, libdbus-1-3, xdg-utils
Recommends: gstreamer1.0-plugins-good, wine
Section: games
Priority: optional
Homepage: https://programart.ro
Description: Jocuri și programe retro la un click
 Pornește jocuri și programe pentru PC (286 - Pentium 4), ZX Spectrum și
 Commodore, cu setările făcute automat.
C
dpkg-deb --root-owner-group -Zxz --build "$d" "$out/Retroteca-$ver-linux-x64.deb" >/dev/null

# ---------- Arhiva, pentru Fedora, Arch și celelalte ----------
n=Retroteca-$ver-linux-x64; a=$w/$n
install -Dm755 "$bin" "$a/retroteca"; install -m644 "$root/src-tauri/icons/128x128@2x.png" "$a/retroteca.png"; cp "$root/README.md" "$a/CITESTE.md"; licente "$a/licente"
desktop @EXEC@ @ICON@ > "$a/retroteca.desktop"
cat > "$a/instaleaza.sh" <<'I'
#!/bin/sh
# Pune Retroteca în meniul de aplicații al utilizatorului. ./instaleaza.sh --scoate o scoate; jocurile și setările rămân.
set -e
aici=$(cd "$(dirname "$0")" && pwd); dest=${XDG_DATA_HOME:-$HOME/.local/share}; prog=$dest/retroteca-app; intrare=$dest/applications/retroteca.desktop
if [ "$1" = --scoate ]; then rm -rf "$prog" "$intrare"; echo "Retroteca a fost scoasă."; exit; fi
if ldd "$aici/retroteca" | grep "not found"; then
  echo "Lipsesc bibliotecile de mai sus. Instalează WebKitGTK 4.1 și rulează din nou:"
  echo "  Fedora:   sudo dnf install webkit2gtk4.1"
  echo "  Arch:     sudo pacman -S webkit2gtk-4.1"
  echo "  openSUSE: sudo zypper install libwebkit2gtk-4_1-0"
  exit 1
fi
mkdir -p "$prog" "$dest/applications"
cp -r "$aici/retroteca" "$aici/retroteca.png" "$aici/licente" "$aici/CITESTE.md" "$prog/"
sed "s|@EXEC@|\"$prog/retroteca\"|; s|@ICON@|$prog/retroteca.png|" "$aici/retroteca.desktop" > "$intrare"
update-desktop-database "$dest/applications" 2>/dev/null || true
echo "Gata. Retroteca este în meniul de aplicații."
I
chmod -R u=rwX,go=rX "$a"; chmod 755 "$a/instaleaza.sh" "$a/retroteca"
tar --owner=0 --group=0 -czf "$out/$n.tar.gz" -C "$w" "$n"
ls -la "$out/Retroteca-$ver-linux-x64.deb" "$out/$n.tar.gz"
