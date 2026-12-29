//! Interface Svelte compilée (`server/web/dist`), embarquée dans le binaire :
//! la console (`index.html`) et le client web (`link/index.html`).

use axum::http::{HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Redirect, Response};
use rust_embed::Embed;

#[derive(Embed)]
#[folder = "../web/dist/"]
#[allow_missing = true]
struct Assets;

/// Ce que la page d'Admin peut charger : ses propres fichiers, rien d'un autre site, rien d'écrit dans la page. Les images
/// et les films viennent d'Admin (icônes, jaquettes, enregistrements) ou de la page (`blob:`, `data:` : aperçu, QR code).
const PAGE_POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self'; font-src 'self'; connect-src 'self'; \
    img-src 'self' blob: data:; media-src 'self' blob:; form-action 'self'; base-uri 'none'; frame-ancestors 'none'";

/// D'où le navigateur ouvre la page.
#[derive(Default)]
pub struct From {
    /// L'adresse qu'il a demandée, port compris (`accounts::browser_host`).
    pub host: String,
    pub kyber_port: Option<u16>,
}

/// Le client web : la même règle, plus ce que demande une session. Le moteur de Kyber est un WebAssembly, son décodeur
/// travaille à part (`worker`), et l'image arrive de cet ordinateur sur un autre port (WebTransport, WebSocket).
fn link_policy(from: &From) -> String {
    let host = without_port(&from.host);
    let streams = if host.starts_with('[') {
        // Une règle ne sait pas nommer une adresse IPv6 (le navigateur l'ignore) : le port de Kyber, lui, se dit.
        from.kyber_port.map(|p| format!(" https://*:{p}")).unwrap_or_default()
    } else if !host.is_empty() && host.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c)) {
        format!(" https://{host}:* wss://{host}:*")
    } else {
        String::new()
    };
    format!(
        "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self' blob:; style-src 'self'; font-src 'self'; \
         connect-src 'self'{streams}; img-src 'self' blob: data:; media-src 'self' blob:; form-action 'self'; base-uri 'none'; frame-ancestors 'none'"
    )
}
/// « pc.local:9443 » → « pc.local » ; « [::1]:9443 » → « [::1] ».
fn without_port(host: &str) -> &str {
    match host.rfind(':') {
        Some(i) if !host[i..].contains(']') => &host[..i],
        _ => host,
    }
}

