//! Ce qui se fait en arrière-plan, sur des fils à part : sondage d'Admin
//! (état, système, aperçu), découverte des Stations (mDNS `_kybernow._tcp`),
//! ajout par code ou par adresse. Les résultats reviennent à la boucle
//! principale par le canal des événements.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Duration;

use kybernow_core::console::{Console, ConsoleError, DeviceInfo, Info, Mode, PairStatus, StationError, StationInfo};
use kybernow_core::pairing::PairBegin;
use kybernow_core::invite;
use kybernow_core::lend;
use kybernow_core::profile::Capabilities;
use kybernow_core::relay::{self, RelayAddr, RelayMode, RelayRoute};
use kybernow_core::share::{self, JoinRequest, JoinTarget, Joining, PendingJoin, ShareAvailability, ShareTarget};
use kybernow_core::wake::WakeTarget;

use super::Event;
use crate::away::SignedIn;
use crate::app::{BorrowSource, Found, PairEnd, HostError, LendAvail, LendHostView, LendLive, LendOp, LendSlotUi, LendState, LendSteam, SessionId, ShareAvail, ShareOp, ShareView, StationKind, StationLive, StationRefusal};
use crate::model::{new_id, Borrowed, Host, HostRelay, HostSettings, WakeCard};

/// Sonde un ordinateur : en ligne ou non, son système, sa Station, et son
/// aperçu s'il en manque un.
pub fn poll(mut host: Host, want_preview: bool, tx: Sender<Event>) {
    std::thread::spawn(move || {
        // Un ordinateur d'un compte KyberNow que la découverte ne voit pas sur le réseau : ses adresses locales connues
        // essayées en même temps que sa présence chez le relais (docs/comptes.md, « Sur le réseau ou « Hors de chez
        // vous » ») ; aucune ne répond : « Hors de chez vous » si le relais le dit connecté (jamais de sonde par le
        // relais toutes les 8 s).
        let account = super::accounts::access(&host.id).is_some();
        if host.address.is_empty() && account {
            let (near, away) = std::thread::scope(|s| {
                let relay = s.spawn(|| away_from_home(&host, &ConsoleError::Network(String::from("absent du réseau"))));
                (super::accounts::reach(&host), relay.join().unwrap_or(false))
            });
            let Some((address, port)) = near else {
                let _ = tx.send(Event::HostInfo { id: host.id.clone(), online: false, away, relay: None, os: None, gpu: None, av1: false, pyrowave: false, virtual_display: None, max_screens: None, near: None, station: None, rights: None, wake: Vec::new(), own_device: None, share: None, lend: None, lend_view: None, gamepads: None, hdr: None, error: None });
                return;
            };
            let _ = tx.send(Event::Account(super::accounts::AccountEvent::Reached { host: host.id.clone(), at: Some((address.clone(), port)) }));
            host.address = address;
            host.port = port;
        }
        // Un ordinateur d'un compte : le jeton d'accès du relais ; un ordinateur appairé : le compte de l'appareil.
        let c = super::accounts::console_of(&host);
        match c.info() {
            Ok(info) => {
                let os = (!info.os.is_empty()).then(|| info.os.clone());
                let station = station_live(&info);
                // Prêt de l'ordinateur : ce que « Prêter l'ordinateur… » peut faire, et, le prêt activé, la vue du prêt
                // (l'accueil dit « Prêté à {prénom} » et propose « Reprendre l'ordinateur »).
                let lend_avail = match info.lend {
                    None => LendAvail::Unsupported,
                    Some(l) if l.available && l.enabled => LendAvail::Available,
                    Some(l) if !l.available => LendAvail::Impossible,
                    Some(_) => LendAvail::Off,
                };
                let lend_view = if lend_avail == LendAvail::Available { c.lend_state().ok().map(|v| lend_view(&v)) } else { None };
                let _ = tx.send(Event::HostInfo {
                    id: host.id.clone(),
                    online: true,
                    away: false,
                    relay: info.relay.as_ref().map(host_relay),
                    os,
                    gpu: info.gpu.clone(),
                    av1: info.av1,
                    pyrowave: info.pyrowave_offered(),
                    virtual_display: Some(info.virtual_display.available),
                    max_screens: Some(info.virtual_display.max_screens()),
                    near: Some(kybernow_ui::near_core::able(&info)),
                    station: Some(station),
                    rights: Some(super::computer::rights(&info)),
                    wake: wake_cards(&info),
                    own_device: info.station.is_some().then_some(info.account.own_device),
                    share: Some(share_avail(&info)),
                    lend: Some(lend_avail),
                    lend_view,
                    gamepads: Some(info.gamepads_available()),
                    hdr: Some(station_hdr(&info)),
                    error: None,
                });
                if super::titles::sync(&c, &host.id, &info) {
                    let _ = tx.send(Event::Titles { id: host.id.clone() });
                }
                if want_preview
                    && let Ok(bytes) = c.preview(960)
                    && !bytes.is_empty()
                {
                    // Décodé et gardé ici : le fil de l'interface n'a plus qu'à le montrer.
                    if let Some(image) = crate::ui::canvas::decode_jpeg(&bytes) {
                        let _ = tx.send(Event::Preview { id: host.id.clone(), jpeg: bytes, image });
                    }
                }
            }
            Err(e) => {
                log::info!("{} : hors ligne ({e})", host.name);
                // Un ordinateur d'un compte joint à une adresse connue qui ne répond plus : la prochaine sonde les essaie de nouveau.
                if account && matches!(e, ConsoleError::Network(_)) {
                    let _ = tx.send(Event::Account(super::accounts::AccountEvent::Reached { host: host.id.clone(), at: None }));
                }
                // Le réseau ne répond pas : l'ordinateur est peut-être joignable par le relais (« Hors de chez vous »).
                let away = away_from_home(&host, &e);
                // Le mot de passe refusé, une Station réinstallée : dits sous le nom, à l'accueil.
                let error = match &e {
                    ConsoleError::Http { status: 401, .. } => Some(HostError::PasswordRefused),
                    ConsoleError::CertificateChanged { .. } => Some(HostError::Reinstalled),
                    _ => None,
                };
                let _ = tx.send(Event::HostInfo { id: host.id.clone(), online: false, away, relay: None, os: None, gpu: None, av1: false, pyrowave: false, virtual_display: None, max_screens: None, near: None, station: None, rights: None, wake: Vec::new(), own_device: None, share: None, lend: None, lend_view: None, gamepads: None, hdr: None, error });
            }
        }
    });
}

/// Le HDR que la Station annonce (`Info::hdr` du cœur, `GET /api/stream/info`) ; absent (Station d'avant le HDR) :
/// « L'ordinateur ne propose pas le HDR. ».
pub fn station_hdr(info: &kybernow_core::console::Info) -> crate::app::StationHdr {
    use crate::app::StationHdr;
    use kybernow_core::profile::HdrReason;
    match &info.hdr {
        Some(h) if h.available => StationHdr::Available,
        Some(h) => match HdrReason::from_station(h.reason.as_deref()) {
            HdrReason::Windows => StationHdr::Windows,
            HdrReason::Encoder => StationHdr::Encoder,
            HdrReason::Display => StationHdr::Display,
            _ => StationHdr::Off,
        },
        None => StationHdr::Off,
    }
}

/// Le relais d'un ordinateur tel qu'Admin le donne (`info.relay`), à garder avec lui.
fn host_relay(r: &relay::RelayInfo) -> HostRelay {
    HostRelay { server: r.server.clone(), id: r.id.clone(), remote_access: r.remote_access }
}

