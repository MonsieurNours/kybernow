// Essais du socle visuel, sans navigateur ni paquet : node --test "brand/v3/tests/*.test.mjs"
//   1. la source est restée égale aux maquettes validées ;
//   2. tout ce qui est produit est à jour (textes, copies, images, catalogues) ;
//   3. le calcul du mouvement pour les pages suit les relevés de la maquette.
// Le même calcul en Rust a ses essais dans apps/core/rules/src/motion ; la
// comparaison image par image avec les maquettes : tools/planche.mjs (Chrome).
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { chemin, ETATS, TAILLES } from "../tools/icones-systeme.mjs";
import { ecarts, empreintes, PRODUITS } from "../tools/generer.mjs";
import { empreinte, empreintesEntrees } from "../tools/images.mjs";
import { boutons, CRISTAL, iconesSysteme, lis, moteur, pictosSession, variables } from "../tools/maquette.mjs";
import { commandes, C, CRISTAL as MOITIES, J, logo, S, T, TEINTES, V3, VECTEURS, entrees } from "../tools/source.mjs";
import { empreintesRendus } from "../tools/rendus.mjs";
import { catalogues, ecartsTextes } from "../tools/textes.mjs";

const css = lis("style.css"), sys = lis("systeme.css"), m = moteur();
const couleur = (c) => { const h = c.trim().toUpperCase(); return /^#[0-9A-F]{3}$/.test(h) ? "#" + [...h.slice(1)].map((x) => x + x).join("") : h; };
const bezier = (s) => s.match(/cubic-bezier\(([^)]*)\)/)[1].split(",").map(Number);
/** Deux tracés, comparés point par point. */
const memeTrace = (a, b, quoi) => {
  const [x, y] = [commandes(a), commandes(b)];
  assert.equal(x.length, y.length, quoi);
  x.forEach(([c, ...v], i) => { assert.equal(c, y[i][0], quoi); v.forEach((n, k) => assert.ok(Math.abs(n - y[i][k + 1]) < 1e-6, `${quoi} : ${n} au lieu de ${y[i][k + 1]}`)); });
};

test("couleurs égales à style.css, clair et sombre", () => {
  const themes = { light: variables(css, ":root"), dark: variables(css, ".sombre,.nuit") };
  for (const [theme, v] of Object.entries(themes)) {
    for (const [k, c] of entrees(J.colors)) if (c.css) assert.equal(c[theme], couleur(v[c.css]), `${k}, ${theme}`);
    for (const c of Object.values(J.tints.spectre).filter((x) => x.css)) assert.equal(c[theme], couleur(v[c.css]), `spectre, ${c.css}, ${theme}`);
  }
});

test("teintes égales à style.css et à plongee.js", () => {
  const plongee = lis("plongee.js").match(/const COUL=(\{[^}]*\})/)[1];
  for (const t of TEINTES) {
    const clair = variables(css, `[data-teinte=${t}]`), sombre = variables(css, `.sombre [data-teinte=${t}],.nuit [data-teinte=${t}],.nuit[data-teinte=${t}]`);
    for (const c of Object.values(J.tints[t]).filter((x) => x.css)) { assert.equal(c.light, couleur(clair[c.css]), `${t}, ${c.css}`); assert.equal(c.dark, couleur(sombre[c.css]), `${t}, ${c.css}`); }
    assert.deepEqual(J.tints[t].dive, plongee.match(new RegExp(t + ":\\[([^\\]]*)"))[1].split(",").map(Number));
  }
  const jeux = lis("jeux.css"), clair = variables(jeux, "[data-teinte=rubis]"), sombre = variables(jeux, ":is(.sombre,.nuit) [data-teinte=rubis],.nuit[data-teinte=rubis]");
  for (const c of Object.values(J.tints.rubis).filter((x) => x.css)) { assert.equal(c.light, couleur(clair[c.css]), `rubis, ${c.css}`); assert.equal(c.dark, couleur(sombre[c.css]), `rubis, ${c.css}`); }
});

