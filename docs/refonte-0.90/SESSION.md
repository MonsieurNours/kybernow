# Commandes en session (0.90, Cristal)

Maquette : http://localhost:5220/cristal/#session. Code : `cristal/session.js`, `session.css`, `textes-session.js`. Captures : `cristal/captures/v3-session-*.png` (dernière passe, dont trois films d'animation), `session-*.png` (passe précédente).

## 1. Ce que l'on vient faire

| Fréquence | Geste | Contexte | Conséquence |
|---|---|---|---|
| À chaque session | Partir | partout | Toujours visible, toujours au bout |
| Souvent, pressé | Couper ou allumer le micro, sortir du plein écran, afficher le clavier au toucher | appel, jeu, texte à taper | Un coup, sans panneau |
| Souvent, inquiet | « Pourquoi ça saccade ? » | jeu, hors de chez soi | L'état se lit dans la barre ; un clic donne la cause |
| Parfois | Changer de profil, de format, de débit | arrivée, réseau différent | Un groupe « Image » qui dit déjà « Jeu · HEVC » |
| Parfois | Envoyer Ctrl+Alt+Suppr, changer de souris | travail, connexion Windows | Groupe « Commandes », touches en premier |
| Rare, à plusieurs | Partager, prêter, enregistrer | soirée, dépannage | Un seul groupe, trois onglets |
| Rare | Changer d'écran ou d'ordinateur | travail | Sous le nom de l'ordinateur |

L'ancienne barre donnait à tout le même poids. La nouvelle suit cet ordre.

## 2. L'architecture

**Ordinateur · État ╱ Image · Son · Commandes · Partager · micro · caméra · plein écran · Se déconnecter**

- À gauche de la couture à 45°, l'ordinateur ; à droite, vos commandes. Le trait est lumineux quand la session est en direct, pointillé et ambre avec « Réseau faible », absent quand la liaison est coupée. Le mot accompagne toujours la couleur.
- Chaque groupe porte son nom et son état. On lit les réglages sans rien ouvrir.
- Même ordre, mêmes mots partout. Seule la forme change.
- Rien sur l'image à l'arrivée.

### Image et qualité

Mêmes noms, même ordre et mêmes valeurs que la page « Image » de « Votre ordinateur » : les textes sont lus dans `textes-reglages.js`, et les règles de calcul de `computer.js` sont recopiées dans `session.js` (à garder égales).

| S'applique tout de suite | Relance l'image un instant |
|---|---|
| Débit, Débit adaptatif, Agrandir l'image à la taille de l'écran et sa Netteté | Profil, Format vidéo, Couleurs (Standard, Texte net, HDR), Définition, Images par seconde, Écrans affichés |

- « Texte net (4:4:4) » et « HDR » sont deux choix de « Couleurs », comme sur l'autre page : ils s'excluent.
- « Vous recevez » donne la définition, les images par seconde, le format, les couleurs et le débit. Au toucher, à la télé et en fenêtre étroite, c'est une ligne sous le titre.
- Des choix rapprochés ne font qu'une relance.
- Un choix impossible reste visible, barré, avec sa raison.
- Changer le format, le débit ou les couleurs donne « Personnalisé, à partir de Jeu » et « Revenir à Jeu ». Définition, images par seconde et écrans ne changent pas le profil.
- À la télé, le panneau se tient à droite, sur moins de la moitié de l'image, et défile.
- « Quand une image se perd », « Affichage des images » et « Garder la dernière image » restent dans « Tous les réglages ».

### Mouvement

Tout passe par `Mouv` (`mouvement.js`). Les anciennes animations sont retirées, pas doublées.

| Surface | Naît de | Repart vers |
|---|---|---|
| Barre | la fente du haut | la fente |
| Colonne | la pastille | la pastille |
| Panneau | son bouton | son bouton |
| Tiroir au toucher | la poignée | la poignée |
| Barre de la télé | le bas de l'écran, de gauche à droite | par le même chemin |

