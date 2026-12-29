# Automatic keyboard

English · [Français](clavier-automatique.md)

On a device without a physical keyboard (phone, tablet, touch browser), tapping a text field on the computer opens the device's keyboard, with the right keys; leaving the field closes it. The rule and the texts of every app are in [link-ui.en.md](link-ui.en.md), “On touch”. Here: the protocol, what each part does, its limits, and where the trials stand.

## What people see

- **It opens only on the field they just aimed at**: a tap, a click or the Apple Pencil in the last 3 seconds, and the computer saw that click inside the field. A link, then a page that takes the keyboard by itself, opens nothing; nor does someone at the computer.
- **Opened by hand, it stays**: the computer closes only what it opened.
- **The keys follow the field**: text; password (nothing suggested or remembered); number; search (Return reads “Search”).
- **A tap on the picture no longer folds a keyboard the computer opened**: it goes to the computer, which says whether it left the field. So one can go from field to field. To fold it: the key at the end of the row, or the keyboard's own. A keyboard opened by hand folds on a tap, as before.
- **Lock screen**: it opens at the start of a session on a locked computer, otherwise at the first tap; a digit pad for a Windows PIN, with “ABC” (a PIN may have letters). It closes once the computer is unlocked.
- **In a browser**, the keyboard can open only during a tap: a “Keyboard” button comes next to the field, and goes with it.
- **The computer cannot tell** (a game, an app that says nothing, an earlier Station): nothing moves, as before.
- **A physical keyboard** connected: nothing opens while it is there.
- **Setting**: “Open the keyboard automatically”, on by default. Off, the app asks for nothing and the computer reads nothing.

## What is sent

The **kind** of field, and nothing else: not its content, its name, its place, nor the app it belongs to. Nothing of it is logged, on the computer or in the app; the Station's log only says that an app asked to know. The computer reads only the role of the element that has the keyboard, and whether it can be edited. Its place and that of the last click serve, on Windows and Mac, to say whether that click is in the field, and never leave the Station: only that yes or no does.

## Protocol (Kyber patch 0093)

1. The app adds `"text_field": 1` to its start request (`POST /kymux/start_session`), beside Kyber's own fields, like `uplink`. An earlier Station ignores it.
2. A Station that understands it then follows the field that has the keyboard, five times a second, and sends it to that app over Kyber's control channel: `HostEvent::TextField {kind, locked, clicks, clicked}`. While no app asks, nothing is read (“What it costs”, below).

| Field | Meaning |
|---|---|
| `kind` | `unknown` (the computer cannot tell), `elsewhere` (something other than text), `text`, `password`, `number`, `search`, `pin` |
| `locked` | the lock or sign-in screen shows |
| `clicks` | the computer sees the clicks: `clicked` can be relied upon, and it says again the field that gets one (Windows, Mac) |
| `clicked` | the last click, less than 3 s ago, is in this field |

The event is sent when it changes, when an app arrives or comes back, and **again when the person clicks in the field that already has the keyboard**: otherwise, tapping a field already chosen would open nothing. A field is said to be left only after two readings in a row: between two fields, the computer's keyboard is often nowhere for a moment. While nobody has clicked, the Station (Windows, Mac) says `unknown` from the start: a lock that comes later is thus not taken for the one a session starts on. Linux's says nothing before its agent's first answer.

**Different versions.** Recent app, earlier Station: the request is ignored, no event comes, the keyboard works as before. Earlier app, recent Station: it asks for nothing and receives nothing. A kind that a later version would add reads as `unknown`; an extra field is ignored.

**Rights.** The host and the friend the computer is lent to receive it; a guest only with “the keyboard and mouse”, as soon as they are given.

## What each Station reads

