//! Les fichiers servis sous `/assets/` : la feuille de styles, les polices, le
//! logo, le favicon et les trois scripts écrits à la main (passkeys, fuseau, journal), embarqués dans le binaire (l'image Docker ne voit que
//! `server/relay`). Les copies viennent de `scripts/relay-assets.py` (jetons de
//! la charte, polices réduites au latin) et de `brand/v2/tools/generate.mjs`
//! (logo, favicon) ; `share.css` est écrit à la main.
//!
//! Chaque adresse porte la version des fichiers (`?v=…`, un condensé de leur
//! contenu) : les réponses se gardent un an, et un fichier changé change
//! d'adresse.

use std::sync::OnceLock;

const TOKENS: &str = include_str!("../assets/kybernow.css");
const STYLE: &str = include_str!("../assets/share.css");
const ARCHIVO: &[u8] = include_bytes!("../assets/archivo.woff2");
const MARTIAN_MONO: &[u8] = include_bytes!("../assets/martian-mono.woff2");
const LOGO: &str = include_str!("../assets/kybernow-share-dark.svg");
const FAVICON: &str = include_str!("../assets/kybernow-favicon.svg");
/// Le logo des e-mails (fond clair, 656 × 120, affiché à 164 × 30) : Gmail et Outlook ne montrent pas le SVG.
/// Rendu de `brand/v2/logo/kybernow-share-light.svg`. Son adresse, sans version, reste celle des e-mails déjà envoyés.
pub const MAIL_LOGO: &[u8] = include_bytes!("../assets/kybernow-share-mail.png");
/// Le seul script des pages : les passkeys des comptes (lot 1b), écrit à la main.
const PASSKEY_JS: &str = include_str!("../assets/passkey.js");
/// La page d'un journal déposé : déchiffrer et décompresser dans le navigateur, écrit à la main.
const JOURNAL_JS: &str = include_str!("../assets/journal.js");
/// Le fuseau du navigateur pour les dates de fin (REL-29), écrit à la main.
const TZ_JS: &str = include_str!("../assets/tz.js");

/// Les pages de la 0.90 : les jetons de `brand/v3`, la mise en page écrite à la main, le script de
/// l'accueil (les six cases du code). Jetons, symbole, pictos et images du bloc sont des copies de
/// `brand/v3`, écrites par `brand/v3/tools/generer.mjs` (`source/copies.json`).
const TOKENS_3: &str = include_str!("../assets/jetons.css");
const RELAIS_CSS: &str = include_str!("../assets/relais.css");
const ACCUEIL_JS: &str = include_str!("../assets/accueil.js");
/// Le symbole de KyberNow Share : le favicon, et le logo des pages ([`crate::ui::logo`]).
pub const SYMBOL: &str = include_str!("../assets/share-glacier.svg");
const GLACIER_DAY: &[u8] = include_bytes!("../assets/bloc/glacier-jour.webp");
const GLACIER_NIGHT: &[u8] = include_bytes!("../assets/bloc/glacier-nuit.webp");
const OFF_DAY: &[u8] = include_bytes!("../assets/bloc/eteint-jour.webp");
const OFF_NIGHT: &[u8] = include_bytes!("../assets/bloc/eteint-nuit.webp");
const CRYSTAL: &[u8] = include_bytes!("../assets/bloc/cristal.webp");
/// Les pictos, écrits en ligne dans les pages ([`crate::ui::pic`]).
pub const PICTOS: &str = include_str!("../assets/pictos.svg");

/// Un fichier servi.
pub struct Asset {
    pub mime: &'static str,
    pub body: &'static [u8],
}

/// Les noms servis sous `/assets/`.
pub const NAMES: [&str; 17] = ["relais.css", "accueil.js", "share-glacier.svg", "glacier-jour.webp", "glacier-nuit.webp", "eteint-jour.webp", "eteint-nuit.webp", "cristal.webp", "share.css", "archivo.woff2", "martian-mono.woff2", "kybernow-share-dark.svg", "kybernow-favicon.svg", "passkey.js", "tz.js", "journal.js", "kybernow-share-mail.png"];

/// Les huit premiers chiffres hexadécimaux du SHA-256 des fichiers.
pub fn version() -> &'static str {
    static VERSION: OnceLock<String> = OnceLock::new();
    VERSION.get_or_init(|| {
        let mut input = Vec::new();
        for part in [TOKENS.as_bytes(), STYLE.as_bytes(), ARCHIVO, MARTIAN_MONO, LOGO.as_bytes(), FAVICON.as_bytes(), PASSKEY_JS.as_bytes(), TZ_JS.as_bytes(), JOURNAL_JS.as_bytes(),
            TOKENS_3.as_bytes(), RELAIS_CSS.as_bytes(), ACCUEIL_JS.as_bytes(), SYMBOL.as_bytes(), GLACIER_DAY, GLACIER_NIGHT, OFF_DAY, OFF_NIGHT, CRYSTAL] {
            input.extend_from_slice(&(part.len() as u64).to_le_bytes());
            input.extend_from_slice(part);
        }
        ring::digest::digest(&ring::digest::SHA256, &input).as_ref().iter().take(4).map(|b| format!("{b:02x}")).collect()
    })
}

/// L'adresse d'un fichier, avec sa version.
pub fn url(name: &str) -> String {
    format!("/assets/{name}?v={}", version())
}

