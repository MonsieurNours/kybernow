#!/bin/bash
# Essais des outils de publication, sans rien construire (quelques secondes) :
# verrous (scripts/verrou.sh), remise à l'origine et état noté des sources de
# Kyber (scripts/arbres.sh), correctifs client non réécrits et remise à
# l'origine de tout ce que touchent les correctifs connus
# (scripts/kyber-client-patches.sh), pose stricte et remise à l'origine
# (scripts/kyber-patches-lib.sh), liste des correctifs des apps, empreintes de
# Kyber des trois Stations (server/kyber-patches/apply.sh), entrées des étapes : chaque fichier lu
# par une recette est dans son empreinte (scripts/release-entrees.sh,
# scripts/tests/entrees-couvertes.py), liste des fichiers publiés et
# vérification des fichiers (scripts/release-verifie.py). Lancé par la CI
# (.github/workflows/outillage.yml) et par les vérifications préalables de
# scripts/release.sh. macOS (stat -f, ps -o lstart).
#
#   scripts/tests/release-outils.sh
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
T="$(mktemp -d)"
trap 'rm -rf "$T"' EXIT
ECHECS=0
vrai() { if "$@"; then echo "  ok   ${MSG:-$*}"; else echo "  NON  ${MSG:-$*}"; ECHECS=$((ECHECS + 1)); fi; }
faux() { if "$@"; then echo "  NON  ${MSG:-$*}"; ECHECS=$((ECHECS + 1)); else echo "  ok   ${MSG:-$*}"; fi; }

echo "== verrous"
. "$ROOT/scripts/verrou.sh"
MSG="un verrou libre se prend" vrai kyber_verrou_prendre "$T/sources" essai
MSG="le même processus le reprend sans attendre (imbrication)" vrai kyber_verrou_prendre "$T/sources" essai
# Un autre processus vivant le tient : refus, avec son nom.
rm -rf "$T/autre.verrou"; mkdir "$T/autre.verrou"
sleep 30 & AUTRE=$!
printf 'pid=%s\ndebut=%s\nmachine=%s\ncommande=build-essai.sh\n' "$AUTRE" "$(kyber_verrou_debut "$AUTRE")" "$(hostname -s)" > "$T/autre.verrou/qui"
MSG="tenu par un processus vivant : refusé" faux kyber_verrou_prendre "$T/autre" essai 2> "$T/msg"
MSG="le refus nomme la commande qui le tient" vrai grep -q build-essai.sh "$T/msg"
kill "$AUTRE"; wait "$AUTRE" 2>/dev/null || true
MSG="processus terminé : verrou périmé, repris" vrai kyber_verrou_prendre "$T/autre" essai
kyber_verrou_rendre "$T/autre"
MSG="rendu : le dossier du verrou disparaît" faux test -d "$T/autre.verrou"
# Pid réutilisé par un autre processus (date de démarrage différente) : périmé.
mkdir "$T/pid.verrou"
printf 'pid=%s\ndebut=Thu Jan  1 00:00:00 1970\nmachine=%s\n' "$$" "$(hostname -s)" > "$T/pid.verrou/qui"
MSG="pid réutilisé (autre date de démarrage) : repris" vrai kyber_verrou_prendre "$T/pid" essai
MSG="« qui » écrit d'un coup (pas de fichier intermédiaire laissé)" faux test -e "$T/pid.verrou/qui.$$"
# Reprise d'un verrou périmé sous garde : deux constructions qui le jugent
# périmé ensemble ne retirent pas, la seconde, le verrou neuf de la première.
mkdir "$T/garde.verrou"
printf 'pid=999999\ndebut=x\nmachine=%s\n' "$(hostname -s)" > "$T/garde.verrou/qui"
mkdir "$T/garde.verrou-reprise"
kyber_verrou_reprendre "$T/garde.verrou"
MSG="garde tenue par une autre reprise : le verrou n'est pas retiré" vrai test -f "$T/garde.verrou/qui"
rmdir "$T/garde.verrou-reprise"
kyber_verrou_reprendre "$T/garde.verrou"
MSG="garde libre : verrou périmé retiré, garde rendue" vrai test ! -e "$T/garde.verrou" -a ! -e "$T/garde.verrou-reprise"
mkdir "$T/neuf.verrou"
kyber_verrou_reprendre "$T/neuf.verrou"
MSG="verrou neuf sans « qui » (moins d'une minute) : jamais retiré" vrai test -d "$T/neuf.verrou"
# Nom de la machine : celui de macOS (scutil), stable ; l'ancien (hostname -s) reconnu.
MSG="nom de machine : verrou écrit sous « hostname -s » reconnu d'ici" vrai kyber_verrou_ici "$(hostname -s)"
MSG="nom de machine : verrou écrit sous le nom local reconnu d'ici" vrai kyber_verrou_ici "$(kyber_verrou_machine)"
MSG="nom de machine : une autre machine n'est pas d'ici" faux kyber_verrou_ici "kybernow-vm-essai"
MSG="nom de machine : renommé par macOS (« -2 » devenu « -3 »), toujours d'ici" vrai kyber_verrou_ici "$(kyber_verrou_racine "$(kyber_verrou_machine)")-27"
mkdir "$T/renomme.verrou"
printf 'pid=999999\ndebut=x\nmachine=%s-27\n' "$(kyber_verrou_racine "$(kyber_verrou_machine)")" > "$T/renomme.verrou/qui"
MSG="verrou d'avant un plantage, Mac renommé depuis : repris" vrai kyber_verrou_prendre "$T/renomme" essai
kyber_verrou_rendre "$T/renomme"

