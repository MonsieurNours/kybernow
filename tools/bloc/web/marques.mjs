#!/usr/bin/env node
// Les marques d'étape des pages (brand/v3/produits/web/etapes.js) à côté de celles de la maquette (`cxM` de link.js), aux mêmes instants.
//   node tools/bloc/web/marques.mjs <dossier>     maquette.png et page.png : une rangée par thème et teinte ; à venir, en cours (0, 500, 650, 800 ms), faite, mouvement réduit
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { chrome, servir } from "../../../brand/v3/tools/chrome.mjs";

const OUT = resolve(process.argv[2]), s = await servir(resolve(dirname(fileURLToPath(import.meta.url)), "../../..")), c = await chrome(process.argv.slice(3));
const W = 7 * 60 + 6 * 40 + 60, H = 120, INSTANTS = [0, 500, 650, 800];
mkdirSync(OUT, { recursive: true });
try {
  for (const calme of [false, true]) {
    const p = await c.page(W, 6 * H); await p.media({ "prefers-reduced-motion": calme ? "reduce" : "no-preference" });
    const rangees = [true, false].flatMap((nuit) => ["spectre", "glacier", "rubis"].map((t) => [nuit, t]));
    const boite = (corps) => `<div style="display:flex;gap:40px;padding:30px;font-size:${60 / 1.24}px;line-height:0">${corps}</div>`;
    // La maquette : ses propres styles et son propre tracé.
    await p.va(s.url + "/docs/refonte-0.90/cristal/index.html");
    await p.js(`(async()=>{const z=document.createElement('div');z.id='z';z.style.cssText='position:fixed;inset:0;z-index:9999;background:#000';
      const li=(k)=>'<li class="'+k+'" style="display:block;height:auto;width:60px">'+cxM+'</li>',L=[${calme ? "'','','','','','','la'" : "'','la','la','la','la','fait',''"}];
      document.documentElement.classList.remove('sombre');
      z.innerHTML=${JSON.stringify(rangees)}.map(([n,t])=>'<div class="'+(n?'nuit':'')+'" data-teinte="'+t+'" style="background:var(--e0);color:var(--g)"><div class="cx" data-teinte="'+t+'" style="display:flex;gap:40px;margin:0;width:auto;padding:30px;--t:${60 / 1.24}px;line-height:0">'+L.map(li).join('')+'</div></div>').join('');
      const st=document.createElement('style');st.textContent='#z .cx::before{display:none}#z .cx-m{margin:0;display:block}#z *{transition:none!important}';document.head.append(st);document.body.append(z);
      z.querySelectorAll('.cx').forEach(r=>[...r.querySelectorAll('.la .cx-t')].forEach((e,i)=>e.getAnimations().forEach(a=>{a.pause();a.currentTime=1600+${JSON.stringify(INSTANTS)}[i]})));
      await new Promise(r=>setTimeout(r,150))})()`);
    writeFileSync(join(OUT, `maquette${calme ? "-calme" : ""}.png`), await p.photo());
    await p.va(s.url + "/brand/v3/tools/vide.html");
    await p.js(`(async()=>{const {Steps,stepMark,paintMark}=await import('/brand/v3/produits/web/etapes.js'),l=document.createElement('link');l.rel='stylesheet';l.href='/brand/v3/produits/web/kybernow.css';await new Promise(r=>{l.onload=r;document.head.append(l)});document.body.style.margin=0;
      const vues=${JSON.stringify(INSTANTS)}.map(ms=>{const s=new Steps('computer');s.tick(0);s.at('connecting');s.tick(1600);return s.tick(3200+ms).rows}),c=new Steps('computer',true).tick(0).rows,L=${calme ? "[2,2,2,2,2,2].map(i=>vues[0][i]).concat(c[0])" : "[vues[0][2],...vues.map(v=>v[1]),vues[0][0],vues[0][2]]"};
      const ink={todo:'var(--kn-step-todo)',now:'var(--kn-text)',done:'var(--kn-step-done)'};
      for(const [n,t] of ${JSON.stringify(rangees)}){const d=document.createElement('div');d.dataset.theme=n?'dark':'light';d.dataset.tint=t;d.style.background='var(--kn-background)';d.innerHTML=${JSON.stringify(boite(""))};for(const r of L){const e=document.createElement('span');e.style.color=ink[r.state];const m=stepMark();m.style.display='block';e.append(m);paintMark(m,r);d.firstChild.append(e)}document.body.append(d)}
      await new Promise(r=>setTimeout(r,150))})()`);
    writeFileSync(join(OUT, `page${calme ? "-calme" : ""}.png`), await p.photo());
    if (p.erreurs.length) throw new Error(p.erreurs.join("\n"));
  }
} finally { await c.fermer(); s.fermer(); }
