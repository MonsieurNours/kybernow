#!/bin/bash
# Banc de latence d'Android (docs/latence-manettes.md), sur l'émulateur ou l'appareil branché (adb), sans ordinateur
# distant ni l'app : une petite app à part (kn.banc) qui rend et lit comme elle.
#
#   apps/android/tests/latence/run.sh affichage   retard entre l'image prête et l'image montrée (d'après SurfaceFlinger),
#                                                 images jamais montrées et écarts de plus de 25 ms : « avant » (tout, dans
#                                                 l'ordre) et « regle » (celle de l'app, jni/src/pacing.rs), avec 3 ms de
#                                                 gigue, un accroc de 120 ms, un flux 1 % puis 20 % trop rapide. Échoue si
#                                                 la règle perd des images d'un flux régulier ou laisse un retard.
#   apps/android/tests/latence/run.sh manette     attente d'une manette virtuelle (commande `hid`, 125 lectures/s), telle
#                                                 qu'Android la donne puis lue tout de suite (Android 11 et après)
#   apps/android/tests/latence/run.sh vibrations  attente des boutons pendant que l'ordinateur demande 60 vibrations par
#                                                 seconde à une manette dont chaque écriture prend 30 ms (uinput, comme
#                                                 une liaison Bluetooth chargée) : sans, « avant », « apres » ; jamais sur
#                                                 un appareil 32 bits, qu'il bloque
#   apps/android/tests/latence/run.sh son         retard de la sortie du son, en silence, app ordinaire puis app déclarée
#                                                 comme un jeu
#   ANDROID_SERIAL=…                              un appareil parmi plusieurs
#
# Une minute et demie au plus par essai. Prérequis : ffmpeg (libx264), SDK et NDK d'Android, Rust, JDK d'Android Studio.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
SDK="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
export ADB="${ADB:-$SDK/platform-tools/adb}" JAVA_HOME="${JAVA_HOME:-/Applications/Android Studio.app/Contents/jbr/Contents/Home}"
PATH="$JAVA_HOME/bin:$PATH"
BT="$(ls -d "$SDK"/build-tools/* | sort -V | tail -1)"
JAR="$(ls -d "$SDK"/platforms/android-3* | sort -V | tail -1)/android.jar"
SERIE="${ANDROID_SERIAL:-$("$ADB" devices | awk 'NR > 1 && $2 == "device" {print $1; exit}')}"
[ -n "$SERIE" ] || { echo "aucun appareil (adb devices)" >&2; exit 1; }
adb() { "$ADB" -s "$SERIE" "$@"; }
W="$(mktemp -d)"
trap 'rm -rf "$W"; adb uninstall kn.banc >/dev/null 2>&1 || true; adb shell rm -f /data/local/tmp/kn_manette.json /data/local/tmp/kn_vibreur >/dev/null 2>&1 || true' EXIT

mkdir -p "$W/assets" "$W/classes"
ffmpeg -hide_banner -loglevel error -y -f lavfi -i "testsrc2=size=1280x720:rate=60" -frames:v 120 -pix_fmt yuv420p -c:v libx264 \
    -preset veryfast -tune zerolatency -b:v 6M -g 120 -bf 0 -x264-params aud=1:slices=1:sliced-threads=0 -f h264 "$W/assets/mire.h264"
