// Les apps natives : sur ce Mac, dans une VM Parallels, par une liste d'écrans (Rust, Roborazzi), ou dans l'émulateur Android.
import {execFile,spawn} from 'node:child_process';
import {promisify} from 'node:util';
import {existsSync,mkdirSync,mkdtempSync,readFileSync,readdirSync,rmSync} from 'node:fs';
import {homedir,tmpdir} from 'node:os';
import {join} from 'node:path';
import {BANC,DEPOT,Souci,ecris} from '../moteur/outils.mjs';
import {IMAGES} from '../moteur/vitrine.mjs';
import {lisPng} from '../moteur/png.mjs';
const lance=promisify(execFile),attends=ms=>new Promise(r=>setTimeout(r,ms)),taille=q=>JSON.parse(readFileSync(q.json)).taille.map(Math.round);
const nom=q=>`${q.ecran.id}.${q.langue}.${q.theme}.png`;
export const variables=(q,plus={})=>({KYBERNOW_VITRINE:q.montre.id,KYBERNOW_VITRINE_LANGUE:q.langue,KYBERNOW_VITRINE_THEME:q.theme,...(q.montre.instant!=null?{KYBERNOW_VITRINE_INSTANT:String(q.montre.instant)}:{}),KYBERNOW_VITRINE_TAILLE:taille(q).join('x'),KYBERNOW_VITRINE_DONNEES:join(BANC,'vitrine/donnees.json'),KYBERNOW_VITRINE_IMAGES:IMAGES,...plus});

// Mac : l'app Debug écrit elle-même ses images. Un lancement par langue, avec la liste des écrans : KYBERNOW_VITRINE_LISTE, comme plus bas.
export const surMac=()=>async(L,o)=>{if(!o.app)throw new Souci('donnez l’app compilée en Debug : --app="…/KyberNow essai.app"');const d=join(o.app,'Contents/MacOS');if(!existsSync(d))throw new Souci('introuvable : '+d);const x=join(d,readdirSync(d).find(f=>!f.endsWith('.dylib'))),t=mkdtempSync(join(tmpdir(),'vitrine-'));mkdirSync(o.sortie,{recursive:true});for(const q of L)rmSync(join(o.sortie,nom(q)),{force:true});
 try{let n=0;await Promise.all([...new Set(L.map(q=>q.langue))].map(l=>new Promise((r,j)=>{const M=L.filter(q=>q.langue===l),liste=join(t,l+'.json');ecris(liste,JSON.stringify(M.map(q=>({ecran:q.montre.id,langue:l,theme:q.theme,instant:q.montre.instant??undefined,taille:taille(q),sortie:join(o.sortie,nom(q))}))));let e='';
   const p=spawn(x,['-AppleLanguages',`(${l})`],{env:{...process.env,KYBERNOW_VITRINE_LISTE:liste,KYBERNOW_VITRINE_LANGUE:l,KYBERNOW_VITRINE_DONNEES:join(BANC,'vitrine/donnees.json'),KYBERNOW_VITRINE_IMAGES:IMAGES},stdio:['ignore','ignore','pipe']});p.stderr.on('data',b=>e=(e+b).slice(-1500));p.on('error',z=>j(new Souci(z.message)));p.on('exit',c=>{n+=M.length;o.dit(n,L.length,l);c?j(new Souci(`l’app s’est arrêtée (${c}) :\n${e}`)):r()})})))}finally{rmSync(t,{recursive:true,force:true})}
 return L.filter(q=>!existsSync(join(o.sortie,nom(q)))).map(q=>({cle:q.cle,erreur:'pas encore dans la vitrine'}))};

/* Rust et Roborazzi : un seul lancement pour tous les écrans. KYBERNOW_VITRINE_LISTE donne un JSON
   [{ecran, langue, theme, instant, taille:[l,h], densite, sortie}] ; l'app écrit chaque image à « sortie ». */
export const parListe=lanceur=>async(L,o)=>{const t=mkdtempSync(join(tmpdir(),'vitrine-')),liste=join(t,'liste.json');mkdirSync(o.sortie,{recursive:true});for(const q of L)rmSync(join(o.sortie,nom(q)),{force:true});ecris(liste,L.map(q=>({ecran:q.montre.id,langue:q.langue,theme:q.theme,instant:q.montre.instant,taille:taille(q),densite:JSON.parse(readFileSync(q.json)).densite,sortie:join(o.sortie,nom(q))})));
 try{const{prog,args,cwd,env}=lanceur(o);await new Promise((r,j)=>{let e='';const p=spawn(prog,args,{cwd,env:{...process.env,...env,KYBERNOW_VITRINE_LISTE:liste,KYBERNOW_VITRINE_DONNEES:join(BANC,'vitrine/donnees.json'),KYBERNOW_VITRINE_IMAGES:IMAGES},stdio:['ignore','ignore','pipe']});p.stderr.on('data',b=>e=(e+b).slice(-1500));p.on('error',x=>j(new Souci(`${prog} : ${x.message}`)));p.on('exit',c=>c?j(new Souci(`${prog} ${args.join(' ')} a échoué (${c}) :\n${e}`)):r())})}finally{rmSync(t,{recursive:true,force:true})}
 return L.filter(q=>!existsSync(join(o.sortie,nom(q)))).map(q=>({cle:q.cle,erreur:'pas encore dans la vitrine'}))};
