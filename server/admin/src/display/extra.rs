//! L'écran en plus (docs/ecran-en-plus.md) : un appareil devient un écran de
//! l'ordinateur, à côté des siens, qui restent comme ils sont. Il vit à part
//! de la session : il peut être là sans elle, avant elle ou après.

use anyhow::{Result, bail};
use sha2::{Digest, Sha256};

use super::{Manager, Mode, kyber_display_id};

/// Ce que ce système permet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extends {
    No,
    /// Tant qu'aucune session n'a ses propres écrans virtuels.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    Alone,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Always,
}

/// L'écran demandé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    pub mode: Mode,
    pub left: bool,
    /// Le nom de l'appareil, que le système montre dans ses réglages.
    pub name: String,
    /// Le même numéro pour le même appareil : le système le reconnaît.
    pub serial: u32,
}

impl Ask {
    pub fn new(mode: Mode, left: bool, name: &str, device: &str) -> Self {
        let digest = Sha256::digest(device.as_bytes());
        let n = u32::from_le_bytes([digest[0], digest[1], digest[2], digest[3]]);
        Ask { mode, left, name: name.to_string(), serial: 0x2000_0000 | (n & 0x1FFF_FFFF) }
    }
}

/// L'écran en plus en place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extra {
    pub gdi_name: String,
    pub mode: Mode,
}

impl Extra {
    /// Son numéro chez Kyber.
    pub fn display_id(&self) -> u32 {
        kyber_display_id(&self.gdi_name)
    }
}

impl Manager {
    /// Peut-on en ajouter un en ce moment ?
    pub fn can_extend(&self) -> bool {
        match self.backend.extends() {
            Extends::No => false,
            Extends::Always => true,
            Extends::Alone => self.session.lock().unwrap().is_none(),
        }
    }

    /// Une session y prend tous les écrans virtuels : l'écran en plus s'en va.
    pub fn extends_alone(&self) -> bool {
        self.backend.extends() == Extends::Alone
    }

    /// Ce système sait le faire, maintenant ou plus tard.
    pub fn extends(&self) -> bool {
        self.backend.extends() != Extends::No
    }

    pub fn extra(&self) -> Option<Extra> {
        self.extra.lock().unwrap().clone()
    }

    /// Ajoute l'écran ; un seul à la fois, le précédent s'en va.
    pub fn extend(&self, ask: &Ask) -> Result<Extra> {
        ask.mode.validate()?;
        let _op = self.ops.lock().unwrap();
        if !self.can_extend() {
            bail!("l'ordinateur ne peut pas ajouter d'écran en ce moment");
        }
        self.retract_locked("remplacé");
        let extra = self.backend.extend(ask)?;
        tracing::info!("écran en plus : {} × {} à {} Hz, à {}", extra.mode.width, extra.mode.height, extra.mode.refresh, if ask.left { "gauche" } else { "droite" });
        *self.extra.lock().unwrap() = Some(extra.clone());
        Ok(extra)
    }

    /// Retire l'écran : ses fenêtres reviennent d'abord sur les autres.
    pub fn retract(&self, reason: &str) {
        let _op = self.ops.lock().unwrap();
        self.retract_locked(reason);
    }

    pub(super) fn retract_locked(&self, reason: &str) {
        if self.extra.lock().unwrap().take().is_none() {
            return;
        }
        tracing::info!("écran en plus retiré : {reason}");
        if let Err(e) = self.backend.retract() {
            self.fail(&e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_numero_par_appareil() {
        let mode = Mode { width: 2752, height: 2064, refresh: 120 };
        let (a, b) = (Ask::new(mode, false, "iPad", "ipad"), Ask::new(mode, true, "iPad de Sam", "ipad"));
        assert_eq!(a.serial, b.serial, "le nom et la place n'y changent rien");
        assert_ne!(a.serial, Ask::new(mode, false, "iPad", "autre").serial);
        assert_eq!(a.serial >> 29, 1);
    }
}
