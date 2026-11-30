#!/usr/bin/env python3
"""Produit les PDF joints à la déclaration ANSSI (Chrome sans fenêtre).

    docs/anssi/pdf.py DOSSIER_DE_SORTIE

Brochure technique : brochure-technique.md. Brochure commerciale : la
description française d'app-store-fiche.md et les captures de brand/app-store.
"""
import html, pathlib, re, subprocess, sys, tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
CSS = """@page{size:A4;margin:18mm 16mm}body{font:10.5pt/1.45 -apple-system,Helvetica,sans-serif;color:#14161f}
h1{font-size:21pt;line-height:1.15;margin:0 0 4mm}h2{font-size:13pt;margin:7mm 0 2mm;break-after:avoid}
table{border-collapse:collapse;width:100%;font-size:8.8pt;margin:2mm 0}th,td{border:1px solid #c9ccd6;padding:1.6mm 2mm;text-align:left;vertical-align:top}
th{background:#eef0f6}tr,img{break-inside:avoid}p,ul{margin:0 0 2.5mm}.s{color:#555;font-size:9.5pt}
.g{display:flex;gap:4mm;margin:4mm 0;break-inside:avoid;justify-content:center}.g img{height:46mm;border-radius:2mm}"""

def inline(t):
    t = html.escape(t, quote=False)
    t = re.sub(r"`(.+?)`", r"<code>\1</code>", t)
    t = re.sub(r"\[(.+?)\]\(.+?\)", r"\1", t)
    return re.sub(r"\*\*(.+?)\*\*", r"<b>\1</b>", t)

def md(text):
    out, table, items = [], [], []
    def flush():
        if table:
            rows = [[inline(c.strip()) for c in r.strip("|").split("|")] for r in table if not re.match(r"^\|[-| ]+\|$", r)]
            out.append("<table>" + "".join("<tr>" + "".join(f"<{'th' if i == 0 else 'td'}>{c}</{'th' if i == 0 else 'td'}>" for c in r) + "</tr>" for i, r in enumerate(rows)) + "</table>")
            table.clear()
        if items:
            out.append("<ul>" + "".join(f"<li>{i}</li>" for i in items) + "</ul>"); items.clear()
    for line in text.splitlines():
        if line.startswith("|"): table.append(line)
        elif line.startswith("- "): items.append(inline(line[2:]))
        else:
            flush()
            m = re.match(r"^(#+) (.*)", line)
            if m: out.append(f"<h{len(m[1])}>{inline(m[2])}</h{len(m[1])}>")
            elif line.strip(): out.append(f"<p>{inline(line)}</p>")
    flush()
    return "\n".join(out)

def commercial():
    fiche = (ROOT / "docs/app-store-fiche.md").read_text()
    text = re.search(r"## Description.*?```text\n(.*?)```", fiche, re.S)[1]
    body = "\n".join(f"<h2>{html.escape(l)}</h2>" if l.isupper() else f"<p>{html.escape(l)}</p>" for l in text.splitlines() if l.strip())
    pics = "".join(f'<img src="{(ROOT / "brand/app-store/fr" / p).as_uri()}">' for p in ("iphone/5-accueil.png", "ipad/2-document.png", "tv/1-accueil.png"))
    return f"<h1>KyberNow Link</h1><p class=s>Pour iPhone, iPad et Apple TV · version 0.11.8 · gratuite · www.kybernow.app<br>Éditeur : Mathieu Requenna, entrepreneur individuel (Les Lignes Claires), SIREN 510 178 577</p><div class=g>{pics}</div>{body}"

def pdf(name, title, body, out):
    with tempfile.TemporaryDirectory() as tmp:
        page = pathlib.Path(tmp) / "page.html"
        page.write_text(f"<!doctype html><html lang=fr><meta charset=utf-8><title>{title}</title><style>{CSS}</style><body>{body}")
        subprocess.run([CHROME, "--headless", "--disable-gpu", f"--user-data-dir={tmp}/profil", "--no-pdf-header-footer", "--virtual-time-budget=15000", f"--print-to-pdf={out / name}", page.as_uri()], check=True, capture_output=True, timeout=120)

out = pathlib.Path(sys.argv[1]).resolve(); out.mkdir(parents=True, exist_ok=True)
pdf("kybernow-link-brochure-technique.pdf", "KyberNow Link : brochure technique", md((ROOT / "docs/anssi/brochure-technique.md").read_text()), out)
pdf("kybernow-link-brochure-commerciale.pdf", "KyberNow Link : brochure commerciale", commercial(), out)
