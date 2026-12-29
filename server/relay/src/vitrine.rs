//! KYBERNOW_VITRINE : les écrans du relais avec les données exactes des maquettes 0.90, pour le banc
//! (`tests/maquettes`, `vitrine/CONTRAT.md`). Ce sont les vraies fonctions des pages, écrites dans des
//! fichiers : `KN_PAGES_DIR=<dossier> cargo test --features vitrine ecrire_la_vitrine`, puis
//! `BANC_PAGES=<dossier> node banc.mjs essaie relais`. Jamais compilé dans une version livrée.

use std::path::{Path, PathBuf};

use kybernow_tunnel::access::{Right, Rights};

use crate::accounts::links::AccessLink;
use crate::accounts::orgs::{EnrollToken, Group, Kind, LogLine, Member, Role};
use crate::accounts::pages::console::{self, AllPeopleView, ComputerCard, ComputersView, DeployView, Edit, FamiliesView, Granted, Later, Opened, OrgCard, OrgComputer, OrgView, PeopleView, PersonRow, RemoteConfirm, Shell, Tab, Welcome};
use crate::accounts::pages::{self as compte, AccountView, AskedFrom, DeviceView, Forgot, Leaving, Notice, OwnerChoice, PasskeyView, Registration, SessionView, SignUp, SignUpErrors, View};
use crate::accounts::password::Weak;
use crate::gestion_pages::{self as gestion, AccountRow, AccountsView, App, Asking, DevicesView, Frame, Health, HomeView, List, Live, Machine, SsoView, Tab as Tab90, TeamCard, Trial, VersionView};
use crate::pages::{self, Home, Lang, LogState};
use crate::{assets, ui};

const QR: &str = include_str!("../tests/data/vitrine-qr.svg");
/// Le défilement au bas de la page, que le banc photographie (`….bas`).
/// C'est le corps qui défile ici : le banc photographie le haut du document, comme dans les maquettes.
const BOTTOM: &str = "<style>html{height:100%;overflow:hidden}body{height:100%;min-height:0;overflow-y:auto}</style><script>{const b=()=>document.body.scrollTo(0,1e6);b();addEventListener('load',b);document.fonts.ready.then(b);setInterval(b,100)}</script>";

/// Un texte dans la langue de l'écran, tel que l'écrivent les maquettes.
fn l(lang: Lang, fr: &'static str, en: &'static str) -> &'static str {
    if lang == Lang::Fr { fr } else { en }
}

struct Sheet {
    dir: PathBuf,
    lang: Lang,
    done: Vec<String>,
}

impl Sheet {
    fn put(&mut self, id: &str, html: &str) {
        // Le curseur n'est pas posé d'office : les maquettes montrent les champs au repos.
        let html = if id.starts_with("relay.") { html.to_string() } else { html.replace(" autofocus", "") };
        std::fs::write(self.dir.join(format!("{id}.{}.html", self.lang.code())), html).unwrap();
        self.done.push(id.to_string());
    }

    /// Un écran de `relais2` défilé jusqu'à `end` (un sélecteur), plus la marge du bas de la colonne
    /// des maquettes : la vraie page continue dessous (le pied, les réglages qu'elles n'ont pas).
    fn bottom(&mut self, id: &str, html: &str, end: &str) {
        for (id, margin) in [(format!("relais2.{id}.bas"), 60), (format!("relais2.tel.{id}.bas"), 50)] {
            let to = format!("(()=>{{const e=[...document.querySelectorAll('{end}')].at(-1).getBoundingClientRect();return document.body.scrollTop+e.bottom+{margin}-innerHeight}})()");
            self.put(&id, &html.replace("</body>", &format!("{}</body>", BOTTOM.replace("1e6", &to))));
        }
    }

    /// Un écran de `relais2`, à l'ordinateur et au téléphone, en haut et en bas.
    fn both(&mut self, id: &str, html: &str) {
        for id in [format!("relais2.{id}"), format!("relais2.tel.{id}")] {
            self.put(&id, html);
            self.put(&format!("{id}.bas"), &html.replace("</body>", &format!("{BOTTOM}</body>")));
        }
    }
}

fn registration() -> Registration {
    Registration { challenge: "defi".into(), user_id: "dXNlcg".into(), user_name: "camille@exemple.org".into(), display_name: "Camille".into(), exclude: vec![], password: false }
}


fn public(s: &mut Sheet) {
    let offer = Home { accounts: true, sign_up: true, sso: vec![(l(s.lang, "Studio Méridien", "Studio Meridien").into(), "/compte/sso/0".into())] };
    let home = |notice, typed| pages::home(s.lang, notice, typed, &offer);
    let (plain, short, unknown) = (home(None, ""), home(Some(pages::Notice::BadCode), "12"), home(Some(pages::Notice::Unknown), "999999"));
    let sending = home(None, "305718");
    s.put("relay.public", &plain);
    s.put("relay.public.court", &short);
    s.put("relay.public.inconnu", &unknown);
    let sent = "<script>addEventListener('load',()=>{const f=document.querySelector('form');f.addEventListener('submit',e=>e.preventDefault());f.requestSubmit()})</script></body>";
    s.put("relay.public.attente", &sending.replace("</body>", sent));
}

fn mail(lang: Lang) -> &'static str {
    l(lang, "camille@exemple.org", "camille@example.org")
}

