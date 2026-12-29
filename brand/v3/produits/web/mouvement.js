// Produit par brand/v3/tools/generer.mjs depuis brand/v3/source : ne pas retoucher à la main. (source/web/mouvement.mjs)
// Mouvement de l'interface 0.90 pour les pages (Admin, client web, app Windows,
// installateurs, relais, site) : docs/mouvement.md. Un menu naît de la commande
// qui l'ouvre : un front de lumière à 45°, parallèle à la coupe du symbole,
// traverse la surface et révèle chaque élément à son passage.
//
//   open(el, { from, chamfer, items, duration })   révèle el depuis la commande `from`
//   close(el, { to, chamfer })   → Promise ; el n'est ni caché ni retiré, à l'appelant de le faire
//   swap(el, render, { direction, items })   change le contenu (1 : plus loin, -1 : retour)
//   expand(el, open)   déplie ou replie en hauteur (attribut hidden)
//   marker(group, el)   fait glisser le repère de sélection sous el
//   cascade(items, { direction, shift, delay })   fait entrer une liste seule
//
// Couleurs du trait : --kn-beam et --kn-sheath (kybernow.css). Une surface avec
// un flou d'arrière-plan doit le couper pendant un front (`[data-kn-front]`) :
// les navigateurs ne le découpent pas.
//
// Le calcul (première partie) est le même que kybernow_rules::motion, essayé
// sur les mêmes relevés de la maquette ; il ne touche pas au document.

/** Durées, distances et courbes (source/jetons.json, « motion »). */
export const V = {
 "open": {
  "min": 250,
  "perPoint": 0.11,
  "max": 420,
  "curve": [0.2, 0.9, 0.1, 1],
  "startAlone": 44,
  "startMin": 36,
  "startShare": 0.55,
  "items": {
   "duration": 260,
   "delayShare": 0.42,
   "shift": 7,
   "maxCount": 40,
   "curve": [0.2, 0.9, 0.1, 1]
  }
 },
 "close": {
  "duration": 170,
  "curve": [0.6, 0, 0.2, 1],
  "endShare": 0.6
 },
 "swap": {
  "duration": 260,
  "curve": [0.2, 0.9, 0.1, 1],
  "leaveDuration": 90,
  "leaveShift": 18,
  "sizeThreshold": 1,
  "enterDelay": 12,
  "enterShift": 10
 },
 "expand": {
  "open": 260,
  "openCurve": [0.2, 0.9, 0.1, 1],
  "close": 170,
  "closeCurve": [0.6, 0, 0.2, 1],
  "enterDelay": 40
 },
 "marker": {
  "duration": 240,
  "curve": [0.2, 0.9, 0.1, 1]
 },
 "cascade": {
  "duration": 240,
  "curve": [0.2, 0.9, 0.1, 1],
  "step": 22,
  "maxDelay": 220,
  "shift": 14,
  "maxCount": 24
 },
 "reduced": {
  "open": 120,
  "close": 90
 },
 "front": {
  "thickness": 2,
  "inset": 1,
  "glow": [
   {
    "blur": 10,
    "spread": 1,
    "alpha": 1
   },
   {
    "blur": 34,
    "spread": 4,
    "alpha": 0.45
   }
  ],
  "fadeFrom": 0.5
 },
 "block": {
  "beam": 360,
  "open": 690,
  "close": 640,
  "closeMinShare": 0.3,
  "beamOff": 360,
  "reducedBeam": 0,
  "reducedOpen": 220,
  "reducedClose": 200,
  "wake": 700,
  "crossfade": 420,
  "curves": {
   "beam": [0.3, 0, 0.5, 1],
   "open": [0.5, 0.04, 0.36, 1],
   "close": [0.35, 0, 0.2, 1],
   "beamOff": [0.2, 0.9, 0.1, 1]
  }
 },
 "steps": {
  "loop": 1600,
  "pass": 0.82,
  "curve": [0.45, 0, 0.55, 1],
  "next": 240,
  "beam": 260,
  "firstBeam": 200,
  "end": 120,
  "hold": 180,
  "slow": 8000,
  "note": 300
 },
 "component": {
  "hover": 200,
  "enter": 320
 }
};

