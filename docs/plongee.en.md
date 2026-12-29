# The block and the dive: assets and rendering contract

English · [Français](plongee.md)

> **The engines are written**: to put the block on a screen, reading "[How to use it](#how-to-use-it)" is enough. The rest is the contract they follow.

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
| Android TV | 960; 480 when the device is short of memory (`liveBlock`) | WebP | 26 MB, or 6.5 |
| LG TVs | 480 | PNG (the only format the app reads) | 6.5 MB |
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
- Density: at most 1.5 pixels per point, and 1920 pixels wide. Exception: the first frame of a launch has every pixel of the screen, like the system picture it replaces.
- **Pointer** at (px, py), on a W × H surface, block centred at (Cx, Cy): the target is `ptr.x = clamp(1.5 × (px − Cx) / W)` and `ptr.y = 0.7 × clamp(1.5 × (py − Cy) / H)`, clamped from −1 to 1. Pointer gone, touch or reduced motion: (0, 0). The tilt closes 12% of the gap per frame at 60 Hz: at another rate, `1 − 0.88^(60 × frame duration in seconds)`. This is for Link (9°); the identity page goes up to 11/9 and the site up to 8/9.
- Changing the picture: keep the old render and fade it over 420 ms. Changing the tint: the colour closes 12% of the gap per frame at 60 Hz.
- The surface is released as soon as the session covers the screen, once the dive is over.

## The computer's picture

- The last picture of the session, kept on the device, reduced to at most 1920 pixels wide, in SDR (an HDR picture is brought to SDR first).
- Without a picture (first launch, “Keep the last image” off): `fond = 0`, an opaque black 1 × 1 texture bound to `im`, and `ir = (16, 9)`. The program still reads `im` for the crystal, which then shows only its facets (`reference/sans-image`). Never leave `im` without a texture: only WebGL guarantees black.
- While connecting, it may be replaced by the first picture received as soon as `ouv` > 0.

## Fallback without a graphics card

Three levels; the app picks one at launch and goes down one level if the card takes more than 16 ms to finish a render three times in a row. Only that time counts, never the gap between two frames: a 30 Hz screen or a busy app proves nothing. The first five renders of a gesture are ignored, and each connection gives the live block another chance, three times at most.

| Level | When | What |
|---|---|---|
| 1. Live | OpenGL ES 3.0, WebGL 2, Direct3D 11 or Metal | All of the above |
| 2. Pictures | No usable graphics card, or too slow | The pictures of the block, composed in two dimensions |
| 3. Still | Reduced motion, or drawing on the processor | The picture of the closed block, then a fade to the session |

**In the shipped engines**, level 2 is a second program (`images.glsl`), also drawn by the card: fewer reads, and OpenGL ES 2.0 is enough. It also serves the installers, an app's first frame and the stele. With no graphics card at all, unreadable pictures or a lost context, straight to level 3.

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

A PlayStation console is not a cube but a **stele**: same plaster, same crystal, same 45° cut, standing, in Ruby. The shape says so before the colour. It has no live version: always pictures, without refraction (`set_look(Stele, Rubis)` is enough, the engine does the rest). Measurements: `stele` in `source/jetons.json`. Files: `produits/stele`.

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

## The steps

The connection screen shows three steps, always visible, and a passing light: it says "this is moving", never "this far along". Contract: [FONCTIONS.md](refonte-0.90/FONCTIONS.md), section 1 (in French). Everything is computed once, in `kybernow_rules::steps`; the app says what the core announces and lays out what it gets.

| The app says | When |
|---|---|
| route | On creation: computer; console that is on (two steps); sleeping console (waking added) |
| `at(step)` | On every `Status` of the core: `Preparing`, `Connecting`, `FirstImages`, `StationRestarting`. In any order: a step back shows at once |
| `picture()` | With the block's `open()`, when the first picture is there. The display stops where it is: the picture never waits |
| `stop()` | With the block's `close()`, as soon as the connection is cancelled or fails: the leaving screen no longer lights the block. Pages: `stop()` on what `run` returns |
| `tick(time)` | On every frame, then only when `next` asks for it: 0, on the next frame; a delay, in that many ms; infinite, nothing left to do |

