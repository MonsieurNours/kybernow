---
slug: connecter-un-appareil
titre: Connecter un appareil à votre ordinateur
title: Connecter un appareil à votre ordinateur · KyberNow
description: Installez KyberNow Link, ajoutez votre ordinateur par le réseau, un code, une adresse ou un QR code, puis ouvrez votre première session.
rubrique: Connecter un appareil
univers: commun
relu: 2026-12-29
duree: 3 min
connexes: [ce-qu-il-vous-faut, compte-kybernow, hors-de-chez-vous, profils-et-qualite]
---

Sur chaque appareil, vous installez KyberNow Link, puis vous y ajoutez votre ordinateur une fois. Ensuite, il vous attend à l'accueil de l'app, et « Se connecter » ouvre la session.

## Le principe

1. La Station est installée et en marche sur l'ordinateur : [Windows](/guide/installer-station-windows/), [Mac](/guide/installer-station-mac/) ou [Linux](/guide/installer-station-linux/).
2. Vous installez KyberNow Link sur l'appareil. Chaque appareil a son article, plus bas.
3. Sur le même réseau, l'ordinateur apparaît tout seul dans l'app : chaque Station s'annonce sur le réseau local.
4. Vous lui donnez accès : vous acceptez dans Admin le code à six chiffres que l'app affiche, ou vous entrez le compte créé à l'installation de la Station.
5. L'ordinateur arrive sur l'accueil de l'app. « Se connecter » ouvre la session.

## Au premier lancement de l'app

KyberNow Link commence par trois écrans d'accueil. Le deuxième propose un compte KyberNow : « Connecter un compte », « Créer un compte », ou « Continuer sans compte ». Le compte est facultatif. Avec lui, les ordinateurs de votre compte arrivent d'eux-mêmes, sans rien ajouter. Voir [Votre compte KyberNow](/guide/compte-kybernow/).

Le troisième écran, « Ajoutez votre ordinateur », montre les ordinateurs trouvés sur le réseau, avec « Ajouter ». Vous pouvez aussi passer ces écrans avec « Passer » et ajouter l'ordinateur plus tard, avec « Ajouter un ordinateur » sur l'accueil.

## Accepter le code dans Admin

C'est la façon la plus simple : rien à taper sur l'appareil.

1. Dans l'app, à côté de l'ordinateur trouvé « Sur ce réseau », choisissez « Ajouter ». L'app affiche « Comparez ce code », avec un code à six chiffres.
2. Sur l'ordinateur, ouvrez KyberNow Admin. La demande s'affiche sur l'Accueil ; sur une autre page, un bandeau propose « Voir la demande ». Sur un PC, le panneau de l'icône près de l'horloge montre aussi la demande ; sur un Mac, une notification l'annonce.
3. Vérifiez que le code est bien celui de l'appareil, puis cliquez sur « Accepter cet appareil ».

<!-- capture : admin.accueil | La demande d'accès dans Admin : comparez le code avant d'accepter. -->

L'appareil reçoit son propre accès, sans mot de passe à taper. Vous pourrez le lui retirer dans Accès, avec « Retirer l'accès ».

Vous pouvez aussi partir d'Admin : Accès › « Ajouter un appareil » › « Ajouter ici ». Une fois le code comparé, « Les codes sont identiques » permet de choisir ce que l'appareil pourra faire. « En faire un appareil de confiance » lui laisse aussi changer les réglages de l'ordinateur, le redémarrer et le mettre à jour.

Le code ne vaut que quelques minutes, puis « Demander un nouveau code » en tire un autre. Il ne passe que sur le réseau local : par un VPN, ajoutez l'ordinateur par son adresse.

> Bon à savoir : si une session est en cours sur l'ordinateur, la Station attend sa fin pour redémarrer et prendre en compte le nouvel accès. L'appareil peut se connecter juste après.

## Les façons d'ajouter un ordinateur

| Façon | Quand la choisir | Ce qu'il faut |
|---|---|---|
| Sur ce réseau | L'appareil est chez vous, sur le même réseau | L'ordinateur apparaît ; acceptez le code dans Admin |
| Entrer une adresse | Par un VPN, ou sur un réseau où l'ordinateur ne s'annonce pas | L'adresse IP ou le nom de l'ordinateur, et le port d'Admin |
| QR code ou lien | Un téléphone ou une tablette qui a une caméra, ou un ordinateur avec « Coller un lien » | Le QR code ou le lien d'Admin |
| Depuis votre Mac | Apple TV, iPhone ou iPad, quand l'app Mac connaît déjà l'ordinateur | Le même compte iCloud : il arrive tout seul |
| Connecter un compte | Sur tous vos appareils, chez vous et ailleurs | Votre compte KyberNow |
| Rejoindre avec un code | Un appareil loin de chez vous, sans que vous ayez à l'accepter | Le code et le mot de passe d'une invitation |

Le QR code et le lien se trouvent dans Admin : Accès › « Ajouter un appareil » › « Ajouter ici » › « Utiliser un QR code ou un lien ». Le lien contient l'adresse de l'ordinateur et l'empreinte de son certificat, jamais de mot de passe.

Une invitation se crée dans Accès, avec « Inviter à distance » : voir [Ajouter un appareil quand vous êtes loin](/guide/hors-de-chez-vous/).

