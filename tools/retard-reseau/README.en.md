# Picture delay on an imperfect network

English · [Français](README.md)

Two tests of the same problem: the network does not keep up for a moment, and the picture, the sound or the inputs fall behind. What is fixed with them: [docs/file-de-l-image.en.md](../../docs/file-de-l-image.en.md).

## The simulation (`src/`)

In virtual time: Kyber's real quinn-proto, the real picture queue and the real Cubic floor (patch 0101), the real repair and the real automatic bitrate, taken from their sources at build time. Nothing depends on the load of the machine; same seed, same network.

```bash
cd tools/retard-reseau && cargo run --release -- perte=0.05
```

It needs Kyber's sources with the patches applied, in `third_party/kyber-desktop` (or `KYMUX=<kymux folder>`). Without arguments: the list of settings (bitrate, keyframes, isolated or bursty losses, narrow line, file transfer next to it, network that stops). Four lines per test: `avant` (before, 8 MiB queue), `court` (3 MiB), `file` (the bounded queue alone), `après` (after: the queue and the floor).

## The real bench (`reel/`, `banc.sh`)

Kyber's real transport (kyproto, kynet, quinn) between two processes, one for the Station, one for the app: synthetic picture, sound every 10 ms, control every 100 ms, repair and automatic bitrate. `banc.sh` puts an imperfect network between them (`netem`, `tbf`), in network namespaces of its own, without touching the machine's interfaces. Linux, as root.

```bash
sudo ./banc.sh <program before> <program after> [cases…]
```

The program before is built with `--features avant`, on a kymux without patch 0101.

## Reading a line

Frames shown (share of those the encoder made); delay, from the encoder to the app (median, 95th percentile, worst); stops of more than 100 ms between two frames; bitrate asked for by the app, and received; delay of the sound, share lost and gaps of more than 100 ms; delay of the control; frames skipped and keyframes. The first five seconds do not count.
