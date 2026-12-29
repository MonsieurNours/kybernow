# Envoyer une session ou une fenêtre à un autre appareil

[English](envoyer.en.md) · Français

> **Plan de la fonction 7, en cours d'écriture.** Rien n'est encore dans une version publiée. La découverte, la demande, l'accord et le jeton sont ceux de l'[écran en plus](ecran-en-plus.md).

« Continuer sur… » passe votre session, ou une seule fenêtre, sur un autre appareil. « Reprendre ici » fait l'inverse. Rien ne se ferme et rien ne se met en pause sur l'ordinateur.

## Toute la session

### Continuer sur…

| Moment | L'appareil que l'on quitte | L'appareil où l'on va |
|---|---|---|
| 1 | « Continuer sur… », puis iPad | l'accueil |
| 2, la première fois | « Demande envoyée à iPad » ; la session continue | « Continuer la session ici ? » |
| 3 | toujours l'image et le son | le bloc s'allume, l'image se prépare |
| 4. La première image est affichée là-bas | l'image se referme dans le bloc, le son s'éteint en 20 ms | l'image s'ouvre, le son arrive |
| 5 | « La session continue sur iPad », « Reprendre ici » | la définition passe à celle de l'iPad, sans écran de connexion |

### Reprendre ici

1. On ouvre Link sur l'iPad pendant que la session tourne sur le Mac.
2. La carte de l'ordinateur montre l'image en direct, avec « Reprendre ici ».
3. Un toucher : l'image déjà là s'ouvre en plein écran, le Mac referme la sienne.

**L'image en direct ne se montre qu'entre deux appareils qui se sont déjà acceptés.** Ailleurs, la carte garde la dernière image et « Reprendre la main », comme aujourd'hui : personne ne voit l'écran d'un autre sans qu'il le sache. La première demande se pose sur l'appareil en session.

### Le relais entre les deux

La reprise de main d'aujourd'hui attend que l'ancien appareil soit parti (7 s au plus). Ici, les deux se recouvrent :

1. Le nouvel appareil échange son jeton : la Station lui donne l'écran en place, tel qu'il est, sans prendre la main.
2. Il se connecte à Kyber et reçoit la même image que l'ancien, sans second encodage.
3. Sa première image affichée, il le dit. La Station lui passe la session d'un seul geste : écran, son, manettes, app ouverte, enregistrement et partage restent.
4. L'ancien l'apprend tout de suite par l'attente qu'il tient déjà, pas au signe de vie suivant.
5. L'écran prend la taille du nouvel appareil avec les règles de « [L'écran suit la fenêtre](ecran-fenetre.md) » : en direct sur Mac, GNOME, Sway et Hyprland. Sous Windows et KDE, l'image s'ajuste et l'app propose « Adapter l'écran ».

Une étape échoue : l'ancien appareil garde la session, comme si rien n'avait été demandé. Le nouvel appareil ne lit pas le format en cours : la reprise de main ordinaire, dernière image gardée des deux côtés.

### L'ancien appareil, image par image

| Temps | Image |
|---|---|
| 0 ms | première image affichée ailleurs ; le son s'éteint |
| 0 à 640 ms | l'image se referme dans le bloc |
| 640 à 1 000 ms | le trait s'éteint ; le bloc garde la dernière image |
| ensuite | « La session continue sur iPad » et « Reprendre ici » |

## Une seule fenêtre

Le même geste, avec « Une fenêtre » et la liste des fenêtres ouvertes. L'ordinateur garde ses écrans et sa session.

**La règle : cette fenêtre, ou rien.** L'image est prise à la fenêtre elle-même, jamais découpée dans l'écran. Une notification, un menu d'une autre app, une fenêtre par-dessus ou un changement d'espace n'y sont donc pas. Si le système ne peut plus le garantir, l'image s'arrête et l'app le dit.

| Station | Comment | Limites |
|---|---|---|
| Mac | ScreenCaptureKit, filtre d'une fenêtre seule | les menus de l'app, qui sont d'autres fenêtres, ne se voient pas |
| Windows | Windows Graphics Capture d'une fenêtre | pareil ; une fenêtre réduite n'a plus d'image |
| Linux | plus tard | sous Wayland, le système demande à la personne devant l'écran de choisir la fenêtre |

- **Les commandes** : une position hors de la fenêtre est ignorée. Avant un clic, la Station vérifie que c'est bien elle à cet endroit et la met devant ; sinon le clic se perd.
- **Le clavier** ne part que si elle est au premier plan.
- **Fenêtre fermée** : « « Budget » a été fermée. », puis l'accueil. **Réduite** : la dernière image reste, avec « Rouvrir ».
- **Le son** reste sur l'ordinateur.

## Droits

- Seul un appareil ajouté à l'ordinateur peut demander et recevoir. Un appareil venu par une invitation, un invité et un emprunteur, non.
- Pendant un prêt, rien ne s'envoie.
- Le jeton est celui de [l'écran en plus](ecran-en-plus.md#trouver-un-appareil-lui-demander) : 30 s, une seule fois, pour les deux appareils et l'ordinateur.

## Avec le reste

| Avec | Toute la session | Une fenêtre |
|---|---|---|
| Enregistrement | il continue, dans un nouveau fichier si la taille change | non enregistrée |
| Partage | les invités restent, l'hôte change d'appareil | non partagée |
| Plusieurs écrans | l'écran principal passe ; les autres se retirent, leurs fenêtres le rejoignent | sans effet |
| Écran en plus | il reste | sans effet |
| Stylet et toucher | selon le nouvel appareil | oui |
| HDR | selon l'écran du nouvel appareil, après le passage | non |
| PyroWave | gardé si le nouvel appareil le lit ; sinon la reprise ordinaire | non |
| Hors de chez soi | par le relais | par le relais |
| App ou Station 0.13.5 | « Reprendre la main », comme aujourd'hui | ne se montre pas |

## Écrans qui manquent aux maquettes

1. La carte de l'accueil avec l'image en direct et « Reprendre ici ».
2. La demande reçue pendant une session, sans couvrir l'image.
3. « La session continue sur iPad » côté ancien appareil, avec la fermeture du bloc.
4. Refusé, sans réponse, format illisible.
5. La liste des vraies fenêtres, avec leur image.
6. Fenêtre fermée, réduite, ou image arrêtée faute de garantie.

## À trancher par l'auteur

1. L'image en direct seulement entre appareils qui se sont acceptés. Conseil : oui.
2. Les menus de l'app envoyée : cachés pour commencer, ou montrés s'ils appartiennent à la même fenêtre. Conseil : cachés, la règle reste simple à tenir.