| It gets, for each line | |
|---|---|
| `state`, `label` | To come, under way, done; the key of the text. With several displays or a lent computer, the app writes its own on the first line ([link-ui.md](link-ui.md), "Connexion") |
| `note`, `note_alpha` | The sentence below, 8 s after the step began, and its fade. **Keep its room** while it is invisible: "Cancel" never moves |
| `now`, `done` | The colour of the text, between `stepMark.todo…`, that of ordinary text and `stepMark.done…` |
| `plaster_…`, `crystal_…`, `line`, `light`, `from`, `to` | The mark |

- **One object per connection.** After `picture()` or `stop()` it is spent: "Try again" after an error, or a new connection, needs a new one. The retry the core makes by itself (Station restarting) keeps the same one.
- **The queue.** A step passed in a flash shows for 180 ms, then the next one. The Station restarting takes the place of the step under way, with no countdown and no "Longer than usual"; at the next announcement the display goes where the core says, that is to the first step.
- **The mark**, on the symbol's 48 grid, view widened by 2: the two halves, filled (opacity `…_fill`) then outlined at 3.4, each between the colour of the text and the accent (`…_accent`); the cut in the accent, 4.5, opacity `line`; the piece of cut from `from` to `to`, 9.5, round ends, colour `beam`, opacity `light`, with two halos in `sheath` (2 and 6 points). Measures: `stepMark` in `jetons.json`. Two dimensions are enough, without the block's engine.
- **The large block**: `step(n, of)`, when `current` or `restarting` changes. A third of the beam per step **passed** (260 ms, 200 ms for the first, curve `out`) and the glow in the cut. `open()` finishes the beam and puts the glow out in 120 ms, wherever it stands; `close()` puts it out too.
- **A single clock**: the light of the marks and the glow of the block depend on the time alone (`steps::light`). Give both the same time.
- **Reduced motion**: no light, no glow, no fade; the mark under way is half full, and nothing is redrawn between two steps. **Hidden view**: nothing is drawn.
- **Screen reader**: one announcement when the step changes (`titles.cx.dit`); for the restart, its text alone.

| Where | Computation and clock | Mark |
|---|---|---|
| Mac, iPhone, iPad, Apple TV | `CrystalSteps`, `CrystalStepsReader` (`apps/apple/Block`) | `KNStepMark` (`apps/apple/Block`, with the colours of `apps/apple/Cristal`) |
| Android | `CrystalSteps`, `watch()` | `StepMark` |
| Pages, Windows app | `Steps`, `run` (`produits/web/etapes.js`) | `stepMark`, `paintMark` |
| Linux, Raspberry Pi, LG | `kybernow_rules::steps::Steps`; call `tick` again as `next` says | to draw with `MARK_TOP_LEFT`, `MARK_BOTTOM_RIGHT` and `STEP_MARK_…` from `rust/tokens.rs` |

```swift
let steps = CrystalSteps(.computer, block: block)      // the large block's beam follows by itself
steps.at(.connecting)
CrystalStepsReader(steps) { m in ForEach(m.rows) { … } }
steps.picture(); block.open()                          // the first picture is there
steps.stop(); block.close()                            // or: cancelled, failed
```

The glow is drawn by the common program (`attente` in `commun.glsl`), over the closed block: `N[8]`, its place along the cut from 0 to 1, then its opacity. The still level has none.

## Accessibility

The block is decorative: the computer's state is always written next to it. For reduced motion, see [mouvement.en.md](mouvement.en.md), “Reduced motion”.

## Comparing

| Tool | What it does |
|---|---|
| `brand/v3/tools/releve-plongee.mjs [folder]` | Remakes the thirteen references of the live block; with a folder, the same ones as lossless PNG |
| `tools/bloc/web/releve-images.mjs <folder>` | The twenty-nine of the block in pictures and of the stele, glow included, taken from the mockup (kept in `tools/bloc/references`) |
| `tools/bloc/web/rendus.mjs`, `tools/bloc/gl.sh`, `tools/bloc/apple/cas.swift` | Render the same cases with WebGL, OpenGL and Metal |
| `tools/bloc/web/marques.mjs <folder>`; `EssaiMac --marques <image.png>` | The step marks of the mockup, the pages and the Mac, at the same instants |
| `tools/bloc/compare.py <references> <renders>` | The mean difference and the worst 32-pixel area |
| `tools/bloc/web/demarrage.mjs <folder>` | The app's first frame against the system's |

