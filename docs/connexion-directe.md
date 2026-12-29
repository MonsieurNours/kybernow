# Connexion directe hors de chez soi

[English](connexion-directe.en.md) · Français

**Écrit** : le relais, la Station et le tunnel (`server/relay/tunnel/src/direct`), le cœur (`apps/core/src/direct.rs`), Admin, et Link pour Mac. Les autres apps ont leurs ponts (`on_direct`, `on_direct_notice`, `set_direct`) et ne la demandent pas encore : elles restent au relais.

Hors du réseau de l'ordinateur, l'image passe aujourd'hui par le relais ([relais.md](relais.md)). La connexion directe la fait passer d'un appareil à l'autre quand leurs réseaux le permettent. Le relais reste là, prêt à reprendre.

## Ce que vit la personne

- La session s'ouvre par le relais, comme aujourd'hui, sans rien attendre de plus.
- Pendant ce temps, les deux appareils se cherchent. Dès que le chemin direct est mesuré meilleur, l'image y passe, sans image perdue. Un avis le dit une fois : « Connexion directe : l'image arrive {n} ms plus tôt. »
- Si ce chemin tombe, le relais reprend. S'il est impossible, rien ne se passe et la session reste sur le relais.
- Le chemin se lit sous le nom de l'ordinateur et dans les statistiques.

## Décidé

- **Éteinte d'office**, avec la phrase qui dit que l'adresse IP devient visible par l'autre appareil. Admin autorise ou non.
- **Les invités passent toujours par le relais** : partage, « Regarder », ami d'un prêt, navigateur. Un appareil ajouté par une invitation, lui, y a droit comme un appareil ajouté, si Admin l'autorise.
- **Aucun port ouvert sur la box** (ni UPnP, ni NAT-PMP), **aucun service extérieur**, aucun port de plus au relais.
- **Kyber n'est pas modifié** : aucun correctif.

## Le principe : le tunnel change de chemin, Kyber ne voit rien

Kyber parle déjà à un tunnel. Côté app, à une adresse de la boucle locale ; côté Station, à un socket tenu par Admin. Seul ce qui relie ces deux bouts change :

```
kyclient ─ boucle locale ─ tunnel de l'app ─┬─ relais ─┬─ agent d'Admin ─ Kyber
                                            └─ direct ─┘
```

Un nouveau canal, `kn-direct/1`, relie les deux bouts du tunnel. C'est du QUIC, avec les mêmes datagrammes `[flux][paquet]` que `kn-media/1`. Les deux chemins mènent aux **mêmes flux** : l'autorisation, le socket vers Kyber et la fin de session sont ceux d'aujourd'hui. Fermer un flux le ferme sur les deux.

### Pourquoi pas la migration de QUIC dans Kyber

QUIC sait changer d'adresse en cours de route, et Kyber 0.30 le permet (quinn 0.11.9, réglage d'origine). Mais il n'a qu'un chemin à la fois : au changement d'adresse, il oublie son aller-retour, sa fenêtre d'envoi et sa taille de paquet, et repart prudemment, en pleine image. Il faudrait aussi modifier Kyber dans toutes les apps.

Mesuré le 29/12/2026 en boucle locale, avec des retards simulés : QUIC réglé comme celui de Kyber, 60 images par seconde en datagrammes, passage d'un relais à 20 ou 45 ms (aller) vers un chemin direct à 7 ms.

| Au passage vers le direct | Plus long arrêt | Images perdues | Paquets crus perdus |
|---|---|---|---|
| Kyber migre lui-même | 48 à 87 ms | 0 à 2 | 0 à 180 |
| Le tunnel change, sans précaution | 19 à 25 ms | 0 à 1 | 0 à 90 |
| **Le tunnel change, paquets remis dans l'ordre** | **21 à 28 ms** | **0** | **0** |

À 60 images par seconde, une image arrive toutes les 17 ms : 21 à 28 ms ne se voient pas. Machine chargée et un seul type de trafic : le banc de l'étape 2 dira ce qu'il en est avec une vraie Station. Avec 0,2 % de pertes au hasard, la mesure n'a rien pu départager : ce QUIC s'y essouffle avant même le changement. Un chemin direct qui perd plus que le relais ne vaut donc rien, même plus court.

## Se trouver

