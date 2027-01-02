# shellcheck shell=bash
# Cargo sous Rosetta (chroot x86_64 de x86-chroot.sh), à lire par « . » : il lui arrive de se figer pour
# toujours, tous ses programmes finis, sans jamais relever leur fin (répétition de la 0.90.0 : 23 minutes
# sans rien faire). Un programme fini que cargo laisse une minute sans le relever : cargo est arrêté puis
# relancé, deux fois au plus ; il reprend où il en était. Ailleurs qu'en Rosetta, cargo tel quel.
#   KN_ROSETTA=1       posé par x86-chroot.sh
#   KN_GARDE_PAS=10    secondes entre deux regards ; figé au bout de six
cargo() {
    [ "${KN_ROSETTA:-}" = 1 ] || { command cargo "$@"; return; }
    local essai pid code vus avant tours finis p s tube
    tube="$(mktemp -u)"; mkfifo "$tube"; exec 7<> "$tube"; rm -f "$tube"
    for essai in 1 2 3; do
        env cargo "$@" 7>&- & pid=$!
        avant=" " tours=0
        while kill -0 "$pid" 2> /dev/null; do
            read -r -t "${KN_GARDE_PAS:-10}" -u 7 _ || true
            # Les programmes de cargo finis et pas relevés (état Z), par /proc : rien n'est lancé.
            finis=" " vus=0
            # shellcheck disable=SC2013  # une seule ligne de numéros par fil
            for p in $(cat /proc/"$pid"/task/*/children 2> /dev/null); do
                s=""; { read -r s < "/proc/$p/stat"; } 2> /dev/null || continue
                case "${s##*) }" in Z*) finis="$finis$p "; case "$avant" in *" $p "*) vus=1 ;; esac ;; esac
            done
            avant="$finis"
            if [ "$vus" = 1 ]; then tours=$((tours + 1)); else tours=0; fi
            [ "$tours" -lt 6 ] && continue
            echo "cargo figé sous Rosetta (essai $essai) : arrêté" >&2
            kill "$pid" 2> /dev/null || true
            read -r -t 5 -u 7 _ || true
            kill -9 "$pid" 2> /dev/null || true
            break
        done
        code=0; wait "$pid" || code=$?
        [ "$tours" -ge 6 ] || break
        code=124
    done
    exec 7>&-
    return "$code"
}
