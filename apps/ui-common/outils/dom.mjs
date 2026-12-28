// Sort des maquettes l'arbre de chaque écran (balises, classes, styles posés par le code), pour vérifier le moteur de
// dessin de Linux et de LG contre Chrome, écran par écran, sans passer par une app :
//
//   node apps/ui-common/outils/dom.mjs <app> [écrans] [--seul] [--langue=fr] [--theme=sombre]
//
// Écrit dans tests/maquettes/.sortie/dom : <clé>.html, <clé>.fond.png (ce que peint la carte graphique, seul), images/.
import {existsSync,readFileSync,readdirSync} from 'node:fs';
import {join,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const M=join(dirname(fileURLToPath(import.meta.url)),'../../../tests/maquettes/moteur');
const {SORTIE,CRISTAL,ecris,parallele,sha}=await import(join(M,'outils.mjs'));
const {prises}=await import(join(M,'catalogue.mjs'));
const {references,GPU,TRAVAILLEURS}=await import(join(M,'references.mjs'));
const {ouvreChrome}=await import(join(M,'chrome.mjs'));
const {copieFigee,sers}=await import(join(M,'serveur.mjs'));
const {joue,photo}=await import(join(M,'capture.mjs'));

const o={_:[]};for(const a of process.argv.slice(2))if(a.startsWith('--')){const[k,v]=a.slice(2).split('=');o[k]=v??true}else o._.push(a);
const D=join(SORTIE,'dom'),IM=join(D,'images');
const L=prises({app:o._[0],ecrans:o._[1],seul:!!o.seul,...(o.langue?{langues:o.langue.split(',')}:{}),...(o.theme?{themes:o.theme.split(',')}:{}),mouvement:!!o.mouvement});
const refs=await references(L,{dit(){}});for(const s of refs.soucis)console.error('✗',s.cle,s.erreur);
const{dossier}=copieFigee(),s=await sers(dossier,{maquettes:true});let n=0;

// L'arbre : la chaîne des ancêtres (sans leurs autres enfants), puis le cadre entier. Les images deviennent des fichiers.
const ARBRE=`(async()=>{const ech=v=>v.replace(/&/g,'&amp;').replace(/"/g,'&quot;').replace(/</g,'&lt;').replace(/>/g,'&gt;');
const cadre=[...document.querySelectorAll(CADRE)].find(x=>x.getClientRects().length),I={};
const attrs=e=>{let r='';for(const a of e.attributes){if(/^on/.test(a.name))continue;let v=a.value;if(a.name==='src'&&e.localName==='img'){const i=e;v='#'+i.currentSrc;I[i.currentSrc]=[i.naturalWidth,i.naturalHeight]}r+=' '+a.name+'="'+ech(v)+'"'}
 if(e.localName==='input'){if(e.type==='checkbox'||e.type==='radio'){if(e.checked)r+=' checked=""'}else r+=' data-valeur="'+ech(e.value)+'"'}
 if(e.scrollTop)r+=' data-haut="'+e.scrollTop+'"';if(e.scrollLeft)r+=' data-gauche="'+e.scrollLeft+'"';
 if(e===document.activeElement)r+=' data-focus="'+(e.matches(':focus-visible')?'visible':'')+'"';return r};
const va=e=>{if(e.nodeType===3)return ech(e.data);if(e.nodeType!==1||e.localName==='script'||e.localName==='style')return'';if(e.localName==='canvas')return'<canvas'+attrs(e)+'></canvas>';
 return'<'+e.localName+attrs(e)+'>'+[...e.childNodes].map(va).join('')+'</'+e.localName+'>'};
// une animation finie tient sa valeur sans l'écrire : elle passe dans le style, comme une valeur posée
for(const a of document.getAnimations({subtree:true}))if(!(a instanceof CSSAnimation)&&!(a instanceof CSSTransition))try{a.commitStyles()}catch{}
let h=va(cadre);for(let e=cadre.parentElement;e;e=e.parentElement)h='<'+e.localName+attrs(e)+'>'+h+'</'+e.localName+'>';
const r=cadre.getBoundingClientRect();
const toile=[...cadre.querySelectorAll('canvas')].some(c=>c.getClientRects().length&&getComputedStyle(c).visibility==='visible');
return{h,I,toile,r:[Math.round(r.left+scrollX),Math.round(r.top+scrollY),Math.round(r.width),Math.round(r.height)]}})()`;
const FICHE=src=>`(async()=>{const i=new Image;i.src=${JSON.stringify('X')}.length?${JSON.stringify(src)}:'';await i.decode();const c=document.createElement('canvas');c.width=i.naturalWidth;c.height=i.naturalHeight;c.getContext('2d').drawImage(i,0,0);return c.toDataURL('image/png').split(',')[1]})()`;
const nomI=src=>/^data:/.test(src)?sha(src).slice(0,16)+'.png':src.replace(/^.*\/img\//,'').replace(/\.\w+$/,'.png');
const faire=refs.prises.filter(p=>existsSync(p.png)&&(o.refaire||!existsSync(join(D,p.cle+cl(p)+'.html'))));
function cl(p){return p.instant!=null?'@'+p.instant:''}
await parallele(faire,Math.min(TRAVAILLEURS,3),{async ouvre(){const c=await ouvreChrome({gpu:GPU});return{c,p:await c.page()}},ferme:x=>x.c.ferme()},async(p,x)=>{
 try{await joue(x.p,s.url,p.ecran,p.appareil,{...p,images:false});const cadre=p.ecran.cadre||'.scene.on .ecran';
 const a=await x.p.js(ARBRE.replace('CADRE',JSON.stringify(cadre==='fenetre'?'html':cadre)));
 for(const src of Object.keys(a.I)){const f=join(IM,nomI(src));if(!existsSync(f))ecris(f,Buffer.from(await x.p.js(FICHE(src)),'base64'));a.h=a.h.replaceAll('src="#'+src.replace(/&/g,'&amp;').replace(/"/g,'&quot;')+'"','src="'+nomI(src)+'"')}
 if(a.toile){await x.p.js(`(()=>{const s=document.createElement('style');s.textContent='.scene.on .ecran *:not(canvas){visibility:hidden!important}canvas{visibility:visible!important}';document.head.append(s)})()`);
  const[X,Y,W,H]=a.r;ecris(join(D,p.cle+cl(p)+'.fond.png'),await photo(x.p,{clip:{x:X,y:Y,width:W,height:H,scale:1}}))}
 ecris(join(D,p.cle+cl(p)+'.html'),a.h)}catch(e){console.error('✗',p.cle,e.message)}
 if(++n%25===0||n===faire.length)console.log(n+'/'+faire.length)});
await s.ferme();
ecris(join(D,(o._[0]||'tout')+'.json'),JSON.stringify(refs.prises.filter(p=>existsSync(p.png)).map(p=>({cle:p.cle,ecran:p.montre.id,langue:p.langue,theme:p.theme,instant:p.montre.instant,html:join(D,p.cle+cl(p)+'.html'),fond:join(D,p.cle+cl(p)+'.fond.png'),png:p.png,json:p.json,cadre:p.appareil.fenetre,sel:p.ecran.cadre||".scene.on .ecran",densite:p.appareil.densite}))));
console.log(D);
