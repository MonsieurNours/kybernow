"""affichage.py appareil mode mhz secs [--gigue ms] [--accroc tous_les_ms durée_ms] [--max-sautees n] [--max-ecarts n] [--max-retard ms] [--max-paquet n]

Rend une mire et lit dans SurfaceFlinger quand chaque image a vraiment été montrée. Une ligne : retard entre l'image prête
et l'image montrée (médiane, 95e centile, fin de l'essai), images jamais montrées et la plus longue suite d'entre elles, écarts de plus de 25 ms entre deux images
montrées. Sort en erreur au-delà d'un seuil.
"""
import argparse, os, subprocess, sys, time
p = argparse.ArgumentParser()
p.add_argument('serie'); p.add_argument('mode'); p.add_argument('mhz', type=int); p.add_argument('secs', type=int)
p.add_argument('--gigue', type=int, default=0); p.add_argument('--sauts', type=int, default=6); p.add_argument('--fil', action='store_true'); p.add_argument('--accroc', type=int, nargs=2, default=(0, 0))
p.add_argument('--max-sautees', type=int); p.add_argument('--max-ecarts', type=int); p.add_argument('--max-retard', type=float); p.add_argument('--max-paquet', type=int)
o = p.parse_args()
adb = os.environ.get('ADB') or os.path.expanduser('~/Library/Android/sdk/platform-tools/adb')
def sh(c): return subprocess.run([adb, '-s', o.serie, 'shell', c], capture_output=True, text=True).stdout
F = '/sdcard/Android/data/kn.banc/files/images.txt'
sh('am force-stop kn.banc'); time.sleep(1); sh('rm -f ' + F)
run = str(time.time_ns())  # `logcat -c` échoue parfois : chaque essai reconnaît sa propre fin

sh(f'am start -W -n kn.banc/.Affichage --es mode {o.mode} --es essai {run} --ei mhz {o.mhz} --ei secs {o.secs} --ei gigue {o.gigue} --ei sauts {o.sauts} --ei stallEvery {o.accroc[0]} --ei stallMs {o.accroc[1]}')
shown, layer, end = {}, None, time.time() + o.secs + 15
while time.time() < end:
    if not shown:
        names = [l.strip() for l in sh('dumpsys SurfaceFlinger --list').splitlines() if 'SurfaceView' in l and 'kn.banc' in l]
        names = [l for l in names if not any(w in l for w in ('Background', 'Bounds', 'ontainer'))]
        layer = ([l for l in names if 'BLAST' in l] or names or [None])[-1]
        if layer and layer.startswith('RequestedLayerState{'): layer = layer[20:].split(' parentId')[0].rstrip('}')
    if layer:
        for l in sh(f"dumpsys SurfaceFlinger --latency '{layer}'").splitlines()[1:]:
            q = l.split()
            if len(q) == 3 and 0 < int(q[1]) < 1 << 62: shown[int(q[0])] = int(q[1])
    if 'FIN ' + run in sh('logcat -d -s BANC:*'): break
    time.sleep(.4)
rows = [list(map(int, l.split())) for l in sh('cat ' + F).splitlines()]
if o.fil:  # le retard image par image, toutes les 30 images
    print('  ' + ' '.join(f'{(shown[r[4] or r[1]] - r[3]) / 1e6:.0f}' if (r[4] or r[1]) in shown else '-' for r in rows[::30]))
# Les deux premières secondes installent le décodeur ; la dernière image n'a pas de suivante.
rows = [r for r in rows if r[0] >= 2 * o.mhz / 1000][:-3]
late, at, row, pack, packs = [], [], 0, 0, 0
for k, pts, sent, ready, stamp in rows:
    t = shown.get(stamp or pts) if stamp != -1 else None
    if t: late.append((t - ready) / 1e6); at.append(t)
    row = 0 if t else row + 1; pack = max(pack, row); packs += row == 3
if not rows or len(late) < len(rows) / 4: sys.exit(f'{o.mode} : mesure ratée ({len(late)} images lues sur {len(rows)})')
at.sort(); order = sorted(late); tail = sorted(late[-len(late) // 5:])
missed, gaps = len(rows) - len(late), sum(b - a > 25e6 for a, b in zip(at, at[1:]))
print(f'{o.mode:5} flux {o.mhz / 1000:.2f} Hz, gigue {o.gigue} ms, accroc {o.accroc[1]} ms | retard {order[len(order) // 2]:.1f} ms (95 % : {order[len(order) * 95 // 100]:.1f}, fin : {tail[len(tail) // 2]:.1f}) | jamais montrées {missed} sur {len(rows)}, {pack} de suite au plus, {packs} fois trois ou plus | écarts > 25 ms : {gaps}')
bad = [n for n, v, m in (('images jamais montrées', missed, o.max_sautees), ('écarts', gaps, o.max_ecarts), ('retard en fin d\'essai', tail[len(tail) // 2], o.max_retard), ('images sautées de suite', pack, o.max_paquet)) if m is not None and v > m]
if bad: sys.exit('  au-delà du seuil : ' + ', '.join(bad))
