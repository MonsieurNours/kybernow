# Envoyer une session ou une fenêtre à un autre appareil

[English](envoyer.en.md) · Français

> **Plan de la fonction 7, en cours d'écriture.** Rien n'est encore dans une version publiée. La découverte, la clé des appareils, la demande, les accords, le jeton et la coupure sont ceux de l'[écran en plus](ecran-en-plus.md#trouver-un-appareil-lui-demander).

« Continuer sur… » passe votre session, ou une seule fenêtre, sur un autre appareil. « Reprendre ici » fait l'inverse. Rien ne se ferme et rien ne se met en pause sur l'ordinateur.

## Toute la session

### Continuer sur…

| Moment | L'appareil que l'on quitte | L'appareil où l'on va |
|---|---|---|
| 1 | « Continuer sur… », puis iPad | l'accueil |
| 2, la première fois | « Demande envoyée à iPad » ; la session continue | « Continuer la session ici ? » |
| 3 | toujours l'image et le son ; « iPad prend la suite », « Annuler » | le bloc s'allume, l'image se prépare |
| 4. La première image est affichée là-bas | l'image se referme dans le bloc, le son s'éteint en 20 ms | l'image s'ouvre, le son arrive |
| 5 | « La session continue sur iPad », « Reprendre ici » | la définition passe à celle de l'iPad, sans écran de connexion |

### Reprendre ici

1. On ouvre Link sur l'iPad pendant que la session tourne sur le Mac.
2. La carte de l'ordinateur montre l'image en direct, avec « Reprendre ici ».
3. Un toucher : l'image déjà là s'ouvre en plein écran, le Mac referme la sienne.

**L'image en direct ne se montre qu'avec l'accord de l'appareil en session**, donné pour cet appareil-là et pour cet usage, à part de « Continuer ici ». Sans lui, la carte garde la dernière image et « Reprendre la main », comme aujourd'hui.

- **Un accord ancien ne suffit pas à savoir** : chaque fois que quelqu'un regarde, un œil et son nom sont dans la barre de la session et dans l'icône de la Station, avec « Arrêter ».
- Image seule : ni son, ni commandes. Elle s'arrête dès que la carte n'est plus à l'écran. Rien pendant un prêt.
- **Elle ne coûte rien à la session** : même encodage, et l'image en direct saute des images plutôt que de retarder la session. Débit, images par seconde et latence de la session sont mesurés avec et sans, à l'étape 4 ; s'ils changent, la carte garde la dernière image.

### Le passage

La reprise de main d'aujourd'hui attend que l'ancien appareil soit parti (7 s au plus). Ici, les deux se recouvrent, **10 secondes au plus** :

1. Le nouvel appareil échange son jeton. La Station lui ouvre l'image en place, sous un nom propre à ce passage (`kn-near-…`), en simple spectateur : ni son, ni commandes, ni autre écran.
2. Il reçoit la même image que l'ancien, sans second encodage. L'ancien appareil montre « iPad prend la suite » et « Annuler ».
3. Sa première image affichée, il le dit. Sans cette annonce en 10 s, la Station le coupe et l'ancien garde la session.
4. **La Station passe la session d'un seul geste**, sous un seul verrou : la session en cours est bien celle que le jeton désigne, son appareil est bien celui qui l'a donnée, aucun prêt ni autre passage n'a commencé. Sinon rien ne change. Le partage et l'enregistrement changent d'hôte dans ce même geste.
5. Le nouvel appareil devient l'hôte (voir plus bas), puis Kyber ferme la session de l'ancien. Le nom étant propre au passage, couper l'ancien ne coupe pas le nouveau, même sous le même compte.
6. L'ancien l'apprend tout de suite par l'attente qu'il tient déjà. L'écran prend la taille du nouvel appareil avec les règles de « [L'écran suit la fenêtre](ecran-fenetre.md) » : en direct sur Mac, GNOME, Sway et Hyprland. Sous Windows et KDE, l'image s'ajuste et l'app propose « Adapter l'écran ».

**De spectateur à hôte.** Kyber connaît un compte, pas un appareil, et une session ouverte en spectateur n'y devient jamais celle de l'hôte. La voie étudiée d'abord ne change pas Kyber : au passage, Admin donne un jeton d'hôte à un nom propre à ce passage, et l'app ouvre une **seconde connexion** pendant que la première garde l'image ; la première se ferme quand la seconde a la sienne. Un correctif de `kycontroller` ne vient que si cela ne marche pas. Ce que l'étude doit dire, en simulation et avant l'étape 4 : l'image ne s'arrête pas, le même encodage sert aux deux, l'ancien se coupe seul, le temps que cela prend sur place et par le relais, et ce que cela demande à chaque app.