/// La feuille de styles : les jetons de la charte, puis la mise en page, avec
/// la version dans les adresses des polices.
fn css() -> &'static str {
    static CSS: OnceLock<String> = OnceLock::new();
    CSS.get_or_init(|| format!("{TOKENS}\n{STYLE}").replace("__V__", version()))
}

/// Celle des pages de la 0.90.
fn relais_css() -> &'static str {
    static CSS: OnceLock<String> = OnceLock::new();
    CSS.get_or_init(|| format!("{TOKENS_3}\n{RELAIS_CSS}").replace("__V__", version()))
}

pub fn get(name: &str) -> Option<Asset> {
    let (mime, body): (&'static str, &'static [u8]) = match name {
        "share.css" => ("text/css; charset=utf-8", css().as_bytes()),
        "relais.css" => ("text/css; charset=utf-8", relais_css().as_bytes()),
        "accueil.js" => ("text/javascript; charset=utf-8", ACCUEIL_JS.as_bytes()),
        "share-glacier.svg" => ("image/svg+xml", SYMBOL.as_bytes()),
        "glacier-jour.webp" => ("image/webp", GLACIER_DAY),
        "glacier-nuit.webp" => ("image/webp", GLACIER_NIGHT),
        "eteint-jour.webp" => ("image/webp", OFF_DAY),
        "eteint-nuit.webp" => ("image/webp", OFF_NIGHT),
        "cristal.webp" => ("image/webp", CRYSTAL),
        "archivo.woff2" => ("font/woff2", ARCHIVO),
        "martian-mono.woff2" => ("font/woff2", MARTIAN_MONO),
        "kybernow-share-dark.svg" => ("image/svg+xml", LOGO.as_bytes()),
        "kybernow-favicon.svg" => ("image/svg+xml", FAVICON.as_bytes()),
        "passkey.js" => ("text/javascript; charset=utf-8", PASSKEY_JS.as_bytes()),
        "tz.js" => ("text/javascript; charset=utf-8", TZ_JS.as_bytes()),
        "journal.js" => ("text/javascript; charset=utf-8", JOURNAL_JS.as_bytes()),
        "kybernow-share-mail.png" => ("image/png", MAIL_LOGO),
        _ => return None,
    };
    Some(Asset { mime, body })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tous_les_noms_sont_servis() {
        for name in NAMES {
            let asset = get(name).unwrap_or_else(|| panic!("{name} absent"));
            assert!(!asset.body.is_empty(), "{name} vide");
        }
        assert!(get("share.css.map").is_none());
        assert!(get("../src/web.rs").is_none());
    }

    #[test]
    fn la_version_est_dans_les_adresses_des_polices() {
        let css = String::from_utf8(get("share.css").unwrap().body.to_vec()).unwrap();
        assert!(!css.contains("__V__"));
        assert!(css.contains(&format!("/assets/archivo.woff2?v={}", version())));
        assert!(css.contains("--kn-signal"), "les jetons de la charte précèdent la mise en page");
        assert_eq!(version().len(), 8);
        assert_eq!(url("share.css"), format!("/assets/share.css?v={}", version()));
    }

    #[test]
    fn polices_et_icones_au_poids_voulu() {
        // Les polices sont réduites au latin : bien moins que celles du site (92 et 38 Ko).
        assert!(ARCHIVO.len() < 70_000, "Archivo : {} octets", ARCHIVO.len());
        assert!(MARTIAN_MONO.len() < 25_000, "Martian Mono : {} octets", MARTIAN_MONO.len());
        assert!(ARCHIVO.starts_with(b"wOF2") && MARTIAN_MONO.starts_with(b"wOF2"));
    }

    #[test]
    fn le_script_des_passkeys_ne_charge_rien() {
        // Rien du dehors, pas de requête : seulement l'API WebAuthn et le formulaire de la page.
        for bad in ["http:", "https:", "fetch(", "XMLHttpRequest", "import ", "eval(", "innerHTML", "localStorage", "document.cookie"] {
            assert!(!PASSKEY_JS.contains(bad), "passkey.js : {bad}");
            assert!(!TZ_JS.contains(bad), "tz.js : {bad}");
            assert!(!ACCUEIL_JS.contains(bad), "accueil.js : {bad}");
        }
        assert!(PASSKEY_JS.contains("navigator.credentials.create") && PASSKEY_JS.contains("navigator.credentials.get"));
        assert!(PASSKEY_JS.len() < 6_000, "passkey.js : {} octets", PASSKEY_JS.len());
    }

    #[test]
    fn le_script_du_journal_ne_parle_qu_au_relais() {
        // Une seule requête, vers le relais qui sert la page, sans cookie ; la clé n'est jamais
        // écrite dans une adresse, un stockage ou une requête.
        for bad in ["http:", "https:", "XMLHttpRequest", "import ", "eval(", "innerHTML", "localStorage", "sessionStorage", "document.cookie", "sendBeacon"] {
            assert!(!JOURNAL_JS.contains(bad), "journal.js : {bad}");
        }
        assert_eq!(JOURNAL_JS.matches("fetch(").count(), 1);
        assert!(JOURNAL_JS.contains(r#"fetch("/v1/journal/" + id, { cache: "no-store", credentials: "omit""#));
        assert!(JOURNAL_JS.contains("history.replaceState(null, \"\", location.pathname)"), "la clé quitte l'adresse");
        assert!(JOURNAL_JS.contains("\"kybernow-journal.txt\""));
        assert!(JOURNAL_JS.len() < 6_000, "journal.js : {} octets", JOURNAL_JS.len());
    }
}
