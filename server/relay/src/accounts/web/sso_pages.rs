//! Les pages du SSO (docs/relais-prive-et-sso.md, 2) : `/compte/sso/<n>`
//! envoie le navigateur chez le fournisseur n, `/compte/sso/retour` en revient
//! et ouvre la session. L'état de l'échange (`state`, `nonce`, vérificateur
//! PKCE) voyage dans un cookie signé, 10 minutes au plus.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::digest;
use serde_json::{Value, json};

use super::super::sso::FLOW_SECS;
use super::super::{SsoRefusal, b64, random};
use super::{Cx, Reply, clear_cookie, device_pages, pages, set_cookie};

/// L'échange en cours, signé.
pub const SSO_COOKIE: &str = "__Host-kn_sso";

/// L'adresse de retour à déclarer chez le fournisseur.
pub fn redirect_uri(public_url: &str) -> String {
    format!("{public_url}/compte/sso/retour")
}

/// `/compte/sso/<n>` : vers le fournisseur.
pub(super) fn start(mut cx: Cx<'_>, index: &str) -> Reply {
    let acc = cx.acc;
    let Some((n, provider)) = index.parse::<usize>().ok().and_then(|n| acc.sso.providers.get(n).map(|p| (n, p))) else {
        let lang = cx.lang;
        return cx.page(404, crate::pages::not_found(lang));
    };
    let discovery = match provider.discovery(&*acc.sso.http) {
        Ok(d) => d,
        Err(e) => {
            tracing::warn!(fournisseur = %provider.cfg.name, "SSO : {e:#}");
            return unavailable(cx, &provider.cfg.name);
        }
    };
    let state = URL_SAFE_NO_PAD.encode(random::<16>());
    let nonce = URL_SAFE_NO_PAD.encode(random::<16>());
    let verifier = URL_SAFE_NO_PAD.encode(random::<32>());
    let challenge = URL_SAFE_NO_PAD.encode(digest::digest(&digest::SHA256, verifier.as_bytes()));
    let flow = json!({ "p": n, "state": state, "nonce": nonce, "verifier": verifier, "exp": cx.now + FLOW_SECS }).to_string();
    let value = format!("{}.{}", b64(flow.as_bytes()), acc.keys.sign(format!("sso:{flow}").as_bytes()));
    cx.cookies.push(set_cookie(SSO_COOKIE, &value, Some(FLOW_SECS)));
    // « Changer de compte » de l'app : le fournisseur ne reprend pas la personne d'avant.
    let switching = cx.req.query("changer") == Some("1");
    let url = provider.authorize_url(&discovery, &redirect_uri(&acc.public_url), &state, &nonce, &challenge, switching);
    cx.audit(None, "sso_depart");
    cx.redirect(url)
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

/// `/compte/sso/retour?code=…&state=…` : le jeton vérifié, le compte trouvé ou créé, la session.
pub(super) fn back(mut cx: Cx<'_>) -> Reply {
    let acc = cx.acc;
    let flow = flow(&cx);
    cx.cookies.push(clear_cookie(SSO_COOKIE));
    let Some(flow) = flow else {
        {
            let text = cx_tr(&cx, "La connexion a pris trop de temps : recommencez.", "Sign-in took too long: start again.");
            return refused(cx, None, &text);
        }
    };
    let s = |k: &str| flow.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let Some(provider) = flow.get("p").and_then(Value::as_u64).and_then(|n| acc.sso.providers.get(n as usize)) else {
        {
            let text = cx_tr(&cx, "Ce fournisseur n'est plus réglé sur ce relais.", "This provider is no longer set up on this relay.");
            return refused(cx, None, &text);
        }
    };
    let name = provider.cfg.name.clone();
    if cx.req.query("state") != Some(s("state").as_str()) {
        tracing::warn!(fournisseur = %name, "SSO : retour avec un autre état, écarté");
        {
            let text = cx_tr(&cx, "La connexion n'a pas abouti : recommencez.", "Sign-in didn't go through: start again.");
            return refused(cx, Some(&name), &text);
        }
    }
    if let Some(e) = cx.req.query("error") {
        tracing::info!(fournisseur = %name, "SSO : refus du fournisseur ({e})");
        let text = cx_tr(&cx, "Connexion annulée chez le fournisseur.", "Sign-in cancelled at the provider.");
        return refused(cx, Some(&name), &text);
    }
    let code = cx.req.query("code").unwrap_or_default().to_string();
    let identity = match provider.finish(&*acc.sso.http, &redirect_uri(&acc.public_url), &code, &s("verifier"), &s("nonce"), cx.now) {
        Ok(id) => id,
        Err(e) => {
            tracing::warn!(fournisseur = %name, "SSO : {e:#}");
            let text = cx_tr(&cx, "La connexion n'a pas abouti : recommencez.", "Sign-in didn't go through: start again.");
            return refused(cx, Some(&name), &text);
        }
    };
    let account = match acc.sso_account(provider, &identity, cx.lang.code()) {
        Ok(id) => id,
        Err(SsoRefusal::Failed(e)) => {
            tracing::warn!("SSO : base des comptes : {e:#}");
            return cx.failed();
        }
        Err(why) => {
            tracing::info!(fournisseur = %name, "SSO : identité refusée ({why:?})");
            let text = match why {
                SsoRefusal::Domain => cx_tr(&cx, "Cette adresse n'est pas acceptée par ce relais.", "This address isn't accepted by this relay."),
                SsoRefusal::Unverified => {
                    cx_tr(&cx, "Le fournisseur ne dit pas cette adresse vérifiée.", "The provider doesn't report this address as verified.")
                }
                _ => cx_tr(&cx, "Le fournisseur ne donne pas d'adresse e-mail.", "The provider doesn't give an email address."),
            };
            return refused(cx, Some(&name), &text);
        }
    };
    // La double authentification du fournisseur compte : la session s'ouvre entière.
    cx.open_session(account, true);
    cx.audit(Some(account), "connexion_sso");
    device_pages::after_sign_in(cx)
}

fn cx_tr(cx: &Cx<'_>, fr: &str, en: &str) -> String {
    crate::pages::t(cx.lang, fr, en)
}

fn refused(cx: Cx<'_>, provider: Option<&str>, text: &str) -> Reply {
    let title = match provider {
        Some(p) => match cx.lang {
            crate::pages::Lang::Fr => crate::pages::t(cx.lang, &format!("Connexion avec {p}"), ""),
            crate::pages::Lang::En => format!("Sign in with {p}"),
        },
        None => cx_tr(&cx, "Connexion", "Sign in"),
    };
    let back = cx_tr(&cx, "Revenir à la connexion", "Back to sign-in");
    let q = cx.q();
    let page = pages::message(&cx.view(), "/compte/connexion", &title, text, (&format!("/compte/connexion{q}"), &back));
    cx.page(400, page)
}

fn unavailable(cx: Cx<'_>, provider: &str) -> Reply {
    let text = cx_tr(
        &cx,
        "Le fournisseur d'identité ne répond pas pour le moment : réessayez dans un instant, ou connectez-vous avec votre mot de passe.",
        "The identity provider isn't answering right now: try again in a moment, or sign in with your password.",
    );
    let mut r = refused(cx, Some(provider), &text);
    r.status = 502;
    r
}
