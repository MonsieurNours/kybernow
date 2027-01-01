# KyberNow Link Google Play listing

English · [Français](play-store-fiche.md)

Text to copy into the Play Console for KyberNow Link on Android: phones, tablets and Android TV / Google TV in the same listing. App of the organisation account "LES LIGNES CLAIRES", package `fr.leslignesclaires.kybernow`, default language fr-FR, free, of type App. The number in square brackets is the text's length in characters, as the Play Console counts them.

Same rules as the App Store listing ([app-store-fiche.en.md](app-store-fiche.en.md), [app-store.en.md](app-store.en.md)):

- The core message is "your computer on all your devices". KyberNow's platforms are never listed.
- PlayStation appears only in text, with Sony's trademark notice and no logo.
- Lending the computer and KyberNow Share are in the app, but never mentioned in the listing or the notes.
- The tone follows [ton-du-site.en.md](ton-du-site.en.md).

Play's policies add their own rules:

- Plain text, no HTML or emoji.
- No "best", "#1", or "free" in the name, and no rankings.
- No all-caps headings: section titles stay in normal case.

## To settle before uploading a build (Play policies)

1. **Blocking: the app updates itself.** The manifest asks for `REQUEST_INSTALL_PACKAGES` and `UPDATE_PACKAGES_WITHOUT_USER_ACTION`, and `update/Updates.kt` downloads and installs `KyberNow-Link-Android.apk` from the published releases.
   - The "Device and Network Abuse" policy forbids an app distributed on Play from modifying or updating itself by any means other than Play.
   - `REQUEST_INSTALL_PACKAGES` is a permission that needs a declaration, and self-updating is not an accepted use.
   - A Play variant is needed (Gradle flavour or build option) without these two permissions and without the "Updates" screen in the app settings. It is the same idea as the `APPSTORE` option planned on the Apple side.
2. **Data safety: the device key.** With an account, the app sends the relay a device key and the device's name ("approved devices", [relais-prive-et-sso.md](relais-prive-et-sso.md), 3).
   - On Play this is a "device or other ID", and this draft declares it.
   - Apple's labels do not declare it: align both sides.
3. **Account deletion.** The page exists on the relay (`/compte/supprimer`, "Delete the account", after signing in), and the app leads there through App settings › Accounts › "Manage account". That is what Play asks for. A reviewer may delete the demo account: recreate it before each upload ([app-store.en.md](app-store.en.md), "App Review").
4. **PlayStation consoles.** Sony's protocol is recreated and the Sony account is read once in a web page.
   - Other PlayStation remote play apps are on Play.
   - An intellectual property complaint from Sony ("Intellectual Property" policy) would take the app or the feature down.
   - Keep the trademark notice, no logo, and no screenshot of a console or a PlayStation game.
5. **AGPL.** Play's distribution agreement does not add the usage restrictions that cause trouble on the App Store, and publishing AGPL apps there is common. The source code only needs to stay available (GitHub link in the listing and in the app, AGPL section 13). The risk is low, including for the code written after chiaki-ng.
6. **Android TV.**
   - Tick the "Android TV" form factor in Advanced settings › Form factors, and add TV screenshots (1920 × 1080). The 1280 × 720 banner is already in the app (`tv_banner`).
   - Google reviews the TV version separately. The manifest meets the basic requirements: `LEANBACK_LAUNCHER`, banner, touchscreen and camera not required, focus-driven interface.
   - A TV rejection does not block phones.
7. **No mandatory closed test.** The 20 testers for 14 days only apply to personal accounts created after November 2023; the organisation account is exempt.
8. **Target version.** `targetSdk = 36`: above the minimum Play requires today.

## Main store listing

### App name (30 max)

KyberNow Link [13]

### Short description (80 max)

1. **Your computer on your phone, tablet and TV.** [43] (recommended)
2. Use your PC or Mac wherever you are, for gaming and for work. [61]

### Full description (4000 max)