test("stèle égale à jeux.css et jeux.js", () => {
  const css2 = lis("jeux.css"), js = lis("jeux.js"), q = J.stele, c = (v) => String(v).replace(/^(-?)0\./, "$1."), pc = (v) => `${String(+(v * 100).toFixed(3)).replace(/^(-?)(\d+\.\d)$/, "$1$200")}%`;
  for (const s of [`w:h*${c(q.width)}`, `ouv**${q.motion.power}*this.E.offsetWidth*${c(q.motion.travel)},k=1+ouv*${q.motion.grow}`, `{feu:1},${q.motion.beam},E_TRAIT`, `{ouv:1},${q.motion.open},E_OUV`, `{ouv:0},${q.motion.close},E_FERME`, `{feu:0},${q.motion.beamOff})`]) assert.ok(js.includes(s), `jeux.js : ${s}`);
  const p = q.small, b = q.beam;
  for (const s of [`hue-rotate(${q.hue}deg) saturate(${q.saturate})`, `calc(var(--h)*${c(q.radiusLarge)}) calc(var(--h)*${c(q.radiusSmall)}) 0 0`, `left:${pc(q.topOffset)};top:${pc(q.topOffset)}`, `calc(var(--S)*${q.topScale})`, `right:${pc(q.bottomOffset)};bottom:${pc(q.bottomOffset)}`, `calc(var(--S)*${q.bottomScale})`,
    `height:${b.rest}px;top:-1px;background:${b.restColor}`, `height:${b.lit}px;top:-2px;background:${b.litColor}`, `0 0 5px ${b.glow[0]},0 0 14px ${b.glow[1]},0 0 34px ${b.glow[2]}`, `.g-tr::before{background:${b.off}`,
    `${c(p.image)}em ${c(p.image)}em no-repeat`, `border-radius:${c(p.radiusLarge)}em ${c(p.radiusSmall)}em 0 0`, `100% ${c(p.cutTop)}em,0 .8em`, `100% ${c(p.gap)}em,100% 100%,0 100%,0 ${c(p.cutBottom)}em`, `.g-ps.eteint i:first-child{filter:brightness(${c(p.off)})}`]) assert.ok(css2.includes(s), `jeux.css : ${s}`);
});

test("démarrage égal à demarrage.js, signes des boutons", () => {
  const js = lis("demarrage.js"), d = J.startup, n = d.normal, f = d.first, t = d.title;
  for (const s of [`vie=p(${n.wake});if(!tt)feu=p(${n.beam},E_TRAIT);m=p(${n.move});fo=p(${n.picture});u=p(${n.home})`.replace("vie=p(0,200);", "vie=p(0,200);trait=Math.max(trait,vie);"), `{m=p(${f.move});u=p(${f.home})}`, `vie=trait=p(${t.wake});feu=`, `tt=p(${t.text})`, `(1-u)*${n.homeShift}}px`, `t0>=${d.slow.say}&&`, `t0<${d.slow.offer}?`, `f:{x:195,y:434,s:${d.images.iphone.block}}`, `s:${d.images.appletv.block}}`, `TV={x:${d.images.webos.x},y:${d.images.webos.y},s:${d.images.webos.block}}`]) assert.ok(js.includes(s), `demarrage.js : ${s}`);
  const tx = lis("textes-demarrage.js");
  assert.ok(tx.includes(`Bloc de ${d.images.ipad.block} pt, en 2x`) && tx.includes(`Icône de ${d.images.android.icon} dp, bloc de ${d.images.android.block} dp dans le cercle visible de ${d.images.android.visible} dp`));
  const { traits, legende } = boutons();
  for (const [k, v] of Object.entries(traits)) memeTrace(T.boutons.traces[k], v, `signe ${k}`);
  assert.deepEqual(T.boutons.legende, JSON.parse(JSON.stringify(legende)));
});

