#!/bin/bash
# Banc de la connexion directe dans de vrais réseaux Linux (docs/connexion-directe.md,
# « Banc ») : un petit Internet en espaces de noms, des box en nftables, des
# retards et des pertes en netem. En root, sur une machine d'essai ; rien ne sort
# de la machine, et tout est défait à la fin.
#
#   banc-reseaux.sh <binaire banc_direct> [cas…]
#   REEL=<binaire retard-reseau-reel> banc-reseaux.sh <binaire banc_direct> k-sain…
#
# Les cas « k- » font passer le vrai transport de Kyber (tools/retard-reseau/reel) :
# l'un après l'autre, et chacun deux fois, par le relais seul puis avec le direct
# demandé à la dixième seconde. Ce qui arrive au direct n'arrive qu'à lui.
#   DUREE=40 MBIT=20 DIRECT=10 ESSAIS=6   secondes mesurées, débit de l'image, seconde où
#   le direct est demandé (la mesure commence vers la sixième)
#   COMPTEURS=1   ce que chaque machine a jeté faute de place, et le processeur pris
#   TAMPONS=8388608   tampons UDP du système pendant le banc (remis comme avant à la fin)
#   « k-temoin » : le même transport sans tunnel, de l'appareil au relais, à jouer avant et après ;
#   COURT=1 : sur 7 ms, comme le direct, au lieu de 12
#
# Trajets : 12 ms par bout vers le relais (48 ms d'aller-retour par lui), 7 ms
# d'une box à l'autre (14 ms).
set -u
bin="${1:?binaire banc_direct}"; shift
[ "$(id -u)" = 0 ] || { echo "en root, sur une machine d'essai" >&2; exit 1; }
for t in ip tc nft; do command -v $t >/dev/null || { echo "il manque $t" >&2; exit 1; }; done
work="$(mktemp -d /tmp/kn-banc.XXXXXX)"
kyber="k-sain k-lointain k-perte-0,05 k-perte-0,5 k-bride k-coupure k-pause"
all="ordinaires double telephone telephones ipv6 udp_bloque pertes gigue coupure relais_coupe reseau"

# Ce que le noyau a jeté dans chaque machine, et ce que chaque programme a pris de processeur.
compteurs() {
    [ -n "${COMPTEURS:-}" ] || return 0
    local ns pid
    echo "             charge $(cut -d' ' -f1-3 /proc/loadavg)"
    for ns in station relais pont; do # les réveils en retard de plus de 50 ms
        [ -f "$2/gel-$ns" ] && echo "             gels $ns : machine $(grep -c machine "$2/gel-$ns"), tâche $(grep -c tâche "$2/gel-$ns") $(tail -4 "$2/gel-$ns" | tr '\n' ',')"
    done
    for ns in h relais a; do
        echo "             $ns : $(ip netns exec "$1$ns" awk '/^Udp:/ { if (n++) for (i = 2; i <= NF; i++) { if (k[i] ~ /Errors|OutDatagrams/) printf "%s=%s ", k[i], $i } else for (i = 2; i <= NF; i++) k[i] = $i }' /proc/net/snmp)"
        # Par socket : port local, paquets jetés, octets en attente.
        ip netns exec "$1$ns" awk 'FNR > 1 && $NF > 0 { print "               socket " $2 " vers " $3 " (hexa) : " $NF " jetés" }' /proc/net/udp /proc/net/udp6
        for pid in $(ip netns pids "$1$ns"); do echo "               $(ps -o pcpu=,nlwp=,args= -p "$pid" | cut -c1-90)"; done
        ip netns exec "$1$ns" tc -s qdisc show | awk '/^qdisc/ { q = $2 " " $5 } /dropped/ { split($0, d, "dropped "); if (d[2] + 0 > 0) print "               " q " : " d[2] + 0 " jetés" }'
    done
}

