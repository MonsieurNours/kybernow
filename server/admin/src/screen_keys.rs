//! Les clés d'une personne pour l'écran de cet ordinateur
//! (docs/ouvrir-dans-le-navigateur.md, « Les clés ») : une passkey liée à un
//! compte dès l'ajout, pour un usage, et confirmée dans Admin sur place avant
//! de servir.
//!
//! Tout est dans [`FILE`] : les clés d'écran, celles qui attendent d'être
//! confirmées (d'Admin à distance comprises), et le compte de chaque clé
//! d'Admin. Une clé d'Admin confirmée va dans le fichier de
//! [`crate::remote_keys`], dont la forme ne change pas. Un lien qui manque se
//! refait sur place ; jusque-là, la clé n'ouvre pas l'écran.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::remote_keys::{Key, Refusal};

/// Dans le dossier des données d'Admin.
pub const FILE: &str = "relay/screen.json";
/// Clés d'écran, au plus : en tout, et pour un compte.
const MAX_KEYS: usize = 20;
const MAX_PER_ACCOUNT: usize = 5;
/// Une clé jamais confirmée est oubliée après ce temps.
const CONFIRM_WITHIN: u64 = 24 * 3600;
/// Navigateurs retenus, au plus (les plus anciens non bloqués partent).
const MAX_BROWSERS: usize = 200;

/// Ce qu'une clé ouvre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Usage {
    /// L'écran seulement.
    Screen,
    /// Admin à distance, et l'écran si la clé est liée à un compte.
    Admin,
}

impl Usage {
    pub fn as_str(self) -> &'static str {
        match self {
            Usage::Screen => "screen",
            Usage::Admin => "admin",
        }
    }
}

/// Pour qui est une clé.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    /// L'identifiant du compte chez le relais.
    pub account: String,
    #[serde(default)]
    pub name: String,
}

/// Ce qu'un lien d'ajout crée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// Absente seulement pour une clé d'Admin à distance, comme avant.
    pub person: Option<Person>,
    pub usage: Usage,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Held {
    #[serde(flatten)]
    key: Key,
    #[serde(default)]
    person: Option<Person>,
    usage: Usage,
    /// Confirmée dans Admin, sur place. Une clé d'Admin confirmée n'est plus ici.
    #[serde(default)]
    confirmed: bool,
    /// Montré sur l'appareil qui l'a ajoutée et dans Admin : l'hôte confirme la bonne.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    code: Option<String>,
}

/// Un navigateur qui a ouvert l'écran.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Browser {
    pub id: String,
    pub account: String,
    pub person: String,
    pub name: String,
    pub first: u64,
    pub last: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked: Option<u64>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    keys: Vec<Held>,
    /// Le compte de chaque clé d'Admin à distance.
    #[serde(default)]
    links: HashMap<String, Person>,
    #[serde(default)]
    browsers: Vec<Browser>,
    /// Pourquoi l'ouverture est suspendue (`foreign`, `lost`), jusqu'à la reprise sur place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    suspended: Option<String>,
    /// Les certificats inconnus trouvés depuis : ce que l'hôte voit en reprenant.
    #[serde(default)]
    foreign: Vec<String>,
    /// Les certificats inconnus que l'hôte a vus en reprenant : ils ne suspendent plus.
    #[serde(default)]
    seen: Vec<String>,
}

pub struct ScreenKeys {
    path: PathBuf,
    stored: Mutex<Stored>,
}

fn now_secs() -> u64 {
    crate::display::now_secs()
}

/// Six chiffres au hasard, « 482 916 » : tirés par la Station, l'appareil qui ajoute n'y peut rien.
fn new_code() -> String {
    let n = u32::from_le_bytes(rand::random()) % 1_000_000;
    format!("{:03} {:03}", n / 1000, n % 1000)
}

impl ScreenKeys {
    pub fn load(data_dir: &Path) -> ScreenKeys {
        let path = data_dir.join(FILE);
        ScreenKeys { stored: Mutex::new(crate::store::load_json(&path)), path }
    }

