// Petits outils communs du banc : chemins, empreintes, travail en parallèle, messages.
import {createHash} from 'node:crypto';
import {existsSync,mkdirSync,readFileSync,readdirSync,statSync,writeFileSync} from 'node:fs';
import {dirname,join,relative,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';

export const BANC=resolve(dirname(fileURLToPath(import.meta.url)),'..');
export const DEPOT=resolve(BANC,'../..');
export const CRISTAL=join(DEPOT,'docs/refonte-0.90/cristal');
export const SORTIE=process.env.BANC_SORTIE?resolve(process.env.BANC_SORTIE):join(BANC,'.sortie');

export class Souci extends Error{constructor(m,code=2){super(m);this.code=code}}
export const lisJson=f=>{try{return JSON.parse(readFileSync(f,'utf8'))}catch(e){throw new Souci(`${relative(DEPOT,f)} : ${e.message}`)}};
export const ecris=(f,x)=>{mkdirSync(dirname(f),{recursive:true});writeFileSync(f,typeof x==='string'||x instanceof Uint8Array?x:JSON.stringify(x,null,1)+'\n');return f};
export const sha=(...x)=>{const h=createHash('sha256');for(const b of x)h.update(b);return h.digest('hex')};
export const fichiers=(d,base=d)=>readdirSync(d,{withFileTypes:true}).sort((a,b)=>a.name<b.name?-1:1).flatMap(e=>e.name.startsWith('.')?[]:e.isDirectory()?fichiers(join(d,e.name),base):[relative(base,join(d,e.name))]);
export const existe=existsSync,taille=f=>statSync(f).size;

// Un motif « link.* », « *.accueil », ou des morceaux entiers du nom (« phone », « pan.image ») ; plusieurs séparés par des virgules.
export const motif=m=>{if(!m)return()=>true;const l=m.split(',').flatMap(x=>x.endsWith('.*')?[x,x.slice(0,-2)+'$']:[x]).map(x=>x.endsWith('$')?new RegExp('^'+x.slice(0,-1).replace(/[.+?^{}()|[\]\\]/g,'\\$&').replace(/\*/g,'.*')+'$'):x.includes('*')?new RegExp('^'+x.replace(/[.+?^${}()|[\]\\]/g,'\\$&').replace(/\*/g,'.*')+'$'):x);return n=>l.some(x=>typeof x==='string'?('.'+n+'.').includes('.'+x+'.'):x.test(n))};

// Au plus n tâches à la fois ; chaque travailleur garde son outil (un navigateur) d'une tâche à l'autre.
export async function parallele(taches,n,outil,fait){let i=0;const res=new Array(taches.length);
 await Promise.all(Array.from({length:Math.min(n,taches.length)},async()=>{const o=outil?await outil.ouvre():null;try{while(i<taches.length){const k=i++;res[k]=await fait(taches[k],o,k)}}finally{if(o)await outil.ferme(o)}}));return res}
