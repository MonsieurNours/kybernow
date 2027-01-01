//! « Manette vue par les jeux » (docs/dualsense.md) : le choix gardé pour un ordinateur, ou celui d'avant la 0.90, repris.
//! Sans rien de Windows : testé sur le Mac.

use kybernow_core::input::PadView;

/// `kept` : le choix de la 0.90 ; `former` : l'ancien réglage, `xbox360` (d'office) ou `fidele`.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn chosen(kept: Option<PadView>, former: &str) -> PadView {
    kept.unwrap_or_else(|| PadView::from_former(former != "fidele"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ancien_choix_repris() {
        assert_eq!(chosen(None, "xbox360"), PadView::Auto);
        assert_eq!(chosen(None, "fidele"), PadView::AsIs);
        assert_eq!(chosen(None, "fidele").shown(), PadView::DualSense, "coché comme « DualSense »");
        // Un choix fait depuis l'emporte sur l'ancien, qui reste écrit.
        assert_eq!(chosen(Some(PadView::Xbox), "fidele"), PadView::Xbox);
        assert_eq!(chosen(Some(PadView::Auto), "fidele"), PadView::Auto);
    }
}
