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
| Prêt, « Hors de chez vous », Système | encore à leur ancien dessin, ouvertes depuis la nouvelle barre | `#/acces/pret`, `#/reseau`, `#/securite`, `#/depannage` |
| Image et son, Enregistrements, partager un écran, aperçu, couper un autre client | encore à leur ancien dessin, depuis Dépannage | `#/depannage/image`, `#/depannage/videos`, `#/partage` |
| Langue (colonne de gauche) ; « Accepter les comptes KyberNow » | en haut de Dépannage ; en haut de Sécurité | `#/depannage`, `#/securite` |
| Événements du jour | Accueil, et tous les événements | `#/evenements` |

Toutes les anciennes adresses, onglets compris (`#/appareils`, `#/image-son/son`, `#/settings`…), ouvrent la page qui les a reprises (`routes.ts`).

## Ce que la page garantit

- **« Accepter » vise l'appareil montré** : une carte par demande, avec son code, son système, son adresse et le temps qui lui reste. Une demande garde sa place tant qu'elle vit ; un clic au moment où une autre prend sa place ne compte pas. Un nouveau code est une nouvelle demande, à accepter à nouveau. L'étape des droits ne s'ouvre qu'après avoir comparé le code.
- **Une Station figée se voit** : une lecture attend 15 s au plus (l'état, 5 s), une écriture 90 s, puis « La Station ne répond pas ».
- **Une question se pose sur place**, sous la commande, jamais dans une fenêtre du navigateur (`Confirm.svelte`).
- **Une Station plus ancienne ou plus récente** : une partie absente de la réponse d'Admin ne se montre pas. Aucune route n'a changé ; `POST /api/login` ajoute `left` (essais restants) et `seconds` (attente) à son refus.
- **Aucun droit ne change** : la Station décide et vérifie, la page montre sa réponse.
- Français et anglais, clair et sombre selon le système, clavier, lecteur d'écran, 320 points de large, mouvement réduit.

## Le code

`server/web/src/admin` : une page par fichier, `routes.ts` (adresses), `nav.svelte.ts` (la page suit l'adresse), `data.svelte.ts` (ce qui vient d'Admin, relu tant que la page est visible), `look.ts` (ce qu'on écrit d'un appareil ou d'un moment), `admin.css` (les pages des maquettes). Composants communs : `apps/cristal`. Textes : `apps/core/src/i18n/ecrans/admin.*.json`, et `cristal` dans `server/web/src/lib/i18n` pour ce que les maquettes ne montrent pas.

Ce que les pages garantissent, joué dans Chrome : `node server/web/tests/comportement.mjs`. Comparer aux maquettes : `cd tests/maquettes && node banc.mjs essaie admin`. La vitrine (`vitrine.ts`, `vitrine-scenes.ts`) donne aux vraies pages de fausses réponses ; elle n'est jamais livrée.
