# Relais privé, SSO et changement de compte

[English](relais-prive-et-sso.en.md) · Français

Cadrage. État : **validé par l'auteur le 02/12/2026** ; parties 1 et 2 codées le 02/12/2026 (relais : `src/accounts/sso.rs`, `web/sso_pages.rs`, migration 12) ; partie 3 : relais, tunnel et Admin codés le 02/12/2026 (`tunnel/src/device.rs`, `src/approval.rs`, `src/gestion.rs`), cœur et apps à suivre ; d'après le retour d'un hôtelier qui héberge son relais (postes de réception partagés, habitué à Parsec). Les règles d'interface passeront dans [link-ui.md](link-ui.md) une fois validées ; les comptes restent décrits dans [comptes.md](comptes.md).

## Décisions de l'auteur (02/12/2026)

| Sujet | Décision |
|---|---|
| Connexion tierce | **SSO OIDC configurable par relais** (Entra ID, Google Workspace, Keycloak, Authentik…) : « Se connecter avec {fournisseur} » sur les pages du relais. Rien sur share.kybernow.app (pas de Google ni d'Apple grand public : l'App Store imposerait Sign in with Apple) |
| « Un autre relais… » | Les apps **joignent d'abord le relais** et disent ce qu'il est, comme les installateurs (« Relais joint »), puis la connexion habituelle |
| Relais sans comptes | Mode **appareils approuvés** : chaque nouvel appareil attend l'accord du gestionnaire du relais |
| Poste partagé | **« Changer de compte »** à l'accueil et dans le menu de l'icône ; pas de réglage « Poste partagé » |

## 1. « Un autre relais… » vérifié

Aujourd'hui, l'app lit seulement l'adresse puis ouvre la page de connexion ; un relais sans comptes ou éteint ne se découvre qu'après. Désormais, toutes les apps (Mac, iPhone, iPad, Apple TV, Windows, Android, Android TV, Linux, LG) font comme les installateurs de la Station.

- **Le cœur** : `account::probe(relais) -> RelayProbe { version, accounts, approval, sso }`, par `GET /v1/health`, qui dit désormais `accounts` (vrai ou faux), `approval` (appareils approuvés) et `sso` (les noms des fournisseurs). Un relais d'avant ne les dit pas : `accounts` se lit alors par `GET /v1/keys`, comme les installateurs. Empreinte d'un relais signé par lui-même : comme pour le reste des appels du cœur.
- **Le champ** « Relais » vérifie pendant la frappe (450 ms après la dernière touche, comme l'installateur) :

| État | Texte | « Continuer » |
|---|---|---|
| en cours | « Vérification… » | inactif |
| comptes | « Relais joint · version {version} · comptes activés » | actif : connexion habituelle |
| sans comptes | « Relais joint · version {version} · sans comptes » et l'aide « Ce relais n'a pas de comptes KyberNow. Vos ordinateurs s'en servent par leur Station (Admin › Hors de chez vous). » | inactif ; avec les appareils approuvés : « Demander l'accès » (section 3) |
| muet | « Le relais ne répond pas. » | inactif |
| autre chose | « Ce n'est pas un relais KyberNow. » | inactif |
| adresse | « Adresse du relais illisible. » | inactif |

- Le code des téléviseurs (Apple TV, Android TV, LG, Linux en mode salon) passe par la même vérification avant d'afficher son code.
- Le retour `erreur=sans_comptes` de la 0.11.10 reste, pour une app d'avant et pour un relais qui coupe ses comptes entre-temps.

## 2. SSO OIDC par relais

Le gestionnaire d'un relais branche le fournisseur d'identité de son entreprise. Ses pages de connexion proposent « Se connecter avec {fournisseur} » au-dessus du formulaire ; les apps n'ont rien de nouveau à faire (la connexion se fait déjà dans le navigateur du système).

- **Réglages** (`relay.toml`, un bloc par fournisseur ; avec docker compose, un fournisseur par `.env`) :

```toml
[[accounts.sso]]
name = "Hôtel Les Lignes"                    # le bouton : « Se connecter avec Hôtel Les Lignes »
issuer = "https://login.microsoftonline.com/<locataire>/v2.0"
client_id = "…"
client_secret_file = "/config/sso_secret"
domains = ["leslignes.fr"]                   # adresses acceptées ; vide : toutes
only = false                                 # vrai : plus de mot de passe pour ces domaines
```

  `.env` : `SSO_NAME`, `SSO_ISSUER`, `SSO_CLIENT_ID`, `SSO_DOMAINS`, `SSO_ONLY` ; le secret dans `config/sso_secret` (pas un secret du compose : un relais mis à jour sans ce fichier ne démarrerait plus). Adresse de retour à déclarer chez le fournisseur : `https://<relais>/compte/sso/retour`.
- **Échange** : code d'autorisation avec PKCE (S256), `state` et `nonce` ; découverte par `/.well-known/openid-configuration` et clés par son `jwks_uri` (gardées une heure, relues si une clé est inconnue) ; jeton d'identité vérifié (signature RS256 ou ES256 par ring, déjà dans le relais pour les passkeys ; `iss`, `aud`, `exp`, `nonce`). Le relais n'appelait jusqu'ici aucun service en HTTPS : un petit client (hyper, tokio-rustls, autorités de webpki-roots), limité au fournisseur réglé, 10 s au plus.
- **Le compte** : une identité externe (`iss`, `sub`) par compte, table nouvelle (migration 12). Première connexion : l'adresse du jeton doit être vérifiée (`email_verified` ; Entra ID, qui ne le dit pas, seulement avec `domains` réglé : sans eux, l'administrateur d'un autre annuaire pourrait se donner n'importe quelle adresse) et dans `domains` ; un compte de même adresse y est lié, sinon un compte vérifié est créé, sans mot de passe (« Mot de passe oublié ? » lui en donne un, sauf `only`). Ni SMTP ni inscription nécessaires.
- **Double authentification** : celle du fournisseur compte ; la session s'ouvre entière, comme avec une passkey.
- **Changer de compte** (section 4) : l'app demande `prompt=select_account` au fournisseur, pour ne pas reprendre en silence la personne d'avant.
- **Hors champ** : rattacher d'office aux organisations (groupes du fournisseur), SAML, connexion tierce sur share.kybernow.app.

