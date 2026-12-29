#!/usr/bin/env python3
"""Les huit sons de KyberNow Link : de vraies matières, finies par le calcul.

    python3 brand/v3/sons/sons.py            écrit les sons (sortie/), les mesures et la page d'écoute
    python3 brand/v3/sons/sons.py --mesures  écrit les sons et affiche les mesures, sans la page
    python3 brand/v3/sons/sons.py --verifie  recalcule et compare aux empreintes, n'écrit rien

Il faut numpy et ffmpeg (il lit les prises). Les graines sont fixes : les mêmes outils rendent les mêmes fichiers.
Les prises (prises/, d'où elles viennent : prises/RECETTE.md) sont coupées au contact, accordées, dosées, puis
posées dans une même petite pièce. Un même accord ouvert (mi, fa dièse, si), quatre familles :
  cristal   du verre épais : clair, il résonne ;
  platre    du plâtre que l'on pose et que l'on frotte : mat et chaud ;
  atelier   le cristal et le plâtre, avec un peu de bois et de laiton ;
  synthese  sans aucune prise, tout est calculé : gardée pour comparer.
"""
import hashlib, json, subprocess, sys, wave, zlib
from functools import lru_cache
from pathlib import Path
import numpy as np

SR = 48000
ICI = Path(__file__).resolve().parent
SORTIE = ICI / 'sortie'
FAMILLES = ['cristal', 'platre', 'atelier', 'synthese']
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
def bezier(a, b, c, d):
    """La courbe du mouvement, x vers y, comme dans mouvement.js."""
    t = np.linspace(0, 1, 4001)
    x = 3 * (1 - t) ** 2 * t * a + 3 * (1 - t) * t * t * c + t ** 3
    y = 3 * (1 - t) ** 2 * t * b + 3 * (1 - t) * t * t * d + t ** 3
    return lambda p: np.interp(p, x, y)


OUVERTURE, FERMETURE = bezier(.5, .04, .36, 1), bezier(.35, 0, .2, 1)


def vitesse(courbe, ms):
    """Vitesse des deux moitiés, de 0 à 1 : elle conduit le frottement."""
    v = np.gradient(courbe(np.clip(T / (ms / 1000), 0, 1)))
    v = np.convolve(v, np.hanning(481) / np.hanning(481).sum(), 'same')
    return v / v.max()


def bosse(t0, monte, tombe, douce=2.0):
    """Enveloppe qui s'installe puis s'éteint : montée en cosinus, chute exponentielle."""
    e = np.zeros(N)
    a = (T >= t0 - monte) & (T < t0)
    e[a] = (.5 - .5 * np.cos(np.pi * (T[a] - t0 + monte) / monte)) ** (douce / 2)
    b = T >= t0
    e[b] = np.exp(-(T[b] - t0) * 6.908 / tombe)
    return e


def bande(rng, fc, octaves):
    """Bruit dans une bande ronde autour de fc, de valeur efficace 1."""
    s = np.fft.rfft(rng.standard_normal(2 * N))
    s *= np.exp(-.5 * (np.log2(np.maximum(FR, 1) / fc) / octaves) ** 2)
    x = np.fft.irfft(s)[:N]
    return x / np.sqrt(np.mean(x ** 2))


def place(x, pan=0.0):
    a = (pan + 1) * np.pi / 4
    return np.stack([x * np.cos(a), x * np.sin(a)], 1) * np.sqrt(2)


def retarde(x, t0):
    k = int(round(t0 * SR))
    return x if k == 0 else np.concatenate([np.zeros(k), x[:-k]])


# ---------- Matières ----------
def verre(f, tient=.45, clair=1.0):
    """Modes d'un bloc de verre : un son de hauteur nette, des partiels rares, l'aigu meurt vite."""
    return [(f, tient, 1), (f * 2.005, tient * .55, .20 * clair), (f * 2.99, tient * .34, .13 * clair),
            (f * 4.71, tient * .17, .07 * clair), (f * 6.63, tient * .10, .035 * clair)]


def platre(f, tient=.055, corps=1.0):
    """Modes d'un pavé de plâtre : très amortis, serrés, sans hauteur qui chante."""
    return [(f, tient, 1), (f * 1.58, tient * .72, .62 * corps), (f * 2.24, tient * .55, .42 * corps),
            (f * 2.92, tient * .42, .25 * corps), (f * 3.71, tient * .33, .14 * corps)]


