//! Les réglages dans les écrans de la 0.90 : « Votre ordinateur » (ceux de l'app, puis ceux que la Station donne,
//! [`kybernow_ui::computer_page`]) et « Réglages de l'app ». Ce que l'écran demande ([`Change`]) redevient les mêmes réglages
//! et les mêmes actions qu'avant (façade de Linux : `apps/linux/src/crystal_settings.rs`, `crystal_app.rs`). Pendant une
//! session, l'ancien dessin (`ui/settings.rs`). Le test Auto et les manettes en grand : `crystal_pads`.

use std::time::Instant;

use kybernow_ui::appli::{Change, Mode, Order, Page, Ui, Value};
use kybernow_ui::computer_page::{self as station_page, Here, lasted, part, wakers};
use kybernow_ui::textes::{tx, txv};
use kybernow_ui::vues::reglages::{Account, AppSettings, Choice, Codec, ComputerSettings, Control, Image, Last, Net, Path, Picture, Preview, Rising, Row, Scope, Section, Update, Wake};
use kybernow_ui::vues::reglages_tele::Log;

use crate::app::{self, Action, App, HdrUi, NetKind, Online, Screen, Setting, StationKnown, StationLive, StationOp, StationPhase, Target, UpdateState};
use crate::computer::{Ask, Desk, Reply};
use crate::crystal::picture_name;
use crate::crystal_session::{PROFILES, av1_refused, changes, channels, max_mbps, pick_profile, profile_index};
use crate::i18n::{decimal, tr};
use crate::log_send::{LogFail, LogStep};
use crate::model::{Host, HostSettings, Profile};

/// Ce que l'écran et l'app avaient en commun au dernier passage.
#[derive(Debug, Default)]
pub struct Seen {
    /// La page ouverte : l'ordinateur (`None` : l'app).
    page: Option<Option<String>>,
}

const CODECS: [&str; 4] = ["auto", "hevc", "h264", "av1"];
const HEIGHTS: [u32; 5] = [0, 2160, 1440, 1080, 720];
const RATES: [u32; 4] = [0, 30, 60, 120];
const AUDIO: [&str; 5] = ["auto", "stereo", "dolby", "surround", "computer"];
const LANGUAGES: [&str; 3] = ["auto", "fr", "en"];

/// Une page de réglages a l'écran. Le test Auto et l'envoi du journal ouverts d'elle s'y montrent. Une console PlayStation a
/// les siens, une session garde l'ancien dessin.
pub fn open(app: &App) -> bool {
    let here = match app.screen {
        Screen::Settings => true,
        Screen::AutoTest => app.auto.as_ref().is_some_and(|a| a.from == Screen::Settings),
        Screen::LogSend => app.back_to == Screen::Settings,
        Screen::Gamepads => app.back_to == Screen::Settings,
        _ => false,
    };
    here && app.session.is_none() && (app.settings_global || app.selected().is_some())
}

fn at<T: PartialEq>(l: &[T], v: &T) -> usize {
    l.iter().position(|x| x == v).unwrap_or(0)
}

// MARK: L'image

/// La règle des profils (`profile::pixel_rate_scale` du cœur, recopiée : l'interface se compile sans lui).
fn scale((w, h, hz): (u32, u32, u32)) -> f64 {
    (w as f64 * h as f64 * hz.max(1) as f64 / (3840.0 * 2160.0 * 60.0)).max(1e-9).powf(0.75).clamp(0.4, 3.0)
}

/// Le débit qu'un profil demande en 4:2:0 (`StreamSettings::for_profile` du cœur, pour un téléviseur qui décode le HEVC).
pub fn profile_mbps(p: Profile, mode: (u32, u32, u32)) -> u32 {
    let base = match p { Profile::Jeu => 60, Profile::Bureau => 90 + 30, _ => 300 + 100 };
    ((base as f64 * scale(mode)).round() as u32).clamp(5, 4294)
}

/// De quoi calculer l'image d'un réglage, pour la page comme pour l'aperçu.
#[derive(Clone)]
struct Eye {
    settings: HostSettings,
    /// L'ordinateur et la télé savent l'AV1.
    av1: bool,
    hdr: Option<HdrUi>,
    mode: (u32, u32, u32),
    panel: (u32, u32),
    refresh: u32,
    /// Le plafond du réseau de ce téléviseur.
    cap: u32,
}

impl Eye {
    fn of(app: &App, h: &Host) -> Eye {
        Eye { settings: h.settings.clone(), av1: app.tv.av1 && h.av1, hdr: app.hdr_ui(h), mode: app.session_mode(h), panel: app.tv.panel, refresh: app.tv.refresh.max(60), cap: app.net.cap_mbps() }
    }
    fn image(&self, st: &HostSettings) -> Image {
        // Comme `App::codec_for`.
        let auto = (st.profile == Profile::Auto && st.codec == "auto").then(|| st.auto_brief()).flatten();
        let codec = match auto.as_ref().map_or(st.codec.as_str(), |b| b.codec.as_str()) {
            "h264" => Codec::H264,
            "av1" if self.av1 && self.mode.2 <= 60 => Codec::Av1,
            _ => Codec::Hevc,
        };
        let lit = st.hdr && codec != Codec::H264 && self.hdr.is_some_and(|u| u.available() || u.reason == Some(app::HdrReason::Format));
        let tested = (st.profile == Profile::Auto).then(|| st.auto.as_ref()?.get("mode_mbps").or(st.auto.as_ref()?.get("mbps"))?.as_u64()).flatten();
        let auto = tested.map_or_else(|| profile_mbps(st.profile, self.mode), |m| m as u32).min(self.cap).min(st.encoder_max.unwrap_or(u32::MAX));
        let (width, height, fps) = self.mode;
        Image { codec, mbps: if st.mbps > 0 { st.mbps.min(self.cap) } else { auto }, auto_mbps: auto, colours: if lit { 2 } else { 0 }, transport: st.reliable_transport() as usize, width, height, fps, window: false }
    }
    /// Ce que ce profil choisirait ; `None` : Auto, pas encore testé.
    fn profile(&self, p: Profile) -> Option<Choice> {
        let mut st = self.settings.clone();
        if p == Profile::Auto && st.auto_brief().is_none() { return None }
        st.apply(p);
        let i = self.image(&st);
        Some(Choice { codec: i.codec, mbps: i.auto_mbps, colours: i.colours, transport: i.transport })
    }
}

