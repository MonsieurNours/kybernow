# Ouvrir dans le navigateur, depuis le relais

[English](ouvrir-dans-le-navigateur.en.md) · Français

Dans « Vos ordinateurs » et dans la gestion du relais, « Ouvrir dans le navigateur » mène au client web de l'ordinateur (`/link/`), servi par sa Station, dans un nouvel onglet.

## Le principe

Ouvrir demande **deux preuves**, données à la Station, qui décide seule :

1. **un jeton d'écran** du relais : quel compte, quels droits sur cet ordinateur, maintenant ;
2. **la clé de cette personne pour cet ordinateur** : une passkey ajoutée depuis Admin sur place, vérifiée par la Station.

Le compte seul n'ouvre rien, la clé seule non plus. Ce que cela ouvre est une **session d'écran**, jamais Admin.

## Qui ouvre quoi

| Qui | Ce que montre le relais | Ce que cela ouvre |
|---|---|---|
| Propriétaire | Ouvrir dans le navigateur | le bureau |
| Propriétaire ou Administrateur de l'équipe, double authentification faite dans cette session | Ouvrir dans le navigateur | le bureau |
| « Ouvrir le bureau » | Ouvrir dans le navigateur | le bureau |
| « Regarder » seul | Regarder dans le navigateur | l'écran, en spectateur, par le partage, comme dans les apps |
| « Rejoindre vos partages » seul | Rejoindre dans le navigateur | une place d'invité ; sans partage ouvert, la page l'attend |
| « Emprunter pour jouer » seul | ce qui existe aujourd'hui | reporté à plus tard |
| « Administrer » seul | Ouvrir Admin, comme aujourd'hui | pas l'écran |
| Aucun droit | « Vous n'y avez pas accès », et qui peut l'ouvrir | rien |
| Gestion du relais, avec un compte | la même chose que ce compte | rien de plus |
| Gestion du relais, avec le mot de passe du gestionnaire | aucun bouton | rien : il n'y a pas de compte |
| Relais sans comptes | aucun bouton | rien : les codes de partage et de prêt suffisent |
| Invité avec un code, ami d'un prêt | inchangé | inchangé |

Le droit le plus fort l'emporte. Dans la gestion, un ordinateur sur lequel ce compte n'a pas de droit n'a pas de bouton, ni aucune information de plus qu'aujourd'hui.

**Nouvel appareil : à venir.** La phrase qui dit ce que la clé protège s'écrira avec cette décision.

## Les clés

- **Une clé par personne** : liée à un compte dès l'ajout. Elle ne vaut pour aucun autre.
- **Un usage** : « écran seulement », ou « Admin et écran ». Une clé d'écran n'ouvre jamais Admin, même avec un compte qui administre. La même clé sert pour ouvrir, regarder et rejoindre.
- **L'ajouter** : dans Admin ouvert sur place, pour vous ou pour toute personne qui a un droit sur cet ordinateur, même si elle n'y est jamais venue : Admin en demande la liste au relais. Admin redemande son mot de passe, et refuse tant que quelqu'un tient le clavier à distance (la règle de l'icône, [droits.md](droits.md)).
- **Le lien d'ajout** (ou son QR code) sert une fois et vaut 10 minutes. Il s'ouvre **de partout** pendant ce temps, pour que la personne l'ouvre sur son téléphone. Une clé ajoutée ne sert donc à rien tant que l'hôte ne l'a pas **confirmée** dans Admin, sur place, où il voit pour qui elle est, l'appareil et l'heure. Un code court, tiré par la Station, s'affiche sur l'appareil qui vient de l'ajouter et dans Admin : l'hôte confirme la bonne. Jamais confirmée, elle est oubliée après 24 heures. Un ajout ne remplace jamais une clé déjà connue.
- **Clés déjà ajoutées** : elles gardent Admin comme aujourd'hui. Pour l'écran, chacune se lie d'abord à un compte, sur place.
- **Où elles sont gardées** : les clés d'écran, celles à confirmer et le lien entre une clé et un compte ont leur propre fichier, `relay/screen.json`. Le fichier des clés d'Admin ne change pas de forme. Un lien qui manque se confirme de nouveau sur place : dans le doute, la clé n'ouvre pas l'écran. Détacher l'ordinateur retire les clés d'écran, et rend celles d'Admin, liées à un compte ou non, inutilisables jusqu'à un nouveau lien, sur place.
- **Sur le téléphone** : un identifiant par compte et par usage pour l'écran, à part de celui d'Admin. Deux personnes, ou deux usages, ne se remplacent jamais l'un l'autre. Admin garde l'identifiant de la Station, le même qu'avant, pour que ses clés servent encore après un retour à la version d'avant ; un téléphone qui en a déjà une le dit au lieu de la remplacer.
- **Retirer une clé**, de partout, ferme les sessions qu'elle a ouvertes.
- Dix clés d'Admin au plus, comme aujourd'hui ; vingt clés d'écran, dont cinq par compte.
- **Pas de nouvel interrupteur** : sans clé, rien ne s'ouvre. « Accès hors de chez vous » et « Accepter les comptes KyberNow » doivent être allumés. « Admin à distance » peut rester coupé.

