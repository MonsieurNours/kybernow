# Écrans des apps actuelles absents des maquettes validées

Relevé du 28/12/2026 dans `docs/link-ui.md` (LU), la documentation et le code. **D** = à dessiner ; **S** = se déduit de l'écran cité, à montrer comme état.

## Parcours (`parcours.js`, scènes `bienvenue`, `ajouter`, `compte`)
| # | Écran ou état | Où il existe |
|---|---|---|
| 1 D | Connexion échouée, Station qui redémarre, « plus de temps que d'habitude » | LU:58-66 ; iOS `SessionView.swift:1699` ; Windows `Connexion.svelte:110` ; Linux `session.rs:365` |
| 2 D | Accueil sans aucun ordinateur | LU:680 ; Mac `HomeView.swift:544` ; Android `HomeScreen.kt:948` ; Linux `home.rs:295` |
| 3 D | Mot de passe refusé, Station réinstallée (empreinte changée) | LU:41 ; Mac `HomeView.swift:255`, `SettingsView.swift:1080` ; Android `Settings.kt:794` |
| 4 D | Ajouter un ordinateur : réseau, code, adresse, lien ou QR code | Mac `AddHostFlow.swift:82` ; iOS `AddHostView.swift:124` ; tvOS `AddHostView.swift:16` ; Windows `AddSheet.svelte:375` |
| 5 D | Comparer l'empreinte, puis identifiant et mot de passe | Mac `AddHostFlow.swift:471`, `:673` ; iOS `AddHostPanes.swift:686`, `:787` ; Android `AddHostScreen.kt:307` ; Linux `pair.rs:525` |
| 6 D télé, S | Rejoindre : prénom, qualité, attente de l'accord, refus, sans réponse | LU:474-500 ; Mac `JoinFlow.swift:13` ; Android `JoinScreen.kt:121` ; web `Join.svelte:192` |
| 7 S | Fins subies : partage arrêté, invité retiré, erreur en session | LU:495, LU:1135 |
| 8 D | Bienvenue en trois écrans | LU:854-877 ; Mac `WelcomeViews.swift:40` ; Android `WelcomeScreens.kt:114` ; Windows `Welcome.svelte` |
| 9 S | Sans compte : bouton, carte, bandeau après ajout, « Hors de chez vous ? » | LU:879-885 ; Mac `WelcomeViews.swift:309-456` |
| 10 D | Connecter un compte à la télé : code, QR code, code refusé | LU:690-695 ; tvOS `AccountViews.swift:19` ; Android `AccountScreens.kt:138` |
| 11 S | Autre relais, « Demander l'accès », code de l'appareil | LU:696-697 ; Windows `AppSheet.svelte:497-549` ; Android `AccountScreens.kt:546` |
| 14 S | Accueil sur tablette et téléphone couché | iOS `HomeView.swift:38` ; Android `HomeScreen.kt:889` |
| 15 S | Bandeau de mise à jour, liste « Vos Stations aussi ont une mise à jour », mise à jour de l'app | LU:1045-1055 ; Mac `HomeView.swift:758`, `:800` ; Windows `StationNotice.svelte` |

## Jeux et session (`jeux.js`, scènes `console`, `web`, `manettes`)
| # | Écran ou état | Où il existe |
|---|---|---|
| 25 D | Console à l'accueil : états, « Réveiller et jouer », compte | LU:1147-1156 ; Mac `PlayStationViews.swift:16` ; Android `PsHome.kt:132` |
| 26 D | Associer une console : compte Sony, code à 8 chiffres, refus | LU:1178-1190 ; Windows `PairSheet.svelte:155` ; Android `PsAdd.kt:149-379` |
| 27 D | Envoyer ou recevoir comptes et consoles entre appareils | LU:1194-1202 ; Mac `PlayStationHandoff.swift:9`, `:77` |
| 28 D | Réglages d'une console, touches du clavier et de la souris | LU:1222-1240 ; Windows `ConsoleSettings.svelte:202-297` |
| 29 S | Partie : barre, menu, clavier de la console, contenu protégé, fins | LU:1244-1302 ; Mac `PlayStationBar.swift:74` ; Android `PsOverlay.kt:86-159` |
| 30 S | Plusieurs écrans : fonds d'attente, écran non créé ; quatre ordinateurs au plus | LU:70-72 ; Mac `SessionScreens.swift:137` |
| 31 S | Refus du micro, de la caméra, du HDR ; manettes indisponibles ; touches face à un Mac | LU:121-134, 184-189, 405-407, 1331-1339 |
| 32 D | Réglage du HDR en quatre étapes | LU:388-396 ; Mac `HDRCalibrationView.swift:106` ; LG `calibration.rs:14` |
| 33 D | Page Manettes : liste, essai complet, aucune manette | tvOS `GamepadsView.swift:8` ; Android `GamepadsScreen.kt:82` ; Linux `pads.rs:14` |
| 35 S | Test Auto : étape sautée, échec, version télé | LU:899-923 ; tvOS `AutoTestView.swift:20` |
| 36 D | Client web : mot de passe, accueil, réglages, navigateur refusé, son bloqué, bouton « Clavier » | `server/web/src/link/App.svelte:111-146` ; `Session.svelte:505` |