fn picture(app: &App, h: &Host, eye: &Eye) -> Picture {
    let st = &h.settings;
    let relay = app.station_via_relay(&h.id);
    let measured = st.auto.as_ref().and_then(|a| Some((a.pointer("/measures/bandwidth/mbps")?.as_f64()?.round() as u32, kybernow_ui::time::date_label(a.get("at")?.as_u64()?))));
    let network = if relay { Some("relay") } else { app.net.name.as_deref() };
    Picture {
        profile: profile_index(st.profile),
        changed: changes(h),
        profiles: PROFILES.map(|p| eye.profile(p)),
        now: eye.image(st),
        codec_by_hand: st.codec != "auto",
        mbps_by_hand: st.mbps > 0,
        net: if relay { Net::Relay } else if app.net.kind == NetKind::Ethernet { Net::Cable } else { Net::Wifi },
        limit: measured.filter(|_| st.auto_brief().is_some_and(|b| b.same_network(network))),
        screen: (app.tv.panel.0, app.tv.panel.1, app.tv.refresh),
        custom: (eye.mode.0, eye.mode.1),
        pyrowave: false,
        sample: app.images.contains_key(&h.id).then(|| picture_name(&h.id)),
    }
}

/// L'image qu'un choix donnerait : la télé la montre avant de valider.
fn preview(eye: &Eye, heights: Vec<u32>) -> Preview {
    let eye = eye.clone();
    Preview(Some(std::rc::Rc::new(move |_, key, i| {
        let mut e = eye.clone();
        let mut st = e.settings.clone();
        match key {
            "profil" => st.apply(PROFILES[i.min(3)]),
            "codec" => st.codec = CODECS[i.min(3)].into(),
            "debit" => st.mbps = i as u32,
            "hdr" => st.hdr = i == 1,
            "transport" => st.set_transport(if i == 1 { "reliable" } else { "fast" }),
            "hauteur" => {
                let (w, h) = e.panel;
                let to = heights.get(i).copied().filter(|h| *h > 0).unwrap_or(h);
                (e.mode.0, e.mode.1) = ((to as u64 * w as u64 / h.max(1) as u64) as u32 & !1, to);
            }
            "hz" => e.mode.2 = if i == 0 { e.refresh } else { RATES[i.min(3)] },
            _ => {}
        }
        e.image(&st)
    })))
}

/// Les définitions de ce téléviseur ; la première est la sienne. Une autre, choisie ailleurs, se montre aussi.
fn heights(app: &App) -> Vec<u32> {
    let l: Vec<u32> = HEIGHTS.into_iter().filter(|h| *h <= app.tv.panel.1.max(1080)).collect();
    let chosen = app.selected().map_or(0, |h| h.settings.resolution);
    kybernow_ui::definitions::choices(&l, app.tv.panel, (0, chosen)).0.into_iter().map(|s| s.1).collect()
}

fn image_rows(app: &App, h: &Host, p: &Picture) -> Vec<Option<Row>> {
    let st = &h.settings;
    let formats = Row::choice("codec", at(&CODECS, &st.codec.as_str())).values(["Auto", "HEVC", "H.264", "AV1"].map(String::from).to_vec());
    let formats = match av1_refused(app, h) { Some(w) => formats.refuse(3, w), None => formats };
    let sizes = heights(app);
    let on = at(&sizes, &st.resolution);
    let mut words: Vec<String> = sizes.iter().map(|h| h.to_string()).collect();
    words[0] = tx("settings.value.def.0").into();
    for (w, h) in words.iter_mut().zip(&sizes).skip(1) { *w = if *h == 2160 { "4K".into() } else { format!("{h}p") } }
    let mut rates = vec![tx("settings.value.hz.0").to_string()];
    rates.extend(RATES[1..].iter().map(u32::to_string));
    // Un débit choisi au-delà de ce que le réseau de la télé porte : la page le dit.
    let cap = app.net.cap_mbps();
    let debit = Row { help: Some(format!("{} {}", tx("settings.setting.debit.help"), tr("Au plus {n} Mbit/s sur le réseau de cette télé.", "At most {n} Mbit/s on this TV's network.").replace("{n}", &cap.to_string()))), ..Row::slider("debit", p.now.mbps, max_mbps()) };
    let chosen = (st.profile == Profile::Auto && p.changed == 0).then(|| st.auto_brief()).flatten().map(|b| crate::autotest::chosen_by(b.at, b.network.as_deref()));
    let unavailable = tr("indisponible", "unavailable");
    vec![
        Some(match p.changed {
            0 => Row::choice("profil", p.profile),
            _ => Row::choice("profil", p.profile).named(tx("settings.tv.profile"), txv("settings.profils.depuis", &[("p", tx(&format!("settings.profils.noms.{}", p.profile)))])),
        }),
        (p.changed > 0).then(|| Row::action("revenir").named(txv("settings.profils.revenir", &[("p", tx(&format!("settings.profils.noms.{}", p.profile)))]), tr("Le format, le débit et le transport redeviennent ceux du profil.", "The format, bitrate and transport go back to the profile's."))),
        chosen.map(|c| Row::action("retest").named(crate::autotest::again(), c)),
        Some(formats),
        Some(debit),
        Some(Row { help: Some(crate::autotest::adaptive_help(false)), ..Row::switch("adaptatif", st.adaptive) }),
        app.hdr_ui(h).map(|u| Row::switch("hdr", u.lit()).named("HDR", u.reason.map_or_else(app::hdr_setting_help, |r| r.text())).off(!u.available())),
        app.tv.hdr.then(|| Row::action("hdrcal").named(tr("Régler le HDR de cet écran…", "Calibrate HDR for this screen…"), app::calibration_state(app.store.app.hdr_luminance.as_ref()))),
        Some(Row::choice("transport", st.reliable_transport() as usize)),
        Some(Row::choice("hauteur", on).values(words).named(tx("settings.setting.def.label"), sentence(tr("Plus bas : moins de débit, moins de latence", "Lower: less bitrate, less latency")))),
        Some(Row::choice("hz", at(&RATES, &st.fps)).values(rates)),
        Some(Row::switch("modejeu", st.game_mode_hint).named(tr("Rappeler le mode jeu de la télé", "Remind about the TV's game mode"), crate::crystal_session::game_mode_advice())),
        fact("vrr", tr("Fréquence variable (VRR)", "Variable refresh rate (VRR)"), unavailable).map(|r| Row { help: Some(sentence(tr("LG la réserve aux entrées HDMI ; l'ordinateur envoie ses images au rythme de l'écran", "LG keeps it for HDMI inputs; the computer sends frames at the screen's pace"))), ..r }),
    ]
}

