// Les deux entrées, Jouer et Travailler : la même page, d'après docs/refonte-0.90/cristal/site.js.
import { TEXTES, compte, document, ech, fichier, lien, logo, organisation, photo, picto, rejoindre, symbole, traces } from '../lib/commun.mjs';
import { ANCRES, APP_STORE, BASE, COURRIEL, DISCORD, FICHIERS, GITHUB, GOOGLE_PLAY, PAGES } from '../adresses.mjs';

/** Les photos de la descente : l'écran relevé au pixel dans une image de 1600 × 900, ce qui passe devant, le cadrage. Lu aussi par scripts/accueil.js. */
export const SCENES = {
  play: { fichier: 'scene-salon', image: 'jeu', q: [[886.6, 129.2], [1523.8, 80.2], [1521.5, 468.3], [886.6, 451]], devant: [884, 376, 100, 80], bord: 1566, serre: [405, 880] },
  work: { fichier: 'scene-montage', image: 'pro2', q: [[583.1, 228], [838.9, 290.9], [847.4, 553.4], [600.7, 624.8]], bord: 1525, serre: [560, 900] },
};

const objets = {
  windows: '<path class="s-c" d="M4 14h50v34H4zM24 48h10v8h10v4H14v-4h10zM62 20h20v40H62z"/><path class="s-l" d="M8 18h42v26H8z"/><path class="s-n" d="M66 25h12v3H66zM66 31h12v3H66z"/><path class="s-so" d="M66 50h5v5h-5z"/>',
  mac: '<path class="s-c" d="M10 16h60v38H10zM2 54h76v6H2z"/><path class="s-l" d="M14 20h52v31H14z"/>',
  linux: '<path class="s-c" d="M6 14h48v34H6zM25 48h10v8h10v4H15v-4h10zM60 34h24v26H60z"/><path class="s-l" d="M10 18h40v26H10z"/><path class="s-n" d="M64 38h16v12H64z"/><path class="s-so" d="M64 53h4v3h-4z"/>',
  appletv: '<path class="s-c" d="M2 8h72v44H2zM14 52h6l-3 8h-5zM56 52h6l2 8h-5z"/><path class="s-l" d="M5 11h66v38H5z"/><path class="s-n" d="M78 53h16v7H78z"/>',
  lg: '<path class="s-c" d="M2 6h84v48H2zM36 54h16v3h12v3H24v-3h12z"/><path class="s-l" d="M4 8h80v44H4z"/>',
  android: '<path class="s-c" d="M10 10h26v50H10zM44 26h46v29H44zM54 55h26v5H54z"/><path class="s-l" d="M13 16h20v38H13zM47 29h40v23H47z"/>',
  ios: '<path class="s-c" d="M6 16h22v44H6zM36 14h56v46H36z"/><path class="s-l" d="M9 20h16v36H9zM41 19h46v36H41z"/><path class="s-n" d="M14 17.5h6v2h-6z"/>',
  pi: '<path class="s-c" d="M10 36h52v24H10z"/><path class="s-n" d="M15 41h12v9H15zM31 41h9v9h-9z"/><path class="s-so" d="M46 42h5v5h-5z"/><path class="s-t" d="M66 48h22M88 40v16"/>',
  browser: '<path class="s-c" d="M4 10h80v50H4z"/><path class="s-l" d="M8 22h72v34H8z"/><path class="s-n" d="M9 14h4v4H9zM16 14h4v4h-4zM26 14h46v4H26z"/>',
  deck: '<path class="s-c" d="M2 28h88v28H2z"/><path class="s-l" d="M20 31h52v22H20z"/><path class="s-n" d="M7 34h7v7H7zM78 34h7v7h-7z"/><path class="s-t" d="M46 60v0"/>',
};
const objet = (k) => `<svg class="s-obj" viewBox="0 0 96 60" aria-hidden="true">${objets[k]}</svg>`;

