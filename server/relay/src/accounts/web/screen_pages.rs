//! « Ouvrir dans le navigateur » : le départ et le retour chez le relais
//! (docs/ouvrir-dans-le-navigateur.md, « Du relais à la session », étapes 1, 2 et 4).
//!
//! `POST /compte/ecran` (formulaire) vérifie le compte, ses droits et la Station, note que ce navigateur
//! part d'ici, puis mène chez elle. Elle tire son `nonce` et revient à `GET /compte/ouvrir-ecran`, qui
//! délivre le jeton d'écran vers l'adresse de cette Station, et aucune autre. Un retour qui ne suit pas
//! un départ de ce navigateur demande d'abord.

use kybernow_tunnel::access::{Right, Rights};
use kybernow_tunnel::id::{base32_lower, is_station_id};

use super::super::Limited;
use super::super::pages::{self, Notice, console};
use super::super::screens::{Closed, ScreenRow};
use super::super::store::{Account, Session};
use super::super::stations::StationRow;
use super::admin_login::nonce_ok;
use super::device_pages::sign_in_first;
use super::{Cx, Reply, SESSION_COOKIE, b64, clear_cookie, device_name, set_cookie, to_sign_in, token_hash};
use crate::pages::{Lang, t};

/// Ce navigateur part vers cet ordinateur : `<échéance>.<signature>`.
const START_COOKIE: &str = "__Host-kn_ecran";
const START_SECS: i64 = 5 * 60;
/// Ce navigateur, au hasard ; il désigne, il ne prouve rien.
const BROWSER_COOKIE: &str = "__Host-kn_navigateur";
const BROWSER_SECS: i64 = 400 * 86_400;
const HERE: &str = "/compte/ouvrir-ecran";

/// Ce que signe le départ. La session est désignée par son cookie : la base reprend les numéros libérés.
fn start_data(cx: &Cx<'_>, station: &str, until: &str) -> String {
    let session = b64(&token_hash(cx.req.cookie(SESSION_COOKIE).unwrap_or("")));
    format!("ecran:{session}:{station}:{until}")
}

/// Ce navigateur vient-il de l'étape 1, pour cet ordinateur et dans cette session ? Une fois.
fn took_start(cx: &mut Cx<'_>, station: &str) -> bool {
    let Some(value) = cx.req.cookie(START_COOKIE).map(str::to_string) else { return false };
    cx.cookies.push(clear_cookie(START_COOKIE));
    let Some((until, sig)) = value.split_once('.') else { return false };
    until.parse::<i64>().is_ok_and(|u| u > cx.now) && cx.acc.keys.check(start_data(cx, station, until).as_bytes(), sig)
}

/// L'identifiant de ce navigateur pour ce compte : le même d'une fois à l'autre, différent d'un compte à
/// l'autre. Le cookie est tiré ici la première fois.
fn browser_of(cx: &mut Cx<'_>, account: &Account) -> String {
    let secret = match cx.req.cookie(BROWSER_COOKIE).filter(|c| c.len() == 43) {
        Some(c) => c.to_string(),
        None => b64(&super::super::random::<32>()),
    };
    cx.cookies.push(set_cookie(BROWSER_COOKIE, &secret, Some(BROWSER_SECS)));
    let mac = cx.acc.keys.secret_mac("navigateur", account.id, &secret);
    format!("nav_{}", base32_lower(&mac[..10]))
}

/// Pourquoi l'écran ne s'ouvre pas, et que faire.
fn closed(cx: Cx<'_>, account: &Account, why: Closed) -> Reply {
    match words(&cx, account, why) {
        Some((status, text)) => refused(cx, status, &text),
        None => cx.failed(),
    }
}

/// La raison à la place du bouton, sur la page de l'ordinateur ; vide pour qui n'a pas de droit d'écran.
pub(super) fn why_not(cx: &Cx<'_>, account: &Account, station: &StationRow) -> String {
    match cx.acc.screen_ready(account, &station.id) {
        Ok(_) | Err(Closed::NoRight | Closed::TwoFactor | Closed::Offline) => String::new(),
        Err(why) => words(cx, account, why).map(|(_, text)| text).unwrap_or_default(),
    }
}

