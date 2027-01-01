//! Les réglages dans la vitrine : les exemples des maquettes, et ce que répondraient le cœur et une Station. Les règles des
//! profils et du test Auto sont celles des maquettes (`computer.js`), elles-mêmes tirées du cœur.

use super::{Reply, Show};
use crate::appli::{Change, Machine, Page, Value, World};
use crate::cristal::Html;
use crate::html;
use crate::i18n::english;
use crate::textes::{tx, txv};
use crate::vues::accueil::State;
use crate::autotest::{Step, StepState};
use crate::vues::manettes::{Model, Pad, Sheet, Touch};
use crate::vues::reglages::*;
use crate::vues::reglages_salon::Handheld;
use crate::vues::reglages_tele::Log;
use crate::vues::{Place, Tint};

fn pick(fr: &str, en: &str) -> String {
    if english() { en } else { fr }.into()
}

/// Ce qu'un ordinateur sait faire.
struct Kit {
    gpu: &'static str,
    address: &'static str,
    av1: bool,
    pyrowave: bool,
    driver: bool,
    direct: bool,
}
fn kit(id: &str) -> Kit {
    let k = |gpu, address, av1, pyrowave| Kit { gpu, address, av1, pyrowave, driver: true, direct: true };
    match id {
        "studio" => k("Apple M2 Max", "192.168.1.31:8080", false, true),
        "attic" => k("Radeon RX 580", "192.168.1.40:8080", false, false),
        "montage" => Kit { driver: false, ..k("GeForce RTX 4080", "10.0.4.12:8080", true, true) },
        "station" => Kit { direct: false, ..k("RTX 5000 Ada", "10.0.4.20:8080", true, true) },
        "accueil" => k("Intel UHD 770", "10.0.4.31:8080", false, false),
        _ => k("GeForce RTX 3080", "192.168.1.24:8080", false, true),
    }
}

/// Ce qui a été choisi à la main sur un ordinateur, et ce que le test a trouvé.
#[derive(Clone, Debug, Default)]
pub(super) struct Room {
    id: String,
    codec: Option<Codec>,
    mbps: Option<u32>,
    colours: Option<usize>,
    transport: Option<usize>,
    net: Net,
    auto: Option<Choice>,
    offer: Option<Choice>,
    tested: bool,
    tries: usize,
}

fn holds(n: Net) -> u32 {
    match n { Net::Wifi => 480, Net::Cable => 2350, Net::Relay => 90 }
}
fn scale(w: u32, h: u32, hz: u32) -> f64 {
    ((w as f64 * h as f64 * hz as f64) / (3840.0 * 2160.0 * 60.0)).powf(0.75).clamp(0.4, 3.0)
}
fn screen_of(p: Place) -> (u32, u32, u32) {
    match p { Place::Desk => (2560, 1440, 120), Place::Tv => (3840, 2160, 60), Place::Deck => (1280, 800, 90) }
}
const CODECS: [Codec; 4] = [Codec::Hevc, Codec::H264, Codec::Av1, Codec::PyroWave];

/// La définition et la fréquence demandées.
fn mode(s: &ComputerSettings) -> (u32, u32, u32, bool) {
    let (mut w, mut h, hz) = s.picture.screen;
    let def = s.at("def");
    match def {
        2 => (w, h) = s.picture.custom,
        1 if w > 3840 => (w, h) = (3840, (h as f64 * 3840.0 / w as f64).round() as u32),
        3 => (w, h) = (1720, 968),
        _ => {}
    }
    (w, h, match s.at("hz") { 1 => 60, 2 => 30, _ => hz }, def == 3)
}
/// Ce que choisit un profil.
fn of_profile(p: usize, r: &Room, s: &ComputerSettings) -> Choice {
    let (w, h, hz, _) = mode(s);
    let e = scale(w, h, hz);
    let mut c = if p == 3 {
        r.auto.unwrap_or(Choice { codec: Codec::Hevc, mbps: (60.0 * e) as u32, colours: 2, transport: 0 })
    } else {
        let codec = if p == 2 && r.net == Net::Cable && s.picture.pyrowave { Codec::PyroWave } else { Codec::Hevc };
        Choice { codec, mbps: ([60.0, 90.0, 300.0][p] * e).round() as u32, colours: if p == 1 { 1 } else { 2 }, transport: (p == 1) as usize }
    };
    if c.codec == Codec::PyroWave { c.mbps = (if c.colours == 1 { 1200.0 } else { 800.0 } * e).round() as u32 }
    c
}
/// Le test : PyroWave demande un câble et un bit et demi par point ; le texte net cède au HDR.
fn result(net: Net, k: &Kit, d: (u32, u32, u32)) -> Choice {
    let e = scale(d.0, d.1, d.2);
    let budget = holds(net) as f64 * if net == Net::Cable { 0.6 } else { 0.5 } / 1.3;
    let need = d.0 as f64 * d.1 as f64 * d.2 as f64 * 1.5 / 1e6;
    let pyro = net == Net::Cable && k.pyrowave && budget >= need;
    Choice { codec: if pyro { Codec::PyroWave } else { Codec::Hevc }, colours: 2, mbps: if pyro { (800.0 * e).round() as u32 } else { budget.clamp(10.0, 300.0 * e).round() as u32 }, transport: (net == Net::Relay) as usize }
}