/// La présence au relais se redemande toutes les 30 s au plus par ordinateur : chaque appel ouvre une connexion brève,
/// et l'accueil sonde toutes les 8 s.
const PRESENCE_EVERY: Duration = Duration::from_secs(30);

/// Ce que le relais a dit de chaque ordinateur (son identifiant chez lui), et quand.
static PRESENCE: std::sync::Mutex<Option<HashMap<String, (std::time::Instant, bool)>>> = std::sync::Mutex::new(None);

/// L'ordinateur n'a pas répondu sur le réseau : est-il joignable par le relais ? C'est le cas quand sa Station a donné
/// un relais avec « Accès hors de chez vous » actif, que l'empreinte d'Admin est connue (jamais de premier contact par
/// le relais), que `KYBERNOW_RELAY` n'est pas `off`, que l'échec est un silence du réseau (Admin qui répond, même par un
/// refus ou un autre certificat, n'est pas « hors de chez vous ») et que le relais dit l'ordinateur connecté. Un relais
/// muet : « Hors ligne », comme avant.
fn away_from_home(host: &Host, error: &ConsoleError) -> bool {
    if RelayMode::current() == RelayMode::Off || !matches!(error, ConsoleError::Network(_)) || !host.relay.as_ref().is_some_and(|r| r.remote_access) {
        return false;
    }
    let Some(route) = super::session::relay_route(host) else { return false };
    let Ok(addr) = route.relay_addr() else { return false };
    let now = std::time::Instant::now();
    if let Some((at, present)) = PRESENCE.lock().unwrap().as_ref().and_then(|m| m.get(&route.station)).copied()
        && now.duration_since(at) < PRESENCE_EVERY
    {
        return present;
    }
    let present = match relay::presence(&addr, std::slice::from_ref(&route.station)) {
        Ok(list) => list.first().copied().unwrap_or(false),
        Err(e) => {
            log::info!("{} : présence au relais impossible ({e})", host.name);
            false
        }
    };
    PRESENCE.lock().unwrap().get_or_insert_with(HashMap::new).insert(route.station, (now, present));
    present
}

/// Ce que « Partager » peut faire avec cet ordinateur (`Info::share`, le texte est celui de link-ui).
fn share_avail(info: &Info) -> ShareAvail {
    match ShareAvailability::of(info) {
        ShareAvailability::Unsupported => ShareAvail::Unsupported,
        ShareAvailability::Disabled => ShareAvail::Disabled,
        ShareAvailability::Available => ShareAvail::Available,
    }
}

/// La Station vue par l'interface : celle d'`Info::station` ; une Station
/// d'avant la 0.5.0 n'en dit rien (sa version est celle d'Admin).
fn station_live(info: &Info) -> StationLive {
    match &info.station {
        Some(s) => StationLive { no_restart: !info.can_restart(), dualsense: info.gamepads.as_ref().and_then(|g| g.dualsense), ..station_live_of(s) },
        None => StationLive { version: info.admin_version.clone().unwrap_or_default(), ..Default::default() },
    }
}

/// La Station du cœur (`StationInfo`) vue par l'interface.
pub fn station_live_of(s: &StationInfo) -> StationLive {
    StationLive {
        version: s.version.clone(),
        supported: true,
        available: s.update.available,
        update_version: s.update.version.clone(),
        installable: s.update.installable,
        requires_setup: s.update.requires_setup,
        installing: s.update.installing,
        restarting: s.restarting,
        no_restart: false,
        dualsense: None,
    }
}

/// L'annonce de la Station hors de chez soi, par le relais (`station_offer::look_away`).
pub fn station_away(host: Host, memory: kybernow_core::station_offer::Memory, app_version: &'static str, tx: Sender<Event>) {
    std::thread::spawn(move || {
        let found = kybernow_core::station_offer::look_away(&super::accounts::admin(&host, true), &memory, app_version, crate::model::now_secs());
        let _ = tx.send(Event::StationAway { id: host.id.clone(), found });
    });
}

/// Mise à jour des Stations : demande à la Station de vérifier ses mises à jour tout de suite
/// (`POST /api/stream/station/check`, `Console::station_check`) ; ce qu'elle annonce ensuite revient en
/// `Event::StationChecked` (`None` : une Station d'avant la 0.11.3, ou pas de réponse : on se fie à son annonce).
pub fn station_check(host: Host, tx: Sender<Event>) {
    std::thread::Builder::new()
        .name("station-check".into())
        .spawn(move || {
            let c = super::accounts::console_of(&host);
            let station = match c.station_check() {
                Ok(s) => s.map(|s| station_live_of(&s)),
                Err(e) => {
                    log::info!("{} : vérification des mises à jour de la Station impossible ({e})", host.name);
                    None
                }
            };
            let _ = tx.send(Event::StationChecked { id: host.id.clone(), station });
        })
        .ok();
}

/// Redémarre ou met à jour la Station (`POST /api/stream/station/restart`,
/// `/update`) ; la réponse revient en `Event::StationReply`. Une mise à jour
/// attend qu'Admin ait téléchargé et vérifié la version (quelques minutes au plus).
pub fn station(host: Host, kind: StationKind, force: bool, away: bool, device_id: String, tx: Sender<Event>) {
    std::thread::Builder::new()
        .name("station".into())
        .spawn(move || {
            let c = if away { super::accounts::admin(&host, true) } else { super::accounts::console_of(&host) };
            let r = match kind {
                StationKind::Restart => c.station_restart(Some(&device_id), force).map(|_| None),
                StationKind::Update => c.station_update(Some(&device_id), force).map(Some),
            };
            let result = r.map_err(|e| {
                log::warn!("station : {} refusé ({e})", if kind == StationKind::Update { "mise à jour" } else { "redémarrage" });
                match e {
                    StationError::InSession { device, .. } => StationRefusal::InSession(device),
                    StationError::TooSoon { .. } => StationRefusal::TooSoon,
                    StationError::RequiresSetup { .. } => StationRefusal::RequiresSetup,
                    StationError::Unsupported => StationRefusal::Unsupported,
                    e if kind == StationKind::Update && e.may_have_started() => StationRefusal::Cut,
                    other => StationRefusal::Other(other.to_string()),
                }
            });
            let _ = tx.send(Event::StationReply { host: host.id.clone(), kind, result });
        })
        .ok();
}

