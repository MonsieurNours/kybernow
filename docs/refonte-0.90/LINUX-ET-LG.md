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

## Prêt et consoles (écrans communs prêts, app à relier)

| Avant | Maintenant |
|---|---|
| Emprunter, Demander, attente, refus, sans réponse, créneau | Une page par moment, à côté du bloc ; le mot de passe se demande dans une fenêtre |
| Code d'un prêt, lien reçu, adresse et compte d'ami, invitation | Une fenêtre chacun |
| Fin d'un prêt, « Vous pouvez revenir pendant 15 min. », Revenir | Une page sur la dernière image, avec le temps qui reste |
| Prêter l'ordinateur, durée, compte Steam, code, QR code, copier le lien, annuler | Une fenêtre sur la page de l'ordinateur, avec les apps permises |
| Demandes et créneaux chez l'hôte, Accepter, Refuser, Pas cette fois | Une fenêtre, ou un avis en haut à droite d'une session |
| Reprendre l'ordinateur, Reprendre tout de suite | La page de l'ordinateur prêté |
| Lanceur de l'emprunteur | Dessiné, éteint dans l'app : la Station montre le sien dans l'image (`dispo::Fonction::Lanceur`) |
| Console : état, jeu ouvert, Jouer, Réveiller, compte, HDR, Image personnalisée | La page de la console, avec sa stèle |
| Associer : compte, page de Sony, adresse à coller, identifiant à la main, code à 8 chiffres | Une feuille en deux colonnes ; au salon, un pavé de chiffres |
| Comptes : renommer, retirer (avec confirmation), ajouter ; consoles du réseau | La feuille « PlayStation » |
| Envoyer à un appareil, recevoir, code expiré, nouveau code | La même feuille |
| Réglages d'une console : image, touches, manette, retirer | Une page à quatre rubriques ; R3 et le stick droit au clavier sont sous « Regarder », que la maquette oubliait |
| Partie : barre, statistiques, veille, clavier de la console | L'écran de session, à part |

## Le reste de l'app Linux

| Écran | État |
|---|---|
| Session : barre, bouton flottant, menu, statistiques, avis, partage, prêt, caméra, micro, stylet, enregistrement | ancien, étape 3 |
| Réglages de l'ordinateur et de l'app, manettes, raccourcis, test Auto, envoi du journal | ancien, étape 3 |
| Lancement, bienvenue, ajout, code, adresse, compte, invitation, rejoindre, consoles, installation et réglages de Link OS | ancien, étape 4 |

## App LG

Les écrans communs sont prêts ; l'app les reçoit à l'étape 5. D'ici là elle ne change pas.
