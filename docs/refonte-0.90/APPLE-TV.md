# Link pour Apple TV : du dessin au code

Suivi du lot, étape par étape. Maquettes : scènes `tv`, `session` (télé), `tvset`, `bienvenue`, `ajouter`, `compte`, `pret`, `manettes`, `console`, `demarrage` (télé). Règles : [link-ui.md](../link-ui.md), « Version 0.90 ».

## Où est quoi

| Fichier (`apps/tvos/KyberNowTV/Cristal`) | Contenu |
|---|---|
| `Item.swift` | Les commandes de la télé et leur focus, la légende des touches |
| `Stage.swift` | La scène : la session dessous, le bloc de cristal, la page |
| `Home.swift` | L'accueil : en-tête, ordinateur choisi, bandeau, autres ordinateurs |
| `TitlesTV.swift` | La rangée des titres, « Tout voir », le champ de saisie |
| `Pages.swift` | Étapes, échecs, mot de passe changé, Station réinstallée, sans ordinateur, avis |
| `ParcoursTV.swift` | Ajouter, rejoindre, connecter un compte : les pages du parcours commun (`ParcoursModel.swift`) |
| `PretTV.swift` | L'ordinateur d'un ami : ses états, l'attente, la fin d'un prêt, et les fenêtres (lien, compte, invitation, mot de passe) |
| `ComptesTV.swift` | Les comptes, et la page de chacun |
| `BienvenueTV.swift` | Les trois pages du premier lancement |
| `ConsolesTV.swift` | Associer une console, ses comptes, recevoir et envoyer (`ConsoleModele.swift`) |
| `Question.swift` | Les questions avant de retirer, se déconnecter ou interrompre |
| `SessionBarTV.swift` | La barre de session, en bas, et l'aide sous elle |
| `SessionBoardTV.swift` | Ce qui se pose sur l'image : barre, panneau, avis, coupure, inactivité, et le focus entre eux |
| `SessionDeskTV.swift` | Ce que disent Son et Commandes, les avis, la sortie du son |
| `VitrineSessionTV.swift` | La vitrine de la session, en Debug seulement |
| `Modele.swift` | Le modèle de l'app sous les noms que lisent les vues communes |
| `VitrineTV.swift` | La vitrine du banc, en Debug seulement |

L'état d'un ordinateur (`HomeHero`), la suite des ordinateurs (`HomeBoard`), les étapes, les échecs, les jaquettes et le bloc sont ceux du Mac et de l'iPhone. Le dessin de la télé est à part : ses commandes sont plus grandes et ont le focus.

## Où est passé chaque élément de l'accueil

| Avant | Maintenant |
|---|---|
| Dernière image en plein écran | derrière le bloc, et dans son cristal |
| État, nom, système, origine du compte | à droite du bloc |
| Écran que la session demandera, puce « HDR » | dans « Votre ordinateur » : la maquette ne les montre pas |
| « Se connecter », « Réveiller », « Réessayer », « Reprendre l'ordinateur », « Emprunter » | le bouton principal |
| « Regarder » | à côté, quand le compte a les deux droits |
| « Réglages » | « Votre ordinateur » |
| Profils, « Personnalisé » | sous les boutons ; « Personnalisé » n'apparaît que s'il est en place |
| Choix du compte d'une console | à la place des profils |
| Mise à jour de la Station, compte après un ajout, carte du compte | un bandeau sous les profils, un seul à la fois |
| Quatre ordinateurs au plus | tous, en bas, avec ceux des amis, les consoles et les trouvailles du réseau |
| Retirer, régler un autre ordinateur | OK maintenu sur lui |
| « 2 manettes » | en bas ; le test des manettes reste dans les réglages de l'app |
| Compte, réglages de l'app, ajouter, rejoindre | en haut |
| *Nouveau* : jeux et apps | la rangée, et « Tout voir » avec recherche et origines |

## Où est passé chaque élément du menu de session

Les panneaux sont ceux du Mac et de l'iPhone (`SessionPanels.swift`, `SessionFigures.swift`, `SessionSharing.swift`), avec les cotes de la télé (`SessionSizes.tele`). Ce qu'ils disent et changent est commun avec l'iPhone (`SessionTouchDesk.swift`), sauf Son et Commandes.

