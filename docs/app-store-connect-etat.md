# KyberNow Link dans App Store Connect : état

Ce que contient App Store Connect pour KyberNow Link, au 30/11/2026. Les décisions sont dans [app-store.md](app-store.md), les textes dans [app-store-fiche.md](app-store-fiche.md). Rien n'a été soumis.

## L'app

- Créée le 29/11/2026 : **KyberNow Link**, identifiant Apple `6840579172`, iOS et tvOS (achat universel), identifiant de lot `fr.leslignesclaires.kybernow`, SKU `fr.leslignesclaires.kybernow`, langue principale Français, accès complet.
- Accords, banque et formulaires fiscaux : tous actifs (applications gratuites et payantes jusqu'au 18/07/2027). Rien en attente.

## Rempli

| Partie | Contenu |
|---|---|
| Informations sur l'app | Catégories Utilitaires puis Productivité ; sous-titre FR « Bureau et jeux à distance », EN « Remote desktop and gaming » |
| Classification par âge | Accès web sans restriction : oui ; tout le reste : non ou aucun. Résultat : **16+** (15+ au Brésil et en Corée du Sud ; 17+ avant iOS 26), pas 18+ |
| Tarifs | Gratuit (0 $), base États-Unis, 175 pays et régions |
| Disponibilité | Tous les pays et régions sauf la Chine continentale (174), futurs compris ; **décochés** : Mac à puce Apple et Apple Vision Pro (choix de l'auteur) |
| Confidentialité | URL FR `https://www.kybernow.app/mentions-legales/#confidentialite`, EN `https://www.kybernow.app/en/legal/#confidentialite` |
| Collecte de données | Choix de l'auteur du 29/11 : nom, adresse e-mail, identifiant de l'utilisateur, autres données (réglages synchronisés), tous pour le fonctionnement de l'app, liés à l'identité, sans pistage (les comptes KyberNow). **Enregistré, pas publié** (voir plus bas) |
| Version 0.11.8 iOS et tvOS (1.0 renommée le 30/11, choix de l'auteur), FR et EN (États-Unis) | Texte promotionnel, description, mots-clés, URL d'assistance et de marketing de `app-store-fiche.md` |
| App Review (iOS et tvOS) | « Connexion requise » cochée, identifiant `app-review@kybernow.app`, mot de passe vide, notes en anglais de `app-store.md` (1571 caractères, vérifiées après rechargement le 30/11) |
| Captures (30/11) | 36, vérifiées après rechargement : 6 par langue (FR, EN États-Unis) et par appareil (iPhone, iPad, Apple TV), dans l'ordre. iPhone : emplacement « grand écran » (2868 × 1320) ; l'emplacement obligatoire « écran moyen » n'a pas de capture propre, il les reprend (« Utilisation des ressources existantes ») |

## Reste à faire

- **Notes pour l'App Review** : elles contiennent encore les champs à remplacer `{code}`, `{password}` (code de secours de l'Apple TV) et `{link}` (vidéo), sur iOS et tvOS. À compléter ou à retirer avant de soumettre.
- **Publier les réponses de confidentialité** : le bouton « Publier » demande de garantir qu'elles sont exactes. C'est à l'auteur de le faire. `docs/app-store.md` et la politique de confidentialité du site (comptes, PlayStation) sont à jour depuis le 30/11/2026 ; vérifier que le site est publié avant de cliquer.
- **Chiffrement, France** : App Store Connect › Informations sur l'app › Documents sur le chiffrement des apps › Charger. Il demande l'objectif de l'app, « algorithmes standard… », « distribuée en France : oui », puis le **formulaire français de déclaration et demande d'autorisation d'opérations relatives à un moyen de cryptologie** (dépôt à l'ANSSI). Rien n'est chargé.
- **Chine continentale** : retirée des pays de distribution le 30/11/2026 (choix de l'auteur), pour iOS et tvOS. Tarifs et disponibilité affiche 174 pays et régions disponibles et 1 non disponible ; Hong Kong, Macao et Taïwan restent. Le 30/11, Conformité de l'app affiche encore deux lignes « Infos manquantes » (évaluation de sécurité, contenu généré par IA), toutes deux pour la seule Chine continentale ; on ne sait pas si elles gênent la soumission.
- **Droits relatifs au contenu** (Informations sur l'app) : pas encore répondu.
- **Version** (iOS et tvOS) : copyright, coordonnées de contact pour l'App Review (prénom, nom, téléphone, e-mail), mot de passe du compte de démonstration, pièce jointe (vidéo) ; mode de publication laissé à « automatiquement » par défaut. Ces points sont pour l'auteur.
- **Politique de confidentialité Apple TV** (texte facultatif) : vide.
- **Autres anglais** : seule la langue Anglais (États-Unis) est ajoutée. Les boutiques dont la langue n'a pas de fiche (Royaume-Uni, Canada, Australie…) montrent peut-être la langue principale, le français. Il faut soit ajouter ces variantes, soit passer la langue principale en anglais.
- **Nouveautés** : pas de champ pour une première version.
- Build : aucun build envoyé.
- **Build 0.11.8 (202611271640)** : archivé et signé « Apple Distribution » le 30/11 (iOS et tvOS), **refusé à la validation, rien d'envoyé** : erreur 90592, `ITSAppUsesNonExemptEncryption` vaut `true` sans `ITSEncryptionExportComplianceCode`, qu'Apple ne donne qu'après les documents de chiffrement (déclaration ANSSI). Avant tout build : recompiler libkynput iOS, le SDK Kyber de l'Apple TV et les deux cœurs (`Vendor/` du dépôt datait du 25/11).
- **Manifestes de confidentialité** des apps : « aucune donnée collectée », à accorder avec les étiquettes avant le build définitif.
