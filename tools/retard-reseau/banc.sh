#!/bin/bash
# Le banc réel (README.md) : la Station et l'app d'essai dans deux espaces de
# noms, un réseau imparfait entre elles. Linux, en administrateur, avec
# iproute2 ; ne touche à aucune interface de la machine, efface ce qu'il crée.
#
#   sudo ./banc.sh <programme avant> <programme après> [cas…]
#   CROISE=1 : en plus, la Station d'après face à l'app d'avant (« croisé »),
#   puis l'inverse.
#
# Chaîne : station — r1 (pertes, délai) — r2 (ligne) — app. La première sortie
# découpe les envois groupés (GSO) : sinon une perte emporterait dix paquets.
set -euo pipefail
[ $# -ge 2 ] || { sed -n '2,11p' "$0"; exit 64; }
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
# L'aller-retour : « 14>130 » passe de 14 à 130 ms au milieu de l'essai.
# La ligne : « 200!300 » s'arrête 300 ms toutes les 4 s, sans rien perdre.
# La ligne : « 15 » garde 100 ms dans la box, « 15:3000 » trois secondes,
# « 15@ » est l'ordinateur même (Wi-Fi) : la file y est la place d'envoi du
# socket, que Linux plafonne (net.core.wmem_max) ; 8 Mio comme sous Windows :
# sysctl net.core.wmem_max=8388608 le temps de l'essai.
reseau() {
    local ligne=$3 garde=100 rtt=${1%%>*} arret=0
    case $ligne in *!*) arret=${ligne#*!}; ligne=${ligne%%!*} ;; esac
    case $ligne in *:*) garde=${ligne#*:}; ligne=${ligne%%:*} ;; esac
    net station tc qdisc replace dev vers-r1 root tbf rate 4gbit burst 3000 limit 40mb
    case $ligne in *@) net station tc qdisc replace dev vers-r1 root tbf rate "${ligne%@}mbit" burst 4000 limit 40mb; ligne=0 ;; esac
    net r1 tc qdisc del dev vers-r2 root 2>/dev/null || true
    net r2 tc qdisc del dev vers-app root 2>/dev/null || true
    net app tc qdisc del dev vers-r2 root 2>/dev/null || true
    local moitie; moitie=$(awk "BEGIN { print $rtt / 2 }")
    # shellcheck disable=SC2086
    [ "$rtt $2" = "0 " ] || net r1 tc qdisc add dev vers-r2 root netem limit 100000 delay "${moitie}ms" $2
    [ "$rtt" = 0 ] || net app tc qdisc add dev vers-r2 root netem limit 100000 delay "${moitie}ms"
    [ "$ligne" = 0 ] || net r2 tc qdisc add dev vers-app root tbf rate "${ligne}mbit" burst 4000 latency "${garde}ms"
    CHANGE=$1 ARRET=$arret LIGNE=$ligne
}

# Attend sans lancer de programme.
attends() { read -r -t "$1" _ <> <(:) || true; }

# Ce que le réseau fait pendant l'essai.
pendant() {
    if [[ $CHANGE == *">"* ]]; then
        local m; m=$(awk "BEGIN { print ${CHANGE#*>} / 2 }")
        attends $((DUREE / 2))
        net r1 tc qdisc change dev vers-r2 root netem limit 100000 delay "${m}ms"
        net app tc qdisc change dev vers-r2 root netem limit 100000 delay "${m}ms"
    fi
    [ "$ARRET" != 0 ] || return 0
    while :; do
        attends 4
        net r2 tc qdisc change dev vers-app root tbf rate 1kbit burst 4000 limit 40mb
        attends "$(awk "BEGIN { print $ARRET / 1000 }")"
        net r2 tc qdisc change dev vers-app root tbf rate "${LIGNE}mbit" burst 4000 limit 40mb
        net r2 ping -c 1 -W 1 10.71.3.2 >/dev/null || true # la file repart, même si rien n'arrive
    done
}

# L'arrêt dure-t-il ce qu'on croit ? Un paquet toutes les 5 ms (2 Mbit/s :
# assez pour vider la réserve de la ligne), sans Kyber.
mesure_arret() {
    net app timeout 8 python3 -c "
import socket, time
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); s.bind(('10.71.3.2', 7200)); s.settimeout(3)
trous = []; avant = None; n = 0
try:
    while True:
        d = s.recv(1500); t = time.monotonic(); n += 1
        if avant and t - avant > 0.05: trous.append((t - avant) * 1000)
        avant = t
        if d == b'fin': break
except TimeoutError: trous.append(-1)
print('       arrêts mesurés :', ', '.join(f'{x:.0f} ms' for x in trous) or 'aucun', f'({n} paquets reçus)', flush=True)" &
    local lecteur=$!
    pendant 2>/dev/null &
    local change=$!
    net station python3 -c "
import socket, time
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
for i in range(1300): s.sendto(b'x' * 1200, ('10.71.3.2', 7200)); time.sleep(0.005)
s.sendto(b'fin', ('10.71.3.2', 7200))"
    wait "$lecteur" 2>/dev/null || true
    kill "$change" 2>/dev/null || true
}

# Témoin : la machine entière se fige parfois (machine virtuelle). Une ligne
# après l'essai, si cela arrive ; à rejouer alors.
temoin() {
    python3 -c "
import signal, sys, time
gels = []
def fin(*_):
    if gels: print(f'       témoin : {len(gels)} gels de plus de 30 ms, {max(gels):.0f} ms au pire', flush=True)
    sys.exit()
signal.signal(signal.SIGTERM, fin)
avant = time.monotonic()
while True:
    time.sleep(0.005)
    t = time.monotonic()
    if t - avant > 0.035: gels.append((t - avant) * 1000)
    avant = t" &
    TEMOIN=$!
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
    local v station app
    [ "${ligne#*!}" = "$ligne" ] || { reseau "$rtt" "$pertes" "$ligne"; mesure_arret; }
    for v in avant après ${CROISE:+croisé inverse}; do
        reseau "$rtt" "$pertes" "$ligne"
        case $v in
            avant) station=$AVANT app=$AVANT ;;
            après) station=$APRES app=$APRES ;;
            croisé) station=$APRES app=$AVANT ;;
            inverse) station=$AVANT app=$APRES ;;
        esac
        net station "$station" station 10.71.1.1:7000 2>>"${TRACE:-/dev/null}" &
        [ "$fichiers" = 0 ] || voisin 2>/dev/null
        sleep 1
        temoin
        pendant 2>/dev/null &
        local change=$!
        net app timeout $((DUREE + 30)) "$app" app 10.71.1.1:7000 nom=$v duree="$DUREE" "$@" || echo "$v    échec"
        kill "$change" "$TEMOIN" 2>/dev/null || true
        wait "$TEMOIN" 2>/dev/null || true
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
cas allonge-90     "14>90"  "" 0 0
cas allonge-130    "14>130" "" 0 0
cas allonge-180    "14>180" "" 0 0
cas allonge-retour "130>14" "" 0 0
cas pause-24       30 "" '24!300' 0
cas presque-300    4  "" 300 0 mbit=250 cle=8 invalide=0
cas bureau-arret   48 "" 15 0 fiable=1 calme=4
cas pause-200      4 "" '200!200' 0 mbit=40
cas pause-300      4 "" '200!300' 0 mbit=40
