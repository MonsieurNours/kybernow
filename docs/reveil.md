# Réveil d'un ordinateur par un autre

[English](reveil.en.md) · Français

Un ordinateur endormi ne répond plus à personne, et le signal qui le réveille ne sort pas de son réseau local. Hors de chez vous, un autre de vos ordinateurs, resté allumé à la maison, l'envoie à votre place. Chez vous aussi, il s'en charge : depuis un iPhone, l'envoi en diffusion n'est pas permis à l'app.

Ce document est le contrat commun d'Admin, du cœur Rust et des apps Link (refonte 0.90, fonction 2). Textes : [link-ui.md](link-ui.md). Droits : [droits.md](droits.md). Code : `server/admin/src/wake_others.rs`, `lan.rs` ; `apps/core/src/wake.rs`, `wake/others.rs`, `computer.rs` ; partagé : `server/relay/tunnel/src/wake.rs`.

## En bref

- « Réveiller l'ordinateur », comme avant. Le signal part de l'appareil, et l'app demande en même temps à tous ses autres ordinateurs allumés de l'envoyer aussi. Deux signaux ne gênent pas.
- **Une demande envoyée n'est pas un ordinateur réveillé.** L'app dit « Demande envoyée par Mac de l'atelier », puis attend de revoir l'ordinateur en ligne, deux minutes au plus. Sinon, elle dit ce qu'il faut vérifier.
- Deux conditions : un droit sur l'ordinateur à réveiller, et un droit sur celui qui envoie.
- **L'app ne donne jamais d'adresse MAC à une Station.** Elle désigne un ordinateur que la Station connaît déjà.
- Le relais ne change pas : la demande passe par le tunnel des apps, qu'il ne lit pas.

## Comment deux ordinateurs se connaissent

1. **Présentés.** Un appareil **de confiance des deux** les voit allumés, sur le même réseau (la même empreinte de routeur, voir plus bas). Il donne à chacun l'identité de l'autre (l'empreinte du certificat de sa Station) et son nom, une fois, sans rien demander. Admin le note dans son fil. La présentation tient tant qu'un des appareils qui l'ont faite reste de confiance : chacun la fait à son tour. Un ordinateur jamais revu depuis 90 jours s'oublie de lui-même.
2. **Ils se parlent directement**, sur le réseau local. Chacun trouve l'autre par son annonce (Bonjour), n'accepte que le certificat attendu, et lui dit, signé de la clé du sien : ses cartes réseau, le réseau où elles sont, et de quoi reconnaître les appareils qui ont le droit de se connecter à lui. Il dit aussi ce qu'il peut pour l'autre. Redit **à chaque changement** (15 s), jamais à intervalle régulier : sur un réseau Apple, se connecter à un Mac endormi suffit à le réveiller. Pas joint : un seul essai par changement, puis plus rien avant qu'il ne parle ou ne revienne sur le réseau. Chacun dit aussi la dernière déclaration qu'il a reçue de l'autre : ce qui est déjà su ne se redit pas, même si l'autre ne peut rien en faire. Chaque déclaration est numérotée : une plus ancienne ne remplace jamais une plus récente. La carte retenue est celle que l'on voit à l'adresse d'où il parle, et aucune autre (pas lue, elle le sera de nouveau à son prochain retour sur le réseau) : relié par un câble et en Wi-Fi à la fois, il se réveille par la prise qui lui sert à parler. L'adresse d'une carte est celle **en service** : l'adresse privée d'un Mac en Wi-Fi, l'adresse aléatoire de Windows, l'adresse clonée de Linux. Elle change parfois ; la Station la relit chaque minute et le redit. Les apps, elles, gardent aussi l'adresse d'usine et envoient aux deux.

   **Limite.** Un ordinateur qui vient de s'endormir reste annoncé sur le réseau : deux minutes environ, davantage pour un Mac qu'un autre appareil Apple annonce à sa place. Un changement pendant ce temps vaut un essai de connexion, qui peut le réveiller, une fois.
3. **Il dort.** L'autre sait tout ce qu'il faut.

Tant qu'aucun ordinateur n'a été présenté, la Station ne cherche rien sur le réseau.

## Qui peut réveiller

| Sur l'ordinateur allumé | Sur l'ordinateur endormi | |
|---|---|---|
| ajouté, comme avant, de confiance, ou compte KyberNow qui peut ouvrir le bureau | de même | oui |
| par invitation | peu importe | non : `403 not_trusted` |
| peu importe | par invitation, retiré, bloqué, ou inconnu | non : `404 unknown_computer` |

**Le billet et le laissez-passer.** L'ordinateur éveillé donne à chaque appareil un billet, un secret propre à cet appareil (`wake_pass` d'`info`). L'app en tire un laissez-passer pour une seule Station, celle dont elle vient de vérifier le certificat. La Station le reconnaît sans pouvoir le refaire ni s'en servir ailleurs. L'app garde le billet avec les cartes de l'ordinateur. Seul, il n'ouvre rien : il faut aussi un compte sur la Station allumée.

