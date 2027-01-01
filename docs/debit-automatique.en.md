# Automatic bitrate

English · [Français](debit-automatique.md)

With the “Adaptive bitrate” switch of the settings (on by default, [profil-auto.en.md](profil-auto.en.md)), the app lowers the picture's bitrate when the network is saturated, then raises it again once the network is clean: for a profile (Game, Desktop, Max, Auto) as for a bitrate set by hand. Off, the bitrate never moves. The logic lives in the core (`apps/core/src/adaptive.rs`), so it is the same in every app that uses it; the browser's web client doesn't have it yet.

## What the app looks at

Every second, the session reads what Kyber and the core already measure (`latency::Second`):

- **the network round trip** (that of Kyber's QUIC connection), compared with its lowest over the last 10 seconds: a rise of more than 15 ms, or of more than half the idle value, means a queue is filling up somewhere (router, Wi-Fi, relay);
- **lost packets**, relative to packets received (estimated from bytes, 1,200 per packet): 2 % or more, with at least 3 packets lost;
- **holes in the picture**, losses the error correction couldn't repair.

A single loaded second changes nothing: an isolated latency spike, common on Wi-Fi, has no effect. It takes two, with no clean second between them. Heavy losses (10 % or more) lower the bitrate at once.

## What it does

The app keeps a **share of the profile's bitrate**, between 1 (the profile's bitrate) and the 5 Mbit/s floor (the Station encoder's, Admin › Minimum bitrate):

- loaded network: the share is multiplied by 0.7;
- 4 clean seconds with no loaded second between them: it rises by 15 %, and only by 5 % near the bitrate that loaded the network (for one minute);
- a **light** second does not count: less than a quarter of the requested bitrate **and** fewer than ten pictures. A still screen, even one the Mac Station is sharpening, does not say the network would hold more. A film does count: each of its 24 pictures per second is capped, so it takes little bitrate even when it lacks some;
- a light second resets no count: a desktop scrolled now and then climbs back as it is used, and two loaded seconds a few light seconds apart lower the bitrate (forgotten after 4 s);
- with no other evidence, one rise per **minute** without a loaded second, as long as pictures come in: reading gets its bitrate back little by little;
- after each change, 2 seconds without a decision (the network and the encoder settle), except for heavy losses.

It is a share, not a bitrate: a change of resolution or of displays keeps the same margin. The session starts at the profile's bitrate (on the home network it gets through right away), keeps the share when the picture is restarted (same network), and relearns the idle round trip at each restart (the path may have changed: home network, relay). A new profile resets it to 1.

Automatic bitrate pauses when the app already caps the bitrate (hidden window, app in the background) or shows nothing: what gets through then says nothing about the network. It only applies to the host's picture: a KyberNow Share guest's own picture is adjusted by the Station (patch 0020), and a borrower doesn't set the bitrate.

It comes on top of the existing fallback (“no picture”: capped bitrate, then 4:2:0): the fallback remains the last resort when nothing arrives at all.

Each change is written to the app's log: “débit automatique : 60 → 42 Mb/s (profil 60 Mb/s, aller-retour 41 ms, 0 paquets perdus)”.

## PyroWave: paused, and “Switch to HEVC” when the network is saturated

With PyroWave ([pyrowave.en.md](pyrowave.en.md)), the automatic bitrate is **paused**. PyroWave encodes each frame on its own, with a fixed budget: 30 % less bitrate spoils every frame at once, where HEVC spreads the drop. And PyroWave's bitrate is already fitted to the link by the lowered resolution (the Station's, the link's and the app's ceiling), which lowers the resolution rather than sharpness.

The network is still watched with the same signs. When it is saturated for **5 seconds in a row** (`PYROWAVE_STRAIN`), the core sends the `PyroWaveStrained` notice: the apps show the banner “The network is saturated”, “The picture may stutter.”, with “Switch to HEVC” (same shape as the start banner, [link-ui.en.md](link-ui.en.md)). Once per session, for the host only, and not when the app already caps the bitrate (hidden window). In HEVC, the automatic bitrate takes over again.

## On the Station: the bitrate changes live

The app sends the new bitrate through Kyber's `/set_bitrate`, which hands it to the encoder. The patch `server/kyber-patches/0026-kymedia-ffmpeg-debit-en-direct.patch` (FFmpeg 8.1, Windows, Mac and Linux Stations) makes a bitrate change free:

- **NVENC**: FFmpeg reset the encoder and forced a keyframe at every bitrate change. The patch changes the bitrate without a reset or a keyframe (dynamic change, which NVENC accepts when the card reports it). The encoder's buffer (VBV), set by default to 2 seconds of the initial bitrate, follows the new bitrate: otherwise a lowered bitrate would still let through the bursts of the old one.
- **VideoToolbox**: FFmpeg only read the bitrate when the session was created; a change while encoding was ignored. The patch hands it to the session (`AverageBitRate`) before the next frame.
- **VA-API** (Linux Station, AMD and Intel cards): FFmpeg only sent the rate control parameters with IDR frames (every 10 s on the Linux Station). The patch scales them to the new bitrate (HRD buffer included) and sends them with the next frame, without a keyframe.