const outil=(...l)=>l.find(existsSync)||l.at(-1);
export const cargo=(paquet,plus=[])=>o=>({prog:outil('/opt/homebrew/opt/rustup/bin/cargo',join(homedir(),'.cargo/bin/cargo'),'cargo'),args:['run','--release','-p',paquet,...plus,'--','--preview',o.sortie,'fr'],cwd:join(DEPOT,'apps'),env:{PATH:`/opt/homebrew/opt/rustup/bin:${homedir()}/.cargo/bin:${process.env.PATH}`}});
export const gradle=forme=>()=>({prog:'./gradlew',args:['recordRoborazziDebug','--tests',`*Vitrine${forme}Test`],cwd:join(DEPOT,'apps/android'),env:{ANDROID_HOME:process.env.ANDROID_HOME||join(homedir(),'Library/Android/sdk')}});

/* VM Parallels. Elle doit déjà tourner : le banc ne la démarre ni ne l'arrête. La vitrine y écrit son image dans un dossier
   de la VM, relu par « prlctl exec » ; aucun partage ni réglage à changer. */
export async function vm(n){const{stdout}=await lance('prlctl',['list','-a','-j']).catch(()=>{throw new Souci('Parallels introuvable (prlctl)')});const v=JSON.parse(stdout).find(x=>x.name===n);if(!v)throw new Souci(`VM « ${n} » absente`);return v}
export function entre(n){const win=/windows/i.test(n);
 // Windows : la session ouverte. Linux : prlctl n'y entre qu'en root, qui passe la main à la personne connectée.
 // Ses arguments perdent leurs guillemets et se limitent à 3 900 caractères : tout passe par l'entrée standard. Il échoue parfois sans raison : quatre essais.
 const dans=async(cmd,entree='')=>{for(let i=0;;i++)try{return await new Promise((r,j)=>{const p=execFile('prlctl',['exec',n,...cmd],{maxBuffer:1<<28},(e,o,x)=>e?j(Object.assign(e,{stderr:x,stdout:o})):r(o));p.stdin.on('error',()=>{});p.stdin.end(entree)})}catch(e){if(i>2||!/Invalid argument|Unable to open/.test(`${e.stderr}${e.stdout}`))throw e;await attends(500)}};
 const bash=c=>dans(['bash -s'],c+'\n'),ps=(c,entree)=>dans(['--current-user','powershell','-NoProfile','-NonInteractive','-EncodedCommand',Buffer.from("$ProgressPreference='SilentlyContinue';"+c+';exit 0','utf16le').toString('base64')],entree);
 const lis=async f=>Buffer.from((win?await ps(`[Convert]::ToBase64String([IO.File]::ReadAllBytes('${f}'))`):await bash(`base64 -w0 ${f}`)).trim(),'base64');
 const depose=(f,c)=>{const b=Buffer.from(c).toString('base64');return win?ps(`[IO.File]::WriteAllBytes('${f}',[Convert]::FromBase64String([Console]::In.ReadToEnd()))`,b):dans([`base64 -d > ${f}; chmod a+r ${f}`],b)};
 return{win,bash,ps,lis,depose,dossier:win?'C:\\vitrine':'/tmp/vitrine',sep:win?'\\':'/'}}
