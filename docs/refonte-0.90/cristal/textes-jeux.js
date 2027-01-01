/* Textes des scènes « console », « web » et « manettes ». Une ligne par texte : clé, français, anglais.
   Repris de docs/link-ui.md (Consoles PlayStation, HDR, Profil Auto) et du client web quand le texte y existe. {n} = la console ou l'ordinateur, {a} = l'appareil, {c} = le compte. */
{const X=`
ps5|PS5 du salon|Living room PS5
ps4|PS4 de la chambre|Bedroom PS4
c1|Camille_K|Camille_K
c2|Leo-du-salon|Leo-du-salon
jeu|Nuit boréale|Northern Night
allumee|Allumée|On
veille|En veille|In rest mode
horsligne|Hors ligne|Offline
hors|Hors de chez vous|Away from home
reseau|Sur le réseau|On your network
recherche|Recherche…|Searching…
encours|{j} est ouvert sur la console.|{j} is open on the console.
rien|L'écran d'accueil de la console est affiché.|The console's home screen is showing.
veilleT|Elle se réveille quand vous appuyez.|It wakes up when you press the button.
horsligneT|Elle est éteinte, ou débranchée du réseau. Pour la réveiller d'ici, laissez-la en veille plutôt qu'éteinte.|It is off, or not connected to the network. To wake it from here, leave it in rest mode instead of turning it off.
horsT|{m} fait le lien avec elle, par le relais.|{m} connects you to it, through the relay.
reseauT|KyberNow l'a trouvée chez vous. Associez-la une fois pour y jouer d'ici.|KyberNow found it at home. Pair it once to play from here.
jouer|Jouer|Play
reveiller|Réveiller et jouer|Wake and play
reveil|Réveil de la console|Waking the console
connexion|Connexion à la console|Connecting to the console
images|Premières images|First frames
associer|Associer|Pair
reessayer|Réessayer|Try again
annuler|Annuler|Cancel
compte|Compte de la partie : {c}|Account for the game: {c}
quelcompte|Avec quel compte ?|Which account?
reglages|Réglages de la console|Console settings
reglagesDe|Réglages de {n}|Settings for {n}
imageAuto|Image : Auto|Picture: Auto
imagePerso|Image : Personnalisé|Picture: Custom
hdr|HDR|HDR
autres|Vos ordinateurs et consoles|Your computers and consoles
ajouter|Ajouter un ordinateur ou une console|Add a computer or a console
comptes|Comptes et consoles|Accounts and consoles
retour|Retour|Back
fermer|Fermer|Close
continuer|Continuer|Continue
fini|Partie terminée|Game ended
finiT|La console reste allumée.|The console stays on.
finiV|La console se met en veille.|The console is going into rest mode.
rejouer|Reprendre la partie|Resume the game
accueil|Revenir à l'accueil|Back to home

as.etape|{x} sur 2|{x} of 2
as.titre|Associer {n}|Pair {n}
as.lead|Une seule fois : ensuite, vous jouez d'un appui.|Only once: after that, you play with one press.
as.compteT|Connectez-vous à votre compte PlayStation Network|Sign in to your PlayStation Network account
as.compte|La page de Sony s'ouvre dans sa propre fenêtre. KyberNow y lit deux choses, une seule fois.|Sony's page opens in its own window. KyberNow reads two things from it, once.
as.lit|L'identifiant et le pseudo du compte|The account's ID and online ID
as.litpas|Votre mot de passe : vous le tapez chez Sony, KyberNow ne le voit pas|Your password: you type it on Sony's page, KyberNow does not see it
as.sony|Page de Sony|Sony's page
as.sonyA|Adresse e-mail|Email address
as.sonyM|Mot de passe|Password
as.go|Se connecter à PlayStation Network|Sign in to PlayStation Network
as.main|Saisir l'identifiant à la main|Enter the ID by hand
as.attend|Connectez-vous dans la fenêtre de PlayStation Network…|Sign in in the PlayStation Network window…
as.rouvrir|Rouvrir la page de Sony|Open Sony's page again
as.nonlu|Identifiant du compte non lu : réessayez, ou saisissez-le à la main.|Couldn't read the account ID: try again, or enter it by hand.
as.id|Identifiant du compte|Account ID
as.nom|Nom|Name
as.nomT|Pour le reconnaître dans la liste.|To recognise it in the list.
as.autre|Ajouter un compte|Add an account
as.codeT|Saisissez le code affiché par la console|Enter the code shown by the console
as.avec|Compte : {c}|Account: {c}
as.ch.0|Réglages|Settings
as.ch.1|Système|System
as.ch.2|Lecture à distance|Remote Play
as.ch.3|Associer un appareil|Link Device
as.surla|Sur la console|On the console
as.code|Code à 8 chiffres|8-digit code
as.codeA|Il change toutes les 5 minutes.|It changes every 5 minutes.
as.bt|Associer|Pair
as.cours|Association…|Pairing…
as.refus|Code refusé : il change toutes les 5 minutes.|Code refused: it changes every 5 minutes.
as.muet|La console ne répond pas : gardez l'écran « Associer un appareil » ouvert.|The console isn't answering: keep the “Link Device” screen open.
as.crefus|La console refuse ce compte.|The console refuses this account.
as.crefusT|Vérifiez que ce compte est ouvert sur la console, ou choisissez-en un autre.|Check that this account is set up on the console, or pick another one.
as.choisir|Choisir un autre compte|Pick another account
as.pret|{n} est associée|{n} is paired
as.pretT|{c} peut y jouer d'ici, et sur vos autres appareils si vous leur envoyez ce compte.|{c} can play on it from here, and on your other devices if you send them this account.
as.plustard|Plus tard|Later

cp.titre|PlayStation|PlayStation
cp.comptes|Comptes PlayStation Network|PlayStation Network accounts
cp.n1|1 console|1 console
cp.n2|2 consoles|2 consoles
cp.renommer|Renommer|Rename
cp.retirer|Retirer|Remove
cp.consoles|Consoles sur ce réseau|Consoles on this network
cp.assoc|Associée : {c}|Paired: {c}
cp.pas|Pas encore associée|Not paired yet
cp.appareils|Vos autres appareils|Your other devices
cp.app|Les comptes et les consoles associées voyagent d'un appareil à l'autre. Pas besoin de refaire le code.|Accounts and paired consoles travel from one device to another. No need to enter the code again.
cp.envoyer|Envoyer à un appareil|Send to a device
cp.recevoir|Recevoir d'un autre appareil|Receive from another device
en.titre|Envoyer à un appareil|Send to a device
en.lead|{x} partent d'un coup, chiffrés, par votre réseau.|{x} go together, encrypted, over your network.
en.quoi|2 comptes et 2 consoles|2 accounts and 2 consoles
en.attend|Appareils qui attendent|Devices waiting
en.vide|Aucun appareil en attente.|No device waiting.
en.videT|Sur la télé ou l'autre appareil : Ajouter une console › Recevoir d'un autre appareil.|On the TV or the other device: Add a console › Receive from another device.
en.tele|Télé du salon|Living room TV
en.port|Portable|Laptop
en.code|Saisissez le code affiché sur {a}.|Enter the code shown on {a}.
en.code6|Code à 6 chiffres|6-digit code
en.bt|Envoyer|Send
en.faux|Code refusé : vérifiez-le sur {a}.|Code refused: check it on {a}.
en.fait|Comptes et consoles envoyés à {a}.|Accounts and consoles sent to {a}.
en.faitT|Rien à refaire là-bas : les consoles sont à l'accueil, prêtes à jouer.|Nothing to redo there: the consoles are on its home screen, ready to play.
en.tait|{a} ne répond plus.|{a} isn't answering any more.
re.titre|Recevoir d'un autre appareil|Receive from another device
re.t|Sur votre ordinateur ou votre téléphone : Ajouter un ordinateur ou une console › PlayStation › Envoyer à un appareil, puis saisissez ce code.|On your computer or phone: Add a computer or a console › PlayStation › Send to a device, then enter this code.
re.reste|Valable encore {t}|Valid for another {t}
re.expire|Code expiré.|Code expired.
re.nouveau|Nouveau code|New code
re.recu|2 comptes et 2 consoles reçus.|2 accounts and 2 consoles received.
re.recuT|{n} est prête : vous pouvez jouer.|{n} is ready: you can play.

rg.image|Image|Picture
rg.commandes|Clavier et souris|Keyboard and mouse
rg.manette|Manette|Controller
rg.console|Console|Console
rg.imageT|La console envoie du 1080p au plus. Ces choix valent pour la partie suivante.|The console sends 1080p at most. These choices apply to the next game.
rg.tout|S'applique tout de suite|Applies right away
rg.def|Définition|Resolution
rg.defA|La plus haute que la console accepte : 1080p.|The highest the console accepts: 1080p.
rg.defB|Moins de détails, mais moins de débit.|Less detail, but less bitrate.
rg.hz|Images par seconde|Frames per second
rg.ips|{x} i/s|{x} fps
rg.debit|Débit|Bitrate
rg.debitA|Suit la définition.|Follows the resolution.
rg.debitM|Réglé à la main.|Set by hand.
rg.auto|Auto|Auto
rg.mb|{x} Mbit/s|{x} Mbit/s
rg.format|Format vidéo|Video format
rg.formatA|H.265 si cet appareil le lit.|H.265 if this device can play it.
rg.format264|Sans HDR.|No HDR.
rg.format265|Plus net que H.264 à débit égal.|Sharper than H.264 at the same bitrate.
rg.format4|La PS4 n'envoie que du H.264.|The PS4 only sends H.264.
rg.plein|Ouvrir la partie en plein écran|Open the game in full screen
rg.agr|Agrandir l'image à la taille de l'écran|Upscale the picture to the screen size
rg.agrT|De 1920 × 1080 aux {x} de cet écran, par la puce graphique de l'appareil. Coupé de lui-même s'il est trop lent.|From 1920 × 1080 to this screen's {x}, by the device's graphics chip. Turns itself off if it is too slow.
rg.nette|Netteté|Sharpness
rg.cmdT|Le clavier et la souris tiennent lieu de manette. Une manette branchée les remplace.|The keyboard and mouse stand in for a controller. A connected controller replaces them.
rg.cmdA|Cliquez sur une touche pour la changer. Les changements valent tout de suite.|Click a key to change it. Changes apply right away.
rg.defaut|Disposition par défaut|Default layout
rg.appuie|Appuyez sur une touche ou cliquez…|Press a key or click…
rg.appuieT|Échap annule, Effacement retire la touche.|Esc cancels, Backspace removes the key.
rg.ajoute|Ajouter une touche : {x}|Add a key: {x}
rg.change|{x} : {t}. Changer|{x}: {t}. Change
rg.aucune|Aucune|None
rg.prise|{t} était sur « {x} » : elle a changé de place.|{t} was on “{x}”: it has moved.
rg.souris|Souris|Mouse
rg.sourisS|La souris tient le stick droit|The mouse holds the right stick
rg.sourisT|Pour viser et tourner la caméra.|To aim and turn the camera.
rg.sens|Sensibilité|Sensitivity
rg.react|Réactivité au départ|Starting response
rg.react.0|Douce|Soft
rg.react.1|Normale|Normal
rg.react.2|Vive|Brisk
rg.incl|Inclinaison minimale|Minimum tilt
rg.inclT|Pour passer la zone morte des jeux.|To get past games' dead zone.
rg.inv|Inverser l'axe vertical|Invert vertical axis
rg.manT|Pour la DualSense. Les vibrations HD passent par la manette branchée en USB.|For the DualSense. HD haptics go through the controller plugged in over USB.
rg.vib|Vibrations|Rumble
rg.gach|Gâchettes adaptatives|Adaptive triggers
rg.essai|Essayer la manette|Try the controller
rg.assoc|Comptes associés|Paired accounts
rg.assocB|Associer avec un autre compte|Pair with another account
rg.retirer|Retirer cette console|Remove this console
rg.retirerQ|Retirer {n} de cet appareil ?|Remove {n} from this device?
rg.retirerT|Vous pourrez l'associer de nouveau.|You can pair it again later.
g.0|Bouger|Move
g.1|Boutons|Buttons
g.2|Gâchettes|Triggers
g.3|Croix directionnelle|D-pad
g.4|Système|System
g.5|Regarder|Look
b.lu|Stick gauche vers le haut|Left stick up
b.ld|Stick gauche vers le bas|Left stick down
b.ll|Stick gauche vers la gauche|Left stick left
b.lr|Stick gauche vers la droite|Left stick right
b.croix|Croix|Cross
b.rond|Rond|Circle
b.carre|Carré|Square
b.tri|Triangle|Triangle
b.l1|L1|L1
b.r1|R1|R1
b.l2|L2|L2
b.r2|R2|R2
b.l3|L3|L3
b.r3|R3|R3
b.du|Vers le haut|Up
b.dd|Vers le bas|Down
b.dl|Vers la gauche|Left
b.dr|Vers la droite|Right
b.options|Options|Options
b.create|Create|Create
b.ps|Bouton PS|PS button
b.pave|Pavé tactile|Touchpad
b.stickd|Stick droit|Right stick
t.esp|Espace|Space
t.ent|Entrée|Return
t.eff|Effacement|Backspace
t.maj|Maj gauche|Left Shift
t.ech|Échap|Esc
t.tab|Tab|Tab
t.cg|Clic gauche|Left click
t.cd|Clic droit|Right click
t.cm|Clic du milieu|Middle click
t.b4|Bouton 4|Button 4
t.b5|Bouton 5|Button 5
t.sou|La souris|The mouse

w.onglet|KyberNow Link|KyberNow Link
w.titre|Ouvrez votre ordinateur dans ce navigateur.|Open your computer in this browser.
w.lead|Saisissez le mot de passe de KyberNow Admin, choisi à l'installation.|Enter the KyberNow Admin password, chosen during installation.
w.mdp|Mot de passe|Password
w.voir|Afficher|Show
w.cacher|Masquer|Hide
w.un|Un instant…|One moment…
w.faux|Mot de passe refusé. Vérifiez les majuscules, puis réessayez.|Wrong password. Check the capital letters, then try again.
w.hint|Rien à installer. La connexion est chiffrée par le certificat de cet ordinateur.|Nothing to install. The connection is encrypted with this computer's certificate.
w.rejoindre|Rejoindre avec un code|Join with a code
w.admin|Ouvrir Admin|Open Admin
w.connecter|Se connecter|Connect
w.reglages|Réglages|Settings
w.ecran|Écran de 1280 × 716 à 60 Hz, à la taille de cette page|1280 × 716 display at 60 Hz, sized for this page
w.p.0|Jeu|Game
w.p.1|Bureau|Desktop
w.p.2|Max|Max
w.pt.0|La réactivité d'abord, pour jouer.|Responsiveness first, for games.
w.pt.1|Un texte net, pour travailler.|Sharp text, for work.
w.pt.2|La meilleure image que cet appareil affiche.|The best picture this device can show.
w.profil|Profil|Profile
w.resume|Dans un navigateur : ni HDR, ni micro, ni caméra.|In a browser: no HDR, no microphone, no camera.
w.savoir|Ce que ce navigateur sait faire|What this browser can do
w.nav|Ce navigateur|This browser
w.navT|Chrome sur ce Mac|Chrome on this Mac
w.oui|Marche ici|Works here
w.non|Seulement dans l'app|Only in the app
w.si|Marche à moitié|Partly works
w.oui.0|L'image et le son de votre ordinateur|Your computer's picture and sound
w.oui.1|Clavier, souris, toucher et manettes|Keyboard, mouse, touch and controllers
w.oui.2|Image décodée par la carte graphique|Picture decoded by the graphics card
w.oui.3|Partager avec un code, rejoindre un ami|Share with a code, join a friend
w.si.0|Raccourcis du système|System shortcuts
w.si.0t|Alt+Tab et ⊞ passent en plein écran ; sinon, par le menu Touches.|Alt+Tab and ⊞ work in full screen; otherwise, through the Keys menu.
w.si.1|Câble ou Wi-Fi|Cable or Wi-Fi
w.si.1t|Le navigateur ne dit pas comment vous êtes relié : pas de profil Auto.|The browser doesn't say how you're connected: no Auto profile.
w.non.0|HDR|HDR
w.non.1|Micro et caméra vers l'ordinateur|Microphone and camera to the computer
w.non.2|Son 5.1 et 7.1|5.1 and 7.1 sound
w.non.3|Vos consoles PlayStation|Your PlayStation consoles
w.non.4|Plusieurs écrans à la fois|Several displays at once
w.app|Installer KyberNow Link|Install KyberNow Link
w.appT|L'app fait tout cela. Elle est gratuite.|The app does all of this. It is free.
w.isoT|Cette page n'a pas pu se préparer|This page couldn't get ready
w.iso|L'image en a besoin pour s'afficher. Rechargez la page ; si cela persiste, mettez à jour KyberNow Station.|The picture needs it to show. Reload the page; if this persists, update KyberNow Station.
w.recharger|Recharger la page|Reload the page
w.moteurT|L'ordinateur ne répond pas|The computer isn't responding
w.moteur|Son serveur d'image est arrêté. Vérifiez qu'il est en marche dans Admin.|Its picture server has stopped. Check that it is running in Admin.
w.decodeT|Ce navigateur n'arrive pas à lire l'image|This browser can't read the picture
w.decode|Essayez le format H.264, ou ouvrez cette page dans Chrome ou Edge.|Try the H.264 format, or open this page in Chrome or Edge.
w.h264|Passer en H.264|Switch to H.264
w.enligne|En ligne|Online
w.arrete|Ne répond pas|Not responding
w.gardes|Gardés dans ce navigateur.|Kept in this browser.
w.s.plein|Plein écran|Full screen
w.s.pleinT|L'image prend tout l'écran dès la connexion.|The picture fills the screen as soon as you connect.
w.s.son|Son|Sound
w.s.sonT|Le son de l'ordinateur, en stéréo.|The computer's sound, in stereo.
w.s.presse|Presse-papiers partagé|Shared clipboard
w.s.presseT|Le navigateur demande l'autorisation une fois.|The browser asks for permission once.
w.s.format|Format vidéo|Video format
w.s.formatT|Auto prend HEVC quand la carte graphique le décode, H.264 sinon.|Auto uses HEVC when the graphics card decodes it, H.264 otherwise.
w.s.souris|Souris|Mouse
w.s.souris.0|Auto|Auto
w.s.souris.1|Du bureau|Desktop
w.s.souris.2|Des jeux|Game
w.s.sourisT|Ctrl + Alt + Maj affiche la barre et rend la souris.|Ctrl + Alt + Shift shows the bar and releases the mouse.
w.s.langue|Langue|Language
w.s.langueT|Auto suit la langue de ce navigateur.|Auto follows this browser's language.
w.s.sortir|Se déconnecter d'Admin|Sign out of Admin
w.s.sortirT|Ce navigateur vous redemandera le mot de passe.|This browser will ask for the password again.
w.s.journal|Télécharger le journal|Download the log

m.titre|Manettes|Controllers
m.lead|Chaque manette est un joueur, dans l'ordre où elle s'est allumée.|Each controller is a player, in the order it was turned on.
m.j|J{x}|P{x}
m.a|DualSense de Camille|Camille's DualSense
m.b|Manette Xbox|Xbox controller
m.c|DualSense de Léo|Léo's DualSense
m.d|Manette 8BitDo|8BitDo controller
m.e|Manette Switch Pro|Switch Pro controller
m.vraie|Votre manette|Your controller
m.libre|Place libre|Free slot
m.libreT|Allumez une manette pour la prendre|Turn on a controller to take it
m.bt|Bluetooth|Bluetooth
m.usb|USB|USB
m.attend|{n} attend une place|{n} is waiting for a slot
m.attendT|Quatre joueurs au plus. Elle prendra la première place libre.|Four players at most. It will take the first free slot.
m.batt|Batterie {x} %|Battery {x}%
m.essai|Essayer toutes les touches|Try every button
m.vib|Faire vibrer|Test rumble
m.vibNon|Cette manette ne vibre pas|This controller has no rumble
m.appuie|Appuyez : la touche s'allume.|Press: the button lights up.
m.vus|{x} touches essayées sur {y}|{x} of {y} buttons tried
m.toutes|Tout marche.|Everything works.
m.sortir|Gardez {b} appuyé pour finir|Hold {b} to finish
m.enessai|En essai, les touches ne pilotent plus l'app.|While trying, the buttons no longer drive the app.
m.vide|Aucune manette|No controller
m.videT|Allumez-en une, ou branchez-la. Elle apparaît ici toute seule.|Turn one on, or plug it in. It appears here by itself.
m.p.ps|DualSense : gardez Create et PS appuyés|DualSense: hold Create and PS
m.p.xb|Xbox : gardez le bouton d'association appuyé|Xbox: hold the pairing button
m.p.f|Quand son voyant clignote vite, choisissez-la dans les réglages Bluetooth de cet appareil.|When its light flashes fast, pick it in this device's Bluetooth settings.
m.gauche|Stick gauche|Left stick
m.droite|Stick droit|Right stick
m.gyro|Penchez la manette : le dessin la suit.|Tilt the controller: the drawing follows.
m.aide.0|Choisir|Choose
m.aide.1|Retour|Back
m.hdr|Réglage du HDR|HDR calibration
z.regler|Régler les sticks|Adjust the sticks
z.bouge.g|Le stick gauche bouge tout seul.|The left stick moves on its own.
z.bouge.d|Le stick droit bouge tout seul.|The right stick moves on its own.
z.bougeT.g|Personne n'y touche, et il n'est pas au centre. Dans un jeu, votre personnage peut avancer sans vous.|Nobody is touching it, and it isn't centred. In a game, your character may walk without you.
z.bougeT.d|Personne n'y touche, et il n'est pas au centre. Dans un jeu, la vue peut tourner sans vous.|Nobody is touching it, and it isn't centred. In a game, the view may turn without you.
z.corriger|Corriger ce stick|Fix this stick
z.lache|Lâchez les sticks|Let go of the sticks
z.lacheT|Posez la manette. Encore une seconde.|Put the controller down. One more second.
z.muet|Bougez le stick, puis lâchez-le|Move the stick, then let go
z.muetT|Cette manette n'a encore rien envoyé.|This controller hasn't sent anything yet.
z.tenu|Le stick a bougé pendant la mesure|The stick moved while measuring
z.tenuT|Posez la manette, sans toucher aux sticks. La mesure reprend toute seule.|Put the controller down without touching the sticks. Measuring starts again by itself.
z.fait.g|Le stick gauche est corrigé|The left stick is fixed
z.fait.d|Le stick droit est corrigé|The right stick is fixed
z.faitT|Ce qui bouge dans le cercle ne compte plus. Au-delà, le stick garde toute sa course.|Whatever moves inside the circle no longer counts. Beyond it, the stick keeps its full range.
z.taille|Taille du cercle|Circle size
z.mort|ou « zone morte »|or “dead zone”
z.fini|Terminé|Done
z.refaire|Refaire la mesure|Measure again
z.quand|Mesurer quand même|Measure anyway
z.avant|Remettre comme avant|Put it back as it was
z.essayez|Essayez : bougez le stick, lâchez-le. Le point doit revenir au centre.|Try it: move the stick, then let go. The dot should come back to the centre.
z.grandi|Il s'est posé un peu plus loin : le cercle a grandi.|It settled a little further out: the circle has grown.
z.sain|Il revient bien au centre. Rien à corriger.|It comes back to the centre. Nothing to fix.
z.use|Ce stick est usé|This stick is worn out
z.useT|Au repos, il s'arrête trop loin du centre pour qu'un réglage suffise. Il faut réparer la manette, ou en changer.|At rest, it stops too far from the centre for a setting to be enough. The controller needs repairing, or replacing.
z.garde|Gardé pour cette manette, sur {a}.|Kept for this controller, on {a}.
z.modele|Vaut pour toutes vos manettes « {n} » sur {a}.|Applies to all your “{n}” controllers on {a}.
z.sous.g|Corrigé. Ce qui bouge dans le cercle ne compte plus ; au-delà, il garde toute sa course.|Fixed. Whatever moves inside the circle no longer counts; beyond it, it keeps its full range.
z.essai|Essayer la manette|Try the controller
z.essaiT|Appuyez : la touche s'allume. Penchez-la : le dessin la suit.|Press: the button lights up. Tilt it: the drawing follows.
z.vaut|Les corrections valent dans les jeux, sur vos consoles et avec la manette en souris.|Fixes apply in games, on your consoles and when the controller is used as a mouse.
z.etat|{l}, batterie {x} %|{l}, battery {x}%
z.a.tele|cette télé|this TV
z.a.phone|ce téléphone|this phone
z.a.tablette|cette tablette|this tablet
z.a.mac|ce Mac|this Mac
z.a.iphone|cet iPhone|this iPhone
z.a.ipad|cet iPad|this iPad
z.a.pc|cet ordinateur|this computer
z.lu|{s}, {x} % du centre, {d}|{s}, {x}% from the centre, {d}
z.luC|{s}, au centre|{s}, centred
z.dir.0|à droite|to the right
z.dir.1|en bas|down
z.dir.2|à gauche|to the left
z.dir.3|en haut|up

h.sur|{x} sur 4|{x} of 4
h.1|Les lumières les plus vives|The brightest highlights
h.1t|Montez jusqu'à ce que le symbole disparaisse à peine.|Raise it until the symbol just disappears.
h.1p|Un soleil, une étincelle. Au-delà, votre écran n'arrive plus à montrer de différence.|A sun, a spark. Beyond this, your screen can't show any difference.
h.2|Tout l'écran en pleine lumière|The whole screen at full brightness
h.2t|Montez jusqu'à ce que le symbole disparaisse à peine.|Raise it until the symbol just disappears.
h.2p|Une étendue de neige. Un écran est moins fort quand tout est clair : c'est normal.|A field of snow. A screen is dimmer when everything is bright: that's normal.
h.3|Le noir|Black
h.3t|Baissez jusqu'à ce que le symbole disparaisse à peine.|Lower it until the symbol just disappears.
h.3p|Une cave, la nuit. Trop haut, le noir devient gris ; trop bas, les détails s'y perdent.|A cellar at night. Too high, black turns grey; too low, details get lost.
h.4|Le blanc des fenêtres|The white of your windows
h.4t|Choisissez une page blanche agréable à lire.|Pick a white page that is comfortable to read.
h.4p|Vos documents et vos menus. Les jeux n'en dépendent pas.|Your documents and menus. Games don't depend on it.
h.moins|Moins de lumière|Less light
h.plus|Plus de lumière|More light
h.nit|{x} nits|{x} nits
h.nit1|{x} nit|{x} nits
h.suivant|Suivant|Next
h.retour|Retour|Back
h.terminer|Terminer|Done
h.vu|Il se voit : continuez|Visible: keep going
h.pasvu|Disparu : revenez un peu|Gone: go back a little
h.juste|À peine visible : c'est bon|Barely visible: that's it
h.confort|Lumière douce|Soft light
h.confort2|Lumière de bureau|Office light
h.confort3|Pièce très claire|Very bright room
h.fin|Cet écran est réglé|This screen is calibrated
h.finT|Les jeux connaissent maintenant ses vraies lumières. Le réglage vaudra à la prochaine session.|Games now know its real brightness. The calibration will apply from the next session.
h.auto|Revenir au réglage automatique|Back to automatic
h.refaire|Recommencer|Start again
h.o.0|Tournage du 14 janvier|Shoot on 14 January
h.o.1|Rendez-vous à 8 h au studio. Le camion de lumière arrive une demi-heure plus tôt, prévoir quelqu'un pour ouvrir le portail.|Meet at 8:00 at the studio. The lighting van arrives half an hour earlier, someone should be there to open the gate.
h.sdr|Cette maquette s'affiche sans HDR : la mire est simulée.|This mock-up shows without HDR: the pattern is simulated.

a.titre|Profil Auto|Auto profile
a.lead|KyberNow mesure votre réseau et cette télé, puis propose les meilleurs réglages.|KyberNow measures your network and this TV, then suggests the best settings.
a.0|Liaison|Connection
a.1|Latence au repos|Latency at rest
a.2|Débit vers cette télé|Bitrate to this TV
a.3|Décodage de cette télé|Decoding on this TV
a.4|Encodeur de l'ordinateur|The computer's encoder
a.m.0|Câble|Cable
a.m.1|1,2 ms · gigue 0,1 ms|1.2 ms · jitter 0.1 ms
a.m.2|940 Mbit/s|940 Mbit/s
a.m.3|HEVC 4K : 120 i/s|HEVC 4K: 120 fps
a.m.4|290 Mbit/s acceptés en HEVC|290 Mbit/s accepted in HEVC
a.saute.2|Mettez à jour {n} pour mesurer le débit.|Update {n} to measure the bitrate.
a.saute.4|{n} n'a pas pu essayer son encodeur.|{n} couldn't try its encoder.
a.attente|En attente|Waiting
a.cours|En cours…|Running…
a.passee|Étape passée|Step skipped
a.res|Réglages proposés|Suggested settings
a.resT|Rien ne change avant votre accord.|Nothing changes until you agree.
a.resS|Deux étapes ont été passées : les réglages restent prudents.|Two steps were skipped: the settings stay cautious.
a.r.0|Format vidéo|Video format
a.r.0v|HEVC|HEVC
a.r.0t|{n} ne propose pas PyroWave|{n} doesn't offer PyroWave
a.r.1|Définition|Resolution
a.r.1v|3840 × 2160 à 60 Hz|3840 × 2160 at 60 Hz
a.r.1t|comme cette télé|matches this TV
a.r.2|Débit|Bitrate
a.r.2v|230 Mbit/s|230 Mbit/s
a.r.2t|{n} accepte 290 Mbit/s, avec une marge|{n} accepts 290 Mbit/s, with a margin
a.r.2s|60 Mbit/s|60 Mbit/s
a.r.2st|selon la liaison, sans mesure|based on the connection, not measured
a.r.3|Transport de l'image|Picture transport
a.r.3v|Rapide|Fast
a.r.3t|réseau stable|steady network
a.appliquer|Appliquer|Apply
a.applique|Auto est le profil de {n}.|Auto is now {n}'s profile.
a.refaire|Refaire le test|Run the test again
a.echec|Le test n'a pas pu joindre {n}.|The test couldn't reach {n}.
a.echecT|Vos réglages n'ont pas changé. Vérifiez que l'ordinateur est allumé et sur le même réseau.|Your settings haven't changed. Check that the computer is on and on the same network.
`;
const S=`
g-ps4|PS4 allumée|PS4, on
g-veille|En veille|In rest mode
g-hors|Hors ligne|Offline
g-relais|Hors de chez vous|Away from home
g-reseau|Pas encore associée|Not paired yet
g-comptes|Associer : quel compte|Pair: which account
g-sony|Associer : compte Sony|Pair: Sony account
g-main|Associer : à la main|Pair: by hand
g-code|Associer : code|Pair: code
g-refus|Associer : code refusé|Pair: code refused
g-muet|Associer : pas de réponse|Pair: no answer
g-crefus|Associer : compte refusé|Pair: account refused
g-pret|Associer : c'est fait|Pair: done
g-liste|Comptes et consoles|Accounts and consoles
g-envoyer|Envoyer à un appareil|Send to a device
g-recevoir|Recevoir|Receive
g-image|Réglages : image|Settings: picture
g-touches|Réglages : touches|Settings: keys
g-manette|Réglages : manette|Settings: controller
g-partie|Partie en cours|Game running
g-tele|À la télé|On TV
g-telerecevoir|À la télé : recevoir|On TV: receive
g-telepartie|À la télé : partie|On TV: game
g-mdp|Mot de passe|Password
g-faux|Mot de passe refusé|Wrong password
g-reglages|Réglages|Settings
g-nav|Ce que sait ce navigateur|What this browser can do
g-iso|Page à recharger|Page to reload
g-moteur|Ordinateur sans réponse|Computer not responding
g-decode|Image illisible|Unreadable picture
g-session|Session, son bloqué|Session, sound blocked
g-quatre|Quatre joueurs, un en attente|Four players, one waiting
g-xbox|Manette Xbox|Xbox controller
g-essai|Essai complet|Full test
g-derive|Stick qui bouge tout seul|Stick moving on its own
g-mesure|Stick : la mesure|Stick: measuring
g-muet|Stick : rien reçu de la manette|Stick: nothing received yet
g-tenu|Stick tenu pendant la mesure|Stick held while measuring
g-corrige|Stick corrigé|Stick fixed
g-grandi|Stick : le cercle a grandi|Stick: circle grown
g-sain|Stick sain|Healthy stick
g-usee|Stick usé|Worn stick
g-aucune|Aucune manette|No controller
g-h1|HDR 1 : lumières vives|HDR 1: highlights
g-h2|HDR 2 : plein écran|HDR 2: full screen
g-h3|HDR 3 : noir|HDR 3: black
g-h4|HDR 4 : fenêtres|HDR 4: windows
g-hf|HDR : terminé|HDR: done
g-auto|Test Auto|Auto test
g-autos|Test Auto, étapes passées|Auto test, skipped steps
g-autoe|Test Auto, échec|Auto test, failed
`;
const f=s=>s.replace(/'/g,'’').replace(/« /g,'«\u202f').replace(/ »/g,'\u202f»').replace(/ ([;:!?])(?=\s|$)/g,(m,p)=>(p===':'?'\u00a0':'\u202f')+p).replace(/ %/g,'\u00a0%').replace(/ h /g,'\u00a0h '),
 u=s=>s.replace(/(\d|\}) (?=(ms|Mbit\/s|Hz|i\/s|fps|nits?|h|min)(?![a-zà-ÿ]))/g,'$1\u00a0').replace(/(\d) × (\d)/g,'$1\u00a0×\u00a0$2'),
 lis=(t,o)=>{for(const l of t.trim().split('\n')){if(!l)continue;const[k,a,b]=l.split('|');o.fr[k]=u(f(a));o.en[k]=u(b.replace(/'/g,'’'))}return o};
window.TEXTES_JEUX=lis(X,{fr:{},en:{}});
const s=lis(S,{fr:{},en:{}});for(const l of['fr','en'])Object.assign(TEXTES[l].ti.situ,s[l])}
