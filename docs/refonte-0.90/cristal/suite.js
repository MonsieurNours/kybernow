/* La suite des réglages et le prêt. Deux scènes : « tvset » (réglages à la télécommande, et ceux de l'app au téléphone) et « pret » (l'hôte et l'ami, au même moment).
   Les règles, les valeurs et les mots viennent de computer.js (REGLES) et de textes-reglages.js : ici, seulement la façon de les montrer. */
{
const RG=window.REGLES,rem=RG.rem,SU=k=>t('su.'+k);

/* ----- Les choix de la maquette : une barre au-dessus de l'écran dessiné, jamais dedans ----- */
function outils(scene,lis,change){const sc=$(`[data-scene=${scene}]`),b=document.createElement('div');b.className='h-outils';sc.prepend(b);
 const cale=()=>{if(!sc.classList.contains('on'))return;const w=+sc.dataset.w,h=+sc.dataset.h,k=Math.min(1.5,Math.max(Math.min((innerWidth-24)/w,(innerHeight-136)/h),innerWidth<700?.55:.3)),E=$('.boite>.ecran',sc);E.style.transform=`scale(${k})`;Object.assign(E.parentNode.style,{width:w*k+'px',height:h*k+'px'})};
 const pose=()=>{b.innerHTML=lis().map(c=>`<label><span>${ech(c.nom)}</span><select data-k="${c.k}">${(c.groupes||[[null,c.opts]]).map(([g,o])=>(g?`<optgroup label="${ech(g)}">`:'')+o.map(([v,n])=>`<option value="${v}" ${String(v)===String(c.v)?'selected':''}>${ech(n)}</option>`).join('')+(g?'</optgroup>':'')).join('')}</select></label>`).join('')};
 b.addEventListener('change',e=>{const{k}=e.target.dataset,v=e.target.value;e.target.blur();change(k,v);pose()});
 addEventListener('resize',()=>requestAnimationFrame(cale));sc.addEventListener('montre',()=>{cale();pose()});document.addEventListener('langue',()=>sc.classList.contains('on')&&pose());return pose}

/* ===== Réglages à la télé ===== */
{
const sc=$('[data-scene=tvset]'),E=$('.ecran',sc),D={w:3840,h:2160,hz:60,hdr:1};
E.innerHTML='<div class="h-tv"></div><div class="h-poste" hidden><div class="ecran h-tel"></div></div>';
const U=$('.h-tv',E),PO=$('.h-poste',E),PE=$('.h-tel',PO);
const T=k=>SU('tv.'+k),X=()=>t('rg'),TVR=()=>t('su.tv.r');
// ce que la télé règle, dans l'ordre ; le reste demande un clavier ou un doigt
const L={image:['profil','codec','debit','couleurs','transport','adaptatif','def','agrandir','nettete','hz','sync','garder','caler'],son:['voies','camera','spatial','retard'],commandes:['telesouris','menuretour','menucombo','manette','vibrations','padsouris','guide','ordre'],connexion:['directe','reconnexion'],
 ecrans:['virtuel','jeudef','hdrpc','gamma','sonpc','qualite'],veille:['reveil','reveilpar','reveille','eveille','demarrer'],apps:['ouvrir','fermer','saufbureau','titres','titresinv'],invites:['partage','parler'],pret:['pretok','duree','steam'],videos:['enreg','gardervid'],maj:['version','canal','relance'],
 comptes:['icloud'],general:['langue','sons','accueil'],appareil:['hdrcal','manettes','journal'],raccourcis:['rappel'],apropos:['versionapp','canalapp','licences']};
const APP=[['comptes','accounts'],['general','reglages'],['appareil','tv'],['raccourcis','pad'],['apropos','info']],SEUL={};
const MOI={caler:1,spatial:1,retard:1,telesouris:1,menuretour:1,menucombo:1,vibrations:1,padsouris:1,guide:0,ordre:0},OUI=new Set(['caler','spatial','retard','telesouris','menuretour','menucombo','vibrations',...RG.BASCULE]),BOUTON=new Set(['hdrcal','manettes','journal','accueil','licences','version','relance','reveil','versionapp']);
let s={app:0,dev:'tv',niv:0,r:'image',id:'',k:0,etat:0,mem:{},vue:0,test:-1,dit:'',occupe:'',j:null,rv:''},j0=0,V=null,AG=null,ouest=null;
const ST={},pc=()=>{const c=PARC.choisi(),o=RG.pcEtat(c.id);return{...c,name:o.nom??c.name,...RG.PCS[c.id],mac:/^macOS/.test(c.os),win:/^Windows/.test(c.os)}};
const etat=c=>ST[c.id]??={net:'cable',o:{},v:{adaptatif:1,def:0,hz:0,vus:1,sync:0,garder:1,voies:0,camera:0,manette:0,reconnexion:1,agrandir:1,nettete:40,directe:0,reveilpar:0},sur:[2560,1440],auto:null,teste:true,prof:0,p(){return this.prof}};
const Y=(z,plus)=>{const c=pc();return rem(z??'',{n:c.name,moi:T('moi'),lemoi:T('lemoi'),l:D.w,h:D.h,hz:D.hz,...plus}).split(/(?<=\.)\s/).filter(q=>!/[⌃⌘]/.test(q)).join(' ')};
const cote=r=>s.app?0:RG.RUBS.find(x=>x[0]===r)?.[2]??0,barre=r=>cote(r)&&s.etat?s.etat===2?'hors':'manque':'';
const coffre=id=>id in MOI?MOI:id in etat(pc()).v?etat(pc()).v:id in RG.GLOBAL?RG.GLOBAL:RG.pcEtat(pc().id).v;
const apps=()=>RG.pcEtat(pc().id).apps.tv;
const lit=id=>id==='profil'?etat(pc()).prof:id==='ouvrir'?apps()[0]:id==='fermer'?apps()[1]:id==='saufbureau'?apps()[2]:id==='langue'?(langue()==='fr'?0:1):id==='sons'?(muet()?0:1):coffre(id)[id];
const veilleurs=c=>PARC.de(c.liste).filter(q=>!q.hors&&q.id!==c.id);
const RU=(r,i)=>t('su.tv.rub')[r]?.[i]||Y(X().rub[r][i]);
const nomR=id=>id==='profil'?T('profil'):(TVR()[id]||X().r[id])[0],aideR=id=>id==='profil'?X().profils.phrases[etat(pc()).prof]:Y((TVR()[id]||X().r[id])[1],{a:''});
// l'état tel qu'il serait avec un autre choix : l'aperçu le montre avant qu'on valide
function avec(id,k){const st=etat(pc()),z={...st,o:{...st.o},v:{...st.v},p(){return this.prof}};if(k==null)return z;
 if(id==='profil'){z.prof=k;z.o={};if(k===3&&!z.auto)z.auto=RG.resultat('cable',pc(),D)}else if(id==='codec'){const v=[null,'hevc','h264','av1','pyrowave'][k];if(v)z.o.codec=v;else delete z.o.codec}else if(id==='couleurs'||id==='transport')ecart(z,id,k);else if(id==='debit')ecart(z,'mbps',k);else if(id in z.v)z.v[id]=k;return z}
function ecart(z,k,v){const o={...z.o};delete o[k];const b=RG.calcul({...z,o},pc(),D)[k];if(b===v)delete z.o[k];else z.o[k]=v}
const opts=id=>{const x=X(),c=pc(),st=etat(c),k=RG.calcul(st,c,D),f=x.formats;
 if(id==='profil')return x.profils.noms.map((n,i)=>{const b=i===3&&!st.auto?null:RG.duProfil(i,st,c,D);return{n,d:x.profils.phrases[i],e:b?`${RG.NOMF[b.codec]} · ${RG.mil(b.mbps)} Mbit/s · ${x.v.couleurs[b.couleurs]}`:x.profils.aTester}});
 if(id==='codec'){const p=k.base.codec==='pyrowave'?2:0;return[{n:'Auto',d:f.autoT[p]},{n:'HEVC',d:f.hevc},{n:'H.264',d:f.h264},{n:'AV1',d:T('av1'),off:1},{n:'PyroWave',d:c.pyro?f.pyrowave:Y(f.pyroNon),off:!c.pyro}]}
 if(id==='couleurs')return x.v.couleurs.map((n,i)=>({n,d:k.noncoul[i]?(k.codec==='h264'?x.couleursNon.h264:x.couleursNon.av1):x.couleursT[i],off:k.noncoul[i]}));
 if(id==='transport')return x.v.transport.map((n,i)=>({n,d:x.transportT[i]}));
 if(id==='def')return[0,1,2].map(i=>({n:x.v.def[i],d:i===0?Y(x.r.def[1]):i===1?RG.nb('3840 × 2160'):'2560 × 1440. '+x.sur.aide.split('. ')[0]+'.'}));
 if(id==='ouvrir')return x.apps.liste.slice(0,3).map(n=>({n,d:aideR(id)}));
 if(id==='langue')return['Français','English'].map(n=>({n,d:x.r.langue[1]}));
 if(id==='reveilpar')return[...x.v.reveilpar,...veilleurs(c).map(q=>q.name)].map(n=>({n,d:aideR(id)}));
 if(id==='steam')return x.v.steam.map((n,i)=>({n,d:rem(SU('pr.steamT.'+i),{a:SU('pr.a')})}));
 return(t('su.tv.v')[id]||x.v[id]||[]).map(n=>({n,d:aideR(id)}))};
const actuel=id=>id==='codec'?['','hevc','h264','av1','pyrowave'].indexOf(etat(pc()).o.codec||''):id==='couleurs'||id==='transport'?RG.calcul(etat(pc()),pc(),D)[id]:lit(id);
const valeur=id=>{const x=X();if(OUI.has(id))return lit(id)?x.oui:x.non;if(BOUTON.has(id))return s.occupe===id?x.maj.cherche:T('b.'+id);if(id==='debit')return RG.mil(RG.calcul(etat(pc()),pc(),D).mbps)+' Mbit/s';if(id==='nettete')return RG.pct(lit(id));return opts(id)[actuel(id)]?.n??''};
const PAS=[5,10,15,20,25,30,40,50,60,70,80,90,100,120,150,200,250,300,400,500,650,800,1000,1250,1500,2000,2500],regle=id=>id==='debit'||id==='nettete';
const listeR=r=>L[r].filter(i=>!(i==='gamma'&&!pc().win));

/* ----- l'aperçu : même cadre, même place, à tous les niveaux ----- */
class VitreTele extends RG.Vitre{
 source(){if(this.vue)return super.source();const w=Math.round(this.w*.7),h=Math.round(this.h*.7),c=document.createElement('canvas');c.width=w;c.height=h;const N=this.img||(this.img=Object.assign(new Image,{src:'img/jeu.webp'})),x=c.getContext('2d',{willReadFrequently:true}),l=N.naturalWidth*.56;if(N.complete&&l)x.drawImage(N,N.naturalWidth*.17,N.naturalHeight-l*h/w-N.naturalHeight*.02,l,l*h/w,0,0,w,h);return c}}
class NetteTele extends RG.Agrandie{source(){const f=VitreTele.prototype.source;return f.call(this)}}
const enVitre=(cl)=>{const v=new cl(1010,568);v.el.classList.add('h-vi');v.main.tabIndex=-1;v.main.setAttribute('aria-hidden','true');v.el.style.setProperty('--ep','3px');return v};
/* Les schémas de la télé, 1010 × 568 : la même coupe à 45°, l'ordinateur en haut à gauche, la télé en bas à droite. Tout tient d'un bord à l'autre, aucun mot sous 26 px. */
const tx=(x,y,z,c='',a='start')=>`<text class="c-t ${c}" x="${x}" y="${y}" text-anchor="${a}">${ech(z)}</text>`,li=(d,c='')=>`<path class="c-f ${c}" d="${d}"/>`,gros=(x,y,k,h)=>`<g transform="translate(${x} ${y}) scale(${k})">${h}</g>`;
const PCX=[56,110,344,206],TVX=[610,262,344,206],ecr=([x,y,w,h],on,q)=>SC.ec(x,y,w,h,on,q===0?'':q||SC.img(2.500,2.500,w-5,h-5)),VERS='M412 236L598 344',RETOUR='M598 344L412 236';
const SCTV={
 son:(v,x)=>{const loin=v.voies===4,n=[6,2,6,8,0][v.voies],P=[[586,300],[978,300],[782,236],[586,420],[978,420],[660,520],[904,520],[782,520]];return ecr(PCX,1,SC.img(2.500,2.500,339,201,''))+ecr(TVX,1)+(loin?gros(430,210,2.2,SC.onde(0,0,1)):li(VERS))+P.slice(0,n).map(([a,b],i)=>`<path class="s-so s-pl" style="--i:${i}" d="M${a-9} ${b-9}h18v18h-18z"/>`).join('')+tx(56,372,loin?x.s.son:x.s.muet,'d')+tx(954,loin?236:208,loin?'':x.s.son+' · '+x.t.v.voies[v.voies],'g','end')},
 commandes:()=>{const c=T('cmd'),l=[['tv',c[0],lit('telesouris')||etat(pc()).prof===1?c[1]:c[2]],['pad',c[3],X().scene.recus.manette[lit('manette')]],['clavier',c[4],X().scene.recus.immersif[1]]];return l.map(([p,a,b],i)=>{const y=168+i*112;return tx(56,y+9,b,'g')+li(`M652 ${y}H446`,'r')+tx(868,y+9,a,'','end')+pic(p,892,y-31,2.6,'on')}).join('')},
 connexion:(v,x)=>{let a=56;return[.6,2.1,.3,2.4,1.3,2.2].map((m,i)=>{const w=m*100.8,y=112+i*64,g=`<path class="c-b ${i===3?'mi':i>3?'dr':''} s-pl" style="--i:${i}" d="M${a} ${y}h${w}v30h-${w}z"/>`+tx(i<3?a+w+16:a-16,y+24,x.s.etapes[i]+'  '+x.nb(m)+' ms',i<3?'g':'g',i<3?'start':'end');a+=w;return g}).join('')},
 ecrans:(v,x)=>{const nu=v.virtuel===2,q=nu?SC.img(2.500,2.500,159,95,''):0;return ecr([56,100,164,100],nu,q)+ecr([240,100,164,100],nu,q)+(nu?'':tx(56,252,x.s.eteints,'d')+`<path class="s-c" d="M56 292h210v130H56z"/>`+SC.img(59,295,204,124)+tx(56,466,x.s.cree,'g'))+li(nu?'M420 170L598 330':'M284 358H596')+ecr(TVX,1)+(v.sonpc===2?'':tx(954,222,x.s.son,'g','end')+li(nu?'M420 206L598 366':'M284 392H596','fin'))},
 veille:(v,x)=>x.hors?(()=>{const e=x.rv,p=e==='envoi'||e==='attente';return ecr([40,96,270,164],e==='ligne',e==='ligne'?undefined:0)+(e==='ligne'?'':gros(175,178,2.6,SC.lune(0,0)))+tx(40,318,e==='ligne'?x.t.rev.ligne.replace('{c}',x.nom):x.s.veille,e==='ligne'?'g':'d')+(x.par?ecr([402,214,206,128],1,'<path class="s-so" d="M70 48h66v32H70z"/>')+tx(632,250,x.par,'g')+li('M390 254L322 214',p?'':e==='ligne'?'fin':'off')+li('M690 372L620 330',p||e==='ligne'?'fin':'off'):'')+ecr([702,318,268,164],1)})():ecr(PCX,v.eveille,v.eveille?undefined:0)+(v.eveille?'':gros(228,212,3,SC.lune(0,0))+tx(56,372,x.s.veille,'d'))+li(RETOUR)+ecr(TVX,1,'<path class="s-so" d="M106 76h132v52H106z"/>')+tx(954,222,x.s.reveil,'g','end'),
 apps:(v,x)=>{const a=x.app,q=a===0?`${[0,1,2].map(i=>`<path class="s-v" d="M22 ${22+i*46}h28v28H22z"/>`).join('')}<path class="s-b" d="M10 186h324v10H10z"/>`:a===1?`<path class="s-i" d="M2.500 2.500h339v201H2.500z"/>${[0,1,2,3].map(i=>`<path class="${i?'s-b':'s-so'}" d="M${26+i*76} 58h64v92H${26+i*76}z"/>`).join('')}`:`<path class="s-i" d="M2.500 2.500h339v201H2.500z"/><path class="s-b" d="M18 20h68v166H18z"/>${[0,1,2,3,4,5,6,7].map(i=>`<path class="${i?'s-v':'s-so'}" d="M${108+i%4*56} ${24+(i>3)*84}h42v70h-42z"/>`).join('')}`;return ecr(PCX,1,q)+li(VERS)+ecr(TVX,1,q)+tx(56,372,a?x.t.apps.liste[a]:x.s.rien,'g')},
 invites:(v,x)=>ecr(PCX,1)+(v.partage?li('M412 236L640 344')+x.gens.slice(0,2).map((g,i)=>gros(724+i*150,330,5,SC.qui(0,0,'s-p'))+tx(724+i*150,486,g[0],'g','middle')+tx(724+i*150,520,x.t.inv.roles[g[1]],'d','middle')).join(''):gros(500,290,3,SC.croix(0,0))+tx(954,400,x.t.inv.personne,'d','end')),
 pret:(v,x)=>{const a=[30,60,120,359.9][v.duree]*Math.PI/180,r=78,X=846+r*Math.sin(a),Y=340-r*Math.cos(a);return ecr(PCX,v.pretok,x.prete?undefined:0)+(x.prete||!v.pretok?'':gros(228,213,4.4,SC.cle(-8,0)))+(v.pretok?li('M412 236L560 322',x.prete?'':'off'):gros(480,280,3,SC.croix(0,0)))+gros(626,330,5,SC.qui(0,0,x.prete?'s-p':'s-p off'))+tx(626,486,SU('pr.a'),'g','middle')+`<circle class="s-cd" cx="846" cy="340" r="96"/><path class="s-so" d="M846 340V262A78 78 0 ${v.duree===3?1:0} 1 ${X.toFixed(1)} ${Y.toFixed(1)}Z"/>`+tx(846,486,x.t.v.duree[v.duree],'g','middle')},
 videos:(v,x)=>{const n=[3,6,9,14][v.gardervid];return Array.from({length:14},(_,i)=>{const h=120+[40,110,70][i%3]+(i%5)*14;return`<path class="${i>=14-n?i===13?'s-so':'s-b':'s-v'} s-pl" style="--i:${13-i}" d="M${56+i*65.200} ${430-h}h46V430h-46z"/>`}).join('')+'<path class="s-t" d="M56 446h898"/>'+tx(56,490,x.t.v.gardervid[v.gardervid],'g')+tx(954,490,x.s.jours,'d','end')},
 maj:(v,x)=>gros(80,104,4.6,facettes('h',x.teinte)+`<path class="s-pla" d="${S_BD}"/>`)+tx(80,372,'Station '+x.ver,'g')+gros(712,232,4.6,`<path class="s-pla" d="${S_MG}"/>`+facettes('b',x.teinte))+tx(932,206,'Link 0.90','g','end')+li('M328 230L690 340',x.cours?'r':'')};
const sceneTV=(r,x2)=>`<div class="h-sc" data-k="sc-${r}" data-sc="${r}"><i class="pl"></i><i class="cr"></i><svg viewBox="0 0 1010 568" aria-hidden="true"><path class="c-tr" d="M793 0L225 568"/>${SCTV[r](x2.v,x2.x)}</svg><span class="g">${ech(pc().name)}</span>${r==='videos'?'':`<span class="d">${ech(r==='invites'||r==='pret'?'':T('moi'))}</span>`}</div>`;
function schemaTV(r,id,k){const c=pc(),o=RG.pcEtat(c.id),st=avec(id,OUI.has(id)?null:k),x=X(),v={...o.v,...st.v,partage:!!o.gens||o.v.partage&&id!=='x'};if(k!=null&&id in v)v[id]=k;const W=s.etat===2,q=veilleurs(c).at(-1);
 return sceneTV(r,{v,x:{s:x.scene,t:x,nb:RG.nb,app:id==='ouvrir'&&k!=null?k:apps()[0],kind:'tv',dev:T('moi'),gens:o.gens||[[SU('pr.a'),1,0]],prete:o.prete,teinte:c.teinte,ver:'0.90',cours:false,hors:r==='veille'&&W,rv:s.rv,nom:c.name,par:q?.name}})}
const petitesFiches={
 comptes:()=>`<div class="h-fi cp"><h3>${ech(T('comptes.0'))}</h3><ul>${[X().app.camille,X().app.studio].map((c,i)=>`<li>${petit(i?'glacier':'spectre')}<span><b>${ech(c[0])}</b><small>${ech(c[1])}</small></span></li>`).join('')}</ul><p>${ech(T('comptes.1'))}</p></div>`,
 general:()=>`<div class="h-fi la">${petit('spectre')}<h3>${ech(T('langue.0'))}</h3><p>${ech(T('langue.1'))}</p></div>`,
 appareil:()=>`<div class="h-fi"><h3>${ech(T('faits.titre'))}</h3><dl>${T('faits.l').map(([a,b])=>`<div><dt>${ech(a)}</dt><dd>${ech(b)}</dd></div>`).join('')}</dl></div>`,
 raccourcis:()=>`<div class="h-fi"><h3>${ech(X().rub.raccourcis[0])}</h3><dl>${T('raccourcis').map(([a,b])=>`<div><dt>${ech(a)}</dt><dd>${ech(b)}</dd></div>`).join('')}</dl></div>`,
 apropos:()=>`<div class="h-fi ap">${symbole('link','spectre')}<h3>KyberNow Link</h3><p class="mono">0.90</p></div>`};
const jList=(l,p,c)=>`<ul class="${c}">${l.map(z=>`<li>${picto(p)}<span>${ech(z)}</span></li>`).join('')}</ul>`;
const jDans=()=>`<div class="h-fi jo"><div><h3>${ech(T('j.avant'))}</h3>${jList(T('j.oui'),'ok','oui')}</div><div><h3>${ech(T('j.nonT'))}</h3>${jList(T('j.non'),'non','non')}</div></div>`;
function apercu(id,k){const f=$('.h-ap',U),r=s.r,im=!s.app&&r==='image'&&!barre(r);let cle,html='';
 if(s.j){cle='j'+s.j.e;html=jAp()}
 else if(im&&(id==='agrandir'||id==='nettete')){cle='agr'}else if(im)cle='vitre';
 else if(s.app){cle=r==='appareil'&&id==='journal'?'jdans':'app-'+r+langue();html=cle==='jdans'?jDans():petitesFiches[r]()}
 else{cle='sc-'+r;html=schemaTV(r,id,k)}
 const change=ouest!==cle;
 if(cle==='vitre'||cle==='agr'){const v=cle==='agr'?AG??=enVitre(NetteTele):V??=enVitre(VitreTele);if(change)f.replaceChildren(v.el);const c=pc(),st=avec(id,k),z=RG.calcul(st,c,D);
  if(cle==='vitre'){v.vue=(id==='profil'?k??st.prof:st.prof)===1||z.couleurs===1?1:0;v.regle(z,{nom:c.name,net:st.net},D)}else{v.peint({on:!!(id==='agrandir'&&k!=null?k:st.v.agrandir),n:id==='nettete'&&k!=null?k:st.v.nettete},0);$('.v-a',v.el).textContent=X().agr.avant;$('.v-b',v.el).textContent=st.v.agrandir?X().agr.apres:X().agr.avant}}
 else if(change)f.innerHTML=html;else RG.arrive(RG.poser(f,html));
 if(change&&ouest!==null&&!Mouv.calme)f.firstElementChild?.animate({opacity:[0,1]},{duration:200});ouest=cle}
const rang5=(n,mal)=>`<span class="rg-f5 ${mal?'mal':''}" aria-hidden="true">${[1,2,3,4,5].map(i=>`<i class="${i<=n?'on':''}"></i>`).join('')}</span>`;
// sous l'aperçu : ce que fait l'élément visé, puis ce que ça change
function legende(ti,tx,note,id,k){let h=`<div class="h-l1"><h2>${ech(ti)}</h2>${note?`<em>${ech(note)}</em>`:''}</div><p>${ech(tx)}</p>`;
 if(!s.app&&!s.j&&s.r==='image'&&!['agrandir','nettete','garder','caler'].includes(id)){const x=X().effets,c=RG.calcul(avec(id,k),pc(),D),e=RG.effets(c,{net:'cable'},D);h+=`<dl class="h-ef"><div><dt>${ech(x.net)}</dt><dd>${rang5(e.net)}<span>${ech(x.netT[e.netT])}</span></dd></div><div><dt>${ech(x.delai)}</dt><dd>${rang5(e.delai,e.trop)}<span>${ech(x.delaiT[e.delaiT])}</span></dd></div><div><dt>${ech(x.debit)}</dt><dd><b>${RG.mil(c.mbps)} Mbit/s</b><span>${ech(x.debitT[e.debitT])}</span></dd></div></dl>`}
 RG.poser($('.h-leg',U),h)}

/* ----- la liste, à gauche ----- */
const it=(id,n,{v='',p='',c='',x=''}={})=>`<button type="button" class="h-it ${c}" data-k="${id}" data-id="${id}" data-a="ok" data-v="${id}" tabindex="-1" ${x}>${p?picto(p):''}<span class="n">${ech(n)}</span>${v!==''?`<span class="v">${ech(v)}</span>`:''}</button>`;
function listeH(){const x=X();
 if(s.j)return jListe();
 if(s.niv===0){const R=s.app?APP:RG.RUBS,li=([r,p])=>it(r,r==='appareil'?T('moi'):RU(r,0),{p,c:barre(r)?'verr':'',x:barre(r)?`aria-description="${ech(x.droit[barre(r)==='hors'?'hors':'manque'])}"`:''}).replace('</button>',picto(barre(r)?'cadenas':'suite','fl')+'</button>');
  return s.app?R.map(li).join(''):[0,1].map(c=>`<h2 class="h-gr">${RG.portee(c)}${ech(c?pc().name:T('moi'))}</h2>${R.filter(q=>q[2]===c).map(li).join('')}`).join('')}
 if(barre(s.r))return`<div class="h-verr">${picto('cadenas')}<h2>${ech(Y(s.etat===2?T('hors'):T('verrou')))}</h2><p>${ech(s.etat===2?Y(s.rv?x.rev[s.rv+'T']||x.rev[s.rv]:T('horsT'),{c:pc().name,par:veilleurs(pc()).at(-1)?.name}):T('verrouT'))}</p></div>${s.etat===2?it('reveiller',s.rv==='envoi'?x.rev.envoi:s.rv==='attente'?rem(x.rev.attente,{par:veilleurs(pc()).at(-1)?.name}):T('reveiller'),{c:'pr'}):''}${it('retour',T('retour'))}`;
 if(s.niv===1)return listeR(s.r).map(id=>it(id,nomR(id),{v:valeur(id),c:OUI.has(id)?(lit(id)?'oui':'nonn'):id==='nettete'&&!etat(pc()).v.agrandir?'off':'',x:OUI.has(id)?`role="switch" aria-checked="${!!lit(id)}"`:id==='nettete'&&!etat(pc()).v.agrandir?'aria-disabled="true"':''})).join('')+(s.r==='apps'||s.r==='pret'?`<p class="h-tel-n">${picto('phone')}<span><b>${ech(T('tel'))}</b>${ech(T('telT'))}</span></p>`:'');
 if(regle(s.id)){const v=s.k,mx=s.id==='debit'?RG.plage(RG.calcul(etat(pc()),pc(),D)):100,q=s.id==='debit'?Math.log(v/5)/Math.log(mx/5):v/100;return`<button type="button" class="h-reg h-it" data-k="reg" data-id="reg" data-a="ok" data-v="reg" tabindex="-1" role="slider" aria-label="${ech(nomR(s.id))}" aria-valuenow="${v}" aria-valuetext="${s.id==='debit'?RG.mil(v)+' Mbit/s':RG.pct(v)}"><span class="g"><b>${s.id==='debit'?RG.mil(v):RG.pct(v)}</b>${s.id==='debit'?'<small>Mbit/s</small>':''}</span><i class="pi" style="--p:${(borne(q)*100).toFixed(1)}%"></i><span class="b"><kbd>${picto('retour')}</kbd><kbd>${picto('suite')}</kbd>${ech(T('regler'))}</span></button>${s.id==='debit'&&etat(pc()).o.mbps!=null?it('debauto',rem(X().debit.reprendre,{x:RG.mil(RG.calcul(etat(pc()),pc(),D).auto)})):''}`}
 const a=actuel(s.id);return opts(s.id).map((o,i)=>it('o'+i,o.n,{c:'op'+(i===a?' la':'')+(o.off?' off':''),x:`role="radio" aria-checked="${i===a}" ${o.off?'aria-disabled="true"':''}`}).replace('<span class="n">','<i class="co"></i><span class="n">')).join('')}
const titreH=()=>{const c=pc(),x=X();if(s.j)return[T('app'),T('j.titre')];if(s.niv===0)return s.app?['KyberNow Link',T('app')]:[c.name,T('ordi')];const r=s.r==='appareil'?T('moi'):RU(s.r,0);return s.niv===1?[s.app?T('app'):c.name,r]:[r,nomR(s.id)]};
const teteH=()=>{const[a,b]=titreH();return`${s.app?symbole('link','spectre'):petit(pc().teinte,s.etat===2?'eteint':'pret')}<div><p>${ech(a)}</p><h1>${ech(b)}</h1></div>`};
const aideH=()=>`<span><kbd>${picto('retour')}</kbd>${ech(T('retour'))}</span>${regle(s.id)&&s.niv===2?`<span><kbd class="r"></kbd>${ech(T('valider'))}</span>`:`<span><kbd class="hb"></kbd>${ech(T('deplacer'))}</span><span><kbd class="r"></kbd>${ech(T('choisir'))}</span>`}`;
const cleM=()=>s.app+'|'+(s.niv===0?'':s.r+(s.niv===2?s.id:''));
function monte(){ouest=null;U.dataset.teinte=s.app?'spectre':pc().teinte;U.innerHTML=`<header class="h-th">${teteH()}</header><div class="h-cadre"><div class="h-li">${listeH()}</div></div><section class="h-ap" aria-hidden="true"></section><div class="h-leg" role="status"></div><div class="t-aide h-aide d2">${aideH()}</div><p class="h-dit" role="status" hidden></p>`;foyer()}
function dessine(){const N=RG.poser($('.h-li',U),listeH());RG.arrive(N);RG.poser($('.h-th',U),teteH());$('.h-aide',U).innerHTML=aideH();foyer()}
function va(sens,f){const l=$('.h-li',U),h=$('.h-th',U);Mouv.passe(l,()=>{l.innerHTML=listeH();l.style.translate=''},{sens,items:':scope>*'});h.innerHTML=teteH();if(!Mouv.calme)Mouv.cascade([h.lastElementChild],{sens});$('.h-aide',U).innerHTML=aideH();if(f)s.mem[cleM()]=f;foyer()}
// un seul élément visé ; la liste avance pour qu'il reste entier, l'aperçu et la légende le suivent
function foyer(id){const l=$('.h-li',U),B=$$('.h-it',l).filter(b=>!b.closest('.m-fantome'));id??=s.mem[cleM()];let b=B.find(x=>x.dataset.id===id)||(s.niv===2&&!regle(s.id)?B.find(x=>x.classList.contains('la')):null)||B[0];if(!b)return;id=b.dataset.id;s.mem[cleM()]=id;
 for(const x of B)if(x!==b){x.classList.remove('vu');x.tabIndex=-1}b.classList.add('vu');b.tabIndex=0;if(sc.classList.contains('on')&&!document.activeElement?.closest('#coque,.h-outils'))b.focus({preventScroll:true});
 const c=$('.h-cadre',U),H=c.clientHeight,y=b.offsetTop,h=b.offsetHeight,m=Math.max(0,l.scrollHeight-H+8);let z=l._y||0;if(!l.style.translate)z=0;if(y-z<70)z=y-(b===B[0]?200:90);if(y+h-z>H-130)z=y+h-H+140;z=borne(z,0,m);l._y=z;l.style.translate=`0px ${-z}px`;c.classList.toggle('ha',z>4);c.classList.toggle('ba',z<m-4);voit(id)}
function voit(id){const x=X();if(s.j){apercu();jLeg();return}
 if(s.niv===0){s.r=id;const c=cote(id);apercu();legende(id==='appareil'?T('moi'):RU(id,0),RU(id,1),s.app?T('vaut'):T(c?'tous':'pour'));return}
 if(barre(s.r)){apercu();legende(RU(s.r,0),RU(s.r,1),T('tous'));return}
 if(s.niv===1){apercu(id);legende(nomR(id),aideR(id)+(RG.PROCHAINE.has(id)?' '+x.prochaine+'.':''),id==='debit'?etat(pc()).o.mbps!=null?T('main'):rem(T('par'),{p:x.profils.noms[etat(pc()).prof]}):'',id);return}
 if(regle(s.id)){apercu(s.id,s.k);legende(nomR(s.id),aideR(s.id),'',s.id,s.k);return}
 const i=+id.slice(1),o=opts(s.id)[i];if(!o)return;if(!o.off)apercu(s.id,i);legende(o.n,o.d,o.off?T('non'):i===actuel(s.id)?T('actuel'):'',s.id,o.off?null:i)}
function avis(x){const p=$('.h-dit',U);p.innerHTML=picto('ok')+`<span>${ech(x)}</span>`;clearTimeout(p._t);if(p.hidden){p.hidden=false;Mouv.ouvre(p,{items:[]})}p._t=setTimeout(()=>Mouv.ferme(p).then(()=>p.hidden=true),1700)}

/* ----- choisir ----- */
async function teste(){const j=++j0,x=X().test;for(let i=0;i<5;i++){if(j!==j0)return;legende(T('testEn'),Y(x.etapes[i]),`${i+1} / 5`,'garder');await attendre(CALME.matches?120:620)}if(j!==j0)return;const st=etat(pc());st.auto=RG.resultat('cable',pc(),D);st.prof=3;st.o={};bruit('lamp');s.niv=1;va(-1,'profil');avis(T('teste'))}
function pose(id,k){const st=etat(pc()),o=RG.pcEtat(pc().id);if(id==='profil'){if(k===3&&!st.auto){teste();return true}st.prof=k;st.o={}}else if(['codec','couleurs','transport','debit'].includes(id)){const z=avec(id,k);st.o=z.o}
 else if(id==='ouvrir')o.apps.tv[0]=k;else if(id==='fermer'||id==='saufbureau')o.apps.tv[id==='fermer'?1:2]=k;else if(id==='langue'){if(lit(id)!==k)setTimeout(()=>$$('#coque>button')[1]?.click())}else if(id==='sons')setTimeout(()=>$$('#coque>button')[3]?.click());
 else{coffre(id)[id]=k;if(id==='titres')window.CHOIX.pose('titres',{...window.CHOIX.lis('titres',{}),[pc().id]:!!k})}}
async function reveille(){const j=++j0;for(const[e,ms]of[['envoi',900],['attente',2600]]){s.rv=e;dessine();await attendre(ms);if(j!==j0)return}s.rv='';s.etat=0;bruit('lamp');outil();s.niv=1;va(1)}
function ok(id){const x=X();if(s.j){jOk(id);return}
 if(s.niv===0){s.r=id;s.niv=1;bruit('notch');va(1);return}
 if(id==='retour'){retour();return}if(id==='reveiller'){if(!s.rv)reveille();return}
 if(s.niv===1){s.id=id;if(id==='nettete'&&!etat(pc()).v.agrandir){bruit('snag');return}
  if(OUI.has(id)){pose(id,lit(id)?0:1);bruit('notch');dessine();return}
  if(BOUTON.has(id)){if(id==='journal'){journal('dans');return}const h={hdrcal:'manettes',manettes:'manettes',accueil:'bienvenue',reveil:'admin'}[id];if(h){location.hash=h;return}if(s.occupe)return;s.occupe=id;dessine();attendre(1500).then(()=>{s.occupe='';if(s.niv===1)dessine();avis(id==='relance'?x.maj.ajour:id==='version'?x.maj.ajour:x.app.derniere)});return}
  s.niv=2;s.k=regle(id)?(id==='debit'?RG.calcul(etat(pc()),pc(),D).mbps:lit(id)):0;delete s.mem[cleM()];bruit('notch');va(1);return}
 if(id==='debauto'){delete etat(pc()).o.mbps;s.niv=1;va(-1,s.id);avis(x.saved);return}
 if(regle(s.id)){pose(s.id,s.k);s.niv=1;bruit('notch');va(-1,s.id);avis(x.saved);return}
 const i=+id.slice(1),o=opts(s.id)[i];if(o.off){bruit('snag');return}if(pose(s.id,i))return;s.niv=1;bruit('notch');va(-1,s.id);avis(x.saved)}
function retour(){j0++;if(s.j){s.j=null;s.niv=1;va(-1,'journal');return}if(s.niv===0){location.hash='tv';return}const id=s.niv===2?s.id:s.r;s.niv--;bruit('back');va(-1,id)}
function glisse(d){if(s.id==='nettete')s.k=borne(s.k+d*5,0,100);else{const mx=RG.plage(RG.calcul(etat(pc()),pc(),D)),P=PAS.filter(v=>v<=mx),i=P.findIndex(v=>v>=s.k),n=P[borne(P[i]===s.k?i+d:d>0?i:i-1,0,P.length-1)];s.k=n}RG.poser($('.h-li',U),listeH());foyer('reg')}

/* ----- le journal par QR code : ce qu'il contient, puis le code ----- */
const FIN={expire:['expire','expireT','nouveau'],relais:['relais','relaisT','encore'],vieux:['vieux','vieuxT','fini'],trop:['trop','tropT','fini']};
function journal(e){j0++;const n=!s.j;s.j={e};s.app=1;s.r='appareil';s.niv=2;s.id='journal';n?va(1):va(1);if(e==='prep')prepare()}
async function prepare(){const j=++j0;await attendre(1100);if(j!==j0||!s.j)return;s.j.e='envoi';dessine();await attendre(1300);if(j!==j0||!s.j)return;s.j.e='qr';bruit('lamp');va(1)}
const jListe=()=>{const e=s.j.e,P=(a,b)=>`<div class="h-jt"><p class="gd">${ech(a)}</p>${b?`<p>${ech(b)}</p>`:''}</div>`;
 if(e==='dans')return P(T('j.avantT'),T('j.rien'))+it('voir',T('j.voir'),{c:'pr'})+it('annuler',T('j.annuler'));
 if(e==='prep'||e==='envoi')return`<div class="h-jt"><p class="gd">${ech(T('j.'+e))}</p><i class="h-att"></i></div>`+it('annuler',T('j.annuler'));
 if(e==='qr')return P(T('j.scan'),T('j.chiffre'))+it('fini',T('j.fini'));
 if(e==='ouvert')return P(T('j.ouvert'),T('j.ouvertT'))+it('fini',T('j.fini'),{c:'pr'});
 const f=FIN[e];return P(T('j.'+f[0]),T('j.'+f[1]))+it(f[2],T('j.'+f[2]),{c:f[2]==='fini'?'':'pr'})+(f[2]==='fini'?'':it('annuler',T('j.annuler')))};
const jAp=()=>{const e=s.j.e;return e==='qr'?`<div class="h-qr">${qr().replace(/aria-label="[^"]*"/,`aria-label="${ech(T('j.qr'))}"`)}<b class="mono">${ech(rem(T('j.reste'),{m:59}))}</b></div>`:e==='ouvert'?`<div class="h-fi ce">${picto('phone','gr')}${picto('ok','ok')}</div>`:e==='dans'?jDans():e==='prep'||e==='envoi'?`<div class="h-qr att">${qr()}</div>`:`<div class="h-fi ce mal">${picto(e==='expire'?'horloge':e==='relais'?'nuage':'info','gr')}</div>`};
const jLeg=()=>RG.poser($('.h-leg',U),s.j.e==='dans'?'':'');
function jOk(id){bruit('notch');if(id==='voir'||id==='nouveau'||id==='encore')journal('prep');else retour()}

/* ----- télécommande et clavier ----- */
actions(E,{ok});
E.addEventListener('pointerover',e=>{const b=e.target.closest('.h-it');if(b&&U.contains(b)&&!b.classList.contains('vu')&&s.dev==='tv')foyer(b.dataset.id)});
document.addEventListener('keydown',e=>{if(!sc.classList.contains('on')||s.dev!=='tv'||e.metaKey||e.ctrlKey||e.target.closest?.('#coque,.h-outils'))return;
 if(e.key==='Escape'||e.key==='Backspace'){e.preventDefault();e.stopPropagation();retour();return}
 const v={ArrowDown:1,ArrowUp:-1}[e.key],h={ArrowRight:1,ArrowLeft:-1}[e.key];if(!v&&!h)return;e.preventDefault();e.stopPropagation();const B=$$('.h-it',$('.h-li',U)).filter(b=>!b.closest('.m-fantome')),i=B.findIndex(b=>b.classList.contains('vu'));
 if(v){const b=B[i+v];if(b)foyer(b.dataset.id)}else if(s.niv===2&&regle(s.id)&&!s.j&&B[i]?.dataset.id==='reg')glisse(h);else if(h<0)retour();else if(s.niv<2&&!s.j&&!OUI.has(B[i]?.dataset.id))B[i]?.click()},true);

/* ----- au téléphone : les réglages de l'app, par le moteur de computer.js ----- */
const TEL=RG.reglages('tvset-tel',{tel:true,app:true,dans:PE});
const poste=()=>{const tel=s.dev==='tel';E.classList.toggle('nuit',!tel);U.hidden=tel;PO.hidden=!tel;PO.classList.toggle('on',tel);if(tel){TEL.r=null;PO.dispatchEvent(new CustomEvent('montre'))}else{PO.dispatchEvent(new CustomEvent('cache'));monte()}};
const outil=outils('tvset',()=>[{k:'dev',nom:SU('sel.appareil'),v:s.dev,opts:[['tv',SU('sel.app.0')],['tel',SU('sel.app.1')]]},...(s.dev==='tel'?[]:[{k:'page',nom:SU('sel.page'),v:s.j?2:s.app,opts:SU('sel.pages').map((n,i)=>[i,n])},s.j?{k:'je',nom:SU('sel.etat'),v:s.j.e==='prep'||s.j.e==='envoi'?'qr':s.j.e,opts:['dans','qr','ouvert','expire','relais','vieux','trop'].map((v,i)=>[v,SU('sel.jetats.'+i)])}:{k:'etat',nom:SU('sel.etat'),v:s.etat,opts:SU('sel.etats').map((n,i)=>[i,n])}])],
 (k,v)=>{j0++;if(k==='dev'){s.dev=v;s.j=null;poste()}else if(k==='page'){s.j=null;s.niv=0;s.etat=s.etat&&+v===0?s.etat:0;s.app=+v?1:0;s.r=s.app?'comptes':'image';if(+v===2){s.mem={};s.j={e:'dans'};s.r='appareil';s.niv=2;s.id='journal'}monte()}else if(k==='je'){s.j={e:v};s.niv=2;va(1)}else{s.etat=+v;s.rv='';s.niv=0;s.mem={[(s.app)+'|']:s.etat&&!s.app?'veille':undefined};monte()}});
document.addEventListener('langue',()=>{if(sc.classList.contains('on')&&s.dev==='tv')monte()});
sc.addEventListener('montre',()=>{j0++;const p=window.TVSET.page;window.TVSET.page='';Object.assign(s,{app:p==='app'?1:0,dev:p==='tel'?'tel':p?'tv':s.dev,niv:0,r:p==='app'?'comptes':'image',etat:0,j:null,rv:'',mem:{}});poste();outil()});sc.addEventListener('cache',()=>{j0++;PO.dispatchEvent(new CustomEvent('cache'))});
// link.js : TVSET.ouvre('ordi') ou ('app') depuis la télé, ('tel') depuis le téléphone
window.TVSET={page:'',ouvre(p){this.page=p;location.hash='tvset'},s,ok,va,monte,foyer,journal,poste,outil:()=>outil()};
}

/* ===== Le prêt : l'hôte et l'ami, au même moment ===== */
{
const sc=$('[data-scene=pret]'),E=$('.ecran',sc),T=k=>SU('pr.'+k),N=()=>({h:T('h'),a:T('a'),n:T('n')}),R=(k,o)=>rem(T(k),{...N(),...o});
E.innerHTML='<div class="h-etage"><i class="pl"></i><i class="cr"></i><i class="tr"></i></div>';
const dev=c=>{const el=document.createElement('div');el.className='ecran h-dev '+c;el.innerHTML='<div class="l-ui h-ui"></div>';const l=document.createElement('p');l.className='h-lab';E.append(l,el);return{el,ui:el.firstChild,l,B:null,key:null}};
const H=dev('hote'),P=dev('pc'),A=dev('ami');
// chaque moment dit ce que voit l'hôte et ce que voit l'ami
const MO={libre:['libre','dispo'],code:['code','code'],motdepasse:['libre','mdp'],demande:['demande','attente'],refus:['libre','refus'],muet:['libre','muet'],creneau:['creneau','prep'],annule:['libre','annule'],arrivee:['prepare','arrivee'],lanceur:['prete','lanceur'],jeu:['prete','jeu'],preavis:['reprise','jeu'],fin:['revenu','finR'],rendu:['revenu','finA'],coupure:['perdu','perduA'],
 occupe:['session','occupe'],ailleurs:['prete','ailleurs'],verrou:['libre','verrou'],off:['libre','off'],hors:['eteint','hors'],lien:['libre','lien'],compte:['libre','compte'],invitation:['libre','invitation'],regarder:['libre','regarder'],regarde:['session','regarde']};
const GR=[['moments',['libre','code','motdepasse','demande','refus','muet','creneau','annule','arrivee','lanceur','jeu','preavis','fin','rendu','coupure']],['cas',['occupe','ailleurs','verrou','off','hors']],['ajout',['lien','compte','invitation']],['voir',['regarder','regarde']]];
const DUREE={demande:120,creneau:118,preavis:118,coupure:900};
// Ce que l'hôte permet : la liste de « Apps permises » (computer.js) dès qu'on l'a changée ; sinon l'exemple, Steam et cinq jeux. La dernière partie passe en tête.
const EXEMPLE=['steam','cap','quin','col','cita','potager'],jeuL=k=>k!=='steam'&&!k.startsWith('app:');
const permis=()=>{const p=RG.pcEtat('main').permises;if(p.join()==='Steam,Playnite')return EXEMPLE;return p.map(n=>n==='Steam'?'steam':(JEUX.par.main||[]).concat(RG.titresDe('main')).find(k=>nomT(k)===n)||'app:'+n)};
const LANC=()=>{const p=permis(),d=p.includes(s?.titre)&&jeuL(s.titre)?s.titre:p.find(jeuL);return d?[d,...p.filter(k=>k!==d)]:p};let LAN=EXEMPLE;
const motsN=n=>T('nombres')[n]??n,permisT=(q='')=>{const p=permis(),n=p.filter(jeuL).length,z=p.length===n+1&&p.includes('steam')&&n>1?rem(T('steamEt'+q),{n:motsN(n),h:T('h')}):rem(T('appsN'+q),{n:motsN(p.length),h:T('h')});return z[0].toUpperCase()+z.slice(1)};
const permisH=()=>`<div class="h-per"><span><b>${ech(T('permises'))}</b><small>${ech(permisT())}</small></span><span class="v" aria-hidden="true">${permis().slice(0,6).map(k=>jeuL(k)?jaq(k):`<i>${picto('apps')}</i>`).join('')}</span></div>`;
let s={vue:'deux',hote:'tel',ami:'ordi',m:'lanceur',t:0,k:0,foc:'',cree:true,duree:1,steam:0,copie:false,rendre:false,ouvre:'',titre:'cap',ask:false,vu:false,faux:false,oeil:false,ecran:0,menu:false,bon:false,fini:false},j=0,tic=0;
const mmss=n=>`${n/60|0}:${String(n%60).padStart(2,'0')}`,etH=()=>MO[s.m][0],etA=()=>MO[s.m][1];
const nomL=k=>k==='steam'?'Steam':k.startsWith('app:')?k.slice(4):nomT(k),grand=k=>jeuL(k)?ART.large(k):'';

/* ----- pièces communes ----- */
const temps=(p,c='')=>`<i class="h-tps ${c}" style="--p:${(p*100).toFixed(1)}%" aria-hidden="true"></i>`;
const dia=(html,c='')=>`<div class="h-voi" data-k="voi"></div><section class="h-dia ${c}" data-k="dia" role="dialog" aria-modal="true">${html}</section>`;
const seg=(nom,k,vals)=>`<div class="h-seg"><span>${ech(nom)}</span>${choix(nom,vals,s[k],'choix-'+k)}</div>`;
const mdpC=(id,val)=>`<label class="champ h-mdp ${s.faux?'faux':''}"><span>${ech(T('motdepasse'))}</span><span><input id="${id}" type="${s.oeil?'text':'password'}" value="${val}" autocomplete="off" spellcheck="false" autocapitalize="off"><button type="button" class="bt nu pt" data-a="oeil">${ech(T(s.oeil?'masquer':'afficher'))}</button></span></label>`;
const cadre=(d,html)=>(d==='app'||d==='ordi'?`<div class="fen"><span class="feux"><i></i><i></i><i></i></span>KyberNow Link</div>`:d==='tel'?`<div class="p-stat" aria-hidden="true"><b>${T('heure')}</b></div><div class="p-indic" aria-hidden="true"></div>`:'')+html;
const col=({v='',e,os='',t,x='',b='',plus='',c=''})=>`<div class="h-col ${c}">${e?`<p class="h-etat">${voyant(v)}<b>${ech(e)}</b>${os?`<span class="d2">${ech(os)}</span>`:''}</p>`:''}<h1>${ech(t)}</h1>${x?`<p class="h-x">${ech(x)}</p>`:''}${plus}${b?`<div class="h-act">${b}</div>`:''}</div>`;
const G=(x,a,c='pr',v='')=>bt(x,a,c+' gr','',v);

/* ----- ce que voit l'hôte ----- */
function hoteH(d){const e=etH(),n=N();
 if(e==='prete'||e==='prepare'&&d)return cadre(d,col(e==='prepare'?{v:'veille',e:T('n'),t:R('prepare')}:{e:T('n'),os:'',t:R('prete'),x:s.m==='ailleurs'?rem(T('jusqua'),{t:'20 h'}):rem(T('jusqua'),{t:T('fin')})+'.',plus:temps(.66)+`<p class="h-x p2">${ech(R('reprendreT'))}</p>`,b:G(T('reprendre'),'reprendre','')}));
 if(e==='reprise')return cadre(d,col({v:'veille',e:T('n'),t:rem(T('reprise'),{t:mmss(s.t)}),x:R('repriseT'),plus:temps(s.t/120,'av'),b:G(T('toutdesuite'),'tout','')}));
 if(e==='revenu')return cadre(d,col({e:T('n'),t:T('revenu'),x:(s.m==='rendu'?R('renduT')+' ':'')+T('revenuT'),b:G(T('connecter'),'rien')}));
 if(e==='perdu')return cadre(d,col({v:'alerte',e:R('prete'),t:R('perdu'),x:T('perduT'),plus:temps(s.t/900),b:G(T('reprendre'),'tout','')}));
 if(e==='eteint')return cadre(d,col({v:'eteint',e:T('hors'),os:T('os'),t:T('n'),b:G(t('ti.reveiller'),'rien')}));
 const fond=cadre(d,col({e:T('enligne'),os:T('os'),t:T('n'),x:s.vu?'':s.m==='refus'?R('refusH'):s.m==='muet'?R('muetH'):s.m==='annule'?R('annuleH'):'',b:G(T('connecter'),'rien')+G(T('preter'),'preter','')}));
 if(e==='code')return fond+dia(s.cree?`<h2>${ech(R('titre'))}</h2><div class="h-code"><div>${tuiles('724 056')}<p class="d2">${ech(T('codeT'))}</p><div class="h-bts">${bt(T(s.copie?'copie':'copier'),'copier','pt',s.copie?'ok':'')}${bt(T('annulerCode'),'annulecode','nu pt')}</div></div>${qr()}</div>${permisH()}<p class="d2">${ech(T('aide'))}</p>`:`<h2>${ech(R('titre'))}</h2>${seg(T('duree'),'duree',T('dureeV'))}${seg(T('steam'),'steam',T('steamV'))}<p class="d2">${ech(R('steamT.'+s.steam))}</p>${permisH()}<p class="h-gar">${ech(T('garde'))}</p><div class="h-bts">${bt(T('creer'),'creer','pr gr')}${bt(T('annuler'),'fermer','nu gr')}</div>`,'lar');
 if(e==='demande')return fond+dia(demandeD());
 if(e==='creneau')return fond+dia(creneauD());
 return fond}
const demandeD=()=>`<p class="h-etat">${voyant('veille')}<span class="d2">${ech(rem(T('loin'),{d:{ordi:'Mac',tel:'iPhone',tele:'Apple TV'}[s.ami]}))}</span></p><h2>${ech(R('veut'))}</h2><p>${ech(T('veutT'))}</p>${temps(s.t/120)}<div class="h-bts">${bt(T('accepter'),'accepter','pr gr')}${bt(T('refuser'),'refuser','gr')}</div>`;
const creneauD=()=>`<p class="h-etat">${voyant('veille')}<b>${ech(R('crenA'))}</b></p><h2>${ech(rem(T('crenT'),{t:mmss(s.t)}))}</h2><p>${ech(T('crenD'))}</p>${temps(s.t/120)}<div class="h-bts">${bt(T('compris'),'compris','pr gr')}${bt(T('pasfois'),'pasfois','gr')}</div>`;
// en session : l'avis vient en haut à droite, l'image reste
const sessionH=()=>{const e=etH();return`<img class="h-img" src="img/jeu.webp" alt="">${(e==='demande'||e==='creneau'||s.m==='annule')&&!s.vu?`<section class="h-avis nuit" data-k="avis" role="${s.m==='annule'?'status':'alertdialog'}">${e==='demande'?demandeD():e==='creneau'?creneauD():`<h2>${ech(T('annuleS'))}</h2><p>${ech(R('annuleH'))}</p><div class="h-bts">${bt(T('compris'),'compris','gr')}</div>`}</section>`:''}`};
// l'écran du PC : couvert, il dit qui l'emprunte et comment le reprendre. Entrée et Échap suffisent.
function pcH(){const e=etH(),pr=e==='prete'||e==='perdu'||e==='prepare',re=e==='reprise';if(!pr&&!re)return`<img class="h-img" src="img/pro.webp" alt="">`;const[a,b,c,d]=T('touches');
 return`<div class="h-couv nuit ${re?'re':s.ask?'as':''}"><header>${logo('share','spectre')}<b class="mono">${ech(T('heure'))}</b></header><div class="ce"><h1>${ech(s.ask&&!re?T('question'):re?rem(T('pcReprise'),{t:mmss(s.t)}):R('couvre'))}</h1><p>${ech(s.ask&&!re?R('questionT'):re?R('repriseT'):rem(T('jusqua'),{t:T('fin')})+'.')}</p></div><footer role="status">${re?`<button type="button" data-a="tout"><kbd>${ech(a)}</kbd>${ech(T('pcTout'))}</button>`:s.ask?`<button type="button" data-a="reprendre"><kbd>${ech(a)}</kbd>${ech(b)}</button><button type="button" data-a="nonpc"><kbd>${ech(c)}</kbd>${ech(d)}</button>`:`<button type="button" data-a="askpc">${ech(T('entree'))}</button>`}</footer></div>`}

/* ----- ce que voit l'ami ----- */
const vosO=()=>`<div class="h-vos"><h2>${ech(T('vos'))}</h2><span>${`<span class="vg"><img src="img/v-jeu2.webp" alt="">${petit('spectre')}</span>`}<b>${ech(t('ti.sam'))}</b></span></div>`;
function amiH(d){const e=etA(),o=R('de');
 const F={dispo:['','dispoT','emprunter','emprunter'],occupe:['veille','occupeT','demander','demanderA'],ailleurs:['veille','ailleursT'],verrou:['veille','verrouT'],off:['eteint','offT'],hors:['eteint','horsT']};
 const carte=k=>{const[v,x,b,a]=F[k];return cadre(d,col({v,e:T(k),t:o,x:R(x),b:b?G(R(b),a):''})+(d==='tel'?'':vosO()))};
 if(F[e])return carte(e);
 if(e==='attente')return cadre(d,col({v:'veille',e:o,t:R('attente'),x:rem(T('attenteT'),{t:mmss(s.t)}),plus:temps(s.t/120),b:G(T('annuler'),'annulerA','')}));
 if(e==='refus')return cadre(d,col({v:'eteint',e:o,t:R('refus'),x:T('refusT'),b:G(T('fermer'),'fermer','')}));
 if(e==='muet')return cadre(d,col({v:'eteint',e:o,t:R('muet'),x:T('muetT'),b:G(T('redemander'),'demanderA')+G(T('fermer'),'fermer','')}));
 if(e==='annule')return cadre(d,col({v:'eteint',e:o,t:R('annule'),x:T('annuleT'),b:G(T('fermer'),'fermer','')}));
 if(e==='prep')return cadre(d,col({v:'veille',e:o,t:T('prep'),plus:'<i class="h-att"></i>',b:G(T('annuler'),'annulerA','')}));
 if(e==='mdp')return carte('dispo')+dia(`<h2>${ech(R('mdp'))}</h2><p>${ech(R('mdpT'))}</p><form data-f="mdp"><label class="champ ${s.faux?'faux':''}"><span>${ech(T('identifiant'))}</span><input id="h-id" value="sam" autocomplete="off" spellcheck="false"></label>${mdpC('h-mp','meridien')}<label class="h-ret"><input type="checkbox" checked>${ech(T('retenir'))}</label><p class="p-err" role="status">${ech(s.faux?T('mdpFaux'):'')}</p><div class="h-bts"><button class="bt pr gr"><span>${ech(T('emprunter'))}</span></button>${bt(T('annuler'),'fermer','nu gr')}</div></form>`);
 if(e==='code')return carteV(d)+dia(`<h2>${ech(T('codeA'))}</h2><p>${ech(R('codeAT'))}</p><form data-f="code"><label class="champ h-cinq"><span class="sr">${ech(T('codeA'))}</span><input id="h-co" class="mono" inputmode="numeric" maxlength="7" value="724 056" autocomplete="off"></label><div class="h-bts"><button class="bt pr gr"><span>${ech(T('rejoindre'))}</span></button>${bt(T('annuler'),'fermer','nu gr')}</div></form>`);
 if(e==='lien')return carteV(d)+dia(`<div class="h-duo">${petit('spectre')}</div><h2>${ech(R('lien'))}</h2><p>${ech(T('lienT'))}</p><div class="h-bts">${bt(T('ajouter'),'ajoute','pr gr')}${bt(T('annuler'),'fermer','nu gr')}</div>`);
 if(e==='compte')return carteV(d)+dia(`<h2>${ech(T('compteTi'))}</h2><p>${ech(R('compteT'))}</p><form data-f="ajoute"><label class="champ"><span>${ech(T('adresse'))}</span><input class="mono" value="192.168.1.24:8080" autocomplete="off" spellcheck="false"></label><div class="h-2"><label class="champ"><span>${ech(T('identifiant'))}</span><input value="sam" autocomplete="off" spellcheck="false"></label>${mdpC('h-mp2','meridien')}</div><div class="h-bts"><button class="bt pr gr"><span>${ech(T('ajouter'))}</span></button>${bt(T('annuler'),'fermer','nu gr')}</div></form>`,'lar');
 if(e==='invitation')return carteV(d)+dia(`<h2>${ech(R('inv'))}</h2><p>${ech(T('invT'))}</p><form data-f="inv">${mdpC('h-mp3','')}<p class="p-err" role="status">${ech(s.faux?T('invFaux'):'')}</p><div class="h-bts"><button class="bt pr gr"><span>${ech(T('invB'))}</span></button>${bt(T('annuler'),'fermer','nu gr')}</div></form>`).replace('<input id="h-mp3"','<input id="h-mp3" placeholder="xxxx-xxxx-xxxx"');
 if(e==='regarder')return cadre(d,col({e:T('enligne'),t:R('regarder',{n:T('n').replace(/ /g,'\u00a0')}),x:R('regarderT'),plus:`<h2 class="h-q">${ech(T('regQ'))}</h2><div class="h-ecs">${[['jeu','2560 × 1440'],['pro','1920 × 1080']].map(([i,z],k)=>`<button type="button" data-a="ecran" data-v="${k}"><img src="img/v-${i}.webp" alt=""><b>${ech(rem(T('ecran'),{i:k+1}))}</b><small>${z}${k?'':' · '+ech(T('principal'))}</small></button>`).join('')}</div>`,c:'haut'}));
 if(e==='regarde')return`<img class="h-img" data-k="i${s.ecran}" src="img/${s.ecran?'pro':'jeu'}.webp" alt=""><div class="h-barre nuit" data-k="bar">${symbole('share','spectre')}<span><b>${ech(R('vousR'))}</b><small>${ech(T('spectateur'))}</small></span><span class="choix">${[0,1].map(i=>`<button type="button" aria-pressed="${i===s.ecran}" data-a="ecran" data-v="${i}">${ech(rem(T('ecran'),{i:i+1}))}</button>`).join('')}</span>${bt(T('arreter'),'fermer','pt')}</div>`;
 if(e==='arrivee'||e==='lanceur')return lanceurH();
 if(e==='jeu')return jeuH();
 const fi={finR:['finiR','finiRT'],finA:['finiA','finiRT'],perduA:['perduA','perduAT']}[e];
 return`<img class="h-img flou" src="${grand(s.titre)||'img/jeu.webp'}" alt=""><div class="h-fin nuit">${logo('share','spectre')}<h1>${ech(R(fi[0]))}</h1><p>${ech(rem(R(fi[1]),{t:mmss(s.t)}))}</p>${e==='perduA'?temps(s.t/900):''}<div class="h-act">${e==='perduA'?G(T('revenir'),'revenir')+G(T('fermer'),'fermer',''):G(T('fermer'),'fermer','')}</div></div>`}
const carteV=d=>cadre(d,`<div class="h-col vide"><h1>${ech(t('ti.sam'))}</h1></div>`);

/* le lanceur : une petite console, à l'ami le temps du prêt. Rien du bureau, ni des fichiers, ni des fenêtres. */
function lanceurH(){LAN=LANC();s.k=borne(s.k,0,Math.max(0,LAN.length-1));const k=LAN[s.k]||'steam',st=!jeuL(k),de=s.k===0&&!st,ar=s.m==='arrivee';
 return`<div class="h-lan nuit ${ar?'ar':''} ${s.ouvre?'ou':''}"><div class="fd" data-k="f${s.ouvre||k}">${st?'<i></i>':`<img src="${grand(k)}" alt="">`}</div><i class="vo"></i>
 ${ar?`<div class="spl" data-k="spl"><svg viewBox="-1 -1 50 50" aria-hidden="true"><g class="a">${plat(S_MG)}</g><g class="b">${facettes('b','spectre')}</g></svg><p role="status" class="${s.bon?'bon':''}">${ech(R(s.bon?'bonne':'arrive'))}</p>${s.bon?'':'<i class="h-att"></i>'}</div>`
 :s.ouvre?`<div class="spl ouv" data-k="ouv"><h1>${ech(nomL(s.ouvre))}</h1><p role="status">${ech(rem(T('ouvre'),{t:nomL(s.ouvre)}))}</p><i class="h-att"></i></div>`
 :`<header>${logo('share','spectre')}<div><span>${ech(R('par'))}</span><b>${ech(T('reste'))}</b></div><i class="h-tps" style="--p:66%"></i><b class="mono">${ech(T('heure'))}</b></header>
 <div class="inf" aria-live="polite"><p>${ech(T(de?'derniere':'permise'))}</p><h1>${ech(nomL(k))}</h1><p>${ech(T(de?'derniereT':k==='steam'?'steamA':st?'autre':'jeuT'))}</p><p class="pm">${ech(permisT('P'))}</p></div>
 <div class="ran" role="list">${LAN.map((q,i)=>`<div role="listitem"><button type="button" class="h-tu ${i||!jeuL(q)?'':'der'}" data-l="${q}" data-a="lance" data-v="${i}" data-foc="t${i}" tabindex="${s.foc==='rendre'||i!==s.k?-1:0}" aria-label="${ech(i||!jeuL(q)?nomL(q):rem(T('reprendreJ'),{t:nomL(q)}))}">${!jeuL(q)?`<span class="stm">${picto('apps')}<b>${ech(nomL(q))}</b></span>`:i?jaq(q):`<img src="${grand(q)}" alt=""><span class="q"><small>${ech(T('derniere'))}</small><b>${ech(rem(T('reprendreJ'),{t:nomL(q)}))}</b></span>`}</button></div>`).join('')}</div>
 <footer><span class="aid" aria-hidden="true">${T('aides').map((z,i)=>`<span><kbd>${['A','B','✥'][i]}</kbd>${ech(z)}</span>`).join('')}</span><button type="button" class="bt" data-a="rendre" data-foc="rendre" tabindex="${s.foc==='rendre'?0:-1}">${ech(T('rendre'))}</button></footer>`}
 ${s.rendre?dia(`<h2>${ech(R('rendreQ'))}</h2><p>${ech(T('rendreT'))}</p><div class="h-bts">${bt(T('annuler'),'nonrendre','gr')}${bt(T('rendre'),'ouirendre','gr dan')}</div>`):''}</div>`}
// en jeu : l'avis arrive en grand, puis se range dans le coin. Il ne prend ni la manette ni le clavier.
const jeuH=()=>`<img class="h-img" data-k="g${s.titre}" src="${grand(s.titre)||'img/jeu2.webp'}" alt="">${s.m==='preavis'?`<div class="h-pre nuit ${s.t>111?'gd':''}" data-k="pre">${temps(s.t/120,'av')}<p><b>${ech(s.t>111?rem(R('avis'),{t:mmss(s.t)}):T('avisC'))}</b>${s.t>111?`<span>${ech(T('avisT'))}</span>`:`<span class="mono">${mmss(s.t)}</span>`}</p></div><p class="sr" role="status" data-k="lu">${ech(rem(R('avis'),{t:'2 min'}))}. ${ech(T('avisT'))}</p>`:''}`;

/* ----- la scène : une vue, ou les deux côtés et l'écran du PC ----- */
const DIM={tel:[390,844],app:[1280,800],session:[1280,800],pc:[1280,800],ordi:[1280,800],tele:[1280,720],couche:[844,390]};
const lance=()=>['arrivee','lanceur','jeu','finR','finA','perduA','regarde'].includes(etA());
function pose(D,d,x,y,k,la){const[w,h]=DIM[d];D.el.hidden=D.l.hidden=!la;if(!la)return;D.d=d;D.el.dataset.d=d;D.el.classList.toggle('nuit',d==='tele');D.el.style.cssText=`left:${x}px;top:${y}px;width:${w}px;height:${h}px;transform:scale(${k});--ray:${(k===1&&w===1280?0:d==='tel'||d==='couche'?44:14/k)}px`;D.l.style.cssText=`left:${x}px;top:${y-32}px;width:${w*k}px`}
function montre(D,cle,html,bloc,sens){const u=D.ui,n=D.key!==cle;D.el.classList.toggle('sans',!bloc);if(bloc)leBloc(D);
 if(!n)RG.arrive(RG.poser(u,html));else if(D.key===null||!sens||Mouv.calme)u.innerHTML=html;else Mouv.passe(u,()=>{u.innerHTML=html},{sens,items:'.h-col>*,.h-act>*,.h-lan>header,.inf>*,.ran>*,.h-fin>*,.h-couv>*'});
 const d=$(':scope>:is(.h-dia,.h-avis),.h-lan>.h-dia',u);if(d&&(n||!D.dia))Mouv.ouvre(d,{depuis:D.dep?.isConnected?D.dep:undefined});D.dia=!!d;D.dep=null;D.key=cle;const a=document.activeElement;if(n&&D===A&&D.d==='tele'&&s.m!=='lanceur'&&(a===document.body||!a||D.el.contains(a)))$('input,.bt',d||u)?.focus({preventScroll:true});else if(d&&n&&(a===document.body||D.el.contains(a)))$('input,.bt',d)?.focus({preventScroll:true})}
function leBloc(D){const tel=D.d==='tel',tv=D.d==='tele',v=tel?{x:195,y:236,s:228}:tv?{x:300,y:300,s:390}:{x:296,y:330,s:420},off=D===H?etH()==='eteint':['hors','off'].includes(etA());if(!D.B){D.B=new BlocVif(D.el,{v});D.el.prepend(D.B.el)}D.B.o.nuit=tv;D.B.habille();D.B.taille();D.B.set(v);D.B.image(D===H?'img/jeu.webp':/^(code|lien|compte|invitation)$/.test(etA())?'img/jeu2.webp':'img/jeu.webp');D.B.mode(off?'eteint':'pret','spectre')}
function dessine(sens){const deux=s.vue==='deux',eH=etH(),enS=s.hote==='session'&&['demande','creneau','session','libre'].includes(eH)&&!deux,hd=deux?'tel':s.hote==='session'&&!enS?'app':s.hote,l=lance(),ad=s.ami==='tel'?(l?'couche':'tel'):s.ami;E.classList.toggle('deux',deux);
 if(deux){pose(H,'tel',56,66,.82,true);const[w]=DIM[ad],k=ad==='tel'?.5:758/w;pose(A,ad,ad==='tel'?700:460,66,ad==='tel'?.53:k,true);pose(P,'pc',460,574,.262,true)}
 else if(s.vue==='hote'){pose(A,ad,0,0,1,false);pose(P,'pc',0,0,1,s.hote==='pc');hd==='tel'?pose(H,'tel',476,52,.84,true):pose(H,hd==='pc'?'app':hd,0,0,1,s.hote!=='pc')}
 else{pose(H,'tel',0,0,1,false);pose(P,'pc',0,0,1,false);ad==='tel'?pose(A,'tel',476,52,.84,true):ad==='couche'?pose(A,ad,67,140,1.357,true):ad==='tele'?pose(A,ad,0,40,1,true):pose(A,ad,0,0,1,true)}
 H.l.textContent=rem(T('chez'),{x:T('h')});A.l.textContent=rem(T('chez'),{x:T('a')});P.l.innerHTML=`<b>${ech(T('pc'))}</b>${deux&&['prete','perdu','prepare'].includes(eH)?`<span>${ech(T('entree'))}</span>`:deux&&eH==='reprise'?`<span>${ech(rem(T('pcReprise'),{t:mmss(s.t)}))}</span>`:''}`;if(deux)P.l.style.cssText='left:816px;top:690px;width:380px';
 if(!H.el.hidden)enS?montre(H,'session'+(s.m==='annule'?'a':''),sessionH(),false,sens):montre(H,H.d+eH+(eH==='code'?s.cree:'')+(s.vu?'v':''),hoteH(H.d==='app'?'app':'tel'),true,sens);
 if(!P.el.hidden)montre(P,'pc'+(['prete','perdu','prepare'].includes(eH)?'c'+s.ask:eH==='reprise'?'r':''),pcH(),false,sens);
 if(!A.el.hidden){const e=etA(),plein=lance();montre(A,A.d+(e==='lanceur'||e==='arrivee'?'lan'+(e==='arrivee')+s.ouvre:e)+(e==='regarde'?'':''),amiH(A.d),!plein,sens)}
 foc()}
// le foyer du lanceur suit la manette ; ailleurs, il reste où il est
function foc(force){if(A.el.hidden||s.m!=='lanceur'||s.ouvre)return;const f=s.rendre?$('.h-dia .bt',A.ui):$(`[data-foc="${s.foc||'t'+s.k}"]`,A.ui),a=document.activeElement;for(const b of $$('.h-tu',A.ui))b.classList.toggle('vu',b===f);$('.h-lan footer .bt',A.ui)?.classList.toggle('vu',b2(f));if(f&&!a?.closest('#coque,.h-outils')&&(force||A.el.contains(a)||a===document.body))f.focus({preventScroll:true})}
const b2=f=>f?.dataset.foc==='rendre';
function va(m,o={}){const de=GR.flatMap(g=>g[1]);const sens=de.indexOf(m)>=de.indexOf(s.m)?1:-1;j++;Object.assign(s,{m,t:DUREE[m]||0,ask:false,vu:false,faux:false,rendre:false,ouvre:'',copie:false,cree:true,bon:false,oeil:false},o);if(m==='lanceur')s.foc='';dessine(sens);outil();
 clearInterval(tic);if(DUREE[m])tic=setInterval(()=>{s.t--;if(s.t<=0){clearInterval(tic);const n={demande:'muet',creneau:'arrivee',preavis:'fin',coupure:'fin'}[s.m];bruit(n==='fin'?'back':'knock');va(n);return}dessine()},1000);
 if(m==='arrivee'){const k=j;attendre(CALME.matches?500:2300).then(()=>{if(k!==j)return;s.bon=true;bruit('pass');dessine();return attendre(1500)}).then(()=>{if(k===j&&s.m==='arrivee')va('lanceur')})}}
async function ouvre(i){const k=j,q=LAN[i];s.k=i;s.foc='';s.ouvre=q;bruit('notch');dessine(1);await attendre(CALME.matches?400:1500);if(k!==j||s.ouvre!==q)return;s.titre=jeuL(q)?q:LAN.find(jeuL)||'cap';va('jeu')}
const dep=b=>{for(const D of[H,A,P])if(D.el.contains(b))D.dep=b};
actions(E,{rien(){},
 preter(v,b){dep(b);va('code',{cree:false});},creer(){s.cree=true;bruit('key');dessine(1)},annulecode(){va('libre')},fermer(){va('libre')},copier(){s.copie=true;bruit('notch');dessine()},'choix-duree'(v){s.duree=+v;dessine()},'choix-steam'(v){s.steam=+v;dessine()},
 accepter(){bruit('key');va('arrivee')},refuser(){bruit('back');va('refus')},compris(){s.vu=true;dessine()},pasfois(){bruit('back');va('annule')},reprendre(){bruit('knock');va('preavis')},tout(){bruit('back');va('fin')},askpc(){s.ask=true;dessine()},nonpc(){s.ask=false;dessine()},
 emprunter(v,b){dep(b);va('motdepasse')},demanderA(){bruit('knock');va('demande')},annulerA(){va('libre')},oeil(){s.oeil=!s.oeil;dessine()},ajoute(){bruit('lamp');va('libre')},revenir(){va('jeu')},ecran(v){s.ecran=+v;if(s.m==='regarder')va('regarde');else dessine()},
 lance(v){v=+v;if(v!==s.k&&!s.touche){s.k=v;s.foc='';dessine();foc(true);ouvre(v);return}ouvre(v)},rendre(v,b){A.dep=b;s.rendre=true;bruit('notch');dessine();$('.h-dia .bt',A.ui)?.focus({preventScroll:true})},nonrendre(){s.rendre=false;dessine();foc(true)},ouirendre(){bruit('back');va('rendu')}});
E.addEventListener('submit',e=>{e.preventDefault();const f=e.target.dataset.f;if(f==='mdp'&&$('#h-mp',E).value.length<4||f==='inv'&&$('#h-mp3',E).value.replace(/\W/g,'').length<12){const i=$('input[id^=h-mp]',E).value;s.faux=true;bruit('snag');dessine();const n=$('input[id^=h-mp]',E);n.value=i;n.focus();return}bruit('key');if(f==='mdp'||f==='code')va('arrivee');else{va('libre')}});
E.addEventListener('pointerover',e=>{const b=e.target.closest('.h-tu');if(b&&+b.dataset.v!==s.k&&!s.rendre){s.k=+b.dataset.v;s.foc='';dessine()}});
document.addEventListener('keydown',e=>{if(!sc.classList.contains('on')||e.metaKey||e.ctrlKey||e.target.closest?.('#coque,.h-outils'))return;const q=e.target.matches?.('input'),a=document.activeElement;
 // l'écran du PC n'écoute qu'Entrée et Échap
 if(s.vue==='hote'&&s.hote==='pc'){if(e.key==='Enter'){e.preventDefault();if(etH()==='reprise'){va('fin');return}if(['prete','perdu'].includes(etH())){if(s.ask)va('preavis');else{s.ask=true;dessine()}}}else if(e.key==='Escape'&&s.ask){s.ask=false;dessine()}return}
 if(e.key==='Escape'){if(s.rendre){s.rendre=false;dessine();foc(true)}else if(s.m==='lanceur'&&!s.ouvre&&!H.el.contains(a)){s.rendre=true;dessine();$('.h-dia .bt',A.ui)?.focus({preventScroll:true})}else if(s.m==='jeu')va('lanceur');else if($('.h-dia',E))va('libre');return}
 const d={ArrowRight:[1,0],ArrowLeft:[-1,0],ArrowDown:[0,1],ArrowUp:[0,-1]}[e.key];if(!d||q||a?.closest('[role=radiogroup]'))return;
 if(s.m==='lanceur'&&!A.el.hidden&&!s.ouvre&&!H.el.contains(a)&&!P.el.contains(a)){e.preventDefault();if(s.rendre){const b=$$('.h-dia .bt',A.ui);b[a===b[0]?1:0].focus();return}if(d[0]&&s.foc!=='rendre'){s.k=borne(s.k+d[0],0,LAN.length-1)}else if(d[1])s.foc=d[1]>0?'rendre':'';dessine();foc(true);return}
 const D=[H,A,P].find(x=>x.el.contains(a))||(A.el.hidden?H:A),L=$$('button:not([disabled]):not([tabindex="-1"]),input',$('.h-dia',D.ui)||D.ui).filter(b=>b.getClientRects().length),n=L.includes(a)?voisin(L,a,...d):L[0];if(n){e.preventDefault();n.focus({preventScroll:true})}});
const outil=outils('pret',()=>[{k:'vue',nom:SU('sel.vue'),v:s.vue,opts:['deux','hote','ami'].map((v,i)=>[v,SU('sel.vues.'+i)])},...(s.vue==='hote'?[{k:'hote',nom:SU('sel.hote'),v:s.hote,opts:['tel','app','session','pc'].map((v,i)=>[v,SU('sel.hotes.'+i)])}]:[]),...(s.vue!=='hote'?[{k:'ami',nom:SU('sel.ami'),v:s.ami,opts:['ordi','tel','tele'].map((v,i)=>[v,SU('sel.amis.'+i)])}]:[]),{k:'m',nom:SU('sel.moment'),v:s.m,groupes:GR.map(([g,l])=>[T('g.'+g),l.map(m=>[m,T('m.'+m)])])}],
 (k,v)=>{if(k==='m')va(v);else{s[k]=v;H.key=A.key=P.key=null;dessine()}});
document.addEventListener('langue',()=>{if(sc.classList.contains('on')){H.key=A.key=P.key=null;dessine()}});
sc.addEventListener('montre',()=>{H.key=A.key=P.key=null;va(window.PRET.m||'lanceur');window.PRET.m=null});sc.addEventListener('cache',()=>{j++;clearInterval(tic)});
// link.js peut choisir le côté et le moment avant d'ouvrir la scène : PRET.ouvre('ami','motdepasse')
window.PRET={s,va,dessine,ouvre(vue,m,app){s.vue=vue;if(app)s[vue==='hote'?'hote':'ami']=app;this.m=m;location.hash='pret'}};
}
}
