//! KyberNow Link pour Windows. Sans argument : l'app (accueil, ajout, réglages,
//! session). Avec une adresse : une session directe en ligne de commande
//! (`kybernow --help`). Voir apps/windows/README.md.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("KyberNow Link pour Windows ne se compile que pour Windows (apps/windows/scripts/build.sh).");
}

// Comptes KyberNow : identifiant d'un ordinateur d'un compte, relevés,
// pastilles d'origine, réponses à l'interface (se teste sur le Mac).
#[cfg_attr(not(windows), allow(dead_code))]
mod accounts;
#[cfg(windows)]
mod audio;
// Profil Auto : le décodage des extraits du test par le décodeur de l'app,
// dans un processus à part (`--decode-samples`).
#[cfg(windows)]
mod autotest_decode;
#[cfg(windows)]
mod camera;
#[cfg(windows)]
mod cli;
// Consoles PlayStation : comptes, associations, état, envoi entre appareils
// (se teste sur le Mac).
#[cfg_attr(not(windows), allow(dead_code))]
mod consoles;
#[cfg(windows)]
mod decoder;
// Les écrans de ce PC : la relève est Windows, le reste (conversion pour le
// cœur, point sous un écran) se teste sur le Mac.
#[cfg_attr(not(windows), allow(dead_code))]
mod displays;
#[cfg(windows)]
mod discovery;
// Agrandir l'image à la taille de l'écran : l'agrandisseur Direct3D, puis son
// essai hors ligne.
#[cfg(windows)]
mod upscaler;
#[cfg(windows)]
mod upscale_test;
// Plusieurs ordinateurs à la fois : la session active et « Garder le son »,
// le point d'application unique (se teste sur le Mac).
#[cfg_attr(not(windows), allow(dead_code))]
mod focus;
// Règles et dessins sans rien de Windows (menu de l'icône, suivis, dessin de
// l'icône, textes) : compilés partout pour se tester sur le Mac.
#[cfg_attr(not(windows), allow(dead_code))]
mod follow;
#[cfg_attr(not(windows), allow(dead_code))]
mod glyph;
// Fichiers de l'app : dossier, écriture atomique, relecture (se teste sur le Mac).
#[cfg_attr(not(windows), allow(dead_code))]
mod files;
// « Bouton flottant » : place, glisser, place de la barre et dessin (se
// testent sur le Mac), puis sa fenêtre de Windows.
#[cfg_attr(not(windows), allow(dead_code))]
mod floating;
#[cfg(windows)]
mod fonds;
#[cfg(windows)]
mod gpu;
// HDR : écrans de ce PC (Windows), règles et courbes du rendu (se testent sur le Mac).
#[cfg_attr(not(windows), allow(dead_code))]
mod hdr;
// Capsules transparentes sur l'image (aides d'une partie, signes d'une session).
#[cfg(windows)]
mod hint;
#[cfg(windows)]
mod host;
#[cfg(windows)]
mod i18n;
#[cfg(windows)]
mod instance;
// Invitations : l'ordinateur ajouté de loin, ses réponses à l'interface (se
// teste sur le Mac).
#[cfg_attr(not(windows), allow(dead_code))]
mod inviting;
// Prêt de l'ordinateur : ordinateurs empruntés, panneau de l'hôte, barre de
// l'ami (se teste sur le Mac).
#[cfg_attr(not(windows), allow(dead_code))]
mod lending;
// « Envoyer le journal » : le fichier (se teste sur le Mac), puis la fenêtre
// « Partager » de Windows.
#[cfg_attr(not(windows), allow(dead_code))]
mod journal;
#[cfg_attr(not(windows), allow(dead_code))]
mod link;
#[cfg(windows)]
mod login;
#[cfg_attr(not(windows), allow(dead_code))]
mod menu;
// Le micro de ce PC vers l'ordinateur (docs/micro.md) : capture WASAPI.
#[cfg(windows)]
mod micro;
// Souris en mode relatif : écarts d'une souris absolue (se teste sur le Mac).
#[cfg_attr(not(windows), allow(dead_code))]
mod mouse;
// Verrous repris même empoisonnés (se teste sur le Mac).
#[cfg_attr(not(windows), allow(dead_code))]
mod sync;
// Ce PC comme écran en plus d'un autre ordinateur (se teste sur le Mac).
#[cfg_attr(not(windows), allow(dead_code))]
mod near;
#[cfg_attr(not(windows), allow(dead_code))]
mod notice;
// Ce que l'app trace dans l'image d'une session : verre, témoins (se teste sur le Mac).
#[cfg_attr(not(windows), allow(dead_code))]
mod overlay;
#[cfg(windows)]
mod pages;
#[cfg_attr(not(windows), allow(dead_code))]
mod panel;
#[cfg(windows)]
mod pasteboard;
#[cfg(windows)]
mod pc;
// PyroWave (docs/pyrowave-client-windows.md) : décodeur Vulkan sur les
// textures de Direct3D 11 ; son paquet de configuration se teste sur le Mac.
#[cfg(windows)]
mod pyrowave;
#[cfg(windows)]
mod pyrowave_test;
// « Manette vue par les jeux » : l'ancien choix repris (se teste sur le Mac).
mod pads;
// Un son de l'interface, plus bas pendant une session (se teste sur le Mac).
mod quiet;
#[cfg_attr(not(windows), allow(dead_code))]
mod sticks;
// Le relais : route d'un ordinateur, relais d'un code, présence, chemin d'une
// session, textes des refus (se teste sur le Mac).
#[cfg_attr(not(windows), allow(dead_code))]
mod relais;
// Consoles PlayStation : la partie (fenêtre, image, son, entrées) et les
// vibrations HD par la DualSense en USB ; les touches se testent sur le Mac.
#[cfg(windows)]
mod ps_haptics;
#[cfg_attr(not(windows), allow(dead_code))]
mod ps_keys;
#[cfg(windows)]
mod ps_session;
#[cfg(windows)]
mod render;
#[cfg(windows)]
mod snapshot;
#[cfg(windows)]
mod shell;
// Raccourcis : la liste, l'avis et les textes du cœur pour cette app, la
// touche « / » de la disposition du clavier (se teste sur le Mac).
#[cfg_attr(not(windows), allow(dead_code))]
mod shortcuts;
#[cfg_attr(not(windows), allow(dead_code))]
mod space;
#[cfg(windows)]
mod store;
#[cfg(windows)]
mod system;
// KyberNow Share : Stations à essayer, prénom, panneau de l'hôte, QR code, avis
// de rôle (se teste sur le Mac).
#[cfg_attr(not(windows), allow(dead_code))]
mod sharing;
// Statistiques : la ligne « Débit visé » et le trait de sa courbe (se teste
// sur le Mac).
#[cfg_attr(not(windows), allow(dead_code))]
mod screens;
#[cfg_attr(not(windows), allow(dead_code))]
mod target;
#[cfg_attr(not(windows), allow(dead_code))]
mod text;
// Réglages synchronisés par le compte : ce qui part, ce qui s'applique, ce qui
// reste à renvoyer (se teste sur le Mac).
#[cfg_attr(not(windows), allow(dead_code))]
mod synced;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod video;
// WASAPI commun au son et au micro.
#[cfg(windows)]
mod wasapi;
#[cfg(windows)]
mod window;
// Accueil au premier lancement et carte du compte KyberNow : ce que
// l'interface lit (se teste sur le Mac).
#[cfg_attr(not(windows), allow(dead_code))]
mod welcome;

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Langue de Windows, ou celle choisie dans les réglages de l'app.
    i18n::apply(&ui::load_prefs().language);
    // L'app : sans argument, ou ouverte par un lien, la barre des tâches, une
    // notification ou l'installateur. Le reste : la ligne de commande.
    // `--background` : ouverture de session ; `--quit` : l'installateur la ferme.
    let app = args
        .first()
        .is_none_or(|a| a.starts_with("kybernow://") || ["--connect", "--add", "--updated", "--background", "--quit"].contains(&a.as_str()));
    if !app {
        // Sonde et options de l'installateur : leur propre journal, celui de
        // l'app (dernière session) reste intact.
        let has = |f: &str| args.iter().any(|a| a == f);
        let name = if has("--probe-json") {
            "kybernow-probe"
        } else if has("--decode-samples") {
            "kybernow-autotest"
        } else if has("--setup-shell") || has("--clear-shell") || has("--forget-all") {
            "kybernow-setup"
        } else {
            "kybernow"
        };
        system::init_logging(name);
            system::dpi_aware();
        // Lancée depuis un terminal : on écrit dans le sien.
        system::attach_console();
        std::process::exit(cli::main());
    }
    // L'installateur ferme l'app (`--quit`) : transmis à l'app ouverte, sans
    // attendre la fin de l'installation (elle attendrait celle-ci).
    if args.first().is_some_and(|a| a == "--quit") {
        if !instance::claim() {
            let _ = instance::forward(&args);
        }
        return;
    }
    // Déjà ouverte : elle reçoit la demande, celle-ci s'arrête (sans toucher
    // à son journal), même si la transmission échoue (jamais deux apps).
    // Mise à jour en cours (app rouverte pendant l'installation) : on attend
    // qu'elle finisse plutôt que de verrouiller les fichiers qu'elle remplace.
    instance::wait_for_setup();
    if !instance::claim() {
        let _ = instance::forward(&args);
        return;
    }
    instance::listen();
    system::init_logging("kybernow");
    system::dpi_aware();
    ui::run(args);
}
