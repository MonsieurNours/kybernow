#!/usr/bin/env node
// La première image de l'app contre l'image fixe du système (brand/v3/produits/demarrage), au pixel, à la densité de l'appareil.
//   node tools/bloc/web/demarrage.mjs <dossier de sortie>     écrit reference/ et rendu/, à donner à compare.py
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { chrome, servir } from "../../../brand/v3/tools/chrome.mjs";

const RACINE = resolve(dirname(fileURLToPath(import.meta.url)), "../../.."), OUT = resolve(process.argv[2]), D = "/brand/v3/produits/demarrage/";
// image du système, fond, largeur et hauteur de la surface, place et côté du bloc, densité
const CAS = {
  "iphone-sombre-3x": [D + "apple/Launch.xcassets/LaunchBlock.imageset/iphone-sombre@3x.png", 1, 240, 240, 120, 120, 150, 3], "iphone-clair-3x": [D + "apple/Launch.xcassets/LaunchBlock.imageset/iphone-clair@3x.png", 0, 240, 240, 120, 120, 150, 3],
  "ipad-sombre-2x": [D + "apple/Launch.xcassets/LaunchBlock.imageset/ipad-sombre@2x.png", 1, 300, 300, 150, 150, 200, 2], "appletv-2x": [D + "tvos/Launch.xcassets/LaunchBlock.imageset/bloc@2x.png", 1, 640, 640, 320, 320, 440, 2],
  "android-sombre-3x": [D + "android/res/drawable-night-xxhdpi/kn_splash_block.png", 1, 288, 288, 144, 144, 132, 3], "lg": [D + "webos/splash.png", 1, 1920, 1080, 384, 322, 457.6, 1],
};
for (const d of ["reference", "rendu"]) mkdirSync(join(OUT, d), { recursive: true });
const s = await servir(RACINE), c = await chrome();
try {
  const p = await c.page(1920, 1080);
  await p.va(s.url + "/tools/bloc/web/cas.html");
  for (const [nom, v] of Object.entries(CAS)) {
    const [a, b] = await p.js(`demarrage(...${JSON.stringify(v)}).then(r=>(window.R=r).map(x=>x.length))`);
    for (const [i, n, d] of [[0, a, "reference"], [1, b, "rendu"]]) { let t = ""; for (let k = 0; k < n; k += 1 << 20) t += await p.js(`R[${i}].slice(${k},${k + (1 << 20)})`); writeFileSync(join(OUT, d, nom + ".png"), Buffer.from(t, "base64")); }
  }
  if (p.erreurs.length) throw new Error(p.erreurs.join("\n"));
} finally { await c.fermer(); s.fermer(); }