| Station | Source | Recognized |
|---|---|---|
| Windows | UI Automation (`GetFocusedElement`), on the desktop that takes the input; kycontroller runs as SYSTEM, so apps run as administrator too | editable field, a web page's editor, terminal: text; `IsPassword`: password; spinner: number; `searchbox` role: search. A read-only document or field: elsewhere |
| Windows, locked | LogonUI in a session that is locked or has nobody signed in; the way the account last signed in (`LogonUI` registry key) | the Windows Hello PIN: digits; anything else: full keyboard |
| Mac | Accessibility (`AXFocusedUIElement`), with the permission the Station already has; `CGSSessionScreenIsLocked` for the lock | `AXTextField`, `AXComboBox`, an `AXTextArea` that can be edited, and the terminal (Apple's, iTerm2): text; `AXSecureTextField`: password; `AXSearchField`: search; `AXIncrementor`: number |
| Linux | AT-SPI, by `kybernow-display text-field` (`server/linux/display-agent/src/text_field.rs`), which kycontroller runs while an app asks; logind's `LockedHint` | password role, spin button, terminal; any editable element: text |

## What it costs

Reading the field means asking the app that has the keyboard. The Station does so only **after a click, then while the keyboard is in a field**; before the first click, no app is asked anything. On Windows and Mac, nor does it read anything during **a full-screen game**: what Admin takes for a game (`foreground/state.json`, the state the game mouse already uses), in exclusive full screen or with the pointer hidden or held. The keyboard is then opened by hand. A word processor in full screen, which Admin may take for a game, keeps its pointer: the keyboard opens there.

Measured on 2026-12-28 in Windows 11 (virtual machine), over thirty seconds: 0.1% of a core without a click, about 1% when clicking without a pause from one field to the next in Edge.

**Edge, Chrome and Electron apps on Windows.** The first reading makes them build the accessibility tree of their pages, and they keep it until they are closed (checked in `edge://accessibility`: nothing before the first click, on afterwards, still on after two minutes without a reading). Nothing can turn it off from outside, nor recognise a page's field without asking. The effect stayed within the noise of the measurement: a 3,000-line page rebuilt in 41 to 79 ms before, 56 to 66 ms after. Magnifier or a password manager do the same. Nobody is concerned without a touch app connected and a click.

Known limits:

- **Chrome and Electron apps on Mac and Linux** say nothing until an accessibility tool is turned on: the computer cannot tell, the keyboard opens by hand. KyberNow does not turn it on for them.
- **Linux does not see where one taps.** The system (Wayland) tells no app. The Station only knows that a field has just taken the keyboard. So:
  - a field that takes the keyboard within the second after a tap opens it, even if the page chose that field;
  - an empty field that already had the keyboard does not open it when tapped: the keyboard button is still there;
  - a search opens the text keyboard.
- **Linux, at the start of a session**: an empty field chosen before the app arrived is known only at the first change.
- **Linux: never ask for an app's accessibility tree** (`Cache.GetItems`, which libatspi does). GNOME Shell 46 crashed on it during the trials, with a diagnostic tool. The agent only questions the element that just took the keyboard.
- **PIN**: Windows opens its screen on the way last used; if the person picks another one there, “ABC” or the keyboard button gives the letters.
- **iPhone and iPad in Safari**: the keys of a keyboard already open change only the next time it opens.
- The picture does not move up yet to keep the field in view: planned with each app's new look (0.90 redesign).

## The apps

The rule is written once, `kybernow_rules::keyboard` (`apps/core/rules/src/keyboard.rs`), a state machine with no clock and no system. `apps/core/src/keyboard.rs` ties it to the session: the left clicks and pen contact of the input chain, Kyber's event, and `Platform::on_keyboard`. The web client, without the core, has the same one in TypeScript (`server/web/src/link/autokeyboard.ts`); both replay the scenarios of `apps/core/rules/src/keyboard.json`.

| App | What it does |
|---|---|
| iPhone, iPad | opens and closes the system keyboard; for a PIN, a number pad drawn by the app (Delete, Enter, “Full keyboard”: iOS's own has no Return); “Close the keyboard” at the end of the row and below the pad. Settings › Controls, for the whole device, like “Touch” |
| Android (phone, tablet) | the same; folded by its own key, the row goes with it. Settings › Controls, per computer |
| Web client, on touch | a “Keyboard” button next to the tapped field; it closes when the field is left. Settings › Controls, for this browser |
| Mac, Windows | not concerned: these computers have a keyboard. On a Windows tablet without one, the touch keyboard is Windows' own |
| Linux, Steam Deck included | not concerned: the app has no on-screen keyboard in session; the Deck's belongs to Steam (Steam + X), and nothing lets the app close it |
| Apple TV, Android TV, LG | not concerned: no touchscreen; “Text” in the session menu remains the way. The protocol would serve them as it is |

## Trials

Tried on 2026-12-28:

- **iPhone (simulator) with a Linux Station (GNOME 46)**, full session: a field nobody aimed at opens nothing; text, password and number open the right keys, which follow from one field to the next; a button closes it, and the next field reopens it; folded by hand, it stays folded; locked screen: opened by a tap, closed on unlock.
- **Android (emulator, Android 17) with the same Station**: text, password and number, from one field to the next, a button closes it, the Back gesture folds it; with a physical keyboard, nothing opens. Done before the Station said whether the click is in the field; since then, compiled and automated tests.
- **Web client (Chrome as a touch phone) with the same Station**: the "Keyboard" button shows up, opens the keyboard, whose keys follow from one field to the next; a button closes it, and the next field offers it again; an empty field that already had the keyboard offers nothing (see the limits).
- **Reading on Windows 11** (the Station's code run on its own, as SYSTEM, without a session or an app): fields of a Windows window and of a page in Edge (text, password, number, search, editor, read-only, button), lock screen of an account with a password. Sixteen clicks out of sixteen said in the right place; a link, then a field that takes the keyboard by itself: `clicked` false. Forty passages from one desktop to another: no handle lost.
- **On Mac**, without a session: what Terminal and TextEdit answer to accessibility (Terminal's text cannot be “edited”: it is recognised by its name).
- Automated tests: the rule's 28 scenarios in the core and in the web client; the Station's tests on Mac and Linux, and those of the Linux display agent; exchanges between different versions.

Compiled, never tried in a session: the whole Windows Station; reading on Mac.

To try on real devices: iPhone, iPad (floating or split keyboard, keyboard plugged in then removed, Apple Pencil), Android phone and tablet, Safari on iPhone and iPad; with a Windows Station (PIN, apps run as administrator) and a Mac Station (Safari, Notes, locked screen); KDE Plasma; a loan and a guest.

Noticed, and older than this feature: with direct touch and a Linux Station, a click can land at the pointer's previous position, because Kyber sends the position and the button there through two separate devices. The keyboard then follows the field that was actually clicked; tapping again is enough.
