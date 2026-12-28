//! Ce que l'on a choisi pour les titres de cet ordinateur (`titles.json`) :
//! montrés à l'accueil ou non, favoris, cachés, ce que voient les invités ; et
//! les dernières parties lancées depuis Link.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use super::{MAX_TITLES, Title, same_name};

pub const FILE: &str = "titles.json";
/// Choix retenus au plus, titres désinstallés compris : ils reviennent avec eux.
const MAX_CHOICES: usize = 2000;
/// Apps gardées quand il y a trop de jeux.
const MIN_APPS: usize = 200;
/// Appareils dont on retient la dernière partie, par titre.
const MAX_WHO: usize = 12;

/// « Titres que voient les invités ».
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", from = "String")]
pub enum Guests {
    #[default]
    None,
    Favourites,
    Home,
}

impl From<String> for Guests {
    /// Une valeur d'une version plus récente ne montre rien.
    fn from(s: String) -> Self {
        Guests::parse(&s).unwrap_or_default()
    }
}

impl Guests {
    pub fn parse(s: &str) -> Option<Guests> {
        match s {
            "none" => Some(Guests::None),
            "favourites" => Some(Guests::Favourites),
            "home" => Some(Guests::Home),
            _ => None,
        }
    }
}

/// Une partie lancée depuis Link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Play {
    /// Le compte de l'appareil, opaque (`rights::account_id`).
    who: String,
    pub at: u64,
    /// Durée ; absente d'une app, ou d'un jeu qu'on n'a pas vu tourner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u64>,
}

/// Un titre caché, et ce qui le reconnaît sous une autre forme : son disque
/// débranché ou sa mise à jour laissent son raccourci seul dans le menu.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Hidden {
    /// `same_name`.
    name: String,
    #[serde(default)]
    also: Vec<String>,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Stored {
    #[serde(default = "yes")]
    show: bool,
    #[serde(default)]
    guests: Guests,
    #[serde(default)]
    favourites: Vec<String>,
    /// Montré (`true`) ou caché, quand on l'a choisi.
    #[serde(default)]
    shown: BTreeMap<String, bool>,
    /// Les cachés, par identifiant.
    #[serde(default)]
    hidden: BTreeMap<String, Hidden>,
    #[serde(default)]
    plays: BTreeMap<String, Vec<Play>>,
}

impl Default for Stored {
    fn default() -> Self {
        Stored { show: true, guests: Guests::None, favourites: Vec::new(), shown: BTreeMap::new(), hidden: BTreeMap::new(), plays: BTreeMap::new() }
    }
}

/// Les identifiants d'un titre.
fn ids(t: &Title) -> impl Iterator<Item = &str> {
    std::iter::once(&t.id).chain(&t.also).map(String::as_str)
}

/// De quoi reconnaître un titre caché, sous toutes ses formes.
struct Veil<'a> {
    ids: HashSet<&'a str>,
    names: HashSet<&'a str>,
}

impl Stored {
    fn veil(&self) -> Veil<'_> {
        Veil { ids: self.hidden.iter().flat_map(|(id, h)| std::iter::once(id).chain(&h.also)).map(String::as_str).collect(), names: self.hidden.values().map(|h| h.name.as_str()).collect() }
    }

    fn is_shown(&self, veil: &Veil, t: &Title) -> bool {
        let veiled = ids(t).any(|id| veil.ids.contains(id)) || (!veil.names.is_empty() && veil.names.contains(same_name(&t.name).as_str()));
        !veiled && self.shown.get(&t.id).copied().unwrap_or(!t.minor)
    }

    /// On remontre ce titre : ce qui le cachait sous une autre forme part.
    fn unveil(&mut self, t: &Title) {
        let name = same_name(&t.name);
        let gone: Vec<String> = self.hidden.iter().filter(|(id, h)| h.name == name || ids(t).any(|x| x == *id || h.also.iter().any(|a| a == x))).map(|(id, _)| id.clone()).collect();
        for id in gone {
            self.hidden.remove(&id);
            self.shown.remove(&id);
        }
    }
}

