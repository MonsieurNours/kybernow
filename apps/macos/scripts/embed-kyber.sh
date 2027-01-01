#!/bin/bash
# Phase de build Xcode : copie les bibliothèques Kyber et les plugins VLC
# dans KyberNow Link.app/Contents/Frameworks, signés avec l'identité de l'app.
#
# Les fichiers inchangés ne sont jamais réécrits dans l'app : on signe une
# copie de travail (seulement ce qui a changé dans Vendor/), puis on ne
# recopie dans l'app que ce qui diffère. Réécrire une bibliothèque pendant
# que l'app tourne fait charger à VLC une seconde copie de son cœur au
# démarrage d'une session, et il plante (config_GetInt sur NULL).
set -euo pipefail

SRC="$SRCROOT/Vendor/Frameworks"
STAGE="$DERIVED_FILE_DIR/kyber-frameworks"
DST="$TARGET_BUILD_DIR/$FRAMEWORKS_FOLDER_PATH"
STAMP="$STAGE/.signed"
mkdir -p "$STAGE" "$DST"

IDENTITY="${EXPANDED_CODE_SIGN_IDENTITY:--}"
[ -n "$IDENTITY" ] || IDENTITY="-"
# Version diffusée (Developer ID) : runtime renforcé et horodatage sécurisé,
# exigés par la notarisation. Développement : signature locale, plus rapide.
if [ "${ENABLE_HARDENED_RUNTIME:-NO}" = YES ]; then
    SIGN_FLAGS=(--options runtime --timestamp)
    MODE="$IDENTITY runtime @rpath, app comprise, neutre"
else
    SIGN_FLAGS=(--timestamp=none)
    MODE="$IDENTITY @rpath, app comprise, neutre"
fi

# Modules de VLC jamais embarqués : diffusion RTP, flux adaptatif (HLS, DASH) et TLS. Link ne s'en
# sert pas, et ils cherchent des bibliothèques de Homebrew, absentes d'un autre Mac.
SANS=(libadaptive_plugin.dylib libgnutls_plugin.dylib librtp_plugin.dylib libstream_out_rtp_plugin.dylib)
EXCLUS=()
for m in "${SANS[@]}"; do EXCLUS+=(--exclude "$m"); rm -f "$STAGE/plugins/$m" "$DST/plugins/$m"; done

# 1. Copie de travail : seuls les fichiers plus récents dans Vendor/ sont
#    recopiés (--update ; une copie signée est datée d'une seconde après sa
#    source).
#    Une bibliothèque remplacée par une autre de date égale ou plus ancienne
#    (Vendor refait depuis un autre arbre) échappait à --update : son
#    contenu est comparé (empreintes des sources, .sources), et sa copie
#    retirée pour être recopiée (MAC-40).
(cd "$SRC" && find . -maxdepth 2 -name '*.dylib' -type f -exec shasum {} + | sort -k2) > "$STAGE/.sources.new"
if [ -f "$STAGE/.sources" ]; then
    comm -13 "$STAGE/.sources" "$STAGE/.sources.new" | awk '{print $2}' | while read -r f; do rm -f "$STAGE/$f"; done
fi
CHANGED=$(rsync -a --update --delete "${EXCLUS[@]}" --exclude '.signed' --exclude '.sources*' --out-format='%n' "$SRC/" "$STAGE/" | grep '\.dylib$' || true)
mv "$STAGE/.sources.new" "$STAGE/.sources"
if [ ! -f "$STAMP" ] || [ "$(cat "$STAMP")" != "$MODE" ]; then
    CHANGED=$(cd "$STAGE" && find . -maxdepth 2 -name '*.dylib' -type f | sed 's|^\./||')
fi
if [ -n "$CHANGED" ]; then
    echo "Signature de $(echo "$CHANGED" | wc -l | tr -d ' ') bibliothèque(s)"
    # Leur identité : le chemin du poste où elles ont été compilées, avec le nom de son compte. Personne ne
    # le lit (l'app les charge par @rpath, VLC ouvre ses modules lui-même), mais il partirait avec l'app.
    # Un seul otool dit lesquelles changer.
    (cd "$STAGE" && echo "$CHANGED" | tr '\n' '\0' | xargs -0 otool -D 2>/dev/null | awk '/:$/ { f = substr($0, 1, length($0) - 1); next } /^\// { print f }' | sort -u | while read -r f; do
        [ -f "$f" ] && [ ! -L "$f" ] || continue
        # Il prévient toujours que la signature ne vaut plus : elle est refaite ensuite. Toute autre ligne se lit.
        if ! said="$(install_name_tool -id "@rpath/$(basename "$f")" "$f" 2>&1)"; then
            echo "error: identité de $f pas changée : $said" >&2
            # Le prochain passage reprend tout.
            rm -f "$STAMP"
            exit 1
        fi
        echo "$said" | grep -v "invalidate the code signature" >&2 || true
    done)
    # Puis les messages d'erreur du code compilé, avant la signature.
    (cd "$STAGE" && echo "$CHANGED" | tr '\n' '\0' | xargs -0 "$SRCROOT/../../scripts/chemins-neutres.py")
    (cd "$STAGE" && echo "$CHANGED" | while read -r f; do
        [ -f "$f" ] && [ ! -L "$f" ] || continue
        ref=$(stat -f %m "$SRC/$f")
        codesign --force --sign "$IDENTITY" "${SIGN_FLAGS[@]}" "$f"
        # Une seconde après la source : le prochain rsync --update la garde.
        touch -t "$(date -r $((ref + 1)) +%Y%m%d%H%M.%S)" "$f"
        # Même taille et même heure que celle déjà dans l'app : l'étape 2 ne la verrait pas changer.
        rm -f "$DST/$f"
    done)
    echo "$MODE" > "$STAMP"
fi

# 2. Dans l'app : seulement ce qui diffère (taille ou heure), en place
#    jamais pour un fichier identique.
# Les frameworks intégrés par Xcode (KyberKit, Sparkle) ne viennent pas de Vendor/ : on n'y touche pas.
rsync -a --delete --exclude '*.framework' --exclude '.signed' --exclude '.sources*' "$STAGE/" "$DST/"

# 3. Rien ne doit dépendre de ce poste.
# Seulement ce qui vient de Vendor : KyberKit et le programme se nettoient à la fin (neutre-app.sh).
"$SRCROOT/../../scripts/dependances-mac.sh" "$DST"/*.dylib "$DST/plugins"
