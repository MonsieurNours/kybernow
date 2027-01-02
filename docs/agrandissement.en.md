# Upscaling the picture to the screen's size

English · [Français](agrandissement.md)

When the picture arrives smaller than the screen or the window, KyberNow Link upscales it to its pixels, then sharpens it. For a computer as for a PlayStation console.

When it helps with a computer: “Resolution” on “Custom”, or on “4K at most” on a 6K screen; a picture lightened when the network slows down; a resolution lowered with PyroWave.

The rule is in the core (`apps/core/src/upscale.rs`), the same for every app. The app gives the size of each picture and what drawing it cost; it decides nothing.

## What the person sees

| Situation | What happens |
|---|---|
| Picture smaller than the screen | upscaled and sharper, with nothing to do |
| At the screen's size, larger, or nearly its size | drawn as before |
| The window changes size | stretched during the gesture, sharp as soon as it stops |
| The device can't keep up | off for this session, even when the profile changes; a notice says so only once, and so does the setting's help. Turning it back on yourself gives it another chance |
| The device can't do it | the setting doesn't show |

Two settings, specific to the device and kept per computer: “Upscale the picture to the screen size” and “Sharpness” (0 to 100 % in steps of 5, 40 % from the start). They apply right away and don't change the profile.

**From the start, off in the Game profile, on in Desktop, Max and Auto** (`upscale::on`): the delay comes before the sharpness.

- “Custom, based on Game” stays off: changing the bitrate by hand turns nothing on. With no known starting profile, off too: when in doubt, nothing is added.
- Changing profile in a session applies the new profile's starting value. The picture is redrawn in place, letters don't move.
- **On battery, off as long as the person has chosen nothing**: the delay and the battery life come first. The setting says “Off on battery. You can turn it on.” Plugged back in, it returns. Consoles follow the same rule.
- **The person's choice always wins**, in every profile, on battery and after an automatic cut, as soon as they touch the switch. It is kept for that computer. From the session's panel or from Settings, the current picture follows right away.
- A guest, a friend or a viewer doesn't have this setting: they follow the Game profile, so it is off.
- A console has no profile. It keeps its own setting, on from the start, except on battery.

### On Mac, for now

**Off from the start in every profile**, until it has been tried in a session on several displays. A display can freeze during such a session; the cause is not proven yet, and nothing says whether upscaling plays a part. It adds work for the graphics chip: when in doubt, it waits.

The setting stays visible and the person can turn it on. PlayStation consoles don't change. Nor does the core's rule: it applies to the other apps. To go back on Mac: `upscales`, in `Model.swift`.

## The rule

- **From 1.2 times up**, or 1.5 times for a picture already in 4K, whose letters have two pixels per point. Below that, upscaling hardens the edges and brings nothing back: the picture is simply stretched. A 4K picture therefore stays stretched on a 5K screen.
- **Sharpness follows the enlargement**: in full from twice the size, 30 % of the chosen value at 1.2 times. Closer to the screen's size, the edges are already crisp.
- **Text and games the same way.** At the same enlargement, the same values suit both: only the size ratio matters.
- **A size must hold for 0.15 s** before being upscaled: nothing is rebuilt at each step while the window moves. The first picture doesn't wait.
- **Turns itself off** when the graphics chip spends more than 60 % of the time drawing, or more than 8 ms per picture at the median, three seconds in a row. All the session's displays count together: the chip is the same.
- **For a console, the limit follows the frame rate**: 40 % of a picture's time, so 6.7 ms at 60 pictures per second, and never more than 8 ms. It is for playing, and upscaling is on from the start there. An M4 Max, at 5.4 ms at most in 6K, stays below.
- **A second of fewer than 20 pictures doesn't judge the device if the chip is hardly busy**: in front of a nearly still desktop, it slows down and each picture costs it more. Busy more than 60 % of the time, it is what holds the pictures back: the second counts.
- **An automatic cut is remembered for this device and this profile, as long as the person has chosen nothing** (consoles count as one profile): the next session starts with it off, without going through the slow seconds or the notice again, and Settings says “Turned itself off: this device was too slow.” Turned on by the person, every session gets its chance: it can turn itself off, with its notice, and nothing is remembered. Switching it on clears the cut, whether a session is open or not. A cut that happens on battery is not remembered.
- **Never with software rendering** (WARP, llvmpipe): it would always be too slow.

## How, on Mac, iPhone, iPad and Apple TV

`apps/macos/KyberKit/Upscaler.swift`, three passes in the picture's command: colours at the received size, MetalFX “spatial” to the shown size, then sharpening (FidelityFX RCAS, MIT licence). HDR included: in PQ, MetalFX works in perceptual mode; in linear light, in HDR mode. The upscaled picture is kept as long as the video doesn't change: a bar moving over a still picture only redoes the last pass. On the Apple TV, from tvOS 27.2, and in SDR only: in HDR, the system's video layer does its own upscaling.

