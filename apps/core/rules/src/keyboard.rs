//! Le clavier de l'appareil qui s'ouvre tout seul sur un champ de texte de
//! l'ordinateur, et se referme quand on le quitte
//! (docs/clavier-automatique.md). Pour un téléphone, une tablette ou un
//! navigateur tactile, sans clavier physique.
//!
//! L'ordinateur dit seulement le type du champ qui a le clavier
//! ([`Field`]), quand il change et de nouveau quand la personne clique dans
//! le champ qui l'a déjà. L'app dit ses touchers ([`AutoKeyboard::aimed`])
//! et ce que la personne fait du clavier elle-même
//! ([`AutoKeyboard::by_hand`]). Les règles :
//!
//! - il ne s'ouvre que sur un champ visé dans les [`AIMED_MS`] dernières
//!   millisecondes : une page qui prend le clavier en se chargeant, ou
//!   quelqu'un devant l'ordinateur, n'ouvre rien ;
//! - un ordinateur qui ne voit pas les clics (Linux) ne redit pas toujours
//!   son champ : si le clavier y est encore [`STILL_MS`] après un toucher,
//!   c'est ce champ qui a été touché ([`AutoKeyboard::still`]) ;
//! - il ne se referme que si l'ordinateur l'a ouvert : ouvert à la main, il
//!   reste ;
//! - l'ordinateur ne sait pas ([`Field::Unknown`] : un jeu, une app muette,
//!   une Station d'avant) : rien ne bouge, comme avant ;
//! - écran de verrouillage : il s'ouvre aussi dès le début de la session (la
//!   personne vient de demander cet ordinateur), et se referme une fois
//!   l'ordinateur déverrouillé.
//!
//! Le client web, sans le cœur, a la même machine
//! (`server/web/src/link/autokeyboard.ts`) ; les deux rejouent
//! `keyboard.json`.

/// Un champ visé depuis moins longtemps est celui que la personne voulait.
pub const AIMED_MS: u64 = 3_000;

/// Le temps laissé à l'ordinateur pour dire qu'un toucher a quitté le champ.
pub const STILL_MS: u64 = 600;

/// Le type du champ qui a le clavier sur l'ordinateur.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Field {
    /// L'ordinateur ne sait pas ; aussi un type d'une Station plus récente.
    #[default]
    Unknown,
    /// Autre chose que du texte : un bouton, une liste, le bureau.
    Elsewhere,
    Text,
    Password,
    Number,
    Search,
    /// Le code PIN de Windows, à l'écran de verrouillage.
    Pin,
}

impl Field {
    pub fn parse(word: &str) -> Self {
        match word {
            "elsewhere" => Self::Elsewhere,
            "text" => Self::Text,
            "password" => Self::Password,
            "number" => Self::Number,
            "search" => Self::Search,
            "pin" => Self::Pin,
            _ => Self::Unknown,
        }
    }

    fn keys(self) -> Option<Keys> {
        Some(match self {
            Self::Unknown | Self::Elsewhere => return None,
            Self::Text => Keys::Text,
            Self::Password => Keys::Password,
            Self::Number => Keys::Number,
            Self::Search => Keys::Search,
            Self::Pin => Keys::Pin,
        })
    }
}

/// Les touches que montre le clavier.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Keys {
    /// Le clavier de toujours : aussi celui qu'on ouvre à la main.
    #[default]
    Text,
    /// Des lettres, sans rien proposer ni retenir.
    Password,
    /// Des chiffres et la ponctuation d'un nombre.
    Number,
    /// Des lettres, Entrée dit « Rechercher ».
    Search,
    /// Un pavé de chiffres, avec de quoi revenir aux lettres (un code PIN de
    /// Windows peut en avoir).
    Pin,
}

impl Keys {
    /// `text`, `password`, `number`, `search`, `pin`.
    pub fn code(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Password => "password",
            Self::Number => "number",
            Self::Search => "search",
            Self::Pin => "pin",
        }
    }
}

/// Ce que l'app fait de son clavier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// L'ouvrir avec ces touches, ou changer celles d'un clavier déjà ouvert.
    Open(Keys),
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Up {
    /// Ouvert par ces règles, avec ces touches.
    Rule(Keys),
    /// Ouvert par la personne.
    Hand,
}

/// Une par session. Le temps est donné en millisecondes, d'une horloge qui
/// ne recule pas.
#[derive(Debug, Default)]
pub struct AutoKeyboard {
    enabled: bool,
    field: Field,
    locked: bool,
    /// L'ordinateur voit les clics, et redit le champ qui en reçoit un.
    clicks: bool,
    /// L'ordinateur a déjà dit quelque chose.
    heard: bool,
    up: Option<Up>,
    aimed: Option<u64>,
}