fn forms(s: &mut Sheet) {
    let lang = s.lang;
    let address = mail(lang);
    let v = View { lang, csrf: "csrf", appareil: None, challenge: "defi" };
    s.both("form.connexion", &compte::sign_in(&v, "", None, true, true, &[]));
    s.both("form.connexion.erreur", &compte::sign_in(&v, address, Some(Notice::BadCredentials), true, true, &[]));
    s.both("form.inscription", &compte::sign_up(&v, SignUp::Open, "", "", &SignUpErrors::default()));
    let errors = SignUpErrors { email: true, password: Some(Weak::TooShort), missing: 3, terms: true, ..SignUpErrors::default() };
    s.both("form.inscription.erreur", &compte::sign_up(&v, SignUp::Open, "Camille", "camille@", &errors));
    s.both("form.verifier", &compte::verify(&v, address, "", None, false));
    s.both("form.verifier.erreur", &compte::verify(&v, address, "730 246", Some(Notice::WrongCode), false));
    let protect = compte::protect(&v, false, Some(&registration()));
    s.both("form.proteger", &protect);
    s.both("form.proteger.erreur", &protect.replace("data-passkey-error hidden", "data-passkey-error"));
    let setup = |typed, notice| compte::totp_setup(&v, QR, "JBSW Y3DP EHPK 3PXP", "otpauth://totp/x", false, typed, notice);
    s.both("form.appli", &setup("", None));
    s.both("form.appli.erreur", &setup("114 208", Some(Notice::WrongCode)));
    let codes = ["7f2k-91qa", "m4xd-83lp", "c9tr-20wb", "h6nv-57ye", "2qjs-48fk", "w8ga-16zt", "p3lm-74cx", "r5be-39uh", "k1vy-62dn", "t7qw-05jr"].map(String::from);
    s.both("form.secours", &compte::recovery_codes(&v, &codes, None));
    s.both("form.code", &compte::code(&v, "", None, false));
    s.both("form.code.erreur", &compte::code(&v, "902 117", Some(Notice::WrongCode), false));
    s.both("form.codeS", &compte::code(&v, "", None, true));
    s.both("form.codeS.erreur", &compte::code(&v, "7F2K-91QA", Some(Notice::WrongCode), true));
    // La demande du navigateur ne s'ouvre pas sur une photo.
    s.both("form.passkey", &compte::passkey_wait(&v, false).replace(" data-passkey-start", ""));
    s.both("form.passkey.erreur", &compte::passkey_wait(&v, true));
    s.both("form.oubli", &compte::forgot(&v, "", Forgot::Form(None)));
    s.both("form.oubli.erreur", &compte::forgot(&v, "camille@", Forgot::Form(Some(Notice::BadEmail))));
    s.both("form.oubliOk", &compte::forgot(&v, "", Forgot::Sent));
    s.both("form.nouveau", &compte::new_password(&v, "jeton", None, 0, None));
    s.both("form.nouveau.erreur", &compte::new_password(&v, "jeton", Some(Notice::Weak(Weak::Known)), 0, None));
}

fn approve(s: &mut Sheet) {
    let lang = s.lang;
    let address = mail(lang);
    let v = View { lang, csrf: "csrf", appareil: None, challenge: "defi" };
    let tv = l(lang, "Télé du salon", "Living-room TV");
    let tv_kind = format!("{tv} · Apple TV");
    let pc = l(lang, "PC du bureau", "Study PC");
    let laptop = l(lang, "Portable · Mac", "Laptop · Mac");
    s.both("appr.tvcode", &compte::tv_entry(&v, "", None));
    s.both("appr.tvcodeE", &compte::tv_entry(&v, "K7QP-22MD", Some(Notice::WrongCode)));
    let near = AskedFrom { other_network: None, ago: 40 };
    let far = AskedFrom { other_network: Some("203.0.113.24".into()), ago: 360 };
    // Les maquettes donnent aussi le modèle de l'appareil (« Télé du salon · Apple TV ») : les apps n'envoient que son nom.
    let with_kind = |html: String| html.replace(&format!("<span>{tv}</span>"), &format!("<span>{tv_kind}</span>"));
    s.both("appr.tv", &with_kind(compte::tv_approve(&v, "K7QP 24MD", tv, "Camille", address, Some(&near))));
    s.both("appr.tvloin", &with_kind(compte::tv_approve(&v, "K7QP 24MD", tv, "Camille", address, Some(&far))));
    s.both("appr.app", &compte::device_consent(&v, laptop, "Camille", address, "", "", false));
    s.both("appr.appautre", &compte::device_consent(&v, laptop, "Camille", address, "", "", true));
    s.both("appr.fait", &compte::tv_answered(&v, tv, true));
    s.both("appr.non", &compte::tv_answered(&v, tv, false));
    let owner = |id: &str, name: &'static str, family, detail: &'static str| OwnerChoice { id: id.into(), name: name.into(), family, detail: detail.into() };
    let orgs = [
        owner("org_a", l(lang, "Famille Martin", "Martin family"), true, l(lang, "Famille · 4 personnes · 1 ordinateur", "Family · 4 people · 1 computer")),
        owner("org_b", l(lang, "Studio Méridien", "Studio Meridien"), false, l(lang, "Équipe · 6 personnes · 3 ordinateurs", "Team · 6 people · 3 computers")),
    ];
    s.both("appr.ratt", &compte::attach(&v, "code", pc, "Camille", address, &orgs));
    let key = ["Y2xl".to_string()];
    let fields = [("station", "st"), ("nonce", "n"), ("retour", "r")];
    let confirm = |passkeys| RemoteConfirm { passkeys, sso: None, sso_done: false };
    s.both("appr.admin", &console::open_admin(&v, pc, ("Camille", address), "h", &fields, Some(&confirm(&key)), true));
    s.both("appr.adminloc", &console::admin_lan_only(&v, pc, Some("https://192.168.1.20:8443/")));
    s.both("appr.adminpk", &console::open_admin(&v, pc, ("Camille", address), "h", &fields, Some(&confirm(&[])), true));
    let station = l(lang, "Station 3D", "3D workstation");
    let rights = Rights::new([Right::Session, Right::Share]);
    // Minuit du lendemain : « jusqu'au 31 janvier 2027 ».
    s.both("appr.lien", &console::link_accept(&v, "/compte/lien/x", "Camille", station, &rights, Some(1_801_440_000), false));
    s.both("appr.lienmort", &console::link_dead(&v, "/compte/lien/x", Some("Camille"), false));
    let leaving = Leaving {
        computers: vec![pc.into(), station.into()],
        people: vec!["Inès".into(), l(lang, "Famille Martin", "Martin family").into()],
        orgs: vec![(l(lang, "Studio Méridien", "Studio Meridien").into(), compte::OrgFate::Kept("Nadia".into()))],
    };
    s.both("espace.sup", &compte::delete_account(&v, &key, &leaving, false, None));
}

