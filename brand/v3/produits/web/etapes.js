// Produit par brand/v3/tools/generer.mjs depuis brand/v3/source : ne pas retoucher à la main. (source/web/etapes.mjs)
// Les étapes d'une connexion pour les pages (client web, app Windows, Admin) :
// docs/plongee.md, « Les étapes ». La même machine que kybernow_rules::steps,
// éprouvée sur les mêmes scénarios.
//
//   const etapes = new Steps("computer", calme);
//   const jeu = run(etapes, (v) => …)      dessine quand il le faut, jamais plus
//   etapes.at("connecting"); jeu.wake();   ce que le cœur annonce
//   etapes.picture(); jeu.wake();          l'image est là : elle n'attend pas
//   jeu.stop()                             l'écran se ferme ; annulée ou en échec : avec `bloc.close()`
// Un objet `Steps` par connexion : « Réessayer » en demande un neuf.
//
// Dans `dessine` : le texte (`labelKey`, `noteKey`), `paintMark` pour la marque,
// et `bloc.step(v.current + 1, v.count)` quand l'étape change.
import { V, curve } from "./mouvement.js";

/** La marque d'une étape (source/jetons.json, « stepMark ») et les moitiés du symbole. */
const MARK = {"size":1.24,"margin":2,"outline":3.4,"cut":[4.5,43.5,43.5,4.5],"line":4.5,"light":9.5,"glow":[2,6],"lightLength":20,"lightFrom":-26,"lightTo":62,"wash":0.13,"lineAlpha":0.4,"reducedLineAlpha":0.6};
const HALVES = ["M7 0L42.275 0A1.2 1.2 0 0 1 43.123 2.049L2.049 43.123A1.2 1.2 0 0 1 0 42.275L0 7A7 7 0 0 1 7 0Z","M48 5.725L48 41A7 7 0 0 1 41 48L5.725 48A1.2 1.2 0 0 1 4.877 45.951L45.951 4.877A1.2 1.2 0 0 1 48 5.725Z"];

const T = V.steps, OUT = V.block.curves.beamOff, clamp = (v) => Math.max(0, Math.min(1, v)), MAX = 3;
const [X1, Y1, X2, Y2] = MARK.cut, LENGTH = Math.hypot(X2 - X1, Y2 - Y1);

/** Où passe la lumière à l'heure `now` (celle de requestAnimationFrame) : de 0 à 1 le long de son chemin ; 1 pendant le repos de la boucle. */
export const light = (now) => curve(T.curve, clamp((((now % T.loop) + T.loop) % T.loop) / (T.loop * T.pass)));

const KEYS = { display: "link:connection.steps.display.text", connect: "link:connection.steps.connect.text", frames: "link:connection.steps.frames.text", restarting: "link:connection.restarting",
  consolewake: "games:common.wakingTheConsole", consoleconnect: "games:common.connectingToTheConsole", consoleframes: "games:common.firstFrames" };
const NOTES = { display: "link:titles.cx.long.0", connect: "link:titles.cx.long.1", frames: "link:titles.cx.long.2", restarting: "link:titles.cx.red", consolewake: "link:titles.cx.console.0", consoleconnect: "link:titles.cx.console.1", consoleframes: "link:titles.cx.console.2" };
/** La clé du texte d'une ligne, dans apps/core/src/i18n/ecrans. */
export const labelKey = (label) => KEYS[label];
/** La clé de la phrase écrite dessous. */
export const noteKey = (label) => NOTES[label];
/** L'annonce d'un lecteur d'écran, une par étape : {i}, {n}, et {t}, le texte de la ligne. Un redémarrage se dit par son seul texte. */
export const SPOKEN_KEY = "link:titles.cx.dit";

const ROUTES = { computer: ["display", "connect", "frames"], console: ["consoleconnect", "consoleframes"], asleep: ["consolewake", "consoleconnect", "consoleframes"] };
/** now, done, plasterAccent, plasterFill, crystalAccent, crystalFill, line, light */
const look = (state, reduced) => state === "todo" ? [0, 0, 0, 0, 0, 0, 0, 0] : state === "done" ? [0, 1, 0, 1, 1, 1, 0, 0]
  : reduced ? [1, 0, 1, MARK.wash, 1, 1, MARK.reducedLineAlpha, 0] : [1, 0, 1, MARK.wash, 1, MARK.wash, MARK.lineAlpha, 1];
