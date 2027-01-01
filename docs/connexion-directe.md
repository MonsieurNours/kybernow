# Connexion directe hors de chez soi

[English](connexion-directe.en.md) · Français

**Écrit** (29/12/2026) : le relais, la Station et le tunnel (`server/relay/tunnel/src/direct`), le cœur (`apps/core/src/direct.rs`) et Admin. Les apps ont leurs ponts ; leur interrupteur vient ensuite, Link pour Mac d'abord. **Essayé** dans des réseaux Linux simulés, avec le vrai transport de Kyber ([Mesuré le 29/12/2026](#mesuré-le-29122026)). **Pas encore essayé** avec une vraie Station, de vraies box ni un réseau mobile : tant que ce n'est pas fait, le réglage reste éteint d'office.

Hors du réseau de l'ordinateur, l'image passe par le relais ([relais.md](relais.md)). La connexion directe la fait passer d'un appareil à l'autre quand leurs réseaux le permettent. Le relais reste là, prêt à reprendre.

**La règle qui prime : jamais une session moins fluide qu'avec le relais seul. Dans le doute, on reste sur le relais.**

## Ce que vit la personne

- La session s'ouvre par le relais, comme aujourd'hui, sans rien attendre de plus.
- Pendant ce temps, les deux appareils se cherchent. Dès que le chemin direct est mesuré meilleur, l'image y passe, sans image perdue. Un avis le dit une fois : « Connexion directe : l'image arrive {n} ms plus tôt. »
- Si ce chemin faiblit ou tombe, le relais reprend. S'il est impossible, rien ne se passe et la session reste sur le relais.
- Le chemin se lit sous le nom de l'ordinateur et dans les statistiques.

## Décidé

- **Éteinte d'office des deux côtés** : dans Link et dans Admin. Un appareil de confiance allume les deux d'un seul geste depuis Link, avec une seule phrase, qui dit que l'adresse IP de l'appareil **et** celle de l'ordinateur deviennent visibles l'une pour l'autre.
- **Toujours par le relais** : un partage, « Regarder », l'ami d'un prêt, un navigateur.
- **Y ont droit**, si Admin l'autorise : un appareil ajouté, y compris par une invitation, et les parties PlayStation jointes par la Station.
- **Aucun port ouvert sur la box** (ni UPnP, ni NAT-PMP), **aucun service extérieur**, aucun port de plus au relais.
- **Kyber n'est pas modifié.**
- **PyroWave reste sur le relais** dans la 0.90 : ses débits ne laissent aucune marge. Choisi en session, il fait revenir au relais.
- **Pas d'image envoyée en double**, donc un court arrêt quand le chemin meurt d'un coup.

## Le principe : le tunnel change de chemin, Kyber ne voit rien

Kyber parle déjà à un tunnel. Côté app, à une adresse de la boucle locale ; côté Station, à un socket tenu par Admin. Seul ce qui relie ces deux bouts change :

```
kyclient ─ boucle locale ─ tunnel de l'app ─┬─ relais ─┬─ agent d'Admin ─ Kyber
                                            └─ direct ─┘
```

Un nouveau canal, `kn-direct/1`, relie les deux bouts du tunnel. C'est du QUIC. Ses datagrammes ressemblent à ceux de `kn-media/1`, avec deux champs de plus : `[flux][époque][numéro][paquet]`. L'époque sert à remettre les paquets dans l'ordre au passage, le numéro à compter les pertes. Les deux chemins mènent au même socket vers Kyber.

### Pourquoi pas la migration de QUIC dans Kyber

