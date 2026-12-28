// Chrome sans fenêtre, piloté par son protocole. Profil neuf à chaque lancement, aucun port ouvert : rien de l'utilisateur n'est touché.
import {spawn} from 'node:child_process';
import {existsSync,mkdtempSync,readdirSync,rmSync} from 'node:fs';
import {homedir,tmpdir} from 'node:os';
import {join} from 'node:path';
import {Souci} from './outils.mjs';

export function trouveChrome(){if(process.env.BANC_CHROME)return process.env.BANC_CHROME;
 const l=[],c=join(homedir(),'.cache/puppeteer/chrome-headless-shell');
 if(existsSync(c))for(const v of readdirSync(c).filter(x=>!x.startsWith('.')).sort((a,b)=>b.localeCompare(a,'en',{numeric:true})))for(const s of readdirSync(join(c,v)).filter(x=>!x.startsWith('.')))l.push(join(c,v,s,'chrome-headless-shell'));
 l.push('/Applications/Google Chrome.app/Contents/MacOS/Google Chrome','/usr/bin/google-chrome','/usr/bin/chromium','/usr/bin/chromium-browser');
 const f=l.find(existsSync);if(!f)throw new Souci('Chrome introuvable. Donnez son chemin : BANC_CHROME=/chemin/vers/chrome');return f}

export async function ouvreChrome({gpu=false,args=[]}={}){
 const prog=trouveChrome(),prof=mkdtempSync(join(tmpdir(),'banc-chrome-'));
 const p=spawn(prog,['--headless','--remote-debugging-pipe','--user-data-dir='+prof,'--no-first-run','--no-default-browser-check','--no-sandbox','--mute-audio','--hide-scrollbars','--force-color-profile=srgb','--font-render-hinting=none','--disable-lcd-text','--disable-gpu-rasterization','--force-gpu-mem-available-mb=4096',
  '--disable-background-timer-throttling','--disable-renderer-backgrounding','--disable-backgrounding-occluded-windows','--disable-extensions','--disable-sync','--disable-component-update','--metrics-recording-only','--password-store=basic','--use-mock-keychain',
  ...(gpu?[]:['--use-angle=swiftshader','--enable-unsafe-swiftshader','--disable-gpu-compositing']),...args,'about:blank'],{stdio:['ignore','ignore','ignore','pipe','pipe']});
 let mort=false;p.on('exit',()=>{mort=true;for(const a of att.values())a.j(Error('Chrome s’est fermé'));att.clear()});p.on('error',()=>{});
 // tuyaux 3 et 4 : ni port ouvert, ni limite de taille de message
 let n=0,reste=[];const att=new Map,ec=new Map,recoit=e=>{const m=JSON.parse(e);if(m.id){const a=att.get(m.id);att.delete(m.id);m.error?a?.j(Error(`${a.q} : ${m.error.message}`)):a?.r(m.result)}else for(const f of ec.get((m.sessionId||'')+m.method)||[])f(m.params)};
 p.stdio[4].on('data',b=>{let i;while((i=b.indexOf(0))>=0){reste.push(b.subarray(0,i));recoit(Buffer.concat(reste).toString());reste=[];b=b.subarray(i+1)}if(b.length)reste.push(b)});p.stdio[3].on('error',()=>{});
 const envoie=(q,params={},sessionId)=>new Promise((r,j)=>{if(mort)return j(Error('Chrome s’est fermé'));const id=++n;att.set(id,{r,j,q});p.stdio[3].write(JSON.stringify({id,method:q,params,...(sessionId?{sessionId}:{})})+'\0')});
 const version=(await envoie('Browser.getVersion')).product;
 return{version,envoie,sur(session,m,f){const k=session+m;ec.set(k,[...(ec.get(k)||[]),f])},
  async page(){const{targetId}=await envoie('Target.createTarget',{url:'about:blank'}),{sessionId}=await envoie('Target.attachToTarget',{targetId,flatten:true}),d=(q,x)=>envoie(q,x,sessionId);
   await Promise.all([d('Page.enable'),d('Runtime.enable'),d('Emulation.setFocusEmulationEnabled',{enabled:true})]);
   const g={d,sur(m,f){const k=sessionId+m;ec.set(k,[...(ec.get(k)||[]),f])},
    async js(code){const r=await d('Runtime.evaluate',{expression:code,awaitPromise:true,returnByValue:true,userGesture:true});if(r.exceptionDetails)throw Error((r.exceptionDetails.exception?.description||r.exceptionDetails.text).split('\n').slice(0,3).join(' | '));return r.result.value},
    async va(url){const p=new Promise(r=>{const k=sessionId+'Page.loadEventFired';ec.set(k,[()=>{ec.delete(k);r()}])});const x=await d('Page.navigate',{url});if(x.errorText)throw Error(url+' : '+x.errorText);await p},
    ferme:()=>envoie('Target.closeTarget',{targetId})};return g},
  async ferme(){p.kill('SIGKILL');await new Promise(r=>mort?r():p.on('exit',r));try{rmSync(prof,{recursive:true,force:true,maxRetries:5})}catch{}}}}