- D'un panneau à l'autre, la surface glisse, change de taille, et le contenu entre du côté réel du bouton choisi. Au toucher, les pages avancent et reculent ; les onglets aussi.
- Un seul repère par choix : il glisse. Un détail (Sur mesure, Netteté, source de la caméra, manette) se déplie.
- **Une valeur qui change ne rejoue jamais une entrée** : `dessine()` compare et ne touche que ce qui a changé (`calque()`). À garder dans les apps.
- Un menu fermé puis rouvert repart d'où il est. Mouvement réduit : fondu.
- Le flou du verre est coupé pendant qu'un front avance : Chrome ne le découpe pas et le laissait déborder.

### Pastille

- Choix dans Commandes › Menu de session, avec deux aperçus dessinés, et dans l'en-tête de la scène. Il s'applique sous les yeux : le panneau ouvert reste ouvert. Valeurs partagées : `CHOIX` « menu » (`barre`, `bouton`) et « pastille » (position). Une session ouverte depuis Link les applique.
- Elle se glisse et se lance ; elle se range contre le bord le plus proche, ou dans le coin s'il est à moins de 84 points. Au clavier : les flèches, de place en place, et la place est dite au lecteur d'écran.
- Après 2,8 s, elle s'efface à moitié. Ses signes, jamais : enregistrement, réseau faible, micro, caméra.
- Son menu s'ouvre du côté libre : à droite, à gauche, dessous ou dessus.

### L1 + R1 + Start + Select

- Tenus 250 ms : le menu s'ouvre. Tenus de nouveau, **depuis n'importe quel niveau** (menu, panneau, page, raccourcis) : retour droit au jeu. **Retour**, lui, remonte d'un niveau.
- Pendant le menu, les manettes pilotent KyberNow Link ; le jeu ne reçoit rien. Partie PlayStation : Options + Create + L1 + R1.
- Quatre touches dessinées, qui se remplissent pendant l'appui, dans l'avis d'arrivée, le pied du menu et la liste des raccourcis.
- Rien ne la bloque : hôte, ami, invité, spectateur, avec ou sans panneau Commandes. Seules exceptions : une question au centre (coupure, reprise ailleurs, « Vous êtes toujours là ? »), à laquelle il faut répondre.
- Ailleurs qu'à la télé, brancher une manette affiche une fois « L1 + R1 + Start + Select : barre et raccourcis », et la combinaison ouvre et ferme la barre. Le cœur actuel ne la gère pas sur Windows.
- Scène, appareil Télé : une vraie manette marche ; sinon, « Jouer la combinaison ».

### Les fonctions ajoutées

Aucune n'ajoute d'entrée au premier niveau.

| N° | Fonction | Où | Ce qui se passe |
|---|---|---|---|
| 1 | Clavier automatique | Commandes, au toucher | Un champ touché l'ouvre, le quitter le referme ; ouvert à la main, il reste. Code PIN : pavé de chiffres. L'image monte pour garder le champ en vue |
| 4 | Connexion directe | Sous le nom, et Statistiques (hors de chez soi) | « Connexion directe » ou « Par le relais » ; un court avis au changement ; interrupteur avec la phrase sur l'adresse IP |
| 5 | Manette vue par les jeux | Commandes › Manettes, une ligne qui se déplie | Auto, DualSense, Xbox, et ce qui marche avec ce choix |
| 6 | Ajouter un écran | Ordinateur, à côté des écrans | Choisir l'appareil, attendre l'accord, le placer à gauche ou à droite, le retirer |
| 7 | Continuer sur… | Ordinateur | Toute la session (la fenêtre seule de la maquette est abandonnée), attente d'accord, puis « Reprendre ici » |
| 8 | L'écran suit la fenêtre | Image › Définition : « Comme la fenêtre » | Dernière image étirée pendant le geste, puis nette. En jeu, la question est posée. Échec : la taille d'avant, et on le dit |
| 10 | Agrandissement | Image | Se coupe seul si l'appareil ne suit pas, et le dit |
| 12 | Session inactive | Au centre de l'image | « Vous êtes toujours là ? », deux minutes (dix fois plus vite ici), « Rester ». Invité : il quitte le partage. Enregistrement : pas de décompte, la session attend sa fin |

