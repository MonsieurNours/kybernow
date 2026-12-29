// Le catalogue : ce que l'on compare, déplié à partir des fichiers catalogue/*.json et appareils.json.
import {readFileSync,readdirSync} from 'node:fs';
import {join} from 'node:path';
import {BANC,CRISTAL,Souci,lisJson,motif} from './outils.mjs';

export function catalogue(){const C={};
 for(const f of readdirSync(join(BANC,'catalogue')).filter(f=>f.endsWith('.json')).sort()){const{scene,ecrans,...commun}=lisJson(join(BANC,'catalogue',f)),nom=n=>`${scene}.${n}`;
  const deplie=(n,vus=[])=>{const e=ecrans[n];if(!e)throw new Souci(`${f} : « ${vus[0]} » part de « ${n} », qui n’existe pas`);if(vus.includes(n))throw new Souci(`${f} : « ${n} » tourne en rond`);if(!e.depuis)return e;
   const p=deplie(e.depuis,[...vus,n]),{repos,arrivee,...reste}=p;return{...reste,...e,etapes:[...(p.etapes||[]),...(repos?[`attend:${repos}`]:[]),...(e.etapes||[])],arrivee:e.arrivee??arrivee}};
  for(const n of Object.keys(ecrans)){const{depuis,...e}=deplie(n);C[nom(n)]={scene,...commun,...e,parent:ecrans[n].depuis?nom(ecrans[n].depuis):undefined,id:nom(n)}}}
 return C}
export const appareils=()=>lisJson(join(BANC,'appareils.json'));
const TAILLES=(()=>{const T={};for(const m of readFileSync(join(CRISTAL,'index.html'),'utf8').matchAll(/data-scene="(\w+)"(?: data-w="(\d+)" data-h="(\d+)")?/g))T[m[1]]=m[2]?[+m[2],+m[3]]:null;return T})();
export const scenes=()=>Object.keys(TAILLES);

/* Les prises : une par écran, langue et thème. app : nom d'une app ou d'un appareil ; sans app, tous les appareils utilisés. */
export function prises({app,ecrans,langues=['fr','en'],themes=['clair','sombre'],mouvement=false,seul=false}={}){const C=mouvement?mouvements():catalogue(),{appareils:A,apps}=appareils(),vu=new Set,L=[],filtre=seul&&ecrans?n=>ecrans.split(',').includes(n):motif(ecrans);
 const l=app?[apps[app]||(A[app]?Object.values(apps).filter(x=>x.appareil===app):null)].flat():Object.values(apps);if(!l[0])throw new Souci(`app inconnue « ${app} ». Connues : ${Object.keys(apps).join(', ')}`);
 for(const a of l){const m=motif(a.ecrans.join(','));for(const e of Object.values(C)){if(!m(e.base||e.id)||!(filtre(e.id)||e.mouvement&&filtre(e.mouvement))||e.appareils&&!e.appareils.includes(a.appareil))continue;
  for(const langue of langues)for(const theme of(e.themes||themes).filter(t=>themes.includes(t)||e.themes?.length===1)){const cle=`${a.appareil}/${e.id}.${langue}.${theme}`;if(vu.has(cle))continue;vu.add(cle);
   const base=TAILLES[e.scene]||((e.base||e.id).startsWith('session.tele')?[1920,1080]:null),d=A[a.appareil],nomA=a.appareil;L.push({cle,ecran:e,montre:e.mouvement?{id:'mouvement.'+e.mouvement,instant:e.instant}:{id:e.id,instant:null},appareil:{...d,nom:a.appareil,fenetre:e.fenetre&&nomA!=='mobile'?e.fenetre:d.fenetre||[Math.max(base?.[0]||0,1440),Math.max(base?.[1]||0,900)]},langue,theme})}}}
 return L}
// Une animation devient autant d'écrans que d'instants : « mouvement.plongee@900 ».
export const listeMouvements=()=>lisJson(join(BANC,'mouvements.json')).mouvements;
export function mouvements(){const C=catalogue(),R={};for(const[n,m]of Object.entries(listeMouvements())){const e=C[m.depuis];if(!e)throw new Souci(`mouvements.json : « ${n} » part de « ${m.depuis} », absent du catalogue`);
 for(const t of[...m.instants,m.duree]){const id=`mouvement.${n}@${t}`;R[id]={...e,id,base:m.depuis,mouvement:n,instant:t,dit:`${m.dit}, à ${t} ms`,etapes:[...(e.etapes||[]),`attend:${e.repos??900}`,m.geste],repos:t,parent:undefined}}}return R}
// Les zones exclues pour une app et un écran, dans le repère de l'écran.
export function exclusions(app,id,releve,prise={}){return lisJson(join(BANC,'exclusions.json')).exclusions.flatMap(x=>{if(!x.raison||x.raison.length<8)throw new Souci('exclusions.json : une zone exclue doit dire pourquoi (« raison »)');if(x.apps&&!x.apps.includes(app)||!motif(x.ecrans)(id)||x.langue&&prise.langue&&x.langue!==prise.langue||x.theme&&prise.theme&&x.theme!==prise.theme)return[];return x.rect?[{r:x.rect,raison:x.raison}]:(releve.zones?.[x.sel]||[]).map(r=>({r,raison:x.raison}))})}
// Un écran du catalogue que personne ne reproduit, ou l'inverse, se voit.
export const scenesOubliees=()=>{const v=new Set(Object.values(catalogue()).map(e=>e.scene));return scenes().filter(s=>!v.has(s))};
export function orphelins(){const{apps}=appareils(),m=Object.values(apps).flatMap(a=>a.ecrans).map(x=>motif(x));return Object.keys(catalogue()).filter(e=>!m.some(f=>f(e)))}
