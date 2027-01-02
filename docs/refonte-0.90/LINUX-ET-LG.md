# Apps Linux et LG : où est passé chaque écran

Rien des apps actuelles ne disparaît avec la refonte. Cette page suit chaque écran et chaque réglage : **fait** (nouvel écran), **par-dessus** (nouvel écran, fenêtre à l'ancien dessin en attendant), **ancien** (dessin d'avant, à l'étape indiquée). Le code : `apps/ui-common` (écrans communs), `apps/linux/src/crystal.rs` (façade), `apps/linux/src/device/crystal.rs` (fenêtre et bloc).

Étapes : 1 socle, 2 accueil et connexion, 3 premiers pas, ajout, comptes, prêt, PlayStation, Link OS, 4 session et réglages, 5 LG.

## Accueil (Linux)

| Avant | Maintenant | État |
|---|---|---|
| Ordinateur choisi, état, système, écran demandé | La colonne à côté du bloc | fait |
| Se connecter, Réveiller, Réessayer, Reprendre l'ordinateur, Reprendre tout de suite, Regarder | Le bouton principal ; « Regarder » à côté quand les deux droits sont donnés | fait |
| Ordinateur déjà en session | « Afficher la session » | fait |
| Mot de passe refusé, Station réinstallée | La phrase sous le nom, qui ouvre les réglages de l'ordinateur | fait |
| Profils et leur phrase, « Personnalisé » | Les quatre profils ; aucun choisi quand les réglages s'en écartent | fait |
| Puce « HDR » de l'accueil | Réglages de l'ordinateur, « Couleurs » (Standard, Texte net, HDR), avec la raison quand le HDR ne se peut pas | fait |
| Réglages de l'ordinateur | « Votre ordinateur » ; Y à la manette | fait |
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
| Test du profil Auto | Au bureau, la boîte de « Votre ordinateur », et retour à l'accueil ; à la télé et sur une console, tout l'écran | fait |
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
| Session terminée par soi | Droit à l'accueil, partout | fait |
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

## Un écran de plus (Linux et LG)

| Moment | Où |
|---|---|
| Proposer cet appareil | Au bureau, « Ajouter ou rejoindre » ; ailleurs, « Écran » sur l'accueil. Montré seulement si un ordinateur en ligne sait le faire |
| Demande reçue | La fenêtre des maquettes, avec la place demandée, qui demande, et « Ne plus demander » en plus |
| Préparation | Les trois étapes ; le bloc rejoint le bord par où l'image entre. « Annuler » retire la demande |
| Pendant | L'image seule, puis « Écran de droite de … » et « Arrêter » d'un geste ; OK arrête, Retour le cache |
| Une session commence, l'ordinateur y met fin | Un mot, le bloc se referme à sa place de l'accueil, qui le dit |
| En session, face à un Mac | « Ajouter un écran » dans le panneau de l'ordinateur ; la demande d'un autre appareil, dans un avis |
| Appareils acceptés | Réglages de l'app, « Cet appareil » |

Le lanceur de l'emprunteur ne se montre pas : la Station montre le sien dans l'image et n'en donne pas la liste.

Choisir l'écran avant de regarder demande une liste que la Station ne donne qu'une fois la session ouverte. La barre d'une partie,
sa veille et le clavier de la console gardent l'ancien dessin.

## Parcours et ouverture (Linux)

| Avant | Maintenant | État |
|---|---|---|
| Animation de lancement | Aucune attente : le bloc s'allume à sa place, puis l'accueil ; un geste n'attend pas la fin | fait |
| Accueil en trois écrans, Passer, Retour | Les mêmes trois, avec le code du compte au salon | fait |
| Ajouter un ordinateur : le code présenté à tout le réseau | La liste d'abord ; le code n'est présenté qu'à l'ordinateur choisi | fait |
| Refus, code expiré, aucune réponse | Une page qui dit pourquoi, et « Demander un nouveau code » | fait |
| Par adresse, empreinte à comparer | « Entrer une adresse » ; « Ce n'est pas lui » arrête tout | fait |
| « Je ne suis pas devant l'ordinateur » | Depuis le code : les quatre groupes de l'empreinte se comparent une fois, puis l'identifiant et le mot de passe d'Admin. Une adresse déjà comparée passe droit à l'accès | fait |
| Lien `kybernow://` | Il s'ouvre comme avant, ou se colle dans « Coller un lien » | fait |
| Ordinateur ajouté | Une page avec sa dernière image et « Se connecter » | fait |
| Ajouter une console, un ordinateur d'ami | De la page d'ajout, au bureau comme au salon | fait |
| Rejoindre : code, prénom, qualité, attente, refus | Une page chacun ; pavé de chiffres à la manette | fait |
| Compte : code et QR code, page du relais, refus, autre relais, demande d'accès, gérer | Une page chacun, et « Le compte de {personne} est connecté » | fait |
| Pavés de lettres au salon et sur console portable | Un seul clavier à l'écran ; un vrai clavier marche aussi | fait |
| Fermer la fenêtre quitte l'app | Elle reste près de l'horloge si le bureau montre une icône (KDE, GNOME avec l'extension) ; elle quitte sinon, comme avant | fait |

L'icône a le menu du système : sessions, ordinateurs, jeux et apps récents, compte, réglages, mise à jour, quitter. Le délai et les images par seconde, dessinés dans son menu, n'y sont pas encore.

## KyberNow Link OS

| Avant | Maintenant | État |
|---|---|---|
| Image de démarrage, puis animation | Le même bloc éteint pour Plymouth et pour l'app : rien ne bouge au passage | fait |
| Manette, langue, pays, fuseau, réseau, usage, ordinateur | Cinq étapes ; le trait du bloc avance avec elles | fait |
| Mot de passe du Wi-Fi au pavé | Le clavier à l'écran, qui dit aussi le refus | fait |
| Usage, liaison, Wi-Fi, manettes, sortie HDMI, HDMI-CEC, langue, pays, SSH, redémarrer, éteindre | Dix rubriques, la page à droite | fait |
| Tester les manettes, raccourcis, micro, comptes, code de l'appareil, envoi du journal | Dans « Manettes », « Son », « Comptes », « Avancé » | fait |
| Mise à jour A/B : télécharger, essayer, plus tard, revenir, échec | « Mise à jour », avec les deux moitiés du bloc | fait |
| Éteindre et redémarrer sans confirmation | Une question, « Annuler » choisi d'avance | fait |
| Veille, Start tenu trois secondes | Pareil | fait |

Dessiné, pas montré dans l'app parce que le système ne le fait pas encore : le nom du boîtier, le mot de passe du Wi-Fi donné par un téléphone, le son au démarrage à couper.

Pages des maquettes qui ne sont pas l'app : `linkos.carte*` et `linkos.petite` (site), `linkinstall.linux.*` (logithèque du système et page de téléchargement ; la bienvenue de l'app fait le reste).

## Réglages, test Auto et manettes (Linux)

Au bureau, une page et ses rubriques ; à la télé, une liste et son image ; sur un Steam Deck, d'abord ce qui y sert, puis « Tous les réglages de cet ordinateur ». Chaque réglage d'avant a une ligne (essai `aucun_reglage_ne_disparait`) ; ceux que les maquettes ne dessinent pas sont en italique.

| Avant | Maintenant |
|---|---|
| Profil, « Personnalisé », refaire le test | En tête d'« Image » ; « Revenir au profil » |
| Format, débit, débit adaptatif, 4:4:4, HDR, transport, définition, fréquence, écrans, affichage, garder la dernière image | « Image ». La définition sur mesure se tape au bureau, largeur comprise ; ailleurs, une hauteur dans la liste. « Comme la fenêtre », nouveau, au bureau seulement. *Écran virtuel* aussi |
| Son, micro, définition de la caméra | « Son, micro et caméra » |
| Menu de session, souris, stylet, mode immersif, presse-papiers | « Commandes » ; *manettes en Xbox 360*, *L1 + R1 + Start + Select* et *Ctrl agit comme ⌘* aussi |
| Se reconnecter, dernière session et sa règle, transport | « Connexion » ; *l'adresse MAC à la main* aussi |
| Réveil par le réseau | « Veille et réveil », avec ce que la Station sait : réveillé par, réveiller les autres, rester éveillé, *sessions inactives*, démarrer avec l'ordinateur |
| Admin seulement : écrans, son, apps au début, titres, partage, prêt, vidéos, canal | Leurs rubriques, quand la Station les donne et que l'appareil est de confiance |
| Redémarrer et mettre à jour la Station, par le relais, Station trop ancienne | « Mise à jour », ouverte même sans confiance ; la raison prend la place du bouton |
| Système, carte graphique, adresse, empreinte, compte, retirer | La fiche de l'ordinateur au bureau ; « Mise à jour » ailleurs |
| Ouvrir Admin | Le navigateur au bureau ; un QR code ailleurs |
| Interface, langue, versions, micro, écho | « Général », « Cet appareil », « Mises à jour ». Nouveau : « Apparence » (Auto, Clair, Sombre) |
| Alléger sur batterie, par ordinateur | Réglages de l'app, « Sur batterie » : un choix pour tous les ordinateurs |
| Carte « Cet appareil » | « Cet appareil » |
| Comptes, synchroniser, un autre relais, code de l'appareil, revoir l'accueil | « Comptes » et « Général » ; un relais tapé se vérifie dans sa page |
| « Voir les raccourcis », rappel à chaque session | « Raccourcis » : la liste est dans la page |
| Tester les manettes | La page des manettes : les quatre places, vibrer, essayer chaque touche. Pendant une session, l'ancien dessin |
| Envoyer le journal, Télécharger le journal | « À propos » ; les étapes par-dessus la page. À la télé, elles sont dans la page |
| Réglages d'une console PlayStation au salon et pendant une partie | L'ancien dessin (`ui/settings.rs`) |

Pas dans l'app Linux : l'essai de 15 s d'un HDR réglé à l'œil (l'écran donne ses lumières), les sons de l'interface, l'ouverture avec la session, la liste des logiciels libres, la reprise au réveil et la disposition de la manette d'un Steam Deck (Steam la règle). Leurs lignes ne se montrent pas. Un Raspberry Pi garde les dessins immobiles (`Ui::small`).

KyberNow Link OS garde ses « Réglages du boîtier » ; la liste des raccourcis s'y lit dans « Manettes », et le journal s'envoie par-dessus.

**Un invité voit la rangée des titres, sans pouvoir les ouvrir** (Linux et LG, [titres.md](../titres.md)) : une phrase le dit ; ni bouton, ni étoile, ni la recherche, ni le menu de l'icône ne les proposent. « Tout voir » lui montre la liste, rien ne s'y ouvre.

**Un ordinateur prêté garde sa rangée**, ternie, avec sa raison et sans « Tout voir » ; pendant la reprise aussi. L'accueil dit alors « Reprise dans 1:58 », puis « L'ordinateur est à vous » pendant une minute, à la place du nom : les titres s'ouvrent aussitôt. Sans titre à montrer, la page du prêt reste celle des maquettes. Un titre qui attendait un réveil relit le prêt juste avant de s'ouvrir ; prêté entre-temps, rien ne le reprend.

## Pendant une session (Linux)

`crystal_session.rs`. Tout fermé, rien n'est dessiné au-dessus de la vidéo.

| Avant | Maintenant |
|---|---|
| Barre du haut (bureau), bouton flottant, « Barre » ou « Bouton » par ordinateur | La barre et ses panneaux, ou le bouton flottant ; même choix, dans « Commandes » |
| Menu à la manette (Deck, salon) | Le même menu ; L1 + R1 + Start + Select l'ouvre et le ferme |
| Image : profil, format, débit, HDR, écrans, alléger | Panneau « Image » |
| Son, micro, caméra | Panneau « Son » et leurs voyants |
| Commandes : manettes, manette en souris, mode immersif, stylet, clavier, raccourcis | Panneau « Commandes » |
| Statistiques, latence épinglée, journal | Panneau « État » ; les mesures s'épinglent |
| Partage, qui regarde, demandes, places | Panneau « Partager » |
| Prêt : code, demandes, créneaux, préavis | Le même panneau ; un avis quand quelque chose arrive |
| Enregistrement | Son bouton, son voyant, la question en quittant |
| Autres ordinateurs, un autre écran | Panneau de l'ordinateur |
| Avis à boutons | Le jeu garde la manette ; L1 + R1 + Start + Select donne le choix à l'avis |
| Session inactive | L'avis, « Je suis là », puis la page qui dit pourquoi, avec « Revenir » |
| Reprise par un autre appareil : la session se fermait sans un mot | Une page le dit, avec « Reprendre la main » |

Restent dans l'ancien dessin : la page des manettes ouverte pendant une session, et la partie PlayStation.

## App LG

Accueil, connexion, échecs, fin, ajout, rejoindre, compte, bienvenue et jeux et apps sont ceux de Linux au salon, à la télécommande et à la Magic Remote. L'image du lanceur vient de l'app.

### Session (`crystal_session.rs`)

| Avant (`ui/session.rs`, `share.rs`, `lend.rs`, `quality.rs`) | Maintenant |
|---|---|
| Menu en tuiles : Retour, bouton rouge, L1 + R1 + Start + Select, ou Start, Select et B pour un invité sans manettes | La barre du bas. Les mêmes touches l'ouvrent et la ferment. Un avis qui attend une réponse a d'abord le choix ; la touche demandée de nouveau ouvre le menu |
| Reprendre, Se déconnecter, Quitter le partage, Arrêter de regarder | « Reprendre » et la fin de la barre |
| Profils, « prochaine session » pour Auto sans test | « Image ». Le profil choisi est aussi gardé pour l'ordinateur |
| HDR, sa raison quand il ne se peut pas | « Image », « Couleurs ». Sans dalle HDR, la ligne n'existe pas |
| Format, débit, débit adaptatif, définition, fréquence, seulement dans les réglages | Aussi dans « Image », tout de suite. Nouveau : « Alléger l'image », et l'avis du réseau qui ralentit |
| Son : Auto, Stéréo, 5.1 Dolby, 5.1 PCM, Sur l'ordinateur, seulement dans les réglages | Aussi dans « Son », pour la session suivante. Nouveau : « Couper le son ici » |
| Magic Remote en souris, manette en souris, touches d'un PC ou d'un Mac | « Commandes ». Sans le clavier et la souris, un invité ne les voit pas. Nouveau : couper les vibrations |
| Raccourcis, rappel à l'arrivée | La liste, depuis « Commandes » ; le rappel en bas de l'image |
| Manettes branchées, les essayer, indisponibles sur l'ordinateur | « Commandes » ; l'essai a l'ancien dessin pendant une session |
| Statistiques, trajet d'une image, chemin, mode, pertes | « Statistiques », avec les trente dernières secondes ; « Garder à l'écran » |
| Partager : code, QR code, demandes, droits, retirer, nouveau code, arrêter | « Partager » ; une demande a son avis, avec ses réponses |
| Prêter : durée, compte Steam, code, demandes, créneau | « Partager », « Prêter » ; la demande et le créneau ont leur carte sur l'image |
| Enregistrer, le temps, coupé dans Admin | « Partager », « Enregistrer » ; le temps dans la barre et sur l'image |
| Qualité de l'image d'un invité, écran regardé | « Image » |
| Emprunt : prêté par, temps qui reste, rendre, préavis | La barre, sa page de départ, la carte du préavis |
| Mode jeu de la télé, « Ne plus le dire » | Un avis au premier menu ; le bouton est dans « Image » |
| « Autre réseau que celui du test », touche verte | Un avis, avec « Refaire le test » ; la touche verte marche toujours |
| Reconnexion (1/5) | « La connexion s'est interrompue », avec Réessayer et l'accueil |
| Réglages | « Tous les réglages » ouvre l'ancien dessin : le décodeur a l'image |

Nouveau : une session finie d'ailleurs le dit et propose « Reprendre la main » ; une session inactive prévient avant de se fermer.

Tout fermé, rien n'est mis en page, ni dessiné, ni présenté : la vidéo est seule dans son plan. L'app n'est relue que si elle change.

### Réglages, test Auto et manettes (`crystal_settings.rs`, `crystal_pads.rs`)

| Avant (`ui/settings.rs`, `calibration.rs`, `autotest.rs`, `pads.rs`, `log_send.rs`) | Maintenant |
|---|---|
| Profil, « Personnalisé », refaire le test | « Image » ; « Revenir au profil » |
| Définition, fréquence, format, HDR, débit, débit adaptatif, mode jeu, VRR indisponible | « Image » ; le transport aussi |
| Son, sortie 5.1 du téléviseur, 7.1 indisponible | « Son » |
| Manette vue par l'ordinateur, combinaison, Retour, Ctrl agit comme ⌘ | « Commandes » |
| Reconnexion, réveil par le réseau et son adresse, dernière session | « Connexion ». La règle des images (120 Hz, 60 Hz) n'est plus dessinée : médiane et 95 % se lisent |
| Version de la Station, mettre à jour, redémarrer, pourquoi pas d'ici, compte, fiche, retirer | « Mise à jour » ; « Rechercher » demande à la Station de regarder tout de suite |
| QR code d'Admin | « Ouvrir Admin » |
| Langue, revoir l'accueil | « Général » |
| Ce téléviseur, réseau et son plafond, décodeur | La fiche de « Cette télé » |
| Comptes (trois), gérer, se déconnecter, en ajouter, code de l'appareil | « Comptes » |
| Voir les raccourcis, rappel | « Raccourcis » : la liste est dans la page |
| Version, mise à jour, versions proposées | « À propos » ; la version du LG Content Store n'a que la sienne |
| Envoyer le journal | « Cette télé », dans la page ; après un échec, par-dessus l'accueil |
| Réglage du HDR, ses mires, HGIG, retour à l'automatique | « Cette télé », « Image » et la page des manettes. Les mires restent celles du décodeur, en HDR sous l'interface, un palier par cran |
| Test Auto | Tout l'écran ; choisi dans les réglages, dans la page |
| Tester les manettes, gros et petit moteur, gâchettes | La page des manettes. « Vibrer » fait tourner les deux moteurs, ou les gâchettes quand elle en a |

Nouveau, comme sous Linux : les réglages de l'ordinateur que sa Station donne (écrans et son, veille, applications, invités, prêt, enregistrements, canal). Leur lecture et leurs demandes sont communes (`kybernow_ui::computer`, `computer_page`, `computer_core`).

Ce qui ne se montre pas : micro, caméra, stylet, presse-papiers, plusieurs écrans, plusieurs ordinateurs à la fois, PyroWave, texte net, bouton flottant, taper du texte.

L'ancien dessin sert encore pendant une session (réglages, manettes, réglage du HDR, journal) et pour une partie PlayStation.

### Prêt (LG)

Le code : `apps/webos/src/crystal_lend.rs`, d'après celui de Linux.

| Avant (`ui/lend.rs`, `ui/pair.rs`, `ui/home.rs`) | Maintenant |
|---|---|
| Ordinateur d'un ami : état, créneau, Emprunter, Demander, Revenir, Annuler, Retirer | L'accueil ; ce qui dure (préparation, attente, refus, sans réponse) a sa page |
| « Avec un compte d'ami » : Station, identifiant, mot de passe, retenir, pavé des lettres | Le même formulaire, clavier à l'écran ; l'adresse se tape aussi. Un ordinateur ajouté se retient toujours ; « Retenir » reste quand le mot de passe se redemande |
| Lien d'invitation donné au lancement | « {hôte} vous prête son ordinateur », puis le mot de passe |
| « Ajouter {ordinateur} » avec le mot de passe d'une invitation | Sa fenêtre, d'où l'on revient au code |
| Code de prêt dans « Rejoindre avec un code » | Pareil, puis préparation ou attente |
| Connexion et fin d'un emprunt, « Revenir » pendant 15 min | L'arrivée, « Vous avez rendu l'ordinateur », repris, coupé avec le décompte |
| Prêter : seulement depuis le menu de la session | Aussi depuis l'accueil : durée, compte Steam, code, QR code, adresse du client web, annuler. Pas de « Copier le lien » : un téléviseur n'a pas de presse-papiers |
| Demandes et créneaux : seulement en session | Aussi à l'accueil, avec le compte Steam et deux minutes pour répondre |
| Prêté à…, Reprendre, tout de suite | L'accueil, puis la page de la reprise |

Les règles communes y sont, avec leurs essais : l'empreinte avant le mot de passe, un lien qui ne la change jamais, un mot de passe refusé qui ne repart pas, une demande qui reste jusqu'à la réponse de la Station, un emprunt coupé qui se vérifie, le lien d'un code neuf relu toutes les 2 s.

### Consoles PlayStation (LG)

Le code : `apps/webos/src/crystal_ps.rs`, d'après celui de Linux.

| Avant (`ui/consoles.rs`) | Maintenant |
|---|---|
| Console choisie : état, jeu, Jouer, Réveiller, Associer, Réessayer | Sa page, avec sa stèle |
| Puce du compte | Un bouton qui passe au compte suivant |
| Puces « HDR » et « Auto » ou « Personnalisé » | Réglages de la console, « Image » |
| Comptes, renommer, retirer, consoles du réseau | « Comptes et consoles », par la page d'ajout |
| Envoyer à un appareil | Au même endroit, quand il y a un compte (la télé des maquettes ne le montre pas) |
| Recevoir d'un autre appareil, code expiré, nouveau code | Sa feuille, aussi depuis la page de la console. Une association sans compte reprend avec celui qui arrive |
| Identifiant à la main, quel compte, code à 8 chiffres | Les feuilles de l'association, clavier ou pavé à l'écran |
| Associer avec un autre compte | Réglages de la console, « Console » |
| Par adresse | « Comptes et consoles » ou la page d'ajout |
| Connexion, réveil, fin, raison d'un échec | Les étapes de la console, puis sa page |
| Réglages d'une console ; barre, mesures et clavier pendant une partie | L'ancien dessin (`ui/consoles.rs`, `ui/session.rs`) |
