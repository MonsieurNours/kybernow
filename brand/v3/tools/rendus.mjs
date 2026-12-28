#!/usr/bin/env node
// Les images qui demandent le rendu du bloc : l'image fixe du démarrage, par
// système (docs/refonte-0.90/DEMARRAGE.md), et la stèle des consoles.
//
//   node brand/v3/tools/rendus.mjs     (Google Chrome requis)
//
// Le bloc éteint du démarrage est dessiné par la maquette elle-même (`Bloc` de
// cristal/moteur.js), sur fond transparent. Quand une app sait exporter son
// propre bloc, c'est cette exportation qui remplace l'image : la première image
// de l'app doit tomber exactement sur celle du système.
//
// Écrit produits/demarrage et produits/stele, avec leurs empreintes.
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { chrome, servir } from "./chrome.mjs";
import { AVIS, J, RACINE, V3 } from "./source.mjs";

const PRODUITS = join(V3, "produits"), sha = (b) => createHash("sha256").update(b).digest("hex").slice(0, 16);
const IMAGES = ["g-nuit", "g-jour", "d-eteint-nuit", "d-eteint-jour", "d-spectre-nuit", "d-spectre-jour"].map((n) => `docs/refonte-0.90/cristal/img/${n}.webp`);
const ENTREES = ["docs/refonte-0.90/cristal/moteur.js", "docs/refonte-0.90/cristal/style.css", ...IMAGES, "brand/v3/tools/rendus.mjs"];
/** Ce qui décide de ces images : ces fichiers, et les valeurs `startup.images` et `stele` de jetons.json. */
export const empreintesRendus = () => ({ ...Object.fromEntries(ENTREES.map((f) => [f, sha(readFileSync(join(RACINE, f)))])), valeurs: sha(JSON.stringify([J.startup.images, J.stele, J.colors.background])) });

const json = (o) => Buffer.from(JSON.stringify(o, null, 2) + "\n"), INFO = { author: "xcode", version: 1 }, NOM = { light: "clair", dark: "sombre" };

