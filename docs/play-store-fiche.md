# Fiche Google Play de KyberNow Link

[English](play-store-fiche.en.md) · Français

Textes à copier dans la Play Console pour KyberNow Link sur Android : téléphones, tablettes et Android TV / Google TV dans la même fiche. App du compte d'organisation « LES LIGNES CLAIRES », paquet `fr.leslignesclaires.kybernow`, langue par défaut fr-FR, gratuite, de type Appli. Le nombre entre crochets est la longueur du texte en caractères, comme la Play Console les compte.

Mêmes règles que la fiche App Store ([app-store-fiche.md](app-store-fiche.md), [app-store.md](app-store.md)) :

- Le message de fond est « votre ordinateur sur tous vos appareils ». On ne dresse jamais la liste des plateformes de KyberNow.
- PlayStation n'apparaît qu'en texte, avec la mention de marque de Sony et sans logo.
- Le prêt de l'ordinateur et KyberNow Share sont dans l'app, mais jamais cités dans la fiche ni dans les notes.
- Le ton suit [ton-du-site.md](ton-du-site.md).

Le règlement de Play ajoute ses propres règles :

- Texte brut, sans HTML ni emoji.
- Aucun « meilleur », « n° 1 », « gratuit » dans le nom, ni classement.
- Aucun titre en majuscules : les intertitres restent en casse normale.

## À régler avant d'envoyer un build (règlement de Play)

1. **Bloquant : l'app se met à jour elle-même.** Le manifeste demande `REQUEST_INSTALL_PACKAGES` et `UPDATE_PACKAGES_WITHOUT_USER_ACTION`, et `update/Updates.kt` télécharge puis installe `KyberNow-Link-Android.apk` depuis les versions publiées.
   - Le règlement « Usage abusif des appareils et des réseaux » interdit à une app distribuée par Play de se modifier ou de se mettre à jour autrement que par Play.
   - `REQUEST_INSTALL_PACKAGES` est une autorisation soumise à déclaration. Se mettre à jour soi-même n'est pas un usage accepté.
   - Il faut une variante Play (saveur Gradle ou option de compilation) sans ces deux autorisations et sans l'écran « Mises à jour » des réglages de l'app. C'est la même idée que l'option `APPSTORE` prévue côté Apple.
2. **Sécurité des données : la clé de l'appareil.** Avec un compte, l'app envoie au relais une clé d'appareil et le nom de l'appareil (« appareils approuvés », [relais-prive-et-sso.md](relais-prive-et-sso.md), 3).
   - Sur Play, c'est un « identifiant de l'appareil ou autre identifiant ». Ce brouillon le déclare.
   - Côté Apple, les étiquettes ne le déclarent pas : à accorder des deux côtés.
3. **Suppression du compte.** La page existe sur le relais (`/compte/supprimer`, « Supprimer le compte », après connexion), et l'app y mène par Réglages de l'app › Comptes › « Gérer le compte ». C'est ce que demande Play. Le compte de démonstration peut être supprimé par un testeur : le recréer avant chaque envoi ([app-store.md](app-store.md), « App Review »).
4. **Consoles PlayStation.** Le protocole de Sony est recréé et le compte Sony est lu une fois dans une page web.
   - D'autres apps de lecture à distance de PlayStation sont sur Play.
   - Une plainte de Sony pour propriété intellectuelle (règlement « Propriété intellectuelle ») ferait retirer l'app ou la fonction.
   - Garder la mention de marque, aucun logo, aucune capture de console ou de jeu PlayStation.
5. **AGPL.** Le contrat de distribution de Play n'ajoute pas les restrictions d'usage qui posent problème sur l'App Store : publier sous AGPL y est courant. Il faut seulement que le code source reste offert (lien GitHub dans la fiche et dans l'app, section 13 de l'AGPL). Le risque est faible, y compris pour le code écrit d'après chiaki-ng.
6. **Android TV.**
   - Il faut cocher le format « Android TV » dans Paramètres avancés › Formats, et ajouter des captures TV (1920 × 1080). La bannière 1280 × 720 est déjà dans l'app (`tv_banner`).
   - Google examine la version TV à part. Le manifeste remplit les conditions de base : `LEANBACK_LAUNCHER`, bannière, écran tactile et caméra non exigés, interface au focus.
   - Un refus TV ne bloque pas les téléphones.
7. **Pas d'essai fermé obligatoire.** Les 20 testeurs pendant 14 jours ne concernent que les comptes personnels créés après novembre 2023 ; le compte d'organisation en est dispensé.
8. **Version cible.** `targetSdk = 36` : au-dessus du minimum que Play exige aujourd'hui.