/// Ce que ce téléviseur dit de sa sortie multicanal, et ce qu'il faut y régler.
fn multichannel(app: &App) -> (&'static str, &'static str) {
    match app.tv.multichannel {
        4 => (tr("prête", "ready"), tr("Le téléviseur sortira le 5.1 vers l'ampli", "The TV will send 5.1 to the receiver")),
        3 => (tr("pas en Pass-Through", "not Pass-Through"), tr("Téléviseur : Son › Sortie son numérique › Pass-Through (sinon l'ampli reçoit de la stéréo)", "TV: Sound › Digital Sound Output › Pass-Through (otherwise the receiver gets stereo)")),
        2 => (tr("pas d'ampli", "no receiver"), tr("Aucun appareil multicanal branché (ampli ou barre de son en eARC)", "No multichannel device connected (receiver or soundbar over eARC)")),
        1 => (tr("impossible", "unsupported"), tr("Ce téléviseur ne sort pas le multicanal d'une app", "This TV does not output multichannel from an app")),
        _ => (tr("inconnue", "unknown"), tr("Le téléviseur ne le dit pas", "The TV does not say")),
    }
}

/// Une phrase finie : la page lui en ajoute parfois une autre.
fn sentence(t: &str) -> String {
    format!("{t}.")
}

fn sound_rows(app: &App, h: &Host) -> Vec<Option<Row>> {
    let on = at(&AUDIO, &h.settings.audio.as_str());
    let help = [
        tr("Auto : stéréo, le son le plus direct", "Auto: stereo, the most direct sound"),
        tr("Le son le plus direct", "The most direct sound"),
        tr("Pour un ampli en eARC, Sortie son numérique en Pass-Through ; environ 50 ms de son en plus", "For a receiver over eARC, Digital Sound Output set to Pass-Through; about 50 ms more on sound"),
        tr("Sans délai, si l'ampli accepte le PCM multicanal (beaucoup ne prennent que la stéréo)", "No delay, if the receiver takes multichannel PCM (many only take stereo)"),
        tr("Pour un casque branché à l'ordinateur", "For a headset plugged into the computer"),
    ][on];
    let (state, told) = multichannel(app);
    vec![
        Some(Row { help: Some(sentence(help)), ..Row::choice("voies", on).values(channels()) }.next()),
        Some(Row::fixed("sortie", state).named(tr("Sortie 5.1 du téléviseur", "TV 5.1 output"), sentence(told))),
        Some(Row::fixed("septun", tr("indisponible", "unavailable")).named("7.1", sentence(tr("Le son Dolby de l'app s'arrête au 5.1", "The app's Dolby sound stops at 5.1")))),
    ]
}

fn controls_rows(h: &Host) -> Vec<Option<Row>> {
    let st = &h.settings;
    vec![
        Some(Row::choice("manette", kybernow_ui::pad_view::at(st.pads_seen()))),
        Some(Row::switch("menucombo", st.combo)),
        Some(Row::switch("menuretour", st.back_opens_menu)),
        // Face à une Station Mac seulement, allumé tant qu'on ne l'a pas éteint (docs/link-ui.md).
        h.os.as_deref().is_some_and(app::station_is_mac).then(|| Row::switch("cmd", st.ctrl_command.unwrap_or(true)).named(tr("Ctrl agit comme ⌘", "Ctrl acts as ⌘"), tr("Copier, coller et les autres raccourcis du Mac avec Ctrl, comme sur un PC. La touche ⊞ devient ⌃.", "Copy, paste and the Mac's other shortcuts with Ctrl, as on a PC. The ⊞ key becomes ⌃."))),
    ]
}

/// Ce qui a été transmis : « 2560 × 1440 · 120 Hz · HEVC · HDR · 80 Mbit/s ».
fn transmitted(l: &crate::model::LastSession) -> String {
    let mut p = Vec::new();
    if l.width > 0 { p.push(format!("{} × {}", l.width, l.height)) } else if !l.mode.is_empty() { p.push(l.mode.clone()) }
    if l.width > 0 && l.refresh > 0 { p.push(format!("{} Hz", l.refresh)) }
    if l.width > 0 && !l.codec.is_empty() { p.push(l.codec.clone()) }
    if l.hdr { p.push("HDR".into()) }
    if l.mbps > 0.0 { p.push(format!("{} Mbit/s", l.mbps.round() as i64)) }
    p.join(" · ")
}

fn connection_rows(h: &Host, direct: Option<bool>, usable: bool) -> Vec<Option<Row>> {
    let ms = |v: f64| format!("{}\u{a0}ms", decimal(v, (v < 100.0) as usize));
    let last = h.last.as_ref();
    let wake = match h.wake_mac() {
        Some(mac) => Row::fixed("mac", format!("{} · {}", tr("Prêt", "Ready"), mac.to_uppercase())).named(tr("Réveil par le réseau", "Wake on LAN"), tr("Allume l'ordinateur à distance quand il est en veille. Il faut aussi l'autoriser sur l'ordinateur (Admin › Système).", "Turns the computer on remotely when it is asleep. It must also be allowed on the computer (Admin › System).")),
        None => Row::fixed("mac", "—").named(tr("Réveil par le réseau", "Wake on LAN"), tr("Pas encore d'adresse : connectez-vous une fois à cet ordinateur.", "No address yet: connect to this computer once.")),
    };
    vec![
        // Absente face à une Station d'avant ; grisée, avec la raison, si Admin ne l'autorise pas.
        direct.map(|ok| Row::switch("directe", h.settings.direct && ok).off(!usable)),
        Some(Row::switch("reconnexion", h.settings.reconnect)),
        Some(match last {
            Some(x) => {
                let said = [(x.median > 0.0).then(|| ms(x.median)), Some(lasted(x.seconds)), Some(kybernow_ui::time::relative_day(x.at))].into_iter().flatten().collect::<Vec<_>>().join(" · ");
                let most = tr("95 % des images sous {n}.", "95% of frames under {n}.").replace("{n}", &ms(x.p95.max(x.median)));
                Row::fixed("derniere", said).named(tr("Dernière session", "Last session"), format!("{} {most}", tr("Le délai médian entre l'ordinateur et cet écran.", "The median delay between the computer and this screen.")))
            }
            None => Row::fixed("derniere", "—").named(tr("Dernière session", "Last session"), tr("Pas encore de session sur cet ordinateur.", "No session on this computer yet.")),
        }),
        last.and_then(|x| fact("recue", tr("Image reçue à la dernière session", "Picture received in the last session"), transmitted(x))),
        Some(wake),
    ]
}

