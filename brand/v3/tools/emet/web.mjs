// CSS et modules pour les pages : Admin, client web, app Windows, installateurs, relais, site.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { programmes } from "./natif.mjs";
import { AVIS, CRISTAL, J, NOMS, S, T, TEINTES, TOUTES_TEINTES, V3, dessous, entrees, kebab, maj1 } from "../source.mjs";

const bezier = (c) => `cubic-bezier(${c.join(", ")})`;
const couleurs = (theme) => [...entrees(J.colors).map(([k, v]) => `  --kn-${kebab(k)}: ${v[theme]};`), ...["todo", "done"].map((k) => `  --kn-step-${k}: ${J.stepMark[k + maj1(theme)]};`)].join("\n");
const teinte = (t, theme) => entrees(J.tints[t]).filter(([, v]) => v.css).map(([k, v]) => `  --kn-${kebab(k)}: ${v[theme]};`).join("\n");
const bloc = (sel, ...corps) => `${sel} {\n${corps.join("\n")}\n}`;
const media = (s) => `@media (prefers-color-scheme: dark) {\n${s.replace(/^(?=.)/gm, "  ")}\n}`;

/** Les valeurs du mouvement, courbes dépliées, pour les modules web. */
const valeurs = () => {
  const courbe = (n) => J.curves[n].value, V = {};
  for (const [k, g] of entrees(J.motion)) {
    const d = (o) => Object.fromEntries(Object.entries(o).map(([a, b]) => [a, /curve$/i.test(a) ? courbe(b) : b && typeof b === "object" && !Array.isArray(b) ? d(b) : b]));
    V[k] = d(g);
  }
  V.block.curves = { beam: courbe("beam"), open: courbe("split"), close: courbe("join"), beamOff: courbe("out") };
  return V;
};

const voilee = (k) => J.fixed[k].value + Math.round(J.fixed[k].alpha * 255).toString(16).toUpperCase().padStart(2, "0");
/** Ce qui dépend du thème de l'endroit sans être une couleur : une image de jour ou de nuit s'écrit
    `--a: var(--kn-when-light) url(jour); --b: var(--kn-when-dark) url(nuit); background-image: var(--a, var(--b))`. */
const selon = (nuit) => `  --kn-veil: ${voilee(nuit ? "veilDark" : "veilLight")};\n  --kn-when-light: ${nuit ? "initial" : ""};\n  --kn-when-dark: ${nuit ? "" : "initial"};`;