## Fiche principale

### Nom de l'appli (30 au plus)

KyberNow Link [13]

### Description courte (80 au plus)

1. **Votre ordinateur sur votre téléphone, votre tablette et votre télé.** [67] (recommandée)
2. Retrouvez votre PC ou votre Mac partout, pour jouer et pour travailler. [71]

### Description complète (4000 au plus)

```text
KyberNow Link affiche votre ordinateur sur votre téléphone, votre tablette et votre télé. Vous jouez à vos jeux PC dans le salon, vous reprenez votre bureau depuis le canapé ou en déplacement. Tout tourne sur votre ordinateur : l'app vous en montre l'écran et lui envoie vos gestes, vos frappes et votre manette.

Pour commencer
Installez KyberNow Station, gratuite, sur votre PC Windows 10 ou 11, ou sur votre Mac à puce Apple (macOS 15 ou plus récent). Elle se télécharge sur www.kybernow.app. Ouvrez ensuite KyberNow Link : l'app trouve votre ordinateur sur le réseau. Vous l'ajoutez avec un code à six chiffres que vous acceptez sur l'ordinateur, ou en lisant un QR code. Si l'ordinateur est en veille, l'app peut le réveiller depuis votre réseau.

Une image à la taille de votre écran
L'ordinateur crée un écran à la définition et à la fréquence de votre appareil : jusqu'à 120 Hz sur un téléphone ou une tablette qui les affiche, jusqu'à la 4K sur la télé. Sur un écran HDR, vos jeux et votre bureau arrivent en HDR. Le son suit votre appareil, jusqu'au 5.1 et au 7.1 sur un ampli. Si le Wi-Fi décroche, l'app se reconnecte toute seule.

Vos jeux et vos apps dès l'accueil
Sous chaque ordinateur, retrouvez le jeu que vous venez de quitter, vos favoris et les derniers ouverts. Un toucher ouvre la session et le lance. Si l'ordinateur est en veille, l'app le réveille d'abord.

Sur le téléphone et la tablette
Le doigt sert de pavé tactile, ou de pointeur si vous préférez toucher l'écran directement. Touchez un champ de texte de l'ordinateur et le clavier s'ouvre tout seul. Une manette à l'écran se pose sur l'image quand vous n'avez pas la vôtre. Avec un clavier et une souris, la tablette se pilote comme un ordinateur, et un stylet arrive sur l'ordinateur avec la pression. Le texte copié passe d'un appareil à l'autre. Vous pouvez aussi envoyer le micro et la caméra de votre appareil à l'ordinateur, pour un appel en visio.

Sur la télé
L'app se parcourt entièrement à la télécommande ou à la manette. Branchez jusqu'à quatre manettes : chacune est un joueur sur l'ordinateur. La manette peut aussi servir de souris, avec un pointeur bien visible depuis le canapé.

La manette
Les manettes Xbox, DualSense et bien d'autres sont reconnues, y compris celles qui s'attachent au téléphone. Sur un PC Windows, elles arrivent comme une manette Xbox, que vos jeux connaissent déjà. L'app de votre choix peut s'ouvrir sur l'ordinateur au début de la session, puis se fermer à la fin.

Jouer ou travailler
Chaque ordinateur a ses profils : Jeu pour réagir au plus vite, Bureau pour un texte bien lisible, Max pour la meilleure image, et Auto, qui teste votre réseau et propose les bons réglages. Vous pouvez aussi tout régler vous-même : définition, fréquence, débit, son.

Hors de chez vous
Allumez l'accès hors de chez vous dans les réglages de la Station : vous retrouvez votre ordinateur depuis l'hôtel ou le train, sans ouvrir de ports sur votre box. Avec un compte KyberNow, facultatif, vos ordinateurs vous attendent sur chacun de vos appareils.

Votre PS5 et votre PS4
KyberNow Link affiche aussi votre console PlayStation sur votre réseau : jouez à votre PS5 et votre PS4 sur votre téléphone, votre tablette ou votre télé, à la manette.

Gratuit et sûr
KyberNow est gratuit et libre, sans compte obligatoire, sans abonnement et sans publicité. L'image, le son et vos frappes sont chiffrés. Chez vous, rien ne passe par un serveur. Hors de chez vous, le relais de KyberNow fait passer la connexion sans pouvoir lire l'image ni vos frappes. Le code source est sur GitHub : github.com/MonsieurNours/kybernow.

PlayStation, PS5 et PS4 sont des marques de Sony Interactive Entertainment Inc. KyberNow n'est ni affilié à Sony, ni approuvé par Sony.
```

