/* Installer Link : fenêtre Windows, image disque du Mac, logithèque ou paquet Linux, puis le même premier lancement.
   Cousin de l'installateur de la Station (mêmes composants i-*, mêmes mots). Le bloc s'allume avec la copie réelle ;
   la fin n'est pas « Terminer » mais un ordinateur trouvé, que l'on ouvre d'un clic. */
// Commandes de la maquette, hors de l'interface dessinée. gr : [{k,nom,v,vals:[[id,texte]],sel}]
const yOutils=gr=>gr.map(g=>g.html||(g.sel?`<label class="y-sel"><span>${ech(g.nom)}</span><select data-k="${g.k}">${g.vals.map(([i,n])=>`<option value="${i}" ${i===g.v?'selected':''}>${ech(n)}</option>`).join('')}</select></label>`
 :`<div class="y-gr" role="radiogroup" aria-label="${ech(g.nom)}">${g.vals.map(([i,n])=>`<button type="button" role="radio" aria-checked="${i===g.v}" tabindex="${i===g.v?0:-1}" data-a="outil" data-v="${g.k}:${i}">${ech(n)}</button>`).join('')}</div>`)).join('');
// Icône d'app : tuile d'encre et symbole. Sous 32 px, deux aplats à la place des facettes.
const yApp=(prod,px,c='')=>`<span class="y-app ${px<32?'mini':''} ${c}" style="--p:${px}px" aria-hidden="true">${px<32?`<svg viewBox="-1 -1 50 50"><path fill="${prod==='station'?'#9A8CFF':'#E3EDF0'}" d="${S_MG}"/><path fill="${prod==='link'?'#9A8CFF':'#E3EDF0'}" d="${S_BD}"/></svg>`:symbole(prod,'spectre')}</span>`;
// Barre de titre générique de chaque système : aucune marque
const yTitre=(os,titre,ico='')=>`<header class="y-tb ${os}">${os==='mac'?'<span class="feux" aria-hidden="true"><i></i><i></i><i></i></span>':''}<span class="y-tn">${os==='win'?ico:''}${ech(titre)}</span>${os==='mac'?'':`<span class="y-tbb" aria-hidden="true">${os==='gnome'?'':'<i class="min"></i>'}<i class="fer"></i></span>`}</header>`;
{
const sc=$('[data-scene=linkinstall]'),E=$('.ecran',sc);E.classList.add('y-ecran');
E.innerHTML=`<div class="y-outils"></div><div class="y-bureau"><div class="y-zone"></div><section class="y-fen y-inst"><div class="y-tete"></div><div class="y-scene"></div><div class="i-bas y-bas" aria-live="polite"></div><div class="y-ui"></div><div class="y-sess"></div></section><div class="y-dial"></div></div>`;
const O=$('.y-outils',E),Z=$('.y-zone',E),F=$('.y-inst',E),TB=$('.y-tete',E),U=$('.y-ui',E),BA=$('.y-bas',E),SE=$('.y-sess',E),D=$('.y-dial',E),V={x:214,y:326,s:262};
const B=new Bloc($('.y-scene',E),{fixe:true,etat:'eteint'}).suit(F,7);B.el.classList.add('partiel');
const SITU={win:['neuf','rien','maj','reparer','ouverte','tetue','place'],mac:['image','lancement','dansimage','refus','rien'],linux:['logi','cmd','lancement','rien']};
const DEPART={neuf:'bienvenue',rien:'ordis',maj:'maj',reparer:'deja',ouverte:'ouverte',tetue:'ouverte',place:'place',image:'image',lancement:'',dansimage:'copier',refus:'refus',logi:'logi',cmd:'cmd'};
const VA='0.13.5',VB='0.90',PAS={win:['bienvenue','compte','ordis'],mac:['reseau','compte','ordis'],linux:['compte','ordis']};
let os='win',situ='neuf',s={},file=0,copie=0;
const vivant=j=>j===file,T=yt;
const neuf=v=>({vue:v,ctl:'pret',det:false,opt:false,session:true,bureau:false,pct:0,copie:false,compte:'',cherche:false,rien:situ==='rien',reveil:0,qui:'pc',garder:true,machine:0,copieOk:'',logi:0,non:situ==='tetue'});
const etape=()=>PAS[os].indexOf({code:'ordis',refus:'reseau'}[s.vue]||s.vue);
const entete=()=>{const e=etape();return e<0?'':`<ol class="i-pas y-pas">${PAS[os].map((n,i)=>`<li class="${i<e?'fait':i===e?'la':''}" ${i===e?'aria-current="step"':''}>${voyant(i<e?'':i===e?'veille':'eteint')}<span>${ech(T('p.'+n))}</span></li>`).join('')}</ol>`};
const h=(t,x='')=>`<h1>${ech(t)}</h1>${x?`<p class="i-lead">${ech(x)}</p>`:''}`;
const autre=(t,x,a,p='suite')=>`<button type="button" class="i-autre" data-a="${a}"><span><b>${ech(t)}</b><small class="d2">${ech(x)}</small></span>${picto(p)}</button>`;
const nomOrdi=k=>yt(k),detail=(n,val,ouvre,ferme)=>`<button type="button" data-a="det" aria-expanded="${s.det}">${voyant('')}<b>${ech(n)}</b><span>${ech(s.det?ferme:ouvre)}</span>${picto('bas')}</button>`;
function ligne(k,sys,on){const r=k==='grenier'&&s.reveil;return`<li>${petit('spectre',on?'pret':'eteint')}<div><b>${ech(yt(k))}</b><small>${voyant(on?'':r===1?'veille':'eteint')}${ech(on?T('d.enligne'):r===1?T('lk.par',{n:yt('mac')}):T('d.horsligne'))} <i>${sys}</i></small></div>${on?bt(T('d.connecter'),'connecter',k==='pc'?'pr':'','',k):bt(T(r===1?'d.reveil':'d.reveiller'),'reveiller','','','').replace('<button',r===1?'<button disabled':'<button')}</li>`}
const vues={
 bienvenue:()=>`${h(T('b.titre'),s.opt||s.det?'':T('b.texte'))}
 ${s.opt?`<div class="i-opts y-opts"><p class="d2">${ech(T('op.texte'))}</p><ul data-defile><li><div><b>${ech(T('op.dossier'))}</b><small class="mono">C:\\Users\\Camille\\…\\Programs\\KyberNow</small></div>${bt(T('op.changer'),'rien','pt')}</li><li><div><b>${ech(T('op.session'))}</b><small>${ech(T('op.sessionT'))}</small></div>${inter(T('op.session'),s.session,'session')}</li><li><div><b>${ech(T('op.bureau'))}</b><small>${ech(T('op.bureauT'))}</small></div>${inter(T('op.bureau'),s.bureau,'bureau')}</li></ul></div>`
 :`<div class="i-ctl">${s.ctl==='cours'?`<button type="button" disabled>${voyant('veille')}<b>${ech(T('c.cours'))}</b></button>`:detail(T('c.pret'),'',T('c.voir'),T('c.cacher'))}${s.det?`<dl class="monte">${[1,2,3,4,5,6].map(i=>`<div><dt>${ech(T('c.l'+i))}</dt><dd>${ech(T('c.v'+i))}</dd></div>`).join('')}</dl>`:''}</div>`}
 <div class="i-act">${bt(T('b.installer'),'installer','pr gr')}${bt(T(s.opt?'b.masquer':'b.options'),'options','nu','reglages')}</div>${s.opt||s.det?'':`<p class="i-note d2">${ech(T('b.note'))}</p>`}`,
 compte:()=>`${h(T('a.titre'),T('a.texte'))}
 <div class="i-acces y-acces"><section>${s.compte==='attente'?`<p class="i-att">${voyant('veille')} <span>${ech(T('a.attente'))}</span></p>`:s.compte==='ok'?`<p class="i-att ok">${voyant('')} <b>${ech(T('a.ok'))}</b></p>`:`<div class="i-act">${bt(T('a.connecter'),'compte','pr gr')}${bt(T('a.creer'),'compte','nu')}</div>`}
 <small class="d2">${ech(T('a.aide'))}</small><button type="button" class="lien y-pt" data-a="versRelais"><span>${ech(T('a.relais'))}</span></button></section>
 <section>${autre(T('a.sans'),T('a.sansT'),'sans')}</section></div>`,
 ordis:()=>s.cherche?`${h(T('d.cherche'))}<p class="i-att">${voyant('veille')} <span>${ech(T('p.reseau'))}</span></p>`
 :s.rien?`${h(T('r.titre'),T('r.texte'))}<div class="i-act">${bt(T('r.encore'),'encore','pr gr')}</div><div class="i-acces y-acces y-serre"><section>${autre(T('r.adresse'),T('r.adresseT'),'versAdresse')}</section><section>${autre(T('r.code'),T('r.codeT'),'versCode')}</section><section>${autre(T('r.station'),T('r.stationT'),'versStation','biais')}</section></div>`
 :`${h(T(s.compte==='ok'?'d.trois':'d.deux'),T('d.texte'))}<ul class="y-ordis">${ligne('pc','Windows 11 Pro',1)}${ligne('mac','macOS 26',1)}${s.compte==='ok'?ligne('grenier','Ubuntu 24.04',s.reveil===2):''}</ul>
 <div class="i-act y-fin">${bt(T('d.ouvrir'),'versLink','')}${bt(T('d.autre'),'versAjout','nu','plus')}</div>${os==='mac'?`<div class="i-conf y-conf"><div><b>${ech(T('op.session'))}</b><small class="d2">${ech(T('op.sessionM'))}</small></div>${inter(T('op.session'),s.session,'session')}</div>`:`<p class="i-note d2">${ech(T(os==='linux'?'d.noteL':'d.note'))}</p>`}`,
 code:()=>`${h(T('k.titre'),T('k.texte',{n:yt(s.qui)}))}<div class="i-code"><small>${ech(T('k.code'))}</small>${tuiles('482 913')}</div><p class="i-att y-att2">${voyant('veille')} <span><b>${ech(T('k.attente',{n:yt(s.qui)}))}</b><small class="d2">${ech(T('k.une'))}</small></span></p><div class="i-act">${bt(T('k.annuler'),'annuler','gr')}${bt(T('k.compte',{n:yt(s.qui)}),'versCompte','nu')}</div>`,
 maj:()=>`${h(T('m.titre'),T('m.texte',{a:VA,b:VB}))}<div class="i-act">${bt(T('m.bouton'),'majgo','pr gr')}${bt(T('m.nouv'),'rien','nu')}</div>`,
 majcours:()=>`${h(T('m.cours'),T('m.coursT'))}<div class="y-prog" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${Math.round(s.pct)}"><i style="scale:${(s.pct/100).toFixed(3)} 1"></i></div><p class="i-note d2 y-tache">${ech(tache())}</p>`,
 majfin:()=>`${h(T(s.repare?'e.reparee':'m.fini',{b:VB}),T('m.finiT'))}<div class="i-act">${bt(T('d.ouvrir'),'versLink','pr gr')}${bt(T('m.fermer'),'rejoue','nu')}</div>`,
 deja:()=>`${h(T('e.titre',{b:VB}),T('e.texte'))}<div class="i-acces y-acces"><section>${autre(T('e.reparer'),T('e.reparerT'),'reparer')}</section><section>${autre(T('e.retirer'),T('e.retirerT'),'retirer')}</section></div>`,
 retirer:()=>`${h(T('u.titre'),T('u.texte'))}<div class="i-conf"><div><b>${ech(T('u.garder'))}</b><small class="d2">${ech(T(s.garder?'u.garderT':'u.effacer'))}</small></div>${inter(T('u.garder'),s.garder,'garder')}</div><div class="i-act">${bt(T('u.bouton'),'retirergo','gr y-dan')}${bt(T('u.retour'),'deja','nu')}</div>`,
 retire:()=>`${h(T('u.fini'),T(s.garder?'u.finiG':'u.finiE'))}<div class="i-act">${bt(T('m.fermer'),'rejoue','gr')}</div>`,
 ouverte:()=>s.non?`${h(T('f.non'),T('f.nonT'))}<div class="i-act">${bt(T('g.encore'),'majgo','pr gr')}${bt(T('f.tard'),'rejoue','nu')}</div>`:`${h(T('f.titre'),T('f.texte',{n:yt('pc')}))}<div class="i-act">${bt(T('f.bouton'),'fermer','pr gr')}${bt(T('f.tard'),'rejoue','nu')}</div>`,
 place:()=>`${h(T('g.titre'),T('g.texte',{a:150,b:64}))}<div class="y-jauge"><div><span>${ech(T('g.jauge'))}</span><b class="mono">64 / 150 ${langue()==='fr'?'Mo':'MB'}</b></div><p><i style="width:42.6%"></i></p></div><div class="i-act">${bt(T('g.disque'),'placeok','pr gr')}${bt(T('g.encore'),'rien','gr')}</div><p class="i-note d2">${ech(T('g.rien'))}</p>`,
 reseau:()=>`${h(T('n.titre'),T('n.texte'))}<div class="i-act">${bt(T('n.bouton'),'demande','pr gr')}</div><div class="i-ctl y-ctl">${detail(T('n.plus'),'',T('n.plusV'),T('c.cacher'))}${s.det?`<dl class="monte y-dl">${[1,2,3,4].map(i=>`<div><dt>${ech(T('n.d'+i))}</dt><dd>${ech(T(`n.d${i}T`))}</dd></div>`).join('')}</dl>`:''}</div>`,
 refus:()=>`${h(T('n.refus'),T('n.refusT'))}<div class="i-act">${bt(T('n.regler'),'demande','pr gr')}${bt(T('n.quand'),'versCompte','gr')}</div>`,
 copier:()=>`${h(T('x.titre'),T('x.texte'))}<div class="i-act">${bt(T('x.bouton'),'copiermac','pr gr')}${bt(T('x.non'),'premier','nu')}</div>`
};
const tache=()=>T(s.pct<60?'i.t1':s.pct<86?'i.t2':'i.t3');
function bas(){const la=os==='win'&&s.copie&&s.vue==='compte';BA.classList.toggle('la',la);if(la)rendre(BA,s.pct>=100?`<b>${voyant('')}${ech(T('i.fini'))}</b>`:`<b>${ech(tache())}</b><span>${ech(T('i.sec'))}</span>`)}
const part=()=>({bienvenue:0,place:0,compte:os==='win'?s.pct*.0075+(s.compte==='ok'?.15:0):s.compte==='ok'?.8:.55,ordis:1,code:1,reseau:.25,refus:.12,copier:.12,retire:0}[s.vue]??1);
const eclaire=(ms=460)=>{if(!B.v.ouv)B.vers({part:part()},ms,E_SORT)};

/* ---- Hors de nos fenêtres : image disque, dossier Applications, logithèque, page de téléchargement ---- */
const dossier=`<svg viewBox="0 0 96 80" aria-hidden="true"><path class="d1" d="M4 14a6 6 0 0 1 6-6h24l9 9h43a6 6 0 0 1 6 6v8H4z"/><path class="d2x" d="M4 25h88v43a6 6 0 0 1-6 6H10a6 6 0 0 1-6-6z"/><path class="d3" d="M37 39h9v9h-9zM50 39h9v9h-9zM37 52h9v9h-9zM50 52h9v9h-9z"/></svg>`;
const cartes=['v-jeu','v-pro','v-jeu2'];
const code=(c,k)=>`<div class="y-code"><code>${ech(c)}</code>${bt(T(s.copieOk===k?'q.copie':'q.copier'),'copie','pt',s.copieOk===k?'ok':'',k)}</div>`;
const M=[{f:'KyberNow-Link-Linux-x86_64.flatpak'},{f:'KyberNow-Link-Linux-aarch64.flatpak'},{f:'KyberNow-Link-RaspberryPi-arm64.deb',pi:1}];
const dehors={
 image:()=>`<section class="y-fen y-dmg">${yTitre('mac','KyberNow Link')}<div class="y-dmgc"><svg class="y-tr" viewBox="0 0 640 400" aria-hidden="true"><path class="a" d="M234 256L391 99"/><path class="b" pathLength="1" d="M234 256L392 98"/><path class="c" d="M378 98h14v14"/></svg>
 <button type="button" class="y-ob y-prise" data-a="glisse" style="left:112px;top:216px" aria-label="${ech(T('b.installer'))} KyberNow Link">${yApp('link',104)}<span>KyberNow Link</span></button><div class="y-ob y-cible" style="left:408px;top:32px">${dossier}<span>${ech(T('v.apps'))}</span></div></div></section>`,
 apps:()=>`<section class="y-fen y-finder">${yTitre('mac',T('v.apps'))}<div class="y-grille">${['a','b','c'].map(c=>`<span class="y-ob ${c}"><i class="y-gen"></i><em></em></span>`).join('')}<button type="button" class="y-ob la" data-a="gate">${yApp('link',76)}<span>KyberNow Link</span></button><span class="y-ob d"><i class="y-gen"></i><em></em></span></div></section>`,
 logi:()=>`<section class="y-fen y-logi">${yTitre('gnome',T('l.tete'))}<div class="y-lc"><div class="y-lh">${yApp('link',96)}<div><h2>KyberNow Link</h2><p>${ech(T('l.resume'))}</p><small>Les Lignes Claires</small></div><div class="y-lb">${s.logi===1?`<span class="y-lp"><i></i></span><small>${ech(T('l.cours'))}</small>`:`<button type="button" class="y-nat ${s.logi?'':'fort'}" data-a="${s.logi?'premier':'logi'}">${ech(T(s.logi?'l.ouvrir':'l.installer'))}</button>`}</div></div>
 <div class="y-lv">${cartes.map(c=>`<img src="img/${c}.webp" alt="">`).join('')}</div><p class="y-ld">${ech(T('l.desc'))}</p>
 <dl>${['version','taille','licence','source'].map(k=>`<div><dt>${ech(T('l.'+k))}</dt><dd>${k==='version'?VB:ech(T(`l.${k}V`))}</dd></div>`).join('')}</dl><p class="y-la"><b>${ech(T('l.acces'))}</b> ${ech(T('l.accesV'))}</p></div></section>`,
 cmd:()=>{const m=M[s.machine];return`<section class="y-fen y-web">${yTitre('gnome','www.kybernow.app')}<div class="y-wc"><div class="y-wt">${logo('link','spectre')}</div><h1>${ech(T('q.titre'))}</h1>${choix(T('q.machine'),[1,2,3].map(i=>T('q.m'+i)),s.machine,'machine')}
 <ol class="y-et"><li><div><b>${ech(T('q.e1'))}</b><small class="mono">${m.f}</small></div>${bt(T('q.dl'),'rien','pr','telecharger')}</li><li><div><b>${ech(T(m.pi?'q.e2pi':'q.e2'))}</b><small>${ech(T('q.e2b'))}</small>${code(m.pi?`sudo apt install ./${m.f}`:`flatpak install --user ~/${T('q.dossier')}/${m.f}`,'i')}</div></li><li><div><b>${ech(T('q.e3'))}</b><small>${ech(T('q.e3t'))}</small>${code(m.pi?'kybernow':'flatpak run fr.leslignesclaires.kybernow','r')}</div></li></ol>
 <p class="d2 y-wn">${ech(T(m.pi?'q.notepi':'q.note'))} ${ech(T(m.pi?'q.os':s.machine?'l.maj':'q.deck'))}</p></div></section>`}
};
const outils=()=>rendre(O,yOutils([{k:'os',nom:T('o.sys'),v:os,vals:['win','mac','linux'].map(k=>[k,T('o.'+k)])},{k:'situ',nom:T('o.situ'),v:situ,vals:SITU[os].map(k=>[k,T('s.'+k)])},{html:`<p>${ech(s.vue==='image'?T('h.image'):['apps','logi'].includes(s.vue)?T('h.suite'):'')}</p>`}]));
function dessine(neuve){const ext=dehors[s.vue];F.hidden=!!ext;F.dataset.os=os;Z.innerHTML===''&&!ext||rendre(Z,ext?ext():'');outils();SE.hidden=s.vue!=='session';
 if(!ext){rendre(TB,yTitre(os==='linux'?'gnome':os,os==='win'?T('titre'):T('app'),yApp('link',16)));
 if(s.vue==='session')rendre(SE,`${symbole('link','spectre')}<b>${ech(T('k.la',{n:yt(s.qui)}))}</b>${bt(T('k.fin'),'quitte','pt')}`);
 else rendre(U,`<div class="i-logo y-logo">${logo('link','spectre')}</div>${entete()}<div class="i-corps y-corps ${neuve?'neuf':''} v-${s.vue}">${vues[s.vue]()}</div>`)}
 bas();if(s.vue==='image')prise()}
function va(v){s.vue=v;s.det=false;dessine(true);eclaire()}
/* ---- Déroulé ---- */
function copier(fin){clearInterval(copie);s.copie=true;const f=s;copie=setInterval(()=>{if(s!==f)return clearInterval(copie);s.pct=Math.min(100,s.pct+1.3+Math.random()*1.4);if(s.vue==='majcours'){const p=$('.y-prog',U);if(p){p.setAttribute('aria-valuenow',Math.round(s.pct));p.firstChild.style.scale=`${s.pct/100} 1`;$('.y-tache',U).textContent=tache()}B.set({feu:s.pct/100})}else{bas();if(s.vue==='compte')eclaire(140)}if(s.pct>=100){clearInterval(copie);fin?.()}},100)}
async function ordis(){const j=file;s.reveil=0;if(s.rien){va('ordis');return}s.cherche=true;va('ordis');await attendre(CALME.matches?300:1100);if(!vivant(j)||s.vue!=='ordis')return;s.cherche=false;dessine(true);bruit('lamp');Mouv.cascade($$('.y-ordis li',U),{dx:0,delai:60})}
async function ouvre(){const j=file;s.vue='session';B.mode('pret');B.o.fixe=false;bruit('pass');B.vers({part:1},120);await attendre(CALME.matches?0:130);if(!vivant(j))return;if(!await B.ouvrir(s.qui==='mac'?'img/pro.webp':'img/jeu.webp')||!vivant(j))return;dessine();SE.animate({opacity:[0,1],translate:['0 -12px','0 0']},{duration:260,easing:'cubic-bezier(.2,.9,.1,1)'});$('button',SE)?.focus({preventScroll:true})}
async function quitte(){const j=file;SE.hidden=true;bruit('back');s.vue='ordis';dessine();await B.fermer({...V});if(vivant(j))B.o.fixe=true}
function depart(){const j=++file;clearInterval(copie);D.innerHTML='';B.stop();B.el.classList.remove('actif');B.o.fixe=true;s=neuf(DEPART[situ]||(os==='mac'?'reseau':'compte'));const off=['bienvenue','place'].includes(s.vue);B.mode(off?'eteint':'pret');B.set({...V,feu:0,ouv:0,part:part()});
 if(s.vue==='bienvenue')s.ctl='cours';dessine(true);if(s.vue==='bienvenue')setTimeout(()=>{if(vivant(j)&&s.ctl==='cours'){s.ctl='pret';dessine()}},1100)}
/* ---- Dialogues du système, dessinés de façon générique ---- */
function dialogue(t,x,bts){D.innerHTML=`<div class="y-dlg" role="alertdialog" aria-modal="true" aria-labelledby="y-dt">${yApp('link',56)}<h2 id="y-dt">${ech(t)}</h2><p>${ech(x)}</p><div>${bts.map(([n,a,c])=>`<button type="button" class="${c||''}" data-a="${a}">${ech(n)}</button>`).join('')}</div></div>`;const d=D.firstChild;d.animate({opacity:[0,1],scale:CALME.matches?[1,1]:[.96,1]},{duration:140,easing:'ease-out'});$('.fort',d)?.focus({preventScroll:true})}
const clos=()=>{D.innerHTML=''};
/* ---- Le geste du Mac : l'icône glisse le long du trait ---- */
function prise(){const b=$('.y-prise',Z),c=$('.y-cible',Z),tr=$('.y-tr .b',Z);let d=null;const pose=(x,y)=>{b.style.translate=`${x}px ${y}px`;const p=borne((x-y)/(296+184));tr.style.strokeDashoffset=1-p;c.classList.toggle('vise',p>.82&&Math.abs(x-296)<90&&Math.abs(y+184)<90);return p};
 b._pose=pose;b.onpointerdown=e=>{if(s.logi)return;const k=E.getBoundingClientRect().width/1304;d={x:e.clientX,y:e.clientY,k};b.setPointerCapture(e.pointerId);b.classList.add('tenu')};
 b.onpointermove=e=>{if(d)pose((e.clientX-d.x)/d.k,(e.clientY-d.y)/d.k)};
 b.onpointerup=e=>{if(!d)return;const x=(e.clientX-d.x)/d.k,y=(e.clientY-d.y)/d.k,ok=c.classList.contains('vise');d=null;b.classList.remove('tenu');b._bouge=Math.hypot(x,y)>4;if(ok)depose(x,y);else if(b._bouge)glisser(x,y,0,0,240)};b.onpointercancel=()=>{d=null;pose(0,0)}}
const glisser=(x0,y0,x1,y1,ms)=>new Promise(r=>{const b=$('.y-prise',Z),t0=performance.now(),pas=t=>{if(!b.isConnected)return r();const p=CALME.matches?1:borne((t-t0)/ms),q=E_SYM(p);b._pose(mix(x0,x1,q),mix(y0,y1,q));p<1?requestAnimationFrame(pas):r()};requestAnimationFrame(pas)});
async function depose(x,y){const j=file;s.logi=1;const b=$('.y-prise',Z);bruit('key');b._pose(296,-184);$('.y-tr .b',Z).classList.add('vif');await b.animate({translate:[`${x}px ${y}px`,'296px -170px'],scale:[1,.42],opacity:[1,1,0]},{duration:CALME.matches?1:260,easing:'cubic-bezier(.6,0,.2,1)',fill:'forwards'}).finished;if(!vivant(j))return;await attendre(620);if(vivant(j)){s.vue='apps';dessine();const f=$('.y-finder',Z);Mouv.ouvre(f,{});$('.la',f)?.focus({preventScroll:true})}}
actions(E,{rien(){},outil(v){const[k,i]=v.split(':');if(k==='os'){os=i;situ=SITU[os][0]}else situ=i;depart()},rejoue:()=>depart(),
 det(){s.det=!s.det;dessine()},options(){s.opt=!s.opt;dessine()},session(){s.session=!s.session;bruit('notch');dessine()},bureau(){s.bureau=!s.bureau;bruit('notch');dessine()},garder(){s.garder=!s.garder;bruit('notch');dessine()},
 installer(){bruit('lamp');B.mode('pret');copier();va('compte')},
 async compte(){const j=file;s.compte='attente';dessine();await attendre(1700);if(!vivant(j)||s.compte!=='attente')return;s.compte='ok';bruit('key');dessine();eclaire();await attendre(900);if(vivant(j)&&s.vue==='compte')attendsCopie(j)},
 sans(){s.compte='';attendsCopie(file)},versCompte(){s.compte='';va('compte')},encore(){situ=os==='win'?'neuf':'lancement';s.rien=false;ordis()},
 async connecter(k){s.qui=k;if(s.compte==='ok')return ouvre();const j=file;va('code');bruit('knock');await attendre(3600);if(vivant(j)&&s.vue==='code'){bruit('key');ouvre()}},annuler(){s.vue='ordis';dessine(true)},quitte,
 async reveiller(){const j=file;s.reveil=1;dessine();await attendre(2600);if(vivant(j)&&s.vue==='ordis'){s.reveil=2;bruit('lamp');dessine()}},
 majgo(){s.pct=0;va('majcours');copier(async()=>{const j=file;await attendre(260);if(!vivant(j))return;B.vers({feu:0},500);bruit('key');va('majfin')})},reparer(){s.repare=true;s.pct=0;va('majcours');copier(async()=>{const j=file;await attendre(260);if(vivant(j)){B.vers({feu:0},500);va('majfin')}})},
 retirer(){va('retirer')},deja(){va('deja')},async retirergo(){const j=file;s.vue='retire';await B.vers({part:0},620,E_SYM);if(!vivant(j))return;B.mode('eteint');bruit('back');dessine(true)},
 fermer(){s.pct=0;va('majcours');copier(async()=>{const j=file;await attendre(260);if(vivant(j)){B.vers({feu:0},500);va('majfin')}})},placeok(){situ='neuf';depart()},
 demande(){dialogue(T('n.q'),T('n.qT'),[[T('n.non'),'refuse'],[T('n.oui'),'permet','fort']])},refuse(){clos();va('refus')},permet(){clos();bruit('key');va('compte')},
 async copiermac(){const j=file;s.copie=false;await B.vers({part:.6},500);if(vivant(j)){bruit('key');va('reseau')}},premier(){situ='lancement';depart()},
 async glisse(v,b){if(b._bouge){b._bouge=false;return}if(s.logi)return;s.logi=1;await glisser(0,0,296,-184,620);if(b.isConnected){s.logi=0;depose(296,-184)}},
 gate(){dialogue(T('v.q'),T('v.qT'),[[T('v.annuler'),'clos'],[T('v.ouvrir'),'premier','fort']])},clos(){clos();$('.y-ob.la',Z)?.focus()},
 async logi(){const j=file;s.logi=1;dessine();await attendre(1900);if(vivant(j)&&s.vue==='logi'){s.logi=2;bruit('key');dessine()}},machine(i){s.machine=+i;s.copieOk='';dessine()},
 async copie(k,b){const j=file;navigator.clipboard?.writeText(b.parentNode.firstChild.textContent).catch(()=>{});s.copieOk=k;dessine();await attendre(1600);if(vivant(j)&&s.copieOk===k){s.copieOk='';dessine()}},
 versLink(){location.hash='link'},versAdresse(){qPar.ouvre('ajouter','a5')},versCode(){qPar.ouvre('ajouter','j1')},versAjout(){qPar.ouvre('ajouter','a1')},versRelais(){qPar.ouvre('compte','r1')},versStation(){location.hash='installer'}});
// la recherche attend la fin de la copie : rien ne s'affiche avant d'être vrai
async function attendsCopie(j){if(os==='win'&&s.copie&&s.pct<100){s.copie=true;s.pct=Math.max(s.pct,82)}while(vivant(j)&&os==='win'&&s.pct<100)await attendre(120);if(vivant(j)&&s.vue==='compte')ordis()}
E.addEventListener('change',e=>{if(e.target.dataset.k){situ=e.target.value;depart()}});
E.addEventListener('keydown',e=>{if(e.key==='Escape'){if(D.innerHTML){e.preventDefault();($('[data-a=clos],[data-a=refuse]',D)||{click(){}}).click()}else if(s.vue==='session')quitte();else if(s.vue==='code'){s.vue='ordis';dessine(true)}}
 if(e.key==='Tab'&&D.innerHTML){const f=$$('button',D),i=f.indexOf(document.activeElement);e.preventDefault();f[(i+(e.shiftKey?-1:1)+f.length)%f.length].focus()}});
document.addEventListener('langue',()=>{if(s.vue)dessine()});sc.addEventListener('montre',depart);sc.addEventListener('cache',()=>{file++;clearInterval(copie);clos();B.stop()});
window.yInst={poser(o,q){os=o;situ=q;depart()},get s(){return s},va,ordis};
}