**La clé n'est jamais retenue** : le navigateur la demande à chaque ouverture, et de nouveau après 30 minutes sans rien toucher. Recharger l'onglet ne la redemande pas. Sur un ordinateur partagé, la passkey du téléphone (QR code) ne laisse rien derrière elle.

## Du relais à la session

| | Où | Ce qui se passe |
|---|---|---|
| 1 | relais, `POST /compte/ecran` | Un formulaire, avec son jeton. Session entière, droit sur cet ordinateur, Station connectée et capable. Sinon, une page dit pourquoi |
| 2 | relais, page intermédiaire | Elle mène à la Station, comme pour « Ouvrir Admin » : le navigateur quitte le relais par une navigation à part, et la politique de contenu du relais ne s'élargit pas |
| 3 | Station, `/api/login/ecran/start` | Par le nom de bout en bout seulement. La Station donne au navigateur un `nonce` signé, dans un cookie, et renvoie au relais |
| 4 | relais, `/compte/ouvrir-ecran` | L'adresse de retour doit être exactement celle de cette Station (`<id>.<tls_zone>`). Le relais n'y va que si ce navigateur vient de l'étape 1 ; sinon il demande |
| 5 | Station, `/api/login/ecran` | Le jeton arrive dans le fragment ; la page l'ôte de l'adresse et l'envoie dans le corps. La Station vérifie tout, puis demande la clé |
| 6 | Station, la clé | Défi tiré par la Station ; origine, nom, présence, signature, compteur ; la clé est celle de ce compte, confirmée, et pour cet usage |
| 7 | Station | La session d'écran s'ouvre. La session d'Admin de ce navigateur, s'il en avait une, se ferme, et l'inverse |
| 8 | `/link/`, onglet | Le client web, au nom du compte. Si quelqu'un s'en sert : son nom, et « Ouvrir quand même ». Pour ouvrir et prolonger, la Station présente elle-même à Kyber le jeton du moment, de deux minutes : ce que la page envoie n'y arrive pas |

**Le jeton d'écran** est un autre jeton que celui des apps et d'Admin : il a sa propre signature. Aucune autre route, d'aucune version de la Station, ne sait le lire, et la route de l'écran ne lit que lui. Il porte la Station, le compte, le navigateur, les droits d'écran seulement (ouvrir, regarder, rejoindre), son but (« ouvrir » ou « continuer ») et le `nonce`. Il sert une fois et vaut deux minutes.

**Le `nonce`** n'occupe aucune place dans la Station : le cookie porte sa valeur, son échéance et la signature de la Station, qui les vérifie au retour. Un départ sans suite ne laisse rien. Le jeton, lui, ne sert qu'une fois : la Station retient ceux qu'elle a acceptés jusqu'à leur échéance.

**Le navigateur** a un identifiant à lui, tiré par le relais dans un cookie `__Host-`, et différent pour chaque compte qui s'en sert. C'est lui qu'Admin montre et que l'hôte bloque : bloquer un navigateur ne bloque ni les autres ni les apps. De la même liste, l'hôte bloque aussi le compte entier, même venu seulement par un navigateur. Il désigne, il ne prouve rien ; effacé, c'est un nouveau navigateur.

**La session d'écran** a son cookie, `__Host-kybernow_ecran` : `Secure`, `HttpOnly`, `SameSite=Strict`, en mémoire de la Station seulement. Ses routes ne lisent que ce cookie. La garde du relais ne lui ouvre que la page, ses fichiers, `/api/ecran/*` et le passage vers Kyber. Tout le reste d'Admin répond `403`.

