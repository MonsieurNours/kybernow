#!/usr/bin/env node
// Écrit brand/v3/produits (textes : jetons, tracés, SVG, vecteurs Android) et
// les copies de source/copies.json, depuis brand/v3/source. Node 22 ou plus,
// aucun paquet. Les images (PNG, ICO, ICNS…) : images.mjs, qui demande Chrome.
//
//   node brand/v3/tools/generer.mjs               écrit ce qui a changé
//   node brand/v3/tools/generer.mjs --verifier    n'écrit rien ; code 1 si un produit n'est plus à jour
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { natif } from "./emet/natif.mjs";
import { images } from "./emet/svg.mjs";
import { web } from "./emet/web.mjs";
import { RACINE, V3 } from "./source.mjs";

export const PRODUITS = join(V3, "produits");
/** Tout ce que ce script produit : chemin depuis produits/ → texte. */
export const textes = () => ({ ...web(), ...natif(), ...images() });
export const copies = () => JSON.parse(readFileSync(join(V3, "source/copies.json"), "utf8")).copies;

export function fichiers(d) {
  return !existsSync(d) ? [] : readdirSync(d).flatMap((f) => { const p = join(d, f); return statSync(p).isDirectory() ? fichiers(p) : [p]; });
}
/** Les images produites (images.mjs) : leur liste est dans empreintes.json. */
export const empreintes = () => { const f = join(PRODUITS, "empreintes.json"); return existsSync(f) ? JSON.parse(readFileSync(f, "utf8")) : { entrees: {}, images: {} }; };

/** Compare sans écrire : la liste de ce qui n'est pas à jour. */
export function ecarts() {
  const T = textes(), r = [], connus = new Set([...Object.keys(T), ...Object.keys(empreintes().images), "empreintes.json"]);
  for (const [f, t] of Object.entries(T)) { const p = join(PRODUITS, f); if (!existsSync(p)) r.push(`absent : produits/${f}`); else if (readFileSync(p, "utf8") !== t) r.push(`périmé : produits/${f}`); }
  // plongee/ (plongee.py, releve-plongee.mjs), demarrage/ et stele/ (rendus.mjs), polices/ (polices.py), sons/ (sons/sons.py) ont leurs propres empreintes.
  for (const p of fichiers(PRODUITS)) { const f = relative(PRODUITS, p); if (!/^(plongee|demarrage|stele|polices|sons)\//.test(f) && !connus.has(f) && !f.endsWith(".DS_Store")) r.push(`en trop : produits/${f}`); }
  for (const { de, vers } of copies()) { const a = join(V3, de), b = join(RACINE, vers); if (!existsSync(b) || !readFileSync(a).equals(readFileSync(b))) r.push(`copie périmée : ${vers}`); }
  return r;
}

export function ecrire() {
  const T = textes(), avant = ecarts();
  for (const [f, t] of Object.entries(T)) { const p = join(PRODUITS, f); if (existsSync(p) && readFileSync(p, "utf8") === t) continue; mkdirSync(dirname(p), { recursive: true }); writeFileSync(p, t); }
  for (const e of avant) if (e.startsWith("en trop : ")) rmSync(join(V3, e.slice(10)));
  for (const { de, vers } of copies()) { const b = join(RACINE, vers); mkdirSync(dirname(b), { recursive: true }); writeFileSync(b, readFileSync(join(V3, de))); }
  return { total: Object.keys(T).length, changes: avant.length };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  if (process.argv.includes("--verifier")) {
    const r = ecarts();
    for (const l of r) console.error(l);
    console.log(r.length ? `${r.length} écarts : relancer node brand/v3/tools/generer.mjs` : "brand/v3/produits est à jour");
    process.exitCode = r.length ? 1 : 0;
  } else { const { total, changes } = ecrire(); console.log(`${total} fichiers, ${changes} écarts corrigés`); }
}
