// Lit les maquettes validées (docs/refonte-0.90/cristal) sans navigateur : les
// variables de style.css et les tracés de moteur.js et de barre.js, évalués
// dans un bac à sable où le document n'existe pas. Sert aux essais (la source
// de brand/v3 doit rester égale aux maquettes) et à textes.mjs.
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import vm from "node:vm";

export const RACINE = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..");
export const CRISTAL = join(RACINE, "docs/refonte-0.90/cristal");
export const lis = (f) => readFileSync(join(CRISTAL, f), "utf8");

/** Les variables CSS du bloc ouvert par `selecteur` (texte exact, accolade comprise). */
export function variables(css, selecteur) {
  const i = css.indexOf(selecteur + "{");
  if (i < 0) throw new Error(`sélecteur absent de style.css : ${selecteur}`);
  const bloc = css.slice(i + selecteur.length + 1, css.indexOf("}", i));
  return Object.fromEntries([...bloc.matchAll(/--([\w-]+):([^;]+)/g)].map((m) => [m[1], m[2].trim()]));
}

const FAUX = () => new Proxy(function () {}, { get: (_, k) => (k === Symbol.toPrimitive ? () => "" : k === "matches" ? false : k === Symbol.iterator ? function* () {} : FAUX()), apply: () => FAUX(), construct: () => FAUX(), set: () => true });

function bac(plus = {}) {
  const w = { ...plus };
  const d = FAUX();
  Object.assign(w, { document: d, matchMedia: () => ({ matches: false }), localStorage: { getItem: () => null, setItem() {} }, console, encodeURIComponent, setTimeout: () => 0, addEventListener() {}, Audio: FAUX(), Image: FAUX(), ResizeObserver: FAUX(), WebSocket: undefined });
  w.window = w;
  return vm.createContext(w);
}

/** moteur.js : contours, facettes, pictos, courbes, symbole(). */
export function moteur() {
  const c = bac();
  const m = vm.runInContext(lis("moteur.js") + "\n;({S_MG,S_BD,FACETTES,P,COURBES,SIL_G,SIL_D,symbole,bez})", c);
  // D'autres scènes ajoutent leurs pictos à la même table, dans l'ordre de index.html : le dernier dessin d'un nom est celui
  // que toutes les scènes montrent (« oeil », « clavier », « etoile » y sont dessinés plusieurs fois).
  for (const f of ["schemas.js", "link.js", "site.js"]) for (const [, o] of lis(f).matchAll(/Object\.assign\(P,(\{.*?\})\)/gs)) Object.assign(m.P, vm.runInNewContext(`(${o})`));
  return m;
}

/** barre.js : le module des icônes système seul (il ne dépend de rien). */
export function iconesSysteme() {
  const src = lis("barre.js");
  const a = src.indexOf("const Yic="), b = src.indexOf("})();", a);
  const yp = src.match(/const YP=(\{.*?\});/s);
  return { Yic: vm.runInNewContext(src.slice(a, b + 5).replace("const Yic=", "")), YP: vm.runInNewContext(`(${yp[1]})`) };
}

/** session.js : les pictos des commandes en session (certains reprennent ceux de moteur.js). */
export function pictosSession(P) {
  const m = lis("session.js").match(/const SP=(\{.*?\});/s);
  return vm.runInNewContext(`(${m[1]})`, { P });
}

/** Les textes, une fois tous les fichiers chargés : { fr, en }, avec ceux de la session sous `session`. */
export function textes() {
  const c = bac({ langue: () => "fr" });
  for (const f of ["textes", "textes-plus", "textes-site2", "textes-reglages", "textes-session", "textes-titres", "textes-acces", "textes-systeme"])
    vm.runInContext(lis(f + ".js"), c, { filename: f + ".js" });
  const T = vm.runInContext("JSON.stringify({fr:{...TEXTES.fr,session:TEXTES_SESSION.fr},en:{...TEXTES.en,session:TEXTES_SESSION.en}})", c);
  return JSON.parse(T);
}
