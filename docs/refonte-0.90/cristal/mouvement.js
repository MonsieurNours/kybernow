/* Mouvement commun. Un menu naît de la commande qui l'ouvre : un front de lumière à 45°, parallèle à la couture du symbole,
   traverse la surface et révèle chaque élément à son passage. Il se referme plus vite, par le même chemin, et s'interrompt sans à-coup.
     Mouv.ouvre(el,{depuis,co,items})  révèle el depuis la commande `depuis` ; co = côté du coin coupé (px)
     Mouv.ferme(el,{vers})             → Promise ; el n'est ni caché ni retiré, à l'appelant de le faire
     Mouv.passe(el,rendre,{sens})      change le contenu : l'ancien part, la surface prend sa nouvelle taille, le neuf entre (1 = plus loin, -1 = retour)
     Mouv.deplie(el,ouvert)            déplie ou replie en hauteur
     Mouv.repere(groupe,el)            fait glisser le repère de sélection sous el
     Mouv.cascade(items,{sens})        fait entrer une liste seule
   CHOIX : les réglages qui passent d'une scène à l'autre (menu de session, titres…). */
(()=>{
const CALME=matchMedia('(prefers-reduced-motion:reduce)'),SORTIE='cubic-bezier(.2,.9,.1,1)',SYM='cubic-bezier(.6,0,.2,1)',vifs=new WeakMap;
try{CSS.registerProperty({name:'--m-d',syntax:'<length>',inherits:true,initialValue:'0px'})}catch{}
const st=document.createElement('style');
st.textContent=`.m-front{position:absolute;inset:0;overflow:clip;pointer-events:none;z-index:9;border-radius:inherit}
.m-front::before{content:'';position:absolute;left:0;top:0;width:3200px;height:2px;margin:-1px 0 0 -1600px;background:var(--trait,#F4F1FF);box-shadow:0 0 10px 1px var(--gaine,#6D5BFF),0 0 34px 4px color-mix(in srgb,var(--gaine,#6D5BFF) 45%,transparent)}
.m-front.h::before{transform:translate(calc(var(--m-d)/2 - 1px),calc(var(--m-d)/2 - 1px)) rotate(-45deg)}
.m-front.b::before{left:100%;top:100%;transform:translate(calc(var(--m-d)/-2 + 1px),calc(var(--m-d)/-2 + 1px)) rotate(-45deg)}
.m-fantome{position:absolute;inset:0;pointer-events:none;overflow:clip}
.m-groupe{position:relative;isolation:isolate}.m-repere{position:absolute;z-index:-1;left:0;top:0;pointer-events:none;border-radius:inherit}`;
document.head.append(st);
const visible=e=>e&&e.getClientRects().length>0;
const stop=el=>{const v=vifs.get(el);if(!v)return null;const d=parseFloat(getComputedStyle(el).getPropertyValue('--m-d'))||0;v.a.forEach(a=>a.cancel());v.f?.remove();el.style.clipPath=v.clip;vifs.delete(el);return{d,bas:v.bas}};
const items=(el,s)=>[...(typeof s==='string'?el.querySelectorAll(s):s||el.children)].filter(e=>visible(e)&&!e.matches('.m-front,.m-repere,.m-fantome')).slice(0,40);
// D'où part le front : la commande est au-dessus ou à gauche → du haut gauche ; en dessous ou à droite → du bas droit. La coupe garde toujours la pente du symbole.
function origine(el,de){if(!de)return{bas:false,d0:44};const a=el.getBoundingClientRect(),b=de.getBoundingClientRect?de.getBoundingClientRect():de,k=a.width/el.offsetWidth||1,W=el.offsetWidth,H=el.offsetHeight;
 const x=Math.max(0,Math.min(W,((b.left+b.right)/2-a.left)/k)),y=Math.max(0,Math.min(H,((b.top+b.bottom)/2-a.top)/k)),p=(x+y)/(W+H);return{bas:p>.5,d0:Math.max(36,(p>.5?W+H-x-y:x+y)*.55)}}
const coupe=(bas,co)=>bas?`polygon(100% calc(100% - ${co}px),100% calc(100% - var(--m-d)),calc(100% - var(--m-d)) 100%,calc(100% - ${co}px) 100%)`:`polygon(0 0,var(--m-d) 0,0 var(--m-d))`;
const fin=(el,anims,apres)=>Promise.all(anims.map(a=>a.finished)).then(apres,()=>{});
function ouvre(el,o={}){const av=stop(el),W=el.offsetWidth,H=el.offsetHeight,co=o.co??0;if(!W)return Promise.resolve();
 if(CALME.matches){const a=el.animate({opacity:[0,1]},{duration:120});return a.finished.catch(()=>{})}
 const g=origine(el,o.depuis),bas=av?av.bas:g.bas,d0=av?av.d:g.d0,d1=W+H-(bas?0:co),ms=o.ms||Math.min(420,250+(W+H)*.11),f=document.createElement('i'),clip=el.style.clipPath;
 f.className='m-front '+(bas?'b':'h');f.setAttribute('aria-hidden','true');el.append(f);el.style.clipPath=coupe(bas,co);
 const a=[el.animate({'--m-d':[d0+'px',d1+'px']},{duration:ms,easing:SORTIE,fill:'both'}),f.animate({opacity:[1,1,0]},{duration:ms,fill:'both'})];
 const s=bas?-1:1,R=el.getBoundingClientRect(),k=R.width/W||1;
 if(!av)for(const e of items(el,o.items)){const r=e.getBoundingClientRect(),x=(r.left-R.left)/k,y=(r.top-R.top)/k,p=(bas?W+H-x-y-(r.width+r.height)/k:x+y)/(W+H);
  a.push(e.animate({opacity:[0,1],translate:[`${-7*s}px ${-7*s}px`,'0px 0px']},{duration:260,delay:Math.max(0,p)*ms*.42,easing:SORTIE,fill:'backwards'}))}
 const v={a,f,bas,clip};vifs.set(el,v);return fin(el,a,()=>{if(vifs.get(el)===v)stop(el)})}
function ferme(el,o={}){const av=stop(el),W=el.offsetWidth,H=el.offsetHeight;if(!W)return Promise.resolve();
 if(CALME.matches)return el.animate({opacity:[1,0]},{duration:90,fill:'forwards'}).finished.then(a=>{setTimeout(()=>a.cancel(),40)},()=>{});
 const g=origine(el,o.vers),bas=av?av.bas:g.bas,co=o.co??0,clip=el.style.clipPath;el.style.clipPath=coupe(bas,co);
 const a=[el.animate({'--m-d':[(av?av.d:W+H-(bas?0:co))+'px',g.d0*.6+'px']},{duration:170,easing:SYM,fill:'both'}),el.animate({opacity:[1,1,0]},{duration:170,fill:'both'})],v={a,bas,clip};vifs.set(el,v);
 return fin(el,a,()=>{requestAnimationFrame(()=>requestAnimationFrame(()=>{if(vifs.get(el)===v)stop(el)}))})}
function cascade(l,o={}){if(CALME.matches)return;const s=o.sens??1,x=o.dx??14;[...l].filter(visible).slice(0,24).forEach((e,i)=>e.animate({opacity:[0,1],translate:[`${x*s}px 0px`,'0px 0px']},{duration:240,delay:(o.delai||0)+Math.min(i*22,220),easing:SORTIE,fill:'backwards'}))}
function passe(el,rendre,o={}){if(CALME.matches){rendre();return}stop(el);const s=o.sens??1,h0=el.offsetHeight,w0=el.offsetWidth,g=document.createElement('div');
 g.className='m-fantome';g.inert=true;g.setAttribute('aria-hidden','true');for(const n of el.childNodes)g.append(n.cloneNode(true));g.querySelectorAll('[id]').forEach(n=>n.removeAttribute('id'));
 rendre();const h1=el.offsetHeight,w1=el.offsetWidth,av=items(el,o.items);el.append(g);
 g.animate({opacity:[1,0],translate:['0px 0px',`${-18*s}px 0px`]},{duration:90,easing:'linear',fill:'forwards'}).finished.then(()=>g.remove(),()=>g.remove());
 if(Math.abs(h1-h0)>1||Math.abs(w1-w0)>1)el.animate({height:[h0+'px',h1+'px'],width:[w0+'px',w1+'px']},{duration:260,easing:SORTIE});
 cascade(av,{sens:s,delai:12,dx:10})}
function deplie(el,ouvert){const cours=el._mdep,de=el.hidden?0:el.offsetHeight;if(cours){el._mdep=null;cours.cancel()}if(ouvert)el.hidden=false;const h=el.offsetHeight,d0=cours?de:ouvert?0:h;if(CALME.matches){el.hidden=!ouvert;return Promise.resolve()}
 const o0=h?d0/h:0,a=el._mdep=el.animate({height:[d0+'px',(ouvert?h:0)+'px'],opacity:[o0,ouvert?1:0],overflow:['clip','clip']},{duration:ouvert?260:170,easing:ouvert?SORTIE:SYM});if(ouvert&&!cours)cascade(el.children,{dx:0,delai:40});
 return a.finished.then(()=>{if(el._mdep===a)el._mdep=null;if(!ouvert)el.hidden=true},()=>{})}
function repere(gr,el){gr.classList.add('m-groupe');let r=gr.querySelector(':scope>.m-repere');const neuf=!r;if(neuf){r=document.createElement('i');r.className='m-repere';r.setAttribute('aria-hidden','true');gr.prepend(r)}
 const de=r._p,p=[el.offsetLeft,el.offsetTop,el.offsetWidth,el.offsetHeight];r._p=p;Object.assign(r.style,{width:p[2]+'px',height:p[3]+'px',translate:`${p[0]}px ${p[1]}px`});
 if(!neuf&&de&&!CALME.matches&&de.some((v,i)=>v!==p[i]))r.animate({translate:[`${de[0]}px ${de[1]}px`,`${p[0]}px ${p[1]}px`],width:[de[2]+'px',p[2]+'px'],height:[de[3]+'px',p[3]+'px']},{duration:240,easing:SORTIE})}
window.Mouv={ouvre,ferme,passe,deplie,repere,cascade,get calme(){return CALME.matches}};
const C={};window.CHOIX={lis:(k,d)=>{try{const v=localStorage.getItem('kn090.'+k);return v===null?(C[k]??d):JSON.parse(v)}catch{return C[k]??d}},pose(k,v){C[k]=v;try{localStorage.setItem('kn090.'+k,JSON.stringify(v))}catch{}dispatchEvent(new CustomEvent('choix',{detail:{k,v}}))}};
})();
