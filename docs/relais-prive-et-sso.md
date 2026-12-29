# Relais privé, SSO et changement de compte

[English](relais-prive-et-sso.en.md) · Français

Cadrage. État : **validé par l'auteur le 02/12/2026** ; parties 1 et 2 codées le 02/12/2026 (relais : `src/accounts/sso.rs`, `web/sso_pages.rs`, migration 12) ; partie 3 : relais, tunnel et Admin codés le 02/12/2026 (`tunnel/src/device.rs`, `src/approval.rs`, `src/gestion.rs`), cœur et apps à suivre ; partie 6 (SSO et comptes, retours du 03/12) décidée le 08/12/2026 et codée dans le relais le 08/12/2026 (migration 13) ; d'après le retour d'un hôtelier qui héberge son relais (postes de réception partagés, habitué à Parsec). Les règles d'interface passeront dans [link-ui.md](link-ui.md) une fois validées ; les comptes restent décrits dans [comptes.md](comptes.md).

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
only = false                                 # vrai : plus de mot de passe pour ces domaines ; un seul
                                             # fournisseur en `only` : /compte/connexion part directement chez lui
                                             # (?motdepasse=1 : la page entière, pour les comptes hors domaines)
strict = true                                # faux : saute la vérification des domaines — toute adresse
                                             # vérifiée par le fournisseur est acceptée (SSO_STRICT=off)
```

  `.env` : `SSO_NAME`, `SSO_ISSUER`, `SSO_CLIENT_ID`, `SSO_DOMAINS`, `SSO_ONLY`, `SSO_STRICT` (vrai par défaut ; à `off`, toute adresse vérifiée par le fournisseur est acceptée, même hors de `domains`, qui ne sert plus qu'à `only` et à Entra ID, dont l'annuaire n'est cru que dans ces domaines) ; le secret dans `config/sso_secret` (pas un secret du compose : un relais mis à jour sans ce fichier ne démarrerait plus). Adresse de retour à déclarer chez le fournisseur : `https://<relais>/compte/sso/retour`.
- **Échange** : code d'autorisation avec PKCE (S256), `state` et `nonce` ; découverte par `/.well-known/openid-configuration` et clés par son `jwks_uri` (gardées une heure, relues si une clé est inconnue) ; jeton d'identité vérifié (signature RS256 ou ES256 par ring, déjà dans le relais pour les passkeys ; `iss`, `aud`, `exp`, `nonce`). Le relais n'appelait jusqu'ici aucun service en HTTPS : un petit client (hyper, tokio-rustls, autorités de webpki-roots), limité au fournisseur réglé, 10 s au plus.
- **Le compte** : une identité externe (`iss`, `sub`) par compte, table nouvelle (migration 12). Première connexion : l'adresse du jeton doit être vérifiée (`email_verified` ; Entra ID, qui ne le dit pas, seulement avec `domains` réglé : sans eux, l'administrateur d'un autre annuaire pourrait se donner n'importe quelle adresse) et dans `domains` ; un compte de même adresse y est lié, sinon un compte vérifié est créé, sans mot de passe (« Mot de passe oublié ? » lui en donne un, sauf `only`). Ni SMTP ni inscription nécessaires.
- **Double authentification** : celle du fournisseur compte ; la session s'ouvre entière, comme avec une passkey. Depuis le 08/12, c'est la **session** qui vaut double authentification, pas le compte (section 6).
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

## 6. SSO et comptes (retours du 03/12, décidé le 08/12/2026)

Retours d'un gestionnaire qui héberge son relais avec un SSO Authentik : un administrateur connecté par le fournisseur a dû créer une passkey inutile ; « Se déconnecter » dans l'app puis « Se connecter à relais… » reprenait le compte d'avant sans rien demander ; un compte à mot de passe ne pouvait pas se lier à une identité du fournisseur d'une autre adresse ; le gestionnaire n'avait pas la liste des comptes. Codé dans le relais le 08/12/2026 (migration 13) ; **jamais essayé avec un vrai fournisseur** (essais avec un faux fournisseur, `web/tests/sso_comptes.rs`).

