---
slug: link-windows
titre: Utiliser votre ordinateur depuis un PC Windows
title: KyberNow Link sur Windows · KyberNow
description: Installez KyberNow Link sur un PC Windows x64 ou ARM64, sans droits d'administrateur, puis ajoutez votre ordinateur par un code ou un lien.
rubrique: Connecter un appareil
univers: commun
relu: 2027-01-02
duree: 2 min
connexes: [connecter-un-appareil, clavier-et-raccourcis, plusieurs-ecrans-et-ordinateurs, compte-kybernow]
---

L'app Windows sert surtout sur un PC portable ou un ordinateur plus modeste, pour retrouver votre ordinateur principal. L'image est décodée par la carte graphique quand elle le peut, et nous avons mesuré environ 10 ms de latence sur un PC x64.

## Avant de commencer

- Windows 10 22H2 ou Windows 11, sur un PC x64 ou ARM64. Les PC ARM64, comme ceux à puce Snapdragon, demandent Windows 11.
- La Station installée sur l'ordinateur à retrouver.

## Installer l'app

1. Téléchargez [KyberNow-Link-Setup.exe](https://github.com/MonsieurNours/kybernow/releases/latest/download/KyberNow-Link-Setup.exe) et ouvrez-le. Le même fichier sert aux PC x64 et ARM64 : il installe de lui-même la bonne version.
2. Si Windows SmartScreen bloque l'ouverture, cliquez sur « Informations complémentaires », puis sur « Exécuter quand même ». L'installateur et l'app ne portent pas encore de signature Authenticode.
3. **Bienvenue** : l'installateur vérifie Windows, le processeur, la carte graphique, l'écran, le réseau local et le moteur d'affichage de Microsoft (WebView2), qu'il télécharge s'il manque. Sous « Options », cochez « Raccourci sur le Bureau » si vous le voulez, puis cliquez sur « Installer ». L'app s'installe pour votre compte Windows seulement, sans droits d'administrateur.
4. **Compte KyberNow**, facultatif : « Connecter un compte » ou « Créer un compte » ouvre la page du relais, avec la passkey par Windows Hello. L'app s'ouvrira connectée, avec les ordinateurs de votre compte. « Continuer sans compte » passe cet écran.
5. À la fin, cliquez sur « Ouvrir KyberNow Link ».

## Ajouter votre ordinateur

Sur l'accueil, choisissez « Ajouter un ordinateur ». Votre ordinateur apparaît « Sur ce réseau » : cliquez sur « Ajouter ». S'il n'est pas dans la liste :

- **Coller un lien** : dans Admin, Accès › « Ajouter un appareil » › « Ajouter ici » › « Utiliser un QR code ou un lien » donne un lien `kybernow://`. Cliquez dessus depuis ce PC, ou collez-le dans l'app : l'ordinateur et son empreinte sont déjà vérifiés.
- **Entrer une adresse** : l'adresse IP ou le nom de l'ordinateur, et le port d'Admin. C'est le choix à faire par un VPN, comme Tailscale. Comparez ensuite les quatre groupes de l'empreinte avec ceux qu'affiche Admin, puis cliquez sur « Ce sont les mêmes ».

## Donner accès à ce PC

- **Avec un code** : l'app affiche « Comparez ce code ». Acceptez l'appareil dans Admin (sur un PC, la demande apparaît aussi dans le panneau de l'icône près de l'horloge). Rien à taper : ce PC reçoit son propre accès, que vous pourrez retirer depuis Admin.
- **Avec un compte** : « Je ne suis pas devant l'ordinateur », puis l'identifiant et le mot de passe choisis à l'installation de la Station, ou un compte d'appareil. Windows les range dans son gestionnaire d'identifiants.

Choisissez ensuite un profil (Jeu, Bureau, Max ou Auto), puis « Se connecter » : la session s'ouvre.

## À l'accueil

- **Vos jeux et vos apps** : sous l'ordinateur choisi, celui que vous venez de quitter, vos favoris, puis les derniers ouverts. Un clic ouvre la session et lance le titre. Si l'ordinateur est en veille, l'app le réveille, et le titre s'ouvre quand il répond. « Tout voir » donne la liste entière, avec une recherche. La Station doit être à jour.
- **La recherche** : Ctrl+K trouve un ordinateur, même celui d'un ami, un jeu ou un réglage.
- **Les réglages de l'ordinateur** sont rangés par lieu : d'un côté ce PC, de l'autre l'ordinateur, que seul un appareil de confiance peut régler. L'app suit le thème de Windows, ou celui que vous choisissez.

## Pendant la session

- Amenez la souris en haut de l'écran pour afficher la barre de session. Chacun de ses groupes (« Image », « Son », « Commandes », « Partager ») ouvre un panneau. Dans « Commandes », « Menu de session » remplace au choix la barre par un bouton flottant.
- Les raccourcis de l'app sont Ctrl+Alt+Maj suivi d'une lettre : D pour se déconnecter, F pour passer du plein écran à la fenêtre, M pour passer de la souris du bureau à la souris des jeux, B pour ouvrir ou fermer la barre.
- Dans « Commandes », « Touches » envoie « Ctrl + Alt + Suppr », « ⊞ seule », « Alt + Tab » et « Impr. écran ».
- À la manette, tenez L1 + R1 + Start + Select : la croix va d'une commande à l'autre, A choisit, B remonte d'un niveau. Le jeu ne reçoit rien tant que la barre est ouverte.
- De petits sons accompagnent l'ouverture d'une session, une demande d'accès ou un échec. Ils se taisent quand votre micro est allumé. Pour les couper : Réglages de l'app, Général, « Sons de l'interface ».
- Si l'ordinateur ferme les sessions inactives, « Vous êtes toujours là ? » s'affiche deux minutes avant la fin. N'importe quel geste suffit pour rester.

<!-- capture : session.bureau.pan.commandes | Le panneau « Commandes », avec les touches à envoyer. -->

Le détail est dans [Clavier, souris et raccourcis](/guide/clavier-et-raccourcis/).

## Près de l'horloge et dans la barre des tâches

Fermer la fenêtre de l'accueil ne quitte pas l'app : elle reste dans la zone de notification, près de l'horloge, parfois sous la flèche ^. Un clic sur son icône montre vos ordinateurs avec leur état. Un clic droit sur l'icône de KyberNow Link, dans la barre des tâches, affiche aussi vos ordinateurs : un clic lance la session.

## Si ça ne marche pas

- **« Windows trop ancien ».** Faites les mises à jour de Windows jusqu'à Windows 10 22H2 au moins.
- **« Pilote de base de Windows ».** Le processeur décodera l'image, plus lentement. Installez le pilote de la carte graphique.
- **La demande a été refusée ou a expiré.** Cliquez sur « Demander un nouveau code », puis acceptez-le dans Admin.
- **Le lien `kybernow://` n'ouvre pas l'app.** Ouvrez KyberNow Link une fois pour terminer son installation, ou collez le lien dans l'app.
- **L'empreinte est différente.** N'allez pas plus loin. Vérifiez l'adresse, ou ajoutez l'ordinateur depuis le réseau ou par le lien.
