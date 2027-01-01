# A session's surfaces on the Mac

[Français](surimpressions-mac.md)

On 29/12/2026, a 160 Hz 4K display froze during a session. The cause is not proven on that display. The case that matches it closely is known elsewhere, on the same macOS and a display of the same kind: a SwiftUI view **that changes** above a Metal layer, full screen at a variable rate, freezes the display driver. The same view standing still freezes nothing, and blur plays no part. Our display froze while a SwiftUI view was animating.

**Principle.** macOS must see a single layer, the video's. The bar, the panels and the notices are drawn in the same Metal pass.

## How

1. The SwiftUI views stay in the window, inside an envelope (`PaintVeil`) that detaches their layers: macOS no longer receives them, whereas at opacity 0 it still would. Clicks, keyboard and VoiceOver go to them.
2. `SurfacePainter` (`apps/macos/KyberNow/Cristal/SurfacesPeintes.swift`) paints the view into a texture when it changes: one request, then a quarter of a second with nothing new, and it stops; one last look half a second later.
3. Notices, cards, the figures kept on screen and shortcuts are found by what shows in the view: any new surface goes into the picture by itself. The floating button and consoles take the same path.
4. `VideoRenderer` places the texture pixel for pixel, with the video frame. The 45° front, its line of light and the mockups' blur (26 points) are computed in that pass.
5. The computer's pointer, in game mode, is placed at its last known position with each picture. At the start of a session, the block's picture fades inside the video: its layer waits above until two pictures carry it, then leaves.
6. The video leads. The picture on screen is redrawn only if the video has not provided one for a sixtieth of a second.

Off by default until the on-screen test has run. A fallback with no line in the settings, read when a session starts: `defaults write <app> surfacesPeintes -bool YES` turns it on, `NO` brings back the former display. At launch, `-surfacesPeintes YES` counts for that run only. When each session starts, the log says which one is in use, on which display and at what rate. If the picture stops (frozen display), that display's view shows again; the floating button stays in the picture of its own.

## Presenting the picture

Each picture leaves as soon as it is ready (`present`, with no time and no minimum duration), with three buffers at most; a newer picture replaces the one waiting. This is Apple's advice for the least delay on a variable-rate display. A fixed interval (`present(afterMinimumDuration:)`) would smooth the rate but hold pictures back: rejected.

Sync stays on in full screen on a variable-rate display, even if the setting turns it off: the display waits for the picture, so the picture waits for nothing. Only a picture that arrives less than one refresh after the previous one (6.25 ms at 160 Hz) waits for its end. Turned off, it sends pictures out of step with the display, which macOS logs as "Invalid actual_host_time". The log says which state applies. In a window and on a fixed display, the setting applies as is.

The computer's pointer leaves with the video's pictures. On its own, it has the picture redrawn only if the video has been silent for one and a half times its pace: otherwise a variable display would receive pictures close together, then far apart.

## Full screen is only for the picture

On a variable-rate display, the connection takes place in the window: while it progresses, SwiftUI text changes above the block, a Metal layer. When the first picture arrives, the text fades, the window goes full screen, then the dive starts. At the end, the window leaves full screen with the last picture held still and alone (bar and panels go at once), then the picture closes back into the block. Consoles do the same. On a fixed display, nothing changes: full screen from the click.

## The former drawing, meanwhile

In full screen on a variable-rate display, with the former drawing, almost nothing changes by itself above the video. Brief notices and the shortcuts reminder still appear and leave. Figures stop when the bar opens and resume once everything is closed, figures kept on screen go silent, countdowns, recording time and microphone level freeze. What follows a click still changes, and a surface fades in and out. Elsewhere, nothing changes.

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

CPU time, optimised code, Mac not quite at rest. Between two slices, mouse and keyboard get through. `LayerScan` spots what changed without drawing anything: SwiftUI replaces a layer’s contents instead of modifying them. Fifty random changes give the same image as a full painting, to within one edge pixel.

## Not done yet

- Still above the video: the block's layer during the first pictures of the fade, the macOS question at the end of a loan, and what macOS itself puts there.
- The connection, the cut picture and the end: no video is moving, the SwiftUI view shows as before.
- The staggered arrival of a panel's items while it opens.
- Tooltips are macOS windows, which would make it compose the picture: removed when this is on, their text stays with the screen reader. To be drawn in the picture.
- In a window, or if you switch to full screen yourself during the connection, the SwiftUI steps stay above the block.
- On screen: all of this remains to be seen. Clicks, screen reader and mouse-free control are verified, in a window placed off the displays.

Tests: `apps/macos/tests/peintre` (the painter alone, on every PR), `apps/macos/tests/peinture` (the real interface, off screen, app built first), `apps/macos/tests/surimpression` (on screen, with its user's agreement; `suite.sh` plays `temoin` at 60 then 160 frames per second, `integree` and `transparente`, the last two for 20 s (`--immediat`: unsynced picture, stops at the first sign), with the app's envelope).
