//! « Votre ordinateur » dans les écrans de la 0.90 : les réglages de l'app et ceux que la Station donne ([`crate::computer`])
//! deviennent [`ComputerSettings`] ; ce que l'écran demande ([`Change`]) redevient les mêmes réglages et les mêmes actions
//! qu'avant. Les réglages de l'app : `crystal_app`. Le test Auto et les manettes en grand : `crystal_pads`.
//!
//! Rien n'est choisi ici : une ligne de l'app (`App::rows`) donne ses mots, ses choix impossibles et leur raison ; [`KEYS`] dit
//! sous quelle clé la page la montre.

use std::time::Instant;

use kybernow_ui::appli::{Change, Page, Ui, Value};
use kybernow_ui::textes::{list, tx, txv};
use kybernow_ui::vues::accueil::Title;
use kybernow_ui::vues::reglages::{Choice, Codec, ComputerSettings, Found, Guest, Image, Last, Launch, Loan, Net, Path, Picture, Preview, Rising, Row, Scope, Section, Sharing, Update, Video, Wake};
use serde_json::{Value as Json, json};

use crate::app::{self, Action, App, Confirm, HdrUi, Layout, Machine, NetKind, Online, RowKind, Screen, Setting, StationKind, StationStep, Target};
use crate::computer::{Ask, Desk};
use crate::crystal::picture_name;
use crate::i18n::tr;
use crate::model::{Host, HostSettings, Profile};

/// Ce que l'écran et l'app avaient en commun au dernier passage.
#[derive(Debug, Default)]
pub struct Seen {
    /// La page ouverte : l'ordinateur (`None` : l'app).
    page: Option<Option<String>>,
    /// Quand le QR code du journal est apparu.
    code: Option<Instant>,
}

const PROFILES: [Profile; 4] = [Profile::Jeu, Profile::Bureau, Profile::Max, Profile::Auto];
const HEIGHTS: [u32; 6] = [0, 2160, 1440, 1080, 800, 720];

/// Un réglage de l'app et sa clé dans la page.
pub const KEYS: [(Setting, &str); 25] = [
    (Setting::Profile, "profil"),
    (Setting::Codec, "codec"),
    (Setting::Bitrate, "debit"),
    (Setting::AutoRetest, "retest"),
    (Setting::Adaptive, "adaptatif"),
    (Setting::Yuv444, "couleurs"),
    (Setting::Hdr, "couleurs"),
    (Setting::Reliable, "transport"),
    (Setting::Resolution, "def"),
    (Setting::Fps, "hz"),
    (Setting::Displays, "vus"),
    (Setting::Display, "sync"),
    (Setting::KeepImage, "garder"),
    (Setting::VirtualDisplay, "ecranvirtuel"),
    (Setting::Audio, "voies"),
    (Setting::Mic, "micro"),
    (Setting::Camera, "camera"),
    (Setting::Menu, "menu"),
    (Setting::Mouse, "souris"),
    (Setting::Pen, "stylet"),
    (Setting::Immersive, "immersif"),
    (Setting::CtrlCommand, "cmd"),
    (Setting::Clipboard, "presse"),
    (Setting::Reconnect, "reconnexion"),
    (Setting::Xbox360, "xbox"),
];

/// La page est à l'écran : les réglages d'un ordinateur, ou ceux de l'app. Une console PlayStation a les siens.
pub fn open(app: &App) -> bool {
    app.screen == Screen::Settings && (app.settings_global || app.selected().is_some()) && app.selected_console().is_none_or(|_| app.settings_global)
}

// MARK: L'image

/// La règle des profils (`profile::pixel_rate_scale` du cœur, recopiée : l'interface se compile sans lui).
fn scale((w, h, hz): (u32, u32, u32)) -> f64 {
    (w as f64 * h as f64 * hz.max(1) as f64 / (3840.0 * 2160.0 * 60.0)).max(1e-9).powf(0.75).clamp(0.4, 3.0)
}

/// Le débit qu'un profil demande à ce format (`StreamSettings::for_profile` et `pyrowave_mbps` du cœur).
pub fn profile_mbps(p: Profile, codec: Codec, sharp: bool, hevc: bool, mode: (u32, u32, u32)) -> u32 {
    use kybernow_rules::limits::{PYROWAVE_MBPS, PYROWAVE_MBPS_444};
    let base = if codec == Codec::PyroWave {
        if sharp { PYROWAVE_MBPS_444 } else { PYROWAVE_MBPS }
    } else {
        let (mut base, full) = match p { Profile::Jeu => (60, false), Profile::Bureau => (90, true), _ => (300, true) };
        if full && !(sharp && hevc) { base += base / 3 }
        if !hevc { base += base / 2 }
        base
    };
    ((base as f64 * scale(mode)).round() as u32).clamp(5, 4294)
}

/// De quoi calculer l'image d'un réglage, pour la page comme pour l'aperçu de la télé.
#[derive(Clone)]
struct Eye {
    host: Host,
    machine: Machine,
    hdr: Option<HdrUi>,
    mode: (u32, u32, u32),
    /// Ici, une fenêtre se suit.
    window: bool,
}

impl Eye {
    fn of(app: &App, h: &Host) -> Eye {
        Eye { host: h.clone(), machine: app.machine.clone(), hdr: app.hdr_ui(h), mode: app.session_mode(h), window: app.multi_screens() }
    }
    /// Le format que la session prendrait (`App::codec_for`).
    fn codec(&self, st: &HostSettings) -> Codec {
        let m = &self.machine;
        let auto = (st.profile == Profile::Auto && st.codec == "auto").then(|| st.auto_view()).flatten();
        match auto.as_ref().map_or(st.codec.as_str(), |a| a.codec.as_str()) {
            "h264" => Codec::H264,
            "av1" if m.decodes("av1") && self.host.av1 => Codec::Av1,
            "pyrowave" if m.pyrowave && self.host.pyrowave => Codec::PyroWave,
            _ if m.decodes("hevc") => Codec::Hevc,
            _ => Codec::H264,
        }
    }
    fn image(&self, st: &HostSettings) -> Image {
        let codec = self.codec(st);
        let lit = st.hdr && self.hdr.as_ref().is_some_and(HdrUi::available);
        let sharp = st.yuv444 && !lit && matches!(codec, Codec::Hevc | Codec::PyroWave);
        let auto = self.auto_mbps(st, codec, sharp);
        let mbps = if st.mbps > 0 { st.mbps } else { auto };
        let (width, height, fps) = self.mode;
        Image { codec, mbps, auto_mbps: auto, colours: if lit { 2 } else { sharp as usize }, transport: (st.reliable || st.profile == Profile::Bureau) as usize, width, height, fps, window: self.window && st.follow_window }
    }
    fn auto_mbps(&self, st: &HostSettings, codec: Codec, sharp: bool) -> u32 {
        let tested = (st.profile == Profile::Auto).then(|| st.auto.as_ref()?.get("mbps")?.as_u64()).flatten();
        let most = st.encoder_max.filter(|_| codec != Codec::PyroWave).unwrap_or(u32::MAX);
        tested.map_or_else(|| profile_mbps(st.profile, codec, sharp, self.machine.decodes("hevc"), self.mode), |m| m as u32).min(most)
    }
    /// Ce que ce profil choisirait ; `None` : Auto, pas encore testé.
    fn profile(&self, p: Profile) -> Option<Choice> {
        let mut st = self.host.settings.clone();
        if p == Profile::Auto && st.auto_view().is_none() { return None }
        if p != st.profile || st.custom() { st.pick_profile(p) }
        let i = self.image(&st);
        Some(Choice { codec: i.codec, mbps: i.auto_mbps, colours: i.colours, transport: i.transport })
    }
}

/// Combien de réglages s'écartent du profil (`HostSettings::custom`).
fn changed(st: &HostSettings) -> usize {
    let (sharp, reliable) = match (st.profile, st.auto_view()) {
        (Profile::Auto, Some(a)) => (st.yuv444 != a.yuv444, st.reliable != a.reliable),
        (Profile::Auto, None) => (false, false),
        (p, _) => (st.yuv444 && p == Profile::Jeu, st.reliable && p != Profile::Bureau),
    };
    (st.codec != "auto") as usize + (st.mbps != 0) as usize + sharp as usize + reliable as usize
}

