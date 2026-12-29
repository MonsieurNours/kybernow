#!/usr/bin/env python3
"""Textes de l'app Android : (clé, français, anglais). Écrit values/ (anglais,
la langue de repli de toute langue autre que le français) et values-fr/, avec
la typographie française (espace fine insécable avant : ; ! ?, guillemets « »,
espace insécable avant %), et dans les deux langues une espace insécable entre
un nombre et son unité (120 Hz, 8,9 ms, 80 Mbit/s) et autour de ×.

Les textes communs à toutes les apps KyberNow Link sont ceux de
docs/link-ui.md, recopiés à l'identique.

    python3 apps/android/scripts/strings.py
    python3 apps/android/scripts/strings.py --check   # les fichiers du dépôt sont-ils ceux du script ?

`--check` génère à part et compare, sans rien écrire : un texte ajouté à la
main dans strings.xml (et perdu à la régénération suivante) est signalé.
Appelé par `release-apk.sh --check`, donc avant chaque publication.
"""
import re
import sys
from pathlib import Path

N = "\u202f"  # espace fine insécable
NB = "\u00a0"  # espace insécable

def units(s):
    s = re.sub(r"(%\d+\$[.\d]*[dfs]|\d) (?=(?:Hz|ms|Mbit/s|min)\b)", lambda m: m.group(1) + NB, s)
    return s.replace(" × ", NB + "×" + NB)

def fr(s):
    for p in [":", ";", "!", "?"]:
        s = s.replace(" " + p, N + p)
    s = re.sub(r"(\d) %(?!\d)", lambda m: m.group(1) + NB + "%", s)
    return units(s.replace("« ", "«" + N).replace(" »", N + "»"))

