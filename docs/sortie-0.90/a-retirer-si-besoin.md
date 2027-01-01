# Si une fonction glisse après la 0.90

Chaque fonction a ses lignes à elle : on les retire sans rien réécrire autour.

## Écran en plus, connexion directe

| Où | Écran en plus | Connexion directe |
|---|---|---|
| `CHANGELOG.md` | la puce « Un iPad, un iPhone ou un autre Mac… » | la puce « Hors de chez vous, une connexion directe… » |
| `CHANGELOG.en.md` | la puce “An iPad, an iPhone or another Mac…” | la puce “Away from home, a direct connection…” |
| `annonce-discord.md` | « Un écran de plus », “One more display” | « Une connexion directe… », “A direct connection…” |
| Site, guide, `llms.txt` | `ecranEnPlus: false` dans `PRET` (`site-src/adresses.mjs`), puis `node site-src/generer.mjs` | `connexionDirecte: false`, au même endroit |

- **Écran en plus** : PR 141.
- **Connexion directe** : PR 151, 103, et une troisième, pas encore ouverte, qui montre le réglage dans les apps. Tant qu'elle n'y est pas, aucune app ne le montre, alors que le guide l'explique : `connexionDirecte: false` si elle n'arrive pas.

Les fiches des boutiques n'en parlent pas.

## Écrit d'après des PR encore ouvertes le 01/01/2027

Si l'une n'entre pas, retirer ce qu'elle apporte, en français et en anglais.

| PR | Ce qui en dépend |
|---|---|
| 178, app LG | Notes : « Une nouvelle interface » et « Tous les réglages » (dire que LG garde l'ancien dessin), « Dans toutes les apps » dans la puce des jeux, la puce « Téléviseurs LG ». Guide : `televiseur-lg.md`, « Avec toutes les apps » dans `faq.md`, « in every KyberNow Link app » dans `llms.txt`. Boutiques : LG Content Store et Homebrew Channel. « Manette vue par les jeux », pour Linux et LG : `clavier-et-raccourcis.md` |
| 175, Apple TV | « Une nouvelle barre de session », dans la puce « Apple TV » ; « Manette vue par les jeux » et l'avis « Vous êtes toujours là ? » sur Apple TV (`clavier-et-raccourcis.md`, `faq.md`) |
| 146, Windows | **À ne pas laisser glisser** : sans elle, l'avis d'inactivité resterait muet sous Windows. Windows dans « L'écran de l'ordinateur suit votre fenêtre », « un PC Windows » dans `profils-et-qualite.md`, « Les avis de session… » dans la puce « Windows » |
| 147 et 180, sons | « De petits sons » : ajouter Windows, ou Linux et LG, aux exceptions ; la ligne des sons de `link-windows.md` |
| 148, Windows | Windows dans la puce DualSense, dans la phrase de l'annonce et dans `clavier-et-raccourcis.md`, « La manette vue par les jeux » |
| 154 et 168 | « Un appui de trop… » : n'écrire que Android, iPhone et iPad |
| 171, navigateur | « Définition » et le merci à Papy-Serra (« ces deux changements ») dans la puce « Navigateur », la ligne de l'annonce, « La définition dans le navigateur » dans `navigateur.md`, la phrase de `llms.txt` |
| 176, Station Linux | KDE, souris masquée et cartes Intel, dans la puce « Station Linux ». Le merci à apierrr reste dans tous les cas |

Fusionnée, à confirmer : 169, l'image entière dans Edge sous Windows.