/** Le chemin de l'image : l'ordinateur, l'appareil, et le relais quand on est loin. Un dessin par question. */
function chemin(i, c) {
  const loin = i === 2 || i === 3, cpt = i === 4, chez = i === 5, A = loin || cpt ? [500, 330] : [330, 330], R = chez ? [330, 130] : [500, 130];
  const mot = (x, y, m) => `<text x="${x}" y="${y}" text-anchor="middle">${ech(m)}</text>`;
  const cadenas = (x, y) => `<g transform="translate(${x - 11} ${y - 13})"><path class="pl-k" d="M-5 -4h32v34h-32z"/><path class="pl-kc" d="M0 11h22v15H0z"/><path class="pl-kk" d="M5 11V7a6 6 0 0 1 12 0v4"/></g>`;
  const trace = [[[130, 230], [230, 330], A], [[130, 230], [230, 330], A], [[130, 230], [230, 130], R, A], [[130, 230], [230, 130], R, A], [], [[130, 230], [230, 130], R, [560, 130], [560, 300]]][i];
  return `<svg viewBox="0 0 640 460" role="img" aria-label="${ech(c.label)}" data-chemin="${i}"${i === 2 ? '' : ' hidden'}><path class="pl-z" d="M20 40H${chez || (!loin && !cpt) ? 430 : 264}V430H20z"/><text class="pl-zt" x="38" y="72">${ech(c.reseau)}</text>`
    + (trace.length ? `<path class="pl-c" d="M${trace.map((p) => p.join(' ')).join('L')}"/>` : '<path class="pl-c fin" d="M500 130L130 230M500 130L500 330"/>')
    + `<use href="#s-station" x="75.8333" y="175.8333" width="108.3333" height="108.3333"/>${mot(130, i < 2 ? 162 : 318, c.vous)}`
    + (loin || chez || cpt ? `<path class="pl-r" d="M${R[0] - 34} ${R[1] - 34}h68v68h-68z"/><g class="pl-ic" transform="translate(${R[0] - 26} ${R[1] - 26}) scale(2.17)"><path d="${cpt ? traces.accounts : traces.route}"/></g>${mot(R[0], R[1] - 50, cpt ? c.compte : chez ? c.relaisV : c.relais)}` : '')
    + (chez ? '' : (i === 3 ? `<path class="pl-e" d="M${A[0] - 62} ${A[1] - 42}h124v84h-124z"/><path class="pl-t" d="M${A[0] - 62} ${A[1] - 24}h124M${A[0] - 52} ${A[1] - 33}h5M${A[0] - 42} ${A[1] - 33}h5"/>` : `<path class="pl-e" d="M${A[0] - 62} ${A[1] - 40}h124v72h-124z"/><path class="pl-t" d="M${A[0] - 24} ${A[1] + 42}h48"/>`) + mot(A[0], A[1] + 72, i === 3 ? c.nav : c.app))
    + (chez ? `<path class="pl-e" d="M530 300h60v96h-60z"/>${mot(560, 424, c.app)}` : '')
    + (i === 0 ? cadenas(208, 308) : loin ? cadenas(208, 152) + cadenas(500, 232) : '') + '</svg>';
}

