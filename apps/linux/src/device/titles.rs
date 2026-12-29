//! Les titres des ordinateurs (docs/titres.md) : la copie de cet appareil, lue par `kybernow_ui::titles::Shelves`, et ce que
//! devient le titre choisi.

use std::sync::OnceLock;

use kybernow_core::console::{Console, Info};
use kybernow_ui::titles::Shelves;

fn store() -> &'static Shelves {
    static STORE: OnceLock<Shelves> = OnceLock::new();
    STORE.get_or_init(|| Shelves::new(crate::model::Store::dir().join("titles")))
}

/// Une session s'ouvre ou se ferme : les images attendent.
pub fn hold(on: bool) {
    store().hold(on);
}

/// Au lancement, et quand un ordinateur est retiré : seuls restent ceux de l'app.
pub fn keep_only(hosts: &[crate::model::Host]) {
    store().keep_only(&hosts.iter().map(|h| h.id.as_str()).collect::<Vec<_>>());
}

/// Les lignes d'un ordinateur dans l'app, et ce qu'elles ne montrent pas.
pub fn show(app: &mut crate::app::App, host: &str) {
    let (shown, rows, note) = store().rows(host);
    app.shelves.insert(host.to_string(), shown);
    app.titles.insert(host.to_string(), rows);
    match note {
        Some(note) => app.title_notes.insert(host.to_string(), note),
        None => app.title_notes.remove(host),
    };
}

/// L'étoile d'un titre.
pub fn favourite(console: &Console, host: &str, id: &str, on: bool) {
    if let Err(e) = store().favourite(console, host, id, on) {
        log::info!("titres : favori pas gardé ({e})");
    }
}

/// Après une réponse de l'ordinateur, hors du fil de l'interface. Vrai : les lignes ont changé.
pub fn sync(console: &Console, host: &str, info: &Info) -> bool {
    store().sync(console, host, info).unwrap_or_else(|e| {
        log::info!("titres : liste pas relue ({e})");
        false
    })
}