**Ce qui n'est jamais écrit** : ni jeton, ni clé, ni cookie dans un journal, dans une adresse envoyée à un serveur ou dans un référent (`no-referrer`). Le `nonce`, lui, passe par l'adresse du relais : il désigne ce départ, et ne sert à rien sans le cookie signé de ce navigateur. Le client web, dans ce mode, ne lit ni n'écrit rien dans le stockage du navigateur.

## Durées

| | |
|---|---|
| `nonce` de la Station | 5 min, une fois |
| Jeton d'écran | 2 min, une fois |
| Attente de la clé | 2 min |
| Jeton de Kyber | 2 min, renouvelé par le signe de vie |
| Vérification au relais pendant la session | toutes les 30 s ; sans réponse pendant 2 min, la session finit |
| Onglet fermé ou muet | fin après 60 s |
| Sans rien toucher | 30 min, puis la clé de nouveau. Seul un geste dans la page repousse la fin : ouvrir, regarder ou recharger n'en est pas un |
| Session d'écran | 8 h au plus, puis la clé de nouveau |

## Ce qui coupe un accès

La Station redemande au relais, par leur connexion de contrôle, un jeton « continuer » pour chaque session : toutes les 30 secondes, en une seule demande, avec sa propre limite, à part de celle du rattachement. Le relais prévient aussi, en une seconde, quand la réponse d'une session en cours ne serait plus la même, quelle qu'en soit la cause, une commande sur le serveur comprise. Une échéance, elle, n'écrit rien : elle est dans le jeton, et la Station coupe à l'heure, d'elle-même. L'heure est comptée depuis l'émission du jeton : une horloge décalée n'y change rien.

**Ce que le relais garde** : chaque ouverture (l'ordinateur, le compte, le navigateur, la session web qui l'a demandée), pour qu'un redémarrage ne finisse aucune session. Une ouverture sans suite s'efface après 15 minutes, une session après 9 heures. Si la base ne répond pas, le relais donne une erreur, jamais « rien » : « rien » finit la session.

| Changement | Effet |
|---|---|
| Droit retiré, équipe ou groupe quitté | la session finit, en une seconde environ |
| Droit arrivé à échéance | la session finit à l'heure |
| « Ouvrir le bureau » devient « Regarder » | la session finit ; la page propose de regarder |
| Compte suspendu ou supprimé, mot de passe changé | la session finit |
| Session du relais qui a ouvert l'écran fermée, échue ou remplacée par une reconnexion, SSO compris | la session finit ; la page dit de se reconnecter puis de rouvrir, jamais « vous n'avez plus accès » |
| Clé retirée, navigateur ou compte bloqué dans Admin, comptes coupés, « Accès hors de chez vous » coupé, ordinateur détaché | la session finit aussitôt, sans le relais |
| Certificat inconnu dans les journaux publics, ou relais qui ne fait plus passer le TLS | tous les écrans finissent et l'ouverture est **suspendue**, même si « Admin à distance » est coupé. Elle reprend sur place, dans Admin, à part d'« Admin à distance ». Admin montre les numéros des certificats inconnus, et la reprise n'accepte que ceux-là : un autre trouvé entre-temps, et rien ne reprend |

**Finir, c'est couper** :

- chaque bureau ouvert a son propre nom chez Kyber : le couper ne touche ni l'app, ni un autre navigateur du même compte ;
- rendre le bureau coupe aussi, même si la session d'écran reste : ses connexions se ferment, son nom ne sert plus, le suivant en a un neuf. De même quand le droit change, quand la page passe à une place dans un partage, et quand Admin demande la fin sans que la page réponde en 10 secondes ;
- la Station ferme elle-même les connexions de la page, sans attendre Kyber ;
- Kyber ferme la session et refuse son dernier jeton jusqu'à son échéance ; s'il ne répond pas, la Station recommence jusqu'à ce que ce soit fait ;
- une place de spectateur ou d'invité est rendue ; les écrans et le son reviennent.

## « Ouvrir quand même »

Réservé à qui peut ouvrir le bureau, comme dans les apps, où le dernier arrivé prend la place. Après la clé, la Station donne le nom et demande de confirmer : « La session de {nom} s'arrêtera tout de suite. » L'accord vaut pour **cette** session : si quelqu'un d'autre a pris la place entre-temps, la page le dit et redemande.

