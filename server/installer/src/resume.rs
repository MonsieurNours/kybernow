//! Reprendre l'installation après un redémarrage de Windows.
//!
//! `RunOnce` du compte qui installe, jamais celui de l'ordinateur : le fichier
//! d'installation est souvent dans « Téléchargements », où tout programme de ce
//! compte peut écrire. Relancé ainsi, il repasse par la demande d'accord de
//! Windows (UAC), comme un double-clic.

#[cfg(windows)]
const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\RunOnce";
#[cfg(windows)]
const VALUE: &str = "KyberNowSetup";
/// L'argument donné au lanceur.
pub const ARG: &str = "/resume";

/// La ligne lancée à la prochaine ouverture de session.
pub fn command(setup: &std::path::Path) -> String {
    format!("\"{}\" {ARG}", setup.display())
}

pub fn plan(setup: &std::path::Path) -> bool {
    #[cfg(windows)]
    {
        crate::sys::run("reg", &["add", KEY, "/v", VALUE, "/t", "REG_SZ", "/d", &command(setup), "/f"]).is_ok_and(|o| o.status.success())
    }
    #[cfg(not(windows))]
    {
        let _ = setup;
        false
    }
}

/// L'argument de reprise, tel que le lanceur le reçoit.
pub fn asked(args: &[String]) -> bool {
    args.iter().any(|a| matches!(a.to_ascii_lowercase().as_str(), "/resume" | "--resume"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn la_ligne_de_reprise() {
        let line = super::command(std::path::Path::new("/tmp/Mes fichiers/Setup.exe"));
        assert_eq!(line, "\"/tmp/Mes fichiers/Setup.exe\" /resume");
        assert!(super::asked(&["x".into(), "/RESUME".into()]) && !super::asked(&["x".into()]));
    }
}
