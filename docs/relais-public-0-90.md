# Passer le relais public en 0.90

[English](relais-public-0-90.en.md) · Français

La marche à suivre pour le jour de la 0.90, sauvegarde et retour en arrière compris. **Rien ne se fait sans l'accord de l'auteur, ce jour-là.** Les commandes se lancent dans le dossier du relais, celui de `docker-compose.yml`. `--no-build` : une image absente donne une erreur, au lieu d'une compilation sur la machine. Un relais installé ailleurs peut suivre la même.

## Ce qu'il faut savoir avant

- **Publier la 0.90 met le relais à jour tout seul la nuit suivante** : `updater` reprend `latest` à 4 h UTC. Le relais public doit donc être épinglé sur la 0.13.5 **avant** la publication (étape 1). Les autres relais, eux, passeront d'eux-mêmes.
- **Le relais d'abord, les Stations ensuite.** Un relais 0.90 sert les Stations et les apps 0.13.5 comme avant. « Ouvrir dans le navigateur » ne se montre que pour une Station 0.90 qui a une clé.
- **La base garde sa version, 14.** La 0.90 y ajoute des tables et un déclencheur (`passkey_awaited`, `screens`, `account_top`). Un relais 0.13.5 la rouvre et les ignore : c'est essayé avec les deux vrais programmes, dans les deux sens.
- **Il y a une coupure**, le temps d'arrêter, de sauvegarder et de repartir : comptez une à deux minutes. Les sessions qui passent par le relais s'arrêtent ; sur le même réseau, rien ne change. Choisir une heure creuse et prévenir.

## 1. La veille, avant de publier

```sh
grep ^RELAY_IMAGE .env                       # ce qui est réglé aujourd'hui
cp -p .env .env.avant-0.90
docker pull ghcr.io/monsieurnours/kybernow-relay:0.13.5   # d'abord : elle servira aussi à revenir
# mettre dans .env : RELAY_IMAGE=ghcr.io/monsieurnours/kybernow-relay:0.13.5
docker compose up -d --no-build               # sans nom de service : updater doit être recréé lui aussi
docker inspect kybernow-relay-updater-1 --format '{{range .Config.Env}}{{println .}}{{end}}' | grep ^RELAY_IMAGE
```

Le relais redémarre à ce moment-là : quelques secondes de coupure. La dernière commande doit répondre `…:0.13.5`. Vérifier aussi :

