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

/** Les scripts des maquettes, dans l'ordre où index.html les charge : les textes, puis le commun et les scènes. */
const SCENES = ["plongee", "mouvement", "moteur", "schemas", "installer", "linkinstall", "barre", "link", "computer", "admin", "relay", "site", "identite", "session", "parcours", "jeux", "suite", "portail", "demarrage", "linkos", "deck", "coque"];
export function scripts() {
  const l = [...lis("index.html").matchAll(/<script src="([\w-]+)\.js"/g)].map((m) => m[1]);
  const inconnus = l.filter((f) => !/^textes(-|$)/.test(f) && !SCENES.includes(f));
  // Une scène nouvelle peut apporter des pictos, des signes ou des teintes : on la relit avant de l'ajouter ici.
  if (inconnus.length) throw new Error(`script inconnu dans index.html : ${inconnus.join(", ")} (à relire, puis à ajouter à SCENES dans maquette.mjs)`);
  for (const f of SCENES) if (!l.includes(f)) throw new Error(`script absent de index.html : ${f}`);
  return l;
}

/** moteur.js : contours, facettes, pictos, courbes, symbole(). */
export function moteur() {
  const c = bac();
  const m = vm.runInContext(lis("moteur.js") + "\n;({S_MG,S_BD,FACETTES,P,COURBES,SIL_G,SIL_D,symbole,bez})", c);
  // D'autres scènes ajoutent leurs pictos à la même table, dans l'ordre de index.html : le dernier dessin d'un nom est celui
  // que toutes les scènes montrent (« oeil », « clavier », « etoile », « cadenas » y sont dessinés plusieurs fois). Les
  // commandes en session copient la table au passage (`PSession`), avant les scènes chargées après elles.
  const ajoute = (f) => { for (const [, o] of lis(f).matchAll(/Object\.assign\(P,(\{.*?\})\)/gs)) Object.assign(m.P, vm.runInNewContext(`(${o})`)); };
  for (const f of scripts().filter((f) => !/^textes/.test(f) && f !== "moteur")) { if (f === "session") m.PSession = { ...m.P }; ajoute(f + ".js"); }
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
  const m = lis("session.js").match(/const SP=(\{.*?\});?\nconst ic=/s);
  return vm.runInNewContext(`(${m[1]})`, { P });
}

/** demarrage.js : les signes des boutons de manette, et ce que chaque appareil montre. */
export function boutons() {
  const src = lis("demarrage.js"), t = src.match(/const TRAITS=(\{.*?\});/s)[1], b = src.match(/const BOUTONS=(\{.*?\});/s)[1];
  const TRAITS = vm.runInNewContext(`(${t})`);
  // Dans la légende, un signe dessiné est noté « @nom ».
  return { traits: TRAITS, legende: vm.runInNewContext(`(${b})`, { signe: (n) => "@" + n, signe2: (n) => "@" + n }) };
}

/** Les textes, une fois tous les fichiers chargés : { fr, en }, avec ceux rangés à part (`session`, `demarrage`, `jeux`) sous leur nom. */
export function textes() {
  const c = bac({ langue: () => "fr" });
  for (const f of scripts().filter((f) => /^textes/.test(f)))
    vm.runInContext(lis(f + ".js"), c, { filename: f + ".js" });
  const T = vm.runInContext("JSON.stringify(Object.fromEntries(['fr','en'].map(l=>[l,{...TEXTES[l],...Object.fromEntries(Object.keys(window).filter(k=>/^TEXTES_/.test(k)).map(k=>[{TEXTES_SESSION:'session',TEXTES_D:'demarrage',TEXTES_JEUX:'jeux'}[k]??k,window[k][l]]))}])))", c);
  return JSON.parse(T);
}