/// Une ligne que cette app ajoute aux maquettes.
fn fact(key: &'static str, name: &str, v: impl Into<String>) -> Option<Row> {
    let v = v.into();
    (!v.is_empty()).then(|| Row::fixed(key, v).named(name, ""))
}

// MARK: La Station

fn known<'a>(app: &'a App, h: &Host) -> Option<&'a StationLive> {
    match app.live.get(&h.id).map(|l| &l.station) { Some(StationKnown::Info(s)) => Some(s), _ => None }
}
/// Une version plus récente, que l'on peut installer d'ici.
fn installable(s: &StationLive) -> Option<&str> {
    s.update_version.as_deref().filter(|_| s.update_available && s.installable && !s.requires_setup)
}

/// La version, redémarrer, Admin, ce que l'on sait de l'ordinateur, le retirer : ouvert même sans les droits sur ses réglages.
fn station(app: &App, h: &Host, d: &Desk) -> Section {
    let live = app.live.get(&h.id);
    let st = known(app, h);
    let rights = live.and_then(|l| l.rights.as_ref());
    let old = match live.map(|l| &l.station) { Some(StationKnown::Old(v)) => Some(v.clone().unwrap_or_default()), _ => None };
    let name = format!("KyberNow Station {}", st.map(|s| s.version.clone()).or(old.clone()).unwrap_or_default()).trim_end().to_string();
    let ui = app.station.as_ref().filter(|s| s.host == h.id);
    let going = ui.and_then(|s| match &s.phase { StationPhase::Asking(op) | StationPhase::Waiting { op, .. } => Some(*op), StationPhase::Idle => None });
    let relay = app.station_via_relay(&h.id);
    let new = st.filter(|s| s.update_available).and_then(|s| s.update_version.clone());
    // Hors de chez soi, la mise à jour se lance d'ici si la Station le permet.
    let far = relay && new.is_some() && live.is_some_and(|l| l.online == Online::Away && l.far_update);
    // Ce qui empêche de l'installer d'ici prend la place du bouton.
    let why = if relay && !far { Some(app::station_via_relay_text().to_string()) } else if old.is_some() { Some(app::station_too_old().into()) } else {
        match (&new, st) {
            (Some(v), Some(s)) if s.requires_setup => Some(app::setup_text(v)),
            _ => rights.filter(|r| !r.update).map(|r| r.text.clone()),
        }
    };
    let row = match (&why, &new) {
        (Some(w), Some(v)) => Row::fixed("version", txv("settings.stationUpdate.dispo", &[("version", v)])).named(name, w.clone()),
        (Some(w), None) => Row::fixed("version", if st.is_some() { tx("settings.stationUpdate.ajour") } else { "" }).named(name, w.clone()),
        // Une recherche en cours n'en lance pas une seconde.
        (None, _) => Row { control: Control::Action { names: Vec::new(), busy: (d.busy == Some("version")).then_some(0) }, ..Row::action("version") }.named(name, ui.and_then(|s| s.message.clone()).unwrap_or_else(|| tx("settings.setting.version.help").into())),
    };
    let busy = going == Some(StationOp::Restart) || st.is_some_and(|s| s.restarting);
    let ready = live.is_some_and(|l| l.online == Online::Online) && !relay && going.is_none() && rights.is_none_or(|r| r.restart);
    let mut restart = Row::action("relance").off(!busy && !ready);
    // Grisé, le bouton dit pourquoi.
    if !busy && !ready {
        let why = if far { tr("Hors de chez vous, l’app ne peut pas redémarrer la Station.", "Away from home, the app can’t restart the Station.").to_string() } else if relay { app::station_via_relay_text().to_string() }
            else if let Some(r) = rights.filter(|r| !r.restart) { if r.text.is_empty() { tr("Cet appareil n’a pas le droit de la redémarrer.", "This device isn’t allowed to restart it.").into() } else { r.text.clone() } }
            else if going.is_some() { tx("settings.stationUpdate.cours").into() }
            else { format!("{}.", tx("link.errors.asleep.title")) };
        restart = restart.named(tx("settings.setting.relance.label"), why);
    }
    if busy { restart.control = Control::Action { names: Vec::new(), busy: Some(0) } }
    let c = |k: &str| tx(&format!("settings.computerCard.{k}"));
    let [os, gpu, address, print] = facts(h);
    let mut rows = vec![
        Some(row),
        station_page::channel(d),
        old.is_none().then_some(restart),
        (!h.address.is_empty()).then(|| Row::action("admin").icon("scan").named(tr("Ouvrir Admin", "Open Admin"), tr("Un QR code à scanner avec votre téléphone.", "A QR code to scan with your phone."))),
        fact("systeme", c("lignes.0"), os),
        fact("carte", c("lignes.1"), gpu),
        fact("adresse", c("lignes.2"), address),
        fact("empreinte", c("lignes.3"), print),
    ];
    // Un ordinateur d'un compte KyberNow quitte le téléviseur avec le compte, pas d'ici.
    if let Some(link) = app.store.account_host(&h.id) {
        let who = app.store.account(&link.account).map(|a| a.label()).unwrap_or_default();
        rows.push(fact("compte", tr("Compte KyberNow", "KyberNow account"), who));
        rows.push(fact("relais", tr("Relais", "Relay"), crate::model::relay_label(&link.relay)));
    } else {
        let own = if live.and_then(|l| l.own_device).unwrap_or(true) { tr("Accès propre à cet appareil", "This device's own access") } else { "" };
        rows.push(fact("compte", tr("Compte", "Account"), h.user.clone()).map(|r| Row { help: Some(own.into()), ..r }));
        rows.push(Some(Row::action("retirer").icon("corbeille").named(tr("Retirer cet ordinateur", "Remove this computer"), tr("De ce téléviseur seulement", "From this TV only")).values(vec![c("oui").into()])));
    }
    part("maj", "update", Scope::Computer, rows)
}

fn facts(h: &Host) -> [String; 4] {
    let print = h.fingerprint.as_deref().map(kybernow_rules::fingerprint::short).unwrap_or_default();
    [h.os.clone().unwrap_or_default(), h.gpu.clone().unwrap_or_default(), if h.address.is_empty() { String::new() } else { format!("{}:{}", kybernow_rules::address::host_for_url(&h.address), h.port) }, print]
}

