/* Le site : on descend dans la dernière image de l'ordinateur, puis on recule, et cette image est sur l'écran de la photo. */
{
const sc=$('[data-scene=site]'),X=k=>t('site.'+k),e_=k=>ech(X(k)),Q=k=>t('p.site.'+k),q_=k=>ech(Q(k)),N=k=>t('v2.'+k),n_=k=>ech(N(k));
const lien=(txt,h='#site',a='')=>`<a class="lien" href="${h}" ${a}><span>${ech(txt)}</span>${picto('fleche')}</a>`;
const photo=(n,alt,w,h,t='100vw',c='')=>`<img class="${c}" src="img/${n}.webp" srcset="img/${n}-800.webp 800w,img/${n}.webp ${w}w" sizes="${t}" width="${w}" height="${h}" alt="${ech(alt)}" loading="lazy" decoding="async">`;
// En clair, la photo du dessin est relevée dans les ombres : prise le soir, elle faisait un trou noir dans la page.
sc.innerHTML='<svg width="0" height="0" style="position:absolute" aria-hidden="true"><filter id="s-soir" color-interpolation-filters="sRGB"><feComponentTransfer>'+['R','G','B'].map(c=>`<feFunc${c} type="gamma" amplitude=".95" exponent=".55" offset=".05"/>`).join('')+'</feComponentTransfer><feColorMatrix type="saturate" values=".9"/></filter></svg><div class="s-haut"></div><div class="s-visite"><div class="s-fixe"><div class="s-photo nuit"></div><div class="s-scene"></div></div><div class="s-vis"></div></div><div class="s-suite"></div>';
const H=$('.s-haut',sc),V=$('.s-vis',sc),Z=$('.s-suite',sc),FX=$('.s-fixe',sc),W=$('.s-visite',sc);
let pro=garde('mode')==='pro',ouvert=false,item=2,places=[1,0,0,0];
const M=()=>pro?'pro':'jeu',src=()=>pro?'img/pro2.webp':'img/jeu.webp',mobile=()=>innerWidth<900;
const B=new BlocVif($('.s-scene',sc),{teinte:pro?'glacier':'spectre',voile:.85}).suit(sc,8);
const D={
 windows:'<path class="s-c" d="M4 14h50v34H4zM24 48h10v8h10v4H14v-4h10zM62 20h20v40H62z"/><path class="s-l" d="M8 18h42v26H8z"/><path class="s-n" d="M66 25h12v3H66zM66 31h12v3H66z"/><path class="s-so" d="M66 50h5v5h-5z"/>',
 mac:'<path class="s-c" d="M10 16h60v38H10zM2 54h76v6H2z"/><path class="s-l" d="M14 20h52v31H14z"/>',
 linux:'<path class="s-c" d="M6 14h48v34H6zM25 48h10v8h10v4H15v-4h10zM60 34h24v26H60z"/><path class="s-l" d="M10 18h40v26H10z"/><path class="s-n" d="M64 38h16v12H64z"/><path class="s-so" d="M64 53h4v3h-4z"/>',
 appletv:'<path class="s-c" d="M2 8h72v44H2zM14 52h6l-3 8h-5zM56 52h6l2 8h-5z"/><path class="s-l" d="M5 11h66v38H5z"/><path class="s-n" d="M78 53h16v7H78z"/>',
 lg:'<path class="s-c" d="M2 6h84v48H2zM36 54h16v3h12v3H24v-3h12z"/><path class="s-l" d="M4 8h80v44H4z"/>',
 android:'<path class="s-c" d="M10 10h26v50H10zM44 26h46v29H44zM54 55h26v5H54z"/><path class="s-l" d="M13 16h20v38H13zM47 29h40v23H47z"/>',
 ios:'<path class="s-c" d="M6 16h22v44H6zM36 14h56v46H36z"/><path class="s-l" d="M9 20h16v36H9zM41 19h46v36H41z"/><path class="s-n" d="M14 17.500h6v2h-6z"/>',
 pi:'<path class="s-c" d="M10 36h52v24H10z"/><path class="s-n" d="M15 41h12v9H15zM31 41h9v9h-9z"/><path class="s-so" d="M46 42h5v5h-5z"/><path class="s-t" d="M66 48h22M88 40v16"/>',
 browser:'<path class="s-c" d="M4 10h80v50H4z"/><path class="s-l" d="M8 22h72v34H8z"/><path class="s-n" d="M9 14h4v4H9zM16 14h4v4h-4zM26 14h46v4H26z"/>',
 deck:'<path class="s-c" d="M2 28h88v28H2z"/><path class="s-l" d="M20 31h52v22H20z"/><path class="s-n" d="M7 34h7v7H7zM78 34h7v7h-7z"/><path class="s-t" d="M46 60v0"/>'
};
const objet=k=>`<svg class="s-obj" viewBox="0 0 96 60" aria-hidden="true">${D[k]||D.mac}</svg>`;


Object.assign(P,{oeil:'M2.500 12C5 7.500 8.300 5.500 12 5.500s7 2 9.500 6.500c-2.500 4.500-5.800 6.500-9.500 6.500S5 16.500 2.500 12zM12 14.800a2.800 2.800 0 1 0 0-5.600 2.800 2.800 0 0 0 0 5.600z',clavier:'M2.500 6.500h19v11h-19zM6 10h1.500M10 10h1.500M14 10h1.500M17.500 10H18M7.500 14h9'});
/* ---- la photo : son écran, relevé au pixel dans une image de 1600 × 900 ; ce qui passe devant ; le cadrage au repos ---- */
const PH={jeu:{f:'scene-salon',q:[[886.6,129.2],[1523.8,80.2],[1521.5,468.3],[886.6,451]],devant:[884,376,100,80],bord:1566,serre:[405,880]},
 pro:{f:'scene-montage',q:[[583.1,228],[838.9,290.9],[847.4,553.4],[600.7,624.8]],bord:1525,serre:[560,900]}};
class Photo{
 constructor(el){this.el=el;el.innerHTML='<div class="ph-fond"></div><div class="ph-plan"><img class="ph-im" alt="" width="1600" height="900" draggable="false"><img class="ph-ecr" alt="" width="1920" height="1080" draggable="false"><img class="ph-dv" alt="" draggable="false"></div><div class="s-dt"></div>';for(const k of['im','ecr','dv'])this[k]=$('.ph-'+k,el);this.dt=$('.s-dt',el)}
 change(){const d=this.d=PH[M()],v=N('scene.'+M());this.im.srcset=`img/${d.f}-800.webp 800w,img/${d.f}.webp 1600w`;this.im.sizes='(max-width:899px) 160vw,100vw';this.im.src=`img/${d.f}.webp`;this.im.alt=v.alt;if(this.ecr.getAttribute('src')!==src())this.ecr.src=src();
  this.dv.hidden=!d.devant;if(d.devant){const[x,y,w,h]=d.devant;this.dv.src=`img/${d.f}-devant.webp`;this.dv.style.cssText=`left:${x}px;top:${y}px;width:${w}px;height:${h}px`}
  this.ecr.style.transform=css3(versQuad(1920,1080,d.q));rendre(this.dt,`<h2>${ech(v.title)}</h2><p>${ech(v.text)}</p>`)}
 // le cadrage au repos : sous l'en-tête, l'écran entier ; sur un téléphone debout, les deux personnes et la télé, avec le texte dessous, l'ensemble posé un peu au-dessus du milieu
 repos(){const W=this.W=FX.clientWidth,Hh=this.H=FX.clientHeight,m=mobile()&&W<Hh,[x,l]=this.d.serre;FX.classList.toggle('debout',m);const dt=m?this.dt.offsetHeight:0,s=m?Math.min(W/l,(Hh-64-dt-44)/900):Math.max(W/1600,(Hh-64)/900),y=m?64+Math.max(0,Hh-64-900*s-dt-22)*.3:64;
  this.dt.style.top=m?y+900*s+22+'px':'';return[s,0,m?borne(W/2-(x+l/2)*s,W-1600*s,0):borne(W-this.d.bord*s,W-1600*s,0),0,s,y,0,0,1]}
 // p = 1 : l'écran de la photo recouvre la fenêtre, comme l'image à la fin de la plongée ; p = 0 : la photo est en place
 pose(p){const R=this.repos(),W=this.W,H=this.H,k=Math.max(W/1920,H/1080),a=(W-1920*k)/2,b=(H-1080*k)/2,f=[[a,b],[W-a,b],[W-a,H-b],[a,H-b]],d=this.d.q.map(([x,y])=>point(R,x,y)),r=1920*k/(d[1][0]-d[0][0]),q=r>1.02?(r**p-1)/(r-1):p;
  const T=p<=0?R:mul(versQuad(1,1,d.map((c,i)=>[mix(c[0],f[i][0],q),mix(c[1],f[i][1],q)])),inv(versQuad(1,1,this.d.q)));$('.ph-plan',this.el).style.transform=css3(T);
  this.ecr.style.opacity=borne(p*9);this.dv.style.opacity=p>0?1:0;this.dv.style.setProperty('--e',(borne((.96-p)/.3)*170-30).toFixed(1)+'%')}
}
const F=new Photo($('.s-photo',sc));

/* ---- morceaux de page ---- */
function haut(){const l=[['play','jouer'],['work','travailler'],['share','s-partager'],...(pro?[]:[['technology','s-latence']]),['guide','guide']];
 rendre(H,`<a class="s-saut" href="#site" data-a="va" data-v="s-usage">${e_('nav.skip')}</a><header class="s-tete ${ouvert?'ouvert':''}"><a href="#site" data-a="va" data-v="s-hero" class="s-marque" aria-label="${e_('nav.home')}">${logo('',pro?'glacier':'spectre')}<em>${e_('nav.beta')}</em></a>
 <button type="button" class="bt nu s-menu" data-a="menu" aria-expanded="${ouvert}" aria-label="${ech(X(ouvert?'nav.closeMenu':'nav.openMenu'))}">${picto(ouvert?'non':'menu')}</button>
 <nav>${l.map(([k,h])=>`<a href="#site" data-a="${h==='guide'?'ailleurs':h==='jouer'||h==='travailler'?'usage':'va'}" data-v="${h==='guide'?'guide:accueil':h}">${e_('nav.'+k)}</a>`).join('')}<span></span><button type="button" data-a="langue">${e_('nav.language')}</button><a href="#relay">${e_('nav.account')}</a><a class="bt" href="#site" data-a="va" data-v="s-telecharger">${e_('nav.download')}</a></nav></header>`)}
function visite(){sc.dataset.teinte=pro?'glacier':'spectre';rendre(V,`<section class="s-hero" id="s-hero"><div class="s-ht"><h1>${ech(pro?Q('work.title'):X('hero.title'))}</h1><p class="s-lead">${ech(pro?Q('work.lead'):X('hero.lead'))}</p>
 <div class="s-voies" role="radiogroup" aria-label="${q_('choix')}">${[['play',0,'spectre'],['work',1,'glacier']].map(([k,v,te])=>`<button type="button" role="radio" aria-checked="${!!v===pro}" tabindex="${!!v===pro?0:-1}" data-a="mode" data-v="${v}">${petit(te)}<b>${e_('hero.'+k)}</b></button>`).join('')}</div>
 <div class="s-prend"><a class="bt pr gr" href="#site" data-a="va" data-v="s-telecharger">${picto('telecharger')}<span>${e_('hero.download')}</span></a><p>${e_('hero.note')}</p></div></div><p class="sr">${q_(pro?'work.alt':'playAlt')}</p></section>`);F.change()}
const situations=()=>{const v=N('situ.'+M()),[a,b]=v.items;return`<section class="s-situ" id="s-usage"><h2>${ech(v.title)}</h2>
 <figure class="un">${photo('photo-'+a.id,a.alt,1536,1024,'(max-width:899px) 100vw,68vw')}<figcaption><h3>${ech(a.title)}</h3><p>${ech(a.text)}</p></figcaption></figure>
 <figure class="deux">${photo('photo-'+b.id,b.alt,1536,1024,'(max-width:899px) 86vw,50vw')}<figcaption><h3>${ech(b.title)}</h3><p>${ech(b.text)}</p></figcaption></figure></section>`};
const usageJ=()=>`<section class="s-prets"><h2>${n_('reglages')}</h2><dl>${X('play.features').map(x=>`<div><dt>${ech(x.title)}</dt><dd>${ech(x.text)}</dd></div>`).join('')}</dl></section>
 <section class="s-latence" id="s-latence"><p class="s-ms"><strong>${ech(X('play.latency.value').replace(/\s?ms/,''))}<small>ms</small></strong><i aria-hidden="true"></i></p><div class="s-lt"><h2>${e_('play.latency.title')}</h2><div><p>${e_('play.latency.text')}</p><p class="d2">${e_('play.latency.detail')}</p>${lien(X('play.latency.link'),'#guide','data-a="ailleurs" data-v="guide:tech"')}</div></div></section>`;
const usageP=()=>{const w=X('work.features');return`<section class="s-outils"><header><h2>${n_('outils')}</h2></header><div class="s-deux"><article><div class="s-net" aria-hidden="true"><b>${ech(w[0].title)}</b><b>${ech(w[0].title)}</b></div><h3>${ech(w[0].title)}</h3><p>${ech(w[0].text)}</p></article><article><canvas class="s-stylo" width="640" height="260" aria-hidden="true"></canvas><h3>${ech(w[2].title)}</h3><p>${ech(w[2].text)}</p></article>
 ${[1,3].map(i=>`<article class="court">${picto(i===1?'displays':'micro')}<div><h3>${ech(w[i].title)}</h3><p>${ech(w[i].text)}</p></div></article>`).join('')}</div></section>
 <section class="s-prets"><h2>${n_('usages.title')}</h2><dl>${Q('usages.items').map(x=>`<div><dt>${ech(x.title)}<small>${ech(x.who)}</small></dt><dd>${ech(x.id==='jeu'?N('usages.jeu'):x.text)}</dd></div>`).join('')}</dl></section>`};
const ligne=()=>{const te=pro?'glacier':'spectre';return`<section class="s-ligne" id="s-ligne"><header><h2>${n_('ligne.title')}</h2><p>${n_('ligne.text')}</p></header><ul>${[['station','installer'],['link','link'],['share','relay'],['admin','admin']].map(([k,h])=>`<li><a href="#${h}">${logo(k,te)}<p>${n_('ligne.items.'+k)}</p>${picto('fleche')}</a></li>`).join('')}</ul></section>`};
// les invités : en Jouer, une manette par place ; en Travailler, chacun regarde, et une seule personne a la main
const invites=()=>`<div class="s-salle ${M()}" role="group" aria-label="${n_('partage.'+M()+'.places')}">${pro?places.map((p,i)=>`<button type="button" data-a="place" data-v="${i}" class="e${p}">${picto(p===2?'clavier':p?'oeil':'plus')}<span>${n_('partage.pro.'+['libre','regarde','main'][p])}</span></button>`).join(''):places.map((p,i)=>`<button type="button" data-a="place" data-v="${i}" aria-pressed="${!!p}" aria-label="${ech(N('partage.jeu.place').replace('{n}',i+1))}">${picto(p?'pad':'plus')}</button>`).join('')}</div>`;
function partage(){const s=pro?N('partage.pro'):X('share');return`<section class="s-partage" id="s-partager"><figure>${pro?photo('photo-reunion',N('partage.pro.alt'),1536,1024):photo('photo-amis',N('partage.jeu.alt'),1600,900)}</figure><header><h2>${ech(s.title)}</h2><p>${ech(s.text)}</p></header><div class="s-duo">
 <article>${invites()}<h3>${ech(s.together.title)}</h3><p>${ech(s.together.text)}</p></article>
 <article><div class="s-jour" aria-hidden="true">${Array.from({length:24},(_,i)=>`<i class="${i>=14&&i<18?'la':''}"></i>`).join('')}<span class="mono">14 h</span><span class="mono">18 h</span></div><h3>${ech(s.lend.title)}</h3><p>${ech(s.lend.text)}</p><p class="d2">${ech(s.note)}</p></article></div>
 <div class="s-code"><a class="bt gr" href="#relay">${picto('code')}<span>${e_('share.join')}</span></a>${lien(X('share.link'),'#guide','data-a="ailleurs" data-v="guide:share"')}</div></section>`}
function suite(){const dv=X('devices'),tr=X('trust.items'),f=X('footer.columns'),te=pro?'glacier':'spectre';
 rendre(Z,`${situations()}${pro?usageP():usageJ()}${partage()}${ligne()}
 <section class="s-app"><header><h2>${e_('devices.title')}</h2><p>${e_('devices.text')}</p></header><div class="s-biblio">${['computer','device'].map(k=>`<div class="${k}"><h3>${ech(dv[k].title)}</h3><p class="d2">${ech(dv[k].text)}</p><ul>${dv[k].items.map(o=>`<li>${objet(k==='device'&&o.id==='linux'?'deck':k==='device'&&o.id==='windows'?'mac':o.id)}<span><b>${ech(o.name)}</b><small class="d2">${ech(o.detail)}</small></span></li>`).join('')}</ul></div>`).join('')}</div></section>
 <section class="s-pas" id="s-installer"><header><h2>${e_('how.title')}</h2></header><ol>${X('how.steps').map((x,i)=>`<li>${symbole(['station','link','share'][i],te)}<h3>${ech(x.title)}</h3><p>${ech(x.text)}</p></li>`).join('')}</ol>${lien(X('how.link'),'#guide','data-a="ailleurs" data-v="guide:accueil"')}</section>
 <section class="s-conf"><div><h2>${e_('trust.title')}</h2><p class="s-gros2">${e_('trust.text')}</p><div class="s-items">${tr.map((x,i)=>`<div class="s-item ${i===item?'la':''}"><button type="button" data-a="item" data-v="${i}" aria-expanded="${i===item}">${picto(['cadenas','ecran','route','navigateur','accounts','carnet'][i])}<b>${ech(x.title)}</b>${picto('bas')}</button><div ${i===item?'':'hidden'}><p>${ech(x.text)}</p></div></div>`).join('')}</div><div class="s-ll">${lien(X('trust.source'))}${lien(X('trust.privacy'),'#relais2','data-a="ailleurs" data-v="relais2:pages:conf"')}</div></div><div class="s-plan2">${plan(item)}</div></section>
 <section class="s-beta"><div><h2>${e_('beta.title')}</h2><p class="s-gros2">${e_('beta.text')}</p><p class="d2">${e_('beta.price')}</p></div><div><h3>${e_('beta.newTitle')}</h3><ul>${X('beta.news').map(x=>`<li>${ech(x)}</li>`).join('')}</ul><div class="s-ll">${lien(X('beta.notes'))}${lien(X('beta.discord'))}</div></div></section>
 <section class="s-tel" id="s-telecharger"><h2>${e_('download.title')}</h2><div class="s-bloc">${[['station','gauche'],['link','droite']].map(([k,m],i)=>`<article class="${k}"><img src="img/m-${m}-${te}.webp" alt="" width="480" height="480" loading="lazy"><div><h3>${logo(k,te)}</h3><p>${e_('download.'+k+'.text')}</p><a class="bt gr ${i?'':'pr'}" href="#${k==='station'?'installer':'link'}">${picto('telecharger')}<span>${e_('download.'+k+'.button')}</span></a><p class="s-pf d2">${e_('download.'+k+'.platform')}</p><a class="lien" href="#guide" data-a="ailleurs" data-v="guide:dl"><span>${e_('download.'+k+'.others')}</span></a></div></article>`).join('')}</div><p class="d2">${e_('download.browser')}</p></section>
 <footer class="s-pied"><div class="s-pm">${logo('',te)}<p>${e_('footer.tagline')}</p></div>${Object.values(f).map(c=>`<div><h3>${ech(c.title)}</h3><ul>${Object.entries(c).filter(([k])=>k!=='title').map(([k,v])=>{const g={share:'share',download:'dl',guide:'accueil',technology:'tech'}[k];return`<li><a href="#site" ${g?`data-a="ailleurs" data-v="guide:${g}"`:/play|work/.test(k)?`data-a="usage" data-v="${k==='work'?'travailler':'jouer'}"`:''}>${ech(v)}</a></li>`}).join('')}</ul></div>`).join('')}<div class="s-leg"><p>${e_('footer.maker')}</p><p>${e_('footer.sony')}</p><p><a href="#site">${e_('footer.legal')}</a><a href="#site" data-a="ailleurs" data-v="relais2:pages:conf">${e_('footer.privacy')}</a></p></div></footer>`);stylo()}
// Le chemin de l'image : l'ordinateur, l'appareil, et le relais quand on est loin. Repère 640 × 460.
function plan(i){const te=pro?'glacier':'spectre',L=k=>N('plan.'+k),loin=i===2||i===3,cpt=i===4,chez=i===5,A=loin||cpt?[500,330]:[330,330],R=chez?[330,130]:[500,130];
 const sym=(x,y,s,n)=>`<g transform="translate(${x-s/2} ${y-s/2}) scale(${s/48})">${symbole(n,te).replace(/^<svg[^>]*>|<\/svg>$/g,'')}</g>`,mot=(x,y,m)=>`<text x="${x}" y="${y}" text-anchor="middle">${ech(m)}</text>`,cad=(x,y)=>`<g transform="translate(${x-11} ${y-13})"><path class="pl-k" d="M-5 -4h32v34h-32z"/><path class="pl-kc" d="M0 11h22v15H0z"/><path class="pl-kk" d="M5 11V7a6 6 0 0 1 12 0v4"/></g>`;
 const ch={0:[[130,230],[230,330],A],1:[[130,230],[230,330],A],2:[[130,230],[230,130],R,A],3:[[130,230],[230,130],R,A],4:[],5:[[130,230],[230,130],R,[560,130],[560,300]]}[i];
 return`<svg viewBox="0 0 640 460" role="img" aria-label="${ech(L('label'))}"><path class="pl-z" d="M20 40H${chez||!loin&&!cpt?430:264}V${430}H20z"/><text class="pl-zt" x="38" y="72">${ech(L('reseau'))}</text>
 ${ch.length?`<path class="pl-c" d="M${ch.map(p=>p.join(' ')).join('L')}"/>`:`<path class="pl-c fin" d="M500 130L130 230M500 130L500 330"/>`}
 ${sym(130,230,104,'station')}${mot(130,i<2?162:318,L('vous'))}
 ${loin||chez||cpt?`<g><path class="pl-r" d="M${R[0]-34} ${R[1]-34}h68v68h-68z"/>${cpt?`<g class="pl-ic" transform="translate(${R[0]-26} ${R[1]-26}) scale(2.17)"><path d="${P.accounts}"/></g>`:`<g class="pl-ic" transform="translate(${R[0]-26} ${R[1]-26}) scale(2.17)"><path d="${P.route}"/></g>`}</g>${mot(R[0],R[1]-50,L(cpt?'compte':chez?'relaisV':'relais'))}`:''}
 ${chez?'':(i===3?`<path class="pl-e" d="M${A[0]-62} ${A[1]-42}h124v84h-124z"/><path class="pl-t" d="M${A[0]-62} ${A[1]-24}h124M${A[0]-52} ${A[1]-33}h5M${A[0]-42} ${A[1]-33}h5"/>`:`<path class="pl-e" d="M${A[0]-62} ${A[1]-40}h124v72h-124z"/><path class="pl-t" d="M${A[0]-24} ${A[1]+42}h48"/>`)+mot(A[0],A[1]+72,L(i===3?'nav':'app'))}
 ${chez?`<path class="pl-e" d="M530 300h60v96h-60z"/>${mot(560,424,L('app'))}`:''}
 ${i===0?cad(208,308):loin?cad(208,152)+cad(500,232):''}</svg>`}

/* ---- le stylet ---- */
function stylo(){const c=$('.s-stylo',Z);if(!c)return;const g=c.getContext('2d'),LA=c.width,HA=c.height,coul=()=>getComputedStyle(c).color;let p=null;
 const trait=(x,y,r)=>{g.strokeStyle=coul();g.lineCap='round';g.lineWidth=r;g.beginPath();g.moveTo(p.x,p.y);g.lineTo(x,y);g.stroke();p={x,y,r}};
 g.clearRect(0,0,LA,HA);p={x:40,y:HA*.7};for(let i=1;i<=150;i++){const u=i/150;trait(40+u*(LA-90),HA*.52+Math.sin(u*9.500)*58*(1-u*.45),1.500+13*Math.abs(Math.sin(u*4.750))**1.600)}p=null;
 const pos=e=>{const r=c.getBoundingClientRect();return[(e.clientX-r.left)*LA/r.width,(e.clientY-r.top)*HA/r.height]};
 c.onpointerdown=e=>{if(e.pointerType==='touch')return;c.setPointerCapture(e.pointerId);const[x,y]=pos(e);p={x,y,r:3}};c.onpointermove=e=>{if(!p)return;const[x,y]=pos(e),d=Math.hypot(x-p.x,y-p.y),v=e.pointerType==='pen'?1+e.pressure*16:Math.max(1.500,12-d*.5);trait(x,y,(p.r||3)*.75+v*.25)};c.onpointerup=c.onpointercancel=()=>p=null}


/* ---- le défilement : le trait, la plongée, puis la photo ---- */
const place=()=>{const w=B.W,h=B.H;return mobile()?{x:w/2,y:h-Math.min(w*.62,h*.34)*.56-62,s:Math.min(w*.62,h*.34)}:{x:w*.735,y:h*.5,s:Math.min(w*.38,h*.6)}};
let raf=0,etape='';
function defile(){raf=0;if(!sc.classList.contains('on')||!B.W||!F.d)return;const h=innerHeight,y=scrollY-W.offsetTop,c=CALME.matches,feu=borne((y-h*.05)/(h*.32)),o=borne((y-h*.32)/(h*.95)),r=borne((y-h*1.36)/(h*1.15)),dans=y>h*1.31,pl=!dans||c&&y<h*1.5;
 if(!B.j2)B.set({...place(),feu,ouv:c?+(o>.5):o});B.el.style.opacity=dans?0:1;F.el.style.visibility=dans?'visible':'hidden';
 const ht=$('.s-hero',V);if(ht){const v=borne(1.35-y/(h*.26));ht.style.opacity=v;ht.inert=v<.05}
 if(dans)F.pose(c?0:1-E_SYM(r));const n=!dans?'bloc':(c||r>.8)?'photo':'recul';if(n!==etape){etape=n;FX.dataset.etape=n;F.dt.inert=n!=='photo'}}
const demande=()=>{raf||=requestAnimationFrame(defile)};
addEventListener('scroll',demande,{passive:true});addEventListener('resize',()=>requestAnimationFrame(demande));
function mode(v){const n=!!+v;if(n===pro)return;pro=n;garde('mode',pro?'pro':'jeu');PARC.liste=pro?'studio':'maison';places=pro?[2,1,0,0]:[1,0,0,0];bruit('notch');const y=scrollY-W.offsetTop;B.habille(pro?'glacier':'spectre');B.image(src());tout();if(y<innerHeight*.4&&!CALME.matches){const p=place();B.j2=1;B.set({s:p.s*.95});B.vers({s:p.s},420,E_SORT).then(()=>B.j2=0)}defile()}
if(pro)places=[2,1,0,0];
const tout=()=>{haut();visite();suite();defile()};
const va=id=>{const e=document.getElementById(id);if(e){e.scrollIntoView({behavior:CALME.matches||Math.abs(e.getBoundingClientRect().top)>innerHeight*3?'auto':'smooth'});if(!e.hasAttribute('tabindex'))e.tabIndex=-1;e.focus({preventScroll:true})}};
// le menu du téléphone naît de son bouton ; il se referme vers lui, par le même chemin
function menu(on,foc){if(on===ouvert)return;ouvert=on;const h=$('.s-tete',H),b=$('.s-menu',H),n=$('nav',h);b.setAttribute('aria-expanded',on);b.setAttribute('aria-label',X(on?'nav.closeMenu':'nav.openMenu'));b.innerHTML=picto(on?'non':'menu');if(foc)b.focus();
 if(on){h.classList.add('ouvert');Mouv.ouvre(n,{depuis:b})}else Mouv.ferme(n,{vers:b}).then(()=>{if(!ouvert)h.classList.remove('ouvert')})}
document.addEventListener('keydown',e=>{if(e.key==='Escape'&&ouvert&&sc.classList.contains('on'))menu(false,true)});sc.addEventListener('click',e=>{if(ouvert&&!e.target.closest('.s-tete'))menu(false)});
actions(sc,{va(id){menu(false);va(id)},ailleurs(v){aller(...v.split(':'))},usage(v){menu(false);mode(v==='travailler'?1:0);va('s-usage')},mode,menu(){menu(!ouvert)},langue(){$$('#coque button').find(b=>/^(English|Français)$/.test(b.textContent))?.click()},item(i){i=+i;if(i===item)return;const l=$$('.s-item',Z),pose=(k,on)=>{const b=$('button',l[k]);l[k].classList.toggle('la',on);b.setAttribute('aria-expanded',on);Mouv.deplie(b.nextElementSibling,on)};pose(item,false);item=i;pose(i,true);bruit('notch');$('.s-plan2',Z).innerHTML=plan(i)},
 place(i){if(pro){places[i]=(places[i]+1)%3;if(places[i]===2)places=places.map((p,k)=>k!=i&&p===2?1:p)}else places[i]=places[i]?0:1;bruit(places[i]?'key':'back');suite()}});
sc.addEventListener('click',e=>{const a=e.target.closest('a[href="#site"]');if(a&&!a.dataset.a)e.preventDefault()});
document.addEventListener('langue',()=>{tout()});
sc.addEventListener('montre',()=>{etape='';if(pro)PARC.liste='studio';B.image(src());B.taille();defile()});
}