/// « Vos ordinateurs » : un petit relais, un grand, et ce que le lot « Ouvrir dans le navigateur » montrera.
fn my_computers(s: &mut Sheet) {
    let lang = s.lang;
    let v = View { lang, csrf: "csrf", appareil: None, challenge: "defi" };
    let shell = Shell { name: "Camille".into(), email: mail(lang).into(), manager: true, ..Shell::default() };
    let txt = |key: &str, vars: &[(&str, &str)]| crate::textes::fill(crate::textes::text(lang, key), vars);
    let (control, station, lobby) = (l(lang, "Régie", "Control room"), l(lang, "Station 3D", "3D workstation"), l(lang, "PC de l’accueil", "Front desk PC"));
    let (since, till, when) = (l(lang, "12 min", "12 min"), l(lang, "18 h", "18:00"), l(lang, "hier", "yesterday"));
    let state = |dot, words| Some((dot, words));
    let taken = |p: &str| state("veille", txt("admin.features.etat.pris", &[("p", p), ("duree", since)]));
    let off = |more: &str| state("eteint", format!("{}{more}", txt("admin.features.etat.eteint", &[])));
    let card = |name: &str, online, detail: String, admin, later| ComputerCard { id: String::new(), name: name.into(), online, detail, manage: true, admin, later };
    let anyway = txt("admin.features.cpt.quand", &[]);
    let wake = txt("admin.features.reveil.reveiller", &[]);
    let first = card(control, true, String::new(), true, Later { web: Some(Right::Session), last: Some(txt("admin.features.cpt.dernier", &[("quand", when), ("duree", "1 h 12")])), ..Later::default() });
    let busy = |ask: bool| card(station, true, String::new(), true, Later { state: taken("Nadia"), button: Some(anyway.clone()), ask: ask.then(|| txt("admin.features.cpt.confirme", &[("n", "Nadia")])), ..Later::default() });
    let seen = l(lang, " · Vu hier", " · Seen yesterday");
    let asleep = card(lobby, false, txt("admin.features.etat.peut", &[("r", control)]), false, Later { state: off(seen), button: Some(wake.clone()), ..Later::default() });
    let asked = card(lobby, false, String::new(), false, Later { state: state("veille", txt("admin.features.reveil.envoye", &[("n", control)])), ..Later::default() });
    let awake = card(lobby, true, String::new(), false, Later { state: state("", txt("admin.features.reveil.ligne", &[("n", lobby)])), web: Some(Right::Session), ..Later::default() });
    let big = |ask, lobby: &ComputerCard| {
        let mut list = vec![first.clone(), busy(ask), lobby.clone()];
        list.push(card(l(lang, "Mac du plateau", "Set Mac"), true, txt("admin.features.etat.preteA", &[]), false, Later { state: state("veille", txt("admin.features.etat.prete", &[("p", "Sam"), ("heure", till)])), ..Later::default() }));
        list.push(card(l(lang, "Montage 2", "Editing 2"), false, txt("admin.features.etat.peutPas", &[]), false, Later { state: off(""), ..Later::default() }));
        list.push(card(l(lang, "PC des archives", "Archive PC"), true, txt("admin.features.etat.droitA", &[("p", "Rose")]), false, Later { state: state("eteint", txt("admin.features.etat.droit", &[])), dim: true, ..Later::default() }));
        for i in (6..40).filter(|i| i % 3 != 2) {
            let name = format!("PC {:02}", i + 1);
            let later = match i {
                22 | 31 if (i * 7) % 5 != 3 => Later { state: taken(if i == 22 { "Hugo" } else { "Inès" }), button: Some(anyway.clone()), ..Later::default() },
                _ if (i * 7) % 5 == 3 => Later { state: off(""), button: Some(wake.clone()), ..Later::default() },
                _ => Later { web: Some(Right::Session), ..Later::default() },
            };
            let on = (i * 7) % 5 != 3;
            let detail = if on { String::new() } else { txt("admin.features.etat.peut", &[("r", control)]) };
            list.push(card(&name, on, detail, false, later));
        }
        list
    };
    let page = |list: Vec<ComputerCard>, search: &str| {
        let total = list.len();
        let list = if search.is_empty() { list } else { list.into_iter().take(1).collect() };
        console::computers(&v, &ComputersView { invites: 0, list, total, search: String::new(), drawn: true, shell: shell.clone() }, None)
    };
    let scrolled = |html: &str, to: &str| html.replace("</body>", &format!("<script>{{const e=document.querySelector('.r-autres ul'),b=()=>e.scrollTo(0,{to});b();addEventListener('load',b);document.fonts.ready.then(b)}}</script></body>"));
    let whole = page(big(false, &asleep), "");
    s.put("relay.compte", &whole);
    s.put("relay.compte.2", &scrolled(&whole, "500"));
    s.put("relay.compte.bas", &scrolled(&whole, "1e6"));
    s.put("relay.compte.occupe", &page(big(true, &asleep), ""));
    s.put("relay.compte.reveil", &page(big(false, &asked), ""));
    s.put("relay.compte.reveil.ok", &page(big(false, &awake), ""));
    s.put("relay.compte.petit", &page(vec![first.clone(), busy(false), asleep.clone()], ""));
    // Les maquettes gardent l'ordinateur du haut pendant la recherche.
    let empty = format!("<ul><li class=\"vide\"><p class=\"r-vide\">{}</p></li></ul>", crate::textes::text(lang, "admin.features.cpt.rien"));
    let (a, b) = (whole.find("<ul><li>").unwrap(), whole.find("</ul><p class=\"r-note\">").unwrap() + 5);
    s.put("relay.compte.recherche", &format!("{}{empty}{}", &whole[..a], &whole[b..]).replace("name=\"nom\" type=\"search\" value=\"\"", "name=\"nom\" type=\"search\" value=\"zzz\""));
}