test("couleurs fixes, tuile d'app, courbes et mise en page du logo", () => {
  const { fixed, tile, curves, logo: L, motion } = J;
  assert.ok(css.includes(`fill:${fixed.adminPlasterLight.value}}`) && css.includes(`fill:${fixed.adminPlasterDark.value}}`), "plâtre d'Admin");
  assert.ok(css.includes(`stroke:${fixed.core.value};stroke-width:.45`), "cœur du trait");
  const app = sys.match(/\.y-app\{([^}]*)\}/)[1].toUpperCase();
  for (const v of [fixed.tileTop.value, fixed.tileBottom.value, `VAR(--P)*${String(tile.radius).slice(1)}`, `RGB(255 255 255/${String(tile.edgeAlpha).slice(1)})`, `VAR(--P)*${String(tile.edge).slice(1)}`]) assert.ok(app.includes(v), `icône d'app : ${v}`);
  assert.ok(sys.includes(`.y-app>svg{width:${tile.mark * 100}%`) && sys.includes(`.y-app.mini>svg{width:${tile.markSmall * 100}%`) && sys.includes(`.y-app.mini{border-radius:calc(var(--p)*${String(tile.radiusSmall).slice(1)})`));
  const root = variables(css, ":root");
  assert.deepEqual(curves.out.value, bezier(root.sortie)); assert.deepEqual(curves.sym.value, bezier(root.sym));
  assert.deepEqual([...m.COURBES.trait.slice(0, 4)], curves.beam.value); assert.deepEqual([...m.COURBES.ouverture], [...curves.split.value, motion.block.open]);
  assert.equal(m.COURBES.trait[4], motion.block.beam);
  assert.ok(lis("moteur.js").includes(`E_FERME=bez(${curves.join.value.map((v) => String(v).replace(/^0\./, ".")).join()})`));
  const E = L.tag, c = (v) => String(v).replace(/^(-?)0\./, "$1.");
  for (const s of [`gap:${c(L.gap)}em`, `font-size:${L.mark}em`, `margin:${c(L.markInset)}em 0 0 ${c(L.markInset)}em`, `font-weight:${L.kyberWeight}`, `font-weight:${L.nowWeight}`, `font:${E.weight} max(${c(E.size)}em,${E.minSize}px)/${E.leading}`,
    `letter-spacing:${c(E.tracking)}em;text-transform`, `margin:${c(E.lift)}em ${c(E.insetRight)}em 0 0`, `padding:0 ${c(E.padRight)}em 0 ${E.padLeft}em`, `border-radius:${c(E.radius)}em;clip-path:polygon(${E.leading}em 0`]) assert.ok(css.includes(s), `logo : ${s}`);
  assert.equal(C.kyber.texte + C.now.texte, "KyberNow");
});

test("symbole, facettes et pictos égaux aux maquettes", () => {
  memeTrace(S.hautGauche, m.S_MG, "moitié du haut"); memeTrace(S.basDroite, m.S_BD, "moitié du bas");
  for (const [ici, la] of [["hautGauche", "h"], ["basDroite", "b"]]) for (const t of TEINTES) {
    assert.equal(S.facettes[ici][t].length, m.FACETTES[la][t].length);
    S.facettes[ici][t].forEach(([d, c], i) => { memeTrace(d, m.FACETTES[la][t][i][0], `facette ${ici} ${t} ${i}`); assert.equal(c, couleur(m.FACETTES[la][t][i][1])); });
  }
  const { YP } = iconesSysteme(), session = pictosSession(m.PSession);
  for (const [k, d] of Object.entries(m.P)) memeTrace(T.pictos.traces[k], d, `picto ${k}`);
  for (const [k, d] of Object.entries(YP)) memeTrace(T.pictos.traces[T.pictosMenu[k]], d, `picto du menu ${k}`);
  for (const [k, d] of Object.entries(session)) memeTrace(T.pictos.traces[T.pictosSession[k]], d, `picto de session ${k}`);
  // Les moitiés en cristal de chaque produit, comme symbole() les dessine.
  for (const p of ["station", "link", "share", "admin"]) {
    const s = m.symbole(p, "spectre"), n = (s.match(/stroke-width="\.15"/g) ?? []).length;
    assert.equal(n, MOITIES[p].reduce((a, x) => a + S.facettes[x].spectre.length, 0), p);
  }
});

