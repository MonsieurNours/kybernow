//! Les écrans de l'app, dessinés d'après les maquettes webOS
//! (https://claude.ai/artifact/2TNZZrYYZpHvdQqLXzSLGv) et les écrans communs
//! des apps KyberNow Link (docs/link-ui.md) : accueil, ajout, réglages,
//! manettes, session. Chaque fonction de dessin lit l'état (`App`)
//! et inscrit les éléments choisissables dans un `Frame`.

mod account;
mod autotest;
mod calibration;
pub mod canvas;
mod consoles;
pub mod home;
pub mod icons;
mod join;
mod lend;
mod log_send;
#[cfg(test)]
pub mod mesure;
mod offer;
mod pads;
mod pair;
mod quality;
mod session;
pub mod settings;
mod share;
mod shortcuts;
pub mod theme;
mod welcome;
mod widgets;

// Regarder : les écrans de qui regarde (panneau « Écran »), pour les essais.
#[allow(unused_imports)]
pub use quality::screen_items as watch_screen_items;

use std::time::Instant;

use tiny_skia::Pixmap;

use crate::app::{App, Rect, Screen, Target};
use canvas::{Canvas, Font, Rgba, Text};
use theme::*;

/// Images embarquées.
pub struct Assets {
    pub logo: Pixmap,
}

impl Assets {
    pub fn load() -> Self {
        let logo = canvas::decode_png(include_bytes!("../../assets/logo.png")).unwrap_or_else(|| Pixmap::new(1, 1).unwrap());
        Self { logo }
    }
}

/// Les éléments choisissables d'un dessin et le focus courant.
pub struct Frame {
    pub hits: Vec<(Target, Rect)>,
    pub focus: Target,
}

impl Frame {
    /// Inscrit un élément ; rend vrai s'il a le focus.
    pub fn hit(&mut self, t: Target, r: Rect) -> bool {
        self.hits.push((t, r));
        self.focus == t
    }
}

/// Ce qui doit être dessiné pour la session : rien (l'image seule), ou
/// l'interface par-dessus.
pub fn session_overlay_visible(app: &App) -> bool {
    let Some(s) = &app.session else { return false };
    use crate::app::Phase::*;
    s.menu
        || s.keys
        || s.share_panel
        || s.watch_panel
        || s.lend_panel
        || app.dialog.is_some()
        || s.show_stats
        || s.ps.as_ref().is_some_and(|p| p.keyboard.is_some() || p.cant_display)
        || !matches!(s.phase, Streaming)
        || s.notice.as_ref().is_some_and(|(_, t)| t.elapsed().as_secs_f32() < 4.0)
        || app.auto_banner_visible()
        || s.shortcuts
        || s.reminder_visible()
}

/// Dessine l'écran courant ; rend les éléments choisissables.
pub fn draw(app: &App, cv: &mut Canvas, assets: &Assets) -> Vec<(Target, Rect)> {
    let mut f = Frame { hits: Vec::new(), focus: app.focus };
    match app.screen {
        Screen::Home => home::draw(app, cv, assets, &mut f),
        Screen::Add => pair::draw(app, cv, &mut f),
        Screen::Join => join::draw(app, cv, &mut f),
        // Une confirmation ouverte : seuls ses boutons se choisissent.
        Screen::Settings if app.dialog.is_some() => {
            let mut under = Frame { hits: Vec::new(), focus: Target::DialogOk };
            settings::draw(app, cv, &mut under);
            settings::dialog(app, cv, &mut f);
        }
        Screen::Settings => settings::draw(app, cv, &mut f),
        Screen::Gamepads => pads::draw(app, cv, &mut f),
        Screen::Session => session::draw(app, cv, &mut f),
        Screen::HdrCalibration => calibration::draw(app, cv, &mut f),
        Screen::PlayStation => consoles::add_screen(app, cv, &mut f),
        Screen::PsSettings => consoles::settings(app, cv, &mut f),
        Screen::Account => account::draw(app, cv, &mut f),
        Screen::AutoTest => autotest::draw(app, cv, &mut f),
        Screen::Welcome => welcome::draw(app, cv, assets, &mut f),
        Screen::LogSend => log_send::draw(app, cv, &mut f),
    }
    // Une confirmation par-dessus l'accueil (retirer un ordinateur emprunté) ou la session (rendre l'ordinateur) :
    // seuls ses boutons se choisissent.
    // L'avis « … a aussi une mise à jour », en plein écran par-dessus l'accueil (docs/link-ui.md).
    if app.station_notice.is_some() && app.screen == Screen::Home && app.dialog.is_none() {
        offer::notice(app, cv, &mut f);
    }
    // Le menu du bouton du compte, par-dessus l'accueil : seules ses lignes se choisissent.
    if app.account_menu_open() && app.station_notice.is_none() {
        welcome::account_menu(app, cv, &mut f);
    }
    if app.dialog.is_some() && matches!(app.screen, Screen::Home | Screen::Session) {
        f.hits.clear();
        settings::dialog(app, cv, &mut f);
    }
    // « Voir les raccourcis » : la liste, plein écran par-dessus les réglages de l'app.
    if app.shortcuts_settings && app.screen == Screen::Settings && app.dialog.is_none() {
        shortcuts::overlay(app, cv, &mut f);
    }
    if let Some((msg, at)) = &app.toast
        && at.elapsed().as_secs_f32() < 4.0
    {
        toast(cv, msg, at);
    }
    f.hits
}

/// Capsule passagère en bas de l'écran.
fn toast(cv: &mut Canvas, msg: &str, at: &Instant) {
    let t = at.elapsed().as_secs_f32();
    let a = if t > 3.6 { ((4.0 - t) / 0.4).clamp(0.0, 1.0) } else { 1.0 };
    let style = Text::new(Font::Regular, 24.0, FROST.alpha(a));
    let w = cv.text_width(style, msg) + 72.0;
    let x = (canvas::W - w) / 2.0;
    let y = canvas::H - 150.0;
    cv.rrect(x, y, w, 64.0, 32.0, Rgba(14, 19, 28, (235.0 * a) as u8));
    cv.rrect_stroke(x, y, w, 64.0, 32.0, 1.5, SPECTRE.alpha(0.5 * a));
    cv.text(x + 36.0, y + 41.0, style, msg);
}
