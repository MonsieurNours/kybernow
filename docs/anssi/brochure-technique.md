# KyberNow Link : brochure technique (moyens de cryptologie)

Pièce jointe à la déclaration. Produit : **KyberNow Link 0.11.8** pour iPhone, iPad (iOS 18 et suivants) et Apple TV (tvOS 18 et suivants). Fournisseur : Mathieu Requenna, entrepreneur individuel (Les Lignes Claires), SIREN 510 178 577. Logiciel gratuit, sources publiques sous licence AGPL-3.0 (https://github.com/MonsieurNours/kybernow).

## 1. Description

KyberNow Link affiche et commande à distance l'ordinateur de la personne, ou sa console PlayStation : image et son reçus, clavier, souris, manette, stylet, micro et caméra envoyés. La cryptologie protège la confidentialité, l'intégrité et l'authentification de ces échanges. L'app n'est ni un outil de chiffrement de fichiers, ni une messagerie, ni un VPN. L'utilisateur ne choisit ni les algorithmes ni les clés.

## 2. Fonctions de cryptologie

| Échange | Protocole | Confidentialité et intégrité | Clés et authentification |
|---|---|---|---|
| Image, son, entrées, entre l'app et l'ordinateur | QUIC (RFC 9000/9001), TLS 1.3 | Suites TLS 1.3 de rustls/ring : AES-128-GCM, AES-256-GCM, ChaCha20-Poly1305 | ECDHE (X25519, P-256, P-384) ; certificat de l'ordinateur épinglé par son empreinte SHA-256 |
| Réglages et association (KyberNow Admin) | HTTPS, TLS 1.3 ou 1.2 | TLS 1.3 : idem ; TLS 1.2 : suites ECDHE avec AES-GCM ou ChaCha20-Poly1305 | ECDHE ; certificat épinglé (SHA-256) |
| Tunnel vers le relais, hors de chez soi | QUIC ou TLS 1.3 sur TCP | Idem TLS 1.3 ; les échanges ci-dessus y passent chiffrés de bout en bout | Certificat public du relais ou empreinte ; signatures Ed25519 vérifiées |
| Compte KyberNow, nouvelles versions | HTTPS | Idem TLS | Autorités de certification publiques |
| Envoi d'un journal d'assistance | Dépôt chiffré sur le relais | AES-256-GCM | Clé aléatoire donnée par QR code, inconnue du relais |
| Console PlayStation : association et contrôle | Protocole de Sony | AES-128-CFB-128 | HMAC-SHA-256 ; clé tirée du code à 8 chiffres et de tables propres à la console |
| Console PlayStation : flux | Protocole de Sony (Takion) | AES-128-CTR ; GMAC tronqué à 4 octets | ECDH sur secp256k1 ; HMAC-SHA-256 |
| Envoi des associations à un autre appareil | Propre à KyberNow, sur le réseau local | AES-256-GCM | SPAKE2 (Ed25519) sur un code à 6 chiffres ; HMAC-SHA-256 |
| Stockage des secrets | Trousseau d'Apple | Fonction du système | Fonction du système |

## 3. Algorithmes et tailles

- **Symétriques** : AES 128 et 256 bits (GCM, CTR, CFB), ChaCha20-Poly1305 (256 bits).
- **Accord de clés** : X25519, P-256, P-384 (TLS) ; secp256k1 (consoles) ; SPAKE2 sur Ed25519.
- **Signatures vérifiées** : celles des certificats TLS (ECDSA, Ed25519, RSA) ; Ed25519 (relais).
- **Hachage et authentification** : SHA-256, SHA-384, HMAC-SHA-256, HKDF, GMAC.

Tous les algorithmes de chiffrement sont publiés. Deux assemblages ne sont pas des protocoles normalisés : ceux de la console (définis par Sony, repris pour l'interopérabilité d'après chiaki-ng, avec des tables de clés fixes) et l'envoi entre appareils (SPAKE2 puis AES-GCM). Aucun algorithme de chiffrement n'a été inventé pour KyberNow.

## 4. Mise en œuvre

| Composant | Version | Rôle |
|---|---|---|
| rustls | 0.23.31 | TLS 1.2 et 1.3 |
| ring | 0.17.14 | Primitives de TLS, signatures |
| quinn | 0.11.9 | QUIC |
| aes, aes-gcm | 0.8.4, 0.10.3 | Consoles, journal, envoi entre appareils |
| hmac, sha2, hkdf | 0.12.1, 0.10.9, 0.12.4 | Dérivation et authentification |
| k256 | 0.13.4 | ECDH des consoles |
| spake2 | 0.4.0 | Envoi entre appareils |

Versions relevées dans l'arbre de dépendances de la cible `aarch64-apple-ios`.

## 5. Gestion des clés

- Clés de session éphémères, créées par TLS ou QUIC, gardées en mémoire.
- Clé privée de l'ordinateur : sur l'ordinateur, jamais dans l'app ni sur le relais.
- Secrets de l'app (jetons, associations) : Trousseau d'Apple. Clé du journal : par envoi.
- Aucun séquestre, aucune clé de secours chez le fournisseur : il ne peut pas déchiffrer l'image ni les commandes.

## 6. Limites

L'app ne propose aucun réglage de cryptologie. Ses fonctions ne se modifient pas depuis l'app ; les sources étant publiques, un développeur peut les modifier et recompiler.