- Le billet change avec le mot de passe du compte. Retirer l'appareil, le bloquer ou changer le mot de passe vaut dès que l'ordinateur l'a redit. **S'il dort déjà, l'appareil peut encore le réveiller, sans pouvoir s'y connecter.**
- Un compte KyberNow pas revenu depuis 90 jours ne réveille plus : la Station ne sait plus s'il a gardé son droit.
- Registre des droits abîmé ou illisible ([droits.md](droits.md)) : ni billet ni demande, pour personne, jusqu'à ce qu'Admin y réponde.
- Le billet ne quitte pas l'appareil : la liste d'ordinateurs publiée dans iCloud ne le porte pas.

## Le même réseau

La plage d'adresses ne prouve rien : 192.168.1.0/24 est celle de millions de foyers. Deux ordinateurs sont voisins s'ils ont **le même routeur**, reconnu à son adresse matérielle, et le même sous-réseau. Chaque Station le lit elle-même ; seule une empreinte des deux passe d'une Station à l'autre. L'allumée relit son réseau au moment d'envoyer : déplacée ailleurs, elle refuse (`409 other_network`). Sans routeur connu, elle refuse aussi.

Le paquet part trois fois, en diffusion, depuis l'adresse de la Station sur ce réseau et vers les seules cartes qui y sont.

**Ce que l'app doit avoir vu.** Les cartes et le billet s'apprennent quand l'app voit l'ordinateur **sur son réseau**. Un ordinateur toujours ouvert par le relais ne se réveille pas depuis cet appareil.

## Limites

Par appareil et par ordinateur : une demande toutes les 10 secondes ; par appareil, 10 en 10 minutes ; par ordinateur à réveiller, 20 ; en tout, 60. Au-delà : `429 too_soon`, avec l'attente. Au plus 16 ordinateurs présentés.

## Réglages

Dans « Veille et réveil » (Link, appareil de confiance) et dans Admin, page Système.

| Réglage | Où | Valeurs |
|---|---|---|
| **Peut réveiller vos autres ordinateurs** | l'ordinateur allumé | oui (départ), non |
| **{nom} peut être réveillé d'ici** | l'ordinateur allumé | oui (départ), non, pour chacun ; « Oublier », puis « Reprendre » dans Admin : un ordinateur oublié ne revient pas tout seul |
| **Réveillé par** | l'ordinateur qui dormira | Auto (départ), ou un de ceux qu'il connaît. Les autres oublient ce qu'il leur avait dit |

« Réveillé par » se change aussi **pendant que l'ordinateur dort**. L'app garde le choix avec les cartes, s'en sert tout de suite pour savoir à qui demander, et le dit à l'ordinateur dès qu'elle le revoit. L'écran l'annonce : « Ce choix sera enregistré au réveil de {nom}. » D'ici là, les autres n'en savent rien : si l'ordinateur choisi ne connaît pas l'endormi, l'app demande à celui d'avant. Si « Réveillé par » a changé ailleurs entre-temps, le choix le plus récent reste, et celui de l'app s'efface.

**« Réveiller » dans Admin** : pour chaque ordinateur qui a lui-même dit, tant qu'il était allumé, comment le réveiller d'ici. Mêmes limites, et le fil le dit. Admin ne montre pas s'il est en ligne : le vérifier pourrait le réveiller. Après une demande, la Station guette son retour trois minutes, à l'adresse de son annonce ou à la dernière connue : après un réveil, l'annonce peut tarder.

## Routes

### Appareils

`GET /api/stream/info` porte `wake_pass`, ou `null` (invitation, droit « Regarder » seul, page servie par le relais, registre des droits abîmé, Station sans certificat). Champ absent : Station d'avant.

```json
"wake_pass": { "id": "<64 hexadécimaux>", "ticket": "…", "by": null, "changes": 0, "computers": ["…"], "networks": ["…"] }
```

`changes` : combien de fois « Réveillé par » a changé. Pour un appareil de confiance seulement : `computers`, ceux que cet appareil lui a déjà présentés ou qu'on a oubliés, et `networks`, l'empreinte de ses réseaux.

`POST /api/wake` `{"id", "pass"}`, à la Station allumée, sur le réseau ou par le tunnel des apps. Tout autre champ fait refuser la demande.

| Réponse | |
|---|---|
| `200 {"sent": true, "by", "name"}` | partie, rien de plus |
| `400 bad_request` | demande illisible |
| `403 not_trusted`, `no_right` | pas de droit ici |
| `403 off`, `not_allowed` | coupé dans les réglages, pour tous ou pour celui-là |
| `404 unknown_computer` | inconnu, ou laissez-passer refusé : la même réponse |
| `409 other_network` | pas sur le même réseau en ce moment |
| `429 too_soon` | `retry_after` |
| `503 failed` | rien n'est parti |
| `503 rights_unsure` | registre des droits abîmé ou illisible |

