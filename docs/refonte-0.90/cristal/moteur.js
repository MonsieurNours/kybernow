/* Cristal : le moteur commun. Le bloc (deux moitiés, un trait, une image dans l'ouverture), les lieux du site, symboles, pictos, sons. */
const $=(s,r=document)=>r.querySelector(s),$$=(s,r=document)=>[...r.querySelectorAll(s)];
const CALME=matchMedia('(prefers-reduced-motion: reduce)');
const attendre=ms=>new Promise(r=>setTimeout(r,ms));
const ech=s=>String(s).replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
const garde=(k,v)=>{try{if(v===undefined)return localStorage.getItem('kn90-'+k);localStorage.setItem('kn90-'+k,v)}catch{return null}};

/* ---------- Géométrie ---------- */
const mul=(a,b)=>{const r=[];for(let i=0;i<3;i++)for(let j=0;j<3;j++)r.push(a[i*3]*b[j]+a[i*3+1]*b[j+3]+a[i*3+2]*b[j+6]);return r};
const inv=m=>{const[a,b,c,d,e,f,g,h,i]=m,A=e*i-f*h,B=f*g-d*i,C=d*h-e*g,D=a*A+b*B+c*C;return[A,c*h-b*i,b*f-c*e,B,a*i-c*g,c*d-a*f,C,b*g-a*h,a*e-b*d].map(v=>v/D)};
// Rectangle w × h vers un quadrilatère
const versQuad=(w,h,[[x0,y0],[x1,y1],[x2,y2],[x3,y3]])=>{const a=x1-x2,b=x3-x2,s=x0-x1+x2-x3,c=y1-y2,d=y3-y2,u=y0-y1+y2-y3,n=a*d-b*c,g=(s*d-b*u)/n,k=(a*u-s*c)/n;
 return[(x1-x0+g*x1)/w,(x3-x0+k*x3)/h,x0,(y1-y0+g*y1)/w,(y3-y0+k*y3)/h,y0,g/w,k/h,1]};
const css3=m=>`matrix3d(${[m[0],m[3],0,m[6],m[1],m[4],0,m[7],0,0,1,0,m[2],m[5],0,m[8]].map(v=>+v.toFixed(7)).join()})`;
const point=(m,x,y)=>{const w=m[6]*x+m[7]*y+m[8];return[(m[0]*x+m[1]*y+m[2])/w,(m[3]*x+m[4]*y+m[5])/w]};
const bez=(a,b,c,d)=>x=>{if(x<=0)return 0;if(x>=1)return 1;let t=x;for(let i=0;i<8;i++){const u=1-t,X=3*u*u*t*a+3*u*t*t*c+t*t*t-x,D=3*u*u*a+6*u*t*(c-a)+3*t*t*(1-c);if(Math.abs(X)<1e-5||!D)break;t-=X/D}return 3*(1-t)*(1-t)*t*b+3*(1-t)*t*t*d+t*t*t};
const COURBES={sortie:[.2,.9,.1,1,320],symetrie:[.6,0,.2,1,420],trait:[.3,0,.5,1,360],ouverture:[.5,.04,.36,1,690]};
const E_SYM=bez(.6,0,.2,1),E_SORT=bez(.2,.9,.1,1),E_TRAIT=bez(.3,0,.5,1),E_OUV=bez(.5,.04,.36,1),E_FERME=bez(.35,0,.2,1);
const mix=(a,b,p)=>a+(b-a)*p,borne=(x,a=0,b=1)=>Math.min(b,Math.max(a,x));

/* ---------- Le bloc ----------
   Un ordinateur : une moitié en plâtre, une moitié en cristal, un trait dans la coupe.
   État = { x, y, s : centre et côté · feu : le trait allumé d'un bout à l'autre (0 à 1) · ouv : l'ouverture (0 fermé, 1 plein écran) · rx, ry : rotation }.
   À l'ouverture, les deux moitiés s'écartent le long de la normale à la coupe ; l'image vit dans la bande entre elles, exactement de la longueur des coupes : les moitiés grandissent avec elle. */
