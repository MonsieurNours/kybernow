// Chaque valeur de source/jetons.json, retrouvée dans les maquettes : une ligne
// par jeton, et un essai qui échoue si un jeton n'a pas la sienne. Une valeur
// abîmée (un rayon, une graisse, une durée) ne passe pas.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { CRISTAL, lis, scripts } from "../tools/maquette.mjs";
import { aPlat, J, V3, VECTEURS, entrees } from "../tools/source.mjs";

const F = Object.fromEntries(["style.css", "session.css", "titres.css", "systeme.css", "mouvement.js", "moteur.js", "session.js", "computer.js", "link.js"].map((f) => [f, lis(f)]));
/** Comme les maquettes écrivent un nombre : « .45 », et « 14.500 » pour certains demis. */
const c = (v) => String(v).replace(/^(-?)0\./, "$1.");
const S = "style.css", SE = "session.css", M = "mouvement.js", MO = "moteur.js";
const px = (avant, apres = "") => (v) => `${avant}${v}px${apres}`;

/** Compare un groupe à sa table : jeton → [fichier, valeur → extrait attendu]. */
function groupe(nom, valeurs, table) {
  test(`${nom} : chaque valeur est dans les maquettes`, () => {
    assert.deepEqual(Object.keys(valeurs).sort(), Object.keys(table).sort(), `${nom} : un jeton n'a pas sa ligne ici, ou l'inverse`);
    for (const [k, [f, extrait]] of Object.entries(table)) { const e = extrait(valeurs[k]); assert.ok(F[f].includes(e), `${nom}.${k} : « ${e} » absent de ${f}`); }
  });
}
const valeurs = (g) => Object.fromEntries(entrees(J[g]).map(([k, v]) => [k, v.value]));

groupe("radii", valeurs("radii"), {
  knob: [S, px(".inter i{position:absolute;left:7px;top:13px;width:18px;height:18px;border-radius:", ";")], control: [S, px("min-height:var(--h);padding:0 18px;border-radius:", ";")], toggle: [S, px(".inter::before{content:'';width:46px;height:26px;border-radius:", ";")],
  row: [SE, px(".ks-profils button{position:relative;display:flex;gap:.8em;align-items:flex-start;padding:.72em .9em;border-radius:", ";")], group: [S, px(".choix{display:flex;padding:3px;border-radius:", ";")], field: [S, px("height:46px;padding:0 14px;border:0;border-radius:", ";")],
  window: [S, px(".cadre>.boite>.ecran{background:var(--e0);color:var(--g);border-radius:", ";")], panel: ["systeme.css", px(".y-flot{position:absolute;z-index:10;width:392px;overflow:hidden;border-radius:", ";")], card: [S, px(".dalle{background:var(--e2);border-radius:", ";")], dot: [S, px("width:.62em;height:.62em;border-radius:", ";")],
});
groupe("chamfers", valeurs("chamfers"), {
  // 9,9 = 7 × √2 : le dégradé à 315° du bouton principal commence à 7 points du coin.
  primaryButton: [S, (v) => `linear-gradient(315deg,transparent ${Math.round((v / Math.SQRT2) * 100) / 100}px,`], notice: ["session.js", (v) => `Mouv.ouvre(AV,{co:${v},`],
  sessionButton: [SE, (v) => `clip-path:polygon(0 0,100% 0,100% calc(100% - ${v}px),calc(100% - ${v}px) 100%,0 100%);transition`], session: [SE, px("--bh:60px;--co:", ";")], sessionCard: [SE, px("padding:1.7em 1.7em 1.6em;--co:", "}")], touchDrawer: [SE, px("[data-app=tactile]>.ks-barre{--co:", ";")],
  sheet: ["computer.js", (v) => `co:tel?0:${v},`], tvSession: [SE, px("--bh:142px;--co:", "}")], tvPanel: [SE, px("width:33em;--co:", ";")], tvCard: [SE, px("[data-app=tele] .ks-carte{--co:", ";")],
});
groupe("components", valeurs("components"), {
  buttonHeight: [S, px(".bt{--h:", ";")], buttonPadding: [S, px("min-height:var(--h);padding:0 ", ";")], buttonSmallPadding: [S, px(".bt.pt{font-size:14.500px;padding:0 ", "}")], buttonLargeHeight: [S, px(".bt.gr{--h:", ";")], buttonLargePadding: [S, px("--h:54px;font-size:17px;padding:0 ", "}")],
  buttonBarePadding: [S, px(".bt.nu{box-shadow:none;padding:0 ", ";")], choicePadding: [S, px(".choix{display:flex;padding:", ";")], fieldHeight: [S, px(".champ input{width:100%;height:", ";")], fieldPadding: [S, px("height:46px;padding:0 ", ";")], toggleWidth: [S, px(".inter::before{content:'';width:", ";")],
  toggleHeight: [S, px("content:'';width:46px;height:", ";border-radius:7px")], toggleKnob: [S, (v) => `top:13px;width:${v}px;height:${v}px;`], toggleTravel: [S, px("[aria-checked=true] i{transform:translateX(", ");")], focusWidth: [S, px(".v-focus{outline:", " solid")], focusGap: [S, px("solid var(--s);outline-offset:", "}")],
  iconStroke: [S, (v) => `stroke:currentColor;stroke-width:${v};`], iconScale: [S, (v) => `.pic{width:${v}em;height:${v}em;`], dotScale: [S, (v) => `width:${c(v)}em;height:${c(v)}em;border-radius:2px`],
});
groupe("mixes", valeurs("mixes"), { hover: [S, (v) => `.bt.v-survol{background:color-mix(in srgb,var(--g) ${v * 100}%,`], press: [S, (v) => `.bt.v-appui{background:color-mix(in srgb,var(--g) ${v * 100}%,`], fillPress: [S, (v) => `.bt.pr.v-appui{--c:color-mix(in srgb,var(--sa) ${v * 100}%,#000)`] });