pub async fn serve(uri: &Uri, from: &From) -> Response {
    let path = uri.path().trim_start_matches('/');
    // Le client web vit dans /link/ : le moteur y charge ses fichiers par
    // des chemins relatifs à la page.
    let query = uri.query().map(|q| format!("?{q}")).unwrap_or_default();
    if path == "link" {
        return Redirect::permanent(&format!("/link/{query}")).into_response();
    }
    // Ancienne adresse du client web (0.5.0 et avant : favoris, écran final des
    // installateurs déjà publiés, guide) : renvoyée vers /link/.
    if path == "ecran" || path.starts_with("ecran/") {
        let rest = path.strip_prefix("ecran").unwrap_or("").trim_start_matches('/');
        return Redirect::permanent(&format!("/link/{rest}{query}")).into_response();
    }
    let link = path == "link/" || (path.starts_with("link/") && Assets::get(path).is_none());
    let (file, path) = match Assets::get(path) {
        Some(f) if !path.is_empty() && !path.ends_with('/') => (f, path),
        _ => {
            // Application monopage : toute autre route renvoie sa page.
            let page = if link { "link/index.html" } else { "index.html" };
            match Assets::get(page) {
                Some(f) => (f, page),
                None => {
                    return (
                        StatusCode::NOT_FOUND,
                        "Interface non compilée : lancez « npm run build » dans server/web.",
                    )
                        .into_response();
                }
            }
        }
    };
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    // Les fichiers de assets/ ont une empreinte dans leur nom : cache long.
    let cache = if path.starts_with("assets/") { "public, max-age=31536000, immutable" } else { "no-cache" };
    let mut res = (
        [(header::CONTENT_TYPE, mime.as_ref().to_string()), (header::CACHE_CONTROL, cache.to_string())],
        file.data,
    )
        .into_response();
    let policy = match path {
        "index.html" => Some(HeaderValue::from_static(PAGE_POLICY)),
        "link/index.html" => HeaderValue::from_str(&link_policy(from)).ok(),
        _ => None,
    };
    if let Some(policy) = policy {
        let headers = res.headers_mut();
        headers.insert(header::CONTENT_SECURITY_POLICY, policy);
        headers.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
        headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    }
    if path.starts_with("link/") {
        crate::kyber_proxy::isolate(res.headers_mut());
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Les deux pages n'exécutent et ne chargent que ce que sert cet ordinateur.
    #[tokio::test]
    async fn les_pages_ne_chargent_que_leurs_fichiers() {
        let policy = async |path: &str, host: &str| {
            let from = From { host: host.into(), kyber_port: Some(31847) };
            let res = serve(&path.parse().unwrap(), &from).await;
            // Interface pas compilée (essais du serveur seuls) : rien à vérifier.
            (res.status() != StatusCode::NOT_FOUND).then(|| res.headers()[header::CONTENT_SECURITY_POLICY].to_str().unwrap().to_string())
        };
        for path in ["/", "/reseau", "/index.html"] {
            let Some(p) = policy(path, "pc.local:9443").await else { return };
            assert!(p.starts_with("default-src 'none'; script-src 'self';"), "{path} : {p}");
            assert!(!p.contains("unsafe") && !p.contains("http"), "{path} : {p}");
        }
        let link = policy("/link/", "pc.local:9443").await.unwrap();
        assert!(link.contains("connect-src 'self' https://pc.local:* wss://pc.local:*;"), "{link}");
        assert!(!link.contains("'unsafe-"), "{link}");
        // Au relais, tout passe par son adresse ; en IPv6, seul le port de l'image s'ajoute.
        assert!(policy("/link/", "abc.share.kybernow.app").await.unwrap().contains("connect-src 'self' https://abc.share.kybernow.app:*"));
        assert!(policy("/link/", "[2001:db8::7]:9443").await.unwrap().contains("connect-src 'self' https://*:31847;"));
        // Une adresse qui n'en est pas une n'ajoute rien à la règle.
        assert!(policy("/link/", "x; script-src *").await.unwrap().contains("connect-src 'self';"));
    }

    /// Chrome et Safari parlent HTTP/2 avec Admin : l'adresse y est dans la requête, sans en-tête `Host`.
    #[test]
    fn en_http2_l_adresse_vient_de_la_requete() {
        use axum::http::HeaderMap;
        let host = |uri: &str| crate::accounts::browser_host(&HeaderMap::new(), &uri.parse().unwrap());
        for (uri, streams) in [
            ("https://pc.local:9443/link/", "connect-src 'self' https://pc.local:* wss://pc.local:*;"),
            ("https://192.168.1.20:35555/link/", "connect-src 'self' https://192.168.1.20:* wss://192.168.1.20:*;"),
            ("https://[fe80::1]:9443/link/", "connect-src 'self' https://*:31847;"),
        ] {
            let policy = link_policy(&From { host: host(uri), kyber_port: Some(31847) });
            assert!(policy.contains(streams), "{uri} : {policy}");
        }
    }

    #[test]
    fn le_port_se_retire_de_l_adresse() {
        for (host, name) in [("pc.local:9443", "pc.local"), ("pc.local", "pc.local"), ("[fe80::1]:9443", "[fe80::1]"), ("[fe80::1]", "[fe80::1]"), ("192.168.1.20:31415", "192.168.1.20")] {
            assert_eq!(without_port(host), name);
        }
    }
}
