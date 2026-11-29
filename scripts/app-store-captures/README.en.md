# App Store screenshots

English · [Français](README.md)

The App Store screenshots of KyberNow Link (6.9" iPhone, 13" iPad, Apple TV), in French and English, stored in `brand/app-store/<language>/<device>/`. They are real screenshots of the app in demo mode, in the simulator, with a real Windows desktop instead of the session's test pattern, then set on a brand-coloured background under their caption.

## In one command

```sh
scripts/app-store-captures/build-apps.sh          # the app, built from a copy of the sources
scripts/app-store-captures/capture-windows.sh     # the Windows desktop ("Windows 11" VM)
scripts/app-store-captures/shoot-all.sh           # raw screenshots of the app
scripts/app-store-captures/compose.py             # staging, at Apple's sizes
```

Each step uses the previous one's output; any one can be rerun alone (for instance `compose.py` after a caption change). Git keeps the final images and the Windows captures (`brand/app-store/source/windows/`, made in the VM); the app's raw screenshots (`source/app/`) and the source copy (`.work/`) are rebuilt.

## The steps

**`build-apps.sh`** builds the iPhone/iPad app and the Apple TV app (Debug, simulator) from a copy of `apps/ios`, `apps/tvos` and `apps/macos` in `brand/app-store/.work/` (ignored by git). The repository is not touched. The copy gets four demo settings, read from the environment:

| Variable | Effect |
|---|---|
| `KN_DEMO_FRAME` | PNG image shown by the demo session instead of the test pattern (`app/DemoFrame.swift`), through the real Metal renderer |
| `KN_DEMO_HZ` | Screen refresh rate (120 for a ProMotion screen; the simulator stops at 60 Hz) |
| `KN_DEMO_PICTURES` | Folder of the home screen's computer pictures, `<computer name>.jpg` (a session's "last picture") |
| `KN_DEMO_HEVC` | 8- and 10-bit HEVC decoding, as on real devices (the simulator has none) |

Requires an up-to-date `Vendor/` in `apps/ios` and `apps/tvos` (`apps/apple/scripts/build-apple-mobile.sh ios|tvos`); check `pgrep KyberNow` before rebuilding it.

**`capture-windows.sh`** stages the "Windows 11" Parallels VM (signed in) through `windows/vm.sh`, which runs the PowerShell scripts of `windows/` in it (only `~/Downloads` is shared with the VM: they are copied to `kybernow-captures/` there):

- `prepare.ps1`: dark theme, default Windows wallpaper, no desktop icons, notifications off, a picture album in `Public\Pictures` (the path shown does not reveal the account name);
- `notepad-setup.ps1`: Notepad without spell checking, without restoring tabs, in Segoe UI;
- `display.ps1`: the screen resolution (2560 × 1440 for iPhone, 3840 × 2160 for iPad and Apple TV);
- `scene.ps1`: a scene (`bureau`, `document`, `dessin`, `notes`, `jeu`); the drawing (`assets/dessin.png`, made by `make-drawing.py`) and the notes (`assets/notes-fr.md`, `notes-en.md`) are our own;
- the game is SuperTuxKart 1.5 (free software), in demo mode (computer-driven karts), highest graphics, no Internet.

Each capture is cropped to the device's proportions, above the "Activate Windows" watermark of the unactivated VM (so without the taskbar). The full-screen game has no watermark: six moments per device (`<device>-jeu-<n>.png`), picked in `shoot-all.sh` (`KN_JEU_IPHONE`, `KN_JEU_IPAD`, `KN_JEU_TV`). Output: `brand/app-store/source/windows/`.

**`shoot-all.sh`** launches the app in the booted simulators (iPhone 18 Pro Max in portrait, 13-inch iPad Pro in landscape, Apple TV 4K) with the demo arguments (`-demo YES -skipLaunch YES`, `-screen …`), the language (`-AppleLanguages`), Apple's status bar (9:41, full battery) and each screen's Windows image. The iPhone session turns to landscape by itself. Output: `brand/app-store/source/app/<language>/<device>/<n>.png`.

**`compose.py`** sets each screenshot on the brand background (`gabarit.html`, rendered by headless Chrome), under its caption read from `docs/app-store-fiche.md` ("Légendes des captures" section), and checks the exact size. PNG without alpha.

| Device | Size | Orientation |
|---|---|---|
| 6.9" iPhone | 1320 × 2868 or 2868 × 1320 | portrait (home, adding) or landscape (sessions) |
| 13" iPad | 2752 × 2064 | landscape |
| Apple TV | 3840 × 2160 | landscape |

## Rules

From [docs/app-store.md](../../docs/app-store.md): real screenshots, a clean Windows desktop (nothing personal, no protected game featured), nothing from Sony, neither Android nor the other platforms. Nothing about lending or KyberNow Share on screen (the author's choice), except the "Lend the computer…" and "Share" buttons of the session bar and menu, always present in the app, left as they are. Windows is in French in the VM: the English screenshots show a French Windows, with English documents. The Apple TV Top Shelf is not filled in demo mode: Apple TV screen 5 shows the computer's settings.
