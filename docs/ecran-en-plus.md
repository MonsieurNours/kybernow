# Un appareil comme écran en plus

[English](ecran-en-plus.en.md) · Français

> **Plan de la fonction 6, en cours d'écriture.** Rien n'est encore dans une version publiée. Ce document devient le contrat de la Station, du cœur et des apps à mesure que les étapes arrivent.

Un iPad, un téléphone, une télé ou un autre ordinateur devient un écran de plus de votre ordinateur. Les siens restent allumés. La découverte des appareils et la demande sont communes avec l'envoi d'une session : elles sont décrites ici, [envoyer.md](envoyer.md) les reprend.

## Ce que vit la personne

| Moment | Sur l'ordinateur, ou dans la session | Sur l'appareil |
|---|---|---|
| 1. Demander | « Ajouter un écran » : les appareils où KyberNow Link est ouvert, puis « À gauche » ou « À droite » | l'accueil |
| 2. Accepter, la première fois | « Demande envoyée à iPad », « Annuler » au même endroit | « PC du salon veut utiliser cet écran » : « Toujours accepter », « Accepter une fois », « Refuser » |
| 3. Le bloc s'ouvre | l'écran apparaît du côté choisi | posé à droite, le bloc part du bord gauche de l'appareil : l'image entre par ce bord |
| 4. S'en servir | le pointeur passe d'un écran à l'autre ; une fenêtre se glisse | l'image seule ; le toucher et le stylet agissent sur cet écran |
| 5. Arrêter | « Retirer » | « Écran de droite de PC du salon » et « Arrêter » se montrent au début, puis d'un geste : bouger la souris ; au doigt, glisser depuis le bord haut (chaque toucher va à l'ordinateur) |
| 6. Retour | les fenêtres reviennent, chacune à sa place | le bloc se referme vers le même bord, puis l'accueil |

L'appareil peut aussi commencer : « Utiliser cet appareil comme écran » sur son accueil. Il a les mêmes droits que pour ouvrir une session : si personne d'autre n'est en session, il n'y a rien à accepter ; **si un autre appareil est en session, c'est lui qui accepte**, avec « Accepter » ou « Refuser », et la demande dit qui la fait. Un navigateur ou une app d'avant ne sait pas répondre : la demande est alors refusée, jamais accordée d'office, et l'appareil qui la fait lit « {appareil} est en session et ne peut pas répondre. Réessayez quand la session sera finie. »

**La personne devant l'ordinateur le sait toujours** : l'icône de la Station affiche « iPad est un écran de cet ordinateur », avec « Retirer », tant que l'écran est là.

**Ordinateur verrouillé** : pas de nouvel écran en plus, l'app dit « Déverrouillez l'ordinateur d'abord ». S'il se verrouille pendant ce temps, l'écran reste, il montre l'écran verrouillé du système et ses commandes sont coupées ; elles reviennent au déverrouillage. Sous GNOME, le système ferme toutes les captures en se verrouillant : l'écran en plus se retire, et l'appareil peut le redemander après le déverrouillage.

### L'ouverture, image par image

Le calcul du bloc ne change pas ([mouvement.md](mouvement.md), « Le bloc ») : seul le côté d'où il vient est nouveau. Écran posé à droite ; à gauche, tout est inversé.

| Temps | Image |
|---|---|
| 0 ms | la demande acceptée se referme vers son bouton ; le bloc glisse vers le bord gauche, le trait commence |
| 0 à 360 ms | le trait suit les étapes de la connexion |
| première image | le bloc est à cheval sur le bord ; ses moitiés s'écartent, l'image est déjà nette dans la coupe |
| + 690 ms | l'image remplit l'écran |
| fin | l'inverse : 640 ms, vers le même bord |

Mouvement réduit : fondu de 220 ms, sans déplacement.

## Trouver un appareil, lui demander

**La Station est le point de rendez-vous.** Une app Link ouverte se présente à chacun de ses ordinateurs et attend une demande. Aucun appareil n'ouvre de port ni ne s'annonce sur le réseau, et le même échange passe par le relais, dans le tunnel des apps seulement : ni une page servie par le relais ni le client web n'y ont accès.

### Qui est cet appareil

Un nom et un identifiant annoncés par l'app ne prouvent rien, et un compte peut servir à plusieurs appareils. **Chaque appareil prouve donc sa clé à chaque appel.**

