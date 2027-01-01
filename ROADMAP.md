# KyberNow — prévu

[English](ROADMAP.en.md) · Français

Ce qui est prévu ou à essayer, et seulement ici : les autres documents décrivent ce qui existe ([docs/i18n.md](docs/i18n.md#documentation)). Une ligne sort de ce fichier quand elle est faite ; ce qu'elle a apporté va alors dans la doc de l'app concernée et dans `CHANGELOG.md`.

## Essais à faire

- **Steam Deck** : une session sur le Deck (l'app Linux n'est essayée en session que dans la VM).
- **Raspberry Pi** : l'app (.deb) et KyberNow Link OS sur une vraie carte : firmware (tryboot), Plymouth, décodeur V4L2, sortie HDMI (dont le 1080p à 120 Hz sur Pi 5), son, Bluetooth, CEC.
- **iPad** : écran externe et Stage Manager.
- **Android** : 1080p à 120 Hz sur la Shield, mise à jour de bout en bout depuis une version publiée, une tablette, une console portable, DeX et ChromeOS ; vibrations de la DualSense et de la manette Shield sur la Shield ; pertes de son sur la Shield en 4K 60 (Ethernet à 100 Mbit/s) à revoir en gigabit ou à débit plus bas.
- **Téléviseurs LG** : latence sur la G2 en 4K à 120 Hz, 1440p et 1080p, à 30, 60 et 120 i/s ; écart son-image et latence ajoutée du 5.1 Dolby ; Magic Remote en souris : mouvements envoyés quand le pointeur du téléviseur est caché.
- **Station** : le mode « Pour toute connexion » (écran virtuel créé en cours de flux) ; sur un vrai PC Windows, le redémarrage et la mise à jour de la Station depuis une app, le dernier recours de la connexion, les cartes réseau listées pour le réveil et un vrai réveil depuis la veille et après un arrêt complet.
- **Icône près de l'horloge** : sur Mac, les notifications du système (et leur demande d'autorisation), l'inscription à l'ouverture de session et un vrai lancement à l'ouverture de session, la fenêtre fermée en plein écran pendant une session ; sur un vrai PC Windows, le haut du menu en session et l'icône allumée, les échelles 100 % et 200 %, les bannières de notification, « ne répond toujours pas » après 2 min de réveil.
- **Multi-écrans** : sur un PC Windows et sur un Linux à plusieurs écrans (validé sur Mac le 26/10/2026) ; une session à plusieurs écrans juste après l'installation ou le redémarrage de la Station.
- **Plusieurs ordinateurs à la fois** : deux sessions qui tournent en même temps sur Windows et sur Linux (validé sur Mac le 27/10/2026) ; sous Windows, une fin de session qui en a coupé une autre une fois dans la VM (chaque chemin de fin est maintenant au journal).
- **KyberNow Share et relais** : les images à part d'un invité sur les cartes AMD (AMF) et Intel (QSV) ; le reste des vérifications des correctifs 0019 et 0020 est dans [docs/kyber-changes.md](docs/kyber-changes.md). Les deux sessions à la fois sous Windows et Linux sont sur la ligne « Plusieurs ordinateurs à la fois ».
- **HDR** : les apps Windows, Android et Linux sur un vrai écran HDR (écrites, jamais essayées sur un écran HDR).
- **Consoles PlayStation** : une PS4 ; une partie hors de chez soi par le vrai relais et une vraie Station (essayée seulement sur la boucle locale du Mac, vers la PS5 Pro) ; les apps autres que celle du Mac.
- **KyberNow Station pour Linux** (bêta) : sur une vraie machine x86_64, avec une carte NVIDIA (NVENC) ou Intel/AMD (VA-API) : une session de bout en bout depuis une app (image, son, latence), la mise à jour depuis Admin (apt et dnf, retour arrière), l'icône, le prêt, les manettes, le stylet, le presse-papiers sous Wayland ; Bazzite, Fedora Atomic et SteamOS.
- **Stylet** : une vraie tablette graphique (Mac, Windows, Linux), un Apple Pencil et un stylet Android, face à une Station.
- **Clavier automatique** ([docs/clavier-automatique.md](docs/clavier-automatique.md)) : un vrai iPhone, un iPad et un téléphone Android face à une Station Windows et une Station Mac ; l'écran de verrouillage de Windows avec un code PIN (chiffres, puis « ABC ») ; le client web dans Safari (iPhone, iPad) et Chrome (Android) ; KDE.
- **Jeux et apps à l'accueil** ([docs/titres.md](docs/titres.md)) : de vraies bibliothèques Steam, Epic (ancien et nouveau lanceur), GOG (avec et sans Galaxy) et Ubisoft Connect sous Windows ; Steam et Epic sur Mac ; Steam et Heroic sous Linux ; les jaquettes de GOG et d'Ubisoft, lues d'après des descriptions publiques ; un jeu lancé, déjà ouvert, à mettre à jour, désinstallé.
- **Mesures de l'audit du 20/10/2026** (mode opératoire : [docs/archives/mesures.md](docs/archives/mesures.md)) : latence d'affichage de l'app Mac (garde « une image en vol », plein écran présenté directement ou composé) ; droits Windows (droits de `ProgramData`, niveau d'intégrité de l'icône) ; Wi-Fi saturé (file d'envoi profonde ou courte par défaut) ; modes de l'écran virtuel SudoVDA (politique « suivre / remettre »).

