# Si une fonction glisse après la 0.90

Chaque fonction a ses lignes à elle : on les retire sans rien réécrire autour. À jour le 02/01/2027.

## Écran en plus, connexion directe

Les deux sont fusionnées : toutes les apps sauf Windows et le navigateur pour l'écran en plus, toutes les apps pour la connexion directe.

| Où | Écran en plus | Connexion directe |
|---|---|---|
| `CHANGELOG.md` | la puce « Un iPad, un iPhone, un autre Mac… » | la puce « Hors de chez vous, une connexion directe… » |
| `CHANGELOG.en.md` | la puce “An iPad, an iPhone, another Mac…” | la puce “Away from home, a direct connection…” |
| `annonce-discord.md` | « Un écran de plus », “One more display” | « Une connexion directe… », “A direct connection…” |
| Site, guide, `llms.txt` | `ecranEnPlus: false` dans `PRET` (`site-src/adresses.mjs`), puis `node site-src/generer.mjs` | `connexionDirecte: false`, au même endroit |

Les fiches des boutiques n'en parlent pas.

## Attendu, pas encore écrit dans les notes

« Continuer sur… », « Reprendre ici », l'écran en plus sous Windows, et sur Android les consoles agrandies, l'avis en données mobiles et « Titres trouvés ». Leurs lignes sont prêtes dans [site-src/a-venir/textes.md](../../site-src/a-venir/textes.md), et n'entrent dans les notes qu'une fois chaque lot fusionné : si l'un glisse, rien n'est à retirer.

## Fusionné, pas encore essayé pour de vrai

Les notes le disent à chaque fois. Si un essai échoue, retirer la ligne.

| Fonction | Où |
|---|---|
| L'image entière dans Edge sous Windows | puce « Navigateur » |
| Écran en plus sous KDE, sur Android, Apple TV, Android TV, télé LG, Steam Deck et Raspberry Pi | sa puce et `plusieurs-ecrans-et-ordinateurs.md` : retirer l'appareil de la liste ; annonce ; `llms.txt` |
| « Je ne suis pas devant l'ordinateur » sur Steam Deck et télé LG | puce « Ajouter un ordinateur par code », `link-linux-steam-deck.md`, `televiseur-lg.md`, tableau de `connecter-un-appareil.md` |
| Agrandissement d'une console sous Linux | puce « Consoles PlayStation », `playstation.md` |
| Nouveautés de session sur Android (son coupé ici, vibrations, image allégée, autres ordinateurs, tous les réglages) | puce « Android et Android TV », `android.md` |
| Vibrations fines et haut-parleur de la DualSense | puce « Votre DualSense », annonce, `clavier-et-raccourcis.md`, `installer-station-linux.md` |
| Recherche : l'ordinateur d'un ami | puces « Windows » et « Linux », `link-windows.md`, `link-linux-steam-deck.md` |
| DualSense dans un jeu | puce « Votre DualSense », annonce |
| Agrandissement sur iPhone, iPad, Android, Windows, Linux | les quatre puces, `profils-et-qualite.md` |
| Nouveaux écrans de l'Apple TV | puce « Apple TV », `apple-tv.md` |
| Station sans carte graphique | sa puce |
| KDE au-delà de 60 images par seconde, cartes Intel | puce « Station Linux » |
| Connexion directe sur de vraies box | sa puce |
