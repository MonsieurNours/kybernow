# Clavier automatique

[English](clavier-automatique.en.md) · Français

Sur un appareil sans clavier physique (téléphone, tablette, navigateur tactile), toucher un champ de texte de l'ordinateur ouvre le clavier de l'appareil, avec les bonnes touches ; quitter le champ le referme. La règle et les textes de toutes les apps sont dans [link-ui.md](link-ui.md), « Au toucher ». Ici : le protocole, ce que fait chaque partie, ses limites et où en sont les essais.

## Ce que l'on voit

- **Il ne s'ouvre que sur le champ que l'on vient de viser** : un toucher, un clic ou l'Apple Pencil dans les 3 dernières secondes, et l'ordinateur a vu ce clic dans le champ. Un lien, puis une page qui prend le clavier toute seule, n'ouvre rien ; quelqu'un devant l'ordinateur non plus.
- **Ouvert à la main, il reste** : l'ordinateur ne referme que ce qu'il a ouvert.
- **Les touches suivent le champ** : texte ; mot de passe (rien n'est proposé ni retenu) ; nombre ; recherche (Entrée dit « Rechercher »).
- **Un toucher sur l'image ne replie plus un clavier ouvert par l'ordinateur** : il va à l'ordinateur, qui dit s'il a quitté le champ. On peut donc passer d'un champ à l'autre. Pour le replier : la touche de la rangée, ou celle du clavier. Un clavier ouvert à la main se replie au toucher, comme avant.
- **Écran de verrouillage** : il s'ouvre dès le début de la session sur un ordinateur verrouillé, sinon au premier toucher ; un pavé de chiffres pour un code PIN de Windows, avec « ABC » (un code peut avoir des lettres). Il se referme une fois l'ordinateur déverrouillé.
- **Dans un navigateur**, le clavier ne peut s'ouvrir que pendant un toucher : un bouton « Clavier » vient près du champ, et s'en va avec lui.
- **L'ordinateur ne sait pas** (un jeu, une app qui ne dit rien, une Station d'avant) : rien ne bouge, comme avant.
- **Un clavier physique** branché : rien ne s'ouvre tant qu'il est là.
- **Réglage** : « Ouvrir le clavier tout seul », allumé par défaut. Éteint, l'app ne demande rien et l'ordinateur ne lit rien.

## Ce qui est transmis

Le **type** du champ, et rien d'autre : ni son contenu, ni son nom, ni sa place, ni l'app à laquelle il appartient. Rien n'en est écrit au journal, ni sur l'ordinateur ni dans l'app ; le journal de la Station dit seulement qu'une app a demandé à le connaître. L'ordinateur ne lit que le rôle de l'élément qui a le clavier et s'il se modifie. Sa place et celle du dernier clic servent, sur Windows et sur Mac, à dire si ce clic est dans le champ, et ne sortent pas de la Station : seul ce oui ou non en sort.

## Protocole (correctif Kyber 0093)

1. L'app ajoute `"text_field": 1` à sa requête de démarrage (`POST /kymux/start_session`), à côté des champs de Kyber, comme `uplink`. Une Station d'avant l'ignore.
2. Une Station qui le comprend suit alors le champ qui a le clavier, cinq fois par seconde, et l'envoie à cette app par le canal de contrôle de Kyber : `HostEvent::TextField {kind, locked, clicks, clicked}`. Tant qu'aucune app ne le demande, rien n'est lu (« Ce que cela coûte », plus bas).