def touche(rng, t0, modes, force=1.0, dur=.0012, grain=.0, grain_hz=2200, grain_ms=9, pan=0.0):
    """Un contact : une poussée très brève (dur : plus c'est long, plus c'est doux) dans les modes, et son grain."""
    y = np.zeros(N)
    for f, tient, a in modes:
        if f > 15000:
            continue
        # le spectre d'une poussée en cosinus : les modes trop aigus pour elle ne répondent pas
        a = a / (1 + (f * dur * 1.1) ** 2)
        ec = 1 + (rng.random() - .5) * .0016
        y += a * np.exp(-T * 6.908 / tient) * (.72 * np.sin(2 * np.pi * f * T) + .28 * np.sin(2 * np.pi * f * ec * T))
    if grain:
        y += grain * bande(rng, grain_hz, .75) * np.exp(-T * 6.908 / (grain_ms / 1000)) * .5
    m = min(max(dur, .0005), .004)  # le contact se fait en moins de 4 ms, jamais d'un échantillon à l'autre
    y *= np.where(T < m, .5 - .5 * np.cos(np.pi * T / m), 1)
    return place(retarde(y, t0) * force, pan)


def lueur(rng, f, env, force=1.0, souffle=.22, clair=.10, pan=0.0):
    """La lumière qui passe dans le cristal : un verre qu'on frotte, jamais une note d'orgue."""
    y = np.zeros(N)
    for k, a in ((1, 1), (2.003, clair), (3.01, clair * .5)):
        ph = rng.random() * 6.283
        bat = 1 + .10 * np.sin(2 * np.pi * (3.1 + rng.random() * 1.7) * T + ph)
        y += a * np.sin(2 * np.pi * f * k * T + ph * 0) * bat
        y += a * souffle * bande(rng, f * k, .012)
    return place(y * env * force, pan)


def frotte(rng, env, de, a, course, force=1.0, grain=.5, pan0=0.0, pan1=0.0):
    """Deux faces de plâtre qui glissent : bruit doux dont la couleur monte de `de` à `a` Hz avec la course (0 à 1)."""
    c = np.linspace(np.log2(min(de, a)), np.log2(max(de, a)), 6)
    lieu = np.log2(de) + (np.log2(a) - np.log2(de)) * course
    y = np.zeros(N)
    for k in c:
        y += bande(rng, 2 ** k, .42) * np.exp(-.5 * ((lieu - k) / .42) ** 2)
    g = np.abs(bande(rng, 46, .8))  # le grain de la matière : irrégulier, lent
    y *= 1 - grain + grain * np.minimum(g, 2.2)
    p = pan0 + (pan1 - pan0) * course
    an = (p + 1) * np.pi / 4
    return np.stack([y * np.cos(an), y * np.sin(an)], 1) * (env * force * np.sqrt(2) * .5)[:, None]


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
COUPE, TINTE, BORD, LAITON = 976., 1687., 755., 1465.


