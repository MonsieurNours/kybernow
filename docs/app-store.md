# KyberNow Link sur l'App Store

[English](app-store.en.md) · Français

KyberNow Link pour iPhone, iPad et Apple TV part sur l'App Store, **avec** le prêt de l'ordinateur et les consoles PlayStation (décision du 23/11/2026). Ce document donne ce qui est fait dans le dépôt, les réponses à donner dans App Store Connect, les notes pour l'App Review et ce qui reste à faire. Règles de référence : [App Review Guidelines](https://developer.apple.com/app-store/review/guidelines/), version du 16/10/2026.

## Périmètre

| App | App Store | Pourquoi |
|---|---|---|
| iPhone et iPad (`apps/ios`) | Oui | |
| Apple TV (`apps/tvos`) | Oui | |
| Mac (`apps/macos`) | Non, reste en Developer ID | Le Mac App Store exige le bac à sable (2.4.5 i), refuse Sparkle (2.4.5 iv) et l'ouverture à l'ouverture de session cochée sans accord (2.4.5 iii) |

Les trois apps ont le même identifiant (`fr.leslignesclaires.kybernow`) : une seule fiche App Store, en **achat universel** (iPhone, iPad, Apple TV). Gratuite, sans achat intégré.

## Ce qui est fait dans le dépôt

### Manifestes de confidentialité

Un `PrivacyInfo.xcprivacy` par app et par KyberKit (le cadre embarqué, cœur Rust compris), ajouté aux projets Xcode ; XcodeGen les reprend seul (ils sont dans les dossiers sources). Pas de pistage, aucune donnée collectée par le développeur, et les API à raison déclarée :

| API | Raison | Où |
|---|---|---|
| `UserDefaults` | CA92.1 : réglages de l'app | Apps et KyberKit |
| Dates des fichiers | C617.1 : fichiers du conteneur de l'app (images des ordinateurs) | Apps (`Platform.swift`), KyberKit (cœur Rust) |
| Temps depuis le démarrage | 35F9.1 : mesure de durées (`mach_absolute_time`, `systemUptime` : images, manettes) | Apps et KyberKit |
| Claviers actifs | 54BD.1 : disposition du clavier envoyée à l'ordinateur (`KeymapIOS.swift`) | KyberKit iOS |

Top Shelf n'appelle aucune de ces API : pas de manifeste. Toute nouvelle API de la [liste d'Apple](https://developer.apple.com/documentation/bundleresources/describing-use-of-required-reason-api) doit entrer dans le manifeste du même ensemble.

### Chiffrement

Les apps iOS et tvOS chiffrent avec des algorithmes standard qui ne sont pas ceux du système d'Apple (TLS de rustls, QUIC de quinn, ring ; AES du transport des consoles PlayStation). `ITSAppUsesNonExemptEncryption` n'est pas dans leur Info.plist tant qu'Apple n'a pas donné le code de conformité : `true` sans `ITSEncryptionExportComplianceCode` est refusé à l'envoi (erreur 90592), et sans la clé App Store Connect pose ces questions à chaque build :

1. « Votre app utilise-t-elle le chiffrement ? » : **Oui**.
2. Type : **algorithmes standard, à la place ou en plus du chiffrement du système d'Apple** (pas d'algorithme propriétaire).
3. États-Unis : produit grand public (5D992), sans rapport annuel depuis la règle du BIS de mars 2021.
4. France : App Store Connect demande la **déclaration de fourniture d'un moyen de cryptologie** auprès de l'ANSSI quand l'app y est distribuée. À déposer avant la première soumission ; Apple donne ensuite un code de conformité, à mettre dans `ITSEncryptionExportComplianceCode` pour ne plus répondre à chaque version (et remettre alors `ITSAppUsesNonExemptEncryption: true`). Déclaration déposée le 30/11/2026, document chargé chez Apple le même jour, toujours en vérification le 07/12 ; builds 0.11.8 envoyés ce jour-là sans la clé.

## App Store Connect

### Étiquettes de confidentialité