# Le vrai transport de Kyber dans le tunnel : $1 le cas, $4 « relais » ou « direct ».
image() {
    local cas="$1" p="$2" d="$3" mode="$4" secs=$((${DUREE:-40} + 14)) mbit="${MBIT:-20}" ask="" app
    [ "$mode" = direct ] && ask="direct=${DIRECT:-10} debit=$((mbit * 1000)) essais=${ESSAIS:-6}"
    # shellcheck disable=SC2086
    ip netns exec "${p}a" "$bin" pont "$d" 9.9.9.9:443 $secs $ask >"$d/pont.json" 2>"$d/pont.log" &
    local pont=$!
    for _ in $(seq 60); do [ -s "$d/kyber" ] && break; sleep 0.1; done
    ip netns exec "${p}a" "$REEL" app "$(cat "$d/kyber")" nom="$mode" duree="${DUREE:-40}" mbit="$mbit" >"$d/image.txt" 2>"$d/image.log" &
    app=$!
    # D'une box à l'autre, et seulement là : le relais ne sent rien.
    entre() { ip netns exec "${p}net" nft "table ip c { chain f { type filter hook forward priority 0; ip saddr { 82.1.1.1, 90.2.2.2 } ip daddr { 82.1.1.1, 90.2.2.2 } $1 drop; }; }"; }
    case "$cas" in
        k-perte-0,05) sleep 20; entre "numgen random mod 10000 < 5" ;;
        k-perte-0,5) sleep 20; entre "numgen random mod 1000 < 5" ;;
        k-bride) # les trois quarts du débit de l'image, et presque pas de réserve (celle de nft vaut une seconde)
            for x in "a 82.1.1.1" "h 90.2.2.2"; do
                ip netns exec "${p}net" tc qdisc add dev "${x% *}" clsact
                ip netns exec "${p}net" tc filter add dev "${x% *}" egress protocol ip u32 match ip src "${x#* }/32" police rate $((mbit * 750))kbit burst 60k drop flowid :1
            done ;;
        k-coupure) sleep 25; entre "" ;;
        k-pause) # le Wi-Fi de l'app se tait 200 ms, dix fois, sur tous les chemins
            sleep 20; for _ in $(seq 10); do
                ip netns exec "${p}ba" tc qdisc change dev up root netem limit 20000 delay 1750us loss 100%
                ip netns exec "${p}net" tc qdisc change dev a root netem limit 20000 delay 3500us loss 100%; sleep 0.2
                ip netns exec "${p}ba" tc qdisc change dev up root netem limit 20000 delay 1750us loss 0%
                ip netns exec "${p}net" tc qdisc change dev a root netem limit 20000 delay 3500us loss 0%; sleep 1.8
            done ;;
    esac
    wait $app
    compteurs "$p" "$d" >"$d/compteurs"
    echo "$cas  $(cat "$d/image.txt" 2>/dev/null | grep . || echo "$mode échec : $(tail -2 "$d/image.log" "$d/pont.log" | tr '\n' ' ')")"
    cat "$d/compteurs"
    wait $pont
    [ "$mode" = direct ] && { [ -n "${BAVARD:-}" ] && sed "s/^/             /" "$d/pont.json" || echo "             $(tail -1 "$d/pont.json")"; }
}

