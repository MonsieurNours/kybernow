//! Ce que montre l'icône de KyberNow Station près de l'horloge, calculé une
//! fois pour Windows, le Mac et Linux (docs/icone-station.md).
//!
//! Chaque système donne ce qu'il sait (ses services, l'état d'Admin tel quel) :
//! [`view`] rend l'icône à afficher, l'infobulle, le menu du système, les avis
//! et tout le contenu du panneau, textes compris. Ce que la personne touche
//! revient par [`command`], qui dit quoi demander à Admin ou au système.
//! Aucun appel, aucune horloge, aucun fichier ici : les mêmes entrées donnent
//! toujours la même sortie, ce que les essais et le banc des maquettes vérifient.

pub mod command;
mod ffi;
mod menu;
mod notices;
mod pages;
pub mod qr;
pub mod text;
mod when;

use serde_json::{Value, json};

pub use command::command;
pub use text::{Lang, panel_texts};
pub use when::clock;

/// Le seul état que porte l'icône, du plus pressant au plus calme
/// (docs/refonte-0.90/SYSTEME.md, « Icônes »).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Idle,
    Session,
    Lent,
    Recording,
    Update,
    Attention,
    Stopped,
}

impl Look {
    pub const ALL: [Look; 7] = [Look::Idle, Look::Session, Look::Lent, Look::Recording, Look::Update, Look::Attention, Look::Stopped];

    /// Le nom des fichiers de `brand/v3/produits/icones-systeme`.
    pub fn name(self) -> &'static str {
        match self {
            Look::Idle => "idle",
            Look::Session => "session",
            Look::Lent => "lent",
            Look::Recording => "recording",
            Look::Update => "update",
            Look::Attention => "attention",
            Look::Stopped => "stopped",
        }
    }

    pub fn from_name(name: &str) -> Look {
        Look::ALL.into_iter().find(|l| l.name() == name).unwrap_or(Look::Stopped)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Windows,
    Mac,
    Linux,
}

/// Ce que le système sait, lu dans l'entrée de [`view`]. Champs :
/// `os` (`windows`, `mac`, `linux`), `lang`, `now` et `utc_offset` (secondes),
/// `kyber` et `admin` (`running`, `starting`, `stopping`, `stopped`, `missing`,
/// `unknown`), `busy` (clé de `station.busy`, ou nul), `startup` (nul : ne se
/// lit pas), `silent` (Admin ne répond plus depuis 10 s), `permissions` (Mac), `setup_code`, `checked` (vrai après une
/// recherche de mise à jour sans rien de neuf), `state` (`/api/local/state`),
/// `displays` (`/api/local/displays`, nul : pas encore lus), `waiting`
/// (partage ou prêt en attente d'Admin), `error` (dernier refus d'Admin).
pub(crate) struct Facts<'a> {
    pub os: Os,
    pub lang: Lang,
    pub now: i64,
    pub offset: i64,
    pub raw: &'a Value,
    pub state: &'a Value,
}

/// Un avis de l'accueil du panneau, qui met l'icône en « attention ».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Alert {
    RemoteAdmin,
    RestartPending,
    Permissions,
    Relay,
    Silent,
}

fn is_text(v: &Value) -> bool {
    v.as_str().is_some_and(|s| !s.is_empty())
}

impl<'a> Facts<'a> {
    fn read(raw: &'a Value) -> Self {
        Facts {
            os: match raw["os"].as_str() {
                Some("mac") => Os::Mac,
                Some("linux") => Os::Linux,
                _ => Os::Windows,
            },
            lang: if raw["lang"] == "en" { Lang::En } else { Lang::Fr },
            now: raw["now"].as_f64().unwrap_or_default() as i64,
            offset: raw["utc_offset"].as_f64().unwrap_or_default() as i64,
            raw,
            state: &raw["state"],
        }
    }

    pub fn s(&self, key: &str, args: &[(&str, &str)]) -> String {
        text::tr(self.lang, key, args)
    }

