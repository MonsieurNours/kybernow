#!/bin/bash
# Deux versions de l'app sur le même iCloud : ce que l'une écrit, l'autre le
# relit sans rien perdre, puis le rend tel quel. L'app n'y écrit que les
# consoles PlayStation (PlayStationSync.swift) ; la liste d'ordinateurs vient
# du Mac, l'iPhone la lit seulement.
#
#   versions.sh [version publiée]      v0.13.5 si rien n'est dit ; à la main (il faut l'étiquette git)
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"; ROOT="$HERE/../../../.."; OLD="${1:-v0.13.5}"
SYNC=apps/macos/KyberNow/PlayStationSync.swift
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
cat > "$WORK/main.swift" <<'S'
import Foundation
let a = CommandLine.arguments, file = URL(fileURLWithPath: a[2])
if a[1] == "ecrit" {
    let s = PSShared(from: a[3], accounts: [.init(id: "A1B2", name: "camille", psnID: nil), .init(id: "C3D4", name: nil, psnID: nil)],
                     consoles: [.init(hostID: "00d9d1aabbcc", name: "PS5 du salon", model: "PS5", addresses: ["192.0.2.30", "192.0.2.31"], accounts: ["A1B2", "C3D4"], target: "ps5_v1"),
                                .init(hostID: "AABBCCDDEEFF", name: "PS4 é « chambre »", model: "PS4", addresses: [], accounts: [], target: nil)])
    try! s.data!.write(to: file)
} else {
    guard let s = PSShared.decode(try! Data(contentsOf: file)) else { print("illisible"); exit(1) }
    if a[1] == "rend" { try! s.data!.write(to: file) }
    print(s.from ?? "-", s.accounts.map { "\($0.id):\($0.name ?? "-")" }, s.consoles.map { "\($0.hostID)|\($0.name)|\($0.model)|\($0.addresses)|\($0.accounts)|\($0.target ?? "-")" })
}
S
for v in ancienne neuve; do
    mkdir "$WORK/$v"; cp "$WORK/main.swift" "$WORK/$v/"
    if [ $v = ancienne ]; then git -C "$ROOT" show "$OLD:$SYNC" > "$WORK/$v/sync.swift"; else cp "$ROOT/$SYNC" "$WORK/$v/sync.swift"; fi
    swiftc -o "$WORK/$v/app" "$WORK/$v/main.swift" "$WORK/$v/sync.swift"
done
pareil() { [ "$1" = "$2" ] || { echo "ÉCHEC : $3"; echo "  $1"; echo "  $2"; exit 1; }; }
for p in "ancienne neuve" "neuve ancienne"; do
    set -- $p; f="$WORK/icloud.json"
    "$WORK/$1/app" ecrit "$f" "$1"; cp "$f" "$f.avant"
    pareil "$("$WORK/$1/app" lit "$f")" "$("$WORK/$2/app" rend "$f")" "la $2 ne lit pas comme la $1"
    cmp -s "$f" "$f.avant" || { echo "ÉCHEC : la $2 change ce que la $1 avait écrit"; exit 1; }
done
echo "cloud, $OLD et cette version : chacune relit et rend ce que l'autre écrit"
