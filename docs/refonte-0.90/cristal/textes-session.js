/* Textes des commandes en session. Une ligne par texte : clé, français, anglais.
   Repris mot pour mot de docs/link-ui.md quand le texte y existe ; les nouveaux sont marqués « + » et listés dans SESSION.md.
   La typographie française (espaces insécables, apostrophe courbe) est posée par typo(), une seule fois, ici. */
{
const X=`
barre|Barre de session|Session bar
ouvrir|Ouvrir la barre de session|Open the session bar
fermerBarre|Fermer la barre de session|Close the session bar
fermer|Fermer|Close
retour|Retour|Back
bouton|Menu de session. Glissez-le, ou déplacez-le avec les flèches|Session menu. Drag it, or move it with the arrow keys
bo.hg|En haut à gauche|Top left
bo.h|En haut|Top
bo.hd|En haut à droite|Top right
bo.g|À gauche|Left
bo.d|À droite|Right
bo.bg|En bas à gauche|Bottom left
bo.b|En bas|Bottom
bo.bd|En bas à droite|Bottom right
reprendre|Reprendre|Resume
reprendreAide|La manette repart vers le jeu|The controller goes back to the game

g.image|Image|Picture
g.son|Son|Sound
g.commandes|Commandes|Controls
g.partage|Partager|Share
g.ordi|Ordinateur|Computer
g.stats|Statistiques|Statistics
t.image|Image et qualité|Picture and quality
t.son|Son, micro et caméra|Sound, microphone and camera
t.sonTele|Son et caméra|Sound and camera

etat.ok|Fluide|Smooth
etat.faible|Réseau faible|Weak network
etat.coupe|Reconnexion…|Reconnecting…
direct|Connexion directe|Direct connection
directe|Directe|Direct
relais|Par le relais|Via the relay
ms|{n} ms|{n} ms

profil|Profil|Profile
p.jeu|Jeu|Game
p.bureau|Bureau|Desktop
p.max|Max|Max
p.auto|Auto|Auto
p.perso|Personnalisé|Custom
pa.jeu|Pour jouer avec le moins de délai possible.|To play with as little delay as possible.
pa.bureau|Pour travailler avec un texte bien net.|To work with perfectly sharp text.
pa.max|La meilleure image que cet appareil peut afficher.|The best picture this device can show.
pa.auto|Les meilleurs réglages pour ce réseau et cet appareil.|The best settings for this network and this device.
recu|Vous recevez|You receive
ips|{n} i/s|{n} fps
effet.relance|Relance l’image un instant|Restarts the picture briefly
effet.vite|S’applique tout de suite|Applies right away
def|Définition|Resolution
ecrans|Écrans|Displays
freq|Images par seconde|Frames per second
format|Format vidéo|Video format
format.auto|Auto|Auto
fp.av1|Cet ordinateur n’encode pas l’AV1 : il faut une carte RTX 40 ou plus récente.|This computer cannot encode AV1: it needs an RTX 40 card or newer.
hdr|HDR|HDR
hdr.aide|Couleurs plus riches et lumières plus vives, sur cet écran HDR.|Richer colours and brighter highlights, on this HDR screen.
debit|Débit|Bitrate
debit.auto|Auto|Auto
debit.moins|Baisser le débit|Lower the bitrate
debit.plus|Monter le débit|Raise the bitrate
mbit|{n} Mbit/s|{n} Mbit/s
adapt|Débit adaptatif|Adaptive bitrate
adapt.aide|Baisse le débit quand le réseau sature, puis le remonte. Coupé, le débit ne bouge jamais.|Lowers the bitrate when the network is saturated, then raises it again. Off, the bitrate never moves.
adapt.pyro|En PyroWave, il est en pause : la définition baisse à la place.|With PyroWave it pauses: the resolution goes down instead.
relance|L’image se relance…|The picture is restarting…
relance.fin|Nouveaux réglages en place.|New settings are on.
agr|Agrandir l’image à la taille de l’écran|Upscale the picture to the screen size
agr.non|Affine l’image quand elle est plus petite que cet écran.|Sharpens the picture when it is smaller than this screen.
agr.oui|De {n} aux {m} de cet écran.|From {n} to this screen’s {m}.
agr.egal|L’image a déjà la taille de cet écran.|The picture already matches this screen.
agr.coupe|Coupé tout seul : cet appareil n’allait pas assez vite.|Turned itself off: this device was too slow.
agr.batterie|Éteint sur batterie. Vous pouvez l’allumer.|Off on battery. You can turn it on.
voir|Voir|Show
agr.avis|L’agrandissement s’est coupé : cet appareil n’allait pas assez vite.|Upscaling turned itself off: this device was too slow.
nette|Netteté|Sharpness
pct|{n} %|{n}%
taille.avis|Adapter l’écran à cette fenêtre ?|Match the display to this window?
taille.jeu|Le jeu change de définition : il peut clignoter un instant.|The game changes resolution: it may flicker for a moment.
taille.non|Garder|Keep
taille.oui|Adapter|Match
taille.echec|L’ordinateur n’a pas pu prendre cette taille. L’image reste en {n}.|The computer couldn’t use this size. The picture stays at {n}.
tousReglages|Tous les réglages|All settings
autoFin|Le test se fera à la fin de la session.|The test will run when the session ends.
qualite|Qualité de l’image|Picture quality
qualite.aide|L’hôte passe toujours en premier : votre choix ne change que votre image.|The host always comes first: your choice only changes your own picture.
q.auto|Auto|Auto
q.hote|Comme l’hôte|Same as host
q.k4|4K · 60 Hz|4K · 60 Hz
q.hd|1080p · 60 Hz|1080p · 60 Hz
q.l|720p · 30 Hz|720p · 30 Hz

voies|Son|Sound
v.auto|Auto|Auto
v.st|Stéréo|Stereo
v.51|5.1|5.1
v.71|7.1|7.1
v.ordi|Sur l’ordinateur|On the computer
muet|Couper le son ici|Mute here
muet.aide|Le son continue sur l’ordinateur.|Sound keeps playing on the computer.
sonCoupe|Son coupé|Sound off
garder|Garder le son|Keep sound
garder.aide|Cette session reste audible quand une autre passe devant.|This session stays audible when another one is in front.
micro|Micro|Microphone
micro.oui|Envoyé|On
micro.non|Coupé|Off
micro.aide|Envoie le micro de cet appareil à l’ordinateur, pour parler dans un jeu, un appel ou une visio.|Sends this device’s microphone to the computer, to talk in a game, a call or a video meeting.
micro.avis|Micro envoyé à {n}.|Microphone sent to {n}.
micro.on|Micro : envoyé à l’ordinateur|Microphone: sent to the computer
micro.off|Micro coupé|Microphone off
cam|Caméra|Camera
cam.on|Éteindre la caméra|Turn off camera
cam.off|Allumer la caméra|Turn on camera
cam.aide|Éteinte au début de chaque session. L’ordinateur la voit sous le nom « KyberNow Camera ».|Off at the start of each session. The computer sees it as “KyberNow Camera”.
cam.src|Caméra à envoyer|Camera to send
cam.a|Caméra avant|Front camera
cam.b|Caméra arrière|Back camera
cam.c|Caméra intégrée|Built-in camera
cam.d|Logitech C920|Logitech C920
cam.tele|Choisir un iPhone ou un iPad…|Choose an iPhone or iPad…

touches|Touches|Keys
touches.aide|Envoyées à l’ordinateur, même celles que cet appareil garde pour lui.|Sent to the computer, even those this device keeps for itself.
k.cad|Ctrl + Alt + Suppr|Ctrl + Alt + Del
k.cad2|verrouiller, changer|lock, switch user
k.win|⊞ seule|⊞ alone
k.win2|menu Démarrer|Start menu
k.tab|Alt + Tab|Alt + Tab
k.tab2|changer d’app|switch apps
k.imp|Impr. écran|Print Screen
k.imp2|capture|screenshot
k.d|⊞ + D|⊞ + D
k.d2|bureau|desktop
k.l|⊞ + L|⊞ + L
k.l2|verrouiller|lock
k.f4|Alt + F4|Alt + F4
k.f42|fermer la fenêtre|close the window
k.esc|Échap|Esc
k.esc2|annuler|cancel
k.gest|Ctrl + Maj + Échap|Ctrl + Shift + Esc
k.gest2|Gestionnaire des tâches|Task Manager
k.f11|F11|F11
k.f112|plein écran|full screen
envoye|{n} envoyé.|{n} sent.
souris|Souris|Mouse
s.auto|Auto|Auto
s.bureau|Souris du bureau|Desktop mouse
s.jeu|Souris des jeux|Game mouse
sm.auto|Auto|Auto
sm.bureau|Du bureau|Desktop
sm.jeu|Des jeux|Game
souris.aide|Auto passe en souris des jeux quand un jeu est en plein écran sur l’ordinateur.|Auto switches to the game mouse when a game is full screen on the computer.
stylet|Stylet|Pen
st.p|Pression|Pressure
st.s|Souris|Mouse
immersif|Mode immersif|Immersive mode
im.plein|En plein écran|In full screen
im.toujours|Toujours|Always
im.jamais|Jamais|Never
immersif.aide|Alt+Tab, la touche ⊞ et les autres raccourcis du système vont à l’ordinateur.|Alt+Tab, the ⊞ key and the system’s other shortcuts go to the computer.
menu|Menu de session|Session menu
me.barre|Barre en haut|Top bar
me.bouton|Bouton flottant|Floating button
presse|Presse-papiers partagé|Shared clipboard
manettes|Manettes|Controllers
manette1|DualSense de Camille|Camille’s DualSense
manette2|Manette Xbox|Xbox controller
joueur|Joueur {n}|Player {n}
manettes.n|{n} manettes|{n} controllers
mv|Manette vue par les jeux|Controller seen by games
manVue|Manette vue par les jeux|Controller seen by games
mv.vu|Vue par les jeux|Seen by games
mv.auto|Auto|Auto
mv.ds|DualSense|DualSense
mv.xbox|Xbox|Xbox
mva.auto|La DualSense si votre ordinateur peut la montrer aux jeux, une manette Xbox sinon.|The DualSense if your computer can show it to games, an Xbox controller otherwise.
mva.ds|Les jeux affichent les touches de la DualSense. Les plus anciens peuvent ne pas la reconnaître.|Games show the DualSense buttons. Older ones may not recognise it.
mva.xbox|Pour les jeux qui ne connaissent que les manettes Xbox.|For games that only know Xbox controllers.
mv.change|La manette se reconnecte un instant.|The controller reconnects for a moment.
mv.x|Les jeux la voient comme une manette Xbox, avec toutes ses touches.|Games see it as an Xbox controller, with all its buttons.
mf.gyro|Gyroscope|Gyroscope
mf.pave|Pavé tactile|Touchpad
mf.gach|Gâchettes adaptatives|Adaptive triggers
mf.vib|Vibrations|Rumble
mf.hd|Vibrations HD|HD rumble
mf.usb|en USB|over USB
mf.pas|pas en Xbox|not as Xbox
vib|Vibrations|Rumble
haptique|Retour haptique|Haptic feedback
toucher|Toucher|Touch
to.pave|Pavé tactile|Touchpad
to.direct|Toucher direct|Direct touch
toucher.aide|Pavé tactile : tout l’écran déplace le pointeur. Toucher direct : le pointeur va là où le doigt touche.|Touchpad: the whole screen moves the pointer. Direct touch: the pointer goes where your finger lands.
clavier|Clavier|Keyboard
kbAuto|Ouvrir le clavier tout seul|Open the keyboard automatically
def.fen|Comme la fenêtre|Match the window
kbAuto.aide|Il s’ouvre quand vous touchez un champ de texte, et se referme quand vous le quittez.|It opens when you tap a text field, and closes when you leave it.
pin.abc|Clavier complet|Full keyboard
pin.eff|Effacer|Delete
pin.ok|Valider|Enter
clavier.cache|Replier le clavier|Hide the keyboard
pad|Manette à l’écran|On-screen controller
padc|Manette|Controller
pad.complete|Complète|Full
pad.simple|Simple|Simple
pad.versS|Manette simple|Simple controller
pad.versC|Manette complète|Full controller
tele.tel|Télécommande en souris|Remote as mouse
tele.man|Manette en souris|Controller as mouse
tele.man2|Stick gauche : pointeur. A : clic. X : clic droit.|Left stick: pointer. A: click. X: right click.
tele.texte|Taper du texte|Type text
raccourcis|Raccourcis|Shortcuts
raccourcis.tous|Tous les raccourcis|All shortcuts
raccourcis.fermer|Fermer les raccourcis|Close shortcuts
plein|Plein écran|Full screen
plein.non|Quitter le plein écran|Exit full screen

pg.partager|Partager|Share
pg.preter|Prêter|Lend
pg.enreg|Enregistrer|Record
pg.sous|Avec un code|With a code
sh.titre|Partager {n}|Share {n}
sh.intro|Quelqu’un regarde ou joue avec vous, depuis son appareil. Vous gardez la main.|Someone watches or plays with you, from their own device. You stay in control.
sh.creer|Créer un code|Create a code
sh.code|Code|Code
sh.qr|QR code du partage|QR code for the share
sh.lien|Copier le lien|Copy link
sh.copie|Lien copié.|Link copied.
sh.nouveau|Nouveau code|New code
sh.aide|« Rejoindre avec un code » dans KyberNow Link, ou ce lien dans un navigateur. Hors de chez vous, vous acceptez chaque invité.|“Join with a code” in KyberNow Link, or this link in a browser. Away from home, you accept each guest.
sh.demande|{n} demande à rejoindre|{n} wants to join
sh.demandeAvis|{n} demande à rejoindre.|{n} wants to join.
sh.via|iPhone ou iPad · hors de chez vous|iPhone or iPad · away from home
sh.via2|Navigateur · depuis 3 min|Browser · for 3 min
sh.via3|iPhone ou iPad · hors de chez vous · moins d’une minute|iPhone or iPad · away from home · under a minute
accepter|Accepter|Accept
refuser|Refuser|Decline
sh.invites|Invités|Guests
sh.personne|Personne pour l’instant.|Nobody yet.
sh.manettes|Manettes|Controllers
sh.clavier|Clavier et souris|Keyboard and mouse
sh.retirer|Retirer|Remove
sh.parler|Laisser les invités parler|Let guests speak
sh.arreter|Arrêter le partage|Stop sharing
sh.arrete|Partage arrêté.|Sharing stopped.
n.inv1|1 invité|1 guest
n.inv|{n} invités|{n} guests
n.dem1|1 demande|1 request
r.spectateur|Spectateur|Spectator
r.joueur|Joueur|Player
r.clavier|Clavier et souris|Keyboard and mouse
r.tout|Joueur, clavier et souris|Player, keyboard and mouse
pr.titre|Prêter {n}|Lend {n}
pr.intro|Votre ami joue seul sur l’ordinateur. Votre session se fermera quand votre ami arrivera.|Your friend plays alone on the computer. Your session will close when your friend arrives.
pr.duree|Durée|Duration
pr.d1|1 heure|1 hour
pr.d2|2 heures|2 hours
pr.d4|4 heures|4 hours
pr.d0|Jusqu’à ce que je reprenne|Until I take it back
pr.steam|Compte Steam|Steam account
pr.s1|Son compte Steam|Their Steam account
pr.s2|Votre compte Steam|Your Steam account
pr.avert|Votre ami ne voit ni votre bureau ni vos fenêtres, mais un jeu peut lire vos fichiers : prêtez à des amis de confiance.|They see neither your desktop nor your windows, but a game can read your files: lend to friends you trust.
pr.valable|Pour une séance, valable 24 h.|For one session, valid for 24 h.
pr.annuler|Annuler le code|Cancel code
en.titre|Enregistrer la session|Record the session
en.intro|L’image et le son vont dans un fichier, sur l’ordinateur. Tout le monde dans la session le voit.|The picture and sound go into a file on the computer. Everyone in the session sees it.
en.go|Enregistrer|Record
en.stop|Arrêter l’enregistrement|Stop recording
en.en|Enregistrement|Recording
en.avis|Enregistrement lancé sur l’ordinateur.|Recording started on the computer.
en.fin|Enregistrement terminé : retrouvez-le dans Admin › Enregistrements.|Recording saved: find it in Admin › Recordings.
en.pyro|PyroWave et AV1 ne s’enregistrent pas : passez en HEVC ou H.264.|PyroWave and AV1 can’t be recorded: switch to HEVC or H.264.
en.hote|{n} enregistre la session.|{n} is recording the session.

or.ecran|Écran affiché|Display shown
or.e|Écran {n}|Display {n}
or.adapter|À la taille de cet écran|Sized for this screen
or.remettre|Remettre {n}|Back to {n}
or.plus|Ajouter un écran|Add a display
cote|Sa place|Its place
cote.g|À gauche|Left
cote.d|À droite|Right
or.retirer|Retirer|Remove
or.retire|{n} n’est plus un écran. Ses fenêtres sont revenues sur l’écran 1.|{n} is no longer a display. Its windows are back on display 1.
or.ajoute|{n} est maintenant un écran de votre ordinateur.|{n} is now a display of your computer.
ec.intro|Un autre appareil devient un écran de {n}. Vous y glissez vos fenêtres.|Another device becomes a display of {n}. Drag your windows onto it.
ec.sur|Sur quel appareil ?|Which device?
ec.att|Demande envoyée à {n}|Request sent to {n}
ec.attT|Acceptez-la sur cet appareil. Il ne la posera que la première fois.|Accept it on that device. It only asks the first time.
ec.annule|Annuler|Cancel
su.titre|Continuer sur…|Continue on…
su.aide|Votre session, ou une seule fenêtre, passe sur un autre appareil.|Your session, or just one window, moves to another device.
su.choisir|Choisir|Choose
quoi|Ce qui change d’appareil|What moves
quoi.tout|Toute la session|The whole session
quoi.fen|Une fenêtre|One window
fen|Fenêtre|Window
fen.0|Tournage du 14 janvier|Shoot on 14 January
fen.1|Budget|Budget
su.fini|La session continue sur {n}|The session continues on {n}
su.finiT|Tout est resté ouvert. Vous pouvez la reprendre ici quand vous voulez.|Everything stayed open. You can bring it back here whenever you like.
su.ici|Reprendre ici|Bring back here
su.fen|« {n} » continue sur {m}.|“{n}” continues on {m}.
su.sur|Sur {n}|On {n}
su.rev|« {n} » est revenue ici.|“{n}” is back here.
or.autres|Vos autres ordinateurs|Your other computers
or.ouvrir|Ouvrir|Open
or.afficher|Afficher|Show
or.reveil|Réveiller|Wake
or.reveille|Réveil de l’ordinateur…|Waking the computer…
or.ligne|En ligne|Online
or.hors|Hors ligne|Offline
or.session|En session|In session
or.ouvert|{n} s’ouvre dans une autre fenêtre.|{n} opens in another window.
or.regler|Votre ordinateur|Your computer

st.titre|Statistiques|Statistics
st.sous|de la capture à votre écran|from capture to your screen
st.trajet|Trajet d’une image|Path of a frame
st.une|1 image|1 frame
st.ordi|Sur l’ordinateur|On the computer
st.reseau|Réseau|Network
st.ici|Sur cet appareil|On this device
e.capture|Capture|Capture
e.encodage|Encodage|Encoding
e.envoi|Envoi|Sending
e.reseau|Réseau|Network
e.decodage|Décodage|Decoding
e.affichage|Affichage|Display
ea.capture|De la capture de l’image au début de son encodage|From capturing the frame to the start of its encoding
ea.encodage|Compression de l’image par la carte graphique de l’ordinateur|Frame compression by the computer’s graphics card
ea.envoi|Mise en paquets et départ sur le réseau|Packetising and sending over the network
ea.reseau|Du départ de l’ordinateur à l’image complète reçue ici|From leaving the computer to the full frame received here
ea.decodage|Décompression de l’image par cet appareil|Frame decompression by this device
ea.affichage|Rendu et attente du prochain rafraîchissement de l’écran|Rendering and waiting for the display’s next refresh
st.latence|Latence|Latency
st.debit|Débit|Bitrate
st.trente|30 dernières secondes|Last 30 seconds
st.vise|Débit visé|Target bitrate
st.va|{n} Mbit/s · Auto|{n} Mbit/s · Auto
st.vm|{n} Mbit/s · réglé à la main|{n} Mbit/s · set by hand
st.vf|{n} Mbit/s · fixe|{n} Mbit/s · fixed
st.vp|{n} Mbit/s · PyroWave, Auto en pause|{n} Mbit/s · PyroWave, Auto paused
st.vb|{n} / {m} Mbit/s · baissé, réseau saturé|{n} / {m} Mbit/s · lowered, network saturated
st.pertes|Pertes · 30 s|Losses · 30 s
st.ip|Images perdues|Lost frames
st.pp|Paquets perdus|Lost packets
st.ic|Images clés|Keyframes
st.chemin|Connexion|Connection
ch.aide|L’image prend le chemin le plus court. En échange, cet appareil et l’ordinateur voient l’adresse IP l’un de l’autre.|The picture takes the shortest path. In return, this device and the computer can see each other’s IP address.
ch.non|Ce réseau ne la permet pas : la session reste sur le relais.|This network doesn’t allow it: the session stays on the relay.
ch.inv|Un invité passe toujours par le relais.|A guest always goes through the relay.
ch.oui|Connexion directe : l’image arrive {n} ms plus tôt.|Direct connection: the picture arrives {n} ms sooner.
ch.rel|La session passe par le relais.|The session goes through the relay.
st.ar|aller-retour {n} ms|round trip {n} ms
st.mes|Mesures|Measurements
st.mesv|98 % des images|98% of frames
st.sonv|tampon 20 ms · sortie 12 ms|buffer 20 ms · output 12 ms
st.epingle|Garder à l’écran|Keep on screen
st.il|il y a {n} s|{n} s ago

fin|Se déconnecter|Disconnect
fin.invite|Quitter le partage|Leave
fin.ami|Rendre l’ordinateur|Give back the computer
fin.t|Se déconnecter de {n} ?|Disconnect from {n}?
fin.enreg|L’enregistrement s’arrête, et le fichier reste sur l’ordinateur.|Recording stops, and the file stays on the computer.
fin.part|Le partage s’arrête : {n}.|Sharing stops: {n}.
fin.rester|Rester|Stay
fin.amiT|Rendre l’ordinateur à {n} ?|Give the computer back to {n}?
fin.ami1|Vous déconnecter ferme la session : vous pouvez revenir pendant 15 min.|Disconnecting closes the session: you can come back for 15 min.
fin.ami2|Rendre l’ordinateur termine le prêt.|Giving it back ends the loan.

inv.sur|Invité sur {n}|Guest on {n}
ami.par|Prêté par {n}|Lent by {n}
ami.reste|Encore 1 h 20|1 h 20 left
inv.arrive|Vous regardez l’écran de {n}.|You are watching {n}’s screen.
inv.peut|Vous pouvez jouer à la manette.|You can play with a controller.

fa.titre|Le réseau ralentit|The network is slowing down
fa.texte|Le débit est passé de {n} à 24 Mbit/s pour que l’image reste fluide.|The bitrate went from {n} to 24 Mbit/s to keep the picture smooth.
fa.alleger|Alléger l’image|Lighten the picture
fa.pourquoi|Voir pourquoi|See why
fa.fait|Image en 1920 × 1080 à 60 Hz, pour cette session.|Picture at 1920 × 1080 and 60 Hz, for this session.
co.titre|La connexion est coupée|The connection dropped
co.texte|Votre ordinateur continue de tourner. L’image reprendra où elle en était.|Your computer keeps running. The picture will pick up where it left off.
co.essai|Nouvel essai dans {n} s|Next try in {n} s
co.cours|Reconnexion…|Reconnecting…
co.maintenant|Réessayer|Try again
co.reprise|C’est reparti, après {n} s d’interruption.|You’re back, after a {n} s interruption.
au.titre|La session sur {n} est terminée|The session on {n} has ended
au.texte|Un autre appareil a pris la main, ou Admin y a mis fin.|Another device took over, or Admin ended it.
au.main|Reprendre la main|Take back control
au.accueil|Revenir à l’accueil|Back to home
re.avis|Hors de chez vous : l’image passe par le relais.|Away from home: the picture goes through the relay.

ps.ds|DualSense|DualSense
ps.cs|Clavier et souris|Keyboard and mouse
ps.csT|Le clavier et la souris tiennent lieu de manette. Une manette branchée les remplace.|The keyboard and mouse stand in for a controller. A connected controller replaces them.
ps.veille|Mettre la console en veille|Put the console in rest mode
ps.veilleC|Mettre en veille|Rest mode
ps.dodo|La console se met en veille.|The console is going into rest mode.
ps.prend|Prendre la souris|Capture the mouse
ps.rend|Rendre la souris|Release the mouse
ps.pourrendre|Ctrl+Alt+Maj+M pour rendre la souris.|Ctrl+Alt+Shift+M to release the mouse.
ps.souris|Souris|Mouse
ps.sourisT|Prise, elle tourne la caméra et ne sort plus de l’image.|Captured, it turns the camera and stays inside the picture.
ps.touches|Régler les touches|Set up the keys
ps.usb|Les vibrations HD passent par la manette branchée en USB.|HD haptics go through the controller plugged in over USB.
ps.apres|À la prochaine partie|From the next game
ps.264|La PS4 n’envoie que du H.264.|The PS4 only sends H.264.
ps.recu|Reçu|Received
ps.demande|Débit demandé|Requested bitrate
ps.repare|Images réparées|Repaired frames
ps.clic|Cliquez dans l’image pour jouer au clavier et à la souris.|Click the picture to play with keyboard and mouse.
ps.tapez|Tapez votre texte. Entrée pour valider, Échap pour annuler.|Type your text. Return to accept, Esc to cancel.
ps.protege|La console ne peut pas diffuser ce qu’elle affiche.|The console can’t stream what it’s showing.
ps.fin|La partie s’est arrêtée|The game stopped
ps.finT|La console est déjà jouée à distance par un autre appareil.|The console is already being played remotely by another device.
ps.encore|Réessayer|Try again
web.clique|Cliquer pour le son|Click for sound
web.touche|Toucher pour le son|Tap for sound
refus.micro|{n} n’a pas de micro virtuel : voyez Admin › Image et son.|{n} has no virtual microphone: see Admin › Picture and sound.
refus.cam|La caméra virtuelle n’est pas installée sur {n}. Mettez à jour la Station, ou réinstallez-la.|{n}’s virtual camera isn’t installed. Update the Station, or reinstall it.
refus.acces|KyberNow Link n’a pas accès au micro. Autorisez-le dans les réglages de cet appareil.|KyberNow Link can’t access the microphone. Allow it in this device’s settings.
refus.hdr|L’ordinateur n’a pas pu passer en HDR : image en SDR.|The computer couldn’t switch to HDR: picture in SDR.
pads.non|Manettes indisponibles sur cet ordinateur.|Controllers unavailable on this computer.
ctrlCmd|Ctrl agit comme ⌘|Ctrl acts as ⌘
ctrlCmd.aide|Copier, coller et les autres raccourcis du Mac avec Ctrl, comme sur un PC. La touche ⊞ devient ⌃.|Copy, paste and the Mac’s other shortcuts with Ctrl, as on a PC. The ⊞ key becomes ⌃.
k.m1|⌘ ⇥|⌘ ⇥
k.m12|changer d’app|switch app
k.m2|⌘ Espace|⌘ Space
k.m22|Spotlight|Spotlight
k.m3|⌃ ⌘ Q|⌃ ⌘ Q
k.m32|verrouiller|lock
k.m4|⇧ ⌘ 5|⇧ ⌘ 5
k.m42|capture|screenshot
k.m5|⌥ ⌘ Échap|⌥ ⌘ Esc
k.m52|forcer à quitter|force quit
or.quatre|Quatre ordinateurs au plus en même temps. Fermez une session pour en ouvrir une autre.|Four computers at most at the same time. Close a session to open another.
ecr.images|Premières images|First frames
ecr.non|L’ordinateur n’a pas pu créer cet écran.|The computer could not create this display.
rc.partie|Partie PlayStation|PlayStation game
rc.cM|Prendre ou rendre la souris|Capture or release the mouse
ab.titre|Vous êtes toujours là ?|Are you still there?
ab.hote|Rien n’a bougé depuis 30 min. Sans réponse, la session se ferme ; vos fenêtres restent ouvertes.|Nothing has moved for 30 min. With no answer, the session closes; your windows stay open.
ab.inv|Rien n’a bougé depuis 30 min. Sans réponse, vous quittez le partage.|Nothing has moved for 30 min. With no answer, you leave the share.
ab.ami|Rien n’a bougé depuis 30 min. Sans réponse, l’ordinateur est rendu à {n}.|Nothing has moved for 30 min. With no answer, the computer goes back to {n}.
ab.rec|Rien n’a bougé depuis 30 min. La session reste ouverte tant que l’enregistrement tourne, et se fermera ensuite.|Nothing has moved for 30 min. The session stays open while recording, and closes afterwards.
ab.rester|Rester|Stay
ab.stop|Arrêter l’enregistrement|Stop recording
ab.reste|Il reste {n}|{n} left
ar.barre|Le menu est en haut de l’écran : approchez le pointeur du bord.|The menu is at the top of the screen: move the pointer to the edge.
ar.bouton|Le menu est dans ce bouton. Glissez-le où il ne gêne pas.|The menu is in this button. Drag it out of the way.
ar.tact|Le menu se tire depuis le bord droit de l’écran.|Pull the menu in from the right edge of the screen.
ar.tele|Retour ou {c} : menu et raccourcis|Back or {c}: menu and shortcuts
ar.manette|{c} : barre et raccourcis|{c}: bar and shortcuts
ar.manetteM|{c} : menu et raccourcis|{c}: menu and shortcuts
rc.clavier|Clavier|Keyboard
rc.reste|Ces touches restent à l’app, même en mode immersif.|These keys stay with the app, even in immersive mode.
rc.prefixe|Ctrl+Alt+Maj+|Ctrl+Alt+Shift+
rc.B|Ouvrir ou fermer la barre|Open or close the bar
rc.C|Caméra : allumer ou éteindre|Camera: on or off
rc.D|Se déconnecter|Disconnect
rc.F|Plein écran|Full screen
rc.M|Souris des jeux ou du bureau|Game or desktop mouse
rc.O|Écrans et autres ordinateurs|Displays and other computers
rc.P|Stylet : pression ou souris|Pen: pressure or mouse
rc.R|Enregistrer ou arrêter|Record or stop
rc.S|Statistiques|Statistics
rc.V|Micro : envoyé ou coupé|Microphone: on or off
rc./|Tous les raccourcis|All shortcuts
rc.immersif|Mode immersif|Immersive mode
rc.im0|En plein écran : tout le clavier va à l’ordinateur, raccourcis du système compris.|In full screen: the whole keyboard goes to the computer, system shortcuts included.
rc.im1|Alt+Tab, ⊞, Ctrl+Échap|Alt+Tab, ⊞, Ctrl+Esc
rc.im1t|Vont à l’ordinateur|Go to the computer
rc.im2|Ctrl+Alt+Suppr|Ctrl+Alt+Del
rc.im2t|Reste à ce PC. Pour l’ordinateur : Commandes › Touches|Stays on this PC. For the computer: Controls › Keys
rc.manette|Manette|Controller
rc.ma1|L1 + R1 + Start + Select|L1 + R1 + Start + Select
rc.ma1t|Ouvrir ou fermer le menu|Open or close the menu
rc.ma1b|Ouvrir ou fermer la barre|Open or close the bar
rc.ma2|Croix, A, B|D-pad, A, B
rc.ma2t|Dans la barre ou le menu : aller, choisir, fermer|In the bar or menu: move, select, close
rc.souris|Manette en souris|Controller as mouse
rc.so1|Stick gauche|Left stick
rc.so1t|Pointeur|Pointer
rc.so2|Stick droit|Right stick
rc.so2t|Molette|Scroll wheel
rc.so3|A, X, B|A, X, B
rc.so3t|Clic, clic droit, clic du milieu|Click, right click, middle click
rc.so4|L1, R1|L1, R1
rc.so4t|Fenêtre précédente, suivante|Previous, next window
rc.tele|Télécommande|Remote
rc.te1|Retour|Back
rc.te1t|Menu|Menu
rc.te2|Croix, OK, Lecture|Arrows, OK, Play
rc.te2t|Flèches, Entrée, Espace|Arrow keys, Return, Space

tv.aide|Retour ou {c} : fermer le menu|Back or {c}: close the menu
tv.aideP|Retour : niveau précédent. {c} : retour au jeu|Back: previous level. {c}: back to the game
tv.aide2|Pendant le menu, les manettes pilotent KyberNow Link ; le jeu ne reçoit rien.|While the menu is open, the controllers drive KyberNow Link; the game receives nothing.

sc.appareil|Appareil|Device
sc.a.bureau|Ordinateur|Computer
sc.a.etroit|Fenêtre étroite|Narrow window
sc.a.tablette|Tablette|Tablet
sc.a.telephone|Téléphone|Phone
sc.a.debout|Téléphone debout|Phone, upright
sc.a.tele|Télé|TV
sc.contexte|Usage|Use
sc.jeu|Jeu|Game
sc.travail|Travail|Work
sc.etat|Situation|Situation
sc.menu|Menu de session|Session menu
sc.o.0|La session|The session
sc.o.1|Le réseau|The network
sc.o.2|L’image|The picture
sc.o.3|Vos appareils|Your devices
sc.o.4|Refus et cas particuliers|Refusals and special cases
sc.o.5|Au toucher|By touch
sc.o.6|Partie PlayStation|PlayStation game
sc.ps|PS5 du salon|Living room PS5
sc.e.normal|Votre session|Your session
sc.e.invite|Invité d’un partage|Guest of a share
sc.e.ami|Ordinateur prêté par un ami|Computer lent by a friend
sc.e.enregistrement|Enregistrement en cours|Recording
sc.e.absent|Toujours là ?|Still there?
sc.e.absentInv|Toujours là ? (invité)|Still there? (guest)
sc.e.absentRec|Toujours là ? (enregistrement)|Still there? (recording)
sc.e.autre|Reprise par un autre appareil|Taken over by another device
sc.e.faible|Connexion faible|Weak connection
sc.e.reprise|Reprise après une coupure|Back after a drop
sc.e.directe|Du relais à la connexion directe|From relay to direct
sc.e.relais|Par le relais seulement|Relay only
sc.e.taille|Fenêtre redimensionnée|Resized window
sc.e.tailleNon|Fenêtre redimensionnée, échec|Resized window, failed
sc.e.agrandir|Agrandissement|Upscaling
sc.e.agrandirNon|Agrandissement coupé tout seul|Upscaling turned itself off
sc.e.ecran|Ajouter un écran|Add a display
sc.e.suite|Continuer sur un autre appareil|Continue on another device
sc.e.manette|Manette vue par les jeux|Controller seen by games
sc.e.quatre|Quatre ordinateurs ouverts|Four computers open
sc.e.ecrans|Trois écrans, un refusé|Three displays, one refused
sc.e.micro|Micro et caméra refusés|Microphone and camera refused
sc.e.acces|Micro pas autorisé|Microphone not allowed
sc.e.hdr|HDR impossible|HDR not possible
sc.e.pads|Manettes indisponibles|Controllers unavailable
sc.e.mac|Face à un Mac|With a Mac
sc.e.champweb|Un champ, dans un navigateur|A text field, in a browser
sc.e.partie|Partie en cours|Game running
sc.e.partieC|Avec une manette|With a controller
sc.e.partieT|La console attend du texte|The console expects text
sc.e.partieM|Contenu protégé|Protected content
sc.e.partieF|Jouée ailleurs|Played elsewhere
sc.e.champ|Un champ de texte|A text field
sc.e.verrou|Code PIN de l’ordinateur|The computer’s PIN
sc.h.taille|Tirez un bord de la fenêtre|Drag an edge of the window
sc.h.champ|Touchez la recherche ou la note, puis à côté|Tap the search or the note, then outside
sc.h.verrou|Tapez un code, puis validez|Type a code, then confirm
sc.combo|Jouer la combinaison|Play the combination
sc.absent|Session fermée : personne n’a répondu|Session closed: nobody answered
sc.ouvrir|Ouvrir les commandes|Open the controls
sc.h.bureau|Montez le pointeur en haut de l’image|Move the pointer to the top of the picture
sc.h.bouton|Cliquez sur la pastille, ou lancez-la vers un bord|Click the button, or throw it to an edge
sc.h.tactile|Touchez la poignée, à droite de l’image|Tap the handle, on the right of the picture
sc.h.tele|Échap ouvre et remonte. Flèches et Entrée pour choisir.|Esc opens and goes back. Arrows and Enter to choose.
sc.fini|Session terminée|Session ended
sc.encore|Se reconnecter|Connect again
sc.pc|PC du bureau|Study PC
sc.poste|Poste de montage|Editing workstation
sc.sam|PC de Sam|Sam’s PC
`;
const typo=s=>s.replace(/« /g,'«\u202f').replace(/ »/g,'\u202f»').replace(/ ([;:!?])(?=\s|$)/g,(m,p)=>(p===':'?'\u00a0':'\u202f')+p);
const unites=s=>s.replace(/(\d|\}) (?=(ms|Mbit\/s|Hz|i\/s|fps|h|min|s|heures?|hours?)(?![a-zà-ÿ]))/gi,'$1\u00a0').replace(/(\d) × (\d)/g,'$1\u00a0×\u00a0$2').replace(/1 h 20/g,'1\u00a0h\u00a020');
const fr={},en={};
for(const l of X.trim().split('\n')){if(!l)continue;const[k,f,e]=l.split('|');fr[k]=unites(typo(f));en[k]=unites(e)}
window.TEXTES_SESSION={fr,en};
}