// ── Calcul ──────────────────────────────────────────────────────────────────

/** Une courbe [x1, y1, x2, y2], comme cubic-bezier() : l'avancement pour une part x du temps. */
export function curve([x1, y1, x2, y2], x) {
  if (x <= 0) return 0;
  if (x >= 1) return 1;
  const axis = (a, b, t) => 3 * (1 - t) * (1 - t) * t * a + 3 * (1 - t) * t * t * b + t * t * t;
  let lo = 0, hi = 1;
  for (let i = 0; i < 40; i++) { const m = (lo + hi) / 2; axis(x1, x2, m) < x ? (lo = m) : (hi = m); }
  return axis(y1, y2, (lo + hi) / 2);
}

const clamp = (v, a, b) => Math.max(a, Math.min(b, v));

/** D'où part le front : { fromEnd (du bas droite), start }. `command` : { x, y, width, height } dans la surface. */
export function origin(width, height, command) {
  if (!command) return { fromEnd: false, start: V.open.startAlone };
  const x = clamp(command.x + command.width / 2, 0, width), y = clamp(command.y + command.height / 2, 0, height);
  const fromEnd = (x + y) / (width + height) > 0.5;
  return { fromEnd, start: Math.max(V.open.startMin, (fromEnd ? width + height - x - y : x + y) * V.open.startShare) };
}
const full = (width, height, chamfer, fromEnd) => width + height - (fromEnd ? 0 : chamfer);

/** Le plan d'une ouverture ; `resume` : { distance, fromEnd } d'un geste interrompu. */
export function planOpen({ width, height, chamfer = 0, command, resume, duration }) {
  const { fromEnd, start } = resume ? { fromEnd: resume.fromEnd, start: resume.distance } : origin(width, height, command);
  return { width, height, chamfer, fromEnd, start, end: full(width, height, chamfer, fromEnd), curve: V.open.curve,
    duration: duration ?? Math.min(V.open.max, V.open.min + (width + height) * V.open.perPoint) };
}
/** Le plan d'une fermeture. */
export function planClose({ width, height, chamfer = 0, command, resume }) {
  const o = origin(width, height, command), fromEnd = resume ? resume.fromEnd : o.fromEnd;
  return { width, height, chamfer, fromEnd, start: resume ? resume.distance : full(width, height, chamfer, fromEnd), end: o.start * V.close.endShare, curve: V.close.curve, duration: V.close.duration };
}
/** L'arrivée d'un élément au passage du front : { delay, duration, shift }. */
export function planItem(plan, { x, y, width, height }) {
  const sum = plan.width + plan.height, ahead = plan.fromEnd ? sum - x - y - width - height : x + y;
  return { delay: Math.max(0, ahead / sum) * plan.duration * V.open.items.delayShare, duration: V.open.items.duration, shift: plan.fromEnd ? V.open.items.shift : -V.open.items.shift };
}
/** Le retard du i-ième élément d'une cascade. */
export const cascadeDelay = (i, delay = 0) => delay + Math.min(i * V.cascade.step, V.cascade.maxDelay);
/** La découpe pour une distance écrite en CSS (« 120px » ou une variable). */
export const clip = (fromEnd, chamfer, d) => fromEnd
  ? `polygon(100% calc(100% - ${chamfer}px),100% calc(100% - ${d}),calc(100% - ${d}) 100%,calc(100% - ${chamfer}px) 100%)`
  : `polygon(0 0,${d} 0,0 ${d})`;

// ── Page ────────────────────────────────────────────────────────────────────

const bezier = (c) => `cubic-bezier(${c.join()})`;
const live = new WeakMap(), expanding = new WeakMap(), spot = new WeakMap();
let ready = false, calm;

