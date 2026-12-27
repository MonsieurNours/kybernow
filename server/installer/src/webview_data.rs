//! Le dossier de données de WebView2 (profil, cache) de l'installateur.
//!
//! Il n'est jamais sous Program Files : les processus que WebView2 isole
//! tournent avec un jeton restreint qui ne peut pas y écrire, et Edge refuse
//! de démarrer (« ne peut pas lire ni écrire dans son répertoire de données »).
//!
//! - Élevé avec le **même compte** que la session : sous `%TEMP%`, sinon sous
//!   `%LOCALAPPDATA%`, en forme longue (sans `~1`).
//! - Élevé avec le compte d'un **autre administrateur** (session d'un compte
//!   standard, UAC demande un nom et un mot de passe) : WebView2 ne garde pas
//!   l'élévation, son navigateur tourne sous le compte de la **session**, qui
//!   n'entre pas dans le profil de l'administrateur. Le dossier est alors créé
//!   sous ProgramData, avec un nom au hasard et ses droits posés à la création :
//!   SYSTEM, Administrateurs, et le compte de la session (modification), aucun
//!   autre. Un dossier déjà là est refusé, jamais repris.
//!
//! Rien de ce qui s'y trouve n'est exécuté ni lu par l'installateur élevé.

use std::path::{Path, PathBuf};

/// Droits du dossier partagé avec le compte de la session (SID en chaîne) :
/// liste protégée, rien d'hérité de ProgramData.
#[cfg_attr(not(windows), allow(dead_code))]
fn shared_sddl(user: &str) -> String {
    format!("O:BAD:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1301bf;;;{user})")
}

/// Le dossier de données, créé d'avance pour qu'un échec se voie ici plutôt que dans Edge.
pub fn create() -> PathBuf {
    let name = format!("KyberNow-Station-Setup-WebView-{}-{:08x}", std::process::id(), rand::random::<u32>());
    #[cfg(windows)]
    if let Some(user) = imp::other_session_user() {
        let base = std::env::var_os("ProgramData").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
        let dir = long_path(&base).join(&name);
        if imp::create_dir(&dir, &shared_sddl(&user)) {
            return dir;
        }
    }
    let mut bases = vec![std::env::temp_dir()];
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        bases.push(local.join("Temp"));
        bases.push(local.join(crate::PRODUCT));
    }
    for base in &bases {
        let dir = long_path(base).join(&name);
        if std::fs::create_dir_all(&dir).is_ok() {
            return long_path(&dir);
        }
    }
    long_path(&std::env::temp_dir()).join(name)
}

/// Un chemin existant en forme longue (`GetLongPathNameW`) ; tel quel s'il
/// n'existe pas ou si Windows ne sait pas le développer.
#[cfg(windows)]
fn long_path(path: &Path) -> PathBuf {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::Storage::FileSystem::GetLongPathNameW;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut buf = vec![0u16; 1024];
    loop {
        let n = unsafe { GetLongPathNameW(wide.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
        if n == 0 {
            return path.to_path_buf();
        }
        if n < buf.len() {
            return PathBuf::from(std::ffi::OsString::from_wide(&buf[..n]));
        }
        buf.resize(n + 1, 0);
    }
}

#[cfg(not(windows))]
fn long_path(path: &Path) -> PathBuf {
    path.to_path_buf()
}

#[cfg(windows)]
mod imp {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, LocalFree};
    use windows_sys::Win32::Security::Authorization::{ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW};
    use windows_sys::Win32::Security::{EqualSid, GetTokenInformation, PSID, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser};
    use windows_sys::Win32::Storage::FileSystem::CreateDirectoryW;
    use windows_sys::Win32::System::RemoteDesktop::{ProcessIdToSessionId, WTS_PROCESS_INFOW, WTSEnumerateProcessesW, WTSFreeMemory};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    /// Le compte de la session (celui de son `explorer.exe`), quand ce n'est
    /// pas celui de ce programme. `None` : le même, ou rien de lisible.
    pub fn other_session_user() -> Option<String> {
        // `u64` : le SID de TOKEN_USER doit être aligné.
        let mut buf = [0u64; 32];
        let mut token: HANDLE = std::ptr::null_mut();
        let mut len = 0u32;
        let ok = unsafe {
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return None;
            }
            let ok = GetTokenInformation(token, TokenUser, buf.as_mut_ptr().cast(), size_of_val(&buf) as u32, &mut len);
            CloseHandle(token);
            ok
        };
        let mut session = 0u32;
        if ok == 0 || unsafe { ProcessIdToSessionId(std::process::id(), &mut session) } == 0 {
            return None;
        }
        let me = unsafe { (*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid };

        let mut list: *mut WTS_PROCESS_INFOW = std::ptr::null_mut();
        let mut count = 0u32;
        if unsafe { WTSEnumerateProcessesW(std::ptr::null_mut(), 0, 1, &mut list, &mut count) } == 0 {
            return None;
        }
        let user = unsafe { std::slice::from_raw_parts(list, count as usize) }
            .iter()
            .filter(|p| p.SessionId == session && !p.pUserSid.is_null() && unsafe { is_explorer(p.pProcessName) })
            .find(|p| unsafe { EqualSid(p.pUserSid, me) } == 0)
            .and_then(|p| unsafe { sid_string(p.pUserSid) });
        unsafe { WTSFreeMemory(list.cast()) };
        user
    }

    unsafe fn text(p: *const u16) -> String {
        let n = (0..).take_while(|&i| unsafe { *p.add(i) } != 0).count();
        String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, n) })
    }

    unsafe fn is_explorer(name: *const u16) -> bool {
        !name.is_null() && unsafe { text(name) }.eq_ignore_ascii_case("explorer.exe")
    }

    unsafe fn sid_string(sid: PSID) -> Option<String> {
        let mut s: *mut u16 = std::ptr::null_mut();
        if unsafe { ConvertSidToStringSidW(sid, &mut s) } == 0 {
            return None;
        }
        let out = unsafe { text(s) };
        unsafe { LocalFree(s.cast()) };
        Some(out)
    }

    /// Crée le dossier avec ses droits d'un seul geste ; `false` s'il existe déjà.
    pub fn create_dir(dir: &Path, sddl: &str) -> bool {
        let sddl: Vec<u16> = sddl.encode_utf16().chain(std::iter::once(0)).collect();
        let path: Vec<u16> = dir.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let mut sd = std::ptr::null_mut();
        unsafe {
            if ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), 1, &mut sd, std::ptr::null_mut()) == 0 {
                return false;
            }
            let attributes = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd, bInheritHandle: 0 };
            let ok = CreateDirectoryW(path.as_ptr(), &attributes);
            LocalFree(sd);
            ok != 0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le compte de la session et personne d'autre : ni « Tout le monde », ni « Utilisateurs », ni héritage.
    #[test]
    fn only_the_session_user_is_added() {
        let sddl = shared_sddl("S-1-5-21-1-2-3-1001");
        assert!(sddl.starts_with("O:BAD:PAI("));
        assert_eq!(sddl.matches("(A;").count(), 3);
        assert!(sddl.ends_with("(A;OICI;0x1301bf;;;S-1-5-21-1-2-3-1001)"));
    }

    #[test]
    fn each_run_has_its_own_folder() {
        let (a, b) = (create(), create());
        assert!(a.is_dir() && b.is_dir() && a != b);
        let _ = std::fs::remove_dir_all(&a);
        let _ = std::fs::remove_dir_all(&b);
    }
}