VideoToolbox super-resolution was ruled out: its “low latency” version refuses more than 1280 pixels per side, and the other takes 413 ms per picture at 1080p.

## How, on Windows

`apps/windows/src/upscaler.rs` and `upscale.hlsl`: AMD's FidelityFX Super Resolution 1.0 (MIT license, notice in the file). Within the picture's Direct3D 11 drawing: colours at the received size (8 bits in SDR, 10-bit PQ in HDR), upscaling (EASU), then the same sharpness as on Mac (RCAS). Turned on, the shaders are compiled when the session starts, outside the card's lock; turned on during a session, on the side, and the picture stays stretched until then. Turned off, nothing is compiled or kept on the card, and the drawing is the same as before. The setting doesn't show if the card can't upscale.

- The card's time is read a few pictures later, without ever waiting for it, and without the app's surfaces laid on top.
- A card that can't give that time doesn't upscale: nothing would stop a PC that can't keep up.
- Offline test, without a window: `kybernow --upscale-test --cost`. In the Windows 11 VM (ARM64, 01/01/2027): letters and lines closer to the original than the stretched picture at the three sizes tried, in place to the pixel, colours and black bars kept. The virtual card gives no usable time.
- **Not tried**: a real PC (cost, automatic cut), a real session, HDR, several displays.

## How, on Linux

`apps/linux/src/device/upscaler.rs` and `src/native/upscale_gl.c`: AMD's FidelityFX Super Resolution 1.0 (MIT license, notice in the file), in OpenGL or OpenGL ES, within the context of SDL's renderer. SDL lays the picture at its own size, two passes upscale it (EASU) and sharpen it, on the same scale as on Mac (RCAS), then SDL copies the result in place of the stretched picture.

- The upscaled picture is kept until another one arrives: a menu animating over a still desktop redoes nothing.
- Nothing is created before the first upscaled picture; turned off, or when the picture already has the screen's size, the drawing is the same as before.
- A card that can't say how long it draws doesn't upscale: nothing would stop a device that can't keep up. The setting then doesn't show.

## How, on Android

`apps/android/jni/src/enlarge.rs` and `enlarge_gl.rs`, `apps/android/jni/shaders/fsr.glsl`: AMD's FidelityFX Super Resolution 1.0 (MIT licence, notice in the file), in OpenGL ES 3.

