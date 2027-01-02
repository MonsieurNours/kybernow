---
slug: android
slug_en: android
titre: Use your computer from Android
title: KyberNow Link on Android and Android TV · KyberNow
description: Install KyberNow on an Android phone, tablet or TV, then add your computer over the network, with a code or with a QR code.
rubrique: Connecter un appareil
rubrique_en: Connect a device
univers: commun
relu: 2027-01-02
duree: 5 min
connexes: [connecter-un-appareil, clavier-et-raccourcis, profils-et-qualite, hors-de-chez-vous]
---

The same app works on phones, tablets and TVs (Android TV, Google TV, NVIDIA Shield), from Android 10 onwards. On a TV, it goes up to 4K at 60 Hz, with 7.1 sound to an HDMI amplifier, Bluetooth controllers and the remote.

## Before you start

- A device running Android 10 or later.
- The Station installed on the computer you want to reach.

## Install the app

1. On the phone, the tablet or the TV, open {{googlePlay}} and install KyberNow Link.
2. Open the app. Google Play keeps it up to date.

## Without Google Play

Get the app's file, {{linkAndroid}}. On a phone or tablet:

1. Open this link, then the downloaded file.
2. Android asks you to allow your browser to install apps: allow it, go back, then tap “Install”.
3. Open KyberNow. The app will tell you when a new version is out.

## On a TV without Google Play

Go through a computer on the same network, with adb, Android's developer tool. Allow five minutes the first time.

1. On the TV, turn on developer options: Settings › Device Preferences › About (on Google TV: Settings › System › About), then press Build seven times.
2. In Developer options, turn on Network debugging (or ADB debugging), and note the TV's address.
3. On the computer, download KyberNow-Link-Android.apk and install adb: on a Mac with Homebrew, `brew install android-platform-tools`; elsewhere, Google's SDK Platform-Tools.
4. Connect the computer to the TV, then install the app, from the folder of the downloaded file:

   ```sh
   adb connect 192.168.1.30
   adb install KyberNow-Link-Android.apk
   ```

   Replace the address with the TV's. On the first `adb connect`, the TV asks you to allow debugging: tick “Always allow” and confirm. You can turn debugging off afterwards.
5. Open KyberNow from the TV's home screen.

## Add your computer

The first time, three welcome screens offer you a KyberNow account, which is optional. On a TV, you sign in to the account with a code that you approve from your phone. See [Your KyberNow account](/guide/compte-kybernow/).

Then choose “Add a computer”:

- **On this network**: your computer shows up by itself. Choose “Add”: the app shows “Compare this code”. Accept the device in Admin (on a PC, the request also appears in the panel of the icon by the clock). Nothing to type.
- **Scan a QR code**, on a phone or tablet: in Admin, Access › “Add a device” › “Add it here” › “Use a QR code or a link”. The computer's fingerprint is checked automatically.
- **Enter an address**: the computer's IP address or name, and Admin's port. This is the one to choose over a VPN. Then compare the four groups of the fingerprint with those Admin shows, and choose “They match”.

“I’m not at the computer” lets you enter the Station's account instead of using the code.

Choose a profile (Game, Desktop, Max or Auto), then “Connect”.

<!-- capture: ajouter.tel.a2 | The code to compare with the one in Admin. -->

## Your games and apps

Under the chosen computer: the one you have just left, your favourites, then the last ones opened. One tap, or <kbd>OK</kbd> on the TV, opens the session and starts the title. If the computer is asleep, the app wakes it first. “See all” gives the full list, with a search. The Station must be up to date.

## During the session

- On phones and tablets, a handle on the right edge opens the session menu, and its other half the keyboard or the on-screen controller, with the “Full” or “Simple” layout. The keyboard also opens by itself when you tap a text field on the computer. An Android stylus reaches the computer as a real stylus.
- On a TV, the controller and the remote drive the app. The session bar opens at the bottom of the picture, with Back or L1 + R1 + Start + Select. Pair controllers over Bluetooth in the TV's settings.
- “Mute here”, in “Sound”, silences the device; the computer carries on. “Rumble”, in “Controls”, turns it off for this computer.
- “Your other computers”, in the computer's panel, opens another one or wakes it. The current session closes first.
- “All settings”, in “Picture”, opens the computer's settings over the session. “Resume” takes you back and applies your changes; the ones that have to wait say “From the next connection”.
- If the network slows down, the app offers “Lighten the picture”: it goes to 1080p at 60 frames per second, for this session.

<!-- capture: session.tele.ouvert | The session bar, at the bottom of the TV. -->

The details are in [Keyboard, mouse and shortcuts](/guide/clavier-et-raccourcis/).
- Short sounds go with a session opening, an access request or a failure. They stay silent during the session and while your microphone is on. To turn them off: App settings, General, “Interface sounds”.

## Recommended settings

- **On a TV**: an Ethernet cable if the TV or the router allows it, otherwise 5 GHz or 6 GHz Wi-Fi close to the router.
- **Sound**: for 7.1, go through an amplifier connected over HDMI. Over Bluetooth, the sound often arrives late.

## If something goes wrong

- **Android refuses to install the file.** Allow your browser, or your file manager, to install apps in Android's settings.
- **`adb connect` does not respond.** Check the TV's address and that network debugging is turned on.
- **The computer does not show up.** It must be on, on the same network, with KyberNow Station running. Over a VPN, use “Enter an address”.
- **There is sound but no picture.** The app tries other ways of reading the picture by itself, and remembers the one that works. If none does, it says which format to try: change “Video format” in the computer's settings, Picture.
- **The sound arrives late on a Shield.** Without a home cinema system, set “Sound” to “Stereo”.
- **KyberNow isn't among a Shield's apps.** Android puts it with your games.
- **The camera does not open.** Allow the camera for KyberNow in Android's settings.
- **The code expired.** Choose “Ask for a new code” and accept it more quickly in Admin.
- **The app asks you to update the Station.** Update the Station on the computer, or add the computer with its account.
