---
slug: hors-de-chez-vous
titre: Retrouver votre ordinateur hors de chez vous
title: Retrouver votre ordinateur hors de chez vous · KyberNow
description: À l'hôtel, au bureau ou en vacances, vos appareils retrouvent votre ordinateur par le relais de KyberNow, sans rien régler sur votre box.
rubrique: Hors de chez vous
univers: commun
relu: 2026-12-28
duree: 5 min
connexes: [compte-kybernow, installer-votre-relais, profils-et-qualite]
---

À l’hôtel, au bureau ou en vacances, vos appareils retrouvent l’ordinateur par le relais de KyberNow. Il n’y a rien à régler sur votre box.

## Avant de commencer

- L’ordinateur reste allumé et relié à internet, avec KyberNow Station.
- Pour jouer, votre box doit envoyer assez vite. Comptez 20 Mbit/s en montée pour une bonne image en 1080p.

## Allumer l’accès

1. Ajoutez d’abord l’appareil chez vous, sur le réseau de la maison.
2. Dans Admin, ouvrez Réseau, puis allumez **« Accès hors de chez vous »**.
3. Attendez **« Relais joint »**. L’ordinateur a trouvé le relais.
4. Ailleurs, ouvrez KyberNow Link comme d’habitude.

<!-- figure : admin-reseau | Admin, Réseau. L’accès est coupé au départ. -->

## Avec un compte

C’est le plus simple si vous avez plusieurs appareils. Rattachez l’ordinateur à votre compte KyberNow : il apparaît sur chaque appareil connecté au même compte, et l’accès hors de chez vous s’allume tout seul.

## Ajouter un appareil de loin

Préparez une invitation dans Admin, avant de partir. Elle donne un code et un mot de passe à entrer dans KyberNow Link, et s’arrête à la date que vous choisissez.

## Ce qui change en route

Le relais ajoute un détour, de 5 à 20 ms en France selon la distance. Le profil Max est prévu pour la maison : prenez Auto, Jeu ou Bureau.

<!-- photo : photo-train | Une bonne connexion mobile suffit pour jouer dans le train. | Dans un train, une femme joue sur son téléphone fixé à une manette. -->

Sur un forfait mobile, une heure à 20 Mbit/s consomme environ 9 Go.

<!-- si connexionDirecte -->
## La connexion directe

Hors de chez vous, l'image peut aller de l'ordinateur à votre appareil sans passer par le relais. Elle met alors moins de temps à arriver. Vous n'avez aucun port à ouvrir sur votre box.

Elle est éteinte au départ. Depuis un appareil de confiance, allumez « Connexion directe hors de chez vous » dans les réglages de l'ordinateur, « Connexion ». En échange, cet appareil et l'ordinateur voient l'adresse IP l'un de l'autre.

La session s'ouvre toujours par le relais, puis prend le chemin direct s'il est plus rapide. Si le réseau ne le permet pas, elle reste sur le relais, sans rien vous demander. Vos invités, les amis à qui vous prêtez l'ordinateur, le navigateur et PyroWave passent toujours par le relais.
<!-- fin -->

## Ce que voit le relais

L’image, le son et vos frappes le traversent chiffrés, et il ne peut pas les lire. Il voit les adresses IP, l’heure et la quantité de données.

> Bon à savoir : N’ouvrez pas les ports de KyberNow sur votre box. Le relais n’en a pas besoin, et votre ordinateur reste invisible sur internet.

## Si ça ne marche pas

- **« L’accès est coupé dans Admin ».** Allumez **« Accès hors de chez vous »** dans Admin, Réseau.
- **« L’ordinateur est éteint ou en veille ».** Allumez-le, ou réglez Windows pour qu’il ne se mette pas en veille quand vous partez.
- **L’image saccade.** Passez au profil Jeu, ou baissez le débit. À la maison, un câble entre l’ordinateur et la box aide aussi.