    /// Change ce qui est gardé, puis l'écrit. Pas écrit : rien ne change.
    fn change<T>(&self, f: impl FnOnce(&mut Stored) -> T) -> Result<T, Refusal> {
        let mut stored = self.stored.lock().unwrap();
        let mut next: Stored = serde_json::to_value(&*stored).and_then(serde_json::from_value).map_err(|_| Refusal::NotSaved)?;
        let out = f(&mut next);
        let bytes = serde_json::to_vec_pretty(&next).map_err(|_| Refusal::NotSaved)?;
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(e) = crate::durable::write(&self.path, bytes) {
            tracing::warn!("clés d'écran : {} pas écrit : {e}", self.path.display());
            return Err(Refusal::NotSaved);
        }
        *stored = next;
        Ok(out)
    }

    /// La Station est détachée : les comptes d'avant ne disent plus rien. La suspension reste. Aucune clé
    /// d'Admin (`admin` : celles qui existent), liée ou non, n'est plus à personne : elle n'ouvre rien
    /// jusqu'à un nouveau lien, sur place.
    pub fn clear(&self, admin: &[String]) {
        let clear = |s: &mut Stored| {
            s.keys.clear();
            s.browsers.clear();
            s.links = admin.iter().map(|id| (id.clone(), Person::nobody())).collect();
        };
        let _ = self.change(clear);
        // Même si le disque refuse, rien ne sert plus.
        clear(&mut self.stored.lock().unwrap());
    }

    // --- Ajout et confirmation ---

    /// Peut-on ajouter une clé de plus ?
    pub fn room(&self, target: &Target) -> Result<(), Refusal> {
        let s = self.stored.lock().unwrap();
        if target.usage == Usage::Admin {
            return Ok(());
        }
        let screens: Vec<&Held> = s.keys.iter().filter(|k| k.usage == Usage::Screen && k.stands()).collect();
        let mine = screens.iter().filter(|k| k.person == target.person).count();
        if screens.len() >= MAX_KEYS || mine >= MAX_PER_ACCOUNT { Err(Refusal::Full) } else { Ok(()) }
    }

    /// Les clés d'Admin qui attendent.
    pub fn waiting_admin(&self) -> usize {
        self.stored.lock().unwrap().keys.iter().filter(|k| k.usage == Usage::Admin && k.stands()).count()
    }

    /// Garde une clé qui vient d'être ajoutée : elle attend la confirmation. Rend le code à comparer. Un
    /// identifiant déjà connu, d'écran ou d'Admin (`admin`), est refusé : un ajout ne remplace jamais une clé.
    pub fn hold(&self, key: Key, target: Target, admin: &[String]) -> Result<String, Refusal> {
        self.room(&target)?;
        let code = new_code();
        self.change(|s| {
            s.keys.retain(Held::stands);
            if admin.contains(&key.id) || s.keys.iter().any(|k| k.key.id == key.id) {
                return Err(Refusal::Invalid);
            }
            s.keys.push(Held { key, person: target.person, usage: target.usage, confirmed: false, code: Some(code.clone()) });
            Ok(code)
        })?
    }

    /// Confirme une clé. Une clé d'Admin est rendue, à garder par [`crate::remote_keys`].
    pub fn confirm(&self, id: &str, admin: impl FnOnce(Key) -> Result<(), Refusal>) -> Result<Key, Refusal> {
        let held = {
            let s = self.stored.lock().unwrap();
            s.keys.iter().find(|k| k.key.id == id && !k.confirmed && k.stands()).cloned().ok_or(Refusal::Expired)?
        };
        if held.usage == Usage::Admin {
            // Le lien d'abord : une clé gardée sans son compte n'ouvre pas l'écran.
            if let Some(person) = held.person.clone() {
                self.change(|s| s.links.insert(id.to_string(), person))?;
            }
            admin(held.key.clone())?;
            self.change(|s| s.keys.retain(|k| k.key.id != id))?;
        } else {
            self.change(|s| {
                if let Some(k) = s.keys.iter_mut().find(|k| k.key.id == id) {
                    (k.confirmed, k.code) = (true, None);
                }
            })?;
        }
        Ok(held.key)
    }

