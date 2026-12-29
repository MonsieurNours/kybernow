# A session's surfaces on the Mac

[Français](surimpressions-mac.md)

On 29/12/2026, a 160 Hz 4K display froze during a session. The cause is not proven. The lead being followed: a view placed over the video moves the display from a direct picture to one composed by macOS, and changes its refresh rate.

**Principle.** macOS must see a single layer, the video's. The bar, the panels and the notices are drawn in the same Metal pass.

## How

1. The SwiftUI views stay in the window, inside an envelope at opacity 0 (`PaintVeil`). The view itself stays whole: made transparent, it would draw nothing. Clicks, keyboard and VoiceOver go to them.
2. `SurfacePainter` (`apps/macos/KyberNow/Cristal/SurfacesPeintes.swift`) paints the view into a texture when it changes: one request, then two identical paintings in a row, and it stops.
3. Notices, cards, the figures kept on screen and shortcuts are found by what shows in the view: any new surface goes into the picture by itself. The floating button and consoles take the same path.
4. `VideoRenderer` places the texture pixel for pixel, with the video frame. The 45° front, its line of light and the mockups' blur (26 points) are computed in that pass.
5. The computer's pointer, in game mode, is placed at its last known position with each picture. At the start of a session, the block's picture fades inside the video: its layer waits above until two pictures carry it, then leaves.
6. The video leads. The picture on screen is redrawn only if the video has not provided one for a sixtieth of a second.

Off by default until the on-screen test has run. A fallback with no line in the settings, read when a session starts: `defaults write <app> surfacesPeintes -bool YES` turns it on, `NO` brings back the former display. At launch, `-surfacesPeintes YES` counts for that run only. When each session starts, the log says which one is in use, on which display and at what rate. If the picture stops (frozen display), that display's view shows again; the floating button stays in the picture of its own.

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
- On screen: whether a view at opacity 0 keeps the picture direct. Clicks, screen reader and mouse-free control are verified, in a window placed off the displays.

Tests: `apps/macos/tests/peintre` (the painter alone, on every PR), `apps/macos/tests/peinture` (the real interface, off screen, app built first), `apps/macos/tests/surimpression` (on screen, with its user's agreement; `suite.sh` plays `temoin` at 60 then 160 frames per second, `integree` and `transparente`, the last two for 20 s, with the app's envelope).