/// Recalcule l'image et ses lignes.
fn work_out(s: &mut ComputerSettings, r: &Room, tv: bool) {
    let k = kit(&r.id);
    s.picture.net = r.net;
    s.picture.limit = r.tested.then(|| (holds(r.net), pick("28 décembre · exemple", "28 December · example")));
    let (w, h, fps, window) = mode(s);
    let e = scale(w, h, fps);
    let p = s.picture.profile;
    for i in 0..4 { s.picture.profiles[i] = (i < 3 || r.auto.is_some()).then(|| of_profile(i, r, s)) }
    let b = of_profile(p, r, s);
    let codec = r.codec.unwrap_or(b.codec);
    let mut colours = r.colours.unwrap_or(b.colours);
    let why = |c: usize| match codec { Codec::H264 if c > 0 => Some(tx("settings.couleursNon.h264")), Codec::Av1 if c == 1 => Some(tx("settings.couleursNon.av1")), _ => None };
    if why(colours).is_some() { colours = 0 }
    let auto = if codec == Codec::PyroWave && b.codec != Codec::PyroWave { (if colours == 1 { 1200.0 } else { 800.0 } * e).round() as u32 } else if codec != Codec::PyroWave && b.codec == Codec::PyroWave { (300.0 * e).round() as u32 } else { b.mbps };
    s.picture.changed = [r.codec.is_some(), r.mbps.is_some(), r.colours.is_some(), r.transport.is_some()].iter().filter(|x| **x).count();
    s.picture.now = Image { codec, mbps: r.mbps.unwrap_or(auto), auto_mbps: auto, colours, transport: r.transport.unwrap_or(b.transport), width: w, height: h, fps, window };
    s.preview = if tv { try_out(r.clone()) } else { Preview::default() };
    if let Some(x) = s.row_mut("profil") { x.set(p) }
    (s.picture.codec_by_hand, s.picture.mbps_by_hand) = (r.codec.is_some(), r.mbps.is_some());
    s.path = if r.net == Net::Relay { if s.at("directe") == 1 && s.direct_allowed { crate::vues::reglages::Path::Far } else { crate::vues::reglages::Path::Relay } } else { crate::vues::reglages::Path::Local };
    s.demo.network = (!tv).then(|| network(r.net));
    let i = s.picture.now;
    let formats = |row: Row| {
        let row = if tv { row.refuse(3, tx("settings.tv.thisTvCantDecodeAv1")) } else if k.av1 { row } else { row.refuse(3, if r.id == "studio" { txv("settings.formats.av1Mac", &[("n", &name_of(s))]) } else { tx("settings.formats.av1Non").into() }) };
        if k.pyrowave { row } else { row.refuse(4, txv("settings.formats.pyroNon", &[("n", &name_of(s))])) }
    };
    let new = [
        formats(Row::choice("codec", r.codec.map_or(0, |c| CODECS.iter().position(|x| *x == c).unwrap() + 1))),
        Row::slider("debit", i.mbps, if codec == Codec::PyroWave { 2500 } else { 500 }),
        (1..3).fold(Row::choice("couleurs", i.colours), |row, c| match why(c) { Some(w) => row.refuse(c, w), None => row }),
        Row::choice("transport", i.transport),
    ];
    for n in new { if let Some(r) = s.row_mut(n.key) { *r = n } }
}
/// Le nom de l'ordinateur, gardé avec ses variables.
fn name_of(s: &ComputerSettings) -> String {
    s.vars.iter().find(|v| v.0 == "nom").map_or(String::new(), |v| v.1.clone())
}

/// La maquette laisse choisir le réseau : l'app, elle, le constate.
fn network(n: Net) -> Html {
    let l: Vec<Html> = ["wifi", "cable", "relais"].iter().enumerate().map(|(i, k)| html!("<button role=\"radio\" aria-checked=\"{}\" data-a=\"val\" data-v=\"net|{}\">{}</button>", i == n as usize, i, tx(&format!("settings.reseau.{k}")))).collect();
    let said = txv("settings.reseau.label", &[("moi", tx("settings.thisDevice"))]);
    html!("<div class=\"rg-res\"><span>{}</span><div class=\"choix\" role=\"radiogroup\">{}</div><em>{}</em></div>", said, l, pick("Maquette", "Mock-up"))
}

fn section(key: &'static str, icon: &'static str, scope: Scope, rows: Vec<Row>) -> Section {
    Section { key, icon, scope, rows, ..Section::default() }
}

/// Auto, puis ceux qui peuvent en réveiller un autre.
fn wakers_of(up: &[&Machine]) -> Vec<String> {
    std::iter::once(tx("settings.value.reveilpar.0").to_string()).chain(up.iter().map(|x| x.name.clone())).collect()
}

/// Ce que la télé règle, dans l'ordre ; le reste demande un clavier ou un doigt.
fn tv_sections(windows: bool, wakers: &[String]) -> Vec<Section> {
    use Scope::{Computer as Pc, Device as Me};
    let on = |k| Row::switch(k, true);
    let mut l = vec![
        section("image", "image", Me, vec![Row::choice("profil", 0), Row::choice("codec", 0), Row::slider("debit", 60, 500), Row::choice("couleurs", 0), Row::choice("transport", 0), on("adaptatif"), Row::choice("def", 0), on("agrandir"), Row::slider("nettete", 40, 100), Row::choice("hz", 0), Row::choice("sync", 0), on("garder"), on("caler")]),
        section("son", "sound", Me, vec![Row::choice("voies", 0), Row::choice("camera", 0), on("spatial"), on("retard")]),
        section("commandes", "pad", Me, vec![on("telesouris"), on("menuretour"), on("menucombo"), Row::choice("manette", 0), on("vibrations"), Row::choice("padsouris", 1), Row::choice("guide", 0), Row::choice("ordre", 0)]),
        section("connexion", "route", Me, vec![Row::switch("directe", false), on("reconnexion")]),
        section("ecrans", "ecran", Pc, vec![Row::choice("virtuel", 0).next(), Row::choice("jeudef", 0), on("hdrpc"), Row::choice("gamma", 0), Row::choice("sonpc", 0).next(), Row::choice("qualite", 1)]),
        section("veille", "power", Pc, vec![Row::action("reveil"), Row::choice("reveilpar", 0).values(wakers.to_vec()), on("reveille"), on("eveille"), on("demarrer")]),
        section("apps", "apps", Pc, vec![Row::choice("ouvrir", 1), on("fermer"), on("saufbureau"), on("titres"), Row::choice("titresinv", 0)]),
        section("invites", "guests", Pc, vec![on("partage"), Row::switch("parler", false)]),
        section("pret", "lend", Pc, vec![on("pretok"), Row::choice("duree", 1), Row::choice("steam", 0)]),
        section("videos", "recordings", Pc, vec![on("enreg"), Row::choice("gardervid", 1)]),
        section("maj", "update", Pc, vec![Row::action("version"), Row::choice("canal", 0), Row::action("relance")]),
    ];
    if !windows { l[4].rows.retain(|r| r.key != "gamma") }
    l
}

