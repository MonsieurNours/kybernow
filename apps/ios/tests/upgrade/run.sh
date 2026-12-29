#!/bin/bash
# Mise à jour par-dessus une version publiée : ordinateurs, mots de passe,
# compte, réglages et dernière image repris. Au simulateur, à la main (deux
# versions à compiler, avec leur Vendor) :
#
#   run.sh pose <copie d'une version>                    y met l'essai, refait le projet
#   run.sh compile <copie> <dossier>                     pour le simulateur, signée sur place (Trousseau)
#   run.sh essaie <ancienne.app> <nouvelle.app> <simulateur>
#
# Pour l'Apple TV, les mêmes commandes, précédées de APPAREIL=tvos.
# L'app d'essai s'arrête avant d'afficher quoi que ce soit et ne cherche rien
# sur le réseau (UpgradeCheck.swift). Celle du simulateur est retirée à la fin.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ID=fr.leslignesclaires.kybernow
case "${APPAREIL:-ios}" in
ios) DIR=apps/ios APP=KyberNowIOS MAIN=KyberNowApp.swift SDK=iphonesimulator DEST='generic/platform=iOS Simulator' ;;
tvos) DIR=apps/tvos APP=KyberNowTV MAIN=KyberNowTVApp.swift SDK=appletvsimulator DEST='generic/platform=tvOS Simulator' ;;
*) echo "APPAREIL : ios ou tvos" >&2; exit 1 ;;
esac
case "${1:-}" in
pose)
    cp "$HERE/UpgradeCheck.swift" "$2/$DIR/$APP/"
    python3 - "$2/$DIR/$APP/$MAIN" <<'PY'
import sys
p = sys.argv[1]; s = open(p).read()
if "UpgradeCheck.run()" not in s:
    assert "    init() {\n" in s
    s = s.replace("    init() {\n", "    init() {\n        MainActor.assumeIsolated { UpgradeCheck.run() }\n", 1)
    open(p, "w").write(s)
PY
    (cd "$2/$DIR" && xcodegen generate >/dev/null) ;;
compile)
    xcodebuild -project "$2/$DIR/$APP.xcodeproj" -scheme $APP -configuration Debug -sdk $SDK \
        -destination "$DEST" -derivedDataPath "$3" -jobs 4 \
        CODE_SIGN_IDENTITY=- CODE_SIGN_STYLE=Manual PROVISIONING_PROFILE_SPECIFIER= DEVELOPMENT_TEAM= build 2>&1 | grep -aE "error:|BUILD (SUCCEEDED|FAILED)" | sort -u ;;
essaie)
    OLD="$2" NEW="$3" SIM="$4" T="$(mktemp -d)"
    trap 'xcrun simctl uninstall "$SIM" $ID >/dev/null 2>&1 || true; rm -rf "$T"' EXIT
    lance() { SIMCTL_CHILD_KYBERNOW_MAJ="$1" SIMCTL_CHILD_KYBERNOW_MAJ_SORTIE="$2" xcrun simctl launch --console "$SIM" $ID >/dev/null; [ -s "$2" ] || { echo "ÉCHEC : l'app n'a rien dit ($1)"; exit 1; }; }
    xcrun simctl uninstall "$SIM" $ID >/dev/null 2>&1 || true
    xcrun simctl install "$SIM" "$OLD"; lance ecris "$T/avant.json"
    # D'abord l'ancienne seule : si elle ne se relit pas elle-même, la mise à jour n'y est pour rien.
    lance lis "$T/temoin.json"
    cmp -s "$T/avant.json" "$T/temoin.json" || { echo "ÉCHEC : l'ancienne version ne retrouve pas ses propres données, l'essai ne dit rien de la mise à jour"; diff "$T/avant.json" "$T/temoin.json" | head -20; exit 1; }
    xcrun simctl install "$SIM" "$NEW"; lance lis "$T/apres.json"
    # Et retour : l'ancienne par-dessus la nouvelle.
    xcrun simctl install "$SIM" "$OLD"; lance lis "$T/retour.json"
    python3 - "$T" <<'PY'
import json, sys
t = sys.argv[1]; a, b, c = (json.load(open(f"{t}/{n}.json")) for n in ("avant", "apres", "retour"))
def plat(o, p=""):
    if isinstance(o, dict): return {k: v for n, x in o.items() for k, v in plat(x, f"{p}{n}.").items()}
    if isinstance(o, list): return {k: v for n, x in enumerate(o) for k, v in plat(x, f"{p}{n}.").items()} | {p + "nombre": len(o)}
    return {p[:-1]: o}
a, b, c = plat(a), plat(b), plat(c); bad = 0
for nom, d in (("mise à jour", b), ("retour", c)):
    for k in sorted(set(a) | set(d)):
        if a.get(k) != d.get(k): bad += 1; print(f"ÉCHEC ({nom}) : {k} : {a.get(k)!r} devient {d.get(k)!r}")
if a["ordinateurs.nombre"] != 2 or "PERDU" in a.values() or not a["ordinateurs.1.image"]: bad += 1; print("ÉCHEC : l'ancienne version n'a pas gardé ses propres données :", a)
print(f"upgrade : {len(a)} valeurs, tout est repris, et retrouvé au retour" if not bad else f"{bad} échec(s)"); sys.exit(bool(bad))
PY
    ;;
*) sed -n 2,14p "$0"; exit 1 ;;
esac