function situations(t) {
  const [a, b] = t.items;
  return `<section class="s-situ" id="usages" tabindex="-1"><h2>${ech(t.title)}</h2>
<figure class="un">${photo('photo-' + a.id, a.alt, 1536, 1024, '(max-width:899px) 100vw,68vw')}<figcaption><h3>${ech(a.title)}</h3><p>${ech(a.text)}</p></figcaption></figure>
<figure class="deux">${photo('photo-' + b.id, b.alt, 1536, 1024, '(max-width:899px) 86vw,50vw')}<figcaption><h3>${ech(b.title)}</h3><p>${ech(b.text)}</p></figcaption></figure></section>`;
}
const jouer = (t, u) => `<section class="s-prets"><h2>${ech(t.ready.title)}</h2><dl>${t.ready.items.map((x) => `<div><dt>${ech(x.title)}</dt><dd>${ech(x.text)}</dd></div>`).join('')}</dl></section>
<section class="s-latence" id="latence" tabindex="-1"><p class="s-ms"><strong>${ech(t.latency.value.replace(/\s?ms/, ''))}<small>ms</small></strong><i aria-hidden="true"></i></p><div class="s-lt"><h2>${ech(t.latency.title)}</h2><div><p>${ech(t.latency.text)}</p><p class="d2">${ech(t.latency.detail)}</p>${lien(t.latency.link, u.technology)}</div></div></section>`;
function travailler(t) {
  const w = t.tools.items;
  return `<section class="s-outils"><header><h2>${ech(t.tools.title)}</h2></header><div class="s-deux"><article><div class="s-net" aria-hidden="true"><b>${ech(w[0].title)}</b><b>${ech(w[0].title)}</b></div><h3>${ech(w[0].title)}</h3><p>${ech(w[0].text)}</p></article><article><canvas class="s-stylo" width="640" height="260" aria-hidden="true"></canvas><h3>${ech(w[2].title)}</h3><p>${ech(w[2].text)}</p></article>
${[1, 3].map((i) => `<article class="court">${picto(i === 1 ? 'displays' : 'micro')}<div><h3>${ech(w[i].title)}</h3><p>${ech(w[i].text)}</p></div></article>`).join('')}</div></section>
<section class="s-prets"><h2>${ech(t.uses.title)}</h2><dl>${t.uses.items.map((x) => `<div><dt>${ech(x.title)}<small>${ech(x.who)}</small></dt><dd>${ech(x.text)}</dd></div>`).join('')}</dl></section>`;
}
/** Les invités. En Jouer, une manette par place ; en Travailler, chacun regarde et une seule personne a la main. Les états vivent dans scripts/accueil.js. */
function invites(t, pro) {
  if (pro) return `<div class="s-salle pro" role="group" aria-label="${ech(t.places)}">${[2, 1, 0, 0].map((e, i) => `<button type="button" data-place="${i}" class="e${e}">${['plus', 'oeil', 'clavier'].map((n, k) => `<span data-etat="${k}">${picto(n)}<span>${ech([t.libre, t.regarde, t.main][k])}</span></span>`).join('')}</button>`).join('')}</div>`;
  return `<div class="s-salle jeu" role="group" aria-label="${ech(t.places)}">${[1, 0, 0, 0].map((e, i) => `<button type="button" data-place="${i}" aria-pressed="${!!e}" aria-label="${ech(t.place.replace('{n}', i + 1))}">${picto('pad')}${picto('plus')}</button>`).join('')}</div>`;
}
function partage(t, pro, l, u) {
  const s = pro ? t.share.pro : t.share.jeu, j = t.share.jeu;
  return `<section class="s-partage" id="partager" tabindex="-1"><figure>${pro ? photo('photo-reunion', s.alt, 1536, 1024) : photo('photo-amis', s.alt, 1600, 900)}</figure><header><h2>${ech(s.title)}</h2><p>${ech(s.text)}</p></header><div class="s-duo">
<article>${invites(s, pro)}<h3>${ech(s.together.title)}</h3><p>${ech(s.together.text)}</p></article>
<article><div class="s-jour" aria-hidden="true">${Array.from({ length: 24 }, (_, i) => `<i${i >= 14 && i < 18 ? ' class="la"' : ''}></i>`).join('')}<span class="mono">14 h</span><span class="mono">18 h</span></div><h3>${ech(s.lend.title)}</h3><p>${ech(s.lend.text)}</p><p class="d2">${ech(s.note)}</p></article></div>
<div class="s-code"><a class="bt gr" href="${rejoindre(l)}">${picto('code')}<span>${ech(j.join)}</span></a>${lien(j.link, u.share)}</div></section>`;
}

