#!/usr/bin/env node
// Écrit le site www.kybernow.app (dossier site/) depuis site-src/. Node 22 ou plus, sans paquet.
//
//   node site-src/generer.mjs              tout écrire
//   node site-src/generer.mjs --verifie    dire ce qui n'est plus à jour, sans rien écrire (CI)
//   node site-src/generer.mjs --restes     lister les fichiers de site/ que plus aucune page n'utilise
//
// Il n'efface jamais rien. site/updates (flux des mises à jour des apps) et site/robots.txt ne le concernent pas.
import { existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { DEPOT, LANGUES, PAGES, SITE, SOURCE } from './lib/commun.mjs';
import { BASE, RENVOIS, cite, garde } from './adresses.mjs';
import { SCENES, accueil } from './pages/accueil.mjs';
import { app, article, articles, faq, guide, introuvable, mentions, renvoi, share, technologie, telecharger } from './pages/lecture.mjs';

const VERSION = '0.90', JOUR = '2026-12-29';
const verifie = process.argv.includes('--verifie'), restes = process.argv.includes('--restes'), ecarts = [], ecrits = new Map();
const lire = (...p) => readFileSync(join(...p), 'utf8');
function pose(chemin, contenu) {
  const f = join(SITE, chemin), b = Buffer.isBuffer(contenu) ? contenu : Buffer.from(contenu);
  ecrits.set(chemin, b);
  if (existsSync(f) && readFileSync(f).equals(b)) return;
  if (verifie || restes) { ecarts.push(chemin); return; }
  mkdirSync(dirname(f), { recursive: true });
  writeFileSync(f, b);
}
const page = (adresse, html) => pose(adresse.endsWith('.html') ? adresse.slice(1) : join(adresse.slice(1), 'index.html'), html);

/* ---- Feuilles, scripts et images communes : tout vient de brand/v3, rien n'est recopié à la main ---- */
const V3 = join(DEPOT, 'brand/v3');
pose('assets/base.css', lire(V3, 'produits/web/kybernow.css').replace(/\n\n+/g, '\n') + '\n' + lire(SOURCE, 'styles/base.css'));
for (const s of ['accueil', 'pages', 'sans-script']) pose(`assets/${s}.css`, lire(SOURCE, `styles/${s}.css`));
for (const s of ['plongee', 'mouvement', 'bloc', 'etapes']) pose(`assets/${s}.js`, lire(V3, `produits/web/${s}.js`));
for (const s of ['commun', 'pages']) pose(`assets/${s}.js`, lire(SOURCE, `scripts/${s}.js`));
const scenes = Object.fromEntries(Object.entries(SCENES).map(([k, { image, q, bord, serre }]) => [k, { image, q, bord, serre }]));
pose('assets/accueil.js', lire(SOURCE, 'scripts/accueil.js').replace('/* SCENES */ null', JSON.stringify(scenes)));
for (const f of ['Archivo-wdth-wght.woff2', 'MartianMono-wdth-wght.woff2']) pose(`fonts/${f}`, readFileSync(join(V3, 'fonts/web', f)));
for (const t of [480, 960]) for (const f of ['carte-x', 'carte-y', 'g-cle', 'd-cle', 'lumiere', 'facettes']) pose(`assets/bloc/${t}/${f}.webp`, readFileSync(join(V3, `produits/plongee/textures/${t}/${f}.webp`)));
const blocs = ['spectre', 'glacier'].flatMap((t) => [`p-${t}-jour`, `p-${t}-nuit`, `d-${t}-jour`, `d-${t}-nuit`, `sol-${t}`, `m-gauche-${t}`, `m-droite-${t}`]);
for (const f of [...blocs, 'm-deux-spectre', 'g-jour', 'g-nuit', 'd-eteint-jour', 'd-eteint-nuit']) pose(`assets/bloc/${f}.webp`, readFileSync(join(V3, `produits/plongee/images/${f}.webp`)));
pose('favicon.svg', readFileSync(join(V3, 'produits/svg/favicon/kybernow-spectre.svg')));
pose('apple-touch-icon.png', readFileSync(join(V3, 'produits/icones-app/web/apple-touch-icon.png')));

/* ---- Pages ---- */
const A = Object.fromEntries(LANGUES.map((l) => [l, articles(l)]));
for (const l of LANGUES) {
  const u = PAGES[l], autres = A[l === 'fr' ? 'en' : 'fr'];
  page(u.play, accueil(l, 'play', VERSION));
  page(u.work, accueil(l, 'work', VERSION));
  page(u.share, share(l, A[l]));
  page(u.technology, technologie(l));
  page(u.download, telecharger(l, A[l]));
  page(u.guide, guide(l, A[l]));
  page(u.faq, faq(l, A[l]));
  page(u.legal, mentions(l));
  for (const a of A[l].values()) page(a.chemin, article(l, a, A[l], autres));
}
page('/app/', app(A.fr, A.en));
page('/404.html', introuvable());
for (const [de, r] of Object.entries(RENVOIS)) page(de, renvoi(r));

/* ---- Plan du site : chaque page dans ses deux langues ---- */
const plan = [...Object.keys(PAGES.fr).map((k) => [PAGES.fr[k], PAGES.en[k], JOUR]), ...[...A.fr].map(([s, a]) => [a.chemin, A.en.get(s).chemin, a.tete.relu])];
const adresse = (loc, fr, en, jour) => `  <url>\n    <loc>${BASE}${loc}</loc>\n    <lastmod>${jour}</lastmod>\n${[['fr', fr], ['en', en], ['x-default', en]].map(([h, x]) => `    <xhtml:link rel="alternate" hreflang="${h}" href="${BASE}${x}"/>`).join('\n')}\n  </url>`;
pose('sitemap.xml', `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">\n${plan.flatMap(([fr, en, j]) => [adresse(fr, fr, en, j), adresse(en, fr, en, j)]).join('\n')}\n</urlset>\n`);
pose('llms.txt', cite(garde(lire(SOURCE, 'llms.txt')), (c) => c.nom));

/* ---- Restes : les fichiers de site/ que rien ne cite ---- */
if (restes) {
  const parcours = (d) => readdirSync(join(SITE, d)).flatMap((f) => { const p = d ? `${d}/${f}` : f; return statSync(join(SITE, p)).isDirectory() ? parcours(p) : p; });
  const tout = [...ecrits].filter(([f]) => /\.(html|css|js)$/.test(f)).map(([, b]) => b.toString()).join('\n');
  const garde = /^(updates\/|robots\.txt|README|fonts\/OFL)|\.DS_Store$/;
  for (const f of parcours('')) if (!ecrits.has(f) && !garde.test(f) && !tout.includes(f)) console.log(f);
  process.exit(0);
}
if (verifie && ecarts.length) { console.error(`Pas à jour, relancez « node site-src/generer.mjs » :\n  ${ecarts.join('\n  ')}`); process.exit(1); }
console.log(verifie ? 'site/ est à jour' : `${ecrits.size} fichiers`);
