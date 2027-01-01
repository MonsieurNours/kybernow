//! Le seul endroit qui dit ce qui est disponible. Une fonction dessinée dans les maquettes et pas encore développée, ou pas
//! encore réunie, reste ici à `false` : la vitrine la montre, l'app jamais.

use std::cell::Cell;

/// Les fonctions de la refonte qui attendent leur moteur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fonction {
    /// 3 : la rangée « Jeux et apps » à l'accueil (PR 35).
    Titres,
    /// 4 : la connexion directe hors de chez soi.
    ConnexionDirecte,
    /// 5 : le modèle de manette vu par les jeux.
    ManetteVue,
    /// 6 : un appareil comme écran en plus.
    EcranEnPlus,
    /// 7 : continuer la session sur un autre appareil.
    Continuer,
    /// 8 : l'écran suit la fenêtre.
    CommeLaFenetre,
    /// 10 : l'image reçue d'un ordinateur, agrandie avec netteté.
    Agrandissement,
    /// La même chose pour une partie sur une console.
    AgrandissementConsole,
    /// 12 : la fin des sessions inactives.
    Inactivite,
    /// Ajouter un ordinateur sans être devant : son identifiant et son mot de passe Admin.
    SansEtreDevant,
    /// Le lanceur de l'emprunteur dessiné par l'app : la Station montre le sien dans l'image, et n'en donne pas la liste.
    Lanceur,
    /// « Pas cette fois » : annuler le créneau d'un ami. La Station sait refuser une demande, pas un créneau.
    PasCetteFois,
    /// Changer d'ordinateur par une liste de travail (« Studio Méridien ») : les équipes du compte.
    Listes,
}

thread_local! {
    static VITRINE: Cell<bool> = const { Cell::new(false) };
    static WINDOW: Cell<bool> = const { Cell::new(false) };
    static UPSCALES: Cell<bool> = const { Cell::new(false) };
}

/// L'app a une fenêtre que l'on redimensionne, et sait la faire suivre : un bureau, jamais une télé ni une console portable.
pub fn window_follows(on: bool) {
    WINDOW.set(on);
}

/// L'app sait agrandir l'image d'un ordinateur, ici et maintenant : ni sur un téléviseur LG, ni sur un Raspberry Pi.
pub fn upscales(on: bool) {
    UPSCALES.set(on);
}

/// La vitrine montre tout, telle que dessinée.
pub fn show_all(on: bool) {
    VITRINE.set(on);
}

/// La vitrine : les listes des maquettes, sans ordinateur pour les dire.
pub fn shows_all() -> bool {
    VITRINE.get()
}

pub fn has(f: Fonction) -> bool {
    if VITRINE.get() {
        return true;
    }
    match f {
        Fonction::Titres => true,
        Fonction::ConnexionDirecte => false,
        Fonction::ManetteVue => true,
        Fonction::EcranEnPlus => false,
        Fonction::Continuer => false,
        Fonction::CommeLaFenetre => WINDOW.get(),
        Fonction::Agrandissement => UPSCALES.get(),
        Fonction::AgrandissementConsole => false,
        Fonction::Inactivite => false,
        Fonction::SansEtreDevant => false,
        Fonction::Lanceur => false,
        Fonction::PasCetteFois => false,
        Fonction::Listes => true,
    }
}