    /// Lie une clé d'Admin déjà là à une personne.
    pub fn link(&self, id: &str, person: Person) -> Result<(), Refusal> {
        self.change(|s| {
            s.links.insert(id.to_string(), person);
        })
    }

    /// Le compte d'une clé d'Admin ; [`Person::nobody`] : elle en avait un, et attend un nouveau lien.
    pub fn linked(&self, id: &str) -> Option<Person> {
        self.stored.lock().unwrap().links.get(id).cloned()
    }

    /// Une clé d'Admin est retirée : son lien aussi.
    pub fn unlink(&self, id: &str) {
        if self.linked(id).is_some() {
            let _ = self.change(|s| s.links.remove(id));
            self.stored.lock().unwrap().links.remove(id);
        }
    }

    /// Retire une clé gardée ici, confirmée ou non.
    pub fn remove(&self, id: &str) -> Option<Key> {
        let key = self.stored.lock().unwrap().keys.iter().find(|k| k.key.id == id).map(|k| k.key.clone())?;
        let _ = self.change(|s| s.keys.retain(|k| k.key.id != id));
        // Retirée tout de suite, même si le disque refuse.
        self.stored.lock().unwrap().keys.retain(|k| k.key.id != id);
        Some(key)
    }

    // --- Ouverture ---

    /// Les clés d'écran confirmées de ce compte pour ce nom.
    pub fn ids_of(&self, account: &str, rp: &str) -> Vec<String> {
        self.stored.lock().unwrap().keys.iter().filter(|k| k.opens_screen(account, rp)).map(|k| k.key.id.clone()).collect()
    }

    /// Ce compte a-t-il une clé qui attend la confirmation ?
    pub fn waits(&self, account: &str) -> bool {
        self.stored.lock().unwrap().keys.iter().any(|k| !k.confirmed && k.stands() && k.person.as_ref().is_some_and(|p| p.account == account))
    }

    /// Vérifie avec une clé d'écran de ce compte ; `None` : ce n'en est pas une.
    pub fn check(&self, id: &str, account: &str, rp: &str, verify: impl FnOnce(&mut Key) -> Result<(), Refusal>) -> Option<Result<(), Refusal>> {
        if !self.ids_of(account, rp).iter().any(|k| k == id) {
            return None;
        }
        // Le compteur doit être écrit pour que la clé serve : une copie se verrait au prochain usage.
        Some(
            self.change(|s| match s.keys.iter_mut().find(|k| k.key.id == id && k.opens_screen(account, rp)) {
                Some(k) => verify(&mut k.key),
                None => Err(Refusal::Invalid),
            })
            .and_then(|r| r),
        )
    }

    /// Une clé d'écran, ou une clé d'Admin liée à un compte ? `admin` : les clés d'Admin qui existent.
    /// Les comptes qui ont une clé d'écran pour ce nom, ou une de ces clés d'Admin ; chacun une fois.
    pub fn accounts(&self, rp: &str, admin: &[String]) -> Vec<String> {
        let s = self.stored.lock().unwrap();
        let screen = s.keys.iter().filter(|k| k.confirmed && k.usage == Usage::Screen && k.key.rp == rp).filter_map(|k| k.person.as_ref());
        let linked = s.links.iter().filter(|(id, _)| admin.contains(id)).map(|(_, p)| p);
        let all: std::collections::BTreeSet<&str> = screen.chain(linked).filter(|p| !p.is_nobody()).map(|p| p.account.as_str()).collect();
        all.into_iter().map(str::to_owned).collect()
    }

    pub fn any(&self, admin: &[String]) -> bool {
        let s = self.stored.lock().unwrap();
        s.keys.iter().any(|k| k.usage == Usage::Screen && k.stands()) || s.links.iter().any(|(id, p)| !p.is_nobody() && admin.contains(id))
    }