QUIC sait changer d'adresse en cours de route, et Kyber 0.30 le permet (quinn 0.11.9, réglage d'origine). Mais il n'a qu'un chemin à la fois : au changement d'adresse, il oublie son aller-retour, sa fenêtre d'envoi et sa taille de paquet, et repart prudemment, en pleine image (48 à 87 ms d'arrêt dans un premier essai). Il faudrait aussi modifier Kyber dans toutes les apps.

## Se trouver

1. **L'accord d'abord.** Admin autorise, l'app est allumée : avant cela, aucun des deux ne donne ni ne cherche une adresse.
2. **L'adresse vue de l'extérieur.** L'app et la Station ont déjà chacune un socket UDP ouvert vers le relais. Le relais leur dit l'adresse et le port qu'il voit (`observed`), et le redit s'ils changent. Le canal direct se sert du **même socket** : l'ouverture dans la box existe déjà.
3. **IPv6.** Un second socket, avec l'adresse **temporaire** de l'appareil. Si le système n'en a pas, ou si elle est celle d'un VPN : pas d'IPv6.
4. **L'échange.** L'app donne ses adresses à Admin (`POST /api/stream/direct`) par `admin_tls` : chiffré de bout en bout, certificat d'Admin épinglé, compte vérifié. Admin répond avec les siennes et un secret pour cette recherche. Le relais transporte cet échange sans pouvoir le lire ni le changer.
5. **Les sondes.** Les deux bouts s'envoient de petits paquets signés, en même temps : chacun ouvre ainsi sa box à l'autre. Une sonde bien signée venue d'un port inattendu donne une adresse de plus à essayer, si elle passe le même filtre.
6. **Le canal.** Une adresse qui a répondu à un défi reçoit `kn-direct/1`. La Station y présente son identité de toujours, dont l'app vérifie qu'elle redonne l'identifiant de 26 signes qu'elle a gardé ; l'app prouve qu'elle tient le secret, pour cette connexion TLS seulement.

### Bornes, tenues par la Station

| Quoi | Au plus |
|---|---|
| Adresses par côté, apprises comprises | 8 |
| Sondes vers une adresse qui ne répond pas | 5, de plus en plus espacées, puis abandonnée |
| Recherches en même temps | une par Station |
| Entre deux recherches | 30 secondes |
| Recherches par heure | 20, dont 10 par compte et 6 par appareil |
| Durée d'une recherche | 3 secondes |

Une adresse IPv4 demandée doit être celle que le relais voit pour cette app. L'app, elle, réessaie après 30 secondes, 2 minutes, puis toutes les 10 minutes, et dès que son réseau change, dans ces bornes.

### Quels réseaux

| Réseaux | Direct ? |
|---|---|
| IPv6 des deux côtés | oui, si les deux box laissent entrer la réponse à un paquet sorti |
| Box ordinaires en IPv4 | oui |
| Double NAT (box derrière une box, opérateur) | oui, si chaque étage garde le même port pour toutes les destinations |
| NAT de téléphone, un port par destination | en IPv6 souvent ; en IPv4, seulement si l'autre box accepte un port inattendu |
| Deux NAT à un port par destination | non : relais |
| UDP bloqué (entreprise, hôtel) | non : relais, en TCP au besoin |

Pas de devinette de ports : c'est lent, peu sûr, et cela ressemble à un balayage. Le banc comptera la part de réussites par type de réseau ; ce document n'annonce pas de chiffre avant.

## Ce que Kyber supporte mal : les pertes et les réseaux trop petits

C'est ce qui décide des règles de bascule. Quand un paquet se perd, Kyber ralentit (contrôle de congestion Cubic). L'image attend alors dans sa file d'envoi, qui tient 8 Mio, soit plus de 3 secondes à 20 Mbit/s. **Le symptôme est du retard : 4 à 7 secondes au pire, son compris**, dès 0,05 % de pertes à 48 ms d'aller-retour. Un réseau plus petit que l'image fait de même. **Cela arrive aussi par le relais seul.**

Mesuré en simulation le 29 décembre 2026, avec les versions de quinn de Kyber, la réparation d'image et le débit automatique. Le correctif est à part, dans la Station seule : une file bornée à environ 100 ms, en sautant des images entières, et un plancher sous lequel Cubic ne descend pas. À 0,05 % de pertes, le retard passe de 4,5 s à 29 ms. Un autre contrôle de congestion (BBR) a été écarté : il prend la place des autres usages de la ligne.

**Ce correctif passe avant la bascule** : le retour au relais en dépend. Le banc sera rejoué avec lui. Les règles qui suivent restent :

- **le direct doit être propre** : on n'y passe pas s'il perd, on le quitte dès qu'il perd plus que le relais ;
- **on quitte tôt** : quelques pertes suffisent à ralentir Kyber, et cela se paie sur le chemin le plus long.

[`tools/bascule`](../tools/bascule/src/main.rs) mesure ce que voit le QUIC de Kyber au moment du changement. Un retour au relais après dix secondes sans perte n'y perd aucune image ; sa file, sans réparation ni débit automatique, montre des images cassées là où une vraie session prend du retard.

## Changer de chemin

### Vers le direct : le prouver

1. **Les échos**, une seconde et demie, par les deux chemins, à la **taille réelle** des paquets de l'image. Il faut un aller-retour plus court d'au moins 2 ms et **aucune perte** sur le direct.
2. **Une courte charge**, en quatre paliers de 200 ms, jusqu'à **la moitié** du débit de l'image du moment. Elle s'ajoute à l'image, qui continue par le relais : aller jusqu'au débit entier demanderait une ligne montante deux fois trop grande. Elle s'arrête au premier palier qui perd un paquet, ou qui allonge de 10 ms l'aller-retour de l'un ou l'autre chemin : on reste alors sur le relais. Quand rien n'est perdu, un palier qui n'a fait qu'allonger l'aller-retour se refait une fois (deux en tout) : un à-coup de l'appareil passe, une ligne pleine non. Les derniers paquets ont 250 ms pour arriver avant de compter comme perdus ; après 60 ms, le palier s'est allongé. Un réseau qui bride l'UDP se voit ici, ou pendant l'essai qui suit.
3. **Le passage.** Chaque bout envoie désormais sur le direct et marque la fin sur le relais. L'autre garde les premiers paquets directs jusqu'à cette marque, puis les rend dans l'ordre, étalés sur 20 à 52 ms : cette file a toujours une fin, sinon une grosse image y resterait en retard pour toute la session. L'attente suit l'écart mesuré entre les deux chemins, avec moitié en plus et 60 ms, bornée en temps (300 ms) et en mémoire (2 Mio).
4. **À l'essai**, les cinq premières secondes d'image qui bouge : la moindre perte, ou un aller-retour qui s'allonge de 10 ms (ou du quart de ce que le direct fait gagner, si c'est plus) sans que celui du relais en fasse autant, et le relais reprend. Si les deux s'allongent, c'est l'appareil ou la ligne qu'ils partagent : revenir n'arrangerait rien.