Un **prêt en cours** ne se coupe pas d'ici : « Prêté jusqu'à 18 h ». « Regarder » et « Rejoindre » ne coupent jamais personne.

## Ce que voit le relais

- **Comme aujourd'hui pour les apps** : quel compte ouvre quel ordinateur, quand, d'où, quel volume.
- **En plus** : si l'ordinateur peut s'ouvrir ainsi, et s'il est libre, occupé ou prêté, depuis quand et jusqu'à quand. En mémoire, tant que la Station est connectée ; montré seulement à qui a un droit dessus. Il dit « **Occupé** » : le nom ne se lit qu'après la clé, sur la page de la Station.
- **Jamais** : l'image, les touches, la clé, ni qui s'en sert.
- Journal du compte et de l'équipe : « Écran ouvert », sans adresse au-delà de sept jours. Fil d'Admin : qui, et « par le navigateur ».

## La page de la Station

Elle vit sur `https://<id>.<tls_zone>`, avec le certificat de la Station : une autre origine que le relais. La zone peut être sous le domaine du relais, ou sur un autre domaine : rien ici ne dépend de l'un ou de l'autre.

- Le cookie du `nonce` est `SameSite=Lax` : le retour du relais est une navigation. Celui de la session est `Strict`, posé par un appel de la page elle-même.
- Les écritures et les WebSockets demandent `Origin` exactement égale à la sienne, et `Sec-Fetch-Site: same-origin` quand le navigateur le dit.
- Politique de contenu sur `/link/`, relevée sur le vrai moteur avant d'être imposée : scripts de la page et WebAssembly, `Worker` du signe de vie (`blob:`), images et sons de la page, connexions vers elle seule, aucun style en ligne. `frame-ancestors 'none'`. Les invités en profitent aussi.
- Ouverte avec `noopener`.

Le chiffrement de bout en bout et le certificat de la Station ne changent pas. Le chemin déchiffré par le relais (`<id>.<relais>`) ne sert **jamais** à ces ouvertures.

**Le certificat** est demandé dès que quelqu'un ajoute une clé d'écran, puis tant qu'il y en a une, même avec « Admin à distance » coupé. Un certificat encore bon est toujours repris ; une demande refusée attend, comme aujourd'hui, avant la suivante. Ajouter ou retirer des clés ne relance rien, et un même nom n'a pas plus de trois certificats en sept jours, pour rester dans les limites de l'autorité.

## Trop d'essais

- Relais : 10 ouvertures en 15 minutes par compte et par réseau : le même compte, depuis un autre réseau, ouvre toujours. La page dit quand réessayer. Partir sans que l'écran s'ouvre ne compte pas.
- Station : une ouverture accepte cinq essais de clé ; 10 échecs en 10 minutes bloquent **l'adresse**, 10 minutes, pour l'écran seulement. **Jamais le compte** : ses autres navigateurs, ses apps et son réseau restent ouverts. Trois ouvertures en attente par compte et 16 en tout ; la plus ancienne laisse sa place.
- Un jeton refusé pour son heure ne compte pas comme un essai.

## Dans la page

- Avec « Ouvrir le bureau », l'ordinateur s'ouvre dès la clé donnée. Avec « Regarder » seul, l'écran se montre. Partir ramène à une petite page : l'état de l'ordinateur, « Ouvrir l'ordinateur », « Regarder » ou « Rejoindre », et « Quitter », qui finit la session.
- Elle donne signe à la Station même hors de l'image, avec depuis quand la personne n'a rien touché. Deux minutes avant que la clé soit redemandée, elle prévient sur l'image.
- Une session finie dit pourquoi, avec « Utiliser ma clé » quand une clé suffit, et « Vos ordinateurs ».
- Les réglages valent jusqu'à la fermeture de l'onglet. Ceux de la Station n'y sont pas, ni l'enregistrement, le partage et le prêt, qui restent à l'hôte.

## Quand ça ne marche pas

Un bouton n'est jamais mort : la page de l'ordinateur, chez le relais, dit pourquoi à sa place, à qui a un droit d'écran. La liste « Vos ordinateurs » mène à cette page.