- **Off, the path is the one from before.** The decoder writes straight into the screen's surface; upscaling only costs reading a flag per picture. Nothing is created. The same goes when the picture has the screen's size.
- **On, the decoder changes its output without being reopened** (`AMediaCodec_setOutputSurface`): it writes into a separate queue, which the graphics chip reads without a copy, and the chip draws on the surface. Its shaders are prepared on another thread: the picture stays direct until then. Turning itself off goes the other way, between two pictures, with no key frame and no black screen.
- **What is counted**: from the moment the decoder lets go of the picture to the end of the chip's work, the queue included. That is the added delay, and all these chips can tell it.
- **The screen's real pixels**: a box often draws its interface in 1080p and outputs 4K. The picture is upscaled to the output's pixels.
- **In HDR, not yet**: no device has shown it. The picture goes straight to the screen; the setting shows greyed out, with “In HDR, the picture stays stretched.”, and “Sharpness” is hidden. The drawing is written (10-bit PQ from end to end, if the chip has `GL_EXT_YUV_target` and an HDR10 surface); to try it: `adb shell setprop debug.kybernow.agrandir_hdr 1`, then start the app again.
- **PyroWave**: two more passes in the Vulkan command buffer (`kn_enlarge.h`), with the same shaders, prepared on another thread: the picture stays stretched until then. Decoding counts in the measurement: it is the same chip.
- **A still desktop** sends no more pictures: when the setting changes, the app asks for one (PyroWave draws its own again).
- **A TV already upscales by itself**, with no delay, in a chip the picture would no longer go through: upscaling stays off there and the setting doesn't show. The app recognises it by its HDMI inputs or its built-in screen.
- **A box** (Shield, set-top box) shows the setting only if its output is at least 1.2 times larger than the picture. Set to 1080p, it lets the TV upscale.
- **A chip that can't** (OpenGL ES 3 without what it takes, drawing by the processor): the setting shows neither in the session nor in the settings.
- On battery: Android says so, and a box never is.
- **Checked** in the emulator (Android 17, the Mac's chip), with `apps/android/tests/agrandir/run.sh`: off, the decoder never leaves the screen; turning it on, off and the automatic cut in mid-session keep the same decoder, in H.264 and HEVC; a still desktop follows the setting; a page of text looks more like the original upscaled than stretched, and keeps its colours, in OpenGL ES as in Vulkan.
- **A console** follows the same path and its own rule (`Upscale::console()`). Its setting is on its page, under Picture.
- **Not tried**: a real console, a real device (cost, cut), a real session, PyroWave in a session, HDR, a Shield's 4K output.

## Measured

M4 Max Mac, on 29/12/2026, with `apps/macos/tests/upscale/run.sh nettete` and `cout`. The reference is the same picture, drawn directly at the screen's size.

**Likeness** to the reference, from 0 to 1 (SSIM, on letters and edges), stretched then upscaled at 40 % sharpness:

| Received → screen | Page of text | Code, dark background | Game |
|---|---|---|---|
| 1080p → 4K | 0.827 → 0.901 | 0.814 → 0.879 | 0.783 → 0.826 |
| 1440p → 4K | 0.874 → 0.914 | 0.884 → 0.924 | 0.894 → 0.915 |
| 1080p → 1440p | 0.859 → 0.887 | 0.855 → 0.875 | 0.928 → 0.939 |
| 4K → 5K | 0.909 → 0.911 | 0.876 → 0.868 | – |

- A stretched picture keeps 45 to 80 % of the edges' strength; upscaled, 89 to 120 %.
- 4K to 5K: text gains nothing there, for 4 ms more. The rule therefore leaves the picture stretched.
- After the Station's encoding (HEVC, 24 Mbit/s at 1080p), the gains are the same to within 0.005.
- At 1.1 times, the stretched picture is closer to the reference, for text as for games: hence the 1.2 limit.
- Sharpness at 100 % at twice the size: a visible halo, and a game looks less like the reference than when stretched (0.706 against 0.783).
- Game: two pictures from the repository, reduced then upscaled by the same ratio.

**Added delay**, from the drawing call to the end of the graphics chip's work, at a session's pace (medians, 60 and 120 pictures per second, SDR and HDR):

| Screen | Stretched | Upscaled | Extra |
|---|---|---|---|
| 2560 × 1440 | 0.6 to 0.7 ms | 1.7 to 1.8 ms | 1.1 ms |
| 3840 × 2160 | 0.7 to 0.9 ms | 3.0 to 3.4 ms | 2.4 ms |
| 5120 × 2880 | 0.8 to 0.9 ms | 3.6 to 5.0 ms | 4 ms |
| 6016 × 3384 | 1.0 ms | 4.4 to 5.4 ms | 4 ms |

In a real 1920 × 1080 window, from sending to the screen: 9.8 ms stretched, 10.2 ms upscaled. An upscaler rebuilt for a new size costs 2 ms more, once.

The graphics chip sets its speed by the work asked of it: MetalFX alone takes 0.4 ms to 4K when it runs flat out, 2 ms at a session's pace. A threshold in milliseconds therefore judged wrongly: the former 2 ms limit turned upscaling off in 5K and 6K on this very Mac.

HDR: a bright area keeps its value to within 0.2 % with the layer in use.

**Not tried**: a real session with a Station, a less powerful Mac, an iPhone, an iPad, an Apple TV, several displays. The simulator has no MetalFX: on iPhone and iPad, neither the cost nor the sharpness has been measured.

## API

Rust, one `Upscale` per session (`Upscale::console()` for a console):

| When | Call |
|---|---|
| At the start, and at each change, profile included | `set(upscale::on(choice, profile, base, on_battery, remembered_cut), sharpness)`; `choice` is `None` until the person touches it |
| Before drawing each picture | `picture(display, now, received, shown)`: `Plain`, `Wait(seconds)` or `Sharp(sharpness)` |
| A picture has just been upscaled | `drawn(now, ms)`, without the bar or the panels: say nothing while they are open; true, once per session: show `State::cut_notice` |
| It has just turned itself off | `is_cut()`; to remember if nothing is chosen and not on battery. Windows and Linux: `enlarge::Cuts`, one list for the whole app |
| Why it is off without a choice, for Settings | `rule::held(…)` and `held_text`; Apple: `UpscaleRule.held` |
| The person turns it back on themselves | `retry()`, never for a change of profile |
| The help under the setting | `state(display).text(language, window)` |
| The graphics chip can't do it | `unavailable()` |
| Before the session, in the settings | `plan(received, screen)` |

After `Wait`, draw the last picture again once the delay is over: a still desktop doesn't send another. Apple: `kn_upscale_*`, and in KyberKit `SessionEngine.setUpscale`, `upscaleHelp`, `onUpscaleCut`.

## Not there yet

- LG TVs and the web client have no upscaler: they stretch the picture, and the setting doesn't show there.
- Android: for a computer and for a console, in SDR.
- Linux: for a computer and for a console, in SDR. An HDR picture has its own surface, which nothing upscales yet: the setting stays, greyed out, with “In HDR, the picture stays stretched.”, and the sharpness disappears. On a Raspberry Pi, never: its graphics chip isn't strong enough.
- Windows: for a computer only. A game on a console is stretched there, and the setting doesn't show.
- Apple TV: for a console only. For a computer, the setting stays hidden: the TV already upscales the picture itself, and it would have to be measured first.
