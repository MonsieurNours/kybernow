#!/usr/bin/env node
// Range les textes des maquettes 0.90 dans les catalogues communs
// (apps/core/src/i18n/ecrans/<domaine>.fr.json et .en.json), prêts pour
// `Catalog` du cœur, les interfaces Svelte et les scripts des autres apps.
//
//   node brand/v3/tools/textes.mjs               écrit les catalogues et complète les noms de clés
//   node brand/v3/tools/textes.mjs --verifier    code 1 s'ils ne sont plus à jour
//
// Ce que le script change, et rien d'autre :
//   - les clés abrégées des maquettes (« lk.demP ») prennent un nom lisible, tiré du texte
//     anglais une fois pour toutes : source/cles-textes.json donne la correspondance ;
//   - une liste devient un objet numéroté, car une clé de catalogue mène à un texte ;
//   - une valeur de démonstration (un prénom, une heure, une version) devient une variable
//     (textes-regles.mjs) ; s'il en reste une, le script s'arrête ;
//   - en français, l'espace avant « : ; ! ? » et dans les guillemets est l'espace fine
//     insécable (U+202F) de docs/i18n.md ; les maquettes mettent parfois U+00A0 avant « : ».
// Un groupe de textes que personne ne range ni n'écarte arrête aussi le script : un
// nouvel écran des maquettes ne peut pas être oublié sans qu'on le voie.
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { RACINE, textes } from "./maquette.mjs";
import { DEMO, DOMAINES, IGNORES, PERMIS, REGLES, REMPLACE, nomDeCle } from "./textes-regles.mjs";

export const DOSSIER = join(RACINE, "apps/core/src/i18n/ecrans"), CLES = join(RACINE, "brand/v3/source/cles-textes.json");
const LANGUES = ["fr", "en"], estTexte = (v) => typeof v === "string";
const fine = (s) => s.replace(/[ \u00a0]([:;!?»])/g, "\u202f$1").replace(/«[ \u00a0]/g, "«\u202f");

/** Un groupe des maquettes à plat : chemin → texte. */
function plat(v, chemin = "", r = {}) {
  if (Array.isArray(v)) v.forEach((x, i) => plat(x, `${chemin}.${x && typeof x === "object" && !Array.isArray(x) && x.id ? x.id : i}`, r));
  else if (v && typeof v === "object") for (const [k, x] of Object.entries(v)) { if (k === "id") continue; plat(x, chemin ? `${chemin}.${k}` : k, r); }
  else r[chemin.replace(/^\./, "")] = v;
  return r;
}
/** Des listes tiennent sur une ligne, séparées par des points-virgules. En français, le point-virgule d'une phrase a son espace ; l'anglais suit. */
const enListe = (groupe, v) => ["systeme", "parcours", "pt"].includes(groupe) && /\S;/.test(v) && !/\s;/.test(v);

/** Clés à points → objets imbriqués ; une clé ne peut pas être à la fois un texte et un groupe. */
function range(p, d) {
  const r = {};
  for (const [k, v] of Object.entries(p)) {
    const l = k.split(".");
    let o = r;
    for (const c of l.slice(0, -1)) { o = o[c] ??= {}; if (estTexte(o)) throw new Error(`${d} : ${k} passe par une clé qui porte déjà un texte`); }
    if (o[l.at(-1)] !== undefined) throw new Error(`${d} : ${k} en double, ou groupe et texte à la fois`);
    o[l.at(-1)] = v;
  }
  return r;
}