const part = (now, since, ms) => (ms <= 0 ? 1 : clamp((now - since) / ms));

class Line {
  constructor(label) { Object.assign(this, { from: look("todo"), to: look("todo"), since: 0, ms: 0, state: "todo", note: label, noteFrom: 0, noteTo: 0, noteSince: 0 }); }
  look(now) { const p = curve(OUT, part(now, this.since, this.ms)); return this.from.map((a, i) => a + (this.to[i] - a) * p); }
  go(to, now, ms) { if (to.some((v, i) => v !== this.to[i])) Object.assign(this, { from: this.look(now), to, since: now, ms }); }
  noteAlpha(now, ms) { return this.noteFrom + (this.noteTo - this.noteFrom) * part(now, this.noteSince, ms); }
  say(note, now, ms) {
    const to = note ? 1 : 0;
    if (to !== this.noteTo) { this.noteFrom = this.noteAlpha(now, ms); this.noteTo = to; this.noteSince = now; }
    if (note) this.note = note;
  }
  moving(now, ms) { return (now < this.since + this.ms && this.from.some((v, i) => v !== this.to[i])) || (this.noteFrom !== this.noteTo && now < this.noteSince + ms); }
}

export class Steps {
  /** @param route "computer", "console" (allumée) ou "asleep" (console en veille) */
  constructor(route = "computer", reduced = false) {
    this.labels = ROUTES[route]; this.lines = this.labels.map((l) => new Line(l)); this.count = this.labels.length;
    Object.assign(this, { reduced, shown: null, goal: 0, since: 0, restarting: false, again: false, over: false });
  }
  setReduced(on) { this.reduced = on; }
  /** Ce que le cœur annonce, dans n'importe quel ordre : "preparing", "connecting", "first_images" ou "restarting". */
  at(stage) {
    if (stage === "restarting") { this.restarting = true; return; }
    this.again ||= this.restarting; this.restarting = false;
    this.goal = stage === "preparing" ? 0 : (stage === "connecting" ? 1 : 2) - (MAX - this.count);
  }
  /** L'image est là : l'affichage s'arrête où il en est, sa lumière s'éteint. */
  picture() { this.over = true; }
  /** Ce qu'il faut montrer à l'heure `now`. `next` : millisecondes avant de rappeler ; 0, à la prochaine image ; Infinity, rien ne changera sans un appel. */
  tick(now) {
    const first = this.shown === null; if (!this.over) this.#advance(now);
    const shown = this.shown ?? 0, noteMs = this.reduced ? 0 : T.note, slow = now - this.since >= T.slow;
    this.lines.forEach((l, i) => {
      l.state = i < shown ? "done" : i === shown ? "now" : "todo";
      const to = look(l.state, this.reduced);
      if (this.over) { to[7] = 0; l.go(to, now, this.reduced ? 0 : T.end); return; }
      l.go(to, now, this.reduced || first ? 0 : T.next);
      l.say(l.state !== "now" ? null : this.restarting ? "restarting" : slow ? this.labels[i] : null, now, noteMs);
    });
    const at = MARK.lightFrom + (MARK.lightTo - MARK.lightFrom) * light(now);
    const rows = this.lines.map((l, i) => {
      const v = l.look(now), lit = v[7] > 0;
      return { now: v[0], done: v[1], plasterAccent: v[2], plasterFill: v[3], crystalAccent: v[4], crystalFill: v[5], line: v[6], light: v[7], from: lit ? clamp(at / LENGTH) : 0, to: lit ? clamp((at + MARK.lightLength) / LENGTH) : 0,
        noteAlpha: l.noteAlpha(now, noteMs), state: l.state, label: this.restarting && i === shown ? "restarting" : this.labels[i], note: l.note };
    });
    return { rows, count: this.count, current: shown, restarting: this.restarting, next: this.#next(now, shown, noteMs) };
  }
  #advance(now) {
    if (this.shown === null) { this.shown = 0; this.since = now; return; }
    const s = this.shown, next = this.goal < s || this.restarting ? this.goal : this.goal > s && now - this.since >= T.hold ? s + 1 : s;
    if (next !== s || this.again) this.since = now;
    this.again = false; this.shown = next;
  }
  #next(now, shown, noteMs) {
    if (this.lines.some((l) => l.moving(now, noteMs))) return 0;
    if (this.over) return Infinity;
    let next = Infinity;
    if (!this.reduced) { const at = ((now % T.loop) + T.loop) % T.loop; next = at < T.loop * T.pass ? 0 : T.loop - at; }
    if (this.goal !== shown) next = Math.min(next, this.since + T.hold - now);
    if (!this.restarting && now - this.since < T.slow) next = Math.min(next, this.since + T.slow - now);
    return Math.max(0, next);
  }
}