**Thresholds.** Against lossless references: **2 levels** out of 255 on average, 10 in the worst 32 × 32 area, and 26 along the cut (64 pixels). The mean allows for the grain (0.3 to 0.4) and each card's own smoothing; the worst area catches a shape that is one pixel off, which the mean would hide; the cut, a one-pixel line that escapes both. Against the references in the repository, in WebP: **3.5** and 34, because their compression alone costs 0.7 to 2.7 levels. CI (`identite.yml`, "Bloc et plongée") makes this comparison for OpenGL ES and WebGL on every change, on the processor alone.

## Pitfalls

- The grain uses `fract(sin(…) × 43758.5453)`: in medium precision it draws patterns. Require `highp`, or replace it.
- `textureLod` in the pixel program needs OpenGL ES 3.0. With ES 2.0, go to level 2.
- **`mod` of a negative number**: the mirrored wrap of the picture, `abs(mod(u + 1, 2) − 1)`, reads negative values. GLSL's `mod` keeps the sign of the divisor; Metal's and HLSL's `fmod`, that of the dividend. Write `x − y × floor(x / y)`.
- **`smoothstep` with reversed edges** (`smoothstep(0.98, 0.42, x)`), used everywhere: undefined in GLSL, Metal and HLSL, even though it works on most cards. Write the formula: `t = clamp((x − a) / (b − a))`, then `t² (3 − 2t)`.
- **`texture` after a `continue`**: in the loop over the two halves, the automatic level of `texture(cx, u)` is undefined, because neighbouring pixels may have left the loop. That read is not used (B channel): remove it. All the others give their level (`textureLod`, `texelFetch`): `sample(…, level(l))` in Metal, `SampleLevel` and `Load` in HLSL.
- Metal and Direct3D have texture y pointing down, like the program's coordinates: the flip in the vertex program is specific to OpenGL.
- The refraction was computed for a crystal at the bottom right: the block on the home screen is always Link's, never the Station's.
- **SDL leaves its upload settings behind**: after `SDL_UpdateTexture`, `GL_UNPACK_ROW_LENGTH` keeps the width of its texture, and your own upload reads past its memory. The engine resets them and puts them back.

## How to use it

One calculation, one drawing program, three ways to show it:

| What | Where |
|---|---|
| The state: gestures, durations, curves, place of the picture, fallback | `apps/core/rules/src/block` (Rust); the same machine for pages, `brand/v3/source/web/plongee.mjs`; `scenarios.txt` tests both |
| The program: live block, block in pictures and stele | `brand/v3/source/plongee/{commun,bloc,images}.glsl`, assembled by `generer.mjs` for WebGL 2, OpenGL ES 3 and 2, and Metal |
| WebGL 2: Admin, web client, Windows app (its home is a page), installers, site | `brand/v3/produits/web/plongee.js` |
| Metal: Mac, iPhone, iPad, Apple TV | `apps/apple/Block` |
| OpenGL ES: Linux, Raspberry Pi, LG, Android | `apps/block` (Rust, no dependency) |

Direct3D has no engine: the Windows home screen is a page.

**The same everywhere.** Say what happens, the engine does the rest; a call always starts again from where the block is.

| Call | When |
|---|---|
| `picture` | The computer's last picture, or none |
| `look`, `dark`, `alive` | Shape and tint, theme, online or off |
| `life(share, ms)` | Half off, for waiting and failure pages: 0 off, 1 online, same curve as `alive` |
| `stage` | **To give before opening**: the area where the session shows the video, which fits entirely inside it. The picture ends exactly there, black bars included |
| `step(n, of)` | Step `n` of a connection is under way: "[The steps](#the-steps)" |
| `beam(share, ms)` | The beam alone, at a steady pace, without the glow |
| `open` | Go in. Waits with the beam lit if there is no picture yet, and no video |
| `videoReady` | The video's first frame is on screen, **under** the surface. Before, during or after the opening: it is remembered until `close`, and the surface fades once we are in |
| `close(place)` | End of session or cancel. Give the new last picture first: it replaces the other one without a fade |
| `startup(kind, from, to)` | Before the app's first frame, `from` being the block's place on the system picture |
| `part`, `fixed` | Installers |
| `ajar(part, ms)` | Pages, `fixed` block: it opens slightly onto the last picture without leaving its place (end of the Auto profile test) |
| `lean`, `pointer` | Remote or finger, mouse |

