/* Ce que les maquettes savent montrer et que le catalogue ne montre pas.
   1. Textes : chaque phrase des fichiers textes*.js doit apparaître dans au moins un relevé.
   2. Commandes : chaque bouton vu dans un relevé doit être actionné quelque part, ou être connu comme sans effet propre.
   3. Défilement : le contenu caché au-dessous d'une liste doit être montré par un autre écran.
   4. Écrans du catalogue qu'aucune app ne reproduit. */
import {existsSync,readFileSync} from 'node:fs';
import {join} from 'node:path';
import {BANC,lisJson} from './outils.mjs';
import {catalogue,orphelins,scenesOubliees} from './catalogue.mjs';
import {ouvreChrome} from './chrome.mjs';
import {copieFigee,sers} from './serveur.mjs';

const net=x=>String(x).toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g,'').replace(/[’']/g,"'").replace(/[\s\u00a0\u202f\u200b]+/g,' ').trim();
export async function textesDesMaquettes(){const c=await ouvreChrome({gpu:false}),s=await sers(copieFigee().dossier,{maquettes:true}),p=await c.page();try{await p.va(s.url+'#identite');
 return await p.js(`(()=>{const L=[],v=(o,k)=>{if(typeof o==='string')L.push([k,o]);else if(o&&typeof o==='object')for(const i in o)v(o[i],k?k+'.'+i:i)};v(window.TEXTES.fr,'');v(window.TEXTES_SESSION?.fr,'session');return L})()`)}finally{await c.ferme();await s.ferme()}}
export async function couverture(L){const vus=[],defile={},manque={textes:[],defile:[],orphelins:orphelins(),scenes:scenesOubliees()};let lus=0;
 const connus=JSON.parse(readFileSync(join(BANC,'catalogue/hors-ecran.jsonc'),'utf8').replace(/^\s*\/\/.*$/gm,'')),motifs=Object.entries(connus).map(([k,r])=>[new RegExp('^'+k.replace(/[.+?^${}()|[\]\\]/g,'\\$&').replace(/\*/g,'.*')+'$'),r]);
 for(const p of L){if(!existsSync(p.json))continue;lus++;const r=JSON.parse(readFileSync(p.json));if(p.langue==='fr')for(const e of r.elements){if(e.texte)vus.push(net(e.texte));if(e.nom)vus.push(net(e.nom))}
  // une page se parcourt une fois en entier ; ses variantes n'ont pas à le refaire
  const[sc,...q]=p.ecran.id.split('.'),fam=/^(session|computer|phoneset|settings)$/.test(sc)?`${sc}.${q[0]}`:sc;for(const d of r.defile||[]){if(/^(computer|phoneset|settings)\.(test|recherche|droit|sansdroit|mac|eteint|grenier|studio)$/.test(fam)||/\.lit$/.test(d.n)||motifs.some(([m])=>m.test('defile:'+sc)))continue;const k=fam+' '+d.n+' '+d.sens,x=defile[k]??={max:d.max,voit:d.voit,de:[],id:fam,n:d.n};x.max=Math.min(x.max,d.max);x.de.push(d.de)}}
 const tout='\n'+[...new Set(vus)].join('\n')+'\n';
 for(const[k,t]of await textesDesMaquettes()){if(motifs.some(([m])=>m.test(k)))continue;const bouts=net(t.replace(/<[^>]+>/g,'\u0001')).replace(/\*/g,'').split(/\{\w+\}|\u0001|\||;/).map(x=>x.trim()).filter(x=>x.length>1);if(bouts.length&&!bouts.every(b=>tout.includes(b)))manque.textes.push([k,t])}
 for(const d of Object.values(defile)){const a=[...new Set(d.de)].sort((x,y)=>x-y);let bas=0;for(const x of a)if(x<=bas+60)bas=Math.max(bas,x+d.voit);const tot=d.max+d.voit;if(bas<tot-60)(manque.defile.find(z=>z.id===d.id&&z.n===d.n)||(manque.defile.push({id:d.id,n:d.n,vu:Math.round(bas),total:tot}),0))}
 return{lus,manque,total:Object.keys(catalogue()).length}}
