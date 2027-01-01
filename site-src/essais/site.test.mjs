// Ce que le site garantit, sans navigateur : pages à jour, liens, textes dans les deux langues, poids, aucun service extérieur.
//   node --test site-src/essais/site.test.mjs
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { FICHIERS, PAGES, PRET } from '../adresses.mjs';

const ICI = dirname(fileURLToPath(import.meta.url)), SOURCE = dirname(ICI), DEPOT = dirname(SOURCE), SITE = join(DEPOT, 'site');
const liste = (d) => readdirSync(join(SITE, d)).flatMap((f) => { const p = d ? `${d}/${f}` : f; return statSync(join(SITE, p)).isDirectory() ? (p === 'updates' ? [] : liste(p)) : f.endsWith('.html') ? [p] : []; });
const html = new Map(liste('').map((f) => [f, readFileSync(join(SITE, f), 'utf8')]));
const pages = new Map([...html].filter(([, s]) => s.includes('<body class=')));   // sans les renvois
const vu = (s) => s.replace(/<script[\s\S]*?<\/script>|<style[\s\S]*?<\/style>/g, ' ').replace(/<[^>]+>/g, ' ').replace(/&amp;/g, '&').replace(/&#8239;/g, '\u202f').replace(/&nbsp;/g, '\u00a0').replace(/[ \t\n]+/g, ' ');
const cible = (u) => (u.endsWith('/') ? u + 'index.html' : u).slice(1);

test('site/ sort bien de site-src/', () => { execFileSync('node', [join(SOURCE, 'generer.mjs'), '--verifie'], { stdio: 'pipe' }); });

test('chaque lien du site mène quelque part, ancre comprise', () => {
  const morts = [];
  for (const [f, s] of html) for (const m of s.matchAll(/\s(?:href|src|data-src|data-fichier)="([^"]+)"|\s(?:srcset|data-srcset)="([^"]+)"/g)) for (let u of m[2] ? m[2].split(',').map((x) => x.trim().split(' ')[0]) : [m[1]]) {
    if (/^(https?:|mailto:)/.test(u)) continue;
    u = u.replace(/&amp;/g, '&').split('?')[0];
    const [p, a] = u.split('#'), c = p ? cible(p) : f;
    if (p && !p.startsWith('/')) { morts.push(`${f} : ${u} (adresse relative)`); continue; }
    if (!existsSync(join(SITE, c))) morts.push(`${f} : ${u}`);
    else if (a && html.has(c) && !html.get(c).includes(`id="${a}"`)) morts.push(`${f} : ${u} (ancre)`);
  }
  assert.deepEqual([...new Set(morts)], []);
});

test('les adresses du site précédent répondent toutes', () => {
  for (const a of JSON.parse(readFileSync(join(ICI, 'anciennes-adresses.json'), 'utf8'))) assert.ok(html.has(cible(a)), a);
});

test('rien ne vient d’ailleurs : ni script, ni feuille, ni image, ni police, ni traceur', () => {
  for (const [f, s] of html) {
    for (const m of s.matchAll(/<(script|img|source|iframe|video|audio)[^>]*\s(?:src|srcset)="(https?:[^"]+)"/g)) assert.fail(`${f} : ${m[2]}`);
    for (const m of s.matchAll(/<link[^>]*rel="(stylesheet|preload|modulepreload|icon|preconnect|dns-prefetch)"[^>]*href="(https?:[^"]+)"/g)) assert.fail(`${f} : ${m[2]}`);
  }
  for (const f of readdirSync(join(SITE, 'assets')).filter((x) => /\.(js|css)$/.test(x))) assert.doesNotMatch(readFileSync(join(SITE, 'assets', f), 'utf8').replace(/\/\*[\s\S]*?\*\/|\/\/ .*/g, ''), /(fetch\(|url\(|import\s*\(?)\s*['"`]?https?:/, f);
});

test('chaque page : un titre, un seul h1, une description, une image de partage, des textes de remplacement', () => {
  const titres = new Map();
  for (const [f, s] of pages) {
    const t = s.match(/<title>(.*?)<\/title>/)[1], deux = /^(app|404)/.test(f);
    if (!deux) { assert.ok(!titres.has(t), `${f} et ${titres.get(t)} ont le même titre`); titres.set(t, f); assert.equal((s.match(/<h1/g) || []).length, 1, `${f} : h1`); }
    if (!deux) assert.match(s, /<meta name="description" content="[^"]{40,190}"/, f);
    assert.ok(existsSync(join(SITE, s.match(/og:image" content="https:\/\/www\.kybernow\.app(\/[^"]+)"/)[1])), `${f} : image de partage`);
    for (const m of s.matchAll(/<img[^>]*>/g)) assert.match(m[0], / alt="/, `${f} : ${m[0].slice(0, 90)}`);
    for (const m of s.matchAll(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/g)) JSON.parse(m[1]);
    const ids = [...s.matchAll(/\sid="([^"]+)"/g)].map((m) => m[1]); assert.equal(new Set(ids).size, ids.length, `${f} : identifiants en double`);
  }
});

test('les deux langues se répondent, et le plan du site les connaît', () => {
  const plan = readFileSync(join(SITE, 'sitemap.xml'), 'utf8');
  for (const [f, s] of pages) {
    const l = s.match(/<html lang="(\w+)"/)[1], autre = l === 'fr' ? 'en' : 'fr', url = s.match(/rel="canonical" href="([^"]+)"/)[1], m = s.match(new RegExp(`hreflang="${autre}" href="https://www\\.kybernow\\.app([^"]+)"`));
    if (/^(app|404)/.test(f)) { assert.match(s, /noindex/, f); continue; }
    assert.ok(m, `${f} : pas de version ${autre}`);
    assert.ok(html.get(cible(m[1])).includes(`hreflang="${l}" href="${url}"`), `${f} : ${m[1]} ne renvoie pas ici`);
    assert.ok(plan.includes(`<loc>${url}</loc>`), `${f} : absent du plan`);
  }
  assert.equal(plan.match(/<loc>/g).length, pages.size - 2);
});

test('textes : mêmes clés, rien d’oublié, rien d’annoncé trop tôt, le ton du site', () => {
  const [fr, en] = ['fr', 'en'].map((l) => JSON.parse(readFileSync(join(SOURCE, 'textes', l + '.json'), 'utf8')));
  const cles = (o, p = '') => (o && typeof o === 'object' ? Object.entries(o).flatMap(([k, v]) => cles(v, `${p}.${k}`)) : [p]);
  assert.deepEqual(cles(fr), cles(en));
  // Pas encore prêts : site-src/a-venir/ garde leurs textes.
  const tard = { fr: [!PRET.connexionDirecte && /connexion directe/i, !PRET.ecranEnPlus && /écran en plus|écran de plus/i].filter(Boolean), en: [!PRET.connexionDirecte && /direct connection/i, !PRET.ecranEnPlus && /one more display|as a display/i].filter(Boolean) };
  const tot = { fr: /second écran de votre ordinateur|envoyer (un|des) fichiers?|gâchettes adaptatives (?!.*(PS5|console|PlayStation))|undefined|\[object/i, en: /extra display from your|send (a )?files?\b|undefined|\[object/i };
  const creux = { fr: /\b(fluide|fluidité|écosystème|révolutionnaire|ultime|en toute simplicité|sans compromis|sans effort)\b/i, en: /\b(seamless(ly)?|effortless(ly)?|next-gen|revolutionary|ecosystem)\b/i };
  for (const [f, s] of pages) {
    const l = s.match(/<html lang="(\w+)"/)[1], t = vu(s);
    for (const r of [tot[l], creux[l], ...tard[l]]) { const m = t.match(r); assert.ok(!m, `${f} : « ${m?.[0]} », ${m && t.slice(Math.max(0, m.index - 60), m.index + 60)}`); }
    assert.doesNotMatch(t, /Station (pour |for )?Mac[^.]{0,40}(bêta|beta)/i, f);
    assert.doesNotMatch(t, /—/, `${f} : tiret cadratin`);
    if (l === 'fr' && !/^(app|404)/.test(f)) { const m = t.match(/\p{L} [;!?](?=\s)/u); assert.ok(!m, `${f} : espace simple avant « ${m?.[0]} »`); }
  }
});

test('poids : une page se charge vite sur un téléphone', () => {
  const ko = (f, gz = true) => { const b = readFileSync(join(SITE, f)); return (gz ? gzipSync(b).length : b.length) / 1000; };
  const police = ko('fonts/Archivo-wdth-wght.woff2', false), mono = ko('fonts/MartianMono-wdth-wght.woff2', false);
  const textures = (t) => readdirSync(join(SITE, 'assets/bloc', String(t))).reduce((n, f) => n + ko(`assets/bloc/${t}/${f}`, false), 0);
  const commun = ko('assets/base.css') + police + mono + ko('assets/commun.js') + ko('assets/mouvement.js');
  const accueil = commun + ko('assets/accueil.css') + ['accueil', 'plongee', 'bloc', 'etapes'].reduce((n, f) => n + ko(`assets/${f}.js`), 0);
  const mesures = { telephone: accueil + ko('index.html') + textures(480) + ko('assets/img/jeu-1200.webp', false), ordinateur: accueil + ko('index.html') + textures(960) + ko('assets/img/jeu.webp', false), lecture: commun + ko('assets/pages.css') + ko('assets/pages.js') + ko('guide/index.html') };
  console.log('  Ko avant tout défilement :', Object.entries(mesures).map(([k, v]) => `${k} ${Math.round(v)}`).join(', '));
  assert.ok(mesures.telephone < 450, `téléphone : ${mesures.telephone} Ko`); assert.ok(mesures.ordinateur < 800, `ordinateur : ${mesures.ordinateur} Ko`); assert.ok(mesures.lecture < 200, `lecture : ${mesures.lecture} Ko`);
  for (const [f] of html) assert.ok(ko(f) < 30, `${f} : ${Math.round(ko(f))} Ko`);
  for (const f of readdirSync(join(SITE, 'assets/captures'))) assert.ok(ko('assets/captures/' + f, false) < 260, f);
});

test('les fichiers à télécharger ont un nom que la publication connaît', () => {
  const publies = readFileSync(join(DEPOT, 'scripts/release-fichiers.txt'), 'utf8');
  for (const u of Object.values(FICHIERS)) { const m = u.match(/download\/(.+)$/); if (m && m[1] !== 'SHA256SUMS') assert.ok(publies.includes(m[1]), m[1]); }
  assert.ok(existsSync(join(SITE, cible(PAGES.fr.download))));
});
