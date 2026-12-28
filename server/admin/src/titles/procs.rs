//! Un jeu tourne-t-il ? Un programme qui vient de son dossier. Un relevé des
//! processus, seulement quand un titre vient d'être demandé ou tourne.

use std::path::Path;

/// (pid, chemins qui le rattachent à un dossier).
#[cfg(windows)]
fn list() -> impl Iterator<Item = (u32, Vec<String>)> {
    crate::winproc::processes().into_iter().filter(|p| p.pid > 4).filter_map(|p| Some((p.pid, vec![crate::winproc::image_path(p.pid)?])))
}

#[cfg(target_os = "macos")]
fn list() -> impl Iterator<Item = (u32, Vec<String>)> {
    let out = std::process::Command::new("/bin/ps").args(["-x", "-o", "pid=,comm="]).output().map(|o| o.stdout).unwrap_or_default();
    let text = String::from_utf8_lossy(&out).into_owned();
    text.lines()
        .filter_map(|l| {
            let (pid, path) = l.trim_start().split_once(char::is_whitespace)?;
            Some((pid.parse().ok()?, vec![path.trim().to_string()]))
        })
        .collect::<Vec<_>>()
        .into_iter()
}

/// Linux : l'exécutable, le dossier courant et les arguments, car un jeu
/// Windows tourne sous Proton, dont le programme est ailleurs.
#[cfg(not(any(windows, target_os = "macos")))]
fn list() -> impl Iterator<Item = (u32, Vec<String>)> {
    std::fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|e| {
        let pid: u32 = e.file_name().to_str()?.parse().ok()?;
        Some((pid, one(pid)))
    })
}

#[cfg(not(any(windows, target_os = "macos")))]
fn one(pid: u32) -> Vec<String> {
    let at = Path::new("/proc").join(pid.to_string());
    let link = |n: &str| std::fs::read_link(at.join(n)).ok().map(|p| format!("{}/", p.display()));
    let args = super::files::read_proc(&at.join("cmdline")).unwrap_or_default();
    let args = args.split(|b| *b == 0).filter(|a| a.first() == Some(&b'/')).map(|a| String::from_utf8_lossy(a).into_owned());
    link("exe").into_iter().chain(link("cwd")).chain(args).collect()
}

/// Un processus de ce dossier.
pub fn running_in(dir: &Path) -> Option<u32> {
    list().find(|(pid, paths)| *pid != std::process::id() && paths.iter().any(|p| super::files::inside(p, dir))).map(|(pid, _)| pid)
}

/// Ce processus tourne-t-il encore, et toujours de ce dossier ?
pub fn still_in(pid: u32, dir: &Path) -> bool {
    one(pid).iter().any(|p| super::files::inside(p, dir))
}

#[cfg(windows)]
fn one(pid: u32) -> Vec<String> {
    crate::winproc::image_path(pid).into_iter().collect()
}

#[cfg(target_os = "macos")]
fn one(pid: u32) -> Vec<String> {
    let mut buf = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    let n = unsafe { libc::proc_pidpath(pid as i32, buf.as_mut_ptr().cast(), buf.len() as u32) };
    if n > 0 { vec![String::from_utf8_lossy(&buf[..n as usize]).into_owned()] } else { Vec::new() }
}

/// Un de ces programmes tourne-t-il ?
pub fn any_named(names: &[&str]) -> bool {
    let file = |p: &str| p.trim_end_matches('/').rsplit(['/', '\\']).next().unwrap_or_default().to_ascii_lowercase();
    list().any(|(_, paths)| paths.first().is_some_and(|p| names.iter().any(|n| file(p) == n.to_ascii_lowercase())))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn un_programme_de_ce_dossier() {
        let dir = super::super::tests::temp("procs").canonicalize().unwrap();
        let program = dir.join("jeu");
        std::fs::copy("/bin/sleep", &program).unwrap();
        assert_eq!(running_in(&dir), None);
        let mut child = std::process::Command::new(&program).arg("30").current_dir("/").spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let found = running_in(&dir);
        let named = any_named(&["jeu"]);
        let still = still_in(child.id(), &dir);
        let _ = child.kill();
        let _ = child.wait();
        // Un Mac peut refuser la copie d'un programme du système (signature).
        if found.is_some() {
            assert_eq!((found, named, still), (Some(child.id()), true, true));
        }
        assert!(!still_in(child.id(), &dir));
        assert_eq!(running_in(&dir), None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
