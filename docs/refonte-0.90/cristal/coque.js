/* Coque commune aux trois maquettes.
   HTML attendu : <section class="scene" data-scene="site"> (page fluide) ou
   <section class="scene cadre" data-scene="installer" data-w="1040" data-h="700"> avec un seul enfant <div class="ecran"> :
   il est mis à l'échelle pour tenir dans la fenêtre.
   Textes : t('site.hero.title') ; attribut data-t="chemin" (texte), data-t-aria, data-t-alt, data-t-placeholder.
   Événements sur la section : « montre » (à chaque affichage, et avec le bouton Rejouer), « cache ».
   Sur document : « langue », « theme ». Son : son('nom') joue son/nom.mp3 si le son est allumé. */
{
const GROUPES=[[['Marque','Brand'],['identite','site','guide']],[['Installer','Install'],['installer','linkinstall','barre','demarrage','linkos']],[['Link','Link'],['link','bienvenue','ajouter','compte','pret','console']],[['Session','Session'],['session','web']],[['Réglages','Settings'],['computer','settings','phoneset','tvset','manettes']],[['Télé et mobile','TV and mobile'],['tv','phone','deck']],[['Admin et relais','Admin and relay'],['admin','admin2','relay','relais2']]];
const NOMS={guide:['Guide','Guide'],bienvenue:['Bienvenue','Welcome'],ajouter:['Ajouter, erreurs','Add, errors'],compte:['Compte à la télé','Account on TV'],pret:['Prêt','Lending'],console:['PlayStation','PlayStation'],web:['Client web','Web client'],tvset:['Réglages, télé','Settings, TV'],manettes:['Manettes et HDR','Controllers and HDR'],admin2:['Admin, suite','Admin, more'],relais2:['Relais, comptes','Relay, accounts'],identite:['Identité','Identity'],site:['Site','Website'],installer:['Installer la Station','Install Station'],linkinstall:['Installer Link','Install Link'],barre:['Près de l’horloge','Near the clock'],demarrage:['Démarrage','Startup'],linkos:['Link OS','Link OS'],deck:['Console portable','Handheld'],link:['Link','Link'],session:['Session','Session'],computer:['Votre ordinateur','Your computer'],settings:['Réglages de l’app','App settings'],phoneset:['Réglages, tél.','Settings, phone'],tv:['Télé','TV'],phone:['Téléphone','Phone'],admin:['Admin','Admin'],relay:['Relais','Relay']};
const garde={get(k){try{return localStorage.getItem('kn90-'+k)}catch{return null}},set(k,v){try{localStorage.setItem('kn90-'+k,v)}catch{}}};
const R=document.documentElement;
let langue=garde.get('langue')||'fr',theme=garde.get('theme')||'',muet=garde.get('son')!=='1',active=null;
window.t=(c,l=langue)=>c.split('.').reduce((o,k)=>o?.[k],window.TEXTES[l])??`[${c}]`;
window.langue=()=>langue;
window.sombre=()=>theme?theme==='dark':matchMedia('(prefers-color-scheme: dark)').matches;
window.son=n=>{if(muet)return;const a=new Audio('son/'+n+'.mp3');a.volume=.6;a.play().catch(()=>{})};
window.traduire=(r=document)=>{for(const e of r.querySelectorAll('[data-t]'))e.textContent=t(e.dataset.t);for(const[a,b]of[['tAria','aria-label'],['tAlt','alt'],['tPlaceholder','placeholder']])for(const e of r.querySelectorAll('[data-'+b.replace(/^/,'t-').replace('aria-label','aria')+']'))e.setAttribute(b,t(e.dataset[a]))};
const scenes=[...document.querySelectorAll('.scene')];
const barre=document.createElement('nav');barre.id='coque';barre.setAttribute('aria-label','Maquettes');
const groupes=document.createElement('div');groupes.className='c-g';const liste=document.createElement('div');liste.className='c-l';barre.append(groupes,liste);
const bouton=(txt,f,ou=barre)=>{const b=document.createElement('button');b.type='button';b.textContent=txt;b.onclick=f;ou.append(b);return b};
const onglets=scenes.map(s=>{const b=bouton('',()=>location.hash=s.dataset.scene,liste);b.dataset.s=s.dataset.scene;return b});
const bG=GROUPES.map(([n,l])=>{const b=bouton('',()=>{const d=l.find(k=>scenes.some(x=>x.dataset.scene===k));if(d&&!l.includes(active?.dataset.scene))location.hash=d},groupes);b._n=n;b._l=l;return b});
barre.append(document.createElement('i'));
const bR=bouton('',()=>{if(active){active.dispatchEvent(new CustomEvent('cache'));active.dispatchEvent(new CustomEvent('montre'))}});
const bL=bouton('',()=>{langue=langue==='fr'?'en':'fr';garde.set('langue',langue);applique()});
const bT=bouton('',()=>{theme=sombre()?'light':'dark';garde.set('theme',theme);applique()});
const bS=bouton('',()=>{muet=!muet;garde.set('son',muet?'0':'1');applique()});
document.body.append(barre);
const applique=()=>{const i=langue==='fr'?0:1;R.lang=langue;if(theme)R.dataset.theme=theme;R.classList.toggle('sombre',sombre());
 onglets.forEach(b=>b.textContent=NOMS[b.dataset.s]?.[i]??b.dataset.s);bG.forEach(b=>b.textContent=b._n[i]);
 bR.textContent=['Rejouer','Replay'][i];bL.textContent=['English','Français'][i];bT.textContent=sombre()?['Clair','Light'][i]:['Sombre','Dark'][i];bS.textContent=muet?['Son coupé','Sound off'][i]:['Son allumé','Sound on'][i];
 traduire();document.dispatchEvent(new CustomEvent('langue'));document.dispatchEvent(new CustomEvent('theme'))};
const taille=()=>{for(const s of scenes){if(!s.classList.contains('cadre'))continue;const w=+s.dataset.w,h=+s.dataset.h,e=s.querySelector('.ecran');let b=s.querySelector('.boite');if(!b){b=document.createElement('div');b.className='boite';e.replaceWith(b);b.append(e)}
 const k=Math.min(1.5,Math.max(Math.min((innerWidth-24)/w,(innerHeight-82)/h),innerWidth<700?.55:.3));e.style.width=w+'px';e.style.height=h+'px';e.style.transform=`scale(${k})`;b.style.width=w*k+'px';b.style.height=h*k+'px'}};
const va=()=>{const n=location.hash.slice(1),s=scenes.find(x=>x.dataset.scene===n)||scenes[0];if(s===active)return;if(active){active.classList.remove('on');active.dispatchEvent(new CustomEvent('cache'))}
 active=s;s.classList.add('on');scrollTo(0,0);onglets.forEach(b=>b.setAttribute('aria-current',b.dataset.s===s.dataset.scene));bG.forEach(b=>b.setAttribute('aria-current',b._l.includes(s.dataset.scene)));const gl=bG.find(b=>b._l.includes(s.dataset.scene))?._l||[];onglets.forEach(b=>{b.hidden=!gl.includes(b.dataset.s);b.style.order=gl.indexOf(b.dataset.s)});taille();const o=onglets.find(b=>b.dataset.s===s.dataset.scene);liste.scrollTo({left:o.offsetLeft-(liste.clientWidth-o.offsetWidth)/2,behavior:'smooth'});s.dispatchEvent(new CustomEvent('montre'))};
addEventListener('hashchange',va);addEventListener('resize',taille);
// La maquette branche ses écouteurs dans son script (placé avant celui-ci), puis la coque démarre.
applique();va();
}