def organique(rng, famille, son, vo, vf):
    g, m = geste, matiere
    coupe = lambda t0, note, force, tient, doux=.004, **k: g('coupe-2', t0, force, note / COUPE, tient, doux, **k)
    bord = lambda note, env, force, **k: m('bord', env, force, note / BORD, bas=note * .7, **k)

    if famille == 'cristal':
        if son == 'pass':
            return (g('ongle-3', 0, .10, .75) + m('souffle', bosse(.33, .33, .8), .22, 1.1, 1.0, bas=600)
                    + bord(SI5, bosse(.33, .33, .85), .62, pan=.2) + bord(SI4, bosse(.33, .33, .85), .30, pan=-.2)
                    + bord(MI5, bosse(.625, .10, 1.0), .34, pan=-.15) + coupe(.585, MI6, .62, .85, .040, haut=6000, pan=.15) + coupe(.585, MI5, .40, 1.0, .040)), .13
        if son == 'back':
            return (coupe(0, MI6, .62, .75, .003, haut=6500, pan=.15) + coupe(0, SI4, .42, .9, .003, pan=-.15) + bord(SI5, bosse(.02, .02, 1.0), .34, pan=-.1)
                    + coupe(.318, MI5, .34, .85, .020, haut=5000) + bord(MI5, bosse(.36, .07, .9), .30) + m('souffle', bosse(.33, .2, .6), .08, .9, 1.0, bas=500)), .13
        if son == 'knock':
            return (g('doigt-verre-1', 0, 1, .82) + g('doigt-verre-2', .150, .97, .82)
                    + coupe(0, SI5, .10, .16, .001) + coupe(.150, SI5, .10, .16, .001)), .11
        if son == 'key':
            return (g('ongle-1', 0, 1, .74, pan=-.15) + g('ongle-2', .080, .82, .98, pan=.1)
                    + coupe(.160, MI6, .30, 1.4, .003, haut=7000, pan=.1) + coupe(.160, MI5, .22, 1.4, .006, pan=-.1) + bord(MI5, bosse(.19, .03, 1.15), .20)), .13
        if son == 'notch':
            return g('ongle-1', 0, 1, .74, haut=9000), .03
        if son == 'lamp':
            return (g('ongle-2', 0, .55, .66) + bord(SI5, bosse(.155, .085, 1.2), .52, pan=.2) + bord(MI5, bosse(.155, .085, 1.2), .46, pan=-.2)
                    + coupe(.100, MI6, .26, 1.0, .045, haut=6000)), .14
        if son == 'clap':
            return g('clap-verre', 0, 1, .62, haut=5500) + g('doigt-verre-1', .012, .75, .62) + g('clap-verre', .026, .42, .50, haut=4000), .14
        if son == 'snag':  # la main reste posée sur le verre : il ne chante pas
            return (g('doigt-verre-1', 0, .80, .50, haut=3000) + g('paume-1', 0, .55, 1.25) + bord(FA5, bosse(.010, .010, .5) * coupure(.10, .148), .60)
                    + g('doigt-verre-2', .152, .80, .44, haut=2700) + g('paume-2', .152, .60, 1.15) + bord(MI5, bosse(.165, .012, .62) * coupure(.31, .46), .62)), .11

    if famille == 'platre':
        if son == 'pass':
            return (g('doigt-platre-1', 0, .10, 1.2) + m('glisse', bosse(.32, .32, .75), .40, .40, .03, bas=250, haut=1700, pan=-.1)
                    + m('souffle', bosse(.33, .33, .8), .26, .75, 1.0, bas=350, pan=.1)
                    + g('pose-1', .590, .95, 1.55, doux=.004) + g('pose-2', .592, .60, .90, doux=.004)
                    + m('souffle', bosse(.625, .05, .75), .40, .62, 1.0, bas=350) + m('glisse', bosse(.62, .04, .5), .16, .40, .03, bas=250, haut=1700)), .13
        if son == 'back':
            return (g('pose-2', 0, .95, 1.0, doux=.0025) + g('pose-1', 0, .45, 1.75, doux=.0025)
                    + m('glisse', bosse(.02, .02, .85), .52, .40, .03, bas=250, haut=1700, pan=.1) + m('souffle', bosse(.03, .03, .9), .40, .7, 1.0, bas=350)
                    + g('pose-1', .310, .62, 1.30, doux=.003) + m('glisse', bosse(.35, .05, .75), .34, .36, .03, bas=220, haut=1500)), .12
        if son == 'knock':
            return g('toc-platre-1', 0, 1, 1.0) + g('toc-platre-2', .150, .97, 1.0), .12
        if son == 'key':
            return (g('doigt-platre-1', 0, .75, 1.35, bas=300, haut=3000, pan=-.15) + g('clap-platre', 0, .45, .45, haut=2800, pan=-.15)
                    + g('doigt-platre-2', .080, .65, 1.55, bas=350, haut=3400, pan=.1) + g('clap-platre', .080, .42, .55, haut=3200, pan=.1)
                    + g('pose-2', .160, .40, 1.2, doux=.003) + m('souffle', bosse(.185, .025, 1.0), .26, .47, 1.0, bas=300)
                    + bord(MI5, bosse(.185, .025, .95), .14)), .13
        if son == 'notch':
            return g('doigt-platre-1', 0, 1, 1.30, haut=2800, bas=300) + g('toc-platre-2', 0, .35, 1.6, .06, haut=3000), .03
        if son == 'lamp':
            return (g('interrupteur-2', 0, .55, .55, haut=4500) + m('souffle', bosse(.150, .08, 1.1), .46, .47, 1.0, bas=300)
                    + bord(MI5, bosse(.155, .085, 1.0), .24, pan=-.1) + bord(SI4, bosse(.155, .085, 1.0), .24, pan=.1)), .13
        if son == 'clap':
            return g('clap-platre', 0, 1, .42, haut=5000) + g('toc-platre-1', 0, .85, 1.35) + g('toc-platre-2', .024, .22, 1.1), .15
        if son == 'snag':
            return (g('paume-1', 0, .80, 1.35, bas=250) + g('pose-2', 0, .60, .72, haut=2500) + m('souffle', bosse(.010, .010, .5) * coupure(.10, .148), .50, .36, 1.0, bas=250)
                    + g('paume-2', .152, .85, 1.2, bas=230) + g('pose-2', .152, .65, .64, haut=2300) + m('souffle', bosse(.165, .012, .62) * coupure(.31, .46), .55, .32, 1.0, bas=220)), .11

    if famille == 'atelier':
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
    raise ValueError((famille, son))


