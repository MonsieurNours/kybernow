//! Les pages du SSO (docs/relais-prive-et-sso.md, 2 et 6) : `/compte/sso/<n>`
//! envoie le navigateur chez le fournisseur n, `/compte/sso/retour` en revient.
//! L'état de l'échange (`state`, `nonce`, vérificateur PKCE, et ce qu'on vient
//! faire) voyage dans un cookie signé, 10 minutes au plus.
//!
//! Quatre raisons d'aller chez le fournisseur :
//! - **se connecter** (`GET /compte/sso/<n>`) : la session s'ouvre, marquée SSO (elle vaut double
//!   authentification) ;
//! - **confirmer** l'ouverture d'Admin à distance (`POST /compte/ouvrir-admin`, `action=sso`) : une
//!   connexion refaite chez le fournisseur (`prompt=login`, `max_age`), notée sur la session ;
//! - **lier** son identité au compte connecté (`POST /compte/sso/lier`), même d'une autre adresse ;
//! - **essayer** le réglage depuis la gestion du relais (`GET /gestion/sso/essai`), sans rien ouvrir.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::digest;
use serde_json::{Value, json};

use super::super::pages::{Notice, PASSWORD_PAGE};
use super::super::sso::{Ask, FLOW_SECS, Provider};
use super::super::{Accounts, SsoRefusal, b64, random};
use super::{Cx, Reply, account_page, clear_cookie, device_pages, pages, set_cookie, to_sign_in};

/// L'échange en cours, signé.
pub const SSO_COOKIE: &str = "__Host-kn_sso";
/// Confirmer Admin à distance : une connexion chez le fournisseur de moins de 5 minutes (`max_age`).
pub const CONFIRM_AGE: i64 = 300;
/// Une confirmation vaut pour une ouverture d'Admin, dans ce temps.
pub const CONFIRM_SECS: i64 = 300;
/// `auth_time` peut précéder le départ de ce temps (horloges décalées).
const SKEW: i64 = 120;

/// Ce qu'on vient faire chez le fournisseur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Purpose {
    SignIn,
    /// Confirmer l'ouverture d'Admin à distance, puis revenir à cette page (`/compte/ouvrir-admin?…`).
    Confirm(String),
    Link,
    /// Essayer la connexion depuis `/gestion` : ni session, ni compte.
    Trial,
}

/// L'adresse de retour à déclarer chez le fournisseur.
pub fn redirect_uri(public_url: &str) -> String {
    format!("{public_url}/compte/sso/retour")
}

/// Le fournisseur `n`, réglé.
fn provider<'a>(cx: &Cx<'a>, n: &str) -> Option<(usize, &'a Provider)> {
    let acc = cx.acc;
    n.parse::<usize>().ok().and_then(|n| acc.sso.providers.get(n).map(|p| (n, p)))
}

/// Le fournisseur de cet émetteur, s'il est encore réglé.
pub(super) fn provider_of<'a>(cx: &Cx<'a>, issuer: &str) -> Option<(usize, &'a Provider)> {
    let acc = cx.acc;
    acc.sso.providers.iter().enumerate().find(|(_, p)| p.cfg.issuer.trim_end_matches('/') == issuer.trim_end_matches('/'))
}

/// Le premier fournisseur réglé lié à ce compte.
pub(super) fn linked_provider<'a>(cx: &Cx<'a>, account: i64) -> Option<(usize, &'a Provider)> {
    let ids = cx.acc.db().external_identities(account).unwrap_or_default();
    ids.iter().find_map(|(issuer, _)| provider_of(cx, issuer))
}

/// `/compte/sso/<n>` : vers le fournisseur, pour se connecter.
pub(super) fn start(cx: Cx<'_>, index: &str) -> Reply {
    let Some((n, _)) = provider(&cx, index) else {
        let lang = cx.lang;
        return cx.page(404, crate::pages::not_found(lang));
    };
    // « Changer de compte » de l'app, ou après une déconnexion : le fournisseur ne reprend pas la
    // personne d'avant (docs/relais-prive-et-sso.md, 4 et 6).
    let ask = Ask { select_account: cx.req.query("changer") == Some("1"), login: cx.relogin, max_age: None };
    begin(cx, n, Purpose::SignIn, None, ask)
}

