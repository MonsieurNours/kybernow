//! Les titres des ordinateurs (docs/titres.md), par le cœur : la copie de cet appareil, relue après chaque réponse d'un
//! ordinateur, et ce que devient le titre choisi.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use kybernow_core::console::{Console, Info};
use kybernow_core::titles::{self, Shelf, Store, Synced};

use crate::titles::TitleRow;

/// Une session s'ouvre : les images attendent la prochaine réponse de l'ordinateur.
pub static HOLD: AtomicBool = AtomicBool::new(false);

fn store() -> &'static Store {
    static STORE: OnceLock<Store> = OnceLock::new();
    STORE.get_or_init(|| Store::new(crate::model::Store::dir().join("titles")))
}

/// Au lancement, et quand un ordinateur est retiré : seuls restent ceux de l'app.
pub fn keep_only(hosts: &[crate::model::Host]) {
    store().keep_only(&hosts.iter().map(|h| h.id.as_str()).collect::<Vec<_>>());
}

/// Les lignes d'un ordinateur dans l'app, et ce qu'elles ne montrent pas.
pub fn show(app: &mut crate::app::App, host: &str) {
    app.titles.insert(host.to_string(), rows(host));
    match store().load(host).filter(|t| t.show && t.can_launch).and_then(|t| t.note(kybernow_core::i18n::current())) {
        Some(note) => app.title_notes.insert(host.to_string(), note),
        None => app.title_notes.remove(host),
    };
}

/// Les lignes d'un ordinateur, d'après la copie de cet appareil.
fn rows(host: &str) -> Vec<TitleRow> {
    let lang = kybernow_core::i18n::current();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let list = store().load(host);
    let Shelf::Ready { .. } = titles::shelf(list.as_ref(), 0) else { return Vec::new() };
    list.filter(|t| t.can_launch)
        .map(|t| {
            t.titles
                .iter()
                .map(|x| TitleRow {
                    id: x.id.clone(),
                    name: x.name.clone(),
                    detail: format!("{} · {}", x.source.text(lang), titles::opened_text(x.opened, now, kybernow_ui::time::utc_offset(), lang)),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Après une réponse de l'ordinateur, hors du fil de l'interface. Vrai : les lignes ont changé.
pub fn sync(console: &Console, host: &str, info: &Info) -> bool {
    match store().sync(console, host, info, &|| !HOLD.load(Ordering::Relaxed)) {
        Ok(s) => s != Synced::Same,
        Err(e) => {
            log::info!("titres : liste pas relue ({e})");
            false
        }
    }
}
