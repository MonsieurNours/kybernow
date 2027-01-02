//! Les jeux et les apps de l'accueil (docs/titres.md) : la copie gardée sur ce PC, tenue par le cœur, et ce que
//! l'accueil en montre ou en change. Dossier de ce PC (`%LOCALAPPDATA%`), jamais synchronisé. Aucun nom de titre ne
//! va au journal ni dans une notification de Windows.

use std::path::PathBuf;
use std::sync::OnceLock;

use kybernow_core::console::Info;
use kybernow_core::titles::{self, Progress, Store, Synced};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

use super::{UiEvents, UiState, console_for, console_of, show_bar_notice};
use crate::i18n;
use crate::store::Computer;
use crate::sync::Locked;

fn store() -> &'static Store {
    static STORE: OnceLock<Store> = OnceLock::new();
    STORE.get_or_init(|| {
        let root = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        Store::new(root.join(crate::space::FOLDER).join("titles"))
    })
}

/// Au lancement : ce qui reste d'ordinateurs que l'app n'a plus s'efface.
pub(super) fn keep_only(ids: &[String]) {
    store().keep_only(&ids.iter().map(String::as_str).collect::<Vec<_>>());
}

pub(super) fn forget(id: &str) {
    store().forget(id);
}

/// L'ordinateur vient de répondre : sa liste, puis les images qui manquent, sur leur propre fil. Le cœur ne demande
/// rien si la liste n'a pas changé, ni pendant une session.
pub(super) fn sync(app: &AppHandle, c: &Computer, info: &Info) {
    let (app, c, info) = (app.clone(), c.clone(), info.clone());
    let started = std::thread::Builder::new().name("kybernow-titles".into()).spawn(move || match store().sync(&console_for(&c), &c.id, &info, &titles::free) {
        Ok(Synced::Same) => {}
        Ok(Synced::Changed | Synced::Gone) => {
            let _ = app.emit_to("main", "titles-changed", &c.id);
        }
        Err(e) => log::info!("titres : liste pas relue ({e})"),
    });
    if let Err(e) = started {
        log::warn!("titres : fil refusé ({e})");
    }
}

fn view(id: &str, utc_offset: i64) -> Value {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut v = titles::view_json(store(), id, now, utc_offset, i18n::lang());
    // La page prend l'image par le protocole de l'app, pas par son chemin : elle garde le nom, si le fichier est là.
    for t in v["titles"].as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
        if t.remove("path").is_none_or(|p| p.is_null()) {
            t.insert("image".into(), Value::Null);
        }
    }
    v
}

/// Les quatre derniers jeux et apps ouverts, tous ordinateurs confondus, pour l'icône : seulement là où cet appareil peut
/// les lancer. Relu toutes les dix secondes au plus : un panneau ouvert se redessine chaque seconde.
pub(super) fn recents(computers: &[crate::menu::Computer]) -> Vec<crate::menu::Recent> {
    type Kept = (std::time::Instant, String, Vec<crate::menu::Recent>);
    static KEPT: std::sync::Mutex<Option<Kept>> = std::sync::Mutex::new(None);
    let key = computers.iter().map(|c| format!("{} {} {}", c.id, c.name, c.lent.is_some())).collect::<Vec<_>>().join("\n");
    let mut kept = KEPT.locked();
    if let Some((at, k, list)) = kept.as_ref()
        && *k == key
        && at.elapsed() < std::time::Duration::from_secs(10)
    {
        return list.clone();
    }
    let mut all = Vec::new();
    for c in computers.iter().filter(|c| c.lent.is_none() && c.watch.as_ref().is_none_or(|w| !w.only)) {
        let Some(list) = store().load(&c.id).filter(|t| t.show && t.can_launch) else { continue };
        for t in &list.titles {
            let Some(opened) = t.opened else { continue };
            let drawn = titles::drawn(&t.name);
            let image = t.image.as_deref().filter(|i| store().image(&c.id, i).is_some()).map(|i| format!("http://{}.localhost/titre/{}/{i}", super::IMAGE_SCHEME, c.id));
            all.push((opened.at, crate::menu::Recent { computer: c.id.clone(), on: c.name.clone(), title: t.id.clone(), name: t.name.clone(), image, initials: drawn.initials, tint: drawn.tint }));
        }
    }
    all.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    let list: Vec<_> = all.into_iter().take(4).map(|(_, r)| r).collect();
    *kept = Some((std::time::Instant::now(), key, list.clone()));
    list
}