1. **L'adresse vue de l'extérieur.** L'app et la Station ont déjà chacune un socket UDP ouvert vers le relais. Le relais leur dit l'adresse et le port qu'il voit (`observed`), et le redit s'ils changent. Le canal direct se sert du **même socket** : l'ouverture dans la box existe déjà.
2. **IPv6.** Un second socket, avec l'adresse publique de l'appareil. Rien à demander au relais.
3. **L'échange.** L'app donne ses adresses à Admin (`POST /api/stream/direct`) par `admin_tls` : chiffré de bout en bout, certificat d'Admin épinglé, compte de l'appareil vérifié. Admin répond avec les siennes et un secret pour cette session. Le relais transporte cet échange sans pouvoir le lire ni le changer.
4. **Les sondes.** Les deux bouts s'envoient de petits paquets signés avec ce secret, en même temps : chacun ouvre ainsi sa box à l'autre. Une sonde venue d'un port inattendu, mais bien signée, donne une adresse de plus à essayer.
5. **Le canal.** Une paire d'adresses qui répond dans les deux sens reçoit `kn-direct/1`. La Station y présente son identité de toujours, celle que l'app connaît ; l'app prouve qu'elle tient le secret de l'étape 3, par une preuve qui ne vaut que pour cette connexion TLS.

Bornes : 8 adresses par côté, une sonde toutes les 50 ms et par adresse, 3 secondes en tout. Ensuite, nouvel essai après 30 secondes, 2 minutes, puis toutes les 10 minutes ; tout de suite si l'adresse d'un des deux change.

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

## Changer de chemin

**Vers le direct.** Il doit être *prouvé* meilleur, pas seulement ouvert :

- pendant 1,5 seconde, les mêmes échos passent par les deux chemins, de bout en bout ;
- il faut un aller-retour plus court d'au moins 2 ms, et pas plus de pertes ;
- il faut que les paquets de Kyber y tiennent. Quand la connexion directe est permise, le tunnel limite donc ces paquets à 1350 octets dès l'ouverture de la session, sur les deux chemins. Un paquet qui ne tient pas part par le relais.

Chaque bout passe alors ses envois sur le direct et marque la fin sur le relais. L'autre garde les premiers paquets directs jusqu'à cette marque, 60 ms au plus : ils sont remis dans l'ordre. L'image n'est jamais envoyée en double : un envoi limité n'y suffirait pas.

**Vers le relais.** Sa connexion reste ouverte pendant toute la session.

- **Doute** : sans nouvelles du direct pendant 100 ms (ou trois allers-retours), le bout renvoie par le relais ce qui n'a pas été confirmé, et envoie sur les deux chemins. Kyber écarte les doublons.
- **Retour** : si le direct répond de nouveau en une seconde, le doute est levé. Sinon il est fermé, et la recherche reprend plus tard. Après trois chutes en dix minutes, la session reste sur le relais.
- Le relais reprend aussi quand il redevient nettement meilleur (10 ms, pendant 2 secondes).

**Ce qui est vrai de la chute.** Un chemin qui meurt sans prévenir ne se découvre qu'à son silence. Dans la même mesure, un trou de 100 ms arrête l'image environ 130 ms ; grâce au renvoi, aucune image n'est perdue à 20 Mbit/s, deux à 60 Mbit/s. Faire mieux demanderait de doubler l'image en permanence. Une fin prévue (réglage coupé, relais meilleur) est sans arrêt.

**Le relais redémarre.** L'image continue par le direct, alors qu'elle s'arrête aujourd'hui. Le signe de vie de l'app passe aussi par `kn-direct/1` le temps que le relais revienne. Un compte KyberNow ne dure alors que jusqu'à la fin de son jeton (2 minutes) : seul le relais peut le renouveler.

**Changement de réseau** (Wi-Fi vers 4G) : le relais suit d'abord, puis la recherche recommence depuis la nouvelle adresse.

## Messages

| Message | Sens | Champs |
|---|---|---|
| `hello.observe` | app, Station → relais | vrai : veut connaître son adresse |
| `observed` | relais → app, Station | `ip`, `port` ; après `welcome`, puis à chaque changement ; jamais en repli TCP |
| `open_flow`, `to: "tunnel"` | app → relais → Station | flux de service : échos par le relais et marque de fin ; Admin y répond, rien n'atteint Kyber |
| `access_check` | relais → Station | `account`, ou tous : un droit ou un compte a changé |
| `GET /api/stream/info`, `direct` | Station → app | `{"allowed": bool, "reason": null\|"off"\|"guest"\|"relay"}` |
| `POST /api/stream/direct` | app → Station, par `admin_tls` | `v`, `addresses` ; réponse : `id`, `secret`, `addresses`, `expires` |
| `DELETE /api/stream/direct` | app → Station | la session revient sur le relais |
| `direct_hello`, `direct_ready`, `direct_use` | premier flux de `kn-direct/1` | la recherche et la preuve de l'app ; prête ; par où envoyer désormais |

