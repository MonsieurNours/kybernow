#!/usr/bin/env node
// Range les textes des maquettes 0.90 dans les catalogues communs
// (apps/core/src/i18n/ecrans/<domaine>.fr.json et .en.json), prêts pour
// `Catalog` du cœur, les interfaces Svelte et les scripts des autres apps.
//
//   node brand/v3/tools/textes.mjs               écrit les catalogues
//   node brand/v3/tools/textes.mjs --verifier    code 1 s'ils ne sont plus à jour
//
// Ce que le script change, et rien d'autre :
//   - les listes deviennent des objets (« choix.0 », ou l'identifiant de l'élément),
//     car une clé de catalogue mène à un texte ;
//   - une clé qui porte un texte et des sous-clés (« fin » et « fin.t ») range le sien sous « _ » ;
//   - en français, l'espace avant « : ; ! ? » et dans les guillemets est l'espace fine
//     insécable (U+202F) de docs/i18n.md ; les maquettes mettent parfois U+00A0 avant « : ».
// Ce qui n'est pas un texte de l'app est écarté (HORS) : noms, dates et mesures de
// démonstration, commandes des scènes, menus et dialogues dessinés par le système.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { RACINE, textes } from "./maquette.mjs";

export const DOSSIER = join(RACINE, "apps/core/src/i18n/ecrans");

/** domaine → [groupe des maquettes, préfixe dans le catalogue, clés écartées]. */
const DOMAINES = {
  // Accueil de Link : ordinateurs, connexion, erreurs, titres, recherche, demandes reçues ; télé et téléphone.
  link: [["link", "", /^(home\.(account|name|os)|connection\.name|windowTitle)$/], ["ti", "titres", /^(quand|noms|situ)\.|^(sam)$|^dem\.(mac|tel)$/], ["tv", "tv", /^home\.(name|os|state|display|launch|profiles\.\d|console\.(name|state))|^account\.code$/],
    ["phone", "phone", /^home\.(name|os|state|account|profiles\.\d)|^pairing\.code$/], ["p", "", /^(listes|ordis|relais|id|site)\.|^(eteint)$/]],
  session: [["session", "", /^sc\./]],
  settings: [["rg", "", /^(exemple|maquette)$|^scene\.(session|libre|jours)|^test\.mes\.|^vid\.liste|^rev\.exemple$|^app\.(camille|studio)\.|^inv\.(demande|demandeD|depuis\.\d)$/]],
  // Installateur de Link, icône près de l'horloge, notifications.
  system: [["systeme", "", /^(o|s|hb|vu|no|ca|pi|l|v)\.|^mb\.(menus|date|dateW)$|^(pc|mac|grenier|tel|tab)$|^n\.(q|qT|non|oui)$|^nt\.now$|^h\.(image|suite)$/]],
  installer: [["installer", "", /^checks\.items\.\w+\.value$/]],
  // Admin et relais : écrans refaits, accès par le navigateur, part d'Admin des nouvelles fonctions.
  admin: [["admin", "", /^computer$|\.items\.\w+\.(name|detail|trusted|code)$/], ["acc", "features", /^parc\./]],
  relay: [["relay", "", /^admin\.address$|\.items\.\w+\.(name|detail|code|trusted)$/], ["p.relais", "admin", /^(appareils|comptes|equipes)\.|^(session|depuis|debit|petit|grand)$|^version\.(dep|notes|lignes)/]],
};

/** Des valeurs de démonstration restées dans une phrase : à remplacer par une variable au moment de brancher le texte. */
const DEMO = /Camille|Nadia|\bSam\b|\bLéo\b|\bLeo\b|Méridien|PC du bureau|Office PC|office PC|Télé du salon|Living room TV|share\.kybernow\.app|\b0\.9[01]\b|192\.168|482.913|\b18.h\b|\b18:00\b|6\s?pm/;

