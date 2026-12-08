# KyberNow Link on the LG Content Store

English · [Français](lg-content-store.md)

Submission kit for KyberNow Link (LG TVs, webOS) to the LG Content Store, through LG Seller Lounge (`seller.lgappstv.com`). It adds to the developer-mode install ([apps/webos/INSTALLATION.en.md](../apps/webos/INSTALLATION.en.md)), which stays available. Same listing rules as the App Store and Google Play ([app-store-fiche.en.md](app-store-fiche.en.md), [play-store-fiche.en.md](play-store-fiche.en.md)):

- The core message is "your computer on this TV". We never list KyberNow's platforms.
- PlayStation appears only as text, with Sony's trademark notice, no logo and no console screenshot.
- Lending the computer and KyberNow Share are in the app, but never mentioned in the listing.
- The tone follows [ton-du-site.md](ton-du-site.md).

**Status (2026-12-08)**: submitted to LG QA on 2026-12-07 (Seller Lounge: "App Packaging Request"), store package 1.12.2. What was submitted:
- 75 chips from webOS 5 to webOS 27 (no cars, appliances or hotel set-top boxes), SDK 5.0.0, 1920 × 1080 resolution only: the app will not reach Full HD TVs until a 1280 × 720 file is added.
- 189 countries: every available country except mainland China and Russia (LG requires a Russian listing for Russia). Languages: French and English.
- Category Life › Utility, 16+ everywhere, Brazil rating "All" (questionnaire), billing "Not Applicable", no ads, no geo-blocking.
- Declared data: account ID, device ID, name, e-mail, app activity, for app functionality only, nothing shared, stored in France; privacy: link to the website page.
- Test Info: UX scenario [brand/lg-store/KyberNow-Link-UX-scenario.pdf](../brand/lg-store/KyberNow-Link-UX-scenario.pdf) (rebuilt by `brand/lg-store/ux-scenario.py`), tester note, demo account.
- Self-check list: 39 "Pass", 14 "N/A" (ads, terms, sign-up, search, age, payment, colour keys, playback controls, subtitles, resume, DRM).

Form pitfalls: saving many chips freezes the page for several minutes, but the server saves row by row; "File Re-Upload" does not work (delete the rows, then "File Upload" again); a file over 10 MB is dropped by hand.

## The store build of the app

It is built separately, in its own build folder:

```bash
apps/webos/scripts/build.sh --store
```

The package lands in `apps/webos/dist/store/fr.leslignesclaires.kybernow_<version>_arm.ipk`. The `store` build option (`apps/webos/Cargo.toml`) changes three things compared with the developer-mode build:

- **Updates**: the store handles them. The app no longer looks for a new version on GitHub. The "Versions offered" setting (betas) is gone. Under "Version", the help reads "Updated by the LG Content Store".
- **Private libraries**: the hook on LG's media player (`src/starfish_hook.c`), used only for logging, is not compiled. The binary no longer exports any `StarfishMediaAPIs` symbol.
- **App folder**: `/media/developer/temp/kybernow`, specific to developer mode, is no longer tried. Settings go to `$HOME/conf`, otherwise `/tmp/kybernow`.

**Version**: LG refuses versions below 1.0.0. The store package therefore carries the project version with its first number raised by 1 (0.12.2 becomes 1.12.2, a future 1.0.0 will become 2.0.0), always increasing. The app still shows the project version. When uploading, answer **NO** to "Notification for using appinfo.json": otherwise Seller Lounge takes the 130 × 130 icon from the package and refuses to save ("Upload 400 x 400 pixels and greater icons only").

The App ID does not change: `fr.leslignesclaires.kybernow`, the same as in developer mode. On a TV, the store build therefore replaces the developer-mode build, and the other way round.

**To check on a TV before submitting** (the store package also installs with `ares-install`, in developer mode):

1. The settings folder. In developer mode, `HOME` (`/media/developer`) is not open to the app: the store build falls back to `/tmp/kybernow` there, which is emptied at reboot, as expected. Installed by the store, `HOME` must point to an app folder that survives a reboot. Only a store install shows it: if added computers disappear after a reboot, QA will reject the app.
2. 5.1 Dolby sound: it goes through `libNDL_esmedia.so.1` (`NDL_ES_*`). Check that the library also loads outside developer mode. Otherwise the app falls back to stereo on its own (fallback already in place).

## Before submitting: ask LG

Submitting a native IPK is open, but QA may refuse the use of the NDL decoder (picture) and of `NDL_ES_*` (Dolby sound). A question in Seller Lounge › 1:1 Q&A avoids a rejection after several weeks. Ready-to-send text:

```text
Subject: Native app using NDL DirectMedia — eligibility for the LG Content Store

Hello,

We are preparing the submission of KyberNow Link (app ID fr.leslignesclaires.kybernow), a native webOS app (C/Rust, armv7) that shows the user's own computer on the TV with low latency, for games and desktop use. The computer runs our free host app; the TV app receives an encrypted HEVC/AV1 video stream over the home network.

To reach low latency the app uses:
- the NDL DirectMedia API (NDL_DirectMediaInit, NDL_DirectVideoPlay, NDL_DirectVideoSetHDRInfo) for video, as documented for native apps;
- optionally, NDL_ES_* from libNDL_esmedia.so.1 to send E-AC-3 5.1 audio to an AV receiver; if it is not available the app falls back to stereo through SDL;
- SDL2 for input (Magic Remote, keyboard, Bluetooth game controllers).

It targets webOS 5 (2020) and later. Could you confirm that a native app using these APIs is eligible for the LG Content Store, and whether a partnership agreement is required? We would also welcome any guidance on the chipsets to select and on test devices.

Thank you,
Les Lignes Claires — hello@kybernow.app
```

## The form, section by section

Read in Seller Lounge on 2026-12-07. The Display, Service, Feature and Test Info sections open as you fill in the form: complete this page once they have been seen.

### File Upload

- **App ID**: `fr.leslignesclaires.kybernow`. It is final once published, and follows LG's rules (lowercase, dots, no `com.lge`).
- **Service Platforms**: webOS only (not NetCast).
- **File**: the IPK from `dist/store/`. The type (Native) is read from the package.
- **Chipset**: a single armv7 binary serves every chip, and LG's 64-bit chips run 32-bit code. Pick every chip of webOS 5 and later, then "Add File". Revisit with the list and LG's answer.
- **SDK Version**: "2020 and later" (webOS 5 at least, because of the NDL decoder).
- **Resolution**: "1920,1080 : (UHD device)", the app's graphics plane. On Full HD TVs the graphics plane is 1280 × 720, while the app's interface is drawn at 1920 × 1080. Check before also ticking "1280,720".

### Images

Files ready in [brand/lg-store/](../brand/lg-store/):

| Field | File | LG's rule |
|---|---|---|
| App Icon | `icon-400.png` (400 × 400) | Square, solid background colour without gradient, centred logo, 400 × 400 or more, JPG or PNG |
| App Tile Color | `#05070A` | Same as the icon background, and as `iconColor` in `appinfo.json` |
| Screenshots | `screenshots/*.png` (1920 × 1080) | At least 3, at most 6, the first one is the primary |
| Splash Screen Background | `splash-1920x1080.png` | 1920 × 1080, JPG or PNG |
| Launcher Background | (optional) | Left empty |

The store icon comes from the brand guidelines through `apps/webos/scripts/images.py`: the symbol without its neon glow, on solid ink. The launcher icon (`webos/icon.png`) keeps its glow, which LG refuses on the store icon.

The current screenshots are the interface previews (`apps/webos/screenshots`), with placeholder computer pictures. For the listing, real captures taken on the TV work better: a game in session, the Windows desktop, the session menu, the home screen. Never show a PlayStation console or game.

### Service Country Info

- **Countries**: "Select Available Countries", then untick China (China, CNTV, WASU), as for the App Store (174 countries without China).
- **Data storage country**: France. The `share.kybernow.app` relay is hosted by Scaleway, in Paris.
- **Privacy policy**: plain text, no link. Ready-made text below.

### Display Info (listing)

- **Title**: KyberNow Link
- **Category**: Utilities, otherwise Lifestyle depending on LG's list. Not Games: the app is not a game.
- **Short description**: "Your computer on this TV, for gaming and for work."
- **Description**:

```text
KyberNow Link shows your computer on your LG TV. Play your PC games in the living room, pick up your desktop from the sofa. Everything runs on your computer: the app shows you its screen and sends it your gestures, your keystrokes and your controller.

Getting started
Install KyberNow Station, free, on your Windows 10 or 11 PC, or on your Apple silicon Mac (macOS 15 or later). Download it from www.kybernow.app. Then open KyberNow Link: the app finds your computer on the network, and you add it with a code you accept on the computer.

A picture sized for your TV
The computer creates a display at your TV's resolution and refresh rate: up to 4K at 120 Hz, in HDR on models that show it. Sound follows your setup, up to 5.1 Dolby to an AV receiver.

With the remote and a controller
The whole app works with the remote. The Magic Remote is your mouse. Connect up to four Bluetooth controllers: each one is a player on the computer, with rumble. A keyboard and a mouse work too.

Play or work
Each computer has its profiles: Game for the fastest response, Desktop for sharp text, Max for the best picture, and Auto, which tests your network and suggests the right settings.

Away from home
With a KyberNow account, optional, your computers wait for you on the TV, even when they are somewhere else.

Your PS5 and PS4
KyberNow Link also shows your PlayStation console on your network, with a controller.

Free and safe
KyberNow is free and open source, with no required account, no subscription and no ads. The picture, the sound and your keystrokes are encrypted. The source code is on GitHub: github.com/MonsieurNours/kybernow.

PlayStation, PS5 and PS4 are trademarks of Sony Interactive Entertainment Inc. KyberNow is not affiliated with or endorsed by Sony.
```