function css() {
  const L = [`/* ${AVIS}`, "   Jetons de KyberNow 0.90 (direction Cristal). Clair d'office, sombre si le système le demande.", "   data-theme=\"light\" ou \"dark\" impose un thème, à la page ou à une zone ;",
    "   data-tint=\"spectre\" ou \"glacier\" choisit la teinte (\"rubis\" : consoles seulement). Une zone dont le thème diffère de celui", "   de la page porte les deux attributs. */"];
  const px = (g, p) => entrees(J[g]).map(([k, v]) => `  --kn-${p}-${kebab(k)}: ${v.value}px;`);
  L.push(bloc(":root,\n[data-theme='light']", "  /* Couleurs */", couleurs("light"), teinte("spectre", "light"), selon(false), "  color-scheme: light;"));
  L.push(bloc(":root",
    `  --kn-core: ${J.fixed.core.value};`,
    `  --kn-admin-plaster: ${J.fixed.adminPlasterLight.value};`,
    `  --kn-tile: linear-gradient(135deg, ${J.fixed.tileTop.value}, ${J.fixed.tileBottom.value});`,
    ...["sessionGlass", "sessionLine", "sessionFrontFill"].map((k) => `  --kn-${kebab(k)}: ${voilee(k)};`),
    `  --kn-menu-shadow: 0 14px 26px ${voilee("menuShadow")};`,
    "  /* Polices */", ...entrees(J.fonts).filter(([, v]) => v.family).map(([k, v]) => `  --kn-font-${k}: ${[v.family, ...v.fallback].map((n) => (/ /.test(n) ? `'${n}'` : n)).join(", ")};`),
    "  /* Rayons, et côté du coin coupé */", ...px("radii", "r"), ...px("chamfers", "cut"),
    "  /* Composants */", ...entrees(J.components).map(([k, v]) => `  --kn-${kebab(k)}: ${v.value}${/Scale$/.test(k) ? "em" : k === "iconStroke" ? "" : "px"};`),
    "  /* Mouvement (les gestes : mouvement.js, docs/mouvement.md) */", ...entrees(J.curves).map(([k, v]) => `  --kn-ease-${kebab(k)}: ${bezier(v.value)};`),
    `  --kn-t-hover: ${J.motion.component.hover}ms;`, `  --kn-t-enter: ${J.motion.component.enter}ms;`));
  const sombre = selon(true) + "\n  --kn-admin-plaster: " + J.fixed.adminPlasterDark.value + ";\n  color-scheme: dark;";
  L.push(media(bloc(":root:not([data-theme])", couleurs("dark"), teinte("spectre", "dark"), sombre)));
  L.push(bloc("[data-theme='dark']", couleurs("dark"), teinte("spectre", "dark"), sombre, "  color: var(--kn-text);"));
  for (const t of TOUTES_TEINTES) {
    L.push(bloc(`[data-tint='${t}']`, teinte(t, "light")));
    L.push(media(bloc(`:root:not([data-theme])[data-tint='${t}'],\n:root:not([data-theme]) [data-tint='${t}']:not([data-theme])`, teinte(t, "dark"))));
    L.push(bloc(`[data-theme='dark'][data-tint='${t}'],\n[data-theme='dark'] [data-tint='${t}']:not([data-theme])`, teinte(t, "dark")));
  }
  L.push("/* Styles de texte */", ...entrees(J.styles).map(([k, s]) => bloc(`.kn-${kebab(k)}`, ...[
    `  font-family: var(--kn-font-${s.font});`, `  font-weight: ${s.weight};`, `  font-stretch: ${s.width}%;`,
    s.size && `  font-size: ${s.size}px;`, s.relativeSize && `  font-size: ${s.relativeSize}em;`, `  letter-spacing: ${s.tracking ? s.tracking + "em" : "0"};`, s.leading && `  line-height: ${s.leading};`,
    "  font-variant-numeric: lining-nums tabular-nums;"].filter(Boolean))));
  return L.join("\n\n") + "\n";
}

const polices = () => `/* ${AVIS} Les fichiers : brand/v3/fonts/web. */\n` + entrees(J.fonts).filter(([, v]) => v.family).map(([, v]) =>
  bloc("@font-face", `  font-family: '${v.family}';`, `  src: url('../../fonts/web/${v.file}.woff2') format('woff2');`, `  font-weight: ${v.axes.wght.join(" ")};`, `  font-stretch: ${v.axes.wdth.map((x) => x + "%").join(" ")};`, "  font-display: block;")).join("\n\n") + "\n";

function symboles() {
  const crist = Object.fromEntries(Object.entries(CRISTAL).map(([p, m]) => [p, m]));
  return `// ${AVIS}
// Le symbole et les pictos en SVG, pour une page. Couleurs : les variables de
// kybernow.css, donc le thème et la teinte de l'endroit où ils sont posés ;
// seules les facettes du cristal sont fixes, d'où le paramètre \`tint\`.

const HALVES = ${JSON.stringify({ hautGauche: S.hautGauche, basDroite: S.basDroite })};
const FACETS = ${JSON.stringify(S.facettes)};
/** Chaque moitié à peine rentrée, sous ses facettes : le fond ne paraît pas entre deux facettes lissées. */
const UNDER = ${JSON.stringify({ hautGauche: dessous("hautGauche"), basDroite: dessous("basDroite") })};
const CRYSTAL = ${JSON.stringify(crist)};
const NAMES = ${JSON.stringify(NOMS)};

/** Le symbole d'un produit (station, link, share, admin, ou kybernow : la marque seule). \`label\` : le nom lu, sinon il est décoratif. */
export function mark(product = "link", tint = "spectre", { size = "1em", label = "" } = {}) {
  const admin = product === "admin", line = 'fill="none" stroke-linecap="round" d="M${S.coupe[0]} ${S.coupe[1]}L${S.coupe[2]} ${S.coupe[3]}"';
  const halves = Object.keys(HALVES).map((h) => CRYSTAL[product].includes(h)
    ? \`<path d="\${UNDER[h]}" fill="\${FACETS[h][tint][0][1]}"/>\` + FACETS[h][tint].map(([d, c]) => \`<path d="\${d}" fill="\${c}" stroke="\${c}" stroke-width="${S.facetteBord}"/>\`).join("")
    : \`<path d="\${HALVES[h]}" fill="var(--kn-\${admin ? "admin-plaster" : "plaster"})"/>\`).join("");
  const seam = admin ? \`<path \${line} stroke-width="${J.logo.adminSheath}" stroke="var(--kn-accent)"/>\`
    : \`<path \${line} stroke-width="${S.gaine}" stroke="var(--kn-sheath)"/><path \${line} stroke-width="${S.coeur}" stroke="${J.fixed.core.value}"/>\`;
  return \`<svg viewBox="${S.vue.join(" ")}" width="\${size}" height="\${size}" \${label ? \`role="img" aria-label="\${label}"\` : 'aria-hidden="true"'}>\${halves}\${seam}</svg>\`;
}
/** Le nom lu d'un produit. */
export const productName = (product) => NAMES[product];

/** Les pictos : grille de ${T.pictos.grille}, trait de ${T.pictos.trait}, bouts droits. */
export const ICONS = ${JSON.stringify(T.pictos.traces, null, 2)};
export const icon = (name, size = "${J.components.iconScale.value}em") => \`<svg viewBox="0 0 ${T.pictos.grille} ${T.pictos.grille}" width="\${size}" height="\${size}" fill="none" stroke="currentColor" stroke-width="${T.pictos.trait}" stroke-linejoin="miter" aria-hidden="true"><path d="\${ICONS[name]}"/></svg>\`;
`;
}

