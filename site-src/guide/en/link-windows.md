---
slug: link-windows
slug_en: link-windows
titre: Use your computer from a Windows PC
title: KyberNow Link on Windows · KyberNow
description: Install KyberNow Link on an x64 or ARM64 Windows PC, with no administrator rights, then add your computer with a code or a link.
rubrique: Connecter un appareil
rubrique_en: Connect a device
univers: commun
relu: 2027-01-02
duree: 2 min
connexes: [connecter-un-appareil, clavier-et-raccourcis, plusieurs-ecrans-et-ordinateurs, compte-kybernow]
---

The Windows app is mostly for a laptop or a more modest computer, to reach your main computer. The graphics card decodes the picture whenever it can, and we measured about 10 ms of latency on an x64 PC.

## Before you start

- Windows 10 22H2 or Windows 11, on an x64 or ARM64 PC. ARM64 PCs, such as those with a Snapdragon chip, need Windows 11.
- The Station installed on the computer you want to reach.

## Install the app

1. Download [KyberNow-Link-Setup.exe](https://github.com/MonsieurNours/kybernow/releases/latest/download/KyberNow-Link-Setup.exe) and open it. The same file works for x64 and ARM64 PCs: it installs the right version by itself.
2. If Windows SmartScreen stops it from opening, click “More info”, then “Run anyway”. The installer and the app do not carry an Authenticode signature yet.
3. **Welcome**: the installer checks Windows, the processor, the graphics card, the display, the local network and Microsoft's display engine (WebView2), which it downloads if it is missing. Under “Options”, tick “Desktop shortcut” if you want one, then click “Install”. The app installs for your Windows account only, with no administrator rights.
4. **KyberNow account**, optional: “Connect an account” or “Create an account” opens the relay's page, with the passkey through Windows Hello. The app will open signed in, with the computers on your account. “Continue without an account” skips this screen.
5. At the end, click “Open KyberNow Link”.

## Add your computer

On the home screen, choose “Add a computer”. Your computer shows up “On this network”: click “Add”. If it is not in the list:

- **Paste a link**: in Admin, Access › “Add a device” › “Add it here” › “Use a QR code or a link” gives a `kybernow://` link. Click it on this PC, or paste it into the app: the computer and its fingerprint are already checked.
- **Enter an address**: the computer's IP address or name, and Admin's port. This is the one to choose over a VPN, such as Tailscale. Then compare the four groups of the fingerprint with those Admin shows, and click “They match”.

## Give this PC access

- **With a code**: the app shows “Compare this code”. Accept the device in Admin (on a PC, the request also appears in the panel of the icon by the clock). Nothing to type: this PC gets its own access, which you can remove from Admin.
- **With an account**: “I’m not at the computer”, then the username and password chosen when the Station was installed, or a device account. Windows stores them in its Credential Manager.

Then choose a profile (Game, Desktop, Max or Auto), and “Connect”: the session opens.

## On the home screen

- **Your games and your apps**: under the chosen computer, the one you have just left, your favourites, then the last ones opened. One click opens the session and starts the title. If the computer is asleep, the app wakes it, and the title opens when it answers. “See all” gives the whole list, with a search. The Station must be up to date.
- **Search**: Ctrl+K finds a computer, even a friend's, a game or a setting.
- **The computer's settings** are arranged by place: this PC on one side, the computer on the other, which only a trusted device can change. The app follows the Windows theme, or the one you choose.

## During the session

- Move the mouse to the top of the screen to show the session bar. Each of its groups (“Picture”, “Sound”, “Controls”, “Share”) opens a panel. In “Controls”, “Session menu” lets you swap the bar for a floating button.
- The app's shortcuts are Ctrl+Alt+Shift followed by a letter: D to disconnect, F to switch between full screen and a window, M to switch between the desktop mouse and the gaming mouse, B to open or close the bar.
- In “Controls”, “Keys” sends “Ctrl + Alt + Del”, “⊞ alone”, “Alt + Tab” and “Print Screen”.
- With a controller, hold L1 + R1 + Start + Select: the d-pad goes from one control to the next, A chooses, B goes back one level. The game receives nothing while the bar is open.
- Short sounds go with a session opening, an access request or a failure. They stay silent while your microphone is on. To turn them off: App settings, General, “Interface sounds”.
- If the computer closes idle sessions, “Are you still there?” appears two minutes before the end. Any action is enough to stay.

<!-- capture: session.bureau.pan.commandes | The “Controls” panel, with the keys to send. -->

The details are in [Keyboard, mouse and shortcuts](/guide/clavier-et-raccourcis/).

## By the clock and in the taskbar

Closing the home window does not quit the app: it stays in the notification area, by the clock, sometimes under the ^ arrow. Clicking its icon shows your computers with their state. Right-clicking the KyberNow Link icon in the taskbar also shows your computers: one click starts the session.

## If something goes wrong

- **“This Windows is too old”.** Install Windows updates until you have at least Windows 10 22H2.
- **“Windows basic driver”.** The processor will decode the picture, more slowly. Install the graphics card's driver.
- **The request was declined or expired.** Click “Ask for a new code”, then accept it in Admin.
- **The `kybernow://` link does not open the app.** Open KyberNow Link once to finish its installation, or paste the link into the app.
- **The fingerprint is different.** Stop there. Check the address, or add the computer over the network or with the link.
