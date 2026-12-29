#!/usr/bin/env node
// Les images de partage (1200 × 630), une par rubrique et par langue : site/assets/og/<rubrique>-<langue>.jpg.
//   node site-src/partage.mjs
// Le bloc et le fond sont ceux de l'accueil ; le titre est celui des textes (`seo.*.share`). À relancer quand un titre change.
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { DEPOT, LANGUES, SITE, TEXTES, ech, logo, symboles } from './lib/commun.mjs';

const { ouvreChrome } = await import(join(DEPOT, 'tests/maquettes/moteur/chrome.mjs')), { sers } = await import(join(DEPOT, 'tests/maquettes/moteur/serveur.mjs'));
const RUBRIQUES = { play: ['kybernow', 'spectre', 'jeu'], work: ['pro', 'glacier', 'pro2'], share: ['share', 'spectre', 'jeu'], technology: ['technologie', 'spectre', 'jeu'], download: ['telecharger', 'spectre', 'jeu'], guide: ['guide', 'spectre', 'jeu'] };

const carte = (l, k, teinte, image) => `<!DOCTYPE html><html lang="${l}" data-theme="dark" data-tint="${teinte}"><meta charset="utf-8"><link rel="stylesheet" href="/assets/base.css"><style>
body{width:1200px;height:630px;overflow:hidden;position:relative}#b{position:absolute;inset:0}.t{position:absolute;left:72px;top:0;bottom:0;width:590px;display:flex;flex-direction:column;justify-content:center}.t .logo{font-size:38px;margin-bottom:44px}.t h1{font-size:${TEXTES[l].seo[k].share.length > 34 ? 56 : 66}px;letter-spacing:-.034em;line-height:1}</style>
<body>${symboles(teinte, ['kybernow'])}<div id="b"></div><div class="t">${logo()}<h1>${ech(TEXTES[l].seo[k].share.replace(/^KyberNow, (.)/, (_, c) => c.toUpperCase()))}</h1></div>
<script type="module">import{BlockView}from'/assets/plongee.js';const v=new BlockView(document.querySelector('#b'),{place:{x:905,y:308,side:390},tint:'${teinte}',dark:true,veil:.85,url:n=>n.startsWith('textures/')?'/assets/bloc/960/'+n.slice(9)+'.webp':'/assets/bloc/'+n.replace('images/','')+'.webp'});await v.ready;await v.picture('/assets/img/${image}.webp');v.block.pose(.35,0);await document.fonts.ready;setTimeout(()=>document.documentElement.dataset.pret=1,600)</script>`;

const pages = new Map(), s = await sers(SITE, { retouche: (p, b) => (p === '/404.html' && pages.get('page')) || b }), c = await ouvreChrome({ gpu: true }), p = await c.page();
await p.d('Emulation.setDeviceMetricsOverride', { width: 1200, height: 630, deviceScaleFactor: 1, mobile: false });
for (const l of LANGUES) for (const [k, [nom, teinte, image]] of Object.entries(RUBRIQUES)) {
  pages.set('page', carte(l, k, teinte, image));
  await p.va(`${s.url}404.html?${nom}${l}`);
  for (let i = 0; i < 100 && !(await p.js('document.documentElement.dataset.pret||""')); i++) await new Promise((r) => setTimeout(r, 50));
  const { data } = await p.d('Page.captureScreenshot', { format: 'jpeg', quality: 84 });
  writeFileSync(join(SITE, 'assets/og', `${nom}-${l}.jpg`), Buffer.from(data, 'base64'));
}
await c.ferme(); await s.ferme();
console.log(`${LANGUES.length * Object.keys(RUBRIQUES).length} images`);
