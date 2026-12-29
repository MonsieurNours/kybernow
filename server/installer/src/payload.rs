//! Contenu à installer, accolé à la fin de `KyberNow-Station-Setup.exe`.
//!
//! Disposition : `[exécutable][archive tar.zst][pied de 32 octets]`.
//! Le pied contient la taille de l'archive, la taille décompressée, le nombre
//! de fichiers, la somme de l'exécutable, puis la signature `KNPAYLD1`.
//!
//! Un fichier abîmé ne s'installe pas : la somme de contrôle de l'archive est
//! après son dernier fichier, elle est donc lue jusqu'au bout ([`finish`]), et
//! l'exécutable a la sienne dans le pied.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use anyhow::{Context, Result, bail};

pub const MAGIC: &[u8; 8] = b"KNPAYLD1";
pub const FOOTER_LEN: u64 = 32;

#[derive(Debug, Clone, Copy)]
pub struct Footer {
    pub archive_len: u64,
    pub unpacked_bytes: u64,
    pub files: u32,
    /// Quatre premiers octets du SHA-1 de l'exécutable seul.
    pub stub: u32,
}

impl Footer {
    pub fn to_bytes(self) -> [u8; FOOTER_LEN as usize] {
        let mut b = [0u8; FOOTER_LEN as usize];
        b[0..8].copy_from_slice(&self.archive_len.to_le_bytes());
        b[8..16].copy_from_slice(&self.unpacked_bytes.to_le_bytes());
        b[16..20].copy_from_slice(&self.files.to_le_bytes());
        b[20..24].copy_from_slice(&self.stub.to_le_bytes());
        b[24..32].copy_from_slice(MAGIC);
        b
    }
}

/// Lit le pied et renvoie aussi la taille de l'exécutable seul (sans contenu).
pub fn read_footer(path: &Path) -> Result<(Footer, u64)> {
    let mut f = File::open(path).with_context(|| format!("ouverture de {}", path.display()))?;
    let len = f.metadata()?.len();
    if len < FOOTER_LEN {
        bail!(crate::i18n::t("install.payloadIncomplete", &[]));
    }
    f.seek(SeekFrom::Start(len - FOOTER_LEN))?;
    let mut b = [0u8; FOOTER_LEN as usize];
    f.read_exact(&mut b)?;
    if &b[24..32] != MAGIC {
        bail!(crate::i18n::t("install.payloadMissing", &[]));
    }
    let n = |r: std::ops::Range<usize>| u64::from_le_bytes(b[r].try_into().unwrap());
    let half = |r: std::ops::Range<usize>| u32::from_le_bytes(b[r].try_into().unwrap());
    let footer = Footer { archive_len: n(0..8), unpacked_bytes: n(8..16), files: half(16..20), stub: half(20..24) };
    let Some(exe_len) = (len - FOOTER_LEN).checked_sub(footer.archive_len) else {
        bail!(crate::i18n::t("install.payloadIncomplete", &[]));
    };
    Ok((footer, exe_len))
}

type Archive = tar::Archive<zstd::stream::read::Decoder<'static, std::io::BufReader<std::io::Take<File>>>>;

/// L'archive, une fois l'exécutable qui la précède relu et comparé à sa somme.
fn open(path: &Path) -> Result<(Footer, Archive)> {
    let (footer, exe_len) = read_footer(path)?;
    let mut f = File::open(path)?;
    if stub_sum(&mut (&mut f).take(exe_len))? != footer.stub {
        bail!(crate::i18n::t("install.payloadIncomplete", &[]));
    }
    f.seek(SeekFrom::Start(exe_len))?;
    Ok((footer, tar::Archive::new(zstd::stream::read::Decoder::new(f.take(footer.archive_len))?)))
}

fn stub_sum(exe: &mut impl Read) -> Result<u32> {
    use sha1::Digest;
    let mut sum = sha1::Sha1::new();
    let mut buffer = vec![0; 1 << 16];
    loop {
        match exe.read(&mut buffer)? {
            0 => break,
            n => sum.update(&buffer[..n]),
        }
    }
    Ok(u32::from_le_bytes(sum.finalize()[..4].try_into().unwrap()))
}

/// Lit ce qui suit le dernier fichier : la somme de contrôle de l'archive y
/// est, et un octet changé n'importe où avant elle la fait mentir. Puis compare
/// le compte au pied.
fn finish(archive: Archive, footer: &Footer, files: u32, bytes: u64) -> Result<()> {
    std::io::copy(&mut archive.into_inner(), &mut std::io::sink())?;
    if files != footer.files || bytes != footer.unpacked_bytes {
        bail!(crate::i18n::t("install.payloadIncomplete", &[]));
    }
    Ok(())
}

/// Décompresse le contenu dans `dest`, en signalant la progression (0.0 → 1.0).
/// Les entrées pour lesquelles `skip` (chemin relatif, sans `./`) répond vrai
/// ne sont pas écrites. En erreur, ce qui a été écrit ne vaut rien.
pub fn extract(path: &Path, dest: &Path, skip: impl Fn(&Path) -> bool, mut progress: impl FnMut(f32, &str)) -> Result<u64> {
    let (footer, mut tar) = open(path)?;
    std::fs::create_dir_all(dest)?;

    let mut done_bytes: u64 = 0;
    let mut files: u32 = 0;
    let mut count: u64 = 0;
    for entry in tar.entries()? {
        let mut entry = entry?;
        let size = entry.header().size()?;
        let relative = entry.path()?.into_owned();
        let relative = relative.strip_prefix(".").unwrap_or(&relative).to_path_buf();
        let name = relative.display().to_string();
        done_bytes = done_bytes.saturating_add(size);
        files += u32::from(entry.header().entry_type().is_file());
        if skip(&relative) {
            continue;
        }
        if !entry.unpack_in(dest)? {
            bail!("chemin refusé dans le contenu : {name}");
        }
        count += 1;
        if count % 8 == 0 || done_bytes == footer.unpacked_bytes {
            progress((done_bytes as f32 / footer.unpacked_bytes.max(1) as f32).min(1.0), &name);
        }
    }
    finish(tar, &footer, files, done_bytes)?;
    progress(1.0, "");
    Ok(count)
}

