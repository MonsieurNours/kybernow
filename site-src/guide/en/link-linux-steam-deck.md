---
slug: link-linux-steam-deck
slug_en: link-linux-steam-deck
titre: Use your computer from Linux or a Steam Deck
title: KyberNow Link on Linux and Steam Deck · KyberNow
description: Install KyberNow Link as a Flatpak on a Linux PC, a Steam Deck or a Steam Machine, and play your computer with a controller.
rubrique: Connecter un appareil
rubrique_en: Connect a device
univers: commun
relu: 2027-01-02
duree: 10 min
connexes: [connecter-un-appareil, clavier-et-raccourcis, profils-et-qualite, installer-station-linux]
---

The same app works on a Linux PC, on the Steam Deck and in the living room, on a Steam Machine or a PC running SteamOS. It comes as a Flatpak package, which installs for you alone, with no administrator rights.

## What the app does

- On a PC, you use it with the mouse and keyboard, with a session bar at the top of the screen, or a floating button. It follows your desktop's settings: light or dark, high contrast, reduced motion, large text.
- On the Deck, it switches to a handheld interface, driven by controller, with a legend for the buttons.
- On a TV, it moves to the living-room interface, readable from three metres away.
- It decodes the picture on the graphics card whenever it can (VA-API), supports variable refresh rate on displays that have it, stereo, 5.1 or 7.1 sound, and four controllers with their rumble.

## On a Linux PC

1. Download the package for your machine: [KyberNow-Link-Linux-x86_64.flatpak](https://github.com/MonsieurNours/kybernow/releases/latest/download/KyberNow-Link-Linux-x86_64.flatpak) for most PCs, [KyberNow-Link-Linux-aarch64.flatpak](https://github.com/MonsieurNours/kybernow/releases/latest/download/KyberNow-Link-Linux-aarch64.flatpak) for an ARM machine.
2. Double-click the file: GNOME Software or KDE Discover installs it. You can also open a terminal in the file's folder and type:

   ```sh
   flatpak install --user KyberNow-Link-Linux-x86_64.flatpak
   ```

   The app needs the shared base of Flatpak apps, the org.freedesktop.Platform 25.08 runtime. If it is missing, Flatpak offers to download it from Flathub: accept.
3. Open KyberNow Link from the applications menu.

Flatpak is already installed on most distributions (otherwise, see flatpak.org/setup). If it does not know the Flathub repository yet, add it and install the runtime by hand:

```sh
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user flathub org.freedesktop.Platform//25.08
```

## On the Steam Deck

You install the app from Desktop Mode, then launch it from Game Mode, like a game.

1. Switch to Desktop Mode: Steam button › Power › Switch to Desktop.
2. With Firefox or another browser, download [KyberNow-Link-Linux-x86_64.flatpak](https://github.com/MonsieurNours/kybernow/releases/latest/download/KyberNow-Link-Linux-x86_64.flatpak).
3. In the downloads folder, double-click the file: Discover installs it. You can also open Konsole and type:

   ```sh
   flatpak install --user ~/Téléchargements/KyberNow-Link-Linux-x86_64.flatpak
   ```

   (`~/Downloads/` if the Deck is in English.)
4. Add the app to Steam: open Steam in Desktop Mode, Games › Add a Non-Steam Game, tick KyberNow Link, then Add Selected Programs.
5. Go back to Game Mode, with the “Return to Gaming Mode” icon on the desktop. KyberNow Link is in the library, in the Non-Steam tab. You will find these steps again in the app's settings.
6. On KyberNow Link's page, controller icon › Layout, choose the “Gamepad with Mouse Trackpad” template. The sticks and buttons go to the computer's controller, the right trackpad moves the mouse, and its clicks click.

## In the living room

On a Steam Machine, a PC running SteamOS or Bazzite plugged into the TV, or the Deck in its dock, the installation is the same. The app moves to the living-room interface by itself as soon as the display is larger than 1280 × 800 in Game Mode. App settings › Interface lets you force Desktop, Handheld or Living room.

## Add your computer

1. Launch KyberNow Link. On the same network, your computer shows up “On this network”: choose “Add”.
2. The app shows “Compare this code”. Accept the device in Admin (on a PC, the request also appears in the panel of the icon by the clock). Nothing to type.
3. Choose a profile, then “Connect”.

Over a VPN, choose “Add a computer”, then “Enter an address”: the computer's IP address or name, and Admin's port. Then compare the four groups of the fingerprint with those Admin shows, and choose “They match”. On the Deck, type with the on-screen keypad or Steam's keyboard.

If you are not in front of the computer, choose “I’m not at the computer” on the code page. Compare the four groups of the fingerprint with those in Admin, then enter the username and password chosen when the Station was installed.

<!-- capture: deck.accueil | The home screen on the Steam Deck, with the button legend. -->

## Your games and apps

Under the chosen computer: the one you have just left, your favourites, then the last ones opened. One click, or A on a controller, opens the session and starts the title. If the computer is asleep, the app wakes it first. “See all” gives the full list, with a search. The Station must be up to date. On a keyboard, Ctrl + K looks for a computer, even a friend's, a game or a setting.

## With a controller

On the Deck and in the living room:

- A confirms, B goes back, Y opens the computer's settings, X adds a computer.
- L1 and R1 change the profile, Select joins with a code, Start opens the app's settings.
- In a session, L1 + R1 + Start + Select held together, or a tap at the top of the screen, opens the session bar; the same combination closes it. “Keyboard” there opens Steam's keyboard.

On a PC, with the keyboard: Ctrl+Alt+Shift+D disconnects, Ctrl+Alt+Shift+F goes full screen, Ctrl+Alt+Shift+M switches between the desktop mouse and the gaming mouse, Ctrl+Alt+Shift+B opens the bar, and holding Esc for a second releases the mouse. See [Keyboard, mouse and shortcuts](/guide/clavier-et-raccourcis/).

## Recommended settings

- **On the Deck**: the defaults, that is the Game profile, the “Match this screen” resolution (1280 × 800 on the Deck, at its refresh rate) and “Frame display” on Auto. Unplugged, the Deck limits the frame rate and the bitrate to last longer (“Lighten”).
- **On a variable refresh rate display** (FreeSync, VRR): leave “Frame display” on Auto. Each frame shows as soon as it is decoded, and the display follows the stream's pace. The Steam Deck's own screen does not support it.
- **For really sharp text on the desktop**: in the computer's settings, under Picture › Colours, choose “Sharp text”. It only works in HEVC and needs more bitrate; the processor decodes if the graphics card cannot.
- **On a scaled desktop** (150%, 200%): the app follows the desktop's scale, and the computer's picture keeps every pixel of your screen. If the computer's text looks too small, choose “Custom” in “Resolution”, then 75% or 50% of your screen.
- **The network**: 5 GHz or 6 GHz Wi-Fi close to the router, or an Ethernet cable on the dock.

## Update the app

A Flatpak installed from a file does not update by itself. The app tells you about a new version (“Version X available”): download the new file and install it the same way. Your computers and settings stay.

## If something goes wrong

- **Flatpak cannot find the runtime.** Add the Flathub repository and install org.freedesktop.Platform 25.08, with the two commands above.
- **The Deck's trackpad does not move the mouse.** Check the “Gamepad with Mouse Trackpad” layout on KyberNow Link's page.
- **The app stays in the handheld interface on the TV.** Force Living room in App settings › Interface.
- **To report a problem.** Choose “Send the log”. Without an email app, “Download the log” saves it where you like.
