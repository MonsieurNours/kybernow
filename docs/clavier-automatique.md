# Clavier automatique

[English](clavier-automatique.en.md) · Français

Sur un appareil sans clavier physique (téléphone, tablette, navigateur tactile), toucher un champ de texte de l'ordinateur ouvre le clavier de l'appareil, avec les bonnes touches ; quitter le champ le referme. La règle et les textes de toutes les apps sont dans [link-ui.md](link-ui.md), « Au toucher ». Ici : le protocole, ce que fait chaque partie, ses limites et où en sont les essais.

## Ce que l'on voit

- **Il ne s'ouvre que sur un champ que l'on vient de viser** (un toucher, un clic ou l'Apple Pencil dans les 3 dernières secondes). Une page qui prend le clavier en se chargeant, ou quelqu'un devant l'ordinateur, n'ouvre rien.
- **Ouvert à la main, il reste** : l'ordinateur ne referme que ce qu'il a ouvert.
- **Les touches suivent le champ** : texte ; mot de passe (rien n'est proposé ni retenu) ; nombre ; recherche (Entrée dit « Rechercher »).
- **Un toucher sur l'image ne replie plus un clavier ouvert par l'ordinateur** : il va à l'ordinateur, qui dit s'il a quitté le champ. On peut donc passer d'un champ à l'autre. Pour le replier : la touche de la rangée, ou celle du clavier. Un clavier ouvert à la main se replie au toucher, comme avant.
- **Écran de verrouillage** : il s'ouvre dès le début de la session sur un ordinateur verrouillé, sinon au premier toucher ; un pavé de chiffres pour un code PIN de Windows, avec « ABC » (un code peut avoir des lettres). Il se referme une fois l'ordinateur déverrouillé.
- **Dans un navigateur**, le clavier ne peut s'ouvrir que pendant un toucher : un bouton « Clavier » vient près du champ, et s'en va avec lui.
- **L'ordinateur ne sait pas** (un jeu, une app qui ne dit rien, une Station d'avant) : rien ne bouge, comme avant.
- **Un clavier physique** branché : rien ne s'ouvre tant qu'il est là.
- **Réglage** : « Ouvrir le clavier tout seul », allumé par défaut. Éteint, l'app ne demande rien et l'ordinateur ne lit rien.

## Ce qui est transmis

Le **type** du champ, et rien d'autre : ni son contenu, ni son nom, ni sa place, ni l'app à laquelle il appartient. Rien n'en est écrit au journal, ni sur l'ordinateur ni dans l'app ; le journal de la Station dit seulement qu'une app a demandé à le connaître. L'ordinateur ne lit que le rôle de l'élément qui a le clavier et s'il se modifie. Sa place sert, sur Windows et sur Mac, à savoir si un clic est tombé dedans, et ne sort pas de la Station.

## Protocole (correctif Kyber 0093)

1. L'app ajoute `"text_field": 1` à sa requête de démarrage (`POST /kymux/start_session`), à côté des champs de Kyber, comme `uplink`. Une Station d'avant l'ignore.
2. Une Station qui le comprend lit alors le champ qui a le clavier, toutes les 200 ms, et l'envoie à cette app par le canal de contrôle de Kyber : `HostEvent::TextField {kind, locked, clicks}`. Tant qu'aucune app ne le demande, rien n'est lu.

| Champ | Sens |
|---|---|
| `kind` | `unknown` (l'ordinateur ne sait pas), `elsewhere` (autre chose que du texte), `text`, `password`, `number`, `search`, `pin` |
| `locked` | l'écran de verrouillage ou de connexion est affiché |
| `clicks` | l'ordinateur voit les clics, et redit le champ qui en reçoit un (Windows, Mac) |

L'événement part quand il change, à l'arrivée ou au retour d'une app, et **de nouveau quand la personne clique dans le champ qui a déjà le clavier** : sans cela, toucher un champ déjà choisi n'ouvrirait rien.

**Versions différentes.** App récente, Station d'avant : la demande est ignorée, aucun événement ne vient, le clavier marche comme avant. App d'avant, Station récente : elle ne demande rien et ne reçoit rien. Un type qu'une version plus récente ajouterait se lit `unknown`, un champ en plus est ignoré.

**Droits.** L'hôte et l'ami à qui l'ordinateur est prêté le reçoivent ; un invité seulement avec « le clavier et la souris », dès qu'on les lui donne.

## Ce que lit chaque Station

| Station | Source | Reconnu |
|---|---|---|
| Windows | UI Automation (`GetFocusedElement`), sur le bureau qui reçoit les entrées ; kycontroller tourne en SYSTEM, donc aussi les apps lancées en administrateur | champ modifiable, éditeur d'une page web, terminal : texte ; `IsPassword` : mot de passe ; compteur : nombre ; rôle `searchbox` : recherche. Un document ou un champ en lecture seule : ailleurs |
| Windows verrouillé | LogonUI dans une session verrouillée ou sans personne de connecté ; le moyen de connexion utilisé la dernière fois par le compte (registre `LogonUI`) | le code PIN de Windows Hello : chiffres ; tout le reste : clavier entier |
| Mac | Accessibilité (`AXFocusedUIElement`), avec l'autorisation que la Station a déjà ; `CGSSessionScreenIsLocked` pour le verrouillage | `AXTextField`, `AXTextArea`, `AXComboBox` : texte ; `AXSecureTextField` : mot de passe ; `AXSearchField` : recherche ; `AXIncrementor` : nombre |
| Linux | AT-SPI, par `kybernow-display text-field` (`server/linux/display-agent/src/text_field.rs`), que kycontroller lance pendant qu'une app le demande ; `LockedHint` de logind | rôle mot de passe, compteur, terminal ; tout élément modifiable : texte |

Limites connues :

- **Chrome et les apps Electron sur Mac et sous Linux** ne disent rien tant qu'aucun outil d'accessibilité n'est allumé : l'ordinateur ne sait pas, le clavier s'ouvre à la main. KyberNow ne l'allume pas pour eux.
- **Linux ne voit pas les clics** (Wayland ne les montre à personne) : si le clavier de l'ordinateur est encore dans un champ 0,6 s après un toucher, l'app prend ce toucher pour ce champ. Toucher un endroit vide d'une fenêtre peut donc l'ouvrir. Une recherche s'y lit comme du texte.
- **Linux, au début de la session** : un champ vide choisi avant l'arrivée de l'app n'est connu qu'au premier changement.
- **Linux : ne jamais demander l'arbre d'accessibilité d'une app** (`Cache.GetItems`, ce que fait libatspi). GNOME Shell 46 en a planté pendant les essais, avec un outil de diagnostic. L'agent ne questionne que l'élément qui vient de prendre le clavier.
- **Code PIN** : Windows ouvre son écran sur le dernier moyen utilisé ; si la personne en choisit un autre sur place, « ABC » ou le bouton du clavier donnent les lettres.
- **iPhone et iPad dans Safari** : les touches d'un clavier déjà ouvert ne changent qu'à la prochaine ouverture.
- L'image ne monte pas encore pour garder le champ en vue : prévu avec l'habillage de chaque app (refonte 0.90).

## Les apps

La règle est écrite une fois, `kybernow_rules::keyboard` (`apps/core/rules/src/keyboard.rs`), une machine sans horloge ni système. `apps/core/src/keyboard.rs` la relie à la session : les clics gauches et le contact du stylet de la chaîne d'entrées, l'événement de Kyber, et `Platform::on_keyboard`. Le client web, sans le cœur, en a la même en TypeScript (`server/web/src/link/autokeyboard.ts`) ; les deux rejouent les scénarios de `apps/core/rules/src/keyboard.json`.

| App | Ce qu'elle fait |
|---|---|
| iPhone, iPad | ouvre et referme le clavier du système ; « ABC » et « ⏎ » dans la rangée pour un code PIN (le pavé d'iOS n'a pas d'Entrée) ; « Fermer le clavier » au bout de la rangée. Réglages › Commandes, pour tout l'appareil, comme « Toucher » |
| Android (téléphone, tablette) | de même ; replié par sa propre touche, la rangée part avec lui. Réglages › Commandes, par ordinateur |
| Client web, au toucher | bouton « Clavier » près du champ touché ; il se referme quand on quitte le champ. Réglages › Commandes, pour ce navigateur |
| Mac, Windows | pas concernées : ces ordinateurs ont un clavier. Sur une tablette Windows sans clavier, le clavier tactile est celui de Windows |
| Linux, dont le Steam Deck | pas concernée : l'app n'a pas de clavier à l'écran en session ; celui du Deck est à Steam (Steam + X), et rien ne permet à l'app de le refermer |
| Apple TV, Android TV, LG | pas concernées : pas d'écran tactile ; « Texte » du menu de session reste le chemin. Le protocole leur servirait tel quel |

## Essais

Essayé le 28/12/2026 :

- **iPhone (simulateur) face à une Station Linux (GNOME 46)**, session entière : un champ non visé n'ouvre rien ; texte, mot de passe et nombre ouvrent les bonnes touches, qui suivent d'un champ à l'autre ; un bouton referme ; replié à la main, il reste replié ; le même champ retouché le rouvre ; écran verrouillé : ouvert au toucher, refermé au déverrouillage.
- **Android (émulateur, Android 17) face à la même Station** : texte, mot de passe et nombre, d'un champ à l'autre, un bouton referme, le geste Retour le replie ; avec un clavier physique, rien ne s'ouvre.
- **Client web (Chrome en téléphone tactile) face à la même Station** : le bouton « Clavier » vient, ouvre le clavier, et part avec le champ.
- **Lecture sur Windows 11** (le code de la Station lancé seul, en SYSTEM, sans session ni app) : champs d'une fenêtre Windows et d'une page dans Edge (texte, mot de passe, nombre, recherche, éditeur, lecture seule, bouton), clics, écran de verrouillage d'un compte à mot de passe.
- Tests automatiques : les 24 scénarios de la règle dans le cœur et dans le client web ; les tests de la Station sur Mac et sous Linux, de l'agent d'écran de Linux ; les échanges entre versions différentes.

Compilé, jamais essayé en session : la Station Windows entière ; la lecture sur Mac.

À essayer sur de vrais appareils : iPhone, iPad (clavier flottant ou partagé, clavier branché puis retiré, Apple Pencil), téléphone et tablette Android, Safari sur iPhone et iPad ; face à une Station Windows (code PIN, apps lancées en administrateur) et à une Station Mac (Safari, Notes, écran verrouillé) ; KDE Plasma ; un prêt et un invité.

Constaté, et antérieur à cette fonction : en toucher direct face à une Station Linux, un clic peut partir à l'ancienne position du pointeur, car Kyber y envoie la position et le bouton par deux périphériques séparés. Le clavier suit alors le champ réellement cliqué ; toucher de nouveau suffit.
