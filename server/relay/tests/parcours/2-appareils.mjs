// Une app et un téléviseur qui se connectent, un journal, la gestion, le clavier, le mouvement réduit,
// puis la suppression du compte.
export default async function({navigateur,mail,dit,base,dodo,etat}){
 const N=await navigateur(),MDP='bougie carafe tunnel';
 const compte=async(M,nom,adresse)=>{await M.va('/compte/inscription');await M.ecris('#name',nom);await M.ecris('#email',adresse);await M.ecris('#password',MDP);await M.js(`document.querySelector('[name=conditions]').checked=true`);await M.clique('Créer le compte');await M.voit('Vérifiez votre adresse');const [,c]=await mail(adresse,/(\d{3} \d{3})/);await M.ecris('#code',c);await M.clique('Vérifier');await M.voit('|/compte/bienvenue','compte de '+nom)};
 await compte(N,'Léo','leo@exemple.org');
 // le contenu des pages interdit fetch (connect-src) : la demande part d'ici
 const {request}=await import('node:https');
 const api=(chemin,corps)=>new Promise((ok,non)=>{const q=request({host:'127.0.0.1',port:etat.port,servername:etat.domaine,rejectUnauthorized:false,method:'POST',path:chemin,headers:{host:etat.domaine+':'+etat.port,'content-type':'application/json'}},r=>{let s='';r.on('data',x=>s+=x);r.on('end',()=>ok({statut:r.statusCode,...JSON.parse(s||'{}')}))});q.on('error',non);q.end(JSON.stringify(corps))});
 // un téléviseur : son code, la fiche, l'accord
 const tv=await api('/v1/devices/code',{name:'Téléviseur du salon'});
 await N.va('/tv');await N.voit('Connecter un appareil');await N.ecris('input[name=code]','ABCDEFGH');await N.clique('Continuer');await dodo(200);dit((await N.titre()).includes('|/compte/appareil')||(await N.titre()).includes('|/tv'),'code de télé inconnu',await N.titre());
 await N.va('/tv');await N.ecris('input[name=code]',tv.user_code||tv.code);await N.clique('Continuer');await N.voit('Téléviseur du salon','la télé demande à se connecter');await N.clique('Connecter','button');await dodo(300);
 dit((await api('/v1/devices/poll',{poll:tv.poll})).statut===200,'la télé reçoit sa session');
 // une app : la question, puis « Annuler »
 await N.va('/compte/connexion?appareil=Mac%20de%20L%C3%A9o&retour=kybernow://compte&etat=abc123');await N.voit('Connecter KyberNow Link','une app demande à se connecter');await N.clique('Ce n’est pas moi','button');await dodo(300);
 dit(await N.js(`document.documentElement.innerHTML.includes('erreur=annule')`),'refuser rend la main à l’app sans code');
 // journal, confidentialité, page inconnue
 await N.va('/journal/AAAAAAAAAAAAAAAAAAAAAA');await dodo(300);await N.voit('|/journal/','page d’un journal');
 await N.va('/confidentialite');await N.va('/conditions');await N.va('/rien-ici');await N.texte('Cette page n’existe pas');
 // la gestion
 await N.va('/gestion');await N.ecris('input[name=password]','pas le bon');await N.clique('Ouvrir la gestion','button');await N.texte('Ce n’est pas le bon mot de passe.');await N.ecris('input[name=password]','cheval agrafe pile');await N.clique('Ouvrir la gestion','button');await N.voit('Le relais fonctionne','gestion, par le mot de passe');await N.clique('Comptes','nav a');await N.voit('Comptes');await N.texte('leo@exemple.org');
 // au clavier : chaque arrêt se voit
 await N.va('/compte/connexion?motdepasse=1');await N.d('Network.clearBrowserCookies');await N.va('/compte/connexion');
 const vus=[];for(let i=0;i<9;i++){for(const type of ['keyDown','keyUp'])await N.d('Input.dispatchKeyEvent',{type,key:'Tab',code:'Tab',windowsVirtualKeyCode:9});vus.push(await N.js(`(()=>{const e=document.activeElement,s=getComputedStyle(e);return (e===document.body?'':e.textContent.trim()||e.name||'x')+'|'+(s.outlineStyle!=='none'&&parseFloat(s.outlineWidth)>=2)})()`))}
 dit(vus.filter(v=>v[0]!=='|').every(v=>v.endsWith('|true')),'au clavier, chaque arrêt est cerné',vus.join(', '));
 // mouvement réduit, thème sombre
 await N.d('Emulation.setEmulatedMedia',{features:[{name:'prefers-reduced-motion',value:'reduce'},{name:'prefers-color-scheme',value:'dark'}]});await N.va('/');
 dit(await N.js(`parseFloat(getComputedStyle(document.querySelector('.bt')).transitionDuration)<.001&&getComputedStyle(document.body).backgroundColor`)==='rgb(5, 7, 10)','mouvement réduit et thème sombre suivis',await N.js(`getComputedStyle(document.body).backgroundColor`));
 await N.d('Emulation.setEmulatedMedia',{features:[]});
 // supprimer le compte
 await N.va('/compte/connexion');await N.ecris('#email','leo@exemple.org');await N.ecris('#password',MDP);await N.clique('Se connecter à votre compte','button');await N.voit('|/compte','retour dans le compte');
 await N.va('/compte/supprimer');await N.ecris('input[type=password]','pas le bon');await N.clique('Supprimer','button.bt');await dodo(200);dit((await N.titre()).includes('|/compte/supprimer'),'mot de passe faux : rien n’est effacé');
 await N.ecris('input[type=password]',MDP);await N.clique('Supprimer','button.bt');await dodo(400);await mail('leo@exemple.org',/supprim/);dit(true,'compte supprimé, e-mail écrit');
 await N.va('/compte');await N.voit('Se connecter à votre compte','plus de session');
 // un relais en anglais
 const E=await navigateur({langue:'en'});await E.va('/');await E.texte('Join a computer','accueil en anglais');await E.va('/compte/inscription');await E.voit('Create your account');
}
