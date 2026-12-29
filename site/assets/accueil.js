// Jouer et Travailler : on descend dans la dernière image de l'ordinateur, puis on recule, et cette image est sur l'écran de la photo.
// Le bloc et ses gestes viennent de brand/v3 (plongee.js, mouvement.js) ; ce fichier les place et les mène au défilement.
import { BlockView } from './plongee.js';
import { V, curve, expand } from './mouvement.js';
import { $, $$, menu } from './commun.js';

/* ---- Géométrie : la photo se déforme pour que son écran, relevé au pixel, recouvre la fenêtre ---- */
const mul = (a, b) => { const r = []; for (let i = 0; i < 3; i++) for (let j = 0; j < 3; j++) r.push(a[i * 3] * b[j] + a[i * 3 + 1] * b[j + 3] + a[i * 3 + 2] * b[j + 6]); return r; };
const inv = ([a, b, c, d, e, f, g, h, i]) => { const A = e * i - f * h, B = f * g - d * i, C = d * h - e * g, D = a * A + b * B + c * C; return [A, c * h - b * i, b * f - c * e, B, a * i - c * g, c * d - a * f, C, b * g - a * h, a * e - b * d].map((v) => v / D); };
/** Le rectangle l × h vers un quadrilatère. */
const versQuad = (l, h, [[x0, y0], [x1, y1], [x2, y2], [x3, y3]]) => {
  const a = x1 - x2, b = x3 - x2, s = x0 - x1 + x2 - x3, c = y1 - y2, d = y3 - y2, u = y0 - y1 + y2 - y3, n = a * d - b * c, g = (s * d - b * u) / n, k = (a * u - s * c) / n;
  return [(x1 - x0 + g * x1) / l, (x3 - x0 + k * x3) / h, x0, (y1 - y0 + g * y1) / l, (y3 - y0 + k * y3) / h, y0, g / l, k / h, 1];
};
const css3 = (m) => `matrix3d(${[m[0], m[3], 0, m[6], m[1], m[4], 0, m[7], 0, 0, 1, 0, m[2], m[5], 0, m[8]].map((v) => +v.toFixed(7)).join()})`;
const point = (m, x, y) => { const w = m[6] * x + m[7] * y + m[8]; return [(m[0] * x + m[1] * y + m[2]) / w, (m[3] * x + m[4] * y + m[5]) / w]; };
const mix = (a, b, p) => a + (b - a) * p, borne = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x));

const SCENES = {"play":{"image":"jeu","q":[[886.6,129.2],[1523.8,80.2],[1521.5,468.3],[886.6,451]],"bord":1566,"serre":[405,880]},"work":{"image":"pro2","q":[[583.1,228],[838.9,290.9],[847.4,553.4],[600.7,624.8]],"bord":1525,"serre":[560,900]}};
const TEINTE = { play: 'spectre', work: 'glacier' };
const calme = matchMedia('(prefers-reduced-motion: reduce)'), nuit = matchMedia('(prefers-color-scheme: dark)');
const doigt = () => innerWidth < 900;
const modeDe = () => $('.s-voies [aria-current]').dataset.mode;
let mode = modeDe();