const SIL_G='polygon(1.0% 91.5%,1.0% 11.0%,1.1% 10.1%,1.5% 8.6%,2.0% 7.3%,2.7% 5.9%,4.8% 3.6%,5.8% 2.9%,7.1% 2.3%,8.2% 1.9%,9.7% 1.6%,22.8% 1.4%,60.5% 1.2%,89.7% 1.2%,91.5% 1.4%,92.8% 1.6%,94.1% 1.9%,96.1% 2.6%,96.3% 2.9%,3.3% 96.6%,3.1% 96.5%,2.5% 95.6%,1.9% 94.5%,1.5% 93.4%,1.1% 92.2%)',SIL_D='polygon(96.6% 3.4%,97.6% 5.3%,98.1% 6.6%,98.4% 7.6%,98.8% 9.0%,99.0% 14.3%,99.1% 75.0%,99.1% 89.7%,99.0% 91.1%,98.8% 92.5%,98.0% 94.2%,97.4% 95.2%,95.6% 97.1%,93.8% 98.1%,92.8% 98.3%,87.7% 98.4%,26.9% 98.3%,8.8% 98.1%,5.3% 97.7%,4.2% 97.3%,3.8% 97.0%)';
const R2=Math.SQRT1_2;
class Bloc{
 constructor(scene,o={}){this.sc=scene;this.o=o;this.j=0;this.v={x:0,y:0,s:300,feu:0,ouv:0,rx:0,ry:0,part:1,...o.v};this.teinte=o.teinte||'spectre';this.etat=o.etat||'pret';
  const e=this.el=document.createElement('div');e.className='bloc';e.setAttribute('aria-hidden','true');
  const tr=c=>Array.from({length:6},(_,i)=>`<i class="b-tr" style="clip-path:${c};transform:translateZ(calc(var(--c)*${(-(i+1)*.026).toFixed(3)}))"></i>`).join('');
  e.innerHTML=`<div class="b-sol"><img alt=""></div><div class="b-img"><img alt="" draggable="false"></div><i class="b-bord"></i><i class="b-bord"></i>
  <div class="b-pos"><div class="b-corps"><div class="b-m b-g">${tr(SIL_G)}<i class="b-coupe" style="clip-path:polygon(91.9% 1.200%,95.2% 4.100%,4.600% 95.400%,1.500% 92.200%)"></i><div class="b-f"><img class="b-pl" alt="" draggable="false"><i class="b-lueur" style="clip-path:${SIL_G}"></i></div></div>
  <div class="b-m b-d">${tr(SIL_D)}<i class="b-coupe" style="clip-path:polygon(95.500% 4.600%,98.700% 7.900%,8.200% 98%,4.900% 95.700%)"></i><div class="b-f"><img class="b-off" alt="" draggable="false"><img class="b-cr" alt="" draggable="false"><img class="b-vif" alt="" draggable="false"></div></div><div class="b-trait"><i></i><b></b></div></div></div>`;
  scene.append(e);this.q=Object.fromEntries(['sol','img','pos','corps','g','d','trait','cr','vif','pl','off'].map(k=>[k,$('.b-'+k,e)]));this.bords=$$('.b-bord',e);this.coupes=$$('.b-coupe',e);
  document.addEventListener('theme',()=>this.habille());this.habille();new ResizeObserver(()=>this.taille()).observe(e);this.taille()}
 nuit(){return this.o.nuit||(window.sombre?sombre():true)}
 habille(t){if(t&&t!==this.teinte&&this.q){const a=this.q.cr.cloneNode();a.className='b-cr b-ancien';this.q.vif.after(a);setTimeout(()=>a.remove(),460)}if(t)this.teinte=t;const n=this.nuit()?'nuit':'jour',q=this.q,p=(i,s)=>{if(i.getAttribute('src')!==s)i.src=s};this.el.dataset.teinte=this.teinte;this.el.classList.toggle('nuit',n==='nuit');this.el.classList.toggle('jour',n==='jour');this.el.dataset.etat=this.etat;
  p(q.pl,`img/g-${n}.webp`);p(q.off,`img/d-eteint-${n}.webp`);p(q.cr,`img/d-${this.teinte}-${n}.webp`);p(q.vif,`img/d-${this.teinte}-${n}.webp`);p($('img',q.sol),`img/sol-${this.teinte}.webp`)}
 mode(e,t){this.etat=e;this.habille(t)}
 image(src){const i=$('img',this.q.img);if(i.getAttribute('src')!==src)i.src=src;return i.decode?.().catch(()=>{})}
 taille(){this.W=this.el.clientWidth;this.H=this.el.clientHeight;if(this.W)this.dessine()}
 set(o){Object.assign(this.v,o);this.dessine();return this}
 stop(){this.j++}
 // anime une ou plusieurs valeurs depuis leur valeur du moment ; un nouvel appel reprend la main
 vers(but,ms,e=E_SYM){const j=++this.j,a={};for(const k in but)a[k]=this.v[k];if(ms<=0||CALME.matches&&!('ouv'in but)){this.set(but);return Promise.resolve(true)}
  return new Promise(r=>{let t0;const pas=t=>{if(j!==this.j)return r(false);t0??=t;const p=Math.min(1,(t-t0)/ms),q=e(p);for(const k in but)this.v[k]=mix(a[k],but[k],q);this.dessine();p<1?requestAnimationFrame(pas):r(true)};requestAnimationFrame(pas)})}
 dessine(){const{x,y,s,feu,ouv,rx,ry,part}=this.v,{W,H,q}=this;if(!W)return;const calme=CALME.matches,o=calme?0:ouv,f=o**1.7,va=this.o.fixe?0:o**1.2,cx=mix(x,W/2,va),cy=mix(y,H/2,va);
  const wm=Math.max(...[[0,0],[W,0],[0,H],[W,H]].map(([a,b])=>Math.abs((a-cx)+(b-cy))*R2))+4,lm=Math.max(...[[0,0],[W,0],[0,H],[W,H]].map(([a,b])=>Math.abs((a-cx)-(b-cy))*R2))+4,w=wm*f,k=this.o.fixe?1+.45*f:1+(Math.max(1.45,lm/(s*.659))-1)*f,L=s*.659*k;
  this.c=[cx,cy];this.el.classList.toggle('fini',ouv>=1&&!calme);this.el.classList.toggle('ouvre',ouv>0);
  q.pos.style.cssText=`--c:${s}px;width:${s}px;height:${s}px;transform:translate(${cx-s/2}px,${cy-s/2}px)`;const pl=1-borne(o*6);q.corps.style.transform=`perspective(${s*3.4}px) rotateX(${(rx*pl).toFixed(2)}deg) rotateY(${(ry*pl).toFixed(2)}deg)`;
  const m=w*R2;q.g.style.transform=`translate(${-m}px,${-m}px) scale(${k})`;q.d.style.transform=`translate(${m}px,${m}px) scale(${k})`;
  const t=Math.min(w*.42,s*.042)*R2;this.coupes[0].style.transform=`translate(${t}px,${t}px)`;this.coupes[1].style.transform=`translate(${-t}px,${-t}px)`;const u=t/s*100;this.coupes[0].style.clipPath=`polygon(96.3% 2.9%,3.3% 96.6%,${3.3-u}% ${96.6-u}%,${96.3-u}% ${2.9-u}%)`;this.coupes[1].style.clipPath=`polygon(96.6% 3.4%,3.8% 97%,${3.8+u}% ${97+u}%,${96.6+u}% ${3.4+u}%)`;for(const c of this.coupes)c.style.opacity=o>0?1:0;
  this.el.style.setProperty('--feu',feu.toFixed(3));this.el.style.setProperty('--part',part.toFixed(3));q.trait.style.setProperty('--c',s+'px');q.trait.style.opacity=o>0?0:1;
  q.sol.style.cssText=`left:${x-s*.604}px;top:${y+s*.484}px;width:${s*1.208}px;height:${s*.21}px;--v:${Math.max(0,1-o*5).toFixed(3)}`;
  if(calme){q.img.style.clipPath='none';q.img.style.opacity=ouv;q.pos.style.opacity=1-ouv;return}
  q.img.style.opacity=1;q.pos.style.opacity=1;
  // la bande : direction du trait (1,-1), normale (1,1)
  const P=(a,b)=>`${(cx+(a+b)*R2).toFixed(1)}px ${(cy+(b-a)*R2).toFixed(1)}px`,e=o>0?w+1:0;
  q.img.style.clipPath=ouv>=1?'none':ouv<=0?'polygon(0 0,0 0,0 0)':`polygon(${P(L,-e)},${P(L,e)},${P(-L,e)},${P(-L,-e)})`;$('img',q.img).style.transform=`scale(${1+.14*(1-f)})`;
  this.bords.forEach((b,i)=>{const n=(i?1:-1)*w;b.style.cssText=`width:${2*L}px;transform:translate(${cx-L+n*R2}px,${cy+n*R2}px) rotate(-45deg);opacity:${o>0&&o<1?borne((1-f)*1.6)*.95:0}`})}
 // LE geste. feu : ms pour que le trait traverse ; ouv : ms de l'ouverture
 async ouvrir(src,{feu=360,ouv=690}={}){if(src)this.image(src);this.el.classList.add('actif');if(CALME.matches){this.set({feu:1});return this.vers({ouv:1},220)}
  if(this.v.feu<1&&!await this.vers({feu:1},feu*(1-this.v.feu),E_TRAIT))return false;return this.vers({ouv:1},ouv*(1-this.v.ouv),E_OUV)}
 async fermer(but={},{ouv=640}={}){const a=CALME.matches?200:ouv*Math.max(.3,this.v.ouv);if(!await this.vers({ouv:0},a,E_FERME))return false;this.el.classList.remove('actif');return this.vers({feu:0,...but},360,E_SORT)}
 // le bloc suit le pointeur, doucement
 suit(el,amp=9){let b=[0,0],on=false;const pas=()=>{const v=this.v;v.rx+=(b[0]-v.rx)*.12;v.ry+=(b[1]-v.ry)*.12;this.el.style.setProperty('--lx',(50+v.ry*4).toFixed(1)+'%');this.el.style.setProperty('--ly',(50-v.rx*4).toFixed(1)+'%');if(!this.v.ouv)this.dessine();if(Math.abs(b[0]-v.rx)+Math.abs(b[1]-v.ry)>.02)requestAnimationFrame(pas);else on=false};
  this.tourne=(rx,ry)=>{b=[rx,ry];if(CALME.matches){return}if(!on){on=true;requestAnimationFrame(pas)}};
  el.addEventListener('pointermove',e=>{if(e.pointerType==='touch'||this.v.ouv||!this.c)return;const r=this.el.getBoundingClientRect(),z=r.width/this.W;this.tourne(borne(-(e.clientY-r.top-this.v.y*z)/r.height*1.5,-1,1)*amp*.7,borne((e.clientX-r.left-this.v.x*z)/r.width*1.5,-1,1)*amp)});el.addEventListener('pointerleave',()=>this.tourne(0,0));return this}
}
// Le bloc vivant : la dernière image derrière lui et dans son cristal. Même interface que Bloc ; sans WebGL 2, il reste le Bloc en images.
class BlocVif extends Bloc{
 constructor(scene,o={}){super(scene,o);this.vif=true;this.naît()}
 naît(){if(this.P||!this.W||!window.Plongee||this.non)return;let P;try{P=new Plongee(this.el,{teinte:this.teinte,jour:!this.nuit(),muet:true,vie:this.etat==='eteint'?0:1,voile:this.o.voile??1})}catch(e){console.warn(e);this.non=true;return}
  if(P.sans){this.non=true;P.detruire();return}this.P=P;P.pret.then(()=>P.image(this.src||'img/jeu.webp')).then(()=>{this.el.classList.add('vif');this.dessine()}).catch(()=>{this.non=true;this.el.classList.remove('vif')})}
 taille(){super.taille();if(this.vif)this.naît()}
 // l'état d'avant s'efface pendant que le nouveau vient
 fondu(ms=420){const P=this.P;if(!P||!P.ok||!this.W||CALME.matches||!this.el.classList.contains('vif'))return;P.dessine();const c=document.createElement('canvas');c.width=P.c.width/2|0;c.height=P.c.height/2|0;c.getContext('2d').drawImage(P.c,0,0,c.width,c.height);c.className='plongee la ancien';P.c.after(c);c.animate([{opacity:1},{opacity:0}],{duration:ms,easing:'ease-out',fill:'forwards'}).onfinish=()=>c.remove()}
 image(src){super.image(src);if(src===this.src)return this.prete;this.src=src;const P=this.P;if(!P)return;return this.prete=(async()=>{await P.pret;const i=new Image;i.src=src;await i.decode().catch(()=>{});if(this.src!==src)return;this.fondu();await P.image(i)})()}
 habille(t){super.habille(t);const P=this.P;if(P){P.teinte(this.teinte);P.jour=!this.nuit();P.demande()}}
 mode(e,t){super.mode(e,t);const P=this.P;if(!P)return;const a=P.v.vie,b=e==='eteint'?0:1;if(a===b)return;const t0=performance.now(),j=this.jv=(this.jv||0)+1,pas=n=>{if(j!==this.jv)return;const p=borne((n-t0)/(CALME.matches?1:700));P.v.vie=mix(a,b,E_SORT(p));P.demande();p<1&&requestAnimationFrame(pas)};requestAnimationFrame(pas)}
 dessine(){super.dessine();const P=this.P;if(!P||!this.W)return;const v=this.v,c=CALME.matches,o=c?0:v.ouv;P.pv=[v.ry/9,-v.rx/9];Object.assign(P.v,{x:v.x/this.W,y:v.y/this.H,s:v.s*.965/this.H,feu:v.feu,ouv:o});P.dessine()}
}
// le même bloc, en petit
const petit=(teinte,etat='pret',c='')=>`<i class="pb ${etat==='eteint'?'eteint':teinte} ${c}" aria-hidden="true"></i>`;