    // --- Navigateurs ---

    /// Ce navigateur ouvre l'écran ; vrai s'il n'était pas connu.
    pub fn note_browser(&self, id: &str, account: &str, person: &str, name: &str) -> bool {
        let now = now_secs();
        self.change(|s| {
            if let Some(b) = s.browsers.iter_mut().find(|b| b.id == id && b.account == account) {
                (b.person, b.name, b.last) = (person.into(), name.into(), now);
                return false;
            }
            if s.browsers.len() >= MAX_BROWSERS
                && let Some(i) = s.browsers.iter().enumerate().filter(|(_, b)| b.blocked.is_none()).min_by_key(|(_, b)| b.last).map(|(i, _)| i)
            {
                s.browsers.remove(i);
            }
            s.browsers.push(Browser { id: id.into(), account: account.into(), person: person.into(), name: name.into(), first: now, last: now, blocked: None });
            true
        })
        .unwrap_or(false)
    }

    pub fn browser_blocked(&self, id: &str, account: &str) -> bool {
        self.stored.lock().unwrap().browsers.iter().any(|b| b.id == id && b.account == account && b.blocked.is_some())
    }

    /// Bloque ou débloque un navigateur ; faux : inconnu.
    pub fn block_browser(&self, id: &str, account: &str, blocked: bool) -> Result<bool, Refusal> {
        self.change(|s| match s.browsers.iter_mut().find(|b| b.id == id && b.account == account) {
            Some(b) => {
                b.blocked = blocked.then(now_secs);
                true
            }
            None => false,
        })
    }

    /// Bloque ou débloque tous les navigateurs de ce compte.
    pub fn block_browsers_of(&self, account: &str, blocked: bool) {
        let set = |s: &mut Stored| {
            for b in s.browsers.iter_mut().filter(|b| b.account == account) {
                b.blocked = if blocked { b.blocked.or_else(|| Some(now_secs())) } else { None };
            }
        };
        if self.change(set).is_err() && blocked {
            // Bloqués tout de suite, même si le disque refuse.
            set(&mut self.stored.lock().unwrap());
        }
    }

    // --- Suspension ---

    pub fn suspended(&self) -> Option<String> {
        self.stored.lock().unwrap().suspended.clone()
    }

    /// Suspend l'ouverture jusqu'à la reprise sur place. `serials` : les certificats inconnus ; ceux
    /// que l'hôte a déjà vus ne comptent pas. Vrai si c'est nouveau.
    pub fn suspend(&self, why: &str, serials: &[String]) -> bool {
        let new = {
            let s = self.stored.lock().unwrap();
            if !serials.is_empty() && serials.iter().all(|x| s.seen.contains(x) || s.foreign.contains(x)) && (s.suspended.is_some() || s.foreign.is_empty()) {
                return false;
            }
            if s.suspended.is_some() && serials.is_empty() {
                return false;
            }
            s.suspended.is_none()
        };
        let set = |s: &mut Stored| {
            let more: Vec<String> = serials.iter().filter(|x| !s.seen.contains(x) && !s.foreign.contains(x)).cloned().collect();
            // Un certificat inconnu passe devant l'autre raison : c'est lui que l'hôte doit voir.
            if s.suspended.is_none() || !more.is_empty() {
                s.suspended = Some(why.to_string());
            }
            s.foreign.extend(more);
        };
        let _ = self.change(set);
        // Suspendue tout de suite, même si le disque refuse.
        set(&mut self.stored.lock().unwrap());
        new
    }

    /// Les certificats inconnus à montrer avant de reprendre.
    pub fn foreign(&self) -> Vec<String> {
        self.stored.lock().unwrap().foreign.clone()
    }

