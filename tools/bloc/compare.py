#!/usr/bin/env python3
"""Compare des rendus du bloc à leurs références (docs/plongee.md, « Comparer »).

    python3 tools/bloc/compare.py <références> <rendus> [--planche sortie.png] [--seuil 2] [cas…]

Pour chaque cas : l'écart moyen (niveaux sur 255), la part de pixels à plus de
12 niveaux, et la zone de 32 pixels la plus éloignée. Le seuil d'écart moyen
est celui du contrat : 2 niveaux, le prix de la compression des références (0,7
à 1,3) et du grain (0,4). Une zone à plus de 10 niveaux de moyenne dit qu'une
forme est décalée, ce que la moyenne de l'image cacherait. Un filet d'un pixel le
long de la coupe échappe aux deux : « coupe » est le pire segment de 64 pixels à
45°, moyenné sur trois droites voisines pour laisser passer le lissage, au plus
26 (un bon rendu va jusqu'à 24, celui au filet gris de la première version dépassait 41). Code 1 si un cas dépasse. Pillow et NumPy."""
import argparse
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

ZONE, ZONE_MAX = 32, 10.0
COUPE = 64


def coupe(r, v):
    """Le pire segment parallèle à la coupe. L'écart garde son signe : un filet gris reste, un bord lissé autrement s'annule."""
    d = np.asarray(v, np.float32) - np.asarray(r, np.float32)
    h, w, _ = d.shape
    y = np.arange(h)[:, None]
    # Chaque ligne décalée de son rang : les droites x + y = k deviennent des colonnes.
    t = np.zeros((h, w + h, 3), np.float32)
    t[y, np.arange(w)[None] + y] = d
    t = np.cumsum(np.pad(t, ((1, 0), (1, 1), (0, 0))), 0)
    s = (t[COUPE:] - t[:-COUPE]) / COUPE
    s = (s[:, :-2] + s[:, 1:-1] + s[:, 2:]) / 3
    return float(np.abs(s).max())


def lis(d, n):
    for ext in ("png", "webp"):
        if (d / f"{n}.{ext}").exists():
            return Image.open(d / f"{n}.{ext}").convert("RGB")
    return None


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("references", type=Path)
    a.add_argument("rendus", type=Path)
    a.add_argument("cas", nargs="*")
    a.add_argument("--planche", type=Path)
    a.add_argument("--seuil", type=float, default=2.0)
    a.add_argument("--coupe", type=float, default=26.0)
    a.add_argument("--detail", action="store_true", help="une ligne par cas, même dans le seuil")
    o = a.parse_args()
    cas = o.cas or sorted({p.stem for p in o.references.iterdir() if p.suffix in (".png", ".webp") and p.stem != "entree"})
    lignes, mauvais = [], []
    for n in cas:
        r, v = lis(o.references, n), lis(o.rendus, n)
        if v is None or r.size != v.size:
            mauvais.append(n)
            print(f"{n:26} ABSENT" if v is None else f"{n:26} {v.size} au lieu de {r.size}")
            continue
        d = np.abs(np.asarray(r, np.float32) - np.asarray(v, np.float32)).mean(2)
        h, w = (x // ZONE * ZONE for x in d.shape)
        z = d[:h, :w].reshape(h // ZONE, ZONE, w // ZONE, ZONE).mean((1, 3))
        zy, zx = np.unravel_index(z.argmax(), z.shape)
        c = coupe(r, v)
        ok = d.mean() <= o.seuil and z.max() <= ZONE_MAX and c <= o.coupe
        if o.detail or not ok:
            print(f"{n:26} écart {d.mean():5.2f}   au-delà de 12 : {(d > 12).mean() * 100:5.2f} %   pire zone {z.max():5.2f} en ({zx * ZONE}, {zy * ZONE})   coupe {c:5.1f}   {'' if ok else 'TROP LOIN'}")
        if not ok:
            mauvais.append(n)
        lignes.append((n, r, v, d))
    if o.planche and lignes:
        L, H = 384, 240
        im = Image.new("RGB", (L * 3 + 40, (H + 26) * len(lignes) + 10), "#15191E")
        t = ImageDraw.Draw(im)
        for i, (n, r, v, d) in enumerate(lignes):
            y = 10 + i * (H + 26)
            t.text((10, y), f"{n} : référence, rendu, écart x 8 (moyenne {d.mean():.2f})", fill="#C2CED3")
            for k, x in enumerate((r, v, Image.fromarray(np.clip(d * 8, 0, 255).astype(np.uint8)).convert("RGB"))):
                im.paste(x.resize((L, H), Image.LANCZOS), (10 + k * (L + 10), y + 14))
        im.save(o.planche)
    if lignes:
        m = [d.mean() for *_, d in lignes]
        print(f"{len(lignes)} cas, écart moyen de {min(m):.2f} à {max(m):.2f} : " + ("tout est dans le seuil" if not mauvais else f"hors seuil, {', '.join(mauvais)}"))
    return 1 if mauvais else 0


if __name__ == "__main__":
    sys.exit(main())