/// Découverte des Stations sur le réseau (annonce Bonjour d'Admin).
pub fn discover(tx: Sender<Event>) {
    // Pour les essais : une app qui ne voit pas le réseau de la maison ne peut rien demander à ses ordinateurs.
    if kybernow_ui::pairing::hidden_network() {
        log::info!("découverte : coupée (KYBERNOW_NO_DISCOVERY)");
        return;
    }
    std::thread::spawn(move || {
        let daemon = match mdns_sd::ServiceDaemon::new() {
            Ok(d) => d,
            Err(e) => {
                log::warn!("découverte : mDNS impossible ({e})");
                return;
            }
        };
        let rx = match daemon.browse(kybernow_core::discovery::SERVICE) {
            Ok(rx) => rx,
            Err(e) => {
                log::warn!("découverte : recherche impossible ({e})");
                return;
            }
        };
        let mut found: HashMap<String, Found> = HashMap::new();
        while let Ok(ev) = rx.recv() {
            match ev {
                // L'annonce lue par le cœur (`discovery::found`) : l'adresse à joindre (IPv4 hors de 169.254/16
                // d'abord, jamais une IPv6 locale au lien), le nom, l'empreinte mise en forme ; `kyber=0` (Admin sans
                // Kyber) n'est pas proposé.
                mdns_sd::ServiceEvent::ServiceResolved(info) => {
                    let addresses: Vec<std::net::IpAddr> = info.get_addresses().iter().copied().collect();
                    let full = info.get_fullname().to_string();
                    let seen = kybernow_core::discovery::found(&full, info.get_port(), &addresses, |k| info.get_property_val_str(k).map(str::to_string));
                    let changed = match seen {
                        Some(f) => {
                            found.insert(full, Found { name: f.name, address: f.host, port: f.port, fingerprint: f.fingerprint });
                            true
                        }
                        None => found.remove(&full).is_some(),
                    };
                    if changed {
                        let _ = tx.send(Event::Found(found.values().cloned().collect()));
                    }
                }
                mdns_sd::ServiceEvent::ServiceRemoved(_, full) => {
                    if found.remove(&full).is_some() {
                        let _ = tx.send(Event::Found(found.values().cloned().collect()));
                    }
                }
                _ => {}
            }
        }
    });
}

/// Premier contact par adresse : l'empreinte du certificat d'Admin.
pub fn probe(address: String, port: u16, tx: Sender<Event>) {
    std::thread::spawn(move || {
        let c = Console::new(&address, port, "", "", None);
        let _ = c.probe();
        let r = c.fingerprint_seen().ok_or_else(|| crate::i18n::tr("Admin ne répond pas à cette adresse", "Admin does not answer at this address").to_string());
        let _ = tx.send(Event::Probed { address, port, fingerprint: r });
    });
}

/// Une Station à qui présenter le code.
#[derive(Clone)]
pub struct Target {
    pub name: String,
    pub address: String,
    pub port: u16,
    pub fingerprint: Option<String>,
}

/// L'ordinateur à garder, avec cet identifiant et l'empreinte de `t`, avant qu'il ait dit ce qu'il est.
fn host_of(t: &Target, user: String, password: String) -> Host {
    Host {
        id: new_id(),
        name: t.name.clone(),
        address: t.address.clone(),
        port: t.port,
        fingerprint: t.fingerprint.clone(),
        user,
        password,
        os: None,
        gpu: None,
        av1: false,
        pyrowave: false,
        mac: None,
        wake: Vec::new(),
        relay: None,
        settings: HostSettings::default(),
        last: None,
        tint: String::new(),
    }
}
/// Ce qu'il dit de lui.
fn describe(host: &mut Host, info: &Info) {
    if !info.hostname.is_empty() {
        host.name = info.hostname.clone();
    }
    host.os = (!info.os.is_empty()).then(|| info.os.clone());
    host.gpu = info.gpu.clone();
    host.av1 = info.av1;
    host.pyrowave = info.pyrowave_offered();
    host.wake = wake_cards(info);
}

/// L'empreinte d'un ordinateur à ajouter sans être devant, sans rien lui envoyer.
pub fn away_probe(address: String, port: u16, tx: Sender<Event>) {
    std::thread::spawn(move || {
        let c = Console::new(&address, port, "", "", None);
        let _ = c.probe();
        let _ = tx.send(Event::AwayProbed { fingerprint: c.fingerprint_seen(), address, port });
    });
}
/// L'identifiant et le mot de passe d'Admin, à l'ordinateur qui a l'empreinte comparée (`t.fingerprint`) et à aucun autre.
pub fn sign_in(attempt: u32, t: Target, user: String, password: String, tx: Sender<Event>) {
    std::thread::spawn(move || {
        let mut host = host_of(&t, user, password);
        let answer = match Console::new(&t.address, t.port, &host.user, &host.password, t.fingerprint.clone()).info() {
            Ok(info) => {
                describe(&mut host, &info);
                SignedIn::Yes(Box::new(host))
            }
            Err(ConsoleError::Http { status: 401, .. }) => SignedIn::Wrong,
            // Une Station d'avant : le compte n'a pas pu se vérifier, on le garde, comme sur Mac.
            Err(ConsoleError::Http { status: 404, .. }) => SignedIn::Yes(Box::new(host)),
            Err(e) => SignedIn::Said(e.to_string()),
        };
        let _ = tx.send(Event::SignedIn { attempt, answer });
    });
}

/// Ce qu'a dit l'ordinateur en refusant la demande elle-même.
fn pair_end(e: ConsoleError) -> PairEnd {
    match e {
        ConsoleError::Http { status: 404, .. } => PairEnd::Old,
        ConsoleError::Http { status: 429, .. } => PairEnd::TooMany,
        ConsoleError::Http { .. } | ConsoleError::CertificateChanged { .. } => PairEnd::Said(e.to_string()),
        _ => PairEnd::Silent,
    }
}

/// Demande l'accès à cette Station et attend la réponse ; s'arrête quand `cancel` passe à vrai. `compared` : la personne
/// a comparé son empreinte (`target.fingerprint`) ; sinon, une Station d'avant la 0.90 la fait comparer d'abord.
pub fn pair(t: Target, compared: bool, device: DeviceInfo, cancel: Arc<AtomicBool>, tx: Sender<Event>) {
    std::thread::spawn(move || {
        let failed = |end: PairEnd| {
            if !cancel.load(Ordering::Relaxed) { let _ = tx.send(Event::PairFailed(end)); }
        };
        let asked = match Console::new(&t.address, t.port, "", "", t.fingerprint.clone()).pair_ask(&device, compared) {
            Ok(PairBegin::Ready(asked)) => asked,
            Ok(PairBegin::Old { fingerprint }) => {
                let _ = tx.send(Event::PairCompare { address: t.address, port: t.port, fingerprint, cancel: cancel.clone() });
                return;
            }
            Err(e) => {
                log::warn!("code : {} refuse la demande ({e})", t.address);
                return failed(pair_end(e));
            }
        };
        let _ = tx.send(Event::PairAsked { address: t.address.clone(), code: asked.code, cancel: cancel.clone() });
        // Toute la suite avec l'ordinateur dont vient le code, et lui seul.
        let fp = Some(asked.fingerprint);
        while !cancel.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_secs(2));
            match Console::new(&t.address, t.port, "", "", fp.clone()).pair_status(&asked.id) {
                Ok(PairStatus::Accepted { username, password }) => {
                    let to = Target { fingerprint: fp.clone(), ..t.clone() };
                    let mut host = host_of(&to, username, password);
                    if let Ok(info) = Console::new(&host.address, host.port, &host.user, &host.password, fp).info() { describe(&mut host, &info) }
                    let _ = tx.send(Event::PairAccepted(host));
                    return;
                }
                Ok(PairStatus::Refused) => return failed(PairEnd::Refused),
                Ok(PairStatus::Expired) => return failed(PairEnd::Expired),
                _ => {}
            }
        }
    });
}

/// Invitations : le code d'invitation que « Rejoindre avec un code » a trouvé (la Station, le chemin, le nom de
/// l'ordinateur), gardé pendant que l'écran « Ajouter {ordinateur} » demande le mot de passe (un seul à la fois).
static INVITE: std::sync::Mutex<Option<invite::InviteCode>> = std::sync::Mutex::new(None);

/// Invitations : garde le code trouvé, pour `invite_redeem`.
pub fn invite_keep(code: invite::InviteCode) {
    *INVITE.lock().unwrap() = Some(code);
}

