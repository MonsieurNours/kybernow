// Le reste de l'outil : images, catalogue, vitrine, mouvement, cadence, codes de sortie.
import {test,before,after} from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync,readFileSync,rmSync,writeFileSync,mkdirSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {crc32,deflateSync} from 'node:zlib';
import {coupe,ecrisPng,lisPng} from '../moteur/png.mjs';
import {catalogue,exclusions,listeMouvements,mouvements,orphelins,prises} from '../moteur/catalogue.mjs';
import {mesure} from '../moteur/cadence.mjs';
import {compare} from '../moteur/compare.mjs';
import {derive,proches,vignette} from '../moteur/empreintes.mjs';
import {FICHIER,extrait,texte} from '../moteur/vitrine.mjs';
import {APPS} from '../plateformes/apps.mjs';
import {appareils} from '../moteur/catalogue.mjs';
import {commande} from '../moteur/commandes.mjs';
import {DEPOT,ecris} from '../moteur/outils.mjs';
import {semis} from './semis.mjs';
const t=mkdtempSync(join(tmpdir(),'banc-essai-'));let S;before(async()=>{S=await semis()});after(async()=>{await S?.ferme();rmSync(t,{recursive:true,force:true})});
const muet=async f=>{const l=console.log,e=console.error,d=[];console.log=console.error=(...a)=>d.push(a.join(' '));try{return[await f(),d.join('\n')]}finally{console.log=l;console.error=e}};

test('un PNG écrit puis relu est le même',()=>{const im={l:7,h:5,d:new Uint8Array(7*5*4).map((_,i)=>i%4===3?255:i*37%256)},r=lisPng(ecrisPng(im));assert.deepEqual([r.l,r.h],[7,5]);assert.deepEqual(r.d,im.d);assert.equal(coupe(im,2,1,3,2).d.length,24)});
test('les PNG des autres outils se lisent : gris, palette, transparence, et les cinq filtres',()=>{
 const morceau=(t,x)=>{const b=Buffer.alloc(12+x.length);b.writeUInt32BE(x.length,0);b.write(t,4,'latin1');b.set(x,8);b.writeUInt32BE(crc32(b.subarray(4,8+x.length)),8+x.length);return b},fait=(type,can,pix,plus=[])=>{const l=6,h=5,e=Buffer.alloc(13);e.writeUInt32BE(l,0);e.writeUInt32BE(h,4);e[8]=8;e[9]=type;const n=l*can,o=Buffer.alloc((n+1)*h);
  for(let y=0;y<h;y++){o[y*(n+1)]=y;for(let i=0;i<n;i++){const v=(Y,I)=>Y<0||I<0?0:pix[Y*n+I],g=v(y,i-can),u=v(y-1,i),c=i<can?0:v(y-1,i-can),p=g+u-c,q=[Math.abs(p-g),Math.abs(p-u),Math.abs(p-c)],pa=q[0]<=q[1]&&q[0]<=q[2]?g:q[1]<=q[2]?u:c;o[y*(n+1)+1+i]=pix[y*n+i]-[0,g,u,(g+u)>>1,pa][y]}}
  return lisPng(Buffer.concat([Buffer.from([137,80,78,71,13,10,26,10]),morceau('IHDR',e),...plus,morceau('IDAT',deflateSync(o)),morceau('IEND',Buffer.alloc(0))]))};
 const pix=n=>Uint8Array.from({length:30*n},(_,i)=>i*53%251);const g=pix(1),G=fait(0,1,g);for(let i=0;i<30;i++)assert.deepEqual([...G.d.slice(i*4,i*4+4)],[g[i],g[i],g[i],255]);const a=pix(4),R=fait(6,4,a);assert.deepEqual([...R.d],[...a]);
 const p=Uint8Array.from({length:30},(_,i)=>i%3),P=fait(3,1,p,[morceau('PLTE',Buffer.from([1,2,3,40,50,60,7,8,9])),morceau('tRNS',Buffer.from([0]))]);assert.deepEqual([...P.d.slice(0,12)],[1,2,3,0,40,50,60,255,7,8,9,255])});
