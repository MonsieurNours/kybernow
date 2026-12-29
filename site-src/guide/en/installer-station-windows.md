---
slug: installer-station-windows
slug_en: install-station-windows
titre: Install KyberNow Station on Windows
title: Install KyberNow Station on Windows · KyberNow
description: Install KyberNow Station on your Windows PC in three minutes, screen by screen, up to your first device.
rubrique: Installer la Station
rubrique_en: Install the Station
univers: commun
relu: 2026-12-29
duree: 5 min
connexes: [ce-qu-il-vous-faut, connecter-un-appareil, compte-kybernow, mettre-a-jour]
---

The installer sets up the Station on the PC you want to share: the Kyber engine, KyberNow Admin, the virtual display, controllers and sound. It takes about three minutes, in four steps, up to your first device. Nothing changes on the PC until you click “Install”.

## Before you start

- A PC running Windows 10 or 11, and an administrator account.
- An up-to-date driver for your graphics card (NVIDIA, AMD or Intel).
- Steam installed, so the sound goes to your devices.
- The full list is in [What you need to get started](/guide/ce-qu-il-vous-faut/).

## Open the installer

1. On the PC you want to share, download [KyberNow-Station-Setup.exe](https://github.com/MonsieurNours/kybernow/releases/latest/download/KyberNow-Station-Setup.exe) and open it.
2. If Windows SmartScreen stops it from opening, click “More info”, then “Run anyway”.
3. Windows asks for administrator permission, because the installer adds drivers and services. The window shows the publisher as unknown: KyberNow's Windows files do not carry an Authenticode signature yet, the signature that names a program's publisher. Accept.

## Welcome

The installer checks the PC: graphics card, graphics driver, network, network ports, display, power and sound. “Everything is ready” or “One thing to check” sums up the result, and “Show details” lists each line. If there is something to check, the fix is written next to it, with “Check again”.

Only an NVIDIA driver that is too old stops the installation: “One thing to fix before installing” gives the version required, with an “Open the NVIDIA website” button.

“Options” shows choices that suit most PCs. You can change them later.

- **Display sized for the device**: the PC creates a virtual display for each session, at the device's resolution and refresh rate. Its open-source driver (SudoVDA) isn't signed by Microsoft: its certificate is added to the ones in Windows, and removed if you uninstall the Station.
- **Controllers**: the PC recognises your devices' controllers through the ViGEmBus driver. You may need to restart.
- **Sound on your devices**: the sound plays on your device, up to 7.1, and the PC stays quiet. Steam's virtual speakers take care of it.
- **Start with the computer**: your devices find the PC as soon as it's switched on, even before you sign in to Windows.
- **Maximum performance**: the graphics card no longer slows down to save energy during a session.
- **Network ports**: the installer picks two at random from those available, between 20000 and 44999, avoiding those used by Windows, Steam and Sunshine. A port is a numbered way in to the PC: your devices use one for the picture, sound and controls, the other for Admin. “Change” lets you choose others.

If Windows treats your network as public, the installation sets it to private: otherwise your devices could not reach the PC.

Click “Install”.

## The Station is already on the PC

The installer asks what to do with your settings.

- “Keep my settings” replaces only the programs. Your devices reconnect with nothing to redo, and there is no sign-in to choose and no device to add.
- “Start afresh”: all your devices lose access and you will need to add them again.

## Your sign-in

Copying starts, its progress is shown, and meanwhile the installer asks how to protect the PC.

<!-- capture : installer.acces | While files copy, choose a KyberNow account or a password. -->

- **“With a KyberNow account”**, recommended: the PC appears on all your devices, at home and when you travel, and you can open it to other people. Choose “Connect an account” or “Create an account”. The relay's page opens in your browser: sign in, then confirm. If your account manages a family or a team, choose who the PC belongs to. The Station never sees your password.
- **“With a password”**: at least 10 characters, for this computer only, with no online account. You can connect an account later, in Admin › Access › “KyberNow account”.

The relay offered is `share.kybernow.app`. “Use another relay” is for when you run [your own relay](/guide/installer-votre-relais/). See [Your KyberNow account](/guide/compte-kybernow/).

The installer also adds your devices' microphone (VB-CABLE) and opens Windows Firewall, for your private network only: the two ports, plus port 5353, which lets your devices find the PC on their own.

## Your first device

1. Scan the QR code with your phone or tablet, on the same network as the PC. It opens KyberNow Link, or the page to install it. For a TV or another computer, go to [www.kybernow.app/en/download](https://www.kybernow.app/en/download/).
2. In the app, choose the PC. The installer shows that the device is asking for access, with a “Code to compare”: it must match the one on the device.
3. “Trusted device” is on: the device will also be able to change the PC's settings. Turn it off if other people use the device.
4. Choose “Accept this device”.

“Later” skips this step: see [Connect a device to your computer](/guide/connecter-un-appareil/).

<!-- capture : installer.appareil.demande | Check that the two codes match before accepting. -->

## All done

“Finish” closes the installer, “Add another device” goes back to the QR code. If the controllers need it, “Restart now”: they will only work after the restart, and everything else is ready.

## The icon and Admin

The KyberNow Station icon sits next to the Windows clock. Its drawing shows the status: a bare outline when the Station is stopped, a band along the cut during a session, an exclamation mark when something is waiting for you. A click opens a panel, a right-click a menu, with “Open Admin”, “Share a screen”, “Lend the computer” and “Restart the Station”.

Admin opens in your browser, with the password chosen during installation or with “Continue with your KyberNow account”. The first time, the browser shows a security warning. This is expected: the Station encrypts the connection with a certificate it created itself, which the browser does not know. Accept it to carry on.

Admin has five spaces: Home, Access, Network, Security and Troubleshooting. Everyday settings (displays, sound, apps, guests, lending) live in KyberNow Link, in the computer's settings, on a trusted device.

To add the PC by hand in an app after installing with a password, the username is “kybernow”.

> Good to know: to install the Station on a team's PCs without going through these screens, the installer also runs silently, with an enrollment token. See [Families and teams](/guide/familles-et-equipes/).

## If something goes wrong

- **“The graphics card driver is missing”.** Install the driver from NVIDIA, AMD or Intel, then “Check again”. Without it, the processor compresses the picture, more slowly.
- **“Sound will also come out of the computer”.** Steam isn't installed. Choose “Download Steam”, install it, then check again.
- **A message mentions Microsoft Edge WebView2.** This Microsoft component is missing from the PC, and the installer needs it to display. Install it from the Microsoft page that opens, then run the installer again.
- **Kyber is already installed.** The installer removes it and replaces it with the Station, which contains the same engine.
- **“Your device isn’t showing up”.** Check it is on the same network as the PC. A “guest” Wi-Fi network often keeps them apart. Over a VPN, add the PC by its address.
- **Controllers do not respond.** Restart the PC once.
