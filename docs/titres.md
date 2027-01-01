# Jeux et apps à l'accueil

[English](titres.en.md) · Français

Sous chaque ordinateur, KyberNow Link montre ses jeux et ses apps. Un clic ouvre la session et lance le titre. Fonction 3 de la 0.90 ([FONCTIONS.md](refonte-0.90/FONCTIONS.md), réglages : [REGLAGES.md](refonte-0.90/REGLAGES.md), « Applications »).

Ce document est le contrat commun d'Admin, du cœur Rust et des apps Link. Code : `server/admin/src/titles/` (bibliothèques, images, droits, lancement), au-dessus du catalogue de `launch.rs` et `linux_apps.rs` ; `apps/core/src/titles.rs`.

## Ce que voit l'utilisateur

- Sous l'ordinateur choisi : le titre à reprendre, puis les favoris, puis les derniers ouverts. « Tout voir » donne la liste entière, avec une recherche et un filtre par origine.
- Un clic ouvre la session et lance le titre. **Il passe avant l'app « Au début de la session »** ([link-ui.md](link-ui.md)), même en profil Bureau.
- Ordinateur éteint : la liste gardée par l'appareil reste là. Un titre choisi s'ouvre quand l'ordinateur répond, dans les deux minutes ; « Ne plus attendre » l'oublie.
- Station d'avant cette version, titres coupés, ou aucun titre permis : la rangée n'apparaît pas.

## D'où viennent les titres

| Origine | `source` | Windows | Mac | Linux |
|---|---|---|---|---|
| Steam | `steam` | oui | oui | oui (paquet, Flatpak) |
| Epic Games | `epic` | oui, ancien et nouveau lanceur | oui, ancien lanceur | par Heroic ; le nouveau lanceur, en préversion, n'y a pas encore d'adresse pour ouvrir un jeu |
| GOG | `gog` | oui, avec ou sans Galaxy | jeux installés dans Applications | par Heroic : pas de Galaxy pour Linux |
| Ubisoft Connect | `ubisoft` | oui | non : Ubisoft n'a pas de lanceur pour Mac | non : pas de lanceur pour Linux |
| Apps et lanceurs | `app` | menu Démarrer | dossiers Applications | fichiers `.desktop` |

- Les jeux viennent des fichiers que chaque lanceur tient sur l'ordinateur. **Aucune requête ne part vers un service**, ni pour la liste, ni pour les images.
- Un jeu passe avant son raccourci du menu : un nom ne paraît qu'une fois.
- 1000 titres au plus. Au-delà, restent d'abord les favoris et les lanceurs, 200 apps, puis les jeux joués le plus récemment ; les réglages disent combien de titres sont laissés de côté. Les outils de Steam, les désinstalleurs, les notices et les outils d'administration de Windows ne sont pas montrés d'office.
- **Lecture prudente.** Ces fichiers appartiennent à d'autres programmes : tailles, nombre et profondeur bornés, un fichier abîmé est ignoré, un chemin doit être absolu et sur un disque de l'ordinateur.
- **Quand.** La liste est gardée. Elle est relue avec le compte de l'utilisateur quand un appareil la demande et qu'un dossier de jeux ou d'apps a changé, au plus toutes les deux minutes. **Jamais pendant une session ni un prêt** : rien ne tourne en jeu, et une lecture commencée s'arrête quand une session s'ouvre, puis reprend après elle. Elle passe après tout le reste de l'ordinateur.
- **Disques du Mac.** Un disque du réseau n'est jamais lu. Un disque externe ne l'est qu'après « Relire la liste » dans Admin : macOS demande alors l'accès à la personne, qui sait pourquoi.

### Images

Une jaquette en portrait déjà présente sur l'ordinateur (celle choisie dans Steam, puis les caches de Steam, de GOG Galaxy, d'Ubisoft Connect et de Heroic), sinon l'icône du programme, sinon une jaquette que l'app dessine avec le nom. Chaque image est décodée, réduite (400 × 600 pour une jaquette, 256 × 256 pour une icône) et réécrite par la Station : l'original n'est jamais servi. Son nom vient de son contenu ; une image changée a un autre nom.

