/* Les commandes en session : une barre au pointeur, un tiroir au pouce, une barre de salon à la manette.
   Même logique, mêmes mots, même ordre partout : l'ordinateur, l'état | Image, Son, Commandes, Partager | partir.
   window.Session.monter(element,{appareil:'bureau'|'tactile'|'tele',teinte:'spectre'|'glacier',nom,role:'hote'|'invite'|'ami',quitter(){}}) → {ouvrir,fermer,detruire,…} */
(()=>{
const L=()=>window.langue?.()==='en'?'en':'fr';
const T=(k,n)=>{const s=window.TEXTES_SESSION[L()][k]??`[${k}]`;return n===undefined?s:s.replace('{n}',n)};
const TT=(k,o)=>T(k).replace(/\{(\w)\}/g,(m,c)=>o[c]??m);
const nb=(x,d=1)=>{const s=(+x).toFixed(d);return L()==='fr'?s.replace('.',','):s};
const E=s=>ech(s),mn=s=>`${String(s/60|0).padStart(2,'0')}:${String(s%60).padStart(2,'0')}`;
const SP={
 image:P.displays,son:P.sound,muet:'M4 9.500h3.500L12 5.500v13l-4.500-4H4zM16 9.500l5 5M21 9.500l-5 5',micro:P.micro,microno:P.micro+'M4.500 20L19.500 4',cam:'M3 7h12v10H3zM15 10.500L21 7.500v9l-6-3',camno:'M3 7h12v10H3zM15 10.500L21 7.500v9l-6-3M4.500 20.500L18.500 3.500',
 commandes:'M6 3.500l12.500 8.500-5.500 1-3 5.500z',partage:'M6 14.500a2.500 2.500 0 1 0 0-5 2.500 2.500 0 0 0 0 5zM17.500 8.500a2.500 2.500 0 1 0 0-5 2.500 2.500 0 0 0 0 5zM17.500 20.500a2.500 2.500 0 1 0 0-5 2.500 2.500 0 0 0 0 5zM8.200 10.900l7.100-3.700M8.200 13.100l7.100 3.700',
 clavier:'M2.500 6h19v12h-19zM6 9.500h1M9.700 9.500h1M13.300 9.500h1M17 9.500h1M6 12.500h1M9.700 12.500h1M13.300 12.500h1M17 12.500h1M8 15.500h8',pad:P.pad,plein:'M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5',fin:'M12 3.500v8M7 6.500a7.500 7.500 0 1 0 10 0',cle:P.lend,
 jeu:P.pad,bureau:P.texte,max:'M13 3L5.500 13.500H12L11 21l7.500-10.500H12z',auto:'M4 20L15 9M17.500 3v5M15 5.500h5M19 12v3M17.500 13.500h3M9 3.500v3M7.500 5h3',perso:P.reglages,globe:'M12 20a8 8 0 1 0 0-16 8 8 0 0 0 0 16zM4 12h16M12 4c5 5 5 11 0 16M12 4c-5 5-5 11 0 16',
 stats:'M3 12h4l2.500-6 4 12 2.500-6h5',ordi:P.laptop,ok:P.ok,non:P.non,retour:P.retour,suite:P.suite,aide:'M12 20a8 8 0 1 0 0-16 8 8 0 0 0 0 16zM9.800 9.800a2.300 2.300 0 1 1 3.300 2.100c-.8.4-1.100 1-1.100 1.800M12 16v.8',lire:P.lire,relance:P.update,vite:'M4 12h12M11 6.500l5.500 5.500-5.500 5.500M20 5v14',oeil:'M2.500 12c5-7 14-7 19 0-5 7-14 7-19 0zM12 14.500a2.500 2.500 0 1 0 0-5 2.500 2.500 0 0 0 0 5z',invites:P.guests,texte:P.texte,rond:'M12 17.500a5.500 5.500 0 1 0 0-11 5.500 5.500 0 0 0 0 11z',reglages:P.reglages,bas:'M5.500 9.500L12 16l6.500-6.500',haut:'M5.500 14.500L12 8l6.500 6.500',tv:'M3 5h18v11.500H3zM8.500 20h7',tablet:'M5 3.500h14v17H5zM10.500 17.500h3',phone:'M7.500 3h9v18h-9zM11 18h2',laptop:P.laptop,effacer:'M9 6h12v12H9l-6-6zM12.500 9.500l5 5M17.500 9.500l-5 5',plus:'M12 5v14M5 12h14',envoi:'M4 12h13M12 6.500l5.500 5.500-5.500 5.500',lune:P.power,souris:'M12 3.500a5 5 0 0 0-5 5v7a5 5 0 0 0 10 0v-7a5 5 0 0 0-5-5zM12 7v3.500'};
const ic=(n,c='')=>`<svg class="ks-ic ${c} ki-${n}" viewBox="0 0 24 24" aria-hidden="true"><path d="${SP[n]||''}"/></svg>`;
// Les noms viennent de la page « Image » (textes-reglages.js) : un seul endroit pour les deux écrans.
const G=(c,d,o={})=>{let v;try{v=c.split('.').reduce((a,k)=>a[k],t('rg'))}catch{}return(typeof v==='string'?v:d??'').replace(/\{(\w+)\}/g,(m,k)=>o[k]??m)};
const PROFS=['jeu','bureau','max','auto'],NOMF={hevc:'HEVC',h264:'H.264',av1:'AV1',pyrowave:'PyroWave'},AV1=['montage','station'],SANSPYRO=['attic','accueil'],TIENT={wifi:480,cable:940,relais:90};
const TMAC=['m1','m2','m3','m4','m5','esc'],TOUCHES=['cad','win','tab','imp','d','l','f4','esc','gest','f11'];
const SUR=[[3840,2160],[2560,1440],[1920,1080],[1280,720]],taille=(w,h)=>`${w}\u00a0×\u00a0${h}`;
const nbsp=s=>s.replace(/ /g,'\u00a0');

// Un ressort amorti, écrit en paliers : la pastille se range sans rebondir contre le bord.
const RESSORT=`linear(${Array.from({length:33},(_,i)=>{const x=i/32*7.2,z=.8,w=Math.sqrt(1-z*z);return i===32?1:(1-Math.exp(-z*x)*(Math.cos(w*x)+z/w*Math.sin(w*x))).toFixed(4)}).join(',')})`;
const SORTIE='cubic-bezier(.2,.9,.1,1)';
/* Le dessin se fait par comparaison : seul ce qui change est touché. Un réglage qui bouge ne rejoue donc jamais une entrée,
   le repère d'un choix glisse au lieu d'être refait, et un détail (.pl) se déplie. */
const mouv=n=>n.nodeType===1&&n.matches('.m-front,.m-repere,.m-fantome')||n._parti;
const marque=n=>n.nodeType!==1?'#'+n.nodeType:`${n.tagName}|${n.getAttribute('data-k')??''}|${n.hasAttribute('data-a')?n.getAttribute('data-a')+':'+(n.getAttribute('data-v')??''):(n.getAttribute('class')||'').split(' ')[0]}`;
function calque(a,b){
 if(a.nodeType!==1){if(a.data!==b.data)a.data=b.data;return}
 const gr=a.classList.contains('m-groupe');for(const{name:n,value:v}of b.attributes)if(a.getAttribute(n)!==v)a.setAttribute(n,v);for(const{name:n}of[...a.attributes])if(!b.hasAttribute(n))a.removeAttribute(n);if(gr)a.classList.add('m-groupe');
 if(a.tagName==='INPUT'&&a.value!==b.getAttribute('value'))a.value=b.getAttribute('value');
 const vieux=[...a.childNodes].filter(n=>!mouv(n)),neufs=[...b.childNodes].map(n=>{const m=marque(n),i=vieux.findIndex(v=>marque(v)===m);if(i<0)return{n,neuf:true};const v=vieux.splice(i,1)[0];calque(v,n);return{n:v}});
 for(const v of vieux)if(v.nodeType===1&&v.classList.contains('pl')&&v.getClientRects().length){v._parti=true;v.inert=true;window.Mouv.deplie(v,false).then(()=>v.remove())}else v.remove();
 let c=a.firstChild;for(const{n,neuf}of neufs){while(c&&mouv(c))c=c.nextSibling;if(c===n)c=c.nextSibling;else a.insertBefore(n,c);if(neuf&&n.nodeType===1&&n.classList.contains('pl')&&n.getClientRects().length)window.Mouv.deplie(n,true)}}

function monter(el,o={}){
const Mouv=window.Mouv,CHOIX=window.CHOIX;
const con=o.console||null,web=!!o.web; // con : une partie sur une console {compte,modele,hdr} ; web : dans un navigateur
const app=o.appareil||'bureau',tele=app==='tele',tact=app==='tactile',bur=app==='bureau';
if(getComputedStyle(el).position==='static')el.style.position='relative';
const R=document.createElement('div');R.className='ks nuit';R.dataset.app=app;R.dataset.teinte=o.teinte||'spectre';
R.innerHTML=`<div class="ks-coupure" aria-hidden="true"><i></i></div><div class="ks-pad" hidden></div><div class="ks-fond" hidden></div>
${bur?`<button type="button" class="ks-fente" data-a="ouvrir"><i></i></button><button type="button" class="ks-bouton" data-a="bouton" hidden><i class="bf"></i>${con?'<i class="g-ps sym" aria-hidden="true"><i></i><i></i></i>':symbole('link',o.teinte)}<span class="ks-bs"></span></button><span class="sr ks-ou" aria-live="polite"></span>`:''}
${tact?'<div class="ks-poignee"></div>':''}
<div class="ks-temoins"></div><div class="ks-epingle" hidden></div><div class="ks-avis" role="status"></div><div class="ks-clavier" hidden></div>
<div class="ks-barre" hidden></div><section class="ks-pan" hidden></section>${tele?'<p class="ks-aidetv"><span></span><span></span></p>':''}<div class="ks-mur" hidden></div><button type="button" class="ks-sonb" data-a="debloque" hidden></button><button type="button" class="ks-kbp" data-a="clavierWeb" hidden></button><div class="ks-modal" hidden></div>`;
el.append(R);
const q=c=>R.querySelector('.ks-'+c),B=q('barre'),N=q('pan'),F=q('fond'),M=q('modal'),AV=q('avis'),TE=q('temoins'),EP=q('epingle'),KB=q('clavier'),PA=q('pad'),PO=q('poignee'),BO=q('bouton'),SB=q('sonb'),KP=q('kbp'),MU=q('mur');let champ=null;
const nom=()=>typeof o.nom==='function'?o.nom():o.nom||T('sc.pc');
const ident=()=>typeof PARC!=='undefined'&&PARC.tous().find(c=>c.name===nom())?.id;
const s={ouvert:false,pan:null,role:o.role||'hote',droit:'spectateur',lien:'ok',relais:false,prof:o.prof??(typeof PARC!=='undefined'?PARC.prof[ident()]:null)??(o.teinte==='glacier'?1:0),def:0,sur:2,vus:0,hz:0,format:null,coul:null,debit:0,adapt:true,qualite:'auto',
 voies:'auto',muet:false,garder:false,micro:false,cam:false,camSrc:0,souris:'auto',stylet:'p',immersif:'plein',menu:o.menu||CHOIX.lis('menu','barre'),presse:true,vib:true,toucher:'pave',teleSouris:false,manSouris:false,clavier:false,pad:false,padMode:'complete',
 onglet:'partager',code:'',demande:false,invites:[],parler:false,duree:1,steam:0,codePret:'',rec:-1,ecran:1,ouverts:[],reveil:'',leger:false,epingle:false,relance:0,
 sous:null,agr:true,nette:40,agrCoupe:false,dim:null,dehors:false,directe:true,directOk:true,kbAuto:true,kbSeul:false,kbPin:false,ajout:null,cote:'d',quoi:'tout',fen:0,envoi:null,ailleurs:null,manVue:'auto',manOuv:0,manette:false,refus:{},pads:true,mac:false,ctrlCmd:true,parc:null,bloque:web&&!!o.bloque,souPrise:false,cvib:100,cgach:100,cdef:0,chz:0,cfmt:0,...o.etat};
let tR,tA,tF,tO,tI,tS=[],mort=false,colonne=false;
const cable=()=>tele&&!s.relais,hote=()=>s.role==='hote',inv=()=>s.role==='invite',ami=()=>s.role==='ami';
const plus=(f,ms)=>{const i=setTimeout(f,ms);tS.push(i);return i};

/* ----- Ce que l'on reçoit ----- */
// Mêmes règles que computer.js : le profil donne format, débit et couleurs ; un choix à la main s'y ajoute.
const DIM=()=>tele?[3840,2160,60]:tact?R.clientWidth<1000?[2622,1206,120]:[2360,1640,120]:[2560,1440,120];
const mode=()=>{if(s.leger)return[1920,1080,60];let[w,h,z]=DIM();if(s.def===2)[w,h]=SUR[s.sur];if(s.def===3)[w,h]=s.dim||[R.clientWidth*2,R.clientHeight*2];return[w,h,s.hz===1?60:s.hz===2?30:z]};
const echelle=(w,h,z)=>borne((w*h*z/(3840*2160*60))**.75,.4,3),lien=()=>s.relais?'relais':cable()?'cable':'wifi',aPyro=()=>!SANSPYRO.includes(ident()),aAv1=()=>AV1.includes(ident());
function base(p=s.prof){const e=echelle(...mode()),b={f:'hevc',c:p===1?1:2,m:0};if(p>1&&cable()&&aPyro())b.f='pyrowave';if(p===3&&cable())b.c=1;
 b.m=b.f==='pyrowave'?Math.round((b.c===1?1200:800)*e):p===3?Math.max(10,Math.round(Math.min(TIENT[lien()]*(cable()?.6:.5)*.7,300*echelle(...DIM()))/5)*5):Math.round([60,90,300][p]*e);return b}
const code=()=>s.format||base().f,fmt=()=>NOMF[code()],pyro=()=>code()==='pyrowave';
const coulNon=()=>({h264:[0,1,1],av1:[0,1,0]}[code()]||[0,0,0]),coul=()=>{const c=inv()?0:s.coul??base().c;return coulNon()[c]?0:c};
const perso=()=>+!!s.format+ +!!s.debit+ +(s.coul!=null),profil=()=>perso()?'perso':PROFS[s.prof];
const dAuto=()=>{const b=base(),e=echelle(...mode());return pyro()===(b.f==='pyrowave')?b.m:pyro()?Math.round((coul()===1?1200:800)*e):Math.round(300*e)};
const deb=()=>con?12.4:s.lien==='faible'?24:s.debit||dAuto(),hdrOn=()=>coul()===2;
const recu=()=>{const[w,h,z]=mode();return[taille(w,h),T('ips',z),fmt(),coul()===1?'4:4:4':'',hdrOn()?'HDR':'',T('mbit',deb())].filter(Boolean)};
const petite=()=>{if(s.def===3)return false;const[a,b]=mode(),[c,d]=DIM();return a*b<c*d*.96};
const serre=()=>!bur||R.clientWidth<1060,versPos=v=>Math.round(Math.log(v/5)/Math.log(plage()/5)*1000),dePos=x=>Math.max(5,Math.round(5*(plage()/5)**(x/1000)/5)*5),plage=()=>pyro()?2500:500;
/* ----- Mesures simulées, une par seconde ----- */
let g=7;const al=()=>(g=(g*16807)%2147483647)/2147483647;
const chaine=()=>{const f=s.lien==='faible',j=()=>.92+al()*.16;return{capture:.9*j(),encodage:(pyro()?.8:2.4)*j(),envoi:.5*j(),reseau:(f?21:s.relais?9.5:s.dehors?3.6:tact?2.6:1.2)*j(),decodage:(pyro()?.9:1.5)*j(),affichage:(tele?4.1:2.3)*j()}};
const tot=c=>Object.values(c).reduce((a,b)=>a+b,0);
let ch=chaine(),lat=[],dbs=[];const serie=()=>{lat=Array.from({length:31},()=>tot(chaine()));dbs=Array.from({length:31},(_,i)=>s.lien==='faible'?(i<14?s.debit||dAuto():i<17?42:i<20?31:24)*(.86+al()*.12):deb()*(.82+al()*.15));ch=chaine();lat[30]=tot(ch)};serie();

/* ----- Morceaux ----- */
const seg=(k,vals,off={},cur=s[k])=>`<div class="ks-seg" role="radiogroup" aria-label="${E(k==='coul'?G('r.couleurs.0'):T(k))}">${vals.map(([v,x])=>`<button type="button" role="radio" data-a="regle" data-v="${k}:${v}" aria-checked="${String(cur)===String(v)}" ${off[v]?`aria-disabled="true" title="${E(off[v])}" data-non="${E(off[v])}"`:''} tabindex="${String(cur)===String(v)||tele?0:-1}">${E(x)}</button>`).join('')}</div>`;
const sw=(k,on,nomA,non='')=>`<button type="button" class="ks-sw" role="switch" aria-checked="${!!on}" aria-label="${E(nomA)}" data-a="bascule" data-v="${k}" ${non?`aria-disabled="true" data-non="${E(non)}"`:''}><i></i></button>`;
const li=(titre,aide,ctl,c='')=>`<div class="ks-l ${c}" data-k="${E(titre)}"><div><b>${E(titre)}</b>${aide?`<p>${E(aide)}</p>`:''}</div>${ctl?`<div class="ks-c">${ctl}</div>`:''}</div>`;
const lsw=(k,on,titre,aide='',non='')=>li(titre,non||aide,sw(k,on,titre,non),'sw'+(non?' non':''));
const btn=(x,a,c='',i='',v='')=>`<button type="button" class="ks-bt ${c}" data-a="${a}" data-v="${v}">${i?ic(i):''}<span>${E(x)}</span></button>`;
const tete=(x,plusH='',sous='')=>`<header class="ks-tete">${tact&&s.pan||s.sous&&!tele?`<button type="button" class="ks-x" data-a="retour" aria-label="${E(T('retour'))}">${ic('retour')}</button>`:''}${sous?`<div class="ks-ts"><h2>${E(x)}</h2>${sous}</div>`:`<h2>${E(x)}</h2>`}${plusH}${tact?`<button type="button" class="ks-x" data-a="fermer" aria-label="${E(T('fermer'))}">${ic('non')}</button>`:tele?'':`<button type="button" class="ks-x" data-a="fermerPan" aria-label="${E(T('fermer'))}">${ic('non')}</button>`}</header>`;
const pli=(k,h)=>`<div class="pl" data-k="${k}">${h}</div>`;
const glis=(k,lab,min,max,pas,v,dit,p)=>`<input type="range" data-r="${k}" min="${min}" max="${max}" step="${pas}" value="${v}" aria-label="${E(lab)}" aria-valuetext="${E(dit)}" style="--p:${p}%">`;
// La combinaison de manette, dessinée : chaque touche se remplit pendant l'appui.
const NC=con?['L1','R1','Options','Create']:['L1','R1','Start','Select'],combo=()=>`<span class="ks-combo" role="img" aria-label="${NC.join(' + ')}">${NC.map((x,i)=>`${i?'<u>+</u>':''}<i class="c${i}" data-c="${i}" data-k="${x}">${x}</i>`).join('')}</span>`;
const avecC=(k,x=T(k))=>E(x).replace('{c}',combo());
// Les deux menus de session, en tout petit : l'image dessous, la commande à sa place.
const apercu=v=>`<svg class="ks-ap" viewBox="0 0 104 62" aria-hidden="true"><path class="e" d="M.5.5h103v61H.5z"/><path class="f" d="M1 61L62 1h41v60z"/>${v==='barre'?'<path class="v" d="M18 1h68v6l-4 4H18z"/><path class="t" d="M39 11L49 1"/>':'<path class="v" d="M8 8h11v7l-4 4H8z"/><path class="t" d="M9.500 17.500l8-8"/><path class="v d" d="M23 8h25v30l-4 4H23z"/>'}</svg>`;
const netteL=()=>`<div class="ks-l ks-ld"><div><b>${E(G('r.nettete.0',T('nette')))}</b></div><div class="ks-deb">${tele?`<button type="button" class="ks-pm" data-a="nettePas" data-v="-5" aria-label="${E(G('r.nettete.0',T('nette')))} −">−</button>`:glis('nette',G('r.nettete.0',T('nette')),0,100,5,s.nette,T('pct',s.nette),s.nette)}<output class="ks-m">${E(T('pct',s.nette))}</output>${tele?`<button type="button" class="ks-pm" data-a="nettePas" data-v="5" aria-label="${E(G('r.nettete.0',T('nette')))} +">+</button>`:''}</div></div>`;
const effet=(k,i)=>`<h3 class="ks-effet" data-k="${k}">${ic(i)}${E(T(k))}</h3>`;

/* ----- Les groupes, toujours dans cet ordre ----- */
const cSouris=()=>T('s.'+s.souris),nInv=n=>n===1?T('n.inv1'):T('n.inv',n);
const sy=()=>con?'<i class="g-ps ks-ste" aria-hidden="true"><i></i><i></i></i>':symbole('link',R.dataset.teinte);
const groupes=()=>con?[{id:'image',i:'image',n:T('g.image'),e:(s.cdef||s.chz||s.cfmt?T('p.perso'):T('p.auto'))+' · '+cFmt()},{id:'son',i:s.muet?'muet':'son',n:T('g.son'),e:s.muet?T('sonCoupe'):T('v.st')},{id:'commandes',i:'commandes',n:T('g.commandes'),e:cManette()?T('ps.ds'):T(tact?'pad':'ps.cs')}]:[
 {id:'image',i:'image',n:T('g.image'),e:inv()?T('q.'+s.qualite):ami()?fmt():T('p.'+profil())+' · '+fmt(),non:ami()&&false},
 {id:'son',i:s.muet?'muet':'son',n:T('g.son'),e:s.muet?T('sonCoupe'):s.voies==='auto'?(tele?T('v.51'):T('v.st')):T('v.'+s.voies)},
 !(inv()&&s.droit==='spectateur')&&{id:'commandes',i:'commandes',n:T('g.commandes'),e:tele?T('manettes.n',2):tact?(s.pad?T('padc'):T('to.'+s.toucher)):cSouris()},
 hote()&&{id:'partage',i:'partage',n:T('g.partage'),e:s.demande?T('n.dem1'):s.invites.length?nInv(s.invites.length):s.code?s.code:T('pg.sous'),vif:s.demande}
].filter(Boolean);
const finT=()=>inv()?T('fin.invite'):T('fin');
const sousNom=()=>inv()?T('r.'+s.droit):ami()?T('ami.reste'):s.relais?T('relais'):con?con.modele+' · '+con.compte:T('direct');
const signes=()=>[s.rec>=0&&!ami()&&['rond','rec',T('en.en')],s.lien==='faible'&&['stats','averti',T('etat.faible')],s.micro&&['micro','',T('micro.on')],s.cam&&['cam','rec',T('cam')]].filter(Boolean);
const nomT=()=>inv()?T('inv.sur',nom()):ami()?T('ami.par','Sam'):nom();
const cFmt=()=>con.modele==='PS4'?'H.264':['H.265','H.264','H.265'][s.cfmt],cManette=()=>s.manette||tele||s.pad;
const etatH=()=>`<i class="ks-lien ${s.lien}"></i><span class="ks-2"><b>${E(T('etat.'+s.lien))}</b>${con?`<small class="ks-m">${E(T('ips',s.chz?30:59))}</small>`:`<small class="ks-m" data-vif="ms">${E(T('ms',nb(lat[30])))}</small>`}</span>`;
const recH=c=>s.rec>=0&&!ami()?`<button type="button" class="ks-rec ${c||''}" ${inv()?'aria-disabled="true"':'data-a="stopEnreg"'} aria-label="${E(T(inv()?'en.en':'en.stop'))}" title="${E(inv()?T('en.hote',nom()):T('en.stop'))}">${ic('rond')}<span class="ks-m" data-vif="rec">${mn(s.rec)}</span></button>`:'';
const avecMicro=()=>!con&&!web&&!tele&&!(inv()&&s.droit==='spectateur'),avecCam=()=>!con&&!web&&!inv();
const it=(id,i,n,e,c='',vif='')=>`<button type="button" class="ks-b ${c}" data-a="pan" data-v="${id}" aria-expanded="${s.pan===id}">${ic(i)}<span class="ks-2"><b>${E(n)}</b><small class="${vif?'vif':''}">${E(e)}</small></span></button>`;
const tog=(k,on,i,a,c='')=>`<button type="button" class="ks-i ${on?'on':''} ${c}" ${s.refus[k]?`aria-disabled="true" data-non="${E(T(s.refus[k],nom()))}"`:''} data-a="bascule" data-v="${k}" aria-pressed="${on}" aria-label="${E(a)}" title="${E(a)}">${ic(i)}</button>`;

const veilleB=()=>`<button type="button" class="ks-i" data-a="veille" aria-label="${E(T('ps.veille'))}" title="${E(T('ps.veille'))}">${ic('lune')}</button>`,tog2=()=>`<button type="button" class="ks-i ${s.souPrise?'on':''}" data-a="prendSouris" aria-pressed="${s.souPrise}" aria-label="${E(T(s.souPrise?'ps.rend':'ps.prend'))}" title="${E(T(s.souPrise?'ps.rend':'ps.prend'))}">${ic('souris')}</button>`;
function barreH(){const G=groupes();
 const gauche=`<div class="ks-g"><button type="button" class="ks-b ks-ordi" data-a="pan" data-v="ordi" aria-expanded="${s.pan==='ordi'}" ${inv()||ami()||con?'aria-disabled="true"':''}>${sy()}<span class="ks-2"><b>${E(nomT())}</b><small>${E(sousNom())}</small></span></button><button type="button" class="ks-b ks-etat" data-a="pan" data-v="stats" aria-expanded="${s.pan==='stats'}" aria-label="${E(T('g.stats')+', '+T('etat.'+s.lien))}">${etatH()}</button></div><i class="ks-couture ${s.lien}" aria-hidden="true"></i>`;
 if(tele)return gauche+`<div class="ks-d"><button type="button" class="ks-b ks-rep" data-a="fermer">${ic('lire')}<span class="ks-2"><b>${E(T('reprendre'))}</b></span></button>${G.map(x=>it(x.id,x.i,x.n,x.e,'',x.vif)).join('')}${con?`<button type="button" class="ks-b" data-a="veille">${ic('lune')}<span class="ks-2"><b>${E(T('ps.veilleC'))}</b></span></button>`:''}${recH()}${ami()?`<button type="button" class="ks-b" data-a="pan" data-v="fin">${ic('cle')}<span class="ks-2"><b>${E(T('fin.ami'))}</b></span></button>`:''}<button type="button" class="ks-b ks-fin" data-a="fin">${ic('fin')}<span class="ks-2"><b>${E(finT())}</b></span></button></div>`;
 return gauche+`<div class="ks-d">${G.map(x=>it(x.id,x.i,x.n,x.e,'g-'+x.id,x.vif)).join('')}${recH()}<i class="ks-tr"></i>${avecMicro()?tog('micro',s.micro,s.micro?'micro':'microno',T(s.micro?'micro.on':'micro.off')):''}${avecCam()?tog('cam',s.cam,s.cam?'cam':'camno',T(s.cam?'cam.on':'cam.off'),'cam'):''}${con&&!cManette()?tog2():''}<button type="button" class="ks-i" data-a="plein" aria-label="${E(T('plein'))}" title="${E(T('plein'))}">${ic('plein')}</button>${con?veilleB():''}<button type="button" class="ks-b ks-fin" data-a="${ami()?'pan':'fin'}" data-v="fin" aria-label="${E(finT())}">${ic('fin')}<b>${E(finT())}</b></button></div>`}
const colonneH=()=>`<div class="ks-t1"><button type="button" class="ks-b ks-ordi" data-a="pan" data-v="ordi" aria-expanded="${s.pan==='ordi'}" ${con?'aria-disabled="true"':''}>${sy()}<span class="ks-2"><b>${E(nomT())}</b><small>${E(sousNom())}</small></span></button><button type="button" class="ks-b ks-etat" data-a="pan" data-v="stats" aria-expanded="${s.pan==='stats'}">${etatH()}</button></div>${groupes().map(x=>it(x.id,x.i,x.n,x.e,'',x.vif)).join('')}<div class="ks-t3">${recH()}${avecMicro()?tog('micro',s.micro,s.micro?'micro':'microno',T(s.micro?'micro.on':'micro.off')):''}${avecCam()?tog('cam',s.cam,s.cam?'cam':'camno',T(s.cam?'cam.on':'cam.off'),'cam'):''}${con&&!cManette()?tog2():''}<button type="button" class="ks-i" data-a="plein" aria-label="${E(T('plein'))}">${ic('plein')}</button>${con?veilleB():''}</div><button type="button" class="ks-b ks-fin" data-a="fin">${ic('fin')}<b>${E(finT())}</b></button>`;
const tq=(k,on,i,n,e='')=>`<button type="button" class="ks-q ${on?'on':''}" data-a="bascule" data-v="${k}" aria-pressed="${on}">${ic(i)}<span>${E(n)}</span></button>`;
function tiroirH(){const peut=!(inv()&&s.droit==='spectateur');return`<div class="ks-t1"><button type="button" class="ks-b ks-ordi" data-a="pan" data-v="ordi" ${inv()||ami()||con?'aria-disabled="true"':''}>${sy()}<span class="ks-2"><b>${E(nomT())}</b><small>${E(sousNom())}</small></span></button><button type="button" class="ks-b ks-etat" data-a="pan" data-v="stats">${etatH()}</button><button type="button" class="ks-x" data-a="fermer" aria-label="${E(T('fermer'))}">${ic('non')}</button></div>
 <div class="ks-t2">${con?tq('pad',s.pad,'pad',T('padc'))+`<button type="button" class="ks-q" data-a="veille">${ic('lune')}<span>${E(T('ps.veilleC'))}</span></button>`:peut?tq('clavier',s.clavier,'clavier',T('clavier'))+tq('pad',s.pad,'pad',T('padc'))+(web?'':tq('micro',s.micro,s.micro?'micro':'microno',T('micro'))):''}${avecCam()?tq('cam',s.cam,s.cam?'cam':'camno',T('cam')):''}</div>
 <div class="ks-t4">${groupes().map(x=>it(x.id,x.i,x.n,x.e,'',x.vif)).join('')}</div>
 <div class="ks-t5">${recH()}${ami()?btn(T('fin.ami'),'pan','','cle','fin'):''}<button type="button" class="ks-b ks-fin" data-a="fin">${ic('fin')}<b>${E(finT())}</b></button></div>`}

/* ----- Les panneaux ----- */
const PAN={
image(){
 if(con){const p4=con.modele==='PS4';return tete(T('g.image'),'',serre()?`<p class="ks-rl">${E(cRecu().join(' · '))}</p>`:'')+`<div class="ks-corps">${effet('effet.vite','vite')}${lsw('agr',s.agr,G('r.agrandir.0',T('agr')),TT('agr.oui',{n:taille(1920,1080),m:taille(...DIM())}))}${s.agr?pli('nette',netteL()):''}${effet('ps.apres','relance')}
 ${li(T('def'),'',seg('cdef',[[0,'Auto'],[1,'1080p'],[2,'720p'],[3,'540p']]),'haut2')}${li(T('freq'),'',seg('chz',[[0,'60'],[1,'30']]))}${li(T('format'),p4?T('ps.264'):'',p4?'':seg('cfmt',[[0,'Auto'],[1,'H.264'],[2,'H.265']]))}</div>`}
 if(inv())return tete(T('t.image'))+`<div class="ks-corps">${li(T('qualite'),T('qualite.aide'),seg('qualite',['auto','hote','k4','hd','l'].map(v=>[v,T('q.'+v)])),'haut2 q5')}${recuH()}</div>`;
 if(ami())return tete(T('t.image'))+`<div class="ks-corps">${lsw('hdr',hdrOn(),T('hdr'),T('hdr.aide'))}${recuH()}</div>`;
 const c=code(),k=coul(),p=s.prof,d=s.debit||dAuto(),sr=serre(),n=perso(),pn=T('p.'+PROFS[p]),x={n:nom(),p:pn,x:n},b=base(),non={};if(!aAv1())non.av1=G('formats.av1Non',T('fp.av1'),x);if(!aPyro())non.pyrowave=G('formats.pyroNon','',x);
 const cn=coulNon(),cw=c==='h264'||c==='av1'?G('couleursNon.'+c):'',cnon={};cn.forEach((z,i)=>z&&(cnon[i]=cw));
 const aideF=(s.format?G('formats.'+c):G('formats.autoT.'+(b.f==='pyrowave'?2:p>1&&aPyro()&&!cable()?1:0))),av=pyro()&&!cable()?G('formats.'+lien()):'';
 const pr=`<div class="ks-profils" role="radiogroup" aria-label="${E(T('profil'))}">${PROFS.map((q2,i)=>`<button type="button" role="radio" aria-checked="${p===i&&!n}" class="${p===i&&n?'base':''}" data-a="regle" data-v="prof:${i}" tabindex="${p===i||tele?0:-1}">${ic(q2)}<span><b>${E(T('p.'+q2))}</b><small>${E(G('profils.phrases.'+i,T('pa.'+q2)))}</small></span></button>`).join('')}</div>`
 +(n?`<div class="pl" data-k="perso"><p class="ks-perso"><span><b>${E(T('p.perso'))}</b> ${E(G('profils.depuis','',x)+', '+G(n>1?'profils.ecart':'profils.ecart1','',x))}</span>${btn(G('profils.revenir','',x),'revenir','nu','retour')}</p></div>`:sr?`<p class="ks-dit">${E(G('profils.phrases.'+p,T('pa.'+PROFS[p])))}</p>`:'');
 const debH=`<div class="ks-l ks-ld"><div><b>${E(G('r.debit.0',T('debit')))}</b><p>${E(s.debit?G('debit.main'):G('debit.choisi','',x))}</p></div><div class="ks-deb"><button type="button" class="ks-pil" data-a="debAuto" aria-pressed="${!s.debit}">${E(T('debit.auto'))}</button>${tele?`<button type="button" class="ks-pm" data-a="debPas" data-v="-10" aria-label="${E(T('debit.moins'))}">−</button>`:glis('debit',G('r.debit.0',T('debit')),0,1000,1,versPos(d),T('mbit',d),versPos(d)/10)}<output class="ks-m">${E(T('mbit',d))}</output>${tele?`<button type="button" class="ks-pm" data-a="debPas" data-v="10" aria-label="${E(T('debit.plus'))}">+</button>`:''}</div></div>`;
 const reg=`${effet('effet.vite','vite')}${debH}${lsw('adapt',s.adapt,G('r.adaptatif.0',T('adapt')),pyro()?G('debit.pause',T('adapt.pyro')):G('r.adaptatif.1',T('adapt.aide')))}
 ${lsw('agr',s.agr,G('r.agrandir.0',T('agr')),s.agrCoupe?T('agr.coupe'):!petite()?T('agr.egal'):s.agr?TT('agr.oui',{n:taille(...mode()),m:taille(...DIM())}):T('agr.non')).replace('ks-l sw','ks-l sw'+(s.agrCoupe?' averti':''))}
 ${s.agr?pli('nette',netteL()):''}
 ${effet('effet.relance','relance')}
 ${li(G('r.codec.0',T('format')),aideF+(av?' '+av:''),seg('format',[['auto',T('format.auto')],...Object.entries(NOMF)],non,s.format||'auto'),'haut2'+(av?' averti':''))}
 ${li(G('r.couleurs.0'),G('couleursT.'+k)+(cw?' '+cw:''),seg('coul',[0,1,2].map(i=>[i,G('v.couleurs.'+i)]),cnon,k),'haut2')}
 ${li(G('r.def.0',T('def')),'',seg('def',(tele?[0,2]:tact?[0,1,2]:[0,3,1,2]).map(i=>[i,G('v.def.'+i,i===3?T('def.fen'):'')]))+(s.def===2?pli('sur',seg('sur',SUR.map((z,i)=>[i,taille(...z)]))):''))}
 ${li(G('r.hz.0',T('freq')),'',seg('hz',[0,1,2].map(i=>[i,G('v.hz.'+i)])))}
 ${bur?li(G('r.vus.0',T('ecrans')),'',seg('vus',[0,1,2].map(i=>[i,G('v.vus.'+i)]))):''}
 ${btn(T('tousReglages'),'reglages','nu','reglages')}`;
 return sr?tete(T('t.image'),'',recuL())+`<div class="ks-corps img cp">${pr}${reg}</div>`:tete(T('t.image'))+`<div class="ks-corps deux img"><div class="ks-a">${pr}${recuH()}</div><div class="ks-z">${reg}</div></div>`},
son(){return tete(T(tele?'t.sonTele':'t.son'))+`<div class="ks-corps">
 ${li(T('voies'),'',seg('voies',(inv()?['auto','st']:['auto','st','51','71','ordi']).map(v=>[v,T('v.'+v)])),'haut2')}
 ${lsw('muet',s.muet,T('muet'),T('muet.aide'))}${s.ouverts.length?lsw('garder',s.garder,T('garder'),T('garder.aide')):''}
 ${avecMicro()?lsw('micro',s.micro,T('micro'),T('micro.aide'),s.refus.micro?T(s.refus.micro,nom()):'')+(s.micro?pli('vu',`<div class="ks-vu" aria-hidden="true">${'<i></i>'.repeat(24)}</div>`):''):''}
 ${avecCam()?tele?li(T('cam'),T('cam.aide'),btn(T('cam.tele'),'bascule','',s.cam?'cam':'camno','cam'),'haut2'):lsw('cam',s.cam,T('cam'),T('cam.aide'),s.refus.cam?T(s.refus.cam,nom()):'')+(s.cam?pli('camsrc',li(T('cam.src'),'',seg('camSrc',(tact?['a','b']:['c','d']).map((v,i)=>[i,T('cam.'+v)])),'haut2')):''):''}</div>`},
commandes(){if(con)return cCommandes();const tch=`<div class="ks-tch"><h3>${E(T('touches'))}</h3><p>${E(T('touches.aide'))}</p><div class="ks-gr">${(s.mac?TMAC:TOUCHES).map(k=>`<button type="button" data-a="touche" data-v="${k}"><b>${E(T('k.'+k))}</b><small>${E(T('k.'+k+'2'))}</small></button>`).join('')}</div></div>`;
 const vu=s.manVue==='xbox',marche=[['gyro',!vu],['pave',!vu],['gach',!vu],['hd',!vu,'usb'],['vib',true]],
 detail=n=>n===2?`<p class="ks-dit">${E(T('mv.x'))}</p>`:li(G('r.manette.0',T('mv')),T('mva.'+s.manVue)+' '+T('mv.change'),seg('manVue',['auto','ds','xbox'].map(v=>[v,T('mv.'+v)])),'haut2')+`<ul class="ks-marche">${marche.map(([k,ok,note])=>`<li class="${ok?'':'non'}">${ic(ok?'ok':'non')}<span>${E(T('mf.'+k))}${!ok||note?` <small>${E(T(ok?'mf.'+note:'mf.pas'))}</small>`:''}</span></li>`).join('')}</ul>`,
 man=`<div class="ks-man"><h3>${E(T('manettes'))}</h3>${s.pads?'':`<p class="ks-note av">${E(T('pads.non'))}</p>`}<ul>${(tele?[1,2]:[1]).map(n=>`<li data-k="m${n}"><button type="button" class="ks-ml" data-a="manOuv" data-v="${n}" aria-expanded="${s.manOuv===n}">${ic('pad')}<span><b>${E(T('manette'+n))}</b><small>${E(T('joueur',n)+' · '+T('mv.vu')+(L()==='fr'?'\u00a0: ':': ')+T('mv.'+(n===2?'xbox':s.manVue)))}</small></span>${ic('bas','ks-chv')}</button>${s.manOuv===n?pli('d'+n,detail(n)):''}</li>`).join('')}</ul></div>`,
 menuH=li(T('menu'),'',`<div class="ks-mm" role="radiogroup" aria-label="${E(T('menu'))}">${['barre','bouton'].map((v,i)=>`<button type="button" role="radio" data-a="regle" data-v="menu:${v}" aria-checked="${s.menu===v}" tabindex="${s.menu===v?0:-1}">${apercu(v)}<span>${E(G('v.menu.'+i,T('me.'+v)))}</span></button>`).join('')}</div>`,'haut2'),
 kba=lsw('kbAuto',s.kbAuto,G('r.clavauto.0',T('kbAuto')),T('kbAuto.aide'));
 const st=li(T('stylet'),'',seg('stylet',[['p',T('st.p')],['s',T('st.s')]])),pc=lsw('presse',s.presse,T('presse'));
 const g=tele?man+lsw('teleSouris',s.teleSouris,T('tele.tel'))+lsw('manSouris',s.manSouris,T('tele.man'),T('tele.man2'))+lsw('vib',s.vib,T('vib'))+`<div class="ks-pied">${btn(T('tele.texte'),'texte','','texte')}${btn(T('raccourcis'),'raccourcis','','aide')}</div>`
 :tact?li(T('toucher'),T('toucher.aide'),seg('toucher',['pave','direct'].map(v=>[v,T('to.'+v)])),'haut2')+kba+li(T('pad'),'',seg('padMode',['complete','simple'].map(v=>[v,T('pad.'+v)])))+st+lsw('vib',s.vib,T('haptique'))+(ami()||inv()?'':pc)+man
 :li(T('souris'),T('souris.aide'),seg('souris',['auto','bureau','jeu'].map(v=>[v,T('sm.'+v)])),'haut2')+st+(s.mac?lsw('ctrlCmd',s.ctrlCmd,T('ctrlCmd'),T('ctrlCmd.aide')):'')+li(T('immersif'),T('immersif.aide'),seg('immersif',['plein','toujours','jamais'].map(v=>[v,T('im.'+v)])),'haut2')+menuH+(ami()||inv()?'':pc)+man;
 return tete(T('g.commandes'),tele||tact?'':btn(T('raccourcis'),'raccourcis','nu','aide'))+`<div class="ks-corps deux com">${tact?`<div class="ks-z">${g}</div><div class="ks-a">${tch}</div>`:`<div class="ks-a">${tch}</div><div class="ks-z">${g}</div>`}</div>`},
partage(){const on=s.onglet,ong=`<div class="ks-seg ks-ong" role="radiogroup" aria-label="${E(T('g.partage'))}">${['partager','preter','enreg'].map(v=>`<button type="button" role="radio" data-a="onglet" data-v="${v}" aria-checked="${on===v}" tabindex="${on===v||tele?0:-1}">${E(T('pg.'+v))}</button>`).join('')}</div>`;
 const code=(c,aide,lab)=>`<div class="ks-code"><div class="ks-qr" role="img" aria-label="${E(T('sh.qr'))}">${QRsvg()}</div><div><span class="ks-chiffres" aria-label="${E(T('sh.code')+' '+c)}">${E(c)}</span><p>${E(aide)}</p>${lab}</div></div>`;
 let h;
 if(on==='partager')h=!s.code?`<p class="ks-intro">${E(T('sh.intro'))}</p><div class="ks-pied">${btn(T('sh.creer'),'codePartage','pr')}</div>`
  :code(s.code,T('sh.aide'),`<div class="ks-pied">${tele?'':btn(T('sh.lien'),'lien','','')}${btn(T('sh.nouveau'),'codePartage','nu')}</div>`)
  +(s.demande?`<div class="pl" data-k="dem"><div class="ks-dem"><div><b>${E(T('sh.demande','Nadia'))}</b><small>${E(T('sh.via'))}</small></div>${btn(T('refuser'),'refuse')}${btn(T('accepter'),'accepte','pr')}</div></div>`:'')
  +`<div class="ks-invs"><h3>${E(T('sh.invites'))}</h3>${s.invites.length?s.invites.map((x,i)=>`<div class="ks-inv" data-k="${E(x.n)}"><div><b>${E(x.n)}</b> · ${E(T('r.'+(x.m&&x.c?'tout':x.m?'joueur':x.c?'clavier':'spectateur')))}<small>${E(T(x.v))}</small></div><div class="ks-pied">${[['m','sh.manettes','pad'],['c','sh.clavier','clavier']].map(([k,t,i2])=>`<button type="button" class="ks-pil" data-a="droit" data-v="${i}:${k}" aria-pressed="${!!x[k]}">${ic(x[k]?'ok':i2)}${E(T(t))}</button>`).join('')}<button type="button" class="ks-pil nu" data-a="retire" data-v="${i}">${E(T('sh.retirer'))}</button></div></div>`).join(''):`<p>${E(T('sh.personne'))}</p>`}</div>
  ${lsw('parler',s.parler,T('sh.parler'))}<div class="ks-pied">${btn(T('sh.arreter'),'arrete','')}</div>`;
 else if(on==='preter')h=s.codePret?code(s.codePret,T('pr.valable'),`<div class="ks-pied">${tele?'':btn(T('sh.lien'),'lien')}${btn(T('pr.annuler'),'annulePret','nu')}</div>`)+`<p class="ks-intro">${E(T('pr.intro'))}</p>`
  :`<p class="ks-intro">${E(T('pr.intro'))}</p>${li(T('pr.duree'),'',seg('duree',[[0,T('pr.d1')],[1,T('pr.d2')],[2,T('pr.d4')],[3,T('pr.d0')]]),'haut2 deuxl')}${li(T('pr.steam'),'',seg('steam',[[0,T('pr.s1')],[1,T('pr.s2')]]),'haut2')}<p class="ks-note">${E(T('pr.avert'))}</p><div class="ks-pied">${btn(T('sh.creer'),'codePret','pr')}</div>`;
 else h=`<p class="ks-intro">${E(T('en.intro'))}</p>${s.rec>=0?`<p class="ks-tps">${ic('rond')}<span class="ks-m" data-vif="rec">${mn(s.rec)}</span></p>`:''}<div class="ks-pied">${s.rec>=0?btn(T('en.stop'),'stopEnreg','pr'):btn(T('en.go'),'enreg','pr','rond')}</div>`;
 return tete(on==='partager'?T('sh.titre',nom()):on==='preter'?T('pr.titre',nom()):T('en.titre'))+`<div class="ks-corps">${ong}<div class="ks-pg">${h}</div></div>`},
ordi(){const plein4=s.ouverts.length>=3;if(s.sous==='ecran')return pageEcran();if(s.sous==='suite')return pageSuite();const A=(s.parc||window.PARC_SESSION||[['studio','spectre',1],['montage','glacier',1],['attic','spectre',0]]).filter(x=>AUTRES(x[0])!==nom());
 const aj=s.ajout?.etat==='ok'&&appa(s.ajout.id),tu=aj?`<span class="ks-aj" data-k="aj">${ic(s.ajout.id)}<b>${E(aj.name)}</b></span>`:'',ec=[1,2].map(n=>`<button type="button" role="radio" class="e${n}" aria-checked="${s.ecran===n}" tabindex="${s.ecran===n||tele?0:-1}" data-a="regle" data-v="ecran:${n}"><b>${E(T('or.e',n))}</b><small class="ks-m">${n===1?taille(...(tact?[2560,1440]:DIM())):taille(1920,1080)}</small></button>`).join('');
 return tete(nom())+`<div class="ks-corps"><h3>${E(T('or.ecran'))}</h3><div class="ks-ecr">${s.cote==='g'?tu:''}<div role="radiogroup" aria-label="${E(T('or.ecran'))}">${ec}</div>${s.cote==='d'?tu:''}${aj?'':`<button type="button" class="ks-plus" data-a="sous" data-v="ecran">${ic('plus')}<span>${E(T('or.plus'))}</span></button>`}</div>
 ${aj?pli('aj',li(T('cote'),'',`<div class="ks-cc">${seg('cote',[['g',T('cote.g')],['d',T('cote.d')]])}${btn(T('or.retirer'),'retireEcran')}</div>`)):''}
 ${s.ailleurs?pli('ail',li(T('fen.'+s.ailleurs.fen),T('su.sur',appa(s.ailleurs.id).name),btn(T('su.ici'),'reprendFen'))):''}
 ${li(T('su.titre'),T('su.aide'),btn(T('su.choisir'),'sous','','','suite'))}
 <h3>${E(T('or.autres'))}</h3><ul class="ks-ords">${A.map(([id,t,on])=>{const ou=s.ouverts.includes(id),rv=s.reveil===id;return`<li data-k="${id}">${petit(t,on||rv?'pret':'eteint')}<div><b>${E(AUTRES(id))}</b><small>${E(ou?T('or.session'):rv?T('or.reveille'):T(on?'or.ligne':'or.hors'))}</small></div>${rv||plein4&&!ou?'':btn(T(ou?'or.afficher':on?'or.ouvrir':'or.reveil'),on?'ouvreOrdi':'reveille','','',id)}</li>`}).join('')}</ul>${plein4?`<p class="ks-note">${E(T('or.quatre'))}</p>`:''}
 <div class="ks-pied">${btn(T('or.regler'),'reglages','nu','reglages')}</div></div>`},
stats(){if(con)return cStats();const c=ch,tt=tot(c),im=1000/mode()[2],mx=Math.max(tt*1.08,im*1.12),pl=[['ordi',['capture','encodage','envoi']],['reseau',['reseau']],['ici',['decodage','affichage']]];let x=0;
 const vise=s.lien==='faible'?T('st.vb',24).replace('{m}',s.debit||dAuto()):pyro()?T('st.vp',deb()):s.debit?T(s.adapt?'st.vm':'st.vf',deb()):T(s.adapt?'st.va':'st.vf',deb());
 const casc=`<div class="ks-casc" style="--im:${im/mx*100}%"><span class="ks-une"><em>${E(T('st.une'))}</em></span>${pl.map(([p,l])=>`<div class="ks-lieu l-${p}">${l.length>1?`<p><b>${E(T('st.'+p))}</b><span class="ks-m">${nb(l.reduce((a,k)=>a+c[k],0))}</span></p>`:''}${l.map(k=>{const a=x;x+=c[k];return`<div class="ks-et" title="${E(T('ea.'+k))}"><span>${E(T('e.'+k))}</span><i><u style="left:${a/mx*100}%;width:${c[k]/mx*100}%"></u></i><span class="ks-m">${nb(c[k])}</span></div>`}).join('')}</div>`).join('')}</div>`;
 const f=s.lien==='faible',dl=[['st.vise',vise],['st.chemin',T(s.relais?'relais':'directe')],['st.reseau',T('st.ar',nb(f?38:s.relais?17.2:s.dehors?6.4:2.1))],['g.image',recu().slice(0,-1).join(' · ')],['g.son',T('st.sonv')],['st.ip',f?'14':'0'],['st.pp',f?'312':'0'],['st.ic',f?'3':'0']];
 return tete(T('st.titre'))+`<div class="ks-corps deux sta"><div class="ks-a"><p class="ks-gros"><b data-vif="gros">${nb(lat[30])}</b><span>ms</span><small>${E(T('st.sous'))}</small></p>${casc}${inv()?s.relais?li(T('relais'),T('ch.inv')):'':s.dehors?lsw('directe',s.directe,G('r.directe.0',T('direct')),s.directe&&!s.directOk?T('ch.non'):T('ch.aide')):''}${lsw('epingle',s.epingle,T('st.epingle'))}</div>
 <div class="ks-z"><div class="ks-gph" data-g="lat"></div><div class="ks-gph" data-g="deb"></div><dl class="ks-dl">${dl.map(([k,v])=>`<div><dt>${E(T(k))}</dt><dd>${E(v)}</dd></div>`).join('')}</dl></div></div>`},
fin(){if(ami())return tete(T('fin.amiT','Sam'))+`<div class="ks-corps"><p class="ks-intro">${E(T('fin.ami1'))} ${E(T('fin.ami2'))}</p><div class="ks-pied">${btn(T('fin.ami'),'part','','cle')}${btn(T('fin'),'part','pr')}</div></div>`;
 return tete(T('fin.t',nom()))+`<div class="ks-corps">${s.rec>=0?`<p class="ks-intro">${E(T('en.en'))} <span class="ks-m" data-vif="rec">${mn(s.rec)}</span>. ${E(T('fin.enreg'))}</p>`:''}${s.invites.length?`<p class="ks-intro">${E(T('fin.part',nInv(s.invites.length)))}</p>`:''}<div class="ks-pied">${btn(T('fin.rester'),'fermerPan')}${btn(finT(),'part','pr')}</div></div>`}
};
/* ----- Une partie sur une console : ses propres mesures, ses propres commandes ----- */
const cRecu=()=>[taille(1920,1080),T('ips',s.chz?30:60),cFmt(),con.hdr&&s.cfmt!==1?'HDR':''].filter(Boolean);
const inten=(k,titre)=>`<div class="ks-l ks-ld"><div><b>${E(titre)}</b></div><div class="ks-deb">${tele?`<button type="button" class="ks-pm" data-a="cPas" data-v="${k}:-10" aria-label="${E(titre)} −">−</button>`:glis(k,titre,0,100,10,s[k],T('pct',s[k]),s[k])}<output class="ks-m">${E(T('pct',s[k]))}</output>${tele?`<button type="button" class="ks-pm" data-a="cPas" data-v="${k}:10" aria-label="${E(titre)} +">+</button>`:''}</div></div>`;
const cCommandes=()=>tete(T('g.commandes'),tele||tact?'':btn(T('raccourcis'),'raccourcis','nu','aide'))+`<div class="ks-corps">${cManette()||tact?`<h3>${E(T('ps.ds'))}</h3>${inten('cvib',T('vib'))}${inten('cgach',T('mf.gach'))}<p class="ks-note">${E(T('ps.usb'))}</p>`:`<p class="ks-intro">${E(T('ps.csT'))}</p>${li(T('ps.souris'),T('ps.sourisT'),btn(T(s.souPrise?'ps.rend':'ps.prend'),'prendSouris'))}`}<div class="ks-pied">${tele?btn(T('raccourcis'),'raccourcis','','aide'):btn(T('ps.touches'),'consoleR','','clavier')}</div></div>`;
const cStats=()=>tete(T('st.titre'))+`<div class="ks-corps sta1"><div class="ks-gph" data-g="deb"></div><dl class="ks-dl">${[['ps.recu',T('ips',s.chz?30:59)+' · '+T('mbit',nb(12.4))],['g.image',cRecu().join(' · ')],['ps.demande',T('mbit',15)],['st.chemin',T(s.relais?'relais':'directe')],['st.ip','2'],['ps.repare','14']].map(([k,v])=>`<div><dt>${E(T(k))}</dt><dd>${E(v)}</dd></div>`).join('')}</dl>${lsw('epingle',s.epingle,T('st.epingle'))}</div>`;
/* ----- Pages de l'ordinateur : un écran en plus, continuer ailleurs ----- */
const APPA=()=>t('examples.devices').filter(d=>d.id!==(tele?'tv':bur?'laptop':DIM()[0]===2622?'phone':'tablet')),appa=id=>t('examples.devices').find(d=>d.id===id);
const choixA=a=>`<h3>${E(T('ec.sur'))}</h3><ul class="ks-apps">${APPA().map(d=>`<li><button type="button" data-a="${a}" data-v="${d.id}">${ic(d.id)}<b>${E(d.name)}</b>${ic('suite','ks-chv')}</button></li>`).join('')}</ul>`;
const attente=(id,a)=>`<div class="ks-att" role="status">${ic(id)}<b>${E(T('ec.att',appa(id).name))}</b><p>${E(T('ec.attT'))}</p>${btn(T('ec.annule'),a)}</div>`;
const pageEcran=()=>tete(T('or.plus'))+`<div class="ks-corps"><div class="ks-pg">${s.ajout?.etat==='attente'?attente(s.ajout.id,'annuleEcran'):`<p class="ks-intro">${E(T('ec.intro',nom()))}</p>`+choixA('demandeEcran')}</div></div>`;
const pageSuite=()=>tete(T('su.titre'))+`<div class="ks-corps"><div class="ks-pg">${s.envoi?attente(s.envoi.id,'annuleEnvoi'):li(T('quoi'),'',seg('quoi',['tout','fen'].map(v=>[v,T('quoi.'+v)])),'haut2')+(s.quoi==='fen'?pli('fen',li(T('fen'),'',seg('fen',[0,1].map(i=>[i,T('fen.'+i)])),'haut2')):'')+choixA('envoie')}</div></div>`;
const recuL=()=>`<p class="ks-rl ${s.relance?'encours':''}"><span class="sr">${E(T('recu'))} </span>${E(s.relance?T('relance'):recu().join(' · '))}</p>`;
const recuH=()=>`<div class="ks-recu ${s.relance?'encours':''}"><h3>${E(s.relance?T('relance'):T('recu'))}</h3><p>${recu().map(x=>`<span>${E(x)}</span>`).join('')}</p></div>`;
const AUTRES=id=>({studio:t('examples.computers')[1].name,attic:t('examples.computers')[2].name,montage:t('p.ordis')[0].name,station:t('p.ordis')[1].name,accueil:t('p.ordis')[2].name}[id]||id);
const QRsvg=()=>{const d=typeof QR!=='undefined'?QR:null;return d?`<svg viewBox="-2 -2 ${d.n+4} ${d.n+4}"><path fill="#fff" d="M-2-2h${d.n+4}v${d.n+4}h-${d.n+4}z"/><path fill="#05070A" d="${d.d}"/></svg>`:''};
const large=id=>!con&&((id==='image'&&hote()&&!serre())||id==='stats'||id==='commandes');

/* ----- Courbes : une mesure par seconde, la dernière à droite ----- */
function courbe(d,k){const L2=k==='lat',v=L2?lat:dbs,ref=L2?1000/mode()[2]:s.lien==='faible'?24:deb(),mx=Math.max(...v,ref)*1.18,w=300,h=60,y=a=>h-a/mx*h,p=v.map((a,i)=>`${(i*w/30).toFixed(1)} ${y(a).toFixed(1)}`).join('L');
 d.innerHTML=`<p><b>${E(T(L2?'st.latence':'st.debit'))}</b><small>${E(T('st.trente'))}</small><span class="ks-m">${E(L2?T('ms',nb(v[30])):T('mbit',nb(v[30],0)))}</span></p><div class="ks-tr2"><svg viewBox="0 0 ${w} ${h}" preserveAspectRatio="none" aria-hidden="true"><path class="aire" d="M${p}L${w} ${h}L0 ${h}Z"/><path class="ref" d="M0 ${y(ref)}H${w}"/><path class="tra" d="M${p}"/></svg><em class="${L2&&Math.abs(v.reduce((a,b)=>a+b)/31/ref-1.05)<.3?'bas':''}" style="top:${y(ref)/h*100}%">${E(L2?T('st.une'):T('st.vise'))}</em><i class="pt" style="top:${y(v[30])/h*100}%"></i><i class="cur" hidden></i><span class="bul" hidden></span></div>`;
 const z=d.querySelector('.ks-tr2'),c=z.querySelector('.cur'),b=z.querySelector('.bul');z.onpointermove=e=>{const r=z.getBoundingClientRect(),i=Math.round(borne((e.clientX-r.left)/r.width)*30);c.hidden=b.hidden=false;c.style.left=b.style.left=i/30*100+'%';b.classList.toggle('g',i>18);b.textContent=`${L2?T('ms',nb(v[i])):T('mbit',nb(v[i],0))} · ${T('st.il',30-i)}`};z.onpointerleave=()=>{c.hidden=b.hidden=true}}

/* ----- Dessin ----- */
const cle=b=>b?.dataset?.a?`[data-a="${b.dataset.a}"]${b.dataset.v!==undefined?`[data-v="${b.dataset.v}"]`:''}`:null;
// `page` nomme ce qui est montré : tant que c'est la même, on compare ; sinon on remplace.
function pose(box,h,page){page+=L();if(box._page===page&&box.childElementCount){const m=document.createElement('template');m.innerHTML=`<div>${h}</div>`;const n=m.content.firstChild;for(const a of box.attributes)n.setAttribute(a.name,a.value);const a=document.activeElement,k=box.contains(a)?cle(a):null;calque(box,n);if(k&&!box.contains(document.activeElement))box.querySelector(k)?.focus({preventScroll:true});return}
 const a=document.activeElement,k=box.contains(a)?cle(a):null;box._page=page;box.innerHTML=h;if(k)box.querySelector(k)?.focus({preventScroll:true})}
// Un seul repère par groupe : il glisse sous le choix fait.
function reperes(){for(const g of R.querySelectorAll('.ks-seg,.ks-profils,.ks-ecr,.ks-mm')){if(!g.offsetWidth||g.closest('.m-fantome'))continue;const c=g.querySelector('[aria-checked=true]'),v=g.querySelector(':scope>.m-repere');if(c)Mouv.repere(g,c);g.classList.toggle('sans',!c);if(v&&!c)v._p=null}}
const pageB=()=>tact?s.pan?s.pan+(s.sous||''):'menu':colonne?'col':'barre';
function dessine(){if(mort)return;R.dataset.lien=s.lien;SB.hidden=!s.bloque;if(s.bloque)SB.innerHTML=ic('muet')+`<span>${E(T(tact?'web.touche':'web.clique'))}</span>`;KP.hidden=!(web&&tact&&champ&&!s.clavier);if(!KP.hidden)KP.innerHTML=ic('clavier')+`<span>${E(T('clavier'))}</span>`;colonne=bur&&s.menu==='bouton';
 if(s.ouvert){B.classList.toggle('col',colonne);const dansB=tact&&s.pan;B.setAttribute('role',tact?'dialog':'toolbar');B.setAttribute('aria-label',T('barre'));B.classList.toggle('dedans',!!dansB);
 pose(B,tact?(s.pan?PAN[s.pan]():tiroirH()):colonne?colonneH():barreH(),pageB());
 if(bur&&!colonne){const c=B.classList,W=R.clientWidth;c.remove('serre1','serre','serre2');B.style.maxWidth='none';for(const x of['serre1','serre','serre2']){if(B.offsetWidth<=W)break;c.add(x)}B.style.maxWidth=''}
 if(tele){const c=B.classList;c.remove('tv1','tv2');for(const x of['tv1','tv2'])if([...B.querySelectorAll('.ks-2>*')].some(e=>e.scrollWidth>e.clientWidth+1))c.add(x)}
 if(colonne)placeCol();
 if(!tact&&s.pan){N.classList.toggle('large',large(s.pan));N.dataset.p=s.pan;pose(N,PAN[s.pan](),s.pan+(s.sous||''));place()}}
 for(const x of R.querySelectorAll('.ks-gph'))if(!x.closest('.m-fantome'))courbe(x,x.dataset.g);temoins();
 if(BO){BO.hidden=!colonne;BO.classList.toggle('inv',s.ouvert);const f=R.querySelector('.ks-fente');f.hidden=colonne;f.setAttribute('aria-label',T('ouvrir'));BO.setAttribute('aria-expanded',s.ouvert);BO.title=T('bouton')}
 if(PO){PO.innerHTML=`<button type="button" data-a="ouvrir" aria-label="${E(T('ouvrir'))}">${ic('retour')}</button>${inv()&&s.droit==='spectateur'?'':`<button type="button" data-a="bascule" data-v="${s.pad?'pad':'clavier'}" aria-label="${E(T(s.pad?'pad':'clavier'))}" aria-pressed="${s.pad||s.clavier}">${ic(s.pad?'pad':'clavier')}</button>`}`;PO.hidden=s.ouvert}
 if(tele)pied();reperes();
 F.hidden=!(s.ouvert&&(tact||s.pan||colonne)&&!tele)}
function temoins(){const f=!s.ouvert;TE.innerHTML=colonne?'':(s.rec>=0&&!ami()&&(f||tact)?`<span class="rec">${ic('rond')}${E(T('en.en'))} <b class="ks-m" data-vif="rec">${mn(s.rec)}</b></span>`:'')+(s.cam&&(f||tact)?`<span class="rec">${ic('rond')}${E(T('cam'))}</span>`:'')+(s.micro&&(f||tact)?`<span aria-label="${E(T('micro.on'))}">${ic('micro')}</span>`:'');
 if(BO){const l=signes(),h=l.map(([i,c])=>`<i class="${c}">${ic(i)}</i>`).join(''),z=BO.querySelector('.ks-bs');if(z._h!==h){z._h=h;z.innerHTML=h}BO.setAttribute('aria-label',[T(s.ouvert?'fermerBarre':'bouton'),...l.map(x=>x[2])].join('. '))}
 EP.hidden=!s.epingle||s.pan==='stats';EP.innerHTML=`<span class="ks-m" data-vif="ms">${E(T('ms',nb(lat[30])))}</span><span class="ks-m">${E(T('ips',mode()[2]))}</span><span class="ks-m">${E(T('mbit',deb()))}</span>`}
const cx=b=>{let x=b.offsetWidth/2,n=b;while(n&&n!==R){x+=n.offsetLeft;n=n.offsetParent}return x};
const btnDe=id=>id&&(B.querySelector(`[data-a=pan][data-v="${id}"]`)||B.querySelector('.ks-fin'))||null;
let tP;function place(){if(tact||!s.pan)return;if(performance.now()<(N._mvt||0)){clearTimeout(tP);tP=setTimeout(place,300);return}
 const b=btnDe(s.pan);if(!b)return;const W=R.clientWidth,m=tele?64:12;let x,y='';
 if(colonne){const l=B.offsetLeft,libre=W-l-B.offsetWidth-8-m,g2=libre>=N.offsetWidth||libre>=l-8-m;let t=0,n=b;while(n&&n!==R){t+=n.offsetTop;n=n.offsetParent}t-=B.scrollTop;x=g2?l+B.offsetWidth+8:l-N.offsetWidth-8;y=borne(Math.max(t-10,B.offsetTop),m,Math.max(m,R.clientHeight-N.offsetHeight-m))+'px'}
 else x=tele&&s.pan==='image'?W-N.offsetWidth-m:cx(b)-N.offsetWidth/2;
 N.style.left=borne(x,m,Math.max(m,W-N.offsetWidth-m))+'px';N.style.top=y}
// La colonne s'ouvre du côté libre : à côté si la pastille tient un bord gauche ou droit, dessous ou dessus sinon.
function placeCol(){const W=R.clientWidth,H=R.clientHeight,w=B.offsetWidth,h=B.offsetHeight,x=BO.offsetLeft,y=BO.offsetTop,cote=pos.x<.02?'d':pos.x>.98?'g':pos.y<.5?'b':'h',hb=cote==='b'||cote==='h',pl=28*15+8+12;let l,t;
 if(hb&&h<=(cote==='b'?H-y-PT-8:y-8)-12){l=x+PT/2-w/2;l=x+PT/2<W/2?Math.min(l,W-w-pl):Math.max(l,pl);t=cote==='b'?y+PT+8:y-h-8}
 else{const d=cote==='d'||hb&&x<W/2;l=d?x+PT+8:x-w-8;t=pos.y>.5?y+PT-h:y}
 B.style.left=borne(l,12,W-w-12)+'px';B.style.top=borne(t,12,Math.max(12,H-h-12))+'px'}
const pied=()=>{const x=R.querySelectorAll('.ks-aidetv span:not(.ks-combo)'),h=avecC(N.contains(document.activeElement)||!KB.hidden?'tv.aideP':'tv.aide');if(x[0]._h!==h){x[0]._h=h;x[0].innerHTML=h}x[1].textContent=T('tv.aide2')};

/* ----- La pastille : elle se glisse, se range contre le bord ou le coin le plus proche, s'efface à moitié au repos ----- */
const PT=48,PM=12;let pos=CHOIX.lis('pastille',{x:0,y:0}),tB;
const libre=()=>[Math.max(1,R.clientWidth-2*PM-PT),Math.max(1,R.clientHeight-2*PM-PT)];
function range(d){if(!BO)return;const[w,h]=libre();BO.style.left=PM+pos.x*w+'px';BO.style.top=PM+pos.y*h+'px';BO.dataset.coin=pos.x+pos.y>1?'hg':'bd';BO.dataset.cote=pos.x>.5?'g':'d';if(d&&!Mouv.calme)BO.animate({translate:[`${d[0]}px ${d[1]}px`,'0px 0px']},{duration:560,easing:RESSORT})}
const eveille=()=>{if(!BO)return;BO.classList.remove('repos');clearTimeout(tB);tB=setTimeout(()=>{if(!s.ouvert&&!BO._g&&document.activeElement!==BO)BO.classList.add('repos')},o.fige?1e8:2800)};
// lâchée avec de l'élan, elle va plus loin ; près d'un coin, elle y va.
function jette(vx,vy){const[w,h]=libre(),x0=BO.offsetLeft,y0=BO.offsetTop;let x=borne(x0-PM+vx*140,0,w),y=borne(y0-PM+vy*140,0,h);const l=[[x,'x',0],[w-x,'x',1],[y,'y',0],[h-y,'y',1]].sort((a,b)=>a[0]-b[0])[0],a={x:x/w,y:y/h};a[l[1]]=l[2];const k=l[1]==='x'?'y':'x',n=k==='x'?w:h;if(a[k]*n<84)a[k]=0;else if((1-a[k])*n<84)a[k]=1;va(a,x0,y0)}
function va(a,x0=BO.offsetLeft,y0=BO.offsetTop){pos=a;range();range([x0-BO.offsetLeft,y0-BO.offsetTop]);CHOIX.pose('pastille',pos);eveille();const v=a.y<.02?'h':a.y>.98?'b':'',c=a.x<.02?'g':a.x>.98?'d':'';R.querySelector('.ks-ou').textContent=v+c?T('bo.'+v+c):''}
const auClavierB=([dx,dy])=>{if(s.ouvert)fermer();const c=v=>v<.25?0:v>.75?1:.5,a={x:c(pos.x),y:c(pos.y)};a.x=borne(a.x+dx*.5);a.y=borne(a.y+dy*.5);if(a.x===.5&&a.y===.5){if(dx)a.x=borne(.5+dx*.5);else a.y=borne(.5+dy*.5)}va(a);BO.focus({preventScroll:true})};

/* ----- Ouvrir, fermer, changer de page : tout passe par Mouv, chaque surface part de sa commande et y retourne ----- */
const ITEMS='.ks-tete>*,.ks-corps:not(.deux)>*,.ks-corps.deux>*>*,.ks-t2>*,.ks-t4>*,.ks-t5>*,.ks-g>*,.ks-d>*,.ks-couture,.ks-t1>*,.col>.ks-b,.ks-t3>*',CO=()=>tact?0:tele?30:16;
const nait=(x,op)=>{x._n=(x._n||0)+1;x.hidden=false;x.inert=false;return Mouv.ouvre(x,{items:ITEMS,...op})};
const part=(x,op,apres)=>{if(x.hidden||x.inert)return;const n=x._n=(x._n||0)+1;x.inert=true;Mouv.ferme(x,op).then(()=>{if(x._n===n){x.hidden=true;x.inert=false;apres?.()}})};
const source=()=>bur?colonne?BO:R.querySelector('.ks-fente'):PO||null;
const montre=()=>!M.hidden&&!M.inert;
function ouvrir(pan){if(mort||s.lien==='coupe'&&!pan)return;clearTimeout(tF);
 if(!s.ouvert){colonne=bur&&s.menu==='bouton';const de=source()?.getBoundingClientRect();s.ouvert=true;s.pan=s.sous=null;const reprend=!B.hidden;B.hidden=false;B.inert=false;if(!reprend){B._page=null;B.style.left=B.style.top=''}dessine();eveille();nait(B,{depuis:de,co:CO()});avisPart();if(tele)foyer(B.querySelector('.ks-rep'))}if(pan)panneau(pan)}
function fermer(){if(!s.ouvert)return;const b=btnDe(s.pan),dedans=R.contains(document.activeElement)&&!M.contains(document.activeElement);s.ouvert=false;if(s.pan&&!tact)part(N,{vers:b,co:tele?0:16});s.pan=s.sous=null;if(PO)PO.hidden=false;part(B,{vers:source(),co:CO()});temoins();F.hidden=true;if(BO){BO.classList.remove('inv');BO.setAttribute('aria-expanded','false');eveille()}if(dedans)(bur?source():tact?PO.querySelector('button'):null)?.focus({preventScroll:true});if(tele)document.activeElement?.blur?.()}
// Une page en remplace une autre : l'ancienne part, la surface prend sa taille et sa place, la neuve entre du bon côté.
function page(x,sens){const y=x.querySelector(':scope>.ks-corps')?.scrollTop||0,c=getComputedStyle(x),l=parseFloat(c.left)||0,h=parseFloat(c.top)||0;x._mvt=0;
 Mouv.passe(x,()=>{x.getAnimations().forEach(a=>a.cancel());dessine()},{sens,items:ITEMS});const f=x.querySelector(':scope>.m-fantome .ks-corps');if(f)f.scrollTop=y;
 if(x===N&&!Mouv.calme){N._mvt=performance.now()+280;const l1=parseFloat(N.style.left)||0,h1=parseFloat(N.style.top),k={};if(Math.abs(l1-l)>1)k.left=[l+'px',l1+'px'];if(colonne&&Math.abs(h1-h)>1)k.top=[h+'px',h1+'px'];if(k.left||k.top)N.animate(k,{duration:260,easing:SORTIE})}}
const ORDRE=['ordi','stats','image','son','commandes','partage','fin'];
function panneau(id,entrer=true,sous=null){if(!s.ouvert)ouvrir();const av=s.pan,avS=s.sous,meme=av===id&&avS===sous;s.pan=id;s.sous=sous;if(bur)AV.classList.add('pied');
 const sens=av===id?(sous?1:-1):ORDRE.indexOf(id)>=ORDRE.indexOf(av)?1:-1;
 if(meme)dessine();else if(tact)page(B,av===id?sens:1);else if(!av){if(N.hidden)N._page=null;N.hidden=false;N.inert=false;N._mvt=0;dessine();nait(N,{depuis:btnDe(id),co:tele?0:16})}else page(N,sens);
 if(tact){if(!meme)B.querySelector('.ks-x')?.focus({preventScroll:true})}else if(entrer)premier(N)}
const premier=x=>{const b=x.querySelector('.ks-corps [aria-checked=true],.ks-corps button,.ks-corps input');if(b)tele?foyer(b):b.focus({preventScroll:true})};
function fermerPan(){const p=s.pan;if(!p)return fermer();if(s.sous){const q2=`[data-a=sous][data-v=${s.sous}]`;panneau(p,false);const b=(tact?B:N).querySelector(q2)||(tact?B:N).querySelector('.ks-corps button');tele?foyer(b):b?.focus({preventScroll:true});return}
 if(tact){s.pan=null;page(B,-1)}else{part(N,{vers:btnDe(p),co:tele?0:16});s.pan=null;dessine()}const b=btnDe(p);tele?foyer(b,true):b?.focus({preventScroll:true})}

/* ----- Avis brefs ----- */
let gestes=[];
function avis(x,{i='',titre='',act=[],ton='',ms=4200,h='',bas=false}={}){clearTimeout(tA);gestes=[];eveille();
 const rendre=()=>{AV.className='ks-avis la '+ton+(bas?' pied':s.ouvert&&bur?s.pan?' pied':colonne?'':' sous':colonne&&pos.y<.02&&Math.abs(pos.x-.5)<.45?' pied':'');AV.innerHTML=`${i?ic(i):''}<div>${titre?`<b>${E(titre)}</b>`:''}<span>${h||E(x)}</span></div>${act.map(([n,a,v='',c=''])=>typeof a==='function'?btn(n,'geste',c,'',gestes.push(a)-1):btn(n,a,c,'',v)).join('')}`};
 if(AV.classList.contains('la')&&!AV.inert)Mouv.passe(AV,rendre,{items:':scope>*'});else{AV._n=(AV._n||0)+1;AV.inert=false;rendre();Mouv.ouvre(AV,{co:12,items:':scope>*'})}tA=setTimeout(avisPart,ms)}
function avisPart(){clearTimeout(tA);if(!AV.classList.contains('la')||AV.inert)return;const n=AV._n=(AV._n||0)+1;AV.inert=true;Mouv.ferme(AV,{co:12}).then(()=>{if(AV._n===n){AV.classList.remove('la');AV.inert=false}})}
// À l'arrivée : où est le menu, sur cet appareil, avec ce qui est branché. Il remplace la phrase donnée par la scène.
function arrivee(x=''){if(s.ouvert||montre())return;const m=s.manette;if(tele)avis('',{i:'pad',h:avecC('ar.tele'),ms:6000});else if(m)avis('',{i:'pad',h:avecC(colonne?'ar.manetteM':'ar.manette'),ms:6000});else if(con&&bur)avis(T('ps.clic'),{i:'souris',ms:7000,bas:true});else avis(colonne?T('ar.bouton'):x||T(tact?'ar.tact':'ar.barre'))}

/* ----- L'image se relance : les choix rapprochés ne font qu'une relance ----- */
function relance(){clearTimeout(tR);s.relance=1;tR=plus(()=>{R.classList.add('relance');tR=plus(()=>{s.relance=0;R.classList.remove('relance');serie();dessine()},850)},900)}
const RELANCE=con?[]:['prof','def','sur','vus','hz','format','coul','qualite','ecran'],NOMBRES=['cdef','chz','cfmt','fen','duree','steam','camSrc','sur','hz','def','vus','coul','prof','ecran'];
// barre ou pastille : le menu change de forme sous les yeux, le panneau ouvert reste ouvert et glisse à sa nouvelle place
function changeMenu(v){if(s.menu===v)return;const o2=s.ouvert,r0=N.hidden||!s.pan?null:[N.offsetLeft,N.offsetTop];s.menu=v;colonne=bur&&v==='bouton';if(o2){B._page=null;B.style.left=B.style.top='';N._mvt=0}dessine();range();eveille();
 if(o2){nait(B,{depuis:source(),co:16});if(r0&&!Mouv.calme){place();N.animate({translate:[`${r0[0]-N.offsetLeft}px ${r0[1]-N.offsetTop}px`,'0px 0px']},{duration:300,easing:SORTIE})}}}
const surChoix=e=>{if(!bur)return;if(e.detail.k==='menu')changeMenu(e.detail.v);if(e.detail.k==='pastille'&&e.detail.v!==pos){pos=e.detail.v;range()}};addEventListener('choix',surChoix);
const retient=()=>{if(o.libre||!hote()||typeof PARC==='undefined'||!ident())return;PARC.prof[ident()]=s.prof};
function regle(k,v){if(NOMBRES.includes(k))v=+v;const av=pyro();
 if(k==='menu'){changeMenu(v);CHOIX.pose('menu',v);bruit('notch');return}
 if(k==='cote'){const t0=[...N.querySelectorAll('.ks-ecr>*'),...B.querySelectorAll('.ks-ecr>*')].map(e=>[e,e.offsetLeft]);s.cote=v;bruit('notch');dessine();if(!Mouv.calme)for(const[e,x]of t0)if(!e.matches('.m-repere')&&e.offsetLeft!==x)e.animate({translate:[`${x-e.offsetLeft}px 0px`,'0px 0px']},{duration:260,easing:SORTIE});return}
 if(k==='format')s.format=v==='auto'?null:v;else if(k==='coul')s.coul=v===base().c?null:v;else s[k]=v;
 if(k==='prof'){Object.assign(s,{format:null,debit:0,coul:null,leger:false});retient();if(v===3)avis(T('autoFin'),{i:'auto'})}
 if(k==='def'||k==='hz')s.leger=false;if(k==='manVue')avis(T('mv.change'),{i:'pad',ms:2400});if(k==='format'&&av&&!pyro()&&s.debit>80)s.debit=80;

 if(s.rec>=0&&(pyro()||code()==='av1')){s.rec=-1;avis(T('en.pyro'),{i:'rond',ton:'averti'})}
 if(RELANCE.includes(k))relance();bruit('notch');dessine()}

/* ----- Les gestes ----- */
// faire défiler le panneau seul, jamais l'image derrière lui
const montreMan=()=>{const f=()=>vers((tact?B:N).querySelector('.ks-man'));o.fige||Mouv.calme?f():plus(f,290)};
const vers=x=>{const c=x?.closest('.ks-corps');if(!c)return;const k=c.offsetHeight/c.getBoundingClientRect().height||1,a=x.getBoundingClientRect(),z=c.getBoundingClientRect(),bas=(a.bottom-z.bottom)*k+20,haut=(a.top-z.top)*k-8,d=haut<0?haut:bas>0?Math.min(bas,haut):0;c.scrollTo({top:c.scrollTop+d,behavior:Mouv.calme||o.fige?'auto':'smooth'})};
const A={
 veille(){avis(T('ps.dodo'),{i:'lune'});plus(()=>A.part('veille'),900)},prendSouris(){s.souPrise=!s.souPrise;fermer();dessine();if(s.souPrise)avis(T('ps.pourrendre'),{i:'souris'})},cPas(v){const[k,d]=v.split(':');s[k]=borne(s[k]+ +d,0,100);dessine()},consoleR(){A.part();location.hash='console';setTimeout(()=>window.situ?.('g-touches'),60)},debloque(){s.bloque=false;dessine();bruit('notch')},clavierWeb(){s.clavier=true;s.kbSeul=true;auClavier();dessine()},
 ouvrir:()=>ouvrir(),fermer,fermerPan,retour:fermerPan,geste(i){const f=gestes[+i];avisPart();f?.()},sous(v){panneau('ordi',true,v)},bouton(){if(BO._g){BO._g=false;return}s.ouvert?fermer():ouvrir()},
 pan(v,b){if(con&&v==='ordi')return;if(b?.getAttribute('aria-disabled')==='true')return;s.pan===v&&!tele?fermerPan():panneau(v)},
 regle(v){const i=v.indexOf(':');regle(v.slice(0,i),v.slice(i+1))},onglet(v){if(v===s.onglet)return;const l=['partager','preter','enreg'],sens=l.indexOf(v)>l.indexOf(s.onglet)?1:-1,g=(tact?B:N).querySelector('.ks-pg');s.onglet=v;bruit('notch');Mouv.passe(g,()=>dessine(),{sens,items:':scope>*'})},
 bascule(k){if(k==='hdr'){s.coul=hdrOn()?0:2;bruit('notch');relance();dessine();return}const v=!s[k];s[k]=v;bruit('notch');if(k==='agr')s.agrCoupe=false;if(k==='clavier')s.kbSeul=false;
  if(k==='directe'){dessine();return void plus(()=>chemin(s.directe),700)}
  if(k==='micro'&&v)avis(T('micro.avis',nom()),{i:'micro'});
  if(k==='clavier'){s.kbPin=v&&champ==='pin';if(v)s.pad=false;fermer()}if(k==='pad'){if(v)s.clavier=false;fermer()}
  auClavier();auPad();dessine()},
 debAuto(){s.debit=0;dessine()},revenir(){Object.assign(s,{format:null,debit:0,coul:null});relance();dessine();(R.querySelector('.ks-profils [aria-checked=true]'))?.focus({preventScroll:true})},nettePas(v){s.nette=borne(s.nette+ +v,0,100);dessine()},manOuv(v){s.manOuv=s.manOuv===+v?0:+v;bruit('notch');dessine();montreMan()},
 demandeEcran(id){s.ajout={id,etat:'attente'};bruit('knock');etape();if(!o.fige)plus(()=>{if(s.ajout?.etat!=='attente')return;s.ajout.etat='ok';bruit('key');avis(T('or.ajoute',appa(id).name),{i:id});if(s.pan==='ordi'&&s.sous==='ecran')panneau('ordi',true);else dessine()},3200)},annuleEcran(){s.ajout=null;etape(-1)},
 retireEcran(){const n=appa(s.ajout.id).name;s.ajout=null;dessine();avis(T('or.retire',n),{i:'ordi'})},
 envoie(id){s.envoi={id};bruit('knock');etape();if(!o.fige)plus(()=>{if(!s.envoi)return;s.envoi=null;bruit('key');s.quoi==='fen'?ailleurs(id):suite(id)},3200)},annuleEnvoi(){s.envoi=null;etape(-1)},
 reprendFen(){const f=T('fen.'+s.ailleurs.fen);s.ailleurs=null;dessine();avis(T('su.rev',f),{i:'ordi'})},reste(){clearInterval(tI);fermeModal()},stopAbsent(){clearInterval(tI);fermeModal();A.stopEnreg()},pinAbc(){s.kbPin=false;auClavier()},
 debPas(v){s.debit=borne((s.debit||dAuto())+ +v,5,plage());dessine()},
 touche(k){bruit('notch');avis(T('envoye',T('k.'+k)),{i:'clavier',ms:1800})},
 codePartage(){s.code=nbsp(s.code?'719 046':t('examples.shareCode'));bruit('lamp');dessine();place();if(!s.invites.length&&!o.fige)plus(()=>{if(s.code&&!s.invites.length){s.demande=true;bruit('knock');if(s.pan!=='partage')avis(T('sh.via'),{titre:T('sh.demande','Nadia'),i:'partage',act:[[T('refuser'),'refuse'],[T('accepter'),'accepte','','pr']],ms:9000});dessine();place()}},3600)},
 accepte(){s.demande=false;s.invites.push({n:'Nadia',m:0,c:0,v:'sh.via3'});avisPart();bruit('key');dessine();place()},refuse(){s.demande=false;avisPart();dessine();place()},
 droit(v){const[i,k]=v.split(':');s.invites[i][k]=s.invites[i][k]?0:1;bruit('notch');dessine()},retire(i){s.invites.splice(+i,1);dessine();place()},
 arrete(){s.code='';s.demande=false;s.invites=[];avis(T('sh.arrete'),{i:'partage'});dessine();place()},lien(){avis(T('sh.copie'),{i:'ok',ms:2000})},
 codePret(){s.codePret=nbsp('864 207');bruit('lamp');dessine();place()},annulePret(){s.codePret='';dessine();place()},
 enreg(){if(pyro()||code()==='av1')return avis(T('en.pyro'),{i:'rond',ton:'averti'});s.rec=0;avis(T('en.avis'),{i:'rond',ton:'rouge'});dessine();place()},stopEnreg(){s.rec=-1;avis(T('en.fin'),{i:'ok'});dessine();if(s.pan)place()},
 ouvreOrdi(id){if(!s.ouverts.includes(id))s.ouverts.push(id);avis(T('or.ouvert',AUTRES(id)),{i:'ordi'});dessine()},reveille(id){s.reveil=id;dessine();plus(()=>{s.reveil='';dessine()},5000)},
 reglages(){location.hash='computer'},plein(){const f=document.fullscreenElement;(f?document.exitFullscreen():document.documentElement.requestFullscreen())?.catch(()=>{});avis(T(f?'plein.non':'plein'),{i:'plein',ms:1500})},
 texte(){s.clavier=true;s.kbSeul=s.kbPin=false;fermer();auClavier();dessine();if(tele)foyer(KB.querySelector('button'))},
 raccourcis(){modal('raccourcis')},fermeModal,
 fin(){if(ami())return tact||tele||bur?panneau('fin'):0;if(s.rec>=0&&hote()||s.invites.length)panneau('fin');else A.part()},
 part(v){fermer();fermeModal();s.epingle=false;s.clavier=s.pad=s.kbSeul=false;auClavier();auPad();dessine();bruit('back');o.quitter?.(v)},
 alleger(){s.leger=true;s.lien='ok';avisPart();relance();dessine();plus(()=>avis(T('fa.fait'),{i:'ok'}),1300)},pourquoi(){avisPart();panneau('stats')},
 reessayer(){reprise(true)},main(){fermeModal();s.lien='ok';dessine();avis(T('co.cours'),{i:'relance',ms:900})},accueil(){fermeModal();o.quitter?.()},
 kb(v,b){emet('touche',v);if(b.classList.contains('col2')){const on=b.getAttribute('aria-pressed')!=='true';b.setAttribute('aria-pressed',on)}},kbFin(){s.clavier=s.kbSeul=false;auClavier();dessine()},padM(){s.padMode=s.padMode==='simple'?'complete':'simple';auPad();PA.querySelector('[data-a=padM]').focus({preventScroll:true})}
};
R.addEventListener('click',e=>{const b=e.target.closest('[data-a]');if(!b)return;if(b.getAttribute('aria-disabled')==='true'){if(b.dataset.non)avis(b.dataset.non,{i:'aide'});return}A[b.dataset.a]?.(b.dataset.v,b)});
F.addEventListener('pointerdown',()=>fermer());
R.addEventListener('input',e=>{if(e.target.type==='range'){const r=e.target;if(r.dataset.r!=='debit'){s[r.dataset.r]=+r.value;r.style.setProperty('--p',r.value+'%');r.setAttribute('aria-valuetext',T('pct',r.value));r.nextElementSibling.textContent=T('pct',r.value);return}s.debit=dePos(+r.value);r.style.setProperty('--p',r.value/10+'%');r.setAttribute('aria-valuetext',T('mbit',s.debit));r.nextElementSibling.textContent=T('mbit',s.debit);r.previousElementSibling.setAttribute('aria-pressed','false')}});
R.addEventListener('change',e=>{if(e.target.type==='range')dessine()});

/* ----- Clavier du PC, manette à l'écran ----- */
const emet=(k,d)=>R.dispatchEvent(new CustomEvent('ks-'+k,{bubbles:true,detail:d}));
const etape=(sens=1)=>{const g=(tact?B:N).querySelector('.ks-pg');Mouv.passe(g,()=>{g.innerHTML='';dessine()},{sens,items:':scope>*'});const b=g.querySelector('button');tele?foyer(b):b?.focus({preventScroll:true})};
// Fenêtre envoyée, ou toute la session.
function ailleurs(id){s.ailleurs={id,fen:s.fen};if(s.pan==='ordi'&&s.sous)panneau('ordi',true);else dessine();avis(TT('su.fen',{n:T('fen.'+s.fen),m:appa(id).name}),{i:id})}
function suite(id){fermer();s.lien='coupe';dessine();modal('suite',{titre:T('su.fini',appa(id).name),texte:T('su.finiT'),act:[[T('au.accueil'),'accueil'],[T('su.ici'),'main','pr']]})}
// Relais ou connexion directe : la session continue, un avis le dit une fois.
function chemin(direct){const ok=direct&&s.directOk;if(direct&&!ok){dessine();return}if(s.relais!==ok)return;const a=lat[30];s.relais=!ok;serie();dessine();avis(ok?T('ch.oui',nb(Math.max(1,a-lat[30]),0)):T('ch.rel'),{i:ok?'vite':'globe'})}
// Champ de texte de l'ordinateur : touché, le clavier s'ouvre ; quitté, il se referme, sauf s'il a été ouvert à la main.
function auChamp(k,x,y){champ=k||null;if(!tact)return;if(web){if(champ&&x!==undefined){KP.style.left=borne(x,12,R.clientWidth-150)+'px';KP.style.top=borne(y,12,R.clientHeight-60)+'px'}else if(!champ&&s.kbSeul){s.clavier=s.kbSeul=false;auClavier()}dessine();return}if(champ){if(!s.kbAuto||s.pad)return;if(!s.clavier)s.kbSeul=true;s.kbPin=champ==='pin';s.clavier=true}else if(s.kbSeul)s.clavier=s.kbSeul=false;else s.kbPin=false;auClavier();dessine()}
// Personne depuis longtemps : deux minutes pour répondre (dix fois plus vite dans la maquette).
function absent(v,fige){clearInterval(tI);fermer();let n=fige?74:120;const rec=v==='rec',dit=()=>`${n/60|0}:${String(n%60).padStart(2,'0')}`;
 modal('absent',{titre:T('ab.titre'),texte:T('ab.'+v,'Sam'),h:rec?`<p class="ks-tps">${ic('rond')}<span class="ks-m" data-vif="rec">${mn(s.rec)}</span></p>`:`<p class="ks-dec ks-m" aria-hidden="true">${dit()}</p><i class="ks-jauge"><u style="transform:scaleX(${n/120})"></u></i><span class="sr" aria-live="polite"></span>`,act:rec?[[T('ab.stop'),'stopAbsent'],[T('ab.rester'),'reste','pr']]:[[finT(),'part','','absent'],[T('ab.rester'),'reste','pr']]});
 if(rec||fige)return;tI=setInterval(()=>{n--;const d=M.querySelector('.ks-dec');if(!d||M.inert)return clearInterval(tI);d.textContent=dit();d.classList.toggle('tard',n<=30);M.querySelector('.ks-jauge u').style.transform=`scaleX(${n/120})`;if([60,30,10].includes(n))M.querySelector('.sr').textContent=T('ab.reste',dit());if(n<=0){clearInterval(tI);A.part('absent')}},100)}
const glisse=(x,on)=>{const n=x._n=(x._n||0)+1;if(on)x.hidden=false;else if(x.hidden)return;if(Mouv.calme){x.hidden=!on;return}const h=x.offsetHeight,y=on&&x._m?0:on?h:0;x.getAnimations().forEach(a=>a.cancel());x._m=true;x.animate({translate:[`0px ${y}px`,`0px ${on?0:h}px`]},{duration:on?260:180,easing:on?SORTIE:'cubic-bezier(.6,0,.2,1)',fill:on?'none':'forwards'}).finished.then(a=>{if(x._n===n){if(!on)x.hidden=true;x._m=false;a.cancel()}},()=>{})};
function auClavier(){const etait=!KB.hidden&&R.classList.contains('avecclavier');if(s.clavier!==etait)glisse(KB,s.clavier);R.classList.toggle('avecclavier',s.clavier);if(!s.clavier){emet('clavier',0);return}KB.dataset.m=s.kbPin?'pin':'abc';if(s.kbPin){KB.innerHTML=`<div class="ks-pin">${['1','2','3','4','5','6','7','8','9','eff','0','ok'].map(k=>k==='eff'?`<button type="button" data-a="kb" data-v="⌫" aria-label="${E(T('pin.eff'))}">${ic('effacer')}</button>`:k==='ok'?`<button type="button" class="ok" data-a="kb" data-v="⏎" aria-label="${E(T('pin.ok'))}">${ic('ok')}</button>`:`<button type="button" data-a="kb" data-v="${k}">${k}</button>`).join('')}</div><div class="ks-pinb"><button type="button" data-a="pinAbc">${ic('clavier')}<span>${E(T('pin.abc'))}</span></button><button type="button" data-a="kbFin" aria-label="${E(T('clavier.cache'))}">${ic('bas')}</button></div>`;emet('clavier',KB.offsetHeight);return}
 const fr=L()==='fr',rg=fr?['azertyuiop','qsdfghjklm','wxcvbn']:['qwertyuiop','asdfghjkl','zxcvbnm'],k=(x,c='',a='')=>`<button type="button" class="${c}" data-a="kb" data-v="${E(x)}" ${c.includes('col2')?'aria-pressed="false"':''} ${a?`aria-label="${E(a)}"`:''}>${E(x)}</button>`;
 KB.innerHTML=`<div class="ks-pc">${k(T('k.esc'))}${k('Tab')}${k('Ctrl','col2')}${k('Alt','col2')}${k('⊞','col2')}${k(fr?'Suppr':'Del')}${k('F1–F12','col2')}${k(T('k.cad'),'lg')}${['←','↓','↑','→'].map(x=>k(x)).join('')}<button type="button" class="ks-ferme" data-a="kbFin" aria-label="${E(T('clavier.cache'))}">${ic('bas')}</button></div><div class="ks-sys">${rg.map((r,i)=>`<div>${i===2?k('⇧','gr'):''}${[...r].map(x=>k(x)).join('')}${i===2?k('⌫','gr'):''}</div>`).join('')}<div>${k('123','gr')}${k(fr?'espace':'space','esp')}${k('.')}${k('⏎','gr')}</div></div>`;emet('clavier',KB.offsetHeight)}
function auPad(){PA.hidden=!s.pad;R.classList.toggle('avecpad',s.pad);if(!s.pad)return;const c=s.padMode==='complete',b=(x,k)=>`<button type="button" class="p-${k}" aria-label="${E(x)}">${E(x)}</button>`;
 PA.innerHTML=`<div class="p-gauche">${c?`<div class="p-ga">${b('LT','lt')}${b('LB','lb')}</div>`:''}<div class="p-st"><i></i></div><div class="p-cx">${['↑','←','→','↓'].map((x,i)=>b(x,'c'+i)).join('')}</div></div><div class="p-mil">${c?b('⧉','vue')+b('◉','gui'):''}${b('☰','men')}<button type="button" class="p-chg" data-a="padM" aria-label="${E(T(c?'pad.versS':'pad.versC'))}">${E(T(c?'pad.simple':'pad.complete'))}</button></div><div class="p-droite">${c?`<div class="p-ga">${b('RT','rt')}${b('RB','rb')}</div>`:''}<div class="p-ab">${['Y','X','B','A'].map(x=>b(x,x)).join('')}</div>${c?'<div class="p-st"><i></i></div>':''}</div>`;PA.className='ks-pad '+s.padMode;
 for(const st of PA.querySelectorAll('.p-st')){const i=st.firstChild,mv=e=>{const r=st.getBoundingClientRect(),k=st.offsetWidth/r.width,m=st.offsetWidth*.32;let x=(e.clientX-r.left-r.width/2)*k,y=(e.clientY-r.top-r.height/2)*k,d=Math.hypot(x,y);if(d>m){x*=m/d;y*=m/d}i.style.transform=`translate(${x}px,${y}px)`};st.onpointerdown=e=>{st.setPointerCapture(e.pointerId);mv(e);st.onpointermove=mv};st.onpointerup=st.onpointercancel=()=>{st.onpointermove=null;i.style.transform=''}}}

/* ----- Au centre : raccourcis, coupure, reprise ailleurs ----- */
let rend=null;
function modal(q2,x={}){avisPart();rend=R.contains(document.activeElement)?cle(document.activeElement):null;const de=R.contains(document.activeElement)&&document.activeElement.getClientRects().length?document.activeElement.getBoundingClientRect():null;M._n=(M._n||0)+1;M.inert=false;M.hidden=false;M.dataset.m=q2;M.innerHTML=q2==='raccourcis'?raccH():`<div class="ks-carte" role="alertdialog" aria-label="${E(x.titre)}"><h2>${E(x.titre)}</h2><p>${E(x.texte)}</p>${x.h||''}${x.etat?`<p class="ks-essai" role="status">${E(x.etat)}</p>`:''}<div class="ks-pied">${x.act.map(([n,a,c='',v=''])=>btn(n,a,c,'',v)).join('')}</div></div>`;Mouv.ouvre(M.firstElementChild,{depuis:q2==='raccourcis'?de:null,co:tele?40:22,items:'.ks-carte>:not(.ks-corps),.ks-corps section'});const b=M.querySelector('.ks-bt.pr,.ks-x');tele?foyer(b):b?.focus({preventScroll:true})}
function fermeModal(){if(!montre())return;const n=++M._n;M.inert=true;Mouv.ferme(M.firstElementChild,{co:tele?40:22}).then(()=>{if(M._n===n){M.hidden=true;M.inert=false}});if(rend){const b=R.querySelector(rend);tele&&b?foyer(b):b?.focus({preventScroll:true})}}
function raccH(){const p=T('rc.prefixe'),r=(a,b)=>`<li><kbd>${E(a)}</kbd><span>${E(b)}</span></li>`,bl=(t2,l,aide='')=>`<section><h3>${E(t2)}</h3>${aide?`<p>${E(aide)}</p>`:''}<ul>${l.join('')}</ul></section>`;
 const cl=bl(T(con?'rc.partie':'rc.clavier'),['/',...(bur?['B']:[]),...(tact?['C','D','O','P','R','S','V']:['C','D','F','M','O','P','R','S','V'])].filter(permis).map(k=>r(p+k,T((con&&k==='M'?'rc.cM':'rc.'+k)))),tact||con?'':T('rc.reste')),ma=bl(T('rc.manette'),[`<li><kbd class="k">${combo()}</kbd><span>${E(T(tele||colonne?'rc.ma1t':'rc.ma1b'))}</span></li>`,r(T('rc.ma2'),T('rc.ma2t'))]);
 return`<div class="ks-carte ks-racc" role="dialog" aria-label="${E(T('raccourcis'))}"><header class="ks-tete"><h2>${E(T('raccourcis'))}</h2><button type="button" class="ks-x" data-a="fermeModal" aria-label="${E(T('raccourcis.fermer'))}">${ic('non')}</button></header><div class="ks-corps">${tele?ma+bl(T('rc.souris'),[1,2,3,4].map(i=>r(T('rc.so'+i),T('rc.so'+i+'t'))))+bl(T('rc.tele'),[1,2].map(i=>r(T('rc.te'+i),T('rc.te'+i+'t')))):cl+`<div>${bur&&!con?bl(T('rc.immersif'),[r(T('rc.im1'),T('rc.im1t')),r(T('rc.im2'),T('rc.im2t'))],T('rc.im0')):''}${ma}</div>`}</div></div>`}
let tC;function coupure(fige){clearInterval(tC);fermer();s.lien='coupe';avisPart();let n=3;const dit=()=>n>0?T('co.essai',n):T('co.cours');dessine();modal('coupe',{titre:T('co.titre'),texte:T('co.texte'),etat:dit(),act:[[finT(),'part'],[T('co.maintenant'),'reessayer','pr']]});if(fige)return;tC=setInterval(()=>{n--;const p=M.querySelector('.ks-essai');if(p)p.textContent=dit();if(n<-1)reprise()},1000)}
function reprise(vite){clearInterval(tC);if(s.lien!=='coupe')return;fermeModal();s.lien='ok';serie();dessine();bruit('pass');avis(T('co.reprise',vite?4:6),{i:'ok',ms:4200})}
function situation(e,fige){tS.forEach(clearTimeout);tS=[];clearInterval(tC);clearInterval(tI);M._n=(M._n||0)+1;M.inert=false;M.hidden=true;MU.hidden=true;avisPart();Object.assign(s,{refus:{},pads:true,mac:false,parc:null,role:'hote',sous:null,agr:true,agrCoupe:false,dehors:false,directe:true,directOk:true,ajout:null,envoi:null,ailleurs:null,quoi:'tout',manOuv:0,droit:'spectateur',lien:'ok',relais:false,rec:-1,leger:false,code:'',demande:false,invites:[],relance:0});R.classList.remove('relance');fermer();
 if(e==='invite'){s.role='invite';s.rec=134;avis(T('en.hote','Camille'),{i:'oeil',ms:5000});if(!fige)plus(()=>{s.droit='joueur';avis(T('inv.peut'),{i:'pad'});dessine()},7000)}
 if(e==='ami')s.role='ami';if(e==='relais'){s.relais=s.dehors=true;s.directOk=false;avis(T('re.avis'),{i:'globe'})}if(e==='enregistrement')s.rec=134;
 if(e==='directe'){s.dehors=true;s.relais=!fige;if(!fige){avis(T('re.avis'),{i:'globe'});plus(()=>chemin(true),4200)}}
 if(e==='absent')return dessine(),absent('hote',fige);if(e==='absentInv'){s.role='invite';s.droit='joueur';s.relais=true;return dessine(),absent('inv',fige)}if(e==='absentRec'){s.rec=2710;return dessine(),absent('rec',fige)}
 if(e==='agrandir'||e==='agrandirNon'){Object.assign(s,{def:2,sur:2});serie();const coupe=()=>{s.agr=false;s.agrCoupe=true;dessine()};if(e==='agrandirNon'&&!fige){dessine();plus(()=>{coupe();if(s.pan!=='image')avis(T('agr.avis'),{i:'image',ton:'averti',ms:9000,act:[[T('voir'),()=>ouvrir('image')]]})},1600);return}if(e==='agrandirNon')coupe();ouvrir('image');vers((tact?B:N).querySelector('[data-v=agr]')?.closest('.ks-l'));return}
 if(e==='ecran'||e==='suite'){dessine();ouvrir('ordi');if(!fige)plus(()=>panneau('ordi',true,e),500);else panneau('ordi',true,e);return}
 if(e==='micro'){s.refus={micro:'refus.micro',cam:'refus.cam'};dessine();ouvrir('son');return}if(e==='acces'){s.refus={micro:'refus.acces'};dessine();avis(T('refus.acces'),{i:'microno',ton:'averti',ms:fige?1e8:9000});return}
 if(e==='hdr'){dessine();avis(T('refus.hdr'),{i:'image',ton:'averti',ms:9000});return}if(e==='pads'){s.pads=false;s.manette=true;dessine();avis(T('pads.non'),{i:'pad',ton:'averti',ms:9000});return}
 if(e==='mac'){s.mac=true;dessine();ouvrir('commandes');return}if(e==='quatre'){s.parc=[['studio','spectre',1],['montage','glacier',1],['attic','spectre',1],['station','glacier',1],['accueil','glacier',0]];s.ouverts=['studio','montage','attic'];dessine();ouvrir('ordi');return}
 if(e==='texte'){dessine();avis(T('ps.tapez'),{i:'clavier',ms:1e8,bas:true});return}if(e==='mur'){dessine();MU.innerHTML=`<p>${ic('oeil')}${E(T('ps.protege'))}</p>`;MU.hidden=false;return}if(e==='manetteC'){s.manette=true;dessine();ouvrir('commandes');return}if(e==='finC'){s.lien='coupe';dessine();modal('autre',{titre:T('ps.fin'),texte:T('ps.finT'),act:[[T('fermer'),'accueil'],[T('ps.encore'),'main','pr']]});return}
 if(e==='manette'){s.manette=true;dessine();ouvrir('commandes');s.manOuv=1;dessine();montreMan();return}
 
 if(e==='faible'){s.lien='faible';avis(T('fa.texte',s.debit||dAuto()),{titre:T('fa.titre'),i:'stats',ton:'averti',ms:fige?1e8:14000,act:[[T('fa.pourquoi'),'pourquoi'],[T('fa.alleger'),'alleger','','pr']]})}
 serie();dessine();if(e==='reprise')coupure(fige);if(e==='autre'){s.lien='coupe';dessine();modal('autre',{titre:T('au.titre',nom()),texte:T('au.texte'),act:[[T('au.accueil'),'accueil'],[T('au.main'),'main','pr']]})}}

/* ----- Télé : le focus se déplace selon la place des choses ----- */
const visible=()=>R.isConnected&&R.getClientRects().length>0;
function foyer(b,sansPan){if(!b)return;b.focus({preventScroll:true,focusVisible:true});const c=b.closest('.ks-corps');if(c){const r=b.getBoundingClientRect(),z=c.getBoundingClientRect(),k=c.offsetHeight/z.height;if(r.top<z.top+16)c.scrollTop-=(z.top+16-r.top)*k;if(r.bottom>z.bottom-16)c.scrollTop+=(r.bottom-z.bottom+16)*k}
 if(tele&&b.closest('.ks-barre')&&!sansPan){const v=b.dataset.a==='pan'&&b.getAttribute('aria-disabled')!=='true'?b.dataset.v:null;if(v!==s.pan){if(v)panneau(v,false);else{part(N,{vers:btnDe(s.pan),co:0});s.pan=s.sous=null;dessine()}}}if(tele)pied()}
function bouge(dx,dy){const a=document.activeElement,z=montre()?M:!KB.hidden&&KB.contains(a)?KB:null,L3=[...(z||R).querySelectorAll('button')].filter(b=>b.getClientRects().length&&!b.closest('.m-fantome,[inert]')&&(z||b.closest('.ks-barre,.ks-pan')));if(!R.contains(a)||!a.dataset.a)return foyer(L3[0]);
 const c=a.getBoundingClientRect(),dansPan=a.closest('.ks-pan');let m=null,d0=1e9;for(const b of L3){if(b===a)continue;const bp=b.closest('.ks-pan');if(!dansPan&&dx&&bp||dansPan&&dx&&!bp||!dansPan&&(tele?dy>0:dy<0))continue;const r=b.getBoundingClientRect(),av=dx?(dx>0?r.left-c.right:c.left-r.right):(dy>0?r.top-c.bottom:c.top-r.bottom);if(av<-3)continue;const ec=dx?Math.max(0,Math.max(r.top-c.bottom,c.top-r.bottom)):Math.max(0,Math.max(r.left-c.right,c.left-r.right));if(dx&&ec>2)continue;const d=av+ec*(dy?.6:3)+Math.abs(dx?r.top+r.height/2-c.top-c.height/2:r.left-c.left)*.04;if(d<d0){d0=d;m=b}}
 if(!m&&dansPan&&(tele?dy>0:dy<0))return fermeVers();if(m){bruit('notch');if(dansPan&&!m.closest('.ks-pan'))return fermeVers();foyer(m)}}
const fermeVers=()=>foyer(B.querySelector(`[data-v="${s.pan}"]`),true);
const permis=k=>!(con&&'COPRV'.includes(k)||web&&'CV'.includes(k)||inv()&&'OCR'.includes(k)||ami()&&'OR'.includes(k)||inv()&&s.droit==='spectateur'&&'VMP'.includes(k)||tele&&'FCV'.includes(k));
const ROLE={o:()=>s.pan==='ordi'?fermerPan():panneau('ordi'),d:'fin',f:'plein',r:()=>s.rec>=0?A.stopEnreg():A.enreg(),s:()=>s.pan==='stats'?fermerPan():panneau('stats'),v:()=>A.bascule('micro'),c:()=>A.bascule('cam'),m:()=>{if(con)return A.prendSouris();s.souris=s.souris==='jeu'?'bureau':'jeu';avis(T('s.'+s.souris),{i:'commandes'});dessine()},p:()=>{s.stylet=s.stylet==='p'?'s':'p';avis(`${T('stylet')} : ${T('st.'+s.stylet)}`,{i:'commandes'});dessine()},b:()=>s.ouvert?fermer():ouvrir(),'/':()=>montre()?fermeModal():modal('raccourcis')};
// Retour remonte d'un niveau. La combinaison de la manette, elle, ouvre le menu ou revient droit au jeu, d'où que l'on soit.
function remonte(){const a=document.activeElement;if(montre()){if(M.dataset.m==='raccourcis')fermeModal();else if(M.dataset.m==='absent')A.reste()}else if(s.clavier)A.kbFin();else if(s.pan&&!(tele&&B.contains(a)))fermerPan();else if(s.ouvert)fermer();else if(tele)ouvrir();else return false;return true}
function combinaison(){bruit('notch');if(montre()&&M.dataset.m!=='raccourcis')return;if(s.ouvert||montre()||tele&&s.clavier){if(montre()){rend=null;fermeModal()}if(s.clavier&&tele)A.kbFin();fermer();document.activeElement?.blur?.()}else{ouvrir();if(!tele)B.querySelector('button')?.focus({preventScroll:true,focusVisible:true})}}
const tenues=new Set();let tK=0,formee=false;const allume=()=>{for(const x of document.querySelectorAll('.ks-combo i'))x.classList.toggle('presse',tenues.has(+x.dataset.c))};
function appuie(i,on){if(on===tenues.has(i))return;on?tenues.add(i):tenues.delete(i);allume();if(tenues.size===4){if(!tK&&!formee)tK=setTimeout(()=>{tK=0;formee=true;combinaison();allume()},250)}else{clearTimeout(tK);tK=0;formee=false}}
const demo=()=>{[0,1,2,3].forEach(i=>appuie(i,true));setTimeout(()=>[0,1,2,3].forEach(i=>appuie(i,false)),420)};
// Vraie manette, si le navigateur en voit une : L1, R1, Start, Select, puis croix, stick, A et B quand le menu est ouvert.
let tG=0,av0={},rep=0;function manette(){tG=0;if(mort)return;const l=[...(navigator.getGamepads?.()||[])].filter(Boolean);if(!l.length){s.manette=false;[0,1,2,3].forEach(i=>appuie(i,false));return}tG=requestAnimationFrame(manette);
 if(!document.hasFocus()||!visible()){[0,1,2,3].forEach(i=>appuie(i,false));return}const b=i=>l.some(p=>p.buttons[i]?.pressed),ax=i=>l.reduce((v,p)=>Math.abs(p.axes[i]||0)>Math.abs(v)?p.axes[i]:v,0);[4,5,9,8].forEach((n,i)=>appuie(i,b(n)));
 const n={g:b(14)||ax(0)<-.6,d:b(15)||ax(0)>.6,h:b(12)||ax(1)<-.6,b:b(13)||ax(1)>.6,a:b(0),r:b(1)},t=performance.now(),neuf=k=>n[k]&&!av0[k];
 if((s.ouvert||montre()||!KB.hidden)&&!tenues.size){if(neuf('a'))document.activeElement?.closest?.('.ks')&&document.activeElement.click();else if(neuf('r'))remonte();else{const k=['g','d','h','b'].find(k=>n[k]);if(!k)rep=0;else if(neuf(k)||t>rep){rep=t+(neuf(k)?380:120);bouge(k==='g'?-1:k==='d'?1:0,k==='h'?-1:k==='b'?1:0)}}}av0=n}
const surManette=()=>{const n=!s.manette;s.manette=true;if(!tG)manette();if(n&&!tele&&!s.ouvert&&visible())arrivee()};addEventListener('gamepadconnected',surManette);if([...(navigator.getGamepads?.()||[])].some(Boolean)){s.manette=true;manette()}
function touche(e){if(!visible()||e.target.closest?.('#coque,.sc-tete'))return;
 if(e.ctrlKey&&e.altKey&&(e.shiftKey||e.metaKey)){const k=e.code==='Slash'||e.key==='/'||e.key===':'?'/':e.code.replace('Key','').toLowerCase(),f=ROLE[k];if(f&&permis(k.toUpperCase())){e.preventDefault();typeof f==='string'?A[f]():f()}return}
 if(e.metaKey||e.ctrlKey||e.altKey)return;const a=document.activeElement,fl={ArrowRight:[1,0],ArrowLeft:[-1,0],ArrowDown:[0,1],ArrowUp:[0,-1]}[e.key];
 if(e.key==='Escape'||tele&&e.key==='Backspace'){if(!remonte())return;e.preventDefault();e.stopPropagation();return}
 if(tele){if(!s.ouvert&&!montre()&&KB.hidden){if(fl||e.key==='Enter'){if(a&&R.contains(a)&&a.closest('.ks-avis'))return;e.preventDefault();ouvrir()}return}if(fl){e.preventDefault();e.stopPropagation();bouge(...fl)}else if(e.key==='Enter'&&a?.dataset?.a==='pan'&&a.closest('.ks-barre')){e.preventDefault();premier(N)}return}
 if(fl&&a===BO){e.preventDefault();e.stopPropagation();return auClavierB(fl)}
 if(fl&&R.contains(a)){const g2=a.closest('[role=radiogroup]');if(g2){e.preventDefault();e.stopPropagation();const l=[...g2.querySelectorAll('[role=radio]:not([aria-disabled=true])')],b=l[(l.indexOf(a)+(fl[0]||fl[1])+l.length)%l.length],k=cle(b);b.focus();b.click();R.querySelector(k)?.focus({preventScroll:true});return}
  if(a.closest('.ks-barre')&&(fl[0]||colonne||tact)){const l=[...B.querySelectorAll('button:not([aria-disabled=true])')];e.preventDefault();l[(l.indexOf(a)+(fl[0]||fl[1])+l.length)%l.length]?.focus({preventScroll:true})}else if(fl[1]>0&&a.closest('.ks-barre')&&s.pan)premier(N)}}
document.addEventListener('keydown',touche,true);

/* ----- Pointeur : le bord haut, le bouton, la poignée ----- */
const ech2=()=>{const r=R.getBoundingClientRect();return{r,k:R.clientWidth/r.width}};
const bord=e=>{if(!bur)return;const{r,k}=ech2(),x=(e.clientX-r.left)*k,y=(e.clientY-r.top)*k,W=R.clientWidth;if(colonne&&Math.hypot(x-BO.offsetLeft-PT/2,y-BO.offsetTop-PT/2)<150)eveille();if(e.pointerType==='touch'||colonne)return;R.classList.add('bouge');clearTimeout(bord.t);bord.t=setTimeout(()=>R.classList.remove('bouge'),1600);
 const dans=y>=0&&y<=8&&Math.abs(x-W/2)<Math.min(520,W/2)&&!e.buttons;if(dans&&!s.ouvert&&s.lien!=='coupe'){tO||=setTimeout(()=>{tO=0;ouvrir()},420)}else if(!dans){clearTimeout(tO);tO=0}
 if(s.ouvert&&!s.pan&&!o.fige){if(y>B.offsetHeight+24&&!B.contains(document.activeElement?.matches?.(':focus-visible')?document.activeElement:null)){tF||=setTimeout(()=>{tF=0;if(!s.pan)fermer()},400)}else{clearTimeout(tF);tF=0}}};
el.addEventListener('pointermove',bord);
if(BO){let d=null;BO.addEventListener('focus',eveille);BO.addEventListener('blur',eveille);
 BO.addEventListener('pointerdown',e=>{const{r,k}=ech2(),b=BO.getBoundingClientRect();BO._g=false;BO.getAnimations().forEach(a=>a.cancel());BO.style.left=(b.left-r.left)*k+'px';BO.style.top=(b.top-r.top)*k+'px';d={x:e.clientX,y:e.clientY,l:BO.offsetLeft,t:BO.offsetTop,k,p:[[e.timeStamp,e.clientX,e.clientY]]};BO.setPointerCapture(e.pointerId);eveille()});
 BO.addEventListener('pointermove',e=>{if(!d)return;const x=(e.clientX-d.x)*d.k,y=(e.clientY-d.y)*d.k;if(Math.hypot(x,y)<5&&!BO._g)return;if(!BO._g){BO._g=true;BO.classList.add('tient');if(s.ouvert)fermer()}d.p=[...d.p.slice(-5),[e.timeStamp,e.clientX,e.clientY]];BO.style.left=borne(d.l+x,4,R.clientWidth-PT-4)+'px';BO.style.top=borne(d.t+y,4,R.clientHeight-PT-4)+'px';eveille()});
 const lache=e=>{if(!d)return;const p=d.p[0],q3=d.p.at(-1),dt=Math.max(16,q3[0]-p[0]),k=d.k,vif=e.timeStamp-q3[0]<80;d=null;BO.classList.remove('tient');if(BO._g)jette(vif?(q3[1]-p[1])*k/dt:0,vif?(q3[2]-p[2])*k/dt:0);else range()};BO.addEventListener('pointerup',lache);BO.addEventListener('pointercancel',lache)}
if(PO){let d=null;PO.addEventListener('pointerdown',e=>{const{k}=ech2();d={y:e.clientY,t:PO.offsetTop,k,m:0}});addEventListener('pointermove',e=>{if(!d)return;const y=(e.clientY-d.y)*d.k;if(Math.abs(y)>6)d.m=1;if(d.m)PO.style.top=borne(d.t+y,8,R.clientHeight-PO.offsetHeight-8)+'px'});addEventListener('pointerup',()=>{if(d?.m)PO.addEventListener('click',e=>e.stopPropagation(),{capture:true,once:true});d=null});
 let g3=null;B.addEventListener('pointerdown',e=>{g3=e.target.closest('input')?null:[e.clientX,e.clientY]});B.addEventListener('pointerup',e=>{if(g3&&e.clientX-g3[0]>70&&Math.abs(e.clientY-g3[1])<50)fermer();g3=null})}
if(tele)R.addEventListener('pointerover',e=>{const b=e.target.closest('.ks-barre .ks-b,.ks-pan button');if(b&&b!==document.activeElement&&e.pointerType==='mouse'&&(e.movementX||e.movementY))foyer(b)});

/* ----- Chaque seconde ----- */
const vif=(k,v)=>{for(const x of R.querySelectorAll(`[data-vif="${k}"]`))x.textContent=v};
const horloge=o.fige?0:setInterval(()=>{if(!visible())return;if(s.rec>=0){s.rec++;vif('rec',mn(s.rec))}if(s.lien==='coupe')return;ch=chaine();lat=[...lat.slice(1),tot(ch)];dbs=[...dbs.slice(1),deb()*(.82+al()*.15)];vif('ms',T('ms',nb(lat[30])));vif('gros',nb(lat[30]));for(const x of R.querySelectorAll('.ks-gph'))if(!x.matches(':hover'))courbe(x,x.dataset.g);
 const c=R.querySelector('.ks-casc');if(c&&!c.matches(':hover')){const d=document.createElement('div');d.innerHTML=PAN.stats();c.replaceWith(d.querySelector('.ks-casc'))}},1000);
const surLangue=()=>{auClavier();if(montre()&&M.dataset.m==='raccourcis')M.innerHTML=raccH();dessine()};document.addEventListener('langue',surLangue);
const ro=new ResizeObserver(()=>{if(mort)return;range();if(s.ouvert)dessine()});ro.observe(R);const surPolices=()=>{if(!mort&&s.ouvert)dessine()};document.fonts?.addEventListener('loadingdone',surPolices); // une police qui arrive change les largeurs

if(tele)R.addEventListener('focusin',pied);auClavier();auPad();dessine();range();eveille();
return{ouvrir,fermer,panneau,situation,arrivee,combinaison:demo,champ:auChamp,
 // premier avis demandé par une scène, sans icône : c'est celui de l'arrivée
 avis(x,op={}){!op.i&&!op.titre&&!op.act&&!R._arr?(R._arr=true,arrivee(x)):avis(x,op)},modal,taille(d2){s.dim=d2;if(s.ouvert)dessine()},el:R,etat:s,dessine(){auClavier();auPad();dessine()},
 teinte(x){R.dataset.teinte=x;if(BO&&!con)BO.querySelector('.sym').outerHTML=symbole('link',x);dessine()},
 detruire(){mort=true;clearInterval(horloge);clearInterval(tC);clearInterval(tI);cancelAnimationFrame(tG);removeEventListener('choix',surChoix);document.fonts?.removeEventListener('loadingdone',surPolices);removeEventListener('gamepadconnected',surManette);for(const x of[tB,tK,tP,tR,tA,tF,tO,...tS])clearTimeout(x);document.removeEventListener('keydown',touche,true);document.removeEventListener('langue',surLangue);el.removeEventListener('pointermove',bord);ro.disconnect();R.remove()}}
}
window.Session={monter};
})();