/// Un autre ordinateur qui dort, que l'on peut réveiller d'ici.
fn sleeper<'a>(app: &'a App, h: &Host) -> Option<&'a Host> {
    let off = |x: &&Host| app.live.get(&x.id).is_some_and(|l| l.online == Online::Offline);
    let tried = app.waking.as_ref().map(|w| w.0.as_str()).or(app.wake_note.as_ref().map(|n| n.0.as_str()));
    app.store.hosts.iter().find(|x| Some(x.id.as_str()) == tried && x.id != h.id).or_else(|| app.store.hosts.iter().filter(off).find(|x| x.id != h.id && x.can_wake()))
}
fn rising(app: &App, h: &Host, by: Option<(String, String)>) -> Wake {
    let off = app.live.get(&h.id).is_none_or(|l| l.online == Online::Offline);
    let note = app.wake_note.as_ref().filter(|n| n.0 == h.id);
    let state = match (off, app.waking() == Some(h.id.as_str()), note.is_some()) {
        (false, _, true) => Rising::Online,
        (false, ..) => Rising::Rest,
        (_, true, false) => Rising::Sending,
        (_, true, true) => Rising::Waiting,
        (_, false, true) => Rising::Silent,
        _ => Rising::Rest,
    };
    let said = match state { Rising::Waiting | Rising::Silent => app.wake_note(&h.id).map(String::from), _ => None };
    Wake { state, who: h.name.clone(), who_id: h.id.clone(), by: by.filter(|_| h.can_wake()), said }
}

/// Tout ce que la page montre de cet ordinateur.
pub fn computer(app: &App, h: &Host) -> ComputerSettings {
    let eye = Eye::of(app, h);
    let p = picture(app, h, &eye);
    let none = Desk::default();
    let d = app.desks.get(&h.id).unwrap_or(&none);
    let live = app.live.get(&h.id);
    let rights = live.and_then(|l| l.rights.as_ref());
    let away = !matches!(live.map(|l| l.online), Some(Online::Online | Online::Away));
    let me = Scope::Device;
    let direct = station_page::direct_allowed(rights, d);
    let usable = direct == Some(true) || station_page::direct_grant(rights, d);
    let mut sections = vec![
        part("image", "image", me, image_rows(app, h, &p)),
        Section { name: Some(tr("Son", "Sound").into()), help: Some(tr("Ce que vous entendez ici.", "What you hear here.").into()), ..part("son", "sound", me, sound_rows(app, h)) },
        part("commandes", "pad", me, controls_rows(h)),
        part("connexion", "route", me, connection_rows(h, direct, usable)),
    ];
    let device = app.device_name();
    let record = tr("Tout le monde dans la session voit qu'elle est enregistrée.", "Everyone in the session sees that it's being recorded.");
    sections.extend(station_page::sections(d, Here { device: &device, console: true, armed: h.wake.iter().any(|w| w.armed != Some(false)), sleeper: sleeper(app, h).is_some(), record_help: Some(record) }));
    sections.push(station(app, h, d));
    let lent = live.and_then(|l| l.lend_view.as_ref()).filter(|v| v.lent()).and_then(|v| v.lent_line());
    let st = known(app, h);
    let updating = app.station.as_ref().is_some_and(|s| s.host == h.id && matches!(&s.phase, StationPhase::Asking(StationOp::Update) | StationPhase::Waiting { op: StationOp::Update, .. }));
    let friend = d.items("friends", "friends").first().and_then(|f| f["name"].as_str()).unwrap_or("");
    let by = wakers(d).into_iter().next().unwrap_or_else(|| (String::new(), device.clone()));
    let version = st.map_or(String::new(), |s| s.version.clone());
    ComputerSettings {
        sections,
        vars: vec![
            ("nom", h.name.clone()),
            ("personne", Some(d.text("lend.host_name")).filter(|n| !n.is_empty()).unwrap_or(d.text("lend.host_default")).to_string()),
            ("ami", friend.to_string()),
            ("place", station_page::free(d).unwrap_or_default()),
            ("version", version.clone()),
        ],
        trusted: rights.is_some_and(|r| r.open()) && d.read(),
        closed: station_page::closed(rights, d, &h.name, lent.clone()),
        open_anyway: vec!["maj"],
        preview: preview(&eye, heights(app)),
        pad_driver: live.and_then(|l| l.dualsense),
        pad_driver_installs: h.os.as_deref().is_some_and(|o| o.starts_with("Windows")),
        picture: p,
        path: if app.station_via_relay(&h.id) { Path::Relay } else { Path::Local },
        direct_allowed: usable,
        direct_for_all: station_page::direct_for_all(rights, d),
        relay: h.relay.as_ref().map_or(String::new(), |r| crate::model::relay_label(&r.server)),
        last: h.last.as_ref().filter(|x| x.median > 0.0).map(|x| Last { when: format!("{}, {}", kybernow_ui::time::relative_day(x.at), lasted(x.seconds)), median: x.median as f32, p95: x.p95.max(x.median) as f32, steps: [0.0; 6] }),
        asleep: away.then(|| rising(app, h, Some(by))),
        launches: station_page::launches(d, &device),
        sharing: station_page::sharing(d),
        loan: station_page::loan(d, lent),
        update: match st {
            _ if updating => Update::Running,
            Some(s) if s.installing => Update::Running,
            _ if d.busy == Some("version") => Update::Checking,
            Some(s) => installable(s).map_or(Update::UpToDate, |v| Update::Ready(v.into())),
            None => Update::UpToDate,
        },
        versions: (version, app.version.into()),
        facts: facts(h),
        ..ComputerSettings::default()
    }
}

// MARK: Les réglages de l'app

/// Le nom de cet appareil, que les autres pages disent aussi.
pub fn names() -> AppSettings {
    AppSettings { device: tx("settings.tv.thisTv").into(), device_inline: tx("settings.tv.thisTv2").into(), device_icon: "tv", ..AppSettings::default() }
}

/// Ce que sait faire ce téléviseur.
fn abilities(app: &App) -> Vec<(String, String)> {
    let tv = &app.tv;
    let fact = |i: usize| tx(&format!("settings.tv.faits.rows.{i}.0"));
    let cap = app.net.cap_mbps();
    let net = match app.net.kind {
        NetKind::Ethernet => format!("Ethernet · {} Mbit/s, {} {cap}", app.net.link_mbps.unwrap_or(100), tr("débit au plus", "bitrate at most")),
        NetKind::Wifi => format!("Wi-Fi · {} {cap} Mbit/s", tr("débit au plus", "bitrate at most")),
        NetKind::Unknown => tr("inconnu", "unknown").into(),
    };
    [
        (tr("Téléviseur", "TV"), format!("{} · webOS {}", tv.model, tv.webos).trim_end_matches(" · webOS ").to_string()),
        (fact(0), format!("{} × {} · {} Hz{}", tv.panel.0, tv.panel.1, tv.refresh, if tv.hdr { " · HDR" } else { "" })),
        (fact(1), if !tv.decoder { tr("introuvable", "not found") } else if tv.av1 { "HEVC, AV1, H.264" } else { "HEVC, H.264" }.into()),
        (fact(3), format!("5.1 : {}", multichannel(app).0)),
        (tr("Réseau", "Network"), net),
        (tr("Manettes", "Controllers"), app.pads.len().to_string()),
    ]
    .map(|(a, b)| (a.to_string(), b))
    .to_vec()
}

