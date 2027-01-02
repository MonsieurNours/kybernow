//! La table des routes d'Admin : ce que chacune demande, et ce que le relais
//! laisse passer (docs/droits.md, « Table des droits »).
//!
//! Chaque route de [`crate::api::router`] y est, sans exception : un essai lit
//! les routes du code et échoue s'il en manque une, et `auth::require_session`
//! refuse une route absente de la table. La table ne remplace pas les
//! vérifications (`auth`, `relay::guard`, `computer_api::gate`, chaque
//! route) : les essais vérifient qu'elles disent la même chose.

use axum::http::Method;

use crate::relay::Class;

/// Ce qu'une route demande.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    /// Pas de compte : un code, un mot de passe, le secret d'un invité ou d'un
    /// ami, que la route vérifie elle-même.
    Open,
    /// L'ordinateur lui-même, avec le jeton local (ou la session d'Admin).
    Local,
    /// Le jeton de l'installateur.
    Installer,
    /// Se connecter : tout appareil ajouté, par invitation compris.
    Connect,
    /// Les consoles du réseau : tout appareil ajouté, sauf par une invitation.
    Consoles,
    /// Réveiller un autre ordinateur du réseau : tout appareil ajouté, sauf par une
    /// invitation, avec le laissez-passer de cet ordinateur-là.
    Wake,
    /// Les appareils proches : tout appareil ajouté, sauf par une invitation.
    Near,
    /// Redémarrer, vérifier les mises à jour, mettre à jour : un appareil de confiance.
    Station,
    /// Faire l'hôte du prêt : un appareil de confiance.
    Lend,
    /// Les réglages du quotidien : un appareil de confiance.
    Settings,
    /// Une session d'écran, et elle seule (`screen`).
    Screen,
    /// La session d'Admin.
    Admin,
}

pub struct Route {
    pub method: Method,
    pub path: &'static str,
    pub need: Need,
    /// Qui passe par le relais (`relay::class_of`).
    #[cfg_attr(not(test), allow(dead_code))]
    pub relay: Class,
}

const fn r(method: Method, path: &'static str, need: Need, relay: Class) -> Route {
    Route { method, path, need, relay }
}

use Need::{Admin, Connect, Consoles, Installer, Lend, Local, Near, Open, Screen, Settings, Station, Wake};

