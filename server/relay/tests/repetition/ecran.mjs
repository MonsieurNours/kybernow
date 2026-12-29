// « Ouvrir dans le navigateur » en entier, dans un vrai Chrome : se connecter au relais, rattacher la Station
// d'essai (server/admin/src/station_essai.rs), ajouter la clé, ouvrir l'ordinateur avec elle.
//   node ecran.mjs <dossier de la Station> <domaine> <port du relais> <adresse> <mot de passe> [dossier des images]
// Le port 443 des adresses mène au port du relais, ici même. Avec un vrai Kyber derrière la Station
// (KYBERNOW_KYBER_ADDR), l'image doit arriver ; sans lui, la page de l'ordinateur suffit.
import {existsSync,mkdirSync,readFileSync,writeFileSync} from 'node:fs';
import {dirname,join} from 'node:path';
import {fileURLToPath,pathToFileURL} from 'node:url';

const {ouvreChrome}=await import(join(dirname(fileURLToPath(import.meta.url)),'../../../../tests/maquettes/moteur/chrome.mjs'));
export const dodo=ms=>new Promise(r=>setTimeout(r,ms));
export async function attends(f,quoi,ms=20000){const t=Date.now();for(;;){try{const v=await f();if(v)return v}catch{}if(Date.now()-t>ms)throw Error('jamais vu : '+quoi);await dodo(150)}}
export const etat=dossier=>existsSync(join(dossier,'etat.json'))?JSON.parse(readFileSync(join(dossier,'etat.json'),'utf8')):{};

export async function parcours({dossier,domaine,port,adresse,mdp,images,kyber,pendant}){
 if(images)mkdirSync(images,{recursive:true});
 const dit=t=>console.log('✓ '+t);
 const c=await ouvreChrome({gpu:!!kyber,args:['--ignore-certificate-errors',`--host-resolver-rules=MAP *.${domaine} 127.0.0.1:${port},MAP ${domaine} 127.0.0.1:${port}`,'--window-size=1280,800']});
 const p=await c.page(),{d,js}=p,console_=[];
 try{
  await d('WebAuthn.enable');await d('Log.enable');
  await d('WebAuthn.addVirtualAuthenticator',{options:{protocol:'ctap2',transport:'internal',hasResidentKey:true,hasUserVerification:true,isUserVerified:true,automaticPresenceSimulation:true}});
  await d('Emulation.setDeviceMetricsOverride',{width:1280,height:800,deviceScaleFactor:1,mobile:false});
  await d('Emulation.setLocaleOverride',{locale:'fr'});await d('Network.enable');await d('Network.setExtraHTTPHeaders',{headers:{'accept-language':'fr'}});
  // « Quitter la page ? », pendant une session : oui
  p.sur('Page.javascriptDialogOpening',()=>{d('Page.handleJavaScriptDialog',{accept:true}).catch(()=>{})});
  p.sur('Log.entryAdded',e=>console_.push(e.entry.level+' '+e.entry.text+' '+(e.entry.url||'')));p.sur('Runtime.exceptionThrown',e=>console_.push('exception '+(e.exceptionDetails.exception?.description||e.exceptionDetails.text)));p.sur('Runtime.consoleAPICalled',e=>console_.push(e.type+' '+e.args.map(a=>a.value??a.description??'').join(' ')));
  const lieu=()=>js(`document.readyState==='complete'?location.host+location.pathname+location.search:''`),texte=()=>js('document.body.innerText');
  const photo=async nom=>{if(!images)return;const s=await d('Page.captureScreenshot',{format:'png'});writeFileSync(join(images,nom+'.png'),Buffer.from(s.data,'base64'))};
  // un vrai clic : il compte comme un geste de la personne
  const clique=async(sel,t='')=>{const r=await attends(()=>js(`(()=>{const e=[...document.querySelectorAll(${JSON.stringify(sel)})].find(e=>e.offsetParent&&!e.disabled&&e.textContent.includes(${JSON.stringify(t)}));if(!e)return 0;e.scrollIntoView({block:'center'});const r=e.getBoundingClientRect();return[r.x+r.width/2,r.y+r.height/2]})()`),`« ${t||sel} »`);await dodo(150);for(const type of ['mousePressed','mouseReleased'])await d('Input.dispatchMouseEvent',{type,x:r[0],y:r[1],button:'left',clickCount:1})};
  const va=u=>p.va(u.startsWith('https')?u:`https://${domaine}${u}`);
  await va('/compte/connexion');await js(`document.querySelector('#email').value=${JSON.stringify(adresse)};document.querySelector('#password').value=${JSON.stringify(mdp)}`);
  await clique('button','Se connecter');await attends(async()=>{const l=await lieu();return l&&!l.includes('/connexion')},'connecté');dit('connecté au relais');
  if(!etat(dossier).rattachee){
   const url=await attends(()=>etat(dossier).rattacher,'le lien pour rattacher',30000);await va(url);
   await clique('button','Rattacher');await attends(()=>etat(dossier).rattachee,'rattachée');dit('ordinateur rattaché')}
  const cert=await attends(()=>etat(dossier).certificat?.state==='ready'&&etat(dossier).certificat,'le certificat de la Station',90000);dit('certificat de la Station prêt : '+cert.name);
  if(!etat(dossier).cles.some(k=>k.confirmed)){
   await va(await attends(()=>etat(dossier).cle,'le lien pour ajouter une clé'));await clique('button');
   await attends(()=>etat(dossier).cles.some(k=>k.confirmed),'la clé confirmée');dit('clé ajoutée, puis confirmée sur place')}
  // le relais l'apprend : le bouton paraît sur la page de l'ordinateur
  await attends(async()=>{await va('/compte/ordinateur?id='+etat(dossier).id);return js(`!!document.querySelector('form[action^="/compte/ecran"]')`)},'« Ouvrir dans le navigateur »',30000);await photo('1-relais');
  await js(`document.querySelector('form[action^="/compte/ecran"]').target=''`);await clique('form[action^="/compte/ecran"] button');
  await attends(async()=>(await lieu()).startsWith(cert.name+'/api/login/ecran'),'la page de la Station');await clique('#go');dit('la Station demande la clé');
  await attends(async()=>(await lieu())===cert.name+'/link/?ecran','l’écran');await dodo(kyber?0:2500);await photo('2-ouvert');dit('la clé ouvre la page de l’ordinateur');
  if(kyber)await pendant?.({d,js,photo,texte,clique,dit,dodo,attends});
  return {console:console_};
 }catch(e){console.error('page : '+await js(`location.href+'\\n'+document.body.innerText.slice(0,600)`).catch(()=>'?'));console.error(console_.slice(-15).join('\n'));if(images){const s=await d('Page.captureScreenshot',{format:'png'}).catch(()=>null);if(s)writeFileSync(join(images,'echec.png'),Buffer.from(s.data,'base64'))}throw e}
 finally{await c.ferme()}
}

if(import.meta.url===pathToFileURL(process.argv[1]||'').href){
 const [dossier,domaine,port,adresse,mdp,images]=process.argv.slice(2);
 try{await parcours({dossier,domaine,port,adresse,mdp,images})}catch(e){console.error('✗ '+e.message);process.exit(1)}
}