/* ---------- Les lieux (site) : une maison, un studio, coupés de la même façon. Repère 1672 × 941. ---------- */
const PIECES=['bureau','chambre','cuisine','salon'];
const MURS={bureau:[[520,150],[1190,120],[880,392],[880,430],[720,478],[520,478]],chambre:[[1190,120],[1262,70],[1262,425],[1166,470],[880,430],[880,392]],cuisine:[[520,482],[830,440],[944,460],[944,642],[812,690],[736,722],[655,786],[500,760]],salon:[[944,460],[1166,482],[1262,440],[1262,705],[1010,890],[655,786],[736,722],[812,690],[944,642]]};
const masque=(p,n)=>`url("data:image/svg+xml,${encodeURIComponent(`<svg xmlns='http://www.w3.org/2000/svg' viewBox='440 16 836 920' preserveAspectRatio='none'><filter id='f' x='-10%' y='-10%' width='120%' height='120%'><feGaussianBlur stdDeviation='${n}'/></filter><g filter='url(#f)' fill='#fff'>${p.map(q=>`<polygon points='${q.map(a=>a.join()).join(' ')}'/>`).join('')}</g></svg>`)}")`;
const LIEUX={maison:{image:'img/jeu.webp',ecrans:{ordi:{q:[[687.9,225.1],[801.3,238.8],[800.5,313.8],[686.6,298]],w:1280,h:800,p:'bureau'},tele:{q:[[998.8,529.1],[1132.7,554.3],[1131.5,650.6],[997.9,622.9]],w:1280,h:720,p:'salon'},tab:{q:[[685,611.4],[728.3,600],[743.3,634.3],[701.9,646.4]],w:1000,h:720,p:'cuisine'},tel:{q:[[1090.5,369],[1108.1,371.5],[1098,385.6],[1078.5,383.3]],w:500,h:720,p:'chambre'}}},
 studio:{image:'img/pro.webp',ecrans:{ordi:{q:[[686,250.8],[793.8,256.5],[793,324.3],[685.5,315.5]],w:1280,h:760,p:'bureau'},tele:{q:[[977.1,534.3],[1142.9,553.6],[1141.8,660.7],[977.1,639.3]],w:1280,h:760,p:'salon'},tab:{q:[[655,655.5],[728,641.5],[755.5,674.5],[686,691.3]],w:1100,h:720,p:'cuisine'},tel:{q:[[1056.7,258],[1130,261.5],[1130,312.6],[1056.7,308.8]],w:1200,h:800,p:'chambre'}}}};
