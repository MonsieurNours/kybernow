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
| 5. Arrêter | « Retirer » | un geste montre « Écran de droite de PC du salon » et « Arrêter » |
| 6. Retour | les fenêtres reviennent, chacune à sa place | le bloc se referme vers le même bord, puis l'accueil |

L'appareil peut aussi commencer : « Utiliser cet appareil comme écran » sur son accueil. Il n'y a alors rien à accepter.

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

**La Station est le point de rendez-vous.** Une app Link ouverte se présente à chacun de ses ordinateurs et attend une demande. Aucun appareil n'ouvre de port ni ne s'annonce sur le réseau, et le même échange passe par le relais.

- **Qui apparaît** : les appareils déjà ajoutés à cet ordinateur, où l'app est ouverte. Un appareil ajouté par une invitation, un invité d'un partage et un ami à qui l'ordinateur est prêté n'apparaissent pas et ne peuvent rien demander.
- **Accord** : gardé sur l'appareil qui reçoit, pour un ordinateur (son empreinte). « Toujours accepter » s'annule dans les réglages de l'app. Sans réponse en 60 s, la demande expire.
- **Jeton** : l'accord donne un jeton tiré au hasard, valable 30 s et une seule fois, pour cet appareil, cette demande et cet ordinateur. Il ne remplace pas le compte de l'appareil : il faut les deux. Aucun mot de passe ne circule.

| Route | Qui | Quoi |
|---|---|---|
| `POST /api/stream/near` | l'app ouverte | se présente (`device`, `screen`, ce qu'elle sait faire) ; la réponse attend une nouvelle, 20 s au plus |
| `GET /api/stream/near/devices` | celui qui demande | les appareils prêts |
| `POST /api/stream/near/asks` | celui qui demande | `to`, `what` (`screen`, `session`, `window`), `place` (`left`, `right`) |
| `GET`, `DELETE /api/stream/near/asks/{id}` | celui qui demande | où elle en est ; annuler ou retirer |
| `POST /api/stream/near/asks/{id}/accept`, `/refuse` | l'appareil visé | l'accord rend le jeton |
| `POST /api/stream/near/open` | l'appareil visé | échange le jeton contre l'écran |
| `POST /api/stream/near/beat`, `/leave` | l'appareil visé | signe de vie, départ |

La personne devant l'ordinateur a les mêmes gestes dans l'icône de la Station (`/api/local/near…`). `GET /api/stream/info` annonce `near` : ce que cette Station sait faire. Absent, l'app ne montre rien.

## L'image et les commandes

- L'appareil reçoit un écran virtuel à sa taille et à sa fréquence, et lui seul : le jeton de Kyber porte cet écran et un rôle sans presse-papiers, comme pour un prêt ([pret.md](pret.md)). Kyber n'a pas à changer.
- Latence et netteté : une image à lui, à la définition de l'appareil, sans passer par celle d'une autre session.
- Le son reste où il est.
- Le toucher, le stylet, la souris et le clavier de l'appareil agissent sur cet écran.
- Un seul écran en plus à la fois pour commencer, quatre écrans virtuels en tout avec ceux de la session.

## Ce que permet chaque système

| Station | L'écran | Fenêtres à la fin |
|---|---|---|
| Mac | oui : `CGVirtualDisplay`, les écrans du Mac gardés | remises à leur place, par l'accessibilité que la Station a déjà |
| Windows | oui : SudoVDA. Sans session en cours, c'est son premier écran : les deux défauts connus des écrans suivants ne le touchent pas. Pendant une session, il passe par la capture de fenêtres graphiques et le pointeur agrandi, comme en multi-écrans | remises à leur place |
| Linux, GNOME et KDE | oui : l'agent des écrans sait garder les autres | elles reviennent sur les écrans restants ; **le bureau choisit la place**, un programme n'a pas ce droit sous Wayland |
| Linux, Sway et Hyprland | oui | par bureau, choisies par le compositeur |

À vérifier avant de l'annoncer : placer l'écran à gauche sous GNOME et KDE sans déplacer les autres ; créer un écran SudoVDA pendant une session sans refaire les siens. Un système qui n'y arrive pas n'annonce pas la fonction.

## Avec le reste

| Avec | Ce qui se passe |
|---|---|
| Session d'un autre appareil | elle continue ; en plein écran, pousser le pointeur contre le bord le fait passer |
| Fin de cette session | l'écran en plus s'arrête avec elle s'il a été demandé depuis elle |
| Session à plusieurs écrans | possible tant qu'il reste un écran virtuel libre |
| Partage | les invités gardent l'écran partagé, jamais l'écran en plus |
| Prêt | l'écran en plus se retire avant ; aucun pendant le prêt |
| Enregistrement | l'écran principal seul, comme aujourd'hui |
| HDR | si l'écran de l'appareil l'est et que la Station sait le faire |
| PyroWave | non pour commencer : l'image suit les règles d'un prêt |
| Hors de chez soi | par le relais, avec le même échange |
| App ou Station 0.13.5 | la fonction ne se montre pas |

## Écrans qui manquent aux maquettes

1. Aucun appareil prêt : « Ouvrez KyberNow Link sur l'appareil à ajouter ».
2. L'appareil a refusé, n'a pas répondu, ou n'est plus là.
3. L'ouverture par un bord, à gauche et à droite.
4. La liaison perdue sur l'écran en plus : l'image figée se sépare, puis revient ou se retire.
5. « Ajouter un écran » dans l'icône de la Station, pour qui est devant l'ordinateur.
6. « Ordinateurs acceptés » dans les réglages de l'app.

## Étapes

1. Ce plan.
2. Découverte et demande : Station, cœur, essais.
3. Écran en plus : Mac vers iPad, puis Windows et Linux.
4. [Envoyer](envoyer.md) toute la session, dans les deux sens.
5. Envoyer une seule fenêtre.