/// Invitations : l'empreinte d'Admin à comparer, sondée sur le réseau ou exigée par le relais (`InviteCode::check`).
pub fn invite_look(attempt: u32, hosts: Vec<(String, u16, String)>, tx: Sender<Event>) {
    use crate::app::InviteSeen;
    let code = INVITE.lock().unwrap().clone();
    std::thread::spawn(move || {
        let seen = code.map_or(InviteSeen::Silent, |c| {
            let prints: Vec<String> = hosts.iter().map(|h| h.2.clone()).collect();
            let at = hosts.iter().find(|h| h.0.eq_ignore_ascii_case(&c.target.host) && h.1 == c.target.port).map(|h| h.2.as_str());
            match c.check(&prints, at) {
                invite::InviteCheck::Known(f) => InviteSeen::Known(f),
                invite::InviteCheck::Compare(f) => InviteSeen::Compare(f),
                invite::InviteCheck::Wrong => InviteSeen::Wrong,
                invite::InviteCheck::Silent => InviteSeen::Silent,
            }
        });
        let _ = tx.send(Event::InviteLooked { attempt, seen });
    });
}

/// Invitations (docs/invitations.md) : le mot de passe part avec le code gardé (`invite::redeem`, 15 s au plus, par le
/// même chemin que « Rejoindre » : le réseau, ou le relais). L'ordinateur revient comme un ordinateur appairé par code
/// (adresse et port d'Admin, empreinte épinglée, compte propre à cet appareil, relais pour l'ouvrir hors de chez soi) ;
/// sur le réseau, Admin dit aussi son système et de quoi le réveiller, comme après un appairage. Un refus : le texte du
/// cœur (`InviteError::text`), avec le nom de l'ordinateur.
pub fn invite_redeem(attempt: u32, compared: String, password: String, device: DeviceInfo, tx: Sender<Event>) {
    let Some(code) = INVITE.lock().unwrap().clone().map(|c| invite::InviteCode { compared: Some(compared), ..c }) else {
        let _ = tx.send(Event::Invited { attempt, result: Err(invite::InviteError::NoInvite.text(kybernow_core::i18n::current(), "")) });
        return;
    };
    std::thread::Builder::new()
        .name("invite-redeem".into())
        .spawn(move || {
            let lang = kybernow_core::i18n::current();
            let result = match invite::redeem(&code, &password, &device) {
                Ok(i) => {
                    log::info!("invitation : ordinateur ajouté{}", if i.via_relay { " par le relais" } else { "" });
                    Ok(invited_host(&code, i))
                }
                Err(e) => {
                    log::info!("invitation : refusée ({})", e.kind());
                    Err(e.text(lang, &code.computer))
                }
            };
            let _ = tx.send(Event::Invited { attempt, result });
        })
        .ok();
}

/// L'ordinateur d'une invitation, à garder comme un ordinateur appairé par code.
fn invited_host(code: &invite::InviteCode, i: invite::Invited) -> Host {
    let name = if i.hostname.trim().is_empty() { code.computer.clone() } else { i.hostname.clone() };
    let mut host = Host {
        id: new_id(),
        name,
        address: i.address.clone(),
        port: i.port,
        fingerprint: i.fingerprint.clone(),
        user: i.username.clone(),
        password: i.password.clone(),
        os: None,
        gpu: None,
        av1: false,
        pyrowave: false,
        mac: None,
        wake: Vec::new(),
        relay: i.relay.as_ref().map(host_relay),
        settings: HostSettings::default(),
        last: None,
        tint: String::new(),
    };
    // Ajouté sur le réseau : Admin répond aussi à `info` (par le relais, l'accueil le sondera).
    if !i.via_relay {
        let c = Console::new(&host.address, host.port, &host.user, &host.password, host.fingerprint.clone());
        if let Ok(info) = c.info() {
            if !info.hostname.is_empty() {
                host.name = info.hostname.clone();
            }
            host.os = (!info.os.is_empty()).then(|| info.os.clone());
            host.gpu = info.gpu.clone();
            host.av1 = info.av1;
            host.pyrowave = info.pyrowave_offered();
            host.wake = wake_cards(&info);
            if let Some(r) = info.relay.as_ref() {
                host.relay = Some(host_relay(r));
            }
        }
    }
    host
}

/// Au lancement : un « Réveillé par » choisi pendant qu'un ordinateur dormait attend peut-être son retour
/// (docs/reveil.md).
pub fn remember_wake(hosts: &[Host]) {
    for h in hosts {
        kybernow_core::wake::remember(&kybernow_core::wake::targets_from_json(&serde_json::to_string(&h.wake).unwrap_or_default()));
    }
}

/// Réveille un ordinateur (le cœur, docs/reveil.md) : par un autre ordinateur
/// allumé de son réseau, sinon d'ici, vers chaque carte apprise d'Admin et vers
/// la MAC saisie à la main (avec l'adresse de l'ordinateur pour l'envoi direct).
/// La réponse revient en `Event::Woken` : qui a envoyé la demande, ou pourquoi
/// rien n'est parti.
pub fn wake(host: Host, away: Vec<Host>, tx: Sender<Event>) {
    std::thread::Builder::new()
        .name("wake".into())
        .spawn(move || {
            let mut targets: Vec<WakeTarget> = kybernow_core::wake::targets_from_json(&serde_json::to_string(&host.wake).unwrap_or_default());
            if let Some(t) = host.mac.as_deref().and_then(|m| WakeTarget::from_mac(m, Some(&host.address))) {
                targets.push(t);
            }
            let lang = kybernow_core::i18n::current();
            let away: Vec<_> = away.iter().map(|h| super::accounts::admin(h, true)).collect();
            let outcome = kybernow_core::wake::run(&targets, &away.iter().collect::<Vec<_>>());
            let text = outcome.text(lang);
            log::info!("réveil de {} : {text}", host.name);
            let result = if outcome.sent() { Ok((text, outcome.silent(lang, &host.name))) } else { Err(text) };
            let _ = tx.send(Event::Woken { id: host.id.clone(), result });
        })
        .ok();
}

/// Les cartes d'`info`, à garder pour l'ordinateur, au JSON du cœur.
fn wake_cards(info: &Info) -> Vec<WakeCard> {
    serde_json::to_value(&info.wake).and_then(serde_json::from_value).unwrap_or_default()
}

/// Le paquet Flatpak de cette architecture dans chaque version publiée.
#[cfg(target_arch = "x86_64")]
pub const FLATPAK: &str = "KyberNow-Link-Linux-x86_64.flatpak";
#[cfg(not(target_arch = "x86_64"))]
pub const FLATPAK: &str = "KyberNow-Link-Linux-aarch64.flatpak";
/// Le paquet .deb du Raspberry Pi (arm64).
pub const DEB: &str = "KyberNow-Link-RaspberryPi-arm64.deb";

/// Le fichier que cette installation cherche dans une version publiée : le
/// Flatpak dans le bac à sable, le .deb hors de lui sur ARM (Raspberry Pi).
pub fn asset() -> &'static str {
    if super::os::is_os() {
        OS_IMAGE
    } else if !crate::app::flatpak() && cfg!(target_arch = "aarch64") {
        DEB
    } else {
        FLATPAK
    }
}
/// L'image de KyberNow Link OS (mise à jour A/B).
pub const OS_IMAGE: &str = "KyberNow-Link-OS.img.xz";