test("styles : chaque valeur est dans les maquettes", () => {
  // Pour chaque style, ses extraits ; `police` et `largeur` d'office (Archivo, 100) viennent de `body`.
  const T = {
    title: (s) => [`h1,h2,h3{font-weight:${s.weight};font-stretch:${s.width}%;letter-spacing:${c(s.tracking)}em;line-height:${s.leading};`], body: (s) => [`font:${s.weight} ${s.size}px/${s.leading} var(--f)`], strong: (s) => [`b{font-weight:${s.weight}}`],
    button: (s) => [`border-radius:6px;font-weight:${s.weight};font-size:${s.size}px;`], buttonSmall: (s) => [`.bt.pt{font-size:${s.size}00px;`, `border-radius:6px;font-weight:${s.weight};`], buttonLarge: (s) => [`--h:54px;font-size:${s.size}px;`, `border-radius:6px;font-weight:${s.weight};`], buttonBare: (s) => [`padding:0 12px;font-weight:${s.weight};`, `border-radius:6px;font-weight:600;font-size:${s.size}px;`],
    choice: (s) => [`font-size:${s.size}00px;font-weight:${s.weight};text-align:center`], field: (s) => [`var(--l2);font-size:${s.size}px}`, `font:${s.weight} 16px`], fieldLabel: (s) => [`.champ>span{display:block;font-size:${s.size}px;font-weight:${s.weight};`], code: (s) => [`.code{display:inline-flex;gap:5px;font:${s.weight} ${s.size}px/${s.leading} var(--mono)`],
    measure: (s) => [`.mono{font-family:var(--mono);font-size:${c(s.relativeSize)}em;letter-spacing:${c(s.tracking)}em}`, `font:${s.weight} 16px`],
  };
  const styles = Object.fromEntries(entrees(J.styles));
  assert.deepEqual(Object.keys(styles).sort(), Object.keys(T).sort());
  for (const [k, s] of Object.entries(styles)) {
    for (const e of T[k](s)) assert.ok(F[S].includes(e), `${k} : « ${e} » absent de style.css`);
    assert.equal(s.font, ["code", "measure"].includes(k) ? "mono" : "text", `${k} : police`);
    assert.equal(s.width, k === "title" ? 125 : 100, `${k} : largeur`);
    if (!["title", "measure"].includes(k)) assert.equal(s.tracking, 0, `${k} : interlettrage`);
  }
  for (const f of ["text", "mono"]) assert.ok(F[S].includes(`${f === "text" ? "--f:" : "--mono:'"}${J.fonts[f].family}`), `famille ${f}`);
});

