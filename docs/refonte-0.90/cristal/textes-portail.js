/* Admin (suite), comptes du relais, e-mails, installateurs, guide et pages du site. Une ligne : clé | français | anglais. *mot* = en gras.
   Mots repris du produit (server/web, server/relay, docs/link-ui.md) quand ils existent, réécrits simplement quand ils étaient techniques. */
{
const X=String.raw`
o.ecran|Écran|Screen
o.etat|État|State
o.appareil|Appareil|Device
o.ordi|Ordinateur|Computer
o.tel|Téléphone|Phone
o.normal|Normal|Normal
o.erreur|Erreur|Error
o.html|Mise en forme|Formatted
o.texte|Texte seul|Plain text
o.page|Page|Page
o.visiteur|Appareil du visiteur|Visitor’s device
o.bandeau|Bandeau|Banner
g.annuler|Annuler|Cancel
g.retirer|Retirer|Remove
g.supprimer|Supprimer|Delete
g.copier|Copier le lien|Copy the link
g.copie|Lien copié|Link copied
g.fermer|Fermer|Close
g.terminer|Terminé|Done
g.enregistrer|Enregistrer|Save
g.continuer|Continuer|Continue
g.ajouter|Ajouter|Add
g.modifier|Modifier|Edit
g.retour|Retour|Back
g.ou|ou|or
g.mail|camille@exemple.org|camille@example.org
g.pc|PC du bureau|Study PC
g.famille|Famille Martin|Martin family
g.equipe|Studio Méridien|Studio Meridien
a2.entree|Connexion à Admin|Signing in to Admin
a2.cles|Clés à distance|Remote keys
a2.ajouter|Ajouter ou inviter|Add or invite
a2.compte|Compte KyberNow|KyberNow account
a2.users|Utilisateurs|Users
a2.ami|Amis et prêts|Friends and loans
a2.avance|Réglages avancés|Advanced settings
a2.journaux|Journal|Log
a2.evts|Événements et bandeaux|Events and banners
a2.inst|Installer la Station|Installing the Station
ea.s.connexion|Connexion|Sign in
ea.s.erreur|Mot de passe refusé|Password refused
ea.s.bloque|Bloqué|Blocked
ea.s.oubli|Mot de passe oublié|Forgotten password
ea.s.premiere|Première visite|First visit
ea.s.changer|Changer le mot de passe|Change the password
ea.s.premiereE|Première visite, erreurs|First visit, errors
ea.t|Ouvrir Admin|Open Admin
ea.a|Les réglages de cet ordinateur. Le mot de passe a été choisi à l’installation.|The settings of this computer. The password was chosen during installation.
ea.mdp|Mot de passe d’Admin|Admin password
ea.err|Ce n’est pas le bon mot de passe. Il vous reste 7 essais.|That isn’t the right password. You have 7 tries left.
ea.bloq|Trop d’essais. Réessayez dans 9 min.|Too many tries. Try again in 9 min.
ea.bloqA|Cette adresse est bloquée pendant 10 min après dix essais. Vos appareils, eux, peuvent toujours se connecter.|This address is blocked for 10 min after ten tries. Your devices can still connect.
ea.compte|Continuer avec votre compte KyberNow|Continue with your KyberNow account
ea.compteA|Si votre compte a le droit Administrer sur cet ordinateur.|If your account has the Administer right on this computer.
ea.oubli|Mot de passe oublié ?|Forgotten your password?
ea.oubliT|Choisir un autre mot de passe|Choose another password
ea.oubliA|Cela se fait sur l’ordinateur lui-même, pour que personne ne puisse le changer de loin.|You do this on the computer itself, so that nobody can change it from afar.
ea.oubli1|Sur PC du bureau, cliquez sur l’icône KyberNow Station, près de l’horloge.|On Study PC, click the KyberNow Station icon, near the clock.
ea.oubli2|Choisissez « Réinitialiser le mot de passe d’Admin ».|Choose “Reset the Admin password”.
ea.oubli3|Revenez ici : cette page vous demandera d’en choisir un nouveau.|Come back here: this page will ask you to choose a new one.
ea.oubliN|Vos appareils et leurs accès ne changent pas.|Your devices and their access don’t change.
ea.pt|Choisissez le mot de passe d’Admin|Choose the Admin password
ea.pa|C’est la première fois qu’on ouvre Admin sur cet ordinateur. Le code prouve que vous y avez accès.|This is the first time Admin has been opened on this computer. The code proves you have access to it.
ea.code|Code affiché sur l’ordinateur|Code shown on the computer
ea.codeA|Cliquez sur l’icône KyberNow Station, près de l’horloge, puis sur « Code pour ouvrir Admin ».|Click the KyberNow Station icon, near the clock, then “Code to open Admin”.
ea.nouv|Nouveau mot de passe|New password
ea.nouvA|10 caractères au moins.|At least 10 characters.
ea.conf|Le même, une seconde fois|The same one again
ea.creer|Enregistrer et ouvrir Admin|Save and open Admin
ea.e1|Ce code n’est pas le bon. Regardez de nouveau sur l’ordinateur : il change toutes les 10 min.|This isn’t the right code. Check the computer again: it changes every 10 min.
ea.e2|Les deux mots de passe sont différents.|The two passwords are different.
ea.ct|Changer le mot de passe d’Admin|Change the Admin password
ea.ca|Les autres sessions d’Admin seront fermées. Vos appareils gardent leur accès.|The other Admin sessions will be closed. Your devices keep their access.
ea.cm|Mot de passe actuel|Current password
ea.pied|Connexion chiffrée par le certificat de cet ordinateur. Votre navigateur peut le signaler, c’est attendu.|Connection encrypted with this computer’s own certificate. Your browser may warn you about it; this is expected.
ck.s.liste|Deux clés|Two keys
ck.s.vide|Aucune clé|No key
ck.s.ajout|Ajouter|Adding
ck.s.fait|Clé ajoutée|Key added
ck.t|Admin à distance|Remote Admin
ck.a|Pour ouvrir ces réglages quand vous n’êtes pas chez vous.|To open these settings when you are away from home.
ck.on|Ouvrir Admin hors de chez vous|Open Admin away from home
ck.onA|Avec votre compte KyberNow et une clé gardée par votre téléphone ou votre trousseau.|With your KyberNow account and a key kept by your phone or keychain.
ck.h|Vos clés|Your keys
ck.pourquoi|Le relais fait passer la connexion. La clé prouve à l’ordinateur que c’est bien vous : le relais ne peut pas ouvrir Admin à votre place.|The relay carries the connection. The key proves to the computer that it is you: the relay can’t open Admin in your place.
ck.k1|iPhone de Camille|Camille’s iPhone
ck.k1d|Ajoutée le 3 décembre · utilisée hier|Added on 3 December · used yesterday
ck.k2|Trousseau du Portable|Laptop keychain
ck.k2d|Ajoutée le 28 novembre · jamais utilisée|Added on 28 November · never used
ck.vide|Aucune clé pour l’instant. Sans elle, Admin ne s’ouvre pas de loin.|No key yet. Without one, Admin can’t be opened from afar.
ck.add|Ajouter une clé|Add a key
ck.addT|Ajouter une clé|Add a key
ck.addA|Scannez ce QR code avec le téléphone qui gardera la clé.|Scan this QR code with the phone that will keep the key.
ck.addB|Il sert une seule fois, encore pendant {t}.|It works only once, for another {t}.
ck.ici|Ouvrir sur cet appareil|Open on this device
ck.sur|Une clé s’ajoute seulement chez vous, sur le même réseau.|A key can only be added at home, on the same network.
ck.fait|La clé d’iPhone de Camille est ajoutée.|The key on Camille’s iPhone has been added.
ck.reti|Retirer cette clé ? iPhone de Camille ne pourra plus ouvrir Admin de loin.|Remove this key? Camille’s iPhone will no longer be able to open Admin from afar.
aj.s.choix|Choisir|Choose
aj.s.code|Ici : le code|Here: the code
aj.s.role|Ici : son rôle|Here: its role
aj.s.lien|Ici : il n’apparaît pas|Here: it doesn’t show up
aj.s.invite|Ailleurs : inviter|Elsewhere: invite
aj.s.inviteOk|Ailleurs : invitation prête|Elsewhere: invitation ready
aj.t|Ajouter un appareil|Add a device
aj.a|Tout dépend d’où il se trouve.|It depends on where it is.
aj.iciT|Il est chez vous|It is at home
aj.iciA|L’appareil est sur le même réseau. Vous comparez un code, et il garde son accès tant que vous ne le retirez pas.|The device is on the same network. You compare a code, and it keeps its access until you remove it.
aj.iciB|Ajouter ici|Add it here
aj.loinT|Il est ailleurs|It is somewhere else
aj.loinA|Vous préparez une invitation : un code et un mot de passe à envoyer. L’accès s’arrête à la date que vous choisissez.|You prepare an invitation: a code and a password to send. Access ends on the date you choose.
aj.loinB|Préparer une invitation|Prepare an invitation
aj.autre|C’est pour quelqu’un d’autre ?|Is it for somebody else?
aj.autre1|Prêter l’ordinateur à un ami|Lend the computer to a friend
aj.autre2|Partager avec un compte KyberNow|Share it with a KyberNow account
aj.roles|Ce que chacun peut faire|What each one can do
aj.r0|Par invitation|By invitation
aj.r1|Appareil ajouté|Added device
aj.r2|Appareil de confiance|Trusted device
aj.l1|Ouvrir l’ordinateur|Open the computer
aj.l2|Changer les réglages de l’ordinateur|Change the computer’s settings
aj.l3|Le redémarrer, le mettre à jour|Restart it, update it
aj.l4|Fin de l’accès|End of access
aj.d0|À la date choisie|On the date chosen
aj.d1|Quand vous le retirez|When you remove it
aj.oui|Oui|Yes
aj.non|Non|No
aj.p1|Ouvrez KyberNow Link sur l’appareil|Open KyberNow Link on the device
aj.p2|Choisissez PC du bureau|Choose Study PC
aj.p3|Comparez le code|Compare the code
aj.p3A|Le même code doit s’afficher sur l’appareil et ici.|The same code must appear on the device and here.
aj.dem|Tablette de la cuisine demande l’accès|Kitchen tablet is asking for access
aj.demD|iPad · sur votre réseau · il y a 20 s|iPad · on your network · 20 s ago
aj.meme|Les codes sont identiques|The codes match
aj.pas|Ce n’est pas mon appareil|This isn’t my device
aj.absent|Il n’apparaît pas ?|Doesn’t it show up?
aj.roleT|Que pourra faire Tablette de la cuisine ?|What can Kitchen tablet do?
aj.role1|Ouvrir l’ordinateur|Open the computer
aj.role1A|Jouer, travailler, choisir son image et son débit. Convient à la plupart des appareils.|Play, work, choose its picture and bitrate. Right for most devices.
aj.role2|En faire un appareil de confiance|Make it a trusted device
aj.role2A|Il pourra aussi changer les réglages de l’ordinateur, le redémarrer et le mettre à jour. Pour un appareil que vous êtes seul à utiliser.|It can also change the computer’s settings, restart it and update it. For a device only you use.
aj.roleB|Ajouter l’appareil|Add the device
aj.roleN|Vous pourrez changer d’avis dans Accès.|You can change your mind in Access.
aj.lienT|L’appareil ne voit pas l’ordinateur|The device can’t see the computer
aj.lienA|Il est sur un autre Wi-Fi, ou passe par un VPN. Scannez ce QR code avec l’appareil, ou collez le lien dans KyberNow Link.|It is on another Wi-Fi network, or goes through a VPN. Scan this QR code with the device, or paste the link into KyberNow Link.
aj.lienB|Utiliser un QR code ou un lien|Use a QR code or a link
aj.lienC|Ce que contient le lien|What the link contains
aj.lienD|L’adresse de cet ordinateur et l’empreinte de son certificat, pour que l’app reconnaisse le bon ordinateur. Aucun mot de passe.|The address of this computer and the fingerprint of its certificate, so that the app recognises the right computer. No password.
aj.invT|Inviter un appareil|Invite a device
aj.invA|La personne entrera le code, puis le mot de passe, dans KyberNow Link.|The person will enter the code, then the password, in KyberNow Link.
aj.nom|Nom, pour vous y retrouver|Name, so you can tell them apart
aj.nomV|Portable de Léo|Léo’s laptop
aj.duree|Fin de l’accès|End of access
aj.j|Demain;Dans 7 jours;Dans 30 jours|Tomorrow;In 7 days;In 30 days
aj.invN|Une invitation ne donne jamais le droit de changer vos réglages. L’accès hors de chez vous s’allume avec elle.|An invitation never allows anyone to change your settings. Access away from home turns on with it.
aj.creer|Créer l’invitation|Create the invitation
aj.okT|L’invitation est prête|The invitation is ready
aj.okA|Envoyez le code et le mot de passe séparément, par exemple l’un par message et l’autre de vive voix.|Send the code and the password separately, for example one by message and the other over the phone.
aj.okC|Code|Code
aj.okM|Mot de passe|Password
aj.okN|Notez-le maintenant : il ne sera plus montré.|Write it down now: it won’t be shown again.
aj.okF|Valable jusqu’au 4 janvier, pour cinq appareils au plus.|Valid until 4 January, for five devices at most.
cp.s.non|Pas rattaché|Not linked
cp.s.attente|En attente|Waiting
cp.s.oui|Rattaché|Linked
cp.s.sansrelais|Sans relais|No relay
cp.t|Compte KyberNow|KyberNow account
cp.a|Pour retrouver cet ordinateur sur tous vos appareils et l’ouvrir à d’autres personnes. Facultatif.|To find this computer on all your devices and open it to other people. Optional.
cp.nonT|Cet ordinateur n’est rattaché à aucun compte|This computer isn’t linked to any account
cp.nonA|Vos appareils ajoutés par code marchent sans lui.|Devices you added with a code work without one.
cp.b|Rattacher à votre compte|Link to your account
cp.b2|Créer un compte|Create an account
cp.attT|Terminez dans l’autre onglet|Finish in the other tab
cp.attA|Connectez-vous à votre compte, puis confirmez. Cette page se met à jour toute seule.|Sign in to your account, then confirm. This page updates by itself.
cp.rouvrir|Rouvrir l’onglet|Open the tab again
cp.srT|Choisissez d’abord un relais|Choose a relay first
cp.srA|C’est lui qui garde les comptes. Le réglage se trouve dans Réseau.|It is the relay that keeps the accounts. The setting is in Network.
cp.srB|Voir le réseau|View the network
cp.ouiT|Rattaché au compte de Camille|Linked to Camille’s account
cp.ouiA|Par share.kybernow.app, depuis le 3 décembre 2026.|Through share.kybernow.app, since 3 December 2026.
cp.gerer|Gérer les accès sur le relais|Manage access on the relay
cp.det|Détacher|Unlink
cp.detQ|Détacher PC du bureau ? Les personnes entrées avec un compte ne pourront plus l’ouvrir. Vos appareils ajoutés par code gardent leur accès.|Unlink Study PC? People who came in with an account will no longer be able to open it. Devices added with a code keep their access.
cp.h|Entrés avec un compte|Came in with an account
cp.hA|Bloquer ici suffit, même si le relais laisse passer.|Blocking here is enough, even if the relay lets them through.
cp.p1|Camille · Portable|Camille · Laptop
cp.p1d|Propriétaire · hier|Owner · yesterday
cp.p2|Inès · iPad|Inès · iPad
cp.p2d|Ouvrir le bureau · dimanche|Open the desktop · Sunday
cp.p3|Hugo · Windows|Hugo · Windows
cp.p3d|Rejoindre vos partages · bloqué|Join your shares · blocked
cp.bloquer|Bloquer|Block
cp.debloquer|Débloquer|Unblock
us.s.liste|Liste|List
us.s.ajout|Ajouter une personne|Add a person
us.s.exemple|Mot de passe d’origine|Original password
us.t|Utilisateurs|Users
us.a|Pour les appareils qui se connectent avec un identifiant et un mot de passe, sans code à comparer.|For devices that connect with a user name and a password, with no code to compare.
us.h|Personnes|People
us.u1|camille|camille
us.u1d|Utilisé par Télé du salon et Portable|Used by Living-room TV and Laptop
us.u2|lea|lea
us.u2d|Aucun appareil ne l’utilise encore|No device uses it yet
us.h2|Appareils ajoutés par code|Devices added with a code
us.d|Ils ont leur propre accès, sans mot de passe à retenir. Ils se gèrent dans Accès.|They have their own access, with no password to remember. You manage them in Access.
us.voir|Voir les accès|View access
us.mdp|Changer le mot de passe|Change the password
us.add|Ajouter une personne|Add a person
us.addA|Elle entrera cet identifiant et ce mot de passe dans KyberNow Link.|They will enter this user name and password in KyberNow Link.
us.id|Identifiant|User name
us.idA|Lettres minuscules, chiffres, point ou tiret.|Lower-case letters, digits, dot or hyphen.
us.ide|Cet identifiant existe déjà.|This user name already exists.
us.pw|Mot de passe|Password
us.pwA|8 caractères au moins.|At least 8 characters.
us.exT|L’identifiant « user » a toujours son mot de passe d’origine|The user name “user” still has its original password
us.exA|Tout le monde peut le trouver sur internet. Changez-le ou supprimez-le.|Anyone can find it on the internet. Change it or delete it.
us.redem|La Station redémarre à la fin de la session en cours pour en tenir compte.|The Station restarts at the end of the current session to take this into account.
am.s.liste|Amis et derniers prêts|Friends and recent loans
am.s.fiche|Fiche de Sam|Sam’s details
am.s.lien|Lien et QR code|Link and QR code
am.s.nouveau|Nouvel ami|New friend
am.s.erreur|Créneau impossible|Impossible time slot
am.t|Prêt|Lending
am.a|Vos amis empruntent l’ordinateur avec leur identifiant, quand vous ne vous en servez pas.|Your friends borrow the computer with their user name when you aren’t using it.
am.h|Amis|Friends
am.add|Ajouter un ami|Add a friend
am.f1|Sam|Sam
am.f1d|Mercredi, 14 h – 18 h · a joué hier|Wednesday, 14:00 – 18:00 · played yesterday
am.f2|Léo|Léo
am.f2d|Sans créneau : il vous demande à chaque fois|No time slot: he asks you each time
am.f3|Nadia|Nadia
am.f3d|Mardi et jeudi, 20 h – 22 h · jamais emprunté|Tuesday and Thursday, 20:00 – 22:00 · never borrowed
am.d|Derniers prêts|Recent loans
am.d1|Sam · hier, 14 h 03 à 18 h|Sam · yesterday, 14:03 to 18:00
am.d1f|Fin du créneau|End of the time slot
am.d2|Léo · samedi, 21 h 10 à 23 h 40|Léo · Saturday, 21:10 to 23:40
am.d2f|Rendu par Léo|Given back by Léo
am.d3|Sam · mercredi 16, 14 h à 16 h 20|Sam · Wednesday 16, 14:00 to 16:20
am.d3f|Repris par vous|Taken back by you
am.d4|Code pour une séance · le 12, 2 h|One-time code · on the 12th, 2 h
am.d4f|Fin de la durée|End of the time allowed
am.prenom|Prénom|First name
am.id|Identifiant|User name
am.idV|sam|sam
am.mdp|Mot de passe|Password
am.mdpG|Laissez vide pour garder l’actuel.|Leave empty to keep the current one.
am.mdpN|6 caractères au moins. Votre ami le tape une fois dans son app.|At least 6 characters. Your friend types it once in their app.
am.steam|Compte Steam proposé|Steam account offered
am.st|Le sien;Le vôtre|Theirs;Yours
am.cr|Créneaux|Time slots
am.crA|Pendant son créneau, il emprunte sans vous demander et passe avant vous.|During their time slot, they borrow without asking and come before you.
am.jours|L;M;M;J;V;S;D|M;T;W;T;F;S;S
am.joursL|Lundi;Mardi;Mercredi;Jeudi;Vendredi;Samedi;Dimanche|Monday;Tuesday;Wednesday;Thursday;Friday;Saturday;Sunday
am.de|Début|From
am.a2|Fin|To
am.crAdd|Ajouter un créneau|Add a time slot
am.crE|La fin doit venir après le début, le même jour.|The end must come after the start, on the same day.
am.lienT|Lien de Sam|Sam’s link
am.lienA|Sam scanne ce QR code avec KyberNow Link, ou ouvre le lien dans un navigateur. Son identifiant est *sam*, avec son mot de passe.|Sam scans this QR code with KyberNow Link, or opens the link in a browser. The user name is *sam*, with Sam’s password.
am.lienB|Montrer le lien|Show the link
am.sup|Supprimer le compte de Sam|Delete Sam’s account
am.supQ|Supprimer le compte de Sam ? Sam ne pourra plus emprunter l’ordinateur.|Delete Sam’s account? Sam will no longer be able to borrow the computer.
av.s.normal|Tout est à sa place|Everything as it should be
av.s.change|Un réglage changé|One setting changed
av.s.manque|Pilotes absents|Drivers missing
av.t|Réglages avancés|Advanced settings
av.a|Les valeurs de départ conviennent presque toujours. Changez-les pour résoudre un problème précis.|The default values are almost always right. Change them to solve a specific problem.
av.image|Image et son|Picture and sound
av.moteur|Moteur|Engine
av.py|PyroWave|PyroWave
av.pyV|Proposé|Offered
av.pyN|Pas proposé|Not offered
av.pyA|Un format d’image presque sans délai, qui demande cinq à dix fois plus de débit que HEVC. L’app le prend seule quand votre appareil est relié par câble.|A picture format with almost no delay, which needs five to ten times more bitrate than HEVC. The app picks it by itself when your device is wired.
av.pyE|La carte graphique de cet ordinateur, ou son pilote, ne le permet pas : il lui faut Vulkan 1.3. HEVC et H.264 marchent normalement.|This computer’s graphics card, or its driver, doesn’t support it: it needs Vulkan 1.3. HEVC and H.264 work as usual.
av.mi|Micro virtuel|Virtual microphone
av.miV|VB-CABLE installé|VB-CABLE installed
av.miN|Pas installé|Not installed
av.miA|Il reçoit le micro de vos appareils, pour vos appels et vos jeux. Pendant ce temps, il devient le micro de l’ordinateur ; le vôtre revient à la fin.|It receives the microphone of your devices, for your calls and games. Meanwhile it becomes the computer’s microphone; yours comes back at the end.
av.miB|Installer VB-CABLE|Install VB-CABLE
av.miD|VB-CABLE, de VB-Audio Software, est offert en donationware : vb-cable.com.|VB-CABLE, by VB-Audio Software, is offered as donationware: vb-cable.com.
av.ec|Puce qui compresse l’image|Chip that compresses the picture
av.ecA|Automatique prend la carte graphique la plus rapide. Le processeur dépanne, avec plus de délai.|Automatic takes the fastest graphics card. The processor will do in a pinch, with more delay.
av.ecL|Automatique (NVIDIA);NVIDIA;Intel;Processeur|Automatic (NVIDIA);NVIDIA;Intel;Processor
av.ca|Façon de capturer l’écran|How the screen is captured
av.caA|À changer seulement si l’image reste noire ou se fige avec un jeu.|Change this only if the picture stays black or freezes with a game.
av.caL|Automatique;Duplication du bureau;Windows Graphics Capture|Automatic;Desktop duplication;Windows Graphics Capture
av.de|Débit minimum|Minimum bitrate
av.deA|L’image ne descend jamais en dessous, même quand le réseau faiblit.|The picture never drops below this, even when the network weakens.
av.po|Port de l’image|Picture port
av.poA|Si vous le changez, il faudra ajouter de nouveau cet ordinateur sur chaque appareil.|If you change it, you will have to add this computer again on each device.
av.fi|Fichier de configuration|Configuration file
av.fiA|Pour les réglages qui n’ont pas de bouton. Une erreur ici peut empêcher vos appareils de se connecter.|For settings that have no button. A mistake here can prevent your devices from connecting.
av.fiB|Ouvrir le fichier|Open the file
av.fiF|Fermer le fichier|Close the file
av.defaut|Valeur de départ|Default value
av.change|Changé|Changed
av.revenir|Remettre la valeur de départ|Restore the default value
av.barre|Un réglage a changé. Il s’applique au redémarrage de la Station, en 30 secondes environ.|One setting has changed. It takes effect when the Station restarts, in about 30 seconds.
av.redem|Redémarrer la Station|Restart the Station
jo.s.normal|Ce qui s’est passé|What happened
jo.s.detail|Journal complet|Full log
jo.s.vide|Vide|Empty
jo.t|Journal|Log
jo.a|À joindre à votre message si vous nous demandez de l’aide. Il ne contient ni mots de passe ni images.|Attach it to your message if you ask us for help. It contains no passwords and no pictures.
jo.dl|Télécharger le journal|Download the log
jo.src|Connexions;Image et son;Commandes;Admin|Connections;Picture and sound;Controls;Admin
jo.filtre|Chercher dans le journal|Search the log
jo.niv|Niveau de détail|Level of detail
jo.nivL|Normal;Détaillé|Normal;Detailed
jo.nivA|Passez en Détaillé le temps de retrouver un problème, puis revenez à Normal : le fichier grossit vite.|Switch to Detailed while you track down a problem, then go back to Normal: the file grows quickly.
jo.vide|Rien à afficher pour cette source.|Nothing to show for this source.
jo.tech|Voir les lignes brutes|View the raw lines
jo.simple|Voir en clair|View in plain words
jo.l1|Télé du salon s’est connectée par le réseau local|Living-room TV connected over the local network
jo.l2|Écran virtuel créé en 3840 × 2160 à 120 Hz|Virtual display created at 3840 × 2160, 120 Hz
jo.l3|Image envoyée en HEVC, 80 Mbit/s|Picture sent in HEVC, 80 Mbit/s
jo.l4|Le réseau a perdu 2 % des paquets pendant 4 s : débit baissé à 55 Mbit/s|The network lost 2% of packets for 4 s: bitrate lowered to 55 Mbit/s
jo.l5|Débit remonté à 80 Mbit/s|Bitrate back up to 80 Mbit/s
jo.l6|Manette DualSense reconnue|DualSense controller recognised
ev.t|Tous les événements|All events
ev.a|Les connexions et les changements des 30 derniers jours.|Connections and changes over the last 30 days.
ev.f|Tout;Connexions;Accès;Prêts;Alertes|All;Connections;Access;Loans;Alerts
ev.auj|Aujourd’hui|Today
ev.hier|Hier|Yesterday
ev.avant|Samedi|Saturday
ev.1|Télé du salon s’est connectée|Living-room TV connected
ev.2|Sam a rendu l’ordinateur|Sam gave the computer back
ev.3|Ordinateur prêté à Sam|Computer lent to Sam
ev.4|Enregistrement terminé, 42 min|Recording finished, 42 min
ev.5|iPhone de Camille a ouvert Admin à distance|Camille’s iPhone opened Admin remotely
ev.6|KyberNow Station mise à jour en 0.90|KyberNow Station updated to 0.90
ev.7|Accès hors de chez vous bloqué 10 min après trop d’essais|Access away from home blocked for 10 min after too many tries
ev.7d|Dix mots de passe faux depuis l’adresse 203.0.113.24. Si ce n’était pas vous, il n’y a rien à faire : personne n’est entré.|Ten wrong passwords from the address 203.0.113.24. If it wasn’t you, there is nothing to do: nobody got in.
ev.8|Tablette de la cuisine a reçu son accès|Kitchen tablet was given access
ev.plus|Afficher les événements plus anciens|Show older events
bn.s.aucun|Aucun|None
bn.s.demande|Demande d’accès|Access request
bn.s.redem|Redémarrage attendu|Restart pending
bn.s.maj|Mise à jour|Update
bn.s.loin|Admin à distance|Remote Admin
bn.s.muet|Station muette|Station not answering
bn.demande|*Tablette de la cuisine* demande l’accès, avec le code 482 913.|*Kitchen tablet* is asking for access, with the code 482 913.
bn.demandeB|Voir la demande|View the request
bn.redem|La Station redémarrera à la fin de la session en cours, pour donner son accès à *Tablette de la cuisine*.|The Station will restart at the end of the current session, to give *Kitchen tablet* its access.
bn.redemB|Redémarrer maintenant|Restart now
bn.maj|KyberNow Station 0.91 est disponible. L’installation prend une minute et coupe la session en cours.|KyberNow Station 0.91 is available. Installing it takes a minute and ends the current session.
bn.majB|Mettre à jour|Update
bn.loin|Vous utilisez Admin à distance. Certains réglages, comme les clés, se changent seulement chez vous.|You are using Admin remotely. Some settings, such as keys, can only be changed at home.
bn.loinB|Se déconnecter|Sign out
bn.muet|La Station ne répond pas. Nouvel essai dans 5 s.|The Station isn’t answering. Trying again in 5 s.
bn.muetB|Réessayer|Try again
in.s.bloque|Windows : un problème|Windows: one problem
in.s.echec|Windows : interrompue|Windows: interrupted
in.s.deja|Windows : déjà installée|Windows: already installed
in.s.mac|Mac : autorisations|Mac: permissions
in.s.macOk|Mac : tout est accordé|Mac: all granted
in.s.des|Mac : désinstaller|Mac: uninstall
in.s.desOk|Mac : retirée|Mac: removed
in.win|Installer KyberNow Station|Install KyberNow Station
in.macT|KyberNow Station|KyberNow Station
in.bT|Un point à régler avant d’installer|One thing to fix before installing
in.bA|Tout le reste est prêt.|Everything else is ready.
in.b1|Le pilote de la carte graphique est trop ancien|The graphics driver is too old
in.b1d|Il vous faut la version 551 ou plus récente. Vous avez la 537. Mettez-le à jour sur le site de NVIDIA, puis revenez ici.|You need version 551 or later. You have 537. Update it on the NVIDIA website, then come back here.
in.bB|Vérifier de nouveau|Check again
in.b2|Ouvrir le site de NVIDIA|Open the NVIDIA website
in.eT|L’installation s’est arrêtée|The installation stopped
in.eA|L’écran virtuel n’a pas pu être installé : Windows attend un redémarrage. Rien n’a été perdu.|The virtual display couldn’t be installed: Windows is waiting for a restart. Nothing has been lost.
in.e1|Moteur Kyber|Kyber engine
in.e2|Certificat de cet ordinateur|Certificate of this computer
in.e3|Écran virtuel|Virtual display
in.e4|Manettes et son|Controllers and sound
in.ok|Fait|Done
in.ko|Arrêté ici|Stopped here
in.av|À venir|To come
in.eB|Redémarrer l’ordinateur|Restart the computer
in.eB2|Réessayer|Try again
in.eC|Voir le détail technique|View the technical detail
in.eD|L’installation reprendra ici toute seule après le redémarrage.|The installation will pick up here by itself after the restart.
in.dT|La Station est déjà sur cet ordinateur|The Station is already on this computer
in.dA|Version 0.13.5. Que faire de vos réglages ?|Version 0.13.5. What should happen to your settings?
in.d1|Garder mes réglages|Keep my settings
in.d1A|Vos appareils se reconnectent sans rien refaire. Seuls les programmes sont remplacés.|Your devices reconnect with nothing to redo. Only the programs are replaced.
in.d2|Repartir de zéro|Start afresh
in.d2A|Tous vos appareils perdront l’accès. Il faudra les ajouter de nouveau.|All your devices will lose access. You will have to add them again.
in.dB|Installer la version 0.90|Install version 0.90
in.pT|macOS vous demande trois accords|macOS asks for three permissions
in.pA|Activez KyberNow Station dans chaque réglage. La ligne se coche toute seule.|Turn on KyberNow Station in each setting. The line ticks itself.
in.pOk|Les trois accords sont donnés|All three permissions are granted
in.pOkA|La Station peut montrer cet écran, suivre vos commandes et envoyer le son.|The Station can show this screen, follow your input and send the sound.
in.p1|Enregistrement de l’écran|Screen recording
in.p1d|Pour envoyer l’image de ce Mac à vos appareils.|To send this Mac’s picture to your devices.
in.p2|Accessibilité|Accessibility
in.p2d|Pour que votre clavier et votre souris pilotent ce Mac.|So that your keyboard and mouse can control this Mac.
in.p3|Micro|Microphone
in.p3d|Pour lire le son de la session. Votre vrai micro n’est jamais écouté.|To read the sound of the session. Your real microphone is never listened to.
in.pB|Ouvrir le réglage|Open the setting
in.pO|Accordé|Granted
in.pL|Plus tard|Later
in.pN|Sans ces accords, il manquera l’image, les commandes ou le son. Vous pourrez les donner plus tard depuis l’icône de la barre des menus.|Without these permissions, the picture, the controls or the sound will be missing. You can grant them later from the menu bar icon.
in.fin|Continuer|Continue
in.uT|Retirer KyberNow Station de ce Mac ?|Remove KyberNow Station from this Mac?
in.uA|Vos appareils ne pourront plus s’y connecter. Leurs apps KyberNow Link restent en place.|Your devices will no longer be able to connect to it. Their KyberNow Link apps stay in place.
in.u1|L’app, le moteur et Admin|The app, the engine and Admin
in.u2|Le démarrage avec le Mac et l’icône de la barre des menus|Starting with the Mac, and the menu bar icon
in.u3|La sortie son KyberNow : le son revient sur vos haut-parleurs|The KyberNow sound output: sound goes back to your speakers
in.u4|Les trois accords donnés à macOS|The three permissions granted to macOS
in.uG|Garder mes réglages et mes appareils|Keep my settings and my devices
in.uGA|Si vous réinstallez, vos appareils se reconnectent sans rien refaire.|If you reinstall, your devices reconnect with nothing to redo.
in.uN|macOS vous demandera votre mot de passe pour retirer la sortie son.|macOS will ask for your password to remove the sound output.
in.uB|Désinstaller|Uninstall
in.uOk|KyberNow Station est retirée|KyberNow Station has been removed
in.uOkA|Vos réglages et vos appareils sont gardés sur ce Mac.|Your settings and devices are kept on this Mac.
r2.form|Compte : entrer|Account: getting in
r2.appr|Approuver, confirmer|Approve, confirm
r2.espace|Votre espace|Your space
r2.mail|E-mails|Emails
r2.pages|Autres pages|Other pages
fo.s.connexion|Connexion|Sign in
fo.s.inscription|Inscription|Sign up
fo.s.verifier|Vérifier l’adresse|Verify the address
fo.s.proteger|Protéger le compte|Protect the account
fo.s.appli|Application de codes|Code app
fo.s.secours|Codes de secours|Recovery codes
fo.s.code|Second facteur|Second factor
fo.s.codeS|Code de secours|Recovery code
fo.s.passkey|Passkey|Passkey
fo.s.oubli|Mot de passe oublié|Forgotten password
fo.s.oubliOk|Lien envoyé|Link sent
fo.s.nouveau|Nouveau mot de passe|New password
fo.mail|Adresse e-mail|Email address
fo.mdp|Mot de passe|Password
fo.nom|Prénom ou surnom|First name or nickname
fo.nomA|C’est ce que verront les personnes à qui vous ouvrez un ordinateur.|This is what people you open a computer to will see.
fo.connexion.t|Se connecter à votre compte|Sign in to your account
fo.connexion.a|Vos ordinateurs vous attendent.|Your computers are waiting for you.
fo.connexion.b|Se connecter à votre compte|Sign in to your account
fo.connexion.e|L’adresse et le mot de passe ne vont pas ensemble.|The address and the password don’t match.
fo.connexion.pk|Continuer avec une passkey|Continue with a passkey
fo.connexion.oubli|Mot de passe oublié ?|Forgotten your password?
fo.connexion.n|Pas encore de compte ?|No account yet?
fo.connexion.nl|En créer un|Create one
fo.inscription.t|Créer votre compte|Create your account
fo.inscription.a|Il ouvre vos ordinateurs depuis n’importe quel appareil. Gratuit.|It opens your computers from any device. Free.
fo.inscription.b|Créer le compte|Create the account
fo.inscription.mdpA|10 caractères au moins. Quelques mots sans rapport entre eux font un bon mot de passe.|At least 10 characters. A few unrelated words make a good password.
fo.inscription.ok|J’accepte les {c} et la {p}.|I accept the {c} and the {p}.
fo.inscription.c|conditions d’utilisation|terms of use
fo.inscription.p|politique de confidentialité|privacy policy
fo.inscription.e1|Il manque la fin de l’adresse, après le @.|The end of the address is missing, after the @.
fo.inscription.e2|Encore 3 caractères.|3 more characters needed.
fo.inscription.e3|Cochez cette case pour créer le compte.|Tick this box to create the account.
fo.inscription.n|Déjà un compte ?|Already have an account?
fo.inscription.nl|Se connecter à votre compte|Sign in to your account
fo.verifier.t|Vérifiez votre adresse|Verify your address
fo.verifier.a|Un code à six chiffres vient de partir à *{m}*. Il reste valable 24 h.|A six-digit code has just been sent to *{m}*. It stays valid for 24 h.
fo.verifier.c|Code reçu par e-mail|Code received by email
fo.verifier.b|Vérifier|Verify
fo.verifier.e|Ce code n’est pas le bon. Vérifiez que c’est celui du dernier e-mail.|This isn’t the right code. Check that it comes from the latest email.
fo.verifier.r|Renvoyer l’e-mail|Send the email again
fo.verifier.x|Changer d’adresse|Change the address
fo.verifier.n|Rien reçu ? Regardez dans les indésirables.|Nothing received? Look in your spam folder.
fo.proteger.t|Protégez votre compte|Protect your account
fo.proteger.a|Il ouvre vos ordinateurs : un mot de passe seul ne suffit pas toujours.|It opens your computers: a password alone isn’t always enough.
fo.proteger.pk|Passkey|Passkey
fo.proteger.pkA|Votre empreinte, votre visage ou le code de l’appareil remplace le mot de passe. Le plus simple et le plus sûr.|Your fingerprint, your face or the device’s PIN replaces the password. The simplest and the safest.
fo.proteger.pkB|Ajouter une passkey|Add a passkey
fo.proteger.ap|Application de codes|Code app
fo.proteger.apA|En plus du mot de passe, un code à six chiffres qui change toutes les 30 secondes.|On top of the password, a six-digit code that changes every 30 seconds.
fo.proteger.apB|Utiliser une application|Use an app
fo.proteger.tard|Plus tard|Later
fo.proteger.e|La passkey n’a pas été enregistrée. Réessayez, ou choisissez l’application de codes.|The passkey wasn’t saved. Try again, or choose the code app.
fo.appli.t|Reliez votre application|Link your app
fo.appli.a|Scannez ce QR code avec votre application de codes, puis entrez le code qu’elle affiche.|Scan this QR code with your code app, then enter the code it shows.
fo.appli.cle|Ou entrez cette clé à la main|Or enter this key by hand
fo.appli.c|Code affiché par l’application|Code shown by the app
fo.appli.b|Activer|Turn on
fo.appli.e|Ce code n’est pas le bon. Vérifiez que l’heure du téléphone est réglée automatiquement.|This isn’t the right code. Check that the phone’s time is set automatically.
fo.secours.t|Gardez ces codes de secours|Keep these recovery codes
fo.secours.a|Si vous perdez votre téléphone, chacun ouvre votre compte une fois. Rangez-les dans un gestionnaire de mots de passe, ou sur papier.|If you lose your phone, each one opens your account once. Keep them in a password manager, or on paper.
fo.secours.n|Ils ne s’afficheront plus.|They won’t be shown again.
fo.secours.b|J’ai gardé mes codes|I have saved my codes
fo.code.t|Encore une étape|One more step
fo.code.a|Entrez le code à six chiffres de votre application.|Enter the six-digit code from your app.
fo.code.c|Code à six chiffres|Six-digit code
fo.code.b|Continuer|Continue
fo.code.e|Ce code n’est pas le bon, ou il vient de changer.|This isn’t the right code, or it has just changed.
fo.code.j|Ne plus demander ici pendant 30 jours|Don’t ask again here for 30 days
fo.code.s|Utiliser un code de secours|Use a recovery code
fo.codeS.a|Entrez un de vos codes de secours. Chacun sert une seule fois.|Enter one of your recovery codes. Each one works only once.
fo.codeS.c|Code de secours|Recovery code
fo.codeS.e|Ce code a déjà servi, ou contient une erreur.|This code has already been used, or contains a mistake.
fo.codeS.s|Revenir à l’application|Go back to the app
fo.passkey.t|Suivez votre appareil|Follow your device
fo.passkey.a|Il vous demande votre empreinte, votre visage ou son code.|It is asking for your fingerprint, your face or its PIN.
fo.passkey.b|Ouvrir la demande de nouveau|Open the request again
fo.passkey.m|Utiliser votre mot de passe|Use your password
fo.passkey.e|La passkey n’a pas abouti. Réessayez, ou utilisez votre mot de passe.|The passkey didn’t go through. Try again, or use your password.
fo.oubli.t|Choisir un nouveau mot de passe|Choose a new password
fo.oubli.a|Entrez l’adresse de votre compte. Vous y recevrez un lien.|Enter the address of your account. You will receive a link there.
fo.oubli.b|Envoyer le lien|Send the link
fo.oubli.r|Retour à la connexion|Back to sign in
fo.oubliOk.t|Regardez vos e-mails|Check your email
fo.oubliOk.a|Si un compte existe à cette adresse, un lien vient d’y partir. Il reste valable une heure.|If an account exists at this address, a link has just been sent there. It stays valid for one hour.
fo.oubliOk.n|Rien reçu ? Regardez dans les indésirables.|Nothing received? Look in your spam folder.
fo.nouveau.t|Votre nouveau mot de passe|Your new password
fo.nouveau.a|Les autres sessions de votre compte seront fermées.|The other sessions of your account will be closed.
fo.nouveau.c|Nouveau mot de passe|New password
fo.nouveau.b|Changer le mot de passe|Change the password
fo.nouveau.e|Ce mot de passe est trop courant. Choisissez-en un autre.|This password is too common. Choose another one.
ap.s.tvcode|Télé : entrer le code|TV: enter the code
ap.s.tvcodeE|Télé : code refusé|TV: code refused
ap.s.tv|Télé : approuver|TV: approve
ap.s.tvloin|Télé : d’un autre réseau|TV: from another network
ap.s.app|App : approuver|App: approve
ap.s.appautre|App : autre compte|App: another account
ap.s.fait|Connecté|Connected
ap.s.non|Refusé|Refused
ap.s.ratt|Rattacher un ordinateur|Link a computer
ap.s.admin|Ouvrir Admin|Open Admin
ap.s.adminloc|Admin : réseau seulement|Admin: network only
ap.s.adminpk|Admin : il faut une passkey|Admin: passkey needed
ap.s.lien|Lien d’accès|Access link
ap.s.lienmort|Lien expiré|Expired link
ap.tvcode.t|Connecter un appareil|Connect a device
ap.tvcode.a|Entrez le code affiché sur l’écran de l’appareil : une télé, une console portable.|Enter the code shown on the device’s screen: a TV, a handheld.
ap.tvcode.c|Code à huit signes|Eight-character code
ap.tvcode.e|Aucun appareil n’attend avec ce code. Il change toutes les 10 min : regardez de nouveau l’écran.|No device is waiting with this code. It changes every 10 min: check the screen again.
ap.tv.t|Connecter Télé du salon à votre compte ?|Connect Living-room TV to your account?
ap.app.t|Connecter KyberNow Link à votre compte ?|Connect KyberNow Link to your account?
ap.quoi|Appareil|Device
ap.dou|D’où|From where
ap.qui|Compte|Account
ap.verif|Code affiché sur son écran|Code shown on its screen
ap.tv.quoi|Télé du salon · Apple TV|Living-room TV · Apple TV
ap.app.quoi|Portable · Mac|Laptop · Mac
ap.memeR|Le même réseau que vous, il y a 40 s|The same network as you, 40 s ago
ap.memeA|Le navigateur de cet appareil, à l’instant|The browser on this device, just now
ap.autreR|Un autre réseau que le vôtre (203.0.113.24), il y a 6 min|A different network from yours (203.0.113.24), 6 min ago
ap.alerte|Cet appareil n’est pas près de vous. Si quelqu’un vous a envoyé ce code, refusez : il ouvrirait vos ordinateurs.|This device isn’t near you. If somebody sent you this code, refuse: they would be able to open your computers.
ap.peut|Il pourra ouvrir vos ordinateurs. Il ne connaîtra pas votre mot de passe, et vous pourrez le déconnecter depuis votre compte.|It will be able to open your computers. It won’t know your password, and you can disconnect it from your account.
ap.oui|Connecter cet appareil|Connect this device
ap.pas|Ce n’est pas moi|It isn’t me
ap.autre|Utiliser un autre compte|Use another account
ap.autreT|Vous êtes connecté avec le compte de Camille|You are signed in with Camille’s account
ap.fait.t|C’est fait|All done
ap.fait.a|Télé du salon affiche maintenant vos ordinateurs. Vous pouvez fermer cette page.|Living-room TV now shows your computers. You can close this page.
ap.non.t|L’appareil n’est pas connecté|The device isn’t connected
ap.non.a|Son code ne sert plus. Si vous n’avez rien demandé, votre compte n’a pas été touché.|Its code no longer works. If you didn’t ask for anything, your account hasn’t been affected.
ap.vers|Voir vos appareils|View your devices
ap.ratt.t|Rattacher PC du bureau|Link Study PC
ap.ratt.a|Admin le demande depuis cet ordinateur. Il apparaîtra dans vos apps, chez vous comme ailleurs.|Admin is asking for it from this computer. It will show up in your apps, at home and elsewhere.
ap.ratt.p|À qui est cet ordinateur ?|Whose computer is this?
ap.ratt.moi|À moi|Mine
ap.ratt.n|L’accès hors de chez vous s’allume. Admin permet de le couper, et de détacher l’ordinateur.|Access away from home turns on. Admin lets you turn it off, and unlink the computer.
ap.ratt.b|Rattacher|Link
ap.admin.t|Ouvrir Admin de PC du bureau ?|Open Admin on Study PC?
ap.admin.a|Admin change les réglages de l’ordinateur. Vous confirmez ici, puis l’ordinateur vous demandera sa propre clé.|Admin changes the computer’s settings. You confirm here, then the computer will ask for its own key.
ap.admin.b|Confirmer avec une passkey|Confirm with a passkey
ap.admin.n|Vous n’avez pas demandé à ouvrir Admin à l’instant ? Annulez.|You didn’t just ask to open Admin? Cancel.
ap.adminloc.t|Admin s’ouvre seulement chez vous|Admin opens only at home
ap.adminloc.a|Admin à distance est coupé sur PC du bureau. Le lien marche si vous êtes sur le même réseau. Pour l’ouvrir d’ailleurs, allumez-le dans Admin, Sécurité.|Remote Admin is off on Study PC. The link works if you are on the same network. To open it from elsewhere, turn it on in Admin, Security.
ap.adminloc.b|Ouvrir sur le réseau|Open on the network
ap.adminpk.t|Ajoutez d’abord une passkey|Add a passkey first
ap.adminpk.a|Elle protège l’ouverture d’Admin à distance. Elle s’ajoute en quelques secondes.|It protects opening Admin remotely. Adding one takes a few seconds.
ap.adminpk.b|Ajouter une passkey|Add a passkey
ap.lien.t|Camille vous ouvre Station 3D|Camille has given you access to 3D workstation
ap.lien.a|Voici ce que vous pourrez y faire, jusqu’au 31 janvier 2027.|Here is what you will be able to do, until 31 January 2027.
ap.lien.d1|Ouvrir le bureau|Open the desktop
ap.lien.d1a|Vous servir de l’ordinateur comme si vous étiez devant.|Use the computer as if you were in front of it.
ap.lien.d2|Rejoindre les partages|Join shares
ap.lien.d2a|Entrer sans code quand Camille partage son écran.|Come in without a code when Camille shares the screen.
ap.lien.b|Accepter|Accept
ap.lien.n|Pas maintenant|Not now
ap.lienmort.t|Ce lien ne sert plus|This link no longer works
ap.lienmort.a|Il a déjà été utilisé, ou Camille l’a annulé. Demandez-lui un nouveau lien.|It has already been used, or Camille has cancelled it. Ask for a new one.
es.s.accueil|Tour d’accueil|Welcome tour
es.s.ordi|Un ordinateur|One computer
es.s.ordiAdd|Un ordinateur : ajouter une personne|One computer: add a person
es.s.pers|Personnes|People
es.s.fam|Familles et équipes|Families and teams
es.s.famN|En créer une|Create one
es.s.eq|Équipe : membres|Team: members
es.s.eqG|Équipe : groupes|Team: groups
es.s.eqO|Équipe : ordinateurs|Team: computers
es.s.eqJ|Équipe : journal|Team: log
es.s.eqD|Équipe : déployer|Team: deploy
es.s.secu|Compte et sécurité|Account and security
es.s.sup|Supprimer le compte|Delete the account
es.n.ordi|Ordinateurs|Computers
es.n.pers|Personnes|People
es.n.fam|Familles et équipes|Families and teams
es.n.secu|Compte|Account
es.ordi.sous|Windows 11 Pro · en ligne|Windows 11 Pro · online
es.ordi.qui|Qui y a accès|Who has access
es.ordi.add|Ajouter une personne|Add a person
es.ordi.p1|Camille|Camille
es.ordi.p1d|Propriétaire : tout|Owner: everything
es.ordi.p2|Inès|Inès
es.ordi.p2d|Ouvrir le bureau, jusqu’au 31 janvier|Open the desktop, until 31 January
es.ordi.p3|Famille Martin|Martin family
es.ordi.p3d|Emprunter pour jouer · 4 personnes|Borrow to play · 4 people
es.ordi.p4|hugo@exemple.org|hugo@example.org
es.ordi.p4d|Invitation envoyée hier|Invitation sent yesterday
es.ordi.liens|Liens d’accès|Access links
es.ordi.liensA|Pour quelqu’un dont vous n’avez pas l’adresse. Chaque lien sert une seule fois.|For somebody whose address you don’t have. Each link works only once.
es.ordi.liensB|Créer un lien|Create a link
es.ordi.l1|Rejoindre vos partages · expire dans 6 jours|Join your shares · expires in 6 days
es.ordi.rev|Annuler le lien|Cancel the link
es.ordi.regl|Réglages|Settings
es.ordi.r1|Ouvrir à toute une famille ou une équipe|Open it to a whole family or team
es.ordi.r2|Le donner à une famille ou une équipe|Give it to a family or team
es.ordi.r3|Détacher de votre compte|Unlink from your account
es.add.t|Ajouter une personne|Add a person
es.add.mail|Son adresse e-mail|Their email address
es.add.ph|prenom@exemple.org|name@example.org
es.add.d|Ce qu’elle peut faire|What they can do
es.d1|Regarder|Watch
es.d1a|Voir l’écran, sans rien toucher. Votre fils vous montre sa partie.|See the screen without touching anything. Your son shows you his game.
es.d2|Rejoindre vos partages|Join your shares
es.d2a|Entrer sans code quand vous partagez.|Come in without a code when you share.
es.d3|Emprunter pour jouer|Borrow to play
es.d3a|Les jeux que vous avez permis. Votre neveu, le mercredi après-midi.|The games you allowed. Your nephew, on Wednesday afternoons.
es.d4|Ouvrir le bureau|Open the desktop
es.d4a|Se servir de tout l’ordinateur, fichiers compris.|Use the whole computer, files included.
es.d5|Administrer|Administer
es.d5a|Changer ses réglages dans Admin. Demande un compte protégé.|Change its settings in Admin. Requires a protected account.
es.add.f|Fin de l’accès, si vous voulez|End of access, if you like
es.add.fp|Sans fin|No end
es.add.b|Envoyer l’invitation|Send the invitation
es.add.n|Si la personne a déjà un compte, l’ordinateur apparaît tout de suite chez elle.|If the person already has an account, the computer shows up for them straight away.
es.add.e|Il manque la fin de l’adresse, après le @.|The end of the address is missing, after the @.
es.pers.t|Personnes|People
es.pers.a|Tous ceux à qui vous avez ouvert un ordinateur.|Everyone you have opened a computer to.
es.pers.1|PC du bureau : ouvrir le bureau|Study PC: open the desktop
es.pers.2|PC du bureau : emprunter pour jouer, avec Famille Martin|Study PC: borrow to play, with Martin family
es.pers.3|Station 3D : rejoindre vos partages|3D workstation: join your shares
es.pers.tout|Retirer tous ses accès|Remove all their access
es.fam.t|Familles et équipes|Families and teams
es.fam.a|Réunissez des personnes pour leur ouvrir vos ordinateurs en une fois.|Bring people together to open your computers to them in one go.
es.fam.k|Famille · 4 personnes · 1 ordinateur|Family · 4 people · 1 computer
es.fam.k2|Équipe · 6 personnes · 3 ordinateurs|Team · 6 people · 3 computers
es.fam.ro|Vous la gérez|You manage it
es.fam.rm|Vous en êtes membre|You are a member
es.fam.b|Créer une famille ou une équipe|Create a family or a team
es.famN.t|Pour qui est-ce ?|Who is it for?
es.famN.f|Une famille|A family
es.famN.fa|Chacun ouvre les ordinateurs de la maison. Vous gérez, les autres s’en servent.|Everyone opens the computers of the house. You manage, the others use them.
es.famN.e|Une équipe|A team
es.famN.ea|Des rôles, des groupes, un journal des accès, et l’installation de plusieurs postes à la fois.|Roles, groups, an access log, and installation on several machines at once.
es.famN.n|Nom|Name
es.famN.b|Créer|Create
es.eq.o|Membres;Groupes;Ordinateurs;Journal;Déployer|Members;Groups;Computers;Log;Deploy
es.eq.a|Vous êtes propriétaire|You are an owner
es.eq.inv|Inviter un membre|Invite a member
es.eq.m1|Propriétaire · compte protégé|Owner · protected account
es.eq.m2|Administrateur · compte protégé|Administrator · protected account
es.eq.m3|Membre · compte pas encore protégé|Member · account not protected yet
es.eq.roles|Un propriétaire peut tout faire. Un administrateur gère les membres et les ordinateurs. Un membre ouvre ceux qu’on lui a donnés.|An owner can do everything. An administrator manages members and computers. A member opens those they were given.
es.eq.changer|Changer de rôle|Change role
es.eq.g1|Image · Nadia, Camille, Inès, Hugo|Picture · Nadia, Camille, Inès, Hugo
es.eq.g1d|Ouvrent Poste de montage et Station 3D|Open Editing workstation and 3D workstation
es.eq.g2|Son · Camille, Sam|Sound · Camille, Sam
es.eq.g2d|Ouvrent Régie|Open Control room
es.eq.gb|Créer un groupe|Create a group
es.eq.ga|Un groupe réunit des membres qui ont les mêmes besoins. Ajoutez-y quelqu’un, et les ordinateurs du groupe s’ouvrent à lui.|A group brings together members with the same needs. Add somebody to it, and the group’s computers open to them.
es.eq.o1|Ouvert au groupe Image|Open to the Picture group
es.eq.o2|Ouvert au groupe Son|Open to the Sound group
es.eq.o3|Propriétaires et administrateurs seulement|Owners and administrators only
es.eq.donner|Donner l’accès|Give access
es.eq.j1|Nadia a ouvert Station 3D, 1 h 12|Nadia opened 3D workstation, 1 h 12
es.eq.j2|Camille a ajouté Hugo au groupe Image|Camille added Hugo to the Picture group
es.eq.j3|Sam a ouvert Régie, 34 min|Sam opened Control room, 34 min
es.eq.j4|Régie a été rattachée à l’équipe|Control room was linked to the team
es.dep.a|Pour installer plusieurs ordinateurs d’un coup. L’installateur reçoit un jeton, et chaque Station rejoint l’équipe toute seule.|To install several computers at once. The installer is given a token, and each Station joins the team by itself.
es.dep.b|Créer un jeton|Create a token
es.dep.h|Jeton créé. Copiez-le maintenant : il ne sera plus montré.|Token created. Copy it now: it won’t be shown again.
es.dep.cmd|Installation sans fenêtre, sous Windows|Installation without a window, on Windows
es.dep.l|Jetons|Tokens
es.dep.j1|Salle de montage · 4 sur 12 utilisés · expire le 15 janvier|Editing room · 4 of 12 used · expires on 15 January
es.dep.j2|Accueil · expiré|Front desk · expired
es.dep.rev|Annuler le jeton|Cancel the token
es.dep.copier|Copier|Copy
es.dep.n|Qui pourra ouvrir ces ordinateurs ?|Who will be able to open these computers?
es.dep.nv|Le groupe Image|The Picture group
es.secu.t|Compte et sécurité|Account and security
es.secu.vous|Vous|You
es.secu.mdp|Mot de passe|Password
es.secu.mdpD|Changé le 3 décembre|Changed on 3 December
es.secu.ch|Changer|Change
es.secu.pk|Passkeys|Passkeys
es.secu.pkD|iPhone de Camille · Portable|Camille’s iPhone · Laptop
es.secu.ap|Application de codes|Code app
es.secu.apD|Allumée · 8 codes de secours restants|On · 8 recovery codes left
es.secu.couper|Couper|Turn off
es.secu.apps|Appareils connectés|Connected devices
es.secu.appsA|Ils montrent vos ordinateurs. Un appareil qui ne sert pas pendant 90 jours est déconnecté.|They show your computers. A device that isn’t used for 90 days is disconnected.
es.secu.a1|Télé du salon|Living-room TV
es.secu.a1d|Utilisée il y a 25 min · connectée par un code|Used 25 min ago · connected with a code
es.secu.a2|Portable|Laptop
es.secu.a2d|Utilisé hier · connecté par l’app|Used yesterday · connected from the app
es.secu.dec|Déconnecter|Disconnect
es.secu.nav|Navigateurs|Browsers
es.secu.n1|Safari sur Mac|Safari on Mac
es.secu.n1d|Cette session|This session
es.secu.n2|Firefox sur Windows|Firefox on Windows
es.secu.n2d|Il y a 3 jours, réseau 198.51.100.7|3 days ago, network 198.51.100.7
es.secu.don|Vos données|Your data
es.secu.exp|Télécharger mes données|Download my data
es.secu.sup|Supprimer le compte…|Delete the account…
es.sup.t|Supprimer votre compte ?|Delete your account?
es.sup.a|Le compte, ses passkeys et ses sessions sont effacés tout de suite, sans retour possible. Les sauvegardes du relais les oublient sous 30 jours.|The account, its passkeys and its sessions are erased straight away and can’t be recovered. The relay’s backups forget them within 30 days.
es.sup.1|PC du bureau et Station 3D sont détachés. Les appareils ajoutés par code gardent leur accès.|Study PC and 3D workstation are unlinked. Devices added with a code keep their access.
es.sup.2|Inès et Famille Martin ne pourront plus les ouvrir.|Inès and Martin family will no longer be able to open them.
es.sup.3|Studio Méridien garde ses ordinateurs : Nadia en est aussi propriétaire.|Studio Meridien keeps its computers: Nadia is also an owner.
es.sup.b|Confirmer avec une passkey|Confirm with a passkey
es.sup.g|Garder mon compte|Keep my account
es.sup.x|Télécharger mes données d’abord|Download my data first
es.ac.1t|Votre ordinateur vous suit|Your computer goes with you
es.ac.1a|Connectez-vous une fois dans KyberNow Link : vos ordinateurs apparaissent sur la télé, le téléphone et le portable.|Sign in once in KyberNow Link: your computers show up on the TV, the phone and the laptop.
es.ac.2t|Protégez votre compte|Protect your account
es.ac.2a|Une passkey remplace le mot de passe par votre empreinte ou votre visage.|A passkey replaces the password with your fingerprint or your face.
es.ac.2b|Ajouter une passkey|Add a passkey
es.ac.3t|Rattachez votre ordinateur|Link your computer
es.ac.3a|Sur l’ordinateur, ouvrez Admin, puis Accès, et choisissez « Rattacher à votre compte ». Cette page avance toute seule.|On the computer, open Admin, then Access, and choose “Link to your account”. This page moves on by itself.
es.ac.3w|En attente de votre ordinateur|Waiting for your computer
es.ac.4t|Ouvrez-le à vos proches|Open it to the people close to you
es.ac.4a|Une famille ou une équipe réunit ceux qui s’en servent. Vous choisissez ce que chacun peut faire.|A family or a team brings together the people who use it. You choose what each of them can do.
es.ac.4b|Créer une famille ou une équipe|Create a family or a team
es.ac.passer|Passer|Skip
es.ac.suite|Suivant|Next
es.ac.fin|Voir vos ordinateurs|View your computers
es.ac.pas|Étape {n} sur 4|Step {n} of 4
ma.s.verif|Vérifier l’adresse|Verify the address
ma.s.mdp|Nouveau mot de passe|New password
ma.s.pris|Compte déjà créé|Account already exists
ma.s.secu|Sécurité modifiée|Security changed
ma.s.appareil|Nouvel appareil|New device
ma.s.ordi|Ordinateur ouvert|Computer opened to you
ma.s.equipe|Invitation d’équipe|Team invitation
ma.s.admin|Admin ouvert|Admin opened
ma.s.sup|Compte supprimé|Account deleted
ma.de|KyberNow Share|KyberNow Share
ma.a|à {m}|to {m}
ma.exp|ne-pas-repondre|no-reply
ma.bonjour|Bonjour Camille,|Hello Camille,
ma.verif.s|Votre code KyberNow : 730 264|Your KyberNow code: 730 264
ma.verif.t|Vérifiez votre adresse|Verify your address
ma.verif.p|Entrez ce code dans la page restée ouverte, ou cliquez sur le bouton. Les deux marchent pendant 24 h.|Enter this code in the page you left open, or click the button. Both work for 24 h.
ma.verif.b|Vérifier mon adresse|Verify my address
ma.verif.n|*Vous n’avez pas créé de compte ?* Ignorez cet e-mail : sans vérification, le compte ne sert à rien.|*You didn’t create an account?* Ignore this email: without verification, the account does nothing.
ma.verif.r|Vous recevez cet e-mail parce qu’un compte vient d’être créé avec cette adresse.|You are receiving this email because an account has just been created with this address.
ma.mdp.s|Choisir un nouveau mot de passe|Choose a new password
ma.mdp.t|Choisissez un nouveau mot de passe|Choose a new password
ma.mdp.p|Ce lien reste valable une heure et sert une seule fois.|This link stays valid for one hour and works only once.
ma.mdp.b|Choisir un mot de passe|Choose a password
ma.mdp.n|*Vous n’avez rien demandé ?* Ignorez cet e-mail, votre mot de passe ne change pas.|*You didn’t ask for this?* Ignore this email, your password doesn’t change.
ma.mdp.r|Vous recevez cet e-mail parce qu’un nouveau mot de passe a été demandé pour votre compte.|You are receiving this email because a new password was requested for your account.
ma.pris.s|Vous avez déjà un compte KyberNow|You already have a KyberNow account
ma.pris.t|Vous avez déjà un compte|You already have an account
ma.pris.p|Quelqu’un vient d’essayer d’en créer un avec cette adresse. Si c’était vous, connectez-vous.|Somebody has just tried to create one with this address. If it was you, sign in.
ma.pris.b|Se connecter à votre compte|Sign in to your account
ma.pris.l|Mot de passe oublié|Forgotten password
ma.pris.n|*Ce n’était pas vous ?* Rien n’a changé, ignorez cet e-mail.|*It wasn’t you?* Nothing has changed, ignore this email.
ma.pris.r|Vous recevez cet e-mail parce que cette adresse a servi pour une inscription.|You are receiving this email because this address was used to sign up.
ma.secu.s|Le mot de passe de votre compte a changé|Your account password has changed
ma.secu.t|Votre mot de passe a changé|Your password has changed
ma.secu.p|Les autres sessions de votre compte ont été fermées.|The other sessions of your account have been closed.
ma.secu.d|Quand;28 décembre 2026 à 14:32;Depuis Safari sur Mac|When;28 December 2026 at 14:32;From Safari on Mac
ma.secu.b|Voir la sécurité du compte|View account security
ma.secu.n|*Ce n’était pas vous ?* Choisissez tout de suite un autre mot de passe avec « Mot de passe oublié ».|*It wasn’t you?* Choose another password straight away with “Forgotten password”.
ma.secu.r|Vous recevez cet e-mail parce qu’il concerne la sécurité de votre compte.|You are receiving this email because it concerns the security of your account.
ma.appareil.s|Un nouvel appareil ouvre PC du bureau|A new device is opening Study PC
ma.appareil.t|Un nouvel appareil a ouvert PC du bureau|A new device has opened Study PC
ma.appareil.p|C’est la première fois que votre compte l’ouvre depuis cet appareil.|This is the first time your account has opened it from this device.
ma.appareil.d|Appareil;Télé du salon, Apple TV;28 décembre 2026 à 20:41|Device;Living-room TV, Apple TV;28 December 2026 at 20:41
ma.appareil.b|Voir vos appareils|View your devices
ma.appareil.n|*Ce n’était pas vous ?* Déconnectez cet appareil, puis changez votre mot de passe.|*It wasn’t you?* Disconnect this device, then change your password.
ma.appareil.r|Vous recevez cet e-mail parce que cet ordinateur est rattaché à votre compte.|You are receiving this email because this computer is linked to your account.
ma.ordi.s|Camille vous ouvre Station 3D|Camille has given you access to 3D workstation
ma.ordi.t|Camille vous ouvre Station 3D|Camille has given you access to 3D workstation
ma.ordi.h|Bonjour,|Hello,
ma.ordi.p|Créez votre compte avec cette adresse : l’ordinateur y sera dès qu’elle sera vérifiée.|Create your account with this address: the computer will be there as soon as it is verified.
ma.ordi.d|Vous pourrez;Ouvrir le bureau;Jusqu’au 31 janvier 2027|You will be able to;Open the desktop;Until 31 January 2027
ma.ordi.b|Créer mon compte|Create my account
ma.ordi.n|*Vous ne connaissez pas Camille ?* Ignorez cet e-mail : rien ne vous est ouvert sans compte.|*You don’t know Camille?* Ignore this email: nothing is opened to you without an account.
ma.ordi.r|Vous recevez cet e-mail parce que camille@exemple.org a entré votre adresse.|You are receiving this email because camille@example.org entered your address.
ma.equipe.s|Camille vous invite dans Studio Méridien|Camille is inviting you to Studio Meridien
ma.equipe.t|Camille vous invite dans Studio Méridien|Camille is inviting you to Studio Meridien
ma.equipe.p|Vous serez membre de l’équipe après avoir accepté.|You will be a member of the team once you have accepted.
ma.equipe.d|Rôle;Membre;Ouvre les ordinateurs que l’équipe vous donne|Role;Member;Opens the computers the team gives you
ma.equipe.b|Voir l’invitation|View the invitation
ma.equipe.n|*Vous ne vous y attendiez pas ?* Refusez l’invitation, ou ignorez cet e-mail.|*You weren’t expecting this?* Decline the invitation, or ignore this email.
ma.equipe.r|Vous recevez cet e-mail parce que camille@exemple.org vous a invité.|You are receiving this email because camille@example.org invited you.
ma.admin.s|Admin de PC du bureau ouvert à distance|Admin on Study PC opened remotely
ma.admin.t|Admin a été ouvert à distance|Admin was opened remotely
ma.admin.p|Quelqu’un qui a le droit Administrer vient d’ouvrir les réglages de votre ordinateur.|Somebody with the Administer right has just opened your computer’s settings.
ma.admin.d|Ordinateur;PC du bureau, par Camille;28 décembre 2026 à 14:32|Computer;Study PC, by Camille;28 December 2026 at 14:32
ma.admin.b|Voir l’ordinateur|View the computer
ma.admin.n|*Ce n’est pas normal ?* Coupez « Admin à distance » dans Admin, Sécurité, sur l’ordinateur.|*That isn’t right?* Turn off “Remote Admin” in Admin, Security, on the computer.
ma.admin.r|Vous recevez cet e-mail parce que vous êtes propriétaire de cet ordinateur.|You are receiving this email because you own this computer.
ma.sup.s|Votre compte KyberNow est supprimé|Your KyberNow account has been deleted
ma.sup.t|Votre compte est supprimé|Your account has been deleted
ma.sup.p|Ses passkeys, ses sessions et ses appareils ont été effacés avec lui. Les sauvegardes du relais l’oublient sous 30 jours. KyberNow marche toujours sans compte.|Its passkeys, sessions and devices were erased with it. The relay’s backups forget it within 30 days. KyberNow still works without an account.
ma.sup.r|C’est le dernier e-mail que vous recevrez de ce relais.|This is the last email you will receive from this relay.
ma.conf|Confidentialité|Privacy
pa.s.gest|Entrée du gestionnaire|Manager’s entrance
pa.s.gestE|Gestionnaire : refusé|Manager: refused
pa.s.introuv|Page introuvable|Page not found
pa.s.horsl|Ordinateur éteint|Computer off
pa.s.muet|Ordinateur muet|Computer not answering
pa.s.sanscpt|Relais sans comptes|Relay without accounts
pa.s.conf|Confidentialité|Privacy
pa.s.journal|Journal reçu|Log received
pa.s.journalE|Journal expiré|Log expired
pa.gest.t|Votre relais|Your relay
pa.gest.a|Cette entrée est réservée à la personne qui l’héberge. Le mot de passe se trouve dans son fichier .env.|This entrance is for the person who hosts it. The password is in its .env file.
pa.gest.c|Mot de passe du gestionnaire|Manager’s password
pa.gest.b|Ouvrir la gestion|Open the management page
pa.gest.e|Ce n’est pas le bon mot de passe.|That isn’t the right password.
pa.gest.n|Vous cherchez vos ordinateurs ?|Looking for your computers?
pa.introuv.t|Cette page n’existe pas|This page doesn’t exist
pa.introuv.a|Le lien est peut-être incomplet. Pour rejoindre quelqu’un, demandez-lui son code à six chiffres.|The link may be incomplete. To join somebody, ask them for their six-digit code.
pa.introuv.b|Entrer un code|Enter a code
pa.horsl.t|Cet ordinateur est éteint|This computer is off
pa.horsl.a|Il est éteint ou en veille. Le code marchera dès qu’il sera rallumé.|It is off or asleep. The code will work as soon as it is turned back on.
pa.horsl.b|Réessayer|Try again
pa.horsl.l|Entrer un autre code|Enter another code
pa.muet.t|L’ordinateur ne répond pas|The computer isn’t answering
pa.muet.a|Il est relié au relais, mais il met trop de temps à répondre. Réessayez dans un instant.|It is linked to the relay, but it is taking too long to answer. Try again in a moment.
pa.sanscpt.t|Ce relais n’a pas de comptes|This relay has no accounts
pa.sanscpt.a|Il fait quand même passer les partages et vos connexions hors de chez vous. Ajoutez vos appareils avec un code, depuis Admin.|It still carries shares and your connections away from home. Add your devices with a code, from Admin.
pa.sanscpt.b|Revenir à KyberNow Link|Go back to KyberNow Link
pa.sanscpt.n|Vous l’hébergez ? Les comptes s’allument dans le fichier .env, avec RELAY_ACCOUNTS=on.|Do you host it? Accounts are turned on in the .env file, with RELAY_ACCOUNTS=on.
pa.conf.t|Ce que ce relais voit et garde|What this relay sees and keeps
pa.conf.d|Tenu par Studio Méridien · mis à jour le 18 décembre 2026|Run by Studio Meridien · updated on 18 December 2026
pa.conf.h1|Ce qui passe|What passes through
pa.conf.p1|L’image, le son et vos commandes traversent le relais chiffrés. Dans les apps KyberNow Link, il ne peut pas les lire. Dans un navigateur non plus, si la Station et le relais sont à jour.|The picture, the sound and your input cross the relay encrypted. In the KyberNow Link apps, it can’t read them. Nor can it in a browser, if the Station and the relay are up to date.
pa.conf.h2|Ce qu’il voit|What it sees
pa.conf.p2|Les adresses IP des deux appareils, l’heure, la quantité de données et les codes de partage.|The IP addresses of both devices, the time, the amount of data and the sharing codes.
pa.conf.h3|Ce qu’il garde|What it keeps
pa.conf.l|Adresses IP dans les journaux;7 jours|IP addresses in the logs;7 days
pa.conf.l2|Votre compte, vos droits et vos réglages;Jusqu’à sa suppression|Your account, your rights and your settings;Until it is deleted
pa.conf.l3|Journal des accès;30 jours|Access log;30 days
pa.conf.l4|Codes de partage;Jusqu’à la fin du partage|Sharing codes;Until the share ends
pa.conf.h4|Vos droits|Your rights
pa.conf.p4|Vous pouvez télécharger vos données ou supprimer votre compte à tout moment, depuis « Compte et sécurité ». Pour une question, écrivez à relais@exemple.org.|You can download your data or delete your account at any time, from “Account and security”. For any question, write to relay@example.org.
pa.journal.t|Le journal de Télé du salon|The log from Living-room TV
pa.journal.a|Il a été déchiffré ici, dans votre navigateur. Le relais n’a pas pu le lire.|It was decrypted here, in your browser. The relay couldn’t read it.
pa.journal.f|kybernow-journal.txt · 184 Ko|kybernow-journal.txt · 184 KB
pa.journal.b|Enregistrer|Save
pa.journal.p|Envoyer à quelqu’un|Send to somebody
pa.journal.n|Ce lien sert une seule fois : enregistrez le journal avant de fermer la page.|This link works only once: save the log before you close the page.
pa.journalE.t|Ce journal n’est plus là|This log is no longer here
pa.journalE.a|Il a déjà été ouvert, ou plus d’une heure a passé. Envoyez-en un nouveau depuis la télé, dans Réglages, Journal.|It has already been opened, or more than an hour has passed. Send a new one from the TV, in Settings, Log.
pa.journalE.b|Découvrir KyberNow|Discover KyberNow
gu.accueil|Accueil du guide|Guide home
gu.article|Un article|An article
gu.faq|Questions fréquentes|Frequently asked questions
gu.dl|Télécharger|Download
gu.tech|Technologie|Technology
gu.share|Share|Share
gu.n.jouer|Jouer|Play
gu.n.trav|Travailler|Work
gu.n.share|Partager|Share
gu.n.tech|Technologie|Technology
gu.n.guide|Guide|Guide
gu.n.dl|Télécharger|Download
gu.n.menu|Ouvrir le menu|Open the menu
gu.n.ferme|Fermer le menu|Close the menu
gu.min|{n} min|{n} min
gu.a.t|Le guide de KyberNow|The KyberNow guide
gu.a.a|De l’installation à la première session, dans l’ordre des écrans.|From installation to the first session, in the order of the screens.
gu.a.ch|Chercher dans le guide|Search the guide
gu.a.ex|Apple TV, code, PS5, HDR…|Apple TV, code, PS5, HDR…
gu.a.rien|Aucun article ne correspond. Essayez un autre mot, ou posez la question sur Discord.|No article matches. Try another word, or ask on Discord.
gu.a.p1|Jouer sur la télé|Play on the TV
gu.a.p1l|Installer la Station sur le PC;Installer Link sur la télé;Comparer le code|Install the Station on the PC;Install Link on the TV;Compare the code
gu.a.p2|Travailler à distance|Work remotely
gu.a.p2l|Installer la Station au bureau;Allumer l’accès hors de chez vous;Ouvrir Link sur votre portable|Install the Station at the office;Turn on access away from home;Open Link on your laptop
gu.a.p3|Équiper une équipe|Equip a team
gu.a.p3l|Créer l’équipe et ses groupes;Installer les Stations avec un jeton;Ouvrir les ordinateurs par groupe|Create the team and its groups;Install the Stations with a token;Open the computers by group
gu.a.com|Commencer|Get started
gu.a.tous|Tous les articles|All articles
gu.a.aide|Vous ne trouvez pas ?|Can’t find it?
gu.a.aideA|Les questions fréquentes répondent aux pannes les plus courantes. Sur Discord, on vous répond en français et en anglais.|The frequently asked questions cover the most common problems. On Discord, we answer in French and in English.
gu.a.disc|Rejoindre le Discord|Join the Discord
gu.c1|Commencer|Get started
gu.c1l|Ce qu’il vous faut pour commencer:3|What you need to get started:3
gu.c2|Installer la Station|Install the Station
gu.c2l|Sur Windows:5;Sur Mac:5;Sur Linux:5|On Windows:5;On Mac:5;On Linux:5
gu.c3|Connecter un appareil|Connect a device
gu.c3l|Connecter un appareil à votre ordinateur:3;Apple TV:3;iPhone et iPad:2;Android:5;Mac:2;PC Windows:2;Linux et Steam Deck:10;Téléviseur LG:15;Raspberry Pi:10;Dans un navigateur:2|Connect a device to your computer:3;Apple TV:3;iPhone and iPad:2;Android:5;Mac:2;Windows PC:2;Linux and Steam Deck:10;LG TV:15;Raspberry Pi:10;In a browser:2
gu.c4|Pendant la session|During the session
gu.c4l|Clavier, souris et raccourcis:6;Profils, format vidéo, débit et HDR:7;Plusieurs écrans et plusieurs ordinateurs:4;Stylet, micro, caméra et enregistrement:6|Keyboard, mouse and shortcuts:6;Profiles, video format, bitrate and HDR:7;Several displays and several computers:4;Pen, microphone, camera and recording:6
gu.c5|Consoles|Consoles
gu.c5l|Jouer à votre PS5 ou PS4:5|Play your PS5 or PS4:5
gu.c6|Partager|Share
gu.c6l|Partager votre écran:4;Prêter votre ordinateur:6|Share your screen:4;Lend your computer:6
gu.c7|Comptes et équipes|Accounts and teams
gu.c7l|Votre compte KyberNow:10;Familles et équipes:15|Your KyberNow account:10;Families and teams:15
gu.c8|Hors de chez vous|Away from home
gu.c8l|Retrouver votre ordinateur hors de chez vous:5;Installer votre propre relais:45|Find your computer away from home:5;Install your own relay:45
gu.c9|Entretien|Upkeep
gu.c9l|Mettre à jour KyberNow:5;Désinstaller KyberNow:5|Update KyberNow:5;Uninstall KyberNow:5
gu.r.t|Retrouver votre ordinateur hors de chez vous|Find your computer away from home
gu.r.a|À l’hôtel, au bureau ou en vacances, vos appareils retrouvent l’ordinateur par le relais de KyberNow. Il n’y a rien à régler sur votre box.|At a hotel, at the office or on holiday, your devices find the computer through the KyberNow relay. There is nothing to set up on your router.
gu.r.m|Relu le 28 décembre 2026 · version 0.90|Reviewed on 28 December 2026 · version 0.90
gu.r.som|Dans cet article|In this article
gu.r.1|Avant de commencer|Before you start
gu.r.1a|L’ordinateur reste allumé et relié à internet, avec KyberNow Station.;Pour jouer, votre box doit envoyer assez vite. Comptez 20 Mbit/s en montée pour une bonne image en 1080p.|The computer stays on and connected to the internet, with KyberNow Station.;To play, your router must send fast enough. Allow 20 Mbit/s of upload for a good picture in 1080p.
gu.r.2|Allumer l’accès|Turn on access
gu.r.2a|Ajoutez d’abord l’appareil chez vous, sur le réseau de la maison.;Dans Admin, ouvrez Réseau, puis allumez « Accès hors de chez vous ».;Attendez « Relais joint ». L’ordinateur a trouvé le relais.;Ailleurs, ouvrez KyberNow Link comme d’habitude.|First add the device at home, on your home network.;In Admin, open Network, then turn on “Access away from home”.;Wait for “Relay reached”. The computer has found the relay.;Elsewhere, open KyberNow Link as usual.
gu.r.f1|Admin, Réseau. L’accès est coupé au départ.|Admin, Network. Access is off to begin with.
gu.r.3|Avec un compte|With an account
gu.r.3a|C’est le plus simple si vous avez plusieurs appareils. Rattachez l’ordinateur à votre compte KyberNow : il apparaît sur chaque appareil connecté au même compte, et l’accès hors de chez vous s’allume tout seul.|This is the simplest way if you have several devices. Link the computer to your KyberNow account: it shows up on every device connected to the same account, and access away from home turns on by itself.
gu.r.4|Ajouter un appareil de loin|Add a device from afar
gu.r.4a|Préparez une invitation dans Admin, avant de partir. Elle donne un code et un mot de passe à entrer dans KyberNow Link, et s’arrête à la date que vous choisissez.|Prepare an invitation in Admin before you leave. It gives a code and a password to enter in KyberNow Link, and ends on the date you choose.
gu.r.5|Ce qui change en route|What changes along the way
gu.r.5a|Le relais ajoute un détour, de 5 à 20 ms en France selon la distance. Le profil Max est prévu pour la maison : prenez Auto, Jeu ou Bureau.|The relay adds a detour, from 5 to 20 ms in France depending on the distance. The Max profile is meant for home: choose Auto, Game or Desktop.
gu.r.5b|Sur un forfait mobile, une heure à 20 Mbit/s consomme environ 9 Go.|On a mobile plan, one hour at 20 Mbit/s uses about 9 GB.
gu.r.f2|Une bonne connexion mobile suffit pour jouer dans le train.|A good mobile connection is enough to play on the train.
gu.r.f2alt|Dans un train, une femme joue sur son téléphone fixé à une manette.|On a train, a woman plays on her phone, attached to a controller.
gu.r.6|Ce que voit le relais|What the relay sees
gu.r.6a|L’image, le son et vos frappes le traversent chiffrés, et il ne peut pas les lire. Il voit les adresses IP, l’heure et la quantité de données.|The picture, the sound and your keystrokes cross it encrypted, and it can’t read them. It sees the IP addresses, the time and the amount of data.
gu.r.bon|N’ouvrez pas les ports de KyberNow sur votre box. Le relais n’en a pas besoin, et votre ordinateur reste invisible sur internet.|Don’t open KyberNow’s ports on your router. The relay doesn’t need them, and your computer stays invisible on the internet.
gu.r.bonT|Bon à savoir|Good to know
gu.r.7|Si ça ne marche pas|If it doesn’t work
gu.r.7a|« L’accès est coupé dans Admin »;Allumez « Accès hors de chez vous » dans Admin, Réseau.|“Access is off in Admin”;Turn on “Access away from home” in Admin, Network.
gu.r.7b|« L’ordinateur est éteint ou en veille »;Allumez-le, ou réglez Windows pour qu’il ne se mette pas en veille quand vous partez.|“The computer is off or asleep”;Turn it on, or set Windows not to sleep when you leave.
gu.r.7c|L’image saccade;Passez au profil Jeu, ou baissez le débit. À la maison, un câble entre l’ordinateur et la box aide aussi.|The picture stutters;Switch to the Game profile, or lower the bitrate. At home, a cable between the computer and the router helps too.
gu.r.util|Cet article vous a aidé ?|Did this article help you?
gu.r.oui|Oui|Yes
gu.r.non|Pas vraiment|Not really
gu.r.merci|Merci, c’est noté.|Thank you, noted.
gu.r.merciN|Dites-nous ce qui manque sur Discord.|Tell us what is missing on Discord.
gu.r.suite|À lire ensuite|Read next
gu.f.a|Le prix, la sécurité, les appareils et les pannes les plus courantes.|Price, security, devices and the most common problems.
gu.f.g|Découvrir;Compte et sécurité;Dépannage|Discover;Account and security;Troubleshooting
gu.f.1q|KyberNow est-il vraiment gratuit ?|Is KyberNow really free?
gu.f.1r|Oui. C’est un logiciel libre, sous licence AGPL-3.0, développé par Les Lignes Claires. Il n’y a ni abonnement ni publicité. Le relais public et les comptes sont gratuits aussi.|Yes. It is free software, under the AGPL-3.0 licence, developed by Les Lignes Claires. There is no subscription and no advertising. The public relay and the accounts are free too.
gu.f.2q|Pourquoi KyberNow est-il en bêta ?|Why is KyberNow in beta?
gu.f.2r|Il n’a pas encore atteint la version 1.0. Nous l’utilisons tous les jours, mais des réglages ou des écrans peuvent changer d’une version à l’autre.|It hasn’t reached version 1.0 yet. We use it every day, but settings or screens may change from one version to the next.
gu.f.3q|Est-ce du cloud gaming ?|Is this cloud gaming?
gu.f.3r|Non. Le cloud gaming vous loue un ordinateur. KyberNow se sert du vôtre, avec vos jeux et vos logiciels déjà installés. Chez vous, l’image va directement de l’ordinateur à l’appareil.|No. Cloud gaming rents you a computer. KyberNow uses yours, with your games and software already installed. At home, the picture goes straight from the computer to the device.
gu.f.4q|Faut-il un compte ?|Do I need an account?
gu.f.4r|Non. Chez vous, un code à six chiffres suffit. Le compte sert à retrouver vos ordinateurs sur tous vos appareils et à les ouvrir à d’autres personnes.|No. At home, a six-digit code is enough. The account is for finding your computers on all your devices and opening them to other people.
gu.f.5q|Quelqu’un peut-il voir mon écran ?|Can somebody see my screen?
gu.f.5r|Seulement les appareils et les personnes que vous avez acceptés. L’image, le son et vos frappes sont chiffrés entre l’ordinateur et l’app.|Only the devices and people you have accepted. The picture, the sound and your keystrokes are encrypted between the computer and the app.
gu.f.6q|Mon appareil ne trouve pas l’ordinateur|My device can’t find the computer
gu.f.6r|Vérifiez qu’ils sont sur le même réseau : un Wi-Fi « invité » les sépare souvent. Sinon, dans Admin, ouvrez Accès, « Ajouter un appareil », et scannez le QR code.|Check that they are on the same network: a “guest” Wi-Fi often separates them. Otherwise, in Admin, open Access, “Add a device”, and scan the QR code.
gu.f.7q|L’image est floue ou saccade|The picture is blurred or stutters
gu.f.7r|Reliez l’ordinateur à la box par un câble. Si cela continue, lancez le test du profil Auto dans les réglages de l’ordinateur : il mesure votre réseau et choisit le débit.|Connect the computer to the router with a cable. If it goes on, run the Auto profile test in the computer’s settings: it measures your network and chooses the bitrate.
gu.f.8q|Les écrans de l’ordinateur restent noirs|The computer’s displays stay black
gu.f.8r|Dans Admin, ouvrez Dépannage, puis « Rallumer les écrans ».|In Admin, open Troubleshooting, then “Turn the displays back on”.
gu.d.t|Télécharger KyberNow|Download KyberNow
gu.d.a|La Station s’installe sur l’ordinateur à retrouver, Link sur les écrans où vous voulez l’utiliser.|The Station goes on the computer you want to reach, Link on the screens where you want to use it.
gu.d.vu|Vous êtes sur {n}|You are on {n}
gu.d.win|Windows|Windows
gu.d.mac|Mac|Mac
gu.d.linux|Linux|Linux
gu.d.ios|iPhone|iPhone
gu.d.android|Android|Android
gu.d.win.t|KyberNow Station pour Windows|KyberNow Station for Windows
gu.d.win.a|Installez-la d’abord ici, si c’est l’ordinateur que vous voulez retrouver ailleurs.|Install it here first, if this is the computer you want to use from elsewhere.
gu.d.win.b|Télécharger pour Windows|Download for Windows
gu.d.win.f|KyberNow-Station-Setup.exe · Windows 10 ou 11|KyberNow-Station-Setup.exe · Windows 10 or 11
gu.d.win.l|Cet ordinateur servira d’écran ? Prenez Link pour Windows|Will this computer be a screen? Get Link for Windows
gu.d.mac.t|KyberNow Station pour Mac|KyberNow Station for Mac
gu.d.mac.b|Télécharger pour Mac|Download for Mac
gu.d.mac.f|KyberNow-Station-Mac.dmg · puce Apple, macOS 15 ou plus récent|KyberNow-Station-Mac.dmg · Apple silicon, macOS 15 or later
gu.d.mac.l|Ce Mac servira d’écran ? Prenez Link pour Mac|Will this Mac be a screen? Get Link for Mac
gu.d.linux.t|KyberNow Station pour Linux|KyberNow Station for Linux
gu.d.linux.b|Télécharger le paquet .deb|Download the .deb package
gu.d.linux.f|Debian, Ubuntu et leurs dérivées · GNOME ou KDE, sous Wayland|Debian, Ubuntu and derivatives · GNOME or KDE, on Wayland
gu.d.linux.l|Il vous faut le paquet .rpm, ou Link en Flatpak ?|Do you need the .rpm package, or Link as a Flatpak?
gu.d.ios.t|KyberNow Link pour iPhone et iPad|KyberNow Link for iPhone and iPad
gu.d.ios.a|L’app qui affiche votre ordinateur sur cet iPhone. La Station, elle, s’installe sur l’ordinateur.|The app that shows your computer on this iPhone. The Station goes on the computer.
gu.d.ios.b|Installer sur cet iPhone|Install on this iPhone
gu.d.ios.f|iOS et iPadOS 18 ou plus récents|iOS and iPadOS 18 or later
gu.d.ios.l|M’envoyer le lien de la Station pour plus tard|Send me the Station link for later
gu.d.android.t|KyberNow Link pour Android|KyberNow Link for Android
gu.d.android.a|L’app qui affiche votre ordinateur sur ce téléphone. La Station, elle, s’installe sur l’ordinateur.|The app that shows your computer on this phone. The Station goes on the computer.
gu.d.android.b|Installer sur ce téléphone|Install on this phone
gu.d.android.f|Android 10 ou plus récent · téléphone, tablette et Android TV|Android 10 or later · phone, tablet and Android TV
gu.d.tout|Tous les téléchargements|All downloads
gu.d.st|Sur l’ordinateur à retrouver|On the computer you want to reach
gu.d.li|Sur vos écrans|On your screens
gu.d.s1|Windows;10 ou 11, avec toute carte graphique récente;.exe|Windows;10 or 11, with any recent graphics card;.exe
gu.d.s2|Mac;Puce Apple, macOS 15 ou plus récent;.dmg|Mac;Apple silicon, macOS 15 or later;.dmg
gu.d.s3|Linux;GNOME ou KDE, x86_64 et arm64;.deb  .rpm|Linux;GNOME or KDE, x86_64 and arm64;.deb  .rpm
gu.d.l1|iPhone et iPad;iOS et iPadOS 18;App Store|iPhone and iPad;iOS and iPadOS 18;App Store
gu.d.l2|Apple TV;Apple TV 4K de 2021 ou plus récente;App Store|Apple TV;Apple TV 4K from 2021 or later;App Store
gu.d.l3|Android et Android TV;Android 10 ou plus récent;.apk|Android and Android TV;Android 10 or later;.apk
gu.d.l4|Mac;Puce Apple, macOS 14 ou plus récent;.dmg|Mac;Apple silicon, macOS 14 or later;.dmg
gu.d.l5|Windows;10 22H2 ou 11, x64 et ARM64;.exe|Windows;10 22H2 or 11, x64 and ARM64;.exe
gu.d.l6|Linux et Steam Deck;x86_64 et ARM;Flatpak|Linux and Steam Deck;x86_64 and ARM;Flatpak
gu.d.l7|Téléviseur LG;webOS 5 ou plus récent;Guide|LG TV;webOS 5 or later;Guide
gu.d.l8|Raspberry Pi;Pi 3, 4, 5, 400 et 500;Image|Raspberry Pi;Pi 3, 4, 5, 400 and 500;Image
gu.d.nav|Rien à installer dans un navigateur : Admin propose « Ouvrir dans le navigateur ».|Nothing to install in a browser: Admin offers “Open in the browser”.
gu.d.sur|Chaque fichier est signé, et son empreinte est publiée avec la version.|Every file is signed, and its fingerprint is published with the version.
gu.d.emp|Voir les empreintes SHA-256|View the SHA-256 fingerprints
gu.d.notes|Notes de version|Release notes
gu.d.ap|Ensuite|What next
gu.d.ap1|Ouvrez Link sur un appareil;Votre ordinateur apparaît tout seul, sur le même réseau.|Open Link on a device;Your computer shows up by itself, on the same network.
gu.d.ap2|Comparez le code;Il s’affiche sur l’appareil et dans Admin. Une seule fois par appareil.|Compare the code;It shows on the device and in Admin. Once per device.
gu.d.ap3|C’est prêt;Un clic sur l’ordinateur, et vous y êtes.|You are ready;One click on the computer, and you are there.
gu.t.t|Comment fonctionne KyberNow|How KyberNow works
gu.t.a|Le trajet d’une image, le transport, et une comparaison avec Sunshine et Moonlight. Chaque mesure est donnée avec sa date et son matériel.|The journey of a picture, the transport, and a comparison with Sunshine and Moonlight. Each measurement is given with its date and hardware.
gu.t.1|Le trajet d’une image|The journey of a picture
gu.t.1a|De la capture sur le PC à l’affichage sur l’autre écran, une image met 9,4 ms : moins d’un centième de seconde.|From capture on the PC to display on the other screen, a picture takes 9.4 ms: less than a hundredth of a second.
gu.t.e|Compression;Envoi;Réseau;Décompression;Affichage|Compression;Sending;Network;Decompression;Display
gu.t.ed|par la carte graphique;en paquets chiffrés;sur le réseau local;par l’appareil;dès qu’elle est prête|by the graphics card;in encrypted packets;on the local network;by the device;as soon as it is ready
gu.t.ev|5,19;0,12;0,66;2,50;0,62|5.19;0.12;0.66;2.50;0.62
gu.t.mes|Mesuré le 19 octobre 2026 avec le moteur Kyber 0.29 et son propre client, d’un PC avec une RTX 3080 Ti (4K, H.264) vers un MacBook Pro M4 Max, sur un réseau local. Médianes sur 3 263 images ; le total, 9,36 ms, est la médiane du trajet complet. 95 % des images ont mis moins de 17,4 ms.|Measured on 19 October 2026 with the Kyber 0.29 engine and its own client, from a PC with an RTX 3080 Ti (4K, H.264) to a MacBook Pro M4 Max, on a local network. Medians over 3,263 pictures; the total, 9.36 ms, is the median of the whole journey. 95% of pictures took less than 17.4 ms.
gu.t.2|Quatre canaux sur la même connexion|Four channels on the same connection
gu.t.2a|KyberNow envoie tout par QUIC, le protocole du web récent. L’image, le son, vos commandes et le pointeur ont chacun leur canal : un paquet d’image perdu ne retarde pas votre clavier.|KyberNow sends everything over QUIC, the protocol of the modern web. The picture, the sound, your input and the pointer each have their own channel: a lost picture packet doesn’t delay your keyboard.
gu.t.can|Image;Son;Commandes;Pointeur|Picture;Sound;Input;Pointer
gu.t.perdu|Un paquet perdu|A lost packet
gu.t.2b|Tout est chiffré par TLS 1.3, même chez vous. Si le réseau coupe, l’app essaie de se reconnecter dix fois, et l’ordinateur garde votre session 20 secondes.|Everything is encrypted with TLS 1.3, even at home. If the network drops, the app tries to reconnect ten times, and the computer keeps your session for 20 seconds.
gu.t.3|KyberNow, Sunshine et Moonlight|KyberNow, Sunshine and Moonlight
gu.t.3a|Sunshine et Moonlight ont ouvert le jeu à distance à tout le monde, et restent d’excellents logiciels. Voici ce qui les distingue de KyberNow.|Sunshine and Moonlight opened remote play to everyone, and remain excellent software. Here is how they differ from KyberNow.
gu.t.c1|Transport;QUIC (RFC 9000);GameStream, de NVIDIA|Transport;QUIC (RFC 9000);GameStream, by NVIDIA
gu.t.c2|Chiffrement de l’image;Toujours;En option|Picture encryption;Always;Optional
gu.t.c3|Écran à la taille de l’appareil;Inclus;À ajouter|Display at the device’s size;Included;To be added
gu.t.c4|Hors de chez soi;Relais inclus;Ports à ouvrir, ou VPN|Away from home;Relay included;Ports to open, or VPN
gu.t.c5|Invités;Jusqu’à quatre, avec un code;Une session à la fois|Guests;Up to four, with a code;One session at a time
gu.t.c6|Dans un navigateur;Oui;Pas de client officiel|In a browser;Yes;No official client
gu.t.cn|Comparaison de novembre 2026, logiciels dans leurs réglages de départ. Une erreur ? Dites-le-nous sur Discord.|Comparison from November 2026, software in its default settings. A mistake? Tell us on Discord.
gu.t.4|Le moteur Kyber|The Kyber engine
gu.t.4a|KyberNow repose sur Kyber, un moteur libre conçu par des développeurs de VLC. Il capture, compresse et transporte l’image et le son. KyberNow y ajoute l’installation, les réglages, le partage et les apps de vos appareils. KyberNow n’est ni édité ni approuvé par l’équipe de Kyber.|KyberNow is built on Kyber, an open-source engine designed by VLC developers. It captures, compresses and carries the picture and the sound. KyberNow adds the installation, the settings, sharing and the apps for your devices. KyberNow is neither published nor endorsed by the Kyber team.
gu.t.src|Voir le code source|View the source code
gu.s.t|Invitez quelqu’un sur votre ordinateur|Invite somebody onto your computer
gu.s.a|Un ami joue avec vous, un collègue suit votre écran, un proche emprunte votre PC quand vous êtes sorti. Ils entrent avec un code, sans compte.|A friend plays with you, a colleague follows your screen, someone close to you borrows your PC while you are out. They come in with a code, no account needed.
gu.s.b|Rejoindre avec un code|Join with a code
gu.s.1|Jusqu’à quatre invités|Up to four guests
gu.s.1a|Chacun arrive en spectateur : il voit et entend, sans rien toucher. Vous lui donnez une manette, ou le clavier et la souris, et vous les reprenez quand vous voulez.|Everyone arrives as a viewer: they see and hear, without touching anything. You give them a controller, or the keyboard and mouse, and take them back whenever you like.
gu.s.r|Spectateur;Il voit et entend.|Viewer;They see and hear.
gu.s.r2|Manettes;Sa manette devient la suivante, comme s’il était assis à côté de vous.|Controllers;Their controller becomes the next one, as if they were sitting next to you.
gu.s.r3|Clavier et souris;Il peut écrire et déplacer le pointeur. Le presse-papiers reste chez vous.|Keyboard and mouse;They can type and move the pointer. The clipboard stays with you.
gu.s.2|Prêtez-le quand vous ne vous en servez pas|Lend it when you aren’t using it
gu.s.2a|Vous choisissez les jeux et les logiciels permis. Votre ami ne voit ni votre bureau ni vos fenêtres. Prêtez quand même à des personnes de confiance : un jeu peut lire vos fichiers.|You choose which games and software are allowed. Your friend sees neither your desktop nor your windows. Still, lend only to people you trust: a game can read your files.
gu.s.m1|Avec un code;Pour une séance de 1, 2 ou 4 heures.|With a code;For a session of 1, 2 or 4 hours.
gu.s.m2|Avec un compte d’ami;Il emprunte quand l’ordinateur est libre.|With a friend account;They borrow when the computer is free.
gu.s.m3|Sur un créneau;Le mercredi après-midi, sans vous demander.|On a time slot;On Wednesday afternoons, without asking you.
gu.s.3|En famille ou en équipe|As a family or a team
gu.s.3a|Réunissez des personnes dans une famille ou une équipe, et ouvrez-leur vos ordinateurs en une fois. Au travail, la station de calcul reste à l’atelier et chacun s’y connecte à son tour.|Bring people together in a family or a team, and open your computers to them in one go. At work, the workstation stays in the studio and everyone connects to it in turn.
gu.s.4|Lire les articles sur le partage et le prêt|Read the articles on sharing and lending
`;
const F='\u202f',I='\u00a0',fr={},en={};
const u=s=>s.replace(/(\d|\}) (?=(min|h|s|ms|Hz|Mbit\/s|Go|GB|Ko|KB|jours|days|%)(?![a-zà-ÿ]))/g,'$1'+I).replace(/h (\d\d)\b/g,'h'+I+'$1').replace(/(\d) × (\d)/g,'$1'+I+'×'+I+'$2');
const typo=s=>s.replace(/ ([;!?])/g,F+'$1').replace(/ :/g,I+':').replace(/« /g,'«'+F).replace(/ »/g,F+'»');
for(const l of X.trim().split('\n')){const[k,f,e]=l.split('|');if(e===undefined)console.error('portail',l);fr[k]=u(typo(f)).replace(/'/g,'’');en[k]=u(e).replace(/'/g,'’')}
TEXTES.fr.pt=fr;TEXTES.en.pt=en;
// une clé contient des points : t() ne sait pas la lire
window.pt=(k,o)=>{let s=TEXTES[langue()].pt[k];if(s===undefined)return`[${k}]`;return o?s.replace(/\{(\w)\}/g,(m,x)=>o[x]??m):s};
}
