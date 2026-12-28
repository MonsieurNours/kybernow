/* Deuxième passe : le site en photos, la ligne de produits, l'identité et l'accueil du relais.
   Écrits selon docs/ton-du-site.md et sources/notes-redaction.md. Rien ici ne remplace sources/. */
TEXTES.fr.v2={
 scene:{
  jeu:{title:'Jouez sur la télé du salon',text:'Vos jeux tournent sur l’ordinateur, avec sa carte graphique. Vous êtes sur le canapé, avec la manette.',alt:'Le soir, un couple joue sur le canapé, manettes en main. Le jeu remplit la télé.'},
  pro:{title:'Montez sur la machine du studio',text:'Le projet et la carte graphique restent sur la station de travail. Ses écrans s’affichent sur les vôtres.',alt:'Deux personnes devant deux écrans : le logiciel de montage à gauche, l’image du film à droite.'}},
 situ:{
  jeu:{title:'La partie vous suit',items:[
   {id:'train',title:'Reprenez votre partie dans le train',text:'Le jeu tourne chez vous. Loin de la maison, la connexion passe par le relais de KyberNow et l’image arrive sur votre téléphone. Il vous faut une bonne connexion mobile.',alt:'Dans un train, une femme joue sur son téléphone fixé à une manette.'},
   {id:'nuit',title:'Finissez la soirée au lit',text:'Vous passez de la télé à la console portable sans fermer le jeu. Il reste ouvert sur l’ordinateur.',alt:'Au lit, un homme sourit devant une console portable. À côté de lui, une femme lit.'}]},
  pro:{title:'Votre poste de travail vous suit',items:[
   {id:'chantier',title:'Ouvrez la maquette 3D devant votre client',text:'Le portable affiche l’image. Le modèle et le logiciel restent sur la machine de l’agence, et vous travaillez dessus depuis le chantier.',alt:'Sur un chantier, une architecte montre une maison en 3D sur un portable à son client.'},
   {id:'dessin',title:'Dessinez au stylet, dans le fauteuil',text:'La pression et l’inclinaison arrivent jusqu’à votre logiciel de dessin, qui tourne sur l’ordinateur du bureau.',alt:'Dans un fauteuil, un homme dessine au stylet sur une tablette.'}]}},
 outils:'Ce que vous gardez loin du bureau',
 reglages:'Ce qui est déjà prêt quand vous jouez',
 ligne:{title:'La ligne KyberNow',text:'Quatre produits. Vous en installez deux : la Station et Link.',items:{
  station:'S’installe sur l’ordinateur à retrouver et le prépare pour vos appareils.',
  link:'S’ouvre sur l’écran devant vous et affiche l’ordinateur.',
  share:'Fait entrer vos invités et vous relie à l’ordinateur quand vous êtes loin.',
  admin:'Règle les accès, la sécurité et le réseau de l’ordinateur, dans un navigateur.'}},
 usages:{title:'Pour une personne, un studio ou une équipe',jeu:'Faites essayer une version en cours sans envoyer les fichiers. Jusqu’à quatre personnes la voient, et vous choisissez qui joue.'},
 partage:{
  jeu:{alt:'Quatre amis rient sur un canapé, manettes en main.',places:'Places des invités',place:'Place {n}'},
  pro:{title:'Montrez votre travail ou prêtez une station',text:'KyberNow Share fait entrer d’autres personnes, avec un code, un lien ou un QR code.',alt:'Une équipe en réunion regarde un vélo en 3D sur un grand écran.',
   together:{title:'Regarder, puis reprendre la main',text:'Jusqu’à quatre personnes voient votre écran. Elles regardent, ou vous laissez l’une d’elles prendre le clavier. Vous le reprenez quand vous voulez.'},
   lend:{title:'Prêter une station',text:'Une personne à la fois travaille sur la machine quand vous ne vous en servez pas. Elle ouvre les apps que vous avez choisies. Si vous reprenez la machine, elle a deux minutes pour sauvegarder.'},
   note:'Un logiciel peut lire les fichiers de la machine. Prêtez-la à des personnes de confiance.',places:'Invités',regarde:'Regarde',main:'A la main',libre:'Place libre'}},
 plan:{label:'Le chemin de l’image',vous:'Votre ordinateur',app:'Votre appareil',nav:'Le navigateur',relais:'Relais',relaisV:'Votre relais',reseau:'Votre réseau',compte:'Votre compte'},
 id:{planche:'Les quatre logos',plancheT:'Le même symbole, le même nom, une étiquette. La moitié en cristal dit quel côté fait le travail.',
  regle:{station:'En haut à gauche : l’ordinateur.',link:'En bas à droite : l’écran devant vous.',share:'Les deux moitiés : l’ordinateur s’ouvre à d’autres.',admin:'Aucune : Admin règle le lien, il ne montre pas d’image.'},
  tetiere:'Construction',cote:['L’étiquette s’aligne sur la fin du nom.','Son bord gauche suit la coupe du symbole, à 45°.','En dessous de 9 px, elle ne rétrécit plus.'],
  etapes:['La dernière image','Le trait s’allume','Les moitiés s’écartent','L’image prend l’écran'],
  gesteT:'Au repos, la dernière image de l’ordinateur se voit dans le cristal, déformée par ses facettes. Le trait s’allume, les moitiés s’écartent, l’image se remet d’aplomb et vous êtes dedans.',avant:'Dans le cristal',avantT:'Ce que vous avez laissé à l’écran la dernière fois.'},
 relais:{prete:'Prêtée à {n}',libre:'Libre',reprise:'Reprise à 18 h'}
};
TEXTES.en.v2={
 scene:{
  jeu:{title:'Play on the living-room TV',text:'Your games run on the computer, with its graphics card. You’re on the sofa, with the controller.',alt:'In the evening, a couple play on the sofa, controllers in hand. The game fills the TV.'},
  pro:{title:'Edit on the studio machine',text:'The project and the graphics card stay on the workstation. Its displays appear on your screens.',alt:'Two people in front of two screens: the editing software on the left, the film on the right.'}},
 situ:{
  jeu:{title:'Your game comes with you',items:[
   {id:'train',title:'Pick up your game on the train',text:'The game runs at home. When you’re away, the connection goes through the KyberNow relay and the picture reaches your phone. You need a good mobile connection.',alt:'On a train, a woman plays on her phone, clipped to a controller.'},
   {id:'nuit',title:'Finish the evening in bed',text:'You go from the TV to the handheld without closing the game. It stays open on the computer.',alt:'In bed, a man smiles at a handheld console. Beside him, a woman is reading.'}]},
  pro:{title:'Your workstation comes with you',items:[
   {id:'chantier',title:'Open the 3D model in front of your client',text:'The laptop shows the picture. The model and the software stay on the machine at the practice, and you work on it from the building site.',alt:'On a building site, an architect shows her client a house in 3D on a laptop.'},
   {id:'dessin',title:'Draw with a pen, in the armchair',text:'Pressure and tilt reach your drawing software, which runs on the computer at the office.',alt:'In an armchair, a man draws with a pen on a tablet.'}]}},
 outils:'What you keep away from the office',
 reglages:'What’s already set up when you play',
 ligne:{title:'The KyberNow family',text:'Four products. You install two of them: the Station and Link.',items:{
  station:'Installs on the computer you want to reach and gets it ready for your devices.',
  link:'Opens on the screen in front of you and shows the computer.',
  share:'Lets your guests in, and links you to the computer when you’re away.',
  admin:'Sets who has access, security and the network for the computer, in a browser.'}},
 usages:{title:'For one person, a studio or a team',jeu:'Let people try a build without sending the files. Up to four people see it, and you choose who plays.'},
 partage:{
  jeu:{alt:'Four friends laughing on a sofa, controllers in hand.',places:'Guest seats',place:'Seat {n}'},
  pro:{title:'Show your work or lend a workstation',text:'KyberNow Share lets other people in, with a code, a link or a QR code.',alt:'A team in a meeting looks at a bicycle in 3D on a large screen.',
   together:{title:'Watch, then take over',text:'Up to four people see your screen. They watch, or you let one of them use the keyboard. You take it back whenever you like.'},
   lend:{title:'Lend a workstation',text:'One person at a time works on the machine while you’re not using it. They open the apps you have chosen. If you take it back, they have two minutes to save.'},
   note:'Software can read the files on the machine. Lend it to people you trust.',places:'Guests',regarde:'Watching',main:'In control',libre:'Free seat'}},
 plan:{label:'The path of the picture',vous:'Your computer',app:'Your device',nav:'The browser',relais:'Relay',relaisV:'Your relay',reseau:'Your network',compte:'Your account'},
 id:{planche:'The four logos',plancheT:'The same symbol, the same name, one label. The crystal half tells you which side does the work.',
  regle:{station:'Top left: the computer.',link:'Bottom right: the screen in front of you.',share:'Both halves: the computer opens up to others.',admin:'Neither: Admin adjusts the link and shows no picture.'},
  tetiere:'Construction',cote:['The label lines up with the end of the name.','Its left edge follows the cut in the symbol, at 45°.','Below 9 px it stops shrinking.'],
  etapes:['The last picture','The line lights up','The halves part','The picture takes the screen'],
  gesteT:'At rest, the computer’s last picture shows inside the crystal, bent by its facets. The line lights up, the halves part, the picture straightens and you are inside it.',avant:'Inside the crystal',avantT:'What you left on the screen last time.'},
 relais:{prete:'Lent to {n}',libre:'Free',reprise:'Back at 18:00'}
};
