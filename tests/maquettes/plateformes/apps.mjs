/* Une entrée par app : comment la photographier. etat : ce qui marche aujourd'hui ; manque : ce que la session qui code l'app doit ajouter.
   capture(L,o) reçoit les prises (références déjà faites), écrit <écran>.<langue>.<thème>.png dans o.sortie et rend les écrans impossibles. */
import {join} from 'node:path';
import {DEPOT,Souci,ecris} from '../moteur/outils.mjs';
import {sers} from '../moteur/serveur.mjs';
import {captureWeb,vite} from './web.mjs';
import {simulateur} from './simulateur.mjs';
import {serveur as panneauStation} from '../../../server/tray/view/vitrine/serveur.mjs';
import {panneauLink} from './panneau-link.mjs';
import {parListe,surMac,surVm,cargo,emulateur} from './natif.mjs';

const adresse=q=>`?vitrine=${encodeURIComponent(q.montre.id)}&langue=${q.langue}&theme=${q.theme}&lang=${q.langue}${q.montre.instant!=null?'&instant='+q.montre.instant:''}`;
const viteApp=(d,page='')=>(L,o)=>captureWeb(L,{...o,serveur:()=>vite(d),adresse:q=>page+adresse(q)});
// Le site publié, tel quel : chaque écran est une page, et les états s'obtiennent par les gestes du visiteur. `data-en-plus` marque ce que les maquettes ne montrent pas.
const PAGES_SITE={fr:{jouer:'',travailler:'pro/',accueil:'guide/',article:'guide/hors-de-chez-vous/',faq:'guide/faq/',dl:'telecharger/',tech:'technologie/',share:'share/'},en:{jouer:'en/',travailler:'en/pro/',accueil:'en/guide/',article:'en/guide/away-from-home/',faq:'en/guide/faq/',dl:'en/download/',tech:'en/technology/',share:'en/share/'}};
// « choisit » amène l'élément à l'écran avant de le toucher, comme dans les maquettes ; un geste « js » n'y touche pas.
const cherche=x=>`const i=document.querySelector('#recherche');${x==='wifi'?'i.focus();':''}i.value='${x}';i.dispatchEvent(new Event('input',{bubbles:true}))`,clic=s=>`const e=document.querySelector('${s}');e.scrollIntoView({block:'nearest'});e.click()`,touche=s=>`document.querySelector('${s}').click()`;
const GESTES_SITE={'site.jouer.avance':'scrollTo(0,700);dispatchEvent(new Event("scroll"))','site.jouer.photo':'scrollTo(0,2300);dispatchEvent(new Event("scroll"))','site.menu':clic('[data-menu]'),'guide.menu':clic('[data-menu]'),'guide.accueil.recherche':cherche('wifi'),'guide.accueil.rien':cherche('zzz'),'guide.article.oui':clic('[data-avis=oui]'),'guide.article.non':clic('[data-avis=non]'),'guide.faq.ouverte':clic('.w-faq summary')};
// La maquette dit que chaque fichier est signé, ce qui est faux ; le site a une autre phrase (exclusions.json). Le banc remet celle de la maquette le temps de la photo : plus courte ou plus longue d'une ligne, elle décalerait tout le bas de la page.
const SIGNE_MAQUETTE={fr:'Chaque fichier est signé, et son empreinte est publiée avec la version.',en:'Every file is signed, and its fingerprint is published with the version.'};
const gesteSite=q=>{const id=q.ecran.id,m=id.match(/^site\.jouer\.confiance\.(\d)$/),d=id.match(/^guide\.dl(?:\.(\w+))?$/);return m?touche(`[data-item="${m[1]-1}"]`):d?`document.documentElement.dataset.os='${d[1]||(q.appareil.plateforme==='ios'?'ios':'mac')}';document.querySelector('.w-tout>p.d2').firstChild.data='${SIGNE_MAQUETTE[q.langue]} '`:GESTES_SITE[id]};
const site=(L,o)=>captureWeb(L,{...o,signal:false,pleine:true,serveur:()=>sers(join(DEPOT,'site')),apres:gesteSite,style:'[data-en-plus]{display:none!important}.accueil{padding-bottom:58px}html{scroll-behavior:auto!important}',
 adresse:q=>{const[s,p]=q.ecran.id.split('.'),k=s==='site'&&p==='menu'?'jouer':s==='guide'&&p==='menu'?'accueil':p;return PAGES_SITE[q.langue][k]===undefined?null:PAGES_SITE[q.langue][k]||'?'},prepare:q=>`try{localStorage.setItem('kn-lang','${q.langue}')}catch{}`});
