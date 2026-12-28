// Un exemple de rapport : des maquettes abîmées exprès, rangées comme les captures d'une app.
import {join} from 'node:path';
import {rmSync} from 'node:fs';
import {ecris} from '../moteur/outils.mjs';
import {references} from '../moteur/references.mjs';
import {prises} from '../moteur/catalogue.mjs';
import {dossierApp,resume,verdict} from '../moteur/verdict.mjs';
import {DEFAUTS} from './defauts.mjs';
import {semis} from './semis.mjs';
export async function exemple(){const d=dossierApp('exemple');rmSync(d,{recursive:true,force:true});const S=await semis(),L=[],vus=new Set;
 try{for(const f of[{ecran:'phone.rejoindre',js:''},...DEFAUTS]){const theme=f.theme||'sombre',q=prises({ecrans:f.ecran,langues:['fr'],themes:[theme]}).find(p=>p.ecran.id===f.ecran);if(vus.has(q.cle))continue;vus.add(q.cle);const tous=DEFAUTS.filter(x=>x.ecran===f.ecran&&(x.theme||'sombre')===theme&&!/police|courant|absent|Écran|interligne/.test(x.nom)).slice(0,5).map(x=>`{${x.js}}`).join(';');
   const a=await S.prend(q,f.js?tous:'');ecris(join(d,`${f.ecran}.fr.${theme}.png`),a.png);L.push(q)}}finally{await S.ferme()}
 const r=await references(L),v=await verdict('exemple',r.prises,{captures:d,titre:'Exemple : maquettes abîmées exprès'});console.log(resume(v,{lignes:3}));return v}
if(process.argv[1]?.endsWith('exemple.mjs'))await exemple();