const STYLE = `.kn-front{position:absolute;inset:0;overflow:clip;pointer-events:none;z-index:9;border-radius:inherit}
.kn-front::before{content:'';position:absolute;left:0;top:0;width:3200px;height:${V.front.thickness}px;margin:${-V.front.thickness / 2}px 0 0 -1600px;background:var(--kn-beam,#F4F1FF);box-shadow:${V.front.glow.map((g) => `0 0 ${g.blur}px ${g.spread}px ${g.alpha === 1 ? "var(--kn-sheath,#6D5BFF)" : `color-mix(in srgb,var(--kn-sheath,#6D5BFF) ${g.alpha * 100}%,transparent)`}`).join()}}
.kn-front.start::before{transform:translate(calc(var(--kn-d)/2 - ${V.front.inset}px),calc(var(--kn-d)/2 - ${V.front.inset}px)) rotate(-45deg)}
.kn-front.end::before{left:100%;top:100%;transform:translate(calc(var(--kn-d)/-2 + ${V.front.inset}px),calc(var(--kn-d)/-2 + ${V.front.inset}px)) rotate(-45deg)}
.kn-ghost{position:absolute;inset:0;pointer-events:none;overflow:clip}
.kn-group{position:relative;isolation:isolate}.kn-marker{position:absolute;z-index:-1;left:0;top:0;pointer-events:none;border-radius:inherit}`;

/** Pose la feuille de styles et la propriété animée, une fois. `nonce` : pour un navigateur sans feuille adoptée, sous une CSP qui l'exige. */
export function setup(nonce) {
  if (ready) return;
  ready = true;
  calm = matchMedia("(prefers-reduced-motion:reduce)");
  try { CSS.registerProperty({ name: "--kn-d", syntax: "<length>", inherits: true, initialValue: "0px" }); } catch { /* déjà posée */ }
  // Une feuille adoptée passe une CSP « style-src 'self' » ; un <style> écrit par la page, non.
  try { const s = new CSSStyleSheet(); s.replaceSync(STYLE); document.adoptedStyleSheets = [...document.adoptedStyleSheets, s]; return; } catch { /* navigateur sans feuille adoptée */ }
  const s = document.createElement("style");
  if (nonce) s.nonce = nonce;
  s.textContent = STYLE;
  document.head.append(s);
}
/** « Animations réduites » est demandé par le système. */
export const isCalm = () => { setup(); return calm.matches; };

const visible = (e) => e && e.getClientRects().length > 0;
const pick = (el, s) => [...(typeof s === "string" ? el.querySelectorAll(s) : s || el.children)].filter((e) => visible(e) && !e.matches(".kn-front,.kn-marker,.kn-ghost")).slice(0, V.open.items.maxCount);
const done = (anims, after) => Promise.all(anims.map((a) => a.finished)).then(after, () => {});

/** Arrête le geste en cours et rend de quoi repartir d'où il est. */
function stop(el) {
  const v = live.get(el);
  if (!v) return null;
  const distance = parseFloat(getComputedStyle(el).getPropertyValue("--kn-d")) || 0;
  v.anims.forEach((a) => a.cancel());
  v.front?.remove();
  el.style.clipPath = v.clip;
  delete el.dataset.knFront;
  live.delete(el);
  return { distance, fromEnd: v.fromEnd };
}

/** La commande (élément ou rectangle de la fenêtre) dans le repère de la surface, à son échelle. */
function within(el, from) {
  if (!from) return undefined;
  const a = el.getBoundingClientRect(), b = from.getBoundingClientRect ? from.getBoundingClientRect() : from, k = a.width / el.offsetWidth || 1;
  return { x: (b.left - a.left) / k, y: (b.top - a.top) / k, width: (b.right - b.left) / k, height: (b.bottom - b.top) / k };
}
const travel = (el, plan) => el.animate({ "--kn-d": [plan.start + "px", plan.end + "px"] }, { duration: plan.duration, easing: bezier(plan.curve), fill: "both" });