/* ===== La scène « Session » de la maquette : un appareil, un usage, une situation ===== */
{
const sc=document.querySelector('[data-scene=session]');
if(sc){
const S=(k,n)=>{const s=window.TEXTES_SESSION[window.langue()==='en'?'en':'fr'][k];return n===undefined?s:s.replace('{n}',n)},par=new URLSearchParams(location.search);
const APP={bureau:[1280,800,'bureau'],etroit:[1280,800,'bureau'],tablette:[1180,820,'tactile'],telephone:[844,390,'tactile'],debout:[390,844,'tactile'],tele:[1920,1080,'tele']};
// situation → les appareils où elle a un sens, le premier étant celui qu'on montre d'office
const TB=['tablette','telephone','debout'],FE=['etroit'],GR=[['normal','invite','ami','enregistrement','absent','absentInv','absentRec','autre'],['faible','reprise','directe','relais'],['taille','tailleNon','agrandir','agrandirNon'],['ecran','suite','manette','quatre','ecrans'],['micro','acces','hdr','pads','mac'],['champ','champweb','verrou'],['partie','partieC','partieT','partieM','partieF']],OU={taille:FE,tailleNon:FE,champ:TB,champweb:TB,verrou:TB,partieC:['bureau','tele'],partieT:['bureau'],ecrans:['bureau'],mac:['bureau']};
const EN_FR=()=>window.langue()!=='en';
let d=par.get('appareil')||'bureau',arret=[],accord=false,u=par.get('usage')||'jeu',e=par.get('etat')||'normal',H=null;
if(d==='bouton'){d='bureau';window.CHOIX.pose('menu','bouton')}if(par.get('menu'))window.CHOIX.pose('menu',par.get('menu'));if(!APP[d])d='bureau';if(OU[e]&&!OU[e].includes(d))d=OU[e][0];
const pc=()=>{const f=window.langue()!=='en',r=f?[['Poste','Prévu','Dépensé','Reste'],['Lumière','4 200 €','3 860 €','340 €'],['Décor','2 900 €','2 150 €','750 €'],['Son','1 800 €','1 620 €','180 €'],['Repas','1 350 €','940 €','410 €'],['Total','10 250 €','8 570 €','1 680 €']]:[['Item','Planned','Spent','Left'],['Lighting','€4,200','€3,860','€340'],['Set','€2,900','€2,150','€750'],['Sound','€1,800','€1,620','€180'],['Meals','€1,350','€940','€410'],['Total','€10,250','€8,570','€1,680']];
 return`<div class="sc-pc"><div class="sc-doc"><header><b>${f?'Tournage du 14 janvier':'Shoot on 14 January'}</b><span>${f?'Fichier':'File'}</span><span>${f?'Édition':'Edit'}</span><span>${f?'Affichage':'View'}</span></header><article><h1>${f?'Tournage du 14 janvier':'Shoot on 14 January'}</h1><p>${f?'Rendez-vous à 8 h au studio. Le camion de lumière arrive une demi-heure plus tôt, prévoir quelqu’un pour ouvrir le portail.':'Meet at 8:00 at the studio. The lighting van arrives half an hour earlier, someone should be there to open the gate.'}</p><h2>${f?'Matin':'Morning'}</h2><ul><li>${f?'Installation du décor, puis essais de lumière':'Build the set, then lighting tests'}</li><li>${f?'Premier plan à 10 h, face à la fenêtre':'First shot at 10:00, facing the window'}</li><li>${f?'Son direct : couper la ventilation':'Live sound: turn off the ventilation'}</li></ul><h2>${f?'Après-midi':'Afternoon'}</h2><ul><li>${f?'Plans de détail sur la maquette':'Close-ups of the model'}</li><li>${f?'Montage d’un premier bout à bout le soir':'First rough cut in the evening'}</li></ul><h2>${f?'À ne pas oublier':'Do not forget'}</h2><p>${f?'Les deux cartes mémoire de secours sont dans la mallette grise. Copier les fichiers sur le poste de montage avant de partir.':'Both spare memory cards are in the grey case. Copy the files to the editing workstation before leaving.'}</p>${CH()?`<span data-champ="texte" data-vide="${f?'Ajouter une note':'Add a note'}"></span>`:''}</article></div>
 <div class="sc-tab ${CH()?'haute':''}"><header><b>${f?'Budget':'Budget'}</b><span>${f?'Données':'Data'}</span>${CH()?'':`<span>${f?'Formules':'Formulas'}</span>`}${CH()?`<span data-champ="texte" data-vide="${f?'Rechercher':'Search'}"></span>`:''}</header><table>${r.map((l,i)=>`<tr class="${i===5?'so':''}">${l.map(x=>i?`<td>${x}</td>`:`<th>${x}</th>`).join('')}</tr>`).join('')}</table><div class="ch">${[92,74,90,70,84].map(h=>`<i style="height:${h}%"></i>`).join('')}</div></div>
 <div class="sc-bar"><i></i><i></i><i></i><i></i><span>18:24</span></div></div>`};
const CH=()=>['champ','champweb','verrou'].includes(e),PS=()=>e.startsWith('partie');
const verrou=()=>`<div class="sc-ver"><span class="rond">C</span><b>Camille</b><span data-champ="pin" data-vide="${EN_FR()?'Code PIN':'PIN'}"></span><small>${EN_FR()?'Tapez votre code PIN':'Enter your PIN'}</small></div>`;
const vue=()=>e==='verrou'?verrou():u==='clair'||CH()?pc():`<img src="img/${PS()?'jeu2':u==='jeu'?'jeu':'pro2'}.webp" alt="" draggable="false">`; // ?usage=clair : un écran blanc, pour éprouver le contraste
sc.innerHTML='<div class="sc-tete"></div><div class="sc-zone"><div class="sc-boite"><div class="sc-app"></div></div></div>';
const TT=sc.querySelector('.sc-tete'),Z=sc.querySelector('.sc-zone'),BT=sc.querySelector('.sc-boite'),AP=sc.querySelector('.sc-app');
const ap=v=>`<svg class="ks-ap" viewBox="0 0 104 62" aria-hidden="true"><path d="M2 2h100v58H2z" fill="none" stroke="currentColor" stroke-width="4"/><path fill="currentColor" d="${v==='barre'?'M18 2h68v11l-6 6H18z':'M12 12h20v14l-6 6H12z'}"/></svg>`;
const NC=['L1','R1','Start','Select'],combo=()=>`<span class="ks-combo" aria-hidden="true">${NC.map((x,i)=>`${i?'<u>+</u>':''}<i class="c${i}" data-c="${i}">${x}</i>`).join('')}</span>`;
const nomMenu=(v,i)=>{try{return t('rg').v.menu[i]}catch{return S('me.'+v)}};
const tete=()=>{const m=window.CHOIX.lis('menu','barre'),a=APP[d][2];TT.innerHTML=`<div role="group" aria-label="${S('sc.appareil')}">${Object.keys(APP).map(k=>`<button type="button" data-d="${k}" aria-pressed="${k===d}">${S('sc.a.'+k)}</button>`).join('')}</div>${a==='bureau'?`<div role="group" aria-label="${S('sc.menu')}">${['barre','bouton'].map((v,i)=>`<button type="button" class="sc-mm" data-m="${v}" aria-pressed="${m===v}">${ap(v)}${nomMenu(v,i)}</button>`).join('')}</div>`:''}<select aria-label="${S('sc.etat')}">${GR.map((l,i)=>`<optgroup label="${S('sc.o.'+i)}">${l.map(k=>`<option value="${k}" ${k===e?'selected':''}>${S('sc.e.'+k)}</option>`).join('')}</optgroup>`).join('')}</select><div role="group" aria-label="${S('sc.contexte')}">${['jeu','travail'].map(k=>`<button type="button" data-u="${k}" aria-pressed="${k===u}">${S('sc.'+k)}</button>`).join('')}</div><button type="button" class="go">${S('sc.ouvrir')}</button>${a==='tele'?`<button type="button" class="sc-joue" aria-label="${S('sc.combo')} : L1 + R1 + Start + Select">${S('sc.combo')} ${combo()}</button>`:''}<p>${S('sc.h.'+(['champ','champweb','verrou'].includes(e)?e.replace('web',''):FE.includes(d)&&e.startsWith('taille')?'taille':a==='bureau'&&m==='bouton'?'bouton':a))}</p>`};
const cale=()=>{const[w,h]=APP[d],k=Math.min(1.3,(Z.clientWidth-28)/w,(Z.clientHeight-12)/h);if(k<=0)return;AP.style.cssText=`width:${w}px;height:${h}px;transform:scale(${k})`;BT.style.cssText=`width:${w*k}px;height:${h*k}px`;for(const p of AP.querySelectorAll('.sc-pc')){const c=p.parentNode,z=(d==='debout'?Math.min:Math.max)(c.clientWidth/1280,c.clientHeight/800);p.style.transform=`scale(${z}) translate(-50%,-50%)`}};
const apres=(f,ms)=>arret.push(setTimeout(f,ms));
const monte=()=>{arret.forEach(clearTimeout);arret=[];accord=false;ch=tl=null;H?.detruire();AP.dataset.d=d;AP.classList.remove('fini');const a=APP[d][2],tr=u!=='jeu',nom=()=>S(e==='invite'||e==='ami'?'sc.pc':tr?'sc.poste':'sc.pc');
 AP.innerHTML=`<div class="sc-vue">${vue()}</div>${d==='etroit'?`<div class="sc-fen"><div class="sc-vue">${tr?'<img src="img/pro2.webp" alt="">':'<img src="img/jeu.webp" alt="">'}</div></div>`:''}<div class="sc-fini"><h2>${S('sc.fini')}</h2><button type="button" class="ks-bt pr" style="background:#6D5BFF;color:#fff">${S('sc.encore')}</button></div>`;
 if(d==='etroit'){AP.querySelector('.sc-vue').innerHTML=pc();AP.querySelector('.sc-fen').insertAdjacentHTML('beforeend','<i class="sc-gr d"></i><i class="sc-gr b"></i><i class="sc-gr c" tabindex="0" role="slider" aria-valuenow="853" aria-label="'+S('sc.e.taille')+'"></i>')}vides();
 const ou=d==='etroit'?AP.querySelector('.sc-fen'):AP;H=window.Session.monter(ou,{appareil:a,teinte:PS()?'rubis':tr?'glacier':'spectre',nom:PS()?()=>S('sc.ps'):nom,...(PS()?{console:{compte:'Camille_K',modele:'PS5',hdr:true}}:{}),web:e==='champweb',prof:tr?1:0,...(d==='etroit'?{etat:{def:3}}:{}),libre:true,fige:par.has('fige'),quitter(v){AP.querySelector('.sc-fini h2').textContent=S(v==='absent'?'sc.absent':'sc.fini');AP.classList.add('fini');AP.querySelector('.sc-fini button').focus({preventScroll:true})}});
 window.Session.active=H;tete();cale();const fg=par.has('fige');if(e==='ecrans')return ecrans();if(PS()){const q={partieC:'manetteC',partieT:'texte',partieM:'mur',partieF:'finC'}[e];if(q)H.situation(q,fg);else if(!fg)apres(()=>H?.arrivee(),600);return}
 if(CH()){const c=AP.querySelector('[data-champ=pin]');if(c)apres(()=>touche(c),fg?0:900)}else if(e.startsWith('taille')){if(!fg)apres(joueTaille,900)}else if(e!=='normal')H.situation(e,fg);else if(a==='tele'&&!fg)apres(()=>H?.arrivee(),700)};
/* Les champs du faux ordinateur : un toucher y met le curseur, un toucher à côté l'en retire. L'image monte pour garder le champ en vue. */
const vides=()=>AP.querySelectorAll('[data-champ]').forEach(c=>{c.textContent=c.dataset.vide});
let ch=null;const ecrit=()=>{if(!ch)return;const v=ch._v||'';if(ch.dataset.champ==='pin')ch.innerHTML='<i></i>'.repeat(v.length);else ch.textContent=v};
const touche=c=>{if(ch===c)return;if(ch){ch.classList.remove('la');if(!ch._v)ch.textContent=ch.dataset.vide}ch=c;if(c){c.classList.add('la');ecrit()}const z=AP.getBoundingClientRect(),q=c?.getBoundingClientRect(),k=z.width/AP.offsetWidth;H?.champ(c?.dataset.champ,...(q?[(q.right-z.left)/k-138,(q.bottom-z.top)/k+8]:[]))};
AP.addEventListener('pointerdown',x=>{if(!CH()||x.target.closest('.ks *'))return;touche(x.target.closest('[data-champ]'))});
AP.addEventListener('ks-touche',x=>{if(!ch)return;const k=x.detail;let v=ch._v||'';if(k==='⌫')v=v.slice(0,-1);else if(k==='⏎'){if(ch.dataset.champ==='pin'){if(v.length<4)return;touche(null);e='champ';AP.querySelector('.sc-vue').innerHTML=pc();vides();cale();tete();return}return touche(null)}else if(ch.dataset.champ==='pin'){if(/^\d$/.test(k)&&v.length<8)v+=k}else if([...k].length===1)v+=k;else if(/^(espace|space)$/.test(k))v+=' ';ch._v=v;ecrit()});
AP.addEventListener('ks-clavier',x=>{const v=AP.querySelector('.sc-vue');if(!v)return;const k=AP.getBoundingClientRect().width/AP.offsetWidth;let y=0;if(x.detail&&ch){const b=(ch.getBoundingClientRect().bottom-v.getBoundingClientRect().top)/k;y=Math.max(0,b+18-(AP.offsetHeight-(d==='tablette'&&ch.dataset.champ==='pin'?0:x.detail)))}v.style.translate=`0 ${-y}px`});
/* Trois écrans : l'image vient d'abord sur le principal ; un écran que l'ordinateur n'a pas pu créer garde son fond et le dit. */
function ecrans(){H.detruire();H=window.Session.active=null;AP.innerHTML=`<div class="sc-3">${[0,1,2].map(i=>`<div class="sc-e e${i}"><div class="sc-vue"><img src="img/${['pro','pro2','jeu'][i]}.webp" alt=""></div>${i===1?`<p class="sc-c"><b>${S('sc.poste')}</b><span role="status">${S('ecr.images')}</span></p>`:''}${i===2?`<p class="sc-n" hidden>${S('ecr.non')}</p>`:''}</div>`).join('')}</div>`;const E3=[...AP.querySelectorAll('.sc-e')],va=i=>{const v=E3[i].querySelector('.sc-vue');v.classList.add('la');window.Mouv.ouvre(v,{items:[],ms:420});E3[i].querySelector('.sc-c')?.remove()};
 if(par.has('fige')){va(0);va(1);E3[2].querySelector('.sc-n').hidden=false;return}apres(()=>va(1),1500);apres(()=>va(0),1900);apres(()=>{E3[2].querySelector('.sc-n').hidden=false},3000)}
/* La fenêtre qu'on redimensionne : la dernière image est étirée pendant le geste ; à la fin, la nouvelle arrive, nette, derrière un front de lumière. */
let tl=null;const fen=()=>AP.querySelector('.sc-fen'),px=n=>Math.round(n/2)*4,L2=(w,h)=>`${px(w)}\u00a0×\u00a0${px(h)}`;
const saisit=()=>{const f=fen(),v=f.querySelector('.sc-vue'),i=v.querySelector('img');f.querySelectorAll('.sc-vue.neuve').forEach(n=>n.remove());v.classList.remove('bandes');tl={w:f.offsetWidth,h:f.offsetHeight,i,v};i.style.width=tl.w+'px';i.style.height=tl.h+'px';v.classList.add('fige');f.querySelector('.sc-dim')?.remove();f.insertAdjacentHTML('beforeend','<span class="sc-dim"></span>')};
const tire=(w,h)=>{const f=fen();w=borne(w,740,930);h=borne(h,440,600);f.style.width=w+'px';f.style.height=h+'px';tl.i.style.transform=`scale(${w/tl.w},${h/tl.h})`;f.querySelector('.sc-dim').textContent=L2(w,h)};
const relache=()=>{const f=fen(),z=tl,w=f.offsetWidth,h=f.offsetHeight;if(!z||w===z.w&&h===z.h){z?.v.classList.remove('fige');z&&(z.i.style.cssText='');f?.querySelector('.sc-dim')?.remove();return}
 const net=()=>{z.v.classList.remove('fige');z.i.style.cssText=''},retire=()=>f.querySelector('.sc-dim')?.remove();
 const adapte=()=>apres(()=>{if(!f.isConnected)return;retire();if(e==='tailleNon'){net();z.v.classList.add('bandes');H.avis(S('taille.echec',L2(z.w,z.h)),{i:'image',ton:'averti',ms:6000});return}
  const n=z.v.cloneNode(true);n.className='sc-vue neuve';n.querySelector('img').style.cssText='';z.v.after(n);H.taille([px(w),px(h),120]);window.Mouv.ouvre(n,{items:[],ms:420}).then(()=>{net();n.remove()})},650);
 if(u==='jeu'&&!accord)H.avis(S('taille.jeu'),{titre:S('taille.avis'),i:'image',ms:20000,act:[[S('taille.non'),()=>{retire();net();z.v.classList.add('bandes')}],[S('taille.oui'),()=>{accord=true;adapte()},'','pr']]});else adapte()};
const joueTaille=()=>{if(d!=='etroit'||!fen())return;saisit();const w0=tl.w,h0=tl.h,t0=performance.now(),pas=()=>{if(!fen()||!tl)return;const p=Math.min(1,(performance.now()-t0)/900),q=p*p*(3-2*p);tire(w0+(w0>890?-90:77)*q,h0+(w0>890?70:-73)*q);p<1?requestAnimationFrame(pas):relache()};pas()};
AP.addEventListener('pointerdown',x=>{const g=x.target.closest('.sc-gr');if(!g)return;x.preventDefault();const k=AP.getBoundingClientRect().width/AP.offsetWidth;saisit();const{w,h}=tl,mv=y=>tire(g.matches('.b')?w:w+(y.clientX-x.clientX)/k,g.matches('.d')?h:h+(y.clientY-x.clientY)/k);g.setPointerCapture(x.pointerId);g.onpointermove=mv;g.onpointerup=g.onpointercancel=()=>{g.onpointermove=g.onpointerup=g.onpointercancel=null;relache()}});
AP.addEventListener('keydown',x=>{const f=x.target.matches?.('.sc-gr')&&{ArrowRight:[24,0],ArrowLeft:[-24,0],ArrowDown:[0,24],ArrowUp:[0,-24]}[x.key];if(!f)return;x.preventDefault();if(!tl||!tl.v.classList.contains('fige'))saisit();tire(fen().offsetWidth+f[0],fen().offsetHeight+f[1]);clearTimeout(tl.t);tl.t=setTimeout(relache,600)});
addEventListener('choix',x=>{if(x.detail.k==='menu'&&sc.classList.contains('on')&&H)tete()});
TT.addEventListener('click',x=>{const b=x.target.closest('button');if(!b)return;if(b.dataset.d){d=b.dataset.d;if(OU[e]&&!OU[e].includes(d))e='normal';monte()}else if(b.dataset.m)window.CHOIX.pose('menu',b.dataset.m);else if(b.classList.contains('sc-joue'))H.combinaison();else if(b.dataset.u){u=b.dataset.u;monte()}else{if(AP.classList.contains('fini'))monte();H?.ouvrir()}});
TT.addEventListener('change',x=>{e=x.target.value;if(OU[e]&&!OU[e].includes(d))d=OU[e][0];monte()});
AP.addEventListener('click',x=>{if(x.target.closest('.sc-fini button')){e='normal';monte()}});
new ResizeObserver(cale).observe(Z);document.addEventListener('langue',()=>{if(sc.classList.contains('on'))monte()});
sc.addEventListener('montre',monte);sc.addEventListener('cache',()=>{arret.forEach(clearTimeout);H?.detruire();H=null;ch=null});
}}
