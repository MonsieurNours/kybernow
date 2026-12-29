#!/bin/sh
# Mise à jour du relais (service « updater » du docker-compose.yml) : une fois
# par nuit, à RELAY_UPDATE_HOUR (UTC), reprend la dernière image du relais et
# ne relance le conteneur que si elle a changé. Le certificat (lego) et les
# réglages (.env, config/, secrets/, data/) ne sont jamais touchés.
#
# Rien n'est repris (audit du 27/11, REL-20 et REL-28) :
# - quand l'image est épinglée par son empreinte (RELAY_IMAGE=…@sha256:…) ;
# - quand l'image en place a été construite ici, depuis les sources (aucune
#   empreinte de registre) : la mise à jour ne l'écrase pas ;
# - quand RELAY_COSIGN_KEY nomme une clé publique cosign (chemin dans ce
#   dossier) et que la signature de la nouvelle image ne s'y vérifie pas :
#   l'image précédente reprend son étiquette, le relais reste tel quel.
#
# Les fichiers du compose (depuis décembre 2026, révision 3) : l'image porte
# docker-compose.yml, update.sh et lego.sh, et l'empreinte SHA-256 de chacune
# de leurs versions publiées (compose.sha256). Après une nouvelle image, un
# fichier de ce dossier jamais retouché (empreinte connue) et plus ancien (pour
# le compose : sa révision, KN_RELAY_COMPOSE) est remplacé, l'ancien gardé en
# .bak, puis docker compose up -d. Un fichier retouché à la main : rien n'est
# remplacé, le journal le dit (et le relais aussi, tant que son compose est
# plus ancien que lui).
#
# RELAY_IMAGE, RELAY_AUTO_UPDATE et RELAY_COSIGN_KEY sont relus dans .env à
# chaque passage : les valeurs reçues au démarrage du conteneur peuvent dater
# d'avant un changement d'image. Le 30/11, updater avait ainsi gardé « latest »
# et remis un relais trop ancien pour sa base.
#
# Les journaux du relais (adresses IP des Stations, heures de connexion) ne restent
# que RELAY_LOG_DAYS jours, 30 par défaut. Docker les tourne par taille, sans regarder
# leur âge, et ne les efface qu'avec leur conteneur : la nuit d'avant l'échéance, le
# conteneur du relais est refait, avec la même image (quelques secondes de coupure).
# Même avec RELAY_AUTO_UPDATE=no ou une image épinglée ; 0 : jamais.
#
# Trois usages à la main, depuis ce dossier :
#   sh update.sh compose            reprend tout de suite les fichiers du compose depuis
#                                   l'image du relais, puis docker compose up -d (le passage
#                                   d'un compose d'avant la révision 3, voir README.md)
#   sh update.sh journaux           refait le conteneur du relais si ses journaux ont l'âge
#   sh update.sh fichiers <dossier> reprend les fichiers depuis ce dossier, sans Docker (essais)
set -u
hour="$(printf '%02d' "${RELAY_UPDATE_HOUR:-4}")"
cosign_image="${RELAY_COSIGN_IMAGE:-ghcr.io/sigstore/cosign/cosign:v2.4.1}"
start_image="${RELAY_IMAGE:-ghcr.io/monsieurnours/kybernow-relay:latest}"
start_auto="${RELAY_AUTO_UPDATE:-yes}"
start_key="${RELAY_COSIGN_KEY:-}"
start_days="${RELAY_LOG_DAYS:-30}"
# Où l'image range les fichiers du compose, et lesquels.
files_dir=/usr/share/kybernow-relay
files="docker-compose.yml update.sh lego.sh"

say() {
  echo "$(date -u '+%F %T') $*"
}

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

