#!/usr/bin/env python3
"""Masque, dans des fichiers à publier, le dossier personnel de qui les a construits.

    scripts/chemins-neutres.py <fichier ou dossier> …

Le code compilé (Rust, C, module web) garde dans ses messages d'erreur le chemin de ses sources, avec
le nom du compte de ce poste. Le nom est remplacé par autant de tirets : aucune taille ne change, aucune
adresse ne bouge, et le message dit encore quel fichier. À passer AVANT la signature : un programme déjà
signé et qu'on ne signe plus ensuite ne doit pas être donné ici.
"""
import os
import sys


def masque(chemin: str, cherche: bytes, mis: bytes) -> int:
    with open(chemin, "rb") as f:
        avant = f.read()
    n = avant.count(cherche)
    if n:
        etat = os.stat(chemin)
        # Un fichier neuf, jamais réécrit en place : un programme ouvert garderait des pages mêlées.
        neuf = chemin + ".neutre"
        with open(neuf, "wb") as f:
            f.write(avant.replace(cherche, mis))
        os.chmod(neuf, etat.st_mode)
        os.utime(neuf, ns=(etat.st_atime_ns, etat.st_mtime_ns))
        os.replace(neuf, chemin)
    return n


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__, file=sys.stderr)
        return 2
    maison = os.path.expanduser("~").rstrip("/")
    parent, nom = os.path.split(maison)
    if not nom or parent in ("", "/"):
        return 0
    cherche = os.fsencode(maison) + b"/"
    mis = os.fsencode(parent) + b"/" + b"-" * len(os.fsencode(nom)) + b"/"
    fichiers = endroits = 0
    for donne in sys.argv[1:]:
        if not os.path.exists(donne):
            print(f"Introuvable : {donne}", file=sys.stderr)
            return 2
        liste = [donne] if os.path.isfile(donne) else [os.path.join(d, f) for d, _, fs in os.walk(donne) for f in fs]
        for f in liste:
            if os.path.islink(f) or not os.path.isfile(f):
                continue
            n = masque(f, cherche, mis)
            fichiers += n > 0
            endroits += n
    print(f"Chemins de ce poste masqués : {endroits} dans {fichiers} fichier(s).")
    return 0


if __name__ == "__main__":
    sys.exit(main())