`POST /api/wake/computers/{id}` : « Réveiller » dans Admin. Session d'Admin, mêmes réponses.

### Réglages (`/api/computer`, [droits.md](droits.md))

`waking` de `GET /api/computer` (`null` : cette Station ne peut pas) : `id`, `others`, `by`, `last` (dernière demande : `name`, `by`, `at`, `back_after` en secondes, `null` tant que l'ordinateur n'est pas revenu) et `computers` : `id`, `name`, `allowed`, `from_here` (il a dit comment le réveiller), `wakes_this` (il peut réveiller celui-ci) et `code`, pourquoi non : `not_seen`, `unreachable`, `off`, `not_allowed`, `other_network`, `other_chosen` (« Réveillé par » un autre), `card` (il n'a pas pu vérifier la carte de celui-ci), `too_old`. `forgotten` (`id`, `name`) : ceux qu'on a oubliés ; `PUT` avec `"allowed": true` les reprend.

`PUT /api/computer/wake/others` `{"enabled"}` ; `PUT /api/computer/wake/by` `{"computer": id ou null, "changes"}` (`changes`, facultatif : celui du billet quand le choix a été fait ; `409 changed` si un autre a été fait depuis) ; `PUT /api/computer/wake/computers/{id}` `{"name", "allowed"}` ; `DELETE` du même.

### Entre Stations

`POST /api/wake/station` : la déclaration signée. Sans compte, du réseau local seulement, jamais par le relais. Réponse : `{"can", "code"}` ; `409 outdated` : une plus récente a déjà été reçue.

## Dans le cœur

- `wake::run(cartes, ailleurs)` : tout le réveil. `ailleurs` : les autres ordinateurs « Hors de chez vous », chacun par sa route du relais ; le cœur les interroge à ce moment-là, même vus sur le réseau un peu plus tôt. Tous à la fois, et il rend la main dès que l'un dit « envoyé » ; au pire 8 s chez soi, 16 s hors de chez soi, et 8 s de plus quand un choix de « Réveillé par » attend. Rend un `Outcome` : `sent()`, `by`, `text(langue)` (pendant l'attente), `silent(langue, nom)` (l'ordinateur n'est pas revenu). Hors du fil de l'interface.
- `wake::from(cartes, console)` : « Essayer le réveil ». Cet ordinateur-là envoie la demande, lui seul, quel que soit « Réveillé par » ; rien ne part de l'appareil. 16 s au plus.
- L'app **garde les cartes telles quelles**, `pass` compris, et ne l'écrit jamais dans un journal.
- Le cœur retient seul les ordinateurs qui viennent de répondre à `info` (3 minutes) et les présente entre eux. Hors de chez soi, une app ne demande au relais que leur présence : d'où `ailleurs`.
- « Réveillé par », ordinateur endormi : `wake::choose(cartes, by)` (garder les cartes rendues), `wake::choice_json` (quoi montrer), `wake::remember(cartes)` au lancement de l'app. L'enregistrement au retour se fait seul.
- Réglages : `computer::Waking::read`, `Console::set_wakes_others`, `set_woken_by`, `set_wakes`, `forget_wake_computer`.

## Entre versions

| | Ce qui se passe |
|---|---|
| App d'avant | ignore `wake_pass` et envoie elle-même, comme avant |
| Station allumée d'avant | l'app le dit (« Mettez à jour KyberNow Station sur {nom}… ») et envoie elle-même |
| Station allumée à jour, mais pas pour cet appareil | l'app le dit aussi, sans parler de mise à jour |
| Station endormie d'avant | pas de billet : l'app le dit et envoie elle-même |
| Relais, quelle que soit sa version | rien ne change pour lui |

## Où cela marche

| | Envoie pour un autre | Se fait réveiller |
|---|---|---|
| Station Windows, Mac, Linux | oui | oui, si le système et la carte le permettent |
| Apps Link : Mac, iPhone, iPad, Apple TV, Windows, Android, Linux, Raspberry Pi, LG | demandent | |
| Client web | non : il est servi par un ordinateur allumé et ne connaît que lui | |

Pour qu'un ordinateur se réveille : en veille plutôt qu'éteint, relié par un câble de préférence, réveil par le réseau permis (Admin, page Système).

## Essais

Faits : tests unitaires et par les vrais routeurs, sur un réseau simulé (chaque rôle des deux côtés, par le réseau, le tunnel et une page du relais ; droit retiré ; même plage derrière un autre routeur ; déclarations changées, signées d'une autre clé, ou destinées à une autre Station, trop anciennes, ou d'une autre carte ; présentations retirées, oubliées, périmées ; deux Stations qui ne peuvent rien l'une pour l'autre, et se taisent ; limites), une vraie liaison TLS entre deux Stations sur la boucle locale, et le cœur face à de fausses Stations, anciennes comprises. **Aucun vrai ordinateur n'a encore été réveillé ainsi.** À essayer : [ROADMAP.md](../ROADMAP.md).