Chacune a sa situation dans la liste de la scène ; choisir une situation passe sur l'appareil où elle a un sens.

## 3. Où est passée chaque fonction

| Aujourd'hui | Maintenant |
|---|---|
| Nom, « Par le relais » | Ordinateur (titre et ligne dessous) |
| Écran suivant, autres ordinateurs, garder le son des deux | Ordinateur ; le son dans Son |
| Mesures, courbe, format | État, puis Statistiques ; format sous Image |
| Profil, HDR, puce PyroWave, format, débit, définition | Image |
| Son, voies, couper | Son |
| Micro, caméra | Un coup dans la barre ; source et niveau dans Son |
| Souris, stylet, touches, manettes, vibrations | Commandes |
| Mode immersif, menu de session, presse-papiers | Commandes |
| Raccourcis | Commandes, ou Ctrl+Alt+Maj+/ |
| Partager, invités, prêter, enregistrer | Partager (trois onglets) ; l'enregistrement en cours s'affiche dans la barre |
| Plein écran | Icône ; double clic inchangé |
| Se déconnecter, Quitter le partage, Rendre l'ordinateur | Au bout, en rouge |
| Menu « Plus » | Supprimé : la barre se resserre par crans et garde toutes ses commandes jusqu'à 853 points essayés |
| « Ctrl agit comme ⌘ », définition de la caméra | Tous les réglages |

## 4. Par appareil

| | Ouvrir | Forme | Fermer |
|---|---|---|---|
| Ordinateur | Pointeur au bord haut, ou Ctrl+Alt+Maj+B | Barre collée au bord, panneau dessous | Pointeur parti (jamais si un panneau est ouvert), clic à côté, Échap |
| Fenêtre étroite | idem | Les états se retirent d'abord, Image garde le sien | idem |
| Bouton flottant | Clic ; se glisse, se lance, ou se déplace aux flèches | Colonne du côté libre, panneau à côté | Clic, clic à côté, Échap |
| Tablette, téléphone | Poignée au bord droit, en deux moitiés : menu, et clavier (ou manette) | Tiroir à droite ; feuille par le bas, téléphone debout | Croix, toucher à côté, glisser vers la droite |
| Télé | Retour, ou L1 + R1 + Start + Select | Même barre, en bas ; « Reprendre » a le focus ; le panneau suit le focus | L1 + R1 + Start + Select : droit au jeu. Retour : un niveau à la fois |

Au toucher, quatre bascules passent devant : clavier, manette, micro, caméra. Raccourcis inchangés, sauf **B**, nouveau, et **O**, qui ouvre le panneau de l'ordinateur au lieu de passer au suivant. La liste ne montre que ceux qui servent à la personne et à l'appareil.

## 5. États

| État | Ce que l'on voit |
|---|---|
| Invité | « Invité sur… » et son rôle. Image limitée à sa qualité, sans HDR. Pas de Partager ; Commandes seulement si l'hôte donne la main |
| Ami qui emprunte | « Prêté par… » et le temps restant. « Se déconnecter » ou « Rendre l'ordinateur » |
| Enregistrement | Point rouge et durée, barre ouverte ou fermée. L'invité le voit aussi |
| Relais | « Par le relais » sous le nom, une fois en avis |
| Connexion faible | « Le débit est passé de 55 à 24 Mbit/s… » : « Voir pourquoi » ou « Alléger l'image » (1080p à 60 Hz, pour cette session) |
| Coupure | L'image figée se sépare le long de la couture, nouvel essai compté, « Réessayer ». Au retour, les deux moitiés se rejoignent |
| Session ouverte ailleurs | « Reprendre la main » |