def coupure(a, b):
    """La main se pose : le son s'arrête entre a et b."""
    return np.clip((b - T) / (b - a), 0, 1) ** 1.5


# ---------- Les huit sons, famille par famille ----------
def compose(famille, son):
    rng = np.random.default_rng(zlib.crc32(f'kybernow-0.90/{famille}/{son}'.encode()))
    t = lambda t0, modes, *a, **k: touche(rng, t0, modes, *a, **k)
    l = lambda f, env, *a, **k: lueur(rng, f, env, *a, **k)
    fr = lambda *a, **k: frotte(rng, *a, **k)
    vo, vf = vitesse(OUVERTURE, 690), vitesse(FERMETURE, 640)
    co, cf = OUVERTURE(np.clip(T / .69, 0, 1)), FERMETURE(np.clip(T / .64, 0, 1))
    fin = lambda a, b: np.clip((b - T) / (b - a), 0, 1) ** 1.5

    if famille != 'synthese':
        return organique(rng, famille, son, vo, vf)

    if son == 'pass':  # le plâtre s'écarte, le cristal s'éclaire, l'image se pose
        return (t(0, platre(FA5, .035), .24, .0011, grain=.2, grain_hz=1400, pan=-.3)
                + fr(bosse(.31, .31, .46) * .5 + vo * .2, 520, 1900, co, .40, .45, -.45, .1)
                + l(SI4, bosse(.33, .32, .85), .26, clair=.2, pan=-.1) + l(SI5, bosse(.34, .30, .80), .24, clair=.2, pan=.35)
                + t(.596, platre(MI5, .14, .7), .22, .0026, pan=-.3)
                + l(MI5, bosse(.625, .085, .95), .54, clair=.2, pan=.05) + l(MI6, bosse(.63, .08, .75), .32, clair=.2, pan=.35) + l(FA6, bosse(.63, .08, .5), .08, pan=.35)), .14
    if son == 'back':
        return (t(0, platre(MI5, .12, .7), .22, .0026, pan=-.3) + l(MI5, bosse(.012, .012, .80), .38, clair=.2, pan=.05) + l(MI6, bosse(.012, .012, .62), .18, clair=.2, pan=.35)
                + fr(bosse(.12, .10, .5), 1300, 560, cf, .20, .45, .1, -.4)
                + t(.300, platre(SI4 * .75, .20, 1.1), .28, .0030, grain=.2, grain_hz=900, grain_ms=50, pan=-.25) + l(SI4, bosse(.335, .07, .85), .36, clair=.34, pan=.1)), .13
    if son == 'knock':
        return sum(t(a, platre(FA5, .11, 1), f, .0010, grain=.5, grain_hz=1800, grain_ms=14, pan=-.15) + t(a, verre(SI5, .14, .9), .36 * f, .0011, pan=.25)
                   for a, f in ((0, 1), (.150, .98))), .11
    if son == 'key':
        return (t(0, platre(FA5, .045, 1), .92, .0008, grain=.55, grain_hz=2400, grain_ms=9, pan=-.3)
                + t(.080, platre(SI5, .045, .9), .84, .0008, grain=.5, grain_hz=2700, grain_ms=9, pan=-.1)
                + t(.160, verre(MI6, .80, .8), .11, .0016, pan=.3) + l(MI5, bosse(.18, .025, 1.15), .14, clair=.2, pan=.05) + l(SI5, bosse(.185, .025, 1.05), .08, clair=.2, pan=.35)), .13
    if son == 'notch':
        return t(0, platre(SI5 * .75, .030, .8), 1, .0010, grain=.3, grain_hz=2000, grain_ms=6, pan=-.1) + t(0, verre(SI5, .040, .7), .36, .0011, pan=.2), .03
    if son == 'lamp':
        return (t(0, platre(SI5, .032, .9), .85, .0009, grain=.5, grain_hz=2200, grain_ms=8, pan=-.3)
                + l(MI5, bosse(.155, .085, 1.1), .38, clair=.2, pan=.05) + l(SI5, bosse(.165, .09, 1.0), .24, clair=.22, pan=.35) + l(SI4, bosse(.15, .08, .8), .10, clair=.3, pan=-.1)), .14
    if son == 'clap':
        return (t(0, platre(SI4, .17, 1.2), .66, .0010, grain=1.1, grain_hz=1600, grain_ms=90, pan=-.2)
                + t(.010, platre(FA5, .15, 1), .56, .0011, grain=.8, grain_hz=1200, grain_ms=115, pan=.1) + t(.002, verre(MI6, .20, .7), .24, .0012, pan=.3)), .12
    if son == 'snag':
        return (t(0, platre(FA4, .27, 1.3) + platre(FA5, .16, .5), .55, .0026, grain=.25, grain_hz=800, grain_ms=70, pan=-.15) + l(FA5, bosse(.010, .010, .5) * fin(.10, .148), .26, clair=.2, pan=.2)
                + t(.152, platre(MI4, .32, 1.3) + platre(MI5, .18, .5), .55, .0026, grain=.25, grain_hz=740, grain_ms=80, pan=-.15) + l(MI5, bosse(.165, .012, .62) * fin(.31, .46), .30, clair=.2, pan=.2)), .10
    raise ValueError((famille, son))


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