### Une session SSO vaut double authentification

- La double authentification (droits de Propriétaire et d'Administrateur d'une famille ou d'une équipe, droit Administrer, déplacer un ordinateur, « Pour bien démarrer » de la console) se lit sur **la session**, plus seulement sur le compte : une session de navigateur ouverte par le SSO la vaut, comme une session d'appareil (une app) approuvée depuis une telle session. Une session ouverte par mot de passe reste comme avant : il faut un TOTP ou une passkey.
- Hors de toute session (le créateur d'un lien d'accès, le ménage des réglages synchronisés) : un compte lié à un fournisseur la vaut, puisqu'il se connecte avec.
- « Compte et sécurité » : « Compte protégé » dans une session SSO ; la console ne demande plus de passkey.
- **Admin à distance** (une confirmation à chaque ouverture) : pour un compte lié à un fournisseur, « Confirmer avec {fournisseur} » à côté de « Confirmer avec une passkey » (la passkey reste possible). Le navigateur part chez le fournisseur avec `prompt=login` et `max_age=300` ; au retour, `auth_time` doit dater du départ (2 minutes de marge) et l'identité être celle liée au compte ; la session note la confirmation, qui vaut **une** ouverture dans les 5 minutes : « Connexion confirmée avec {fournisseur}. », puis « Ouvrir Admin ». Un fournisseur qui ne redemande pas : « Le fournisseur n'a pas redemandé la connexion : recommencez, ou confirmez avec une passkey. » ; une autre identité : « Ce n'est pas l'identité {fournisseur} liée à votre compte. »

### Déconnexion = KyberNow + SSO

- **L'app se déconnecte** (« Se déconnecter », « Changer de compte » : le cœur appelle déjà `POST /v1/devices/revoke`, rien de nouveau dans les apps) : le relais ferme aussi la session web qui avait approuvé cet appareil (fenêtre du système ou code d'un téléviseur ; notée sur l'appareil à l'approbation). Son empreinte reste jusqu'à son échéance : quand ce navigateur revient avec ce cookie, il est oublié et la page de connexion s'affiche (formulaire, « Se connecter avec {fournisseur} »), jamais une reprise silencieuse. C'était le bug de « Se connecter à relais.xxx:9443 ».
- **Ce navigateur se reconnecte pour de bon** : un rappel (cookie `__Host-kn_reconnexion`, un an au plus) est posé à chaque déconnexion, de l'app ou des pages ; avec lui, « Se connecter avec {fournisseur} » envoie `prompt=login` (avec `select_account` pour « Changer de compte »). Il tombe à la connexion suivante réussie.
- **« Se déconnecter » sur les pages du relais** : la session se ferme ; ouverte par le SSO, le navigateur passe ensuite chez le fournisseur (`end_session_endpoint` de sa découverte, `id_token_hint`, `client_id`, `post_logout_redirect_uri` = `https://<relais>/compte/connexion?lang=…`), qui le ramène à la page de connexion ; « Vous êtes déconnecté de KyberNow ; {fournisseur} vous déconnecte à son tour. » Un fournisseur sans `end_session_endpoint` : la page de connexion directement. L'adresse de retour après déconnexion est **à déclarer chez le fournisseur** (Authentik : dans le fournisseur OAuth2/OpenID, avec l'adresse de retour `…/compte/sso/retour`).

### « Lier à {fournisseur} »

- « Compte et sécurité », section Sécurité : une ligne par fournisseur du relais. Pas lié : « Pas lié. Liez votre identité {fournisseur} pour vous connecter avec, même si son adresse est une autre. » et « Lier à {fournisseur} » ; lié : « Lié : vous pouvez vous connecter avec {fournisseur}. » et « Délier ».
- **Lier** : le navigateur part chez le fournisseur (`prompt=login select_account`) ; au retour, l'identité (`iss`, `sub`) est liée au compte connecté, quelle que soit son adresse (« Votre compte est lié à {fournisseur} : vous pouvez vous connecter avec. »). Une identité déjà liée à un autre compte est refusée : « Cette identité {fournisseur} est déjà liée à un autre compte. » La liaison par même adresse à la première connexion (section 2) reste.
- **Délier**, seulement s'il reste un moyen de se connecter (un mot de passe utilisable, une passkey, ou un autre fournisseur lié) : « Votre compte n'est plus lié à {fournisseur}. » ; sinon : « Ajoutez d'abord un mot de passe ou une passkey : sans {fournisseur}, vous ne pourriez plus vous connecter. »

