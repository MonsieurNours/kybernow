#!/usr/bin/env node
// Les images d'écran du guide. Chaque emplacement est écrit dans un article : <!-- capture : écran du banc | légende -->.
//
//   node site-src/captures.mjs                    les images des maquettes, pour les emplacements vides
//   node site-src/captures.mjs --app=admin        les remplace par celles de l'app, prises par le banc avec sa vitrine
//   node site-src/captures.mjs --app=mac --binaire=<chemin>    une app compilée avec la vitrine
//   node site-src/captures.mjs --etat             d'où vient chaque image
//
// La vitrine ne montre que ses données d'exemple (tests/maquettes/vitrine/donnees.json) : jamais un vrai ordinateur, ni un nom, ni une adresse.
// Relancer ensuite « node site-src/generer.mjs ».
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { DEPOT, LANGUES, SITE, SOURCE } from './lib/commun.mjs';

const BANC = join(DEPOT, 'tests/maquettes'), REGISTRE = join(SOURCE, 'captures.json'), SORTIE = join(SITE, 'assets/captures');
const option = (n) => process.argv.find((a) => a === `--${n}` || a.startsWith(`--${n}=`))?.split('=').slice(1).join('=');
const registre = JSON.parse(readFileSync(REGISTRE, 'utf8')), THEMES = ['clair', 'sombre'];
const LARGEUR = 1360, DEBOUT = 600;   // deux pixels par point, à la largeur de l'article

/** Les emplacements : écran → article, lus dans les deux langues, qui doivent dire la même chose. */
export function emplacements() {
  const [fr, en] = LANGUES.map((l) => { const m = new Map(); for (const f of readdirSync(join(SOURCE, 'guide', l))) for (const x of readFileSync(join(SOURCE, 'guide', l, f), 'utf8').matchAll(/<!--\s*capture\s*:\s*([\w.-]+)/g)) m.set(x[1], f); return m; });
  for (const [a, b, n] of [[fr, en, 'anglais'], [en, fr, 'français']]) for (const [id, f] of a) if (!b.has(id)) throw new Error(`${f} : la capture ${id} n'est pas dans l'article en ${n}`);
  return fr;
}

const lieux = emplacements();
if (option('etat') !== undefined) { for (const [id, f] of lieux) console.log(`${(registre.captures[id]?.source || 'vide').padEnd(22)} ${id.padEnd(34)} ${f}`); process.exit(0); }

const { appareils, prises } = await import(join(BANC, 'moteur/catalogue.mjs')), { references } = await import(join(BANC, 'moteur/references.mjs')), { ouvreChrome } = await import(join(BANC, 'moteur/chrome.mjs'));
const app = option('app'), voulus = [...lieux.keys()];
const banc = (...a) => execFileSync('node', ['banc.mjs', ...a], { cwd: BANC, stdio: ['ignore', 'ignore', 'inherit'] });
/** L'app qui montre cet écran : celle demandée, ou la première qui le dessine. */
const appDe = (id) => Object.keys(appareils().apps).find((a) => (!app || a === app) && prises({ app: a, ecrans: id, seul: true, langues: ['fr'], themes: ['clair', 'sombre'] }).length);

const pris = [], images = new Map();   // écran.langue.thème → image
for (const id of voulus) {
  const a = appDe(id); if (!a) { if (!app) console.log(`✗ ${id} : aucun écran de ce nom`); continue; }
  if (!app && registre.captures[id]) continue;
  pris.push([id, a]);
}
if (!pris.length) { console.log('rien à faire'); process.exit(0); }
for (const a of new Set(pris.map(([, x]) => x))) {
  const ids = pris.filter(([, x]) => x === a).map(([i]) => i).join(',');
  if (app) banc('capture', app, ids, '--seul', ...(option('binaire') ? [`--app=${option('binaire')}`] : []));
  for (const q of (await references(prises({ app: a, ecrans: ids, seul: true }))).prises) images.set(`${q.ecran.id}.${q.langue}.${q.theme}`, app ? join(BANC, '.sortie/apps', app, `${q.ecran.id}.${q.langue}.${q.theme}.png`) : q.png);
}

// Chrome réduit et compresse : rien à installer.
const c = await ouvreChrome({ gpu: false }), p = await c.page();
await p.va('about:blank');
mkdirSync(SORTIE, { recursive: true });
for (const [id] of pris) {
  let taille;
  for (const l of LANGUES) for (const t of THEMES) {
    // un écran toujours sombre (télé, session) n'a qu'un thème : la même image sert aux deux
    const png = images.get(`${id}.${l}.${t}`) || images.get(`${id}.${l}.sombre`);
    if (!png || !existsSync(png)) throw new Error(`${id} : pas d'image en ${l}, ${t}`);
    await p.js(`window.__i=''`);
    const b64 = readFileSync(png).toString('base64');
    for (let i = 0; i < b64.length; i += 1 << 20) await p.js(`void(__i+=${JSON.stringify(b64.slice(i, i + (1 << 20)))})`);
    const r = JSON.parse(await p.js(`(async()=>{const i=new Image;i.src='data:image/png;base64,'+__i;await i.decode();const k=Math.min(1,(i.width>i.height?${LARGEUR}:${DEBOUT})/i.width),c=document.createElement('canvas');c.width=Math.round(i.width*k);c.height=Math.round(i.height*k);const g=c.getContext('2d');g.imageSmoothingQuality='high';g.drawImage(i,0,0,c.width,c.height);return JSON.stringify({l:c.width,h:c.height,d:c.toDataURL('image/webp',.82).split(',')[1]})})()`));
    writeFileSync(join(SORTIE, `${id}.${l}.${t}.webp`), Buffer.from(r.d, 'base64'));
    taille ??= { l: r.l, h: r.h };
  }
  registre.captures[id] = { ...taille, source: app || 'maquette' };
  console.log(`✓ ${id} : ${app || 'maquette'}, ${taille.l} × ${taille.h}`);
}
await c.ferme();
registre.captures = Object.fromEntries(Object.entries(registre.captures).filter(([id]) => lieux.has(id)).sort(([a], [b]) => a.localeCompare(b)));
writeFileSync(REGISTRE, JSON.stringify(registre, null, 1) + '\n');