const typesSymboles = () => `// ${AVIS}
export type Product = ${Object.keys(CRISTAL).map((p) => `'${p}'`).join(" | ")}
export type Tint = ${TEINTES.map((t) => `'${t}'`).join(" | ")}
export type IconName = ${Object.keys(T.pictos.traces).map((p) => `'${p}'`).join(" | ")}
export function mark(product?: Product, tint?: Tint, options?: { size?: string | number; label?: string }): string
export function productName(product: Product): string
export const ICONS: Record<IconName, string>
export function icon(name: IconName, size?: string | number): string
`;

const typesMouvement = () => `// ${AVIS}
export type Direction = 1 | -1
export type Items = string | Iterable<Element>
export type Origin = Element | { left: number; top: number; right: number; bottom: number }
export type Area = { x: number; y: number; width: number; height: number }
export type Resume = { distance: number; fromEnd: boolean }
export type Plan = { width: number; height: number; chamfer: number; fromEnd: boolean; start: number; end: number; duration: number; curve: number[] }
export const V: Record<string, any>
export function curve(c: number[], x: number): number
export function origin(width: number, height: number, command?: Area): { fromEnd: boolean; start: number }
export function planOpen(o: { width: number; height: number; chamfer?: number; command?: Area; resume?: Resume; duration?: number }): Plan
export function planClose(o: { width: number; height: number; chamfer?: number; command?: Area; resume?: Resume }): Plan
export function planItem(plan: Plan, area: Area): { delay: number; duration: number; shift: number }
export function cascadeDelay(index: number, delay?: number): number
export function clip(fromEnd: boolean, chamfer: number, distance: string): string
export function setup(nonce?: string): void
export function isCalm(): boolean
export function open(el: HTMLElement, o?: { from?: Origin | null; chamfer?: number; items?: Items; duration?: number }): Promise<unknown>
export function close(el: HTMLElement, o?: { to?: Origin | null; chamfer?: number }): Promise<unknown>
export function swap(el: HTMLElement, render: () => void, o?: { direction?: Direction; items?: Items }): void
export function expand(el: HTMLElement, open: boolean): Promise<unknown>
export function marker(group: HTMLElement, el: HTMLElement, exact?: boolean): void
export function cascade(items: Iterable<Element>, o?: { direction?: Direction; shift?: number; delay?: number }): void
`;

const blocWeb = () => `// ${AVIS}
/** La stèle d'une console (docs/plongee.md) : longueurs en part de sa hauteur. */
export const STELE = ${JSON.stringify(Object.fromEntries(entrees(J.stele)), null, 1)}
/** Le démarrage (docs/mouvement.md) : temps en millisecondes depuis la première image de l'app. */
export const STARTUP = ${JSON.stringify(Object.fromEntries(entrees(J.startup).filter(([k]) => k !== "images")), null, 1)}
/** Les signes des boutons de manette : grille de 24, trait de ${T.boutons.trait}. */
export const BUTTON_SIGNS = ${JSON.stringify(T.boutons.traces, null, 1)}
/** Ce que montre chaque appareil pour chaque bouton : un texte, « @nom » pour un signe, « x.nom » pour un texte à traduire. */
export const BUTTON_LEGEND = ${JSON.stringify(T.boutons.legende, null, 1)}
`;
const typesBloc = () => `// ${AVIS}
export const STELE: any
export const STARTUP: any
export const BUTTON_SIGNS: Record<string, string>
export const BUTTON_LEGEND: Record<string, Record<string, string>>
`;

