// Sert la copie figée des maquettes, avec les polices du dépôt à la place de celles du réseau.
import {createServer} from 'node:http';
import {cpSync,existsSync,mkdirSync,readFileSync,renameSync,rmSync} from 'node:fs';
import {extname,join,normalize,resolve,sep} from 'node:path';
import {CRISTAL,DEPOT,SORTIE,Souci,fichiers,sha} from './outils.mjs';

const TYPES={'.html':'text/html; charset=utf-8','.js':'text/javascript; charset=utf-8','.mjs':'text/javascript; charset=utf-8','.css':'text/css; charset=utf-8','.svg':'image/svg+xml','.webp':'image/webp','.png':'image/png','.jpg':'image/jpeg','.woff2':'font/woff2','.json':'application/json','.wasm':'application/wasm'};
const POLICES=join(DEPOT,'site/fonts'),NOMS=['Archivo-wdth-wght.woff2','MartianMono-wdth-wght.woff2'];
const FACES=`@font-face{font-family:Archivo;src:url(/_banc/Archivo-wdth-wght.woff2) format('woff2');font-weight:100 900;font-stretch:62% 125%}@font-face{font-family:'Martian Mono';src:url(/_banc/MartianMono-wdth-wght.woff2) format('woff2');font-weight:100 800;font-stretch:75% 112.5%}`;

// L'empreinte des maquettes : tout ce qui se voit, polices comprises.
export function empreinteMaquettes(d=CRISTAL){if(!existsSync(d))throw new Souci('maquettes introuvables : '+d);return sha(...fichiers(d).flatMap(f=>[f,readFileSync(join(d,f))]),...NOMS.map(f=>readFileSync(join(POLICES,f)))).slice(0,16)}
export function copieFigee(){const e=empreinteMaquettes(),d=join(SORTIE,'copie',e);if(!existsSync(d)){const t=d+'.'+process.pid;mkdirSync(join(SORTIE,'copie'),{recursive:true});cpSync(CRISTAL,t,{recursive:true});try{renameSync(t,d)}catch{rmSync(t,{recursive:true,force:true})}}return{empreinte:e,dossier:d}}

export async function sers(dossier,{maquettes=false,retouche}={}){dossier=resolve(dossier);
 const s=createServer((q,r)=>{let p=decodeURIComponent(new URL(q.url,'http://x').pathname);const police=p.startsWith('/_banc/'),base=police?POLICES:dossier;if(police)p=p.slice(6);if(p.endsWith('/'))p+='index.html';
  const f=normalize(join(base,p));if(!f.startsWith(base+sep)||!existsSync(f)){r.writeHead(404).end();return}
  let b;try{b=readFileSync(f)}catch{r.writeHead(404).end();return}
  if(maquettes&&p==='/index.html')b=b.toString().replace(/<link[^>]+(googleapis|gstatic)[^>]*>/g,'').replace('</head>',`<style>${FACES}</style></head>`);
  if(retouche)b=retouche(p,b)??b;
  r.writeHead(200,{'content-type':TYPES[extname(f)]||'application/octet-stream','cache-control':maquettes&&!retouche?'max-age=3600':'no-store'}).end(b)});
 await new Promise((r,j)=>{s.once('error',j);s.listen(0,'127.0.0.1',r)});const url=`http://127.0.0.1:${s.address().port}/`;
 return{url,ferme:()=>new Promise(r=>{s.closeAllConnections?.();s.close(r)})}}