- **Website**: `https://www.kybernow.app/`. **Support**: `hello@kybernow.app`.
- **Price**: free, no in-app purchase.
- **Age**: as on the App Store, 16 and over. The computer's screen can show any content, including an unfiltered web browser.

### Feature Info

- **Remote**: "Both Magic and general remote". The app works with the arrow keys, and the Magic Remote acts as a pointer.
- **Controllers**: yes (Bluetooth, up to four). **Keyboard and mouse**: yes. **Voice**: no.
- **Network**: required (local network, Internet for accounts).

### Test Info (for LG's QA team)

The tester needs a computer that is on: the App Store demo computer, reached through the relay.

- **Account**: `app-review@kybernow.app`, without two-factor authentication. The author types the password; it is never written here.
- **Demo computer**: PC-DE-MATTHIEU, on during the whole review. Before submitting, run `kybernow-relay accounts demo` on the relay again, which restores the session right ([app-store.en.md](app-store.en.md), "App Review").
- **Instructions**:

```text
KyberNow Link shows the user's own computer on the TV. Our demo PC "PC-DE-MATTHIEU" stays on during the review.
1. Open KyberNow Link and select "Connect an account": the TV shows a code.
2. On a phone or computer, open share.kybernow.app/tv, sign in with the test account (no two-factor code) and enter the code.
3. Back on the TV, select PC-DE-MATTHIEU and press OK ("Connect"). The PC's desktop appears; the Magic Remote moves the pointer.
4. Press Back to open the session menu (settings, controller, disconnect).
A Bluetooth game controller, if available, can be paired in the TV settings: it becomes a player on the PC.
```

### Self-check list

To fill in in Seller Lounge (Support › Self-check list) after going through it on a TV, with the store build. Known sensitive points:

- **Back key**: in the app, it goes up one screen. In session, it opens the session menu. On the home screen, it quits the app right away, without asking for confirmation: check in LG's list whether an exit confirmation is required.
- **TV standby and wake**: the session resumes or closes cleanly.
- **No network**: clear messages, no black screen.
- **Texts**: full FR and EN ([i18n.en.md](i18n.en.md)).

## Privacy policy (text for LG)

LG only takes text. The summary below follows [the website page](https://www.kybernow.app/en/legal/#confidentialite) and what the store build actually sends:

```text
KyberNow Link — Privacy policy (Les Lignes Claires, France)

At home and without a KyberNow account, the app sends nothing to Les Lignes Claires: the picture goes directly from your computer to your TV, encrypted.

When you reach your computer from outside your home, or share it, the connection goes through the KyberNow relay (share.kybernow.app), run by Les Lignes Claires in France. The picture, sound and inputs stay end-to-end encrypted: the relay cannot read them. The relay keeps IP addresses in its logs for a few days.

If you create a KyberNow account (optional), the relay keeps your name, email address and language, your password as a hash only, the names of your devices and computers, who you open them to, their synced settings, and a security log (12 months, IP addresses erased after 7 days). The TV is registered with a device key and its name. This data is used to run your account and protect the service, never for advertising or tracking, and is never sold. Service emails are sent through SendGrid (Twilio Inc., USA).

If you choose "Send the log" in the app settings, the app's log is encrypted on the TV and left on the relay for your phone to pick up through a QR code. The relay cannot read it; it is deleted as soon as it is downloaded, or after one hour.

If you add a PlayStation console, the app opens Sony's sign-in page; KyberNow never keeps your password. The account ID and nickname are kept on the TV only.

You can export your data or delete your account at any time at share.kybernow.app/compte/supprimer. Contact: hello@kybernow.app. You may also contact the CNIL (France).
```

"Send the log" follows the relay contract ([relais.md](relais.md), "Dépôt d'un journal"): encrypted on the TV, single use, deleted after one hour.

## UX scenario

If QA asks for it, a short document in English, with screenshots:

1. First launch: three-screen welcome (your computer on this TV, the Station to install, the optional account).
2. Adding a computer found on the network: six-digit code accepted on the computer.
3. Or "Connect an account": a code to enter at `share.kybernow.app/tv`.
4. Session: the computer's screen in full screen. Back opens the menu (quality, controllers, shortcuts, disconnect).
5. App settings: language, sound (Auto, Stereo, 5.1 Dolby…), controllers, accounts, about (AGPL-3.0 licence, send the log).

## Open points

- **LG's answer** on NDL and `NDL_ES_*`: everything else depends on it.
- **AGPL**: LG's distribution agreement has not been read. If it adds usage restrictions incompatible with the AGPL (as some fear for the App Store), this must be settled before publishing. The source code stays available (GitHub link in the listing and in the app).
- **Sony**: as on Play, an intellectual property complaint would remove the PlayStation feature. Keep the trademark notice, no logo.
- **Publishing**: `release.sh` does not build the store version. Each store update is submitted by hand in Seller Lounge and goes through full QA again. Nothing is published without the author's approval.