fn net(app: &App, h: &Host) -> Net {
    if app.station_via_relay(&h.id) { Net::Relay } else if app.net.kind == NetKind::Ethernet { Net::Cable } else { Net::Wifi }
}

fn picture(app: &App, h: &Host, eye: &Eye) -> Picture {
    let st = &h.settings;
    let m = &app.machine;
    let measured = st.auto.as_ref().and_then(|a| Some((a.pointer("/measures/bandwidth/mbps")?.as_f64()?.round() as u32, kybernow_ui::time::date_label(a.get("at")?.as_u64()?))));
    let network = if app.station_via_relay(&h.id) { Some("relay".to_string()) } else { app.network_name() };
    let same = st.auto_view().is_some_and(|a| a.same_network(network.as_deref()));
    Picture {
        profile: PROFILES.iter().position(|p| *p == st.profile).unwrap_or(0),
        changed: changed(st),
        profiles: PROFILES.map(|p| eye.profile(p)),
        now: eye.image(st),
        codec_by_hand: st.codec != "auto",
        mbps_by_hand: st.mbps > 0,
        net: net(app, h),
        limit: measured.filter(|_| same),
        screen: (m.display.0, m.display.1, m.refresh),
        custom: (eye.mode.0, eye.mode.1),
        pyrowave: h.pyrowave,
        sample: app.images.contains_key(&h.id).then(|| picture_name(&h.id)),
    }
}

/// L'image qu'un choix donnerait : la télé la montre avant de valider.
fn preview(eye: &Eye, console: bool) -> Preview {
    let eye = eye.clone();
    Preview(Some(std::rc::Rc::new(move |_, key, i| {
        let mut e = eye.clone();
        let mut st = e.host.settings.clone();
        match key {
            "profil" => st.pick_profile(PROFILES[i.min(3)]),
            "codec" => st.codec = CODECS[i.min(4)].into(),
            "debit" => st.mbps = i as u32,
            "couleurs" => (st.yuv444, st.hdr) = (i == 1, i == 2),
            "transport" => st.reliable = i == 1,
            "def" if console => {
                let (w, h) = e.machine.display;
                let to = if i == 0 { h } else { HEIGHTS[i.min(5)] };
                (e.mode.0, e.mode.1) = ((to as u64 * w as u64 / h.max(1) as u64) as u32 & !1, to);
            }
            "hz" => e.mode.2 = if i == 0 { e.machine.refresh } else { RATES[i.min(5)] },
            _ => {}
        }
        e.image(&st)
    })))
}

const CODECS: [&str; 5] = ["auto", "hevc", "h264", "av1", "pyrowave"];
const RATES: [u32; 6] = [0, 30, 60, 90, 120, 144];

// MARK: Les lignes

/// Une ligne de l'app dans la page : ses mots et ses choix sont les siens, son nom celui du catalogue s'il y est.
pub fn line(r: &app::Row, key: &'static str, own: bool) -> Row {
    let row = match &r.kind {
        RowKind::Choice { options, current, disabled, .. } => {
            let mut row = Row::choice(key, *current).values(options.clone());
            for (i, _) in disabled.iter().enumerate().filter(|d| *d.1) { row = row.refuse(i, tr("Pas sur cet appareil.", "Not on this device.")) }
            row
        }
        RowKind::Toggle(on) => Row::switch(key, *on),
        RowKind::Info(v) => Row::fixed(key, v.clone()),
        RowKind::Action(t) | RowKind::Button { text: t, .. } => Row::action(key).values(vec![t.clone()]),
    }
    .off(!r.enabled);
    if own { row.named(r.label.clone(), r.hint.clone()) } else { Row { help: Some(r.hint.clone()).filter(|h| !h.is_empty()), ..row } }
}

/// Les réglages d'un ordinateur que l'app garde, tels qu'elle les dit.
pub struct Lines(pub Vec<app::Row>);

impl Lines {
    pub fn get(&self, s: Setting) -> Option<&app::Row> {
        self.0.iter().find(|r| r.setting == s)
    }
    /// Au catalogue, avec l'aide de l'app quand elle dit ce que sait cet appareil.
    fn line(&self, s: Setting, key: &'static str) -> Option<Row> {
        self.get(s).map(|r| line(r, key, false))
    }
    fn own(&self, s: Setting, key: &'static str) -> Option<Row> {
        self.get(s).map(|r| line(r, key, true))
    }
    /// Au catalogue, aide comprise.
    fn plain(&self, s: Setting, key: &'static str) -> Option<Row> {
        self.line(s, key).map(|r| Row { help: None, ..r })
    }
}

fn at(l: &[&str], v: &str) -> usize {
    l.iter().position(|x| *x == v).unwrap_or(0)
}
pub fn part(key: &'static str, icon: &'static str, scope: Scope, rows: Vec<Option<Row>>) -> Section {
    Section { key, icon, scope, rows: rows.into_iter().flatten().collect(), ..Section::default() }
}

fn image_rows(app: &App, h: &Host, l: &Lines, p: &Picture, console: bool) -> Vec<Option<Row>> {
    let (st, m) = (&h.settings, &app.machine);
    // Le format : tous se lisent, ceux qui ne vont pas disent pourquoi.
    let mut formats = Row::choice("codec", at(&CODECS, &st.codec)).values(["Auto", "HEVC", "H.264", "AV1", "PyroWave"].map(String::from).to_vec());
    let here = tr("Cet appareil ne le décode pas.", "This device can't decode it.");
    let there = txv("settings.formats.pyroNon", &[("n", &h.name), ("lemoi", here_name())]);
    if !m.decodes("hevc") { formats = formats.refuse(1, here) }
    if !m.decodes("av1") { formats = formats.refuse(3, here) } else if !h.av1 { formats = formats.refuse(3, tx("settings.formats.av1Non")) }
    if !m.pyrowave { formats = formats.refuse(4, here) } else if !h.pyrowave { formats = formats.refuse(4, there) }
    let (_, most) = kybernow_rules::limits::manual_mbps(kybernow_rules::limits::Device::Computer, p.now.codec == Codec::PyroWave);
    let mut colours = Row::choice("couleurs", p.now.colours);
    if !matches!(p.now.codec, Codec::Hevc | Codec::PyroWave) { colours = colours.refuse(1, tr("Le texte net demande le HEVC.", "Sharp text needs HEVC.")) }
    match app.hdr_ui(h) {
        None => colours = colours.refuse(2, tr("Cet écran n'est pas en HDR.", "This screen isn't in HDR.")),
        Some(u) if !u.available() => colours = colours.refuse(2, u.help()),
        _ => {}
    }
    // Sur une console, une hauteur dans la liste ; au bureau, une définition se tape.
    let size = if console { l.plain(Setting::Resolution, "def").map(|r| Row { help: l.get(Setting::Resolution).map(|r| r.hint.clone()), ..r }) } else {
        let (_, dh) = m.display;
        let on = match st.resolution { _ if app.follows_window(h) => 3, 0 => 0, 2160 if dh > 2160 && st.resolution_width == 0 => 1, _ => 2 };
        let r = Row::choice("def", on);
        Some(if dh <= 2160 { r.refuse(1, tr("Cet écran ne dépasse pas la 4K.", "This screen doesn't go beyond 4K.")) } else { r })
    };
    let rate = l.get(Setting::Fps).map(|r| {
        let mut row = line(r, "hz", false);
        let mut words = vec![tx("settings.value.hz.0").to_string()];
        words.extend(RATES[1..].iter().map(u32::to_string));
        row = row.values(words);
        row
    });
    let screens = l.line(Setting::Displays, "vus");
    vec![
        console.then(|| {
            let row = Row::choice("profil", p.profile);
            if p.changed > 0 { row.named(tx("settings.tv.profile"), txv("settings.profils.depuis", &[("p", tx(&format!("settings.profils.noms.{}", p.profile)))])) } else { row }
        }),
        Some(formats),
        Some(Row::slider("debit", p.now.mbps, most)),
        l.own(Setting::AutoRetest, "retest").filter(|_| console),
        l.line(Setting::Adaptive, "adaptatif"),
        Some(colours),
        Some(Row::choice("transport", st.reliable as usize)),
        size,
        rate,
        screens,
        l.line(Setting::Display, "sync"),
        l.plain(Setting::KeepImage, "garder"),
        l.own(Setting::VirtualDisplay, "ecranvirtuel"),
    ]
}