/// Le fichier d'installation se relit-il en entier ? Sert à distinguer un
/// téléchargement abîmé d'un disque qui refuse, une fois l'extraction en échec.
pub fn is_intact(path: &Path) -> bool {
    let check = || -> Result<()> {
        let (footer, mut tar) = open(path)?;
        let (mut files, mut bytes) = (0, 0u64);
        for entry in tar.entries()? {
            let entry = entry?;
            files += u32::from(entry.header().entry_type().is_file());
            bytes = bytes.saturating_add(entry.header().size()?);
        }
        finish(tar, &footer, files, bytes)
    };
    check().is_ok()
}

/// Copie l'exécutable seul (sans contenu) : il sert de désinstalleur.
pub fn copy_stub(path: &Path, dest: &Path) -> Result<()> {
    let (_, exe_len) = read_footer(path)?;
    let mut src = File::open(path)?.take(exe_len);
    let mut out = File::create(dest)?;
    std::io::copy(&mut src, &mut out)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Faux installateur : un « exécutable », l'archive, le pied.
    fn fake_setup(dir: &Path) -> std::path::PathBuf {
        let mut tar = tar::Builder::new(Vec::new());
        for (name, body) in [("./kyber/kyber_config.toml", "origine"), ("./kyber/kyavserver.exe", "nouveau")] {
            let mut header = tar::Header::new_ustar();
            header.set_size(body.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            tar.append_data(&mut header, name, body.as_bytes()).unwrap();
        }
        // Avec sa somme de contrôle, comme `zstd` en ligne de commande (build.sh).
        let mut encoder = zstd::Encoder::new(Vec::new(), 3).unwrap();
        encoder.include_checksum(true).unwrap();
        std::io::copy(&mut &tar.into_inner().unwrap()[..], &mut encoder).unwrap();
        let archive = encoder.finish().unwrap();
        let path = dir.join("setup.exe");
        let mut bytes = b"MZ-exe".to_vec();
        let footer = Footer { archive_len: archive.len() as u64, unpacked_bytes: 14, files: 2, stub: stub_sum(&mut &bytes[..]).unwrap() };
        bytes.extend_from_slice(&archive);
        bytes.extend_from_slice(&footer.to_bytes());
        std::fs::write(&path, bytes).unwrap();
        path
    }

    /// Un seul octet retourné, à n'importe quelle place : refusé, ou sans effet
    /// sur ce qui s'installe (un octet que personne ne lit).
    #[test]
    fn un_octet_abime_ne_s_installe_jamais() {
        let dir = std::env::temp_dir().join(format!("kybernow-abime-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let setup = fake_setup(&dir);
        assert!(is_intact(&setup));
        let good = std::fs::read(&setup).unwrap();
        let mut accepted = 0;
        for at in 0..good.len() {
            let mut bytes = good.clone();
            bytes[at] ^= 0xFF;
            std::fs::write(&setup, bytes).unwrap();
            let dest = dir.join("dest");
            let _ = std::fs::remove_dir_all(&dest);
            let extracted = extract(&setup, &dest, |_| false, |_, _| {}).is_ok();
            assert_eq!(extracted, is_intact(&setup), "octet {at}");
            if extracted {
                accepted += 1;
                assert_eq!(std::fs::read_to_string(dest.join("kyber/kyavserver.exe")).unwrap(), "nouveau", "octet {at}");
                assert_eq!(std::fs::read_to_string(dest.join("kyber/kyber_config.toml")).unwrap(), "origine", "octet {at}");
            }
        }
        assert!(accepted <= 2, "{accepted} octets abîmés acceptés sur {}", good.len());
        // Coupé en route.
        std::fs::write(&setup, &good[..good.len() / 2]).unwrap();
        assert!(!is_intact(&setup));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn kept_files_are_not_overwritten() {
        let dir = std::env::temp_dir().join(format!("kybernow-payload-{}", std::process::id()));
        let dest = dir.join("dest");
        std::fs::create_dir_all(dest.join("kyber")).unwrap();
        std::fs::write(dest.join("kyber/kyber_config.toml"), "mes réglages").unwrap();
        let setup = fake_setup(&dir);
        let keep = |p: &Path| p == Path::new("kyber/kyber_config.toml");
        let mut last = 0.0;
        assert_eq!(extract(&setup, &dest, keep, |p, _| last = p).unwrap(), 1);
        assert_eq!(last, 1.0);
        assert_eq!(std::fs::read_to_string(dest.join("kyber/kyber_config.toml")).unwrap(), "mes réglages");
        assert_eq!(std::fs::read_to_string(dest.join("kyber/kyavserver.exe")).unwrap(), "nouveau");
        assert_eq!(extract(&setup, &dest, |_| false, |_, _| {}).unwrap(), 2);
        assert_eq!(std::fs::read_to_string(dest.join("kyber/kyber_config.toml")).unwrap(), "origine");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
