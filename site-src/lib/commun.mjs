// Ce que toutes les pages partagent : textes, pictos, logos, en-tête du document, haut et pied de page.
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { ICONS, mark } from '../../brand/v3/produits/web/symboles.js';
import { BASE, DISCORD, EDITEUR, GITHUB, PAGES, RELAIS } from '../adresses.mjs';

export const SOURCE = dirname(dirname(fileURLToPath(import.meta.url)));
export const DEPOT = dirname(SOURCE);
export const SITE = join(DEPOT, 'site');

export const LANGUES = ['fr', 'en'];
export const TEXTES = Object.fromEntries(LANGUES.map((l) => [l, JSON.parse(readFileSync(join(SOURCE, 'textes', l + '.json'), 'utf8'))]));

export const ech = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
export const picto = (n) => { if (!ICONS[n]) throw new Error(`picto inconnu : ${n}`); return `<svg class="pic" viewBox="0 0 24 24" aria-hidden="true"><path d="${ICONS[n]}"/></svg>`; };
export const traces = ICONS;

/** Les symboles des produits, écrits une fois en tête de page, puis cités par <use>. */
export const symboles = (teinte, noms) => `<svg width="0" height="0" class="sprite" aria-hidden="true">${noms.map((n) => mark(n, teinte).replace(/^<svg[^>]*>/, `<symbol id="s-${n}" viewBox="-1 -1 50 50" overflow="visible">`).replace(/<\/svg>$/, '</symbol>')).join('')}</svg>`;
export const symbole = (n) => `<svg class="sym" aria-hidden="true"><use href="#s-${n}"/></svg>`;
const NOMS = { station: 'KyberNow Station', link: 'KyberNow Link', share: 'KyberNow Share', admin: 'KyberNow Admin', kybernow: 'KyberNow' };
export const logo = (n = 'kybernow') => `<span class="logo" role="img" aria-label="${NOMS[n]}">${symbole(n)}<span aria-hidden="true">${n === 'kybernow' ? '' : `<em>${n}</em>`}</span></span>`;

export const lien = (texte, href, a = '') => `<a class="lien" href="${ech(href)}"${a}><span>${ech(texte)}</span>${picto('fleche')}</a>`;
/** Une photo, en deux largeurs : `nom-800.webp` et `nom.webp`. */
export const photo = (nom, alt, l, h, tailles = '100vw') => `<img src="/assets/img/${nom}.webp" srcset="/assets/img/${nom}-800.webp 800w, /assets/img/${nom}.webp ${l}w" sizes="${tailles}" width="${l}" height="${h}" alt="${ech(alt)}" loading="lazy" decoding="async">`;

const empreintes = new Map();
/** Adresse d'un fichier du site avec l'empreinte de son contenu : une page neuve ne reçoit jamais une vieille feuille. */
export const fichier = (chemin) => {
  if (!empreintes.has(chemin)) empreintes.set(chemin, createHash('sha256').update(readFileSync(join(SITE, chemin))).digest('hex').slice(0, 8));
  return `${chemin}?v=${empreintes.get(chemin)}`;
};

export const compte = (langue) => `${RELAIS}/compte/connexion?lang=${langue}`;
export const rejoindre = (langue) => `${RELAIS}/?lang=${langue}`;

// La langue : sans choix retenu, un navigateur qui n'est pas en français va vers l'anglais, et l'inverse. Jamais pour un robot.
const LANGUE = `(function(){if(/bot|crawl|spider|slurp|lighthouse/i.test(navigator.userAgent))return;var h=document.documentElement.lang,w;try{w=localStorage.getItem('kn-lang')}catch(e){}if(w!=='fr'&&w!=='en')w=/^fr\\b/i.test((navigator.languages||[])[0]||navigator.language||'fr')?'fr':'en';if(w===h)return;var a=document.querySelector('link[hreflang="'+w+'"]');if(a)location.replace(new URL(a.href).pathname+location.hash)})()`;

