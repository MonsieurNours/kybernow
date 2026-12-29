//! L'image fixe du démarrage de KyberNow Link OS (`kybernow --splash`, Plymouth), à part de l'aperçu
//! (`preview.rs`), qui n'est plus compilé dans l'app livrée (LINAPP-39).

use std::path::Path;

/// Le bloc éteint à sa place, sur le fond de l'app : exactement sa première image.
pub fn splash(out: &Path, w: u32, h: u32) {
    let done = kybernow_ui::eteint::boot(w.max(320), h.max(200), true).ok_or("PNG non produit".to_string()).and_then(|p| p.save_png(out).map_err(|e| format!("{} : {e}", out.display())));
    if let Err(e) = done {
        eprintln!("{e}");
        std::process::exit(1);
    }
    println!("{}", out.display());
}
