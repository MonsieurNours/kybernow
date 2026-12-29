//! Les textes des écrans de la 0.90, communs à toutes les apps (docs/i18n.md, « Textes de la 0.90 ») :
//! `relay` et, pour les ordinateurs du compte, `admin`. Ce sont des copies de
//! `apps/core/src/i18n/ecrans`, écrites par `brand/v3/tools/generer.mjs` (l'image Docker ne voit que
//! `server/relay`). Un texte que les maquettes ne montrent pas s'écrit dans la page, avec
//! [`crate::pages::t`].
//!
//! Un texte rendu ici n'est **pas** échappé : les pages passent par [`crate::ui::h`] ou
//! [`crate::ui::h_with`], qui échappent le texte et ses valeurs d'un coup.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::Value;

use crate::pages::Lang;

const RELAY_FR: &str = include_str!("../assets/textes/relay.fr.json");
const RELAY_EN: &str = include_str!("../assets/textes/relay.en.json");
const ADMIN_FR: &str = include_str!("../assets/textes/admin.fr.json");
const ADMIN_EN: &str = include_str!("../assets/textes/admin.en.json");

type Texts = HashMap<String, String>;

fn flatten(prefix: &str, value: &Value, out: &mut Texts) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                flatten(&format!("{prefix}.{k}"), v, out);
            }
        }
        Value::String(s) => {
            out.insert(prefix.to_string(), s.clone());
        }
        _ => {}
    }
}

fn catalogue(lang: Lang) -> &'static Texts {
    static ALL: OnceLock<[Texts; 2]> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        [[RELAY_FR, ADMIN_FR], [RELAY_EN, ADMIN_EN]].map(|[relay, admin]| {
            let mut out = Texts::new();
            for (name, text) in [("relay", relay), ("admin", admin)] {
                flatten(name, &serde_json::from_str(text).expect("catalogue de textes"), &mut out);
            }
            out
        })
    });
    match lang {
        Lang::Fr => &all[0],
        Lang::En => &all[1],
    }
}

/// Le texte d'une clé (`relay.public.title`) ; une clé inconnue se voit, et un essai la refuse.
pub fn text(lang: Lang, key: &str) -> &'static str {
    match catalogue(lang).get(key) {
        Some(t) => t,
        None => {
            debug_assert!(false, "texte inconnu : {key}");
            ""
        }
    }
}

/// Le même, ses variables remplies (`{appareil}`). Une valeur n'est jamais relue comme une variable.
pub fn fill(text: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let found = after.find('}').and_then(|end| values.iter().find(|(k, _)| *k == &after[..end]).map(|(_, v)| (end, *v)));
        match found {
            Some((end, value)) => {
                out.push_str(value);
                rest = &after[end + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memes_cles_dans_les_deux_langues() {
        let (fr, en) = (catalogue(Lang::Fr), catalogue(Lang::En));
        assert!(fr.len() > 400);
        for key in fr.keys() {
            assert!(en.contains_key(key), "{key} : pas en anglais");
        }
        assert_eq!(fr.len(), en.len());
        assert_eq!(text(Lang::Fr, "relay.public.title"), "Rejoindre un ordinateur");
        assert_eq!(text(Lang::En, "relay.public.title"), "Join a computer");
    }

    #[test]
    fn toutes_les_cles_des_pages_existent() {
        // Une clé s'écrit toujours en entier dans le code : cet essai les retrouve.
        let mut seen = 0;
        for source in [include_str!("pages.rs"), include_str!("ui.rs"), include_str!("accounts/pages.rs"), include_str!("accounts/console_pages.rs"), include_str!("gestion.rs"), include_str!("accounts/mail.rs")] {
            for part in source.split(['"']) {
                let key = part.strip_prefix("relay.").or(part.strip_prefix("admin."));
                if key.is_some_and(|k| !k.is_empty() && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.')) {
                    assert!(catalogue(Lang::Fr).contains_key(part), "clé inconnue : {part}");
                    seen += 1;
                }
            }
        }
        assert!(seen > 20, "{seen} clés trouvées");
    }

    #[test]
    fn variables() {
        assert_eq!(fill("{a} vous ouvre {b}", &[("a", "{b}"), ("b", "PC")]), "{b} vous ouvre PC", "une valeur n'est pas relue");
        assert_eq!(fill("{x} et {", &[]), "{x} et {");
    }

    /// Les copies sont à jour (dans le dépôt ; l'image Docker n'a que `server/relay`).
    #[test]
    fn copies_a_jour() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/core/src/i18n/ecrans");
        for (name, copy) in [("relay.fr", RELAY_FR), ("relay.en", RELAY_EN), ("admin.fr", ADMIN_FR), ("admin.en", ADMIN_EN)] {
            if let Ok(source) = std::fs::read_to_string(dir.join(format!("{name}.json"))) {
                assert_eq!(source, copy, "{name} : relancez node brand/v3/tools/generer.mjs");
            }
        }
    }
}