/// Ouvrir un titre de cet ordinateur est permis d'ici ; sinon, pourquoi. La page le sait déjà : rien d'autre ne passe non plus.
pub(super) fn allowed(state: &UiState, id: &str) -> Result<(), String> {
    let name = state.with_store(|s| s.get(id).map(|c| c.name.clone())).unwrap_or_default();
    let lent = state.live.locked().get(id).and_then(|l| l.lend.as_ref()).and_then(crate::lending::HomeLend::of).is_some();
    let can_launch = store().load(id).is_some_and(|t| t.can_launch);
    crate::screens::closed_title(i18n::lang(), &name, can_launch, lent).map_or(Ok(()), Err)
}

/// La rangée et « Tout voir » de cet ordinateur. `utc_offset` : en secondes, pour « hier ».
#[tauri::command(async)]
pub fn titles_view(id: String, utc_offset: i64) -> Value {
    view(&id, utc_offset)
}

#[tauri::command(async)]
pub fn titles_favourite(app: AppHandle, id: String, title: String, on: bool, utc_offset: i64) -> Result<Value, String> {
    store().set_favourite(&console_of(&app, &id)?, &id, &title, on).map_err(|e| e.text(i18n::lang()))?;
    Ok(view(&id, utc_offset))
}

/// L'image d'un titre, pour le protocole de l'app : ses octets et leur type.
pub(super) fn image(id: &str, name: &str) -> Option<(Vec<u8>, &'static str)> {
    let kind = if name.ends_with(".png") { "image/png" } else { "image/jpeg" };
    Some((std::fs::read(store().image(id, name)?).ok()?, kind))
}

/// Ce que devient le titre choisi, tant que ce n'est pas dit à l'écran.
#[derive(Clone)]
pub(super) struct Said {
    text: String,
    problem: bool,
}

impl UiEvents {
    pub(super) fn title_said(&self, p: &Progress) {
        let title = self.title.locked().clone().and_then(|t| store().load(&self.id)?.find(&t).map(|x| x.name.clone())).unwrap_or_default();
        let text = if title.is_empty() { String::new() } else { p.text(&title, &self.connexion.name, i18n::lang()) };
        log::info!("titre : {}", p.state.key());
        *self.title_text.locked() = Some(Said { text, problem: p.state.is_problem() }).filter(|s| !s.text.is_empty());
        // Avant la première image, l'accueil est encore là : `visible` le dira.
        if self.spot.locked().shown {
            self.title_notice();
        }
    }

    /// L'avis du titre, s'il y a quelque chose à en dire ; vrai s'il prend la place de celui de l'arrivée. Une autre app
    /// est devant : il attend que la session y revienne (`front`).
    pub(super) fn title_notice(&self) -> bool {
        if !crate::shell::app_in_front() {
            return self.title_text.locked().is_some();
        }
        let Some(Said { text, problem }) = self.title_text.locked().take() else { return false };
        let (app, id) = (self.app.clone(), self.id.clone());
        let _ = self.app.run_on_main_thread(move || {
            let Some(hwnd) = app.state::<UiState>().with_session(&id, |r| r.host.bar_window()) else { return };
            show_bar_notice(&app, &id, hwnd, Some(text), problem.then_some("problem"), Some("apps"));
        });
        true
    }
}