# Refait le conteneur du relais quand ses journaux vont dépasser RELAY_LOG_DAYS jours.
drop_old_logs() {
  days="$(setting RELAY_LOG_DAYS "$start_days")"
  case "$days" in ''|*[!0-9]*) days=30 ;; esac
  [ "$days" -gt 0 ] || return 0
  cid="$(docker compose ps -q relay 2>/dev/null | head -n 1)"
  [ -n "$cid" ] || return 0
  # 2026-12-29T15:21:52.28Z, en secondes (date de busybox et de coreutils, puis de macOS).
  made="$(docker inspect --format '{{.Created}}' "$cid" 2>/dev/null | sed -e 's/T/ /' -e 's/[.Z].*$//')"
  since="$(date -u -d "$made" +%s 2>/dev/null || date -u -j -f '%Y-%m-%d %H:%M:%S' "$made" +%s 2>/dev/null)"
  if [ -z "$since" ]; then
    say "âge des journaux du relais illisible : ils ne sont pas effacés" >&2
    return 1
  fi
  # Un passage par nuit : la veille de l'échéance.
  [ $(($(date -u +%s) - since)) -ge $(((days - 1) * 86400)) ] || return 0
  # L'image en place, pas celle de .env : ce passage n'est pas une mise à jour.
  if RELAY_IMAGE="$(docker inspect --format '{{.Config.Image}}' "$cid")" docker compose up -d --no-build --force-recreate relay; then
    say "journaux du relais effacés : $days jours au plus (RELAY_LOG_DAYS)"
  else
    say "journaux du relais pas effacés, nouvel essai demain" >&2
    return 1
  fi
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

# --- Les fichiers du compose ---------------------------------------------------

# L'empreinte SHA-256 d'un fichier (sha256sum de busybox ou de coreutils ; shasum sur macOS).
sha() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d ' ' -f 1
  else
    shasum -a 256 "$1" | cut -d ' ' -f 1
  fi
}

# La révision d'un compose (KN_RELAY_COMPOSE ; 1 sans elle).
revision() {
  r="$(sed -n 's/^[[:space:]]*KN_RELAY_COMPOSE:[[:space:]]*"\{0,1\}\([0-9][0-9]*\)"\{0,1\}.*$/\1/p' "$1" | head -n 1)"
  printf '%s' "${r:-1}"
}

# Recopie les fichiers du compose de l'image dans le dossier $2.
extract() {
  cid="$(docker create "$1" 2>/dev/null)" || return 1
  docker cp "$cid:$files_dir/." "$2/" >/dev/null 2>&1
  ok=$?
  docker rm "$cid" >/dev/null 2>&1
  return $ok
}

# Compare les fichiers de ce dossier à ceux du dossier $1 (venus de l'image) et remplace ceux
# qui sont plus anciens et jamais retouchés. 0 : remplacés ; 1 : rien à faire ; 3 : un fichier
# retouché à la main, rien n'est remplacé ; 4 : impossible d'écrire.
refresh_from() {
  src="$1"
  if [ ! -r "$src/compose.sha256" ]; then
    say "l'image n'a pas les fichiers du compose : rien à reprendre"
    return 1
  fi
  todo=""
  hand=""
  for f in $files; do
    [ -f "$src/$f" ] && [ -f "$f" ] || continue
    cur="$(sha "$f")"
    [ "$cur" = "$(sha "$src/$f")" ] && continue
    if ! grep -qxF "$cur  $f" "$src/compose.sha256"; then
      hand="$hand $f"
      continue
    fi
    if [ "$f" = docker-compose.yml ] && [ "$(revision "$f")" -ge "$(revision "$src/$f")" ]; then
      continue
    fi
    todo="$todo $f"
  done
  if [ -n "$hand" ]; then
    say "retouché à la main :$hand ; aucun fichier du compose n'est repris. Pour voir les nouveaux : docker compose cp relay:$files_dir/docker-compose.yml docker-compose.yml.nouveau (README.md, « Mettre à jour »)" >&2
    return 3
  fi
  [ -n "$todo" ] || return 1
  if [ ! -w . ]; then
    say "ce dossier est en lecture seule pour la mise à jour (compose d'avant la révision 3). Une fois, depuis ce dossier : docker compose cp relay:$files_dir/update.sh /tmp/kybernow-update.sh && sh /tmp/kybernow-update.sh compose" >&2
    return 4
  fi
  for f in $todo; do
    # Le nouveau sous un autre nom, puis renommé : update.sh peut être en train de tourner.
    if ! { cp -p "$f" "$f.bak" && cp "$src/$f" "$f.nouveau"; }; then
      rm -f "$f.nouveau"
      say "impossible d'écrire $f : rien d'autre n'est remplacé" >&2
      return 4
    fi
    chown "$(stat -c '%u:%g' "$f" 2>/dev/null || echo 0:0)" "$f.nouveau" 2>/dev/null || true
    chmod "$(stat -c '%a' "$f" 2>/dev/null || echo 644)" "$f.nouveau" 2>/dev/null || true
    mv -f "$f.nouveau" "$f"
  done
  say "repris de l'image du relais :$todo (les anciens en .bak)"
  return 0
}

