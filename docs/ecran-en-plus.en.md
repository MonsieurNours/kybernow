# A device as an extra display

English · [Français](ecran-en-plus.md)

> **Plan for feature 6, being written.** Nothing is in a published version yet. This document becomes the contract of the Station, the core and the apps as the steps land.

An iPad, a phone, a TV or another computer becomes one more display of your computer. Its own displays stay on. Finding devices and asking them is shared with sending a session: it is described here, and [envoyer.en.md](envoyer.en.md) builds on it.

## What the person goes through

| Moment | On the computer, or in the session | On the device |
|---|---|---|
| 1. Ask | “Add a display”: the devices where KyberNow Link is open, then “Left” or “Right” | the home screen |
| 2. Accept, the first time | “Request sent to iPad”, “Cancel” in the same place | “Living room PC wants to use this screen”: “Always accept”, “Accept once”, “Decline” |
| 3. The block opens | the display appears on the chosen side | placed on the right, the block starts from the device's left edge: the picture comes in through that edge |
| 4. Use it | the pointer moves from one display to the other; a window can be dragged | the picture alone; touch and pen act on this display |
| 5. Stop | “Remove” | a gesture shows “Right display of Living room PC” and “Stop” |
| 6. Back | the windows come back, each to its place | the block closes towards the same edge, then the home screen |

The device can also start: “Use this device as a display” on its home screen. There is then nothing to accept.

### The opening, frame by frame

The block's calculation does not change ([mouvement.en.md](mouvement.en.md), “The block”): only the side it comes from is new. Display placed on the right; on the left, everything is mirrored.

| Time | Picture |
|---|---|
| 0 ms | the accepted request closes towards its button; the block slides to the left edge, the beam starts |
| 0 to 360 ms | the beam follows the steps of the connection |
| first frame | the block straddles the edge; its halves part, the picture is already sharp in the cut |
| + 690 ms | the picture fills the screen |
| end | the reverse: 640 ms, towards the same edge |

Reduced motion: a 220 ms fade, nothing moves.

## Finding a device, asking it

**The Station is the meeting point.** An open Link app introduces itself to each of its computers and waits for a request. No device opens a port or announces itself on the network, and the same exchange goes through the relay.

- **Who appears**: devices already added to this computer, where the app is open. A device added by an invitation, a guest of a share and a friend borrowing the computer do not appear and cannot ask for anything.
- **Consent**: kept on the receiving device, for one computer (its fingerprint). “Always accept” can be undone in the app settings. Without an answer in 60 s, the request expires.
- **Token**: consent gives a random token, valid for 30 s and once only, for this device, this request and this computer. It does not replace the device's account: both are needed. No password travels.

| Route | Who | What |
|---|---|---|
| `POST /api/stream/near` | the open app | introduces itself (`device`, `screen`, what it can do); the answer waits for news, 20 s at most |
| `GET /api/stream/near/devices` | the one asking | the devices that are ready |
| `POST /api/stream/near/asks` | the one asking | `to`, `what` (`screen`, `session`, `window`), `place` (`left`, `right`) |
| `GET`, `DELETE /api/stream/near/asks/{id}` | the one asking | where it stands; cancel or remove |
| `POST /api/stream/near/asks/{id}/accept`, `/refuse` | the device asked | consent returns the token |
| `POST /api/stream/near/open` | the device asked | trades the token for the display |
| `POST /api/stream/near/beat`, `/leave` | the device asked | sign of life, departure |

The person at the computer has the same gestures in the Station's icon (`/api/local/near…`). `GET /api/stream/info` announces `near`: what this Station can do. Without it, the app shows nothing.

## Picture and input

- The device gets a virtual display at its own size and refresh rate, and only that one: the Kyber token carries this display and a role without the clipboard, as for a loan ([pret.en.md](pret.en.md)). Kyber does not have to change.
- Latency and sharpness: a picture of its own, at the device's resolution, not derived from another session's.
- Sound stays where it is.
- The device's touch, pen, mouse and keyboard act on this display.
- One extra display at a time to begin with, four virtual displays in all including the session's.

## What each system allows

| Station | The display | Windows at the end |
|---|---|---|
| Mac | yes: `CGVirtualDisplay`, the Mac's displays are kept | put back in place, through the accessibility permission the Station already has |
| Windows | yes: SudoVDA. With no session running it is its first display, so the two known defects of later displays do not affect it. During a session it goes through Windows Graphics Capture and the enlarged pointer, as with several displays | put back in place |
| Linux, GNOME and KDE | yes: the display agent can keep the others | they come back to the remaining displays; **the desktop picks the place**, a program may not do so under Wayland |
| Linux, Sway and Hyprland | yes | by workspace, chosen by the compositor |

To check before announcing it: placing the display on the left under GNOME and KDE without moving the others; creating a SudoVDA display during a session without rebuilding its own. A system that cannot do it does not announce the feature.

## With everything else

| With | What happens |
|---|---|
| Another device's session | it goes on; in full screen, pushing the pointer against the edge moves it across |
| End of that session | the extra display stops with it if it was asked from it |
| Session with several displays | possible while a virtual display is free |
| Share | guests keep the shared display, never the extra one |
| Loan | the extra display is removed first; none during the loan |
| Recording | the main display only, as today |
| HDR | if the device's screen is HDR and the Station can do it |
| PyroWave | not to begin with: the picture follows the rules of a loan |
| Away from home | through the relay, with the same exchange |
| App or Station 0.13.5 | the feature is not shown |

## Screens missing from the mockups

1. No device ready: “Open KyberNow Link on the device to add”.
2. The device declined, did not answer, or is gone.
3. The opening through an edge, left and right.
4. The link lost on the extra display: the frozen picture parts, then comes back or leaves.
5. “Add a display” in the Station's icon, for whoever is at the computer.
6. “Accepted computers” in the app settings.

## Steps

1. This plan.
2. Discovery and request: Station, core, tests.
3. Extra display: Mac to iPad, then Windows and Linux.
4. [Send](envoyer.en.md) the whole session, both ways.
5. Send a single window.