const relais=(L,o)=>{const d=process.env.BANC_PAGES;if(!d)throw new Souci('donnez le dossier des pages : BANC_PAGES=<dossier> node banc.mjs capture relais. Il se remplit par « KN_PAGES_DIR=<dossier> cargo test --lib --features vitrine ecrire_la_vitrine », dans server/relay');return captureWeb(L,{...o,signal:false,serveur:()=>sers(d),adresse:q=>`${q.ecran.id}.${q.langue}.html?theme=${q.theme}`})};

// L'icône de la Station : le panneau est la même page sur les trois systèmes, avec les vues que calcule server/tray/view.
// Les menus et les notifications, eux, sont dessinés par le système : seules leurs entrées se comparent.
const station=cadre=>async(L,o)=>{const systeme=L.filter(q=>q.ecran.comparaison==='textes'),{vues}=await import('../../../server/tray/view/vitrine/serveur.mjs');
 const s=[],V=systeme.length?vues():{};for(const q of systeme){const v=V[q.ecran.id.replace(/^barre\./,'')]?.[q.langue];if(!v){s.push({cle:q.cle,erreur:'pas encore dans la vitrine'});continue}
  const avis=v.view.notices.at(-1),dit=/\.avis\./.test(q.ecran.id)?['KyberNow Station',q.langue==='fr'?'maintenant':'now',avis?.title,avis?.text,...(avis?.buttons||[]).map(b=>b.text)]:v.view.menu.filter(i=>i.text).flatMap(i=>[i.text,i.key]);
  ecris(join(o.sortie,`${q.ecran.id}.${q.langue}.${q.theme}.json`),{taille:[0,0],elements:dit.filter(Boolean).map(texte=>({texte,r:[0,0,0,0]}))})}
 const reste=L.filter(q=>q.ecran.comparaison!=='textes');return reste.length?[...s,...await captureWeb(reste,{...o,cadre,serveur:panneauStation,adresse:q=>`?vitrine=${q.montre.id}&langue=${q.langue}&theme=${q.theme}`})]:s};

// L'app Windows : ses pages, et le panneau de son icône.
const windows=async(L,o)=>{const[P,A]=[L.filter(q=>q.ecran.id.startsWith('barre.')),L.filter(q=>!q.ecran.id.startsWith('barre.'))];return[...(P.length?await panneauLink(P,o,DEPOT):[]),...(A.length?await viteApp('apps/windows/ui')(A,o):[])]};

