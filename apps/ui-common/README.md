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
| `cristal` | Le socle visuel, en Rust pur : un sous-ensemble de CSS (`css`, `style`), la mise en page (`mise` : flex, grille, blocs, avec `taffy`), les lettres des polices variables de la charte (`lettres`, `lignes`, avec `harfrust`, et une police du système pour les alphabets que la charte n'a pas), le dessin au pixel comme Chrome (`peint`, `aire`, avec `tiny-skia`), le mouvement (`anime`, calcul de `kybernow_rules::motion`), et `fenetre` : foyer, pointeur, défilement, cadres à redessiner. Règles et cas retrouvés dans Chrome en commentaire à leur place |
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
- **Le moteur lui-même** se vérifie sans app : `outils/dom.mjs` sort l'arbre de chaque maquette de Chrome, `--example maquettes` le redessine, `--example loupe` compare de près. `--example cout` mesure chaque image d'un geste.
- **Coût** : au repos, rien n'est calculé ; seuls les cadres qui changent sont redessinés. Un appareil qui ne suit pas (plus de 45 ms par image, quatre fois de suite) se passe de mouvement, l'écran d'arrivée vient tout de suite. Le bloc, lui, est dessiné par la carte graphique (`apps/block`).
- **Dans une app** : `apps/linux/src/crystal.rs` montre comment faire. À chaque tour : `Ui::set_world` si quelque chose a changé, `connecting`, `stage`, `first_image`, `failed` ou `session_over` selon la session, puis les ordres. Ce que les maquettes ne montrent pas passe par `Machine::commands`, `problem`, `banner` et `door`. `apps/linux/src/device/crystal.rs` : la texture dont seuls les cadres changés repartent, le bloc entre la vidéo et l'interface.
- **Une console** : l'app remplit `World::playstation`, appelle `Ui::show_console` (ou `open_consoles` depuis « Ajouter »), joue les ordres `Order::Console(ConsoleAsk)`, et répond par `signed_in`, `paired`, `sent`, `receiving`, `received`, `searched`, `heard`. La partie suit `stage`, `first_image`, puis `console_over`, `console_failed` ou `console_left` (annulée, jamais partie). `console_sheet` dit la feuille ouverte, `close_consoles` la ferme.
- **Un prêt** : `Ui::show_loan(moment, Loan)` à chaque changement que dit la Station, `loan_mut` pour ce qui se lit, `loan_wrong` et `loan_ready` en réponse aux ordres `Order::Lend(LoanAsk)`, `leave_loan` à la fin. `View::over_video` : l'avis se pose sur la vidéo, le reste de l'écran est à la session. Les décomptes suivent `Loan::ends`, à l'heure de l'app.
- **Une session** : `Ui::set_session(Session)` dès la première image, puis à chaque changement ; `Board::arrival` (par `Ui::board`) une seconde après, pour dire où est le menu. Chaque choix revient en `Order::Session(Command)` ; ce qui est simple se voit tout de suite, l'app confirme ou corrige par le prochain `set_session`. `Ui::holds_input` : les touches sont à l'interface ; `Board::owns` : ce point aussi. Tout fermé, rien n'est posé sur l'image et rien ne se redessine. `Board::shortcut` (Ctrl + Alt + Maj), `Board::combo` ou `Board::toggle` (les quatre touches de la manette). Le verre ne floute rien : la vidéo est dans une autre texture (`Session::glass`, à `true` dans la vitrine seulement).
- **Les réglages dans une app** : une ligne est un `Row`, à sa clé stable (`codec`, `debit`, `reveilpar`…). Ce qu'elle dit vient du catalogue ; `named`, `values`, `refuse` et `off` disent ce qui est propre à l'appareil (les touches d'un clavier PC, un choix impossible et sa raison). Une ligne ou une rubrique absente ne se montre pas. Un choix sort en `Change::Set`, une action en `Change::Act` ; l'app répond en modifiant `Ui::sheet_mut`, ou par `test_step` et `test_offer` pour le test Auto. Pendant ce test, le bloc se dessine dans `Ui::block_area` : l'interface y est percée.
- **Toutes les tailles** : les maquettes grandissent d'un bloc ; ce qui reste de place se partage autour du contenu (`appli::bloc::margin`).
- **Images** : la charte est dans le binaire (`images`) ; tout le reste par son nom, avec `images::install` au démarrage et `cristal::set_picture`.

Essais : `cargo test -p kybernow-ui` (et `--features core`).
