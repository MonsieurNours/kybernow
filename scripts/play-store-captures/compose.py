#!/usr/bin/env python3
"""Mise en scène des captures de la fiche Google Play de KyberNow Link.

Chaque capture brute (brand/play-store/source/app/<appareil>/<langue>/<n>.png, faite
par shoot.sh) est posée sur le fond de la marque, sous sa légende (legendes.md), dans
un cadre sombre sans marque d'appareil ; gabarit.html est rendu à la taille exacte
par Chrome sans interface, puis enregistré en PNG 24 bits (sans transparence).

    compose.py [--lang fr|en] [--device telephone|tablette-7|tablette-10|tv] [--only N]

Sortie : brand/play-store/<langue>/<appareil>/<n>-<nom>.png
"""
import argparse
import html
import os
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
SOURCE = REPO / "brand/play-store/source/app"
OUT = REPO / "brand/play-store"
CHROME = os.environ.get("KN_CHROME", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")

TABLET = [
    ("1", "session", "paysage"),
    ("2", "document", "paysage"),
    ("3", "dessin", "paysage"),
    ("4", "texte-net", "paysage"),
    ("5", "jeu", "paysage"),
    ("6", "profils", "paysage"),
    ("7", "accueil", "paysage"),
]
# Les écrans, dans l'ordre de la fiche : numéro, nom du fichier, orientation de la toile.
SHOTS = {
    "telephone": [
        ("1", "session", "paysage"),
        ("2", "manette-ecran", "paysage"),
        ("3", "barre", "paysage"),
        ("4", "accueil", "portrait"),
        ("5", "hors-de-chez-vous", "portrait"),
        ("6", "profils", "portrait"),
    ],
    "tablette-7": TABLET,
    "tablette-10": TABLET,
    "tv": [
        ("1", "accueil", "paysage"),
        ("2", "menu", "paysage"),
        ("3", "manettes", "paysage"),
        ("4", "reglages", "paysage"),
        ("5", "bureau-pointeur", "paysage"),
    ],
}
# Téléphone en 9:16 (ou 16:9 pour les sessions), tablettes en 16:9, téléviseur en 1920 × 1080.
CANVAS = {
    ("telephone", "portrait"): (1080, 1920),
    ("telephone", "paysage"): (1920, 1080),
    ("tablette-7", "paysage"): (1920, 1080),
    ("tablette-10", "paysage"): (2560, 1440),
    ("tv", "paysage"): (1920, 1080),
}
# Rayon des coins de l'écran, en part du petit côté de la capture (cadre générique, sans marque).
CORNER = {"telephone": 0.075, "tablette-7": 0.03, "tablette-10": 0.03, "tv": 0.0}
SECTION = {"telephone": "Téléphone", "tablette-7": "Tablette", "tablette-10": "Tablette", "tv": "Android TV"}


def captions():
    """{(section, n): {'fr': …, 'en': …}} lu dans legendes.md."""
    text = (HERE / "legendes.md").read_text()
    found = {}
    for title in set(SECTION.values()):
        block = text.split(f"### {title}\n", 1)[1].split("\n### ", 1)[0]
        for line in block.splitlines():
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            if len(cells) >= 3 and cells[0].isdigit():
                found[(title, cells[0])] = {"fr": cells[1], "en": cells[2]}
    return found


def render(html_text, size, out):
    w, h = size
    with tempfile.TemporaryDirectory() as tmp:
        page = Path(tmp) / "page.html"
        page.write_text(html_text)
        shot = Path(tmp) / "shot.png"
        subprocess.run([CHROME, "--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1",
                        "--allow-file-access-from-files", f"--window-size={w},{h}", f"--screenshot={shot}",
                        "--virtual-time-budget=3000", page.as_uri()],
                       check=True, capture_output=True)
        im = Image.open(shot).convert("RGB")
        if im.size != (w, h):
            sys.exit(f"{out} : {im.size} au lieu de {(w, h)}")
        out.parent.mkdir(parents=True, exist_ok=True)
        im.save(out, optimize=True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--lang", choices=["fr", "en"], action="append")
    ap.add_argument("--device", choices=list(SHOTS), action="append")
    ap.add_argument("--only")
    args = ap.parse_args()
    caps = captions()
    template = (HERE / "gabarit.html").read_text()
    fonts = REPO / "brand/v2/fonts"
    for lang in args.lang or ["fr", "en"]:
        for device in args.device or list(SHOTS):
            for n, name, orient in SHOTS[device]:
                if args.only and n != args.only:
                    continue
                raw = SOURCE / device / lang / f"{n}.png"
                if not raw.exists():
                    print(f"manque {raw.relative_to(REPO)}")
                    continue
                rw, rh = Image.open(raw).size
                cw, ch = CANVAS[(device, orient)]
                caption = caps[(SECTION[device], n)][lang]
                page = (template
                        .replace("{{W}}", str(cw)).replace("{{H}}", str(ch))
                        .replace("{{LANG}}", lang).replace("{{DEVICE}}", device).replace("{{ORIENT}}", orient)
                        .replace("{{RW}}", str(rw)).replace("{{RH}}", str(rh))
                        .replace("{{CORNER}}", str(CORNER[device]))
                        .replace("{{FONTS}}", fonts.as_uri())
                        .replace("{{SHOT}}", raw.as_uri())
                        .replace("{{CAPTION}}", html.escape(caption.rstrip("."))))
                out = OUT / lang / device / f"{n}-{name}.png"
                render(page, (cw, ch), out)
                print(f"{out.relative_to(REPO)}  {cw}×{ch}  « {caption} »")


if __name__ == "__main__":
    main()
