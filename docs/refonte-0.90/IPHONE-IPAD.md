# Link pour iPhone et iPad : du dessin au code

Suivi du lot, étape par étape. Maquettes : scènes `phone`, `bienvenue`, `ajouter`, `compte`, `pret`, `phoneset`, `session` (téléphone, téléphone debout, tablette). Règles : [link-ui.md](../link-ui.md), « Version 0.90 ».

## Où est quoi

| Fichier (`apps/ios/KyberNowIOS/Cristal`) | Contenu |
|---|---|
| `Layout.swift` | Quatre formes d'écran, chacune sur sa taille de référence : téléphone (390 × 844), téléphone couché (844 × 390), iPad couché (1180 × 820), iPad debout (820 × 1180). Une fenêtre étroite d'iPad, ou un très grand texte, prend la forme du téléphone |
| `Stage.swift` | La scène de l'app : la session dessous, le bloc de cristal, la page. Le bloc naît avec l'app |
| `HomeBoard.swift` | Ce que montre l'accueil : ordinateurs, ordinateurs d'amis, consoles, trouvailles du réseau |
| `HomePhone.swift`, `HomeTablet.swift` | Les accueils |
| `Pages.swift` | Étapes de connexion, échecs, mot de passe changé, Station réinstallée, accueil sans ordinateur |
| `Panels.swift` | Feuilles, menus de l'iPad, avis |
| `Modele.swift` | Le modèle iOS sous les noms que lisent les vues du Mac |
| `VitrineTouch.swift` | La vitrine du banc, en Debug seulement |

Les pièces de l'accueil et de la connexion du Mac (`apps/macos/KyberNow/Cristal`) sont compilées dans l'app iOS : une seule écriture. Ce qui n'est qu'au Mac y est sous `#if os(macOS)`. Ce qui n'est pas encore écrit est éteint à un seul endroit, `Available.swift`.

## Où est passé chaque élément de l'accueil actuel

| Aujourd'hui | Maintenant |
|---|---|
| Dernière image en plein écran | derrière le bloc, et dans son cristal |
| État, nom, système, origine du compte | sous le bloc |
| Écran que la session demandera | iPad : sous le nom. Téléphone : dans « Votre ordinateur », comme sur la maquette |
| « Se connecter », « Regarder », « Réveiller », « Réessayer », « Reprendre l'ordinateur » | le bouton principal |
| *Nouveau* : jeux et apps de l'ordinateur | la rangée sous l'ordinateur ; « Tout voir » avec recherche et origines. Un titre ouvre la session et se lance ; ordinateur éteint, il est réveillé d'abord ([titres.md](../titres.md)). Sans titres (Station d'avant, titres coupés), le bloc prend la place |
| Profils | au téléphone au-dessus des boutons ; sur iPad dessous. Couché avec les titres : dans « Votre ordinateur » |
| Puce « HDR » | dans « Votre ordinateur », Image |
| Phrase du profil | dans « Votre ordinateur », Image : ces maquettes ne la montrent pas |
| Rangée « Vos ordinateurs » | au téléphone, on glisse le bloc, ou l'on touche son voisin ; sur iPad, en bas |
| Appui long : se connecter, regarder, réglages, retirer | iPad : appui long sur un ordinateur du bas. Téléphone : appui long sur le bloc |
| Ordinateurs et consoles trouvés sur le réseau | après les siens, avec « Ajouter » ou « Associer » |
| Ordinateurs d'amis, consoles | dans la même suite |
| Choix du compte d'une console, HDR, Auto ou Personnalisé | le compte à l'accueil ; le reste dans ses réglages |
| Boutons QR code, +, « Rejoindre avec un code » | en bas au téléphone ; « Ajouter ou rejoindre » sur iPad et couché |
| Compte : se connecter, changer, gérer, se déconnecter | en haut ; feuille au téléphone, menu sur iPad |
| Réglages de l'app | en haut |
| Carte du compte, bandeau après un appairage, mise à jour de la Station | le bandeau sous l'ordinateur ; sur iPad, la carte du compte est au bout de la rangée |
| Question des données mobiles, retirer, se déconnecter du compte | dialogues du système, inchangés |
| Clavier de l'iPad : Entrée, ⌘, ⌘N, flèches | inchangés |
| Lancement animé de 2,4 s | 640 ms : le bloc éteint de l'image fixe s'allume et rejoint sa place, puis l'accueil ([DEMARRAGE.md](DEMARRAGE.md)). Coupé avec « Réduire les animations » |

## Connexion et fin

| Aujourd'hui | Maintenant |
|---|---|
| Deux moitiés de l'accueil qui s'écartent, attente de 0,9 s | le bloc s'ouvre dès que la première image est vraiment affichée, sans délai ajouté |
| Étapes sur une carte | trois lignes, la lumière dans celle en cours et dans le bloc |
| Écran d'échec, « Retour » | ce qui ne va pas, quoi vérifier, « Réessayer », « Réveiller », « Entrer le mot de passe », « Envoyer le journal » |
| iPhone toujours couché en session | comme on le tient ; couché dès que la manette à l'écran est affichée |

## En session