## Réglages à la télé et prêt (`suite.js`, scènes `tvset`, `pret`)
| # | Écran ou état | Où il existe |
|---|---|---|
| 12 D | Réglages de l'ordinateur et de l'app, à la télé | tvOS `SettingsView.swift:13`, `AppSettingsView.swift:11` |
| 13 S | Réglages de l'app au téléphone | iOS `AppSettingsView.swift:16` ; Android `Settings.kt:1207` |
| 16 S | Accueil de l'hôte pendant un prêt : « Prêté à… », reprendre, préavis | LU:530-536 ; Mac `LendViews.swift:538` ; Android `LendHome.kt:211` |
| 17 D | Ordinateur d'un ami : disponible, occupé, demander, mot de passe, attente, refus | LU:545-549, 562 ; Mac `LendViews.swift:390`, `:444` ; web `Borrow.svelte` |
| 18 S | Ajout par compte d'ami ou lien ; invitation avec mot de passe | LU:547, 661-666 ; Mac `LendViews.swift:245`, `JoinFlow.swift:186` |
| 19 S | Emprunteur : préavis de 2 min, fin, « Revenir » pendant 15 min | LU:560-563 ; Windows `LendSheet.svelte:145-195` |
| 20 D | Lanceur de l'emprunteur : arrivée, tuiles, dernière partie, ouverture, fin | `server/tray/src/lend/launcher.html:159-214` |
| 21 D | Écran du PC couvert pendant un prêt | `server/tray/src/lend/cover.html:37-42` |
| 22 S | Demande d'emprunt et avis de créneau, dans la session de l'hôte | LU:528 ; web `LendAsk.svelte:56` |
| 24 S | « Regarder » avec un compte, choix de l'écran | LU:702-705 ; `docs/kybernow-share.md` |
| 34 D | Journal par QR code à la télé | LU:818-842 ; tvOS `JournalViews.swift:89` ; Android `JournalQr.kt:96` |

## Admin, relais, site (`portail.js`, scènes `admin2`, `relais2`, `guide`)
| # | Écran ou état | Où il existe |
|---|---|---|
| 23 D | Fiche d'un ami (identifiant, créneaux, lien, QR code), derniers prêts | `FriendDrawer.svelte` ; `Lend.svelte:197-224` |
| 37 D | Connexion à Admin, première visite avec code, clés à distance | `Login.svelte:89-133` ; `RemoteKeys.svelte:64` |
| 38 D | Admin : ajouter ou inviter un appareil, rattacher un compte, utilisateurs | `Devices.svelte:324`, `:489` ; `Account.svelte:136` ; `Users.svelte:93` |
| 39 D | Admin : PyroWave, micro virtuel, moteur, journaux, tous les événements, bandeaux | `ImageSound.svelte:355` ; `System.svelte:641-744` ; `App.svelte:239-261` |
| 40 D | Relais : inscription, connexion, vérification, 2FA, secours, passkey, oubli | `server/relay/src/accounts/pages.rs:550-854`, `:1119-1148` |
| 41 D | Relais : approuver une app ou une télé, rattacher, ouvrir Admin, lien d'accès | `pages.rs:1203-1342` ; `console_pages.rs:2462`, `:2635` |
| 42 D | Relais : page d'un ordinateur, personnes, familles et équipes, déploiement, sécurité, suppression, tour d'accueil | `console_pages.rs:921-2312` ; `pages.rs:1033`, `:1559` |
| 43 S, e-mails D | Relais : entrée du gestionnaire, e-mails, pages d'erreur, pages légales, page du journal | `gestion.rs:290` ; `mail.rs:153` ; `pages.rs:241-302`, `:347` |
| 44 S, D Mac | Installer la Station : problèmes, réinstallation ; Mac : autorisations, désinstallation | `installer/ui/src/screens/Reinstall.svelte` ; `mac/screens/Permissions.svelte`, `Uninstall.svelte` |
| 45 D | Site : accueil du guide, article, FAQ, Télécharger, Technologie, Share | `site/guide/index.html:77-173` ; `site/telecharger/index.html:79` |

À vérifier avant de coder : « Ouvrir dans le navigateur » depuis le relais. `docs/relais.md` n'ouvre `/link/` à distance qu'aux invités, ou à tout Admin si « Admin à distance » est allumé.
