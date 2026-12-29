//! L'agent des écrans d'une Station Mac (`kybernow-display`) ou Linux
//! (`kybernow-display-linux`) : un processus à part, à qui Admin parle par
//! lignes JSON, une requête puis sa réponse.
//!
//! Chaque réponse est attendue avec un délai (STMAC-08) : la sortie de l'agent
//! est lue par un fil à part, qui passe les lignes par un canal. Un agent qui
//! ne répond pas à temps (bloqué dans CoreGraphics ou le compositeur, à la
//! sortie de veille par exemple) est arrêté, et le gestionnaire d'écrans
//! d'Admin ne se fige plus derrière lui. Sur Mac, il n'est jamais tué : on le
//! laisse finir, puis ses écrans éteints sont rendus ([`AgentPipe::gentle`]).

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use crate::i18n::Msg;

/// Délai d'une requête qui change les écrans (créer, placer, retirer, rendre).
pub const CALL_TIMEOUT: Duration = Duration::from_secs(30);
/// Délai de la veille (`state`, chaque seconde) : courte, elle repassera.
pub const OBSERVE_TIMEOUT: Duration = Duration::from_secs(5);

struct Running {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
}

impl Running {
    /// Arrêté pour de bon : tué s'il vit encore, et attendu.
    fn kill(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub struct AgentPipe {
    path: PathBuf,
    running: Mutex<Option<Running>>,
    /// Station Mac : l'agent éteint des écrans. Il n'est jamais tué (il est
    /// peut-être au milieu d'une extinction) : son entrée se ferme, on attend
    /// sa fin, puis `<agent> recover` rend les écrans qu'il aurait laissés.
    gentle: bool,
    /// Un agent s'en va encore : aucun autre n'est lancé d'ici là.
    /// Depuis quand.
    leaving: Arc<Mutex<Option<Instant>>>,
}

/// Un agent du Mac qui s'en va depuis plus longtemps : macOS est sans doute figé.
const STUCK_AFTER: Duration = Duration::from_secs(20);

impl AgentPipe {
    pub fn new(path: PathBuf) -> Self {
        AgentPipe { path, running: Mutex::new(None), gentle: false, leaving: Arc::default() }
    }

    /// Jamais tué, et ses écrans rendus après lui (voir `gentle`).
    pub fn gentle(mut self) -> Self {
        self.gentle = true;
        self
    }

    /// Un agent parti, muet ou en trop.
    fn retire(&self, r: Running) {
        if !self.gentle {
            return r.kill();
        }
        *self.leaving.lock().unwrap() = Some(Instant::now());
        let (path, leaving) = (self.path.clone(), Arc::clone(&self.leaving));
        std::thread::spawn(move || {
            let Running { mut child, stdin, lines } = r;
            // Entrée fermée : il finit ce qu'il fait, rend les écrans et s'arrête.
            drop((stdin, lines));
            let _ = child.wait();
            match Command::new(&path).arg("recover").stdin(Stdio::null()).output() {
                Ok(out) if out.status.success() => tracing::info!("agent des écrans parti, écrans du Mac rendus"),
                Ok(out) => tracing::warn!("retour des écrans du Mac : {}", String::from_utf8_lossy(&out.stdout).trim()),
                Err(e) => tracing::warn!("retour des écrans du Mac : {e}"),
            }
            *leaving.lock().unwrap() = None;
        });
    }

    /// Retire l'agent s'il s'est arrêté. De lui-même et sans erreur : rien à rendre.
    fn reap(&self, running: &mut Option<Running>) -> bool {
        let Some(status) = running.as_mut().and_then(|r| r.child.try_wait().ok().flatten()) else { return false };
        if let Some(r) = running.take()
            && self.gentle
            && !status.success()
        {
            tracing::warn!("agent des écrans tombé ({status}) : ses écrans reviennent");
            self.retire(r);
        }
        true
    }

    pub fn path(&self) -> &PathBuf {
        &self.path
    }

    /// L'agent tourne-t-il (lancé, et pas arrêté depuis) ?
    pub fn running(&self) -> bool {
        let mut running = self.running.lock().unwrap();
        self.reap(&mut running);
        running.is_some()
    }

    /// Une requête, et sa réponse dans `timeout`. `start` : lancer l'agent s'il ne tourne pas
    /// (sinon, sans agent, il n'y a rien à faire et la réponse est `None`). Un agent arrêté, ou
    /// muet au-delà du délai, est arrêté et oublié : la requête suivante en relance un.
    pub fn call(&self, req: &Value, start: bool, timeout: Duration) -> Result<Option<Value>> {
        let mut running = self.running.lock().unwrap();
        if self.reap(&mut running) {
            tracing::warn!("agent des écrans arrêté ({})", self.path.display());
        }
        if running.is_none() {
            if !start {
                return Ok(None);
            }
            // La personne lit cette phrase dans l'app : quoi faire, pas ce qui s'est passé.
            if let Some(since) = *self.leaving.lock().unwrap() {
                bail!(Msg::new(if since.elapsed() < STUCK_AFTER { "api.displaysChanging" } else { "api.displaysStuck" }));
            }
            *running = Some(self.spawn()?);
        }
        let r = running.as_mut().expect("agent lancé");
        let sent = writeln!(r.stdin, "{req}").and_then(|()| r.stdin.flush());
        let answer = match sent.map_err(|_| RecvTimeoutError::Disconnected).and_then(|()| r.lines.recv_timeout(timeout)) {
            Ok(line) => line,
            Err(RecvTimeoutError::Timeout) => {
                self.retire(running.take().expect("agent lancé"));
                tracing::warn!("agent des écrans muet depuis {} s : arrêté ({})", timeout.as_secs(), req["cmd"]);
                if self.gentle {
                    bail!(Msg::new("api.displaysStuck"));
                }
                bail!("l'agent des écrans ne répond pas (plus de {} s)", timeout.as_secs());
            }
            Err(RecvTimeoutError::Disconnected) => {
                // L'agent s'est arrêté : le système a déjà défait ses écrans.
                self.retire(running.take().expect("agent lancé"));
                bail!("l'agent des écrans ne répond plus");
            }
        };
        let v: Value = serde_json::from_str(&answer).context("réponse de l'agent illisible")?;
        // L'agent vit, macOS ne lui répond plus : on ne relance rien, on ne tue rien.
        if v["frozen"] == json!(true) {
            tracing::warn!("macOS ne répond plus aux demandes d'écran ({})", req["cmd"]);
            bail!(Msg::new("api.displaysStuck"));
        }
        if v["ok"] != json!(true) {
            bail!("{}", v["error"].as_str().unwrap_or("échec de l'agent"));
        }
        Ok(Some(v))
    }

    fn spawn(&self) -> Result<Running> {
        let mut child = Command::new(&self.path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .with_context(|| format!("lancement de {}", self.path.display()))?;
        let stdin = child.stdin.take().context("entrée de l'agent")?;
        let out = BufReader::new(child.stdout.take().context("sortie de l'agent")?);
        let (tx, lines) = channel();
        std::thread::Builder::new()
            .name("agent-ecrans".into())
            .spawn(move || {
                for line in out.lines() {
                    let Ok(line) = line else { break };
                    if tx.send(line).is_err() {
                        break;
                    }
                }
            })
            .context("fil de lecture de l'agent")?;
        tracing::info!("agent des écrans lancé ({})", self.path.display());
        Ok(Running { child, stdin, lines })
    }

    /// Laisse l'agent finir de lui-même (il s'arrête après sa réponse quand il n'a plus d'écran),
    /// au plus `within`, puis l'arrête. (Mac : l'agent Linux reste en marche tant qu'Admin tourne.)
    pub fn finish(&self, within: Duration) {
        let Some(mut r) = self.running.lock().unwrap().take() else { return };
        let deadline = Instant::now() + within;
        while Instant::now() < deadline {
            if r.child.try_wait().ok().flatten().is_some() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        tracing::warn!("agent des écrans toujours là après {} s : arrêté", within.as_secs());
        self.retire(r);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un faux agent : `{"ok":true}` à chaque ligne, sauf `dors` (muet 30 s) et `fin` (s'arrête).
    fn fake_agent() -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("kn-agent-ecrans-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("agent.sh");
        std::fs::write(
            &path,
            "#!/bin/sh\nwhile read l; do case \"$l\" in *dors*) sleep 30;; *fin*) echo '{\"ok\":true}'; exit 0;; *rate*) echo '{\"ok\":false,\"error\":\"raté\"}';; *) echo '{\"ok\":true,\"n\":1}';; esac; done\n",
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        (dir, path)
    }

    /// Station Mac : un agent muet n'est jamais tué, il finit ; un agent tombé
    /// voit ses écrans rendus ; et aucun autre n'est lancé d'ici là.
    #[test]
    fn agent_du_mac_jamais_tue_et_ecrans_rendus() {
        let dir = std::env::temp_dir().join(format!("kn-agent-mac-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("agent.sh");
        // `lent` : occupé une seconde sans répondre, puis il note qu'il a fini. `tombe` : il plante.
        let script = "#!/bin/sh\nd=$(dirname \"$0\")\n[ \"$1\" = recover ] && { echo rendu >> \"$d/journal\"; echo '{\"ok\":true}'; exit 0; }\nwhile read l; do case \"$l\" in *lent*) sleep 1; echo fini >> \"$d/journal\";; *tombe*) exit 9;; *) echo '{\"ok\":true}';; esac; done\n";
        std::fs::write(&path, script).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        let journal = || std::fs::read_to_string(dir.join("journal")).unwrap_or_default();
        let pipe = AgentPipe::new(path).gentle();
        let gone = || {
            let t = Instant::now();
            while pipe.leaving.lock().unwrap().is_some() && t.elapsed() < Duration::from_secs(10) {
                std::thread::sleep(Duration::from_millis(20));
            }
        };
        pipe.call(&json!({ "cmd": "create" }), true, CALL_TIMEOUT).unwrap();
        let mute = pipe.call(&json!({ "cmd": "lent" }), false, Duration::from_millis(100)).unwrap_err();
        assert!(mute.to_string().contains("redémarrez-le"), "dit quoi faire : {mute}");
        assert_eq!(journal(), "", "encore au travail, pas tué");
        let busy = pipe.call(&json!({ "cmd": "create" }), true, CALL_TIMEOUT).unwrap_err();
        assert!(busy.to_string().contains("dans quelques secondes"), "{busy}");
        // Toujours là bien plus tard : macOS est figé.
        *pipe.leaving.lock().unwrap() = Instant::now().checked_sub(STUCK_AFTER);
        let stuck = pipe.call(&json!({ "cmd": "create" }), true, CALL_TIMEOUT).unwrap_err();
        assert!(stuck.to_string().contains("redémarrez-le"), "{stuck}");
        gone();
        assert_eq!(journal(), "fini\nrendu\n", "il finit, puis les écrans sont rendus");
        // Tombé : vu à la requête suivante, ou pendant celle-ci.
        pipe.call(&json!({ "cmd": "create" }), true, CALL_TIMEOUT).unwrap();
        assert!(pipe.call(&json!({ "cmd": "tombe" }), false, CALL_TIMEOUT).is_err());
        gone();
        assert_eq!(journal(), "fini\nrendu\nrendu\n");
        assert!(pipe.call(&json!({ "cmd": "create" }), true, CALL_TIMEOUT).unwrap().is_some(), "un autre peut partir");
        drop(pipe);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// macOS figé : l'agent le dit, Admin répond tout de suite une phrase
    /// claire, garde cet agent et n'en lance pas d'autre.
    #[test]
    fn macos_fige_admin_repond_et_n_insiste_pas() {
        let dir = std::env::temp_dir().join(format!("kn-agent-fige-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("agent.sh");
        std::fs::write(&path, "#!/bin/sh\nd=$(dirname \"$0\")\necho parti >> \"$d/journal\"\nwhile read l; do echo '{\"ok\":false,\"frozen\":true,\"error\":\"x\"}'; done\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        let pipe = AgentPipe::new(path).gentle();
        let t = Instant::now();
        for _ in 0..20 {
            let e = pipe.call(&json!({ "cmd": "isolate" }), true, CALL_TIMEOUT).unwrap_err();
            assert!(e.to_string().contains("redémarrez-le"), "{e}");
        }
        assert!(t.elapsed() < Duration::from_secs(5), "Admin n'attend pas");
        assert!(pipe.running() && pipe.leaving.lock().unwrap().is_none());
        assert_eq!(std::fs::read_to_string(dir.join("journal")).unwrap(), "parti\n", "un seul agent");
        drop(pipe);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn reponse_delai_et_relance() {
        let (dir, path) = fake_agent();
        let pipe = AgentPipe::new(path);
        // Sans agent et sans `start` : rien.
        assert!(pipe.call(&json!({ "cmd": "state" }), false, OBSERVE_TIMEOUT).unwrap().is_none());
        assert_eq!(pipe.call(&json!({ "cmd": "create" }), true, CALL_TIMEOUT).unwrap().unwrap()["n"], 1);
        assert!(pipe.running());
        assert_eq!(pipe.call(&json!({ "cmd": "rate" }), false, CALL_TIMEOUT).unwrap_err().to_string(), "raté");
        // Muet : la réponse n'est pas attendue au-delà du délai, et l'agent est arrêté.
        let t = Instant::now();
        let err = pipe.call(&json!({ "cmd": "dors" }), false, Duration::from_millis(300)).unwrap_err();
        assert!(t.elapsed() < Duration::from_secs(5), "délai tenu");
        assert!(err.to_string().contains("ne répond pas"), "{err}");
        assert!(!pipe.running());
        // La requête suivante en relance un.
        assert!(pipe.call(&json!({ "cmd": "state" }), false, OBSERVE_TIMEOUT).unwrap().is_none());
        assert!(pipe.call(&json!({ "cmd": "create" }), true, CALL_TIMEOUT).unwrap().is_some());
        // Il s'arrête de lui-même après sa réponse : `finish` le voit partir.
        assert!(pipe.call(&json!({ "cmd": "fin" }), false, CALL_TIMEOUT).unwrap().is_some());
        let t = Instant::now();
        pipe.finish(Duration::from_secs(5));
        assert!(t.elapsed() < Duration::from_secs(4));
        assert!(!pipe.running());
        // Un agent qui ne part pas : arrêté au bout du délai.
        pipe.call(&json!({ "cmd": "create" }), true, CALL_TIMEOUT).unwrap();
        let t = Instant::now();
        pipe.finish(Duration::from_millis(200));
        assert!(t.elapsed() < Duration::from_secs(3));
        assert!(!pipe.running());
        let _ = std::fs::remove_dir_all(dir);
    }
}