    pub fn running(&self) -> bool {
        self.raw["kyber"] == "running" && self.busy().is_none()
    }

    /// Démarrage, arrêt, mise à jour… : ce qui est en cours.
    pub fn busy(&self) -> Option<&'a str> {
        self.raw["busy"].as_str()
    }

    /// En train de démarrer ou de s'arrêter, demandé d'ici ou non.
    pub fn moving(&self) -> bool {
        self.busy().is_some() || matches!(self.raw["kyber"].as_str(), Some("starting" | "stopping"))
    }

    pub fn answered(&self) -> bool {
        self.running() && self.state.is_object()
    }

    /// « PC du bureau », ou « Cet ordinateur » tant qu'Admin n'a rien dit.
    pub fn computer(&self) -> String {
        self.state["hostname"].as_str().filter(|n| !n.is_empty()).map_or_else(|| self.s("station.thisComputer", &[]), str::to_owned)
    }

    pub fn live(&self) -> Option<&'a Value> {
        Some(&self.state["activity"]["live"]).filter(|l| self.answered() && l.is_object())
    }

    /// Un appareil est en session, connu d'Admin ou non.
    pub fn in_session(&self) -> bool {
        self.live().is_some() || (self.answered() && self.state["session"] == true && !self.lent())
    }

    /// « iPhone de Camille est connecté ».
    pub fn who(&self) -> String {
        match self.live().and_then(|l| l["name"].as_str()) {
            Some(name) => self.s("status.isConnected", &[("appareil", name)]),
            None => self.s("station.someoneConnected", &[]),
        }
    }

    pub fn share(&self) -> Option<&'a Value> {
        Some(&self.state["share"]).filter(|s| self.answered() && s.is_object() && s["open"] != false)
    }

    pub fn guests(&self) -> impl Iterator<Item = &'a Value> {
        self.share().and_then(|s| s["guests"].as_array()).into_iter().flatten().filter(|g| g["pending"] != true)
    }

    /// Demandes pour rejoindre un partage lancé depuis l'ordinateur : celles
    /// d'un partage ouvert par un appareil se lisent sur cet appareil.
    pub fn joining(&self) -> impl Iterator<Item = &'a Value> {
        let local = self.share().filter(|s| s["origin"] == "local");
        local.and_then(|s| s["guests"].as_array()).into_iter().flatten().filter(|g| g["pending"] == true)
    }

    pub fn lend(&self) -> Option<&'a Value> {
        Some(&self.state["lend"]).filter(|l| self.answered() && l.is_object() && l["available"] != false)
    }

    pub fn lent(&self) -> bool {
        self.lend().is_some_and(|l| matches!(l["state"].as_str(), Some("preparing" | "lent" | "ending")) && l["borrower"].is_object())
    }

    pub fn borrower(&self) -> &'a str {
        self.lend().and_then(|l| l["borrower"]["name"].as_str()).unwrap_or_default()
    }

    /// Secondes avant que l'ordinateur ne revienne, pendant le préavis.
    pub fn taking_back(&self) -> Option<i64> {
        let notice = &self.lend()?["notice"];
        let soon = self.lent() && matches!(notice["reason"].as_str(), Some("taken_back" | "time_up" | "slot_end"));
        soon.then(|| notice["at"].as_f64()).flatten().map(|at| (at as i64 - self.now).max(0))
    }

    pub fn borrowing(&self) -> impl Iterator<Item = &'a Value> {
        let free = !self.lent();
        self.lend().filter(|_| free).and_then(|l| l["requests"].as_array()).into_iter().flatten().filter(|r| is_text(&r["id"]))
    }

    pub fn pairing(&self) -> impl Iterator<Item = &'a Value> {
        let state = self.answered().then_some(self.state);
        state.and_then(|s| s["pair_requests"].as_array()).into_iter().flatten().filter(|r| is_text(&r["id"]))
    }

    /// Les apps d'avant la 0.90 qui ont demandé l'accès par code : à mettre à jour.
    pub fn old_apps(&self) -> impl Iterator<Item = &'a Value> {
        let state = self.answered().then_some(self.state);
        state.and_then(|s| s["pair_old_apps"].as_array()).into_iter().flatten().filter(|r| is_text(&r["id"]))
    }

    pub fn requests(&self) -> usize {
        self.pairing().count() + self.borrowing().count() + self.joining().count()
    }

    pub fn recording(&self) -> Option<&'a Value> {
        Some(&self.state["recording"]).filter(|r| self.answered() && r["active"] == true)
    }

    pub fn update(&self) -> Option<&'a str> {
        self.state["update_available"].as_str().filter(|v| !v.is_empty() && self.running())
    }

    /// Accordées sur trois (Mac).
    pub fn permissions(&self) -> Option<usize> {
        let p = &self.raw["permissions"];
        p.is_object().then(|| [p["screen"] == true, p["accessibility"] == true, p["microphone"] == "granted"].into_iter().filter(|g| *g).count())
    }

    /// Une demande passe avant tout avis ; un seul avis à la fois.
    pub fn alert(&self) -> Option<Alert> {
        if !self.running() || self.requests() > 0 {
            return None;
        }
        let some = |v: &Value| v.as_array().is_some_and(|a| !a.is_empty());
        if self.answered() && some(&self.state["remote_admin_sessions"]) {
            Some(Alert::RemoteAdmin)
        } else if self.permissions().is_some_and(|n| n < 3) {
            Some(Alert::Permissions)
        } else if !self.answered() && self.raw["silent"] == true {
            Some(Alert::Silent)
        } else if some(&self.state["pending_access"]) {
            Some(Alert::RestartPending)
        } else if self.state["relay"]["remote_access"] == true && self.state["relay"]["state"] == "unreachable" {
            Some(Alert::Relay)
        } else {
            None
        }
    }

    pub fn look(&self) -> Look {
        if !self.running() {
            Look::Stopped
        } else if self.requests() > 0 || self.alert().is_some() {
            Look::Attention
        } else if self.recording().is_some() {
            Look::Recording
        } else if self.lent() {
            Look::Lent
        } else if self.in_session() || self.guests().next().is_some() {
            Look::Session
        } else if self.update().is_some() {
            Look::Update
        } else {
            Look::Idle
        }
    }
}

