#!/usr/bin/env node
// Ce que la vue des pages garantit, joué dans Chrome sans fenêtre : une
// connexion n'attend jamais le dessin, les gestes gardent leur ordre, un seul
// moteur pour toute la page.
//   node tools/bloc/web/essais.mjs [--image=250] [option de Chrome…]
// --image=250 espace les images de 250 ms, comme un rendu logiciel sur une machine
// chargée : les essais jugent le code, jamais la machine. On attend donc un état
// (`phase`, `jusqua`), pas une durée devinée.
import { createServer } from "node:http";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { chrome, servir } from "../../../brand/v3/tools/chrome.mjs";

const s = await servir(resolve(dirname(fileURLToPath(import.meta.url)), "../../..")), options = process.argv.slice(2);
const image = Number(options.find((o) => o.startsWith("--image="))?.slice(8) ?? 0), c = await chrome(options.filter((o) => !o.startsWith("--image=")));
// Un serveur qui accepte et ne répond jamais.
const muet = createServer(() => {}); await new Promise((ok) => muet.listen(0, "127.0.0.1", ok));
let echecs = 0;
const ESSAIS = {
  // Un geste suit l'heure : entre deux images espacées de plus de 500 ms, une phase peut commencer et finir. L'ordre reste.
  "connexion ordinaire": ["", `await V.ready;await V.picture(IM);creux=0;b.open();b.videoReady();await phase('gone');b.close();await phase('rest');const T='lighting,opening,inside,handing,gone,closing,dimming,rest'.split(',');return creux>500&&T.filter(x=>P.includes(x)).join()===P.join()?T.join():P.join()`, "lighting,opening,inside,handing,gone,closing,dimming,rest"],
  "vidéo prête avant l'ouverture": ["", `await V.ready;b.videoReady();b.beam(1,50);await dort(200);b.open();await phase('gone');return P.at(-1)`, "gone"],
  "textures introuvables": ["url:n=>'/absent/'+n", `b.open();b.videoReady();await phase('gone');b.close();await phase('rest');return P.at(-1)+V.failed`, "resttrue"],
  "textures qui n'arrivent jamais": [`url:n=>'http://127.0.0.1:${muet.address().port}/'+n`, `b.open();b.videoReady();await phase('gone');return P.at(-1)`, "gone"],
  // Chrome peut réveiller une page une fraction de milliseconde avant l'heure : ici, 400 ms avant, à coup sûr.
  "textures qui n'arrivent jamais, minuterie en avance": [`url:n=>'http://127.0.0.1:${muet.address().port}/'+n`, `b.open();b.videoReady();await jusqua(()=>V.late);V.born+=400;await phase('gone');return P.at(-1)`, "gone"],
  "textures arrivées : pas d'image de trop au terme de l'attente": ["", `const vu=[];await V.ready;await images(3);vu.push(V.late===undefined);let n=0;V.onframe=()=>{n++};await jusqua(()=>performance.now()-V.born>1700);await images(3);return [...vu,n].join()`, "true,0"],
  "sans WebGL": ["still:true", `b.open();b.videoReady();await phase('gone');b.close();await phase('rest');return P.at(-1)`, "rest"],
  "contexte perdu en pleine ouverture, puis rendu": ["", `await V.ready;await V.picture(IM);await dort(100);const x=V.screen.engine.g.getExtension('WEBGL_lose_context');b.open();await phase('opening');x.loseContext();b.videoReady();await phase('gone');const f=V.failed;x.restoreContext();await jusqua(()=>!V.failed);b.close();await phase('rest');await jusqua(()=>V.screen.before);return [f,V.failed,!!V.screen.before].join()`, "true,false,true"],
  "image puis fermeture : l'ordre est tenu": ["", `await V.ready;await V.picture(IM);b.open();b.videoReady();await phase('gone');const L=[],r=V.raw,p=r.setPicture.bind(r),c=r.close.bind(r);r.setPicture=x=>{L.push('image');p(x)};r.close=x=>{L.push('fermer');c(x)};V.picture(IM+'?2');b.close();await phase('rest');return L.join()`, "image,fermer"],
  "image illisible : les gestes passent": ["", `await V.ready;await V.picture(IM);V.picture('/absent.webp');b.open();b.videoReady();await phase('gone');return P.at(-1)`, "gone"],
  "vingt blocs, un seul moteur": ["", `await V.ready;const l=Array.from({length:20},()=>{const d=document.createElement('div');d.style.cssText='position:absolute;width:300px;height:200px';document.body.append(d);return new M.BlockView(d,{place:{x:100,y:90,side:120},url:URLS})});await Promise.all(l.map(v=>v.ready));await dort(300);const e=new Set(l.map(v=>v.screen.engine));e.add(V.screen.engine);const n=e.size,g=V.screen.engine.g,t=V.screen.engine.textures.size;l.forEach(v=>v.destroy());return [n,t,g.isContextLost()].join()`, "1,6,false"],
  "vignette : jamais de moteur": ["place:{x:21,y:21,side:42}", `await dort(200);return [V.raw.program,!!V.screen].join()`, "still,false"],
  "créé à zéro, agrandi : vivant": ["place:{x:0,y:0,side:0}", `await V.picture(IM);await dort(150);const a=[V.raw.program,!!V.screen];b.moveTo({x:300,y:280,side:300},200);await jusqua(()=>V.screen?.before&&b.place.side===300);await images(2);const d=V.to.getImageData(250,230,1,1).data;return [...a,V.raw.program,!!V.fixed,V.canvas.style.display,!!V.screen?.image,d[0]>165,b.place.side].join()`, "still,false,live,false,,true,true,300"],
  "vignette agrandie sans WebGL : toujours fixe": ["place:{x:0,y:0,side:42},still:true", `b.setPlace({x:300,y:280,side:300});await dort(200);b.open();b.videoReady();await phase('gone');return [V.raw.program,!!V.fixed].join()`, "still,true"],
  "retour en mouvement réduit : un fondu": ["", `await V.ready;await V.picture(IM);b.setReduced(true);await dort(60);b.open();b.videoReady();await phase('gone');const F=[];V.onframe=f=>F.push(f.capture&&f.fade===1);b.close();await phase('rest');return F.filter(Boolean).length===1`, true],
  "étapes : le trait et la lueur suivent, la fin tout de suite": ["", `await V.ready;await V.picture(IM);let d;const E=await import('/brand/v3/produits/web/etapes.js'),s=new E.Steps(),L=[],R=E.run(s,v=>{d=v;if(L.at(-1)!==v.current)L.push(v.current),b.step(v.current+1,v.count)});let lueur=0;V.onframe=f=>{lueur=f.n[33]};s.at('first_images');R.wake();
    await jusqua(()=>d?.current===2&&!b.v.beam.moving&&lueur===1);const a=[L.join(''),b.v.beam.now.toFixed(2),lueur];s.picture();R.wake();b.open();b.videoReady();await phase('gone');R.stop();return [...a,lueur,d.next].join()`, "012,0.67,1,0,Infinity"],
  // Avec, une fois caché, des verdicts « carte trop lente » arrivés en retard.
  "étapes : ni dessin ni calcul quand le bloc est hors de vue": ["", `await V.ready;await V.picture(IM);b.step(2,3);await jusqua(()=>b.v.glow.now===1);let n=0,juge;const S=V.screen,t=S.draw.bind(S);S.draw=(...x)=>{n++;juge=x[3]??juge;return t(...x)};await images(5);const vu=n>0;document.getElementById('z').style.transform='translateY(5000px)';await jusqua(()=>!V.visible);await images(2);n=0;V.onframe=()=>{n++};Object.assign(V.raw,{tired:false,tiredRuns:0,slow:0,warm:0});for(let i=0;i<3;i++)juge(99);await images(10);const cache=n;V.onframe=null;document.getElementById('z').style.transform='';await jusqua(()=>n>0);return [vu,cache,n>0].join()`, "true,0,true"],
  "étapes : annuler éteint la lueur pour de bon": ["", `await V.ready;await V.picture(IM);const E=await import('/brand/v3/produits/web/etapes.js'),s=new E.Steps(),R=E.run(s,v=>{b.step(v.current+1,v.count)});await jusqua(()=>b.v.glow.now===1);s.at('first_images');R.stop();b.close();await jusqua(()=>b.v.glow.now===0&&b.v.beam.now===0&&!Object.values(b.v).some(x=>x.moving));await images(4);let n=0;V.onframe=()=>{n++};await images(10);return [b.v.glow.now,b.v.beam.now,n].join()`, "0,0,0"],
  "étapes en mouvement réduit : une image, pas de boucle": ["", `await V.ready;await V.picture(IM);b.setReduced(true);await jusqua(()=>!b.v.fade.moving);await images(2);let n=0;const S=V.screen,t=S.draw.bind(S);S.draw=(...x)=>{n++;return t(...x)};b.step(2,3);await jusqua(()=>n>0);await images(3);n=0;await images(20);return [n,b.v.beam.now.toFixed(2)].join()`, "0,0.33"],
  "retour de session : l'image tout de suite": ["", `await V.ready;await V.picture(IM);await dort(80);b.open();b.videoReady();await phase('gone');const cache=V.canvas.style.display;b.close();await new Promise(r=>{V.onframe=()=>{V.onframe=null;r()}});const d=V.to.getImageData(640,300,1,1).data;return cache+(d[0]+d[1]+d[2]>60)`, "nonetrue"],
};
try {
  const p = await c.page(1280, 800);
  if (image) await p.commande("Page.addScriptToEvaluateOnNewDocument", { source: `{const r=requestAnimationFrame.bind(window);window.requestAnimationFrame=f=>setTimeout(()=>r(f),${image});window.cancelAnimationFrame=clearTimeout}` });
  for (const [nom, [vue, corps, attendu]] of Object.entries(ESSAIS)) {
    await p.va(s.url + "/brand/v3/tools/vide.html");
    const r = await p.js(`(async()=>{const M=await import('/brand/v3/produits/web/plongee.js'),P=[],IM='/brand/v3/produits/plongee/reference/entree.webp',dort=ms=>new Promise(r=>setTimeout(r,ms));
      const URLS=n=>'/brand/v3/produits/'+(n.startsWith('stele')?n:n.startsWith('textures')?'plongee/textures/480/'+n.slice(9):'plongee/'+n)+'.webp';
      document.body.innerHTML='<div id="z" style="position:absolute;inset:0"></div>';const V=new M.BlockView(document.getElementById('z'),{place:{x:300,y:280,side:300},url:URLS,${vue}}),b=V.block;V.onphase=x=>P.push(x);
      // Bloqué : 8 s sans une image. Une machine lente en fait encore ; 25 s pour tout l'essai, avant que l'outil ne perde patience.
      const tick=V.raw.tick.bind(V.raw),debut=performance.now();let vue=0,creux=0;V.raw.tick=t=>{const n=performance.now();creux=Math.max(creux,n-vue);vue=n;return tick(t)};
      const attend=async vrai=>{const t=performance.now();while(!vrai()){const n=performance.now();if(n-Math.max(t,vue)>8000||n-debut>25000)return false;await dort(10)}return true};
      const phase=async x=>{if(!await attend(()=>P.at(-1)===x))throw Error('bloqué : '+P.join())},jusqua=attend;
      const images=async n=>{while(n--)await new Promise(requestAnimationFrame)};
      try{${corps}}catch(e){return 'ERREUR '+e.message}})()`);
    const ok = r === attendu; if (!ok) echecs++;
    console.log(`${ok ? "ok    " : "ÉCHEC "} ${nom}${ok ? "" : ` : ${r} au lieu de ${attendu}`}`);
  }
  if (p.erreurs.length) { echecs++; console.log(p.erreurs.join("\n")); }
} finally { await c.fermer(); s.fermer(); muet.closeAllConnections(); muet.close(); }
process.exitCode = echecs ? 1 : 0;