S = [
("app_name", "KyberNow", "KyberNow"),
("tv_channel", "Reprendre sur un ordinateur", "Resume on a computer"),
# Accueil (docs/link-ui.md, « Accueil »)
("home_connect", "Se connecter", "Connect"),
("home_retry", "Réessayer", "Try again"),
("home_app_settings", "Réglages de l'app", "App settings"),
("home_host_settings", "Réglages", "Settings"),
("home_add", "Ajouter un ordinateur ou une console", "Add a computer or a console"),
("home_join", "Rejoindre avec un code", "Join with a code"),
("home_on_network", "Sur le réseau", "On your network"),
("home_searching", "Recherche…", "Searching…"),
("home_online", "En ligne", "Online"),
("home_offline", "Hors ligne", "Offline"),
# Hors de chez vous (docs/link-ui.md, « Hors de chez vous » ; contrat : docs/relais.md). Les erreurs du relais
# (« Le relais ne répond pas. ») sont écrites par le cœur, dans la langue de l'app.
("home_away", "Hors de chez vous", "Away from home"),
("home_connecting", "Connexion…", "Connecting…"),
("stats_path", "Chemin : %1$s", "Path: %1$s"),
("home_display_match", "Écran de %1$d × %2$d à %3$d Hz, à la taille de cet écran", "%1$d × %2$d display at %3$d Hz, sized for this screen"),
("home_display_custom", "Écran de %1$d × %2$d à %3$d Hz", "%1$d × %2$d display at %3$d Hz"),
("home_display_match_hdr", "Écran de %1$d × %2$d à %3$d Hz, à la taille de cet écran, en HDR", "%1$d × %2$d display at %3$d Hz, sized for this screen, in HDR"),
("home_display_custom_hdr", "Écran de %1$d × %2$d à %3$d Hz, en HDR", "%1$d × %2$d display at %3$d Hz, in HDR"),
("home_display_as_is", "Les écrans de l'ordinateur, tels quels", "The computer's own displays, as they are"),
("home_account_refused", "Mot de passe refusé : mettez-le à jour dans les réglages.", "Password refused: update it in the settings."),
("home_certificate_changed", "La Station a été réinstallée : vérifiez son empreinte dans les réglages.", "The Station was reinstalled: check its fingerprint in the settings."),
# Accueil sans ordinateur (docs/link-ui.md, « Comptes KyberNow »).
("profile_game", "Jeu", "Game"),
("profile_desktop", "Bureau", "Desktop"),
("profile_max", "Max", "Max"),
("profile_custom", "Personnalisé", "Custom"),
("profile_game_help", "La réactivité d'abord, pour jouer.", "Responsiveness first, for gaming."),
("profile_desktop_help", "Un texte net, pour travailler.", "Sharp text, for work."),
("profile_max_help", "La meilleure image que cet appareil affiche.", "The best picture this device can show."),
("profile_custom_help", "Vos propres réglages.", "Your own settings."),
# Profil Auto et débit adaptatif (docs/link-ui.md, « Profil Auto et débit adaptatif »). Les étapes du test, leurs
# mesures, le résumé et l'échec sont écrits par le cœur (catalogue `autotest.*`), dans la langue de l'app.
("profile_auto", "Auto", "Auto"),
("profile_auto_help", "Les meilleurs réglages pour ce réseau et cet appareil.", "The best settings for this network and this device."),
("autotest_again", "Refaire le test", "Run the test again"),
("autotest_retry", "Réessayer", "Try again"),
# Le même texte que le cœur (autotest.unreachable), quand le test ne peut même pas partir (aucun chemin vers l'ordinateur).
("autotest_unreachable", "Le test n'a pas pu joindre %1$s.", "The test couldn't reach %1$s."),
("autotest_chosen_by", "Choisi par le test du %1$s (%2$s).", "Chosen by the test of %1$s (%2$s)."),
("autotest_link_cable", "Câble", "Cable"),
("autotest_link_wifi", "Wi-Fi", "Wi-Fi"),
("autotest_link_relay", "Par le relais", "Through the relay"),
("autotest_other_network", "Autre réseau que celui du test", "Different network from the test"),
("autotest_other_network_text", "Le débit adaptatif s'en charge.", "Adaptive bitrate will handle it."),
# « Refaire le test », ou Auto choisi sans test, pendant la session : le panneau attend la fin de la session (capsule).
("autotest_later", "Le test se fera à la fin de la session.", "The test will run when the session ends."),
("motors_two", "2 moteurs", "2 motors"),
("motors_one", "1 moteur", "1 motor"),
("motors_none", "sans vibration", "no rumble"),
("audio_hdmi", "HDMI", "HDMI"),
("audio_bluetooth", "Bluetooth", "Bluetooth"),
("audio_device", "Cet appareil", "This device"),
("audio_stereo", "Stéréo", "Stereo"),
("audio_bluetooth_delay", "En Bluetooth, le son arrive souvent en retard.", "Over Bluetooth, the sound often lags."),
("cancel", "Annuler", "Cancel"),
# Ajout
("add_title", "Ajouter un ordinateur ou une console", "Add a computer or a console"),
("add_tab_network", "Réseau", "Network"),
("add_tab_code", "Code", "Code"),
("add_tab_address", "Adresse", "Address"),
("add_tab_qr", "QR code", "QR code"),
("add_network_help", "Les ordinateurs équipés de KyberNow Station s'annoncent sur le réseau local.", "Computers running KyberNow Station announce themselves on your local network."),
("add_network_searching", "Recherche sur le réseau…", "Searching your network…"),
("add_address_help", "L'adresse d'un ordinateur, ou d'une console PlayStation (par un VPN ou depuis un autre réseau).", "The address of a computer, or of a PlayStation console (over a VPN or from another network)."),
("add_address_port_help", "Pour un ordinateur : le port de KyberNow Admin, affiché dans Admin. Une console n'en a pas besoin.", "For a computer: KyberNow Admin's port, shown in Admin. A console doesn't need one."),
("add_address", "Adresse", "Address"),
("add_port", "Port d'Admin", "Admin port"),
("add_continue", "Continuer", "Continue"),
("add_contacting", "Contact…", "Contacting…"),
("add_unreachable", "Admin ne répond pas à cette adresse.", "Admin does not answer at this address."),
("add_verify_help", "Comparez ces quatre groupes à ceux affichés dans KyberNow Admin › Appareils Link.", "Compare these four groups with those shown in KyberNow Admin › Link devices."),
("add_verify_same", "Ce sont les mêmes", "They match"),
("add_verify_different", "Ils diffèrent", "They differ"),
("add_account_help", "Le compte de KyberNow Admin, ou demandez l'accès par un code.", "Your KyberNow Admin account, or ask for access with a code."),
("add_user", "Identifiant", "Username"),
("add_password", "Mot de passe", "Password"),
("add_save", "Enregistrer", "Save"),
("add_by_code_instead", "Avec un code", "With a code"),
("add_account_refused", "Admin refuse ce compte.", "Admin refuses this account."),
("add_certificate_mismatch", "Le certificat n'est pas celui annoncé : ajout arrêté.", "The certificate is not the announced one: adding stopped."),
("add_code_help", "Cet appareil affiche un code : acceptez-le dans KyberNow Admin (Appareils Link, ou le panneau de l'icône près de l'horloge). Il reçoit un accès à lui, révocable.", "This device shows a code: accept it in KyberNow Admin (Link devices, or the tray icon's panel). It gets its own access, which you can revoke."),
("add_code_no_station", "Aucune Station trouvée sur le réseau pour l'instant.", "No Station found on your network yet."),
("add_code_show", "Afficher un code", "Show a code"),
("add_code_accept", "Acceptez ce code dans KyberNow Admin › Appareils Link.", "Accept this code in KyberNow Admin › Link devices."),
("add_code_refused", "Demande refusée dans Admin.", "Request refused in Admin."),
("add_code_expired", "Le code a expiré : recommencez.", "The code expired: start again."),
("add_code_update_station", "Cette Station ne connaît pas les codes : mettez-la à jour sur l'ordinateur.", "This Station does not know codes: update it on the computer."),
("add_qr_help", "Dans KyberNow Admin, ouvrez Appareils Link et visez le QR code. L'empreinte de l'ordinateur est vérifiée toute seule.", "In KyberNow Admin, open Link devices and aim at the QR code. The computer's fingerprint is checked for you."),
("add_qr_permission", "La caméra est refusée : autorisez-la dans les réglages d'Android.", "Camera access is denied: allow it in Android's settings."),
# Réglages de l'ordinateur (docs/link-ui.md, « Réglages de l'ordinateur »)
("settings_for", "Réglages de %1$s", "Settings for %1$s"),
# Devant une voyelle ou un h (« Réglages d'Atelier », « Réglages d'Hugo-PC ») : l'élision du
# français (HomeScreen.kt, `elides`) ; l'anglais ne change pas.
("settings_for_elided", "Réglages d'%1$s", "Settings for %1$s"),
("settings_virtual_display", "Écran virtuel", "Virtual display"),
("settings_virtual_display_help", "L'ordinateur crée un écran à la taille de cet appareil pendant la session ; les siens s'éteignent, puis reviennent à la fin.", "The computer creates a display sized for this device during the session; its own displays switch off, then come back at the end."),
("settings_virtual_display_none", "La Station de cet ordinateur ne crée pas d'écran virtuel : la session montre ses écrans tels quels.", "This computer's Station can't create a virtual display: the session shows its own displays as they are."),
# PyroWave (docs/link-ui.md, « PyroWave »)
("pyrowave_wifi", "PyroWave en Wi-Fi", "PyroWave on Wi-Fi"),
("pyrowave_away", "PyroWave hors de chez vous", "PyroWave away from home"),
("pyrowave_may_stutter", "L'image peut saccader.", "The picture may stutter."),
("pyrowave_switch_hevc", "Passer en HEVC", "Switch to HEVC"),
("pyrowave_strained", "Le réseau sature", "The network is saturated"),
("pyrowave_no_decoder", "Cet appareil ne sait pas décoder PyroWave.", "This device can't decode PyroWave."),
# Replis sans bibliothèque native : le cœur donne ces textes (TargetBitrate::label, account::sync_settings_texts).
("stats_target_bitrate", "Débit visé", "Target bitrate"),
("account_sync_settings", "Synchroniser les réglages des ordinateurs", "Sync computer settings"),
("account_sync_settings_help", "Le profil, le format, le débit, le HDR et le mode immersif de chaque ordinateur vous suivent sur vos appareils.", "Each computer's profile, format, bitrate, HDR and immersive mode follow you on your devices."),
# HDR (docs/link-ui.md, section « HDR » ; contrat : docs/hdr.md). Les raisons d'une puce inactive sont écrites par le cœur.
("hdr", "HDR", "HDR"),
("hdr_on", "HDR, allumé", "HDR, on"),
("hdr_off", "HDR, éteint", "HDR, off"),
("hdr_help", "Couleurs plus riches et lumières plus vives, sur cet écran HDR.", "Richer colours and brighter highlights, on this HDR screen."),
("hdr_help_settings", "Couleurs plus riches et lumières plus vives, sur cet écran HDR. Le texte net (4:4:4) n'existe pas en HDR.", "Richer colours and brighter highlights, on this HDR screen. Sharp text (4:4:4) doesn't exist in HDR."),
("hdr_refused", "L'ordinateur n'a pas pu passer en HDR : image en SDR.", "The computer couldn't switch to HDR: picture in SDR."),
("settings_frame_immediate", "Immédiat", "Immediate"),
("settings_frame_display_help", "Chaque image s'affiche dès qu'elle est décodée ; la plus récente remplace les autres.", "Each frame shows as soon as it is decoded; the newest replaces the others."),
("settings_game_mode", "Mode jeu du téléviseur", "TV game mode"),
("settings_game_mode_help", "Demande au téléviseur de couper ses traitements d'image (ALLM) pendant la session.", "Asks the TV to turn off its picture processing (ALLM) during the session."),
("settings_game_mode_unsupported", "Cet écran ne le propose pas.", "This display does not offer it."),
# Micro de l'appareil (docs/link-ui.md, « Micro »).
("mic_shortcut", "Ctrl + Alt + Maj + V", "Ctrl + Alt + Shift + V"),
# Stylet (docs/link-ui.md, « Stylet ») : le raccourci seul, les textes viennent du cœur.
("mic_no_access", "KyberNow Link n'a pas accès au micro. Autorisez-le dans les Réglages.", "KyberNow Link can't access the microphone. Allow it in Settings."),
("app_settings_mic_unnamed", "Micro de l'appareil", "Device microphone"),
("settings_guide_system", "Système", "System"),
("settings_touch", "Toucher", "Touch"),
("keyboard_letters", "Clavier complet", "Full keyboard"),
# Face à une Station Mac (docs/link-ui.md, « Face à une Station Mac »)
("settings_ctrl_command", "Ctrl agit comme ⌘", "Ctrl acts as ⌘"),
("settings_ctrl_command_help", "Copier, coller et les autres raccourcis du Mac avec Ctrl, comme sur un PC. La touche ⊞ devient ⌃.", "Copy, paste and the Mac's other shortcuts with Ctrl, as on a PC. The ⊞ key becomes ⌃."),
# Manette à l'écran (docs/link-ui.md, « Connexion », « Au toucher »)
("pad_on_screen", "Manette à l'écran", "On-screen controller"),
("pad_on_screen_help", "Une manette Xbox par-dessus l'image, pour les deux pouces ; le bouton de la barre de session l'affiche ou la cache. Tant qu'elle est affichée, l'écran ne sert pas de souris. Touchez deux fois un stick pour l'enfoncer.", "An Xbox controller over the picture, for both thumbs; the session bar button shows or hides it. While it is shown, the screen does not act as a mouse. Tap a stick twice to click it."),
("pad_layout", "Disposition", "Layout"),
("pad_size", "Taille", "Size"),
("pad_size_small", "Petite", "Small"),
("pad_size_medium", "Moyenne", "Medium"),
("pad_size_large", "Grande", "Large"),
("pad_opacity", "Opacité", "Opacity"),
("pad_haptics", "Retour haptique", "Haptic feedback"),
("pad_haptics_off", "Désactivé", "Off"),
("pad_haptics_light", "Faible", "Light"),
("pad_haptics_medium", "Moyen", "Medium"),
("pad_haptics_strong", "Fort", "Strong"),
("pad_haptics_none", "Cet appareil n'a pas de vibreur : chaque appui se voit, sans se sentir.", "This device has no vibration motor: each press shows on screen, without being felt."),
("settings_percent", "%1$d" + NB + "%%", "%1$d%%"),
("settings_wake", "Réveil par le réseau", "Wake on LAN"),
("settings_wake_ready", "Prêt", "Ready"),
("settings_wake_none", "Pas encore d'adresse : connectez-vous une fois à cet ordinateur.", "No address yet: connect to this computer once."),
("settings_wake_help", "Allume l'ordinateur à distance quand il est en veille. Il faut aussi l'autoriser sur l'ordinateur (Admin › Système).", "Turns the computer on remotely when it is asleep. It must also be allowed on the computer (Admin › System)."),
# Réglage avancé : la MAC saisie à la main (Station d'avant la 0.5.0, qui ne la donne pas).
("settings_mac_enter", "Saisir l'adresse MAC", "Enter the MAC address"),
("settings_mac_help", "Pour une Station qui ne la donne pas encore : l'adresse matérielle de la carte réseau de l'ordinateur, envoyée en plus de celles qu'Admin donne.", "For a Station that does not give it yet: the hardware address of the computer's network card, sent as well as those Admin gives."),
("settings_mac", "Adresse MAC", "MAC address"),
("settings_mac_invalid", "Cette adresse MAC n'est pas valable : 12 chiffres et lettres de A à F, comme 3C:7C:3F:1A:2B:4C.", "This MAC address is not valid: 12 digits and letters from A to F, like 3C:7C:3F:1A:2B:4C."),
# Statistiques (docs/link-ui.md, « Statistiques »)
("last_title", "Dernière session", "Last session"),
("last_median", "médiane", "median"),
("last_p95", "95 %% des images sous %1$s ms", "95%% of frames under %1$s ms"),
("last_today", "aujourd'hui", "today"),
("last_yesterday", "hier", "yesterday"),
("last_seconds", "%1$d s", "%1$d s"),
("last_help", "Le délai entre l'ordinateur et cet écran. Sous un repère, l'image arrive avant l'image suivante à cette fréquence.", "The delay between the computer and this screen. Below a mark, the picture arrives before the next frame at that refresh rate."),
("last_none", "Pas encore de session sur cet ordinateur.", "No session on this computer yet."),
("computer_fingerprint", "Empreinte", "Fingerprint"),
("computer_fingerprint_help", "La Station a été réinstallée. Comparez ces quatre groupes à ceux affichés dans KyberNow Admin › Appareils Link.", "The Station was reinstalled. Compare these four groups with those shown in KyberNow Admin › Link devices."),
("computer_fingerprint_reading", "Lecture de l'empreinte…", "Reading the fingerprint…"),
("computer_fingerprint_unreachable", "Admin ne répond pas : réessayez quand l'ordinateur est en ligne.", "Admin does not answer: try again when the computer is online."),
# Station (docs/link-ui.md, « Station »)
("station_up_to_date", "À jour", "Up to date"),
("station_admin_qr", "Scannez ce code avec votre téléphone pour ouvrir Admin.", "Scan this code with your phone to open Admin."),
("station_via_relay", "Hors de chez vous, l'app ne peut ni redémarrer ni mettre à jour la Station.", "Away from home, the app can neither restart nor update the Station."),
("station_update", "Mettre à jour la Station", "Update the Station"),
("station_requires_setup", "La version %1$s s'installe sur l'ordinateur, avec KyberNow-Station-Setup.exe.", "Version %1$s installs on the computer, with KyberNow-Station-Setup.exe."),
("station_in_session", "%1$s est connecté", "%1$s is connected"),
("station_in_session_unknown", "Un appareil est connecté", "A device is connected"),
("station_in_session_restart", "Redémarrer la Station coupera sa session.", "Restarting the Station will end its session."),
("station_in_session_update", "La mise à jour coupera sa session.", "The update will end its session."),
("station_restart_anyway", "Redémarrer quand même", "Restart anyway"),
("station_update_anyway", "Mettre à jour quand même", "Update anyway"),
("station_updating", "Mise à jour de la Station…", "Updating the Station…"),
("station_restarted", "La Station a redémarré.", "The Station has restarted."),
("station_updated", "KyberNow Station %1$s est en place.", "KyberNow Station %1$s is installed."),
("station_too_soon", "La Station vient de redémarrer. Réessayez dans une minute.", "The Station has just restarted. Try again in a minute."),
("station_too_old", "Pour redémarrer ou mettre à jour la Station depuis cet appareil, mettez-la d'abord à jour depuis Admin.", "To restart or update the Station from this device, first update it from Admin."),
("station_not_back", "La Station tarde à revenir. Ouvrez Admin pour en savoir plus.", "The Station is taking a while to come back. Open Admin to find out more."),
("station_update_failed", "La mise à jour n'a pas abouti. Ouvrez Admin pour en savoir plus.", "The update did not complete. Open Admin to find out more."),
("station_account", "Compte", "Account"),
("station_own_access", "Accès propre à cet appareil", "This device's own access"),
("station_account_help", "Le compte de KyberNow Admin pour cet ordinateur. Le mot de passe reste dans cet appareil, chiffré.", "The KyberNow Admin account for this computer. The password stays on this device, encrypted."),
("station_new_password", "Nouveau mot de passe", "New password"),
("station_remove", "Retirer cet ordinateur", "Remove this computer"),
("station_remove_yes", "Retirer", "Remove"),
# Mise à jour des Stations proposée par l'app (docs/link-ui.md, « Mise à jour des Stations ») : le bandeau de l'accueil,
# la puce des autres ordinateurs, l'avis après une mise à jour de l'app. Les autres textes sont ceux de la rubrique Station.
("station_offer_available", "KyberNow Station %1$s est disponible pour cet ordinateur. Environ une minute.", "KyberNow Station %1$s is available for this computer. About a minute."),
("station_offer_update", "Mettre à jour", "Update"),
("station_offer_later", "Plus tard", "Later"),
("station_offer_setup", "KyberNow Station %1$s est disponible. Elle s'installe sur l'ordinateur, avec l'installateur.", "KyberNow Station %1$s is available. It installs on the computer, with the installer."),
("station_offer_away", "KyberNow Station %1$s est disponible. Hors de chez vous, l'app ne peut pas mettre à jour la Station : faites-le une fois rentré.", "KyberNow Station %1$s is available. Away from home, the app can't update the Station: do it once you're back."),
("station_offer_chip", "%1$s · Mise à jour", "%1$s · Update"),
("station_notice_title_one", "%1$s a aussi une mise à jour", "%1$s has an update too"),
("station_notice_body_one", "KyberNow Link est passée en %1$s. Mettez aussi la Station à jour : environ une minute, une session en cours sera coupée.", "KyberNow Link is now %1$s. Update the Station too: about a minute, a session in progress will be cut off."),
("station_notice_title_many", "Vos Stations aussi ont une mise à jour", "Your Stations have an update too"),
("station_notice_body_many", "KyberNow Link est passée en %1$s. Mettez aussi vos ordinateurs à jour : environ une minute chacun, une session en cours sera coupée.", "KyberNow Link is now %1$s. Update your computers too: about a minute each, a session in progress will be cut off."),
("station_notice_version", "Version %1$s", "Version %1$s"),
("station_notice_update_all", "Tout mettre à jour", "Update all"),
("station_notice_updating", "Mise à jour…", "Updating…"),
# Réglages de l'app
("app_settings_available", "Oui", "Yes"),
("app_settings_unavailable", "Non", "No"),
("app_settings_vrr", "Fréquence variable (VRR)", "Variable refresh rate (VRR)"),
("app_settings_gamepads_help", "Touches, sticks, gâchettes et vibrations de chaque manette.", "Buttons, sticks, triggers and rumble of each controller."),
# Mises à jour de l'app
("updates_idle", "Pas encore vérifié", "Not checked yet"),
("updates_checking", "Recherche d'une nouvelle version…", "Looking for a new version…"),
("updates_available", "Version %1$s disponible", "Version %1$s available"),
("updates_downloading", "Téléchargement de la %1$s : %2$s sur %3$s", "Downloading %1$s: %2$s of %3$s"),
("updates_ready", "Version %1$s téléchargée et vérifiée", "Version %1$s downloaded and verified"),
("updates_installing", "Installation de la %1$s…", "Installing %1$s…"),
("updates_failed", "Échec : %1$s", "Failed: %1$s"),
("updates_download", "Télécharger et installer", "Download and install"),
("updates_install", "Installer", "Install"),
("updates_permission", "Autorisez KyberNow Link à installer des applications, puis revenez ici : l'installation reprendra.", "Allow KyberNow Link to install apps, then come back here: installation will resume."),
("updates_permission_tv", "Réglages d'Android › Applications › Sécurité et restrictions › Sources inconnues : activez KyberNow Link, puis revenez ici.", "Android Settings › Apps › Security & restrictions › Unknown sources: turn on KyberNow Link, then come back here."),
("updates_conflict", "L'app installée n'est pas signée par la clé de publication (version de développement) : désinstallez-la une fois, puis installez l'APK de la version. Vos ordinateurs sont à rajouter.", "The installed app is not signed with the release key (development build): uninstall it once, then install the release APK. You will need to add your computers again."),
("updates_install_failed", "Android a refusé l'installation (%1$s)", "Android refused the installation (%1$s)"),
("app_settings_about_body", "KyberNow Link, par Les Lignes Claires. Construit sur Kyber, sans affiliation.", "KyberNow Link, by Les Lignes Claires. Built on Kyber, not affiliated with it."),
("app_settings_licenses_body", "KyberNow et Kyber : AGPL-3.0. Archivo et Martian Mono : SIL OFL 1.1. AndroidX (dont Jetpack Compose et CameraX), Kotlin et kotlinx.coroutines, zxing, JmDNS : Apache 2.0.", "KyberNow and Kyber: AGPL-3.0. Archivo and Martian Mono: SIL OFL 1.1. AndroidX (including Jetpack Compose and CameraX), Kotlin and kotlinx.coroutines, zxing, JmDNS: Apache 2.0."),
# Manettes
("gamepads_title", "Tester les manettes", "Test controllers"),
("gamepads_none", "Aucune manette : allumez-en une, ou branchez-la.", "No controller: turn one on, or plug it in."),
("gamepads_four", "Quatre joueurs au plus sur l'ordinateur. Une cinquième manette attend la première place libre.", "Four players at most on the computer. A fifth controller waits for the first free slot."),
("gamepads_builtin", "Intégrée", "Built-in"),
("gamepads_external", "Bluetooth ou USB", "Bluetooth or USB"),
("gamepads_waiting", "en attente", "waiting"),
("gamepads_player", "J%1$d", "P%1$d"),
("gamepads_press", "Appuyez sur une touche", "Press a button"),
("gamepads_test_rumble", "Tester la vibration", "Test vibration"),
("gamepads_left_low", "Gauche · grave", "Left · low"),
("gamepads_right_high", "Droite · aiguë", "Right · high"),
("gamepads_both", "Les deux", "Both"),
("gamepads_no_rumble", "Android ne donne aucun vibreur pour cette manette.", "Android gives no vibrator for this controller."),
("gamepads_one_motor_help", "Un seul vibreur sur cet appareil : les deux moteurs du jeu y sont réunis.", "A single vibrator on this device: the game's two motors are combined."),
# Connexion et session (docs/link-ui.md, « Connexion »)
("session_failed", "La connexion a échoué", "The connection failed"),
("session_resume", "Reprendre", "Resume"),
("session_disconnect", "Se déconnecter", "Disconnect"),
("session_close", "Fermer", "Close"),
("session_send", "Envoyer", "Send"),
("session_send_enter", "Envoyer + Entrée", "Send + Enter"),
("session_ended_title", "La session s'est arrêtée", "The session stopped"),
("session_not_restored", "Les écrans ou le son de l'ordinateur n'ont pas été rétablis : voyez KyberNow Admin.", "The computer's displays or sound were not restored: see KyberNow Admin."),
("capsule_reconnecting", "Reconnexion… (%1$d sur %2$d)", "Reconnecting… (%1$d of %2$d)"),
("capsule_relaunched", "L'image a été relancée", "The picture was restarted"),
("capsule_mode_changed", "L'ordinateur est passé en %1$d × %2$d", "The computer switched to %1$d × %2$d"),
("capsule_mode_back", "L'ordinateur est revenu en %1$d × %2$d", "The computer is back to %1$d × %2$d"),
("capsule_fallback_bitrate", "Image allégée : %1$d Mbit/s", "Lighter picture: %1$d Mbit/s"),
("capsule_fallback_420", "Image allégée : 4:2:0", "Lighter picture: 4:2:0"),
("capsule_adapting", "L'écran virtuel passe en %1$d × %2$d…", "The virtual display switches to %1$d × %2$d…"),
("capsule_adapt_failed", "L'écran virtuel n'a pas pu changer", "The virtual display could not change"),
("capsule_gamepad", "%1$s branchée · J%2$d · %3$s", "%1$s connected · P%2$d · %3$s"),
("capsule_pads_unavailable", "Manettes indisponibles sur cet ordinateur.", "Controllers unavailable on this computer."),
("keys_escape", "Échap", "Esc"),
("keys_ctrl_alt_del_short", "Ctrl+Alt+Suppr", "Ctrl+Alt+Del"),
# Les indications du menu Touches (docs/link-ui.md, barre de session, « Touches »), en petit sous chaque entrée.
# Le menu Touches face à une Station Mac (docs/link-ui.md, « Face à une Station Mac »)
("keys_mac_force_quit", "⌥ ⌘ Échap", "⌥ ⌘ Esc"),
# Le panneau « Statistiques » (docs/link-ui.md, barre de session, « Statistiques » ; « Statistiques › trajet d'une image »).
("stats_waiting", "Les statistiques s'affichent dès que l'image arrive.", "Statistics appear as soon as the picture arrives."),
("stats_session_losses", "Session : %1$d images, %2$d paquets", "Session: %1$d frames, %2$d packets"),
("stats_measured", "%1$d %% des images", "%1$d%% of frames"),
("stats_sound_buffer", "tampon %1$.0f ms", "buffer %1$.0f ms"),
("stats_row_pad", "Manette", "Controller"),
("stats_pad_times", "%1$.1f ms, 95 %% sous %2$.1f ms", "%1$.1f ms, 95%% under %2$.1f ms"),
("stats_pad_wireless", "sans fil", "wireless"),
("stats_pad_usb", "USB", "USB"),
# APK d'essai seulement.
("stats_row_trial", "Essai", "Trial"),
("trial_normal", "Normal", "Normal"),
("trial_a", "A, sans vibrations", "A, no vibration"),
("trial_b", "B, sans Wi-Fi rapide", "B, no fast Wi-Fi"),
("trial_c", "C, sans les deux", "C, without both"),
# KyberNow Share (docs/link-ui.md, « Partage »). Les refus de « Rejoindre », les fins du partage et les
# raisons de « Partager » inactif sont écrits par le cœur (catalogue `share.*`), dans la langue de l'app.
# L'invité
("share_join_title", "Rejoindre avec un code", "Join with a code"),
("share_join_help", "Le code d'un partage, d'un prêt ou d'une invitation.", "The code of a share, a loan or an invitation."),
("share_join_name", "Votre prénom", "Your name"),
("share_join_button", "Rejoindre", "Join"),
("share_join_searching", "Recherche du partage…", "Looking for the share…"),
("share_join_waiting", "En attente de l'accord de l'hôte…", "Waiting for the host to accept…"),
# Invitations (docs/link-ui.md, « Invitations » ; contrat : docs/invitations.md) : « Rejoindre avec un code » tombe
# sur un code d'invitation. Les refus du mot de passe sont écrits par le cœur (`InviteError::text`).
("invite_title", "Ajouter %1$s", "Add %1$s"),
("invite_title_unnamed", "Ajouter l'ordinateur", "Add the computer"),
("invite_help", "Cette invitation ajoute l'ordinateur à vos appareils. Entrez le mot de passe donné avec le code.", "This invitation adds the computer to your devices. Enter the password given with the code."),
("invite_password", "Mot de passe", "Password"),
("invite_password_placeholder", "xxxx-xxxx-xxxx", "xxxx-xxxx-xxxx"),
("invite_password_show", "Afficher", "Show"),
("invite_password_hide", "Masquer", "Hide"),
("invite_add", "Ajouter l'ordinateur", "Add the computer"),
("invite_adding", "Ajout de %1$s…", "Adding %1$s…"),
("invite_adding_unnamed", "Ajout de l'ordinateur…", "Adding the computer…"),
("invite_added", "%1$s est ajouté.", "%1$s has been added."),
("share_guest_on", "Invité sur %1$s", "Guest on %1$s"),
("share_notice_play", "Vous pouvez jouer à la manette.", "You can play with a controller."),
("share_notice_pads_back", "Les manettes sont reprises.", "The controllers were taken back."),
("share_notice_keyboard_mouse", "Vous avez le clavier et la souris.", "You have the keyboard and mouse."),
("share_notice_keyboard_mouse_back", "Le clavier et la souris sont repris.", "The keyboard and mouse were taken back."),
("share_notice_watch", "Vous regardez de nouveau.", "You are watching again."),
# Comptes KyberNow (docs/link-ui.md, « Comptes KyberNow » ; contrat : docs/comptes.md, lot 3). Les refus du relais, les
# pastilles d'origine (« Compte », « Appairé »…) et les refus d'un ordinateur du compte sont écrits par le cœur
# (`account.*`), dans la langue de l'app ; les trois textes de repli ci-dessous ne servent que s'il n'en donne pas.
("account_sign_in", "Connecter un compte", "Connect an account"),
# Dernier relais (docs/relais-prive-et-sso.md, 5) : sans compte, le relais du dernier compte connecté, s'il n'est pas share.kybernow.app.
("account_sign_in_to", "Se connecter à %1$s", "Sign in to %1$s"),
("account_code_title", "Connecter un compte KyberNow", "Connect a KyberNow account"),
("account_signing_in", "Connexion au compte…", "Signing in…"),
("account_signed_in", "Connecté à %1$s.", "Signed in to %1$s."),
("account_code_step_scan", "Scannez le QR code avec votre téléphone,", "Scan the QR code with your phone,"),
("account_code_step_open", "ou ouvrez %1$s et entrez le code,", "or open %1$s and enter the code,"),
("account_code_step_connect", "puis touchez « Connecter ».", "then tap “Connect”."),
("account_code_qr", "QR code de connexion", "QR code to sign in"),
("account_code_waiting", "En attente de votre téléphone… Le code change dans %1$d min.", "Waiting for your phone… The code changes in %1$d min."),
("account_code_relay", "Relais : %1$s", "Relay: %1$s"),
("account_other_relay", "Un autre relais…", "Another relay…"),
("account_back", "Retour", "Back"),
("account_code_denied", "Connexion refusée sur le téléphone.", "Sign-in declined on the phone."),
("account_code_new", "Nouveau code", "New code"),
("account_relay_title", "Un autre relais", "Another relay"),
("account_relay_field", "Relais", "Relay"),
("account_relay_help", "L'adresse du relais de votre compte, si ce n'est pas share.kybernow.app.", "Your account's relay address, if it isn't share.kybernow.app."),
("account_section_help", "Créer un compte, changer son mot de passe ou le supprimer : sur la page du compte.", "Create an account, change its password or delete it: on the account's page."),
("account_manage", "Gérer le compte", "Manage account"),
("account_sign_out", "Se déconnecter", "Sign out"),
("account_sign_out_confirm", "Se déconnecter de %1$s ? Ses ordinateurs quittent cet appareil ; ceux que vous avez appairés restent.", "Sign out of %1$s? Its computers leave this device; the ones you paired stay."),
("account_add", "Ajouter un compte", "Add an account"),
("account_none", "Aucun compte.", "No account."),
("account_signed_out", "Ce compte a été déconnecté de cet appareil : reconnectez-vous.", "This account was signed out of this device: sign in again."),
("account_unknown_computer", "Cet ordinateur n'est plus sur votre compte.", "This computer is no longer on your account."),
("account_bad_relay", "Adresse du relais illisible.", "Unreadable relay address."),
# Relais privé et changement de compte (docs/relais-prive-et-sso.md, 1 et 4) : « Vérification… » sans bibliothèque
# native seulement (le cœur écrit les textes de la vérification) ; « Changer de compte » dans le menu du bouton du compte.
("account_probe_checking", "Vérification…", "Checking…"),
("account_manage_qr", "Scannez ce code avec votre téléphone pour ouvrir la page du compte.", "Scan this code with your phone to open the account's page."),
# Relais privé, appareils approuvés (docs/relais-prive-et-sso.md, 3) : Réglages de l'app › Comptes, en bas, et « Un autre
# relais… » sur un relais sans comptes à appareils approuvés ; les textes de l'attente viennent du cœur.
("account_device_code", "Code de cet appareil : %1$s", "Code of this device: %1$s"),
("account_device_code_help", "Pour un relais privé : son gestionnaire le compare avant d'accepter cet appareil.", "For a private relay: its manager compares it before accepting this device."),
("account_request_access", "Demander l'accès", "Request access"),
# Accueil et compte KyberNow (docs/link-ui.md, « Accueil et compte KyberNow » ; règles : apps/core/src/welcome.rs).
("welcome_skip", "Passer", "Skip"),
("welcome_later", "Plus tard", "Later"),
("welcome_step", "Bienvenue · %1$d / 3", "Welcome · %1$d / 3"),
("welcome_progress", "Écran %1$d sur 3", "Screen %1$d of 3"),
("welcome_continue", "Continuer", "Continue"),
("welcome1_title", "Votre ordinateur, sur tous vos appareils", "Your computer, on all your devices"),
("welcome1_body", "Jouez, travaillez et retrouvez votre bureau depuis un autre écran, comme si vous étiez devant.", "Play, work and get back to your desktop from another screen, as if you were sitting in front of it."),
("welcome2_title", "Avec un compte, tout vous suit", "With an account, everything follows you"),
("welcome2_body", "Un compte KyberNow, et vos ordinateurs vous attendent partout.", "A KyberNow account, and your computers wait for you everywhere."),
("welcome2_away_title", "Hors de chez vous", "Away from home"),
("welcome2_away_body", "Rejoignez votre ordinateur de n'importe où, sans rien régler sur votre box.", "Reach your computer from anywhere, with nothing to set up on your router."),
("welcome2_devices_title", "Tous vos appareils", "All your devices"),
("welcome2_devices_body", "Vos ordinateurs apparaissent d'eux-mêmes partout où vous vous connectez.", "Your computers show up by themselves wherever you sign in."),
("welcome2_share_title", "Partager et prêter", "Share and lend"),
("welcome2_share_body", "Invitez un ami à jouer, prêtez votre PC, ouvrez-le à la famille ou à votre équipe.", "Invite a friend to play, lend your PC, open it to your family or your team."),
("welcome2_settings_title", "Vos réglages", "Your settings"),
("welcome2_settings_body", "Profil, format et débit vous suivent d'un appareil à l'autre.", "Profile, format and bitrate follow you from one device to another."),
("welcome_create", "Créer un compte", "Create an account"),
("welcome_without", "Continuer sans compte", "Continue without an account"),
("welcome2_help", "La page de %1$s s'ouvre : votre mot de passe ne passe jamais par l'app.", "%1$s's page opens: your password never goes through the app."),
("welcome_create_notice", "Créez votre compte dans le navigateur, puis revenez ici : « Connecter un compte ».", "Create your account in the browser, then come back here: “Connect an account”."),
("welcome_tv_no_account", "Pas encore de compte ? Créez-le sur cette page.", "No account yet? Create it on this page."),
("welcome3_title", "Ajoutez votre ordinateur", "Add your computer"),
("welcome3_body", "Installez KyberNow Station sur l'ordinateur à rejoindre : sur le même réseau, il apparaît ici tout seul. Un ami vous a donné un code ? Entrez-le.", "Install KyberNow Station on the computer you want to reach: on the same network, it shows up here by itself. A friend gave you a code? Enter it."),
("welcome3_in_reach", "Ordinateurs à portée", "Computers in reach"),
("welcome3_on_network", "Sur le réseau", "On the network"),
("welcome3_add", "Ajouter", "Add"),
("welcome3_code_title", "Un code", "A code"),
("welcome3_code_body", "Un ami vous ouvre son ordinateur : entrez le code qu'il vous a donné.", "A friend opens their computer to you: enter the code they gave you."),
("welcome3_station_title", "Pas encore installé", "Not installed yet"),
("welcome3_station_body", "Téléchargez KyberNow Station sur l'ordinateur à rejoindre.", "Download KyberNow Station on the computer you want to reach."),
# « Envoyer le journal » (Réglages › À propos) : un fichier texte de ce qui s'est passé, partagé par la feuille de partage.
("journal_send", "Envoyer le journal", "Send the log"),
("journal_preparing", "Préparation du journal…", "Preparing the log…"),
# Au téléviseur, par un QR code : le journal chiffré sur l'appareil, déposé sur le relais, ouvert par le téléphone
# (docs/link-ui.md, « Réglages de l'app › À propos » ; docs/relais.md, « Dépôt d'un journal »).
("journal_unreachable", "Le relais ne répond pas : vérifiez la connexion à Internet, puis réessayez.", "The relay isn't answering: check the internet connection, then try again."),

# Sans compte, ensuite : la carte du compte, « Hors de chez vous ? », le bandeau après un appairage.
("account_card_eyebrow", "Compte KyberNow", "KyberNow account"),
("account_card_title", "Retrouvez vos ordinateurs partout", "Find your computers everywhere"),
("account_card_body", "Sur tous vos appareils, même hors de chez vous.", "On all your devices, even away from home."),
("account_card_close", "Fermer", "Close"),
("account_card_never", "Ne plus afficher", "Don't show again"),
("away_hint_title", "Hors de chez vous ?", "Away from home?"),
("away_hint_body", "%1$s n'est pas sur ce réseau. Pour le rejoindre d'où vous êtes, connectez un compte KyberNow : votre ordinateur vous suit partout, sans rien régler sur votre box.", "%1$s isn't on this network. To reach it from where you are, connect a KyberNow account: your computer follows you everywhere, with nothing to set up on your router."),
("away_hint_not_now", "Pas maintenant", "Not now"),
("paired_hint", "Retrouvez-le aussi hors de chez vous et sur vos autres appareils : connectez un compte KyberNow.", "Find it away from home and on your other devices too: connect a KyberNow account."),
# « Qualité de l'image » (« Rejoindre », barre et menu d'un invité). La qualité reçue (« 1080p · 60 Hz ») et les avis
# de la Station (« Image allégée pour suivre. ») sont écrits par le cœur, dans la langue de l'app.
("share_quality_title", "Qualité de l'image", "Picture quality"),
("share_quality_auto", "Auto", "Auto"),
("share_quality_host", "Comme l'hôte", "Same as host"),
("share_quality_2160p60", "4K · 60 Hz", "4K · 60 Hz"),
("share_quality_1080p60", "1080p · 60 Hz", "1080p · 60 Hz"),
("share_quality_720p30", "720p · 30 Hz", "720p · 30 Hz"),
# L'hôte
("share_code_label", "Code", "Code"),
("share_help", "Sur le même réseau : « Rejoindre avec un code » dans KyberNow Link, ou ce lien dans un navigateur.", "On the same network: “Join with a code” in KyberNow Link, or this link in a browser."),
("share_help_relay", "Sur le même réseau ou ailleurs : « Rejoindre avec un code » dans KyberNow Link, ou ce lien dans un navigateur. Hors de chez vous, vous acceptez chaque invité.", "On the same network or elsewhere: “Join with a code” in KyberNow Link, or this link in a browser. Away from home, you accept each guest."),
("share_relay_preparing", "Préparation du lien hors de chez vous…", "Getting the away-from-home link ready…"),
("share_relay_unreachable", "Pas encore joignable hors de chez vous.", "Not reachable away from home yet."),
("share_request_notice", "%1$s demande à rejoindre.", "%1$s wants to join."),
("share_away", "hors de chez vous", "away from home"),
("share_guest_spectator", "%1$s · Spectateur", "%1$s · Spectator"),
("share_guest_player", "%1$s · Joueur", "%1$s · Player"),
("share_guest_kbm", "%1$s · Clavier et souris", "%1$s · Keyboard and mouse"),
("share_guest_player_kbm", "%1$s · Joueur, clavier et souris", "%1$s · Player, keyboard and mouse"),
("share_limit", "Quatre invités au plus.", "Four guests at most."),
("share_since", "depuis %1$s", "for %1$s"),
("share_duration_short", "moins d'une minute", "under a minute"),
("share_app_mac", "Mac", "Mac"),
("share_app_windows", "Windows", "Windows"),
("share_app_linux", "Linux", "Linux"),
("share_app_ios", "iPhone ou iPad", "iPhone or iPad"),
("share_app_tvos", "Apple TV", "Apple TV"),
("share_app_android", "Android", "Android"),
("share_app_webos", "Téléviseur LG", "LG TV"),
("share_app_web", "Navigateur", "Browser"),
# Prêt de l'ordinateur (docs/link-ui.md, « Prêt de l'ordinateur (KyberNow Share) » ; contrat : docs/pret.md). Les refus,
# les préavis et les fins (« {hôte} a refusé. », « Fin du prêt dans 2 min : sauvegardez votre partie. », « Le prêt est
# terminé. »…) sont écrits par le cœur, dans la langue de l'app.
# L'hôte, dans la barre de session.
("lend_duration_1h", "1 heure", "1 hour"),
("lend_duration_2h", "2 heures", "2 hours"),
("lend_duration_4h", "4 heures", "4 hours"),
("lend_duration_open", "Jusqu'à ce que je reprenne", "Until I take it back"),
("lend_steam_friend", "Son compte Steam", "Their Steam account"),
("lend_steam_host", "Votre compte Steam", "Your Steam account"),
("lend_qr_label", "QR code du prêt", "QR code for the loan"),
("lend_off", "Le prêt est coupé dans Admin (page « Prêt »).", "Lending is off in Admin (“Lending” page)."),
("lend_too_old", "Le prêt demande KyberNow Station 0.9.0 ou plus récente.", "Lending needs KyberNow Station 0.9.0 or later."),
# `lend.available` faux dans l'info de la Station (« Textes des apps »).
("lend_unavailable", "Le prêt n'est pas possible sur cet ordinateur.", "Lending isn't possible on this computer."),
("lend_request_wants", "%1$s veut emprunter l'ordinateur.", "%1$s wants to borrow the computer."),
("lend_accept_closes", "Votre session va se fermer.", "Your session will close."),
("lend_slot_start", "Créneau de %1$s : l'ordinateur lui est prêté dans 2 min.", "%1$s's time slot: the computer is lent to them in 2 min."),
# L'hôte, pendant un prêt (accueil de l'ordinateur, panneau).
("lend_lent_to", "Prêté à %1$s", "Lent to %1$s"),
("lend_take_back", "Reprendre l'ordinateur", "Take back the computer"),
("lend_taking_back", "Reprise dans %1$s", "Taking back in %1$s"),
("lend_take_back_now", "Reprendre tout de suite", "Take back now"),
# L'ami : la carte de l'accueil, l'ajout, l'attente, la barre, la fin.
("lend_card_title", "Ordinateur de %1$s", "%1$s's computer"),
("lend_slot_next", "Votre créneau : %1$s, %2$s – %3$s", "Your time slot: %1$s, %2$s – %3$s"),
("lend_slot_now", "Votre créneau, jusqu'à %1$s", "Your time slot, until %1$s"),
("lend_borrow", "Emprunter", "Borrow"),
("lend_ask", "Demander à %1$s", "Ask %1$s"),
("lend_with_account", "Avec un compte d'ami", "With a friend account"),
("lend_account_short", "Un ami vous en a créé un dans Admin", "A friend made one for you in Admin"),
("lend_account_way", "L'identifiant et le mot de passe créés pour vous dans Admin, sur le même réseau que l'ordinateur.", "The username and password created for you in Admin, on the same network as the computer."),
("lend_remember", "Retenir le mot de passe", "Remember password"),
("lend_invited", "%1$s vous prête son ordinateur.", "%1$s is lending you their computer."),
("lend_add", "Ajouter", "Add"),
("lend_waiting", "En attente de %1$s…", "Waiting for %1$s…"),
("lend_preparing", "Préparation de l'ordinateur", "Preparing the computer"),
("lend_left", "Encore %1$s", "%1$s left"),
("lend_until_taken", "Jusqu'à ce que %1$s reprenne", "Until %1$s takes it back"),
("lend_come_back_hint", "Vous pouvez revenir pendant 15 min.", "You can come back for 15 min."),
("lend_come_back", "Revenir", "Come back"),
# « Textes des apps » de docs/link-ui.md : retirer l'ordinateur d'un ami (élision : « d'Hugo »), le lien d'invitation
# illisible, le mot de passe pas retenu, la carte de fin (surtitre ; l'ordinateur rendu, le prêt arrêté : les textes du
# cœur d'abord, ceux-ci s'il n'en donne pas).
("lend_remove_confirm", "Retirer l'ordinateur de %1$s de cet appareil ?", "Remove %1$s's computer from this device?"),
("lend_remove_confirm_elided", "Retirer l'ordinateur d'%1$s de cet appareil ?", "Remove %1$s's computer from this device?"),
("lend_invite_unreadable", "Ce lien d'invitation est illisible.", "This invitation link can't be read."),
("share_link_unreadable", "Ce lien de partage est illisible.", "This share link cannot be read."),
("lend_password_needed", "Entrez votre mot de passe pour emprunter.", "Enter your password to borrow."),
("lend_end_left", "Vous avez rendu l'ordinateur.", "You gave back the computer."),
("lend_end_stopped", "Le prêt s'est arrêté.", "The loan has stopped."),

# Consoles PlayStation (docs/link-ui.md, « Consoles PlayStation » ; contrat : docs/playstation.md). « PS5 » et « PS4 » en
# toutes lettres, aucun logo de Sony.
("ps_on", "Allumée", "On"),
("ps_standby", "En veille", "In rest mode"),
("ps_play", "Jouer", "Play"),
("ps_wake_play", "Réveiller et jouer", "Wake and play"),
("ps_waking", "Réveil de la console…", "Waking the console…"),
("ps_pair", "Associer", "Pair"),
("ps_auto", "Auto", "Auto"),
("ps_custom", "Personnalisé", "Custom"),
("ps_hdr", "HDR", "HDR"),
("ps_hdr_on", "HDR, allumé", "HDR, on"),
("ps_hdr_off", "HDR, éteint", "HDR, off"),
("ps_hdr_help", "Couleurs plus riches et lumières plus vives, sur cet écran HDR.", "Richer colours and brighter highlights, on this HDR screen."),
("ps_hdr_needs_hevc", "Le HDR demande le format HEVC ou AV1.", "HDR needs the HEVC or AV1 format."),
("ps_hdr_no_decoder", "Cet appareil ne décode pas le HDR.", "This device can't decode HDR."),
("ps_hdr_ps4", "La PS4 n'envoie que du H.264.", "The PS4 only sends H.264."),
("ps_model_line", "%1$s · %2$s", "%1$s · %2$s"),
("ps_tab", "PlayStation", "PlayStation"),
("ps_accounts_title", "Comptes PlayStation Network", "PlayStation Network accounts"),
("ps_no_account", "Aucun compte : ajoutez-en un pour associer une console.", "No account: add one to pair a console."),
("ps_no_console_of_account", "Aucune console", "No console"),
("ps_one_console", "1 console", "1 console"),
("ps_n_consoles", "%1$d consoles", "%1$d consoles"),
("ps_rename", "Renommer", "Rename"),
("ps_remove", "Retirer", "Remove"),
("ps_add_account", "Ajouter un compte", "Add an account"),
("ps_account_exists", "Ce compte est déjà là.", "This account is already here."),
("ps_remove_account_none", "Retirer le compte %1$s ?", "Remove the account %1$s?"),
("ps_remove_account_one", "Retirer le compte %1$s et sa console ?", "Remove the account %1$s and its console?"),
("ps_remove_account_many", "Retirer le compte %1$s et ses %2$d consoles ?", "Remove the account %1$s and its %2$d consoles?"),
("ps_remove_account_body", "Ses associations sont effacées de cet appareil. Une console associée aussi avec un autre compte reste, avec cet autre compte.", "Its pairings are erased from this device. A console also paired with another account stays, with that other account."),
("ps_legacy_account", "Compte PlayStation", "PlayStation account"),
("ps_consoles_title", "Consoles sur ce réseau", "Consoles on this network"),
("ps_no_console_found", "Allumez-la ou mettez-la en veille. Sur un autre réseau, revenez en arrière et choisissez « Entrer une adresse ».", "Turn it on or put it in rest mode. On another network, go back and choose \"Enter an address\"."),
("ps_paired_with", "Associée : %1$s", "Paired: %1$s"),
("ps_pair_other", "Associer avec un autre compte", "Pair with another account"),
("ps_console_unreachable", "Console injoignable.", "Console unreachable."),
("ps_which_account", "Avec quel compte ?", "Which account?"),
("ps_account_intro", "Connectez-vous au compte PlayStation Network à associer. KyberNow lit seulement l'identifiant et le pseudo du compte, une seule fois.", "Sign in to the PlayStation Network account to pair. KyberNow only reads the account's ID and online ID, once."),
("ps_sign_in", "Se connecter à PlayStation Network", "Sign in to PlayStation Network"),
("ps_by_hand", "Saisir l'identifiant à la main", "Enter the ID by hand"),
("ps_account_id", "Identifiant du compte", "Account ID"),
("ps_account_name", "Nom", "Name"),
("ps_account_name_help", "Pour le reconnaître dans la liste.", "To recognise it in the list."),
("ps_continue", "Continuer", "Continue"),
("ps_id_not_read", "Identifiant du compte non lu : réessayez, ou saisissez-le à la main.", "Couldn't read the account ID: try again, or enter it by hand."),
("ps_account_line", "Compte : %1$s", "Account: %1$s"),
("ps_code_help", "Sur la console : Réglages › Système › Lecture à distance › Associer un appareil. Saisissez le code affiché.", "On the console: Settings › System › Remote Play › Link Device. Enter the code shown."),
("ps_code_field", "Code à 8 chiffres", "8-digit code"),
("ps_no_answer", "La console ne répond pas : gardez l'écran « Associer un appareil » ouvert.", "The console isn't answering: keep the “Link Device” screen open."),
("ps_wrong_code", "Code refusé : il change toutes les 5 minutes.", "Code refused: it changes every 5 minutes."),
("ps_account_refused", "La console refuse ce compte.", "The console refuses this account."),
("ps_send_title", "Envoyer à un appareil", "Send to a device"),
("ps_send_none", "Aucun appareil en attente. Sur la télé ou l'autre appareil : Ajouter une console › Recevoir d'un autre appareil.", "No device waiting. On the TV or the other device: Add a console › Receive from another device."),
("ps_send_code_help", "Saisissez le code affiché sur %1$s.", "Enter the code shown on %1$s."),
("ps_send_code_field", "Code à 6 chiffres", "6-digit code"),
("ps_send", "Envoyer", "Send"),
("ps_sent", "Comptes et consoles envoyés à %1$s.", "Accounts and consoles sent to %1$s."),
("ps_send_refused", "Code refusé : vérifiez-le sur %1$s.", "Code refused: check it on %1$s."),
("ps_send_unreachable", "%1$s ne répond plus.", "%1$s isn't answering any more."),
("ps_receive_title", "Recevoir d'un autre appareil", "Receive from another device"),
("ps_receive_help", "Sur votre Mac, votre PC ou votre téléphone : Ajouter un ordinateur ou une console › PlayStation › Envoyer à un appareil, puis saisissez ce code.", "On your Mac, PC or phone: Add a computer or a console › PlayStation › Send to a device, then enter this code."),
("ps_received", "%1$s et %2$s reçus.", "%1$s and %2$s received."),
("ps_two", "%1$s et %2$s", "%1$s and %2$s"),
("ps_received_short", "C'est arrivé", "It has arrived"),
("ps_received_accounts_one", "1 compte", "1 account"),
("ps_received_accounts_many", "%1$d comptes", "%1$d accounts"),
("ps_received_consoles_one", "1 console", "1 console"),
("ps_received_consoles_many", "%1$d consoles", "%1$d consoles"),
("ps_code_expired", "Code expiré.", "Code expired."),
("ps_new_code", "Nouveau code", "New code"),
("ps_settings_for", "Réglages de %1$s", "Settings for %1$s"),
("ps_settings_for_elided", "Réglages d'%1$s", "Settings for %1$s"),
("ps_section_picture", "Image", "Picture"),
("ps_resolution", "Définition", "Resolution"),
("ps_resolution_auto_help", "La plus haute que la console accepte : 1080p.", "The highest the console accepts: 1080p."),
("ps_fps", "Images par seconde", "Frame rate"),
("ps_fps_n", "%1$d i/s", "%1$d fps"),
("ps_bitrate", "Débit", "Bitrate"),
("ps_bitrate_auto_help", "Suit la définition.", "Follows the resolution."),
("ps_mbps", "%1$d Mbit/s", "%1$d Mbit/s"),
("ps_format", "Format", "Format"),
("ps_format_auto_help", "H.265 si cet appareil le lit.", "H.265 if this device can play it."),
("ps_format_h264_help", "Sans HDR.", "No HDR."),
("ps_section_controls", "Commandes", "Controls"),
("ps_controls_help", "Le clavier et la souris tiennent lieu de manette. Une manette branchée les remplace.", "The keyboard and mouse stand in for a controller. A connected controller replaces them."),
("ps_rumble", "Vibrations", "Rumble"),
("ps_triggers", "Gâchettes adaptatives", "Adaptive triggers"),
("ps_intensity_help", "Pour la DualSense. Les vibrations HD passent par la manette branchée en USB.", "For the DualSense. HD haptics go through the controller plugged in over USB."),
("ps_android_triggers", "Android ne donne pas accès aux gâchettes adaptatives ni aux vibrations HD : la DualSense reçoit des vibrations simples.", "Android doesn't give access to adaptive triggers or HD haptics: the DualSense gets simple rumble."),
("ps_percent", "%1$d\u00a0%%", "%1$d%%"),
("ps_percent_off", "Coupé", "Off"),
("ps_default_layout", "Disposition par défaut", "Default layout"),
("ps_remove_console", "Retirer la console", "Remove the console"),
("ps_remove_console_confirm", "Retirer %1$s de cet appareil ?", "Remove %1$s from this device?"),
("ps_connecting", "Connexion à la console…", "Connecting to the console…"),
("ps_end_in_use", "La console est déjà jouée à distance par un autre appareil.", "The console is already being played remotely by another device."),
("ps_end_not_paired", "La console ne reconnaît plus cet appareil : associez-la de nouveau.", "The console no longer recognises this device: pair it again."),
("ps_end_unreachable", "La console ne répond pas.", "The console isn't answering."),
("ps_end_decoder", "Cet appareil n'arrive pas à afficher l'image de la console. Essayez un autre format ou une définition plus basse dans ses réglages.", "This device can't show the console's picture. Try another format or a lower resolution in its settings."),
("ps_end_remote", "La console a terminé la partie.", "The console ended the session."),
("ps_stats_asked", "%1$d × %2$d · %3$d i/s · %4$s · %5$d Mbit/s demandés", "%1$d × %2$d · %3$d fps · %4$s · %5$d Mbit/s requested"),
("ps_stats_asked_hdr", "%1$d × %2$d · %3$d i/s · %4$s · HDR · %5$d Mbit/s demandés", "%1$d × %2$d · %3$d fps · %4$s · HDR · %5$d Mbit/s requested"),
("ps_stats_received", "Reçu : %1$d i/s · %2$s Mbit/s", "Received: %1$d fps · %2$s Mbit/s"),
("ps_stats_losses", "Images perdues : %1$d · réparées : %2$d", "Pictures lost: %1$d · repaired: %2$d"),
("ps_keyboard_banner", "Tapez votre texte · Entrée pour valider · Échap pour annuler", "Type your text · Return to accept · Escape to cancel"),
("ps_keyboard_banner_touch", "Tapez votre texte · ✓ pour valider · ✕ pour annuler", "Type your text · ✓ to accept · ✕ to cancel"),
("ps_sign_in_title", "PlayStation Network", "PlayStation Network"),
("ps_action_left_stick_up", "Stick gauche vers le haut", "Left stick up"),
("ps_action_left_stick_down", "Stick gauche vers le bas", "Left stick down"),
("ps_action_left_stick_left", "Stick gauche vers la gauche", "Left stick left"),
("ps_action_left_stick_right", "Stick gauche vers la droite", "Left stick right"),
("ps_action_cross", "Croix", "Cross"),
("ps_action_circle", "Rond", "Circle"),
("ps_action_square", "Carré", "Square"),
("ps_action_triangle", "Triangle", "Triangle"),
("ps_action_l1", "L1", "L1"),
("ps_action_r1", "R1", "R1"),
("ps_action_l2", "L2", "L2"),
("ps_action_r2", "R2", "R2"),
("ps_action_l3", "L3", "L3"),
("ps_action_r3", "R3", "R3"),
("ps_action_dpad_up", "Croix directionnelle vers le haut", "D-pad up"),
("ps_action_dpad_down", "Croix directionnelle vers le bas", "D-pad down"),
("ps_action_dpad_left", "Croix directionnelle vers la gauche", "D-pad left"),
("ps_action_dpad_right", "Croix directionnelle vers la droite", "D-pad right"),
("ps_action_options", "Options", "Options"),
("ps_action_create", "Create", "Create"),
("ps_action_ps", "Bouton PS", "PS button"),
("ps_action_touchpad", "Pavé tactile", "Touchpad"),
("ps_action_right_stick_up", "Stick droit vers le haut", "Right stick up"),
("ps_action_right_stick_down", "Stick droit vers le bas", "Right stick down"),
("ps_action_right_stick_left", "Stick droit vers la gauche", "Right stick left"),
("ps_action_right_stick_right", "Stick droit vers la droite", "Right stick right"),
("ps_input_left_click", "Clic gauche", "Left click"),
("ps_input_right_click", "Clic droit", "Right click"),
("ps_input_middle_click", "Clic du milieu", "Middle click"),
("ps_input_button4", "Bouton 4", "Button 4"),
("ps_input_button5", "Bouton 5", "Button 5"),
("ps_input_space", "Espace", "Space"),
("ps_input_none", "Aucune", "None"),
("ps_press_key", "Appuyez sur une touche ou cliquez…", "Press a key or click…"),
("ps_press_key_help", "Échap annule, Effacement retire la touche.", "Escape cancels, Backspace removes the key."),
("ps_mouse_stick", "La souris tient le stick droit", "The mouse holds the right stick"),
("ps_sensitivity", "Sensibilité", "Sensitivity"),
("ps_curve", "Réactivité au départ", "Starting response"),
("ps_curve_soft", "Douce", "Soft"),
("ps_curve_normal", "Normale", "Normal"),
("ps_curve_brisk", "Vive", "Brisk"),
("ps_deadzone", "Inclinaison minimale", "Minimum tilt"),
("ps_deadzone_help", "Pour passer la zone morte des jeux.", "To get past games' dead zone."),
("ps_invert_y", "Inverser l'axe vertical", "Invert vertical axis"),
# Caméra de l'appareil (docs/link-ui.md, « Caméra de l'appareil »)
("camera_indicator", "● Caméra", "● Camera"),
("camera_front", "Caméra avant", "Front camera"),
("camera_back", "Caméra arrière", "Back camera"),
("camera_external", "Caméra externe", "External camera"),
("keys_delete", "Suppr", "Del"),
("this_phone", "Ce téléphone", "This phone"),
("this_tablet", "Cette tablette", "This tablet"),
("settings_sharp_by_profile", "Vient avec les profils Bureau et Max.", "Comes with the Desktop and Max profiles."),
]