/// La dernière version trouvée, gardée pour la télécharger.
static AVAILABLE: std::sync::Mutex<Option<kybernow_core::update::Available>> = std::sync::Mutex::new(None);

pub fn remember(a: kybernow_core::update::Available) {
    *AVAILABLE.lock().unwrap() = Some(a);
}

/// KyberNow Link OS : télécharge l'image publiée dans le dossier des mises à
/// jour (partition de données), vérifiée par le cœur (taille, SHA-256 du
/// manifeste signé), avec le manifeste et sa signature : root les vérifie à
/// nouveau avant d'écrire (`kybernow-os-update apply` ne croit pas l'app).
/// Puis la signale prête.
pub fn download_os(tx: Sender<Event>) {
    let Some(a) = AVAILABLE.lock().unwrap().clone() else {
        let _ = tx.send(Event::OsDownloaded(Err(crate::i18n::tr("Aucune version à télécharger", "No version to download").into())));
        return;
    };
    std::thread::Builder::new()
        .name("os-update".into())
        .spawn(move || {
            let dir = super::os::update_dir();
            let _ = std::fs::create_dir_all(&dir);
            let dest = dir.join(&a.file);
            let total = a.size;
            let tx2 = tx.clone();
            let last = std::sync::Mutex::new(std::time::Instant::now());
            let r = kybernow_core::update::download(&a, &dest, move |done| {
                let mut l = last.lock().unwrap();
                if l.elapsed() > std::time::Duration::from_millis(400) {
                    *l = std::time::Instant::now();
                    let _ = tx2.send(Event::OsDownload(done, total));
                }
            });
            let r = r.and_then(|_| os_manifest(&a.url, &dir)).map(|_| dest);
            let _ = tx.send(Event::OsDownloaded(r));
        })
        .ok();
}

/// Le manifeste signé de la version et sa signature, publiés à côté de l'image
/// (même dossier de la release), déposés dans `dir` pour root.
fn os_manifest(image_url: &str, dir: &std::path::Path) -> Result<(), String> {
    use std::io::Read;
    let base = image_url.rsplit_once('/').map(|(b, _)| b).ok_or_else(|| format!("adresse inattendue : {image_url}"))?;
    for (name, limit) in [(OS_MANIFEST, 256u64 << 10), (OS_SIGNATURE, 16 << 10)] {
        let url = format!("{base}/{name}");
        let resp = ureq::get(&url).call().map_err(|e| format!("{name} : {e}"))?;
        let mut buf = Vec::new();
        resp.into_reader().take(limit).read_to_end(&mut buf).map_err(|e| format!("{name} : {e}"))?;
        std::fs::write(dir.join(name), &buf).map_err(|e| format!("{} : {e}", dir.join(name).display()))?;
    }
    Ok(())
}

/// Les noms du manifeste signé d'une version (ceux du cœur et de la Station).
const OS_MANIFEST: &str = "kybernow-release.json";
const OS_SIGNATURE: &str = "kybernow-release.json.minisig";

/// La dernière version du canal qui publie le paquet de cette installation,
/// plus récente que celle-ci et vérifiée par le manifeste signé (le cœur,
/// comme sur Android et webOS). Un Flatpak ou un .deb installé depuis un
/// fichier ne se met pas à jour seul : l'app le signale.
pub fn check_update(beta: bool, tx: Sender<Event>) {
    std::thread::Builder::new()
        .name("update".into())
        .spawn(move || {
            let channel = if beta { kybernow_core::update::Channel::Beta } else { kybernow_core::update::Channel::Stable };
            let r = kybernow_core::update::check(env!("CARGO_PKG_VERSION"), channel, &[asset()]);
            let _ = tx.send(Event::Update(r));
        })
        .ok();
}

/// La demande d'un invité venu par le relais, en attente de l'accord de l'hôte : de quoi la retirer (« Annuler »).
struct JoinWait {
    attempt: u32,
    pending: PendingJoin,
    cancel: Arc<AtomicBool>,
}

/// L'attente en cours (une seule : « Rejoindre » est un écran).
static JOIN_WAIT: std::sync::Mutex<Option<JoinWait>> = std::sync::Mutex::new(None);

/// KyberNow Share, invité : les relais (le relais public, `share.kybernow.app`, que le cœur interroge toujours, et
/// ceux des ordinateurs de l'appareil, `relays`) disent à quelle Station est ce code, et il ne part qu'à elle : sur le
/// réseau (`targets`), sinon par le relais (`share::join_anywhere`). Sans réponse d'un relais, ou avec
/// `KYBERNOW_RELAY=off` : aux seuls ordinateurs déjà ajoutés. Le format de son image est vérifié avec ce que cet appareil décode. Hors de chez soi l'hôte accepte
/// chaque invité : `Event::SharePending` dit que la demande attend, puis la réponse (l'invité entre, « L'hôte a
/// refusé. », « L'hôte n'a pas répondu. ») revient avec le numéro de la recherche. Une recherche abandonnée n'ouvre
/// rien et retire sa demande.
///
/// Un lien de partage (`link`) : le code part à sa seule Station, puis à son relais (`share::join_link`).
pub fn share_join(targets: Vec<JoinTarget>, relays: Vec<RelayAddr>, link: Option<share::JoinLink>, request: JoinRequest, caps: Capabilities, attempt: u32, tx: Sender<Event>) {
    std::thread::Builder::new()
        .name("share-join".into())
        .spawn(move || match join(&targets, &relays, link.as_ref(), &request, caps) {
            Ok(Joining::Joined(found)) => {
                let _ = tx.send(Event::ShareJoined { attempt, result: Ok(found) });
            }
            Ok(Joining::Pending(pending)) => share_wait(pending, caps, attempt, &tx),
            Err(e) => {
                let _ = tx.send(Event::ShareJoined { attempt, result: Err(e) });
            }
        })
        .ok();
}

/// Le code d'un partage à sa Station (`share::join_anywhere`, qui ajoute lui-même le relais public), ou à celle du
/// lien ; `KYBERNOW_RELAY=off` : jamais par un relais.
fn join(targets: &[JoinTarget], relays: &[RelayAddr], link: Option<&share::JoinLink>, request: &JoinRequest, caps: Capabilities) -> Result<Joining, share::ShareError> {
    match link {
        Some(l) if RelayMode::current() == RelayMode::Off => share::join_checked(&[l.target()], request, caps).map(Joining::Joined),
        Some(l) => share::join_link(l, request, Some(caps)),
        None => share::join_anywhere(targets, relays, request, Some(caps)),
    }
}

/// L'attente de l'accord de l'hôte : `share::wait` tient son appel 25 s, on le rappelle tant que l'hôte n'a pas répondu
/// et que la demande n'est pas annulée.
fn share_wait(pending: PendingJoin, caps: Capabilities, attempt: u32, tx: &Sender<Event>) {
    let cancel = Arc::new(AtomicBool::new(false));
    *JOIN_WAIT.lock().unwrap() = Some(JoinWait { attempt, pending: pending.clone(), cancel: cancel.clone() });
    let _ = tx.send(Event::SharePending { attempt });
    let result = loop {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        match share::wait(&pending, Some(caps)) {
            Ok(None) => continue,
            Ok(Some(found)) => break Ok(found),
            Err(e) => break Err(e),
        }
    };
    {
        let mut wait = JOIN_WAIT.lock().unwrap();
        if wait.as_ref().is_some_and(|w| w.attempt == attempt) {
            *wait = None;
        }
    }
    // Annulée entre-temps : l'invité qui vient d'entrer repart (la boucle principale le fait pour une recherche abandonnée).
    let _ = tx.send(Event::ShareJoined { attempt, result });
}

