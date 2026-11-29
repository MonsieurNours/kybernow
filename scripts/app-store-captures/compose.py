#!/usr/bin/env python3
"""Mise en scène des captures de la fiche App Store de KyberNow Link.

Chaque capture brute de l'app (brand/app-store/source/app/<langue>/<appareil>/<n>.png)
est posée sur un fond aux couleurs de la marque, sous sa légende, lue dans
docs/app-store-fiche.md (section « Légendes des captures », colonnes Français
et English). Le gabarit est du HTML/CSS (gabarit.html), rendu à la taille exacte
exigée par Apple par Chrome sans interface, puis enregistré en PNG sans alpha.

    compose.py [--lang fr|en] [--device iphone|ipad|tv] [--only N]

Sortie : brand/app-store/<langue>/<appareil>/<n>-<nom>.png
"""
import argparse
import html
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
SOURCE = REPO / "brand/app-store/source/app"
OUT = REPO / "brand/app-store"
CHROME = os.environ.get("KN_CHROME", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")

# Les écrans, dans l'ordre de la fiche : nom du fichier et orientation de la toile.
# iPhone : 1320 × 2868 en portrait, 2868 × 1320 en paysage (les sessions) ;
# iPad : 2752 × 2064 (paysage) ; Apple TV : 3840 × 2160.
SHOTS = {
    "iphone": [
        ("1", "session", "paysage"),
        ("2", "ajout-code", "portrait"),
        ("3", "manette-ecran", "paysage"),
        ("4", "barre-pave", "paysage"),
        ("5", "accueil", "portrait"),
        ("6", "hors-de-chez-vous", "portrait"),
    ],
    "ipad": [
        ("1", "session", "paysage"),
        ("2", "document", "paysage"),
        ("3", "dessin", "paysage"),
        ("4", "texte-net", "paysage"),
        ("5", "jeu", "paysage"),
        ("6", "profils", "paysage"),
    ],
    "tv": [
        ("1", "accueil", "paysage"),
        ("2", "menu-statistiques", "paysage"),
        ("3", "manettes", "paysage"),
        ("4", "ajout-code", "paysage"),
        ("5", "reglages", "paysage"),
        ("6", "bureau-pointeur", "paysage"),
    ],
}
CANVAS = {
    ("iphone", "portrait"): (1320, 2868),
    ("iphone", "paysage"): (2868, 1320),
    ("ipad", "paysage"): (2752, 2064),
    ("tv", "paysage"): (3840, 2160),
}
# Rayon des coins de l'écran, en part du petit côté de la capture.
CORNER = {"iphone": 0.105, "ipad": 0.028, "tv": 0.0}
SECTION = {"iphone": "iPhone", "ipad": "iPad", "tv": "Apple TV"}


def captions():
    """{(appareil, n): {'fr': …, 'en': …}} lu dans le tableau de la fiche."""
    text = (REPO / "docs/app-store-fiche.md").read_text()
    part = text.split("## Légendes des captures", 1)[1].split("\n## ", 1)[0]
    found = {}
    for device, title in SECTION.items():
        block = part.split(f"### {title}\n", 1)[1].split("\n### ", 1)[0]
        for line in block.splitlines():
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            if len(cells) >= 3 and cells[0].isdigit():
                found[(device, cells[0])] = {"fr": cells[1], "en": cells[2]}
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
                raw = SOURCE / lang / device / f"{n}.png"
                if not raw.exists():
                    print(f"manque {raw.relative_to(REPO)}")
                    continue
                rw, rh = Image.open(raw).size
                cw, ch = CANVAS[(device, orient)]
                caption = caps[(device, n)][lang]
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
