/* Textes de « Installer Link » et de « Près de l'horloge ». Une ligne par texte : clé | français | anglais.
   Repris mot pour mot des catalogues actuels (server/tray, menubar, apps/windows, docs/link-ui.md) quand le texte y existe.
   La typographie française est posée une seule fois, ici. Lecture : yt('cle',{n:'…'}). */
{
const X=`
o.sys|Système|System
o.win|Windows|Windows
o.mac|Mac|Mac
o.linux|Linux|Linux
o.gnome|GNOME|GNOME
o.kde|KDE|KDE
o.situ|Situation|Situation
o.prod|Produit|Product
o.station|Station|Station
o.link|Link|Link
o.etat|État|State
o.vue|Affichage|View
o.notif|Notification|Notification
o.planche|Planche des icônes|Icon sheet
o.bureau|Bureau|Desktop

s.neuf|Première installation|First installation
s.rien|Aucun ordinateur trouvé|No computer found
s.maj|Mise à jour|Update
s.reparer|Déjà installée|Already installed
s.ouverte|App ouverte|App open
s.tetue|App qui ne se ferme pas|App won't close
s.place|Pas assez de place|Not enough space
s.image|Image disque|Disk image
s.lancement|Premier lancement|First launch
s.dansimage|Ouverte sans la copier|Opened without copying
s.refus|Réseau local refusé|Local network refused
s.logi|Logithèque|Software centre
s.cmd|Page de téléchargement|Download page
h.image|Glissez l'icône vers le dossier, ou appuyez sur Entrée|Drag the icon to the folder, or press Enter
h.suite|La suite s'ouvre toute seule|The next step opens by itself

titre|Installation de KyberNow Link|KyberNow Link installation
app|KyberNow Link|KyberNow Link
p.bienvenue|Bienvenue|Welcome
p.reseau|Réseau|Network
p.compte|Votre compte|Your account
p.ordis|Vos ordinateurs|Your computers
b.titre|Retrouvez votre ordinateur sur ce PC|Use your computer from this PC
b.texte|Installez KyberNow Link ici. L'écran de votre ordinateur s'y affiche, comme s'il était devant vous.|Install KyberNow Link here. Your computer's screen appears on it, as if you were sitting in front of it.
b.note|Environ une minute, sans droits d'administrateur. Rien ne change avant votre clic.|About a minute, no administrator rights needed. Nothing changes until you click.
b.installer|Installer|Install
b.options|Options|Options
b.masquer|Masquer les options|Hide options
c.cours|Vérification de ce PC…|Checking this PC…
c.pret|Tout est prêt|Everything is ready
c.voir|Voir le détail|Show details
c.cacher|Masquer le détail|Hide details
c.l1|Windows|Windows
c.v1|Windows 11, compatible|Windows 11, compatible
c.l2|Processeur|Processor
c.v2|Intel ou AMD (x64)|Intel or AMD (x64)
c.l3|Carte graphique|Graphics card
c.v3|Elle décode l'image|It decodes the picture
c.l4|Écran|Screen
c.v4|2560 × 1600 à 120 Hz|2560 × 1600 at 120 Hz
c.l5|Réseau local|Local network
c.v5|Relié|Connected
c.l6|Moteur d'affichage (WebView2)|Display engine (WebView2)
c.v6|Déjà présent|Already there
op.texte|Ces choix conviennent à la plupart des PC. Vous pourrez les changer plus tard.|These choices suit most PCs. You can change them later.
op.dossier|Dossier|Folder
op.changer|Modifier|Change
op.session|Ouvrir à l'ouverture de session|Open at login
op.sessionT|KyberNow Link démarre avec Windows, sans fenêtre, près de l'horloge.|KyberNow Link starts with Windows, without a window, next to the clock.
op.sessionM|KyberNow Link démarre avec votre Mac, sans fenêtre, dans la barre des menus.|KyberNow Link starts with your Mac, without a window, in the menu bar.
op.bureau|Raccourci sur le Bureau|Desktop shortcut
op.bureauT|KyberNow Link est toujours dans le menu Démarrer.|KyberNow Link is always in the Start menu.
i.t1|Copie des fichiers|Copying files
i.t2|Menu Démarrer et liens d'ajout|Start menu and pairing links
i.t3|Inscription dans les applications installées|Adding it to your installed apps
i.sec|Encore quelques secondes|A few seconds left
i.fini|KyberNow Link est installée|KyberNow Link is installed
a.titre|Vous avez un compte KyberNow ?|Do you have a KyberNow account?
a.texte|Connectez-le : vos ordinateurs seront là dès l'ouverture, chez vous comme en voyage.|Connect it and your computers will be there from the start, at home and when you travel.
a.connecter|Connecter un compte|Connect an account
a.creer|Créer un compte|Create an account
a.aide|Vous tapez votre mot de passe sur la page de share.kybernow.app. KyberNow Link ne le voit pas.|You type your password on the share.kybernow.app page. KyberNow Link never sees it.
a.relais|Utiliser un autre relais|Use another relay
a.attente|Terminez sur la page du compte…|Finish on the account page…
a.ok|Compte de Camille connecté|Camille's account is connected
a.sans|Continuer sans compte|Continue without an account
a.sansT|Vous trouverez les ordinateurs de ce réseau. Vous pourrez connecter un compte plus tard.|You'll find the computers on this network. You can connect an account later.
d.cherche|Recherche des ordinateurs…|Looking for computers…
d.deux|Deux ordinateurs autour de vous|Two computers near you
d.trois|Vos trois ordinateurs|Your three computers
d.texte|Choisissez celui que vous voulez afficher sur cet écran.|Choose the one you want to show on this screen.
d.connecter|Se connecter|Connect
d.reveiller|Réveiller|Wake
d.reveil|Réveil demandé|Waking it up
d.enligne|En ligne|Online
d.horsligne|Hors ligne|Offline
d.ouvrir|Ouvrir KyberNow Link|Open KyberNow Link
d.autre|Ajouter un autre ordinateur|Add another computer
d.note|Fermez la fenêtre quand vous voulez : KyberNow Link reste près de l'horloge.|Close the window whenever you like: KyberNow Link stays next to the clock.
d.noteL|KyberNow Link est maintenant dans le menu des applications.|KyberNow Link is now in your applications menu.
k.titre|Comparez le code|Compare the code
k.texte|Une demande s'affiche sur {n}. Si le code est le même, acceptez-la.|A request is showing on {n}. If the code is the same, accept it.
k.code|Code de cet appareil|This device's code
k.attente|En attente de votre accord sur {n}…|Waiting for you to accept on {n}…
k.une|C'est à faire une seule fois.|You only do this once.
k.annuler|Annuler|Cancel
k.compte|Je ne suis pas devant {n}|I'm not at {n}
k.la|Vous êtes sur {n}|You're on {n}
k.fin|Se déconnecter|Disconnect
r.titre|Aucun ordinateur trouvé|No computer found
r.texte|KyberNow Station doit être installée et allumée sur l'ordinateur à retrouver, et reliée au même réseau que cet appareil.|KyberNow Station has to be installed and running on the computer you want to use, on the same network as this device.
r.encore|Chercher de nouveau|Search again
r.adresse|Entrer son adresse|Enter its address
r.adresseT|Par un VPN, ou sur un autre réseau|Through a VPN, or on another network
r.code|Rejoindre avec un code|Join with a code
r.codeT|Quelqu'un vous partage ou vous prête son ordinateur|Someone is sharing or lending you their computer
r.station|Installer la Station sur l'autre ordinateur|Install the Station on the other computer
r.stationT|www.kybernow.app/telecharger|www.kybernow.app/en/download
m.titre|Une nouvelle version est disponible|A new version is available
m.texte|Vous passez de la version {a} à la version {b}. Vos ordinateurs, leurs mots de passe et vos réglages sont gardés.|You're moving from version {a} to version {b}. Your computers, their passwords and your settings are kept.
m.bouton|Mettre à jour|Update
m.nouv|Ce qui change|What's new
m.cours|Mise à jour en cours|Updating
m.coursT|KyberNow Link se rouvrira dans quelques secondes.|KyberNow Link will reopen in a few seconds.
m.fini|KyberNow Link {b} est en place|KyberNow Link {b} is in place
m.finiT|Vos ordinateurs et leurs réglages sont dans l'accueil, comme avant.|Your computers and their settings are on the home screen, as before.
m.fermer|Fermer|Close
e.titre|KyberNow Link {b} est déjà installée|KyberNow Link {b} is already installed
e.texte|Que voulez-vous faire ?|What would you like to do?
e.reparer|Réparer|Repair
e.reparerT|Remet les fichiers et les raccourcis en place. Rien n'est effacé.|Puts the files and shortcuts back. Nothing is erased.
e.retirer|Désinstaller|Uninstall
e.retirerT|Vous choisissez ce que ce PC garde.|You choose what this PC keeps.
e.reparee|KyberNow Link est réparée|KyberNow Link is repaired
u.titre|Désinstaller KyberNow Link ?|Uninstall KyberNow Link?
u.texte|L'app et ses raccourcis sont retirés de ce PC. Rien ne change sur vos ordinateurs.|The app and its shortcuts are removed from this PC. Nothing changes on your computers.
u.garder|Garder vos ordinateurs et vos réglages|Keep your computers and settings
u.garderT|Vous les retrouverez si vous réinstallez KyberNow Link.|They'll be there if you install KyberNow Link again.
u.effacer|La liste de vos ordinateurs, leurs réglages et leurs mots de passe seront effacés de ce PC.|Your list of computers, their settings and their passwords will be erased from this PC.
u.bouton|Désinstaller|Uninstall
u.retour|Retour|Back
u.fini|KyberNow Link a été désinstallée|KyberNow Link has been uninstalled
u.finiG|Vos ordinateurs et vos réglages sont gardés sur ce PC.|Your computers and settings are kept on this PC.
u.finiE|Il ne reste rien de KyberNow Link sur ce PC.|Nothing from KyberNow Link is left on this PC.
f.titre|KyberNow Link est ouverte|KyberNow Link is open
f.texte|La mise à jour doit la fermer. Votre session sur {n} sera coupée, et rien ne sera perdu sur l'ordinateur.|The update has to close it. Your session on {n} will be cut off, and nothing will be lost on the computer.
f.bouton|Fermer et mettre à jour|Close and update
f.tard|Plus tard|Later
f.non|KyberNow Link ne se ferme pas|KyberNow Link won't close
f.nonT|Quittez-la depuis son icône près de l'horloge, puis réessayez.|Quit it from its icon next to the clock, then try again.
g.titre|Il manque de la place|There isn't enough space
g.texte|KyberNow Link demande {a} Mo. Il en reste {b} sur le disque C:.|KyberNow Link needs {a} MB. There are {b} left on drive C:.
g.jauge|Place libre sur C:|Free space on C:
g.encore|Réessayer|Try again
g.disque|Choisir un autre dossier|Choose another folder
g.rien|Rien n'a été copié.|Nothing has been copied.
n.titre|Trouvez vos ordinateurs sur ce réseau|Find your computers on this network
n.texte|macOS va vous demander si KyberNow Link peut chercher des appareils sur votre réseau local. Vos ordinateurs apparaîtront tout seuls si vous acceptez.|macOS will ask whether KyberNow Link can look for devices on your local network. If you allow it, your computers will appear by themselves.
n.bouton|Continuer|Continue
n.plus|Rien d'autre pour l'instant|Nothing else for now
n.plusV|Et plus tard ?|And later?
n.d1|Micro|Microphone
n.d1T|Quand vous l'allumez pendant une session|When you turn it on during a session
n.d2|Caméra|Camera
n.d2T|Quand vous l'allumez, ou pour lire un QR code|When you turn it on, or to scan a QR code
n.d3|Accessibilité|Accessibility
n.d3T|Pour envoyer à l'ordinateur les raccourcis que le Mac garde pour lui|To send the computer the shortcuts your Mac keeps for itself
n.d4|Notifications|Notifications
n.d4T|La première fois que KyberNow Link a quelque chose à vous dire|The first time KyberNow Link has something to tell you
n.q|« KyberNow Link » souhaite rechercher des appareils sur votre réseau local|“KyberNow Link” would like to find devices on your local network
n.qT|KyberNow Link se connecte à vos ordinateurs sur le réseau local.|KyberNow Link connects to your computers on the local network.
n.non|Ne pas autoriser|Don't Allow
n.oui|Autoriser|Allow
n.refus|KyberNow Link ne voit pas ce réseau|KyberNow Link can't see this network
n.refusT|Vos ordinateurs n'apparaîtront pas tout seuls. Ouvrez Réglages Système › Confidentialité et sécurité › Réseau local, puis allumez KyberNow Link.|Your computers won't appear by themselves. Open System Settings › Privacy & Security › Local Network, then turn on KyberNow Link.
n.regler|Ouvrir Réglages Système|Open System Settings
n.quand|Continuer avec un compte|Continue with an account
x.titre|Copiez KyberNow Link sur ce Mac|Copy KyberNow Link to this Mac
x.texte|Elle est ouverte depuis l'image disque. Dans le dossier Applications, elle pourra se mettre à jour et s'ouvrir avec votre Mac.|It's running from the disk image. In your Applications folder, it can update itself and open with your Mac.
x.bouton|Copier dans Applications|Copy to Applications
x.non|Pas maintenant|Not now
v.apps|Applications|Applications
v.q|« KyberNow Link » est une app téléchargée depuis internet. Voulez-vous vraiment l'ouvrir ?|“KyberNow Link” is an app downloaded from the internet. Are you sure you want to open it?
v.qT|macOS l'a vérifiée et n'y a trouvé aucun logiciel malveillant.|macOS checked it and found no malicious software.
v.annuler|Annuler|Cancel
v.ouvrir|Ouvrir|Open
l.tete|Détails de l'application|App details
l.resume|Votre ordinateur sur tous vos appareils|Your computer on all your devices
l.desc|KyberNow Link retrouve votre ordinateur en plein écran, avec l'image, le son, le clavier, la souris et les manettes. Au bureau, dans la main ou au salon : la même app, à la souris comme à la manette.|KyberNow Link brings your computer full screen, with picture, sound, keyboard, mouse and controllers. At the desk, in your hands or in the living room: the same app, with a mouse or a controller.
l.installer|Installer|Install
l.cours|Installation…|Installing…
l.ouvrir|Ouvrir|Open
l.version|Version|Version
l.taille|Taille|Size
l.tailleV|16 Mo|16 MB
l.licence|Licence|Licence
l.licenceV|AGPL-3.0, logiciel libre|AGPL-3.0, free software
l.source|Source|Source
l.sourceV|Fichier téléchargé|Downloaded file
l.acces|Accès demandés|Access needed
l.accesV|Réseau, son, manettes et carte graphique, dossier Téléchargements|Network, sound, controllers and graphics card, Downloads folder
l.maj|KyberNow Link vous prévient quand une version sort. Elle s'installe de la même façon.|KyberNow Link tells you when a new version is out. You install it the same way.
q.titre|KyberNow Link pour Linux|KyberNow Link for Linux
q.machine|Votre machine|Your machine
q.m1|PC ou Steam Deck|PC or Steam Deck
q.m2|PC ARM|ARM PC
q.m3|Raspberry Pi|Raspberry Pi
q.e1|Téléchargez le paquet|Download the package
q.e2|Ouvrez-le : votre logithèque l'installe|Open it: your software centre installs it
q.e2b|ou, dans un terminal :|or, in a terminal:
q.e2pi|Ouvrez-le depuis le gestionnaire de fichiers|Open it from the file manager
q.e3|Lancez KyberNow Link|Start KyberNow Link
q.e3t|Elle est dans le menu des applications, ou :|It's in your applications menu, or:
q.copier|Copier|Copy
q.copie|Copié|Copied
q.dl|Télécharger|Download
q.note|Sans droits d'administrateur. Le reste vient de Flathub pendant l'installation.|No administrator rights needed. The rest comes from Flathub during the installation.
q.notepi|Pour Raspberry Pi OS 64 bits, sur un Pi 3, 4 ou 5.|For 64-bit Raspberry Pi OS, on a Pi 3, 4 or 5.
q.deck|Sur un Steam Deck, passez d'abord en mode Bureau.|On a Steam Deck, switch to Desktop Mode first.
q.os|Un Raspberry Pi réservé à la télé ? Prenez KyberNow Link OS, à copier sur sa carte.|Want a Raspberry Pi just for the TV? Get KyberNow Link OS, to copy onto its card.
q.dossier|Téléchargements|Downloads

et.repos|Au repos|Idle
et.session|En session|In session
et.pret|Prêté|Lent
et.rec|Enregistrement|Recording
et.maj|Mise à jour|Update
et.att|Attention|Attention
et.arret|Arrêtée|Stopped
et.hors|Aucun en ligne|None online
ed.repos|La moitié du produit, seule. L'autre est un contour.|The product's half, alone. The other is an outline.
ed.session|Une bande épaisse longe la coupe.|A thick band runs along the cut.
ed.pret|Une personne|A person
ed.rec|Un rond plein|A solid circle
ed.maj|Une flèche vers le bas|A down arrow
ed.att|Un point d'exclamation|An exclamation mark
ed.arret|Plus rien de plein|Nothing solid left
vu.panneau|Panneau|Panel
vu.natif|Menu du système|System menu
vu.deux|Les deux|Both
vu.sans|Sans l'extension|Without the extension
hb.win|Clic : le panneau. Clic droit : le menu de Windows.|Click: the panel. Right-click: the Windows menu.
hb.mac|Clic : le panneau. Clic droit : le menu de macOS.|Click: the panel. Right-click: the macOS menu.
hb.gnome|GNOME ouvre son menu. Le panneau devient une fenêtre.|GNOME opens its own menu. The panel becomes a window.
hb.kde|Plasma ouvre son menu. Le panneau devient une fenêtre.|Plasma opens its own menu. The panel becomes a window.
hb.sans|Sans l'extension, l'icône n'existe pas : tout part du dock.|Without the extension there is no icon: everything starts from the dock.
no.rien|Aucune|None
no.emprunt|Demande d'emprunt|Borrowing request
no.invite|Invité|Guest
no.rec|Enregistrement fini|Recording finished
no.maj|Mise à jour|Update
no.ferme|Première fermeture de Link|First time Link is closed

pc|PC du bureau|Study PC
mac|Mac de l'atelier|Workshop Mac
grenier|PC du grenier|Attic PC
tel|iPhone de Camille|Camille's iPhone
tab|iPad de Nadia|Nadia's iPad

h.repos|{n} est prêt|{n} is ready
h.reposT|Dernière session : iPhone de Camille, hier|Last session: Camille's iPhone, yesterday
h.session|iPhone de Camille est connecté|Camille's iPhone is connected
h.sessionT|Depuis 34 min · 2560 × 1440 à 120 Hz|For 34 min · 2560 × 1440 at 120 Hz
h.pret|Prêté à Sam jusqu'à 18 h|Lent to Sam until 18:00
h.pretT|Encore 1 h 12 · avec son compte Steam|1 h 12 min left · with their Steam account
h.reprise|Reprise dans {t}|Taking back in {t}
h.repriseT|Sam sauvegarde sa partie.|Sam is saving their game.
h.recT|iPhone de Camille est connecté|Camille's iPhone is connected
h.rec|La session est enregistrée|The session is being recorded
h.maj|Version 0.91 prête|Version 0.91 is ready
h.majT|Environ une minute. {n} reste joignable ensuite, sans rien refaire.|About a minute. Afterwards {n} is reachable again, with nothing to redo.
h.att|Deux demandes vous attendent|Two requests are waiting for you
h.att1|Une demande vous attend|A request is waiting for you
h.attT|{n} est prêt|{n} is ready
h.arret|La Station est arrêtée|The Station is stopped
h.arretT|Vos appareils ne peuvent pas se connecter.|Your devices can't connect.
h.demarre|Démarrage de la Station…|Starting the Station…
h.moment|Quelques secondes|A few seconds
st.fin|Mettre fin à la session|End the session
st.reprendre|Reprendre l'ordinateur|Take back the computer
st.toutdesuite|Reprendre tout de suite|Take back right away
st.recstop|Arrêter l'enregistrement|Stop recording
st.recou|Dans Vidéos › KyberNow|In Videos › KyberNow
st.dossier|Ouvrir le dossier|Open the folder
st.maj|Mettre à jour la Station|Update the Station
st.nouv|Ce qui change|What's new
st.demarrer|Démarrer la Station|Start the Station
st.partager|Partager un écran|Share a screen
st.partagerN|Se lance depuis l'appareil en session|Started from the device in session
st.partagerI|2 invités|2 guests
st.preter|Prêter l'ordinateur|Lend the computer
st.admin|Ouvrir Admin|Open Admin
st.web|Ouvrir dans un navigateur|Open in a browser
st.station|Station|Station
st.marche|En marche · relais joint|Running · relay connected
st.muet|En marche · relais injoignable|Running · relay unreachable
st.arretee|Arrêtée|Stopped
da.acces|{n} demande l'accès|{n} is asking for access
da.accesT|Comparez ce code avec celui de l'appareil.|Compare this code with the one on the device.
da.verifier|Vérifier dans Admin|Check in Admin
da.emprunt|Sam veut emprunter l'ordinateur|Sam wants to borrow the computer
da.empruntT|Jusqu'à 18 h, avec son compte Steam · hors de chez vous|Until 18:00, with their Steam account · away from home
da.oui|Accepter|Accept
da.non|Refuser|Decline
pg.retour|Retour|Back
pp.titre|Partager un écran|Share a screen
pp.choix|Choisissez l'écran à partager.|Choose the screen to share.
pp.e1|Écran 1|Display 1
pp.e2|Écran 2|Display 2
pp.titreO|Partage de l'écran {n}|Sharing display {n}
pp.code|Code|Code
pp.lien|Copier le lien|Copy link
pp.copie|Lien copié|Link copied
pp.qr|QR code du partage|Share QR code
pp.aide|« Rejoindre avec un code » dans KyberNow Link, ou ce lien dans un navigateur.|“Join with a code” in KyberNow Link, or this link in a browser.
pp.spec|Spectateur|Viewer
pp.joueur|Joueur|Player
pp.donner|Donner les manettes|Give the controllers
pp.reprendre|Reprendre les manettes|Take back the controllers
pp.retirer|Retirer|Remove
pp.nouveau|Nouveau code|New code
pp.stop|Arrêter le partage|Stop sharing
pl.titre|Prêter {n}|Lend {n}
pl.duree|Durée|Duration
pl.d|1 h;2 h;4 h;Sans fin|1 h;2 h;4 h;Open-ended
pl.steam|Compte Steam|Steam account
pl.s|Le sien;Le vôtre|Theirs;Yours
pl.creer|Créer un code|Create a code
pl.alerte|Votre ami joue dans votre session. Il ne voit ni votre bureau ni vos fenêtres, mais un jeu peut lire vos fichiers : prêtez à des amis de confiance.|Your friend plays in your session. They can't see your desktop or your windows, but a game can read your files: lend to friends you trust.
pl.valide|Pour une séance, valable 24 h.|For one session, valid for 24 h.
pl.aide|Votre ami entre ce code avec « Rejoindre avec un code » dans KyberNow Link, ou ouvre ce lien.|Your friend enters this code with “Join with a code” in KyberNow Link, or opens this link.
pl.annuler|Annuler le code|Cancel code
pw.titre|Ouvrir dans un navigateur|Open in a browser
pw.texte|Sur un autre appareil du même réseau, sans rien installer. Le mot de passe d'Admin est demandé.|On another device on the same network, with nothing to install. It asks for the Admin password.
pw.copier|Copier l'adresse|Copy the address
pw.qr|QR code de l'adresse|Address QR code
pw.ici|Ouvrir ici|Open here
ps.titre|Station|Station
ps.redemarrer|Redémarrer la Station|Restart the Station
ps.arreter|Arrêter la Station|Stop the Station
ps.auto|Démarrer avec l'ordinateur|Start with the computer
ps.autoM|Démarrer avec le Mac|Start with the Mac
ps.maj|Rechercher des mises à jour|Check for updates
ps.majOk|À jour|Up to date
ps.autor|Autorisations|Permissions
ps.autorV|3 sur 3|3 of 3
ps.mdp|Réinitialiser le mot de passe d'Admin|Reset the Admin password
ps.desinst|Désinstaller KyberNow Station|Uninstall KyberNow Station
ps.quitter|Fermer l'icône|Close the icon
q.fin.t|Mettre fin à la session ?|End the session?
q.fin.x|L'appareil connecté sera déconnecté.|The connected device will be disconnected.
q.fin.o|Mettre fin à la session|End the session
q.stop.t|Arrêter la Station ?|Stop the Station?
q.stop.x|Vos appareils ne pourront plus se connecter.|Your devices won't be able to connect.
q.stop.xs|Un appareil est connecté. Arrêter la Station coupera sa session.|A device is connected. Stopping the Station will cut its session off.
q.stop.o|Arrêter la Station|Stop the Station
q.redem.t|Redémarrer la Station ?|Restart the Station?
q.redem.x|Vos appareils attendent quelques secondes.|Your devices wait a few seconds.
q.redem.xs|Un appareil est connecté. Redémarrer la Station coupera sa session.|A device is connected. Restarting the Station will cut its session off.
q.redem.o|Redémarrer la Station|Restart the Station
q.repr.t|Reprendre l'ordinateur ?|Take the computer back?
q.repr.x|Sam a 2 minutes pour sauvegarder.|Sam has 2 minutes to save.
q.repr.o|Reprendre|Take back
q.mdp.t|Réinitialiser le mot de passe d'Admin ?|Reset the Admin password?
q.mdp.x|Vous en choisirez un nouveau avec un code d'initialisation. Vos appareils et leurs comptes ne changent pas.|You'll choose a new one with a setup code. Your devices and their accounts don't change.
q.mdp.o|Réinitialiser|Reset
q.quit.t|Fermer l'icône de KyberNow Station ?|Close the KyberNow Station icon?
q.quit.x|La Station peut rester en marche : vos appareils pourront toujours se connecter.|The Station can keep running: your devices can still connect.
q.quit.o|Laisser la Station en marche|Keep the Station running
q.quit.n|Arrêter aussi la Station|Also stop the Station
q.lredem.t|Redémarrer la Station de {n} ?|Restart the Station on {n}?
q.lredem.x|iPhone de Camille est connecté. Sa session sera coupée.|Camille's iPhone is connected. Its session will be cut off.
q.lredem.o|Redémarrer quand même|Restart anyway
q.annuler|Annuler|Cancel

lk.vos|Vos ordinateurs|Your computers
lk.nb|Deux en ligne, un hors ligne|Two online, one offline
lk.session|En session sur {n}|In session on {n}
lk.mesures|8,6 ms · 120 i/s · 55 Mbit/s|8.6 ms · 120 fps · 55 Mbit/s
lk.hors|Aucun ordinateur en ligne|No computer online
lk.horsT|Vérifiez votre réseau, ou réveillez-en un.|Check your network, or wake one up.
lk.vu|Vu hier à 23 h 10|Last seen yesterday at 23:10
lk.vua|Vu il y a 5 min|Last seen 5 min ago
lk.enligne|En ligne|Online
lk.prete|Prêté à Sam jusqu'à 18 h|Lent to Sam until 18:00
lk.connecter|Se connecter|Connect
lk.connexion|Connexion…|Connecting…
lk.reveiller|Réveiller|Wake
lk.reveil|Réveil…|Waking…
lk.par|Demande envoyée par {n}|Request sent by {n}
lk.reprendre|Reprendre|Take back
lk.afficher|Afficher|Show
lk.fin|Se déconnecter|Disconnect
lk.cmd|Commandes de la session|Session controls
lk.titres|Derniers jeux et apps|Recent games and apps
lk.sur|Sur {n}|On {n}
lk.ouvrir|Ouvrir KyberNow Link|Open KyberNow Link
lk.ajouter|Ajouter ou rejoindre|Add or join
lk.plus|Compte, réglages, quitter|Account, settings, quit
lk.maj|KyberNow Link 0.91 est prête|KyberNow Link 0.91 is ready
lk.majT|Elle s'installe en un clic. L'app se rouvre ensuite.|It installs in one click. The app then reopens.
lk.dem|Continuer la session ici ?|Continue the session here?
lk.demT|{n} s'affiche sur iPhone de Camille. L'image passera sur cet écran.|{n} is on Camille's iPhone. The picture will move to this screen.
lk.demP|Demande de Camille|Request from Camille
lk.une|Accepter une fois|Accept once
lk.toujours|Toujours accepter|Always accept
lk.plein|Plein écran|Full screen
lk.souris|Souris|Mouse
lk.souris3|Auto;Bureau;Jeux|Auto;Desktop;Games
lk.hdr|HDR|HDR
lk.stats|Statistiques|Statistics
lk.racc|Raccourcis|Shortcuts
lk.recgo|Enregistrer la session|Record the session
lk.recstop|Arrêter l'enregistrement (02:14)|Stop recording (02:14)
lk.son|Garder le son|Keep sound
lk.profil|Profil|Profile
lk.profils|Jeu;Bureau;Max;Auto|Game;Desktop;Max;Auto
lk.regler|Réglages de l'ordinateur|Computer settings
lk.admin|Ouvrir Admin|Open Admin
lk.redem|Redémarrer la Station|Restart the Station
lk.smaj|Mettre à jour la Station (0.91)|Update the Station (0.91)
lk.add|Ajouter un ordinateur ou une console|Add a computer or a console
lk.join|Rejoindre avec un code|Join with a code
lk.joinT|Un partage, ou un ordinateur qu'on vous prête|A share, or a computer someone lends you
lk.addT|Sur ce réseau, par compte ou par adresse|On this network, by account or by address
lk.compte|Compte : Camille|Account: Camille
lk.changer|Changer de compte|Switch account
lk.gerer|Gérer le compte|Manage account
lk.sortir|Se déconnecter du compte|Sign out
lk.app|Réglages de l'app|App settings
lk.verif|Rechercher des mises à jour|Check for updates
lk.quitter|Quitter KyberNow Link|Quit KyberNow Link
lk.quitterT|Les sessions en cours se terminent.|Sessions in progress will end.

nt.emprunt|Sam veut emprunter l'ordinateur|Sam wants to borrow the computer
nt.empruntT|Jusqu'à 18 h, avec son compte Steam.|Until 18:00, with their Steam account.
nt.invite|Nadia demande à rejoindre|Nadia asks to join
nt.inviteT|Partage de l'écran 1 · hors de chez vous|Sharing display 1 · away from home
nt.rec|L'enregistrement est prêt|The recording is ready
nt.recT|42 min, dans Vidéos › KyberNow.|42 min, in Videos › KyberNow.
nt.recA|Voir la vidéo|Watch the video
nt.maj|KyberNow Station 0.91 est prête|KyberNow Station 0.91 is ready
nt.majT|Environ une minute. Personne n'est connecté.|About a minute. Nobody is connected.
nt.majA|Mettre à jour|Update
nt.majB|Plus tard|Later
nt.lmaj|Mise à jour de la Station de {n}|Station update for {n}
nt.lmajT|La version 0.91 est prête. Environ une minute ; une session en cours sera coupée.|Version 0.91 is ready. About a minute; a session in progress will be cut off.
nt.ferme|KyberNow Link est toujours là|KyberNow Link is still here
nt.ferme.win|Vos ordinateurs vous attendent près de l'horloge, sous la flèche ^ si Windows a rangé l'icône.|Your computers are waiting next to the clock, under the ^ arrow if Windows tucked the icon away.
nt.ferme.mac|Vos ordinateurs vous attendent dans la barre des menus.|Your computers are waiting in the menu bar.
nt.ferme.kde|Vos ordinateurs vous attendent près de l'horloge.|Your computers are waiting next to the clock.
nt.ferme.gnome|Vos ordinateurs vous attendent en haut de l'écran.|Your computers are waiting at the top of the screen.
nt.fermeA|Quitter plutôt|Quit instead
nt.fermer|Fermer la notification|Dismiss the notification
nt.now|maintenant|now

mb.menus|Fichier;Édition;Présentation;Fenêtre;Aide|File;Edit;View;Window;Help
mb.date|lun. 28 déc.|Mon 28 Dec
mb.dateW|28/12/2026|28/12/2026
mb.icone|Icône de KyberNow {n} : {e}|KyberNow {n} icon: {e}
mb.enligne|{n} — En ligne|{n} — Online
mb.horsligne|{n} — Hors ligne|{n} — Offline
mb.vconnecter|Se connecter (Jeu)|Connect (Game)
mb.reglages|Réglages|Settings
mb.srs|Souris du bureau|Desktop mouse
mb.srj|Souris des jeux|Game mouse
mb.epingler|Désépingler|Unpin
mb.majs|Mises à jour|Updates
mb.dossier|Ouvrir le dossier des vidéos|Open the videos folder
mb.stitre|Station en marche|Station running
mb.sarret|Station arrêtée|Station stopped

o.cas|Cas|Case
ca.dem|Demandes|Requests
ca.distance|Admin ouvert à distance|Admin open remotely
ca.attente|Redémarrage en attente|Restart pending
ca.relais|Relais injoignable|Relay unreachable
ca.autor|Autorisation manquante|Missing permission
ca.hote|Votre session|Your session
ca.invite|Invité d'un partage|Guest of a share
ca.ami|Ordinateur emprunté|Borrowed computer
av.distance|Admin est ouvert à distance par Camille|Admin is open remotely by Camille
av.distanceT|Par KyberNow Share. Ce n'est pas normal ? Coupez « Admin à distance » dans Admin, Hors de chez vous.|Through KyberNow Share. Not expected? Turn off “Remote Admin” in Admin, Away from home.
av.attente|Redémarrage en attente|Restart pending
av.attenteT|Pour appliquer les comptes. La Station redémarrera toute seule à la fin de la session en cours.|To apply the accounts. The Station will restart by itself when the current session ends.
av.relais|Le relais ne répond pas|The relay isn't answering
av.relaisT|Chez vous, rien ne change. Hors de chez vous, vos appareils devront attendre son retour.|At home, nothing changes. Away from home, your devices will have to wait until it's back.
av.autor|Il manque une autorisation|A permission is missing
av.autorT|Sans l'enregistrement de l'écran, vos appareils ne reçoivent pas l'image de ce Mac.|Without screen recording, your devices don't receive this Mac's picture.
av.autorB|Ouvrir Réglages Système|Open System Settings
av.code|Code d'initialisation|Setup code
av.codeT|Saisissez-le quand Admin s'ouvre, pour choisir un nouveau mot de passe.|Enter it when Admin opens, to choose a new password.
av.codeB|Copier le code|Copy the code
pp.demande|Demande à rejoindre · hors de chez vous|Asks to join · away from home
pp.kbm|Clavier et souris|Keyboard and mouse
pp.jkbm|Joueur, clavier et souris|Player, keyboard and mouse
pp.donnerK|Donner le clavier et la souris|Give the keyboard and mouse
pp.reprendreK|Reprendre le clavier et la souris|Take back the keyboard and mouse
lk.invite|Invité sur PC de Sam|Guest on Sam's PC
lk.inviteT|Spectateur · 11,2 ms · 60 i/s|Viewer · 11.2 ms · 60 fps
lk.quitterP|Quitter le partage|Leave the share
lk.ami|Prêté par Sam|Lent by Sam
lk.amiT|Encore 1 h 12 · 11,2 ms · 60 i/s|1 h 12 min left · 11.2 ms · 60 fps
lk.rendre|Rendre l'ordinateur|Give the computer back

pi.titre|Les icônes, au pixel|The icons, pixel by pixel
pi.texte|Station : la moitié du haut. Link : la moitié du bas. Le signe d'état se pose dans l'autre moitié, donc jamais au même endroit pour les deux produits.|Station: the top half. Link: the bottom half. The state sign sits in the other half, so it's never in the same place for the two products.
pi.etats|États|States
pi.agrandi|16 px agrandis dix fois|16 px, ten times larger
pi.app|Icônes d'app|App icons
pi.appT|Sous 32 px, deux aplats remplacent les facettes.|Below 32 px, two flat areas replace the facets.
pi.mac|Mac, 18 pt|Mac, 18 pt
`;
const FR={},EN={},U='\u202f',N='\u00a0',mes=s=>s.replace(/(\d) (ms|Mbit|Hz|Mo|MB|h|min|pt|px|fps|i\/s)(?![a-z])/g,'$1'+N+'$2').replace(/ h (\d)/g,' h'+N+'$1').replace(/\u00a0h (\d)/g,N+'h'+N+'$1').replace(/ × /g,N+'×'+N).replace(/'/g,'’');
const typo=s=>mes(s).replace(/ ([;!?])/g,U+'$1').replace(/ ([:»])/g,N+'$1').replace(/« /g,'«'+N);
for(const l of X.trim().split('\n')){if(!l)continue;const[k,f,e]=l.split('|');FR[k]=typo(f);EN[k]=mes(e)}
TEXTES.fr.systeme=FR;TEXTES.en.systeme=EN;
window.yt=(k,p)=>{let s=(langue()==='en'?EN:FR)[k]??`[${k}]`;if(p)for(const n in p)s=s.replaceAll(`{${n}}`,p[n]);return s};
window.yl=(k)=>yt(k).split(';').map(s=>s.trim());
}
