//! QR code d'un lien, dessiné en SVG pour le panneau, comme dans les
//! maquettes : fond blanc, marge de deux modules. Sans réseau ni fichier.

use qrcodegen::{QrCode, QrCodeEcc};

/// Le SVG du QR code de `text`, `None` si le texte est trop long pour un QR code.
pub fn svg(text: &str) -> Option<String> {
    let code = QrCode::encode_text(text, QrCodeEcc::Medium).ok()?;
    let n = code.size();
    let mut path = String::new();
    for y in 0..n {
        for x in 0..n {
            if code.get_module(x, y) {
                path.push_str(&format!("M{x} {y}h1v1h-1z"));
            }
        }
    }
    let side = n + 4;
    Some(format!(
        r##"<svg viewBox="-2 -2 {side} {side}" aria-hidden="true"><path fill="#fff" d="M-2-2h{side}v{side}h-{side}z"/><path fill="#05070A" d="{path}"/></svg>"##
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn lien_du_partage() {
        let svg = super::svg("kybernow://join?host=192.168.1.20&port=24811&fp=sha256:ab&code=123456").unwrap();
        assert!(svg.starts_with("<svg") && svg.contains("d=\"M0 0h1v1h-1z"));
    }
}