/// `/gestion` : l'accueil et ses cartes, les appareils, les comptes, les équipes, le SSO, la version.
fn management(s: &mut Sheet) {
    let lang = s.lang;
    let txt = |key: &str, vars: &[(&str, &str)]| crate::textes::fill(crate::textes::text(lang, key), vars);
    let frame = |here, pending| Frame { lang, csrf: "csrf", here, pending, accounts: true, by_account: true };
    let (control, station, lobby, desk) = (l(lang, "Régie", "Control room"), l(lang, "Station 3D", "3D workstation"), l(lang, "PC de l’accueil", "Front desk PC"), l(lang, "Poste de montage", "Editing workstation"));
    let teams = [l(lang, "Image", "Picture"), l(lang, "Son", "Sound"), l(lang, "Accueil", "Front desk")];
    let since = "12 min";
    let taken = |p: &str| txt("admin.features.etat.pris", &[("p", p), ("duree", since)]);
    let online = txt("admin.features.etat.libre", &[]);
    let off = txt("admin.features.etat.eteint", &[]);
    let anyway = txt("admin.features.cpt.quand", &[]);
    let wake = txt("admin.features.reveil.reveiller", &[]);
    let can = txt("admin.features.etat.peut", &[("r", control)]);
    let machine = |id: &str, name: &str, team: &str, live, words: String| Machine { id: id.into(), name: name.into(), team: team.into(), live, words, code: "7KD2-M9QX".into(), ..Machine::default() };
    let first = Machine { admin: true, web: Some(Right::Session), ..machine("regie", control, teams[1], Live::Linked, online.clone()) };
    let second = Machine { admin: true, later_button: anyway.clone(), ..machine("station", station, teams[0], Live::Session, taken("Nadia")) };
    let third = Machine { detail: can.clone(), later_button: wake.clone(), ..machine("accueil", lobby, teams[2], Live::Off, format!("{off}{}", l(lang, " · Vu hier", " · Seen yesterday"))) };
    let few = vec![first.clone(), second.clone(), third.clone()];
    let mut many = few.clone();
    many.push(Machine { detail: txt("admin.features.etat.preteA", &[]), ..machine("plateau", l(lang, "Mac du plateau", "Set Mac"), teams[0], Live::Linked, txt("admin.features.etat.prete", &[("p", "Sam"), ("heure", l(lang, "18 h", "18:00"))])) });
    many.push(Machine { detail: txt("admin.features.etat.peutPas", &[]), ..machine("montage2", l(lang, "Montage 2", "Editing 2"), teams[0], Live::Off, off.clone()) });
    let foreign = |id: &str, name: &str| Machine { detail: txt("admin.features.etat.droitA", &[("p", "Rose")]), ..machine(id, name, teams[2], Live::Linked, txt("admin.features.etat.droit", &[])) };
    many.push(foreign("archives", l(lang, "PC des archives", "Archive PC")));
    for i in 6..40usize {
        let (id, name) = (format!("pc{i}"), format!("PC {:02}", i + 1));
        let team = teams[i % 3];
        let dark = (i * 7) % 5 == 3;
        many.push(if i % 3 == 2 {
            Machine { live: if dark { Live::Off } else { Live::Linked }, ..foreign(&id, &name) }
        } else if dark {
            Machine { detail: can.clone(), later_button: wake.clone(), ..machine(&id, &name, team, Live::Off, off.clone()) }
        } else if i == 22 || i == 31 {
            Machine { later_button: anyway.clone(), ..machine(&id, &name, team, Live::Session, taken(if i == 22 { "Hugo" } else { "Inès" })) }
        } else {
            Machine { web: Some(Right::Session), ..machine(&id, &name, team, Live::Linked, online.clone()) }
        });
    }
    let ask = |name: &str, detail: &str, code: &str| Asking { code: code.into(), name: name.into(), detail: detail.into() };
    let laptop = l(lang, "Portable de Nadia", "Nadia’s laptop");
    let asking = vec![
        ask(laptop, l(lang, "KyberNow Link · Il y a 4 min", "KyberNow Link · 4 min ago"), "7KD2-M9QX"),
        ask(desk, l(lang, "KyberNow Station · Il y a 1 h", "KyberNow Station · 1 h ago"), "T4RW-82HF"),
    ];
    let relay = txt("relay.admin.version.current", &[("version", "0.90")]);
    let foot = vec![
        (Tab90::Accounts, "Nadia, Léo, Camille".to_string()),
        (Tab90::Teams, teams.join(", ")),
        (Tab90::Sso, txt("relay.admin.sso.on", &[("equipe", l(lang, "Studio Méridien", "Studio Meridien"))])),
        (Tab90::Version, format!("{relay} · {}", txt("relay.admin.version.ok", &[]))),
    ];
    // Un ordinateur que Camille ne peut pas ouvrir : en ligne sur la carte, sans pastille pleine dans les mots.
    let denied = txt("admin.features.etat.droit", &[]);
    let lent = txt("admin.features.etat.prete", &[("p", "Sam"), ("heure", l(lang, "18 h", "18:00"))]);
    let no_access = |html: String| {
        let dot = |html: String, words: &str, state| html.replace(&format!("{}<span>{words}", ui::dot("")), &format!("{}<span>{words}", ui::dot(state)));
        dot(dot(html, &denied, "eteint"), &lent, "veille")
    };
    let home = |machines: &[Machine], asking: &[Asking], open: &str| {
        let v = HomeView {
            health: Health::Good,
            asking: asking.to_vec(),
            machines: machines.to_vec(),
            sessions: machines.iter().filter(|m| m.live == Live::Session).count(),
            open: open.into(),
            foot: foot.clone(),
            later_size: Some(usize::from(machines.len() > 5)),
        };
        no_access(gestion::home(&frame(Tab90::Home, asking.len()), &v))
    };
    s.put("relay.accueil", &home(&few, &asking, ""));
    s.put("relay.accueil.fiche", &home(&few, &asking, "regie"));
    s.put("relay.accueil.grand", &home(&many, &asking, ""));
    s.put("relay.accueil.grand.fiche", &home(&many, &asking, &many[8].id));
    let mut accepted = few.clone();
    accepted.truncate(3);
    s.put("relay.accueil.accepte", &home(&accepted, &asking[1..], ""));
    s.put("relay.accueil.vide", &home(&accepted, &[], ""));
    // Les appareils.
    let app = |name: &str, seen: &str| App { code: "7KD2-M9QX".into(), name: name.into(), app: "KyberNow Link".into(), on: false, seen: seen.into() };
    let apps = vec![app(l(lang, "Tablette du plateau", "Set tablet"), l(lang, "Vu il y a 2 h", "Seen 2 h ago")), app(l(lang, "Télé de la salle de réunion", "Meeting room TV"), l(lang, "Vu lundi", "Seen on Monday"))];
    let devices = |machines: &[Machine], asking: &[Asking], list| {
        no_access(gestion::devices(&frame(Tab90::Devices, asking.len()), &DevicesView { asking: asking.to_vec(), approval: true, machines: machines.to_vec(), apps: apps.clone(), list, ..DevicesView::default() }))
    };
    s.put("relay.ordinateurs", &devices(&few, &asking, List::Computers));
    s.put("relay.ordinateurs.appareils", &devices(&few, &asking, List::Apps));
    let big = devices(&many, &asking, List::Computers);
    s.put("relay.ordinateurs.grand", &big);
    s.put("relay.ordinateurs.grand.bas", &big.replace("</body>", "<script>{const e=document.querySelector('.r-corps'),b=()=>e.scrollTo(0,1e6);b();addEventListener('load',b);document.fonts.ready.then(b)}</script></body>"));
    s.put("relay.ordinateurs.vide", &devices(&few, &[], List::Computers));
    // Les comptes.
    let company = l(lang, "Entreprise (SSO)", "Company (SSO)");
    let account = |name: &str, how: &str, teams: &str, seen: &str| AccountRow { email: name.to_lowercase(), name: name.into(), how: how.into(), teams: teams.into(), seen: seen.into(), ..AccountRow::default() };
    let rows = vec![
        account("Nadia", company, teams[0], l(lang, "Il y a 2 h", "2 h ago")),
        account("Léo", l(lang, "Mot de passe", "Password"), l(lang, "Aucune", "None"), l(lang, "Jamais connecté", "Never signed in")),
        account("Camille", company, &format!("{}, {}", teams[0], teams[1]), l(lang, "À l’instant", "Just now")),
        account("Sam", company, teams[1], l(lang, "Hier", "Yesterday")),
    ];
    // Les maquettes ne donnent que les noms ; la page dit aussi l'adresse.
    let accounts = |rows: Vec<AccountRow>, deleting: &str| {
        let mut html = gestion::accounts(&frame(Tab90::Accounts, 2), &AccountsView { rows: rows.clone(), deleting: deleting.into(), ..AccountsView::default() });
        for r in &rows {
            html = html.replace(&format!("<small>{}</small>", r.email), "");
        }
        html
    };
    s.put("relay.comptes", &accounts(rows.clone(), ""));
    s.put("relay.comptes.supprimer", &accounts(rows.clone(), "nadia"));
    let mut suspended = rows;
    suspended[0].suspended = true;
    s.put("relay.comptes.suspendu", &accounts(suspended, ""));
    // Les équipes.
    let card = |name: &str, people: &[&str], machines: Vec<Machine>| TeamCard { name: name.into(), people: people.iter().map(|p| p.to_string()).collect(), machines };
    let list = [card(teams[0], &["Nadia", "Camille", "Inès", "Hugo"], vec![second]), card(teams[1], &["Camille", "Sam"], vec![first]), card(teams[2], &["Rose"], vec![third])];
    s.put("relay.equipes", &gestion::teams(&frame(Tab90::Teams, 2), &list));
    // Le SSO.
    let sso = |trial, last: &str| {
        let v = SsoView {
            providers: vec![l(lang, "Studio Méridien", "Studio Meridien").into()],
            callback: format!("https://{}/sso/retour", ui::host()),
            password: txt("relay.admin.sso.regleV", &[]),
            trial,
            last: last.into(),
        };
        gestion::sso(&frame(Tab90::Sso, 2), &v)
    };
    let last = l(lang, "Aujourd’hui à 9 h 12, sans erreur", "Today at 9:12, no error");
    s.put("relay.sso", &sso(Trial::None, last));
    s.put("relay.sso.essai", &sso(Trial::Running, last));
    s.put("relay.sso.reussi", &sso(Trial::Passed, l(lang, "À l’instant", "Just now")));
    // La version.
    let line = |a: &str, b: &str| (a.to_string(), "", b.to_string());
    let version = VersionView {
        version: "0.90".into(),
        state: format!("{} · {}", txt("relay.admin.version.ok", &[]), l(lang, "Installé le 18 décembre 2026", "Installed on 18 December 2026")),
        notes: [
            l(lang, "Les demandes d’accès s’affichent dès l’accueil.", "Access requests show up on the home page."),
            l(lang, "Une équipe peut avoir sa propre teinte.", "A team can have its own colour."),
            l(lang, "Le journal garde trente jours au lieu de sept.", "The log keeps thirty days instead of seven."),
        ]
        .map(String::from)
        .to_vec(),
        running: vec![
            line(l(lang, "Relais", "Relay"), "0.90"),
            line(l(lang, "Fichier docker-compose", "docker-compose file"), l(lang, "À jour", "Up to date")),
            line(l(lang, "Certificat", "Certificate"), l(lang, "Valable jusqu’au 3 mars 2027", "Valid until 3 March 2027")),
            line(l(lang, "Base des comptes", "Accounts database"), l(lang, "Répond en 2 ms", "Answers in 2 ms")),
        ],
        command: None,
    };
    s.put("relay.version", &gestion::version(&frame(Tab90::Version, 2), &version));
    s.both("pages.gest", &gestion::login(lang, true, None));
    s.both("pages.gestE", &gestion::login(lang, true, Some(&crate::accounts::pages::esc(crate::textes::text(lang, "relay.pages.manager.thatIsntTheRightPassword")))));
}

