# Refonte 0.90 : propositions de fond

Valables quelle que soit la direction visuelle. À valider avant tout code. Tiré d'une lecture du code le 28/12/2026 ; rien n'a été exécuté.

## 1. Qui règle quoi

Règle : ce qui sert **pendant l'usage** va dans Link ; ce qui décide **qui entre et par où**, ou peut rendre l'ordinateur injoignable, reste dans Admin.

| Rubrique de Link, « Votre ordinateur » | Ce qui vient d'Admin | Déjà en partie dans Link |
|---|---|---|
| Écrans | quand créer l'écran, mode par défaut, si un jeu change la définition, bureau en HDR, essayer 15 s, rallumer mes écrans | HDR et écran virtuel, par appareil |
| Son | quand envoyer le son, canaux, qualité | voies demandées par l'appareil |
| Veille et réveil | état du réveil par le réseau | envoi du réveil |
| Applications | app au démarrage pour cet appareil, fermer à la fin, sauf en profil Bureau | rien |
| Invités | inviter, accepter, rôles, nouveau code, arrêter | pendant sa propre session |
| Prêt | prêter, créneaux, amis, apps permises, reprendre | Apple et LG ; rien trouvé pour Windows, Linux et Android |
| Enregistrements | dossier, durée de garde, lire, supprimer | enregistrer sa session |
| Mise à jour | versions reçues | vérifier, installer, redémarrer |

Restent dans Admin : comptes et utilisateurs, appareils et leur retrait, relais, Admin à distance, clés, port et adresses acceptées, encodeur et moteur de capture, fichier de configuration, retour à la version précédente, journaux, mot de passe d'Admin.

## 2. L'appareil de confiance, préalable à tout

Constat, vérifié dans le code : tout appareil ajouté peut redémarrer et mettre à jour la Station depuis le réseau local (choix documenté, `api.rs:1306` ; refusé par le relais sans droit Administrer). Un appareil ajouté par une **invitation** (App Review, un essai) reçoit le même type de compte (`invites_api.rs:236`), donc le même droit. Les invités d'un partage, eux, ne sont pas concernés. Un appareil ajouté n'a aucun rôle distinct : y brancher tous les réglages de la Station les ouvrirait à tous.

Proposition :
1. Trois rôles : **par invitation** (sa session, jusqu'à l'échéance), **appareil ajouté** (se connecter), **appareil de confiance** (changer les réglages, redémarrer, mettre à jour).
2. Le premier appareil ajouté dans l'installateur est de confiance ; les suivants le deviennent dans Admin, ou depuis un appareil qui l'est déjà.
3. Les appareils déjà appairés : un avis dans Admin après la mise à jour demande lesquels garder de confiance. D'ici là, ils gardent ce qu'ils ont aujourd'hui, rien de plus.
4. Les nouvelles routes vérifient ce rôle une par une, et le relais doit les connaître (`relay.rs`, vers 1345), sinon elles échouent hors de chez soi.
5. Pendant un prêt, ces routes sont fermées : l'emprunteur joue dans la session de l'hôte.

Conséquence voulue : un appareil ajouté par une invitation ne redémarre plus la Station.

## 3. L'installateur

| Aujourd'hui | Proposé |
|---|---|
| Bienvenue avec sept vérifications affichées | Vérifications silencieuses, « Tout est prêt » dépliable ; seul un problème s'affiche |
| Compte local, options, installation, puis compte KyberNow | Un seul choix d'accès, pendant que la copie avance |
| Fin : adresse IP et QR code vers Admin | Fin : votre premier appareil, ajouté et vérifié, image à l'appui |
| Linux : pas de fenêtre, mot de passe dans un fichier | Même parcours, dans le navigateur, ouvert à la fin du paquet |

À décider : avec le seul compte KyberNow, comment ouvrir Admin sans internet. Proposition : l'installateur crée un code de secours, montré une fois, à garder.
À créer : une page qui reconnaît l'appareil ayant scanné le QR code et l'emmène vers la bonne app.

## 4. Le site

| Page | Rôle |
|---|---|
| Accueil | Comprendre en cinq secondes, essayer le passage, choisir |
| Jouer, Travailler, Partager | Un usage chacune, avec ses preuves |
| Technologie | Pour les passionnés : mesures, comparaison avec Sunshine et Moonlight |
| Guide | Le même contenu, nouvelle mise en page |
| Télécharger | Détecte l'appareil, un seul bouton d'abord |

Pages supprimées : aucune. Adresses inchangées, pour le référencement. Le site garde ses contraintes : HTML statique, aucun cookie, français et anglais écrits à la main.

## 5. Le relais

- L'accueil propose « Rejoindre avec un code » et l'accès au compte.
- L'administration répond d'abord à trois questions : le relais marche-t-il, qui attend une réponse, est-il à jour.
- Contrainte : pages publiques sans script, pages de compte avec un script minimal (CSP). Les animations y sont en CSS seul.

## 6. Ordre du chantier

1. **Droits** : l'appareil de confiance, côté Station et relais.
2. **Socle** : symbole, couleurs, polices, sons, mouvement, générés pour toutes les plateformes depuis `brand/`.
3. **Règles et textes** : `docs/link-ui.md`, puis les catalogues FR et EN.
4. **Link** : d'abord Windows et Mac, puis téléphone, télé, Linux ; client web en même temps qu'Admin.
5. **Admin et installateurs.**
6. **Relais.**
7. **Site**, avec de vraies captures de la nouvelle version.
8. **Stores** : icônes, captures, fiches.
9. **Bêtas** en 0.90, puis la stable.

Sécurité de version : 0.90 est bien au-dessus de 0.13.4 (comparaison numérique). Sur Google Play, le numéro interne passe de 1304 à 9000, au-dessus aussi. À vérifier avant la première bêta : le tri dans chaque installateur et dans les paquets Linux.

## 7. Les douze fonctions dans le chantier

Dessin : [FONCTIONS.md](FONCTIONS.md). Développement : un lot à la fois, une branche et une PR par lot, dans l'ordre fixé par l'auteur (1, 2, 3, puis 12, 11, 9, puis 8, 10, puis 4, 5, 6, 7).

| Lots | Ce qui doit exister avant | Où ça se croise avec la refonte |
|---|---|---|
| 1 clavier, 9 bureau immobile, 8 fenêtre, 10 agrandissement | rien de la refonte | mécanique d'abord, avec les écrans actuels ; l'habillage neuf vient ensuite |
| 2 réveil, 3 titres, 12 inactivité, 4 connexion directe | l'appareil de confiance (section 2) pour **changer** ces réglages depuis Link ; s'en servir n'en dépend pas | réglages dans Admin d'abord, puis dans Link |
| 11 palette | le lot 3 pour chercher un titre | se construit une seule fois, dans la nouvelle interface |
| 5 DualSense, 6 écran en plus, 7 envoi | une étude et un prototype, présentés à l'auteur | dessinés dans les maquettes, annoncés nulle part |