```text
KyberNow Link shows your computer on your phone, tablet and TV. Play your PC games in the living room, or pick up your desktop from the sofa or on the road. Everything runs on your computer: the app shows you its screen and sends it your touches, keystrokes and controller.

Getting started
Install KyberNow Station, which is free, on your Windows 10 or 11 PC, or on your Apple silicon Mac (macOS 15 or later). You can download it from www.kybernow.app. Then open KyberNow Link: the app finds your computer on the network. You add it with a six-digit code that you accept on the computer, or by scanning a QR code. If the computer is asleep, the app can wake it from your network.

A picture sized to your screen
The computer creates a display at your device's resolution and refresh rate: up to 120 Hz on a phone or tablet that shows it, and up to 4K on the TV. On an HDR screen, your games and desktop arrive in HDR. The sound follows your device, up to 5.1 and 7.1 through an amplifier. If the Wi-Fi drops, the app reconnects by itself.

Your games and apps from the home screen
Under each computer, find the game you just left, your favourites and the last ones opened. One tap opens the session and starts it. If the computer is asleep, the app wakes it first.

On your phone and tablet
Your finger works as a trackpad, or as the pointer if you prefer to touch the screen directly. Tap a text field on the computer and the keyboard opens by itself. An on-screen controller sits over the picture when you don't have your own. With a keyboard and mouse, the tablet works like a computer, and a stylus reaches the computer with pressure. Copied text moves between the two. You can also send your device's microphone and camera to the computer, for a video call.

On the TV
The whole app is navigated with the remote or a controller. Connect up to four controllers: each one is a player on the computer. The controller can also work as a mouse, with a pointer that is easy to see from the sofa.

Controllers
Xbox, DualSense and many other controllers are recognised, including the ones that clip onto your phone. On a Windows PC they arrive as an Xbox controller, which your games already know. The app of your choice can open on the computer when the session starts, and close when it ends.

For gaming or work
Each computer has its profiles: Game for the quickest response, Desktop for easy-to-read text, Max for the best picture, and Auto, which tests your network and suggests the right settings. You can also set everything yourself: resolution, refresh rate, bitrate and sound.

Away from home
Turn on access away from home in the Station's settings, and you can reach your computer from a hotel or a train, without opening any ports on your router. With an optional KyberNow account, your computers are waiting for you on each of your devices.

Your PS5 and PS4
KyberNow Link also shows your PlayStation console on your home network: play your PS5 and PS4 on your phone, tablet or TV, with a controller.

Free and secure
KyberNow is free and open source, with no account required, no subscription and no ads. The picture, the sound and your keystrokes are encrypted. At home, nothing goes through a server. Away from home, KyberNow's relay carries the connection without being able to read the picture or your keystrokes. The source code is on GitHub: github.com/MonsieurNours/kybernow.

PlayStation, PS5 and PS4 are trademarks of Sony Interactive Entertainment Inc. KyberNow is not affiliated with or endorsed by Sony.
```

[3527]

What changes from the Apple listing, according to [apps/android/README.en.md](../apps/android/README.en.md):

- Added: stylus (pressure only), clipboard, microphone and camera, controllers that clip onto the phone, full focus navigation on the TV, optional account.
- Removed: spatial audio, adding through iCloud, and resuming from the TV home screen (Google TV does not show that row).

## Category, tags and contact details

- **Type**: App. **Category**: **Tools**, like "Utilities" on Apple; second choice: Productivity. The app is not a game.
- **Tags** (up to five, picked from the Play Console list, which changes): Remote desktop, Remote access, Game streaming, Remote control, PC tools. Keep only the ones the list offers.
- **Email address** (public, required): `hello@kybernow.app`, the address already published on the site.
- **Website**: `https://www.kybernow.app/en/`
- **Phone**: none (optional).
- **Privacy policy**: `https://www.kybernow.app/en/legal/#confidentialite` (the same as for Apple; FR: `https://www.kybernow.app/mentions-legales/#confidentialite`). The Console takes one URL for the app: give the French one, the default language.

## Play Console questionnaires (draft)

### App access

"All or some functionality is restricted." Add instructions:

- **Name**: KyberNow demo account
- **Username**: `app-review@kybernow.app`
- **Password**: (left blank here, the author types it)
- **Any other information** (500 characters max):

```text
Our demo PC "PC-DE-MATTHIEU" stays on during review. Phone or tablet: tap "Connect an account", sign in with the account above in the page that opens (no two-factor code), then select PC-DE-MATTHIEU and tap "Connect" to get its full desktop. Android TV: "Connect an account" shows a code; open share.kybernow.app/tv on any device, sign in with the same account and enter the code. KyberNow Station is our free host app (www.kybernow.app).
```

[438]

### Ads

No, the app does not contain ads.

### Content rating (IARC)

