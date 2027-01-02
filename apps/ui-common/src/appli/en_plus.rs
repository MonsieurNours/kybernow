//! Cet appareil est un écran de plus d'un ordinateur (docs/ecran-en-plus.md) : l'image est seule, et tout geste va à
//! l'ordinateur. Un mot et « Arrêter » se montrent au début, puis quand la souris bouge, d'un doigt tiré depuis le bord haut,
//! ou à la première touche de la manette ou de la télécommande ; OK agit alors, Retour le cache.

use kybernow_rules::block::{EDGE_MOVE, Edge, Place as Spot, edge_place};

use super::*;
use crate::vues::accueil as vue;

/// Le mot s'en va après ce temps sans geste.
const SHOWN: f64 = 4200.0;
/// Le doigt part de ce bord, et descend d'autant, en points.
const PULL: (f32, f32) = (28.0, 36.0);

/// Ce que l'écran a déjà montré des appareils proches.
#[derive(Debug, Default)]
pub struct NearSeen {
    ask: Option<String>,
}

impl Ui {
    /// Met l'accueil d'accord avec les demandes. `free` : aucune session.
    pub fn follow_near(&mut self, c: &crate::near::Center, seen: &mut NearSeen, free: bool) {
        let r = c.request.as_ref().filter(|r| !r.adds && r.what != crate::near::What::Bring && free);
        if r.map(|r| &r.id) != seen.ask.as_ref() {
            // Sans réponse d'ici, elle s'en va : annulée là-bas, ou expirée.
            if seen.ask.take().is_some() && self.ask.as_ref().is_some_and(|a| a.told.is_some()) { self.close(Kind::Request) }
            if let Some(r) = r && self.mode == Mode::Home && self.top().is_none_or(|k| k != Kind::Notice) && self.dawning().is_none() {
                self.close_all();
                seen.ask = Some(r.id.clone());
                self.asked(Ask { id: r.id.clone(), display: r.what == crate::near::What::Screen, stops: r.stops.clone(), computer: r.computer.clone(), from: String::new(), told: Some((r.right, r.words(), r.seconds)) });
            }
        }
        // Un accord gardé : l'écran se prépare sans question.
        if let Some((id, right)) = c.begin.clone() && c.opening.is_some() && self.mode == Mode::Home { self.start_display(id, right) }
        // La session d'un autre appareil vient ici : une connexion ordinaire.
        if c.passes && let Some(id) = c.opening.as_deref() && self.mode == Mode::Home {
            let name = self.world.machines.iter().find(|m| m.id == id).map_or(String::new(), |m| m.name.clone());
            self.close_all();
            self.connecting_as(id, &name);
        }
    }

    /// Cet ordinateur peut être choisi dans « Utiliser cet appareil comme écran ».
    pub(super) fn can_take(&self, m: &Machine) -> bool {
        m.role == Role::Host && (m.takes_display || vues::dispo::shows_all())
    }

    /// Le bord qui touche l'ordinateur : posé à droite, le bord gauche.
    fn edge(&self) -> Spot {
        let right = self.screen_of.as_ref().is_none_or(|s| s.1);
        edge_place(if right { Edge::Left } else { Edge::Right }, self.size.0 as f64, self.size.1 as f64)
    }

    /// L'écran se prépare : les étapes, et le bloc qui rejoint le bord par où l'image entre.
    pub fn start_display(&mut self, id: String, right: bool) {
        self.screen_of = Some((id, right));
        (self.title, self.screen_leaves) = (None, None);
        (self.low, self.focus) = (false, "connect".into());
        self.mode = Mode::Home;
        self.block.set_place(bloc::home(self.place, self.size, self.wide()));
        self.start_steps();
        let to = self.edge();
        self.block.move_to(to, EDGE_MOVE);
    }
    /// L'ordinateur dont cet appareil devient l'écran, et sa place.
    pub fn display_of(&self) -> Option<&(String, bool)> {
        self.screen_of.as_ref()
    }

    /// Le mot se montre, pour un temps.
    pub(super) fn stir_display(&mut self) {
        self.screen_since = self.now;
        // La vitrine le garde à l'écran : rien à revoir.
        if !vues::dispo::shows_all() { self.later(SHOWN + 1.0, Later::Look) }
        // À la manette et à la télécommande, « Arrêter » a le foyer.
        self.want = (!self.desk()).then(|| ".sf-ecran [data-id=stop]".into());
    }
    /// Un mot est à l'écran.
    pub(super) fn display_told(&self) -> bool {
        self.mode == Mode::Display && (vues::dispo::shows_all() || self.screen_over || self.screen_leaves.is_some() || self.now - self.screen_since < SHOWN)
    }
    /// Une session commence sur l'ordinateur : l'écran le dit, puis se retire.
    pub fn display_leaves(&mut self, said: String) {
        if self.mode == Mode::Display { (self.screen_leaves, self.screen_since) = (Some(said), self.now) }
    }

