// Le bloc de cristal et la plongée pour les pages (Admin, client web, app
// Windows, installateurs, site) : docs/plongee.md.
//
//   const vue = new BlockView(element, { place: { x, y, side }, tint, dark, url: (nom) => adresse });
//   await vue.ready;
//   vue.picture(image)            la dernière image de l'ordinateur (adresse, <img>, ImageBitmap, <video>, ou null)
//   vue.block.step(2, 3)          l'étape 2 sur 3 d'une connexion est en cours (etapes.js dit laquelle)
//   vue.block.open()              entrer ; repart de là où en est le bloc
//   vue.block.videoReady()        la vidéo est à l'écran, sous la surface
//   vue.block.close(place)        sortir, ou annuler
//   vue.onphase = (phase) => …    rest, lighting, waiting, opening, inside, handing, gone, closing, dimming
//
// Deux parties. `Block` est le calcul : la même machine que
// kybernow_rules::block, éprouvée sur les mêmes scénarios, et sans accès au
// document. `BlockView` dessine en WebGL 2 avec le programme commun à toutes
// les plateformes ; rien ne tourne quand rien ne bouge.
import { V, STELE, STARTUP, DIVE, GROUND, PROGRAMS } from "./valeurs.mjs";
import { curve } from "./mouvement.mjs";
import { light } from "./etapes.mjs";

// ── Calcul ──────────────────────────────────────────────────────────────────

