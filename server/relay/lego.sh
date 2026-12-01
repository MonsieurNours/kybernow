#!/bin/sh
# Certificat du relais de KyberNow : <domaine> et *.<domaine>. Deux façons :
#
# - par défaut, lego l'obtient de Let's Encrypt par DNS-01, chez l'hébergeur DNS
#   de LEGO_DNS (Gandi par défaut). Obtenu au premier passage, renouvelé 30
#   jours avant l'expiration ; un passage toutes les 12 heures. Gandi : jeton lu
#   dans GANDIV5_PERSONAL_ACCESS_TOKEN_FILE ; un autre hébergeur : un fichier
#   par variable de lego dans secrets/dns (secrets/dns/INFOMANIAK_ACCESS_TOKEN) ;
# - avec RELAY_CERT_DIR, un autre outil s'en occupe déjà (Nginx Proxy Manager,
#   certbot, acme.sh) : lego n'est pas appelé, le certificat est recopié d'ici,
#   puis à chaque fois qu'il change (un passage toutes les 5 minutes).
#
# Le relais relit le certificat de lui-même.
set -eu
: "${RELAY_DOMAIN:?RELAY_DOMAIN manque}"

certs="${KN_LEGO_CERTS:-/certs}"
import="${KN_LEGO_IMPORT:-/import}"
dns="${KN_LEGO_DNS_DIR:-/dns}"
lego="${KN_LEGO_BIN:-/lego}"
out="$certs/certificates"
# Le serveur qui a donné le certificat en place : passer du serveur de test à
# celui de production refait un certificat (un renouvellement garderait celui de
# test, encore valable).
marker="$certs/.lego-server"

# Le relais tourne sans root (utilisateur 65532 de l'image distroless) : il doit
# pouvoir lire la clé, personne d'autre.
give_to_relay() {
  chown -R 65532:65532 "$out"
  chmod 0750 "$out"
  chmod 0640 "$out"/* 2>/dev/null || true
}

# Recopie le certificat et sa clé s'ils ont changé. La copie se fait à côté,
# puis prend la place d'un coup : le relais ne lit jamais un fichier à moitié
# écrit. Une clé d'un autre certificat (copie en plein renouvellement) est
# refusée par le relais, qui garde le sien jusqu'au passage suivant.
import_once() {
  src_crt="$import/$RELAY_CERT"
  src_key="$import/$RELAY_KEY"
  for f in "$src_crt" "$src_key"; do
    if [ ! -s "$f" ]; then
      echo "certificat : $f absent ou vide (RELAY_CERT_DIR, RELAY_CERT, RELAY_KEY dans .env)" >&2
      return 1
    fi
  done
  if ! grep -q -- '-----BEGIN CERTIFICATE-----' "$src_crt"; then
    echo "certificat : $src_crt n'est pas un certificat PEM" >&2
    return 1
  fi
  if ! grep -q -- '-----BEGIN .*PRIVATE KEY-----' "$src_key"; then
    echo "certificat : $src_key n'est pas une clé PEM" >&2
    return 1
  fi
  if cmp -s "$src_crt" "$out/$RELAY_DOMAIN.crt" && cmp -s "$src_key" "$out/$RELAY_DOMAIN.key"; then
    return 0
  fi
  mkdir -p "$out" || return 1
  rm -f "$marker"
  (umask 077 && cp "$src_crt" "$out/.crt.new" && cp "$src_key" "$out/.key.new") || return 1
  # La copie est-elle encore celle de la source ? (renouvelé entre les deux)
  if ! cmp -s "$src_crt" "$out/.crt.new" || ! cmp -s "$src_key" "$out/.key.new"; then
    rm -f "$out/.crt.new" "$out/.key.new"
    echo "certificat : changé pendant la copie, nouvel essai" >&2
    return 1
  fi
  chown 65532:65532 "$out/.crt.new" "$out/.key.new" || return 1
  chmod 0640 "$out/.crt.new" "$out/.key.new" || return 1
  mv -f "$out/.crt.new" "$out/$RELAY_DOMAIN.crt" || return 1
  mv -f "$out/.key.new" "$out/$RELAY_DOMAIN.key" || return 1
  give_to_relay || return 1
  echo "certificat : $src_crt recopié pour le relais"
}

if [ -n "${RELAY_CERT_DIR:-}" ]; then
  : "${RELAY_CERT:?RELAY_CERT manque (le certificat, dans RELAY_CERT_DIR)}"
  : "${RELAY_KEY:?RELAY_KEY manque (la clé, dans RELAY_CERT_DIR)}"
  while true; do
    import_once || echo "certificat : pas recopié, nouvel essai dans 5 minutes" >&2
    [ -z "${KN_LEGO_ONCE:-}" ] || exit 0
    sleep 300
  done
fi

: "${LEGO_EMAIL:?LEGO_EMAIL manque}"

if [ "${LEGO_ACCEPT_TOS:-no}" != "yes" ]; then
  echo "lego : lisez les conditions de Let's Encrypt (https://letsencrypt.org/repository/)," >&2
  echo "       puis mettez LEGO_ACCEPT_TOS=yes dans .env." >&2
  [ -z "${KN_LEGO_ONCE:-}" ] || exit 1
  sleep 3600
  exit 1
fi

# Les accès des autres hébergeurs : secrets/dns/<VARIABLE>, la valeur seule. Les
# noms en majuscules seulement, et ceux du système jamais.
for f in "$dns"/*; do
  [ -f "$f" ] || continue
  name="${f##*/}"
  case "$name" in
    *[!A-Z0-9]* | [0-9]* | PATH | HOME | IFS | LD_) echo "lego : secrets/dns/$name ignoré (pas le nom d'une variable de lego)" >&2; continue ;;
  esac
  value="$(cat "$f")"
  export "$name=$value"
done

server="${LEGO_SERVER:-https://acme-staging-v02.api.letsencrypt.org/directory}"
# Options de lego en plus, LEGO_DNS_OPTS dans .env (séparées par des espaces) :
# vide par défaut. Chez Infomaniak (LEGO_DNS=infomaniak), ses résolveurs et une
# propagation qui n'attend pas le RNS (voir .env.example).
# shellcheck disable=SC2086  # ${LEGO_DNS_OPTS:-} : des options de lego, mot à mot
set -- --email "$LEGO_EMAIL" --server "$server" --dns "${LEGO_DNS:-gandiv5}" \
  ${LEGO_DNS_OPTS:-} \
  --domains "$RELAY_DOMAIN" --domains ".$RELAY_DOMAIN" --path "$certs"

export LEGO_ACCEPT_TOS=true

while true; do
  if [ -f "$out/$RELAY_DOMAIN.crt" ] && [ "$(cat "$marker" 2>/dev/null)" = "$server" ]; then
    "$lego" run "$@" --renew-days 30 || echo "lego : renouvellement manqué, nouvel essai dans 12 heures" >&2
  elif "$lego" run "$@"; then
    echo "$server" > "$marker"
  else
    echo "lego : certificat pas obtenu, nouvel essai dans 12 heures" >&2
  fi
  [ ! -d "$out" ] || give_to_relay
  [ -z "${KN_LEGO_ONCE:-}" ] || exit 0
  sleep 43200
done
