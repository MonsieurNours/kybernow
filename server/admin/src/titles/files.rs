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

/// `path` est-il dans `dir` ? Sans la casse sous Windows et sur Mac.
pub fn inside(path: &str, dir: &Path) -> bool {
    let norm = |s: &str| {
        let s = if cfg!(windows) { s.replace('/', "\\") } else { s.to_string() };
        if cfg!(target_os = "linux") { s } else { s.to_lowercase() }
    };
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
