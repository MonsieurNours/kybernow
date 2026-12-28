# Installer Link, et près de l'horloge

Maquettes : scènes « Installer Link » (`cristal/linkinstall.js`) et « Près de l'horloge » (`cristal/barre.js`), avec `systeme.css` et `textes-systeme.js`. Aucun code des apps n'a changé.

## 1. Installer Link

| Système | Aujourd'hui | Dans la maquette |
|---|---|---|
| Windows | `KyberNow-Link-Setup.exe`, par utilisateur, sans droits d'administrateur | Même fichier. Bienvenue, compte facultatif pendant la copie, puis les ordinateurs trouvés. Mise à jour, réparation, désinstallation (garder ou non la liste, les réglages et les mots de passe), app ouverte, disque plein |
| Mac | `KyberNow-Link-macOS.zip` à glisser dans Applications | Image disque : le trait à 45° relie l'app au dossier. Puis premier lancement |
| Linux | Flatpak x86_64 et aarch64 joints à chaque version, `.deb` pour Raspberry Pi, image KyberNow Link OS. Rien sur Flathub ni dans un dépôt apt | Fiche de la logithèque ouverte depuis le fichier, page de téléchargement avec les commandes à copier, puis premier lancement |

**Autorisations du Mac** (`apps/macos/project.yml`, `Immersive.swift`, `Notifications.swift`) : seul le réseau local est demandé au premier lancement. Micro, caméra (aussi pour le QR code), accessibilité (raccourcis du Mac en mode immersif) et notifications ne viennent qu'à l'usage : l'écran l'annonce, sans les demander.

**Nouveau par rapport au code** : choix du dossier, réparation, contrôle de la place, « Ouvrir à l'ouverture de session » dans l'installateur (réglage de l'app aujourd'hui), copie du compte et de l'installation en même temps, liste des ordinateurs à la fin, copie proposée si l'app s'ouvre depuis l'image disque.

## 2. Icônes

Une couleur, tracées sur la grille à 16, 18 (Mac), 20, 24 et 32 px. La Station est la moitié du haut, Link celle du bas ; l'état se pose dans l'autre moitié, donc jamais au même endroit.

| État | Signe |
|---|---|
| Au repos | l'autre moitié en contour |
| En session | une bande épaisse le long de la coupe |
| Prêté | une personne |
| Enregistrement | un rond plein |
| Mise à jour prête | une flèche vers le bas |
| Attention requise | un point d'exclamation |
| Station arrêtée, ou aucun ordinateur en ligne (Link) | un contour seul |

Si plusieurs états se cumulent : attention, enregistrement, prêté, session, mise à jour, repos. Pendant un démarrage ou un arrêt, l'icône garde le contour seul et l'infobulle le dit. Changement : la Station perd sa tuile en couleur et sa pastille verte, violette ou ambre.

## 3. Panneau dessiné ou menu du système