**La session appartient ensuite au passage** : Admin garde ensemble l'appareil, sa clé, son compte et ce nom chez Kyber. Retirer ou bloquer l'appareil coupe donc bien cette session.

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
| Mac | ScreenCaptureKit, filtre d'une fenêtre seule | les menus de l'app sont d'autres fenêtres : à étudier, voir plus bas |
| Windows | Windows Graphics Capture d'une fenêtre | pareil ; une fenêtre réduite n'a plus d'image |
| Linux | plus tard | sous Wayland, le système demande à la personne devant l'écran de choisir la fenêtre |

- **La liste des fenêtres et leurs images** : seulement pour l'appareil en session et la personne devant l'ordinateur.
- **Les commandes** vont droit à Kyber : c'est lui qui les tient, par un correctif de `kynput`, pas Admin ni l'app. À chaque événement, il vérifie que la fenêtre suivie (son numéro et son programme, jamais son titre) est bien à cet endroit et au premier plan. Sinon l'événement se perd, et ce qui était tenu est relâché.
- **Le clavier** ne passe que si elle est au premier plan. Les raccourcis du système ne passent jamais.
- **Menus, listes et boîtes de dialogue** sont d'autres fenêtres : voir plus bas. Quand ils ne se voient pas, l'app dit « Une question attend sur l'ordinateur ».
- **Ce que l'on donne** : l'image est limitée à la fenêtre, pas ce que l'app sait faire. Un terminal, un navigateur ou un gestionnaire de fichiers donne accès à bien plus. La demande le dit avant l'envoi, et propose « Image seule ».
- **Fenêtre fermée** : « « Budget » a été fermée. », puis l'accueil. **Réduite** : la dernière image reste, avec « Rouvrir ».
- **Le son** reste sur l'ordinateur.

### Montrer aussi ses menus

La règle reste la même : rien n'entre dans l'image sans avoir été vérifié. Lecture des systèmes, pas encore d'essai :

| Station | Ce que le système propose | Ce que l'on retient |
|---|---|---|
| Mac | `includeChildWindows` : les fenêtres enfants, avec un filtre lié à un écran. La documentation ne dit pas si un menu en est une | un filtre qui n'inclut que des fenêtres nommées une à une : celle que l'on envoie, puis ses menus et ses boîtes de dialogue |
| Windows | `IncludeSecondaryWindows` (Windows 11 24H2) : choisit d'après le style et la position, sans regarder le programme | **écarté** : une bulle d'un autre programme pourrait entrer. Une capture à part pour chaque menu ou boîte de dialogue, posée dans l'image |

**Ce qui est permis** : une fenêtre du même programme, qui appartient à celle que l'on envoie, ou un menu ouvert pendant qu'elle est au premier plan. Elle est ajoutée après cette vérification, jamais avant : elle peut apparaître une à trois images plus tard. Un doute, et elle reste cachée. Ce qui dépasse de la fenêtre agrandit l'image vers le vide, jamais vers l'écran.

**Avant de coder l'étape 5** : l'essayer sur des fenêtres d'essai, avec une notification et la fenêtre d'un autre programme posées dessus. Si l'une d'elles paraît, ne serait-ce qu'une image, les menus restent cachés.

## Droits

- Seul un appareil ajouté à l'ordinateur peut demander et recevoir. Un appareil venu par une invitation, un invité et un emprunteur, non.
- Pendant un prêt, rien ne s'envoie et rien ne se regarde. Un prêt qui commence arrête tout.
- Le jeton est celui de [l'écran en plus](ecran-en-plus.md#le-jeton), lié en plus à la session en cours : si elle change entre-temps, il ne vaut plus rien.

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
2. La demande reçue pendant une session, sans couvrir l'image ; l'œil et le nom de qui regarde ; « iPad prend la suite ».
3. « La session continue sur iPad » côté ancien appareil, avec la fermeture du bloc.
4. Refusé, sans réponse, format illisible.
5. La liste des vraies fenêtres, avec leur image.
6. Fenêtre fermée, réduite, ou image arrêtée faute de garantie.

## Ce que les essais vérifient

- Un passage qui n'annonce jamais sa première image ; annulé par l'ancien ; un troisième appareil ou un prêt qui arrive au même moment ; deux appareils du même compte, l'ancien coupé et le nouveau gardé.
- Un spectateur n'a ni son, ni commandes, ni autre écran avant le passage.
- Le direct : sans accord, accord retiré pendant qu'il regarde, carte quittée, prêt qui commence.
- Une fenêtre : clic pendant qu'elle bouge, glisser vers l'extérieur, raccourcis du système, fenêtre recréée, dialogue, écran verrouillé, notification et fenêtre par-dessus, changement d'espace.

## À trancher par l'auteur

1. L'image en direct : seulement avec l'accord de l'appareil en session, et un signe visible chaque fois. Conseil : oui.
2. Une fenêtre envoyée : avec les commandes, ou « Image seule » par défaut pour un terminal, un navigateur et un gestionnaire de fichiers. Conseil : image seule par défaut pour ceux-là, les commandes d'un geste.