class Lieu{
 constructor(el,nom){this.el=el;this.j=0;this.nom='';el.classList.add('lieu');this.L={};this.c={x:860,y:475,l:1500,ox:.5,oy:.5};document.addEventListener('theme',()=>this.habille());new ResizeObserver(()=>this.taille()).observe(el);this.change(nom)}
 change(nom){if(nom===this.nom)return;this.nom=nom;const d=LIEUX[nom],im=(k,c,m)=>`<img alt="" draggable="false" data-k="${k}" class="${c}"${m?` style="-webkit-mask-image:${m.replace(/"/g,'&quot;')};mask-image:${m.replace(/"/g,'&quot;')}"`:''}>`;
  this.el.innerHTML=`<div class="plan">${im('-0','base')}${im('','struct')}${PIECES.map(p=>im('','piece p-'+p,masque([MURS[p]],3))).join('')}</div>`+Object.entries(d.ecrans).map(([k,e])=>`<div class="ecr" data-e="${k}" style="width:${e.w}px;height:${e.h}px"><img src="${d.image}" alt="" draggable="false"></div>`).join('');
  this.plan=$('.plan',this.el);this.ecr=Object.fromEntries($$('.ecr',this.el).map(e=>[e.dataset.e,e]));this.E=d.ecrans;this.habille();this.lumiere(this.L);if(this.V)this.voir(this.V);this.applique()}
 habille(){if(!this.nom)return;const n=!window.sombre||sombre();this.el.classList.toggle('nuit',n);for(const i of $$('.plan img',this.el)){const s=`img/${this.nom}-${n?'nuit':'jour'}${i.dataset.k}.webp`;if(i.getAttribute('src')!==s)i.src=s}}
 taille(){const w=this.el.clientWidth,h=this.el.clientHeight;if(!w||(w===this.W&&h===this.H))return;this.W=w;this.H=h;this.suite?.()||this.applique()}
 norme(v){return{x:v.x,y:v.y,l:v.l||v.h*this.W/this.H,ox:v.ox??.5,oy:v.oy??.5}}
 matrice(c){const s=this.W/c.l;return[s,0,this.W*c.ox-c.x*s,0,s,this.H*c.oy-c.y*s,0,0,1]}
 poser(c){this.c=c;this.plein=null;this.applique()}
 applique(M){if(!this.W||!this.plan)return;M||=this.matrice(this.c);this.M=M;this.plan.style.transform=M[6]||M[7]?css3(M):`matrix(${M[0]},${M[3]},${M[1]},${M[4]},${M[2]},${M[5]})`;for(const k in this.ecr){const e=this.E[k];this.ecr[k].style.transform=css3(mul(M,versQuad(e.w,e.h,e.q)))}}
 lumiere(o){Object.assign(this.L,o);let n=0;for(const p of PIECES){const v=this.L[p]||0;n=Math.max(n,v);const e=$('.p-'+p,this.el);if(e)e.style.opacity=v}$('.struct',this.el).style.opacity=(this.L.murs??n*.42)}
 voir(o){this.V={...this.V,...o};for(const k in o){const e=this.ecr[k];e.classList.toggle('noir',o[k]==='noir');e.classList.toggle('jeu',o[k]==='jeu')}}
 image(k){this.voir(Object.fromEntries(Object.keys(this.ecr).map(e=>[e,e===k?'jeu':'noir'])))}
 // p = 1 : l'écran k remplit la vue ; p = 0 : la caméra est en c
 mener(k,c,p){const d=this.E[k].q.map(([x,y])=>point(this.matrice(c),x,y)),f=[[0,0],[this.W,0],[this.W,this.H],[0,this.H]],r=this.W/Math.max(1,d[1][0]-d[0][0]),q=r>1.02?(r**p-1)/(r-1):p,co=d.map((a,i)=>[mix(a[0],f[i][0],q),mix(a[1],f[i][1],q)]);this.c=c;this.applique(mul(versQuad(1,1,co),inv(versQuad(1,1,this.E[k].q))))}
}

