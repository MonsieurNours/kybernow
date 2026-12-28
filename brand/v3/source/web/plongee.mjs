// Le bloc de cristal et la plongée pour les pages (Admin, client web, app
// Windows, installateurs, site) : docs/plongee.md.
//
//   const vue = new BlockView(element, { place: { x, y, side }, tint, dark, url: (nom) => adresse });
//   await vue.ready;
//   vue.picture(image)            la dernière image de l'ordinateur (adresse, <img>, ImageBitmap, <video>, ou null)
//   vue.block.beam(0.5, 150)      une étape de la connexion
//   vue.block.open()              entrer ; repart de là où en est le bloc
//   vue.block.videoReady()        la vidéo est à l'écran, sous la surface
//   vue.block.close(place)        sortir, ou annuler
//
// Deux parties. `Block` est le calcul : la même machine que
// kybernow_rules::block, éprouvée sur les mêmes scénarios, et sans accès au
// document. `BlockView` dessine en WebGL 2 avec le programme commun à toutes
// les plateformes ; rien ne tourne quand rien ne bouge.
import { V, STELE, STARTUP, DIVE, GROUND, PROGRAMS } from "./valeurs.mjs";
import { curve } from "./mouvement.mjs";

// ── Calcul ──────────────────────────────────────────────────────────────────

const DRAWN = 0.965, DENSITY_MAX = 1.5, WIDTH_MAX = 1920, FOLLOW = 0.12, STEP_MAX = 100, SLOW = 16, SLOW_RUN = 3;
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