### Les comptes du relais, pour son gestionnaire

- **`/gestion`** existe dès que le relais a des comptes ou des appareils approuvés : l'accueil (les ordinateurs reliés, ceux où passe une session, les demandes en attente), « Appareils », « Comptes », « Équipes », « SSO » (« Essayer la connexion » suit le vrai chemin chez le fournisseur, sans ouvrir de session ni créer de compte) et « Version ». Un ordinateur personnel n'y a pas de nom, seulement le code de l'appareil ; une famille n'y paraît pas. Même entrée partout : le mot de passe du gestionnaire (`config/gestion`) ou un compte de `managers`.
- La liste : nom, adresse, « SSO » ou « Mot de passe ou passkey », « Connecté il y a {durée} » / « Connecté le {date} » / « Jamais connecté », « Suspendu ».
- **Suspendre** (réversible) : sessions web et d'appareil fermées, connexion refusée (mot de passe, passkey, SSO) avec « Ce compte est suspendu par le gestionnaire de ce relais. Demandez-lui de le réactiver. » ; ordinateurs, droits et données gardés. **Reprendre** le rouvre.
- **Supprimer…** : une page de confirmation (« Supprimer ce compte ? », ce qui part, « Supprimer définitivement », « Annuler »), puis les mêmes effets que « Supprimer le compte » de la personne : tout est effacé, ses ordinateurs sont détachés et prévenus, l'e-mail « Compte supprimé » part (si le relais envoie des e-mails).
- **Rendre la gestion de ses équipes** (29/12/2026), sur un compte dont le mot de passe a été refait par e-mail et dont la passkey d'avant est attendue ([comptes.md](comptes.md)) : la même confirmation, un e-mail au compte, une ligne au journal.
- **Retirer l'application de codes** (29/12/2026), sur les comptes qui en ont une : une confirmation (« Vérifiez d'abord, autrement que par e-mail, que la demande vient bien de cette personne. »), puis l'application, ses codes de secours et les navigateurs de confiance partent ; un e-mail au compte, une ligne au journal. Mot de passe, passkeys, sessions, ordinateurs et droits ne changent pas. C'est la seule façon de l'ôter sans son code ni le compte ouvert : l'e-mail n'y suffit jamais.
- Un compte de `managers` ne change rien ici à lui-même : « Vous ne pouvez pas changer votre propre compte ici. » Entré par le mot de passe du gestionnaire, qui n'est celui d'aucun compte, on les change tous, le sien compris. Tant que sa passkey d'avant est attendue, un compte de `managers` n'entre pas, sauf par une session ouverte par le SSO.
- **En ligne de commande**, comme `appareils` : `kybernow-relay comptes liste`, `suspendre <adresse>`, `reprendre <adresse>`, `verifier <adresse>` (« Rendre la gestion de ses équipes », aussi pour un gestionnaire seul qui a perdu sa passkey), `supprimer <adresse> --oui`. Depuis la ligne de commande, les ordinateurs d'un compte supprimé l'apprennent à leur prochaine connexion, et aucun e-mail ne part.
- Dernière connexion : notée à chaque connexion réussie ; pour les comptes d'avant la migration 13, reprise du journal.

### Textes

