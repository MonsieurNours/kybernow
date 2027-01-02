# Démarrage, KyberNow Link OS et console portable

Trois scènes de la maquette : `#demarrage`, `#linkos`, `#deck` (`cristal/demarrage.js`, `linkos.js`, `deck.js`, `demarrage.css`, `textes-demarrage.js`). Les situations se choisissent hors de l'écran dessiné : au-dessus pour le démarrage, dans la barre du bas pour les deux autres.

## La règle du démarrage

Le système montre d'abord une image fixe, sans texte ni animation. L'app reprend la même image, au même endroit, puis :

| Temps de l'app | Ce qui change |
|---|---|
| 0 ms | rien : même image que celle du système |
| 0 à 200 ms | le bloc éteint s'allume |
| 90 à 330 ms | le trait passe dans la coupe |
| 200 à 560 ms | le bloc rejoint sa place |
| 240 à 640 ms | la dernière image de l'ordinateur, puis l'accueil |

- **640 ms en tout**, et l'accueil accepte un appui dès qu'il se voit. Aucune attente ajoutée. L'animation actuelle sur iPhone dure 2,4 s : elle est à remplacer.
- **Première ouverture** : pas encore d'ordinateur, donc le bloc reste éteint et l'accueil de bienvenue arrive en 560 ms.
- **Depuis un titre ou un raccourci** : pas d'accueil. Le trait suit la connexion, puis l'image s'ouvre. La durée dépend du réseau.
- **Démarrage lent** : rien pendant 2 s, puis « Lecture de vos ordinateurs… », puis après 8 s « Ouvrir sans attendre » et « Envoyer le journal ».
- **Mouvement réduit** : passage direct à l'accueil, en fondu.
- **L'image fixe est exportée par l'app**, comme `kybernow --splash` le fait déjà pour Link OS. Elle n'est jamais redessinée à part.

## Par système

| Système | Aujourd'hui | Image fixe | À produire | Limites |
|---|---|---|---|---|
| iPhone, iPad | `UILaunchScreen` : encre et symbole de 96 pt | au centre de la zone sûre | bloc de 150 pt (iPhone, 2x et 3x) et 200 pt (iPad, 2x), clair et sombre | fixe ; suit le thème du système, pas celui de l'app |
| Apple TV | l'image centrée, reprise par l'app | au centre | bloc de 440 px, 1x et 2x | fixe ; vue au simulateur, à voir sur un vrai boîtier |
| Android 12 et après | fond d'encre, icône du système | icône centrée sur fond uni | icône de 288 dp, bloc de 132 dp dans le cercle visible de 192 dp, clair et sombre | la documentation demande un dessin vectoriel ; lancée d'ailleurs que de l'accueil, l'icône peut manquer (Android 13 : `icon_preferred`) |
| Android 10 et 11 | fond d'encre seul | même icône, en fond de fenêtre | la même | bibliothèque `core-splashscreen` |
| Android TV | comme Android | icône centrée, toujours sombre | la même | à voir sur un vrai boîtier |
| LG | `splash.png`, 1920 × 1080 | plein écran, bloc déjà à sa place | un PNG de 1920 × 1080 | aucun mouvement ensuite |
| Windows, Mac, Linux | rien | rien | rien | la fenêtre reste cachée jusqu'à sa première image |
| Link OS | Plymouth, `mark.png` | plein écran, bloc déjà à sa place | rendu par l'app à la construction | continuité avec l'app jamais vue sur une carte |

Pour la bibliothèque de la console portable : affiche de 600 × 900, bannière de 920 × 430, grande image de 3840 × 1240 et logo transparent (tailles à confirmer).

## KyberNow Link OS

- **La carte** : 8 Go au moins, écrite par Raspberry Pi Imager avec notre dépôt (`imager-json.sh`). La page dit quoi choisir, sans imiter l'outil.
- **Premier réglage** en cinq étapes, comme aujourd'hui : manette, langue (pays, fuseau), réseau, boîtier (usage, nom), ordinateur (code ou compte). Le bloc reste à la même place et le trait avance d'un cinquième à chaque étape. Réseau et ordinateur se passent.
- **Repris de l'existant** : manettes acceptées sans code, télécommande par HDMI-CEC, clavier, Ethernet reconnu, Start tenu 3 s, veille, SSH par clé, journal par code à scanner, mise à jour A/B avec retour automatique.
- **Selon le modèle** : Pi 4 et 5, HEVC jusqu'à 4K à 60 Hz et mise à jour A/B. Pi 3, H.264 et carte à réécrire. PyroWave : Pi 5 seulement. **Rien n'a tourné sur une vraie carte**, et la page le dit.
- **Nouveau, à écrire** : nom du boîtier au premier réglage, compte dès la cinquième étape, mot de passe Wi-Fi tapé sur le téléphone, son de démarrage réglable, image Plymouth avec le bloc à gauche.

## Console portable

- **Même accueil que la télé**, dessiné sur 1728 × 1080 puis réduit à 1280 × 800. Branchée sur une station d'accueil, elle passe à 1920 × 1080.
- **Boutons** : A, B, X, Y, L1 et R1, Start et Select gardent leur rôle actuel. La légende suit la manette tenue : console, Xbox, DualSense, Switch, télécommande ou clavier.
- **Vérifié dans le code** : le gyroscope n'est envoyé qu'aux consoles PlayStation, pas à l'ordinateur. Les touches arrière et les pavés passent par la configuration de la console. L'app ne gère pas la veille de la console aujourd'hui : reprise et session coupée sont à écrire.

## À trancher

1. **Thème de l'image fixe** sur iPhone, iPad et Android : suivre le système, ou rester toujours sombre ? Un thème choisi dans l'app peut différer de celui du système.
2. **Son de démarrage** du boîtier : allumé d'office, comme aujourd'hui ?
3. **Mot de passe Wi-Fi par téléphone** : le boîtier doit créer un réseau temporaire. Le faire maintenant ou plus tard ?
4. **Clavier de la console portable** : le nôtre dans l'app, celui de la console en session. Ou celui de la console partout ?
5. **Ajout à la bibliothèque** : étapes à suivre, comme dessiné, ou bouton qui le fait seul ? SteamOS semble avoir une commande pour cela ; elle n'a pas été essayée depuis un Flatpak.
6. **Reprise après une veille** : combien de temps essayer avant de revenir à l'accueil ?
