//! Chaque écran d'une télé, d'une console portable et du boîtier, parcouru à la télécommande, aller et retour : le banc ne
//! compare que des écrans arrêtés. `KYBERNOW_VITRINE_DONNEES` et `_IMAGES` comme pour lui :
//!   cargo run --release -p kybernow-ui --features vitrine --example vitrine -- parcours [filtre]

use super::*;

thread_local! {
    /// Le dernier écran joué n'avait rien à choisir.
    static EMPTY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Une page ne demande jamais plus de pas que cela.
const FAR: usize = 60;

/// Parcourt les écrans dont le nom contient `only` ; rend les défauts.
pub fn tours(only: &str) -> Vec<String> {
    let data = PathBuf::from(std::env::var("KYBERNOW_VITRINE_DONNEES").expect("KYBERNOW_VITRINE_DONNEES"));
    let images = PathBuf::from(std::env::var("KYBERNOW_VITRINE_IMAGES").expect("KYBERNOW_VITRINE_IMAGES"));
    let bench = data.parent().unwrap().parent().unwrap().to_path_buf();
    crate::images::install(move |n| Pixmap::load_png(images.join(n.trim_start_matches("img/"))).ok());
    dispo::show_all(true);
    let json = |p: &Path| -> Value { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() };
    let data = json(&data);
    let (mut gl, mut views, mut bad, mut n) = (Offscreen::new(), Vec::new(), Vec::new(), 0);
    let mut none: Vec<String> = Vec::new();
    let mut files: Vec<PathBuf> = std::fs::read_dir(bench.join("catalogue")).unwrap().filter_map(|f| Some(f.ok()?.path())).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    files.sort();
    for f in files {
        let file = f.file_stem().unwrap().to_string_lossy().into_owned();
        for k in json(&f)["ecrans"].as_object().into_iter().flat_map(|o| o.keys()) {
            let id = format!("{file}.{k}");
            let tv = matches!(&*file, "tv" | "tvset" | "manettes" | "linkos" | "deck") || k.split('.').any(|p| p.starts_with("tele"));
            // Un téléphone, la partie d'une console et les pages d'aide du site ne sont pas des écrans de télé ; un test ou
            // une connexion se termine tout seul, pendant que l'on regarde.
            if !tv || k.starts_with("telephone") || matches!(&*id, "console.telepartie" | "linkos.petite" | "tvset.image.test" | "tv.connexion.titre") || id.starts_with("linkos.carte") || file == "demarrage" || !id.contains(only) { continue }
            let deck = file == "deck";
            let t = Task { tour: true, id: id.clone(), english: false, dark: true, instant: None, size: if deck { (1280.0, 800.0) } else { (1920.0, 1080.0) }, k: 1.0, out: PathBuf::new() };
            let began = std::time::Instant::now();
            let played = play(&t, &bench, &data["fr"], &mut gl, &mut views);
            if began.elapsed().as_secs() >= 20 { eprintln!("{id} : {} s", began.elapsed().as_secs()) }
            match played {
                Ok(()) => if EMPTY.take() { none.push(id) } else { n += 1 },
                Err(e) if e.contains("pas encore") || e.contains("inconnu") => {}
                Err(e) => bad.push(format!("{id} : {e}")),
            }
        }
    }
    println!("{n} écrans parcourus sans défaut, {} avec, {} sans rien à choisir : {}", bad.len(), none.len(), none.join(", "));
    bad
}

impl Show<'_> {
    fn press(&mut self, k: Key) {
        self.send(Event::Key { key: k, ctrl: false, shift: false, repeat: false });
        self.send(Event::KeyUp(k));
        self.advance(450.0);
    }
    /// L'élément choisi : celui qui a le foyer, ou, dans les réglages d'une télé, celui qui est marqué.
    fn here(&self) -> crate::cristal::Id {
        let n = self.win.focused();
        if n != crate::cristal::NONE { n } else { self.win.find("[data-id].vu") }
    }
    fn at(&self) -> String {
        let n = self.here();
        if n == crate::cristal::NONE { return String::new() }
        let x = &self.win.dom.nodes[n];
        format!("{}|{}|{}", x.attr("data-id").unwrap_or(""), x.attr("data-a").unwrap_or(""), x.attr("data-v").unwrap_or(""))
    }
    /// L'élément `x` (voir [`Show::at`]) est encore à l'écran.
    fn still_there(&self, x: &str) -> bool {
        let k: Vec<&str> = x.split('|').collect();
        self.win.dom.nodes.iter().enumerate().any(|(n, e)| ["data-id", "data-a", "data-v"].iter().zip(&k).all(|(a, v)| e.attr(a).unwrap_or("") == *v) && self.win.rect(n).is_some())
    }
    /// Une touche ; vrai si le foyer a changé. Partout où il arrive, il est entier.
    fn go(&mut self, k: Key, trail: &mut String) -> Result<bool, String> {
        let (from, under, mode) = (self.at(), self.ui.covered(), self.ui.mode);
        self.press(k);
        // L'écran a changé de lui-même (la connexion a abouti, l'image est là) : le parcours s'arrête.
        if self.ui.mode != mode || self.here() == crate::cristal::NONE && self.win.stops(0).is_empty() { return Ok(false) }
        let to = self.at();
        // Une surface est devant : le foyer y reste, et ce qui est dessous ne bouge pas.
        if under.is_some() && self.ui.covered().is_some() {
            if under != self.ui.covered() { return Err(format!("la page de dessous a bougé (après {trail})")) }
            if !self.ui.holds(self.win) { return Err(format!("le foyer est passé derrière la surface : {to} (après {trail})")) }
        }
        if from != to { trail.push_str(match k { Key::Up => "↑", Key::Down => "↓", Key::Left => "←", _ => "→" }) }
        match self.win.cut_short_at(self.here()) { Some(e) => Err(format!("{e} (après {trail})")), None => Ok(from != to) }
    }
    fn all(&mut self, k: Key, trail: &mut String) -> Result<usize, String> {
        for i in 0..FAR { if !self.go(k, trail)? { return Ok(i) } }
        Err(format!("ne s'arrête pas (après {})", trail.chars().take(90).collect::<String>()))
    }

    /// De haut en bas en visitant chaque rangée, puis de bas en haut, puis encore une fois : on retrouve le même haut et le
    /// même bas, et rien n'est coupé.
    pub(super) fn tour(&mut self, id: &str) -> Result<(), String> {
        // Rien à choisir ici : une session sans menu, une attente. Compté à part.
        EMPTY.set(self.here() == crate::cristal::NONE);
        if EMPTY.get() { return Ok(()) }
        // Un écran que la maquette fait défiler à la main n'a pas encore suivi son foyer.
        let mode = self.ui.mode;
        if id.ends_with(".bas") { self.press(Key::Down) }
        if self.win.cut_short_at(self.here()).is_some() { self.advance(700.0) }
        if self.ui.mode != mode || self.here() == crate::cristal::NONE { return Ok(()) }
        if let Some(e) = self.win.cut_short_at(self.here()) { return Err(format!("{e} (à l'arrivée)")) }
        let mut trail = String::new();
        self.all(Key::Up, &mut trail)?;
        for _ in 0..FAR {
            let row = self.at();
            let right = self.all(Key::Right, &mut trail)?;
            for _ in 0..right { if self.at() != row { self.go(Key::Left, &mut trail)?; } }
            // L'écran a changé de lui-même : rien à en dire.
            if self.ui.mode != mode { return Ok(()) }
            // La rangée n'est plus là : des pages se sont ouvertes, ou un curseur se règle à gauche. C'est Retour qui en sort,
            // une page à la fois.
            for _ in 0..3 {
                if self.ui.mode != mode || self.still_there(&row) { break }
                self.press(Key::Back);
                self.advance(700.0);
                trail.push('⏎');
            }
            if self.ui.mode != mode || !self.still_there(&row) { return Err(format!("de {row}, Droite mène à une impasse : {} (après {trail})", self.at())) }
            if !self.go(Key::Down, &mut trail)? { break }
        }
        self.all(Key::Up, &mut trail)?;
        let top = self.at();
        self.all(Key::Down, &mut trail)?;
        let low = self.at();
        self.all(Key::Up, &mut trail)?;
        if self.ui.mode != mode || low.is_empty() { return Ok(()) }
        if self.at() != top { return Err(format!("le haut n'est plus le même : {top}, puis {}", self.at())) }
        self.all(Key::Down, &mut trail)?;
        if self.at() != low { return Err(format!("le bas n'est plus le même : {low}, puis {}", self.at())) }
        Ok(())
    }
}
