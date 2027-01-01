# L'écran suit la fenêtre

« Définition › Comme la fenêtre » : la fenêtre de KyberNow Link change de taille, l'écran de l'ordinateur prend cette taille. La session et la connexion restent ouvertes. Ordinateurs seulement (Mac, Windows, Linux).

Un ordinateur change de taille **en direct**, ou seulement **sur demande** quand il faut refaire son écran (Windows, KDE). La session s'ouvre en fenêtre, à la place de l'accueil, et l'ordinateur prend cette taille. Avec une autre définition, elle s'ouvre comme avant.

La règle est dans le cœur (`apps/core/src/follow.rs`), la même pour toutes les apps.

## Ce que voit la personne

| Situation | Ce qui se passe |
|---|---|
| La fenêtre bouge encore | l'image s'étire, rien ne change sur l'ordinateur |
| Le geste est fini, en direct | la dernière image reste, puis l'image nette arrive à la nouvelle taille |
| Le geste est fini, sur demande | l'image s'ajuste à la fenêtre ; un avis discret propose « Adapter l'écran » : « Sur cet ordinateur, changer de taille prend quelques secondes. » La commande reste dans le panneau Image |
| Un jeu est ouvert | « Adapter l'écran à cette fenêtre ? » pendant 10 s ; sans réponse, rien ne change et la commande reste dans le panneau Image ; « Garder » vaut pour cette taille, l'accord pour ce changement seulement |
| Écran à refaire pendant un enregistrement ou un partage | la même question, avec la raison |
| Plein écran | l'ordinateur garde sa taille ; au retour, la fenêtre redonne la sienne |
| L'ordinateur refuse | la taille d'avant revient, et l'app le dit |
| Deux refus de suite | l'écran ne suit plus pendant cette session |

Un invité, un ami à qui l'ordinateur est prêté ou une session à plusieurs écrans ne changent jamais la taille.

## La règle

- **Fin du geste** : 80 ms après que l'app l'a dite. Si le système ne la dit pas, la fenêtre doit être restée tranquille 400 ms.
- **Jamais refait seul** : un écran qu'il faut refaire ne change que si la personne choisit « Adapter l'écran ». La demande vaut pour cette taille.
- **Taille déjà connue de l'écran** : si l'une tombe à moins de 1 % de la fenêtre, elle se prend en direct, sans rien demander.
- **Pas d'aller-retour** : 0,8 s entre deux changements. Une taille refusée n'est pas redemandée.
- **Arrondi** : vers le bas, à un nombre pair de points entiers. L'image ne dépasse jamais la fenêtre. Un écart d'arrondi seul ne change rien : une session ouverte à la taille de la fenêtre ne relance pas l'image, même si l'app arrondit autrement ou si l'ordinateur a ramené la définition.
- **Bornes** : de 640 × 480 à la plus grande taille annoncée au début, sans dépasser 7680 × 4320, ni 4096 pixels de côté en H.264.
- **Échelle** : celle de l'appareil au début de la session. Elle ne change pas avec la taille, sinon le texte sauterait du simple au double.
- **Jeu** : l'app demande à la Station avant d'arrêter l'image. Si la Station ne sait pas (certains bureaux Linux), le profil Jeu ou un titre lancé depuis l'accueil comptent pour un jeu.
- **Une autre définition choisie en session** : la dernière demande gagne. Pendant un changement, elle attend sa fin ; l'app reçoit toujours `Adapted` ou `AdaptFailed`.
- **Écran plus grand branché en cours de session** : l'app annonce le plus grand écran branché. Au-delà de la place réservée au début, un Mac doit refaire son écran : l'app le propose.
- **Reprise** : après une coupure, la session redemande la dernière taille obtenue.
- **Enregistrement** : en direct, il continue dans un nouveau fichier. Si l'écran doit être refait, l'app demande d'abord : il s'arrête après 3 s sans image.
- **Invités du partage** : en direct, ils suivent. Si l'écran doit être refait, l'app demande d'abord.

## Ce que sait faire chaque Station

