# KyberNow Link sur le LG Content Store

[English](lg-content-store.en.md) · Français

Dossier de soumission de KyberNow Link (téléviseurs LG, webOS) au LG Content Store, par LG Seller Lounge (`seller.lgappstv.com`). Il complète l'installation en mode développeur ([apps/webos/INSTALLATION.md](../apps/webos/INSTALLATION.md)), qui reste possible. Mêmes règles de fiche que l'App Store et Google Play ([app-store-fiche.md](app-store-fiche.md), [play-store-fiche.md](play-store-fiche.md)) :

- Le message de fond est « votre ordinateur sur ce téléviseur ». On ne dresse jamais la liste des plateformes de KyberNow.
- PlayStation n'apparaît qu'en texte, avec la mention de marque de Sony, sans logo ni capture de console.
- Le prêt de l'ordinateur et KyberNow Share sont dans l'app, mais jamais cités dans la fiche.
- Le ton suit [ton-du-site.md](ton-du-site.md).

**État (08/12/2026)** : soumise à la recette de LG le 07/12/2026 (Seller Lounge : « App Packaging Request »), paquet store 1.12.2. Ce qui a été déposé :
- 75 puces de webOS 5 à webOS 27 (sans voitures, électroménager ni décodeurs d'hôtel), SDK 5.0.0, résolution 1920 × 1080 seule : l'app n'ira pas sur les téléviseurs Full HD tant qu'un fichier 1280 × 720 n'est pas ajouté.
- 189 pays : tous les pays disponibles sauf la Chine continentale et la Russie (LG exige une fiche en russe pour la Russie). Langues : français et anglais.
- Catégorie Life › Utility, 16+ partout, classement du Brésil « All » (questionnaire), facturation « Not Applicable », pas de publicité, pas de blocage par pays.
- Données déclarées : identifiant du compte, identifiant de l'appareil, nom, e-mail, activité dans l'app, pour le fonctionnement seul, rien de partagé, stockage en France ; confidentialité : lien vers la page du site.
- Test Info : scénario d'usage [brand/lg-store/KyberNow-Link-UX-scenario.pdf](../brand/lg-store/KyberNow-Link-UX-scenario.pdf) (refait par `brand/lg-store/ux-scenario.py`), note au testeur, compte de démonstration.
- Liste de contrôle : 39 « Pass », 14 « N/A » (publicité, conditions, inscription, recherche, âge, paiement, touches de couleur, commandes de lecture, sous-titres, reprise, DRM).

Pièges du formulaire : enregistrer beaucoup de puces fige la page plusieurs minutes, mais le serveur enregistre ligne par ligne ; « File Re-Upload » ne fonctionne pas (supprimer les lignes puis refaire « File Upload ») ; un fichier de plus de 10 Mo se dépose à la main.

## La version store de l'app

Elle se construit à part, dans son propre dossier de compilation :

```bash
apps/webos/scripts/build.sh --store
```

Le paquet sort dans `apps/webos/dist/store/fr.leslignesclaires.kybernow_<version>_arm.ipk`. L'option de compilation `store` (`apps/webos/Cargo.toml`) change trois choses par rapport à la version du mode développeur :

- **Mises à jour** : c'est le store qui les fait. L'app ne cherche plus de nouvelle version sur GitHub. Le réglage « Versions proposées » (bêtas) disparaît. Sous « Version », l'aide dit « Mises à jour par le LG Content Store ».
- **Bibliothèques privées** : le crochet sur le lecteur média de LG (`src/starfish_hook.c`), qui ne servait qu'au journal, n'est pas compilé. Le binaire n'exporte plus aucun symbole `StarfishMediaAPIs`.
- **Dossier de l'app** : `/media/developer/temp/kybernow`, propre au mode développeur, n'est plus essayé. Les réglages vont dans `$HOME/conf`, sinon `/tmp/kybernow`.

**Version** : LG refuse les versions sous 1.0.0. Le paquet store porte donc la version du projet avec le premier chiffre augmenté de 1 (0.12.2 devient 1.12.2, une future 1.0.0 deviendra 2.0.0), toujours croissante. L'app affiche toujours la version du projet. Au dépôt, répondre **NO** à « Notification for using appinfo.json » : sinon Seller Lounge reprend l'icône 130 × 130 du paquet et refuse d'enregistrer (« Upload 400 x 400 pixels and greater icons only »).

L'App ID ne change pas : `fr.leslignesclaires.kybernow`, le même qu'en mode développeur. Sur un téléviseur, la version du store remplace donc celle du mode développeur, et inversement.

**À vérifier sur un téléviseur avant de déposer** (le paquet store s'installe aussi par `ares-install`, en mode développeur) :

1. Le dossier des réglages. En mode développeur, `HOME` (`/media/developer`) n'est pas ouvert à l'app : la version store y retombe sur `/tmp/kybernow`, vidé au redémarrage, et c'est attendu. Installée par le store, `HOME` doit pointer vers un dossier de l'app qui survit au redémarrage. Seule une installation par le store le montre : si les ordinateurs ajoutés disparaissent au redémarrage, c'est un refus assuré à la recette.
2. Le son 5.1 Dolby : il passe par `libNDL_esmedia.so.1` (`NDL_ES_*`). Il faut vérifier que la bibliothèque se charge aussi hors du mode développeur. Sinon, l'app repasse d'elle-même en stéréo (repli déjà prévu).

## Avant de déposer : demander à LG

Le dépôt d'un IPK natif est ouvert, mais la recette peut refuser l'usage du décodeur NDL (image) et de `NDL_ES_*` (son Dolby). Une question dans Seller Lounge › 1:1 Q&A évite un refus après plusieurs semaines. Texte prêt, en anglais :

```text
Subject: Native app using NDL DirectMedia — eligibility for the LG Content Store

Hello,

We are preparing the submission of KyberNow Link (app ID fr.leslignesclaires.kybernow), a native webOS app (C/Rust, armv7) that shows the user's own computer on the TV with low latency, for games and desktop use. The computer runs our free host app; the TV app receives an encrypted HEVC/AV1 video stream over the home network.

To reach low latency the app uses:
- the NDL DirectMedia API (NDL_DirectMediaInit, NDL_DirectVideoPlay, NDL_DirectVideoSetHDRInfo) for video, as documented for native apps;
- optionally, NDL_ES_* from libNDL_esmedia.so.1 to send E-AC-3 5.1 audio to an AV receiver; if it is not available the app falls back to stereo through SDL;
- SDL2 for input (Magic Remote, keyboard, Bluetooth game controllers).

It targets webOS 5 (2020) and later. Could you confirm that a native app using these APIs is eligible for the LG Content Store, and whether a partnership agreement is required? We would also welcome any guidance on the chipsets to select and on test devices.

Thank you,
Les Lignes Claires — hello@kybernow.app
```

## Le formulaire, rubrique par rubrique

Relevé dans Seller Lounge le 07/12/2026. Les rubriques Display, Service, Feature et Test Info s'ouvrent au fil de la saisie : à compléter ici quand elles seront vues.

### File Upload

- **App ID** : `fr.leslignesclaires.kybernow`. Il est définitif dès la publication, et conforme aux règles de LG (minuscules, points, pas de `com.lge`).
- **Service Platforms** : webOS seulement (pas NetCast).
- **Fichier** : l'IPK de `dist/store/`. Le type (Native) est lu dans le paquet.
- **Chipset** : un seul binaire armv7 sert toutes les puces, et les puces 64 bits de LG font tourner le 32 bits. Choisir toutes les puces de webOS 5 et après, puis « Add File ». À revoir selon la liste et la réponse de LG.
- **SDK Version** : « 2020 and later » (webOS 5 au moins, à cause du décodeur NDL).
- **Resolution** : « 1920,1080 : (UHD device) », le plan graphique de l'app. Sur les téléviseurs Full HD, le plan graphique est en 1280 × 720 : l'interface de l'app est dessinée en 1920 × 1080. À vérifier avant de cocher aussi « 1280,720 ».

### Images

Fichiers prêts dans [brand/lg-store/](../brand/lg-store/) :

| Champ | Fichier | Règle de LG |
|---|---|---|
| App Icon | `icon-400.png` (400 × 400) | Carré, couleur de fond unie sans dégradé, logo centré, 400 × 400 au moins, JPG ou PNG |
| App Tile Color | `#05070A` | Identique au fond de l'icône, et à `iconColor` d'`appinfo.json` |
| Screenshots | `screenshots/*.png` (1920 × 1080) | Au moins 3, au plus 6, la première est la principale |
| Splash Screen Background | `splash-1920x1080.png` | 1920 × 1080, JPG ou PNG |
| Launcher Background | (facultatif) | Laissé vide |

L'icône du store est tirée de la charte par `apps/webos/scripts/images.py` : le symbole sans néon, sur l'encre unie. L'icône du lanceur (`webos/icon.png`) garde sa lueur, que LG refuse sur l'icône du store.

Les captures actuelles sont les captures de l'interface (`apps/webos/screenshots`), avec des images d'ordinateur factices. Pour la fiche, mieux vaut de vraies captures prises sur le téléviseur : un jeu en session, le bureau Windows, le menu de session, l'accueil. Ne jamais montrer de console ou de jeu PlayStation.

### Service Country Info

- **Pays** : « Select Available Countries », puis décocher la Chine (China, CNTV, WASU), comme pour l'App Store (174 pays sans la Chine).
- **Pays de stockage des données** : France. Le relais `share.kybernow.app` est chez Scaleway, à Paris.
- **Politique de confidentialité** : du texte seul, pas de lien. Texte prêt ci-dessous.

### Display Info (fiche)

- **Titre** : KyberNow Link
- **Catégorie** : Utilitaires, sinon Lifestyle selon la liste de LG. Pas Jeux : l'app n'est pas un jeu.
- **Description courte** : « Votre ordinateur sur ce téléviseur, pour jouer et pour travailler. »
- **Description** :

```text
KyberNow Link affiche votre ordinateur sur votre téléviseur LG. Vous jouez à vos jeux PC dans le salon, vous reprenez votre bureau depuis le canapé. Tout tourne sur votre ordinateur : l'app vous en montre l'écran et lui envoie vos gestes, vos frappes et votre manette.

Pour commencer
Installez KyberNow Station, gratuite, sur votre PC Windows 10 ou 11, ou sur votre Mac à puce Apple (macOS 15 ou plus récent). Elle se télécharge sur www.kybernow.app. Ouvrez ensuite KyberNow Link : l'app trouve votre ordinateur sur le réseau, et vous l'ajoutez avec un code que vous acceptez sur l'ordinateur.

Une image à la taille de votre téléviseur
L'ordinateur crée un écran à la définition et à la fréquence de votre téléviseur : jusqu'à la 4K à 120 Hz, en HDR sur les modèles qui l'affichent. Le son suit votre installation, jusqu'au 5.1 Dolby vers un ampli.

Vos jeux et vos apps dès l'accueil
Sous chaque ordinateur, retrouvez le jeu que vous venez de quitter, vos favoris et les derniers ouverts. OK ouvre la session et le lance.

À la télécommande et à la manette
L'app se parcourt entièrement à la télécommande. La Magic Remote sert de souris. Branchez jusqu'à quatre manettes Bluetooth : chacune est un joueur sur l'ordinateur, avec ses vibrations. Un clavier et une souris se branchent aussi.

Jouer ou travailler
Chaque ordinateur a ses profils : Jeu pour réagir au plus vite, Bureau pour un texte bien lisible, Max pour la meilleure image, et Auto, qui teste votre réseau et propose les bons réglages.

Hors de chez vous
Avec un compte KyberNow, facultatif, vos ordinateurs vous attendent sur le téléviseur, même quand ils sont ailleurs.

Votre PS5 et votre PS4
KyberNow Link affiche aussi votre console PlayStation sur votre réseau, à la manette.

Gratuit et sûr
KyberNow est gratuit et libre, sans compte obligatoire, sans abonnement et sans publicité. L'image, le son et vos frappes sont chiffrés. Le code source est sur GitHub : github.com/MonsieurNours/kybernow.

PlayStation, PS5 et PS4 sont des marques de Sony Interactive Entertainment Inc. KyberNow n'est ni affilié à Sony, ni approuvé par Sony.
```

- **Site** : `https://www.kybernow.app/`. **Assistance** : `hello@kybernow.app`.
- **Prix** : gratuit, sans achat intégré.
- **Âge** : comme l'App Store, 16 ans et plus. L'écran de l'ordinateur peut montrer n'importe quel contenu, dont un navigateur sans filtre.

### Feature Info

- **Télécommande** : « Both Magic and general remote ». L'app se parcourt à la croix et la Magic Remote sert de pointeur.
- **Manettes** : oui (Bluetooth, jusqu'à quatre). **Clavier et souris** : oui. **Voix** : non.
- **Réseau** : obligatoire (réseau local, Internet pour les comptes).

### Test Info (pour l'équipe QA de LG)

Le testeur a besoin d'un ordinateur allumé : celui de la démonstration de l'App Store, joint par le relais.

- **Compte** : `app-review@kybernow.app`, sans double authentification. Le mot de passe est tapé par l'auteur, jamais écrit ici.
- **Ordinateur de démonstration** : PC-DE-MATTHIEU, allumé pendant toute la recette. Avant le dépôt, relancer `kybernow-relay accounts demo` sur le relais, qui redonne le droit de session ([app-store.md](app-store.md), « App Review »).
- **Instructions** (en anglais) :

```text
KyberNow Link shows the user's own computer on the TV. Our demo PC "PC-DE-MATTHIEU" stays on during the review.
1. Open KyberNow Link and select "Connect an account": the TV shows a code.
2. On a phone or computer, open share.kybernow.app/tv, sign in with the test account (no two-factor code) and enter the code.
3. Back on the TV, select PC-DE-MATTHIEU and press OK ("Connect"). The PC's desktop appears; the Magic Remote moves the pointer.
4. Press Back to open the session menu (settings, controller, disconnect).
A Bluetooth game controller, if available, can be paired in the TV settings: it becomes a player on the PC.
```

### Self-check list

À remplir dans Seller Lounge (Support › Self-check list) après l'avoir relue sur un téléviseur, avec la version store. Points sensibles connus :

- **Touche Retour** : dans l'app, elle remonte d'un écran. En session, elle ouvre le menu de session. À l'accueil, elle quitte l'app tout de suite, sans demander de confirmation : vérifier dans la liste de LG si une confirmation de sortie est exigée.
- **Mise en veille et reprise du téléviseur** : la session reprend ou se ferme proprement.
- **Hors réseau** : messages clairs, pas d'écran noir.
- **Textes** : FR et EN complets ([i18n.md](i18n.md)).

## Politique de confidentialité (texte pour LG)

LG ne prend que du texte. Le résumé ci-dessous suit [la page du site](https://www.kybernow.app/mentions-legales/#confidentialite) et ce que la version store envoie vraiment :

```text
KyberNow Link — Privacy policy (Les Lignes Claires, France)

At home and without a KyberNow account, the app sends nothing to Les Lignes Claires: the picture goes directly from your computer to your TV, encrypted.

When you reach your computer from outside your home, or share it, the connection goes through the KyberNow relay (share.kybernow.app), run by Les Lignes Claires in France. The picture, sound and inputs stay end-to-end encrypted: the relay cannot read them. The relay keeps IP addresses in its logs for a few days.

If you create a KyberNow account (optional), the relay keeps your name, email address and language, your password as a hash only, the names of your devices and computers, who you open them to, their synced settings, and a security log (12 months, IP addresses erased after 7 days). The TV is registered with a device key and its name. This data is used to run your account and protect the service, never for advertising or tracking, and is never sold. Service emails are sent through SendGrid (Twilio Inc., USA).

If you choose "Send the log" in the app settings, the app's log is encrypted on the TV and left on the relay for your phone to pick up through a QR code. The relay cannot read it; it is deleted as soon as it is downloaded, or after one hour.

If you add a PlayStation console, the app opens Sony's sign-in page; KyberNow never keeps your password. The account ID and nickname are kept on the TV only.

You can export your data or delete your account at any time at share.kybernow.app/compte/supprimer. Contact: hello@kybernow.app. You may also contact the CNIL (France).
```

« Send the log » suit le contrat du relais ([relais.md](relais.md), « Dépôt d'un journal ») : chiffré sur le téléviseur, usage unique, effacé au bout d'une heure.

## Scénario d'usage (UX scenario)

Si la recette le demande, document court en anglais, avec des captures :

1. Premier lancement : accueil en trois écrans (votre ordinateur sur ce téléviseur, la Station à installer, le compte facultatif).
2. Ajout d'un ordinateur trouvé sur le réseau : code à six chiffres accepté sur l'ordinateur.
3. Ou « Connecter un compte » : code à saisir sur `share.kybernow.app/tv`.
4. Session : l'écran de l'ordinateur en plein écran. Retour ouvre le menu (qualité, manettes, raccourcis, déconnexion).
5. Réglages de l'app : langue, son (Auto, Stéréo, 5.1 Dolby…), manettes, comptes, à propos (licence AGPL-3.0, envoyer le journal).

## Points ouverts

- **Réponse de LG** sur NDL et `NDL_ES_*` : décide de tout le reste.
- **AGPL** : le contrat de distribution de LG n'a pas été lu. S'il ajoute des restrictions d'usage incompatibles avec l'AGPL (comme le craignent certains pour l'App Store), il faudra trancher avant de publier. Le code source reste offert (lien GitHub dans la fiche et dans l'app).
- **Sony** : comme sur Play, une plainte pour propriété intellectuelle ferait retirer la fonction PlayStation. Garder la mention de marque, sans logo.
- **Publication** : `release.sh` ne construit pas la version store. Chaque mise à jour du store est déposée à la main dans Seller Lounge et repasse la recette complète. Aucune publication sans l'accord de l'auteur.
