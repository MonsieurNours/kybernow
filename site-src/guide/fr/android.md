---
slug: android
titre: Utiliser votre ordinateur depuis Android
title: KyberNow Link sur Android et Android TV · KyberNow
description: Installez KyberNow sur un téléphone, une tablette ou un téléviseur Android, puis ajoutez votre ordinateur par le réseau, un code ou un QR code.
rubrique: Connecter un appareil
univers: commun
relu: 2027-01-02
duree: 5 min
connexes: [connecter-un-appareil, clavier-et-raccourcis, profils-et-qualite, hors-de-chez-vous]
---

La même app sert au téléphone, à la tablette et au téléviseur (Android TV, Google TV, NVIDIA Shield), à partir d'Android 10. Au téléviseur, elle va jusqu'à la 4K à 60 Hz, avec le son 7.1 vers un ampli HDMI, les manettes Bluetooth et la télécommande.

## Avant de commencer

- Un appareil sous Android 10 ou plus récent.
- La Station installée sur l'ordinateur à retrouver.

## Installer l'app

1. Sur le téléphone, la tablette ou le téléviseur, ouvrez {{googlePlay}} et installez KyberNow Link.
2. Ouvrez l'app. Google Play la garde à jour.

## Sans Google Play

Prenez le fichier de l'app, {{linkAndroid}}. Sur un téléphone ou une tablette :

1. Ouvrez ce lien, puis le fichier téléchargé.
2. Android vous demande d'autoriser votre navigateur à installer des applications : autorisez-le, revenez en arrière, puis touchez « Installer ».
3. Ouvrez KyberNow. L'app vous dira quand une nouvelle version sort.

## Sur un téléviseur sans Google Play

Passez par un ordinateur du même réseau, avec adb, l'outil d'Android pour les développeurs. Comptez cinq minutes la première fois.

1. Sur le téléviseur, activez les options pour les développeurs : Paramètres › Préférences de l'appareil › À propos (sur Google TV : Paramètres › Système › À propos), puis appuyez sept fois sur Build.
2. Dans les Options pour les développeurs, activez Débogage réseau (ou Débogage ADB), et notez l'adresse du téléviseur.
3. Sur l'ordinateur, téléchargez KyberNow-Link-Android.apk et installez adb : sur un Mac avec Homebrew, `brew install android-platform-tools` ; ailleurs, les SDK Platform-Tools de Google.
4. Reliez l'ordinateur au téléviseur, puis installez l'app, depuis le dossier du fichier téléchargé :

   ```sh
   adb connect 192.168.1.30
   adb install KyberNow-Link-Android.apk
   ```

   Remplacez l'adresse par celle du téléviseur. Au premier `adb connect`, le téléviseur demande d'autoriser le débogage : cochez « Toujours autoriser » et validez. Vous pourrez ensuite désactiver le débogage.
5. Ouvrez KyberNow depuis l'accueil du téléviseur.

## Ajouter votre ordinateur

Au premier lancement, trois écrans d'accueil vous proposent un compte KyberNow, facultatif. Au téléviseur, la connexion au compte se fait par un code que vous approuvez depuis votre téléphone. Voir [Votre compte KyberNow](/guide/compte-kybernow/).

Choisissez ensuite « Ajouter un ordinateur » :

- **Sur ce réseau** : votre ordinateur apparaît tout seul. Choisissez « Ajouter » : l'app affiche « Comparez ce code ». Acceptez l'appareil dans Admin (sur un PC, la demande apparaît aussi dans le panneau de l'icône près de l'horloge). Rien à taper.
- **Scanner un QR code**, sur un téléphone ou une tablette : dans Admin, Accès › « Ajouter un appareil » › « Ajouter ici » › « Utiliser un QR code ou un lien ». L'empreinte de l'ordinateur est vérifiée toute seule.
- **Entrer une adresse** : l'adresse IP ou le nom de l'ordinateur, et le port d'Admin. C'est le choix à faire par un VPN. Comparez ensuite les quatre groupes de l'empreinte avec ceux qu'affiche Admin, puis « Ce sont les mêmes ».

