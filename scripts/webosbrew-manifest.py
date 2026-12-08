#!/usr/bin/env python3
"""Manifeste Homebrew Channel (webosbrew) de l'app webOS, publié avec chaque version.

    webosbrew-manifest.py IPK VERSION TAG DEPOT SORTIE

Homebrew Channel lit le fichier packages/fr.leslignesclaires.kybernow.yml du dépôt
webosbrew/apps-repo (copie dans apps/webos/webosbrew/), qui pointe vers
https://github.com/DEPOT/releases/latest/download/fr.leslignesclaires.kybernow.manifest.json :
la dernière version stable (GitHub ne compte pas les bêtas dans « latest »). Ce
manifeste donne la version, l'IPK (lien absolu vers la release TAG, pour qu'un
téléchargement commencé juste avant une nouvelle version garde le bon fichier),
sa taille et son SHA-256. Même format que webosbrew-toolbox-gen-manifest.
"""
import hashlib
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
APPINFO = os.path.join(ROOT, "apps", "webos", "webos", "appinfo.json")


def main():
    if len(sys.argv) != 6:
        sys.exit(__doc__)
    ipk, version, tag, depot, sortie = sys.argv[1:]
    info = json.load(open(APPINFO, encoding="utf-8"))
    h = hashlib.sha256()
    with open(ipk, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    raw = f"https://raw.githubusercontent.com/{depot}/main/apps/webos/webos"
    manifeste = {
        "id": info["id"],
        "version": version,
        "type": info["type"],
        "title": info["title"],
        "appDescription": "Your computer on this TV",
        "iconUri": f"{raw}/icon-large.png",
        "sourceUrl": f"https://github.com/{depot}",
        "rootRequired": False,
        "ipkUrl": f"https://github.com/{depot}/releases/download/{tag}/{os.path.basename(ipk)}",
        "ipkHash": {"sha256": h.hexdigest()},
        "ipkSize": os.path.getsize(ipk),
    }
    with open(sortie, "w", encoding="utf-8") as f:
        json.dump(manifeste, f, indent=2, ensure_ascii=False)
        f.write("\n")


if __name__ == "__main__":
    main()