    /// Reprend, sur place : l'hôte a vu ces certificats inconnus (`shown`), ils ne suspendront plus. Un
    /// autre attend, qu'il n'a pas vu : rien ne reprend, [`Refusal::Expired`].
    pub fn resume(&self, shown: &[String]) -> Result<(), Refusal> {
        self.change(|s| {
            if s.foreign.iter().any(|x| !shown.contains(x)) {
                return Err(Refusal::Expired);
            }
            s.suspended = None;
            let seen = std::mem::take(&mut s.foreign);
            s.seen.extend(seen);
            Ok(())
        })?
    }

    /// Change ce qui est gardé, pour un essai.
    #[cfg(test)]
    pub fn stored_for_tests(&self, f: impl FnOnce(&mut Value)) {
        let mut stored = self.stored.lock().unwrap();
        let mut v = serde_json::to_value(&*stored).unwrap();
        f(&mut v);
        *stored = serde_json::from_value(v).unwrap();
    }

    // --- Pour Admin ---

    /// Les clés gardées ici, pour `GET /api/relay` ; `rp` : le nom de bout en bout du moment.
    pub fn view(&self, rp: Option<&str>) -> Value {
        let s = self.stored.lock().unwrap();
        s.keys
            .iter()
            .filter(|k| k.stands())
            .map(|k| {
                json!({
                    "id": k.key.id, "name": k.key.name, "added": k.key.added, "used": k.key.used,
                    "current": rp == Some(k.key.rp.as_str()), "usage": k.usage.as_str(), "confirmed": k.confirmed, "code": k.code,
                    "account": k.person.as_ref().map(|p| p.account.as_str()), "person": k.person.as_ref().map(|p| p.name.as_str()),
                })
            })
            .collect()
    }

    pub fn browsers(&self) -> Vec<Browser> {
        self.stored.lock().unwrap().browsers.clone()
    }
}

impl Person {
    /// Une clé qui n'est plus à personne.
    fn nobody() -> Person {
        Person { account: String::new(), name: String::new() }
    }

    pub fn is_nobody(&self) -> bool {
        self.account.is_empty()
    }
}

impl Held {
    /// Confirmée, ou encore à temps pour l'être. Sinon, elle est comme absente.
    fn stands(&self) -> bool {
        self.confirmed || now_secs().saturating_sub(self.key.added) < CONFIRM_WITHIN
    }