# Rendu à la sortie, avec un trap existant plein de guillemets (piège du 25/11).
cat > "$T/sortie.sh" << FIN
set -euo pipefail
. "$ROOT/scripts/verrou.sh"
trap 'rm -rf "$T/x"; echo "trap d'"'"'avant"' EXIT
mkdir "$T/x"
kyber_verrou_sortie "$T/s1"
kyber_verrou_sortie "$T/s 2"
FIN
SORTIE="$(bash "$T/sortie.sh" 2>&1)"
MSG="verrous rendus à la sortie, trap d'avant gardé" vrai test "$SORTIE" = "trap d'avant"
MSG="… et les dossiers des verrous ont disparu" faux test -e "$T/s1.verrou" -o -e "$T/s 2.verrou" -o -e "$T/x"

echo "== sources de Kyber : origine et état noté"
. "$ROOT/scripts/arbres.sh"
KD="$T/arbre/third_party/kyber-desktop"
mkdir -p "$KD/kysdk/kyctl" "$T/arbre/server/kyber-patches" "$T/arbre/apps/macos/kyber-patches"
( cd "$KD/kysdk/kyctl" && git init -q && printf 'a\nb\n' > f.txt && git add f.txt && git -c user.name=t -c user.email=t@t commit -qm o )
# Un correctif qui modifie f.txt et ajoute n.rs.
cat > "$T/arbre/apps/macos/kyber-patches/0001-kyclient-essai.patch" << 'EOF'
--- a/f.txt
+++ b/f.txt
@@ -1,2 +1,2 @@
 a
-b
+c
--- /dev/null
+++ b/n.rs
@@ -0,0 +1 @@
+nouveau
EOF
(cd "$KD/kysdk/kyctl" && git apply "$T/arbre/apps/macos/kyber-patches/0001-kyclient-essai.patch")
echo "fichier à moi" > "$KD/kysdk/kyctl/garde.txt"
E1="$(arbre_sources_etat "$KD")"
arbre_sources_origine "$KD" "$T/arbre"
MSG="origine : fichier corrigé remis" vrai grep -qx b "$KD/kysdk/kyctl/f.txt"
MSG="origine : fichier ajouté par un correctif retiré" faux test -e "$KD/kysdk/kyctl/n.rs"
MSG="origine : autre fichier non suivi gardé" vrai test -e "$KD/kysdk/kyctl/garde.txt"
MSG="l'état change avec les sources" vrai test "$E1" != "$(arbre_sources_etat "$KD")"
E2="$(arbre_sources_etat "$KD")"
MSG="l'état est stable sans changement" vrai test "$E2" = "$(arbre_sources_etat "$KD")"

# arbre_kyber_origine : sans condition, même quand les sources sont dans
# l'état noté (la surcouche recompilée parce que son empreinte a changé sans
# que les correctifs changent : build.sh les trouvait à moitié posés).
(cd "$KD/kysdk/kyctl" && git apply "$T/arbre/apps/macos/kyber-patches/0001-kyclient-essai.patch")
ARBRES_AVANT="$ARBRES"; ARBRES="$T/arbres"
mkdir -p "$T/arbres/station-windows/third_party"
cp -R "$T/arbre/server" "$T/arbre/apps" "$T/arbres/station-windows/"
ln -s "$KD" "$T/arbres/station-windows/third_party/kyber-desktop"
arbre_kyber_noter station-windows
SORTIE="$(arbre_kyber_pret station-windows)"
MSG="sources dans l'état noté : arbre_kyber_pret n'y touche pas" vrai grep -q "rien à remettre" <<< "$SORTIE"
MSG="… le correctif reste posé" vrai grep -qx c "$KD/kysdk/kyctl/f.txt"
arbre_kyber_origine station-windows
MSG="arbre_kyber_origine : remises à l'origine quand même" vrai grep -qx b "$KD/kysdk/kyctl/f.txt"
MSG="… fichier ajouté retiré, état noté effacé" vrai test ! -e "$KD/kysdk/kyctl/n.rs" -a ! -e "$KD/.kybernow-arbre"
ARBRES="$ARBRES_AVANT"

echo "== empreinte de la surcouche Windows (server/kyber-patches/stamp.sh)"
# Calculée dans la copie où elle tourne (l'arbre, au commit de version), et
# sensible aux sources et aux Cargo.toml des aides micro, caméra, encodeur.
git clone -q --no-checkout --shared "$ROOT" "$T/copie"
AIDES=(server/kyber-patches server/micro server/camera server/encoder-check apps/macos/kyber-patches apps/webos/kyber-patches
    apps/macos/PyroWave/COMMIT scripts/kyber-patches-lib.sh scripts/kyber-toolchain.sh)
git -C "$T/copie" checkout -q HEAD -- "${AIDES[@]}"
S0="$("$T/copie/server/kyber-patches/stamp.sh")"
MSG="stable d'un calcul à l'autre" vrai test "$S0" = "$("$T/copie/server/kyber-patches/stamp.sh")"
if git -C "$ROOT" diff --quiet HEAD -- "${AIDES[@]}"; then
    MSG="même valeur que dans le dépôt au même commit" vrai test "$S0" = "$("$ROOT/server/kyber-patches/stamp.sh")"
fi
sed -i '' -E '1,10s/^version = "(.*)"/version = "\1-essai"/' "$T/copie/server/micro/Cargo.toml"
S1="$("$T/copie/server/kyber-patches/stamp.sh")"
MSG="version de l'aide micro changée (commit de version) : empreinte changée" vrai test "$S1" != "$S0"
MSG="… et calculée dans sa copie, pas dans le dépôt d'où l'on lance" vrai test "$S1" != "$("$ROOT/server/kyber-patches/stamp.sh")"
git -C "$T/copie" checkout -q HEAD -- server/micro
echo "// essai" >> "$(git -C "$T/copie" ls-files -- server/camera | grep -E '\.(c|m|mm|rs|cpp)$' | head -1 | sed "s|^|$T/copie/|")"
MSG="source de l'aide caméra changée : empreinte changée" vrai test "$("$T/copie/server/kyber-patches/stamp.sh")" != "$S0"
git -C "$T/copie" checkout -q HEAD -- server/camera
echo 0000000000000000000000000000000000000000 > "$T/copie/apps/macos/PyroWave/COMMIT"
MSG="commit de PyroWave changé : empreinte changée (TRANS-19)" vrai test "$("$T/copie/server/kyber-patches/stamp.sh")" != "$S0"
git -C "$T/copie" checkout -q HEAD -- apps/macos/PyroWave/COMMIT