## KyberNow Station et Admin

- **Station Mac, demandes à Apple** ([docs/station-macos.md](docs/station-macos.md)) : le droit HID virtuel (`com.apple.developer.hid.virtual.device`), qui donnera les manettes (CoreHID, prêt) ; `persistent-content-capture`, pour ne plus avoir le rappel mensuel d'enregistrement de l'écran.
- **Station Linux, HDR** : quand GNOME ou KDE sauront créer un écran virtuel en BT.2100 ([docs/station-linux.md](docs/station-linux.md), « HDR »).
- **H.264 muet sur une carte Intel** : PC-ATELIER (Intel UHD) envoie bien du HEVC mais aucune image en H.264 (« son encodeur ne répond pas »), déjà en 0.5 ; à comprendre côté Station (encodeur de Kyber, QSV).
- **Écran virtuel sans contournement** : un pilote qui gère vraiment plusieurs écrans (SudoVDA corrigé et recompilé, ou Kidd), pour retirer l'agrandissement du pointeur et la capture des écrans secondaires par Windows Graphics Capture (voir `server/README.md`).
- **Écran virtuel Kidd** quand Kyber le publiera, derrière l'interface déjà en place.
- **Pilote audio signé KyberNow** (certificat EV + Partner Center), si les haut-parleurs de Steam ne suffisent plus.
- **Pilote d'écran virtuel attesté** (EV + Partner Center), pour ne plus ajouter le certificat de SudoVDA aux autorités racines.
- **Signature Authenticode** de l'installateur, de l'app Windows et du paquet de mise à jour manuelle (SignPath visé ; préalable : binaires Windows construits en CI).
- **Réglages de l'ordinateur depuis une app** ([docs/droits.md](docs/droits.md)), sur de vraies Stations : une vraie nuit, réglage « Rester éveillé » allumé puis coupé ; l'ordinateur éteint puis rallumé, « Démarrer avec l'ordinateur » coupé puis rallumé ; une longue vidéo téléchargée par le relais, réseau coupé en route.
- **Sessions inactives** ([docs/sessions-inactives.md](docs/sessions-inactives.md)), écrit, avis montré par le client web seulement ; à essayer sur de vraies Stations : réglage sur 15 min, un film jusqu'à l'avis, « Rester », puis la fin et « Revenir » ; l'onglet caché, la notification permise ou non, puis le retour ; une manette posée sur une table et une souris sur un tapis pendant 15 min ; l'ordinateur mis en veille pendant le décompte ; un invité et un prêt laissés seuls ; un enregistrement en cours ; une app 0.13.5 laissée seule une heure.
- **Réveil d'un ordinateur par un autre** ([docs/reveil.md](docs/reveil.md)), écrit, à essayer sur de vrais ordinateurs :
  - deux ordinateurs de la maison à jour, allumés, et un appareil de confiance des deux : chacun apparaît dans Admin de l'autre (Système) en moins d'une minute, avec « peut réveiller cet ordinateur » ;
  - Wi-Fi coupé juste avant, donc en 4G, l'un en veille : « Réveiller l'ordinateur », « Demande envoyée par… », puis « En ligne » ; pareil chez soi depuis un iPhone ;
  - Windows, Mac et Linux dans les deux rôles ; en veille, en veille prolongée, éteint ; par câble et en Wi-Fi ;
  - l'ordinateur endormi débranché : au bout de deux minutes, le texte qui dit quoi vérifier ;
  - « Réveiller » dans Admin, puis « Il était en ligne … s après » ; un Mac endormi ne se réveille pas tout seul pendant une nuit à côté d'une Station allumée ;
  - « Peut réveiller vos autres ordinateurs » coupé, « Réveillé par » sur un autre ordinateur, « Oublier » puis « Reprendre » ;
  - un ordinateur en Wi-Fi avec une adresse privée, ou derrière un répéteur : Admin de l'autre dit « peut réveiller », ou « n'a pas pu vérifier la carte » ; de même sous Windows avec « Adresses matérielles aléatoires », sous Linux avec une adresse clonée ;
  - deux ordinateurs sur deux réseaux (invités de la box, ou un VPN) : refus, rien ne part ;
  - KDE : pendant une session, l'ordinateur ne se met plus en veille de lui-même, et « Mettre en veille » marche toujours ;
  - Mac, « Démarrer avec l'ordinateur » coupé : Kyber sorti en erreur revient en une dizaine de secondes, puis de moins en moins vite s'il s'arrête encore.