[3756]

Ce qui change par rapport à la fiche Apple, d'après [apps/android/README.md](../apps/android/README.md) :

- Ajouts : stylet (pression seulement), presse-papiers, micro et caméra, manettes qui s'attachent au téléphone, navigation entière au focus sur la télé, compte facultatif.
- Retraits : l'audio spatial, l'ajout par iCloud, et la reprise depuis l'accueil de la télé (Google TV ne montre pas cette rangée).

## Catégorie, tags et coordonnées

- **Type** : Appli. **Catégorie** : **Outils**, comme « Utilitaires » côté Apple ; seconde option : Productivité. L'app n'est pas un jeu.
- **Tags** (jusqu'à cinq, à choisir dans la liste de la Play Console, qui change) : Bureau à distance, Accès à distance, Diffusion de jeux, Contrôle à distance, Outils pour PC. Ne garder que ceux que la liste propose.
- **Adresse e-mail** (publique, obligatoire) : `hello@kybernow.app`, l'adresse déjà publiée sur le site.
- **Site web** : `https://www.kybernow.app/`
- **Téléphone** : aucun (facultatif).
- **Règles de confidentialité** : `https://www.kybernow.app/mentions-legales/#confidentialite` (la même que pour Apple ; EN : `https://www.kybernow.app/en/legal/#confidentialite`). La Console ne prend qu'une URL pour l'app : donner la française, celle de la langue par défaut.

## Questionnaires de la Play Console (brouillon)

### Accès à l'appli

« Tout ou partie des fonctionnalités sont soumises à des restrictions. » Ajouter des instructions :

- **Nom** : Compte de démonstration KyberNow
- **Nom d'utilisateur** : `app-review@kybernow.app`
- **Mot de passe** : (laissé vide ici, l'auteur le tape)
- **Autres informations** (en anglais, 500 caractères au plus) :

```text
Our demo PC "PC-DE-MATTHIEU" stays on during review. Phone or tablet: tap "Connect an account", sign in with the account above in the page that opens (no two-factor code), then select PC-DE-MATTHIEU and tap "Connect" to get its full desktop. Android TV: "Connect an account" shows a code; open share.kybernow.app/tv on any device, sign in with the same account and enter the code. KyberNow Station is our free host app (www.kybernow.app).
```

[438]

### Annonces

Non, l'appli ne contient pas d'annonces.

### Classification du contenu (IARC)

- **Catégorie** : « Toutes les autres applications » (ni jeu, ni réseau social, ni lecture de médias en continu).
- **Violence, sexualité, langage, substances, jeux d'argent** : non. L'app ne contient pas ce contenu. Elle montre l'écran de l'ordinateur de l'utilisateur.
- **Les utilisateurs peuvent-ils interagir ou échanger du contenu ?** Oui : un ordinateur peut être montré à d'autres personnes, avec leur voix si l'hôte le permet. Le questionnaire doit dire vrai, même si la fiche n'en parle pas.
- **Partage de la position** : non.
- **Achats numériques** : non.
- **Accès Internet sans restriction (navigateur)** : oui, par cohérence avec la réponse Apple (16+). L'écran de l'ordinateur peut montrer un navigateur sans filtre.
- **Résultat attendu** : PEGI 12 ou 16 selon les réponses, avec les mentions « Interactions entre utilisateurs » et « Accès Internet illimité ».

### Public cible et contenu

- **Tranches d'âge** : 16-17 ans et 18 ans et plus, comme la classification 16+ d'Apple. Aucune tranche de moins de 13 ans : le règlement Familles ne s'applique pas.
- **La fiche pourrait-elle attirer des enfants sans le vouloir ?** Non.

### Sécurité des données

**Collecte ou partage des données ?** Oui, collecte, sans partage avec des tiers. Les données viennent des comptes KyberNow, gardés sur le relais `share.kybernow.app`. Le compte est facultatif.

| Type de données (Play) | Collectées | Partagées | Facultatives | Finalités |
|---|---|---|---|---|
| Informations personnelles › Nom (nom du compte) | Oui | Non | Oui (compte facultatif) | Fonctionnalité de l'appli, Gestion du compte |
| Informations personnelles › Adresse e-mail | Oui | Non | Oui | Fonctionnalité de l'appli, Gestion du compte |
| Informations personnelles › ID utilisateur (identifiant du compte) | Oui | Non | Oui | Fonctionnalité de l'appli, Gestion du compte |
| Activité dans l'appli › Autres actions (réglages synchronisés des ordinateurs : profil, format, débit, HDR) | Oui | Non | Oui | Fonctionnalité de l'appli |
| Appareil ou autres ID (clé et nom de l'appareil pour les appareils approuvés) | Oui | Non | Oui | Fonctionnalité de l'appli, Sécurité et prévention des fraudes |

- **Rien d'autre n'est collecté.**
  - L'image, le son, le micro, la caméra, les frappes et le presse-papiers vont à l'ordinateur de l'utilisateur, chiffrés de bout en bout : le relais ne peut pas les lire. Play ne les compte pas comme collectés.
  - Les ordinateurs, les mots de passe et le compte PlayStation (identifiant et pseudo) restent sur l'appareil, chiffrés par le Keystore.
  - Les adresses IP des journaux du relais, gardées quelques jours pour la sécurité, ne servent pas à situer l'utilisateur : rien à déclarer en position.
  - Pas de rapports de plantage envoyés, pas de statistiques d'usage, pas de publicité.
- **Données chiffrées en transit** : oui.
- **Suppression des données** : oui. URL de demande : `https://share.kybernow.app/compte/supprimer` (connexion demandée, puis « Supprimer le compte » ; EN : `https://share.kybernow.app/compte/supprimer?lang=en`). Dans l'app : Réglages de l'app › Comptes › « Gérer le compte ». Le texte de l'aide le dit déjà : « Créer un compte, changer son mot de passe ou le supprimer : sur la page du compte. »
- **Examen de sécurité indépendant** : non.

Sans être connecté, `/compte/supprimer` mène à la page de connexion du relais (`to_sign_in`) ; à vérifier : le retour sur la suppression après la connexion. Play exige que la page soit joignable sans installer l'app.

### Applis gouvernementales, financières, de santé, d'actualités, de VPN

- Appli gouvernementale : non.
- Fonctionnalités financières : aucune.
- Santé : aucune.
- Actualités : non.
- VPN (`VpnService`) : non utilisé.

### Autorisations

`CAMERA` et `RECORD_AUDIO` ne demandent pas de formulaire de déclaration à Play : ce ne sont pas des autorisations soumises à restriction. Elles figurent dans la Sécurité des données (exemptées, voir plus haut) et doivent être expliquées à l'utilisateur au moment de la demande, ce que fait l'app. Textes prêts si Play ou un relecteur les demande :

- **CAMERA** : « La caméra sert à lire le QR code qui ajoute un ordinateur, et, si vous l'allumez en session, à envoyer l'image de votre caméra à votre ordinateur, qui la voit comme une webcam. Rien n'est envoyé au développeur. »
- **RECORD_AUDIO** : « Le micro est envoyé à votre ordinateur seulement quand vous l'allumez en session, pour qu'il le voie comme un micro (appels, jeux). Il est demandé la première fois que vous l'allumez. Rien n'est envoyé au développeur. »

Les autres autorisations du manifeste sont ordinaires : réseau, Wi-Fi, vibration, verrou de réveil, multicast pour trouver les ordinateurs, `CAPTURE_KEYBOARD`, et `WRITE_EPG_DATA` pour la rangée de l'accueil d'Android TV. `REQUEST_INSTALL_PACKAGES` et `UPDATE_PACKAGES_WITHOUT_USER_ACTION` sont à retirer de la variante Play (voir le point 1 plus haut).

### Android TV

Play ne demande pas de texte à part pour la télé : la même fiche sert. Si un relecteur TV demande comment essayer, reprendre la partie « Android TV » des instructions d'accès ci-dessus. Phrase pour la vidéo ou la note TV, au besoin :

```text
On Android TV, KyberNow Link is fully navigated with the remote or a game controller. The Back button opens the session menu; up to four controllers each become a player on the computer.
```

## Nouveautés de la version (première version)

```text
Première version de KyberNow Link sur Google Play. Retrouvez votre ordinateur sur votre téléphone, votre tablette et votre télé, pour jouer comme pour travailler.
```

[162] (500 au plus)


## Nouveautés de la 0.90

500 caractères au plus par langue.

```text
Une nouvelle interface, en clair ou en sombre, du téléphone à la télé.
• La connexion montre ses étapes et dit quoi vérifier si besoin.
• Au toucher, une petite poignée à la place de la barre.
• Le clavier s'ouvre tout seul sur un champ de texte.
• Réglages rangés par lieu, avec une recherche.
• Vos jeux et vos apps dès l'accueil : un toucher les lance.
• Manettes Bluetooth plus réactives quand le jeu les fait vibrer.
• Shield TV : image et son bien plus proches de vos commandes.
```
