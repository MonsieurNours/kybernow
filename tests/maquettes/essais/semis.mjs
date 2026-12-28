// Capture une maquette saine, puis abîmée. Sert aux tests et à l'exemple de rapport.
import {ouvreChrome} from '../moteur/chrome.mjs';
import {copieFigee,sers} from '../moteur/serveur.mjs';
import {joue} from '../moteur/capture.mjs';
import {prises} from '../moteur/catalogue.mjs';
import {lisPng} from '../moteur/png.mjs';
import {GPU} from '../moteur/references.mjs';
export async function semis(){const c=await ouvreChrome({gpu:GPU}),s=await sers(copieFigee().dossier,{maquettes:true}),p=await c.page(),R={};
 const prend=async(q,js)=>{const e=js?{...q.ecran,abime:js}:q.ecran,r=await joue(p,s.url,e,q.appareil,q);return{im:lisPng(r.image),png:r.image,releve:r.releve}};
 return{async ref(ecran,theme='sombre',app){const k=ecran+theme+app;const q=prises({ecrans:ecran,langues:['fr'],themes:[theme],app}).find(x=>x.ecran.id===ecran);return{q,...(R[k]??=await prend(q))}},prend,async ferme(){await c.ferme();await s.ferme()}}}
