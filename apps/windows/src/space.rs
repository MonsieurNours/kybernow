//! La place de l'app sur ce PC : dossiers, secrets, instance unique, notifications.
//!
//! Une version d'essai (compilée avec `KYBERNOW_ESSAI=1`, `scripts/essai.sh`) a la sienne : elle s'ouvre à côté de
//! l'app installée sans lire ni changer ses ordinateurs, ses réglages, ses mots de passe, ses liens `kybernow://` ou
//! son démarrage avec Windows. Elle ne cherche pas de mise à jour.

pub const TRIAL: bool = option_env!("KYBERNOW_ESSAI").is_some();

/// `livré`, ou `essai` dans une version d'essai.
macro_rules! apart {
    ($shipped:expr, $trial:expr) => {
        if $crate::space::TRIAL { $trial } else { $shipped }
    };
}
pub(crate) use apart;

/// Dossier de l'app dans %APPDATA%, %LOCALAPPDATA% et %TEMP%.
pub const FOLDER: &str = apart!("KyberNow", "KyberNow essai");
/// Début des noms du gestionnaire d'identification et du tube de l'instance unique.
pub const PREFIX: &str = apart!("KyberNow", "KyberNowEssai");
