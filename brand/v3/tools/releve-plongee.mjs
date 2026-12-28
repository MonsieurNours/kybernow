#!/usr/bin/env node
// Images de référence de la plongée : le moteur de la maquette, à des instants
// donnés, avec les entrées exactes de chacun (docs/plongee.md, « Comparer »).
// Une version Metal, Direct3D ou OpenGL ES doit rendre la même chose avec les
// mêmes entrées.
//
//   node brand/v3/tools/releve-plongee.mjs     (Google Chrome, WebGL 2)
//   node brand/v3/tools/releve-plongee.mjs <dossier>     les mêmes en PNG, sans perte, hors de produits :
//                                              l'écart d'un moteur sans celui de la compression
import { copyFileSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { chrome, servir } from "./chrome.mjs";
import { CRISTAL, RACINE } from "./maquette.mjs";

const SANS_PERTE = process.argv[2], OUT = SANS_PERTE ?? join(RACINE, "brand/v3/produits/plongee/reference"), L = 960, H = 600;
const base = { x: 0.5, y: 0.45, s: 0.5, feu: 0, ouv: 0, vie: 1, fond: 1, voile: 1, teinte: "spectre", jour: false, ptr: [0, 0], textures: 960 };
const CAS = {
  "veille": {}, "veille-480": { textures: 480 }, "glacier": { teinte: "glacier" }, "clair": { jour: true }, "eteint": { vie: 0 }, "sans-image": { fond: 0 }, "pointeur": { ptr: [0.8, -0.6] },
  "trait-moitie": { feu: 0.5 }, "allume": { feu: 1 }, "ouvert-25": { feu: 1, ouv: 0.25 }, "ouvert-50": { feu: 1, ouv: 0.5 }, "ouvert-80": { feu: 1, ouv: 0.8 }, "accueil-link": { x: 232 / 1280, y: 250 / 800, s: (318 * 0.965) / 800 },
};
mkdirSync(OUT, { recursive: true });
copyFileSync(join(CRISTAL, "img/jeu.webp"), join(OUT, "entree.webp"));
const s = await servir(RACINE), c = await chrome();
try {
  const p = await c.page(L, H);
  await p.va(s.url + "/brand/v3/tools/vide.html");
  await p.js(`new Promise((ok,ko)=>{document.body.style.margin=0;const d=document.createElement('div');d.id='d';d.style.cssText='position:relative;width:${L}px;height:${H}px';document.body.append(d);const s=document.createElement('script');s.src='/docs/refonte-0.90/cristal/plongee.js';s.onload=()=>ok(1);s.onerror=ko;document.head.append(s)})`);
  const liste = [], rendus = {};
  for (const [nom, plus] of Object.entries(CAS)) {
    const v = { ...base, ...plus };
    const u = await p.js(`(async()=>{const V=${JSON.stringify(v)};const P=new Plongee(document.getElementById('d'),{image:V.fond?'/brand/v3/produits/plongee/reference/entree.webp':null,base:'/brand/v3/produits/plongee/textures/'+V.textures+'/',teinte:V.teinte,jour:V.jour,muet:true});
      if(P.sans)throw Error('WebGL 2 absent');await P.pret;Object.assign(P.v,{x:V.x,y:V.y,s:V.s,feu:V.feu,ouv:V.ouv,vie:V.vie,fond:V.fond,voile:V.voile});P.pv=V.ptr;
      const U={},f=P.g.uniform1f.bind(P.g);for(const k of['uniform1f','uniform2f','uniform3f','uniform4f']){const o=P.g[k].bind(P.g);P.g[k]=(l,...a)=>{for(const n in P._u)if(P._u[n]===l)U[n]=a.length>1?a:a[0];o(l,...a)}}
      P.dessine();const k=document.createElement('canvas');k.width=P.c.width;k.height=P.c.height;k.getContext('2d').drawImage(P.c,0,0);window.B=k.toDataURL(${SANS_PERTE ? "'image/png'" : "'image/webp',.92"}).split(',')[1];P.g.getExtension('WEBGL_lose_context')?.loseContext();P.detruire();return U})()`);
    const n = await p.js("B.length");
    let b = "";
    for (let i = 0; i < n; i += 1 << 20) b += await p.js(`B.slice(${i},${i + (1 << 20)})`);
    rendus[nom] = Buffer.from(b, "base64");
    writeFileSync(join(OUT, nom + (SANS_PERTE ? ".png" : ".webp")), rendus[nom]);
    liste.push({ nom, textures: v.textures, valeurs: { x: v.x, y: v.y, s: v.s, feu: v.feu, ouv: v.ouv, vie: v.vie, fond: v.fond, voile: v.voile, teinte: v.teinte, jour: v.jour, ptr: v.ptr }, uniformes: Object.fromEntries(Object.entries(u).map(([k, x]) => [k, Array.isArray(x) ? x.map((y) => +y.toFixed(5)) : +x.toFixed(5)])) });
  }
  if (p.erreurs.length) throw new Error(p.erreurs.join("\n"));
  writeFileSync(join(OUT, "reference.json"), JSON.stringify({ $comment: "Produit par brand/v3/tools/releve-plongee.mjs. `uniformes` : ce que reçoit plongee.frag.", taille: [L, H], entree: "entree.webp", cas: liste }, null, 1).replace(/\[\s+(-?[\d.]+(?:,\s+-?[\d.]+)*)\s+\]/g, (_, x) => "[" + x.replace(/\s+/g, " ") + "]") + "\n");
  console.log(Object.entries(rendus).map(([k, b]) => `${k} ${Math.round(b.length / 1024)} Ko`).join(", "));
} finally { await c.fermer(); s.fermer(); }
