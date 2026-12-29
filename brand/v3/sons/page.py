"""La page d'écoute : un seul fichier HTML, sans aucun appel extérieur. Appelée par sons.py.

Elle embarque les sons (FLAC, sans perte ni silence ajouté au début : ffmpeg les écrit), la police, et le vrai
moteur du bloc des pages et de l'app Windows (brand/v3/produits/web/plongee.js).
"""
import base64, json, re, subprocess
from pathlib import Path

ICI = Path(__file__).resolve().parent
V3 = ICI.parent
MAQUETTE = V3.parents[1] / 'docs/refonte-0.90/cristal'
IMAGES = ['images/g-nuit', 'images/d-spectre-nuit', 'images/d-eteint-nuit', 'images/sol-spectre']
TEXTURES = ['textures/' + n for n in ('carte-x', 'carte-y', 'g-cle', 'd-cle', 'lumiere', 'facettes')]


def donnee(p, mime):
    return f'data:{mime};base64,' + base64.b64encode(p.read_bytes()).decode()


def flac(wav):
    r = subprocess.run(['ffmpeg', '-v', 'error', '-i', str(wav), '-map_metadata', '-1', '-fflags', '+bitexact', '-flags:a', '+bitexact',
                        '-c:a', 'flac', '-compression_level', '12', '-f', 'flac', '-'], capture_output=True, check=True)
    return base64.b64encode(r.stdout).decode()


def module(nom):
    """Un module de produits/web, enveloppé dans une fonction : la page n'a qu'un script."""
    s = (V3 / f'produits/web/{nom}.js').read_text()
    s = re.sub(r'^import \{([^}]*)\} from "\./(\w+)\.js";$', lambda m: f'const {{{m[1].replace(" as ", ": ")}}} = M.{m[2]};', s, flags=re.M)
    noms = re.findall(r'^export (?:const|function|class) (\w+)', s, flags=re.M)
    s = re.sub(r'^export (?=const|function|class)', '', s, flags=re.M)
    assert not re.search(r'^(import|export)\b', s, flags=re.M), nom
    return f'M.{nom} = (() => {{\n{s}\nreturn {{ {", ".join(noms)} }};\n}})();\n'


def textes():
    """Les noms et les phrases viennent de la maquette, mot pour mot."""
    s = (MAQUETTE / 'textes.js').read_text()
    bloc = s[s.index('"label": "Sons de l’interface"'):]
    bloc = bloc[:bloc.index(']')]
    return re.findall(r'"id": "(\w+)",\s*"name": "([^"]+)",\s*"when": "([^"]+)"', bloc)


def ecrit(sons, mesures):
    from sons import BARRE, FAMILLES, SONS, SORTIE
    t = textes()
    assert [x[0] for x in t] == SONS, t
    d = {
        'textes': {i: [n, q] for i, n, q in t}, 'sons': SONS, 'barre': BARRE,
        'familles': FAMILLES,
        'ondes': {f: {m['son']: m['forme'] for m in mesures if m['famille'] == f} for f in FAMILLES},
        'flac': {f: {s: flac(SORTIE / f / f'{s}.wav') for s in SONS} for f in FAMILLES},
        'image': donnee(MAQUETTE / 'img/jeu.webp', 'image/webp'),
        'bloc': {n: donnee(V3 / f"produits/plongee/{n.replace('textures/', 'textures/960/')}.webp", 'image/webp') for n in IMAGES + TEXTURES},
    }
    h = (ICI / 'ecoute.modele.html').read_text()
    for k, v in {'/*POLICE*/': donnee(V3 / 'fonts/web/Archivo-wdth-wght.woff2', 'font/woff2'),
                 '/*DONNEES*/': json.dumps(d, ensure_ascii=False, separators=(',', ':')).replace('</', '<\\/'),
                 '/*MOTEUR*/': ''.join(map(module, ('mouvement', 'bloc', 'etapes', 'plongee'))).replace('</script', '<\\/script')}.items():
        assert h.count(k) == 1, k
        h = h.replace(k, v)
    p = ICI / 'ecoute.html'
    p.write_text(h)
    print(f'{p} : {p.stat().st_size / 1e6:.1f} Mo ; sons : {sum(len(x) for f in d["flac"].values() for x in f.values()) * .75 / 1000:.0f} Ko pour les quatre familles')