Phases: rest, beam, waiting, opening, **inside** (holding the last picture), handing over to the video, **gone** (the surface is released), closing, beam going out. "Inside" is always announced when there is a picture, even if the video is already there. The home screen hides on opening and comes back on closing. Nothing is drawn while nothing moves.

**Four rules for the app work**

1. **Until the connection is established, the written state and "Cancel" stay visible, even if we are already inside the last picture.** The dive shows a picture from before: people must know where the real connection stands, and be able to leave it.
2. A connection never waits for the drawing. Whatever happens (no card, unreadable picture, hidden view), the phases move on; do not add a wait of your own.
3. Calls take effect in order, even behind a picture that is slow to read: give the new last picture, then `close`.
4. Lists, cards, thumbnails: the still picture (`CrystalBlockImage`, `thumbnail`), never a view. A block created at 96 points or less, or at zero before layout, creates no surface anyway; it comes alive as soon as it is given a real size. The other blocks of an app share one engine and its textures.

### Mac, iPhone, iPad, Apple TV

```swift
let block = CrystalBlock(place: .init(x: 232, y: 250, side: 318), tint: .spectre, dark: true)
ZStack { video; CrystalBlockSurface(block, pointer: true); home }
block.setPicture(lastImage); block.setStage(videoArea); block.open()
```

In `project.yml`: `apps/apple/Block`, `apps/apple/Cristal`, `brand/v3/produits/swift/BlockProgram.swift` and `KyberNowTokens.swift`, the WebP files of `plongee/textures/960`, `plongee/images` and `stele` as resources, `SWIFT_INCLUDE_PATHS` to `apps/block/include`. In `apps/apple`: depend on `kybernow-block` with `capi` and re-export it (`pub use kybernow_block::capi::*`), so that its functions are in `libkybernow`. Lists and cards: `CrystalBlockImage`. iPhone at 120 Hz: `CADisableMinimumFrameDurationOnPhone`. The program is compiled at first launch (0.2 to 0.5 s, off the interface thread), then the system keeps it. `CrystalBlock` can be used from any thread. In the "gone" phase, the Metal surface leaves the window.

### Pages and the Windows app

```js
import { BlockView } from "…/brand/v3/produits/web/plongee.js";
const view = new BlockView(element, { place: { x: 232, y: 250, side: 318 }, dark: true, url: (name) => addresses[name] }).follow(document.body);
view.picture(image); view.block.setStage(area); view.block.open();
```

`url` receives "textures/g-cle", "images/g-nuit", "stele/d-rubis-nuit": map them to the files with the build tool. `element` must be positioned; the canvas is its first child, so the video goes **before** `element`. Without WebGL 2, the still fallback sets itself up. `view.onphase` follows the phases. `pictures: true` from the start: the block in pictures, so the live block's textures are never read. Web client: during the opening, the page is cut out along the band the halves uncover (`server/web/src/link/hole.ts`), and the video already shows there. Windows: the session is another window; show it in the "inside" phase, with its first frame, in the same place.

### Linux, Raspberry Pi, LG

```rust
let e = unsafe { Engine::new(|n| SDL_GL_GetProcAddress(n.as_ptr())) }?;  // after SDL_CreateRenderer; one per context
let mut view = View::new(&e);                                             // one per block
for name in e.missing_for(&block, true) { e.load(&name, w, h, &bytes)? }  // before the first frame
view.warm(&block, true);                                                  // same: the first draw, off screen
view.judge(&mut block);
let f = block.tick(now_ms);
if f.capture { view.capture() }                                           // before view.set_picture(…)
SDL_RenderFlush(r); view.draw(&f, Look::of(&block, true), [0, 0, width, height]);  // then the interface, through SDL
```

These calls are `unsafe`: the context must be current. `e.live()` false (OpenGL ES 2): `block.set_pictures(true)`. `Engine::new` or `load` failing: `block.set_still(true)`, keep calling `tick`, and lay the two halves through SDL, then the picture at opacity `f.still_picture()`. `f.moving` false: the loop goes back to sleep. In the "gone" phase, `view.rest()`. PNG bytes go in as they are, alpha not premultiplied: do not go through tiny-skia's `Pixmap`. Full example: `apps/block/examples/essai.rs`.

### Android

