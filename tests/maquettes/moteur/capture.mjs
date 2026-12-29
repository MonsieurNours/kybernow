// Joue un écran du catalogue dans une page et rend l'image et le relevé.
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {BANC,Souci,lisJson} from './outils.mjs';

const lis=f=>readFileSync(join(BANC,'moteur',f),'utf8');
// les zones que les apps excluent sont repérées dans la maquette elle-même
export const ZONES=[...new Set(lisJson(join(BANC,'exclusions.json')).exclusions.map(x=>x.sel).filter(Boolean))].sort();
export const HORLOGE=lis('horloge.js'),RELEVE=lis('releve.js');
// La coque des maquettes disparaît, chaque écran passe à l'échelle 1. Rien d'autre n'est changé.
const STYLE=`#coque,.sc-tete,.h-outils{display:none!important}html{scroll-behavior:auto!important}
.scene.cadre.on{inset:0!important;display:block!important;overflow:visible!important}.scene.cadre>.boite{position:fixed!important;left:0;top:0;margin:0!important}.scene.cadre>.boite>.ecran{transform:none!important;border-radius:0!important;box-shadow:none!important}
.sc-boite{position:fixed!important;left:0;top:0}.sc-app{transform:none!important;border-radius:0!important;box-shadow:none!important}
::-webkit-scrollbar{display:none}*{caret-color:transparent!important}`;
const TOUCHES={Enter:[13,'\r'],Escape:[27],Tab:[9],Backspace:[8],' ':[32,' '],ArrowLeft:[37],ArrowUp:[38],ArrowRight:[39],ArrowDown:[40],Home:[36],End:[35]};

// Un écran pris « comme dans la fenêtre » : le relevé et l'image partent du même coin, même quand la page a défilé.
export const FENETRE='const enFenetre=e=>{e.getBoundingClientRect=()=>new DOMRect(0,0,innerWidth,innerHeight)};';