fn words(cx: &Cx<'_>, account: &Account, why: Closed) -> Option<(u16, String)> {
    Some(match why {
        Closed::Failed => return None,
        Closed::NoRight => (
            403,
            cx.tr(
                "Votre compte n’a pas accès à l’écran de cet ordinateur. Demandez à la personne qui le gère de vous l’ouvrir.",
                "Your account has no access to this computer’s screen. Ask the person who manages it to open it to you.",
            ),
        ),
        Closed::TwoFactor => {
            let notice: Notice = cx.need_two_factor(account);
            (403, notice.text(cx.lang))
        }
        Closed::Offline => (409, cx.tr("Cet ordinateur est hors ligne.", "This computer is offline.")),
        Closed::TooOld => (
            409,
            cx.tr("KyberNow Station est à mettre à jour sur cet ordinateur. En attendant, ouvrez-le avec KyberNow Link.", "KyberNow Station needs an update on this computer. Meanwhile, open it with KyberNow Link."),
        ),
        Closed::Off => (
            409,
            cx.tr(
                "L’accès hors de chez vous est coupé sur cet ordinateur : il s’allume dans Admin, sur place.",
                "Access away from home is off on this computer: it is turned on in Admin, on site.",
            ),
        ),
        Closed::Suspended => (
            409,
            cx.tr(
                "L’ouverture dans un navigateur est suspendue sur cet ordinateur : elle se vérifie dans Admin, sur place.",
                "Opening in a browser is suspended on this computer: it is checked in Admin, on site.",
            ),
        ),
        Closed::NoCertificate => (
            409,
            cx.tr("Cet ordinateur prépare sa connexion chiffrée : réessayez dans quelques minutes.", "This computer is preparing its encrypted connection: try again in a few minutes."),
        ),
        Closed::NoKey => (
            409,
            cx.tr(
                "Vous n’avez pas encore de clé pour ouvrir cet ordinateur dans un navigateur. Elle s’ajoute dans Admin, sur place.",
                "You don’t have a key yet to open this computer in a browser. It is added in Admin, on site.",
            ),
        ),
        Closed::Lent => (
            409,
            cx.tr(
                "Cet ordinateur est prêté en ce moment. Il s’ouvrira ici une fois rendu.",
                "This computer is lent right now. It will open here once it is given back.",
            ),
        ),
    })
}

fn refused(cx: Cx<'_>, status: u16, text: &str) -> Reply {
    let page = pages::message(
        &cx.view(),
        HERE,
        &cx.tr("L’ordinateur ne s’ouvre pas ici", "The computer doesn’t open here"),
        text,
        ("/compte/ordinateurs", &cx.tr("Vos ordinateurs", "Your computers")),
    );
    cx.page(status, page)
}

/// Trop d'ouvertures depuis ce réseau : quand réessayer.
fn too_many(cx: Cx<'_>, wait: Limited) -> Reply {
    cx.limited(wait, |cx, notice| {
        let minutes = if let Notice::TooMany(m) = notice { m.max(1) } else { 1 };
        let text = match cx.lang {
            Lang::Fr => t(cx.lang, &format!("Trop d’ouvertures en peu de temps : réessayez dans {minutes} min. KyberNow Link, lui, s’ouvre toujours."), ""),
            Lang::En => format!("Too many openings in a short time: try again in {minutes} min. KyberNow Link still opens."),
        };
        pages::message(&cx.view(), HERE, &cx.tr("L’ordinateur ne s’ouvre pas ici", "The computer doesn’t open here"), &text, ("/compte/ordinateurs", &cx.tr("Vos ordinateurs", "Your computers")))
    })
}

/// `count` : l'écran s'ouvre vraiment.
fn limit(cx: &Cx<'_>, account: &Account, count: bool) -> Result<(), Limited> {
    cx.acc.limits.lock().unwrap_or_else(|e| e.into_inner()).screen(cx.req.ip, account.id, count)
}

/// `GET /compte/ecran?id=…` : depuis la gestion, le même départ, demandé ici.
pub(super) fn ask(cx: Cx<'_>) -> Reply {
    let Some((_, account)) = cx.full_session() else { return sign_in_first(cx) };
    let id = cx.req.query("id").unwrap_or("").to_string();
    if !is_station_id(&id) {
        return closed(cx, &account, Closed::NoRight);
    }
    let (station, rights) = match cx.acc.screen_ready(&account, &id) {
        Ok((station, rights, _)) => (station, rights),
        Err(why) => return closed(cx, &account, why),
    };
    let right = super::super::screens::strongest(&rights).unwrap_or(Right::Session);
    let page = console::open_screen_page(&cx.view(), &station.id, &station.name, right);
    cx.page(200, page)
}