Refus de `POST /api/stream/direct` : `403 direct_off` (pas autorisée dans Admin), `403 not_authorized` (invité, pas de session, jeton d'avant un changement de droits), `403 relay_forbidden` (pas par le tunnel d'une app), `409 relay` (pas d'adresse à échanger), `429 too_many` (deux demandes en deux secondes).

Réglages : `[relay] direct` dans `kyber-admin.toml`, `PUT /api/relay {"direct"}`, et `PUT /api/computer/away {"direct"}` pour un appareil de confiance ([droits.md](droits.md)).

### Entre versions

Un message ou un champ inconnu est déjà ignoré. Il faut que les trois soient en 0.90 :

| Il manque | Ce qui se passe |
|---|---|
| Relais 0.13.5, ou installé chez quelqu'un et pas à jour | pas d'`observed` : `reason: "relay"`, l'app ne cherche rien |
| Station 0.13.5 | pas de `direct` dans `info` : l'app ne cherche rien et le réglage dit pourquoi |
| App 0.13.5 | elle ne demande rien, la Station n'envoie rien |

Un relais hébergé chez quelqu'un sait le faire dès sa mise à jour, sur le même port UDP. S'il est joint en TCP, il n'y a pas d'adresse à dire : tout passe par lui.

## Sécurité

- **Chiffrement** : l'image reste chiffrée par Kyber de bout en bout, comme aujourd'hui. `kn-direct/1` ajoute TLS 1.3 : l'app vérifie l'identité de la Station, la Station la preuve de l'app.
- **Qui y a droit** : seulement un appareil dont la session est déjà autorisée à joindre Kyber (`grant_device`), invitation encore ouverte comprise. Jamais un invité, un ami ni un navigateur. Admin revérifie à la demande et à chaque signe de vie.
- **Ce que porte le canal** : les flux vers Kyber de cette session, ceux vers les consoles PlayStation que la Station permet déjà par le relais, et Admin avec la même garde. Pas le reste du réseau.
- **Fin de l'accès** : appareil retiré, compte bloqué dans Admin, session finie, « Accès hors de chez vous » coupé, prêt : tous passent déjà par `revoke_where`, qui ferme le flux et donc les deux chemins, tout de suite. Si un droit ou un compte change au relais, celui-ci prévient la Station (`access_check`) : le direct se ferme aussitôt et ne rouvre qu'avec un jeton neuf.
- **Station muette** : hors d'une recherche en cours, son socket ne répond à personne d'autre que le relais. Pendant la recherche, un paquet sans signature valable est jeté sans réponse, et QUIC n'est ouvert qu'à une adresse déjà prouvée.
- **Adresses acceptées** : publiques seulement. Jamais une adresse locale, privée, de diffusion ou réservée : l'app ne peut pas faire écrire la Station sur son propre réseau.
- **Secret** : tiré pour chaque recherche, gardé en mémoire, échu avec elle. Une sonde rejouée ou trop vieille est refusée.
- **Relais** : il n'apprend rien de nouveau, il voit déjà les deux adresses. S'il en donnait une fausse, la recherche échouerait et la session resterait chez lui.
- **Adresses IP** : échangées seulement entre les deux appareils de cette session, gardées en mémoire, effacées à la fin. Ni journal, ni statistiques, ni fichier d'aide : on y lit « IPv4 » ou « IPv6 ». Un essai le vérifie.

## Réglages et textes

Ceux des maquettes ([REGLAGES.md](refonte-0.90/REGLAGES.md), [SESSION.md](refonte-0.90/SESSION.md)).

| Où | Quoi |
|---|---|
| Link, réglages de l'ordinateur, Connexion | « Chemin utilisé aujourd'hui » : « Directe, sur votre réseau », « Directe, par Internet », « Par le relais » |
| | « Connexion directe hors de chez vous », éteinte ; grisée si Admin ne l'autorise pas, avec la raison |
| | « Vos invités » : « Ils passent toujours par le relais. » |
| Session, sous le nom et dans les statistiques | « Connexion directe » ou « Par le relais » |
| Session, statistiques | l'interrupteur, avec effet tout de suite ; « Ce réseau ne la permet pas : la session reste sur le relais. » |
| Avis, une fois par session chacun | « Connexion directe : l'image arrive {n} ms plus tôt. » ; « La session passe par le relais, sans coupure. » |
| Admin, accès hors de chez vous | « Connexion directe », sous « Accès hors de chez vous » |

- **{n}** est mesuré : la latence médiane de l'image pendant les 2 secondes d'avant, moins celle des 2 secondes d'après. Sous 1 ms, l'avis se tait et seule la ligne du chemin change.
- L'avis attend la fin d'un autre avis, et ne sort jamais pendant les premières images.
- Pas d'avis de recherche ni d'échec : la session va bien, il n'y a rien à dire.
- Dans le cœur, `RouteTransport` gagne `direct_away` (« Connexion directe », code 3 des ponts). `direct` reste le réseau local : le débit automatique, PyroWave et le profil Auto distinguent toujours « chez vous » et « hors de chez vous ».

## Consoles PlayStation

Une partie jointe par une Station prend aussi la connexion directe : ses paquets passent déjà par les mêmes flux du tunnel. L'autorisation reste celle des consoles (`grant_console`), à part de Kyber : l'une peut tomber sans l'autre, et un appareil ajouté par une invitation n'y a toujours pas accès. Le canal se ferme quand il ne reste aucune des deux. La session d'ouverture de la console, en TCP, reste sur le relais.

## Client web

**Hors de chez vous, il reste sur le relais.** Sur le réseau de l'ordinateur, il le joint déjà sans relais. Une page ne peut ni partager le socket du tunnel, ni envoyer les sondes. WebTransport, que Kyber sait servir, demande une Station joignable depuis Internet, donc un port ouvert. Reste WebRTC, qui sait traverser les box : il faudrait l'ajouter à la Station à côté de Kyber, pour un second chemin d'image. À étudier à part, pas dans la 0.90.

## Ce qui n'y est pas

- Le contrôle de Kyber en TCP (`kyber_tcp`) : par le relais. L'image, le son, le clavier, la souris et les manettes passent par le direct.
- Retrouver le réseau local en pleine session, en rentrant chez soi : à la connexion suivante.

## Banc

Deux niveaux, les mêmes cas :

1. **Dans les essais** (`server/relay/tunnel`) : un NAT simulé en mémoire (même port ou un port par destination ; filtre large, par adresse, par adresse et port), retards, pertes, blocage de l'UDP. Rapide, joué à chaque changement.
2. **Dans la VM Linux** : espaces de noms, vraies règles de NAT et `netem`, relais local, vraie Station d'essai.

| Cas | Attendu |
|---|---|
| Deux box ordinaires ; double NAT ; IPv6 seul | direct |
| Port par destination d'un côté, puis des deux | relais, ou direct si le filtre le permet ; relais |
| UDP bloqué d'un côté ; relais 0.13.5 ; Station 0.13.5 ; app 0.13.5 | relais, comme aujourd'hui |
| Pertes de 0,5 et 2 %, gigue de 20 ms | pas de va-et-vient |
| Chemin direct coupé, puis rétabli | relais sans fin de session, puis direct |
| Wi-Fi vers 4G ; relais redémarré | session gardée |
| Appareil retiré, compte bloqué, interrupteurs coupés, en session directe | direct fermé en moins d'une seconde |

Mesures : part de réussites par cas, temps avant le direct, aller-retour et latence de l'image avant et après, plus long arrêt, images perdues, débit envoyé en double, processeur des deux bouts.

### Relevé sur le réseau simulé (29/12/2026)

`cargo test --test direct` dans `server/relay` : le vrai relais, l'agent de la Station et le tunnel des apps, une image à 60 par seconde (12 Mbit/s), 48 ms d'aller-retour par le relais et 14 en direct.

| Cas | Chemin | Plus long arrêt | Images perdues |
|---|---|---|---|
| Deux box ordinaires, double NAT, IPv6 seul, téléphone vers une box large | direct en 2 s | 20 à 36 ms | 0 |
| Téléphone vers une box stricte, deux téléphones, direct plus long, direct qui perd | relais | celui d'aujourd'hui | 0 |
| Chemin direct coupé net | relais, puis direct de nouveau | 118 à 142 ms | 0 |
| Retour voulu au relais | relais | 37 ms | 0 |
| Relais redémarré en session directe | direct | 19 ms | 0 |
| Changement de réseau | relais, puis direct | 870 ms | 49 |
| Accès retiré | aucun | fermé en 12 ms | |

Au changement de réseau, l'image attend que le relais retrouve l'appareil à sa nouvelle adresse, comme aujourd'hui : le direct n'y change rien.

## Découpage

Trois PR vers `refonte-0.90`, chacune utilisable seule et sans effet visible avant la dernière :

1. **Relais et Station** : `observed`, flux de service, agent, autorisation dans Admin, NAT simulé.
2. **Cœur** : recherche, mesure, bascule et retour, chemin annoncé, banc de la VM.
3. **Textes, réglages, affichage** : catalogues français et anglais, ponts de toutes les apps, usage complet dans Link pour Mac.
