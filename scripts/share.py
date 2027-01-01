"""Imaginile 1200 x 630 care apar când linkul unui joc este trimis pe Facebook, WhatsApp și altele.

Rulare: python scripts/share.py   (cere Pillow)
Pentru fiecare joc din catalog: coperta în dreapta, numele și calculatorul în stânga.
Dacă există catalog/src/<fișierul copertei fără extensie>-lat.jpg, acela devine fundalul întreg.
"""
import json
from pathlib import Path
from PIL import Image, ImageDraw, ImageEnhance, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
FILES, SRC = ROOT / "catalog/files", ROOT / "catalog/src"
FONTS = ROOT / "ui/vendor/fonts"
W, H = 1200, 630
MACHINE = {"zx48": "ZX Spectrum 48K", "zx128": "ZX Spectrum 128K", "c64": "Commodore 64", "x16": "Commander X16"}
INK, SOFT, GOLD = "#FFFFFF", "#C9D2E3", "#FFD23F"


def font(size, weight=700):
    # Literele cu diacritice sunt în fișierul latin-ext, celelalte în latin.
    return [ImageFont.truetype(str(FONTS / f"inter-{s}-{weight}-normal.woff2"), size) for s in ("latin", "latin-ext")]


def text(d, xy, s, fs, fill):
    x, y = xy
    for c in s:
        f = fs[1] if 0x100 <= ord(c) < 0x250 else fs[0]
        d.text((x, y), c, font=f, fill=fill, anchor="ls")
        x += f.getlength(c)
    return x


def width(s, fs):
    return sum((fs[1] if 0x100 <= ord(c) < 0x250 else fs[0]).getlength(c) for c in s)


def lines(s, fs, room):
    out = [""]
    for w in s.split():
        t = (out[-1] + " " + w).strip()
        if width(t, fs) <= room:
            out[-1] = t
        else:
            out.append(w)
    return [x for x in out if x]


def fill(im):
    k = max(W / im.width, H / im.height)
    im = im.resize((round(im.width * k), round(im.height * k)), Image.LANCZOS)
    x, y = (im.width - W) // 2, (im.height - H) // 2
    return im.crop((x, y, x + W, y + H))


def shade(im, strength):
    """Stânga mai întunecată, ca textul să se citească."""
    g = Image.linear_gradient("L").rotate(-90, expand=True).resize((W, H))
    return Image.composite(Image.new("RGB", (W, H), "#07090F"), im, g.point(lambda v: min(235, int(v * strength))))


def card(name, sub, cover, wide):
    if wide:
        im = shade(fill(Image.open(wide).convert("RGB")), 1.25)
        room = 620
    else:
        c = Image.open(cover).convert("RGB")
        im = shade(ImageEnhance.Brightness(fill(c).filter(ImageFilter.GaussianBlur(26))).enhance(0.5), 0.9)
        c = c.resize((390, 520), Image.LANCZOS)
        im.paste(Image.new("RGB", (398, 528), "#FFFFFF"), (W - 60 - 398, 51))
        im.paste(c, (W - 60 - 394, 55))
        room = 620
    d = ImageDraw.Draw(im)
    size = 104
    while size > 52 and (len(lines(name, font(size), room)) > 2 or max(width(x, font(size)) for x in lines(name, font(size), room)) > room):
        size -= 4
    fs, y = font(size), 250
    for x in lines(name, fs, room):
        text(d, (64, y), x, fs, INK)
        y += round(size * 1.08)
    text(d, (64, y - size // 3 + 4), sub, font(36, 500), SOFT)
    for i, c in enumerate(("#35D6F2", "#2F6BFF", "#FFD23F", "#FF8A2A", "#F0402E")):
        d.rectangle((64, 500 + i * 6, 264, 503 + i * 6), fill=c)
    text(d, (64, 578), "retroteca.retrolab.ro", font(32, 600), GOLD)
    return im


if __name__ == "__main__":
    for i in json.loads((ROOT / "catalog/catalog.json").read_text("utf8")):
        cover = FILES / i["cover"]
        wide = SRC / (cover.stem + "-lat.jpg")
        sub = " · ".join(str(x) for x in (MACHINE.get(i["machine"], i["machine"]), i["year"]) if x)
        out = FILES / f"{i['id']}-share.jpg"
        card(i["name"], sub, cover, wide if wide.exists() else None).save(out, quality=86, optimize=True)
        print(out.name, out.stat().st_size)
    # Prima pagină și pagina aplicației.
    room = ROOT / "catalog/src/camera.jpg"
    card("Retroteca", "Jocurile copilăriei, cu un singur clic", None, room).save(ROOT / "ui/art/share.jpg", quality=86, optimize=True)
    print("share.jpg")