/// Qui regarde la liste.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Eyes {
    /// Admin, un appareil de confiance : l'accueil, et toutes les dernières parties.
    Owner(String),
    /// Un autre appareil : l'accueil, et ses propres parties.
    Device(String),
    /// Un invité : selon le réglage, sans rien lancer.
    Guest,
}

/// Un titre, vu par quelqu'un.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen<'a> {
    pub title: &'a Title,
    pub favourite: bool,
    pub shown: bool,
    pub play: Option<Play>,
    /// Ouvert pour la dernière fois : d'ici, ou dans son lanceur (pour le
    /// propriétaire). 0 : jamais.
    pub recent: u64,
}

pub struct Book {
    path: PathBuf,
    stored: Mutex<Stored>,
}

impl Book {
    pub fn load(data_dir: &Path) -> Book {
        let path = data_dir.join(FILE);
        let stored = crate::store::load_json(&path);
        Book { path, stored: Mutex::new(stored) }
    }

    fn change<T>(&self, f: impl FnOnce(&mut Stored) -> T) -> Result<T> {
        let mut stored = self.stored.lock().unwrap();
        let mut next = stored.clone();
        let out = f(&mut next);
        crate::durable::write(&self.path, serde_json::to_vec_pretty(&next)?).with_context(|| format!("écriture de {}", self.path.display()))?;
        *stored = next;
        Ok(out)
    }

    pub fn show(&self) -> bool {
        self.stored.lock().unwrap().show
    }

    pub fn guests(&self) -> Guests {
        self.stored.lock().unwrap().guests
    }

    pub fn set(&self, show: Option<bool>, guests: Option<Guests>) -> Result<()> {
        self.change(|s| {
            s.show = show.unwrap_or(s.show);
            s.guests = guests.unwrap_or(s.guests);
        })
    }

    /// Un favori est montré, un titre caché n'est plus un favori : comme à l'écran.
    /// Ce qui est caché l'est pour tous, sous son raccourci aussi.
    pub fn set_title(&self, title: &Title, favourite: Option<bool>, shown: Option<bool>) -> Result<()> {
        let id = title.id.as_str();
        self.change(|s| {
            if let Some(on) = favourite {
                s.favourites.retain(|f| f != id);
                if on {
                    s.unveil(title);
                    s.favourites.push(id.to_string());
                    s.shown.insert(id.to_string(), true);
                }
            }
            if let Some(on) = shown {
                s.unveil(title);
                s.shown.insert(id.to_string(), on);
                if !on {
                    s.hidden.insert(id.to_string(), Hidden { name: same_name(&title.name), also: title.also.clone() });
                    s.favourites.retain(|f| ids(title).all(|id| id != f));
                }
            }
            let extra = s.favourites.len().saturating_sub(MAX_CHOICES);
            s.favourites.drain(..extra);
            // Les cachés partent en dernier : un oubli les remontrerait.
            while s.shown.len() > MAX_CHOICES {
                let Some(first) = s.shown.iter().min_by_key(|(_, on)| !**on).map(|(k, _)| k.clone()) else { break };
                s.shown.remove(&first);
            }
            while s.hidden.len() > MAX_CHOICES {
                s.hidden.pop_first();
            }
        })
    }

    /// Ce titre s'ouvre pour cet appareil.
    pub fn played(&self, id: &str, who: &str, at: u64) {
        self.note(|s| {
            let plays = s.plays.entry(id.to_string()).or_default();
            plays.retain(|p| p.who != who);
            plays.push(Play { who: who.to_string(), at, seconds: None });
            let extra = plays.len().saturating_sub(MAX_WHO);
            plays.drain(..extra);
            while s.plays.len() > MAX_TITLES {
                let Some(oldest) = s.plays.iter().min_by_key(|(_, p)| p.iter().map(|p| p.at).max()).map(|(k, _)| k.clone()) else { break };
                s.plays.remove(&oldest);
            }
        });
    }

