//! Ce que la personne demande (un bouton du panneau, une entrée du menu, un
//! bouton de notification), traduit une fois pour les trois systèmes.
//!
//! - `{"admin": {"method", "path", "body"}, "updates": …}` : un appel local à
//!   Admin (`/api/local/…`) ; `updates` dit quelle partie de l'état sa réponse
//!   remplace (`share`, `lend`, `displays`), ou rien ;
//! - `{"system": "restart" | …, …}` : au système de le faire ;
//! - nul : une demande inconnue, ou mal formée. Rien n'est fait.

use serde_json::{Value, json};

/// Un identifiant dans un chemin : lettres, chiffres, `-` et `_` ; le reste encodé.
fn part(id: &str) -> String {
    id.bytes().map(|b| if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn admin(method: &str, path: String, body: Value, updates: &str) -> Value {
    json!({ "admin": { "method": method, "path": path, "body": body }, "updates": updates })
}

/// Les pages d'Admin que l'icône ouvre.
const PAGES: [&str; 5] = ["", "appareils", "reseau", "systeme", "pret"];

pub fn command(message: &Value) -> Value {
    let id = || message["id"].as_str().filter(|i| !i.is_empty() && i.len() <= 128).map(part);
    let yes = message["accept"] == true;
    let steam = if message["steam"] == "host" { "host" } else { "friend" };
    match message["cmd"].as_str().unwrap_or_default() {
        "endSession" => admin("POST", "/api/local/end".into(), Value::Null, ""),
        "pairRefuse" => id().map_or(Value::Null, |id| admin("POST", format!("/api/local/pair/{id}/refuse"), Value::Null, "")),
        "stopRecording" => admin("POST", "/api/local/recording/stop".into(), Value::Null, ""),
        "displays" => admin("GET", "/api/local/displays".into(), Value::Null, "displays"),
        // L'identifiant de l'écran passe tel quel, tel que `displays` l'a donné.
        "shareOpen" if !message["display"].is_null() => admin("POST", "/api/local/share/open".into(), json!({ "display": message["display"] }), "share"),
        "shareCode" => admin("POST", "/api/local/share/code".into(), Value::Null, "share"),
        "shareStop" => admin("DELETE", "/api/local/share".into(), Value::Null, "share"),
        "shareRole" => match (id(), message["role"].as_str()) {
            (Some(id), Some(role @ ("spectator" | "player" | "kbm" | "player_kbm"))) => admin("POST", format!("/api/local/share/guest/{id}"), json!({ "role": role }), "share"),
            _ => Value::Null,
        },
        "shareRemove" => id().map_or(Value::Null, |id| admin("DELETE", format!("/api/local/share/guest/{id}"), Value::Null, "share")),
        "shareAnswer" => id().map_or(Value::Null, |id| admin("POST", format!("/api/local/share/guest/{id}/{}", if yes { "accept" } else { "refuse" }), json!({}), "share")),
        // « Ajouter un écran » (docs/ecran-en-plus.md) : l'appareil, son côté ; puis le retirer.
        "displayAsk" => match (message["id"].as_str().filter(|i| !i.is_empty() && i.len() <= 128), message["place"].as_str()) {
            (Some(id), Some(place @ ("left" | "right"))) => admin("POST", "/api/local/near/asks".into(), json!({ "to": id, "what": "screen", "place": place }), ""),
            _ => Value::Null,
        },
        "displayStop" => id().map_or(Value::Null, |id| admin("DELETE", format!("/api/local/near/asks/{id}"), Value::Null, "")),
        "lendCode" => match &message["duration"] {
            Value::Null => admin("POST", "/api/local/lend/code".into(), json!({ "duration": null, "steam": steam }), "lend"),
            d if matches!(d.as_u64(), Some(3600 | 7200 | 14400)) => admin("POST", "/api/local/lend/code".into(), json!({ "duration": d, "steam": steam }), "lend"),
            _ => Value::Null,
        },
        "lendCancel" => admin("DELETE", "/api/local/lend/code".into(), Value::Null, "lend"),
        "lendAnswer" => id().map_or(Value::Null, |id| admin("POST", format!("/api/local/lend/requests/{id}"), json!({ "accept": yes, "steam": steam }), "lend")),
        "lendTakeBack" => admin("POST", "/api/local/lend/take-back".into(), json!({ "now": message["now"] == true }), "lend"),
        "checkUpdates" => admin("POST", "/api/local/update/check".into(), Value::Null, "update"),
        "openAdmin" => {
            let page = message["page"].as_str().unwrap_or_default();
            json!({ "system": "openAdmin", "page": if PAGES.contains(&page) { page } else { "" } })
        }
        "startup" => json!({ "system": "startup", "on": message["on"] == true }),
        "copy" => message["text"].as_str().map_or(Value::Null, |t| json!({ "system": "copy", "text": t })),
        name @ ("start" | "stop" | "restart" | "update" | "whatsNew" | "resetPassword" | "quit" | "stopAndQuit" | "permissions" | "uninstall" | "openVideos"
        | "openVideo" | "openWeb" | "later" | "hide") => json!({ "system": name }),
        _ => Value::Null,
    }
}
