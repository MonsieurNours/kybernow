#!/usr/bin/env python3
"""Ressources du bloc et de la plongée (docs/plongee.md), depuis les rendus de
la maquette validée (docs/refonte-0.90/cristal/plongee et img), eux-mêmes sortis
de Blender (docs/refonte-0.90/blender).

    python3 brand/v3/tools/plongee.py      (Pillow requis)

Écrit dans brand/v3/produits/plongee :
  textures/960, textures/480   les six textures du moteur, en WebP et en PNG
  images                       le bloc en images, pour le repli et les petites tailles
  images-png                   les mêmes en PNG, les moitiés en 480 (sans les produits en volume)
  empreintes.json              empreinte de chaque entrée et de chaque sortie

Les cartes de déplacement (carte-x, carte-y) portent un nombre de 16 bits dans
deux octets : jamais de compression avec pertes, jamais d'interpolation, ni au
changement de taille (un pixel sur deux est gardé tel quel) ni à la lecture.
Les PNG sont pour les apps en Rust, qui ne lisent pas le WebP.
"""
import hashlib
import json
import shutil
from pathlib import Path

from PIL import Image

V3 = Path(__file__).resolve().parents[1]
CRISTAL = V3.parents[1] / "docs/refonte-0.90/cristal"
OUT = V3 / "produits/plongee"
DOSSIERS = ("textures", "images", "images-png")
CARTES = ["carte-x", "carte-y"]
TEXTURES = CARTES + ["g-cle", "d-cle", "lumiere", "facettes"]
IMAGES = [f"{m}-{t}" for t in ("nuit", "jour") for m in ("g", "d-eteint", "d-spectre", "d-glacier", "p-eteint", "p-spectre", "p-glacier")] + \
    ["sol-spectre", "sol-glacier"] + [f"m-{m}-{t}" for m in ("gauche", "droite", "deux", "aucune") for t in ("spectre", "glacier")]


def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()[:16]


def reduit(im):
    """Moitié de la taille, sans frange : les couleurs sont pesées par l'opacité."""
    if im.mode == "RGBA":
        return im.convert("RGBa").resize((im.width // 2, im.height // 2), Image.LANCZOS).convert("RGBA")
    return im.resize((im.width // 2, im.height // 2), Image.LANCZOS)


def main():
    for d in DOSSIERS:
        shutil.rmtree(OUT / d, ignore_errors=True)
    for d in ("textures/960", "textures/480", "images", "images-png"):
        (OUT / d).mkdir(parents=True)
    for n in TEXTURES:
        src = CRISTAL / "plongee" / f"{n}.webp"
        im = Image.open(src)
        im.load()
        assert im.size == (960, 960), src
        shutil.copyfile(src, OUT / f"textures/960/{n}.webp")
        im.save(OUT / f"textures/960/{n}.png", optimize=True)
        if n in CARTES:
            petit = im.crop((0, 0, 960, 960)).resize((480, 480), Image.NEAREST)
            petit.save(OUT / f"textures/480/{n}.webp", lossless=True, quality=100, method=6)
            assert Image.open(OUT / f"textures/480/{n}.webp").convert("RGB").tobytes() == petit.convert("RGB").tobytes(), "carte abîmée"
        else:
            petit = reduit(im)
            petit.save(OUT / f"textures/480/{n}.webp", quality=90, alpha_quality=100, method=6)
        petit.save(OUT / f"textures/480/{n}.png", optimize=True)
    for n in IMAGES:
        shutil.copyfile(CRISTAL / "img" / f"{n}.webp", OUT / f"images/{n}.webp")
        if not n.startswith("m-"):
            im = Image.open(CRISTAL / "img" / f"{n}.webp").convert("RGBA")
            (reduit(im) if im.width == 960 else im).save(OUT / f"images-png/{n}.png", optimize=True)
    entrees = {f"plongee/{n}.webp": sha(CRISTAL / f"plongee/{n}.webp") for n in TEXTURES} | {f"img/{n}.webp": sha(CRISTAL / f"img/{n}.webp") for n in IMAGES}
    images = {str(p.relative_to(OUT)): sha(p) for d in DOSSIERS for p in sorted((OUT / d).rglob("*")) if p.is_file()}
    (OUT / "empreintes.json").write_text(json.dumps({"outil": sha(Path(__file__)), "entrees": entrees, "images": images}, indent=1) + "\n")
    for d in ("textures/960", "textures/480", "images", "images-png"):
        for ext in ("webp", "png"):
            t = sum(p.stat().st_size for p in (OUT / d).glob(f"*.{ext}"))
            if t:
                print(f"{d} {ext} : {t / 1024:.0f} Ko")


if __name__ == "__main__":
    main()