/// Regarder (droit « Regarder » d'un compte) : l'invité spectateur entre dans le partage de l'ordinateur `host` de
/// l'accueil (`share::watch_account` : sur le réseau d'abord quand la découverte l'y voit, sinon par le relais du compte ;
/// la Station ouvre un partage pour lui s'il n'y en a pas). Le format de son image est vérifié avec ce que cet appareil
/// décode ; la réponse revient avec l'ordinateur.
pub fn share_watch(host: String, access: Arc<kybernow_core::account::StationAccess>, lan: Option<ShareTarget>, route: Option<RelayRoute>, request: share::WatchRequest, caps: Capabilities, tx: Sender<Event>) {
    std::thread::Builder::new()
        .name("share-watch".into())
        .spawn(move || {
            let result = share::watch_account(access, lan, route, &request, Some(caps));
            if let Err(e) = &result {
                log::info!("regarder : refusé ({})", e.kind());
            }
            let _ = tx.send(Event::ShareWatched { host, result });
        })
        .ok();
}

/// « Annuler » (ou retour) pendant l'attente de l'accord de l'hôte : la demande est retirée chez l'hôte, l'attente s'arrête.
pub fn share_cancel() {
    let Some(w) = JOIN_WAIT.lock().unwrap().take() else { return };
    w.cancel.store(true, Ordering::Relaxed);
    std::thread::Builder::new().name("share-cancel".into()).spawn(move || share::cancel(&w.pending)).ok();
}

/// L'invité repart avant d'avoir ouvert sa session (recherche abandonnée, plus de place pour une session de plus) :
/// la Station le sait, il ne reste pas dans la liste de l'hôte.
pub fn share_leave(found: share::Found) {
    std::thread::Builder::new().name("share-leave".into()).spawn(move || share::leave(&found)).ok();
}

/// KyberNow Share, hôte : une demande à Admin avec le compte de l'appareil en session (« Partager »,
/// « Nouveau code », un rôle, « Retirer », « Arrêter le partage »), puis le partage tel qu'il est maintenant.
pub fn share_host(session: SessionId, host: Host, op: ShareOp, tx: Sender<Event>) {
    std::thread::Builder::new()
        .name("share-host".into())
        .spawn(move || {
            let c = super::accounts::console_of(&host);
            let result = share_run(&c, &op);
            if let Err(e) = &result {
                log::warn!("partage : {e}");
            }
            let _ = tx.send(Event::ShareHost { session, result });
        })
        .ok();
}

fn share_run(c: &Console, op: &ShareOp) -> Result<Option<ShareView>, String> {
    let lang = kybernow_core::i18n::current();
    let text = |e: kybernow_core::console::ConsoleError| e.text(lang);
    match op {
        ShareOp::Open => {
            c.share_open().map_err(text)?;
        }
        ShareOp::NewCode => {
            c.share_code().map_err(text)?;
        }
        ShareOp::Role(id, role) => c.share_guest(id, super::session::core_role(*role)).map_err(text)?,
        ShareOp::Kick(id) => c.share_kick(id).map_err(text)?,
        ShareOp::Accept(id) => {
            c.share_accept(id).map_err(text)?;
        }
        ShareOp::Refuse(id) => {
            c.share_refuse(id).map_err(text)?;
        }
        ShareOp::Close => {
            c.share_close().map_err(text)?;
            return Ok(None);
        }
        // La réponse est le partage à jour.
        ShareOp::Speak(on) => return Ok(super::session::share_view(&c.share_speak(*on).map_err(text)?)),
    }
    Ok(super::session::share_view(&c.share_state().map_err(text)?))
}

// MARK: - Prêt de l'ordinateur (docs/pret.md, cœur : `kybernow_core::lend`)

/// L'emprunt en attente de l'accord de l'hôte : de quoi le retirer (« Annuler »).
struct BorrowWait {
    source: BorrowSource,
    pending: lend::PendingBorrow,
    cancel: Arc<AtomicBool>,
}

/// L'attente en cours (une seule : l'emprunt part d'un écran à la fois).
static BORROW_WAIT: std::sync::Mutex<Option<BorrowWait>> = std::sync::Mutex::new(None);

/// Le dernier emprunt demandé (la Station, le chemin, la demande) : « Revenir » le refait tel quel.
type LastBorrow = (ShareTarget, Option<RelayRoute>, lend::BorrowRequest);
static LAST_BORROW: std::sync::Mutex<Option<LastBorrow>> = std::sync::Mutex::new(None);

/// La demande d'emprunt de cet appareil : le prénom, l'identifiant de l'appareil, `linux`, l'écran (la Station fait
/// l'écran virtuel à sa taille) et les formats que l'appareil décode.
/// `hdr` : le HDR voulu pour l'écran de l'appareil (écran HDR, puce allumée) et ses valeurs ; l'écran virtuel de l'ami
/// est préparé en HDR comme celui d'un hôte.
pub fn borrow_request(credentials: lend::LendCredentials, name: String, device: String, screen: (u32, u32, u32), av1: bool, hdr: Option<kybernow_core::profile::HdrLuminance>) -> lend::BorrowRequest {
    let mut codecs = vec!["hevc".to_string(), "h264".to_string()];
    if av1 {
        codecs.push("av1".into());
    }
    let screen = lend::BorrowScreen::from(Mode { width: screen.0, height: screen.1, refresh: screen.2 }).with_hdr(hdr.is_some(), hdr);
    lend::BorrowRequest { credentials, name, device, app: "linux".into(), screen, codecs, title: None }
}

/// Emprunter (`lend::borrow`, 30 s au plus) : le prêt démarre (`Event::Borrowed`), ou l'hôte doit accepter
/// (`Event::BorrowPending` « En attente de {hôte}… », puis `lend::wait` rappelé tant qu'il n'a pas répondu). Le texte d'un
/// refus est celui du cœur, avec le prénom de l'hôte quand on le connaît.
pub fn borrow(source: BorrowSource, target: ShareTarget, route: Option<RelayRoute>, request: lend::BorrowRequest, tx: Sender<Event>) {
    *LAST_BORROW.lock().unwrap() = Some((target.clone(), route.clone(), request.clone()));
    std::thread::Builder::new()
        .name("lend-borrow".into())
        .spawn(move || {
            let lang = kybernow_core::i18n::current();
            match lend::borrow(&target, route.as_ref(), &request) {
                Ok(lend::Borrowing::Ready(loan)) => {
                    let _ = tx.send(Event::Borrowed { source, result: Ok(Box::new(loan)) });
                }
                Ok(lend::Borrowing::Pending(pending)) => borrow_wait(source, pending, &tx),
                Err(e) => {
                    log::info!("prêt : emprunt refusé ({})", e.kind());
                    let _ = tx.send(Event::Borrowed { source, result: Err(e.text(lang, "")) });
                }
            }
        })
        .ok();
}