/* ---------- Symbole : mêmes contours, facettes tirées du cristal ---------- */
const S_MG='M7 0L42.275 0A1.2 1.2 0 0 1 43.123 2.049L2.049 43.123A1.2 1.2 0 0 1 0 42.275L0 7A7 7 0 0 1 7 0Z',S_BD='M48 5.725L48 41A7 7 0 0 1 41 48L5.725 48A1.2 1.2 0 0 1 4.877 45.951L45.951 4.877A1.2 1.2 0 0 1 48 5.725Z';
const facettes=(k,t)=>FACETTES[k][t].map(([d,c])=>`<path d="${d}" fill="${c}" stroke="${c}" stroke-width=".15"/>`).join('');
const plat=(d)=>`<path class="s-pla" d="${d}"/>`;
// n : link, station, share, admin ; t : spectre, glacier
const symbole=(n='link',t='spectre',c='')=>`<svg class="sym ${c}" viewBox="-1 -1 50 50" aria-hidden="true">${n==='station'||n==='share'?facettes('h',t):plat(S_MG)}${n==='link'||n==='share'?facettes('b',t):plat(S_BD)}<path class="s-gaine" d="M3.5 44.5L44.5 3.5"/><path class="s-coeur" d="M3.5 44.5L44.5 3.5"/></svg>`;
// Logo d'un produit : le symbole dit la moitié, l'étiquette au coin coupé dit le nom (logos signés de brand/v2/logo). n vide : KyberNow seul.
const logo=(n='link',t='spectre',c='')=>`<span class="logo ${c}" role="img" aria-label="KyberNow${n&&n!=='kybernow'?' '+n[0].toUpperCase()+n.slice(1):''}">${symbole(n&&n!=='kybernow'?n:'share',t)}<span aria-hidden="true"><b>KyberNow</b>${n&&n!=='kybernow'?`<em>${n}</em>`:''}</span></span>`;
const marque=(n='link',t='spectre',nom='KyberNow')=>`<span class="marque">${symbole(n,t)}<b>${nom}</b></span>`;

