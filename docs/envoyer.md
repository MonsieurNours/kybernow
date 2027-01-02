# Continuer une session sur un autre appareil

[English](envoyer.en.md) · Français

> **Contrat de la fonction 7, écrit avant le code, relu face au code et pour la sécurité.** Rien n'est encore dans une version publiée. La Station, le cœur et les apps suivent ce document ; ce qui change en codant change ici dans le même commit. La découverte, la clé des appareils, la demande, les accords et le jeton sont ceux de l'[écran en plus](ecran-en-plus.md#trouver-un-appareil-lui-demander).

« Continuer sur… » passe votre session sur un autre appareil. « Reprendre ici » fait l'inverse. Rien ne se ferme et rien ne se met en pause sur l'ordinateur.

Deux lots, dans cet ordre : **a.** la session, dans les deux sens ; **b.** « Reprendre ici » avec l'image en direct. Envoyer une seule fenêtre n'en fait pas partie (choix de l'auteur, 01/01/2027). Un lot qui n'est pas là ne se montre nulle part : la Station ne l'annonce pas.

**Mots** : *l'ancien* est l'appareil que la session quitte, *le nouveau* celui où elle va.

## Ce que vit la personne

### Continuer sur…

| Moment | L'ancien | Le nouveau |
|---|---|---|
| 1 | « Continuer sur… », puis iPad | l'accueil |
| 2, la première fois | « Demande envoyée à iPad » ; la session continue | « Continuer la session ici ? » |
| 3 | toujours l'image et le son ; « iPad prend la suite », « Annuler » | le bloc s'allume, l'image se prépare |
| 4. La première image est affichée là-bas | l'image se referme dans le bloc, le son s'éteint en 20 ms | l'image s'ouvre, le son arrive |
| 5 | « La session continue sur iPad », « Reprendre ici » | la définition passe à celle de l'iPad, sans écran de connexion |

### Reprendre ici

1. On ouvre Link sur l'iPad pendant que la session tourne sur le Mac. La carte de l'ordinateur dit « En session sur Mac ».
2. « Reprendre ici » : la première fois, le Mac demande « Continuer la session sur iPad ? ».
3. Acceptée, c'est le même passage, dans l'autre sens. Avec le lot b, la carte montre déjà l'image en direct : un toucher l'ouvre en plein écran.

Si l'ancien ne sait pas répondre (un navigateur, une app 0.13.5) ou n'a pas accepté, « Reprendre la main » reste là, comme aujourd'hui.

### L'ancien appareil, image par image

| Temps | Image |
|---|---|
| 0 ms | première image affichée ailleurs ; le son s'éteint |
| 0 à 640 ms | l'image se referme dans le bloc |
| 640 à 1 000 ms | le trait s'éteint ; le bloc garde la dernière image |
| ensuite | « La session continue sur iPad » et « Reprendre ici » |

Mouvement réduit : fondu de 220 ms. Une télé fait la même chose ; le focus va sur « Reprendre ici ».

## Lot a : la session

### Ce que la Station annonce

`near.can` de `GET /api/stream/info` porte `session`, et `near.during` aussi. Absent : la commande ne se montre pas. C'est le cas d'une Station d'avant, du réglage coupé, et d'une Station où le passage n'a pas encore été prouvé.

`near.can` ne change pas pendant une session. Ce qui empêche seulement **cette** session de passer se dit dans la réponse à la demande (`409`, avec le texte à montrer).

Les nouvelles de `POST /api/stream/near` portent en plus, pour un appareil qui a le droit de voir l'ancien ([« Qui apparaît »](ecran-en-plus.md#qui-apparaît)) :

```json
"session": { "id": "<l'ancien>", "name": "Mac", "code": null, "kind": "laptop", "gives": true, "live": false, "sees": true }
```

`gives` : l'accord de reprendre existe déjà. `live` : celui de regarder aussi (lot b). `sees` : on peut le lui demander. L'appareil en session ne se voit pas lui-même. **Un appareil ajouté qui n'a pas le droit de le voir** reçoit `"session": { "can_ask": true }`, sans nom ni identifiant : c'est par « Reprendre ici » que deux appareils ajoutés par code se font connaître. Sans ce champ, la carte garde ce qu'elle montre aujourd'hui.

### La demande

Celle de l'écran en plus : `what` vaut `session` (l'ancien envoie, le nouveau accepte) ou `bring` (le nouveau demande, l'ancien accepte). `bring` sans `to` vise l'appareil en session, quel qu'il soit. L'accord gardé est `receive` ou `give`, pour cette paire, dans ce sens.

| État | Ce qui se passe | Au plus |
|---|---|---|
| `waiting` | la question est affichée | 60 s |
| `accepted` | le jeton attend le nouveau | 30 s |
| `open` | le nouveau regarde ; la session est toujours à l'ancien | **10 s depuis l'ouverture** |
| `passed` | la session est au nouveau ; son spectateur reste jusqu'à l'image de sa connexion d'hôte | 3 s |
| `ended`, `end: "done"` | le passage est fini | |
| `ended`, autre `end` | rien n'a changé : la session est toujours à l'ancien | |

- **Rien ne prolonge les 10 secondes**, pas même un signe de vie.
- **Un passage ouvert puis abandonné, ou annulé de l'un ou l'autre côté, compte comme une demande sans réponse** : l'attente avant de redemander s'allonge, pour cet appareil et pour son compte. Un « oui » ne l'efface pas ; une session passée pour de bon, si. Ouvert puis arrêté avec `format` compte aussi ; avant l'ouverture, non.
- **« Reprendre ici » ne dit rien de l'autre avant son accord** : dans la demande vue par celui qui l'a faite, `to` et `to_name` sont vides et `stops` manque. Accepté, ils nomment l'appareil que la session quitte. L'app attend sans nom, ou avec celui que l'accueil montre déjà (`News::session`).
- **Une session ne passe qu'à un appareil à la fois.** Le jeton ne vaut que pour la session en cours au moment de la demande.
- **Le format se donne avant l'ouverture** : acceptée, la demande porte à côté de son jeton `"image": { "codec": "hevc", "yuv444": false, "hdr": false }`, avec l'en-tête de PyroWave s'il y a lieu. L'app n'ouvre rien qu'elle ne saurait lire : elle arrête la demande et propose « Reprendre la main » (`near.take_format`).
- **La question dit ce qui s'arrêtera** (`stops` : `share`, `recording`), avant que la personne réponde.
- **Arrêter dit pourquoi** : `stop` accepte `"why": "format"`. Sans lui, c'est une annulation, des deux côtés et dans les deux sens.

### Regarder : `POST /api/stream/near/open`

Le nouveau échange son jeton. La réponse est celle de l'écran en plus, avec :

```json
{ "near": "…", "secret": "…", "what": "session", "display": { "id": 101, "width": 2560, "height": 1440, "refresh": 120, "hdr": false },
  "take_within": 10, "from": "Mac", "image": { "codec": "hevc", "yuv444": false, "hdr": false },
  "kyber": { "port": 8080, "fingerprint": "…", "token": "…", "expires": 120, "holder": null } }
```

Le jeton de Kyber est celui d'un **spectateur tenu**, sous un nom propre à cette demande :

- cet écran seul, sans pouvoir en choisir un autre ;
- ni son, ni commandes, ni presse-papiers, ni micro ;
- **l'image de l'hôte, ou rien** : jamais un second encodage pour lui, même en retard ou après des pertes. Trop lent, il saute des images. Seule exception : un appareil sans HDR face à une session en HDR reçoit une image à lui, le temps du passage ;
- ses pertes et ses retards ne changent rien au débit, à la définition ni à la cadence de l'ancien.

« L'image de l'hôte, ou rien » est le correctif 0115 de Kyber (`kn_only_host` du jeton) : sans lui, un spectateur en retard reçoit une image à part.

### Prendre la suite : `POST /api/stream/near/take`

Dès que sa première image est **affichée**, le nouveau l'appelle, signé comme les autres :

```json
{ "near": "…", "secret": "…", "session": { "device": {…}, "width": 2752, "height": 2064, "refresh": 120, "audio_channels": 2, "profile": "Jeu", "mode_policy": "follow", "follow": true, "hdr": false } }
```

`session` suit une **liste de champs permis**, ceux de l'exemple ; tout autre champ est ignoré. Le nouvel hôte est **celui que sa clé désigne** : son nom et son identifiant annoncés ne servent qu'à l'affichage.

- **Seulement pour une app** : une page web, servie par la Station ou par le relais, n'y a pas accès.
- **« Annuler » pendant cet appel** ne finit pas la session : elle reste ouverte sur l'ordinateur, et l'ancien peut la reprendre.
- **Redemandé**, il rend la même réponse avec un jeton neuf, tant que cette session dure. Sans réponse, le nouveau redemande avant de conclure à un échec.

**La Station passe la session d'un seul geste.** Deux verrous, toujours dans cet ordre : les demandes, puis la session en cours. Ce qui demande un calcul (noms, droits, événements) est prêt avant de les prendre.

1. **Avant**, sous ces verrous : la demande est ouverte, c'est bien ce nouveau-là ; la session en cours est celle de la demande, et personne ne lui a demandé de finir ; aucun prêt n'a commencé, aucune autre session ne se prépare ; les deux appareils ont toujours leurs droits, et le réglage est allumé. Une seule réponse non, et **rien ne change**.
2. **Le geste** : la demande devient `passed`, et tout ce que liste le tableau plus bas change de mains.
3. **Après**, les verrous rendus : droits, prêt et réglage sont **relus**. Un seul non, et la nouvelle session est coupée aussitôt, comme tout accès retiré. Un retrait arrivé pendant le geste n'est donc jamais perdu.

La réponse est celle de `prepare`, avec en plus `"taken": true` et toujours `kyber_token`.

**Un nouveau départ** : la session passée reçoit un nouveau secret (`near_session`). Celui de l'ancien ne prouve plus rien. À tout changement de session, passage ou reprise de main, **toute autre demande liée à celle d'avant finit** : autre passage, images en direct.

Le nouveau ouvre alors sa connexion d'hôte avec ce jeton, pendant que la première garde l'image. La première se ferme quand la seconde a la sienne.

### Prévenir l'ancien, puis le couper

Dans cet ordre, toujours :

1. L'attente que l'ancien tient déjà (`POST /api/stream/near`) se termine aussitôt, avec `"moved": { "near": "…", "to": { "id": "…", "name": "iPad" } }`. Son signe de vie répond `"end": true` et le même `moved`.
2. L'app s'arrête d'elle-même : elle éteint le son, garde sa dernière image, ferme sa connexion et **ne se reconnecte pas**.
3. La Station ferme ce qu'il reste de l'ancien dans Kyber quand le nouveau a l'image de **sa connexion d'hôte** (`picture` de son signe de vie, que le cœur remet à zéro à cette connexion), 3 s après au plus tard. **Le nom de l'ancien y est alors refusé au moins 120 s**, le temps que son dernier jeton échoie. Seul un nouveau `prepare` accepté, d'un appareil de ce compte, le rouvre.

**Par le relais**, dans cet ordre aussi : aucun nouveau flux vers Kyber pour l'ancien, tout de suite ; puis `moved` ; puis ses flux et sa connexion directe se ferment. Son chemin vers Admin reste ouvert : c'est par lui qu'il apprend la suite, et qu'il peut « Reprendre ici ».

**L'ancien ne reprend jamais la session de lui-même.** Un Mac qui sort de veille n'a peut-être pas lu `moved` : la Station le garde pour sa clé, même après un redémarrage, jusqu'à ce que la personne ouvre une session. Un `prepare` que l'app fait seule porte `"resume": true`, et reçoit `409` avec `moved`.

L'ancien peut encore dire `POST /api/stream/end` : la session n'est plus à lui, donc rien n'est touché. La réponse est celle d'un appareil remplacé (`kept_for`).

### Le nom chez Kyber

Kyber connaît un nom, pas un appareil. La session passée porte un nom à elle, `kn-suite-…`, tiré au hasard à chaque passage : couper l'ancien ne coupe donc pas le nouveau, même sous le même compte.

- **Deux appareils qui se servent du même compte d'appareil** (des accès partagés entre les siens) restent deux appareils : au premier passage de l'un à l'autre, la Station donne au second un identifiant à lui, d'après sa clé, et le garde. Sous un compte tapé à la main, deux appareils qui annoncent le **même identifiant** ne se distinguent pas : le passage est refusé (`unable`), et la session reste où elle est.
- Ce nom n'a pas de mot de passe. Tant que la session le porte, `prepare` et chaque signe de vie donnent un `kyber_token` neuf, comme à un compte KyberNow. **Le cœur s'en sert dès qu'il est là**, quel que soit le compte.
- **Partout où un nom de Kyber décide d'un droit, celui-ci se ramène au compte et à l'appareil de la session en cours** : réglages devant l'ordinateur, retrait d'un seul appareil d'un compte.
- Retirer ou bloquer l'appareil, ou couper son compte, ferme ce nom et celui du compte.
- **Un nom fini ne resert jamais.**
- **Admin redémarre** : la Station garde sur disque le nom et l'appareil de la session passée. L'app redemande sa session par `prepare`, comme aujourd'hui, et retrouve ce nom. Un nom `kn-suite-…` que personne ne tient est fermé.

### Ce qui change de mains

| | Dans le même geste | Ensuite |
|---|---|---|
| Écran virtuel | il appartient au nouveau ; il n'est ni retiré ni refait | il prend sa taille comme « [L'écran suit la fenêtre](ecran-fenetre.md) » (`resize` : `live`, `on_request`, `none`), tout de suite si l'ordinateur peut le faire sans le refaire ; sinon il garde celle de l'ancien, et la personne choisit dans « Définition » |
| Son | la sortie virtuelle reste en place, avec ses voies | l'ancien se tait, le nouveau l'ouvre avec sa connexion d'hôte |
| Partage, **même compte personnel** | l'hôte devient le nouveau ; les invités et leurs demandes restent | le nouveau reçoit `share` au signe de vie suivant |
| Enregistrement, **même compte personnel** | il continue | le nouveau peut l'arrêter |
| Les deux, **autre compte ou compte partagé** | le partage s'arrête, l'enregistrement se ferme et la vidéo est gardée | la question l'avait dit ; ce qui a commencé depuis s'arrête aussi |
| Écran en plus | il reste seulement si le nouveau est l'un des deux de son accord ; sinon il se retire | un appareil qui sert d'écran ne peut pas recevoir la session (`near.is_display`) |
| Débit et réglages de l'image | ceux de l'ancien restent tant qu'il est là | ceux du nouveau dès que l'ancien est coupé |
| App ou titre ouvert | il reste ouvert, et se fermera à la fin de la session du nouveau si c'était réglé ainsi | le nouveau n'ouvre rien de lui-même : ses `prepare` suivants disent `title_opened` |
| Session inactive | le décompte repart de zéro | |
| Relais | plus aucun nouveau flux pour l'ancien ; le nouveau y a droit | ceux de l'ancien se ferment après `moved` |
| Micro, caméra, presse-papiers, manettes | ceux de l'ancien s'arrêtent | ceux du nouveau suivent ses réglages |
| Journal d'Admin | « La session de Mac continue sur iPad » | |

**Plusieurs écrans** : le principal passe, les autres se retirent et leurs fenêtres le rejoignent. Une Station où ce retrait n'est pas encore prouvé refuse la demande pour une telle session, avec `near.several_screens`.

**HDR** : si le nouveau ne l'a pas, la Station le coupe juste après le passage ; l'image se relance une fois. **PyroWave** : gardé si le nouveau le lit, sinon `near.take_format`.

**Connexion directe** : jamais pendant le passage, réseau local ou relais seulement. Une fois passée, c'est une session comme une autre.

### Quand ça n'aboutit pas

| Ce qui arrive | La Station | L'ancien | Le nouveau |
|---|---|---|---|
| « Annuler » avant le passage, par l'un ou l'autre | `end: "cancelled"` | garde la session, sans avis | revient à l'accueil |
| Pas de `take` en 10 s, ou nouveau muet | `end: "failed"`, le spectateur est coupé | `near.take_failed` | `near.take_failed_here` |
| L'ancien finit sa session avant | `end: "session"` | sa fin ordinaire | `near.session_gone`, puis l'accueil |
| Un troisième appareil ou un prêt prend la main | il gagne ; `end: "session"` | la reprise de main d'aujourd'hui | `near.session_gone` |
| Format que le nouveau ne lit pas (`why: "format"`) | `end: "format"` | garde la session, sans avis | `near.take_format`, « Reprendre la main » |
| Après le passage, la connexion d'hôte ne s'ouvre pas | la session est au nouveau | « Reprendre ici » est affiché | la reconnexion ordinaire, avec ses dix essais |
| Après le passage, le nouveau ne répond plus | la session finit comme celle de toute app disparue | **« Reprendre la main »** remplace « Reprendre ici » : il n'y a plus personne pour accepter | |

## Lot b : l'image en direct

**L'image en direct ne se montre qu'avec l'accord de l'appareil en session**, donné à cet appareil-là et pour cet usage (`live`), à part de « Reprendre ici ». Sans lui, la carte garde la dernière image.

- **Pas d'œil, pas d'image.** Chaque fois que quelqu'un regarde, un œil et son nom sont dans la barre de la session et dans l'icône de la Station, avec « Arrêter » (`watched` des nouvelles). L'image ne part qu'une fois l'app en session prévenue : elle dit qu'elle sait montrer l'œil (`"eye": true` de `POST /api/stream/near`), et la Station attend qu'elle revienne avec la réponse qui nomme celui qui va regarder. Sinon, elle refuse. **Et cela vaut tout le temps du regard** : si l'app en session se ferme, se verrouille, ou revient sans `eye`, l'image s'arrête.
- **Jamais par le relais** : ni la demande, ni l'échange du jeton, ni un signe de vie. L'app ne donne aucun relais au moteur, et s'arrête en données mobiles ou sur un partage de connexion.
- **Jamais en HDR.** Un appareil qui regarde demande une image SDR : Kyber en ferait une seconde, tout le temps du regard. `sees` et `live` valent non, et un regard ouvert finit si la session passe en HDR.
- **L'œil reste jusqu'à la fermeture confirmée** par Kyber, pas seulement demandée, sans limite de temps. Une session qui passe entre-temps l'emporte : le nouvel appareil le voit aussi. Aucune image partie, aucun œil.
- **« Arrêter » tient jusqu'à la fin de la session** : cet appareil ne peut plus regarder celle-là, même avec son accord, et même si elle passe ailleurs puis revient. « Ne plus demander » arrête aussi un regard ouvert.
- **« Voir en direct » ne dit rien de plus que ce que l'on sait déjà** : il ne s'adresse qu'à un appareil que l'on voit, et sa demande ne le nomme (`to`, `to_name`) qu'une fois d'accord.
- C'est le même spectateur tenu qu'au lot a. L'app l'arrête dès que la carte n'est plus à l'écran, que l'app n'est plus devant, ou après cinq minutes sans geste ; un geste la fait revenir, si l'accord est gardé. **Sans signe de vie, la Station coupe d'elle-même.** Deux appareils au plus regardent à la fois. Rien pendant un prêt.
- **Un passage termine tous les directs** de la session. Une reprise de main aussi.
- **Elle ne coûte rien à la session** : même encodage, et elle saute des images plutôt que de retarder. Débit, images par seconde et latence sont mesurés avec et sans ; s'ils changent, la carte garde la dernière image.

`near/open` répond comme au lot a, avec `what: "live"`, sans `take_within`. Le signe de vie (`near/beat`) la tient. **« Reprendre ici » pendant qu'on regarde** : c'est le passage du lot a. L'app garde la dernière image du direct dans le bloc jusqu'à la sienne, et le direct finit quand la session passe.

## Droits

- Seul un appareil ajouté à l'ordinateur, qui prouve sa clé, peut demander et recevoir. Un appareil venu par une invitation, un invité et un emprunteur, non.
- Pendant un prêt, rien ne s'envoie et rien ne se regarde. Un prêt qui commence arrête tout.
- Aucun mot de passe ne passe d'un appareil à l'autre. Les jetons et `secret` ne vont dans aucun journal.
- Une demande, un jeton, un nom chez Kyber et un accord ne valent que pour ce qu'ils nomment : cette session, ces deux appareils, cet usage.
- **Réglage** : « Continuer sur un autre appareil », dans Admin et dans les réglages de l'ordinateur, allumé au départ (`sessions` de `PUT /api/near/settings`). Coupé, rien ne le propose, et un passage en cours s'arrête.

## Dans le cœur

Les apps n'ont **ni seconde session, ni second décodeur** à gérer. Le cœur tient les deux connexions et ne donne qu'un flux à l'app : il passe de l'une à l'autre sur une image clé.

| Ce que fait l'app | API |
|---|---|
| ouvrir le passage | `SessionParams::passage(hote, opened)`, puis `Session::start` : une session d'hôte ordinaire |
| dire que l'image est affichée | `frame_displayed`, comme aujourd'hui ; le cœur appelle `take` |
| savoir où en est le passage | `Platform::on_passage(step)` : `Watching`, `Taken`, `Failed(texte)` |
| dire ce qui s'arrêtera | `Asked::stops`, à montrer sous la question |
| savoir si le format se lit | `Mine::readable(capabilities)`, **avant** `near_open` ; non : `near_unreadable(demande)`, et `near.take_format` à la personne. Si le format n'est connu qu'à l'ouverture, le cœur fait les deux lui-même |
| ne pas reprendre la session tout seul | rien : le cœur marque lui-même ses `prepare` automatiques |
| l'ancien apprend le départ | `Platform::on_moved(moved)`, puis `Status::Ended { error: None }` |
| la carte de l'accueil | `News::session` ; `near_ask(Some(id), What::Bring, …)` |
| l'image en direct (lot b) | `SessionParams::live(hote, opened)`, une session à part, arrêtée avec la carte ; `Watch::shows_watchers` dit que l'app montre l'œil |

Le cœur n'ouvre ni son, ni micro, ni manette, ni presse-papiers avant `Taken`. `on_moved` arrive avant que l'image s'arrête : l'app garde la dernière. Une app qui n'implémente pas `on_moved` montre la fin ordinaire.

**Une app n'annonce `session` dans `Hello::can` que si elle sait le recevoir**, et jamais pendant une session.

## Textes

Déjà dans les catalogues, à prendre tels quels : `near.ask_session*`, `ask_bring*`, `ask_live*`, `moves_title`, `moves_text`, `moved_text`, `watches*`, `live_line`, `bring` ; et `continueOn.*` de la session, sauf les phrases qui parlent d'une fenêtre. Le choix « Toute la session » ou « Une fenêtre » (`continueWhat.*`) ne se montre pas.

| Clé | Français | Anglais |
|---|---|---|
| `near.stops_share` | Le partage en cours s'arrêtera. | The current sharing will stop. |
| `near.stops_recording` | L'enregistrement en cours s'arrêtera ; la vidéo est gardée. | The current recording will stop; the video is kept. |
| `near.is_display` | {device} est déjà un écran de cet ordinateur. Retirez-le d'abord. | {device} is already a display of this computer. Remove it first. |
| `near.take_failed` | La session reste ici : {device} n'a pas affiché l'image. | The session stays here: {device} didn't show the picture. |
| `near.take_failed_here` | L'image de {computer} n'est pas arrivée. La session continue sur {from}. | {computer}'s picture didn't arrive. The session continues on {from}. |
| `near.take_format` | Cet appareil ne lit pas l'image en cours. « Reprendre la main » l'ouvrira autrement, avec une courte coupure. | This device can't read the current picture. “Take back control” will open it another way, with a short break. |
| `near.session_gone` | La session s'est terminée avant de passer ici. | The session ended before it could move here. |
| `near.several_screens` | Cette session a plusieurs écrans : elle ne peut pas encore continuer ailleurs. | This session has several displays: it can't continue elsewhere yet. |
| `near.continue_help` | Votre session passe sur un autre appareil. Rien ne se ferme sur l'ordinateur. | Your session moves to another device. Nothing closes on the computer. |
| `near.on` | En session sur {device} | In session on {device} |

## Ce que les essais vérifient

**Avant de changer la fin d'une session, chaque chemin d'aujourd'hui a son essai**, et il passe sans changement après :

| Chemin | Essai aujourd'hui |
|---|---|
| Fin ordinaire : écran, son, partage et relais rendus | **à écrire** |
| Un appareil remplacé qui se déconnecte après coup ne touche à rien | **à écrire** |
| Reprise de main, l'ancien répond ou non | oui |
| L'app disparaît sans prévenir | en partie |
| Fin demandée par Admin, session inactive | oui |
| Accès retiré ou compte bloqué en session | oui |
| Un prêt commence pendant une session | oui |
| Partage ouvert, puis fin de l'hôte | **à écrire** |
| Enregistrement en cours, puis fin de l'hôte | **à écrire** |
| Fin d'une app 0.13.5 face à la nouvelle Station | **à écrire** |

Puis, pour le passage :

- chaque ligne des tableaux plus haut, dans les deux sens ;
- deux appareils du même compte : l'ancien coupé, le nouveau gardé ; l'un des deux retiré ensuite ; un aller et retour dix fois de suite ;
- un spectateur sans son, ni commandes, ni presse-papiers, ni autre écran, ni image à lui, dont les pertes ne changent rien pour l'ancien ;
- un spectateur qui donne signe de vie sans jamais prendre : arrêté à 10 s ; dix ouvertures abandonnées ; deux demandes à la fois ;
- un accès retiré, un prêt et un troisième appareil, chacun **pendant** `take` ;
- `take` deux fois, sa réponse perdue, trop tard, par un autre appareil, ou depuis une page web ;
- l'ancien qui revient avec son dernier jeton, ou qui sort de veille, sur place et par un relais d'essai ;
- un passage entre deux comptes, avec un partage et un enregistrement en cours ;
- la veille du partage qui passe au même moment ;
- Kyber qui ne répond pas, et Admin qui redémarre juste après.

Et en machine virtuelle : image, son et écran continus chez le nouveau, mesurés comme dans l'étude.