/// L'attente de l'accord de l'hôte : `lend::wait` tient son appel 30 s, rappelé tant que l'hôte n'a pas répondu et que
/// la demande n'est pas annulée.
fn borrow_wait(source: BorrowSource, pending: lend::PendingBorrow, tx: &Sender<Event>) {
    let cancel = Arc::new(AtomicBool::new(false));
    *BORROW_WAIT.lock().unwrap() = Some(BorrowWait { source: source.clone(), pending: pending.clone(), cancel: cancel.clone() });
    let _ = tx.send(Event::BorrowPending { source: source.clone(), host: pending.host.clone() });
    let lang = kybernow_core::i18n::current();
    let result = loop {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        match lend::wait(&pending) {
            Ok(None) => continue,
            Ok(Some(loan)) => break Ok(Box::new(loan)),
            Err(e) => break Err(e.text(lang, &pending.host)),
        }
    };
    {
        let mut wait = BORROW_WAIT.lock().unwrap();
        if wait.as_ref().is_some_and(|w| w.source == source) {
            *wait = None;
        }
    }
    let _ = tx.send(Event::Borrowed { source, result });
}

/// « Annuler » (ou retour) pendant l'attente de l'accord de l'hôte : la demande est retirée, l'attente s'arrête.
pub fn borrow_cancel() {
    let Some(w) = BORROW_WAIT.lock().unwrap().take() else { return };
    w.cancel.store(true, Ordering::Relaxed);
    std::thread::Builder::new().name("lend-cancel".into()).spawn(move || lend::cancel(&w.pending)).ok();
}

/// « Revenir » : le dernier emprunt, refait (15 min après une fin sans le prêt, la Station le reconnaît).
pub fn come_back(source: BorrowSource, tx: Sender<Event>) {
    let last = LAST_BORROW.lock().unwrap().clone();
    match last {
        Some((target, route, request)) => borrow(source, target, route, request, tx),
        None => {
            let _ = tx.send(Event::Borrowed { source, result: Err(lend::LendError::NoCode.text(kybernow_core::i18n::current(), "")) });
        }
    }
}

/// Un emprunt accordé qui n'ouvre rien (l'écran a changé, plus de place pour une session de plus) : l'ordinateur est
/// rendu tout de suite, l'hôte le retrouve.
pub fn borrow_leave(loan: lend::Loan) {
    std::thread::Builder::new()
        .name("lend-leave".into())
        .spawn(move || {
            if let Err(e) = lend::leave(&loan) {
                log::warn!("prêt : ordinateur pas rendu ({})", e.kind());
            }
        })
        .ok();
}

/// Le chemin par le relais d'un ordinateur emprunté (son lien d'invitation) : le relais, l'identifiant de la Station
/// et l'empreinte d'Admin épinglée ; `None` sans l'un d'eux, ou avec `KYBERNOW_RELAY=off`. Le cœur essaie le réseau
/// d'abord (1,5 s), puis le relais.
pub fn borrowed_route(relay: Option<&str>, sid: Option<&str>, fingerprint: Option<&str>) -> Option<RelayRoute> {
    if RelayMode::current() == RelayMode::Off {
        return None;
    }
    let route = RelayRoute { server: relay?.to_string(), station: sid?.to_string(), admin_fp: fingerprint?.to_string() };
    route.relay_addr().ok().map(|_| route)
}

/// L'état de l'ordinateur d'un ami, pour l'interface (`lend::status`).
pub fn lend_live(s: &lend::LendStatus) -> LendLive {
    let state = match s.state {
        lend::LendAvailability::Free => LendState::Free,
        lend::LendAvailability::Busy => LendState::Busy,
        lend::LendAvailability::Lent if s.mine => LendState::Mine,
        lend::LendAvailability::Lent => LendState::Lent,
        lend::LendAvailability::Locked => LendState::Locked,
        lend::LendAvailability::Off => LendState::Off,
    };
    let slot = s.slot.as_ref().and_then(|sl| sl.next.map(|p| LendSlotUi { now: sl.now, start: p.start, end: p.end }));
    LendLive { state: Some(state), slot }
}

/// La console de l'ordinateur d'un ami refuse ce mot de passe.
fn refused(e: &lend::LendError) -> bool {
    matches!(e, lend::LendError::BadCredentials)
}

/// Un emprunt coupé : le prêt tient-il encore ? Une réponse manquée ne dit rien.
pub fn loan_check(session: SessionId, b: Borrowed, password: String, tx: Sender<Event>) {
    std::thread::Builder::new()
        .name("lend-still".into())
        .spawn(move || {
            let target = ShareTarget { host: b.address.clone(), port: b.port, fingerprint: b.fingerprint.clone() };
            let route = borrowed_route(b.relay.as_deref(), b.sid.as_deref(), b.fingerprint.as_deref());
            let _ = match lend::status(&target, route.as_ref(), &b.login, &password) {
                Ok(s) if !s.mine => tx.send(Event::LoanOver(session)),
                Err(e) if refused(&e) => tx.send(Event::LendStatus { id: b.id.clone(), live: LendLive::default(), refused: Some(password) }),
                _ => Ok(()),
            };
        })
        .ok();
}

/// Sonde l'ordinateur d'un ami (la carte « Ordinateur de {hôte} ») : son état et son créneau ; « Hors ligne » quand sa
/// Station ne répond pas. Un compte refusé (mot de passe changé) : l'état reste inconnu, « Emprunter » dira pourquoi.
pub fn lend_poll(b: Borrowed, password: String, tx: Sender<Event>) {
    std::thread::Builder::new()
        .name("lend-status".into())
        .spawn(move || {
            let target = ShareTarget { host: b.address.clone(), port: b.port, fingerprint: b.fingerprint.clone() };
            let route = borrowed_route(b.relay.as_deref(), b.sid.as_deref(), b.fingerprint.as_deref());
            let mut no = false;
            let live = match lend::status(&target, route.as_ref(), &b.login, &password) {
                Ok(s) => lend_live(&s),
                Err(lend::LendError::Other(ConsoleError::Network(_))) => LendLive { state: Some(LendState::Offline), slot: None },
                Err(e) => {
                    log::info!("prêt : état de {} inconnu ({})", b.computer, e.kind());
                    no = refused(&e);
                    LendLive::default()
                }
            };
            let _ = tx.send(Event::LendStatus { id: b.id.clone(), live, refused: no.then_some(password) });
        })
        .ok();
}

/// L'empreinte de la Station d'un ami, sans rien lui envoyer.
pub fn friend_probe(address: String, port: u16, tx: Sender<Event>) {
    std::thread::spawn(move || {
        let c = Console::new(&address, port, "", "", None);
        let _ = c.probe();
        let _ = tx.send(Event::FriendProbed { fingerprint: c.fingerprint_seen(), address, port });
    });
}

/// « Avec un compte d'ami » : l'identifiant et le mot de passe présentés à la Station (`lend::status`), qui dit le prénom
/// de l'hôte, le nom de l'ordinateur et son état ; l'ordinateur emprunté est alors prêt à garder. Un lien d'invitation
/// donne aussi le relais de la Station (`relay`, `sid`), gardé avec l'ordinateur.
#[allow(clippy::too_many_arguments)]
pub fn friend_add(address: String, port: u16, fingerprint: String, relay: Option<String>, sid: Option<String>, login: String, password: String, remember: bool, editing: Option<String>, tx: Sender<Event>) {
    std::thread::Builder::new()
        .name("lend-friend".into())
        .spawn(move || {
            let lang = kybernow_core::i18n::current();
            let fingerprint = Some(fingerprint);
            let target = ShareTarget { host: address.clone(), port, fingerprint: fingerprint.clone() };
            let route = borrowed_route(relay.as_deref(), sid.as_deref(), fingerprint.as_deref());
            let result = lend::status(&target, route.as_ref(), &login, &password).map_err(|e| e.text(lang, "")).map(|s| {
                let b = Borrowed {
                    id: editing.clone().unwrap_or_else(|| format!("lend:{}", new_id())),
                    host: s.host.clone(),
                    computer: s.computer.clone(),
                    address: address.clone(),
                    port,
                    fingerprint: fingerprint.clone(),
                    relay: relay.clone(),
                    sid: sid.clone(),
                    mic: false,
                    login: login.clone(),
                    password: if remember { password.clone() } else { String::new() },
                    remember,
                    // `put_borrowed` garde le choix d'un ordinateur déjà emprunté.
                    hdr_off: false,
                    pen_mouse: false,
                };
                Box::new((b, lend_live(&s), password.clone()))
            });
            let _ = tx.send(Event::FriendAdded(result));
        })
        .ok();
}

