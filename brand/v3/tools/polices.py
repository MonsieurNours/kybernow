#!/usr/bin/env python3
"""Polices à graisse et largeur fixes pour les apps qui ne lisent pas les axes
variables (Linux, Raspberry Pi, téléviseurs LG : fontdue), depuis brand/v3/fonts :
une par style de brand/v3/source/jetons.json, réduite aux caractères utiles.

    python3 -m venv /tmp/polices && /tmp/polices/bin/pip install "fonttools==4.61.1"
    /tmp/polices/bin/python brand/v3/tools/polices.py

Écrit brand/v3/produits/polices : `<famille>-<graisse>-<largeur>.ttf`, et leurs
empreintes. Les caractères : latin, ponctuation, flèches, et tous ceux des
textes de la 0.90 (apps/core/src/i18n/ecrans) ; ceux que la police n'a pas sont
listés dans `empreintes.json` (`absents`), l'app doit les dessiner autrement.
L'espace fine insécable (U+202F) en est : l'app écrit U+2009 à sa place, après
avoir coupé ses lignes. Les chiffres sont ceux de même largeur (`tnum`).
"""
import hashlib
import json
import sys
from pathlib import Path

import fontTools
from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

VERSION = "4.61.1"
V3 = Path(__file__).resolve().parents[1]
ECRANS = V3.parents[1] / "apps/core/src/i18n/ecrans"
OUT = V3 / "produits/polices"
COURT = {"text": "archivo", "mono": "martian"}
# Hors des styles : le nom d'une app ou d'un ordinateur mis en avant (680, largeur 112).
EN_PLUS = [("text", 680, 112)]

LATIN = "".join(map(chr, [*range(0x20, 0x7F), *range(0xA0, 0x180)])) + "‘’“”‹›«»–—…•·×÷−→←↑↓≈≤≥°€™ŒœŸ✓\u2009\u202f\u2011"


def sha(b):
    return hashlib.sha256(b).hexdigest()[:16]


def textes(o):
    return "".join(textes(v) if isinstance(v, dict) else v for v in o.values())


def chiffres_fixes(font):
    """Les chiffres de même largeur (option `tnum`) deviennent les chiffres de la police : fontdue n'applique pas les options."""
    gsub = font["GSUB"].table
    vus = {i for f in gsub.FeatureList.FeatureRecord if f.FeatureTag == "tnum" for i in f.Feature.LookupListIndex}
    change = {}
    for i in vus:
        for st in gsub.LookupList.Lookup[i].SubTable:
            change.update(getattr(getattr(st, "ExtSubTable", st), "mapping", {}))
    for table in font["cmap"].tables:
        for c in range(0x30, 0x3A):
            if c in table.cmap:
                table.cmap[c] = change.get(table.cmap[c], table.cmap[c])


def main():
    if fontTools.version != VERSION:
        sys.exit(f"fontTools {VERSION} attendu (ici {fontTools.version}) : les fichiers produits en dépendent")
    J = json.loads((V3 / "source/jetons.json").read_text(encoding="utf-8"))
    utiles = set(LATIN)
    for f in sorted(ECRANS.glob("*.??.json")):
        utiles |= set(textes(json.loads(f.read_text(encoding="utf-8"))))
    utiles -= set("\n\t")
    voulues = sorted({(s["font"], s["weight"], s["width"]) for k, s in J["styles"].items() if k != "$comment"} | set(EN_PLUS))
    OUT.mkdir(parents=True, exist_ok=True)
    for p in OUT.iterdir():
        p.unlink()
    sorties, absents = {}, {}
    for famille, graisse, largeur in voulues:
        src = V3 / "fonts" / f"{J['fonts'][famille]['file']}.ttf"
        font = TTFont(src, recalcTimestamp=False)
        absents[COURT[famille]] = "".join(sorted(utiles - set(map(chr, font.getBestCmap()))))
        inst = instantiateVariableFont(font, {"wght": graisse, "wdth": largeur})
        chiffres_fixes(inst)
        opts = Options()
        opts.layout_features = ["kern", "liga", "tnum", "lnum"]
        opts.name_IDs = ["*"]
        sub = Subsetter(opts)
        sub.populate(text="".join(sorted(utiles)))
        sub.subset(inst)
        nom = f"{COURT[famille]}-{graisse}-{largeur}.ttf"
        inst.save(OUT / nom)
        sorties[nom] = sha((OUT / nom).read_bytes())
        print(f"{nom} : {(OUT / nom).stat().st_size // 1024} Ko")
    for p in sorted((V3 / "fonts").glob("OFL-*.txt")):
        (OUT / p.name).write_bytes(p.read_bytes())
        sorties[p.name] = sha(p.read_bytes())
    entrees = {"fonttools": VERSION, "outil": sha(Path(__file__).read_bytes()), "styles": [list(v) for v in voulues], "caracteres": sha("".join(sorted(utiles)).encode()),
               **{p.name: sha(p.read_bytes()) for p in sorted((V3 / "fonts").glob("*.ttf"))}}
    (OUT / "empreintes.json").write_text(json.dumps({"entrees": entrees, "absents": absents, "images": sorties}, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    print("absents :", absents)


if __name__ == "__main__":
    main()
