#!/usr/bin/env python3
"""Icône, image de présentation et bannière Android TV de la fiche Google Play.

Même dessin que l'icône et la bannière de l'app (apps/android/scripts/app-icon.py,
qui reprend apps/tvos/scripts/app-icon.py) : l'encre, la lueur Spectre, la couture,
le symbole et son néon ; le nom et « LINK » comme le Top Shelf de l'Apple TV.

  - icon-512.png : 512 × 512, PNG 32 bits (Google Play arrondit lui-même les coins) ;
  - feature-graphic.png : 1024 × 500, le logo et une phrase courte (FR et EN) ;
  - tv-banner.png : 1280 × 720, la bannière du lanceur (@drawable/tv_banner) en grand.

    graphics.py    → brand/play-store/<fr|en>/
"""
import pathlib
import sys

from PIL import ImageDraw, ImageFont

here = pathlib.Path(__file__).resolve().parent
repo = here.parents[1]
tvos = repo / "apps/tvos/scripts/app-icon.py"
source = tvos.read_text(encoding="utf-8").split("# --- Catalogue")[0]
d = {"__file__": str(tvos)}
exec(compile(source, str(tvos), "exec"), d)
back, mark, wordmark, signature, geo, Image = d["back"], d["mark"], d["wordmark"], d["signature"], d["geo"], d["Image"]

FONT = repo / "brand/v2/fonts/Archivo-wdth-wght.ttf"
TAGLINE = {"fr": "Votre ordinateur sur tous vos appareils", "en": "Your computer on all your devices"}
OUT = repo / "brand/play-store"


def lockup(img, w, h, side, cap, cx, cy):
    """Le symbole, puis le nom et « LINK » à sa droite, centrés en (cx, cy)."""
    gap = side * 0.18
    total = side + gap + geo["wordmark"]["width"] * cap / geo["wordmark"]["cap"]
    x0 = cx - total / 2
    img = Image.alpha_composite(img, mark(w, h, side, x0 + side / 2, cy))
    img = Image.alpha_composite(img, wordmark(w, h, cap, x0 + side + gap, cy + cap / 2))
    return Image.alpha_composite(img, signature(w, h, cap, x0 + side + gap, cy + cap / 2))


def font(size, weight=600, width=118):
    f = ImageFont.truetype(str(FONT), size)
    try:
        f.set_variation_by_axes([width, weight])
    except Exception:
        pass
    return f


def save(img, path, alpha=False):
    path.parent.mkdir(parents=True, exist_ok=True)
    img = img if alpha else img.convert("RGB")
    img.save(path, optimize=True)
    print(path.relative_to(repo), img.size, img.mode, f"{path.stat().st_size // 1024} Ko")


for lang in ("fr", "en"):
    out = OUT / lang
    # Icône : le symbole à 58 % du côté, comme dans le cercle sûr de l'icône adaptative.
    s = 512
    save(Image.alpha_composite(back(s, s), mark(s, s, s * 0.58, s / 2, s / 2)), out / "icon-512.png", alpha=True)

    # Bannière Android TV : celle de l'app, à 1280 × 720.
    w, h = 1280, 720
    save(Image.alpha_composite(back(w, h), mark(w, h, h * 0.56, w / 2, h / 2)), out / "tv-banner.png")

    # Image de présentation : le logo au centre, une phrase dessous ; le texte reste loin des 20 %.
    w, h = 1024, 500
    img = lockup(back(w, h), w, h, side=h * 0.30, cap=h * 0.115, cx=w / 2, cy=h * 0.44)
    draw = ImageDraw.Draw(img)
    f = font(30, weight=500, width=100)
    text = TAGLINE[lang]
    tw = draw.textlength(text, font=f)
    draw.text(((w - tw) / 2, h * 0.70), text, font=f, fill=(0xC9, 0xD3, 0xE0, 255))
    save(img, out / "feature-graphic.png")
