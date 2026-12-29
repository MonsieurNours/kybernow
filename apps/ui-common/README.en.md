# kybernow-ui — the common interface of Linux and LG TVs

[Français](README.md)

The KyberNow Link apps for Linux (`apps/linux`: desktop, Steam Deck, living room, KyberNow Link OS) and for LG TVs (`apps/webos`) draw their interface themselves, and that interface builds without the core or SDL (screenshots, tests on the Mac). What they each wrote, word for word, is here (27/11 audit, LINAPP-42 and WEBOS-26, phase 2c).

| Module | Contents |
|---|---|
| `i18n` | The app's language (`english`, `set_english`, `resolve` of the Auto / Français / English setting, `force_english` for tests), `tr("…", "…")`, `de` (“d'Atelier”, “de Bureau-Salon”), `settings_for`, `decimal`; **`core_text(key, params)`**: a text from the core's catalogue (`apps/core/src/i18n/*.json`, read as is), word for word the same as in the other apps |
| `time` | Local time (`localtime_r`), day and month names, `hour_label` (“6:30 PM”), `weekday_label`, `date_label` (“November 26”), `relative_day` (“today”, “yesterday”) |
| `autotest` | The Auto profile test panel: `StepState`, `Step`, `Choice`, the waiting steps and the relay (core catalogue), “Chosen by the test of {date} ({network}).”, the texts of the “Bitrate” card and of the banner |
| `station_offer` | The Station update offered by the app: what the core computes, kept by the interface (`StationOffer`, `OfferBanner`), the home banner, the notice after an app update, their texts |
| `share` | A guest's role and rights (`ShareRole`, `ShareMove`), the picture quality, the state of a share's relay and its wait (`ShareRelay`, `relay_wait`, `RELAY_LINK_WAIT`), availability, the small texts |
| `lend` | Lending: a friend's computer's state, borrowing and its session, the host's view and its requests, the code and its link, invitations, their texts |
| `shortcuts` | Shortcuts (docs/link-ui.en.md, "Shortcuts"): `sheet` (the list and its sections), `reminder` (the first picture's short notice and its icon), `texts` (entry, tooltip, settings section), `chord`, `REMINDER_SECONDS`, from the `Context` each app gives: the rules of `kybernow_rules::shortcuts`, the texts of the core's catalogue (`shortcuts.*`, through `core_text`). Tests in French and English (Linux at a desk and in the living room, from settings, LG with the remote, with a controller, in a PlayStation game; no catalogue key left as is, no ⊞ sign, which Linux's and LG's fonts lack) |
| `from_core` | `core` feature, for the device layer: the core's role, quality and relay in these types |

What stays in each app: what concerns its screen, focus and actions (`App`, `Target`, `Screen`), and drawing (Linux's canvas follows the screen scale and HiDPI, LG's the TV's 1080p output: only a few bricks are alike).

Rules without text come from `kybernow-rules` (`apps/core/rules`); the device layer's functions that only depend on the core are in the core (`share::join_relays`, `relay::session_end_text`, `input::keymap::scancode_of_usage`).

## The 0.90 screens

Both apps show the mock-ups of `docs/refonte-0.90/cristal` **from their own style sheets**: nothing is measured again by hand. Three layers, without SDL or the core:

| Module | Contents |
|---|---|
| `cristal` | The visual base, in pure Rust: a subset of CSS (`css`, `style`), layout (`mise`: flex, grid, blocks, with `taffy`), the letters of the brand's variable fonts (`lettres`, `lignes`, with `harfrust`), pixel drawing the way Chrome does it (`peint`, `aire`, `pixels`, with `tiny-skia`), pictures and their memory (`galerie`), motion (`anime`, computed by `kybernow_rules::motion`; `couches`: what moves as one piece), and `fenetre`: focus, pointer, scrolling, frames to redraw. The rules found in Chrome are commented where they apply |
| `vues` | The screens: pure functions, from what is read to a template (`html!`, which always escapes) made of the mock-ups' elements and classes. `dispo` is **the only place** that says which features are available: when `false`, the showcase shows them, the app never does |
| `vues::consoles`, `vues::consoles_reglages`, `vues::dessin_manette` | A PlayStation console: its home, connecting, the end of a game, its settings; the “pair”, “accounts”, “send” and “receive” sheets; the drawn controller, also used to try one |
| `vues::pret` | Lending, moment by moment, for the friend and the host; the notice laid over a session |
| `vues::parcours`, `vues::manette` | The journeys (adding, failures, ends of a share, account): `Ui::show_step`, `Ui::failed`, typed text in `Form`; the button legend for the controller in hand |
| `vues::session`, `appli::session` | In-session controls: bar, floating button and its column, living-room bar, panels, notices, centred questions, a game on a console. `Session` (what the app knows, values already worked out), `View` (what is open), `Board` (gestures, delays, notices drawn from what changes), `Command` (what is asked for, through `Order::Session`) |
| `appli` | The app on screen: `World` (what the app knows), `Ui` (what is shown, every gesture, the surfaces, the block and the dive through `kybernow_rules::block`), `Order` (what is asked of the device layer). Mouse, keyboard, remote and controller all go through `Event` |
| `vues::reglages*`, `vues::manettes` | Settings, on a desktop, a TV and a handheld, and controllers (try-out, HDR, Auto test). The list is data: the app fills `World::sheets` (one `ComputerSettings` per computer), `World::app`, `World::handheld` and `World::pads`, then receives `Order::Settings` and `Order::Pads` |
| `textes` | The texts, read from `apps/core/src/i18n/ecrans`: `tx("link.home.connect")` |
| `vitrine` | `vitrine` feature, never shipped: the bench catalogue's gestures played on the real screens, on a simulated clock, with the block drawn off screen |

- **An up-to-date sheet**: `styles/cristal.css` is taken from the mock-ups, `node apps/ui-common/outils/feuille.mjs` (`--verifie` in CI). Our few additions are in `styles/app.css`.
- **One more screen**: a function in `vues`, its state in `appli`, then `node tests/maquettes/banc.mjs essaie linux '<screen>'`. `cargo run --release -p kybernow-ui --features vitrine --example vitrine -- <list.json>` is faster while working.
- **The engine itself** is checked without an app: `outils/dom.mjs` takes each mock-up's tree out of Chrome, `--example maquettes` draws it again, `--example loupe` compares closely. `--example cout` measures every gesture, stage by stage ("What a gesture costs").
- **Cost**: at rest, nothing is computed; only the frames that change are redrawn. The block is drawn by the graphics card (`apps/block`).
- **A name in another alphabet** takes the first system font that has it (`lettres::fallback`), one per script, its file mapped into memory; a character nobody has (an emoji) is removed from the text, with no empty box and no double space.
- **In an app**: `apps/linux/src/crystal.rs` shows how. On every turn: `Ui::set_world` if anything changed, `connecting`, `stage`, `first_image`, `failed` or `session_over` depending on the session, then the orders. What the mockups do not show goes through `Machine::commands`, `problem`, `banner` and `door`. `apps/linux/src/device/crystal.rs`: the texture whose changed rectangles alone are sent again, the block between the video and the interface.
- **A console**: the app fills `World::playstation`, calls `Ui::show_console` (or `open_consoles` from “Add”), plays the `Order::Console(ConsoleAsk)` orders, and answers with `signed_in`, `paired`, `sent`, `receiving`, `received`, `searched`, `heard`. The game follows `stage`, `first_image`, then `console_over`, `console_failed` or `console_left` (cancelled, never started). `console_sheet` tells the open sheet, `close_consoles` closes it.
- **A loan**: `Ui::show_loan(moment, Loan)` each time the Station reports a change, `loan_mut` for what is read, `loan_wrong` and `loan_ready` in answer to the `Order::Lend(LoanAsk)` orders, `leave_loan` at the end. `View::over_video`: the notice lies on the video, the rest of the screen belongs to the session. Countdowns follow `Loan::ends`, on the app's clock.
- **A session**: `Ui::set_session(Session)` from the first picture, then on every change; `Board::arrival` (through `Ui::board`) a second later, to say where the menu is. Each choice comes back as `Order::Session(Command)`; simple ones show at once, and the app confirms or corrects with the next `set_session`. `Ui::holds_input`: keys belong to the interface; `Board::owns`: so does this point. With everything closed, nothing sits over the picture and nothing is redrawn. `Ui::shown`: something is drawn; when false, the app presents the video alone. `Ui::owns`: this point belongs to a control, loan notices included. `Board::shortcut` (Ctrl + Alt + Shift), `Board::combo` (the controller's four buttons; `outside`: the app recognises them while everything is closed) or `Ui::toggle_menu`, which first gives the choice to a waiting notice. `Reply { act: "app" }`: a notice of the app's own, answered through `Command::Answer`. The glass blurs nothing: video lives in another texture (`Session::glass`, `true` in the showcase only).
- **Settings in an app**: a line is a `Row` with a stable key (`codec`, `debit`, `reveilpar`…). Its words come from the catalogue; `named`, `values`, `refuse` and `off` carry what belongs to the device (the keys of a PC keyboard, an impossible choice and its reason). A missing line or section is not shown. A choice comes out as `Change::Set`, an action as `Change::Act`; the app answers by changing `Ui::sheet_mut`, or with `test_step` and `test_offer` for the Auto test. During that test, the block is drawn in `Ui::block_area`: the interface has a hole there.
- **Any size**: the mockups grow as a whole; the room left over is shared around the content (`appli::bloc::margin`).
- **Pictures**: the brand's are in the binary (`images`); everything else goes by name, with `images::install` at startup and `cristal::set_picture`.

### What a gesture costs

Everything is drawn by the processor: one frame too many shows on a Raspberry Pi 3 or a television.

- **What moves as one piece has its layer** (`couches`): a page going down, a tile growing, a surface opening, a scrolling area are drawn once, then placed where they are at that moment. During a motion, placing is rounded to the pixel and a large blur is computed small. **Once still, everything is redrawn to the letter**, an eighth of a screen at a time, one piece per frame: a gesture that comes meanwhile does not wait. A test compares, pixel by pixel, the screen reached in small steps with the same one drawn in one go, for each thing that is kept.
- **Nothing is computed twice**: an element's rules, its style, the layout as long as no place changes, the scene as long as nothing moves, halos, shadows, gradients and pictures at their size, wherever they are placed.
- **A device that cannot keep up** (over 45 ms per frame, layout included, four times in a row) finishes that gesture without motion: the final screen comes at once. The next gesture tries again, with two slow frames at most if the one before could not keep up.
- **Picture memory is bounded** (`galerie`): a share of the machine's (38 MB on a Raspberry Pi 3, 128 at most), set with `cristal::set_memory`. A picture is kept at the size it is shown. **An app gives `images::install_reader`**: the size is read from the file header and the pixels are decoded on two other threads, only for what is shown; the interface never waits, each picture appears when it is ready. Beyond that, the least recent ones are reduced further; if one of them comes back on screen, it is in `cristal::wanted_pictures()`: the app reads it again on another thread and gives it back with `set_picture`. What drawing derives from them takes half as much again. 300 covers browsed: 46 MB with a limit of 38 (341 before).

The **budget** is counted in millions of instructions (Mi): unlike time, the load of the machine does not change it. The test `cristal::cout::tests::budget` checks it (`BUDGETS`, in `cout.rs`), on Mac and on Linux: where the processor does not give its count (a virtual machine, those of the CI), its time is used, measured against a calculation whose instructions are known, with some more margin; and `--example cout budget` does so strictly, in a release build.

| Gesture, on a television (1920 × 1080) | Middle frame | Worst | Mac M4 Max | Raspberry Pi 3 | LG |
|---|---|---|---|---|---|
| One focus step | 35 Mi | 100 Mi | 2 ms, 6 at worst | 40 ms, 110 at worst | 18 ms, 50 at worst |
| The page goes down or up | 27 | 90 | 2, 6 | 30, 100 | 14, 45 |
| "See all" opens or closes | 75 | 130 | 5, 8 | 83, 145 | 38, 65 |
| One step in its grid | 35 | 75 | 2, 4 | 39, 83 | 18, 38 |
| Another computer | 110 | 185 | 6, 10 | 120, 205 | 55, 93 |
| Connecting | 10 | 120 | 1, 8 | 11, 130 | 5, 60 |
| One step in a grid of 300 titles | 50 | 180 | 3, 10 | 55, 200 | 25, 90 |
| "See all", 300 titles | 100 | 215 | 6, 12 | 110, 235 | 50, 110 |

| Gesture | Computer (1280 × 800) | Handheld (1280 × 800) |
|---|---|---|
| One focus step; a button under the pointer | 3 Mi, 8 at worst | 26, 75 |
| "See all" opens or closes | 45, 85 | 55, 115 |
| "See all", 300 titles | 80, 235 | 75, 220 |
| Search opens or closes | 55, 85 | |
| Another computer | 80, 110 | 70, 135 |
| Connecting | 8, 100 | 8, 98 |

No frame goes over 16 ms on this Mac. "See all" arrives in pieces of sixty titles, one per frame.

This Mac runs 18 Mi per millisecond. The two other columns are **estimated, not measured**: the Raspberry Pi 3 (Cortex-A53, 1.2 GHz, same instruction set as the Mac) finishes a little under one instruction per cycle and its memory is slow, that is 1.1 ms per Mi, twenty times this Mac; an LG television (Cortex-A73 class, 32-bit), 0.5 ms per Mi, nine times this Mac. Sending the frames to the graphics card is not included.

Tests: `cargo test -p kybernow-ui` (and `--features core`).