Without this patch (older Station), automatic bitrate still works, but each change costs a keyframe on NVENC and has no effect on the Mac Station (on the Linux Station with VA-API, it waits for the next IDR frame).

## On the Station: every frame fits its share

Changing the bitrate is not enough: each frame must also stay roughly within its share of it (the bitrate divided by the frame rate). A much heavier frame, at a scene change or when a window opens, takes several frame times to leave, and every frame after it waits behind it.

Before, nothing prevented it:

- **NVENC** kept the encoder's buffer (VBV) that FFmpeg sets by default: 2 seconds of the bitrate. A single frame could weigh up to 120 times its share.
- **Mac Station**: no keyframe interval was given to VideoToolbox, and FFmpeg puts one **every 12 frames** (5 a second at 60 Hz), each much heavier than the others. The `low_delay` option Kyber passed did nothing (it is an FFmpeg flag, not an option).
- **AMF** left the keyframe interval to the driver, **VA-API** put one every 120 frames (2 s).

The patches `server/kyber-patches/0030-*` (Windows, Mac and Linux Stations) and `server/macos/kyber-patches/0030-*` (VideoToolbox) set the encoders for the lowest delay:

- **One frame at a time.** New FFmpeg option `kn_vbv_frames` (FFmpeg patch `0030-avcodec-kybernow-vbv`, added by `0030-kymedia-ffmpeg-vbv-une-image.patch`): the encoder's buffer is one frame at the peak rate (the bitrate itself, unless set otherwise). FFmpeg computes it from the display's frame rate when the encoder opens, then again at every bitrate change (`/set_bitrate`), before the next frame and still without a keyframe.
- **A floor for keyframes.** Never under 150 kbit nor 0.1 bit per pixel (207 kbit in 1080p, 829 kbit in 4K): at a low bitrate and a high frame rate, a single frame (8 kbit at 500 kbit/s and 60 Hz) could not hold a readable keyframe.
- **A keyframe every 600 frames** (10 s at 60 Hz) everywhere, as NVENC already did. A client that lost a frame asks for one (`/force_idr`).

| Encoder | Setting |
| --- | --- |
| NVENC (Windows, Linux) | constant bitrate (`rc cbr`), one-frame buffer |
| AMF (Windows) | constant bitrate, one-frame buffer enforced (`enforce_hrd`), no filler data, low-latency mode; peak rate and buffer changed live with the bitrate |
| Quick Sync (Windows) | constant bitrate (chosen by FFmpeg when the peak equals the bitrate), one-frame buffer |
| VA-API (Linux) | constant bitrate, one-frame buffer (four with H.264 on Intel, below), taken as is at every bitrate change |
| VideoToolbox (Mac) | `DataRateLimits` window of one frame instead of one second, changed live with the bitrate; when VideoToolbox drops a picture to hold it, it is widened for a minute and pictures are left out before encoding (Mac 0096) |
| x264 (fallback) | one-frame buffer; after a pause, the bitrate gained counts only up to that buffer (0110, below) |

**x264 after a pause** (patch 0110). Without it, a frame arriving later than the announced rate counted more bitrate gained than the buffer holds: the last rows of each slice stayed stuck on an old picture, and the bitrate collapsed. Measured on a Mac in 1080p and 2360 × 1640, desktop and game scenes, at 50 Mbit/s:

| | Without | With |
|---|---|---|
| Six films that broke the picture | 6 to 8 wrong rows | none |
| Game at 30 frames per second | 2.4 Mbit/s | 13 |
| Desktop at 30 frames per second | 2.4 Mbit/s | 8 |
| Game, 5 frames per second | 1.9 Mbit/s | 2.2 |
| Game at 120 frames per second, announced as 60 | 36 Mbit/s | 36 |

At a steady 60 frames per second, the bitrate does not change. Under 60, a frame takes longer to leave than before, because it finally has its proper size: 13 ms at most for an announced rate of 60, which is its share of one frame. A constant rate (`force-cfr=1`) was ruled out: at 120 frames per second announced as 60, the sending queue rose to 90 ms. Not yet tried in a session.

**Four frames for H.264 through VA-API, on Intel** (patch 0104). With one, Intel's H.264 encoder never brings the quality back after a movement, even on a still screen. Measured by a user on an Intel UHD 630, at 20 Mbit/s, one second after the movement stops: 28.8 dB with one frame, 44.2 with three, 53.3 with four. HEVC is hardly affected and keeps one frame, like the other encoders and the other cards, AMD included: nobody measured them.

The effect on the delay, computed and not measured: a frame can take up to four times its share, mostly after a large change on screen. At 20 Mbit/s and 60 frames per second, it takes 13 ms at most to leave on a 100 Mbit/s link, instead of 3. On a link just at the bitrate, 67 ms instead of 17, for a few frames. On a calm screen nothing changes.

