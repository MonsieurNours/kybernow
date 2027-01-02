//! Une session passe d'un appareil à l'autre, sans rien fermer sur
//! l'ordinateur (docs/envoyer.md).
//!
//! La demande, l'accord et le jeton sont ceux des appareils proches
//! ([`crate::near`]). Ici : ce que le nouveau doit savoir lire, le spectateur
//! tenu, le geste qui fait tout changer de mains, l'ancien prévenu puis coupé,
//! et ce qu'Admin retrouve après un redémarrage.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::AppState;
use crate::activity::{DeviceInfo, Live, NewHost};
use crate::near::{Arrival, Ask, Moved, Party};
use crate::share::Origin;

/// Le nom d'une session passée, dans Kyber. Tiré au hasard à chaque passage,
/// il ne resert jamais.
pub const KYBER_USER: &str = "kn-suite-";
const FILE: &str = "passage.json";
/// Après un redémarrage d'Admin, l'app a ce temps pour redemander sa session.
const COMES_BACK: Duration = Duration::from_secs(90);

/// La session passée en cours : de quoi la retrouver après un redémarrage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Current {
    kyber_name: String,
    device_id: String,
    user: String,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Kept {
    #[serde(default)]
    current: Option<Current>,
    /// Les appareils dont la session est partie, et vers lequel.
    #[serde(default)]
    moved: Vec<Gone>,
    /// Les appareils qui se servent du compte d'un autre, et leur identifiant à eux.
    #[serde(default)]
    apart: Vec<Apart>,
}

/// Le second appareil d'un compte fait pour un seul : ce qu'il annonce, et
/// sous quoi Admin le range depuis qu'une session a passé entre les deux.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Apart {
    user: String,
    claimed: String,
    id: String,
}
const MAX_APART: usize = 64;

/// Un appareil dont la session est partie. Un `prepare` ou un signe de vie ne
/// prouve pas toujours sa clé : son compte et son identifiant suffisent pour
/// lui dire qu'elle n'est plus ici, jamais pour lui donner quoi que ce soit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Gone {
    device_id: String,
    user: String,
    known: crate::near::Moved,
}

/// L'ancien, à couper dans Kyber : au plus tard à cet instant.
struct Leaving {
    live: Live,
    new: String,
    until: Instant,
}

#[derive(Default)]
pub struct Passage {
    file: Option<PathBuf>,
    kept: Mutex<Kept>,
    leaving: Mutex<Vec<Leaving>>,
    /// Retrouvée au démarrage d'Admin, pas encore redemandée par son app.
    awaited: Mutex<Option<Instant>>,
}

impl Passage {
    pub fn open(data_dir: &std::path::Path) -> Passage {
        let file = data_dir.join(FILE);
        let kept: Kept = crate::store::load_json(&file);
        let awaited = kept.current.as_ref().map(|_| Instant::now());
        Passage { file: Some(file), kept: Mutex::new(kept), leaving: Mutex::default(), awaited: Mutex::new(awaited) }
    }

    fn keep(&self, f: impl FnOnce(&mut Kept)) {
        let before = self.kept.lock().unwrap().clone();
        f(&mut self.kept.lock().unwrap());
        self.save(&before);
    }

    /// Écrit ce qui est gardé, s'il n'est plus `before`.
    fn save(&self, before: &Kept) {
        let kept = self.kept.lock().unwrap();
        if *kept != *before
            && let (Some(file), Ok(bytes)) = (&self.file, serde_json::to_vec_pretty(&*kept))
            && let Err(e) = crate::durable::write(file, bytes)
        {
            tracing::warn!("session passée non enregistrée : {e}");
        }
    }

    /// Cet appareil retrouve le nom de sa session passée : Admin a redémarré.
    pub fn name_of(&self, device_id: &str, user: &str) -> Option<String> {
        let kept = self.kept.lock().unwrap();
        kept.current.as_ref().filter(|c| c.device_id == device_id && c.user == user).map(|c| c.kyber_name.clone())
    }

    /// L'identifiant de cet appareil, s'il se sert du compte d'un autre.
    pub fn apart(&self, user: &str, claimed: &str) -> Option<String> {
        self.kept.lock().unwrap().apart.iter().find(|a| a.user == user && (a.claimed == claimed || a.id == claimed)).map(|a| a.id.clone())
    }

    fn gone(&self, device_id: &str, user: &str) -> Option<String> {
        let kept = self.kept.lock().unwrap();
        kept.moved.iter().find(|g| g.device_id == device_id && g.user == user).map(|g| g.known.id.clone())
    }
}

