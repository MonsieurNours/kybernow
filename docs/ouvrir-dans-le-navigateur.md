# Ouvrir dans le navigateur, depuis le relais

**Plan, à relire avant de coder.** Rien n'est encore fait. Une fois le lot écrit, ce document deviendra sa description, avec sa version anglaise.

Dans « Vos ordinateurs » et dans la gestion du relais, « Ouvrir dans le navigateur » mène au client web de l'ordinateur (`/link/`), servi par sa Station, dans un nouvel onglet.

## Le principe

Ouvrir demande **deux preuves**, données à la Station, qui décide seule :

1. **un jeton du relais** : quel compte, quels droits sur cet ordinateur, maintenant ;
2. **la clé de cet ordinateur** : une passkey ajoutée sur place, vérifiée par la Station. C'est celle d'« Admin à distance » ([relais.md](relais.md), « Clé d'Admin à distance »).

Le compte seul n'ouvre rien, la clé seule non plus. Ce que cela ouvre est une **session d'écran**, jamais Admin.

## Qui ouvre quoi

| Qui | Ce que montre le relais | Ce que cela ouvre |
|---|---|---|
| Propriétaire | Ouvrir dans le navigateur | le bureau |
| Propriétaire ou Administrateur de l'équipe, compte protégé | Ouvrir dans le navigateur | le bureau |
| « Ouvrir le bureau » | Ouvrir dans le navigateur | le bureau |
| « Regarder » seul | Regarder dans le navigateur | l'écran, en spectateur, par le partage, comme dans les apps |
| « Rejoindre vos partages » seul | Rejoindre, si un partage est ouvert | une place d'invité |
| « Emprunter pour jouer » seul | Emprunter, si l'heure et l'hôte le permettent | le prêt et ses jeux, comme dans les apps |
| « Administrer » seul | Ouvrir Admin, comme aujourd'hui | pas l'écran |
| Aucun droit | « Vous n'y avez pas accès », et qui peut l'ouvrir | rien |
| Gestionnaire du relais | la même chose que son propre compte | rien de plus |
| Invité avec un code, ami d'un prêt avec un code | inchangé | inchangé |

Le droit le plus fort l'emporte. Dans la gestion, un ordinateur sur lequel ce compte n'a pas de droit n'a pas de bouton : ni nom, ni raison de plus qu'aujourd'hui.

## Les clés

- **Une clé vaut pour un compte et un usage** : « écran et Admin », ou « écran seulement ». Une clé d'écran n'ouvre jamais Admin, même avec un compte qui administre.
- **Ajout sur place seulement**, comme aujourd'hui. Admin demande en plus pour qui : vous, ou l'une des personnes déjà venues sur cet ordinateur. Pour quelqu'un qui n'est jamais venu, la clé se lie au premier compte qui l'utilise, dans les sept jours ; Admin montre lequel. Pour un autre que soi : écran seulement.
- **Clés déjà ajoutées** : elles gardent Admin. Elles ouvrent l'écran si « Admin à distance » est allumé ; sinon Admin demande d'abord de l'accepter, sur place.
- **Retirer une clé**, de partout, ferme les sessions qu'elle a ouvertes.
- Dix clés d'Admin au plus, comme aujourd'hui, et vingt clés d'écran, dont cinq par compte.
- **Pas de nouvel interrupteur** : sans clé, rien ne s'ouvre, et ajouter une clé se fait sur place. « Accès hors de chez vous » et « Accepter les comptes KyberNow » doivent être allumés. « Admin à distance » peut rester coupé.

**La clé n'est jamais retenue** : le navigateur la demande à chaque ouverture. Recharger l'onglet ne la redemande pas. Sur un ordinateur partagé, la passkey du téléphone (QR code) ne laisse rien derrière elle ; à la fin, le cookie est effacé, et aucun jeton n'est écrit dans le stockage du navigateur.

## Du relais à la session

| | Où | Ce qui se passe |
|---|---|---|
| 1 | relais, `GET /compte/ecran?id=…` | Session entière, droit sur cet ordinateur, Station connectée et capable. Sinon, une page dit pourquoi. Le relais retient l'intention : ce navigateur, cet ordinateur, deux minutes |
| 2 | Station, `/api/login/ecran/start` | Par le nom de bout en bout seulement. La Station tire un `nonce`, le met dans un cookie `__Host-`, et renvoie au relais |
| 3 | relais, `/compte/ouvrir-ecran` | L'adresse de retour doit être exactement celle de cette Station. Avec l'intention du point 1, le jeton part sans autre clic ; sinon, la page demande |
| 4 | Station, `/api/login/ecran` | Le jeton arrive dans le fragment, la page l'ôte de l'adresse et l'envoie dans le corps. La Station vérifie tout, puis demande la clé |
| 5 | Station, la clé | Défi tiré par la Station ; origine, nom, présence, signature, compteur ; la clé est bien celle de ce compte |
| 6 | Station | Si quelqu'un s'en sert : son nom, et « Ouvrir quand même ». Sinon, la session d'écran s'ouvre |
| 7 | `/link/`, onglet | Le client web, au nom du compte. Il ne reçoit que des jetons de Kyber de deux minutes |

**Le jeton** porte en plus `use: "screen"`, et ses droits **sans Administrer**. Il est signé pour cette Station, ce compte, ce navigateur (`jti` = le `nonce`, et l'identifiant de sa session au relais), sert une fois, vaut deux minutes. Le retour d'Admin refuse un jeton d'écran, et l'inverse.

**La session d'écran** est à part de celle d'Admin : son cookie, `__Host-kybernow_ecran`, `Secure`, `HttpOnly`, `SameSite=Strict`, en mémoire de la Station seulement. La garde du relais ne lui ouvre que la page, ses fichiers, ses routes (`/api/ecran/*`) et le passage vers Kyber. Tout le reste d'Admin répond `403`.

**Ce qui n'est jamais écrit** : ni jeton, ni `nonce`, ni clé dans un journal, une adresse envoyée au serveur ou un référent (`no-referrer`).

## Durées

| | |
|---|---|
| Intention au relais | 2 min |
| `nonce` de la Station | 5 min, une fois |
| Jeton d'écran | 2 min, une fois |
| Attente de la clé | 2 min |
| Jeton de Kyber | 2 min, renouvelé par le signe de vie |
| Vérification au relais pendant la session | toutes les 30 s |
| Onglet fermé ou muet | fin après 60 s |
| Session d'écran | 12 h au plus, puis la clé de nouveau |

## Ce qui coupe un accès

La Station redemande au relais, par leur connexion de contrôle, si l'accès vaut encore : toutes les 30 secondes. Le relais prévient aussi tout de suite quand quelque chose change.

| Changement | Effet |
|---|---|
| Droit retiré ou échu, équipe ou groupe quitté | la session finit |
| « Ouvrir le bureau » devient « Regarder » | la session finit ; la page propose de regarder |
| Compte suspendu ou supprimé, mot de passe changé, « Se déconnecter » du relais dans ce navigateur | la session finit |
| Clé retirée, compte bloqué dans Admin, comptes coupés, « Accès hors de chez vous » coupé, ordinateur détaché | la session finit aussitôt, sans le relais |
| Relais injoignable | l'image passe par lui : la session est déjà interrompue. Rien n'est renouvelé au-delà de 2 min |

Finir veut dire la même chose que pour les apps : Kyber ferme la session, son dernier jeton ne sert plus, les écrans et le son reviennent.

## « Ouvrir quand même »

Réservé à qui peut ouvrir le bureau, comme dans les apps, où le dernier arrivé prend la place. La Station, une fois la clé vérifiée, donne le nom et demande de confirmer : « La session de {nom} s'arrêtera tout de suite. »

Un **prêt en cours** ne se coupe pas d'ici : « Prêté jusqu'à 18 h ». « Regarder » ne coupe jamais personne.

## Ce que voit le relais

- **Comme aujourd'hui pour les apps** : quel compte ouvre quel ordinateur, quand, d'où, quel volume.
- **En plus** : si l'ordinateur peut s'ouvrir ainsi, et s'il est libre, occupé ou prêté, depuis quand et jusqu'à quand. En mémoire, tant que la Station est connectée ; montré seulement à qui a un droit dessus.
- **Jamais** : l'image, les touches, la clé, ni **qui** s'en sert. Les maquettes écrivent « Nadia s'en sert depuis 12 min » sur le relais : je propose « Occupé depuis 12 min » là, et le nom sur la page de la Station.
- Journal du compte et de l'équipe : « Écran ouvert », sans adresse au-delà de sept jours. Fil d'Admin : qui, et « par le navigateur ». E-mail « Un nouvel appareil ouvre… » au premier passage d'un navigateur, comme pour une app.

## La page de la Station

Elle vit sur `https://<id>.station.<relais>`, avec le certificat de la Station : une autre origine que le relais, mais le même site au sens des cookies. Donc :

- les écritures et les WebSockets demandent `Origin` exactement égale à la sienne, et `Sec-Fetch-Site: same-origin` quand le navigateur le dit ;
- aucun cookie sans `__Host-` n'est lu par cette voie ;
- politique de contenu sur toute la page, `frame-ancestors 'none'` : elle ne s'affiche dans aucun cadre. `/link/` n'en a pas aujourd'hui, les invités en profiteront ;
- ouverte avec `noopener` ; ni le relais ni elle ne se tiennent l'un l'autre.

Le chiffrement de bout en bout, le certificat de la Station et sa surveillance ne changent pas. Le chemin déchiffré par le relais (`<id>.<relais>`) ne sert **jamais** à ces ouvertures.

## Trop d'essais

- Relais : 10 ouvertures en 15 minutes par compte et par réseau.
- Station : une ouverture accepte cinq essais de clé ; 10 échecs en 10 minutes bloquent l'adresse, 30 le compte, 10 minutes. Trois ouvertures en attente par compte, 16 en tout. Le propriétaire bloqué ailleurs garde ses apps et son réseau.

## Quand ça ne marche pas

Un bouton n'est jamais mort : le relais dit pourquoi, à sa place.

| Situation | Ce que dit la page |
|---|---|
| Éteint ou en veille | Hors ligne. « Réveiller » viendra avec sa fonction |
| Station d'avant | Mettez la Station à jour pour l'ouvrir ici. Aucun départ |
| Pas de certificat encore | Il se prépare, réessayez dans un moment |
| Aucune clé pour ce compte | Ajoutez une clé sur place, dans Admin ; en attendant, ouvrez-le avec KyberNow Link |
| « Accès hors de chez vous » coupé, ou comptes coupés | À allumer dans Admin, sur l'ordinateur |
| Relais sans certificat de bout en bout (autre port que le 443, passage coupé) | Ce relais ne le permet pas ; ouvrez-le avec KyberNow Link |
| Clé refusée, trop tard, trop d'essais | Dit sur la page de la Station, avec « Recommencer » |
| La Station disparaît en route | La page du relais, « Hors ligne », avec « Réessayer » |
| Navigateur sans passkey, ou qui ne lit pas l'image | Dit avant de couper qui que ce soit |

## Compatibilité

| Station | Relais | |
|---|---|---|
| 0.13.5 | nouveau | aucun bouton : « Mettez la Station à jour ». Aucun nouveau jeton ne lui est envoyé |
| nouvelle | 0.13.5 | rien ne se montre ; le départ répond que ce relais ne le permet pas |
| nouvelle | nouveau | ce plan |

La Station annonce la capacité dans sa connexion de contrôle ; les champs et messages neufs sont ignorés par les versions d'avant. Admin à distance, les invités, les prêts et les apps ne changent pas. Relais : une migration qui ajoute seulement. Station : les clés d'écran seulement vont dans un fichier à part, pour qu'une version d'avant n'en fasse jamais des clés d'Admin ; les clés d'Admin gagnent leur compte, un champ qu'elle ignore.

## Découpage

Trois PR, rien de visible avant la dernière :

1. **Station et tunnel** : clés par compte, départ, retour, session d'écran, garde, coupures, messages de contrôle.
2. **Relais** : états, pages, jeton d'écran, vérification pendant la session. Le bouton reste caché.
3. **Client web, puis le bouton** : `/link/` au nom d'un compte, « Ouvrir quand même », politique de contenu, documentation FR et EN.

## Essais

- **Table des droits** : chaque ligne de « Qui ouvre quoi », croisée avec chaque route de la Station, avec et sans clé, avec la clé d'un autre compte, avec une clé d'écran pour Admin.
- **Jeton** : autre Station, autre navigateur, autre usage, rejoué, échu, sans `use`.
- **Coupures** : chaque ligne du tableau, pendant une session, avec et sans l'avis du relais, délai mesuré.
- **Page** : cadre, origine sœur, WebSocket d'une autre origine, cookies, rien dans le stockage ni les journaux (les fichiers sont relus par l'essai).
- **Pannes** : chaque ligne du tableau, dans un vrai Chrome, avec un relais local, une fausse Station puis la vraie Admin.
- **Compatibilité** : Station et relais 0.13.5 réels, dans les deux sens.
- **Banc** : les écrans déjà dessinés de « Vos ordinateurs », de la gestion et du client web.
- À la main avant la sortie : téléphone comme clé d'un ordinateur partagé, Safari, Firefox, une vraie image.

## À trancher

1. **Le nom de qui s'en sert**, sur le relais : « Occupé » (proposé), ou le nom comme sur la maquette, que le relais apprendrait alors ?
2. **Une clé par personne, ajoutée sur place** : un membre d'équipe loin de l'ordinateur doit venir une fois, ou garder l'app. D'accord ?
3. **La même clé pour « Regarder », « Rejoindre » et « Emprunter »** (proposé : oui, une seule règle), alors que les apps ne la demandent pas ?
4. **Ne jamais retenir la clé** (proposé), ou offrir « Ne plus demander ici pendant 12 h » ?
