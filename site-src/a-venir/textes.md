# Textes prêts, pas encore en ligne

Deux fonctions en cours de développement, puis celles qui n'existent encore que dans certaines apps. À part les deux premières, déjà dans le guide derrière un interrupteur, rien de ce qui suit n'est sur le site : les essais refusent leurs mots tant qu'elles ne sont pas fusionnées dans `refonte-0.90` et essayées. Le jour venu : relire les faits, poser le texte à l'endroit indiqué, puis retirer le mot de la liste « Pas encore prêts » de `essais/site.test.mjs`.

## 1 et 2. Connexion directe, écran en plus : dans le guide

Écrits le 01/01/2027 dans `hors-de-chez-vous.md`, `plusieurs-ecrans-et-ordinateurs.md` et `llms.txt`, entre « <!-- si … --> » et « <!-- fin --> ». Pour en retirer un : `false` dans `PRET` (`adresses.mjs`), puis relancer le générateur. Les pages d'accueil n'en parlent pas encore : elles attendent un essai de bout en bout.

À vérifier avant la mise en ligne : où se trouvent vraiment les deux réglages dans les apps, et un essai de chaque fonction avec de vrais appareils.

## 3. Continuer sur un autre appareil

**Où** : accueil, « La partie vous suit » ; guide, « Plusieurs écrans et plusieurs ordinateurs ».

| Français | English |
|---|---|
| **Envoyez la session vers un autre appareil.** Vous jouez sur le téléphone, vous rentrez, et la télé prend la suite. Le jeu ne s'arrête pas. | **Send the session to another device.** You are playing on the phone, you get home, and the TV carries on. The game doesn't stop. |
| Choisissez « Continuer sur… » dans la barre de session. L'autre appareil accepte la première fois. | Choose “Continue on…” in the session bar. The other device accepts the first time. |

À vérifier avant : le libellé final, l'envoi d'une seule fenêtre, les appareils éteints.

## 4. La DualSense face à un ordinateur

**Où** : accueil, « Ce qui est déjà prêt quand vous jouez » ; guide, « Clavier, souris et raccourcis », partie sur les manettes ; « Installer la Station sur Windows ».

| Français | English |
|---|---|
| **Votre DualSense, comme si elle était branchée à l'ordinateur.** Les jeux qui la connaissent retrouvent le gyroscope, le pavé tactile et les gâchettes adaptatives. | **Your DualSense, as if it were plugged into the computer.** Games that support it get the gyroscope, the touchpad and the adaptive triggers. |
| La Station ajoute un pilote pour cela. Certains jeux en ligne refusent les manettes virtuelles : si un jeu ignore la vôtre, revenez à la manette Xbox dans les réglages. | The Station adds a driver for this. Some online games refuse virtual controllers: if a game ignores yours, go back to the Xbox controller in the settings. |

**Où elle en est le 29/12, le soir** ([docs/dualsense.md](../../docs/dualsense.md)) : le réglage « Manette vue par les jeux » est dans les apps, et le guide l'explique. La phrase de l'accueil, « comme si elle était branchée », attend un essai avec une vraie manette dans un jeu. Les gâchettes adaptatives passent avec une Station Linux ou Mac, pas Windows, faute de pilote : le texte ci-dessus est à refaire selon la Station.

À vérifier avant : un essai avec une vraie DualSense, dans un jeu ; les vibrations fines et le haut-parleur, qui ne passent pas ; le pilote de la Station Windows.

## 5. Ce qui n'est allumé que dans certaines apps

Relevé le 01/01/2027, PR ouvertes comprises ([la liste](../../docs/sortie-0.90/a-retirer-si-besoin.md)), dans `available` (Mac : `Cristal/Available.swift` ; Windows : `ui/src/cristal/available.svelte.ts` ; Linux et LG : `ui-common/src/vues/dispo.rs`). Quand une ligne passe à vrai, le guide se complète.

| Fonction | Allumée | Où l'écrire ensuite |
|---|---|---|
| Recherche ⌘K, Ctrl+K | Windows, Linux | `link-mac.md` |
| Agrandir l'image d'un ordinateur | Mac, éteint d'office | `profils-et-qualite.md`, « La définition » |
| Corriger un stick qui bouge tout seul | Android TV | `clavier-et-raccourcis.md`, « Un stick qui bouge tout seul » |
| Sons de l'interface | toutes, sauf Apple TV | `apple-tv.md` |
