// Relève les gestes de cristal/mouvement.js dans Chrome et en écrit des valeurs
// de référence (brand/v3/source/mouvement-vecteurs.json) : ce que la maquette
// fait vraiment, image par image, pour des surfaces et des commandes variées.
// Les essais du cœur (apps/core/rules/src/mouvement) et ceux du web les lisent.
//
//   node brand/v3/tools/releve-mouvement.mjs               relève la maquette (Google Chrome requis)
//   node brand/v3/tools/releve-mouvement.mjs --verifier    compare la maquette aux relevés gardés
//   node brand/v3/tools/releve-mouvement.mjs --web         compare le module des pages (produits/web/mouvement.js)
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { chrome, servir } from "./chrome.mjs";
import { RACINE } from "./maquette.mjs";

const PAGE = `(async()=>{
const n=v=>+(+v).toFixed(3),px=s=>s==='none'||!s?[0,0]:s.split(' ').map(parseFloat).concat(0).slice(0,2).map(n);
document.body.style.margin=0;
const boite=(l,h,x=300,y=250)=>{const e=document.createElement('div');e.style.cssText='position:absolute;left:'+x+'px;top:'+y+'px;width:'+l+'px;height:'+h+'px;background:#123';document.body.append(e);return e};
const enfant=(p,[x,y,l,h])=>{const e=document.createElement('i');e.style.cssText='position:absolute;display:block;left:'+x+'px;top:'+y+'px;width:'+l+'px;height:'+h+'px';p.append(e);return e};
const T=[0,.1,.25,.5,.75,.9,1];
const vus=(anims,lire)=>{const D=Math.max(...anims.map(a=>a.effect.getComputedTiming().endTime));anims.forEach(a=>a.pause());return T.map(t=>{const ms=t*D;anims.forEach(a=>a.currentTime=ms);return{ms:n(ms),...lire()}})};
const abscisse=(e,w)=>{const o=document.createElement('div');o.style.cssText='position:absolute;width:'+w+'px;height:0';const i=document.createElement('div');i.style.cssText='position:absolute;left:'+e;o.append(i);document.body.append(o);const v=parseFloat(getComputedStyle(i).left);o.remove();return n(v)};
const couper=(s,sep)=>{const r=[];let c='',p=0;for(const x of s){if(x==='(')p++;if(x===')')p--;if(x===sep&&!p){r.push(c.trim());c=''}else c+=x}r.push(c.trim());return r};
const polygone=(s,l,h)=>couper(s.match(/^polygon\\((.*)\\)$/)[1],',').map(p=>{const[x,y]=couper(p,' ');return[abscisse(x,l),abscisse(y,h)]});
const S=[[392,300,0,[330,-40,32,36]],[392,300,16,[200,-30,120,28]],[392,300,16,[340,330,40,40]],[853,533,28,null],[240,120,0,[-60,40,44,44]],[1190,420,30,[60,470,180,90]],[320,560,26,[150,800,40,40]]];
const ENF=[[16,16,200,24],[16,60,360,44],[16,240,120,40],[300,200,60,60]];
const ouvre=[],ferme=[],reprise=[];
for(const [l,h,co,c] of S){
 const e=boite(l,h),cmd=c&&{left:300+c[0],top:250+c[1],right:300+c[0]+c[2],bottom:250+c[1]+c[3]};const fils=ENF.filter(x=>x[0]+x[2]<=l&&x[1]+x[3]<=h).map(r=>[r,enfant(e,r)]);
 Mouv.ouvre(e,{depuis:cmd,co});const A=e.getAnimations({subtree:true}),F=e.querySelector('@F');
 const elements=fils.map(([r,x])=>{const t=x.getAnimations()[0].effect.getComputedTiming();return{rect:r,retard:n(t.delay),duree:n(t.duration),decalage:px(x.getAnimations()[0].effect.getKeyframes()[0].translate)}});
 const v=vus(e.getAnimations().concat(F.getAnimations()),()=>{const s=getComputedStyle(e);return{d:n(parseFloat(s.getPropertyValue('@D'))),trait:n(getComputedStyle(F).opacity)}});
 const duree=n(F.getAnimations()[0].effect.getComputedTiming().duration);
 // la coupe à mi-course, telle que Chrome la calcule
 e.getAnimations().forEach(a=>a.currentTime=duree*.25);const s=getComputedStyle(e);
 ouvre.push({taille:[l,h],coin:co,commande:c,bas:F.classList.contains('@B'),duree,instants:v,coupe:{d:n(parseFloat(s.getPropertyValue('@D'))),points:polygone(s.clipPath,l,h)},elements});
 A.forEach(a=>a.cancel());e.remove();
 const g=boite(l,h);Mouv.ferme(g,{vers:cmd,co});const B=g.getAnimations();ferme.push({taille:[l,h],coin:co,commande:c,bas:g.style.clipPath.startsWith('polygon(100%'),duree:n(B[0].effect.getComputedTiming().duration),instants:vus(B,()=>{const s=getComputedStyle(g);return{d:n(parseFloat(s.getPropertyValue('@D'))),opacite:n(s.opacity)}})});B.forEach(a=>a.cancel());g.remove();
 // interruption : ouvert à 30 %, refermé, puis rouvert à 40 % de la fermeture
 const r=boite(l,h);Mouv.ouvre(r,{depuis:cmd,co});let R=r.getAnimations();const D1=R[0].effect.getComputedTiming().duration;R.forEach(a=>{a.pause();a.currentTime=D1*.3});const d1=n(parseFloat(getComputedStyle(r).getPropertyValue('@D')));
 Mouv.ferme(r,{vers:cmd,co});R=r.getAnimations();const p=R.find(a=>a.effect.getKeyframes()[0]['@D']!==undefined).effect.getKeyframes();const f0=n(parseFloat(p[0]['@D'])),f1=n(parseFloat(p[1]['@D']));R.forEach(a=>{a.pause();a.currentTime=68});const d2=n(parseFloat(getComputedStyle(r).getPropertyValue('@D')));
 Mouv.ouvre(r,{depuis:cmd,co});const q=r.getAnimations().find(a=>a.effect.getKeyframes()[0]['@D']!==undefined),qk=q.effect.getKeyframes();
 reprise.push({taille:[l,h],coin:co,commande:c,ouvertA:d1,ferme:[f0,f1],fermeA:d2,rouvre:[n(parseFloat(qk[0]['@D'])),n(parseFloat(qk[1]['@D']))],duree:n(q.effect.getComputedTiming().duration),elementsRejoues:r.querySelectorAll('i:not(@F)').length});r.remove()}
// cascade
const L=boite(400,900),it=Array.from({length:26},(_,i)=>enfant(L,[0,i*30,200,24]));Mouv.cascade(it,{});
const cascade=it.map(e=>{const a=e.getAnimations()[0];if(!a)return null;const t=a.effect.getComputedTiming();return{retard:n(t.delay),duree:n(t.duration),decalage:px(a.effect.getKeyframes()[0].translate)}});L.remove();
// passe, dans les deux sens
const passe=[];for(const sens of[1,-1]){const e=boite(300,200);e.style.height='auto';e.innerHTML='<p style="height:200px;margin:0">a</p>';Mouv.passe(e,()=>{e.innerHTML='<p style="height:320px;margin:0">b</p><p style="height:20px;margin:0">c</p>'},{sens});
 const f=e.querySelector('@G').getAnimations()[0],t=e.getAnimations()[0],c=[...e.children].filter(x=>!x.matches('@G')).map(x=>{const a=x.getAnimations()[0],q=a.effect.getComputedTiming();return{retard:n(q.delay),duree:n(q.duration),decalage:px(a.effect.getKeyframes()[0].translate)}});
 passe.push({sens,depart:{duree:n(f.effect.getComputedTiming().duration),decalage:px(f.effect.getKeyframes()[1].translate)},taille:{duree:n(t.effect.getComputedTiming().duration),de:n(parseFloat(t.effect.getKeyframes()[0].height)),a:n(parseFloat(t.effect.getKeyframes()[1].height))},entrees:c});e.remove()}
// deplie
const deplie=[];{const e=boite(300,0);e.style.height='';e.innerHTML='<p style="height:120px;margin:0">x</p>';e.hidden=true;const lis=()=>{const a=e.getAnimations()[0],t=a.effect.getComputedTiming(),k=a.effect.getKeyframes();return{duree:n(t.duration),de:n(parseFloat(k[0].height)),a:n(parseFloat(k[1].height)),opacite:[n(k[0].opacity),n(k[1].opacity)],anim:a,instants:vus([a],()=>({hauteur:n(e.offsetHeight?parseFloat(getComputedStyle(e).height):0)}))}};
 e.style.cssText+=';display:block';e.hidden=false;e.hidden=true;e.style.display='';Mouv.deplie(e,true);let r=lis();r.anim.currentTime=60;const milieu=e.offsetHeight;const{anim:_1,...o}=r;deplie.push({ouvert:true,...o});Mouv.deplie(e,false);r=lis();const{anim:_2,...p}=r;deplie.push({ouvert:false,reprisA:milieu,...p});e.remove()}
// repere
const g=boite(300,44),b1=enfant(g,[3,3,80,38]),b2=enfant(g,[140,3,120,38]);Mouv.repere(g,b1);Mouv.repere(g,b2);const ra=g.querySelector('@R').getAnimations()[0];
const repere={de:[3,3,80,38],a:[140,3,120,38],duree:n(ra.effect.getComputedTiming().duration),instants:vus([ra],()=>{const s=getComputedStyle(g.querySelector('@R'));return{x:px(s.translate)[0],l:n(parseFloat(s.width))}})};
return{ouvre,ferme,reprise,cascade,passe,deplie,repere}})()`;