test("icônes système : les 70 tracés de barre.js", () => {
  const { Yic } = iconesSysteme();
  assert.deepEqual([...Yic.tailles], TAILLES); assert.deepEqual([...Yic.etats], ETATS);
  for (const n of TAILLES) for (const p of ["station", "link"]) for (const e of ETATS) assert.equal(chemin(n, p, e), Yic.chemin(n, p, e), `${p} ${e} ${n}`);
});

test("moteur de la plongée : le même programme que la maquette", () => {
  const src = lis("plongee.js");
  for (const [f, v] of [["plongee.vert", "V"], ["plongee.frag", "F"]]) assert.equal(readFileSync(join(V3, "source/plongee", f), "utf8").trimEnd(), src.match(new RegExp("const " + v + "=`([\\s\\S]*?)`;"))[1].trimEnd(), f);
});

test("produits et copies à jour", () => assert.deepEqual(ecarts(), []));

test("images à jour et non retouchées", () => {
  const e = empreintes();
  assert.deepEqual(e.entrees, empreintesEntrees(), "la source a changé : relancer node brand/v3/tools/images.mjs");
  assert.ok(Object.keys(e.images).length > 200);
  for (const [f, h] of Object.entries(e.images)) assert.equal(empreinte(f), h, f);
});

test("ressources du bloc et de la plongée à jour", () => {
  const d = join(PRODUITS, "plongee"), e = JSON.parse(readFileSync(join(d, "empreintes.json"), "utf8")), sha = (f) => createHash("sha256").update(readFileSync(f)).digest("hex").slice(0, 16);
  const msg = "relancer python3 brand/v3/tools/plongee.py";
  assert.equal(e.outil, sha(join(V3, "tools/plongee.py")), msg);
  for (const [f, h] of Object.entries(e.entrees)) assert.equal(sha(join(CRISTAL, f)), h, `${f} : ${msg}`);
  for (const [f, h] of Object.entries(e.images)) assert.equal(sha(join(d, f)), h, `${f} : ${msg}`);
  const R = JSON.parse(readFileSync(join(d, "reference/reference.json"), "utf8"));
  for (const c of R.cas) assert.ok(existsSync(join(d, "reference", c.nom + ".webp")), c.nom);
});

test("démarrage, stèle et polices à jour", () => {
  const lisE = (d) => JSON.parse(readFileSync(join(PRODUITS, d, "empreintes.json"), "utf8")), sha = (f) => createHash("sha256").update(readFileSync(f)).digest("hex").slice(0, 16);
  const r = lisE("demarrage");
  assert.deepEqual(r.entrees, empreintesRendus(), "relancer node brand/v3/tools/rendus.mjs");
  for (const [f, h] of Object.entries(r.images)) assert.equal(sha(join(PRODUITS, f)), h, f);
  const p = lisE("polices"), msg = "relancer brand/v3/tools/polices.py (son en-tête dit comment)";
  assert.equal(p.entrees.outil, sha(join(V3, "tools/polices.py")), msg);
  for (const f of ["Archivo-wdth-wght.ttf", "MartianMono-wdth-wght.ttf"]) assert.equal(p.entrees[f], sha(join(V3, "fonts", f)), msg);
  for (const [k, s] of entrees(J.styles)) assert.ok(p.images[`${s.font === "mono" ? "martian" : "archivo"}-${s.weight}-${s.width}.ttf`], `${k} : ${msg}`);
  for (const [f, h] of Object.entries(p.images)) assert.equal(sha(join(PRODUITS, "polices", f)), h, f);
});

