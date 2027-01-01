//! Les jeux et les apps d'un ordinateur (docs/titres.md), tels que l'interface les montre ; avec la fonctionnalité `core`,
//! leur lecture par le cœur, la même pour Linux et LG ([`Shelves`]).

/// Un titre, prêt à montrer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TitleRow {
    pub id: String,
    pub name: String,
    /// « Steam · Hier, 1 h 20 ».
    pub detail: String,
    /// D'où il vient : la clé (`steam`, `app`…) et le mot ; quand il a été ouvert, en mots.
    pub source: String,
    pub source_name: String,
    pub when: String,
    pub opened: bool,
    /// Un jeu, sinon une app.
    pub game: bool,
    pub favourite: bool,
    /// Le fichier de sa jaquette ou de son icône ; sans lui, ses initiales sur une des huit teintes.
    pub image: Option<String>,
    pub initials: String,
    pub tone: u8,
}

/// Ce que la rangée de l'accueil a à montrer pour un ordinateur (`titles::Shelf` du cœur).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shown {
    #[default]
    Hidden,
    Reading,
    Empty,
    Ready,
    /// À voir seulement : un invité ne les ouvre pas (docs/titres.md).
    Look,
}

#[cfg(feature = "core")]
pub use read::Shelves;

#[cfg(feature = "core")]
mod read {
    use super::{Shown, TitleRow};
    use kybernow_core::console::{Console, Info};
    use kybernow_core::titles::{self, Shelf, Store, Synced};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    /// La copie que l'appareil garde des titres de chaque ordinateur, relue après chaque réponse de celui-ci.
    pub struct Shelves {
        store: Store,
        /// Une session est ouverte : les images attendent sa fin.
        hold: AtomicBool,
    }

    impl Shelves {
        pub fn new(dir: PathBuf) -> Shelves {
            Shelves { store: Store::new(dir), hold: AtomicBool::new(false) }
        }

        pub fn hold(&self, on: bool) {
            self.hold.store(on, Ordering::Relaxed);
        }

        /// Au lancement, et quand un ordinateur est retiré : seuls restent ceux de l'app.
        pub fn keep_only(&self, hosts: &[&str]) {
            self.store.keep_only(hosts);
        }

        /// Ce que l'accueil montre d'un ordinateur, d'après la copie de cet appareil, et ce que la liste laisse de côté.
        pub fn rows(&self, host: &str) -> (Shown, Vec<TitleRow>, Option<String>) {
            let lang = kybernow_core::i18n::current();
            let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            let list = self.store.load(host);
            match titles::shelf(list.as_ref(), 0) {
                Shelf::Ready { .. } => {}
                Shelf::Reading => return (Shown::Reading, Vec::new(), None),
                Shelf::Empty => return (Shown::Empty, Vec::new(), None),
                Shelf::Hidden => return (Shown::Hidden, Vec::new(), None),
            }
            let Some(t) = list else { return (Shown::Hidden, Vec::new(), None) };
            // Le titre à reprendre d'abord, puis l'ordre de l'accueil ; qui ne peut rien ouvrir n'a rien à reprendre.
            let resume = t.resume.as_deref().filter(|_| t.can_launch).and_then(|id| t.find(id));
            let rows = resume
                .into_iter()
                .chain(t.titles.iter().filter(|x| Some(&x.id) != resume.map(|r| &r.id)))
                .map(|x| {
                    let (source_name, when, drawn) = (x.source.text(lang), titles::opened_text(x.opened, now, crate::time::utc_offset(), lang), titles::drawn(&x.name));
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
                        image: x.image.as_ref().and_then(|i| self.store.image(host, i)).map(|p| p.to_string_lossy().into_owned()),
                        initials: drawn.initials,
                        tone: drawn.tint,
                    }
                })
                .collect();
            (if t.can_launch { Shown::Ready } else { Shown::Look }, rows, t.note(lang).filter(|_| t.show))
        }

        /// L'étoile d'un titre : sur l'ordinateur depuis un appareil de confiance, sinon ici seulement (le cœur décide).
        pub fn favourite(&self, console: &Console, host: &str, id: &str, on: bool) -> Result<(), String> {
            self.store.set_favourite(console, host, id, on).map(|_| ()).map_err(|e| format!("{e:?}"))
        }

        /// Après une réponse de l'ordinateur, hors du fil de l'interface. Vrai : la liste a changé.
        pub fn sync(&self, console: &Console, host: &str, info: &Info) -> Result<bool, String> {
            self.store.sync(console, host, info, &|| !self.hold.load(Ordering::Relaxed)).map(|s| s != Synced::Same).map_err(|e| e.to_string())
        }
    }
}
