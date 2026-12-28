// L'espace du compte et la gestion : ouvrir un ordinateur à quelqu'un, un lien reçu, une équipe, ses
// groupes et ses jetons, son nom, puis « Votre relais ».
export default async function({navigateur,mail,dit,dodo,etat}){
 const N=await navigateur(),MDP='nuage tiroir velours';
 // Camille (parcours 1) : passkey de ce navigateur absente, elle passe par un compte neuf qui gère
 const compte=async(M,nom,adresse)=>{await M.va('/compte/inscription');await M.ecris('#name',nom);await M.ecris('#email',adresse);await M.ecris('#password',MDP);await M.js(`document.querySelector('[name=conditions]').checked=true`);await M.clique('Créer le compte');await M.voit('Vérifiez votre adresse');const [,c]=await mail(adresse,/(\d{3} \d{3})/);await M.ecris('#code',c);await M.clique('Vérifier');await M.voit('|/compte/bienvenue','compte de '+nom)};
 await compte(N,'Inès','ines@exemple.org');
 // le tour, étape par étape, avec une passkey en route
 await N.voit('Votre ordinateur vous suit');await N.clique('Suivant');await N.voit('Protégez votre compte');await N.clique('Ajouter une passkey');await dodo(700);await N.voit('|/compte/bienvenue','passkey ajoutée pendant le tour');
 if((await N.titre()).startsWith('Protégez')){await N.texte('Votre compte est protégé','le tour le dit');await N.clique('Suivant')}
 await N.voit('Rattachez votre ordinateur');await N.clique('Suivant');await N.voit('Ouvrez-le à vos proches');await N.clique('Voir vos ordinateurs');await N.voit('Vos ordinateurs|/compte/ordinateurs','fin du tour');
 // une équipe, un groupe, un jeton
 await N.va('/compte/familles');await N.clique('Créer une famille ou une équipe');await N.voit('Pour qui est-ce');await N.clique('Une équipe','label');await N.ecris('#nom','Studio Méridien');await N.clique('Créer','button');await N.voit('Studio Méridien','équipe créée');
 await N.clique('Inviter un membre','a');await dodo(150);dit(await N.js(`getComputedStyle(document.querySelector('#inviter')).display`)==='block','le panneau s’ouvre sans script');await N.ecris('#email','leo2@exemple.org');await N.clique('Envoyer l’invitation','button');await N.texte('leo2@exemple.org','invitation envoyée');
 await N.clique('Annuler','a');await dodo(150);await N.clique('Annuler l’invitation','button');await N.texte('Invitation annulée.');
 await N.clique('Groupes','nav a');await N.clique('Créer un groupe','a');await dodo(150);await N.ecris('#nom-groupe','Image');await N.clique('Créer','button');await N.texte('Groupe créé.');await N.clique('Modifier','a');await dodo(150);await N.clique('Ajouter','button');await dodo(200);await N.texte('Image · Inès','membre du groupe');
 await N.clique('Déployer','nav a');await N.clique('Créer un jeton','a');await dodo(150);await N.ecris('#nom','Salle de montage');await N.clique('Créer un jeton','button');await dodo(200);await N.texte('Jeton créé. Copiez-le maintenant','jeton montré une fois');await N.texte('Salle de montage');
 dit(await N.js(`!document.querySelector('[data-copy]').hidden`),'« Copier » proposé');
 await N.clique('Annuler le jeton','a');await dodo(200);await N.texte('Il ne pourra plus rattacher d’ordinateur.');await N.clique('Annuler le jeton','button');await N.texte('Jeton annulé');
 await N.clique('Journal','nav a');await N.texte('Inès a créé le groupe Image','journal');await N.clique('Ordinateurs','.w-ong a');await N.texte('Groupes d’ordinateurs');
 // le nom, les passkeys
 await N.va('/compte');await N.clique('Modifier','a');await dodo(150);await N.ecris('#nom-compte','Inès M.');await N.clique('Enregistrer','#nom button');await N.texte('Votre nom est changé.');await N.clique('Ajouter','a');await dodo(150);await N.texte('Ajouter une passkey');
 // Camille ouvre un ordinateur : une personne, un lien, retirer
 const C=await navigateur();await C.va('/compte/connexion');await C.ecris('#email','camille@exemple.org');await C.ecris('#password','nuage tiroir velours');await C.clique('Se connecter à votre compte','button');await C.voit('Encore une étape');
 await C.clique('Utiliser un code de secours');await C.voit('Encore une étape');await C.ecris('#secours',etat.secours);await C.clique('Continuer');await C.va('/compte/ordinateurs');
 if((await C.titre()).includes('/compte/bienvenue')){await C.clique('Passer');await C.voit('Vos ordinateurs')}
 await C.texte('PC du bureau','ses ordinateurs');await C.texte('Station 3D');dit(await C.js(`!/Ouvrir dans le navigateur|Réveiller/.test(document.body.textContent)`),'rien de ce que le lot suivant montrera');
 await C.clique('Qui y a accès','a.pr');await C.voit('|/compte/ordinateur','page d’un ordinateur');await C.clique('Ajouter une personne','a');await dodo(150);await C.ecris('#email','ines@');await C.clique('Envoyer l’invitation','button');await C.texte('Il manque la fin de l’adresse','erreur dans le panneau, resté ouvert');
 await C.ecris('#email','ines@exemple.org');await C.clique('Envoyer l’invitation','button');await C.texte('Invitation envoyée');
 await N.va('/compte/ordinateurs');await N.texte('Une invitation attend votre réponse.');await N.clique('Voir les invitations');await N.voit('Invitations');await N.clique('Accepter','button');await N.texte('Invitation acceptée.');await N.va('/compte/ordinateurs');await N.texte('De Camille','l’ordinateur est chez elle');await N.clique('Voir','a.pr');await N.texte('Ce que vous pouvez y faire');
 // les panneaux au clavier : le focus y entre, y reste, Échap ferme et le rend au bouton
 await C.va('/compte/personnes');await C.js(`document.querySelector('.w-liste a[href^="#tout-"]').focus()`);const bouton=await C.js(`document.activeElement.getAttribute('href')`);await C.touche('Enter');await dodo(400);
 dit(await C.js(`document.activeElement===document.querySelector('.w-pan:target')&&document.activeElement.getAttribute('aria-modal')==='true'`),'panneau ouvert au clavier : le focus y entre');
 let dedans=true;for(let i=0;i<6;i++){await C.touche('Tab');dedans&&=await C.js(`document.querySelector('.w-pan:target').contains(document.activeElement)`)}await C.touche('Tab',true);dedans&&=await C.js(`document.querySelector('.w-pan:target').contains(document.activeElement)`);dit(dedans,'Tab reste dans le panneau');
 await C.touche('Escape');await dodo(200);dit(await C.js(`!document.querySelector('.w-pan:target')&&document.activeElement.getAttribute('href')`)===bouton,'Échap ferme, le focus revient au bouton',await C.js('document.activeElement.outerHTML.slice(0,160)'));
 await C.va('/compte/ordinateurs');dit(await C.js(`!!document.querySelector('.r-moi a[href^="/gestion"]')`)&&!await C.largeurs([320,360,390,480,640,700,768,820,900,1024]),'la barre avec « Votre relais » tient à toutes les largeurs',await C.largeurs([320,360,390,480,640,700,768,820,900,1024]));
 await C.va('/compte/personnes');await C.texte('Inès M.','Personnes');await C.clique('Retirer tous ses accès','a');await dodo(150);await C.clique('Retirer tous ses accès','button');await C.texte('Accès retiré.');
 await C.va('/compte/ordinateurs');await C.clique('Qui y a accès','a.pr');await C.clique('Créer un lien','a');await dodo(150);await C.clique('Créer un lien','button');await dodo(200);await C.texte('Lien créé.');const lien=await C.js(`document.querySelector('.w-jeton pre').textContent`);
 await N.va(lien);await N.voit('Camille vous ouvre','lien reçu');await N.clique('Accepter','button');await dodo(300);await N.va(lien);await N.voit('Ce lien ne sert plus','il ne sert qu’une fois');
 // Votre relais
 await C.va('/compte/ordinateurs');await C.clique('Votre relais');await C.voit('Le relais fonctionne','gestion, par son compte');await C.texte('Portable de <Nadia>','demande en attente, nom échappé');
 await C.js(`[...document.querySelectorAll('.r-dem li')].find(l=>l.textContent.includes('KQ7M')).querySelector('button').click()`);await dodo(500);dit(!await C.js(`document.querySelector('.r-dem').textContent.includes('KQ7M')`),'demande acceptée');
 dit(await C.js(`[...document.querySelectorAll('.r-nd b')].every(b=>{const r=b.getBoundingClientRect(),c=document.querySelector('.r-res').getBoundingClientRect();return r.right<=Math.min(innerWidth,c.right+1)&&r.left>=0&&b.scrollWidth<=b.clientWidth+1})`),'les noms de la carte tiennent à 1 280 points',await C.js(`JSON.stringify([...document.querySelectorAll('.r-nd b')].map(b=>[b.textContent,b.getBoundingClientRect().right]))`));
 await C.js(`document.querySelector('.r-nd').focus()`);await C.clique('','.r-nd').catch(()=>{});await dodo(300);dit(await C.js(`!!document.querySelector('.r-fi')`),'fiche d’un ordinateur');
 await C.clique('Appareils','nav a');await C.voit('Appareils');await C.clique('Apps','a');await dodo(200);await C.texte('Portable de <Nadia>');await C.js(`document.querySelector('.r-tab .o-ic').click()`);await dodo(400);await C.texte('L’appareil devra redemander l’accès.');await C.clique('Retirer','button');await dodo(300);
 await C.clique('Comptes','nav a');await C.voit('Comptes');await C.texte('ines@exemple.org');await C.clique('Suspendre','button');await dodo(300);await C.texte('Compte suspendu');await C.clique('Réactiver','button');await dodo(300);await C.texte('Compte réactivé');
 await C.clique('Équipes','nav a');await C.texte('Studio Méridien');await C.clique('SSO','nav a');await C.texte('Pas encore reliée');await C.clique('Version','nav a');await C.texte('Ce qui tourne');
 // se déconnecter ferme tout
 await C.va('/compte/ordinateurs');await C.clique('Se déconnecter du compte','button');await dodo(300);await C.va('/gestion');await C.voit('Votre relais','plus d’entrée sans compte');
}