/// Le prêt d'un ordinateur qui vient de se réveiller, relu avant d'y ouvrir un titre. Une Station sans prêt répond par un
/// refus : il n'est donc pas prêté.
pub fn reread(host: Host, away: bool, tx: Sender<Event>) {
    std::thread::spawn(move || {
        let c = if away { super::accounts::admin(&host, true) } else { super::accounts::console_of(&host) };
        let lent = match c.lend_state() {
            Ok(v) => Ok(Some(lend_view(&v))),
            Err(ConsoleError::Invalid(_)) => Ok(None),
            Err(ConsoleError::Http { status, .. }) if !(502..=504).contains(&status) => Ok(None),
            Err(e) => {
                log::info!("{} : pas relu avant d'ouvrir un titre ({e})", host.name);
                Err(())
            }
        };
        let _ = tx.send(Event::Reread { id: host.id, lent });
    });
}

/// La vue du prêt pour l'interface (`LendView` du cœur).
pub fn lend_view(v: &lend::LendView) -> LendHostView {
    use crate::app::{LendCodeUi, LendHostState, LendNoticeKind, LendRequestUi};
    let steam = |s: lend::LendSteam| if s == lend::LendSteam::Host { LendSteam::Host } else { LendSteam::Friend };
    LendHostView {
        enabled: v.enabled,
        proposed: Some(v.proposed_duration.0),
        told_at: None,
        state: match v.state {
            lend::LendHostState::Free => LendHostState::Free,
            lend::LendHostState::Preparing => LendHostState::Preparing,
            lend::LendHostState::Lent => LendHostState::Lent,
            lend::LendHostState::Ending => LendHostState::Ending,
        },
        borrower: v.borrower.as_ref().map(|b| (b.name.clone(), b.until)),
        notice: v.notice.map(|n| {
            let kind = match n.reason {
                lend::LendNoticeReason::TakenBack => LendNoticeKind::TakenBack,
                lend::LendNoticeReason::TimeUp => LendNoticeKind::TimeUp,
                lend::LendNoticeReason::SlotEnd => LendNoticeKind::SlotEnd,
                lend::LendNoticeReason::SlotStart => LendNoticeKind::SlotStart,
            };
            (kind, n.at)
        }),
        requests: v.requests.iter().map(|r| LendRequestUi { id: r.id.clone(), name: r.name.clone(), app: r.app.clone(), via_relay: r.via == share::ShareVia::Relay, steam: steam(r.steam), slot: r.slot }).collect(),
        // Le relais du code comme celui du partage ; le moment de sa préparation est posé par l'app
        // (`LendHostView::keep_relay_since`).
        code: v.code.as_ref().map(|c| LendCodeUi { code: c.code.clone(), link: c.link.clone(), web: c.web.clone(), duration: c.duration, steam: steam(c.steam), relay: super::session::relay_of(c.relay), relay_since: None }),
    }
}

/// Le prêt de l'ordinateur, côté hôte : une demande à Admin avec le compte de l'appareil (« Créer un code », « Annuler
/// le code », « Accepter », « Refuser », « Reprendre l'ordinateur »), puis la vue du prêt telle qu'elle est.
fn lend_run(host: &Host, op: &LendOp) -> Result<LendHostView, String> {
    let lang = kybernow_core::i18n::current();
    let c = super::accounts::console_of(&host);
    let core_steam = |s: LendSteam| if s == LendSteam::Host { lend::LendSteam::Host } else { lend::LendSteam::Friend };
    let view = match op {
        LendOp::Code(duration, steam) => c.lend_code(*duration, core_steam(*steam)),
        LendOp::CancelCode => c.lend_cancel_code(),
        LendOp::Answer(id, accept, steam) => c.lend_answer(id, *accept, core_steam(*steam)),
        LendOp::TakeBack(now) => c.lend_take_back(*now),
    };
    view.map(|v| lend_view(&v)).map_err(|e| {
        log::warn!("prêt : {}", e.text(kybernow_core::i18n::Lang::Fr));
        e.text(lang)
    })
}

/// En session : la demande du prêt, puis `Event::LendHost`.
pub fn lend_host(session: SessionId, host: Host, op: LendOp, tx: Sender<Event>) {
    std::thread::Builder::new()
        .name("lend-host".into())
        .spawn(move || {
            let result = lend_run(&host, &op);
            let _ = tx.send(Event::LendHost { session, result });
        })
        .ok();
}

/// Enregistrement de la session, hôte : lancer ou arrêter (`Console::recording`, 15 s au plus), puis
/// `Event::RecordingReply` (l'état, ou l'avis bref du refus).
pub fn recording(session: SessionId, host: Host, device_id: String, record: bool, tx: Sender<Event>) {
    std::thread::Builder::new()
        .name("recording".into())
        .spawn(move || {
            let c = super::accounts::console_of(&host);
            let result = c.recording(&device_id, record).map(|s| Some(super::session::recording_ui(&s, None))).map_err(|e| {
                log::warn!("enregistrement : {}", e.text(kybernow_core::i18n::Lang::Fr));
                e.text(kybernow_core::i18n::current())
            });
            let _ = tx.send(Event::RecordingReply { session, result });
        })
        .ok();
}

/// Sur l'accueil (« Reprendre l'ordinateur ») : la demande, puis `Event::LendHome`.
pub fn lend_home(host: Host, op: LendOp, tx: Sender<Event>) {
    std::thread::Builder::new()
        .name("lend-home".into())
        .spawn(move || {
            let result = lend_run(&host, &op);
            let _ = tx.send(Event::LendHome { host: host.id.clone(), result });
        })
        .ok();
}

/// La vue du prêt, relue hors session (le lien d'un code neuf se prépare). `asked` : `App::lend_asked` à cet instant.
pub fn lend_look(host: Host, asked: u32, tx: Sender<Event>) {
    lend_ask(host, asked, None, tx)
}

/// La session de l'hôte a fini : l'ordinateur est-il prêté (`crystal_lend::lent_after`) ?
pub fn lend_after(host: Host, asked: u32, expected: bool, tx: Sender<Event>) {
    lend_ask(host, asked, Some(expected), tx)
}

fn lend_ask(host: Host, asked: u32, after: Option<bool>, tx: Sender<Event>) {
    std::thread::Builder::new()
        .name("lend-look".into())
        .spawn(move || {
            let c = super::accounts::console_of(&host);
            let view = crate::crystal_lend::lent_after(after == Some(true), std::time::Duration::from_millis(400), || c.lend_state().ok().map(|v| lend_view(&v)));
            if let Some(view) = view {
                let _ = tx.send(Event::LendSeen { host: host.id.clone(), asked, view });
            }
        })
        .ok();
}