| Champ | Sens |
|---|---|
| `kind` | `unknown` (l'ordinateur ne sait pas), `elsewhere` (autre chose que du texte), `text`, `password`, `number`, `search`, `pin` |
| `locked` | l'écran de verrouillage ou de connexion est affiché |
| `clicks` | l'ordinateur voit les clics : `clicked` fait foi, et il redit le champ qui en reçoit un (Windows, Mac) |
| `clicked` | le dernier clic, depuis moins de 3 s, est dans ce champ |

L'événement part quand il change, à l'arrivée ou au retour d'une app, et **de nouveau quand la personne clique dans le champ qui a déjà le clavier** : sans cela, toucher un champ déjà choisi n'ouvrirait rien. Un champ n'est dit quitté qu'après deux relevés de suite : en passant d'un champ à l'autre, le clavier de l'ordinateur n'est souvent nulle part un instant. Tant que personne n'a cliqué, la Station (Windows, Mac) dit `unknown` dès le début : un verrouillage qui arrive plus tard n'est ainsi pas pris pour celui d'un début de session. Celle de Linux ne dit rien avant la première réponse de son agent.

**Versions différentes.** App récente, Station d'avant : la demande est ignorée, aucun événement ne vient, le clavier marche comme avant. App d'avant, Station récente : elle ne demande rien et ne reçoit rien. Un type qu'une version plus récente ajouterait se lit `unknown`, un champ en plus est ignoré.

**Droits.** L'hôte et l'ami à qui l'ordinateur est prêté le reçoivent ; un invité seulement avec « le clavier et la souris », dès qu'on les lui donne.

## Ce que lit chaque Station

| Station | Source | Reconnu |
|---|---|---|
| Windows | UI Automation (`GetFocusedElement`), sur le bureau qui reçoit les entrées ; kycontroller tourne en SYSTEM, donc aussi les apps lancées en administrateur | champ modifiable, éditeur d'une page web, terminal : texte ; `IsPassword` : mot de passe ; compteur : nombre ; rôle `searchbox` : recherche. Un document ou un champ en lecture seule : ailleurs |
| Windows verrouillé | LogonUI dans une session verrouillée ou sans personne de connecté ; le moyen de connexion utilisé la dernière fois par le compte (registre `LogonUI`) | le code PIN de Windows Hello : chiffres ; tout le reste : clavier entier |
| Mac | Accessibilité (`AXFocusedUIElement`), avec l'autorisation que la Station a déjà ; `CGSSessionScreenIsLocked` pour le verrouillage | `AXTextField`, `AXComboBox`, `AXTextArea` qui se modifie, et le Terminal (Apple, iTerm2) : texte ; `AXSecureTextField` : mot de passe ; `AXSearchField` : recherche ; `AXIncrementor` : nombre |
| Linux | AT-SPI, par `kybernow-display text-field` (`server/linux/display-agent/src/text_field.rs`), que kycontroller lance pendant qu'une app le demande ; `LockedHint` de logind | rôle mot de passe, compteur, terminal ; tout élément modifiable : texte |

## Ce que cela coûte

Lire le champ, c'est interroger l'app qui a le clavier. La Station ne le fait **qu'après un clic, puis tant que le clavier est dans un champ** ; avant le premier clic, aucune app n'est interrogée. Sur Windows et sur Mac, elle ne lit rien non plus pendant **un jeu en plein écran** : ce qu'Admin prend pour un jeu (`foreground/state.json`, l'état dont se sert déjà la souris de jeu), en plein écran exclusif ou avec le pointeur caché ou retenu. Le clavier s'ouvre alors à la main. Un traitement de texte en plein écran, qu'Admin peut prendre pour un jeu, garde son pointeur : le clavier s'y ouvre.

Mesuré le 28/12/2026 dans Windows 11 (machine virtuelle), sur trente secondes : 0,1 % d'un cœur sans clic, environ 1 % en cliquant sans arrêt d'un champ à l'autre dans Edge.

**Edge, Chrome et les apps Electron sur Windows.** La première lecture leur fait construire l'arbre d'accessibilité de leurs pages, et ils le gardent jusqu'à leur fermeture (vérifié dans `edge://accessibility` : rien avant le premier clic, allumé ensuite, encore allumé après deux minutes sans lecture). Rien ne permet de l'éteindre de l'extérieur, ni de reconnaître un champ d'une page sans le demander. L'effet n'a pas dépassé le bruit de la mesure : une page de 3 000 lignes refaite en 41 à 79 ms avant, 56 à 66 ms après. C'est ce que font aussi la Loupe ou un gestionnaire de mots de passe. Personne n'est concerné sans une app au toucher connectée et un clic.

Limites connues :

- **Chrome et les apps Electron sur Mac et sous Linux** ne disent rien tant qu'aucun outil d'accessibilité n'est allumé : l'ordinateur ne sait pas, le clavier s'ouvre à la main. KyberNow ne l'allume pas pour eux.
- **Linux ne voit pas où l'on touche.** Le système (Wayland) ne le dit à aucune app. La Station sait seulement qu'un champ vient de prendre le clavier. Donc :
  - un champ qui prend le clavier dans la seconde après un toucher ouvre le clavier, même si c'est la page qui l'a choisi ;
  - un champ vide qui avait déjà le clavier ne l'ouvre pas quand on le touche : le bouton du clavier reste là ;
  - une recherche ouvre le clavier de texte.
- **Linux, au début de la session** : un champ vide choisi avant l'arrivée de l'app n'est connu qu'au premier changement.
- **Linux : ne jamais demander l'arbre d'accessibilité d'une app** (`Cache.GetItems`, ce que fait libatspi). GNOME Shell 46 en a planté pendant les essais, avec un outil de diagnostic. L'agent ne questionne que l'élément qui vient de prendre le clavier.
- **Code PIN** : Windows ouvre son écran sur le dernier moyen utilisé ; si la personne en choisit un autre sur place, « ABC » ou le bouton du clavier donnent les lettres.
- **iPhone et iPad dans Safari** : les touches d'un clavier déjà ouvert ne changent qu'à la prochaine ouverture.
- L'image ne monte pas encore pour garder le champ en vue : prévu avec l'habillage de chaque app (refonte 0.90).