| Situation | Ce que dit la page |
|---|---|
| Éteint ou en veille | Hors ligne. « Réveiller » viendra avec sa fonction |
| Station d'avant | Mettez la Station à jour pour l'ouvrir ici. Aucun départ |
| Pas de certificat encore | Il se prépare, réessayez dans un moment |
| Aucune clé pour ce compte, ou pas encore confirmée | Ajoutez ou confirmez une clé sur place, dans Admin ; en attendant, ouvrez-le avec KyberNow Link |
| « Accès hors de chez vous » coupé, ou comptes coupés | À allumer dans Admin, sur l'ordinateur |
| Suspendu | À vérifier dans Admin, sur l'ordinateur |
| Relais sans passage de bout en bout (autre port que le 443, passage coupé) | Ce relais ne le permet pas ; ouvrez-le avec KyberNow Link |
| Horloge de l'ordinateur décalée de plus de 60 s | Mettez son heure à jour. Dit aussi dans le fil d'Admin, comme pour les apps |
| Clé refusée, trop tard, trop d'essais | Dit sur la page de la Station, avec « Recommencer » |
| La Station disparaît en route | La page du relais, « Hors ligne », avec « Réessayer » |
| Navigateur sans passkey, ou qui ne lit pas l'image | Dit avant de couper qui que ce soit |

## Compatibilité

| Station | Relais | |
|---|---|---|
| 0.13.5 | nouveau | aucun bouton : « Mettez la Station à jour ». Rien ne lui est envoyé |
| nouvelle | 0.13.5 | rien ne se montre ; le départ répond que ce relais ne le permet pas |
| nouvelle | nouveau | ce document |

La Station annonce la capacité dans sa connexion de contrôle ; les champs et messages neufs sont ignorés par les versions d'avant. Les invités, les prêts et les apps ne changent pas. Une app garde les droits de son compte à l'icône près de l'horloge : ouvrir un navigateur ne les réduit pas. Relais : des tables ajoutées, sans changer la version de la base, pour qu'un relais plus ancien la rouvre.

**La liste des personnes, dans Admin.** Pour ajouter une clé, Admin, sur place seulement, demande au relais qui a un droit d'écran sur cet ordinateur : ni « Emprunter » seul, ni « Administrer » seul. La liste ne nomme que des personnes que son propriétaire connaît déjà : celles à qui l'accès est donné en propre, et les membres des équipes et familles dont il est. Un accès donné à une autre équipe ne dit pas qui en fait partie : Admin dit seulement que d'autres personnes y ont accès. Un compte sans nom y est « Sans nom », jamais son adresse. Un relais 0.13.5 ne connaît pas cette demande et n'y répond pas : après 5 secondes au plus, Admin propose le propriétaire et les personnes déjà venues sur cet ordinateur. Une personne jamais venue n'y est pas, et ne peut pas recevoir de clé avant la mise à jour du relais, ou sa première venue. De même si le relais est injoignable. Admin dit que la liste peut être incomplète. Rien n'est ouvert à personne : la liste sert à choisir, et la clé se confirme toujours sur place.

## Dans le code

- **Station** (`server/admin/src/screen.rs`, `screen_keys.rs`, `remote_keys.rs`) : jeton d'écran, clés, départ, retour, session, garde, coupures, certificat, suspension.
- **Relais** (`server/relay/src/accounts/screens.rs`, `accounts/web/screen_pages.rs`) : états, pages, identifiant du navigateur, jeton d'écran, vérification pendant la session. Le bouton est dans « Vos ordinateurs », sur la page de l'ordinateur, dans les équipes, et dans la gestion, où il passe par une page du compte (`GET /compte/ecran`).
- **Client web** (`server/web/src/link/screen.svelte.ts`, `FromRelay.svelte`, `lib/kept.ts`) : l'adresse `/link/?ecran` dit à la page de ne rien garder, avant qu'elle lise quoi que ce soit. La Station y mène, et y renvoie un navigateur qui ouvrirait `/link/` avec une session d'écran. Pendant dix minutes après la fin, elle lui sert encore la page, pour dire pourquoi la session est finie ; rien d'autre.
- **Admin** (`server/web/src/admin/Keys.svelte`) : pour qui est une clé et ce qu'elle ouvre, celles à confirmer, les navigateurs et leur blocage.

## Essais