test('le catalogue se déplie, sans écran orphelin ni départ inconnu',()=>{assert.ok(Object.keys(catalogue()).length>900);assert.deepEqual(orphelins(),[]);for(const e of Object.values(catalogue()))assert.ok(e.dit&&e.dit.length>2,e.id)});
test('chaque animation a quatre à six instants, plus l’arrivée',()=>{mouvements();for(const[n,m]of Object.entries(listeMouvements())){assert.ok(m.instants.length>=4&&m.instants.length<=6,n);assert.ok(m.instants.every((v,i,l)=>!i||v>l[i-1])&&m.duree>m.instants.at(-1),n)}});
test('chaque app a une commande, ou dit ce qui manque',()=>{for(const a of Object.keys(appareils().apps))assert.ok(APPS[a]?.manque&&(APPS[a].capture||/à faire|sans app/.test(APPS[a].etat)),a)});
test('les maquettes sont celles que l’auteur a validées',()=>assert.equal(derive(),null));
test('les données de la vitrine viennent bien des maquettes',async()=>assert.equal(readFileSync(FICHIER,'utf8'),texte(await extrait()),'relancez : node banc.mjs vitrine'));
test('une zone exclue doit dire pourquoi, et elle est ignorée',async()=>{const r=await S.ref('link.accueil');assert.ok(exclusions('windows','link.accueil',r.releve).some(z=>/titre/.test(z.raison)));const a=await S.prend(r.q,`const d=document.createElement('div');d.style.cssText='position:absolute;left:0;top:0;width:1280px;height:20px;background:#fff;z-index:9';document.querySelector('.scene.on .ecran').append(d)`);assert.ok(compare(r.im,a.im,r.releve).ecarts.length);assert.equal(compare(r.im,a.im,r.releve,{masques:exclusions('windows','link.accueil',r.releve)}).ecarts.length,0)});
test('une zone exclue dans une langue ne l’est pas dans l’autre',()=>{const z=l=>exclusions('admin','admin.accueil.alerte',{},{langue:l}).length;assert.equal(z('en'),z('fr')+1)});
test('la CI compare chaque app de ci.json une fois, dans chaque langue',()=>{const choix=[...readFileSync(join(DEPOT,'.github/workflows/maquettes.yml'),'utf8').matchAll(/choix: '([^']+)'/g)].map(m=>m[1]),sauf=choix.map(c=>/^--sauf=(\S+)$/.exec(c)?.[1]).filter(Boolean);assert.equal(sauf.length,1);const vues={};for(const c of choix.filter(c=>!c.startsWith('--'))){const[app,l]=c.split(' --langue=');(vues[app]??=[]).push(...l?[l]:['fr','en'])}assert.deepEqual(Object.keys(vues),sauf[0].split(','));for(const[app,l]of Object.entries(vues))assert.deepEqual(l,['fr','en'],app)});
test('une image à la mauvaise taille est dite telle quelle',async()=>{const r=await S.ref('link.accueil'),c=compare(r.im,coupe(r.im,0,0,1280,800),r.releve);assert.equal(c.ecarts[0].type,'taille');assert.match(c.ecarts[0].message,/densité 1 au lieu de 2/)});
test('mouvement : le même instant passe, un autre instant ou une autre courbe échoue',async()=>{const L=prises({app:'mac',ecrans:'mouvement.menu.ouvre@*',mouvement:true,langues:['fr'],themes:['sombre']}),[a,b]=L,ra=await S.prend(a),rb=await S.prend(b),ra2=await S.prend(a);assert.equal(compare(ra.im,ra2.im,ra.releve).ecarts.length,0);assert.ok(compare(ra.im,rb.im,ra.releve).ecarts.length)});
test('cadence : régulière, puis saccadée',()=>{const l=Array.from({length:60},(_,i)=>i*1000/60);assert.equal(mesure(l).fluide,true);assert.equal(mesure(l).moyenne,60);const m=mesure(l.filter((_,i)=>i<20||i>25));assert.equal(m.fluide,false);assert.equal(m.perdues,6);assert.equal(mesure(l.filter((_,i)=>i%2)).fluide,false)});
test('empreintes : une petite différence passe, une autre image non',async()=>{const a=vignette((await S.ref('link.accueil')).im),b=vignette((await S.ref('link.tout')).im);assert.ok(proches(a,a.replace(/^./,c=>((parseInt(c,16)+1)%15).toString(16))));assert.ok(!proches(a,b))});
test('codes de sortie : 0 conforme, 1 écarts, 2 capture absente, 2 app inconnue',async()=>{const r=await S.ref('link.accueil','sombre','mac'),d=join(t,'c');const args=['compare','mac','link.accueil','--seul','--langue=fr','--theme=sombre','--dossier='+d];mkdirSync(d);
 assert.equal((await muet(()=>commande(args)))[0],2);const f=join(d,'link.accueil.fr.sombre.png');ecris(f,r.png);assert.equal((await muet(()=>commande(args)))[0],0);
 const a=await S.prend(r.q,`document.querySelector('.scene.on h1').style.color='#f00'`);ecris(f,a.png);const[c,x]=await muet(()=>commande(args));assert.equal(c,1);assert.match(x,/PC du bureau/);assert.match(x,/#FF0000/);assert.equal((await muet(()=>commande(['compare','nulle'])))[0],2)});
test('livraison : la vitrine est trouvée, même dans une archive',async()=>{const d=join(t,'l');mkdirSync(d);writeFileSync(join(d,'app.js'),'bonjour');assert.equal((await muet(()=>commande(['livraison',d])))[0],0);writeFileSync(join(d,'app.js'),'x=process.env.KYBERNOW_VITRINE');assert.equal((await muet(()=>commande(['livraison',d])))[0],1);
 const{execFileSync}=await import('node:child_process');execFileSync('tar',['-czf',join(t,'a.tgz'),'-C',d,'.']);assert.equal((await muet(()=>commande(['livraison',join(t,'a.tgz')])))[0],1)});
