# KyberNow Link dans la Google Play Console : état

Ce que contient la Play Console pour KyberNow Link au 07/12/2026. Les textes et les brouillons de questionnaires sont dans [play-store-fiche.md](play-store-fiche.md), les visuels dans `brand/play-store/` ([scripts/play-store-captures](../scripts/play-store-captures/README.md)). Rien n'a été envoyé en examen ni publié.

## L'app

- Créée le 07/12/2026 dans le compte d'organisation « LES LIGNES CLAIRES » : **KyberNow Link**, paquet `fr.leslignesclaires.kybernow`, langue par défaut fr-FR, Appli, gratuite.
- Téléphones, tablettes et Android TV dans la même fiche (choix de l'auteur).
- « Protection automatique » proposée à la création : restée active, à trancher par l'auteur. Elle renverrait vers Play les personnes qui installent l'APK de GitHub (même paquet).
- Aucun build envoyé (la session principale s'occupe de l'AAB et du test interne).

## Rempli

| Partie | Contenu |
|---|---|
| Paramètres de la fiche | Appli, catégorie **Outils** ; tags Contrôle à distance, Outils, Productivité (les autres tags du brouillon n'existent pas dans la liste de Play) ; e-mail `hello@kybernow.app`, site `https://www.kybernow.app/`, pas de téléphone ; marketing externe laissé coché (réglage par défaut) |
| Formats (Paramètres avancés) | **Android TV** ajouté. Étape suivante verrouillée : « Activer la distribution sur Android TV et accepter les règles relatives aux avis », à faire par l'auteur |
| Fiche par défaut fr-FR | Nom, description courte (recommandée), description complète de `play-store-fiche.md` (3452 caractères) ; icône, image de présentation, 6 captures téléphone, 7 tablette 7 pouces, 7 tablette 10 pouces, 5 Android TV, bannière TV, dans l'ordre des fichiers. **Brouillon** |
| Traduction en-US | Mêmes champs en anglais (3245 caractères) ; image de présentation et toutes les captures en anglais ; icône et bannière reprises du français (fichiers identiques). **Brouillon** |
| Règles de confidentialité | `https://www.kybernow.app/mentions-legales/#confidentialite` |
| Annonces | Non |
| Identifiant publicitaire | Non |
| Appli gouvernementale | Non |
| Fonctionnalités financières | Aucune |
| Santé | Aucune |
| Sécurité des données | **Brouillon**, étapes 1 à 4 remplies comme le brouillon de `play-store-fiche.md` : collecte oui, chiffrées en transit, comptes « nom d'utilisateur et mot de passe », URL de suppression `https://share.kybernow.app/compte/supprimer`, pas de suppression partielle ; nom, e-mail, ID utilisateur (fonctionnement, gestion du compte), autres actions (fonctionnement), ID de l'appareil (fonctionnement, sécurité), tous collectés, non partagés, non éphémères, facultatifs. **Enregistrée** le 07/12 (après « Cible et contenu », que Play exige d'abord) |

Différence avec `play-store-fiche.md` : la mention de marque se termine par « PlayStation, PS5, PS4 et DualSense sont des marques de Sony… » (DualSense ajouté, il est cité dans la description ; demande de la session des captures). Même ajout en anglais.

## Reste à faire

- **Informations de connexion** : Play refuse d'enregistrer sans cocher « Les informations de connexion fournies donnent un accès complet à toutes les fonctionnalités… » (une attestation) et sans mot de passe. Nom, identifiant `app-review@kybernow.app` et instructions sont prêts dans `play-store-fiche.md`. C'est à l'auteur. « Cible et contenu » attend cette section.
- **Cible et contenu** : enregistrée le 07/12, 16-17 ans et 18 ans et plus (Play ne pose pas d'autre question pour ces tranches). Elle n'attendait pas les informations de connexion.
- **Classification du contenu (IARC)** : rempli et enregistré le 07/12 avec l'accord de l'auteur (conditions de l'IARC acceptées), contact hello@kybernow.app, « Tous les autres types d'applications ». Réponses : rien dans le paquet ; partage entre utilisateurs oui (pas la source principale, blocage possible, limité aux invités, ni signalement ni modération) ; contenu en ligne oui, sans violence, sexualité, langage ni substances fournis par l'app ; ni position, ni achats, ni récompenses, ni navigateur, ni actualité. Résultat : PEGI 3, ESRB Tout public, USK 0, ClassInd L, IARC 3+, avec « Interactivité des utilisateurs » (plus bas que le 16+ d'Apple ; le public cible Play reste 16-17 et 18+).
- **Statut de professionnel** (règlement européen sur les services numériques) : déclaration juridique, à l'auteur.
- **Sécurité des données** : enregistrée le 07/12. `/compte/supprimer` renvoie à la connexion du relais (303) ; le retour sur la suppression après connexion reste à vérifier (point 3 de `play-store-fiche.md`).
- **Fiche** : l'étape « Avis » demande une déclaration sur les éléments créés ou modifiés par IA (« Ne pas signaler » ou « Signaler »). D'après le README des captures, ce sont de vrais écrans de l'app sur le fond de la marque. Déclaration à faire par l'auteur, puis « Enregistrer ».
- **Autres anglais** : seule la langue en-US est ajoutée. Sur Play, une langue sans fiche montre la fiche par défaut, en français (Royaume-Uni, Canada, Australie, Inde…). Ajouter en-GB, en-AU, en-CA, etc., ou en tenir compte.
- **Android TV** : accepter les règles TV (Paramètres avancés › Formats), après chargement d'un build.
- **Build** : variante Play sans `REQUEST_INSTALL_PACKAGES` ni `UPDATE_PACKAGES_WITHOUT_USER_ACTION` (point bloquant 1 de `play-store-fiche.md`).
- Aucune vidéo YouTube ; captures sur appareils pliables : aucune (facultatif).

## 07/12, fin de la configuration

- **Statut de professionnel** : « Oui, mon statut de professionnel s'applique à cette appli » (hérité du compte d'organisation), conditions d'utilisation `https://share.kybernow.app/conditions` (publiques, sans connexion). Enregistré.
- **Android TV** : distribution activée et consignes de qualité Android TV acceptées (Paramètres avancés › Facteurs de forme). Android XR était déjà « Actif » par défaut.
- **Informations de connexion** et **déclaration IA de la fiche** : faites par l'auteur.
- Le tableau de bord n'a plus de tâche de configuration ; l'envoi pour examen attend une version en test fermé, ouvert ou en production (décision de l'auteur). Rien n'est envoyé.

## 07/12, envoi en production

- Choix de l'auteur : production directement.
- Pays : tous (178, « reste du monde » compris).
- Version de production 1202 (0.12.2), même bundle que le test interne, notes FR + EN ; un avertissement (symboles de débogage du code natif absents).
- **Envoyé pour examen le 07/12** (14 modifications : production, pays, fiches fr-FR et en-US, déclarations). Google annonce en général moins de sept jours.
- Publication gérée **désactivée** : l'appli sera publiée dès qu'elle sera approuvée, sans clic de plus. Pour garder la main, activer « Publication gérée » dans la vue d'ensemble de la publication.
- Clé de signature : celle générée par Google (signature d'application Play), définitive dès la publication.

## 17/12, version 0.12.8

- 0.12.2 (1202) en ligne en production depuis le 16/12.
- Bundle 1208 (0.12.8) construit par `apps/android/scripts/release-apk.sh --play` depuis la v0.12.8, déposé à la main par l'auteur (57 Mo, au-delà de la limite de l'outil d'envoi de Chrome).
- Version de production « 1208 (0.12.8) », déploiement complet, mêmes pays ; notes FR + EN résumant les changements de l'app depuis la 0.12.2 (« Hors de chez vous » à la maison corrigé, roue crantée, un seul e-mail « nouvel appareil », et ce que la dernière Station corrige : écran éteint, horloge décalée). Même avertissement : symboles de débogage du code natif absents.
- **Envoyée pour examen le 17/12** à la demande de l'auteur. Publication gérée désactivée : publiée dès l'approbation.
