// Les commandes du banc. Codes de sortie : 0 conforme, 1 écarts, 2 capture ou usage impossible.
import {resolve} from 'node:path';
import {existsSync,mkdtempSync,readFileSync,readdirSync,rmSync,statSync} from 'node:fs';
import {execFileSync} from 'node:child_process';
import {join} from 'node:path';
import {BANC,SORTIE,Souci,ecris,lisJson} from './outils.mjs';
import {prises} from './catalogue.mjs';
import {references} from './references.mjs';
import {couverture} from './couverture.mjs';
import {dossierApp,fichierApp,resume,verdict} from './verdict.mjs';
import {appareils,listeMouvements} from './catalogue.mjs';
import {derive,garde,lues,prends,proches} from './empreintes.mjs';
import {identiques} from './identiques.mjs';

const options=a=>{const o={_:[]};for(let i=0;i<a.length;i++){const x=a[i];if(x.startsWith('--')){const[k,v]=x.slice(2).split('=');o[k]=v??(a[i+1]&&!a[i+1].startsWith('--')&&['langue','theme','dossier','instant','instants'].includes(k)?a[++i]:true)}else o._.push(x)}return o};
const choix=o=>({...(o.seul?{seul:true}:{}),...(o.langue?{langues:String(o.langue).split(',')}:{}),...(o.theme?{themes:String(o.theme).split(',')}:{})});
export const avance=(n,t,c)=>{if(process.stdout.isTTY)process.stdout.write(`\r\x1b[K${n}/${t} ${c}`);else if(n===t||n%50===0)console.log(`${n}/${t}`);if(n===t&&process.stdout.isTTY)console.log()};
const C={
 async references(o){const t=Date.now(),L=prises({app:o._[0]&&o._[0]!=='tout'?o._[0]:undefined,ecrans:o._[1],...choix(o)});const r=await references(L,{refaire:!!o.refaire,dit:avance});
  console.log(`${L.length} références, ${r.faites} refaites en ${((Date.now()-t)/1000).toFixed(1)} s\n${r.dossier}`);for(const s of r.soucis)console.log(`  ✗ ${s.cle} : ${s.erreur}`);for(const l of identiques(r.prises))console.log(`  = même image partout : ${l.join(', ')}`);return r.soucis.length?2:0},
 async couverture(o){const L=prises({ecrans:o._[0],langues:['fr'],themes:['sombre']});const r=await references(L,{dit:avance}),{lus,manque,total}=await couverture(r.prises);
  console.log(`${total} écrans au catalogue, ${lus} relevés lus.`);const S=(t,l,f)=>{console.log(`\n${l.length?'✗':'✓'} ${t} : ${l.length}`);for(const x of l)console.log('   '+f(x))};
  S('scènes des maquettes absentes du catalogue',manque.scenes,x=>x);S('écrans qu’aucune app ne reproduit',manque.orphelins,x=>x);S('contenu qui défile, jamais montré en entier',manque.defile,x=>`${x.id} : ${x.vu} points vus sur ${x.total} (${x.n})`);S('textes des maquettes jamais vus',manque.textes,([k,t])=>`${k} : ${t.slice(0,90)}`);
  const d=identiques(r.prises).filter(l=>!l.every(x=>x.startsWith('barre.')));S('écrans impossibles à jouer',r.soucis,x=>x.cle+' : '+x.erreur);S('doublons (même image partout)',d,l=>l.join(' = '));return manque.scenes.length+manque.orphelins.length+manque.defile.length+manque.textes.length+d.length+r.soucis.length?1:0},
 async compare(o,mouvement=false){const app=o._[0];if(!app)throw new Souci('quelle app ? node banc.mjs compare <app> [écrans]');const L=prises({app,ecrans:o._[1],mouvement,...choix(o)});if(!L.length)throw new Souci('aucun écran ne correspond à « '+o._[1]+' »');
  const r=await references(L,{dit:avance}),v=await verdict(app,r.prises,{captures:o.dossier?resolve(o.dossier):dossierApp(app),partiel:!!o.partiel,titre:appareils().apps[app]?.nom,dit:avance});console.log(resume(v,{lignes:o.tout?1e9:6}));return v.code},
 async mouvement(o){if(o.capture)await C.capture(o,true);return C.compare(o,true)},
 // photographie l'app, écran par écran, dans l'état que les maquettes demandent
 async capture(o,mouvement=false){const{APPS}=await import('../plateformes/apps.mjs'),{IMAGES}=await import('./vitrine.mjs'),nom=o._[0],a=APPS[nom];if(!a)throw new Souci('quelle app ? '+Object.keys(APPS).join(', '));if(!a.capture)throw new Souci(`${nom} : ${a.etat}. Il manque : ${a.manque}`);
  const app=a.app||nom,L=prises({app,ecrans:o._[1],mouvement,...choix(o)}).filter(p=>p.ecran.comparaison!=='textes'||nom==='windows'||/^(installateur|admin|site|relais|client|station|mac$)/.test(app));if(!L.length)throw new Souci('aucun écran ne correspond à « '+o._[1]+' »');if(!existsSync(IMAGES)){const{vitrine}=await import('./vitrine.mjs');await vitrine()}
  const r=await references(L,{dit:avance}),sortie=o.dossier?resolve(o.dossier):dossierApp(app),bonnes=r.prises.filter(p=>existsSync(p.png)),t=Date.now();for(const p of bonnes)for(const x of['png','json'])rmSync(fichierApp(sortie,p).replace(/png$/,x),{force:true});const s=await a.capture(bonnes,{sortie,app:typeof o.app==='string'?resolve(o.app):undefined,dit:avance}),q=s.filter(x=>x.erreur==='pas encore dans la vitrine');
  const faites=bonnes.filter(p=>existsSync(fichierApp(sortie,p))).length;console.log(`${nom} : ${faites} captures en ${((Date.now()-t)/1000).toFixed(1)} s, dans ${sortie}`);if(q.length)console.log(`  ${q.length} écrans pas encore dans la vitrine${o.tout?' :\n   '+q.map(x=>x.cle).join('\n   '):' (--tout pour la liste)'}`);for(const x of s.filter(x=>!q.includes(x)))console.log(`  ✗ ${x.cle} : ${x.erreur}`);return s.length?2:0},
 // capture puis compare : la commande de tous les jours
 async essaie(o){await C.capture(o);return C.compare(o)},
 liste(o){const app=o._[0]!=='tout'?o._[0]:undefined,L=prises({app,ecrans:o._[1],langues:['fr'],themes:['sombre']}),vus=new Map(L.map(p=>[p.ecran.id,p.ecran]));if(o.json){console.log(JSON.stringify([...vus.values()].map(e=>({id:e.id,dit:e.dit,scene:e.scene,comparaison:e.comparaison||'image'})),null,1));return 0}for(const e of vus.values())console.log(`${e.id.padEnd(44)} ${e.dit}`);console.log(`\n${vus.size} écrans`);return 0},
 // tout ce qu'un écran contient, pour qui le code
 async ecran(o){const L=prises({ecrans:o._[0],app:o._[1],langues:[o.langue||'fr'],themes:[o.theme||'sombre']}).filter(p=>p.ecran.id===o._[0]).slice(0,1);if(!L.length)throw new Souci('écran inconnu : '+o._[0]);const r=await references(L),p=r.prises[0];if(r.soucis.length)throw new Souci(r.soucis[0].erreur);const x=JSON.parse(readFileSync(p.json));if(o.json){console.log(JSON.stringify(x,null,1));return 0}
  console.log(`${p.ecran.id} : ${p.ecran.dit}\n${x.taille.join(' × ')} points, densité ${x.densite}\nImage : ${p.png}\nGestes : ${(p.ecran.etapes||[]).join('  ›  ')||'aucun'}\n`);for(const e of x.elements.filter(e=>!e.couvert)){const q=[e.texte?`« ${e.texte} »`:e.nom?`(${e.nom})`:'',e.police?`${e.police.f} ${e.police.g} ${e.police.t}/${e.police.i||'?'}${e.police.l?' large '+e.police.l:''}`:'',e.couleur?'texte '+e.couleur:'',e.fond?'fond '+e.fond:'',e.bord?`bord ${e.bord.join('/')} ${e.bordC}`:'',e.rayon?'rayon '+[].concat(e.rayon).join('/'):'',e.decoupe?'coin coupé':'',e.ombre?'ombre '+e.ombre:'',e.opacite?'opacité '+e.opacite:'',(e.etats||[]).join(' ')].filter(Boolean).join(' · ');console.log(`${e.r.map(v=>String(Math.round(v*10)/10).padStart(6)).join(' ')}  ${(e.role||e.genre||'').padEnd(10)} ${q}   ${e.n}`)}return 0},
 async vitrine(){const{vitrine}=await import('./vitrine.mjs'),r=await vitrine();console.log(`vitrine/donnees.json ${r.change?'mis à jour':'inchangé'} (${r.empreinte})`);return 0},
 // aucune trace de la vitrine dans ce qui part chez les gens
 livraison(o){if(!o._.length)throw new Souci('donnez les fichiers ou dossiers à livrer');const M=[Buffer.from('KYBERNOW_VITRINE'),Buffer.from('KYBERNOW_VITRINE','utf16le'),Buffer.from('_vitrine/donnees.json')],mal=[];let n=0;const lit=(f,nom)=>{const s=statSync(f);if(s.isSymbolicLink?.())return;if(s.isDirectory()){for(const x of readdirSync(f))try{lit(join(f,x),nom+'/'+x)}catch(e){if(e.code!=='ENOENT')throw e}return}if(/\.(apk|aab|ipa|zip|ipk|deb|tar|tgz|gz|xz|rpm|pkg|flatpak)$/i.test(f)){const t=mkdtempSync(join(SORTIE,'paquet-'));try{ouvrePaquet(f,t);for(const x of readdirSync(t))lit(join(t,x),nom+' › '+x)}catch(e){if(e instanceof Souci)throw e;throw new Souci(`${nom} : paquet illisible, à ouvrir avant (${/\.flatpak$/.test(f)?'flatpak : contrôlez le dossier de construction':process.platform==='darwin'?'archive inconnue':'sous Linux, installez libarchive-tools'})`)}finally{rmSync(t,{recursive:true,force:true})}return}n++;const b=readFileSync(f);if(M.some(m=>b.includes(m)))mal.push(nom)};
  ecris(join(SORTIE,'.la'),'');for(const f of o._)lit(resolve(f),f);for(const m of mal)console.log('✗ la vitrine est dans '+m);console.log(`${n} fichiers lus, ${mal.length} à corriger`);return mal.length?1:0},
 async etat(){const{APPS}=await import('../plateformes/apps.mjs'),{apps}=appareils();for(const[k,a]of Object.entries(APPS)){const n=new Set(prises({app:a.app||k,langues:['fr'],themes:['sombre']}).map(p=>p.ecran.id)).size;console.log(`${k.padEnd(20)} ${String(n).padStart(4)} écrans  ${a.etat}\n${' '.repeat(22)}manque : ${a.manque}`)}const o=Object.keys(apps).filter(a=>!APPS[a]);if(o.length)console.log('Sans commande : '+o.join(', '));return 0},
 async cadence(o){if(!o._[0])throw new Souci('quel film, ou quelle liste d’instants (JSON) ?');const{cadence}=await import('./cadence.mjs'),r=await cadence(resolve(o._[0]),+o.cible||60);console.log(`${r.fluide?'✓ fluide':'✗ saccadé'} : ${String(r.moyenne).replace('.',',')} images/s pour ${r.cible} visées, sur ${r.duree} ms\n  écart médian ${r.median} ms, 95 % sous ${r.p95} ms, pire ${r.pire} ms, ${r.perdues} images perdues`);return r.fluide?0:1},
 async empreintes(o){const L=prises({langues:['fr'],themes:['sombre'],ecrans:o._[0]}),vus=new Set,K=L.filter(p=>!vus.has(p.ecran.id)&&vus.add(p.ecran.id)),r=await references(K,{dit:avance}),E=prends(r.prises);if(r.soucis.length){for(const s of r.soucis)console.log(`  ✗ ${s.cle} : ${s.erreur}`);return 2}
  if(!o.verifie&&!o._[0]){console.log(`${garde(E)} empreintes gardées`);return 0}const av=lues(),mal=Object.keys(E).filter(k=>!av.ecrans[k]||!proches(av.ecrans[k],E[k])),d=derive();if(d)console.log('✗ '+d);for(const k of mal)console.log(`  ✗ ${k} : ${av.ecrans[k]?'ne ressemble plus à la référence gardée':'pas d’empreinte gardée'}`);console.log(`${Object.keys(E).length} écrans refaits, ${mal.length} différents`);return mal.length||d?1:0},
 async ci(o={_:[]}){const L=x=>String(x||'').split(',').filter(Boolean),seules=o._.flatMap(L),sauf=L(o.sauf),apps=lisJson(join(BANC,'ci.json')).apps.filter(a=>(!seules.length||seules.includes(a.app))&&!sauf.includes(a.app));if(!apps.length){console.log('Aucune de ces apps n’est déclarée finie dans ci.json : rien à comparer.');return 0}let pire=0;for(const a of apps)pire=Math.max(pire,await C.essaie({_:[a.app,a.ecrans],langue:o.langue}));return pire},
 menage(){rmSync(SORTIE,{recursive:true,force:true});console.log('.sortie/ effacé : images, captures et rapports se referont à la demande');return 0}
};
// Mac : son « tar » ouvre tout. Linux : tar pour les tar, unzip pour les zip, bsdtar (libarchive-tools) pour le reste.
function ouvrePaquet(f,t){const q={stdio:'ignore'};if(process.platform==='darwin'||/\.(tar|tgz|gz|xz)$/i.test(f))execFileSync('tar',['-xf',f,'-C',t],q);else if(/\.(apk|aab|ipa|zip)$/i.test(f))execFileSync('unzip',['-q',f,'-d',t],q);else execFileSync('bsdtar',['-xf',f,'-C',t],q)}
export async function commande(a){const o=options(a),k=o._.shift();if(!Object.hasOwn(C,k||'')){console.log(AIDE);return k&&k!=='aide'?2:0}try{const d=/^(essaie|compare|mouvement|references)$/.test(k)&&derive();if(d)console.error('! '+d);return await C[k](o)}catch(e){if(e instanceof Souci){console.error('✗ '+e.message);return e.code}throw e}}
const AIDE=`Comparer une app aux maquettes de KyberNow 0.90. Mode d’emploi : tests/maquettes/README.md

  node banc.mjs essaie <app> [écrans]      photographie l’app, compare, écrit le rapport
  node banc.mjs capture <app> [écrans]     photographie seulement (--app=<chemin> pour une app compilée)
  node banc.mjs compare <app> [écrans]     compare seulement (--dossier=<captures>, --partiel, --tout)
  node banc.mjs mouvement <app> [nom]      compare les instants d’une animation (--capture pour les prendre)
  node banc.mjs cadence <fichier>          mesure la cadence d’un film ou d’une liste d’instants
  node banc.mjs ecran <écran>              ce que l’écran contient : textes, places, couleurs, polices (--json)
  node banc.mjs liste [app] [écrans]       les écrans à reproduire (--json)
  node banc.mjs etat                       ce qui marche et ce qui manque, app par app
  node banc.mjs references [app] [écrans]  prépare les images des maquettes (--refaire)
  node banc.mjs empreintes                 garde l’empreinte des références (--verifie pour contrôler)
  node banc.mjs couverture                 ce que les maquettes montrent et que le catalogue oublie
  node banc.mjs vitrine                    retire des maquettes les données d’essai communes
  node banc.mjs ci [apps] [--sauf=a,b]     compare les apps déclarées finies (ci.json)
  node banc.mjs menage                     efface les images (tout le catalogue pèse environ 7 Go)
  node banc.mjs livraison <fichiers>       refuse un paquet qui contient la vitrine

  Écrans : un nom, un début de nom ou un motif : link.accueil  link.eteint  "session.*.pan.image"
  Partout : --langue=fr,en  --theme=clair,sombre  --seul (ce nom exact, sans ses variantes)
  Sortie : 0 conforme, 1 écarts, 2 impossible (capture absente, app inconnue)`;