echo "== correctifs client : non réécrits quand déjà posés"
. "$ROOT/scripts/kyber-client-patches.sh"
KYBER_CLIENT_PATCHES_ROOT="$T/arbre"    # pas de correctifs de la Station ici
mkdir -p "$KD/kysdk/kymux" "$KD/kysdk/kynput"
for r in kymux kynput; do (cd "$KD/kysdk/$r" && git init -q && touch x && git add x && git -c user.name=t -c user.email=t@t commit -qm o); done
P="$T/arbre/apps/macos/kyber-patches/0001-kyclient-essai.patch"
kyber_apply_client_patches "$KD/kysdk" "$P" > /dev/null
D1="$(stat -f %m "$KD/kysdk/kyctl/f.txt")"
sleep 1.1
SORTIE="$(kyber_apply_client_patches "$KD/kysdk" "$P")"
MSG="deuxième pose : rien à faire" vrai grep -q "déjà posés" <<< "$SORTIE"
MSG="deuxième pose : fichier pas réécrit (date inchangée)" vrai test "$D1" = "$(stat -f %m "$KD/kysdk/kyctl/f.txt")"
echo "x" >> "$KD/kysdk/kyctl/f.txt"
SORTIE="$(kyber_apply_client_patches "$KD/kysdk" "$P")"
MSG="sources touchées depuis : correctif reposé" vrai grep -q "posé" <<< "$SORTIE"
MSG="… et le fichier est celui du correctif" vrai test "$(cat "$KD/kysdk/kyctl/f.txt")" = "$(printf 'a\nc')"
# Un correctif connu (ici d'une autre app) posé par un build précédent, que
# ce build ne pose pas : ses fichiers reviennent quand même à l'origine.
( cd "$KD/kysdk/kyctl" && printf 'g\n' > g.txt && git add g.txt && git -c user.name=t -c user.email=t@t commit -qm g )
mkdir -p "$T/arbre/apps/webos/kyber-patches"
cat > "$T/arbre/apps/webos/kyber-patches/0001-kyclient-autre.patch" << 'EOF'
--- a/g.txt
+++ b/g.txt
@@ -1 +1 @@
-g
+h
EOF
(cd "$KD/kysdk/kyctl" && git apply "$T/arbre/apps/webos/kyber-patches/0001-kyclient-autre.patch")
kyber_apply_client_patches "$KD/kysdk" "$P" > /dev/null
MSG="correctif connu non demandé : son fichier remis à l'origine" vrai test "$(cat "$KD/kysdk/kyctl/g.txt")" = g
MSG="… le correctif demandé reste posé" vrai test "$(cat "$KD/kysdk/kyctl/f.txt")" = "$(printf 'a\nc')"
MSG="correctifs connus : apps et Stations, seulement kyctl, kymux et kynput" vrai test "$(kyber_known_client_patches | wc -l | tr -d ' ')" = 2

echo "== pose des correctifs (scripts/kyber-patches-lib.sh)"
. "$ROOT/scripts/kyber-patches-lib.sh"
R="$T/pose"
mkdir -p "$R/subprojects/txproto"
( cd "$R" && git init -q && printf '1\n2\n3\n4\n5\n6\n7\n8\n' > a.txt && printf 'x\n' > b.txt && git add a.txt b.txt && git -c user.name=t -c user.email=t@t commit -qm o )
( cd "$R/subprojects/txproto" && git init -q && printf 't\n' > t.c && git add . && git -c user.name=t -c user.email=t@t commit -qm o )
cat > "$T/p-exact.patch" << 'FIN'
--- a/a.txt
+++ b/a.txt
@@ -3,3 +3,3 @@
 3
-4
+quatre
 5
--- /dev/null
+++ b/n.txt
@@ -0,0 +1 @@
+neuf
--- a/subprojects/txproto/t.c
+++ b/subprojects/txproto/t.c
@@ -1 +1 @@
-t
+tx
FIN
# Première ligne du contexte fausse (« deux » au lieu de 5) : patch ne le
# pose qu'avec un décalage du contexte (fuzz).
cat > "$T/p-fuzz.patch" << 'FIN'
--- a/a.txt
+++ b/a.txt
@@ -5,3 +5,3 @@
 deux
-6
+six
 7
FIN
cat > "$T/p-faux.patch" << 'FIN'
--- a/b.txt
+++ b/b.txt
@@ -1 +1 @@
-absent
+y
FIN
poser() { kyber_patch_put "$@" > /dev/null; }
MSG="correctif exact : posé" vrai poser "$T/p-exact.patch" "$R"
MSG="… fichier ajouté et sous-projet compris" vrai test -f "$R/n.txt" -a "$(cat "$R/subprojects/txproto/t.c")" = tx
MSG="déjà posé : reconnu" vrai kyber_patch_posed "$T/p-exact.patch" "$R"
MSG="correctif inapplicable : refusé" faux poser "$T/p-faux.patch" "$R" 2> "$T/msg"
MSG="… sans rien laisser (b.txt intact, ni .rej ni .orig)" vrai test "$(cat "$R/b.txt")" = x -a -z "$(find "$R" -name '*.rej' -o -name '*.orig')"
MSG="décalage du contexte : refusé par défaut (STCOM-05)" faux poser "$T/p-fuzz.patch" "$R" 2> "$T/msg"
MSG="… avec un message qui le dit" vrai grep -q "décalage du contexte" "$T/msg"
MSG="… a.txt laissé tel quel" vrai grep -qx 6 "$R/a.txt"
MSG="KYBERNOW_PATCH_STRICT=0 : posé, avec un avertissement" vrai env KYBERNOW_PATCH_STRICT=0 \
    bash -c '. "$1/scripts/kyber-patches-lib.sh" && kyber_patch_put "$2" "$3" > /dev/null 2> "$4" && grep -q "décalage" "$4"' _ "$ROOT" "$T/p-fuzz.patch" "$R" "$T/msg"
