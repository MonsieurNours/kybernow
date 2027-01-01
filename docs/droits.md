# Droits des appareils

[English](droits.en.md) · Français

Chaque appareil ajouté à une Station a un **rôle**. Un **appareil de confiance** change les réglages du quotidien depuis KyberNow Link, redémarre la Station, la met à jour et prête l'ordinateur. Les autres se connectent, rien de plus. La Station décide et vérifie seule : ni l'app ni le relais ne donnent un rôle.

Ce document est le contrat commun d'Admin, du cœur Rust et des apps Link (refonte 0.90, [PROPOSITIONS.md](refonte-0.90/PROPOSITIONS.md), section 2 ; réglages : [REGLAGES.md](refonte-0.90/REGLAGES.md)). Code : `server/admin/src/rights.rs` (registre, migration, qui appelle), `computer_api.rs` (réglages), `routes.rs` (table des routes) ; `apps/core/src/computer.rs`.

## Rôles

| Rôle | `role` | Se connecter | Réglages | Redémarrer, mettre à jour | Prêter |
|---|---|---|---|---|---|
| **Par invitation** ([invitations.md](invitations.md)) | `invited` | jusqu'à l'échéance | non | non | non |
| **Appareil ajouté** | `added` | oui | non | non | non |
| **Comme avant** (migration seulement) | `legacy` | oui | non | oui | oui |
| **Appareil de confiance** | `trusted` | oui | oui | oui | oui |

- **Se connecter** comprend tout ce qui sert à sa propre session : écran, son, micro, caméra, enregistrer sa session, partager l'écran de sa session. S'y ajoutent les **consoles PlayStation** du réseau ([playstation.md](playstation.md)), sauf pour un appareil ajouté par une invitation (`403`) : il a sa session, pas le reste de la maison. De même pour **réveiller un autre ordinateur** du réseau, qui demande aussi un droit sur celui-là ([reveil.md](reveil.md)). Et pour **devenir un écran en plus ou recevoir une session** ([ecran-en-plus.md](ecran-en-plus.md)).
- Le rôle suit le **compte Kyber** qui s'authentifie, jamais l'identifiant que l'appareil annonce (`device.id`), qu'il choisit librement. Il est aussi lié au mot de passe de ce compte : un compte supprimé puis recréé sous le même nom n'hérite de rien.
- Un compte tapé à la main (celui de l'installation, ou d'Utilisateurs) peut servir à plusieurs appareils : son rôle vaut pour tous, et Admin les nomme.
- Dans la liste d'Admin, chacun a sa ligne : un compte créé pour un appareil reste cet appareil, et un identifiant déjà pris par un autre compte ne se partage pas.
- **Tout ce qui n'est pas connu est un appareil ajouté** : compte absent du registre, rôle d'une version plus récente. Registre abîmé : mis de côté et remplacé tout de suite, tous les appareils sont de simples appareils ajoutés, et Admin le dit. Registre qui ne se lit pas pour l'instant : de même, et rien n'est écrit par-dessus ; tout revient quand il se lit.

### Qui devient de confiance

- Sur une Station neuve, **le premier appareil accepté** par l'installateur (jeton de l'installateur) ou dans Admin. Accepté par l'icône près de l'horloge, il est seulement ajouté, et le suivant n'en profite pas : donner ce droit demande Admin ou l'installateur.
- Le compte de l'installation est un appareil ajouté au départ.
- Les suivants : dans Admin (« Accès »), ou depuis un appareil de confiance, **sur le réseau de l'ordinateur**. Celui-ci peut aussi renoncer à son propre droit. Retirer le droit d'un autre, ou ouvrir un compte partagé, se fait dans Admin.
- Un appareil ajouté par une invitation ne peut pas le devenir : on l'ajoute avec un code, et il ne dépend plus de l'invitation.
- Un appareil ajouté de nouveau (réinstallé) repart simple appareil ajouté.

