# Apps Linux et LG : où est passé chaque écran

Rien des apps actuelles ne disparaît avec la refonte. Cette page suit chaque écran et chaque réglage : **fait** (nouvel écran), **par-dessus** (nouvel écran, fenêtre à l'ancien dessin en attendant), **ancien** (dessin d'avant, à l'étape indiquée). Le code : `apps/ui-common` (écrans communs), `apps/linux/src/crystal.rs` (façade), `apps/linux/src/device/crystal.rs` (fenêtre et bloc).

Étapes : 1 socle, 2 accueil et connexion, 3 session et réglages, 4 premiers pas, ajout, comptes, prêt, PlayStation, mises à jour, Link OS, 5 LG.

## Accueil (Linux)

| Avant | Maintenant | État |
|---|---|---|
| Ordinateur choisi, état, système, écran demandé | La colonne à côté du bloc | fait |
| Se connecter, Réveiller, Réessayer, Reprendre l'ordinateur, Reprendre tout de suite, Regarder | Le bouton principal ; « Regarder » à côté quand les deux droits sont donnés | fait |
| Ordinateur déjà en session | « Afficher la session » | fait |
| Mot de passe refusé, Station réinstallée | La phrase sous le nom, qui ouvre les réglages de l'ordinateur | fait |
| Profils et leur phrase, « Personnalisé » | Les quatre profils ; aucun choisi quand les réglages s'en écartent | fait |
| Puce « HDR » de l'accueil | Réglages de l'ordinateur, comme sur Mac | ancien, étape 3 |
| Réglages de l'ordinateur | « Votre ordinateur » ; Y à la manette | fait (la page : étape 3) |
| Jeux et apps (rubrique provisoire des réglages) | La rangée de l'accueil, « Tout voir », l'étoile | fait |
| Mise à jour de la Station, en cours, échec, installateur, hors de chez vous | Le bandeau sous les profils | fait |
| Mise à jour de l'app (barre de titre) | « Version {v} disponible » dans l'en-tête | fait |
| Compte proposé après un ajout | Le même bandeau | fait |
| Autres ordinateurs, empruntés, consoles, voisins du réseau | La rangée du bas ; un voisin ouvre son ajout | fait |
| Ordinateur d'un ami : Emprunter, Demander, Revenir, Annuler, Retirer | Ses deux boutons ; le créneau ou l'étape sous le nom | fait |
| Console : Jouer, Réveiller, Associer, compte, réglages | Ses boutons ; plusieurs comptes : le bouton du compte passe au suivant | fait |
| Aucun ordinateur | « Retrouvez vos ordinateurs », ou « PC du salon est tout près » | fait |
| Ajouter, Rejoindre avec un code | « Ajouter ou rejoindre » ; X et Sélection à la manette | fait (les pages : étape 4) |
| Bouton et menu du compte | En haut à droite, menu compris | fait |
| Réduire, agrandir, fermer, déplacer la fenêtre, double clic | La barre du haut, dessinée par l'app | fait |
| Réseau, batterie, heure, nombre de manettes (salon, Link OS) | « Réglages du boîtier » et « Boutons », dans les maquettes | étapes 3 et 4 |
| Veille de Link OS | Bouton Guide, annoncé en bas | fait |
| Confirmations, avis de mise à jour des Stations, « Hors de chez vous ? » | Les avis des maquettes | fait |
| Carte du compte | En bas à droite ; un bandeau au salon | fait |
| Test du profil Auto | La même fenêtre | par-dessus, étape 3 |
| Recherche (nouvelle) | Ctrl + K : ordinateurs, jeux, réglages | fait |

## Connexion, échecs, fin (Linux)

| Avant | Maintenant | État |
|---|---|---|
| « Préparation », « Connexion », « Premières images » | Trois étapes à côté du bloc, l'une après l'autre ; plus long que prévu ; la Station redémarre | fait |
| Annuler | Bouton, Échap, B | fait |
| Première image | Le bloc s'ouvre sur l'image ; mouvement réduit : un fondu | fait |
| « La connexion a échoué », raison du cœur, Revenir à l'accueil | Une page par cause : ne répond pas, en veille (Réveiller), image absente, accès retiré, Station réinstallée ; sinon la phrase du cœur. Réessayer, Envoyer le journal | fait |
| Fin d'un emprunt, « Vous pouvez revenir pendant 15 min. » | La même page, avec Revenir | fait |
| Fin d'un partage | La phrase de l'hôte, Rejoindre avec un code | fait |
| Session terminée par soi | Au bureau, « Se reconnecter » ou l'accueil ; à la manette, l'accueil | fait |
| Partie PlayStation : réveil, connexion, fin | | ancien, étape 4 |

## Prêt et consoles

Dans l'app : `crystal_ps.rs` et `crystal_lend.rs`. Le bureau, la console portable et le salon ont les mêmes parcours.

| Avant | Maintenant |
|---|---|
| Carte d'un ordinateur emprunté : état, créneau, Emprunter, Demander, Retirer | L'accueil, comme un autre ordinateur ; la phrase dit pourquoi il n'est pas libre |
| Préparation, attente de l'accord, refus, sans réponse | Une page par moment, à côté du bloc ; la préparation s'annule aussi |
| Mot de passe non retenu, compte d'ami, lien reçu, invitation | Une fenêtre chacun ; le compte d'ami s'ouvre de « Ajouter un ordinateur », les ordinateurs trouvés remplissent l'adresse |
| Code d'un prêt | « Rejoindre avec un code » le reconnaît, puis les pages de l'emprunt |
| Connexion d'un emprunt | L'arrivée, « Bonne partie », puis l'image. Au bout de cinq secondes, « Annuler » ; Échap et B tout de suite |
| Fin d'un prêt, « Vous pouvez revenir pendant 15 min. », Revenir, envoyer le journal | Une page, avec le temps qui reste ; la raison du cœur quand ce n'est pas l'hôte qui a repris ; le journal si la connexion n'a pas abouti |
| Prêter, seulement pendant une session | Aussi depuis l'accueil, à côté de « Se connecter » : durée (« Sans limite » comprise), compte Steam, code, QR code, copier, annuler ; le lien hors de chez soi en préparation se dit |
| Demandes et créneaux chez l'hôte, seulement pendant une session | Aussi à l'accueil, dans une fenêtre ; le compte Steam proposé se lit avant d'accepter |
| Reprendre, Reprendre tout de suite | L'accueil, puis la page de la reprise, jusqu'à « L'ordinateur est à vous » |
| Prêt coupé dans Admin, impossible, ou Station trop ancienne | Pas de « Prêter » à l'accueil ; pendant une session, le panneau dit pourquoi, comme avant |
| Console : état, jeu ouvert, Jouer, Réveiller, compte, HDR, Image personnalisée | La page de la console, avec sa stèle. Sans ordinateur, elle a aussi les réglages de l'app |
| Associer : compte, page de Sony, adresse à coller, identifiant à la main, code à 8 chiffres | Une feuille en deux colonnes ; au salon, un pavé de chiffres et le clavier de l'écran |
| Console à une adresse | « Entrer une adresse », de la feuille « PlayStation » ou de « Ajouter un ordinateur » |
| Comptes : renommer, retirer (avec confirmation), ajouter ; consoles du réseau | La feuille « PlayStation » |
| Envoyer à un appareil (bureau), recevoir, code expiré, nouveau code | La même feuille |
| Réglages d'une console : image, touches, manette | Au bureau, une page à quatre rubriques, avec « Retirer cette console » ; une touche remplace celle sur laquelle on clique. Au salon et pendant une partie, l'ancien dessin |
| Connexion à une console, échec, fin | Les étapes, puis « Partie terminée » ; un échec se lit sur la page de la console |

Ce qui ne se montre pas (`vues::dispo`) :

- le lanceur de l'emprunteur : la Station montre le sien dans l'image et n'en donne pas la liste ;
- « Pas cette fois » : la Station sait refuser une demande, pas un créneau ;
- agrandir l'image d'une console : le client Linux ne le fait pas.

Reste à l'écran de session : l'avis d'une demande et d'un créneau, le préavis de l'emprunteur, « Rendre l'ordinateur »,
« Vous regardez », la barre d'une partie, sa veille et le clavier de la console. Ses vues existent (`vues::pret`, `View::Playing`,
`NoticeRequest`, `NoticeSlot`, `Watching`) ; l'ancien dessin les remplace jusque-là. Choisir l'écran avant de regarder demande une
liste que la Station ne donne qu'une fois la session ouverte.

## Le reste de l'app Linux

| Écran | État |
|---|---|
| Session : barre, bouton flottant, menu, statistiques, avis, partage, prêt, caméra, micro, stylet, enregistrement | ancien, étape 3 |
| Réglages de l'ordinateur et de l'app, manettes, raccourcis, test Auto, envoi du journal | ancien, étape 3 |
| Lancement, bienvenue, ajout, code, adresse, compte, invitation, rejoindre, installation et réglages de Link OS | ancien, étape 4 |

## App LG

Les écrans communs sont prêts ; l'app les reçoit à l'étape 5. D'ici là elle ne change pas.
