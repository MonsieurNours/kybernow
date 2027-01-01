# Mettre le guide à jour pour la 0.90

But : chaque article décrit la version 0.90 telle qu'on la voit à l'écran, en français et en anglais. On corrige ce qui a changé, on ne réécrit pas ce qui reste vrai. Ton et format : [BRIEF.md](BRIEF.md), [docs/ton-du-site.md](../../docs/ton-du-site.md). Anglais : [TRADUCTION.md](TRADUCTION.md).

## Où sont les faits
- **Libellés de la 0.90** : `apps/core/src/i18n/ecrans/*.{fr,en}.json` (admin, link, settings, session, installer, system, relay, games, linkos, guide). Un libellé cité entre « » doit s'y trouver mot pour mot, dans les deux langues. `grep` avant d'écrire.
- **Règles** : `docs/link-ui.md`, « Version 0.90 (Cristal) » (elle l'emporte sur le reste du document), `docs/refonte-0.90/REGLAGES.md` (où est chaque réglage), `docs/refonte-0.90/SESSION.md`, `SYSTEME.md`, `docs/droits.md`, et le document du sujet dans `docs/`.
- **Nouveautés fusionnées** : `CHANGELOG.md` et `CHANGELOG.en.md`, section 0.90.0, et `docs/archives/changelog-0.90-detail.md`.

## Ce qui a changé partout
| Avant | 0.90 |
|---|---|
| Admin : espaces « Vue d'ensemble », « Appareils Link », « Système »… | Accueil, Accès, Réseau, Sécurité, Dépannage. Écrans, son, applications, prêt, invités, enregistrements et mise à jour se règlent dans Link, réglages de l'ordinateur, sur un appareil de confiance |
| Admin › Appareils Link › « Ajouter un appareil » | Admin › Accès › « Ajouter un appareil » |
| Admin › Appareils Link › « Hors de chez vous » | Admin › Réseau › « Accès hors de chez vous » |
| Barre de session avec « Plus » | Ordinateur, État, Image, Son, Commandes, Partager, micro, caméra, plein écran, Se déconnecter ; chaque groupe ouvre un panneau |
| Télés : menus en tuiles ou en colonnes | la même barre, en bas de l'image ; L1 + R1 + Start + Select l'ouvre et la ferme |
| Téléphone, tablette | une poignée au bord droit, un tiroir ; une feuille par le bas, téléphone debout |
| Réglages de l'ordinateur | rangés par lieu : cet appareil (Image ; Son, micro et caméra ; Commandes ; Connexion), l'ordinateur (Écrans et son ; Veille et réveil ; Applications ; Invités ; Prêt ; Enregistrements ; Mise à jour) |

## À ne pas écrire
- **Rien sur** : la connexion directe hors de chez soi, un appareil qui sert d'écran en plus, l'envoi de fichiers, de liens ou de texte entre appareils, le pilote DualSense complet (gâchettes adaptatives face à un ordinateur). Ces quatre fonctions ne sont pas prêtes, même si des textes existent dans les catalogues. Le presse-papiers partagé et la DualSense face à une PlayStation, eux, existent déjà.
- Jamais « bêta » pour la Station Mac. Jamais « pas encore essayé ». Aucun chiffre, prérequis ou nom de fichier qui ne soit pas déjà dans l'article ou dans une source.
- L'App Store : « l'app est sur l'App Store », comme aujourd'hui.
- Aucun nom, adresse ou machine réelle : les exemples sont Camille, Sam, Léa, « PC du bureau ».

## Format
- Les en-têtes ne changent pas, sauf une description devenue fausse. N'ajoutez pas de fichier.
- Restez court : si un écran s'est simplifié, l'article raccourcit.
- **Captures** : un commentaire `<!-- capture : écran | légende -->` pose l'image d'un écran du banc à cet endroit. `écran` est un identifiant de `tests/maquettes/catalogue/*.json` (préfixe = nom du fichier : `admin.reseau`, `link.accueil`, `phone.accueil`, `tv.accueil`…) ; vérifiez qu'il existe avec `node tests/maquettes/banc.mjs liste | grep …`. Remplacez les anciens commentaires de capture par ce format quand un écran correspond, supprimez-les sinon. Deux par article au plus, là où l'image aide vraiment. Mêmes écrans en français et en anglais ; légende traduite, une phrase courte et utile.
- Liens internes : `/guide/<slug français>/`, dans les deux langues.

## Méthode
Lisez l'article français, corrigez-le, puis reportez exactement les mêmes changements dans l'anglais. Ne lancez ni compilation, ni Chrome, ni banc d'images : le Mac est très chargé. Ne touchez à aucun autre fichier. Ne faites aucun commit.