export function open(el, { from, chamfer = 0, items, duration } = {}) {
  setup();
  const resume = stop(el), width = el.offsetWidth, height = el.offsetHeight;
  if (!width) return Promise.resolve();
  if (calm.matches) return el.animate({ opacity: [0, 1] }, { duration: V.reduced.open }).finished.catch(() => {});
  const plan = planOpen({ width, height, chamfer, command: within(el, from), resume, duration }), previous = el.style.clipPath;
  const front = document.createElement("i");
  front.className = "kn-front " + (plan.fromEnd ? "end" : "start");
  front.setAttribute("aria-hidden", "true");
  el.append(front);
  el.dataset.knFront = "";
  el.style.clipPath = clip(plan.fromEnd, chamfer, "var(--kn-d)");
  const anims = [travel(el, plan), front.animate({ opacity: [1, 1, 0] }, { duration: plan.duration, fill: "both" })];
  if (!resume) {
    const R = el.getBoundingClientRect(), k = R.width / width || 1;
    for (const e of pick(el, items)) {
      const r = e.getBoundingClientRect(), i = planItem(plan, { x: (r.left - R.left) / k, y: (r.top - R.top) / k, width: r.width / k, height: r.height / k });
      anims.push(e.animate({ opacity: [0, 1], translate: [`${i.shift}px ${i.shift}px`, "0px 0px"] }, { duration: i.duration, delay: i.delay, easing: bezier(V.open.items.curve), fill: "backwards" }));
    }
  }
  const v = { anims, front, fromEnd: plan.fromEnd, clip: previous };
  live.set(el, v);
  return done(anims, () => { if (live.get(el) === v) stop(el); });
}

export function close(el, { to, chamfer = 0 } = {}) {
  setup();
  const resume = stop(el), width = el.offsetWidth, height = el.offsetHeight;
  if (!width) return Promise.resolve();
  if (calm.matches) return el.animate({ opacity: [1, 0] }, { duration: V.reduced.close, fill: "forwards" }).finished.then((a) => { setTimeout(() => a.cancel(), 40); }, () => {});
  const plan = planClose({ width, height, chamfer, command: within(el, to), resume }), previous = el.style.clipPath;
  el.dataset.knFront = "";
  el.style.clipPath = clip(plan.fromEnd, chamfer, "var(--kn-d)");
  const anims = [travel(el, plan), el.animate({ opacity: [1, 1, 0] }, { duration: plan.duration, fill: "both" })], v = { anims, fromEnd: plan.fromEnd, clip: previous };
  live.set(el, v);
  // Deux images de sursis : l'appelant cache la surface avant qu'elle ne reprenne sa forme.
  return done(anims, () => { requestAnimationFrame(() => requestAnimationFrame(() => { if (live.get(el) === v) stop(el); })); });
}

export function cascade(list, { direction = 1, shift = V.cascade.shift, delay = 0 } = {}) {
  setup();
  if (calm.matches) return;
  [...list].filter(visible).slice(0, V.cascade.maxCount).forEach((e, i) => e.animate({ opacity: [0, 1], translate: [`${shift * direction}px 0px`, "0px 0px"] },
    { duration: V.cascade.duration, delay: cascadeDelay(i, delay), easing: bezier(V.cascade.curve), fill: "backwards" }));
}

export function swap(el, render, { direction = 1, items } = {}) {
  setup();
  if (calm.matches) { render(); return; }
  stop(el);
  const h0 = el.offsetHeight, w0 = el.offsetWidth, ghost = document.createElement("div");
  ghost.className = "kn-ghost";
  ghost.inert = true;
  ghost.setAttribute("aria-hidden", "true");
  for (const n of el.childNodes) ghost.append(n.cloneNode(true));
  ghost.querySelectorAll("[id]").forEach((n) => n.removeAttribute("id"));
  // Le clone d'une toile est vide : son image se copie.
  const drawn = el.querySelectorAll("canvas");
  ghost.querySelectorAll("canvas").forEach((c, i) => { if (drawn[i].width && drawn[i].height) c.getContext("2d")?.drawImage(drawn[i], 0, 0); });
  render();
  const h1 = el.offsetHeight, w1 = el.offsetWidth, incoming = pick(el, items);
  el.append(ghost);
  const gone = () => ghost.remove();
  ghost.animate({ opacity: [1, 0], translate: ["0px 0px", `${-V.swap.leaveShift * direction}px 0px`] }, { duration: V.swap.leaveDuration, easing: "linear", fill: "forwards" }).finished.then(gone, gone);
  if (Math.abs(h1 - h0) > V.swap.sizeThreshold || Math.abs(w1 - w0) > V.swap.sizeThreshold)
    el.animate({ height: [h0 + "px", h1 + "px"], width: [w0 + "px", w1 + "px"] }, { duration: V.swap.duration, easing: bezier(V.swap.curve) });
  cascade(incoming, { direction, delay: V.swap.enterDelay, shift: V.swap.enterShift });
}

