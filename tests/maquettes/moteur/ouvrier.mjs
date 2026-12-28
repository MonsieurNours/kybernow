// Compare un écran dans un fil à part : décoder et mesurer coûte plus que dessiner.
import {parentPort} from 'node:worker_threads';
import {readFileSync} from 'node:fs';
import {lisPng,ecrisPng} from './png.mjs';
import {compare} from './compare.mjs';
import {ecris} from './outils.mjs';
parentPort.on('message',t=>{try{const ref=lisPng(readFileSync(t.ref)),app=lisPng(readFileSync(t.app)),releve=JSON.parse(readFileSync(t.releve)),r=compare(ref,app,releve,{masques:t.masques,tol:t.tol});
 if(r.ecarts.length&&t.diff&&r.D){const H=r.D.length/ref.l,d=new Uint8Array(r.D.length*4);for(let i=0;i<r.D.length;i++){const k=i*4,g=(ref.d[k]*.3+ref.d[k+1]*.59+ref.d[k+2]*.11)*.35+(ref.d[k]+ref.d[k+1]+ref.d[k+2]>384?120:20),v=r.D[i];if(v>1){const q=Math.min(1,.35+v/90);d[k]=g*(1-q)+255*q;d[k+1]=g*(1-q)+40*q;d[k+2]=g*(1-q)+90*q}else d[k]=d[k+1]=d[k+2]=g;d[k+3]=255}ecris(t.diff,ecrisPng({l:ref.l,h:H,d}))}
 parentPort.postMessage({ecarts:r.ecarts,mesures:r.mesures,masques:[...(releve.masques||[]),...t.masques||[]],taille:releve.taille,marge:releve.marge||0})}catch(e){parentPort.postMessage({erreur:e.message})}});