export function catalogues() {
  const T = textes(), noms = existsSync(CLES) ? JSON.parse(readFileSync(CLES, "utf8")) : {}, neufs = {}, r = {}, restes = [], vus = new Set();
  for (const g of Object.keys(T.fr)) if (!IGNORES.includes(g) && !Object.values(DOMAINES).flat().some(([x]) => x.split(".")[0] === g)) throw new Error(`groupe de textes inconnu : ${g} (à ranger ou à écarter dans textes-regles.mjs)`);
  const lit = (l, g) => plat(g.split(".").reduce((o, k) => o[k], T[l]));
  for (const [d, groupes] of Object.entries(DOMAINES)) {
    // Les noms de groupes du domaine : un texte qui tomberait dessus prend « Label ».
    const groupesPris = new Set();
    for (const { 0: g, 1: prefixe, 2: hors, 3: garde } of groupes) {
      const fr = lit("fr", g), en = lit("en", g);
      for (const cle of Object.keys(fr)) if ((!garde || garde.test(cle)) && estTexte(fr[cle]) && fr[cle] !== "" && !hors.test(cle)) {
        const l = `${prefixe ? prefixe + "." : ""}${nomDeCle(g, enListe(g, fr[cle]) ? cle + ".0" : cle, en[cle], 5)}`.split(".");
        for (let i = 1; i < l.length; i++) groupesPris.add(l.slice(0, i).join("."));
      }
    }
    const tout = { fr: {}, en: {} };
    for (const { 0: g, 1: prefixe, 2: hors, 3: garde } of groupes) {
      const source = { fr: lit("fr", g), en: lit("en", g) }, pris = (neufs[g] ??= {}), avant = noms[g] ?? {};
      for (const cle of Object.keys(source.fr)) {
        if (garde && !garde.test(cle)) continue;
        vus.add(`${g}:${cle}`);
        if (!estTexte(source.fr[cle]) || source.fr[cle] === "" || hors.test(cle)) continue;
        // Une liste, ou un seul texte.
        const liste = enListe(g, source.fr[cle]), parts = LANGUES.map((l) => (liste ? source[l][cle].split(";").map((x) => x.trim()) : [source[l][cle]]));
        if (parts[0].length !== parts[1].length) throw new Error(`${g}:${cle} : listes de longueurs différentes`);
        parts[0].forEach((_, i) => {
          const c = liste ? `${cle}.${i}` : cle, remplace = REMPLACE[`${g}:${c}`];
          const [fr, en] = remplace ?? parts.map((p, j) => REGLES.reduce((s, [motif, par]) => s.replace(motif[j] ?? motif[0], par), p[i]));
          const textesDe = { fr: fine(fr), en };
          for (const l of LANGUES) if (DEMO.test(textesDe[l]) && !PERMIS.test(`${g}:${c}`)) restes.push(`${g}:${c} (${l}) : ${textesDe[l]}`);
          // Le nom : celui déjà donné, sinon un nouveau, unique dans son domaine ; deux textes égaux sous un même nom n'en font qu'un.
          const complet = (n) => { const x = prefixe ? `${prefixe}.${n}` : n; return groupesPris.has(x) ? x + "Label" : x; };
          let nom = avant[c]?.split(":")[1];
          if (!nom) for (let mots = 5; ; mots++) {
            const n = complet(nomDeCle(g, c, en, mots)), la = tout.fr[n];
            if (la === undefined && !Object.values(avant).includes(`${d}:${n}`) || la === textesDe.fr && tout.en[n] === textesDe.en) { nom = n; break; }
            if (mots > 9) { let k = 2; while (tout.fr[`${n}${k}`] !== undefined) k++; nom = `${n}${k}`; break; }
          }
          pris[c] = `${d}:${nom}`;
          for (const l of LANGUES) tout[l][nom] = textesDe[l];
        });
      }
    }
    for (const l of LANGUES) r[`${d}.${l}.json`] = JSON.stringify(range(tout[l], d), null, 2) + "\n";
  }
  for (const g of new Set(Object.values(DOMAINES).flat().map(([x]) => x))) for (const c of Object.keys(lit("fr", g))) if (!vus.has(`${g}:${c}`)) restes.push(`${g}:${c} : rangé nulle part`);
  return { fichiers: r, cles: JSON.stringify(neufs, null, 1) + "\n", restes };
}

/** Ce qui n'est plus à jour, et ce qui reste à régler. */
export function ecartsTextes() {
  const { fichiers, cles, restes } = catalogues(), e = [...restes];
  for (const [f, t] of Object.entries(fichiers)) if (!existsSync(join(DOSSIER, f)) || readFileSync(join(DOSSIER, f), "utf8") !== t) e.push(`périmé : apps/core/src/i18n/ecrans/${f}`);
  for (const f of existsSync(DOSSIER) ? readdirSync(DOSSIER) : []) if (!fichiers[f]) e.push(`en trop : apps/core/src/i18n/ecrans/${f}`);
  if (!existsSync(CLES) || readFileSync(CLES, "utf8") !== cles) e.push("périmé : brand/v3/source/cles-textes.json");
  return e;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  if (process.argv.includes("--verifier")) { const e = ecartsTextes(); e.forEach((l) => console.error(l)); process.exitCode = e.length ? 1 : 0; }
  else {
    const { fichiers, cles, restes } = catalogues(), n = (o) => Object.values(o).reduce((a, v) => a + (estTexte(v) ? 1 : n(v)), 0);
    if (restes.length) { restes.forEach((l) => console.error(l)); console.error(`${restes.length} textes à régler dans textes-regles.mjs`); process.exitCode = 1; }
    else {
      mkdirSync(DOSSIER, { recursive: true });
      for (const f of readdirSync(DOSSIER)) if (!fichiers[f]) rmSync(join(DOSSIER, f));
      for (const [f, t] of Object.entries(fichiers)) { writeFileSync(join(DOSSIER, f), t); if (f.endsWith(".fr.json")) console.log(`${f} : ${n(JSON.parse(t))} textes`); }
      writeFileSync(CLES, cles);
    }
  }
}
