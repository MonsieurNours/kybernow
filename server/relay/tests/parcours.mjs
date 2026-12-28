// Les parcours du relais, joués dans un vrai Chrome sur un relais local et des données fabriquées
// (tests/atelier.rs) : rien ne part, rien ne sort de la machine.
//   node tests/parcours.mjs [dossier des images]
// Chaque page visitée est aussi vérifiée : pas d'erreur dans la console, rien qui déborde de 320 à
// 1440 points, un seul titre, chaque champ nommé, aucun identifiant en double.
import {spawn,execFileSync} from 'node:child_process';
import {createHmac} from 'node:crypto';
import {existsSync,mkdirSync,mkdtempSync,readdirSync,readFileSync,rmSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';

const ICI=dirname(fileURLToPath(import.meta.url)),RELAIS=join(ICI,'..'),IMAGES=process.argv[2];
const {ouvreChrome}=await import(join(RELAIS,'../../tests/maquettes/moteur/chrome.mjs'));
if(IMAGES)mkdirSync(IMAGES,{recursive:true});
const dossier=mkdtempSync(join(tmpdir(),'kn-atelier-')),dodo=ms=>new Promise(r=>setTimeout(r,ms));
execFileSync('cargo',['test','-q','--features','vitrine','--test','atelier','--no-run'],{cwd:RELAIS,stdio:['ignore','ignore','inherit']});
const serveur=spawn('cargo',['test','-q','--features','vitrine','--test','atelier','--','--ignored'],{cwd:RELAIS,env:{...process.env,KN_ATELIER:dossier},stdio:['ignore','ignore','inherit']});
let ko=0,n=0,visites=new Set;
const dit=(ok,texte,detail='')=>{n++;if(!ok)ko++;console.log(`${ok?'✓':'✗'} ${texte}${ok||!detail?'':' : '+detail}`)};
try{
 for(let i=0;i<300&&!existsSync(join(dossier,'etat.json'));i++)await dodo(100);
 const etat=JSON.parse(readFileSync(join(dossier,'etat.json'))),base=`https://${etat.domaine}:${etat.port}`;
 const c=await ouvreChrome({args:['--ignore-certificate-errors',`--host-resolver-rules=MAP *.${etat.domaine} 127.0.0.1,MAP ${etat.domaine} 127.0.0.1`]});
 const attends=async(f,quoi,ms=8000)=>{const t=Date.now();for(;;){try{const v=await f();if(v)return v}catch{}if(Date.now()-t>ms)throw Error('jamais vu : '+quoi);await dodo(40)}};
 async function navigateur({script=true,langue='fr'}={}){const {browserContextId}=await c.envoie('Target.createBrowserContext'),{targetId}=await c.envoie('Target.createTarget',{url:'about:blank',browserContextId}),{sessionId}=await c.envoie('Target.attachToTarget',{targetId,flatten:true});
  const d=(q,x)=>c.envoie(q,x,sessionId);for(const q of ['Page.enable','Runtime.enable','Log.enable','Network.enable','WebAuthn.enable'])await d(q);
  await d('Emulation.setFocusEmulationEnabled',{enabled:true});await d('Emulation.setLocaleOverride',{locale:langue});await d('Network.setExtraHTTPHeaders',{headers:{'accept-language':langue}});await d('Emulation.setDeviceMetricsOverride',{width:1280,height:800,deviceScaleFactor:1,mobile:false});
  await d('WebAuthn.addVirtualAuthenticator',{options:{protocol:'ctap2',transport:'internal',hasResidentKey:true,hasUserVerification:true,isUserVerified:true,automaticPresenceSimulation:true}});
  if(!script)await d('Emulation.setScriptExecutionDisabled',{value:true});
  const js=async code=>{const r=await d('Runtime.evaluate',{expression:code,awaitPromise:true,returnByValue:true,userGesture:true});if(r.exceptionDetails)throw Error(r.exceptionDetails.exception?.description||r.exceptionDetails.text);return r.result.value};
  const titre=()=>js(`document.readyState==='complete'?(document.querySelector('h1')?.textContent||'')+'|'+location.pathname:''`);
  const N={d,js,titre,
   async va(u){await d('Page.navigate',{url:u.startsWith('http')||u.startsWith('kybernow')?u:base+u});await attends(titre,u);await N.verifie()},
   // attend une page dont le titre contient ce texte
   async voit(t,quoi=t){try{await attends(async()=>(await titre()).includes(t),t);dit(true,quoi);await N.verifie()}catch{dit(false,quoi,await titre()+' '+(await js('document.body.innerText.slice(0,300)')))}},
   async texte(t,quoi=t){dit(await js(`document.body.innerText.replace(/[\\u202f\\u00a0]/g,' ').includes(${JSON.stringify(t)})`),quoi,await js('document.body.innerText.slice(0,400)'))},
   ecris:(sel,v)=>js(`{const e=document.querySelector(${JSON.stringify(sel)});e.value=${JSON.stringify(v)};e.dispatchEvent(new Event('input',{bubbles:true}))}`),
   async clique(t,sel='button,a,summary,label'){const avant=await js('performance.timeOrigin');const p=await attends(()=>js(`(()=>{const l=[...document.querySelectorAll(${JSON.stringify(sel)})].filter(e=>e.offsetParent!==null||getComputedStyle(e).position==='fixed');const e=l.find(e=>e.textContent.trim()===${JSON.stringify(t)})||l.find(e=>e.textContent.includes(${JSON.stringify(t)}));if(!e)return 0;e.scrollIntoView({block:'center'});const r=e.getBoundingClientRect(),h=e.getAttribute('href');return [r.x+r.width/2,r.y+r.height/2,e.type==='submit'||!!h&&!h.startsWith('#')]})()`),'« '+t+' »');
    for(const type of ['mousePressed','mouseReleased'])await d('Input.dispatchMouseEvent',{type,x:p[0],y:p[1],button:'left',clickCount:1});
    // un lien ou un envoi : la page suivante, chargée ; une page qui ne part pas (erreur sur place) rend la main vite
    if(p[2])try{await attends(async()=>await js('performance.timeOrigin')!==avant&&await titre(),'',1500)}catch{}else await dodo(120)},
   async verifie(){if(!script)return;const u=await js('location.pathname');const cle=u.replace(/kla_\w+/,'…')+await js(`document.querySelector('h1')?.textContent||''`);if(visites.has(cle))return;visites.add(cle);
    const r=await js(`(()=>{const p=[];if(document.querySelectorAll('h1').length!==1)p.push('titres : '+document.querySelectorAll('h1').length);const ids=[...document.querySelectorAll('[id]')].map(e=>e.id),d=ids.filter((x,i)=>ids.indexOf(x)!==i);if(d.length)p.push('identifiants en double : '+d);
     for(const e of document.querySelectorAll('input:not([type=hidden]),select'))if(!e.labels?.length&&!e.getAttribute('aria-label'))p.push('champ sans nom : '+e.name);for(const e of document.querySelectorAll('a,button'))if(!e.textContent.trim()&&!e.getAttribute('aria-label')&&!e.querySelector('[aria-label]'))p.push('commande sans nom');if(document.querySelector('[style]:not(html):not(body)')&&document.documentElement.outerHTML.includes('style='))p.push('style en ligne');return p})()`);
    const deborde=[];for(const w of [320,390,640,768,1024,1440]){await d('Emulation.setDeviceMetricsOverride',{width:w,height:800,deviceScaleFactor:1,mobile:false});await dodo(30);const x=await js(`(()=>{const l=document.documentElement;if(l.scrollWidth<=innerWidth)return '';const e=[...document.querySelectorAll('body *')].filter(e=>e.getBoundingClientRect().right>innerWidth+1);return l.scrollWidth+' '+(e.at(-1)?.className||e.at(-1)?.tagName)})()`);if(x)deborde.push(w+' → '+x);if(IMAGES&&(w===320||w===768)){const s=await d('Page.captureScreenshot',{format:'png'});writeFileSync(join(IMAGES,`${String(visites.size).padStart(2,'0')}${u.replaceAll('/','-')}-${w}.png`),Buffer.from(s.data,'base64'))}}
    await d('Emulation.setDeviceMetricsOverride',{width:1280,height:800,deviceScaleFactor:1,mobile:false});
    if(IMAGES){const s=await d('Page.captureScreenshot',{format:'png'});writeFileSync(join(IMAGES,`${String(visites.size).padStart(2,'0')}${u.replaceAll('/','-')}-1280.png`),Buffer.from(s.data,'base64'))}
    if(r.length||deborde.length)dit(false,'page '+cle,[...r,...deborde].join(' ; '))}};
  const suit=(m,f)=>c.sur?.(sessionId,m,f);suit('Log.entryAdded',e=>{if(e.entry.level==='error'&&!/status of 4\d\d|kybernow:/.test(e.entry.text))dit(false,'console',e.entry.text+' '+(e.entry.url||''))});suit('Runtime.exceptionThrown',e=>dit(false,'script',e.exceptionDetails.exception?.description||e.exceptionDetails.text));
  N.suit=suit;
  // à ces largeurs, ce qui dépasse
  N.largeurs=async l=>{const p=[];for(const w of l){await d('Emulation.setDeviceMetricsOverride',{width:w,height:800,deviceScaleFactor:1,mobile:false});await dodo(40);const x=await js('document.documentElement.scrollWidth');if(x>w)p.push(w+' → '+x)}await d('Emulation.setDeviceMetricsOverride',{width:1280,height:800,deviceScaleFactor:1,mobile:false});return p.join(', ')};
  N.touche=async(key,shift)=>{for(const type of ['keyDown','keyUp'])await d('Input.dispatchKeyEvent',{type,key,code:key,windowsVirtualKeyCode:{Tab:9,Escape:27,Enter:13}[key],modifiers:shift?8:0,...(key==='Enter'&&type==='keyDown'?{text:'\r'}:{})});await dodo(60)};
  return N}
 const mails=()=>readdirSync(join(dossier,'mails')).filter(f=>f.endsWith('.txt')).sort();
 const mail=async(a,motif)=>attends(()=>{const f=mails().filter(f=>f.includes(a)).map(f=>readFileSync(join(dossier,'mails',f),'utf8')).filter(t=>motif.test(t)).at(-1);return f&&f.match(motif)},'e-mail à '+a);
 const b32=s=>{let b='';for(const x of s.replace(/ /g,''))b+='ABCDEFGHIJKLMNOPQRSTUVWXYZ234567'.indexOf(x).toString(2).padStart(5,'0');return Buffer.from(b.match(/.{8}/g).map(x=>parseInt(x,2)))};
 const totp=(cle,plus=0)=>{const t=Buffer.alloc(8);t.writeBigUInt64BE(BigInt(Math.floor(Date.now()/30000)+plus));const h=createHmac('sha1',b32(cle)).update(t).digest(),o=h[19]&15;return String((h.readUInt32BE(o)&0x7fffffff)%1e6).padStart(6,'0')};
 for(const f of (await import('node:fs')).readdirSync(join(ICI,'parcours')).filter(f=>f.endsWith('.mjs')).sort()){console.log('\n— '+f.replace('.mjs',''));await (await import(join(ICI,'parcours',f))).default({navigateur,base,etat,mail,totp,dit,attends,dodo})}
 await c.ferme();
}catch(e){ko++;console.error(e)}
finally{writeFileSync(join(dossier,'fin'),'');await new Promise(r=>{serveur.on('exit',r);setTimeout(r,4000)});serveur.kill();rmSync(dossier,{recursive:true,force:true})}
console.log(`\n${n-ko} vérifications sur ${n}, ${visites.size} pages regardées${ko?`, ${ko} à revoir`:''}`);
process.exit(ko?1:0);
