# kybernow-ui — l'interface commune de Linux et des téléviseurs LG

[English](README.en.md)

Les apps KyberNow Link pour Linux (`apps/linux` : bureau, Steam Deck, salon, KyberNow Link OS) et pour les téléviseurs LG (`apps/webos`) dessinent leur interface elles-mêmes, et cette interface se compile sans le cœur ni SDL (captures, essais sur le Mac). Ce qu'elles écrivaient chacune, mot pour mot, est ici (audit du 27/11, LINAPP-42 et WEBOS-26, phase 2c).

| Module | Contenu |
|---|---|
| `i18n` | La langue de l'app (`english`, `set_english`, `resolve` du réglage Auto / Français / English, `force_english` pour les essais), `tr("…", "…")`, `de` (« d'Atelier », « de Bureau-Salon »), `settings_for`, `decimal` ; **`core_text(clé, paramètres)`** : un texte du catalogue du cœur (`apps/core/src/i18n/*.json`, lu tel quel), le même mot pour mot que dans les autres apps |
| `time` | Heure locale (`localtime_r`), noms des jours et des mois, `hour_label` (« 18 h 30 »), `weekday_label`, `date_label` (« 26 novembre », « 1er décembre »), `relative_day` (« aujourd'hui », « hier ») |
| `autotest` | Le panneau du test du profil Auto : `StepState`, `Step`, `Choice`, les étapes en attente et le relais (catalogue du cœur), « Choisi par le test du {date} ({réseau}). », les textes de la carte « Débit » et du bandeau |
| `station_offer` | La mise à jour des Stations proposée par l'app : ce que le cœur calcule, gardé par l'interface (`StationOffer`, `OfferBanner`), le bandeau de l'accueil, l'avis après une mise à jour de l'app, leurs textes |
| `share` | Le rôle d'un invité et ses droits (`ShareRole`, `ShareMove`), la qualité de l'image, l'état du relais d'un partage et son attente (`ShareRelay`, `relay_wait`, `RELAY_LINK_WAIT`), la disponibilité, les petits textes |
| `lend` | Le prêt : l'état de l'ordinateur d'un ami, l'emprunt et sa session, la vue de l'hôte et ses demandes, le code et son lien, les invitations, leurs textes |
| `shortcuts` | Les raccourcis (docs/link-ui.md, « Raccourcis ») : `sheet` (la liste et ses rubriques), `reminder` (l'avis bref de la première image et son icône), `texts` (entrée, infobulle, rubrique des réglages), `chord`, `REMINDER_SECONDS`, d'après le `Context` que chaque app donne : les règles de `kybernow_rules::shortcuts`, les textes du catalogue du cœur (`shortcuts.*`, par `core_text`). Essais en français et en anglais (Linux au bureau et au salon, depuis les réglages, LG à la télécommande, à la manette, en partie PlayStation ; aucune clé du catalogue restée telle quelle, aucun signe ⊞ que les polices de Linux et de LG n'ont pas) |
| `from_core` | Fonctionnalité `core`, pour la couche appareil : le rôle, la qualité et le relais du cœur dans ces types |

Ce qui reste dans chaque app : ce qui touche à son écran, à son focus et à ses actions (`App`, `Target`, `Screen`), et le dessin (le canevas de Linux suit l'échelle de l'écran et le HiDPI, celui de LG la sortie 1080p du téléviseur : seules quelques briques sont semblables).

Les règles sans texte viennent de `kybernow-rules` (`apps/core/rules`) ; les fonctions de la couche appareil qui ne dépendent que du cœur sont dans le cœur (`share::join_relays`, `relay::session_end_text`, `input::keymap::scancode_of_usage`).

## Les écrans de la 0.90

Les deux apps montrent les maquettes de `docs/refonte-0.90/cristal` **à partir de leurs propres feuilles de style** : rien n'est recoté à la main. Trois étages, sans SDL ni cœur :

| Module | Contenu |
|---|---|
| `cristal` | Le socle visuel, en Rust pur : un sous-ensemble de CSS (`css`, `style`), la mise en page (`mise` : flex, grille, blocs, avec `taffy`), les lettres des polices variables de la charte (`lettres`, `lignes`, avec `harfrust`), le dessin au pixel comme Chrome (`peint`, `aire`, `pixels`, avec `tiny-skia`), les images et leur mémoire (`galerie`), le mouvement (`anime`, calcul de `kybernow_rules::motion` ; `couches` : ce qui bouge d'un bloc), et `fenetre` : foyer, pointeur, défilement, cadres à redessiner. Règles et cas retrouvés dans Chrome en commentaire à leur place |
| `vues` | Les écrans : des fonctions pures, de ce qui se lit à un gabarit (`html!`, qui échappe toujours) fait des éléments et des classes des maquettes. `dispo` est **le seul endroit** qui dit quelles fonctions sont disponibles : à `false`, la vitrine les montre, l'app jamais |
| `vues::parcours`, `vues::manette` | Les parcours (ajout, échecs, fins d'un partage, compte) : `Ui::show_step`, `Ui::failed`, ce qui se tape dans `Form` ; la légende des boutons de la manette en main |
| `vues::consoles`, `vues::consoles_reglages`, `vues::dessin_manette` | Une console PlayStation : son accueil, sa connexion, la fin d'une partie, ses réglages ; les feuilles « associer », « comptes », « envoyer », « recevoir » ; la manette dessinée, qui sert aussi à l'essayer |
| `vues::pret` | Le prêt, moment par moment, chez l'ami et chez l'hôte ; l'avis posé sur une session |
| `vues::session`, `appli::session` | Les commandes en session : barre, bouton flottant et sa colonne, barre du salon, panneaux, avis, questions au centre, partie sur une console. `Session` (ce que l'app sait, valeurs déjà calculées), `View` (ce qui est ouvert), `Board` (les gestes, les délais, les avis tirés de ce qui change), `Command` (ce qui est demandé, par `Order::Session`) |
| `appli` | L'app à l'écran : `World` (ce que l'app sait), `Ui` (ce qui est montré, chaque geste, les surfaces, le bloc et la plongée par `kybernow_rules::block`), `Order` (ce qui est demandé à la couche appareil). La souris, le clavier, la télécommande et la manette passent par `Event` |
| `vues::reglages*`, `vues::manettes` | Les réglages, au bureau, à la télé et sur une console, et les manettes (essai, HDR, test Auto). La liste est une donnée : l'app remplit `World::sheets` (un `ComputerSettings` par ordinateur), `World::app`, `World::handheld` et `World::pads`, puis reçoit `Order::Settings` et `Order::Pads` |
| `textes` | Les textes, lus dans `apps/core/src/i18n/ecrans` : `tx("link.home.connect")` |
| `vitrine` | Fonctionnalité `vitrine`, jamais livrée : les gestes du catalogue du banc joués sur les vrais écrans, à une horloge simulée, avec le bloc dessiné hors écran |

- **Une feuille à jour** : `styles/cristal.css` se tire des maquettes, `node apps/ui-common/outils/feuille.mjs` (`--verifie` dans la CI). Nos rares ajouts sont dans `styles/app.css`.
- **Un écran de plus** : une fonction dans `vues`, son état dans `appli`, puis `node tests/maquettes/banc.mjs essaie linux '<écran>'`. `cargo run --release -p kybernow-ui --features vitrine --example vitrine -- <liste.json>` va plus vite pendant le travail.
- **Le moteur lui-même** se vérifie sans app : `outils/dom.mjs` sort l'arbre de chaque maquette de Chrome, `--example maquettes` le redessine, `--example loupe` compare de près. `--example cout` mesure chaque geste, étape par étape (« Ce que coûte un geste »).
- **Coût** : au repos, rien n'est calculé ; seuls les cadres qui changent sont redessinés. Le bloc, lui, est dessiné par la carte graphique (`apps/block`).
- **Un nom d'un autre alphabet** prend la première police du système qui l'a (`lettres::fallback`), une par écriture, son fichier projeté en mémoire ; un caractère que personne n'a (un émoji) s'enlève du texte, sans case vide ni espace en double.
- **Dans une app** : `apps/linux/src/crystal.rs` montre comment faire. À chaque tour : `Ui::set_world` si quelque chose a changé, `connecting`, `stage`, `first_image`, `failed` ou `session_over` selon la session, puis les ordres. Ce que les maquettes ne montrent pas passe par `Machine::commands`, `problem`, `banner` et `door`. `apps/linux/src/device/crystal.rs` : la texture dont seuls les cadres changés repartent, le bloc entre la vidéo et l'interface.
- **Une console** : l'app remplit `World::playstation`, appelle `Ui::show_console` (ou `open_consoles` depuis « Ajouter »), joue les ordres `Order::Console(ConsoleAsk)`, et répond par `signed_in`, `paired`, `sent`, `receiving`, `received`, `searched`, `heard`. La partie suit `stage`, `first_image`, puis `console_over`, `console_failed` ou `console_left` (annulée, jamais partie). `console_sheet` dit la feuille ouverte, `close_consoles` la ferme.
- **Un prêt** : `Ui::show_loan(moment, Loan)` à chaque changement que dit la Station, `loan_mut` pour ce qui se lit, `loan_wrong` et `loan_ready` en réponse aux ordres `Order::Lend(LoanAsk)`, `leave_loan` à la fin. `View::over_video` : l'avis se pose sur la vidéo, le reste de l'écran est à la session. Les décomptes suivent `Loan::ends`, à l'heure de l'app.
- **Une session** : `Ui::set_session(Session)` dès la première image, puis à chaque changement ; `Board::arrival` (par `Ui::board`) une seconde après, pour dire où est le menu. Chaque choix revient en `Order::Session(Command)` ; ce qui est simple se voit tout de suite, l'app confirme ou corrige par le prochain `set_session`. `Ui::holds_input` : les touches sont à l'interface ; `Board::owns` : ce point aussi. Tout fermé, rien n'est posé sur l'image et rien ne se redessine. `Ui::shown` : quelque chose se dessine ; faux, l'app ne présente que la vidéo. `Ui::owns` : ce point est à une commande, avis du prêt compris. `Board::shortcut` (Ctrl + Alt + Maj), `Board::combo` (les quatre touches de la manette ; `outside` : l'app les reconnaît quand tout est fermé) ou `Ui::toggle_menu`, qui donne d'abord le choix à un avis en attente. `Reply { act: "app" }` : un avis propre à l'app, dont la réponse revient en `Command::Answer`. Le verre ne floute rien : la vidéo est dans une autre texture (`Session::glass`, à `true` dans la vitrine seulement).
- **Les réglages dans une app** : une ligne est un `Row`, à sa clé stable (`codec`, `debit`, `reveilpar`…). Ce qu'elle dit vient du catalogue ; `named`, `values`, `refuse` et `off` disent ce qui est propre à l'appareil (les touches d'un clavier PC, un choix impossible et sa raison). Une ligne ou une rubrique absente ne se montre pas. Un choix sort en `Change::Set`, une action en `Change::Act` ; l'app répond en modifiant `Ui::sheet_mut`, ou par `test_step` et `test_offer` pour le test Auto. Pendant ce test, le bloc se dessine dans `Ui::block_area` : l'interface y est percée.
- **Toutes les tailles** : les maquettes grandissent d'un bloc ; ce qui reste de place se partage autour du contenu (`appli::bloc::margin`).
- **Images** : la charte est dans le binaire (`images`) ; tout le reste par son nom, avec `images::install` au démarrage et `cristal::set_picture`.

### Ce que coûte un geste

Tout se dessine au processeur : la moindre image de trop se voit sur un Raspberry Pi 3 ou un téléviseur.

- **Ce qui bouge d'un bloc a sa couche** (`couches`) : une page qui descend, une tuile qui grandit, une surface qui s'ouvre, une zone qui défile se dessinent une fois, puis se posent à leur place du moment. Pendant un mouvement, une pose est arrondie au pixel et un grand flou se calcule en petit. **Une fois arrêté, tout se redessine à la lettre**, par morceaux d'un huitième d'écran, un par image : un geste qui arrive entre-temps n'attend pas. Un essai compare au pixel l'écran obtenu par petits pas et le même dessiné d'un coup, pour chaque chose gardée.
- **Rien ne se calcule deux fois** : les règles d'un élément, son style, les places tant qu'aucune ne change, la scène tant que rien ne bouge, les halos, les ombres, les dégradés et les images à leur taille, où qu'ils se posent.
- **Un appareil qui ne suit pas** (plus de 45 ms par image, mise en page comprise, quatre fois de suite) finit ce geste sans mouvement : l'écran d'arrivée vient tout de suite. Le geste suivant réessaie, avec deux images lentes au plus si celui d'avant n'a pas suivi.
- **La mémoire des images est bornée** (`galerie`) : une part de celle de la machine (38 Mo sur un Raspberry Pi 3, 128 au plus), à régler par `cristal::set_memory`. Une image se garde à la taille où elle se montre. **Une app donne `images::install_reader`** : la taille se lit dans l'en-tête du fichier et les pixels se décodent sur deux autres fils, seulement pour ce qui se montre ; l'interface n'attend jamais, chaque image paraît quand elle est prête. Au-delà, les moins récentes se réduisent encore ; si l'une d'elles revient à l'écran, elle est dans `cristal::wanted_pictures()` : l'app la relit sur un autre fil et la redonne par `set_picture`. Ce que le dessin en tire prend la moitié en plus. 300 jaquettes parcourues : 46 Mo avec 38 de limite (341 avant).

Le **budget** se compte en millions d'instructions (Mi) : contrairement au temps, la charge de la machine n'y change rien. L'essai `cristal::cout::tests::budget` le vérifie (`BUDGETS`, dans `cout.rs`), sur Mac et sous Linux : là où le processeur ne donne pas son compte (une machine virtuelle, celles de la CI), c'est son temps, rapporté à un calcul dont on connaît les instructions, avec une marge de plus, et `--example cout budget` à la lettre, en version finale.

| Geste, à la télé (1920 × 1080) | Image du milieu | La pire | Mac M4 Max | Raspberry Pi 3 | LG |
|---|---|---|---|---|---|
| Un pas de foyer | 35 Mi | 100 Mi | 2 ms, 6 au pire | 40 ms, 110 au pire | 18 ms, 50 au pire |
| La page descend ou remonte | 27 | 90 | 2, 6 | 30, 100 | 14, 45 |
| « Tout voir » s'ouvre ou se ferme | 75 | 130 | 5, 8 | 83, 145 | 38, 65 |
| Un pas dans sa grille | 35 | 75 | 2, 4 | 39, 83 | 18, 38 |
| Un autre ordinateur | 110 | 185 | 6, 10 | 120, 205 | 55, 93 |
| La connexion | 10 | 120 | 1, 8 | 11, 130 | 5, 60 |
| Un pas dans une grille de 300 titres | 50 | 180 | 3, 10 | 55, 200 | 25, 90 |
| « Tout voir », 300 titres | 100 | 215 | 6, 12 | 110, 235 | 50, 110 |

| Geste | Ordinateur (1280 × 800) | Console portable (1280 × 800) |
|---|---|---|
| Un pas de foyer ; un bouton survolé | 3 Mi, 8 au pire | 26, 75 |
| « Tout voir » s'ouvre ou se ferme | 45, 85 | 55, 115 |
| « Tout voir », 300 titres | 80, 235 | 75, 220 |
| La recherche s'ouvre ou se ferme | 55, 85 | |
| Un autre ordinateur | 80, 110 | 70, 135 |
| La connexion | 8, 100 | 8, 98 |

Aucune image ne dépasse 16 ms sur ce Mac. « Tout voir » arrive par morceaux de soixante titres, un par image.

Ce Mac exécute 18 Mi par milliseconde. Les deux autres colonnes sont **estimées, pas mesurées** : le Raspberry Pi 3 (Cortex-A53, 1,2 GHz, même jeu d'instructions que le Mac) finit un peu moins d'une instruction par cycle et sa mémoire est lente, soit 1,1 ms par Mi, vingt fois ce Mac ; un téléviseur LG (classe Cortex-A73, en 32 bits), 0,5 ms par Mi, neuf fois ce Mac. L'envoi des cadres à la carte graphique n'y est pas.

Essais : `cargo test -p kybernow-ui` (et `--features core`).
