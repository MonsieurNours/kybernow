# Refonte 0.90 : pastille, client web, mouvement et douze fonctions

Demandes de l'auteur du 28/12/2026, à dessiner dans les maquettes `cristal/`. Aucun code de KyberNow n'est écrit à cette étape.

## 1. Mouvement des menus

Module commun : `cristal/mouvement.js` (`Mouv`). Un menu naît de la commande qui l'ouvre. Un front de lumière à 45°, parallèle à la couture du symbole, traverse la surface et révèle chaque élément à son passage.

| Cas | Appel | Durée |
|---|---|---|
| Menu, panneau, feuille, dialogue qui s'ouvre | `Mouv.ouvre(el,{depuis:commande,co})` | 250 à 420 ms |
| Le même qui se ferme | `Mouv.ferme(el,{vers:commande,co})` | 170 ms |
| Sous-menu, page suivante, retour | `Mouv.passe(el,rendre,{sens:1 ou -1})` | 260 ms |
| Ligne ou détail qui se déplie | `Mouv.deplie(el,ouvert)` | 260 / 170 ms |
| Choix dans un groupe, rubrique active | `Mouv.repere(groupe,el)` | 240 ms |
| Liste ou résultats qui arrivent | `Mouv.cascade(items)` | 240 ms, 22 ms d'écart |

Règles : une seule animation par geste ; ce qui se ferme va plus vite que ce qui s'ouvre ; un menu rouvert pendant sa fermeture repart d'où il est ; rien n'est bloqué pendant l'animation (le clic et le clavier répondent tout de suite) ; un simple changement de valeur ne rejoue jamais l'entrée du panneau ; mouvement réduit = fondu de 120 ms. Les anciennes animations d'entrée de menus sont remplacées, pas ajoutées.

### La connexion : trois étapes et une lumière

L'écran de connexion est le seul à avoir une boucle : elle dit « ça avance », jamais « à tel pourcentage ». Code de la maquette : `link.js` (`etapesH`, `cxVa`, `cxFile`, `lueur`, `relie`), style : fin de `titres.css`.

| Quoi | Durée | Courbe | Instants |
|---|---|---|---|
| Lumière dans la petite marque en cours | boucle de 1 600 ms | (0,45, 0, 0,55, 1) | traverse la coupe de 0 à 1 300 ms, repos jusqu'à 1 600 ms |
| Lueur sur la coupe du grand bloc | la même, à la même horloge | la même | la même |
| Étape suivante : marque pleine, texte, tiers du trait | 240 ms, 260 ms pour le trait | sortie (0,2, 0,9, 0,1, 1) | au changement d'état du cœur ; aucun rebond |
| Étape franchie d'un coup | visible 180 ms au moins | | l'image coupe court : elle n'attend jamais l'affichage |
| « Plus long que d'habitude » | fondu de 300 ms | linéaire | 8 s après le début de l'étape |
| L'image arrive | fin du trait, puis l'ouverture existante | | la lueur s'efface en 120 ms |

- **Étapes** : celles que le cœur annonce (`Preparing`, `Connecting`, `FirstImages`), avec les mots de link-ui. Pour une console PlayStation : réveil s'il le faut, connexion, premières images. Un état qui revient en arrière fait revenir l'affichage.
- **Trait du bloc** : un tiers par étape **franchie**. Au début il est éteint et seule la lueur passe.
- **Station qui redémarre** (`StationRestarting`) : sa ligne prend la place de l'étape en cours, sans décompte. Au retour, le cœur recommence, donc les étapes repartent de la première.
- **Rien ne se déplace** : chaque ligne réserve la place de sa précision. « Annuler » reste au même endroit, à toute étape.
- **Lisible** : un voile doux derrière la liste. Contraste d'au moins 4,5 pour l'étape à venir, sur toutes les images.
- **Mouvement réduit** : pas de boucle ni de lueur ; la marque en cours est à moitié pleine. **Lecteur d'écran** : une annonce par étape (« Étape 2 sur 3 : Connexion »).
- La boucle s'arrête dès que l'écran de connexion se ferme ou que la fenêtre est cachée.

## 2. Pastille flottante

Elle existe dans l'app actuelle (« Menu de session » : barre ou bouton, par ordinateur, sur Mac, Windows, Linux et client web) et dans la maquette, mais trop cachée. À faire : choix illustré (deux petits aperçus) dans les réglages de l'ordinateur et dans le menu de session ; valeur partagée par `CHOIX.lis('menu','barre')` / `CHOIX.pose('menu','bouton')`, pour qu'une session ouverte depuis Link l'applique. La pastille se déplace, se range contre le bord le plus proche, s'efface quand on ne s'en sert pas, montre l'essentiel (enregistrement, micro ouvert, connexion faible) et son menu naît d'elle, du côté où il y a la place.

Sur les apps télé, **L1 + R1 + Start + Select** (tenus 250 ms) ouvre et ferme le menu de session, comme aujourd'hui ; depuis un panneau, la combinaison ramène droit au jeu, alors que Retour remonte d'un niveau.

## 3. Client web

