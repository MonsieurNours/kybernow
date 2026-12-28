/* Injecté dans la page avant tout script : le temps n'avance que quand le banc le demande.
   Minuteurs, images d'animation, dates, hasard, animations et transitions CSS suivent la même horloge simulée.
   Deux captures du même instant sont donc identiques, quelle que soit la machine. */
(()=>{
const vrai={st:setTimeout.bind(window),raf:requestAnimationFrame.bind(window),D:Date},DEPART=new vrai.D(2026,11,28,18,24,0).getTime(),PAS=1000/60;
let T=0,n=0,attend=0,graine=20261228;const min=new Map,img=new Map,anims=new WeakMap,ros=new Set,ios=new Set,sales=new Set;
const pose=(f,ms,a,rep)=>{const id=++n;ms=Math.max(rep?1:0,+ms||0);min.set(id,{t:T+ms,f:typeof f==='function'?f:()=>(0,eval)(f),a,rep:rep?ms:0,o:id});return id};
window.setTimeout=(f,ms,...a)=>pose(f,ms,a);window.setInterval=(f,ms,...a)=>pose(f,ms,a,1);window.clearTimeout=window.clearInterval=id=>{min.delete(id)};
window.requestAnimationFrame=f=>{img.set(++n,f);return n};window.cancelAnimationFrame=id=>{img.delete(id)};
window.requestIdleCallback=(f)=>pose(()=>f({didTimeout:false,timeRemaining:()=>10}),1,[]);window.cancelIdleCallback=id=>{min.delete(id)};
performance.now=()=>T;window.Date=class extends vrai.D{constructor(...a){a.length?super(...a):super(DEPART+T)}static now(){return DEPART+T}};
Math.random=()=>((graine=graine*16807%2147483647)-1)/2147483646;
// ce qui vient vraiment du navigateur (images, encodages) est attendu, sans que le temps simulé avance
const suit=p=>{attend++;const f=()=>{attend--};p.then(f,f);return p};
const dec=HTMLImageElement.prototype.decode;HTMLImageElement.prototype.decode=function(){return suit(dec.call(this))};
const Im=window.Image;window.Image=function(l,h){const i=new Im(l,h),src=Object.getOwnPropertyDescriptor(HTMLImageElement.prototype,'src');Object.defineProperty(i,'src',{get(){return src.get.call(i)},set(v){attend++;let vu=false;const f=()=>{if(!vu){vu=true;vrai.st(()=>attend--,0)}};i.addEventListener('load',f,{once:true});i.addEventListener('error',f,{once:true});src.set.call(i,v)}});return i};window.Image.prototype=Im.prototype;
const tb=HTMLCanvasElement.prototype.toBlob;HTMLCanvasElement.prototype.toBlob=function(f,...a){attend++;tb.call(this,b=>{try{f(b)}finally{attend--}},...a)};
const fe=window.fetch;window.fetch=(...a)=>suit(fe(...a));
// tailles et visibilité : regardées à chaque pas, au lieu d'attendre une image réelle
window.ResizeObserver=class{constructor(f){this.f=f;this.m=new Map;ros.add(this)}observe(e){this.m.set(e,null)}unobserve(e){this.m.delete(e)}disconnect(){this.m.clear()}};
window.IntersectionObserver=class{constructor(f,o={}){this.f=f;this.s=[].concat(o.threshold??0);this.g=parseFloat(o.rootMargin)||0;this.m=new Map;ios.add(this)}observe(e){this.m.set(e,null)}unobserve(e){this.m.delete(e)}disconnect(){this.m.clear()}takeRecords(){return[]}};
const regarde=()=>{for(let k=0;k<4;k++){let q=0;for(const o of ros){const l=[];for(const[e,av]of o.m){const w=e.clientWidth,h=e.clientHeight,c=w+'x'+h;if(c!==av){o.m.set(e,c);if(av!==null||w||h)l.push({target:e,contentRect:{width:w,height:h,x:0,y:0,left:0,top:0,right:w,bottom:h},borderBoxSize:[{inlineSize:e.offsetWidth,blockSize:e.offsetHeight}],contentBoxSize:[{inlineSize:w,blockSize:h}]})}}if(l.length){q=1;try{o.f(l,o)}catch(x){console.error(x)}}}if(!q)break}
 for(const o of ios){const l=[];for(const[e,av]of o.m){const r=e.getBoundingClientRect(),h=Math.max(0,Math.min(r.bottom,innerHeight+o.g)-Math.max(r.top,-o.g)),w=Math.max(0,Math.min(r.right,innerWidth+o.g)-Math.max(r.left,-o.g)),q=r.width*r.height?h*w/(r.width*r.height):0,p=o.s.filter(s=>q>0&&q>=s).length;if(p!==av){o.m.set(e,p);l.push({target:e,isIntersecting:p>0,intersectionRatio:q,boundingClientRect:r})}}if(l.length)try{o.f(l,o)}catch(x){console.error(x)}}};
const anime=()=>{for(const a of document.getAnimations()){if(a.timeline!==document.timeline)continue;let d=anims.get(a);if(!d){if(a.playState==='finished'&&!Number.isFinite(+a.startTime))continue;d={t:T-(a.playState==='paused'?+a.currentTime||0:0)};anims.set(a,d);a.pause()}const c=(T-d.t)*Math.abs(a.playbackRate||1),f=+a.effect?.getComputedTiming().endTime;if(Number.isFinite(f)&&c>=f){a.finish();d.t=-1e12}else a.currentTime=c}};
// une animation posée par un script est tenue dès sa naissance
const an=Element.prototype.animate;Element.prototype.animate=function(...x){const a=an.apply(this,x);a.pause();anims.set(a,{t:T});return a};for(const k of['transitionrun','animationstart'])addEventListener(k,()=>anime(),true);
const canal=new MessageChannel;let res=[];canal.port1.onmessage=()=>{const l=res;res=[];l.forEach(f=>f())};const tache=()=>new Promise(r=>{res.push(r);canal.port2.postMessage(0)});
const trame=()=>new Promise(r=>{let f=false;const x=()=>{if(!f){f=true;r()}};vrai.raf(x);vrai.st(x,60)});
const calme=async()=>{await tache();for(let i=0;attend>0&&i<4000;i++)await new Promise(r=>vrai.st(r,1));await tache()};
// WebGL : l'état est calculé à chaque pas, le dessin ne sert qu'à l'image finale
const differe=()=>{const P=window.Plongee?.prototype;if(!P||P._banc)return;P._banc=P.dessine;P.dessine=function(){sales.add(this)};};
const di=CanvasRenderingContext2D.prototype.drawImage;CanvasRenderingContext2D.prototype.drawImage=function(s,...a){for(const p of sales)if(p.c===s){p._banc();sales.delete(p)}return di.call(this,s,...a)};
const peins=()=>{for(const p of sales)p._banc();sales.clear()};
const pas=async dt=>{T+=dt;const l=[...min].filter(([,m])=>m.t<=T+1e-6).sort((a,b)=>a[1].t-b[1].t||a[1].o-b[1].o);for(const[id,m]of l){if(!min.has(id))continue;if(m.rep)m.t+=m.rep;else min.delete(id);try{m.f(...m.a)}catch(e){console.error(e)}await null}
 const r=[...img];for(const[id,f]of r)if(img.delete(id))try{f(T)}catch(e){console.error(e)}await calme();regarde();anime()};
window.__banc={get t(){return T},get attend(){return attend},vrai,peins,trame,erreurs:[],
 async pret(){await document.fonts.load('400 16px Archivo');await document.fonts.load('400 16px "Martian Mono"');await document.fonts.ready;differe();await trame();await calme();regarde();anime()},
 async avance(ms){differe();await trame();await calme();regarde();anime();const fin=T+ms;while(T<fin-1e-6)await pas(Math.min(PAS,fin-T));await trame();await calme();regarde();anime()},
 async fige(){for(const i of document.images){if(i.loading==='lazy')i.loading='eager'}for(let k=0;k<600&&[...document.images].some(i=>!i.complete);k++)await new Promise(r=>vrai.st(r,5));await calme();anime();peins();await trame();await trame();peins();await trame()}};
addEventListener('error',e=>__banc.erreurs.push(e.message));addEventListener('unhandledrejection',e=>{const m=String(e.reason?.message||e.reason);if(!/AbortError|aborted/.test(m+e.reason?.name))__banc.erreurs.push(m)});
const sd=Element.prototype.scrollTo;Element.prototype.scrollTo=function(a,...b){return sd.call(this,a&&typeof a==='object'?{...a,behavior:'instant'}:a,...b)};const sv=Element.prototype.scrollIntoView;Element.prototype.scrollIntoView=function(a){return sv.call(this,a&&typeof a==='object'?{...a,behavior:'instant'}:a)};
})();
