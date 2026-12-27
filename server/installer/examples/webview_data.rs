//! Crée le dossier de données de WebView2 comme l'installateur et dit où (essai du ticket 2).
fn main() {
    println!("{}", kybernow::webview_data::create().display());
}
