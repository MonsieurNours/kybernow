/* Capture une app web dans Chrome, à la taille et à la densité de la référence, avec la même horloge simulée que les maquettes.
   L'app affiche un écran par son adresse : ?vitrine=<id>&langue=fr&theme=sombre (vitrine/CONTRAT.md). */
import {spawn} from 'node:child_process';
import {createServer} from 'node:net';
import {existsSync,readFileSync} from 'node:fs';
import {join} from 'node:path';
import {BANC,DEPOT,Souci,ecris,parallele} from '../moteur/outils.mjs';
import {ouvreChrome} from '../moteur/chrome.mjs';
import {FENETRE,HORLOGE,RELEVE,photo} from '../moteur/capture.mjs';
import {GPU,TRAVAILLEURS} from '../moteur/references.mjs';
import {IMAGES} from '../moteur/vitrine.mjs';

const portLibre=()=>new Promise(r=>{const s=createServer();s.listen(0,'127.0.0.1',()=>{const p=s.address().port;s.close(()=>r(p))})});
// Vite sur un port libre ; le serveur des autres sessions n'est jamais touché
export async function vite(dossier){const d=join(DEPOT,dossier);if(!existsSync(join(d,'node_modules')))throw new Souci(`dépendances absentes : npm ci --prefix ${dossier}`);const port=await portLibre();
 const p=spawn('npm',['run','dev','--','--port',String(port),'--strictPort','--host','127.0.0.1'],{cwd:d,stdio:['ignore','pipe','pipe'],detached:true});let dit='';p.stdout.on('data',b=>dit+=b);p.stderr.on('data',b=>dit+=b);
 for(let i=0;i<200;i++){if(p.exitCode!==null)throw new Souci('Vite n’a pas démarré :\n'+dit.slice(-600));try{if((await fetch(`http://127.0.0.1:${port}/`)).ok)break}catch{}await new Promise(r=>setTimeout(r,100))}
 return{url:`http://127.0.0.1:${port}/`,async ferme(){try{process.kill(-p.pid,'SIGTERM')}catch{}}}}
const base64=f=>readFileSync(f).toString('base64');
export async function captureWeb(L,{serveur,adresse,cadre='html',prepare='',signal=true,repos=1200,sortie,dit=()=>{},pleine=false,apres,style=''}){const s=await serveur(),soucis=[];let n=0;const donnees=join(BANC,'vitrine/donnees.json');
 try{await parallele(L,Math.min(TRAVAILLEURS,6),{async ouvre(){const c=await ouvreChrome({gpu:GPU});return{c,p:await c.page()}},ferme:o=>o.c.ferme()},async(q,{p})=>{const{d}=p,rel=JSON.parse(readFileSync(q.json)),[w,h]=rel.taille,den=rel.densite,entiere=pleine&&q.ecran.cadre!=='fenetre';
  try{await d('Emulation.setDeviceMetricsOverride',{width:Math.round(w),height:entiere?q.appareil.fenetre[1]:Math.round(h),deviceScaleFactor:den,mobile:false});await d('Emulation.setEmulatedMedia',{features:[{name:'prefers-color-scheme',value:q.theme==='sombre'?'dark':'light'},{name:'prefers-reduced-motion',value:'no-preference'}]});
   if(!p._int){p._int=true;await d('Animation.enable');await d('Animation.setPlaybackRate',{playbackRate:0});await d('Fetch.enable',{patterns:[{urlPattern:'*/_vitrine/*'}]});p.sur('Fetch.requestPaused',async e=>{const u=new URL(e.request.url).pathname,f=u.endsWith('donnees.json')?donnees:join(IMAGES,u.split('/').pop());existsSync(f)?await d('Fetch.fulfillRequest',{requestId:e.requestId,responseCode:200,responseHeaders:[{name:'content-type',value:f.endsWith('json')?'application/json':'image/png'}],body:base64(f)}):await d('Fetch.failRequest',{requestId:e.requestId,errorReason:'Failed'})})}
   if(p._a)await d('Page.removeScriptToEvaluateOnNewDocument',{identifier:p._a});p._a=(await d('Page.addScriptToEvaluateOnNewDocument',{source:(typeof prepare==='function'?prepare(q):prepare)+'\n'+HORLOGE})).identifier;
   const u=adresse(q);if(!u){soucis.push({cle:q.cle,erreur:'pas encore dans la vitrine'});return}const va=async()=>{await p.va('about:blank');await p.va(new URL(u,s.url).href)};await va();
   // Restée muette : une seconde fois. Au premier démarrage, Vite compile encore la page quand l'attente finit.
   if(signal){let e='';for(let fois=0;fois<2&&!e;fois++){if(fois)await va();const max=150+Math.ceil(((q.ecran.repos||0)+(q.ecran.etapes||[]).reduce((t,x)=>t+(x.startsWith('attend:')?+x.slice(7):500),0))/17);for(let i=0;i<max;i++){await p.js('__banc.avance(17)');e=await p.js('document.documentElement.dataset.vitrine||""');if(e)break;await new Promise(r=>setTimeout(r,20))}}if(e!=='prete'){soucis.push({cle:q.cle,erreur:e==='inconnue'?'pas encore dans la vitrine':'la vitrine ne s’est jamais annoncée prête'});return}}
   await p.js(RELEVE);await p.js(`__banc.avance(${q.montre.instant??repos})`);await p.js(`(()=>{const s=document.createElement('style');s.textContent=${JSON.stringify('*{caret-color:transparent!important}::-webkit-scrollbar{display:none}'+style)};document.head.append(s)})()`);const geste=apres?.(q);if(geste){await p.js(`void(()=>{${geste}})()`);await p.js('__banc.avance(900)')}
   await p.js('__banc.fige()');
   const r=await p.js(`(()=>{const e=document.querySelector(${JSON.stringify(cadre)});${FENETRE}if(${q.ecran.cadre==='fenetre'})enFenetre(e);return{rel:__releve(e),h:Math.round(e.getBoundingClientRect().height)}})()`),H=entiere&&Math.abs(r.h-h)>1?r.h:Math.round(h);
   const b=await photo(p,{clip:{x:0,y:entiere?0:await p.js('scrollY'),width:Math.round(w),height:H,scale:1},captureBeyondViewport:entiere});
   const f=join(sortie,`${q.ecran.id}.${q.langue}.${q.theme}`);ecris(f+'.png',b);ecris(f+'.json',JSON.stringify({...r.rel,densite:den}))}catch(e){soucis.push({cle:q.cle,erreur:e.message})}
  dit(++n,L.length,q.cle)})}finally{await s.ferme()}return soucis}
