# KyberNow Link : écrans et textes communs

[English](link-ui.en.md) · Français

Toutes les apps KyberNow Link (Mac, Apple TV, iPhone et iPad, Windows, Android et Android TV, téléviseurs LG, Linux, Steam Deck, Raspberry Pi et KyberNow Link OS, client web `/link`) suivent ce document : mêmes écrans, même ordre, mêmes mots. Chaque plateforme garde ses spécificités (télécommande, manette, toucher, fenêtres, QR code au téléviseur), mais une même chose porte le même nom partout. Le ton est celui du site ([ton-du-site.md](ton-du-site.md)) ; les noms et la typographie, ceux de [i18n.md](i18n.md).

## Principes

- On vouvoie. Phrases courtes, avec un verbe ; un bouton est un verbe et son objet (« Redémarrer la Station »).
- Rien de technique sur l'accueil : ni carte graphique, ni adresse, ni décodeur, ni latence. Les chiffres vont dans **Statistiques**, les réglages dans les **Réglages de l'ordinateur**.
- Rien par-dessus l'image quand elle arrive : la connexion montre son avancement, puis l'image seule. Les mesures s'affichent à la demande (barre ou menu de session).
- Les points de suspension ne servent qu'aux états en cours (« Connexion… ») et, sur Mac, aux commandes qui ouvrent une fenêtre (convention d'Apple).
- Honnête : on dit combien de temps ça prend et ce qui sera coupé.
- Un bouton tient sur une ligne : jamais « Se / connecter » sur deux lignes. Quand la place manque (un profil de plus, une langue plus longue), la rangée passe à la ligne ou se réduit ailleurs, pas le libellé du bouton.
- « Se connecter » veut dire se connecter à un **ordinateur** (ouvrir la session). Pour le compte KyberNow, on dit « Connecter un compte » (et « Créer un compte ») : jamais un « Se connecter » seul pour le compte, qui se confondrait avec celui de l'ordinateur.
- « de » s'élide devant un nom qui commence par une voyelle ou un h : « Réglages d'Atelier », « Réglages d'Hugo-PC », mais « Réglages de Bureau-Salon ».

## Accueil

Pour l'ordinateur choisi, dans cet ordre et rien d'autre :

| Élément | Français | English |
|---|---|---|
| État | « En ligne », « Hors ligne », « Recherche… » ; « Hors de chez vous » quand l'ordinateur n'est joignable que par le relais ([relais.md](relais.md)) | “Online”, “Offline”, “Searching…”; “Away from home” |
| Nom | le nom de l'ordinateur | |
| Système | « Windows 11 Pro » (tel que la Station le donne) | |
| Écran, écran virtuel actif, à la taille de cet appareil | « Écran de 2560 × 1440 à 120 Hz, à la taille de cet écran » | “2560 × 1440 display at 120 Hz, sized for this screen” |
| Écran, plusieurs écrans (Mac, Windows, Linux) | « 3 écrans, à la taille de ceux de cet appareil » | “3 displays, sized for this device's screens” |
| Écran, sur mesure | « Écran de 1920 × 1080 à 60 Hz » | “1920 × 1080 display at 60 Hz” |
| Écran, sans écran virtuel | « Les écrans de l'ordinateur, tels quels » | “The computer's own displays, as they are” |
| Bouton principal, en ligne | « Se connecter » | “Connect” |
| Bouton principal, ordinateur déjà en session (Mac, Windows) | « Afficher la session » : sa fenêtre passe devant | “Show session” |
| Bouton principal, hors ligne | « Réveiller l'ordinateur » quand l'app connaît son adresse MAC, sinon « Réessayer » ; pendant le réveil : « Réveil de l'ordinateur… » | “Wake the computer” when the app knows its MAC address, otherwise “Try again”; while waking: “Waking the computer…” |
| Profils | « Jeu », « Bureau », « Max », « Auto », et « Personnalisé » quand les réglages s'en écartent | “Game”, “Desktop”, “Max”, “Auto”, “Custom” |
| Phrase du profil | Jeu : « La réactivité d'abord, pour jouer. » Bureau : « Un texte net, pour travailler. » Max : « La meilleure image que cet appareil affiche. » Auto : « Les meilleurs réglages pour ce réseau et cet appareil. » Personnalisé : « Vos propres réglages. » | Game: “Responsiveness first, for gaming.” Desktop: “Sharp text, for work.” Max: “The best picture this device can show.” Custom: “Your own settings.” |
| Accès aux réglages | « Réglages » (icône d'engrenage ; libellé accessible « Réglages de {nom} ») | “Settings” (“Settings for {name}”) |
| Apps de salon seulement (Apple TV, Android TV, téléviseurs LG, Linux au salon et Link OS) | « 2 manettes », « 1 manette », « Aucune manette » ; « Manettes indisponibles sur cet ordinateur » quand l'ordinateur n'en crée pas (voir « Manettes indisponibles ») | “2 controllers”, “1 controller”, “No controller”; “Controllers unavailable on this computer” |

L'écran affiché est celui que la session demandera (même calcul que la session : définition, fréquence, limite de 4096 de large en H.264 sur Windows) ; « tels quels » quand le réglage « Écran virtuel » est coupé ou que la Station n'en a pas.

Erreurs sous le nom, quand il y en a : « Mot de passe refusé : mettez-le à jour dans les réglages. » / “Password refused: update it in the settings.” ; « La Station a été réinstallée : vérifiez son empreinte dans les réglages. » / “The Station was reinstalled: check its fingerprint in the settings.”

Les autres ordinateurs (rangée ou liste) : le nom et l'état (« En ligne », « Hors ligne »), rien d'autre, sauf « · Mise à jour » quand leur Station en a une (voir « Mise à jour des Stations »). Un ordinateur annoncé sur le réseau et pas encore ajouté : « Sur le réseau » / “On your network”. Ajout : « Ajouter un ordinateur » / “Add a computer”.

Sous la rangée « Se connecter » et profils, un bandeau au plus : d'abord la mise à jour de la Station quand elle en a une (voir « Mise à jour des Stations »), sinon les invitations au compte KyberNow.

En haut : « Réglages de l'app » / “App settings” (Link OS : « Réglages de l'appareil » / “Device settings”), et la mise à jour de l'app quand il y en a une : « Version {v} disponible » / “Version {v} available”.

## Connexion

L'écran de connexion montre les étapes, rien d'autre. Depuis la 0.90, les trois restent visibles : les faites sont pleines, celle en cours est traversée par une lumière, celles à venir sont grisées ([refonte-0.90/FONCTIONS.md](refonte-0.90/FONCTIONS.md), « La connexion » ; calcul commun : [plongee.md](plongee.md), « Les étapes »). Au bout de 8 secondes, une phrase sous l'étape dit « Plus long que d'habitude. » et ce que l'on attend ; sa place est déjà gardée, « Annuler » ne bouge jamais.

| Étape | Français | English |
|---|---|---|
| 1 | « Préparation de l'écran » ; avec plusieurs écrans : « Préparation des écrans » | “Preparing the display”; with several displays: “Preparing the displays” |
| 2 | « Connexion » | “Connecting” |
| 3 | « Premières images » | “First frames” |
| Échec | « La connexion a échoué », puis la raison en une phrase | “The connection failed”, then the reason |
| Bouton | « Annuler » | “Cancel” |
| Ordinateur qui ne répond pas | « La connexion a échoué : l'ordinateur ne répond pas (rien en {secondes} s) : vérifiez qu'il est allumé et que KyberNow Station tourne, puis réessayez » | “The connection failed: the computer is not responding (nothing in {seconds} s): check that it is on and that KyberNow Station is running, then try again” |

Une connexion n'attend jamais sans fin : chaque appel de la mise en route (Admin, relais) a son délai, et un ordinateur qui ne répond pas finit par « La connexion a échoué », avec la raison ci-dessus. « Annuler » arrête la connexion tout de suite, à toute étape, sans attendre la réponse de l'ordinateur ; l'écran de connexion se referme aussitôt, même si la session ne répond plus.

Si Admin répond mais que l'image n'arrive pas malgré les réparations de la session (image clé, relance, débit réduit, 4:2:0), ou que la connexion au moteur de streaming échoue, l'app redémarre la Station, une fois, sans couper la session d'un autre appareil, attend son retour (1 min 30 au plus) et retente la connexion une fois. L'écran de connexion le dit : « La Station redémarre… » / “The Station is restarting…”, puis reprend ses étapes. Si l'image ne vient toujours pas : « La connexion a échoué », et la raison.

**Image qui ne démarre pas** (client web) : le navigateur annonce un format (HEVC) mais refuse de l'ouvrir, ou son lecteur audio ne démarre pas (le moteur ouvre le son au démarrage de l'image). La page recommence alors, une fois, en H.264 si elle demandait du HEVC et que le navigateur lit le H.264, puis une fois sans le son ; une raison du moteur qui accuse le son coupe le son d'abord. Une image qui ne se décode pas (le moteur a redemandé une image clé, en vain) passe aussi en H.264, une fois. Les replis valent pour la page, sans changer les réglages ; l'avis vient avec l'image : « Image en H.264 : ce navigateur n'a pas pu démarrer le HEVC. » / “Picture in H.264: this browser couldn’t start HEVC.”, « Image sans le son : ce navigateur n'a pas pu démarrer l'audio. » / “Picture without sound: this browser couldn’t start the audio.”. Au troisième échec : « Kyber sur {nom} n'a pas pu démarrer l'image. Réessayez dans un instant. », et dessous, en petit, « Détails : » / “Details:” suivi du message du moteur (`streaming_start_failed: …`), à recopier. L'invité d'un partage et l'ami d'un prêt envoient aussi chaque échec à la Station, qui l'écrit dans son fil d'événements ([pret.md](pret.md)) ; pour l'hôte, ces replis passent avant le redémarrage de la Station.

**Image qui ne démarre pas** (Android, Android TV) : des images arrivent, mais le décodeur de l'appareil n'en montre aucune (il refuse, il reste muet 1,5 s, ou il lâche). Un refus ou une erreur peut être passager : l'app rouvre d'abord le même décodeur, pendant une à deux secondes. Ensuite, elle l'ouvre autrement sans rien demander, et l'écran de connexion revient à « Premières images » jusqu'à la vraie première image : sans les clés des fabricants, puis à la taille exacte du flux, puis en H.264, puis par le processeur, en 1080p au plus, 720p s'il ne suit pas. Quand le décodeur était muet, ce qui marche est retenu pour ce format, cette définition et ce HDR, et sert d'emblée, sans avis, aux dix sessions suivantes ou pendant sept jours ; l'ouverture habituelle est alors retentée. Une mise à jour du système ou de l'app l'oublie, un « Format vidéo » choisi à la main aussi. Un refus ou une erreur ne se retient jamais. Les réglages ne changent pas. Un invité garde le format de l'hôte, une console le sien. La Station n'est pas redémarrée pour un décodeur de l'appareil, sauf s'il a déjà affiché ce format : ses images ne se décodent peut-être plus, elle est redémarrée une fois.

| Où | Français | English |
|---|---|---|
| Avis bref, avec la première image en H.264 | « Image en H.264 : cet appareil n'a pas pu démarrer le {format}. » | “Picture in H.264: this device couldn't start {format}.” |
| Avis bref, définition baissée pour le processeur | « Image allégée pour suivre. » (celui des invités) | “Picture lightened to keep up.” |
| Plus rien à essayer, un autre format existe | « Cet appareil n'arrive pas à afficher l'image en {formats}. Essayez {format} dans les réglages de l'ordinateur (Image, Format vidéo). » ; {formats} : « HEVC ni en H.264 » | “This device can't show the picture in {formats}. Try {format} in the computer's settings (Picture, Video format).”; “HEVC or H.264” |
| Plus rien à essayer, aucun autre format | « Cet appareil n'arrive pas à afficher l'image en {formats}. Essayez une définition plus basse dans les réglages de l'ordinateur (Image, Définition). » | “This device can't show the picture in {formats}. Try a lower resolution in the computer's settings (Picture, Resolution).” |
| Plus rien à essayer, invité | « Cet appareil ne lit pas l'image de cet ordinateur ({format}). » (celui de « Partage ») | “This device cannot play this computer's picture ({format}).” |

Dès la première image, l'image seule. Pas de capsule d'arrivée, pas de barre qui s'affiche puis se cache, pas de chiffre. Le titre de fenêtre (Windows) est « {nom} · KyberNow Link » (la ligne de commande garde ses mesures dans le titre, faute de barre).

**Plusieurs écrans** (apps Mac, Windows et Linux, voir [multi-ecrans.md](multi-ecrans.md)) : l'écran de connexion s'affiche sur l'écran principal de l'appareil ; les autres montrent son fond (sa couleur, sans la photo de l'accueil), sans texte ; chaque écran passe à son image dès sa première image. Si la connexion échoue, le message est sur l'écran principal et les autres fenêtres se ferment. Un écran que l'ordinateur n'a pas pu créer garde ce fond, avec une seule ligne : « L'ordinateur n'a pas pu créer cet écran. » / “The computer could not create this display.” Quand les écrans de l'appareil changent en session, ou qu'un profil choisi en session change leur nombre, la connexion reprend à sa première étape sur l'écran principal ; si l'ordinateur refuse alors les nouveaux écrans, la session se termine avec la raison, comme un échec de la connexion. Un écran créé mais resté sans image (jamais annoncé, ou son encodeur ne s'est pas ouvert) affiche la même ligne qu'un écran non créé. Avec une Station qui ne gère qu'un écran, les fenêtres des autres écrans ne s'ouvrent pas, sans message. Une seule barre de session, sur l'écran où se trouve le pointeur ; la fenêtre où elle s'ouvre devient la fenêtre active ; ses commandes valent pour toute la session. Le réglage « Écrans » changé dans les Réglages pendant une session vaut pour la session suivante ; le profil choisi dans la barre ou le menu de l'icône s'applique tout de suite. « Plein écran » n'est pas proposé (barre, menu, raccourci) : les fenêtres restent en plein écran ; pour travailler dans une fenêtre, on choisit « Cet écran ». Toutes les fenêtres portent le même titre.

**Plusieurs ordinateurs** (apps Mac, Windows et Linux en mode Bureau, voir [plusieurs-ordinateurs.md](plusieurs-ordinateurs.md)) : pendant une session, la barre a un menu « Ordinateurs » / “Computers”, présenté comme les autres menus de la barre de l'app (icône d'un ordinateur ; avec son libellé sur Mac et Windows, icône seule dans une barre étroite ; seule sur Linux, dont la barre montre ses menus en icônes) et absent quand vous n'avez pas d'autre ordinateur : vos autres ordinateurs, dans l'ordre de l'accueil, avec leur point de couleur et leur état comme dans le menu de l'icône (« {nom} — En ligne »…) ; un clic sur un ordinateur en ligne ouvre sa session, sur un ordinateur hors ligne le réveille (« Réveiller l'ordinateur », comme l'accueil) ; ceux qui sont déjà en session sont cochés et proposent « Afficher » / “Show”. La première session s'ouvre comme d'habitude ; chaque session suivante s'ouvre dans une fenêtre par-dessus, sur l'écran de la fenêtre active, centrée, aux deux tiers de cet écran, avec un seul écran, et sa connexion s'affiche dans cette fenêtre. Chaque fenêtre porte le nom de son ordinateur. La session de la fenêtre au premier plan reçoit le clavier, la souris, les manettes, le presse-papiers et le son ; les autres gardent leur image, sans son. Avec au moins deux sessions ouvertes, la pastille du son de la barre devient un bouton, libellé accessible « Garder le son » / “Keep sound” (icône du haut-parleur, allumée quand la session reste audible même sans être active ; éteint par défaut, pour la session en cours) ; avec une seule session, elle reste comme avant. Raccourci « Ordinateur suivant » / “Next computer” : ⌃⌥⌘O sur Mac, Ctrl+Alt+Maj+O sur Windows et Linux, vers la fenêtre de l'ordinateur suivant dans l'ordre d'ouverture. « Se connecter » sur un ordinateur déjà en session fait passer sa fenêtre devant. Quatre ordinateurs au plus : au-delà, « Se connecter » est inactif, aide « Quatre ordinateurs au plus en même temps. » / “Four computers at most at the same time.” Le clic qui fait passer une fenêtre de session au premier plan va aussi à son ordinateur, comme avec une seule session. Une session qui s'arrête sans « Se déconnecter » (un autre appareil, Admin, une erreur) alors que d'autres continuent donne toujours sa notification, même app au premier plan et même si c'était la session active, sauf quand son message reste affiché dans sa fenêtre (échec d'une connexion, avec « Fermer ») : pas de doublon (Linux, sans notifications : le message reste dans sa fenêtre jusqu'à « Fermer »). Si la connexion d'une session suivante échoue, le message reste dans sa fenêtre avec un seul bouton, « Fermer » / “Close”, qui ferme cette fenêtre (au lieu de « Revenir à l'accueil » : les autres sessions continuent). Fermer une fenêtre ou « Se déconnecter » ne termine que sa session ; quitter l'app les termine toutes.

En session : « Se déconnecter » / “Disconnect” (barre, menu, raccourci), « Statistiques » / “Statistics” pour les mesures en direct, « Touches » / “Keys”, « Plein écran » / “Full screen”, « Clavier » / “Keyboard”, « Caméra » / “Camera” (voir « Caméra de l'appareil »), « Ordinateurs » / “Computers” et « Garder le son » / “Keep sound” (plusieurs ordinateurs, ci-dessous).

**Barre de session au pointeur** (apps Mac et Windows, app Linux en mode Bureau, client web ; pas avec le « Bouton flottant », voir plus bas) : elle s'ouvre quand le pointeur reste **0,6 s** contre le bord haut de l'image (à 2 points au plus), dans une zone centrée de la largeur de la barre (un quart de seconde jusqu'à la 0.11.10 : trop court, on ouvrait la barre en visant un onglet de l'ordinateur, signalé le 02/12/2026) ; sur Mac, aussi tout de suite en poussant la souris vers le haut contre le bord (40 points, comme la barre des menus en plein écran) ; **un clic au bord** (bouton enfoncé pendant l'attente, même sans bouger) va à l'ordinateur et la barre ne s'ouvre plus avant que le pointeur ait quitté la zone (partie PlayStation : 0,6 s partout, le clic au bord sur Windows seulement) ; et seulement si l'app est au premier plan, le pointeur sur la fenêtre de la session et la souris en mode bureau. Un passage rapide ne l'ouvre pas ; un pointeur sur un autre écran ou sur une autre app non plus, ni un bouton de la souris tenu (une fenêtre de l'ordinateur glissée vers le haut). En souris des jeux, le pointeur est capturé : la barre vient par les autres moyens de l'app (menu de l'icône, manette). Un trait court (220 points), centré en haut de l'image, signale l'endroit, seulement quand le geste est possible (app au premier plan, souris du bureau, barre fermée) ; le client web le rend aussi touchable. La barre se referme 0,4 s après que le pointeur l'a quittée, jamais pendant qu'un de ses menus est ouvert. Avec plusieurs écrans, elle s'ouvre sur l'écran où le geste a lieu.

**Barre de session** (apps Mac et Windows : même barre, même ordre, mêmes mots, mêmes icônes ; modèle : `SessionChrome` de l'app Mac). Une capsule sombre centrée en haut de l'image ; ses menus et panneaux s'ouvrent dessous. Les menus sont des puces : icône, libellé, ▾ quand elles ouvrent un menu. De gauche à droite, pour l'hôte :

| Élément | Français | English | Icône |
|---|---|---|---|
| Ordinateur | le symbole de KyberNow Link, allumé, et le nom de l'ordinateur | | |
| Autres ordinateurs (absent sans autre ordinateur) | « Ordinateurs » ▾ (voir « Plusieurs ordinateurs ») | “Computers” | tour d'ordinateur |
| Partage | « Partager », ses pastilles dans le bouton : « 2 invités », « 1 demande » (voir « Partage ») | “Share” | partage (trois points reliés) |
| Prêt | « Prêter l'ordinateur… », sa pastille « 1 demande » dans le bouton (voir « Prêt de l'ordinateur ») | “Lend the computer…” | clé |
| Enregistrement (Station qui enregistre) | « Enregistrer » ; pendant : pastille rouge « Enregistrement · 02:14 » (voir « Enregistrement de la session ») | “Record”; “Recording · 02:14” | rond plein |
| Relais (seulement par le relais) | « Par le relais » | “Via the relay” | globe |
| *trait* | | | |
| Mesures (un bouton : il ouvre « Statistiques ») | « 12,4 ms » allumé et la courbe des dernières secondes, puis le format : « 2560 × 1440 · 120 Hz · HEVC » (la définition et la fréquence de l'écran de la session, le format ; plusieurs écrans : « 3 écrans · » d'abord ; Mac : « 4:4:4 » ou « 4:2:0 » après le format) ; avant la première latence, « 60 i/s » | “12.4 ms”; “2560 × 1440 · 120 Hz · HEVC”; “60 fps” | |
| *trait* | | | |
| Profil | le nom du profil ▾ : « Jeu », « Bureau », « Max », « Auto », celui de l'ordinateur coché ; « Personnalisé » quand les réglages s'en écartent ; infobulle « Profil : Jeu, Bureau, Max ou Auto » | “Game”, “Desktop”, “Max”, “Auto”, “Custom”; “Profile: Game, Desktop, Max or Auto” | manette (Jeu), texte (Bureau), éclair (Max), baguette (Auto), curseurs (Personnalisé) |
| HDR (écran HDR seulement, voir « HDR ») | « HDR », allumé ou éteint | | étincelle |
| Son | « Stéréo », « 5.1 », « 7.1 » (les voies de la session), « Son coupé » quand le son est coupé dans les réglages ; à partir de deux sessions, la pastille devient le bouton « Garder le son » | “Stereo”, “5.1”, “7.1”, “Sound off”; “Keep sound” | haut-parleur (barré : son coupé) |
| Micro (seulement avec un micro sur l'appareil, voir « Micro ») | « Micro » allumé quand il est envoyé, « Micro coupé » sinon ; un clic l'allume ou le coupe ; estompé quand l'ordinateur ne le prend pas, la raison en infobulle ; infobulle « Micro : envoyé à l'ordinateur ({raccourci}) » ou « Micro coupé ({raccourci}) » | “Microphone”, “Microphone off”; “Microphone: sent to the computer ({shortcut})”, “Microphone off ({shortcut})” | micro (barré : coupé) |
| Caméra (seulement si l'ordinateur la propose et que l'appareil a une caméra, voir « Caméra de l'appareil ») | « Caméra » ▾, estompée quand elle n'envoie pas, allumée en rouge avec un point quand elle envoie ; menu : « Allumer la caméra » ou « Éteindre la caméra », puis les caméras de l'appareil, celle choisie cochée | “Camera”; “Turn on camera”, “Turn off camera” | caméra (barrée : éteinte) |
| Souris | le mode du moment ▾ : « Souris du bureau » ou « Souris des jeux » (en Auto aussi) ; menu : « Auto », « Souris du bureau », « Souris des jeux », le réglage de l'ordinateur coché ; choisir l'applique tout de suite et le garde pour cet ordinateur, comme le menu de l'icône ; infobulle « Souris : Auto passe en souris des jeux quand un jeu est en plein écran sur l'ordinateur ({raccourci} bascule) » | “Desktop mouse”, “Game mouse”, “Auto”; “Mouse: Auto switches to the game mouse when a game is full screen on the computer ({shortcut} switches)” | pointeur ; viseur en souris des jeux |
| Touches (Windows et Linux seulement) | « Touches » ▾, dix entrées dans cet ordre, chacune avec son indication (en petit dessous ; après « : » dans un menu sans seconde ligne) : « Ctrl + Alt + Suppr » (verrouiller, changer), « Touche ⊞ seule » (menu Démarrer), « Alt + Tab » (changer d'app), « Impr. écran » (capture), « ⊞ + D » (bureau), « ⊞ + L » (verrouiller), « Alt + F4 » (fermer la fenêtre), « Échap », « Gestionnaire des tâches » (Ctrl + Maj + Échap), « F11 » (plein écran) ; face à une Station Mac, ses équivalents (voir « Face à une Station Mac ») | “Keys”: “Ctrl + Alt + Del” (lock, switch user), “⊞ key alone” (Start menu), “Alt + Tab” (switch apps), “Print Screen” (screenshot), “⊞ + D” (desktop), “⊞ + L” (lock), “Alt + F4” (close the window), “Esc”, “Task Manager” (Ctrl + Shift + Esc), “F11” (full screen) | clavier |
| Presse-papiers (pastille, sans action) | « Presse-papiers », estompé quand il n'est pas partagé ; infobulle « Presse-papiers partagé avec l'ordinateur (texte) » ou « Presse-papiers non partagé (Réglages) » | “Clipboard”; “Clipboard shared with the computer (text)”, “Clipboard not shared (Settings)” | presse-papiers |
| Écran de l'ordinateur (Mac seulement : sans écran virtuel, avec plusieurs écrans sur l'ordinateur) | « Écran 1 » ▾ : « Écran 1 · 2560 × 1440 »… ; puis, quand l'écran du Mac change, « Adapter à 2560 × 1440 », et « Remettre 2560 × 1440 » quand l'ordinateur a changé de définition | | écran |
| *trait* | | | |
| Raccourcis | icône seule ; infobulle « Raccourcis ({raccourci}) » ; ouvre la liste (voir « Raccourcis ») | “Shortcuts ({shortcut})” | point d'interrogation dans un rond |
| Plein écran (absent avec plusieurs écrans) | icône seule ; infobulle « Plein écran ({raccourci}) » | “Full screen ({shortcut})” | quatre coins |
| Fin | « Se déconnecter », en rouge ; infobulle « Se déconnecter ({raccourci}) » | “Disconnect ({shortcut})” | marche/arrêt |

Raccourcis : ⌃⌥⌘ + lettre sur Mac, Ctrl+Alt+Maj + lettre sur Windows et Linux : C caméra (l'allume ou l'éteint), D se déconnecter, F plein écran, M souris, O ordinateur suivant, P stylet, R enregistrer, S statistiques, V micro, / la liste de tous les raccourcis (voir « Raccourcis »).

**Barre de l'app Linux** (mode Bureau) : la même barre, dans le même ordre, ses puces en icônes seules (le libellé en infobulle et pour l'accessibilité). Mêmes infobulles que ci-dessus, raccourcis compris (« Profil : Jeu, Bureau, Max ou Auto », « Plein écran (Ctrl+Alt+Maj+F) », « Se déconnecter (Ctrl+Alt+Maj+D) »), mêmes menus (la souris est le menu « Auto », « Souris du bureau », « Souris des jeux », pas une bascule ; « Touches » a les dix entrées), même pastille « Presse-papiers ». Sa police n'a pas le signe ⊞ : elle écrit « Windows » à sa place (« Touche Windows seule », « Windows + D »).

**Barre étroite** (une session de plus, dans une fenêtre aux deux tiers de l'écran) : quand la barre ne tient pas dans la largeur de la fenêtre, ses puces perdent leur texte (icône seule ; libellé accessible et infobulle gardés), sauf le profil et « HDR » ; les pastilles se réduisent au nombre (« 2 ») ; le format des mesures disparaît. Jamais de bouton rogné.

**Menu « Plus »** (toutes les barres au pointeur : Mac, Windows, Linux, client web) : si la barre étroite ne tient toujours pas (8 points de marge de chaque côté), ses commandes passent une à une dans un menu « Plus » / “More” (icône trois points, infobulle « Plus de commandes » / “More controls”, à la place de la première commande retirée), dans cet ordre, jusqu'à ce qu'elle tienne : « Ordinateurs », « Touches », la souris, « Garder le son », le micro, la caméra, la pastille « Presse-papiers », l'écran de l'ordinateur (Mac), « Raccourcis », « Plein écran ». Le menu « Plus » les liste avec leur nom et leur état (coché quand c'est allumé ; « Presse-papiers » sans action) et ouvre le même menu, ou fait la même bascule, que la puce. Ne passent jamais dans « Plus » : l'ordinateur, la latence, le profil, « HDR », « Partager » et ses pastilles, « Prêter l'ordinateur… », l'enregistrement, « Par le relais », « Se déconnecter » (ce qui se voit d'un coup d'œil ou coupe la session).

**Image qui n'est plus regardée** (fenêtre cachée ou réduite, app en arrière-plan) : l'app fige l'image et demande à l'ordinateur un débit plus bas, rendu dès que l'image revient : 20 Mbit/s sur Mac, Windows et Linux, 8 sur iPhone, iPad et Apple TV, 2 sur Android et les téléviseurs LG (`rules::limits`). Les Statistiques le disent (« fenêtre cachée ») ; aucun avis.

**Invité d'un partage** (barre réduite, voir « Partage ») : le symbole et « Invité sur {nom} » ; son rôle en puce (« Spectateur », icône d'œil ; « Joueur », icône de manette ; clavier et souris seuls : icône de clavier) ; « Par le relais » ; « Enregistrement » pendant que l'hôte enregistre ; les mesures | le son ; « Micro » quand l'hôte laisse les invités parler ; « Qualité de l'image » (icône d'écran, la qualité reçue ▾) ; avec le clavier et la souris : la souris et « Touches » (Windows, Linux) | plein écran ; « Quitter le partage » (marche/arrêt, en rouge).

**Ami qui emprunte** (barre réduite, voir « Prêt de l'ordinateur ») : le symbole, « Prêté par {hôte} » et le temps restant (« Encore 1 h 20 », ambre pendant le préavis) | « Par le relais » ; les mesures | « HDR » ; le son ; le micro ; la caméra ; la souris ; « Touches » (Windows, Linux) | plein écran ; « Se déconnecter » (marche/arrêt, discret : on peut revenir) ; « Rendre l'ordinateur » (clé, en rouge, confirmation « Rendre l'ordinateur à {hôte} ? »).

**Statistiques** (un clic sur les mesures, le raccourci S, ou « Statistiques » du menu de l'icône ; un second clic ou la croix les ferment) : titre « Statistiques », la latence en grand et « de la capture à votre écran » (“from capture to your screen”), le raccourci, une croix « Fermer les statistiques » (“Close statistics”) ; puis le trajet d'une image (voir « Statistiques ») ; « Latence » et « Débit » sur les 30 dernières secondes (“Latency”, “Bitrate”), avec le repère « 1 image » (“1 frame”) ; sous « Débit », la ligne « Débit visé » (“Target bitrate”) et, sur sa courbe, un trait du débit visé : « 42 / 60 Mbit/s · baissé, réseau saturé » (“42 / 60 Mbit/s · lowered, network saturated”) quand le débit automatique l'a baissé sous celui du profil, « 60 Mbit/s · Auto » (“60 Mbit/s · Auto”), « 80 Mbit/s · réglé à la main » (“80 Mbit/s · set by hand”), « 320 Mbit/s · PyroWave, Auto en pause » (“320 Mbit/s · PyroWave, Auto paused”), « 20 Mbit/s · fenêtre cachée » (“20 Mbit/s · window hidden”) quand l'app le plafonne (voir « Image qui n'est plus regardée »), « 15 Mbit/s · flux allégé » (“15 Mbit/s · lightened stream”) après un repli (docs/debit-automatique.md) ; « Pertes · 30 s » (“Losses · 30 s”) : « Images perdues », « Paquets perdus », « Images clés » (“Lost frames”, “Lost packets”, “Keyframes”), sur Mac aussi « Remplacées », et « Session : 12 images, 40 paquets » (“Session: 12 frames, 40 packets”) ; enfin « Chemin » (« Direct », « Par le relais »), « Réseau » (« aller-retour 2,1 ms » / “round trip 2.1 ms”), « Image » (la définition, le format tel que l'appareil le décode, les images par seconde : « 2560 × 1440 · HEVC · matériel · 120 i/s »), « Mesures » (« 98 % des images » / “98% of frames”) et « Son » (« tampon 20 ms · sortie 12 ms » / “buffer 20 ms · output 12 ms”) ; sur Android, « Manette » (“Controller”) après « Son », tant qu'une manette sert : « 1,2 ms, 95 % sous 2,4 ms · sans fil » (“1.2 ms, 95% under 2.4 ms · wireless”, ou « USB »), ce que l'appareil ajoute à une commande ([latence-manettes.md](latence-manettes.md)). Avant la première image : « Les statistiques s'affichent dès que l'image arrive. » Sur Mac, le panneau est en bas à droite de l'image et reste ouvert barre fermée, en laissant passer clics et mouvements ; sur Windows, la barre étant une fenêtre à part, il pend sous les mesures et la barre reste ouverte tant qu'il l'est (un clic sur l'image les referme).

**Face à une Station Mac** (KyberNow Station pour Mac, voir `docs/station-macos.md`) : l'app le sait par le système que donne la Station (`os` de `GET /api/stream/info`, « macOS 26.1 » : il commence par « macOS »), gardé pour chaque ordinateur ; la règle est dans le cœur (`keymap::station_is_mac`). Le clavier d'un PC arrive sur le Mac avec la touche ⊞ en ⌘ (kynput Mac traduit le jeu de touches de Windows). Deux choses changent :

| Élément | Français | English |
|---|---|---|
| Menu « Touches » de la barre (Windows, Linux) | « ⌘ ⇥ » (changer d'app), « ⌘ Espace » (Spotlight), « ⌃ ⌘ Q » (verrouiller), « ⇧ ⌘ 5 » (capture), « ⌥ ⌘ Échap » (forcer à quitter) ; ces touches partent telles quelles, sans l'échange ci-dessous | “⌘ ⇥” (switch app), “⌘ Space” (Spotlight), “⌃ ⌘ Q” (lock), “⇧ ⌘ 5” (screenshot), “⌥ ⌘ Esc” (force quit) |
| Réglage, rubrique Commandes, seulement face à une Station Mac | « Ctrl agit comme ⌘ », allumé par défaut, gardé pour chaque ordinateur ; aide : « Copier, coller et les autres raccourcis du Mac avec Ctrl, comme sur un PC. La touche ⊞ devient ⌃. » | “Ctrl acts as ⌘”; “Copy, paste and the Mac's other shortcuts with Ctrl, as on a PC. The ⊞ key becomes ⌃.” |
| Aide « Clavier » des réglages (Windows) | « Face à un Mac, la touche ⊞ est ⌘, et Ctrl agit comme ⌘ si l'option est allumée (⊞ devient alors ⌃). ⌃⌘Q et ⌥⌘Échap passent par le menu Touches de la barre de session. » | “With a Mac, the ⊞ key is ⌘, and Ctrl acts as ⌘ when the option is on (⊞ then becomes ⌃). ⌃⌘Q and ⌥⌘Esc go through the Keys menu of the session bar.” |

« Ctrl agit comme ⌘ » échange les deux touches, à gauche comme à droite : Ctrl part en ⌘ et ⊞ en ⌃ (comme macOS quand on échange les touches d'un clavier de PC). L'échange est fait par le cœur (`InputPipeline::set_control_as_command`, `keymap::control_as_command`, allumé par défaut face à un Mac), sur les touches tapées seulement ; une touche tenue pendant qu'on change le réglage se relâche telle qu'elle est partie. Le réglage changé en session vaut tout de suite. Les raccourcis de l'app (⌃⌥⌘ / Ctrl+Alt+Maj + lettre) ne changent pas. Face à un PC, rien de tout cela n'apparaît. Un invité d'un partage ou un ami qui emprunte, dont l'app ne connaît pas le système de l'ordinateur, garde le menu d'un PC et pas d'échange. Dans chaque app :

- **Partout où l'app propose les combinaisons d'un PC** (menu « Touches » de la barre, tuiles ou menu des touches du salon, touches au-dessus du clavier à l'écran) : face à un Mac, celles du Mac ci-dessus, à la place. Au-dessus du clavier à l'écran (téléphones, tablettes), les touches collantes s'appellent « ⌃ », « ⌥ », « ⌘ » au lieu de « Ctrl », « Alt », « ⊞ » (mêmes touches envoyées), et « ⌥ ⌘ Échap » remplace « Ctrl+Alt+Suppr ».
- **Partout où un clavier de PC peut taper** (Windows, Linux, Android, téléviseurs LG, client web) : « Ctrl agit comme ⌘ » dans les réglages de l'ordinateur, face à un Mac seulement. Le client web, sans le cœur, fait le même échange lui-même (même règle de relâchement).
- **Manette en souris** (apps de salon, téléphones et tablettes qui l'ont : A clic, L1 / R1 pour passer d'une fenêtre à l'autre, Start la touche ⊞) : face à un Mac, L1 / R1 tiennent ⌘ au lieu d'Alt (⇧ ⌘ ⇥ / ⌘ ⇥, ⌘ relâché un instant après la dernière pression, comme Alt), et Start envoie « ⌘ Espace » (Spotlight) au lieu de ⊞ seule.
- **Apps d'Apple** (Mac, iPhone et iPad, Apple TV) : ⌘ part comme ⌘ face à un Mac (la touche ⊞ pour Kyber, que le Mac reçoit en ⌘) ; le réglage « Touche ⌘ envoyée comme Ctrl » (Mac) / « ⌘ envoyée comme Ctrl » (iPhone, iPad) n'est pas montré face à une Station Mac et ne s'y applique pas ; ce qui est gardé pour les PC ne change pas. Pas de « Ctrl agit comme ⌘ » : un clavier d'Apple a sa touche ⌘.

**Face à une Station Linux** (KyberNow Station pour Linux, voir `docs/station-linux.md`) : rien de propre aux apps, un ordinateur sous Linux se présente comme un PC. Son système (`os` de `GET /api/stream/info`) est le nom que donne la distribution (« Ubuntu 24.04.5 LTS », « Fedora Linux 42 (Workstation Edition) »), montré tel quel dans la rubrique Station. Le clavier d'un PC y arrive tel quel (la touche ⊞ est la touche Super de GNOME et de KDE) ; le menu « Touches » garde celles d'un PC (« Ctrl + Alt + Suppr » ouvre la fenêtre de fin de session de GNOME). Écrans virtuels sous GNOME, KDE Plasma, Sway et Hyprland, sans texte nouveau ; sous X11 et les autres bureaux, les écrans de l'ordinateur tels qu'ils sont (règles d'une Station sans écran virtuel, déjà écrites). Ce qu'une Station Linux ne sait pas encore faire, elle ne l'annonce pas, et les apps suivent les règles déjà écrites, sans texte nouveau : pas de HDR (`hdr` faux : image en SDR, comme face à un écran sans HDR ; GNOME et KDE ne donnent pas encore d'écran virtuel en HDR, voir `docs/station-linux.md`, « HDR »). PyroWave et le prêt de l'ordinateur arrivent par les mêmes champs, sans texte nouveau : `pyrowave.available` vrai quand la carte graphique de la Station convient (Vulkan 1.3, vérifié par Admin), sinon `reason: "vulkan"` et les textes d'Admin de Windows ; `lend.available` vrai quand la Station a son mode console (l'agent `kybernow-tray --console`), sinon « Le prêt n'est pas possible sur cet ordinateur. ». Dans Admin, les textes du prêt d'une Station Linux parlent de « votre session », jamais de Windows (« Votre session », « votre session doit rester ouverte »), comme sur Mac. Les manettes y sont (`gamepads` absent : disponibles) : une manette PlayStation y arrive en DualSense, les autres en manette Xbox, comme sous Windows et sur Mac. Le stylet aussi (message « stylet disponible ») : tablette graphique pour l'ordinateur, mêmes règles que « Stylet » ci-dessous, sans la rotation. Le presse-papiers suit les mêmes règles que sur les autres Stations, sous X11 comme sous Wayland. Les mises à jour aussi (`station.update`) : « Mettre à jour la Station » comme face à un PC, et une version qui demande l'installateur se dit de même (son paquet .deb ou .rpm s'installe sur l'ordinateur). Le jour où l'une de ces fonctions arrive sous Linux, la Station l'annonce et les apps l'ont sans changement.

**Modificateurs et clics** (toutes les apps et le client web) : Ctrl, Maj ou Alt tenu pendant un clic est toujours chez l'ordinateur **avant** le clic, quelle que soit la façon dont l'image a pris le clavier : touche enfoncée pendant qu'un champ de la barre l'avait, dans une autre fenêtre, sur un autre écran ou dans une autre session. Au clic (et à la molette, hors navigateur), l'app regarde les modificateurs que le système dit tenus et envoie ceux que l'ordinateur n'a pas, ni d'un côté du clavier ni de l'autre (`press_held_modifiers` du cœur ; sur Mac, `StreamView.pressModifiers`, ⌘ compris). AltGr n'est pas pris pour Ctrl. Un modificateur appuyé alors que le clavier n'est pas à la session (session derrière une autre, invité sans le droit) ne compte pas comme tenu. Ctrl + clic reste Ctrl + clic gauche : jamais un clic droit, même depuis un Mac. Au stylet aussi : la Station Windows donne Ctrl et Maj tenus au stylet qu'elle crée (voir [stylet.md](stylet.md), « Station Windows »).

**Molette** (toutes les apps et le client web) : un cran de l'appareil fait un cran sur l'ordinateur, et défiler vers la droite défile vers la droite, quel que soit le système de la Station. L'app donne toujours au cœur `dx` positif vers la droite et `dy` positif vers le bas. L'injecteur de Kyber sous Windows va à l'inverse à l'horizontale : chaque Station annonce donc son sens à l'arrivée des entrées (`HorizontalWheelStraight` sous Linux et sur Mac, `HorizontalWheelReversed` sous Windows) et le cœur le suit (`on_wheel_direction`). Une Station jusqu'à la 0.13.5 n'annonce rien : chaque app y garde le sens qu'elle a toujours eu (à l'envers du protocole pour Windows et Linux, `assume_reversed_wheel`), et une app d'avant ignore l'annonce. Un mélange de versions ne change donc jamais le sens. Le client web, servi par sa Station, se règle sur le système de celle-ci (`wheelSign`).

**Mode immersif** / “Immersive mode” (apps Mac, Windows et Linux) : tout le clavier va à l'ordinateur, raccourcis du système compris : ⌘ ⇥, ⌘ Espace, ⌘ Q, ⌃ ← → et Mission Control sur Mac ; Alt+Tab, la touche ⊞, Ctrl+Échap et Alt+Échap sur Windows et Linux. Seuls restent à l'appareil les raccourcis de l'app (⌃⌥⌘ + lettre sur Mac, Ctrl+Alt+Maj + lettre sur Windows et Linux) et ce que le système ne laisse jamais prendre (Ctrl+Alt+Suppr, ⌥⌘Échap). Réglage de l'ordinateur, rubrique Commandes, gardé pour chaque ordinateur :

| Élément | Français | English |
|---|---|---|
| Réglage | « Mode immersif » : « En plein écran » (par défaut), « Toujours », « Jamais » | “Immersive mode”: “In full screen”, “Always”, “Never” |
| Aide (Windows, Linux) | « Alt+Tab, la touche ⊞ et les autres raccourcis du système vont à l'ordinateur. Ctrl+Alt+Maj + lettre reste à l'app. » (Linux, dont la police n'a pas le signe ⊞, écrit « la touche Windows », comme son menu « Touches ») | “Alt+Tab, the ⊞ key and the system's other shortcuts go to the computer. Ctrl+Alt+Shift + letter stays with the app.” |
| Aide (Mac) | « ⌘ ⇥, ⌘ Espace et les autres raccourcis du Mac vont à l'ordinateur, et ⌘ y devient la touche ⊞. ⌃⌥⌘ + lettre reste à l'app. » ; face à une Station Mac : « ⌘ ⇥, ⌘ Espace et les autres raccourcis vont à l'ordinateur. ⌃⌥⌘ + lettre reste à l'app. » | “⌘ ⇥, ⌘ Space and the Mac's other shortcuts go to the computer, and ⌘ becomes the ⊞ key there. ⌃⌥⌘ + letter stays with the app.”; with a Mac Station: “⌘ ⇥, ⌘ Space and the other shortcuts go to the computer. ⌃⌥⌘ + letter stays with the app.” |
| Autorisation manquante (Mac), sous le réglage | « Autorisez KyberNow Link dans Réglages Système › Confidentialité et sécurité › Accessibilité. » et le bouton « Ouvrir les réglages » | “Allow KyberNow Link in System Settings › Privacy & Security › Accessibility.”; “Open Settings” |

- **Quand** : la fenêtre de la session est au premier plan et son image a le clavier (pas un menu, un panneau ou un champ de la barre). « En plein écran » : sa fenêtre est en plein écran (avec plusieurs écrans, toujours : les fenêtres le sont) ; « Toujours » : aussi dans une fenêtre ; « Jamais » : les raccourcis du système restent à l'appareil, même en plein écran. Le changement vaut tout de suite, en session aussi. On en sort en quittant le plein écran (raccourci F) ou en passant à une autre fenêtre à la souris.
- **Pas de mode immersif** pour un invité sans le clavier et la souris (Alt+Tab revient au système quand l'hôte les reprend), ni pour une partie sur une console PlayStation (le clavier y tient lieu de manette).
- **Mac** : le Mac ne laisse prendre ses raccourcis qu'à une app autorisée dans Accessibilité. La première fois que le mode devrait s'allumer, l'app le demande (fenêtre du système) ; tant que l'autorisation manque, rien ne change (comme « Jamais ») et le réglage le dit. En mode immersif, face à un PC, ⌘ part comme la touche ⊞ et Ctrl reste Ctrl : « Touche ⌘ envoyée comme Ctrl » ne s'y applique pas, et revient quand le mode s'éteint (les touches tenues sont relâchées au passage). Face à une Station Mac, ⌘ part déjà comme ⌘.
- **Windows, Linux** : « En plein écran » est la règle d'avant ce réglage (le clavier n'était pris qu'en plein écran).
- **Windows** : les raccourcis sont pris par un crochet clavier de bas niveau, sur un fil prioritaire (Windows retire sans rien dire un crochet qui tarde à répondre, sur un PC chargé). Si la fenêtre perd quand même le premier plan au profit d'une autre app avec Alt ou ⊞ tenu, le crochet a été retiré : il est reposé et le journal le dit. Alt ou Ctrl tenus partent avant la touche prise (Tab, Échap…), sinon l'ordinateur pouvait recevoir Tab avant Alt (signalé le 02/12/2026, client Windows vers une Station Windows). Le journal note le mode au départ de la session et le premier raccourci parti. Les touches simulées (logiciel de souris ou de clavier, partage clavier-souris entre deux PC, remappeur, clavier visuel) sont prises comme les autres : ce sont les frappes de la personne, et l'app n'en simule aucune (retour du 16/12/2026 : chez un utilisateur, Alt+Tab restait à ce PC parce que le crochet les ignorait) ; le journal le dit une fois.

**Bouton flottant** / “Floating button” (apps Mac et Windows, app Linux en mode Bureau, client web : celles où la barre s'ouvre au pointeur ; décidé le 02/12/2026, à la demande d'un utilisateur dont l'entourage veut, comme dans Parsec, sortir d'un clic du mode immersif pour passer à un logiciel de ce PC). Réglage de l'ordinateur, rubrique Commandes, juste sous « Mode immersif », gardé pour chaque ordinateur et synchronisé avec le compte (clé `menu` : `bar`, `button`) :

| Élément | Français | English |
|---|---|---|
| Réglage | « Menu de session » : « Barre en haut » (par défaut), « Bouton flottant » | “Session menu”: “Top bar”, “Floating button” |
| Aide | « Bouton flottant : une pastille que vous placez où vous voulez ; un clic ouvre la barre de session. Le bord haut n'ouvre plus rien. » | “Floating button: a small button you place wherever you like; a click opens the session bar. The top edge no longer opens anything.” |
| Infobulle du bouton | « Menu de la session (glisser pour déplacer) » | “Session menu (drag to move)” |
| Bouton, barre ouverte (lecteur d'écran) | « Fermer la barre de session » | “Close the session bar” |

- **Le bouton** : une pastille ronde de 36 points, le symbole de KyberNow Link sur le fond sombre de la barre, à demi transparente (60 %), pleine au survol. Sur l'image de la session, au-dessus de tout ; sur l'écran principal seulement avec plusieurs écrans. Montré quand la souris est celle du bureau ; caché en souris des jeux (le pointeur est capturé : la barre vient alors par le raccourci, le menu de l'icône ou la manette, comme avant) et pour une partie PlayStation (sa barre garde le geste du bord haut). **Barre ouverte** (retour du 15/12/2026 : une pastille qui disparaît au clic surprenait) : il reste à sa place, **inversé** (fond clair rgb(245 247 250), symbole du fond de la barre rgb(9 13 18), plein, sans transparence), et un clic dessus referme la barre, comme Échap ; il redevient normal quand elle se ferme.
- **Place** : en haut à gauche au départ (16 points des bords, comme Parsec). On le glisse : un appui suivi d'un déplacement de plus de 4 points le déplace, sans rien envoyer à l'ordinateur ; au relâchement, la place est gardée pour cet ordinateur sur cet appareil (en fractions de l'image, pas synchronisée : les écrans diffèrent), et ramenée dans l'image si la fenêtre rétrécit.
- **Clic** (appui et relâchement sans déplacement) : ouvre la barre de session **en colonne** (retour du 03/12/2026 : une barre en ligne loin du bord haut gênait). Mêmes éléments, même ordre, mêmes mots et icônes que la barre, empilés : une ligne par élément, icône puis libellé, ▸ quand elle ouvre un menu ; l'ordinateur en tête, puis les mesures (latence et courbe, puis le format, sur deux lignes), puis le reste dans l'ordre de la barre ; les traits de la barre deviennent des séparateurs ; « Raccourcis » et « Plein écran » prennent leur libellé (« Raccourcis », « Plein écran ») ; « Se déconnecter » en dernier, en rouge. Largeur : celle de la plus longue ligne, 220 points au moins, 320 au plus (libellés sur une ligne, coupés par « … »). **Côté** : à droite du bouton quand il est dans la moitié gauche de l'image, à gauche sinon, à 8 points de lui ; en haut alignée sur le haut du bouton, remontée autant qu'il faut pour rester dans l'image (plus haute que l'image : elle défile). Ses menus s'ouvrent à côté de la ligne, du même côté que la colonne (de l'autre côté s'ils sortiraient de l'image). Le clic ne part pas à l'ordinateur. La colonne se referme comme la barre (0,4 s après que le pointeur l'a quittée, jamais menu ouvert), ou par un clic sur l'image ou Échap.
- **Sortie du mode immersif** : barre ouverte, le mode immersif est suspendu (règle « Quand » ci-dessus : le clavier n'est plus à l'image) ; Alt+Tab ou ⌘ ⇥ revient donc à l'appareil, et on passe à un logiciel de ce PC. Le mode reprend quand la barre se referme.
- **Bord haut** : avec le bouton, le geste du bord haut n'ouvre plus la barre, et le trait court qui le signale disparaît. Le raccourci de la barre et les autres moyens restent.
- **Changement** : tout de suite, en session aussi.

**Stylet** / “Pen” (toutes les apps où un stylet existe : tablette graphique sur Mac, Windows et Linux ; Apple Pencil sur iPad ; stylet d'Android ; pas encore le client web, où le stylet reste une souris ; détails dans [stylet.md](stylet.md)) : l'ordinateur reçoit un vrai stylet, pas une souris. Il a la pression, l'inclinaison, la rotation (quand l'appareil la donne), le bout gomme, le bouton du stylet et le survol (le stylet tout près de la surface, sans la toucher). Les logiciels de dessin en tirent l'épaisseur et l'opacité du trait ; ceux qui ne connaissent pas les stylets voient un clic gauche, comme avec un stylet branché sur l'ordinateur.

- **« Stylet : Pression / Souris »** (décidé le 27/11/2026, à la demande d'un utilisateur que Windows Ink gêne) : « Pression » (par défaut) envoie le vrai stylet ; « Souris » envoie le stylet comme une simple souris en position absolue (pointe posée : clic gauche ; bouton du stylet : clic droit ; ni pression ni Windows Ink). Retenu **par ordinateur**, comme le micro. Trois endroits, mêmes textes :
  - **Barre de session**, menu « Souris » : une ligne « Stylet » avec ses deux choix « Pression » / « Souris » (“Pen”: “Pressure” / “Mouse”), sous les choix de la souris, séparée d'eux par un trait ; seulement quand un stylet a servi dans cette session ou que l'appareil en a un (tablette graphique vue par l'app, Apple Pencil associé, stylet d'Android), et que la Station reçoit le stylet (« stylet disponible ») ; sinon la ligne n'existe pas. Sur les barres en tuiles (iPhone, iPad, Android) : une tuile « Stylet » dont le sous-titre dit « Pression » ou « Souris », qui bascule d'un toucher.
  - **Réglages de l'ordinateur**, rubrique « Commandes » : « Stylet » avec les deux choix, aide « Pression : le stylet arrive comme un vrai stylet, pour dessiner. Souris : il sert de souris, sans la pression ni Windows Ink. » (“Pressure: the pen arrives as a real pen, for drawing. Mouse: it works as a mouse, without pressure or Windows Ink.”) ; montré même sans stylet branché.
  - **Raccourci** : Ctrl+Alt+Maj+P (⌃⌥⌘P sur Mac et iPad) bascule entre les deux, avec l'avis bref « Stylet : souris » / « Stylet : pression » (“Pen: mouse” / “Pen: pressure”) ; listé avec les autres raccourcis dans la liste « Raccourcis ».
  Le stylet suit la souris du bureau ; en souris des jeux (pointeur capturé), il reste une souris comme avant, quel que soit ce choix.
- **Station d'avant** (qui ne connaît pas le stylet) : le stylet reste une souris en position absolue, comme avant, sans avis. La Station dit qu'elle sait recevoir un stylet dans kynput même (message « stylet disponible » à l'arrivée de l'app), si bien qu'un invité d'un partage et un ami qui emprunte l'ont aussi, sans lire `/api/stream/info`.
- **Droits** : le stylet est la souris ; un invité l'a avec « le clavier et la souris », un spectateur non.
- **Plusieurs écrans** : le stylet va à l'écran de la fenêtre où il écrit, comme la souris. La barre au pointeur s'ouvre aussi au survol du stylet contre le bord haut.
- **Boutons** : ce que l'ordinateur en fait (sur un PC, bouton du stylet tenu et pointe posée : clic droit ; sur un Mac, ce que règle le logiciel de dessin). Le bout gomme efface dans les logiciels qui le connaissent.
- **Toucher** (iPad, Android) : le stylet écrit toujours là où il touche, quel que soit le mode du toucher (pavé tactile ou toucher direct) ; le doigt garde son mode. Le double toucher ou la pression de l'Apple Pencil (changer d'outil) reste à l'iPad.

**Manettes indisponibles** : une Station peut ne pas savoir créer de manettes (Station Mac tant qu'Apple n'a pas accordé son droit, voir `docs/station-macos.md`). Elle le dit dans `gamepads` de `GET /api/stream/info` : `{ "available": false, "reason": "entitlement" }` ; absent (Stations d'avant) : disponibles. Le cœur le lit (`Info::gamepads_available`), l'app le garde pour chaque ordinateur. Les manettes servent toujours à l'app (barre, menus, combinaison Start + Select + L1 + R1) ; l'ordinateur ne les voit pas.

| Élément | Français | English |
|---|---|---|
| Accueil, apps de salon | « Manettes indisponibles sur cet ordinateur » à la place de « 2 manettes », « 1 manette », « Aucune manette » | “Controllers unavailable on this computer” |
| Avis bref, toutes les apps | une fois par session, à l'arrivée de l'image si une manette est branchée, sinon quand la première se branche : « Manettes indisponibles sur cet ordinateur. » (icône de manette) | “Controllers unavailable on this computer.” |

Un invité d'un partage ou un ami qui emprunte ne voit pas cet avis (son app ne lit pas `/api/stream/info` de l'hôte).

**Manette vue par les jeux** : « Auto », « DualSense », « Xbox », retenu pour chaque ordinateur ; « Auto » d'office. En session, le changement est immédiat (« La manette se reconnecte un instant. »), et la ligne dit ce qui marche avec ce choix, d'après le cœur (`Session::pad_choice`) : jamais une promesse écrite dans l'app. Règles : [dualsense.md](dualsense.md).

**Avis brefs** (« Léa demande à rejoindre. », « Vous pouvez jouer à la manette. », « Image allégée pour suivre. »…) : une petite capsule centrée en haut de l'image, sans la barre, avec son icône, quelques secondes ; elle ne prend pas le clavier à la session. Celle d'une demande se choisit : la barre s'ouvre avec le panneau de « Partager » ou de « Prêter l'ordinateur… ». Barre ouverte, pas de capsule : les pastilles et les puces le montrent déjà. Seul l'avis des raccourcis, à l'arrivée de l'image, est en bas (voir « Raccourcis »).

Au toucher (iPhone, iPad, Android hors téléviseur) :

- **Clavier** : il s'ouvre depuis la barre ; un toucher sur l'image le replie (ce toucher ne clique pas sur l'ordinateur).
- **Clavier automatique** (aussi dans le client web, au toucher ; détail : [clavier-automatique.md](clavier-automatique.md)) : toucher un champ de texte de l'ordinateur ouvre le clavier avec ses touches (texte, mot de passe, nombre, recherche), quitter le champ le referme. Il ne s'ouvre que si le toucher, dans les 3 dernières secondes, est tombé dans ce champ (une page qui prend le clavier toute seule n'ouvre rien ; sous Linux, qui ne voit pas les clics, un champ qui prend le clavier dans la seconde), et ne referme jamais un clavier ouvert à la main. Ouvert ainsi, un toucher sur l'image va à l'ordinateur au lieu de le replier : la rangée de touches finit par « Fermer le clavier » / “Close the keyboard”. Écran de verrouillage : il s'ouvre aussi, dès le début de la session ; des chiffres pour un code PIN de Windows, avec « ABC » en tête de la rangée (libellé accessible « Clavier complet » / “Full keyboard”). Rien par-dessus la manette à l'écran, la barre ou un panneau, ni avec un clavier physique. Dans un navigateur, qui n'ouvre son clavier que pendant un toucher : un bouton « Clavier » / “Keyboard” sous le champ touché (au-dessus en bas de l'écran). Réglage dans Commandes, sous « Toucher », téléphone et tablette seulement : « Ouvrir le clavier tout seul » / “Open the keyboard automatically”, allumé par défaut ; aide : « Touchez un champ de texte de l'ordinateur : le clavier s'ouvre. Il se referme quand vous quittez le champ, sauf si vous l'avez ouvert vous-même. » / “Tap a text field on the computer and the keyboard opens. It closes when you leave the field, unless you opened it yourself.” ; client web : « Touchez un champ de texte de l'ordinateur : un bouton « Clavier » apparaît à côté. Le clavier se referme quand vous quittez le champ, sauf si vous l'avez ouvert vous-même. » / “Tap a text field on the computer and a “Keyboard” button appears next to it. The keyboard closes when you leave the field, unless you opened it yourself.”
- **Manette à l'écran** / “On-screen controller” : bouton de la barre, retenu pour chaque ordinateur. Deux dispositions fixes, pour les deux pouces en paysage : « Complète » / “Full”, une manette Xbox entière (deux sticks qui s'enfoncent : L3, R3 ; la croix ; A, B, X, Y ; LB, RB, LT et RT progressives ; Affichage, Menu et Guide) ; « Simple » / “Simple”, le stick gauche, la croix, A, B, X, Y et Menu. Un petit bouton sur la manette passe de l'une à l'autre (libellé accessible « Manette simple » / « Manette complète », “Simple controller” / “Full controller”), choix retenu pour chaque ordinateur. L'ordinateur la voit comme une manette Xbox 360, à la première place de joueur libre. Tant qu'elle est affichée, le reste de l'écran ne sert pas de souris. Réglages dans Commandes : « Disposition » / “Layout” (Complète, Simple), « Taille » / “Size” (Petite, Moyenne, Grande / Small, Medium, Large), « Opacité » / “Opacity” et « Retour haptique » / “Haptic feedback” (Désactivé, Faible, Moyen, Fort / Off, Light, Medium, Strong ; Moyen par défaut). Chaque appui se sent et se voit : le bouton s'allume et s'enfonce ; un clic net à l'appui d'un bouton, de la croix ou d'un stick enfoncé ; pour les gâchettes, un clic léger au début de la course et un clic franc en bout de course ; pour les sticks, un tic quand le stick quitte le centre, un tic très léger à chaque changement de direction (huit directions) et un tic en butée, jamais de vibration continue. Pendant que la manette est affichée, les vibrations du jeu font vibrer l'appareil. Sans moteur haptique (iPad), seul le retour visuel reste.

### Menu de session de l'Apple TV

Le menu d'une session ou d'une partie de console (bouton Retour, ou L1 + R1 + Start + Select) : en haut, l'ordinateur à gauche et les statistiques à droite ; en bas, des **lignes** rangées en colonnes. Tout est à l'écran, à un seul appui ; rien ne se partage une rangée de tuiles, donc une action de plus ne rétrécit ni ne coupe les autres. Ce document dit « tuile » pour tous les menus de salon : sur l'Apple TV, c'est une de ces lignes.

| Place | Contenu, dans cet ordre |
|---|---|
| Colonne de gauche | « Reprendre » (grande, le focus à l'ouverture), « Raccourcis » (voir « Raccourcis »), puis de quoi partir : « Se déconnecter » ; un invité : « Quitter le partage » ; un ami : « Se déconnecter », « Rendre l'ordinateur » |
| « Commandes » / “Controls” | Manettes, Pavé en souris, Manette en souris, Taper du texte |
| « Image et son » / “Picture and sound” | Son, Caméra, HDR (inactif : sa raison dessous) ; un invité : Qualité de l'image, Écran |
| « Partage » / “Sharing” | Partager, Prêter l'ordinateur…, Enregistrer ; un invité pendant que l'hôte enregistre : « Enregistrement » |
| « Console » (partie PlayStation), à la place de « Partage » | Mettre la console en veille ; « Couper le son » et « Réglages de {nom} » sont dans « Image et son » |
| Puces au-dessus des colonnes, seulement quand il y a lieu | « PyroWave en Wi-Fi » · « Passer en HEVC » ; « Autre réseau que celui du test » · « Refaire le test » ; « Remettre 2560 × 1440 » |
| Sous le nom de l'ordinateur | l'avertissement du son en retard (AirPods, AirPlay, Bluetooth) |
| En bas | « Retour ou L1 + R1 + Start + Select : fermer le menu » et « Pendant le menu, les manettes pilotent KyberNow Link ; le jeu ne reçoit rien. » ; un avis bref prend leur place le temps de s'afficher |

Une ligne : l'icône, le titre sur une ligne, l'état dessous (deux lignes au plus), l'interrupteur à droite de ce qui s'allume et s'éteint. Quatre lignes par rubrique au plus, trois rubriques au plus ; une rubrique vide ne se montre pas. Un panneau qui se ferme rend le focus à sa ligne. Une action nouvelle entre dans une rubrique ; si la rubrique est pleine, elle va dans le panneau d'une ligne existante.

**Une seule ligne** : les boutons et les pastilles de l'Apple TV tiennent sur une ligne, plus petits au besoin ; jamais un mot coupé en deux.

### Quand tout ne tient pas

Les apps montrent de plus en plus d'actions à la fois (partage, prêt, enregistrement, caméra, micro, relais…). Partout, dans les deux langues : **un mot n'est jamais coupé en deux, rien ne sort de l'écran, rien ne passe par-dessus autre chose, et « Se déconnecter » (ou « Quitter le partage », « Rendre l'ordinateur ») reste atteignable.** Un texte rapetisse ou passe à la ligne entre deux mots avant d'être abrégé par « … ».

| Où | Ce qui cède, dans l'ordre |
|---|---|
| Barre au pointeur (Windows, Linux, client web à la souris), « Plus » déjà plein | elle se serre par crans, sans rien perdre : la courbe des mesures ; le texte de la puce PyroWave et de « Enregistrement » (invité) ; celui des boutons pour partir ; le nom de l'ordinateur, raccourci ; le texte du profil et de « HDR » ; le temps de l'enregistrement et les écarts. Infobulles et libellés accessibles restent. Client web : puis elle passe à la ligne. Linux : elle rapetisse (jusqu'à 0,6) avec son menu ; les mesures sont entières, sinon la définition seule, sinon rien |
| Barre du Mac, « Plus » déjà plein | les derniers textes se replient en icônes ; puis la barre défile |
| Barre au toucher (iPhone, iPad) | la partie fixe n'est jamais tronquée : le relais, le prêt et l'enregistrement, puis le partage, passent dans la partie qui défile ; le bouton pour partir devient une icône en dernier |
| Barre au toucher (Android, client web) | les réglages gardent au moins 160 points (Android) ; sinon les pastilles et le partage passent à la ligne, puis le bouton pour partir et la croix. Les avis sont sous la barre ; sur Android, « Remettre 2560 × 1440 » est dans la barre |
| Tuiles d'un menu à la manette ou à la télécommande | le titre se resserre pour rester entier, le sous-titre passe sur deux lignes ; les tuiles baissent de hauteur plutôt que de sortir de l'écran ou de passer sous une aide |
| Panneau (partage, prêt, statistiques) | il prend la hauteur de son contenu, bornée par l'écran, puis il défile (statistiques du Mac, qui laissent passer la souris : il rapetisse) ; sa croix reste à l'écran. Une demande d'emprunt ne couvre jamais un panneau ouvert |
| Définitions | « 2560 × 1440 », sans séparateur de milliers, dans toutes les langues |

## Raccourcis

Décidé le 02/12/2026, à la demande d'un utilisateur : toutes les apps ont une liste de leurs raccourcis, adaptée à l'appareil (le clavier sur Mac, Windows, Linux et l'iPad avec un clavier ; les combinaisons de la manette et de la télécommande sur les téléviseurs et dans les apps jouées à la manette ; sur un téléphone, seulement avec un clavier ou une manette branchés). Avant, les raccourcis n'étaient dits que dans les infobulles de la barre.

**Une seule source** : la liste est écrite une fois, dans le cœur (`kybernow_rules::shortcuts`, ses textes dans le catalogue du cœur sous `shortcuts.*`). Chaque app la demande en disant ce qu'elle est (`Context` : l'appareil, un clavier ou une manette branchés, face à une Station Mac, partie PlayStation, réglage « Mode immersif » de l'ordinateur, Retour et combinaison du menu allumés) et la dessine avec ses composants : le cœur rend des rubriques, chaque rubrique des lignes (les touches, ce qu'elles font, et en petit quand ça marche). Rien n'y est écrit qu'une app ne fait pas : une ligne nouvelle s'ajoute au cœur avec les apps qui la font. Les apps Apple la lisent par le pont C (`kn_shortcuts_sheet_json`, `kn_shortcuts_reminder_json`, `kn_shortcuts_texts_json`), Android par JNI, Windows directement, Linux et LG par leur interface commune (`kybernow-ui`, sans le cœur, pour leurs captures).

### Trois façons d'ouvrir la liste

| Où | Français | English |
|---|---|---|
| Raccourci (Mac, iPad avec un clavier) | ⌃⌥⌘/ : ouvre ou ferme la liste | |
| Raccourci (Windows, Linux, Android avec un clavier) | Ctrl+Alt+Maj+/ : ouvre ou ferme la liste | “Ctrl+Alt+Shift+/” |
| Barres au pointeur (Mac, Windows, Linux au bureau), barre d'un invité et d'un ami compris | bouton icône seule, juste avant « Plein écran » ; infobulle « Raccourcis ({raccourci}) » ; il passe dans « Plus » juste avant « Plein écran » | “Shortcuts ({shortcut})” |
| Menu « Session » de la barre des menus (Mac) et menu de l'icône (Mac, Windows), pendant une session | « Raccourcis », après « Statistiques » (Mac : avec ⌃⌥⌘/) | “Shortcuts” |
| Barre au toucher (iPhone, iPad, Android hors téléviseur) | « Raccourcis », dans la partie qui défile, seulement quand un clavier ou une manette est branché | “Shortcuts” |
| Menus en tuiles (Android TV, LG, Linux au salon) | tuile « Raccourcis », après « Touches » | “Shortcuts” |
| Menu de session de l'Apple TV | ligne « Raccourcis » dans la colonne de gauche, entre « Reprendre » et ce qui fait partir | “Shortcuts” |
| Barre de la partie PlayStation | comme la barre de session (bouton, ou tuile, ou ligne) | |
| Réglages de l'app | rubrique « Raccourcis » (voir plus bas), bouton « Voir les raccourcis » | “Shortcuts”, “See shortcuts” |

Icône : un point d'interrogation dans un rond, la même partout ; libellé accessible « Raccourcis » / “Shortcuts”. La touche « / » est celle qui écrit « / » dans la disposition du clavier, avec ou sans Maj : la touche « / ? » d'un clavier QWERTY, « : / » d'un AZERTY, « 7 / » d'un QWERTZ (sur Windows, Linux et Android, Maj est déjà tenue). Sur l'iPad, d'après « Disposition du clavier ». En mode immersif, ⌃⌥⌘/ et Ctrl+Alt+Maj+/ restent à l'app, comme les autres raccourcis.

### La liste

Un panneau titré « Raccourcis » / “Shortcuts”, centré sur l'image (en session) ou sur la fenêtre (depuis les réglages), une croix « Fermer les raccourcis » / “Close shortcuts” ; il se ferme aussi par Échap, par le même raccourci, par un clic à côté, et à la manette ou à la télécommande par B ou Retour. Ouvert en session, il garde le clavier et la manette (rien ne part à l'ordinateur), comme un menu de la barre ; sur Windows, dont les manettes vont au jeu, elles continuent d'y aller, comme pendant les menus de la barre (une partie PlayStation reçoit une manette au repos). Au téléviseur, au salon et sur un téléphone, il prend la hauteur de son contenu, bornée par l'écran, puis défile (focus de ligne en ligne ; l'Apple TV le montre en plein écran) ; sur un bureau, deux colonnes de rubriques quand la place le permet.

Chaque ligne : les touches à gauche, dans une étiquette de touche (« ⌃⌥⌘D », « Ctrl+Alt+Maj+D », « L1 + R1 + Start + Select »), ce qu'elles font à droite, en petit dessous quand ça marche. Les touches s'écrivent comme dans les infobulles : « ⌃⌥⌘ » + lettre sur Mac et iPad (« ⌃⌥⌘D »), « Ctrl+Alt+Maj+ » + lettre ailleurs (“Ctrl+Alt+Shift+”) ; Linux écrit « Windows » à la place de ⊞. Toutes les lignes de l'app sont là, même quand une fonction n'est pas offerte par cet ordinateur (le « quand » le dit) : la liste ne change pas d'une session à l'autre, sauf face à une Station Mac (ses touches) et dans une partie PlayStation (sa liste à elle). Ouverte depuis les réglages, elle montre la liste d'une session face à un PC, puis la rubrique « Partie PlayStation ».

Les rubriques, dans cet ordre ; une rubrique vide ne se montre pas :

**1. « Clavier » / “Keyboard”** (Mac, iPad, Windows, Linux, Android ; partie PlayStation : voir 6). En tête : « Ces touches restent à l'app, même en mode immersif. » / “These keys stay with the app, even in immersive mode.” Sans le mode immersif (iPad, Android) : pas d'en-tête.

| Touches | Français (dessous) | English (below) | Apps |
|---|---|---|---|
| / | « Tous les raccourcis » | “All shortcuts” | toutes celles qui ont un clavier |
| C | « Caméra : allumer ou éteindre » (« Si l'ordinateur la propose ») | “Camera: on or off” (“If the computer offers it”) | Mac, Windows, Linux, Android, iPad |
| D | « Se déconnecter » (invité : quitter le partage) | “Disconnect” | Mac, Windows, Linux, iPad ; Android : « Ctrl+Alt+Maj+D ou Q » |
| F | « Plein écran » (« Sauf avec plusieurs écrans ») | “Full screen” (“Not with several displays”) | Mac, Windows, Linux |
| M | « Souris des jeux ou du bureau » | “Game or desktop mouse” | Mac, Windows, Linux |
| M | « Barre de session » ; au téléviseur « Menu » | “Session bar”; on a TV “Menu” | Android |
| B | « Ouvrir ou fermer la barre » | “Open or close the bar” | Mac (0.90) |
| O | « Écrans et autres ordinateurs » | “Displays and other computers” | Mac (0.90) |
| O | « Ordinateur suivant » (« Avec plusieurs sessions ouvertes ») | “Next computer” (“With several sessions open”) | Windows, Linux |
| P | « Stylet : pression ou souris » | “Pen: pressure or mouse” | Mac, iPad, Windows, Linux, Android |
| R | « Enregistrer ou arrêter » (« Quand l'ordinateur enregistre ») | “Record or stop” (“When the computer records”) | Mac, Windows, Linux, Android, iPad |
| S | « Statistiques » | “Statistics” | Mac, Windows, Linux, Android, iPad |
| V | « Micro : envoyé ou coupé » (« Avec un micro sur l'appareil ») | “Microphone: on or off” (“With a microphone on the device”) | Mac, Windows, Linux, Android, iPad |
| Échap tenu 1 s | « Rendre la souris » (« En souris des jeux ») | “Release the mouse” (“With the game mouse”) | Linux |

iPad : ⌃⌥⌘C, D, R, S et V font la même chose que sur Mac (ajoutés le 02/12/2026 ; avant, seul ⌃⌥⌘P existait). Android garde ses deux écarts, que la liste dit : M ouvre la barre (le menu au téléviseur) et Q se déconnecte comme D.

**2. « Mode immersif » / “Immersive mode”** (Mac, Windows, Linux au bureau). En tête, le réglage de cet ordinateur : « En plein écran : tout le clavier va à l'ordinateur, raccourcis du système compris. » / “In full screen: the whole keyboard goes to the computer, system shortcuts included.” ; « Toujours : … » / “Always: …” ; « Jamais : les raccourcis du système restent à cet appareil. » / “Never: system shortcuts stay on this device.” Depuis les réglages : « Réglage de chaque ordinateur : En plein écran, Toujours ou Jamais. » / “Each computer's setting: In full screen, Always or Never.”

| Touches | Français | English | Apps |
|---|---|---|---|
| ⌘ ⇥, ⌘ Espace, ⌘ Q, ⌃ ← →, Mission Control | « Vont à l'ordinateur » | “Go to the computer” | Mac |
| ⌘ | « Touche ⊞ de l'ordinateur » (pas face à une Station Mac) | “The computer's ⊞ key” | Mac |
| ⊞, ⊞ + touche, Alt+Tab, Alt+Échap, Ctrl+Échap | « Vont à l'ordinateur » | “Go to the computer” (Alt+Tab, Alt+Esc, Ctrl+Esc) | Windows, Linux (Windows au lieu de ⊞) |
| ⌥⌘ Échap | « Reste au Mac (forcer à quitter) » | “Stays on the Mac (force quit)” | Mac |
| Ctrl+Alt+Suppr | « Reste à ce PC : pour l'ordinateur, menu Touches de la barre » | “Stays on this PC: for the computer, the bar's Keys menu” (Ctrl+Alt+Del) | Windows |
| ⌃⌥⌘F, Ctrl+Alt+Maj+F | « Sortir : quitter le plein écran » | “Exit: leave full screen” | Mac ; Windows, Linux |
| Clic sur une autre fenêtre | « Sortir » | “Exit” | Mac, Windows, Linux |

**3. « Manette » / “Controller”** (session d'ordinateur ; pas l'app Windows, où les manettes vont au jeu ; dans le navigateur, quand une manette est branchée)

| Touches | Français | English | Apps |
|---|---|---|---|
| L1 + R1 + Start + Select (tenus) | « Barre de session » (Mac, iPhone, iPad, Android hors téléviseur) ; « Ouvrir ou fermer la barre » (navigateur) ; « Menu » (Apple TV, Android TV, Linux, LG) ; dessous « Réglage de l'ordinateur » quand elle peut être coupée | “Session bar”; “Menu”; “Computer setting” | Mac, iPhone, iPad, Apple TV, Android, Linux, LG, navigateur |
| Croix, A, B | « Dans la barre ou le menu : aller, choisir, fermer » | “In the bar or menu: move, select, close” | les mêmes |
| Start ou Select | « Menu, pour un invité sans les manettes » | “Menu, for a guest without the controllers” | Android, Linux, LG |
| Start tenu (Apple TV : Menu ou Options tenu) | « Bouton Guide » (« Si le bouton Guide est sur Appui long ») | “Guide button” (“If the Guide button is set to Long press”) | Apple TV, Android |

**4. « Manette en souris » / “Controller as mouse”** (Apple TV, Android, Linux, LG). En tête : « Quand Manette en souris est allumée dans le menu. » / “When Controller as mouse is on in the menu.”

| Touches | Français | English | Apps |
|---|---|---|---|
| Stick gauche | « Pointeur » ; « LT plus précis, RT plus rapide » | “Pointer”; “LT more precise, RT faster” | toutes les quatre |
| Stick droit | « Molette » | “Scroll wheel” | toutes les quatre |
| A | « Clic » | “Click” | toutes les quatre |
| X / B | « Clic droit / clic du milieu » | “Right click / middle click” | toutes les quatre (Linux et LG alignés sur l'Apple TV et Android le 02/12/2026 : ils avaient B clic droit, X clic du milieu) |
| Croix | « Flèches » | “Arrow keys” | Apple TV, Android |
| L1 / R1 | « Fenêtre précédente / suivante » (Alt+Tab ; ⌘ ⇥ face à un Mac) | “Previous / next window” | Apple TV, Android |
| Start | « Touche ⊞ » ; face à un Mac « ⌘ Espace » | “⊞ key”; “⌘ Space” | Apple TV, Android |
| Select | « Échap » | “Esc” | Apple TV, Android |

**5. « Télécommande » / “Remote”** (Apple TV, Android TV, LG)

| Touches | Français | English | Apps |
|---|---|---|---|
| Retour | « Menu » (« Réglage de l'ordinateur ») | “Menu” (“Computer setting”) | Apple TV, Android TV, LG |
| Retour tenu, touche rouge | « Menu » | “Menu” | LG |
| Touche verte | « Refaire le test » (« Quand le bandeau du test Auto le propose ») | “Run the test again” | LG |
| Pavé, clic, Lecture/Pause | « En souris : pointeur, clic, clic droit » (« Quand Pavé en souris est allumé ») | “As a mouse: pointer, click, right click” | Apple TV |
| Croix, OK, Lecture/Pause | « Flèches, Entrée, Espace » ; « En souris : pointeur, clic, clic droit » (« Quand Télécommande en souris est allumée ») | “Arrow keys, Return, Space”; “As a mouse: pointer, click, right click” | Android TV |
| Pointeur, OK, touche jaune | « Pointeur, clic, clic droit » | “Pointer, click, right click” | LG (Magic Remote) |

**6. « Partie PlayStation » / “PlayStation game”** (dans une partie, à la place des rubriques 1 à 5 ; depuis les réglages, en dernier)

| Touches | Français | English | Apps |
|---|---|---|---|
| Options + Create + L1 + R1 (tenus) | « Barre de la partie » ; « Menu » au téléviseur | “Game bar”; “Menu” | toutes |
| Retour | « Menu » | “Menu” | Apple TV, Android TV, LG (rouge et Retour tenu aussi) |
| ⌃⌥⌘M, Ctrl+Alt+Maj+M | « Prendre ou rendre la souris » ; Android : « Barre de la partie, ou rendre la souris » | “Capture or release the mouse”; “Game bar, or release the mouse” | Mac, Windows, Linux, Android |
| D (Android : D ou Q) | « Se déconnecter » | “Disconnect” | Mac, iPad, Windows, Linux, Android |
| F | « Plein écran » | “Full screen” | Mac, Windows, Linux |
| S | « Statistiques » | “Statistics” | Mac, iPad, Linux |
| / | « Tous les raccourcis » | “All shortcuts” | celles qui ont un clavier |

**7. « À l'accueil » / “On the home screen”** (Mac, iPad, Linux)

| Touches | Français | English | Apps |
|---|---|---|---|
| ⌘, | « Réglages de l'app » | “App settings” | Mac, iPad |
| ⌘N | « Ajouter un ordinateur » | “Add a computer” | iPad |
| ← → | « Ordinateur précédent / suivant » | “Previous / next computer” | iPad |
| F11 | « Plein écran » | “Full screen” | Linux au bureau |
| Start tenu 3 s | « Salon ou Bureau » | “Living room or Desktop” | KyberNow Link OS |

Face à une Station Mac (session en cours) : la ligne « ⌘ : touche ⊞ » du mode immersif du Mac n'y est pas ; manette en souris : L1 / R1 « ⌘ ⇥ », Start « ⌘ Espace (Spotlight) ». Depuis les réglages : « Alt+Tab ; ⌘ ⇥ face à un Mac », « Touche ⊞ ; ⌘ Espace face à un Mac ».

### Avis à chaque session

À l'arrivée de la première image de chaque session (pas après une reconnexion ni un changement d'écran ; chaque session d'un ordinateur de plus aussi ; hôte, invité et ami), un avis bref **en bas** de l'image, centré, cinq secondes, de la même capsule que les avis brefs (icône, texte), sans prendre le clavier. Son texte dit comment ouvrir la liste sur cet appareil :

| Appareil | Français | English |
|---|---|---|
| Mac, iPad avec un clavier | « ⌃⌥⌘/ : tous les raccourcis » | “⌃⌥⌘/: all shortcuts” |
| Windows, Linux au bureau, Android avec un clavier | « Ctrl+Alt+Maj+/ : tous les raccourcis » | “Ctrl+Alt+Shift+/: all shortcuts” |
| Téléviseurs (Retour ouvre le menu) | « Retour : menu et raccourcis » | “Back: menu and shortcuts” |
| Téléviseurs, Linux au salon, sans Retour ; téléphones et tablettes à la manette | « L1 + R1 + Start + Select : menu et raccourcis » (barre au toucher : « barre et raccourcis ») | “L1 + R1 + Start + Select: menu and shortcuts” (“bar and shortcuts”) |
| Partie PlayStation à la manette | « Options + Create + L1 + R1 : menu et raccourcis » (Retour d'abord au téléviseur ; barre : « barre et raccourcis ») | “Options + Create + L1 + R1: menu and shortcuts” (“bar and shortcuts”) |
| Téléphone ou tablette sans clavier ni manette | pas d'avis | |

L'icône : un clavier ; une manette quand l'avis parle de la manette ; une télécommande pour Retour. Cet avis remplace le rappel de l'Apple TV à l'arrivée de l'image d'une partie (« Retour ou Options + Create + L1 + R1 : menu »). Une aide déjà en bas de l'image (partie PlayStation : « Cliquez dans l'image… ») attend la fin de l'avis.

**Les trois premières sessions d'un ordinateur** (0.90, toutes les apps, décision du 28/12/2026), un autre avis prend sa place : où est le menu. Il se montre **en haut** de l'image, cinq secondes. À partir de la quatrième session, le rappel des raccourcis revient, à chaque session. Jamais les deux dans la même session.

| Appareil | Français | English |
|---|---|---|
| Barre en haut (Mac, Windows, Linux au bureau) | « Le menu est en haut de l'écran : approchez le pointeur du bord. » | “The menu is at the top of the screen: move the pointer to the edge.” |
| Bouton flottant | « Le menu est dans ce bouton. Glissez-le où il ne gêne pas. » | “The menu is in this button. Drag it out of the way.” |
| Téléphone, tablette | « Le menu se tire depuis le bord droit de l'écran. » | “Pull the menu in from the right edge of the screen.” |
| Télé, manette branchée, ou souris des jeux (l'image a pris le pointeur) | le rappel des raccourcis, dès la première session : il dit déjà comment ouvrir le menu | |

- Le compte est tenu par ordinateur et par appareil, à l'arrivée de la première image. Une reconnexion, un changement d'écran ou une connexion annulée ne comptent pas.
- Un invité, un ami qui emprunte et une partie sur console gardent le rappel des raccourcis.
- Cet avis n'en efface aucun : avec « Manettes indisponibles sur cet ordinateur. », les deux se suivent.
- « Rappel à chaque session » coupé : ni l'un ni l'autre.
- Textes : `session.arrival` dans `apps/core/src/i18n/ecrans`.

### Réglages de l'app

| Élément | Français | English |
|---|---|---|
| Rubrique | « Raccourcis » | “Shortcuts” |
| Bouton | « Voir les raccourcis » : ouvre la liste | “See shortcuts” |
| Interrupteur | « Rappel à chaque session », allumé par défaut ; aide : « À l'ouverture d'une session, un avis bref en bas de l'image dit comment ouvrir les raccourcis. » | “Reminder in each session”; “When a session opens, a short notice at the bottom of the picture says how to open the shortcuts.” |

Réglage de l'app, sur cet appareil (pas par ordinateur), dans toutes les apps, téléviseurs compris.

## HDR

Contrat complet : [hdr.md](hdr.md). Le HDR n'est proposé que sur un appareil dont l'écran est HDR ; ailleurs, aucune trace (ni puce, ni réglage, ni ligne de barre).

| Élément | Français | English |
|---|---|---|
| Puce de l'accueil, à côté du profil | « HDR », allumée ou éteinte ; libellé accessible « HDR, allumé » / « HDR, éteint » ; aide : « Couleurs plus riches et lumières plus vives, sur cet écran HDR. » | “HDR”; “HDR, on” / “HDR, off”; “Richer colours and brighter highlights, on this HDR screen.” |
| Puce inactive (raison, la première qui s'applique) | « L'ordinateur ne propose pas le HDR. » ; « Le HDR demande Windows 11 24H2 sur l'ordinateur. » ; « La carte graphique de l'ordinateur ne fait pas le HDR. » ; « Le HDR demande le format HEVC ou AV1. » ; « Cet appareil ne décode pas le HDR. » ; « L'écran de l'ordinateur n'est pas en HDR. » | “The computer doesn't offer HDR.”; “HDR needs Windows 11 24H2 on the computer.”; “The computer's graphics card doesn't do HDR.”; “HDR needs the HEVC or AV1 format.”; “This device can't decode HDR.”; “The computer's display isn't in HDR.” |
| Ligne « Écran » de l'accueil, HDR allumé | « Écran de 3840 × 2160 à 120 Hz, à la taille de cet écran, en HDR » ; plusieurs écrans : « 2 écrans, à la taille de ceux de cet appareil, en HDR » (dès qu'un écran l'est) | “3840 × 2160 display at 120 Hz, sized for this screen, in HDR”; “2 displays, sized for this device's screens, in HDR” |
| Barre et menu de l'icône, en session | « HDR », cochable, près du profil ; le changer relance l'image (étape « Premières images ») | “HDR”, checkbox |
| Windows n'a pas pu passer en HDR | « L'ordinateur n'a pas pu passer en HDR : image en SDR. » (une fois par session, comme les autres avis de session) | “The computer couldn't switch to HDR: picture in SDR.” |
| Admin, page Image et son | « HDR » : « Si l'appareil le demande » (par défaut) ou « Jamais » ; aide : « Couleurs plus riches et lumières plus vives, pour les appareils à écran HDR : l'écran virtuel passe en HDR pendant leur session, puis revient comme avant. Sans écran virtuel, l'image garde le HDR de l'écran de l'ordinateur. » ; sous l'aide, quand l'ordinateur ne peut pas, la raison de la puce (« Le HDR demande Windows 11 24H2 sur l'ordinateur. », « La carte graphique de l'ordinateur ne fait pas le HDR. », « L'écran de l'ordinateur n'est pas en HDR. ») ; pendant une session HDR, sous l'aide, la vérification de chaque écran (« HDR : les jeux voient 1 000 nits. », « Windows n'a pas pris le profil : les jeux voient 1 000 nits au lieu de 1 600. », « HDR : les jeux voient 1 000 nits, mais le blanc du bureau est à 80 nits au lieu de 240. », « L'écran virtuel n'est pas en HDR. », « Windows ne donne pas les luminosités de l'écran virtuel. », précédée de « Écran 2 · » à plusieurs écrans) ; puis « Bureau en HDR » : « Gamma 2.2 (conseillé) » ou « sRGB de Windows », aide : « En HDR, Windows affiche les fenêtres et le texte avec la courbe sRGB, qui éclaircit les noirs. Le gamma 2.2 les garde comme sur un écran SDR. Les luminosités de l'écran de l'appareil sont données à Windows dans les deux cas. » (inactif sur « Jamais ») | “HDR”: “When the device asks” or “Never”; “Richer colours and brighter highlights, for devices with an HDR screen: the virtual display switches to HDR during their session, then goes back to how it was. Without a virtual display, the picture keeps the HDR of the computer's display.”; “The computer's display isn't in HDR.”; during an HDR session, below the help, each display's check (“HDR: games see 1,000 nits.”, “Windows didn't take the profile: games see 1,000 nits instead of 1,600.”, “HDR: games see 1,000 nits, but the desktop white is at 80 nits instead of 240.”, “The virtual display isn't in HDR.”, “Windows doesn't give the virtual display's brightness.”, preceded by “Display 2 · ” with several displays); “Desktop in HDR”: “Gamma 2.2 (recommended)” or “Windows sRGB”; “In HDR, Windows shows windows and text with the sRGB curve, which lightens blacks. Gamma 2.2 keeps them as on an SDR screen. The brightness of the device's screen is given to Windows either way.” |
| Réglage du HDR : accès (Mac, iPhone, iPad, Apple TV, Android, téléviseurs LG ; pas dans l'app Windows, où l'outil d'étalonnage HDR de Windows en tient lieu, ni dans l'app Linux) | Réglages de l'app : « Réglage du HDR » / “HDR calibration”, avec l'état en dessous : « Automatique » ou « Réglé à l'œil » ; Réglages › Image, sous « HDR » : lien « Régler le HDR de cet écran… » | “HDR calibration”; “Automatic”, “Calibrated by eye”; “Calibrate HDR for this screen…” |
| Réglage du HDR : introduction | « Quatre étapes pour que les jeux connaissent les vraies lumières de cet écran. » | “Four steps so games know this screen's real brightness.” |
| Étape 1 | « Luminosité maximale » ; « Montez jusqu'à ce que le symbole du centre disparaisse à peine. » | “Maximum brightness”; “Raise it until the symbol in the middle just disappears.” |
| Étape 2 | « Luminosité sur tout l'écran » ; même phrase | “Full-screen brightness”; same sentence |
| Étape 3 | « Noir » ; « Baissez jusqu'à ce que le symbole disparaisse à peine. » | “Black”; “Lower it until the symbol just disappears.” |
| Étape 4 | « Blanc du bureau » ; « Choisissez la luminosité des fenêtres et du texte de l'ordinateur. » | “Desktop white”; “Pick how bright the computer's windows and text look.” |
| Valeur affichée | « 1 000 nits » (étapes 1, 2, 4), « 0,05 nit » (étape 3) | “1,000 nits”, “0.05 nits” |
| Boutons | « Suivant », « Retour », « Terminer », « Annuler » ; « Revenir au réglage automatique » | “Next”, “Back”, “Done”, “Cancel”; “Back to automatic” |
| Après « Terminer » en session | « Le réglage vaudra à la prochaine session. » | “The calibration will apply from the next session.” |

Le HDR est **allumé** la première fois qu'un appareil à écran HDR voit un ordinateur qui le propose ; ensuite l'app garde le choix pour cet ordinateur. Il ne compte pas dans le profil : le changer ne fait pas passer en « Personnalisé ». HDR allumé : « Texte net (4:4:4) » inactif (aide ci-dessous), le profil Bureau envoie du 4:2:0, le format « Auto » prend HEVC ou AV1. Avec plusieurs écrans, chaque écran de la session est en HDR si l'écran de l'appareil qui le reçoit l'est ; un écran de l'appareil qui perd ou retrouve le HDR en session fait repasser son image en SDR ou en HDR, sans message. Invités du partage : pas de puce ; un invité à écran HDR reçoit le HDR quand l'hôte est en HDR, sinon une image à part en SDR. L'ami à qui l'ordinateur est prêté a la puce (écran « Emprunter ») et la ligne de la barre, comme un hôte. Le navigateur n'a pas de HDR. L'écran « Réglage du HDR » ([hdr.md](hdr.md), « Réglage du HDR ») n'existe que sur un écran HDR ; ses mires sont dessinées en HDR par l'app, sans ordinateur ; toucher, flèches, molette ou manette (gauche, droite) font varier la valeur ; valeurs gardées pour cet écran de l'appareil.

## Micro

Contrat : [micro.md](micro.md). Le micro de l'appareil arrive sur l'ordinateur, pour parler dans un jeu, un appel ou une visio. Toutes les apps qui ont un micro (Mac, iPhone et iPad, Android, Windows, Linux, Steam Deck, Raspberry Pi avec un micro USB) ; pas encore le client web (la page est prête, mais son moteur n'envoie pas encore le micro : « Micro » n'y apparaît pas) ; ni l'Apple TV ni les téléviseurs LG, où rien n'en parle.

- **Coupé au départ, retenu par ordinateur.** La première session avec un ordinateur part micro coupé. « Micro » (barre de session, tuile des menus à tuiles, réglage « Micro » de la rubrique Son) l'allume ou le coupe ; la session suivante avec cet ordinateur reprend le dernier choix. Rien n'est envoyé micro coupé.
- **Autorisation du système** : demandée la première fois qu'on l'allume, jamais avant. Refusée : « Micro » reste coupé, avis « KyberNow Link n'a pas accès au micro. Autorisez-le dans les Réglages. » / “KyberNow Link can't access the microphone. Allow it in Settings.” (Mac : « … dans Réglages Système. » / “… in System Settings.” ; Windows : « … dans les paramètres de confidentialité de Windows. » / “… in Windows privacy settings.” ; navigateur : « … dans le navigateur. » / “… in your browser.”).
- **Indicateur** : tant que le micro est envoyé, la puce « Micro » de la barre est allumée (dans sa partie toujours visible) ; dans les menus à tuiles et sur les apps sans barre permanente (iPhone, iPad, Android, Deck, salon), une petite icône de micro à côté de l'indicateur de la session, et le sous-titre de la tuile « Micro » : « Envoyé » / “On” ou « Coupé » / “Off”.
- **Ce que l'ordinateur ne prend pas** : « Micro » estompé ; à la souris, inactif avec la raison en infobulle ; au toucher et à la télécommande, il reste sélectionnable et montre la raison en avis. Les raisons : « Mettez à jour la Station pour envoyer le micro. » / “Update the Station to send your microphone.” ; « L'ordinateur n'a pas de micro virtuel : voyez Admin › Dépannage › Réglages avancés. » / “The computer has no virtual microphone: see Admin › Troubleshooting › Advanced settings.” ; « L'hôte ne laisse pas les invités parler. » / “The host isn't letting guests speak.” ; « Cet ordinateur ne reçoit pas le micro. » / “This computer can't receive the microphone.”. Le micro est proposé à chaque session d'une app qui en a un, même coupé (rien ne part) : l'ordinateur répond dès le début, et « Micro » est estompé avec sa raison avant même qu'on l'allume ; l'allumer en session ne relance rien. Allumé avant la réponse de l'ordinateur (au tout début d'une session seulement : il répond dès l'arrivée de l'app) : la puce « Micro » est allumée, sans autre texte, et la tuile dit « Envoi… » / “Connecting…” jusqu'à la réponse ; puis « Envoyé », ou la raison du refus. Rien n'est dit si la réponse est déjà là.
- **Avis bref à l'allumage** : « Micro envoyé à {nom}. » / “Microphone sent to {name}.” ; à la coupure, rien (la puce suffit).
- **Sur l'ordinateur** : pendant l'envoi, le micro virtuel est le micro par défaut (« Micro KyberNow » sur Mac et Linux, « CABLE Output » sur Windows) ; l'app de l'appel le prend si elle suit le micro du système, sinon on l'y choisit. Le précédent revient à la fin.

**Réglages de l'app** (« Micro », sous « Son » quand l'app en a une) :

| Élément | Français | English |
|---|---|---|
| Micro | « Celui du système » (proposé), puis les micros de l'appareil par leur nom ; un micro choisi débranché : celui du système, sans le perdre (il revient quand on le rebranche) | “Microphone”: “System default”, then the device's microphones |
| Écho et bruit | interrupteur « Réduire l'écho et le bruit », allumé ; aide « Le traitement voix de l'appareil retire le son de l'ordinateur et le bruit autour de vous. Coupez-le pour un micro de studio. » | “Reduce echo and noise”; “The device's voice processing removes the computer's sound and the noise around you. Turn it off for a studio microphone.” |

**Admin › Image et son** (Station), carte « Micro virtuel » : « Micro virtuel » / “Virtual microphone” : Windows : « VB-CABLE est installé : le micro de vos appareils arrive dans « CABLE Output ». » / “VB-CABLE is installed: your devices' microphone arrives in “CABLE Output”.”, ou « VB-CABLE n'est pas installé. » avec « Installer VB-CABLE » / “Install VB-CABLE” ; dessous, toujours : « VB-CABLE, de VB-Audio Software, est offert en donationware : vb-cable.com. » / “VB-CABLE, by VB-Audio Software, is donationware: vb-cable.com.” ; Mac : « Le micro de vos appareils arrive dans « Micro KyberNow ». » / “Your devices' microphone arrives in “Micro KyberNow”.” ; Linux : la même phrase.

## Partage (KyberNow Share)

Contrat : [kybernow-share.md](kybernow-share.md), et [relais.md](relais.md) hors de chez soi. Toutes les apps Link et le client web, mêmes textes partout.

**L'hôte, dans sa session** : « Partager » / “Share” dans la barre (présenté comme les autres menus de la barre de l'app, icône de partage). Il ouvre un panneau :

| Élément | Français | English |
|---|---|---|
| Titre | « Partager {nom} » (l'ordinateur) | “Share {name}” |
| Code | « 123 456 » (six chiffres, groupés par trois) | |
| Code, QR code | étiquette « Code » ; QR code du lien des apps (`link`, `kybernow://join…`), libellé accessible « QR code du partage » | “Code”; “QR code for the share” |
| Lien | « Copier le lien » : copie l'adresse du client web (`web`) ; puis « Lien copié. », ou « Copie impossible : sélectionnez le lien à la main. » avec l'adresse à sélectionner ; pas de copie sans presse-papiers utile (Apple TV, téléviseurs, salon) | “Copy link”; “Link copied.”; “Could not copy: select the link by hand.” |
| Aide | « Sur le même réseau : « Rejoindre avec un code » dans KyberNow Link, ou ce lien dans un navigateur. » | “On the same network: “Join with a code” in KyberNow Link, or this link in a browser.” |
| Aide, relais joint (`relay.state` `joined`) | « Sur le même réseau ou ailleurs : « Rejoindre avec un code » dans KyberNow Link, ou ce lien dans un navigateur. Hors de chez vous, vous acceptez chaque invité. » ; « Copier le lien » copie alors le lien du relais | “On the same network or elsewhere: “Join with a code” in KyberNow Link, or this link in a browser. Away from home, you accept each guest.” |
| Lien du relais en préparation (`relay.state` `connecting` : connexion au relais ou code pas encore réservé), sous l'aide du même réseau | « Préparation du lien hors de chez vous… » avec un indicateur d'attente ; « Copier le lien » inactif jusqu'au lien du relais (10 s au plus, puis il copie le lien du réseau) ; le QR code attend aussi | “Getting the away-from-home link ready…” |
| Relais injoignable (`relay.state` `unreachable`), sous l'aide du même réseau | « Pas encore joignable hors de chez vous. » | “Not reachable away from home yet.” |
| Demandes (invités venus par le relais, `pending`), au-dessus des invités, seulement s'il y en a | titre « Demandes » ; « {prénom} demande à rejoindre », dessous « {app} · hors de chez vous » ; boutons « Accepter » et « Refuser » ; « Accepter » inactif quand les quatre places sont prises ; une demande qui arrive pendant la session : avis bref « {prénom} demande à rejoindre. » (le choisir ouvre le panneau) ; sous-titre de la tuile « Partager » des menus à tuiles : « 1 demande · 2 invités » (les demandes d'abord) | “Requests”; “{name} wants to join”, below “{app} · away from home”; “Accept” and “Decline”; notice “{name} wants to join.”; tile “1 request · 2 guests” |
| Liste | titre « Invités » ; aucun : « Personne pour l'instant. » | “Guests”; “Nobody yet.” |
| Un invité | « {prénom} · Spectateur » (aucun droit), « {prénom} · Joueur » (manettes), « {prénom} · Clavier et souris », « {prénom} · Joueur, clavier et souris » ; dessous, son app, sa qualité d'image si elle n'est pas celle de l'hôte (« 1080p · 60 Hz ») et « depuis {durée} » | “{name} · Spectator”, “{name} · Player”, “{name} · Keyboard and mouse”, “{name} · Player, keyboard and mouse”; “for {duration}” |
| Un invité venu par le relais (`via` `relay`) | « hors de chez vous » après son app : « iPhone ou iPad · hors de chez vous · depuis 3 min » | “away from home”: “iPhone or iPad · away from home · for 3 min” |
| App d'un invité (`app`) | Mac, Windows, Linux, « iPhone ou iPad », Apple TV, Android, « Téléviseur LG », « Navigateur » | Mac, Windows, Linux, “iPhone or iPad”, Apple TV, Android, “LG TV”, “Browser” |
| Durée (`since`, secondes Unix de la Station) | « moins d'une minute », « 3 min », « 1 h 12 » ; jamais négative (horloges décalées) | “under a minute”, “3 min”, “1 h 12” |
| Actions sur un invité | deux droits indépendants, chacun donné ou repris sans toucher à l'autre : « Donner les manettes » / « Reprendre les manettes » ; « Donner le clavier et la souris » / « Reprendre le clavier et la souris » ; puis « Retirer » | “Give controllers”; “Take back controllers”; “Give keyboard and mouse”; “Take back keyboard and mouse”; “Remove” |
| Micro des invités | interrupteur « Laisser les invités parler », coupé à chaque nouveau partage ; aide « Leur micro arrive sur l'ordinateur, pour un jeu ou un appel. » ; le changer vaut tout de suite pour les invités déjà là (voir « Micro ») | “Let guests speak”; “Their microphone reaches the computer, for a game or a call.” |
| Code changé | « Nouveau code » (les invités déjà là restent) | “New code” |
| Fin | « Arrêter le partage » (tout le monde sort) | “Stop sharing” |
| Limite | « Quatre invités au plus. », seulement quand les quatre places sont prises | “Four guests at most.” |
| Station trop ancienne | « Le partage demande KyberNow Station 0.8.0 ou plus récente. » | “Sharing needs KyberNow Station 0.8.0 or later.” |
| Partage coupé sur l'ordinateur | « Le partage est coupé sur cet ordinateur (Admin › Accès). » | “Sharing is turned off on this computer (Admin › Access).” |

Partage impossible (Station trop ancienne, partage coupé) : « Partager » estompé ; à la souris, inactif avec la raison en infobulle ; au toucher et à la télécommande, il reste sélectionnable et ouvre le panneau réduit à la raison.

Un partage ouvert se voit dans la barre (pastille « 2 invités » / “2 guests”, à partir d'un invité, jamais « 0 invité » ; elle rouvre le panneau), dans sa partie toujours visible. Les demandes ont leur pastille, à côté de celle des invités : « 1 demande », « 2 demandes » (“1 request”, “2 requests”), seulement quand il y en a ; elle rouvre aussi le panneau. Une demande ne compte pas dans les invités tant qu'elle n'est pas acceptée. Dans les menus à tuiles (Apple TV, téléviseurs, salon, Deck, Android TV), le sous-titre de la tuile « Partager » est le nombre d'invités dès qu'il y en a un, sinon le code (« 123 456 ») quand le partage est ouvert, sinon « Code et QR code » / “Code and QR code”. Fermer la session arrête le partage.

**Le PC lui-même** (KyberNow Station : menu de l'icône près de l'horloge, et accueil d'Admin) : « Partager un écran… » / “Share a screen…”, puis le choix de l'écran (« Écran 1 — 3840 × 2160 », l'écran principal d'abord) ; le même panneau (code, lien, invités, actions), titré « Partage de l'écran 1 » / “Sharing display 1”. Le PC reste utilisable normalement ; aucun écran virtuel, aucun écran éteint.

**Refus de la Station** (Admin, icône, et `error` des routes de l'hôte) : « {nom} est en session : le partage se lance depuis cet appareil. » / “{name} is in a session: share from that device.” ; « Une connexion est en cours sur cet ordinateur : partagez un écran une fois qu'elle est finie. » / “A connection is in progress on this computer: share a screen once it has ended.” ; « Cet écran n'est plus branché. » / “This display is no longer connected.” ; « Cet invité n'est plus dans le partage. » / “This guest is no longer in the share.” ; « Seul l'appareil en session peut partager cet ordinateur. » / “Only the device in a session can share this computer.” ; « Aucun partage en cours. » / “No share in progress.” ; redémarrage ou mise à jour pendant un partage : « Un partage est en cours avec {prénoms} : le redémarrage l'arrêtera » / “A share is in progress with {names}: restarting will stop it” (« l'installation l'arrêtera » / “installing will stop it”).

**Panneau de la Station** (Admin : accueil et Accès ; panneau de l'icône), en plus des textes ci-dessus :

| Élément | Français | English |
|---|---|---|
| Aide de la carte (Admin) | « Montrez un écran de cet ordinateur à quelqu'un sur votre réseau : il le voit, entend le son, et peut jouer si vous le laissez. Vous continuez d'utiliser l'ordinateur normalement. » | “Show one of this computer's screens to someone on your network: they see it, hear the sound, and can play if you let them. You keep using the computer as usual.” |
| Choix de l'écran | « Choisissez l'écran à partager. » ; « Recherche des écrans… » ; « Annuler » | “Choose the screen to share.”; “Looking for screens…”; “Cancel” |
| Partage d'un appareil | « Ouvert depuis la session de {nom}. » | “Opened from {name}'s session.” |
| Partage ouvert pour regarder (droit « Regarder » d'un compte, [comptes.md](comptes.md)) | « Ouvert pour {prénom}, qui regarde avec son compte. » à la place du code, du lien, du QR code et de leur aide ; ni « Nouveau code » ni demande ; la liste des invités et « Arrêter le partage » comme d'habitude ; il se ferme seul quand son dernier invité part. « Partager » (hôte) ou « Partager un écran… » (PC) sur ce partage le rend ordinaire : le code revient | “Opened for {name}, who is watching with their account.” |
| Liste | « Participants » quand l'hôte y figure ; « {nom} · Hôte » | “Participants”; “{name} · Host” |
| Arrêté | « Partage arrêté. » | “Sharing stopped.” |
| En-tête d'Admin, haut du panneau | « Partage en cours · {n} invités » ; « Partage en cours » | “Sharing · {n} guests”; “Sharing” |
| Icône, ligne d'état | « Partage de l'écran {n} · {n} invités » ; avec des demandes : « … · 1 demande » (aussi en haut de son panneau) | “Sharing display {n} · {n} guests”; “… · 1 request” |
| Icône, demande | une nouvelle demande d'un partage lancé depuis le PC ouvre le panneau sur le partage, une fois par demande (pas pour le partage d'un appareil, dont l'écran est celui de la session) | — |
| Icône, confirmations | « Un partage est en cours avec {prénoms} : arrêter la Station le coupera. Arrêter la Station ? » ; « … : le redémarrage l'arrêtera. Redémarrer la Station ? » ; en quittant : « Un partage est en cours avec {prénoms}. La Station peut rester en marche : le partage continue, et vous pourrez rouvrir l'icône depuis le menu Démarrer. » | “A share is in progress with {names}: stopping the Station will end it. Stop the Station?”; “… restarting will stop it. Restart the Station?”; “A share is in progress with {names}. The Station can keep running: the share goes on, and you can reopen the tray icon from the Start menu.” |
| Icône, échec | « Admin n'a pas pu changer le partage ({erreur}). » | “Admin could not change the share ({error}).” |

**L'invité** :

| Élément | Français | English |
|---|---|---|
| Accueil, à côté de « Ajouter un ordinateur » | « Rejoindre avec un code » | “Join with a code” |
| Écran | titre « Rejoindre avec un code » ; aide « Le code d'un partage, d'un prêt ou d'une invitation. » ; « Votre prénom » (proposé : le nom de l'appareil, retenu) ; bouton « Rejoindre » | “Join with a code”; “The code of a share, a loan or an invitation.”; “Your name”; “Join” |
| Avec un appareil photo (iPhone, iPad, téléphones et tablettes Android) | en haut de l'écran, le choix « Code » / « QR code » ; un QR code de partage lu dans « Ajouter un ordinateur › QR code » mène aussi ici | “Code” / “QR code” |
| Lien | `kybernow://join…` (et le QR code) ouvre cet écran, code et ordinateur remplis ; rien ne part avant « Rejoindre » ; lien illisible : « Ce lien de partage est illisible. » | “This share link cannot be read.” |
| Code incomplet | « Le code a six chiffres. » | “The code has six digits.” |
| Caméra | refusée : « KyberNow Link n'a pas accès à la caméra. Autorisez-la dans les Réglages, ou tapez le code. » ; absente : « Pas de caméra disponible sur cet appareil. Tapez le code. » | “KyberNow Link can't access the camera. Allow it in Settings, or type the code.”; “No camera available on this device. Type the code.” |
| Recherche | « Recherche du partage… » : le code ne part qu'à la Station qui l'a créé ([relais.md](relais.md#rejoindre-avec-un-code)) | “Looking for the share…” |
| Code inconnu | « Aucun partage avec ce code. Demandez-en un nouveau, ou ouvrez le lien ou le QR code de la personne qui vous invite. » | “No share with this code. Ask for a new one, or open the link or QR code from the person inviting you.” |
| Complet | « Ce partage est complet (quatre invités au plus). » | “This share is full (four guests at most).” |
| Trop d'essais (10 par minute) | « Trop d'essais de code : réessayez dans une minute. » | “Too many code attempts: try again in a minute.” |
| Format illisible (seulement si l'appareil ne lit aucun format possible ; sinon il reçoit une image qu'il lit) | « Cet appareil ne lit pas l'image de cet ordinateur ({format}). » | “This device cannot play this computer's picture ({format}).” |
| Partage indisponible (la Station ne peut pas signer le jeton de Kyber, passager) | « Le partage n'est pas disponible pour le moment : réessayez dans un instant. » | “Sharing is not available right now: try again in a moment.” |
| Connexion | les étapes de la connexion, titrées « Invité sur {nom} » | “Guest on {name}” |
| Barre (réduite) | ce qui ne touche que l'appareil (latence et statistiques, son, plein écran s'il existe, « Qualité de l'image ») ; « Spectateur » (aucun droit) ou « Joueur » (un droit au moins) ; « Quitter le partage » ; la manette seulement avec les manettes ; clavier, souris et menu des touches seulement avec le clavier et la souris ; ni profil, ni réglages de l'ordinateur, ni « Ordinateurs », ni presse-papiers | “Spectator” or “Player”; “Leave” |
| Qualité de l'image | à l'écran « Rejoindre » (sous le prénom) et dans la barre : « Qualité de l'image » : « Auto » (proposé), « Comme l'hôte », « 4K · 60 Hz », « 1080p · 60 Hz », « 720p · 30 Hz » ; retenue pour la fois suivante ; la changer en cours de session relance l'image de l'invité seulement (étapes « Premières images »), jamais celle de l'hôte. « Auto » : la définition et la fréquence au plus celles de l'écran de l'appareil et de ce que son décodeur suit (et 60 Hz au plus dans un navigateur) ; quand c'est l'image de l'hôte, il la partage. L'hôte passe toujours en premier : l'image d'un invité n'est jamais au-dessus de celle de l'hôte (définition, fréquence, débit, 4:4:4 ; « Comme l'hôte » ou plus : celle de l'hôte), et rien de ce que fait un invité ne change l'écran de l'ordinateur ni l'image de l'hôte. Dans la barre, à la place du profil de l'hôte : une puce (une tuile qui ouvre un panneau dans les menus à tuiles) qui montre la qualité reçue (« 1080p · 60 Hz »), ou le choix tant que la Station ne la connaît pas (« Auto ») ; les cinq choix, la qualité reçue à côté de celui qui est coché. Dans le panneau de l'hôte, sous l'invité : « {app} · {qualité} · depuis {durée} », seulement pour une image à part dont la taille est connue | “Picture quality”: “Auto”, “Same as host”, “4K · 60 Hz”, “1080p · 60 Hz”, “720p · 30 Hz” |
| Image ajustée par la Station (avis bref) | en retard sur l'image de l'hôte, l'invité passe seul sur une image plus légère : « Image allégée pour suivre. » (le même avis quand le décodeur de l'appareil ne suit pas et que l'app repasse d'elle-même en 720p30) ; plus d'image à part possible (deux au plus, une sur une carte Intel ; trois et deux pour un partage lancé depuis le PC ; les invités de même qualité partagent la leur) : « L'ordinateur ne peut pas faire une image de plus : vous recevez {qualité}. » (l'image ouverte la plus proche, plus légère) | “Picture lightened to keep up.”; “The computer can't make another picture: you get {quality}.” |
| Droits changés | « Vous pouvez jouer à la manette. » ; « Les manettes sont reprises. » ; « Vous avez le clavier et la souris. » ; « Le clavier et la souris sont repris. » ; plus aucun droit : « Vous regardez de nouveau. » à la place de l'avis de reprise ; les deux droits changés d'un coup : un seul avis, le droit donné avant le droit repris, les manettes avant le clavier et la souris (avis bref) | “You can play with a controller.”; “The controllers were taken back.”; “You have the keyboard and mouse.”; “The keyboard and mouse were taken back.”; “You are watching again.” |
| Fin | « {hôte} a arrêté le partage. » ; « {hôte} vous a retiré du partage. » ; sinon la raison d'un échec ; jamais « Reprendre la main » ; la reconnexion d'un invité propose « Quitter le partage » (pas « Se déconnecter ») | “{host} stopped sharing.”; “{host} removed you from the share.” |
| Attente, par le relais | « En attente de l'accord de l'hôte… », bouton « Annuler » (quitte la demande) ; le prénom de l'hôte et le nom de l'ordinateur ne sont connus qu'après l'accord : l'écran reste titré « Rejoindre un partage » | “Waiting for the host to accept…”, “Cancel” |
| Refusé | « L'hôte a refusé. » | “The host declined.” |
| Sans réponse (120 s) | « L'hôte n'a pas répondu. » | “The host did not answer.” |
| Code tapé, aucun relais ne répond (pas d'Internet) et aucun ordinateur déjà ajouté n'a ce code | « Impossible de vérifier ce code sans Internet. Ouvrez le lien ou le QR code de la personne qui vous invite, ou utilisez le code d'un ordinateur déjà ajouté. » | “This code can't be checked without the internet. Open the link or QR code from the person inviting you, or use the code of a computer you have already added.” |
| Relais muet | « Le relais ne répond pas. » | “The relay is not answering.” |
| Trop de demandes (trois attendent l'hôte) | « Trop de demandes en attente : réessayez dans un instant. » | “Too many requests waiting: try again in a moment.” |

{hôte} est le prénom de l'hôte (le nom de l'appareil de l'hôte), ou le nom de l'ordinateur pour un partage lancé depuis le PC. Un invité n'est pas ajouté aux ordinateurs de l'appareil.

**Client web** (navigateur) : le lien du partage (`https://<adresse>:<port>/link/?join=123456`, « Copier le lien » de l'hôte) ouvre « Rejoindre avec un code » **sans le mot de passe d'Admin**, avec le code déjà rempli (« 123 456 ») et le prénom proposé (« Chrome sur Mac », retenu pour la fois suivante) ; il faut cliquer « Rejoindre » (jamais de connexion toute seule). « Rejoindre avec un code » est aussi sur l'écran du mot de passe d'Admin et sur l'accueil du client web (à côté de « Réglages »), avec « Annuler » pour revenir ; le code se tape en six chiffres, groupés par trois à mesure. Le navigateur n'a qu'un ordinateur, celui qui sert la page : le code va à lui seul, sans recherche sur le réseau. Le format de l'image se vérifie une fois la Station répondue (le moteur de Kyber ne se charge qu'avec le cookie de l'invité) : le navigateur demande celui de l'hôte s'il le lit, sinon H.264 (image à part) ; il ne sort aussitôt du partage, en le disant, que s'il ne lit ni H.264 ni HEVC. « Qualité de l'image » : à « Rejoindre » et dans la barre (une puce « 1080p · 60 Hz » qui ouvre les cinq choix) ; « Auto » d'après l'écran (`screen × devicePixelRatio`), 60 Hz au plus, et ce que le décodeur du navigateur accepte à cette taille (sinon 3840 × 2160, puis 1920 × 1080, puis 1280 × 720) ; un changement trop rapproché (`429`) est refait après `Retry-After`, sans avis ; si la qualité n'a pas pu changer : « La qualité de l'image n'a pas pu changer : réessayez. ». Une erreur de décodage redemande une image clé au lieu de couper ; si elle revient, l'image repasse une fois en 720p30 (« Image allégée pour suivre. »), puis le texte d'échec habituel. Fin du partage : la carte de fin (« Session terminée », le texte de fin) n'a qu'un bouton, « Rejoindre avec un code » ; pas de « Se reconnecter ». Barre d'un invité : latence et statistiques, son, plein écran, « Spectateur » ou « Joueur », « Quitter le partage » ; avec « le clavier et la souris » : le mode de la souris et le menu « Touches » (en tactile : pavé, toucher direct, clavier) ; la puce des manettes seulement en joueur. Pas de profil, de réglages ni de presse-papiers.

**Fil d'Admin** : « {hôte} partage l'écran {n} » / “{host} is sharing display {n}” ; « {prénom} regarde votre écran » / “{name} is watching your screen” (en arrivant, ou plus aucun droit) ; « {prénom} joue avec vous » / “{name} is playing with you” (un droit donné) ; « {prénom} a quitté le partage » / “{name} left the share” (parti, retiré, ou sans nouvelles) ; « Partage arrêté » / “Sharing stopped” ; par le relais : « {prénom} demande à rejoindre (hors de chez vous) » / “{name} wants to join (away from home)”, « {prénom} : demande refusée » / “{name}: request declined”.

## Prêt de l'ordinateur (KyberNow Share)

Contrat : [pret.md](pret.md). Toutes les apps Link, le client web, Admin et l'icône près de l'horloge, mêmes textes partout. Le lanceur et l'écran du PC portent le logo KyberNow Share.

**L'hôte** : « Prêter l'ordinateur… » / “Lend the computer…” (barre de session des apps Link, menu de l'icône, accueil et page « Prêt » d'Admin). Il ouvre un panneau :

| Élément | Français | English |
|---|---|---|
| Titre | « Prêter {nom} » (l'ordinateur) | “Lend {name}” |
| Durée | « Durée » : « 1 heure », « 2 heures », « 4 heures », « Jusqu'à ce que je reprenne » (proposé : la « Durée proposée » d'Admin › Prêt, 2 heures au départ) | “Duration”: “1 hour”, “2 hours”, “4 hours”, “Until I take it back” |
| Compte Steam | « Compte Steam » : « Son compte Steam » (proposé), « Votre compte Steam » | “Steam account”: “Their Steam account”, “Your Steam account” |
| Bouton | « Créer un code » | “Create a code” |
| Code, lien, QR code | comme le partage (« 123 456 », « Copier le lien », QR code, lien du relais en préparation) ; dessous « Pour une séance, valable 24 h. » | as for sharing; “For one session, valid for 24 h.” |
| Aide | « Votre ami entre ce code avec « Rejoindre avec un code » dans KyberNow Link, ou ouvre ce lien dans un navigateur. » | “Your friend enters this code with “Join with a code” in KyberNow Link, or opens this link in a browser.” |
| Code créé depuis la session | « Votre session se fermera quand votre ami arrivera. » | “Your session will close when your friend arrives.” |
| Annuler | « Annuler le code » | “Cancel code” |
| Avertissement (une fois, et dans Admin), selon le système de la Station (`os` de `GET /api/stream/info`, le même test que « Face à une Station Mac ») | Windows : « Votre ami joue dans votre session Windows. Il ne voit ni votre bureau ni vos fenêtres, mais un jeu peut lire vos fichiers : prêtez à des amis de confiance. » ; Mac : « Votre ami joue dans votre session du Mac. » et la même suite ; Linux, ou système inconnu : « Votre ami joue dans votre session. » et la même suite | Windows: “Your friend plays in your Windows session. They see neither your desktop nor your windows, but a game can read your files: lend to friends you trust.”; Mac: “Your friend plays in your Mac session.” and the same ending; Linux, or unknown system: “Your friend plays in your session.” and the same ending |
| Prêt coupé dans Admin | « Le prêt est coupé dans Admin (page « Prêt »). » | “Lending is off in Admin (“Lending” page).” |
| Station trop ancienne | « Le prêt demande KyberNow Station 0.9.0 ou plus récente. » | “Lending needs KyberNow Station 0.9.0 or later.” |

**Les demandes** (ordinateur utilisé) : avis « {prénom} veut emprunter l'ordinateur. » / “{name} wants to borrow the computer.” avec « Accepter » / “Accept” et « Refuser » / “Decline” (notification de l'icône, barre de session, Admin) ; dessous « {app} · hors de chez vous » si l'ami passe par le relais. Accepter depuis sa session : « Votre session va se fermer. » / “Your session will close.” Créneau : « Créneau de {prénom} : l'ordinateur lui est prêté dans 2 min. » / “{name}'s time slot: the computer is lent to them in 2 min.”

**Pendant un prêt, chez l'hôte** :

| Élément | Français | English |
|---|---|---|
| État de l'ordinateur (accueil des apps Link, icône, Admin) | « Prêté à {prénom} » ; avec une fin : « Prêté à {prénom} jusqu'à 18 h » | “Lent to {name}”; “Lent to {name} until 6 PM” |
| Bouton principal | « Reprendre l'ordinateur » | “Take back the computer” |
| Préavis en cours | « Reprise dans 1:42 » et « Reprendre tout de suite » | “Taking back in 1:42”, “Take back now” |
| Écran du PC (cache) | logo KyberNow Share ; « Ordinateur prêté à {prénom} » ; « Jusqu'à 18 h » s'il y a une fin ; « Pour reprendre l'ordinateur, appuyez sur Entrée. » | “Computer lent to {name}”; “Until 6 PM”; “To take back the computer, press Enter.” |
| Écran du PC, après Entrée | « Reprendre l'ordinateur ? {prénom} a 2 minutes pour sauvegarder. » ; « Entrée : reprendre · Échap : annuler » | “Take back the computer? {name} has 2 minutes to save.”; “Enter: take back · Esc: cancel” |
| Écran du PC, préavis | « Reprise dans 1:42 · Entrée : tout de suite » | “Taking back in 1:42 · Enter: right now” |

**L'ami** :

| Élément | Français | English |
|---|---|---|
| Carte sur l'accueil | « Ordinateur de {hôte} » ; état « Disponible », « Occupé », « Prêté à quelqu'un d'autre », « Verrouillé », « Prêt coupé », « Hors ligne » ; avec un créneau : « Votre créneau : mercredi, 14 h – 18 h » ou « Votre créneau, jusqu'à 18 h » | “{host}'s computer”; “Available”, “In use”, “Lent to someone else”, “Locked”, “Lending off”, “Offline”; “Your time slot: Wednesday, 2 PM – 6 PM”, “Your time slot, until 6 PM” |
| Bouton principal | « Emprunter » ; occupé : « Demander à {hôte} » | “Borrow”; “Ask {host}” |
| Ajouter | « Ajouter un ordinateur » › « Avec un compte d'ami » : « Identifiant », « Mot de passe », « Retenir le mot de passe » ; lien d'invitation : « {hôte} vous prête son ordinateur. » et « Ajouter » | “Add a computer” › “With a friend account”: “Username”, “Password”, “Remember password”; “{host} is lending you their computer.”, “Add” |
| Attente de l'accord | « En attente de {hôte}… » et « Annuler » | “Waiting for {host}…”, “Cancel” |
| Préparation | étapes de la connexion, avec « Préparation de l'ordinateur » en première étape | “Preparing the computer” |
| Barre | « Prêté par {hôte} » ; « Encore 1 h 20 » ou « Jusqu'à ce que {hôte} reprenne » ; « Rendre l'ordinateur » (confirmation : « Rendre l'ordinateur à {hôte} ? ») ; latence et statistiques, son, plein écran, souris et touches, manettes ; pas de profil de la Station ni de presse-papiers | “Lent by {host}”; “1 h 20 left”, “Until {host} takes it back”; “Give back the computer” (“Give the computer back to {host}?”) |
| Lanceur | plein écran comme une console : l'art de l'app choisie en fond (fondu, zoom lent, voile, particules) ; logo KyberNow Share ; une tuile par app ; « Encore 1 h 20 » ; « Rendre l'ordinateur » | as in the bar |
| Lanceur, dernière partie (grande tuile en 16:9 en tête, focus en premier) | « Dernière partie » ; le nom et l'image du jeu ; « Reprendre {jeu} » | “Last played”; “Continue {game}” |
| Lanceur, au-dessus de la rangée (change avec le focus) | « Dernière partie » ou « App permise » ; le nom en grand ; une ligne : « Reprenez là où vous vous étiez arrêté. » ; Steam : « En Big Picture, avec votre compte Steam. » ou « En Big Picture, avec le compte Steam de {hôte}. » ; une autre app : « Fermez-la pour revenir au lanceur. » | “Last played” or “Allowed app”; “Pick up where you left off.”; “In Big Picture, with your Steam account.” or “In Big Picture, with {host}'s Steam account.”; “Close it to come back to the launcher.” |
| Lanceur, aides de la manette | « A Ouvrir », « B Retour », « ✥ Se déplacer » | “A Open”, “B Back”, “✥ Move” |
| Lanceur, temps | anneau du temps restant (ambre pendant le préavis, avec le décompte « 1:42 ») ; l'horloge « 16:40 » (aussi sur l'écran du PC) | “4:40 PM” |
| Lanceur, arrivée | les deux moitiés du logo se rejoignent ; « Préparation de l'ordinateur de {hôte} » (points qui sautent) jusqu'à l'image de l'ami, puis « Bonne partie, {prénom} » | “Getting {host}'s computer ready”; “Have a good game, {name}” |
| Lanceur, ouverture d'une app | l'art de l'app en grand ; « Ouverture de {app}… » (barre de chargement), puis « {app} est ouvert. Fermez-le pour revenir au lanceur. » jusqu'au retour du lanceur | “Opening {app}…”; “{app} is open. Close it to come back to the launcher.” |
| Lanceur, « Rendre l'ordinateur » | « Rendre l'ordinateur à {hôte} ? » ; « Vos jeux se ferment. Vous pourrez de nouveau l'emprunter plus tard. » ; « Annuler », « Rendre l'ordinateur » | “Give the computer back to {host}?”; “Your games will close. You can borrow it again later.”; “Cancel”, “Give back the computer” |
| Lanceur, fin | la fin (« Vous avez rendu l'ordinateur. », « {hôte} a repris l'ordinateur. », « Le prêt est terminé. », « Votre créneau est terminé. », « Le prêt s'est arrêté. »), puis « À bientôt, {prénom} » | “You gave back the computer.”, “{host} took back the computer.”, “The loan is over.”, “Your time slot is over.”, “The loan has stopped.”; “See you soon, {name}” |
| Préavis | « {hôte} reprend l'ordinateur dans 2 min : sauvegardez votre partie. » ; « Fin du prêt dans 2 min : sauvegardez votre partie. » ; « Votre créneau se termine dans 2 min : sauvegardez votre partie. » | “{host} is taking back the computer in 2 min: save your game.”; “The loan ends in 2 min: save your game.”; “Your time slot ends in 2 min: save your game.” |
| Fin | « {hôte} a repris l'ordinateur. » ; « Le prêt est terminé. » ; « Votre créneau est terminé. » ; carte de fin avec « Fermer » | “{host} took back the computer.”; “The loan is over.”; “Your time slot is over.”; “Close” |
| Refus | « {hôte} a refusé. » ; « {hôte} n'a pas répondu. » ; « Identifiant ou mot de passe refusé. » ; « Ce code ne sert plus. » ; « L'ordinateur est déjà prêté. » ; « L'ordinateur est verrouillé. » ; « Le prêt est coupé sur cet ordinateur. » | “{host} declined.”; “{host} didn't answer.”; “Username or password refused.”; “This code is no longer valid.”; “The computer is already lent.”; “The computer is locked.”; “Lending is off on this computer.” |
| Retour possible | fenêtre fermée ou réseau perdu : « Vous pouvez revenir pendant 15 min. » sur la carte de fin, avec « Revenir » | “You can come back for 15 min.”, “Come back” |

**Admin, page « Prêt »** / “Lending” : « Prêter l'ordinateur » / “Lend the computer” (interrupteur) ; « Apps permises » / “Allowed apps” (« Steam », « Ajouter une app » / “Add an app”) ; « Comptes d'amis » / “Friend accounts” (« Ajouter un ami » / “Add a friend”, « Prénom » / “First name”, « Identifiant » / “Username”, « Mot de passe » / “Password”, « Compte Steam proposé » / “Suggested Steam account”, « Créneaux » / “Time slots”, « Ajouter un créneau » / “Add a time slot”, « Lien d'invitation » / “Invitation link”, « Supprimer » / “Delete”) ; « Prêt en cours » / “Current loan”.

**Admin, page « Prêt », textes de la carte d'état, des onglets et de « Prêter maintenant »** :

| Élément | Français | English |
|---|---|---|
| En-tête | « Confiez l'ordinateur à un ami quand vous ne vous en servez pas. » | “Hand the computer to a friend while you're not using it.” |
| Prêt coupé | « Prêtez votre PC à un ami, en toute simplicité » ; « Un code pour une séance » ; « Vous donnez un code, votre ami joue le temps choisi depuis son appareil. » ; « Des comptes pour vos amis » ; « Ils empruntent avec leur identifiant quand le PC est libre, sinon ils vous demandent. » ; « Des créneaux » ; « Le mercredi après-midi pour Léa : elle emprunte sans vous demander. » ; « Votre ami joue dans votre session Windows, en mode console : il ne voit que les apps que vous choisissez. Un jeu peut tout de même lire vos fichiers : prêtez à des amis de confiance. » ; « Activer le prêt » | “Lend your PC to a friend, simply”; “A code for one session”; “You give a code, your friend plays for the time you chose, from their own device.”; “Accounts for your friends”; “They borrow with their username when the PC is free, otherwise they ask you.”; “Time slots”; “Wednesday afternoon for Léa: she borrows without asking you.”; “Your friend plays in your Windows session, in console mode: they only see the apps you choose. A game can still read your files: lend to friends you trust.”; “Turn lending on” |
| Carte d'état, libre | « Ordinateur libre » ; « Personne n'emprunte l'ordinateur » ; « Prêtez-le avec un code pour une séance, ou laissez vos amis emprunter avec leur compte. » ; « Prochain créneau : {name}, {day} à {time} » ; « Créneau de {name} en cours, jusqu'à {time} » ; « Prêter maintenant » | “Computer free”; “Nobody is borrowing the computer”; “Lend it with a code for one session, or let your friends borrow with their account.”; “Next time slot: {name}, {day} at {time}”; “{name}'s time slot is on, until {time}”; “Lend now” |
| Carte d'état, code | « Code en attente » ; « Votre ami peut entrer ce code » ; « Valable encore {time} » | “Code waiting”; “Your friend can enter this code”; “Valid for {time} more” |
| Carte d'état, demande (« {prénom} veut emprunter l'ordinateur. », « Refuser », « Accepter » existent déjà) | « Demande d'emprunt » ; « L'ordinateur est utilisé : la session en cours se fermera si vous acceptez. » ; « et 1 autre demande : {names} » ; « et {n} autres demandes : {names} » | “Borrow request”; “The computer is in use: the current session will close if you accept.”; “and 1 more request: {names}”; “and {n} more requests: {names}” |
| Carte d'état, créneau, préparation, fin | « Créneau » ; « Préparation » ; « Préparation de l'ordinateur pour {name} » ; « Fin du prêt » ; « L'ordinateur revient » | “Time slot”; “Preparing”; “Getting the computer ready for {name}”; “Loan ending”; “The computer is coming back” |
| Carte d'état, prêté | « Prêté » ; « Depuis {time} » ; « Connecté » ; « Code » ; « Compte d'ami » ; « Créneau » | “Lent”; “Since {time}”; “Connected”; “Code”; “Friend account”; “Time slot” |
| Carte d'état, préavis (« Reprise dans 1:42 », « Reprendre tout de suite » existent déjà) | « Reprise en cours » ; « Fin du prêt » ; « Fin du prêt dans {time} » ; « {name} a été prévenu : il sauvegarde sa partie. » | “Taking back”; “Loan ending”; “The loan ends in {time}”; “{name} has been warned to save their game.” |
| Onglets | « Prêter » ; « Amis » ; « Réglages » | “Lend”; “Friends”; “Settings” |
| Onglet « Prêter » | « Cette semaine » ; « Les créneaux de vos amis. Pendant le sien, un ami emprunte sans vous demander. » ; « Gérer les créneaux » ; « Aucun créneau pour l'instant. » ; « Maintenant » ; « Derniers prêts » ; « Aucun prêt pour l'instant. » ; « Rendu par {name} » ; « Repris par vous » ; « Fin de la durée » ; « Fin du créneau » ; « Arrêté » | “This week”; “Your friends' time slots. During theirs, a friend borrows without asking you.”; “Manage time slots”; “No time slots yet.”; “Now”; “Recent loans”; “No loans yet.”; “Given back by {name}”; “Taken back by you”; “Time was up”; “End of the time slot”; “Stopped” |
| Onglet « Amis », panneau d'un ami | « Dernier prêt » ; « Nouvel ami » ; « Générer » ; « Votre ami le tape une fois dans son app, qui peut le retenir. » ; « Vous pouvez le changer à chaque demande. » ; « Créer le compte » | “Last loan”; “New friend”; “Generate”; “Your friend types it once in their app, which can remember it.”; “You can change it for each request.”; “Create account” |
| Onglet « Réglages » | « Réglages » ; « Votre prénom » ; « Vos amis lisent « {name} vous prête son ordinateur. » » ; « Prénom enregistré. » ; « Steam en Big Picture » ; « Une tuile Steam dans le lanceur, avec le compte choisi à chaque prêt. » ; « Votre session Windows » ; « Elle doit rester ouverte : tant que le prêt est activé, la Station empêche la veille et le verrouillage automatique. Vous la retrouvez ouverte à la fin de chaque prêt. » ; « Couper le prêt » ; « Plus aucun code ni compte d'ami ne fonctionne. Vos réglages sont gardés. » | “Settings”; “Your first name”; “Your friends read “{name} is lending you their computer.””; “First name saved.”; “Steam in Big Picture”; “A Steam tile in the launcher, with the account chosen for each loan.”; “Your Windows session”; “It must stay open: while lending is on, the Station keeps the computer from sleeping and locking on its own. You find it open at the end of each loan.”; “Turn lending off”; “No code or friend account works any more. Your settings are kept.” |
| « Prêter maintenant » (« Durée », « Compte Steam », « Créer un code » existent déjà) | « Prêter maintenant » ; « Il se connecte avec le sien ; vos comptes sont mis de côté. » ; « Il joue avec vos jeux et vos sauvegardes. » ; « Code pour une séance » ; « valable 24 h » ; « Terminé » | “Lend now”; “They sign in with theirs; your accounts are set aside.”; “They play with your games and saves.”; “Code for one session”; “valid 24 h”; “Done” |

**Textes de la Station** (Admin, icône, lanceur, client web ; à reprendre dans les apps quand elles en ont besoin) :

| Élément | Français | English |
|---|---|---|
| Temps restant (lanceur, barre) | « Encore {m} min » ; « Encore {h} h » ; « Encore moins d'une minute » | “{m} min left”; “{h} h left”; “Less than a minute left” |
| Heures | « 18 h », « 18 h 30 » | “6 PM”, “6:30 PM” |
| Lanceur | « Ouverture de {app}… » ; sans app : « Aucune app pour l'instant. » ; confirmation de « Rendre l'ordinateur » : « Annuler » | “Opening {app}…”; “No apps yet.”; “Cancel” |
| Menu de l'icône, pendant un préavis | « Prêté à {prénom} · Reprise dans 1:42 » | “Lent to {name} · Taking back in 1:42” |
| Panneau de l'icône | « Quand votre ami arrive, l'écran de ce PC est couvert et vos fenêtres sont réduites jusqu'à la fin du prêt. » ; QR code : « QR code du prêt » ; erreur : « Admin n'a pas pu changer le prêt ({error}). » | “When your friend arrives, this PC's screen is covered and your windows are minimized until the loan ends.”; “QR code for the loan”; “Admin could not change the loan ({error}).” |
| Accueil d'Admin (carte) | « Confiez l'ordinateur à un ami quand vous ne vous en servez pas : un code pour une séance, avec son lien et son QR code. » | “Hand the computer to a friend while you're not using it: a code for one session, with its link and QR code.” |
| Admin, navigation | « Prêt » ; « {n} demande(s) d'emprunt » ; « Demande d'emprunt » | “Lending”; “{n} borrow request(s)”; “Borrow request” |
| Page « Prêt », introduction | « Prêtez l'ordinateur à un ami quand vous ne vous en servez pas : il joue depuis son appareil, avec les apps que vous choisissez. À la fin, tout revient comme avant, et votre session Windows reste ouverte. » ; sous l'interrupteur : « Tant que le prêt est activé, la session Windows doit rester ouverte : la Station empêche la mise en veille et le verrouillage automatique. » | “Lend the computer to a friend while you're not using it: they play from their own device, with the apps you choose. Afterwards, everything goes back to how it was, and your Windows session stays open.”; “While lending is on, the Windows session must stay open: the Station keeps the computer from sleeping and locking on its own.” |
| Apps permises | « Ce que votre ami peut ouvrir depuis le lanceur. Le reste est bloqué. » ; Steam : « En Big Picture, avec le compte Steam choisi à chaque prêt. », « Steam n'est pas installé sur cet ordinateur. » ; « Retirer {app} » ; « Aucune autre app pour l'instant. » ; « Votre ami pourra l'ouvrir depuis le lanceur. Les apps et leurs icônes viennent du menu Démarrer de l'ordinateur. » ; « {app} est permise. », « {app} n'est plus permise. » | “What your friend can open from the launcher. Everything else is blocked.”; “In Big Picture, with the Steam account chosen for each loan.”, “Steam isn't installed on this computer.”; “Remove {app}”; “No other app yet.”; “Your friend can open it from the launcher. Apps and their icons come from the computer's Start menu.”; “{app} is allowed.”, “{app} is no longer allowed.” |
| Comptes d'amis | « Un compte par ami : il emprunte avec son identifiant et son mot de passe, sans code. » ; « 3 à 32 caractères : lettres minuscules, chiffres, point, tiret, trait bas. » ; « Laisser vide pour le garder » ; « 6 caractères au moins. » ; « Modifier », « Enregistrer », « Annuler » ; « Supprimer le compte de {prénom} ? Il ne pourra plus emprunter l'ordinateur. » ; « Compte de {prénom} enregistré. », « Compte de {prénom} supprimé. », « Aucun compte d'ami pour l'instant. » ; « dernier emprunt {il y a} », « jamais emprunté » | “One account per friend: they borrow with their username and password, no code needed.”; “3 to 32 characters: lowercase letters, digits, dot, hyphen, underscore.”; “Leave empty to keep it”; “At least 6 characters.”; “Edit”, “Save”, “Cancel”; “Delete {name}'s account? They will no longer be able to borrow the computer.”; “{name}'s account saved.”, “{name}'s account deleted.”, “No friend accounts yet.”; “last borrowed {ago}”, “never borrowed” |
| Créneaux | « Pendant son créneau, votre ami emprunte sans vous demander, et passe avant vous. » ; « Jours », « Début », « Fin » ; « Retirer le créneau » ; « Chaque créneau a au moins un jour, et finit après son début le même jour. » ; « {jours}, {début} – {fin} » ; « Sans créneau : il demande quand l'ordinateur est utilisé » | “During their time slot, your friend borrows without asking you, and goes before you.”; “Days”, “Start”, “End”; “Remove time slot”; “Each time slot has at least one day, and ends after it starts on the same day.”; “{days}, {start} – {end}”; “No time slot: they ask when the computer is in use” |
| Invitation | « Votre ami scanne ce QR code avec KyberNow Link, ou ouvre ce lien dans un navigateur. Il emprunte avec l'identifiant {identifiant} et son mot de passe. » ; « QR code de l'invitation de {prénom} » | “Your friend scans this QR code with KyberNow Link, or opens this link in a browser. They borrow with the username {login} and their password.”; “QR code of {name}'s invitation” |
| Prêt en cours, ami déconnecté | « déconnecté, peut revenir pendant 15 min » | “disconnected, can come back for 15 min” |
| Ami, client web | titre avant de connaître l'hôte : « Emprunter l'ordinateur » ; fin : « Vous avez rendu l'ordinateur. », « Le prêt s'est arrêté. » ; « Trop d'essais : réessayez dans une minute. » | “Borrow the computer”; “You gave back the computer.”, “The loan has stopped.”; “Too many attempts: try again in a minute.” |

**Textes des apps** (ajoutés à la réunion des apps) :

| Élément | Français | English |
|---|---|---|
| Barre de l'ami | « Se déconnecter » ferme la session sans rendre l'ordinateur (on peut revenir pendant 15 min) ; « Rendre l'ordinateur » le rend | “Disconnect”; “Give back the computer” |
| Ordinateur d'un ami, retirer | « Retirer cet ordinateur » ; confirmation « Retirer l'ordinateur de {hôte} de cet appareil ? » (élision : « d'Hugo ») | “Remove this computer”; “Remove {host}'s computer from this device?” |
| Lien d'invitation | avec le prénom (`name`) : « {hôte} vous prête son ordinateur. » ; sans (lien d'avant) : titre « Avec un compte d'ami » ; lien illisible : « Ce lien d'invitation est illisible. » | “{host} is lending you their computer.”; “With a friend account”; “This invitation link can't be read.” |
| Mot de passe pas retenu | sur la carte, à « Emprunter » : « Entrez votre mot de passe pour emprunter. » | “Enter your password to borrow.” |
| Prêt impossible (`lend.available` faux) | « Le prêt n'est pas possible sur cet ordinateur. » | “Lending isn't possible on this computer.” |
| Carte de fin | surtitre « KyberNow Share » | |
| Demande pendant un créneau | le texte du créneau, sans « Refuser » | |
| Code de prêt et relais | comme le partage : « Préparation du lien hors de chez vous… », « Copier le lien » et le QR code retenus 10 s au plus, puis « Pas encore joignable hors de chez vous. » (`code.relay`) | as for sharing |

**Fil d'Admin** : « Ordinateur prêté à {prénom} » / “Computer lent to {name}” ; « {prénom} a rendu l'ordinateur » / “{name} gave back the computer” ; « Vous avez repris l'ordinateur » / “You took back the computer” ; « {prénom} veut emprunter l'ordinateur » / “{name} wants to borrow the computer” ; « {prénom} : demande refusée » / “{name}: request declined”.

## Enregistrement de la session

Contrat : [enregistrement.md](enregistrement.md). Toutes les apps Link et le client web, mêmes textes partout ; les textes viennent du cœur (`recording`), le client web a les mêmes dans son catalogue. La Station écrit le fichier (image et son de l'ordinateur, sans réencodage) ; l'app ne fait que le demander et le montrer. Une Station qui n'enregistre pas (avant ce chantier) ne dit rien (`recording` absent du signe de vie) : ni bouton, ni pastille.

**Qui** : l'appareil en session de l'hôte, seul, et Admin. Un invité du partage le voit sans pouvoir l'arrêter ; l'ami qui emprunte ne voit rien (pas d'enregistrement pendant un prêt : un prêt qui commence l'arrête).

| Élément | Français | English |
|---|---|---|
| Barre de session (hôte), après « Prêter l'ordinateur… » | bouton « Enregistrer » (icône d'un rond plein) ; infobulle « Enregistrer la session sur l'ordinateur ({raccourci}) » | “Record”; “Record the session on the computer ({shortcut})” |
| Pendant l'enregistrement, même place, dans la partie toujours visible de la barre | pastille rouge (`--kn-bad`) « Enregistrement · 02:14 », le rond qui bat doucement (une pulsation par seconde, fixe quand le système demande moins d'animations) ; un clic l'arrête ; infobulle « Arrêter l'enregistrement ({raccourci}) » ; barre étroite : « 02:14 » seul | “Recording · 02:14”; “Stop recording ({shortcut})” |
| Raccourci | ⌃⌥⌘R sur Mac, Ctrl+Alt+Maj+R sur Windows et Linux : lance ou arrête | |
| Menus à tuiles (Apple TV, téléviseurs, salon, Deck, Android TV) | tuile « Enregistrer », sous-titre « Sur l'ordinateur » ; pendant : « Arrêter l'enregistrement », sous-titre « 02:14 », en rouge | “Record”, “On the computer”; “Stop recording”, “02:14” |
| Menu de l'icône (Mac, Windows), en session, après « Statistiques » | « Enregistrer la session » ; pendant : « Arrêter l'enregistrement (02:14) » | “Record the session”; “Stop recording (02:14)” |
| iPhone, iPad, Android (menu de la session) | comme la barre : « Enregistrer » ; pendant, la pastille rouge en haut de l'image, toujours visible, et « Arrêter l'enregistrement » dans le menu | |
| Avis bref, lancé (hôte) | « Enregistrement lancé sur l'ordinateur. » | “Recording started on the computer.” |
| Avis bref, arrêté (hôte) | « Enregistrement terminé : retrouvez-le dans Admin › Dépannage › Enregistrements. » | “Recording saved: find it in Admin › Troubleshooting › Recordings.” |
| Invité du partage, pastille | « Enregistrement » rouge, le même rond, sans action ; infobulle « {nom} enregistre la session. » ; tuile inactive dans les menus à tuiles | “Recording”; “{name} is recording the session.” |
| Invité, avis bref (au lancement, ou en arrivant dans une session enregistrée) | « {nom} enregistre la session. » ; à l'arrêt : « L'enregistrement est arrêté. » | “{name} is recording the session.”; “Recording stopped.” |
| Enregistrement coupé dans Admin | bouton estompé ; à la souris, inactif avec la raison en infobulle ; au toucher et à la télécommande, sélectionnable, il donne la raison en avis : « L'enregistrement est coupé sur cet ordinateur (Admin › Dépannage › Enregistrements). » | “Recording is turned off on this computer (Admin › Troubleshooting › Recordings).” |
| Refus au lancement (avis bref) | PyroWave ou AV1 : « PyroWave et AV1 ne s'enregistrent pas : passez en HEVC ou H.264. » ; disque : « Moins de 2 Go libres sur l'ordinateur : impossible d'enregistrer. » ; dossier : « Le dossier des enregistrements est inaccessible (Admin › Dépannage › Enregistrements). » ; pendant un prêt : « {prénom} utilise l'ordinateur. » ; autre : « L'enregistrement n'a pas pu commencer. » | “PyroWave and AV1 can't be recorded: switch to HEVC or H.264.”; “Less than 2 GB free on the computer: can't record.”; “The recordings folder can't be reached (Admin › Troubleshooting › Recordings).”; “{name} is using the computer.”; “Recording could not start.” |
| Arrêt de lui-même (avis bref, hôte) | disque plein : « L'enregistrement s'est arrêté : le disque de l'ordinateur est plein. » ; profil passé en PyroWave ou AV1 : « L'enregistrement s'est arrêté : PyroWave et AV1 ne s'enregistrent pas. » ; un prêt commence : rien (la session se ferme) | “Recording stopped: the computer's disk is full.”; “Recording stopped: PyroWave and AV1 can't be recorded.” |

Le temps (« 02:14 », puis « 1:02:14 » au-delà d'une heure) part de `started_at` de la Station, pas de l'appareil : tous les appareils montrent le même. La pastille se met à jour chaque seconde, barre fermée comprise. Fermer la session arrête l'enregistrement (la Station le ferme quand l'hôte part). Plusieurs écrans : seul l'écran principal est enregistré ; rien ne change dans les textes. Windows : barre fermée, la pastille ne se voit pas (la barre y est une fenêtre à part) ; le menu de l'icône donne le temps. Client web : sa barre se cache entièrement, une petite pastille rouge sans action reste dans le coin haut gauche. Android TV : la pastille rouge reste aussi en haut de l'image, en plus de la tuile.

**Admin** (page « Enregistrements » / “Recordings”) :

| Élément | Français | English |
|---|---|---|
| Interrupteur | « Permettre l'enregistrement des sessions », allumé par défaut ; aide « L'appareil en session peut enregistrer l'image et le son dans un fichier sur cet ordinateur. Tout le monde dans la session le voit. » | “Allow session recording”; “The device in a session can record the picture and sound into a file on this computer. Everyone in the session sees it.” |
| Dossier | « Dossier » et le chemin ; « Modifier » ouvre un champ (« Enregistrer », « Annuler », « Dossier par défaut ») ; dessous « {n} Go libres » | “Folder”; “Change”; “Save”, “Cancel”, “Default folder”; “{n} GB free” |
| Durée | « Garder » : « 7 jours », « 30 jours » (par défaut), « 90 jours », « Toujours » ; aide « Les enregistrements plus anciens sont effacés. » | “Keep”: “7 days”, “30 days”, “90 days”, “Forever”; “Older recordings are deleted.” |
| Pendant une session | « Enregistrer la session de {appareil} » ; pendant : la pastille et « Arrêter l'enregistrement » | “Record {device}'s session”; “Stop recording” |
| Liste | titre « Fichiers » ; aucun : « Aucun enregistrement. » ; chaque fichier : la date et l'heure (« 26 nov. 2026 · 14:32 »), la durée et la taille (« 12 min · 1,4 Go ») ; « En cours » pour celui qui s'écrit ; « Lire » (lecteur dans la page), « Télécharger », « Supprimer », confirmé par « Supprimer cet enregistrement ? Il ne pourra pas être récupéré. » | “Files”; “No recordings.”; “In progress”; “Play”, “Download”, “Delete”; “Delete this recording? It can't be recovered.” |
| Formats d'Admin | durée « 40 s », « 12 min », « 1 h 05 » ; taille « 820 Mo », « 1,4 Go » ; lecteur : « Fermer » ; onglet du téléphone : « Vidéos » (« Enregistrements » ne tient pas) | “40 s”, “12 min”, “1 h 05”; “820 MB”, “1.4 GB”; “Close”; phone tab “Videos” |
| Fil d'Admin | « {appareil} enregistre la session », « Enregistrement terminé ({durée}) », « Enregistrement arrêté : disque plein » | “{device} is recording the session”, “Recording saved ({duration})”, “Recording stopped: disk full” |

## Invitations

Contrat : [invitations.md](invitations.md). Toutes les apps Link et Admin, mêmes textes partout ; le client web n'a qu'une phrase.

| Élément | Français | English |
|---|---|---|
| Code d'invitation reconnu (« Rejoindre avec un code », lien, QR code) | écran ou feuille titré « Ajouter {ordinateur} » (sans nom : « Ajouter l'ordinateur ») ; texte « Cette invitation ajoute l'ordinateur à vos appareils. Entrez le mot de passe donné avec le code. » | sheet titled “Add {computer}” (no name: “Add the computer”); text “This invitation adds the computer to your devices. Enter the password given with the code.” |
| Champ | « Mot de passe », exemple grisé `xxxx-xxxx-xxxx`, **masqué** (des points) avec un bouton « Afficher » / « Masquer » à droite du champ ; ni correction ni majuscule automatiques ; le clavier de la télécommande suffit (tirets et espaces facultatifs) | “Password”, placeholder `xxxx-xxxx-xxxx`, **masked** (dots) with a “Show” / “Hide” button at the field's right; no autocorrect or autocapitalization; the remote's keyboard is enough (dashes and spaces optional) |
| Boutons | « Ajouter l'ordinateur » (inactif tant que le champ est vide) ; « Annuler » | “Add the computer”; “Cancel” |
| Pendant l'appel | « Ajout de {ordinateur}… » avec un indicateur d'attente | “Adding {computer}…” |
| Réussite | l'ordinateur apparaît sur l'accueil, sélectionné ; avis bref « {ordinateur} est ajouté. » ; un ordinateur déjà sur l'accueil (même empreinte d'Admin) prend le nouvel accès au lieu d'être ajouté deux fois | the computer appears on the home screen, selected; brief notice “{computer} has been added.”; a computer already on the home screen (same Admin fingerprint) takes the new access instead of being added twice |
| Refus, sous le champ | « Mot de passe refusé. » ; « Ce code ne sert plus. » ; « Cette invitation a déjà ajouté tous ses appareils. » ; « Trop d'essais : réessayez dans {n} min. » ; accès coupé : « {ordinateur} n'est pas joignable hors de chez vous (accès coupé dans Admin). » ; le reste : le texte de l'erreur du cœur | “Password refused.”; “This code is no longer valid.”; “This invitation has already added all its devices.”; “Too many attempts: try again in {n} min.”; access off: “{computer} cannot be reached away from home (access turned off in Admin).”; otherwise: the core's error text |
| Client web | « Ce code sert à ajouter l'ordinateur dans l'app KyberNow Link. » | “This code adds the computer in the KyberNow Link app.” |
| Admin, section (Accès) | « Invitations », aide « Une invitation ajoute un appareil de loin, sans que vous ayez à l'accepter : un code et un mot de passe, valables quelques jours. » ; aucune : « Aucune invitation. » | “Invitations”, help “An invitation adds a device from afar, without you having to accept it: a code and a password, valid for a few days.”; none: “No invitations.” |
| Admin, créer | « Inviter un appareil… » ; « Nom » (exemple « App Review ») ; « Durée » : « 1 jour », « 7 jours », « 30 jours » ; sous la durée « L'invitation et les appareils qu'elle ajoute tombent à la fin de cette durée. » ; « Annuler », « Créer l'invitation » ; deux déjà : bouton inactif, « Deux invitations au plus. » | “Invite a device…”; “Name” (e.g. “App Review”); “Duration”: “1 day”, “7 days”, “30 days”; under the duration “The invitation and the devices it adds expire at the end of this period.”; “Cancel”, “Create the invitation”; two already: “Two invitations at most.” |
| Admin, invitation créée | « Code » (« 123 456 ») ; « Mot de passe » avec « Copier » (puis « Copié. ») ; « Notez-le maintenant : il ne sera plus montré. » ; « Valable jusqu'au {date} » ; QR code du lien des apps, libellé « QR code de l'invitation » ; aide « Dans KyberNow Link : « Rejoindre avec un code », puis ce mot de passe. » ; accès activé : « Accès hors de chez vous est activé : l'appareil ajouté pourra se connecter de loin. » ; sans relais : « Sans relais, l'invitation ne marche que sur votre réseau. » ; bouton « Terminé » qui ferme la fenêtre | “Code”; “Password” with “Copy” (then “Copied.”); “Write it down now: it won't be shown again.”; “Valid until {date}”; QR code of the apps' link, “QR code for the invitation”; help “In KyberNow Link: “Join with a code”, then this password.”; “Access away from home is on: the added device can connect from afar.”; “Without a relay, the invitation only works on your network.” |
| Admin, liste | « {nom} » ; dessous « Code 123 456 · jusqu'au {date} · {n} / 5 appareils » et les noms des appareils ; « Nouveau mot de passe » ; « Supprimer », confirmé par « Supprimer l'invitation « {nom} » ? Les appareils qu'elle a ajoutés perdent leur accès. » | “{name}”; below “Code 123 456 · until {date} · {n} / 5 devices” and the devices' names; “New password”; “Delete”, confirmed by “Delete the invitation “{name}”? The devices it added lose their access.” |
| Admin, appareil ajouté par une invitation | « Invitation « {nom} » » sous son nom | “Invitation “{name}”” under its name |

## Comptes KyberNow

Contrat : [comptes.md](comptes.md) (lot 3) ; maquette : rangée « Apps Link » de https://claude.ai/artifact/RSTsS6BYAt9SN9GEMEgiuc. Toutes les apps Link ; les erreurs et les pastilles viennent du cœur (`account`), les autres textes des catalogues de chaque app. L'app ne crée ni ne supprime de compte (App Store, règle 5.1.1(v)) : elle renvoie à la page du compte.

| Élément | Français | English |
|---|---|---|
| Accueil sans ordinateur, titre | « Retrouvez vos ordinateurs » | “Find your computers” |
| Accueil sans ordinateur, texte | « Avec un compte KyberNow, vos ordinateurs et ceux qu'on vous a ouverts arrivent ici, où que vous soyez. » | “With a KyberNow account, your computers and the ones opened to you show up here, wherever you are.” |
| Bouton principal | « Connecter un compte » | “Connect an account” |
| Aide sous le bouton, fenêtre du système (iPhone, iPad, Mac, Windows, Linux de bureau, Android) | « La page du relais s'ouvre : mot de passe, passkey ou double authentification s'y font, jamais dans l'app. Pas encore de compte : « Créer un compte » sur cette page. » | “The relay's page opens: password, passkey or two-factor authentication happen there, never in the app. No account yet: “Create an account” on that page.” |
| Aide sous le bouton, code (Apple TV, Android TV, téléviseurs LG, salon, Deck) | « Un code s'affiche : vous l'approuvez depuis votre téléphone. » | “A code appears: you approve it from your phone.” |
| Séparateur, puis les boutons de toujours | « ou sans compte » ; « Ajouter un ordinateur », « Rejoindre avec un code » | “or without an account”; “Add a computer”, “Join with a code” |
| Fenêtre du système, pendant | « Connexion au compte… » | “Signing in…” |
| Fenêtre de connexion (retour du 03/12/2026 : « Retour à l'app » restait dans un onglet du navigateur) | la page du relais s'ouvre dans une fenêtre que l'app tient et referme **d'elle-même** au retour `kybernow://compte?…`, jamais dans un onglet du navigateur par défaut (la page de retour ne peut pas fermer un onglet qu'elle n'a pas ouvert). Apple : `ASWebAuthenticationSession`. Windows : une fenêtre WebView2 de l'app, titrée « Compte KyberNow · {relais} », sans rien garder une fois fermée ; le SSO d'un autre domaine s'y fait. Une **passkey** y fait passer la connexion au navigateur par défaut (WebAuthn n'est pas sûr dans WebView2 : Windows Hello n'y vient pas toujours), comme une connexion par **Google** (qui refuse les fenêtres intégrées) : la fenêtre se ferme, la page de connexion s'ouvre depuis le début dans le navigateur, et l'onglet de retour y reste. Fermer la fenêtre : comme « Annuler ». Même chemin pour « Connecter un compte », « Ajouter un compte » et « Changer de compte » ; « Créer un compte » et « Gérer le compte » restent dans le navigateur | “KyberNow account · {relay}” |
| Réussite | avis bref « Connecté à {compte}. » ({compte} : le nom, sinon l'e-mail) ; les ordinateurs du compte arrivent à l'accueil | brief notice “Signed in to {account}.” |
| « Annuler » dans la page du relais, fenêtre fermée | rien : l'accueil reste tel quel | nothing |
| Code, titre | « Connecter un compte KyberNow » | “Connect a KyberNow account” |
| Code, étapes | « Scannez le QR code avec votre téléphone, », « ou ouvrez {adresse} et entrez le code, », « puis touchez « Connecter ». » ({adresse} : `share.kybernow.app/tv`) | “Scan the QR code with your phone,”, “or open {address} and enter the code,”, “then tap “Connect”.” |
| Code, le code | « KQ7M-4XPA », en chasse fixe, gros ; QR code de la page avec le code, libellé « QR code de connexion » | “QR code to sign in” |
| Code, attente | indicateur, « En attente de votre téléphone… Le code change dans {n} min. » ; échu : un nouveau code s'affiche de lui-même | “Waiting for your phone… The code changes in {n} min.” |
| Code, relais | « Relais : {relais} » ; « Un autre relais… » ; « Retour » | “Relay: {relay}”; “Another relay…”; “Back” |
| Code refusé sur le téléphone | « Connexion refusée sur le téléphone. », et « Nouveau code » | “Sign-in declined on the phone.”, and “New code” |
| Autre relais | titre « Un autre relais » ; champ « Relais » (exemple `relais.exemple.org:9443`), aide « L'adresse du relais de votre compte, si ce n'est pas share.kybernow.app. » ; « Continuer », « Annuler » ; refus : « Adresse du relais illisible. », « Ce relais n'a pas de comptes KyberNow. », « Le relais ne répond pas. » ; **vérifié pendant la frappe** (450 ms après la dernière touche, `account::probe` du cœur, voir [relais-prive-et-sso.md](relais-prive-et-sso.md)) : sous le champ « Vérification… », puis « Relais joint · version {version} · comptes activés » (« Continuer » actif), « Relais joint · version {version} · sans comptes » avec l'aide « Ce relais n'a pas de comptes KyberNow. Vos ordinateurs s'en servent par leur Station (Admin › Hors de chez vous). », « Le relais ne répond pas. », « Ce n'est pas un relais KyberNow. », « Adresse du relais illisible. » (« Continuer » inactif) ; textes du cœur, mêmes partout ; le code des téléviseurs passe par la même vérification avant de s'afficher | “Another relay”; “Relay” (e.g. `relais.exemple.org:9443`), help “Your account's relay address, if it isn't share.kybernow.app.”; “Continue”, “Cancel”; “Unreadable relay address.”, “This relay has no KyberNow accounts.”, “The relay is not answering.”; checked while typing: “Checking…”, “Relay reached · version {version} · accounts on”, “Relay reached · version {version} · no accounts” with “This relay has no KyberNow accounts. Your computers use it through their Station (Admin › Away from home).”, “This isn't a KyberNow relay.” |
| Relais privé (appareils approuvés, [relais-prive-et-sso.md](relais-prive-et-sso.md), 3) | relais sans comptes mais à appareils approuvés (`approval` de la vérification) : sous l'aide, le bouton « Demander l'accès » (`account::request_access`) ; puis « En attente de l'accord du gestionnaire… Code de l'appareil : {code}. », relu toutes les 5 s pendant 10 minutes (`account::access_status`), « Accès accordé. » ou « Le gestionnaire de ce relais a refusé cet appareil. » ; textes du cœur. À la connexion par un tel relais : « Ce relais attend l'accord de son gestionnaire pour cet appareil. Code de l'appareil : {code}. », « Le gestionnaire de ce relais a refusé cet appareil. », et pour une app sans clé « Ce relais n'accepte que les appareils approuvés : mettez KyberNow Link à jour. » (textes du cœur, `RelayError`). Réglages de l'app › Comptes, en bas : « Code de cet appareil : {code} », aide « Pour un relais privé : son gestionnaire le compare avant d'accepter cet appareil. » | “Request access”; “Waiting for the manager's approval… Device code: {code}.”, “Access granted.”, “This relay's manager refused this device.”; “This relay is waiting for its manager's approval for this device. Device code: {code}.”, “This relay only accepts approved devices: update KyberNow Link.”; “Code of this device: {code}”, help “For a private relay: its manager compares it before accepting this device.” |
| Pastille d'origine (cartes et liste des ordinateurs, seulement quand un compte est connecté) | « Compte » ; avec des comptes sur plusieurs relais : « Compte · {relais} » ; un ordinateur d'une famille ou d'une équipe : son nom (« Les Lignes Claires ») ; ouvert par quelqu'un d'autre : « Ouvert par {prénom} » ; appairé sur cet appareil : « Appairé » | “Account”; “Account · {relay}”; the family's or team's name; “Opened by {name}”; “Paired” |
| Un ordinateur une fois | un ordinateur à la fois appairé et dans un compte (même empreinte d'Admin, ou même Station chez le relais) n'apparaît qu'une fois : l'appairé, avec la pastille du compte ; un ordinateur de deux comptes, une fois | a computer both paired and on an account shows once |
| Ordinateur du compte, état | comme les autres : « En ligne », « Hors ligne », « Hors de chez vous » ; « Se connecter » ouvre la session sans appairage, sur le réseau s'il y est, sinon par le relais | as for the others |
| Ordinateur du compte, refus | « Cet ordinateur n'est plus sur votre compte. » (il quitte l'accueil) ; le reste : le texte d'Admin (comptes coupés, appareil bloqué, droit manquant) | “This computer is no longer on your account.” |
| Droit « Regarder » seul (`view`, sans `session`) | la carte propose « Regarder » à la place de « Se connecter » ; avec les deux droits, « Regarder » est dans le menu de l'ordinateur ; contrat : [comptes.md](comptes.md), « Regarder, liens d'accès et groupes d'ordinateurs » | “Watch” instead of “Connect”; with both rights, “Watch” is in the computer's menu |
| Regarder, connexion | étapes de la connexion, titrées « Regarder {nom} » | “Watching {name}” |
| Regarder, barre | celle d'un invité du partage (« Spectateur », ou « Joueur » si l'hôte lui donne un droit) ; « Arrêter de regarder » à la place de « Quitter le partage » ; avec plusieurs écrans : « Écran » et la liste (« Écran 1 — 3840 × 2160 », l'écran principal d'abord), en changer relance l'image | the share guest's bar; “Stop watching” instead of “Leave the share”; several screens: “Screen” and the list (“Screen 1 — 3840 × 2160”) |
| Regarder, fin et refus | « {hôte} vous a retiré. » ; « {nom} est prêté en ce moment. » ; « Le partage est coupé sur cet ordinateur (Admin › Accès). » ; « Cette Station ne permet pas encore de regarder : mettez-la à jour. » ; le reste : le texte d'Admin | “{host} removed you.”; “{name} is lent right now.”; “Sharing is turned off on this computer (Admin › Access).”; “This Station can't be watched yet: update it.” |
| Session de l'appareil fermée (depuis la page du compte, nouveau mot de passe) | « Ce compte a été déconnecté de cet appareil : reconnectez-vous. » ; ses ordinateurs quittent l'accueil | “This account was signed out of this device: sign in again.” |
| Réglages de l'app, section | « Comptes » ; aide « Créer un compte, changer son mot de passe ou le supprimer : sur la page du compte. » | “Accounts”; help “Create an account, change its password or delete it: on the account's page.” |
| Un compte | le nom, l'e-mail dessous, le relais (« share.kybernow.app ») ; « Gérer le compte » ouvre `https://{relais}/compte` ; « Se déconnecter » | name, e-mail, relay; “Manage account”; “Sign out” |
| « Gérer le compte » sur un téléviseur | le QR code de `https://{relais}/compte`, dessous « Scannez ce code avec votre téléphone pour ouvrir la page du compte. » | the QR code, below “Scan this code with your phone to open the account's page.” |
| Réglages d'un ordinateur du compte, rubrique Station | « Compte KyberNow » et le relais à la place du compte Admin ; pas de « Retirer » (il part avec le compte) | “KyberNow account” and the relay; no “Remove” |
| Se déconnecter, confirmation | « Se déconnecter de {compte} ? Ses ordinateurs quittent cet appareil ; ceux que vous avez appairés restent. » ; « Se déconnecter », « Annuler » | “Sign out of {account}? Its computers leave this device; the ones you paired stay.”; “Sign out”, “Cancel” |
| Ajouter | « Ajouter un compte » : le relais d'abord (« share.kybernow.app » proposé, « Un autre relais… »), puis la connexion | “Add an account”: the relay first, then sign-in |
| Aucun compte | « Aucun compte. » et « Connecter un compte » ; un autre relais toujours à portée : « Un autre relais… » à côté (Windows, Android, Linux), ou le choix du relais après le bouton (Mac), ou « Ajouter un compte » dessous (iPhone, iPad) | “No account.”, “Connect an account”; another relay always within reach: “Another relay…” next to it (Windows, Android, Linux), the relay choice after the button (Mac), or “Add an account” below (iPhone, iPad) |
| Dernier relais ([relais-prive-et-sso.md](relais-prive-et-sso.md), 5) | l'app retient le relais du dernier compte connecté (sur cet appareil, jamais synchronisé) ; sans compte, si ce n'est pas share.kybernow.app, « Connecter un compte » devient « Se connecter à {relais} » (accueil et bouton du compte) et ouvre directement la connexion sur ce relais ; « Un autre relais… » reste à portée ; une connexion réussie ailleurs le remplace | “Sign in to {relay}” |
| Station trop ancienne | « Cette Station ne donne pas encore de jeton aux comptes KyberNow : mettez-la à jour. » | “This Station doesn't give tokens to KyberNow accounts yet: update it.” |
| Autres refus du relais | « La connexion n'a pas abouti : réessayez. » (retour refusé) ; « Ce code ne sert plus : un nouveau s'affiche. » ; « Trop d'essais : réessayez dans {n} min. » ; « Réponse inattendue du relais ({erreur}). » | “Sign-in didn't go through: try again.”; “This code is no longer valid: a new one is shown.”; “Too many attempts: try again in {n} min.”; “Unexpected answer from the relay ({error}).” |

## Hors de chez vous (relais)

Contrat : [relais.md](relais.md). Par le relais, une session ressemble à une session sur le réseau ; seuls ces textes changent.

| Élément | Français | English |
|---|---|---|
| Barre de session, par le relais | puce « Par le relais », dans la partie toujours visible de la barre (une tuile dans les menus à tuiles) | “Via the relay” |
| Client web, Réglages › Réseau et Statistiques | « WebSocket par le relais : hors de chez vous, l'image passe par le relais de KyberNow (un peu plus de latence). » ; « Image par le relais, en WebSocket : un peu plus de latence qu'en WebTransport » | “WebSocket through the relay: away from home, the picture goes through the KyberNow relay (a little more latency).”; “Picture through the relay, over WebSocket: a little more latency than WebTransport” |
| Statistiques, ligne « Chemin » | « Direct », « Par le relais », « Par le relais (TCP) » (repli quand l'UDP ne passe pas) | “Path”: “Direct”, “Via the relay”, “Via the relay (TCP)” |
| Connexion directe ([connexion-directe.md](connexion-directe.md)), réglage de l'ordinateur, rubrique Connexion | « Connexion directe hors de chez vous », éteinte au départ, avec la phrase sur l'adresse IP ; absente face à une Station d'avant. Pas autorisée dans Admin : « Admin ne l'autorise pas pour {nom}. », grisée, sauf pour un appareil de confiance : l'allumer l'autorise aussi dans Admin, d'un même geste, et la page le dit sous l'interrupteur (`settings.path.tous`) : « Les autres appareils ajoutés pourront aussi s'en servir. Pour le retirer à tous : Admin, Réseau. » Changée pendant une partie PlayStation jointe par cet ordinateur, elle vaut tout de suite | “Direct connection away from home” |
| Connexion directe, pendant la session | sous le nom et sur la ligne « Connexion » : « Connexion directe » ou « Par le relais » ; l'interrupteur dans les statistiques, hors de chez soi seulement, avec effet tout de suite. Dessous, une phrase, celle du cœur (`DirectState::text`) : « L'image prend le chemin le plus court. En échange, cet appareil et l'ordinateur voient l'adresse IP l'un de l'autre. » ; « Ce réseau ne la permet pas : la session reste sur le relais. » ; « Ici, le relais va aussi vite : la session y reste. » ; « PyroWave passe toujours par le relais. » | “Direct connection”, “Via the relay”; the core's sentence |
| Connexion directe, avis | une fois par session chacun, texte du cœur (`on_direct_notice`) : « Connexion directe : l'image arrive {n} ms plus tôt. », {n} mesuré sur l'image, rien sous 1 ms ; « La session passe par le relais. ». Ni recherche, ni échec : la session va bien | “Direct connection: the picture arrives {n} ms sooner.”; “The session goes through the relay.” |
| Connexion directe, invités, amis d'un prêt, navigateur | toujours par le relais ; jamais d'interrupteur | always through the relay; never a switch |
| Accueil, joignable seulement par le relais | état « Hors de chez vous » (à la place de « En ligne ») | “Away from home” |
| Refus, accès coupé | « {nom} n'est pas joignable hors de chez vous (accès coupé dans Admin). » | “{name} cannot be reached away from home (access turned off in Admin).” |
| Refus, Station absente du relais | « {nom} n'est pas joignable : l'ordinateur est éteint ou en veille. » | “{name} cannot be reached: the computer is off or asleep.” |
| Quand dire ces refus | quand on ouvre l'ordinateur hors de chez soi (au lieu de la connexion), avec son nom ; l'accueil dit seulement l'état | |
| Par le relais, pas d'action lourde sans ce droit | redémarrer et mettre à jour la Station de loin demandent un compte KyberNow avec le droit « Administrer » (`restart` et `update` d'`access` le disent) ; sans lui : « Hors de chez vous, l'app ne peut ni redémarrer ni mettre à jour la Station. » | “Away from home, the app can neither restart nor update the Station.” |
| Invité en attente, partage arrêté | « Ce partage est arrêté. » | “This share has stopped.” |

**Admin** (rubrique des appareils Link) :

| Élément | Français | English |
|---|---|---|
| Section | « Hors de chez vous » | “Away from home” |
| Champ | « Relais » (défaut `share.kybernow.app` ; sans port, c'est le 443 ; un relais installé ailleurs peut porter son port, `relais.exemple.org:9443`), aide « Le relais fait passer le partage et vos appareils par internet, hors de chez vous. Laissez vide pour ne pas en utiliser. », bouton « Enregistrer » (puis « Enregistré. ») | “Relay”, help “The relay carries sharing and your devices over the internet, away from home. Leave it empty to use none.”, “Save” (then “Saved.”) |
| État | « Relais joint » ; « Relais injoignable ({raison}) », ou « Relais injoignable » sans raison ; seulement quand une adresse est réglée ; aussi dans le menu de l'icône, quand un partage ou l'accès demande le relais | “Relay reached”; “Relay unreachable ({reason})”, “Relay unreachable” |
| Interrupteur | « Accès hors de chez vous », aide « Vos appareils appairés ouvrent cet ordinateur par le relais quand ils ne sont pas sur votre réseau. » | “Access away from home”, help “Your paired devices open this computer through the relay when they are not on your network.” |
| Fil | « {appareil} est en session hors de chez vous » ; « Accès hors de chez vous activé », « Accès hors de chez vous coupé » | “{device} is in a session away from home”; “Access away from home turned on”, “Access away from home turned off” |
| Blocage | une adresse (dix essais faux) : dans le fil, « Accès hors de chez vous bloqué 10 min pour {adresse} après trop d'essais. » ; tout l'accès (garde-fou, cent essais faux) : « Accès hors de chez vous bloqué 10 min après trop d'essais. », aussi dans la section | “Access away from home blocked for 10 min for {address} after too many attempts.”; “Access away from home blocked for 10 min after too many attempts.” |
| Horloge en retard | dans le fil, au plus toutes les 10 minutes, quand un jeton du relais est refusé parce que l'horloge de la Station retarde de plus de 60 s : « L’horloge de ce PC retarde d’environ {minutes} min sur le relais : les appareils sont refusés. Réglez la date, l’heure et surtout le fuseau horaire de Windows (Paramètres › Heure et langue), puis « Synchroniser maintenant ». » ; ces refus ne comptent pas pour le blocage | “This PC’s clock is about {minutes} min behind the relay: devices are refused. Set Windows’ date, time and above all time zone (Settings › Time & language), then “Sync now”.” |

## Réglages de l'ordinateur

Titre : « Réglages de {nom} » / “Settings for {name}”. En tête : « Profil » / “Profile” (Jeu, Bureau, Max, Personnalisé). Puis six rubriques, dans cet ordre (une plateforme peut en fusionner ou en cacher une si elle n'a rien à y mettre, jamais les renommer) :

| Rubrique | Français | English | Contenu |
|---|---|---|---|
| 1 | Image | Picture | définition, écrans, fréquence, écran virtuel, format vidéo, texte net (4:4:4), HDR, débit, affichage des images, garder la dernière image |
| 2 | Son | Sound | voies, son sur l'ordinateur, micro, et ce que la plateforme propose (audio spatial, 5.1 Dolby…) |
| 3 | Commandes | Controls | manette vue par l'ordinateur, souris, clavier, toucher, télécommande, vibrations, presse-papiers partagé |
| 4 | Réseau | Network | transport de l'image, reconnexion automatique, réveil par le réseau |
| 5 | Statistiques | Statistics | dernière session, cet ordinateur |
| 6 | Station | Station | Admin, redémarrer, mettre à jour, compte, retirer cet ordinateur |

Ce qui vaut pour toute l'app (langue, iCloud, mises à jour de l'app, test des manettes, ce que l'appareil sait décoder, réglage du HDR, choix du micro, clavier, journal) va dans les **Réglages de l'app** (section suivante), pas ici.

### Libellés des réglages

| Français | English | Valeurs (FR / EN) |
|---|---|---|
| Définition | Resolution | Comme cet écran / Match this display ; Comme la fenêtre / Match the window (Mac, Windows, Linux ; si l'écran est à refaire, le panneau Image propose « Adapter l'écran » / “Match the display” : [ecran-fenetre.md](ecran-fenetre.md)) ; Au plus 4K / 4K at most ; Sur mesure / Custom. Apple TV : pas d'« Au plus 4K » (le téléviseur ne dépasse pas la 4K), et « Sur mesure » y propose des définitions toutes faites (pas de champ de saisie à la télécommande). Linux : au bureau, « Sur mesure » a aussi 75 % et 50 % de l'écran en un geste ; sur console portable et au salon, les hauteurs 2160p à 720p, et la moitié exacte de l'écran quand elle n'y est pas (1200p sur un écran 3840 × 2400) ; une définition hors liste s'y montre telle quelle ; client web : Comme cet écran, Au plus 4K, Sur mesure (75 % et 50 % de l'écran en un geste), gardée sur l'appareil |
| Agrandir l'image à la taille de l'écran | Upscale the picture to the screen size | interrupteur, propre à l'appareil ; d'office éteint en profil Jeu (et « Personnalisé », à partir de Jeu ou sans profil de départ connu), allumé dans les autres, tant que la personne n'y a pas touché ; sur Mac, éteint d'office dans tous les profils pour l'instant ; son choix passe ensuite avant le profil ; sans choix, éteint sur batterie (« Éteint sur batterie. Vous pouvez l'allumer. » / “Off on battery. You can turn it on.”) et là où cet appareil n'a pas suivi (« Coupé tout seul : cet appareil n'allait pas assez vite. » / “Turned itself off: this device was too slow.”), l'interrupteur et les réglages montrant l'état réel ; seulement si l'appareil sait le faire ; sur Android et Linux en HDR, grisé avec « En HDR, l'image reste étirée. » / “In HDR, the picture stays stretched.”, sans « Netteté » ; aide avant la session : `setting.agrandir.help` ; en session, l'aide vient du cœur (`State::text`), qui dit aussi quand il s'est coupé tout seul ; l'avis « L'agrandissement s'est coupé : cet appareil n'allait pas assez vite. » / “Upscaling turned itself off: this device was too slow.” ne se montre qu'une fois ([agrandissement.md](agrandissement.md)) |
| Netteté | Sharpness | 0 à 100 % par pas de 5, 40 % d'office ; grisée quand l'agrandissement est coupé |
| Écrans | Displays | Auto ; Cet écran / This display ; Tous les écrans / All displays ; aide : « Auto : tous les écrans de cet appareil en Bureau et Max, un seul en Jeu et en Personnalisé. Chaque écran reçoit un écran de l'ordinateur, placé de la même façon. » / “Auto: all of this device's displays in Desktop and Max, one in Game and Custom. Each display gets a display on the computer, laid out the same way.” Inactif, sur « Cet écran », avec une définition sur mesure (aide : « Avec une définition sur mesure, la session prend un seul écran. » / “With a custom resolution, the session takes a single display.”), avec une session dans une fenêtre (même aide que la définition sur mesure, la fenêtre fixant la taille de l'écran) et sans écran virtuel (réglage coupé, ou Station sans écran virtuel utilisable : alors sans aide, la ligne grisée sur « Cet écran » se suffit et l'écran virtuel a la sienne ; avec une définition sur mesure, l'aide de la définition sur mesure reste). Apps Mac, Windows et Linux ([multi-ecrans.md](multi-ecrans.md)) |
| Fréquence | Refresh rate | « 120 Hz » |
| Écran virtuel | Virtual display | aide : « L'ordinateur crée un écran à la taille de cet appareil pendant la session ; les siens s'éteignent, puis reviennent à la fin. » / “The computer creates a display sized for this device during the session; its own displays switch off, then come back at the end.” |
| Format vidéo | Video format | Auto ; HEVC ; H.264 ; AV1 ; PyroWave (seulement si l'ordinateur le propose ; voir « PyroWave ») |
| Texte net (4:4:4) | Sharp text (4:4:4) | aide : « Couleurs complètes : le texte reste net, au prix d'un débit plus élevé. » / “Full colour: text stays sharp, at the cost of a higher bitrate.” Inactif avec le HDR allumé, aide : « Le HDR n'existe pas en 4:4:4. » / “HDR doesn't exist in 4:4:4.” |
| HDR | HDR | seulement sur un écran HDR ; aide : « Couleurs plus riches et lumières plus vives, sur cet écran HDR. Le texte net (4:4:4) n'existe pas en HDR. » / “Richer colours and brighter highlights, on this HDR screen. Sharp text (4:4:4) doesn't exist in HDR.” ; inactif avec les raisons de la section « HDR » |
| Débit | Bitrate | Auto ; « 80 Mbit/s » ; interrupteur « Débit adaptatif » (voir « Profil Auto et débit adaptatif ») : le débit baissé quand le réseau sature puis remonté, en pause en PyroWave ([debit-automatique.md](debit-automatique.md)) ; coupé, le débit reste fixe. Réglé à la main : de 5 à 500 Mbit/s, par pas de 5, jusqu'à 2 500 en PyroWave ; téléviseurs LG : 95 au plus (leur décodeur) ; client web : de 10 à 150, 1 000 en PyroWave (ce que suit un navigateur). Un débit venu d'un autre appareil (réglages synchronisés) est ramené dans ces bornes (`rules::limits`) |
| Affichage des images | Frame display | Synchronisé / Synced ; Immédiat / Immediate |
| Garder la dernière image | Keep the last image | |
| Son | Sound | Auto ; Stéréo / Stereo ; 5.1 ; 7.1 ; Sur l'ordinateur / On the computer |
| Micro | Microphone | interrupteur, le même que « Micro » de la session, retenu pour cet ordinateur ; aide : « Envoie le micro de cet appareil à l'ordinateur pendant la session, pour parler dans un jeu, un appel ou une visio. » / “Sends this device's microphone to the computer during the session, to talk in a game, a call or a video meeting.” ; absent sans micro sur l'appareil (Apple TV, téléviseurs) |
| Manette vue par les jeux | Controller seen by games | Auto ; DualSense ; Xbox (avant la 0.90 : Xbox 360 ; Fidèle / As is) |
| Souris | Mouse | Auto ; Souris du bureau / Desktop mouse ; Souris des jeux / Game mouse |
| Mode immersif | Immersive mode | En plein écran / In full screen ; Toujours / Always ; Jamais / Never (voir « Mode immersif ») |
| Menu de session | Session menu | Barre en haut / Top bar ; Bouton flottant / Floating button (voir « Bouton flottant ») |
| Ctrl agit comme ⌘ | Ctrl acts as ⌘ | seulement face à une Station Mac, allumé par défaut (voir « Face à une Station Mac ») |
| Presse-papiers partagé | Shared clipboard | |
| Définition de la caméra | Camera resolution | 720p (par défaut) ; 1080p ; aide : « 30 images par seconde. En 1080p, la caméra demande environ 4 Mbit/s vers l'ordinateur. » / “30 frames per second. In 1080p, the camera needs about 4 Mbit/s towards the computer.” Rubrique Commandes, seulement si l'ordinateur propose la caméra (voir « Caméra de l'appareil ») |
| Vibrations | Rumble | |
| Transport de l'image | Picture transport | Rapide / Fast ; Fiable / Reliable ; aide : « Rapide convient au réseau local et au jeu. Fiable renvoie ce qui se perd, au prix d'un peu de délai. » / “Fast suits your home network and gaming. Reliable resends what gets lost, at the cost of a little delay.” |
| Reconnexion automatique | Reconnect automatically | |
| Réveil par le réseau | Wake on LAN | « Prêt » avec l'adresse MAC apprise de la Station, ou « Pas encore d'adresse : connectez-vous une fois à cet ordinateur. » ; aide : « Allume l'ordinateur à distance quand il est en veille. Il faut aussi l'autoriser sur l'ordinateur (Admin › Système). » |

## Réglages de l'app

Ce qui vaut pour l'appareil et toute l'app. Chaque plateforme range ses rubriques à sa façon ; les lignes ci-dessous ont les mêmes mots partout. Les autres sont décrites avec leur sujet (« Micro », « HDR », « Comptes KyberNow », « Accueil et compte KyberNow », « Icône près de l'horloge »).

**Clavier** / “Keyboard” (iPad, et iPhone avec un clavier branché) : deux réglages qui décrivent le clavier branché, pas l'ordinateur, donc ici et pas dans la rubrique Commandes des réglages de l'ordinateur.

| Élément | Français | English |
|---|---|---|
| Disposition du clavier | « Disposition du clavier » : « Auto » (par défaut), « AZERTY », « QWERTY », « QWERTZ » ; aide : « Pour les touches d'une partie sur console (ZQSD ou WASD). Auto suit le clavier physique branché quand iPadOS le dit, sinon la langue du premier clavier. » | “Keyboard layout”: “Auto”, “AZERTY”, “QWERTY”, “QWERTZ”; “For a console game's keys (ZQSD or WASD). Auto follows the plugged-in keyboard when iPadOS reports it, otherwise the first keyboard's language.” |
| Clavier Apple ISO | « Clavier Apple ISO », rangé juste après ; son aide ne change pas | “Apple ISO keyboard” |
| Apple TV | seulement « Clavier Apple ISO » : pas de « Disposition du clavier », les parties sur console ne prennent pas le clavier sur l'Apple TV | — |

Auto lit le clavier branché (`GCKeyboard.coalesced`), sinon la langue du clavier actif (`textInputMode` du premier répondeur, puis `UITextInputMode.activeInputModes.first`) : AZERTY pour le français de France et de Belgique, QWERTZ pour l'allemand et le français de Suisse, QWERTY sinon (le français du Canada compris). La disposition ne sert qu'à nommer et placer les touches d'une partie sur console (« Clavier et souris » de « Consoles PlayStation ») ; les sessions d'ordinateur envoient les touches telles quelles. Sur Mac, pas de réglage : le système donne la disposition.

**À propos** / “About” (en dernier), dans toutes les apps :

| Élément | Français | English |
|---|---|---|
| Version | « Version » : « KyberNow Link {version} » | “Version” |
| Journal | bouton « Envoyer le journal » ; aide « Si l'app se ferme ou qu'une session se coupe, ce fichier texte raconte ce qui s'est passé. Joignez-le à votre message : vous choisissez à qui l'envoyer. » ; pendant la préparation, « Préparation du journal… » à la place du bouton | “Send the log”; “If the app closes or a session cuts out, this text file tells what happened. Attach it to your message: you choose who to send it to.”; “Preparing the log…” |
| Journal, téléviseurs et Link OS (aide) | « Si l'app se ferme ou qu'une session se coupe, ce fichier texte raconte ce qui s'est passé. Il passe par votre téléphone : vous choisissez à qui l'envoyer. » | “If the app closes or a session cuts out, this text file tells what happened. It goes through your phone: you choose who to send it to.” |
| Journal, client web | bouton « Télécharger le journal », dans les Réglages, rubrique « Ce navigateur » ; même aide que « Journal » | “Download the log” |

**Comment le journal part**, une fois préparé (le fichier s'appelle toujours `kybernow-journal.txt`) :

- **Mac** : la feuille de partage du système (Mail, Messages, AirDrop…). **iPhone, iPad** : la feuille de partage. **Android** (téléphone, tablette) : la feuille de partage. **Windows** : la fenêtre « Partager » de Windows. **Linux au bureau** : la fenêtre d'un e-mail, le fichier joint (portail e-mail du bureau, ou `xdg-email`) ; l'envoi s'ouvre dans un panneau (« Préparation du journal… »). Sans app d'e-mail, le panneau dit « Aucune app d'e-mail n'a été trouvée. Vous pouvez télécharger le journal sur cet appareil. », avec « Télécharger le journal » et « Terminé » : la fenêtre d'enregistrement du bureau (zenity ou kdialog), Téléchargements proposé ; sans elle, le fichier va dans Téléchargements. Pendant l'enregistrement, « Enregistrement du journal… », sans bouton ; puis « Journal enregistré : » et le chemin (dans le Flatpak, le nom seul quand la fenêtre est celle du portail), jusqu'à « Terminé ». Annuler la fenêtre ne dit rien et ramène les deux boutons ; un échec dit « Le journal n'a pas pu être enregistré : {raison}. », avec « Réessayer » et « Terminé ». Un journal déjà là n'est pas remplacé : le nouveau porte la date (`kybernow-journal-20261228-143012.txt`, heure UTC).
- **Téléviseurs** (Apple TV, Android TV, téléviseurs LG), **Link OS**, **Steam Deck en mode Jeu** et **Linux au salon** : par un QR code que le téléphone scanne. Le journal est chiffré sur l'appareil, avec une clé qui n'existe que dans le QR code (après `#k=` dans l'adresse : le téléphone ne l'envoie jamais), puis déposé sur le relais, qui ne peut pas le lire ([relais.md](relais.md), « Dépôt d'un journal »). Le téléphone qui scanne l'ouvre, puis l'enregistre ou le partage. Le relais est celui du compte KyberNow de l'appareil, sinon le relais public.
- **Client web** : le navigateur télécharge le fichier (le navigateur et sa version, l'ordinateur, puis les messages de la page depuis son ouverture).

Étapes à l'écran, par QR code :

| Étape | Français | English |
|---|---|---|
| 1, préparation | « Préparation du journal… » | “Preparing the log…” |
| 2, dépôt | « Envoi du journal… » | “Uploading the log…” |
| 3, QR code | titre « Envoyer le journal » ; « Scannez ce QR code avec votre téléphone, puis enregistrez ou partagez le journal. » ; dessous, en petit : « Chiffré sur cet appareil : seul ce QR code l'ouvre. Il sert une fois, pendant une heure. » ; bouton « Terminé » (retire le dépôt s'il n'a pas été ouvert) | “Send the log”; “Scan this QR code with your phone, then save or share the log.”; “Encrypted on this device: only this QR code opens it. It works once, for one hour.”; “Done” |
| 4, ouvert par le téléphone | le QR code disparaît : « Journal ouvert sur le téléphone. » et « Terminé » | “Log opened on the phone.” |
| Expiré (une heure) | « Ce QR code a expiré. » ; bouton « Nouveau QR code » | “This QR code has expired.”; “New QR code” |
| Relais injoignable | « Le relais ne répond pas : vérifiez la connexion à Internet, puis réessayez. » ; « Réessayer » | “The relay isn't answering: check the internet connection, then try again.”; “Try again” |
| Relais d'avant (sans dépôt) | « Ce relais ne prend pas encore les journaux : il doit être mis à jour. » | “This relay doesn't take logs yet: it needs updating.” |
| Trop d'envois (6 par heure, ou relais plein : 503) | « Trop d'envois : réessayez dans une heure. » | “Too many uploads: try again in an hour.” |

Page ouverte sur le téléphone (servie par le relais, dans la langue du téléphone) :

| Élément | Français | English |
|---|---|---|
| Titre | « Journal de KyberNow Link » | “KyberNow Link log” |
| Ligne | « {appareil} · {taille} · {date} » (lus dans le journal déchiffré) | |
| Boutons | « Partager » (seulement si le navigateur sait partager un fichier) ; « Enregistrer » | “Share”; “Save” |
| Aide | « Ce lien ne sert qu'une fois : enregistrez ou partagez le journal maintenant. » | “This link only works once: save or share the log now.” |
| Pendant l'ouverture | « Ouverture du journal… » | “Opening the log…” |
| Déjà ouvert ou expiré | « Ce journal n'est plus là : il a déjà été ouvert, ou il a expiré. Envoyez-en un nouveau depuis l'appareil. » | “This log is no longer here: it was already opened, or it expired. Send a new one from the device.” |
| Lien incomplet (pas de clé) | « Ce lien est incomplet : scannez de nouveau le QR code. » | “This link is incomplete: scan the QR code again.” |
| Échec du déchiffrement | « Ce journal n'a pas pu être ouvert : envoyez-en un nouveau depuis l'appareil. » | “This log couldn't be opened: send a new one from the device.” |

Le journal : l'appareil et son système, la version de l'app, la raison des fins précédentes de l'app quand le système la donne (plantage, « ne répond pas »), puis le journal de l'app (paniques du cœur comprises). Rien ne part sans ce geste ; ni mot de passe, ni jeton, ni code dans le fichier. Par QR code, il tient en 2 Mio une fois compressé : au-delà, l'app garde l'en-tête (appareil, version, fins précédentes) et la fin du journal, la plus récente.

**KyberNow Link OS : langue, pays et fuseau.** Au premier démarrage, l'écran « Langue » propose, sous la langue, une ligne « Pays » / “Country” : la liste des pays, celui de la langue choisie proposé (France pour le français, États-Unis pour l'anglais). Le pays règle le fuseau horaire (le premier du pays ; une seconde ligne « Fuseau horaire » / “Time zone” seulement pour un pays qui en a plusieurs), le pays du Wi-Fi (canaux et puissance permis) et la disposition d'un clavier USB (AZERTY pour la France et la Belgique, QWERTZ pour l'Allemagne, l'Autriche et la Suisse, QWERTY sinon). Aide sous la ligne : « Le Wi-Fi, l'heure et le clavier suivent le pays. » / “Wi-Fi, time and keyboard follow the country.” Tout se change ensuite dans Réglages de l'appareil › Langue, et reste d'une mise à jour à l'autre.

## Accueil et compte KyberNow

Maquettes : https://claude.ai/artifact/K6tgZaZC8dqeBxGnTBenru (au style réel de l'app : logo `brand/v2/logo`, Archivo étendu en capitales pour les titres, Martian Mono pour les étiquettes). Toutes les apps Link ; le client web du navigateur n'est pas concerné. Logique commune : `apps/core/src/welcome.rs`.

**Libellés.** « Se connecter » veut dire se connecter à un ordinateur ; pour le compte, « Connecter un compte » / “Connect an account” et « Créer un compte » / “Create an account” (voir « Principes »).

### Accueil (premier lancement)

Trois écrans, montrés au premier lancement, et **une fois** après la mise à jour qui l'apporte aux personnes sans compte (`welcome::should_show`). Rejouable : Réglages de l'app, « Revoir l'accueil » / “Show the welcome again”. Chaque écran : le logo de l'app en haut à gauche, « Passer » / “Skip” en haut à droite (écran 3 : « Plus tard » / “Later”), l'étiquette « BIENVENUE · {n} / 3 » / “WELCOME · {n} / 3”, un grand titre, un texte, les boutons, trois traits d'avancement en bas.

| Écran | Français | English |
|---|---|---|
| 1, titre | « Votre ordinateur, sur tous vos appareils » | “Your computer, on all your devices” |
| 1, texte | « Jouez, travaillez et retrouvez votre bureau depuis un autre écran, comme si vous étiez devant. » | “Play, work and get back to your desktop from another screen, as if you were sitting in front of it.” |
| 1, bouton | « Continuer » | “Continue” |
| 2, titre | « Avec un compte, tout vous suit » | “With an account, everything follows you” |
| 2, texte | « Un compte KyberNow, et vos ordinateurs vous attendent partout. » | “A KyberNow account, and your computers wait for you everywhere.” |
| 2, avantage 1 | « HORS DE CHEZ VOUS » ; « Rejoignez votre ordinateur de n'importe où, sans rien régler sur votre box. » | “AWAY FROM HOME”; “Reach your computer from anywhere, with nothing to set up on your router.” |
| 2, avantage 2 | « TOUS VOS APPAREILS » ; « Vos ordinateurs apparaissent d'eux-mêmes partout où vous vous connectez. » | “ALL YOUR DEVICES”; “Your computers show up by themselves wherever you sign in.” |
| 2, avantage 3 | « PARTAGER ET PRÊTER » ; « Invitez un ami à jouer, prêtez votre PC, ouvrez-le à la famille ou à votre équipe. » | “SHARE AND LEND”; “Invite a friend to play, lend your PC, open it to your family or your team.” |
| 2, avantage 4 | « VOS RÉGLAGES » ; « Profil, format et débit vous suivent d'un appareil à l'autre. » | “YOUR SETTINGS”; “Profile, format and bitrate follow you from one device to another.” |
| 2, boutons | « Connecter un compte » (principal) ; « Créer un compte » ; « Continuer sans compte » (lien) | “Connect an account”; “Create an account”; “Continue without an account” |
| 2, aide | « La page de {relais} s'ouvre : votre mot de passe ne passe jamais par l'app. » | “{relay}'s page opens: your password never goes through the app.” |
| 3, titre | « Ajoutez votre ordinateur » | “Add your computer” |
| 3, texte | « Installez KyberNow Station sur l'ordinateur à rejoindre : sur le même réseau, il apparaît ici tout seul. Un ami vous a donné un code ? Entrez-le. » | “Install KyberNow Station on the computer you want to reach: on the same network, it shows up here by itself. A friend gave you a code? Enter it.” |
| 3, rangée | « ORDINATEURS À PORTÉE » : les ordinateurs vus sur le réseau (carte « SUR LE RÉSEAU », « Ajouter ») ; carte « UN CODE », « Un ami vous ouvre son ordinateur : entrez le code qu'il vous a donné. », « Rejoindre avec un code » ; carte « PAS ENCORE INSTALLÉ », « Téléchargez KyberNow Station sur l'ordinateur à rejoindre. », lien `www.kybernow.app` (ouvre `https://www.kybernow.app/#telecharger`) | “COMPUTERS IN REACH”; “ON THE NETWORK”, “Add”; “A CODE”, “A friend opens their computer to you: enter the code they gave you.”, “Join with a code”; “NOT INSTALLED YET”, “Download KyberNow Station on the computer you want to reach.” |

- « Connecter un compte » : la connexion de toujours (fenêtre du système, ou code sur un téléviseur) ; réussie, l'écran 3 est passé (les ordinateurs du compte arrivent) ; annulée, on reste sur l'écran 2.
- « Créer un compte » : ouvre `https://{relais}/compte/inscription?lang={fr|en}` dans le **navigateur** de l'appareil (pas dans la fenêtre de connexion : l'app ne crée pas de compte, règle 5.1.1(v) de l'App Store), puis l'avis « Créez votre compte dans le navigateur, puis revenez ici : « Connecter un compte ». » / “Create your account in the browser, then come back here: “Connect an account”.” Sur un téléviseur : l'écran du code dit « Pas encore de compte ? Créez-le sur cette page. » / “No account yet? Create it on this page.”
- Téléviseurs (Apple TV, Android TV, LG, Deck, salon) : mêmes écrans à la télécommande ; l'écran 2 montre à droite le QR code et le code de la connexion par code (textes de « Comptes KyberNow »), titre de la carte « CONNECTER UN COMPTE » / “CONNECT AN ACCOUNT”, et « Continuer sans compte » en bouton.

### Sans compte, ensuite

- **Bouton du compte** : en haut de l'accueil, à côté de « Réglages de l'app », « Connecter un compte » avec l'icône d'une personne (téléphone : icône seule, libellé pour l'accessibilité). Avec un compte (depuis le 02/12/2026, [relais-prive-et-sso.md](relais-prive-et-sso.md), 4) : il reste et montre le nom du compte (téléphone : icône seule, le nom pour l'accessibilité) ; son menu : « Gérer le compte », « Changer de compte », « Se déconnecter » ; avec plusieurs comptes, une rubrique par compte (son nom, puis les trois actions). **« Changer de compte »** se déconnecte du compte sans la confirmation de « Se déconnecter » (l'action dit déjà ce qu'elle fait), puis ouvre tout de suite la connexion sur le même relais, par `account::sign_in_switching` du cœur : le relais nomme la personne encore connectée dans le navigateur (« Vous êtes connecté en tant que {e-mail}. ») et propose d'abord « Utiliser un autre compte ». Pour un poste partagé : passer d'une personne à l'autre sans quitter l'app. Sur un téléviseur : le code, comme « Connecter un compte ».
- **Carte du compte** dans la rangée « VOS AUTRES ORDINATEURS » (en dernier, avec la lueur de « SUR LE RÉSEAU ») : « COMPTE KYBERNOW », « Retrouvez vos ordinateurs partout » / “Find your computers everywhere”, « Sur tous vos appareils, même hors de chez vous. » / “On all your devices, even away from home.”, « Connecter un compte », « Créer un compte », croix « Fermer » / “Close”. Fermée, elle revient 30 jours plus tard ; revenue, sa croix dit « Ne plus afficher » / “Don't show again” et la ferme pour de bon (`welcome::card_visible`). Sans ordinateur, l'accueil vide de « Comptes KyberNow » reste tel quel.
- **Moment utile, hors de chez vous** : « Se connecter » sur un ordinateur appairé qui n'est pas sur ce réseau (pas de route par le relais) : fenêtre « Hors de chez vous ? » / “Away from home?”, « {nom} n'est pas sur ce réseau. Pour le rejoindre d'où vous êtes, connectez un compte KyberNow : votre ordinateur vous suit partout, sans rien régler sur votre box. » / “{name} isn't on this network. To reach it from where you are, connect a KyberNow account: your computer follows you everywhere, with nothing to set up on your router.” ; « Pas maintenant » / “Not now”, « Créer un compte », « Connecter un compte ». Une fois par ordinateur et par jour au plus.
- **Après un appairage** (sans compte) : sous les boutons de l'ordinateur ajouté, un bandeau « Retrouvez-le aussi hors de chez vous et sur vos autres appareils : connectez un compte KyberNow. » / “Find it away from home and on your other devices too: connect a KyberNow account.” ; « Connecter un compte », « Plus tard » / “Later”. Une fois par ordinateur. C'est le bandeau sous la rangée « Se connecter » : tant que le bandeau de mise à jour de la Station y est (section « Mise à jour des Stations »), il attend, sans être compté comme montré (`take_paired_hint` seulement quand il s'affiche vraiment).
- **Avec la mise à jour des Stations** : le bouton « Connecter un compte » et la carte du compte ne sont pas des bandeaux et restent affichés ; seul le bandeau après un appairage cède la place.

## Profil Auto et débit adaptatif

Contrat technique : [profil-auto.md](profil-auto.md). Toutes les apps sauf le client web du navigateur.

- **Profils** : « Jeu », « Bureau », « Max », « Auto », et « Personnalisé » quand les réglages s'en écartent, partout où les profils sont listés (accueil, menu du profil, menu de l'icône, en tête des réglages). Icône d'Auto : baguette (sparkles). Phrase : « Les meilleurs réglages pour ce réseau et cet appareil. » / “The best settings for this network and this device.”
- **Choisir Auto** sans résultat gardé, ou **« Refaire le test »** : ouvre le panneau du test. Avec un résultat gardé : Auto s'applique tout de suite (ses réglages), sans test.
- **PyroWave par câble** : Max et Auto seulement. Aide de « Format vidéo », Auto, par câble, en Jeu et Bureau : « Auto : HEVC. PyroWave est pris par Max et Auto, quand cet appareil est relié par câble. » / “Auto: HEVC. PyroWave is used by Max and Auto, when this device is connected by cable.”

### Panneau du test

Titre « Profil Auto » / “Auto profile”. Sous-titre « KyberNow mesure votre réseau et cet appareil, puis propose les meilleurs réglages. » / “KyberNow measures your network and this device, then suggests the best settings.”

Pendant le test, cinq étapes, chacune avec son état (en attente, en cours avec une roue, cochée avec sa mesure, passée avec sa raison) :

| Étape | Français | English | Mesure une fois cochée |
|---|---|---|---|
| link | Liaison | Connection | « Câble » / « Wi-Fi » / « Par le relais » (“Cable”, “Wi-Fi”, “Through the relay”) |
| latency | Latence au repos | Latency at rest | « 2,1 ms · gigue 0,4 ms » (“2.1 ms · jitter 0.4 ms”) |
| bandwidth | Débit vers cet appareil | Bitrate to this device | « 940 Mbit/s · latence en charge +3 ms » (“940 Mbit/s · latency under load +3 ms”) ; passée : « Mettez à jour {nom} pour mesurer le débit. » / “Update {name} to measure the bitrate.” |
| decode | Décodage de cet appareil | Decoding on this device | « HEVC 4K : 240 i/s · PyroWave 4K : 180 i/s » (le meilleur de chaque famille, “fps”) |
| encoder | Encodeur de l'ordinateur | The computer's encoder | « jusqu'à 440 Mbit/s en HEVC » / “up to 440 Mbit/s in HEVC” (un débit refusé) ; « 290 Mbit/s acceptés en HEVC » / “290 Mbit/s accepted in HEVC” (premier essai) ; passée : « PyroWave choisi. » / “PyroWave chosen.”, « Mettez à jour {nom} pour essayer son encodeur. » / “Update {name} to try its encoder.”, « {nom} n'a pas pu essayer son encodeur. » / “{name} couldn't try its encoder.” |

Bouton « Annuler » / “Cancel” (arrête le test, garde le profil d'avant).

**Résumé** : titre « Réglages proposés » / “Suggested settings”, une ligne par choix, valeur puis raison :

| Réglage | Exemple FR | Exemple EN |
|---|---|---|
| Format vidéo | « PyroWave » — « relié par câble, et le réseau le porte » | “PyroWave” — “connected by cable, and the network can carry it” |
| | « HEVC » — « PyroWave demande un câble » / « le réseau ne porte pas PyroWave » / « {nom} ne propose pas PyroWave » / « cet appareil ne décode pas PyroWave assez vite » | “HEVC” — “PyroWave needs a cable” / “the network can't carry PyroWave” / “{name} doesn't offer PyroWave” / “this device doesn't decode PyroWave fast enough” |
| Définition | « 3840 × 2160 à 120 Hz » — « comme cet écran » / « décodage limité à {n} i/s en 4K » | “3840 × 2160 at 120 Hz” — “matches this display” / “decoding limited to {n} fps in 4K” |
| Texte net (4:4:4) | « Oui » — « le réseau et le décodage le permettent » ; « Non » — « débit trop juste » / « cet appareil ne le décode pas » | “On” — “the network and decoding allow it”; “Off” — “bitrate too tight” / “this device can't decode it” |
| Débit | « 420 Mbit/s » — « {mesuré} Mbit/s mesurés, avec une marge » ; sans mesure : « selon la liaison (Station à mettre à jour) » ; borné par l'encodeur : « {nom} encode jusqu'à {n} Mbit/s » | “420 Mbit/s” — “{measured} Mbit/s measured, with a margin”; “based on the connection (Station to update)”; bounded by the encoder: “{name} encodes up to {n} Mbit/s” |
| Transport de l'image | « Rapide » — « réseau stable » ; « Fiable » — « réseau irrégulier : ce qui se perd est renvoyé » | “Fast” — “steady network”; “Reliable” — “unsteady network: what gets lost is resent” |
| Débit adaptatif | « Oui » — « suit le réseau pendant la session » | “On” — “follows the network during the session” |

Boutons « Appliquer » / “Apply” (Auto devient le profil de cet ordinateur avec ces réglages) et « Annuler » / “Cancel”. Lien « Refaire le test » / “Run the test again”. Échec (Station injoignable) : « Le test n'a pas pu joindre {nom}. » / “The test couldn't reach {name}.” avec « Réessayer » / “Try again”.

### Carte « Débit »

- Interrupteur **« Débit adaptatif »** / “Adaptive bitrate”, allumé par défaut, aide : « Baisse le débit quand le réseau sature, puis le remonte. Coupé, le débit ne bouge jamais. » / “Lowers the bitrate when the network is saturated, then raises it again. Off, the bitrate never moves.” En PyroWave, aide en plus : « En PyroWave, il est en pause : la définition baisse à la place. » / “With PyroWave it pauses: the resolution goes down instead.”
- Profil Auto : sous le curseur, « Choisi par le test du {date} ({réseau}). » / “Chosen by the test of {date} ({network}).” et « Refaire le test » / “Run the test again”.

### En session

- **Son ou image qui s'arrête en pleine session** (toutes les apps, veille du cœur) : le flux est relancé une fois, son et image ensemble. Rien n'est dit si l'image revient en moins d'une seconde ; sinon l'avis bref « Reconnexion… » / “Reconnecting…”. S'il s'arrête encore, l'avis bref, une fois : « Le son s'est arrêté. Reconnectez-vous pour le retrouver. » / “The sound has stopped. Reconnect to get it back.”, ou « L'image s'est arrêtée. Reconnectez-vous pour la retrouver. » / “The picture has stopped. Reconnect to get it back.” ; le reste de la session continue. Un écran secondaire a sa propre relance et ne dit rien. Le débit ne baisse pas après cette relance. Le journal garde la cause et la durée sans image.
- **Autre réseau que celui du test** (Auto, réseau ou relais différent du test) : bandeau discret au début, 8 s ou la croix, titre « Autre réseau que celui du test » / “Different network from the test”, « Le débit adaptatif s'en charge. » / “Adaptive bitrate will handle it.”, bouton « Refaire le test » / “Run the test again” (ouvre le panneau après la session, ou tout de suite sur les apps qui le peuvent en session). Toutes les apps : le panneau s'ouvre à la fin de la session (le test mesure le réseau libre) ; « Refaire le test », ou Auto choisi sans test pendant la session, le dit en avis (capsule) : « Le test se fera à la fin de la session. » / “The test will run when the session ends.” ; sur l'Apple TV, « Refaire le test » est une tuile du menu (Retour), titrée « Autre réseau que celui du test », comme « Passer en HEVC ».
- **Statistiques**, débit visé : « 60 Mbit/s · fixe » / “60 Mbit/s · fixed” quand le débit adaptatif est coupé (à la place de « réglé à la main ») ; « 440 Mbit/s · plafond de l'encodeur » / “440 Mbit/s · encoder ceiling” quand le plafond de l'ordinateur le fixe.
- **Encodeur de l'ordinateur** (toutes les apps, sans texte à l'écran) : une image refusée au départ fait redescendre le débit de 50 Mbit/s et relance, le statut reste « Reconnexion… » ; le débit qui passe est gardé pour cet ordinateur (plafond de l'encodeur, [profil-auto.md](profil-auto.md), « L'encodeur de l'ordinateur ») et vaut pour tous ses profils. « Refaire le test » le remesure.

## PyroWave

Contrat technique : [pyrowave.md](pyrowave.md). PyroWave est une valeur de « Format vidéo », sous son nom, dans toutes les apps qui le décodent ; maquettes : https://claude.ai/artifact/9mTTKtn4zLc2zaERtpcDf1.

- **Auto** (le format des profils Max et Auto ; Jeu et Bureau restent en HEVC) le prend seulement quand l'appareil est relié par câble (Ethernet), sur le même réseau que l'ordinateur, et que l'ordinateur le propose ; sinon HEVC comme aujourd'hui. En Wi-Fi et par le relais, il faut le choisir soi-même.
- **Apps Apple** (Mac, Apple TV, iPhone, iPad) : « Auto » y est un profil (Jeu, Bureau, Max) ; « Format vidéo » montre « Auto » et « PyroWave » seulement quand l'ordinateur connaît PyroWave, « Auto » coché quand un profil est actif ; le choisir depuis « Personnalisé » reprend Jeu ([pyrowave-client-apple.md](pyrowave-client-apple.md)).
- **Débit trop haut** pour le plafond de l'ordinateur ou le débit mesuré : PyroWave garde la définition jusqu'à 0,5 bit par pixel (≈ 250 Mbit/s en 4K60) ; au-dessous, l'app baisse la définition (puis la fréquence) et le dit ([pyrowave.md](pyrowave.md), « Définition ramenée »).
- **Par le relais** : permis, avertissement seul, sans plafond de débit au relais.
- Une image perdue est sautée ; les Statistiques ajoutent « Images perdues ».
- **Client web** ([pyrowave-client-web.md](pyrowave-client-web.md)) : un navigateur ne sait pas s'il est relié par câble, donc **Auto ne prend jamais PyroWave** ; l'aide d'Auto le dit quand l'ordinateur le propose. Choisi à la main, il est toujours averti : texte « réseau inconnu » (ci-dessous, à la place de celui du Wi-Fi, qui affirmerait un Wi-Fi que le navigateur ne voit pas), ou celui du relais. Bandeau du début avec « Passer en {format} » (le format d'Auto : HEVC, ou H.264 si ce navigateur ne décode pas HEVC). Puce ambre seulement par le relais : sur un réseau inconnu, rien ne dit qu'il y a un souci. Valeur inactive (« PyroWave » grisé, sa raison dans l'aide et au survol) ; un choix PyroWave qui n'est plus offert est gardé, « Auto » coché s'applique. Pour l'hôte seulement (un invité, un ami : le format d'Auto). « Décodage PyroWave » s'ajoute aux Statistiques, avec « Images perdues ».

| Où | Français | English |
|---|---|---|
| Aide de « Format vidéo », PyroWave choisi | « Presque aucun délai de compression, mais 5 à 10 fois plus de débit que HEVC. Fait pour un câble Ethernet. » | “Almost no compression delay, but 5 to 10 times the bitrate of HEVC. Made for an Ethernet cable.” |
| Aide de « Format vidéo », Auto, par câble | « Auto : PyroWave, car cet appareil est relié par câble. Sinon HEVC. » | “Auto: PyroWave, because this device is connected by cable. Otherwise HEVC.” |
| Aide de « Format vidéo », Auto, sans câble (ordinateur qui le propose) | « Auto : HEVC. PyroWave est pris seulement quand cet appareil est relié par câble. » | “Auto: HEVC. PyroWave is only used when this device is connected by cable.” |
| Avertissement sous le choix, Wi-Fi | « En Wi-Fi, PyroWave peut saccader : il lui faut environ 300 Mbit/s en 1080p. Gardez « Auto » si vous n'êtes pas sûr. » | “On Wi-Fi, PyroWave may stutter: it needs about 300 Mbit/s at 1080p. Keep “Auto” if you're not sure.” |
| Avertissement sous le choix, relais | « Hors de chez vous, PyroWave passe par le relais et par votre connexion Internet : l'image risque de saccader. Gardez « Auto » si vous n'êtes pas sûr. » | “Away from home, PyroWave goes through the relay and your internet connection: the picture may stutter. Keep “Auto” if you're not sure.” |
| Bandeau au début de la session (Wi-Fi ou relais, PyroWave choisi ; disparaît après 8 s ou à la croix) | titre « PyroWave en Wi-Fi » / « PyroWave hors de chez vous » ; « L'image peut saccader. » ; bouton « Passer en HEVC » (relance l'image en HEVC, garde le choix pour la session seulement) | “PyroWave on Wi-Fi” / “PyroWave away from home”; “The picture may stutter.”; “Switch to HEVC” |
| Bandeau quand le réseau sature (PyroWave : 5 s de pertes ou d'attente d'affilée, avis `PyroWaveStrained` du cœur ; une fois par session, hôte seulement ; même forme que celui du début, 8 s ou la croix) | titre « Le réseau sature » ; « L'image peut saccader. » ; bouton « Passer en HEVC » (le même que ci-dessus) | “The network is saturated”; “The picture may stutter.”; “Switch to HEVC” |
| PyroWave ne s'ouvre pas sur l'appareil (décodeur ou carte graphique en échec au début de l'image) | l'image repart aussitôt dans le format qu'aurait pris Auto, pour cette session seulement (le réglage ne change pas) ; avis bref, une fois : « Image en {format} : PyroWave n'a pas pu démarrer sur cet appareil. » ; la barre et les Statistiques disent le format reçu | “Picture in {format}: PyroWave couldn't start on this device.” |
| Définition ramenée (bandeau, et Statistiques) | « Définition ramenée à {l} × {h} pour tenir dans {n} Mbit/s. » | “Resolution lowered to {w} × {h} to fit in {n} Mbit/s.” |
| Barre de session, PyroWave en Wi-Fi ou par le relais | puce ambre « PyroWave en Wi-Fi » / « PyroWave hors de chez vous » ; le format dit « PyroWave » | amber chip “PyroWave on Wi-Fi” / “PyroWave away from home” |
| Statistiques, ligne en plus | « Images perdues » « 0,8 % » | “Lost frames” |
| Texte net (4:4:4) avec PyroWave | aide : « Avec PyroWave, presque sans coût : seul le débit monte. » | “With PyroWave, almost free: only the bitrate goes up.” |
| Valeur inactive | « {nom} ne propose pas PyroWave. » ; « {cet appareil} ne sait pas décoder PyroWave. » | “{name} doesn't offer PyroWave.”; “{this device} can't decode PyroWave.” |
| Valeur inactive, Raspberry Pi ([pyrowave-client-pi.md](pyrowave-client-pi.md)) | Pi 4, 3, Zero 2 W : « Ce Raspberry Pi ne sait pas décoder PyroWave : il faut un Raspberry Pi 5. » ; Pi 5 sous Raspberry Pi OS : « Ce Raspberry Pi ne sait pas décoder PyroWave : il lui faut Raspberry Pi OS « Trixie », à jour. » ; Pi 5 sous KyberNow Link OS : « Ce Raspberry Pi ne sait pas décoder PyroWave. » | “This Raspberry Pi can't decode PyroWave: it takes a Raspberry Pi 5.”; “This Raspberry Pi can't decode PyroWave: it needs an up-to-date Raspberry Pi OS “Trixie”.”; “This Raspberry Pi can't decode PyroWave.” |
| Étiquette de la valeur, et carte « Cet appareil » du Pi | « carte graphique » (sur le Pi aussi : PyroWave passe par V3D, pas par le décodeur du Pi) ; ligne « PyroWave par la carte graphique » | “graphics card”; “PyroWave by the graphics card” |
| Client web, valeur inactive ([pyrowave-client-web.md](pyrowave-client-web.md)) | la raison, et ce qui peut l'arranger : « PyroWave est coupé sur {name} : Admin, Dépannage, « Réglages avancés ». » ; « La carte graphique de {name}, ou son pilote Vulkan, ne convient pas à PyroWave. » ; « {name} n'a pas pu vérifier sa carte graphique pour PyroWave. Réinstallez ou mettez à jour sa Station. » ; « Vérification de PyroWave dans ce navigateur… » ; « Le décodeur PyroWave ne s'est pas chargé. Rechargez la page. » ; « PyroWave a besoin de WebGPU : ce navigateur ne l'a pas, ou l'a coupé. Essayez Chrome ou Edge à jour. » ; « Ce navigateur n'a pas accès à la carte graphique, dont PyroWave a besoin. Vérifiez que l'accélération matérielle est allumée. » ; « Mettez la Station à jour pour lire PyroWave dans un navigateur. » | “PyroWave is turned off on {name}: Admin, Troubleshooting, “Advanced settings”.”; “{name}'s graphics card, or its Vulkan driver, isn't suitable for PyroWave.”; “{name} couldn't check its graphics card for PyroWave. Reinstall or update its Station.”; “Checking PyroWave in this browser…”; “The PyroWave decoder didn't load. Reload the page.”; “PyroWave needs WebGPU: this browser doesn't have it, or has it turned off. Try an up-to-date Chrome or Edge.”; “This browser can't use the graphics card, which PyroWave needs. Check that hardware acceleration is on.”; “Update the Station to read PyroWave in a browser.” |
| Client web, aide d'Auto (ordinateur qui le propose), après celle du format | « PyroWave se choisit à la main : un navigateur ne sait pas si cet appareil est relié par câble. » | “Pick PyroWave yourself: a browser can't tell whether this device is connected by cable.” |
| Client web, avertissement sous le choix, réseau inconnu (**proposé**, à la place de celui du Wi-Fi) | « Ce navigateur ne sait pas si vous êtes relié par câble. Sans câble Ethernet, PyroWave peut saccader : il lui faut environ 300 Mbit/s en 1080p. Gardez « Auto » si vous n'êtes pas sûr. » | “This browser can't tell whether you're connected by cable. Without an Ethernet cable, PyroWave may stutter: it needs about 300 Mbit/s at 1080p. Keep “Auto” if you're not sure.” |
| Client web, bandeau du début, réseau inconnu (**proposé**) | titre « PyroWave, réseau inconnu » ; « Sans câble Ethernet, l'image peut saccader. » ; bouton « Passer en {format} » | “PyroWave, unknown network”; “Without an Ethernet cable, the picture may stutter.”; “Switch to {format}” |
| Client web, après « Passer en {format} » | « Image relancée en {format} pour cette session. » | “Picture restarted in {format} for this session.” |
| Client web, Statistiques de la session, ligne en plus | « Décodage PyroWave » « 4,1 ms » | “PyroWave decoding” |
| Client web, « Ce navigateur » (rubrique Statistiques des réglages) | « PyroWave décodé par la carte graphique (WebGPU) » ; « PyroWave : pas dans ce navigateur » | “PyroWave decoded by the graphics card (WebGPU)”; “PyroWave: not in this browser” |
| Admin, carte « PyroWave » (Image et son) | titre « PyroWave », sous-titre « Une image presque sans délai, pour les appareils reliés par câble. » ; puce « Prêt · {carte graphique} » ou « Indisponible » ; interrupteur « Proposer PyroWave », aide « Vos appareils peuvent le choisir dans « Format vidéo ». En « Auto », ils le prennent tout seuls quand ils sont reliés par câble à votre réseau. » | “PyroWave”, “An almost delay-free picture, for devices connected by cable.”; “Ready · {GPU}” or “Unavailable”; “Offer PyroWave”, help “Your devices can pick it in “Video format”. On “Auto”, they use it by themselves when connected to your network by cable.” |
| Admin, « Débit maximal » | Auto ; 300 ; 500 ; 800 Mbit/s ; aide Auto : « Auto : selon la prise réseau de cet ordinateur, ici {n} Mbit/s. Au-delà, vos appareils baissent la définition plutôt que la netteté. » | “Maximum bitrate”; “Auto: based on this computer's network port, here {n} Mbit/s. Above that, your devices lower the resolution rather than sharpness.” |
| Admin, avertissement de la carte | « PyroWave compresse peu : il envoie 5 à 10 fois plus de données que HEVC. En Wi-Fi ou hors de chez vous, l'image peut saccader ; vos appareils vous préviennent avant. » | “PyroWave compresses little: it sends 5 to 10 times more data than HEVC. On Wi-Fi or away from home, the picture may stutter; your devices warn you first.” |
| Admin, indisponible (la première qui s'applique) | « Le pilote de la carte graphique ne donne pas Vulkan 1.3. Mettez-le à jour, puis redémarrez la Station. » ; « Cette carte graphique ne fait pas tourner PyroWave. » ; « PyroWave démarre avec la Station : redémarrez-la pour l'essayer. » ; « PyroWave n'a pas pu démarrer : {erreur}. » | “The graphics driver doesn't provide Vulkan 1.3. Update it, then restart the Station.”; “This graphics card can't run PyroWave.”; “PyroWave starts with the Station: restart it to try it.”; “PyroWave couldn't start: {error}.” |
| Admin, outil de vérification absent (`reason: "tool"`), « Réglages avancés » | « La Station n'a pas pu vérifier la carte graphique : réinstallez-la ou mettez-la à jour. HEVC et H.264 marchent normalement. » | “The Station couldn't check the graphics card: reinstall or update it. HEVC and H.264 work normally.” |
| Admin, Station Mac (puce Apple, encodeur Metal) | puce « Prêt · {puce} » (« Prêt · Apple M4 Max ») ; indisponible (`reason: "metal"`), à la place des deux premières : « La puce de ce Mac ne fait pas tourner PyroWave. » (puce d'avant la famille Apple7 : aucun Mac à puce Apple, donc en pratique jamais), puis les deux dernières comme sous Windows ; « Débit maximal » en Auto : la prise du Mac (Ethernet, ou débit du Wi-Fi) | chip “Ready · {chip}” (“Ready · Apple M4 Max”); unavailable (`reason: "metal"`), instead of the first two: “This Mac's chip can't run PyroWave.”, then the last two as on Windows; “Maximum bitrate” on Auto: the Mac's port (Ethernet, or the Wi-Fi rate) |
| Admin, Station Linux (encodeur Vulkan) | comme sous Windows : puce « Prêt · {carte graphique} », indisponible (`reason: "vulkan"`) avec les mêmes textes ; « Débit maximal » en Auto : la prise de la Station quand Admin la connaît | as on Windows: chip “Ready · {GPU}”, unavailable (`reason: "vulkan"`) with the same texts; “Maximum bitrate” on Auto: the Station's port when Admin knows it |
| Admin, sessions en cours | le format « PyroWave » et le débit ; puce « Ethernet » ou « Wi-Fi » ; « définition ramenée » quand c'est le cas | “PyroWave”, “Ethernet” or “Wi-Fi” chip; “resolution lowered” |

## Statistiques

**En session : trajet d'une image** / “Path of a frame”, dans toutes les apps (panneau « Statistiques » de la session, modèle : `SessionStats` de l'app Mac). Six étapes, médianes de la seconde écoulée, venues du cœur (`Second.chain`, `apps/core/src/latency.rs`) :

| Étape | Lieu | Aide | English |
|---|---|---|---|
| « Capture » | Sur l'ordinateur | « De la capture de l'image au début de son encodage » (la conversion HDR y est comprise) | “Capture”, “From capturing the frame to the start of its encoding” |
| « Encodage » | Sur l'ordinateur | « Compression de l'image par la carte graphique de l'ordinateur » | “Encoding”, “Frame compression by the computer's graphics card” |
| « Envoi » | Sur l'ordinateur | « Mise en paquets et départ sur le réseau » | “Sending”, “Packetising and sending over the network” |
| « Réseau » | Réseau | « Du départ de l'ordinateur à l'image complète reçue ici » | “Network”, “From leaving the computer to the full frame received here” |
| « Décodage » | Sur cet appareil | « Décompression de l'image par {cet appareil} » | “Decoding”, “Frame decompression by {this device}” |
| « Affichage » | Sur cet appareil | « Rendu et attente du prochain rafraîchissement de l'écran » | “Display”, “Rendering and waiting for the display's next refresh” |

- Lieux : « Sur l'ordinateur » / “On the computer”, « Réseau » / “Network”, « Sur {cet appareil} » / “On {this device}”, où {cet appareil} est le nom que l'app se donne ailleurs : « ce Mac », « cet iPhone », « cet iPad », « cette Apple TV », « ce téléviseur », « ce PC », « cet appareil » (Linux, Android) ; en anglais “this Mac”, “this iPhone”, “this iPad”, “this Apple TV”, “this TV”, “this PC”, “this device”.
- Une étape sans mesure (Station trop ancienne, première seconde) : « — ». Sans mesures de l'ordinateur, l'appareil garde ses propres temps de décodage et d'affichage.
- Appareils de bureau et à main : une cascade (chaque étape commence où la précédente finit, sur une échelle commune, un pointillé à la durée d'une image), les valeurs à droite, l'aide au survol ou à l'appui long.
- Téléviseurs et salon (Apple TV, LG, mode salon de Linux) : les six valeurs en une rangée lisible de loin, regroupées par lieu (« Sur l'ordinateur », « Réseau », « Sur ce téléviseur »), avec le total de chaque lieu ; pas d'aide.
- La ligne « Image » dit « HDR » quand l'image l'est (« 3840 × 2160 · HEVC · HDR · 120 i/s ») : en allumant et éteignant le HDR depuis la barre, on voit quelle étape change.

**Dernière session** / “Last session”, sur le modèle de la carte de l'app Mac (`FrameRuler`) :

- en grand, la médiane : « 8,9 ms » et « médiane » / “median” ;
- une règle en millisecondes, de 0 à 20 ms (plus si la mesure dépasse), avec les repères « 160 Hz », « 120 Hz » et « 60 Hz » à la durée d'une image à ces fréquences (6,25 ; 8,33 ; 16,67 ms), et une bande de la médiane au 95e centile ;
- « 95 % des images sous 14,2 ms » / “95% of frames under 14.2 ms” ;
- la durée et le moment : « 42 min · hier » / “42 min · yesterday” ;
- ce qui a été transmis : « 2560 × 1440 · 120 Hz · HEVC · 80 Mbit/s » ; avec plusieurs écrans, leur nombre d'abord, puis l'écran principal et le débit total : « 3 écrans · 3840 × 2160 · 160 Hz · HEVC · 120 Mbit/s » ; « HDR » après le format quand un écran au moins l'était (« 3840 × 2160 · 120 Hz · HEVC · HDR · 80 Mbit/s ») ; ce nombre est celui des écrans que l'ordinateur a pris (ceux qu'il n'a pas pu créer n'y sont pas), le même dans la barre de session, les statistiques de session et la dernière session ;
- aide : « Le délai entre l'ordinateur et cet écran. Sous un repère, l'image arrive avant l'image suivante à cette fréquence. » / “The delay between the computer and this screen. Below a mark, the picture arrives before the next frame at that refresh rate.”
- sans session : « Pas encore de session sur cet ordinateur. » / “No session on this computer yet.”

Données gardées par l'app pour chaque ordinateur, à la fin de chaque session d'au moins 3 s : médiane, 95e centile, durée, date, nombre d'écrans, définition et fréquence de l'écran principal, format, débit.

**Cet ordinateur** / “This computer” : « Système » / “System”, « Carte graphique » / “Graphics card”, « Adresse » / “Address” (adresse et port d'Admin), « Empreinte » / “Fingerprint” (quatre premiers groupes).

## Station

| Élément | Français | English |
|---|---|---|
| Version | « KyberNow Station 0.5.0 » puis « À jour » ou « Version 0.5.1 disponible » | “KyberNow Station 0.5.0”, “Up to date” or “Version 0.5.1 available” |
| Admin, appareil de bureau ou à main | bouton « Ouvrir Admin » ; aide : « Admin s'ouvre dans votre navigateur et demande son mot de passe. Le navigateur peut signaler le certificat : la Station signe elle-même sa connexion, c'est normal. » | “Open Admin”; “Admin opens in your browser and asks for its password. The browser may warn about the certificate: the Station signs its own connection, this is expected.” |
| Admin, téléviseur et salon | QR code de `https://adresse:port/` ; « Scannez ce code avec votre téléphone pour ouvrir Admin. » et l'adresse en clair | “Scan this code with your phone to open Admin.” |
| Redémarrer | bouton « Redémarrer la Station » ; aide : « Environ 30 secondes. Une session en cours sera coupée. » | “Restart the Station”; “About 30 seconds. A session in progress will be cut off.” |
| Mettre à jour (version installable) | bouton « Mettre à jour la Station » ; aide : « Version {v}. Environ une minute. Une session en cours sera coupée. » | “Update the Station”; “Version {v}. About a minute. A session in progress will be cut off.” |
| Version qui exige l'installateur | « La version {v} s'installe sur l'ordinateur, avec KyberNow-Station-Setup.exe. » | “Version {v} installs on the computer, with KyberNow-Station-Setup.exe.” |
| Un appareil est en session | titre « {appareil} est connecté », message « Redémarrer la Station coupera sa session. » (ou « La mise à jour coupera sa session. »), boutons « Redémarrer quand même » / « Mettre à jour quand même » et « Annuler » | “{device} is connected”, “Restarting the Station will end its session.” / “The update will end its session.”, “Restart anyway” / “Update anyway”, “Cancel” |
| Pendant | « La Station redémarre… », « Mise à jour de la Station… » | “The Station is restarting…”, “Updating the Station…” |
| Après | « La Station a redémarré. », « KyberNow Station {v} est en place. » | “The Station has restarted.”, “KyberNow Station {v} is installed.” |
| Trop tôt | « La Station vient de redémarrer. Réessayez dans une minute. » | “The Station has just restarted. Try again in a minute.” |
| La Station tarde à revenir | « La Station tarde à revenir. Ouvrez Admin pour en savoir plus. » | “The Station is taking a while to come back. Open Admin to find out more.” |
| La mise à jour échoue | « La mise à jour n'a pas abouti. Ouvrez Admin pour en savoir plus. » | “The update did not complete. Open Admin to find out more.” |
| Station trop ancienne | « Pour redémarrer ou mettre à jour la Station depuis cet appareil, mettez-la d'abord à jour depuis Admin. » | “To restart or update the Station from this device, first update it from Admin.” |
| Compte | « Compte » : l'identifiant ; appareil ajouté par code : « Accès propre à cet appareil » | “Account”; “This device's own access” |
| Retirer | bouton « Retirer cet ordinateur » ; confirmation « Retirer {nom} de cet appareil ? Vous pourrez l'ajouter à nouveau. », boutons « Retirer » et « Annuler » | “Remove this computer”; “Remove {name} from this device? You can add it again later.”, “Remove”, “Cancel” |

Le redémarrage et la mise à jour passent par Admin (`POST /api/stream/station/restart` et `/update`, voir [server/README.md](../server/README.md)) ; l'app suit ensuite l'état de la Station par `GET /api/stream/info` jusqu'à son retour. Tout appareil ajouté peut le faire.

Le réveil par le réseau : Admin donne dans `GET /api/stream/info` les cartes réseau de l'ordinateur (adresse MAC, adresse IPv4, adresse de diffusion) ; l'app les garde pour chaque ordinateur et le cœur envoie le paquet de réveil. Sur iPhone, iPad et Apple TV, l'envoi en diffusion demande une autorisation d'Apple : l'app envoie aussi le paquet directement à la dernière adresse connue, qui ne réveille pas toujours.

### Réveil par un autre ordinateur

Règle, droits et routes : [reveil.md](reveil.md). « Réveiller l'ordinateur » ne change pas : l'app envoie elle-même, et demande en même temps à vos autres ordinateurs, allumés sur le même réseau, y compris hors de chez vous. Hors ligne, un texte du cœur prend la place de la phrase du profil (Admin répond lui-même quand il refuse) :

| Quand | Français | English |
|---|---|---|
| Demande partie d'un autre ordinateur | « Demande envoyée par {ordinateur}. Le démarrage peut prendre une minute. » | “Request sent by {computer}. Starting up can take a minute.” |
| Demande partie de l'appareil | « Demande envoyée par cet appareil. Le démarrage peut prendre une minute. » | “Request sent by this device. Starting up can take a minute.” |
| Pas revenu au bout de 2 min | « {ordinateur} a envoyé la demande, mais rien ne prouve que {nom} l'a reçue. Vérifiez qu'il est en veille, relié à la box par un câble, et que le réveil par le réseau y est activé. » ; envoyée par l'appareil : pourquoi aucun autre ordinateur n'a pu, puis la même vérification | “{computer} sent the request, but nothing proves that {name} received it. Check that it is asleep, connected to the router by cable, and has wake over the network turned on.” |
| Station allumée à jour, mais pas pour cet appareil | « {ordinateur} est allumé, mais ne prend pas les demandes de réveil de cet appareil. » | “{computer} is on, but does not take wake requests from this device.” |
| Station allumée trop ancienne | « Mettez à jour KyberNow Station sur {ordinateur} pour qu'il puisse réveiller vos autres ordinateurs. » | “Update KyberNow Station on {computer} so that it can wake your other computers.” |

**Jamais « réveillé »** : « {nom} est en ligne » vient de l'ordinateur lui-même, une fois revenu.

## Mise à jour des Stations

Les apps proposent la mise à jour de la Station là où on la voit, sans attendre qu'on ouvre les Réglages : un bandeau sur l'accueil et, au premier lancement après une mise à jour de l'app, un avis qui reprend toutes les Stations à mettre à jour. La rubrique « Station » des réglages reste la même. Toutes les apps Link sauf le client web (`/link`, qui n'appaire pas d'ordinateur).

**Qui le voit** : les mêmes que « Mettre à jour la Station » des réglages, c'est-à-dire un ordinateur appairé sur cet appareil, ou un ordinateur d'un compte KyberNow avec le droit « Administrer » (`admin`). Jamais un invité du partage, un prêt, ni « Regarder » seul. Le calcul est celui du cœur (`station_offer`), pareil partout.

**Quand** : ce que la Station annonce (`GET /api/stream/info`, `station.update`), relu comme aujourd'hui. La Station vérifie seule toutes les 6 heures ; l'app lui demande de vérifier tout de suite (`POST /api/stream/station/check`) quand la version de l'app a changé depuis sa dernière demande à cet ordinateur, ou quand la Station est plus ancienne que l'app, au plus une fois par jour et par ordinateur, jamais en session. Une Station qui ne connaît pas cette route (avant la 0.11.3) n'est pas relancée : on se fie à son annonce.

**Hors de chez vous**, l'app ne demande au relais que la présence de ses ordinateurs : elle ne connaît donc pas leur version. `station_offer::look_away` lit leur annonce par le tunnel, une fois par jour et par ordinateur, ou quand la version de l'app a changé, jamais en session. Il demande aussi à la Station de vérifier si l'appareil en a le droit par ce chemin (compte KyberNow avec « Administrer ») ; pour les autres appareils qui peuvent la mettre à jour chez eux, l'annonce suffit. Un appareil ajouté sans confiance, ou par une invitation, ne reçoit rien. Un refus est noté : plus de lecture pendant deux heures. Le bandeau s'affiche ensuite comme ci-dessous (« Bandeau, hors de chez vous »). Dans les apps : lots d'habillage.

| Élément | Français | English |
|---|---|---|
| Bandeau de l'accueil, ordinateur choisi | sous la rangée « Se connecter » et profils, sur toute sa largeur ; icône de flèche vers le haut ; « KyberNow Station {v} est disponible pour cet ordinateur. Environ une minute. » ; boutons « Mettre à jour » (le principal) et « Plus tard » | under the “Connect” and profiles row; “KyberNow Station {v} is available for this computer. About a minute.”; “Update”, “Later” |
| Bandeau, pendant | « Mise à jour de la Station… », indicateur, sans bouton ; puis l'avis bref « KyberNow Station {v} est en place. » et le bandeau s'en va | “Updating the Station…”; then “KyberNow Station {v} is installed.” |
| Bandeau, un appareil est en session | la confirmation des réglages (« {appareil} est connecté », « La mise à jour coupera sa session. », « Mettre à jour quand même », « Annuler ») | the settings' confirmation |
| Bandeau, échec | le texte des réglages dans le bandeau (« La mise à jour n'a pas abouti. Ouvrez Admin pour en savoir plus. », « La Station tarde à revenir… », « Trop tôt… »), bouton « Réessayer » et « Plus tard » | the settings' text, “Try again”, “Later” |
| Bandeau, version qui exige l'installateur | « KyberNow Station {v} est disponible. Elle s'installe sur l'ordinateur, avec l'installateur. » ; seulement « Plus tard » | “KyberNow Station {v} is available. It installs on the computer, with the installer.”; only “Later” |
| Bandeau, hors de chez vous | l'appareil peut l'installer d'ici (compte avec « Administrer ») : comme à la maison, avec « KyberNow Station {v} est disponible pour cet ordinateur. Il sera injoignable quelques minutes, le temps de l'installer. » ; « Mettre à jour », « Plus tard ». Sinon : « KyberNow Station {v} est disponible. Installez-la chez vous depuis un appareil de confiance, ou devant l'ordinateur. » ; seulement « Plus tard ». Textes du cœur (`station_offer::banner_text`) ; les apps actuelles gardent leur phrase d'avant jusqu'à leur lot | “KyberNow Station {v} is available for this computer. It will be unreachable for a few minutes while it installs.”; “Update”, “Later”. Otherwise: “KyberNow Station {v} is available. Install it at home from a trusted device, or at the computer.”; only “Later” |
| Autres ordinateurs (rangée ou liste) | l'état suivi de « · Mise à jour » : « En ligne · Mise à jour » | “Online · Update” |
| « Plus tard » | le bandeau de cet ordinateur se cache pour cette version ; il revient au bout de 7 jours, ou tout de suite si une version plus récente sort ; la puce « · Mise à jour » reste | hides it for this version and this computer; back after 7 days or with a newer version |
| Avis après une mise à jour de l'app, une Station | fenêtre (feuille sur Mac, iPhone et iPad ; plein écran sur les téléviseurs) ; titre « {nom} a aussi une mise à jour » ; texte « KyberNow Link est passée en {app}. Mettez aussi la Station à jour : environ une minute, une session en cours sera coupée. » ; boutons « Mettre à jour la Station » et « Plus tard » | “{name} has an update too”; “KyberNow Link is now {app}. Update the Station too: about a minute, a session in progress will be cut off.”; “Update the Station”, “Later” |
| Avis, plusieurs Stations | titre « Vos Stations aussi ont une mise à jour » ; texte « KyberNow Link est passée en {app}. Mettez aussi vos ordinateurs à jour : environ une minute chacun, une session en cours sera coupée. » ; une ligne par ordinateur : le nom, « Version {v} », bouton « Mettre à jour » ; en bas « Tout mettre à jour » et « Plus tard » | “Your Stations have an update too”; “KyberNow Link is now {app}. Update your computers too: about a minute each, a session in progress will be cut off.”; “Version {v}”, “Update”; “Update all”, “Later” |
| Avis, une ligne pendant et après | « Mise à jour… » ; « À jour » ; un refus : son texte court sous le nom (« {appareil} est connecté », avec « Mettre à jour quand même ») ; quand toutes sont à jour, « Plus tard » devient « Fermer » | “Updating…”; “Up to date”; “Close” |

Règles :

- Un seul bandeau à la fois sous la rangée « Se connecter » : la mise à jour de la Station passe avant les invitations au compte KyberNow (maquettes de l'accueil), qui attendent qu'elle soit faite ou remise à plus tard.
- Le bandeau ne s'affiche que pour l'ordinateur choisi, en ligne ou hors de chez vous ; jamais pendant une session (ni dans la barre de session). Hors ligne : rien.
- L'avis après une mise à jour de l'app : une fois par version de l'app, pas au tout premier lancement (l'app garde la version lancée ; sans version gardée mais avec au moins un ordinateur connu, elle vient de la 0.11.2 ou d'avant : c'est une mise à jour, `station_offer::BEFORE_NOTICE`) ; l'app demande d'abord aux ordinateurs en ligne sur le réseau de vérifier (10 secondes au plus), puis n'affiche l'avis que s'il reste au moins une Station à mettre à jour qu'elle peut installer. Les ordinateurs hors de chez vous ou qui exigent l'installateur n'y sont pas (leur bandeau suffit). Si une session s'ouvre d'elle-même au lancement, l'avis attend le retour à l'accueil. « Plus tard » dans l'avis vaut « Plus tard » pour chaque Station de la liste.
- « Tout mettre à jour » met les Stations à jour l'une après l'autre ; un refus (session en cours) laisse sa ligne avec « Mettre à jour quand même » et passe à la suivante.
- Mettre à jour suit ensuite la Station comme les réglages (`GET /api/stream/info` jusqu'à son retour dans la nouvelle version).
- « Plus tard » est gardé sur l'appareil, par ordinateur : la version et la date.
- Téléviseurs et salon : le bandeau prend le focus après « Se connecter » (flèche bas) ; l'avis met le focus sur le bouton principal.

Contrat d'Admin : `POST /api/stream/station/check` (même droit que « Mettre à jour », sur le réseau comme par le relais : [droits.md](droits.md)) demande au flux des mises à jour la dernière version tout de suite, au plus une fois par 10 minutes (sinon le résultat gardé), et répond `{"ok": true, "station": …}` (le même objet que `station` d'`info`). Cœur : `Console::station_check`, et le module `station_offer` (bandeau, avis, quand demander la vérification).

## Icône près de l'horloge (Mac, Windows)

Les apps Mac et Windows ont une icône près de l'horloge : dans la barre des menus sur Mac, dans la zone de notification sur Windows. Elle reste tant que l'app tourne, fenêtre ouverte ou fermée, et donne accès à tout ce qu'il faut pour se connecter vite.

- **Dessin** : le symbole de KyberNow Link seul (état `now` de [brand/v2](../brand/v2/README.md)), d'une seule couleur : image modèle sur Mac (le système la teinte), blanche ou noire selon le thème de la barre des tâches sur Windows. Il ne ressemble pas à l'icône de KyberNow Station (la tuile en couleur et sa pastille) : sur un PC qui a les deux, deux icônes. En session, le symbole s'allume (variante distincte, lisible en petit). Infobulle : « KyberNow Link », en session « KyberNow Link · en session sur {nom} » / “KyberNow Link · in session on {name}”, sur plusieurs ordinateurs « KyberNow Link · en session sur {n} ordinateurs » / “KyberNow Link · in session on {n} computers”.
- **Dessin sur Mac depuis la 0.90** : sept états, d'une seule couleur, lisibles sans elle (`brand/v3/produits/icones-systeme/mac`). Plusieurs à la fois, le premier de cette liste : une demande attend, enregistrement, prêté, en session, mise à jour, aucun ordinateur en ligne, au repos. L'infobulle et VoiceOver disent l'état.
- **Clic** : sur Mac, un clic ouvre le **panneau**, un clic droit (ou Ctrl + clic) le menu.
- **Windows, depuis la 0.90** : les signes et les états de « États de l'icône près de l'horloge », plus bas. Clic gauche, le panneau, tout de suite ; clic droit, le menu ; double clic, la fenêtre. Le panneau montre la session et ses mesures, les ordinateurs avec leur commande, les derniers jeux et apps, puis « Ouvrir KyberNow Link », « Ajouter ou rejoindre » et « Compte, réglages, quitter ». Une seule commande pleine à la fois ; aucune quand il dit autre chose d'abord (mise à jour, demande, ordinateur prêté). Le nom d'un ordinateur ouvre sa page : profil, réglages, Admin, Station. Les commandes de la session sont groupées dans « Commandes de la session » ; un invité et un ami les ont dans la barre de session et dans le menu. « Garder le son » seulement avec une autre session.

### Panneau (Mac)

Sous l'icône, 392 points de large, au thème de l'app. Il se ferme par Échap, un clic ailleurs ou une action qui mène ailleurs ; Échap et la flèche gauche remontent d'abord d'un niveau. Les commandes sont celles du menu, avec les mêmes mots.

- **En tête** : « Vos ordinateurs » et leur compte (« Deux en ligne, un hors ligne » / “Two online, one offline”) ; ou la session, ses mesures, son image, « Afficher » et « Se déconnecter » (« Rendre l'ordinateur », « Quitter le partage »).
- **Une carte**, quand quelque chose attend : d'abord quelqu'un qui demande à rejoindre ou à emprunter (« Afficher » mène à la demande, dans la session ou à l'accueil), sinon une version de l'app, avec « Mettre à jour » et « Plus tard » (jusqu'à la version suivante).
- **Les ordinateurs** : dernière image, état, un seul bouton (« Se connecter », « Réveiller », « Réessayer », « Afficher », « Reprendre » pour un ordinateur prêté). Le premier ordinateur prêt a le seul bouton plein, si rien d'autre n'attend. Un clic sur la ligne ouvre ses profils, ses réglages, Admin et sa Station.
- **En bas** : « Commandes de la session » pendant une session, « Ouvrir KyberNow Link », « Ajouter ou rejoindre », « Compte, réglages, quitter ».

### Menu

De haut en bas. Pendant une session, d'abord (avec plusieurs ordinateurs, pour la session de la fenêtre active) :

| Élément | Français | English |
|---|---|---|
| En-tête (inactif) | « En session sur {nom} » | “In session on {name}” |
| Mesures (inactif, mis à jour menu ouvert) | « 12,4 ms · 60 i/s · 80 Mbit/s » : la latence comme dans la barre de session, au dixième, les images par seconde et le débit ; « — » pour ce qui n'est pas encore mesuré ; avant la première image, l'étape de la connexion | “12.4 ms · 60 fps · 80 Mbit/s” |
| Plein écran (coché en plein écran ; absent avec plusieurs écrans) | « Plein écran » | “Full screen” |
| Souris | « Souris » ▸ « Auto », « Souris du bureau », « Souris des jeux » (l'ordre des réglages), le mode de l'ordinateur coché ; choisir un mode l'applique tout de suite et le garde pour cet ordinateur | “Mouse” ▸ “Auto”, “Desktop mouse”, “Game mouse” |
| Mesures en direct | « Statistiques » (le panneau des statistiques de la barre ; Mac : en bas à droite de l'image ; Windows : la barre de session s'affiche avec lui et reste jusqu'au passage du pointeur ; un second clic les cache) | “Statistics” |
| Raccourcis | « Raccourcis » (Mac : « Raccourcis… »), juste après « Statistiques » : la liste, sur l'image de la session (voir « Raccourcis ») | “Shortcuts” (Mac: “Shortcuts…”) |
| Enregistrement (Station qui enregistre) | « Enregistrer la session » ; pendant : « Arrêter l'enregistrement (02:14) » | “Record the session”; “Stop recording (02:14)” |
| Fin | « Se déconnecter » | “Disconnect” |

Puis vos ordinateurs, dans l'ordre de l'accueil : « {nom} — En ligne », « {nom} — Hors ligne », « {nom} — Recherche… » (“{name} — Online”, “Offline”, “Searching…”), chacun précédé d'un petit point de couleur : vert en ligne, rouge hors ligne, ambre pendant le réveil et pendant un redémarrage ou une mise à jour de la Station, gris pendant la recherche (couleurs d'état de [brand/v2](../brand/v2/tokens/kybernow.css), `--kn-ok`, `--kn-bad`, `--kn-warn`, `--kn-faint`, en version claire ou sombre selon le menu) ; le texte de l'état reste, la couleur seule ne suffit pas à tout le monde. Ceux qui sont en session sont cochés ; leur sous-menu commence par « Afficher » / “Show”, « Garder le son » / “Keep sound” (à partir de deux sessions ouvertes, coché quand il est allumé) et « Se déconnecter » / “Disconnect”. Chacun ouvre un sous-menu :

| Élément | Français | English |
|---|---|---|
| En ligne (et « Recherche… », comme le bouton de l'accueil) | « Se connecter ({profil}) », le profil de l'ordinateur ; inactif quand quatre ordinateurs sont déjà en session ; sur un ordinateur en session : voir ci-dessus | “Connect ({profile})”; “Disconnect” |
| Hors ligne | « Réveiller l'ordinateur » quand l'app connaît son adresse MAC, sinon « Réessayer » ; pendant le réveil : « Réveil de l'ordinateur… », inactif ; pendant un redémarrage ou une mise à jour de la Station : « Se connecter ({profil}) », inactif (elle revient d'elle-même) | “Wake the computer”, “Try again”, “Waking the computer…” |
| Profil | « Profil » ▸ « Jeu », « Bureau », « Max », celui de l'ordinateur coché ; « Personnalisé » coché et inactif quand les réglages s'en écartent. Choisir un profil l'applique comme sur l'accueil (en session, tout de suite, comme le menu de la barre) | “Profile” ▸ “Game”, “Desktop”, “Max”, “Custom” |
| Réglages | « Réglages » (Mac : « Réglages… ») : la fenêtre s'ouvre sur les réglages de l'ordinateur | “Settings” (Mac: “Settings…”) |
| Admin (en ligne) | « Ouvrir Admin » | “Open Admin” |
| Redémarrer (en ligne, Station 0.5.0 et après) | « Redémarrer la Station » ; pendant : « La Station redémarre… », inactif | “Restart the Station”; “The Station is restarting…” |
| Mettre à jour (version qui s'installe depuis un appareil) | « Mettre à jour la Station ({v}) » ; pendant : « Mise à jour de la Station… », inactif | “Update the Station ({v})”; “Updating the Station…” |

Les groupes du menu sont séparés d'un trait. Pendant une session, « Réglages » et « Ajouter un ordinateur » montrent l'accueil par-dessus la session (Mac et Windows : l'accueil ne sert plus de fenêtre de session).

Redémarrer et mettre à jour suivent la rubrique **Station** : même confirmation quand un appareil est en session (« {appareil} est connecté », « Redémarrer quand même », « Annuler »), même suivi, mêmes textes à la fin.

En bas :

| Élément | Français | English |
|---|---|---|
| Compte (Windows et Mac, avec un compte) | « Compte : {nom} » ▸ « Gérer le compte », « Changer de compte », « Se déconnecter » ; avec plusieurs comptes, une ligne par compte ; mêmes actions que le bouton du compte de l'accueil | “Account: {name}” ▸ “Switch account”, “Manage account”, “Sign out” |
| Fenêtre | « Ouvrir KyberNow Link » | “Open KyberNow Link” |
| Ajout | « Ajouter un ordinateur » (Mac : « Ajouter un ordinateur… ») | “Add a computer” (Mac: “Add a computer…”) |
| Réglages de l'app | « Réglages de l'app » (Mac : « Réglages de l'app… ») | “App settings” (Mac: “App settings…”) |
| Mise à jour de l'app | Mac : « Rechercher des mises à jour… » ; Windows : « Version {v} disponible » quand une version attend (ouvre les réglages de l'app), sinon « Rechercher des mises à jour » (ouvre les réglages de l'app et lance la recherche) | “Check for updates…”; “Version {v} available”; “Check for updates” |
| Quitter | « Quitter KyberNow Link » ; les sessions en cours se terminent d'abord, quelques secondes au plus (5 s sur Windows) : ensuite l'app se ferme quand même | “Quit KyberNow Link” |

### Fenêtre et démarrage

- Fermer la fenêtre de l'accueil ne quitte pas l'app : elle continue dans l'icône. On la quitte par « Quitter KyberNow Link » (Mac : aussi ⌘Q et le Dock). Fermer la fenêtre de la session, c'est toujours se déconnecter.
- La première fois que la fenêtre se ferme, une notification le dit, une seule fois : « KyberNow Link est toujours là » / “KyberNow Link is still here”, « Vos ordinateurs vous attendent dans la barre des menus. » / “Your computers are waiting in the menu bar.” (Windows : « … dans la zone de notification, près de l'horloge (sous la flèche ^ si Windows l'a rangée). » / “… in the notification area, next to the clock (under the ^ arrow if Windows tucked it away).” : Windows 11 range d'abord une nouvelle icône sous cette flèche).
- Mac : l'icône du Dock n'est là que tant qu'une fenêtre est ouverte (accueil, réglages, session) ; sans fenêtre, l'app ne vit que dans la barre des menus. Rouvrir l'app (Finder, Launchpad, Spotlight) ouvre l'accueil.
- **Ouvrir à l'ouverture de session** / “Open at login”, dans les Réglages de l'app, coché par défaut (dès le premier lancement de la version qui l'apporte ; une désactivation faite dans le système, Réglages Système ou Gestionnaire des tâches, est respectée). Aide : « KyberNow Link démarre avec votre Mac, sans fenêtre : vos ordinateurs vous attendent dans la barre des menus. » / “KyberNow Link starts with your Mac, without a window: your computers wait for you in the menu bar.” (Windows : « … démarre avec Windows, … dans la zone de notification. » / “… starts with Windows, … in the notification area.”). Lancée ainsi, l'app démarre sans fenêtre, dans l'icône seule.
- **Démarrage (Mac)** : la fenêtre se montre avec sa première image. Ordinateur en ligne : le bloc s'allume, le trait passe, la dernière image vient, puis l'accueil, en 640 ms ; sinon le bloc reste éteint et l'accueil arrive en 560 ms. Mouvement réduit : un fondu. Rien n'attend le réseau. Les temps sont ceux du cœur (`STARTUP_*`).
- **Tout premier lancement (Mac)** : trois étapes, « Réseau », « Votre compte », « Vos ordinateurs ». macOS demande l'accès au réseau local à la première recherche : l'app l'explique d'abord et **ne cherche rien avant « Continuer »**. Refusé : la page le dit, avec « Ouvrir Réglages Système » et « Continuer avec un compte ». Ouverte depuis l'image disque : « Copiez KyberNow Link sur ce Mac » passe avant. Qui avait déjà un ordinateur, une console, un compte, ou vu la bienvenue, ne voit pas ces étapes. Un lien ouvert à ce moment passe devant ; abandonné, les étapes reviennent. Une app d'essai ne propose jamais la copie.
- Fenêtre fermée, l'app continue de suivre vos ordinateurs (moins souvent qu'avec la fenêtre ouverte, et tout de suite à l'ouverture du menu) : le menu et les notifications sont à jour.

### Notifications

Des notifications du système, seulement quand l'app n'est pas au premier plan (pour la fin d'une session sans « Se déconnecter », aussi quand d'autres sessions continuent, même app au premier plan : voir « Plusieurs ordinateurs ») :

| Quand | Titre | Texte | Bouton |
|---|---|---|---|
| Une version de la Station est prête (une fois par version et par ordinateur) | « Mise à jour de la Station de {nom} » / “Station update for {name}” | « La version {v} est prête. Environ une minute ; une session en cours sera coupée. » / “Version {v} is ready. About a minute; a session in progress will be cut off.” ; version qui exige l'installateur : « La version {v} s'installe sur l'ordinateur, avec KyberNow-Station-Setup.exe. » | « Mettre à jour » / “Update” (aucun pour l'installateur) |
| L'ordinateur revient après « Réveiller l'ordinateur » | « {nom} est en ligne » / “{name} is online” | « Vous pouvez vous connecter. » / “You can connect now.” | « Se connecter » / “Connect” |
| Toujours rien au bout de 2 min de réveil | « {nom} ne répond toujours pas » / “{name} is still not responding” | le texte ci-dessus (« Réveil par un autre ordinateur »), à défaut « Vérifiez qu'il est branché au réseau et que le réveil est autorisé sur l'ordinateur (Admin › Système). » / “Check that it is plugged into the network and that waking is allowed on the computer (Admin › System).” | |
| Une session s'arrête sans « Se déconnecter » : un autre appareil ou Admin | « La session sur {nom} est terminée » / “The session on {name} has ended” | « Un autre appareil a pris la main, ou Admin y a mis fin. » / “Another device took over, or Admin ended it.” | « Reprendre la main » / “Take back control” |
| … une erreur | « La session sur {nom} s'est arrêtée » / “The session on {name} stopped” | la raison, en une phrase | « Reprendre » / “Resume” |
| Fin d'un redémarrage ou d'une mise à jour lancés depuis le menu, ou refus | le nom de l'ordinateur | les textes de la rubrique Station (« La Station a redémarré. », « KyberNow Station {v} est en place. », « La Station tarde à revenir… », « La mise à jour n'a pas abouti… », « La Station vient de redémarrer… », Station trop ancienne) | |

Un clic sur la notification ouvre l'app sur ce qu'elle annonce (l'accueil sur l'ordinateur, ou sa rubrique Station).

## Consoles PlayStation

Contrat : [playstation.md](playstation.md). Les consoles s'affichent à l'accueil avec les ordinateurs, dans la même rangée, avec leurs propres textes ; la session garde la barre, les statistiques et les raccourcis d'une session d'ordinateur.

Pour la console choisie, dans cet ordre :

| Élément | Français | English |
|---|---|---|
| État | « Allumée », « En veille », « Hors ligne », « Recherche… » | “On”, “In rest mode”, “Offline”, “Searching…” |
| Nom | le nom de la console | |
| Modèle | « PS5 », « PS4 » | |
| Jeu en cours | le nom du jeu, quand la console en annonce un | |
| Bouton principal, allumée | « Jouer » | “Play” |
| Bouton principal, en veille | « Réveiller et jouer » ; pendant le réveil : « Réveil de la console… » | “Wake and play”; while waking: “Waking the console…” |
| Bouton principal, pas encore associée | « Associer » | “Pair” |
| HDR | la puce « HDR » de la section HDR, mêmes règles | |

Dans la rangée : le nom et l'état. Une console trouvée sur le réseau et pas encore associée : « Sur le réseau » / “On your network”.

**Comptes et ajout d'une console.** Plusieurs comptes PlayStation Network sur un même appareil, chacun avec ses consoles ; une même console peut être associée avec plusieurs comptes (un profil par personne sur la console). Tout se gère dans la fenêtre d'ajout : dans les apps qui ont les consoles, le bouton de l'accueil, le menu et le titre de la fenêtre deviennent « Ajouter un ordinateur ou une console » / “Add a computer or a console”, et un onglet « PlayStation » vient après « Avec un compte d'ami ».

| Élément | Français | English |
|---|---|---|
| Onglet | « PlayStation » | “PlayStation” |
| Comptes, titre | « Comptes PlayStation Network » | “PlayStation Network accounts” |
| Une ligne par compte | le pseudo PSN (lu à la connexion Sony ; saisi à la main : le nom donné) ; dessous « {n} console(s) » ou « Aucune console » ; à droite « Renommer » et « Retirer » | the PSN online ID; “{n} console(s)” or “No console”; “Rename”, “Remove” |
| Aucun compte | « Aucun compte : ajoutez-en un pour associer une console. » | “No account: add one to pair a console.” |
| Ajouter | « Ajouter un compte » : l'étape Compte ci-dessous | “Add an account” |
| Déjà là | même identifiant qu'un compte gardé : son pseudo est mis à jour, sans doublon ; avis « Ce compte est déjà là. » | “This account is already here.” |
| Retirer | confirmation « Retirer le compte {nom} et ses {n} consoles ? » (une console : « … et sa console ? » ; aucune : « Retirer le compte {nom} ? »), texte « Ses associations sont effacées de cet appareil. Une console associée aussi avec un autre compte reste, avec cet autre compte. », boutons « Retirer » et « Annuler » | “Remove the account {name} and its {n} consoles?”, “Its pairings are erased from this device. A console also paired with another account stays, with that other account.”, “Remove”, “Cancel” |
| Consoles, titre | « Consoles sur ce réseau » ; vide : « Aucune console trouvée. Allumez-la ou mettez-la en veille, ou saisissez son adresse dans « Par adresse ». » | “Consoles on this network”; “No console found. Turn it on or put it in rest mode, or enter its address in “By address”.” |
| Une ligne par console trouvée | nom, modèle, état ; pas associée : « Associer » ; associée : « Associée : {pseudos} » et « Associer avec un autre compte » (seulement s'il reste un compte qui n'y est pas associé) | “Pair”; “Paired: {online IDs}”, “Pair with another account” |

Les consoles trouvées apparaissent aussi dans « Sur ce réseau », avec les ordinateurs (ligne « {nom} · PS5 », même bouton « Associer »), et à l'accueil (« Sur le réseau »).

**Par adresse** : le même champ que pour un ordinateur, aide « L'adresse d'un ordinateur, ou d'une console PlayStation (par un VPN ou depuis un autre réseau). » L'app cherche à la fois une Station et une console à cette adresse ; une console qui répond (allumée ou en veille) ouvre son association. Son adresse est retenue : la console est ensuite cherchée en direct à cette adresse, en plus du réseau local. La console est cherchée d'abord (1,5 s, une Station et une console ne répondent pas à la même adresse), puis la Station comme avant. Rien ne répond : le texte habituel de l'onglet ; une adresse seule, sans port d'Admin, qui ne répond pas : « Console injoignable. ».

**Association** (depuis l'onglet, « Sur ce réseau », « Par adresse » ou la carte de l'accueil) :

| Étape | Français | English |
|---|---|---|
| Choix du compte (deux comptes ou plus pas encore associés à cette console) | « Avec quel compte ? », une ligne par compte, et « Ajouter un compte » ; un seul compte possible : étape sautée ; aucun compte : l'étape Compte | “Which account?”, “Add an account” |
| Compte | « Connectez-vous au compte PlayStation Network à associer. KyberNow lit seulement l'identifiant et le pseudo du compte, une seule fois. » Bouton : « Se connecter à PlayStation Network » ; lien : « Saisir l'identifiant à la main » | “Sign in to the PlayStation Network account to pair. KyberNow only reads the account's ID and online ID, once.” Button: “Sign in to PlayStation Network”; link: “Enter the ID by hand” |
| Saisie à la main | Champs : « Identifiant du compte » et « Nom » (« Pour le reconnaître dans la liste. ») ; bouton : « Continuer » | Fields: “Account ID”, “Name” (“To recognise it in the list.”); button: “Continue” |
| Identifiant non lu | « Identifiant du compte non lu : réessayez, ou saisissez-le à la main. » | “Couldn't read the account ID: try again, or enter it by hand.” |
| Code | dessus, « Compte : {pseudo} » ; « Sur la console : Réglages › Système › Lecture à distance › Associer un appareil. Saisissez le code affiché. » Champ : « Code à 8 chiffres » ; bouton : « Associer » | “Account: {online ID}”; “On the console: Settings › System › Remote Play › Link Device. Enter the code shown.” Field: “8-digit code”; button: “Pair” |
| Pas de réponse | « La console ne répond pas : gardez l'écran « Associer un appareil » ouvert. » | “The console isn't answering: keep the “Link Device” screen open.” |
| Code refusé | « Code refusé : il change toutes les 5 minutes. » | “Code refused: it changes every 5 minutes.” |
| Compte refusé | « La console refuse ce compte. » | “The console refuses this account.” |
| Injoignable | « Console injoignable. » | “Console unreachable.” |

Un compte lu pendant une association est gardé, même si l'association échoue ensuite.

**Plusieurs appareils** ([playstation.md](playstation.md#plusieurs-appareils)) :

| Élément | Français | English |
|---|---|---|
| Onglet PlayStation, sous les comptes (appareil qui a des comptes) | « Envoyer à un appareil » : la liste des appareils du réseau qui attendent un envoi (« {nom} · Apple TV », « {nom} · LG »…) ; vide : « Aucun appareil en attente. Sur la télé ou l'autre appareil : Ajouter une console › Recevoir d'un autre appareil. » | “Send to a device”; “No device waiting. On the TV or the other device: Add a console › Receive from another device.” |
| Envoi, code | « Saisissez le code affiché sur {nom}. » Champ : « Code à 6 chiffres » ; bouton : « Envoyer » ; fait : « Comptes et consoles envoyés à {nom}. » ; code faux : « Code refusé : vérifiez-le sur {nom}. » ; injoignable : « {nom} ne répond plus. » | “Enter the code shown on {name}.” Field: “6-digit code”; button: “Send”; “Accounts and consoles sent to {name}.”; “Code refused: check it on {name}.”; “{name} isn't answering any more.” |
| Onglet PlayStation (et premier écran d'une télé sans compte) | « Recevoir d'un autre appareil » : un code en grand (« 482 913 »), dessous « Sur votre Mac, votre PC ou votre téléphone : Ajouter un ordinateur ou une console › PlayStation › Envoyer à un appareil, puis saisissez ce code. » ; reçu : « {n} compte(s) et {n} console(s) reçus. » ; après 5 min : « Code expiré. » et « Nouveau code » | “Receive from another device”; “On your Mac, PC or phone: Add a computer or a console › PlayStation › Send to a device, then enter this code.”; “{n} account(s) and {n} console(s) received.”; “Code expired.”, “New code” |
| Apple, iCloud allumé | rien à faire : les comptes et les consoles arrivent seuls, comme les ordinateurs ; la carte iCloud des Réglages de l'app dit « Ordinateurs et consoles » | “Computers and consoles” |
| Télé (sans navigateur) | l'étape Compte propose « Recevoir d'un autre appareil » et « Saisir l'identifiant à la main » (pas de connexion Sony) | “Receive from another device”, “Enter the ID by hand” |

**À l'accueil**, une carte par console, quel que soit le nombre de comptes. Associée avec plusieurs comptes : une puce « {pseudo} » à côté du bouton principal ouvre le choix du compte (le profil avec lequel la console ouvre la partie) ; retenu par console ; associée avec un seul : pas de puce. Les réglages restent ceux de la console, pour tous ses comptes. La console ne reconnaît plus un compte : cette association est effacée, et « Associer » revient si c'était la dernière.

**Linux** (bureau, Steam Deck, salon, Raspberry Pi et KyberNow Link OS ; [apps/linux/README.md](../apps/linux/README.md#consoles-playstation)) : les textes ci-dessus, et ce qui est propre à l'app Linux (pas de fenêtre web ; le HDR seulement sur un bureau Wayland à gestion des couleurs, ni sur le Steam Deck, ni au salon, ni sur le Raspberry Pi et KyberNow Link OS, et sans écran « Réglage du HDR » ; la connexion dessinée en étapes comme celle d'un ordinateur) :

| Élément | Français | English |
|---|---|---|
| Ajout, bouton (sous les deux autres façons) | « PlayStation » | “PlayStation” |
| Compte, bureau : la page de Sony est ouverte dans le navigateur | titre « Se connecter à PlayStation Network » ; « La page de connexion de Sony s'est ouverte dans votre navigateur. Une fois connecté, Sony affiche une page presque vide : copiez son adresse (elle commence par https://remoteplay.dl.playstation.net) et collez-la ici. » ; champ « Adresse de la page de Sony » ; « Continuer » ; liens « Rouvrir la page de Sony », « Saisir l'identifiant à la main » | “Sign in to PlayStation Network”; “Sony's sign-in page opened in your browser. Once signed in, Sony shows an almost empty page: copy its address (it starts with https://remoteplay.dl.playstation.net) and paste it here.”; “Sony page address”; “Continue”; “Open Sony's page again”, “Enter the ID by hand” |
| Compte, sans navigateur (Deck, salon, OS) | « Recevez le compte d'un Mac, d'un PC ou d'un téléphone où il est déjà, ou saisissez son identifiant. » | “Receive the account from a Mac, PC or phone that already has it, or enter its ID.” |
| Onglet, sous « Recevoir d'un autre appareil » | « Les comptes et les consoles déjà associées d'un Mac, d'un PC ou d'un téléphone arrivent ici, sans refaire le code de la console. » | “Accounts and consoles already paired on a Mac, PC or phone come here, without the console's code again.” |
| Par adresse, une adresse seule | « Recherche… », puis « Console injoignable. » si rien ne répond | “Searching…”, “Console unreachable.” |
| Accueil, hors ligne | « Réessayer » (une recherche de plus, comme sur Mac) | “Try again” |
| Connexion (la capsule d'un ordinateur) | étapes « Réveil de la console » (en veille), « Connexion à la console », « Premières images » ; « Déconnexion… » à la fin | “Waking the console”, “Connecting to the console”, “First frames”; “Disconnecting…” |
| Réglages, sous-titres des rubriques | « Image » : « Ce que la console envoie. Les réglages valent pour la partie suivante. » ; « Commandes » : « Le clavier, la souris et la DualSense changent tout de suite pendant une partie. » | “What the console sends. Settings apply to the next game.”; “The keyboard, mouse and DualSense change at once during a game.” |
| Menu de la partie (manette) | tuiles « Reprendre », « Son », « Statistiques », « Manettes », « Réglages » (« Réglages de {nom} »), « Veille » (« Mettre la console en veille »), « Par le relais », « Se déconnecter » (« Fin de la partie ») ; « Pendant ce menu, la console reçoit une manette au repos » ; légende « Options Create L1 R1 ouvre ce menu » | “Resume”, “Sound”, “Statistics”, “Controllers”, “Settings”, “Rest mode” (“Put the console in rest mode”), “Through the relay”, “Disconnect” (“Ends the game”); “While this menu is open, the console gets an idle controller”; “opens this menu” |

Comptes gardés d'une version précédente (un seul compte, sans pseudo) : « Compte PlayStation », à renommer, ou mis à jour en se reconnectant.

**Réglages de la console** (engrenage à côté du bouton principal, libellé accessible « Réglages de {nom} » / “Settings for {name}”, même présentation que les réglages d'un ordinateur) :

| Élément | Français | English |
|---|---|---|
| À l'accueil, à côté de la puce HDR | puce « Auto » ou « Personnalisé » (définition, images par seconde, débit ou format changés) ; un clic ouvre les réglages | “Auto” or “Custom” |
| Section | « Image » | “Picture” |
| Définition | « Définition » : « Auto », « 1080p », « 720p », « 540p », « 360p » ; aide d'Auto : « La plus haute que la console accepte : 1080p. » | “Resolution”: “Auto”…; “The highest the console accepts: 1080p.” |
| Images par seconde | « Images par seconde » : « 60 i/s », « 30 i/s » | “Frame rate”: “60 fps”, “30 fps” |
| Débit | « Débit » : « Auto » (aide : « Suit la définition. ») ou « {n} Mbit/s », de 2 à 100 | “Bitrate”: “Auto” (“Follows the resolution.”) or “{n} Mbit/s” |
| Format | « Format » : « Auto », « H.264 », « H.265 » ; aide d'Auto : « H.265 si cet appareil le lit. » ; aide de H.264 : « Sans HDR. » ; PS4 : réglage inactif, aide « La PS4 n'envoie que du H.264. » | “Format”: “Auto”, “H.264”, “H.265”; “H.265 if this device can play it.”; “No HDR.”; “The PS4 only sends H.264.” |
| Plein écran | « Ouvrir la partie en plein écran » (coché la première fois ; retenu aussi quand on quitte ou rejoint le plein écran pendant la partie) | “Open the game in full screen” |
| Agrandissement | « Agrandir l'image à la taille de l'écran », allumé par défaut, sauf sur batterie (« Éteint sur batterie. Vous pouvez l'allumer. »), avec l'aide « La console envoie du 1080p au plus : l'image est agrandie aux pixels de votre écran par la puce graphique du Mac. Coupé de lui-même si ce Mac est trop lent. » ; « Netteté », de 0 à 100 % par pas de 5 (40 % par défaut), grisée quand l'agrandissement est coupé ; les deux s'appliquent tout de suite à une partie en cours | “Upscale the picture to the screen size”, “The console sends 1080p at most: the Mac's graphics chip upscales the picture to your screen's pixels. Turns itself off if this Mac is too slow.”; “Sharpness” |
| Section | « Commandes » | “Controls” |
| Aide de la section | « Le clavier et la souris tiennent lieu de manette. Une manette branchée les remplace. » | “The keyboard and mouse stand in for a controller. A connected controller replaces them.” |
| Liste | une ligne par action de la manette, dans l'ordre du cœur (`Action::ALL`) : « Stick gauche vers le haut / le bas / la gauche / la droite », « Croix », « Rond », « Carré », « Triangle », « L1 », « R1 », « L2 », « R2 », « L3 », « R3 », « Croix directionnelle vers le haut / le bas / la gauche / la droite », « Options », « Create », « Bouton PS », « Pavé tactile », « Stick droit vers le haut / le bas / la gauche / la droite » ; à droite, ses touches (la lettre du clavier du Mac, ou « Clic gauche », « Clic droit », « Clic du milieu », « Bouton 4 », « Bouton 5 ») et « + » pour en ajouter une ; « Aucune » s'il n'y en a pas | “Left stick up / down / left / right”, “Cross”, “Circle”, “Square”, “Triangle”, …, “D-pad up / down / left / right”, “Options”, “Create”, “PS button”, “Touchpad”, “Right stick up / down / left / right”; “Left click”, “Right click”, “Middle click”, “Button 4”, “Button 5”; “None” |
| Changer une touche | un clic sur une touche : « Appuyez sur une touche ou cliquez… » (Échap annule, Effacement retire la touche) ; une touche déjà prise ailleurs y est retirée | “Press a key or click…” |
| Souris | « La souris tient le stick droit » (case) ; « Sensibilité » (de 0,2 à 5, 1 par défaut) ; « Réactivité au départ » (courbe : « Douce », « Normale », « Vive » : 1,2 / 1 / 0,8 ; Vive par défaut) ; « Inclinaison minimale » (0 à 50 %, 20 % par défaut, aide : « Pour passer la zone morte des jeux. ») ; « Inverser l'axe vertical » | “The mouse holds the right stick”; “Sensitivity”; “Starting response”: “Soft”, “Normal”, “Brisk”; “Minimum tilt” (“To get past games' dead zone.”); “Invert vertical axis” |
| Retour | « Disposition par défaut » | “Default layout” |
| Manette | « Vibrations » et « Gâchettes adaptatives », de 0 % (coupé) à 100 % par pas de 10 (100 % par défaut) ; aide : « Pour la DualSense. Les vibrations HD passent par la manette branchée en USB. » ; tout de suite pendant une partie | “Rumble”, “Adaptive triggers”; “For the DualSense. HD haptics go through the controller plugged in over USB.” |

Les réglages valent pour la partie suivante ; le clavier et la souris changent tout de suite pendant une partie.

**Clavier de la console** (la console ouvre son clavier à l'écran) : bandeau en bas de l'image, comme les aides de la souris : « Tapez votre texte · Entrée pour valider · Échap pour annuler » / “Type your text · Return to accept · Escape to cancel” ; le clavier écrit dans le champ de la console (texte dans la disposition du clavier, Effacement, flèches non transmises), puis le bandeau disparaît quand la console ferme son clavier. Les raccourcis ⌃⌥⌘ restent à l'app.

**Textes de complément** (écrits d'abord pour l'app Windows ; les autres apps les reprennent quand elles ont le même élément) :

| Élément | Français | English |
|---|---|---|
| Sous-titre de l'onglet PlayStation (fenêtre d'ajout dont les façons d'ajouter sont listées avec un sous-titre) | « Comptes PSN et consoles » | “PSN accounts and consoles” |
| Connexion de Sony dans sa propre fenêtre (Windows : la page de Sony n'est pas dans la feuille) | « Connectez-vous dans la fenêtre de PlayStation Network… » | “Sign in in the PlayStation Network window…” |
| Retirer une console (bas de ses réglages) | « Retirer cette console », puis « Retirer {nom} de cet appareil ? Vous pourrez l'associer de nouveau. » | “Remove this console”, “Remove {name} from this device? You can pair it again later.” |
| Libellés accessibles | puce du compte : « Compte de la partie : {pseudo} » ; « + » d'une action : « Ajouter une touche : {action} » ; carte « Sur le réseau » : « Associer {nom} » | “Account for the game: {online ID}”; “Add a key: {action}”; “Pair {name}” |
| Panneau des statistiques | par le relais, une ligne « Chemin : {chemin} » ; avant l'image : « Les statistiques s'affichent dès que l'image arrive. » | “Path: {path}”; “Statistics appear as soon as the picture arrives.” |
| Barre pilotée par la manette | bandeau sous la barre : « La manette pilote KyberNow Link · La console ne la reçoit plus », « naviguer », « ✕ choisir », « ○ fermer », « L1 R1 OPTIONS CREATE revenir à la console » | “The controller drives KyberNow Link · The console no longer receives it”, “navigate”, “select”, “close”, “back to the console” |
| Raccourcis (Windows, Linux) | Ctrl+Alt+Maj+M pour la souris, Ctrl+Alt+Maj+D pour se déconnecter, Ctrl+Alt+Maj+F pour le plein écran, Ctrl+Alt+Maj+/ pour la liste (rubrique « Partie PlayStation » de « Raccourcis ») ; les noms des touches de la disposition sont ceux du système | |

**Hors de chez vous**, une console jointe par une Station : état « Hors de chez vous » à l'accueil, puce « Par le relais » dans la barre, ligne « Chemin » des statistiques, comme un ordinateur ([relais.md](relais.md#consoles-playstation)). Rien à régler. Le bouton principal est « Jouer » (l'état exact n'est lu qu'en joignant la Station) : « Connexion à la console… » pendant qu'elle est jointe, puis « Réveil de la console… » si elle était en mode repos, puis la partie. Refus du relais (accès coupé, Station éteinte ou en veille) : les textes d'un ordinateur par le relais, avec le nom de la Station ; la Station ne voit pas la console, ou elle ne se réveille pas : « La console ne répond pas. ».

**Barre de la partie** : la même que celle d'une session d'ordinateur (même composant, même présentation), avec ce qui a du sens pour une console. Elle s'ouvre comme la barre au pointeur (pointeur un quart de seconde contre le bord haut de l'image, seulement quand la souris n'est pas capturée ; même trait court en haut de l'image) ou par la combinaison de la manette Options + Create + L1 + R1 tenue 250 ms (les mêmes touches que Start + Select + L1 + R1 d'une session d'ordinateur). Ouverte par la manette, la manette la pilote (croix ou stick, Croix pour valider, Rond pour revenir ; Rond ou la combinaison la referment) et la console reçoit une manette au repos ; le clavier et la souris ne vont pas non plus à la console tant qu'elle est ouverte.

| Élément | Français | English |
|---|---|---|
| Nom | le nom de la console | |
| Statistiques | « Statistiques » : panneau des mesures, une fois par seconde : « 1920 × 1080 · 60 i/s · H.265 · HDR · 15 Mbit/s demandés », « Reçu : 59 i/s · 12,4 Mbit/s », « Images perdues : {n} · réparées : {n} » (depuis le début de la partie) | “Statistics”: “… · 15 Mbit/s requested”, “Received: 59 fps · 12.4 Mbit/s”, “Pictures lost: {n} · repaired: {n}” |
| Son | « Couper le son » / « Rétablir le son » | “Mute” / “Unmute” |
| Plein écran | « Plein écran » / « Quitter le plein écran » (retenu pour la console) | “Full screen” / “Exit full screen” |
| Souris | « Prendre la souris » / « Rendre la souris » (⌃⌥⌘M), absent avec une manette branchée | “Capture the mouse” / “Release the mouse” |
| Réglages | « Réglages de {nom} » | “Settings for {name}” |
| Veille | « Mettre la console en veille » (dans la barre, plus dans la barre de titre) | “Put the console in rest mode” |
| Fin | « Se déconnecter » (⌃⌥⌘D) | “Disconnect” |

Pas de profil, d'écrans, de presse-papiers, de partage ni de « Ordinateurs ».

**Session** :

| Moment | Français | English |
|---|---|---|
| Connexion | l'écran de connexion d'un ordinateur, même composant (section « Connexion ») : le passage (l'accueil ouvert en deux le long de la couture), la capsule avec les étapes « Connexion » puis « Premières images » et « Annuler » ; l'image apparaît 0,9 s après le début du flux ; échec avant l'image : « La connexion a échoué » et la raison, « Fermer » ; fin en cours de partie : la raison seule, « Fermer ». Partie reprise après une coupure : les étapes par-dessus la dernière image. « Connexion à la console… » reste le texte du bouton principal pendant une connexion par le relais | “Connecting”, “First frames”, “Cancel”; “The connection failed”, “Close” |
| Contenu protégé | « La console ne peut pas diffuser ce qu'elle affiche. » (sur l'image, tant que dure le blocage) | “The console can't stream what it's showing.” |
| Menu de la session | « Mettre la console en veille » (barre de la partie) | “Put the console in rest mode” (game bar) |
| Clavier et souris | Tant que la souris n'est pas capturée et qu'aucune manette n'est branchée : « Cliquez dans l'image pour jouer au clavier et à la souris » ; un instant après la capture : « ⌃⌥⌘M pour rendre la souris » (le raccourci de la souris des jeux ; Windows et Linux : Ctrl+Alt+Maj+M) | “Click the picture to play with keyboard and mouse”; “⌃⌥⌘M to release the mouse” |
| Fin, déjà jouée ailleurs | « La console est déjà jouée à distance par un autre appareil. » | “The console is already being played remotely by another device.” |
| Fin, plus associée | « La console ne reconnaît plus cet appareil : associez-la de nouveau. » | “The console no longer recognizes this device: pair it again.” |
| Fin, injoignable | « La console ne répond pas. » | “The console isn't answering.” |
| Fin, par la console | « La console a terminé la partie. » | “The console ended the session.” |
| Fin, l'appareil n'affiche pas l'image (aucun de ses décodeurs, voir « Image qui ne démarre pas ») | « Cet appareil n'arrive pas à afficher l'image de la console. Essayez un autre format ou une définition plus basse dans ses réglages. » | “This device can't show the console's picture. Try another format or a lower resolution in its settings.” |

**iPhone et iPad** (même contrat ; ce que l'appareil ne permet pas est absent) :

| Élément | Français | English |
|---|---|---|
| Partie | toujours en plein écran (pas de réglage « Ouvrir la partie en plein écran », pas de « Plein écran » dans la barre) ; sur iPhone, en paysage | |
| Barre | ouverte par la languette, en glissant depuis le bord haut ou par Options + Create + L1 + R1 ; dans l'ordre : « Statistiques », « Couper le son » / « Rétablir le son », « Manette à l'écran », « Réglages » (libellé accessible « Réglages de {nom} »), « Mettre la console en veille », puis, fixes : « Par le relais » s'il y a lieu, masquer la barre, « Se déconnecter » ; pas de « Prendre la souris » | “Statistics”, “Mute” / “Unmute”, “On-screen controller”, “Settings”, “Put the console in rest mode”, “Disconnect” |
| Statistiques | les trois lignes de la barre de la partie, en feuille sur iPhone, en panneau sur iPad ; « Chemin : … » par le relais | |
| Manette à l'écran | celle des sessions d'ordinateur (mêmes dispositions, mêmes gestes), avec les signes de la manette PlayStation : ✕ ○ □ △, L1, R1, L2, R2 ; retenue pour chaque console ; affichée, elle compte comme une manette branchée | |
| Clavier et souris (iPad) | traduits en manette comme sur Mac, sans capture à demander (le pointeur d'iPadOS est caché sur l'image) ; ⌃⌥⌘D se déconnecte, ⌃⌥⌘S ouvre les statistiques ; la disposition se règle seulement sur iPad ; les noms des touches suivent « Disposition du clavier » (voir « Réglages de l'app ») | |
| Clavier de la console | un champ en bas de l'image, au-dessus du clavier : avec un clavier branché, le bandeau « Tapez votre texte · Entrée pour valider · Échap pour annuler » ; sans, « Tapez votre texte » et le clavier de l'écran (sa touche « OK » valide) ; « Annuler » refuse | “Type your text” |
| Agrandissement, aide | « La console envoie du 1080p au plus : l'image est agrandie aux pixels de votre écran par la puce graphique de l'appareil. Coupé de lui-même si cet appareil est trop lent. » | “The console sends 1080p at most: the device's graphics chip upscales the picture to your screen's pixels. Turns itself off if this device is too slow.” |
| Manette, aide | « Pour la DualSense. » (pas de vibrations HD : iOS ne donne pas la carte son de la manette ; vibrations simples) | “For the DualSense.” |
| iCloud (Réglages de l'app) | « Ordinateurs et consoles : vos ordinateurs et leurs accès, vos comptes PlayStation et leurs consoles suivent votre Mac et vos autres appareils, sans rien taper. Mots de passe et associations dans le Trousseau iCloud, chiffré de bout en bout. » | “Computers and consoles: your computers and their access, your PlayStation accounts and their consoles follow your Mac and your other devices, without typing anything. Passwords and pairings in iCloud Keychain, end-to-end encrypted.” |

**Apple TV** (et toute télé sans clavier ni souris) : la barre de la partie est le menu d'une session d'ordinateur (voir « Menu de session de l'Apple TV »), ouvert par Retour ou par Options + Create + L1 + R1 ; à l'arrivée de l'image, l'avis de « Raccourcis » (« Retour : menu et raccourcis ») . En 0.90, sur l'Apple TV : Statistiques, « Reprendre », Image, Son, Commandes, « Mettre en veille », « Se déconnecter ». Les raccourcis, l'essai de la manette et les réglages de la console sont dans Commandes ; pendant la partie, ces réglages cachent ce qui la quitterait. Pas de plein écran, ni de clavier et de souris. Réglages de la console en trois rubriques : « Image » (« Image · la console envoie du 1080p au plus »), « Commandes » (résumé « Vibrations 100 % · gâchettes 100 % » ; aide : « Pour la DualSense. Sur l'Apple TV, les vibrations HD deviennent des vibrations simples. ») et « Console » (associations, « Associer avec un autre compte », « Retirer cette console » avec « Retirer {nom} de cet appareil ? »). Aide de l'agrandissement : « La console envoie du 1080p au plus : l'image est agrandie aux pixels de votre téléviseur par la puce graphique de l'Apple TV, en SDR. Coupé de lui-même si cette Apple TV est trop lente. » (tvOS 27.2 et suivants). À l'accueil, à la place des profils : la puce « Auto » ou « Personnalisé » ; la carte d'ajout : « Ajouter un ordinateur ou une console », « iCloud, réseau, code, adresse ou PlayStation » ; l'onglet : « PlayStation », « Comptes, consoles, envoi entre appareils ».

## Caméra de l'appareil

La caméra de l'appareil part vers l'ordinateur, qui la voit comme une webcam ordinaire, « KyberNow Camera » (même nom dans toutes les langues, comme un nom d'appareil) : Teams, Zoom, Discord, OBS, les navigateurs la proposent dans leur liste. Détail technique dans [webcam.md](webcam.md).

**Où** : apps Mac, iPhone et iPad, Android (téléphones et tablettes ; pas Android TV), Windows, Linux (bureau et Steam Deck), Apple TV (un iPhone ou un iPad à côté, par Caméra de continuité, tvOS 17 et après). Pas sur les téléviseurs LG, le Raspberry Pi ni le client web. **Qui** : l'hôte en session et l'ami à qui l'ordinateur est prêté ; jamais les invités d'un partage. **Quand** : l'entrée « Caméra » n'existe que si l'ordinateur propose la caméra pour l'image en cours (`uplink` de la réponse de Kyber au départ de l'image, voir [webcam.md](webcam.md)) et que l'appareil en a une (une seule caméra au moins, ou sur l'Apple TV, toujours : elle propose d'en choisir une). Sinon elle est absente, sans message.

**À la demande** : la caméra est éteinte au début de chaque session, même si elle était allumée à la précédente. On l'allume depuis la barre (puce « Caméra »), le menu de l'icône, le menu en tuiles (iPhone, iPad, Android, Apple TV : tuile « Caméra » / “Camera”), ou le raccourci C (⌃⌥⌘C sur Mac, Ctrl+Alt+Maj+C sur Windows et Linux). Elle s'éteint d'elle-même quand la session se termine, quand une autre session passe devant (plusieurs ordinateurs : la caméra reste à la session où elle a été allumée, qui la garde en arrière-plan) et quand le droit est repris (prêt rendu).

| Où | Français | English |
|---|---|---|
| Barre, menu de l'icône, tuile, éteinte | « Allumer la caméra » | “Turn on camera” |
| Allumée | « Éteindre la caméra » | “Turn off camera” |
| Liste (menu et tuile, sous l'action ; une ligne par caméra, celle choisie cochée) | sur iPhone, iPad et Android : « Caméra avant », « Caméra arrière » ; sinon le nom donné par le système (« Caméra FaceTime HD », « iPhone de Marie », « Logitech C920 ») | “Front camera”, “Back camera”; otherwise the system's name |
| Apple TV, sans iPhone choisi | « Choisir un iPhone ou un iPad… » (ouvre le choix de tvOS) | “Choose an iPhone or iPad…” |
| Allumage en cours | « Caméra… » dans la puce ; sans réponse de l'ordinateur en 10 s, la caméra s'éteint, avis « L'ordinateur ne répond pas : la caméra est éteinte. » | “Camera…”; “The computer isn't answering: the camera is off.” |
| Voyant, pendant l'envoi | point rouge et « Caméra » allumée dans la barre ; barre fermée et sur les apps à menu en tuiles, une petite capsule « ● Caméra » en haut à gauche de l'image, sans rien d'autre ; le micro envoyé a son propre signe, l'icône de micro près de l'indicateur de la session (voir « Micro ») : les deux à la fois, chacun à sa place, jamais une capsule commune | “● Camera” |
| En pause (app en arrière-plan sur iPhone, iPad, Android) | rien sur l'appareil ; l'ordinateur garde la dernière image ; l'envoi reprend au retour, sans geste | |
| Statistiques, ligne « Caméra » | « 1280 × 720 · 30 i/s · H.264 · 1,4 Mbit/s » ; « En pause » | “1280 × 720 · 30 fps · H.264 · 1.4 Mbit/s”; “Paused” |

**Choix de la caméra** : par défaut la caméra avant (téléphone, tablette) ou celle intégrée (ordinateur portable) ; sinon la première de la liste du système. Celle choisie dans la liste est gardée pour l'appareil (pas par ordinateur) ; changer en session bascule sans éteindre : l'ordinateur garde la dernière image le temps de la bascule. Une caméra débranchée pendant l'envoi : la suivante de la liste prend la relève, avis bref « {caméra} n'est plus branchée. » / “{camera} is no longer connected.” ; plus aucune : la caméra s'éteint, même avis.

**Définition** : réglage de l'ordinateur « Définition de la caméra » (rubrique Commandes) : 720p par défaut, ou 1080p, toujours 30 images par seconde. Une caméra qui ne sait pas la définition demandée envoie la plus proche en dessous ; l'ordinateur la montre toujours dans sa définition (720p ou 1080p), agrandie ou bordée. Le changer en session vaut tout de suite (la caméra repart avec une image clé). Débit : 1,5 Mbit/s en 720p, 4 Mbit/s en 1080p, la moitié par le relais ; baissé avec l'image quand le réseau sature, jamais au point de retarder la souris (l'envoi lâche des images plutôt que d'attendre).

**Autorisation de l'appareil** : la première fois, le système demande l'accès à la caméra (Mac, iPhone, iPad, Android, Apple TV ; textes d'explication ci-dessous). Refusée : avis « L'accès à la caméra est refusé. Autorisez-le dans les Réglages de l'appareil. » / “Camera access is denied. Allow it in the device's Settings.” avec « Ouvrir les Réglages » / “Open Settings” là où le système le permet (Mac : Réglages Système › Confidentialité › Caméra ; Windows : Paramètres › Confidentialité › Caméra). Explication donnée au système (Info.plist, Android) : « KyberNow Link envoie votre caméra à votre ordinateur quand vous l'allumez en session. » / “KyberNow Link sends your camera to your computer when you turn it on in a session.”

**Refus et échecs** (avis bref, la caméra reste éteinte) :

| Cas | Français | English |
|---|---|---|
| Un autre appareil envoie déjà la sienne | « {appareil} envoie déjà sa caméra à {nom}. » ; sans son nom : « Un autre appareil envoie déjà sa caméra à {nom}. » | “{device} is already sending its camera to {name}.”; without its name: “Another device is already sending its camera to {name}.” |
| Caméra prise par une autre app de l'appareil | « La caméra est utilisée par une autre app. » | “The camera is being used by another app.” |
| Caméra virtuelle absente de l'ordinateur (Station Windows sans sa source Media Foundation ni son filtre DirectShow ; Station Linux sans v4l2loopback ni PipeWire) | « La caméra virtuelle n'est pas installée sur {nom}. Mettez à jour la Station, ou réinstallez-la. » | “{name}'s virtual camera isn't installed. Update the Station, or reinstall it.” |
| Extension caméra pas activée (Station Mac) | « La caméra virtuelle n'est pas activée sur {nom}. Sur ce Mac, allumez KyberNow Station dans Réglages Système › Général › Ouverture et extensions. » | “{name}'s virtual camera isn't turned on. On that Mac, turn on KyberNow Station in System Settings › General › Login Items & Extensions.” |
| L'ordinateur n'a pas pu l'ouvrir, pour une autre raison | « {nom} n'a pas pu ouvrir sa caméra virtuelle. » | “{name} could not open its virtual camera.” |
| Départ refusé par l'app (la session ne prend pas la caméra) | « La caméra n'a pas pu démarrer sur l'ordinateur. » | “The camera couldn't start on the computer.” |
| Encodeur de l'appareil indisponible | « Cet appareil ne peut pas envoyer sa caméra. » | “This device can't send its camera.” |

Le texte d'un refus de l'ordinateur se choisit d'après la raison que donne son aide caméra (`server/camera`), dans le cœur (`camera::event_notice`) : « not installed », « not registered » ou « v4l2loopback » : caméra absente ; « extension not active » : extension pas activée ; sinon le texte général. « {nom} » est en fin de phrase, jamais après « de » (pas d'élision à gérer).

**Sur l'ordinateur** : sans appareil qui envoie, « KyberNow Camera » montre une image gris foncé unie (les logiciels la gardent dans leur liste) ; en pause, la dernière image reçue. Station Mac, la première fois : notification « La caméra de vos appareils sur ce Mac », « Autorisez l'extension caméra de KyberNow Station dans Réglages Système › Général › Ouverture et extensions. » / “Your devices' camera on this Mac”, “Allow KyberNow Station's camera extension in System Settings › General › Login Items & Extensions.” Station Linux sans v4l2loopback : la caméra passe par PipeWire (navigateurs, OBS) ; l'installer (paquet v4l2loopback-dkms, puis redémarrer) la donne à toutes les apps ([webcam.md](webcam.md), « Station Linux »).

**Le micro** a sa section (« Micro ») : son entrée « Micro » vient juste avant « Caméra » (barre, menu de l'icône, tuile des menus en tuiles), avec son signe à lui (voir le voyant ci-dessus), son raccourci (V) et ses refus.

## Sessions inactives

Règle, échange et état des apps : [sessions-inactives.md](sessions-inactives.md). Les textes viennent du cœur (`idle`) ; le client web a les mêmes.

| Élément | Français | English |
|---|---|---|
| Avis, au centre de l'image, barre et menus fermés | « Vous êtes toujours là ? » | “Are you still there?” |
| Session de l'hôte | « Rien n'a bougé depuis 28 minutes. Sans réponse, la session se ferme ; vos fenêtres restent ouvertes. » | “Nothing has moved for 28 minutes. With no answer, the session closes; your windows stay open.” |
| Invité ; qui regarde | « … Sans réponse, vous quittez le partage. » ; « … vous arrêtez de regarder. » | “… With no answer, you leave the share.”; “… you stop watching.” |
| Emprunteur | « … Sans réponse, l'ordinateur est rendu à {hôte}. » | “… With no answer, the computer goes back to {host}.” |
| Une vidéo s'enregistre, sans décompte | « … La session reste ouverte tant que l'ordinateur enregistre, et se fermera ensuite. » | “… The session stays open while the computer is recording, and closes afterwards.” |
| Session pas à l'écran : titre de l'onglet, notification, avis au-dessus d'une autre session | « {ordinateur} : vous êtes toujours là ? » ; même texte, même bouton | “{computer}: are you still there?”; same text, same button |
| Bouton ; temps restant, chaque seconde | « Rester » ; « Il reste 1:45 » | “Stay”; “1:45 left” |
| Carte de fin | « Session fermée après 30 minutes sans activité. » ; « Vous avez quitté le partage après 30 minutes sans activité. » ; « L'ordinateur a été rendu à {hôte} après 30 minutes sans activité. » | “Session closed after 30 minutes without activity.”; “You left the share after 30 minutes without activity.”; “The computer went back to {host} after 30 minutes without activity.” |
| Bouton de la carte | « Revenir » ; emprunteur : « Fermer » ; invité du client web : « Rejoindre » | “Come back”; borrower: “Close”; web client guest: “Join” |

- L'avis répond tout de suite, sans la demi-seconde des autres pages : il ne vient que si personne ne joue. Il s'enlève à la première vraie action, qui va aussi à l'ordinateur ; « Rester » a le focus sur une télé.
- Un lecteur d'écran lit l'avis une fois, pas le décompte.
- La fin n'est pas une erreur : pas de rouge, pas de « Se reconnecter ».

## Jeux et apps à l'accueil

Contrat : [titres.md](titres.md). Textes : `titles` des catalogues `ecrans/link` et `ecrans/settings`, états dans le catalogue du cœur (`titles.*`).

- **Une rangée sous l'ordinateur choisi** : « Reprendre » (le dernier ouvert, avec sa date et sa durée), les favoris, les récents. « Tout voir » : recherche, filtre par origine quand il y en a deux ou plus.
- **Un clic ouvre la session et lance le titre**, avant l'app « Au début de la session ». Ordinateur éteint : le réveiller, garder le titre, l'ouvrir quand il répond.
- **Pas de rangée** : Station d'avant, titres coupés, rien de permis. Le bloc prend la place.
- **Dire où en est le titre**, sans jamais bloquer la session : un avis bref par étape (cinq secondes, jamais gardé sur l'image), en erreur s'il ne s'ouvrira pas. Ouvert : rien, on le voit.
- **Un invité voit les titres sans pouvoir les ouvrir** : « {nom} vous montre ses jeux et ses apps. » ; pas de favori, et ordinateur éteint, pas de « Choisissez un titre… ». « Tout voir » lui est ouvert, au téléphone aussi ; OK sur une jaquette ne fait rien, la fenêtre reste.
- **Ordinateur prêté** : la rangée reste, ternie, sans rien ouvrir, avec sa raison : « Reprenez l'ordinateur pour ouvrir un titre. » / “Take the computer back to open a title.” Pas de « Tout voir » ; ouvert au moment du prêt, il se ferme et ne revient pas tout seul.
- **Un emprunteur** dont l'app choisie ne s'ouvre pas le lit : « {titre} n'a pas pu être ouvert. »
- **Une demi-seconde sans appui** à l'arrivée d'une liste (rangée, « Tout voir ») et après chaque changement d'ordre, de recherche ou de filtre : un double appui n'ouvre pas ce qui se pose dessous.
- **À la télécommande**, « Tout voir » pose le focus sur la première jaquette à l'ouverture, une seule fois. Ensuite, il reste où on l'a mis, quoi que fasse la liste ; un titre qui change de place garde le sien.
- **Un favori refusé** se dit devant « Tout voir », pas derrière.
- **Recherche (⌘K, Ctrl+K)**, sur ordinateur, à l'accueil et à la fin d'une session : un ordinateur, une console, un titre, un réglage, une action. Pendant une session, le raccourci va à l'ordinateur. Elle attend pendant un parcours ou sous une question. La même demi-seconde vaut pour elle ; Entrée, tapée aussitôt après les lettres, ouvre la ligne choisie une fois la demi-seconde passée ; si l'action de cette ligne change entre-temps, rien ne part. Sur Mac et Windows, un titre qui ne s'ouvre pas (ordinateur prêté, invité) se voit quand même, avec sa raison, et un ordinateur prêté se montre sans se reprendre. Sur Mac et Windows aussi, l'ordinateur d'un ami s'y trouve, par le nom de son propriétaire ou de la machine : il s'emprunte s'il le peut, sinon il se montre. Les réglages que l'ordinateur choisi n'a pas n'y viennent pas.
  - **Linux** suit les mêmes règles : l'ordinateur d'un ami se trouve par le nom de son propriétaire ou de la machine, et fait ce que fait le bouton de sa page (emprunter, regarder, revenir à la session) ; pas libre, il se montre. Les titres fermés se voient avec leur raison. Les réglages proposés sont exactement les lignes des pages de l'ordinateur choisi et de l'app ; avant la première lecture de sa Station, ce qu'elle seule connaît se propose encore, sauf si elle ne peut pas être lue. Si ce que ferait la ligne choisie change (« Emprunter » devenu « Demander à… »), la demi-seconde repart et l'Entrée en attente s'annule.
- Un nom de titre ne va ni dans un journal, ni dans une notification du système.
- **Sans image** : les initiales en blanc sur un dégradé en diagonale, une teinte parmi huit (`tint`), dans cet ordre : `#4A3FA8`→`#231C5E`, `#1F6F8B`→`#0D3242`, `#1E7A5A`→`#0C3527`, `#8A5A1B`→`#3D260A`, `#9A3B4F`→`#451824`, `#7A3C94`→`#351842`, `#3E5C8F`→`#1A2842`, `#5F6B2A`→`#292F10`. La liste vaut pour toutes les apps ; elle vient du cœur (`titles::TINTS`), et un essai compare ce qui en est recopié.
- L'app Linux a un premier usage sans la rangée : réglages de l'ordinateur, « Jeux et apps », un bouton par titre.

## Version 0.90 (Cristal)

La version 0.90 a son dessin : les maquettes de `docs/refonte-0.90/cristal`, validées le 28/12/2026. Chaque app reçoit le sien quand elle passe à la 0.90 ; jusque-là, elle suit les sections ci-dessus. Pour une app passée à la 0.90, cette section l'emporte là où elle dit autre chose ; tout ce qu'elle ne nomme pas vaut encore : comportements, refus, raccourcis, limites, ce que voient un invité et un emprunteur.

### Ce qui ne change pas

- Les principes, le vocabulaire et le ton. Un bouton tient sur une ligne ; « Se connecter » est réservé à un ordinateur.
- Rien sur l'image quand elle arrive, sauf un seul avis bref (« Avis à chaque session »).
- On entre dans l'image à la première image vraiment décodée ; d'ici là, « Premières images » et « Annuler ». Le texte de fin attend que l'image soit rentrée dans le bloc. Une session arrêtée toute seule dit « La session s'est arrêtée » et pourquoi, à la place de « Session terminée ».
- Mêmes écrans, mêmes mots et même ordre dans toutes les apps ; seule la forme suit l'appareil.

### Matière

| Élément | Règle |
|---|---|
| Jetons | `brand/v3` : couleurs claires et sombres, teintes, polices, rayons, coin coupé, durées. Une app n'écrit aucune de ces valeurs en dur ([brand/v3/README.md](../brand/v3/README.md)) |
| Thème | Clair ou sombre, comme le système ou comme choisi. Télé et session : toujours sombre |
| Teinte | Spectre ou Glacier, choisie pour chaque ordinateur. Elle colore le cristal, le bouton principal, le focus et le trait. Rubis est réservé aux consoles, jamais proposé pour un ordinateur |
| Bloc | L'ordinateur choisi : plâtre et cristal, avec sa dernière image. Éteint, il perd sa couleur et son trait. L'état est toujours écrit à côté ([plongee.md](plongee.md)) |
| Console | Une stèle au lieu d'un bloc : même matière, debout, en Rubis ([plongee.md](plongee.md), « La stèle des consoles ») |
| Démarrage | Le bloc éteint, puis l'accueil en 640 ms ; rien sur ordinateur avant la première image ([mouvement.md](mouvement.md), « Démarrage ») |
| Légende des boutons | Télé, Link OS et console portable : les signes de la manette tenue, dessinés, sans marque |
| Bouton principal | Un seul par écran, aplat de la teinte, coin bas droit coupé à 45° |
| Voyant | Petit carré : plein, en ligne ; à moitié plein, en attente ; vide, éteint. Toujours avec un mot |
| Pictos | Grille de 24, trait de 1,6, bouts droits ; ils remplacent Phosphor |
| Lumière | Le trait n'apparaît que là où il se passe quelque chose. Pas de halo sur les commandes au repos, au survol ni au focus |
| Mouvement | Six gestes, partout les mêmes ([mouvement.md](mouvement.md)). Une valeur qui change ne rejoue pas l'entrée de son panneau |

### Noms et logos

- **Station** : la moitié du haut en cristal. **Link** : celle du bas. **Share** : les deux. **Admin** : aucune, le trait seul. **KyberNow seul** : les deux.
- Le nom du produit est sur l'étiquette au coin coupé, sous « Now ». Elle ne descend pas sous 9 points.
- Icône d'app : le symbole sur une tuile d'encre ; sous 32 pixels, deux aplats à la place des facettes.

### Ce qui remplace les sections ci-dessus

| Section | Dans la 0.90 |
|---|---|
| Accueil | Le bloc et l'ordinateur choisi ; dessous, ses jeux et ses apps ; les autres ordinateurs par le bloc en petit. Recherche ⌘K ou Ctrl+K sur ordinateur, hors session |
| Barre de session | **Ordinateur · État ╱ Image · Son · Commandes · Partager · micro · caméra · plein écran · Se déconnecter.** Chaque groupe porte son nom et son état. Le menu « Plus » disparaît. La barre se resserre dans cet ordre : le texte de « Se déconnecter », puis les états et noms de Son, Commandes et Partager, puis l'état d'Image ; en dernier recours elle défile |
| Bouton flottant | Une pastille qui se glisse et se range au bord le plus proche ; son menu s'ouvre du côté libre. Le choix « Barre en haut » ou « Bouton flottant » est illustré |
| Menu de session de l'Apple TV, menus en tuiles | La même barre, en bas de l'image, sur toutes les télés ; L1 + R1 + Start + Select l'ouvre et ramène au jeu depuis n'importe quel niveau, Retour remonte d'un niveau |
| Téléphone et tablette | Une poignée au bord droit, un tiroir ; une feuille par le bas, téléphone debout |
| Réglages de l'ordinateur | Rangés par lieu : « Ce Mac » (cet appareil), « {nom} » (l'ordinateur, réservé à un appareil de confiance). « Image » est la première rubrique |
| Icône près de l'horloge | Une couleur, sept états lisibles sans elle ; un panneau au clic sur Windows et Mac, le menu du système au clic droit et sous Linux |

Le détail est dans `docs/refonte-0.90` : [SESSION.md](refonte-0.90/SESSION.md), [REGLAGES.md](refonte-0.90/REGLAGES.md), [SYSTEME.md](refonte-0.90/SYSTEME.md), [FONCTIONS.md](refonte-0.90/FONCTIONS.md), [DEMARRAGE.md](refonte-0.90/DEMARRAGE.md) (démarrage, Link OS, console portable) et [ECRANS-MANQUANTS.md](refonte-0.90/ECRANS-MANQUANTS.md). Le lot d'une app recopie ici, dans la section concernée, ce qui devient la règle, et retire l'ancienne quand plus aucune app ne la suit.

### Accueil et connexion au toucher

Fait sur iPhone et iPad le 28/12/2026 ([IPHONE-IPAD.md](refonte-0.90/IPHONE-IPAD.md) : où est passé chaque élément).

- **Quatre formes d'écran** : téléphone, téléphone couché, tablette couchée, tablette debout. Une fenêtre étroite, ou un texte très agrandi, prend celle du téléphone. Sur un petit téléphone ou en très grand texte, le texte remonte et le bloc rapetisse, puis s'en va ; la page ne défile qu'ensuite. Un mot trop large rapetisse, il n'est jamais coupé ; un bouton passe à la ligne et reste entier.
- **Au téléphone, le bloc se glisse** d'un ordinateur à l'autre ; au bout de la suite, il résiste. Ses voisins dépassent de chaque côté et se touchent aussi. Les ordinateurs trouvés sur le réseau viennent après les siens.
- **Hors de chez soi**, l'état reste « En ligne » et la phrase dit le chemin : « Hors de chez vous. La connexion passera par le relais. »
- **Quand la place manque**, le bloc rapetisse le premier ; la page ne défile qu'ensuite. Deux boutons qui ne tiennent plus côte à côte passent l'un sous l'autre.
- **Un échec** dit ce qui ne va pas, quoi vérifier, puis quoi faire ; « Revenir à l'accueil » est toujours là, au même endroit.
- **La fin** ramène droit à l'accueil, sans page « Session terminée » ; une session arrêtée toute seule garde sa page et sa raison.
- **Une feuille** monte du bas et se referme en la tirant ; sur tablette, un menu naît de son bouton.

### Accueil et connexion à la télé

Fait sur Apple TV ([APPLE-TV.md](refonte-0.90/APPLE-TV.md) : où est passé chaque élément).

- **Un seul élément a le focus**, clair et plein ; à l'arrivée d'une page, c'est le bouton principal. Il n'est jamais perdu, même quand son élément disparaît, et reste entier à l'écran : la page et la rangée avancent avec lui. Remonté, l'accueil est exactement où il était. Une rangée quittée rend l'élément laissé. Une fenêtre ouverte garde toutes les touches ; fermée, elle rend le focus d'où l'on venait. Une question qui retire, déconnecte ou interrompt s'ouvre sur « Annuler ». Un appui parti d'une page ne choisit rien sur la suivante. Pendant qu'on lit, le focus ne part jamais sur un autre bouton. Un bouton éteint garde le focus, grisé et cerclé ; OK n'y fait rien.
- **OK** choisit ; **OK maintenu** met un titre en favori, ou ouvre ce que l'on peut faire d'un autre ordinateur. **Retour** remonte à « Se connecter », puis quitte l'app ; pendant une connexion, il annule.
- **Le bloc se tourne** vers le bouton principal (« Se connecter », « Réveiller ») quand il a le focus.
- **En bas**, les manettes branchées, puis ce que fait chaque touche.
- **La fin** ramène droit à l'accueil ; une session arrêtée toute seule garde sa page et sa raison.
- **Un texte agrandi** grandit tout l'écran, jusqu'à 1,28 fois ; la page défile avec le focus.

### La session

Faite sur Mac et Windows le 28/12/2026 ; les autres apps suivent avec leur lot. Textes : `session` et `settings` dans `apps/core/src/i18n/ecrans`.

**Un panneau par groupe.** Un clic sur un groupe ouvre son panneau, un second le ferme ; un clic sur l'image ou Échap ferme le panneau, puis la barre. Un seul panneau à la fois. La barre ne se referme pas tant qu'un panneau est ouvert.

| Groupe | Dans son panneau |
|---|---|
| Ordinateur | l'écran affiché ; adapter ou remettre la définition ; les autres ordinateurs (ouvrir, afficher, réveiller) ; ses réglages |
| État | « Statistiques » : la latence, le trajet d'une image, les courbes, le débit visé, les pertes ; « Garder à l'écran » laisse trois chiffres en bas à droite, barre fermée |
| Image | les profils, ce que l'on reçoit, puis deux parties : « S'applique tout de suite » et « Relance l'image un instant » |
| Son | les voies, « Couper le son ici », « Garder le son », le micro, la caméra |
| Commandes | les touches à envoyer, la souris, le stylet, le mode immersif, le menu de session, le presse-papiers, les manettes ; « Raccourcis » |
| Partager | trois onglets : partager, prêter, enregistrer |

- **Un réglage changé à la main** garde le nom du profil de départ : « Personnalisé, à partir de Jeu », et « Revenir à Jeu ».
- **Un réglage qui ne peut pas changer en session** (voies du son, presse-papiers) est gardé, et sa ligne dit « À partir de la prochaine connexion ». « Manette vue par les jeux » change tout de suite : la manette se reconnecte un instant pour l'ordinateur.
- **Un choix impossible** reste visible, barré, avec sa raison.
- **« Créer un code »** : ouvrir l'onglet « Partager » ne partage rien ; le code naît d'un clic.
- **Partir** : la question ne vient que si partir arrête autre chose, un enregistrement ou un partage. Un ami choisit entre se déconnecter et rendre l'ordinateur. Elle vient d'où que l'on parte : la barre, le raccourci, l'icône près de l'horloge, le bouton de la fenêtre.

**Avis.** Un seul à la fois, en haut de l'image ; sous la barre ouverte ; en bas quand un panneau est ouvert. Une demande se règle dans l'avis même : « Refuser », « Accepter ».

**« Le réseau ralentit ».** Le débit tombe au-dessous des deux tiers de celui voulu pendant trois secondes : un avis le dit, avec « Voir pourquoi » (les statistiques) et « Alléger l'image » (1920 × 1080 à 60 Hz, pour cette session). Une fois toutes les dix minutes au plus ; jamais à un invité ni à un ami.

**Témoins.** Barre fermée, en haut à gauche : l'enregistrement et son temps, la caméra, le micro. Avec le bouton flottant, ils sont accolés au bouton. Une app les trace dans l'image, ou d'une façon qui n'ajoute pas de retard.

**Image coupée.** L'image se fend et s'assombrit. « La connexion est coupée » dit que l'ordinateur continue, avec « Se déconnecter » et « Réessayer ». Au retour : « C'est reparti, après 6 s d'interruption. »

**Session finie d'ailleurs.** Un autre appareil a pris la main, ou Admin y a mis fin : la dernière image reste, assombrie, avec « Revenir à l'accueil » et « Reprendre la main ». Un invité et un ami gardent leur propre fin.

**Bouton flottant.** 48 points, coin coupé, à 12 points des bords. Lâché, il rejoint le bord le plus proche, ou un coin à moins de 84 points. Il s'efface à demi après 2,8 s sans qu'on l'approche. Son menu fait 300 points de large.

**Manette.** L1 + R1 + Start + Select ouvre la barre. La croix va à la commande la plus proche, dans la barre comme dans un panneau ; A choisit, gauche et droite déplacent un curseur, B remonte d'un niveau. Une fenêtre centrale passe devant tout. Devant « La connexion est coupée » et « Reprendre la main », la manette conduit la fenêtre toute seule, en partant du bouton principal ; rien d'elle ne part à l'ordinateur.

**Clavier.** La barre ouverte par ⌃⌥⌘B ou ⌃⌥⌘O prend le clavier : Tab et Maj + Tab passent d'une commande à l'autre, les flèches vont à la plus proche, Retour ou Espace choisit. Échap ferme le panneau, puis la barre, et rend le clavier à l'ordinateur. Avec le bouton flottant, Tab passe aussi par la pastille : les flèches la mènent d'une place à l'autre le long des bords, et le lecteur d'écran dit laquelle. Ouverte à la souris, la barre laisse le clavier à l'ordinateur.

**Attendre l'hôte.** Pendant « En attente de {hôte}… », on attend une personne : jamais « Plus long que d'habitude ». Son accord donné, les étapes repartent de zéro.

**Invité, ami.** Un réglage de l'hôte n'est pas montré : ni voies du son, ni mode immersif, ni menu de session, ni presse-papiers, ni manette vue par les jeux.

**Raccourcis nouveaux** : B ouvre ou ferme la barre ; O ouvre « Ordinateur » (avant : ordinateur suivant, qui reste dans le menu).

### Continuer sur un autre appareil

Le contrat est dans [envoyer.md](envoyer.md). Tous les textes sont dans les catalogues (`near.*` et `session.continueOn.*`).

| Où | Ce qui se montre | Actions |
|---|---|---|
| Panneau Ordinateur d'une session | « Continuer sur… » et sa phrase ; puis la liste des appareils prêts, ceux qui sont pris estompés avec « Déjà occupé » | choisir un appareil ; « Annuler » |
| Demande partie | « Demande envoyée à {appareil} » à la place de la liste | « Annuler » |
| L'appareil qui reçoit, à l'accueil | « Continuer la session ici ? », ce qui va se passer, ce qui s'arrêtera en couleur d'avertissement | « Accepter une fois », « Toujours accepter », « Refuser », « Ne plus demander » |
| L'appareil en session à qui on la demande | un avis, sans couvrir l'image : « Continuer la session sur {appareil} ? » | « Refuser », « Toujours accepter », « Accepter une fois » |
| L'ancien, pendant le passage | un avis : « {appareil} prend la suite » ; l'image et le son restent | « Annuler » |
| L'ancien, après | l'image rentre dans le bloc, « La session continue sur {appareil} » | « Reprendre ici », ou « Reprendre la main » si l'autre ne répond plus ; l'accueil |
| Accueil d'un autre appareil | sous le nom de l'ordinateur : « En session sur {appareil} » | « Reprendre ici » d'abord, « Reprendre la main » ensuite |
| Le passage n'a pas eu lieu | « La session n'est pas passée ici », et pourquoi | « Reprendre la main » ; l'accueil |
| Accueil, image en direct | le bloc montre l'image de la session, « En session sur {appareil}, en direct » ; la première fois, « Voir en direct » le demande, puis « Demande envoyée à {appareil} » et « Annuler » | « Reprendre ici » |
| L'appareil regardé | un œil et le nom, barre fermée ou ouverte, tant que Kyber n'a pas confirmé la fermeture ; dans la barre, un appui ouvre le panneau Ordinateur ; dans le panneau Ordinateur, une ligne par appareil ; aussi dans l'icône de la Station | « Arrêter », pour toute la session |

- **Le nouveau ne voit qu'une connexion ordinaire** : le bloc s'allume, l'image s'ouvre à la première image. Aucun écran de connexion ne revient ensuite, ni quand la définition change.
- **Rien ne sonne comme une panne** : un départ et un passage manqué ont le son du retour, pas celui de l'échec.
- **Un avis à trois réponses** donne toute sa largeur au texte ; les réponses se suivent dessous, la principale en dernier.
- Une demande qui n'aboutit pas dit pourquoi, dans la session si elle est à l'écran, sinon à l'accueil. Une annulation ne dit rien.
- **L'image en direct** ne vient que sur le réseau de l'ordinateur, jamais en données mobiles ni par le relais, et seulement quand la carte est à l'écran et l'app devant. Un menu ouvert ne l'arrête pas ; cinq minutes sans geste, si. Jamais quand la session est en HDR. Elle passe par le bloc, huit fois par seconde.

### Les premiers pas

Faits sur Mac le 29/12/2026 ; les autres apps suivent avec leur lot. Textes : `link.start` dans `apps/core/src/i18n/ecrans`.

**Une seule fenêtre.** Bienvenue, ajouter, rejoindre et compte se suivent dans la fenêtre de l'accueil : le bloc à gauche, une colonne à droite (un titre, une phrase, un geste). « Retour » en haut à gauche, Échap fait de même. Le bloc est éteint et sans image tant qu'on ne connaît pas l'ordinateur ; le trait de sa coupe avance avec les étapes ; il prend la dernière image dès que l'ordinateur est ajouté.

| Parcours | Écrans |
|---|---|
| Bienvenue | l'app en une phrase ; ce qu'apporte un compte ; ajouter son ordinateur. « Passer » à tout moment |
| Ajouter | la liste ; « Comparez ce code » ; ou un lien, une adresse, un compte, un code ; « {nom} est ajouté » |
| Rejoindre | le code et le prénom ; « Votre demande est partie », et son compte à rebours ; refusée ; sans réponse |
| Compte | « Connexion au compte… » pendant la page du relais ; connecté ; « Un autre relais » ; l'accès d'un relais qui choisit ses appareils |

- **Le code se calcule des deux côtés**, avec l'ordinateur choisi et lui seul ; rien n'est demandé aux autres. Six cases vides d'ici là, puis le même code dans l'app et dans Admin : « Acceptez seulement si les deux codes sont identiques. » Une seule chose à comparer. L'app ne montre jamais un code reçu, et n'en tire pas elle-même : tout vient du cœur (`Console::pair_ask`, `apps/core/src/pairing.rs`).
- **Face à une Station d'avant la 0.90**, la page de l'empreinte vient d'abord, une fois ; « Ce sont les mêmes » mène au code, et un nouveau code ne la redemande pas. Une app d'avant la 0.90 face à une Station à jour : refusée, et Admin dit « Cet appareil a une ancienne version de KyberNow Link. Mettez-la à jour, puis recommencez. » Les appareils déjà ajoutés ne changent pas ; l'ajout par mot de passe reste possible.
- **L'empreinte** se compare à l'œil : quatre groupes, les mêmes que dans Admin. « Ils sont différents » arrête tout. La vignette « Dans Admin » montre où regarder, avec des groupes neutres « •••• » : jamais l'empreinte reçue, les deux côtés seraient toujours identiques. Un ordinateur ajouté par mot de passe se compare une fois, même trouvé sur le réseau. Seul le QR code d'Admin, lu dans l'app devant l'ordinateur, s'en passe ; celui d'un prêt ou d'une invitation, non. **L'ordinateur est chez quelqu'un d'autre** (prêt, invitation) : « Demandez à {prénom} de vous lire ces quatre groupes, affichés dans Admin. » ; sans prénom, « Demandez à la personne qui vous invite… ». Admin les montre sur la fiche de l'ami, sur son lien et sur l'invitation.
- **Un lien `kybernow://` ne vaut pas confiance**, même avec une empreinte : n'importe qui peut l'écrire. Ouvert ou collé, il mène à la page d'adresse, remplie ; rien ne part avant « Continuer », puis l'empreinte vue d'ici se compare. Il n'ouvre jamais la page du mot de passe. La règle ne vise que les liens : un ordinateur trouvé sur le réseau garde son chemin, et l'empreinte de son annonce est toujours vérifiée contre celle qu'il présente.
- **On vise ce qu'on voit.** Une liste qui vient de changer, ou une page qui arrive, ne prend ni clic ni Entrée pendant une demi-seconde, et un nouvel ordinateur se met après ceux déjà trouvés. La liste grandit vers le haut pour les deux premiers : les choix du bas ne bougent pas. La demande part vers l'ordinateur écrit sur le bouton.
- **Une demande expirée ne repart pas seule** : « La demande a expiré », puis « Demander un nouveau code ».
- **Chaque refus a sa raison** : trop de demandes, refusée là-bas, rien ne répond, certificat changé, ou ce que dit la Station.
- **Le même ordinateur** (même empreinte) n'est jamais ajouté deux fois : il prend le nouvel accès et garde son nom, ses réglages et ses statistiques.
- **Un parcours ouvert d'ailleurs** (lien, partage, prêt, barre des menus, réglages) termine la bienvenue et ne garde rien de l'ajout en cours : ni code, ni nom, ni identifiant. Le lien d'un ordinateur remplit la page d'adresse et attend « Continuer ».
- **« Annuler » la connexion à un compte** agit tout de suite, même pendant l'échange final ; un accès ouvert entre-temps est refermé.
- **Un ordinateur déjà ajouté** reste visible dans la liste, sans rien à faire.
- **Le mot de passe d'un compte** se tape sur la page du relais, jamais dans l'app.

**Quand ça ne marche pas**, l'écran dit ce qui se passe et le seul geste utile :

| Cas | Geste |
|---|---|
| L'ordinateur ne répond pas ; l'image n'arrive pas | Réessayer, avec ce qu'il faut vérifier |
| Éteint ou en veille | Réveiller |
| Sur un autre réseau, sans compte | Connecter un compte |
| Cet appareil n'est relié à aucun réseau | Réessayer |
| Le mot de passe a changé | Entrer le nouveau, ou demander l'accès avec un code |
| L'accès hors de chez vous est coupé | Revenir à l'accueil |
| L'hôte a arrêté le partage | Rejoindre avec un code |
| L'hôte vous a retiré du partage | Revenir à l'accueil |

**Fenêtres posées sur l'accueil** : « Hors de chez vous ? », « Vos Stations aussi ont une mise à jour » (un ordinateur éteint y est dit « Hors ligne, à faire plus tard »), « KyberNow Link {v} est prête ».

**Titres, dans les réglages de l'ordinateur** (« Applications ») : montrer ou non les titres à l'accueil ; la liste par magasin, un favori, un titre caché ; ce que voient les invités. Tout est dans la Station, pour tous les appareils. Une Station qui ne les connaît pas n'a pas ces lignes.

### Le prêt

Fait sur Mac le 29/12/2026 ; les autres apps suivent avec leur lot. Textes : `settings.lend` dans `apps/core/src/i18n/ecrans`. Règles : [pret.md](pret.md).

**Une seule colonne**, à côté du bloc, pour tous les moments : qui, ce qui se passe, une phrase, le temps qui reste (une barre en biais ; ambre pendant le préavis), un geste.

| Moment | Chez l'hôte, à l'accueil | Chez l'ami |
|---|---|---|
| Avant | « Prêter l'ordinateur » : dans les réglages, le menu de l'ordinateur et la barre de session. Durée, compte Steam, apps permises, puis le code, son lien et son QR code | « Ordinateur de {hôte} » : disponible, occupé, prêté à quelqu'un d'autre, verrouillé, prêt coupé, hors ligne. Un seul bouton, ou aucun |
| Demande | « {prénom} veut emprunter l'ordinateur. » : Accepter, Refuser, deux minutes | « En attente de {hôte}… » ; « {hôte} a refusé. » ; « {hôte} n'a pas répondu. », avec « Demander à nouveau » |
| Créneau | « L'ordinateur lui est prêté dans 1:58. » : Compris, Pas cette fois | « Préparation de l'ordinateur » |
| Pendant | « Prêté à {prénom} », « Reprendre l'ordinateur » ; puis « Reprise dans 1:58 », « Reprendre tout de suite » ; « {prénom} n'est plus connecté » | sa session |
| Fin | « L'ordinateur est à vous » | plein cadre, sur la dernière image floue : repris, rendu, ou « La connexion s'est coupée. » avec « Revenir » pendant 15 minutes |

- **En session**, l'hôte lit la demande ou le créneau dans une carte, en haut à droite, avec les mêmes deux boutons, deux minutes au plus ; les autres avis attendent. S'il accepte, ou si l'ami arrive avec un code, la session se ferme et l'accueil dit « Prêté à {prénom} ». Chez l'ami, le préavis vient en grand neuf secondes, puis le compte reste dans le coin. Ni l'un ni l'autre ne prend la manette ou le clavier.
- **La connexion qui tombe pendant un prêt** ne renvoie jamais à l'accueil sans rien dire : « La connexion s'est coupée. », et l'app demande à la Station si le prêt tient encore. S'il est fini, elle le dit et retire « Revenir ». Une réponse manquée ne finit rien : elle redemande pendant le quart d'heure.
- **« L'ordinateur est à vous »** se lit une minute, ou jusqu'à ce qu'on choisisse un autre ordinateur. Ses jeux et ses apps reviennent tout de suite, sous ce message. La Station ne dit pas pourquoi le prêt a fini : l'accueil n'affirme pas que l'ami l'a rendu.
- **« Accepter » attend** : la carte et la fenêtre d'une demande ne prennent ni clic ni Entrée pendant une demi-seconde, puis la carte reste jusqu'à la réponse de la Station. Une réponse pas partie dit sa raison.
- **« Un autre appareil a pris la main »** ne se dit qu'après avoir demandé à la Station si l'ordinateur est prêté.
- **Le mot de passe d'un ami** est vérifié dans la fenêtre « Emprunter à {hôte} », avant d'ouvrir une session. S'il a changé, « Emprunter » y mène ; l'ancien ne repart plus.
- **L'empreinte de la Station** est retenue avant tout mot de passe : comparée à l'œil une fois, annonce du réseau, lien et QR code compris. Une autre que celle du lien arrête tout. Hors de portée, un lien qui passe par le relais montre à comparer celle que le relais exigera. Un lien ne change jamais une empreinte connue.
- **« Avec un compte d'ami »** montre d'abord les ordinateurs trouvés sur ce réseau, puis l'adresse.
- **Un lien de prêt** ajoute l'ordinateur sans demander le mot de passe : il viendra à « Emprunter ».
- **Prêter demande ce droit** (`access.lend`, [droits.md](droits.md)) ; sans lui, la raison est écrite.

### Un appareil comme écran de plus

Le contrat est dans [ecran-en-plus.md](ecran-en-plus.md). Textes : `titles.useAsDisplay`, `titles.request` (domaine `link`) et `near.*`, dans les catalogues. Les mêmes règles dans toutes les apps :

- **Une seule fenêtre à l'accueil** : se proposer (« Utiliser cet appareil comme écran »), répondre à un ordinateur, puis attendre. Une demande attend la fin d'une saisie, d'une question ou du test Auto, et que l'on ait fini de se proposer ; passé son délai, elle s'en va.
- **L'attente se voit** : le nom de l'ordinateur, « Préparation de l'écran » et « Annuler », 60 s au plus. Ensuite viennent les trois étapes de la connexion, le bloc au bord par où l'image entre, et toujours « Annuler ». Annulée, l'ordinateur l'apprend et rien ne s'ouvre, même s'il répond ensuite. S'il redémarre et oublie la demande, elle s'arrête au bout de ces 60 s, et l'app le dit.
- **La réponse vaut pour la demande lue**, jamais pour celle qui l'aurait remplacée entre-temps.
- **« Accepter une fois » d'abord**, et c'est lui que prend Entrée : un appui distrait n'accorde jamais pour toujours.
- **Une seule attente à la fois** : un ordinateur déjà accepté qui demande pendant que l'on attend l'écran d'un autre passe après, si l'appareil est encore libre.
- **« Toujours accepter » se confirme** une fois arrivé à l'ordinateur : « Les prochaines demandes de {ordinateur} seront acceptées ». Demandé d'un autre appareil, son nom suit : « {ordinateur} ({appareil}) ».
- **Un appui déjà parti ne compte pas** : la demande, l'« Annuler » de l'attente et « Arrêter » ne répondent pas pendant une demi-seconde, chaque fois qu'ils apparaissent ; une demande qui a attendu la compte à partir du moment où elle se montre.
- **Rien ne part à l'ordinateur avant la première image**, ni pendant que l'écran se retire. Ce qui était enfoncé à ce moment-là se relâche.
- **Un écran que personne ne regarde n'en est plus un.** Téléphone, tablette et télé : l'app en arrière-plan, l'appareil verrouillé. Mac : verrouillé, endormi, passé à un autre utilisateur, la fenêtre réduite ou l'app cachée ; une autre fenêtre par-dessus n'arrête rien. Verrouillé ou en arrière-plan, l'appareil ne se propose plus et aucune demande n'ouvre rien.

### Les consoles PlayStation (0.90)

Fait sur Mac le 29/12/2026 ; les autres apps suivent avec leur lot. Textes : domaine `games` de `apps/core/src/i18n/ecrans`. Les règles plus haut (« Consoles PlayStation ») restent vraies ; ceci dit la forme.

- **Une stèle**, pas un cube, en Rubis : c'est une console. Derrière elle, la dernière image jouée sur cette console, gardée comme celle d'un ordinateur : même réglage « Garder la dernière image » (page Image de la console), et elle s'efface quand on le coupe ou qu'on retire la console.
- **À l'accueil** : l'état et le modèle, le nom, une phrase (« Nuit boréale est ouvert sur la console. », « Elle se réveille quand vous appuyez. »), un bouton. Le compte de la partie est à côté, s'il y en a plusieurs ; dessous, « Image : Auto » ouvre ses réglages et « HDR » s'allume d'un appui.
- **Associer** : une seule feuille, l'illustration à gauche. D'abord le compte (s'il en manque un, la page de Sony dans sa fenêtre), puis le code de la console. Un code refusé se dit sous le champ, qui garde le code ; un compte refusé a sa page.
- **« Comptes et consoles »**, en haut : renommer et retirer se font sur la ligne, sans alerte ; envoyer et recevoir sont deux pages de la même feuille.
- **Réglages** : Image, Clavier et souris, Manette, Console. La touche choisie s'allume sur la manette dessinée, et l'inverse. Une touche prise ailleurs le dit.
- **La partie s'ouvre comme une session** : les étapes à côté de la stèle, « Réveil de la console » d'abord si elle est en veille, puis on entre dans l'image. La barre et ses panneaux sont ceux d'un ordinateur : Image, Son, Commandes, les mesures ; à la place de Partager et du micro, la souris et la mise en veille.
- **Un seul avis en bas de l'image** : contenu protégé, clavier de la console, raccourcis, manette dans la barre, souris prise, ou « Cliquez dans l'image pour jouer au clavier et à la souris. », dans cet ordre.
- **Finie**, l'accueil le dit : « Partie terminée », « Reprendre la partie » ou « Réveiller et jouer » : hors de chez soi, elle repasse par la Station. Fermer la fenêtre pendant le réveil arrête l'attente. Un échec reste dans la fenêtre, avec « Réessayer ».

### Les réglages

Faits sur Mac le 28/12/2026 ; les autres apps suivent avec leur lot. Textes : `settings` dans `apps/core/src/i18n/ecrans`.

**Deux portes.** L'engrenage d'un ordinateur ouvre ses réglages ; ceux de l'app sont à part (Mac : ⌘,). Même page des deux côtés : un menu à gauche, une rubrique à droite, une recherche en haut qui connaît aussi les mots des habitués (codec, vsync, Alt+Tab). Un résultat amène à la ligne et la signale.

| Groupe | Rubriques | Pour qui |
|---|---|---|
| Cet appareil (« Ce Mac ») | Image ; Son, micro et caméra ; Commandes ; Connexion | gardé ici, pour cet ordinateur |
| L'ordinateur (« {nom} ») | Écrans et son ; Veille et réveil ; Applications ; Invités ; Prêt ; Enregistrements ; Mise à jour | tous ses appareils ; un appareil de confiance seulement ([droits.md](droits.md)) |
| Sa fiche, en touchant son nom | nom, teinte, certificat, accès, « Retirer » | cet appareil |
| App | Comptes ; Général ; Ce Mac ; Raccourcis ; PlayStation ; Mises à jour ; À propos | cet appareil |

- **Une rubrique verrouillée** garde ses lignes, éteintes, et dit pourquoi avec le texte du cœur. « Mise à jour » reste ouverte à qui peut redémarrer ou mettre à jour ; « Veille et réveil » reste ouverte quand l'ordinateur dort, pour le réveiller.
- **Les droits se relisent** à l'ouverture, à chaque rubrique et au retour dans l'app : la confiance donnée dans Admin ouvre la page sans la quitter. Une lecture ratée se refait seule.
- **Ordinateur prêté** : les réglages se lisent et ne se changent pas. « Reprendre l'ordinateur » et les vidéos restent utilisables. À l'accueil du Mac, de l'iPhone et de l'iPad, ses jeux et ses apps restent affichés, à voir seulement.
- **Mise à jour de loin** : le bouton est là si la Station le permet par ce chemin (`access.update`), avec « Il sera injoignable quelques minutes ». Sinon, la raison est écrite ; jamais un bouton sans effet. Une version qui demande l'installateur le dit.
- **Vidéo reçue** : l'app n'ouvre qu'un vrai `.mp4`, nom et contenu.
- **Un changement** se voit tout de suite. Refusé par la Station, il revient, lui seul, et la raison s'affiche telle quelle. Une Station qui demande un accord le dit avec sa phrase.
- **Un réglage que cette Station ou ce système n'a pas** n'est pas montré.
- **Image** : quatre profils, puis « Choisi par le profil » et « Quel que soit le profil ». La vitre montre un exemple simulé, et c'est écrit. « Ce que ça change » donne la netteté, le délai et le débit ; au-delà de ce que le réseau a tenu au test, il le dit.
- **Test du profil Auto** : une fenêtre avec le bloc, dont le trait avance avec les étapes. Rien ne change avant « Appliquer ».
- **Enregistrements** : « Télécharger » range la vidéo dans les téléchargements de l'appareil ; « Lire » fait de même, puis l'ouvre. Réseau coupé : « En attente du réseau… » (“Waiting for the network…”), jamais une erreur ; le transfert reprend où il en était.
- **Essayer le réveil** : seulement si un autre ordinateur connu dort. La demande part de celui dont on règle la veille.

### États de l'icône près de l'horloge

| État | Signe, dans la moitié libre | English |
|---|---|---|
| Au repos | l'autre moitié en contour | Idle |
| En session | une bande épaisse le long de la coupe | In session |
| Prêté | une personne | Lent |
| Enregistrement | un rond plein | Recording |
| Mise à jour prête | une flèche vers le bas | Update ready |
| Attention requise | un point d'exclamation | Attention needed |
| Station arrêtée ; Link sans ordinateur en ligne | un contour seul | Station stopped; no computer online |

Si plusieurs états se cumulent, un seul est montré, dans cet ordre : attention, enregistrement, prêté, session, mise à jour, repos. Au démarrage et à l'arrêt : le contour seul, et l'infobulle le dit.

### Textes de la 0.90

Les textes des nouveaux écrans sont dans `apps/core/src/i18n/ecrans`, en français et en anglais ([i18n.md](i18n.md), « Textes de la 0.90 »). Une app les lit là ou les recopie à l'identique dans son catalogue.

## Où sont les textes

Chaque app garde ses catalogues ([i18n.md](i18n.md), « Fichiers ») ; les textes ci-dessus y sont recopiés à l'identique. Un texte propre à une plateforme suit les mêmes règles.