## Qui voit quoi

| Qui | Voit | Lance |
|---|---|---|
| Appareil de confiance, Admin | les titres de l'accueil, toutes les dernières parties | oui |
| Appareil ajouté, ou « comme avant » | les titres de l'accueil, ses propres dernières parties | oui |
| Appareil ajouté par une invitation, invité d'un partage, compte qui a seulement « Regarder » | selon « Titres que voient les invités » : **Aucun** (d'office), Vos favoris, Ceux de l'accueil | non |
| L'ami d'un prêt | les apps permises dans Prêt, et rien d'autre | celles-là |

- **Un invité voit, il n'ouvre pas** : `can_launch` est faux dans sa liste, et la Station refuse la demande de toute façon. L'app ne lui propose ni bouton, ni favori, ni phrase qui promet d'ouvrir un titre ; elle dit « {nom} vous montre ses jeux et ses apps. ».
- **Un ordinateur prêté garde sa rangée**, inactive : ouvrir un titre le reprendrait à la personne ([link-ui.md](link-ui.md)).
- **L'app choisie par un emprunteur** s'ouvre une fois, à son arrivée. Si elle ne se lance pas, ou n'est plus permise, le signe de vie de l'emprunt porte `title` : `{"state":"failed"}` ([pret.md](pret.md)), dit comme pour un titre.
- **Ce qui est caché de l'accueil l'est pour tous**, et ne se lance pas non plus depuis Link. Un jeu caché le reste sous son raccourci, sous le même nom chez un autre lanceur, ou quand son disque est débranché. Seuls les réglages d'un appareil de confiance et Admin le montrent.
- Un identifiant caché, refusé ou inconnu donne la même réponse.
- La liste et les images ne passent jamais par une page servie par le relais, seulement par le tunnel chiffré des apps ([relais.md](relais.md)).
- Aucun titre n'est écrit dans un journal, ni dans le fil d'Admin.
- « Vos favoris » et « caché » sont des réglages de l'ordinateur : un appareil de confiance les change pour tous. Un autre appareil garde ses propres favoris chez lui.

## Lancement

L'app envoie **l'identifiant du titre**, jamais un chemin ni une adresse. La Station le cherche dans ce que cet appareil a le droit de voir, puis relit la bibliothèque du lanceur avec le compte de l'utilisateur avant de lancer.

`POST /api/stream/prepare` prend `title` (facultatif), au début de la session. Quand elle reprend après une coupure, l'app envoie `title_opened: true` à la place : ni le titre ni l'app du début ne se rouvrent. La réponse, puis chaque signe de vie, portent :

```json
"title": { "id": "steam-570", "state": "launcher", "launcher": "Steam" }
```

| `state` | Sens |
|---|---|
| `locked` | la session de l'ordinateur est verrouillée : le titre s'ouvre au déverrouillage, 2 min au plus |
| `starting` | demandé |
| `launcher` | son lanceur était fermé, il s'ouvre d'abord |
| `updating` | une mise à jour attend : le lanceur l'installe avant de l'ouvrir |
| `open` | ouvert |
| `front` | déjà ouvert, ramené devant (sous Linux, seulement signalé : Wayland ne le permet pas). Sous Windows et sur Mac, un programme du dossier du jeu sans fenêtre n'est pas encore le jeu : le titre est demandé quand même, et ce programme est reconnu s'il ouvre une fenêtre |
| `late` | toujours verrouillée au bout de 2 min : abandonné |
| `silent` | demandé, mais pas vu au bout de 3 min |
| `gone` | plus installé |
| `failed` | le système a refusé |
| `unknown` | pas un titre pour cet appareil |

**Session déjà ouverte.** `POST /api/titles/{id}/open` `{"device_id"}` ouvre un titre dans la session de cet appareil, avec les mêmes droits et la même réponse `title` ; la suite vient par le signe de vie. `409` : cet appareil n'a pas de session. L'app du début de la session reste ouverte ; elle se ferme à la fin, si c'est son réglage.

Le même titre choisi deux fois ne se lance qu'une : encore en route, la réponse dit où il en est ; déjà ouvert, il repasse devant. Un jeu dont le lanceur ne dit pas le dossier ne peut pas être vu : passé 3 min, le choisir encore le redemande.

