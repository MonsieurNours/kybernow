//! Ce que l'appareil a retenu de ses décodeurs (`kybernow_core::decoder::Memory`),
//! gardé dans un fichier de l'app : la session suivante ouvre d'emblée ce qui
//! a marché. L'app donne au lancement le fichier et la clé (le système et
//! l'installation de l'app) : l'un ou l'autre mis à jour, tout est oublié.

use std::path::PathBuf;
use std::sync::Mutex;

use kybernow_core::decoder::Memory;

struct Store {
    path: PathBuf,
    memory: Memory,
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);

/// Lit la mémoire de `path`, vide si elle n'est pas de cette `key`.
pub fn install(path: PathBuf, key: &str) {
    let memory = Memory::load(&std::fs::read_to_string(&path).unwrap_or_default(), key);
    *STORE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Store { path, memory });
}

/// Ce que l'appareil a retenu (rien avant [`install`]).
pub fn memory() -> Memory {
    STORE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|s| s.memory.clone()).unwrap_or_default()
}

/// Retient `memory` ; le fichier n'est écrit que si elle a changé.
pub fn save(memory: &Memory) {
    let mut store = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(s) = store.as_mut().filter(|s| s.memory != *memory) else { return };
    s.memory = memory.clone();
    let new = s.path.with_extension("new");
    if let Err(e) = std::fs::write(&new, memory.json()).and_then(|()| std::fs::rename(&new, &s.path)) {
        log::warn!("décodeur : ce qui marche n'a pas pu être retenu ({e})");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kybernow_core::decoder::{Ability, Ladder, PROVEN_AFTER};
    use kybernow_core::media::FOURCC_HEVC;
    use std::time::Instant;

    #[test]
    fn retenu_d_un_lancement_a_l_autre() {
        let path = std::env::temp_dir().join(format!("kybernow-decodeurs-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        assert_eq!(memory(), Memory::default(), "avant l'installation");
        install(path.clone(), "a");
        // Le décodeur refuse l'ouverture habituelle, puis marche.
        let mut l = Ladder::new(FOURCC_HEVC, Ability::default(), memory());
        l.refused();
        l.opened();
        let t = Instant::now();
        l.offered(true, t);
        l.check(1, t);
        save(l.memory());
        assert!(!path.exists(), "rien de prouvé : rien d'écrit");
        l.check(2, t + PROVEN_AFTER);
        save(l.memory());
        // Relancée : le même palier ; mise à jour : oublié ; fichier abîmé : rien.
        install(path.clone(), "a");
        assert_eq!(Ladder::new(FOURCC_HEVC, Ability::default(), memory()).rung(), l.rung());
        install(path.clone(), "b");
        assert_eq!(memory().get(FOURCC_HEVC), None);
        std::fs::write(&path, "abîmé").unwrap();
        install(path.clone(), "a");
        assert_eq!(memory().get(FOURCC_HEVC), None);
        let _ = std::fs::remove_file(&path);
    }
}