/// Le départ : l'échange dans son cookie, puis le navigateur chez le fournisseur. Après un
/// formulaire (confirmer, lier, ou se connecter en chemin), une page qui y mène ([`Cx::leave`]).
pub(super) fn begin(mut cx: Cx<'_>, n: usize, purpose: Purpose, account: Option<i64>, ask: Ask) -> Reply {
    let acc = cx.acc;
    let provider = &acc.sso.providers[n];
    let (url, cookie) = match depart(acc, n, &purpose, account, ask, cx.now) {
        Ok(d) => d,
        Err(e) => {
            tracing::warn!(fournisseur = %provider.cfg.name, "SSO : {e:#}");
            return unavailable(cx, &provider.cfg.name);
        }
    };
    cx.cookies.push(cookie);
    cx.audit(account, "sso_depart");
    let title = match cx.lang {
        crate::pages::Lang::Fr => crate::pages::t(cx.lang, &format!("Vers {}", provider.cfg.name), ""),
        crate::pages::Lang::En => format!("To {}", provider.cfg.name),
    };
    let help = cx.tr("Connectez-vous chez votre fournisseur d’identité ; vous revenez ici ensuite.", "Sign in at your identity provider; you come back here afterwards.");
    cx.leave(&url, "/compte/connexion", &title, &help)
}

/// L'adresse chez le fournisseur `n`, et le cookie de l'échange.
fn depart(acc: &Accounts, n: usize, purpose: &Purpose, account: Option<i64>, ask: Ask, now: i64) -> anyhow::Result<(String, String)> {
    let provider = &acc.sso.providers[n];
    let discovery = provider.discovery(&*acc.sso.http)?;
    let state = URL_SAFE_NO_PAD.encode(random::<16>());
    let nonce = URL_SAFE_NO_PAD.encode(random::<16>());
    let verifier = URL_SAFE_NO_PAD.encode(random::<32>());
    let challenge = URL_SAFE_NO_PAD.encode(digest::digest(&digest::SHA256, verifier.as_bytes()));
    let (why, next) = match purpose {
        Purpose::SignIn => ("connexion", ""),
        Purpose::Confirm(next) => ("confirmer", next.as_str()),
        Purpose::Link => ("lier", ""),
        Purpose::Trial => ("essai", ""),
    };
    let flow = json!({
        "p": n, "state": state, "nonce": nonce, "verifier": verifier, "exp": now + FLOW_SECS,
        "at": now, "pour": why, "compte": account, "suite": next,
    })
    .to_string();
    let value = format!("{}.{}", b64(flow.as_bytes()), acc.keys.sign(format!("sso:{flow}").as_bytes()));
    let url = provider.authorize_url(&discovery, &redirect_uri(&acc.public_url), &state, &nonce, &challenge, ask);
    Ok((url, set_cookie(SSO_COOKIE, &value, Some(FLOW_SECS))))
}

/// « Essayer la connexion » de `/gestion`, chez le fournisseur `n` : le vrai chemin, sans ouvrir de session au retour.
pub fn trial(acc: &Accounts, n: usize, now: i64) -> anyhow::Result<(String, String)> {
    depart(acc, n, &Purpose::Trial, None, Ask { login: false, select_account: true, max_age: None }, now)
}

/// L'échange lu dans son cookie, s'il est signé et pas échu.
fn flow(cx: &Cx<'_>) -> Option<Value> {
    let raw = cx.req.cookie(SSO_COOKIE)?;
    let (data, sig) = raw.split_once('.')?;
    let flow = String::from_utf8(URL_SAFE_NO_PAD.decode(data).ok()?).ok()?;
    if !cx.acc.keys.check(format!("sso:{flow}").as_bytes(), sig) {
        return None;
    }
    let v: Value = serde_json::from_str(&flow).ok()?;
    (v.get("exp")?.as_i64()? >= cx.now).then_some(v)
}