/** L'état du bloc. Longueurs en points, temps en millisecondes. Un appel reprend toujours les valeurs du moment. */
export class Block {
  /** @param place { x, y, side } : centre et côté du bloc (hauteur, pour une stèle). */
  constructor({ shape = "block", tint = "spectre", dark = true, place }) {
    Object.assign(this, { shape, tint, dark, reduced: false, fixed: false, veil: 1, pictures: false, slow: 0, width: 0, height: 0, scale: 1, density: 1,
      color: [...DIVE[tint]], leanNow: [0, 0], leanTo: [0, 0], size: null, stage: null, video: false, phase: "rest", landing: null, beamOffAt: null, launch: false, drawn: false, capture: false, last: null, veiled: false });
    const v = this.v = {};
    for (const [k, x] of Object.entries({ x: place.x, y: place.y, side: place.side, beam: 0, opening: 0, alive: 1, part: 1, behind: 1, fade: 0, cover: 1 })) v[k] = new Value(x);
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
  /** Installateurs : le bloc reste à sa place en s'entrouvrant, en images. */
  setFixed(on) { this.fixed = on; }
  setPictures(on) { if (on !== this.pictures) { this.#dissolve(V.block.crossfade, EASE_OUT); this.pictures = on; } }
  /** Où la session montre la vidéo, qui y tient entière : l'image de la plongée finit exactement là. */
  setStage(area) { this.stage = area ?? null; }
  /** Taille en pixels de l'image de l'ordinateur, [largeur, hauteur], ou null. */
  setPicture(size) {
    if (!["inside", "handing", "gone"].includes(this.phase) && (size || this.size)) this.#dissolve(V.block.crossfade, EASE_OUT);
    this.size = size ?? null;
  }

  // Au repos
  setPlace(p) { for (const k of ["x", "y", "side"]) this.v[k].set(p[k]); }
  moveTo(p, ms) { for (const k of ["x", "y", "side"]) this.v[k].go(p[k], this.reduced ? 0 : ms, OUT); }
  setAlive(on) { const a = this.v.alive, to = on ? 1 : 0; if (!this.drawn) a.set(to); else if (a.to !== to) a.go(to, this.reduced ? 0 : V.block.wake, OUT); }
  setPart(part, ms) { this.v.part.go(clamp(part, 0, 1), this.reduced ? 0 : ms, OUT); }
  /** Le pointeur sur la surface, ou null s'il en est sorti. Jamais au toucher. */
  pointer(x, y) {
    const c = (v) => clamp(v * 1.5, -1, 1), on = x != null && this.width > 0 && this.height > 0;
    return this.lean(on ? c((x - this.v.x.now) / this.width) : 0, on ? 0.7 * c((y - this.v.y.now) / this.height) : 0);
  }
  /** Faux : rien ne change, inutile de redessiner. */
  lean(x, y, now = false) { if (this.reduced || this.v.opening.now > 0 || (!now && this.leanTo[0] === x && this.leanTo[1] === y)) return false; this.leanTo = [x, y]; if (now) this.leanNow = [x, y]; return true; }

  // La plongée
  beam(share, ms) { if (this.phase === "rest" || this.phase === "dimming") { this.phase = "rest"; this.v.beam.go(clamp(share, 0, 1), this.reduced ? 0 : ms, LINEAR); } }
  open() {
    if (!["rest", "closing", "dimming"].includes(this.phase)) return;
    const { beam, opening } = this.v;
    this.video = false; this.leanTo = [0, 0]; this.phase = "lighting";
    beam.go(1, (this.reduced ? V.block.reducedBeam : this.#time("beam")) * (1 - beam.now), BEAM);
    opening.set(opening.now); this.#advance();
  }
  videoReady() { this.video = true; this.#advance(); }
  close(to) {
    const v = this.v;
    if (["rest", "closing", "dimming"].includes(this.phase) && v.beam.now === 0 && v.opening.now === 0) { this.phase = "rest"; if (to) this.moveTo(to, V.block.beamOff); return; }
    this.video = false;
    if (this.phase === "handing") v.cover.go(1, V.reduced.close, LINEAR); else v.cover.set(1);
    this.veiled = false; v.behind.set(1); this.landing = to ?? null; v.beam.set(v.beam.now); this.phase = "closing";
    if (this.reduced) { if (v.opening.now > 0) this.#dissolve(V.block.reducedClose, JOIN); v.opening.set(0); }
    else v.opening.go(0, this.shape === "stele" ? STELE.motion.close : V.block.close * Math.max(v.opening.now, V.block.closeMinShare), JOIN);
    this.#advance();
  }
  /** Fige le trait et l'ouverture : essais, vitrine des captures. */
  pose(beam, opening) { this.v.beam.set(beam); this.v.opening.set(opening); this.v.cover.set(1); this.phase = opening >= 1 ? "inside" : "rest"; }
  /** Le démarrage : "normal", "first" ou "title". La première image est celle du système, à `from`. */
  startup(kind, from, to) {
    const v = this.v, S = STARTUP[kind];
    this.setPlace(from); v.alive.set(0); v.beam.set(0); this.veiled = kind === "title"; v.fade.set(0); this.capture = false;
    if (this.reduced) { this.setPlace(to); v.alive.set(kind === "first" ? 0 : 1); v.behind.set(1); return; }
    this.launch = true; v.behind.set(kind === "normal" ? 0 : 1);
    const step = (k, [a, b], x, c = OUT) => v[k].go(x, b - a, c, a), slide = () => { for (const k of ["x", "y", "side"]) step(k, S.move, to[k]); };
    if (kind === "first") slide();
    else if (kind === "title") step("alive", S.wake, 1);
    else { slide(); step("alive", S.wake, 1); step("beam", S.beam, 1, BEAM); step("behind", S.picture, 1); this.beamOffAt = S.home[1]; }
  }

  #time(k) { return this.shape === "stele" ? STELE.motion[k] : V.block[k]; }
  #hand() { this.v.cover.go(0, this.reduced ? V.block.reducedOpen : V.block.crossfade, EASE_OUT); return "handing"; }
  #advance() {
    const v = this.v;
    for (;;) {
      let next;
      if (this.phase === "lighting" && !v.beam.moving) next = "waiting";
      else if (this.phase === "waiting" && this.size) {
        if (this.reduced) { this.#dissolve(V.block.reducedOpen, SYM); v.opening.set(1); } else v.opening.go(1, this.#time("open") * (1 - v.opening.now), SPLIT);
        next = "opening";
      } else if ((this.phase === "waiting" || this.phase === "inside") && this.video) next = this.#hand();
      else if (this.phase === "opening" && !v.opening.moving && !v.fade.moving) next = "inside";
      else if (this.phase === "handing" && !v.cover.moving) next = "gone";
      else if (this.phase === "closing" && !v.opening.moving && !v.fade.moving) {
        const ms = this.reduced ? 0 : this.#time("beamOff");
        v.beam.go(0, ms, this.shape === "stele" ? SYM : OUT);
        if (this.landing) { this.moveTo(this.landing, ms); this.landing = null; }
        next = "dimming";
      } else if (this.phase === "dimming" && !v.beam.moving) next = "rest";
      else return;
      this.phase = next;
    }
  }
  #dissolve(ms, c) { if (!this.drawn || (this.reduced && ms === V.block.crossfade)) return; this.capture = true; this.v.fade.set(1); this.v.fade.go(0, ms, c); }

  // Rendu
  get program() { return this.pictures || this.fixed || this.launch || this.shape === "stele" ? "pictures" : "live"; }
  /** La durée d'un rendu. Trois de suite au-dessus de 16 ms : le bloc passe aux images ; vrai quand il vient de le faire. */
  rendered(ms) { this.slow = ms > SLOW ? this.slow + 1 : 0; if (this.slow < SLOW_RUN || this.program !== "live") return false; this.setPictures(true); return true; }
  /** Avance jusqu'à `now` ; rend l'image à dessiner. */
  tick(now) {
    const v = this.v, dt = this.last === null ? 0 : clamp(now - this.last, 0, STEP_MAX);
    if (this.launch && dt > 0) { this.launch = false; if (this.program === "live") this.#dissolve(STARTUP.normal.wake[1] - STARTUP.normal.wake[0], OUT); }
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
    const moving = leaning || tinting || this.launch || this.capture || this.beamOffAt !== null || Object.values(v).some((x) => x.moving), capture = this.capture;
    this.last = moving ? now : null; this.drawn = true; this.capture = false;
    return this.#frame(capture, moving, this.launch ? this.scale : this.density);
  }
  #frame(capture, moving, d) {
    const v = this.v, w = Math.max(1, Math.round(this.width * d)), h = Math.max(1, Math.round(this.height * d)), sx = w / Math.max(this.width, 1), sy = h / Math.max(this.height, 1);
    const stele = this.shape === "stele", side = v.side.now * (stele ? 1 : DRAWN) * sy, o = v.opening.now, [iw, ih] = this.size ?? [16, 9];
    let at = fitted(iw / ih, { x: 0, y: 0, width: w, height: h }, true), bands = 0;
    if (this.stage) {
      const s = this.stage, a = at, b = fitted(iw / ih, { x: s.x * sx, y: s.y * sy, width: s.width * sx, height: s.height * sy }, false);
      bands = smooth(0.15, 1, o); at = Object.fromEntries(Object.keys(a).map((k) => [k, mix(a[k], b[k], bands)]));
    }
    const n = [w, h, v.x.now * sx, v.y.now * sy, side, v.beam.now, o, v.alive.now, this.size && !this.veiled ? v.behind.now : 0, this.veil, +!this.dark, Math.hypot(w, h) / Math.max(side, 1) * 1.25,
      this.leanNow[0] * (1 - o), this.leanNow[1] * (1 - o), v.part.now, +this.fixed, ...this.color, +stele, ...GROUND[this.dark ? "dark" : "light"], sy, at.x, at.y, at.width, at.height, iw, bands, 0, +(this.tint === "glacier")];
    return { n: new Float32Array(n), width: w, height: h, fade: v.fade.now, cover: v.cover.now, program: this.program, phase: this.phase, capture, moving };
  }
}

// ── Dessin ──────────────────────────────────────────────────────────────────

const VERTEX = "#version 300 es\nin vec2 p;out vec2 q;void main(){q=vec2(p.x*.5+.5,.5-p.y*.5);gl_Position=vec4(p,0.,1.);}";
const VEIL = "#version 300 es\nprecision highp float;in vec2 q;out vec4 o;uniform sampler2D im;uniform float a;void main(){o=vec4(texture(im,vec2(q.x,1.-q.y)).rgb,a);}";
/** Unité de chaque texture. */
const UNITS = { im: 0, cx: 1, cy: 2, gc: 3, dc: 4, lu: 5, fa: 6, de: 7, so: 8 };
const LIVE = { cx: "textures/carte-x", cy: "textures/carte-y", gc: "textures/g-cle", dc: "textures/d-cle", lu: "textures/lumiere", fa: "textures/facettes" };
/** Les images d'un bloc ou d'une stèle, par leur nom dans `produits` (sans extension). */
export function pictureNames({ shape, tint, dark }) {
  const t = dark ? "nuit" : "jour";
  return { gc: `images/g-${t}`, dc: shape === "stele" ? `stele/d-rubis-${t}` : `images/d-${tint}-${t}`, de: `images/d-eteint-${t}`, so: `images/sol-${shape === "stele" ? "spectre" : tint}` };
}

/** Le moteur WebGL 2 : des textures, un programme, un instantané. Il ne sait rien des gestes. */
export class BlockEngine {
  constructor(canvas) {
    const g = this.g = canvas.getContext("webgl2", { alpha: false, antialias: false, depth: false, powerPreference: "high-performance" });
    if (!g) throw new Error("WebGL 2 absent");
    this.canvas = canvas;
    const shader = (t, s) => { const x = g.createShader(t); g.shaderSource(x, s); g.compileShader(x); return x; }, vs = shader(g.VERTEX_SHADER, VERTEX);
    this.build = (src) => {
      const p = g.createProgram(), fs = shader(g.FRAGMENT_SHADER, src);
      g.attachShader(p, vs); g.attachShader(p, fs); g.bindAttribLocation(p, 0, "p"); g.linkProgram(p);
      if (!g.getProgramParameter(p, g.LINK_STATUS) && !g.isContextLost()) throw new Error(g.getShaderInfoLog(fs) || g.getProgramInfoLog(p));
      g.useProgram(p);
      for (const [n, u] of Object.entries(UNITS)) { const l = g.getUniformLocation(p, n); if (l) g.uniform1i(l, u); }
      return { p, n: g.getUniformLocation(p, "N"), a: g.getUniformLocation(p, "a") };
    };
    this.programs = {}; this.sets = { live: {}, pictures: {} }; this.veil = this.build(VEIL);
    g.bindBuffer(g.ARRAY_BUFFER, g.createBuffer()); g.bufferData(g.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), g.STATIC_DRAW);
    g.enableVertexAttribArray(0); g.vertexAttribPointer(0, 2, g.FLOAT, false, 0, 0);
    this.black = this.texture(new Uint8Array([0, 0, 0, 255]), true); this.image = null; this.snap = null; this.before = null;
    this.timer = g.getExtension("EXT_disjoint_timer_query_webgl2"); this.queries = [];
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
  /** L'image de l'ordinateur, ou null. */
  setImage(source) { const old = this.image; this.image = source ? this.texture(source, true) : null; this.drop(old); }
  #draw(f, target) {
    const g = this.g, set = this.sets[f.program], P = this.programs[f.program] ??= this.build(PROGRAMS[f.program]);
    g.bindFramebuffer(g.FRAMEBUFFER, target); g.viewport(0, 0, f.width, f.height); g.disable(g.BLEND); g.useProgram(P.p);
    for (const [k, u] of Object.entries(UNITS)) { g.activeTexture(g.TEXTURE0 + u); g.bindTexture(g.TEXTURE_2D, (k === "im" ? this.image ?? this.black : set[k] ?? this.black).t); }
    f.n[30] = set.gc?.width ?? 1; g.uniform4fv(P.n, f.n); g.drawArrays(g.TRIANGLES, 0, 3);
    if (f.fade > 0 && this.snap) {
      g.useProgram(this.veil.p); g.uniform1f(this.veil.a, f.fade); g.activeTexture(g.TEXTURE0); g.bindTexture(g.TEXTURE_2D, this.snap.t);
      g.enable(g.BLEND); g.blendFunc(g.SRC_ALPHA, g.ONE_MINUS_SRC_ALPHA); g.drawArrays(g.TRIANGLES, 0, 3); g.disable(g.BLEND);
    }
  }
  /** Garde l'image précédente, telle qu'elle était. À appeler avant de changer une texture. */
  capture() {
    const g = this.g, f = this.before; if (!f) return;
    const t = g.createTexture(), b = g.createFramebuffer(); g.activeTexture(g.TEXTURE15); g.bindTexture(g.TEXTURE_2D, t); g.texStorage2D(g.TEXTURE_2D, 1, g.RGBA8, f.width, f.height);
    for (const k of [g.TEXTURE_WRAP_S, g.TEXTURE_WRAP_T]) g.texParameteri(g.TEXTURE_2D, k, g.CLAMP_TO_EDGE);
    g.texParameteri(g.TEXTURE_2D, g.TEXTURE_MIN_FILTER, g.LINEAR);
    g.bindFramebuffer(g.FRAMEBUFFER, b); g.framebufferTexture2D(g.FRAMEBUFFER, g.COLOR_ATTACHMENT0, g.TEXTURE_2D, t, 0);
    this.#draw(f, b); g.bindFramebuffer(g.FRAMEBUFFER, null); g.deleteFramebuffer(b); this.drop(this.snap); this.snap = { t };
  }
  draw(f) {
    const g = this.g, c = this.canvas, T = this.timer; if (g.isContextLost()) return;
    if (c.width !== f.width || c.height !== f.height) { c.width = f.width; c.height = f.height; }
    const q = T && f.moving && this.queries.length < 4 ? g.createQuery() : null; if (q) g.beginQuery(T.TIME_ELAPSED_EXT, q);
    this.#draw(f, null); if (q) { g.endQuery(T.TIME_ELAPSED_EXT); this.queries.push(q); }
    this.before = f; if (f.fade <= 0 && this.snap) { this.drop(this.snap); this.snap = null; }
  }
  /** Les durées de rendu connues depuis le dernier appel, en ms ; null si la carte ne les donne pas. */
  times() {
    const g = this.g, T = this.timer, r = []; if (!T) return null;
    while (this.queries.length && g.getQueryParameter(this.queries[0], g.QUERY_RESULT_AVAILABLE)) { const q = this.queries.shift(), n = g.getQueryParameter(q, g.QUERY_RESULT); if (!g.getParameter(T.GPU_DISJOINT_EXT)) r.push(n / 1e6); g.deleteQuery(q); }
    return r;
  }
  /** La session couvre l'écran : rend l'image, l'instantané et la surface ; garde les textures du bloc pour revenir sans attendre. */
  rest() { this.setImage(null); this.drop(this.snap); this.snap = this.before = null; this.canvas.width = this.canvas.height = 1; }
  destroy() { this.g.getExtension("WEBGL_lose_context")?.loseContext(); }
}

/** Charge une image sans la dessiner. */
async function load(src) { if (typeof src !== "string") return src; const i = new Image(); i.decoding = "async"; i.src = src; await i.decode(); return i; }
/** L'image de l'ordinateur ne dépasse pas 1920 pixels de large. */
async function limited(i) { const w = i.naturalWidth || i.videoWidth || i.width, h = i.naturalHeight || i.videoHeight || i.height; return w <= WIDTH_MAX ? [i, w, h] : [await createImageBitmap(i, { resizeWidth: WIDTH_MAX, resizeHeight: Math.round((h * WIDTH_MAX) / w), resizeQuality: "high" }), WIDTH_MAX, Math.round((h * WIDTH_MAX) / w)]; }

/** Le bloc dans une page : il remplit `el`, dont il est le premier enfant, et se dessine seul. Décoratif : l'état est écrit à côté. */
export class BlockView {
  /** @param o ceux de Block, plus `url(nom)` : l'adresse d'un fichier de produits (« textures/g-cle », « images/g-nuit », « stele/d-rubis-nuit »), `veil`, `fixed`, `still` (jamais de WebGL). */
  constructor(el, o) {
    this.el = el; this.url = o.url; this.block = new Block(o); this.block.setVeil(o.veil ?? 1); this.block.setFixed(!!o.fixed);
    this.off = new AbortController(); this.order = 0; this.pending = undefined; this.visible = true; this.loading = {};
    const c = this.canvas = document.createElement("canvas"); c.setAttribute("aria-hidden", "true"); c.style.cssText = "position:absolute;inset:0;width:100%;height:100%;pointer-events:none"; el.prepend(c);
    try { if (o.still) throw 0; this.engine = new BlockEngine(c); } catch (e) { if (e) console.warn(e); this.engine = null; this.still = new Still(this); c.remove(); }
    // Chaque méthode du bloc redemande une image.
    const b = this.block, draw = () => this.draw();
    this.block = new Proxy(b, { get(t, k) { const f = Reflect.get(t, k, t); return typeof f !== "function" ? f : (...a) => { const r = f.apply(t, a); if (k !== "tick" && r !== false) draw(); return r; }; }, set(t, k, x) { t[k] = x; draw(); return true; } }); this.raw = b;
    const calm = matchMedia("(prefers-reduced-motion: reduce)"), on = { signal: this.off.signal };
    b.setReduced(calm.matches); calm.addEventListener("change", () => this.block.setReduced(calm.matches), on);
    c.addEventListener("webglcontextlost", (e) => e.preventDefault(), on);
    c.addEventListener("webglcontextrestored", () => { this.engine = new BlockEngine(c); this.loading = {}; this.pending = this.source; this.assets().then(draw); }, on);
    this.resize = new ResizeObserver(() => this.measure()); this.resize.observe(el);
    this.seen = new IntersectionObserver((e) => { this.visible = e.at(-1).isIntersecting; draw(); }); this.seen.observe(el);
    this.measure(); this.ready = this.assets().then(draw);
  }
  measure() { const w = this.el.clientWidth, h = this.el.clientHeight; if (w && h) this.block.setSurface(w, h, devicePixelRatio || 1); }
  /** Les textures d'un programme, chargées une fois. */
  #set(program) {
    const E = this.engine, names = program === "live" ? LIVE : pictureNames(this.raw), key = JSON.stringify(names);
    if (!E) return { ready: Promise.resolve(this.still.dress()), textures: true };
    return this.loading[key] ??= (() => {
      const r = { textures: null };
      r.ready = Promise.all(Object.entries(names).map(async ([k, n]) => [k, await load(this.url(n))])).then((l) => {
        if (E === this.engine) r.textures = Object.fromEntries(l.map(([k, i]) => [k, E.texture(i, !/^c[xy]$/.test(k))]));
      });
      return r;
    })();
  }
  /** Ce que l'image suivante peut demander : le programme du moment, et le vivant juste après la première image du démarrage. */
  #needed() { const b = this.raw; return b.launch && b.shape === "block" && !b.fixed && !b.pictures ? ["pictures", "live"] : [b.program]; }
  assets() { return Promise.all(this.#needed().map((p) => this.#set(p).ready)); }
  /** La dernière image de l'ordinateur. Rend une promesse, tenue quand elle est prête à être dessinée. */
  async picture(src) {
    const n = ++this.order;
    if (!src) { this.pending = this.source = null; this.block.setPicture(null); return; }
    const [i, w, h] = await limited(await load(src)); if (n !== this.order) return;
    this.pending = this.source = i; this.block.setPicture([w, h]);
  }
  /** Le bloc suit le pointeur sur `el`. */
  follow(el = this.el) {
    const on = { signal: this.off.signal, passive: true };
    el.addEventListener("pointermove", (e) => { if (e.pointerType === "touch") return; const r = this.el.getBoundingClientRect(), z = r.width / this.el.clientWidth || 1; this.block.pointer((e.clientX - r.left) / z, (e.clientY - r.top) / z); }, on);
    el.addEventListener("pointerleave", () => this.block.pointer(null), on); return this;
  }
  /** Demande une image ; sans effet si une est déjà demandée. */
  draw() { this.frame ??= requestAnimationFrame((t) => { this.frame = undefined; this.#paint(t); }); }
  #paint(t) {
    const b = this.raw, E = this.engine; if (this.dead || !b.width || !this.visible || document.hidden) { b.last = null; return; }
    if (!E) return this.still.paint(b.tick(t));
    if (!this.#needed().every((p) => this.#set(p).textures)) { b.last = null; this.assets().then(() => this.draw()); return; }
    const f = b.tick(t);
    if (f.capture) E.capture();
    E.sets[f.program] = this.#set(f.program).textures;
    if (this.pending !== undefined && f.phase !== "gone") { E.setImage(this.pending); this.pending = undefined; }
    this.canvas.style.opacity = f.cover;
    if (f.phase === "gone") { if (E.before) { E.rest(); this.pending ??= this.source; } }
    else {
      E.draw(f);
      const T = E.times(); if (T) for (const ms of T) b.rendered(ms); else if (f.moving && this.at) { const ms = t - this.at; b.rendered(ms > SLOW * 1.6 ? ms : 0); }
      if (b.slow && f.program === "live") this.#set("pictures");   // d'avance, au cas où
    }
    this.at = f.moving ? t : 0; this.onframe?.(f);
    if (f.moving) this.draw();
  }
  destroy() { this.dead = true; this.off.abort(); this.resize.disconnect(); this.seen.disconnect(); if (this.frame) cancelAnimationFrame(this.frame); this.engine?.destroy(); this.still?.el.remove(); this.canvas.remove(); }
}

/** Sans carte graphique : l'image du bloc fermé, puis un fondu vers la dernière image. */
class Still {
  constructor(view) {
    this.view = view; const e = this.el = document.createElement("div"); e.setAttribute("aria-hidden", "true"); e.style.cssText = "position:absolute;inset:0;overflow:hidden;pointer-events:none";
    e.innerHTML = '<img alt=""><div><img alt=""><img alt=""><img alt=""></div><img alt="">'; view.el.prepend(e); const [back, box, top] = e.children; Object.assign(this, { back, box, top });
    for (const i of [back, top]) i.style.cssText = "position:absolute;inset:0;width:100%;height:100%;object-fit:cover"; for (const i of box.children) i.style.cssText = "position:absolute;inset:0;width:100%;height:100%"; box.style.position = "absolute";
  }
  dress() { const u = this.view.url, [g, off, d] = this.box.children, p = pictureNames(this.view.raw); for (const [i, n] of [[g, p.gc], [off, p.de], [d, p.dc]]) if (i.dataset.n !== n) { i.dataset.n = n; i.src = u(n); } }
  paint(f) {
    const v = this.view, b = v.raw, { x, y, side } = b.place, on = !["rest", "lighting", "waiting", "closing", "dimming"].includes(f.phase), s = v.pending;
    if (s !== undefined) { v.pending = undefined; const src = s?.src ?? ""; for (const i of [this.back, this.top]) { i.src = src; i.hidden = !src; } }
    this.dress(); this.el.style.background = b.dark ? "#05070A" : "#F2F5F6"; this.el.style.opacity = f.cover; this.back.style.opacity = 0.3 * b.veil;
    const k = b.shape === "stele" ? 0.8 : 1; this.box.style.cssText += `;left:${x - (side * k) / 2}px;top:${y - (side * k) / 2}px;width:${side * k}px;height:${side * k}px`;
    this.box.children[0].style.filter = f.n[7] < 0.5 ? `brightness(${b.dark ? 0.42 : 0.8})` : ""; this.box.children[2].style.opacity = f.n[7];
    this.top.style.transition = "opacity .22s"; this.top.style.objectFit = b.stage ? "contain" : "cover"; this.top.style.background = b.stage ? "#000" : ""; this.top.style.opacity = on ? 1 : 0; if (f.moving) v.draw();
  }
}
