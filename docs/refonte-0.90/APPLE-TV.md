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
| `Question.swift` | Les questions avant de retirer, se déconnecter ou interrompre |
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

## Étapes

1. Socle, accueil, connexion, plongée, fins de session, vitrine.
2. Session : menu, barre, panneaux, avis, statistiques, manettes.
3. Réglages, recherche, test Auto, manettes, journal.
4. Premiers pas, ajout, compte, rejoindre, regarder, emprunter, consoles.
5. Démarrage, icône en couches, Top Shelf.

Les écrans des étapes suivantes gardent leur dessin d'avant et s'ouvrent depuis le nouvel accueil.