const FACETTES={"h":{"spectre":[["M15.52 -0.0L12.5 15.07L13.17 15.94L27.47 10.13L36.72 -0.0Z","#8171ff"],["M-0.0 7.0L-0.0 14.03L12.5 15.07L15.52 -0.0L7.0 -0.0L6.22 0.04L5.44 0.18L4.69 0.39L3.96 0.69L3.28 1.07L2.64 1.53L2.05 2.05L1.53 2.64L1.07 3.28L0.69 3.96L0.39 4.69L0.18 5.44L0.04 6.22Z","#9384ff"],["M11.08 24.11L14.74 28.71L17.05 28.12L29.72 15.46L27.47 10.13L13.17 15.94Z","#6653f5"],["M-0.0 35.26L-0.0 42.27L0.05 42.62L0.2 42.94L0.44 43.2L0.74 43.38L1.08 43.47L1.43 43.45L1.77 43.33L2.05 43.12L5.81 39.36L14.74 28.71L11.08 24.11L4.53 26.8Z","#6551f3"],["M13.17 15.94L12.5 15.07L-0.0 14.03L-0.0 22.15L4.53 26.8L11.08 24.11Z","#7f6fff"],["M42.27 -0.0L36.72 -0.0L27.47 10.13L29.72 15.46L43.12 2.05L43.33 1.77L43.45 1.43L43.47 1.08L43.38 0.74L43.2 0.44L42.94 0.2L42.62 0.05Z","#6451f3"],["M-0.0 35.26L4.53 26.8L-0.0 22.15Z","#7c6bff"],["M14.74 28.71L5.81 39.36L17.05 28.12Z","#482fcb"]],"glacier":[["M15.52 -0.0L12.5 15.07L13.17 15.94L27.47 10.13L36.72 -0.0Z","#3eadd3"],["M-0.0 7.0L-0.0 14.03L12.5 15.07L15.52 -0.0L7.0 -0.0L6.22 0.04L5.44 0.18L4.69 0.39L3.96 0.69L3.28 1.07L2.64 1.53L2.05 2.05L1.53 2.64L1.07 3.28L0.69 3.96L0.39 4.69L0.18 5.44L0.04 6.22Z","#5abcdd"],["M11.08 24.11L14.74 28.71L17.05 28.12L29.72 15.46L27.47 10.13L13.17 15.94Z","#1b91bb"],["M-0.0 35.26L-0.0 42.27L0.05 42.62L0.2 42.94L0.44 43.2L0.74 43.38L1.08 43.47L1.43 43.45L1.77 43.33L2.05 43.12L5.81 39.36L14.74 28.71L11.08 24.11L4.53 26.8Z","#1b8fb9"],["M13.17 15.94L12.5 15.07L-0.0 14.03L-0.0 22.15L4.53 26.8L11.08 24.11Z","#3babd2"],["M42.27 -0.0L36.72 -0.0L27.47 10.13L29.72 15.46L43.12 2.05L43.33 1.77L43.45 1.43L43.47 1.08L43.38 0.74L43.2 0.44L42.94 0.2L42.62 0.05Z","#1b8fb8"],["M-0.0 35.26L4.53 26.8L-0.0 22.15Z","#35a8d0"],["M14.74 28.71L5.81 39.36L17.05 28.12Z","#0f6484"]]},"b":{"spectre":[["M16.61 36.88L9.14 48.0L33.5 48.0L38.81 39.89L37.0 35.05L35.24 31.79L29.1 28.66Z","#6653f6"],["M48.0 26.99L48.0 7.22L35.24 31.79L37.0 35.05L40.11 37.52Z","#6450f2"],["M48.0 6.35L43.58 7.25L34.12 16.71L29.1 28.66L35.24 31.79L48.0 7.22Z","#7361ff"],["M48.0 26.99L40.11 37.52L40.0 40.41L44.91 46.8L45.36 46.47L45.95 45.95L46.47 45.36L46.93 44.72L47.31 44.04L47.61 43.31L47.82 42.56L47.96 41.78L48.0 41.0Z","#5b46e6"],["M29.1 28.66L34.12 16.71L13.94 36.89L16.61 36.88Z","#9f92ff"],["M44.91 46.8L40.0 40.41L38.81 39.89L33.5 48.0L41.0 48.0L41.78 47.96L42.56 47.82L43.31 47.61L44.04 47.31L44.72 46.93Z","#5a44e4"],["M16.61 36.88L13.94 36.89L4.88 45.95L4.67 46.23L4.55 46.57L4.53 46.92L4.62 47.26L4.8 47.56L5.06 47.8L5.38 47.95L5.73 48.0L9.14 48.0Z","#8878ff"],["M40.11 37.52L37.0 35.05L38.81 39.89L40.0 40.41Z","#624eef"],["M46.23 4.67L45.95 4.88L43.58 7.25L48.0 6.35L48.0 5.73L47.95 5.38L47.8 5.06L47.56 4.8L47.26 4.62L46.92 4.53L46.57 4.55Z","#7664ff"]],"glacier":[["M16.61 36.88L9.14 48.0L33.5 48.0L38.81 39.89L37.0 35.05L35.24 31.79L29.1 28.66Z","#1b92bc"],["M48.0 26.99L48.0 7.22L35.24 31.79L37.0 35.05L40.11 37.52Z","#1a8eb7"],["M48.0 6.35L43.58 7.25L34.12 16.71L29.1 28.66L35.24 31.79L48.0 7.22Z","#27a1cb"],["M48.0 26.99L40.11 37.52L40.0 40.41L44.91 46.8L45.36 46.47L45.95 45.95L46.47 45.36L46.93 44.72L47.31 44.04L47.61 43.31L47.82 42.56L47.96 41.78L48.0 41.0Z","#1781a7"],["M29.1 28.66L34.12 16.71L13.94 36.89L16.61 36.88Z","#6ec6e4"],["M44.91 46.8L40.0 40.41L38.81 39.89L33.5 48.0L41.0 48.0L41.78 47.96L42.56 47.82L43.31 47.61L44.04 47.31L44.72 46.93Z","#167fa5"],["M16.61 36.88L13.94 36.89L4.88 45.95L4.67 46.23L4.55 46.57L4.53 46.92L4.62 47.26L4.8 47.56L5.06 47.8L5.38 47.95L5.73 48.0L9.14 48.0Z","#49b3d7"],["M40.11 37.52L37.0 35.05L38.81 39.89L40.0 40.41Z","#1a8bb3"],["M46.23 4.67L45.95 4.88L43.58 7.25L48.0 6.35L48.0 5.73L47.95 5.38L47.8 5.06L47.56 4.8L47.26 4.62L46.92 4.53L46.57 4.55Z","#2ba3cd"]]}};

