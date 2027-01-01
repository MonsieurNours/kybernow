//! Le journal technique du relais n'écrit ni adresse IP ni adresse e-mail, sauf demandé (`RUST_LOG=debug`) : la page de
//! confidentialité le dit (docs/juridique/confidentialite.md). Les lignes sont relues dans les sources ; la répétition
//! (`tests/repetition`) relit, elle, le journal d'un vrai relais.

use std::path::Path;

/// Les lignes de journal d'un fichier au-dessus de `debug`, entières.
fn lines(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for level in ["info", "warn", "error"] {
        let mark = format!("tracing::{level}!(");
        for (at, _) in text.match_indices(&mark) {
            let (mut depth, start) = (1, at + mark.len());
            let end = text[start..].char_indices().find_map(|(i, c)| {
                depth += (c == '(') as i32 - (c == ')') as i32;
                (depth == 0).then_some(start + i)
            });
            out.push(text[at..end.unwrap()].split_whitespace().collect::<Vec<_>>().join(" "));
        }
    }
    out
}

fn walk(dir: &Path, seen: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            walk(&path, seen);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let name = path.display().to_string();
            seen.extend(lines(&std::fs::read_to_string(&path).unwrap()).into_iter().map(|l| (name.clone(), l)));
        }
    }
}

#[test]
fn ni_adresse_ip_ni_adresse_e_mail() {
    let mut seen = Vec::new();
    walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut seen);
    assert!(seen.len() > 50, "les lignes de journal ne sont plus trouvées");
    // Des mots entiers du code : `ip`, `email`… (`station.id` n'en est pas un).
    let personal = ["ip", "peer_ip", "remote", "email", "email_address", "mail"];
    let bad: Vec<_> = seen.iter().filter(|(_, l)| l.replace("e-mail", "").split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| personal.contains(&w))).collect();
    assert!(bad.is_empty(), "une adresse dans le journal : {bad:#?}");
}
