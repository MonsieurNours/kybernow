//! Les titres des ordinateurs (docs/titres.md), par le cœur : la copie de cet appareil, relue après chaque réponse d'un
//! ordinateur, et ce que devient le titre choisi.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use kybernow_core::console::{Console, Info};
use kybernow_core::titles::{self, Shelf, Store, Synced};

use crate::titles::{Shown, TitleRow};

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
    let (shown, rows) = rows(host);
    app.shelves.insert(host.to_string(), shown);
    app.titles.insert(host.to_string(), rows);
    match store().load(host).filter(|t| t.show && t.can_launch).and_then(|t| t.note(kybernow_core::i18n::current())) {
        Some(note) => app.title_notes.insert(host.to_string(), note),
        None => app.title_notes.remove(host),
    };
}

/// Les lignes d'un ordinateur, d'après la copie de cet appareil.
fn rows(host: &str) -> (Shown, Vec<TitleRow>) {
    let lang = kybernow_core::i18n::current();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let list = store().load(host);
    match titles::shelf(list.as_ref(), 0) {
        Shelf::Ready { .. } => {}
        Shelf::Reading => return (Shown::Reading, Vec::new()),
        Shelf::Empty => return (Shown::Empty, Vec::new()),
        _ => return (Shown::Hidden, Vec::new()),
    }
    let Some(t) = list.filter(|t| t.can_launch) else { return (Shown::Hidden, Vec::new()) };
    // Le titre à reprendre d'abord, puis l'ordre de l'accueil.
    let resume = t.resume.as_deref().and_then(|id| t.find(id));
    let rows = resume
        .into_iter()
        .chain(t.titles.iter().filter(|x| Some(&x.id) != resume.map(|r| &r.id)))
        .map(|x| {
            let (source_name, when, drawn) = (x.source.text(lang), titles::opened_text(x.opened, now, kybernow_ui::time::utc_offset(), lang), titles::drawn(&x.name));
            TitleRow {
                id: x.id.clone(),
                name: x.name.clone(),
                detail: format!("{source_name} · {when}"),
                source: x.source.key().into(),
                source_name,
                when,
                opened: Some(&x.id) == resume.map(|r| &r.id),
                game: x.game,
                favourite: x.favourite,
                image: x.image.as_ref().and_then(|i| store().image(host, i)).map(|p| p.to_string_lossy().into_owned()),
                initials: drawn.initials,
                tone: drawn.tint,
            }
        })
        .collect();
    (Shown::Ready, rows)
}

/// L'étoile d'un titre : sur l'ordinateur depuis un appareil de confiance, sinon ici seulement (le cœur décide).
pub fn favourite(console: &Console, host: &str, id: &str, on: bool) {
    if let Err(e) = store().set_favourite(console, host, id, on) {
        log::info!("titres : favori pas gardé ({e:?})");
    }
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