/// Les réglages d'un ordinateur, tels que les maquettes les montrent en arrivant.
fn sheet(m: &Machine, all: &[Machine], data: &serde_json::Value, place: Place) -> ComputerSettings {
    let k = kit(&m.id);
    let tv = place != Place::Desk;
    let (mac, windows) = (m.os.starts_with("macOS"), m.os.starts_with("Windows"));
    let near = |x: &&Machine| x.list == m.list && x.id != m.id;
    let up: Vec<&Machine> = all.iter().filter(near).filter(|x| !x.state.dark()).collect();
    let by = up.last().map(|x| (x.id.clone(), x.name.clone()));
    let off = m.state.dark();
    let wakers = wakers_of(&up);
    use Scope::{Computer as Pc, Device as Me};
    let keep = |l: Vec<Row>| l.into_iter().filter(|r| !(r.key == "cmd" && mac || r.key == "gamma" && !windows)).collect::<Vec<Row>>();
    let sections = vec![
        section("image", "image", Me, vec![Row::choice("codec", 0), Row::slider("debit", 60, 500), Row::switch("adaptatif", true), Row::choice("couleurs", 0), Row::choice("transport", 0), Row::choice("def", 0), Row::switch("agrandir", true), Row::slider("nettete", 40, 100), Row::choice("hz", 0), Row::choice("sync", 0), Row::choice("vus", 0), Row::switch("garder", true)]),
        section("son", "sound", Me, vec![Row::choice("voies", 0), Row::switch("micro", false), Row::choice("camera", 0)]),
        section("commandes", "pad", Me, keep(vec![Row::choice("menu", 0), Row::choice("souris", 0), Row::choice("stylet", 0), Row::choice("immersif", 0), Row::switch("cmd", true), Row::choice("manette", 0), Row::switch("presse", true)])),
        section("connexion", "route", Me, vec![Row::new("chemin"), Row::switch("directe", false), Row::new("invrelais"), Row::switch("reconnexion", true)]),
        section("ecrans", "ecran", Pc, keep(vec![Row::choice("virtuel", 0).next(), Row::choice("jeudef", 0), Row::switch("hdrpc", true), Row::choice("gamma", 0), Row::choice("sonpc", 0).next(), Row::choice("qualite", 1), Row::action("essai")])),
        section("veille", "power", Pc, vec![Row::new("reveil"), Row::choice("reveilpar", 0).values(wakers), Row::switch("reveille", true), Row::action("essaireveil"), Row::switch("eveille", true), Row::switch("demarrer", true)]),
        section("apps", "apps", Pc, vec![Row::choice("ouvrir", 0), Row::switch("fermer", true), Row::switch("saufbureau", true), Row::switch("titres", true), Row::new("catalogue"), Row::choice("titresinv", 0), Row::action("titrespret")]),
        section("invites", "guests", Pc, vec![Row::switch("partage", true), Row::switch("parler", false)]),
        section("pret", "lend", Pc, vec![Row::switch("pretok", true), Row::choice("duree", 1), Row::choice("steam", 0), Row::new("permises"), Row::action("prenom")]),
        section("videos", "recordings", Pc, vec![Row::switch("enreg", true), Row::choice("gardervid", 1), Row::action("dossier")]),
        section("maj", "update", Pc, vec![Row::action("version"), Row::choice("canal", 0), Row::action("relance")]),
    ];
    let mut sections = if tv { tv_sections(windows, &wakers_of(&up)) } else { sections };
    if place == Place::Deck {
        // Une console a aussi un micro, un pavé et un écran tactile ; chaque rubrique dit où elle en est.
        let mut add = |k: &str, r: Row| if let Some(s) = sections.iter_mut().find(|s| s.key == k) { s.rows.push(r) };
        add("son", Row::switch("micro", false));
        add("commandes", Row::choice("souris", 0));
        for (k, t) in [("image", pick("1280 × 800 à 90 Hz", "1280 × 800 at 90 Hz")), ("son", "Auto".into()), ("commandes", pick("Manette Auto", "Controller Auto")), ("connexion", pick("Directe, en Wi-Fi", "Direct, over Wi-Fi")), ("veille", pick("Réveil par le réseau", "Wake over the network"))] {
            if let Some(s) = sections.iter_mut().find(|s| s.key == k) { s.told = Some(t) }
        }
    }
    let devices = data["appareils"].as_array().unwrap();
    let launch = |i: usize, app: usize| { let d = &devices[i]; Launch { kind: d["id"].as_str().unwrap().into(), name: d["name"].as_str().unwrap().into(), mine: i == if tv { 0 } else { 3 }, app, other: None, close: true, not_desktop: true } };
    let mut found: Vec<_> = m.entries().to_vec();
    found.sort_by_key(|e| e.rank);
    let sleeper = all.iter().filter(near).find(|x| x.state.dark());
    let mut s = ComputerSettings {
        sections,
        vars: vec![("nom", m.name.clone()), ("personne", "Camille".into()), ("ami", "Sam".into()), ("place", pick("412 Go", "412 GB")), ("version", "0.90".into())],
        trusted: true,
        picture: Picture { profile: m.profile.unwrap_or(0), screen: screen_of(place), custom: if tv { (2560, 1440) } else { (1920, 1080) }, pyrowave: k.pyrowave, sample: Some("img/jeu.webp".into()), ..Picture::default() },
        relay: "share.kybernow.app".into(),
        direct_allowed: k.direct,
        last: Some(Last { when: pick("Hier, 42 min · exemple", "Yesterday, 42 min · example"), median: 8.9, p95: 14.2, steps: [0.6, 2.1, 0.3, 2.4, 1.3, 2.2] }),
        pad_driver: Some(k.driver),
        pad_driver_installs: true,
        neighbour: sleeper.filter(|_| !off).map(|x| Wake { who: x.name.clone(), who_id: x.id.clone(), by: Some((m.id.clone(), m.name.clone())), ..Wake::default() }),
        asleep: off.then(|| Wake { who: m.name.clone(), who_id: m.id.clone(), by: by.clone(), ..Wake::default() }),
        launches: if tv { vec![launch(0, 1)] } else { vec![launch(3, 0), launch(0, 1), launch(1, 0), launch(2, 0)] },
        found: found.into_iter().map(|e| Found { source: e.source.clone(), title: e.title, shown: true }).collect(),
        loan: Loan { apps: vec!["Steam".into(), "Playnite".into()], week: [None, None, Some(("Sam".into(), 17, 19)), None, None, Some(("Sam".into(), 14, 18)), None], ..Loan::default() },
        videos: [("jeu", pick("Hier, 21:14", "Yesterday, 21:14"), pick("42 min · 5,1 Go", "42 min · 5.1 GB")), ("pro", pick("20 décembre, 15:02", "20 December, 15:02"), pick("12 min · 1,4 Go", "12 min · 1.4 GB"))].into_iter().map(|(p, when, detail)| Video { id: p.into(), when, detail, picture: Some(format!("img/{p}.webp")) }).collect(),
        versions: ("0.90".into(), "0.90".into()),
        facts: [m.os.clone(), k.gpu.into(), k.address.into(), "7F:3A 91:C4 2D:08 E6:5B".into()],
        demo: Demo { wake: Some(pick("Maquette\u{202f}: le premier essai échoue, le deuxième réussit.", "Mock-up: the first try fails, the second one works.")), test: Some(pick("Mesures d’exemple", "Example measurements")), trust: Some(html!("<button class=\"bt nu pt\" data-a=\"droit\" data-v=\"\"><span>{}</span></button><small>{}</small>", tx("settings.trust.sans"), pick("Maquette", "Mock-up"))), ..Demo::default() },
        ..ComputerSettings::default()
    };
    can_add(&mut s);
    s
}
/// Les apps que l'on peut encore permettre à un emprunteur.
fn can_add(s: &mut ComputerSettings) {
    let all: Vec<String> = ["Steam".to_string(), "Playnite".into()].into_iter().chain(s.found.iter().map(|t| t.title.name.clone())).take(9).collect();
    s.loan.more = all.into_iter().filter(|a| !s.loan.apps.contains(a)).collect();
}

