# A session's surfaces on the Mac

[Français](surimpressions-mac.md)

On 29/12/2026, a 160 Hz 4K display froze during a session. The cause is not proven on that display. The case that matches it closely is known elsewhere, on the same macOS and a display of the same kind: a SwiftUI view **that changes** above a Metal layer, full screen at a variable rate, freezes the display driver. The same view standing still freezes nothing, and blur plays no part. Our display froze while a SwiftUI view was animating.

**Principle.** macOS must see a single layer: the crystal block's, then the video's. The connection steps, a failure, the end, the bar, the panels and the notices are drawn in the same Metal pass. From the connection to the end, no SwiftUI view changes above it.

## How

1. The SwiftUI views stay in the window, inside an envelope (`PaintVeil`) that detaches their layers: macOS no longer receives them, whereas at opacity 0 it still would. Clicks, keyboard and VoiceOver go to them.
2. `SurfacePainter` (`apps/macos/KyberNow/Cristal/SurfacesPeintes.swift`) paints the view into a texture when it changes: one request, then a quarter of a second with nothing new, and it stops; one last look half a second later.
3. Notices, cards, the figures kept on screen and shortcuts are found by what shows in the view: any new surface goes into the picture by itself. The floating button and consoles take the same path.
4. `VideoRenderer` places the texture pixel for pixel, with the video frame. The 45° front, its line of light and the mockups' blur (26 points) are computed in that pass.
5. The computer's pointer, in game mode, is placed at its last known position with each picture. At the start of a session, the block's picture fades inside the video: its layer waits above until two pictures carry it, then leaves.
6. While the block is there (connection, dive, failure, end), it carries the text. It is drawn at 1,920 pixels wide at most: on the Mac, its picture is enlarged into a surface at the display's own definition, then the text is placed on it pixel for pixel (`OverlayTop`, `CrystalBlock.setTop`). The iPhone and the Apple TV, which share this block, keep their former path.
7. From one page to the next, the mockups' fade (180 ms) is done by the GPU. The view itself says which page it has just drawn (`StagePageKey`): never the old text under the new name.
8. A connection that drops or resumes during a session keeps the video's last picture, which carries the window or the capsule. The new stream takes the layer only with its first picture: until then, the former renderer keeps drawing.
9. The video leads. The picture on screen is redrawn only if the video has not provided one for a sixtieth of a second.

On by default as soon as one of the session's displays has a variable rate, off elsewhere; a window that changes display follows. A fallback with no line in the settings: `defaults write <app> surfacesPeintes -bool NO` brings back the former display and the former full-screen order, `YES` draws in the picture on every display, `defaults delete <app> surfacesPeintes` lets the display decide again. At launch, `-surfacesPeintes YES` counts for that run only. When each session starts, the log says which one is in use, on which display and at what rate. If the block cannot be drawn (no Metal) or the picture stops (frozen display), that display's view shows again; the floating button stays in the picture of its own.

## Presenting the picture

Each picture leaves as soon as it is ready (`present`, with no time and no minimum duration), with three buffers at most; a newer picture replaces the one waiting. This is Apple's advice for the least delay on a variable-rate display. A fixed interval (`present(afterMinimumDuration:)`) would smooth the rate but hold pictures back: rejected.

Sync stays on in full screen on a variable-rate display, even if the setting turns it off: the display waits for the picture, so the picture waits for nothing. Only a picture that arrives less than one refresh after the previous one (6.25 ms at 160 Hz) waits for its end. Turned off, it sends pictures out of step with the display, which macOS logs as "Invalid actual_host_time". The log says which state applies. In a window and on a fixed display, the setting applies as is.

The computer's pointer leaves with the video's pictures. On its own, it has the picture redrawn only if the video has been silent for one and a half times its pace: otherwise a variable display would receive pictures close together, then far apart.

## Full screen from the click

With the text in the picture, the window goes full screen from the click, as on a fixed display, and the dive is the mockups' own. At the end, the picture closes back into the block in full screen, then the window leaves it. Consoles do the same.

If the display shows nothing for two seconds while the block is sending it pictures (connection, failure, end), the block stops, the window leaves full screen, then the block resumes in the window. The connection itself goes on. The page says so in one sentence, with a button to go back to full screen. Never when the display is asleep, the Mac is locked or the window is hidden: these are the video's rules.

## The fallback: the former drawing

With `surfacesPeintes` set to `NO`, on a variable-rate display, full screen is only for the picture: the connection takes place in the window, which goes full screen when the first picture arrives, before the dive. At the end, it leaves full screen first, with the last picture held still and alone, then the picture closes back into the block. During the session, almost nothing changes by itself above the video. Brief notices and the shortcuts reminder still appear and leave. Figures stop when the bar opens and resume once everything is closed, figures kept on screen go silent, countdowns, recording time and microphone level freeze. What follows a click still changes, and a surface fades in and out.

## Measurements (M4 Max, off screen, 3840 × 2160)

| | Cost |
|---|---|
| No surface open | nothing: no painting, no extra pass |
| Bar and statistics open, per frame | + 0.16 ms of GPU time, 0.1 of it for the blur |
| While opening | + 0.20 ms |
| One second of figures, statistics open | 7 ms of the main thread in all, in slices of 1.6 ms at most |
| Opening: painting everything | 11 ms, in slices of 4.3 ms at most; the surface then appears |
| Mouse wait, statistics open, 1,000 sends per second | median 0.01 ms, 99 % under 2.1 ms; former display: 0.01 and up to 1.6, depending on how busy the Mac is |
| Nothing new | 0.2 ms per check, four checks |

The block with its text (3,024 × 1,700): 0.86 ms of GPU time per picture, 0.60 without it. During the connection, the painter checks the page 60 times per second, 1 to 2 ms of the main thread each time. A failure or the end, once painted, costs nothing more.

CPU time, optimised code, Mac not quite at rest. Between two slices, mouse and keyboard get through. `LayerScan` spots what changed without drawing anything: SwiftUI replaces a layer’s contents instead of modifying them. Its text is the exception: once the view is detached from the window, a text layer has no contents left to compare. The check therefore keeps a fingerprint of each, read constantly for those that have just changed, and in turn for the others. Fifty random changes give the same image as a full painting, to within one edge pixel.

## Not done yet

- Still above the video: the block's layer during the first pictures of the fade, the macOS question at the end of a loan, and what macOS itself puts there.
- The home screen put in full screen by the person: its SwiftUI views stay above the block.
- The session taken over by another device: the SwiftUI view shows, with no Metal layer underneath.
- The staggered arrival of a panel's items while it opens.
- Tooltips are macOS windows, which would make it compose the picture: removed when this is on, their text stays with the screen reader. To be drawn in the picture.
- On screen: all of this remains to be seen. Clicks, screen reader and mouse-free control are verified, in a window placed off the displays.

SwiftUI's filters (blur, tint) are not drawn into a texture: the blurred picture at the end of a borrowed session is prepared in advance.

Tests: `apps/macos/tests/peintre` (the painter alone, on every PR), `apps/macos/tests/peinture` (the real interface, off screen, app built first; `KYBERNOW_STAGE=1`: the connection, the dive, the failure and the end only), `apps/macos/tests/surimpression` (on screen, with its user's agreement; `suite.sh` plays `temoin` at 60 then 160 frames per second, `integree` and `transparente`, the last two for 20 s (`--immediat`: unsynced picture, stops at the first sign), with the app's envelope).