## 6. À trancher par l'auteur

1. **Raccourci O** : il ouvre les écrans et les autres ordinateurs. L'ancien passait directement au suivant.
2. **Télé** : la barre en bas remplace les colonnes de l'Apple TV (30/11). Tout n'est plus visible d'un coup, en échange d'une image dégagée et de la même logique que partout.
3. **Poignée en deux moitiés** au lieu d'un bouton de clavier permanent.
4. **Avis des raccourcis à chaque session** (décision du 02/12) : contraire à « rien à l'arrivée ». Proposition : les trois premières sessions seulement.
5. **Raccourci B** pour ouvrir la barre au clavier.
6. **« Créer un code »** : le partage attend ce clic au lieu de créer le code à l'ouverture.
7. **Confirmation avant de partir** seulement si un enregistrement ou des invités sont en cours.
8. **« Le réseau ralentit »** proposé pour tous les formats, pas seulement PyroWave.
9. **Consoles PlayStation** : dessinées (scène `console`, `jeux.js`) ; la teinte Rubis et la stèle sont à valider.

10. **Session inactive** : un invité part seul, un prêt rend l'ordinateur, un enregistrement repousse la fin. Faut-il qu'un simple mouvement de souris vaille « Rester » ? La maquette attend une réponse.
11. **Pastille au repos** : effacée à moitié. Plus discrète encore, elle se perd sur une image chargée.
12. **Fenêtre redimensionnée en jeu** : « Adapter » vaut pour toute la session ; « Garder » laisse revenir la question au geste suivant.
13. **Fonctions 4 à 7** : dessinées sans promesse, en attente de l'étude technique. Le refus par l'autre appareil n'est pas dessiné.

## 7. Situations ajoutées pour les écrans manquants

Rien ne change dans l'aspect d'une session d'ordinateur. Options nouvelles de `Session.monter` : `console: {compte, modele, hdr}` et `web: true` (avec `bloque: true` quand le navigateur retient le son).

| Situation | Ce que l'on voit |
|---|---|
| Partie PlayStation | La même barre : console, état, Image, Son, Commandes, prendre la souris, plein écran, mettre en veille, se déconnecter. Ni profils, ni partage, ni écrans. Options + Create + L1 + R1. Teinte Rubis et petite stèle à la place du symbole |
| La console attend du texte, contenu protégé, jouée ailleurs | Un bandeau en bas, un fond noir avec une phrase, une question au centre |
| Trois écrans | L'écran principal montre l'étape ; un écran non créé garde son fond et le dit |
| Quatre ordinateurs ouverts | Les autres n'ont plus de bouton, une phrase dit pourquoi |
| Micro, caméra, HDR, manettes | La raison dans le panneau ou en avis ; l'interrupteur reste éteint |
| Face à un Mac | Touches du Mac, et « Ctrl agit comme ⌘ » |
| Un champ, dans un navigateur | Le clavier ne peut pas s'ouvrir seul : un bouton « Clavier » vient sous le champ |

## 8. Brancher ailleurs

`Session.monter(element, {appareil, teinte, nom, role, quitter})` rend `ouvrir(panneau?)`, `fermer()`, `detruire()`. `role` : `hote`, `invite` ou `ami`. À l'arrivée : `arrivee()` dit où est le menu, selon l'appareil, la pastille et la manette ; elle remplace aussi le premier avis sans icône qu'une scène demande. `champ('texte' | 'pin' | null)` : le champ touché sur l'ordinateur. `taille([l, h, hz])` : la fenêtre a changé. `combinaison()` joue L1 + R1 + Start + Select. En plus : `situation('faible' | 'reprise' | 'autre' | …)`, `teinte()`. L'élément doit avoir une taille ; l'image reste à la scène qui appelle. Le profil de départ est celui choisi pour cet ordinateur (`PARC.prof`), et un changement en session y est retenu.