#[rustfmt::skip]
pub const ROUTES: &[Route] = &[
    r(Method::GET, "/api/session", Open, Class::Guest),
    r(Method::POST, "/api/setup", Open, Class::Never),
    r(Method::POST, "/api/login", Open, Class::Never),
    r(Method::POST, "/api/login/kybernow", Open, Class::Never),
    r(Method::GET, "/api/login/kybernow", Open, Class::RemoteLogin),
    r(Method::GET, "/api/login/kybernow/start", Open, Class::RemoteLogin),
    r(Method::POST, "/api/login/kybernow/return", Open, Class::RemoteLogin),
    r(Method::POST, "/api/login/key", Open, Class::RemoteLogin),
    r(Method::POST, "/api/login/key/options", Open, Class::RemoteLogin),
    r(Method::GET, "/api/login/key/add", Open, Class::RemoteKey),
    r(Method::POST, "/api/login/key/add", Open, Class::RemoteKey),
    r(Method::POST, "/api/login/key/add/options", Open, Class::RemoteKey),
    r(Method::GET, "/api/login/ecran", Open, Class::ScreenLogin),
    r(Method::POST, "/api/login/ecran", Open, Class::ScreenLogin),
    r(Method::GET, "/api/login/ecran/start", Open, Class::ScreenLogin),
    r(Method::POST, "/api/login/ecran/cle", Open, Class::ScreenLogin),
    r(Method::GET, "/api/ecran/session", Screen, Class::Screen),
    r(Method::DELETE, "/api/ecran/session", Screen, Class::Screen),
    r(Method::POST, "/api/ecran/prepare", Screen, Class::Screen),
    r(Method::POST, "/api/ecran/beat", Screen, Class::Screen),
    r(Method::POST, "/api/ecran/end", Screen, Class::Screen),
    r(Method::POST, "/api/ecran/watch", Screen, Class::Screen),
    r(Method::POST, "/api/ecran/join", Screen, Class::Screen),
    r(Method::POST, "/api/logout", Admin, Class::Never),
    r(Method::POST, "/api/password", Admin, Class::Never),
    r(Method::GET, "/api/status", Admin, Class::Never),
    r(Method::GET, "/api/local/state", Local, Class::Never),
    r(Method::POST, "/api/local/end", Local, Class::Never),
    r(Method::POST, "/api/local/recording/stop", Local, Class::Never),
    r(Method::POST, "/api/local/startup", Local, Class::Never),
    r(Method::POST, "/api/local/pair/{id}/{action}", Local, Class::Never),
    r(Method::GET, "/api/local/update", Local, Class::Never),
    r(Method::POST, "/api/local/update/check", Local, Class::Never),
    r(Method::POST, "/api/local/update/install", Local, Class::Never),
    r(Method::POST, "/api/local/station/restart", Local, Class::Never),
    r(Method::GET, "/api/local/account", Local, Class::Never),
    r(Method::PUT, "/api/local/account/relay", Installer, Class::Never),
    r(Method::POST, "/api/local/account/attach", Installer, Class::Never),
    r(Method::DELETE, "/api/local/account/attach", Local, Class::Never),
    r(Method::POST, "/api/local/account/enroll", Installer, Class::Never),
    r(Method::PUT, "/api/local/password", Installer, Class::Never),
    r(Method::GET, "/api/local/displays", Local, Class::Never),
    r(Method::GET, "/api/local/share", Local, Class::Never),
    r(Method::DELETE, "/api/local/share", Local, Class::Never),
    r(Method::POST, "/api/local/share/open", Local, Class::Never),
    r(Method::POST, "/api/local/share/code", Local, Class::Never),
    r(Method::POST, "/api/local/share/speak", Local, Class::Never),
    r(Method::POST, "/api/local/share/guest/{id}", Local, Class::Never),
    r(Method::DELETE, "/api/local/share/guest/{id}", Local, Class::Never),
    r(Method::POST, "/api/local/share/guest/{id}/{action}", Local, Class::Never),
    r(Method::GET, "/api/local/lend", Local, Class::Never),
    r(Method::POST, "/api/local/lend/code", Local, Class::Never),
    r(Method::DELETE, "/api/local/lend/code", Local, Class::Never),
    r(Method::POST, "/api/local/lend/requests/{id}", Local, Class::Never),
    r(Method::POST, "/api/local/lend/take-back", Local, Class::Never),
    r(Method::GET, "/api/local/lend/console", Local, Class::Never),
    r(Method::POST, "/api/local/lend/console/ready", Local, Class::Never),
    r(Method::POST, "/api/local/lend/console/beat", Local, Class::Never),
    r(Method::POST, "/api/local/lend/console/launch", Local, Class::Never),
    r(Method::POST, "/api/local/lend/console/played", Local, Class::Never),
    r(Method::POST, "/api/local/lend/console/give-back", Local, Class::Never),
    r(Method::POST, "/api/local/lend/console/take-back", Local, Class::Never),
    r(Method::POST, "/api/local/lend/console/ended", Local, Class::Never),
    r(Method::POST, "/api/local/lend/console/steam/keep", Local, Class::Never),
    r(Method::POST, "/api/local/lend/console/steam/back", Local, Class::Never),
    r(Method::POST, "/api/local/lend/console/steam/restored", Local, Class::Never),
    r(Method::GET, "/api/local/lend/icons/{name}", Local, Class::Never),
    r(Method::GET, "/api/schema", Admin, Class::Never),
    r(Method::GET, "/api/config", Admin, Class::Never),
    r(Method::PUT, "/api/config", Admin, Class::Never),
    r(Method::GET, "/api/config/raw", Admin, Class::Never),
    r(Method::PUT, "/api/config/raw", Admin, Class::Never),
    r(Method::GET, "/api/users", Admin, Class::Never),
    r(Method::PUT, "/api/users/{username}", Admin, Class::Never),
    r(Method::DELETE, "/api/users/{username}", Admin, Class::Never),
    r(Method::POST, "/api/service/{action}", Admin, Class::Never),
    r(Method::GET, "/api/logs", Admin, Class::Never),
    r(Method::GET, "/api/logs/{name}", Admin, Class::Never),
    r(Method::GET, "/api/display", Admin, Class::Never),
    r(Method::PUT, "/api/display/settings", Admin, Class::Never),
    r(Method::POST, "/api/display/test", Admin, Class::Never),
    r(Method::POST, "/api/display/stop", Admin, Class::Never),
    r(Method::GET, "/api/audio", Admin, Class::Never),
    r(Method::PUT, "/api/audio/settings", Admin, Class::Never),
    r(Method::GET, "/api/update", Admin, Class::Never),
    r(Method::PUT, "/api/update", Admin, Class::Never),
    r(Method::POST, "/api/update/check", Admin, Class::Never),
    r(Method::POST, "/api/update/install", Admin, Class::Never),
    r(Method::POST, "/api/update/rollback", Admin, Class::Never),
    r(Method::POST, "/api/station/restart", Admin, Class::Never),
    r(Method::GET, "/api/devices", Admin, Class::Never),
    r(Method::DELETE, "/api/devices/{id}", Admin, Class::Never),
    r(Method::PUT, "/api/devices/{id}/launch", Admin, Class::Never),
    r(Method::GET, "/api/rights", Admin, Class::Never),
    r(Method::POST, "/api/rights/review", Admin, Class::Never),
    r(Method::PUT, "/api/rights/{id}", Admin, Class::Never),
    r(Method::GET, "/api/apps", Admin, Class::Never),
    r(Method::POST, "/api/apps/refresh", Admin, Class::Never),
    r(Method::GET, "/api/apps/icon/{name}", Admin, Class::Never),
    r(Method::GET, "/api/apps/browse", Admin, Class::Never),
    r(Method::POST, "/api/pair/start", Open, Class::Never),
    r(Method::POST, "/api/pair/start/{id}", Open, Class::Never),
    r(Method::POST, "/api/pair/request", Open, Class::Never),
    r(Method::GET, "/api/pair/request/{id}", Open, Class::Never),
    r(Method::POST, "/api/pair/accept/{id}", Admin, Class::Never),
    r(Method::POST, "/api/pair/refuse/{id}", Admin, Class::Never),
    r(Method::GET, "/api/invites", Admin, Class::Never),
    r(Method::POST, "/api/invites", Admin, Class::Never),
    r(Method::DELETE, "/api/invites/{id}", Admin, Class::Never),
    r(Method::POST, "/api/invites/{id}/password", Admin, Class::Never),
    r(Method::POST, "/api/pair/invite", Open, Class::Invite),
    r(Method::GET, "/api/events", Admin, Class::Never),
    r(Method::POST, "/api/session/end", Admin, Class::Never),
    r(Method::GET, "/api/preview", Admin, Class::Never),
    r(Method::GET, "/api/micro", Admin, Class::Never),
    r(Method::POST, "/api/micro/install", Admin, Class::Never),
    r(Method::GET, "/api/web/ticket", Admin, Class::Never),
    r(Method::GET, "/api/pairing", Admin, Class::Never),
    r(Method::GET, "/api/relay", Admin, Class::Never),
    r(Method::PUT, "/api/relay", Admin, Class::Never),
    r(Method::POST, "/api/relay/keys", Admin, Class::Never),
    r(Method::DELETE, "/api/relay/keys/{id}", Admin, Class::Never),
    r(Method::POST, "/api/relay/keys/{id}/confirm", Admin, Class::Never),
    r(Method::PUT, "/api/relay/keys/{id}/account", Admin, Class::Never),
    r(Method::GET, "/api/relay/people", Admin, Class::Never),
    r(Method::POST, "/api/relay/screen/resume", Admin, Class::Never),
    r(Method::POST, "/api/relay/screen/block", Admin, Class::Never),
    r(Method::GET, "/api/account", Admin, Class::Never),
    r(Method::PUT, "/api/account", Admin, Class::Never),
    r(Method::POST, "/api/account/attach", Admin, Class::Never),
    r(Method::GET, "/api/account/access", Admin, Class::Never),
    r(Method::POST, "/api/account/access/{id}/block", Admin, Class::Never),
    r(Method::GET, "/api/stream/info", Connect, Class::Device),
    r(Method::GET, "/api/stream/probe", Connect, Class::Device),
    r(Method::GET, "/api/stream/ping", Open, Class::Device),
    r(Method::GET, "/api/stream/encoder", Connect, Class::Device),
    r(Method::POST, "/api/stream/prepare", Connect, Class::Device),
    r(Method::POST, "/api/stream/heartbeat", Connect, Class::Device),
    r(Method::POST, "/api/stream/hdr", Connect, Class::Device),
    r(Method::POST, "/api/stream/resize", Connect, Class::Device),
    r(Method::GET, "/api/stream/foreground", Connect, Class::Device),
    r(Method::GET, "/api/stream/preview", Connect, Class::Device),
    r(Method::POST, "/api/stream/end", Connect, Class::Device),
    r(Method::POST, "/api/stream/direct", Connect, Class::Device),
    r(Method::DELETE, "/api/stream/direct", Connect, Class::Device),
    r(Method::POST, "/api/stream/recording", Connect, Class::Device),
    r(Method::GET, "/api/recording", Admin, Class::Never),
    r(Method::POST, "/api/recording", Admin, Class::Never),
    r(Method::PUT, "/api/recording/settings", Admin, Class::Never),
    r(Method::GET, "/api/recording/files/{name}", Admin, Class::Never),
    r(Method::DELETE, "/api/recording/files/{name}", Admin, Class::Never),
    r(Method::POST, "/api/stream/station/restart", Station, Class::StationAdmin),
    r(Method::POST, "/api/stream/station/update", Station, Class::StationAdmin),
    r(Method::POST, "/api/stream/station/check", Station, Class::StationAdmin),
    r(Method::POST, "/api/stream/near", Near, Class::Settings),
    r(Method::POST, "/api/stream/near/asks", Near, Class::Settings),
    r(Method::POST, "/api/stream/near/asks/{id}/{action}", Near, Class::Settings),
    r(Method::POST, "/api/stream/near/open", Near, Class::Settings),
    r(Method::POST, "/api/stream/near/take", Near, Class::Settings),
    r(Method::POST, "/api/stream/near/beat", Near, Class::Settings),
    r(Method::GET, "/api/stream/near/consents", Near, Class::Settings),
    r(Method::DELETE, "/api/stream/near/consents/{id}", Near, Class::Settings),
    r(Method::GET, "/api/near/consents", Admin, Class::Never),
    r(Method::DELETE, "/api/near/consents/{id}", Admin, Class::Never),
    r(Method::PUT, "/api/near/settings", Admin, Class::Never),
    r(Method::POST, "/api/local/near", Local, Class::Never),
    r(Method::POST, "/api/local/near/asks", Local, Class::Never),
    r(Method::DELETE, "/api/local/near/asks/{id}", Local, Class::Never),
    r(Method::GET, "/api/consoles", Consoles, Class::Device),
    r(Method::POST, "/api/consoles/beat", Consoles, Class::Device),
    r(Method::POST, "/api/wake", Wake, Class::Settings),
    r(Method::POST, "/api/wake/station", Open, Class::Never),
    r(Method::POST, "/api/wake/computers/{id}", Admin, Class::Never),
    r(Method::GET, "/api/share", Connect, Class::Device),
    r(Method::DELETE, "/api/share", Connect, Class::Device),
    r(Method::POST, "/api/share/open", Connect, Class::Device),
    r(Method::POST, "/api/share/code", Connect, Class::Device),
    r(Method::POST, "/api/share/speak", Connect, Class::Device),
    r(Method::POST, "/api/share/guest/{id}", Connect, Class::Device),
    r(Method::DELETE, "/api/share/guest/{id}", Connect, Class::Device),
    r(Method::POST, "/api/share/guest/{id}/{action}", Connect, Class::Device),
    r(Method::POST, "/api/share/join", Open, Class::Guest),
    r(Method::POST, "/api/share/wait", Open, Class::Guest),
    r(Method::POST, "/api/share/watch", Open, Class::Device),
    r(Method::POST, "/api/share/watch/display", Open, Class::Guest),
    r(Method::POST, "/api/device/challenge", Connect, Class::Settings),
    r(Method::GET, "/api/titles", Connect, Class::Settings),
    r(Method::GET, "/api/titles/image/{name}", Connect, Class::Settings),
    r(Method::POST, "/api/titles/{id}/open", Connect, Class::Settings),
    r(Method::POST, "/api/share/titles", Open, Class::Guest),
    r(Method::POST, "/api/lend/titles", Open, Class::Lend),
    r(Method::POST, "/api/lend/status", Open, Class::Lend),
    r(Method::POST, "/api/lend/borrow", Open, Class::Lend),
    r(Method::POST, "/api/lend/wait", Open, Class::Lend),
    r(Method::POST, "/api/lend/beat", Open, Class::Lend),
    r(Method::POST, "/api/lend/leave", Open, Class::Lend),
    r(Method::GET, "/api/lend", Lend, Class::Device),
    r(Method::POST, "/api/lend/code", Lend, Class::Device),
    r(Method::DELETE, "/api/lend/code", Lend, Class::Device),
    r(Method::POST, "/api/lend/requests/{id}", Lend, Class::Device),
    r(Method::POST, "/api/lend/take-back", Lend, Class::Device),
    r(Method::GET, "/api/lend/settings", Admin, Class::Never),
    r(Method::PUT, "/api/lend/settings", Admin, Class::Never),
    r(Method::GET, "/api/lend/history", Admin, Class::Never),
    r(Method::GET, "/api/lend/friends", Admin, Class::Never),
    r(Method::POST, "/api/lend/friends", Admin, Class::Never),
    r(Method::PUT, "/api/lend/friends/{id}", Admin, Class::Never),
    r(Method::DELETE, "/api/lend/friends/{id}", Admin, Class::Never),
    r(Method::GET, "/api/lend/friends/{id}/invite", Admin, Class::Never),
    r(Method::POST, "/api/share/beat", Open, Class::Guest),
    r(Method::POST, "/api/share/quality", Open, Class::Guest),
    r(Method::POST, "/api/share/leave", Open, Class::Guest),
    r(Method::GET, "/api/computer", Settings, Class::Settings),
    r(Method::PUT, "/api/computer/screen", Settings, Class::Settings),
    r(Method::POST, "/api/computer/screen/try", Settings, Class::Settings),
    r(Method::POST, "/api/computer/screen/restore", Settings, Class::Settings),
    r(Method::PUT, "/api/computer/sound", Settings, Class::Settings),
    r(Method::PUT, "/api/computer/awake", Settings, Class::Settings),
    r(Method::PUT, "/api/computer/idle", Settings, Class::Settings),
    r(Method::PUT, "/api/computer/away", Settings, Class::Settings),
    r(Method::PUT, "/api/computer/startup", Settings, Class::Settings),
    r(Method::PUT, "/api/computer/wake/others", Settings, Class::Settings),
    r(Method::PUT, "/api/computer/wake/by", Settings, Class::Settings),
    r(Method::PUT, "/api/computer/wake/computers/{id}", Settings, Class::Settings),
    r(Method::DELETE, "/api/computer/wake/computers/{id}", Settings, Class::Settings),
    r(Method::GET, "/api/computer/apps", Settings, Class::Settings),
    r(Method::POST, "/api/computer/apps/refresh", Settings, Class::Settings),
    r(Method::GET, "/api/computer/apps/icon/{name}", Settings, Class::Settings),
    r(Method::GET, "/api/computer/titles", Settings, Class::Settings),
    r(Method::PUT, "/api/computer/titles", Settings, Class::Settings),
    r(Method::PUT, "/api/computer/titles/{id}", Settings, Class::Settings),
    r(Method::GET, "/api/computer/apps/devices", Settings, Class::Settings),
    r(Method::PUT, "/api/computer/apps/devices/{id}", Settings, Class::Settings),
    r(Method::GET, "/api/computer/share", Settings, Class::Settings),
    r(Method::PUT, "/api/computer/share", Settings, Class::Settings),
    r(Method::DELETE, "/api/computer/share", Settings, Class::Settings),
    r(Method::POST, "/api/computer/share/code", Settings, Class::Settings),
    r(Method::POST, "/api/computer/share/guest/{id}", Settings, Class::Settings),
    r(Method::DELETE, "/api/computer/share/guest/{id}", Settings, Class::Settings),
    r(Method::POST, "/api/computer/share/guest/{id}/{action}", Settings, Class::Settings),
    r(Method::GET, "/api/computer/lend", Settings, Class::Settings),
    r(Method::PUT, "/api/computer/lend", Settings, Class::Settings),
    r(Method::GET, "/api/computer/lend/friends", Settings, Class::Settings),
    r(Method::PUT, "/api/computer/lend/friends/{id}", Settings, Class::Settings),
    r(Method::GET, "/api/computer/recordings", Settings, Class::Settings),
    r(Method::PUT, "/api/computer/recordings", Settings, Class::Settings),
    r(Method::GET, "/api/computer/recordings/files/{name}", Settings, Class::Settings),
    r(Method::DELETE, "/api/computer/recordings/files/{name}", Settings, Class::Settings),
    r(Method::GET, "/api/computer/update", Settings, Class::Settings),
    r(Method::PUT, "/api/computer/update", Settings, Class::Settings),
    r(Method::GET, "/api/computer/devices", Settings, Class::Settings),
    r(Method::PUT, "/api/computer/devices/{id}", Settings, Class::Settings),
];