/// Les e-mails, dans la fenêtre de lecture des maquettes : le vrai e-mail au milieu, sans sa feuille
/// générale (`body`), à la place de son corps ; et la version texte.
fn mails(s: &mut Sheet) {
    use crate::accounts::mail::{Message, compose};
    let lang = s.lang;
    let address = mail(lang);
    let (pc, station) = (l(lang, "PC du bureau", "Study PC"), l(lang, "Station 3D", "3D workstation"));
    let at = |time: &str| format!("{}{}{time}", pages::long_date(lang, NOW), l(lang, " à ", " at "));
    let (noon, night) = (at("14:32"), at("20:41"));
    let link = format!("https://{}/compte/…", ui::host());
    let link = link.as_str();
    let rights = console::rights_phrase(lang, &Rights::new([Right::Session]), true);
    let until = pages::long_date(lang, 1_801_396_800);
    let list = [
        ("verif", Message::Verify { code: "730264", link }),
        ("mdp", Message::Reset { link }),
        ("pris", Message::SignupTaken { sign_in: link, forgot: link }),
        ("secu", Message::PasswordChanged { when: &noon, from: "Safari, Mac", account: link, forgot: link, after: crate::accounts::mail::After::Nothing }),
        ("appareil", Message::NewDevice { device: l(lang, "Télé du salon, Apple TV", "Living-room TV, Apple TV"), computer: pc, person: None, when: &night, link }),
        ("ordi", Message::ComputerShared { by: "Camille", from: address, computer: station, rights: &rights, until: Some(&until), has_account: false, pending: false, link }),
        ("equipe", Message::OrgInvite { by: "Camille", from: address, org: l(lang, "Studio Méridien", "Studio Meridien"), kind: Kind::Team, role: Role::Member, has_account: true, link }),
        ("admin", Message::AdminOpened { by: "Camille", computer: pc, when: &noon, manager: false, link }),
        ("sup", Message::AccountDeleted),
    ];
    let site = format!("https://{}", ui::host());
    for (id, message) in list {
        let m = compose(&site, address, "Camille", lang, message);
        let dark = &m.html[m.html.find("<style>").unwrap()..m.html.find("</style>").unwrap() + 8];
        let card = &m.html[m.html.find("<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" width=\"100%\" style=\"max-width:560px").unwrap()..m.html.rfind("\n</td></tr></table>\n</body>").unwrap()];
        let card = card.replace(&format!("{site}/assets/"), "assets/");
        let text = m.text.trim_end();
        let from = format!("{} &lt;{}@{}&gt;<br>{}", crate::textes::text(lang, "relay.mail.kybernowShare"), crate::textes::text(lang, "relay.mail.noReply"), ui::host(), crate::textes::fill(crate::textes::text(lang, "relay.mail.to"), &[("m", address)]));
        let page = |body: &str| {
            let reader = "<style>html,body{height:100%;margin:0;overflow:hidden}.lecteur{height:100%;display:flex;flex-direction:column;background:var(--e1);font:400 16px/1.45 system-ui,sans-serif}.lecteur header{padding:20px 32px 16px;border-bottom:1px solid var(--l1)}.lecteur header b{font-size:20px;font-weight:650}.lecteur header p{margin-top:5px;font-size:14.5px;color:var(--br)}.lecteur .corps{flex:1;min-height:0;overflow:hidden;padding:26px 16px 50px}.lecteur .corps>table{margin:0 auto}.lecteur pre{margin:0 auto;max-width:620px;font:400 14px/1.6 var(--mono);letter-spacing:-.02em;white-space:pre-wrap;overflow-wrap:anywhere}</style>";
            let inner = format!("<main class=\"lecteur\"><header><b>{}</b><p>{from}</p></header><div class=\"corps\">{body}</div></main>", crate::accounts::pages::esc(&m.subject));
            ui::document(lang, ui::Doc { title: "mail", description: "", head: &format!("{dark}{reader}") }, &inner)
        };
        s.put(&format!("relais2.mail.{id}"), &page(&card));
        s.put(&format!("relais2.mail.{id}.texte"), &page(&format!("<pre>{}</pre>", crate::accounts::pages::esc(text))));
    }
}