| Station | En direct | Comment |
|---|---|---|
| Mac | oui | `CGVirtualDisplay` change de mode ; la plus grande taille se réserve à la création |
| Linux, GNOME | oui | la capture redemande l'image à la nouvelle taille, Mutter suit |
| Linux, Sway et Hyprland | oui | le compositeur change le mode |
| Linux, KDE Plasma | non | KWin fixe la taille d'un écran virtuel à sa création |
| Windows | ses tailles connues | SudoVDA fixe ses modes à la création : 800 × 600, 1280 × 720, 1366 × 768, 1920 × 1080, 2560 × 1440, 3840 × 2160, et la taille demandée à 50, 75, 100, 125 et 150 %. Un simple changement de mode de Windows les prend, comme pour « Remettre ». Aucune commande n'en ajoute |

Quand la Station ne peut pas, ou ne connaît pas la demande (0.13.5 et avant), « Adapter l'écran » le refait par `prepare`, comme lorsque la fenêtre passe sur un autre écran. Cela prend quelques secondes ; les écrans de l'ordinateur peuvent se rallumer un instant.

### Mesuré

De la souris lâchée à la première image, dans une VM Ubuntu 24.04 (GNOME 46), encodage par le processeur, le 29/12/2026 :

| Cas | Durée |
|---|---|
| En direct | 0,33 à 1,07 s ; une fois 2,7 s, pendant l'ouverture de deux apps |
| Écran refait (Station 0.13.5) | 1,2 et 1,3 s |

GNOME défait deux fois sa disposition quand un écran virtuel change de taille : l'échelle se perd et l'écran de l'ordinateur se rallume, moins d'une demi-seconde. L'agent des écrans la remet aussitôt, pendant 4 s. La veille d'Admin attend le même temps avant de croire qu'un jeu a changé la définition.

Mac, Windows, Sway, Hyprland et KDE : pas encore mesurés.

Pour rejouer : `apps/core/examples/fenetre.rs`, une session sans fenêtre face à une vraie Station.

## Le protocole

- `POST /api/stream/prepare` accepte `follow` : `{"max_width", "max_height", "scale"}`. La réponse gagne `resize`, et `sizes`, les tailles `[largeur, hauteur]` que l'écran prend sans être refait.

| `resize` | Sens |
|---|---|
| `live` | n'importe quelle taille, en direct |
| `on_request` | l'écran est à refaire, sauf pour `sizes` ; valeur supposée si la Station ne dit rien |
| `none` | rien : pas d'écran virtuel, plusieurs écrans, ordinateur prêté |

- `POST /api/stream/resize` : `{"device_id", "width", "height", "refresh", "game"}`, pour l'appareil en session seulement (`409` sinon), une demi-seconde au moins après le changement précédent (`429` sinon). `game` : la personne a accepté pendant un jeu.
- Réponse : `state`, et `applied`, le mode de l'écran ensuite.

| `state` | Sens |
|---|---|
| `changed` | fait |
| `game` | un jeu est ouvert, rien n'a changé |
| `rebuild` | cet écran ne change pas en direct : `prepare` |
| `failed` | refusé, revenu au mode d'avant |

Un état inconnu vaut `failed`. Une app qui n'envoie pas `follow` ne voit aucune différence.

## Pour une app

1. Ouvrir la session avec `custom_resolution` (un seul écran) et la taille de la zone d'image, en pixels, pour `mode`.
2. Juste après le démarrage : `Session::follow` avec la taille de l'écran de l'appareil et ses pixels par point (1 ou 2).
3. À chaque changement : `window_size`. `window_dragging` si le système dit le début et la fin du geste. `window_full_screen` à l'entrée et à la sortie.
4. `Platform::on_follow` : `Offer` propose « Adapter l'écran » (avis discret et panneau Image), `Question` demande, `Cleared` retire les deux, `Failed` montre l'avis. Réponse par `follow_answer`. Refermer l'avis d'une proposition n'est pas une réponse. `FollowNotice::text` donne le texte.
5. « Comme la fenêtre » choisi pendant la session : `follow`, puis `set_mode` à la taille de la fenêtre. La personne vient de le demander, l'écran se refait tout de suite.
6. Garder la dernière image jusqu'à la suivante, sans écran de connexion.

Textes : `follow.*` du cœur ; `taille.*` et `windowSize.*` des catalogues d'écrans.
