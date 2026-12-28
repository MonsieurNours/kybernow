/* Une entrée par app : comment la photographier. etat : ce qui marche aujourd'hui ; manque : ce que la session qui code l'app doit ajouter.
   capture(L,o) reçoit les prises (références déjà faites), écrit <écran>.<langue>.<thème>.png dans o.sortie et rend les écrans impossibles. */
import {join} from 'node:path';
import {DEPOT,Souci} from '../moteur/outils.mjs';
import {sers} from '../moteur/serveur.mjs';
import {captureWeb,vite} from './web.mjs';
import {simulateur} from './simulateur.mjs';
import {parListe,surMac,surVm,cargo,gradle,emulateur} from './natif.mjs';

const adresse=q=>`?vitrine=${encodeURIComponent(q.montre.id)}&langue=${q.langue}&theme=${q.theme}&lang=${q.langue}${q.montre.instant!=null?'&instant='+q.montre.instant:''}`;
const viteApp=d=>(L,o)=>captureWeb(L,{...o,serveur:()=>vite(d),adresse});
const site=(L,o)=>captureWeb(L,{...o,signal:false,pleine:true,serveur:()=>sers(join(DEPOT,'site')),adresse:q=>{const p={'site.jouer':'jeu/','site.travailler':'pro/'}[q.ecran.id];return p?(q.langue==='en'?'en/':'')+p:null},
 prepare:q=>`try{localStorage.setItem('kn-lang','${q.langue}');localStorage.setItem('kn-theme','${q.theme==='sombre'?'dark':'light'}')}catch{}`});
const relais=(L,o)=>{const d=process.env.BANC_PAGES;if(!d)throw new Souci('donnez le dossier des pages : BANC_PAGES=<dossier> node banc.mjs capture relais. Il se remplit par « KN_PAGES_DIR=<dossier> cargo test --lib --features vitrine ecrire_la_vitrine », dans server/relay');return captureWeb(L,{...o,signal:false,serveur:()=>sers(d),adresse:q=>`${q.ecran.id}.${q.langue}.html?theme=${q.theme}`})};

export const APPS={
 'installateur-link':{etat:'marche : vitrine d’exemple, 6 écrans',capture:viteApp('apps/windows/setup/ui'),manque:'les autres écrans dans src/lib/vitrine.ts, et la vraie fenêtre dans la VM Windows avant la livraison'},
 'installateur-station':{etat:'commande prête',capture:viteApp('server/installer/ui'),manque:'src/lib/vitrine.ts, sur le modèle d’apps/windows/setup/ui ; et la simulation, aujourd’hui livrée avec l’installateur, derrière import.meta.env.DEV'},
 windows:{etat:'commande prête',capture:viteApp('apps/windows/ui'),manque:'src/lib/vitrine.ts : remplir mock.ts avec donnees.json, ouvrir réglages et session par identifiant (état local d’App.svelte), thème clair'},
 'windows-vm':{app:'windows',etat:'commande prête, VM vérifiée',capture:surVm('Windows 11',{exe:'C:\\vitrine\\KyberNow Link.exe'}),manque:'une compilation avec « --features vitrine », copiée dans C:\\vitrine, qui écrit elle-même son image'},
 admin:{etat:'commande prête',capture:viteApp('server/web'),manque:'src/lib/vitrine.ts : réponses d’API tirées de donnees.json, connexion automatique, thème clair'},
 'client-web':{etat:'commande prête',capture:viteApp('server/web'),manque:'la page de session dans la même vitrine qu’Admin (identifiants session.*)'},
 relais:{etat:'pages publiques, connexion et approbations : ordinateur et téléphone, FR et EN, clair et sombre',capture:relais,manque:'l’espace du compte, la gestion et les e-mails'},
 site:{etat:'marche : pages Jouer et Travailler',capture:site,manque:'les états ouverts (questions, menu) par une ancre ou un paramètre'},
 'site-mobile':{etat:'marche : pages Jouer et Travailler',capture:site,manque:'comme le site'},
 mac:{etat:'commande prête',capture:surMac('KyberNow Link'),manque:'une app Debug qui lit KYBERNOW_VITRINE et écrit son image par ScreenCaptureKit (cacheDisplay ne rend ni Metal ni les flous) ; Vendor/ compilé'},
 iphone:{etat:'commande prête',capture:simulateur({os:'iOS',points:[390,844],conseil:'iPhone-16e',app:'fr.leslignesclaires.kybernow'}),manque:'lire KYBERNOW_VITRINE dans la version Debug, thème clair'},
 ipad:{etat:'commande prête',capture:simulateur({os:'iOS',points:[1180,820],conseil:'iPad-A16',app:'fr.leslignesclaires.kybernow'}),manque:'comme l’iPhone. L’accueil et les réglages de l’iPad ne sont pas dessinés'},
 appletv:{etat:'commande prête',capture:simulateur({os:'tvOS',points:[1920,1080],conseil:'Apple-TV-1080p',app:'fr.leslignesclaires.kybernow'}),manque:'lire KYBERNOW_VITRINE dans la version Debug, focus choisi par l’écran'},
 linux:{etat:'accueil, recherche, demandes, connexion, fin',capture:parListe(cargo('kybernow-linux',['--no-default-features','--features','vitrine'])),manque:'session, réglages, premiers pas, prêt et consoles dans apps/ui-common/src/vitrine'},
 salon:{etat:'accueil, titres, demandes, connexion',capture:parListe(cargo('kybernow-linux',['--no-default-features','--features','vitrine'])),manque:'comme Linux'},
 'console-portable':{etat:'commande prête',capture:parListe(cargo('kybernow-linux',['--no-default-features','--features','vitrine'])),manque:'comme Linux, interface Deck'},
 'link-os':{etat:'commande prête',capture:parListe(cargo('kybernow-linux',['--no-default-features','--features','vitrine'])),manque:'premier réglage et réglages du boîtier dans src/preview.rs ; rien n’a tourné sur une vraie carte'},
 lg:{etat:'les mêmes écrans que le salon',capture:parListe(cargo('kybernow-webos',['--no-default-features','--features','vitrine'])),manque:'comme le salon'},
 'linux-vm':{app:'linux',etat:'commande prête, VM vérifiée',capture:surVm('KyberNow Linux',{exe:'kybernow'}),manque:'une compilation avec la vitrine dans la VM ; jamais l’écran « Ajouter », qui présente un code aux vraies Stations'},
 android:{etat:'commande prête',capture:parListe(gradle('Telephone')),manque:'un test Roborazzi VitrineTest qui dessine les écrans de KYBERNOW_VITRINE_LISTE, thème clair'},
 'android-tablette':{etat:'commande prête',capture:parListe(gradle('Tablette')),manque:'comme Android'},
 androidtv:{etat:'commande prête',capture:parListe(gradle('Tele')),manque:'comme Android. Émulateur Android TV absent de ce Mac'},
 'android-emulateur':{app:'android',etat:'commande prête, émulateur vérifié',capture:emulateur('fr.leslignesclaires.kybernow'),manque:'src/debug : lire les extras KYBERNOW_VITRINE'},
 'station-windows':{etat:'à faire',manque:'panneau de server/tray : écrire son image depuis une compilation « vitrine »'},
 'station-mac':{etat:'commande prête',capture:surMac('KyberNow Station'),manque:'server/macos/menubar : comme Link pour Mac'},
 'station-linux':{etat:'à faire',manque:'fenêtre GTK de la Station : pas encore écrite'},
 identite:{etat:'sans app',manque:'planche de référence du socle : à comparer à la main ou par la session du socle'}
};
