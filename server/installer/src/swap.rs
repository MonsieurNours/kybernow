//! Remplacement des fichiers d'une Station en place, d'un coup.
//!
//! Le contenu est décompressé à part (`.staging\installation`), Station en
//! marche : une archive abîmée ou un disque plein n'y touchent pas. Puis, les
//! services arrêtés, chaque fichier est échangé par deux renommages sur le même
//! disque : l'ancien part dans un dossier neuf (`.staging\avant-1`, `-2`…), le
//! nouveau prend sa place. Un
//! renommage passe même sur une bibliothèque encore chargée. Au premier refus,
//! tout revient ; une coupure pendant l'échange est défaite au lancement
//! suivant ([`recover`]). Les fichiers que le contenu n'a pas (réglages,
//! certificat, journaux) ne bougent pas.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// Le contenu décompressé, en attente.
pub fn staged(dir: &Path) -> PathBuf {
    dir.join(".staging").join("installation")
}

/// Un dossier qui n'existe pas encore : ce qu'un échange précédent y a laissé,
/// encore chargé par Windows, ne gêne pas le suivant.
fn unused(dir: &Path, name: &str) -> PathBuf {
    (1..).map(|n| dir.join(".staging").join(format!("{name}-{n}"))).find(|p| std::fs::symlink_metadata(p).is_err()).unwrap()
}

/// Les fichiers remplacés de l'échange en cours, d'après son repère.
fn before(dir: &Path) -> PathBuf {
    let name = std::fs::read_to_string(marker(dir)).unwrap_or_default();
    let known = name.strip_prefix("avant-").is_some_and(|n| n.parse::<u32>().is_ok());
    dir.join(".staging").join(if known { name.as_str() } else { "avant" })
}

/// Présent du premier au dernier renommage ; contient le nom du dossier des anciens fichiers.
fn marker(dir: &Path) -> PathBuf {
    dir.join(".staging").join("echange-en-cours")
}

fn files(root: &Path) -> Result<Vec<PathBuf>> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
        for entry in std::fs::read_dir(dir).with_context(|| dir.display().to_string())? {
            let path = entry?.path();
            if std::fs::symlink_metadata(&path)?.is_dir() {
                walk(root, &path, out)?;
            } else {
                out.push(path.strip_prefix(root)?.to_path_buf());
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    if root.is_dir() {
        walk(root, root, &mut out)?;
    }
    out.sort();
    Ok(out)
}

/// `from` prend le nom de `to`, dossiers créés au besoin. Un antivirus tient
/// parfois un fichier neuf un instant : quelques essais.
fn rename(from: &Path, to: &Path) -> Result<()> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut wait = 50;
    loop {
        match std::fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(_) if wait <= 800 => {
                std::thread::sleep(std::time::Duration::from_millis(wait));
                wait *= 2;
            }
            Err(e) => return Err(e).with_context(|| to.display().to_string()),
        }
    }
}

/// Met en place le contenu préparé. En cas de refus, l'ancienne version est
/// remise avant de rendre l'erreur.
pub fn commit(dir: &Path) -> Result<u64> {
    let (new, old) = (staged(dir), unused(dir, "avant"));
    let list = files(&new)?;
    std::fs::create_dir_all(&old)?;
    let name = old.file_name().unwrap_or_default().to_string_lossy();
    crate::install::write_durable(&marker(dir), name.as_bytes())?;
    for relative in &list {
        let target = dir.join(relative);
        let moved = if target.exists() { rename(&target, &old.join(relative)) } else { Ok(()) };
        if let Err(e) = moved.and_then(|()| rename(&new.join(relative), &target)) {
            recover(dir);
            return Err(e);
        }
    }
    let _ = std::fs::remove_file(marker(dir));
    // Ce qui est encore chargé reste jusqu'au prochain passage.
    let _ = std::fs::remove_dir_all(&old);
    let _ = std::fs::remove_dir_all(&new);
    // Vide, il ne reste pas derrière.
    let _ = std::fs::remove_dir(dir.join(".staging"));
    Ok(list.len() as u64)
}

