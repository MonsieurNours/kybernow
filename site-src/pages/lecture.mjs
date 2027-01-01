// Les pages de lecture : guide, questions, Télécharger, Technologie, Share, mentions, adresse courte, page introuvable.
// D'après docs/refonte-0.90/cristal/portail.js, « Site ». data-en-plus : ce que les maquettes ne montrent pas, et que le banc met de côté.
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { DISCORD, GITHUB, PAGES, SITE, SOURCE, TEXTES, ech, fichier, lecture, lien, logo, photo, picto, rejoindre } from '../lib/commun.mjs';
import { ANCRES, APP_STORE, BASE, FICHIERS, GOOGLE_PLAY } from '../adresses.mjs';
import { lis, nu, questions, rends } from '../lib/markdown.mjs';

const autreDe = (l) => (l === 'fr' ? 'en' : 'fr');
const page = (l, cle, o) => { const s = TEXTES[l].seo[cle]; return lecture({ langue: l, ici: cle, chemin: PAGES[l][cle], autre: PAGES[autreDe(l)][cle], titre: s.title, titrePartage: s.share, description: s.description, anciennes: ANCRES[PAGES[l][cle]], donnees: { '@context': 'https://schema.org', '@type': 'WebPage', url: BASE + PAGES[l][cle], name: s.title, description: s.description, inLanguage: l, isPartOf: { '@id': `${BASE}/#site` } }, ...o }); };

