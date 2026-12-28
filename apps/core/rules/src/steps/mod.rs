//! Les étapes d'une connexion (docs/plongee.md, « Les étapes ») : ce que montre
//! l'écran de connexion, le même dans toutes les apps. Une app dit ce que le
//! cœur annonce ([`Steps::at`]) et l'arrivée de l'image ([`Steps::picture`]),
//! appelle [`Steps::tick`] avec l'heure, et pose ce que rend [`View`] : l'état
//! de chaque ligne, sa marque, sa phrase. Elle ne calcule rien elle-même.
//!
//! Une étape franchie d'un coup se voit quand même 180 ms ; l'image, elle,
//! n'attend jamais l'affichage. [`View::next`] dit quand rappeler : rien ne
//! tourne quand rien ne bouge.
//!
//! La lumière des marques et celle du grand bloc ([`super::block::Block::step`])
//! suivent [`light`], à la même heure : donner le même `now` aux deux.
//! `brand/v3/source/web/etapes.mjs` est la même machine pour les pages :
//! `scenarios.txt` éprouve les deux.

pub mod values;

use super::motion::values::*;
use values::*;

/// Lignes au plus.
pub const MAX: usize = 3;

/// Où passe la lumière à l'heure `now` (ms, l'horloge de l'app) : de 0 à 1 le
/// long de son chemin, courbe comprise ; 1 pendant le repos de la boucle.
pub fn light(now: f64) -> f64 {
    STEPS_CURVE.at(now.rem_euclid(STEPS_LOOP) / (STEPS_LOOP * STEPS_PASS))
}

/// Ce que le cœur annonce (`Status`), réduit à la connexion.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stage {
    /// `Preparing` ; pour une console, son réveil.
    #[default]
    Preparing,
    Connecting,
    FirstImages,
    /// `StationRestarting` : prend la place de l'étape en cours, jusqu'à la
    /// prochaine annonce.
    Restarting,
}

impl Stage {
    /// Pour les ponts : l'ordre de l'énumération.
    pub const fn from_u8(v: u8) -> Stage {
        match v {
            1 => Stage::Connecting,
            2 => Stage::FirstImages,
            3 => Stage::Restarting,
            _ => Stage::Preparing,
        }
    }
}

/// À quoi on se connecte : cela fait la liste des étapes.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Route {
    #[default]
    Computer,
    /// Console PlayStation allumée : connexion, premières images.
    Console,
    /// Console en veille : réveil, connexion, premières images.
    ConsoleAsleep,
}

impl Route {
    pub const fn from_u8(v: u8) -> Route {
        match v {
            1 => Route::Console,
            2 => Route::ConsoleAsleep,
            _ => Route::Computer,
        }
    }
}

/// Le texte d'une ligne.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Label {
    #[default]
    Display,
    Connect,
    Frames,
    Restarting,
    ConsoleWake,
    ConsoleConnect,
    ConsoleFrames,
}

impl Label {
    pub const ALL: [Label; 7] = [Label::Display, Label::Connect, Label::Frames, Label::Restarting, Label::ConsoleWake, Label::ConsoleConnect, Label::ConsoleFrames];

    pub const fn from_u8(v: u8) -> Label {
        if (v as usize) < Label::ALL.len() { Label::ALL[v as usize] } else { Label::Display }
    }

    /// Sa clé dans les textes des écrans (`apps/core/src/i18n/ecrans`).
    pub const fn key(self) -> &'static str {
        match self {
            Label::Display => "link:connection.steps.display.text",
            Label::Connect => "link:connection.steps.connect.text",
            Label::Frames => "link:connection.steps.frames.text",
            Label::Restarting => "link:connection.restarting",
            Label::ConsoleWake => "games:common.wakingTheConsole",
            Label::ConsoleConnect => "games:common.connectingToTheConsole",
            Label::ConsoleFrames => "games:common.firstFrames",
        }
    }

    /// La clé de la phrase écrite dessous : « Plus long que d'habitude… », ou
    /// ce que fait la Station qui redémarre.
    pub const fn note_key(self) -> &'static str {
        match self {
            Label::Display => "link:titles.cx.long.0",
            Label::Connect => "link:titles.cx.long.1",
            Label::Frames => "link:titles.cx.long.2",
            Label::Restarting => "link:titles.cx.red",
            Label::ConsoleWake => "link:titles.cx.console.0",
            Label::ConsoleConnect => "link:titles.cx.console.1",
            Label::ConsoleFrames => "link:titles.cx.console.2",
        }
    }
}

/// L'annonce d'un lecteur d'écran, une par étape : `{i}`, `{n}`, et `{t}`, le
/// texte de la ligne. Un redémarrage se dit par son seul texte.
pub const SPOKEN_KEY: &str = "link:titles.cx.dit";

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Todo,
    Now,
    Done,
}

