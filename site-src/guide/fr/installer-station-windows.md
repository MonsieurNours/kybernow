---
slug: installer-station-windows
titre: Installer KyberNow Station sur Windows
title: Installer KyberNow Station sur Windows · KyberNow
description: Installez KyberNow Station sur votre PC Windows en trois minutes, écran par écran, jusqu'à votre premier appareil.
rubrique: Installer la Station
univers: commun
relu: 2026-12-29
duree: 5 min
connexes: [ce-qu-il-vous-faut, connecter-un-appareil, compte-kybernow, mettre-a-jour]
---

L'installateur met en place la Station sur le PC à partager : le moteur Kyber, KyberNow Admin, l'écran virtuel, les manettes et le son. Comptez environ trois minutes, en quatre étapes, jusqu'à votre premier appareil. Rien ne change sur le PC avant que vous cliquiez sur « Installer ».

## Avant de commencer

- Un PC sous Windows 10 ou 11, et un compte administrateur.
- Le pilote de votre carte graphique (NVIDIA, AMD ou Intel), à jour.
- Steam installé, pour que le son parte vers vos appareils.
- Le détail est dans [Ce qu'il vous faut pour commencer](/guide/ce-qu-il-vous-faut/).

## Ouvrir l'installateur

1. Sur le PC à partager, téléchargez [KyberNow-Station-Setup.exe](https://github.com/MonsieurNours/kybernow/releases/latest/download/KyberNow-Station-Setup.exe) et ouvrez-le.
2. Si Windows SmartScreen bloque l'ouverture, cliquez sur « Informations complémentaires », puis sur « Exécuter quand même ».
3. Windows demande l'autorisation d'administrateur, parce que l'installateur ajoute des pilotes et des services. La fenêtre indique « Éditeur inconnu » : les fichiers de KyberNow pour Windows ne portent pas encore de signature Authenticode, celle qui nomme l'éditeur d'un programme. Acceptez.

## Bienvenue

L'installateur examine le PC : carte graphique, pilote graphique, réseau, ports réseau, écran, alimentation et son. « Tout est prêt » ou « Un point à voir » résume le résultat, et « Voir le détail » montre chaque ligne. S'il y a un point à voir, sa solution est écrite à côté, avec « Vérifier de nouveau ».

Seul un pilote NVIDIA trop ancien arrête l'installation : « Un point à régler avant d'installer » donne la version attendue et un bouton « Ouvrir le site de NVIDIA ».

« Options » montre des choix qui conviennent à la plupart des PC. Vous pourrez les changer plus tard.

- **Écran à la taille de l'appareil** : le PC crée un écran virtuel pour chaque session, à la définition et à la fréquence de l'appareil. Son pilote libre (SudoVDA) n'est pas signé par Microsoft : son certificat est ajouté à ceux de Windows, et retiré si vous désinstallez la Station.
- **Manettes** : le PC reconnaît les manettes de vos appareils grâce au pilote ViGEmBus. Il faudra peut-être redémarrer.
- **Son sur vos appareils** : le son sort de votre appareil, jusqu'au 7.1, et le PC reste muet. Les haut-parleurs virtuels de Steam s'en chargent.
- **Démarrer avec l'ordinateur** : vos appareils trouvent le PC dès l'allumage, avant même l'ouverture de votre session Windows.
- **Performances maximales** : la carte graphique ne ralentit plus pour économiser l'énergie pendant une session.
- **Ports réseau** : l'installateur en choisit deux au hasard parmi ceux qui sont libres, entre 20000 et 44999, en évitant ceux de Windows, de Steam et de Sunshine. Un port est un numéro d'entrée sur le PC : vos appareils passent par l'un pour l'image, le son et les commandes, par l'autre pour Admin. « Modifier » permet d'en choisir d'autres.

Si Windows considère votre réseau comme public, l'installation le passe en privé : sans cela, vos appareils ne pourraient pas joindre le PC.

Cliquez sur « Installer ».

## La Station est déjà sur le PC

L'installateur demande quoi faire de vos réglages.

- « Garder mes réglages » ne remplace que les programmes. Vos appareils se reconnectent sans rien refaire, et il n'y a ni accès à choisir ni appareil à ajouter.
- « Repartir de zéro » : tous vos appareils perdent l'accès, il faudra les ajouter de nouveau.

## Votre accès

La copie commence, sa progression s'affiche, et l'installateur vous demande en même temps comment protéger le PC.

<!-- capture : installer.acces | Pendant la copie, choisissez un compte KyberNow ou un mot de passe. -->

- **« Avec un compte KyberNow »**, conseillé : le PC apparaît sur tous vos appareils, chez vous comme en voyage, et vous pouvez l'ouvrir à d'autres personnes. Choisissez « Connecter un compte » ou « Créer un compte ». La page du relais s'ouvre dans votre navigateur : connectez-vous, puis confirmez. Si votre compte gère une famille ou une équipe, choisissez à qui le PC appartient. La Station ne voit pas votre mot de passe.
- **« Avec un mot de passe »** : 10 caractères au moins, pour cet ordinateur seulement, sans compte en ligne. Vous pourrez connecter un compte plus tard, dans Admin › Accès › « Compte KyberNow ».

Le relais proposé est `share.kybernow.app`. « Utiliser un autre relais » sert si vous avez [votre propre relais](/guide/installer-votre-relais/). Voir [Votre compte KyberNow](/guide/compte-kybernow/).

L'installateur ajoute aussi le micro de vos appareils (VB-CABLE) et ouvre le pare-feu de Windows, pour votre réseau privé seulement : les deux ports, et le port 5353, qui permet à vos appareils de trouver le PC tout seuls.

## Votre premier appareil

1. Scannez le QR code avec votre téléphone ou votre tablette, sur le même réseau que le PC. Il ouvre KyberNow Link, ou la page pour l'installer. Pour une télé ou un autre ordinateur, allez sur [www.kybernow.app/telecharger](https://www.kybernow.app/telecharger/).
2. Dans l'app, choisissez le PC. L'installateur affiche que l'appareil demande l'accès, avec un « Code à comparer » : il doit être le même que sur l'appareil.
3. « Appareil de confiance » est allumé : l'appareil pourra aussi changer les réglages du PC. Éteignez-le si d'autres personnes se servent de l'appareil.
4. Choisissez « Accepter cet appareil ».

« Plus tard » passe cette étape : voir [Connecter un appareil à votre ordinateur](/guide/connecter-un-appareil/).

<!-- capture : installer.appareil.demande | Vérifiez que les deux codes sont identiques avant d'accepter. -->

## C'est fait

« Terminer » ferme l'installateur, « Ajouter un autre appareil » revient au QR code. Si les manettes l'exigent, « Redémarrer maintenant » : elles ne fonctionneront qu'après le redémarrage, tout le reste est prêt.

## L'icône et Admin

L'icône de KyberNow Station est près de l'horloge de Windows. Son dessin dit l'état : un contour seul quand la Station est arrêtée, une bande le long de la coupe pendant une session, un point d'exclamation quand quelque chose vous attend. Un clic ouvre un panneau, un clic droit un menu, avec « Ouvrir Admin », « Partager un écran », « Prêter l'ordinateur » et « Redémarrer la Station ».

Admin s'ouvre dans votre navigateur, avec le mot de passe choisi à l'installation ou avec « Continuer avec votre compte KyberNow ». La première fois, le navigateur affiche un avertissement de sécurité. C'est normal : la Station chiffre la connexion avec un certificat qu'elle a créé elle-même, et que le navigateur ne connaît pas. Acceptez-le pour continuer.

Admin a cinq espaces : Accueil, Accès, Réseau, Sécurité et Dépannage. Les réglages de tous les jours (écrans, son, apps, invités, prêt) se font dans KyberNow Link, réglages de l'ordinateur, sur un appareil de confiance.

Pour ajouter le PC à la main dans une app après une installation avec mot de passe, l'identifiant est « kybernow ».

> Bon à savoir : pour installer la Station sur les PC d'une équipe sans passer par ces écrans, l'installateur se lance aussi en silencieux, avec un jeton d'enrôlement. Voir [Familles et équipes](/guide/familles-et-equipes/).

## Si ça ne marche pas

- **« Il manque le pilote de la carte graphique ».** Installez le pilote de NVIDIA, d'AMD ou d'Intel, puis « Vérifier de nouveau ». Sans lui, le processeur compresse l'image, plus lentement.
- **« Le son sortira aussi de l'ordinateur ».** Steam n'est pas installé. Choisissez « Télécharger Steam », installez-le, puis vérifiez de nouveau.
- **Un message parle de Microsoft Edge WebView2.** Ce composant de Microsoft manque sur le PC, et l'installateur en a besoin pour s'afficher. Installez-le depuis la page de Microsoft qui s'ouvre, puis relancez l'installateur.
- **Kyber est déjà installé.** L'installateur le retire et le remplace par la Station, qui contient le même moteur.
- **« Votre appareil n'apparaît pas ».** Vérifiez qu'il est sur le même réseau que le PC. Un Wi-Fi « invité » les sépare souvent. Par un VPN, ajoutez le PC par son adresse.
- **Les manettes ne répondent pas.** Redémarrez le PC une fois.