Face à une Station qui connaît la connexion directe, le tunnel limite les paquets de Kyber à 1350 octets dès l'ouverture de la session, **même quand elle est éteinte** : elle peut s'allumer en cours de session, et Kyber ne cherche sa taille qu'au début. Le relais porte alors jusqu'à 6 % de paquets en plus pour la même image ; de 20 à 300 Mbit/s, sur la boucle locale, tout arrive et le retard ne change pas de façon mesurable (`banc_direct tailles`). **Un paquet qui ne tient plus fait quitter le direct en entier** : jamais une image partagée entre les deux chemins. Sur le direct, QUIC ne cherche pas de taille : 1408 octets, de quoi porter un tel paquet, ou pas de connexion directe. Sa recherche prenait des paquets qui se doublent pour un chemin trop étroit, et refusait ceux de l'image.

### Vers le relais

Sa connexion reste ouverte pendant toute la session.

- **Voulu** : réglage coupé, PyroWave, relais meilleur de 10 ms pendant 2 secondes. L'image attend le temps d'écart entre les deux chemins : 47 à 71 ms mesurés pour un relais à 45 ms. C'est court, ce n'est pas « sans arrêt ».
- **Il perd** : trois paquets perdus en dix secondes, sauf si le relais en perdait autant juste avant. Un paquet est perdu après 60 ms passées à en recevoir d'autres, 32 au moins : si l'appareil se fige, ce qu'il n'a pas encore lu ne l'est pas. Chaque battement dit aussi combien de paquets sont partis : si les gros cessent de passer et pas les petits, cela se voit en un dixième de seconde environ.
- **Il se tait** : un battement attendu reste sans réponse un aller-retour et 100 ms, **alors que le relais répond**. Le silence seul ne dit rien : sur un écran immobile, les battements sont espacés d'une seconde. De même, un seul battement perdu n'est pas un silence : écran immobile, il est refait tout de suite, et c'est le second qui conclut. Tout passe alors aussitôt au relais, et le canal se ferme : l'app en cherchera un autre. Ce qui s'est perdu n'est pas renvoyé : les dernières images s'appuient sur d'autres, perdues aussi, et Kyber répare.
- **Les deux se taisent** (pause du Wi-Fi d'un téléphone) : ce n'est pas une chute. Rien ne change et rien n'est compté.

Après un retour, le débit automatique est prévenu que le chemin a changé (`new_path()`), pour ne pas prendre l'aller-retour plus long pour un réseau chargé.

Pour revenir au direct, tout est à prouver de nouveau. Quitté pendant ses premières secondes, il n'est pas retenté avant 2 minutes, puis 10 : un chemin trop étroit le serait encore. Après trois chutes en dix minutes, la session reste sur le relais.

**Ce que coûte une chute**, à partir de la dernière image reçue. Réseau simulé, relais à 24 ms à l'aller, image à 12 Mbit/s, trois essais : 150 à 151 ms d'arrêt, 7 images perdues, puis Kyber répare. Avant, les trois dernières images étaient renvoyées ; dans la VM, avec le vrai transport de Kyber, cela ne changeait rien à ce qui se voit :

| Coupure du direct, 24 secondes | Images montrées |
|---|---|
| Trois images renvoyées | 98,3 %, 98,3 %, 98,8 % |
| Rien de renvoyé | 98,7 %, 98,8 %, et 95,0 % pendant que la VM se figeait huit fois |

Faire mieux demanderait d'envoyer l'image en double en permanence, ce qui est exclu.

**Battements** : un toutes les 30 ms tant que l'image bouge, un par seconde quand l'écran est immobile, pour ne pas réveiller la radio d'un téléphone.

### Le relais s'arrête

- **Il redémarre** : l'image continue par le direct, alors qu'elle s'arrête aujourd'hui. Seul le signe de vie de l'app passe par `kn-direct/1` jusqu'à son retour. À une app déjà en direct, la Station ne répond pas `relay`, et l'app qui le lirait quand même reste en direct : le quitter la ramènerait à un relais absent. `off`, `lent` et `guest` coupent toujours.
- **Un appareil de la Station** (compte Kyber) : elle seule en décide, la session continue.
- **Un compte KyberNow** : seul le relais renouvelle son jeton. La session s'arrête à l'échéance exacte du dernier, sans tolérance : 2 minutes au plus. L'autorisation d'un appareil en direct est raccourcie dès que le relais manque ; par le relais, après 25 secondes seulement, pour qu'une courte coupure ne coûte rien.
- **Une partie sur une console** : elle finit si le relais manque plus de 30 secondes, comme aujourd'hui.
- Un flux retiré ne survit pas pour autant : il tombe avec son autorisation.

**Changement de réseau** (Wi-Fi vers 4G) : le relais suit d'abord, puis la recherche recommence depuis la nouvelle adresse.

## Messages

| Message | Sens | Champs |
|---|---|---|
| `hello.observe` | app, Station → relais | vrai : veut connaître son adresse |
| `observed` | relais → app, Station | `ip`, `port` ; après `welcome`, puis à chaque changement ; jamais en repli TCP |
| `open_flow`, `to: "tunnel"` | app → relais → Station | flux de service : échos et marque de fin, **signés** (secret, sens, compteur) ; accepté seulement pour un client autorisé qui a une recherche ou un canal en cours |
| `access_check` | relais → Station | `account` (ou tous), `at` (l'heure du relais) : un droit, un appareil ou un compte a changé |
| `GET /api/stream/info`, `prepare`, signes de vie par le relais (session, console), `direct` | Station → app | `{"allowed": bool, "reason": null\|"off"\|"guest"\|"lent"\|"relay"}` |
| `POST /api/stream/direct` | app → Station, par `admin_tls`, **signé par la clé de l'appareil** ([droits.md](droits.md), « La clé à chaque appel », usage `kn-direct/1`) | `v`, `addresses` ; réponse : `id`, `secret`, `addresses`, `expires` |
| `flow_accept`, `flow_ready`, `direct` | Station → relais → app | ce flux peut prendre la connexion directe ; absent : il reste par le relais |
| `DELETE /api/stream/direct` | app → Station | la session revient sur le relais |
| `direct_hello`, `direct_ready` | premier flux de `kn-direct/1` | la recherche et la preuve de l'app ; prête |
| `direct_load`, `direct_loaded` | le même | `step` (1 à 4, dans l'ordre), `kbps` (débit de l'image) ; réponse : `step`, `sent` (paquets partis) |
| `direct_use` | le même, après les quatre paliers | `hold_ms` : l'image prend le direct ; ce que ses premiers paquets attendent au plus |

Refus de `POST /api/stream/direct` : `403 direct_off` (pas autorisée dans Admin), `403 not_authorized` (invité, pas de session en cours, jeton d'avant un changement de droits), `403 relay_forbidden` (pas par le tunnel d'une app), `401 challenge` et `403 bad_proof` (clé), `409 relay` (pas d'adresse à échanger), `429 too_many` (une recherche toutes les 30 secondes). L'app lit `direct.allowed` avant de donner ses adresses, et ne les donne pas si ce n'est pas permis ; la Station ne les lit qu'une fois l'accès vérifié.

Réglages : `[relay] direct` dans `kyber-admin.toml`, `PUT /api/relay {"direct"}`, et `PUT /api/computer/away {"direct"}` pour un appareil de confiance ([droits.md](droits.md)).

### Entre versions

Un message ou un champ inconnu est déjà ignoré. Il faut que les trois soient en 0.90 :

| Il manque | Ce qui se passe |
|---|---|
| Relais 0.13.5, ou installé chez quelqu'un et pas à jour | pas d'`observed` : `reason: "relay"`, l'app ne cherche rien |
| Station 0.13.5 | pas de `direct` : l'app ne cherche rien et le réglage dit pourquoi |
| App 0.13.5 | elle ne demande rien, la Station n'envoie rien |

Un relais hébergé chez quelqu'un sait le faire dès sa mise à jour, sur le même port UDP. S'il est joint en TCP, il n'y a pas d'adresse à dire : tout passe par lui.

## Sécurité

- **Chiffrement** : l'image reste chiffrée par Kyber de bout en bout, comme aujourd'hui. `kn-direct/1` ajoute TLS 1.3, ses rôles et son ALPN fixés, sans reprise de session.
- **Qui y a droit** : une demande venue par `admin_tls`, du client dont la session (ou la partie sur console) est en cours, avec son compte, et jamais un invité, l'ami d'un prêt ni un navigateur. Le critère est vérifié à la demande et à chaque signe de vie.
- **Seuls y passent** les flux de la session d'un appareil et ceux des consoles. Un invité, qui joue ou qui regarde, l'emprunteur d'un prêt, un navigateur, un écran en plus et un envoi entre appareils gardent leur chemin habituel, même à côté d'une session en direct. La Station le dit flux par flux, et jette ce qui arriverait autrement. Si un relais ne passe pas ce qu'elle dit, l'app ne cherche pas ; et un flux pas permis qui lui arrive en direct la ramène au relais : l'image ne se fige pas.
- **Un canal appartient à une autorisation**, et tombe avec elle : il se ferme dès qu'il ne reste ni session d'appareil, ni console. Une seule fonction coupe tout ce qu'un accès tenait ouvert : appareil retiré ou bloqué, droit perdu, compte supprimé, invitation échue, session finie, début d'un prêt, « Accès hors de chez vous » coupé, relais changé, Station détachée. En moins d'une seconde.
- **Un prêt qui commence** ferme tous les canaux directs, et aucun ne s'ouvre pendant le prêt. Une partie sur une console n'est pas à l'ordinateur prêté : elle continue par le relais, sans s'arrêter.
- **Une invitation** : son échéance ferme le canal à l'heure juste. Un appareil qu'elle a ajouté ne joint aucune console, par aucun chemin.
- **Un droit qui change au relais** : la Station ferme le direct de ce compte et refuse, pour le direct, tout jeton délivré avant l'heure donnée par `access_check` (une minute d'avance au plus ; oubliée si le relais change). Par le relais, la règle d'aujourd'hui ne change pas : la session peut durer encore environ 3 minutes 30 (jeton, tolérance d'horloge, autorisation).
- **Ce que porte le canal** : les flux de cette session vers Kyber, et ceux vers les consoles et les ports que la Station permet déjà à cet appareil, revérifiés à l'ouverture et à chaque retrait. Les numéros sont ceux des flux qu'elle a acceptés pour ce client : tout autre numéro est jeté. Vers Admin, le signe de vie de la session et la fin du direct, rien de plus.
- **Station muette** : hors d'une recherche, son socket n'écoute que le relais ; pendant, que les adresses prouvées. Le reste est jeté avant QUIC, sans réponse.
- **Adresses permises** : une seule fonction, la même des deux côtés, pour une adresse donnée comme pour une adresse apprise. Elle déplie les formes déguisées, n'accepte que les plages publiques ordinaires, et refuse le réseau de ses propres interfaces, sa propre adresse extérieure et les ports sous 1024.
- **Sondes** : signées sur la version, la recherche, le sens, un compteur et un défi. Une réponse n'est jamais plus grande que la demande. Seule la réponse à un défi prouve une adresse.
- **Mémoire** : tout ce qui attend ou se garde pour un renvoi est borné en octets ; un canal qui dépasse se ferme.
- **Le relais** : il voit déjà les deux adresses. Il ne peut ni lire l'échange, ni signer un message du canal. Il pourrait donner une fausse adresse : au pire, la recherche échoue, ou les paquets, toujours chiffrés, passent encore par lui alors que le chemin s'affiche « direct ». On choisit donc son relais comme on choisit à qui on confie ses connexions. **L'accord ne se reporte pas à un autre relais** : en changer éteint le réglage.
- **Adresses IP** : échangées seulement entre les deux appareils de cette session, gardées en mémoire, effacées à la fin. Ni journal, ni fil d'Admin, ni statistiques, ni fichier d'aide, blocage compris : on y lit « IPv4 » ou « IPv6 ». Un essai le vérifie.

## Réglages et textes

Ceux des maquettes ([REGLAGES.md](refonte-0.90/REGLAGES.md), [SESSION.md](refonte-0.90/SESSION.md)), sauf la phrase sur l'adresse, à compléter.

| Où | Quoi |
|---|---|
| Link, réglages de l'ordinateur, Connexion | « Chemin utilisé aujourd'hui » : « Directe, sur votre réseau », « Directe, par Internet », « Par le relais » |
| | « Connexion directe hors de chez vous », éteinte. « L'image prend le chemin le plus court. En échange, cet appareil et l'ordinateur voient l'adresse IP l'un de l'autre. » Pas autorisée dans Admin : grisée, avec la raison, sauf pour un appareil de confiance |
| | « Vos invités » : « Ils passent toujours par le relais. » |
| Session, sous le nom et dans les statistiques | « Connexion directe » ou « Par le relais » |
| Session, statistiques | l'interrupteur, avec effet tout de suite ; « Ce réseau ne la permet pas : la session reste sur le relais. » |
| Avis, une fois par session chacun | « Connexion directe : l'image arrive {n} ms plus tôt. » ; « La session passe par le relais. » |
| Admin, accès hors de chez vous | « Connexion directe », sous « Accès hors de chez vous », éteinte. « L'image prend le chemin le plus court. En échange, les appareils que vous avez ajoutés, même par une invitation, peuvent voir l'adresse IP de cet ordinateur. » |

- **{n}** est mesuré : la latence médiane de l'image avant le passage, moins celle d'après. Sous 1 ms, pas d'avis : seule la ligne du chemin change.
- « La session passe par le relais, **sans coupure** » (maquette) devient « La session passe par le relais. » : il y a un court arrêt.
- L'avis attend la fin d'un autre avis, et ne sort jamais pendant les premières images. Pas d'avis de recherche ni d'échec.
- Dans le cœur, `RouteTransport` gagne `direct_away` (« Connexion directe », code 3 des ponts). `direct` reste le réseau local : le débit automatique, PyroWave et le profil Auto distinguent toujours « chez vous » et « hors de chez vous ».

## Client web

**Hors de chez vous, il reste sur le relais.** Sur le réseau de l'ordinateur, il le joint déjà sans relais. Une page ne peut ni partager le socket du tunnel, ni envoyer les sondes. WebTransport, que Kyber sait servir, demande une Station joignable depuis Internet, donc un port ouvert. Reste WebRTC, qui sait traverser les box : il faudrait l'ajouter à la Station à côté de Kyber, pour un second chemin d'image. À étudier à part, pas dans la 0.90.

## Ce qui n'y est pas

- Le contrôle de Kyber en TCP (`kyber_tcp`) et l'ouverture d'une session de console, en TCP : par le relais. L'image, le son, le clavier, la souris et les manettes passent par le direct.
- Retrouver le réseau local en pleine session, en rentrant chez soi : à la connexion suivante.

## Banc

1. **Programme de mesure** ([`tools/bascule`](../tools/bascule/src/main.rs), quinn 0.11.9 et quinn-proto 0.11.18, comme Kyber) : ce que voit le QUIC de Kyber quand le chemin change. Il **ne simule pas** QUIC dans QUIC, la correction d'erreurs, la reprise après perte, le débit automatique, le son, les commandes ni la gigue. Il a tourné sur un Mac chargé : les arrêts sont des ordres de grandeur.
2. **Réseau simulé en mémoire** (`server/relay/tests/direct.rs`) : le vrai relais, l'agent et le tunnel, derrière des box de toutes sortes. Rapide, joué à chaque changement.
3. **VM Linux** (`server/relay/tests/banc-reseaux.sh`) : espaces de noms, vraies règles de NAT, `netem`, puis le **vrai Kyber**.

### Mesuré le 29/12/2026

Dans une VM Linux, à travers de vraies règles de NAT, 24 ms à l'aller par le relais, 7 ms d'une box à l'autre. D'abord avec une image d'essai :

| Cas | Résultat |
|---|---|
| Box ordinaires, double NAT, IPv6 seul | direct : de 24 à 6 ms, aucune image perdue au passage |
| Téléphone face à une box stricte, deux téléphones, UDP bloqué | relais |
| Réseau qui gigote (8 ms) | direct : de 31 à 13 ms |
| Coupure du direct | 164 à 169 ms d'arrêt, puis le direct revient |
| Relais absent six secondes | l'image continue ; 0 image perdue, puis 9 dans un second essai |
| Wi-Fi vers 4G | 152 ms d'arrêt, puis direct depuis le nouveau réseau |

Puis avec **le vrai transport de Kyber** (`tools/retard-reseau/reel`, sa file bornée), image à 20 Mbit/s, 30 secondes par essai, le passage compris :

| Cas | Relais seul, retard médian | Avec le direct | Arrêts de plus de 100 ms, relais puis direct |
|---|---|---|---|
| Réseau sain | 28,7 ms | 7,6 ms | 0, 0 |
| Relais lointain (90 ms), cinq passages | 94 à 95 ms | 7,3 à 7,8 ms | 2 en quatre passages, 7 en cinq |
| 0,05 % de pertes sur le direct | 26,5 ms | 25,6 ms | 0, 0 |
| 0,5 % de pertes sur le direct | 31,0 ms | 26,9 ms | 0, 0 |
| Coupure franche | 25,8 ms | 24,8 ms | 0, 1 |
| Direct aux trois quarts du débit de l'image (16 secondes) | 28,6 ms | 27,0 ms | 2, 1 ; quitté après 124 ms et 8 paquets perdus |
| Wi-Fi qui se tait 200 ms, dix fois | 30,2 ms | 8,4 ms | 8, 8 |

À **60 Mbit/s**, le banc a montré deux défauts du tunnel, corrigés depuis :

| À 60 Mbit/s, réseau sain | Avant | Après |
|---|---|---|
| Par le relais : arrêts par minute | 9 à 15 en quatre passages | aucun en six passages, 12 au septième |
| Par le relais : paquets jetés par l'appareil | 43 à 97 | aucun |
| En direct : retard médian | 36 à 37 ms | 10 à 12 ms, sans arrêt, en trois passages |
| Le même Kyber sans tunnel, sur le trajet du direct | | 10 à 11 ms |

- L'app et la Station laissaient à leurs sockets la place que donne le système : une grosse image y débordait. Le tunnel en demande 4 Mio en réception, et le journal dit ce qu'il a obtenu. L'envoi garde la place du système : plus grande, l'image y prendrait du retard sur une ligne trop étroite. Le plafond de Linux (`net.core.rmem_max`, 208 Kio) suffit ici.
- La file du passage au direct ne se vidait jamais sous une grosse image.

**Ce que cela ne dit pas** : un des sept passages corrigés par le relais s'est encore arrêté, sans paquet jeté. La cause probable est la VM elle-même : un témoin l'a vue ensuite se figer d'un bloc, 50 à 170 ms, au même instant dans l'app, la Station et le relais (`COMPTEURS=1`). Il n'était pas là pendant ce passage. Restent à essayer une vraie Station, de vraies box, un réseau mobile, une télé, et la batterie d'un téléphone.

### Réseaux et versions

| Cas | Attendu |
|---|---|
| Deux box ordinaires ; double NAT ; IPv6 seul | direct |
| Port par destination d'un côté, puis des deux | relais, ou direct si le filtre le permet ; relais |
| UDP bloqué d'un côté ; relais, Station ou app 0.13.5 | relais, comme aujourd'hui |
| Relais redémarré ; Wi-Fi vers 4G | session gardée |

### Fluidité, avec le vrai Kyber, une ligne montante limitée, à 20 et 60 Mbit/s, trois essais

| Cas | Attendu |
|---|---|
| Dix minutes de direct à 0,05, 0,1 et 0,5 % de pertes, puis coupure | le direct est quitté tôt ; temps avant une image stable et débit après 10 s, comparés au relais seul |
| Direct plus court, mais bridé sous le débit de l'image | pas de passage, ou retour en moins de 2 s |
| Relais à 90 ms (aller), dans les deux sens | aucune image perdue au passage voulu |
| Pause du Wi-Fi de 100 à 300 ms sur les deux chemins, dix fois | aucune chute comptée |
| Taille de paquet réduite en route, dont IPv6 et VPN | retour au relais en entier |
| Écran immobile, veille puis réveil | batterie, première image, session gardée |
| Son et manettes à chaque passage | coupures, décalage avec l'image, retard des boutons |
| Processeur sur une télé et un boîtier, 60 Mbit/s | pas plus que par le relais |

### Accès

| Cas | Attendu |
|---|---|
| Chaque plage d'adresses et chaque forme refusée, donnée ou apprise | jamais un paquet vers elle |
| Demandes à la suite, adresses muettes | paquets sortis comptés, dans les bornes |
| Retrait, blocage, prêt, invitation échue, interrupteurs, fin par Admin, détachement, relais changé, avec le relais présent puis muet | canal fermé en moins d'une seconde |
| Jeton d'avant un changement de droits ; relais arrêté | refusé ; fin à l'échéance exacte |
| Flux d'un autre client, numéro inconnu, console pas acceptée, chaque route d'Admin par le canal | refusés |
| Sonde rejouée, d'une autre recherche ou dans l'autre sens ; marque non signée | sans effet |
| Paquets inconnus, avec et sans recherche | aucune réponse |
| Navigateur, invité, ami d'un prêt | refusés |
| Journaux, fil, statistiques, fichier d'aide, blocage compris | aucune adresse |

## Découpage

1. **Accès**, petite PR à part, utile dès aujourd'hui au relais : une seule fonction de coupure, une clé par appareil, plusieurs autorisations par client. Partagée avec l'écran en plus et l'envoi.
2. **Relais et Station** : `observed`, flux de service, agent, autorisation dans Admin, réseau simulé.
3. **Cœur** : recherche, preuve, passage et retour, débit automatique prévenu, banc de la VM avec le vrai Kyber.
4. **Textes, réglages, affichage** : catalogues français et anglais, ponts de toutes les apps, usage complet dans Link pour Mac.