// Mouvement réduit : ce qui reste animé, geste par geste (durée et opacités ; vide : l'état final tout de suite).
const REDUIT = `(async()=>{const n=v=>+(+v).toFixed(3),lis=l=>l.map(a=>({duree:n(a.effect.getComputedTiming().duration),opacite:a.effect.getKeyframes().map(k=>n(k.opacity))}));
const e=document.createElement('div');e.style.cssText='position:absolute;left:300px;top:250px;width:392px;height:300px';e.innerHTML='<p>a</p><p>b</p>';document.body.append(e);const tout=()=>lis(e.getAnimations({subtree:true})),vide=()=>e.getAnimations({subtree:true}).forEach(a=>a.cancel()),r={};
Mouv.ouvre(e,{co:16});r.ouvre=tout();vide();Mouv.ferme(e,{co:16});r.ferme=tout();vide();Mouv.passe(e,()=>{e.innerHTML='<p>c</p>'},{sens:1});r.passe=tout();vide();
const d=document.createElement('div');d.textContent='x';e.append(d);d.hidden=true;Mouv.deplie(d,true);r.deplie=tout();r.deplieVisible=!d.hidden;await Mouv.deplie(d,false);r.replieVisible=!d.hidden;d.hidden=false;
Mouv.cascade(e.children,{});r.cascade=tout();Mouv.repere(e,e.children[0]);Mouv.repere(e,d);r.repere=tout();e.remove();return r})()`;
// La maquette, ou le module que les pages reçoivent (--web) : mêmes gestes, autres noms.
const WEB = process.argv.includes("--web"), SORTIE = join(RACINE, "brand/v3/source/mouvement-vecteurs.json");
const NOMS = WEB ? { "@D": "--kn-d", "@F": ".kn-front", "@G": ".kn-ghost", "@R": ".kn-marker", "@B": "end" } : { "@D": "--m-d", "@F": ".m-front", "@G": ".m-fantome", "@R": ".m-repere", "@B": "b" };
const page = PAGE.replace(/@[DFGRB]/g, (k) => NOMS[k]);
const CHARGE = WEB
  ? `import('/brand/v3/produits/web/mouvement.js').then(M=>{window.Mouv={ouvre:(e,o={})=>M.open(e,{from:o.depuis,chamfer:o.co,items:o.items}),ferme:(e,o={})=>M.close(e,{to:o.vers,chamfer:o.co}),passe:(e,r,o={})=>M.swap(e,r,{direction:o.sens,items:o.items}),deplie:M.expand,repere:M.marker,cascade:(l,o={})=>M.cascade(l,{direction:o.sens,shift:o.dx,delay:o.delai})};return 1})`
  : `new Promise((ok,ko)=>{const s=document.createElement('script');s.src='/docs/refonte-0.90/cristal/mouvement.js';s.onload=()=>ok(1);s.onerror=ko;document.head.append(s)})`;
