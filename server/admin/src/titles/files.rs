//! Lire les fichiers d'autres programmes sans leur faire confiance : tailles et
//! nombres bornés, fichiers ordinaires seulement, chemins vérifiés avant d'être
//! suivis.

use std::io::Read;
use std::path::{Component, Path, PathBuf};

/// Un manifeste, un petit fichier de réglages.
pub const SMALL: u64 = 512 * 1024;
/// Une liste entière (Heroic, Ubisoft Connect).
pub const LIST: u64 = 24 * 1024 * 1024;
/// Entrées lues au plus dans un dossier.
const MAX_ENTRIES: usize = 4000;

/// Faux : une session commence, la lecture s'arrête où elle en est.
pub type Go<'a> = &'a dyn Fn() -> bool;

/// Le contenu d'un fichier ordinaire de `max` octets au plus.
pub fn read(path: &Path, max: u64) -> Option<Vec<u8>> {
    // Pas de tube ni de périphérique, dont l'ouverture attendrait.
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(max + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= max).then_some(bytes)
}

/// Un fichier de `/proc` (taille annoncée nulle), 64 Kio au plus.
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
pub fn read_proc(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(64 * 1024).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

pub fn read_text(path: &Path, max: u64) -> Option<String> {
    let text = String::from_utf8(read(path, max)?).ok()?;
    Some(text.strip_prefix('\u{feff}').map(str::to_string).unwrap_or(text))
}

pub fn read_json(path: &Path, max: u64) -> Option<serde_json::Value> {
    serde_json::from_str(&read_text(path, max)?).ok()
}

/// Les entrées d'un dossier, triées ; vide s'il ne se lit pas.
pub fn entries(dir: &Path) -> Vec<PathBuf> {
    let Ok(list) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<PathBuf> = list.flatten().take(MAX_ENTRIES).map(|e| e.path()).collect();
    out.sort();
    out
}

/// Un chemin écrit dans le fichier d'un autre programme : absolu, sur un
/// disque de l'ordinateur (jamais un partage réseau, à qui Windows présenterait
/// le compte de l'utilisateur), sans remontée.
pub fn local(path: &str) -> Option<PathBuf> {
    let path = path.trim();
    if path.is_empty() || path.len() > 1024 || path.chars().any(|c| c.is_control() || c == '"') {
        return None;
    }
    let ok = if cfg!(windows) { drive(path) } else { path.starts_with('/') && !path.starts_with("//") };
    let p = PathBuf::from(if cfg!(windows) { path.replace('/', "\\") } else { path.to_string() });
    (ok && !p.components().any(|c| matches!(c, Component::ParentDir))).then_some(p)
}

/// `C:\…`, sans autre deux-points (flux caché de NTFS).
fn drive(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/') && !path[2..].contains(':')
}

/// Un chemin relatif d'un manifeste, sous `dir` et pas ailleurs.
pub fn below(dir: &Path, relative: &str) -> Option<PathBuf> {
    let relative = relative.trim().replace('\\', "/");
    if relative.is_empty() || relative.len() > 1024 || relative.contains(':') || relative.chars().any(char::is_control) {
        return None;
    }
    let rel = Path::new(relative.trim_start_matches("./"));
    let mut out = dir.to_path_buf();
    for c in rel.components() {
        match c {
            Component::Normal(n) => out.push(n),
            _ => return None,
        }
    }
    (out != dir).then_some(out)
}

/// Écrit `path` d'un bloc : une lecture arrêtée au milieu ne laisse pas une
/// moitié de fichier sous son nom.
pub fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let part = path.with_extension("part");
    std::fs::write(&part, bytes)?;
    std::fs::rename(part, path)
}

/// Pour comparer deux chemins : sans la casse sous Windows et sur Mac.
fn norm(s: &str) -> String {
    let s = if cfg!(windows) { s.replace('/', "\\") } else { s.to_string() };
    if cfg!(target_os = "linux") { s } else { s.to_lowercase() }
}

/// Le même dossier : écrit pareil à la casse près, ou un lien vers l'autre.
pub fn same(a: &Path, b: &Path) -> bool {
    let key = |p: &Path| norm(p.display().to_string().trim_end_matches(['/', '\\']));
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let node = |p: &Path| std::fs::metadata(p).ok().map(|m| (m.dev(), m.ino()));
        if node(a).is_some_and(|n| Some(n) == node(b)) {
            return true;
        }
    }
    key(a) == key(b)
}

// --- Disques du Mac --------------------------------------------------------------

/// Sur Mac, lire un disque externe fait demander l'accès à la personne : on ne
/// le lit qu'une fois « Relire » demandé dans Admin ([`allow_outside`]).
static OUTSIDE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn allow_outside(on: bool) {
    OUTSIDE.store(on, std::sync::atomic::Ordering::SeqCst);
}

/// Où est un chemin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
enum Disk {
    Own,
    /// Un disque externe, une autre partition.
    Outside,
    Network,
}

/// `mounts` : (point de montage, sur le réseau).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn disk_of(path: &Path, mounts: &[(String, bool)]) -> Disk {
    let at = mounts.iter().filter(|(m, _)| path.starts_with(m)).max_by_key(|(m, _)| m.len());
    match at {
        Some((_, true)) => Disk::Network,
        Some((m, false)) if m != "/" && !m.starts_with("/System/Volumes/") => Disk::Outside,
        _ => Disk::Own,
    }
}