/// Où est passée la session de cet appareil, s'il n'en a pas ouvert depuis.
pub fn moved(s: &AppState, device_id: &str, user: &str) -> Option<Value> {
    // Jamais au milieu d'un passage : il note le départ avant de finir.
    let gone = s.near.held(|| s.passage.gone(device_id, user))?;
    s.near.moved(&gone)
}

/// L'app redemande sa session passée : Admin a redémarré.
pub fn resumed(s: &AppState, device_id: &str, user: &str) {
    if let Some(name) = s.passage.name_of(device_id, user) {
        s.activity.renamed(device_id, &name);
        *s.passage.awaited.lock().unwrap() = None;
    }
}

/// Au démarrage : ceux dont la session est partie le savent encore.
pub fn at_start(s: &AppState) {
    let all = s.passage.kept.lock().unwrap().moved.iter().map(|g| g.known.clone()).collect();
    s.near.restore_moved(all);
}

/// Un jeton de Kyber pour la session en cours, quand son nom n'est pas celui
/// d'un compte : il n'a pas de mot de passe.
pub fn kyber_token(s: &AppState, live: &Live) -> Option<Value> {
    if live.kyber_name == live.user {
        return None;
    }
    let secret = s.kyber.jwt_secret()?;
    let lifetime = crate::accounts::KYBER_TOKEN_LIFETIME;
    Some(json!({ "token": crate::kyber_proxy::jwt(&secret, &live.kyber_name, lifetime), "user": live.kyber_name, "expires": lifetime }))
}

/// Le même compte, et celui d'une seule personne.
fn same_person(s: &AppState, live: &Live, to: &Arrival) -> bool {
    if to.shared {
        return false;
    }
    let account = |entry: &Option<String>| entry.as_deref().and_then(|id| s.accounts.entry(id)).map(|e| e.account);
    match (account(&live.entry), account(&to.party.entry)) {
        (Some(a), Some(b)) => a == b,
        // Deux appareils d'un compte de l'ordinateur : il peut servir à plusieurs.
        _ => live.user == to.party.user && s.rights.device_of(&live.user).is_some(),
    }
}

/// Ce que la question doit dire : ce qui s'arrêtera en passant à cet appareil.
pub fn stops(s: &AppState, to: Option<&Arrival>) -> Vec<&'static str> {
    let (Some(live), Some(to)) = (s.activity.live(), to) else { return Vec::new() };
    if same_person(s, &live, to) {
        return Vec::new();
    }
    let mut all = Vec::new();
    if s.share.hosted_by(&live.device_id) {
        all.push("share");
    }
    if s.recording.active() {
        all.push("recording");
    }
    all
}

/// L'écran que montre la session : son écran virtuel, sinon le principal.
async fn screen(s: &AppState) -> Option<(u32, crate::display::Mode)> {
    crate::share_api::host_screen(s).await
}

/// Ce que l'appareil qui reçoit devra savoir lire. Nul : Kyber ne le dit pas.
pub async fn image(s: &AppState) -> Value {
    let Some((display, _)) = screen(s).await else { return Value::Null };
    crate::share_api::host_image(s, display).await.unwrap_or(Value::Null)
}

/// Le jeton du spectateur tenu : cet écran, sans son, ni commandes, ni image à lui.
pub fn spectator_token(s: &AppState, name: &str, display: u32, lifetime: i64) -> Option<String> {
    let secret = s.kyber.jwt_secret()?;
    let claims = json!({ "kn_role": "spectator", "kn_display": display, "kn_rev": 1, "kn_held": true, "kn_quality": "host", "kn_only_host": true });
    Some(crate::kyber_proxy::jwt_with(&secret, name, lifetime, claims))
}

/// L'écran à regarder, et son mode.
pub async fn watch(s: &AppState) -> Option<(u32, crate::display::Mode)> {
    screen(s).await
}

/// Ce que dit le nouveau de lui-même. Une liste de champs permis : le reste est ignoré.
#[derive(Debug, Default, Deserialize)]
pub struct Wanted {
    #[serde(default)]
    pub device: DeviceInfo,
    #[serde(default)]
    pub profile: Option<String>,
    /// L'écran du nouveau sait montrer le HDR.
    #[serde(default)]
    pub hdr: bool,
}