const s = await servir(RACINE), c = await chrome();
try {
  const p = await c.page(1600, 1400);
  await p.va(s.url + "/brand/v3/tools/vide.html");
  await p.js(CHARGE);
  const v = await p.js(page);
  await p.media({ "prefers-reduced-motion": "reduce" });
  v.reduit = await p.js(REDUIT.replace(/@[DFGRB]/g, (k) => NOMS[k]));
  if (p.erreurs.length) throw new Error(p.erreurs.join("\n"));
  const texte = JSON.stringify({ $comment: "Relevé dans Chrome sur cristal/mouvement.js par brand/v3/tools/releve-mouvement.mjs : ne pas retoucher.", ...v }, null, 1)
    .replace(/\[\s+(-?[\d.]+(?:,\s+-?[\d.]+)*)\s+\]/g, (_, x) => "[" + x.replace(/\s+/g, " ") + "]")
    .replace(/\{\s+("ms"[^{}]*?)\s+\}/g, (_, x) => "{ " + x.replace(/\s+/g, " ") + " }");
  if (WEB || process.argv.includes("--verifier")) {
    const egal = readFileSync(SORTIE, "utf8") === texte + "\n";
    console.log(egal ? `${WEB ? "module web" : "maquette"} : identique aux relevés` : "différent des relevés");
    process.exitCode = egal ? 0 : 1;
  } else { writeFileSync(SORTIE, texte + "\n"); console.log(`mouvement-vecteurs.json : ${texte.length} octets`); }
} finally { await c.fermer(); s.fermer(); }