| Avant | Maintenant |
|---|---|
| Trois rubriques en colonnes sur l'image assombrie | une barre en bas, l'image reste entière et nette |
| « En session depuis », « Par le relais », « Prêté par… » | sous le nom, à gauche de la barre ; la durée n'y est plus |
| Mesures en haut à droite | l'état, dans la barre ; le détail dans Statistiques, qu'on peut garder à l'écran |
| « Reprendre » | en tête des commandes, avec le focus |
| Raccourcis, Taper du texte | en bas de Commandes |
| Manettes | dans Commandes, dépliées ; « Essayer les manettes » ouvre leur page |
| Pavé en souris, manette en souris | dans Commandes, avec les vibrations |
| Son, sa sortie et son retard | dans Son, avec la sortie à changer et l'avertissement |
| Caméra | dans Son |
| HDR | dans Image, Couleurs |
| « Passer en HEVC », « Refaire le test » | en tête d'Image, quand ils servent |
| « Remettre 2560 × 1440 » | dans l'ordinateur, et sur l'avis |
| Qualité de l'image, écran regardé | dans Image, pour un invité |
| Partager, Prêter, Enregistrer | les trois onglets de Partager ; l'enregistrement en cours s'arrête aussi dans la barre |
| Reconnexion : un mot en haut | l'image se fend, « Réessayer » ou « Se déconnecter » |
| Rappel « Retour… : menu » après chaque fermeture | retiré : l'avis d'arrivée le dit déjà |
| *Nouveau* | touches de l'ordinateur, autres ordinateurs, « Tous les réglages » en session, couper le son ici, « Vous êtes toujours là ? » |

**Le focus.** Sur une commande de la barre, son panneau s'ouvre. Vers le haut, ou OK, on y entre ; tout en bas, on revient sur sa commande, jamais sur une voisine. Retour remonte d'un niveau. L1 + R1 + Start + Select ferme tout, d'où que l'on soit. Quand une commande disparaît sous le focus (« Créer un code »), il reste dans le panneau. Une commande éteinte garde le focus et ne fait rien (`knDisabled`).

**Le retard.** Menu fermé et sans avis, rien n'est au-dessus de l'image : elle va droit au téléviseur. Les témoins (enregistrement, caméra) sont tracés dans l'image.

## Où est passé chaque réglage

Une liste à gauche, l'aperçu et l'explication à droite. OK ou droite avance, Retour ou gauche remonte d'un niveau, le focus revient d'où il est parti.

| Avant | Maintenant |
|---|---|
| Profil, en haut à droite | première ligne d'Image ; Auto se teste sur place, « Refaire le test » dessous |
| Image : définition, fréquence, écran virtuel, débit, format, 4:4:4, HDR | Image ; 4:4:4 et HDR sont dans Couleurs ; les tailles se choisissent par leur nom |
| Réglage du HDR | réglages de l'app, Cette télé, et la page des manettes ; la mire est au-dessus du panneau, et une page dit à la fin ce qui est réglé |
| Test des manettes | réglages de l'app, Cette télé ; l'essai a sa page, où la manette ne pilote plus l'app : Rond ou B tenu une seconde pour finir, ou Retour sur la télécommande |
| *Nouveau* | un stick qui bouge tout seul se voit, se mesure en deux secondes et se corrige |
| Bouton Guide, « Système » | plus proposé ; qui l'avait choisi le garde |
| Test du profil Auto, depuis l'accueil | une page : les cinq étapes à gauche, les réglages proposés à droite |
| Garder la dernière image, caler le téléviseur | Image |
| Son, audio spatial, son en retard | Son et caméra |
| Définition de la caméra | Son et caméra, si l'ordinateur sait la recevoir |
| Commandes | Commandes |
| Réseau : transport, reconnexion | Image (« Quand une image se perd »), Connexion |
| Réveil par le réseau, lien de l'Apple TV | la fiche de l'ordinateur ; un débit trop haut en Wi-Fi est dit sur Débit |
| Statistiques : dernière session, système, adresse, empreinte | la fiche de l'ordinateur ; le détail d'une session est dans la barre |
| Station : version, mise à jour, redémarrage | Mise à jour |
| QR code d'Admin, compte, mot de passe, retirer | la fiche de l'ordinateur |
| Réglages de l'app | cinq rubriques ; le journal dit ce qu'il contient avant de partir |
| *Nouveau* | Écrans et son, Veille et réveil, Applications, Invités, Prêt, Enregistrements, avec un appareil de confiance |

## Où est passé chaque élément de l'ajout

