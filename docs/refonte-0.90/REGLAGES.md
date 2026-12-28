# Réglages de KyberNow Link 0.90

Maquette : [Votre ordinateur](http://localhost:5220/cristal/#computer), [Réglages de l'app](http://localhost:5220/cristal/#settings), [téléphone](http://localhost:5220/cristal/#phoneset). Code : `cristal/computer.js`, `reglages.css`, `textes-reglages.js`, fin de `schemas.js`.

## Architecture

La question qui range tout : **où le changement a-t-il lieu ?** Le menu porte les vrais noms, jamais « client » ni « hôte ». Une rubrique ne mélange pas deux lieux.

| Lieu | Vaut pour | Rubriques | Droit |
|---|---|---|---|
| « Ce Mac » (la moitié de cristal) | cet appareil, face à cet ordinateur | Image · Son, micro et caméra · Commandes · Connexion | aucun |
| « PC du bureau » (la moitié claire) | tous les appareils qui s'y connectent | Écrans et son · Veille et réveil · Applications · Invités · Prêt · Enregistrements · Mise à jour | appareil de confiance |
| Fiche (un clic sur le nom) | cet appareil | nom, teinte, informations, retirer | aucun |
| Réglages de l'app (depuis Link) | tous vos ordinateurs | Comptes · Général · Ce Mac · Raccourcis · PlayStation · Mises à jour · À propos | aucun |
| Admin | l'ordinateur | accès, sécurité, réseau, moteur, journaux | mot de passe |

- **Image est la première rubrique, ouverte d'office.** Les profils sont en haut, format et débit juste dessous, visibles sans défiler. Pas de mode expert.
- **Chaque profil montre ce qu'il choisit** (format, débit, couleurs, transport). Changer l'un des quatre donne « Personnalisé, à partir de Jeu » et « Revenir à Jeu ». Un réglage remis à la valeur du profil ne compte plus comme un écart.
- **La vitre** compare l'image de l'ordinateur et celle que vous recevez, de part et d'autre de la coupe. Netteté et délai sont des rangs de 1 à 5, pas des mesures. Seul le débit est un nombre.
- **La recherche** comprend les mots des habitués : codec, bitrate, transport, vsync, VRR, Alt+Tab, Wake-on-LAN.
- Sans le droit, ou ordinateur éteint : les rubriques de l'ordinateur restent lisibles, verrouillées, avec la raison. Celles de l'appareil se règlent toujours. Exception : « Veille et réveil » reste ouverte quand l'ordinateur dort, avec le bouton « Réveiller ».
- **Le réveil ne se vante pas.** « Demande envoyée par Mac de l'atelier » n'est pas une réussite. Sans réponse, on dit que la demande est partie, que rien ne prouve qu'elle est arrivée, et trois choses à vérifier.
- **Priorité des titres** : « Un titre choisi sur l'accueil passe avant cette app. » Les titres, les favoris et ce qui est caché sont ceux de l'accueil de Link (`JEUX`).

## Mouvement

Tout passe par `Mouv` (`cristal/mouvement.js`) ; les anciennes animations d'entrée ont disparu.

| Geste | Ce qui bouge |
|---|---|
| Changer de rubrique | l'ancienne page part, la nouvelle arrive de la droite si l'on descend dans la liste, de la gauche si l'on remonte ; le repère glisse dans le menu |
| Téléphone : ouvrir, revenir | la page avance, puis recule ; la liste revient où elle était |
| Menu déroulant, droits de l'appareil, test Auto | naît de sa commande, au-dessus ou au-dessous selon la place |
| Détail (sur mesure, fenêtre, relais, essai de manette, « Voir les titres ») | se déplie en hauteur |
| Recherche | seuls les nouveaux résultats entrent |
| Profil | la plaque et son coin de cristal glissent |
| Valeur changée | seul l'élément touché change : la page est mise à jour en place (`fond`), le focus et le défilement restent |

## Tous les réglages

« Prochaine » : ne s'applique qu'à la prochaine connexion. ★ : nouveau ou à créer. (n) : fonction n de `FONCTIONS.md`. Les fonctions 4 et 5 dépendent de l'étude technique : dessinées, pas promises.

### Cet appareil, face à cet ordinateur

| Rubrique | Réglage | Valeurs |
|---|---|---|
| Image, selon le profil | Profil | Jeu, Bureau, Max, Auto |
| | Format vidéo | Auto, HEVC, H.264, AV1, PyroWave ; la raison s'affiche quand un format est impossible |
| | Débit | 5 à 500 Mbit/s, 2 500 en PyroWave ; limite du réseau mesurée par le test |
| | Couleurs ★ | Standard, Texte net (4:4:4), HDR |
| | Quand une image se perd (Transport) | Rapide, Fiable |
| Image, quel que soit le profil | Débit adaptatif | oui, non ; en pause en PyroWave |
| | Définition | Comme cet écran, Comme la fenêtre ★ (8, ordinateurs seulement), Au plus 4K, Sur mesure |
| | Agrandir l'image à la taille de l'écran ★ (10) | oui, non ; se coupe seul si l'appareil est trop lent ; avant/après dessiné |
| | Netteté ★ (10) | 0 à 100 % par pas de 5, 40 % d'office ; grisée quand l'agrandissement est coupé |
| | Images par seconde ★ | Comme cet écran, 60, 30 |
| | Affichage des images | Synchronisé, Immédiat (note sur le VRR) |
| | Écrans affichés | Auto, Cet écran, Tous les écrans |
| | Garder la dernière image | oui, non |
| Son, micro et caméra | Son | Auto, Stéréo, 5.1, 7.1, Sur l'ordinateur |
| | Micro | oui, non ; coupé au départ |
| | Définition de la caméra | 720p, 1080p |
| Commandes | Souris | Auto, Du bureau, Des jeux |
| | Stylet | Pression, Souris |
| | Mode immersif | En plein écran, Toujours, Jamais |
| | ⌘ envoyée comme Ctrl | oui, non ; Mac vers PC (Windows et Linux vers un Mac : « Ctrl agit comme ⌘ ») |
| | Menu de session | Barre en haut, Bouton flottant ; premier réglage de la rubrique, deux aperçus animés au survol et au clavier ; ordinateurs seulement ; valeur commune `CHOIX` « menu » |
| | Ouvrir le clavier tout seul ★ (1) | oui, non ; téléphone et tablette seulement |
| | Manette vue par les jeux ★ (5) | Auto, DualSense, Xbox ; liste de ce qui marche ; note sur l'anti-triche ; avis si le pilote manque |
| | Presse-papiers partagé | oui, non |
| Connexion | Chemin utilisé aujourd'hui ★ (4) | à lire : directe sur votre réseau, directe par Internet, par le relais |
| | Connexion directe hors de chez vous ★ (4) | oui, non ; éteinte d'office ; dit que l'adresse IP devient visible ; grisée si Admin ne l'autorise pas |
| | Vos invités ★ (4) | toujours par le relais, sans réglage |
| | Se reconnecter après une coupure | oui, non |
| | Dernière session | à lire : médiane, 95 %, trajet de l'image |

### L'ordinateur (appareil de confiance)

| Rubrique | Réglage | Valeurs |
|---|---|---|
| Écrans et son | Écran à la taille de l'appareil | Avec les apps, Toujours, Jamais ; prochaine, à confirmer |
| | Si un jeu change la définition | Suivre le jeu, Garder la taille |
| | Permettre le HDR | oui, non |
| | Contraste du bureau en HDR (Windows) | Doux, Celui de Windows |
| | Envoyer le son aux appareils | Avec les apps, Toujours, Jamais ; prochaine, à confirmer |
| | Qualité du son | Standard, HD, Studio |
| | Secours | Essayer 15 s, Rallumer mes écrans |
| Veille et réveil | Réveil depuis vos appareils | état ; se règle dans Admin |
| | Réveillé par ★ (2) | Auto, ou un de vos ordinateurs allumés ; reste réglable quand l'ordinateur dort |
| | Peut réveiller vos autres ordinateurs ★ (2) | oui, non |
| | Essayer le réveil ★ (2) | envoi, attente, « Toujours pas de réponse » ou « en ligne » |
| | Rester éveillé pendant une session ★ | oui, non |
| | Démarrer la Station avec l'ordinateur | oui, non |
| Applications | Au début de la session, par appareil | Aucune, Steam Big Picture, Playnite, une autre |
| | Fermer l'app à la fin | oui, non |
| | Ne rien ouvrir en profil Bureau | oui, non |
| | Montrer les titres sur l'accueil ★ (3) | oui, non |
| | Titres trouvés ★ (3) | par origine ; favori, montré ou caché pour chacun |
| | Titres que voient les invités ★ (3) | Aucun, Vos favoris, Ceux de l'accueil |
| | Titres que voient les emprunteurs ★ (3) | les apps permises dans Prêt |
| Invités | Autoriser le partage, Laisser les invités parler | oui, non |
| | Partage en cours | code, lien, demandes, rôle de chacun, retirer, arrêter |
| Prêt | Autoriser le prêt | oui, non |
| | Durée proposée, Compte Steam, Apps permises, Votre prénom | 1 h, 2 h, 4 h, Sans limite ; le sien ou le vôtre ; liste ; texte |
| | Amis et créneaux | semaine |
| Enregistrements | Permettre l'enregistrement | oui, non |
| | Garder les vidéos, Dossier | 7, 30, 90 jours, Toujours ; dossier |
| | Dernières vidéos | lire, télécharger, supprimer |
| Mise à jour | Version, Versions reçues, Redémarrer la Station | Stables, Bêta |

### L'app

| Rubrique | Réglages |
|---|---|
| Comptes | gérer, se déconnecter, ajouter, un autre relais, iCloud (Apple) |
| Général | langue, apparence, sons de l'interface ★, ouvrir avec votre session, revoir l'accueil |
| Ce Mac | formats décodés, réglage du HDR (prochaine : documenté), micro utilisé, écho et bruit, essai de manette ; « Sur batterie » sous Windows |
| Raccourcis | la liste, rappel à chaque session |
| PlayStation | comptes, consoles, associer, envoyer à un appareil |
| Mises à jour | rechercher, versions reçues |
| À propos | version, envoyer le journal, logiciels libres |

## À la télé, et le prêt

Scènes [tvset](http://localhost:5220/cristal/#tvset) et [pret](http://localhost:5220/cristal/#pret), fichiers `cristal/suite.js`, `suite.css`, `textes-suite.js`. Les règles, les valeurs et les mots viennent de `computer.js` (`window.REGLES`).

- **Télé** : trois niveaux, rubrique, réglage, décision. L'aperçu garde sa place et montre le choix visé avant qu'on valide. Un interrupteur bascule tout de suite ; le débit et la netteté se règlent à gauche et à droite. Titres, amis et créneaux renvoient à l'ordinateur ou au téléphone.
- **Propre à la télé** : caler la télé sur la session, audio spatial, son en retard, télécommande en souris, menu par Retour ou L1 + R1 + Start + Select, vibrations, vitesse de la manette en souris, bouton Guide, ordre des joueurs.
- **Journal** : ce qu'il contient et ce qu'il ne contient jamais, puis le QR code. Rien ne part avant.
- **Prêt** : 24 moments, vus chez l'hôte, chez l'ami, et sur l'écran du PC. `PRET.ouvre('hote'|'ami',moment,appareil)` ouvre la scène au bon endroit.

## Ce qui a bougé

- Format, débit, transport et couleurs : réunis sous le profil qui les choisit.
- HDR et texte net : un seul choix à trois valeurs, car ils s'excluent.
- D'Admin vers Link : écrans et HDR de l'ordinateur, envoi et qualité du son, app au démarrage, partage, prêt, enregistrements, canal de mise à jour.
- Restent dans Admin : accès, comptes, appareils, relais, ports, moteur, plafond PyroWave, VB-CABLE, presse-papiers permis dans chaque sens, « toutes les manettes en Xbox 360 », journaux.
- Vers la fiche : nom, système, carte graphique, adresse, empreinte, retrait.

## À trancher

1. **Couleurs.** Aujourd'hui, le HDR allumé d'office prive Bureau de son texte net. La maquette donne le texte net à Bureau et le HDR aux autres. D'accord ? Le HDR compterait alors dans « Personnalisé », ce que le cœur ne fait pas.
2. **Images par seconde** séparées de la définition : nouveau réglage pour le cœur.
3. **Prochaine connexion.** Seul le réglage du HDR est documenté ainsi. Vérifier dans le code « Écran à la taille de l'appareil » et « Envoyer le son ».
4. **Écran virtuel** : il existe aujourd'hui dans l'app et dans Admin. La maquette n'en garde qu'un, sur l'ordinateur.
5. **Applications** : un appareil sans le droit devrait-il pouvoir choisir sa propre app ?
6. **Rester éveillé**, démarrer avec l'ordinateur et la durée proposée du prêt : faits dans les trois Stations ([droits.md](../droits.md), « Routes » ; ce qui n'a pas encore de moteur : « Pas encore là »).
7. **Transport** s'appelle « Quand une image se perd ». Plus clair, mais les habitués chercheront « Transport » : la recherche y mène.
8. **Autres plateformes.** Seuls Mac et iPhone sont dessinés. La télé demande sa propre version, à la télécommande.
9. **Connexion directe** : éteinte d'office dans la maquette, car elle montre votre adresse IP. D'accord ?
10. **Invités** : toujours par le relais, sans réglage. Et les titres : ils les voient sans pouvoir les lancer, « Aucun » d'office.
11. **Menu de session** : la maquette partage un seul choix entre tous les ordinateurs ; l'app actuelle le garde par ordinateur.
12. **Manette Auto** : DualSense dès que le pilote est là. Le conseil contre l'anti-triche (« essayez Xbox, ou branchez la vôtre sur l'ordinateur ») reste à vérifier sur de vrais jeux.
13. **« Comme la fenêtre »** en jeu : l'app demande avant chaque changement. Faut-il un « toujours » par jeu ?