/* ---------- Pictos : 24 × 24, trait de 1,6, bouts droits, un biais quand il y a un sens ---------- */
const P={
 displays:'M3 4.5h18v11.5H3zM9 20h6M12 16v4M14.5 7.5l-5 5.5',ecran:'M3 4.5h18v11.5H3zM9 20h6M12 16v4',sound:'M4 9.5h3.5L12 5.5v13l-4.500-4H4zM15.500 9a4 4 0 0 1 0 6M18 6.500a7.500 7.500 0 0 1 0 11',power:'M19.500 14A8 8 0 1 1 10 4.500a6.300 6.300 0 0 0 9.500 9.500z',
 apps:'M4 4h7v7H4zM13.500 4h6.500v7h-6.500zM4 13.500h7V20H4zM20 13.500L13.500 20',guests:'M9 11.500a3.200 3.200 0 1 0 0-6.400 3.200 3.200 0 0 0 0 6.400zM3.500 19.500v-1.500a4 4 0 0 1 4-4h3a4 4 0 0 1 4 4v1.500M15.500 5.400a3.200 3.200 0 0 1 0 5.900M17.500 14.300a4 4 0 0 1 3 3.900v1.300',
 lend:'M8 15.800a3.900 3.900 0 1 0 0-7.800 3.900 3.900 0 0 0 0 7.800zM11.900 12H21v4M17 12v3',recordings:'M3 6.500h12.500v11H3zM15.500 10.500L21 7.500v9l-5.500-3',update:'M19.500 12a7.500 7.500 0 1 1-2.300-5.400M19.500 3.500v4h-4',
 home:'M3.500 11L16 4.500 20.500 8v12h-17zM9 20v-6h5v6',access:'M8 15.800a3.900 3.900 0 1 0 0-7.800 3.900 3.900 0 0 0 0 7.800zM11.900 12H21v4M17 12v3',network:'M4 4h6v5H4zM14 15h6v5h-6zM4 15h6v5H4zM7 9v6M10 17.500h4',security:'M12 3.500l7.500 2.800v5.200c0 4.300-3 7.300-7.500 9-4.500-1.700-7.500-4.700-7.500-9V6.300zM15.500 8.500l-7 7',help:'M14.500 4.200a4.800 4.800 0 0 0-5 6.600L3.800 16.500l3.700 3.700 5.700-5.700a4.800 4.800 0 0 0 6.600-5l-3 3-3-.7-.7-3z',
 devices:'M3 5h13v9H3zM6.500 18H12M18 9h3.500v10H18z',accounts:'M12 11.500a3.700 3.700 0 1 0 0-7.400 3.700 3.700 0 0 0 0 7.400zM5 20v-1.500a4 4 0 0 1 4-4h6a4 4 0 0 1 4 4V20',teams:'M4 20V9.500L12 4l8 5.500V20zM9 20v-4h6v4M9 11.500h1M14 11.500h1',sso:'M4 12h11M11.500 8.500L15 12l-3.500 3.500M13 4h7v16h-7',version:'M4 8.500L12 4l8 4.500v7L12 20l-8-4.500zM4 8.500l8 4.500 8-4.500M12 13v7',
 tv:'M2.500 5h19v11.500h-19zM7 20l2-3.500M17 20l-2-3.500',tablet:'M4 5h16v14H4zM18 11.500v1',phone:'M7.500 3h9v18h-9zM11 18.500h2',laptop:'M5 5.500h14v10H5zM2.500 19h19l-2.500-3.500H5z',pad:'M7.500 7h9a5 5 0 0 1 4.500 6l-1 4a2 2 0 0 1-3.500.7L14.500 15h-5l-2 2.700A2 2 0 0 1 4 17l-1-4a5 5 0 0 1 4.500-6zM8.500 9.500v3M7 11h3M15.500 11h.5',
 plus:'M12 5v14M5 12h14',code:'M4 6h4.500v5H4zM15.500 6H20v5h-4.500zM4 13.500h4.500v5H4zM9.700 6h4.500v5H9.700zM9.700 13.500h4.500v5H9.700zM15.500 13.500H20v5h-4.500z',reglages:'M4 7.500h9M17 7.500h3M15 5.500v4M4 16.500h3M11 16.500h9M9 14.500v4',ok:'M5 12.500l4.500 4.500L19 7',non:'M6 6l12 12M18 6L6 18',suite:'M9.500 5.500L16 12l-6.500 6.500',bas:'M5.500 9.500L12 16l6.500-6.500',retour:'M14.500 5.500L8 12l6.500 6.500',fleche:'M5 12h13.500M12.500 6l6 6-6 6',biais:'M6 18L18 6M9 6h9v9',
 lire:'M8 5.500v13l10.500-6.500z',scan:'M4 8.500V4h4.500M15.500 4H20v4.500M20 15.500V20h-4.500M8.500 20H4v-4.500M7.500 12h9',route:'M3 18.500c5 0 4-6 9-6s4-6 9-6M3 21h18',horloge:'M12 20a8 8 0 1 0 0-16 8 8 0 0 0 0 16zM12 7.500V12l3 2.500',telecharger:'M12 4v11M7 10.500l5 5 5-5M4.500 20h15',corbeille:'M4.500 7h15M9 7V4.500h6V7M6.500 7l1 13h9l1-13',stylet:'M4.500 19.500l1.200-4.700L16 4.500l3.500 3.500L9.200 18.300zM13.500 7l3.500 3.500',micro:'M9.500 4h5v9h-5zM6 11v1a6 6 0 0 0 12 0v-1M12 18v3',texte:'M4.500 6.500V5h12v1.500M10.500 5v13M8.500 18h4M15 12.500v-1.500h6v1.500M18 11v7M16.700 18h2.600',cadenas:'M5.500 10.500h13V20h-13zM8.500 10.500V8a3.500 3.500 0 0 1 7 0v2.500M12 14v2.500',menu:'M4 7.500h16M4 16.500h16',pi:'M4 7h16v10H4zM8 10h4v4H8zM15.500 10h1.500M15.500 13.500h1.500M7 7V5M10 7V5M13 7V5',navigateur:'M3 5h18v14H3zM3 9h18M6 7h.5M8.500 7h.5',disque:'M4 6h16v12H4zM7.500 14.500h4M16 14.500h.5',carnet:'M6 4h13v16H6zM9.500 8.500h6M9.500 12h6'
};
const picto=(n,c='')=>`<svg class="pic ${c}" viewBox="0 0 24 24" aria-hidden="true"><path d="${P[n]||P.plus}"/></svg>`;
const voyant=e=>`<i class="voyant ${e}" aria-hidden="true"></i>`;