const typesPlongee = () => `// ${AVIS}
export type Place = { x: number; y: number; side: number }
export type Rect = { x: number; y: number; width: number; height: number }
export type Shape = 'block' | 'stele'
export type Tint = 'spectre' | 'glacier' | 'rubis'
export type Phase = 'rest' | 'lighting' | 'waiting' | 'opening' | 'inside' | 'handing' | 'gone' | 'closing' | 'dimming'
export type Look = { shape?: Shape; tint?: Tint; dark?: boolean; place: Place }
export type Frame = { n: Float32Array; width: number; height: number; fade: number; cover: number; program: 'live' | 'pictures' | 'still'; phase: Phase; capture: boolean; moving: boolean }
export function homeAt(first: boolean, ms: number): { opacity: number; shift: number }
export const EDGE_MOVE: number
export function edgePlace(edge: 'left' | 'right', width: number, height: number): Place
export const THUMBNAIL: number
export function textureNames(program: 'live' | 'pictures', look: { shape: Shape; tint: Tint; dark: boolean }): Record<string, string>
export function thumbnail(url: (name: string) => string, look?: { shape?: Shape; tint?: Tint; dark?: boolean; alive?: boolean }): HTMLImageElement
export class Block {
  constructor(look: Look)
  readonly phase: Phase
  readonly place: Place
  readonly program: 'live' | 'pictures' | 'still'
  /** De 0, fermé, à 1, entièrement ouvert. */
  readonly opening: number
  setSurface(width: number, height: number, scale: number): void
  setReduced(on: boolean): void
  setDark(dark: boolean): void
  setLook(shape: Shape, tint: Tint): void
  setVeil(veil: number): void
  setFixed(on: boolean): void
  setPictures(on: boolean): void
  setStill(on: boolean): void
  setStage(area: Rect | null): void
  setPicture(size: [number, number] | null): void
  setPlace(place: Place): void
  moveTo(place: Place, ms: number): void
  setAlive(on: boolean): void
  setLife(life: number, ms: number): void
  ajar(share: number, ms: number): void
  setPart(part: number, ms: number): void
  pointer(x: number | null, y?: number): boolean
  lean(x: number, y: number, now?: boolean): boolean
  step(n: number, of: number): void
  beam(share: number, ms: number): void
  open(): void
  videoReady(): void
  close(to?: Place): void
  pose(beam: number, opening: number): void
  startup(kind: 'normal' | 'first' | 'title', from: Place, to: Place): void
  rendered(ms: number): boolean
  tick(now: number): Frame
}
export class BlockView {
  constructor(el: HTMLElement, options: Look & { url: (name: string) => string; veil?: number; fixed?: boolean; pictures?: boolean; still?: boolean })
  readonly block: Block
  readonly canvas: HTMLCanvasElement
  readonly ready: Promise<void>
  onphase?: (phase: Phase) => void
  onframe?: (frame: Frame) => void
  picture(source: string | HTMLImageElement | HTMLVideoElement | ImageBitmap | null): Promise<void>
  follow(el?: HTMLElement): this
  draw(): void
  destroy(): void
}
`;

const typesEtapes = () => `// ${AVIS}
export type Route = 'computer' | 'console' | 'asleep'
export type Stage = 'preparing' | 'connecting' | 'first_images' | 'restarting'
export type Label = 'display' | 'connect' | 'frames' | 'restarting' | 'consolewake' | 'consoleconnect' | 'consoleframes'
export type Row = {
  now: number; done: number; plasterAccent: number; plasterFill: number; crystalAccent: number; crystalFill: number; line: number; light: number; from: number; to: number
  noteAlpha: number; state: 'todo' | 'now' | 'done'; label: Label; note: Label
}
export type View = { rows: Row[]; count: number; current: number; restarting: boolean; next: number }
export const SPOKEN_KEY: string
export function labelKey(label: Label): string
export function noteKey(label: Label): string
export function light(now: number): number
export class Steps {
  constructor(route?: Route, reduced?: boolean)
  setReduced(on: boolean): void
  at(stage: Stage): void
  picture(): void
  tick(now: number): View
}
export function run(steps: Steps, draw: (view: View) => void): { wake(): void; stop(): void }
export function stepMark(doc?: Document): SVGSVGElement
export function paintMark(svg: SVGSVGElement, row: Row): void
`;