- **Pistage** : non.
- **Données collectées par le développeur** (choix de l'auteur du 29/11/2026) : l'app se connecte aux comptes KyberNow, qui sont gardés sur le relais (`share.kybernow.app`). On déclare donc le **nom**, l'**adresse e-mail**, l'**identifiant de l'utilisateur** et d'**autres données** (les réglages synchronisés des ordinateurs). Tous servent au fonctionnement de l'app, sont liés à l'identité et ne servent pas au pistage. Les adresses IP des journaux du relais (quelques jours, pour la sécurité) n'ont pas de catégorie chez Apple tant qu'elles ne servent pas à situer l'utilisateur. Les étiquettes sont enregistrées dans App Store Connect ; c'est à l'auteur de cliquer sur « Publier », car Apple lui demande d'en garantir l'exactitude.
- Le reste reste sur l'appareil ou dans l'iCloud de l'utilisateur, hors de portée du développeur (ordinateurs, mots de passe dans le Trousseau, identifiant et pseudo PSN) : rien à déclarer.
- **URL de la politique de confidentialité** : la section Confidentialité des mentions légales (`https://www.kybernow.app/mentions-legales/`, `/en/legal/`). Elle décrit les comptes KyberNow et les comptes PlayStation depuis le 30/11/2026 ; elle doit rester d'accord avec les étiquettes ci-dessus.

### Classification par âge

L'app montre l'écran de l'ordinateur sans filtre (navigateur, jeux, tout contenu) : répondre « oui » à l'accès web sans restriction, ce qui donne **16+** (17+ avant iOS 26).

### Fiche

- Nommer les plateformes d'Apple et Windows ; ne pas citer Android, Google ni les autres plateformes de KyberNow (2.3.10).
- PlayStation : seulement en texte, comme compatibilité (« jouez à votre PS5 et votre PS4 »), avec la mention « PlayStation, PS5 et PS4 sont des marques de Sony Interactive Entertainment Inc. » ; aucun logo, aucune image de Sony, ni dans l'icône ni dans les captures.
- Captures sur de vrais ordinateurs, sans contenu de jeux protégés en vedette.
- Catégorie : Utilitaires, seconde catégorie : Productivité (l'app n'est pas un jeu). Pas de Mode Jeu sur iPhone et iPad (`GCSupportsGameMode`, `LSSupportsGameMode`) tant que l'app est classée ainsi : il s'allumerait dès l'ouverture, et une app qui n'est pas un jeu et l'active risque un refus. L'app Mac, hors App Store, l'a (voir [apps/macos/README.md](../apps/macos/README.md), « Mode Jeu de macOS »).

## App Review

Le testeur n'a pas de Station : sans moyen de se connecter, la soumission est refusée (2.1). Il faut :

- **La Station de démonstration** : `PC-DE-MATTHIEU` (choix du 29/11/2026), allumée pendant toute la review, sans veille, avec « Accès hors de chez vous » actif et les comptes acceptés, joignable par le relais public. Le testeur a le **bureau entier** : pendant la review, ouvrir sur ce PC une session Windows à part (« Démo »), sans comptes personnels connectés (mail, navigateur, gestionnaire de mots de passe, Steam), avec un fond neutre et quelques apps ordinaires ; la session personnelle reste fermée.
- **Un compte de démonstration**, sans double authentification (voir [comptes.md](comptes.md), « Compte de démonstration ») : parcours principal. Sur la machine du relais :

  ```sh
  docker compose exec relay kybernow-relay accounts demo app-review@kybernow.app --station PC-DE-MATTHIEU --name "App Review"
  # le mot de passe se tape ensuite (visible) ; ou --password-file /config/mot-de-passe-demo
  ```

  Le compte a le seul droit Session sur la Station, sans échéance. Il ne peut ni activer la double authentification, ni ajouter de passkey, ni recevoir de lien « mot de passe oublié » : un testeur ne ferme pas la porte au suivant. Il peut être supprimé (Apple essaie la suppression) : relancer la même commande le recrée, avant chaque soumission et après chaque refus.
- **Une invitation** ([invitations.md](invitations.md)) en secours, surtout pour l'Apple TV : Admin › Appareils Link › « Inviter un appareil… », nom « App Review », 30 jours.
- **Une vidéo** sur un vrai iPhone et une vraie Apple TV : connexion du compte, session, console PlayStation (une console ne peut pas être prêtée au testeur).

### Notes pour l'App Review (en anglais)

Dans App Store Connect, « Connexion requise » cochée, nom d'utilisateur `app-review@kybernow.app` et le mot de passe de la commande ci-dessus.

> KyberNow Link is a remote desktop client for the user's own computer, running our free host software KyberNow Station (https://www.kybernow.app). It is a generic mirror of the host's screen (guideline 4.2.7): every app runs on the user's computer, nothing is executed or sold in the client. There is no in-app purchase.
>
> To test on iPhone or iPad: on the welcome screen (or Settings › Accounts › "Add an account"), tap "Connect an account" and sign in with the demo account above, in the system sign-in window. No two-factor code is asked. Our demo PC "PC-DE-MATTHIEU" then appears on the home screen; tap it, then "Connect": you get the PC's full desktop, with touch, keyboard, mouse and game controllers. The demo PC is reachable over the internet through our relay and stays on during review.
>
> On Apple TV: "Connect an account" shows a code; open share.kybernow.app/tv on any device, sign in with the same demo account and enter the code. If you prefer, "Join with a code" with **{code}** and the password **{password}** adds the same PC without an account.
>
> Account deletion: Settings › Accounts › "Manage account" opens the account page, where "Delete account" deletes it. Accounts are created on the same page ("Create an account").
>
> PlayStation consoles: the app can also display the user's own PS5 or PS4 on their home network. Signing in with Sony happens once, on Sony's own page, only to read the user's PSN account ID, which the console requires for pairing; it is stored on the device. A console cannot be provided for review: see the attached video, {link}.

## Risques assumés

- **Prêt (4.2.7)** : pendant un prêt, l'ami voit un lanceur limité aux apps choisies par l'hôte ; un testeur peut y voir le « miroir d'un logiciel » soumis à 4.2.7 a, qui exige un ordinateur appartenant à l'utilisateur, sur son réseau local. Notre réponse : c'est la session Windows de l'hôte, restreinte par lui ; l'accès naît et se gère sur l'hôte (4.2.7 c) ; rien ne s'achète ni ne se parcourt comme un magasin (4.2.7 d).
- **PlayStation (5.2.1, 5.2.2)** : protocole de Sony recréé, connexion au compte Sony dans une vue web, nom des marques. D'autres apps de lecture à distance de PlayStation sont sur l'App Store, mais Apple peut demander une autorisation de Sony, et une plainte de Sony ferait retirer l'app.
- **Licences** : publier l'app sous AGPL est permis aux titulaires des droits. Le code des consoles est écrit d'après chiaki-ng (AGPL-3.0) : s'il en reprend l'expression et pas seulement le protocole, ses auteurs sont aussi titulaires, et la GPL est jugée incompatible avec les conditions de l'App Store (retrait de VLC en 2011). Même question pour toute contribution extérieure.
- **Prêt et KyberNow Share passés sous silence** (décision de l'auteur du 29/11/2026) : ni les notes, ni la fiche, ni la vidéo ne les présentent ; le compte de démonstration n'a pas le droit Prêt. La règle 2.3.1 interdit les fonctions cachées ou non documentées, et un manquement peut aller jusqu'au retrait du compte développeur, pas seulement au refus d'une version. Les fonctions restent visibles dans l'app (rien n'est masqué ni allumé à distance), ce qui limite le risque ; si un testeur les découvre, répondre avec le paragraphe sur le prêt de la version précédente des notes (historique de ce fichier) et l'argument de 4.2.7 c.
- **Plan de repli** : si Apple refuse l'une de ces fonctions, la masquer dans les versions App Store par une option de compilation (`APPSTORE`), sans toucher aux versions installées depuis un Mac.

## Reste à faire avant la soumission

- [ ] Fiche App Store (achat universel iPhone, iPad, Apple TV) : textes FR et EN dans [app-store-fiche.md](app-store-fiche.md), captures dans `brand/app-store/`.
- [ ] Station de démonstration `PC-DE-MATTHIEU` (session Windows « Démo », allumée, sans veille, « Accès hors de chez vous » actif), relais déployé avec la migration 11, `accounts demo` lancé, invitation de 30 jours en secours, vidéo.
- [x] Mentions légales : ajouter à la section Confidentialité les comptes KyberNow (nom, e-mail, réglages synchronisés, gardés sur le relais) et les comptes PlayStation.
- [ ] Publier les étiquettes de confidentialité dans App Store Connect (l'auteur).
- [ ] Déclaration à l'ANSSI, puis `ITSEncryptionExportComplianceCode`.
- [ ] Licence de Kyber (`third_party/kyber-desktop`) : confirmer qu'elle permet la distribution sur l'App Store.
- [ ] Code des consoles : vérifier ce qui vient de chiaki-ng, ou obtenir l'accord de ses auteurs.
- [ ] `LICENSE` (AGPL-3.0) est à la racine : y ajouter, si besoin, une permission additionnelle pour les magasins d'apps (AGPL, section 7).
- [ ] Profils de distribution App Store (iOS, tvOS, Top Shelf), archive Release, TestFlight interne d'abord.
- [ ] Autorisation multicast (`com.apple.developer.networking.multicast`), facultative : réveil par diffusion.