| Avant | Maintenant |
|---|---|
| Cinq volets : Mac, réseau, code, adresse, PlayStation | une liste : les ordinateurs vus, puis l'adresse, le compte, rejoindre, l'ami, la console |
| « Depuis votre Mac » (iCloud) | en tête de la liste, quand ils n'arrivent pas tout seuls |
| Ordinateur du réseau, puis son compte | le code d'abord ; « Je ne suis pas devant l'ordinateur » mène à l'empreinte, puis au mot de passe |
| Empreinte lue sous le champ du mot de passe | une page à elle, avant que rien ne parte |
| QR code d'Admin à côté du code | dans les réglages, fiche de l'ordinateur |
| Écran du code et du prénom | « Rejoindre avec un code », le pavé à gauche |
| Code du compte, « Un autre relais » | deux pages du même parcours |
| « Comptes » des réglages | une liste ; chaque compte a sa page, avec son QR code |
| Écran du compte d'ami, mot de passe d'un prêt | deux fenêtres sur l'accueil |
| Onglet « PlayStation » | « Comptes et consoles » ; « Recevoir » est aussi en haut de l'accueil d'une console, « Envoyer » dans ses réglages |
| Accueil du premier lancement | trois pages ; Retour revient d'une page au lieu de tout fermer |
| Fin d'un prêt à côté du bloc | sur la dernière image, avec le temps qui reste pour revenir |
| *Nouveau* | « Réessayer » et « Retirer » sur l'ordinateur d'un ami, même quand il ne se prête pas |

Le clavier de tvOS fermé, le focus revient au champ où l'on écrivait. Sous une fenêtre, la page ne réclame plus le focus. La liste d'ajout défile avec lui. Retour remonte toujours d'un niveau, même quand la page ne le montre pas. Ce qui arrive tout seul (une empreinte, un ordinateur, le dernier chiffre d'un code) ne prend aucun appui pendant une demi-seconde.

## Une partie sur une console

| Avant | Maintenant |
|---|---|
| Le passage et sa carte d'étapes | la stèle et ses deux étapes, comme un ordinateur |
| Menu en tuiles | la barre : Statistiques, Reprendre, Image, Son, Commandes, Mettre en veille, Se déconnecter |
| Statistiques en haut du menu | le panneau Statistiques, avec « Garder à l'écran » |
| « Couper le son » | Son |
| « Manettes », « Raccourcis », « Réglages de {nom} » | dans Commandes, où vibrations et gâchettes se règlent aussi |
| Réglages de la console | la même page que ceux d'un ordinateur : Image, Manette, Console |
| Partie arrêtée : la raison et « Fermer » | l'image se fend : « Fermer » ou « Réessayer » |
| Contenu protégé : une capsule | la phrase, seule au milieu |

Pendant une partie, les réglages ne montrent pas ce qui la quitterait : associer, envoyer, retirer. Un lien ouvert d'ailleurs n'y change rien. Une console qui ne reconnaît plus l'appareil propose « Associer » au lieu de « Réessayer », et celle qui ne se réveille pas en une minute le dit à l'accueil.

## Un écran de plus

| Moment | Où |
|---|---|
| Proposer cette télé | « Écran », en haut de l'accueil ; montré seulement si un ordinateur en ligne sait le faire |
| Demande reçue | une fenêtre, sur l'accueil ou dans les réglages ; le focus sur « Accepter une fois », Retour refuse. Elle attend la fin d'une saisie, d'une question ou du test Auto |
| Préparation | « Préparation de l'écran » et « Annuler », puis les trois étapes, le bloc au bord par où l'image entre ; « Annuler » |
| Pendant | l'image seule. OK, Retour, lecture ou une touche de manette montre « Écran de droite de… » et « Arrêter » ; OK arrête, pas pendant la première demi-seconde ; Retour cache, comme quatre secondes sans geste |
| Une session commence, l'ordinateur y met fin | un mot, le bloc se referme au bord, et l'accueil le dit |
| Liaison perdue | la fenêtre de la session coupée, avec « Arrêter » |
| En session | « Ajouter un écran » dans le panneau de l'ordinateur ; la demande d'un autre appareil, dans un avis |
| Appareils acceptés | réglages de l'app, Cette télé |