/// L'heure des maquettes : le 28 décembre 2026, à midi.
const NOW: i64 = 1_798_459_200;
const DAY: i64 = 86_400;

fn space(s: &mut Sheet) {
    let lang = s.lang;
    let v = View { lang, csrf: "csrf", appareil: None, challenge: "defi" };
    let shell = Shell { name: "Camille".into(), email: mail(lang).into(), ..Shell::default() };
    let (family, team) = (l(lang, "Famille Martin", "Martin family"), l(lang, "Studio Méridien", "Studio Meridien"));
    let (pc, station, desk, lobby, control) = (l(lang, "PC du bureau", "Study PC"), l(lang, "Station 3D", "3D workstation"), l(lang, "Poste de montage", "Editing workstation"), l(lang, "PC de l’accueil", "Front desk PC"), l(lang, "Régie", "Control room"));
    // Le tour d'accueil.
    for (i, id) in ["accueil", "accueil.2", "accueil.3", "accueil.4"].into_iter().enumerate() {
        let w = Welcome { register: Some(registration()), ..Welcome::default() };
        s.both(&format!("espace.{id}"), &console::welcome(&v, i as u8, &w));
    }
    // Un ordinateur.
    let person = |i: i64, edit, icon, name: &str, detail: String| PersonRow { grant: (i > 0).then_some(i), edit, icon, name: name.into(), detail, rights: Rights::new([Right::Session]), until: None, loss: Default::default() };
    let until = console::until_words(lang, 1_801_440_000, NOW);
    let (session, lend) = (Rights::new([Right::Session]), Rights::new([Right::Lend]));
    let rows = vec![
        person(0, Edit::No, "", "Camille", l(lang, "Propriétaire : tout", "Owner: everything").into()),
        person(1, Edit::Person("ines".into()), "", "Inès", format!("{}, {until}", console::rights_phrase(lang, &session, true))),
        person(2, Edit::Target("org_a".into()), "home", family, format!("{} · {}", console::rights_phrase(lang, &lend, true), console::people_word(lang, 4))),
        person(3, Edit::Invite(NOW + 6 * DAY), "lettre", l(lang, "hugo@exemple.org", "hugo@example.org"), console::invite_state(lang, NOW - DAY, NOW)),
    ];
    let link = AccessLink {
        id: 1,
        station: "st".into(),
        hint: String::new(),
        rights: Rights::new([Right::Share]),
        link_expires_at: NOW + 6 * DAY + 3600,
        access_expires_at: None,
        created_by: None,
        created_by_name: "Camille".into(),
        created_at: 0,
        used_by: None,
        used_by_name: String::new(),
        used_at: None,
        revoked_at: None,
    };
    let computer = PeopleView {
        confirm: None,
        id: "st".into(),
        name: pc.into(),
        online: true,
        detail: "Windows 11 Pro".into(),
        rows,
        manage: true,
        shared: false,
        can_detach: true,
        my_rights: session.clone(),
        admin_needs_2fa: false,
        targets: vec![("org_a".into(), family.into())],
        form: (String::new(), session.clone(), String::new()),
        admin: true,
        links: vec![link],
        new_link: None,
        link_form: (session.clone(), 7, String::new()),
        link_open: false,
        known: vec![],
        moves: vec![("org_a".into(), family.into())],
        ask_who: None,
        now: NOW,
        shell: shell.clone(),
        web: Some(Right::Session),
        no_web: String::new(),
    };
    let page = console::people(&v, &computer, None);
    s.both("espace.ordi", &page);
    s.bottom("espace.ordi", &page, ".w-col");
    // Le panneau ouvert : l'ouverture n'est plus l'action principale.
    let add = page.replace("class=\"w-pan\" id=\"ajouter\"", "class=\"w-pan ouvert\" id=\"ajouter\"").replace("web pr", "web ");
    s.both("espace.ordiAdd", &add);
    // Le panneau défile avec la page.
    let end = "<style>html{height:100%;overflow:hidden}body{height:100%;min-height:0;overflow-y:auto}</style><script>{const b=()=>{const c=document.querySelector('.w-col').getBoundingClientRect(),m=innerWidth<620?50:60;document.body.scrollTo(0,document.body.scrollTop+c.bottom+m-innerHeight);P()},P=()=>document.querySelector('.w-pan.ouvert').scrollTo(0,1e6);b();addEventListener('load',b);document.fonts.ready.then(b);setInterval(b,100)}</script></body>";
    for id in ["relais2.espace.ordiAdd.bas", "relais2.tel.espace.ordiAdd.bas"] {
        s.put(id, &add.replace("</body>", end));
    }
    // Les personnes.
    let opened = |name: &str, words: String| Opened { id: "st".into(), name: name.into(), words };
    let granted = |name: &str, computers| Granted { key: "compte:1".into(), name: name.into(), icon: "", detail: String::new(), computers, loss: Default::default() };
    let words = |r| console::rights_phrase(lang, &Rights::new([r]), false);
    let people = AllPeopleView {
        rows: vec![
            granted("Inès", vec![opened(pc, words(Right::Session))]),
            granted("Léa", vec![opened(pc, format!("{}{}", words(Right::Lend), l(lang, ", avec Famille Martin", ", with Martin family")))]),
            granted("Hugo", vec![opened(station, words(Right::Share)), opened(pc, words(Right::Session))]),
        ],
        computers: vec![("st".into(), pc.into())],
        shell: shell.clone(),
    };
    s.both("espace.pers", &console::all_people(&v, &people, None));
    // Les familles et équipes.
    let card = |id: &str, name: &str, kind, members, computers| OrgCard { id: id.into(), name: name.into(), kind, role: Role::Owner, members, computers };
    let families = FamiliesView { orgs: vec![card("org_a", family, Kind::Family, 4, 1), card("org_b", team, Kind::Team, 6, 3)], shell: shell.clone() };
    s.both("espace.fam", &console::families(&v, &families));
    s.both("espace.famN", &console::create_org(&v, family, Some(Kind::Family), true, &shell, None));
    let member = |i, name: &str, role, two_factor| Member { account: i, name: name.into(), email: String::new(), role, joined_at: 0, two_factor, groups: vec![], mark: String::new() };
    let (image, sound) = (l(lang, "Image", "Picture"), l(lang, "Son", "Sound"));
    let group = |id, name: &str, members: &[&str]| Group { id, name: name.into(), members: members.iter().map(|m| (0, m.to_string())).collect() };
    let machine = |name: &str, online, closed, access: &str| OrgComputer { id: "st".into(), name: name.into(), online, access: access.into(), closed, admin: false, web: (!closed).then_some(Right::Session) };
    let picture = l(lang, "Ouvert au groupe Image", "Open to the Picture group");
    let line = |at, text: &str| LogLine { at, kind: text.into(), actor_name: String::new(), detail: serde_json::Value::Null, ip: None };
    let midnight = NOW - NOW.rem_euclid(DAY);
    let hm = |h: i64, m: i64| midnight + h * 3600 + m * 60;
    let org = OrgView {
        member_losses: vec![],
        id: "org_b".into(),
        name: team.into(),
        kind: Kind::Team,
        role: Role::Owner,
        manage: true,
        needs_2fa: false,
        tab: Tab::Members,
        me: 1,
        members: vec![member(1, "Camille", Role::Owner, true), member(2, "Nadia", Role::Owner, true), member(3, "Inès", Role::Admin, true), member(4, "Hugo", Role::Member, false)],
        invites: vec![],
        groups: vec![group(1, image, &["Nadia", "Camille", "Inès", "Hugo"]), group(2, sound, &["Camille", "Sam"])],
        group_opens: vec![(1, vec![desk.into(), station.into()]), (2, vec![control.into()])],
        computers: vec![
            machine(desk, true, false, picture),
            machine(station, true, false, picture),
            machine(control, true, false, l(lang, "Ouvert au groupe Son", "Open to the Sound group")),
            machine(lobby, false, true, l(lang, "Propriétaires et administrateurs seulement", "Owners and administrators only")),
        ],
        station_groups: vec![],
        group_targets: vec![],
        log: vec![
            line(hm(14, 32), l(lang, "Nadia a ouvert Station 3D, 1 h 12", "Nadia opened 3D workstation, 1 h 12")),
            line(hm(11, 5), l(lang, "Camille a ajouté Hugo au groupe Image", "Camille added Hugo to the Picture group")),
            line(hm(10, 48), l(lang, "Sam a ouvert Régie, 34 min", "Sam opened Control room, 34 min")),
            line(hm(9, 12), l(lang, "Régie a été rattachée à l’équipe", "Control room was linked to the team")),
        ],
        known: vec![],
        now: NOW,
        shell: shell.clone(),
    };
    let page = console::org(&v, &org, None);
    s.both("espace.eq", &page);
    s.bottom("espace.eq", &page, "#roles");
    s.both("espace.eqG", &console::org(&v, &OrgView { tab: Tab::Groups, ..org.clone() }, None));
    s.both("espace.eqO", &console::org(&v, &OrgView { tab: Tab::Computers, ..org.clone() }, None));
    s.both("espace.eqJ", &console::org(&v, &OrgView { tab: Tab::Log, ..org }, None));
    let token = |id, name: &str, used, expires_at| EnrollToken { id, name: name.into(), hint: String::new(), max_stations: 12, used, grp: None, group_name: None, whole_org: false, rights: Rights::new([]), created_at: 0, expires_at, revoked_at: None, sgroup: None, sgroup_name: None };
    let deploy = DeployView {
        id: "org_b".into(),
        name: team.into(),
        role: Role::Owner,
        tokens: vec![(token(1, l(lang, "Salle de montage", "Editing room"), 4, 1_800_057_600), vec![]), (token(2, l(lang, "Accueil", "Front desk"), 2, NOW - DAY), vec![])],
        groups: vec![],
        station_groups: vec![],
        new_token: None,
        command: "KyberNow-Station-Setup.exe /S /TOKEN={token}".into(),
        now: NOW,
        shell: shell.clone(),
    };
    s.both("espace.eqD", &console::deploy(&v, &deploy, None));
    let fresh = DeployView { new_token: Some(("kn-enr-7F2K91QAM4XD83LP".into(), l(lang, "Le groupe Image", "The Picture group").into())), ..deploy };
    s.both("espace.eqD.jeton", &console::deploy(&v, &fresh, None).replace(" hidden><svg", "><svg"));
    // Compte et sécurité.
    let session = |id, device: &str, seen_at, current| SessionView { id, device: device.into(), created_at: 0, seen_at, current };
    let key = |id, name: &str| PasskeyView { id, name: name.into(), created_at: 0, seen_at: None };
    let account = AccountView {
        mail: true,
        email: mail(lang).into(),
        name: "Camille".into(),
        totp_on: true,
        recovery_left: 8,
        sessions: vec![session(1, l(lang, "Safari sur Mac", "Safari on Mac"), NOW, true), session(2, l(lang, "Firefox sur Windows", "Firefox on Windows"), NOW - 3 * DAY, false)],
        devices: vec![
            DeviceView { id: 1, name: l(lang, "Télé du salon", "Living-room TV").into(), tv: true, created_at: 0, seen_at: NOW - 1500 },
            DeviceView { id: 2, name: l(lang, "Portable", "Laptop").into(), tv: false, created_at: 0, seen_at: NOW - DAY },
        ],
        passkeys: vec![key(1, l(lang, "iPhone de Camille", "Camille’s iPhone")), key(2, l(lang, "Portable", "Laptop"))],
        register: Some(registration()),
        now: NOW,
        sso: vec![],
        sso_session: false,
        has_password: true,
        password_changed: Some(1_796_256_000),
    };
    // Les maquettes disent aussi le réseau d'un navigateur connecté : le relais ne le garde pas.
    let (ago, from) = (l(lang, "Il y a 3 jours", "3 days ago"), l(lang, ", réseau 198.51.100.7", ", network 198.51.100.7"));
    let page = compte::account(&v, &account, &shell, None).replace(ago, &format!("{ago}{from}"));
    s.both("espace.secu", &page);
    s.bottom("espace.secu", &page, ".w-col");
}

