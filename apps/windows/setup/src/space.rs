//! La place de l'app que cet installateur pose. Une version d'essai (`KYBERNOW_ESSAI=1`, `scripts/essai.sh`) a la
//! sienne, celle de l'app d'essai (`apps/windows/src/space.rs`) : elle ne touche ni à l'app installée ni à ses données.

pub const TRIAL: bool = option_env!("KYBERNOW_ESSAI").is_some();

/// `livré`, ou `essai` dans l'installateur d'une version d'essai.
macro_rules! apart {
    ($shipped:expr, $trial:expr) => {
        if $crate::space::TRIAL { $trial } else { $shipped }
    };
}
pub(crate) use apart;
