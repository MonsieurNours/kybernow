// Rapproche les références et les captures d'une app, puis écrit le rapport.
import {Worker} from 'node:worker_threads';
import {copyFileSync,existsSync,mkdirSync,readFileSync,rmSync} from 'node:fs';
import {dirname,join} from 'node:path';
import {SORTIE,ecris,parallele} from './outils.mjs';
import {exclusions} from './catalogue.mjs';
import {TRAVAILLEURS} from './references.mjs';
import {page} from './rapport.mjs';

export const dossierApp=app=>join(SORTIE,'apps',app);
export const fichierApp=(d,p)=>join(d,`${p.ecran.id}.${p.langue}.${p.theme}.png`);
const net=x=>x.replace(/[\s\u00a0\u202f]+/g,' ').trim();
export async function verdict(app,L,{captures=dossierApp(app),sortie=join(SORTIE,'rapports',app),partiel=false,titre,dit=()=>{}}={}){rmSync(sortie,{recursive:true,force:true});mkdirSync(join(sortie,'i'),{recursive:true});
 const res=[],voulus=[];for(const p of L){const f=fichierApp(captures,p),j=f.replace(/png$/,'json'),base={cle:p.cle,id:p.ecran.id,dit:p.ecran.dit,langue:p.langue,theme:p.theme,ref:p.png,app:f};if(!existsSync(p.png)){res.push({...base,etat:'sans référence'});continue}
  if(p.ecran.comparaison==='textes'){if(!existsSync(j)){res.push({...base,etat:'à vérifier à la main',raison:'menu dessiné par le système : fournissez ses textes dans '+j.split('/').pop()});continue}
   const lis=x=>JSON.parse(readFileSync(x)).elements.filter(e=>e.texte).map(e=>net(e.texte)),a=lis(p.json),b=lis(j),E=[...a.filter(x=>!b.includes(x)).map(x=>({type:'absent',gravite:1,element:`« ${x} »`,message:'texte absent du menu',r:[0,0,0,0]})),...b.filter(x=>!a.includes(x)).map(x=>({type:'texte',gravite:1,element:`« ${x} »`,message:'texte en trop dans le menu',r:[0,0,0,0]}))];res.push({...base,etat:E.length?'écarts':'conforme',ecarts:E,mesures:{}});continue}
  if(!existsSync(f)){res.push({...base,etat:'sans capture'});continue}voulus.push({p,base,f})}
 let n=0;await parallele(voulus,TRAVAILLEURS,{async ouvre(){return new Worker(new URL('./ouvrier.mjs',import.meta.url))},ferme:w=>w.terminate()},async({p,base,f},w)=>{const rel=JSON.parse(readFileSync(p.json)),nom=`${p.ecran.id}.${p.langue}.${p.theme}`,diff=join(sortie,'i',nom+'.diff.png');
  const r=await new Promise((ok,ko)=>{const m=x=>{w.off('error',ko);ok(x)};w.once('message',m);w.once('error',ko);w.postMessage({ref:p.png,app:f,releve:p.json,diff,masques:exclusions(app,p.ecran.id,rel,p.langue)})});
  if(r.erreur)res.push({...base,etat:'capture illisible',raison:r.erreur});else res.push({...base,etat:r.ecarts.length?'écarts':'conforme',...r,diff:existsSync(diff)});dit(++n,voulus.length,base.cle)});
 const ordre={'écarts':0,'capture illisible':1,'sans référence':2,'sans capture':3,'à vérifier à la main':4,conforme:5};res.sort((a,b)=>ordre[a.etat]-ordre[b.etat]||(a.ecarts?.[0]?.gravite??9)-(b.ecarts?.[0]?.gravite??9)||(b.ecarts?.length||0)-(a.ecarts?.length||0)||(a.cle<b.cle?-1:1));
 for(const r of res){if(!['écarts','conforme'].includes(r.etat)||!existsSync(r.app))continue;const nom=`${r.id}.${r.langue}.${r.theme}`;if(r.etat==='écarts'){copyFileSync(r.ref,join(sortie,'i',nom+'.ref.png'));copyFileSync(r.app,join(sortie,'i',nom+'.app.png'))}r.nom=nom}
 const c=e=>res.filter(r=>r.etat===e).length,bilan={app,titre,le:new Date().toLocaleString('fr-FR',{dateStyle:'long',timeStyle:'short'}),ecrans:res.length,conformes:c('conforme'),avecEcarts:c('écarts'),sansCapture:c('sans capture'),illisibles:c('capture illisible')+c('sans référence'),aLaMain:c('à vérifier à la main'),ecarts:res.reduce((n,r)=>n+(r.ecarts?.length||0),0)};
 ecris(join(sortie,'resultat.json'),{bilan,ecrans:res.map(({ref,app,...r})=>r)});ecris(join(sortie,'index.html'),page(bilan,res));
 const code=bilan.illisibles||!partiel&&bilan.sansCapture?2:bilan.avecEcarts?1:0;return{bilan,res,code,page:join(sortie,'index.html')}}
export function resume({bilan:b,res,page},{lignes=6}={}){const L=[`${b.titre||b.app} : ${b.conformes} conformes, ${b.avecEcarts} avec écarts, ${b.sansCapture} sans capture${b.illisibles?`, ${b.illisibles} illisibles`:''}${b.aLaMain?`, ${b.aLaMain} à vérifier à la main`:''}`];
 for(const r of res.filter(r=>r.etat==='écarts').slice(0,lignes)){L.push(`\n✗ ${r.id} (${r.langue}, ${r.theme}) : ${r.ecarts.length} écart${r.ecarts.length>1?'s':''}`);for(const e of r.ecarts.slice(0,5))L.push(`   ${['bloquant','bloquant','majeur','mineur'][e.gravite]} · ${e.element} : ${e.message}`);if(r.ecarts.length>5)L.push(`   … et ${r.ecarts.length-5} autres`)}
 const x=res.filter(r=>r.etat==='écarts').length;if(x>lignes)L.push(`\n… et ${x-lignes} autres écrans`);L.push('\nRapport : '+page);return L.join('\n')}