const DRAWN = 0.965, DENSITY_MAX = 1.5, WIDTH_MAX = 1920, FOLLOW = 0.12, STEP_MAX = 100, SLOW = 16, SLOW_RUN = 3, WARM_UP = 5, TIRED_MAX = 3;
/** Côté des vignettes, en points : jusque-là, toujours l'image fixe. */
export const THUMBNAIL = 96;
const LINEAR = [0, 0, 1, 1], EASE_OUT = [0, 0, 0.58, 1], { beam: BEAM, open: SPLIT, close: JOIN, beamOff: OUT } = V.block.curves, SYM = V.close.curve;
const clamp = (v, a, b) => Math.max(a, Math.min(b, v)), mix = (a, b, p) => a + (b - a) * p;
const smooth = (a, b, x) => { const t = clamp((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); };

class Value {
  constructor(v) { this.set(v); }
  set(v) { Object.assign(this, { now: v, from: v, to: v, clock: 0, duration: 0, curve: LINEAR }); }
  go(to, duration, c, delay = 0) {
    if ((duration <= 0 && delay <= 0) || this.now === to) this.set(to);
    else Object.assign(this, { from: this.now, to, clock: -delay, duration, curve: c });
  }
  get moving() { return this.now !== this.to; }
  tick(dt) {
    if (!this.moving) return;
    this.clock += dt;
    if (this.clock >= this.duration) this.set(this.to);
    else if (this.clock > 0) this.now = mix(this.from, this.to, curve(this.curve, this.clock / this.duration));
  }
}

/** Une image de proportions `ratio` au centre de `area` : elle la remplit (`fill`), ou y tient entière. */
function fitted(ratio, area, fill) {
  const wider = area.width / area.height > ratio, width = wider === fill ? area.width : area.height * ratio, height = wider === fill ? area.width / ratio : area.height;
  return { x: area.x + (area.width - width) / 2, y: area.y + (area.height - height) / 2, width, height };
}

/** L'opacité de l'accueil et sa descente restante, en points, à `ms` de la première image de l'app. */
export function homeAt(first, ms) {
  const [a, b] = STARTUP[first ? "first" : "normal"].home, p = curve(OUT, (ms - a) / (b - a));
  return { opacity: p, shift: STARTUP.normal.homeShift * (1 - p) };
}

/** Un écran en plus (docs/ecran-en-plus.md) : le bloc à cheval sur le bord par où l'image entre, et le temps d'y aller. */
export const EDGE_MOVE = V.block.beam;
export function edgePlace(edge, width, height) {
  return { x: edge === "left" ? 0 : width, y: height / 2, side: Math.min(width * 0.52, height * 0.62) };
}

/** L'état du bloc. Longueurs en points, temps en millisecondes. Un appel reprend toujours les valeurs du moment. */
export class Block {
  /** @param place { x, y, side } : centre et côté du bloc (hauteur, pour une stèle). */
  constructor({ shape = "block", tint = "spectre", dark = true, place }) {
    Object.assign(this, { shape, tint, dark, reduced: false, fixed: false, veil: 1, pictures: false, still: false, thumbnail: place.side <= THUMBNAIL, tired: false, tiredRuns: 0, slow: 0, warm: WARM_UP, dropping: false, told: false, width: 0, height: 0, scale: 1, density: 1,
      color: [...DIVE[tint]], leanNow: [0, 0], leanTo: [0, 0], size: null, stage: null, video: false, phase: "rest", landing: null, beamOffAt: null, connecting: false, retried: false, asked: null, launch: false, drawn: false, capture: false, last: null, stalled: false, veiled: false });
    const v = this.v = {};
    for (const [k, x] of Object.entries({ x: place.x, y: place.y, side: place.side, beam: 0, opening: 0, alive: 1, part: 1, behind: 1, fade: 0, cover: 1, glow: 0 })) v[k] = new Value(x);
  }
  get place() { return { x: this.v.x.now, y: this.v.y.now, side: this.v.side.now }; }

  // Décor
  setSurface(width, height, scale) { Object.assign(this, { width, height, scale, density: Math.min(scale, DENSITY_MAX, WIDTH_MAX / Math.max(width, 1)) }); }
  setReduced(on) { this.reduced = on; if (on) { this.leanNow = [0, 0]; this.leanTo = [0, 0]; } }
  setDark(dark) { if (dark !== this.dark) { this.dark = dark; this.#dissolve(V.block.crossfade, EASE_OUT); } }
  setLook(shape, tint) {
    if (shape === this.shape && tint === this.tint) return;
    if (shape !== this.shape || this.program === "pictures") { this.color = [...DIVE[tint]]; this.#dissolve(V.block.crossfade, EASE_OUT); }
    this.shape = shape; this.tint = tint;
  }
  setVeil(v) { this.veil = v; }
  /** Installateurs, test du profil Auto : le bloc reste à sa place en s'entrouvrant, en images ; la dernière image n'est qu'entre ses moitiés. */
  setFixed(on) { this.fixed = on; }
  setPictures(on) { if (on !== this.pictures) { this.#dissolve(V.block.crossfade, EASE_OUT); this.pictures = on; } }
  /** Rien ne peut être dessiné : les gestes deviennent des fondus, les phases avancent quand même. */
  setStill(on) { this.still = on; }
  /** De 0, fermé, à 1, entièrement ouvert. */
  get opening() { return this.v.opening.now; }
  get #calm() { return this.reduced || this.still || this.thumbnail; }
  /** Créé en vignette, ou à zéro avant la mise en page : vivant dès qu'on lui donne une vraie taille, et pour de bon. */
  #grow(side) { if (side > THUMBNAIL) this.thumbnail = false; }
  /** Où la session montre la vidéo, qui y tient entière : l'image de la plongée finit exactement là. */
  setStage(area) { this.stage = area ?? null; }
  /** Taille en pixels de l'image de l'ordinateur, [largeur, hauteur], ou null. */
  setPicture(size) {
    if (!["inside", "handing", "gone"].includes(this.phase) && (size || this.size)) this.#dissolve(V.block.crossfade, EASE_OUT);
    this.size = size ?? null;
  }

  // Au repos
  setPlace(p) { this.#grow(p.side); for (const k of ["x", "y", "side"]) this.v[k].set(p[k]); }
  moveTo(p, ms) { this.#grow(p.side); for (const k of ["x", "y", "side"]) this.v[k].go(p[k], this.#calm ? 0 : ms, OUT); }
  setAlive(on) { this.setLife(on ? 1 : 0, V.block.wake); }
  /** À demi éteint (pages d'attente et d'échec) : de 0, éteint, à 1, en ligne, en `ms`, par la courbe de setAlive. */
  setLife(life, ms) { const a = this.v.alive, to = clamp(life, 0, 1); if (!this.drawn) a.set(to); else if (a.to !== to) a.go(to, this.#calm ? 0 : ms, OUT); }
  /** Fixe (`setFixed`) : il s'entrouvre sur la dernière image sans quitter sa place, ou se referme (0). La plongée, elle, s'appelle `open`. */
  ajar(share, ms) { this.v.opening.go(clamp(share, 0, 1), this.#calm ? 0 : ms, OUT); }
  setPart(part, ms) { this.v.part.go(clamp(part, 0, 1), this.#calm ? 0 : ms, OUT); }
  /** Le pointeur sur la surface, ou null s'il en est sorti. Jamais au toucher. */
  pointer(x, y) {
    const c = (v) => clamp(v * 1.5, -1, 1), on = x != null && this.width > 0 && this.height > 0;
    return this.lean(on ? c((x - this.v.x.now) / this.width) : 0, on ? 0.7 * c((y - this.v.y.now) / this.height) : 0);
  }
  /** Faux : rien ne change, inutile de redessiner. */
  lean(x, y, now = false) { if (this.#calm || this.v.opening.now > 0 || (!now && this.leanTo[0] === x && this.leanTo[1] === y)) return false; this.leanTo = [x, y]; if (now) this.leanNow = [x, y]; return true; }

  // La plongée
  /**
   * L'étape `n` sur `of` d'une connexion est en cours, à partir de 1 : le trait s'allume d'une part par étape franchie, et une
   * lueur lente parcourt la coupe, à la même heure que les marques. Jusqu'à open(), qui finit le trait en 120 ms, ou close().
   */
  step(n, of) {
    if (this.phase === "closing") this.asked = [n, of];
    else if (this.phase === "rest" || this.phase === "dimming") {
      this.#retry(); this.phase = "rest";
      this.v.beam.go(Math.min(1, (Math.max(1, n) - 1) / Math.max(1, of)), this.#calm ? 0 : this.connecting ? V.steps.beam : V.steps.firstBeam, OUT); this.connecting = true;
    }
  }
  /** Le trait avance jusqu'à une part de la coupe, à vitesse égale, sans lueur. */
  beam(share, ms) { if (this.phase === "rest" || this.phase === "dimming") { this.#retry(); this.connecting = false; this.phase = "rest"; this.v.beam.go(clamp(share, 0, 1), this.#calm ? 0 : ms, LINEAR); } }
  open() {
    if (!["rest", "closing", "dimming"].includes(this.phase)) return;
    const { beam, opening } = this.v, left = 1 - beam.now;
    this.#retry(); this.leanTo = [0, 0]; this.phase = "lighting";
    // Au bout des étapes, l'image est là : ce qui reste du trait n'attend pas.
    beam.go(1, this.#calm ? V.block.reducedBeam * left : this.connecting || this.asked ? V.steps.end : this.#time("beam") * left, BEAM); this.connecting = false; this.asked = null;
    opening.set(opening.now); this.#advance();
  }
  /** Une connexion commence : le démarrage ne lui éteint plus son trait, et le bloc vivant a une nouvelle chance. */
  #retry() { this.beamOffAt = null; const again = this.retried; this.retried = true; if (!again && this.tired && this.tiredRuns < TIRED_MAX) { this.#dissolve(V.block.crossfade, EASE_OUT); this.tired = false; } }
  /** La vidéo est à l'écran, sous la surface : avant, pendant ou après l'ouverture, retenu jusqu'à close(). */
  videoReady() { this.video = true; this.#advance(); }
  close(to) {
    const v = this.v; this.beamOffAt = null; this.video = false; this.connecting = false; this.retried = false; this.asked = null;
    if (["rest", "closing", "dimming"].includes(this.phase) && v.beam.now === 0 && v.opening.now === 0) { this.phase = "rest"; v.beam.set(0); if (to) this.moveTo(to, V.block.beamOff); return; }
    const back = this.phase === "gone";
    if (this.phase === "handing") v.cover.go(1, V.reduced.close, LINEAR); else v.cover.set(1);
    this.veiled = false; v.behind.set(1); this.landing = to ?? null; v.beam.set(v.beam.now); this.phase = "closing";
    // Rien n'est dessiné pendant la session : la dernière image d'abord, puis son fondu vers le bloc.
    if (this.#calm && back) { v.opening.set(1); this.dropping = true; }
    else if (this.#calm) { if (v.opening.now > 0) this.#dissolve(V.block.reducedClose, JOIN); v.opening.set(0); }
    else v.opening.go(0, this.shape === "stele" ? STELE.motion.close : V.block.close * Math.max(v.opening.now, V.block.closeMinShare), JOIN);
    this.#advance();
  }
  /** Fige le trait et l'ouverture : essais, vitrine des captures. */
  pose(beam, opening) { this.v.beam.set(beam); this.v.opening.set(opening); this.v.cover.set(1); this.phase = opening >= 1 ? "inside" : "rest"; }
  /** Le démarrage : "normal", "first" ou "title". La première image est celle du système, à `from`. */
  startup(kind, from, to) {
    const v = this.v, S = STARTUP[kind];
    this.#grow(to.side); this.setPlace(from); v.alive.set(0); v.beam.set(0); this.veiled = kind === "title"; v.fade.set(0); this.capture = false;
    if (this.#calm) { this.setPlace(to); v.alive.set(kind === "first" ? 0 : 1); v.behind.set(1); return; }
    this.launch = true; v.behind.set(kind === "normal" ? 0 : 1);
    const step = (k, [a, b], x, c = OUT) => v[k].go(x, b - a, c, a), slide = () => { for (const k of ["x", "y", "side"]) step(k, S.move, to[k]); };
    if (kind === "first") slide();
    else if (kind === "title") step("alive", S.wake, 1);
    else { slide(); step("alive", S.wake, 1); step("beam", S.beam, 1, BEAM); step("behind", S.picture, 1); this.beamOffAt = S.home[1]; }
  }

  #time(k) { return this.shape === "stele" ? STELE.motion[k] : V.block[k]; }
  #hand() { this.v.cover.go(0, this.#calm ? V.block.reducedOpen : V.block.crossfade, EASE_OUT); return "handing"; }
  #advance() {
    const v = this.v;
    for (;;) {
      let next;
      if (this.phase === "lighting" && !v.beam.moving) next = "waiting";
      else if (this.phase === "waiting" && this.size) {
        if (this.#calm) { this.#dissolve(V.block.reducedOpen, SYM); v.opening.set(1); } else v.opening.go(1, this.#time("open") * (1 - v.opening.now), SPLIT);
        next = "opening";
      } else if ((this.phase === "waiting" || (this.phase === "inside" && this.told)) && this.video) next = this.#hand();
      else if (this.phase === "opening" && !v.opening.moving && !v.fade.moving) next = "inside";
      else if (this.phase === "handing" && !v.cover.moving) next = "gone";
      else if (this.phase === "closing" && !this.dropping && !v.opening.moving && !v.fade.moving) {
        const ms = this.#calm ? 0 : this.#time("beamOff");
        v.beam.go(0, ms, this.shape === "stele" ? SYM : OUT);
        if (this.landing) { this.moveTo(this.landing, ms); this.landing = null; }
        next = "dimming";
      } else if (this.phase === "dimming" && !v.beam.moving) next = "rest";
      else return;
      if (next === "inside") this.told = false;
      this.phase = next;
      if (next === "dimming" && this.asked) { const a = this.asked; this.asked = null; this.step(...a); }
    }
  }
  #dissolve(ms, c) { if (!this.drawn || (this.#calm && ms === V.block.crossfade)) return; this.capture = true; this.v.fade.set(1); this.v.fade.go(0, ms, c); }

  // Rendu
  get program() { return this.still || this.thumbnail ? "still" : this.pictures || this.tired || this.fixed || this.launch || this.shape === "stele" ? "pictures" : "live"; }
  /** La durée d'un rendu sur la carte, jamais l'écart entre deux images. Trois de suite au-dessus de 16 ms : le bloc passe aux images jusqu'à la prochaine connexion ; vrai quand il vient de le faire. */
  rendered(ms) {
    if (this.warm > 0) { this.warm--; return false; }
    this.slow = ms > SLOW ? this.slow + 1 : 0;
    if (this.slow < SLOW_RUN || this.program !== "live") return false;
    this.#dissolve(V.block.crossfade, EASE_OUT); this.tired = true; this.tiredRuns++; return true;
  }
  /** Les programmes qui serviront sous peu : leurs textures se lisent d'avance. */
  get wanted() {
    const l = this.program === "still" ? [] : [this.program];
    if (this.shape === "block" && l.length && !this.pictures && !this.fixed && (!this.tired || this.tiredRuns < TIRED_MAX)) l.push("live");
    if (this.launch || this.slow > 0) l.push("pictures");
    return [...new Set(l)];
  }
  /** Avance jusqu'à `now` ; rend l'image à dessiner. */
  tick(now) {
    // Un figement isolé ne fait pas sauter le geste ; deux de suite, c'est un appareil lent, et le geste suit l'heure.
    const v = this.v, gap = this.last === null ? 0 : Math.max(0, now - this.last), dt = this.stalled ? gap : Math.min(gap, STEP_MAX); this.stalled = gap > STEP_MAX;
    if (this.last === null) { this.warm = WARM_UP; this.slow = 0; }
    if (this.dropping && dt > 0) { this.dropping = false; this.#dissolve(V.block.reducedClose, JOIN); v.opening.set(0); }
    if (this.launch && dt > 0) { this.launch = false; if (this.program === "live") this.#dissolve(STARTUP.normal.wake[1] - STARTUP.normal.wake[0], OUT); }
    // La lueur vient et s'en va avec la connexion ; jamais en mouvement réduit.
    const glow = +(this.connecting && !this.#calm); if (this.#calm) v.glow.set(0); else if (v.glow.to !== glow) v.glow.go(glow, V.steps.end, LINEAR);
    for (const k in v) if (k !== "fade" || !this.capture) v[k].tick(dt);
    if (this.beamOffAt !== null) {
      const left = this.beamOffAt - dt;
      this.beamOffAt = left > 0 && this.phase === "rest" ? left : null;
      if (left <= 0 && this.phase === "rest") v.beam.go(0, V.block.beamOff, OUT);
    }
    const share = 1 - (1 - FOLLOW) ** (dt * 0.06), follow = (a, to, near) => {
      let left = 0;
      a.forEach((x, i) => { a[i] = x + (to[i] - x) * share; left += Math.abs(to[i] - a[i]); });
      if (left <= near) to.forEach((x, i) => { a[i] = x; });
      return left > near;
    };
    const leaning = follow(this.leanNow, this.leanTo, 0.002), tinting = follow(this.color, DIVE[this.tint], 0.004);
    this.#advance();
    const moving = leaning || tinting || this.launch || this.capture || this.dropping || (this.phase === "inside" && this.video) || this.beamOffAt !== null || v.glow.to > 0 || Object.values(v).some((x) => x.moving), capture = this.capture;
    this.told = true;   // « dedans » est annoncé au moins une image, même si la vidéo est déjà là
    this.last = moving ? now : null; this.drawn = true; this.capture = false;
    return this.#frame(now, capture, moving, this.launch ? this.scale : this.density);
  }
  #frame(now, capture, moving, d) {
    const v = this.v, w = Math.max(1, Math.round(this.width * d)), h = Math.max(1, Math.round(this.height * d)), sx = w / Math.max(this.width, 1), sy = h / Math.max(this.height, 1);
    const stele = this.shape === "stele", side = v.side.now * (stele ? 1 : DRAWN) * sy, o = v.opening.now, [iw, ih] = this.size ?? [16, 9];
    let at = fitted(iw / ih, { x: 0, y: 0, width: w, height: h }, true), bands = 0;
    if (this.stage) {
      const s = this.stage, a = at, b = fitted(iw / ih, { x: s.x * sx, y: s.y * sy, width: s.width * sx, height: s.height * sy }, false);
      bands = smooth(0.15, 1, o); at = Object.fromEntries(Object.keys(a).map((k) => [k, mix(a[k], b[k], bands)]));
    }
    const n = [w, h, v.x.now * sx, v.y.now * sy, side, v.beam.now, o, v.alive.now, this.size && !this.veiled && !this.fixed ? v.behind.now : 0, this.veil, +!this.dark, Math.hypot(w, h) / Math.max(side, 1) * 1.25,
      this.leanNow[0] * (1 - o), this.leanNow[1] * (1 - o), v.part.now, +this.fixed, ...this.color, +stele, ...GROUND[this.dark ? "dark" : "light"], sy, at.x, at.y, at.width, at.height, iw, bands, 0, +(this.tint === "glacier"), light(now), v.glow.now, 0, 0];
    return { n: new Float32Array(n), width: w, height: h, fade: v.fade.now, cover: v.cover.now, program: this.program, phase: this.phase, capture, moving };
  }
}

// ── Dessin ──────────────────────────────────────────────────────────────────

const VERTEX = "#version 300 es\nin vec2 p;out vec2 q;void main(){q=vec2(p.x*.5+.5,.5-p.y*.5);gl_Position=vec4(p,0.,1.);}";
const VEIL = "#version 300 es\nprecision highp float;in vec2 q;out vec4 o;uniform sampler2D im;uniform float a;void main(){o=vec4(texture(im,vec2(q.x,1.-q.y)).rgb,a);}";
/** Unité de chaque texture. */
const UNITS = { im: 0, cx: 1, cy: 2, gc: 3, dc: 4, lu: 5, fa: 6, de: 7, so: 8 };
const LIVE = { cx: "textures/carte-x", cy: "textures/carte-y", gc: "textures/g-cle", dc: "textures/d-cle", lu: "textures/lumiere", fa: "textures/facettes" };
/** Les fichiers que lit un programme pour un bloc, par leur nom dans `produits`, sans extension. */
export function textureNames(program, { shape, tint, dark }) {
  if (program === "live") return LIVE;
  const t = dark ? "nuit" : "jour";
  return { gc: `images/g-${t}`, dc: shape === "stele" ? `stele/d-rubis-${t}` : `images/d-${tint}-${t}`, de: `images/d-eteint-${t}`, so: `images/sol-${shape === "stele" ? "spectre" : tint}` };
}
/** L'image fixe d'une vignette : listes, cartes, jusqu'à 96 points. Les listes n'emploient qu'elle. */
export function thumbnail(url, { shape = "block", tint = "spectre", dark = true, alive = true } = {}) {
  const i = new Image(), t = dark ? "nuit" : "jour"; i.alt = ""; i.draggable = false;
  i.src = url(shape === "stele" ? `stele/petite-${alive ? "allumee" : "eteinte"}-${t}` : `images/p-${alive ? tint : "eteint"}-${t}`); return i;
}

/** Le moteur WebGL 2 : un contexte, ses programmes et ses textures, pour tous les blocs de la page. Il ne sait rien des gestes. */
export class BlockEngine {
  constructor() {
    const c = this.canvas = document.createElement("canvas"), g = this.g = c.getContext("webgl2", { alpha: false, antialias: false, depth: false, powerPreference: "high-performance" });
    if (!g) throw new Error("WebGL 2 absent");
    c.width = c.height = 1; this.views = new Set();
    c.addEventListener("webglcontextlost", (e) => { e.preventDefault(); for (const v of this.views) v.lost(); });
    c.addEventListener("webglcontextrestored", () => { try { this.#build(); for (const v of this.views) v.found(); } catch (e) { console.warn(e); } });
    this.#build();
  }
  #build() {
    const g = this.g, shader = (t, s) => { const x = g.createShader(t); g.shaderSource(x, s); g.compileShader(x); return x; }, vs = shader(g.VERTEX_SHADER, VERTEX);
    this.build = (src) => {
      const p = g.createProgram(), fs = shader(g.FRAGMENT_SHADER, src);
      g.attachShader(p, vs); g.attachShader(p, fs); g.bindAttribLocation(p, 0, "p"); g.linkProgram(p);
      if (!g.getProgramParameter(p, g.LINK_STATUS)) throw new Error(g.getShaderInfoLog(fs) || g.getProgramInfoLog(p) || "contexte perdu");
      g.useProgram(p);
      for (const [n, u] of Object.entries(UNITS)) { const l = g.getUniformLocation(p, n); if (l) g.uniform1i(l, u); }
      return { p, n: g.getUniformLocation(p, "N"), a: g.getUniformLocation(p, "a") };
    };
    this.programs = {}; this.textures = new Map(); this.loading = new Map(); this.veil = this.build(VEIL);
    g.bindBuffer(g.ARRAY_BUFFER, g.createBuffer()); g.bufferData(g.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), g.STATIC_DRAW);
    g.enableVertexAttribArray(0); g.vertexAttribPointer(0, 2, g.FLOAT, false, 0, 0);
    this.black = this.texture(new Uint8Array([0, 0, 0, 255]), true);
  }
  /** Une texture, avec ses niveaux sauf pour les cartes de déplacement, lues au texel près. */
  texture(source, mips) {
    const g = this.g, t = g.createTexture(); g.activeTexture(g.TEXTURE15); g.bindTexture(g.TEXTURE_2D, t);
    g.pixelStorei(g.UNPACK_COLORSPACE_CONVERSION_WEBGL, g.NONE); g.pixelStorei(g.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
    if (source instanceof Uint8Array) g.texImage2D(g.TEXTURE_2D, 0, g.RGBA8, 1, 1, 0, g.RGBA, g.UNSIGNED_BYTE, source); else g.texImage2D(g.TEXTURE_2D, 0, g.RGBA8, g.RGBA, g.UNSIGNED_BYTE, source);
    for (const k of [g.TEXTURE_WRAP_S, g.TEXTURE_WRAP_T]) g.texParameteri(g.TEXTURE_2D, k, g.CLAMP_TO_EDGE);
    g.texParameteri(g.TEXTURE_2D, g.TEXTURE_MIN_FILTER, mips ? g.LINEAR_MIPMAP_LINEAR : g.NEAREST); g.texParameteri(g.TEXTURE_2D, g.TEXTURE_MAG_FILTER, mips ? g.LINEAR : g.NEAREST);
    if (mips) g.generateMipmap(g.TEXTURE_2D);
    return { t, width: source.naturalWidth || source.videoWidth || source.width || 1 };
  }
  drop(t) { if (t && t !== this.black) this.g.deleteTexture(t.t); }
  /** Une image des produits, déjà lue. */
  add(name, image) { this.drop(this.textures.get(name)); this.textures.set(name, this.texture(image, !/carte-[xy]$/.test(name))); }
  has(names) { return Object.values(names).every((n) => this.textures.has(n)); }
  /** Lit ce qui manque, une seule fois pour tous les blocs. */
  load(names, url) {
    return Promise.all(Object.values(names).filter((n) => !this.textures.has(n)).map((n) => {
      const g = this.g, l = this.loading; if (!l.has(n)) l.set(n, load(url(n)).then((i) => { if (l === this.loading && g === this.g) this.add(n, i); }).finally(() => l.delete(n))); return l.get(n);
    }));
  }
  /** Mémoire comptée : rend les textures du bloc, relues au besoin. */
  trim() { for (const t of this.textures.values()) this.drop(t); this.textures.clear(); }
  destroy() { this.g.getExtension("WEBGL_lose_context")?.loseContext(); }
}

/** Ce qu'un bloc a à lui dans le moteur : l'image de l'ordinateur et l'instantané. */
export class BlockScreen {
  constructor(engine) { this.engine = engine; this.image = this.snap = this.before = null; }
  /** L'image de l'ordinateur, ou null. */
  setImage(source) { const E = this.engine, old = this.image; this.image = source ? E.texture(source, true) : null; E.drop(old); }
  #paint(f, names, target) {
    const E = this.engine, g = E.g, P = E.programs[f.program] ??= E.build(PROGRAMS[f.program]);
    g.bindFramebuffer(g.FRAMEBUFFER, target); g.viewport(0, 0, f.width, f.height); g.disable(g.BLEND); g.useProgram(P.p);
    for (const [k, u] of Object.entries(UNITS)) { g.activeTexture(g.TEXTURE0 + u); g.bindTexture(g.TEXTURE_2D, (k === "im" ? this.image ?? E.black : E.textures.get(names[k]) ?? E.black).t); }
    f.n[30] = E.textures.get(names.gc)?.width ?? 1; g.uniform4fv(P.n, f.n); g.drawArrays(g.TRIANGLES, 0, 3);
    if (f.fade > 0 && this.snap) {
      g.useProgram(E.veil.p); g.uniform1f(E.veil.a, f.fade); g.activeTexture(g.TEXTURE0); g.bindTexture(g.TEXTURE_2D, this.snap.t);
      g.enable(g.BLEND); g.blendFunc(g.SRC_ALPHA, g.ONE_MINUS_SRC_ALPHA); g.drawArrays(g.TRIANGLES, 0, 3); g.disable(g.BLEND);
    }
  }
  /** Garde l'image précédente, telle qu'elle était. À appeler avant de changer celle de l'ordinateur. */
  capture() {
    if (!this.before) return;
    const E = this.engine, g = E.g, [f, names] = this.before, t = g.createTexture(), b = g.createFramebuffer(); g.activeTexture(g.TEXTURE15); g.bindTexture(g.TEXTURE_2D, t); g.texStorage2D(g.TEXTURE_2D, 1, g.RGBA8, f.width, f.height);
    for (const k of [g.TEXTURE_WRAP_S, g.TEXTURE_WRAP_T]) g.texParameteri(g.TEXTURE_2D, k, g.CLAMP_TO_EDGE);
    g.texParameteri(g.TEXTURE_2D, g.TEXTURE_MIN_FILTER, g.LINEAR);
    g.bindFramebuffer(g.FRAMEBUFFER, b); g.framebufferTexture2D(g.FRAMEBUFFER, g.COLOR_ATTACHMENT0, g.TEXTURE_2D, t, 0);
    this.#paint(f, names, b); g.bindFramebuffer(g.FRAMEBUFFER, null); g.deleteFramebuffer(b); E.drop(this.snap); this.snap = { t };
  }
  /** Dessine dans le coin bas gauche du canvas du moteur, puis dans `to` (contexte 2D). `judged(ms)` : ce que la carte y a mis, au moins. */
  draw(f, names, to, judged) {
    const E = this.engine, g = E.g, c = E.canvas;
    if (c.width < f.width || c.height < f.height) { c.width = Math.max(c.width, f.width); c.height = Math.max(c.height, f.height); }
    const from = performance.now(); this.#paint(f, names, null);
    if (judged) {
      // Une barrière, relue plus tard : seul compte ce que la carte n'a pas fini. Une page figée entre deux lectures n'y change rien.
      const s = g.fenceSync(g.SYNC_GPU_COMMANDS_COMPLETE, 0); g.flush(); let seen = from;
      const look = () => { if (g.isContextLost()) return; if (g.getSyncParameter(s, g.SYNC_STATUS) === g.SIGNALED) judged(seen - from); else if ((seen = performance.now()) - from > SLOW) judged(seen - from); else return void setTimeout(look, 1); g.deleteSync(s); };
      setTimeout(look, 0);
    }
    if (to) { if (to.canvas.width !== f.width || to.canvas.height !== f.height) { to.canvas.width = f.width; to.canvas.height = f.height; } to.drawImage(c, 0, c.height - f.height, f.width, f.height, 0, 0, f.width, f.height); }
    this.before = [f, names]; if (f.fade <= 0 && this.snap) { E.drop(this.snap); this.snap = null; }
  }
  /** La session couvre l'écran : rend l'image et l'instantané ; les textures du bloc restent, pour revenir sans attendre. */
  rest() { this.setImage(null); this.engine.drop(this.snap); this.snap = this.before = null; }
}

/** Charge une image sans la dessiner. */
async function load(src) { if (typeof src !== "string") return src; const i = new Image(); i.decoding = "async"; i.crossOrigin = "anonymous"; i.src = src; await i.decode(); return i; }
/** L'image de l'ordinateur ne dépasse pas 1920 pixels de large. */
async function limited(i) { const w = i.naturalWidth || i.videoWidth || i.width, h = i.naturalHeight || i.videoHeight || i.height; return w <= WIDTH_MAX ? [i, w, h] : [await createImageBitmap(i, { resizeWidth: WIDTH_MAX, resizeHeight: Math.round((h * WIDTH_MAX) / w), resizeQuality: "high" }), WIDTH_MAX, Math.round((h * WIDTH_MAX) / w)]; }

/** Le moteur de la page, tant qu'un bloc s'en sert. */
let shared = null;
/** Attentes au plus, en ms : les textures avant d'avancer sans dessiner, l'image de l'ordinateur avant les gestes qui la suivent. */
const PATIENCE = 1500, PICTURE_WAIT = 500;

/** Le bloc dans une page : il remplit `el`, dont il est le premier enfant, et se dessine seul. Décoratif : l'état est écrit à côté.
 *  Quoi qu'il arrive au dessin, les phases avancent et `onphase` est appelé : une connexion ne l'attend jamais. */
export class BlockView {
  /** @param o ceux de Block, plus `url(nom)` : l'adresse d'un fichier de produits (« textures/g-cle », « images/g-nuit », « stele/d-rubis-nuit »), `veil`, `fixed`, `pictures` (le bloc en images : lui seul se lit), `still` (jamais de WebGL). */
  constructor(el, o) {
    this.el = el; this.url = o.url; this.raw = new Block(o); this.raw.setVeil(o.veil ?? 1); this.raw.setFixed(!!o.fixed); this.raw.setPictures(!!o.pictures);
    this.off = new AbortController(); this.source = null; this.pending = undefined; this.visible = true; this.queue = null; this.born = performance.now(); this.phase = "rest"; this.failed = !!o.still;
    const c = this.canvas = document.createElement("canvas"), b = this.raw; c.setAttribute("aria-hidden", "true"); c.style.cssText = "position:absolute;inset:0;width:100%;height:100%;pointer-events:none"; this.to = c.getContext("2d", { alpha: false }); el.prepend(c);
    this.#engine();
    // Chaque appel redemande une image ; derrière une image de l'ordinateur en cours de lecture, il attend son tour.
    this.block = new Proxy(b, { get: (t, k) => { const f = Reflect.get(t, k, t); return typeof f !== "function" || k === "tick" ? (typeof f === "function" ? f.bind(t) : f) : (...a) => this.#call(k, a); }, set: (t, k, x) => { t[k] = x; this.draw(); return true; } });
    const calm = matchMedia("(prefers-reduced-motion: reduce)"), on = { signal: this.off.signal };
    b.setReduced(calm.matches); calm.addEventListener("change", () => this.block.setReduced(calm.matches), on);
    document.addEventListener("visibilitychange", () => this.draw(), on);
    this.resize = new ResizeObserver(() => this.measure()); this.resize.observe(el);
    this.seen = new IntersectionObserver((e) => { this.visible = e.at(-1).isIntersecting; this.draw(); }); this.seen.observe(el);
    this.#still(this.failed);
    this.measure(); this.ready = this.#assets().then(() => this.draw());
  }
  #call(k, a) { if (this.queue) { this.queue.push(() => this.#call(k, a)); return true; } const r = this.raw[k](...a); if (this.fixed && !this.failed && !this.rising && this.raw.program !== "still") this.#rise(); if (r !== false) this.draw(); return r; }
  /** La vignette a grandi : son moteur, ses textures, puis le dessin prend la place de l'image fixe, qui reste jusque-là. */
  #rise() { this.rising = true; this.#engine(); this.#assets().then(() => { if (this.dead || this.failed) return; this.pending = this.source; this.#still(false); }); }
  measure() { const w = this.el.clientWidth, h = this.el.clientHeight; if (w && h) { this.raw.setSurface(w, h, devicePixelRatio || 1); this.draw(); } }

  /** Le moteur de la page, au premier bloc qui n'est pas une vignette. */
  #engine() {
    if (this.failed || this.screen || this.raw.program === "still") return;
    try { shared ??= new BlockEngine(); shared.views.add(this); this.screen = new BlockScreen(shared); } catch (e) { console.warn(e); this.failed = true; this.raw.setStill(true); }
  }
  // Le niveau fixe prend la place du dessin, et la lui rend si le contexte revient ou si la vignette grandit.
  #still(on) {
    this.failed = on; this.raw.setStill(on); const fixed = this.raw.program === "still"; this.canvas.style.display = fixed ? "none" : "";
    if (fixed) { this.fixed ??= new Still(this); this.fixed.picture(this.source); } else { this.fixed?.el.remove(); this.fixed = null; }
    this.draw();
  }
  lost() { this.#still(true); }
  found() { this.screen = new BlockScreen(shared); this.pending = this.source; this.#still(false); this.#assets(); }

  /** Lit d'avance les textures de ce qui servira sous peu. Un échec : le niveau fixe. */
  async #assets() {
    if (this.failed || !this.screen) return;
    try { await Promise.all(this.raw.wanted.map((p) => this.screen.engine.load(textureNames(p, this.raw), this.url))); } catch (e) { if (!this.dead && !this.failed) { console.warn("bloc : textures illisibles", e); this.#still(true); } }
  }

  /** La dernière image de l'ordinateur (adresse, <img>, ImageBitmap, <video>, ou null). Les appels faits ensuite prennent effet après elle. Promesse tenue quand elle est posée. */
  picture(src) {
    if (this.queue) return new Promise((ok) => this.queue.push(() => this.picture(src).then(ok)));
    const n = this.order = (this.order ?? 0) + 1;
    const lay = (i, w, h) => { if (n !== this.order || this.dead) return; this.source = this.pending = i; this.fixed?.picture(i); this.raw.setPicture(i ? [w, h] : null); this.draw(); };
    if (!src) { lay(null); return Promise.resolve(); }
    this.queue = [];
    let wait; const flush = () => { clearTimeout(wait); if (n !== this.order || !this.queue) return; const q = this.queue; this.queue = null; while (q.length) { q.shift()(); if (this.queue) { this.queue.push(...q); break; } } };
    wait = setTimeout(flush, PICTURE_WAIT);
    return load(src).then(limited).then((r) => lay(...r), (e) => console.warn("bloc : image de l'ordinateur illisible", e)).then(flush);
  }
  /** Le bloc suit le pointeur sur `el`. */
  follow(el = this.el) {
    this.followed?.abort(); this.followed = new AbortController(); this.block.pointer(null);
    const on = { signal: this.followed.signal, passive: true };
    el.addEventListener("pointermove", (e) => { if (e.pointerType === "touch") return; const r = this.el.getBoundingClientRect(), z = r.width / this.el.clientWidth || 1; this.block.pointer((e.clientX - r.left) / z, (e.clientY - r.top) / z); }, on);
    el.addEventListener("pointerleave", () => this.block.pointer(null), on); return this;
  }
  /** Demande une image ; sans effet si une est déjà demandée. Onglet caché : l'état avance sur une minuterie. */
  draw() {
    if (this.dead) return;
    if (document.hidden) { cancelAnimationFrame(this.frame); this.frame = undefined; this.timer ??= setTimeout(() => { this.timer = undefined; this.#paint(performance.now()); }, 50); }
    else this.frame ??= requestAnimationFrame((t) => { this.frame = undefined; this.#paint(t); });
  }
  #paint(t) {
    const b = this.raw, S = this.screen; if (this.dead) return;
    const fixed = !!this.fixed, need = fixed ? [] : [...new Set([b.program, ...b.wanted])], all = !fixed && need.every((p) => S.engine.has(textureNames(p, b)));
    // Les textures arrivent : la première image les attend un peu, une connexion jamais longtemps.
    // La minuterie peut sonner un rien trop tôt : elle se repose alors, sinon plus rien ne redemanderait d'image.
    if (!fixed && !all) { this.#assets().then(() => this.#again()); const left = PATIENCE - (performance.now() - this.born); if (!S.before && (left > 0 || b.phase === "rest")) { b.last = null; if (left > 0) this.late ??= setTimeout(() => { this.late = undefined; this.draw(); }, Math.ceil(left)); return; } }
    clearTimeout(this.late); this.late = undefined;   // plus rien à attendre : pas d'image de trop à son terme
    const f = b.tick(t);
    if (fixed) this.fixed.paint(f);
    else if (f.phase === "gone") { if (S.before) { S.rest(); this.pending = this.source; } this.canvas.style.display = "none"; }
    else if (S.engine.has(textureNames(f.program, b)) && b.width && this.visible && !document.hidden) {
      if (f.capture) S.capture();
      if (this.pending !== undefined) { S.setImage(this.pending); this.pending = undefined; }
      this.canvas.style.opacity = f.cover; this.canvas.style.display = "";
      S.draw(f, textureNames(f.program, b), this.to, f.moving && f.program === "live" ? (ms) => { if (b.rendered(ms)) this.#again(); } : null);
    }
    if (f.phase !== this.phase) { this.phase = f.phase; this.onphase?.(f.phase); }
    this.onframe?.(f);
    if (f.moving) this.#again();
  }
  /** Une image de plus. Hors de vue et sans geste en cours (une lueur qui passe) : rien à calculer ; le retour à la vue en redemande une. */
  #again() { if (this.raw.phase !== "rest" || (this.visible && !document.hidden)) this.draw(); }
  destroy() {
    this.dead = true; this.off.abort(); this.followed?.abort(); this.resize.disconnect(); this.seen.disconnect(); cancelAnimationFrame(this.frame); clearTimeout(this.timer); clearTimeout(this.late); this.fixed?.el.remove(); this.canvas.remove();
    if (this.screen) { this.screen.rest(); shared?.views.delete(this); if (shared && !shared.views.size) { shared.destroy(); shared = null; } }
  }
}

/** Le niveau fixe : le bloc fermé en images, puis un fondu vers la dernière image. */
class Still {
  constructor(view) {
    this.view = view; const e = this.el = document.createElement("div"); e.setAttribute("aria-hidden", "true"); e.style.cssText = "position:absolute;inset:0;overflow:hidden;pointer-events:none";
    e.innerHTML = '<img alt=""><div><img alt=""><img alt=""><img alt=""></div><img alt="">'; view.el.prepend(e); const [back, box, top] = e.children; Object.assign(this, { back, box, top });
    for (const i of [back, top]) { i.style.cssText = "position:absolute;inset:0;width:100%;height:100%;object-fit:cover"; i.hidden = true; } for (const i of box.children) i.style.cssText = "position:absolute;inset:0;width:100%;height:100%"; box.style.position = "absolute"; top.style.opacity = 0;
  }
  picture(s) { let src = s?.src ?? ""; if (s && !src) { const c = document.createElement("canvas"); c.width = s.videoWidth || s.width; c.height = s.videoHeight || s.height; c.getContext("2d").drawImage(s, 0, 0); src = c.toDataURL("image/jpeg", 0.9); } for (const i of [this.back, this.top]) { if (src) i.src = src; i.hidden = !src; } }
  paint(f) {
    const b = this.view.raw, p = textureNames("pictures", b), [g, off, d] = this.box.children, { x, y, side } = b.place, gone = f.phase === "gone", k = b.shape === "stele" ? 0.8 : 1;
    for (const [i, n] of [[g, p.gc], [off, p.de], [d, p.dc]]) if (i.dataset.n !== n) { i.dataset.n = n; i.src = this.view.url(n); }
    this.el.style.display = gone ? "none" : ""; this.el.style.background = b.dark ? "#05070A" : "#F2F5F6"; this.el.style.opacity = f.cover; this.back.style.opacity = 0.3 * b.veil;
    Object.assign(this.box.style, { left: `${x - (side * k) / 2}px`, top: `${y - (side * k) / 2}px`, width: `${side * k}px`, height: `${side * k}px` });
    g.style.filter = f.n[7] < 0.5 ? `brightness(${b.dark ? 0.42 : 0.8})` : ""; d.style.opacity = f.n[7];
    Object.assign(this.top.style, { objectFit: b.stage ? "contain" : "cover", background: b.stage ? "#000" : "", opacity: f.n[6] >= 1 ? 1 - f.fade : f.fade });
  }
}