/** Le document entier. `p` : { langue, chemin, autre, titre, description, partage, teinte, classe, styles, module, corps, donnees, anciennes, sansRobots, symboles } */
export function document(p) {
  const { langue: l, chemin, autre, teinte = 'spectre' } = p, url = BASE + chemin;
  const versions = autre ? { [l]: chemin, [l === 'fr' ? 'en' : 'fr']: autre } : null;
  const image = `${BASE}/assets/og/${p.partage || 'kybernow'}-${l}.jpg`;
  return `<!DOCTYPE html>
<html lang="${l}" data-tint="${teinte}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<title>${ech(p.titre)}</title>
<meta name="description" content="${ech(p.description)}">
${p.sansRobots ? '<meta name="robots" content="noindex">\n' : ''}<link rel="canonical" href="${url}">
${versions ? `<link rel="alternate" hreflang="fr" href="${BASE}${versions.fr}">
<link rel="alternate" hreflang="en" href="${BASE}${versions.en}">
<link rel="alternate" hreflang="x-default" href="${BASE}${versions.en}">
<script>${LANGUE}</script>
` : ''}<meta name="theme-color" content="#F2F5F6" media="(prefers-color-scheme: light)">
<meta name="theme-color" content="#05070A" media="(prefers-color-scheme: dark)">
<meta property="og:type" content="website">
<meta property="og:site_name" content="KyberNow">
<meta property="og:locale" content="${l === 'fr' ? 'fr_FR' : 'en_GB'}">
<meta property="og:title" content="${ech(p.titrePartage || p.titre)}">
<meta property="og:description" content="${ech(p.description)}">
<meta property="og:url" content="${url}">
<meta property="og:image" content="${image}">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="${ech(p.titrePartage || p.titre)}">
<meta name="twitter:card" content="summary_large_image">
<link rel="icon" type="image/svg+xml" href="/favicon.svg">
<link rel="apple-touch-icon" href="/apple-touch-icon.png">
<link rel="preload" href="/fonts/Archivo-wdth-wght.woff2" as="font" type="font/woff2" crossorigin>
${p.styles.map((s) => `<link rel="stylesheet" href="${fichier(`/assets/${s}.css`)}">`).join('\n')}
${p.tete || ''}${p.module ? `<script type="module" src="${fichier(`/assets/${p.module}.js`)}"></script>\n` : ''}${p.donnees ? `<script type="application/ld+json">${JSON.stringify(p.donnees).replace(/</g, '\\u003c')}</script>\n` : ''}${p.anciennes ? `<script>(function(h,t){h=location.hash.slice(1);t=${JSON.stringify(p.anciennes)}[h];if(t)addEventListener('DOMContentLoaded',function(){document.getElementById(h)||location.replace(t)})})()</script>\n` : ''}</head>
<body class="${p.classe}">
${symboles(teinte, p.symboles || ['kybernow'])}
${p.corps}
</body>
</html>
`;
}

/* ---- Haut et pied des pages de lecture : guide, Télécharger, Technologie, Share, mentions ---- */
export function haut(l, ici) {
  const n = TEXTES[l].nav, u = PAGES[l], x = TEXTES[l].home.nav;
  return `<a class="s-saut" href="#contenu">${ech(x.skip)}</a>
<div class="w-st"><header class="w-tete"><a class="w-lg" href="${u.play}">${logo()}</a>
<button type="button" class="bt nu w-burger" data-menu aria-expanded="false" aria-controls="menu" aria-label="${ech(n.open)}" data-ouvrir="${ech(n.open)}" data-fermer="${ech(n.close)}">${picto('menu')}${picto('non')}</button>
<nav id="menu" aria-label="${ech(TEXTES[l].commun.mainMenu)}">${[['play', n.play], ['work', n.work], ['share', n.share], ['technology', n.technology], ['guide', n.guide]].map(([k, t]) => `<a href="${u[k]}"${k === ici ? ' aria-current="page"' : ''}>${ech(t)}</a>`).join('')}<span></span><a class="bt" href="${u.download}"${ici === 'download' ? ' aria-current="page"' : ''}><span>${ech(n.download)}</span></a></nav></header></div>`;
}
export function pied(l, autre) {
  const n = TEXTES[l].nav, u = PAGES[l], f = TEXTES[l].home.footer;
  return `<footer class="w-sf"><div>${logo()}<p>${ech(f.tagline)}</p></div><nav aria-label="${ech(TEXTES[l].commun.footer)}">${[['guide', n.guide], ['faq', n.faq], ['download', n.download], ['technology', n.technology], ['share', n.share], ['legal', f.legal]].map(([k, t]) => `<a href="${u[k]}">${ech(t)}</a>`).join('')}${autre ? `<a href="${autre}" hreflang="${l === 'fr' ? 'en' : 'fr'}" lang="${l === 'fr' ? 'en' : 'fr'}" data-langue="${l === 'fr' ? 'en' : 'fr'}" data-en-plus>${ech(TEXTES[l].home.nav.language)}</a>` : ''}</nav><p class="d2">${ech(f.maker)}</p></footer>`;
}
/** Une page de lecture complète. */
export const lecture = (p) => document({ styles: ['base', 'pages'], module: 'pages', classe: 'pages w-site', ...p, corps: `${haut(p.langue, p.ici)}
<main class="w-sp" id="contenu" tabindex="-1"><div class="w-sg">${p.corps}</div></main>
${pied(p.langue, p.autre)}` });

export const organisation = { '@type': 'Organization', '@id': `${BASE}/#editeur`, name: 'Les Lignes Claires', url: EDITEUR };
export { DISCORD, GITHUB, PAGES };