MSG="… six posé" vrai grep -qx six "$R/a.txt"
kyber_patch_reset "$R" "$T/p-exact.patch"
MSG="remise à l'origine : fichier corrigé remis" vrai test "$(sed -n 4p "$R/a.txt")" = 4
MSG="… fichier ajouté retiré, sous-projet remis dans son propre dépôt" vrai test ! -e "$R/n.txt" -a "$(cat "$R/subprojects/txproto/t.c")" = t
kyber_patch_put "$T/p-exact.patch" "$R" > /dev/null
kyber_patch_reset "$R" "$T/p-exact.patch" "$T/p-exact.patch"
MSG="fichier touché par un correctif déjà posé : laissé tel quel" vrai grep -qx quatre "$R/a.txt"
# Wraps de meson : le sous-projet extrait de nouveau quand ses fichiers changent.
KM="$T/kymedia"
mkdir -p "$KM/subprojects/packagefiles/ffmpeg" "$KM/subprojects/FFmpeg-n8.1" "$KM/builddir-essai/subprojects/FFmpeg-n8.1"
printf '[wrap-file]\ndirectory = FFmpeg-n8.1\npatch_directory = ffmpeg\n' > "$KM/subprojects/ffmpeg.wrap"
echo a > "$KM/subprojects/packagefiles/ffmpeg/meson.build"
kyber_wrap_mark "$KM" ffmpeg
kyber_wrap_refresh "$KM" ffmpeg builddir-essai > /dev/null
MSG="wrap inchangé : sous-projet gardé" vrai test -d "$KM/subprojects/FFmpeg-n8.1"
echo b > "$KM/subprojects/packagefiles/ffmpeg/meson.build"
kyber_wrap_refresh "$KM" ffmpeg builddir-essai > /dev/null
MSG="wrap changé : sous-projet et sa compilation retirés" vrai test ! -e "$KM/subprojects/FFmpeg-n8.1" -a ! -e "$KM/builddir-essai/subprojects/FFmpeg-n8.1"
MSG="commit de PyroWave lu dans apps/macos/PyroWave/COMMIT (TRANS-19)" vrai test "$(kyber_pyrowave_commit)" = "$(tr -d ' \n' < "$ROOT/apps/macos/PyroWave/COMMIT")"
# shellcheck disable=SC2034  # lues par les fonctions appelées
pyrowave_illisible() { ( KYBER_TOOLCHAIN_ROOT="$T"; kyber_pyrowave_commit ) 2> /dev/null; }
MSG="commit de PyroWave absent : erreur" faux pyrowave_illisible

echo "== liste des correctifs des apps (MAC-31)"
FAKE="$T/fake"
mkdir -p "$FAKE/apps/macos/kyber-patches" "$FAKE/server/kyber-patches" "$FAKE/apps/webos/kyber-patches"
touch "$FAKE/apps/macos/kyber-patches/0001-kyclient-a.patch" \
      "$FAKE/server/kyber-patches/0022-kyclient-hdr.patch" \
      "$FAKE/server/kyber-patches/0025-kyclient-pyrowave.patch" \
      "$FAKE/server/kyber-patches/0027-kynput-stylet.patch" \
      "$FAKE/server/kyber-patches/0050-kynet-retour.patch" \
      "$FAKE/server/kyber-patches/0060-kyavserver-x.patch" \
      "$FAKE/apps/webos/kyber-patches/0001-kynput-client.patch"
noms() { while IFS= read -r f; do basename "$f"; done | tr '\n' ' '; }
# shellcheck disable=SC2034  # lues par les fonctions appelées
liste() { ( KYBER_CLIENT_PATCHES_ROOT="$FAKE"; if [ "$1" = defaut ]; then unset KYBER_PYROWAVE; else KYBER_PYROWAVE=$1; fi; shift; kyber_client_patches "$@" | noms ); }
# shellcheck disable=SC2034  # lues par les fonctions appelées
empreinte() { ( KYBER_CLIENT_PATCHES_ROOT="$FAKE"; KYBER_PYROWAVE=1; kyber_client_patch_files | noms ); }
MSG="liste posée, PyroWave allumé par défaut" vrai test "$(liste defaut)" = "0001-kyclient-a.patch 0022-kyclient-hdr.patch 0025-kyclient-pyrowave.patch "
MSG="liste posée, PyroWave coupé" vrai test "$(liste 0)" = "0001-kyclient-a.patch 0022-kyclient-hdr.patch "
MSG="correctifs propres à une app en dernier (webOS)" vrai test "$(liste 0 "$FAKE"/apps/webos/kyber-patches/*.patch)" = \
    "0001-kyclient-a.patch 0022-kyclient-hdr.patch 0001-kynput-client.patch "
MSG="empreinte : correctifs de la Station compris, en tête" vrai test "$(empreinte)" = \
    "0027-kynput-stylet.patch 0050-kynet-retour.patch 0001-kyclient-a.patch 0022-kyclient-hdr.patch 0025-kyclient-pyrowave.patch "
