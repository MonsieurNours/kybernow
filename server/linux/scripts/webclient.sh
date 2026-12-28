# shellcheck shell=bash
# Client web de Kyber de la Station Linux (lu, source, par package.sh et
# run-station.sh) : la page /link/ d'Admin et les invités par navigateur
# chargent son moteur, que kycontroller sert depuis le dossier `webclient` à
# côté de son `bin` (kycontroller, webclient.rs).
#
# Même contenu que les Stations Windows et Mac : le webclient officiel de
# Kyber 0.30 (third_party/payload/kyber-0.30.0/webclient, seul à avoir
# audio_worklet.js et spinlock.js), recouvert par notre moteur corrigé
# (third_party/kyber-web-out, compilé sur le Mac par
# server/kyber-patches/build.sh ; il ne dépend d'aucun système).

# Fichiers que demande la page /link/ : l'empaquetage s'arrête s'il en manque un.
KYBER_LINUX_WEBCLIENT_FILES="kyclient_wasm.js kyclient_wasm_bg.wasm audio_worklet.js spinlock.js"

# kyber_linux_webclient_complet <webclient> : tous ses fichiers sont là.
kyber_linux_webclient_complet() {
    local f
    for f in $KYBER_LINUX_WEBCLIENT_FILES; do
        [ -s "$1/$f" ] || { echo "Client web de Kyber incomplet : $1/$f absent" >&2; return 1; }
    done
}

# kyber_linux_webclient_sources <racine du dépôt> : la base et le moteur sont là.
kyber_linux_webclient_sources() {
    local official="$1/third_party/payload/kyber-0.30.0/webclient" engine="$1/third_party/kyber-web-out" f
    for f in "$official/audio_worklet.js" "$official/spinlock.js" "$engine/kyclient_wasm.js" "$engine/kyclient_wasm_bg.wasm"; do
        [ -s "$f" ] || { echo "Client web de Kyber absent : $f (Kyber 0.30 pour Windows dans third_party/payload, moteur par server/kyber-patches/build.sh ; docs/build-notes.md)" >&2; return 1; }
    done
}

# kyber_linux_webclient <racine du dépôt> <dossier webclient à remplir>
kyber_linux_webclient() {
    kyber_linux_webclient_sources "$1" || return 1
    rm -rf "$2" && mkdir -p "$2" || return 1
    cp -RL "$1/third_party/payload/kyber-0.30.0/webclient/." "$2/" || return 1
    cp -RL "$1/third_party/kyber-web-out/." "$2/" || return 1
    # Droits du dossier partagé du Mac : lisible par tous, rien d'exécutable.
    find "$2" -type d -exec chmod 755 {} + && find "$2" -type f -exec chmod 644 {} + || return 1
    kyber_linux_webclient_complet "$2"
}
