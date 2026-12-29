# Send a session or a window to another device

English · [Français](envoyer.md)

> **Plan for feature 7, being written.** Nothing is in a published version yet. Discovery, request, consent and token are those of the [extra display](ecran-en-plus.en.md).

“Continue on…” moves your session, or a single window, to another device. “Bring back here” does the reverse. Nothing closes and nothing pauses on the computer.

## The whole session

### Continue on…

| Moment | The device you leave | The device you go to |
|---|---|---|
| 1 | “Continue on…”, then iPad | the home screen |
| 2, the first time | “Request sent to iPad”; the session goes on | “Continue the session here?” |
| 3 | still picture and sound | the block lights up, the picture gets ready |
| 4. The first frame is shown over there | the picture closes into the block, the sound fades in 20 ms | the picture opens, the sound arrives |
| 5 | “The session continues on iPad”, “Bring back here” | the resolution becomes the iPad's, with no connection screen |

### Bring back here

1. Open Link on the iPad while the session runs on the Mac.
2. The computer's card shows the live picture, with “Bring back here”.
3. One touch: the picture already there opens full screen, the Mac closes its own.

**The live picture only shows between two devices that have already accepted each other.** Elsewhere the card keeps the last frame and “Take back control”, as today: nobody sees someone else's screen without them knowing. The first request is asked on the device in session.

### The handover between the two

Today's take-over waits for the old device to be gone (7 s at most). Here the two overlap:

1. The new device trades its token: the Station gives it the display in place, as it is, without taking over.
2. It connects to Kyber and gets the same picture as the old one, with no second encoding.
3. Once its first frame is shown, it says so. The Station hands it the session in one move: display, sound, gamepads, open app, recording and share stay.
4. The old one learns it at once through the wait it already holds, not at its next sign of life.
5. The display takes the new device's size with the rules of “[The display follows the window](ecran-fenetre.en.md)”: live on Mac, GNOME, Sway and Hyprland. On Windows and KDE the picture fits and the app offers “Match the display”.

If a step fails, the old device keeps the session, as if nothing had been asked. If the new device cannot read the current format: the ordinary take-over, last frame kept on both sides.

### The old device, frame by frame

| Time | Picture |
|---|---|
| 0 ms | first frame shown elsewhere; the sound fades |
| 0 to 640 ms | the picture closes into the block |
| 640 to 1,000 ms | the beam goes out; the block keeps the last frame |
| then | “The session continues on iPad” and “Bring back here” |

## A single window

The same gesture, with “One window” and the list of open windows. The computer keeps its displays and its session.

**The rule: this window, or nothing.** The picture is taken from the window itself, never cut out of the screen. So a notification, another app's menu, a window on top or a change of space are not in it. If the system can no longer guarantee it, the picture stops and the app says so.

| Station | How | Limits |
|---|---|---|
| Mac | ScreenCaptureKit, single-window filter | the app's menus, which are other windows, are not visible |
| Windows | Windows Graphics Capture of a window | the same; a minimised window has no picture |
| Linux | later | under Wayland, the system asks the person at the screen to pick the window |

- **Input**: a position outside the window is ignored. Before a click, the Station checks that this window is really there and brings it forward; otherwise the click is dropped.
- **The keyboard** only goes through when it is in front.
- **Window closed**: “‘Budget’ was closed.”, then the home screen. **Minimised**: the last frame stays, with “Reopen”.
- **Sound** stays on the computer.

## Rights

- Only a device added to the computer can ask and receive. A device that came by an invitation, a guest and a borrower cannot.
- During a loan, nothing can be sent.
- The token is the one of the [extra display](ecran-en-plus.en.md#finding-a-device-asking-it): 30 s, once, for both devices and the computer.

## With everything else

| With | Whole session | One window |
|---|---|---|
| Recording | it goes on, in a new file if the size changes | not recorded |
| Share | guests stay, the host changes device | not shared |
| Several displays | the main one moves; the others go, their windows join it | no effect |
| Extra display | it stays | no effect |
| Pen and touch | depending on the new device | yes |
| HDR | depending on the new device's screen, after the handover | no |
| PyroWave | kept if the new device reads it; otherwise the ordinary take-over | no |
| Away from home | through the relay | through the relay |
| App or Station 0.13.5 | “Take back control”, as today | not shown |

## Screens missing from the mockups

1. The home card with the live picture and “Bring back here”.
2. The request received during a session, without covering the picture.
3. “The session continues on iPad” on the old device, with the block closing.
4. Declined, no answer, unreadable format.
5. The list of real windows, with their picture.
6. Window closed, minimised, or picture stopped for lack of a guarantee.

## For the author to decide

1. The live picture only between devices that have accepted each other. Advice: yes.
2. The menus of the app being sent: hidden to begin with, or shown when they belong to the same window. Advice: hidden, the rule stays easy to keep.