« Je ne suis pas devant l'ordinateur » permet d'entrer le compte de la Station à la place du code.

Choisissez un profil (Jeu, Bureau, Max ou Auto), puis « Se connecter ».

<!-- capture : ajouter.tel.a2 | Le code à comparer avec celui d'Admin. -->

## Vos jeux et vos apps

Sous l'ordinateur choisi : celui que vous venez de quitter, vos favoris, puis les derniers ouverts. Un toucher, ou <kbd>OK</kbd> à la télé, ouvre la session et lance le titre. Si l'ordinateur est en veille, l'app le réveille d'abord. « Tout voir » donne la liste entière, avec une recherche. La Station doit être à jour.

## Pendant la session

- Au téléphone et à la tablette, une poignée au bord droit ouvre le menu de session, et sa seconde moitié le clavier ou la manette à l'écran, en disposition « Complète » ou « Simple ». Le clavier s'ouvre aussi tout seul quand vous touchez un champ de texte de l'ordinateur. Le stylet d'Android arrive sur l'ordinateur comme un vrai stylet.
- Au téléviseur, la manette et la télécommande pilotent l'app. La barre de session s'ouvre en bas de l'image, avec Retour ou L1 + R1 + Start + Select. Associez les manettes en Bluetooth dans les réglages du téléviseur.
- « Couper le son ici », dans « Son », fait taire l'appareil ; l'ordinateur continue. « Vibrations », dans « Commandes », les coupe pour cet ordinateur.
- « Vos autres ordinateurs », dans le panneau de l'ordinateur, en ouvre un autre ou le réveille. La session en cours se ferme d'abord.
- « Tous les réglages », dans « Image », ouvre les réglages de l'ordinateur par-dessus la session. « Reprendre » vous y ramène et applique vos changements ; ceux qui doivent attendre disent « À partir de la prochaine connexion ».
- Si le réseau ralentit, l'app propose « Alléger l'image » : elle passe en 1080p à 60 images par seconde, pour cette session.

<!-- capture : session.tele.ouvert | La barre de session, en bas de la télé. -->

Le détail est dans [Clavier, souris et raccourcis](/guide/clavier-et-raccourcis/).
- De petits sons accompagnent l'ouverture d'une session, une demande d'accès ou un échec. Ils se taisent pendant la session et quand votre micro est allumé. Pour les couper : Réglages de l'app, Général, « Sons de l'interface ».

## Réglages conseillés

- **Au téléviseur** : un câble Ethernet si le téléviseur ou la box le permet, sinon un Wi-Fi 5 GHz ou 6 GHz près de la box.
- **Son** : pour le 7.1, passez par un ampli branché en HDMI. En Bluetooth, le son arrive souvent en retard.

## Si ça ne marche pas

- **Android refuse d'installer le fichier.** Autorisez votre navigateur, ou votre gestionnaire de fichiers, à installer des applications dans les paramètres d'Android.
- **`adb connect` ne répond pas.** Vérifiez l'adresse du téléviseur et que le débogage réseau est bien activé.
- **L'ordinateur n'apparaît pas.** Il doit être allumé, sur le même réseau, avec KyberNow Station en marche. Par un VPN, passez par « Entrer une adresse ».
- **Le son arrive, mais pas l'image.** L'app essaie d'elle-même d'autres façons de lire l'image, et retient celle qui marche. Si rien ne va, elle dit quel format essayer : changez « Format vidéo » dans les réglages de l'ordinateur, Image.
- **Le son arrive en retard sur une Shield.** Sans home cinéma, mettez « Son » sur « Stéréo ».
- **KyberNow n'est pas parmi les applications d'une Shield.** Android la range avec vos jeux.
- **La caméra ne s'ouvre pas.** Autorisez la caméra pour KyberNow dans les réglages d'Android.
- **Le code a expiré.** Choisissez « Demander un nouveau code » et acceptez-le plus vite dans Admin.
- **L'app demande de mettre la Station à jour.** Mettez la Station à jour sur l'ordinateur, ou ajoutez-le avec son compte.
