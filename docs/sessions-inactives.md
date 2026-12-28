# Sessions inactives

[English](sessions-inactives.en.md) · Français

Une session oubliée ne garde pas l'ordinateur occupé : après 15, 30 ou 60 minutes sans rien faire, elle se ferme d'elle-même. Deux minutes avant, l'app demande « Vous êtes toujours là ? ». Au départ, le réglage est sur **Jamais**.

## Ce que l'on voit

- **Le réglage** « Sessions inactives » (Jamais, 15, 30, 60 min), dans Admin (Système) et pour un appareil de confiance ([droits.md](droits.md), `PUT /api/computer/idle`). Il vaut tout de suite, session en cours comprise.
- **L'avis**, au centre de l'image, deux minutes avant la fin : « Vous êtes toujours là ? », le temps qui reste, « Rester ». **N'importe quelle vraie action le lève**, sur la session comme dans sa barre : « Rester » est là pour qui cherche quoi faire.
- **La fin** dit pourquoi : « Session fermée après 30 minutes sans activité. », avec « Revenir ». Jamais le texte d'une panne, ni celui d'un hôte qui coupe.

| Qui ne fait rien | Ce qui se passe |
|---|---|
| L'appareil en session | sa session se ferme ; les fenêtres de l'ordinateur restent ouvertes, et il peut se mettre en veille |
| Un invité, ou quelqu'un qui regarde | il part seul ; le partage et la session de l'hôte continuent |
| L'appareil en session, avec des invités | ses invités partent d'abord, chacun de son côté ; son avis vient ensuite |
| L'ami à qui l'ordinateur est prêté | l'ordinateur est rendu ; pas de « Revenir », il le redemande |

**Un enregistrement en cours repousse la fin** de la session de l'hôte : l'avis le dit, sans décompte. Une fois la vidéo finie, les deux minutes commencent. Un invité, lui, part quand même : la vidéo continue sans lui.

**Un film qui joue n'est pas une activité** : on ne coupe pas pour autant la personne qui regarde, elle voit l'avis et bouge la souris.

## Ce qui compte

Une vraie action, même brève, compte toujours : une touche, un clic, un toucher, le stylet, du texte, la molette, la souris, un bouton, un stick ou une gâchette de manette. Peu importe que l'ordinateur la reçoive : un invité sans droit de jouer est là aussi.

Ne comptent pas :

