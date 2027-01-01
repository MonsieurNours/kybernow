/* Textes du parcours : bienvenue, ajout, échecs, rejoindre, compte. Une ligne par texte : clé | français | anglais.
   Repris de docs/link-ui.md et des textes validés (link.errors, phone.pairing, tv.account) quand ils existent. Lecture : qt('cle',{n:'…'}). */
{
const X=`
o.dev|Appareil|Device
o.ordi|Ordinateur|Computer
o.tab|Tablette|Tablet
o.tabp|Tablette debout|Tablet, upright
o.tel|Téléphone|Phone
o.couche|Téléphone couché|Phone, sideways
o.tele|Télé|TV
o.fam|Partie|Part
o.etat|État|State

n.salon|PC du salon|Living room PC
n.bureau|PC du bureau|Study PC
n.mac|Mac de l'atelier|Workshop Mac
n.grenier|PC du grenier|Loft PC
n.sam|PC de Sam|Sam's PC

g.retour|Retour|Back
g.annuler|Annuler|Cancel
g.fermer|Fermer|Close
g.tard|Plus tard|Later
g.accueil|Revenir à l'accueil|Back to home
g.reessayer|Réessayer|Try again
g.continuer|Continuer|Continue
g.connecter|Se connecter|Connect
g.journal|Envoyer le journal|Send the log
g.afficher|Afficher|Show
g.masquer|Masquer|Hide
g.effacer|Effacer|Delete

fa.bienvenue|Bienvenue|Welcome
fa.vide|Aucun ordinateur|No computer
fa.sans|Sans compte|Without an account
fa.maj|Mises à jour|Updates
fa.accueil|Accueil|Home
fa.ajouter|Ajouter|Add
fa.acces|Accès à refaire|Access to redo
fa.connexion|Connexion|Connection
fa.rejoindre|Rejoindre|Join
fa.fins|Fins de session|Session endings
fa.code|Connexion|Sign-in
fa.relais|Autre relais|Another relay
fa.demande|Relais privé|Private relay
fa.gerer|Gérer|Manage
e.b1|Écran 1|Screen 1
e.b2|Écran 2|Screen 2
e.b3|Écran 3|Screen 3
e.v0|Rien trouvé|Nothing found
e.v1|Un ordinateur tout près|A computer nearby
e.s1|Carte du compte|Account card
e.s2|Bandeau après un ajout|Banner after adding
e.s3|Ordinateur d'un autre réseau|Computer on another network
e.m1|Bandeau|Banner
e.m2|En cours|In progress
e.m3|Un appareil est connecté|A device is connected
e.m4|Échec|Failure
e.m5|Avec l'installateur|With the installer
e.m6|Hors de chez vous|Away from home
e.m7|Toutes vos Stations|All your Stations
e.m8|KyberNow Link|KyberNow Link
e.h|Accueil|Home
e.a1|Sur ce réseau|On this network
e.a2|Comparer le code|Compare the code
e.a3|Demande refusée|Request declined
e.a4|Lien ou QR code|Link or QR code
e.a5|Adresse|Address
e.a6|Vérifier l'ordinateur|Check the computer
e.a7|Ce n'est pas lui|Not the right one
e.a8|Identifiant|Sign-in
e.a9|Ajouté|Added
e.p1|Mot de passe changé|Password changed
e.p2|Station réinstallée|Station reinstalled
e.c1|Étapes|Steps
e.c2|Plus long que d'habitude|Longer than usual
e.c3|La Station redémarre|The Station restarts
e.x1|Ne répond pas|Not answering
e.x2|Éteint ou en veille|Off or asleep
e.x3|Pas d'image|No picture
e.x4|Accès retiré|Access removed
e.x5|Accès de loin coupé|Remote access off
e.x6|Autre réseau|Another network
e.x7|Pas de réseau|No network
e.j1|Code|Code
e.j2|Attente de l'accord|Waiting for approval
e.j3|Refusé|Declined
e.j4|Sans réponse|No answer
e.j5|Code inconnu|Unknown code
e.j6|Complet|Full
e.f1|Partage arrêté|Share stopped
e.f2|Retiré du partage|Removed from the share
e.f3|Autre appareil|Another device
e.f4|Session arrêtée|Session stopped
e.k1|Code|Code
e.k2|Refusé sur le téléphone|Declined on the phone
e.k3|Connecté|Connected
e.r1|Adresse|Address
e.r2|Sans comptes|No accounts
e.r3|Ne répond pas|Not answering
e.d1|Demander l'accès|Request access
e.d2|En attente|Waiting
e.d3|Accordé|Granted
e.d4|Refusé|Refused
e.g1|Page du compte|Account page

b.passer|Passer|Skip
b.pas|Écran {n} sur 3|Screen {n} of 3
b1.t|Votre ordinateur, sur tous vos appareils|Your computer, on all your devices
b1.x|Jouez, travaillez et retrouvez votre bureau depuis un autre écran, comme si vous étiez devant.|Play, work and get back to your desktop from another screen, as if you were sitting in front of it.
b2.t|Avec un compte, tout vous suit|With an account, everything follows you
b2.x|Vos ordinateurs vous attendent partout où vous vous connectez.|Your computers are waiting wherever you sign in.
b2.a1|Hors de chez vous|Away from home
b2.a1x|Rejoignez votre ordinateur de n'importe où, sans rien régler sur votre box.|Reach your computer from anywhere, with nothing to set up on your router.
b2.a2|Tous vos appareils|All your devices
b2.a2x|Vos ordinateurs y apparaissent tout seuls.|Your computers show up on them by themselves.
b2.a3|Partager et prêter|Share and lend
b2.a3x|Invitez un ami à jouer, prêtez votre PC, ouvrez-le à votre équipe.|Invite a friend to play, lend your PC, open it to your team.
b2.a4|Vos réglages|Your settings
b2.a4x|Profil, format et débit vous suivent d'un appareil à l'autre.|Profile, format and bitrate follow you from one device to another.
b2.aide|Votre mot de passe se tape sur la page de share.kybernow.app, jamais dans l'app.|You type your password on the share.kybernow.app page, never in the app.
b2.creer|Votre navigateur s'ouvre. Une fois le compte créé, revenez ici et connectez-le.|Your browser is opening. Once the account is created, come back here and connect it.
b3.t|Ajoutez votre ordinateur|Add your computer
b3.x|KyberNow Station s'installe sur l'ordinateur à retrouver. Sur le même réseau, il apparaît ici tout seul.|KyberNow Station goes on the computer you want to use. On the same network, it shows up here by itself.
b3.voisin|Sur ce réseau|On this network
b3.code|Un ami vous a donné un code ?|Did a friend give you a code?
b3.codex|Entrez-le pour ouvrir son ordinateur.|Enter it to open their computer.
b3.pas|La Station n'est pas encore installée ?|Station not installed yet?
b3.pasx|www.kybernow.app/telecharger|www.kybernow.app/en/download

co.connecter|Connecter un compte|Connect an account
co.creer|Créer un compte|Create an account
co.sans|Continuer sans compte|Continue without an account
co.cours|Connexion au compte…|Signing in…
co.fen|Compte KyberNow · {r}|KyberNow account · {r}
co.fenx|Terminez sur la page du compte. Elle se fermera toute seule.|Finish on the account page. It will close by itself.
co.nom|Camille|Camille

v.t|Retrouvez vos ordinateurs|Find your computers
v.x|Avec un compte KyberNow, vos ordinateurs et ceux qu'on vous a ouverts arrivent ici, où que vous soyez.|With a KyberNow account, your computers and the ones opened to you show up here, wherever you are.
v.ou|Ou sans compte|Or without an account
v.ajouter|Ajouter un ordinateur|Add a computer
v.rejoindre|Rejoindre avec un code|Join with a code
v.cherche|Recherche sur ce réseau…|Searching this network…
v.pret|{n} est tout près|{n} is nearby
v.pretx|KyberNow Station y est installée. Ajoutez-le, et son écran s'ouvrira ici.|KyberNow Station is installed on it. Add it, and its screen will open here.
v.go|Ajouter {n}|Add {n}

s.t|Retrouvez vos ordinateurs partout|Find your computers everywhere
s.x|Sur tous vos appareils, même hors de chez vous.|On all your devices, even away from home.
s.tel|Retrouvez-le aussi hors de chez vous|Find it away from home too
s.non|Ne plus afficher|Don't show again
s.apres|Retrouvez-le aussi hors de chez vous et sur vos autres appareils.|Find it away from home and on your other devices too.
s.dt|Hors de chez vous ?|Away from home?
s.dx|{n} n'est pas sur ce réseau. Pour le rejoindre d'où vous êtes, connectez un compte KyberNow. Il n'y a rien à régler sur votre box.|{n} isn't on this network. To reach it from where you are, connect a KyberNow account. There's nothing to set up on your router.
s.pas|Pas maintenant|Not now

m.t|KyberNow Station {v} est disponible|KyberNow Station {v} is available
m.x|Environ une minute.|About a minute.
m.puce|Mise à jour|Update
m.go|Mettre à jour|Update
m.cours|Mise à jour de la Station…|Updating the Station…
m.coursx|{n} revient dans une minute environ.|{n} will be back in about a minute.
m.ok|KyberNow Station {v} est en place|KyberNow Station {v} is in place
m.non|La mise à jour n'a pas abouti|The update didn't go through
m.nonx|{n} marche toujours avec la version précédente.|{n} still works with the previous version.
m.admin|Ouvrir Admin|Open Admin
m.inst|Elle s'installe sur l'ordinateur, avec l'installateur.|It installs on the computer, with the installer.
m.loin|Hors de chez vous, elle ne peut pas s'installer. Faites-le une fois rentré.|It can't be installed while you're away. Do it once you're back.
m.qt|iPhone de Camille est connecté|Camille's iPhone is connected
m.qx|La mise à jour coupera sa session.|The update will cut its session off.
m.qo|Mettre à jour quand même|Update anyway
m.lt|Vos Stations aussi ont une mise à jour|Your Stations have an update too
m.lx|KyberNow Link est passée en {v}. Mettez aussi vos ordinateurs à jour : environ une minute chacun. Une session en cours sera coupée.|KyberNow Link is now {v}. Update your computers too: about a minute each. A session in progress will be cut off.
m.ltout|Tout mettre à jour|Update all
m.lv|Version {v}|Version {v}
m.lc|Mise à jour…|Updating…
m.lo|À jour|Up to date
m.lh|Hors ligne, à faire plus tard|Offline, to do later
m.app|Version {v} disponible|Version {v} available
m.at|KyberNow Link {v} est prête|KyberNow Link {v} is ready
m.ax|Elle s'installe en un clic, puis l'app se rouvre.|It installs in one click, then the app reopens.
m.a1|L'ajout d'un ordinateur se fait avec un seul code.|Adding a computer takes a single code.
m.a2|Un échec de connexion dit pourquoi, et quoi faire.|A failed connection says why, and what to do.
m.a3|La télé se connecte à votre compte avec votre téléphone.|The TV connects to your account with your phone.

a.t|Ajouter un ordinateur|Add a computer
a.cherche|Recherche sur ce réseau…|Searching this network…
a.deja|Déjà ajouté|Already added
a.ajouter|Ajouter|Add
a.reseau|Sur ce réseau|On this network
a.pas|Il n'est pas dans la liste ?|Not in the list?
a.scan|Scanner un QR code|Scan a QR code
a.scanx|Celui d'Admin, sur l'ordinateur|The one in Admin, on the computer
a.lien|Coller un lien|Paste a link
a.lienx|Celui d'Admin, sur l'ordinateur|The one in Admin, on the computer
a.adr|Entrer une adresse|Enter an address
a.adrx|Par un VPN, ou un autre réseau|Through a VPN, or another network
a.cpt|Connecter un compte|Connect an account
a.cptx|Vos ordinateurs arrivent tout seuls|Your computers arrive by themselves
a.code|Rejoindre avec un code|Join with a code
a.codex|On vous partage ou vous prête un ordinateur|Someone is sharing or lending you a computer
a.console|Ajouter une console PlayStation|Add a PlayStation console
a.station|KyberNow Station doit être installée sur l'ordinateur à ajouter.|KyberNow Station has to be installed on the computer you want to add.

ac.t|Comparez ce code|Compare this code
ac.x|Une demande s'affiche sur {n}. Si le code est le même, acceptez-la.|A request is showing on {n}. If the code is the same, accept it.
ac.l|Code de cet appareil|This device's code
ac.att|En attente de votre accord sur {n}…|Waiting for you to accept on {n}…
ac.une|C'est à faire une seule fois.|You only do this once.
ac.autre|Je ne suis pas devant l'ordinateur|I'm not at the computer
ac.non|La demande a été refusée sur {n}|The request was declined on {n}
ac.nonx|Si c'est une erreur, envoyez-en une autre et vérifiez que les deux codes sont les mêmes.|If that was a mistake, send another one and check that the two codes match.
ac.neuf|Demander un nouveau code|Ask for a new code

al.t|Scannez le QR code|Scan the QR code
al.x|Sur l'ordinateur, ouvrez Admin, puis Accès et « Ajouter un appareil ».|On the computer, open Admin, then Access and “Add a device”.
al.v|Placez le QR code dans le cadre|Place the QR code in the frame
al.refus|KyberNow Link n'a pas accès à l'appareil photo. Autorisez-le dans les Réglages, ou entrez l'adresse.|KyberNow Link can't use the camera. Allow it in Settings, or enter the address.
al.t2|Collez le lien|Paste the link
al.l|Lien d'Admin|Admin link
al.faux|Ce lien n'est pas complet. Copiez-le de nouveau dans Admin.|This link isn't complete. Copy it again in Admin.
al.coller|Coller|Paste

ad.t|Entrez l'adresse de l'ordinateur|Enter the computer's address
ad.x|Elle est affichée dans Admin, page Réseau. Avec un VPN, prenez celle que le VPN lui donne.|It's shown in Admin, on the Network page. With a VPN, use the one the VPN gives it.
ad.l|Adresse|Address
ad.att|Recherche de l'ordinateur…|Looking for the computer…
ad.non|Rien ne répond à cette adresse. Vérifiez-la, et que l'ordinateur est allumé.|Nothing answers at this address. Check it, and that the computer is on.
ad.go|Continuer|Continue

ae.t|Est-ce bien {n} ?|Is this really {n}?
ae.x|Regardez Admin sur l'ordinateur, page Accès. Ces quatre groupes doivent y être, dans le même ordre.|Look at Admin on the computer, on the Access page. These four groups should be there, in the same order.
ae.y|Demandez à {n} de vous lire ces quatre groupes, affichés dans Admin. Ils doivent être dans le même ordre.|Ask {n} to read you these four groups, shown in Admin. They should be in the same order.
ae.z|Demandez à la personne qui vous invite de vous lire ces quatre groupes, affichés dans Admin. Ils doivent être dans le même ordre.|Ask the person who invited you to read you these four groups, shown in Admin. They should be in the same order.
ae.w|{n} vous demandera ces quatre groupes : lisez-les dans cet ordre, de vive voix.|{n} will ask you for these four groups: read them out in this order.
ae.v|On vous demandera ces quatre groupes : lisez-les dans cet ordre, de vive voix.|You'll be asked for these four groups: read them out in this order.
ae.ici|Sur cet appareil|On this device
ae.la|Dans Admin|In Admin
ae.oui|Ce sont les mêmes|They match
ae.non|Ils sont différents|They're different
ae.p|Admin les appelle l'empreinte. Vous ne les comparez qu'une fois.|Admin calls them the fingerprint. You only compare them once.
af.t|N'allez pas plus loin|Don't go any further
af.x|Ce n'est pas l'ordinateur que vous vouliez ajouter. N'entrez aucun mot de passe.|This isn't the computer you wanted to add. Don't enter any password.
af.go|Revenir à la liste|Back to the list

ai.t|Votre accès à {n}|Your access to {n}
ai.x|L'identifiant et le mot de passe choisis à l'installation, ou donnés par la personne qui gère l'ordinateur.|The username and password chosen during installation, or given to you by whoever manages the computer.
ai.u|Identifiant|Username
ai.p|Mot de passe|Password
ai.faux|Mot de passe refusé. Vérifiez les majuscules, puis réessayez.|Password refused. Check the capital letters, then try again.
ai.garde|Cet appareil le garde dans son trousseau.|This device keeps it in its keychain.
ai.go|Ajouter l'ordinateur|Add the computer

ok.t|{n} est ajouté|{n} has been added
ok.x|Voici sa dernière image. Vous pouvez l'ouvrir tout de suite.|Here is its latest picture. You can open it right away.

p1.t|Le mot de passe a changé|The password has changed
p1.x|{n} n'accepte plus celui que cet appareil garde. Entrez le nouveau.|{n} no longer accepts the one this device keeps. Enter the new one.
p1.l|Nouveau mot de passe|New password
p1.code|Demander l'accès avec un code|Ask for access with a code
p2.t|Cet appareil ne reconnaît plus {n}|This device no longer recognises {n}
p2.x|C'est normal si vous avez réinstallé la Station. Sinon, ne vous connectez pas.|That's normal if you reinstalled the Station. Otherwise, don't connect.
p2.oui|Je l'ai réinstallée|I reinstalled it
p2.non|Ne pas me connecter|Don't connect
p2.det|Comparer avant et maintenant|Compare before and now
p2.av|Avant|Before
p2.ma|Maintenant|Now

c.redx|L'image n'arrivait pas. La Station revient dans une minute et demie au plus, et la connexion reprendra seule.|The picture wasn't coming through. The Station will be back in a minute and a half at most, and the connection will resume by itself.
c.lentx|{n} a répondu, son image se prépare encore.|{n} has answered, its picture is still getting ready.
x.verif|À vérifier|Things to check
x1.x|{n} n'a rien renvoyé depuis 10 secondes.|{n} hasn't sent anything back for 10 seconds.
x1.a|Il est allumé, et sa session est ouverte.|It's on, and signed in.
x1.b|L'icône de la Station est près de son horloge.|The Station icon is next to its clock.
x1.c|Cet appareil et lui sont sur le même réseau.|This device and the computer are on the same network.
x2.go|Réveiller|Wake
x3.t|L'image n'arrive pas|The picture isn't coming through
x3.x|La Station a redémarré, sans succès. Son journal dit souvent pourquoi.|The Station restarted, but that didn't help. Its log often says why.
x3.a|Redémarrez l'ordinateur, si vous êtes à côté.|Restart the computer, if you're near it.
x3.b|Vérifiez que le pilote de sa carte graphique est à jour.|Check that its graphics driver is up to date.
sess.la|Vous êtes sur {n}|You're on {n}
sess.fin|Se déconnecter|Disconnect

j.t|Rejoindre avec un code|Join with a code
j.x|Le code d'un partage, d'un prêt ou d'une invitation.|The code of a share, a loan or an invitation.
j.l|Code à six chiffres|Six-digit code
j.prenom|Votre prénom|Your name
j.prenomx|La personne qui partage le verra.|The person sharing will see it.
j.q|Qualité de l'image|Picture quality
j.qs|Auto;Comme l'hôte;4K;1080p;720p|Auto;Same as host;4K;1080p;720p
j.go|Rejoindre|Join
j.scan|Scanner plutôt un QR code|Scan a QR code instead
j.cherche|Recherche du partage…|Looking for the share…
j.inconnu|Aucun partage avec ce code. Demandez-en un nouveau, ou ouvrez le lien ou le QR code de la personne qui vous invite.|No share with this code. Ask for a new one, or open the link or QR code from the person inviting you.
j.plein|Ce partage est complet : quatre invités au plus.|This share is full: four guests at most.
ja.t|Votre demande est partie|Your request has been sent
ja.x|La personne qui partage doit l'accepter. Votre nom s'affiche chez elle : {p}.|The person sharing has to accept it. They can see your name: {p}.
ja.d|Sans réponse, la demande s'arrête dans {s}.|With no answer, the request stops in {s}.
jr.t|Votre demande a été refusée|Your request was declined
jr.x|Vérifiez avec la personne qui partage, puis demandez de nouveau.|Check with the person sharing, then ask again.
jm.t|Personne n'a répondu|Nobody answered
jm.x|La personne qui partage n'a pas vu votre demande. Prévenez-la, puis réessayez.|The person sharing didn't see your request. Let them know, then try again.
j.encore|Demander de nouveau|Ask again
j.invite|Invité sur {n}|Guest on {n}

f1.t|Sam a arrêté le partage|Sam stopped sharing
f1.x|Demandez-lui un nouveau code pour revenir.|Ask them for a new code to come back.
f2.t|Sam vous a retiré du partage|Sam removed you from the share
f2.x|Le partage continue sans vous.|The share goes on without you.
f3.t|La session continue ailleurs|The session has moved
f3.x|Télé du salon a pris la main sur {n}. Rien n'est perdu sur l'ordinateur.|The living room TV took over {n}. Nothing is lost on the computer.
f3.go|Reprendre la main|Take back control
f4.t|La session s'est arrêtée|The session stopped
f4.x|{n} ne répond plus depuis 20 secondes. Vos jeux et vos fenêtres y sont toujours ouverts.|{n} hasn't answered for 20 seconds. Your games and windows are still open on it.
f4.go|Reprendre|Resume

k.t|Connecter un compte KyberNow|Connect a KyberNow account
k.e1|Scannez le QR code avec votre téléphone.|Scan the QR code with your phone.
k.e2|Vérifiez que ce code s'affiche aussi sur le téléphone :|Check that this code also shows on the phone:
k.e3|Touchez « Connecter ».|Tap “Connect”.
k.sinon|Sans scanner : ouvrez {a} et entrez le code.|Without scanning: open {a} and enter the code.
k.att|En attente de votre téléphone…|Waiting for your phone…
k.change|Le code change dans {n} min.|The code changes in {n} min.
k.qr|QR code de connexion|QR code to sign in
k.pas|Pas encore de compte ? Créez-le sur cette page.|No account yet? Create it on that page.
k.relais|Relais : {r}|Relay: {r}
k.autre|Un autre relais|Another relay
k.non|Connexion refusée sur le téléphone|Sign-in declined on the phone
k.nonx|Si ce n'était pas voulu, demandez un nouveau code.|If you didn't mean to, ask for a new code.
k.neuf|Nouveau code|New code
k.ok|Compte de Camille connecté|Camille's account is connected
k.okx|Vos ordinateurs arrivent sur cette télé.|Your computers are arriving on this TV.
k.okx2|Vos ordinateurs arrivent sur cet appareil.|Your computers are arriving on this device.
k.voir|Voir mes ordinateurs|See my computers
r.t|Un autre relais|Another relay
r.x|Pour un compte ouvert chez vous ou dans votre organisation, et pas sur share.kybernow.app.|For an account opened at home or at your organisation, rather than on share.kybernow.app.
r.l|Adresse du relais|Relay address
r.verif|Vérification…|Checking…
r.ok|Relais joint, comptes activés|Relay reached, accounts on
r.sans|Relais joint, sans comptes|Relay reached, no accounts
r.sansx|Ce relais n'a pas de comptes KyberNow. Vos ordinateurs s'en servent par leur Station.|This relay has no KyberNow accounts. Your computers use it through their Station.
r.muet|Le relais ne répond pas. Vérifiez l'adresse, ou réessayez plus tard.|The relay isn't answering. Check the address, or try again later.
r.go|Continuer|Continue
r.retour|Revenir à share.kybernow.app|Back to share.kybernow.app
r.dem|Demander l'accès|Request access
d.t|Ce relais choisit ses appareils|This relay chooses its devices
d.x|La personne qui gère {r} doit accepter cet appareil avant que vous puissiez connecter un compte.|The person who manages {r} has to accept this device before you can connect an account.
d.at|Demande envoyée|Request sent
d.ax|Donnez ce code à la personne qui gère le relais. Elle le compare avant d'accepter.|Give this code to the person who manages the relay. They compare it before accepting.
d.l|Code de cet appareil|This device's code
d.att|En attente de son accord…|Waiting for their approval…
d.ok|Accès accordé|Access granted
d.okx|Vous pouvez maintenant connecter votre compte sur {r}.|You can now connect your account on {r}.
d.non|L'accès a été refusé|Access was refused
d.nonx|La personne qui gère {r} n'a pas accepté cet appareil. Vérifiez le code avec elle.|The person who manages {r} didn't accept this device. Check the code with them.
g1.t|Gérer votre compte|Manage your account
g1.x|Scannez ce QR code avec votre téléphone. La page du compte s'y ouvre : mot de passe, appareils, suppression.|Scan this QR code with your phone. The account page opens there: password, devices, deletion.
g1.qui|Camille · camille@exemple.org|Camille · camille@example.org
g1.sortir|Se déconnecter du compte|Sign out
`;
const FR={},EN={},U='\u202f',N='\u00a0',mes=s=>s.replace(/(\d) (ms|Hz|Mo|MB|h|min|px)(?![a-z])/g,'$1'+N+'$2').replace(/ × /g,N+'×'+N).replace(/'/g,'’');
const typo=s=>mes(s).replace(/ ([;!?])/g,U+'$1').replace(/ ([:»])/g,N+'$1').replace(/« /g,'«'+N);
for(const l of X.trim().split('\n')){if(!l)continue;const[k,f,e]=l.split('|');FR[k]=typo(f);EN[k]=mes(e)}
TEXTES.fr.parcours=FR;TEXTES.en.parcours=EN;
window.qt=(k,p)=>{let s=(langue()==='en'?EN:FR)[k]??`[${k}]`;if(p)for(const n in p)s=s.replaceAll(`{${n}}`,p[n]);return s};
}
