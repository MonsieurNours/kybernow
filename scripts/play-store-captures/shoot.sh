#!/bin/zsh
# Les captures brutes de l'app Android pour Google Play : les vrais écrans (Compose), rendus
# sans appareil par Robolectric et Roborazzi, comme les captures de l'app (apps/android,
# « Captures »), avec les ordinateurs de la fiche et un vrai bureau Windows
# (brand/app-store/source/windows, fait par scripts/app-store-captures/capture-windows.sh).
#   shoot.sh [motif de test, par défaut « *Screenshots.play* »]
# → brand/play-store/source/app/<appareil>/<langue>/<n>.png
# Le dépôt n'est pas touché : tout se fait dans une copie, brand/play-store/.work/ (ignoré par git).
set -euo pipefail
here=${0:A:h}
repo=${here:h:h}
work=$repo/brand/play-store/.work
out=$repo/brand/play-store/source/app
pattern=${1:-*Screenshots.play*}

# JDK : celui de l'environnement, sinon celui d'Android Studio.
if [[ -z ${JAVA_HOME:-} ]]; then
  for j in "/Applications/Android Studio.app/Contents/jbr/Contents/Home" "$HOME/Applications/Android Studio.app/Contents/jbr/Contents/Home"; do
    [[ -x $j/bin/java ]] && { export JAVA_HOME=$j; break }
  done
fi

# La copie : l'app sans sa bibliothèque native (les captures s'en passent ; un fichier vide
# suffit à la vérification de preBuild), et le Cargo.toml d'où Gradle lit la version.
mkdir -p $work/apps
cp $repo/apps/Cargo.toml $work/apps/
rsync -a --delete --exclude build --exclude .gradle --exclude .kotlin --exclude 'app/screenshots' \
  --exclude 'app/src/main/jniLibs' $repo/apps/android/ $work/apps/android/
mkdir -p $work/apps/android/app/src/main/jniLibs/arm64-v8a
: > $work/apps/android/app/src/main/jniLibs/arm64-v8a/libkybernow.so

# Les écrans de la fiche, ajoutés à la classe Screenshots de la copie.
python3 - $work/apps/android/app/src/test/java/fr/leslignesclaires/kybernow/Screenshots.kt $here/PlayShots.kt \
  $repo/brand/app-store/source/windows ${KN_JEU_PHONE:-4} ${KN_JEU_TABLET:-1} ${KN_JEU_TV:-4} <<'PY'
import sys, pathlib
target, extra, windows, jp, jt, jtv = sys.argv[1:]
src = pathlib.Path(target).read_text()
add = (pathlib.Path(extra).read_text().replace("@WINDOWS@", windows)
       .replace("@JEU_PHONE@", jp).replace("@JEU_TABLET@", jt).replace("@JEU_TV@", jtv))
i = src.rstrip().rfind("}")
pathlib.Path(target).write_text(src[:i].rstrip() + "\n" + add)
PY

cd $work/apps/android
rm -rf app/screenshots/play
./gradlew --quiet recordRoborazziDebug --tests "$pattern"
mkdir -p $out
rsync -a app/screenshots/play/ $out/
find $out -name '*.png' | sort
