---
slug: hors-de-chez-vous
slug_en: away-from-home
titre: Find your computer away from home
title: Find your computer away from home · KyberNow
description: At a hotel, at the office or on holiday, your devices find your computer through the KyberNow relay, with nothing to set up on your router.
rubrique: Hors de chez vous
rubrique_en: Away from home
univers: commun
relu: 2026-12-28
duree: 5 min
connexes: [compte-kybernow, installer-votre-relais, profils-et-qualite]
---

At a hotel, at the office or on holiday, your devices find the computer through the KyberNow relay. There is nothing to set up on your router.

## Before you start

- The computer stays on and connected to the internet, with KyberNow Station.
- To play, your router must send fast enough. Allow 20 Mbit/s of upload for a good picture in 1080p.

## Turn on access

1. First add the device at home, on your home network.
2. In Admin, open Network, then turn on **“Access away from home”**.
3. Wait for **“Relay reached”**. The computer has found the relay.
4. Elsewhere, open KyberNow Link as usual.

<!-- figure : admin-reseau | Admin, Network. Access is off to begin with. -->

## With an account

This is the simplest way if you have several devices. Link the computer to your KyberNow account: it shows up on every device connected to the same account, and access away from home turns on by itself.

## Add a device from afar

Prepare an invitation in Admin before you leave. It gives a code and a password to enter in KyberNow Link, and ends on the date you choose.

## What changes along the way

The relay adds a detour, from 5 to 20 ms in France depending on the distance. The Max profile is meant for home: choose Auto, Game or Desktop.

<!-- photo : photo-train | A good mobile connection is enough to play on the train. | On a train, a woman plays on her phone, attached to a controller. -->

On a mobile plan, one hour at 20 Mbit/s uses about 9 GB.

<!-- si connexionDirecte -->
## The direct connection

Away from home, the picture can go from the computer to your device without passing through the relay, so it arrives sooner. You have no port to open on your router.

It is off to begin with. From a trusted device, turn on “Direct connection away from home” in the computer's settings, “Connection”. In exchange, this device and the computer see each other's IP address.

The session always opens through the relay, then takes the direct path if it is faster. If the network doesn't allow it, the session stays on the relay, without asking you anything. Your guests, the friends you lend the computer to, the browser and PyroWave always go through the relay.
<!-- fin -->

## What the relay sees

The picture, the sound and your keystrokes cross it encrypted, and it can’t read them. It sees the IP addresses, the time and the amount of data.

> Good to know: Don’t open KyberNow’s ports on your router. The relay doesn’t need them, and your computer stays invisible on the internet.

## If it doesn’t work

- **“Access is off in Admin”.** Turn on **“Access away from home”** in Admin, Network.
- **“The computer is off or asleep”.** Turn it on, or set Windows not to sleep when you leave.
- **The picture stutters.** Switch to the Game profile, or lower the bitrate. At home, a cable between the computer and the router helps too.
