# Le relais de KyberNow

[English](README.en.md) · Français

Le relais fait passer KyberNow par internet quand votre appareil n'est pas sur le réseau de l'ordinateur : partager son écran avec quelqu'un qui est ailleurs, ou retrouver son ordinateur depuis l'hôtel ou le train. Le contrat (tunnel, routes d'Admin, liens, confiance) est dans [docs/relais.md](../../docs/relais.md).

Le relais public, `share.kybernow.app`, est ouvert à toutes les Stations. Vous pouvez aussi installer le vôtre : une machine Linux avec Docker, un nom de domaine, et un seul port ouvert, **en TCP et en UDP** (le 443 de préférence, voir « Les ports et la box »).

| Fichier | Contenu |
|---|---|
| `src/` | Le serveur relais (`kybernow-relay`) : connexions QUIC et TCP, Stations et clients, codes, pages web (`pages.rs`, `assets.rs`), comptes (`accounts/`), mandataire du navigateur, métriques |
| `assets/` | Ce que les pages embarquent : feuille de styles (`relais.css`, écrite à la main), polices Archivo et Martian Mono réduites au latin, et les copies de la charte 0.90 (`brand/v3`) : jetons, pictos, bloc, logo et textes des pages (`textes/`) |
| `tunnel/` | Le crate du tunnel (`kybernow-tunnel`), partagé avec Admin et le cœur des apps |
| `Dockerfile` | L'image : compilée avec Rust 1.89, puis le binaire seul sur distroless, sans root |
| `docker-compose.yml` | Le relais, lego, qui obtient et renouvelle le certificat (ou recopie celui que vous avez déjà), et updater, la mise à jour de la nuit |
| `update.sh` | Ce que lance updater : la nouvelle image, puis les fichiers du compose jamais retouchés (« Mettre à jour ») |
| `compose.sha256`, `compose-empreintes.sh` | L'empreinte de chaque version publiée du compose, d'`update.sh` et de `lego.sh`, portée par l'image ; le script qui la récrit depuis l'historique du dépôt (à relancer après chaque changement de l'un d'eux ; `cargo test` le vérifie) |
| `lego.sh` | Ce que lance lego : certificat obtenu, puis renouvelé toutes les 12 heures si besoin ; avec `RELAY_CERT_DIR`, certificat recopié d'un autre outil |
| `.env.example`, `relay.toml.example` | Les réglages à recopier |

## Installer un relais chez soi

### 1. Ce qu'il vous faut

- Une machine Linux toujours allumée, avec Docker et `docker compose`.
- Un nom de domaine dont la zone DNS se règle par une API (le certificat couvre `*.relais.exemple.org`, ce qui demande une preuve par le DNS) : Gandi par défaut, ou tout autre hébergeur pris en charge par lego (Infomaniak, OVH, Cloudflare…, étape 4). Ou bien un certificat que vous avez déjà, tenu par un autre outil (« Un certificat que vous avez déjà »).
- Un port ouvert de l'extérieur vers cette machine, **en TCP et en UDP** : le 443 de préférence, sinon celui de votre choix. L'UDP porte l'image ; sans lui, le relais passe en TCP (bon pour regarder, moins bon pour jouer).

### 2. Le DNS

Deux enregistrements vers votre adresse IPv4 publique :

| Nom | Type | Valeur |
|---|---|---|
| `relais.exemple.org` | A | votre adresse publique |
| `*.relais.exemple.org` | A | la même adresse |

N'ajoutez un AAAA que si la machine est vraiment joignable en IPv6 sur le port public. Le nom générique sert au navigateur : chaque ordinateur a sa propre adresse, `https://<identifiant>.relais.exemple.org` (avec `:<port>` si le port public n'est pas le 443).

Au port public 443, le navigateur passe aussi **de bout en bout** par `https://<identifiant>.station.relais.exemple.org` : le relais fait passer le TLS tel quel, et chaque ordinateur (KyberNow 0.11.8 ou plus récent) obtient lui-même son certificat auprès de Let's Encrypt, sans que le relais n'en voie la clé ([docs/relais.md](../../docs/relais.md), « Navigateur chiffré de bout en bout »). Le nom générique `*.relais.exemple.org` y répond déjà ; un enregistrement `*.station.relais.exemple.org` vers la même adresse est plus clair. Si la zone a des enregistrements CAA, ils doivent permettre `letsencrypt.org`.

### 3. Les ports et la box

Trois ports se suivent, en TCP **et** en UDP :

- **le port d'écoute** du relais sur la machine : `RELAY_LISTEN` dans `.env`, `0.0.0.0:8443` par défaut. L'image tourne sans root : il reste au-dessus de 1024 ;
- **le port public**, celui que les appareils joignent depuis internet : `RELAY_PUBLIC_PORT`, le port d'écoute par défaut. Le relais l'écrit dans ses liens (`/j/<code>` renvoie vers `https://<identifiant>.<nom>[:port]/link/…`) ; au 443, les adresses n'ont pas de port ;
- **la box** fait le lien entre les deux : elle renvoie le port public vers le port d'écoute de la machine.

| Box | `.env` | Adresse donnée à Admin | Liens |
|---|---|---|---|
| 443 dehors → 8443 sur la machine (le relais public) | `RELAY_PUBLIC_PORT=443` | `relais.exemple.org` | `https://relais.exemple.org/j/123456` |
| 9443 dehors → 9443 sur la machine | `RELAY_LISTEN=0.0.0.0:9443` | `relais.exemple.org:9443` | `https://relais.exemple.org:9443/j/123456` |
| 8443 dehors → 8443 sur la machine | rien | `relais.exemple.org:8443` | `https://relais.exemple.org:8443/j/123456` |

Le 443 est le plus simple pour ceux qui partagent : rien à retenir, et les réseaux qui ne laissent sortir que le web le laissent passer. Une adresse de relais sans port vaut 443, dans Admin comme dans les apps.