PyroWave keeps its own settings. Every option can be overridden in `kyber_config.toml`, section `[kyavserver.video_encoder_config]` (for example `kn_vbv_frames = 0`: back to FFmpeg's buffer).

**Apple's low-latency mode left out.** Measured on the Mac Station (Apple silicon), `EnableLowLatencyRateControl` ignores the `DataRateLimits` window (same frame sizes with or without) and encodes slower than the normal mode, which already outputs one frame per frame received. It stays off.

**Measurements** (the author's Mac for VideoToolbox, an arm64 Linux VM for x264; 1080p60, synthetic desktop with one scene change a second and scrolling, bitrate of 10 then 4 then 20 Mbit/s changed while encoding; average delay to send each frame over a link at the target bitrate, queue included):

| | Keyframes out of 600 | Average send delay | Longest |
| --- | --- | --- | --- |
| HEVC, before | 50 | 1,152 ms | 1,990 ms |
| HEVC, after | 1 | 20 ms | 284 ms |
| H.264, before | 50 | 156 ms | 629 ms |
| H.264, after | 1 | 14 ms | 208 ms |
| x264, before | 3 | 1,880 ms | 4,269 ms |
| x264, after | 1 | 9 ms | 44 ms |

x264 holds the buffer to the letter (largest frame: 30 KB instead of 479 KB). VideoToolbox lets scene changes stay heavier than their share (it doesn't hold the window exactly): they are the floor of the remaining delay on a Mac. Encoding time doesn't grow (a few milliseconds a frame, a little less than before). The bench is `server/kyber-patches/tools/encoder-frame-bench.c` (NVENC, AMF, Quick Sync, VideoToolbox; options from before or after).

## In the statistics: the target bitrate

Every second, the core gives the apps the bitrate it asks of the computer and what sets it (`Second::target`, `adaptive::TargetBitrate`); the statistics show it under “Bitrate” (“Target bitrate” line and a line on the graph, [link-ui.en.md](link-ui.en.md)). When several things apply, the one that sets the value is told, in the order the session applies them: the app's cap (“20 Mbit/s · window hidden”), then the fallback (“15 Mbit/s · lightened stream”), then automatic bitrate (“42 / 60 Mbit/s · lowered, network saturated”); otherwise the kind of setting: “320 Mbit/s · PyroWave, Auto paused”, “80 Mbit/s · set by hand”, “60 Mbit/s · Auto”. A cap above the bitrate sets nothing. API and bridges: [apps/core/README.en.md](../apps/core/README.en.md#target-bitrate-in-the-statistics-srcadaptivers-srcsessionrs-srclatencyrs).

## Not done

- Nothing warns of a link that is too weak, apart from the target bitrate in the statistics (below; not in the LG TV app).
- **AMD cards** (AMF encoder): the bitrate changes live since 0.11.1 (FFmpeg patch 0023 of 0026); **Intel** (Quick Sync): each change resets the encoder (a keyframe), which FFmpeg does on its own.
- **One-frame buffer** (patches 0030): measured on the Mac Station only. VA-API was, by a user on an Intel card, hence patch 0104; NVENC, AMF and Quick Sync are built, not yet tried on a real card; to check: no skipped frame nor blocks at a scene change, a readable keyframe at a low bitrate, an average bitrate close to the target.
- No lower resolution or frame rate: only the bitrate moves.
- Error correction no longer moves on its own: with a Station that has the feedback channel, it follows the measured losses and stays within the 30 % share the profile leaves it; beyond, the bitrate asked for drops accordingly (`TargetInputs::repair_pm`, reason "lowered"), PyroWave included. With an older Station it keeps its fixed 30 % share ([canal-de-retour.en.md](canal-de-retour.en.md)).
- With the feedback channel, losses are the ones the app counts on the Station's datagrams (`Second::feedback`), no longer an estimate from QUIC's counters.
- The browser's web client keeps its fixed bitrate, and doesn't show the “The network is saturated” banner with PyroWave.
- Values set by reasoning and the core's tests, not yet on a really saturated network (loaded Wi-Fi, 4G, relay).

## Tests

`cargo test -p kybernow-core adaptive` (the logic: clean home network, growing queue, isolated Wi-Fi spike, heavy losses, still desktop, floor, climbing back, careful climb, still screen, desktop that climbs back as it is used, film at 24 pictures per second at 120 Hz and next to a still screen, reading, loaded seconds spread out, no picture, new path, holes) and `… debit_automatique` (the session: profile only, paused under an app cap, bitrate set by hand untouched, target bitrate and its reason), `… debit_vise` (reasons, precedence, texts). The FFmpeg patch is built for the Mac (VideoToolbox) and for Windows (NVENC, cross-compiled), not yet tried on a Station. Patches 0030: `cargo test -p kyavservice rate_control` (each encoder's options), and a VideoToolbox bench (the patched FFmpeg built for the Mac, encoding synthetic frames, measurements above).
