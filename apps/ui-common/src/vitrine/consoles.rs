//! Les consoles dans la vitrine : les exemples des maquettes (`jeux.js`), et ce que l'app répondrait.

use super::{Reply, Show};
use crate::appli::{ConsoleAsk, Ui};
use crate::i18n::english;
use crate::vues::consoles::{Account, Console, Consoles, Device, Power, Sheet, Snag};
use crate::vues::consoles_reglages::Prefs;
use kybernow_rules::steps::Stage;

fn pick(fr: &str, en: &str) -> String {
    if english() { en } else { fr }.to_string()
}

/// La disposition d'origine, telle qu'elle se lit sur un clavier français ou anglais.
fn keys() -> Vec<Vec<String>> {
    let k = |n: &str| crate::textes::tx(&format!("games.keyName.{n}")).to_string();
    let p = pick;
    let one = |s: &str| vec![s.to_string()];
    let mut l = vec![
        vec![p("Z", "W")], one("S"), vec![p("Q", "A")], one("D"), vec![k("leftShift")],
        vec![k("space"), k("return")], vec!["C".into(), k("backspace")], one("R"), one("F"), vec![p("A", "Q")], one("E"),
        vec![k("rightClick")], vec![k("leftClick")], one("↑"), one("↓"), one("←"), one("→"),
        vec![k("esc")], vec![p("*", "\\")], vec![p("²", "`")], vec![k("tab")], vec!["V".into(), k("middleClick")],
    ];
    l.resize(26, Vec::new());
    l
}

pub fn consoles() -> Consoles {
    let a = |id: &str, name: &str, consoles: usize| Account { id: id.into(), name: name.into(), consoles };
    let accounts = vec![a("c1", "Camille_K", 2), a("c2", "Leo-du-salon", 1)];
    let prefs = Prefs { keys: keys(), screen: "2560\u{a0}×\u{a0}1440".into(), ..Prefs::default() };
    let c = |id: &str, name: String, ps4: bool, accounts: Vec<Account>, image: &str, thumb: &str| Console { id: id.into(), name, ps4, power: Power::On, accounts, game: Some(pick("Nuit boréale", "Northern Night")), via: pick("Mac de l’atelier", "Workshop Mac"), picture: Some(image.into()), thumb: Some(thumb.into()), hdr: Some(true), prefs: prefs.clone(), ..Console::default() };
    let d = |id: &str, name: String, tv: bool| Device { id: id.into(), name, tv };
    Consoles {
        list: vec![c("ps5", pick("PS5 du salon", "Living room PS5"), false, accounts.clone(), "img/jeu2.webp", "img/v-jeu2.webp"), c("ps4", pick("PS4 de la chambre", "Bedroom PS4"), true, Vec::new(), "titre-rue.png", "titre-rue.png")],
        accounts,
        devices: vec![d("tele", pick("Télé du salon", "Living room TV"), true), d("port", pick("Portable", "Laptop"), false)],
        browser: false,
        address: false,
        send: false,
    }
}

/// La console montrée, dans cet état ; la page est là d'emblée.
fn show(s: &mut Show, id: &str, change: impl FnOnce(&mut Console, &[Account])) {
    let mut all = consoles();
    let accounts = all.accounts.clone();
    if let Some(c) = all.list.iter_mut().find(|c| c.id == id) { change(c, &accounts) }
    s.replies.clear();
    let mut w = std::mem::take(&mut s.ui.world);
    w.playstation = all;
    let (dark, size, k) = (s.ui.dark, s.ui.size, s.win.screen().k);
    let mut ui = Ui::new(s.place, size, w);
    ui.at(s.now);
    ui.dark = dark;
    ui.block.set_dark(dark);
    ui.block.set_surface(size.0 as f64, size.1 as f64, k as f64);
    ui.reduced = true;
    ui.show_console(id);
    ui.reduced = false;
    ui.set_keyboard(true);
    s.ui = ui;
    s.slab = s.gl.slab();
    s.win.reset();
    s.frame(false);
}

pub fn start(s: &mut Show) {
    show(s, "ps5", |_, _| {});
}

/// `situ:g-veille` et les autres.
pub fn situation(s: &mut Show, k: &str) -> Result<(), String> {
    // Les feuilles d'association s'ouvrent sur la PS4, pas encore associée.
    let pairing = |s: &mut Show, sheet: Sheet, code: &str, snag: Option<Snag>| {
        show(s, "ps4", |_, _| {});
        let e = &mut s.ui.console_page().entry;
        (e.account, e.code, e.snag) = ("Camille_K".into(), code.into(), snag);
        s.ui.open_consoles(sheet);
        s.frame(false);
    };
    match k {
        "g-ps4" => show(s, "ps4", |c, a| c.accounts = a.to_vec()),
        "g-veille" => show(s, "ps5", |c, _| c.power = Power::Rest),
        "g-hors" => show(s, "ps5", |c, _| c.power = Power::Offline),
        "g-relais" => show(s, "ps5", |c, _| c.power = Power::Away),
        "g-reseau" => show(s, "ps4", |_, _| {}),
        "g-comptes" => pairing(s, Sheet::Which, "", None),
        "g-sony" => pairing(s, Sheet::SignIn, "", None),
        "g-main" => pairing(s, Sheet::ByHand, "", None),
        "g-code" => pairing(s, Sheet::Code, "", None),
        "g-refus" => pairing(s, Sheet::Code, "40961872", Some(Snag::Code)),
        "g-muet" => pairing(s, Sheet::Code, "40961873", Some(Snag::Silent)),
        "g-crefus" => pairing(s, Sheet::Refused, "", None),
        "g-pret" => pairing(s, Sheet::Paired, "", None),
        "g-liste" | "g-envoyer" => { start(s); s.ui.open_consoles(if k == "g-liste" { Sheet::List } else { Sheet::Send }); s.frame(false); }
        "g-recevoir" | "g-telerecevoir" => {
            start(s);
            s.ui.open_consoles(Sheet::Receive);
            s.ui.receiving(Some(("482913".into(), 300_000.0)));
            s.frame(false);
        }
        "g-image" | "g-touches" | "g-manette" => {
            start(s);
            s.ui.open_console_settings(match k { "g-image" => "image", "g-touches" => "commandes", _ => "manette" });
            s.frame(false);
        }
        "g-tele" => start(s),
        // La partie est une session : sa barre et ses avis viennent de l'écran de session.
        "g-partie" | "g-telepartie" => return Err("la partie est dans l'écran de session".into()),
        _ => return Err(format!("situation inconnue : {k}")),
    }
    Ok(())
}

pub fn obey(s: &mut Show, a: ConsoleAsk) {
    let t = s.now;
    if let ConsoleAsk::Play { .. } = a {
        // Le réveil dure une seconde et demie, chaque étape 640 millisecondes (`jeux.js`).
        let asleep = s.ui.console().is_some_and(|c| c.power == Power::Rest);
        s.replies = if asleep { vec![(t + 1500.0, Reply::Stage(Stage::Connecting))] } else { s.ui.stage(Stage::Connecting); vec![(t + 640.0, Reply::Stage(Stage::FirstImages))] };
    }
}