/// `/compte/sso/retour?code=…&state=…` : le jeton vérifié, puis selon la raison du départ.
pub(super) fn back(mut cx: Cx<'_>) -> Reply {
    let acc = cx.acc;
    let flow = flow(&cx);
    cx.cookies.push(clear_cookie(SSO_COOKIE));
    let Some(flow) = flow else {
        let text = cx.tr("La connexion a pris trop de temps : recommencez.", "Sign-in took too long: start again.");
        return refused(cx, None, &text);
    };
    let s = |k: &str| flow.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let Some(provider) = flow.get("p").and_then(Value::as_u64).and_then(|n| acc.sso.providers.get(n as usize)) else {
        let text = cx.tr("Ce fournisseur n’est plus réglé sur ce relais.", "This provider is no longer set up on this relay.");
        return refused(cx, None, &text);
    };
    let name = provider.cfg.name.clone();
    // Un essai qui n'arrive pas au bout reste un échec.
    let n = flow.get("p").and_then(Value::as_u64).unwrap_or(0) as usize;
    let tested = |ok: bool| *acc.sso_tested.lock().unwrap_or_else(|e| e.into_inner()) = Some((cx.now, ok, n));
    let trial = s("pour") == "essai";
    if trial {
        tested(false);
    }
    if cx.req.query("state") != Some(s("state").as_str()) {
        tracing::warn!(fournisseur = %name, "SSO : retour avec un autre état, écarté");
        let text = cx.tr("La connexion n’a pas abouti : recommencez.", "Sign-in didn’t go through: start again.");
        return refused(cx, Some(&name), &text);
    }
    if let Some(e) = cx.req.query("error") {
        // Un code d'erreur (`access_denied`), jamais un texte libre : l'adresse de la page vient du navigateur.
        let code = if e.len() <= 64 && e.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') { e } else { "autre" };
        tracing::info!(fournisseur = %name, "SSO : refus du fournisseur ({code})");
        let text = cx.tr("Connexion annulée chez le fournisseur.", "Sign-in cancelled at the provider.");
        return refused(cx, Some(&name), &text);
    }
    let code = cx.req.query("code").unwrap_or_default().to_string();
    let identity = match provider.finish(&*acc.sso.http, &redirect_uri(&acc.public_url), &code, &s("verifier"), &s("nonce"), cx.now) {
        Ok(id) => id,
        Err(e) => {
            tracing::warn!(fournisseur = %name, "SSO : {e:#}");
            let text = cx.tr("La connexion n’a pas abouti : recommencez.", "Sign-in didn’t go through: start again.");
            return refused(cx, Some(&name), &text);
        }
    };
    if trial {
        tested(true);
        let text = cx.tr(
            "Le fournisseur a répondu et l’identité est vérifiée. Aucune session n’a été ouverte.",
            "The provider answered and the identity is verified. No session was opened.",
        );
        let href = format!("/gestion/sso?lang={}", cx.lang.code());
        let page = pages::go_to(&cx.view(), "/compte/connexion", crate::textes::text(cx.lang, "relay.admin.sso.reussi"), &text, &href, &cx.tr("Revenir à la gestion", "Back to management"));
        return cx.page(200, page);
    }
    // Confirmer, lier : pour le compte connecté dans ce navigateur, celui qui est parti d'ici.
    let purpose = s("pour");
    if purpose == "confirmer" || purpose == "lier" {
        let expected = flow.get("compte").and_then(Value::as_i64);
        let Some((session, account)) = cx.full_session().filter(|(_, a)| Some(a.id) == expected) else {
            let text = cx.tr("La connexion n’a pas abouti : recommencez.", "Sign-in didn’t go through: start again.");
            return refused(cx, Some(&name), &text);
        };
        let owner = acc.db().external_account(&identity.issuer, &identity.subject).ok().flatten().map(|a| a.id);
        if purpose == "lier" {
            if owner.is_some_and(|o| o != account.id) {
                cx.audit(Some(account.id), "sso_liaison_refusee");
                return account_page(cx, Some(Notice::SsoTaken(name)));
            }
            if owner.is_none() && acc.db().passkey_awaited(account.id).unwrap_or(true) {
                return account_page(cx, Some(Notice::NeedPasskey));
            }
            if owner.is_none() {
                if let Err(e) = acc.db().link_external(&identity.issuer, &identity.subject, account.id, cx.now) {
                    tracing::warn!("SSO : liaison : {e:#}");
                    return cx.failed();
                }
                cx.audit(Some(account.id), "sso_lie");
            }
            return account_page(cx, Some(Notice::SsoLinked(name)));
        }
        // Confirmer : l'identité liée à ce compte, authentifiée à l'instant (`auth_time`, demandé par `max_age`).
        if owner != Some(account.id) {
            cx.audit(Some(account.id), "sso_confirmation_refusee");
            let text = match cx.lang {
                crate::pages::Lang::Fr => crate::pages::t(cx.lang, &format!("Ce n’est pas l’identité {name} liée à votre compte."), ""),
                crate::pages::Lang::En => format!("This isn’t the {name} identity linked to your account."),
            };
            return refused(cx, Some(&name), &text);
        }
        let started = flow.get("at").and_then(Value::as_i64).unwrap_or(cx.now);
        if identity.auth_time.is_none_or(|t| t < started - SKEW) {
            tracing::info!(fournisseur = %name, "SSO : confirmation sans nouvelle connexion chez le fournisseur (auth_time)");
            let text = cx.tr(
                "Le fournisseur n’a pas redemandé la connexion : recommencez, ou confirmez avec une passkey.",
                "The provider didn’t ask you to sign in again: start again, or confirm with a passkey.",
            );
            return refused(cx, Some(&name), &text);
        }
        let _ = acc.db().set_sso_confirmed(session.id, Some(cx.now));
        cx.audit(Some(account.id), "sso_confirme");
        let next = s("suite");
        if !next.starts_with("/compte/ouvrir-admin?") || next.contains(['\r', '\n', '\\']) {
            return to_sign_in(cx);
        }
        return cx.redirect(next);
    }
    let account = match acc.sso_account(provider, &identity, cx.lang.code()) {
        Ok(id) => id,
        Err(SsoRefusal::Failed(e)) => {
            tracing::warn!("SSO : base des comptes : {e:#}");
            return cx.failed();
        }
        // Un compte de cette adresse a une application de codes : son code d'abord, puis l'identité s'y lie.
        Err(SsoRefusal::Code(account)) => {
            if acc.db().account(account).ok().flatten().is_none_or(|a| a.suspended()) {
                let text = Notice::Suspended.text(cx.lang);
                let mut r = refused(cx, Some(&name), &text);
                r.status = 403;
                return r;
            }
            let Some(session) = cx.open_session(account, false) else { return cx.failed() };
            let waiting = crate::accounts::SsoWaiting { account, issuer: identity.issuer.clone(), subject: identity.subject.clone(), token: identity.token.clone(), at: cx.now };
            acc.sso_waiting.lock().unwrap_or_else(|e| e.into_inner()).insert(session, waiting);
            cx.audit(Some(account), "sso_code_attendu");
            let q = cx.q();
            return cx.redirect(format!("/compte/code{q}"));
        }
        Err(why) => {
            tracing::info!(fournisseur = %name, "SSO : identité refusée ({why:?})");
            let text = match why {
                SsoRefusal::Passkey => match cx.lang {
                    crate::pages::Lang::Fr => crate::pages::t(cx.lang, &format!("Un compte existe déjà à cette adresse. Connectez-vous d’abord avec votre passkey, puis choisissez « Lier à {name} » dans « Compte et sécurité »."), ""),
                    crate::pages::Lang::En => format!("An account already exists at this address. Sign in with your passkey first, then choose “Link to {name}” in “Account and security”."),
                },
                SsoRefusal::Awaited => Notice::NeedPasskey.text(cx.lang),
                SsoRefusal::Domain => cx.tr("Cette adresse n’est pas acceptée par ce relais.", "This address isn’t accepted by this relay."),
                SsoRefusal::Unverified => cx.tr("Le fournisseur ne dit pas cette adresse vérifiée.", "The provider doesn’t report this address as verified."),
                _ => cx.tr("Le fournisseur ne donne pas d’adresse e-mail.", "The provider doesn’t give an email address."),
            };
            return refused(cx, Some(&name), &text);
        }
    };
    if acc.db().account(account).ok().flatten().is_some_and(|a| a.suspended()) {
        cx.audit(Some(account), "connexion_suspendu");
        let text = Notice::Suspended.text(cx.lang);
        let mut r = refused(cx, Some(&name), &text);
        r.status = 403;
        return r;
    }
    // La double authentification du fournisseur compte : la session s'ouvre entière, marquée SSO
    // (elle vaut double authentification, et « Se déconnecter » passe aussi chez le fournisseur).
    if let Some(id) = cx.open_session(account, true) {
        let _ = acc.db().set_session_sso(id, &identity.issuer, &identity.token);
    }
    cx.audit(Some(account), "connexion_sso");
    device_pages::after_sign_in(cx)
}