## Les apps

La règle est écrite une fois, `kybernow_rules::keyboard` (`apps/core/rules/src/keyboard.rs`), une machine sans horloge ni système. `apps/core/src/keyboard.rs` la relie à la session : les clics gauches et le contact du stylet de la chaîne d'entrées, l'événement de Kyber, et `Platform::on_keyboard`. Le client web, sans le cœur, en a la même en TypeScript (`server/web/src/link/autokeyboard.ts`) ; les deux rejouent les scénarios de `apps/core/rules/src/keyboard.json`.

| App | Ce qu'elle fait |
|---|---|
| iPhone, iPad | ouvre et referme le clavier du système ; pour un code PIN, un pavé de chiffres dessiné par l'app (Effacer, Valider, « Clavier complet » : celui d'iOS n'a pas d'Entrée) ; « Fermer le clavier » au bout de la rangée et sous le pavé. Réglages › Commandes, pour tout l'appareil, comme « Toucher » |
| Android (téléphone, tablette) | de même ; replié par sa propre touche, la rangée part avec lui. Réglages › Commandes, par ordinateur |
| Client web, au toucher | bouton « Clavier » près du champ touché ; il se referme quand on quitte le champ. Réglages › Commandes, pour ce navigateur |
| Mac, Windows | pas concernées : ces ordinateurs ont un clavier. Sur une tablette Windows sans clavier, le clavier tactile est celui de Windows |
| Linux, dont le Steam Deck | pas concernée : l'app n'a pas de clavier à l'écran en session ; celui du Deck est à Steam (Steam + X), et rien ne permet à l'app de le refermer |
| Apple TV, Android TV, LG | pas concernées : pas d'écran tactile ; « Texte » du menu de session reste le chemin. Le protocole leur servirait tel quel |

## Essais

Essayé le 28/12/2026 :

- **iPhone (simulateur) face à une Station Linux (GNOME 46)**, session entière : un champ non visé n'ouvre rien ; texte, mot de passe et nombre ouvrent les bonnes touches, qui suivent d'un champ à l'autre ; un bouton referme, et le champ suivant le rouvre ; replié à la main, il reste replié ; écran verrouillé : ouvert au toucher, refermé au déverrouillage.
- **Android (émulateur, Android 17) face à la même Station** : texte, mot de passe et nombre, d'un champ à l'autre, un bouton referme, le geste Retour le replie ; avec un clavier physique, rien ne s'ouvre. Fait avant que la Station ne dise si le clic est dans le champ ; depuis, compilé et tests automatiques.
- **Client web (Chrome en téléphone tactile) face à la même Station** : le bouton « Clavier » vient, ouvre le clavier, dont les touches suivent d'un champ à l'autre ; un bouton referme, et le champ suivant le propose de nouveau ; un champ vide qui avait déjà le clavier ne propose rien (voir les limites).
- **Lecture sur Windows 11** (le code de la Station lancé seul, en SYSTEM, sans session ni app) : champs d'une fenêtre Windows et d'une page dans Edge (texte, mot de passe, nombre, recherche, éditeur, lecture seule, bouton), écran de verrouillage d'un compte à mot de passe. Seize clics sur seize dits au bon endroit ; un lien, puis un champ qui prend le clavier tout seul : `clicked` faux. Quarante passages d'un bureau à l'autre : aucun handle perdu.
- **Sur Mac**, sans session : ce que le Terminal et TextEdit répondent à l'accessibilité (le texte du Terminal ne « se modifie » pas : il est reconnu par son nom).
- Tests automatiques : les 28 scénarios de la règle dans le cœur et dans le client web ; les tests de la Station sur Mac et sous Linux, de l'agent d'écran de Linux ; les échanges entre versions différentes.

Compilé, jamais essayé en session : la Station Windows entière ; la lecture sur Mac.

À essayer sur de vrais appareils : iPhone, iPad (clavier flottant ou partagé, clavier branché puis retiré, Apple Pencil), téléphone et tablette Android, Safari sur iPhone et iPad ; face à une Station Windows (code PIN, apps lancées en administrateur) et à une Station Mac (Safari, Notes, écran verrouillé) ; KDE Plasma ; un prêt et un invité.

Constaté, et antérieur à cette fonction : en toucher direct face à une Station Linux, un clic peut partir à l'ancienne position du pointeur, car Kyber y envoie la position et le bouton par deux périphériques séparés. Le clavier suit alors le champ réellement cliqué ; toucher de nouveau suffit.