# Un cas dans ses propres espaces de noms : $1 le nom, $2 un préfixe court.
run() {
    p="$2" # pas `local` : le ménage de la fin en a besoin
    local cas="$1" d="$work/$1" home=masquerade away=masquerade double=0 v6=0 block=0 loss="" jitter="" secs=5
    mkdir -p "$d"
    case "$cas" in
        ordinaires) ;;
        double) double=1 ;;
        telephone) away="masquerade fully-random" ;;
        telephones) home="masquerade fully-random"; away="masquerade fully-random" ;;
        ipv6) home="masquerade fully-random"; away="masquerade fully-random"; v6=1 ;;
        udp_bloque) block=1 ;;
        pertes) loss="loss 0.5%" ;;
        gigue) jitter="8ms" ;;
        coupure|relais_coupe) secs=14 ;;
        reseau) secs=16 ;;
        k-*) ;;
        *) echo "cas inconnu : $cas" >&2; return 1 ;;
    esac
    # net : Internet. relais. bh, ba, bm : les box de la maison, d'ailleurs, du
    # téléphone. h : l'ordinateur. a : l'appareil. (dh, da : second étage.)
    local ns; for ns in net relais bh ba bm h a dh da; do ip netns add "$p$ns"; ip -n "$p$ns" link set lo up; done
    trap 'for ns in net relais bh ba bm h a dh da; do ip netns pids "$p$ns" 2>/dev/null | xargs -r kill 2>/dev/null; done; sleep 0.3; for ns in net relais bh ba bm h a dh da; do ip netns del "$p$ns" 2>/dev/null; done' EXIT
    link() { ip link add name "$2" netns "$p$1" type veth peer name "$4" netns "$p$3"; ip -n "$p$1" addr add "$5" dev "$2"; ip -n "$p$3" addr add "$6" dev "$4"; ip -n "$p$1" link set dev "$2" up; ip -n "$p$3" link set dev "$4" up; }
    link net r relais up 9.9.9.1/24 9.9.9.9/24
    link net h bh up 82.1.1.254/24 82.1.1.1/24
    link net a ba up 90.2.2.254/24 90.2.2.2/24
    link net m bm up 37.3.3.254/24 37.3.3.3/24
    if [ $double = 1 ]; then
        link bh in dh up 100.64.1.1/24 100.64.1.2/24; link dh in h up 192.168.1.1/24 192.168.1.20/24
        link ba in da up 100.64.2.1/24 100.64.2.2/24; link da in a up 10.0.0.1/24 10.0.0.7/24
        ip -n "${p}dh" route add default via 100.64.1.1; ip -n "${p}da" route add default via 100.64.2.1
    else
        link bh in h up 192.168.1.1/24 192.168.1.20/24; link ba in a up 10.0.0.1/24 10.0.0.7/24
    fi
    link bm in a mob 10.9.0.1/24 10.9.0.7/24
    ip -n "${p}relais" route add default via 9.9.9.1; ip -n "${p}bh" route add default via 82.1.1.254
    ip -n "${p}ba" route add default via 90.2.2.254; ip -n "${p}bm" route add default via 37.3.3.254
    ip -n "${p}h" route add default via 192.168.1.1; ip -n "${p}a" route add default via 10.0.0.1
    for ns in net bh ba bm dh da; do ip netns exec "$p$ns" sysctl -qw net.ipv4.ip_forward=1 net.ipv6.conf.all.forwarding=1; done
    # Une box jette ce qu'elle n'attend pas, sans répondre, comme les vraies : sinon
    # le noyau garde la trace de la sonde arrivée trop tôt, et change le port de la nôtre.
    box() { # espace, NAT : sortie masquée, entrée seulement en réponse
        ip netns exec "$p$1" nft -f - <<N
table inet box {
  chain sortie { type nat hook postrouting priority 100; meta nfproto ipv4 oifname "up" $2; }
  chain entree { type filter hook input priority 0; policy drop; ct state established,related accept; iifname { "in", "lo" } accept; meta l4proto ipv6-icmp accept; }
  chain passe { type filter hook forward priority 0; policy drop; ct state established,related accept; iifname "in" $3 accept; }
}
N
    }
    local no=""; [ $block = 1 ] && no='meta l4proto != udp'
    box bh "$home" ""; box ba "$away" "$no"; box bm "masquerade" ""
    if [ $double = 1 ]; then box dh masquerade ""; box da masquerade ""; fi
    if [ $v6 = 1 ]; then
        six() { ip -n "$p$1" -6 addr add "$2" dev "$3" nodad; }
        six net 2a01:e0a:1::1/64 h; six bh 2a01:e0a:1::2/64 up; six bh 2a01:e0a:11::1/64 in; six h 2a01:e0a:11::20/64 up
        six net 2a01:e0a:2::1/64 a; six ba 2a01:e0a:2::2/64 up; six ba 2a01:e0a:22::1/64 in; six a 2a01:e0a:22::7/64 up
        ip -n "${p}net" -6 route add 2a01:e0a:11::/64 via 2a01:e0a:1::2; ip -n "${p}net" -6 route add 2a01:e0a:22::/64 via 2a01:e0a:2::2
        ip -n "${p}bh" -6 route add default via 2a01:e0a:1::1; ip -n "${p}h" -6 route add default via 2a01:e0a:11::1
        ip -n "${p}ba" -6 route add default via 2a01:e0a:2::1; ip -n "${p}a" -6 route add default via 2a01:e0a:22::1
    fi
    # Retards sur les prises d'Internet : vers le relais 12 ms par bout ; d'une
    # box à l'autre 7 ms (3,5 + 3,5), le relais ajoutant 8,5 de son côté.
    local x; for x in h a m; do ip netns exec "${p}net" tc qdisc add dev $x root netem limit 20000 delay 3500us $jitter $loss; done
    for x in bh ba bm; do ip netns exec "$p$x" tc qdisc add dev up root netem limit 20000 delay 1750us; done
    ip netns exec "${p}net" tc qdisc add dev r root netem limit 20000 delay 8500us
    # Chaque bout découpe d'abord ses envois groupés (GSO), par une ligne très
    # rapide : sinon une perte emporterait dix paquets d'un coup.
    for x in "h up" "a up" "a mob" "relais up"; do
        ip netns exec "$p${x% *}" tc qdisc add dev "${x#* }" root handle 1: tbf rate 4gbit burst 3000 limit 40mb
    done
    ip netns exec "${p}relais" tc qdisc add dev up parent 1:1 handle 10: netem limit 20000 delay 8500us
    if [ "$cas" = k-lointain ]; then # 90 ms par le relais, à l'aller
        ip netns exec "${p}net" tc qdisc change dev r root netem limit 20000 delay 39500us
        ip netns exec "${p}relais" tc qdisc change dev up parent 1:1 handle 10: netem limit 20000 delay 39500us
    fi

    ip netns exec "${p}relais" "$bin" relais "$d" 9.9.9.9:443 >"$d/relais.log" 2>&1 &
    for _ in $(seq 50); do [ -s "$d/relais.pem" ] && break; sleep 0.1; done; sleep 0.3
    if [ "$cas" = k-temoin ]; then
        if [ -n "${COURT:-}" ]; then # le trajet du direct, 7 ms
            ip netns exec "${p}net" tc qdisc change dev r root netem limit 20000 delay 3500us
            ip netns exec "${p}relais" tc qdisc change dev up parent 1:1 handle 10: netem limit 20000 delay 3500us
        fi
        ip netns exec "${p}relais" "$REEL" station 9.9.9.9:7000 >"$d/kyber.log" 2>&1 &
        sleep 1; ip netns exec "${p}a" "$REEL" app 9.9.9.9:7000 nom=temoin duree="${DUREE:-40}" mbit="${MBIT:-20}" 2>"$d/image.log" | sed "s/^/$cas  /"
        compteurs "$p" "$d"; return
    fi
    local source="${MBIT:-20}"
    if [[ $cas = k-* ]]; then
        source="$source kyber=127.0.0.1:7000"
        ip netns exec "${p}h" "$REEL" station 127.0.0.1:7000 >"$d/kyber.log" 2>&1 &
    fi
    # shellcheck disable=SC2086
    ip netns exec "${p}h" "$bin" station "$d" 9.9.9.9:443 $source >"$d/station.log" 2>&1 &
    for _ in $(seq 50); do [ -s "$d/station" ] && break; sleep 0.1; done; sleep 1.5
    if [[ $cas = k-* ]]; then image "$cas" "$p" "$d" "$3"; return; fi
    ip netns exec "${p}a" "$bin" app "$d" 9.9.9.9:443 $secs >"$d/app.json" 2>"$d/app.log" &
    local app=$!
    case "$cas" in
        coupure) # d'une box à l'autre : plus rien, puis de nouveau
            sleep 7; ip netns exec "${p}net" nft 'table ip c { chain f { type filter hook forward priority 0; ip saddr 82.1.1.1 ip daddr 90.2.2.2 drop; ip saddr 90.2.2.2 ip daddr 82.1.1.1 drop; }; }'
            sleep 4; ip netns exec "${p}net" nft delete table ip c ;;
        relais_coupe) # le relais disparaît six secondes
            sleep 7; ip -n "${p}net" link set dev r down; sleep 6; ip -n "${p}net" link set dev r up; ip -n "${p}relais" route replace default via 9.9.9.1 ;;
        reseau) # du Wi-Fi à la 4G
            sleep 7; ip -n "${p}a" route replace default via 10.9.0.1; ip -n "${p}a" link set dev up down ;;
    esac
    wait $app
    [ -n "${BAVARD:-}" ] && sed "s/^/    /" "$d/app.json" "$d/app.log"
    printf '%-13s %s\n' "$cas" "$(tail -1 "$d/app.json" 2>/dev/null | grep . || echo "échec : $(tail -2 "$d/app.log" | tr '\n' ' ')")"
}

if [ -n "${TAMPONS:-}" ]; then
    avant="$(sysctl net.core.rmem_default net.core.wmem_default | tr -d ' ')"
    # shellcheck disable=SC2086,SC2154
    trap 'sysctl -qw $avant' EXIT
    sysctl -qw net.core.rmem_default="$TAMPONS" net.core.wmem_default="$TAMPONS"
fi

# Quatre cas à la fois, chacun dans son sous-shell et ses espaces.
i=0
[ -n "${REEL:-}" ] && all="$all $kyber"
# shellcheck disable=SC2086 # la liste d'office se découpe en mots
[ $# -gt 0 ] || set -- $all
for cas in "$@"; do
    i=$((i + 1))
    if [[ $cas = k-* ]]; then
        # Seul : on mesure des millisecondes.
        wait; modes="${MODES:-relais direct}"; [ "$cas" = k-temoin ] && modes=temoin
        for mode in $modes; do ( run "$cas" "kn$i" "$mode" ); rm -rf "${work:?}/$cas"; done
        continue
    fi
    ( run "$cas" "kn$i" ) &
    [ $((i % 4)) = 0 ] && wait
done
wait
rm -rf "${work:?}"
