# Retard de l'image sur un réseau imparfait

[English](README.en.md) · Français

Deux essais du même problème : le réseau ne suit plus un instant, et l'image, le son ou les entrées prennent du retard. Ce qu'on corrige avec : [docs/file-de-l-image.md](../../docs/file-de-l-image.md).

## La simulation (`src/`)

À temps virtuel : le vrai quinn-proto de Kyber, la vraie file de l'image et le vrai plancher de Cubic (correctif 0101), la vraie réparation et le vrai débit automatique, repris de leurs sources à la compilation. Rien ne dépend de la charge de la machine ; même graine, même réseau.

```bash
cd tools/retard-reseau && cargo run --release -- perte=0.05
```

Il faut les sources de Kyber avec les correctifs posés, dans `third_party/kyber-desktop` (ou `KYMUX=<dossier de kymux>`). Sans argument : la liste des réglages (débit, images clés, pertes isolées ou en rafales, ligne étroite, envoi de fichiers à côté, réseau qui s'arrête, chemin qui s'allonge, file de la ligne sur l'ordinateur même avec `envoi=<Kio>`). Quatre lignes par essai : `avant` (file de 8 Mio), `court` (3 Mio), `file` (la file bornée seule), `après` (la file et le plancher).

## Le banc réel (`reel/`, `banc.sh`)

Le vrai transport de Kyber (kyproto, kynet, quinn) entre deux processus, l'un pour la Station, l'autre pour l'app : image synthétique, son toutes les 10 ms, contrôle toutes les 100 ms, réparation et débit automatique. `banc.sh` met entre eux un réseau imparfait (`netem`, `tbf`), dans des espaces de noms à part, sans toucher aux interfaces de la machine. Linux, en administrateur.

```bash
sudo ./banc.sh <programme d'avant> <programme d'après> [cas…]
```

Les cas `file-ici…` mettent la file de la ligne sur l'ordinateur même, dans la place d'envoi du socket. Linux la plafonne : pour les 8 Mio de Windows, `sysctl net.core.wmem_max=8388608` le temps de l'essai, puis remettre la valeur d'avant.

Le programme d'avant se compile avec `--features avant`, sur un kymux sans le correctif 0101.

## Lire une ligne

Images montrées (part de celles que l'encodeur a faites) ; retard, de l'encodeur à l'app (médian, 95ᵉ centile, le pire) ; arrêts de plus de 100 ms entre deux images ; débit demandé par l'app et reçu ; retard du son, part perdue et coupures de plus de 100 ms ; retard du contrôle ; images sautées et images clés. Les cinq premières secondes ne comptent pas.
