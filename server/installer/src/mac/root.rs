//! La seule étape en administrateur : un script shell lancé par AppleScript
//! (`do shell script … with administrator privileges`), pour que macOS
//! demande le mot de passe du Mac une fois, dans sa propre fenêtre.
//!
//! Le texte du script est confié à `osascript` tel quel, jamais écrit dans un
//! fichier ; ce qui vient de l'extérieur y est cité (`quote`).

use std::path::Path;

use anyhow::{Result, bail};

/// Cite `s` pour le shell : entre apostrophes, les apostrophes fermées et reprises.
pub fn quote(s: impl AsRef<str>) -> String {
    format!("'{}'", s.as_ref().replace('\'', r"'\''"))
}

pub fn quote_path(p: &Path) -> String {
    quote(p.to_string_lossy())
}

/// Chaîne AppleScript entre guillemets.
fn applescript_string(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// `script` pour AppleScript, qui le donne à `/bin/sh` : la première erreur l'arrête.
fn shell_step(script: &str) -> String {
    format!("do shell script {}", applescript_string(&format!("set -e\n{script}\n")))
}

/// Lance `script` (lignes de shell, `set -e`) en administrateur, avec `prompt`
/// dans la fenêtre du mot de passe. Rend la sortie du script ; l'erreur est
/// [`Cancelled`] si l'utilisateur a annulé.
pub fn run(script: &str, prompt: &str) -> Result<String> {
    let apple = format!("{} with prompt {} with administrator privileges", shell_step(script), applescript_string(prompt));
    let out = std::process::Command::new("/usr/bin/osascript").args(["-e", &apple]).output()?;
    let text = super::output_text(&out);
    if out.status.success() {
        return Ok(text);
    }
    // -128 : « User canceled. »
    if text.contains("(-128)") {
        return Err(Cancelled.into());
    }
    bail!("{text}")
}

/// Mot de passe refusé : « Annuler » dans la fenêtre de macOS.
#[derive(Debug)]
pub struct Cancelled;

impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("mot de passe du Mac refusé")
    }
}

impl std::error::Error for Cancelled {}

pub fn is_cancelled(e: &anyhow::Error) -> bool {
    e.is::<Cancelled>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_for_the_shell() {
        assert_eq!(quote("/Applications/KyberNow Station.app"), "'/Applications/KyberNow Station.app'");
        assert_eq!(quote("l'app"), r"'l'\''app'");
    }

    /// Le script arrive entier au shell : lignes, apostrophes, guillemets, barres, accents.
    #[test]
    fn le_script_passe_par_applescript_sans_changer() {
        let script = format!("dit=été\nif true; then\n  printf '%s|%s|%s\\n' \"$dit\" {} 'a\\b'\nfi\nfalse\necho jamais", quote(r#"l'app "neuve""#));
        let run = |s: &str| std::process::Command::new("/usr/bin/osascript").args(["-e", &shell_step(s)]).output().unwrap();
        let ok = run(script.replace("false\n", "").replace("echo jamais", "true").as_str());
        assert_eq!(String::from_utf8_lossy(&ok.stdout).trim(), r#"été|l'app "neuve"|a\b"#, "{}", String::from_utf8_lossy(&ok.stderr));
        let stopped = run(&script);
        assert!(!stopped.status.success() && !String::from_utf8_lossy(&stopped.stdout).contains("jamais"));
    }

    #[test]
    fn quotes_for_applescript() {
        assert_eq!(applescript_string(r#"/bin/sh '/tmp/a "b"'"#), r#""/bin/sh '/tmp/a \"b\"'""#);
    }
}