/// `POST /compte/ecran` (`id`) : le départ.
pub(super) fn start(mut cx: Cx<'_>) -> Reply {
    let Some((_, account)) = cx.full_session() else { return to_sign_in(cx) };
    let id = cx.req.form("id").to_string();
    if !is_station_id(&id) {
        return closed(cx, &account, Closed::NoRight);
    }
    let origin = match cx.acc.screen_ready(&account, &id) {
        Ok((_, _, origin)) => origin,
        Err(why) => return closed(cx, &account, why),
    };
    if let Err(wait) = limit(&cx, &account, false) {
        return too_many(cx, wait);
    }
    let until = (cx.now + START_SECS).to_string();
    let sig = cx.acc.keys.sign(start_data(&cx, &id, &until).as_bytes());
    cx.cookies.push(set_cookie(START_COOKIE, &format!("{until}.{sig}"), Some(START_SECS)));
    // Une page, pas une redirection : `form-action 'self'` vaudrait pour toute la suite de l'envoi.
    let target = format!("{origin}/api/login/ecran/start?lang={}", cx.lang.code());
    let page = pages::go_to(
        &cx.view(),
        "/compte/ecran",
        &cx.tr("L’ordinateur s’ouvre", "Opening the computer"),
        &cx.tr("Rien ne se passe ? Continuez avec ce bouton.", "Nothing happening? Continue with this button."),
        &target,
        &cx.tr("Continuer", "Continue"),
    );
    cx.page(200, page)
}

/// `GET /compte/ouvrir-ecran?station=…&nonce=…&retour=…` : le retour de la Station. `POST` : la
/// personne confirme une ouverture que ce navigateur n'avait pas demandée d'ici.
pub(super) fn back(mut cx: Cx<'_>, post: bool) -> Reply {
    let get = |k: &str| if post { cx.req.form(k).to_string() } else { cx.req.query(k).unwrap_or("").to_string() };
    let (id, nonce, retour) = (get("station"), get("nonce"), get("retour"));
    if !is_station_id(&id) || !nonce_ok(&nonce) {
        let text = cx.tr("Cette demande ne vient pas d’un ordinateur KyberNow.", "This request doesn’t come from a KyberNow computer.");
        return refused(cx, 400, &text);
    }
    let Some((session, account)) = cx.full_session() else { return sign_in_first(cx) };
    let (station, rights, origin) = match cx.acc.screen_ready(&account, &id) {
        Ok(ready) => ready,
        Err(why) => return closed(cx, &account, why),
    };
    // L'adresse de cette Station, au caractère près.
    if retour != origin {
        let text = cx.tr("Cette adresse n’est pas celle de cet ordinateur.", "This address isn’t this computer’s.");
        return refused(cx, 400, &text);
    }
    if post {
        if cx.req.form("action") != "ouvrir" {
            let page = pages::done(&cx.view(), HERE, &cx.tr("Annulé", "Cancelled"), &cx.tr("L’ordinateur ne s’ouvre pas.", "The computer doesn’t open."), false);
            return cx.page(200, page);
        }
    } else if !took_start(&mut cx, &id) {
        let fields = [("station", id.as_str()), ("nonce", nonce.as_str()), ("retour", origin.as_str())];
        let page = console::open_screen_ask(&cx.view(), &station.name, (&account.name, &account.email), &fields);
        return cx.page(200, page);
    }
    deliver(cx, &session, &account, &station, &rights, nonce, &origin)
}

/// Le jeton d'écran, vers la Station, dans le fragment : jamais envoyé à un serveur ni gardé dans un journal.
fn deliver(mut cx: Cx<'_>, session: &Session, account: &Account, station: &StationRow, rights: &Rights, nonce: String, origin: &str) -> Reply {
    let device = match device_name(&cx.req.user_agent) {
        name if name.is_empty() => t(cx.lang, "Navigateur", "Browser"),
        name => name,
    };
    if let Err(wait) = limit(&cx, account, true) {
        return too_many(cx, wait);
    }
    let row = ScreenRow {
        id: nonce,
        station: station.id.clone(),
        account: account.id,
        session: Some(session.id),
        browser: browser_of(&mut cx, account),
        device,
        ip: Some(cx.ip()),
        opened_at: None,
    };
    let token = match cx.acc.screen_open(&row, account, rights) {
        Ok(Some(token)) => token,
        Ok(None) => {
            let text = cx.tr("Trop tard, ou déjà fait : repartez de « Vos ordinateurs ».", "Too late, or already done: start again from “Your computers”.");
            return refused(cx, 409, &text);
        }
        Err(e) => {
            tracing::warn!("écran : ouverture pas gardée : {e:#}");
            return cx.failed();
        }
    };
    tracing::info!(station = %station.id, bureau = rights.has(Right::Session), "jeton d'écran délivré");
    let page = pages::go_to(
        &cx.view(),
        HERE,
        &cx.tr("L’ordinateur s’ouvre", "Opening the computer"),
        &cx.tr("Rien ne se passe ? Ce bouton l’ouvre pendant deux minutes.", "Nothing happening? This button opens it for two minutes."),
        &format!("{origin}/api/login/ecran#token={token}"),
        &cx.tr("Ouvrir", "Open"),
    );
    cx.page(200, page)
}