# Pluriels : (clé, {quantité: (français, anglais)}). Android choisit la quantité selon la langue :
# en français, 0 et 1 sont au singulier (« 0 invité »).
PLURALS = [
("share_guests", {
    "one": ("%d invité", "%d guest"),
    "many": ("%d invités", "%d guests"),
    "other": ("%d invités", "%d guests"),
}),
# « 1 demande », « 2 demandes » : les invités venus par le relais qui attendent l'accord de l'hôte (en français, 0 et 1 au singulier).
("share_requests", {
    "one": ("%d demande", "%d request"),
    "many": ("%d demandes", "%d requests"),
    "other": ("%d demandes", "%d requests"),
}),
]

def esc(s):
    s = s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
    s = s.replace("\\", "\\\\").replace("'", "\\'").replace('"', '\\"')
    if s.startswith("@") or s.startswith("?"):
        s = "\\" + s
    return s

def write(path, idx, f):
    out = ['<?xml version="1.0" encoding="utf-8"?>', "<!-- Généré par apps/android/scripts/strings.py : modifier ce script, pas ce fichier. -->", "<resources>"]
    for row in S:
        key, text = row[0], row[idx]
        text = f(text)
        extra = ""
        fmt = ' formatted="true"' if "%" in text else ""
        out.append(f'    <string name="{key}"{extra}{fmt}>{esc(text)}</string>')
    for key, forms in PLURALS:
        out.append(f'    <plurals name="{key}">')
        for quantity, texts in forms.items():
            # « many » n'existe qu'en français (millions) ; l'anglais n'a que « one » et « other ».
            if quantity == "many" and idx == 2:
                continue
            out.append(f'        <item quantity="{quantity}">{esc(f(texts[idx - 1]))}</item>')
        out.append("    </plurals>")
    out.append("</resources>")
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_text("\n".join(out) + "\n", encoding="utf-8")

def render(idx, f):
    tmp = Path(__import__("tempfile").mkdtemp()) / "strings.xml"
    write(tmp, idx, f)
    return tmp.read_text(encoding="utf-8")

keys = [r[0] for r in S]
assert len(keys) == len(set(keys)), "clé en double"
args = [a for a in sys.argv[1:] if a != "--check"]
res = Path(args[0]) if args else Path(__file__).resolve().parents[1] / "app/src/main/res"
targets = [(res / "values/strings.xml", 2, units), (res / "values-fr/strings.xml", 1, fr)]
if "--check" in sys.argv[1:]:
    bad = [str(path) for path, idx, f in targets if not path.exists() or path.read_text(encoding="utf-8") != render(idx, f)]
    if bad:
        print("textes Android à régénérer (python3 apps/android/scripts/strings.py) : " + ", ".join(bad), file=sys.stderr)
        sys.exit(1)
    print(len(S), "textes, à jour")
    sys.exit(0)
for path, idx, f in targets:
    write(path, idx, f)
print(len(S), "textes")