const fine = (s) => s.replace(/[ \u00a0]([:;!?»])/g, "\u202f$1").replace(/«[ \u00a0]/g, "«\u202f");
const estTexte = (v) => typeof v === "string";

/** Un groupe des maquettes en objets, chaque feuille un texte. */
function plat(v, chemin = "", r = {}) {
  if (Array.isArray(v)) v.forEach((x, i) => plat(x, `${chemin}.${x && typeof x === "object" && !Array.isArray(x) && x.id ? x.id : i}`, r));
  else if (v && typeof v === "object") for (const [k, x] of Object.entries(v)) { if (k === "id") continue; plat(x, chemin ? `${chemin}.${k}` : k, r); }
  else r[chemin.replace(/^\./, "")] = v;
  return r;
}
/** Deux réglages des maquettes tiennent sur une ligne, séparés par des points-virgules : autant de choix. */
const LISTES = new Set(["systeme.pl.d", "systeme.pl.s"]);

/** Clés à points → objets imbriqués, un texte qui a aussi des enfants passe sous « _ ». */
function range(p) {
  const r = {};
  for (const [k, v] of Object.entries(p)) {
    const l = k.split(".");
    let o = r;
    for (const c of l.slice(0, -1)) { if (estTexte(o[c])) o[c] = { _: o[c] }; o = o[c] ??= {}; }
    const f = l.at(-1);
    if (o[f] && typeof o[f] === "object") o[f]._ = v; else o[f] = v;
  }
  return r;
}

export function catalogues() {
  const T = textes(), r = {}, demo = {};
  for (const [d, groupes] of Object.entries(DOMAINES)) for (const lang of ["fr", "en"]) {
    const tout = {};
    for (const [g, prefixe, hors] of groupes) {
      const source = g.split(".").reduce((o, k) => o[k], T[lang]);
      const feuilles = Object.entries(plat(source)).flatMap(([k, v]) => (LISTES.has(`${g}.${k}`) ? v.split(";").map((x, i) => [`${k}.${i}`, x.trim()]) : [[k, v]]));
      for (const [k, v] of feuilles) if (estTexte(v) && v !== "" && !hors.test(k)) tout[prefixe ? `${prefixe}.${k}` : k] = lang === "fr" ? fine(v) : v;
    }
    r[`${d}.${lang}.json`] = JSON.stringify(range(tout), null, 2) + "\n";
    for (const [k, v] of Object.entries(tout)) if (DEMO.test(v)) (demo[d] ??= new Set()).add(k);
  }
  r["exemples.json"] = JSON.stringify({ $comment: "Clés dont le texte porte encore une valeur de démonstration des maquettes (un nom, une heure, une version) : la remplacer par une variable entre accolades, dans les deux langues, en branchant le texte.", ...Object.fromEntries(Object.entries(demo).map(([d, s]) => [d, [...s].sort()])) }, null, 1) + "\n";
  return r;
}
export function ecartsTextes() {
  return Object.entries(catalogues()).filter(([f, t]) => !existsSync(join(DOSSIER, f)) || readFileSync(join(DOSSIER, f), "utf8") !== t).map(([f]) => `périmé : apps/core/src/i18n/ecrans/${f}`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  if (process.argv.includes("--verifier")) { const e = ecartsTextes(); e.forEach((l) => console.error(l)); process.exitCode = e.length ? 1 : 0; }
  else {
    mkdirSync(DOSSIER, { recursive: true });
    const n = (o) => Object.values(o).reduce((a, v) => a + (typeof v === "string" ? 1 : n(v)), 0);
    for (const [f, t] of Object.entries(catalogues())) { writeFileSync(join(DOSSIER, f), t); if (f.endsWith(".fr.json")) console.log(`${f} : ${n(JSON.parse(t))} textes`); else if (f === "exemples.json") console.log("à paramétrer :", Object.entries(JSON.parse(t)).filter(([k]) => k !== "$comment").map(([k, l]) => `${k} ${l.length}`).join(", ")); }
  }
}