/** Appelle `draw(vue)` à chaque image utile, jamais quand rien ne bouge ni quand la page est cachée. `wake()` après chaque appel à `steps`. */
export function run(steps, draw) {
  let frame = 0, timer = 0, stopped = false;
  const tick = (now) => { frame = 0; const v = steps.tick(now); draw(v); if (stopped || frame) return; if (v.next <= 0) ask(); else if (v.next < Infinity) timer = setTimeout(ask, v.next); };
  const ask = () => { clearTimeout(timer); if (!stopped && !frame) frame = requestAnimationFrame(tick); };
  ask();
  return { wake: ask, stop() { stopped = true; cancelAnimationFrame(frame); clearTimeout(timer); } };
}

const NS = "http://www.w3.org/2000/svg";
/** La marque d'une étape, à poser devant son texte : elle en prend la couleur et la taille, et l'accent de la teinte (kybernow.css). */
export function stepMark(doc = document) {
  const el = (n, a) => { const e = doc.createElementNS(NS, n); for (const [k, v] of Object.entries(a)) e.setAttribute(k, v); return e; };
  const m = MARK.margin, cut = `M${X1} ${Y1}L${X2} ${Y2}`, svg = el("svg", { viewBox: `${-m} ${-m} ${48 + 2 * m} ${48 + 2 * m}`, "aria-hidden": "true", fill: "none", overflow: "visible" });
  svg.style.cssText = `width:${MARK.size}em;height:${MARK.size}em;overflow:visible`;
  svg.append(...HALVES.map((d) => el("path", { d, "stroke-width": MARK.outline })), el("path", { d: cut, "stroke-width": MARK.line, "stroke-linecap": "round" }), el("path", { d: cut, "stroke-width": MARK.light, "stroke-linecap": "round" }));
  const [, , line, lit] = svg.children;
  line.style.stroke = "var(--kn-accent)"; lit.style.stroke = "var(--kn-beam)"; lit.style.filter = MARK.glow.map((r) => `drop-shadow(0 0 ${r}px var(--kn-sheath))`).join(" ");
  return svg;
}
/** Pose l'état d'une ligne (`vue.rows[i]`) sur sa marque. */
export function paintMark(svg, row) {
  const [plaster, crystal, line, lit] = svg.children, ink = (e, accent, fill) => {
    const c = accent <= 0 ? "currentColor" : accent >= 1 ? "var(--kn-accent)" : `color-mix(in srgb, var(--kn-accent) ${(accent * 100).toFixed(1)}%, currentColor)`;
    e.style.stroke = c; e.style.fill = c; e.style.fillOpacity = fill;
  };
  ink(plaster, row.plasterAccent, row.plasterFill); ink(crystal, row.crystalAccent, row.crystalFill); line.style.opacity = row.line;
  const on = row.light > 0 && row.to > row.from; lit.style.display = on ? "" : "none";
  if (on) { lit.style.opacity = row.light; const at = (p) => `${+(X1 + (X2 - X1) * p).toFixed(2)} ${+(Y1 + (Y2 - Y1) * p).toFixed(2)}`; lit.setAttribute("d", `M${at(row.from)}L${at(row.to)}`); }
}