export function gestes(p){
 const q=JSON.stringify;
 const vise=async(sel)=>{const r=await p.js(`(()=>{const l=[...document.querySelectorAll(${q(sel.startsWith('!')?sel.slice(1):'.scene.on '+sel)})].filter(e=>e.getClientRects().length);const e=l[0];if(!e)return null;const v=e.getBoundingClientRect();if(v.top<0||v.left<0||v.bottom>innerHeight||v.right>innerWidth||(e.closest('[data-defile],.rg-page,.ks-corps,.tv-g')))e.scrollIntoView({block:'nearest',inline:'nearest'});const r=e.getBoundingClientRect();for(const[a,b]of[[.5,.5],[.5,.3],[.5,.7],[.3,.5],[.7,.5],[.25,.25],[.75,.75],[.75,.25],[.25,.75],[.1,.5],[.9,.5]]){const x=r.left+r.width*a,y=r.top+r.height*b,t=document.elementFromPoint(x,y);if(t&&(t===e||e.contains(t)||t.closest?.('button,a,label')===e))return[x,y]}return[r.left+r.width/2,r.top+r.height/2]})()`);if(!r)throw Error('rien à toucher ici : '+sel);return r};
 const souris=(type,[x,y],bouton='none',n=0)=>p.d('Input.dispatchMouseEvent',{type,x,y,button:bouton,buttons:bouton==='left'&&type!=='mouseReleased'?1:0,clickCount:n});
 const part=()=>souris('mouseMoved',[-20,-20]);
 const G={
  async clic(s){const c=await vise(s);await souris('mouseMoved',c);await souris('mousePressed',c,'left',1);await souris('mouseReleased',c,'left',1);await part()},
  // télécommande ou manette : l'élément est choisi sans qu'un pointeur survole les autres (sert aussi aux commandes cachées de la maquette)
async choisit(s){if(!await p.js(`(()=>{const l=[...document.querySelectorAll(${q('.scene.on '+s)})],e=l.find(e=>e.getClientRects().length)||l[0];if(e?.scrollIntoView)e.scrollIntoView({block:'nearest',inline:'nearest'});e?.click();return !!e})()`))throw Error('rien à choisir ici : '+s)},
  async clicdroit(s){const c=await vise(s);await souris('mouseMoved',c);await souris('mousePressed',c,'right',1);await souris('mouseReleased',c,'right',1);await part()},
  async survol(s){await souris('mouseMoved',await vise(s))},
  async appui(s){const c=await vise(s);await souris('mouseMoved',c);await souris('mousePressed',c,'left',1)},
  async lache(){await part()},
  async touche(k){const m=k.split('+'),t=m.pop(),mod=m.reduce((v,x)=>v|({alt:1,ctrl:2,meta:4,maj:8}[x.toLowerCase()]||0),0),[code,txt]=TOUCHES[t]||[t.toUpperCase().charCodeAt(0),mod&7?undefined:t],b={key:t,code:TOUCHES[t]?(t===' '?'Space':t):t==='/'?'Slash':'Key'+t.toUpperCase(),windowsVirtualKeyCode:code,modifiers:mod};await p.d('Input.dispatchKeyEvent',{type:txt?'keyDown':'rawKeyDown',...b,...(txt?{text:txt}:{})});await p.d('Input.dispatchKeyEvent',{type:'keyUp',...b})},
  async ecrit(t){await p.d('Input.insertText',{text:t})},
  async valeur(x){const i=x.lastIndexOf('='),s=x.slice(0,i),v=x.slice(i+1);await vise(s);await p.js(`(()=>{const e=document.querySelector(${q('.scene.on '+s)});e.focus({preventScroll:true});e.value=${q(v)};e.dispatchEvent(new Event('input',{bubbles:true}));e.dispatchEvent(new Event('change',{bubbles:true}))})()`)},
  // la situation est posée directement : rien ne passe par la barre des maquettes
  async situ(k){await p.js(`(()=>{const x=SITU[document.querySelector('.scene.on').dataset.scene];x.v=${q(k)};x.pose(${q(k)})})()`)},
  async scene(k){await p.js(`location.hash=${q(k)}`)},
  async defile(x){const[s,y]=x.split('=');await p.js(`(()=>{const e=${s==='page'?'document.scrollingElement':`document.querySelector(${q('.scene.on '+s)})`};e.scrollTop=${+y};e.dispatchEvent(new Event('scroll'));if(${s==='page'})dispatchEvent(new Event('scroll'))})()`)},
  async js(c){await p.js(`void(()=>{${c}})()`)},
  async attend(ms){await p.js(`__banc.avance(${+ms})`)}};
 return async etape=>{const i=etape.indexOf(':'),k=i<0?etape:etape.slice(0,i),f=G[k];if(!f)throw new Souci(`geste inconnu « ${k} » (${etape})`);await f(i<0?'':etape.slice(i+1));if(k!=='attend')await p.js('__banc.avance(0)')}}

// Chrome peut photographier avant d'avoir fini de peindre : on recommence jusqu'à deux images identiques de suite.
export async function photo(p,o){let av='';for(let i=0;i<6;i++){const x=(await p.d('Page.captureScreenshot',{format:'png',...o})).data;if(x===av)return Buffer.from(x,'base64');av=x;if(i)await p.js('__banc.trame()')}throw Error('image instable : la page bouge encore')}