/// Défait un échange resté en route : les anciens fichiers reprennent leur
/// place. Rend leur nombre (rien à faire : zéro).
pub fn recover(dir: &Path) -> u64 {
    if !marker(dir).exists() {
        return 0;
    }
    let (old, retired) = (before(dir), unused(dir, "retire"));
    let mut count = 0;
    let mut all = true;
    for relative in files(&old).unwrap_or_default() {
        let target = dir.join(&relative);
        // Le nouveau cède la place, même chargé : mis de côté, jamais écrasé.
        if target.exists() {
            let _ = rename(&target, &retired.join(&relative));
        }
        match rename(&old.join(&relative), &target) {
            Ok(()) => count += 1,
            Err(_) => all = false,
        }
    }
    if all {
        let _ = std::fs::remove_file(marker(dir));
    }
    count
}

/// Place libre sur le disque de `dir`, en octets.
pub fn free_space(dir: &Path) -> Option<u64> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let existing = dir.ancestors().find(|p| p.is_dir())?;
        let wide: Vec<u16> = existing.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let mut free = 0u64;
        let ok = unsafe { windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
        (ok != 0).then_some(free)
    }
    #[cfg(not(windows))]
    {
        let _ = dir;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bench(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kybernow-swap-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        put(&dir, "kyber/kyavserver.exe", "ancien");
        put(&dir, "kyber/kyber_config.toml", "réglages");
        put(&dir, "admin/kyber-admin.exe", "ancien");
        put(&staged(&dir), "kyber/kyavserver.exe", "nouveau");
        put(&staged(&dir), "admin/kyber-admin.exe", "nouveau");
        put(&staged(&dir), "tray/kybernow-tray.exe", "nouveau");
        dir
    }
    fn put(dir: &Path, file: &str, text: &str) {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    fn read(dir: &Path, file: &str) -> String {
        std::fs::read_to_string(dir.join(file)).unwrap()
    }

    #[test]
    fn tout_change_sauf_ce_que_le_contenu_n_a_pas() {
        let dir = bench("ok");
        assert_eq!(commit(&dir).unwrap(), 3);
        for f in ["kyber/kyavserver.exe", "admin/kyber-admin.exe", "tray/kybernow-tray.exe"] {
            assert_eq!(read(&dir, f), "nouveau", "{f}");
        }
        assert_eq!(read(&dir, "kyber/kyber_config.toml"), "réglages");
        assert!(!dir.join(".staging").exists());
        assert_eq!(recover(&dir), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Un dossier occupe la place d'un fichier : le deuxième échange est refusé, le premier est défait.
    #[test]
    fn un_refus_remet_l_ancienne_version() {
        let dir = bench("refus");
        put(&dir, "tray", "un fichier là où il faut un dossier");
        assert!(commit(&dir).is_err());
        assert_eq!(read(&dir, "kyber/kyavserver.exe"), "ancien");
        assert_eq!(read(&dir, "admin/kyber-admin.exe"), "ancien");
        assert_eq!(read(&dir, "kyber/kyber_config.toml"), "réglages");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Un reste encore chargé par Windows ne s'efface pas : l'échange suivant s'en passe.
    #[test]
    fn un_reste_charge_ne_gene_pas_l_echange_suivant() {
        let dir = bench("reste");
        for rest in ["avant", "avant-1", "avant-2"] {
            put(&dir, &format!(".staging/{rest}/kyber/camera.dll"), "encore chargée");
        }
        assert_eq!(commit(&dir).unwrap(), 3);
        assert_eq!(read(&dir, "kyber/kyavserver.exe"), "nouveau");
        assert_eq!(read(&dir, ".staging/avant-1/kyber/camera.dll"), "encore chargée");
        assert!(!dir.join(".staging/avant-3").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn une_coupure_est_defaite_au_lancement_suivant() {
        let dir = bench("coupure");
        // Coupure après le premier fichier.
        std::fs::write(marker(&dir), b"avant-3").unwrap();
        rename(&dir.join("admin/kyber-admin.exe"), &dir.join(".staging/avant-3/admin/kyber-admin.exe")).unwrap();
        rename(&staged(&dir).join("admin/kyber-admin.exe"), &dir.join("admin/kyber-admin.exe")).unwrap();
        assert_eq!(recover(&dir), 1);
        assert_eq!(read(&dir, "admin/kyber-admin.exe"), "ancien");
        assert!(!marker(&dir).exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