test("sons de l'interface à jour", () => {
  const d = join(PRODUITS, "sons"), e = JSON.parse(readFileSync(join(d, "empreintes.json"), "utf8")), sha = (f) => createHash("sha256").update(readFileSync(f)).digest("hex").slice(0, 16);
  for (const [f, h] of Object.entries(e.entrees)) assert.equal(sha(join(V3, "sons", f)), h, `${f} : relancer python3 brand/v3/sons/sons.py`);
  assert.equal(Object.keys(e.sons).length, 16);
  for (const [f, h] of Object.entries(e.sons)) assert.equal(sha(join(d, f)), h, f);
});

test("catalogues des écrans à jour, mêmes clés et mêmes variables, espaces fines", () => {
  assert.deepEqual(ecartsTextes(), []);
  const plat = (o, p = "") => Object.entries(o).flatMap(([k, v]) => (typeof v === "string" ? [[p + k, v]] : plat(v, p + k + ".")));
  const c = catalogues().fichiers, vars = (s) => (s.match(/\{\w+\}/g) ?? []).sort().join();
  for (const f of Object.keys(c).filter((x) => x.endsWith(".fr.json"))) {
    const fr = new Map(plat(JSON.parse(c[f]))), en = new Map(plat(JSON.parse(c[f.replace(".fr.", ".en.")])));
    assert.deepEqual([...fr.keys()].sort(), [...en.keys()].sort(), f);
    for (const [k, v] of fr) {
      assert.equal(vars(v), vars(en.get(k)), `${f} ${k} : variables`);
      assert.doesNotMatch(v, /[ \u00a0][:;!?»]|«[ \u00a0]/, `${f} ${k} : espace fine`);
      assert.doesNotMatch(v + en.get(k), /<\w|\bundefined\b|\[object/, `${f} ${k}`);
    }
  }
});

test("logo : mêmes mesures que la maquette dans Chrome", () => {
  // Relevé à 100 points sur cristal/, « logo('station') », le 28/12/2026 (à un demi-point : Chrome arrondit la montée des polices).
  const l = logo("station", 100), pres = (a, b, q) => assert.ok(Math.abs(a - b) < 0.5, `${q} : ${a} au lieu de ${b}`);
  pres(l.symbole.x, -2.078, "symbole"); pres(l.symbole.cote, 104.188, "côté"); pres(l.nom.x, 136.109, "nom"); pres(l.nom.largeur, 606.938, "largeur du nom");
  pres(l.etiquette.x, 556.641, "étiquette"); pres(l.etiquette.y, 99.484, "haut de l'étiquette"); pres(l.etiquette.l, 181.219, "largeur de l'étiquette"); pres(l.etiquette.h, 36.906, "hauteur de l'étiquette");
  assert.equal(logo("link", 20).etiquette.corps, 9, "l'étiquette ne descend pas sous 9 points");
});

test("mouvement des pages : le calcul suit les relevés", async () => {
  const M = await import("../produits/web/mouvement.js"), pres = (a, b, q) => assert.ok(Math.abs(a - b) < 0.02, `${q} : ${a} au lieu de ${b}`);
  const rect = (c) => (c ? { x: c[0], y: c[1], width: c[2], height: c[3] } : undefined);
  for (const [liste, plan] of [[VECTEURS.ouvre, M.planOpen], [VECTEURS.ferme, M.planClose]]) for (const v of liste) {
    const p = plan({ width: v.taille[0], height: v.taille[1], chamfer: v.coin, command: rect(v.commande) });
    assert.equal(p.fromEnd, v.bas); pres(p.duration, v.duree, "durée");
    for (const i of v.instants) pres(p.start + (p.end - p.start) * M.curve(p.curve, i.ms / p.duration), i.d, `distance à ${i.ms} ms`);
    for (const e of v.elements ?? []) { const i = M.planItem(p, rect(e.rect)); pres(i.delay, e.retard, "retard"); assert.equal(i.shift, e.decalage[0]); }
  }
  VECTEURS.cascade.forEach((c, i) => { if (c) assert.equal(M.cascadeDelay(i), c.retard); });
});