pub fn here_name() -> &'static str {
    tr("cet appareil", "this device")
}

/// Une ligne que cette version de l'app ajoute aux maquettes.
fn fact(key: &'static str, name: &str, v: impl Into<String>) -> Option<Row> {
    let v = v.into();
    (!v.is_empty()).then(|| Row::fixed(key, v).named(name, ""))
}

// MARK: Ce que la Station donne

fn bytes(n: f64) -> String {
    let g = n / 1e9;
    let (v, u) = if g >= 1.0 { (g, tr("Go", "GB")) } else { (n / 1e6, tr("Mo", "MB")) };
    format!("{} {u}", kybernow_ui::i18n::decimal(v, (v < 10.0) as usize))
}

fn choice(d: &Desk, key: &'static str, place: &str, l: &[&str]) -> Option<Row> {
    d.has(place).then(|| Row::choice(key, at(l, d.text(place))))
}
fn switch(d: &Desk, key: &'static str, place: &str) -> Option<Row> {
    d.has(place).then(|| Row::switch(key, d.on(place)))
}
const TRIGGERS: [&str; 3] = ["apps", "all", "off"];
const FOLLOWS: [&str; 2] = ["follow", "restore"];
const GAMMAS: [&str; 2] = ["2.2", "srgb"];
const QUALITIES: [&str; 3] = ["standard", "hd", "studio"];
const SEEN_BY_GUESTS: [&str; 3] = ["none", "favourites", "home"];
const DURATIONS: [Option<u64>; 4] = [Some(3600), Some(7200), Some(14400), None];
const KEPT: [u64; 4] = [7, 30, 90, 0];
const CHANNELS: [&str; 2] = ["stable", "beta"];
const ROLES: [&str; 3] = ["spectator", "player", "kbm"];

/// Les ordinateurs qui peuvent réveiller celui-ci.
fn wakers(d: &Desk) -> Vec<(String, String)> {
    let t = |v: &Json, k: &str| v[k].as_str().unwrap_or("").to_string();
    d.list("waking.computers").iter().filter(|c| c["wakes_this"] == true).map(|c| (t(c, "id"), t(c, "name"))).collect()
}

fn station_sections(app: &App, h: &Host, d: &Desk, console: bool) -> Vec<Section> {
    let pc = Scope::Computer;
    let sleeper = sleeper(app, h);
    let mut l = vec![
        part("ecrans", "ecran", pc, vec![
            choice(d, "virtuel", "screen.trigger", &TRIGGERS).map(Row::next),
            choice(d, "jeudef", "screen.on_mode_change", &FOLLOWS),
            d.has("screen.hdr").then(|| Row::switch("hdrpc", d.text("screen.hdr") != "never")),
            choice(d, "gamma", "screen.hdr_desktop_gamma", &GAMMAS),
            choice(d, "sonpc", "sound.trigger", &TRIGGERS).map(Row::next),
            choice(d, "qualite", "sound.quality", &QUALITIES),
            d.has("screen").then(|| { let mut r = Row::action("essai"); if d.busy == Some("essai") { r.control = kybernow_ui::vues::reglages::Control::Action { names: Vec::new(), busy: Some(0) } } r }),
        ]),
        part("veille", "power", pc, vec![
            d.read().then(|| {
                let armed = h.wake.iter().any(|w| w.armed != Some(false));
                let said = tx(if armed { "settings.value.reveil.0" } else { "settings.value.reveil.1" });
                Row::fixed("reveil", said)
            }),
            d.has("waking").then(|| {
                let l = wakers(d);
                let on = l.iter().position(|w| w.0 == d.text("waking.by")).map_or(0, |i| i + 1);
                let mut names = vec![tx("settings.value.reveilpar.0").to_string()];
                names.extend(l.into_iter().map(|w| w.1));
                Row::choice("reveilpar", on).values(names)
            }),
            switch(d, "reveille", "waking.others"),
            (d.has("waking") && sleeper.is_some()).then(|| Row::action("essaireveil")),
            switch(d, "eveille", "awake.session"),
            d.has("idle").then(|| {
                let all: Vec<u64> = d.list("idle.choices").iter().filter_map(Json::as_u64).collect();
                let words = all.iter().map(|m| if *m == 0 { tx("settings.value.inactives.0").to_string() } else { format!("{m}\u{a0}min") }).collect();
                Row::choice("inactives", all.iter().position(|m| Some(*m) == d.number("idle.minutes")).unwrap_or(0)).values(words)
            }),
            switch(d, "demarrer", "startup.with_computer"),
        ]),
        part("apps", "apps", pc, {
            let mine = launches(app, d).into_iter().next();
            let first = !console || mine.as_ref().is_some_and(|l| l.mine);
            let ready = first && !d.items("devices", "devices").is_empty();
            vec![
                ready.then(|| Row::choice("ouvrir", mine.as_ref().map_or(0, |l| l.app)).values(app_words(d, console))),
                ready.then(|| Row::switch("fermer", mine.as_ref().is_some_and(|l| l.close))),
                ready.then(|| Row::switch("saufbureau", mine.as_ref().is_some_and(|l| l.not_desktop))),
                switch(d, "titres", "titles.show"),
                (d.has("titles") && !console).then(|| Row::new("catalogue")),
                choice(d, "titresinv", "titles.guests", &SEEN_BY_GUESTS),
                (d.has("titles") && d.has("lend") && !console).then(|| Row::action("titrespret")),
            ]
        }),
        part("invites", "guests", pc, vec![
            switch(d, "partage", "share.enabled"),
            sharing(d).map(|_| Row::switch("parler", d.part("share")["share"]["guests_speak"] == true)),
        ]),
        part("pret", "lend", pc, if d.has("lend") && d.on("lend.available") { vec![
            switch(d, "pretok", "lend.enabled"),
            d.has("lend").then(|| Row::choice("duree", DURATIONS.iter().position(|x| *x == d.number("lend.duration")).unwrap_or(1))),
            (d.has("lend.steam") && d.on("lend.steam_found")).then(|| Row::choice("steam", d.on("lend.steam") as usize)),
            (!console).then(|| Row::new("permises")),
            Some(Row::text("prenom", Some(d.text("lend.host_name")).filter(|n| !n.is_empty()).unwrap_or(d.text("lend.host_default")))),
        ] } else { Vec::new() }),
        part("videos", "recordings", pc, vec![
            switch(d, "enreg", "recordings.allowed").map(|r| Row { help: Some(tr("Tout le monde dans la session voit qu'elle est enregistrée. Ctrl + Alt + Maj + R pour commencer.", "Everyone in the session sees that it's being recorded. Ctrl + Alt + Shift + R to start.").into()), ..r }),
            d.number("recordings.keep_days").map(|n| Row::choice("gardervid", KEPT.iter().position(|k| *k == n).unwrap_or(1))),
            d.has("recordings.folder").then(|| Row::text("dossier", d.text("recordings.folder")).named(tx("settings.setting.dossier.label"), free(d).map_or(String::new(), |f| txv("settings.setting.dossier.help", &[("place", &f)])))),
        ]),
    ];
    // Lu, une rubrique vide n'existe pas sur cette Station ; avant, elles se montrent fermées.
    if d.read() { l.retain(|s| !s.rows.is_empty()) }
    l.push(station(app, h, d, console));
    l
}

fn free(d: &Desk) -> Option<String> {
    d.part("recordings")["free"].as_f64().map(bytes)
}

