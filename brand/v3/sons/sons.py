#!/usr/bin/env python3
"""Les huit sons de KyberNow Link, famille « Atelier », choisie par l'auteur le 29/12/2026.

    python3 brand/v3/sons/sons.py            écrit brand/v3/produits/sons et les mesures
    python3 brand/v3/sons/sons.py --verifie  recalcule et compare aux empreintes, n'écrit rien

Il faut numpy et ffmpeg. Les graines sont fixes : les mêmes outils rendent les mêmes fichiers.
De vraies matières (prises/, d'où elles viennent : prises/RECETTE.md) : le contact est en plâtre ou en bois, un peu
à gauche ; la lumière est en cristal, un peu à droite, avec une pointe de laiton. Coupées au contact, accordées sur
un même accord ouvert (mi, fa dièse, si), dosées, puis posées dans une même petite pièce.
"""
import hashlib, json, subprocess, sys, wave, zlib
from functools import lru_cache
from pathlib import Path
import numpy as np

SR = 48000
ICI = Path(__file__).resolve().parent
SORTIE = ICI.parent / 'produits/sons'
SONS = ['pass', 'back', 'knock', 'key', 'notch', 'lamp', 'clap', 'snag']

# Forme dessinée dans la maquette (identite.js) : 17 barres, et la durée d'une barre en ms.
ONDES = {
    'pass': [2, 3, 4, 6, 8, 10, 9, 7, 5, 8, 12, 9, 6, 4, 3, 2, 1],
    'back': [10, 9, 7, 6, 5, 8, 7, 5, 4, 3, 2, 2, 1, 1, 1, 1, 1],
    'knock': [12, 5, 2, 1, 1, 12, 5, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1],
    'key': [9, 2, 8, 2, 5, 5, 4, 4, 3, 3, 2, 2, 1, 1, 1, 1, 1],
    'notch': [8, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
    'lamp': [5, 1, 4, 7, 7, 6, 6, 5, 5, 4, 4, 3, 3, 2, 2, 1, 1],
    'clap': [12, 10, 6, 3, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
    'snag': [9, 8, 7, 2, 9, 9, 8, 7, 5, 2, 1, 1, 1, 1, 1, 1, 1],
}
BARRE = {'pass': 60, 'back': 56, 'knock': 30, 'key': 40, 'notch': 20, 'lamp': 40, 'clap': 24, 'snag': 38}
# Durée du fichier, en ms : la fin s'éteint toujours avant.
DUREE = {'pass': 1040, 'back': 920, 'knock': 380, 'key': 660, 'notch': 58, 'lamp': 680, 'clap': 300, 'snag': 520}

# Niveau visé : intensité pondérée K sur 200 ms. Cran revient à chaque pas : un peu plus bas, exprès.
CIBLE = -24.0
ECART = {'notch': -4.0}
PLAFOND = -6.0  # crête vraie, dBTP

MI4, FA4, SI4, MI5, FA5, SI5, MI6, FA6, SI6 = (329.63, 369.99, 493.88, 659.26, 739.99, 987.77, 1318.51, 1479.98, 1975.53)

N = int(SR * 1.7)
T = np.arange(N) / SR
FR = np.fft.rfftfreq(2 * N, 1 / SR)


# ---------- Outils ----------
def bosse(t0, monte, tombe, douce=2.0):
    """Enveloppe qui s'installe puis s'éteint : montée en cosinus, chute exponentielle."""
    e = np.zeros(N)
    a = (T >= t0 - monte) & (T < t0)
    e[a] = (.5 - .5 * np.cos(np.pi * (T[a] - t0 + monte) / monte)) ** (douce / 2)
    b = T >= t0
    e[b] = np.exp(-(T[b] - t0) * 6.908 / tombe)
    return e


def piece(rng, x, part=.12, tient=.20, clair=4200):
    """Une petite pièce meublée : quelques murs proches, une traîne courte et feutrée."""
    y = np.zeros((2 * N, 2))
    for c in (0, 1):
        ri = np.zeros(N)
        for d in np.sort(rng.uniform(.0031, .024, 9)):
            ri[int(d * SR)] += rng.choice([-1, 1]) * np.exp(-d * 40)
        q = rng.standard_normal(N) * np.exp(-T * 6.908 / tient) * .055
        q[:int(.006 * SR)] = 0
        s = np.fft.rfft(ri + q, 2 * N) / np.sqrt(1 + (FR / clair) ** 4) * (FR / 220) ** 2 / (1 + (FR / 220) ** 2)
        y[:, c] = np.fft.irfft(np.fft.rfft(x.mean(1) * .5 + x[:, c] * .5, 2 * N) * s)
    return x + part * y[:N]


# ---------- Les prises ----------
@lru_cache(None)
def prise(nom):
    r = subprocess.run(['ffmpeg', '-v', 'error', '-i', str(ICI / 'prises' / f'{nom}.flac'), '-f', 's16le', '-'], capture_output=True, check=True).stdout
    x = np.frombuffer(r, '<i2').reshape(-1, 2) / 32767
    return .7 * x.mean(1, keepdims=True) + .3 * x  # largeur contenue : rien ne se perd sur un seul haut-parleur


def vitesse_lue(x, r):
    """Relit la prise r fois plus vite : plus haut et plus court, comme une bande. Suréchantillonnée huit fois."""
    n = len(x)
    s = np.fft.rfft(x, 2 * n, axis=0)
    if r > 1:
        s[int(len(s) / r):] = 0
    f = np.fft.irfft(np.concatenate([s, np.zeros((8 * n + 1 - len(s), 2))]), 16 * n, axis=0)[:8 * n] * 8
    t = np.arange(int(n / r)) * r * 8
    return np.stack([np.interp(t, np.arange(8 * n), f[:, c]) for c in (0, 1)], 1)


def enveloppe8(x):
    return np.sqrt(np.convolve((x ** 2).mean(1), np.ones(384) / 384)[:len(x)])


def geste(nom, t0=0.0, force=1.0, hauteur=1.0, tient=None, doux=.0004, bas=90, haut=16000, pan=0.0):
    """Un contact enregistré, calé au moment exact du choc. force = son plus fort passage de 8 ms ; tient = il s'éteint en tant de secondes."""
    x = vitesse_lue(prise(nom), hauteur)
    e = np.sqrt(np.convolve((x ** 2).mean(1), np.ones(24) / 24, 'same'))
    c = int(e[:int(.06 * SR)].argmax())
    c -= int(np.argmax(e[c::-1] < e[c] * .06))  # on remonte jusqu'au tout début du choc
    x = x[max(0, c):]
    y = np.zeros((N, 2))
    y[:min(N, len(x))] = x[:N]
    s = np.fft.rfft(y, 2 * N, axis=0)
    s *= ((FR / bas) ** 2 / np.sqrt(1 + (FR / bas) ** 4) / np.sqrt(1 + (FR / haut) ** 6))[:, None]
    y = np.fft.irfft(s, axis=0)[:N]
    y *= np.where(T < doux, .5 - .5 * np.cos(np.pi * T / doux), 1)[:, None]
    if tient:
        y *= np.exp(-T * 6.908 / tient)[:, None]
    y *= force / enveloppe8(y).max()
    a = (pan + 1) * np.pi / 4
    y = y * [np.cos(a) * np.sqrt(2), np.sin(a) * np.sqrt(2)]
    k = int(round(t0 * SR))
    return y if k == 0 else np.concatenate([np.zeros((k, 2)), y[:-k]])


def matiere(nom, env, force=1.0, hauteur=1.0, debut=.03, bas=90, haut=16000, pan=0.0, lisse=True):
    """Une matière qui dure (verre frotté, plâtre qui glisse, souffle), tenue par notre enveloppe : la sienne est effacée."""
    x = vitesse_lue(prise(nom), hauteur)[int(debut * SR / hauteur):]
    f = int(.05 * SR)
    r = np.linspace(0, 1, f)[:, None]
    while len(x) < N + f:  # trop courte : elle se prolonge par un raccord fondu
        x = np.concatenate([x[:-f], x[-f:] * np.sqrt(1 - r) + x[:f] * np.sqrt(r), x[f:]])
    x = x[:N]
    s = np.fft.rfft(x, 2 * N, axis=0)
    s *= ((FR / bas) ** 3 / np.sqrt(1 + (FR / bas) ** 6) / np.sqrt(1 + (FR / haut) ** 6))[:, None]
    x = np.fft.irfft(s, axis=0)[:N]
    if lisse:
        w = int(.06 * SR)
        x = x / (np.sqrt(np.convolve((x ** 2).mean(1), np.ones(w) / w, 'same')) + 1e-4)[:, None]
    x *= (env * force)[:, None]
    a = (pan + 1) * np.pi / 4
    return x * [np.cos(a) * np.sqrt(2), np.sin(a) * np.sqrt(2)]


# Hauteur d'origine des prises qui chantent, mesurée. COUPE sonne aussi sa quinte : sur mi, elle donne mi et si.
COUPE, BORD, LAITON = 976., 755., 1465.


def compose(son):
    g, m = geste, matiere
    coupe = lambda t0, note, force, tient, doux=.004, **k: g('coupe-2', t0, force, note / COUPE, tient, doux, **k)
    bord = lambda note, env, force, **k: m('bord', env, force, note / BORD, bas=note * .7, **k)

    if son == 'pass':
        return (g('cran-bois', 0, .10, .55, pan=-.2) + m('glisse', bosse(.31, .31, .55), .22, .42, .03, bas=250, haut=1900, pan=-.35)
                + m('souffle', bosse(.33, .33, .8), .24, .95, 1.0, bas=450) + bord(SI5, bosse(.34, .30, .8), .26, pan=.3) + bord(SI4, bosse(.34, .32, .85), .28, pan=.1)
                + g('pose-2', .590, .42, 1.0, doux=.004, pan=-.25) + coupe(.585, MI5, .62, .95, .035, pan=.1) + coupe(.585, MI6, .26, .7, .035, haut=6000, pan=.3)
                + g('laiton', .590, .10, FA6 / LAITON, .5, .010, pan=.3) + bord(MI5, bosse(.625, .09, .95), .26)), .13
    if son == 'back':
        return (g('toc-bois-2', 0, .40, 1.0, doux=.002, pan=-.25) + coupe(0, MI5, .66, .9, .003, pan=.1) + coupe(0, MI6, .24, .6, .003, haut=6000, pan=.3) + bord(MI5, bosse(.02, .02, 1.0), .40)
                + m('glisse', bosse(.12, .10, .45), .16, .48, .03, bas=250, haut=2800, pan=-.3)
                + g('pose-1', .308, .46, 1.35, doux=.003, pan=-.25) + coupe(.318, SI4, .30, .85, .020, pan=.05) + bord(SI4, bosse(.36, .07, .9), .34)), .13
    if son == 'knock':
        return (g('toc-bois-1', 0, 1, 1.0, pan=-.1) + g('toc-bois-2', .150, .97, 1.0, pan=-.1)), .12
    if son == 'key':
        return (g('cle-1', 0, .55, .30, .08, haut=3000, pan=-.2) + g('cran-bois', 0, .80, .62, pan=-.2)
                + g('cle-2', .080, .24, .32, .05, haut=3200) + g('cran-bois', .080, .66, .80)
                + coupe(.160, MI5, .34, 1.4, .004, pan=.1) + bord(MI5, bosse(.19, .03, 1.15), .20) + g('laiton', .160, .16, MI6 / LAITON, .7, .003, pan=.25)), .13
    if son == 'notch':
        return g('cran-bois', 0, 1, .70, haut=8000), .03
    if son == 'lamp':
        return (g('interrupteur-1', 0, .60, .60, haut=5500, pan=-.25) + bord(MI5, bosse(.155, .085, 1.15), .56, pan=.05) + bord(SI5, bosse(.165, .09, 1.05), .24, pan=.3)
                + m('souffle', bosse(.15, .08, .9), .20, .55, 1.0, bas=350, pan=-.1)), .14
    if son == 'clap':
        return g('clap-bois', 0, 1, .62, haut=5500) + g('toc-bois-1', .003, .70, 1.25) + g('clap-bois', .024, .40, .50, haut=3800), .15
    if son == 'snag':
        return (g('paume-1', 0, .70, 1.12, pan=-.1) + g('toc-bois-1', 0, .60, .58, haut=2500, pan=-.1) + bord(FA5, bosse(.010, .010, .5) * coupure(.10, .148), .42, pan=.2)
                + g('paume-2', .152, .74, 1.0, pan=-.1) + g('toc-bois-2', .152, .64, .52, haut=2300, pan=-.1) + bord(MI5, bosse(.165, .012, .62) * coupure(.31, .46), .48, pan=.2)), .11
    raise ValueError(son)


def coupure(a, b):
    """La main se pose : le son s'arrête entre a et b."""
    return np.clip((b - T) / (b - a), 0, 1) ** 1.5


# ---------- Mesures ----------
def ponderation_k(f):
    """Filtre K de la norme UIT-R BS.1770, à 48 kHz."""
    z = np.exp(-2j * np.pi * f / SR)
    h = 1
    for b, a in (((1.53512485958697, -2.69169618940638, 1.19839281085285), (1, -1.69065929318241, .73248077421585)),
                 ((1, -2, 1), (1, -1.99004745483398, .99007225036621))):
        h = h * (b[0] + b[1] * z + b[2] * z * z) / (a[0] + a[1] * z + a[2] * z * z)
    return h


def telephone(f):
    """Un petit haut-parleur de téléphone : rien ou presque sous 450 Hz, une bosse vers 2 à 4 kHz."""
    r = np.maximum(f, 1) / 450
    return r ** 4 / (1 + r ** 4) / (1 + (f / 13000) ** 6) * (1 + .4 * np.exp(-.5 * (np.log2(np.maximum(f, 1) / 3000) / .6) ** 2))


def filtre(x, h):
    n = 2 * max(len(x), N)
    f = np.fft.rfftfreq(n, 1 / SR)
    return np.fft.irfft(np.fft.rfft(x, n, axis=0) * h(f)[:, None], n, axis=0)[:len(x) + SR // 5]


def intensite(x, h=None):
    """Le plus fort des passages de 200 ms, pondéré K, en LUFS."""
    p = (filtre(x, (lambda f: ponderation_k(f)) if h is None else (lambda f: ponderation_k(f) * h(f))) ** 2).sum(1)
    c = np.concatenate([np.zeros(SR // 5), np.cumsum(p)])
    return -.691 + 10 * np.log10((c[SR // 5:] - c[:-SR // 5]).max() / (SR // 5) + 1e-20)


def crete(x):
    """Crête vraie : suréchantillonnée quatre fois."""
    n = len(x) + 512
    s = np.fft.rfft(x, n, axis=0)
    y = np.fft.irfft(np.concatenate([s, np.zeros((n * 2 + 1 - len(s), 2))]), n * 4, axis=0) * 4
    return 20 * np.log10(np.abs(y).max() + 1e-12)


def barres(x, son):
    """La forme d'onde du fichier, dessinée comme dans la maquette : 17 barres, de 1 à 12."""
    k = BARRE[son] * SR // 1000
    m = np.sqrt(np.convolve((x ** 2).mean(1), np.ones(384) / 384)[:len(x)])  # enveloppe sur 8 ms, vers l'arrière
    m = np.concatenate([m, np.zeros(17 * k)])
    e = np.array([m[i * k + (192 if i else 0):(i + 1) * k].max() for i in range(17)])
    # hauteur = sonie (loi de Stevens, puissance 0,6 de l'amplitude) : la barre dit ce qu'on entend
    return [max(1, int(round(max(ONDES[son]) * v ** .6))) for v in e / e.max()]


# ---------- Rendu ----------
def retient(x, haut=10 ** ((PLAFOND - .3) / 20)):
    """Limiteur : le volume baisse et remonte en 1,5 ms autour d'une pointe, sans écrêter."""
    k = 73
    g = np.minimum(1, haut / np.maximum(np.abs(x).max(1), 1e-9))
    g = np.lib.stride_tricks.sliding_window_view(np.pad(g, k - 1, constant_values=1), 2 * k - 1).min(1)
    w = np.hanning(k + 2)[1:-1]
    return x * np.convolve(np.pad(g, k // 2, mode='edge'), w / w.sum(), 'valid')[:, None]


def rend(son):
    x, part = compose(son)
    x = piece(np.random.default_rng(zlib.crc32(b'piece/organique')), x, part)
    s = np.fft.rfft(x, 2 * N, axis=0)  # rien sous 90 Hz ; l'extrême aigu adouci
    s *= ((FR / 90) ** 3 / np.sqrt(1 + (FR / 90) ** 6) / np.sqrt(1 + (FR / 9500) ** 4))[:, None]
    x = np.fft.irfft(s, axis=0)[:N]
    n = DUREE[son] * SR // 1000
    x = x[:n]
    q = int(n * .30)
    x[-q:] *= (np.cos(np.linspace(0, np.pi / 2, q)) ** 2)[:, None]
    m = 24
    x[:m] *= (np.linspace(0, 1, m) ** 1)[:, None]
    x[0] = x[-1] = 0
    cible = CIBLE + ECART.get(son, 0)
    for _ in range(4):  # un choc très bref dépasse avant d'être assez fort : on retient sa pointe, pas tout le son
        x = retient(x * 10 ** ((cible - intensite(x)) / 20))
    trop = crete(x) - PLAFOND
    if trop > 0:
        x *= 10 ** (-trop / 20)
    return np.round(x * 32767).astype('<i2')


def mesure(son, pcm):
    x = pcm / 32767
    p = np.abs(np.fft.rfft(x, 1 << 17, axis=0)) ** 2
    p = p.sum(1)
    f = np.fft.rfftfreq(1 << 17, 1 / SR)
    part = lambda a, b: float(p[(f >= a) & (f < b)].sum() / p.sum())
    e = np.sqrt((x ** 2).sum(1))
    e = np.convolve(e, np.ones(240) / 240, 'same')
    utile = np.nonzero(e > e.max() * .01)[0]
    b, d = barres(x, son), ONDES[son]
    i, tel = intensite(x), intensite(x, telephone)
    mono = intensite(np.repeat(x.mean(1, keepdims=True), 2, 1))
    fort = np.abs(x).max(1)
    return {'son': son, 'fichier_ms': round(len(x) / 48), 'entendu_ms': round(utile[-1] / 48),
            'contact_ms': round(float(np.argmax(fort > fort.max() * .02)) / 48, 2),
            'lufs': round(i, 1), 'crete_dbtp': round(crete(x), 1), 'telephone_db': round(tel - i, 1), 'mono_db': round(mono - i, 1),
            'centre_hz': round(float((p * f).sum() / p.sum())), 'sous_300': round(part(0, 300), 3), 'de_2500_a_5000': round(part(2500, 5000), 3),
            'plus_de_5000': round(part(5000, 24000), 4), 'saut_max': round(float(np.abs(np.diff(x, axis=0)).max() / np.abs(x).max()), 3),
            'fin_db': round(20 * np.log10(np.abs(x[-48:]).max() / np.abs(x).max() + 1e-9)),
            'forme': b, 'accord_forme': round(float(np.corrcoef(b, d)[0, 1]), 3)}


def flac(wav):
    f = wav.with_suffix('.flac')
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-i', str(wav), '-map_metadata', '-1', '-fflags', '+bitexact', '-flags:a', '+bitexact',
                    '-c:a', 'flac', '-compression_level', '12', str(f)], check=True)


def main():
    sons = {s: rend(s) for s in SONS}
    calcul = {s: hashlib.sha256(x.tobytes()).hexdigest()[:16] for s, x in sons.items()}
    if '--verifie' in sys.argv:
        att = json.loads((SORTIE / 'empreintes.json').read_text())
        faux = [s for s in SONS if att['calcul'].get(s) != calcul[s]]
        print('identiques' if not faux else 'différents : ' + ', '.join(faux) + f" (numpy {np.__version__}, attendu {att['numpy']})")
        sys.exit(bool(faux))
    SORTIE.mkdir(parents=True, exist_ok=True)
    for s, x in sons.items():
        with wave.open(str(SORTIE / f'{s}.wav'), 'wb') as w:
            w.setnchannels(2); w.setsampwidth(2); w.setframerate(SR); w.writeframes(x.tobytes())
        flac(SORTIE / f'{s}.wav')
    sha = lambda f: hashlib.sha256(f.read_bytes()).hexdigest()[:16]
    (SORTIE / 'empreintes.json').write_text(json.dumps({
        'numpy': np.__version__, 'calcul': calcul,
        'entrees': {str(f.relative_to(ICI)): sha(f) for f in [ICI / 'sons.py', *sorted((ICI / 'prises').glob('*.flac'))]},
        'sons': {f.name: sha(f) for f in sorted(SORTIE.iterdir()) if f.suffix in ('.wav', '.flac')}}, indent=1) + '\n')
    mesures = [mesure(s, x) for s, x in sons.items()]
    (ICI / 'mesures.json').write_text('[\n' + ',\n'.join(json.dumps(m, ensure_ascii=False) for m in mesures) + '\n]\n')
    for m in mesures:
        print(f"{m['son']:6}{m['fichier_ms']:5} ms  {m['lufs']:6} LUFS  {m['crete_dbtp']:6} dBTP  téléphone {m['telephone_db']:5} dB  {m['forme']}")


if __name__ == '__main__':
    main()