- **Réveil par le réseau sur iPhone, iPad et Apple TV** : demander à Apple l'autorisation multicast (`com.apple.developer.networking.multicast`), pour envoyer le paquet en diffusion et pas seulement en direct.
- **API du contrôleur** : inventorier ce que `kycontroller` expose en HTTP (état de session, métriques).

## KyberNow Link

- **Android** : mise en page des pliables ; écran externe en pupitre (image sur l'écran branché, appareil en pupitre) ; Play Store en test interne.
- **Android TV + Station** : envoi des ordinateurs du téléphone au téléviseur (code affiché au téléviseur, relais par Admin).
- **iPhone et iPad** : TestFlight pour testeurs internes (profil App Store, archive Release, `xcodebuild -exportArchive`), puis l'App Store.
- **Apple TV** : TestFlight, puis l'App Store.
- **App Store (iPhone, iPad, Apple TV)** : ce qui reste avant la soumission, voir [docs/app-store.md](docs/app-store.md) : Station de démonstration joignable par le relais pour l'App Review, vidéo, fiche et captures, étiquettes de confidentialité, questionnaire du chiffrement (déclaration à l'ANSSI), licence de Kyber à confirmer.
- **Téléviseurs LG** : dépôt Homebrew Channel, pour des mises à jour installées depuis le téléviseur ; vibrations et gâchettes adaptatives de la DualSense par le service Bluetooth de webOS.
- **Linux** : import DMA-BUF sans copie des images VA-API (4K à 120 Hz) ; décodage NVDEC pour les cartes NVIDIA ; dépôt Flatpak ou Flathub, pour des mises à jour installées seules.
- **Raspberry Pi** : publier le dépôt apt (clé GPG, hébergement, appel dans `release.sh`) ; voie sans copie (images SAND posées sur un plan DRM) ; le HDR (un plan 10 bits en KMS/DRM, que SDL2 ne donne pas).
- **Client web** : le stylet (Pointer Events vers kynput) et le micro (flux montant dans le moteur wasm ; la page est prête).
- **KyberNow Link OS** : installer la mise à jour pendant la veille ; une bande sonore composée pour l'allumage, à la place de la synthèse de `chime.rs`.