/// Tout ce que l'icône montre, d'après ce que le système sait (voir [`Facts`]) :
/// `icon`, `tooltip`, `ticking` (un décompte avance chaque seconde), `menu`,
/// `notices`, `panel`.
pub fn view(input: &Value) -> Value {
    let f = Facts::read(input);
    let head = pages::head(&f);
    let status = if f.look() == Look::Stopped { String::new() } else { format!("\n{}", menu::status(&f)) };
    json!({
        "icon": f.look().name(),
        "tooltip": format!("KyberNow Station\n{}{status}", menu::service(&f)),
        "ticking": f.taking_back().is_some(),
        "menu": menu::menu(&f),
        "notices": notices::notices(&f),
        "panel": pages::panel(&f, head),
    })
}

/// Ce qui ne change qu'avec l'état, sans le panneau ni ses QR codes : assez
/// pour savoir s'il y a quelque chose à redessiner quand le panneau est fermé.
pub fn summary(input: &Value) -> Value {
    let f = Facts::read(input);
    let status = if f.look() == Look::Stopped { String::new() } else { format!("\n{}", menu::status(&f)) };
    json!({
        "icon": f.look().name(),
        "tooltip": format!("KyberNow Station\n{}{status}", menu::service(&f)),
        "ticking": f.taking_back().is_some(),
        "menu": menu::menu(&f),
        "notices": notices::notices(&f),
    })
}

#[cfg(test)]
mod tests;
