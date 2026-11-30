#!/bin/sh
# Mise à jour du relais (service « updater » du docker-compose.yml) : une fois
# par nuit, à RELAY_UPDATE_HOUR (UTC), reprend la dernière image du relais et
# ne relance le conteneur que si elle a changé. Le certificat (lego) et les
# réglages (.env, config/) ne sont pas touchés.
#
# Rien n'est repris (audit du 27/11, REL-20 et REL-28) :
# - quand l'image est épinglée par son empreinte (RELAY_IMAGE=…@sha256:…) ;
# - quand l'image en place a été construite ici, depuis les sources (aucune
#   empreinte de registre) : la mise à jour ne l'écrase pas ;
# - quand RELAY_COSIGN_KEY nomme une clé publique cosign (chemin dans ce
#   dossier) et que la signature de la nouvelle image ne s'y vérifie pas :
#   l'image précédente reprend son étiquette, le relais reste tel quel.
#
# RELAY_IMAGE, RELAY_AUTO_UPDATE et RELAY_COSIGN_KEY sont relus dans .env à
# chaque passage : les valeurs reçues au démarrage du conteneur peuvent dater
# d'avant un changement d'image. Le 30/11, updater avait ainsi gardé « latest »
# et remis un relais trop ancien pour sa base.
set -u
hour="$(printf '%02d' "${RELAY_UPDATE_HOUR:-4}")"
cosign_image="${RELAY_COSIGN_IMAGE:-ghcr.io/sigstore/cosign/cosign:v2.4.1}"
start_image="${RELAY_IMAGE:-ghcr.io/monsieurnours/kybernow-relay:latest}"
start_auto="${RELAY_AUTO_UPDATE:-yes}"
start_key="${RELAY_COSIGN_KEY:-}"

# Valeur d'un réglage dans .env, ou celle du démarrage quand il n'y est pas.
setting() {
  value=""
  [ -r .env ] && value="$(sed -n "s/^[[:space:]]*$1[[:space:]]*=[[:space:]]*//p" .env | tail -n 1 |
    tr -d '\r' | sed -e 's/[[:space:]]#.*$//' -e 's/[[:space:]]*$//' -e 's/^"\(.*\)"$/\1/' -e "s/^'\(.*\)'\$/\1/")"
  printf '%s' "${value:-$2}"
}

# RELAY_IMAGE est exporté : docker compose le préfère à .env.
refresh() {
  image="$(setting RELAY_IMAGE "$start_image")"
  auto="$(setting RELAY_AUTO_UPDATE "$start_auto")"
  RELAY_COSIGN_KEY="$(setting RELAY_COSIGN_KEY "$start_key")"
  export RELAY_IMAGE="$image" RELAY_COSIGN_KEY
}

# L'image en place vient-elle d'un registre ? (construite ici : aucune empreinte de registre)
built_here() {
  id="$(docker image inspect --format '{{.Id}}' "$image" 2>/dev/null)" || return 1
  [ -n "$id" ] && [ "$(docker image inspect --format '{{len .RepoDigests}}' "$image" 2>/dev/null)" = "0" ]
}

# Vérifie la signature cosign de l'image tirée, si une clé est donnée.
signed() {
  [ -z "${RELAY_COSIGN_KEY:-}" ] && return 0
  digest="$(docker image inspect --format '{{index .RepoDigests 0}}' "$image" 2>/dev/null)" || return 1
  [ -n "$digest" ] || return 1
  docker run --rm -v "$PWD/${RELAY_COSIGN_KEY}:/cle.pub:ro" "$cosign_image" verify --key /cle.pub "$digest" >/dev/null
}

echo "mise à jour du relais chaque nuit à ${hour} h (UTC)"
last=""
while true; do
  today="$(date -u +%F)"
  if [ "$(date -u +%H)" = "$hour" ] && [ "$today" != "$last" ]; then
    last="$today"
    refresh
    if [ "$auto" != "yes" ]; then
      echo "$(date -u '+%F %T') mise à jour automatique coupée (RELAY_AUTO_UPDATE)"
    elif case "$image" in *@sha256:*) true ;; *) false ;; esac; then
      echo "$(date -u '+%F %T') image épinglée par son empreinte ($image) : pas de mise à jour automatique"
    elif built_here; then
      echo "$(date -u '+%F %T') image construite ici ($image) : pas de mise à jour automatique" >&2
    else
      before="$(docker image inspect --format '{{.Id}}' "$image" 2>/dev/null || true)"
      if docker compose pull --quiet relay; then
        if signed; then
          docker compose up -d --no-build relay && echo "$(date -u '+%F %T') relais à jour"
        else
          echo "$(date -u '+%F %T') signature de la nouvelle image refusée : le relais reste tel quel" >&2
          [ -n "$before" ] && docker tag "$before" "$image"
        fi
      else
        echo "$(date -u '+%F %T') image du relais introuvable, nouvel essai demain" >&2
      fi
    fi
  fi
  sleep 600
done