# L'empreinte du Vendor de l'app Mac change avec un correctif kynput de la Station (MAC-03).
AVANT="$("$ROOT/apps/macos/scripts/build-kyclient.sh" --stamp)"
KYNPUT_P="$(ls "$ROOT"/server/kyber-patches/*-kynput-*.patch | head -1)"
cp "$KYNPUT_P" "$T/kynput.sauve"
trap 'cp "$T/kynput.sauve" "$KYNPUT_P"; rm -rf "$T"' EXIT
echo "# essai" >> "$KYNPUT_P"
APRES="$("$ROOT/apps/macos/scripts/build-kyclient.sh" --stamp)"
cp "$T/kynput.sauve" "$KYNPUT_P"
trap 'rm -rf "$T"' EXIT
MSG="Vendor/kyclient.stamp : un correctif kynput de la Station le change" vrai test "$AVANT" != "$APRES"
# Sources sans git (copie du Flatpak) : posés un à un, ceux déjà posés passés.
NG="$T/sans-git/kysdk"
mkdir -p "$NG/kyctl" "$NG/kymux" "$NG/kynput"
printf 'a\nb\n' > "$NG/kyctl/f.txt"
kyber_apply_client_patches "$NG" "$P" > /dev/null
MSG="sans git : correctif posé" vrai test "$(cat "$NG/kyctl/f.txt")" = "$(printf 'a\nc')" -a -f "$NG/kyctl/n.rs"
# Un second correctif sur le même fichier : le premier n'est plus « posé en
# entier » ; la seconde pose ne doit pas le reprendre (LINAPP-43).
cat > "$T/0002-kyclient-suite.patch" << 'FIN'
--- a/f.txt
+++ b/f.txt
@@ -1,2 +1,2 @@
 a
-c
+d
FIN
kyber_apply_client_patches "$NG" "$P" "$T/0002-kyclient-suite.patch" > /dev/null
SORTIE="$(kyber_apply_client_patches "$NG" "$P" "$T/0002-kyclient-suite.patch")"
MSG="sans git : seconde pose de la même liste, rien à faire" vrai grep -q "déjà posés" <<< "$SORTIE"
MSG="… et le fichier est celui des deux correctifs" vrai test "$(cat "$NG/kyctl/f.txt")" = "$(printf 'a\nd')"

echo "== empreintes de Kyber des Stations (STCOM-11, TRANS-03)"
. "$ROOT/server/kyber-patches/apply.sh"
# Pose des Stations : une seconde construction sur les mêmes sources (un
# correctif d'app recouvert par un commun ; avant le 27/11 : « à moitié posé »).
SR="$T/station"
mkdir -p "$SR/server/kyber-patches" "$SR/apps/macos/kyber-patches" "$SR/apps/webos/kyber-patches"
for r in kyctl kymux kynput kymedia; do
    mkdir -p "$SR/k/$r"
    ( cd "$SR/k/$r" && git init -q && printf '1\n2\n3\n' > f.txt && git add f.txt && git -c user.name=t -c user.email=t@t commit -qm o )
done
cat > "$SR/server/kyber-patches/0002-kyclient-b.patch" << 'FIN'
--- a/f.txt
+++ b/f.txt
@@ -1,3 +1,3 @@
 1
 2
-3
+trois
FIN
cat > "$SR/apps/macos/kyber-patches/0001-kyclient-a.patch" << 'FIN'
--- a/f.txt
+++ b/f.txt
@@ -1,3 +1,3 @@
-1
+un
 2
 trois
--- /dev/null
+++ b/n.rs
@@ -0,0 +1 @@
+nouveau
FIN
# shellcheck disable=SC2034  # lues par kyber_apply_server_patches
pose_station() { ( HERE="$SR/server/kyber-patches" ROOT="$SR" KYCTL="$SR/k/kyctl" KYMUX="$SR/k/kymux" KYNPUT="$SR/k/kynput" KYMEDIA="$SR/k/kymedia"; kyber_apply_server_patches ) > /dev/null; }
MSG="Stations : première pose" vrai pose_station
MSG="Stations : seconde pose sur les mêmes sources" vrai pose_station
MSG="… même résultat (commun et app, fichier ajouté)" vrai test "$(cat "$SR/k/kyctl/f.txt")" = "$(printf 'un\n2\ntrois')" -a -f "$SR/k/kyctl/n.rs"
H_windows="$(kyber_station_hash "$ROOT" windows)"; H_mac="$(kyber_station_hash "$ROOT" mac)"; H_linux="$(kyber_station_hash "$ROOT" linux)"
for st in windows mac linux; do
    MSG="$st : stable d'un calcul à l'autre" vrai test "$(kyber_station_hash "$ROOT" "$st")" = "$(kyber_station_hash "$ROOT" "$st")"
done
MSG="trois Stations, trois empreintes" vrai test "$H_windows" != "$H_mac" -a "$H_mac" != "$H_linux"
MSG="Station inconnue : erreur" faux kyber_station_hash "$ROOT" ios 2> /dev/null
MSG="surcouche Windows (stamp.sh) : kyber_station_hash windows" vrai test "$("$ROOT/server/kyber-patches/stamp.sh")" = "$H_windows"
# release.sh, build-kyber.sh (Mac) et kyber-stamp.sh (Linux) : la même fonction.
eval "$(grep '^mac_kyber_hash()' "$ROOT/scripts/release.sh")"
MSG="release.sh (mac_kyber_hash) : kyber_station_hash mac" vrai test "$(mac_kyber_hash "$ROOT")" = "$H_mac"
MSG="build-kyber.sh (Mac) l'écrit avec kyber_station_hash" vrai grep -qF 'kyber_station_hash "$ROOT" mac > "$OUT/.kybernow-patches"' "$ROOT/server/macos/scripts/build-kyber.sh"
MSG="kyber-stamp.sh (Linux) : kyber_station_hash linux" vrai test \
    "$(bash -c '. "$1/server/linux/scripts/kyber-stamp.sh" && kyber_linux_patches_hash "$1"' _ "$ROOT")" = "$H_linux"