/// La version de l'app et ce que l'on sait de la suivante. Le LG Content Store met à jour la sienne.
fn version(app: &App) -> Row {
    let name = format!("KyberNow Link {}", app.version);
    if cfg!(feature = "store") {
        return Row::fixed("versionapp", "").named(name, tr("Mises à jour par le LG Content Store. Licence AGPL-3.0.", "Updated by the LG Content Store. AGPL-3.0 licence."));
    }
    let row = Row::action("versionapp");
    let help = match &app.update {
        UpdateState::Available { version, channel, .. } => format!(
            "{}{} {}",
            if channel == "beta" { tr("Bêta. ", "Beta. ") } else { "" },
            txv("settings.stationUpdate.dispo", &[("version", version)]),
            tr("Installez KyberNow-Link-webOS.ipk depuis l'ordinateur, avec Dev Manager ou ares-install.", "Install KyberNow-Link-webOS.ipk from the computer, with Dev Manager or ares-install.")
        ),
        UpdateState::Failed(e) => format!("{} : {e}", tr("Recherche impossible", "Check failed")),
        UpdateState::UpToDate => tr("À jour. Cherchée au lancement, puis toutes les 6 heures. Licence AGPL-3.0.", "Up to date. Checked at launch, then every 6 hours. AGPL-3.0 licence.").into(),
        _ => tr("Cherchée au lancement, puis toutes les 6 heures. Licence AGPL-3.0.", "Checked at launch, then every 6 hours. AGPL-3.0 licence.").into(),
    };
    let row = row.named(name, help);
    if app.update == UpdateState::Checking { Row { control: Control::Action { names: Vec::new(), busy: Some(0) }, ..row } } else { row }
}

/// Les clés des comptes, à leur rang : le téléviseur en montre trois, comme avant.
const MANAGE: [&str; 3] = ["gerer:0", "gerer:1", "gerer:2"];
const LEAVE: [&str; 3] = ["sortir:0", "sortir:1", "sortir:2"];

fn account_rows(app: &App) -> Vec<Option<Row>> {
    let mut l = Vec::new();
    for (i, a) in app.store.accounts.iter().enumerate().take(3) {
        let who = if a.account.name.trim().is_empty() { a.relay_label() } else { format!("{} · {}", a.account.email, a.relay_label()) };
        l.push(Some(Row::action(MANAGE[i]).values(vec![tr("Gérer le compte", "Manage account").into()]).named(a.label(), who)));
        l.push(Some(Row::action(LEAVE[i]).named(format!("{} · {}", tr("Se déconnecter", "Sign out"), a.label()), "")));
    }
    l.push(Some(if app.store.accounts.is_empty() { Row::action("ajoutercompte").named(app.connect_label(), crate::accounts::sign_in_help()) } else { Row::action("ajoutercompte").named(tr("Ajouter un compte", "Add an account"), crate::accounts::accounts_help()) }));
    l.push(app.accounts.device_code.as_deref().map(|c| { let (title, help) = crate::accounts::device_code_texts(c); Row::fixed("codeappareil", "").named(title, help) }));
    l
}

/// La clé de chaque raccourci de la liste, une fois pour toutes.
fn shortcut_keys() -> impl Iterator<Item = &'static str> {
    static KEYS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    KEYS.get_or_init(|| (0..40).map(|i| &*format!("touche:{i}").leak()).collect()).iter().copied()
}

pub fn settings(app: &App) -> AppSettings {
    let a = |k, icon, rows| part(k, icon, Scope::App, rows);
    let texts = app.shortcuts_texts(None);
    let languages = ["Auto", "Français", "English"].map(String::from).to_vec();
    let list: Vec<(String, String)> = kybernow_ui::shortcuts::sheet(&app.shortcuts_context(None)).sections.into_iter().flat_map(|s| s.rows).map(|r| (r.keys, r.action)).collect();
    // Toute la liste se parcourt sous le rappel ; sa fiche n'en tient que les premiers.
    let keys = std::iter::once(Row::switch("rappel", app.store.app.shortcuts_reminder).named(texts.reminder.clone(), texts.reminder_help.clone())).chain(list.iter().zip(shortcut_keys()).map(|((k, a), key)| Row::fixed(key, k.clone()).named(a.clone(), "")));
    let facts = abilities(app);
    AppSettings {
        sections: vec![
            a("comptes", "accounts", account_rows(app)),
            a("general", "reglages", vec![
                Some(Row::choice("langue", at(&LANGUAGES, &app.store.app.language.as_str())).values(languages).named(tr("Langue", "Language"), tr("Auto : celle du téléviseur", "Auto: the TV's"))),
                Some(Row::switch("sons", app.store.app.sounds)),
                Some(Row::action("accueil")),
            ]),
            a("appareil", "tv", vec![
                app.tv.hdr.then(|| Row { help: Some(format!("{}. {}", app::calibration_state(app.store.app.hdr_luminance.as_ref()), tx("settings.setting.hdrcal.help"))), ..Row::action("hdrcal").next() }),
                Some(Row { help: Some(sentence(tr("Touches, sticks, gâchettes et vibrations de chaque manette", "Buttons, sticks, triggers and rumble of each controller"))), ..Row::action("manettes") }),
                Some(Row { help: Some(crate::log_send::help().into()), ..Row::action("journal") }),
            ].into_iter().chain(kybernow_ui::near::rows(&app.near).into_iter().map(Some)).collect()),
            a("raccourcis", "pad", keys.map(Some).collect()),
            a("apropos", "info", vec![
                Some(version(app)),
                (!cfg!(feature = "store")).then(|| Row { help: Some(tr("Les bêtas arrivent plus tôt, parfois avec des défauts.", "Betas arrive earlier, sometimes with rough edges.").into()), ..Row::choice("canalapp", app.store.app.beta as usize) }),
            ]),
        ],
        vars: vec![("version", app.version.into())],
        accounts: app.store.accounts.iter().map(|a| Account { id: a.key(), name: a.label(), mail: if a.account.name.trim().is_empty() { String::new() } else { a.account.email.clone() }, relay: a.relay_label(), ..Account::default() }).collect(),
        usual_relay: "share.kybernow.app".into(),
        chip: app.tv.model.clone(),
        shortcuts: list.into_iter().take(6).collect(),
        version: format!("{} · webOS {}", app.version, app.tv.webos).trim_end_matches(" · webOS ").into(),
        up_to_date: app.update == UpdateState::UpToDate,
        facts,
        ..names()
    }
}

