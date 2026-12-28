/* Le démarrage : l'image fixe du système, puis l'app qui la reprend au même endroit.
   Tout est une fonction du temps : image(t) dessine l'instant t. L'animation, la frise et la superposition lisent donc la même chose. */

/* ---------- Commun aux trois scènes : textes, légende des boutons ---------- */
const dt=(k,o={})=>(window.TEXTES_D[langue()][k]??`[${k}]`).replace(/\{(\w+)\}/g,(m,c)=>o[c]??m);
// Les signes des boutons, dessinés : des formes et des lettres, aucune marque.
const TRAITS={croix:'M6.500 6.500l11 11M17.500 6.500l-11 11',rond:'M12 18.500a6.500 6.500 0 1 0 0-13 6.500 6.500 0 0 0 0 13z',carre:'M6.500 6.500h11v11h-11z',triangle:'M12 5.500l7 12H5z',lignes:'M5 7.500h14M5 12h14M5 16.500h14',cadres:'M4.500 4.500h10v10h-10zM9.500 17.500v2h10v-10h-2',veille:'M12 4v7.500M7.500 6.700a7 7 0 1 0 9 0'};
const signe=n=>`<svg class="lg-s" viewBox="0 0 24 24" aria-hidden="true"><path d="${TRAITS[n]}"/></svg>`;
const BOUTONS={deck:{A:'A',B:'B',X:'X',Y:'Y',L1:'L1',R1:'R1',start:signe('lignes'),select:signe('cadres'),guide:'…'},xbox:{A:'A',B:'B',X:'X',Y:'Y',L1:'LB',R1:'RB',start:signe('lignes'),select:signe('cadres'),guide:signe('veille')},ps:{A:signe('croix'),B:signe('rond'),X:signe('carre'),Y:signe('triangle'),L1:'L1',R1:'R1',start:signe('lignes'),select:'Create',guide:'PS'},switch:{A:'A',B:'B',X:'X',Y:'Y',L1:'L',R1:'R',start:'+',select:'−',guide:signe('veille')},tele:{A:'OK',B:signe2('retour'),start:signe('lignes')},clavier:{A:'↵',B:'x.echap',X:'X',Y:'Y',L1:'[',R1:']',start:'M',select:'C',guide:'V'}};
function signe2(n){return`<svg class="lg-s" viewBox="0 0 24 24" aria-hidden="true"><path d="M14.500 5.500L8 12l6.500 6.500"/></svg>`}
const ROND=/^[ABXY]$/,genre=id=>/dualsense|dualshock|054c|playstation|wireless controller/i.test(id)?'ps':/nintendo|057e|switch|joy-con/i.test(id)?'switch':'xbox';
// l : {type, items:[[bouton, texte, {fin, cle}]]} ; un bouton que l'appareil n'a pas n'est pas annoncé
const glyphe=(type,b)=>{const g=BOUTONS[type]?.[b];if(g===undefined)return'';return[].concat(b==='LR'?[]:g).map(x=>`<kbd class="lg-k ${ROND.test(b)&&type!=='clavier'&&type!=='tele'?'rond':''}">${x.startsWith('x.')?ech(dt(x)):x}</kbd>`).join('')};
const legendeH=l=>`<div class="lg-l" role="group" aria-label="${ech(dt('g.aria'))}">${l.items.map(([b,x,o={}])=>{const g=b==='LR'?glyphe(l.type,'L1')+glyphe(l.type,'R1'):glyphe(l.type,b);return g?`<button type="button" tabindex="-1" class="lg-b ${o.fin?'fin':''} ${o.c||''}" ${o.c==='lg-mt'?'hidden':''} data-a="lg" data-v="${b==='LR'?'R1':b}">${g}<span>${ech(x)}</span></button>`:''}).join('')}</div>`;