```kotlin
val block = CrystalBlockView(context, BlockPlace(195.0, 200.0, 196.0))   // or CrystalBlock { … } in Compose
block.setPicture(image); block.setStage(0.0, 0.0, width, height); block.open()
```

In `apps/android/jni`: depend on `kybernow-block` with `android` and name it (`pub use kybernow_block::android;`). In the app: the WebP files gathered in `assets/bloc` (`large = false` and the 480 ones on a TV), and `CrystalBlockView.trim()` from `onTrimMemory`. The session is another activity: open it without an animation in the "inside" phase, with the same picture behind its video. Call `release()` when the view is no longer needed.

### Test screens

Outside the shipped apps, without Kyber or `Vendor`; `--mesure` writes the frame rate and the cost at rest.

| Platform | Command |
|---|---|
| Mac, iPhone, Apple TV | `tools/bloc/apple/essai.sh mac\|ios\|tvos`; `joue.sh` with `--mesure`, `--essais` or `--latence` on the Mac |
| Page | serve the repository, open `/tools/bloc/web/`; `mesure.mjs` for the figures, `essais.mjs` for the guarantees |
| Linux, Raspberry Pi | `tools/bloc/prepare.py`, then `tools/bloc/construit.sh <folder>` and `essai` |
| Android | `tools/bloc/android/essai.sh`; `am start` with `--ez mesure true`, `--es panne images\|moteur\|contexte` `--ez petit true` or `--ez etapes true` |

### Measured on 28 December 2026

| Where | Opening | At rest, inside and during the session |
|---|---|---|
| Mac M4 Max, 120 then 160 frames/s | 125 and 160 frames/s, 99% of gaps under 9.2 and 12.5 ms; one render 0.3 ms; interface frozen for 400 ms: nothing shows | 0 frames, 0% processor |
| iPhone and Apple TV simulators | 60 frames/s; a few stutters on the first gesture | 0 frames |
| Headless Chrome | 60 frames/s, gap at most 17.4 ms | 0 frames |
| Pixel emulator | 60 frames/s, gap at most 24 ms; launch, 27 to 43 ms | 0 frames |
| Linux VM | works; frame rate not meaningful (virtual card) | 0 frames |
| Processor alone (Mesa), 960 × 600 | 7.6 ms per render | |

**Latency of the video under the block.** Measured on this Mac by `joue.sh --latence`: a Metal surface set up like the session's, and the time between sending each frame and its arrival on screen, given by the system. Block at home for three seconds, connection, fade, departure; control, a colour layer with the same fade. Medians in milliseconds:

| | Full screen, block | Full screen, control | Window, block | Window, control |
|---|---|---|---|---|
| During the fade | 5 to 8 | 10 to 36 | 41 | 38 |
| First second after it leaves | 7.1 to 7.4 | 6.9 to 7.2 | 32 | 26 |
| Afterwards | 6.8 to 7.0 | 6.6 to 7.5 | 20 | 21 |

**On the Mac, only one Metal layer presents at a time** (since 29/12/2026, after a 160 Hz display froze). While the block covers the window, the video is decoded without being presented. At the handover to the video, the block's surface leaves, its last picture becomes an ordinary layer in the same place, and that layer fades out in 420 ms. Layer sync no longer changes along the way. The measurements in the table are from before: to be redone.

During a session, the block adds nothing. One caveat: the very first draw of a new block makes the system miss a deadline, and the video then takes 40 ms instead of 8 for one to two seconds. **Never create a block just before or during a session**: create it with the app. Not measured: the real session end to end, the iPhone and the Apple TV.

**A block created on the click, next to the home screen's** (the Mac app). The programs and pictures are then already loaded. Same tool, `--avant=<seconds>` before the picture, in a window, on a very busy Mac (load 47): only the comparison with the control counts. Average over the first second after leaving:

| Created | Block | Control |
|---|---|---|
| 3 s before the picture | 21 ms | 26 ms |
| 1 s before | 26 ms | 26 ms |
| 0.4 s before | 27 ms | 23 ms |

One second is enough, and connecting takes longer: the Mac app therefore keeps no second block ready. To be redone full screen on an idle Mac.

Cannot be measured here: Apple TV, iPhone, Raspberry Pi, LG TVs, PC graphics cards. The automatic switch to pictures protects them, but its threshold is still to be confirmed on the slowest ones.