| Où | Français | English |
|---|---|---|
| Admin à distance | « Confirmer avec {fournisseur} » ; « Connexion confirmée avec {fournisseur}. » ; « Le fournisseur n'a pas redemandé la connexion : recommencez, ou confirmez avec une passkey. » ; « Ce n'est pas l'identité {fournisseur} liée à votre compte. » | “Confirm with {provider}”; “Sign-in confirmed with {provider}.”; “The provider didn't ask you to sign in again: start again, or confirm with a passkey.”; “This isn't the {provider} identity linked to your account.” |
| Vers le fournisseur | « Vers {fournisseur} » ; « Connectez-vous chez votre fournisseur d'identité ; vous revenez ici ensuite. » ; « Continuer » | “To {provider}”; “Sign in at your identity provider; you come back here afterwards.”; “Continue” |
| Se déconnecter | « Déconnexion » ; « Vous êtes déconnecté de KyberNow ; {fournisseur} vous déconnecte à son tour. » | “Signing out”; “You're signed out of KyberNow; {provider} signs you out in turn.” |
| Sécurité | « Pas lié. Liez votre identité {fournisseur} pour vous connecter avec, même si son adresse est une autre. » ; « Lier à {fournisseur} » ; « Lié : vous pouvez vous connecter avec {fournisseur}. » ; « Délier » | “Not linked. Link your {provider} identity to sign in with it, even if its address is a different one.”; “Link to {provider}”; “Linked: you can sign in with {provider}.”; “Unlink” |
| Avis | « Votre compte est lié à {fournisseur} : vous pouvez vous connecter avec. » ; « Votre compte n'est plus lié à {fournisseur}. » ; « Cette identité {fournisseur} est déjà liée à un autre compte. » ; « Ajoutez d'abord un mot de passe ou une passkey : sans {fournisseur}, vous ne pourriez plus vous connecter. » ; « Ce compte est suspendu par le gestionnaire de ce relais. Demandez-lui de le réactiver. » | “Your account is linked to {provider}: you can sign in with it.”; “Your account is no longer linked to {provider}.”; “This {provider} identity is already linked to another account.”; “First add a password or a passkey: without {provider}, you couldn't sign in any more.”; “This account is suspended by this relay's manager. Ask them to turn it back on.” |
| `/gestion` | « Accueil », « Appareils », « Comptes », « Équipes », « SSO », « Version » ; « Suspendre », « Réactiver », « Supprimer le compte » ; « Compte suspendu : ses sessions sont fermées. », « Compte réactivé : il peut se reconnecter. », « Compte supprimé. » | “Home”, “Devices”, “Accounts”, “Teams”, “SSO”, “Version”; “Suspend”, “Turn back on”, “Delete the account”; “Account suspended: its sessions are closed.”, “Account turned back on: it can sign in again.”, “Account deleted.” |

### Comment (relais)

- Migration 13 : `sessions.sso` (émetteur), `sessions.id_token`, `sessions.sso_confirmed_at` ; `devices.web_session`, `devices.sso` et de même sur `device_codes` ; table `ended_sessions` (empreinte, échéance) ; `accounts.suspended_at`, `accounts.signed_in_at` (reprise du journal).
- La double authentification : `Account::sso_session` (posé par la session du navigateur ou de l'appareil), lu par `Store::has_two_factor` ; `Store::account_at_rest` hors session.
- SSO : `sso::Ask` (`prompt`, `max_age`), `Identity::auth_time`, `Provider::logout_url` ; l'échange porte sa raison (`connexion`, `confirmer`, `lier`) dans son cookie signé.
- Essais : `web/tests/sso_comptes.rs` (faux fournisseur, faux navigateurs) ; jamais avec Authentik, Entra ID, Keycloak ou Google en vrai.

## Ordre proposé

1. Vérification du relais (cœur, `/v1/health`, toutes les apps) et « Changer de compte » : peu de risques, utile tout de suite.
2. SSO OIDC (relais seul).
3. Appareils approuvés (relais, tunnel, cœur, toutes les apps, Admin) : le plus gros morceau, avec une nouvelle version du protocole du tunnel.

## Questions tranchées (02/12/2026)

1. La page `/gestion` sans comptes : protégée par le mot de passe du gestionnaire ; avec les comptes, par les comptes de `managers`.
2. Les Stations attendent l'accord comme les apps : un relais vraiment privé.
