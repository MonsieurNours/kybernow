//! `kybernow-relay accounts add`, plusieurs à la fois, sur une base et une clé qui n'existent pas encore : chaque
//! commande dit vrai.

use std::process::{Command, Stdio};

#[test]
fn plusieurs_comptes_a_la_fois() {
    let dir = std::env::temp_dir().join(format!("kn-relais-ensemble-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("mdp"), "cheval agrafe batterie").unwrap();
    let run = |args: &[&str]| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_kybernow-relay"));
        c.env("KN_RELAY_DOMAIN", "relais.exemple.org").env("KN_RELAY_ACCOUNTS", "on");
        c.env("KN_RELAY_ACCOUNTS_DATABASE", dir.join("accounts.db")).env("KN_RELAY_ACCOUNTS_SECRET_KEY", dir.join("secret.key"));
        c.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap()
    };
    let password = dir.join("mdp").display().to_string();
    // Six adresses, et deux fois la même.
    let mails: Vec<String> = (0..6).map(|n| format!("p{n}@exemple.org")).chain(["p0@exemple.org".to_string()]).collect();
    let started: Vec<_> = mails.iter().map(|m| run(&["accounts", "add", m, "--password-file", &password])).collect();
    let mut made = 0;
    for (mail, child) in mails.iter().zip(started) {
        let out = child.wait_with_output().unwrap();
        let said = String::from_utf8_lossy(&out.stderr).to_string();
        made += usize::from(out.status.success());
        assert!(out.status.success() || (mail == "p0@exemple.org" && said.contains("déjà un compte")), "{mail} : {said}");
    }
    assert_eq!(made, 6);
    let list = String::from_utf8(run(&["comptes", "liste"]).wait_with_output().unwrap().stdout).unwrap();
    assert!((0..6).all(|n| list.matches(&format!("p{n}@exemple.org")).count() == 1), "{list}");
    // Ni brouillon de clé oublié.
    let left: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).filter(|f| f.starts_with('.')).collect();
    assert!(left.is_empty(), "{left:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
