# The KyberNow Station icon

English · [Français](icone-station.md)

Next to the clock on Windows and Linux, in the menu bar on the Mac. Since 0.90 it shows the same thing everywhere, worked out once. Mockups: [SYSTEME.md](refonte-0.90/SYSTEME.md), “Next to the clock” scene.

## What it shows

| State | Sign | When |
|---|---|---|
| Stopped | an outline only | Station stopped, missing, or starting, stopping, updating |
| Attention | exclamation mark | a request is waiting (access, borrowing, guest), Admin open remotely, a Mac permission missing, Admin silent, restart pending, relay unreachable while it is used away from home |
| Recording | solid circle | the session is being recorded |
| Lent | person | the computer is with a friend |
| Session | thick band | a device is connected, or guests are watching a screen shared from here |
| Update | arrow | a version is ready and nobody is connected |
| Idle | the other half as an outline | the rest of the time |

**An extra display** ([ecran-en-plus.en.md](ecran-en-plus.en.md)) shows in the panel as long as it is there: “iPad is a display of this computer”, and “Remove”. When the device offered itself (`here` is `false` in Admin's state), a system notification says so too. “Add a display” gives the devices that are ready, one button per side.

One sign at a time, in this order. One colour: black or white depending on the bar.

## Gestures

| System | Click | Right click |
|---|---|---|
| Windows | panel | Windows menu |
| Mac | panel | macOS menu (Ctrl + click too) |
| Plasma, GNOME with AppIndicator | menu | menu |
| GNOME without the extension | no icon: KyberNow Station, among the apps, opens its window; its right click gives Admin, share, lend | |

On Linux the panel is a small window: under Wayland an app does not choose its place on screen. Without WebView2 on Windows, the menu does everything and confirmations use a message box.

KyberNow Link's icon on Windows uses the same page (`server/tray/panel`), with its own views (`apps/windows/src/panel.rs`): a change here shows in both.

Keyboard: arrows to move, left to go back, Escape to go back then close.

## Where the code is

| Part | Where |
|---|---|
| What is shown: state, texts, menu, notices, and what each button asks for | `server/tray/view` (Rust, no system calls); in C for the Mac (`src/ffi.rs`) |
| The panel's page | `server/tray/panel`; colours, icons and motion taken from `brand/v3` |
| Windows and Linux: polling, actions, window, menu | `server/tray/src` (`model.rs`, `app.rs`, `panel.rs`, `os/`) |
| Mac | `server/macos/menubar` (`Model.swift`, `Panel.swift`, `main.swift`) |

**Adding a line or a notice**: in `view/src/pages.rs`, `menu.rs` or `notices.rs`, with its text. The three systems get it at once. A new request goes into `command.rs`: a call to Admin needs nothing else.

**Texts**: those of the mockups in `apps/core/src/i18n/ecrans/system.*.json`; the others in `view/i18n`.

## Lightness

- The loop sleeps while nothing changes; one check every 2 s (6 s on the Mac with the panel closed). The display is only redone when the state changed.
- The web view only exists from the first click, and is released 2 min after closing.
- Linux: one `systemctl` per check instead of two.

## What it asks Admin

Routes `/api/local/…`, with the local token and the pinned certificate. New: `recording` in `/api/local/state` (running, duration, folder, last video), the code of an access request (except during a loan), `POST /api/local/recording/stop`, and `POST /api/local/startup` (Linux: Admin holds this setting). Accepting a device is still done in Admin.

## Trying it

- Bench: `node tests/maquettes/banc.mjs essaie station-windows` (`station-mac`, `station-linux`).
- Without a Station: `node server/tray/view/vitrine/faux-admin.mjs <folder>` plays an Admin in every situation of the mockups.
- Mac: `server/macos/menubar/essai.sh <folder>` builds a separate icon that touches neither the services nor the data of the real Station.