# Ce qui change l'empreinte, dans la copie au commit (pas le dépôt).
git -C "$T/copie" checkout -q HEAD -- server scripts apps/macos/PyroWave apps/macos/kyber-patches apps/webos/kyber-patches
C_mac="$(kyber_station_hash "$T/copie" mac)"; C_linux="$(kyber_station_hash "$T/copie" linux)"
echo 0000000000000000000000000000000000000000 > "$T/copie/apps/macos/PyroWave/COMMIT"
MSG="commit de PyroWave changé : Mac et Linux changent" vrai test "$(kyber_station_hash "$T/copie" mac)" != "$C_mac" -a "$(kyber_station_hash "$T/copie" linux)" != "$C_linux"
git -C "$T/copie" checkout -q HEAD -- apps/macos/PyroWave/COMMIT
UP="$(git -C "$T/copie" ls-files -- apps/macos/PyroWave/upstream | head -1)"
echo "// essai" >> "$T/copie/$UP"
MSG="port Metal (apps/macos/PyroWave/upstream) changé : Mac change (TRANS-03)" vrai test "$(kyber_station_hash "$T/copie" mac)" != "$C_mac"
MSG="… pas Linux, qui ne le compile pas" vrai test "$(kyber_station_hash "$T/copie" linux)" = "$C_linux"
git -C "$T/copie" checkout -q HEAD -- apps/macos/PyroWave
echo "# essai" >> "$T/copie/scripts/kyber-toolchain.sh"
MSG="chaîne d'outils changée : Mac et Linux changent" vrai test "$(kyber_station_hash "$T/copie" mac)" != "$C_mac" -a "$(kyber_station_hash "$T/copie" linux)" != "$C_linux"
git -C "$T/copie" checkout -q HEAD -- scripts/kyber-toolchain.sh
LP="$(ls "$T/copie"/server/linux/kyber-patches/*.patch | head -1)"
echo "# essai" >> "$LP"
MSG="correctif Linux changé : Linux change, pas Mac" vrai test "$(kyber_station_hash "$T/copie" linux)" != "$C_linux" -a "$(kyber_station_hash "$T/copie" mac)" = "$C_mac"
git -C "$T/copie" checkout -q HEAD -- server/linux/kyber-patches

echo "== entrées des étapes : ce que lit chaque recette est dans son empreinte"
. "$ROOT/scripts/kyber-toolchain.sh"
. "$ROOT/scripts/release-entrees.sh"
(cd "$ROOT" && for id in $(release_etapes); do echo "$id"; release_chemins_couverts "$id" | sed "s/^/$id	/"; done) > "$T/chemins.tsv"
couvertes() { python3 -I "$ROOT/scripts/tests/entrees-couvertes.py" "$ROOT" "$ROOT/scripts/release.sh" "$1" "$ROOT/scripts/tests/entrees-exceptions.tsv"; }
couvertes_muet() { couvertes "$1" > /dev/null; }
couvertes "$T/chemins.tsv" > "$T/couv" && R=0 || R=$?
sed 's/^/    /' "$T/couv"
MSG="tous les fichiers lus par les recettes sont dans leur empreinte" vrai test "$R" = 0
MSG="chaque étape a un libellé" vrai test -z "$(for id in $(release_etapes); do [ -n "$(release_libelle "$id")" ] || echo "$id"; done)"
# L'essai voit bien un manque : chemins retirés exprès.
for manque in "station_mac	apps/macos/PyroWave" "ios	apps/tvos" "station_linux	scripts/verrou.sh" "station	scripts/verrou.sh" "station_linux	LICENSE"; do
    grep -vxF "$manque" "$T/chemins.tsv" > "$T/manque.tsv"
    MSG="sans « ${manque/	/ : } », le manque est vu" faux couvertes_muet "$T/manque.tsv"
done
printf 'essai\nessai\tapps/core\n' > "$T/inconnue.tsv"
MSG="étape sans recette construire_<id> : signalée" faux couvertes_muet "$T/inconnue.tsv"

echo "== client web de la Station Linux (server/linux/scripts/webclient.sh)"
. "$ROOT/server/linux/scripts/webclient.sh"
W="$T/web/third_party"
mkdir -p "$W/payload/kyber-0.30.0/webclient/theme" "$W/kyber-web-out"
for f in audio_worklet.js spinlock.js kyclient_wasm.js kyclient_wasm_bg.wasm theme/a.css; do echo officiel > "$W/payload/kyber-0.30.0/webclient/$f"; done
MSG="moteur corrigé absent : refusé" faux kyber_linux_webclient "$T/web" "$T/webclient" 2> /dev/null
for f in kyclient_wasm.js kyclient_wasm_bg.wasm; do echo corrige > "$W/kyber-web-out/$f"; done
MSG="base et moteur là : assemblé" vrai kyber_linux_webclient "$T/web" "$T/webclient"
MSG="… le moteur corrigé par-dessus la base" vrai grep -qx corrige "$T/webclient/kyclient_wasm_bg.wasm"
MSG="… les fichiers que lui n'a pas viennent de la base" vrai grep -qx officiel "$T/webclient/spinlock.js"
rm "$T/webclient/audio_worklet.js"
MSG="fichier absent du paquet : refusé" faux kyber_linux_webclient_complet "$T/webclient" 2> /dev/null
MSG="l'arbre linux prend le moteur de station-windows" vrai grep -q "kyber-web-out:station-windows" <<< "$(arbre_liens_arbres linux)"
MSG="l'empreinte de la Station Linux compte celle de la surcouche" vrai grep -qx surcouche <<< "$(release_empreintes station_linux)"