Le client web est déjà servi par Admin (`/link/`), entrée « Ouvrir dans le navigateur ». Il doit être bien visible : dans l'accueil d'Admin (à côté du nom de l'ordinateur) et, dans le relais, sur chaque ordinateur que le compte peut ouvrir, dans la vue du compte comme dans l'administration. Un ordinateur éteint, ou sans droit d'accès, dit pourquoi au lieu d'un bouton mort. Il s'ouvre dans un nouvel onglet.

## 4. Les douze fonctions

| N° | Fonction | Ce que l'on voit | Où |
|---|---|---|---|
| 1 | Le clavier s'ouvre tout seul | Toucher un champ de texte de l'ordinateur ouvre le clavier, le quitter le referme ; pavé de chiffres pour le code PIN de Windows ; jamais refermé s'il a été ouvert à la main. Client web : un bouton « Clavier » apparaît près du champ. Réglage pour couper | Session tactile, réglages Commandes |
| 2 | Réveil par une autre Station | « Réveiller » sur un ordinateur éteint ; « Demande envoyée par Mac de l'atelier », puis « PC du grenier est en ligne » ou « Toujours pas de réponse ». Réglage par Station : peut réveiller les autres | Link (accueil), réglages Veille et réveil, Admin (réseau) |
| 3 | Jeux et apps à l'accueil | Sous l'ordinateur choisi, ses titres avec jaquette ; un clic ouvre la session et lance le titre. Recherche, favoris, « Tout voir ». Un invité ou un emprunteur ne voit que ce qui lui est permis. Priorité : un titre choisi à l'accueil passe avant l'app du début de session | Link (bureau, télé, téléphone), réglages Applications |
| 12 | Fin des sessions inactives | Jamais (par défaut), 15, 30, 60 min. Avis deux minutes avant : « Vous êtes toujours là ? », décompte, « Rester ». Proposition : un invité inactif part seul ; un prêt inactif rend l'ordinateur ; un enregistrement en cours repousse la fin | Admin (sécurité), session |
| 11 | Palette de commandes | ⌘K sur Mac, Ctrl+K ailleurs, hors session seulement. Trouve un ordinateur, une console, un titre, un réglage ; tout au clavier | Link bureau |
| 9 | Bureau immobile plus net | Automatique, sans réglage. Rien à dessiner | aucun |
| 8 | L'écran suit la fenêtre | Redimensionner la fenêtre change la définition de l'écran virtuel à la fin du geste, dernière image gardée pendant le changement. Rien en plein écran ; en jeu, sur accord. Échec : définition précédente, et on le dit | Session bureau (fenêtre), réglages Image, Définition |
| 10 | Agrandissement | Image reçue plus petite que l'écran, agrandie avec netteté ; se coupe seul si l'appareil ne suit pas, et le dit | Réglages Image, panneau Image de la session |
| 4 | Connexion directe hors de chez soi | Chemin affiché : Directe ou Par le relais ; bascule en session sans coupure. Réglage, avec une phrase : votre adresse IP devient visible par l'autre appareil. Proposition : les invités passent toujours par le relais. Admin autorise ou non | Session (connexion), réglages Connexion, Admin (réseau) |
| 5 | Vraie DualSense | Manette vue par les jeux : Auto, DualSense ou Xbox ; ce qui marche (gyroscope, pavé tactile, gâchettes, puis son et vibrations) ; retour possible | Réglages Commandes, panneau Manettes de la session, Admin (pilote) |
| 6 | Un appareil comme écran en plus | Depuis la session ou l'accueil : « Ajouter un écran », choix de l'appareil, sa place à gauche ou à droite. L'appareil accepte la première fois. À la fin, les fenêtres reviennent sur les écrans restants | Session (Écrans), Link (demande reçue) |
| 7 | Envoyer à un autre appareil | « Continuer sur… » : toute la session, pas une fenêtre seule (choix de l'auteur) ; l'appareil accepte la première fois | Session, Link (demande reçue) |

Les fonctions 4 à 7 dépendent d'une étude technique : elles se dessinent, sans être annoncées sur le site ni promises. Les choix marqués « proposition » sont à confirmer par l'auteur.

## 5. Qui dessine quoi

- **Session** : `session.js`, `session.css`, `textes-session.js`, `SESSION.md`.
- **Réglages** : `computer.js`, `reglages.css`, `schemas.js`, `textes-reglages.js`, `REGLAGES.md`.
- **Link** : `link.js`, nouveaux `titres.css` et `textes-titres.js`, partie Link de `scenes.css`.
- **Admin, relais, site** : `admin.js`, `relay.js`, `site.js`, `site.css`, nouveaux `acces.css` et `textes-acces.js`.
- **Commun, à ne pas modifier** : `mouvement.js`, `moteur.js`, `plongee.js`, `style.css`, `coque.js`. Un défaut s'y signale.

## 6. Installateurs de Link et icône près de l'horloge

Demande du 28/12/2026 : dessiner les installateurs de Link, et les menus et icônes de zone de notification, pour Station et pour Link, sur Windows, Mac et Linux.

- **Installer Link** (`linkinstall.js`) : la même matière que l'installateur de la Station, en plus court ; il finit sur le premier ordinateur trouvé, pas sur « Terminer ». Chaque système garde son geste normal (fenêtre Windows, image disque du Mac, logithèque ou paquet Linux).
- **Près de l'horloge** (`barre.js`) : un panneau pour chaque produit. Les icônes suivent les logos : moitié en haut à gauche pour la Station, moitié en bas à droite pour Link. En une couleur, à 16 px, l'état se lit sans la couleur.
- Fichiers de l'agent : `linkinstall.js`, `barre.js`, `systeme.css`, `textes-systeme.js`.

## 7. Démarrage, KyberNow Link OS et console portable

Demande du 28/12/2026, après validation des quatorze premiers écrans.

- **Démarrage** (`demarrage.js`) : l'image fixe montrée par le système, puis l'arrivée dans l'app, sur téléphone, tablette, télés et ordinateur. La première image fixe est exactement la première image de l'animation, sans saut.
- **KyberNow Link OS** (`linkos.js`) : préparer la carte, démarrage du Raspberry Pi, premier réglage à la télécommande ou à la manette, puis l'accueil télé ; réglages propres au boîtier.
- **Console portable** (`deck.js`) : Steam Deck et consoles semblables, en 1280 × 800, tout à la manette.