javac -nowarn -Xlint:none -source 17 -target 17 -cp "$JAR" -d "$W/classes" "$HERE"/src/kn/banc/*.java 2> "$W/javac.log" || { cat "$W/javac.log" >&2; exit 1; }
find "$W/classes" -name '*.class' -print0 | xargs -0 "$BT/d8" --min-api 29 --lib "$JAR" --output "$W"
"$BT/aapt2" link -o "$W/u.apk" -I "$JAR" --manifest "$HERE/AndroidManifest.xml" -A "$W/assets"
mkdir -p "$W/lib"
if [ "${1:-}" = affichage ]; then
    abi=$(adb shell getprop ro.product.cpu.abi | tr -d '\r')
    case "$abi" in arm64-v8a) rt=aarch64-linux-android t=aarch64-linux-android29 ;; x86_64) rt=x86_64-linux-android t=$rt"29" ;; *) rt=armv7-linux-androideabi t=armv7a-linux-androideabi29 ;; esac
    mkdir -p "$W/lib/$abi"
    CLANG="$(ls -d "$SDK"/ndk/*/toolchains/llvm/prebuilt/*/bin/clang | sort -V | tail -1)"
    PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH" rustc --edition 2024 -O --crate-type cdylib --crate-name regle --target $rt \
        -C linker="$CLANG" -C link-arg=--target=$t -o "$W/lib/$abi/libregle.so" "$HERE/regle.rs"
fi
(cd "$W" && zip -q -r u.apk classes.dex lib)
"$BT/zipalign" -f 4 "$W/u.apk" "$W/a.apk"
keytool -genkeypair -keystore "$W/k.jks" -storepass android -keypass android -alias k -keyalg RSA -dname CN=banc -validity 30 2> /dev/null
"$BT/apksigner" sign --ks "$W/k.jks" --ks-pass pass:android "$W/a.apk"
# Signée d'une clé jetable : une version d'avant est retirée.
adb uninstall kn.banc > /dev/null 2>&1 || true
adb install -r "$W/a.apk" > /dev/null

case "${1:-}" in
    affichage)
        A() { python3 "$HERE/affichage.py" "$SERIE" "$@" || bad=1; }
        bad=0
        # Un flux régulier : la règle ne doit presque rien lui coûter (sept images une fois sur un téléviseur).
        A avant 60000 12 --gigue 3
        A regle 60000 16 --gigue 3 --max-sautees 12 --max-ecarts 12 --max-retard 60
        # Un accroc du flux, puis un flux trop rapide : le retard ne reste pas.
        A avant 60000 12 --accroc 6000 120
        A regle 60000 14 --accroc 6000 120 --max-retard 60
        A avant 60600 12
        A regle 60600 14 --max-retard 60
        # Un écran nettement plus lent que le flux (comme 60 images par seconde à 50 Hz) : sautées une à une, sans paquets.
        A regle 72000 14 --max-retard 70 --max-paquet 8
        exit $bad ;;
    manette)
        python3 "$HERE/manette.py" 125 8 > "$W/m.json"
        adb push "$W/m.json" /data/local/tmp/kn_manette.json > /dev/null
        for direct in false true; do
            adb shell am force-stop kn.banc
            adb logcat -c
            adb shell "(hid /data/local/tmp/kn_manette.json >/dev/null 2>&1) & sleep 1.2; am start -W -n kn.banc/.Manette --ez direct $direct --ei charge -1 --ei secs 8 >/dev/null; wait"
            sleep 1
            adb logcat -d -s BANC:* | sed -n 's/^.*BANC *: \(.*\) FIN$/\1/p'
        done ;;
    vibrations)
        # Un système 32 bits sur un noyau 64 bits n'accepte pas la réponse du simulateur : l'entrée d'Android se bloque, et la
        # Shield TV a redémarré.
        [ "$(adb shell getprop ro.product.cpu.abi | tr -d '\r')" != armeabi-v7a ] || { echo "pas sur un appareil 32 bits (Shield TV…) : il redémarrerait" >&2; exit 1; }
        # N'importe quel NDK : un seul fichier C.
        CLANG="$(ls -d "$SDK"/ndk/*/toolchains/llvm/prebuilt/*/bin/clang | sort -V | tail -1)"
        abi=$(adb shell getprop ro.product.cpu.abi | tr -d '\r')
        case "$abi" in arm64-v8a) t=aarch64-linux-android29 ;; x86_64) t=x86_64-linux-android29 ;; *) echo "$abi ?" >&2; exit 1 ;; esac
        "$CLANG" --target=$t -O2 -o "$W/vibreur" "$HERE/vibreur.c" -lm
        adb push "$W/vibreur" /data/local/tmp/kn_vibreur > /dev/null
        adb shell chmod 755 /data/local/tmp/kn_vibreur
        for m in sans apres avant; do
            adb shell am force-stop kn.banc
            sleep 2
            adb logcat -c
            adb shell "/data/local/tmp/kn_vibreur 7 30 & sleep 1.5; am start -W -n kn.banc/.Vibre --es mode $m --ei espace 60 --ei secs 8 >/dev/null; wait"
            sleep 1.5
            adb logcat -d -s BANC:* | sed -n 's/^.*BANC *: \(.*\) FIN$/\1/p'
        done ;;
    son)
        for jeu in "" ' android:isGame="true"'; do
            sed "s/<application /<application$jeu /" "$HERE/AndroidManifest.xml" > "$W/m.xml"
            "$BT/aapt2" link -o "$W/j.apk" -I "$JAR" --manifest "$W/m.xml" -A "$W/assets"
            (cd "$W" && zip -q j.apk classes.dex)
            "$BT/zipalign" -f 4 "$W/j.apk" "$W/ja.apk"
            "$BT/apksigner" sign --ks "$W/k.jks" --ks-pass pass:android "$W/ja.apk"
            adb install -r "$W/ja.apk" > /dev/null
            adb logcat -c
            adb shell "am start -W -n kn.banc/.Son >/dev/null; sleep 11"
            echo "${jeu:-app ordinaire}"
            adb logcat -d -s BANC:* | sed -n 's/^.*BANC *: \(SON [0-9].*\)$/  \1/p'
        done ;;
    *) echo "usage : run.sh affichage | manette | vibrations | son" >&2; exit 1 ;;
esac