/// `POST /compte/sso/lier` (`p` : le fournisseur) : « Lier à {fournisseur} » de la page du compte.
pub(super) fn link(cx: Cx<'_>) -> Reply {
    let Some((_, account)) = cx.full_session() else { return to_sign_in(cx) };
    let Some((n, _)) = provider(&cx, cx.req.form("p")) else { return account_page(cx, None) };
    // Une identité liée vaut double authentification : la passkey d'avant doit d'abord avoir servi.
    if cx.acc.db().passkey_awaited(account.id).unwrap_or(true) {
        return account_page(cx, Some(Notice::NeedPasskey));
    }
    // `prompt=login` : la personne se connecte vraiment chez le fournisseur, pas une session déjà ouverte.
    begin(cx, n, Purpose::Link, Some(account.id), Ask { login: true, select_account: true, max_age: None })
}

/// `POST /compte/sso/delier` (`p` : le fournisseur) : « Délier », s'il reste un moyen de se connecter.
pub(super) fn unlink(cx: Cx<'_>) -> Reply {
    let acc = cx.acc;
    let Some((_, account)) = cx.full_session() else { return to_sign_in(cx) };
    let Some((_, provider)) = provider(&cx, cx.req.form("p")) else { return account_page(cx, None) };
    let issuer = provider.cfg.issuer.trim_end_matches('/').to_string();
    let name = provider.cfg.name.clone();
    let others = acc.db().external_identities(account.id).unwrap_or_default().into_iter().filter(|(i, _)| *i != issuer).any(|(i, _)| provider_of(&cx, &i).is_some());
    let password = !account.password.starts_with('!') && acc.sso.password_forbidden(&account.email).is_none();
    let passkeys = !acc.db().passkeys(account.id).unwrap_or_default().is_empty();
    if !(others || password || passkeys) {
        return account_page(cx, Some(Notice::SsoLastWay(name)));
    }
    if acc.db().unlink_external(&issuer, account.id).unwrap_or(0) > 0 {
        cx.audit(Some(account.id), "sso_delie");
    }
    account_page(cx, Some(Notice::SsoUnlinked(name)))
}

fn refused(cx: Cx<'_>, provider: Option<&str>, text: &str) -> Reply {
    let title = match provider {
        Some(p) => match cx.lang {
            crate::pages::Lang::Fr => crate::pages::t(cx.lang, &format!("Connexion avec {p}"), ""),
            crate::pages::Lang::En => format!("Sign in with {p}"),
        },
        None => cx.tr("Connexion", "Sign in"),
    };
    let back = cx.tr("Revenir à la connexion", "Back to sign-in");
    // La page entière : sans elle, un relais en `only` renverrait tout droit chez le fournisseur.
    let q = cx.q();
    let href = format!("/compte/connexion{q}&{PASSWORD_PAGE}=1");
    let page = pages::message(&cx.view(), "/compte/connexion", &title, text, (&href, &back));
    cx.page(400, page)
}

fn unavailable(cx: Cx<'_>, provider: &str) -> Reply {
    let text = cx.tr(
        "Le fournisseur d’identité ne répond pas pour le moment : réessayez dans un instant, ou connectez-vous avec votre mot de passe.",
        "The identity provider isn’t answering right now: try again in a moment, or sign in with your password.",
    );
    let mut r = refused(cx, Some(provider), &text);
    r.status = 502;
    r
}
