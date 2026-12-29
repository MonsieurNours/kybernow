// Ce que fait le site dans un vrai Chrome : menu, passage de Jouer à Travailler, questions, guide, adresse courte, clavier, mouvement réduit, contrastes.
//   node site-src/essais/comportement.mjs
import assert from 'node:assert/strict';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { GOOGLE_PLAY } from '../adresses.mjs';

const DEPOT = join(dirname(fileURLToPath(import.meta.url)), '../..'), M = join(DEPOT, 'tests/maquettes/moteur');
const { ouvreChrome } = await import(join(M, 'chrome.mjs')), { sers } = await import(join(M, 'serveur.mjs'));
const s = await sers(join(DEPOT, 'site')), c = await ouvreChrome({ gpu: process.env.BANC_GPU !== '0' }), base = s.url.slice(0, -1);
const UA = { mac: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 Chrome/150 Safari/537.36', win: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/150 Safari/537.36', iphone: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Version/18.0 Mobile/15E148 Safari/604.1', android: 'Mozilla/5.0 (Linux; Android 15; Pixel 8) AppleWebKit/537.36 Chrome/150 Mobile Safari/537.36' };
const attends = (ms) => new Promise((r) => setTimeout(r, ms));
let passes = 0, rates = 0;

/** Une page neuve. `o` : { url, l, h, langue, calme, theme, ua } ; `externes` retient ce qui sort de la machine, sans le laisser partir. */
async function ouvre(o) {
  const p = await c.page(), erreurs = [], externes = [];
  p.sur('Runtime.exceptionThrown', (e) => erreurs.push(e.exceptionDetails.exception?.description || e.exceptionDetails.text));
  p.sur('Runtime.consoleAPICalled', (e) => { if (/error|warning/.test(e.type)) erreurs.push(e.args.map((a) => a.value ?? a.description).join(' ')); });
  p.sur('Fetch.requestPaused', (e) => { externes.push(e.request.url); p.d('Fetch.failRequest', { requestId: e.requestId, errorReason: 'Aborted' }).catch(() => {}); });
  await p.d('Runtime.enable');
  await p.d('Fetch.enable', { patterns: [{ urlPattern: 'https://*' }] });
  await p.d('Emulation.setDeviceMetricsOverride', { width: o.l || 1280, height: o.h || 800, deviceScaleFactor: 1, mobile: (o.l || 1280) < 900 });
  await p.d('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: o.theme || 'dark' }, { name: 'prefers-reduced-motion', value: o.calme ? 'reduce' : 'no-preference' }] });
  await p.d('Emulation.setUserAgentOverride', { userAgent: UA[o.ua || 'mac'], acceptLanguage: o.langue || 'fr-FR', platform: 'x' });
  if (o.sort) await p.d('Page.navigate', { url: base + o.url }); else await p.va((o.hote ? base.replace('127.0.0.1', o.hote) : base) + o.url);   // « sort » : la page part ailleurs, son chargement ne finit jamais
  await attends(o.attente ?? 350);
  return { ...p, erreurs, externes, clic: (q) => p.js(`document.querySelector(${JSON.stringify(q)}).click()`), jusque: async (q) => { for (let i = 0; i < 60; i++) { if (await p.js(`!!(${q})`).catch(() => false)) return; await attends(50); } throw new Error('jamais vrai : ' + q); } };
}
const essais = [], essai = (nom, f) => essais.push([nom, f]);
const borne = (f, ms) => Promise.race([f(), new Promise((_, j) => setTimeout(() => j(new Error(`plus de ${ms / 1000} s`)), ms))]);
async function joue([nom, f]) { const t = Date.now(); try { await borne(f, 60000); passes++; console.log(`✔ ${nom} (${((Date.now() - t) / 1000).toFixed(1)} s)`); } catch (e) { rates++; console.log('✖', nom, '\n   ', String(e.message).split('\n').slice(0, 6).join('\n    ')); } }
const ferme = (p) => p.ferme?.() ?? p.d('Page.close').catch(() => {});
const touche = async (p, key, code) => { for (const type of ['keyDown', 'keyUp']) await p.d('Input.dispatchKeyEvent', { type, key, code: key, windowsVirtualKeyCode: code, text: key === 'Enter' && type === 'keyDown' ? '\r' : undefined }); };

essai('accueil : le bloc est dessiné, rien ne sort, aucune erreur', async () => {
  const p = await ouvre({ url: '/', attente: 1200 });
  await p.jusque("document.querySelector('.s-scene canvas')?.width > 300");
  assert.deepEqual(p.erreurs, []); assert.deepEqual(p.externes, []); await ferme(p);
});
essai('défilement : le texte d’accueil se retire, puis la photo prend sa place', async () => {
  const p = await ouvre({ url: '/' });
  await p.js('scrollTo({top:700,behavior:"instant"})'); await p.jusque("document.querySelector('.s-hero').inert");
  await p.js('scrollTo({top:2300,behavior:"instant"})'); await p.jusque("document.querySelector('.s-fixe').dataset.etape==='photo' && !document.querySelector('.s-dt').inert && document.querySelector('.ph-im').complete && document.querySelector('.ph-im').naturalWidth>0");
  await p.js('scrollTo({top:0,behavior:"instant"})'); await p.jusque("!document.querySelector('.s-hero').inert"); assert.deepEqual(p.erreurs, []); await ferme(p);
});
essai('Travailler : la page change sur place, l’adresse suit, Précédent revient', async () => {
  const p = await ouvre({ url: '/' }); await p.js('window.meme=1');
  await p.clic('.s-voies [data-mode=work]'); await p.jusque("location.pathname==='/pro/' && document.documentElement.dataset.tint==='glacier'");
  assert.equal(await p.js('window.meme'), 1); assert.match(await p.js("document.querySelector('h1').textContent"), /poste de travail/); assert.match(await p.js('document.title'), /travailler/i);
  assert.equal(await p.js("document.querySelector('link[rel=canonical]').href"), 'https://www.kybernow.app/pro/');
  await p.js('history.back()'); await p.jusque("location.pathname==='/' && document.documentElement.dataset.tint==='spectre' && /tous vos/.test(document.querySelector('h1').textContent)");
  assert.deepEqual(p.erreurs, []); await ferme(p);
});
essai('« Travailler » du haut de page mène à ses usages', async () => {
  const p = await ouvre({ url: '/' }); await p.clic('#menu a[href="/pro/#usages"]');
  await p.jusque("location.hash==='#usages' && Math.abs(document.querySelector('#usages').getBoundingClientRect().top)<120 && /poste de travail/.test(document.querySelector('#usages h2').textContent)"); await ferme(p);
});
essai('questions : une seule ouverte, et son dessin', async () => {
  const p = await ouvre({ url: '/' }); await p.clic('[data-item="4"]');
  await p.jusque("document.querySelectorAll('.s-items [aria-expanded=true]').length===1 && document.querySelector('#q2').hidden && !document.querySelector('#q4').hidden");
  assert.equal(await p.js("[...document.querySelectorAll('[data-chemin]')].filter(x=>!x.hasAttribute('hidden')).map(x=>x.dataset.chemin).join()"), '4'); await ferme(p);
});
essai('invités : une seule personne a la main', async () => {
  const p = await ouvre({ url: '/pro/' }); await p.clic('[data-place="1"]');
  assert.equal(await p.js("[...document.querySelectorAll('[data-place]')].map(x=>x.className).join()"), 'e1,e2,e0,e0'); await ferme(p);
});
essai('menu du téléphone : s’ouvre, Échap le ferme et rend le focus', async () => {
  for (const url of ['/', '/guide/']) { const p = await ouvre({ url, l: 390, h: 844, ua: 'iphone' });
    assert.equal(await p.js("getComputedStyle(document.querySelector('#menu')).display"), 'none'); await p.clic('[data-menu]'); await p.jusque("getComputedStyle(document.querySelector('#menu')).display==='flex'");
    await touche(p, 'Escape', 27); await p.jusque("getComputedStyle(document.querySelector('#menu')).display==='none' && document.activeElement.matches('[data-menu][aria-expanded=false]')"); assert.deepEqual(p.erreurs, []); await ferme(p); }
});
essai('guide : la recherche ignore les accents, et le dit quand rien ne va', async () => {
  const p = await ouvre({ url: '/guide/' }), cherche = (x) => p.js(`(()=>{const i=document.querySelector('#recherche');i.value=${JSON.stringify(x)};i.dispatchEvent(new Event('input',{bubbles:true}));return [...document.querySelectorAll('.w-tous li')].filter(l=>!l.hidden).length})()`);
  for (const x of ['telecommande', 'PS5', 'HDR', 'Apple TV', 'code']) assert.ok(await cherche(x) > 0, x);
  assert.equal(await cherche('zzz'), 0); assert.equal(await p.js("document.querySelector('.w-note').hidden"), false); assert.equal(await cherche(''), 27); await ferme(p);
});
essai('questions fréquentes : une réponse s’ouvre et se ferme', async () => {
  const p = await ouvre({ url: '/guide/faq/' }); await p.clic('.w-faq summary'); await p.jusque("document.querySelector('.w-faq details').open"); await attends(400); await p.clic('.w-faq summary'); await p.jusque("!document.querySelector('.w-faq details').open"); await ferme(p);
});
essai('Télécharger : un seul bouton, celui de l’appareil', async () => {
  for (const [ua, x] of [['win', /Station-Setup\.exe$/], ['mac', /Station-Mac\.dmg$/], ['android', /play\.google\.com/], ['iphone', /iphone-ipad\/$|apps\.apple\.com/]]) { const p = await ouvre({ url: '/telecharger/', ua });
    const L = JSON.parse(await p.js("JSON.stringify([...document.querySelectorAll('.w-os .bt.pr')].filter(e=>e.getClientRects().length).map(e=>e.href))")); assert.equal(L.length, 1, ua); assert.match(L[0], x); await ferme(p); }
});
essai('/app/ : chaque appareil au bon endroit, dans sa langue', async () => {
  for (const [ua, langue, ou] of [['iphone', 'fr-FR', '/guide/iphone-ipad/'], ['iphone', 'en-GB', '/en/guide/iphone-ipad/'], ['win', 'fr-FR', '/telecharger/'], ['mac', 'de-DE', '/en/download/']]) { const p = await ouvre({ url: '/app/', ua, langue, sort: true }); await p.jusque(`location.pathname===${JSON.stringify(ou)} || location.host!==${JSON.stringify(new URL(base).host)}`); await ferme(p); }
  const p = await ouvre({ url: '/app/', ua: 'android', sort: true, attente: 700 }); assert.ok(p.externes.includes(GOOGLE_PLAY), p.externes.join()); await ferme(p);
});
essai('anciennes adresses : /jeu/, et les ancres d’avant', async () => {
  for (const [url, ou] of [['/jeu/', '/'], ['/jeu/#playstation', '/guide/playstation/'], ['/#questions', '/guide/faq/'], ['/guide/#apple-tv', '/guide/apple-tv/'], ['/en/guide/#lg', '/en/guide/lg-tv/']]) { const p = await ouvre({ url, langue: url.startsWith('/en') ? 'en-GB' : 'fr-FR' }); await p.jusque(`location.pathname===${JSON.stringify(ou)}`); await ferme(p); }
});
essai('langue : un navigateur anglais va vers l’anglais ; le choix fait à la main reste', async () => {
  const p = await ouvre({ url: '/', langue: 'en-GB', hote: 'localhost' });   // un autre nom, une autre mémoire : les essais d'à côté gardent la leur
  await p.jusque("location.pathname==='/en/'"); await p.clic('[data-langue=fr]'); await p.jusque("location.pathname==='/' && document.documentElement.lang==='fr'"); await p.js("localStorage.removeItem('kn-lang')"); await ferme(p);
});
essai('clavier : le premier Tab propose d’aller au contenu, le focus se voit', async () => {
  const p = await ouvre({ url: '/guide/' }); await touche(p, 'Tab', 9); assert.ok(await p.js("document.activeElement.matches('.s-saut') && document.activeElement.getBoundingClientRect().top>=0"));
  await touche(p, 'Tab', 9); assert.notEqual(await p.js('getComputedStyle(document.activeElement).outlineStyle'), 'none'); await ferme(p);
});
essai('mouvement réduit : la descente devient un fondu, le menu et les réponses marchent', async () => {
  const p = await ouvre({ url: '/', calme: true, attente: 1000 }); await p.js('scrollTo({top:2300,behavior:"instant"})'); await p.jusque("document.querySelector('.s-fixe').dataset.etape==='photo'"); await p.clic('[data-item="0"]'); await p.jusque("!document.querySelector('#q0').hidden && document.querySelector('#q2').hidden"); assert.deepEqual(p.erreurs, []); await ferme(p);
});
essai('contrastes : 4,5 pour les textes, 3 pour les grands, en clair et en sombre', async () => {
  const bas = [];
  for (const theme of ['light', 'dark']) for (const url of ['/', '/pro/', '/guide/', '/guide/partager/', '/telecharger/', '/technologie/', '/share/', '/mentions-legales/']) {
    const p = await ouvre({ url, theme, attente: 150 });
    bas.push(...JSON.parse(await p.js(`(()=>{const o=[],lit=(c)=>{const m=c.match(/[\\d.]+/g).map(Number);return c.startsWith('color(')?[m[0]*255,m[1]*255,m[2]*255,m[3]??1]:[m[0],m[1],m[2],m[3]??1]},lum=([r,g,b])=>{const f=(v)=>{v/=255;return v<=.03928?v/12.92:((v+.055)/1.055)**2.4};return .2126*f(r)+.7152*f(g)+.0722*f(b)};
     for(const e of document.querySelectorAll('body *')){if(!e.getClientRects().length||e.closest('.s-hero,.s-photo,.s-net,svg,[inert],[aria-hidden=true],.bt.pr,.sr,.s-saut'))continue;if(![...e.childNodes].some(n=>n.nodeType===3&&n.data.trim()))continue;const s=getComputedStyle(e);let f=null;for(let x=e;x&&!f;x=x.parentElement){const b=lit(getComputedStyle(x).backgroundColor);if(b[3]>.95)f=b}f||=lit(getComputedStyle(document.body).backgroundColor);const t=lit(s.color),a=lum(t),b=lum(f),k=(Math.max(a,b)+.05)/(Math.min(a,b)+.05),g=parseFloat(s.fontSize),gros=g>=24||g>=18.66&&+s.fontWeight>=700;if(k<(gros?3:4.5))o.push('${theme} ${url} '+k.toFixed(2)+' '+(e.className||e.tagName)+' « '+e.textContent.trim().slice(0,30)+' »')}return JSON.stringify([...new Set(o)].slice(0,6))})()`)));
    await ferme(p);
  }
  assert.deepEqual(bas, []);
});
essai('grands textes et petit écran : rien ne dépasse à droite', async () => {
  for (const l of [320, 768, 1024, 1920]) for (const url of ['/', '/pro/', '/telecharger/', '/technologie/', '/guide/clavier-et-raccourcis/', '/en/share/']) { const p = await ouvre({ url, l, h: 800, attente: 150, langue: url.startsWith('/en') ? 'en-GB' : 'fr-FR' }); assert.ok(await p.js('document.documentElement.scrollWidth') <= l, `${url} à ${l}`); await ferme(p); }
});

// Trois à la fois : chacun a ses propres pages.
const filtre = process.argv[2], file = essais.filter(([n]) => !filtre || n.includes(filtre));
await Promise.all([1, 2, 3].map(async () => { while (file.length) await joue(file.shift()); }));
await c.ferme(); await s.ferme();
console.log(`${passes} passent, ${rates} non`); process.exit(rates ? 1 : 0);
