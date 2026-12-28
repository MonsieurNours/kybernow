#!/usr/bin/env python3
"""Met les cas de référence à la portée d'un moteur qui ne lit ni JSON, ni image,
et rend ses images brutes en PNG.

    python3 tools/bloc/prepare.py <références> <dossier>     écrit cas.txt et textures/*.rvba
    python3 tools/bloc/prepare.py --png <dossier>            *.rvba → *.png (960 × 600)

Une image brute : largeur et hauteur en 32 bits petit-boutiste, puis RVBA, alpha
non prémultiplié. Pillow."""
import json
import struct
import sys
from pathlib import Path

from PIL import Image

RACINE = Path(__file__).resolve().parents[2]
PRODUITS = RACINE / "brand/v3/produits"
W, H = 960, 600


def brute(src, dst):
    im = Image.open(src).convert("RGBA")
    dst.write_bytes(struct.pack("<II", *im.size) + im.tobytes())


def main():
    if sys.argv[1] == "--png":
        d = Path(sys.argv[2])
        for p in d.glob("*.rvba"):
            Image.frombytes("RGBA", (W, H), p.read_bytes()).convert("RGB").save(p.with_suffix(".png"), compress_level=1)
            p.unlink()
        return
    refs, d = Path(sys.argv[1]), Path(sys.argv[2])
    (d / "textures").mkdir(parents=True, exist_ok=True)
    lignes = []
    for c in json.loads((refs / "reference.json").read_text())["cas"]:
        v = c["valeurs"]
        forme = v.get("forme", "bloc")
        cote = v["s"] * H / (1 if forme == "stele" else 0.965)
        lignes.append(" ".join(str(x) for x in (
            c["nom"], int(not v.get("images", 0)), int(c["textures"] == 960), forme, v["teinte"], int(v["jour"]), v["x"] * W, v["y"] * H, cote,
            v["feu"], v["ouv"], int(v["vie"]), v.get("part", 1), int(v.get("fixe", 0)), int(v["fond"]), int(v.get("image", v["fond"])), v["voile"], *v["ptr"], v.get("lueur", 0))))
    (d / "cas.txt").write_text("\n".join(lignes) + "\n")
    brute(PRODUITS / "plongee/reference/entree.webp", d / "textures/entree.rvba")
    # Le nom du fichier : son chemin dans produits, « / » devenu « _ ». Les PNG, ceux que ces apps lisent.
    for f in [*(PRODUITS / "plongee/textures").glob("*/*.png"), *(PRODUITS / "plongee/images-png").glob("*.png"), *(PRODUITS / "stele").glob("d-*.png")]:
        brute(f, d / "textures" / (str(f.relative_to(PRODUITS).with_suffix("")).replace("/", "_") + ".rvba"))


if __name__ == "__main__":
    main()