// MARK: L'écran suit l'app

/// La rubrique où s'ouvrir : celle que l'app nomme, sinon la sienne d'avant ; aucune, la liste des rubriques.
fn section(app: &App) -> &'static str {
    use app::Section as S;
    if !app.settings_page.is_empty() { return app.settings_page }
    match app.current_section() {
        S::Sound => "son",
        S::Controls => "commandes",
        S::Network => "connexion",
        S::Station => "maj",
        S::Statistics => "connexion",
        S::Accounts => "comptes",
        S::Shortcuts => "raccourcis",
        S::Gamepads => "appareil",
        S::About => "apropos",
        S::Picture | S::Tv => "",
    }
}

/// Vrai : une page de réglages a l'écran.
pub fn sync(ui: &mut Ui, app: &App, seen: &mut Seen) -> bool {
    if !open(app) {
        if seen.page.take().is_some() && ui.mode == Mode::Settings {
            ui.close_settings();
            ui.orders.retain(|o| !matches!(o, Order::Settings(_)));
        }
        return false;
    }
    let host = (!app.settings_global).then(|| app.selected().map(|h| h.id.clone())).flatten();
    if seen.page.as_ref() != Some(&host) || ui.mode != Mode::Settings {
        let page = match &host { Some(id) => Page::Computer(id.clone(), section(app)), None => Page::App(section(app)) };
        if ui.open_settings(page) { seen.page = Some(host) }
        ui.orders.retain(|o| !matches!(o, Order::Settings(Change::Opened { .. })));
    }
    log(ui, app);
    true
}

/// Où en est l'envoi du journal, dans la page.
fn log(ui: &mut Ui, app: &App) {
    let Some(l) = app.log.as_ref().filter(|_| app.settings_global) else { return };
    let state = match &l.step {
        LogStep::Preparing => Log::Preparing,
        LogStep::Uploading => Log::Sending,
        LogStep::Qr(d) => {
            ui.log_code(crate::crystal_steps::qr(&d.url));
            Log::Code((d.until.saturating_duration_since(Instant::now()).as_secs() as u32).div_ceil(60).max(1))
        }
        LogStep::Opened => Log::Opened,
        LogStep::Expired => Log::Expired,
        LogStep::Failed(LogFail::Unreachable) => Log::NoRelay,
        LogStep::Failed(LogFail::OldRelay) => Log::OldRelay,
        LogStep::Failed(LogFail::TooMany) => Log::TooMany,
    };
    ui.log_state(state);
}

/// Ce qu'il faut relire de la Station, d'après la rubrique ouverte.
pub fn poll(ui: &Ui, app: &mut App) -> Vec<Action> {
    let Some(id) = (open(app) && !app.settings_global).then(|| app.selected().map(|h| h.id.clone())).flatten() else {
        for d in app.desks.values_mut() { d.forget_asked() }
        return Vec::new();
    };
    // Hors de chez soi, les droits ne sont connus qu'en demandant ; par ce chemin, ce ne sont pas ceux du réseau.
    let ready = app.live.get(&id).is_some_and(|l| match l.online {
        Online::Online => l.rights.as_ref().is_some_and(|r| r.readable()),
        Online::Away => l.rights.as_ref().is_none_or(|r| r.readable()),
        _ => false,
    });
    if !ready { return Vec::new() }
    let on = ui.settings_section().unwrap_or_default();
    let on = ["apps", "invites", "pret", "videos"].into_iter().find(|s| *s == on).unwrap_or("");
    app.desks.entry(id.clone()).or_default().due(on, Instant::now()).map(|ask| Action::Computer { host: id, ask }).into_iter().collect()
}

// MARK: Ce que l'écran demande

fn select(app: &mut App, id: &str) {
    if app.store.selected.as_deref() != Some(id) { app.store.selected = Some(id.to_string()) }
}
fn ask(id: &str, ask: Ask) -> Vec<Action> {
    vec![Action::Computer { host: id.to_string(), ask }]
}

/// Ce que demandent les pages de réglages ; `None` : l'ordre est à quelqu'un d'autre.
pub fn obey(app: &mut App, o: &Order) -> Option<Vec<Action>> {
    Some(match o {
        Order::Settings(Change::Opened { .. }) => Vec::new(),
        Order::Settings(Change::Closed) => {
            if open(app) {
                app.back_to = Screen::Home;
                app.go(Screen::Home);
            }
            Vec::new()
        }
        Order::Settings(Change::Set { computer: Some(id), key, value }) => set(app, id, key, value),
        Order::Settings(Change::Set { computer: None, key, value }) => set_app(app, key, value),
        Order::Settings(Change::Act { computer: Some(id), name, value }) => act(app, id, name, value),
        Order::Settings(Change::Act { computer: None, name, value }) => act_app(app, name, value),
        // Un mot tapé au clavier de l'écran.
        Order::Keys { what, text } => match app.selected().filter(|_| !app.settings_global).map(|h| h.id.clone()) {
            Some(id) => set(app, &id, what, &Value::Text(text.clone())),
            None => Vec::new(),
        },
        _ => return None,
    })
}