/* ---- La photo ---- */
const photo = {
  mesure() {
    this.el = $('.s-photo'); this.plan = $('.ph-plan', this.el); this.ecran = $('.ph-ecr', this.el); this.devant = $('.ph-dv', this.el); this.texte = $('.s-dt', this.el);
    this.l = this.el.clientWidth; this.h = this.el.clientHeight;
    this.ecran.style.transform = css3(versQuad(1920, 1080, SCENES[mode].q));
  },
  /** Le cadrage au repos : debout, la photo va sous le texte ; en large, elle remplit et se cale à droite. */
  repos() {
    const { l: W, h: H } = this, debout = doigt() && W < H, [x, large] = SCENES[mode].serre, bord = SCENES[mode].bord;
    $('.s-fixe').classList.toggle('debout', debout);
    const t = debout ? this.texte.offsetHeight : 0, s = debout ? Math.min(W / large, (H - 64 - t - 44) / 900) : Math.max(W / 1600, (H - 64) / 900), y = debout ? 64 + Math.max(0, H - 64 - 900 * s - t - 22) * .3 : 64;
    this.texte.style.top = debout ? y + 900 * s + 22 + 'px' : '';
    return [s, 0, debout ? borne(W / 2 - (x + large / 2) * s, W - 1600 * s, 0) : borne(W - bord * s, W - 1600 * s, 0), 0, s, y, 0, 0, 1];
  },
  // p = 1 : l'écran de la photo recouvre la fenêtre, comme l'image à la fin de la plongée ; p = 0 : la photo est en place
  pose(p) {
    const R = this.repos(), { l: W, h: H } = this, q0 = SCENES[mode].q, k = Math.max(W / 1920, H / 1080), a = (W - 1920 * k) / 2, b = (H - 1080 * k) / 2;
    const f = [[a, b], [W - a, b], [W - a, H - b], [a, H - b]], d = q0.map(([x, y]) => point(R, x, y)), r = 1920 * k / (d[1][0] - d[0][0]), q = r > 1.02 ? (r ** p - 1) / (r - 1) : p;
    const T = p <= 0 ? R : mul(versQuad(1, 1, d.map((c, i) => [mix(c[0], f[i][0], q), mix(c[1], f[i][1], q)])), inv(versQuad(1, 1, q0)));
    this.plan.style.transform = css3(T);
    this.ecran.style.opacity = borne(p * 9);
    if (this.devant) { this.devant.style.opacity = p > 0 ? 1 : 0; this.devant.style.setProperty('--e', (borne((.96 - p) / .3) * 170 - 30).toFixed(1) + '%'); }
  },
  /** Les images de la photo ne partent qu'au premier geste, ou une fois la page tranquille. */
  charge() { for (const i of $$('[data-src]', this.el)) { if (i.dataset.srcset) i.srcset = i.dataset.srcset; i.src = i.dataset.src; delete i.dataset.src; delete i.dataset.srcset; i.decode?.().catch(() => {}); } },   // décodées d'avance : la première image de la photo ne fait pas attendre le défilement
};

/* ---- Le bloc ---- */
const scene = $('.s-scene');
/** Sous le texte au téléphone, à sa droite en large. Fenêtre basse : le bloc rapetisse plutôt que de passer sous les boutons. */
const place = () => {
  const l = scene.clientWidth, h = scene.clientHeight;
  if (!doigt()) return { x: l * .735, y: h * .5, side: Math.min(l * .38, h * .6) };
  const heros = $('.s-hero').getBoundingClientRect(), bas = $('.s-prend').getBoundingClientRect().bottom - heros.top;
  const side = Math.min(l * .62, h * .34, Math.max(96, (h - 70 - bas) / 1.06));
  return { x: l / 2, y: Math.max(h - side * .56 - 62, bas + side / 2 + 8), side };
};
const image = () => `/assets/img/${SCENES[mode].image}${Math.max(scene.clientWidth, scene.clientHeight * 16 / 9) * Math.min(devicePixelRatio, 1.5) > 1400 ? '' : '-1200'}.webp`;
const petites = place().side * Math.min(devicePixelRatio, 1.5) < 500;   // docs/plongee.md, « Quelle taille »
const bloc = new BlockView(scene, { place: place(), tint: TEINTE[mode], dark: nuit.matches, veil: .85, url: (n) => n.startsWith('textures/') ? `/assets/bloc/${petites ? 480 : 960}/${n.slice(9)}.webp` : `/assets/bloc/${n.replace(/^images\//, '')}.webp` });
bloc.picture(image());
// L'inclinaison du site : 8° au plus, contre 9 dans l'app.
if (matchMedia('(hover: hover)').matches) {
  const v = $('.s-visite'), penche = (x, y) => borne((x) * 1.5, -1, 1) * y * 8 / 9;
  v.addEventListener('pointermove', (e) => { if (e.pointerType === 'touch') return; const p = place(), r = scene.getBoundingClientRect(); bloc.block.lean(penche((e.clientX - r.left - p.x) / r.width, 1), penche((e.clientY - r.top - p.y) / r.height, .7)); }, { passive: true });
  v.addEventListener('pointerleave', () => bloc.block.lean(0, 0));
}
nuit.addEventListener('change', () => bloc.block.setDark(nuit.matches));

