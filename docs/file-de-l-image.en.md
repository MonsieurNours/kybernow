# The picture on time on a network that does not keep up

English · [Français](file-de-l-image.md)

When the network is too slow for a moment, the picture waits its turn on the computer. It could wait there for several seconds, and the sound with it. It now stays 100 ms at most: past that, the Station skips the late frames and is on time again at once. Everything happens on the Station (patches 0101, Windows, Mac and Linux): the apps already installed and the web client benefit without an update.

## The defect

- **A queue with no limit in time.** What the network does not take at once waits in quinn (QUIC), which kept up to 8 MB per device: more than three seconds of picture at 20 Mbit/s. Once the queue was full, the oldest packets were dropped one by one, which damaged almost every frame.
- **The same queue for everything.** The sound and the beats of the feedback channel waited behind the picture.
- **Cubic collapses at the slightest loss.** quinn's congestion control takes any loss for a full network: one packet lost in two thousand is enough to bring its window under what the picture needs.
- **The automatic bitrate saw nothing** while the queue filled up: neither a loss nor a longer round trip.

## What the Station does

### A queue of its own for the picture, bounded in time

The picture waits in its own queue (`kyproto/src/picture_queue.rs`), before quinn's. quinn is only given what the path carries in **8 ms**: the sound, what goes with the inputs and the control wait a few milliseconds behind it, never a whole frame. On a local network, 8 ms are several frames: they leave at once, as before.

When a frame has waited **more than 100 ms**:

1. all those waiting are **skipped, whole**; the frame already begun leaves to its end;
2. the Station at once asks the encoder for a frame that only depends on the last one that left ([reprise-apres-perte.en.md](reprise-apres-perte.en.md)): without a keyframe when the encoder can, otherwise a keyframe;
3. the frames encoded in the meantime, which depend on those skipped, do not leave.

The picture therefore jumps a tenth of a second instead of freezing while the queue empties.

What is never skipped: **the frame that repairs**, even if it waits. As long as it has not begun to leave, those that follow it are skipped without asking for anything: a device that no longer answers does not have an encoder that others share make keyframes without end. The repair of what followed is asked for when it leaves, and two requests are at least 150 ms apart per display. While a large keyframe leaves (in 4K, this can take more than 100 ms), the next frames have their 100 ms from its end. With PyroWave, where each frame stands alone, only the last one is kept and nothing is asked for.

A repair asked for that does not come is asked for again every 250 ms; after one second, the frames leave again as they are, and the app asks for a keyframe itself, as before.

The packet numbers of the skipped frames are used again: the app does not wait for a packet that will never come. **The automatic bitrate is told all the same** ([debit-automatique.en.md](debit-automatique.en.md)):