    pub(super) fn display_over(&mut self) {
        let id = self.screen_of.take().map(|s| s.0).unwrap_or_default();
        let n = self.world.machines.iter().find(|m| m.id == id).map_or(String::new(), |m| m.name.clone());
        // Comme dans les maquettes : le bloc se referme à sa place de l'accueil.
        self.block.close(Some(super::bloc::home(self.place, self.size, self.wide())));
        self.sound("back");
        (self.mode, self.title, self.screen_over, self.screen_pull, self.screen_leaves) = (Mode::Home, None, false, None, None);
        self.landing = Some(crate::textes::owned("link.titles.useAsDisplay.fin", &n));
    }

    pub(super) fn display_body(&self) -> Html {
        if !self.display_told() { return html!("<div class=\"{}\" data-mode=\"ecran\"></div>", if self.desk() { "l-ui" } else { "t-ui" }) }
        let (id, right) = self.screen_of.clone().unwrap_or_default();
        let n = self.world.machines.iter().find(|m| m.id == id).map_or("", |m| m.name.as_str());
        vue::being_display(n, right, self.screen_leaves.as_deref(), self.place)
    }

    pub(super) fn on_display_words(&self, win: &Window, x: f32, y: f32) -> bool {
        self.display_told() && win.rect(win.find(".sf-ep")).is_some_and(|r| {
            let k = win.screen().k;
            let (x, y) = (x / k, y / k);
            x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3]
        })
    }

    /// Vrai : ce geste n'a rien à choisir ici.
    pub(super) fn display_event(&mut self, e: &Event, win: &mut Window) -> bool {
        match e {
            Event::Move(x, y) => {
                self.screen_over = self.on_display_words(win, *x, *y);
                self.stir_display();
                false
            }
            Event::Leave => { self.screen_over = false; false }
            Event::Down(x, y) | Event::Up(x, y) | Event::Second(x, y) => !self.on_display_words(win, *x, *y),
            Event::Key { key, repeat, .. } => {
                if matches!(key, Key::Escape | Key::Back) { self.display_back(); return true }
                let told = self.display_told();
                self.stir_display();
                // Une touche gardée enfoncée montre le mot, sans l'arrêter.
                if told && !repeat && matches!(key, Key::Enter | Key::Space) { self.stop_display() }
                true
            }
            Event::Choose(_) => false,
            _ => true,
        }
    }

    /// « Arrêter ». L'image vient d'arriver : un appui déjà parti ne l'arrête pas.
    pub(super) fn stop_display(&mut self) {
        if self.screen_leaves.is_none() && self.now >= self.screen_from + parcours::GUARD { self.orders.push(Order::StopDisplay) }
    }

    /// Retour montre « Arrêter », ou le cache. Seul OK arrête : appuyé deux fois, Retour n'arrête rien par surprise.
    pub(super) fn display_back(&mut self) {
        if self.display_told() && self.screen_leaves.is_none() { self.screen_since = self.now - SHOWN } else { self.stir_display() }
    }

    /// Un doigt sur l'image : il va à l'ordinateur ; tiré depuis le bord haut, il montre aussi « Arrêter ». Vrai : il est sur le
    /// mot, et n'est pas à l'ordinateur.
    pub fn display_touch(&mut self, t: Touch, x: f32, y: f32, win: &Window) -> bool {
        if self.mode != Mode::Display { return false }
        let k = win.screen().k;
        match t {
            Touch::Down => self.screen_pull = (y < PULL.0 * k).then_some(y),
            Touch::Move if self.screen_pull.is_some_and(|from| y - from > PULL.1 * k) => { self.screen_pull = None; self.stir_display() }
            Touch::Move => {}
            _ => self.screen_pull = None,
        }
        self.on_display_words(win, x, y)
    }
}

impl Board {
    /// Ce que l'appareil en session apprend des autres (`near::notice`) : l'avis attend sa réponse, et s'en va avec la demande.
    /// `seen` : celui qu'il montre déjà.
    pub fn near_notice(&mut self, n: Option<crate::near::Notice>, seen: &mut Option<String>) {
        use crate::vues::session::{Reply, Toast, Tone};
        if n.as_ref().map(|n| &n.id) == seen.as_ref() { return }
        let toast = self.view.toast.as_ref().filter(|t| !t.motion.closing);
        let ours = toast.is_some_and(|t| t.replies.iter().any(|r| r.value.starts_with("ecran")));
        if seen.take().is_some() && ours { self.quiet() }
        let Some(n) = n else { return };
        // Un avis qui attend déjà une réponse la garde.
        if self.view.toast.as_ref().is_some_and(|t| !t.motion.closing && !t.replies.is_empty()) { return }
        *seen = Some(n.id);
        self.asks_now();
        let replies = n.replies.into_iter().map(|(text, value, main)| Reply { text, act: "app", value, main }).collect();
        // Le départ de la session n'est pas une question : rien ne frappe.
        if n.seconds.is_some() { self.sounds.push("knock") }
        self.toast(Toast { icon: n.icon, title: n.title, text: n.text, combo: None, replies, tone: Tone::Plain, place: "", motion: Default::default(), swap: None }, f64::from(n.seconds.unwrap_or(60)) * 1000.0);
    }
}