/// La session passe au nouveau. `Ok(None)` : c'était déjà fait.
pub fn take(s: &AppState, near: &str, secret: &str, me: (&Party, &str), wanted: Wanted, allowed: impl Fn(&Party) -> bool) -> Result<Option<(Live, bool)>, crate::near::No> {
    let (party, key) = me;
    let name = s.near.receiver_name(near).unwrap_or_else(|| wanted.device.name.clone());
    // Tout ce qui demande un calcul, avant les verrous.
    let claimed = if wanted.device.id.trim().is_empty() { party.id.clone() } else { wanted.device.id.clone() };
    let mut id = crate::rights::device_key(s, &party.user, &claimed);
    let mut apart = None;
    // Redemandé après un premier succès, la session est déjà à cet appareil-là : sa clé le dit.
    let mine = |l: &Live| l.user == party.user && l.key.as_deref() == Some(key);
    if s.activity.live().is_some_and(|l| l.device_id == id && !mine(&l)) {
        if s.rights.device_of(&party.user).is_none() {
            // Un compte tapé à la main, et le même identifiant des deux côtés : la
            // Station ne saurait plus les distinguer. La session reste où elle est.
            return Err(crate::near::No::Unable);
        }
        // Le même compte, ou l'identifiant de l'ancien : c'est la clé qui compte.
        id = format!("{id}#{}", &party.id[..8]);
        apart = Some(Apart { user: party.user.clone(), claimed, id: id.clone() });
    }
    if s.display.screens_in_use() > 1 {
        return Err(crate::near::No::SeveralScreens);
    }
    let info = DeviceInfo { id: id.clone(), name: name.clone(), ..wanted.device };
    let together = s.near.receiver(near).zip(s.activity.live()).is_some_and(|(to, live)| same_person(s, &live, &to));
    let kyber_name = format!("{KYBER_USER}{}", hex::encode(rand::random::<[u8; 12]>()));
    let host = NewHost { info, user: party.user.clone(), entry: party.entry.clone(), key: key.to_string(), kyber_name: kyber_name.clone(), profile: wanted.profile };
    let origin = Origin::Host { device_id: id.clone(), user: party.user.clone(), name: name.clone() };
    let mut old = None;
    let before = s.passage.kept.lock().unwrap().clone();
    let current = Current { kyber_name, device_id: id.clone(), user: party.user.clone() };
    let passes = |a: &Ask| {
        let session = a.session()?;
        if s.preparing.load(Ordering::SeqCst) > 0 || s.lend.borrower().is_some() || !a.parties().iter().all(&allowed) {
            return None;
        }
        old = s.activity.hand_over(session, host, |was| {
            s.display.give(&was.device_id, &id);
            s.launcher.given(&was.device_id, &id, &name);
            if together {
                s.share.given(&was.device_id, origin);
            }
        });
        let Some(old) = &old else { return None };
        // Noté avant la fin du geste : l'ancien qui redemande aussitôt apprend qu'elle est passée.
        let mut k = s.passage.kept.lock().unwrap();
        k.moved.retain(|g| !(g.device_id == old.device_id && g.user == old.user));
        k.moved.extend(Moved::by(a).map(|known| Gone { device_id: old.device_id.clone(), user: old.user.clone(), known }));
        k.current = Some(current);
        k.apart.retain(|o| apart.as_ref().is_none_or(|a| !(o.user == a.user && o.claimed == a.claimed)));
        k.apart.extend(apart);
        let more = k.apart.len().saturating_sub(MAX_APART);
        k.apart.drain(..more);
        s.activity.live().map(|l| l.secret)
    };
    if !s.near.take(near, &party.id, secret, Instant::now(), passes)? {
        return Ok(None);
    }
    let old = old.expect("passée à l'instant");
    tracing::info!("la session de {} passe à {name}", old.name);
    s.audio.heartbeat();
    // Plus aucun nouveau flux pour l'ancien ; ceux qu'il a se ferment avec lui.
    s.relay.no_more(&old.device_id);
    s.passage.leaving.lock().unwrap().push(Leaving { live: old.clone(), new: id.clone(), until: Instant::now() + crate::near::HANDOVER });
    *s.passage.awaited.lock().unwrap() = None;
    // Ceux qui en ont rouvert une depuis ne sont plus partis.
    let all = s.near.all_moved();
    s.passage.kept.lock().unwrap().moved.retain(|g| all.contains(&g.known));
    s.passage.save(&before);
    Ok(Some((old, together)))
}

/// Ce qui suit le geste, sans verrou : ce qui ne passe pas à une autre
/// personne s'arrête, et le relais et les écrans suivent.
pub async fn after(s: &AppState, old: &Live, together: bool) {
    if !together {
        if s.share.hosted_by(&old.device_id) {
            crate::share_api::close_share(s).await;
        }
        if s.recording.active() {
            crate::recording::stop(s, crate::recording::EndReason::Ended).await;
        }
    }
}