/// Une ligne à dessiner. Tout va de 0 à 1.
///
/// Couleurs : `now` et `done` mêlent celle du texte entre « à venir », « en
/// cours » et « faite » ; une moitié de la marque prend la couleur de ce texte,
/// ou l'accent à hauteur de `*_accent`, pour son contour comme pour son
/// remplissage (opacité `*_fill`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Row {
    pub now: f32,
    pub done: f32,
    pub plaster_accent: f32,
    pub plaster_fill: f32,
    pub crystal_accent: f32,
    pub crystal_fill: f32,
    /// La coupe, à l'accent.
    pub line: f32,
    /// La lumière qui passe dans la coupe : son opacité, et le morceau éclairé.
    /// `from` = `to` : rien à dessiner.
    pub light: f32,
    pub from: f32,
    pub to: f32,
    /// L'opacité de la phrase. Sa place reste réservée quand elle est à 0.
    pub note_alpha: f32,
    pub state: State,
    pub label: Label,
    /// La phrase à écrire : [`Label::note_key`] de cette valeur. Elle garde son
    /// texte pendant qu'elle s'efface.
    pub note: Label,
}

/// Ce que montre l'écran à une heure donnée.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// Millisecondes avant de rappeler [`Steps::tick`] : 0, à la prochaine
    /// image ; infini, plus rien ne changera sans un appel.
    pub next: f64,
    pub rows: [Row; MAX],
    pub count: u8,
    /// L'étape en cours, à partir de 0. Quand elle change, ou `restarting` :
    /// `Block::step(current + 1, count)` et une annonce au lecteur d'écran.
    pub current: u8,
    pub restarting: bool,
}

/// Ce qui change en fondu d'un état à l'autre : les huit premiers nombres de [`Row`].
type Look = [f64; 8];

fn look(state: State, reduced: bool) -> Look {
    match state {
        State::Todo => [0.0; 8],
        // Mouvement réduit : la marque est à moitié pleine, sans lumière.
        State::Now if reduced => [1.0, 0.0, 1.0, WASH, 1.0, 1.0, REDUCED_LINE_ALPHA, 0.0],
        State::Now => [1.0, 0.0, 1.0, WASH, 1.0, WASH, LINE_ALPHA, 1.0],
        State::Done => [0.0, 1.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0],
    }
}

/// Une ligne en mouvement.
#[derive(Debug, Clone, Copy)]
struct Line {
    from: Look,
    to: Look,
    since: f64,
    ms: f64,
    state: State,
    note: Label,
    note_from: f64,
    note_to: f64,
    note_since: f64,
}

fn part(now: f64, since: f64, ms: f64) -> f64 {
    if ms <= 0.0 { 1.0 } else { ((now - since) / ms).clamp(0.0, 1.0) }
}

impl Line {
    fn new(label: Label) -> Line {
        Line { from: [0.0; 8], to: [0.0; 8], since: 0.0, ms: 0.0, state: State::Todo, note: label, note_from: 0.0, note_to: 0.0, note_since: 0.0 }
    }

    fn look(&self, now: f64) -> Look {
        let p = CURVE_OUT.at(part(now, self.since, self.ms));
        std::array::from_fn(|i| self.from[i] + (self.to[i] - self.from[i]) * p)
    }

    fn go(&mut self, to: Look, now: f64, ms: f64) {
        if self.to != to {
            *self = Line { from: self.look(now), to, since: now, ms, ..*self };
        }
    }

    fn note_alpha(&self, now: f64, ms: f64) -> f64 {
        self.note_from + (self.note_to - self.note_from) * part(now, self.note_since, ms)
    }

    fn say(&mut self, note: Option<Label>, now: f64, ms: f64) {
        let to = if note.is_some() { 1.0 } else { 0.0 };
        if to != self.note_to {
            self.note_from = self.note_alpha(now, ms);
            self.note_to = to;
            self.note_since = now;
        }
        self.note = note.unwrap_or(self.note);
    }

    fn moving(&self, now: f64, note_ms: f64) -> bool {
        self.from != self.to && now < self.since + self.ms || self.note_from != self.note_to && now < self.note_since + note_ms
    }
}

#[derive(Debug, Clone)]
pub struct Steps {
    labels: [Label; MAX],
    lines: [Line; MAX],
    count: usize,
    reduced: bool,
    /// L'étape affichée ; aucune avant le premier [`Steps::tick`].
    shown: Option<usize>,
    /// Celle du cœur.
    goal: usize,
    /// Depuis quand l'étape affichée l'est.
    since: f64,
    restarting: bool,
    /// Le cœur vient de reprendre : l'attente de l'étape recommence.
    again: bool,
    /// L'image est là : plus rien n'avance.
    over: bool,
}

impl Steps {
    pub fn new(route: Route, reduced: bool) -> Steps {
        let labels = match route {
            Route::Computer => [Label::Display, Label::Connect, Label::Frames],
            Route::ConsoleAsleep => [Label::ConsoleWake, Label::ConsoleConnect, Label::ConsoleFrames],
            Route::Console => [Label::ConsoleConnect, Label::ConsoleFrames, Label::ConsoleFrames],
        };
        Steps {
            labels,
            lines: labels.map(Line::new),
            count: if route == Route::Console { 2 } else { MAX },
            reduced,
            shown: None,
            goal: 0,
            since: 0.0,
            restarting: false,
            again: false,
            over: false,
        }
    }

