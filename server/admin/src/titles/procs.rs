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

/// Linux : l'exécutable, puis le programme que lancent ses arguments, car un
/// jeu Windows tourne sous Proton, dont le programme est ailleurs. Ni le
/// dossier courant ni un document ouvert ne font un jeu.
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
    let exe = std::fs::read_link(at.join("exe")).ok().map(|p| p.display().to_string());
    let args = super::files::read_proc(&at.join("cmdline")).unwrap_or_default();
    exe.into_iter().chain(programs(&args)).collect()
}

/// Les programmes nommés par une ligne de commande : le premier, un `.exe`, un script.
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
fn programs(cmdline: &[u8]) -> Vec<String> {
    let args = cmdline.split(|b| *b == 0).map(|a| String::from_utf8_lossy(a).into_owned()).enumerate();
    let program = |a: &str| [".exe", ".sh", ".x86_64", ".x86"].iter().any(|x| a.to_ascii_lowercase().ends_with(x));
    args.filter(|(i, a)| a.starts_with('/') && (*i == 0 || program(a))).map(|(_, a)| a).collect()
}

/// Les outils de plantage que des jeux gardent ouverts à côté d'eux, et parfois après.
fn is_crash_tool(path: &str) -> bool {
    const NAMES: [&str; 8] = ["unitycrashhandler", "crashreportclient", "crashpad_handler", "crashpad-handler", "crashhandler", "crashreporter", "crashsender", "bssndrpt"];
    let name = path.rsplit(['/', '\\']).next().unwrap_or_default().to_ascii_lowercase();
    NAMES.iter().any(|n| name.starts_with(n))
}

/// Les processus de ce dossier, hors des outils de plantage connus.
pub fn running_in(dir: &Path) -> Vec<u32> {
    list()
        .filter(|(pid, paths)| *pid != std::process::id() && paths.iter().any(|p| super::files::inside(p, dir)) && !paths.iter().any(|p| is_crash_tool(p)))
        .map(|(pid, _)| pid)
        .collect()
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
        assert!(running_in(&dir).is_empty());
        let mut child = std::process::Command::new(&program).arg("30").current_dir("/").spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let found = running_in(&dir);
        let named = any_named(&["jeu"]);
        let still = still_in(child.id(), &dir);
        let _ = child.kill();
        let _ = child.wait();
        // Un Mac peut refuser la copie d'un programme du système (signature).
        if !found.is_empty() {
            assert_eq!((found, named, still), (vec![child.id()], true, true));
        }
        assert!(!still_in(child.id(), &dir));
        assert!(running_in(&dir).is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn un_programme_qui_n_est_que_dans_le_dossier() {
        let dir = super::super::tests::temp("cwd").canonicalize().unwrap();
        std::fs::write(dir.join("notes.txt"), "").unwrap();
        let mut child = std::process::Command::new("/usr/bin/tail").args(["-f", &dir.join("notes.txt").display().to_string()]).current_dir(&dir).stdout(std::process::Stdio::null()).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(running_in(&dir).is_empty());
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn les_outils_de_plantage() {
        for tool in ["/jeux/Col/UnityCrashHandler64.exe", r"C:\Jeux\Col\Engine\Binaries\Win64\CrashReportClient.exe", "/jeux/Col/crashpad_handler"] {
            assert!(is_crash_tool(tool), "{tool}");
        }
        for game in ["/jeux/Crash Bandicoot/CrashBandicoot.exe", "/jeux/Col/col", "/jeux/crashpad_handler/col"] {
            assert!(!is_crash_tool(game), "{game}");
        }
    }

    #[test]
    fn le_programme_d_une_ligne_de_commande() {
        let line = |a: &[&str]| programs(a.join("\0").as_bytes());
        assert_eq!(line(&["/usr/bin/python3", "/x/proton", "waitforexitandrun", "/jeux/Col/Col.exe"]), ["/usr/bin/python3", "/jeux/Col/Col.exe"]);
        assert_eq!(line(&["/bin/bash", "/jeux/Col/lancer.sh"]), ["/bin/bash", "/jeux/Col/lancer.sh"]);
        assert_eq!(line(&["gedit", "/jeux/Col/notes.txt"]), Vec::<String>::new());
    }
}