- `docker compose exec relay kybernow-relay --version` dit 0.13.5 ;
- `docker compose logs relay | grep -i "plus ancien"` ne dit rien (sinon, reprendre d'abord les fichiers du compose, [README du relais](../server/relay/README.md), « Mettre à jour ») ;
- `df -h .` : au moins trois fois la taille de `data/`, et la place d'une image.

## 2. L'image

Après la publication, attendre que « Image du relais » soit vert dans GitHub Actions, puis télécharger sans rien relancer :

```sh
docker pull ghcr.io/monsieurnours/kybernow-relay:0.90.0
docker run --rm ghcr.io/monsieurnours/kybernow-relay:0.90.0 --version
```

## 3. La sauvegarde

Relais arrêté : la base s'écrit sans cesse, une copie prise en marche peut être incomplète.

```sh
umask 077; mkdir -p backups
QUAND=$(date +%Y%m%d-%H%M%S)
docker compose stop updater relay             # la coupure commence
F="data-avant-0.90-$QUAND.tar.gz"
docker run --rm --network none -v "$PWD/data:/data:ro" -v "$PWD/backups:/backups" alpine \
  sh -c "umask 077 && tar -C / -czf /backups/$F data && chown $(id -u):$(id -g) /backups/$F"
gzip -t "backups/data-avant-0.90-$QUAND.tar.gz" && ls -l "backups/data-avant-0.90-$QUAND.tar.gz"
cp -p docker-compose.yml "docker-compose.yml.avant-0.90"; cp -p update.sh update.sh.avant-0.90; cp -p lego.sh lego.sh.avant-0.90
```

L'archive contient la base **et** les clés (`secret.key`, `signing.key`) : l'une sans les autres ne sert à rien. Elle reste sur la machine, lisible par son propriétaire seul, et part avec `prune-backups.sh` avant 30 jours.

**La relire avant de continuer**, dans un dossier à part :

```sh
VERIF=$(mktemp -d) && tar -C "$VERIF" -xzf "backups/data-avant-0.90-$QUAND.tar.gz" --no-same-owner
python3 - "$VERIF" <<'PY'
import sqlite3, sys
c = sqlite3.connect(sys.argv[1] + '/data/accounts.db')
print(c.execute('PRAGMA integrity_check').fetchone(), c.execute('SELECT MAX(version) FROM migrations').fetchone())
print(c.execute('SELECT COUNT(*), MAX(id) FROM accounts').fetchone(), c.execute('SELECT COUNT(*) FROM stations').fetchone())
PY
rm -rf "$VERIF"
```

Attendu : `('ok',) (14,)`. Noter les nombres de comptes et d'ordinateurs. Autre chose que `ok` : `docker compose start relay`, et on s'arrête là.

## 4. Passer en 0.90

```sh
# mettre dans .env : RELAY_IMAGE=ghcr.io/monsieurnours/kybernow-relay:0.90.0
sh update.sh compose                          # les fichiers du compose de la 0.90, puis tout repart
docker compose up -d --no-build               # sans nom de service ; la coupure finit ici
docker compose ps                             # relay : healthy
docker compose logs --since 5m relay
```

`sh update.sh compose` reprend d'abord les fichiers du compose de la 0.90, puis relance tout : c'est avec eux que les journaux du relais ne restent que 30 jours. Un fichier retouché à la main est laissé, et la commande le dit : reporter ses changements dans le nouveau ([README du relais](../server/relay/README.md), « Mettre à jour »).

Le journal ne doit montrer ni erreur, ni « plus ancien que le relais ».

## 5. Vérifier, dans l'ordre

Un point qui échoue parmi les cinq premiers : retour en arrière (étape 6), on cherche ensuite.

1. `curl -s https://share.kybernow.app/v1/health` : la version 0.90.0.
2. L'accueil, `/compte/connexion` et `/confidentialite`, en français et en anglais.
3. Se connecter à son compte, avec sa double authentification : ses ordinateurs sont là, en ligne.
4. **Une session par le relais avec une app et une Station 0.13.5**, hors de chez soi (partage de connexion d'un téléphone).
5. Un code de partage, ouvert dans une app et dans un navigateur.
6. « Admin à distance », puis « Ouvrir dans le navigateur » vers une Station 0.90 : ajouter une clé, ouvrir, quitter.
7. « Mot de passe oublié » sur son propre compte : l'e-mail arrive.
8. `/gestion` : les ordinateurs reliés remontent au nombre d'avant en quelques minutes.

Relire le journal après une heure, puis le lendemain. Garder l'image épinglée deux jours. Ensuite, si tout va bien, remettre `RELAY_IMAGE=ghcr.io/monsieurnours/kybernow-relay:latest`, puis `docker compose up -d --no-build`.

## 6. Revenir à la 0.13.5

### Avec la base d'aujourd'hui (le cas normal)

Rien n'est perdu de ce qui s'est passé depuis.

```sh
# mettre dans .env : RELAY_IMAGE=ghcr.io/monsieurnours/kybernow-relay:0.13.5
docker compose up -d --no-build
docker compose exec relay kybernow-relay --version
```

Les fichiers du compose de la 0.90 vont aussi avec la 0.13.5 : les laisser. Ceux d'avant sont là si besoin (`docker-compose.yml.avant-0.90`, `update.sh.avant-0.90`, `lego.sh.avant-0.90`).

Ce que la 0.13.5 ne sait pas faire, tant qu'elle est là :

- **un numéro de compte peut resservir** : si le compte créé en dernier est effacé, le suivant prend son numéro, donc son identité chez les Stations. Un compte jamais vérifié s'efface de lui-même après sept jours : cela peut arriver sans que personne n'efface rien. Rester en 0.13.5 le moins longtemps possible, et n'effacer aucun compte à la main d'ici là ;
- l'attente d'une passkey après un mot de passe refait par e-mail n'est pas appliquée ; elle reprend avec la 0.90 ;
- les écrans ouverts dans un navigateur se ferment, et le bouton disparaît.

Remettre ensuite la 0.90 ne demande rien de plus : les tables sont restées.

### Avec la sauvegarde (base abîmée seulement)

**Relancer en 0.90, pas en 0.13.5.** La 0.13.5 redonnerait aux nouveaux comptes des numéros que les Stations connaissent déjà, donc l'identité de quelqu'un d'autre. S'il faut vraiment la 0.13.5, fermer d'abord les inscriptions : `SMTP_HOST=` vide dans `.env`, et aucun `accounts add` ni SSO jusqu'au retour de la 0.90.

Tout ce qui date d'après la sauvegarde est perdu, et ce qui avait été **retiré depuis revient** :

- les comptes effacés ;
- les droits retirés, les membres sortis d'une équipe, les liens d'accès annulés ;
- les comptes suspendus, de nouveau ouverts ;
- les anciens mots de passe, la double authentification d'avant ;
- les appareils et les sessions déconnectés.

Si la base abîmée se lit encore, noter d'abord ces changements : ils sont dans son journal (`audit`, `org_log`). Puis :

```sh
docker compose stop updater relay
mv data "data.abimee-$(date +%Y%m%d-%H%M%S)"
docker run --rm --network none -v "$PWD:/r" alpine tar -C /r -xzf "/r/backups/data-avant-0.90-<date>.tar.gz"
```

**Avant de relancer**, fermer toutes les sessions et sauter les numéros déjà donnés : chacun se reconnectera, dans les apps comme dans le navigateur.

```sh
sudo python3 - <<'PY'
import sqlite3
c = sqlite3.connect('data/accounts.db')
c.execute('PRAGMA foreign_keys = ON')
for t in ('sessions', 'trusted_browsers', 'email_tokens', 'device_codes', 'devices'):
    c.execute(f'DELETE FROM {t}')
if c.execute("SELECT 1 FROM sqlite_master WHERE name = 'account_top'").fetchone():
    c.execute("UPDATE account_top SET top = MAX(top, CAST(strftime('%s', 'now') AS INTEGER))")
c.commit()
PY
sudo chown -R 65532:65532 data
```

Les numéros repartent de l'heure du moment : bien plus loin, et jamais deux fois du même endroit. Une sauvegarde d'avant la 0.90 n'a pas `account_top` : la 0.90 le pose elle-même au démarrage, de la même façon.

```sh
ls -ln data                                   # tout à 65532
# mettre dans .env : RELAY_IMAGE=ghcr.io/monsieurnours/kybernow-relay:0.90.0
docker compose up -d --no-build
```

Ensuite, refaire ce qui est revenu : effacer (`docker compose exec relay kybernow-relay comptes supprimer <adresse> --oui`), suspendre (`… comptes suspendre <adresse>`), retirer les droits. Prévenir les personnes dont le mot de passe avait changé.

Ne jamais mélanger une base et des clés de dates différentes : la double authentification de tous les comptes serait perdue.

## Après

- **Répétée le 29/12/2026** sur un relais d'essai, commande par commande, retours en arrière compris : `.github/workflows/relais-repetition.yml` lit cette page et la rejoue à chaque changement. Coupures de 10 à 12 secondes, avec une base presque vide : celle du relais public sera plus longue. Restent à la main les points de l'étape 5 qui demandent une app, un e-mail ou le vrai nom.
- **Dès que la 0.90 est fusionnée dans `main`**, retirer le déclenchement `pull_request` de `.github/workflows/relais-repetition.yml` : la répétition ne se lance plus alors qu'à la main.
- Effacer `data.abimee-…` s'il existe, au plus tard 30 jours après.
- Noter ici la date, la durée de la coupure et ce qui a surpris.
