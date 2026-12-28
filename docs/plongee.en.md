# The block and the dive: assets and rendering contract

English · [Français](plongee.md)

The block stands for a computer: one half in plaster, one half in crystal, a beam of light in the cut. The computer's last picture lives behind it and inside the crystal, which refracts it. When connecting, the beam lights up, the halves part, the picture sharpens and you go into it, without a cut. This document is enough to write a Metal, Direct3D, WebGL or OpenGL ES version without reading the mockups again. Durations and curves are in [mouvement.en.md](mouvement.en.md).

## Files

Everything is in `brand/v3`; `python3 brand/v3/tools/plongee.py` rebuilds the textures and images from the mockup's renders.

| Folder | Content | WebP | PNG |
|---|---|---|---|
| `source/plongee/plongee.frag`, `.vert` | The reference program (GLSL ES 3.00), word for word the mockup's | | |
| `produits/plongee/textures/960` | The six textures, 960 × 960 | 173 KB | 835 KB |
| `produits/plongee/textures/480` | The same, 480 × 480 | 64 KB | 310 KB |
| `produits/plongee/images`, `images-png` | The block as pictures: fallback, lists, identity page; in PNG, the halves at 480 | 702 KB | 2.1 MB |
| `produits/plongee/reference` | Thirteen reference renders, with all their inputs (`reference.json`) | | |

### Textures

| Name | Useful channels | Content | Reading |
|---|---|---|---|
| `carte-x`, `carte-y` | R, G | How far the gaze is moved by the crystal, in x and in y (y **up**), on 16 bits: `v = R × 256 + G`; shift `= (v / 65535 × 2 − 1) × 2`, in block sides | Exact texel (`texelFetch`), no interpolation, no mipmaps |
| `g-cle` | R, G, B, A | Lit plaster half | Trilinear, with mipmaps |
| `d-cle` | R, G, B, A | Reflections of the crystal half | Trilinear, with mipmaps |
| `lumiere` | R, G, B | R: the beam's light on the plaster; G: on the crystal; B: distance to the edge | Trilinear, with mipmaps |
| `facettes` | R | The gem, from dark to sparkle | Trilinear, with mipmaps |

