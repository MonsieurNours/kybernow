// Assemble la feuille de style des apps qui se dessinent elles-mêmes, à partir de celles des maquettes : rien n'est
// recopié à la main. À relancer si les maquettes changent ; un essai de `kybernow-ui` refuse une feuille périmée.
//   node apps/ui-common/outils/feuille.mjs [--verifie]
import {readFileSync,writeFileSync} from 'node:fs';
import {dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
const ICI=dirname(fileURLToPath(import.meta.url)),C=join(ICI,'../../../docs/refonte-0.90/cristal'),F=join(ICI,'../styles/cristal.css');
// Dans l'ordre des maquettes. Les pages (site, Admin, relais, installateurs, téléphone) ne servent pas ici.
const FEUILLES=['style','scenes','session','reglages','titres','demarrage','parcours','jeux','suite'];
const sans=s=>s.replace(/\/\*[\s\S]*?\*\//g,'');
// Une règle qui ne vise que des écrans d'ailleurs s'en va : lire la feuille coûte au démarrage d'un Raspberry Pi.
const AILLEURS=/^(?:.*\s)?(?:\.(?:a|r|i|p)-[\w-]+|\[data-scene=(?:phone|phoneset|admin|relay|site|installer)\]|#\w+|\.r[gs]-tel|\.m-tel|\[data-(?:dev|d)=(?:tel|couche|tab|tabp)\])/;
const GARDE=/\.p-(?:err|ok)\b/;
const coupe=(s,sep)=>{const o=[];let d=0,q=null,a=0;for(let i=0;i<s.length;i++){const c=s[i];if(q){if(c===q)q=null}else if(c==='"'||c==="'")q=c;else if(c==='('||c==='[')d++;else if(c===')'||c===']')d--;else if(c===sep&&!d){o.push(s.slice(a,i));a=i+1}}o.push(s.slice(a));return o};
function tri(css){let o='',i=0;while(i<css.length){const a=css.indexOf('{',i);if(a<0)break;let tete=css.slice(i,a).trim(),d=1,b=a+1;while(d&&b<css.length){const c=css[b++];if(c==='{')d++;else if(c==='}')d--}const corps=css.slice(a+1,b-1);i=b;
  const pv=tete.lastIndexOf(';');if(pv>=0)tete=tete.slice(pv+1).trim();
  if(/^@(media|container)/.test(tete)){const x=tri(corps);if(x)o+=`${tete}{${x}}\n`;continue}
  if(/^@keyframes/.test(tete)){o+=`${tete}{${corps.trim()}}\n`;continue}
  if(tete[0]==='@')continue;
  const s=coupe(tete,',').map(x=>x.trim()).filter(x=>GARDE.test(x)||!AILLEURS.test(x));if(s.length)o+=`${s.join(',')}{${corps.trim()}}\n`}return o}
const mouv=readFileSync(join(C,'mouvement.js'),'utf8').split('st.textContent=`')[1].split('`')[0];
// Les facettes des symboles, dessinées une par une dans les logos.
const FA=join(ICI,'../styles/facettes.json'),facettes=readFileSync(join(C,'moteur.js'),'utf8').match(/^const FACETTES=(\{.*\});?$/m)[1]+'\n';
const texte='/* Produit par outils/feuille.mjs depuis docs/refonte-0.90/cristal : ne pas retoucher à la main. */\n'+tri(sans([...FEUILLES.map(f=>readFileSync(join(C,f+'.css'),'utf8')),mouv].join('\n')));
if(process.argv.includes('--verifie')){if(readFileSync(F,'utf8')!==texte||readFileSync(FA,'utf8')!==facettes){console.error('styles/cristal.css est périmée : node apps/ui-common/outils/feuille.mjs');process.exit(1)}}else{writeFileSync(F,texte);writeFileSync(FA,facettes);console.log(F,(texte.length/1024).toFixed(0)+' Ko')}