- **Toutes les routes** de la Station, une par une, avec un jeton d'écran, avec une session d'écran, puis avec les deux et une session d'Admin : seules celles décrites ici répondent.
- **Table des droits** : chaque ligne de « Qui ouvre quoi », avec et sans clé, avec la clé d'un autre compte, une clé pas confirmée, une clé d'écran pour Admin, une clé d'Admin pas liée.
- **Jeton** : autre Station, autre navigateur, autre but, rejoué, échu, horloge décalée ; jeton d'app ou d'Admin présenté à l'écran.
- **Clés** : deux comptes et deux usages sur le même téléphone ; fichier relu par la version d'avant, puis par la nouvelle.
- **Coupures** : chaque ligne du tableau, pendant une session, avec et sans l'avis du relais, Kyber muet compris ; l'app du même compte reste ouverte ; délai mesuré.
- **« Ouvrir quand même »** : l'occupant change entre la question et l'accord.
- **Page** : cadre, autre origine, zone sous le domaine du relais et sur un autre, cookies, rien dans le stockage ni les journaux (les fichiers sont relus par l'essai).
- **Pannes** : chaque ligne du tableau, dans un vrai Chrome, avec un relais local, une fausse Station puis la vraie Admin.
- **Un vrai Kyber** : ouvrir, prolonger, rendre le bureau, rouvrir (`avec_un_vrai_kyber`, lancé à la main).
- **Compatibilité** : Station et relais 0.13.5 réels, dans les deux sens.
- **Banc** : les écrans déjà dessinés de « Vos ordinateurs », de la gestion et du client web.
- À la main avant la sortie : téléphone comme clé d'un ordinateur partagé, Safari, Firefox, une vraie image.

## Les corrections des deux relectures, une par une

| | Ce que l'on garantit | Où |
|---|---|---|
| 1 | Le jeton d'écran n'a aucun droit utilisable ailleurs ; seule `/api/login/ecran` le lit. Essai sur toutes les routes | Du relais à la session ; Essais |
| 2 | Ajouter une clé redemande le mot de passe d'Admin, et se refuse tant que quelqu'un tient le clavier à distance | Les clés |
| 3 | L'alerte de certificat coupe et suspend aussi l'écran, avec sa propre reprise sur place, même si « Admin à distance » est coupé | Ce qui coupe un accès |
| 4 | Admin et l'écran sont sur la même origine : les routes d'écran ne lisent que leur cookie, et ouvrir l'écran ferme la session d'Admin de ce navigateur | Du relais à la session, étape 7 |
| 5 | Un nom chez Kyber par session d'écran, connexions fermées par la Station sans attendre Kyber, coupure retentée. Se déconnecter d'un navigateur ne coupe pas l'app | Ce qui coupe un accès |
| 6 | Un identifiant de passkey par compte et par usage ; Admin garde le sien, commun, pour rester lisible par la version d'avant | Les clés |
| 7 | Le certificat est demandé aussi pour une clé d'écran, dans les limites de l'autorité | La page de la Station |
| 8 | Le lien entre une clé déjà ajoutée et un compte est dans un fichier à part ; s'il manque, il se confirme de nouveau sur place | Les clés |
| 9 | Jamais de blocage par compte ; le `nonce` est signé dans le cookie, la Station n'en garde aucun | Trop d'essais ; Du relais à la session |
| 10 | La clé est redemandée après 30 minutes sans rien toucher, 8 heures au plus | Durées |
| 11 | Le départ est un formulaire avec son jeton, puis une page intermédiaire mène à la Station | Du relais à la session, étapes 1 et 2 |
| 12 | « Ouvrir quand même » vaut pour la session montrée, et se redemande si l'occupant a changé | « Ouvrir quand même » |
| 13 | Une horloge décalée de plus de 60 secondes se dit et ne compte pas comme un essai ; un navigateur ne réduit pas les droits de l'app à l'icône ; le `nonce` passe par l'adresse du relais et ne sert à rien sans son cookie | Trop d'essais ; Compatibilité ; Du relais à la session |

Et les dix points d'avant : certificat (7), identifiant de passkey (6), jeton refusé ailleurs (1) ; politique de contenu de `/link/` et stockage du navigateur (La page de la Station, Du relais à la session) ; session SSO fermée, donc écran fini, et limite de messages à part (Ce qui coupe un accès) ; cookie du `nonce` quand la zone est un autre domaine (La page de la Station) ; relais sans comptes et gestion par mot de passe (Qui ouvre quoi) ; identifiant du navigateur (Du relais à la session).