**Les règles**, chacune avec son essai (`DisplayTests` ; l'attente et les accords, `apps/macos/tests/near`). Le Mac, l'iPhone et l'iPad suivent les mêmes (`docs/link-ui.md`, « Un appareil comme écran de plus » ; `apps/macos/tests/near-regles`) :

1. Ce qui arrive sous un appui déjà parti ne le prend pas : « Arrêter », et la demande d'un autre appareil en session. Entrée, tapée au clavier, va à l'ordinateur sans rien arrêter.
2. App en arrière-plan : la télé ne se propose plus, l'écran en cours s'arrête, celui qui se préparait ne s'ouvre pas.
3. « Toujours accepter » se confirme une fois arrivé à l'ordinateur, avec son nom et celui de l'appareil qui demandait.
4. L'attente se voit et s'annule, et l'ordinateur l'apprend : une réponse tardive n'ouvre rien. Refusée, elle le dit. L'ordinateur se tait : 60 s au plus. Une lecture ratée n'annule rien.
5. Rien ne part à l'ordinateur avant la première image, ni quand l'écran se retire, même si l'image arrive à ce moment-là.
6. La réponse porte le numéro de la demande : elle ne vaut pas pour celle qui l'aurait remplacée.
7. Retirer un ordinateur efface ses accords. Ceux d'un ordinateur éteint se voient et se retirent, même au-delà de seize.

Ni son, ni manette, ni HDR sur cet écran. Une souris et un clavier branchés à l'Apple TV y servent. Les gestes sont ceux d'Android TV et des téléviseurs LG.

## Continuer sur un autre appareil

Le contrat est dans [envoyer.md](../envoyer.md), les règles communes dans `docs/link-ui.md` (« Continuer sur un autre appareil »). Seule la session passe ; l'image en direct viendra avec son lot, et rien ne l'annonce ici.

| Moment | Où |
|---|---|
| L'envoyer | « Continuer sur… », « Choisir », dans le panneau de l'ordinateur ; puis les appareils prêts, le focus sur le premier libre, sinon sur « Annuler ». Acceptée, le menu se referme : l'image entière, et l'avis « … prend la suite » |
| On la demande ici | la fenêtre des demandes, sur l'accueil, dans les réglages et sur la page d'un départ ; ce qui s'arrêtera en couleur d'avertissement ; le focus sur « Accepter une fois », Retour refuse |
| On la demande pendant la session | un avis, qui ne prend pas le focus : ses trois réponses s'atteignent par le menu, vers le haut. Répondu, il rend le focus à « Reprendre » |
| Elle arrive | une connexion ordinaire ; les fenêtres ouvertes et le test Auto laissent la place |
| Un autre appareil est en session | à l'accueil, « En session sur… » sous le nom ; « Reprendre ici », puis « Reprendre la main » |
| Elle part | le bloc se referme, « La session continue sur… », le focus sur « Reprendre ici » ; l'autre ne répond plus : « Reprendre la main », au même endroit |
| Elle n'est pas venue | « La session n'est pas passée ici », pourquoi, et « Reprendre la main » |

**Les règles**, chacune avec son essai (`PassageTests`) :

1. Une question qui arrive sous un appui déjà parti ne le prend pas.
2. « Reprendre ici » qui apparaît à l'accueil passe devant et prend le focus que « Se connecter » avait : un appui parti pour se connecter ne prend pas la main à l'autre appareil. Le focus posé ailleurs ne bouge pas.
3. Quand un bouton change de sens sans changer de place, il attend une demi-seconde.
4. Refusée, annulée ou restée sans personne, la demande laisse le focus à la commande d'où elle part.
5. Après un départ, la télé reçoit de nouveau : la question se pose sur la page du départ.

## Le départ

L'image fixe est celle du système (`LaunchBlock`). L'app la reprend au même endroit : 640 ms jusqu'à l'accueil, 560 ms sans ordinateur, rien avec « Réduire les animations ». Demandée depuis une carte du Top Shelf, la connexion garde le bloc au centre, ses étapes dessous ; « Annuler » reste à l'écran, en haut à gauche, pour que le focus se voie. Un ordinateur prêté ne se connecte pas : l'accueil s'ouvre sur lui et dit à qui. Pas d'écran de démarrage lent : les ordinateurs se lisent avant la première image.

**Textes agrandis.** Une page grandit tout ensemble. Le bloc rétrécit pour laisser sa place au texte, et une page trop haute rend juste ce qu'il faut pour tenir. « Rejoindre avec un code » et la page du compte de la bienvenue, déjà pleines, gardent leur taille.

**Pas sur l'Apple TV.** Les sons de l'interface n'y sont pas encore. L'agrandissement attend une mesure : le téléviseur agrandit déjà l'image.

## Étapes

1. Socle, accueil, connexion, plongée, fins de session, vitrine.
2. Session : menu, barre, panneaux, avis, statistiques, manettes.
3. Réglages, recherche, test Auto, manettes, journal.
4. Premiers pas, ajout, compte, rejoindre, regarder, emprunter, consoles.
5. Démarrage, icône en couches, Top Shelf.
