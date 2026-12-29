# KyberNow Admin : les pages de la version 0.90

[English](admin.en.md) · Français

Admin est la page de réglage de la Station, dans le navigateur. Ses écrans suivent les maquettes de `docs/refonte-0.90/cristal` (`admin.js`, `portail.js`). Le quotidien (écrans, son, prêt) se règle aussi dans KyberNow Link, depuis un appareil de confiance ([droits.md](droits.md)) : Admin garde tout, parce qu'il marche sans aucun appareil.

## Où est passé chaque réglage

| Avant la 0.90 | Maintenant | Adresse |
|---|---|---|
| Vue d'ensemble | Accueil : état, demande d'accès, session en cours, qui a accès, chemin, sécurité, événements | `#/` |
| Appareils Link : liste, rôle, app au début, sessions, oublier | Accès | `#/acces` |
| Appareils Link : QR code et lien, demande par code, « Inviter un appareil… » | Accès, « Ajouter un appareil », « Inviter à distance » | `#/acces/ajouter`, `/code`, `/lien`, `/invite` |
| Appareils Link : invitations en cours | Accès, plus bas dans la page | `#/acces` |
| Compte KyberNow | Accès, « Comptes et prêt » | `#/acces/compte` |
| Utilisateurs | Accès, « Comptes et prêt » | `#/acces/utilisateurs` |
| Système : mot de passe d'Admin | Sécurité | `#/securite/mot-de-passe` |
| Prêt : amis, créneaux, derniers prêts, lien | Accès, « Prêt » | `#/acces/pret`, `/nouveau`, `/<ami>`, `/<ami>/lien` |
| Prêt : état, code pour une séance, demande, reprise, apps permises, Steam, prénom, durée, couper | « Prêter maintenant » (depuis l'accueil et Prêt) | `#/acces/pret/maintenant` |
| Vue d'ensemble : aperçu de l'écran, session en détail, dernière session | Accueil, plus bas dans la page | `#/` |
| Vue d'ensemble : partager un écran, invités, manettes et clavier | « Montrer un écran » | `#/partage` |
| Vue d'ensemble : fil d'activité | « Tous les événements », par type et par jour | `#/evenements` |
| Appareils Link : « Hors de chez vous », relais | Réseau | `#/reseau` |
| Appareils Link : Admin à distance et ses clés | Sécurité, « Admin à distance » | `#/securite`, `#/securite/cles` |
| Appareils Link : jeux et apps à l'accueil de Link | Dépannage, « Image et son » | `#/depannage/image` |
| Image et son : écran virtuel, HDR, son, commandes | Dépannage, « Image et son » | `#/depannage/image` |
| Image et son : micro virtuel | Dépannage, « Réglages avancés » | `#/depannage/avance` |
| Enregistrements | Dépannage, « Enregistrements » | `#/depannage/videos` |
| Système : réveil des ordinateurs, carte réseau, adresses, ports | Réseau | `#/reseau` |
| Système : mises à jour, canal, veille, démarrage, icône, langue, carte graphique | Dépannage, « Station et mises à jour » | `#/depannage/ordinateur` |
| Système : redémarrer, arrêter, revenir en arrière | Dépannage | `#/depannage` |
| Système : journaux, niveau de détail | Dépannage, « Journal » | `#/depannage/journal` |
| Système : encodeur, capture, PyroWave, débit minimum, port, fichier | Dépannage, « Réglages avancés » | `#/depannage/avance` |

Toutes les anciennes adresses, onglets compris (`#/appareils`, `#/image-son/son`, `#/settings`…), ouvrent la page qui les a reprises (`routes.ts`).

## Ce que la page garantit

- **« Accepter » vise l'appareil montré** : une carte par demande, avec son code, son système, son adresse et le temps qui lui reste. Une demande garde sa place tant qu'elle vit ; un clic au moment où une autre prend sa place ne compte pas. Un nouveau code est une nouvelle demande, à accepter à nouveau. L'étape des droits ne s'ouvre qu'après avoir comparé le code.
- **Une Station figée se voit** : une lecture attend 15 s au plus (l'état, 5 s), une écriture 3 min, puis « La Station ne répond pas » ; installer une mise à jour, qui télécharge d'abord, n'a pas de délai.
- **Ce qu'on tape dans « Réglages avancés » se garde** d'une page à l'autre tant qu'on reste connecté (`drafts.svelte.ts`).
- **Une question se pose sur place**, sous la commande, jamais dans une fenêtre du navigateur (`Confirm.svelte`).
- **Une Station plus ancienne ou plus récente** : une partie absente de la réponse d'Admin ne se montre pas. Aucune route n'a changé ; `POST /api/login` ajoute `left` (essais restants) et `seconds` (attente) à son refus.
- **Aucun droit ne change** : la Station décide et vérifie, la page montre sa réponse.
- **Ce qu'une Station ne sait pas encore faire ne se montre pas** : la connexion directe (`relay.direct`), le choix du pilote des manettes (`computer.pads`) et l'état en ligne d'un autre ordinateur (`waking.computers[].online`) apparaissent quand la réponse d'Admin les porte.
- **La page ne charge que ses fichiers** : une politique de sécurité stricte (`assets.rs`) interdit tout autre site et tout code écrit dans la page.
- Français et anglais, clair et sombre selon le système, clavier, lecteur d'écran, 320 points de large, mouvement réduit.

## Le code

`server/web/src/admin` : une page par fichier, `routes.ts` (adresses), `nav.svelte.ts` (la page suit l'adresse), `data.svelte.ts` (ce qui vient d'Admin, relu tant que la page est visible), `look.ts` (ce qu'on écrit d'un appareil ou d'un moment), `admin.css` (les pages des maquettes). Composants communs : `apps/cristal`. Textes : `apps/core/src/i18n/ecrans/admin.*.json`, et `cristal` dans `server/web/src/lib/i18n` pour ce que les maquettes ne montrent pas.

Ce que les pages garantissent, joué dans Chrome : `node server/web/tests/comportement.mjs`. Comparer aux maquettes : `cd tests/maquettes && node banc.mjs essaie admin`. La vitrine (`vitrine.ts`, `vitrine-scenes.ts`) donne aux vraies pages de fausses réponses ; elle n'est jamais livrée.
