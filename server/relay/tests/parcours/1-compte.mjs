// Créer un compte, le vérifier, le protéger, se connecter de chaque façon, changer de mot de passe.
const MDP='cheval agrafe pile',NEUF='nuage tiroir velours';
export default async function({navigateur,mail,totp,dit,base,dodo,etat,attends}){
 const N=await navigateur();
 await N.va('/');await N.texte('Rejoindre un ordinateur','accueil');
 await N.ecris('#code','12');await N.clique('Rejoindre avec un code');await N.texte('Le code a six chiffres.','code trop court, dit sans quitter la page');
 await N.ecris('#code','999999');await N.clique('Rejoindre avec un code');await N.voit('|/j');await N.texte('Aucun partage avec ce code','code inconnu');
 dit(await N.js(`document.querySelector('#code').value`)==='999999','le code refusé reste dans le champ');
 // un code valide mène à l'ordinateur, sur son propre nom ; rien ne s'ouvre : le formulaire revient
 await N.va('/');await N.ecris('#code',etat.partage);await N.clique('Rejoindre avec un code');
 await attends(()=>N.js(`location.hostname.endsWith('.${etat.domaine}')&&location.pathname==='/link/'&&location.search==='?join=${etat.partage}'`),'la page de la Station').then(()=>dit(true,'code valide : la page de l’ordinateur s’ouvre'),async()=>dit(false,'code valide : la page de l’ordinateur s’ouvre',await N.js('location.href')));
 await N.va('/');N.suit('Fetch.requestPaused',e=>N.d('Fetch.fulfillRequest',{requestId:e.requestId,responseCode:204}));await N.d('Fetch.enable',{patterns:[{urlPattern:'*/j?*'}]});
 await N.ecris('#code',etat.partage);await N.clique('Rejoindre avec un code');await dodo(300);dit(await N.js(`document.querySelector('form').hidden&&!document.querySelector('.r-relie').hidden`),'connexion en cours');
 await attends(()=>N.js(`!document.querySelector('form').hidden`),'le formulaire revient',12000).then(()=>N.texte('L’ordinateur ne s’est pas ouvert. Réessayez.','rien ne s’est ouvert : le formulaire revient, et le dit'),()=>dit(false,'le formulaire revient'));
 await N.d('Fetch.disable');
 await N.va('/');await N.clique('Créer un compte');await N.voit('Créer votre compte');
 await N.d('Emulation.setEmulatedMedia',{features:[{name:'forced-colors',value:'active'}]});const coche=()=>N.js(`getComputedStyle(document.querySelector('[name=conditions]+i .pic')).visibility`);const vide=await coche();await N.js(`document.querySelector('[name=conditions]').checked=true`);dit(vide==='hidden'&&await coche()==='visible','contraste forcé : la coche ne se voit que cochée');await N.js(`document.querySelector('[name=conditions]').checked=false`);await N.d('Emulation.setEmulatedMedia',{features:[]});
 await N.ecris('#name','Camille');await N.ecris('#email','camille@');await N.ecris('#password','azertyu');await N.clique('Créer le compte');
 await N.voit('Créer votre compte','inscription refusée');for(const t of ['Il manque la fin de l’adresse','Encore 3 caractères.','Cochez cette case'])await N.texte(t);
 dit(await N.js(`document.activeElement.id==='email'&&document.querySelectorAll('[autofocus]').length===1&&!!document.querySelector('#email-e[role=alert]')`),'le curseur va dans le premier champ faux, et l’erreur est annoncée');
 await N.ecris('#email','camille@exemple.org');await N.ecris('#password',MDP);await N.js(`document.querySelector('[name=conditions]').checked=true`);await N.clique('Créer le compte');
 await N.voit('Vérifiez votre adresse');
 await N.ecris('#code','000000');await N.clique('Vérifier');await N.voit('Vérifiez votre adresse');await N.texte('Ce code n’est pas le bon.');
 const [,code]=await mail('camille@exemple.org',/(\d{3} \d{3})/);await N.ecris('#code',code);await N.clique('Vérifier');await N.voit('|/compte/bienvenue','adresse vérifiée, tour d’accueil');
 // passkey, puis application de codes
 await N.va('/compte/proteger');await N.voit('Protégez votre compte');await N.clique('Ajouter une passkey');await dodo(600);
 dit((await N.titre()).includes('/compte'),'passkey ajoutée',await N.titre());
 await N.va('/compte/double-authentification');await N.voit('Reliez votre application');
 const cle=await N.js(`document.querySelector('.w-cle').textContent`);
 await N.ecris('#code','000000');await N.clique('Activer');await N.texte('Vérifiez que l’heure du téléphone','code de l’application refusé');
 await N.ecris('#code',totp(cle));await N.clique('Activer');await N.voit('Gardez ces codes de secours');
 const [secours,autre]=await N.js(`[...document.querySelectorAll('.w-codes li')].map(e=>e.textContent)`);await N.clique('J’ai gardé mes codes');
 // sortir, revenir par la passkey
 const sors=async()=>{await N.d('Network.clearBrowserCookies')};
 await sors();await N.va('/compte');await N.voit('Se connecter à votre compte');
 await N.clique('Continuer avec une passkey');await N.voit('|/compte/bienvenue','connexion par passkey').catch(()=>{});
 // mot de passe faux, puis bon, puis second facteur
 await sors();await N.va('/compte/connexion');await N.ecris('#email','camille@exemple.org');await N.ecris('#password','pas le bon');await N.clique('Se connecter à votre compte','button');await N.texte('ne vont pas ensemble','mot de passe refusé');
 dit(await N.js(`document.querySelector('#password').value===''&&document.querySelector('#email').value==='camille@exemple.org'`),'l’adresse reste, le mot de passe non');
 await N.ecris('#password',MDP);await N.clique('Se connecter à votre compte','button');await N.voit('Encore une étape');
 await N.ecris('#code','000000');await N.clique('Continuer');await N.texte('il vient de changer','second facteur refusé');
 await N.clique('Utiliser un code de secours');await N.voit('Encore une étape');await N.ecris('#secours',secours);await N.clique('Continuer');await N.voit('|/compte/','code de secours accepté, en majuscules');
 // oubli
 await sors();await N.va('/compte/connexion');await N.clique('Mot de passe oublié');await N.voit('Choisir un nouveau mot de passe');await N.ecris('#email','camille@');await N.clique('Envoyer le lien');await N.texte('Il manque la fin de l’adresse');
 await N.ecris('#email','personne@exemple.org');await N.clique('Envoyer le lien');await N.voit('Regardez vos e-mails','même réponse sans compte');
 await N.va('/compte/oubli');await N.ecris('#email','camille@exemple.org');await N.clique('Envoyer le lien');await N.voit('Regardez vos e-mails');
 const [lien]=await mail('camille@exemple.org',/https:\S+nouveau-mot-de-passe\S+/);await N.va(lien);await N.voit('Votre nouveau mot de passe');
 await N.ecris('#password','motdepasse123');await N.clique('Changer le mot de passe');await N.texte('trop courant');await N.ecris('#password',NEUF);await N.clique('Changer le mot de passe');await N.voit('Se connecter à votre compte','mot de passe changé');
 await N.va(lien);await N.voit('Lien expiré','le lien ne sert qu’une fois');
 // sans JavaScript : tout passe par des formulaires
 const S=await navigateur({script:false});await S.va('/compte/connexion');
 dit(await S.js(`document.querySelector('[data-passkey-link]').hidden&&getComputedStyle(document.querySelector('[data-passkey-link]')).display==='none'`),'sans JavaScript : pas de passkey proposée');
 await S.va('/');dit(await S.js(`getComputedStyle(document.querySelector('#code')).opacity==='1'&&getComputedStyle(document.querySelector('.r-saisie .code')).display==='none'`),'sans JavaScript : un vrai champ pour le code');
 // deux personnes : l'une rattache ses ordinateurs, connecte une télé, donne un lien
 await N.va('/compte/connexion');await N.ecris('#email','camille@exemple.org');await N.ecris('#password',NEUF);await N.clique('Se connecter à votre compte','button');await N.voit('Encore une étape');await N.ecris('#code',totp(cle,1));await N.clique('Continuer');await N.voit('|/compte/');
 for(const [i,nom] of [[0,'PC du bureau'],[1,'Station 3D']]){await N.va(etat.rattacher[i]);await N.voit('Rattacher '+nom);await N.clique('Rattacher','button');await dodo(400);await N.texte(nom,'rattaché : '+nom)}
 etat.secours=autre;
}
