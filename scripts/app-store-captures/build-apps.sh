#!/bin/zsh
# Construit KyberNow Link (iPhone/iPad et Apple TV, Debug, simulateur) depuis
# une COPIE des sources, avec app/DemoFrame.swift : la session de démonstration
# montre une image (KN_DEMO_FRAME) à la place de la mire. Le dépôt n'est pas touché.
# Prérequis : Vendor/ à jour dans apps/ios et apps/tvos
# (apps/apple/scripts/build-apple-mobile.sh ios|tvos).
#   build-apps.sh [ios|tvos|all]   → $KN_CAPTURES_WORK/products/{ios,tvos}/KyberNow.app
set -euo pipefail
here=${0:A:h}
repo=${here:h:h}
work=${KN_CAPTURES_WORK:-$repo/brand/app-store/.work}
which=${1:-all}
src=$work/src/apps
mkdir -p $src $work/products
for d in ios tvos macos; do
  rsync -a --delete --exclude build --exclude '*.xcodeproj' --exclude DerivedData $repo/apps/$d/ $src/$d/
done
cp $here/app/DemoFrame.swift $src/ios/KyberKitIOS/DemoFrame.swift
cp $here/app/DemoFrame.swift $src/tvos/KyberKitTV/DemoFrame.swift
python3 - $src <<'PY'
import sys, pathlib
src = pathlib.Path(sys.argv[1])
hook = ("guard let renderer = testRenderer else { return }\n"
        "        if let frame = DemoFrame.buffer {\n"
        "            testFrame += 1\n"
        "            let now = mach_absolute_time()\n"
        "            renderer.submit(DecodedFrame(buffer: frame, pts: UInt64(testFrame), received: now, decoded: now))\n"
        "            return\n"
        "        }")
for f in ["ios/KyberKitIOS/StreamView.swift", "tvos/KyberKitTV/StreamView.swift"]:
    p = src / f
    t = p.read_text()
    anchor = "@objc private func testTick() {\n        guard let renderer = testRenderer else { return }"
    assert anchor in t, f"mire introuvable dans {f}"
    p.write_text(t.replace(anchor, anchor.replace("guard let renderer = testRenderer else { return }", hook), 1))
# KN_DEMO_HZ=120 : la fréquence d'un écran ProMotion (le simulateur plafonne à 60 Hz).
p = src / "ios/KyberNowIOS/Platform.swift"
t = p.read_text()
anchor = "let hz = max(30, screen.maximumFramesPerSecond)"
assert anchor in t, "fréquence introuvable dans Platform.swift"
p.write_text(t.replace(anchor, 'let hz = ProcessInfo.processInfo.environment["KN_DEMO_HZ"].flatMap(Int.init) ?? max(30, screen.maximumFramesPerSecond)', 1))
# KN_DEMO_PICTURES=/dossier : l'image d'un ordinateur de démonstration, « <nom>.jpg »
# (les ordinateurs de démonstration changent d'identifiant à chaque lancement).
p = src / "tvos/KyberNowTV/Backdrops.swift"
t = p.read_text()
anchor = "            if let picture = imagery.pictures[host.id] {"
assert anchor in t, "image d'ordinateur introuvable dans Backdrops.swift"
demo = ('            if let dir = ProcessInfo.processInfo.environment["KN_DEMO_PICTURES"],\n'
        '               let image = UIImage(contentsOfFile: dir + "/" + host.name + ".jpg") {\n'
        '                Image(uiImage: image)\n'
        '                    .resizable()\n'
        '                    .aspectRatio(contentMode: .fill)\n'
        '            } else if let picture = imagery.pictures[host.id] {')
p.write_text(t.replace(anchor, demo, 1))
# KN_DEMO_HEVC=1 : le décodage HEVC (8 et 10 bits) des vrais appareils, absent du simulateur.
p = src / "macos/KyberKit/DecoderCapabilities.swift"
t = p.read_text()
for a in ["hevc: VTIsHardwareDecodeSupported(kCMVideoCodecType_HEVC),",
          "hevc10: VTIsHardwareDecodeSupported(kCMVideoCodecType_HEVC) && decodes(sampleMain10),"]:
    assert a in t, f"décodeur introuvable : {a}"
    t = t.replace(a, a[:-1] + ' || ProcessInfo.processInfo.environment["KN_DEMO_HEVC"] != nil,', 1)
p.write_text(t)
PY
build() { # build <dossier> <projet> <schéma> <sdk>
  (cd $src/$1 && xcodegen generate --quiet)
  xcodebuild -project $src/$1/$2.xcodeproj -scheme $3 -configuration Debug -sdk $4 \
    -destination "generic/platform=$5" -derivedDataPath $work/dd/$1 CODE_SIGNING_ALLOWED=NO build -quiet
  rm -rf $work/products/$1 && mkdir -p $work/products/$1
  cp -R $work/dd/$1/Build/Products/Debug-$4/KyberNow.app $work/products/$1/
}
[[ $which == all || $which == ios ]] && build ios KyberNowIOS KyberNowIOS iphonesimulator "iOS Simulator"
[[ $which == all || $which == tvos ]] && build tvos KyberNowTV KyberNowTV appletvsimulator "tvOS Simulator"
echo "apps prêtes dans $work/products"