/// Les volumes montés, d'après le système seul : aucun n'est touché, même muet.
#[cfg(target_os = "macos")]
fn mounts() -> Vec<(String, bool)> {
    let mut buf: Vec<libc::statfs> = Vec::with_capacity(256);
    let size = (buf.capacity() * size_of::<libc::statfs>()) as i32;
    let n = unsafe { libc::getfsstat(buf.as_mut_ptr(), size, libc::MNT_NOWAIT) };
    unsafe { buf.set_len(n.clamp(0, 256) as usize) };
    buf.iter()
        .map(|m| {
            let at = unsafe { std::ffi::CStr::from_ptr(m.f_mntonname.as_ptr()) };
            (at.to_string_lossy().into_owned(), m.f_flags & libc::MNT_LOCAL as u32 == 0)
        })
        .collect()
}

/// Peut-on lire ce chemin sans bloquer ni rien demander à la personne ?
pub fn reachable(path: &Path) -> bool {
    #[cfg(target_os = "macos")]
    return match disk_of(path, &mounts()) {
        Disk::Own => true,
        Disk::Outside => OUTSIDE.load(std::sync::atomic::Ordering::SeqCst),
        Disk::Network => false,
    };
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        true
    }
}

/// `path` est-il dans `dir` ? Sans la casse sous Windows et sur Mac.
pub fn inside(path: &str, dir: &Path) -> bool {
    let sep = if cfg!(windows) { '\\' } else { '/' };
    let dir = norm(&dir.display().to_string());
    let dir = dir.trim_end_matches(sep);
    // Jamais un disque entier ni la racine.
    dir.matches(sep).count() >= 1 && dir.len() > 3 && norm(path).starts_with(&format!("{dir}{sep}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_chemin_ecrit_par_un_autre_programme() {
        if cfg!(windows) {
            assert_eq!(local("D:/Jeux/Steam"), Some(PathBuf::from(r"D:\Jeux\Steam")));
        } else {
            assert_eq!(local("/jeux/Steam"), Some(PathBuf::from("/jeux/Steam")));
        }
        for bad in ["", "Jeux", "../x", "/jeux/../etc", "//serveur/partage", r"\\serveur\partage", r"\\?\C:\x", "/a\0b", "/a\nb"] {
            assert_eq!(local(bad), None, "{bad:?}");
        }
        assert!(drive(r"C:\Jeux") && drive("d:/x"));
        assert!(!drive(r"C:Jeux") && !drive(r"C:\Jeux\a.txt:cache") && !drive(r"\\s\p"));
    }

    #[test]
    fn un_chemin_relatif_reste_dessous() {
        let dir = Path::new("/jeux/Col");
        assert_eq!(below(dir, "Bin\\Win64/col.exe"), Some(PathBuf::from("/jeux/Col/Bin/Win64/col.exe")));
        assert_eq!(below(dir, "./col.exe"), Some(PathBuf::from("/jeux/Col/col.exe")));
        for bad in ["", ".", "../x", "a/../../x", "/etc/passwd", "C:/x", "a\0"] {
            assert_eq!(below(dir, bad), None, "{bad:?}");
        }
    }

    #[test]
    fn dans_un_dossier() {
        if !cfg!(windows) {
            assert!(inside("/jeux/Col/bin/col", Path::new("/jeux/Col")));
            assert!(!inside("/jeux/Colline/col", Path::new("/jeux/Col")) && !inside("/jeux/Col", Path::new("/jeux/Col")));
            assert!(!inside("/usr/bin/x", Path::new("/")));
        }
    }

    #[test]
    fn les_disques_du_mac() {
        let mounts: Vec<(String, bool)> = [("/", false), ("/System/Volumes/Data", false), ("/Volumes/Jeux", false), ("/Volumes/NAS", true)].map(|(m, n)| (m.to_string(), n)).into();
        let disk = |p: &str| disk_of(Path::new(p), &mounts);
        assert_eq!((disk("/Applications/X.app"), disk("/System/Volumes/Data/Users/a")), (Disk::Own, Disk::Own));
        assert_eq!((disk("/Volumes/Jeux/SteamLibrary"), disk("/Volumes/NAS/Steam")), (Disk::Outside, Disk::Network));
        // Un nom qui commence pareil ; un disque débranché : rien à demander.
        assert_eq!((disk("/Volumes/JeuxB/x"), disk("/Volumes/Autre/x")), (Disk::Own, Disk::Own));
        assert!(reachable(&std::env::temp_dir()));
    }

    #[test]
    fn le_meme_dossier_ecrit_autrement() {
        assert!(same(Path::new("/jeux/Steam/"), Path::new("/jeux/Steam")) && !same(Path::new("/jeux/Steam"), Path::new("/jeux/Steam2")));
        assert_eq!(same(Path::new("/Jeux/Steam"), Path::new("/jeux/steam")), !cfg!(target_os = "linux"));
        #[cfg(unix)]
        {
            let dir = super::super::tests::temp("liens");
            std::fs::create_dir_all(dir.join("vrai")).unwrap();
            std::os::unix::fs::symlink(dir.join("vrai"), dir.join("lien")).unwrap();
            assert!(same(&dir.join("vrai"), &dir.join("lien")));
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn tailles_bornees() {
        let dir = super::super::tests::temp("files");
        std::fs::write(dir.join("a"), vec![b'x'; 100]).unwrap();
        assert_eq!(read(&dir.join("a"), 100).map(|b| b.len()), Some(100));
        assert!(read(&dir.join("a"), 99).is_none());
        assert!(read(&dir, 99).is_none() && read(&dir.join("absent"), 99).is_none());
        std::fs::write(dir.join("b"), "\u{feff}{}").unwrap();
        assert_eq!(read_json(&dir.join("b"), 99), Some(serde_json::json!({})));
        let _ = std::fs::remove_dir_all(dir);
    }
}
