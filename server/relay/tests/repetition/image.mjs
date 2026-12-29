// Une vraie image dans le navigateur, ouverte depuis un relais local : le relais, la Station d'essai et Chrome sur
// cette machine, face à un vrai Kyber ailleurs. Rien n'est annoncé, rien ne sort du réseau local.
//   KYBERNOW_KYBER_ADDR=… KYBERNOW_KYBER_FINGERPRINT=… KYBERNOW_KYBER_KEY=… \
//     node image.mjs <programme du relais> <programme des essais d'Admin> <dossier des images>
// Sans KYBERNOW_KYBER_ADDR, le même parcours, sans image.
import {execFileSync,spawn} from 'node:child_process';
import {closeSync,mkdirSync,mkdtempSync,openSync,readFileSync,rmSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {attends,etat,parcours} from './ecran.mjs';

const [relais,admin,images]=process.argv.slice(2),DOMAINE='relais.test',PORT=18443,MDP='cheval agrafe pile';
const dir=mkdtempSync(join(tmpdir(),'kn-image-')),f=n=>join(dir,n);mkdirSync(images,{recursive:true});
const ssl=(...a)=>execFileSync('openssl',a,{cwd:dir,stdio:'ignore'});
const enfants=[];const lance=(nom,prog,args,env)=>{const j=openSync(join(images,nom+'.log'),'w'),e=spawn(prog,args,{cwd:dir,env:{...process.env,...env},stdio:['ignore',j,j]});closeSync(j);enfants.push(e);return e};
let code=0;
try{
 // une autorité d'essai, et le certificat du relais
 writeFileSync(f('ca.cnf'),'[req]\ndistinguished_name=n\nx509_extensions=v\nprompt=no\n[n]\nCN=Autorite d essai\n[v]\nbasicConstraints=critical,CA:TRUE\nkeyUsage=keyCertSign\nsubjectKeyIdentifier=hash\n');
 writeFileSync(f('leaf.cnf'),`basicConstraints=CA:FALSE\nauthorityKeyIdentifier=keyid\nsubjectAltName=DNS:${DOMAINE},DNS:*.${DOMAINE},DNS:localhost\n`);
 for(const n of ['ca','relais'])ssl('genpkey','-algorithm','EC','-pkeyopt','ec_paramgen_curve:P-256','-out',n+'.key');
 ssl('req','-x509','-new','-key','ca.key','-days','2','-config','ca.cnf','-out','ca.pem');
 ssl('req','-new','-key','relais.key','-subj','/CN='+DOMAINE,'-out','relais.csr');
 ssl('x509','-req','-in','relais.csr','-CA','ca.pem','-CAkey','ca.key','-CAcreateserial','-days','2','-extfile','leaf.cnf','-out','relais.pem');
 writeFileSync(f('mdp'),MDP);
 const env={KN_RELAY_DOMAIN:DOMAINE,KN_RELAY_LISTEN:'127.0.0.1:'+PORT,KN_RELAY_PUBLIC_PORT:'443',KN_RELAY_CERT:f('relais.pem'),KN_RELAY_KEY:f('relais.key'),KN_RELAY_METRICS:'127.0.0.1:19464',KN_RELAY_ACCOUNTS:'on',KN_RELAY_ACCOUNTS_DATABASE:f('accounts.db'),KN_RELAY_ACCOUNTS_SECRET_KEY:f('secret.key'),KN_RELAY_CONFIG:f('aucun.toml'),KN_RELAY_BANLIST:f('aucune.txt')};
 execFileSync(relais,['accounts','add','camille@exemple.org','--name','Camille','--password-file',f('mdp')],{cwd:dir,env:{...process.env,...env},stdio:'inherit'});
 lance('relais',relais,[],env);
 mkdirSync(f('station'));
 lance('station',admin,['station_d_essai','--ignored','--nocapture'],{KN_ESSAI_DOSSIER:f('station'),KN_ESSAI_RELAIS:DOMAINE,KN_ESSAI_JOINDRE:'localhost:'+PORT,KN_ESSAI_AUTORITE:f('ca.pem'),KYBERNOW_KYBER_PLIST:'/dev/null',KYBERNOW_NO_ANNOUNCE:'1',KYBERNOW_NO_DISCOVERY:'1'});
 await attends(()=>etat(f('station')).joint,'la Station chez le relais',30000);console.log('✓ relais et Station lancés');
 const r=await parcours({dossier:f('station'),domaine:DOMAINE,port:PORT,adresse:'camille@exemple.org',mdp:MDP,images,kyber:!!process.env.KYBERNOW_KYBER_ADDR,async pendant({d,js,photo,texte,dit,dodo}){
  // l'image : le canevas n'est plus vide, et il change
  const lit=()=>js(`(()=>{const l=[...document.querySelectorAll('canvas,video')].map(e=>e.tagName+' '+(e.width||e.videoWidth)+'×'+(e.height||e.videoHeight)+' '+Math.round(e.getBoundingClientRect().width));return l.join(', ')||0})()`);
  for(const s of [2,5,10]){await dodo(s===2?2000:s===5?3000:5000);console.log(s+' s :',await lit(),'|',(await texte()).replace(/\s+/g,' ').slice(0,160),'| en cours :',etat(f('station')).en_cours);await photo('3-image-'+s+'s')}
  // La souris et le clavier, à juger sur les images. Les fenêtres de la machine changent d'une fois à l'autre :
  // KN_ESSAI_CLICS=531,589;674,531 dit où cliquer dans la page.
  for(const [i,xy] of (process.env.KN_ESSAI_CLICS||'').split(';').filter(Boolean).entries()){const [x,y]=xy.split(',').map(Number);
   await d('Input.dispatchMouseEvent',{type:'mouseMoved',x:x-40,y:y-30});await dodo(100);await d('Input.dispatchMouseEvent',{type:'mouseMoved',x,y});await dodo(200);
   for(const type of ['mousePressed','mouseReleased']){await d('Input.dispatchMouseEvent',{type,x,y,button:'left',clickCount:1});await dodo(80)}
   await dodo(1800);await photo('4-clic-'+(i+1))}
  for(const type of ['keyDown','keyUp'])await d('Input.dispatchKeyEvent',{type,key:'Escape',code:'Escape',windowsVirtualKeyCode:27});await dodo(1000);await photo('5-echap');
  // recharger : la session reprend sans redemander la clé
  await d('Page.reload');await dodo(8000);console.log('rechargée :',await lit(),'|',(await texte()).replace(/\s+/g,' ').slice(0,300));await photo('6-rechargee');
 }});
 writeFileSync(join(images,'console.txt'),r.console.join('\n'));
}catch(e){console.error('✗ '+e.message);code=1}
finally{writeFileSync(f('station/fin'),'');await Promise.race([Promise.all(enfants.slice(1).map(e=>new Promise(r=>e.exitCode!==null?r():e.on('exit',r)))),new Promise(r=>setTimeout(r,8000))]);for(const e of enfants)e.kill();rmSync(dir,{recursive:true,force:true})}
process.exit(code);