/// Le nouveau a l'image de sa connexion d'hôte, ou le temps est passé :
/// l'ancien est coupé dans Kyber, et son dernier jeton n'y rouvre rien.
pub fn part(s: &AppState, host_has_picture: Option<&str>) {
    let now = Instant::now();
    let due: Vec<Leaving> = {
        let mut all = s.passage.leaving.lock().unwrap();
        let (due, left) = all.drain(..).partition(|l: &Leaving| l.until <= now || host_has_picture == Some(l.new.as_str()));
        *all = left;
        due
    };
    for l in due {
        s.relay.revoke_device(&l.live.device_id);
        crate::cut::left(s, &l.live.kyber_name);
        tracing::info!("{} est coupé de Kyber : sa session est passée", l.live.name);
    }
}

/// La session que la personne ouvre sur cet appareil va commencer : il n'est
/// plus « parti », et son compte peut revenir dans Kyber. Son ancienne
/// connexion, pas encore coupée, l'est maintenant : plus tard, elle
/// emporterait la nouvelle.
pub async fn opens(s: &AppState, device_id: &str, user: &str) {
    let mine: Vec<Leaving> = {
        let mut all = s.passage.leaving.lock().unwrap();
        let (mine, others) = all.drain(..).partition(|l: &Leaving| l.live.kyber_name == user);
        *all = others;
        mine
    };
    if !mine.is_empty() {
        mine.iter().for_each(|l| s.relay.revoke_device(&l.live.device_id));
        crate::cut::once(s, user).await;
    }
    if let Some(id) = s.passage.gone(device_id, user) {
        s.near.came_back(&id);
        s.passage.keep(|k| k.moved.retain(|g| !(g.device_id == device_id && g.user == user)));
    }
    crate::cut::welcome(s, user).await;
}

/// Ce que reçoit le nouveau : la réponse de `prepare` pour une session déjà
/// là. `hdr` : son écran sait le montrer.
pub async fn answer(s: &AppState, live: &Live, holder: Option<String>, hdr: bool) -> Value {
    use crate::display::Ability;
    let (resize, sizes) = match s.display.ability(&live.device_id) {
        Ability::Live => ("live", Vec::new()),
        Ability::OnRequest(sizes) => ("on_request", sizes),
        Ability::None => ("none", Vec::new()),
    };
    let screen = s.display.status()["session"].clone();
    let audio = s.audio.status()["session"].clone();
    let mut v = json!({
        "taken": true,
        "virtual_display": !screen.is_null(),
        "applied": s.display.primary_screen().map(|(_, m)| m),
        "audio": { "routed": !audio.is_null(), "channels": audio["channels"] },
        "kyber_port": s.kyber.port(),
        "kyber_fingerprint": crate::kyber_proxy::kyber_fingerprint(s),
        "heartbeat_seconds": 5,
        "resize": resize,
        "sizes": sizes,
        "hdr": [hdr && image(s).await["hdr"] == true],
        "kyber_token": kyber_token(s, live),
    });
    if let Some(holder) = holder {
        v["holder"] = holder.into();
    }
    v
}

/// Un droit retiré pendant le geste : la session passée finit tout de suite.
pub async fn undo(s: &AppState, live: &Live) {
    tracing::info!("la session passée à {} est coupée : il n'y a plus droit", live.name);
    s.relay.revoke_device(&live.device_id);
    crate::cut::name(s, &live.kyber_name);
    let _ = crate::api::end_stream(s, &live.user, Some(live.device_id.clone()), None).await;
}

/// L'écran du nouveau n'a pas le HDR : la session repasse en SDR.
pub async fn plain(s: &AppState, live: &Live) {
    if image(s).await["hdr"] != true {
        return;
    }
    let (d, id) = (s.display.clone(), live.device_id.clone());
    let _ = tokio::task::spawn_blocking(move || d.set_session_hdr(&id, &[None])).await;
}

/// Chaque seconde : l'ancien à couper, et un nom que plus personne ne tient.
pub fn tidy(s: &AppState) {
    part(s, None);
    let (current, live) = s.near.held(|| (s.passage.kept.lock().unwrap().current.clone(), s.activity.live()));
    let Some(current) = current else { return };
    let held = match live {
        // Retrouvée à l'instant, elle reprend son nom ([`resumed`]).
        Some(l) => l.kyber_name == current.kyber_name || (l.device_id == current.device_id && l.user == current.user),
        // Admin vient de redémarrer : l'app va redemander sa session.
        None => s.passage.awaited.lock().unwrap().is_some_and(|at| at.elapsed() < COMES_BACK),
    };
    if !held {
        s.passage.keep(|k| drop(k.current.take_if(|c| *c == current)));
        crate::cut::left(s, &current.kyber_name);
        tracing::info!("le nom d'une session passée est rendu");
    }
}
