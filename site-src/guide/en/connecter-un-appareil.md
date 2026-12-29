---
slug: connecter-un-appareil
slug_en: connect-a-device
titre: Connect a device to your computer
title: Connect a device to your computer · KyberNow
description: Install KyberNow Link, add your computer over the network, with a code, an address or a QR code, then open your first session.
rubrique: Connecter un appareil
rubrique_en: Connect a device
univers: commun
relu: 2026-12-29
duree: 3 min
connexes: [ce-qu-il-vous-faut, compte-kybernow, hors-de-chez-vous, profils-et-qualite]
---

On each device, you install KyberNow Link, then add your computer to it once. From then on, it waits for you on the app's home screen, and “Connect” opens the session.

## How it works

1. The Station is installed and running on the computer: [Windows](/guide/installer-station-windows/), [Mac](/guide/installer-station-mac/) or [Linux](/guide/installer-station-linux/).
2. You install KyberNow Link on the device. Each device has its own article, further down.
3. On the same network, the computer shows up in the app by itself: every Station announces itself on the local network.
4. You give the device access: you accept in Admin the six-digit code the app displays, or you enter the account created when the Station was installed.
5. The computer appears on the app's home screen. “Connect” opens the session.

## The first time you open the app

KyberNow Link starts with three welcome screens. The second offers a KyberNow account: “Connect an account”, “Create an account” or “Continue without an account”. The account is optional. With it, the computers on your account arrive by themselves, with nothing to add. See [Your KyberNow account](/guide/compte-kybernow/).

The third screen, “Add your computer”, shows the computers found on the network, with “Add”. You can also skip these screens with “Skip” and add the computer later, with “Add a computer” on the home screen.

## Accept the code in Admin

This is the simplest way: nothing to type on the device.

1. In the app, next to the computer found “On this network”, choose “Add”. The app shows “Compare this code”, with a six-digit code.
2. On the computer, open KyberNow Admin. The request shows on the Home page; on another page, a banner offers “View the request”. On a PC, the panel of the icon by the clock shows the request too; on a Mac, a notification announces it.
3. Check the code is the one on the device, then click “Accept this device”.

<!-- capture: admin.accueil | The access request in Admin: compare the code before you accept. -->

The device gets its own access, with no password to type. You can take it away in Access, with “Remove access”.

You can also start from Admin: Access › “Add a device” › “Add it here”. Once you have compared the code, “The codes match” lets you choose what the device will be able to do. “Make it a trusted device” also lets it change the computer's settings, restart it and update it.

The code is only valid for a few minutes, then “Ask for a new code” draws another one. It only travels over the local network: over a VPN, add the computer by its address.

> Good to know: if a session is running on the computer, the Station waits for it to end before restarting to take the new access into account. The device can connect straight after.

## Ways to add a computer

| Way | When to choose it | What you need |
|---|---|---|
| On this network | The device is at home, on the same network | The computer shows up; accept the code in Admin |
| Enter an address | Over a VPN, or on a network where the computer does not announce itself | The computer's IP address or name, and Admin's port |
| QR code or link | A phone or tablet with a camera, or a computer with “Paste a link” | Admin's QR code or link |
| From your Mac | Apple TV, iPhone or iPad, when the Mac app already knows the computer | The same iCloud account: it arrives by itself |
| Connect an account | On all your devices, at home and away | Your KyberNow account |
| Join with a code | A device far from home, without you having to accept it | The code and password of an invitation |

The QR code and link are in Admin: Access › “Add a device” › “Add it here” › “Use a QR code or a link”. The link holds the computer's address and its certificate's fingerprint, never a password.

You create an invitation in Access, with “Invite remotely”: see [Add a device while you are away](/guide/hors-de-chez-vous/).

“Join with a code” is also how you join a friend's share or borrow their computer: see [Share your screen with KyberNow Share](/guide/partager/) and [Lend your computer](/guide/preter/).

## What each app offers

Every app finds the computer on the network and accepts an address.

| App | Also | Access |
|---|---|---|
| [Mac](/guide/link-mac/) | Paste a link | A code or the Station's account |
| [Windows](/guide/link-windows/) | Paste a link | A code or the Station's account |
| [Linux and Steam Deck](/guide/link-linux-steam-deck/) | | A code or the Station's account |
| [Apple TV](/guide/apple-tv/) | Your Mac's computers | A code or the Station's account |
| [iPhone and iPad](/guide/iphone-ipad/) | Scan a QR code, your Mac's computers | A code or the Station's account |
| [Android](/guide/android/) | Scan a QR code (phone, tablet) | A code or the Station's account |
| [LG TV](/guide/televiseur-lg/) | | A code |
| [Raspberry Pi](/guide/raspberry-pi/) | | A code or the Station's account |
| [Browser](/guide/navigateur/) | Admin's address followed by /link | The Admin password |

<!-- capture: ajouter.ordi.a1 | The computers found on the network, with “Add”. -->

## Through a VPN

A VPN is a private, encrypted network between your devices, such as Tailscale or WireGuard. It works without a relay: the picture travels straight from your computer to your device.

1. Install the same VPN on the computer and on the device, signed in to the same account or joined to the same network.
2. Over a VPN, the computer doesn't show up on its own in the app. Choose “Add a computer”, then “Enter an address”: its address in the VPN (for example 100.x.y.z with Tailscale) and the Admin port. You can also scan Admin's QR code or paste its link.
3. Compare the first four groups of the fingerprint with the ones Admin shows, then give access as you would at home.

On the Apple TV, iPhone and iPad, the six-digit code doesn't travel over the VPN: enter the username and password of the Station's account instead.

> Good to know: don't open KyberNow's ports to the internet on your router (“port forwarding”). Neither the relay nor a VPN needs it, and your computer stays invisible to the rest of the internet.

## Check the fingerprint

Every Station proves who it is with a certificate it created during installation. Its fingerprint is a series of groups of characters.

- Found on the network, or added with a link or a QR code, the computer is already checked: the app knows its fingerprint and compares it by itself.
- Added by its address, the app shows you four groups and asks “Is this really Office PC?”. Compare them with those Admin shows, in Access, under “What the link contains” (“Use a QR code or a link”). “They match”: it really is your computer. “They’re different”: stop there.

## Then, on the home screen

The computer shows with its state: “Online”, “Offline”, or “Away from home” when the app reaches it through the relay. When it is offline, “Wake the computer” turns it on remotely, if Wake on LAN is allowed in Admin, on the Network page.

Choose a profile: Game, Desktop, Max or Auto. See [Profiles, video format, bitrate and HDR](/guide/profils-et-qualite/). Under the computer, the home screen shows its games and apps: one click opens the session and starts the one you picked.

## If something goes wrong

- **The computer does not show up.** Check it is on, that the Station is running and that the device is on the same network. On a PC, the network must be set to “Private” in Windows. Over a VPN, use the address.
- **The code expired, or Admin refused it.** Choose “Ask for a new code” and accept it more quickly.
- **“The password has changed”.** It was changed in Admin. Enter the new one, or ask for access with a code.
- **“This device no longer recognises the computer”.** This is expected if the Station was reinstalled with “Start from scratch”. Compare the new fingerprint with the one in Admin, then “Add it again”. Otherwise, do not connect.
- **“The computer isn’t answering”.** Check that it is on and that KyberNow Station is running, then try again.
- **The app asks you to update the Station.** The Station is too old for this way of adding. Update it: see [Update KyberNow](/guide/mettre-a-jour/).