## 3. Appareils approuvés (relais privé)

Un relais, avec ou sans comptes, peut demander que chaque nouvel appareil soit accepté par son gestionnaire avant de passer par lui. Coupé au départ ; `[access] approval = true` (`RELAY_APPROVAL=on` dans `.env`).

- **Une identité d'appareil** : aujourd'hui, une app ne présente au relais qu'un jeton tiré au hasard à chaque tunnel. Chaque app crée une clé Ed25519 à elle (gardée dans le trousseau du système : Trousseau, Keystore d'Android, magasin de Windows, fichier réservé sur Linux), et le message `Hello` du tunnel la présente avec une signature sur `kn-appareil/1`, l'hôte du relais et le jeton du tunnel, et le nom de l'appareil. Le relais en tire le **code de l'appareil**, huit signes (« KQ7M-4XPA »), le même partout. Les Stations ont déjà une clé : leur code vient d'elle.
- **Le contrôle** : à l'arrivée d'une app ou d'une Station inconnue ou en attente, le relais refuse avec un refus nouveau, `approval_pending` (ou `approval_denied`), et note la demande : code, nom, type (app ou Station), version, adresse IP, date. Les invités d'un partage (code ou lien, navigateur compris) passent : c'est l'hôte, déjà accepté, qui les fait entrer.
- **Le gestionnaire** :
  - en ligne de commande : `kybernow-relay appareils` (`liste`, `accepter <code>`, `refuser <code>`, `retirer <code>`) ;
  - sur une page du relais, `/gestion` : les demandes en attente, les appareils acceptés, refusés ; protégée par le mot de passe du gestionnaire (`config/gestion`, comparé en temps constant, 10 essais par quart d'heure), ou, avec les comptes, réservée aux comptes listés dans `managers`. Le journal du relais note chaque nouvelle demande, avec la commande à taper (pas d'e-mail pour l'instant).
  - Les décisions sont gardées dans `data/appareils.db` (SQLite, même sauvegarde que les comptes).
- **Dans les apps** :
  - à la connexion par ce relais, les textes du cœur (`RelayError`) : « Ce relais attend l'accord de son gestionnaire pour cet appareil. Code de l'appareil : {code}. » ; refusé : « Le gestionnaire de ce relais a refusé cet appareil. » ; une app sans clé : « Ce relais n'accepte que les appareils approuvés : mettez KyberNow Link à jour. » ;
  - « Un autre relais… » sur un relais sans comptes avec appareils approuvés : « Demander l'accès » envoie la demande (`POST /v1/appareils`, même signature), puis l'app montre le code et « En attente de l'accord du gestionnaire… », relit toutes les 5 s pendant 10 minutes, et dit « Accès accordé. » ;
  - une app d'avant (sans clé) est refusée dans ce mode ; elle affiche son message de refus générique ; « Code de cet appareil : {code} » dans les réglages de l'app (Comptes) ;
  - Admin d'une Station en attente : « Relais injoignable (en attente de l'accord du gestionnaire, code {code}) ».

