#!/bin/bash
# Le banc réel (README.md) : la Station et l'app d'essai dans deux espaces de
# noms, un réseau imparfait entre elles. Linux, en administrateur, avec
# iproute2 ; ne touche à aucune interface de la machine, efface ce qu'il crée.
#
#   sudo ./banc.sh <programme avant> <programme après> [cas…]
#
# Chaîne : station — r1 (pertes, délai) — r2 (ligne) — app. La première sortie
# découpe les envois groupés (GSO) : sinon une perte emporterait dix paquets.
set -euo pipefail
[ $# -ge 2 ] || { sed -n '2,9p' "$0"; exit 64; }
AVANT=$1 APRES=$2; shift 2
FILTRE=("$@")
DUREE=${DUREE:-40}
NS=kn-retard

net() { ip netns exec "$NS-$1" "${@:2}"; }
efface() {
    jobs -p | xargs -r kill 2>/dev/null || true
    for n in station r1 r2 app; do
        ip netns pids "$NS-$n" 2>/dev/null | xargs -r kill 2>/dev/null || true
        ip netns del "$NS-$n" 2>/dev/null || true
    done
}
trap efface EXIT
efface

for n in station r1 r2 app; do ip netns add "$NS-$n"; net $n ip link set lo up; done
lien() { # a b adresse-a adresse-b
    ip link add "vers-$2" netns "$NS-$1" type veth peer name "vers-$1" netns "$NS-$2"
    net "$1" ip addr add "$3/24" dev "vers-$2"; net "$2" ip addr add "$4/24" dev "vers-$1"
    net "$1" ip link set "vers-$2" up; net "$2" ip link set "vers-$1" up
}
lien station r1 10.71.1.1 10.71.1.2
lien r1 r2 10.71.2.1 10.71.2.2
lien r2 app 10.71.3.1 10.71.3.2
net r1 sysctl -qw net.ipv4.ip_forward=1; net r2 sysctl -qw net.ipv4.ip_forward=1
net station ip route add default via 10.71.1.2
net r1 ip route add 10.71.3.0/24 via 10.71.2.2
net r2 ip route add 10.71.1.0/24 via 10.71.2.1
net app ip route add default via 10.71.3.1
net station tc qdisc add dev vers-r1 root tbf rate 4gbit burst 3000 limit 40mb

# reseau <aller-retour ms> <pertes netem> <ligne Mbit/s, 0 : aucune>
# La ligne : « 15 » garde 100 ms dans la box, « 15:3000 » trois secondes,
# « 15@ » est l'ordinateur même (Wi-Fi) : la file y est la place d'envoi du
# socket, que Linux plafonne (net.core.wmem_max) ; 8 Mio comme sous Windows :
# sysctl net.core.wmem_max=8388608 le temps de l'essai.
reseau() {
    local ligne=$3 garde=100
    case $ligne in *:*) garde=${ligne#*:}; ligne=${ligne%%:*} ;; esac
    net station tc qdisc replace dev vers-r1 root tbf rate 4gbit burst 3000 limit 40mb
    case $ligne in *@) net station tc qdisc replace dev vers-r1 root tbf rate "${ligne%@}mbit" burst 4000 limit 40mb; ligne=0 ;; esac
    net r1 tc qdisc del dev vers-r2 root 2>/dev/null || true
    net r2 tc qdisc del dev vers-app root 2>/dev/null || true
    net app tc qdisc del dev vers-r2 root 2>/dev/null || true
    local moitie; moitie=$(awk "BEGIN { print $1 / 2 }")
    # shellcheck disable=SC2086
    [ "$1 $2" = "0 " ] || net r1 tc qdisc add dev vers-r2 root netem limit 100000 delay "${moitie}ms" $2
    [ "$1" = 0 ] || net app tc qdisc add dev vers-r2 root netem limit 100000 delay "${moitie}ms"
    [ "$ligne" = 0 ] || net r2 tc qdisc add dev vers-app root tbf rate "${ligne}mbit" burst 4000 latency "${garde}ms"
}

# Un envoi de fichiers, de l'ordinateur vers la maison de l'app.
voisin() {
    net app python3 -c "
import socket
s = socket.create_server(('10.71.3.2', 7100))
while True:
    c = s.accept()[0]
    while c.recv(1 << 16): pass" &
    sleep 0.5
    net station python3 -c "
import socket
c = socket.create_connection(('10.71.3.2', 7100))
while True: c.sendall(bytes(1 << 16))" &
}

cas() { # nom, aller-retour, pertes, ligne, voisin, réglages de l'app…
    local nom=$1 rtt=$2 pertes=$3 ligne=$4 fichiers=$5; shift 5
    if [ ${#FILTRE[@]} -gt 0 ]; then
        local f garde=0; for f in "${FILTRE[@]}"; do [[ $nom == *"$f"* ]] && garde=1; done
        [ $garde = 1 ] || return 0
    fi
    echo "-- $nom : aller-retour $rtt ms, pertes « ${pertes:-aucune} », ligne $ligne Mbit/s ; $*"
    reseau "$rtt" "$pertes" "$ligne"
    local v prog
    for v in avant après; do
        [ $v = avant ] && prog=$AVANT || prog=$APRES
        net station "$prog" station 10.71.1.1:7000 2>/dev/null &
        [ "$fichiers" = 0 ] || voisin 2>/dev/null
        sleep 1
        net app timeout $((DUREE + 30)) "$prog" app 10.71.1.1:7000 nom=$v duree="$DUREE" "$@" || echo "$v    échec"
        for n in station app; do ip netns pids "$NS-$n" | xargs -r kill 2>/dev/null || true; done
        wait 2>/dev/null || true
    done
}

cas cable          0  "" 0    0 mbit=60
cas cable-120      0  "" 0    0 mbit=150 ips=120
cas cable-pyrowave 0  "" 0    0 mbit=300 tout=1
cas maison         1  "" 1000 0 mbit=60
cas perte-0,05     48 "loss 0.05%" 0 0
cas perte-0,5      48 "loss 0.5%"  0 0
cas rafales-0,05   48 "loss gemodel 0.005% 10%" 0 0
cas rafales-0,5    48 "loss gemodel 0.05% 10%"  0 0
cas ligne-15       48 "" 15 0
cas bureau-cable   0  "" 0    0 mbit=60 fiable=1
cas bureau-perte   48 "loss 0.05%" 0 0 fiable=1
cas bureau-ligne   48 "" 15 0 fiable=1
cas bureau-fichiers 48 "" 50 1 fiable=1
cas ligne-15-fixe  48 "" 15 0 auto=0
cas fichiers-50    48 "" 50 1
cas cle-4k         20 "" 80 0 mbit=60 cle=8 invalide=0
cas cle-4k-perte   20 "loss 0.05%" 80 0 mbit=60 cle=8 invalide=0
cas file-box       48 "" 15:3000 0
cas file-ici       48 "" 15@ 0
cas file-ici-5     48 "" 5@ 0
cas file-ici-50    4  "" 50@ 0 mbit=80