- **Category**: "All other app types" (not a game, social network or media streaming app).
- **Violence, sexuality, language, controlled substances, gambling**: no. The app has no such content; it shows the user's own computer screen.
- **Can users interact or exchange content?** Yes: a computer can be shown to other people, with their voice if the host allows it. The questionnaire must be truthful, even though the listing does not mention it.
- **Shares location**: no.
- **Digital purchases**: no.
- **Unrestricted internet access (web browser)**: yes, to match the Apple answer (16+). The computer's screen can show an unfiltered browser.
- **Expected result**: PEGI 12 or 16 depending on the answers, with the "Users Interact" and "Unrestricted Internet" notices.

### Target audience and content

- **Age groups**: 16-17 and 18 and over, like Apple's 16+ rating. No group under 13: the Families policy does not apply.
- **Could the listing unintentionally appeal to children?** No.

### Data safety

**Does the app collect or share data?** Yes, it collects data, without sharing it with third parties. The data comes from KyberNow accounts, kept on the relay `share.kybernow.app`. The account is optional.

| Data type (Play) | Collected | Shared | Optional | Purposes |
|---|---|---|---|---|
| Personal info › Name (account name) | Yes | No | Yes (optional account) | App functionality, Account management |
| Personal info › Email address | Yes | No | Yes | App functionality, Account management |
| Personal info › User IDs (account ID) | Yes | No | Yes | App functionality, Account management |
| App activity › Other actions (synced computer settings: profile, format, bitrate, HDR) | Yes | No | Yes | App functionality |
| Device or other IDs (device key and name for approved devices) | Yes | No | Yes | App functionality, Fraud prevention, security and compliance |

- **Nothing else is collected.**
  - The picture, sound, microphone, camera, keystrokes and clipboard go to the user's own computer, end-to-end encrypted: the relay cannot read them, and Play does not count them as collected.
  - Computers, passwords and the PlayStation account (ID and online name) stay on the device, encrypted by the Keystore.
  - IP addresses in the relay's logs, kept a few days for security, are not used to locate the user: nothing to declare under location.
  - No crash reports sent, no usage analytics, no advertising.
- **Data encrypted in transit**: yes.
- **Data deletion**: yes. Request URL: `https://share.kybernow.app/compte/supprimer?lang=en` (sign-in required, then "Delete the account"; FR: without `?lang=en`). In the app: App settings › Accounts › "Manage account". The help text already says so: "Create an account, change its password or delete it: on the account's page."
- **Independent security review**: no.

When signed out, `/compte/supprimer` leads to the relay's sign-in page (`to_sign_in`). Still to check: whether it returns to the deletion page after signing in. Play requires the page to be reachable without installing the app.

### Government, financial, health, news and VPN apps

- Government app: no.
- Financial features: none.
- Health: none.
- News: no.
- VPN (`VpnService`): not used.

### Permissions

`CAMERA` and `RECORD_AUDIO` need no declaration form on Play: they are not restricted permissions. They appear in Data safety (exempt, see above) and must be explained to the user when requested, which the app does. Ready-made texts in case Play or a reviewer asks:

- **CAMERA**: "The camera is used to scan the QR code that adds a computer and, if you turn it on during a session, to send your camera's picture to your computer, which sees it as a webcam. Nothing is sent to the developer."
- **RECORD_AUDIO**: "The microphone is sent to your computer only when you turn it on during a session, so the computer sees it as a microphone (calls, games). It is requested the first time you turn it on. Nothing is sent to the developer."

The manifest's other permissions are ordinary: network, Wi-Fi, vibration, wake lock, multicast to find computers, `CAPTURE_KEYBOARD`, and `WRITE_EPG_DATA` for the Android TV home screen row. `REQUEST_INSTALL_PACKAGES` and `UPDATE_PACKAGES_WITHOUT_USER_ACTION` must be removed from the Play variant (see point 1 above).

### Android TV

Play does not ask for separate text for TV: the same listing is used. If a TV reviewer asks how to test, reuse the "Android TV" part of the app access instructions above. A sentence for the TV video or note, if needed:

```text
On Android TV, KyberNow Link is fully navigated with the remote or a game controller. The Back button opens the session menu; up to four controllers each become a player on the computer.
```

## What's new (first version)

```text
The first version of KyberNow Link on Google Play. Use your computer on your phone, tablet and TV, for gaming and for work.
```

[123] (500 max)


## What's new in 0.90

500 characters at most per language.

```text
A new interface, light or dark, from phone to TV.
• Connecting shows its steps and says what to check if needed.
• On touch screens, a small handle instead of the bar.
• The keyboard opens by itself on a text field.
• Settings sorted by place, with a search.
• Your games and apps on the home screen: one tap starts them.
• Bluetooth controllers respond better when the game makes them vibrate.
• Shield TV: picture and sound much closer to your commands.
```