## KyberNow Share

Tout ce qui fait entrer quelqu'un d'autre sur votre ordinateur. Nom choisi le 26/10/2026 ; logo signé SHARE, comme STATION, ADMIN et LINK.

- **Image du navigateur en WebTransport par le relais** (sauf Safari) : le relais lirait le nom dans le premier paquet QUIC et ferait suivre sans déchiffrer ; aujourd'hui, par le relais, le navigateur prend l'image en WebSocket.
- **« Auto » qui suit la fenêtre** : la qualité « Auto » d'un invité est mesurée à son arrivée (écran de l'appareil, décodeur) ; la refaire quand sa fenêtre change d'écran.
- **Partage lancé depuis le PC** : le premier invité fixe le format et le débit de l'image partagée.
- **Invité retiré** : il peut revenir avec le même code tant que l'hôte n'a pas demandé « Nouveau code ».
- **Public Suffix List** : inscrire `share.kybernow.app` à la liste, pour que les navigateurs traitent l'adresse de chaque Station (`<identifiant>.share.kybernow.app`) comme un site à part (cookies, stockage).
- **Lien montant de la maison** : le partager équitablement entre plusieurs invités.
- **Prêt de l'ordinateur** (publié en 0.9.0, contrat : [docs/pret.md](docs/pret.md)), suite : réveiller l'ordinateur endormi pour un ami hors de chez vous ; manettes et écran tactile branchés au PC bloqués pendant un prêt ; fenêtres des apps lancées en administrateur.
- **Piste** : prêter l'ordinateur pendant que vous l'utilisez, par une machine virtuelle qui partage la carte graphique (Hyper-V) ; demande Windows Pro et une 2e licence, se heurte aux anti-triche, encodeur à vérifier.

## DualSense entière ([docs/dualsense.md](docs/dualsense.md))

Écrit pour les Stations Mac et Linux, et sur la DualShock 4 virtuelle de Windows : gyroscope, pavé tactile, batterie, lumière, et gâchettes adaptatives hors de Windows. **Jamais essayé avec une vraie manette ni dans un jeu.**

- **Essais** : la liste « Reste à essayer » de la page.
- **Windows** : une vraie DualSense demande un pilote ; voie à choisir.
- **Vibrations HD et haut-parleur** : le chemin est écrit jusqu'à la manette, dans les apps Mac, Windows et Linux ; la Station Linux a la manette virtuelle avec sa carte son (jamais essayée avec le vrai module du noyau, ni avec une manette) ; il manque celles de Mac et de Windows, et le bouton dans Admin.
- **Navigateur** : WebHID dans Chrome et Edge.
- **Réglage « Manette vue par les jeux »** dans chaque app, à la place de « Xbox 360 » et « Fidèle ».

## Publication, CI, site, marque

- **Copies des anciens noms** (`KyberNow-Server-Setup.exe`, `KyberNow-Setup.exe`, `KyberNow-Client-Setup.exe`, `KyberNow-macOS.zip`) : les retirer quand les installations en 0.3.1 et avant auront disparu.
- **CI** : compiler l'app Mac (avec un `KyberSDK-macOS.zip`) et les binaires Windows.
- **Kyber** : remonter le correctif de `strip` (cargo-c, éditeur de liens d'Xcode 27).
- **Site** : retirer les marques « bêta » à la 1.0 ; revoir les cartes Apple TV, iPhone et iPad quand ces apps passeront par TestFlight ou l'App Store.
