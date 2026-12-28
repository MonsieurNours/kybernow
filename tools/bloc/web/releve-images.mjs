#!/usr/bin/env node
// Références du bloc en images et de la stèle : la maquette elle-même (`Bloc`
// de moteur.js, `Stele` de jeux.js), posée à des instants donnés, sans WebGL.
// Celles du bloc vivant viennent de brand/v3/tools/releve-plongee.mjs.
//   node tools/bloc/web/releve-images.mjs <dossier de sortie>
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { chrome, servir } from "../../../brand/v3/tools/chrome.mjs";

const RACINE = resolve(dirname(fileURLToPath(import.meta.url)), "../../.."), OUT = resolve(process.argv[2]), L = 960, H = 600;
const bloc = { x: 480, y: 270, s: 318, feu: 0, ouv: 0, part: 1, vie: 1, teinte: "spectre", jour: false }, stele = { ...bloc, forme: "stele", s: 430, y: 290 };
const CAS = {
  "bloc-veille": bloc, "bloc-allume": { ...bloc, feu: 1 }, "bloc-trait-moitie": { ...bloc, feu: 0.5 }, "bloc-eteint": { ...bloc, vie: 0 }, "bloc-ouvert-25": { ...bloc, feu: 1, ouv: 0.25 }, "bloc-ouvert-60": { ...bloc, feu: 1, ouv: 0.6 },
  "bloc-installation": { ...bloc, part: 0.55, fixe: 1 }, "bloc-entrouvert": { ...bloc, feu: 1, ouv: 0.27, fixe: 1 },
  "bloc-clair": { ...bloc, jour: true }, "bloc-clair-allume": { ...bloc, jour: true, feu: 1 }, "bloc-clair-eteint": { ...bloc, jour: true, vie: 0 }, "bloc-glacier": { ...bloc, teinte: "glacier", feu: 1 }, "bloc-glacier-clair": { ...bloc, teinte: "glacier", jour: true }, "bloc-glacier-ouvert": { ...bloc, teinte: "glacier", feu: 1, ouv: 0.25 },
  "stele-veille": stele, "stele-allumee": { ...stele, feu: 1 }, "stele-trait-moitie": { ...stele, feu: 0.5 }, "stele-eteinte": { ...stele, vie: 0 }, "stele-claire": { ...stele, jour: true }, "stele-claire-eteinte": { ...stele, jour: true, vie: 0 }, "stele-ouverte-10": { ...stele, feu: 1, ouv: 0.1 }, "stele-ouverte-25": { ...stele, feu: 1, ouv: 0.25 }, "stele-ouverte-60": { ...stele, feu: 1, ouv: 0.6 },
};
mkdirSync(OUT, { recursive: true });
copyFileSync(join(RACINE, "docs/refonte-0.90/cristal/img/jeu.webp"), join(OUT, "entree.webp"));
// La stèle n'est pas visible hors de jeux.js : sa classe seule, telle quelle.
const js = readFileSync(join(RACINE, "docs/refonte-0.90/cristal/jeux.js"), "utf8"), STELE = js.slice(js.indexOf("class Stele{"), js.indexOf("/* ===== Scène « console »"));
const s = await servir(RACINE), c = await chrome(), cas = [];
try {
  const file = Object.entries(CAS);
  await Promise.all(Array.from({ length: 1 }, async () => {
  const p = await c.page(L, H);
  await p.va(s.url + "/docs/refonte-0.90/cristal/index.html");
  await p.js(`(()=>{const st=document.createElement('style');st.textContent='html,body{margin:0;background:none!important}.scene,#coque{display:none!important}#z{position:fixed;left:0;top:0;width:${L}px;height:${H}px;overflow:hidden}#z *{transition:none!important}';document.head.append(st);const z=document.createElement('div');z.id='z';document.body.append(z);const j=document.createElement('script');j.textContent=${JSON.stringify(STELE + ";window.Stele=Stele")};document.body.append(j)})()`);
  for (let x; (x = file.shift());) {
    const [nom, v] = x;
    const st = v.forme === "stele";
    await p.js(`(async()=>{const V=${JSON.stringify(v)},z=document.getElementById('z');z.innerHTML='';z.className=V.jour?'':'nuit';z.style.background=V.jour?'#F2F5F6':'#05070A';document.documentElement.classList.toggle('sombre',!V.jour);
      let B;${st ? `B=new Stele(z,{x:V.x,y:V.y,h:V.s});B.image('img/jeu.webp');B.mode(!!V.vie);`
        : `B=new Bloc(z,{nuit:!V.jour,teinte:V.teinte,fixe:!!V.fixe,etat:V.vie?'pret':'eteint',v:{x:V.x,y:V.y,s:V.s,part:V.part}});if(V.part<1)B.el.classList.add('partiel');B.image('img/jeu.webp');B.taille();`}
      await Promise.all([...z.querySelectorAll('img')].filter(i=>i.getAttribute('src')).map(i=>i.decode()));B.set({feu:V.feu,ouv:V.ouv});await new Promise(r=>setTimeout(r,120));await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)));return 1})()`);
    writeFileSync(join(OUT, nom + ".png"), await p.photo({ x: 0, y: 0, width: L, height: H }));
    // La stèle a toujours l'image derrière elle ; le bloc de la maquette, seulement dans son ouverture.
    cas.push({ nom, textures: 960, valeurs: { x: v.x / L, y: v.y / H, s: (v.s * (st ? 1 : 0.965)) / H, feu: v.feu, ouv: v.ouv, vie: v.vie, part: v.part, fixe: v.fixe ?? 0, fond: st ? 1 : 0, image: 1, voile: 1, images: 1, forme: v.forme ?? "bloc", teinte: st ? "rubis" : v.teinte, jour: v.jour, ptr: [0, 0] } });
  }
  if (p.erreurs.length) throw new Error(p.erreurs.join("\n"));
  }));
  cas.sort((a, b) => a.nom.localeCompare(b.nom));
  writeFileSync(join(OUT, "reference.json"), JSON.stringify({ taille: [L, H], entree: "entree.webp", cas }, null, 1) + "\n");
  console.log(`${cas.length} références`);
} finally { await c.fermer(); s.fermer(); }