fn own(place: Place) -> AppSettings {
    let app = |key, icon, rows| section(key, icon, Scope::App, rows);
    let t = |k: &str| tx(&format!("settings.app.{k}")).to_string();
    let console = |id: &str, name: String, detail: String, paired| Console { id: id.into(), name, detail, paired };
    let tv = place != Place::Desk;
    let pair = |k: &str| (tx(&format!("{k}.0")).to_string(), tx(&format!("{k}.1")).to_string());
    let facts = [("app.ecran", pick("3840 × 2160 à 60 Hz, HDR", "3840 × 2160 at 60 Hz, HDR")), ("scene.etapes.4", "HEVC, H.264, PyroWave".into()), ("tv.faits.rows.2.0", pick("décodé", "decoded")), ("tv.faits.rows.3.0", pick("Ampli du salon · 5.1", "Living room amp · 5.1")), ("tv.faits.rows.4.0", "12 ms".into())];
    AppSettings {
        sections: if tv { vec![
            app("comptes", "accounts", vec![Row::switch("icloud", true)]),
            app("general", "reglages", vec![Row::choice("langue", english() as usize), Row::switch("sons", false), Row::action("accueil")]),
            app("appareil", "tv", vec![Row::action("hdrcal").next(), Row::action("manettes"), Row::action("journal")]),
            app("raccourcis", "pad", vec![Row::switch("rappel", true)]),
            app("apropos", "info", vec![Row::action("versionapp"), Row::choice("canalapp", 0), Row::action("licences")]),
        ] } else { vec![
            app("comptes", "accounts", vec![Row::switch("icloud", true)]),
            app("general", "reglages", vec![Row::choice("langue", english() as usize), Row::choice("apparence", 1), Row::switch("sons", false), Row::switch("ouverture", true), Row::action("accueil")]),
            app("appareil", if tv { "tv" } else { "laptop" }, vec![Row::action("hdrcal").next(), Row::choice("quelmicro", 0), Row::switch("echo", true), Row::action("testpad")]),
            app("raccourcis", "clavier", vec![Row::switch("rappel", true)]),
            app("playstation", "pad", vec![Row::new("psn"), Row::new("consoles")]),
            app("majapp", "update", vec![Row::action("versionapp"), Row::choice("canalapp", 0)]),
            app("apropos", "info", vec![Row::action("journal"), Row::action("licences")]),
        ] },
        vars: vec![("manette", pick("DualSense, branchée", "DualSense, plugged in")), ("version", "0.90".into())],
        device: tx(if tv { "settings.tv.thisTv" } else { "settings.thisDevice" }).into(),
        device_inline: tx(if tv { "settings.tv.thisTv2" } else { "settings.thisDeviceInline" }).into(),
        device_icon: if tv { "tv" } else { "laptop" },
        accounts: vec![
            Account { id: "camille".into(), name: "Camille".into(), mail: "camille@exemple.org".into(), relay: "share.kybernow.app".into(), ..Account::default() },
            Account { id: "studio".into(), name: pick("Studio Méridien", "Studio Meridien"), mail: "camille@meridien.exemple".into(), relay: t("relaisE"), sso: true, tint: Tint::Glacier },
        ],
        usual_relay: "share.kybernow.app".into(),
        chip: "Apple M4 Pro".into(),
        display: "2560 × 1440 · 120 Hz · HDR".into(),
        decodes: (0..4).map(|i| (t(&format!("decodeL.{i}.0")), crate::textes::maybe(&format!("settings.app.decodeL.{i}.1")).unwrap_or("").to_string())).collect(),
        hdr: t("auto"),
        facts: facts.into_iter().map(|(k, v)| (tx(&format!("settings.{k}")).to_string(), v)).collect(),
        shortcuts: if tv { (0..5).map(|i| pair(&format!("settings.tv.raccourcis.{i}"))).collect() } else { (0..10).map(|i| (t(&format!("touches.{i}.0")), t(&format!("touches.{i}.1")))).collect() },
        shortcuts_lead: t("avecT"),
        psn: vec![("Camille_K".into(), tx("games.accounts.n2Consoles").into()), ("Leo-du-salon".into(), tx("games.accounts.n1Console").into())],
        consoles: vec![console("ps5", pick("PS5 du salon", "Living room PS5"), pick("PS5 · En veille", "PS5 · In rest mode"), true), console("ps4", pick("PS4 de la chambre", "Bedroom PS4"), pick("PS4 · Allumée", "PS4 · On"), false)],
        version: if tv { "0.90" } else { "0.90 · macOS 26" }.into(),
        up_to_date: true,
        ..AppSettings::default()
    }
}

/// Ce qu'un ordinateur a de réglé en arrivant : la télé est reliée par câble, et le réseau y a été mesuré.
fn fresh(id: &str, place: Place) -> Room {
    let tv = place != Place::Desk;
    Room { id: id.into(), net: if tv { Net::Cable } else { Net::Wifi }, tested: tv, ..Room::default() }
}