/* ---- Le défilement : le trait, la plongée, puis la photo ---- */
const sym = (x) => curve(V.close.curve, x);
let etape = '', entre = 0;
function defile() {
  const fixe = $('.s-fixe'), h = fixe.clientHeight, y = scrollY - $('.s-visite').offsetTop, c = calme.matches;
  const feu = borne((y - h * .05) / (h * .32)), ouv = borne((y - h * .32) / (h * .95)), recul = borne((y - h * 1.36) / (h * 1.15)), dans = y > h * 1.31;
  if (y > h * 3.9) return;   // la page a dépassé la visite : plus rien à dessiner
  if (y > 0) photo.charge();
  if (!dans && !entre) { bloc.block.setPlace(place()); bloc.block.pose(feu, c ? +(ouv > .5) : ouv); }
  scene.style.opacity = dans ? 0 : 1;
  photo.el.style.visibility = dans ? 'visible' : 'hidden';
  const heros = $('.s-hero'), v = borne(1.35 - y / (h * .26));
  heros.style.opacity = v; heros.inert = v < .05;
  if (dans) photo.pose(c ? 0 : 1 - sym(recul));
  const n = !dans ? 'bloc' : c || recul > .8 ? 'photo' : 'recul';
  if (n !== etape) { etape = n; fixe.dataset.etape = n; photo.texte.inert = n !== 'photo'; }
}
const mesure = () => { photo.mesure(); defile(); };
addEventListener('scroll', defile, { passive: true });   // les événements de défilement arrivent juste avant l'image : tout part dans la même
new ResizeObserver(mesure).observe(scene);
addEventListener('load', () => setTimeout(() => photo.charge(), 1500), { once: true });

/* ---- Le stylet : un trait d'exemple, puis celui du visiteur ---- */
function stylet() {
  const c = $('.s-stylo'); if (!c) return;
  const g = c.getContext('2d'), L = c.width, H = c.height; let p = null;
  const trait = (x, y, r) => { g.strokeStyle = getComputedStyle(c).color; g.lineCap = 'round'; g.lineWidth = r; g.beginPath(); g.moveTo(p.x, p.y); g.lineTo(x, y); g.stroke(); p = { x, y, r }; };
  const exemple = () => { g.clearRect(0, 0, L, H); p = { x: 40, y: H * .7 }; for (let i = 1; i <= 150; i++) { const u = i / 150; trait(40 + u * (L - 90), H * .52 + Math.sin(u * 9.5) * 58 * (1 - u * .45), 1.5 + 13 * Math.abs(Math.sin(u * 4.75)) ** 1.6); } p = null; };
  exemple(); nuit.addEventListener('change', exemple);
  const ou = (e) => { const r = c.getBoundingClientRect(); return [(e.clientX - r.left) * L / r.width, (e.clientY - r.top) * H / r.height]; };
  c.onpointerdown = (e) => { if (e.pointerType === 'touch') return; c.setPointerCapture(e.pointerId); const [x, y] = ou(e); p = { x, y, r: 3 }; };
  c.onpointermove = (e) => { if (!p) return; const [x, y] = ou(e), d = Math.hypot(x - p.x, y - p.y), v = e.pointerType === 'pen' ? 1 + e.pressure * 16 : Math.max(1.5, 12 - d * .5); trait(x, y, (p.r || 3) * .75 + v * .25); };
  c.onpointerup = c.onpointercancel = () => { p = null; };
}