# Les fichiers du compose de l'image $image : 0 si au moins un a été remplacé.
refresh_files() {
  tmp="$(mktemp -d)"
  if ! extract "$image" "$tmp"; then
    rm -rf "$tmp"
    say "fichiers du compose introuvables dans $image : rien à reprendre"
    return 1
  fi
  refresh_from "$tmp"
  rc=$?
  rm -rf "$tmp"
  return $rc
}

# Relance tout avec le nouveau compose. Depuis le service updater, par un conteneur à part :
# docker compose recrée aussi updater, ce qui arrêterait ce script en plein milieu.
restart_all() {
  if [ -f /.dockerenv ]; then
    cli="$(docker inspect --format '{{.Config.Image}}' "$(hostname)" 2>/dev/null || echo docker:27.5.1-cli)"
    docker run -d --rm -v /var/run/docker.sock:/var/run/docker.sock -v "$PWD:$PWD" -w "$PWD" -e "PWD=$PWD" -e "RELAY_IMAGE=$image" \
      "$cli" sh -c 'sleep 5; docker compose up -d --no-build' >/dev/null &&
      say "docker compose up -d : relais et services relancés avec le nouveau compose"
  else
    docker compose up -d --no-build
  fi
}

case "${1:-}" in
  fichiers)
    refresh_from "${2:?le dossier des nouveaux fichiers}"
    exit $?
    ;;
  compose)
    refresh
    refresh_files
    case $? in
      0) restart_all ;;
      1) say "les fichiers du compose sont déjà ceux de l'image du relais" ;;
      *) exit 1 ;;
    esac
    exit 0
    ;;
  journaux)
    drop_old_logs
    exit $?
    ;;
esac

echo "mise à jour du relais chaque nuit à ${hour} h (UTC)"
last=""
while true; do
  today="$(date -u +%F)"
  if [ "$(date -u +%H)" = "$hour" ] && [ "$today" != "$last" ]; then
    last="$today"
    refresh
    if [ "$auto" != "yes" ]; then
      say "mise à jour automatique coupée (RELAY_AUTO_UPDATE)"
    elif case "$image" in *@sha256:*) true ;; *) false ;; esac; then
      say "image épinglée par son empreinte ($image) : pas de mise à jour automatique"
    elif built_here; then
      say "image construite ici ($image) : pas de mise à jour automatique" >&2
    else
      before="$(docker image inspect --format '{{.Id}}' "$image" 2>/dev/null || true)"
      if docker compose pull --quiet relay; then
        if signed; then
          # Les fichiers du compose d'abord : un nouveau compose relance tout (relais compris).
          if refresh_files; then
            restart_all
          else
            docker compose up -d --no-build relay && say "relais à jour"
          fi
        else
          say "signature de la nouvelle image refusée : le relais reste tel quel" >&2
          [ -n "$before" ] && docker tag "$before" "$image"
        fi
      else
        say "image du relais introuvable, nouvel essai demain" >&2
      fi
    fi
    drop_old_logs || true
  fi
  sleep 600
done