async function main() {
  const D = J.startup.images, faits = {}, fond = J.colors.background;
  for (const d of ["demarrage", "stele"]) rmSync(join(PRODUITS, d), { recursive: true, force: true });
  const ecris = (f, b) => { const p = join(PRODUITS, f); mkdirSync(dirname(p), { recursive: true }); writeFileSync(p, b); faits[f] = sha(b); };
  const s = await servir(RACINE), c = await chrome();
  try {
    const p = await c.page(1000, 1000);
    await p.va(s.url + "/docs/refonte-0.90/cristal/index.html");
    await p.commande("Emulation.setDefaultBackgroundColorOverride", { color: { r: 0, g: 0, b: 0, a: 0 } });
    await p.js(`(()=>{const st=document.createElement('style');st.textContent='html,body{background:none!important}.scene,#coque{display:none!important}#z{position:fixed;left:0;top:0}#z *{transition:none!important}';document.head.append(st);const z=document.createElement('div');z.id='z';document.body.append(z)})()`);
    /** Le bloc éteint de `cote` points, au centre (x, y) d'une surface l × h, à la densité k. */
    const bloc = async (theme, cote, k, l = cote, h = cote, x = l / 2, y = h / 2, plein = "transparent") => {
      await p.taille(Math.max(1000, Math.ceil(l)), Math.max(1000, Math.ceil(h)), k);
      await p.js(`(async()=>{const z=document.getElementById('z');z.innerHTML='';z.className='${theme === "dark" ? "nuit" : ""}';z.style.cssText='width:${l}px;height:${h}px;background:${plein}';document.documentElement.classList.toggle('sombre',${theme === "dark"});
        const B=new Bloc(z,{nuit:${theme === "dark"},fixe:true,etat:'eteint',v:{x:${x},y:${y},s:${cote},feu:0,ouv:0}});await Promise.all([...z.querySelectorAll('img')].filter(i=>i.getAttribute('src')).map(i=>i.decode()));B.taille();await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)));return 1})()`);
      return p.photo({ x: 0, y: 0, width: l, height: h });
    };

    // iPhone, iPad : un jeu d'images clair et sombre pour UILaunchScreen, et sa couleur de fond.
    const jeu = "demarrage/apple/Launch.xcassets/LaunchBlock.imageset", images = [];
    for (const [app, idiom] of [["iphone", "iphone"], ["ipad", "ipad"]]) for (const k of D[app].scales) for (const th of D[app].themes) {
      const f = `${app}-${NOM[th]}@${k}x.png`;
      ecris(`${jeu}/${f}`, await bloc(th, D[app].block, k));
      images.push({ ...(th === "dark" ? { appearances: [{ appearance: "luminosity", value: "dark" }] } : {}), filename: f, idiom, scale: `${k}x` });
    }
    ecris(`${jeu}/Contents.json`, json({ images, info: INFO }));
    const comp = (h) => ({ "color-space": "srgb", components: { alpha: "1.000", ...Object.fromEntries(["red", "green", "blue"].map((n, i) => [n, "0x" + h.slice(1 + 2 * i, 3 + 2 * i)])) } });
    ecris("demarrage/apple/Launch.xcassets/LaunchBackground.colorset/Contents.json", json({ colors: [{ color: comp(fond.light), idiom: "universal" }, { appearances: [{ appearance: "luminosity", value: "dark" }], color: comp(fond.dark), idiom: "universal" }], info: INFO }));
    ecris("demarrage/apple/Launch.xcassets/Contents.json", json({ info: INFO }));

    // Apple TV : le bloc seul, toujours sombre.
    const tv = "demarrage/tvos/Launch.xcassets/LaunchBlock.imageset";
    for (const k of D.appletv.scales) ecris(`${tv}/bloc@${k}x.png`, await bloc("dark", D.appletv.block, k));
    ecris(`${tv}/Contents.json`, json({ images: D.appletv.scales.map((k) => ({ filename: `bloc@${k}x.png`, idiom: "tv", scale: `${k}x` })), info: INFO }));
    ecris("demarrage/tvos/Launch.xcassets/LaunchBackground.colorset/Contents.json", json({ colors: [{ color: comp(fond.dark), idiom: "universal" }], info: INFO }));
    ecris("demarrage/tvos/Launch.xcassets/Contents.json", json({ info: INFO }));

    // Android : l'icône de l'écran de démarrage, 288 dp ; Android TV prend toujours la version sombre.
    const densites = { 1: "mdpi", 1.5: "hdpi", 2: "xhdpi", 3: "xxhdpi", 4: "xxxhdpi" }, A = D.android, res = "demarrage/android/res";
    for (const k of A.scales) for (const th of A.themes) {
      const b = await bloc(th, A.block, k, A.icon, A.icon);
      ecris(`${res}/drawable${th === "dark" ? "-night" : ""}-${densites[k]}/kn_splash_block.png`, b);
      if (th === "dark" && [2, 4].includes(k)) ecris(`${res}/drawable-television-${densites[k]}/kn_splash_block.png`, b);
    }
    for (const [d, th] of [["values", "light"], ["values-night", "dark"], ["values-television", "dark"]])
      ecris(`${res}/${d}/kn_splash.xml`, Buffer.from(`<?xml version="1.0" encoding="utf-8"?>\n<!-- ${AVIS.replace("generer.mjs", "rendus.mjs")} -->\n<resources>\n    <color name="kn_splash_background">${fond[th]}</color>\n</resources>\n`));

    // Téléviseurs LG : plein écran, le bloc déjà à sa place sur l'accueil.
    const W = D.webos;
    const plein = await bloc("dark", W.block, 1, W.width, W.height, W.x, W.y, fond.dark);
    ecris("demarrage/webos/splash.png", plein);
    // KyberNow Link OS (Plymouth) : la même, en attendant celle que l'app rend elle-même à la construction.
    ecris("demarrage/linkos/splash.png", plein);

    // La stèle : le cristal Spectre passé en Rubis, et la petite stèle entière.
    await p.taille(1000, 1000, 1);
    const q = J.stele, m = q.small, rubis = `hue-rotate(${q.hue}deg) saturate(${q.saturate})`;
    const toile = async (corps) => {
      const n = await p.js(`(async()=>{const charge=async n=>{const i=new Image;i.src='img/'+n+'.webp';await i.decode();return i};const R=await(${corps})(charge);window.B=R.map(([c,t])=>c.toDataURL('image/'+t,.92).split(',')[1]);return B.map(b=>b.length)})()`), r = [];
      for (let i = 0; i < n.length; i++) { let b = ""; for (let j = 0; j < n[i]; j += 1 << 20) b += await p.js(`B[${i}].slice(${j},${j + (1 << 20)})`); r.push(Buffer.from(b, "base64")); }
      return r;
    };
    for (const t of ["nuit", "jour"]) {
      const [webp, png] = await toile(`async charge=>{const i=await charge('d-spectre-${t}');return[[960,'webp'],[480,'png']].map(([n,f])=>{const c=document.createElement('canvas');c.width=c.height=n;const x=c.getContext('2d');x.imageSmoothingQuality='high';x.filter='${rubis}';x.drawImage(i,0,0,n,n);return[c,f]})}`);
      ecris(`stele/d-rubis-${t}.webp`, webp); ecris(`stele/d-rubis-${t}.png`, png);
      for (const allumee of [true, false]) {
        const [a, b] = await toile(`async charge=>{const F=500,g=await charge('g-${t}'),d=await charge('${allumee ? `d-spectre-${t}` : "d-eteint-nuit"}'),c=document.createElement('canvas');c.width=F*${q.width};c.height=F;const x=c.getContext('2d'),L=F*${q.width},H=F*${q.half},I=F*${m.image};x.imageSmoothingQuality='high';
          const moitie=(y,r,pts,i,ix,iy,f)=>{x.save();x.beginPath();x.roundRect(0,y,L,H,r.map(v=>v*F));x.clip();x.beginPath();pts.forEach(([a,b],k)=>x[k?'lineTo':'moveTo'](a*F,y+b*F));x.closePath();x.clip();x.filter=f;x.drawImage(i,ix,iy,I,I);x.restore()};
          moitie(0,[${m.radiusLarge},${m.radiusSmall},0,0],[[0,0],[${q.width},0],[${q.width},${m.cutTop}],[0,${q.half}]],g,0,0,'${allumee ? "none" : `brightness(${m.off})`}');
          moitie(F-H,[0,0,${m.radiusLarge},${m.radiusSmall}],[[${q.width},${m.gap}],[${q.width},${q.half}],[0,${q.half}],[0,${m.cutBottom}]],d,L-I,F-I,'${allumee ? rubis : "none"}');return[[c,'webp'],[c,'png']]}`);
        const nom = `stele/petite-${allumee ? "allumee" : "eteinte"}-${t}`;
        ecris(nom + ".webp", a); ecris(nom + ".png", b);
      }
    }
    if (p.erreurs.length) throw new Error(p.erreurs.join("\n"));
  } finally { await c.fermer(); s.fermer(); }
  writeFileSync(join(PRODUITS, "demarrage/empreintes.json"), JSON.stringify({ entrees: empreintesRendus(), images: Object.fromEntries(Object.entries(faits).sort(([a], [b]) => (a < b ? -1 : 1))) }, null, 1) + "\n");
  console.log(`${Object.keys(faits).length} fichiers`);
}
if (process.argv[1] === fileURLToPath(import.meta.url)) await main();