export function expand(el, on) {
  setup();
  const running = expanding.get(el), now = el.hidden ? 0 : el.offsetHeight;
  if (running) { expanding.delete(el); running.cancel(); }
  if (on) el.hidden = false;
  const h = el.offsetHeight, from = running ? now : on ? 0 : h;
  if (calm.matches) { el.hidden = !on; return Promise.resolve(); }
  const a = el.animate({ height: [from + "px", (on ? h : 0) + "px"], opacity: [h ? from / h : 0, on ? 1 : 0], overflow: ["clip", "clip"] },
    { duration: on ? V.expand.open : V.expand.close, easing: bezier(on ? V.expand.openCurve : V.expand.closeCurve) });
  expanding.set(el, a);
  if (on && !running) cascade(el.children, { shift: 0, delay: V.expand.enterDelay });
  return a.finished.then(() => { if (expanding.get(el) === a) expanding.delete(el); if (!on) el.hidden = true; }, () => {});
}

/**
 * La place de `el` dans `group`. Au point près, comme sur le verre des commandes ; `exact` : à la fraction de point, pour
 * que le repère couvre le choix au pixel aux échelles 125 et 150 %. Pendant une entrée animée, la place vue à l'écran
 * bouge : celle de la mise en page fait foi.
 */
function inside(group, el, exact) {
  const flat = [el.offsetLeft, el.offsetTop, el.offsetWidth, el.offsetHeight];
  if (!exact) return flat;
  const g = group.getBoundingClientRect(), e = el.getBoundingClientRect(), wide = group.offsetWidth;
  // Une page agrandie ; un écart d'un demi-point n'est que l'arrondi d'`offsetWidth`.
  const k = Math.abs(g.width - wide) <= 0.51 ? 1 : g.width / wide || 1;
  const seen = [(e.left - g.left) / k - group.clientLeft + group.scrollLeft, (e.top - g.top) / k - group.clientTop + group.scrollTop, e.width / k, e.height / k];
  return seen.some((v, i) => Math.abs(v - flat[i]) >= 1) ? flat : seen;
}
export function marker(group, el, exact = false) {
  setup();
  group.classList.add("kn-group");
  let m = group.querySelector(":scope>.kn-marker");
  const fresh = !m;
  if (fresh) { m = document.createElement("i"); m.className = "kn-marker"; m.setAttribute("aria-hidden", "true"); group.prepend(m); }
  const from = spot.get(m), to = inside(group, el, exact);
  spot.set(m, to);
  // Posé par la mise en page, pas par `translate` : le navigateur l'arrondit au même pixel que le choix, à toute échelle
  // et où que la page défile.
  Object.assign(m.style, { left: to[0] + "px", top: to[1] + "px", width: to[2] + "px", height: to[3] + "px" });
  if (!fresh && from && !calm.matches && from.some((v, i) => v !== to[i]))
    m.animate({ translate: [`${from[0] - to[0]}px ${from[1] - to[1]}px`, "0px 0px"], width: [from[2] + "px", to[2] + "px"], height: [from[3] + "px", to[3] + "px"] }, { duration: V.marker.duration, easing: bezier(V.marker.curve) });
}