echo "== fichiers publiés : une seule liste"
MSG="liste lue depuis un autre dossier (SHA256SUMS se calcule après un cd)" vrai test "$(cd "$T" && release_fichiers flux | tr '\n' ' ')" = "appcast.xml fr.leslignesclaires.kybernow.manifest.json "
LISTE_SH="$(release_fichiers construit copie flux station-linux | sort)"
LISTE_PY="$(python3 -I "$ROOT/scripts/release-verifie.py" liste construit copie flux station-linux | sort)"
MSG="release.sh et release-verifie.py (sign-manifest.sh) lisent la même liste" vrai test "$LISTE_SH" = "$LISTE_PY"
MSG="chaque ancien nom est la copie d'un fichier construit" vrai test -z "$(for f in $(release_fichiers copie); do release_fichiers construit | grep -qxF "$(release_copie_de "$f")" || echo "$f"; done)"
MSG="aucun nom en double" vrai test -z "$(release_fichiers construit copie flux station-linux signature | sort | uniq -d)"

echo "== vérification des fichiers"
mkdir -p "$T/dist"
head -c 2000000 /dev/zero > "$T/dist/gros.bin"
printf 'x' > "$T/dist/petit.bin"
python3 -I "$ROOT/scripts/release-verifie.py" fichiers "$T/dist" 1.2.3 gros.bin > /dev/null && R=0 || R=$?
MSG="fichier de bonne taille accepté" vrai test "$R" = 0
python3 -I "$ROOT/scripts/release-verifie.py" fichiers "$T/dist" 1.2.3 petit.bin absent.bin > /dev/null && R=0 || R=$?
MSG="fichier tronqué et fichier absent refusés (2 problèmes)" vrai test "$R" = 2
# Le paquet webOS : l'app publiée, jamais celle d'essai (apps/webos/scripts/build.sh --essai).
ipk() { # identifiant, nom, ce que dit le programme
    mkdir -p "$T/ipk/bin" && { printf '%s' "$3"; head -c 9000000 /dev/urandom; } > "$T/ipk/bin/kybernow-webos"
    printf '{"id": "%s", "title": "%s", "version": "1.2.3", "main": "bin/kybernow-webos"}' "$1" "$2" > "$T/ipk/appinfo.json"
    python3 "$ROOT/apps/webos/scripts/ipk.py" "$T/ipk" 1.2.3 "$T/dist/KyberNow-Link-webOS.ipk" > /dev/null
    python3 -I "$ROOT/scripts/release-verifie.py" fichiers "$T/dist" 1.2.3 KyberNow-Link-webOS.ipk > "$T/msg"
}
W=fr.leslignesclaires.kybernow
MSG="paquet webOS de l'app accepté" vrai ipk $W "KyberNow Link" $W
MSG="paquet webOS d'essai refusé" faux ipk $W.essai "KyberNow Link essai" $W.essai
MSG="et nommé" vrai grep -q "KyberNow Link essai" "$T/msg"
MSG="programme d'essai sous le nom de l'app : refusé" faux ipk $W "KyberNow Link" $W.essai
rm "$T/dist/KyberNow-Link-webOS.ipk"
(cd "$T/dist" && shasum -a 256 gros.bin > SHA256SUMS)
python3 - "$T/dist" << 'EOF'
import json, os, sys, hashlib
d = sys.argv[1]
h = hashlib.sha256(open(os.path.join(d, "gros.bin"), "rb").read()).hexdigest()
json.dump({"version": "1.2.3", "channel": "stable", "files": {"gros.bin": {"sha256": h, "size": 2000000}}}, open(os.path.join(d, "kybernow-release.json"), "w"))
EOF
python3 -I "$ROOT/scripts/release-verifie.py" manifeste "$T/dist" 1.2.3 stable > /dev/null && R=0 || R=$?
MSG="manifeste cohérent accepté" vrai test "$R" = 0
printf 'y' >> "$T/dist/gros.bin"
python3 -I "$ROOT/scripts/release-verifie.py" manifeste "$T/dist" 1.2.3 stable > /dev/null && R=0 || R=$?
MSG="fichier modifié après le manifeste : refusé" vrai test "$R" -gt 0
# Un fichier publié (de la liste) présent dans le dossier mais oublié par le manifeste.
head -c 2000000 /dev/zero > "$T/dist/KyberNow-Link-Android.apk"
(cd "$T/dist" && shasum -a 256 gros.bin KyberNow-Link-Android.apk > SHA256SUMS)
python3 - "$T/dist" << 'EOF'
import json, os, sys, hashlib
d = sys.argv[1]
h = hashlib.sha256(open(os.path.join(d, "gros.bin"), "rb").read()).hexdigest()
json.dump({"version": "1.2.3", "channel": "stable", "files": {"gros.bin": {"sha256": h, "size": os.path.getsize(os.path.join(d, "gros.bin"))}}}, open(os.path.join(d, "kybernow-release.json"), "w"))
EOF
python3 -I "$ROOT/scripts/release-verifie.py" manifeste "$T/dist" 1.2.3 stable > "$T/msg" && R=0 || R=$?
MSG="fichier publié absent du manifeste : refusé" vrai grep -q "manifeste : KyberNow-Link-Android.apk manque" "$T/msg"