- une touche tenue qui se répète (l'appui et le relâchement, si) ;
- une souris posée qui tremble : le pointeur doit s'éloigner de 6 points ;
- un pointeur qui dérive : tout droit, sans changer de cap, pendant 5 secondes, le mouvement est retiré du compte. Au premier changement de cap, il compte de nouveau ;
- une manette posée : un stick ou une gâchette doit bouger d'un quart de sa course en moins d'une seconde.

Dans le doute, c'est une action : mieux vaut une session qui dure qu'une personne coupée.

L'app ne dit à la Station qu'**une durée** : depuis quand rien n'a bougé. Ni quoi, ni où, ni quelle touche ; rien n'en est écrit au journal, d'un côté comme de l'autre. Sur le chemin des entrées, cela coûte une lecture de l'horloge et quelques comparaisons, environ un dixième de microseconde par mouvement de souris. Aucun paquet de plus : la durée part avec le signe de vie, toutes les 5 secondes.

## Personne n'est coupé par surprise

La Station décide, et seulement à un signe de vie qui vient de lui dire que la personne n'a toujours rien fait.

- **Le décompte n'avance que si l'app dit que l'avis est à l'écran.** Une app qui ne le montre pas garde sa session, prévenue ou non.
- **Une app d'avant** (0.13.5 et plus ancienne) ne dit rien de l'activité : sa session n'est jamais fermée. Ses invités de la même version non plus, et l'hôte attend alors leur départ.
- **Coupure, veille, Station qui redémarre** : au-delà de 20 secondes sans nouvelles, l'avis revient avec ses deux minutes entières. Un retour de la connexion n'est pas une action. Pendant qu'une image se reconnecte, l'avis ne se verrait pas : le décompte attend.
- **L'heure de l'ordinateur ou de l'appareil** ne sert pas : des durées seulement, sur des horloges qui ne reculent pas.
- **Chargement long** : rien ne compte avant la première image. Ensuite, attendre un jeu sans rien toucher est une absence comme une autre, avec le même avis.
- **Réglage raccourci en pleine session** : deux minutes d'avis, même si la nouvelle durée est déjà passée. Rallongé ou « Jamais » : l'avis s'en va.
- **Un autre appareil prend la main** pendant l'avis : c'est cette fin-là qui est dite.
- **« Rester éveillé pendant une session »** ne change rien à ce compte : l'ordinateur reste éveillé tant que la session dure, avis compris.

Chacun ne répond que pour soi : un appareil ne peut ni garder le prêt d'un autre, ni fermer sa session.

## Échange avec Admin

Dans les trois signes de vie (`POST /api/stream/heartbeat`, `/api/share/beat`, `/api/lend/beat`), un champ `idle` de plus :

| Sens | `idle` | |
|---|---|---|
| App → Station | `{"ms": 1680000, "shown": 7}` | depuis la dernière action ; `shown` : l'avis à l'écran, ou absent. Sans ce champ, ou illisible : jamais fermée |
| Station → app | absent ou `null` | rien à montrer ; un avis affiché s'enlève |
| | `{"id": 7, "minutes": 30, "ends_in": 115}` | l'avis, et les secondes qui restent |
| | `{"id": 8, "minutes": 30, "held": true}` | l'avis sans décompte : une vidéo s'enregistre |
| | `{"minutes": 30, "ended": true}` | fermée ; avec `"end": true` (hôte) ou `"end": "idle"` (invité, emprunteur) |

La fin est redite tant que l'app la demande : une réponse perdue ne laisse pas sans raison. Un champ ou une valeur inconnus sont ignorés des deux côtés, et une réponse que l'app ne lit pas ne ferme rien. `"end": "idle"` ne part jamais vers une app d'avant.

Le fil d'Admin le dit : « Session de {appareil} fermée après 30 min sans activité », « {prénom} a quitté le partage après… », « Ordinateur rendu : {prénom} n'y faisait plus rien ».

## Où c'est écrit

- **Station** (Windows, Mac, Linux) : `server/admin/src/idle.rs` décide ; `api.rs`, `share_api.rs` et `lend_api.rs` l'appellent à chaque signe de vie. Rien dans Kyber, aucun correctif.
- **Cœur** : `src/input/presence.rs` (ce qui compte), `src/idle.rs` (échange et textes), `src/session.rs`. Une app rend `true` à `Platform::warns_idle`, montre `on_idle`, dit `on_idle_end`, et appelle `Session::stay` pour « Rester » et pour ce que la chaîne d'entrées ne voit pas : sa barre et ses menus, et tout ce que fait quelqu'un qui regarde sans jouer.
- **Ponts** : Apple `on_idle`, `on_idle_end`, `kn_session_stay` (Swift `onIdle`, `onIdleEnd`, `stay()`) ; Android `warns_idle`, `onIdle`, `onIdleEnd`, `Native.sessionStay`.
- **Client web** : `presence.ts` (mêmes règles), `idle.svelte.ts`, `IdleNotice.svelte`. La durée est tenue par le Worker du signe de vie, qu'un onglet masqué ne ralentit pas.

**Où en sont les apps** : le client web montre l'avis. Les autres ont tout ce qu'il faut et le montreront avec leur nouvel écran de session ; d'ici là, elles ne disent rien et leur session n'est jamais fermée.

Essais : horloges simulées dans `idle.rs` (Station), `idle_tests.rs` (par les vraies routes), `presence.rs` et `session.rs` (cœur), `presence.test.ts` et `idle.test.ts` (client web). À faire sur de vrais appareils : [ROADMAP.md](../ROADMAP.md).
