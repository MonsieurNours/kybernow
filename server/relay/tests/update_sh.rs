//! La mise à jour de la nuit reprend aussi les fichiers du compose (update.sh, « Les fichiers du
//! compose ») : `sh update.sh fichiers <dossier>` fait la même comparaison que la nuit, sans Docker.
//! Un fichier jamais retouché et plus ancien est remplacé (l'ancien en `.bak`) ; un fichier retouché
//! à la main : rien n'est remplacé. `.env`, `config/`, `secrets/` et `data/` ne bougent jamais.

use std::path::{Path, PathBuf};
use std::process::Command;

const RELAY_DIR: &str = env!("CARGO_MANIFEST_DIR");

fn sha(bytes: &[u8]) -> String {
    ring::digest::digest(&ring::digest::SHA256, bytes).as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

fn compose(revision: u32, extra: &str) -> String {
    format!("name: kybernow-relay\nservices:\n  relay:\n    environment:\n      KN_RELAY_COMPOSE: \"{revision}\"\n{extra}")
}

/// Un dossier vide, propre à cet essai.
fn fresh(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kn-update-sh-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, name: &str, text: &str) {
    if let Some(parent) = Path::new(name).parent() {
        std::fs::create_dir_all(dir.join(parent)).unwrap();
    }
    std::fs::write(dir.join(name), text).unwrap();
}

fn read(dir: &Path, name: &str) -> Option<String> {
    std::fs::read_to_string(dir.join(name)).ok()
}

/// Les fichiers d'une « image » : le compose en révision 3, update.sh et lego.sh, et les empreintes
/// des versions publiées (`published`, plus les nouvelles).
fn image(name: &str, published: &[(&str, &str)]) -> PathBuf {
    let dir = fresh(&format!("image-{name}"));
    let new = [("docker-compose.yml", compose(3, "      NOUVEAU: \"1\"\n")), ("update.sh", "# update.sh nouveau\n".into()), ("lego.sh", "# lego.sh nouveau\n".into())];
    let mut sums = String::new();
    for (name, text) in &new {
        write(&dir, name, text);
        sums.push_str(&format!("{}  {name}\n", sha(text.as_bytes())));
    }
    for (name, text) in published {
        sums.push_str(&format!("{}  {name}\n", sha(text.as_bytes())));
    }
    write(&dir, "compose.sha256", &sums);
    dir
}

/// Une installation : les trois fichiers, et des réglages qui ne doivent jamais bouger.
fn install(name: &str, compose_text: &str, update: &str, lego: &str) -> PathBuf {
    let dir = fresh(name);
    write(&dir, "docker-compose.yml", compose_text);
    write(&dir, "update.sh", update);
    write(&dir, "lego.sh", lego);
    write(&dir, ".env", "RELAY_DOMAIN=relais.exemple.org\n");
    write(&dir, "config/relay.toml", "[accounts]\n");
    write(&dir, "secrets/smtp_password", "secret\n");
    write(&dir, "data/accounts.db", "base\n");
    dir
}

/// `sh update.sh fichiers <image>` dans l'installation : son code de sortie.
fn run(install: &Path, image: &Path) -> i32 {
    let out = Command::new("sh").arg(Path::new(RELAY_DIR).join("update.sh")).arg("fichiers").arg(image).current_dir(install).output().unwrap();
    eprintln!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    out.status.code().unwrap_or(-1)
}

fn settings_untouched(dir: &Path) {
    assert_eq!(read(dir, ".env").as_deref(), Some("RELAY_DOMAIN=relais.exemple.org\n"));
    assert_eq!(read(dir, "config/relay.toml").as_deref(), Some("[accounts]\n"));
    assert_eq!(read(dir, "secrets/smtp_password").as_deref(), Some("secret\n"));
    assert_eq!(read(dir, "data/accounts.db").as_deref(), Some("base\n"));
}

#[test]
fn compose_connu_et_plus_ancien_remplace() {
    let old_compose = compose(2, "");
    let (old_update, old_lego) = ("# update.sh d'avant\n", "# lego.sh d'avant\n");
    let img = image("connu", &[("docker-compose.yml", &old_compose), ("update.sh", old_update), ("lego.sh", old_lego)]);
    let dir = install("connu", &old_compose, old_update, old_lego);
    assert_eq!(run(&dir, &img), 0);
    assert_eq!(read(&dir, "docker-compose.yml"), read(&img, "docker-compose.yml"));
    assert_eq!(read(&dir, "update.sh"), read(&img, "update.sh"));
    assert_eq!(read(&dir, "lego.sh"), read(&img, "lego.sh"));
    assert_eq!(read(&dir, "docker-compose.yml.bak"), Some(old_compose));
    assert_eq!(read(&dir, "update.sh.bak").as_deref(), Some(old_update));
    assert!(read(&dir, "docker-compose.yml.nouveau").is_none());
    settings_untouched(&dir);
    // Une seconde fois : déjà à jour, rien à faire.
    assert_eq!(run(&dir, &img), 1);
}

#[test]
fn compose_retouche_laisse_et_rien_d_autre() {
    let old_compose = compose(2, "");
    let old_update = "# update.sh d'avant\n";
    let img = image("retouche", &[("docker-compose.yml", &old_compose), ("update.sh", old_update)]);
    let edited = compose(2, "      RUST_LOG: debug\n");
    let dir = install("retouche", &edited, old_update, "# lego.sh nouveau\n");
    assert_eq!(run(&dir, &img), 3);
    assert_eq!(read(&dir, "docker-compose.yml"), Some(edited));
    assert_eq!(read(&dir, "update.sh").as_deref(), Some(old_update), "un fichier retouché : rien n'est remplacé");
    assert!(read(&dir, "docker-compose.yml.bak").is_none() && read(&dir, "update.sh.bak").is_none());
    settings_untouched(&dir);
}

#[test]
fn compose_connu_mais_pas_plus_ancien_garde() {
    // Une version publiée de même révision (un commentaire changé) : le compose reste ; update.sh,
    // connu et différent, est repris.
    let same_revision = compose(3, "      # commentaire d'une autre version\n");
    let old_update = "# update.sh d'avant\n";
    let img = image("meme-revision", &[("docker-compose.yml", &same_revision), ("update.sh", old_update)]);
    let dir = install("meme-revision", &same_revision, old_update, "# lego.sh nouveau\n");
    assert_eq!(run(&dir, &img), 0);
    assert_eq!(read(&dir, "docker-compose.yml"), Some(same_revision));
    assert_eq!(read(&dir, "update.sh"), read(&img, "update.sh"));
}

#[test]
fn image_sans_empreintes_rien() {
    let img = fresh("image-vide");
    let dir = install("sans-empreintes", &compose(2, ""), "# u\n", "# l\n");
    assert_eq!(run(&dir, &img), 1);
    assert_eq!(read(&dir, "docker-compose.yml"), Some(compose(2, "")));
}

/// `sh update.sh journaux` : le conteneur du relais est refait la veille de l'échéance, avec l'image en place ; pas
/// avant, ni avec 0. Un faux `docker` note ce qu'on lui demande.
#[test]
#[cfg(unix)]
fn journaux_du_relais_30_jours_au_plus() {
    use std::os::unix::fs::PermissionsExt;
    let dir = fresh("journaux");
    let bin = dir.join("bin");
    write(&dir, "bin/docker", "#!/bin/sh\ncase \"$*\" in\n  'compose ps -q relay') echo c1 ;;\n  *'{{.Created}}'*) cat \"$FAUX/cree\" ;;\n  *'{{.Config.Image}}'*) echo relais:0.90.0 ;;\n  *) echo \"$RELAY_IMAGE $*\" >> \"$FAUX/demande\" ;;\nesac\n");
    std::fs::set_permissions(bin.join("docker"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let day = |ago: u64| {
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() - ago * 86_400;
        kybernow_relay::accounts::store::iso(at as i64).replace('Z', ".123456789Z")
    };
    let asked = |env: &str, created: &str| {
        write(&dir, ".env", &format!("RELAY_IMAGE=relais:latest\n{env}"));
        write(&dir, "cree", created);
        let _ = std::fs::remove_file(dir.join("demande"));
        let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
        let out = Command::new("sh").arg(Path::new(RELAY_DIR).join("update.sh")).arg("journaux").current_dir(&dir).env("PATH", path).env("FAUX", &dir).env_remove("RELAY_LOG_DAYS").output().unwrap();
        eprintln!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        (out.status.code().unwrap(), read(&dir, "demande"))
    };
    let again = Some("relais:0.90.0 compose up -d --no-build --force-recreate relay\n".to_string());
    assert_eq!(asked("", &day(28)), (0, None));
    assert_eq!(asked("", &day(29)), (0, again.clone()));
    assert_eq!(asked("RELAY_LOG_DAYS=7\n", &day(5)), (0, None));
    assert_eq!(asked("RELAY_LOG_DAYS=7\n", &day(6)), (0, again.clone()));
    assert_eq!(asked("RELAY_LOG_DAYS=0\n", &day(400)), (0, None));
    assert_eq!(asked("RELAY_LOG_DAYS=jamais\n", &day(40)), (0, again), "illisible : 30 jours");
    assert_eq!(asked("", "?"), (1, None), "âge illisible : rien n'est touché");
}

/// Les fichiers de ce dossier sont dans compose.sha256 (sinon : `sh compose-empreintes.sh`), et le
/// Dockerfile les met dans l'image.
#[test]
fn les_fichiers_du_depot_sont_connus() {
    let sums = std::fs::read_to_string(Path::new(RELAY_DIR).join("compose.sha256")).unwrap();
    for name in ["docker-compose.yml", "update.sh", "lego.sh"] {
        let bytes = std::fs::read(Path::new(RELAY_DIR).join(name)).unwrap();
        let line = format!("{}  {name}", sha(&bytes));
        assert!(sums.lines().any(|l| l == line), "{name} absent de compose.sha256 : sh compose-empreintes.sh");
    }
    let dockerfile = std::fs::read_to_string(Path::new(RELAY_DIR).join("Dockerfile")).unwrap();
    assert!(dockerfile.contains("COPY docker-compose.yml update.sh lego.sh compose.sha256 /usr/share/kybernow-relay/"));
    // La même place que dans update.sh et dans la commande donnée par le relais.
    let script = std::fs::read_to_string(Path::new(RELAY_DIR).join("update.sh")).unwrap();
    assert!(script.contains("files_dir=/usr/share/kybernow-relay"));
    assert!(kybernow_relay::config::COMPOSE_ONCE.contains("relay:/usr/share/kybernow-relay/update.sh"));
}