/* ---- Une place d'invité, une question ---- */
function assied(b) {
  const pro = b.closest('.pro');
  if (!pro) { b.setAttribute('aria-pressed', b.getAttribute('aria-pressed') !== 'true'); return; }
  const lis = (x) => +x.className[1], e = (lis(b) + 1) % 3;
  if (e === 2) for (const x of $$('.e2', pro)) x.className = 'e1';   // une seule personne a la main
  b.className = 'e' + e;
}
function question(b) {
  if (b.getAttribute('aria-expanded') === 'true') return;
  for (const x of $$('.s-items button')) { const on = x === b; if ((x.getAttribute('aria-expanded') === 'true') === on) continue; x.setAttribute('aria-expanded', on); x.parentNode.classList.toggle('la', on); expand(x.nextElementSibling, on); }
  for (const s of $$('[data-chemin]')) s.toggleAttribute('hidden', s.dataset.chemin !== b.dataset.item);
}

/* ---- Passer de Jouer à Travailler sans quitter la page : l'autre page est lue, puis posée à la place ---- */
const lues = new Map();
const lis = (href) => { if (!lues.has(href)) lues.set(href, fetch(href).then((r) => { if (!r.ok) throw Error(r.status); return r.text(); }).then((t) => new DOMParser().parseFromString(t, 'text/html'))); return lues.get(href); };
let tour = 0;
async function change(href, garde, ancre) {
  const n = ++tour; let d;
  try { d = await lis(href); } catch { location.href = href + (ancre || ''); return; }
  if (n !== tour) return;
  if (garde) history.pushState(null, '', href + (ancre || ''));
  const focus = document.activeElement?.dataset?.mode;
  document.title = d.title; document.documentElement.dataset.tint = d.documentElement.dataset.tint;
  for (const s of ['.sprite', '.s-haut', '.s-hero', '.s-suite', '.s-photo']) $(s).replaceWith(document.importNode($(s, d), true));
  for (const s of ['meta[name=description]', 'link[rel=canonical]', 'link[hreflang=fr]', 'link[hreflang=en]']) $(s).replaceWith(document.importNode($(s, d), true));
  $('#soir')?.closest('svg').remove(); const soir = $('#soir', d); if (soir) document.body.append(document.importNode(soir.closest('svg'), true));
  mode = modeDe(); etape = ''; telephone(); stylet();
  if (focus) $(`.s-voies [data-mode=${focus}]`)?.focus({ preventScroll: true });
  const y = scrollY, p = place();
  bloc.block.setLook('block', TEINTE[mode]); bloc.picture(image());
  photo.mesure(); if (y > 0) photo.charge();
  if (y < innerHeight * .4 && !calme.matches) { entre++; bloc.block.setPlace({ ...p, side: p.side * .95 }); bloc.block.moveTo(p, 420); setTimeout(() => { entre--; defile(); }, 440); }
  defile();
  if (ancre) $(ancre)?.scrollIntoView();
}
addEventListener('popstate', () => { if (!$(`.s-voies [aria-current][href="${location.pathname}"]`) && $(`.s-voies [href="${location.pathname}"]`)) change(location.pathname, false); });
// L'autre page se lit d'avance dès qu'on approche du choix.
addEventListener('pointerover', (e) => { const a = e.target.closest?.('.s-voies a:not([aria-current])'); if (a) lis(a.pathname).catch(() => lues.delete(a.pathname)); }, { passive: true });

/** Sur un téléphone, une tablette ou une télé, un .exe ou un .dmg ne sert à rien : les boutons mènent à la page Télécharger. */
function telephone() { if (/Android|iPhone|iPad|Web0S/.test(navigator.userAgent) || (/Mac/.test(navigator.userAgent) && navigator.maxTouchPoints > 1)) for (const a of $$('[data-fichier]')) a.href = a.dataset.fichier; }

addEventListener('click', (e) => {
  const b = e.target.closest('button,a'); if (!b) return;
  if (b.dataset.place) return assied(b);
  if (b.dataset.item) return question(b);
  if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button) return;
  if (b.matches('.s-voies a')) { e.preventDefault(); if (!b.hasAttribute('aria-current')) change(b.pathname, true); return; }
  // « Travailler » dans le haut de page : l'autre mode, à ses usages
  if (b.matches('#menu a') && b.hash && b.pathname !== location.pathname && $(`.s-voies [href="${b.pathname}"]`)) { e.preventDefault(); menu(false); change(b.pathname, true, b.hash); }
});
telephone(); stylet(); mesure();
