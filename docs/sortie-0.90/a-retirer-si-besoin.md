# Si une fonction glisse après la 0.90

Chaque fonction a ses lignes à elle : on les retire sans rien réécrire autour.

## Écran en plus, connexion directe

| Où | Écran en plus | Connexion directe |
|---|---|---|
| `CHANGELOG.md` | la puce « Un iPad, un iPhone ou un autre Mac… » | la puce « Hors de chez vous, une connexion directe… » |
| `CHANGELOG.en.md` | la puce “An iPad, an iPhone or another Mac…” | la puce “Away from home, a direct connection…” |
| `annonce-discord.md` | « Un écran de plus », “One more display” | « Une connexion directe… », “A direct connection…” |
| Site, guide, `llms.txt` | `ecranEnPlus: false` dans `PRET` (`site-src/adresses.mjs`), puis `node site-src/generer.mjs` | `connexionDirecte: false`, au même endroit |

Les fiches des boutiques n'en parlent pas.

## Écrit d'après des PR encore ouvertes le 01/01/2027

Si l'une n'entre pas, retirer ce qu'elle apporte, en français et en anglais.

| PR | Ce qui en dépend |
|---|---|
| 178, app LG | « Une nouvelle interface » et « Tous les réglages » (dire que LG garde l'ancien dessin), la puce « Téléviseurs LG », les fiches LG, `televiseur-lg.md` |
| 175, Apple TV | « Une nouvelle barre de session », dans la puce « Apple TV » |
| 146, Windows | Windows dans « L'écran de l'ordinateur suit votre fenêtre » ; « Les avis de session… » dans la puce « Windows » |
| 147 et 180, sons | « De petits sons » : ajouter Windows, ou Linux et LG, aux exceptions |
| 148, Windows | Windows dans `clavier-et-raccourcis.md`, « La manette vue par les jeux » |
| 154 et 168 | « Un appui de trop… » : n'écrire que Android, iPhone et iPad |
| 169, fusionnée | rien ; l'image entière dans Edge reste à confirmer sous Windows |
| 171, navigateur | « Définition », dans la puce « Navigateur » |
| 176, Station Linux | KDE, souris masquée et cartes Intel, dans la puce « Station Linux », avec le merci à apierrr |
