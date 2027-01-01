//! Les réglages de l'ordinateur, lus et changés par sa Station (docs/droits.md). Un changement se voit tout de suite, puis la
//! Station répond ; refusé, tout se relit et la raison s'affiche. Sans le cœur ni l'appareil : les captures et les essais s'en
//! servent. Les appels : [`crate::computer_core`] ; la page :
//! [`crate::computer_page`].

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// Ce que cet appareil peut faire de l'ordinateur, par ce chemin (`Info::settings_access` du cœur).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rights {
    /// `open`, `lent`, `not_trusted`, `invited`, `station_too_old`.
    pub kind: String,
    /// Pourquoi c'est fermé, dans la langue de l'app.
    pub text: String,
    pub restart: bool,
    pub update: bool,
    /// La connexion directe hors de chez soi : permise par Admin ou non ; `None` : une Station d'avant.
    pub direct: Option<bool>,
}

impl Rights {
    pub fn open(&self) -> bool {
        self.kind == "open"
    }
    /// Pendant un prêt, les réglages se lisent sans se changer.
    pub fn readable(&self) -> bool {
        self.open() || self.kind == "lent"
    }
}

/// Une demande à la Station.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Tout relire, avec ce que cette rubrique montre en plus. `turn` : combien de changements étaient partis.
    Read { turn: u64, section: &'static str },
    /// Une route sous `/api/computer`.
    Call { method: &'static str, path: String, body: Option<Value> },
    /// « Essayer 15 s » : le bouton travaille tant que l'écran d'essai est là.
    TryScreen,
    /// Demander à la Station de chercher sa mise à jour.
    Check,
    /// Une vidéo, dans Téléchargements ; `play` : l'ouvrir ensuite. Le même appel reprend là où il en était.
    Download { name: String, play: bool },
}

/// Ce qui en revient.
#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    /// Hors de chez soi, l'accueil ne sonde pas la Station : ce que cet appareil y peut arrive avec la lecture.
    Rights(Rights),
    /// Tous les réglages, puis les listes d'une rubrique.
    Read { turn: u64, all: Value, parts: Vec<(&'static str, Value)> },
    /// La lecture a échoué.
    Unread(String),
    /// La réponse d'une route.
    Done { path: String, value: Value },
    /// Refusé ; `confirm` : la même demande, à confirmer d'abord.
    Refused { text: String, confirm: Option<(String, Value)> },
    /// L'action qui durait est finie.
    Rested,
    /// Ce qui est arrivé d'une vidéo ; `None` : le réseau est coupé.
    Downloading { name: String, part: Option<f32> },
    Downloaded { name: String, path: String, play: bool },
    NotDownloaded { name: String, text: String },
}

/// Le nom d'une vidéo, tel que l'ordinateur le donne : un nom de fichier seul, visible, en `.mp4`.
pub fn video_name(name: &str) -> bool {
    let odd = |c: char| c.is_control() || r#"\/:*?"<>|"#.contains(c) || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    !name.starts_with(['.', ' ', '-']) && name.len() <= 255 && name.to_ascii_lowercase().ends_with(".mp4") && !name.chars().any(odd) && std::path::Path::new(name).file_name().is_some_and(|f| f == name)
}
/// Le fichier commence comme un MP4 : une boîte `ftyp`.
pub fn holds_video(file: &std::path::Path) -> bool {
    use std::io::Read;
    let mut head = [0; 8];
    std::fs::File::open(file).and_then(|mut f| f.read_exact(&mut head)).is_ok() && &head[4..] == b"ftyp"
}
/// Ce que l'on dit d'un fichier qui n'en est pas une.
pub fn not_a_video() -> &'static str {
    crate::i18n::tr("Ce fichier n’est pas une vidéo : il n’a pas été gardé.", "This file isn’t a video: it wasn’t kept.")
}

/// Ce que l'on sait des réglages d'un ordinateur.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Desk {
    /// `GET /api/computer`, avec les changements qui attendent leur réponse.
    pub all: Value,
    /// `apps`, `devices`, `friends`, `share`, `recordings`, `titles`.
    parts: HashMap<&'static str, Value>,
    pub failed: Option<String>,
    /// L'action qui dure : `essai`, `version`.
    pub busy: Option<&'static str>,
    pub downloads: HashMap<String, Option<f32>>,
    turn: u64,
    /// La dernière lecture demandée : la rubrique, et quand.
    asked: Option<(&'static str, Instant)>,
}

/// Une première lecture ratée se refait toute seule.
const AGAIN: Duration = Duration::from_secs(6);
/// Un partage vit tout seul : des gens arrivent, partent, demandent.
const LIVELY: Duration = Duration::from_secs(3);
/// Un droit donné dans Admin, un réglage changé d'ailleurs.
const STEADY: Duration = Duration::from_secs(30);

fn at<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(v, |v, k| v.get(k)).filter(|v| !v.is_null())
}

