#!/usr/bin/env node
// Rend les cas de référence avec le moteur des pages (brand/v3/produits/web/plongee.js), dans Chrome sans fenêtre et sur un profil jetable.
//   node tools/bloc/web/rendus.mjs <dossier de sortie> [dossier de références] [option de Chrome…]
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { chrome, servir } from "../../../brand/v3/tools/chrome.mjs";

const RACINE = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const out = resolve(process.argv[2]), refs = process.argv[3] ? resolve(process.argv[3]) : join(RACINE, "brand/v3/produits/plongee/reference");
const D = JSON.parse(readFileSync(join(refs, "reference.json"), "utf8")), [L, H] = D.taille;
mkdirSync(out, { recursive: true });
const s = await servir(RACINE), c = await chrome(process.argv.slice(4));
try {
  const file = D.cas.filter((x) => !process.env.CAS || process.env.CAS.split(",").includes(x.nom)); let carte = "";
  await Promise.all(Array.from({ length: 1 }, async () => {
    const p = await c.page(L, H);
    await p.va(s.url + "/tools/bloc/web/cas.html");
    for (let cas; (cas = file.shift());) {
    const n = await p.js(`rend(${JSON.stringify(cas)}, ${JSON.stringify(D)}, "/brand/v3/produits/plongee/reference/").then(b => (window.B = b).length)`);
    let b = "";
    for (let i = 0; i < n; i += 1 << 20) b += await p.js(`B.slice(${i},${i + (1 << 20)})`);
    writeFileSync(join(out, cas.nom + ".png"), Buffer.from(b, "base64"));
    }
    if (p.erreurs.length) throw new Error(p.erreurs.join("\n"));
    carte = (await p.js("carte")) || carte;
  }));
  console.log(`${D.cas.length} rendus, ${carte}`);
} finally { await c.fermer(); s.fermer(); }
