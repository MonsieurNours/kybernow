---
slug: navigateur
titre: Utiliser votre ordinateur dans un navigateur
title: KyberNow dans un navigateur · KyberNow
description: Ouvrez votre ordinateur dans Chrome, Edge, Safari ou Firefox, sans rien installer, depuis une tablette ou un ordinateur d'emprunt.
rubrique: Connecter un appareil
univers: commun
relu: 2026-12-29
duree: 2 min
connexes: [connecter-un-appareil, hors-de-chez-vous, partager, profils-et-qualite]
---

Sans rien installer, vous retrouvez votre ordinateur dans un navigateur, sur n'importe quel appareil. C'est pratique pour travailler depuis une tablette ou un ordinateur d'emprunt.

## Avant de commencer

- Un navigateur récent : Chrome ou Edge de préférence, Safari et Firefox aussi.
- Un appareil sur le même réseau que l'ordinateur, ou relié à lui par un VPN. Sinon, voir [Hors de chez vous, depuis votre compte](#hors-de-chez-vous-depuis-votre-compte).
- Le mot de passe de KyberNow Admin, choisi à l'installation de la Station.

## Ouvrir la session

1. Dans le navigateur, ouvrez l'adresse d'Admin suivie de `/link`, par exemple `https://192.168.1.20:31415/link`. L'adresse exacte s'affiche à la fin de l'installation de la Station. Dans Admin, l'Accueil a aussi le bouton « Ouvrir dans le navigateur ».
2. Le navigateur affiche un avertissement de sécurité. C'est normal : la Station chiffre la connexion avec un certificat qu'elle a créé elle-même. Acceptez-le pour continuer.
3. Saisissez le mot de passe d'Admin.
4. Choisissez un profil (Jeu, Bureau ou Max), puis « Se connecter ». La session s'ouvre dans la page. Amenez le pointeur en haut de l'image pour afficher la barre de session.

<!-- capture : web.accueil | Votre ordinateur, ouvert dans le navigateur. -->

Sur un téléphone ou une tablette, touchez un champ de texte de l'ordinateur : un bouton « Clavier » apparaît à côté.

## Hors de chez vous, depuis votre compte

Vous pouvez ouvrir votre ordinateur dans un navigateur, où que vous soyez, avec votre [compte KyberNow](/guide/compte-kybernow/) et une clé (passkey) ajoutée d'avance.

1. **Chez vous, une fois** : dans Admin, ouvrez « Sécurité », les clés d'« Admin à distance », puis « Ajouter une clé ». Lisez le QR code avec votre téléphone, puis confirmez la clé dans Admin, avec le même code des deux côtés. « Accès hors de chez vous » doit être allumé, et l'ordinateur relié à votre compte.
2. **Ailleurs** : connectez-vous à votre compte sur share.kybernow.app. Dans « Vos ordinateurs », choisissez « Ouvrir dans le navigateur », puis donnez votre clé.

Si quelqu'un se sert de l'ordinateur, la page donne son nom et demande avant de le couper. La page ne garde rien : vos choix valent jusqu'à la fermeture de l'onglet. La clé est redemandée après 30 minutes sans rien toucher. Sur un ordinateur partagé, déconnectez-vous aussi de votre compte en partant.

Une personne à qui vous avez donné accès peut avoir sa propre clé. La Station doit être à jour ; votre relais aussi, si vous avez le vôtre.

## Quel navigateur choisir

- **Chrome et Edge** reçoivent l'image directement, avec la latence la plus basse.
- **Safari, sur Mac comme sur iPhone, et Firefox** reçoivent l'image par Admin, avec un peu plus de latence.

Si le navigateur n'arrive pas à démarrer l'image en HEVC, la page repasse d'elle-même en H.264 et vous le signale par « Image en H.264 : ce navigateur n'a pas pu démarrer le HEVC. »

## La définition dans le navigateur

Par défaut, l'ordinateur crée un écran à la taille du vôtre, en 4K au plus. Dans les réglages, « Définition » propose aussi 75 % ou 50 % de votre écran, ou une taille sur mesure : le texte paraît plus grand, et l'image demande moins de débit. Ouvert par l'adresse d'Admin, le navigateur retient ce choix ; depuis votre compte, il vaut jusqu'à la fermeture de l'onglet.

## PyroWave dans le navigateur

Un navigateur récent, comme Chrome ou Safari, peut aussi recevoir l'image en PyroWave, si l'ordinateur le propose. Choisissez-le vous-même dans « Format vidéo » : « Auto » ne le prend jamais ici, car la page ne sait pas si l'appareil est relié par câble. Si le navigateur ou l'ordinateur ne le permet pas, le choix est inactif et dit pourquoi. Voir [Profils, format vidéo, débit et HDR](/guide/profils-et-qualite/).

## Le navigateur et les apps

Le navigateur dépanne bien, pour le bureau surtout. Pour jouer, préférez une app KyberNow Link : le navigateur n'a que le son stéréo, et il ne redemande pas l'image quand une partie se perd en route. Il n'a pas non plus le HDR, le micro, la caméra, les consoles PlayStation ni plusieurs écrans à la fois.

> Bon à savoir : hors de chez vous, le navigateur passe par le relais de KyberNow, comme les apps. Pour jouer de loin, préférez une app KyberNow Link. Voir [Retrouver votre ordinateur hors de chez vous](/guide/hors-de-chez-vous/).

Un ami que vous invitez à [partager votre écran](/guide/partager/) peut aussi rejoindre la session depuis son navigateur, avec le lien du partage.

## Si ça ne marche pas

- **La page ne s'ouvre pas.** Vérifiez l'adresse et le port, et que l'appareil est sur le même réseau que l'ordinateur. L'adresse commence par `https://`.
- **Pas de son.** Le navigateur attend un geste : choisissez « Cliquer pour le son » (« Toucher pour le son » sur un écran tactile).
- **« Ce navigateur n'arrive pas à lire l'image ».** Essayez « Passer en H.264 », ou ouvrez la page dans Chrome ou Edge.
- **« Image sans le son : ce navigateur n'a pas pu démarrer l'audio. »** Le navigateur a refusé de lancer le son. Rechargez la page, ou essayez Chrome ou Edge.
- **La page dit que Kyber n'a pas pu démarrer l'image.** Réessayez dans un instant. Si le message revient, recopiez la ligne « Détails » pour la signaler.
- **L'image saccade en Wi-Fi.** Rapprochez-vous de la box, ou passez à une app KyberNow Link, qui répare l'image quand une partie se perd.