def rend(famille, son):
    x, part = compose(famille, son)
    x = piece(np.random.default_rng(zlib.crc32(f'piece/{'synthese' if famille == 'synthese' else 'organique'}'.encode())), x, part)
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


def mesure(famille, son, pcm):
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
    return {'famille': famille, 'son': son, 'fichier_ms': round(len(x) / 48), 'entendu_ms': round(utile[-1] / 48),
            'contact_ms': round(float(np.argmax(fort > fort.max() * .02)) / 48, 2),
            'lufs': round(i, 1), 'crete_dbtp': round(crete(x), 1), 'telephone_db': round(tel - i, 1), 'mono_db': round(mono - i, 1),
            'centre_hz': round(float((p * f).sum() / p.sum())), 'sous_300': round(part(0, 300), 3), 'de_2500_a_5000': round(part(2500, 5000), 3),
            'plus_de_5000': round(part(5000, 24000), 4), 'saut_max': round(float(np.abs(np.diff(x, axis=0)).max() / np.abs(x).max()), 3),
            'fin_db': round(20 * np.log10(np.abs(x[-48:]).max() / np.abs(x).max() + 1e-9)),
            'forme': b, 'accord_forme': round(float(np.corrcoef(b, d)[0, 1]), 3)}


def main():
    verifie = '--verifie' in sys.argv
    sons, mesures, empreintes = {}, [], {}
    for fa in FAMILLES:
        for so in SONS:
            pcm = rend(fa, so)
            sons[fa, so] = pcm
            empreintes[f'{fa}/{so}.wav'] = hashlib.sha256(pcm.tobytes()).hexdigest()[:16]
            mesures.append(mesure(fa, so, pcm))
    if verifie:
        att = json.loads((ICI / 'empreintes.json').read_text())
        faux = [k for k in empreintes if att['sons'].get(k) != empreintes[k]]
        print('identiques' if not faux else 'différents : ' + ', '.join(faux) + f" (numpy {np.__version__}, attendu {att['numpy']})")
        sys.exit(bool(faux))
    for (fa, so), pcm in sons.items():
        (SORTIE / fa).mkdir(parents=True, exist_ok=True)
        with wave.open(str(SORTIE / fa / f'{so}.wav'), 'wb') as w:
            w.setnchannels(2); w.setsampwidth(2); w.setframerate(SR); w.writeframes(pcm.tobytes())
    ligne = lambda d: json.dumps(d, ensure_ascii=False)
    (ICI / 'empreintes.json').write_text(json.dumps({'numpy': np.__version__, 'sons': empreintes}, indent=1) + '\n')
    (ICI / 'mesures.json').write_text('[\n' + ',\n'.join(map(ligne, mesures)) + '\n]\n')
    for m in mesures:
        print(f"{m['famille']:8}{m['son']:6}{m['fichier_ms']:5}/{m['entendu_ms']:<5}ms {m['lufs']:6} LUFS {m['crete_dbtp']:6} dBTP  tel {m['telephone_db']:5}  mono {m['mono_db']:5}  "
              f"c {m['centre_hz']:5} Hz <300 {m['sous_300']:.2f} 2k5-5k {m['de_2500_a_5000']:.2f} >5k {m['plus_de_5000']:.3f} saut {m['saut_max']:.2f} fin {m['fin_db']} r={m['accord_forme']:.2f} {m['forme']}")
    if '--mesures' not in sys.argv:
        import page
        page.ecrit(sons, mesures)


if __name__ == '__main__':
    main()
