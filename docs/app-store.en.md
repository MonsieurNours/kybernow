# KyberNow Link on the App Store

English · [Français](app-store.md)

KyberNow Link for iPhone, iPad and Apple TV is heading to the App Store, **with** computer lending and PlayStation consoles (decision of 23/11/2026). This document gives what is done in the repository, the answers to give in App Store Connect, the notes for App Review and what remains. Reference rules: [App Review Guidelines](https://developer.apple.com/app-store/review/guidelines/), version of 16/10/2026.

## Scope

| App | App Store | Why |
|---|---|---|
| iPhone and iPad (`apps/ios`) | Yes | |
| Apple TV (`apps/tvos`) | Yes | |
| Mac (`apps/macos`) | No, stays on Developer ID | The Mac App Store requires the sandbox (2.4.5 i), rejects Sparkle (2.4.5 iv) and the open-at-login item ticked without consent (2.4.5 iii) |

The three apps share one identifier (`fr.leslignesclaires.kybernow`): a single App Store listing, as a **universal purchase** (iPhone, iPad, Apple TV). Free, no in-app purchase.

## What is done in the repository

### Privacy manifests

One `PrivacyInfo.xcprivacy` per app and per KyberKit (the embedded framework, Rust core included), added to the Xcode projects; XcodeGen picks them up on its own (they sit in the source folders). No tracking, no data collected by the developer, and the required-reason APIs:

| API | Reason | Where |
|---|---|---|
| `UserDefaults` | CA92.1: the app's settings | Apps and KyberKit |
| File timestamps | C617.1: files in the app container (computer images) | Apps (`Platform.swift`), KyberKit (Rust core) |
| System boot time | 35F9.1: measuring durations (`mach_absolute_time`, `systemUptime`: frames, gamepads) | Apps and KyberKit |
| Active keyboards | 54BD.1: keyboard layout sent to the computer (`KeymapIOS.swift`) | iOS KyberKit |

Top Shelf calls none of these APIs: no manifest. Any new API from [Apple's list](https://developer.apple.com/documentation/bundleresources/describing-use-of-required-reason-api) must go into the manifest of the same bundle.

### Encryption

The iOS and tvOS apps encrypt with standard algorithms that are not Apple's system ones (rustls TLS, quinn QUIC, ring; AES in the PlayStation console transport). `ITSAppUsesNonExemptEncryption` is left out of their Info.plist until Apple gives the compliance code: `true` without `ITSEncryptionExportComplianceCode` is refused at upload (error 90592), and without the key App Store Connect asks these questions on every build:

1. "Does your app use encryption?": **Yes**.
2. Type: **standard encryption algorithms instead of, or in addition to, Apple's operating system encryption** (no proprietary algorithm).
3. United States: mass-market item (5D992), no annual report since the BIS rule of March 2021.
4. France: App Store Connect asks for the **declaration of supply of a cryptology means** filed with ANSSI when the app is distributed there. To be filed before the first submission; Apple then gives a compliance code, to put in `ITSEncryptionExportComplianceCode` so the question is no longer asked on every version (then put `ITSAppUsesNonExemptEncryption: true` back). Declaration filed on 30/11/2026, document uploaded to Apple the same day, still under review on 07/12; 0.11.8 builds sent that day without the key.

## App Store Connect

### Privacy labels

- **Tracking**: no.
- **Data collected by the developer** (author's choice of 29/11/2026): the app signs in to KyberNow accounts, which are kept on the relay (`share.kybernow.app`). We therefore declare **name**, **e-mail address**, **user ID** and **other data** (the computers' synced settings). All are used for app functionality, linked to the identity, and not used for tracking. The IP addresses in the relay's logs (a few days, for security) have no Apple category as long as they are not used to locate the user. The labels are saved in App Store Connect; the author clicks “Publish”, since Apple asks them to vouch for their accuracy.
- The rest stays on the device or in the user's iCloud, out of the developer's reach (computers, passwords in the Keychain, PSN account ID and online name): nothing to declare.
- **Privacy policy URL**: the Privacy section of the legal page (`https://www.kybernow.app/en/legal/`, `/mentions-legales/`). It has described KyberNow accounts and PlayStation accounts since 30/11/2026; it must stay in line with the labels above.

### Age rating

The app shows the computer's screen unfiltered (browser, games, any content): answer "yes" to unrestricted web access, which gives **16+** (17+ before iOS 26).

### Listing

- Name Apple's platforms and Windows; do not mention Android, Google or KyberNow's other platforms (2.3.10).
- PlayStation: text only, as compatibility ("play your PS5 and PS4"), with "PlayStation, PS5 and PS4 are trademarks of Sony Interactive Entertainment Inc."; no Sony logo or image, neither in the icon nor in the screenshots.
- Screenshots on real computers, without protected game content in the spotlight.
- Category: Utilities, secondary category: Productivity (the app is not a game). No Game Mode on iPhone and iPad (`GCSupportsGameMode`, `LSSupportsGameMode`) while the app is listed this way: it would turn on at launch, and an app that is not a game and turns it on risks rejection. The Mac app, outside the App Store, has it (see [apps/macos/README.en.md](../apps/macos/README.en.md), “macOS Game Mode”).

## App Review

The reviewer has no Station: with no way to connect, the submission is rejected (2.1). It takes:

- **The demo Station**: `PC-DE-MATTHIEU` (chosen on 29/11/2026), on for the whole review, no sleep, with “Access away from home” on and accounts accepted, reachable through the public relay. The reviewer gets the **whole desktop**: during review, open a separate Windows session on that PC (“Demo”), with no personal accounts signed in (mail, browser, password manager, Steam), a neutral wallpaper and a few ordinary apps; the personal session stays closed.
- **A demo account**, without two-factor authentication (see [comptes.en.md](comptes.en.md), “Demo account”): the main path. On the relay machine:

  ```sh
  docker compose exec relay kybernow-relay accounts demo app-review@kybernow.app --station PC-DE-MATTHIEU --name "App Review"
  # then type the password (visible); or --password-file /config/demo-password
  ```

  The account has only the Session right on the Station, with no end date. It cannot turn on two-factor authentication, add a passkey or receive a “forgot password” link: a reviewer cannot lock the next one out. It can be deleted (Apple tries deletion): running the same command again recreates it, before each submission and after each rejection.
- **An invitation** ([invitations.en.md](invitations.en.md)) as a fallback, mostly for Apple TV: Admin › Link devices › “Invite a device…”, name “App Review”, 30 days.
- **A video** on a real iPhone and a real Apple TV: account sign-in, session, PlayStation console (a console cannot be lent to the reviewer).

### Notes for App Review

In App Store Connect, “Sign-in required” ticked, user name `app-review@kybernow.app` and the password from the command above.

> KyberNow Link is a remote desktop client for the user's own computer, running our free host software KyberNow Station (https://www.kybernow.app). It is a generic mirror of the host's screen (guideline 4.2.7): every app runs on the user's computer, nothing is executed or sold in the client. There is no in-app purchase.
>
> To test on iPhone or iPad: on the welcome screen (or Settings › Accounts › "Add an account"), tap "Connect an account" and sign in with the demo account above, in the system sign-in window. No two-factor code is asked. Our demo PC "PC-DE-MATTHIEU" then appears on the home screen; tap it, then "Connect": you get the PC's full desktop, with touch, keyboard, mouse and game controllers. The demo PC is reachable over the internet through our relay and stays on during review.
>
> On Apple TV: "Connect an account" shows a code; open share.kybernow.app/tv on any device, sign in with the same demo account and enter the code. If you prefer, "Join with a code" with **{code}** and the password **{password}** adds the same PC without an account.
>
> Account deletion: Settings › Accounts › "Manage account" opens the account page, where "Delete account" deletes it. Accounts are created on the same page ("Create an account").
>
> PlayStation consoles: the app can also display the user's own PS5 or PS4 on their home network. Signing in with Sony happens once, on Sony's own page, only to read the user's PSN account ID, which the console requires for pairing; it is stored on the device. A console cannot be provided for review: see the attached video, {link}.

## Accepted risks

- **Lending (4.2.7)**: during a loan the friend sees a launcher limited to the apps the host chose; a reviewer may see it as a "mirror of specific software" under 4.2.7 a, which requires a computer owned by the user, on their local network. Our answer: it is the host's own Windows session, restricted by them; access is created and managed on the host (4.2.7 c); nothing can be bought or browsed like a store (4.2.7 d).
- **PlayStation (5.2.1, 5.2.2)**: Sony's protocol reimplemented, Sony sign-in in a web view, trademark names. Other PlayStation remote-play apps are on the App Store, but Apple may ask for Sony's authorisation, and a complaint from Sony would get the app pulled.
- **Licences**: rights holders may publish the app under the AGPL. The console code is written after chiaki-ng (AGPL-3.0): if it takes its expression and not just the protocol, its authors are rights holders too, and the GPL is deemed incompatible with the App Store terms (VLC pulled in 2011). Same question for any outside contribution.
- **Lending and KyberNow Share left unmentioned** (author's decision of 29/11/2026): neither the notes, the listing nor the video present them; the demo account has no Lend right. Guideline 2.3.1 forbids hidden or undocumented features, and a breach can go as far as removal of the developer account, not just a rejected version. The features stay visible in the app (nothing is masked or switched on remotely), which limits the risk; if a reviewer finds them, answer with the lending paragraph from the previous version of the notes (this file's history) and the 4.2.7 c argument.
- **Fallback plan**: if Apple rejects one of these features, hide it in App Store builds with a build flag (`APPSTORE`), without touching the versions installed from a Mac.

## Left before submission

- [ ] App Store listing (universal purchase iPhone, iPad, Apple TV): FR and EN text in [app-store-fiche.en.md](app-store-fiche.en.md), screenshots in `brand/app-store/`.
- [ ] Demo Station `PC-DE-MATTHIEU` (“Demo” Windows session, on, no sleep, “Access away from home” on), relay deployed with migration 11, `accounts demo` run, 30-day invitation as a fallback, video.
- [x] Legal page: add to the Privacy section the KyberNow accounts (name, e-mail, synced settings, kept on the relay) and the PlayStation accounts.
- [ ] Publish the privacy labels in App Store Connect (the author).
- [ ] ANSSI declaration, then `ITSEncryptionExportComplianceCode`.
- [ ] Kyber licence (`third_party/kyber-desktop`): confirm it allows App Store distribution.
- [ ] Console code: check what comes from chiaki-ng, or get its authors' consent.
- [ ] `LICENSE` (AGPL-3.0) is at the root: add, if needed, an additional permission for app stores (AGPL, section 7).
- [ ] App Store distribution profiles (iOS, tvOS, Top Shelf), Release archive, internal TestFlight first.
- [ ] Multicast entitlement (`com.apple.developer.networking.multicast`), optional: wake by broadcast.
