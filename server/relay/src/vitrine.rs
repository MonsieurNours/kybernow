//! KYBERNOW_VITRINE : les écrans du relais avec les données exactes des maquettes 0.90, pour le banc
//! (`tests/maquettes`, `vitrine/CONTRAT.md`). Ce sont les vraies fonctions des pages, écrites dans des
//! fichiers : `KN_PAGES_DIR=<dossier> cargo test --features vitrine ecrire_la_vitrine`, puis
//! `BANC_PAGES=<dossier> node banc.mjs essaie relais`. Jamais compilé dans une version livrée.

use std::path::{Path, PathBuf};

use kybernow_tunnel::access::{Right, Rights};

use crate::accounts::pages::console::{self, RemoteConfirm};
use crate::accounts::pages::{self as compte, AskedFrom, Forgot, Leaving, Notice, OwnerChoice, Registration, SignUp, SignUpErrors, View};
use crate::accounts::password::Weak;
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
    s.both("form.nouveau", &compte::new_password(&v, "jeton", None, 0));
    s.both("form.nouveau.erreur", &compte::new_password(&v, "jeton", Some(Notice::Weak(Weak::Known)), 0));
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
        others(&mut s);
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
