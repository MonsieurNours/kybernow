---
slug: installer-station-mac
slug_en: install-station-mac
titre: Install KyberNow Station on Mac
title: Install KyberNow Station on Mac · KyberNow
description: Install KyberNow Station on a Mac with Apple silicon, grant macOS its three permissions and use this Mac from your other screens.
rubrique: Installer la Station
rubrique_en: Install the Station
univers: commun
relu: 2026-12-29
duree: 5 min
connexes: [ce-qu-il-vous-faut, connecter-un-appareil, clavier-et-raccourcis, compte-kybernow]
---

Your Mac becomes a Station just like a PC: the same Admin, the same apps to connect to it, with a virtual display sized for each device and sound up to 7.1. Installation takes about three minutes, up to your first device, and nothing changes on the Mac until you click “Install”.

## Before you start

- A Mac with Apple silicon (M1 or later), running macOS 15 Sequoia or later.
- Your macOS account password, asked for once.
- An Ethernet cable to the router, if you can: the installer prefers it to Wi-Fi for gaming.

## Open the installer

1. On the Mac you want to share, download [KyberNow-Station-Mac.dmg](https://github.com/MonsieurNours/kybernow/releases/latest/download/KyberNow-Station-Mac.dmg) and open it.
2. Launch “Install KyberNow Station”. The app is signed and notarised by Apple, so macOS opens it without a warning.

## Welcome

The installer checks the Mac: Apple chip, macOS version, network, network ports, displays and sound. A Mac with an Intel processor, or a macOS version that is too old, stops the installation there.

“Options” shows choices that suit most Macs. You can change them later.

- **Display sized for the device**: the Mac creates a virtual display for each session, in HDR if the device asks for it. Its own displays turn off and come back at the end.
- **Sound on your devices**: the sound plays on your device, up to 7.1, and the Mac stays silent. A “KyberNow” sound output is added.
- **Start with the Mac**: your devices find it as soon as you log in.
- **Keep the Mac reachable**: no sleep during a session, and your devices can wake it.
- **Network ports**: two ports, one for the picture, sound and controls, the other for Admin. “Change” lets you choose others.

Click “Install”. macOS asks for your Mac's password, once only: to copy the app into Applications, add the sound output, open the firewall if it is switched on and allow wake over the network.

If the Station is already on this Mac, the installer first asks what to do with its settings. With “Keep my settings”, your devices reconnect with nothing to redo. With “Start afresh”, you will need to add them again.

## Your sign-in

Copying carries on while you choose how to protect the Mac.

- **“With a KyberNow account”**, recommended: the Mac appears on all your devices. “Connect an account” or “Create an account”, then the relay's page opens in your browser, where you confirm. The passkey can use Touch ID.
- **“With a password”**: at least 10 characters, for this Mac only, with no online account.

“Use another relay” is for when you run [your own relay](/guide/installer-votre-relais/). See [Your KyberNow account](/guide/compte-kybernow/).

## Permissions

macOS asks you for three permissions. For each one, click “Open the setting”, then turn on “KyberNow Station” in the macOS setting. The line ticks itself.

1. **Screen recording**, to send the Mac's picture to your devices.
2. **Accessibility**, so your devices' keyboard and mouse can control the Mac.
3. **Microphone**, to read the session's sound, which macOS files with the microphones. Your real microphone is never listened to.

“Continue” moves on. Without all three, the picture, the controls or the sound will be missing: you can grant them later from the menu bar icon.

<!-- capture : admin2.inst.mac | The three macOS permissions, to turn on one by one. -->

## Your first device

Scan the QR code with your phone or tablet, on the same network as the Mac: it opens KyberNow Link, or the page to install it. Choose the Mac in the app, check that the two codes match, then “Accept this device”. “Trusted device” is on: the device will also be able to change the Mac's settings. “Later” skips this step.

For a TV or another computer, see [Connect a device to your computer](/guide/connecter-un-appareil/).

## All done

“Finish” closes the installer. The KyberNow Station icon is in the menu bar, at the top right: it shows the Station's status and leads to Admin. Admin opens in your browser, with the password chosen during installation or with “Continue with your KyberNow account”. The first time, the browser shows a security warning, because the Station signs its own connection: accept it.

Admin has five spaces: Home, Access, Network, Security and Troubleshooting. Everyday settings live in KyberNow Link, in the computer's settings, on a trusted device.

## During a session

- The Mac creates a virtual display sized for the device and turns off its own displays, as a PC does. They come back on at the end, in the same arrangement.
- The sound goes to the device through the KyberNow output, in stereo, 5.1 or 7.1, and the previous output comes back at the end.
- A locked Mac streams too: you type its password from your device.
- The Station runs in your macOS session. After the Mac restarts, log in once in front of it.
- From a PC or a TV, the ⊞ key acts as ⌘. In the session bar, Controls › “Keys” offers the Mac's key combinations, and the “Ctrl acts as ⌘” setting lets you copy and paste with Ctrl. See [Keyboard, mouse and shortcuts](/guide/clavier-et-raccourcis/).

> Good to know: macOS 15 reminds you from time to time that an app is recording the screen. Confirm: it is the Station.

## If something goes wrong

- **“Installation canceled”.** macOS needs your Mac's password to put the app in Applications and add the sound output. Run the installer again and type it in.
- **No picture on the device.** The Screen Recording permission is missing. Grant it from the menu bar icon, under “Station”, then “Permissions”.
- **The keyboard and mouse do nothing.** The Accessibility permission is missing.
- **No sound.** The Microphone permission is missing. If the installer says the sound output is in place but macOS does not show it yet, it will appear the next time the Mac starts.
- **Nothing responds after a restart.** Log in on the Mac. The Station starts with your session.