export function accueil(l, mode, version) {
  const t = TEXTES[l].home, c = TEXTES[l].commun, u = PAGES[l], pro = mode === 'work', cle = pro ? 'pro' : 'jeu', teinte = pro ? 'glacier' : 'spectre';
  const autre = l === 'fr' ? 'en' : 'fr', ici = u[mode], S = SCENES[mode], sc = t.scene[cle], n = t.nav, d = t.devices, f = t.footer.columns;
  const menu = [['play', pro ? u.play + '#usages' : '#usages'], ['work', pro ? '#usages' : u.work + '#usages'], ['share', '#partager'], ...(pro ? [] : [['technology', '#latence']]), ['guide', u.guide]];
  const titre = pro ? t.pro.title : t.hero.title, chapo = pro ? t.pro.lead : t.hero.lead, seo = TEXTES[l].seo[mode];
  const pictos = ['cadenas', 'ecran', 'route', 'navigateur', 'accounts', 'carnet'];
  const corps = `<a class="s-saut" href="#usages">${ech(n.skip)}</a>
<div class="s-haut"><header class="s-tete"><a href="${ici}" class="s-marque" aria-label="${ech(n.home)}">${logo()}<em>${ech(n.beta)}</em></a>
<button type="button" class="bt nu s-menu" data-menu aria-expanded="false" aria-controls="menu" aria-label="${ech(n.openMenu)}" data-ouvrir="${ech(n.openMenu)}" data-fermer="${ech(n.closeMenu)}">${picto('menu')}${picto('non')}</button>
<nav id="menu" aria-label="${ech(c.mainMenu)}">${menu.map(([k, h]) => `<a href="${h}">${ech(n[k])}</a>`).join('')}<span></span><a href="${PAGES[autre][mode]}" hreflang="${autre}" lang="${autre}" data-langue="${autre}">${ech(n.language)}</a><a href="${compte(l)}">${ech(n.account)}</a><a class="bt" href="#telecharger">${ech(n.download)}</a></nav></header></div>
<main id="contenu">
<div class="s-visite"><div class="s-fixe"><div class="s-photo" data-theme="dark" data-tint="${teinte}"><div class="ph-plan"><img class="ph-im" alt="${ech(sc.alt)}" width="1600" height="900" data-srcset="/assets/img/${S.fichier}-800.webp 800w, /assets/img/${S.fichier}.webp 1600w" sizes="(max-width:899px) 160vw,100vw" data-src="/assets/img/${S.fichier}.webp" draggable="false"><img class="ph-ecr" alt="" width="1920" height="1080" data-srcset="/assets/img/${S.image}-1200.webp 1200w, /assets/img/${S.image}.webp 1920w" sizes="(max-width:899px) 178vh,100vw" data-src="/assets/img/${S.image}.webp" draggable="false">${S.devant ? `<img class="ph-dv" alt="" width="${S.devant[2]}" height="${S.devant[3]}" style="left:${S.devant[0]}px;top:${S.devant[1]}px" data-src="/assets/img/${S.fichier}-devant.webp" draggable="false">` : ''}</div><div class="s-dt"><h2>${ech(sc.title)}</h2><p>${ech(sc.text)}</p></div></div><div class="s-scene"></div></div>
<div class="s-vis"><section class="s-hero" id="haut"><div class="s-ht"><h1>${ech(titre)}</h1><p class="s-lead">${ech(chapo)}</p>
<div class="s-voies" role="group" aria-label="${ech(t.hero.choice)}">${[['play', 'spectre'], ['work', 'glacier']].map(([k, te]) => `<a href="${u[k]}" data-mode="${k}"${k === mode ? ' aria-current="true"' : ''}><i class="pb ${te}" aria-hidden="true"></i><b>${ech(t.hero[k])}</b></a>`).join('')}</div>
<div class="s-prend"><a class="bt pr gr" href="#telecharger">${picto('telecharger')}<span>${ech(t.hero.download)}</span></a><p>${ech(t.hero.note)}</p></div></div><p class="sr">${ech(pro ? t.pro.alt : t.hero.playAlt)}</p></section></div></div>
<div class="s-suite">${situations(t.situations[cle])}
${pro ? travailler(t) : jouer(t, u)}
${partage(t, pro, l, u)}
<section class="s-ligne" id="famille" tabindex="-1"><header><h2>${ech(t.family.title)}</h2><p>${ech(t.family.text)}</p></header><ul>${[['station', u.download + '#station'], ['link', u.download + '#link'], ['share', u.share], ['admin', TEXTES[l].adresses.admin]].map(([k, h]) => `<li><a href="${h}">${logo(k)}<p>${ech(t.family.items[k])}</p>${picto('fleche')}</a></li>`).join('')}</ul></section>
<section class="s-app"><header><h2>${ech(d.title)}</h2><p>${ech(d.text)}</p></header><div class="s-biblio">${['computer', 'device'].map((k) => `<div class="${k}"><h3>${ech(d[k].title)}</h3><p class="d2">${ech(d[k].text)}</p><ul>${d[k].items.map((o) => `<li>${objet(k === 'device' && o.id === 'linux' ? 'deck' : k === 'device' && o.id === 'windows' ? 'mac' : o.id)}<span><b>${ech(o.name)}</b><small class="d2">${ech(o.detail)}</small></span></li>`).join('')}</ul></div>`).join('')}</div></section>
<section class="s-pas" id="installer" tabindex="-1"><header><h2>${ech(t.how.title)}</h2></header><ol>${t.how.steps.map((x, i) => `<li>${symbole(['station', 'link', 'share'][i])}<h3>${ech(x.title)}</h3><p>${ech(x.text)}</p></li>`).join('')}</ol>${lien(t.how.link, u.guide)}</section>
<section class="s-conf" id="confiance" tabindex="-1"><div><h2>${ech(t.trust.title)}</h2><p class="s-gros2">${ech(t.trust.text)}</p><div class="s-items">${t.trust.items.map((x, i) => `<div class="s-item${i === 2 ? ' la' : ''}"><button type="button" aria-expanded="${i === 2}" aria-controls="q${i}" data-item="${i}">${picto(pictos[i])}<b>${ech(x.title)}</b>${picto('bas')}</button><div id="q${i}"${i === 2 ? '' : ' hidden'}><p>${ech(x.text)}</p></div></div>`).join('')}</div><div class="s-ll">${lien(t.trust.source, GITHUB)}${lien(t.trust.privacy, u.legal + '#confidentialite')}</div></div><div class="s-plan2">${[0, 1, 2, 3, 4, 5].map((i) => chemin(i, t.path)).join('')}</div></section>
<section class="s-beta" id="nouveautes" tabindex="-1"><div><h2>${ech(t.beta.title)}</h2><p class="s-gros2">${ech(t.beta.text)}</p><p class="d2">${ech(t.beta.price)}</p></div><div><h3>${ech(t.beta.newTitle)}</h3><ul>${t.beta.news.map((x) => `<li>${ech(x)}</li>`).join('')}</ul><div class="s-ll">${lien(t.beta.notes, FICHIERS.notes)}${lien(t.beta.discord, DISCORD)}</div></div></section>
<section class="s-tel" id="telecharger" tabindex="-1"><h2>${ech(t.download.title)}</h2><div class="s-bloc">${[['station', 'gauche', FICHIERS.stationWindows], ['link', 'droite', FICHIERS.linkMac]].map(([k, m, h], i) => `<article class="${k}"><img src="/assets/bloc/m-${m}-${teinte}.webp" alt="" width="480" height="480" loading="lazy" decoding="async"><div><h3>${logo(k)}</h3><p>${ech(t.download[k].text)}</p><a class="bt gr${i ? '' : ' pr'}" href="${h}" data-fichier="${u.download}#${k}">${picto('telecharger')}<span>${ech(t.download[k].button)}</span></a><p class="s-pf d2">${ech(t.download[k].platform)}</p><a class="lien" href="${u.download}#${k}"><span>${ech(t.download[k].others)}</span></a></div></article>`).join('')}</div><p class="d2">${ech(t.download.browser)}</p></section></div>
</main>
<footer class="s-pied"><div class="s-pm">${logo()}<p>${ech(t.footer.tagline)}</p></div>${[['use', { play: u.play, work: u.work, share: u.share, download: u.download }], ['learn', { guide: u.guide, technology: u.technology, notes: FICHIERS.notes }], ['project', { github: GITHUB, discord: DISCORD, contact: `mailto:${COURRIEL}` }]].map(([k, L]) => `<div><h3>${ech(f[k].title)}</h3><ul>${Object.entries(L).map(([x, h]) => `<li><a href="${h}">${ech(f[k][x])}</a></li>`).join('')}</ul></div>`).join('')}<div class="s-leg"><p>${ech(t.footer.maker)}</p><p>${ech(t.footer.sony)}</p><p><a href="${u.legal}">${ech(t.footer.legal)}</a><a href="${u.legal}#confidentialite">${ech(t.footer.privacy)}</a></p></div></footer>${pro ? '\n<svg width="0" height="0" class="sprite" aria-hidden="true"><filter id="soir" color-interpolation-filters="sRGB"><feComponentTransfer>' + ['R', 'G', 'B'].map((x) => `<feFunc${x} type="gamma" amplitude=".95" exponent=".55" offset=".05"/>`).join('') + '</feComponentTransfer><feColorMatrix type="saturate" values=".9"/></filter></svg>' : ''}`;
  return document({
    langue: l, chemin: ici, autre: PAGES[autre][mode], titre: seo.title, titrePartage: seo.share, description: seo.description, partage: pro ? 'pro' : 'kybernow', teinte, classe: 'accueil', styles: ['base', 'accueil'], module: 'accueil', symboles: ['kybernow', 'station', 'link', 'share', 'admin'], anciennes: ANCRES[ici], corps,
    tete: `<link rel="modulepreload" href="${fichier('/assets/plongee.js')}">\n<noscript><link rel="stylesheet" href="${fichier('/assets/sans-script.css')}"></noscript>\n`,
    donnees: pro ? { '@context': 'https://schema.org', '@type': 'WebPage', '@id': BASE + ici, url: BASE + ici, name: seo.title, description: seo.description, inLanguage: l, about: { '@id': `${BASE}/#kybernow` } } : {
      '@context': 'https://schema.org', '@graph': [
        { '@type': 'WebSite', '@id': `${BASE}/#site`, url: `${BASE}/`, name: 'KyberNow', inLanguage: ['fr', 'en'], publisher: { '@id': organisation['@id'] } },
        organisation,
        { '@type': 'SoftwareApplication', '@id': `${BASE}/#kybernow`, name: 'KyberNow', url: BASE + ici, description: seo.description, applicationCategory: 'UtilitiesApplication', operatingSystem: 'Windows, macOS, Linux, iOS, iPadOS, tvOS, Android, webOS', softwareVersion: version, isAccessibleForFree: true, offers: { '@type': 'Offer', price: '0', priceCurrency: 'EUR' }, license: 'https://www.gnu.org/licenses/agpl-3.0.html', downloadUrl: BASE + u.download, image: `${BASE}/assets/og/kybernow-${l}.jpg`, sameAs: [GITHUB, ...(APP_STORE ? [APP_STORE] : []), GOOGLE_PLAY], author: { '@id': organisation['@id'] }, publisher: { '@id': organisation['@id'] } }] },
  });
}
