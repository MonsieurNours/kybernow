/* iPhone, iPad, Apple TV : le simulateur, dont l'écran doit avoir la taille de la maquette.
   Le banc n'en crée jamais : s'il en manque un, il donne la commande et s'arrête. */
import {execFile} from 'node:child_process';
import {promisify} from 'node:util';
import {existsSync,mkdtempSync,readFileSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {BANC,Souci,ecris} from '../moteur/outils.mjs';
import {IMAGES} from '../moteur/vitrine.mjs';
import {coupe,ecrisPng,lisPng,redresse,reduit} from '../moteur/png.mjs';
const lance=promisify(execFile),simctl=(...a)=>lance('xcrun',['simctl',...a],{maxBuffer:1<<26});
// tailles d'écran, en points logiques (portrait), des simulateurs utiles
const POINTS={'iPhone-14':[390,844],'iPhone-15':[393,852],'iPhone-16':[393,852],'iPhone-16e':[390,844],'iPhone-17e':[390,844],'iPhone-16-Pro':[402,874],'iPhone-17':[402,874],'iPhone-17-Pro':[402,874],'iPhone-18-Pro':[402,874],'iPhone-18-Pro-Max':[440,956],'iPad-10th-generation':[820,1180],'iPad-A16':[820,1180],'iPad-Air-11-inch-M2':[820,1180],'iPad-Air-11-inch-M3':[820,1180],'iPad-Air-11-inch-M4':[820,1180],'Apple-TV-1080p':[1920,1080],'Apple-TV-4K-3rd-generation-1080p':[1920,1080]};
export async function simulateurs(os){const{stdout}=await simctl('list','devices','available','-j');return Object.entries(JSON.parse(stdout).devices).filter(([k])=>k.includes('.'+os+'-')).flatMap(([k,l])=>l.map(d=>({...d,type:d.deviceTypeIdentifier.split('.').pop(),runtime:k.split('.').pop()})))}
export const simulateur=({os,points,conseil,app})=>async(L,o)=>{const l=await simulateurs(os),bon=d=>{const p=POINTS[d.type];return p&&(p[0]===points[0]&&p[1]===points[1]||p[0]===points[1]&&p[1]===points[0])},d=process.env.BANC_SIMULATEUR?l.find(x=>x.udid===process.env.BANC_SIMULATEUR||x.name===process.env.BANC_SIMULATEUR):l.filter(bon).sort((a,b)=>(b.state==='Booted')-(a.state==='Booted'))[0];
 if(!d)throw new Souci(`aucun simulateur ${os} de ${points.join(' × ')} points. Présents : ${l.map(x=>x.name).join(', ')||'aucun'}.\nPour en ajouter un : xcrun simctl create "Vitrine ${points.join('x')}" ${conseil}`);
 const eteint=d.state!=='Booted',soucis=[];if(eteint)await simctl('boot',d.udid);await simctl('bootstatus',d.udid);const t=mkdtempSync(join(tmpdir(),'vitrine-'));let n=0;
 try{if(o.app)await simctl('install',d.udid,o.app);try{await simctl('get_app_container',d.udid,app)}catch{throw new Souci(`l’app n’est pas installée sur « ${d.name} » : ajoutez --app=<chemin du .app compilé en Debug pour le simulateur>`)}
  if(os==='iOS')await simctl('status_bar',d.udid,'override','--time','18:24','--batteryState','discharging','--batteryLevel','70','--cellularBars','4','--wifiBars','3');
  // Une app qui sait enchaîner (KYBERNOW_VITRINE_SUITE) ne se relance qu'à chaque langue ; sinon, un lancement par écran.
  const suite=join(t,'suite.json');let enchaine=os==='iOS'||os==='tvOS',lance1='';
  for(const q of L){const pret=join(t,'pret-'+n),f=join(o.sortie,`${q.ecran.id}.${q.langue}.${q.theme}.png`),taille=JSON.parse(readFileSync(q.json)).taille.join('x');
   const env=seul=>{const e={...process.env};for(const[k,v]of Object.entries({...(seul?{KYBERNOW_VITRINE:q.montre.id,KYBERNOW_VITRINE_INSTANT:q.montre.instant??'',KYBERNOW_VITRINE_PRET:pret}:{KYBERNOW_VITRINE_SUITE:suite}),KYBERNOW_VITRINE_LANGUE:q.langue,KYBERNOW_VITRINE_THEME:q.theme,KYBERNOW_VITRINE_DONNEES:join(BANC,'vitrine/donnees.json'),KYBERNOW_VITRINE_IMAGES:IMAGES,KYBERNOW_VITRINE_TAILLE:taille}))e['SIMCTL_CHILD_'+k]=String(v);return e};
   const ouvre=seul=>lance('xcrun',['simctl','launch','--terminate-running-process',d.udid,app,'-AppleLanguages',`(${q.langue})`],{env:env(seul)});
   const attend=async(ms)=>{for(const fin=Date.now()+ms;Date.now()<fin;await new Promise(r=>setTimeout(r,30))){if(existsSync(pret))return'pret';if(existsSync(pret+'.inconnu'))return'inconnu'}return''};
   await simctl('ui',d.udid,'appearance',q.theme==='sombre'?'dark':'light').catch(()=>{});
   let etat='';if(enchaine){ecris(suite,JSON.stringify({ecran:q.montre.id,theme:q.theme,instant:q.montre.instant??undefined,pret}));if(lance1!==q.langue){await ouvre(false);lance1=q.langue;etat=await attend(20000);if(!etat)enchaine=false}else etat=await attend(8000)}
   if(!enchaine){await ouvre(true);etat=await attend(8000)}
   if(etat!=='pret'){soucis.push({cle:q.cle,erreur:'pas encore dans la vitrine'});o.dit(++n,L.length,q.cle);if(n===1&&!etat){soucis.push({cle:'arrêt',erreur:'l’app ne connaît pas la vitrine : les autres écrans ne sont pas essayés'});break}continue}
   const x=join(t,'e.png'),rel=JSON.parse(readFileSync(q.json)),l2=Math.round(rel.taille[0]*rel.densite),h2=Math.round(rel.taille[1]*rel.densite);let im;
   // L'écran peut finir de tourner après la page : on le reprend, puis on refuse une image dans le mauvais sens.
   for(let k=0;k<6;k++){await simctl('io',d.udid,'screenshot','--type=png',x);im=lisPng(x);if(readFileSync(pret,'utf8').startsWith('tournee'))im=redresse(im);if((im.l>im.h)===(l2>h2))break;await new Promise(r=>setTimeout(r,500))}
   if((im.l>im.h)!==(l2>h2)){rmSync(f,{force:true});soucis.push({cle:q.cle,erreur:`écran dans le mauvais sens : ${im.l} × ${im.h} au lieu de ${l2} × ${h2}`});o.dit(++n,L.length,q.cle);continue}
   // Une maquette de télé dessinée en 1280 × 720 : l'écran entier, réduit d'autant.
   ecris(f,ecrisPng(im.l===l2&&im.h===h2?im:os==='tvOS'&&im.l*h2===im.h*l2?reduit(im,l2,h2):coupe(im,0,0,l2,h2)));o.dit(++n,L.length,q.cle)}
 }finally{if(os==='iOS')await simctl('status_bar',d.udid,'clear').catch(()=>{});await simctl('terminate',d.udid,app).catch(()=>{});if(eteint)await simctl('shutdown',d.udid).catch(()=>{});rmSync(t,{recursive:true,force:true})}return soucis};
