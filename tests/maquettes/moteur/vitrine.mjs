// Tire des maquettes les données d'essai communes à toutes les apps. Rien n'est recopié à la main.
import {existsSync,readFileSync} from 'node:fs';
import {join} from 'node:path';
import {BANC,SORTIE,ecris,sha} from './outils.mjs';
import {ouvreChrome} from './chrome.mjs';
import {copieFigee,sers} from './serveur.mjs';
import {HORLOGE} from './capture.mjs';

export const FICHIER=join(BANC,'vitrine/donnees.json'),IMAGES=join(SORTIE,'vitrine/images');
const TIRE=`(()=>{const ids=Object.keys(JEUX.par),T=[...new Set(Object.values(JEUX.par).flat())],lis=(k,d)=>{const v=t(k);return typeof v==='string'&&v[0]==='['?d:v},ordi=c=>({id:c.id,nom:c.name,systeme:c.os,enLigne:!c.hors,etat:t('link.home.states.'+(c.hors?'offline':'online')),affichage:c.display,teinte:c.teinte,liste:c.liste,image:PARC.image(c).replace('img/',''),titres:JEUX.par[c.id],favoris:JEUX.par[c.id].filter(k=>JEUX.favori(c.id,k)),quand:Object.fromEntries(JEUX.par[c.id].map(k=>[k,JEUX.quand(c.id,k)]))});
 return{personne:'Camille',courriel:'camille@exemple.org',listes:{maison:t('p.listes.maison'),studio:t('p.listes.studio')},ordinateurs:PARC.tous().map(ordi),console:t('tv.home.console'),pret:ordi(PARC.deSam('ami')),invite:ordi(PARC.deSam('invite')),
 titres:Object.fromEntries(T.map(k=>[k,{nom:nomT(k),origine:srcT(k),origineNom:t('ti.sources.'+srcT(k)),app:estApp(k),jaquette:'jaquette-'+k+'.png',image:'titre-'+k+'.png'}])),profils:t('link.home.profiles').slice(0,4).map(p=>({nom:p.name,texte:p.text})),appareils:t('examples.devices'),gens:t('examples.people'),equipe:t('examples.team'),relais:t('examples.relay'),codes:{appairage:t('examples.pairCode'),partage:t('examples.shareCode')},version:t('examples.version'),installee:'0.13.5'}})()`;
const SITU=['normal','invite','ami','enregistrement','faible','reprise','directe','relais','autre','absent','agrandir','ecran','suite','manette'];

export async function extrait({images=false}={}){const{empreinte,dossier}=copieFigee(),c=await ouvreChrome(),s=await sers(dossier,{maquettes:true}),p=await c.page(),R={'':'Données d’essai communes à toutes les apps, tirées des maquettes par « node banc.mjs vitrine ». Ne pas modifier à la main.',maquettes:empreinte,heure:{telephone:'18:24',bureau:'14:32',date:'2026-12-28'}};
 try{for(const langue of['fr','en']){if(p._a)await p.d('Page.removeScriptToEvaluateOnNewDocument',{identifier:p._a});p._a=(await p.d('Page.addScriptToEvaluateOnNewDocument',{source:`localStorage.clear();localStorage.setItem('kn90-langue','${langue}');localStorage.setItem('kn90-theme','dark');`+HORLOGE})).identifier;
   await p.va('about:blank');await p.va(s.url+'?v='+langue+'#link');await p.js('__banc.pret()');R[langue]=await p.js(TIRE);const S={};
   for(const e of SITU){await p.va('about:blank');await p.va(`${s.url}?appareil=bureau&usage=jeu&etat=${e}&fige&v=${langue}#session`);await p.js('__banc.pret()');await p.js('__banc.avance(200)');S[e]=await p.js(`(()=>{const o=Session.active.etat,r={};for(const k of Object.keys(o).sort()){const v=o[k];if(['string','number','boolean'].includes(typeof v)||v===null||Array.isArray(v)||v&&typeof v==='object')r[k]=v}return JSON.parse(JSON.stringify(r))})()`)}
   const b=S.normal;R[langue].session={base:b,etats:Object.fromEntries(SITU.slice(1).map(e=>[e,Object.fromEntries(Object.entries(S[e]).filter(([k,v])=>JSON.stringify(v)!==JSON.stringify(b[k])))]))}}
  if(images){await p.va('about:blank');await p.va(s.url+'?v=i#link');const L=await p.js(`(()=>{const T=[...new Set(Object.values(JEUX.par).flat())],r=[];for(const k of T){r.push(['jaquette-'+k,ART.jaquette(k),estApp(k)?720:480,720,{valrouge:.27,veilleuse:.22}[k]]);r.push(['titre-'+k,imageT(k,PARC.tous()[0]),1600,900])}return r})()`);
   for(const[n,src,w,h,ou=.5]of L){const b=await p.js(`(async()=>{const i=new Image;i.src=${JSON.stringify(src)};await i.decode();const c=document.createElement('canvas');c.width=${w};c.height=${h};const k=Math.max(${w}/i.naturalWidth,${h}/i.naturalHeight),W=i.naturalWidth*k,H=i.naturalHeight*k;c.getContext('2d').drawImage(i,(${w}-W)*${ou},(${h}-H)/2,W,H);return c.toDataURL('image/png').split(',')[1]})()`);ecris(join(IMAGES,n+'.png'),Buffer.from(b,'base64'))}}
 }finally{await c.ferme();await s.ferme()}return R}
export const texte=R=>JSON.stringify(R,null,1)+'\n';
export async function vitrine(){const R=await extrait({images:true}),neuf=texte(R),av=existsSync(FICHIER)?readFileSync(FICHIER,'utf8'):'';ecris(FICHIER,neuf);return{change:av!==neuf,empreinte:sha(neuf).slice(0,12)}}