impl AutoKeyboard {
    /// `enabled` : le réglage « Ouvrir le clavier tout seul », et pas de
    /// clavier physique branché à l'appareil.
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            ..Self::default()
        }
    }

    /// Un clavier déjà ouvert le reste, à la personne de le fermer.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled && self.up.is_some() {
            self.up = Some(Up::Hand);
        }
    }

    /// La personne vient de cliquer sur l'ordinateur (toucher, Pencil, clic).
    pub fn aimed(&mut self, now: u64) {
        self.aimed = Some(now);
    }

    /// À appeler [`STILL_MS`] après un clic, ou régulièrement : le clavier de
    /// l'ordinateur est-il resté dans un champ ?
    pub fn still(&mut self, now: u64) -> Option<Order> {
        let settled = self
            .aimed
            .is_some_and(|at| (STILL_MS..=AIMED_MS).contains(&now.saturating_sub(at)));
        let keys = self.field.keys()?;
        if !settled || !self.enabled || self.clicks || self.up.is_some() {
            return None;
        }
        self.up = Some(Up::Rule(keys));
        Some(Order::Open(keys))
    }

    /// La personne a ouvert ou replié le clavier elle-même (bouton, touche du
    /// clavier, toucher sur l'image quand il se replie).
    pub fn by_hand(&mut self, open: bool) {
        self.up = open.then_some(Up::Hand);
        if !open {
            // Le champ redit juste après ne le rouvre pas.
            self.aimed = None;
        }
    }

    /// « ABC » sur le pavé du code PIN : le clavier entier, qui se refermera
    /// tout de même au déverrouillage.
    pub fn letters(&mut self) -> Option<Order> {
        match self.up {
            Some(Up::Rule(Keys::Pin)) => {
                self.up = Some(Up::Rule(Keys::Password));
                Some(Order::Open(Keys::Password))
            }
            _ => None,
        }
    }

    /// Un toucher sur l'image va à l'ordinateur au lieu de replier le
    /// clavier : c'est l'ordinateur qui l'a ouvert, et il dira si ce toucher
    /// a quitté le champ.
    pub fn tap_goes_through(&self) -> bool {
        self.enabled && matches!(self.up, Some(Up::Rule(_))) && self.field != Field::Unknown
    }

    /// Ce que dit l'ordinateur (`clicks` : il redit un champ cliqué).
    pub fn hears(&mut self, field: Field, locked: bool, clicks: bool, now: u64) -> Option<Order> {
        self.clicks = clicks;
        let first = !self.heard;
        let unlocked = self.locked && !locked;
        let same = self.field == field && self.locked == locked;
        (self.heard, self.field, self.locked) = (true, field, locked);
        if !self.enabled {
            return None;
        }
        if unlocked {
            // Déverrouillé par ce qui vient d'être tapé : le champ qui
            // retrouve le clavier derrière n'a pas été visé.
            self.aimed = None;
            return self.close();
        }
        match (field.keys(), self.up) {
            (_, Some(Up::Hand)) => None,
            // Le champ redit : « ABC » garde ses lettres.
            (Some(_), Some(Up::Rule(_))) if same => None,
            (Some(keys), Some(Up::Rule(shown))) if keys == shown => None,
            (Some(keys), up) => {
                let aimed = self
                    .aimed
                    .is_some_and(|at| now.saturating_sub(at) <= AIMED_MS);
                if up.is_none() && !aimed && !(locked && first) {
                    return None;
                }
                self.up = Some(Up::Rule(keys));
                Some(Order::Open(keys))
            }
            (None, _) if field == Field::Elsewhere => self.close(),
            (None, _) => None,
        }
    }

    fn close(&mut self) -> Option<Order> {
        if !matches!(self.up, Some(Up::Rule(_))) {
            return None;
        }
        self.up = None;
        Some(Order::Close)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// `keyboard.json`, rejoué aussi par le client web.
    #[test]
    fn scenarios() {
        let all: Vec<Value> = serde_json::from_str(include_str!("keyboard.json")).unwrap();
        assert!(all.len() > 15);
        for scenario in &all {
            let name = scenario["name"].as_str().unwrap();
            let mut k = AutoKeyboard::new(scenario["enabled"].as_bool().unwrap_or(true));
            for (i, step) in scenario["steps"].as_array().unwrap().iter().enumerate() {
                let at = step["at"].as_u64().unwrap();
                let order = match step["do"].as_str().unwrap() {
                    "aim" => {
                        k.aimed(at);
                        None
                    }
                    "still" => k.still(at),
                    "open" => {
                        k.by_hand(true);
                        None
                    }
                    "fold" => {
                        k.by_hand(false);
                        None
                    }
                    "on" | "off" => {
                        k.set_enabled(step["do"] == "on");
                        None
                    }
                    "letters" => k.letters(),
                    "hear" => k.hears(
                        Field::parse(step["field"].as_str().unwrap()),
                        step["locked"].as_bool().unwrap_or(false),
                        step["clicks"].as_bool().unwrap_or(true),
                        at,
                    ),
                    other => panic!("{name} : {other}"),
                };
                let said = match order {
                    None => "nothing".to_string(),
                    Some(Order::Close) => "close".to_string(),
                    Some(Order::Open(keys)) => keys.code().to_string(),
                };
                assert_eq!(
                    said,
                    step["then"].as_str().unwrap_or("nothing"),
                    "{name}, étape {i}"
                );
                if let Some(through) = step["through"].as_bool() {
                    assert_eq!(k.tap_goes_through(), through, "{name}, étape {i} : toucher");
                }
            }
        }
    }

    #[test]
    fn an_unknown_word_changes_nothing() {
        assert_eq!(Field::parse("date"), Field::Unknown);
        assert_eq!(Field::parse(""), Field::Unknown);
    }
}