test("choix actif : blanc en clair, relief en sombre", () => {
  assert.ok(F[S].includes(".choix [aria-checked=true]{background:var(--e3);") && F[S].includes(":root:not(.sombre) .choix [aria-checked=true]{background:#fff}"));
  assert.deepEqual([J.colors.choiceActive.light, J.colors.choiceActive.dark], ["#FFFFFF", J.colors.relief.dark]);
});

const plat = Object.fromEntries(aPlat(J.motion).map(({ nom, valeur }) => [nom, valeur]));
const NOM_COURBE = { out: "SORTIE", sym: "SYM" }, SO = (v) => `easing:${NOM_COURBE[v]}`;
groupe("motion", plat, {
  openMin: [M, (v) => `Math.min(420,${v}+`], openPerPoint: [M, (v) => `(W+H)*${c(v)})`], openMax: [M, (v) => `Math.min(${v},250`], openCurve: [M, (v) => `{duration:ms,easing:${NOM_COURBE[v]}`], openStartAlone: [M, (v) => `bas:false,d0:${v}}`], openStartMin: [M, (v) => `Math.max(${v},(p>`], openStartShare: [M, (v) => `:x+y)*${c(v)})`],
  openItemsDuration: [M, (v) => `{duration:${v},delay:Math.max(0,p)`], openItemsDelayShare: [M, (v) => `*ms*${c(v)},easing`], openItemsShift: [M, (v) => `\${-${v}*s}px \${-${v}*s}px`], openItemsMaxCount: [M, (v) => `.m-fantome')).slice(0,${v})`], openItemsCurve: [M, SO],
  closeDuration: [M, (v) => `{duration:${v},easing:SYM,fill`], closeCurve: [M, (v) => `{duration:170,easing:${NOM_COURBE[v]},fill`], closeEndShare: [M, (v) => `g.d0*${c(v)}+`],
  swapDuration: [M, (v) => `h1+'px'],width:[w0+'px',w1+'px']},{duration:${v},easing:SORTIE}`], swapCurve: [M, SO], swapLeaveDuration: [M, (v) => `{duration:${v},easing:'linear'`], swapLeaveShift: [M, (v) => `\${-${v}*s}px 0px`], swapSizeThreshold: [M, (v) => `Math.abs(h1-h0)>${v}||`], swapEnterDelay: [M, (v) => `delai:${v},dx`], swapEnterShift: [M, (v) => `delai:12,dx:${v}}`],
  expandOpen: [M, (v) => `ouvert?${v}:170`], expandOpenCurve: [M, (v) => `ouvert?${NOM_COURBE[v]}:SYM`], expandClose: [M, (v) => `ouvert?260:${v}`], expandCloseCurve: [M, (v) => `ouvert?SORTIE:${NOM_COURBE[v]}`], expandEnterDelay: [M, (v) => `{dx:0,delai:${v}}`],
  markerDuration: [M, (v) => `p[3]+'px']},{duration:${v},easing:SORTIE}`], markerCurve: [M, SO],
  cascadeDuration: [M, (v) => `'0px 0px']},{duration:${v},delay:(o.delai`], cascadeCurve: [M, SO], cascadeStep: [M, (v) => `Math.min(i*${v},`], cascadeMaxDelay: [M, (v) => `Math.min(i*22,${v})`], cascadeShift: [M, (v) => `x=o.dx??${v};`], cascadeMaxCount: [M, (v) => `filter(visible).slice(0,${v})`],
  reducedOpen: [M, (v) => `{opacity:[0,1]},{duration:${v}}`], reducedClose: [M, (v) => `{opacity:[1,0]},{duration:${v},`],
  frontThickness: [M, (v) => `width:3200px;height:${v}px;`], frontInset: [M, (v) => `calc(var(--m-d)/2 - ${v}px)`], frontGlow1Blur: [M, (v) => `box-shadow:0 0 ${v}px 1px var(--gaine`], frontGlow1Spread: [M, (v) => `0 0 10px ${v}px var(--gaine`], frontGlow1Alpha: [M, (v) => (v === 1 ? "0 0 10px 1px var(--gaine" : "?")],
  frontGlow2Blur: [M, (v) => `,0 0 ${v}px 4px color-mix`], frontGlow2Spread: [M, (v) => `,0 0 34px ${v}px color-mix`], frontGlow2Alpha: [M, (v) => `var(--gaine,#6D5BFF) ${v * 100}%`], frontFadeFrom: [M, (v) => (v === 0.5 ? "{opacity:[1,1,0]}" : "?")],
  blockBeam: [MO, (v) => `{feu=${v},ouv=690}`], blockOpen: [MO, (v) => `ouv=${v}}={}){if(src)`], blockClose: [MO, (v) => `{ouv=${v}}={}`], blockCloseMinShare: [MO, (v) => `ouv*Math.max(${c(v)},this.v.ouv)`], blockBeamOff: [MO, (v) => `{feu:0,...but},${v},E_SORT`], blockReducedBeam: [MO, (v) => (v === 0 ? "if(CALME.matches){this.set({feu:1})" : "?")],
  blockReducedOpen: [MO, (v) => `this.vers({ouv:1},${v})`], blockReducedClose: [MO, (v) => `CALME.matches?${v}:ouv`], blockWake: [MO, (v) => `CALME.matches?1:${v})`], blockCrossfade: [MO, (v) => `fondu(ms=${v})`],
  stepsLoop: ["link.js", (v) => `CX={boucle:${v},`], stepsPass: ["titres.css", (v) => `${v * 100}%,100%{stroke-dashoffset`], stepsCurve: ["titres.css", (v) => `cubic-bezier(${J.curves[v].value.map(c).join()})}82%`], stepsNext: ["titres.css", (v) => `transition:color ${c(v / 1000)}s var(--sortie)`],
  stepsBeam: ["link.js", (v) => `i?${v}:pos.s?460`], stepsFirstBeam: ["link.js", (v) => `460:${v},E_SORT`], stepsEnd: ["link.js", (v) => `CALME.matches?0:${v},E_TRAIT`], stepsHold: ["link.js", (v) => `mini:${v},`], stepsSlow: ["link.js", (v) => `long:${v},`], stepsNote: ["titres.css", (v) => `opacity:0;transition:opacity ${c(v / 1000)}s}`],
  componentHover: [S, (v) => `transition:background ${c(v / 1000)}s,box-shadow ${c(v / 1000)}s,color`], componentEnter: [S, (v) => `.monte{animation:monte ${c(v / 1000)}s var(--sortie)`],
});

test("mouvement réduit : deux fondus, le reste tout de suite", () => {
  const r = VECTEURS.reduit, R = J.motion.reduced;
  assert.deepEqual(r.ouvre, [{ duree: R.open, opacite: [0, 1] }]);
  assert.deepEqual(r.ferme, [{ duree: R.close, opacite: [1, 0] }]);
  for (const g of ["passe", "deplie", "cascade", "repere"]) assert.deepEqual(r[g], [], g);
  assert.deepEqual([r.deplieVisible, r.replieVisible], [true, false]);
});

test("empreintes : mouvement.js relevé, polices, liste des scripts", () => {
  const e = JSON.parse(readFileSync(join(V3, "source/empreintes-maquettes.json"), "utf8")), sha = (f) => createHash("sha256").update(readFileSync(f)).digest("hex").slice(0, 16);
  assert.equal(sha(join(CRISTAL, "mouvement.js")), e["mouvement.js"], "mouvement.js a changé : relancer releve-mouvement.mjs, puis noter sa nouvelle empreinte");
  for (const [f, h] of Object.entries(e.fonts)) assert.equal(sha(join(V3, "fonts", f)), h, `police ${f}`);
  assert.ok(scripts().length > 20);
});
