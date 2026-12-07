# Google Play listing visuals

English · [Français](README.md)

The Google Play visuals of KyberNow Link (phone, 7- and 10-inch tablets, Android TV), in French and English, stored in `brand/play-store/<language>/`. The screenshots are the real screens of the Android app (Compose), rendered without a device like its Roborazzi screenshots, with a real Windows desktop instead of the fake picture, then set on the brand background under their caption, as for the App Store ([scripts/app-store-captures](../app-store-captures/README.en.md)).

## In one command

```sh
scripts/play-store-captures/graphics.py   # icon, feature graphic, Android TV banner
scripts/play-store-captures/shoot.sh      # the app's screens (Robolectric + Roborazzi)
scripts/play-store-captures/compose.py    # staging, at Google Play's sizes
```

## The steps

**`graphics.py`** draws, with the app icon's drawing (`apps/android/scripts/app-icon.py`, taken from `apps/tvos/scripts/app-icon.py`):

| File | Size | Format |
|---|---|---|
| `icon-512.png` | 512 × 512 | 32-bit PNG (Google Play rounds the corners) |
| `feature-graphic.png` | 1024 × 500 | 24-bit PNG: the logo and "Your computer on all your devices", well under 20 % text |
| `tv-banner.png` | 1280 × 720 | 24-bit PNG: the launcher banner (`@drawable/tv_banner`) at a larger size |

**`shoot.sh`** copies `apps/android` to `brand/play-store/.work/` (ignored by git; the repository is not touched), without its native library (an empty file satisfies `preBuild`), adds the screens of `PlayShots.kt` to the copy's `Screenshots` class, then runs `./gradlew recordRoborazziDebug`. The computers are the App Store listing's ("Tour du bureau" online, "Atelier" offline); the Windows pictures come from `brand/app-store/source/windows/` (made in the VM by `scripts/app-store-captures/capture-windows.sh`), cropped to the screen's proportions (from the top for the drawing and the notes). Game moments: `KN_JEU_PHONE`, `KN_JEU_TABLET` (the iPad's 4:3 picture), `KN_JEU_TV`. JDK: `JAVA_HOME`, otherwise Android Studio's. Output: `brand/play-store/source/app/<device>/<language>/<n>.png` (ignored by git).

| Device | Rendered screen | Canvas |
|---|---|---|
| Phone | 411 × 914 dp (xxhdpi), portrait or landscape | 1080 × 1920, or 1920 × 1080 for sessions |
| 7-inch tablet | 960 × 600 dp (xhdpi) | 1920 × 1080 |
| 10-inch tablet | 1280 × 800 dp (xhdpi) | 2560 × 1440 |
| Android TV | 960 × 540 dp (xhdpi) | 1920 × 1080 |

**`compose.py`** sets each screen on the brand background (`gabarit.html`, derived from the App Store one, rendered by headless Chrome), in a dark frame with no device brand, under its caption read from [legendes.md](legendes.md), checks the exact size and saves a 24-bit PNG. Output: `brand/play-store/<language>/<device>/<n>-<name>.png`.

## Rules

Those of the App Store ([docs/app-store.en.md](../../docs/app-store.en.md)) and of Google Play: real screens, a clean Windows desktop, no protected game featured (the game is SuperTuxKart, free software), nothing about lending or KyberNow Share in the captions, no Sony logo (DualSense in text only), no third-party branded device, no "#1" or "best", no transparency except the icon. As on the App Store, the "Share", "Lend the computer…" and "Join with a code" buttons, always present in the app, are left as they are on screen; Windows is in French in the English screenshots, with English documents.