« Rejoindre avec un code » sert aussi à entrer dans le partage d'un ami ou à emprunter son ordinateur : voir [Partager votre écran avec KyberNow Share](/guide/partager/) et [Prêter votre ordinateur](/guide/preter/).

## Ce que propose chaque app

Toutes les apps trouvent l'ordinateur sur le réseau et acceptent une adresse.

| App | En plus | Accès |
|---|---|---|
| [Mac](/guide/link-mac/) | Coller un lien | Un code ou le compte de la Station |
| [Windows](/guide/link-windows/) | Coller un lien | Un code ou le compte de la Station |
| [Linux et Steam Deck](/guide/link-linux-steam-deck/) | | Un code ou le compte de la Station |
| [Apple TV](/guide/apple-tv/) | Les ordinateurs de votre Mac | Un code ou le compte de la Station |
| [iPhone et iPad](/guide/iphone-ipad/) | Scanner un QR code, les ordinateurs de votre Mac | Un code ou le compte de la Station |
| [Android](/guide/android/) | Scanner un QR code (téléphone, tablette) | Un code ou le compte de la Station |
| [Téléviseur LG](/guide/televiseur-lg/) | | Un code |
| [Raspberry Pi](/guide/raspberry-pi/) | | Un code ou le compte de la Station |
| [Navigateur](/guide/navigateur/) | L'adresse d'Admin suivie de /link | Le mot de passe d'Admin |

<!-- capture : ajouter.ordi.a1 | Les ordinateurs trouvés sur le réseau, avec « Ajouter ». -->

## Par un VPN

Un VPN est un réseau privé et chiffré entre vos appareils, comme Tailscale ou WireGuard. Il marche sans relais : l'image va directement de votre ordinateur à votre appareil.

1. Installez le même VPN sur l'ordinateur et sur l'appareil, connectés au même compte ou au même réseau.
2. Par VPN, l'ordinateur n'apparaît pas tout seul dans l'app. Choisissez « Ajouter un ordinateur », puis « Entrer une adresse » : son adresse dans le VPN (par exemple 100.x.y.z avec Tailscale) et le port d'Admin. Vous pouvez aussi scanner le QR code d'Admin ou coller son lien.
3. Comparez les quatre premiers groupes de l'empreinte avec ceux qu'affiche Admin, puis donnez l'accès comme chez vous.

Sur l'Apple TV, l'iPhone et l'iPad, le code à six chiffres ne passe pas par le VPN : entrez l'identifiant et le mot de passe du compte de la Station.

> Bon à savoir : n'ouvrez pas les ports de KyberNow sur internet depuis votre box (une « redirection de ports »). Ni le relais ni un VPN n'en ont besoin, et votre ordinateur reste invisible pour le reste d'internet.

## Vérifier l'empreinte

Chaque Station prouve son identité avec un certificat qu'elle a créé à l'installation. Son empreinte est une suite de groupes de caractères.

- Trouvé sur le réseau, ou ajouté par un lien ou un QR code, l'ordinateur est déjà vérifié : l'app connaît son empreinte et la compare toute seule.
- Ajouté par son adresse, l'app vous montre quatre groupes et vous demande « Est-ce bien PC du bureau ? ». Comparez-les avec ceux qu'affiche Admin, dans Accès, sous « Ce que contient le lien » (« Utiliser un QR code ou un lien »). « Ce sont les mêmes » : c'est bien votre ordinateur. « Ils sont différents » : n'allez pas plus loin.

## Ensuite, à l'accueil

L'ordinateur s'affiche avec son état : « En ligne », « Hors ligne », ou « Hors de chez vous » quand l'app le joint par le relais. Hors ligne, « Réveiller l'ordinateur » l'allume à distance, si le réveil par le réseau est autorisé dans Admin, page Réseau.

Choisissez un profil : Jeu, Bureau, Max ou Auto. Voir [Profils, format vidéo, débit et HDR](/guide/profils-et-qualite/). Sous l'ordinateur, l'accueil montre ses jeux et ses apps : un clic ouvre la session et lance celui que vous avez choisi.

## Si ça ne marche pas

- **L'ordinateur n'apparaît pas.** Vérifiez qu'il est allumé, que la Station tourne et que l'appareil est sur le même réseau. Sur un PC, le réseau doit être classé « Privé » dans Windows. Par un VPN, passez par l'adresse.
- **Le code a expiré, ou Admin l'a refusé.** Choisissez « Demander un nouveau code » et acceptez-le plus vite.
- **« Le mot de passe a changé ».** Il a été changé dans Admin. Entrez le nouveau, ou demandez l'accès avec un code.
- **« Cet appareil ne reconnaît plus l'ordinateur ».** C'est normal si la Station a été réinstallée avec « Repartir de zéro ». Comparez la nouvelle empreinte avec celle d'Admin, puis « Ajouter de nouveau ». Sinon, ne vous connectez pas.
- **« L'ordinateur ne répond pas ».** Vérifiez qu'il est allumé et que KyberNow Station est en marche, puis « Réessayer ».
- **L'app demande de mettre la Station à jour.** La Station est trop ancienne pour cette façon d'ajouter. Mettez-la à jour : voir [Mettre à jour KyberNow](/guide/mettre-a-jour/).