    fn opens_screen(&self, account: &str, rp: &str) -> bool {
        self.confirmed && self.usage == Usage::Screen && self.key.rp == rp && self.person.as_ref().is_some_and(|p| p.account == account)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys() -> (ScreenKeys, PathBuf) {
        let dir = std::env::temp_dir().join(format!("kyber-admin-ecran-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        (ScreenKeys::load(&dir), dir)
    }

    fn key(id: &str) -> Key {
        Key { id: id.into(), name: "iPhone".into(), rp: "pc".into(), alg: -7, public_key: "x".into(), counter: 0, added: now_secs(), used: None }
    }

    fn target(account: &str, usage: Usage) -> Target {
        Target { person: Some(Person { account: account.into(), name: account.into() }), usage }
    }

    #[test]
    fn une_cle_ne_sert_qu_une_fois_confirmee_et_a_son_compte() {
        let (k, dir) = keys();
        k.hold(key("a"), target("lea", Usage::Screen), &[]).unwrap();
        assert!(k.ids_of("lea", "pc").is_empty() && k.waits("lea") && !k.waits("max"));
        assert_eq!(k.check("a", "lea", "pc", |_| Ok(())), None, "pas confirmée");
        k.confirm("a", |_| panic!("une clé d'écran ne va jamais avec celles d'Admin")).unwrap();
        assert_eq!(k.ids_of("lea", "pc"), vec!["a"]);
        assert!(k.ids_of("max", "pc").is_empty() && k.ids_of("lea", "autre").is_empty());
        assert_eq!(k.check("a", "max", "pc", |_| Ok(())), None);
        assert_eq!(k.check("a", "lea", "pc", |_| Err(Refusal::Invalid)), Some(Err(Refusal::Invalid)));
        // Confirmée une fois ; relue du disque.
        assert_eq!(k.confirm("a", |_| Ok(())), Err(Refusal::Expired));
        assert_eq!(ScreenKeys::load(&dir).ids_of("lea", "pc"), vec!["a"]);
        // Une clé d'Admin confirmée part de ce fichier, avec son lien.
        k.hold(key("b"), target("lea", Usage::Admin), &[]).unwrap();
        let mut kept = None;
        k.confirm("b", |key| {
            kept = Some(key.id);
            Ok(())
        })
        .unwrap();
        assert_eq!(kept.as_deref(), Some("b"));
        assert!(k.view(None).as_array().unwrap().iter().all(|v| v["id"] != "b"));
        assert_eq!(k.linked("b").unwrap().account, "lea");
        assert!(!k.ids_of("lea", "pc").contains(&"b".to_string()));
        // Un lien ne compte que si sa clé existe.
        assert!(k.remove("a").is_some());
        assert!(k.any(&["b".into()]) && !k.any(&[]) && !k.any(&["autre".into()]));
        // Détachée : la clé n'est plus à personne, et le reste après un redémarrage.
        k.clear(&["b".into(), "jamais-liee".into()]);
        assert!(k.linked("jamais-liee").unwrap().is_nobody());
        assert!(k.linked("b").unwrap().is_nobody() && !k.any(&["b".into()]));
        assert!(ScreenKeys::load(&dir).linked("b").unwrap().is_nobody());
        k.unlink("b");
        assert!(k.linked("b").is_none() && ScreenKeys::load(&dir).linked("b").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Un ajout ne remplace jamais une clé déjà connue, d'écran ou d'Admin, confirmée ou non.
    #[test]
    fn un_identifiant_deja_connu_est_refuse() {
        let (k, dir) = keys();
        let code = k.hold(key("a"), target("lea", Usage::Screen), &[]).unwrap();
        assert!(code.len() == 7 && code.replace(' ', "").bytes().all(|b| b.is_ascii_digit()), "{code}");
        assert_eq!(k.view(None)[0]["code"], code.as_str());
        assert_eq!(k.hold(key("a"), target("max", Usage::Screen), &[]), Err(Refusal::Invalid), "elle attend");
        k.confirm("a", |_| Ok(())).unwrap();
        assert!(k.view(None)[0]["code"].is_null(), "le code ne sert qu'à confirmer");
        for usage in [Usage::Screen, Usage::Admin] {
            assert_eq!(k.hold(key("a"), target("max", usage), &[]), Err(Refusal::Invalid));
            assert_eq!(k.hold(key("b"), target("max", usage), &["b".into()]), Err(Refusal::Invalid), "une clé d'Admin");
        }
        assert_eq!((k.ids_of("lea", "pc"), k.ids_of("max", "pc")), (vec!["a".to_string()], vec![]));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn plafonds_et_oubli_des_cles_jamais_confirmees() {
        let (k, dir) = keys();
        for i in 0..MAX_PER_ACCOUNT {
            k.hold(key(&format!("l{i}")), target("lea", Usage::Screen), &[]).unwrap();
        }
        assert_eq!(k.hold(key("l9"), target("lea", Usage::Screen), &[]), Err(Refusal::Full));
        k.hold(key("m"), target("max", Usage::Screen), &[]).unwrap();
        let mut old = key("vieille");
        old.added -= CONFIRM_WITHIN;
        k.hold(old, target("max", Usage::Screen), &[]).unwrap();
        assert_eq!(k.confirm("vieille", |_| Ok(())), Err(Refusal::Expired));
        assert!(k.view(None).as_array().unwrap().iter().all(|v| v["id"] != "vieille"));
        k.hold(key("m2"), target("max", Usage::Screen), &[]).unwrap();
        // Jamais confirmées, elles ne comptent plus : ni place, ni attente, ni certificat.
        k.hold(key("a1"), target("zoe", Usage::Admin), &[]).unwrap();
        assert!(k.waiting_admin() == 1 && k.waits("zoe") && k.any(&[]));
        k.stored.lock().unwrap().keys.iter_mut().for_each(|h| h.key.added -= CONFIRM_WITHIN);
        assert!(k.waiting_admin() == 0 && !k.waits("zoe") && !k.waits("lea") && !k.any(&[]));
        assert_eq!(k.room(&target("lea", Usage::Screen)), Ok(()), "les cinq d'avant ne prennent plus de place");
        k.hold(key("l10"), target("lea", Usage::Screen), &[]).unwrap();
        assert!(!k.stored.lock().unwrap().keys.iter().any(|h| h.key.id != "l10"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn suspension_et_reprise() {
        let (k, dir) = keys();
        let serials = vec!["ab".to_string()];
        assert!(k.suspend("foreign", &serials) && !k.suspend("foreign", &serials));
        assert_eq!(ScreenKeys::load(&dir).suspended().as_deref(), Some("foreign"), "tient après un redémarrage");
        k.clear(&[]);
        assert!(k.suspended().is_some(), "détacher ne reprend pas");
        // Un de plus pendant la suspension, puis un redémarrage : la reprise les connaît tous les deux.
        assert!(!k.suspend("foreign", &["ab".into(), "ef".into()]));
        let k = ScreenKeys::load(&dir);
        // Seulement avec tous ceux qu'il a vus.
        assert_eq!(k.foreign(), vec!["ab", "ef"]);
        assert_eq!(k.resume(&["ab".into()]), Err(Refusal::Expired));
        assert!(k.suspended().is_some() && ScreenKeys::load(&dir).foreign().len() == 2);
        k.resume(&k.foreign()).unwrap();
        let k = ScreenKeys::load(&dir);
        assert!(k.suspended().is_none() && !k.suspend("foreign", &["ab".into(), "ef".into()]), "l'hôte a vu ceux-là");
        assert!(k.suspend("foreign", &["ab".into(), "ef".into(), "cd".into()]), "pas celui-ci");
        k.resume(&["cd".into()]).unwrap();
        assert!(k.suspend("lost", &[]) && !k.suspend("lost", &[]));
        // Trouvé pendant une suspension pour une autre raison : montré, et la reprise le demande.
        k.suspend("foreign", &["gh".into()]);
        assert_eq!((k.suspended().as_deref(), k.foreign()), (Some("foreign"), vec!["gh".to_string()]));
        assert_eq!(k.resume(&[]), Err(Refusal::Expired));
        k.resume(&["gh".into()]).unwrap();
        assert!(k.suspended().is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn un_disque_qui_refuse_ne_confirme_rien() {
        let (k, dir) = keys();
        k.hold(key("a"), target("lea", Usage::Screen), &[]).unwrap();
        // Le dossier devient un fichier : plus rien ne s'écrit.
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::write(&dir, b"").unwrap();
        assert_eq!(k.confirm("a", |_| Ok(())), Err(Refusal::NotSaved));
        assert!(k.ids_of("lea", "pc").is_empty());
        // Mais retirer vaut tout de suite.
        assert!(k.remove("a").is_some() && !k.any(&[]));
        let _ = std::fs::remove_file(dir);
    }

    #[test]
    fn navigateurs_bloques_un_par_un() {
        let (k, dir) = keys();
        assert!(k.note_browser("n1", "lea", "Léa", "Firefox") && !k.note_browser("n1", "lea", "Léa", "Firefox"));
        assert!(k.note_browser("n2", "lea", "Léa", "Safari"));
        assert_eq!(k.block_browser("n1", "lea", true), Ok(true));
        assert!(k.browser_blocked("n1", "lea") && !k.browser_blocked("n2", "lea") && !k.browser_blocked("n1", "max"));
        assert_eq!(k.block_browser("n9", "lea", true), Ok(false));
        k.note_browser("n1", "lea", "Léa", "Firefox");
        assert!(k.browser_blocked("n1", "lea"), "revenir ne débloque pas");
        let _ = std::fs::remove_dir_all(dir);
    }
}