/// La version, ce que l'on reçoit, redémarrer : ouvert à tout appareil qui en a le droit, même sans les réglages.
fn station(app: &App, h: &Host, d: &Desk, console: bool) -> Section {
    let live = app.live.get(&h.id);
    let known = live.and_then(|l| l.station.as_ref());
    let rights = live.and_then(|l| l.rights.as_ref());
    let version = known.map_or("", |s| s.version.as_str());
    let name = format!("KyberNow Station {version}").trim_end().to_string();
    let op = app.station_op.as_ref().filter(|o| o.host == h.id);
    let said = op.and_then(|o| match &o.step { StationStep::Done(m) | StationStep::Failed(m) => Some(m.clone()), _ => None });
    let relay = app.station_via_relay(&h.id);
    let new = known.filter(|s| s.available).and_then(|s| s.update_version.clone());
    let may = |f: fn(&crate::computer::Rights) -> bool| rights.is_none_or(f) && !relay;
    // Ce qui empêche de l'installer d'ici prend la place du bouton.
    let why = if relay { Some(app::station_via_relay_text().to_string()) } else if known.is_some_and(|s| !s.supported) { Some(app::too_old_text().into()) } else {
        match (&new, known) {
            (Some(v), Some(s)) if s.requires_setup => Some(app::requires_setup_text(v)),
            _ => rights.filter(|r| !r.update).map(|r| r.text.clone()),
        }
    };
    let row = match (&why, &new) {
        (Some(w), Some(v)) => Row::fixed("version", txv("settings.stationUpdate.dispo", &[("version", v)])).named(name, w.clone()),
        (Some(w), None) => Row::fixed("version", if known.is_some() { tx("settings.stationUpdate.ajour") } else { "" }).named(name, w.clone()),
        (None, _) => Row::action("version").named(name, said.unwrap_or_else(|| tx("settings.setting.version.help").into())),
    };
    let busy = op.is_some_and(|o| o.busy() && o.kind == StationKind::Restart) || known.is_some_and(|s| s.restarting);
    let mut restart = Row::action("relance").off(!busy && !app.station_ready(&h.id) || !may(|r| r.restart));
    // Grisé, le bouton dit pourquoi.
    if !busy {
        let why = if relay { Some(app::station_via_relay_text().to_string()) }
            else if let Some(r) = rights.filter(|r| !r.restart) { Some(if r.text.is_empty() { tr("Cet appareil n’a pas le droit de la redémarrer.", "This device isn’t allowed to restart it.").into() } else { r.text.clone() }) }
            else if known.is_some_and(|s| s.installing) || op.is_some_and(|o| o.busy()) { Some(tx("settings.stationUpdate.cours").into()) }
            else if !app.station_ready(&h.id) { Some(format!("{}.", tx("link.errors.asleep.title"))) } else { None };
        if let Some(w) = why { restart = restart.named(tx("settings.setting.relance.label"), w) }
    }
    if busy { restart.control = kybernow_ui::vues::reglages::Control::Action { names: Vec::new(), busy: Some(0) } }
    let mut rows = vec![Some(row), choice(d, "canal", "update.channel", &CHANNELS), Some(restart).filter(|_| known.is_none_or(|s| s.supported))];
    // Une console n'a pas de fiche : ce que l'on sait de l'ordinateur, Admin et le retirer sont ici.
    if console {
        rows.push(Some(Row::action("admin").icon("scan").named(tr("Ouvrir Admin", "Open Admin"), tr("Un QR code à scanner avec votre téléphone.", "A QR code to scan with your phone."))));
        let c = |k: &str| tx(&format!("settings.computerCard.{k}"));
        let [os, gpu, address, print] = facts(h);
        rows.extend([fact("systeme", c("lignes.0"), os), fact("carte", c("lignes.1"), gpu), fact("adresse", c("lignes.2"), address), fact("empreinte", c("lignes.3"), print)]);
        for (i, (k, v)) in more_facts(app, h).into_iter().enumerate() { rows.push(fact(["compte", "relais"][i.min(1)], &k, v)) }
        rows.push(kept(app, h).is_none().then(|| Row::action("retirer").icon("corbeille").named(c("retirer"), txv("settings.computerCard.retirerT", &[("lemoi", here_name())])).values(vec![c("oui").into()])));
    }
    part("maj", "update", Scope::Computer, rows)
}

fn facts(h: &Host) -> [String; 4] {
    let print = h.fingerprint.as_deref().map(kybernow_rules::fingerprint::short).unwrap_or_default();
    [h.os.clone().unwrap_or_default(), h.gpu.clone().unwrap_or_default(), if h.address.is_empty() { String::new() } else { format!("{}:{}", kybernow_rules::address::host_for_url(&h.address), h.port) }, print]
}
/// Le compte qui donne l'accès.
fn more_facts(app: &App, h: &Host) -> Vec<(String, String)> {
    if let Some(link) = app.store.account_host(&h.id) {
        let who = app.store.account(&link.account).map(|a| a.label()).unwrap_or_default();
        return vec![(tr("Compte KyberNow", "KyberNow account").into(), who), (tr("Relais", "Relay").into(), crate::model::relay_label(&link.relay))];
    }
    if h.user.is_empty() { Vec::new() } else { vec![(tr("Compte", "Account").into(), h.user.clone())] }
}
/// Un ordinateur d'un compte KyberNow quitte l'appareil avec le compte, pas d'ici.
fn kept(app: &App, h: &Host) -> Option<String> {
    app.store.account_host(&h.id).map(|_| tr("Il vient de votre compte KyberNow, et quitte cet appareil avec lui (Réglages de l'app, Comptes).", "It comes from your KyberNow account, and leaves this device with it (App settings, Accounts).").into())
}

/// Les noms proposés d'abord : aucune app, deux suggestions de la Station, puis toutes les autres.
fn app_words(d: &Desk, console: bool) -> Vec<String> {
    let l = list("settings.apps.liste");
    let mut w = vec![l[0].to_string()];
    w.extend(d.items("apps", "suggestions").iter().take(2).filter_map(|a| a["name"].as_str().map(String::from)));
    if !console { w.push(l[3].to_string()) }
    w
}
/// Toutes les apps que la Station sait ouvrir.
fn catalogue(d: &Desk) -> Vec<&Json> {
    d.items("apps", "suggestions").iter().chain(d.items("apps", "apps")).collect()
}

/// L'app au début de la session de chaque appareil ; celui-ci d'abord.
fn launches(app: &App, d: &Desk) -> Vec<Launch> {
    let first: Vec<&str> = d.items("apps", "suggestions").iter().take(2).filter_map(|a| a["target"].as_str()).collect();
    let mut l: Vec<Launch> = d
        .items("devices", "devices")
        .iter()
        .map(|x| {
            let t = |k: &str| x[k].as_str().unwrap_or("").to_string();
            let w = &x["launch"];
            let near = w["target"].as_str().and_then(|t| first.iter().position(|f| *f == t));
            Launch {
                kind: match t("kind").as_str() { "phone" | "android" | "ios" => "phone", "tablet" | "ipad" => "tablet", "tv" | "tvos" | "webos" | "androidtv" => "tv", _ => "laptop" }.into(),
                mine: t("name") == app.device_name,
                name: t("name"),
                app: if w.is_null() { 0 } else { near.map_or(first.len() + 1, |i| i + 1) },
                other: w["name"].as_str().filter(|_| near.is_none()).map(String::from),
                close: w["close_at_end"] == true,
                not_desktop: w["skip_desktop"] == true,
            }
        })
        .collect();
    l.sort_by_key(|x| !x.mine);
    l
}
/// L'appareil au même rang dans la réponse de la Station.
fn device<'a>(app: &App, d: &'a Desk, i: usize) -> Option<&'a Json> {
    let mut l: Vec<&Json> = d.items("devices", "devices").iter().collect();
    l.sort_by_key(|x| x["name"].as_str() != Some(&app.device_name));
    l.get(i).copied()
}

fn found(app: &App, h: &Host, d: &Desk) -> Vec<Found> {
    let known = app.titles.get(&h.id);
    d.items("titles", "titles")
        .iter()
        .map(|t| {
            let s = |k: &str| t[k].as_str().unwrap_or("").to_string();
            let r = known.and_then(|l| l.iter().find(|r| r.id == s("id")));
            let initials = s("name").split_whitespace().filter_map(|w| w.chars().next()).take(2).collect::<String>().to_uppercase();
            Found {
                title: Title { id: s("id"), name: s("name"), source: s("source"), app: t["kind"] == "app", favourite: t["favourite"] == true, cover: r.and_then(|r| r.image.clone()), initials: r.map_or(initials, |r| r.initials.clone()), tone: r.map_or(0, |r| r.tone), when: String::new() },
                source: s("source"),
                shown: t["shown"] == true,
            }
        })
        .collect()
}