Si les appareils de la maison n'arrivent pas au relais par son nom (la box ne fait pas le « retour » vers le réseau local), faites donner l'adresse locale de la machine pour `relais.exemple.org` et `*.relais.exemple.org` par votre DNS local (Pi-hole, la box) ; ils joignent alors le port d'écoute directement, qui doit donc être le même que le port public, ou la box doit faire elle-même la traduction pour eux.

### 4. L'accès à l'hébergeur DNS

```sh
mkdir -p ~/kybernow-relay/secrets/dns ~/kybernow-relay/certs ~/kybernow-relay/config
cd ~/kybernow-relay
chmod 700 secrets
touch secrets/gandi_pat secrets/smtp_password   # vides s'ils ne servent pas
chmod 600 secrets/gandi_pat
chmod 644 secrets/smtp_password                 # le mot de passe SMTP des comptes
```

**Gandi** : dans votre compte, créez un jeton d'accès personnel limité à votre domaine, avec le droit de gérer sa configuration technique. Notez sa date d'expiration : le certificat ne se renouvelle plus après. Écrivez-le, seul sur une ligne, dans `secrets/gandi_pat`, jamais ailleurs.

**Un autre hébergeur** pris en charge par lego ([la liste](https://go-acme.github.io/lego/dns/)) : mettez son code dans `.env`, et chaque variable que sa page demande dans un fichier de `secrets/dns` qui porte son nom, la valeur seule sur une ligne. Par exemple chez Infomaniak, avec un jeton d'API de portée « domain » :

```sh
nano secrets/dns/INFOMANIAK_ACCESS_TOKEN   # le jeton seul
chmod 600 secrets/dns/*
nano .env                                  # LEGO_DNS=infomaniak (une fois .env créé, étape 5)
```

Si lego ne voit pas l'enregistrement de la preuve (un cache DNS, un CNAME sur le nom), faites-lui demander les serveurs DNS de l'hébergeur : `LEGO_DNS_OPTS` dans `.env` passe des options à lego, séparées par des espaces. Chez Infomaniak : `LEGO_DNS_OPTS=--dns.resolvers nsany1.infomaniak.com:53 --dns.resolvers nsany2.infomaniak.com:53 --dns.propagation.disable-rns`. Une variable de lego (sa [page des options](https://go-acme.github.io/lego/advanced/options/)) va dans `secrets/dns` comme les autres : `echo true > secrets/dns/LEGO_DISABLE_CNAME_SUPPORT` pour qu'il ne suive pas un CNAME.

#### Un certificat que vous avez déjà (Nginx Proxy Manager, certbot…)

Si un autre outil obtient et renouvelle déjà vos certificats sur cette machine, le relais peut prendre le sien là, **sans lego ni accès à l'hébergeur DNS**. Le certificat doit couvrir **les deux noms**, `relais.exemple.org` et `*.relais.exemple.org` : un certificat `*.exemple.org` ne couvre pas les Stations (le journal du relais le dit). Un nom générique demande une preuve par le DNS : dans Nginx Proxy Manager, créez un certificat Let's Encrypt avec ces deux noms et « DNS Challenge ». Puis, dans `.env` :

```sh
RELAY_CERT_DIR=/chemin/vers/nginx-proxy-manager/letsencrypt
RELAY_CERT=live/npm-5/fullchain.pem
RELAY_KEY=live/npm-5/privkey.pem
```

Donnez à `RELAY_CERT_DIR` le dossier `letsencrypt` entier, pas `live/npm-5` : ses fichiers sont des liens vers le dossier voisin `archive`. Pour savoir quel `npm-…` est le bon :

```sh
for d in $(sudo ls /chemin/vers/nginx-proxy-manager/letsencrypt/live | grep npm); do echo "$d"; sudo openssl x509 -noout -ext subjectAltName -in /chemin/vers/nginx-proxy-manager/letsencrypt/live/$d/cert.pem; done
```

Créez quand même le fichier du jeton, vide : `touch secrets/gandi_pat`. Le service `lego` recopie alors le certificat pour le relais (qui tourne sans root et ne lit pas les fichiers de root), au démarrage puis dans les 5 minutes après chaque renouvellement ; il ne l'obtient plus lui-même, et les lignes `LEGO_…` ne servent plus. `docker compose logs lego` dit « recopié pour le relais ». Sautez l'étape 6, faites `docker compose up -d`. Si le relais et l'autre outil ne sont pas sur la même machine, recopiez-y vous-même les deux fichiers dans un dossier, et donnez ce dossier à `RELAY_CERT_DIR`.

**Le relais ne passe pas derrière un « Proxy Host »** de Nginx Proxy Manager, ni derrière un autre proxy HTTP : il lui faut le TLS intact et l'UDP. Si le proxy occupe déjà le 443, donnez au relais un port à lui, redirigé par la box directement vers la machine, en TCP et en UDP (`RELAY_LISTEN=0.0.0.0:9443`, adresse `relais.exemple.org:9443`) ; les sous-domaines se règlent alors chez l'hébergeur DNS seulement (étape 2). Hors du 443, le navigateur n'est pas chiffré de bout en bout : le relais, le vôtre, déchiffre ce qu'il fait passer pour lui ; les apps le restent toujours.

### 5. Les fichiers

L'image du relais est publiée à chaque version de KyberNow (`ghcr.io/monsieurnours/kybernow-relay`) : il n'y a rien à compiler. Il suffit de quatre fichiers de ce dossier :

```sh
mkdir -p ~/kybernow-relay && cd ~/kybernow-relay
for f in docker-compose.yml lego.sh update.sh .env.example; do curl -fsSLO https://raw.githubusercontent.com/MonsieurNours/kybernow/main/server/relay/$f; done
cp .env.example .env
nano .env                   # RELAY_DOMAIN, LEGO_EMAIL, et les ports (« Les ports et la box »)
```

Le relais reçoit beaucoup de paquets UDP : donnez-lui de grands tampons (une fois, en root) :

```sh
printf 'net.core.rmem_max=8388608\nnet.core.wmem_max=8388608\n' | sudo tee /etc/sysctl.d/90-kybernow-relay.conf
sudo sysctl --system
ss -ltnup | grep 8443       # rien ne doit déjà écouter sur le port d'écoute (8443 par défaut)
```

### 6. Le certificat, d'abord en test

Lisez les conditions de Let's Encrypt (https://letsencrypt.org/repository/), mettez `LEGO_ACCEPT_TOS=yes` dans `.env`, puis :

```sh
docker compose up -d
docker compose logs -f lego
```

`LEGO_SERVER` vise d'abord le serveur de test de Let's Encrypt : son certificat n'est reconnu par aucun navigateur, mais il prouve que le DNS et le jeton marchent, sans risque d'être bloqué. Quand `certs/certificates/<domaine>.crt` est là, passez en production :

```sh
nano .env                   # LEGO_SERVER=https://acme-v02.api.letsencrypt.org/directory
rm -rf certs/certificates
docker compose up -d lego
```

Le relais relit le certificat de lui-même (toutes les 30 secondes, s'il a changé), sans redémarrer ; une clé qui ne va pas avec le certificat est refusée, et le certificat en cours gardé. lego le renouvelle 30 jours avant son expiration.

### 7. Dans Admin

Sur chaque Station : Admin › Appareils Link › « Hors de chez vous » › « Relais » = l'adresse du relais avec son port public : `relais.exemple.org` pour le 443, `relais.exemple.org:9443` pour un autre. Le panneau du partage dit alors « Sur le même réseau ou ailleurs… », et les liens portent l'adresse de votre relais. Un code tapé dans une app passe par le relais public et par les relais des ordinateurs que l'app connaît déjà ; pour un invité qui ne connaît pas votre relais, donnez le lien ou le QR code.

Sans vrai certificat (relais signé par lui-même), les apps marchent si l'adresse porte l'empreinte du certificat (`relais.exemple.org:9443#sha256:ab:cd:…`) ; le navigateur, lui, demande un vrai certificat.

### Mettre à jour

**Tout seul** : le service `updater` du compose reprend chaque nuit la dernière image du relais (à 4 h UTC, `RELAY_UPDATE_HOUR` dans `.env`), et ne relance le relais que si elle a changé. `RELAY_AUTO_UPDATE=no` le coupe. Le certificat et les réglages ne sont pas touchés. Il relit `RELAY_IMAGE`, `RELAY_AUTO_UPDATE` et `RELAY_COSIGN_KEY` dans `.env` à chaque passage ; un changement de `RELAY_UPDATE_HOUR` demande `docker compose up -d`. Lancez `docker compose` depuis le dossier du relais : le service le voit au même chemin que la machine.

Ce service a la main sur Docker (`docker.sock`, l'équivalent de root sur la machine) : une image piégée sur le registre passerait la nuit suivante. Trois garde-fous :

- `RELAY_COSIGN_KEY=cosign.pub` (une clé publique [cosign](https://docs.sigstore.dev/) dans le dossier du relais) : une nouvelle image n'est prise que si sa signature se vérifie ; sinon le relais reste tel quel et le journal de `updater` le dit ;
- `RELAY_IMAGE=ghcr.io/monsieurnours/kybernow-relay@sha256:…` : l'image est épinglée, `updater` ne fait rien ; on change l'empreinte à la main ;
- une image construite sur place (voir « Depuis les sources ») n'est jamais remplacée.

**À la main**, quand vous voulez :

```sh
docker compose pull
docker compose up -d
```

**Le compose aussi** (depuis décembre 2026, révision 3) : l'image du relais porte `docker-compose.yml`, `update.sh` et `lego.sh`, et l'empreinte SHA-256 de chacune de leurs versions publiées. Après avoir pris une nouvelle image (signature vérifiée si `RELAY_COSIGN_KEY` est réglée), `updater` compare les fichiers du dossier : un fichier jamais retouché (son empreinte est connue) et plus ancien (pour le compose, sa révision `KN_RELAY_COMPOSE`) est remplacé, l'ancien gardé en `.bak` (`docker-compose.yml.bak`…), puis `docker compose up -d` relance ce qui a changé. Si l'un d'eux a été retouché à la main, rien n'est remplacé : le journal de `updater` le dit (`docker compose logs updater`), et celui du relais aussi (« docker-compose.yml plus ancien que le relais ») ; reportez vos changements dans le nouveau (`docker compose cp relay:/usr/share/kybernow-relay/docker-compose.yml docker-compose.yml.nouveau`). `.env`, `config/`, `secrets/` et `data/` ne sont jamais touchés. Pour cela, `updater` voit le dossier en écriture (il avait déjà la main sur Docker).

**Une fois, avec un compose d'avant (révision 1 ou 2)** : son `updater` voit le dossier en lecture seule et ne peut pas se remplacer lui-même. Le journal du relais donne la commande ; depuis le dossier du relais, après la mise à jour de l'image :

```sh
docker compose cp relay:/usr/share/kybernow-relay/update.sh /tmp/kybernow-update.sh && sh /tmp/kybernow-update.sh compose
```

Elle fait la même comparaison que la nuit (rien n'est remplacé si un fichier a été retouché), puis `docker compose up -d`. Ensuite, tout suit seul.

Avec une image épinglée ou construite sur place, rien n'est repris : reprenez les fichiers vous-même (`for f in docker-compose.yml lego.sh update.sh; do curl -fsSLO https://raw.githubusercontent.com/MonsieurNours/kybernow/main/server/relay/$f; done`) quand le journal du relais dit « docker-compose.yml plus ancien que le relais ». Depuis décembre 2026 (après la 0.11.9), le compose prend lego v5 : reprenez `lego.sh` avec lui (le `lego.sh` d'avant ne marche pas avec lego v5). Au premier passage, `lego.sh` fait passer les fichiers de lego v4 (`certs/`) au format de lego v5 (`lego migrate`, une fois) ; si le journal de lego dit que c'est manqué, lancez la commande qu'il donne.

**Depuis les sources**, sans l'image publiée : clonez le dépôt, mettez `RELAY_IMAGE=kybernow-relay:local` dans `.env`, puis, dans `server/relay`, `docker compose build relay && docker compose up -d`. La mise à jour de la nuit voit une image construite sur place et ne la remplace pas. L'image se construit avec le réseau de la machine (`network: host`) : derrière un DNS local (Pi-hole, unbound), le réseau de construction de Docker ne résout pas les noms. `RELAY_IMAGE` dans `.env` choisit une autre image (une version précise, `…:0.8.0`).

### Revenir à la version d'avant

Épinglez-la dans `.env` (`RELAY_IMAGE=ghcr.io/monsieurnours/kybernow-relay:0.13.5`), puis `docker compose up -d`, sans nom de service. Un relais refuse de démarrer sur une base d'une version plus récente que la sienne : sauvegardez `data/`, base et clés ensemble, avant chaque mise à jour.

**De la 0.90 à la 0.13.5**, la base se rouvre telle quelle, et la 0.90 la reprend ensuite. Une seule chose à savoir : la 0.13.5 peut redonner le numéro du dernier compte créé s'il est effacé pendant ce temps, à la main ou parce qu'il n'a jamais été vérifié. Le compte suivant prend alors son identité chez les Stations, avec ce qu'elles en avaient gardé (clés, blocages). La 0.90, elle, ne redonne jamais un numéro. Restez donc le moins longtemps possible en 0.13.5, et n'y effacez aucun compte. La marche entière, sauvegarde comprise : [docs/relais-public-0-90.md](../../docs/relais-public-0-90.md).

## Réglages

Les variables d'environnement (`docker-compose.yml`) passent avant `config/relay.toml` (modèle : `relay.toml.example`).

| Variable | Défaut | Rôle |
|---|---|---|
| `KN_RELAY_DOMAIN` | `share.kybernow.app` | Le nom du relais ; les Stations sont servies sous `<id>.<nom>` |
| `KN_RELAY_LISTEN` (`RELAY_LISTEN` dans `.env`) | `0.0.0.0:8443` | Adresse d'écoute, TCP et UDP |
| `KN_RELAY_PUBLIC_PORT` (`RELAY_PUBLIC_PORT`) | le port d'écoute | Port public annoncé, quand la box le traduit : celui des liens `/j/<code>` et des adresses `https://<id>.<nom>`, sans port quand c'est 443 |
| `KN_RELAY_TLS_ZONE` (`RELAY_TLS_ZONE`) | `station.<nom>` | La zone dont le TLS passe tel quel jusqu'aux Stations (`https://<id>.<zone>`) ; `off` la coupe. Annoncée seulement au port public 443 ; jamais le nom du relais lui-même, que son certificat générique couvre |
| `KN_RELAY_CERT`, `KN_RELAY_KEY` | `/certs/certificates/<nom>.crt` et `.key` | Le certificat de lego, ou celui qu'il recopie (`RELAY_CERT_DIR`) |
| `KN_RELAY_BANLIST` | aucune | Liste de bannissement, relue à chaud |
| `KN_RELAY_METRICS` | `127.0.0.1:9464` | Métriques et `/healthz` (`off` pour couper ; le contrôle de santé de l'image en a besoin) |
| `KN_RELAY_EGRESS_ALERT_MBPS` | `0` | Avertissement dans le journal au-delà de ce débit |
| `KN_RELAY_GLOBAL_CAP_MBPS` | `0` | Plafond global des paquets relayés (`0` : aucun) |
| `KN_RELAY_CONFIG` | `/config/relay.toml` | Le fichier de réglages |

Les limites (`[limits]` de `relay.toml`) suivent [docs/relais.md](../../docs/relais.md#limites-et-protections-du-relais) : recherches de code (10 par minute et 60 par heure par adresse, 30 par minute par /24 ou /48, 600 par minute en tout), connexions QUIC (16 par adresse, 60 négociations par minute, 4096 en tout, preuve d'adresse au-delà de 100 négociations par seconde), TCP (32 par adresse, TLS et en-têtes en 10 s, 16 Kio d'en-têtes), 4 Stations par adresse, 20 connexions de Station par minute et par adresse, 8 clients par Station dont 2 par adresse (`clients_per_station_per_ip`), un client renvoyé après 30 s sans flux ni connexion (`client_idle_secs`) et, Station pleine, le plus ancien client inactif qui cède sa place, 4 flux UDP par client, 4 codes par Station. Pas de plafond de débit par défaut.

## Comptes

Les comptes KyberNow ([docs/comptes.md](../../docs/comptes.md), lot 1) : inscription (avec la case « conditions et confidentialité »), vérification de l'adresse (lien valable 24 h ou code à six chiffres), connexion, double authentification (application d'authentification, codes de secours, « Ne plus demander sur cet appareil pendant 30 jours »), passkeys, mot de passe oublié, et la page du compte (`/compte` : adresse, sécurité, passkeys, sessions ouvertes, export des données, suppression du compte). **Coupés par défaut** : sans eux, `/compte` dit que ce relais n'a pas de comptes et qu'il sert quand même, par Admin ; « Un autre relais… » d'une app y revient avec « Ce relais n'a pas de comptes KyberNow. ».

Une invitation (à un ordinateur, une famille ou une équipe) restée sans réponse **disparaît 30 jours après son dernier envoi**, et l'adresse avec : pour inviter encore la personne, on l'ajoute de nouveau.

Une fois connecté, l'**espace du compte** ([docs/comptes.md](../../docs/comptes.md), « L'espace du compte ») : ses ordinateurs, un menu (Ordinateurs, Personnes, Familles et équipes, Compte), un tour d'accueil (`/compte/bienvenue`) et des panneaux sans script ; `KN_PAGES_DIR=<dossier> cargo test ecrire_les_pages -- --ignored` écrit toutes les pages pour les regarder sans relais.

Les pages sont celles du relais (`https://<nom>/compte/connexion`, `/compte/inscription`, `/compte/verifier`, `/compte/proteger`, `/compte/code`, `/compte/oubli`, `/compte/nouveau-mot-de-passe`, `/compte`, `/compte/supprimer`), et la console de l'espace (`/compte/ordinateurs`, `/compte/ordinateur/…`, `/compte/personnes`, `/compte/familles`, `/compte/organisation/…`, `/compte/invitations`, `/compte/lien/…`, `/compte/ouvrir-admin`), en français et en anglais ; ce sont les seules en POST (formulaires de 16 Kio au plus, lus en 10 s au plus), avec l'API des appareils (`/v1/devices/…`, `/v1/access`, `/v1/settings`, en JSON). Leurs scripts viennent du relais (`script-src 'self'`) : `/assets/passkey.js`, qui appelle WebAuthn et envoie la réponse par le formulaire de la page, `/assets/tz.js`, qui donne le fuseau du navigateur aux dates de fin, et `/assets/compte.js`, qui copie un lien ou un jeton montré une seule fois. Sans eux, les boutons des passkeys n'apparaissent pas, les dates de fin suivent UTC, et tout le reste marche.

Avec les comptes, le relais sert aussi `/conditions` et `/confidentialite` : les conditions d'utilisation et la politique de confidentialité du service ([docs/juridique](../../docs/juridique/README.md)), **brouillons** marqués comme tels, copiés dans `assets/legal/` (un essai vérifie que les copies suivent `docs/juridique`). Ce sont les textes du relais public : un relais tenu par quelqu'un d'autre doit les remplacer par les siens. Sans les comptes, `/confidentialite` reste la page `/privacy`.

```sh
mkdir -p data && sudo chown 65532:65532 data      # la base et la clé, à l'utilisateur de l'image
nano config/relay.toml                             # [accounts] enabled = true (modèle : relay.toml.example)
docker compose up -d relay
```

- **Base** : SQLite, `/data/accounts.db` (`database`), migrations au démarrage. Sauvegardez le dossier `data/` avec la clé. Rotation : `prune-backups.sh DOSSIER` montre les sauvegardes `data-…-AAAAMMJJ-HHMMSS.tar.gz` de 29 jours et plus, sans rien effacer ; `--effacer` les efface définitivement, même la dernière. À lancer chaque jour (cron) : un compte supprimé doit disparaître des sauvegardes sous 30 jours. Le script ne crée pas de sauvegarde.
- **Clé** : `/data/secret.key` (`secret_key`), créée au premier démarrage (64 chiffres hexadécimaux, lisible par le relais seul). Elle chiffre les secrets de double authentification (AES-256-GCM) et signe les cookies : la perdre coupe la double authentification de tous les comptes.
- **E-mails** : `[accounts.smtp]` (`host`, `port`, `starttls`, `user`, `password_file`, `from`), en TLS (rustls). Le mot de passe va dans un fichier. Avec docker compose : `SMTP_HOST`, `SMTP_PORT`, `SMTP_USER` et `SMTP_FROM` dans `.env`, le mot de passe dans `secrets/smtp_password` (`chmod 644` pour l'utilisateur 65532 de l'image ; le dossier `secrets/` reste en 700). Avec SendGrid : `smtp.sendgrid.net`, port 587, utilisateur `apikey`, la clé d'API pour mot de passe, et un expéditeur vérifié chez SendGrid (domaine authentifié). Sans SMTP, ni inscription, ni vérification, ni mot de passe oublié : l'administrateur crée les comptes, déjà vérifiés :

  ```sh
  docker compose exec relay kybernow-relay accounts add ana@exemple.org --name Ana
  # le mot de passe se tape ensuite (visible) ; ou --password-file /config/mot-de-passe
  ```

  Pour l'App Review, le compte de démonstration (sans double authentification, et il ne peut pas en ajouter ; droit Session sur la Station ; voir [docs/comptes.md](../../docs/comptes.md), « Compte de démonstration ») :

  ```sh
  docker compose exec relay kybernow-relay accounts demo app-review@kybernow.app --station PC-DE-MATTHIEU --name "App Review"
  ```

- **Passkeys** (WebAuthn) : vérifiées par le relais sur `ring` (ES256, Ed25519, RS256 ; aucune attestation demandée ; vérification de l'utilisateur exigée, si bien qu'une passkey vaut double authentification). L'identifiant WebAuthn du relais est le nom d'hôte de `public_url` et l'origine attendue est `public_url` : une passkey créée sur `share.kybernow.app` ne marche que là. Défis signés par la clé du relais, liés au navigateur, valables 10 minutes et à usage unique ; 20 passkeys par compte au plus ; un e-mail à chaque ajout.
- **Données du compte** : « Exporter mes données » donne un fichier JSON (`kybernow-compte.json` : compte, conditions acceptées, sécurité sans secret, sessions, ordinateurs rattachés, appareils connectés, journal). « Supprimer le compte » redemande le mot de passe ou une passkey, puis efface le compte et tout ce qui lui appartient (ses ordinateurs sont détachés, ses appareils déconnectés) ; les sauvegardes du dossier `data/` doivent tourner en 30 jours au plus. Un compte jamais vérifié est effacé sept jours après l'inscription. La version et la date des conditions et de la politique de confidentialité acceptées sont gardées sur chaque compte.
- **Sécurité** : cookie `__Host-kn_session` (`Secure`, `HttpOnly`, `SameSite=Lax`), jeton de 256 bits gardé en empreinte ; jeton CSRF signé dans chaque formulaire, formulaires d'un autre site (Admin d'une Station compris) refusés ; mots de passe en Argon2id (10 caractères au moins, mots de passe connus refusés) ; 10 essais de connexion par adresse IP et 5 par compte en 15 minutes (de même pour les codes ; seuls les échecs comptent) ; réponses identiques qu'un compte existe ou non. Les journaux ne contiennent ni adresse e-mail ni jeton ; le journal des comptes (dans la base) efface les adresses IP après 7 jours.
- **Réglages par l'environnement** : `KN_RELAY_ACCOUNTS` (`on` ou `off`, `RELAY_ACCOUNTS` dans `.env`), `KN_RELAY_ACCOUNTS_DATABASE`, `KN_RELAY_ACCOUNTS_SECRET_KEY`, `KN_RELAY_ACCOUNTS_PUBLIC_URL`, `KN_RELAY_SMTP_HOST`, `KN_RELAY_SMTP_PORT`, `KN_RELAY_SMTP_STARTTLS`, `KN_RELAY_SMTP_USER`, `KN_RELAY_SMTP_PASSWORD_FILE`, `KN_RELAY_SMTP_FROM`, `KN_RELAY_SSO_NAME`, `KN_RELAY_SSO_ISSUER`, `KN_RELAY_SSO_CLIENT_ID`, `KN_RELAY_SSO_CLIENT_SECRET_FILE` (`/config/sso_secret` par défaut), `KN_RELAY_SSO_DOMAINS`, `KN_RELAY_SSO_ONLY`, `KN_RELAY_SSO_STRICT`.

### Se connecter avec votre entreprise (SSO)

Avec les comptes allumés, le relais peut proposer « Se connecter avec {votre entreprise} » sur ses pages de connexion, par le fournisseur d'identité de l'entreprise en OpenID Connect : Entra ID (Microsoft 365), Google Workspace, Keycloak, Authentik… ([docs/relais-prive-et-sso.md](../../docs/relais-prive-et-sso.md), 2). Les apps n'ont rien à régler : la connexion passe déjà par le navigateur.

1. Chez le fournisseur, créez une application (« client ») OpenID Connect de type web, avec l'adresse de retour `https://relais.exemple.org/compte/sso/retour`, l'adresse de retour après déconnexion `https://relais.exemple.org/compte/connexion` (avec ou sans `?lang=fr` / `?lang=en`, selon ce que le fournisseur accepte) et les droits `openid`, `email`, `profile`. Notez son identifiant, son secret et l'émetteur (Entra ID : `https://login.microsoftonline.com/<locataire>/v2.0` ; Keycloak : `https://<hôte>/realms/<royaume>`).
2. Le secret, seul sur une ligne, dans `config/sso_secret` (`chmod 644`, lisible par l'utilisateur 65532 de l'image).
3. Dans `.env` : `SSO_NAME` (le nom du bouton), `SSO_ISSUER`, `SSO_CLIENT_ID`, et au besoin `SSO_DOMAINS` (les domaines acceptés, séparés par des virgules ; vide : tous), `SSO_ONLY=on` (plus de mot de passe pour ces domaines ; avec un seul fournisseur, `/compte/connexion` part alors directement chez lui, et `/compte/connexion?motdepasse=1` garde la page entière pour les comptes hors de ces domaines, où mènent aussi les pages d'erreur du SSO) et `SSO_STRICT=off` (un compte déjà protégé de la même adresse ne se lie qu'après son code, ou depuis le compte ouvert avec sa passkey, sauf dans les domaines de `SSO_DOMAINS` avec `SSO_ONLY=on` ; après un mot de passe refait par e-mail, sa passkey d'avant doit d'abord avoir servi ; saute la vérification des domaines : toute adresse vérifiée par le fournisseur est acceptée ; avec Entra ID, qui ne dit pas l'adresse vérifiée, seules celles de `SSO_DOMAINS` restent admises ; à n'utiliser que si le fournisseur n'admet que des personnes invitées). Puis `docker compose up -d relay`. Il faut le compose de la 0.12.0 ou plus récent : un compose plus ancien ne passe pas ces réglages au relais (voir « Mettre à jour » ; `https://relais.exemple.org/v1/health` montre alors `"sso":[]`). Plusieurs fournisseurs : des blocs `[[accounts.sso]]` dans `config/relay.toml` (modèle : `relay.toml.example`).

À la première connexion, l'adresse que donne le fournisseur (vérifiée, et d'un domaine accepté ; avec Entra ID, qui ne dit pas l'adresse vérifiée, `SSO_DOMAINS` est obligatoire) se lie au compte de même adresse, ou crée un compte vérifié sans mot de passe ; ensuite, le compte suit la personne chez le fournisseur même si son adresse change. Ni SMTP ni inscription ne sont nécessaires. La double authentification du fournisseur vaut pour le relais : une session ouverte par lui (et les apps connectées depuis elle) a les droits qui la demandent, sans passkey. Un compte à mot de passe se lie au fournisseur depuis « Compte et sécurité » (« Lier à {fournisseur} »), même d'une autre adresse ; Admin à distance s'y confirme par une connexion refaite chez le fournisseur. « Se déconnecter » passe aussi chez le fournisseur, et une app qui se déconnecte ferme la session du navigateur qui l'avait connectée : la connexion suivante redemande (`prompt=login`). Détails : [docs/relais-prive-et-sso.md](../../docs/relais-prive-et-sso.md), 6. `/v1/health` donne les noms des fournisseurs (`sso`), que les apps montrent en vérifiant le relais. Si le fournisseur ne répond pas, la page le dit et la connexion par mot de passe reste possible (sauf `SSO_ONLY`).


### Gérer les comptes du relais

La page `https://relais.exemple.org/gestion`, « Comptes » : chaque compte avec son nom, son adresse, sa façon de se connecter, ses équipes et sa dernière connexion. Les autres pages montrent les ordinateurs reliés, les équipes, le SSO (« Essayer la connexion ») et la version du relais. **Suspendre** ferme ses sessions (navigateurs et apps) et refuse ses connexions, sans rien effacer ; **Réactiver** le rouvre ; **Supprimer le compte** demande confirmation puis efface le compte comme « Supprimer le compte » de la personne. **Retirer l'application de codes** (l'icône « code », sur les comptes qui en ont une) demande confirmation, puis la retire avec ses codes de secours ; la personne reçoit un e-mail, et le journal du compte garde une ligne. Vérifiez d'abord, autrement que par e-mail, que la demande vient bien d'elle. Entrée par le mot de passe de `config/gestion` ou par un compte de `RELAY_MANAGERS` (qui ne peut rien changer ici à son propre compte ; le mot de passe de `config/gestion`, lui, permet de les changer tous). **Rendre la gestion de ses équipes** (l'icône « passkey ») rend ses équipes à une personne dont le mot de passe a été refait par e-mail et qui n'a plus sa passkey d'avant ; vérifiez-la de la même façon. En ligne de commande :

```sh
docker compose exec relay kybernow-relay comptes liste     # le numéro en tête est celui du journal (compte=…)
docker compose exec relay kybernow-relay comptes suspendre ana@exemple.org     # puis : reprendre ana@exemple.org
docker compose exec relay kybernow-relay comptes verifier ana@exemple.org     # rendre la gestion de ses équipes, une fois la personne vérifiée
docker compose exec relay kybernow-relay comptes supprimer ana@exemple.org --oui
```

Ces commandes travaillent sur la base, à côté du relais qui tourne : un ordinateur connecté n'apprend la suppression de son compte qu'à sa prochaine connexion au relais. D'ici là, le relais ne donne plus aucun accès avec ce compte, mais l'ordinateur se croit encore rattaché. Depuis la page « Comptes », il est prévenu aussitôt. Pour ne pas attendre : `docker compose restart relay`.

## Appareils approuvés (relais privé)

Avec `RELAY_APPROVAL=on`, ce relais ne laisse passer que les apps et les Stations que vous avez acceptées ([docs/relais-prive-et-sso.md](../../docs/relais-prive-et-sso.md), 3). Les invités d'un partage passent toujours, par le code ou le lien que leur donne une Station acceptée. Avec ou sans les comptes.

```sh
mkdir -p data && sudo chown 65532:65532 data      # la base des appareils, à l'utilisateur de l'image
echo 'un long mot de passe' > config/gestion && chmod 644 config/gestion
nano .env                                          # RELAY_APPROVAL=on
docker compose up -d relay
```

- **Le code de l'appareil** : à sa première connexion, chaque app et chaque Station donne un code de huit signes (« KQ7M-4XPA »), tiré de sa clé ; l'app l'affiche (« {relais} attend l'accord de son gestionnaire pour cet appareil. Code de l'appareil : … »), Admin aussi (« Relais injoignable (en attente de l'accord du gestionnaire, code …) »). Comparez-le avant d'accepter.
- **La page `/gestion`** (`https://relais.exemple.org/gestion`) : les demandes en attente dès l'accueil, puis dans « Appareils » les ordinateurs, les apps et les appareils refusés, avec « Accepter », « Refuser », « Retirer » (l'appareil oublié redemandera). Entrée par le mot de passe de `config/gestion` (10 essais par quart d'heure), ou, avec les comptes, par un compte de `RELAY_MANAGERS` connecté dans ce navigateur.
- **En ligne de commande** : `docker compose exec relay kybernow-relay appareils liste`, puis `… accepter KQ7M-4XPA`, `… refuser …`, `… retirer …`. Le journal du relais note chaque nouvelle demande avec la commande à taper.
- Une app d'avant la 0.11.11, sans clé d'appareil, est refusée : mettez-la à jour. Les décisions sont dans `data/appareils.db` : sauvegardez-la avec le reste de `data/`.

## Exploitation

- **Journaux** : `docker compose logs relay`, 30 Mo au plus (10 Mo × 3, réglé dans le compose et pris quand le conteneur est refait) ; le plus ancien s'efface d'abord, et une mise à jour du relais repart d'un journal neuf. Identifiants et versions des Stations, heures, pannes ; ni adresse IP, ni adresse e-mail, ni code de partage, ni chemin de page. `RUST_LOG=debug` dans `.env` en dit plus, **adresses IP comprises** : pour trouver une adresse à bannir, puis à retirer.
- **Métriques** (Prometheus, `http://127.0.0.1:9464/metrics`) : `relay_stations_connected{transport}`, `relay_clients_connected{kind}`, `relay_sessions_active`, `relay_bytes_total{leg,dir}`, `relay_datagrams_total{result}`, `relay_code_lookups_total{result}`, `relay_codes_active`, `relay_handshakes_total{alpn,result}`, `relay_rtt_seconds{peer}`, `relay_limit_hits_total{limit}`, `relay_tls_cert_expiry_seconds`, `relay_egress_mbps`, `relay_journals_total{result}`, `relay_journals_waiting`, `relay_journal_bytes` (journaux déposés). Une alerte sur `relay_tls_cert_expiry_seconds < 1209600` (14 jours) prévient d'un jeton Gandi expiré. `relay_handshakes_total{alpn="browser_tls"}` compte les navigateurs passés de bout en bout (`refused` : Station absente ou trop ancienne).
- **Bannir** : une adresse ou un réseau par ligne dans `config/banlist.txt` (`203.0.113.0/24`, `#` pour un commentaire) ; pris dans les 30 secondes.
- **Santé** : `docker compose ps` montre l'état du contrôle de santé (`kybernow-relay --healthcheck`).
- **Pages** : `https://<nom>/` (saisie du code ; `https://<nom>:<port>/` hors du 443), `/j/<code>`, `/privacy`, `/assets/…`, `/v1/health`, `/journal/<id>` et `/v1/journal…` (les journaux déposés par les téléviseurs et Link OS, chiffrés sur l'appareil, gardés en mémoire une heure au plus : [docs/relais.md](../../docs/relais.md#dépôt-dun-journal)) ; avec les comptes, `/compte/…`, `/conditions` et `/confidentialite`.

## Les pages

Les pages du relais suivent les maquettes de la 0.90 (`docs/refonte-0.90/cristal`), au pixel près. Le serveur les écrit entières : elles marchent sans JavaScript, en clair et en sombre suivant le système, de 320 points de large à un grand écran, au clavier et au lecteur d'écran.

`https://<nom>/` ne garde que l'essentiel : le champ « Rejoindre avec un code » (il envoie `/j?code=…`, qui renvoie vers la page de l'ordinateur ou dit pourquoi pas), l'entrée du compte quand le relais en a, ce qu'est KyberNow et la confidentialité. Les liens vers le site mènent à `https://www.kybernow.app/`, en français ou en anglais selon la page. Les textes suivent [docs/ton-du-site.md](../../docs/ton-du-site.md), sans liste de plateformes.

- **Code** : `src/ui.rs` (les composants : bouton, champ, case, liste, fiche, page à formulaire, page à lire ; il échappe tout ce qu'on lui donne en texte), `src/textes.rs` (les textes, par clé), `src/pages.rs` (accueil, confidentialité, journal, erreurs), `src/accounts/pages.rs` et `console_pages.rs` (comptes), `src/gestion_pages.rs` (gestion).
- **Textes** : les catalogues communs `apps/core/src/i18n/ecrans/relay.*.json` et `admin.*.json`, tirés des maquettes et copiés dans `assets/textes/`. Un texte que les maquettes n'ont pas s'écrit à côté du code, en français et en anglais (`t(lang, "…", "…")`).
- **Langue** : français si le navigateur est en français, anglais sinon (`Accept-Language`) ; `?lang=en` ou `?lang=fr` force la langue (le lien « English » ou « Français » de chaque page), sans cookie, et les formulaires le gardent.
- **Fichiers** : tout vient du relais, rien d'un tiers. `/assets/relais.css` (jetons et mise en page ; `/assets/espace.css`, la même avec l'espace du compte et la gestion : une page n'en charge qu'une), `/assets/archivo.woff2`, `/assets/martian-mono.woff2`, le bloc (`.webp`, clair et sombre), le symbole et `/assets/share-mail.png` (celui des e-mails) et `/assets/kybernow-share-mail.png` (le logo des e-mails d'avant la 0.90), sans version, sont embarqués dans le binaire (`include_bytes!`) ; les pictos et le logo sont écrits en ligne dans la page. Chaque adresse porte la version des fichiers (`?v=`, huit chiffres d'un SHA-256 de leur contenu) : la réponse se garde un an (`immutable`), et un fichier changé change d'adresse. Une adresse inconnue donne la page « introuvable ».
- **Politique de contenu** : `default-src 'none'; style-src 'self'; font-src 'self'; img-src 'self'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'`. À l'accueil, `form-action` admet en plus les Stations de ce relais (`https://*.<domaine>`, et la zone des certificats de bout en bout) : le formulaire du code répond par une redirection vers l'une d'elles, que le navigateur vérifie aussi. Partout ailleurs elle reste à `'self'` : un formulaire qui finit hors du relais (chez le fournisseur d'identité, ou « Ouvrir Admin » après la connexion) passe par une page qui y mène, jamais par une redirection (`Cx::leave`, cookie `__Host-kn_envoi`, une minute). Pas de style en ligne, pas de cookie hors des comptes, pas de mesure d'audience, aucune requête vers un autre site. Les pages restent en `noindex`. Trois exceptions, avec les scripts du relais seulement (`script-src 'self'`) : l'accueil (`/assets/accueil.js` : les six cases du code et l'attente ; sans lui, un champ ordinaire), les comptes (`/assets/passkey.js`, `/assets/tz.js`, `/assets/compte.js`) et la page d'un journal (`/journal/<id>`), qui ajoute aussi `connect-src 'self'` pour `/assets/journal.js` (déchiffrer et décompresser dans le navigateur ; une seule requête, vers ce relais).
- **Ports** : la page ne cite jamais l'adresse du relais (chemins relatifs) ; elle est la même sur le port d'écoute et sur le port public (`https://<nom>` sans port au 443).
- **Refaire les fichiers** : `relais.css` s'écrit à la main. Les copies de `brand/v3` (jetons, pictos, bloc, symbole, textes) : `node brand/v3/tools/generer.mjs` ; un essai dit si l'une est en retard. Les polices réduites au latin et leurs licences : `scripts/relay-assets.py`, qui demande `fonttools` et `brotli` (`python3 -m venv /tmp/fonts && /tmp/fonts/bin/pip install fonttools brotli`). L'image Docker ne voit que ce dossier : les copies sont dans le dépôt.

### Comparer aux maquettes, jouer les parcours

La fonction `vitrine` (`--features vitrine`) n'entre jamais dans l'image : elle ne sert qu'aux essais.

```sh
cd server/relay && KN_PAGES_DIR=/tmp/relais cargo test --lib --features vitrine ecrire_la_vitrine
cd tests/maquettes && BANC_PAGES=/tmp/relais node banc.mjs essaie relais        # chaque écran contre sa maquette
node server/relay/tests/parcours.mjs                                             # les parcours, dans un vrai Chrome
```

`parcours.mjs` lance deux relais locaux (`tests/atelier.rs`), dont un à connexion unique avec un faux fournisseur, de fausses Stations et des e-mails écrits dans un dossier, puis joue les parcours et regarde chaque page : débordement de 320 à 1440 points, champs nommés, un seul titre, aucune erreur dans la console. Rien ne sort de la machine.

## Développement

```sh
cargo test --workspace --all-features
cargo clippy --workspace --all-features --all-targets
```

Les essais tournent sur la boucle locale, sans réseau : une autorité d'essai, un relais, une fausse Station (l'agent du tunnel, un faux Admin, des échos TCP et UDP) et une fausse app (le tunnel et ses points d'écoute locaux). Ils couvrent QUIC, le repli TCP (forcé, et quand l'UDP ne passe pas), une Station en TCP avec une app en QUIC, les refus d'Admin, la Station absente puis connectée, la Station et le relais qui redémarrent, les codes et l'attente avec un faux Admin, la page d'accueil du relais et ses fichiers (langues, politique de contenu, cache), le mandataire du navigateur (en-têtes, cookies, WebSocket), les limites et les comptes (inscription, vérification, connexion, double authentification, codes de secours, mot de passe oublié, limites d'essais, CSRF, sans SMTP, passkeys avec un authentificateur logiciel, export, suppression, conditions acceptées, effacement des comptes jamais vérifiés).

Le crate `tunnel/` se prend par chemin : `features = ["station"]` pour Admin, la fonction par défaut `client` pour le cœur des apps, `server` pour le relais ; `test-webauthn` donne l'authentificateur logiciel des essais. Il porte aussi la vérification des passkeys (`webauthn`), partagée par les comptes du relais et la clé d'Admin à distance de la Station. Il compile pour iOS et Android (rustls avec ring, pas d'OpenSSL).