/// Une route du code, connue de la table ?
#[derive(Debug, PartialEq, Eq)]
pub enum Known {
    Yes,
    /// Le chemin existe, pas avec cette méthode : le routeur répond 405.
    OtherMethod,
    No,
}

/// Une route de l'ordinateur lui-même (jeton local ou de l'installateur) ?
pub fn is_local(method: &Method, path: &str) -> bool {
    ROUTES.iter().any(|r| r.method == *method && r.path == path && matches!(r.need, Need::Local | Need::Installer))
}

/// `path` : le chemin tel qu'il est écrit dans le routeur (`MatchedPath`).
pub fn known(method: &Method, path: &str) -> Known {
    let method = if *method == Method::HEAD { &Method::GET } else { method };
    let mut found = Known::No;
    for route in ROUTES.iter().filter(|r| r.path == path) {
        if route.method == *method {
            return Known::Yes;
        }
        found = Known::OtherMethod;
    }
    found
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Les `.route("…", …)` d'un routeur, lus dans son code.
    fn routes_of(source: &str) -> Vec<(Method, String)> {
        let start = source.find("pub fn router(").expect("un routeur");
        let end = start + source[start..].find("\n}\n").expect("la fin du routeur");
        let code: String = source[start..end].lines().map(|l| l.split("//").next().unwrap_or_default()).collect::<Vec<_>>().join("\n");
        let mut found = Vec::new();
        for part in code.split(".route(").skip(1) {
            let mut rest = part.trim_start().strip_prefix('"').expect("un chemin écrit en toutes lettres").splitn(2, '"');
            let (path, handlers) = (rest.next().unwrap(), rest.next().unwrap());
            let mut any = false;
            for (word, method) in [("get", Method::GET), ("post", Method::POST), ("put", Method::PUT), ("delete", Method::DELETE), ("patch", Method::PATCH), ("head", Method::HEAD), ("options", Method::OPTIONS)] {
                let call = format!("{word}(");
                for (i, _) in handlers.match_indices(&call) {
                    // Un mot entier : `get(`, pas `target(`.
                    if !handlers[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                        found.push((method.clone(), path.to_string()));
                        any = true;
                    }
                }
            }
            assert!(any, "{path} : aucune méthode lue");
            assert!(!handlers.contains("any("), "{path} : une méthode à la fois, pas `any`");
        }
        found
    }

    /// Une route ajoutée au code sans être classée ici fait échouer cet essai.
    #[test]
    fn toute_route_est_dans_la_table() {
        let mut code = routes_of(include_str!("api.rs"));
        code.extend(routes_of(include_str!("computer_api.rs")));
        assert!(code.len() > 190, "routes lues : {}", code.len());
        for (method, path) in &code {
            assert!(ROUTES.iter().any(|r| r.method == *method && r.path == path), "{method} {path} n'est pas dans routes.rs : quel droit demande-t-elle ?");
        }
        for r in ROUTES {
            assert!(code.iter().any(|(m, p)| *m == r.method && p == r.path), "{} {} n'existe plus dans le code", r.method, r.path);
            assert_eq!(ROUTES.iter().filter(|o| o.method == r.method && o.path == r.path).count(), 1, "{} {} en double", r.method, r.path);
        }
    }

    /// Aucun autre routeur ne sert l'API : une route posée ailleurs
    /// échapperait à la table.
    #[test]
    fn pas_de_route_ailleurs() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut stack = vec![src];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let path = e.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                if !name.ends_with(".rs") || ["api.rs", "computer_api.rs", "routes.rs", "rights_tests.rs"].contains(&name.as_str()) {
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                let code = text.split("#[cfg(test)]").next().unwrap().split("#[cfg(all(test").next().unwrap();
                assert!(!code.contains(".route(\"") && !code.contains(".nest(\""), "{} : route hors de la table", path.display());
            }
        }
    }

    #[test]
    fn la_table_dit_la_classe_du_relais() {
        for r in ROUTES {
            let path = sample(r.path);
            assert_eq!(crate::relay::class_of(&r.method, &path), r.relay, "{} {}", r.method, r.path);
        }
    }

    /// Le contrat des apps nomme chaque route des réglages, dans les deux langues.
    #[test]
    fn le_contrat_nomme_les_reglages() {
        for (lang, doc) in [("fr", include_str!("../../../docs/droits.md")), ("en", include_str!("../../../docs/droits.en.md"))] {
            for r in ROUTES.iter().filter(|r| r.need == Need::Settings) {
                assert!(doc.contains(&format!("{}`", r.path)), "docs/droits ({lang}) ne dit rien de {}", r.path);
            }
        }
    }

    /// Un exemple du chemin, avec des valeurs qui ne désignent rien.
    pub fn sample(path: &str) -> String {
        path.split('/').map(|s| if s == "{action}" { "refuse" } else if s.starts_with('{') { "x" } else { s }).collect::<Vec<_>>().join("/")
    }

    #[test]
    fn methodes_et_chemins_inconnus() {
        assert_eq!(known(&Method::GET, "/api/computer"), Known::Yes);
        assert_eq!(known(&Method::HEAD, "/api/computer"), Known::Yes);
        assert_eq!(known(&Method::DELETE, "/api/computer"), Known::OtherMethod);
        assert_eq!(known(&Method::GET, "/api/nouvelle"), Known::No);
    }
}