## 4. Changer de compte

Pour un poste partagé : passer d'une personne à l'autre sans quitter l'app.

- **Accueil** : avec un compte, le bouton du compte reste (aujourd'hui il disparaît) et montre son nom ; son menu : « Changer de compte », « Gérer le compte », « Se déconnecter ».
- **Menu de l'icône** (Windows, Mac ; Linux n'en a pas) : une ligne « Compte : {nom} » avec les mêmes trois actions.
- **« Changer de compte »** : se déconnecte du compte (sans la confirmation de « Se déconnecter » : l'action dit déjà ce qu'elle fait), puis ouvre tout de suite la connexion sur le même relais. Avec plusieurs comptes, on choisit d'abord lequel remplacer.
- **Pas de reprise silencieuse** : l'adresse de connexion porte `changer=1`. Le relais y montre toujours le formulaire, même si le navigateur a encore la session de la personne d'avant (« Vous êtes connecté en tant que {nom}. » avec « Utiliser un autre compte », qui ferme cette session dans le navigateur) ; avec le SSO, `prompt=select_account`.

## 5. Dernier relais

Retour du même hôtelier (02/12/2026) : se déconnecter le soir et se reconnecter le matin sans retaper l'adresse du relais ni garder sa page ouverte.

- L'app **retient le relais du dernier compte connecté**, sur cet appareil seulement (jamais synchronisé, aucun secret : l'adresse seule). Il est noté à chaque connexion réussie, quel que soit le relais.
- Sans compte connecté, **quand ce relais n'est pas share.kybernow.app**, le bouton principal « Connecter un compte » devient **« Se connecter à {relais} »** / “Sign in to {relay}” (l'adresse telle que tapée, port compris), à l'accueil et sur le bouton du compte ; il ouvre directement la connexion sur ce relais (fenêtre du système, ou le code sur un téléviseur), sans repasser par le choix du relais.
- « Un autre relais… » reste à portée comme avant, et le choix du relais propose share.kybernow.app : une connexion réussie ailleurs remplace le relais retenu (sur share.kybernow.app, le bouton redevient « Connecter un compte »).
- Avec le SSO du relais et une session encore ouverte chez le fournisseur, la page du relais n'a plus qu'un bouton : « Se connecter avec {fournisseur} ».
- Relais : un `docker-compose.yml` plus ancien que l'image ne lui passe pas les réglages SSO_*, RELAY_APPROVAL et RELAY_MANAGERS de `.env` (la mise à jour de la nuit reprend l'image, jamais le compose). Le compose porte sa révision (`KN_RELAY_COMPOSE`) ; plus ancienne que celle de l'image, le journal du relais le dit au démarrage.

## Ordre proposé

1. Vérification du relais (cœur, `/v1/health`, toutes les apps) et « Changer de compte » : peu de risques, utile tout de suite.
2. SSO OIDC (relais seul).
3. Appareils approuvés (relais, tunnel, cœur, toutes les apps, Admin) : le plus gros morceau, avec une nouvelle version du protocole du tunnel.

## Questions tranchées (02/12/2026)

1. La page `/gestion` sans comptes : protégée par le mot de passe du gestionnaire ; avec les comptes, par les comptes de `managers`.
2. Les Stations attendent l'accord comme les apps : un relais vraiment privé.
