// Les envois qui finissent sur un autre site : le fournisseur d'identité, ou l'ordinateur lui-même.
// Le navigateur vérifie toute la suite de redirections d'un formulaire (`form-action`).
export default async function({navigateur,mail,dit,dodo,attends,etat,base}){
 const MDP='parasol craie ruban',sso=`https://${etat.domaine}:${etat.sso}`,idp='https://idp.exemple.fr/';
 const N=await navigateur();
 // la page du faux fournisseur : un formulaire qui revient au relais
 N.suit('Fetch.requestPaused',e=>{const u=new URL(e.request.url),q=k=>u.searchParams.get(k)||'';const h=`<!doctype html><title>Fournisseur</title><h1>Fournisseur</h1><form action="${q('redirect_uri')}"><input name="state" value="${q('state')}"><input name="code" value="${q('nonce')}"><button>Revenir</button></form>`;N.d('Fetch.fulfillRequest',{requestId:e.requestId,responseCode:200,responseHeaders:[{name:'content-type',value:'text/html; charset=utf-8'}],body:Buffer.from(h).toString('base64')})});
 await N.d('Fetch.enable',{patterns:[{urlPattern:idp+'*'}]});
 const chez=async quoi=>attends(()=>N.js(`location.href.startsWith('${idp}')&&document.readyState==='complete'`),quoi,4000).then(()=>dit(true,quoi),async()=>dit(false,quoi,await N.js('location.href+" "+document.body.innerText.slice(0,120)')));
 const oublie=()=>N.d('Network.clearBrowserCookies');
 // un lien : directement chez lui
 await N.d('Page.navigate',{url:sso+'/compte/connexion'});await chez('départ direct, par un lien');
 // le code d'une télé, tapé sans être connecté
 await oublie();await N.va(sso+'/tv');await N.ecris('input[name=code]','BCDFGHJK');await N.clique('Continuer');await chez('code d’une télé, sans session : chez le fournisseur');
 await N.clique('Revenir','button');await attends(()=>N.js(`location.pathname==='/compte/appareil'||location.pathname==='/tv'`),'retour').then(()=>dit(true,'au retour, la télé demandée'),async()=>dit(false,'au retour, la télé demandée',await N.js('location.href+" "+document.body.innerText.slice(0,200)')));
 // une session finie, puis un formulaire
 await N.va(sso+'/compte');await N.voit('Compte et sécurité','connecté par le fournisseur');
 for(const page of ['/compte/organisations/creer','/compte']){await N.va(sso+page);await N.d('Network.deleteCookies',{name:'__Host-kn_session',url:sso+'/'});await N.js(`{const f=[...document.querySelectorAll('form[method=post]')].find(f=>!f.action.includes('deconnexion')&&!f.dataset.passkey);f.noValidate=true;f.requestSubmit()}`);await chez(page+' : un formulaire envoyé après la fin de la session');await N.clique('Revenir','button');await attends(()=>N.js(`location.host.startsWith('${etat.domaine}')&&document.readyState==='complete'`),'retour')}
 // se déconnecter : par le fournisseur, puis la page de connexion
 await oublie();await N.va(sso+'/tv');await N.ecris('input[name=code]','BCDFGHJK');await N.clique('Continuer');await chez('une seconde fois');await N.clique('Revenir','button');await attends(()=>N.js(`location.host.startsWith('${etat.domaine}')`),'retour');
 await N.va(sso+'/compte');await N.js(`[...document.querySelectorAll('form')].find(f=>f.action.includes('/compte/deconnexion')).requestSubmit()`);await attends(()=>N.js(`location.href.startsWith('${idp}deconnexion')`),'déconnexion').then(()=>dit(true,'déconnexion, chez le fournisseur aussi'),async()=>dit(false,'déconnexion, chez le fournisseur aussi',await N.js('location.href')));
 // sur l'autre relais : « Ouvrir Admin » demandé sans session, le mot de passe, puis l'ordinateur
 const M=await navigateur();await M.va('/compte/inscription');await M.ecris('#name','Olga');await M.ecris('#email','olga@exemple.org');await M.ecris('#password',MDP);await M.js(`document.querySelector('[name=conditions]').checked=true`);await M.clique('Créer le compte');await M.voit('Vérifiez votre adresse');const [,c]=await mail('olga@exemple.org',/(\d{3} \d{3})/);await M.ecris('#code',c);await M.clique('Vérifier');await M.voit('|/compte/bienvenue');
 await M.va(etat.rattacher[2]);await M.voit('Rattacher PC d’Olga');await M.clique('Rattacher','button');await dodo(400);await M.va('/compte/proteger');await M.clique('Ajouter une passkey');await dodo(600);
 const admin=async quoi=>attends(()=>M.js(`location.hostname==='${etat.admin}.${etat.domaine}'&&location.pathname==='/api/login/kybernow/start'`),quoi,4000).then(()=>dit(true,quoi),async()=>dit(false,quoi,await M.js('location.href+" "+document.body.innerText.slice(0,200)')));
 await M.d('Page.navigate',{url:base+'/compte/admin?id='+etat.admin});await admin('« Ouvrir Admin », connecté : l’ordinateur');
 await M.d('Network.clearBrowserCookies');await M.va('/compte/admin?id='+etat.admin);await M.voit('Se connecter à votre compte','« Ouvrir Admin », sans session');await M.ecris('#email','olga@exemple.org');await M.ecris('#password',MDP);await M.clique('Se connecter à votre compte','button');await admin('le mot de passe donné, puis l’ordinateur');
}