/// Remplit le modèle de l'app.
pub(super) fn fill(w: &mut World, data: &serde_json::Value, place: Place) {
    w.sheets = w.machines.iter().map(|m| { let mut s = sheet(m, &w.machines, data, place); work_out(&mut s, &fresh(&m.id, place), place != Place::Desk); (m.id.clone(), s) }).collect();
    w.app = own(place);
    if place == Place::Deck {
        // La maquette part de « Standard », sans compter ce que l'écran et l'ordinateur savent faire.
        for (_, s) in &mut w.sheets { if let Some(r) = s.row_mut("couleurs") { r.set(0) } }
        w.app.device_inline = pick("la console", "the console");
        w.app.device = w.app.device_inline.clone();
        w.handheld = Handheld { resume: true, account: Some(("Camille".into(), "camille@exemple.org".into())), version: "0.90".into(), flatpak: true, ..Handheld::default() };
    }
}

/// La scène des maquettes s'ouvre sur sa page.
pub(super) fn open(s: &mut Show, scene: &str) {
    s.ui.at(s.now);
    let id = s.ui.machine().id.clone();
    if scene == "manettes" { pads(s, ""); return }
    if scene == "tvset" { s.ui.show_settings(Page::Computer(id, ""), 0, "image", "image"); return }
    let look = if s.ui.dark { 1 } else { 0 };
    if let Some(r) = s.ui.world.app.sections.iter_mut().flat_map(|x| &mut x.rows).find(|r| r.key == "apparence") { r.set(look) }
    s.ui.open_settings(if scene == "settings" { Page::App("") } else { Page::Computer(id, "") });
}

fn room<'a>(s: &'a mut Show, id: &str) -> &'a mut Room {
    let i = s.rooms.iter().position(|r| r.id == id).unwrap_or_else(|| { s.rooms.push(fresh(id, s.place)); s.rooms.len() - 1 });
    &mut s.rooms[i]
}
fn refresh(s: &mut Show, id: &str) {
    let r = room(s, id).clone();
    let tv = s.place != Place::Desk;
    if let Some(x) = s.ui.sheet_mut(id) { work_out(x, &r, tv) }
}
/// L'image qu'un choix donnerait, sans rien changer : la télé la montre avant de valider.
fn try_out(r: Room) -> Preview {
    Preview(Some(std::rc::Rc::new(move |s: &ComputerSettings, key: &str, v: usize| {
        let (mut r, mut s) = (r.clone(), s.clone());
        let b = of_profile(s.picture.profile, &r, &s);
        match key {
            "profil" => {
                (r.codec, r.mbps, r.colours, r.transport) = (None, None, None, None);
                if v == 3 && r.auto.is_none() { r.auto = Some(result(r.net, &kit(&r.id), s.picture.screen)) }
                s.picture.profile = v;
            }
            "codec" => r.codec = v.checked_sub(1).map(|i| CODECS[i]),
            "couleurs" => r.colours = (v != b.colours).then_some(v),
            "transport" => r.transport = (v != b.transport).then_some(v),
            "debit" => r.mbps = Some(v as u32),
            _ => if let Some(x) = s.row_mut(key) { x.set(v) },
        }
        s.preview = Preview::default();
        work_out(&mut s, &r, true);
        s.picture.now
    })))
}
fn later(s: &mut Show, ms: f64, f: impl FnOnce(&mut Show) + 'static) {
    s.replies.push((s.now + ms, Reply::Do(Box::new(f))));
}

pub(super) fn obey(s: &mut Show, c: Change) {
    match c {
        Change::Opened { .. } | Change::Closed => {}
        Change::Set { computer: Some(id), key, value } => {
            let base = { let r = room(s, &id).clone(); s.ui.sheet(&id).map(|x| (of_profile(x.picture.profile, &r, x), x.picture.now.auto_mbps)) };
            let Some((base, auto)) = base else { return };
            let before = s.ui.sheet(&id).unwrap().picture.now.codec;
            let r = room(s, &id);
            match (key.as_str(), &value) {
                ("profil", _) => (r.codec, r.mbps, r.colours, r.transport) = (None, None, None, None),
                ("codec", Value::Number(i)) => {
                    r.codec = i.checked_sub(1).map(|i| CODECS[i]);
                    if before == Codec::PyroWave && r.codec.unwrap_or(base.codec) != Codec::PyroWave && r.mbps.is_some_and(|m| m > 80) { r.mbps = Some(80) }
                }
                ("couleurs", Value::Number(i)) => r.colours = (*i != base.colours).then_some(*i),
                ("transport", Value::Number(i)) => r.transport = (*i != base.transport).then_some(*i),
                ("debit", Value::Number(v)) => r.mbps = (*v as u32 != auto).then_some(*v as u32),
                ("debit", _) => r.mbps = None,
                ("teinte", Value::Text(t)) => { let t = if t == "glacier" { Tint::Glacier } else { Tint::Spectre }; if let Some(m) = s.ui.world.machines.iter_mut().find(|m| m.id == id) { m.tint = t } }
                ("partage", Value::Number(0)) => if let Some(x) = s.ui.sheet_mut(&id) { x.sharing = None },
                ("pretok", Value::Number(0)) => if let Some(x) = s.ui.sheet_mut(&id) { x.loan.lent = None },
                _ => {}
            }
            refresh(s, &id);
        }
        Change::Set { .. } => {}
        Change::Act { computer: Some(id), name, value } => act(s, &id, &name, &value),
        Change::Act { computer: None, name, value } => match name.as_str() {
            "relaisok" => {
                let l: Vec<&str> = value.split('.').collect();
                let ok = l.len() > 1 && l.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == ':'));
                s.ui.world.app.relay = if ok { RelayCheck::Found } else { RelayCheck::Wrong };
            }
            "versionapp" => {
                busy(s.ui.world.app.row_mut("versionapp"), Some(0));
                later(s, 1700.0, |s| busy(s.ui.world.app.row_mut("versionapp"), None));
            }
            _ => {}
        },
    }
}
fn busy(r: Option<&mut Row>, on: Option<usize>) {
    if let Some(Row { control: Control::Action { busy, .. }, .. }) = r { *busy = on }
}