export const APPS={
 'installateur-link':{etat:'marche : tous les écrans de la fenêtre',capture:viteApp('apps/windows/setup/ui'),manque:'la liste des ordinateurs : elle est dans l’app, qui s’ouvre à la fin'},
 'installateur-station':{etat:'marche : tous les écrans de Windows et du Mac',capture:viteApp('server/installer/ui'),manque:'rien'},
 windows:{etat:'marche : l’app, son icône et son démarrage',capture:windows,manque:'ce que l’app ne montre pas encore (apps/windows/ui/src/cristal/available.svelte.ts)'},
 'windows-vm':{app:'windows',etat:'commande prête, VM vérifiée',capture:surVm('Windows 11',{exe:'C:\\vitrine\\KyberNow Link.exe'}),manque:'une compilation avec « --features vitrine », copiée dans C:\\vitrine, qui écrit elle-même son image'},
 admin:{etat:'marche : tous les écrans',capture:viteApp('server/web'),manque:'rien : tous les écrans se photographient'},
 'client-web':{etat:'marche : tous les écrans, session comprise',capture:viteApp('server/web','link/'),manque:'rien : trois écrans à la fois (session.bureau.etat.ecrans) n’existe pas dans un navigateur'},
 'client-web-toucher':{etat:'marche : le tiroir au toucher, téléphone et tablette',capture:viteApp('server/web','link/'),manque:'la manette à l’écran et la caméra, que le client web n’a pas'},
 relais:{etat:'toutes les pages, gestion comprise, et les e-mails : FR et EN, clair et sombre',capture:relais,manque:'rien : « public.relie » est un état que le relais ne montre pas'},
 site:{etat:'marche : tous les écrans du site et du guide',capture:site,manque:'rien'},
 'site-mobile':{etat:'marche : tous les écrans, téléphone',capture:site,manque:'rien'},
 mac:{etat:'marche : l’app Debug se photographie, un lancement par langue',capture:surMac(),manque:'les écrans des étapes suivantes, dans apps/macos/KyberNow/Cristal/Vitrine.swift'},
 iphone:{etat:'commande prête',capture:simulateur({os:'iOS',points:[390,844],conseil:'iPhone-16e',app:'fr.leslignesclaires.kybernow'}),manque:'lire KYBERNOW_VITRINE dans la version Debug, thème clair'},
 ipad:{etat:'commande prête',capture:simulateur({os:'iOS',points:[1180,820],conseil:'iPad-A16',app:'fr.leslignesclaires.kybernow'}),manque:'comme l’iPhone. L’accueil et les réglages de l’iPad ne sont pas dessinés'},
 appletv:{etat:'commande prête',capture:simulateur({os:'tvOS',points:[1920,1080],conseil:'Apple-TV-1080p',app:'fr.leslignesclaires.kybernow'}),manque:'lire KYBERNOW_VITRINE dans la version Debug, focus choisi par l’écran'},
 linux:{etat:'accueil, recherche, demandes, connexion, fin',capture:parListe(cargo('kybernow-linux',['--no-default-features','--features','vitrine'])),manque:'session, réglages, premiers pas, prêt et consoles dans apps/ui-common/src/vitrine'},
 salon:{etat:'accueil, titres, demandes, connexion',capture:parListe(cargo('kybernow-linux',['--no-default-features','--features','vitrine'])),manque:'comme Linux'},
 'console-portable':{etat:'commande prête',capture:parListe(cargo('kybernow-linux',['--no-default-features','--features','vitrine'])),manque:'comme Linux, interface Deck'},
 'link-os':{etat:'commande prête',capture:parListe(cargo('kybernow-linux',['--no-default-features','--features','vitrine'])),manque:'premier réglage et réglages du boîtier dans src/preview.rs ; rien n’a tourné sur une vraie carte'},
 lg:{etat:'les mêmes écrans que le salon',capture:parListe(cargo('kybernow-webos',['--no-default-features','--features','vitrine'])),manque:'comme le salon'},
 'linux-vm':{app:'linux',etat:'commande prête, VM vérifiée',capture:surVm('KyberNow Linux',{exe:'kybernow'}),manque:'une compilation avec la vitrine dans la VM ; jamais l’écran « Ajouter », qui présente un code aux vraies Stations'},
 android:{etat:'marche : la vitrine de l’app Debug, dans un émulateur',capture:emulateur('fr.leslignesclaires.kybernow'),manque:'les écrans des étapes suivantes, dans apps/android/app/src/debug'},
 'android-tablette':{etat:'commande prête',capture:emulateur('fr.leslignesclaires.kybernow'),manque:'comme Android'},
 androidtv:{etat:'commande prête',capture:emulateur('fr.leslignesclaires.kybernow'),manque:'comme Android'},
 'station-windows':{etat:'marche : panneau, menu et notifications',capture:station('.surface'),manque:'rien'},
 'station-pret':{etat:'à faire',manque:'server/tray/src/lend (launcher.html, cover.html) : avec le lot KyberNow Share'},
 'station-mac':{etat:'marche : panneau et menu',capture:station('.surface'),manque:'rien'},
 'station-linux':{etat:'marche : fenêtre et menu',capture:station('.bureau'),manque:'rien'},
 identite:{etat:'sans app',manque:'planche de référence du socle : à comparer à la main ou par la session du socle'}
};