/// Le partage ouvert. Celui d'un « Regarder » n'a pas de code à donner.
fn sharing(d: &Desk) -> Option<Sharing> {
    let s = &d.part("share")["share"];
    if s["open"] != true || !s["watch"].is_null() { return None }
    let t = |v: &Json, k: &str| v[k].as_str().unwrap_or("").to_string();
    let l = s["guests"].as_array().map_or(&[][..], Vec::as_slice);
    Some(Sharing {
        code: t(s, "code"),
        copied: d.busy == Some("copie"),
        request: l.iter().find(|g| g["pending"] == true).map(|g| (t(g, "name"), [t(g, "device"), tr("demande à entrer", "asks to join").into()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "))),
        guests: entered(d).map(|g| Guest { name: t(g, "name"), detail: t(g, "device"), role: ROLES.iter().position(|r| *r == t(g, "role")).unwrap_or(2) }).collect(),
    })
}
fn entered(d: &Desk) -> impl Iterator<Item = &Json> {
    d.part("share")["share"]["guests"].as_array().into_iter().flatten().filter(|g| g["pending"] != true)
}
fn asking(d: &Desk) -> Option<String> {
    d.part("share")["share"]["guests"].as_array()?.iter().find(|g| g["pending"] == true)?["id"].as_str().map(String::from)
}

fn loan(app: &App, h: &Host, d: &Desk) -> Loan {
    let names = |l: &[Json]| l.iter().filter_map(|a| a["name"].as_str().map(String::from)).collect::<Vec<_>>();
    let apps = names(d.list("lend.apps"));
    let view = app.live.get(&h.id).and_then(|l| l.lend_view.as_ref()).filter(|v| v.lent());
    let mut week: [Option<(String, u8, u8)>; 7] = Default::default();
    for f in d.items("friends", "friends").iter().filter(|f| f["enabled"] != false) {
        for s in f["slots"].as_array().into_iter().flatten() {
            let hour = |k: &str| s[k].as_str().and_then(|t| t.split(':').next()?.parse::<u8>().ok()).unwrap_or(0);
            let (a, b) = (hour("start"), hour("end"));
            for day in s["days"].as_array().into_iter().flatten().filter_map(Json::as_u64) {
                if let Some(x @ None) = week.get_mut(day as usize) { *x = Some((f["name"].as_str().unwrap_or("").into(), a.max(8), if b <= a { 24 } else { b }.max(a.max(8)))) }
            }
        }
    }
    Loan {
        lent: view.map(|v| (v.lent_line().unwrap_or_default(), String::new())),
        more: catalogue(d).into_iter().filter_map(|a| a["name"].as_str()).filter(|n| !apps.iter().any(|a| a == n)).map(String::from).collect(),
        apps,
        week,
    }
}

fn videos(d: &Desk) -> Vec<Video> {
    d.items("recordings", "files")
        .iter()
        .filter(|f| f["in_progress"] != true)
        .map(|f| {
            let name = f["name"].as_str().unwrap_or("").to_string();
            let at = f["modified"].as_u64().unwrap_or(0);
            let detail = match d.downloads.get(&name) {
                Some(Some(p)) => format!("{} {}\u{a0}%", tr("Téléchargement\u{202f}:", "Downloading:"), (p * 100.0).round()),
                Some(None) => tr("En attente du réseau…", "Waiting for the network…").into(),
                None => [f["duration_ms"].as_u64().map(|m| lasted(m / 1000)), f["size"].as_f64().map(bytes)].into_iter().flatten().collect::<Vec<_>>().join(" · "),
            };
            Video { id: name, when: format!("{}, {}", kybernow_ui::time::relative_day(at), kybernow_ui::time::hour_label(at)), detail, picture: None }
        })
        .collect()
}

/// « 42 min », « 1 h 12 », « 40 s ».
fn lasted(s: u64) -> String {
    let m = s / 60;
    if m >= 60 { format!("{} h {:02}", m / 60, m % 60) } else if m == 0 { format!("{s} s") } else { format!("{m} min") }
}

// MARK: Le réveil

/// Un autre ordinateur qui dort, que l'on peut réveiller d'ici.
fn sleeper<'a>(app: &'a App, h: &Host) -> Option<&'a Host> {
    let off = |x: &&Host| app.live.get(&x.id).is_some_and(|l| l.online == Online::Offline);
    let tried = app.waking.as_ref().map(|w| w.0.as_str()).or(app.wake_note.as_ref().map(|n| n.0.as_str()));
    app.store.hosts.iter().find(|x| Some(x.id.as_str()) == tried && x.id != h.id).or_else(|| app.store.hosts.iter().filter(off).find(|x| x.id != h.id && x.can_wake()))
}
fn rising(app: &App, h: &Host, by: Option<(String, String)>) -> Wake {
    let off = app.live.get(&h.id).is_none_or(|l| l.online == Online::Offline);
    let note = app.wake_note.as_ref().filter(|n| n.0 == h.id);
    let state = match (off, app.is_waking(&h.id), note.is_some()) {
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

// MARK: L'ordinateur

/// Tout ce que la page montre de cet ordinateur.
pub fn computer(app: &App, h: &Host) -> ComputerSettings {
    use app::Section as S;
    let console = app.layout.console();
    let eye = Eye::of(app, h);
    let p = picture(app, h, &eye);
    let none = Desk::default();
    let d = app.desks.get(&h.id).unwrap_or(&none);
    let live = app.live.get(&h.id);
    let rights = live.and_then(|l| l.rights.as_ref());
    let away = !matches!(live.map(|l| l.online), Some(Online::Online | Online::Away));
    let l = Lines([S::Profile, S::Picture, S::Sound, S::Controls, S::Network].into_iter().flat_map(|s| app.rows(s)).collect());
    let me = Scope::Device;
    let direct = direct_allowed(app, h);
    let mut sections = vec![
        part("image", "image", me, image_rows(app, h, &l, &p, console)),
        part("son", "sound", me, vec![l.line(Setting::Audio, "voies"), l.plain(Setting::Mic, "micro"), l.line(Setting::Camera, "camera")]),
        part("commandes", "pad", me, vec![
            l.line(Setting::Menu, "menu"),
            l.line(Setting::Mouse, "souris"),
            l.line(Setting::Pen, "stylet"),
            l.line(Setting::Immersive, "immersif"),
            l.own(Setting::CtrlCommand, "cmd"),
            l.own(Setting::Xbox360, "xbox"),
            l.own(Setting::Combo, "combo"),
            l.plain(Setting::Clipboard, "presse"),
        ]),
        part("connexion", "route", me, vec![
            (!console).then(|| Row::new("chemin")),
            // Absente face à une Station d'avant ; grisée, avec la raison, si Admin ne l'autorise pas.
            direct.map(|ok| Row::switch("directe", h.settings.direct && ok)),
            (!console && h.relay.is_some()).then(|| Row::new("invrelais")),
            l.plain(Setting::Reconnect, "reconnexion"),
// Au bureau, une session mesurée a sa règle ; ailleurs, ou sans mesure, elle se lit.
            h.last.as_ref().filter(|x| console || x.median <= 0.0).and_then(|x| fact("derniere", tr("Dernière session", "Last session"), [(x.median > 0.0).then(|| format!("{} ms", crate::i18n::decimal(x.median, 1))), Some(lasted(x.seconds)), Some(kybernow_ui::time::relative_day(x.at))].into_iter().flatten().collect::<Vec<_>>().join(" · "))),
            h.last.as_ref().and_then(|x| fact("recue", tr("Image reçue à la dernière session", "Picture received in the last session"), x.transmitted())),
            Some(Row::text("mac", h.mac.clone().unwrap_or_default())).map(|r| { let w = l.get(Setting::WakeMac); r.named(w.map_or(String::new(), |w| w.label.clone()), w.map_or(String::new(), |w| w.hint.clone())) }),
        ]),
    ];
    sections.extend(station_sections(app, h, d, console));
    // Pourquoi ses réglages sont fermés, quand ce n'est pas le droit de cet appareil qui manque.
    let silent = || (txv("settings.notAnswering", &[("n", &h.name)]), d.failed.clone().unwrap_or_default());
    let manque = || tx("settings.trust.manque").to_string();
    let closed = match rights {
        None if d.failed.is_some() => Some(silent()),
        None => Some((tr("Lecture des réglages…", "Reading the settings…").to_string(), String::new())),
        Some(r) => match r.kind.as_str() {
            "lent" => Some((live.and_then(|l| l.lend_view.as_ref()).and_then(|v| v.lent_line()).unwrap_or_else(manque), r.text.clone())),
            "station_too_old" => Some((tr("KyberNow Station est trop ancienne", "KyberNow Station is too old").into(), r.text.clone())),
            "invited" => Some((manque(), r.text.clone())),
            "open" if d.read() => None,
            "open" if d.failed.is_some() => Some(silent()),
            "open" => Some((tr("Lecture des réglages…", "Reading the settings…").into(), String::new())),
            _ => None,
        },
    };
    let release = app.station_op.as_ref().filter(|o| o.host == h.id && o.busy() && o.kind == StationKind::Update).map(|_| Update::Running).unwrap_or_else(|| match live.and_then(|l| l.station.as_ref()) {
        Some(s) if s.installing => Update::Running,
        _ if d.busy == Some("version") => Update::Checking,
        Some(s) => s.installable_version().map_or(Update::UpToDate, |v| Update::Ready(v.to_string())),
        None => Update::UpToDate,
    });
    let friend = d.items("friends", "friends").first().and_then(|f| f["name"].as_str()).unwrap_or("");
    let by = wakers(d).into_iter().next().unwrap_or_else(|| (String::new(), app.device_name.clone()));
    ComputerSettings {
        sections,
        vars: vec![
            ("nom", h.name.clone()),
            ("personne", Some(d.text("lend.host_name")).filter(|n| !n.is_empty()).unwrap_or(d.text("lend.host_default")).to_string()),
            ("ami", friend.to_string()),
            ("place", free(d).unwrap_or_default()),
            ("version", live.and_then(|l| l.station.as_ref()).map_or(String::new(), |s| s.version.clone())),
        ],
        trusted: rights.is_some_and(|r| r.open()) && d.read(),
        closed,
        open_anyway: vec!["maj"],
        preview: preview(&eye, console),
        picture: p,
        path: if app.station_via_relay(&h.id) { Path::Relay } else { Path::Local },
        relay: h.relay.as_ref().map_or(String::new(), |r| crate::model::relay_label(&r.server)),
        direct_allowed: direct == Some(true) || direct_grant(app, h),
        last: h.last.as_ref().filter(|x| x.median > 0.0).map(|x| Last { when: format!("{}, {}", kybernow_ui::time::relative_day(x.at), lasted(x.seconds)), median: x.median as f32, p95: x.p95.max(x.median) as f32, steps: [0.0; 6] }),
        pad_driver: false,
        neighbour: (!away && d.has("waking")).then(|| sleeper(app, h)).flatten().map(|x| rising(app, x, Some((h.id.clone(), h.name.clone())))),
        asleep: away.then(|| rising(app, h, Some(by))),
        launches: launches(app, d),
        choices: catalogue(d).into_iter().filter_map(|a| a["name"].as_str().map(String::from)).collect(),
        found: found(app, h, d),
        sharing: sharing(d),
        loan: loan(app, h, d),
        videos: videos(d),
        update: release,
        versions: (live.and_then(|l| l.station.as_ref()).map_or(String::new(), |s| s.version.clone()), app.version.into()),
        facts: facts(h),
        more_facts: more_facts(app, h),
        kept: kept(app, h),
        ..ComputerSettings::default()
    }
}

// MARK: L'écran suit l'app

/// Une rubrique de l'app, sous sa clé dans la page.
pub fn page_of(s: app::Section) -> &'static str {
    use app::Section as S;
    match s {
        S::Sound => "son",
        S::Controls => "commandes",
        // De l'accueil, « Réveil » mène à la veille.
        S::Network => "veille",
        S::Station => "maj",
        S::Titles => "apps",
        S::Statistics => "fiche",
        S::Accounts => "comptes",
        S::Shortcuts => "raccourcis",
        S::Gamepads => "appareil",
        S::App => "general",
        _ => "",
    }
}
/// La rubrique où s'ouvrir. Sans la fiche au salon, et « Comptes » n'a pas la même clé sur une console.
fn section(app: &App) -> &'static str {
    match (app.settings_page, app.layout) {
        ("comptes", Layout::Handheld) => "compte",
        ("fiche", Layout::Handheld | Layout::Tv) => "maj",
        (k, _) => k,
    }
}

/// Vrai : une page de réglages a l'écran.
pub fn sync(ui: &mut Ui, app: &App, seen: &mut Seen) -> bool {
    if !open(app) {
        if seen.page.take().is_some() && ui.mode == kybernow_ui::appli::Mode::Settings {
            ui.close_settings();
            ui.orders.retain(|o| !matches!(o, kybernow_ui::appli::Order::Settings(_)));
        }
        return false;
    }
    let host = (!app.settings_global).then(|| app.selected().map(|h| h.id.clone())).flatten();
    if seen.page.as_ref() != Some(&host) || ui.mode != kybernow_ui::appli::Mode::Settings {
        let at = section(app);
        let page = match &host { Some(id) => Page::Computer(id.clone(), at), None => Page::App(at) };
        if ui.open_settings(page) { seen.page = Some(host) }
        ui.orders.retain(|o| !matches!(o, kybernow_ui::appli::Order::Settings(Change::Opened { .. })));
    }
    crate::crystal_app::log(ui, app, &mut seen.code);
    true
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

/// Admin permet-il la connexion directe (docs/connexion-directe.md) ? `None` : une Station d'avant, rien à montrer.
fn direct_allowed(app: &App, h: &Host) -> Option<bool> {
    let said = app.live.get(&h.id)?.rights.as_ref()?.direct?;
    Some(said || app.desks.get(&h.id).is_some_and(|d| d.on("away.direct")))
}
/// Cet appareil peut-il l'autoriser lui-même ?
fn direct_grant(app: &App, h: &Host) -> bool {
    app.live.get(&h.id).and_then(|l| l.rights.as_ref()).is_some_and(|r| r.open()) && app.desks.get(&h.id).is_some_and(|d| d.on("away.remote_access"))
}

/// Bascule un réglage de l'app, s'il n'y est pas déjà.
pub fn flip(app: &mut App, section: app::Section, s: Setting, want: bool) -> Vec<Action> {
    let now = app.rows(section).into_iter().find(|r| r.setting == s).and_then(|r| if let RowKind::Toggle(on) = r.kind { Some(on) } else { None });
    if now == Some(!want) { app.choose(s, usize::MAX) } else { Vec::new() }
}

fn put(app: &mut App, id: &str, route: &str, body: Json, place: &str, value: Json) -> Vec<Action> {
    let ask = app.desks.entry(id.to_string()).or_default().put(route, body, place, value);
    vec![Action::Computer { host: id.to_string(), ask }]
}
fn call(id: &str, method: &'static str, path: String, body: Option<Json>) -> Vec<Action> {
    vec![Action::Computer { host: id.to_string(), ask: Ask::Call { method, path, body } }]
}

pub fn select(app: &mut App, id: &str) {
    if app.store.selected.as_deref() != Some(id) { app.store.selected = Some(id.to_string()) }
}

/// Un réglage de cet ordinateur change.
pub fn set(app: &mut App, id: &str, key: &str, v: &Value) -> Vec<Action> {
    use app::Section as S;
    select(app, id);
    let console = app.layout.console();
    let i = match v { Value::Number(n) => *n, Value::For { value, .. } => *value, _ => 0 };
    let on = i == 1;
    let save = || vec![Action::Save];
    let station = |app: &mut App, route: &str, field: &str, place: &str, to: Json| put(app, id, route, json!({ field: to.clone() }), place, to);
    if let Value::For { device: n, value, other } = v { return launch(app, id, key, *n, *value, other.as_deref()) }
    match key {
        "profil" => {
            if *v == Value::Auto {
                let Some(p) = app.store.host(id).map(|h| h.settings.profile) else { return Vec::new() };
                app.set_profile(id, p);
                return save();
            }
            app.choose_profile(id, PROFILES[i.min(3)])
        }
        "codec" => app.choose(Setting::Codec, i),
        "debit" => {
            let wave = app.store.host(id).is_some_and(|h| app.codec_for(h) == "pyrowave");
            let Some(h) = app.store.host_mut(id) else { return Vec::new() };
            h.settings.mbps = if *v == Value::Auto { 0 } else { kybernow_rules::limits::clamp_manual_mbps(i as u32, kybernow_rules::limits::Device::Computer, wave) };
            save()
        }
        "couleurs" => {
            let lit = app.store.host(id).and_then(|h| app.hdr_ui(h)).is_some_and(|u| u.available());
            let Some(h) = app.store.host_mut(id) else { return Vec::new() };
            h.settings.yuv444 = i == 1;
            // Sur un écran ordinaire, le choix du HDR reste pour le jour où l'écran le permet.
            if lit { h.settings.hdr = i == 2 }
            save()
        }
        "def" if console => app.choose(Setting::Resolution, i),
        "def" => match i {
            0 | 1 => app.choose(Setting::Resolution, i),
            3 => {
                let Some(h) = app.store.host_mut(id) else { return Vec::new() };
                h.settings.follow();
                save()
            }
            _ => { let Some((w, h)) = app.store.host(id).map(|h| app.session_mode(h)).map(|m| (m.0, m.1)) else { return Vec::new() }; size(app, id, w, h) }
        },
        "taille" => if let Value::Size(w, h) = v { size(app, id, *w, *h) } else { Vec::new() },
        "nom" => {
            let (Value::Text(t), Some(h)) = (v, app.store.host_mut(id)) else { return Vec::new() };
            h.name = t.clone();
            save()
        }
        "teinte" => {
            let (Value::Text(t), Some(h)) = (v, app.store.host_mut(id)) else { return Vec::new() };
            h.tint = t.clone();
            save()
        }
        "mac" => if let Value::Text(t) = v { mac(app, id, t) } else { Vec::new() },
        "adaptatif" => flip(app, S::Picture, Setting::Adaptive, on),
        "garder" => flip(app, S::Picture, Setting::KeepImage, on),
        "ecranvirtuel" => flip(app, S::Picture, Setting::VirtualDisplay, on),
        "micro" => flip(app, S::Sound, Setting::Mic, on),
        "cmd" => flip(app, S::Controls, Setting::CtrlCommand, on),
        "combo" => flip(app, S::Controls, Setting::Combo, on),
        "presse" => flip(app, S::Controls, Setting::Clipboard, on),
        "directe" => {
            let Some(h) = app.store.host(id) else { return Vec::new() };
            let grant = on && direct_allowed(app, h) == Some(false) && direct_grant(app, h);
            let Some(h) = app.store.host_mut(id) else { return Vec::new() };
            h.settings.direct = on;
            let mut acts = vec![Action::Save, Action::Direct(id.to_string(), on)];
            // Un appareil de confiance l'autorise aussi dans Admin, du même geste.
            if grant { acts.extend(station(app, "away", "direct", "away.direct", json!(true))) }
            acts
        }
        "reconnexion" => flip(app, S::Network, Setting::Reconnect, on),
        // La Station.
        "virtuel" => station(app, "screen", "trigger", "screen.trigger", json!(TRIGGERS[i.min(2)])),
        "jeudef" => station(app, "screen", "on_mode_change", "screen.on_mode_change", json!(FOLLOWS[i.min(1)])),
        "hdrpc" => station(app, "screen", "hdr", "screen.hdr", json!(if on { "auto" } else { "never" })),
        "gamma" => station(app, "screen", "hdr_desktop_gamma", "screen.hdr_desktop_gamma", json!(GAMMAS[i.min(1)])),
        "sonpc" => station(app, "sound", "trigger", "sound.trigger", json!(TRIGGERS[i.min(2)])),
        "qualite" => station(app, "sound", "quality", "sound.quality", json!(QUALITIES[i.min(2)])),
        "eveille" => station(app, "awake", "session", "awake.session", json!(on)),
        "demarrer" => station(app, "startup", "with_computer", "startup.with_computer", json!(on)),
        "inactives" => {
            let Some(m) = app.desks.get(id).and_then(|d| d.list("idle.choices").get(i)?.as_u64()) else { return Vec::new() };
            station(app, "idle", "minutes", "idle.minutes", json!(m))
        }
        "reveille" => station(app, "wake/others", "enabled", "waking.others", json!(on)),
        "reveilpar" => {
            let by = i.checked_sub(1).and_then(|i| app.desks.get(id).and_then(|d| wakers(d).into_iter().nth(i))).map(|w| w.0);
            station(app, "wake/by", "computer", "waking.by", json!(by))
        }
        "titres" => station(app, "titles", "show", "titles.show", json!(on)),
        "titresinv" => station(app, "titles", "guests", "titles.guests", json!(SEEN_BY_GUESTS[i.min(2)])),
        "partage" => station(app, "share", "enabled", "share.enabled", json!(on)),
        "parler" => station(app, "share", "guests_speak", "share.guests_speak", json!(on)),
        "pretok" => station(app, "lend", "enabled", "lend.enabled", json!(on)),
        "duree" => station(app, "lend", "duration", "lend.duration", json!(DURATIONS[i.min(3)])),
        "steam" => station(app, "lend", "steam", "lend.steam", json!(on)),
        "prenom" => if let Value::Text(t) = v { station(app, "lend", "host_name", "lend.host_name", json!(t)) } else { Vec::new() },
        "enreg" => station(app, "recordings", "allowed", "recordings.allowed", json!(on)),
        "gardervid" => station(app, "recordings", "keep_days", "recordings.keep_days", json!(KEPT[i.min(3)])),
        "dossier" => if let Value::Text(t) = v { station(app, "recordings", "folder", "recordings.folder", json!(t)) } else { Vec::new() },
        "canal" => station(app, "update", "channel", "update.channel", json!(CHANNELS[i.min(1)])),
        _ => KEYS.iter().find(|k| k.1 == key).map(|k| app.choose(k.0, i)).unwrap_or_default(),
    }
}

fn size(app: &mut App, id: &str, w: u32, h: u32) -> Vec<Action> {
    let most = app.machine.max_height();
    let Some(x) = app.store.host_mut(id) else { return Vec::new() };
    // Au-delà de ce que la sortie affiche, la même forme en plus petit.
    let (w, h) = if h > most { ((w as u64 * most as u64 / h as u64) as u32 & !1, most) } else { (w, h) };
    x.settings.set_size(w, h);
    vec![Action::Save]
}

/// L'adresse MAC tapée : douze chiffres hexadécimaux, ou rien pour l'oublier.
fn mac(app: &mut App, id: &str, t: &str) -> Vec<Action> {
    let hex: Vec<char> = t.chars().filter(char::is_ascii_hexdigit).map(|c| c.to_ascii_uppercase()).collect();
    if !hex.is_empty() && hex.len() != 12 {
        app.toast(tr("Une adresse MAC a 12 chiffres et lettres de A à F.", "A MAC address has 12 digits and letters from A to F."));
        return Vec::new();
    }
    let Some(h) = app.store.host_mut(id) else { return Vec::new() };
    h.mac = (!hex.is_empty()).then(|| hex.chunks(2).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join(":"));
    vec![Action::Save]
}

/// Ce qui s'ouvre au début de la session d'un appareil.
fn launch(app: &mut App, id: &str, key: &str, n: usize, value: usize, other: Option<&str>) -> Vec<Action> {
    let Some(d) = app.desks.get(id) else { return Vec::new() };
    let Some(x) = device(app, d, n) else { return Vec::new() };
    let path = format!("apps/devices/{}", x["id"].as_str().unwrap_or(""));
    let now = &x["launch"];
    let body = |kind: &Json, target: &Json, close: bool, skip: bool| json!({ "launch": { "kind": kind, "target": target, "close_at_end": close, "skip_desktop": skip } });
    let (close, skip) = (now["close_at_end"] == true, now["skip_desktop"] == true);
    let to = match key {
        "fermer" if !now.is_null() => body(&now["kind"], &now["target"], value == 1, skip),
        "saufbureau" if !now.is_null() => body(&now["kind"], &now["target"], close, value == 1),
        "ouvrir" if value == 0 && other.is_none() => json!({ "launch": null }),
        "ouvrir" => {
            let all = catalogue(d);
            let a = match other { Some(n) => all.iter().find(|a| a["name"] == n), None => all.get(value - 1) };
            let Some(a) = a else { return Vec::new() };
            // La première app choisie garde ce que l'on fait d'habitude : fermée à la fin, rien au profil Bureau.
            body(&a["kind"], &a["target"], now.is_null() || close, now.is_null() || skip)
        }
        _ => return Vec::new(),
    };
    call(id, "PUT", path, Some(to))
}

/// Les apps permises pendant un prêt.
fn permit(app: &mut App, id: &str, change: impl FnOnce(&Desk, &mut Vec<Json>)) -> Vec<Action> {
    let Some(d) = app.desks.get(id) else { return Vec::new() };
    let mut l = d.list("lend.apps").to_vec();
    change(d, &mut l);
    let asked: Vec<Json> = l.iter().map(|a| json!({ "kind": a["kind"], "target": a["target"] })).collect();
    put(app, id, "lend", json!({ "apps": asked }), "lend.apps", json!(l))
}

/// Une action de la page d'un ordinateur.
pub fn act(ui: &mut Ui, app: &mut App, id: &str, name: &str, value: &str) -> Vec<Action> {
    select(app, id);
    let i: usize = value.parse().unwrap_or(0);
    let guest = |app: &App, i: usize| app.desks.get(id).and_then(|d| entered(d).nth(i)?["id"].as_str().map(String::from));
    match name {
        "admin" | "ami" | "creneau" => admin(app, id),
        "tester" | "retest" => app.open_autotest(id),
        "annuletest" => app.activate(Target::AutoCancel),
        "applique" => app.activate(Target::AutoApply),
        // Celui de la page, ou un voisin qui dort.
        "reveille" => {
            let who = value.split('|').next().unwrap_or(id).to_string();
            if !app.store.host(&who).is_some_and(Host::can_wake) { return Vec::new() }
            (app.waking, app.wake_note) = (Some((who.clone(), Instant::now())), None);
            vec![Action::Wake(who)]
        }
        "essaireveil" => sleeper(app, app.selected().unwrap()).map(|h| h.id.clone()).map(|who| act(ui, app, id, "reveille", &who)).unwrap_or_default(),
        "reveil" => admin(app, id),
        "essai" if i == 0 => {
            app.desks.entry(id.into()).or_default().busy = Some("essai");
            vec![Action::Computer { host: id.into(), ask: Ask::TryScreen }]
        }
        "essai" => call(id, "POST", "screen/restore".into(), None),
        // « Mettre à jour » quand une version attend, « Rechercher » sinon.
        "version" if app.station(id).is_some_and(|s| s.installable_version().is_some()) => app.choose(Setting::StationUpdate, usize::MAX),
        "version" => {
            app.desks.entry(id.into()).or_default().busy = Some("version");
            vec![Action::Computer { host: id.into(), ask: Ask::Check }]
        }
        "relance" => app.choose(Setting::StationRestart, usize::MAX),
        "partager" if app.desks.get(id).and_then(sharing).is_some() => call(id, "DELETE", "share".into(), None),
        // Un partage s'ouvre d'une session : elle passe devant, et son panneau s'ouvre.
        "partager" => match app.session_of_host(id).map(|s| s.id) {
            Some(s) => {
                let mut acts = vec![Action::ShowSession(s)];
                acts.extend(app.share_button(false));
                acts
            }
            None => {
                app.toast(tr("Connectez-vous d'abord : le partage s'ouvre pendant la session.", "Connect first: sharing starts during the session."));
                Vec::new()
            }
        },
        "nouveau" => call(id, "POST", "share/code".into(), None),
        "copier" => {
            let Some(d) = app.desks.get(id) else { return Vec::new() };
            let s = &d.part("share")["share"];
            let link = s["web"].as_str().or(s["web_local"].as_str()).or(s["link"].as_str()).or(s["code"].as_str()).unwrap_or("").to_string();
            app.toast(tx("settings.guests.copie"));
            vec![Action::CopyText(link)]
        }
        "accepte" | "refuse" => app.desks.get(id).and_then(asking).map(|g| call(id, "POST", format!("share/guest/{g}/{}", if name == "accepte" { "accept" } else { "refuse" }), None)).unwrap_or_default(),
        "sort" => guest(app, i).map(|g| call(id, "DELETE", format!("share/guest/{g}"), None)).unwrap_or_default(),
        "role" => {
            let Some((who, r)) = value.split_once('|').and_then(|(a, b)| Some((guest(app, a.parse().ok()?)?, b.parse::<usize>().ok()?))) else { return Vec::new() };
            call(id, "POST", format!("share/guest/{who}"), Some(json!({ "role": ROLES[r.min(2)] })))
        }
        // La page du prêt est celle de l'accueil.
        "preter" => {
            let lent = app.host_lent(id);
            if !lent && crate::crystal_lend::offer(app, app.selected().unwrap()).is_none() {
                app.toast(tr("Le prêt n'est pas prêt sur cet ordinateur.", "Lending isn't ready on this computer."));
                return Vec::new();
            }
            app.go(Screen::Home);
            ui.orders.push(if lent { kybernow_ui::appli::Order::TakeBack { machine: id.into() } } else { kybernow_ui::appli::Order::Command { machine: id.into(), act: "preter".into() } });
            Vec::new()
        }
        "retapp" => permit(app, id, |_, l| if i < l.len() { l.remove(i); }),
        "ajapp" => permit(app, id, |d, l| if let Some(a) = catalogue(d).into_iter().find(|a| a["name"] == value) { l.push(a.clone()) }),
        "favori" | "montrer" => {
            let Some(t) = app.desks.get(id).and_then(|d| d.items("titles", "titles").iter().find(|t| t["id"] == value)) else { return Vec::new() };
            let body = if name == "favori" { json!({ "favourite": t["favourite"] != true }) } else { json!({ "shown": t["shown"] != true }) };
            call(id, "PUT", format!("titles/{}", escaped(value)), Some(body))
        }
        "lire" | "telecharger" => {
            if !crate::computer::video_name(value) { app.toast(crate::computer::not_a_video()); return Vec::new() }
            let d = app.desks.entry(id.into()).or_default();
            if d.downloads.contains_key(value) { return Vec::new() }
            d.downloads.insert(value.into(), Some(0.0));
            vec![Action::Computer { host: id.into(), ask: Ask::Download { name: value.into(), play: name == "lire" } }]
        }
        "efface" => call(id, "DELETE", format!("recordings/files/{}", escaped(value)), None),
        "retire" => {
            let Some(name) = app.store.host(id).map(|h| h.name.clone()) else { return Vec::new() };
            // La page l'a déjà demandé.
            app.confirm = Some(Confirm::Remove { host: id.into(), name });
            app.activate(Target::ConfirmYes)
        }
        "retirer" => app.choose(Setting::Remove, usize::MAX),
        _ => Vec::new(),
    }
}

/// Une partie d'une adresse.
fn escaped(t: &str) -> String {
    t.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Admin : dans le navigateur au bureau ; ailleurs, un QR code.
fn admin(app: &mut App, id: &str) -> Vec<Action> {
    if app.admin_by_qr() {
        app.admin_code = Some(id.to_string());
        return Vec::new();
    }
    app.choose(Setting::StationAdmin, usize::MAX)
}

/// La réponse de la Station.
pub fn replied(app: &mut App, host: &str, r: crate::computer::Reply) -> Vec<Action> {
    use crate::computer::Reply;
    if let Reply::Rights(r) = r {
        if let Some(l) = app.live.get_mut(host) { l.rights = Some(r) }
        return Vec::new();
    }
    let played = match &r { Reply::Downloaded { path, play, .. } => Some((path.clone(), *play)), _ => None };
    let (said, ask) = app.desks.entry(host.to_string()).or_default().take(r);
    if let Some(t) = said { app.toast(t) }
    // La page quittée entre-temps : rien ne s'ouvre et rien ne se demande par-dessus ce que l'on fait.
    let here = open(app) && !app.settings_global && app.selected().is_some_and(|h| h.id == host);
    if let Some((text, path, body)) = ask.filter(|_| here) { app.confirm = Some(Confirm::Computer { host: host.into(), text, path, body }) }
    match played {
        Some((path, true)) if here => vec![Action::OpenUrl(path)],
        Some((path, _)) => {
            app.toast(format!("{} {path}", tr("Vidéo enregistrée\u{202f}:", "Video saved:")));
            Vec::new()
        }
        None => Vec::new(),
    }
}

#[cfg(test)]
#[path = "crystal_settings_tests.rs"]
mod tests;