| Système | Clic | Clic droit | Pourquoi |
|---|---|---|---|
| Windows | Panneau | Menu Win32 | La Station a déjà ce panneau ; Link le reçoit. Le menu reste pour le clavier et les lecteurs d'écran |
| Mac | Panneau (`NSPanel` sous l'icône) | `NSMenu` | Aujourd'hui, un clic ouvre le menu dans les deux apps |
| KDE Plasma | Menu D-Bus | Menu D-Bus | Sous Wayland, une app ne place pas sa fenêtre près de l'icône ; le panneau devient une petite fenêtre |
| GNOME, avec l'extension AppIndicator | Menu D-Bus, sous-menus dépliés sur place | idem | L'extension n'affiche que le menu |
| GNOME, sans extension | Pas d'icône | | La Station s'ouvre en petite fenêtre depuis le dock ; le clic droit y donne les actions du fichier `.desktop`. Link se ferme avec sa fenêtre : sans icône, il serait introuvable |

Les menus et les notifications du système ne prennent ni notre matière ni `Mouv` : c'est le système qui les anime.

**À construire** : Link pour Linux n'a pas d'icône aujourd'hui (`docs/plusieurs-ordinateurs.md`). En Flatpak, il lui faudra l'accès à `org.kde.StatusNotifierWatcher`, et un démarrage avec la session par le portail.

## 4. Où est passée chaque entrée

**Station** (`server/tray`, `server/macos/menubar`)

| Entrée actuelle | Maintenant |
|---|---|
| État, appareil connecté, dernière session, « Depuis… » | En-tête du panneau, deux premières lignes du menu |
| Mettre fin à la session | Sous l'en-tête, avec confirmation |
| Demande d'accès, code, « Vérifier dans Admin », « Refuser » | Carte en tête, icône « attention » |
| Demande d'emprunt, « Accepter », « Refuser » | Carte en tête, et notification |
| Prêté à…, Reprendre, Reprise dans…, Reprendre tout de suite | En-tête, barre du temps, un bouton |
| Partager un écran, code, QR code, invités, manettes, clavier et souris, retirer, nouveau code, arrêter | Page « Partager un écran » |
| Prêter l'ordinateur : durée, compte Steam, avertissement, code, annuler | Page « Prêter » |
| Ouvrir Admin | Premier niveau |
| Relais joint ou injoignable | Ligne « Station » ; carte s'il ne répond pas |
| Mettre à jour (version) | Carte en tête, sinon Station › Rechercher des mises à jour |
| Redémarrer, Arrêter, Démarrer avec l'ordinateur ou le Mac | Station ; « Démarrer » passe en tête quand elle est arrêtée |
| Réinitialiser le mot de passe, code d'initialisation | Station, puis carte avec le code |
| Autorisations, Désinstaller (Mac) | Station ; carte s'il en manque une |
| Admin ouvert à distance, redémarrage en attente | Cartes en tête |
| Fermer l'icône, et ses trois choix | Station (panneau), dernière ligne (menu) |
| *Nouveau* | Ouvrir dans un navigateur (adresse et QR code), arrêter l'enregistrement, ouvrir son dossier |

**Link** (`MenuBar.swift`, `tray.rs`, `menu.rs`)

| Entrée actuelle | Maintenant |
|---|---|
| En session sur…, mesures, Se déconnecter | En tête, avec l'image de la session et « Afficher » |
| Plein écran, Souris, HDR, Statistiques, Raccourcis, Enregistrer, Garder le son | Commandes de la session (second niveau, panneau et menu). « Garder le son » seulement à partir de deux sessions |
| Invité sur…, Prêté par…, Quitter le partage | Même place, sans les commandes ; « Rendre l'ordinateur » pour un prêt |
| Ordinateurs, état, Se connecter, Réveiller | Premier niveau : vignette, état, un bouton |
| Profil, Réglages, Ouvrir Admin, Redémarrer et Mettre à jour la Station | Un clic sur l'ordinateur ; sous-menu dans le menu |
| Ouvrir KyberNow Link | Premier niveau |
| Ajouter un ordinateur ou une console, Rejoindre avec un code | « Ajouter ou rejoindre » |
| Compte, Réglages de l'app, Mises à jour, Quitter | « Compte, réglages, quitter » ; carte si une version attend |
| *Nouveau* | Derniers jeux et apps, demande « Continuer la session ici ? », Reprendre un ordinateur prêté |

Pas dessinés, à reprendre tels quels : Réessayer (adresse MAC inconnue), limite de quatre ordinateurs, Station qui redémarre ou se met à jour vue depuis Link, plusieurs comptes, plusieurs sessions, Admin qui ne répond pas, Station non installée, consoles PlayStation.

## 5. À trancher

1. **Mac : panneau au clic**, menu au clic droit. C'est un changement d'habitude pour les deux apps.
2. **Mac : une image disque pour Link**, en plus du zip que Sparkle garde pour les mises à jour. Elle est à construire, signer et notariser.
3. **Couleur dans l'icône de la Station** : la maquette la retire. On peut garder le violet en session sur Mac.
4. **Enregistrement vu par la Station** : l'arrêter depuis son icône est nouveau. Aujourd'hui, seuls l'appareil en session et Admin le peuvent.
5. **GNOME sans extension : Link se ferme avec sa fenêtre**, au lieu de rester invisible.
6. **Flathub** : une fiche publiée donnerait les mises à jour automatiques.
7. **« Quitter plutôt »** dans la notification de première fermeture.
8. **« Sans fin »** remplace « Jusqu'à ce que je reprenne » pour la durée d'un prêt, faute de place.

## 6. À vérifier

- La place demandée (150 Mo) est un exemple. La taille du Flatpak (16 Mo) vient de la 0.12.7.
- Les phrases des dialogues de macOS sont approchées ; le texte exact vient du système.
- Sous macOS en mode sombre, la couleur que le Finder donne aux noms sur un fond d'image clair.
- Le tracé des icônes sur de vrais écrans Windows à 125 et 150 %, et dans l'extension de GNOME.
