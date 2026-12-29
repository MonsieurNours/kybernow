# Textes prêts, pas encore en ligne

Quatre fonctions en cours de développement, puis celles qui n'existent encore que dans certaines apps. Rien de ce qui suit n'est sur le site : les essais refusent leurs mots tant qu'elles ne sont pas fusionnées dans `refonte-0.90` et essayées. Le jour venu : relire les faits, poser le texte à l'endroit indiqué, puis retirer le mot de la liste « Pas encore prêts » de `essais/site.test.mjs`.

## 1. Connexion directe hors de chez vous

**Où** : accueil, « Qui peut voir votre écran », question « Hors de chez vous » ; guide, « Retrouver votre ordinateur hors de chez vous », nouvelle partie avant « Ce que voit le relais » ; Technologie, ligne « Hors de chez soi » du tableau.

| Français | English |
|---|---|
| **Une connexion directe, si vous le voulez.** Hors de chez vous, l'image peut aller de l'ordinateur à votre appareil sans passer par le relais. Elle met alors moins de temps à arriver. Vous n'avez aucun port à ouvrir sur votre box. | **A direct connection, if you want one.** Away from home, the picture can go from the computer to your device without passing through the relay, so it arrives sooner. You have no port to open on your router. |
| Elle est coupée au départ. Allumez-la dans Admin, Réseau. L'autre appareil voit alors l'adresse IP de votre box. Vos invités, eux, passent toujours par le relais. | It is off to begin with. Turn it on in Admin, Network. The other device then sees your router's IP address. Your guests always go through the relay. |
| Si le réseau ne la permet pas, la connexion reste sur le relais, sans rien vous demander. | If the network doesn't allow it, the connection stays on the relay, without asking you anything. |

À vérifier avant : le gain mesuré (aucun chiffre tant qu'il n'est pas daté), les réseaux où elle échoue, le nom exact du réglage.

## 2. Un appareil comme écran en plus

**Où** : Travailler, « Ce que vous gardez loin du bureau » ; guide, « Plusieurs écrans et plusieurs ordinateurs ».

| Français | English |
|---|---|
| **Votre tablette devient un écran de plus.** Posez-la à côté de l'ordinateur et faites-y glisser une fenêtre. Vous choisissez sa place, à gauche ou à droite. | **Your tablet becomes one more display.** Put it next to the computer and drag a window onto it. You choose its place, on the left or on the right. |
| La tablette accepte la première fois. Quand vous arrêtez, vos fenêtres reviennent sur les écrans de l'ordinateur. | The tablet accepts the first time. When you stop, your windows return to the computer's own displays. |

À vérifier avant : les systèmes de la Station qui le permettent, les appareils acceptés, le nombre d'écrans.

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

**Où elle en est le 29/12** ([docs/dualsense.md](../../docs/dualsense.md)) : le code est réuni, pas annoncé. Lue par les apps Mac et Windows seulement ; gâchettes adaptatives avec une Station Linux ou Mac, pas Windows, faute de pilote ; « Manette vue par les jeux » reste caché dans les apps ; jamais essayée avec une vraie manette ni dans un jeu. Le texte ci-dessus, écrit pour Windows, est donc à refaire selon la Station.

À vérifier avant : un essai avec une vraie DualSense, dans un jeu ; les vibrations fines et le haut-parleur, qui ne passent pas ; le pilote de la Station Windows.

## 5. Ce qui n'est allumé que dans certaines apps

Relevé le 29/12/2026, le soir, dans `available` (Mac : `Cristal/Available.swift` ; Windows : `ui/src/cristal/available.svelte.ts` ; Linux et LG : `ui-common/src/vues/dispo.rs`). Quand une ligne passe à vrai, le guide se complète.

| Fonction | Allumée | Où l'écrire ensuite |
|---|---|---|
| Jeux et apps à l'accueil | Windows, iPhone, iPad | article de l'app ; « Puis-je lancer un jeu directement… » dans `faq.md` |
| Recherche ⌘K, Ctrl+K | Windows | article de l'app |
| Avis « Vous êtes toujours là ? » | Windows, iPhone, iPad, navigateur | article de l'app ; « Une session oubliée… » dans `faq.md` |
| « Comme la fenêtre » | Mac | `profils-et-qualite.md`, « La définition » : « Sur le Mac » devient « Sur un ordinateur » quand Windows et Linux l'ont aussi |
| Sons de l'interface | Mac | article de l'app, comme dans `link-mac.md` |