    /// Mouvement réduit : ni lumière, ni fondu.
    pub fn set_reduced(&mut self, on: bool) {
        self.reduced = on;
    }

    /// Le cœur annonce une étape, dans n'importe quel ordre : un retour en
    /// arrière fait revenir l'affichage aussitôt.
    pub fn at(&mut self, stage: Stage) {
        let first = MAX - self.count;
        let goal = match stage {
            Stage::Restarting => {
                self.restarting = true;
                return;
            }
            Stage::Preparing => 0,
            Stage::Connecting => 1 - first,
            Stage::FirstImages => 2 - first,
        };
        self.again |= self.restarting;
        self.restarting = false;
        self.goal = goal;
    }

    /// L'image est là : l'affichage s'arrête où il en est, sa lumière s'éteint.
    pub fn picture(&mut self) {
        self.over = true;
    }

    /// Ce qu'il faut montrer à l'heure `now`, en millisecondes.
    pub fn tick(&mut self, now: f64) -> View {
        // L'écran arrive avec sa première étape déjà en cours.
        let first = self.shown.is_none();
        if !self.over {
            self.advance(now);
        }
        let shown = self.shown.unwrap_or(0);
        let (change, note_ms) = if self.reduced { (0.0, 0.0) } else { (if first { 0.0 } else { STEPS_NEXT }, STEPS_NOTE) };
        let slow = now - self.since >= STEPS_SLOW;
        for (i, line) in self.lines[..self.count].iter_mut().enumerate() {
            line.state = match i.cmp(&shown) {
                std::cmp::Ordering::Less => State::Done,
                std::cmp::Ordering::Equal => State::Now,
                std::cmp::Ordering::Greater => State::Todo,
            };
            let mut to = look(line.state, self.reduced);
            if self.over {
                to[7] = 0.0;
                line.go(to, now, if self.reduced { 0.0 } else { STEPS_END });
                continue;
            }
            line.go(to, now, change);
            let note = match line.state {
                State::Now if self.restarting => Some(Label::Restarting),
                State::Now if slow => Some(self.labels[i]),
                _ => None,
            };
            line.say(note, now, note_ms);
        }
        self.view(now, shown, note_ms)
    }

    /// La file d'affichage.
    fn advance(&mut self, now: f64) {
        let Some(shown) = self.shown else {
            self.shown = Some(0);
            self.since = now;
            return;
        };
        let next = if self.goal < shown || self.restarting {
            self.goal
        } else if self.goal > shown && now - self.since >= STEPS_HOLD {
            shown + 1
        } else {
            shown
        };
        if next != shown || self.again {
            self.since = now;
        }
        self.again = false;
        self.shown = Some(next);
    }

    fn view(&self, now: f64, shown: usize, note_ms: f64) -> View {
        let along = LIGHT_FROM + (LIGHT_TO - LIGHT_FROM) * light(now);
        let cut = |v: f64| (v / CUT_LENGTH).clamp(0.0, 1.0) as f32;
        let mut rows = [Row::default(); MAX];
        for (i, (row, line)) in rows.iter_mut().zip(&self.lines[..self.count]).enumerate() {
            let v = line.look(now).map(|v| v as f32);
            let lit = v[7] > 0.0;
            *row = Row {
                now: v[0],
                done: v[1],
                plaster_accent: v[2],
                plaster_fill: v[3],
                crystal_accent: v[4],
                crystal_fill: v[5],
                line: v[6],
                light: v[7],
                from: if lit { cut(along) } else { 0.0 },
                to: if lit { cut(along + LIGHT_LENGTH) } else { 0.0 },
                note_alpha: line.note_alpha(now, note_ms) as f32,
                state: line.state,
                label: if self.restarting && i == shown { Label::Restarting } else { self.labels[i] },
                note: line.note,
            };
        }
        View { rows, count: self.count as u8, current: shown as u8, restarting: self.restarting, next: self.next(now, shown, note_ms) }
    }

    fn next(&self, now: f64, shown: usize, note_ms: f64) -> f64 {
        if self.lines[..self.count].iter().any(|l| l.moving(now, note_ms)) {
            return 0.0;
        }
        if self.over {
            return f64::INFINITY;
        }
        let mut next = f64::INFINITY;
        if !self.reduced {
            // Pendant le repos de la boucle, rien à redessiner.
            let at = now.rem_euclid(STEPS_LOOP);
            next = if at < STEPS_LOOP * STEPS_PASS { 0.0 } else { STEPS_LOOP - at };
        }
        if self.goal != shown {
            next = next.min(self.since + STEPS_HOLD - now);
        }
        if !self.restarting && now - self.since < STEPS_SLOW {
            next = next.min(self.since + STEPS_SLOW - now);
        }
        next.max(0.0)
    }
}

#[cfg(test)]
mod tests;