fn others(s: &mut Sheet) {
    let lang = s.lang;
    s.both("pages.introuv", &pages::not_found(lang));
    s.both("pages.horsl", &pages::offline(lang, "/", "/"));
    s.both("pages.muet", &pages::not_answering(lang, "/", "/"));
    s.both("pages.sanscpt", &pages::no_accounts(lang, Some("kybernow://compte?erreur=sans_comptes")));
    let privacy = pages::Privacy {
        accounts: true,
        operator: l(lang, "Studio Méridien", "Studio Meridien"),
        contact: l(lang, "relais@exemple.org", "relay@example.org"),
        date: &pages::long_date(lang, 1_797_552_000),
        details: false,
    };
    s.both("pages.conf", &pages::privacy_with(lang, privacy));
    let ready = LogState::Ready { device: l(lang, "Télé du salon", "Living-room TV"), line: l(lang, "kybernow-journal.txt · 184\u{A0}Ko", "kybernow-journal.txt · 184\u{A0}KB") };
    s.both("pages.journal", &pages::journal_with(lang, ready));
    s.both("pages.journalE", &pages::journal_with(lang, LogState::Gone));
}

pub fn write(dir: &Path) -> Vec<String> {
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    for name in assets::NAMES {
        std::fs::write(dir.join("assets").join(name), assets::get(name).unwrap().body).unwrap();
    }
    let mut all = Vec::new();
    for lang in [Lang::Fr, Lang::En] {
        ui::set_host(l(lang, "relais.exemple.org", "relay.example.org"));
        let mut s = Sheet { dir: dir.to_path_buf(), lang, done: Vec::new() };
        public(&mut s);
        forms(&mut s);
        approve(&mut s);
        my_computers(&mut s);
        management(&mut s);
        space(&mut s);
        others(&mut s);
        mails(&mut s);
        all = s.done;
    }
    all
}

#[test]
fn ecrire_la_vitrine() {
    let dir = std::env::var_os("KN_PAGES_DIR").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join(format!("kn-vitrine-{}", std::process::id())));
    let written = write(&dir);
    assert!(written.len() > 100);
    if std::env::var_os("KN_PAGES_DIR").is_none() {
        let _ = std::fs::remove_dir_all(&dir);
    }
}