- C'est la clé que l'app a déjà ([droits.md](droits.md), « Avec un compte KyberNow »). Elle sert ici avec tous les comptes, ceux de l'ordinateur compris.
- La Station donne un défi, valable 10 minutes. L'app signe : un contexte propre à cette fonction, l'empreinte de la Station, le défi, un numéro qui augmente, la route et l'empreinte du contenu. Un appel rejoué, ou présenté à une autre Station, est refusé.
- Une attente, une demande, un accord et un jeton appartiennent à la clé **et** au compte. Deux appareils d'un même compte sont deux appareils.
- Le nom montré est celui que la Station connaît. Le code de l'appareil (« KQ7M-4XPA ») s'affiche avec lui **tant qu'aucun accord n'existe entre les deux**, et toujours quand deux noms sont pareils ou que le compte est partagé. Si le compte n'est pas le même, le nom de la personne s'affiche aussi : « iPad (Max, KQ7M-4XPA) ».
- Sans clé prouvée, l'appareil n'apparaît pas et ne demande rien.
- **L'appareil en session** le prouve aussi : `prepare` lui donne `near_session`, qu'il renvoie une fois avec sa clé. Un nom, un identifiant ou le même compte n'y suffisent pas. La première clé prouvée reste celle de la session jusqu'à sa fin, et `near_session` n'est plus donné ensuite. Une session à qui l'on a demandé de finir compte jusqu'à sa vraie fin.

### Qui apparaît

Un ordinateur peut avoir les appareils de plusieurs personnes. Parmi les appareils ajoutés où l'app est ouverte, chacun voit seulement :

1. **les siens** : ceux du même compte, KyberNow ou de l'ordinateur. Un compte de l'ordinateur peut servir à plusieurs personnes : le code de chaque appareil s'affiche avec son nom, et un appareil d'un tel compte n'apparaît qu'une fois un accord donné ;
2. **ceux avec qui un accord existe déjà**.

**Quand on ne sait pas à qui est un appareil, il n'est pas montré**, ni compté. C'est le cas d'un appareil ajouté par un code : il a son propre compte, que rien ne relie à une personne. Il se fait connaître d'un geste, puis l'accord le garde dans la liste :

- sur lui, « Utiliser cet appareil comme écran » ou « Reprendre ici » ;
- devant l'ordinateur, l'icône de la Station, qui montre tous les appareils prêts.

La liste vide le dit : « Ouvrez KyberNow Link sur l'appareil à ajouter, puis touchez « Utiliser cet appareil comme écran » ».

Un appareil venu par une invitation, un invité d'un partage et un ami à qui l'ordinateur est prêté n'apparaissent pas et ne demandent rien. Un appareil en session ne peut pas devenir un écran.

### Les accords

**La Station garde les accords et les vérifie.** Un accord vaut pour une paire d'appareils, dans un sens et pour un usage :

| Usage | Qui l'accorde |
|---|---|
| `screen` : cet appareil devient un écran | l'appareil qui devient un écran ; et l'appareil en session, quand la demande ne vient pas de lui |
| `session` : la session passe à cet appareil | l'appareil en session, et celui qui la reçoit |
| `live` : voir l'image de la session depuis l'accueil | l'appareil en session, à part de `session` |
| `window` : une fenêtre s'ouvre sur cet appareil | l'appareil qui la reçoit |

- « Toujours accepter » l'enregistre, « Accepter une fois » non. Les deux appareils le voient et le retirent dans leurs réglages, et Admin aussi.
- **Sur l'appareil**, l'app garde de son côté à qui elle a dit oui : cet ordinateur (son empreinte) **et** ce demandeur. Cela ne sert qu'à ne pas redemander, et seulement si la Station garde aussi l'accord ; elle n'en tient pas compte.
- Ordinateur réinstallé, app réinstallée, compte changé, appareil retiré : la clé ou l'empreinte n'est plus la même, l'accord est effacé, jamais reporté.
- Une demande à la fois entre deux appareils, 60 s pour répondre. Après un refus : 15 s, puis 1 min, puis 5 min avant de pouvoir redemander. Après une demande annulée ou restée sans réponse : 5 s, puis 15 s, 1 min et 5 min. Un oui remet tout à zéro. « Ne plus demander » arrête les demandes de cet appareil jusqu'à ce qu'on le rouvre dans les réglages.
- **Entre deux comptes différents, refus, attentes et « Ne plus demander » valent pour tous les appareils du compte**, pas seulement pour celui qui a demandé.
- Chaque compte garde au plus 16 appareils présents, 8 demandes en cours et 60 accords ; au-delà, c'est son plus ancien qui part, jamais celui d'un autre. Un « Ne plus demander » n'est jamais effacé pour faire de la place.