/* ---------- Composants ---------- */
const choix=(nom,vals,i,a,c='')=>`<div class="choix ${c}" role="radiogroup" aria-label="${ech(nom)}">${vals.map((v,k)=>`<button type="button" role="radio" aria-checked="${k===i}" tabindex="${k===i?0:-1}" data-a="${a}" data-v="${k}">${ech(v)}</button>`).join('')}</div>`;
const inter=(nom,on,a,c='',v='')=>`<button type="button" class="inter ${c}" role="switch" aria-checked="${on}" aria-label="${ech(nom)}" data-a="${a}" data-v="${v}"><i></i></button>`;
const bt=(txt,a,c='',p='',v='')=>`<button type="button" class="bt ${c}" data-a="${a}" data-v="${v}">${p?picto(p):''}<span>${ech(txt)}</span></button>`;
// rend un fragment sans perdre le focus
const FOC='button,a[href],input,[tabindex="0"]';
function rendre(el,html){const a=document.activeElement,i=el.contains(a)?$$(FOC,el).indexOf(a):-1,s=$$('[data-defile]',el).map(e=>e.scrollTop);el.innerHTML=html;$$('[data-defile]',el).forEach((e,k)=>{if(s[k])e.scrollTop=s[k]});if(i>=0)$$(FOC,el)[i]?.focus({preventScroll:true})}
// clics délégués : data-a = action, data-v = valeur
function actions(el,A){el.addEventListener('click',e=>{const b=e.target.closest('[data-a]');if(!b||!el.contains(b)||b.disabled)return;const f=A[b.dataset.a];if(f){if(b.tagName==='A')e.preventDefault();f(b.dataset.v,b,e)}})}
// flèches dans les groupes de choix
document.addEventListener('keydown',e=>{const g=e.target.closest?.('[role=radiogroup]');if(!g||g.dataset.libre!==undefined)return;const d={ArrowRight:1,ArrowDown:1,ArrowLeft:-1,ArrowUp:-1}[e.key];if(!d)return;e.preventDefault();e.stopPropagation();const b=$$('[role=radio]',g),i=(b.indexOf(document.activeElement)+d+b.length)%b.length,p=g.parentNode,n=$$('[role=radiogroup]',p).indexOf(g);b[i].focus();b[i].click();const g2=g.isConnected?g:$$('[role=radiogroup]',p)[n];if(g2)$$('[role=radio]',g2)[i]?.focus()});

/* ---------- Sons : le passage est enregistré, les autres sont faits de petits chocs de matière ---------- */
let AC;const muet=()=>{try{return localStorage.getItem('kn90-son')!=='1'}catch{return true}};
function bruit(n,force){if(!force&&muet())return;
 try{AC??=new AudioContext();AC.resume();const T=AC.currentTime+.02,G=AC.createGain();G.gain.value=.5;G.connect(AC.destination);
 const ton=(f,t,d,v,f2,type='sine')=>{const o=AC.createOscillator(),g=AC.createGain();o.type=type;o.frequency.setValueAtTime(f,T+t);if(f2)o.frequency.exponentialRampToValueAtTime(f2,T+t+d);g.gain.setValueAtTime(0,T+t);g.gain.linearRampToValueAtTime(v,T+t+.006);g.gain.exponentialRampToValueAtTime(.0001,T+t+d);o.connect(g).connect(G);o.start(T+t);o.stop(T+t+d+.02)};
 const choc=(f,q,t,d,v)=>{const b=AC.createBuffer(1,AC.sampleRate*d,AC.sampleRate),c=b.getChannelData(0);for(let i=0;i<c.length;i++)c[i]=(Math.random()*2-1)*(1-i/c.length)**4;const s=AC.createBufferSource(),w=AC.createBiquadFilter(),g=AC.createGain();s.buffer=b;w.type='bandpass';w.frequency.value=f;w.Q.value=q;g.gain.value=v;s.connect(w).connect(g).connect(G);s.start(T+t)};
 ({pass(){ton(988,0,.9,.1);ton(1319,.05,1.1,.12);ton(1976,.1,1.3,.05);choc(5200,9,0,.05,.9)},back(){ton(392,0,.5,.18,262);ton(196,.09,.6,.16)},knock(){for(const t of[0,.17]){choc(420,3,t,.09,2.4);ton(168,t,.12,.42,120)}},key(){choc(2600,6,0,.05,1.6);choc(3400,8,.07,.05,1.3);ton(880,.13,.35,.1)},notch(){choc(1500,5,0,.035,1.6);ton(300,0,.04,.12)},lamp(){choc(1900,4,0,.03,1.6);ton(440,.05,.7,.11);ton(660,.12,.7,.07)},clap(){choc(1100,1.2,0,.12,2.6);choc(700,2,.012,.08,1.6)},snag(){ton(132,0,.14,.32,104,'triangle');ton(118,.15,.22,.3,88,'triangle')}})[n]?.()}catch{}}
const tuiles=c=>`<span class="code" aria-label="${ech(c)}">${[...c].map(x=>/\s/.test(x)?'<i class="esp"></i>':`<i aria-hidden="true">${x}</i>`).join('')}</span>`;