/// Un réglage de cet ordinateur change.
pub fn set(app: &mut App, id: &str, key: &str, v: &Value) -> Vec<Action> {
    select(app, id);
    let i = match v { Value::Number(n) => *n, _ => 0 };
    let on = i == 1;
    let device = app.device_name();
    if let Some(a) = station_page::set(app.desks.entry(id.to_string()).or_default(), &device, key, v) { return a.map(|a| ask(id, a)).unwrap_or_default() }
    let sizes = heights(app);
    let hdr = app.store.host(id).and_then(|h| app.hdr_ui(h)).is_some_and(|u| u.available());
    if key == "profil" {
        let p = PROFILES[i.min(3)];
        if p == Profile::Auto && app.store.host(id).is_none_or(|h| h.settings.auto_brief().is_none()) { return app.open_auto_test(id) }
        pick_profile(app, id, p);
        return vec![Action::Save];
    }
    if key == "directe" {
        let Some(h) = app.store.host_mut(id) else { return Vec::new() };
        h.settings.direct = on;
        let (rights, d) = (app.live.get(id).and_then(|l| l.rights.as_ref()), app.desks.entry(id.to_string()).or_default());
        let mut acts = vec![Action::Save, Action::Direct(id.to_string(), on)];
        // Un appareil de confiance l'autorise aussi dans Admin, du même geste.
        if on && station_page::direct_grant(rights, d) { acts.extend(ask(id, station_page::allow_direct(d))) }
        return acts;
    }
    let Some(h) = app.store.host_mut(id) else { return Vec::new() };
    let mac = h.os.as_deref().is_some_and(app::station_is_mac);
    let st = &mut h.settings;
    match key {
        "codec" => st.codec = CODECS[i.min(3)].into(),
        "debit" => st.mbps = if *v == Value::Auto { 0 } else { kybernow_rules::limits::clamp_manual_mbps(i as u32, kybernow_rules::limits::Device::LgTv, false) },
        "adaptatif" => st.adaptive = on,
        "hdr" if hdr => st.hdr = on,
        // Le transport du profil n'est pas un écart.
        "transport" => {
            let t = if on == st.profile_reliable() { "" } else if on { "reliable" } else { "fast" };
            st.set_transport(t);
        }
        "hauteur" => st.resolution = sizes.get(i).copied().unwrap_or(0),
        "hz" => st.fps = RATES[i.min(3)],
        "modejeu" => st.game_mode_hint = on,
        "voies" => st.audio = AUDIO[i.min(4)].into(),
        // Vaut tout de suite, en session aussi.
        "manette" => {
            let k = kybernow_ui::pad_view::of(i);
            st.see_pads(k);
            if let Some(s) = app.session.as_mut().filter(|s| s.host == id && !s.visitor()) { s.pads_seen = k }
        }
        "menucombo" => st.combo = on,
        "menuretour" => st.back_opens_menu = on,
        "cmd" if mac => st.ctrl_command = Some(on),
        "reconnexion" => st.reconnect = on,
        _ => return Vec::new(),
    }
    vec![Action::Save]
}

/// Une action de la page d'un ordinateur.
pub fn act(app: &mut App, id: &str, name: &str, value: &str) -> Vec<Action> {
    select(app, id);
    match name {
        "revenir" => {
            let Some(p) = app.store.host(id).map(|h| h.settings.profile) else { return Vec::new() };
            pick_profile(app, id, p);
            vec![Action::Save]
        }
        "tester" | "retest" => app.open_auto_test(id),
        "annuletest" => app.activate(Target::AutoCancel),
        "applique" => app.activate(Target::AutoApply),
        "admin" | "reveil" => {
            app.admin_code = Some(id.to_string());
            Vec::new()
        }
        // Celui de la page, ou un voisin qui dort.
        "reveille" => {
            let who = value.split('|').next().filter(|w| !w.is_empty()).unwrap_or(id).to_string();
            if !app.store.host(&who).is_some_and(Host::can_wake) { return Vec::new() }
            (app.waking, app.wake_note) = (Some((who.clone(), Instant::now())), None);
            vec![Action::Wake(who)]
        }
        "essaireveil" => {
            let who = app.selected().and_then(|h| sleeper(app, h)).map(|h| h.id.clone());
            who.map(|who| act(app, id, "reveille", &who)).unwrap_or_default()
        }
        // « Mettre à jour » quand une version attend, « Rechercher » sinon.
        "version" if app.store.host(id).and_then(|h| known(app, h)).is_some_and(|s| installable(s).is_some()) => app.activate(Target::Setting(Setting::Update)),
        "relance" => app.activate(Target::Setting(Setting::Restart)),
        "retirer" => app.activate(Target::Setting(Setting::Remove)),
        _ => station_page::act(app.desks.entry(id.into()).or_default(), name, value).flatten().map(|a| ask(id, a)).unwrap_or_default(),
    }
}

/// Un réglage de l'app change.
pub fn set_app(app: &mut App, key: &str, v: &Value) -> Vec<Action> {
    let i = match v { Value::Number(n) => *n, _ => 0 };
    match key {
        "langue" => {
            app.store.app.language = LANGUAGES[i.min(2)].into();
            vec![Action::Language, Action::Save]
        }
        "sons" => {
            app.store.app.sounds = i == 1;
            vec![Action::Save]
        }
        "rappel" => {
            app.store.app.shortcuts_reminder = i == 1;
            vec![Action::Save]
        }
        "canalapp" => {
            app.store.app.beta = i == 1;
            vec![Action::Save, Action::CheckUpdate]
        }
        _ => Vec::new(),
    }
}

/// Une action des réglages de l'app.
pub fn act_app(app: &mut App, name: &str, value: &str) -> Vec<Action> {
    if let Some(a) = kybernow_ui::near::of_row(&app.near, name) {
        let l = app.near.revoke(&a);
        return app.near_do(l);
    }
    let of = |l: &[&str; 3]| l.iter().position(|k| *k == name).map(|i| i as u8);
    if let Some(i) = of(&MANAGE) { app.settings_page = "comptes"; return app.activate(Target::Setting(Setting::AccountManage(i))) }
    if let Some(i) = of(&LEAVE) { return app.activate(Target::Setting(Setting::AccountSignOut(i))) }
    // Une page de comptes s'ouvre par-dessus : on revient à sa rubrique.
    if name == "ajoutercompte" { app.settings_page = "comptes" }
    match name {
        "ajoutercompte" => app.activate(Target::Setting(Setting::AccountAdd)),
        "accueil" => app.activate(Target::Setting(Setting::WelcomeAgain)),
        "manettes" => app.activate(Target::Setting(Setting::Pads)),
        "journal" if value == "annuler" => if app.log.is_some() { app.log_done() } else { Vec::new() },
        "journal" => app.log_send(),
        "versionapp" => vec![Action::CheckUpdate],
        _ => Vec::new(),
    }
}

/// La réponse de la Station.
pub fn replied(app: &mut App, host: &str, r: Reply) {
    if let Reply::Rights(r) = r {
        if let Some(l) = app.live.get_mut(host) { l.rights = Some(r) }
        return;
    }
    let (said, again) = app.desks.entry(host.to_string()).or_default().take(r);
    if let Some(t) = said.filter(|t| !t.is_empty()) { app.toast(t) }
    // La page quittée entre-temps : rien ne se demande par-dessus ce que l'on fait.
    let here = open(app) && app.selected().is_some_and(|h| h.id == host);
    if let Some((text, path, body)) = again.filter(|_| here) { app.dialog = Some(app::Dialog::Computer { host: host.into(), text, path, body }) }
}

#[cfg(test)]
#[path = "crystal_settings_tests.rs"]
mod tests;