### Le jeton

L'accord donne un jeton tiré au hasard, valable 30 s et une seule fois. Il est lié aux deux appareils (leurs clés), à l'ordinateur, à la demande, à l'usage, à la place et, pour un envoi, à la session en cours à ce moment-là. Il ne remplace pas le compte de l'appareil : il faut les deux. La Station relit les droits à l'échange, puis à chaque signe de vie. Pour un compte KyberNow, ce sont **les derniers droits connus**, ceux du dernier jeton que l'appareil a présenté : 2 minutes au plus pour celui qui reçoit, qui en présente un à chaque signe de vie (5 avec un relais ancien). Pour les autres appareils de la demande, ceux de leur dernier appel, sans limite de temps tant que l'écran dure. Un blocage ou un retrait fait sur l'ordinateur, lui, coupe tout de suite. Aucun mot de passe ne circule.

### Tout s'arrête au même endroit

Une seule fonction coupe un appareil : ses demandes, ses jetons, son écran en plus, son image en direct, sa fenêtre et son passage. Elle est appelée quand :

- un appareil est retiré, bloqué, ou perd son droit ;
- un compte est supprimé, ou les comptes KyberNow ne sont plus acceptés ;
- l'accès hors de chez soi est coupé, le relais change, la Station est détachée ;
- un prêt commence, ou l'accord est retiré.

Elle retire l'autorisation du relais, ferme la session chez Kyber et retire l'écran virtuel. Si Kyber ne répond pas, l'écran est retiré quand même et la fermeture est retentée ; le jeton de Kyber n'est plus renouvelé et s'éteint en 2 minutes au plus.

### Les routes

| Route | Qui | Quoi |
|---|---|---|
| `POST /api/device/challenge` | l'app ouverte | un défi à signer, commun avec la connexion directe |
| `POST /api/stream/near` | l'app ouverte | se présente (`device`, `screen`, `can`, `session`) ; la réponse vient dès qu'elle diffère de `tag`, 20 s au plus. `list` : avec les appareils prêts. `leaving` : l'app s'en va |
| `POST /api/stream/near/asks` | celui qui demande | `to`, `what`, `place` (`left`, `right`), `window` ; sans `to`, l'appareil se propose lui-même |
| `POST /api/stream/near/asks/{id}/accept`, `/refuse` | qui doit répondre | sa réponse ; `keep` : toujours, `never` : ne plus demander |
| `POST /api/stream/near/asks/{id}/stop` | celui qui demande, ou celui qui reçoit | annuler, retirer, arrêter |
| `POST /api/stream/near/open`, `/beat` | l'appareil qui reçoit | échanger le jeton contre l'image, signe de vie |
| `GET /api/stream/near/consents`, `DELETE …/{id}` | un des deux appareils | voir ses accords (`use`, `given`, `never`, `other`), en retirer un |
| `GET /api/near/consents`, `DELETE …/{id}` | Admin | voir tous les accords, en retirer un ; `displays` : le réglage ci-dessous, `null` si l'ordinateur ne sait pas |
| `PUT /api/near/settings` | Admin | `{"displays": false}` : « Appareils comme écrans » coupé. Plus rien ne le propose, ni dans les apps ni dans l'icône ; ce qui était ouvert se ferme ; les accords restent. Allumé d'office |

La réponse de `near` :