/* ---- Le guide ---- */
const dossier = (l) => join(SOURCE, 'guide', l);
/** Les articles d'une langue, dans l'ordre du sommaire. */
export function articles(l) {
  const parSlug = new Map();
  for (const [s, r] of TEXTES[l].guide.sections.entries()) for (const a of r.articles) {
    const { tete, corps } = lis(join(dossier(l), a.slug + '.md'));
    parSlug.set(a.slug, { ...a, tete, corps, section: s, rubrique: r.title, chemin: PAGES[l].guide + (l === 'fr' ? a.slug : tete.slug_en) + '/' });
  }
  return parSlug;
}
const ANGLAIS = Object.fromEntries(Object.keys(PAGES.fr).map((k) => [PAGES.fr[k], PAGES.en[k]]));
/** Les liens des articles s'écrivent avec l'adresse française ; un lien vers rien arrête le générateur. */
const relieur = (l, arts, ou) => (u) => {
  const g = u.match(/^\/guide\/([a-z0-9-]+)\/?(#.*)?$/);
  if (g && g[1] !== 'faq') { const a = arts.get(g[1]); if (!a) throw new Error(`${ou} : lien vers un article absent, ${u}`); return a.chemin + (g[2] || ''); }
  if (!u.startsWith('/')) { if (!/^(https?:|mailto:|#|kybernow:)/.test(u)) throw new Error(`${ou} : lien étrange, ${u}`); return u; }
  const [p, h] = u.split('#'), q = p.endsWith('/') ? p : p + '/';
  if (!(q in ANGLAIS)) throw new Error(`${ou} : page inconnue, ${u}`);
  return (l === 'fr' ? q : ANGLAIS[q]) + (h ? '#' + h : '');
};
const mois = { fr: ['janvier', 'février', 'mars', 'avril', 'mai', 'juin', 'juillet', 'août', 'septembre', 'octobre', 'novembre', 'décembre'], en: ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'] };
const relu = (l, iso) => { const [a, m, j] = iso.split('-'); return TEXTES[l].article.reviewed.replace(/(\d+ \S+ \d{4})/, `${+j} ${mois[l][m - 1]} ${a}`); };

const CAPTURES = JSON.parse(readFileSync(join(SOURCE, 'captures.json'), 'utf8')).captures;
/** L'image d'un écran, claire ou sombre comme la page. Elle vient des maquettes tant que l'app n'est pas finie (captures.mjs). */
function capture(l) {
  return (id, legende) => {
    const c = CAPTURES[id]; if (!c) return `<!-- capture à venir : ${id} -->`;
    const f = (t) => `/assets/captures/${id}.${l}.${t}.webp`; if (!existsSync(join(SITE, f('clair')))) return `<!-- capture à venir : ${id} -->`;
    return `<figure class="w-capture${c.h > c.l ? ' debout' : ''}" data-capture="${id}"><picture><source srcset="${f('sombre')}" media="(prefers-color-scheme: dark)"><img src="${f('clair')}" width="${c.l}" height="${c.h}" alt="${nu(legende)}" loading="lazy" decoding="async"></picture><figcaption>${legende}</figcaption></figure>`;
  };
}
/** La petite vue d'Admin de l'article « Hors de chez vous », dessinée par les maquettes. */
function vueReseau(l) {
  const n = TEXTES[l].article.network;
  return (nom, legende) => `<figure><div class="w-mini" aria-hidden="true"><div class="a-ch"><span><i class="pb spectre"></i></span><i class="tr"></i><span><img src="/assets/bloc/m-deux-spectre.webp" alt="" loading="lazy"></span><i class="tr"></i><span>${picto('phone')}</span></div><div class="w-mr2">${picto('route')}<span><b>${ech(n.away)}</b><small>${ech(n.awayHelp)}</small></span><i class="w-int"></i></div><div class="w-mr2">${picto('teams')}<span><b>${ech(n.relay)}</b><small><i class="voyant"></i> ${ech(n.joined)}</small></span><span class="mono">share.kybernow.app</span></div></div><figcaption>${legende}</figcaption></figure>`;
}
const sommaire = (titres) => `<ol>${titres.map(([a, t, plus = '']) => `<li${plus}><a href="#${a}">${t}</a></li>`).join('')}</ol>`;

export function guide(l, arts) {
  const t = TEXTES[l], g = t.guide, u = PAGES[l], premiers = ['apple-tv', 'hors-de-chez-vous', 'familles-et-equipes'];
  const mots = (a) => nu([a.name, a.rubrique, a.tete.titre, a.tete.description, ...a.corps.matchAll(/^#{2,3} (.*)$/gm).map((m) => m[1])].join(' '));
  const anciennes = Object.fromEntries(Object.entries(ANCRES['/guide/']).map(([a, x]) => [a, x === 'faq' ? u.faq : arts.get(x).chemin]));
  return page(l, 'guide', { partage: 'guide', anciennes, corps: `<section class="w-gh"><h1>${ech(g.title)}</h1><p>${ech(g.lead)}</p><label class="w-cher">${picto('chercher')}<span class="sr">${ech(g.search)}</span><input id="recherche" type="search" placeholder="${ech(g.example)}" autocomplete="off" spellcheck="false"></label></section>
<section class="w-parc">${g.paths.map((p, i) => `<article>${picto(['tv', 'laptop', 'teams'][i])}<h2>${ech(p.title)}</h2><ol>${p.steps.map((x) => `<li>${ech(x)}</li>`).join('')}</ol>${lien(g.start, arts.get(premiers[i]).chemin, ` aria-label="${ech(`${g.start}, ${p.title}`)}"`)}</article>`).join('')}</section>
<section class="w-tous"><h2>${ech(g.all)}</h2><p class="w-note" role="status" hidden>${ech(g.none)}</p><div>${g.sections.map((s) => `<section><h3>${ech(s.title)}</h3><ul>${s.articles.map((a) => { const x = arts.get(a.slug); return `<li data-mots="${ech(mots(x))}"><a href="${x.chemin}"><span>${ech(a.name)}</span><small>${ech(g.minutes.replace('{n}', a.minutes))}</small></a></li>`; }).join('')}</ul></section>`).join('')}</div></section>
<section class="w-gaide"><div><h2>${ech(g.helpTitle)}</h2><p>${ech(g.helpText)}</p></div><div class="act"><a class="bt" href="${u.faq}"><span>${ech(t.nav.faq)}</span></a><a class="bt nu" href="${DISCORD}"><span>${ech(g.discord)}</span></a></div></section>` });
}

export function article(l, a, arts, autres) {
  const t = TEXTES[l], x = t.article, ou = `guide/${l}/${a.slug}.md`;
  const r = rends(a.corps, { langue: l, relie: relieur(l, arts, ou), capture: capture(l), figure: vueReseau(l), bon: x.goodToKnow });
  const suite = (a.tete.connexes || []).filter((s) => arts.has(s)).slice(0, 3), chemin = a.chemin, titre = nu(a.tete.titre).replace(/'/g, '’');
  return lecture({ langue: l, ici: 'guide', chemin, autre: autres.get(a.slug)?.chemin, titre: a.tete.title.replace(/'/g, '’'), titrePartage: titre, description: a.tete.description.replace(/'/g, '’'), partage: 'guide',
    donnees: { '@context': 'https://schema.org', '@graph': [{ '@type': 'TechArticle', headline: titre, description: a.tete.description, inLanguage: l, url: BASE + chemin, dateModified: a.tete.relu, author: { '@type': 'Organization', name: 'Les Lignes Claires' }, isPartOf: { '@id': `${BASE}/#site` } }, { '@type': 'BreadcrumbList', itemListElement: [{ '@type': 'ListItem', position: 1, name: t.nav.guide, item: BASE + PAGES[l].guide }, { '@type': 'ListItem', position: 2, name: titre, item: BASE + chemin }] }] },
    corps: `<div class="w-art"><aside><p>${ech(x.toc)}</p><nav aria-label="${ech(x.toc)}">${sommaire(r.titres)}</nav></aside><article>
<p class="w-fil"><a href="${PAGES[l].guide}">${ech(t.nav.guide)}</a><span>${ech(a.rubrique)}</span></p><h1>${ech(titre)}</h1><p class="w-chapo">${r.chapo}</p><p class="d2 w-date">${ech(t.guide.minutes.replace('{n}', a.minutes))} · ${ech(relu(l, a.tete.relu))}</p>
<details class="w-det w-som"><summary><b>${ech(x.toc)}</b>${picto('bas')}</summary><div>${sommaire(r.titres)}</div></details>
${r.html}
<div class="w-util"><b>${ech(x.helpful)}</b><p role="status" hidden data-oui="${ech(x.thanks)}">${ech(x.thanksNo).replace('Discord', `<a href="${DISCORD}">Discord</a>`)}</p><div class="act"><button type="button" class="bt" data-avis="oui"><span>${ech(x.yes)}</span></button><button type="button" class="bt" data-avis="non"><span>${ech(x.no)}</span></button></div></div>
${suite.length ? `<h2>${ech(x.next)}</h2><ul class="w-suite">${suite.map((s) => `<li><a href="${arts.get(s).chemin}"><span>${ech(arts.get(s).name)}</span>${picto('fleche')}</a></li>`).join('')}</ul>` : ''}</article></div>` });
}

export function faq(l, arts) {
  const t = TEXTES[l].faq, { corps } = lis(join(dossier(l), 'faq.md'));
  const plus = questions(corps, { langue: l, relie: relieur(l, arts, `guide/${l}/faq.md`), capture: capture(l), bon: '' });
  const det = (q, a) => `<details class="w-det"><summary><b>${ech(q)}</b>${picto('bas')}</summary><div>${a}</div></details>`;
  const groupes = t.groups.map((g) => ({ titre: g.title, items: g.items.map((x) => ({ q: x.q, a: `<p>${ech(x.a)}</p>` })) }));
  return page(l, 'faq', { ici: 'guide', partage: 'guide', donnees: { '@context': 'https://schema.org', '@type': 'FAQPage', inLanguage: l, mainEntity: [...groupes, ...plus].flatMap((g) => g.items).map((x) => ({ '@type': 'Question', name: x.q, acceptedAnswer: { '@type': 'Answer', text: nu(x.a).replace(/\s+/g, ' ').trim() } })) },
    corps: `<section class="w-gh"><h1>${ech(t.title)}</h1><p>${ech(t.lead)}</p></section><div class="w-faq">${[...groupes, ...plus.map((g) => ({ ...g, plus: true }))].map((g) => `<section${g.plus ? ' data-en-plus' : ''}><h2>${ech(g.titre)}</h2><div>${g.items.map((x) => det(x.q, x.a)).join('')}</div></section>`).join('')}</div>` });
}

/* ---- Télécharger : un bouton d'abord ---- */
export function telecharger(l, arts) {
  const t = TEXTES[l].download, g = (s) => arts.get(s).chemin, ici = PAGES[l].download, iphone = APP_STORE || g('iphone-ipad');
  const OS = {
    win: { ...t.os.win, vers: FICHIERS.stationWindows, versAutre: FICHIERS.linkWindows }, mac: { ...t.os.mac, vers: FICHIERS.stationMac, versAutre: FICHIERS.linkMac },
    linux: { ...t.os.linux, vers: FICHIERS.stationDeb, arm: FICHIERS.stationDebArm, versAutre: '#tous' },
    ios: { ...t.os.ios, vers: iphone, envoi: true, app: true }, ipad: { ...Object.fromEntries(Object.entries(t.os.ios).map(([k, v]) => [k, k === 'title' || k === 'file' ? v : v.replace('iPhone', 'iPad')])), vers: iphone, envoi: true, app: true },
    android: { ...t.os.android, vers: GOOGLE_PLAY, versAutre: FICHIERS.linkAndroid, app: true },
  };
  const ext = (u) => u.match(/\.(tar\.xz|img\.xz|\w+)$/)[0];
  const lignes = (L, vers) => `<ul>${L.map(([a, b, c], i) => { const [h, x = c] = [].concat(vers[i]); return `<li><a href="${h}"><b>${ech(a)}</b><small>${ech(b)}</small><span class="mono">${ech(x)}</span></a></li>`; }).join('')}</ul>`;
  return page(l, 'download', { partage: 'telecharger', tete: `<script>(function(){var u=navigator.userAgent,t=navigator.maxTouchPoints>1,d=document.documentElement;d.dataset.os=/iPhone|iPod/.test(u)?'ios':/iPad/.test(u)||/Mac/.test(u)&&t?'ipad':/Android/.test(u)?'android':/Windows/.test(u)?'win':/Linux|X11/.test(u)?'linux':'mac'})()</script>\n`,
    corps: `<section class="w-dl"><div><h1>${ech(t.title)}</h1><p class="w-chapo">${ech(t.lead)}</p>${Object.entries(OS).map(([k, o]) => `<div class="w-os" data-os="${k}"><p class="w-vu">${picto(o.app ? 'phone' : 'laptop')}${ech(t.seen.replace('{n}', o.name))}</p><h2>${ech(o.title)}</h2><p>${ech(o.text)}</p><a class="bt pr gr" href="${o.vers}"${o.arm ? ` data-arm="${o.arm}"` : ''}>${picto('telecharger')}<span>${ech(o.button)}</span></a><p class="d2">${ech(o.file)}</p>${o.other ? `<a class="lien" href="${o.envoi ? `mailto:?subject=${encodeURIComponent('KyberNow Station')}&amp;body=${encodeURIComponent(BASE + ici)}` : o.versAutre}"${o.envoi ? ` data-envoi="${BASE + ici}"` : ''}><span>${ech(o.other)}</span></a>` : ''}</div>`).join('')}</div><div class="w-dlb" aria-hidden="true"><img class="gauche" src="/assets/bloc/m-gauche-spectre.webp" alt="" width="480" height="480"><img class="droite" src="/assets/bloc/m-droite-spectre.webp" alt="" width="480" height="480" loading="lazy"></div></section>
<section class="w-ens"><h2>${ech(t.next)}</h2><ol>${t.steps.map(([a, b]) => `<li><h3>${ech(a)}</h3><p>${ech(b)}</p></li>`).join('')}</ol></section>
<section class="w-tout" id="tous"><h2>${ech(t.all)}</h2><div><section id="station"><h3>${logo('station')}<span>${ech(t.station)}</span></h3>${lignes(t.stations, [FICHIERS.stationWindows, FICHIERS.stationMac, g('installer-station-linux')])}</section><section id="link"><h3>${logo('link')}<span>${ech(t.link)}</span></h3>${lignes(t.links, [iphone, APP_STORE || g('apple-tv'), FICHIERS.linkAndroid, [FICHIERS.linkMac, ext(FICHIERS.linkMac)], FICHIERS.linkWindows, g('link-linux-steam-deck'), g('televiseur-lg'), g('raspberry-pi')])}</section></div><p>${ech(t.browser)}</p><p class="d2">${ech(t.signed)} <a href="${FICHIERS.empreintes}">${ech(t.sums)}</a> · <a href="${FICHIERS.notes}">${ech(t.notes)}</a></p></section>`, symboles: ['kybernow', 'station', 'link'] });
}

/* ---- Technologie ---- */
export function technologie(l) {
  const t = TEXTES[l].technology, j = t.journey, c = t.channels, k = t.compare, n = j.steps.map((s) => +s.ms.replace(',', '.'));
  return page(l, 'technology', { partage: 'technologie', corps: `<section class="w-gh"><h1>${ech(t.title)}</h1><p>${ech(t.lead)}</p></section>
<section class="w-traj" id="trajet"><h2>${ech(j.title)}</h2><p>${ech(j.text)}</p><div class="w-frise"><div class="w-fb" aria-hidden="true">${n.map((x, i) => `<i style="flex:${x}" class="c${i}"></i>`).join('')}</div><ol>${j.steps.map((s, i) => `<li><i class="c${i}" aria-hidden="true"></i><b>${ech(s.name)}</b><span>${ech(s.text)}</span><em>${ech(s.ms)} ms</em></li>`).join('')}</ol></div><p class="d2">${ech(j.measured)}</p></section>
<section class="w-can" id="quic"><div><h2>${ech(c.title)}</h2><p>${ech(c.text)}</p><p>${ech(c.text2)}</p></div><div class="w-cx" role="img" aria-label="${ech(c.title)}">${c.names.map((x, i) => `<div><b>${ech(x)}</b><span>${Array.from({ length: 12 }, (_, m) => `<i${i === 0 && m === 6 ? ' class="perdu"' : ''}></i>`).join('')}</span></div>`).join('')}<p><i class="perdu"></i>${ech(c.lost)}</p></div></section>
<section class="w-comp" id="comparer"><h2>${ech(k.title)}</h2><p>${ech(k.text)}</p><table class="w-tab comp"><thead><tr><td></td><th scope="col">KyberNow</th><th scope="col">Sunshine + Moonlight</th></tr></thead><tbody>${k.rows.map(([a, b, d]) => `<tr><th scope="row">${ech(a)}</th><td>${ech(b)}</td><td>${ech(d)}</td></tr>`).join('')}</tbody></table><p class="d2">${ech(k.note)}</p></section>
<section class="w-mot" id="kyber"><h2>${ech(t.engine.title)}</h2><p>${ech(t.engine.text)}</p>${lien(t.engine.source, GITHUB)}</section>` });
}

/* ---- Share ---- */
export function share(l, arts) {
  const t = TEXTES[l].share, h = TEXTES[l].home.share;
  const liste = (L, p) => `<ul>${L.map(([a, b], i) => `<li>${picto(p[i])}<div><b>${ech(a)}</b><p>${ech(b)}</p></div></li>`).join('')}</ul>`;
  return page(l, 'share', { partage: 'share', corps: `<section class="w-gh"><h1>${ech(t.title)}</h1><p>${ech(t.lead)}</p><div class="act"><a class="bt pr gr" href="${rejoindre(l)}">${picto('code')}<span>${ech(t.join)}</span></a></div></section><figure class="w-plein">${photo('photo-amis', h.jeu.alt, 1600, 900)}</figure>
<section class="w-inv" id="ensemble"><div><h2>${ech(t.guests.title)}</h2><p>${ech(t.guests.text)}</p></div>${liste(t.guests.items, ['oeil', 'pad', 'clavier'])}</section>
<section class="w-inv" id="preter"><div><h2>${ech(t.lend.title)}</h2><p>${ech(t.lend.text)}</p></div>${liste(t.lend.items, ['code', 'accounts', 'horloge'])}</section>
<section class="w-equ" id="equipe"><figure>${photo('photo-reunion', h.pro.alt, 1536, 1024, '(max-width:899px) 100vw,60vw')}</figure><div><h2>${ech(t.teams.title)}</h2><p>${ech(t.teams.text)}</p>${lien(t.teams.link, arts.get('partager').chemin)}</div></section>` });
}

/* ---- Mentions légales : l'article, sans date de relecture ---- */
export function mentions(l) {
  const html = readFileSync(join(SOURCE, 'pages', `mentions.${l}.html`), 'utf8').trim(), titres = [...html.matchAll(/<h2 id="([^"]+)">(.*?)<\/h2>/g)].map((m) => [m[1], m[2]]), x = TEXTES[l].article;
  return page(l, 'legal', { ici: '', partage: 'kybernow', corps: `<div class="w-art w-legal"><aside><p>${ech(TEXTES[l].legal.toc)}</p><nav aria-label="${ech(TEXTES[l].legal.toc)}">${sommaire(titres)}</nav></aside><article><h1>${ech(TEXTES[l].home.footer.legal)}</h1><details class="w-det w-som"><summary><b>${ech(TEXTES[l].legal.toc)}</b>${picto('bas')}</summary><div>${sommaire(titres)}</div></details>${html}</article></div>` });
}

/* ---- /app/ : l'adresse courte du QR code. Elle emmène l'appareil au bon endroit ; sans JavaScript, elle montre le choix. ---- */
export function app(arts, artsEn) {
  const bloc = (l, A) => { const t = TEXTES[l].app; return `<section class="w-gh" lang="${l}" data-l="${l}"><h1>${ech(t.title)}</h1><p>${ech(t.text)}</p><div class="act"><a class="bt pr gr" href="${APP_STORE || A.get('iphone-ipad').chemin}"><span>iPhone, iPad</span></a><a class="bt gr" href="${GOOGLE_PLAY}"><span>Android</span></a><a class="bt gr" href="${PAGES[l].download}"><span>${ech(t.other)}</span></a></div></section>`; };
  const vers = Object.fromEntries([['fr', arts], ['en', artsEn]].map(([l, A]) => [l, { ios: APP_STORE || A.get('iphone-ipad').chemin, android: GOOGLE_PLAY, lg: A.get('televiseur-lg').chemin, autre: PAGES[l].download }]));
  const s = TEXTES.fr.seo.app;
  return lecture({ langue: 'fr', ici: '', chemin: '/app/', titre: s.title, titrePartage: s.share, description: s.description, sansRobots: true, partage: 'telecharger',
    tete: `<script>(function(){var u=navigator.userAgent,l;try{l=localStorage.getItem('kn-lang')}catch(e){}if(l!=='fr'&&l!=='en')l=/^fr\\b/i.test((navigator.languages||[])[0]||navigator.language||'fr')?'fr':'en';var v=${JSON.stringify(vers)}[l],k=/iPhone|iPad|iPod/.test(u)||/Mac/.test(u)&&navigator.maxTouchPoints>1?'ios':/Android/.test(u)?'android':/Web0S/.test(u)?'lg':'autre';location.replace(v[k])})()</script>\n`,
    corps: bloc('fr', arts) + bloc('en', artsEn) });
}

/** 404 : GitHub Pages n'en sert qu'une, dans les deux langues. */
export const introuvable = () => { const s = TEXTES.fr.seo.missing; return lecture({ langue: 'fr', ici: '', chemin: '/404.html', titre: s.title, titrePartage: s.share, description: s.description, sansRobots: true, corps: ['fr', 'en'].map((l) => { const t = TEXTES[l].missing; return `<section class="w-gh" lang="${l}"><h1>${ech(t.title)}</h1><p>${ech(t.text)}</p><div class="act"><a class="bt pr gr" href="${PAGES[l].play}"><span>${ech(t.home)}</span></a><a class="bt gr" href="${PAGES[l].guide}"><span>${ech(TEXTES[l].guide.title)}</span></a></div></section>`; }).join('') }); };

/** Une ancienne adresse : elle renvoie tout de suite, ancre comprise. */
export const renvoi = ({ vers, langue, ancres }) => `<!DOCTYPE html>
<html lang="${langue}"><head><meta charset="utf-8"><title>KyberNow</title><link rel="canonical" href="${BASE}${vers}">
<script>location.replace(${JSON.stringify(ancres)}[location.hash.slice(1)]||${JSON.stringify(vers)}+location.hash)</script>
<meta http-equiv="refresh" content="0; url=${vers}"></head><body><a href="${vers}">KyberNow</a></body></html>
`;
export { fichier };
