---
slug: installer-station-mac
titre: Installer KyberNow Station sur Mac
title: Installer KyberNow Station sur Mac · KyberNow
description: Installez KyberNow Station sur un Mac à puce Apple, donnez les trois autorisations de macOS et retrouvez ce Mac sur vos autres écrans.
rubrique: Installer la Station
univers: commun
relu: 2026-12-29
duree: 5 min
connexes: [ce-qu-il-vous-faut, connecter-un-appareil, clavier-et-raccourcis, compte-kybernow]
---

Le Mac devient une Station comme un PC : même Admin, mêmes apps pour s'y connecter, avec un écran virtuel à la taille de chaque appareil et le son jusqu'au 7.1. L'installation prend environ trois minutes, jusqu'à votre premier appareil, et rien ne change sur le Mac avant que vous cliquiez sur « Installer ».

## Avant de commencer

- Un Mac à puce Apple (M1 ou plus récent), sous macOS 15 Sequoia ou plus récent.
- Le mot de passe de votre session macOS, demandé une fois.
- Un câble Ethernet vers la box, si possible : l'installateur le préfère au Wi-Fi pour jouer.

## Ouvrir l'installateur

1. Sur le Mac à partager, téléchargez [KyberNow-Station-Mac.dmg](https://github.com/MonsieurNours/kybernow/releases/latest/download/KyberNow-Station-Mac.dmg) et ouvrez-le.
2. Lancez « Installer KyberNow Station ». L'app est signée et notarisée par Apple : macOS l'ouvre sans avertissement.

## Bienvenue

L'installateur analyse le Mac : puce Apple, version de macOS, réseau, ports réseau, écrans et son. Un Mac à processeur Intel, ou une version de macOS trop ancienne, arrête là l'installation.

« Options » montre des choix qui conviennent à la plupart des Mac. Vous pourrez les changer plus tard.

- **Écran à la taille de l'appareil** : le Mac crée un écran virtuel pour chaque session, en HDR si l'appareil le demande. Ses propres écrans s'éteignent et reviennent à la fin.
- **Son sur vos appareils** : le son sort de votre appareil, jusqu'au 7.1, et le Mac reste muet. Une sortie son « KyberNow » est ajoutée.
- **Démarrer avec le Mac** : vos appareils le trouvent dès l'ouverture de votre session.
- **Garder le Mac joignable** : pas de veille pendant une session, et vos appareils peuvent le réveiller.
- **Ports réseau** : deux ports, l'un pour l'image, le son et les commandes, l'autre pour Admin. « Modifier » permet d'en choisir d'autres.

Cliquez sur « Installer ». macOS demande le mot de passe de votre Mac, une seule fois : pour copier l'app dans Applications, ajouter la sortie son, ouvrir le pare-feu s'il est allumé et permettre le réveil par le réseau.

Si la Station est déjà sur ce Mac, l'installateur demande d'abord quoi faire de ses réglages. Avec « Garder mes réglages », vos appareils se reconnectent sans rien refaire. Avec « Repartir de zéro », il faudra les ajouter de nouveau.

## Votre accès

La copie avance pendant que vous choisissez comment protéger le Mac.

- **« Avec un compte KyberNow »**, conseillé : le Mac apparaît sur tous vos appareils. « Connecter un compte » ou « Créer un compte », puis la page du relais s'ouvre dans votre navigateur, où vous confirmez. La passkey peut passer par Touch ID.
- **« Avec un mot de passe »** : 10 caractères au moins, pour ce Mac seulement, sans compte en ligne.

« Utiliser un autre relais » sert si vous avez [votre propre relais](/guide/installer-votre-relais/). Voir [Votre compte KyberNow](/guide/compte-kybernow/).

## Autorisations

macOS vous demande trois accords. Pour chacun, cliquez sur « Ouvrir le réglage », puis activez « KyberNow Station » dans le réglage de macOS. La ligne se coche toute seule.

1. **Enregistrement de l'écran**, pour envoyer l'image du Mac à vos appareils.
2. **Accessibilité**, pour que le clavier et la souris de vos appareils pilotent le Mac.
3. **Micro**, pour lire le son de la session, que macOS range avec les micros. Votre vrai micro n'est jamais écouté.

« Continuer » passe à la suite. Sans les trois accords, il manquera l'image, les commandes ou le son : vous pourrez les donner plus tard depuis l'icône de la barre des menus.

<!-- capture : admin2.inst.mac | Les trois autorisations de macOS, à activer une par une. -->

## Votre premier appareil

Scannez le QR code avec votre téléphone ou votre tablette, sur le même réseau que le Mac : il ouvre KyberNow Link, ou la page pour l'installer. Choisissez le Mac dans l'app, vérifiez que les deux codes sont identiques, puis « Accepter cet appareil ». « Appareil de confiance » est allumé : l'appareil pourra aussi changer les réglages du Mac. « Plus tard » passe cette étape.

Pour une télé ou un autre ordinateur, voir [Connecter un appareil à votre ordinateur](/guide/connecter-un-appareil/).

## C'est fait

« Terminer » ferme l'installateur. L'icône KyberNow Station est dans la barre des menus, en haut à droite : elle dit l'état de la Station et mène à Admin. Admin s'ouvre dans votre navigateur, avec le mot de passe choisi à l'installation ou avec « Continuer avec votre compte KyberNow ». La première fois, le navigateur affiche un avertissement de sécurité, parce que la Station signe elle-même sa connexion : acceptez-le.

Admin a cinq espaces : Accueil, Accès, Réseau, Sécurité et Dépannage. Les réglages de tous les jours se font dans KyberNow Link, réglages de l'ordinateur, sur un appareil de confiance.

## Pendant une session

- Le Mac crée un écran virtuel à la taille de l'appareil et éteint ses propres écrans, comme un PC. Ils se rallument à la fin, dans la même disposition.
- Le son part vers l'appareil par la sortie KyberNow, en stéréo, 5.1 ou 7.1, et la sortie d'avant revient à la fin.
- Un Mac verrouillé se diffuse aussi : vous tapez son mot de passe depuis votre appareil.
- La Station tourne dans votre session. Après un redémarrage du Mac, ouvrez la session une fois devant lui.
- Depuis un PC ou une télé, la touche ⊞ vaut ⌘. Dans la barre de session, Commandes › « Touches » propose les combinaisons du Mac, et le réglage « Ctrl agit comme ⌘ » vous laisse copier et coller avec Ctrl. Voir [Clavier, souris et raccourcis](/guide/clavier-et-raccourcis/).

> Bon à savoir : macOS 15 rappelle de temps en temps qu'une app enregistre l'écran. Confirmez : c'est la Station.

## Si ça ne marche pas

- **« Installation annulée ».** macOS a besoin du mot de passe de votre Mac pour mettre l'app dans Applications et ajouter la sortie son. Relancez l'installateur et tapez-le.
- **Pas d'image sur l'appareil.** L'accord Enregistrement de l'écran manque. Donnez-le depuis l'icône de la barre des menus, « Station », puis « Autorisations ».
- **Le clavier et la souris ne font rien.** L'accord Accessibilité manque.
- **Pas de son.** L'accord Micro manque. Si l'installateur dit que la sortie son est posée mais que macOS ne la montre pas encore, elle apparaîtra au prochain démarrage du Mac.
- **Rien ne répond après un redémarrage.** Ouvrez votre session sur le Mac. La Station démarre avec elle.