| Champ | Sens |
|---|---|
| `tag` | à renvoyer à l'appel suivant |
| `ask` | la demande reçue : `id`, `what`, `place`, `from` (`id`, `name`, et `code` et `person` quand le nom ne suffit pas ; `null` : la personne devant l'ordinateur), `adds` (un autre appareil veut devenir un écran pendant ma session), `known` (la Station garde déjà cet accord), `expires_in` |
| `asked` | ses propres demandes : `state` (`waiting`, `accepted`, `open`, `ended`), `end`, et `ticket` pour l'appareil qui reçoit |
| `receiving` | les demandes dont il reçoit l'image |
| `watched` | pour l'appareil en session : qui regarde en direct, ou se prépare à prendre la suite |
| `leaving` | les demandes reçues qui vont finir : une session commence, l'appareil l'annonce et se referme |
| `extra` | l'écran en plus en place : `display` (son numéro chez Kyber), `place` |
| `devices` | avec `list` : `id`, `name`, `code`, `kind`, `can`, `busy` |

- `what` : `screen` (devenir un écran), `session` (recevoir la session), `bring` (rendre la session à celui qui demande), `live` (la regarder depuis l'accueil), `window` (une fenêtre).
- `end` : `refused`, `expired`, `cancelled`, `gone`, `left`, `failed`, `stopped`, `session` (une session a commencé).
- Signe de vie (`/beat`) : `token`, `expires`, `end` ; `wait` : suspendu, à redemander.
- Refus : `{"error", "code"}`, avec `not_there`, `unable`, `busy`, `too_soon`, `never`, `cannot_answer`, `unknown`, `no_session`, `lent`, `locked` (l'ordinateur est verrouillé), `at_a_distance` ; et ceux de la clé, `challenge` et `bad_proof` ([droits.md](droits.md)).
- Un mot inconnu, dans un sens ou dans l'autre, est laissé de côté.

La personne devant l'ordinateur a les mêmes gestes dans l'icône de la Station. Qui tient le clavier de loin ne s'en sert pas à sa place : pendant une session, demander par l'icône suit la règle « devant l'ordinateur » des autres réglages ([droits.md](droits.md)) ; « Retirer » reste toujours possible. Les routes : `POST /api/local/near`, `POST /api/local/near/asks`, `DELETE /api/local/near/asks/{id}`. `GET /api/stream/info` annonce `near` (`{"can": ["screen"], "during": ["screen"]}`) : ce que cette Station sait faire, et ce qui marche aussi pendant une session ouverte sur elle (`during`, sans `screen` sous Windows et Linux). « Ajouter un écran » ne se montre dans une session que si `during` le dit. Absent ou `null`, l'app ne montre rien.

## L'image et les commandes

- L'appareil reçoit un écran virtuel à sa taille et à sa fréquence, et lui seul : le jeton de Kyber porte cet écran et un nom propre à cette demande (`kn-near-…`), sans presse-papiers ni manettes.
- **Le toucher, le stylet et la souris ne sortent pas de cet écran.** Le rôle d'un invité ne suffit pas : il borne les positions, pas les déplacements relatifs, ni un clic fait là où le pointeur se trouve. Un correctif de `kynput` les refuse : un bouton ne passe que si la dernière position vient de cet appareil, sur son écran. Les positions sont vérifiées.
- **Le clavier ne passe que si la fenêtre active est sur cet écran.** `kynput` relit la fenêtre active vingt fois par seconde, et relâche ce qui était tenu si elle change ; les raccourcis du système ne passent pas. Un système où l'on ne peut pas savoir où est la fenêtre active, comme Linux sous Wayland : clavier coupé.
- **Ordinateur verrouillé** : aucune commande de l'écran en plus ne passe. Sous Windows, `kynput` lit l'état de la session et le bureau actif ; une demande d'administrateur compte comme un verrouillage, même quand Windows la laisse sur le bureau ordinaire. L'état est relu avant chaque appui (touche, texte, bouton, molette, contact du stylet), répétitions comprises : 0,1 à 0,2 ms en médiane dans une machine virtuelle. Sous Linux, `kynput` le demande à logind une fois par seconde, et ferme tout s'il n'a pas de réponse. GNOME et KDE le disent ; **Sway et Hyprland ne le disent pas toujours** : là, les gestes vont à l'écran de verrouillage, jamais à une fenêtre.
- Latence et netteté : une image à lui, à la définition de l'appareil, sans passer par celle d'une autre session.
- Le son reste où il est : Kyber le refuse à un écran en plus, quoi que demande l'app.
- Un seul écran en plus à la fois pour commencer, quatre écrans virtuels en tout avec ceux de la session.

## Ce que permet chaque système

| Station | L'écran | Fenêtres à la fin |
|---|---|---|
| Mac | oui : `CGVirtualDisplay`, les écrans du Mac gardés | remises à leur place, par l'accessibilité que la Station a déjà |
| Windows | oui, **hors d'une session** : SudoVDA. C'est alors son premier écran, et les deux défauts connus des écrans suivants ne le touchent pas | remises à leur place |
| Linux, GNOME et KDE | oui, **hors d'une session** : l'agent des écrans garde les autres, qui glissent ensemble quand il est à gauche | elles reviennent sur les écrans restants ; **le bureau choisit la place**, un programme n'a pas ce droit sous Wayland |
| Linux, Sway et Hyprland | oui, **hors d'une session** | par bureau, choisies par le compositeur |

**Sous Windows et Linux, l'écran en plus sert devant l'ordinateur.** Pendant une session, « Ajouter un écran » ne se montre que face à une Station Mac. Une session qui commence prend les écrans : l'écran en plus prévient, puis se retire, et les fenêtres reviennent.

Essayé sous GNOME (29/12/2026, machine virtuelle, sans image envoyée à un appareil) : l'écran se pose à droite puis à gauche, celui de l'ordinateur reste allumé, et sa place revient au retrait. GNOME ferme la capture des autres écrans à chaque changement : l'agent la reprend, et elle donne des images pendant l'écran en plus. Pendant ces essais (plusieurs ajouts et retraits par minute), GNOME Shell 46 est tombé une fois, dans son propre affichage : à surveiller. À vérifier avant de l'annoncer : la même chose sous KDE, et un écran SudoVDA à côté de vrais écrans. Un système qui n'y arrive pas n'annonce pas la fonction.

Essayé ensuite de bout en bout (01/01/2027, même machine virtuelle, client d'essai sur le réseau local, encodage par le processeur) : écran en place en 90 à 270 ms, première image 0,3 à 0,6 s après la demande, environ 55 images par seconde quand le contenu bouge, aucune perdue. Un clic et un déplacement tombent à leur place, à gauche comme à droite, bords compris. Une session qui s'ouvre, une app coupée net, Admin coupé ou arrêté : l'écran se retire et la disposition d'avant revient (23 s au plus pour une app coupée). À l'arrivée d'un écran, GNOME peut reprendre la disposition d'une ancienne session, écrans de l'ordinateur éteints : l'agent retient celle d'avant et la remet, rotation comprise. KWin 5.27, essayé sans bureau, dit bien à logind qu'il se verrouille.

Sous Windows 11 (01/01/2027, machine virtuelle ARM, Kyber seul, lancé comme par la Station) : SudoVDA n'existe qu'en x64, l'appareil a donc été tenu dans l'écran de la machine. Clics, molette, texte, touches et stylet arrivent à leur place ; rien au-delà du bord, ni avant d'avoir pointé ; touche Windows et Alt + Tab sans effet. Demande d'administrateur, avec puis sans bureau sécurisé, et ordinateur verrouillé : rien ne passe ; après la demande, tout revient. Une session d'hôte ordinaire garde toutes ses commandes. À vérifier sur un PC x64 : l'écran SudoVDA lui-même, le retour des fenêtres, et le clavier quand la fenêtre active est sur un autre écran.

### Aucune fenêtre ne bouge

Quand un écran arrive ou part, le système recale parfois des fenêtres qui n'étaient pas dessus : une fenêtre qui dépassait est ramenée, une autre change de quelques points. Un essai sur un vrai Mac l'a montré. **Ajouter ou retirer un écran ne doit déplacer aucune fenêtre** ; la Station s'en charge sur Mac et sous Windows, de la même façon :

1. **juste avant** de créer l'écran, elle relève la place de chaque fenêtre ;
2. **juste après**, elle suit les fenêtres pendant 1,5 s, le temps que le système finisse, puis remet celles qu'il a changées, celles qu'il aurait posées sur le nouvel écran comprises ;
3. **au retrait**, les fenêtres de l'écran en plus reviennent d'abord, chacune à sa dernière place ; puis même relevé et même remise pour les autres.

**Ce que la personne a bougé reste où elle l'a mis** : une fenêtre qui change pendant qu'un bouton de la souris ou une touche de raccourci est enfoncé n'est pas remise. Dans le doute, la Station ne touche à rien.

**Ce qui reste impossible :**

| Cas | Ce qui se passe |
|---|---|
| Fenêtre en plein écran | laissée au système : elle a son propre espace |
| Fenêtre d'un autre espace ou d'un autre bureau virtuel | la Station ne la voit pas ou ne peut pas la déplacer ; le système décide |
| App qui refuse d'être déplacée, ou qui impose sa taille | un seul essai, puis elle reste où elle est |
| Fenêtre qui dépassait de l'écran | remise si le système l'accepte ; sinon elle reste ramenée dans l'écran |
| Windows : app lancée en administrateur | déplacée seulement si la Station en a le droit |
| Windows : fenêtre agrandie ou ancrée | rendue à cet état sur le même écran, pas au point près |
| La Station s'arrête d'un coup | l'écran disparaît avec elle et le système range seul |
| Linux, sous Wayland | aucun programme ne place les fenêtres des autres : le bureau décide |

## Avec le reste

| Avec | Ce qui se passe |
|---|---|
| Session de l'appareil qui l'a demandé | Station Mac : elle continue ; en plein écran, pousser le pointeur contre le bord le fait passer |
| Une session commence sur un autre appareil | l'écran en plus se retire d'abord : celui qui arrive ne l'a pas accepté. « Un autre appareil » se juge à la clé, pas au compte. Une session ouverte sous le même compte, sans clé prouvée : l'écran virtuel reste en place, **suspendu** (ni image, ni commandes, Kyber et le relais le refusent), et l'app de la session a 5 s pour prouver sa clé. La clé d'un des appareils de la demande le rend, et l'app reprend seule ; une autre, ou le silence, le retire. L'appareil l'annonce, « Une session commence : cet écran se retire. », puis se referme ; sans réponse en 1,5 s, la Station le retire quand même |
| Fin de cette session | l'écran en plus s'arrête avec elle s'il a été demandé depuis elle |
| Session à plusieurs écrans | possible tant qu'il reste un écran virtuel libre |
| Partage | les invités gardent l'écran partagé, jamais l'écran en plus |
| Prêt | l'écran en plus se retire avant ; aucun pendant le prêt |
| Enregistrement | l'écran principal seul, comme aujourd'hui |
| HDR | non pour commencer |
| PyroWave | non pour commencer : l'image suit les règles d'un prêt |
| Hors de chez soi | par le relais, avec le même échange ; jamais par la connexion directe, même si une session s'en sert à côté |
| App ou Station 0.13.5 | la fonction ne se montre pas |

## Écrans qui manquent aux maquettes

1. Aucun appareil prêt : « Ouvrez KyberNow Link sur l'appareil à ajouter ».
2. L'appareil a refusé, n'a pas répondu, ou n'est plus là.
3. L'ouverture par un bord, à gauche et à droite.
4. La liaison perdue sur l'écran en plus : l'image figée se sépare, puis revient ou se retire.
5. « Ajouter un écran » dans l'icône de la Station, pour qui est devant l'ordinateur.
6. « Appareils acceptés » dans les réglages de l'app.
7. La demande reçue pendant une session : qui veut ajouter un écran.
8. L'avis dans l'icône de la Station, avec « Retirer » ; l'ordinateur verrouillé.

## Étapes

1. Ce plan.
2. Découverte et demande : clé prouvée, accords, coupure, Station et cœur, essais.
3. Écran en plus : le correctif de `kynput`, Mac vers iPad, puis Windows et Linux.
4. [Envoyer](envoyer.md) toute la session, dans les deux sens.
5. Envoyer une seule fenêtre.

## Ce que les essais vérifient

- Chaque route, par chaque rôle (de confiance, ajouté, comme avant, invitation, invité, emprunteur, accès retiré) et par chaque voie (réseau, tunnel des apps, page servie par le relais, client web).
- La clé : absente, celle d'un autre, appel rejoué, défi échu, autre Station ; deux appareils au même nom, au même identifiant ou au même compte.
- L'accord : autre sens, autre usage, retiré par chacun, effacé après une réinstallation de l'app ou de l'ordinateur.
- Le jeton : autre appareil du même compte, autre demande, autre usage, rejoué, échu, droit retiré entre l'accord et l'échange.
- La coupure, un essai par cas : appareil retiré, bloqué, droit perdu ; compte supprimé ; comptes KyberNow coupés ; accès hors de chez soi coupé, relais changé, Station détachée ; prêt qui commence ; accord retiré. Chacun pendant une demande, un jeton pas encore servi, un écran en plus, un direct, une fenêtre et un passage, avec Kyber muet aussi.
- L'icône pendant une session tenue de loin ; la session d'un navigateur ou d'une app d'avant ; un compte partagé.
- La liste : un appareil d'une autre personne, ou dont on ne sait rien, n'y est pas.
- L'ordinateur verrouillé avant, et pendant.
- Les fenêtres, en simulation et sur des fenêtres d'essai : recalée, agrandie de quelques points, dépassant de l'écran, posée sur le nouvel écran, fermée, déplacée par la personne au même moment.
- L'écran demandé pendant la session d'un autre ; un clic, un déplacement et une touche qui voudraient sortir de l'écran en plus.
