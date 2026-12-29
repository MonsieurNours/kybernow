/* Le panneau de l'icône de Link pour Windows : la page de la Station (server/tray/panel), avec les vues que calcule
   apps/windows/src/panel.rs. Elles s'écrivent par un essai Rust (apps/windows/src/panel/vitrine.rs) ; BANC_PANNEAU dit où. */
import {join} from 'node:path';
import {readFileSync} from 'node:fs';
import {Souci,ecris} from '../moteur/outils.mjs';
import {captureWeb} from './web.mjs';
import {serveur} from '../../../server/tray/view/vitrine/serveur.mjs';

const AVIS={'win.avis.maj':t=>[t.notify.station_update_title,t.notify.station_update_body,t.notify.update,t.notify.later],'win.avis.ferme':t=>[t.notify.close_title,t.notify.close_body,t.notify.open,t.notify.quit]};
// L'heure est celle de Windows ; apostrophes et espaces fines : docs/i18n.md.
const remplis=(x,l)=>x.replaceAll('\'','’').replaceAll('\u202f','\u00a0').replaceAll('{version}','0.91').replaceAll('{name}',l==='fr'?'PC du bureau':'Study PC');

export async function panneauLink(L,o,depot){
 const f=process.env.BANC_PANNEAU;if(!f)throw new Souci('donnez les vues du panneau : BANC_PANNEAU=<fichier>, écrit par « KN_PANNEAU=<fichier> cargo test -p kybernow-windows panneau_des_maquettes »');
 const lu=JSON.parse(readFileSync(f)),vues={},s=[];
 for(const[id,v]of Object.entries(lu))vues['win.link.'+id]=Object.fromEntries(Object.entries(v).map(([l,x])=>[l,{page:x.page,texts:x.texts,menu:x.menu,view:{panel:{...x.panel,os:'windows',lang:l}}}]));
 // Menus et notifications sont dessinés par Windows : seules leurs entrées se comparent.
 for(const q of L.filter(q=>q.ecran.comparaison==='textes')){
  const id=q.ecran.id.replace(/^barre\./,''),avis=AVIS[id],menu=vues[id.replace('.menu.','.')]?.[q.langue]?.menu;
  const dit=avis?['KyberNow Link',q.langue==='fr'?'maintenant':'now',...avis(JSON.parse(readFileSync(join(depot,`apps/windows/src/i18n/${q.langue}.json`)))).map(x=>remplis(x,q.langue))]:menu;
  if(!dit){s.push({cle:q.cle,erreur:'pas encore dans la vitrine'});continue}
  ecris(join(o.sortie,`${q.ecran.id}.${q.langue}.${q.theme}.json`),{taille:[0,0],elements:dit.map(texte=>({texte,r:[0,0,0,0]}))})}
 const reste=L.filter(q=>q.ecran.comparaison!=='textes');
 return reste.length?[...s,...await captureWeb(reste,{...o,cadre:'.surface',serveur:()=>serveur(vues),adresse:q=>`?vitrine=${q.montre.id}&langue=${q.langue}&theme=${q.theme}`})]:s}