- in HEVC and H.264, on the engines that number their images, the app sees the number skipped;
- otherwise (AV1, PyroWave, Linux's libavconv engine), the Station leaves datagram numbers empty, 5% of those of a second and three at least: the app sees a loss and goes one step down. The Station knows that nothing was lost, and does not increase the error correction.

Each device has its own queue. A slow viewer delays neither the host nor the others, and a recording, which reads the encoder directly, never gets a gap from this. With several displays, only the late one is skipped and repaired.

### The Desktop profile: a retransmitted stream

The Desktop profile does not send the picture in datagrams but on a stream, where all that is lost is sent again. Once written to that stream, nothing can be skipped any more, and quinn kept up to 10 MB there: it was the same delay, without the sound suffering from it.

The Station therefore only writes to the stream what the path takes at once (its window, plus 8 ms); the rest waits in the same queue, bounded to 100 ms, with the same rules (`video_reliable.rs`). A frame begun is always finished. For the app, it is the same stream: it only sees fewer frames, and the one that repairs. The transport by groups of pictures (`GopStream`), which no KyberNow app uses, is not concerned.

### A floor for Cubic

Cubic's window no longer goes under what carries the picture for **one round trip and two frames** (`kynet/src/driver/congestion.rs`). The picture's bitrate is already bounded by the one the app asks for.

The floor gives way, and Cubic is alone again, when the path is really full:

- more than 5% lost over one second, or a router that says itself that it is full (ECN): for 2 s;
- a round trip 40 ms longer than at rest (a queue fills up in the router or the Wi-Fi): until it comes back down.

PyroWave has no floor: hundreds of Mbit/s held by force would drown a line that is too small. It is made for the cable, where Cubic is enough.

### The queue hidden on the path

Bounding the Station's queue is not enough: another one can form after it. The socket's send buffer (8 MiB asked for by 0007, granted by Windows, capped by Linux), the Wi-Fi driver or the router sometimes keep several seconds of picture. Nothing is lost there, so Cubic makes it longer as long as there is room. Reducing the send buffer solves nothing: a size is not a duration (1 MiB is 0.56 s at 15 Mbit/s), and the queue can be elsewhere.

- **Emptying it** (`congestion.rs`). When the round trip is 80 ms over its rest, the window comes down to what the path carries in one round trip at rest, from what was really received, until the queue is empty. It then grows back by a sixteenth per round trip. If the queue is still there once ours has left, it is a neighbour's: the Station keeps its share, and does not try again for 10 s.
- **Not seeing it where it is not.** A queue grows packet by packet. A round trip 40 ms longer from one packet to the next is something else: the network stopped for a moment, or the path changed (Wi-Fi to 4G, a VPN, a far relay). The Station then waits for the packets that left after this jump. If they come back fast, it was only a stop; if they are as slow, the path is longer, and this is its new rest.
- **Not moving it into quinn** (`flow.rs`). A full socket leaves the window open, and quinn then kept up to a second of picture, with the sound behind. When its queue has not emptied for 30 ms, it is only given four times what really goes through in 8 ms. A healthy path empties it between two frames, and is never limited.

**Ruled out: BBR.** quinn calls it experimental, and it takes the place of the home's other uses: on a 25 Mbit/s line, it left only 2.8 Mbit/s to a file transfer next to it.

## Setting

None. “Frame send queue” (Deep or Short) is gone from Admin: it chose between two sizes, 8 and 3 MB, and even the small one kept nearly two seconds of picture. The `datagram_send_queue` key of an old settings file is ignored.

## Measurements

### Real sessions, against a real Station

The Linux Station in a virtual machine, its controller before and after this patch, the core of the apps without a window (`apps/core/examples/reseau.rs`), `netem` network, 2026-12-29. Noisy screen, H.264 by the processor (x264), which only repairs with keyframes; about 20 Mbit/s and 45 images per second, automatic bitrate, one to three sessions of 25 to 30 s. 95th percentile delay, above the shortest of the session.

| Profile and network | Picture before | Picture after | Sound before | Sound after | Sound gaps per minute |
|---|---|---|---|---|---|
| Desktop, 0.05% lost at 48 ms | 7.5 to 10.2 s | **39 to 43 ms** | 51 to 72 ms | 42 to 47 ms | 0 to 2 → 0 |
| Desktop, 15 Mbit/s line | 3.5 s | **112 to 180 ms** | 137 ms | 100 to 115 ms | 0 → 5 to 8 |
| Desktop, 50 Mbit/s and a file transfer | 0.8 s | **203 ms** | 89 ms | 118 ms | 0 → 0 |
| Desktop, no limit | 18 ms | 7 ms | 50 ms | 45 ms | 0 → 0 |
| Other profiles, 0.05% lost at 48 ms | 3.4 s | **66 to 87 ms** | 3.5 s | 43 to 58 ms | 86 → 0 to 10 |
| Other profiles, 15 Mbit/s line | 2.4 s | **106 to 184 ms** | 2.4 s | 107 to 134 ms | 28 → 0 to 4 |
| Other profiles, 50 Mbit/s and a file transfer | 5.8 s | **98 to 105 ms** | 5.8 s | 93 to 121 ms | 32 → 0 to 6 |
| Other profiles, no limit | 11 ms | 6 ms | 45 ms | 45 ms | 0 → 0 |

An older app (core 0.13.2) against this Station: 30 ms with 0.05% lost and 200 ms at 15 Mbit/s with the Desktop profile, 158 ms at 15 Mbit/s otherwise. In the streams received with the Desktop profile (four sessions, 331 to 451 frames, 10 to 16 repairs), the decoder finds no frame missing between two repairs; before, it found 1 to 19 per session with the other profiles. One or two remain with those, at the start on the 15 Mbit/s line: packets dropped by the router, reported and repaired, never a frame skipped.

The screen that moves then stops, on the 15 Mbit/s line: the last frame received is the screen's.

### Kyber's real transport

`tools/retard-reseau/banc.sh`, in a Linux machine: the real kyproto and quinn between two processes, the system's imperfect network (`netem`), 40 s per test, 2026-12-29. Synthetic picture at 20 Mbit/s and 60 images per second, unless stated; 95th percentile delay.

| Situation | Delay before | Delay after | Stops of more than 100 ms, before → after | Sound before | Sound after | Sound lost; gaps per minute, before → after |
|---|---|---|---|---|---|---|
| No limit, 60 Mbit/s | 5.2 ms | 5.0 ms | 0 → 0 | 1.8 ms | 1.3 ms | 0 → 0 |
| No limit, 150 Mbit/s at 120 images per second | 6.1 ms | 5.6 ms | 0 → 0 | 2.9 ms | 2.5 ms | 0 → 0 |
| No limit, PyroWave at 300 Mbit/s | 9.8 ms | 9.9 ms | 1.5 → 0 | 5.2 ms | 4.8 ms | 0 → 0 |
| 1 Gbit/s, 1 ms, 60 Mbit/s | 7.6 ms | 6.2 ms | 3 → 0 | 3.2 ms | 2.4 ms | 0; 3 → 0 |
| 0.05% lost, 48 ms | 7.4 s | **35 ms** | 10 → 0 | 7.4 s | 30 ms | 16% → 0; 7 → 0 |
| 0.5% lost, 48 ms | 7.5 s, 1% of the frames | **35 ms** | 40 → 0 | 7.5 s | 30 ms | 47% → 0; 63 → 0 |
| The same 0.05%, in bursts of ten packets | 28 ms | 27 ms | 3 → 1.5 | 27 ms | 27 ms | 0 → 0 |
| The same 0.5%, in bursts | 4.9 s | **33 ms** | 16 → 18 | 4.8 s | 29 ms | 1% → 0; 4 → 0 |
| 15 Mbit/s line | 4.7 s | **144 ms** | 4 → 0 | 4.6 s | 105 ms | 0; 4 → 0 |
| The same, automatic bitrate off | no picture | **236 ms**, one frame in two | 60 s → 5 s per minute | 2.2 s | 124 ms | 47% → 0; 126 → 0 |
| 50 Mbit/s and a file transfer | 5.9 s | **195 ms** | 3 → 3 (15 s → 1 s per minute) | 6.5 s | 139 ms | 2% → 0; 19 → 0 |
| 4K at 60 Mbit/s, keyframes eight times heavier, 80 Mbit/s line | 0.7 s | **39 ms** | 0 → 4 | 0.7 s | 32 ms | 0 → 0 |
| The same, with 0.05% lost | 2.7 s | **44 ms** | 18 → 12 | 2.6 s | 37 ms | 0; 24 → 1.5 |
| Desktop, no limit, 60 Mbit/s | 1.9 ms | 2.4 ms | 0 → 0 | 1.1 ms | 1.2 ms | 0 → 0 |
| Desktop, 0.05% lost, 48 ms | 1.4 s, one frame in two | **39 ms** | 4 → 0 | 38 ms | 28 ms | 0 → 0 |
| Desktop, 15 Mbit/s line | 0.8 s, two frames in three | **199 ms** | 8 → 4 | 128 ms | 110 ms | 0 → 0 |
| Desktop, 50 Mbit/s and a file transfer | 0.8 s | **233 ms** | 6 → 8 | 125 ms | 125 ms | 0 → 0 |

With the Desktop profile, the control (60 bytes every 100 ms, on a stream of its own) arrives in 30 ms with losses, in 111 ms on the 15 Mbit/s line and in 127 ms with the file transfer: the router's queue, not the picture's.

#### 2027-01-01, against the real 0.13.5

The same bench, 25 s per test, with the hidden queue emptied. "Before" is built from the v0.13.5 tag. The virtual machine sometimes freezes for a few tens of milliseconds; a witness notes it, and the tests too affected were run again.

| Situation | Delay, 0.13.5 | Delay after | Sound | Frames shown |
|---|---|---|---|---|
| Cable, 60 Mbit/s | 4.3 ms | 4.4 ms | 1.0 → 1.5 ms | 100 → 100% |
| Cable, 150 Mbit/s at 120 images per second | 9.3 ms | 4.6 ms | 8 → 1.4 ms | 92 → 99% |
| Cable, PyroWave at 300 Mbit/s | 14 ms | 11 ms | 7 → 6 ms | 97 → 98% |
| 0.05% lost, 48 ms | 5.1 s | **35 ms** | 5.2 s → 29 ms | 71 → 100% |
| 15 Mbit/s, router that keeps 100 ms | 4.7 s | **188 ms** | 4.7 s → 118 ms | 89 → 94% |
| 15 Mbit/s, router that keeps 3 s | 2.9 s | **173 ms** | 3.3 s → 116 ms | 85 → 95% |
| 15 Mbit/s, queue on the computer, 8 MiB (Windows) | 5.9 s | **162 ms** | 5.8 s → 119 ms | 100 → 96% |
| The same, Linux send buffer | 4.7 s | **155 ms** | 4.6 s → 104 ms | 94 → 97% |
| 5 Mbit/s, queue on the computer, 8 MiB | 7.1 s | **286 ms** | 16 s → 243 ms | 3 → 55% |
| 50 Mbit/s for 80, queue on the computer, 8 MiB | 2.3 s | **159 ms** | 2.3 s → 78 ms | 96 → 97% |
| 50 Mbit/s and a file transfer (six turns) | 5.7 s | **167 to 262 ms** | 5.7 s → 122 to 179 ms | 82 → 60 to 94% |
| Round trip from 14 to 180 ms in session | 95 ms | 95 ms | 94 → 93 ms | 99.5 → 99.5% |
| 200 ms stops, 40 Mbit/s over 200 | 314 ms | **21 ms** | 350 → 111 ms | 99 → 96% |
| 300 ms stops, the same | 203 ms | **9 ms** | 188 → 174 ms | 99 → 93% |
| 300 ms stops, 24 Mbit/s | 3.1 s | **241 ms** | 3.0 s → 255 ms | 93 → 97% |
| 300 Mbit/s for 250, large keyframes | 0.8 s | **179 ms** | 0.9 s → 87 ms | 82 → 87% |
| Desktop, cable, 60 Mbit/s | 1.8 ms | 3.4 ms | 1.1 → 2.3 ms | 100 → 100% |
| Desktop, 0.05% lost | 1.5 s | **37 ms** | 37 → 28 ms | 60 → 100% |
| Desktop, 15 Mbit/s | 0.7 s | **143 ms** | 124 → 108 ms | 68 → 99% |
| Desktop, 15 Mbit/s, screen that moves then stops | 0.56 s | **160 ms** | 119 → 99 ms | 99 → 98% |

- **Next to a file transfer**, emptying the hidden queue costs nothing: alternating six times, 210 ms on average with and without, 10 stops per minute against 18. A first, isolated test had given 407 ms and 70 stops; eight others did not find it again. The trace shows one or two attempts per minute, and the neighbour almost always recognised.
- **Compatibility**: the new Station facing the 0.13.5 app gives the same delays as facing the new one. The 0.13.5 Station facing the new app keeps its own: nothing breaks, nothing improves.
- **Real sessions** (x264, Desktop then other profiles): 15 Mbit/s, 161 and 114 ms; 50 Mbit/s and a file transfer, 160 to 230 ms against 8 to 9 s. The app with the 0.13.5 core facing the new Station: 56 and 58 ms with 0.05% lost, 90 to 198 ms at 15 Mbit/s; the new app facing the 0.13.5 Station: 4.8 to 6.3 s with the same losses, as today. That 0.13.5 Station is the real installed Kyber, with the Admin of a test Station.

### The simulation

Simulation (`tools/retard-reseau`), picture at 20 Mbit/s and 60 images per second, 48 ms round trip, automatic bitrate, five draws of one minute. Delay of the picture, from the encoder to the app, 95th percentile; stops of more than 100 ms between two frames, per minute.

| Situation | Delay before | Delay after | Sound before | Sound after | Stops before | Stops after | Bitrate asked for, before → after |
|---|---|---|---|---|---|---|---|
| Healthy network | 25.6 ms | 25.6 ms | 24 ms | 24 ms | 0 | 0 | 20 → 20 Mbit/s |
| 0.05% lost | 5.8 s | **30 ms** | 5.8 s | 26 ms | 2 | 0 | 9.8 → 20 |
| 0.5% lost | 7.7 s | **29 ms** | 7.7 s | 26 ms | 41 (97% of the frames lost) | 0 | 5.2 → 20 |
| 15 Mbit/s line | 4.4 s | **103 ms** | 4.4 s | 83 ms | 4 | 1 | 9.9 → 11 |
| 50 Mbit/s and a file transfer | 5.7 s | **130 ms** | 6.4 s | 121 ms | 1 | 8 | 6.6 → 9.6 |
| 25 Mbit/s and a file transfer | 7.8 s | **147 ms** | 7.8 s | 123 ms | 31 | 14 | 5.5 → 6.7 |
| 4K at 60 Mbit/s, keyframes eight times heavier, 80 Mbit/s line, 20 ms, 0.05% lost | 1.8 s | **25 ms** | 1.8 s | 22 ms | 4 | 2 | 19 → 56 |
| The same 4K over 50 Mbit/s, no loss | 1.0 s | **80 ms** | 0.8 s | 77 ms | 2 | 16 | 31 → 38 |
| PyroWave at 400 Mbit/s over 300 | no picture | **188 ms** | 203 ms, 42% lost | 91 ms | nothing shows | 0 | no automatic bitrate |

**On everyday networks**, 2027-01-01, automatic bitrate. "8 MiB": the line's queue is on the computer itself, like a Windows Station over Wi-Fi.

| Network | Delay before | Delay after | Sound before → after | Frames shown | Stops per minute | Bitrate received, Mbit/s |
|---|---|---|---|---|---|---|
| 500 Mbit/s fibre, 12 ms, picture at 60 | 8.6 ms | 8.6 ms | 6 → 6 ms | 100 → 100% | 0 → 0 | 66 → 66 |
| The same, 0.05% lost | 1.2 s | **8.6 ms** | 1.4 s → 6 ms | 91 → 100% | 4 → 0 | 44 → 66 |
| Weak Wi-Fi: 40 Mbit/s for 50, 0.3% lost, 120 ms stops, 8 MiB | 1.5 s | **104 ms** | 1.5 s → 50 ms | 100 → 97% | 14 → 15 | 32 → 34 |
| The same, Linux Station (416 KiB) | 1.5 s | **105 ms** | 1.5 s → 46 ms | 100 → 98% | 16 → 15 | 32 → 34 |
| Wi-Fi that is enough, same stops: 80 Mbit/s for 40 | 55 ms | **44 ms** | 49 → 21 ms | 100 → 99.8% | 15 → 15 | 45 → 45 |
| 4G at 12 Mbit/s, 1.5 s of queue, 0.2% lost | 7.7 s | **124 ms** | 7.7 s → 108 ms | 9 → 93% | 56 s → 2 s frozen | 5 → 10 |
| 4G at 30 Mbit/s, 1 s of queue, 200 ms stops | 7.7 s | **44 ms** | 7.7 s → 110 ms | 25 → 95% | 46 s → 4 s frozen | 6 → 22 |
| 4G at 5 Mbit/s, under the lowest bitrate | 7.8 s | **289 ms** | 7.7 s → 238 ms | 1 → 50% | 60 s → 3 s frozen | 4 → 4 |
| Tight line: 20 Mbit/s for 20, 100 ms router | 3.3 s | **71 ms** | 3.2 s → 60 ms | 95 → 100% | 2 → 0 | 18 → 18 |
| The same, 800 ms router | 2.7 s | **69 ms** | 2.6 s → 59 ms | 98 → 100% | 1 → 0 | 18 → 18 |
| 15 Mbit/s in AV1, large keyframes, 8 MiB | 4.6 s | **121 ms** | 4.6 s → 94 ms | 100 → 98% | 0 → 3 (0.3 s) | 11 → 13 |
| 300 Mbit/s for 250, large keyframes | 19 ms | 19 ms | 16 → 15 ms | 100 → 100% | 0 → 0 | 268 → 257 |

The price, where the line is not enough: 2 to 3% of frames skipped and, sometimes, more hitches, but brief ones. Without emptying the hidden queue, the 100 ms bound still left 4.2 s of delay in the AV1 case, and 0.7 s on the tight line behind an 800 ms router.

**A path that changes or stops is not taken for a queue** (no line that is too small):

| Situation | Delay before → after | Stops per minute | Bitrate received, Mbit/s |
|---|---|---|---|
| Round trip from 14 to 130 ms in session, picture at 20 | 67 → 67 ms | 0 → 0 | 15 → 15 |
| From 14 to 180 ms | 92 → 92 ms | 0 → 0.4 | 15 → 15 |
| From 14 to 130 ms, 15 Mbit/s line with 1.5 s of queue | 2.1 s → **107 ms** | 1 → 0 | 11 → 10 |
| From 14 to 130 ms, 0.2% lost | 1.5 s → **72 ms** | 21 (44 s) → 2 | 8 → 16 |
| 200 ms stops, picture at 40 over 200 | 45 → **35 ms** | 15 → 15 | 44 → 43 |
| 300 ms stops | 128 → **110 ms** | 14 → 14 | 34 → 38 |

**The size of the send buffer no longer matters**, 15 Mbit/s line: 112 ms with 8 MiB, 121 with 416 KiB, 144 with 128 KiB, 111 with a router that keeps 3 s (with the bound alone: 4.2 s, 0.33 s, 2.1 s and 2.1 s).

**On a healthy cable, nothing changes** (1 Gbit/s, 0.6 ms):

| Picture | Median and 95th percentile delay, before | After | Bitrate received, before and after |
|---|---|---|---|
| 60 Mbit/s, 60 images per second | 1.4 and 1.5 ms | 1.4 and 1.5 ms | 65.7 Mbit/s |
| 150 Mbit/s, 120 images per second | 1.6 and 1.8 ms | 1.6 and 1.8 ms | 163 Mbit/s |
| PyroWave, 400 Mbit/s | 7.4 and 8.4 ms | 7.4 and 8.4 ms | 425 Mbit/s |

On a line that is too small, the price of the delay removed is a brief, more frequent hitch, until the automatic bitrate goes down.

## Limits

- Losses of 0.5% in bursts of ten packets: the delay goes away (4.9 s to 33 ms), not the stops, as many as before (18 per minute against 16). A burst takes more of a frame than the error correction repairs.
- **Still screen under GNOME**: the repair of a frame waits for the next one, which GNOME only gives again once per second. On Windows and on the Mac, the encoder takes the last image again within 50 ms (0060).
- **x264 on a screen that stops**: it can leave a few bands of the image before, for lack of bitrate when everything changes. Seen twice in eight with the old controller, four times in twelve with the new one, including with the Desktop profile where nothing is lost. Compared on 2027-01-01: twice in four with 0.13.5 as with this one, the same bands, without a single missing frame. It comes from the encoder.
- A line shared with a large file transfer remains difficult: the round trip grows by the whole queue of the router, which the Station cannot empty for the neighbour.
- **A stop of the network on an almost full line**: the queue it makes comes all at once, and can be taken for a longer path. 24 Mbit/s line, 300 ms stops: the delay stays under the former one (248 ms against 299), but the bitrate asked for goes down to 9 Mbit/s instead of 12, and the picture is frozen 3.7 s per minute instead of 2.8.
- **A 300 Mbit/s line almost full, with large keyframes**: 233 to 244 Mbit/s asked for out of 250. Before, 250 with the queue on the computer, 163 to 192 with it in the router.
- A bitrate set by hand well above the line, with “Adaptive bitrate” off: the picture stays on time, but stutters.
- The web client's WebSocket fallback (TCP) has no datagrams: it keeps its own queue.

## In the log

kycontroller writes, at most every 10 seconds when it happens: “The network does not keep up: 12 frames skipped to stay on time (30 since the start)”. Each repair is at `debug` level: “5 late frames skipped … repaired up to …”.

## Tests

`cargo test -p kyproto picture_queue` and `cargo test -p kynet` (kymux, patches applied); simulation and bench of the real transport: [tools/retard-reseau](../tools/retard-reseau/README.en.md).