    /// La partie commencée à `at` a duré `seconds`.
    pub fn lasted(&self, id: &str, who: &str, at: u64, seconds: u64) {
        self.note(|s| {
            if let Some(p) = s.plays.get_mut(id).and_then(|p| p.iter_mut().find(|p| p.who == who && p.at == at)) {
                p.seconds = Some(seconds);
            }
        });
    }

    fn note(&self, f: impl FnOnce(&mut Stored)) {
        if let Err(e) = self.change(f) {
            tracing::warn!("titres : dernière partie non gardée : {e:#}");
        }
    }

    /// Les titres que l'on garde quand il y en a trop : les favoris et les
    /// lanceurs, une part d'apps, les derniers joués, puis les autres. Rend aussi
    /// combien de titres montrés sont laissés de côté.
    pub fn choose(&self, titles: Vec<Title>) -> (Vec<Title>, usize) {
        if titles.len() <= MAX_TITLES {
            return (titles, 0);
        }
        let s = self.stored.lock().unwrap();
        let veil = s.veil();
        let favourites: HashSet<&str> = s.favourites.iter().map(String::as_str).collect();
        let mut apps = 0;
        let ranks: Vec<(u8, std::cmp::Reverse<u64>, usize)> = titles
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let recent = s.plays.get(&t.id).into_iter().flatten().map(|p| p.at).max().unwrap_or(0).max(t.played.unwrap_or(0));
                let rank = match () {
                    _ if !s.is_shown(&veil, t) => 4,
                    _ if t.launcher || favourites.contains(t.id.as_str()) => 0,
                    _ if t.kind == super::Kind::Game => 2,
                    _ if recent > 0 => 1,
                    _ => {
                        apps += 1;
                        if apps <= MIN_APPS { 1 } else { 3 }
                    }
                };
                (rank, std::cmp::Reverse(recent), i)
            })
            .collect();
        let mut order: Vec<usize> = (0..titles.len()).collect();
        order.sort_by_key(|i| ranks[*i]);
        let left = order.split_off(MAX_TITLES);
        let cut = left.iter().filter(|i| ranks[**i].0 < 4).count();
        let kept: HashSet<usize> = order.into_iter().collect();
        (titles.into_iter().enumerate().filter(|(i, _)| kept.contains(i)).map(|(_, t)| t).collect(), cut)
    }

    /// Les titres dans l'ordre de l'accueil : le dernier ouvert, les favoris,
    /// les récents, puis les autres, jeux d'abord. `all` : les cachés aussi
    /// (réglages). Titres coupés, ou invité sans droit : rien.
    pub fn seen<'a>(&self, titles: &'a [Title], eyes: &Eyes, all: bool) -> Vec<Seen<'a>> {
        let s = self.stored.lock().unwrap();
        if !all && (!s.show || (*eyes == Eyes::Guest && s.guests == Guests::None)) {
            return Vec::new();
        }
        let veil = s.veil();
        let mut out: Vec<Seen> = titles
            .iter()
            .map(|title| {
                let plays = s.plays.get(&title.id);
                let play = plays.and_then(|p| match eyes {
                    Eyes::Owner(_) => p.iter().max_by_key(|p| p.at),
                    Eyes::Device(who) => p.iter().find(|p| p.who == *who),
                    Eyes::Guest => None,
                });
                let elsewhere = title.played.filter(|_| matches!(eyes, Eyes::Owner(_))).unwrap_or(0);
                Seen {
                    title,
                    favourite: s.favourites.contains(&title.id),
                    shown: s.is_shown(&veil, title),
                    recent: play.map_or(0, |p| p.at).max(elsewhere),
                    play: play.cloned(),
                }
            })
            .filter(|t| all || t.shown)
            .filter(|t| *eyes != Eyes::Guest || s.guests == Guests::Home || t.favourite)
            .collect();
        out.sort_by(|a, b| {
            let key = |t: &Seen| (!t.favourite, std::cmp::Reverse(t.recent), t.title.kind != super::Kind::Game);
            key(a).cmp(&key(b)).then_with(|| a.title.name.to_lowercase().cmp(&b.title.name.to_lowercase()))
        });
        // Celui que l'on reprend : le dernier ouvert, favori ou non.
        if let Some(i) = (0..out.len()).filter(|i| out[*i].recent > 0).max_by_key(|i| out[*i].recent) {
            let last = out.remove(i);
            out.insert(0, last);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Kind, Source};
    use super::*;

    fn title(id: &str, name: &str, kind: Kind, played: Option<u64>) -> Title {
        Title { id: id.into(), name: name.into(), kind, source: Source::App, image: None, minor: false, played, launch: None, launcher: false, also: Vec::new() }
    }

    fn list(b: &Book, titles: &[Title], eyes: &Eyes) -> String {
        b.seen(titles, eyes, false).iter().map(|t| t.title.id.as_str()).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn chacun_voit_ce_qu_il_a_le_droit_de_voir() {
        let dir = super::super::tests::temp("choix");
        let b = Book::load(&dir);
        let mut titles = vec![title("a-1", "Valrouge", Kind::Game, Some(50)), title("a-2", "Cap", Kind::Game, None), title("a-3", "Bloc", Kind::App, None), title("a-4", "Aide", Kind::App, None)];
        titles[3].minor = true;
        let (owner, tablet) = (Eyes::Owner("mac".into()), Eyes::Device("tablette".into()));
        // Le propriétaire voit ce qu'il a joué dans Steam ; un autre appareil, non.
        assert_eq!(list(&b, &titles, &owner), "a-1 a-2 a-3");
        assert_eq!(list(&b, &titles, &tablet), "a-2 a-1 a-3");
        assert_eq!(list(&b, &titles, &Eyes::Guest), "");
        // Une partie d'un appareil : la sienne, et celle que voit le propriétaire.
        b.played("a-3", "mac", 100);
        b.lasted("a-3", "mac", 100, 4800);
        assert_eq!(list(&b, &titles, &owner), "a-3 a-1 a-2");
        assert_eq!(b.seen(&titles, &owner, false)[0].play.as_ref().unwrap().seconds, Some(4800));
        assert_eq!(list(&b, &titles, &tablet), "a-2 a-1 a-3");
        assert!(b.seen(&titles, &tablet, false).iter().all(|t| t.play.is_none()));
        // Favoris, puis cachés ; les invités selon le réglage.
        b.set_title(&titles[1], Some(true), None).unwrap();
        assert_eq!(list(&b, &titles, &owner), "a-3 a-2 a-1");
        b.set(None, Some(Guests::Favourites)).unwrap();
        assert_eq!(list(&b, &titles, &Eyes::Guest), "a-2");
        b.set(None, Some(Guests::Home)).unwrap();
        assert_eq!(list(&b, &titles, &Eyes::Guest), "a-2 a-1 a-3");
        assert!(b.seen(&titles, &Eyes::Guest, false).iter().all(|t| t.play.is_none()));
        b.set_title(&titles[1], None, Some(false)).unwrap();
        assert_eq!((list(&b, &titles, &Eyes::Guest).as_str(), list(&b, &titles, &owner).as_str()), ("a-1 a-3", "a-3 a-1"));
        assert_eq!(b.seen(&titles, &owner, true).len(), 4);
        // Relu du disque ; coupé, plus rien pour personne.
        let b = Book::load(&dir);
        assert_eq!((b.guests(), list(&b, &titles, &owner).as_str()), (Guests::Home, "a-3 a-1"));
        b.set(Some(false), None).unwrap();
        assert_eq!((list(&b, &titles, &owner), list(&b, &titles, &Eyes::Guest)), (String::new(), String::new()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn une_valeur_inconnue_ne_montre_rien_aux_invites() {
        let dir = super::super::tests::temp("choix-futur");
        std::fs::write(dir.join(FILE), r#"{"guests":"tout","favourites":["a-1"],"plus_tard":1}"#).unwrap();
        let b = Book::load(&dir);
        assert_eq!((b.guests(), b.show()), (Guests::None, true));
        assert_eq!(list(&b, &[title("a-1", "X", Kind::Game, None)], &Eyes::Guest), "");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn le_nombre_reste_borne() {
        let dir = super::super::tests::temp("choix-bornes");
        let b = Book::load(&dir);
        for i in 0..MAX_WHO + 5 {
            b.played("a-1", &format!("w{i}"), i as u64);
        }
        assert_eq!(b.stored.lock().unwrap().plays["a-1"].len(), MAX_WHO);
        let _ = std::fs::remove_dir_all(dir);
    }
    /// Caché reste caché, sous son raccourci ou d'un autre lanceur, pour tous.
    #[test]
    fn un_titre_cache_l_est_sous_toutes_ses_formes() {
        let dir = super::super::tests::temp("choix-caches");
        let b = Book::load(&dir);
        b.set(None, Some(Guests::Home)).unwrap();
        let owner = Eyes::Owner("mac".into());
        let game = Title { also: vec!["app-raccourci".into()], ..title("steam-101", "Valrouge™", Kind::Game, None) };
        let shortcut = |id: &str, name: &str, also: &[&str]| Title { also: also.iter().map(|a| a.to_string()).collect(), ..title(id, name, Kind::App, None) };
        let forms = [game.clone(), shortcut("app-raccourci", "Jouer", &[]), shortcut("app-autre", "VALROUGE", &[]), shortcut("app-bureau", "Lancer", &["steam-101"]), title("gog-7", "Valrouge", Kind::Game, None)];
        for f in &forms {
            assert_eq!(list(&b, std::slice::from_ref(f), &Eyes::Guest), f.id);
        }
        b.set_title(&forms[1], Some(true), None).unwrap();
        b.set_title(&game, None, Some(false)).unwrap();
        let b = Book::load(&dir);
        for f in &forms {
            for eyes in [&owner, &Eyes::Device("x".into()), &Eyes::Guest] {
                assert_eq!(list(&b, std::slice::from_ref(f), eyes), "", "{} {eyes:?}", f.id);
            }
        }
        assert_eq!(list(&b, &[title("a-9", "Valrouge 2", Kind::Game, None)], &Eyes::Guest), "a-9");
        // Remontré sous une forme : sous toutes.
        b.set_title(&forms[3], None, Some(true)).unwrap();
        for f in &forms {
            assert_eq!(list(&b, std::slice::from_ref(f), &owner), f.id);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn trop_de_titres() {
        let dir = super::super::tests::temp("choix-coupe");
        let b = Book::load(&dir);
        let mut all: Vec<Title> = (0..1500).map(|i| title(&format!("steam-{i}"), &format!("Jeu {i}"), Kind::Game, (i >= 1495).then_some(i as u64))).collect();
        all.push(Title { launcher: true, ..title("app-steam", "Steam Big Picture", Kind::App, None) });
        all.extend((0..300).map(|i| title(&format!("app-{i}"), &format!("App {i}"), Kind::App, None)));
        b.set_title(&all[1400], Some(true), None).unwrap();
        b.set_title(&all[0], None, Some(false)).unwrap();
        b.played("steam-1300", "mac", 5000);
        b.played("app-299", "mac", 5000);
        let (kept, cut) = b.choose(all.clone());
        let has = |id: &str| kept.iter().any(|t| t.id == id);
        assert_eq!((kept.len(), cut), (MAX_TITLES, 1801 - MAX_TITLES - 1));
        for id in ["steam-1400", "steam-1300", "steam-1499", "steam-1495", "app-steam", "app-299", "app-0"] {
            assert!(has(id), "{id}");
        }
        assert!(!has("steam-0"));
        assert_eq!(kept.iter().filter(|t| t.id.starts_with("app-")).count(), 202);
        assert_eq!(b.choose(all[..MAX_TITLES].to_vec()).1, 0);
        let _ = std::fs::remove_dir_all(dir);
    }
}