- Alpha is **not** premultiplied. A decoder that premultiplies by default (Core Graphics, Android's `Bitmap`) must be told not to, or the alpha divided back.
- No colour conversion: the bytes of the file go as they are into an `RGBA8` texture **without** `sRGB`. The program computes in encoded space, and its output is already encoded sRGB.
- Edges: `CLAMP_TO_EDGE` everywhere.
- The maps bear neither lossy compression, nor a compressed texture format, nor an interpolated resize. The other four may move to ASTC or BC7.

### Which size, which format

| Platform | Size | Format | Video memory |
|---|---|---|---|
| Mac, iPhone, iPad, Apple TV 4K | 960 | WebP (ImageIO) | 26 MB |
| Windows, Admin, web client, site | 960 | WebP | 26 MB |
| Android phones and tablets | 960 | WebP | 26 MB |
| Android TV, LG TVs | 480 | WebP; PNG on LG (the app only reads PNG) | 6.5 MB |
| Linux, Steam Deck | 960 | PNG | 26 MB |
| Raspberry Pi | 480 | PNG | 6.5 MB |

Add the computer's picture: 10.5 MB at 1920 × 1080 with its mipmaps. At 480, the mean difference from the 960 render is 0.8 levels out of 255 (`reference/veille` and `veille-480`). Rule: 480 as soon as the block is under 500 real pixels wide, or when memory is tight. A package only contains the size and format it uses.

## Inputs

An opaque surface filling the scene. A single full-screen triangle; everything is in the pixel program. Program coordinates: real pixels, origin at the top left, y downwards.

| Uniform | Type | Value |
|---|---|---|
| `R` | vec2 | Size of the render surface, in pixels |
| `C` | vec2 | Centre of the block, in pixels |
| `S` | float | Side of the block: `0.965 × side in the mockup × density` |
| `ir` | vec2 | Size of the computer's picture, in pixels |
| `im` | texture | That picture, with all its mipmaps, trilinear; framed to fill (`cover`) |
| `ptr` | vec2 | Tilt (“Pointer”, below), multiplied by `1 − ouv`; 0 with reduced motion and with touch |
| `feu` | float | Beam lit from one end to the other, 0 to 1 |
| `ouv` | float | Opening: 0 closed, 1 the picture fills the surface |
| `fx` | float | `max(0, ouv)` |
| `vie` | float | 1 online, 0 off |
| `fond` | float | 1 with a picture, 0 without: the background is then the ink |
| `voile` | float | Brightness of the picture behind the block; 1 in Link, 0.85 on the site, 0.7 on the identity page |
| `jour` | float | 1 in the light theme, 0 in the dark one; the TV is always dark |
| `cale` | float | `1.25 × √(R.x² + R.y²) / S` |
| `teinte` | vec3 | The tint's `dive`: Spectre (0.50 0.40 1), Glacier (0.13 0.60 0.86) |
| `encre` | vec3 | The theme's background: `#05070A` when dark, `#F2F5F6` when light, divided by 255 |
| `cx cy gc dc lu fa` | textures | `carte-x`, `carte-y`, `g-cle`, `d-cle`, `lumiere`, `facettes` |

`t` is declared and unused; the B channel of the maps is read and unused.

The block takes 90% of its textures: the program accounts for it (`× 0.9`).

## Output

Opaque colour, encoded sRGB, with at most one and a half levels of grain against banding. Text and controls sit on top, in the app's view.

What the program does, in order:

1. **Background**: the blurred picture (level 2.6, five reads), darkened except around the block; it becomes sharp and full as `ouv` grows.
2. **Halo** of the tint around the block, stronger at the bottom right.
3. **Floor**, while `ouv` < 0.5: contact shadow and blurred reflection of the block.
4. **Opening**: the sharp picture in the band between the two cuts, `ouv^1.55 × S × 0.62 × (1 + 0.62 × cale)` wide on each side.
5. **Halves**: the plaster takes the light of the surroundings and of the beam; the crystal shows the picture moved by the maps, with three slightly different shifts for red, green and blue, then its facets and reflections. They part along the normal to the cut and grow.
6. **Beam**: lit up to `mix(−0.70, 0.70, feu)` along the cut, with a flash at its head; a 34% standby glow when the computer is online.

## When to draw

- **Only when an input changes**: no loop at rest. The block is still on the home screen.
- Density: at most 1.5 pixels per point, and 1920 pixels wide.
- **Pointer** at (px, py), on a W × H surface, block centred at (Cx, Cy): the target is `ptr.x = clamp(1.5 × (px − Cx) / W)` and `ptr.y = 0.7 × clamp(1.5 × (py − Cy) / H)`, clamped from −1 to 1. Pointer gone, touch or reduced motion: (0, 0). The tilt closes 12% of the gap per frame at 60 Hz: at another rate, `1 − 0.88^(60 × frame duration in seconds)`. This is for Link (9°); the identity page goes up to 11/9 and the site up to 8/9.
- Changing the picture: keep the old render and fade it over 420 ms. Changing the tint: the colour closes 12% of the gap per frame at 60 Hz.
- The surface is released as soon as the session covers the screen, once the dive is over.

## The computer's picture

- The last picture of the session, kept on the device, reduced to at most 1920 pixels wide, in SDR (an HDR picture is brought to SDR first).
- Without a picture (first launch, “Keep the last image” off): `fond = 0`, an opaque black 1 × 1 texture bound to `im`, and `ir = (16, 9)`. The program still reads `im` for the crystal, which then shows only its facets (`reference/sans-image`). Never leave `im` without a texture: only WebGL guarantees black.
- While connecting, it may be replaced by the first picture received as soon as `ouv` > 0.

## Fallback without a graphics card

Three levels; the app picks one at launch and may go down one level if a render takes more than 16 ms three times in a row.

| Level | When | What |
|---|---|---|
| 1. Live | OpenGL ES 3.0, WebGL 2, Direct3D 11 or Metal | All of the above |
| 2. Pictures | No usable graphics card, or too slow | The pictures of the block, composed in two dimensions |
| 3. Still | Reduced motion, or drawing on the processor | The picture of the closed block, then a fade to the session |

**Level 2.** For a block with centre (x, y) and side `s` (the mockup's, without 0.965) in a W × H surface; `r = 1/√2`:

```
f  = ouv^1.7                    cx = mix(x, W/2, ouv^1.2)      cy = mix(y, H/2, ouv^1.2)
w  = f × (max over the four corners of |(a − cx) + (b − cy)| × r + 4)
lm =      max over the four corners of |(a − cx) − (b − cy)| × r + 4
k  = 1 + (max(1.45, lm / (0.659 s)) − 1) × f        B = 0.659 s k
```

From back to front:

1. the theme's plain background, or the picture at 30% under a veil of that background;
2. `sol-<tint>` when dark: at (x − 0.604 s, y + 0.484 s), 1.208 s × 0.21 s, opacity `max(0, 1 − 5 ouv) × (0.5 + 0.5 feu)`;
3. if `ouv` > 0, the sharp picture, framed to fill and enlarged by `1 + 0.14 (1 − f)`, clipped by the quadrilateral P(B, −w), P(B, w), P(−B, w), P(−B, −w), where `P(a, b) = (cx + (a + b) r, cy + (b − a) r)`; whole at `ouv` = 1;
4. the plaster half `g-<nuit|jour>`, a square of side `s` centred at (cx, cy), enlarged by `k` about its centre and moved by (−w r, −w r);
5. the crystal half `d-<tint>-<nuit|jour>`, likewise, moved by (+w r, +w r); on top, the same in “screen” mode, opacity `0.42 feu` when dark and `0.3 feu` when light;
6. the beam's **glow** on the plaster, clipped to the outline of `g`: a 135° gradient over the square, with opacity `0.12 + 0.88 feu`, following the plaster half. When dark, normal mode: transparent at 35%, `rgb(128 92 255)` at 0.13 at 42%, `rgb(140 100 255)` at 0.5 at 48.6%, `rgb(196 172 255)` at 0.86 at 50%. When light, “multiply” mode: transparent at 36%, `rgb(122 88 255)` at 0.16 at 42%, `rgb(140 100 255)` at 0.62 at 49.5%, `rgb(190 165 255)` at 0.95 at 50%. In Glacier, the same places as when dark, from 36%: `rgb(40 180 225)` at 0.14, `rgb(50 190 235)` at 0.5, `rgb(170 235 255)` at 0.86; when light, it keeps “multiply” mode;
7. if `ouv` > 0, the **sides** of the cut: on each half, a band along the cut, towards the inside of the opening, `t = min(0.42 w, 0.042 s) × r` wide in x and in y, a 135° gradient: `#6D5BFF` at 30%, `#B9A8FF` at 49%, `#F4F1FF` at 50%, `#A893FF` at 51%, `#6D5BFF` at 70% (Glacier: `#1F9CC4`, `#A5E6FA`, `#F4FCFF`, `#86DCF5`, `#1F9CC4`). They follow the shift and scale of their half, and go under its face;
8. closed block: the beam, from the point (3.65%, 96.77%) of the square, 130.96% of the side long, at −45.26°, colour `core`; thickness `max(1.4, 0.0042 s)` at rest, then `max(2, 0.0095 s)` over the `feu` share of its length; open block: a 2.5-point line on each edge of the band, opacity `0.95 × min(1, 1.6 (1 − f))`.

Computer off: `d-eteint-<nuit|jour>`, the plaster at 42% of its brightness when dark and 80% when light, no beam, no floor.

**Small sizes** (lists, cards, up to 96 points): `p-<tint|eteint>-<nuit|jour>`, 288 × 286. **Products in volume**: `m-gauche` (Station), `m-droite` (Link), `m-deux` (Share), `m-aucune` (Admin), 480 × 480.

## The stele of consoles

A PlayStation console is not a cube but a **stele**: same plaster, same crystal, same 45° cut, standing, in Ruby. The shape says so before the colour. It has no live version: always pictures, without refraction. Measurements: `stele` in `source/jetons.json`. Files: `produits/stele`.

| File | Use |
|---|---|
| `d-rubis-<nuit\|jour>` (960 in WebP, 480 in PNG) | Bottom half of the large stele; the top one is `g-<nuit\|jour>` |
| `petite-<allumee\|eteinte>-<nuit\|jour>` (300 × 500) | The whole stele, for lists and the session bar, up to 250 points high |

**Large stele**, of height `h`, centred at (x, y): width `w = 0.6 h`, halves of `w` × `S`, with `S = 0.8 h`. Coordinates from the stele's top left corner:

- **Top**: the rectangle (0, 0, w, S), radii 0.075 h at the top left and 0.02 h at the top right, cut from the point (w, S − w) to the point (0, S). A square picture of 1.07 S, placed at (−0.02 w, −0.02 S).
- **Bottom**: the rectangle (0, h − S, w, S), radii 0.075 h at the bottom right and 0.02 h at the bottom left, cut from the point (w, h − S) to the point (0, h − S + w). A square picture of 1.05 S, going 0.015 w beyond the right and 0.015 S beyond the bottom.
- **Beam**: in the centre, 1.414 w long, at −45°. At rest 2 points, `#FFF1F8`; lit 4 points, `#FFFAFD`, over the `feu` share, from the bottom left; glows of 5, 14 and 34 points.
- **Background**: the picture of the game, blurred by 11 points, at 46% of its brightness when dark; when light, at 34% opacity.

**Opening** (`feu` then `ouv`, like the block): 300 ms, curve `beam`, then 720 ms, curve `split`. Closing: 560 ms, `join`, then 300 ms. With `n = 0.92 W × ouv^1.7` (W: width of the surface), the halves go to (−n r, −n r) and (+n r, +n r) and grow by `1 + 1.7 ouv` about their centre; the beam is gone at `ouv` = 1/6. The sharp picture is clipped by the four points `(x + (a B + b n) r, y + (−a B + b n) r)`, a and b being ±1, with `B = 0.71 w + 1.3 W × ouv^1.2`.

Off: plaster at 42% of its brightness when dark and 80% when light, crystal `d-eteint`, beam in ink.

## Accessibility

The block is decorative: the computer's state is always written next to it. For reduced motion, see [mouvement.en.md](mouvement.en.md), “Reduced motion”.

## Comparing

`produits/plongee/reference/reference.json` gives, for each 960 × 600 render, the logical values and all the uniforms, with the same input picture (`entree.webp`). A new version renders the thirteen cases and compares. Accepted difference: 2 levels out of 255 on average (compression of the references and grain included), and no shifted area. `node brand/v3/tools/releve-plongee.mjs` rebuilds the references.

## Pitfalls

- The grain uses `fract(sin(…) × 43758.5453)`: in medium precision it draws patterns. Require `highp`, or replace it.
- `textureLod` in the pixel program needs OpenGL ES 3.0. With ES 2.0, go to level 2.
- **`mod` of a negative number**: the mirrored wrap of the picture, `abs(mod(u + 1, 2) − 1)`, reads negative values. GLSL's `mod` keeps the sign of the divisor; Metal's and HLSL's `fmod`, that of the dividend. Write `x − y × floor(x / y)`.
- **`smoothstep` with reversed edges** (`smoothstep(0.98, 0.42, x)`), used everywhere: undefined in GLSL, Metal and HLSL, even though it works on most cards. Write the formula: `t = clamp((x − a) / (b − a))`, then `t² (3 − 2t)`.
- **`texture` after a `continue`**: in the loop over the two halves, the automatic level of `texture(cx, u)` is undefined, because neighbouring pixels may have left the loop. That read is not used (B channel): remove it. All the others give their level (`textureLod`, `texelFetch`): `sample(…, level(l))` in Metal, `SampleLevel` and `Load` in HLSL.
- Metal and Direct3D have texture y pointing down, like the program's coordinates: the flip in the vertex program is specific to OpenGL.
- The refraction was computed for a crystal at the bottom right: the block on the home screen is always Link's, never the Station's.