/* e : écran du catalogue ; a : appareil ; langue, theme ; instant : figé à cet instant après le dernier geste, sinon au repos. */
export async function joue(p,url,e,a,{langue,theme,instant,images=true}){
 if(!p._gel){p._gel=true;await p.d('Animation.enable');await p.d('Animation.setPlaybackRate',{playbackRate:0})} // aucune animation n'avance d'elle-même, même si la machine est lente
 const cadre=e.cadre||'.scene.on .ecran',[vl,vh]=a.fenetre;
 await p.d('Emulation.setDeviceMetricsOverride',{width:vl,height:vh,deviceScaleFactor:a.densite,mobile:false});
 await p.d('Emulation.setEmulatedMedia',{features:[{name:'prefers-color-scheme',value:theme==='sombre'?'dark':'light'},{name:'prefers-reduced-motion',value:e.calme?'reduce':'no-preference'}]});
 if(p._ident!==a.plateforme){p._ident=a.plateforme;const os={mac:['MacIntel','Macintosh; Intel Mac OS X 10_15_7','macOS'],win:['Win32','Windows NT 10.0; Win64; x64','Windows'],linux:['Linux x86_64','X11; Linux x86_64','Linux'],ios:['iPhone','iPhone; CPU iPhone OS 18_0 like Mac OS X','iOS']}[a.plateforme||'mac'];await p.d('Emulation.setUserAgentOverride',{userAgent:`Mozilla/5.0 (${os[1]}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/150.0.0.0 Safari/537.36`,platform:os[0]})}
 const avant=`try{for(const k of Object.keys(localStorage))if(/^kn/.test(k))localStorage.removeItem(k);localStorage.setItem('kn90-langue',${JSON.stringify(langue)});localStorage.setItem('kn90-theme',${JSON.stringify(theme==='sombre'?'dark':'light')});${Object.entries(e.choix||{}).map(([k,v])=>`localStorage.setItem('kn090.${k}',${JSON.stringify(JSON.stringify(v))})`).join(';')}}catch{}`;
 if(p._avant)await p.d('Page.removeScriptToEvaluateOnNewDocument',{identifier:p._avant});
 p._avant=(await p.d('Page.addScriptToEvaluateOnNewDocument',{source:avant+'\n'+HORLOGE+`\ndocument.addEventListener('DOMContentLoaded',()=>{const s=document.createElement('style');s.textContent=${JSON.stringify(STYLE+(a.ecran?`.scene.on .ecran{width:${a.taille[0]}px!important;height:${a.taille[1]}px!important}`:'')+(a.style||'')+(e.style||''))};document.head.append(s)})`})).identifier;
 // une adresse nouvelle à chaque fois : un simple changement d'ancre ne rechargerait rien
 await p.d('Input.dispatchMouseEvent',{type:'mouseMoved',x:-20,y:-20});
 await p.va('about:blank');await p.va(`${url}${e.params?'?'+e.params:''}#${e.scene}`);
 await p.js(RELEVE);await p.js('__banc.pret()');const fais=gestes(p);
 await p.js(`__banc.avance(${e.arrivee??700})`);
 // un geste attend toujours que le précédent ait fini de bouger, comme une personne
 let av='attend';for(const g of e.etapes||[]){const k=g.split(':')[0];if(k!=='attend'&&av!=='attend')await p.js('__banc.avance(500)');await fais(g);av=k}
 await p.js(`__banc.avance(${instant??e.repos??900})`);
 if(e.abime)await p.js(`void(()=>{${e.abime}})();__banc.avance(500)`); // défaut semé par les tests
 await p.js('__banc.fige()');
 const info=await p.js(`(()=>{const F=${cadre==='fenetre'},e=F?document.documentElement:[...document.querySelectorAll(${JSON.stringify(cadre==='fenetre'?'html':cadre)})].find(x=>x.getClientRects().length);if(!e||!e.getClientRects().length)return null;${FENETRE}if(F)enFenetre(e);const r=e.getBoundingClientRect();return{x:r.left+scrollX,y:r.top+scrollY,l:r.width,h:r.height,rel:__releve(e,${JSON.stringify(e.masques||[])},${JSON.stringify(ZONES)}),err:__banc.erreurs}})()`);
 if(!info)throw Error('cadre absent : '+cadre);if(info.err.length)throw Error('erreur dans la maquette : '+info.err[0]);
 const m=e.marge||0,fen=cadre==='fenetre',clip={x:Math.round(info.x)-m,y:Math.round(info.y)-m,width:Math.round(info.l)+2*m,height:Math.round(info.h)+2*m,scale:1};
 const image=images?await photo(p,{clip,captureBeyondViewport:!fen&&(clip.height>vh||clip.width>vl||clip.y+clip.height>vh)}):null;
 return{image,releve:{...info.rel,marge:m,densite:a.densite}}}
