# A session's surfaces on the Mac

[Français](surimpressions-mac.md)

On 29/12/2026, a 160 Hz 4K display froze during a session. The cause is not proven. The lead being followed: a view placed over the video moves the display from a direct picture to one composed by macOS, and changes its refresh rate.

**Principle.** macOS must see a single layer, the video's. The bar, the panels and the notices are drawn in the same Metal pass.

## How

1. The SwiftUI views stay in the window, at opacity 0. Clicks, keyboard and VoiceOver go to them.
2. `SurfacePainter` (`apps/macos/KyberNow/Cristal/SurfacesPeintes.swift`) paints the view into a texture when it changes: one request, then two identical paintings in a row, and it stops.
3. `VideoRenderer` places the texture pixel for pixel, with the video frame. The 45° front, its line of light and the mockups' blur (26 points) are computed in that pass.
4. The video leads. The picture on screen is redrawn only if the video has not provided one for a sixtieth of a second.

Off by default until the on-screen test has run: `-surfacesPeintes YES`.

## Measurements (M4 Max, off screen, 3840 × 2160)

| | Cost |
|---|---|
| No surface open | nothing: no painting, no extra pass |
| Bar and statistics open, per frame | + 0.16 ms of GPU time, 0.1 of it for the blur |
| While opening | + 0.20 ms |
| Repainting what changed, once a second with statistics open | about 30 ms of the main thread, in slices of 1.6 ms median, 4 at most |
| Opening: painting everything | 36 to 55 ms, in 5 ms slices; the surface then appears |

Measured on a busy Mac, Debug app. Between two slices, mouse and keyboard get through. `LayerScan` spots what changed without drawing anything: SwiftUI replaces a layer’s contents instead of modifying them. Fifty random changes give the same image as a full painting, to within one edge pixel.

## Not done yet

- The other surfaces: notices, figures kept on screen, floating button, lending, shortcuts, PlayStation, block. When one of them appears, the SwiftUI layer comes back.
- The staggered arrival of a panel's items while it opens.
- Tooltips are macOS windows: to be drawn by us, or removed during a session.
- On screen: whether a view at opacity 0 keeps the picture direct. Clicks, screen reader and mouse-free control are verified, in a window placed off the displays.

Tests: `apps/macos/tests/peinture` (off screen), `apps/macos/tests/surimpression` (on screen, with its user's agreement).