| Aujourd'hui | Maintenant |
|---|---|
| Barre en haut, menu « Session » | la poignée au bord droit, puis le tiroir : couché à droite, debout en bas, en carte sur iPad |
| Panneau des statistiques | « État » dans le tiroir ; « Garder à l'écran » pose trois mesures en bas à droite |
| Partager, prêter, enregistrer | « Partager », trois onglets |
| Clavier, touches de l'ordinateur, manette à l'écran | la poignée ouvre le clavier ou referme la manette ; le reste dans « Commandes » |
| Avis en capsules | un seul à la fois, en haut de l'image |
| Clavier de chiffres d'iOS sur un code PIN | un pavé dessiné par l'app : chiffres, Effacer, Valider, « Clavier complet » |
| *Nouveau* : « Vous êtes toujours là ? » | l'avis des sessions oubliées. L'app en arrière-plan, rien ne peut prévenir : la session n'est pas fermée |
| Glisser du bord haut, trois doigts, L1 + R1 + Start + Select, ⌃⌥⌘ | inchangés : ils ouvrent le tiroir |

## Où est passé chaque réglage

« Votre ordinateur » s'ouvre par-dessus l'accueil ou la session. Au téléphone, une liste de rubriques puis une page ; sur un iPad large, le menu à gauche. Les pages sont celles du Mac (`Reglages*.swift`), en une colonne au téléphone (`\.rgPhone`).

| Aujourd'hui | Maintenant |
|---|---|
| Profil | Image, en haut |
| Définition, fréquence, écran virtuel, format, texte net, HDR, débit, débit adaptatif, affichage des images, dernière image | Image |
| Son, audio spatial, son en retard, micro, définition de la caméra | Son, micro et caméra |
| Toucher, vitesse du pointeur, clavier tout seul, souris, stylet (iPad), manette à l'écran, manette vue par l'ordinateur, vibrations, combinaison, ⌘ en Ctrl, presse-papiers | Commandes. « ⌘ en Ctrl » : iPad, ou iPhone avec un clavier branché |
| Transport de l'image | Image |
| Reconnexion automatique | Connexion |
| Réveil par le réseau | Veille et réveil |
| Dernière session | Connexion |
| Système, carte graphique, adresse, empreinte, certificat à comparer | la fiche de l'ordinateur |
| Version de la Station, redémarrer, mettre à jour | Mise à jour |
| Ouvrir Admin | en bas de la liste |
| Compte de la Station, mot de passe refusé, retirer | la fiche |
| *Nouveau* : réglages de l'ordinateur (écrans, veille, applications, invités, prêt, enregistrements, canal) | leurs rubriques, pour un appareil de confiance ([droits.md](../droits.md)) |

| Réglages de l'app aujourd'hui | Maintenant |
|---|---|
| Comptes, autre relais, réglages synchronisés, code de l'appareil, iCloud | Comptes |
| Revoir l'accueil, langue, données mobiles, disposition du clavier, clavier Apple ISO | Général ; *nouveau* : clair, sombre ou comme le système |
| Écran, décodage, sortie du son, réseau, réglage du HDR, micro, écho | Cet iPhone, Cet iPad ; *nouveau* : essayer sa manette |
| Liste des raccourcis, rappel à chaque session | Raccourcis |
| Comptes et consoles PlayStation | PlayStation |
| Version, journal | À propos ; *nouveau* : licences |

Le canal des versions et la mise à jour de l'app restent au Mac : sur iPhone et iPad, elle vient de l'App Store ou de la source d'installation.

## Premiers pas, ajout, prêt, consoles

Les parcours, leurs textes et leurs règles sont ceux du Mac (`Parcours*.swift`, `Pret*.swift`, `Console*.swift`). `TouchJourney.swift` les pose sur la scène de l'iPhone et de l'iPad ; une fenêtre du Mac devient une feuille au téléphone.

| Aujourd'hui | Maintenant |
|---|---|
| Fiche d'ajout à onglets (réseau, code, lien, adresse, iCloud, PlayStation) | une liste de ce qui est sur le réseau, puis « Un lien », « Une adresse » ; le code ne part qu'à l'ordinateur choisi |
| Scanner un QR code | en bas au téléphone, ou depuis la liste ; ouvre l'ajout, l'invitation ou le prêt selon le code |
| Rejoindre avec un code | sa page, avec l'attente et la réponse de l'hôte |
| Compte KyberNow, autre relais, accès demandé | leurs pages, à la place de l'accueil |
| Carte d'un ordinateur prêté | sa page à l'accueil : disponible, occupé, prêté, verrouillé, éteint, et le créneau |
| Attente de l'hôte, refus, sans réponse | à côté du bloc, dans la session |
| Fin d'un prêt | plein cadre, sur la dernière image |
| Prêter : code, demande, préavis | la fenêtre « Prêter » ; la demande et le préavis se posent sur l'image pendant une session |
| Console à associer, comptes, envoyer, recevoir | leurs feuilles, depuis la console, l'ajout ou les réglages de l'app |
| Réglages d'une console | une page : image, clavier et souris (iPad), manette, console |
| Partie : barre, statistiques, champ du clavier | la poignée et le tiroir d'une session ; la connexion et l'échec à côté de la stèle |
| Partie toujours couchée sur iPhone | comme on le tient ; couché dès que la manette à l'écran est affichée |

Pas encore : l'essai de la manette d'une console et l'écran en plus sont dessinés, et resteront hors de l'app jusqu'à leur fonction (`Available.swift`).