### Ajouter par code

Sans compte, sur le réseau local seulement (jamais par le relais). Le calcul est commun à Admin et au cœur : `server/relay/tunnel/src/pairing.rs`.

| Route | |
|---|---|
| `POST /api/pair/start` `{"device"}` | `{"id", "commit"}` : `commit` est le SHA-256 de `kn-pair/2 commit` et de la valeur de la Station (32 octets). Rien n'est encore montré |
| `POST /api/pair/start/{id}` `{"nonce"}` | la valeur de l'app (32 octets, hexadécimal) contre celle de la Station : `{"nonce", "expires_in"}`. Une seule fois, dans les 30 secondes. Admin montre la demande |
| `GET /api/pair/request/{id}` | `pending`, `refused`, `expired`, ou `accepted` avec l'accès, livré une fois |
| `POST /api/pair/request` | apps d'avant la 0.90 : `426`, et `pair_old_apps` dans l'état d'Admin (`OLD_APPS_BY_CODE`) |

Le code : les 8 premiers octets, modulo 1 000 000, du SHA-256 de `kn-pair/2 code` puis de l'empreinte du certificat (`sha256:aa:bb…`), de la valeur de l'app, de celle de la Station, de l'identifiant et du nom de l'appareil, chacun précédé de sa longueur sur 8 octets. Limites (`429`) : par adresse, 10 demandes par minute, 2 en attente et 6 échanges par 5 minutes ; pour toute la Station, 20 échanges par 5 minutes. Une adresse IPv6 compte par son /64.

### Avec un compte KyberNow

Il faut **les trois** : le droit Administrer dans le jeton (le relais, [comptes.md](comptes.md)), la décision d'Admin sur cet appareil (la Station), et la **clé de cet appareil**.

| Droit du jeton | Décision d'Admin | Rôle |
|---|---|---|
| sans Administrer | peu importe | `added` |
| Administrer | aucune | `legacy` : redémarrer, mettre à jour, prêter, comme avant |
| Administrer | de confiance | `trusted` |
| Administrer | retirée | `added` |