fn act(s: &mut Show, id: &str, name: &str, value: &str) {
    let me = id.to_string();
    match name {
        "net" => {
            let r = room(s, id);
            r.net = [Net::Wifi, Net::Cable, Net::Relay][value.parse::<usize>().unwrap_or(0)];
            r.tested = false;
            let had = r.auto.take().is_some();
            if had && let Some(x) = s.ui.sheet_mut(id) && x.picture.profile == 3 { x.picture.profile = 0 }
            refresh(s, id);
        }
        "droit" => if let Some(x) = s.ui.sheet_mut(id) { x.trusted = !x.trusted },
        // La télé applique ce que le test a trouvé ; il dure cinq fois 620 ms.
        "tester" if value == "applique" => {
            s.replies.retain(|r| !matches!(r.1, Reply::Do(_)));
            for i in 1..5usize { later(s, i as f64 * 633.0, move |s| s.ui.test_step(i, Vec::new())) }
            let d = screen_of(s.place);
            later(s, 5.0 * 633.0, move |s| {
                let r = room(s, &me);
                r.auto = Some(result(r.net, &kit(&r.id), d));
                (r.tested, r.codec, r.mbps, r.colours, r.transport) = (true, None, None, None, None);
                if let Some(x) = s.ui.sheet_mut(&me) { x.picture.profile = 3 }
                refresh(s, &me);
                s.ui.test_done();
            });
        }
        "tester" => test(s, id),
        "annuletest" => s.replies.retain(|r| !matches!(r.1, Reply::Do(_))),
        "applique" => {
            let r = room(s, id);
            (r.auto, r.tested) = (r.offer, true);
            (r.codec, r.mbps, r.colours, r.transport) = (None, None, None, None);
            if let Some(x) = s.ui.sheet_mut(id) { x.picture.profile = 3 }
            refresh(s, id);
        }
        "reveille" => {
            let (who, by) = value.split_once('|').map_or((String::new(), String::new()), |(a, b)| (a.to_string(), b.to_string()));
            let _ = by;
            let n = { let r = room(s, &who); r.tries += 1; r.tries };
            let set = |s: &mut Show, me: &str, at: Rising| if let Some(x) = s.ui.sheet_mut(me) { for w in [&mut x.neighbour, &mut x.asleep].into_iter().flatten() { w.state = at } };
            set(s, id, Rising::Sending);
            let a = me.clone();
            later(s, 900.0, move |s| set(s, &a, Rising::Waiting));
            later(s, 4500.0, move |s| {
                set(s, &me, if n > 1 { Rising::Online } else { Rising::Silent });
                if n > 1 && let Some(m) = s.ui.world.machines.iter_mut().find(|m| m.id == who) {
                    m.state = State::Online;
                    let name = m.name.clone();
                    // Allumé, il peut réveiller les autres à son tour.
                    if who != me && let Some(Row { control: Control::Choice { values, .. }, .. }) = s.ui.sheet_mut(&me).and_then(|x| x.row_mut("reveilpar")) { values.push(name) }
                }
            });
        }
        "partager" => {
            let guests: Vec<String> = s.data["gens"]["guests"].as_array().unwrap().iter().map(|g| g.as_str().unwrap().to_string()).collect();
            let code = s.data["codes"]["partage"].as_str().unwrap().to_string();
            let Some(x) = s.ui.sheet_mut(id) else { return };
            x.sharing = if x.sharing.is_some() { None } else {
                let g = |i: usize, detail: String, role| Guest { name: guests[i].clone(), detail, role };
                Some(Sharing { code, copied: false, request: Some((pick("Sam demande à rejoindre", "Sam asks to join"), pick("iPhone · hors de chez vous", "iPhone · away from home"))), guests: vec![g(0, pick("Mac · depuis 12 min", "Mac · for 12 min"), 1), g(1, pick("Navigateur · depuis 3 min", "Browser · for 3 min"), 0)] })
            };
        }
        "accepte" | "refuse" | "sort" | "copier" | "nouveau" => if let Some(p) = s.ui.sheet_mut(id).and_then(|x| x.sharing.as_mut()) {
            match name {
                "accepte" => { p.request = None; p.guests.push(Guest { name: "Sam".into(), detail: pick("iPhone · hors de chez vous", "iPhone · away from home"), role: 0 }) }
                "refuse" => p.request = None,
                "sort" => { p.guests.remove(value.parse().unwrap_or(0)); }
                "copier" => p.copied = true,
                _ => (p.code, p.copied) = ("617 204".into(), false),
            }
        },
        "preter" | "retapp" | "ajapp" | "creneau" => if let Some(x) = s.ui.sheet_mut(id) {
            let l = &mut x.loan;
            match name {
                "preter" => l.lent = if l.lent.is_some() { None } else { Some((txv("settings.pret.enPret", &[("personne", "Sam"), ("heure", &pick("18 h", "18:00"))]), txv("settings.pret.avis", &[("personne", "Sam")]))) },
                "retapp" => { l.apps.remove(value.parse().unwrap_or(0)); }
                "ajapp" => l.apps.push(value.into()),
                _ => { let d = &mut l.week[value.parse::<usize>().unwrap_or(0).min(6)]; *d = if d.is_some() { None } else { Some(("Sam".into(), 18, 20)) } }
            }
            can_add(x);
        },
        "efface" => if let Some(x) = s.ui.sheet_mut(id) { x.videos.retain(|v| v.id != value) },
        "version" if value == "1" => {
            if let Some(x) = s.ui.sheet_mut(id) { x.update = Update::Running }
            later(s, 2600.0, move |s| if let Some(x) = s.ui.sheet_mut(&me) { (x.update, x.versions.0) = (Update::UpToDate, "0.91".into()) });
        }
        "version" => {
            if let Some(x) = s.ui.sheet_mut(id) { x.update = Update::Checking }
            later(s, 1700.0, move |s| if let Some(x) = s.ui.sheet_mut(&me) { x.update = if x.versions.0 == "0.90" { Update::Ready("0.91".into()) } else { Update::UpToDate } });
        }
        "essai" | "relance" => {
            let (key, i) = (name.to_string(), value.parse().ok());
            busy(s.ui.sheet_mut(id).and_then(|x| x.row_mut(&key)), i);
            later(s, 1700.0, move |s| busy(s.ui.sheet_mut(&me).and_then(|x| x.row_mut(&key)), None));
        }
        _ => {}
    }
}

