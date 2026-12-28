/* Démarrage, KyberNow Link OS, console portable. Une ligne : clé | français | anglais. {x} : valeur donnée par la scène. */
{
const L=`
o.app|Appareil|Device
o.iphone|iPhone|iPhone
o.ipad|iPad|iPad
o.android|Android|Android
o.appletv|Apple TV|Apple TV
o.androidtv|Android TV|Android TV
o.lg|LG|LG
o.ordi|Ordinateur|Computer
o.dep|Départ|Start
o.normal|Ouverture normale|Normal start
o.premier|Première ouverture|First start
o.titre|Depuis un titre ou un raccourci|From a title or a shortcut
o.lent|Démarrage lent|Slow start
o.vue|Vue|View
o.film|Animation|Animation
o.sup|Superposition|Overlay
o.vit|Vitesse|Speed
o.v1|Réelle|Real
o.v4|Ralentie 5 fois|5 times slower
o.jouer|Rejouer|Play again
o.coupe|Côte à côte|Side by side
o.diff|Différence|Difference
o.decale|Décaler de 2 px|Shift by 2 px
fr.sys|Image du système|System image
fr.fixe|Fixe|Still
fr.rien|Rien encore|Nothing yet
fr.app|L’app, {n} ms|The app, {n} ms
fr.appS|L’app, {n} s|The app, {n} s
fr.attente|Selon la connexion|Depends on the connection
fr.image|L’image arrive|The picture arrives
fr.aria|Les images du démarrage|The startup frames
f.titre|Ce que montre le système|What the system shows
f.nature|Nature|Kind
f.place|Place|Position
f.taille|À produire|To produce
f.regle|Règle|Rule
f.puis|Puis l’app|Then the app
f.iphone.nature|Une image fixe, sans texte ni animation|A still image, with no text or animation
f.iphone.place|Au centre de la zone sûre|Centred in the safe area
f.iphone.taille|Bloc de 150 pt, en 2x et 3x, clair et sombre|150 pt block, at 2x and 3x, light and dark
f.iphone.regle|Suit le thème du système, pas celui choisi dans l’app|Follows the system theme, not the one chosen in the app
f.iphone.puis|Le bloc s’allume et monte à sa place|The block lights up and moves to its place
f.ipad.nature|Une image fixe, sans texte ni animation|A still image, with no text or animation
f.ipad.place|Au centre, debout comme couché|Centred, in portrait and landscape
f.ipad.taille|Bloc de 200 pt, en 2x, clair et sombre|200 pt block, at 2x, light and dark
f.ipad.regle|La même image pour toutes les tailles de fenêtre|The same image for every window size
f.ipad.puis|Le bloc s’allume et part à gauche|The block lights up and moves to the left
f.android.nature|Une icône sur un fond uni, depuis Android 12|An icon on a plain colour, since Android 12
f.android.place|Au centre de l’écran|In the middle of the screen
f.android.taille|Icône de 288 dp, bloc de 132 dp dans le cercle visible de 192 dp|288 dp icon, 132 dp block inside the visible 192 dp circle
f.android.regle|Android 10 et 11 : la même icône en fond de fenêtre|Android 10 and 11: the same icon as the window background
f.android.puis|Le bloc s’allume et monte à sa place|The block lights up and moves to its place
f.appletv.nature|Une image fixe, toujours sombre|A still image, always dark
f.appletv.place|Au centre de l’écran|In the middle of the screen
f.appletv.taille|Bloc de 440 px en 1080p, et le double en 4K|440 px block in 1080p, twice that in 4K
f.appletv.regle|Aujourd’hui l’écran de lancement est vide|Today the launch screen is empty
f.appletv.puis|Le bloc s’allume et part à gauche|The block lights up and moves to the left
f.androidtv.nature|Une icône sur un fond uni, toujours sombre|An icon on a plain colour, always dark
f.androidtv.place|Au centre de l’écran|In the middle of the screen
f.androidtv.taille|Icône de 288 dp, bloc de 132 dp|288 dp icon, 132 dp block
f.androidtv.regle|Android 10 et 11 : la même icône en fond de fenêtre|Android 10 and 11: the same icon as the window background
f.androidtv.puis|Le bloc s’allume, grandit et part à gauche|The block lights up, grows and moves to the left
f.lg.nature|Une image plein écran, toujours sombre|A full-screen image, always dark
f.lg.place|Déjà à sa place sur l’accueil|Already at its place on the home screen
f.lg.taille|Un PNG de 1920 × 1080|One 1920 × 1080 PNG
f.lg.regle|Aucun mouvement : le bloc ne bouge pas|No movement: the block stays where it is
f.lg.puis|Le bloc s’allume sur place|The block lights up in place
f.ordi.nature|Rien : ni Windows, ni macOS, ni Linux ne montre d’image|Nothing: Windows, macOS and Linux show no image
f.ordi.place|La fenêtre s’ouvre avec le bloc à sa place|The window opens with the block in place
f.ordi.taille|Aucune image|No image
f.ordi.regle|La fenêtre reste cachée jusqu’à sa première image|The window stays hidden until its first picture
f.ordi.puis|Le bloc s’allume sur place|The block lights up in place
s.titre|La même image, deux fois|The same picture, twice
s.texte|À gauche, l’image fixe. À droite, la première image de l’app. Déplacez la coupe : rien ne doit bouger.|On the left, the still image. On the right, the app’s first picture. Move the cut: nothing should shift.
s.diff|Les pixels identiques sont noirs. Le moindre décalage dessine un contour clair.|Identical pixels are black. The slightest shift draws a bright outline.
s.cree|L’image fixe est tirée de l’app elle-même, comme aujourd’hui pour Link OS. On ne la redessine jamais à la main.|The still image is exported by the app itself, as Link OS does today. It is never redrawn by hand.
s.coupe|Coupe entre les deux images|Cut between the two pictures
s.sys|Image du système|System image
s.app|Première image de l’app|First picture of the app
s.sans|Pas d’image du système sur ordinateur : il n’y a rien à superposer.|No system image on a computer: there is nothing to overlay.
b.normal|Le bloc s’allume, le trait passe, la dernière image de votre ordinateur arrive. Rien n’attend la fin : un appui compte dès que l’accueil se voit.|The block lights up, the line runs through it and your computer’s last picture arrives. Nothing waits for the end: a press counts as soon as the home screen shows.
b.premier|Aucun ordinateur encore : le bloc reste éteint, et l’accueil dit comment ajouter le premier.|No computer yet: the block stays off, and the home screen says how to add the first one.
b.titre|Pas d’accueil : le bloc reste au centre, le trait suit la connexion et l’image s’ouvre.|No home screen: the block stays in the middle, the line follows the connection and the picture opens.
b.lent|Pendant 2 s, l’image fixe reste telle quelle. Ensuite, l’app dit ce qu’elle fait. Après 8 s, elle propose d’entrer sans attendre.|For 2 s the still image stays as it is. Then the app says what it is doing. After 8 s, it offers to go in without waiting.
l.lecture|Lecture de vos ordinateurs…|Reading your computers…
l.long|C’est plus long que d’habitude.|This is taking longer than usual.
l.entrer|Ouvrir sans attendre|Open without waiting
l.journal|Envoyer le journal|Send the log
w.etape|Bienvenue|Welcome
w.titre|Votre ordinateur, sur tous vos appareils|Your computer, on all your devices
w.texte|Jouez, travaillez et retrouvez votre bureau depuis un autre écran, comme si vous étiez devant.|Play, work and get back to your desktop from another screen, as if you were sitting in front of it.
w.suite|Continuer|Continue
w.passer|Passer|Skip
kb.aide|Un clavier physique marche aussi.|A physical keyboard works too.
kb.maj|Majuscule|Shift
kb.eff|Effacer|Delete
kb.esp|Espace|Space
kb.num|123|123
kb.abc|abc|abc
kb.voir|Afficher|Show
kb.cacher|Cacher|Hide
kb.car|{n} caractères|{n} characters
g.choisir|Choisir|Select
g.retour|Retour|Back
g.suite|Continuer|Continue
g.maintenir|Maintenir : favori|Hold: favourite
g.ordi|Votre ordinateur|Your computer
g.ajouter|Ajouter|Add
g.code|Code|Code
g.profil|Profil|Profile
g.app|Réglages de l’app|App settings
g.boitier|Réglages du boîtier|Box settings
g.veille|Veille|Standby
g.changer|Changer|Change
g.aria|Les boutons de votre manette|Your controller’s buttons
g.reveiller|Réveiller|Wake
g.connecter|Se connecter|Connect
x.menu|Menu|Menu
x.guide|Guide|Guide
x.entree|Entrée|Enter
x.echap|Échap|Esc
x.ok|OK|OK
x.retour|Retour|Back
lo.pas|{i} sur 5|{i} of 5
lo.p0|Manette|Controller
lo.p1|Langue|Language
lo.p2|Réseau|Network
lo.p3|Boîtier|Box
lo.p4|Ordinateur|Computer
c.titre|Préparez la carte|Prepare the card
c.texte|KyberNow Link OS démarre votre Raspberry Pi directement sur KyberNow Link. Comptez une carte microSD de 8 Go ou plus, et un ordinateur pour l’écrire.|KyberNow Link OS starts your Raspberry Pi straight into KyberNow Link. You need a microSD card of 8 GB or more, and a computer to write it.
c.modele|Votre Raspberry Pi|Your Raspberry Pi
c.pi5|Pi 5, 500|Pi 5, 500
c.pi4|Pi 4, 400|Pi 4, 400
c.pi3|Pi 3|Pi 3
c.image|Image|Picture
c.maj|Mise à jour|Updates
c.pyro|PyroWave|PyroWave
c.pi5.image|Jusqu’à 4K à 60 Hz en HEVC, 1080p en H.264|Up to 4K at 60 Hz in HEVC, 1080p in H.264
c.pi4.image|Jusqu’à 4K à 60 Hz en HEVC, 1080p en H.264|Up to 4K at 60 Hz in HEVC, 1080p in H.264
c.pi3.image|En H.264, 1080p au plus|H.264, 1080p at most
c.pi5.maj|Depuis le boîtier, avec retour à l’ancienne version|From the box, with a way back to the old version
c.pi4.maj|Depuis le boîtier, avec retour à l’ancienne version|From the box, with a way back to the old version
c.pi3.maj|En réécrivant la carte|By writing the card again
c.pi5.pyro|Proposé si la puce le permet|Offered if the chip allows it
c.pi4.pyro|Non|No
c.pi3.pyro|Non|No
c.prevu|C’est ce que permettent ces puces. KyberNow Link OS n’a pas encore été essayé sur une vraie carte.|This is what these chips allow. KyberNow Link OS has not been tried on a real board yet.
c.e1|Ouvrez Raspberry Pi Imager|Open Raspberry Pi Imager
c.e1T|C’est l’outil gratuit de Raspberry Pi, pour Windows, Mac et Linux. Dans ses réglages, collez ce dépôt : KyberNow Link OS apparaît dans la liste.|It is Raspberry Pi’s free tool, for Windows, Mac and Linux. In its settings, paste this repository: KyberNow Link OS appears in the list.
c.copier|Copier l’adresse|Copy the address
c.copie|Adresse copiée|Address copied
c.e2|Choisissez trois choses|Choose three things
c.v1|Appareil|Device
c.v2|Système|System
c.v3|Stockage|Storage
c.v3x|votre carte microSD|your microSD card
c.e2T|Tout ce que contient la carte sera effacé. Si l’outil propose de personnaliser le système, passez : tout se règle à l’écran du Raspberry Pi.|Everything on the card will be erased. If the tool offers to customise the system, skip it: everything is set up on the Raspberry Pi’s screen.
c.e3|Branchez et allumez|Plug in and switch on
c.e3T|La carte dans le Raspberry Pi, la télé sur la prise HDMI la plus proche de l’alimentation, un câble réseau si vous pouvez.|Put the card in the Raspberry Pi, the TV in the HDMI port closest to the power supply, and a network cable if you can.
c.fichier|Télécharger l’image|Download the image
c.fichierT|{f}, pour l’écrire avec un autre outil|{f}, to write it with another tool
c.petite|La carte est refusée ?|Is the card refused?
c.petiteT|L’outil refuse une carte trop petite : KyberNow Link OS garde deux versions côte à côte, et il lui faut 8 Go.|The tool refuses a card that is too small: KyberNow Link OS keeps two versions side by side and needs 8 GB.
c.g4|4 Go|4 GB
c.g8|8 Go|8 GB
c.g32|32 Go|32 GB
c.non|Trop petite : elle ne peut pas être écrite.|Too small: it can’t be written.
c.oui|Elle convient. Tout l’espace libre servira à vos réglages et aux mises à jour.|It fits. All the free space will hold your settings and updates.
c.taille|Taille de votre carte|Size of your card
c.site|KyberNow Link OS|KyberNow Link OS
bo.attente|Recherche du réseau…|Looking for the network…
bo.essai|Essai de la {v}…|Trying {v}…
bo.retour|La {v} n’a pas démarré. Retour à la {a}…|{v} did not start. Going back to {a}…
bo.arret|Vous pouvez débrancher le boîtier.|You can unplug the box.
m.titre|Branchez ou associez une manette|Plug in or pair a controller
m.titre2|Plug in or pair a controller|Branchez ou associez une manette
m.texte|En Bluetooth, tenez son bouton d’association : elle apparaît ici, sans code.|Over Bluetooth, hold its pairing button: it shows up here, with no code.
m.xb|Manette Xbox|Xbox controller
m.xbT|Le petit bouton près de la prise USB, trois secondes|The small button near the USB port, for three seconds
m.ds|DualSense, DualShock 4|DualSense, DualShock 4
m.dsT|Create (ou Share) et PS ensemble|Create (or Share) and PS together
m.sw|Switch Pro|Switch Pro
m.swT|SYNC, sur la tranche du haut|SYNC, on the top edge
m.au|8BitDo et les autres|8BitDo and others
m.auT|Mode X ou S, puis Pair|X or S mode, then Pair
m.ou|Ou bien|Or
m.usb|Une manette en USB|A USB controller
m.usbT|Elle marche tout de suite.|It works at once.
m.tele|La télécommande de la télé|The TV remote
m.teleT|Les flèches et OK suffisent ici, si la télé a le HDMI-CEC.|Arrows and OK are enough here, if the TV has HDMI-CEC.
m.clav|Un clavier|A keyboard
m.clavT|Les flèches et Entrée.|Arrows and Enter.
m.cherche|Recherche d’une manette…|Looking for a controller…
m.trouve|{n}, joueur 1|{n}, player 1
m.sans|Continuer sans manette|Continue without a controller
la.titre|Choisissez votre langue|Choose your language
la.titre2|Choose your language|Choisissez votre langue
la.pays|Pays|Country
la.fuseau|Fuseau horaire|Time zone
la.aide|Le Wi-Fi, l’heure et le clavier suivent le pays.|Wi-Fi, time and keyboard follow the country.
la.fr|Français|Français
la.en|English|English
r.titre|Reliez le boîtier à votre réseau|Connect the box to your network
r.texte|Le même réseau que votre ordinateur, si possible par câble.|The same network as your computer, by cable if you can.
r.cable|Relié par câble|Connected by cable
r.cableT|1 Gbit/s, le plus sûr pour jouer|1 Gbit/s, the best choice for gaming
r.wifi|Utiliser le Wi-Fi|Use Wi-Fi
r.reseaux|Réseaux Wi-Fi|Wi-Fi networks
r.mdp|Mot de passe|Password
r.ouvert|Ouvert|Open
r.relie|Relié|Connected
r.encore|Chercher à nouveau|Search again
r.passer|Passer, je brancherai un câble|Skip, I’ll plug in a cable
r.tel|Avec votre téléphone|With your phone
r.aucun|Aucun réseau trouvé|No network found
r.aucunT|Rapprochez le boîtier de votre box, ou branchez un câble. Vous pourrez aussi le faire plus tard, dans les réglages du boîtier.|Move the box closer to your router, or plug in a cable. You can also do it later, in the box settings.
r.mdpT|Mot de passe de {n}|Password for {n}
r.faux|Ce mot de passe est refusé. Vérifiez les majuscules.|That password was refused. Check the capital letters.
r.telT|Tapez le mot de passe sur votre téléphone|Type the password on your phone
r.tel1|Scannez ce code : votre téléphone rejoint le boîtier, pour quelques minutes.|Scan this code: your phone joins the box for a few minutes.
r.tel2|Choisissez votre réseau et tapez son mot de passe.|Choose your network and type its password.
r.tel3|Le boîtier s’y connecte, et votre téléphone revient au sien.|The box connects to it, and your phone goes back to its own.
r.telN|Réseau du boîtier : KyberNow-7F2A|Box network: KyberNow-7F2A
u.titre|Où se trouve ce boîtier ?|Where is this box?
u.texte|Vous pourrez changer d’avis dans ses réglages, ou en tenant Start trois secondes.|You can change your mind in its settings, or by holding Start for three seconds.
u.salon|Au salon|In the living room
u.salonT|Branché à la télé, à la manette ou à la télécommande. Les textes se lisent du canapé.|Plugged into the TV, with a controller or the remote. Text is readable from the sofa.
u.bureau|Au bureau|At a desk
u.bureauT|Sur un écran de bureau, au clavier et à la souris.|On a desktop screen, with a keyboard and a mouse.
u.nom|Nom du boîtier|Name of the box
u.nomT|C’est sous ce nom que la télé et votre ordinateur le verront.|The TV and your computer will see it under this name.
u.n0|Salon|Living room
u.n1|Bureau|Desk
p.titre|Ajoutez votre ordinateur|Add your computer
p.texte|KyberNow Station doit y être installé et ouvert.|KyberNow Station must be installed and open on it.
p.trouve|Trouvé sur votre réseau|Found on your network
p.ajouter|Ajouter|Add
p.compte|Ou connectez votre compte|Or sign in to your account
p.compteT|Scannez avec votre téléphone, ou allez sur share.kybernow.app/tv. Tous vos ordinateurs arrivent d’un coup.|Scan with your phone, or go to share.kybernow.app/tv. All your computers arrive at once.
p.tard|Plus tard|Later
p.code|Code d’un ami|A friend’s code
p.compare|Comparez ce code|Compare this code
p.compareT|Le même code s’affiche sur {n}. S’il est identique, acceptez-y ce boîtier.|The same code shows on {n}. If it matches, accept this box there.
p.attente|En attente de {n}…|Waiting for {n}…
p.fait|{n} est ajouté|{n} has been added
p.annuler|Annuler|Cancel
p.rien|Aucun ordinateur trouvé|No computer found
p.rienT|Sans réseau, le boîtier ne peut rien trouver. Revenez au réseau, ou finissez sans ordinateur.|Without a network, the box can’t find anything. Go back to the network, or finish without a computer.
p.reseau|Revenir au réseau|Back to the network
p.finir|Finir sans ordinateur|Finish without a computer
z.titre|Bienvenue|Welcome
z.texte|Installez KyberNow Station sur l’ordinateur à rejoindre, puis ajoutez-le ici.|Install KyberNow Station on the computer you want to reach, then add it here.
z.vide|Aucun ordinateur pour l’instant|No computer yet
d.titre|Réglages du boîtier|Box settings
d.usage|Usage|Use
d.reseau|Réseau|Network
d.manettes|Manettes|Controllers
d.ecran|Écran|Display
d.son|Son|Sound
d.maj|Mise à jour|Update
d.langue|Langue et pays|Language and country
d.compte|Comptes|Accounts
d.avance|Avancé|Advanced
d.eteindre|Éteindre|Power
d.usageE|Salon, à la manette|Living room, controller
d.usageB|Bureau, clavier et souris|Desk, keyboard and mouse
d.reseauE|Câble, 1 Gbit/s|Cable, 1 Gbit/s
d.reseauN|Aucun réseau|No network
d.manettesE|1 manette|1 controller
d.ecranE|4K à 60 Hz|4K at 60 Hz
d.sonE|HDMI 5.1|HDMI 5.1
d.langueE|Français, France|English, United Kingdom
d.compteE|Camille|Camille
d.avanceE|SSH éteint|SSH off
d.eteindreE|Veille, redémarrer, éteindre|Standby, restart, power off
d.usageA|Au salon, tout se fait à la manette et les textes sont grands. Au bureau, Link remplit l’écran, au clavier et à la souris.|In the living room, everything works with a controller and text is large. At a desk, Link fills the screen, with keyboard and mouse.
d.usageL|Interface|Interface
d.us0|Salon|Living room
d.us1|Bureau|Desk
d.nomA|Le nom vu par la télé et par vos ordinateurs|The name the TV and your computers see
d.reseauA|Le câble sert dès qu’il est branché. Sinon, le Wi-Fi.|The cable is used as soon as it is plugged in. Wi-Fi otherwise.
d.wifi|Choisir un réseau Wi-Fi|Choose a Wi-Fi network
d.wifiA|Quatre réseaux à portée|Four networks in range
d.adresse|Adresse du boîtier|Address of the box
d.manettesA|Jusqu’à quatre, en USB ou en Bluetooth.|Up to four, over USB or Bluetooth.
d.associer|Associer une manette|Pair a controller
d.associerA|Acceptée sans code tant que cette page est ouverte|Accepted without a code while this page is open
d.joueur|Joueur 1|Player 1
d.ecranA|La sortie HDMI du Raspberry Pi va jusqu’à 4K à 60 Hz. La fréquence variable n’existe pas ici.|The Raspberry Pi’s HDMI output goes up to 4K at 60 Hz. Variable refresh rate is not available here.
d.mode|Définition et fréquence|Resolution and refresh rate
d.modeA|Prend effet au prochain démarrage|Takes effect at the next start
d.m0|Auto|Auto
d.m1|4K à 60 Hz|4K at 60 Hz
d.m2|1080p à 120 Hz|1080p at 120 Hz
d.m3|1080p à 60 Hz|1080p at 60 Hz
d.cec|Télécommande de la télé|TV remote
d.cecA|Elle commande le boîtier, qui allume et endort la télé (HDMI-CEC)|It controls the box, which wakes the TV and puts it to sleep (HDMI-CEC)
d.sonA|Le son sort par la prise HDMI, vers la télé ou l’ampli.|Sound goes out through HDMI, to the TV or the amplifier.
d.voies|Haut-parleurs|Speakers
d.allumage|Son au démarrage|Startup sound
d.allumageA|Quelques notes quand le bloc s’allume|A few notes when the block lights up
d.langueA|Le Wi-Fi, l’heure et le clavier suivent le pays.|Wi-Fi, time and keyboard follow the country.
d.compteA|Vos ordinateurs vous suivent d’un appareil à l’autre.|Your computers follow you from one device to another.
d.deco|Se déconnecter du compte|Sign out
d.decoA|Les ordinateurs ajoutés ici restent|Computers added here stay
d.avanceA|Pour qui veut aller plus loin.|For those who want to go further.
d.ssh|Accès SSH|SSH access
d.sshA|Par clé seulement, jamais par mot de passe|By key only, never by password
d.journal|Envoyer le journal|Send the log
d.journalA|Un code à scanner, et votre téléphone le reçoit|A code to scan, and your phone receives it
d.version|Version|Version
d.eteindreA|La veille garde la télé éteinte et réveille le boîtier d’un appui.|Standby keeps the TV off and a press wakes the box.
d.mveille|Mettre en veille|Go to standby
d.redem|Redémarrer|Restart
d.arret|Éteindre le boîtier|Power off the box
d.arretT|Éteindre le boîtier ?|Power off the box?
d.arretA|Pour le rallumer, il faudra débrancher puis rebrancher son alimentation.|To switch it back on, you will have to unplug its power supply and plug it back in.
d.redemT|Redémarrer le boîtier ?|Restart the box?
d.redemA|Il revient tout seul, avec tous vos réglages.|It comes back by itself, with all your settings.
d.oui.arret|Éteindre|Power off
d.oui.redem|Redémarrer|Restart
d.non|Annuler|Cancel
d.main|Allumé|On
d.coupe|Coupé|Off
v.a|En service|Running
v.b0|À côté : la {v}|Alongside: {v}
v.prete|Prête à essayer|Ready to try
v.texte|La nouvelle version s’installe à côté de l’actuelle. Au redémarrage, le boîtier l’essaie. Si elle ne démarre pas, il revient à celle-ci tout seul.|The new version installs next to the current one. When the box restarts, it tries it. If it does not start, the box goes back to this one by itself.
v.garde|Vos ordinateurs, le Wi-Fi, les manettes et vos réglages restent.|Your computers, Wi-Fi, controllers and settings stay.
v.go|Redémarrer sur la {v}|Restart on {v}
v.tard|Plus tard|Later
v.ok|La {v} est installée|{v} is installed
v.okT|La {a} reste à côté, au cas où.|{a} stays alongside, just in case.
v.rate|La {v} n’a pas démarré|{v} did not start
v.rateT|Le boîtier est revenu à la {a}. Rien n’a été perdu. La {v} ne sera pas proposée de nouveau.|The box went back to {a}. Nothing was lost. {v} won’t be offered again.
v.revenir|Revenir à la {v}|Go back to {v}
v.revenirA|Le boîtier redémarre sur l’ancienne version|The box restarts on the old version
v.aband|Abandonnée|Dropped
v.auto|Télécharger les nouvelles versions|Download new versions
v.autoA|L’installation attend toujours votre accord|Installing always waits for you
v.chercher|Chercher une version|Check for a version
v.chercherA|Dernière vérification : à l’instant|Last check: just now
v.jour|À jour|Up to date
v.e.prete|{v} prête|{v} ready
v.e.rate|{v} n’a pas démarré|{v} did not start
v.pi3|Un Raspberry Pi 3 se met à jour en réécrivant la carte.|A Raspberry Pi 3 is updated by writing the card again.
k.titre|Réglages de l’app|App settings
k.ordi|{n}|{n}
k.boutons|Boutons de la console|Console buttons
k.boutonsE|Ce que fait chaque commande|What each control does
k.boutonsA|En session, tout va à l’ordinateur sauf la combinaison du menu.|In a session, everything goes to the computer except the menu combination.
k.interface|Interface|Interface
k.interfaceE|Portable|Handheld
k.interfaceA|Auto passe à l’interface de la télé dès que la console est branchée sur un grand écran.|Auto switches to the TV interface as soon as the console is plugged into a large screen.
k.i0|Auto|Auto
k.i1|Bureau|Desktop
k.i2|Portable|Handheld
k.i3|Salon|Living room
k.reprise|Après une veille|After sleep
k.repriseA|Reprendre la session au réveil de la console|Resume the session when the console wakes up
k.general|Général|General
k.generalE|Français|English
k.compte|Comptes|Accounts
k.compteE|Camille|Camille
k.maj|Mise à jour|Update
k.majE|0.90, à jour|0.90, up to date
k.majA|KyberNow Link se met à jour par son paquet Flatpak, en mode Bureau.|KyberNow Link is updated through its Flatpak package, in Desktop mode.
k.b1|Sticks, croix, A B X Y, L et R|Sticks, D-pad, A B X Y, L and R
k.b1T|La manette de votre ordinateur|Your computer’s controller
k.b2|Pavé tactile droit|Right touchpad
k.b2T|La souris ; appuyez pour cliquer|The mouse; press to click
k.b3|Écran tactile|Touchscreen
k.b3T|La souris ; un toucher en haut ouvre le menu|The mouse; a touch at the top opens the menu
k.b4|L1 + R1 + Start + Select|L1 + R1 + Start + Select
k.b4T|Le menu de la session|The session menu
k.b5|Touches arrière, L4 R4 L5 R5|Back buttons, L4 R4 L5 R5
k.b5T|Rien au départ. La console peut leur donner un bouton ou une touche.|Nothing at first. The console can give them a button or a key.
k.b6|Gyroscope|Gyroscope
k.b6T|Pas envoyé à l’ordinateur. La console peut le changer en souris.|Not sent to the computer. The console can turn it into a mouse.
k.vers|Changer dans la console|Change it on the console
k.versA|Ouvre la disposition des commandes de KyberNow Link|Opens KyberNow Link’s controller layout
k.versD|La console ouvre ses propres réglages.|The console opens its own settings.
o2.image|Image|Picture
o2.son|Son et micro|Sound and microphone
o2.commandes|Commandes|Controls
o2.connexion|Connexion|Connection
o2.veille|Veille et réveil|Sleep and wake
o2.imageE|1280 × 800 à 90 Hz|1280 × 800 at 90 Hz
o2.sonE|Auto|Auto
o2.commandesE|Manette Auto|Controller Auto
o2.connexionE|Directe, en Wi-Fi|Direct, over Wi-Fi
o2.veilleE|Réveil par le réseau|Wake over the network
o2.plus|Tous les réglages de cet ordinateur|All settings for this computer
o2.plusA|Applications, invités, prêt, enregistrements, mise à jour|Applications, guests, lending, recordings, updates
v2.reprise|Reprise de la session…|Resuming the session…
v2.repriseT|La console sort de veille|The console is waking up
v2.coupee|La session s’est arrêtée pendant la veille|The session stopped while the console was asleep
v2.coupeeT|{n} répond : vous pouvez reprendre où vous en étiez.|{n} is answering: you can pick up where you left off.
v2.reprendre|Reprendre|Resume
v2.accueil|Rester sur l’accueil|Stay on the home screen
q.dock|Écran de 3840 × 2160 à 60 Hz : interface de la télé|3840 × 2160 display at 60 Hz: TV interface
q.undock|Retour à l’interface de la console|Back to the console interface
q.menu|{c} ou le haut de l’écran : menu|{c} or the top of the screen: menu
q.ferme|{c} : fermer le menu|{c}: close the menu
q.fermeP|{c} : fermer le menu. B : revenir|{c}: close the menu. B: go back
i.fen|KyberNow Link|KyberNow Link
i.titre|KyberNow Link est installé|KyberNow Link is installed
i.texte|Ajoutez-le à la bibliothèque de la console : vous l’ouvrirez en mode Jeu, comme vos autres jeux.|Add it to the console’s library: you will open it in Game mode, like your other games.
i.e1|Dans Steam, ouvrez Jeux › Ajouter un jeu non-Steam|In Steam, open Games › Add a Non-Steam Game
i.e2|Cochez KyberNow Link, puis Ajouter|Tick KyberNow Link, then Add
i.e3|Revenez au mode Jeu : il est dans l’onglet Non-Steam|Go back to Game mode: it is in the Non-Steam tab
i.e4|Dans sa disposition de manette, prenez « Manette avec pavé tactile en souris »|In its controller layout, pick “Gamepad with Mouse Trackpad”
i.steam|Ouvrir Steam|Open Steam
i.ici|L’utiliser ici|Use it here
i.fait|Terminé|Done
i.rappel|Vous retrouverez ces étapes dans les réglages de l’app.|You will find these steps in the app settings.
i.jaq|Dans la bibliothèque|In the library
i.jaqT|L’affiche, la bannière et le logo viennent avec l’app.|The cover, the banner and the logo come with the app.
`.trim().split('\n').map(l=>l.split('|'));
window.TEXTES_D={fr:{},en:{}};for(const[k,f,e]of L){TEXTES_D.fr[k]=f;TEXTES_D.en[k]=e}
// Les situations de ces écrans, dans le choix « Situation » de la barre des maquettes.
const S={carte:['Préparer la carte','Prepare the card'],petite:['Carte trop petite','Card too small'],boot:['Démarrage du boîtier','Box startup'],manette:['1. Manette','1. Controller'],langue:['2. Langue','2. Language'],cable:['3. Réseau, par câble','3. Network, by cable'],wifi:['3. Réseau, en Wi-Fi','3. Network, over Wi-Fi'],mdp:['3. Mot de passe','3. Password'],sansreseau:['3. Pas de réseau','3. No network'],boitier:['4. Boîtier','4. Box'],ordinateur:['5. Ordinateur','5. Computer'],accueil:['Accueil du boîtier','Box home'],reglages:['Réglages du boîtier','Box settings'],maj:['Mise à jour prête','Update ready'],majok:['Mise à jour réussie','Update succeeded'],majrate:['Mise à jour ratée','Update failed'],
 session:['Session','Session'],menu:['Session, menu ouvert','Session, menu open'],tout:['Tout voir','See all'],ordi:['Votre ordinateur','Your computer'],boutons:['Boutons de la console','Console buttons'],clavier:['Clavier à l’écran','On-screen keyboard'],veille:['Veille puis reprise','Sleep, then resume'],coupee:['Session coupée en veille','Session cut by sleep'],dock:['Station d’accueil','Docking station'],install:['Installation','Installation']};
for(const k in S){window.TEXTES.fr.ti.situ[k]??=S[k][0];window.TEXTES.en.ti.situ[k]??=S[k][1]}
}