**La clé** est celle que chaque app a déjà ([relais-prive-et-sso.md](relais-prive-et-sso.md), 3) : l'app signe chaque jeton (en-tête `x-kybernow-device`, `<clé publique>.<signature>` en base64, sur `kn-appareil-station/1`, un retour à la ligne et le jeton ; le cœur s'en charge). Admin montre le code de l'appareil avant de donner le droit : le comparer à « Code de cet appareil » dans l'app (Réglages de l'app › Comptes). Le droit vaut pour cette clé seule : sans elle, ou avec une autre, l'appareil est `legacy`. La clé retenue est celle dont Admin a montré le code (`key` de `GET /api/rights`, renvoyée avec la décision ; `409 key_changed` si l'appareil en a prouvé une autre entre-temps). App réinstallée : Admin dit que la clé a changé, montre le nouveau code et propose de redonner le droit. Ce droit se donne dans Admin seulement. App d'avant, sans preuve : elle ne peut pas être de confiance ; lui retirer ce qu'elle a se peut toujours.

Le relais seul n'ouvre donc jamais les réglages. Un appareil bloqué dans Admin n'est plus de confiance, même débloqué ensuite. Détacher la Station efface ces décisions.

#### La clé à chaque appel

Un compte de l'ordinateur peut servir à plusieurs appareils, et un appareil annonce lui-même son nom et son identifiant. Pour ce qui ne doit valoir que pour un seul, l'app signe chaque appel avec cette même clé.

1. `POST /api/device/challenge` `{"key"}` (clé publique, base64), avec le compte de l'appareil → `{"challenge","expires":600}`. Le défi vaut dix minutes, pour ce compte et cette clé. Par le relais : tunnel de l'app seulement.
2. L'appel porte `x-kybernow-challenge: <défi>.<numéro>` et `x-kybernow-proof: <clé publique>.<signature>`. Est signé, une ligne par élément : `kn-appareil-appel/1`, l'usage (« kn-direct/1 »), l'empreinte du certificat d'Admin (hexadécimal, sans `:`), le défi, le numéro, la méthode, le chemin avec ses paramètres, le SHA-256 du corps.
3. Un numéro ne sert qu'une fois. Deux appels faits en même temps peuvent arriver dans le désordre.

Refus : `401 challenge` (défi absent, échu ou déjà servi : l'app en demande un et refait l'appel, une fois), `403 bad_proof`. Avec un compte KyberNow, la clé est celle qui a signé le jeton. Une page du client web n'a pas de clé. Dans Admin : `device_key::proved` ; dans le cœur : `Console::signed_call`. Les appareils proches le demandent ([ecran-en-plus.md](ecran-en-plus.md)), usage « kn-proche/1 ».

### Migration

Au premier démarrage de cette version, chaque compte existant reçoit un rôle, écrit dans `device-rights.json` (dossier de données, réservé à SYSTEM et aux Administrateurs) :

- ajouté par une invitation encore ouverte : `invited` ;
- les autres : `legacy`. Ils gardent ce qu'ils pouvaient faire, rien de plus ;
- dans le doute (une invitation dont on ne retrouve pas le compte, et un compte sans appareil) : `added`.

Admin demande alors lesquels garder de confiance : un avis sur chaque page, et la liste dans « Accès », rien de coché. Ceux qu'on ne coche pas deviennent de simples appareils ajoutés.

## Ce que l'app lit

`GET /api/stream/info` porte `access`, calculé pour cet appareil **et ce chemin** (réseau ou relais) :

```json
"access": { "role": "trusted", "settings": true, "restart": true, "update": true, "lend": true, "trust": true, "locked": null }
```

| Champ | Sens |
|---|---|
| `settings` | lire et changer les réglages de l'ordinateur |
| `restart`, `update` | `POST /api/stream/station/restart`, `/update` ; avec `update`, demander la vérification : `/check` |
| `lend` | faire l'hôte du prêt (`/api/lend`, `/code`, `/requests/{id}`, `/take-back`) |
| `trust` | rendre un autre appareil de confiance |
| `locked` | `"lent"` pendant un prêt : réglages lisibles, pas modifiables |
| `until` | échéance de l'invitation (secondes Unix), pour `invited` |

Tout champ absent vaut non. L'app montre ses rubriques d'après ces champs, pas d'après `role`.

Dans le cœur : `Info::settings_access()` (`open`, `lent`, `not_trusted`, `invited`, `station_too_old`, avec leur texte FR et EN), `Info::can_restart()`, `can_update()`, `can_lend()` ; `Console::computer()` et `Console::computer_call(méthode, chemin, corps)` ; `computer::Power::read`, `set_stay_awake`, `set_start_with_computer` (après `startup_off_warning(langue)`), `proposed_duration`, `set_proposed_duration` ; `SettingsError` (`kind()`, `text(langue)`, `is_access()` : relire `info` et verrouiller) ; `app_icon(nom)`, `download_recording(nom, fichier, avancement)` (par morceaux ; une coupure se retente une à deux minutes, puis l'appel échoue et le suivant reprend là, sauf si la vidéo a changé ou disparu, ou si le droit manque ; le fichier n'apparaît qu'entier).

Pour les ponts, les mêmes réponses en JSON partout (`computer::bridge`) : Apple `HostInfo.rights`, `ConsoleClient.computer(_:_:body:)`, `appIcon`, `downloadRecording` ; Android `ComputerRights.of(info)`, `ConsoleClient.computer`, `appIcon`, `downloadRecording`. L'app montre ses rubriques d'après `settings`, jamais d'après `role`.

### Entre versions

| | Station d'avant les rôles | Station avec les rôles |
|---|---|---|
| **App d'avant** | rien ne change | elle ignore `access` ; un refus arrive en `403` avec sa phrase, qu'elle affiche |
| **App neuve** | pas d'`access` : aucun réglage (« Mettez à jour KyberNow Station… »), redémarrer et mettre à jour comme avant | selon `access` |

Revenir à une version d'avant ne casse rien, mais elle ignore les rôles : tout appareil appairé y redémarre la Station. Un appareil ajouté pendant ce temps est un appareil ajouté au retour.

## Routes

Toutes sous `/api/computer`, compte de l'appareil (`Basic`, ou `KyberNow <jeton>`), `x-kyber-admin` sur les écritures. Une seule porte (`computer_api::gate`) vérifie le rôle avant chaque route. Les réglages sont ceux d'Admin, avec sa validation ; aucun n'est tenu à part. Une écriture ne donne que les champs à changer ; un champ ou une valeur inconnus la font refuser en entier.

| Route | Quoi |
|---|---|
| `GET /api/computer` | tout d'un coup : `access`, `restart_pending`, `screen`, `sound`, `wake`, `waking`, `awake`, `idle`, `startup`, `titles`, `share`, `lend`, `recordings`, `update`. Une rubrique absente n'existe pas sur cette Station |
| `PUT /api/computer/screen` | `trigger` (`apps`, `all`, `off`), `on_mode_change` (`follow`, `restore`), `hdr` (`auto`, `never`), `hdr_desktop_gamma` (`2.2`, `srgb` ; Windows), `width`, `height`, `refresh` |
| `POST /api/computer/screen/try` | « Essayer 15 s », au mode par défaut ; `409 session` si quelqu'un s'en sert |
| `POST /api/computer/screen/restore` | « Rallumer mes écrans » ; `409 session`, sauf `{"force": true}` |
| `PUT /api/computer/sound` | `trigger`, `channels` (`auto`, `stereo`, `5.1`, `7.1`), `quality` (`standard`, `hd`, `studio`) |
| `PUT /api/computer/awake` | `{"session": bool}` : « Rester éveillé pendant une session », tout de suite : pas de veille automatique ; mettre en veille et fermer le rabat restent possibles. Coupé, l'écran reste quand même allumé pendant la session sous Windows. Le prêt activé garde l'ordinateur éveillé quoi qu'il en soit |
| `PUT /api/computer/idle` | `{"minutes": 0, 15, 30 ou 60}` : « Sessions inactives » ([sessions-inactives.md](sessions-inactives.md)), tout de suite, session en cours comprise ; 0, jamais (au départ). `GET /api/computer` donne aussi `choices` |
| `PUT /api/computer/away` | `{"direct": bool}` : « Connexion directe hors de chez vous » ([connexion-directe.md](connexion-directe.md)), tout de suite ; éteinte au départ. `409 away_off` tant que « Accès hors de chez vous » est coupé dans Admin. `GET /api/computer` donne `away` (`remote_access`, `direct`), `null` sans relais |
| `PUT /api/computer/startup` | `{"with_computer": bool}` : « Démarrer la Station avec l'ordinateur », le vrai réglage du système (celui de l'icône et de l'installateur) ; `null` dans `GET /api/computer` s'il ne se lit pas. Couper demande `"confirm": true`, sinon `409 confirm` : une fois éteint puis rallumé, l'ordinateur ne sera plus joignable à distance |
| `PUT /api/computer/wake/others` | `{"enabled": bool}` : « Peut réveiller vos autres ordinateurs » ([reveil.md](reveil.md)) |
| `PUT /api/computer/wake/by` | `{"computer": id}`, ou `null` (Auto) : « Réveillé par » ; `404 unknown_computer` s'il n'est pas dans `waking.computers` |
| `PUT`, `DELETE /api/computer/wake/computers/{id}` | présenter un autre de ses ordinateurs (`{"name"}`, l'app s'en charge), « {nom} peut être réveillé d'ici » (`{"allowed"}`) ; l'oublier. `409 full` au-delà de 16 |
| `GET /api/computer/apps`, `POST /api/computer/apps/refresh` | catalogue : `suggestions` et `apps` (`kind`, `target`, `name`, `icon`), sans chemin d'exécutable |
| `GET /api/computer/apps/icon/{name}` | icône (PNG) |
| `GET /api/computer/titles` | jeux et apps à l'accueil ([titres.md](titres.md)) : `show`, `guests`, et tous les titres, `shown` et `favourite` pour chacun |
| `PUT /api/computer/titles` | `show` (« Montrer les titres sur l'accueil »), `guests` (`none`, `favourites`, `home`) |
| `PUT /api/computer/titles/{id}` | `{"favourite", "shown"}` ; `404 unknown_title` |
| `GET /api/computer/apps/devices` | l'app au début de la session de chaque appareil ; `id` propre à cette liste |
| `PUT /api/computer/apps/devices/{id}` | `{"launch": {"kind", "target", "close_at_end", "skip_desktop"}}` ou `{"launch": null}` ; du catalogue seulement (`400 unknown_app`) |
| `GET`, `PUT`, `DELETE /api/computer/share` | `enabled` (« Autoriser le partage »), `guests_speak` (partage en cours) ; le partage ; l'arrêter |
| `POST /api/computer/share/code` | nouveau code |
| `POST`, `DELETE /api/computer/share/guest/{id}` | `{"role"}` ; retirer |
| `POST /api/computer/share/guest/{id}/{action}` | `accept`, `refuse` |
| `GET`, `PUT /api/computer/lend` | `enabled`, `steam`, `apps` (du catalogue, ou déjà permises), `host_name`, `duration` (« Durée proposée » d'un nouveau prêt : `3600`, `7200`, `14400`, ou `null` sans limite) |
| `GET /api/computer/lend/friends` | nom, créneaux, dernière partie |
| `PUT /api/computer/lend/friends/{id}` | `{"slots": […]}` |
| `GET`, `PUT /api/computer/recordings` | `allowed`, `keep_days` (`7`, `30`, `90`, `0`), `folder` (vide : Vidéos › KyberNow ; sinon dans le dossier personnel, `400 bad_folder`) |
| `GET`, `DELETE /api/computer/recordings/files/{name}` | lire (`Range`, `?download=1`), supprimer. **Tous les `.mp4` du dossier choisi**, pas seulement ceux de la Station : comme dans Admin |
| `GET`, `PUT /api/computer/update` | `channel` (`stable`, `beta`) ; installer : `/api/stream/station/update` |
| `GET /api/computer/devices` | nom et rôle de chacun, `you`, `can_trust`, `can_leave` ; jamais un compte ni un identifiant |
| `PUT /api/computer/devices/{id}` | `{"role": "trusted"}`, ou `"added"` pour soi ; sur le réseau seulement |

**Quand ça vaut.** Écrans et son : à la prochaine connexion ; une session en cours garde les siens. `sound.quality` et `share.enabled` sont lus par Kyber à son démarrage : la réponse dit `restart_pending`. Le reste : tout de suite. Le droit et le prêt se vérifient au moment d'agir, une fois la demande entière arrivée.

**Refus** : `{"error": <texte dans la langue de l'app>, "code"}`.

| | |
|---|---|
| `401 unauthorized`, `token_expired`, `bad_token` | compte ou jeton refusé |
| `403 not_trusted` | pas de confiance, ou plus |
| `403 no_right` | compte KyberNow sans le droit Administrer |
| `403 network_only`, `admin_only` | à faire sur place, ou dans Admin |
| `403 relay_forbidden` | page servie par le relais ; ou Station d'avant, jointe par le relais |
| `409 lent` | changement pendant un prêt |
| `409 session` | quelqu'un se sert de l'ordinateur (`device`) |
| `409 confirm` | à confirmer d'abord : le texte dit ce que cela change |
| `409 fixed` | rôle qui ne se change pas |
| `400 bad_request`, `unknown_app`, `bad_folder` ; `404 unknown_…` | valeur refusée ; plus là |
| `408`, `413 bad_request` | corps incomplet après 10 s, ou de plus de 256 Kio |
| `404` sans `code` | la Station ne connaît pas cette route |
| `429 locked` | trop d'essais (`retry_after`) |

Le fil d'Admin dit qui a changé quoi (« Réglage changé depuis {appareil} : Écrans »).

### Pas encore là

Dessinés dans [REGLAGES.md](refonte-0.90/REGLAGES.md), sans rien derrière aujourd'hui. Côté ordinateur, chaque lot ajoute son réglage, sa route ici et sa ligne dans `routes.rs`.

| Réglage de l'ordinateur | Où |
|---|---|
| Manette vue par les jeux | fonction 5, après son étude |
| L'image de chaque vidéo dans « Dernières vidéos » | à créer dans la Station : aujourd'hui, le nom, la date, la durée et la taille |
| Arrêter un enregistrement depuis l'icône de l'ordinateur | à créer dans l'icône ([SYSTEME.md](refonte-0.90/SYSTEME.md)) |

Côté appareil, aucun droit en jeu : ces réglages manquent au cœur ou aux apps.

| Réglage de l'appareil | Où |
|---|---|
| Images par seconde (comme cet écran, 60, 30) | à créer dans le cœur : aujourd'hui, la fréquence suit la définition |
| Agrandir l'image à la taille de l'écran | fonction 10 |
| Netteté | fonction 10, avec l'agrandissement |
| Sons de l'interface | lot des sons, écoutés par l'auteur avant tout branchement |

### Dans Admin seulement

Comptes et utilisateurs, retrait d'un appareil ou d'un droit, invitations, comptes d'amis (identifiant, mot de passe, ajout, suspension, retrait), relais et Admin à distance, port et adresses, encodeur et moteur, fichier de configuration, version précédente, journaux, mot de passe d'Admin, app choisie par son fichier, dossier d'enregistrement sur un autre disque. Pour Admin : `GET /api/rights`, `PUT /api/rights/{id}` `{"role", "key"}`, `POST /api/rights/review` `{"trusted": [id]}` ; `POST /api/pair/accept/{id}` accepte `{"trust": bool}`.

## Table des droits

Chaque route d'Admin est classée dans `server/admin/src/routes.rs`. Une route absente de la table est refusée, même à Admin, et fait échouer les essais.

| Qui | Se connecter | Réglages | Redémarrer, mettre à jour | Prêter | Admin, routes locales |
|---|---|---|---|---|---|
| Personne | non | non | non | non | non |
| Par invitation, appareil ajouté | R T | non | non | non | non |
| Comme avant | R T | non | R | R T | non |
| De confiance | R T | R T | R | R T | non |
| Compte KyberNow, droit Session | R T | non | non | non | non |
| Compte, Administrer, sans décision | R T | non | R T | R T | non |
| Compte, Administrer, de confiance | R T | R T | R T | R T | non |
| Compte, Administrer, retiré dans Admin | R T | non | non | non | non |
| L'ami d'un prêt, un invité de partage | non | non | non | non | non |
| Session d'Admin | R | R | R | R | R |

R : réseau local. T : tunnel de l'app par le relais, « Accès hors de chez vous » allumé. **Jamais les réglages par une page servie par le relais** (`admin_http`, `browser_tls`), sauf « Admin à distance », qui a sa propre session. Un compte Kyber ne redémarre pas la Station par le relais, même de confiance ([relais.md](relais.md)).

**Pendant un prêt** : l'emprunteur n'a accès à rien d'ici. Un appareil de confiance lit les réglages, ne les change pas, et peut reprendre l'ordinateur. Admin reste ouvert.

**Depuis l'icône de l'ordinateur**, accepter un appareil, prêter, partager un écran, redémarrer et mettre à jour la Station demandent que personne d'autre ne tienne le clavier à distance sans ce droit : ni un appareil ajouté ou venu par une invitation, ni un invité de partage qui joue, ni l'ami d'un prêt. Sinon, cela se fait dans Admin. C'est Kyber qui dit qui est connecté. S'il ne répond pas, personne n'entre par l'icône ; redémarrer et mettre à jour restent possibles. Une connexion abandonnée avant l'image ne compte pas. Kyber connaît le compte KyberNow, pas l'appareil : tous les appareils de ce compte doivent avoir le droit.

« Accepter » et « Prêter » restent dans l'icône, et l'hôte y gère ses invités même quand l'un d'eux a le clavier : l'icône se fie aux sessions en cours au moment de la demande.

## Retrait

Tout passe par une seule fonction, `cut::access` (`server/admin/src/cut.rs`) : elle ferme d'abord le relais, puis ce qu'Admin tient (session, places, prêt), puis les sessions dans Kyber. S'il ne répond pas, le reste est déjà fermé, et l'ordre lui est redit jusqu'à ce qu'il soit fait. S'il redémarre et oublie ses refus, il les réentend tant que le dernier jeton de l'appareil peut servir (130 secondes). Un refus court n'écourte jamais un refus plus long. Le retrait se décide sur le compte et l'entrée de l'appareil en session, et ferme le nom que sa session porte dans Kyber.

- **Un droit** : chaque requête relit le rôle. Le refus vient à la suivante, jeton en cours compris.
- **Un appareil, un compte, une invitation échue** : son compte est supprimé, sa session est fermée dans Kyber, qui le refuse jusqu'à ce qu'il ait relu ses comptes (l'ordre est renouvelé d'ici là, même après un redémarrage d'Admin : `pending-access.json`) ; il ne joint plus Kyber ni les consoles du réseau par le relais. Les écrans et le son reviennent dans les 20 secondes.
- **Kyber relit ses comptes** en redémarrant, dès qu'il ne sert personne : Admin le lui demande avant (`GET /kybernow/sessions`), car après un redémarrage d'Admin seul, lui seul connaît la session en cours. Muet, il est redémarré au bout d'une minute. Relancé entre-temps (ordinateur redémarré), il a déjà tout lu : rien de plus. Liste d'attente illisible et sans copie : il relit tout.
- **Un compte supprimé puis recréé sous le même nom** n'est plus un compte retiré : il attend son accès, et Kyber refuse l'ancien mot de passe d'ici là.
- **Un compte KyberNow bloqué**, les comptes coupés ou la Station détachée : la session finit, comme sa place dans un partage et son prêt. Les autres appareils du même compte peuvent attendre deux minutes avant de se reconnecter.
- **Une fin demandée** (Admin, un autre appareil prend la main) : l'app a 20 secondes pour finir, pendant lesquelles son autorisation par le relais ne se renouvelle plus ; ensuite, elle est coupée. L'appareil garde son accès et peut revenir.
- **Une reprise de main** : l'app qui n'a pas répondu en 7 secondes est fermée dans Kyber, sans refus.
- **Un prêt qui commence** : tout ce que les appareils tiennent d'ouvert finit, session en cours ou non. La session a 7 secondes pour finir ; Kyber refuse son compte jusqu'à la fin du prêt, mot de passe compris, et ce refus se lève alors aussitôt.
- **Un appareil qui n'est plus de confiance** : sa session continue.
- **Un appareil ajouté de nouveau** : son ancien accès est coupé de la même façon.
- Si le disque refuse l'écriture, le retrait vaut quand même, et Admin affiche l'erreur ; un droit donné, lui, n'est pas pris.