/// Le test, aux délais de la maquette (chaque étape finit à l'image suivante) : cinq étapes, puis la proposition.
fn test(s: &mut Show, id: &str) {
    s.replies.retain(|r| !matches!(r.1, Reply::Do(_)));
    let (net, k, d) = (room(s, id).net, kit(id), screen_of(s.place));
    let r = result(net, &k, d);
    room(s, id).offer = Some(r);
    let wifi = [pick("4,8 ms, gigue 1,9 ms", "4.8 ms, jitter 1.9 ms"), "480 Mbit/s".into(), pick("HEVC 4K\u{202f}: 240 images/s", "HEVC 4K: 240 fps"), pick("jusqu’à 440 Mbit/s en HEVC", "up to 440 Mbit/s in HEVC")];
    let mut l: Vec<String> = vec![tx(match net { Net::Wifi => "settings.reseau.wifi", Net::Cable => "settings.reseau.cable", Net::Relay => "settings.path.relais" }).into()];
    l.extend(match net {
        Net::Wifi => wifi,
        Net::Cable => {
            let a = [pick("1,1 ms, gigue 0,2 ms", "1.1 ms, jitter 0.2 ms"), pick("2 350 Mbit/s", "2,350 Mbit/s"), pick("PyroWave 4K\u{202f}: 180 images/s", "PyroWave 4K: 180 fps"), pick("PyroWave choisi", "PyroWave chosen")];
            if k.pyrowave { a } else { let [x, y, ..] = a; let [_, _, z, t] = wifi; [x, y, z, t] }
        }
        Net::Relay => [pick("24 ms, gigue 12 ms", "24 ms, jitter 12 ms"), "90 Mbit/s".into(), pick("HEVC 4K\u{202f}: 240 images/s", "HEVC 4K: 240 fps"), pick("290 Mbit/s acceptés en HEVC", "290 Mbit/s accepted in HEVC")],
    });
    for (i, at) in [(1, 643.0), (2, 1290.0), (3, 2297.0), (4, 2940.0)] {
        let l = l.clone();
        later(s, at, move |s| s.ui.test_step(i, l[..i].to_vec()));
    }
    let name = s.ui.machine().name.clone();
    later(s, 3587.0, move |s| {
        let why = |k: &str| txv(&format!("settings.test.pourquoi.{k}"), &[("n", &name), ("x", &thousands(holds(net)))]);
        let label = |k: &str| tx(&format!("settings.setting.{k}.label")).to_string();
        s.ui.test_offer(vec![
            (label("codec"), r.codec.name().into(), why(if r.codec == Codec::PyroWave { "codec.pyrowave" } else if k.pyrowave { "codec.hevc" } else { "codec.non" })),
            (label("def"), format!("{} × {} · {} Hz", d.0, d.1, d.2), why("def")),
            (label("debit"), format!("{} Mbit/s", thousands(r.mbps)), why("debit")),
            (label("couleurs"), tx(&format!("settings.value.couleurs.{}", r.colours)).into(), why(if r.colours == 1 { "couleurs.1" } else { "couleurs.0" })),
            (label("transport"), tx(&format!("settings.value.transport.{}", r.transport)).into(), why(&format!("transport.{}", r.transport))),
            (label("adaptatif"), tx("settings.yes").into(), why("adaptatif")),
        ]);
    });
}

/// Les situations de la scène des manettes : qui joue, l'essai, le HDR, le test Auto.
pub(super) fn pads(s: &mut Show, k: &str) {
    s.replies.retain(|r| !matches!(r.1, Reply::Do(_)));
    let pad = |name: String, model, usb, battery, rumble| Some(Pad { name, model, usb, battery: Some(battery), rumble, said: None });
    let mut l = vec![pad(pick("DualSense de Camille", "Camille’s DualSense"), Model::Ps, true, 82, true), pad(tx("linkos.controller.xboxController").into(), Model::Xbox, false, 47, true)];
    if k == "g-quatre" { l.extend([pad(pick("DualSense de Léo", "Léo’s DualSense"), Model::Ps, false, 100, true), pad(pick("Manette 8BitDo", "8BitDo controller"), Model::Xbox, false, 64, false)]) }
    if k == "g-aucune" { l.clear() }
    let sheet = match k { "g-essai" => Sheet::Try, "g-h1" => Sheet::Light(1), "g-h2" => Sheet::Light(2), "g-h3" => Sheet::Light(3), "g-h4" => Sheet::Light(4), "g-hf" => Sheet::Light(5), "g-autoe" => Sheet::Failed, "g-mesure" | "g-muet" | "g-tenu" => Sheet::Measure, "g-corrige" | "g-grandi" | "g-sain" | "g-usee" => Sheet::Adjust, _ => Sheet::List };
    s.ui.open_pads(sheet, l);
    let b = s.ui.pads().unwrap();
    b.simulated = true;
    match k {
        "g-quatre" => b.waiting = Some(tx("games.controllers.switchProController").into()),
        "g-xbox" => b.on = 1,
        "g-hf" => b.lights = [60, 52, 42, 48],
        "g-derive" | "g-mesure" | "g-muet" | "g-tenu" | "g-corrige" | "g-grandi" | "g-sain" | "g-usee" => {
            let s = &mut b.stick;
            let rest = match k { "g-muet" => [0.0, 0.0], "g-tenu" => [0.3, 0.22], "g-sain" => [0.01, 0.01], "g-usee" => [0.47, -0.16], _ => [0.14, -0.075] };
            (s.heard, s.held, s.choice, s.worn, s.grew) = (k != "g-muet", k == "g-tenu", k == "g-sain", k == "g-usee", k == "g-grandi");
            s.told.raw = [rest[0], rest[1], 0.0, 0.0];
            s.told.zones = [match k { "g-corrige" => 18, "g-grandi" => 22, _ => 0 }, 0];
            s.told.done = if k == "g-mesure" { 0.62 } else { 0.0 };
            s.told.drifts = (k == "g-derive").then_some(0);
        }
        _ => {}
    }
    // La maquette fait tourner le stick gauche tant qu'aucune manette n'est là ; voici l'instant qu'elle photographie.
    if matches!(k, "" | "g-quatre" | "g-xbox" | "g-liste") {
        for i in 0..46 {
            let t = (1.586 - (45 - i) as f32 / 60.0) * 2.1;
            s.ui.touched(Touch { sticks: [t.sin() * 0.92, t.cos() * 0.92, 0.0, 0.0], ..Touch::default() });
        }
    }
    if matches!(k, "g-auto" | "g-autos") {
        let skips = k == "g-autos";
        auto_step(s, 0, skips);
        for i in 1..6 { later(s, i as f64 * 850.0, move |s| auto_step(s, i, skips)) }
    }
}
fn auto_step(s: &mut Show, at: usize, skips: bool) {
    let n = s.ui.machine().name.clone();
    let a = |k: &str| tx(&format!("games.autoTest.{k}")).to_string();
    let named = |k: &str| txv(&format!("games.autoTest.{k}"), &[("n", &n), ("debit", "290")]);
    let measured = [tx("settings.reseau.cable").to_string(), pick("1,2 ms · gigue 0,1 ms", "1.2 ms · jitter 0.1 ms"), "940 Mbit/s".into(), pick("HEVC 4K\u{a0}: 120 i/s", "HEVC 4K: 120 fps"), pick("290 Mbit/s acceptés en HEVC", "290 Mbit/s accepted in HEVC")];
    let steps = (0..5).map(|i| Step { title: a(&i.to_string()), state: if i > at { StepState::Waiting } else if i == at { StepState::Running } else if skips && (i == 2 || i == 4) { StepState::Skipped(named(&format!("saute.{i}"))) } else { StepState::Done(measured[i].clone()) } }).collect();
    let line = |i: usize, value: String, reason: String| crate::autotest::Choice { title: a(&format!("r.{i}")), value, reason };
    let offer = (at > 4).then(|| vec![
        line(0, "HEVC".into(), named("doesntOfferPyrowave")),
        line(1, pick("3840 × 2160 à 60 Hz", "3840 × 2160 at 60 Hz"), a("matchesThisTv")),
        if skips { line(2, "60 Mbit/s".into(), a("basedOnTheConnectionNot")) } else { line(2, "230 Mbit/s".into(), named("acceptsMbitSWithA")) },
        line(3, tx("settings.value.transport.0").into(), a("steadyNetwork")),
    ]);
    s.ui.auto_test(steps, offer);
}

