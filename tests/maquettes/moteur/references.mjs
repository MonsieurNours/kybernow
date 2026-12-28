// Produit les images de référence, en parallèle, et ne refait que ce qui a changé.
import {existsSync,readFileSync,readdirSync,rmSync} from 'node:fs';
import {cpus} from 'node:os';
import {join} from 'node:path';
import {BANC,SORTIE,ecris,parallele,sha} from './outils.mjs';
import {ouvreChrome} from './chrome.mjs';
import {copieFigee,sers} from './serveur.mjs';
import {ZONES,joue} from './capture.mjs';
import {lisPng} from './png.mjs';

const MOTEUR=sha(...['capture.mjs','horloge.js','releve.js'].map(f=>readFileSync(join(BANC,'moteur',f)))).slice(0,12);
export const GPU=process.env.BANC_GPU?process.env.BANC_GPU==='1':process.platform==='darwin';
export const TRAVAILLEURS=+process.env.BANC_TRAVAILLEURS||Math.max(2,Math.min(10,Math.floor(cpus().length*.6)));
export const dossierRef=(emp)=>join(SORTIE,'references',emp);
export const pixels=im=>sha(Buffer.from(im.d.buffer,im.d.byteOffset,im.d.byteLength),`${im.l}x${im.h}`).slice(0,16);

export async function references(L,{refaire=false,dit=()=>{},instants}={}){const{empreinte,dossier}=copieFigee(),D=dossierRef(empreinte);let version='';const soucis=[];
 for(const v of['references','copie']){const d=join(SORTIE,v);if(existsSync(d))for(const x of readdirSync(d))if(!x.startsWith(empreinte))rmSync(join(d,x),{recursive:true,force:true})} // d'anciennes maquettes
 const faire=L.map(p=>{const{dit:_,parent:__,...def}=p.ecran,sig=sha(JSON.stringify([MOTEUR,ZONES,def,p.appareil,p.instant,GPU])).slice(0,16),base=join(D,p.cle+(p.instant!=null?`@${p.instant}`:''));return{...p,sig,png:base+'.png',json:base+'.json'}});
 const reste=faire.filter(p=>{if(refaire||!existsSync(p.png)||!existsSync(p.json))return true;try{return JSON.parse(readFileSync(p.json)).sig!==p.sig}catch{return true}});
 if(reste.length){const s=await sers(dossier,{maquettes:true});let n=0;
  try{await parallele(reste,TRAVAILLEURS,{async ouvre(){const c=await ouvreChrome({gpu:GPU});version=c.version;return{c,p:await c.page(),n:0}},ferme:o=>o.c.ferme()},async(p,o)=>{
   for(let essai=0;;essai++)try{if(o.n++>60||essai){await o.c.ferme();const c=await ouvreChrome({gpu:GPU});Object.assign(o,{c,p:await c.page(),n:0})}
     const r=await Promise.race([joue(o.p,s.url,p.ecran,p.appareil,p),new Promise((_,j)=>setTimeout(()=>j(Error('plus de 60 s')),60000).unref())]);
     ecris(p.png,r.image);ecris(p.json,JSON.stringify({sig:p.sig,cle:p.cle,dit:p.ecran.dit,chrome:o.c.version,pixels:pixels(lisPng(r.image)),...r.releve}));break}
    catch(e){if(essai||/rien à (toucher|choisir)|cadre absent|geste inconnu|erreur dans la maquette/.test(e.message)){soucis.push({cle:p.cle,erreur:e.message});rmSync(p.png,{force:true});break}}
   dit(++n,reste.length,p.cle)})}finally{await s.ferme()}}
 return{prises:faire,faites:reste.length,soucis,empreinte,dossier:D}}