impl Desk {
    pub fn part(&self, k: &str) -> &Value {
        self.parts.get(k).unwrap_or(&Value::Null)
    }
    /// Une rubrique absente n'existe pas sur cette Station.
    pub fn has(&self, path: &str) -> bool {
        at(&self.all, path).is_some()
    }
    pub fn on(&self, path: &str) -> bool {
        at(&self.all, path).and_then(Value::as_bool).unwrap_or(false)
    }
    pub fn text(&self, path: &str) -> &str {
        at(&self.all, path).and_then(Value::as_str).unwrap_or("")
    }
    pub fn number(&self, path: &str) -> Option<u64> {
        at(&self.all, path).and_then(Value::as_u64)
    }
    pub fn list(&self, path: &str) -> &[Value] {
        at(&self.all, path).and_then(Value::as_array).map_or(&[], Vec::as_slice)
    }
    /// Une liste d'une partie : `titles`, `apps.suggestions`…
    pub fn items(&self, part: &str, key: &str) -> &[Value] {
        at(self.part(part), key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
    }
    pub fn read(&self) -> bool {
        self.all.is_object()
    }

    /// Faut-il relire ? La page vient de s'ouvrir, la rubrique a changé, ou le temps a passé.
    pub fn due(&mut self, section: &'static str, now: Instant) -> Option<Ask> {
        let lively = section == "invites" && at(self.part("share"), "share.open").and_then(Value::as_bool) == Some(true);
        let wait = if self.failed.is_some() { AGAIN } else if lively { LIVELY } else { STEADY };
        if self.asked.is_some_and(|(s, t)| s == section && now.duration_since(t) < wait) {
            return None;
        }
        self.asked = Some((section, now));
        Some(Ask::Read { turn: self.turn, section })
    }
    /// La page se referme : la prochaine ouverture relira tout.
    pub fn forget_asked(&mut self) {
        self.asked = None;
    }

    /// Un changement : la valeur se voit à sa place (`path` dans tous les réglages) avant la réponse.
    pub fn put(&mut self, route: &str, body: Value, place: &str, value: Value) -> Ask {
        self.turn += 1;
        let mut v = &mut self.all;
        for k in place.split('.') {
            if !v.is_object() {
                *v = json!({});
            }
            v = &mut v[k];
        }
        *v = value;
        Ask::Call { method: "PUT", path: route.into(), body: Some(body) }
    }

    /// La réponse. Rend ce qu'il faut dire, et ce qu'il faut confirmer.
    pub fn take(&mut self, r: Reply) -> (Option<String>, Option<(String, String, Value)>) {
        match r {
            // `HostLive` les garde.
            Reply::Rights(_) => {}
            Reply::Read { turn, all, parts } => {
                self.failed = None;
                // Un changement est parti entre-temps : ces réglages sont d'avant lui.
                if turn == self.turn {
                    self.all = all;
                } else {
                    self.asked = None;
                }
                self.parts.extend(parts);
            }
            Reply::Unread(why) => self.failed = Some(why),
            Reply::Done { path, value } => self.done(&path, value),
            Reply::Refused { text, confirm } => {
                self.turn += 1;
                self.asked = None;
                return match confirm {
                    Some((path, body)) => (None, Some((text, path, body))),
                    None => (Some(text), None),
                };
            }
            Reply::Rested => (self.busy, self.asked) = (None, None),
            Reply::Downloading { name, part } => {
                if let Some(d) = self.downloads.get_mut(&name) {
                    *d = part;
                }
            }
            Reply::Downloaded { name, .. } => {
                self.downloads.remove(&name);
            }
            Reply::NotDownloaded { name, text } => {
                self.downloads.remove(&name);
                return (Some(text), None);
            }
        }
        (None, None)
    }

    fn done(&mut self, path: &str, value: Value) {
        let root = path.split('/').next().unwrap_or("");
        match root {
            "share" => {
                self.parts.insert("share", value);
            }
            "titles" => {
                for k in ["show", "guests"] {
                    if let Some(v) = value.get(k) {
                        self.all["titles"][k] = v.clone();
                    }
                }
                self.parts.insert("titles", value);
            }
            "recordings" => {
                if let Some(s) = value.get("settings") {
                    self.all["recordings"] = s.clone();
                }
                self.parts.insert("recordings", value);
            }
            "apps" => {
                self.parts.insert("devices", value);
            }
            "lend" if path == "lend" => self.all["lend"] = value,
            "update" => self.all["update"] = value,
            // Les autres répondent avec leur rubrique, et disent si la Station doit redémarrer.
            _ => {
                if let (Some(all), Some(new)) = (self.all.as_object_mut(), value.as_object()) {
                    all.extend(new.iter().filter(|(k, _)| *k != "ok" && *k != "seconds").map(|(k, v)| (k.clone(), v.clone())));
                }
            }
        }
    }
}

/// Ce qu'une rubrique lit en plus de `GET /api/computer` : la partie, et sa route.
pub fn extra(section: &str) -> &'static [(&'static str, &'static str)] {
    match section {
        "apps" => &[("devices", "apps/devices"), ("apps", "apps"), ("titles", "titles")],
        "invites" => &[("share", "share")],
        "pret" => &[("friends", "lend/friends"), ("apps", "apps")],
        "videos" => &[("recordings", "recordings")],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn une_video_a_un_nom_de_fichier_et_un_contenu_de_video() {
        assert!(video_name("2026-12-28 21-14.mp4") && video_name("Partie d'été.MP4"));
        for no in ["", ".mp4", ".partie.mp4", "partie.sh", "partie.mp4.sh", "a/b.mp4", "/tmp/a.mp4", "../a.mp4", "a\\b.mp4", "a\n.mp4", "a\u{202e}4pm.mp4", "-o.mp4", "a\u{200b}.mp4"] { assert!(!video_name(no), "{no:?}") }
        let f = std::env::temp_dir().join(format!("kybernow-ftyp-{}", std::process::id()));
        for (bytes, yes) in [(&b"\0\0\0\x18ftypisom"[..], true), (b"#!/bin/sh\n", false), (b"ftyp", false)] {
            std::fs::write(&f, bytes).unwrap();
            assert_eq!(holds_video(&f), yes);
        }
        std::fs::remove_file(f).unwrap();
    }

    use super::*;

    fn desk() -> Desk {
        let mut d = Desk::default();
        d.take(Reply::Read { turn: 0, all: json!({ "awake": { "session": true }, "startup": null }), parts: Vec::new() });
        d
    }

    #[test]
    fn un_changement_se_voit_avant_la_reponse() {
        let mut d = desk();
        let ask = d.put("awake", json!({ "session": false }), "awake.session", json!(false));
        assert_eq!(ask, Ask::Call { method: "PUT", path: "awake".into(), body: Some(json!({ "session": false })) });
        assert!(!d.on("awake.session"));
        // Une lecture partie avant lui ne le défait pas.
        d.take(Reply::Read { turn: 0, all: json!({ "awake": { "session": true } }), parts: Vec::new() });
        assert!(!d.on("awake.session"));
        d.take(Reply::Done { path: "awake".into(), value: json!({ "awake": { "session": false }, "restart_pending": true }) });
        assert!(d.on("restart_pending") && !d.on("awake.session"));
    }

    #[test]
    fn un_refus_se_dit_et_se_relit() {
        let mut d = desk();
        let now = Instant::now();
        assert!(d.due("veille", now).is_some() && d.due("veille", now).is_none(), "une seule lecture à la fois");
        d.put("awake", json!({}), "awake.session", json!(false));
        assert_eq!(d.take(Reply::Refused { text: "Prêté.".into(), confirm: None }).0.as_deref(), Some("Prêté."));
        assert_eq!(d.due("veille", now), Some(Ask::Read { turn: 2, section: "veille" }));
        let c = d.take(Reply::Refused { text: "Une fois éteint…".into(), confirm: Some(("startup".into(), json!({ "with_computer": false }))) });
        assert_eq!(c.1.map(|c| c.1), Some("startup".into()));
    }

    #[test]
    fn une_rubrique_absente_n_existe_pas() {
        let d = desk();
        assert!(d.has("awake") && !d.has("startup") && !d.has("idle"));
    }
}