{
const sc=$('[data-scene=demarrage]'),E=$('.ecran',sc);E.classList.add('y-ecran');
E.innerHTML='<div class="y-outils"></div><div class="dm-c"><div class="dm-z"></div><aside class="dm-f"></aside></div><div class="dm-r" role="group"></div>';
const O=$('.y-outils',E),Z=$('.dm-z',E),F=$('.dm-f',E),R=$('.dm-r',E);
const PH={x:195,y:200,s:196},LI={x:232,y:250,s:318},TV={x:384,y:322,s:457.6};
// w, h : la surface de l'écran ; f : la place du bloc sur l'image fixe ; v : sa place sur l'accueil
const AP={iphone:{w:390,h:844,sc:'phone',r:44,f:{x:195,y:434,s:150},v:PH},ipad:{w:1280,h:890,sc:'link',r:34,f:{x:640,y:447,s:217},v:LI},android:{w:390,h:866,sc:'phone',r:40,f:{x:195,y:433,s:125},v:PH},appletv:{w:1920,h:1080,sc:'tv',r:0,f:{x:960,y:540,s:440},v:TV},androidtv:{w:1920,h:1080,sc:'tv',r:0,f:{x:960,y:540,s:264},v:TV},lg:{w:1920,h:1080,sc:'tv',r:0,f:TV,v:TV},ordi:{w:1280,h:800,sc:'link',r:12,f:LI,v:LI}};
const UI={phone:'p-ui',link:'l-ui',tv:'t-ui'},CLONE={};
let ap='iphone',dep='normal',vue='film',vit='1',diff=false,decale=false,coupe=.5,j=0,scene=null,frise=[];
// l'accueil validé, tel quel : chaque scène se dessine, on garde son HTML
function clones(){for(const k in UI){const s=$$(`[data-scene=${k}]`).find(x=>x.matches('section'));s.dispatchEvent(new CustomEvent('montre'));CLONE[k]=$('.'+UI[k],s).innerHTML;s.dispatchEvent(new CustomEvent('cache'))}}
const TPS={normal:[-1,0,160,320,480,640],premier:[-1,0,140,280,420,560],titre:[-1,0,240,800,1200,1560,1890],lent:[-1,0,2200,8300,9760,10240]},FIN={normal:640,premier:560,titre:1890,lent:10240};
const bienvenue=()=>`<div class="dm-w"><small>${ech(dt('w.etape'))}</small><h1>${ech(dt('w.titre'))}</h1><p>${ech(dt('w.texte'))}</p><div class="dm-wb"><span class="bt pr"><span>${ech(dt('w.suite'))}</span></span><span class="bt nu"><span>${ech(dt('w.passer'))}</span></span></div><span class="dm-wt"><i class="la"></i><i></i><i></i></span></div>`;
function monteEcran(cible,k){const a=AP[ap],nuit=a.sc==='tv'||sombre(),d=document.createElement('div');d.className=`dm-e dm-${ap} ${dep==='premier'?'neuf':''}`;d.dataset.scene=a.sc;d.inert=true;d.style.cssText=`width:${a.w*k}px;height:${a.h*k}px;border-radius:${a.r*k}px`;
 d.innerHTML=`<div class="ecran ${nuit?'nuit':''}" data-teinte="spectre" style="width:${a.w}px;height:${a.h}px;transform:scale(${k});border-radius:${a.r}px"><div class="dm-fond"><img src="img/jeu.webp" alt=""></div><div class="dm-b"></div><div class="${UI[a.sc]} dm-ui">${dep==='premier'?bienvenue():dep==='titre'?'':CLONE[a.sc]}</div><div class="dm-t"></div></div><i class="dm-rien"></i>`;cible.append(d);
 const B=new Bloc($('.dm-b',d),{nuit,v:{...a.f},etat:'eteint'}),fond=$('.dm-fond',d),ui=$('.dm-ui',d),tx=$('.dm-t',d),q=B.q;if(dep==='titre')B.image('img/jeu.webp');tx.style.cssText=`left:${a.f.x}px;top:${a.f.y+a.f.s*.68}px`;tx.style.setProperty('--u',a.sc==='tv'?1.9:a.sc==='link'?1.15:1);let mt='';
 const texte=h=>{if(h!==mt){mt=h;tx.innerHTML=h}};
 return{el:d,B,image(t0){let x=t0;const S=t0<0,p=(u,v,e=E_SORT)=>e(borne((x-u)/(v-u)));let vie=0,feu=0,m=0,fo=0,u=0,ouv=0,trait=0,tt=0;d.classList.toggle('rien',S&&ap==='ordi');
  if(dep==='lent'){tt=t0>=2000&&t0<9600?borne((t0-2000)/200):0;if(tt){trait=1;feu=CALME.matches?0:(t0-2000)%2400/1800}texte(tt?`<p>${ech(dt(t0<8000?'l.lecture':'l.long'))}</p>${t0<8000?'':`<div><span class="bt"><span>${ech(dt('l.entrer'))}</span></span><span class="bt nu"><span>${ech(dt('l.journal'))}</span></span></div>`}`:'');x=t0-9600}
  if(dep==='premier'){m=p(60,420);u=p(200,560)}
  else if(dep==='titre'){vie=trait=p(0,200);feu=borne((x-90)/1110);tt=p(180,380)*(1-borne((x-1200)/120));ouv=x>1200?E_OUV(borne((x-1200)/690)):0;texte(`<b>${ech(nomT('cap'))}</b><p>${ech(x<700?t('link.connection.steps')[0].text:etapeT(t('link.connection.steps').length-1,'cap'))}</p>`)}
  else if(x>=0||dep!=='lent'){vie=p(0,200);trait=Math.max(trait,vie);if(!tt)feu=p(90,330,E_TRAIT);m=p(200,560);fo=p(240,600);u=p(330,640)}
  const e=vie||trait?'pret':'eteint';if(B.etat!==e)B.mode(e);const b0=nuit?.42:.8;q.pl.style.filter=e==='eteint'?'':`brightness(${mix(b0,1,vie)})`;q.cr.style.opacity=vie;q.vif.style.visibility=vie?'':'hidden';q.sol.style.opacity=vie;q.trait.style.visibility=trait?'visible':'';$('.b-lueur',B.el).style.opacity=e==='eteint'?'':(.12+borne(feu)*.88)*Math.max(vie,tt*.6);
  B.v.feu=borne(feu);B.set({x:mix(a.f.x,a.v.x,m),y:mix(a.f.y,a.v.y,m),s:mix(a.f.s,a.v.s,m),ouv});q.trait.style.opacity=ouv?0:trait;
  fond.style.opacity=fo;ui.style.opacity=u;ui.style.translate=`0px ${(1-u)*10}px`;tx.style.opacity=tt}}}
/* ---------- La scène ---------- */
const outils=()=>rendre(O,yOutils([{k:'ap',nom:dt('o.app'),v:ap,vals:Object.keys(AP).map(k=>[k,dt('o.'+k)])},{k:'dep',nom:dt('o.dep'),v:dep,sel:1,vals:Object.keys(TPS).map(k=>[k,dt('o.'+k)])},{k:'vue',nom:dt('o.vue'),v:vue,vals:[['film',dt('o.film')],['sup',dt('o.sup')]]},
 vue==='film'?{k:'vit',nom:dt('o.vit'),v:vit,vals:[['1',dt('o.v1')],['5',dt('o.v4')]]}:{k:'mode',nom:dt('o.vue'),v:diff?'diff':'coupe',vals:[['coupe',dt('o.coupe')],['diff',dt('o.diff')]]},vue==='film'?{html:`<div class="y-gr"><button type="button" data-a="jouer">${ech(dt('o.jouer'))}</button></div>`}:{html:`<div class="y-gr"><button type="button" role="switch" aria-checked="${decale}" data-a="decale">${ech(dt('o.decale'))}</button></div>`}]));
const fiche=()=>{F.innerHTML=vue==='sup'?`<h2>${ech(dt('s.titre'))}</h2><p>${ech(dt(ap==='ordi'?'s.sans':diff?'s.diff':'s.texte'))}</p>${ap==='ordi'?'':`<p class="d2">${ech(dt('s.cree'))}</p>`}`:`<h2>${ech(dt('o.'+ap))}</h2><p>${ech(dt('b.'+dep))}</p><dl>${['nature','place','taille','regle','puis'].map(k=>`<div><dt>${ech(dt('f.'+k))}</dt><dd>${ech(dt(`f.${ap}.${k}`))}</dd></div>`).join('')}</dl>`};
const dit=x=>x<0?dt('fr.sys'):x>=2000||dep==='lent'&&x?dt('fr.appS',{n:(x/1000).toFixed(1).replace('.',langue()==='fr'?',':'.')}):dt('fr.app',{n:x});
const sousT=x=>x<0?dt(ap==='ordi'?'fr.rien':'fr.fixe'):dep==='titre'?(x>=1560?dt('fr.image'):x>240?dt('fr.attente'):''):'';
function pose(x){scene?.image(x);let k=0;TPS[dep].forEach((v,i)=>{if(v<=x)k=i});[...R.children].forEach((b,i)=>b.setAttribute('aria-current',i===k))}
function cale(){const a=AP[ap],k=Math.min(836/a.w,476/a.h);Z.innerHTML='<div class="dm-p"></div>';const P=$('.dm-p',Z);P.style.cssText=`width:${a.w*k}px;height:${a.h*k}px`;P.className=`dm-p ${a.sc==='tv'?'tv':ap==='ordi'?'fen':'main'}`;
 if(vue==='sup'&&ap!=='ordi'){// une loupe centrée sur le bloc : c'est là qu'un décalage se verrait
  const W=800,H=476,z=290/a.f.s,ox=W/2-a.f.x*z,oy=H/2-a.f.y*z;P.style.cssText=`width:${W}px;height:${H}px`;P.className='dm-p loupe';P.innerHTML='<div class="dm-lp"></div>';const G=$('.dm-lp',P);G.style.cssText=`left:${ox}px;top:${oy}px;width:${a.w*z}px;height:${a.h*z}px`;
  const s1=monteEcran(G,z),s2=monteEcran(G,z);s1.image(-1);s2.image(0);s2.el.classList.add('app');scene=null;P.classList.toggle('diff',diff);s2.el.classList.toggle('dec',decale);
  P.insertAdjacentHTML('beforeend',diff?'':`<i class="dm-cl"></i><span class="dm-et g">${ech(dt('s.sys'))}</span><span class="dm-et d">${ech(dt('s.app'))}</span><button type="button" role="slider" class="dm-m" aria-label="${ech(dt('s.coupe'))}" aria-valuemin="0" aria-valuemax="100"></button>`);const c=$('.dm-m',P),l=$('.dm-cl',P);
  const met=v=>{coupe=borne(v,.04,.96);const d=coupe*(W+H),e=d-ox-oy;s2.el.style.clipPath=`polygon(${e+3999}px -3999px,${e-3999}px 3999px,${e+3999}px 3999px)`;const x=borne(d-H/2,0,W),y=d-x;c.style.translate=`${x-22}px ${borne(y,0,H)-22}px`;l.style.transform=`translate(${d}px,0) rotate(135deg)`;l.style.width=H*1.5+'px';c.setAttribute('aria-valuenow',Math.round(coupe*100))};if(!diff){met(coupe);
   let g=false;const va=e=>{const r=P.getBoundingClientRect(),q=r.width/W;met(((e.clientX-r.left)/q+(e.clientY-r.top)/q)/(W+H))};P.addEventListener('pointerdown',e=>{g=true;P.setPointerCapture(e.pointerId);va(e)});P.addEventListener('pointermove',e=>g&&va(e));for(const n of['pointerup','pointercancel'])P.addEventListener(n,()=>g=false);c.addEventListener('keydown',e=>{const d={ArrowRight:.02,ArrowDown:.02,ArrowLeft:-.02,ArrowUp:-.02}[e.key];if(d){e.preventDefault();met(coupe+d)}})}return}
 scene=monteEcran(P,k);scene.el.setAttribute('role','img');scene.el.setAttribute('aria-label',dt('b.'+dep))}
function bande(){const a=AP[ap],T=TPS[dep],h=a.sc==='phone'?118:94,k=Math.min(h/a.h,172/a.w);R.setAttribute('aria-label',dt('fr.aria'));R.innerHTML=T.map((x,i)=>`<button type="button" data-a="image" data-v="${i}"><span class="dm-v" style="width:${a.w*k}px;height:${a.h*k}px"></span><b>${ech(dit(x))}</b><small>${ech(sousT(x))}</small></button>`).join('');$$('.dm-v',R).forEach((v,i)=>monteEcran(v,k).image(T[i]))}
function monte(jouer=true){j++;outils();fiche();cale();bande();R.hidden=vue==='sup';if(vue==='film')jouer?joue():pose(FIN[dep])}
// le film : l'image fixe le temps que le système lance l'app, puis l'horloge de l'app
function joue(){const m=++j;pose(-1);const t0=performance.now()+750;if(CALME.matches){setTimeout(()=>{if(m===j){pose(FIN[dep]);scene.el.animate({opacity:[.3,1]},{duration:200})}},750);return}
 const pas=n=>{if(m!==j)return;const x=(n-t0)/+vit;if(x>=0)pose(Math.min(x,FIN[dep]));if(x<FIN[dep])requestAnimationFrame(pas)};requestAnimationFrame(pas)}
actions(E,{outil(v){const[k,i]=v.split(':');if(k==='ap')ap=i;if(k==='vue')vue=i;if(k==='vit')vit=i;if(k==='mode')diff=i==='diff';monte();$(`[data-v="${v}"]`,O)?.focus()},jouer(){joue()},decale(){decale=!decale;monte()},image(i){j++;pose(TPS[dep][i])}});
O.addEventListener('change',e=>{if(e.target.dataset.k==='dep'){dep=e.target.value;monte();$('select',O)?.focus()}});
sc.addEventListener('montre',()=>{clones();monte()});
sc.addEventListener('cache',()=>{j++;Z.innerHTML=R.innerHTML='';scene=null});
for(const n of['langue','theme'])document.addEventListener(n,()=>{if(sc.classList.contains('on')){clones();monte(false)}});
}