if [ "$(uname)" = Darwin ]; then
    echo; echo "== Dépendances propres à ce poste (scripts/dependances-mac.sh)"
    D="$T/Essai.app/Contents/Frameworks"; mkdir -p "$D" "$T/ailleurs"
    echo 'int un(void) { return 1; }' > "$T/un.c"
    echo 'int un(void); int deux(void) { return un() + 1; }' > "$T/deux.c"
    clang -dynamiclib -install_name @rpath/libun.dylib -o "$D/libun.dylib" "$T/un.c"
    MSG="app sans dépendance étrangère acceptée" vrai "$ROOT/scripts/dependances-mac.sh" "$T/Essai.app"
    clang -dynamiclib -install_name /opt/homebrew/opt/un/lib/libun.dylib -o "$T/ailleurs/libun.dylib" "$T/un.c"
    clang -dynamiclib -install_name @rpath/libdeux.dylib -o "$D/libdeux.dylib" "$T/deux.c" "$T/ailleurs/libun.dylib"
    "$ROOT/scripts/dependances-mac.sh" "$T/Essai.app" 2> "$T/msg" && R=0 || R=$?
    MSG="bibliothèque de Homebrew refusée, et nommée" vrai test "$R" = 1 -a "$(grep -c 'libdeux.dylib a besoin de /opt/homebrew/opt/un/lib/libun.dylib' "$T/msg")" = 1
    rm "$D/libdeux.dylib"
    clang -dynamiclib -install_name /Users/quelquun/libtrois.dylib -o "$D/libtrois.dylib" "$T/un.c"
    "$ROOT/scripts/dependances-mac.sh" "$T/Essai.app" 2> "$T/msg" && R=0 || R=$?
    MSG="identité avec un dossier personnel refusée" vrai test "$R" = 1 -a "$(grep -c 'libtrois.dylib porte comme identité /Users/quelquun/libtrois.dylib' "$T/msg")" = 1
    install_name_tool -id @rpath/libtrois.dylib "$D/libtrois.dylib" 2> /dev/null
    install_name_tool -add_rpath /Users/quelquun/lib "$D/libtrois.dylib" 2> /dev/null
    "$ROOT/scripts/dependances-mac.sh" "$T/Essai.app" 2> "$T/msg" && R=0 || R=$?
    MSG="dossier de recherche personnel refusé" vrai test "$R" = 1 -a "$(grep -c 'libtrois.dylib cherche ses bibliothèques dans /Users/quelquun/lib' "$T/msg")" = 1
    rm "$D/libtrois.dylib"
    printf 'const char *ou(void) { return "panique dans %s/src/un.rs:12"; }\n' "$HOME" > "$T/ou.c"
    clang -dynamiclib -install_name @rpath/libou.dylib -o "$D/libou.dylib" "$T/ou.c"
    "$ROOT/scripts/dependances-mac.sh" "$T/Essai.app" 2> "$T/msg" && R=0 || R=$?
    MSG="dossier personnel dans un message : refusé" vrai test "$R" = 1 -a "$(grep -c 'libou.dylib nomme le dossier personnel' "$T/msg")" = 1
    "$ROOT/scripts/chemins-neutres.py" "$T/Essai.app" > /dev/null; codesign -f -s - "$D/libou.dylib" 2> /dev/null
    MSG="masqué puis signé : accepté" vrai "$ROOT/scripts/dependances-mac.sh" "$T/Essai.app"
    MSG="le message dit encore quel fichier" vrai grep -q -- '-/src/un.rs:12' "$D/libou.dylib"
    # Les symboles de l'app Mac (apps/macos/scripts/neutre-app.sh) : gardés, jamais vides.
    N="$T/Neutre.app/Contents"; K="$N/Frameworks/KyberKit.framework/Versions/A"; mkdir -p "$N/MacOS" "$K"
    printf '<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundleExecutable</key><string>Neutre</string></dict></plist>' > "$N/Info.plist"
    echo 'int main(void) { return 0; }' > "$T/main.c"
    relie() { clang -g -c "$T/main.c" -o "$T/main.o"; clang -g "$T/main.o" -o "$N/MacOS/Neutre"; clang -g -c "$T/un.c" -o "$T/un.o"; clang -dynamiclib "$T/un.o" -o "$K/KyberKit"; }
    neutre() { "$ROOT/apps/macos/scripts/neutre-app.sh" "$T/Neutre.app" "$T/symboles" > /dev/null 2> "$T/msg"; }
    a_symboles() { otool -l "$T/symboles/Neutre.dSYM/Contents/Resources/DWARF/Neutre" 2> /dev/null | grep -q __debug_info; }
    relie
    MSG="symboles gardés à côté de l'app" vrai neutre
    MSG="l'app n'a plus de table de débogage" faux sh -c "nm -ap '$N/MacOS/Neutre' | grep -q ' OSO '"
    MSG="pas reliée, repassée : acceptée" vrai neutre
    MSG="et ses symboles sont toujours pleins" vrai a_symboles
    rm -rf "$T/symboles"
    MSG="table déjà partie, aucun symbole gardé : refusé" faux neutre
    MSG="et rien de vide n'est laissé" faux test -e "$T/symboles/Neutre.dSYM" -o -e "$T/symboles/neuf"
    MSG="dossier vide : une erreur, pas un accord" faux "$ROOT/scripts/dependances-mac.sh" "$T/ailleurs/rien"
fi

# Une commande en échec dans une substitution ou une voie ne rend pas les verrous de release.sh ; dans le
# script lui-même, si. Lancé par /bin/bash, le 3.2 de macOS, comme release.sh.
echo "Verrous de release.sh après une erreur"
{
    echo 'set -euo pipefail; set -E; STEP=essai MODE=repetition; rendre_verrous() { echo rendus; }'
    sed -n '/^on_error() {/,/^}/p; /^trap .on_error /p' "$ROOT/scripts/release.sh"
    echo 'if X="$(false; echo suite)"; then :; fi; ( false ) & wait $! || true; echo "encore là"; [ "${1:-}" != tombe ] || false'
} > "$T/erreur.sh"
SORTIE="$(/bin/bash "$T/erreur.sh" 2> /dev/null)" || true
MSG="erreur dans une substitution et dans une voie : verrous gardés" vrai test "$SORTIE" = "encore là"
SORTIE="$(/bin/bash "$T/erreur.sh" tombe 2> /dev/null)" || true
MSG="erreur dans le script : verrous rendus" vrai test "$SORTIE" = "encore là
rendus"

echo
if [ "$ECHECS" = 0 ]; then echo "Tous les essais passent."; else echo "$ECHECS essai(s) en échec."; exit 1; fi