/// L'état que le catalogue pose à la télé : `Object.assign(TVSET.s,{…});TVSET.monte()`.
fn pose_tv(s: &mut Show, v: &str) -> bool {
    let Some(j) = v.split("TVSET.s,").nth(1).and_then(|t| t.rsplit_once(");TVSET").map(|t| t.0)).and_then(|t| serde_json::from_str::<serde_json::Value>(t).ok()) else { return false };
    let (app, level) = (j["app"] == 1, j["niv"].as_u64().unwrap_or(0) as u8);
    let aimed = j["mem"].as_object().and_then(|m| m.values().next()).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let id = s.ui.machine().id.clone();
    s.ui.at(s.now);
    match j["etat"].as_u64() {
        Some(1) => if let Some(x) = s.ui.sheet_mut(&id) { x.trusted = false },
        Some(2) => {
            if let Some(m) = s.ui.world.machines.iter_mut().find(|m| m.id == id) { m.state = State::Offline }
            let by = s.ui.world.machines.iter().filter(|m| m.id != id && m.list == 0 && !m.state.dark()).next_back().map(|m| (m.id.clone(), m.name.clone()));
            let who = s.ui.machine().name.clone();
            let state = match j["rv"].as_str() { Some("envoi") => Rising::Sending, Some("attente") => Rising::Waiting, _ => Rising::Rest };
            if let Some(x) = s.ui.sheet_mut(&id) { x.asleep = Some(Wake { state, who, who_id: id.clone(), by, said: None }) }
        }
        _ => {}
    }
    s.ui.show_settings(if app { Page::App("") } else { Page::Computer(id, "") }, level, j["r"].as_str().unwrap_or(""), &aimed);
    s.ui.log_code(super::parcours::sample());
    if let Some(e) = j["j"]["e"].as_str() {
        s.ui.open_log(match e { "prep" => Log::Preparing, "envoi" => Log::Sending, "qr" => Log::Code(59), "ouvert" => Log::Opened, "expire" => Log::Expired, "relais" => Log::NoRelay, "vieux" => Log::OldRelay, "trop" => Log::TooMany, _ => Log::Inside });
        s.ui.still_settings();
    }
    s.frame(false);
    true
}

/// Les gestes que le catalogue écrit en JavaScript. Faux : il n'est pas d'ici.
pub(super) fn script(s: &mut Show, v: &str) -> bool {
    if v.starts_with("Object.assign(TVSET.s,") { return pose_tv(s, v) }
    if let Some(id) = v.strip_prefix("TVSET.ok('").and_then(|t| t.split('\'').next()) {
        s.ui.at(s.now);
        s.ui.choose_tv(id);
        s.frame(false);
        return true;
    }
    let quoted = |after: &str| v.split(after).nth(1).and_then(|t| t.split([']', ')', '"']).next()).unwrap_or("").to_string();
    if v.contains("p.scrollTop+=") {
        // Cette ligne, à tant de points du haut de la page.
        let above = v.rsplit('-').next().and_then(|n| n.parse::<f32>().ok()).unwrap_or(0.0);
        let page = s.win.find(".rg-page");
        let row = s.win.find(&format!("[data-l={}]", quoted("[data-l=")));
        if let Some(y) = s.win.depth(row, page) { s.win.scroll_to(page, (0.0, (y - above).max(0.0)), None); }
        s.frame(false);
        return true;
    }
    if v.contains("[data-a=conf][data-v^=v]") {
        if let Some(n) = s.win.all(".rg-vids [data-a=conf]", 0).first().copied() { let k = s.win.dom.nodes[n].attr("data-v").unwrap_or("").to_string(); s.send(crate::appli::Event::Choose(format!(".rg-vids [data-a=conf][data-v={k}]"))) }
        return true;
    }
    if v.contains("[data-a=efface]") {
        s.send(crate::appli::Event::Choose("[data-a=efface]".into()));
        return true;
    }
    if v.starts_with("PARC.") {
        // Quel ordinateur est choisi ; le PC du grenier, éteint ou non.
        if v.contains("PARC.hors.attic=0") && let Some(m) = s.ui.world.machines.iter_mut().find(|m| m.id == "attic") {
            m.state = State::Online;
            let mut w = std::mem::take(&mut s.ui.world);
            fill(&mut w, s.data, s.place);
            s.ui.world = w;
        }
        let to = if v.contains("liste='studio'") { "montage" } else if v.contains("maison=1") { "studio" } else if v.contains("maison=2") { "attic" } else { return true };
        s.chosen = Some(to);
        return true;
    }
    false
}
/// `scene:computer`, `scene:link` : changer de scène, comme par le menu des maquettes.
pub(super) fn go(s: &mut Show, scene: &str) {
    s.ui.at(s.now);
    s.ui.close_settings();
    if scene != "link" {
        if let Some(m) = s.chosen { s.ui.select(m) }
        open(s, scene);
    }
    s.frame(false);
}