export function web() {
  const ligne = 'import { V } from "./valeurs.mjs";\n', source = readFileSync(join(V3, "source/web/mouvement.mjs"), "utf8");
  if (!source.includes(ligne)) throw new Error("source/web/mouvement.mjs : import des valeurs introuvable");
  const mouvement = `// ${AVIS} (source/web/mouvement.mjs)\n` + source.replace(ligne, `\n/** Durées, distances et courbes (source/jetons.json, « motion »). */\nexport const V = ${JSON.stringify(valeurs(), null, 1).replace(/\[\s+(-?[\d.]+(?:,\s+-?[\d.]+)*)\s+\]/g, (_, x) => "[" + x.replace(/\s+/g, " ") + "]")};\n`);
  // La plongée : son calcul prend ses valeurs ici, ses programmes de brand/v3/source/plongee, ses courbes de mouvement.js.
  const lignes = ['import { V, STELE, STARTUP, DIVE, GROUND, PROGRAMS } from "./valeurs.mjs";\n', 'import { curve } from "./mouvement.mjs";\n', 'import { light } from "./etapes.mjs";\n'], dive = readFileSync(join(V3, "source/web/plongee.mjs"), "utf8"), P = programmes();
  for (const l of lignes) if (!dive.includes(l)) throw new Error("source/web/plongee.mjs : import des valeurs introuvable");
  const fond = Object.fromEntries(["light", "dark"].map((t) => [t, [1, 3, 5].map((i) => +(parseInt(J.colors.background[t].slice(i, i + 2), 16) / 255).toFixed(6))]));
  const plongee = `// ${AVIS} (source/web/plongee.mjs)\n` + dive.replace(lignes[0], () => `import { STARTUP, STELE } from "./bloc.js";\nimport { light } from "./etapes.js";\nimport { V, curve } from "./mouvement.js";\n\n/** La teinte dans le cristal ; celle des consoles n'est jamais vivante. */\nconst DIVE = ${JSON.stringify(Object.fromEntries(TOUTES_TEINTES.map((t) => [t, J.tints[t].dive ?? [0, 0, 0]])))};\nconst GROUND = ${JSON.stringify(fond)};\n/** Les programmes de dessin, communs à toutes les plateformes (source/plongee). */\nconst PROGRAMS = { live: ${JSON.stringify(P.bloc)}, pictures: ${JSON.stringify(P.images)} };\n`).replace(lignes[1], "").replace(lignes[2], "");
  const pas = ['import { V, MARK, HALVES } from "./valeurs.mjs";\n', 'import { curve } from "./mouvement.mjs";\n'], etapes = readFileSync(join(V3, "source/web/etapes.mjs"), "utf8");
  for (const l of pas) if (!etapes.includes(l)) throw new Error("source/web/etapes.mjs : import des valeurs introuvable");
  const marches = `// ${AVIS} (source/web/etapes.mjs)\n` + etapes.replace(pas[0], () => `import { V, curve } from "./mouvement.js";\n\n/** La marque d'une étape (source/jetons.json, « stepMark ») et les moitiés du symbole. */\nconst MARK = ${JSON.stringify(Object.fromEntries(entrees(J.stepMark).filter(([, v]) => typeof v !== "string")))};\nconst HALVES = ${JSON.stringify([S.hautGauche, S.basDroite])};\n`).replace(pas[1], "");
  return { "web/etapes.js": marches, "web/etapes.d.ts": typesEtapes(), "web/plongee.js": plongee, "web/plongee.d.ts": typesPlongee(), "web/kybernow.css": css(), "web/polices.css": polices(), "web/mouvement.js": mouvement, "web/mouvement.d.ts": typesMouvement(), "web/bloc.js": blocWeb(), "web/bloc.d.ts": typesBloc(), "web/symboles.js": symboles(), "web/symboles.d.ts": typesSymboles() };
}