La session s'ouvre dans tous les cas. Un titre lancé de l'accueil n'est jamais fermé à la fin de la session (une partie non sauvegardée serait perdue), sauf s'il est aussi l'app du début de session de cet appareil, avec « Fermer l'app à la fin ».

La **durée de la dernière partie** court du moment où le jeu est ouvert à celui où il se ferme, ou à la fin de la session. Une app n'a que sa date.

## Routes

| Route | Quoi |
|---|---|
| `GET /api/titles` | la liste pour cet appareil ; `ETag`, et `304` avec `If-None-Match` |
| `GET /api/titles/image/{name}` | une image de cette liste |
| `POST /api/titles/{id}/open` | ouvrir ce titre dans la session de cet appareil, déjà ouverte |
| `POST /api/share/titles` | `{"guest", "image"?}`, secret de l'invité en en-tête |
| `POST /api/lend/titles` | `{"login", "password"}` ou jeton de compte : les apps permises, icône de 128 pixels comprise (`data`). L'`id` de l'une d'elles, dans `title` de `/api/lend/borrow`, l'ouvre à l'arrivée de l'ami |
| `GET`, `PUT /api/computer/titles` | réglages : `show`, `guests` (`none`, `favourites`, `home`), et tous les titres ; `cut`, ceux laissés de côté (aussi dans `GET /api/titles`, zéro pour un invité) ; `left_out`, sur Mac, les bibliothèques d'un disque externe pas encore lu |
| `PUT /api/computer/titles/{id}` | `favourite`, `shown` |

`resume` : le titre à reprendre, en tête de liste. `info` porte `titles: {"show", "version"}` : absent d'une Station d'avant, `null` pour qui ne voit rien. L'app redemande la liste quand `version` change.

```json
{ "version": "9f2c…", "show": true, "reading": false, "can_launch": true, "can_change": true, "resume": "steam-570",
  "titles": [ { "id": "steam-570", "name": "…", "kind": "game", "source": "steam",
                "image": "3b1f….jpg", "favourite": true, "opened": { "at": 1766900000, "seconds": 4800 } } ] }
```

## Entre versions

| | Station d'avant | Station avec les titres |
|---|---|---|
| **App d'avant** | rien ne change | elle n'envoie pas `title` : « Au début de la session » s'applique |
| **App neuve** | pas de `titles` dans `info` : pas de rangée | tout |

Origine, état ou valeur inconnus : l'app montre une app sans origine, ne dit rien d'un état inconnu, et la Station prend « Aucun » pour une valeur de `guests` qu'elle ne connaît pas.

## Dans le cœur

`titles.rs`. Une app en Rust :

1. `Store::new(dossier privé)` au lancement, puis `keep_only` avec ses ordinateurs ;
2. `Store::sync` après chaque `info`, hors du fil de l'interface : la liste si sa version a changé, puis les images qui manquent. Une Station qui ne montre plus de titres à cet appareil fait effacer la liste et les images ; ses favoris (des identifiants) restent jusqu'au retrait de l'ordinateur. `keep_going` : `titles::free`, faux pendant une session ; `titles::pause` pour le reste (une partie sur une console) ;
3. `shelf(Store::load)` pour la rangée, `Titles::search` et `sources` pour « Tout voir », `opened_text` (« Hier, 1 h 20 »), `drawn` pour une jaquette sans image ;
4. `SessionParams::title` pour ouvrir un titre ; `Platform::on_title` dit ce qu'il devient, `Progress::text` l'écrit ; `Session::open_title` si la session est déjà ouverte ;
5. `Store::set_favourite` : sur l'ordinateur depuis un appareil de confiance, chez lui sinon ;
6. `Store::forget` quand l'ordinateur est retiré. 40 Mio d'images au plus par ordinateur.

Swift (`Titles`, `HomeTitles`, `ConsoleClient.syncTitles`) et Kotlin (`Titles`, `HomeTitles`, `ConsoleClient.syncTitles`) passent par un seul appel en JSON, `titles::call_json`, dont la table est dans le code.
