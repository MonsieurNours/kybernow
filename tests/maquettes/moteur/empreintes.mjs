/* Les références ne sont pas dans git : elles se refont en deux minutes. Ce fichier garde de quoi prouver qu'elles sont les bonnes :
   l'empreinte exacte des maquettes, et pour chaque écran une vignette de 10 × 6 cases, 16 niveaux. */
import {existsSync,readFileSync} from 'node:fs';
import {join} from 'node:path';
import {BANC,ecris,lisJson} from './outils.mjs';
import {empreinteMaquettes} from './serveur.mjs';
import {lisPng} from './png.mjs';
export const FICHIER=join(BANC,'empreintes.json');
export function vignette(im,L=10,H=6){let s='';for(let j=0;j<H;j++)for(let i=0;i<L;i++){let t=0,n=0;const x1=Math.floor((i+1)*im.l/L),y1=Math.floor((j+1)*im.h/H);for(let y=Math.floor(j*im.h/H);y<y1;y+=3)for(let x=Math.floor(i*im.l/L);x<x1;x+=3){const k=(y*im.l+x)*4;t+=im.d[k]*.3+im.d[k+1]*.59+im.d[k+2]*.11;n++}s+=Math.min(15,Math.round(t/(n||1)/17)).toString(16)}return s}
export const proches=(a,b)=>a.length===b.length&&[...a].every((c,i)=>Math.abs(parseInt(c,16)-parseInt(b[i],16))<=1);
export const lues=()=>existsSync(FICHIER)?lisJson(FICHIER):{maquettes:'',ecrans:{}};
// null si tout va bien, sinon la phrase à dire
export function derive(){const v=lues().maquettes,a=empreinteMaquettes();return v===a?null:`les maquettes ont changé (${v||'aucune empreinte'} → ${a}). Si l’auteur a validé ce changement : node banc.mjs empreintes`}
export function prends(prises){const E={};for(const p of prises)if(existsSync(p.png)&&!E[p.ecran.id])E[p.ecran.id]=vignette(lisPng(readFileSync(p.png)));return E}
export function garde(E){const l=Object.keys(E).sort();ecris(FICHIER,`{\n "": "Fait par « node banc.mjs empreintes ». maquettes : empreinte exacte du dossier cristal/ et des polices. ecrans : vignette de contrôle, en français et en sombre.",\n "maquettes": "${empreinteMaquettes()}",\n "ecrans": {\n${l.map(k=>`  ${JSON.stringify(k)}: "${E[k]}"`).join(',\n')}\n }\n}\n`);return l.length}