export const surVm=(n,{exe})=>async(L,o)=>{const v=await vm(n);if(v.status!=='running')throw new Souci(`la VM « ${n} » est arrêtée. Vérifiez qu’aucune autre session ne s’en sert, puis : prlctl start "${n}"`);
 const{win,bash,ps,lis,depose,dossier:d,sep:s}=entre(n),soucis=[],x=o.app||exe,f=d+s+'ecran.png';await(win?ps(`New-Item -Force -ItemType Directory '${d}'|Out-Null`):bash(`mkdir -p ${d}; chown $(ls /run/user | grep -v '^0$' | head -1) ${d}`));await depose(d+s+'donnees.json',readFileSync(join(BANC,'vitrine/donnees.json')));let k=0;
 for(const q of L){const e=Object.entries(variables(q,{KYBERNOW_VITRINE_SORTIE:f,KYBERNOW_VITRINE_DONNEES:d+s+'donnees.json',KYBERNOW_VITRINE_IMAGES:d+s+'images'}));
  try{if(win)await ps(`Remove-Item -ErrorAction Ignore '${f}';${e.map(([a,b])=>`$env:${a}='${b}'`).join(';')};$p=Start-Process -PassThru '${x}';for($i=0;$i -lt 200 -and -not (Test-Path '${f}');$i++){Start-Sleep -Milliseconds 50};Start-Sleep -Milliseconds 200;Stop-Process -ErrorAction Ignore $p`);
   else await bash(`rm -f ${f}; u=$(ls /run/user | grep -v '^0$' | head -1); runuser -u $(id -un $u) -- env XDG_RUNTIME_DIR=/run/user/$u WAYLAND_DISPLAY=wayland-0 DISPLAY=:0 ${e.map(([a,b])=>`${a}='${b}'`).join(' ')} timeout 12 ${x} >/dev/null 2>&1 & p=$!; for i in $(seq 200); do [ -s ${f} ] && break; sleep .05; done; sleep .2; kill $p 2>/dev/null; true`);
   const b=await lis(f);lisPng(b);ecris(join(o.sortie,nom(q)),b)}catch(z){soucis.push({cle:q.cle,erreur:'aucune image écrite dans la VM'});if(!k)throw new Souci(`« ${x} » n’a pas écrit d’image dans la VM : compilez-le avec la vitrine et copiez-le là.\n${String(z.stderr||z.message).slice(0,300)}`)}o.dit(++k,L.length,q.cle)}return soucis};

// Émulateur Android déjà ouvert : la taille et la densité de la maquette sont posées, puis remises.
export const emulateur=paquet=>async(L,o)=>{const sdk=process.env.ANDROID_HOME||join(homedir(),'Library/Android/sdk'),x=join(sdk,'platform-tools/adb');if(!existsSync(x))throw new Souci('adb introuvable dans '+sdk);const{stdout}=await lance(x,['devices']),ouverts=stdout.split('\n').slice(1).map(l=>l.split('\t')).filter(l=>l[1]?.trim()==='device'&&l[0].startsWith('emulator-')).map(l=>l[0]),id=process.env.BANC_EMULATEUR;
 // sa taille et sa densité vont changer : jamais celui d'une autre session sans le dire
 if(ouverts.length&&!ouverts.includes(id))throw new Souci(`émulateurs ouverts : ${ouverts.join(', ')}. Dites lequel est à vous : BANC_EMULATEUR=${ouverts[0]} node banc.mjs …`);
 if(!id)throw new Souci(`aucun émulateur ouvert. Pour l’ouvrir sans fenêtre : ${join(sdk,'emulator/emulator')} -avd Pixel_10_Pro -no-window -no-snapshot-save`);const adb=(...a)=>lance(x,['-s',id,...a],{encoding:'buffer',maxBuffer:1<<28}),sh=(...a)=>adb('shell',...a),soucis=[];if(o.app)await adb('install','-r','-t',o.app);let n=0;
 try{const r=JSON.parse(readFileSync(L[0].json));await sh('wm','size',r.taille.map(v=>Math.round(v*r.densite)).join('x'));await sh('wm','density',String(Math.round(160*r.densite)));for(const k of['window_animation_scale','transition_animation_scale','animator_duration_scale'])await sh('settings','put','global',k,'0');await adb('push',join(BANC,'vitrine/donnees.json'),'/data/local/tmp/vitrine.json');
  for(const q of L){await sh('am','force-stop',paquet);const e=variables(q,{KYBERNOW_VITRINE_DONNEES:'/data/local/tmp/vitrine.json'});await sh('am','start','-W','-n',paquet+'/.MainActivity',...Object.entries(e).flatMap(([k,v])=>['--es',k,v]));let ok=false;for(let i=0;i<60&&!ok;i++){ok=(await sh('logcat','-d','-s','KYBERNOW_VITRINE')).stdout.includes('prete '+q.montre.id);if(!ok)await attends(100)}
   if(!ok){soucis.push({cle:q.cle,erreur:'pas encore dans la vitrine'});if(!n)throw new Souci('l’app ne connaît pas la vitrine (rien dans logcat sous KYBERNOW_VITRINE)')}else ecris(join(o.sortie,nom(q)),(await adb('exec-out','screencap','-p')).stdout);o.dit(++n,L.length,q.cle)}
 }finally{await sh('wm','size','reset').catch(()=>{});await sh('wm','density','reset').catch(()=>{});for(const k of['window_animation_scale','transition_animation_scale','animator_duration_scale'])await sh('settings','put','global',k,'1').catch(()=>{});await sh('am','force-stop',paquet).catch(()=>{})}return soucis};
