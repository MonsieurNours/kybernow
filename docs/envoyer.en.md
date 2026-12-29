# Send a session or a window to another device

English · [Français](envoyer.md)

> **Plan for feature 7, being written.** Nothing is in a published version yet. Discovery, the devices' key, the request, the consents, the token and the cut-off are those of the [extra display](ecran-en-plus.en.md#finding-a-device-asking-it).

“Continue on…” moves your session, or a single window, to another device. “Bring back here” does the reverse. Nothing closes and nothing pauses on the computer.

## The whole session

### Continue on…

| Moment | The device you leave | The device you go to |
|---|---|---|
| 1 | “Continue on…”, then iPad | the home screen |
| 2, the first time | “Request sent to iPad”; the session goes on | “Continue the session here?” |
| 3 | still picture and sound; “iPad is taking over”, “Cancel” | the block lights up, the picture gets ready |
| 4. The first frame is shown over there | the picture closes into the block, the sound fades in 20 ms | the picture opens, the sound arrives |
| 5 | “The session continues on iPad”, “Bring back here” | the resolution becomes the iPad's, with no connection screen |

### Bring back here

1. Open Link on the iPad while the session runs on the Mac.
2. The computer's card shows the live picture, with “Bring back here”.
3. One touch: the picture already there opens full screen, the Mac closes its own.

**The live picture only shows with the consent of the device in session**, given for that very device and that use, separately from “Continue here”. Without it, the card keeps the last frame and “Take back control”, as today.

- **An old consent is not the same as knowing**: each time someone watches, an eye and their name are in the session bar and in the Station's icon, with “Stop”.
- Picture alone: no sound, no input. It stops as soon as the card is off screen. Nothing during a loan.
- **It costs the session nothing**: same encoding, and the live picture skips frames rather than delay the session. The session's bitrate, frame rate and latency are measured with and without it, at step 4; if they change, the card keeps the last frame.

### The handover

Today's take-over waits for the old device to be gone (7 s at most). Here the two overlap, **10 seconds at most**:

1. The new device trades its token. The Station opens the picture in place for it, under a name of this handover's own (`kn-near-…`), as a mere spectator: no sound, no input, no other display.
2. It gets the same picture as the old one, with no second encoding. The old device shows “iPad is taking over” and “Cancel”.
3. Once its first frame is shown, it says so. Without that word in 10 s, the Station cuts it off and the old one keeps the session.
4. **The Station hands the session over in one move**, under a single lock: the running session is the one the token names, its device is the one that gave it, no loan or other handover has started. Otherwise nothing changes. Share and recording change host in the same move.
5. The new device becomes the host (see below), then Kyber closes the old one's session. The name being the handover's own, cutting the old one does not cut the new one, even under the same account.
6. The old one learns it at once through the wait it already holds. The display takes the new device's size with the rules of “[The display follows the window](ecran-fenetre.en.md)”: live on Mac, GNOME, Sway and Hyprland. On Windows and KDE the picture fits and the app offers “Match the display”.

**From spectator to host.** Kyber knows an account, not a device, and there a session opened as a spectator never becomes the host's. The way studied first leaves Kyber unchanged: at the handover, Admin gives a host token to a name of this handover's own, and the app opens a **second connection** while the first keeps the picture; the first closes once the second has its own. A `kycontroller` patch only comes if that does not work. What the study must say, in simulation and before step 4: the picture does not stop, the same encoding serves both, the old one is cut alone, how long it takes at home and through the relay, and what it asks of each app.

**The session then belongs to the handover**: Admin keeps together the device, its key, its account and this name in Kyber. Removing or blocking the device therefore does cut this session.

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
| Mac | ScreenCaptureKit, single-window filter | the app's menus are other windows: to be studied, see below |
| Windows | Windows Graphics Capture of a window | the same; a minimised window has no picture |
| Linux | later | under Wayland, the system asks the person at the screen to pick the window |

- **The list of windows and their pictures**: only for the device in session and the person at the computer.
- **Input** goes straight to Kyber: Kyber is what holds it, through a `kynput` patch, not Admin or the app. At each event it checks that the followed window (its number and its program, never its title) is really there and in front. Otherwise the event is dropped, and whatever was held is released.
- **The keyboard** only goes through when it is in front. System shortcuts never do.
- **Menus, lists and dialogs** are other windows: see below. When they are not visible, the app says “A question is waiting on the computer”.
- **What you give**: the picture is limited to the window, not what the app can do. A terminal, a browser or a file manager gives access to much more. The request says so before sending, and offers “Picture only”.
- **Window closed**: “‘Budget’ was closed.”, then the home screen. **Minimised**: the last frame stays, with “Reopen”.
- **Sound** stays on the computer.

### Showing its menus too

The rule stays the same: nothing enters the picture without having been checked. From reading the systems, not tried yet:

| Station | What the system offers | What we keep |
|---|---|---|
| Mac | `includeChildWindows`: child windows, with a filter tied to a display. The documentation does not say whether a menu is one | a filter that only includes windows named one by one: the one being sent, then its menus and dialogs |
| Windows | `IncludeSecondaryWindows` (Windows 11 24H2): picks by style and position, without looking at the program | **ruled out**: another program's bubble could get in. A separate capture for each menu or dialog, placed in the picture |

**What is allowed**: a window of the same program that belongs to the one being sent, or a menu opened while it is in front. It is added after that check, never before: it may appear one to three frames later. When in doubt, it stays hidden. Whatever sticks out of the window enlarges the picture towards emptiness, never towards the screen.

**Before coding step 5**: try it on test windows, with a notification and another program's window on top. If one of them shows, even for a single frame, menus stay hidden.

## Rights

- Only a device added to the computer can ask and receive. A device that came by an invitation, a guest and a borrower cannot.
- During a loan, nothing can be sent or watched. A loan that starts stops everything.
- The token is the one of the [extra display](ecran-en-plus.en.md#the-token), also tied to the running session: if that changes in between, it is worth nothing.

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
2. The request received during a session, without covering the picture; the eye and the name of who is watching; “iPad is taking over”.
3. “The session continues on iPad” on the old device, with the block closing.
4. Declined, no answer, unreadable format.
5. The list of real windows, with their picture.
6. Window closed, minimised, or picture stopped for lack of a guarantee.

## What the tests check

- A handover that never announces its first frame; cancelled by the old device; a third device or a loan arriving at the same moment; two devices on the same account, the old one cut and the new one kept.
- A spectator has no sound, no input and no other display before the handover.
- The live picture: without consent, consent removed while watching, card left, loan starting.
- A window: a click while it moves, dragging outwards, system shortcuts, window recreated, dialog, locked screen, notification and window on top, change of space.

## For the author to decide

1. The live picture: only with the consent of the device in session, and a visible sign each time. Advice: yes.
2. A window being sent: with input, or “Picture only” by default for a terminal, a browser and a file manager. Advice: picture only by default for those, input one touch away.
