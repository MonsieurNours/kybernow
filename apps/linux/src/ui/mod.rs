//! Les écrans de l'app, dessinés d'après les maquettes
//! (https://claude.ai/artifact/MgBJNBJ4WEMFvVB6Ujfxhc) et les écrans communs
//! des apps Link (docs/link-ui.md) : lancement, accueil, ajout, réglages,
//! manettes, session, chacun pour le bureau, le Steam Deck et le salon. Chaque fonction de dessin lit l'état (`App`) et inscrit les
//! éléments choisissables dans un `Frame`.

mod account;
mod autotest;
pub mod brand;
pub mod canvas;
pub mod home;
pub mod icons;
mod join;
mod journal;
mod launch;
mod lend;
#[cfg(test)]
pub mod mesure;
mod offer;
mod pads;
mod pair;
mod ps;
mod quality;
mod session;
mod settings;
mod setup;
mod share;
mod shortcuts;
mod device;
mod station;
pub mod theme;
mod welcome;
mod widgets;

use std::time::Instant;

pub use home::{gbit as gbit_label, profile_label};
#[allow(unused_imports)]
pub use launch::{TOTAL as LAUNCH, TOTAL_REDUCED as LAUNCH_REDUCED};
// Le geste du pointeur sur la barre du bureau (app de bureau seulement).
#[allow(unused_imports)]
pub use session::{at_bar_edge, column_max_scroll, floating_button_shown, over_bar, stats_stage_at, HINT_STRIP};
// Regarder : les écrans de qui regarde (barre, panneau), pour les essais.
#[allow(unused_imports)]
pub use quality::screen_items as watch_screen_items;

use crate::app::{App, Layout, Phase, Rect, Screen, SessionId, SessionUi, Target};

/// Ce que dit le bouton principal de l'accueil pour cet ordinateur (« Se connecter », « Regarder »…), pour les essais.
#[cfg(test)]
pub fn home_main_label(app: &App, h: &crate::model::Host) -> &'static str {
    home::main_action(app, h).1
}
use canvas::{Align, Canvas, Font, Rgba, Text};
use theme::*;

/// Les éléments choisissables d'un dessin, le focus et le pointeur.
pub struct Frame {
    pub hits: Vec<(Target, Rect)>,
    pub focus: Target,
    /// L'anneau du focus se voit (manette, clavier).
    pub show_focus: bool,
    pub pointer: Option<(f32, f32)>,
}

impl Frame {
    /// Inscrit un élément ; rend (focus visible, survolé).
    pub fn state(&mut self, t: Target, r: Rect) -> (bool, bool) {
        self.hits.push((t, r));
        let focused = self.focus == t && self.show_focus;
        let hover = self.pointer.is_some_and(|(x, y)| r.contains(x, y));
        (focused, hover)
    }

}

/// Ce que montre une fenêtre de la session. Une session à plusieurs écrans a
/// une fenêtre plein écran par écran de l'appareil (docs/multi-ecrans.md) :
/// l'écran principal porte la connexion, les capsules et la fin sur erreur,
/// les autres le même fond sans texte ; la barre de session n'est que dans
/// la fenêtre où le geste a lieu, le trait du haut dans toutes. Avec plusieurs
/// ordinateurs (docs/plusieurs-ordinateurs.md), chaque fenêtre est celle d'une
/// session : elle dessine la sienne, active ou non.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View {
    /// La session que montre la fenêtre ; `None` : la session active (ou l'app, hors session).
    pub session: Option<SessionId>,
    /// La fenêtre de l'interface : celle de l'écran principal.
    pub main: bool,
    /// La barre de session s'ouvre dans cette fenêtre.
    pub bar: bool,
    /// L'ordinateur n'a pas pu créer l'écran de cette fenêtre : le fond de la
    /// connexion, avec une seule ligne.
    pub missing: bool,
    /// La fenêtre a reçu l'image de son écran ; sinon, tant que la connexion
    /// n'est pas finie, elle garde le fond de la connexion.
    pub has_frame: bool,
}

impl View {
    /// Une seule fenêtre (accueil, session à un écran) : elle montre tout.
    pub const SINGLE: View = View { session: None, main: true, bar: true, missing: false, has_frame: true };
}

/// La session que montre cette fenêtre : la sienne, sinon la session active.
pub fn view_session(app: &App, view: View) -> Option<&SessionUi> {
    view.session.and_then(|id| app.session_by(id)).or_else(|| app.session())
}

/// La fenêtre est celle d'une session qui n'est pas l'active : elle garde son image et
/// ses surimpressions (connexion, fin sur erreur) quel que soit l'écran que l'app montre
/// à la session active (les manettes, par exemple).
fn background_session(app: &App, view: View) -> bool {
    view.session.is_some_and(|id| Some(id) != app.active)
}

/// Dessine l'écran courant ; rend les éléments choisissables.
pub fn draw(app: &App, cv: &mut Canvas) -> Vec<(Target, Rect)> {
    draw_view(app, cv, View::SINGLE)
}

/// Dessine l'écran courant dans une fenêtre de la session (voir [`View`]).
pub fn draw_view(app: &App, cv: &mut Canvas, view: View) -> Vec<(Target, Rect)> {
    let mut f = Frame { hits: Vec::new(), focus: app.focus, show_focus: app.keyboard_focus || app.layout.console(), pointer: app.pointer };
    let background = background_session(app, view);
    match if background { Screen::Session } else { app.screen } {
        Screen::Launch => launch::draw(app, cv),
        Screen::Home => home::draw(app, cv, &mut f),
        Screen::Add => pair::draw(app, cv, &mut f),
        Screen::Join => join::draw(app, cv, &mut f),
        Screen::Settings => settings::draw(app, cv, &mut f),
        Screen::Gamepads => pads::draw(app, cv, &mut f),
        Screen::Session => session::draw(app, cv, &mut f, view),
        Screen::Setup => setup::draw(app, cv, &mut f),
        Screen::Device => device::draw(app, cv, &mut f),
        Screen::Standby => cv.clear(INK),
        Screen::Account => account::draw(app, cv, &mut f),
        Screen::Welcome => welcome::draw(app, cv, &mut f),
    }
    // Une confirmation par-dessus l'accueil (retirer un ordinateur emprunté) ou la session (rendre l'ordinateur) ;
    // les réglages dessinent la leur.
    if view.main && !background && app.confirm.is_some() && matches!(app.screen, Screen::Home | Screen::Session) {
        settings::confirm(app, cv, &mut f);
    }
    // L'avis « … a aussi une mise à jour », par-dessus l'accueil (docs/link-ui.md, « Mise à jour des Stations »).
    if view.main && !background && app.station_notice.is_some() && app.screen == Screen::Home && app.confirm.is_none() {
        offer::notice(app, cv, &mut f);
    }
    // Le menu du bouton du compte, par-dessus l'accueil (docs/link-ui.md, « Sans compte, ensuite »).
    if view.main && !background && app.account_menu_open() {
        welcome::account_menu(app, cv, &mut f);
    }
    // « Hors de chez vous ? », par-dessus l'accueil (docs/link-ui.md, « Accueil et compte KyberNow »).
    if view.main && !background && app.welcome.away.is_some() && app.screen == Screen::Home {
        welcome::away(app, cv, &mut f);
    }
    // Le panneau du test du profil Auto, par-dessus l'accueil ou les réglages.
    if view.main && !background && app.autotest.is_some() && matches!(app.screen, Screen::Home | Screen::Settings) {
        autotest::overlay(app, cv, &mut f);
    }
    // « Envoyer le journal » (QR code, ou « Télécharger le journal » au bureau), par-dessus les réglages (de l'app, de l'appareil sur Link OS).
    if view.main && !background && app.journal.is_some() && matches!(app.screen, Screen::Settings | Screen::Device) {
        journal::overlay(app, cv, &mut f);
    }
    // « Voir les raccourcis » : la liste, par-dessus les réglages (de l'app, de l'appareil sur Link OS).
    if view.main && !background && app.shortcuts_settings && matches!(app.screen, Screen::Settings | Screen::Device) {
        shortcuts::overlay(app, cv, &mut f);
    }
    if view.main
        && !background
        && let Some((msg, at)) = &app.toast
        && at.elapsed().as_secs_f32() < 4.0
    {
        toast(app, cv, msg, at);
    }
    f.hits
}

/// Ce qui s'ouvre par-dessus un écran de la 0.90 et garde encore son ancien dessin (`crate::crystal::covered`).
pub fn draw_over(app: &App, cv: &mut Canvas) -> Vec<(Target, Rect)> {
    let mut f = Frame { hits: Vec::new(), focus: app.focus, show_focus: app.keyboard_focus || app.layout.console(), pointer: app.pointer };
    cv.clear(Rgba(0, 0, 0, 0));
    if app.confirm.is_some() {
        settings::confirm(app, cv, &mut f);
    } else if app.station_notice.is_some() {
        offer::notice(app, cv, &mut f);
    }
    if app.welcome.away.is_some() {
        welcome::away(app, cv, &mut f);
    }
    if app.autotest.is_some() {
        autotest::overlay(app, cv, &mut f);
    }
    f.hits
}

/// L'interface se voit-elle pendant la session (connexion, menu, barre,
/// statistiques, capsule, trait de la barre) ; sinon l'image seule.
#[cfg(any(test, not(feature = "device")))]
pub fn session_overlay_visible(app: &App) -> bool {
    overlay_visible(app, View::SINGLE)
}

/// Comme [`session_overlay_visible`], pour une fenêtre de la session.
pub fn overlay_visible(app: &App, view: View) -> bool {
    session_overlay_busy(app, view) || window_hint(app, view)
}

/// Seul le trait de la barre se voit : il ne bouge pas, l'interface n'est
/// redessinée ni renvoyée à chaque seconde, et seul son bandeau (`HINT_STRIP`
/// points en haut) se pose sur l'image.
#[cfg(any(test, not(feature = "device")))]
pub fn session_hint_only(app: &App) -> bool {
    hint_only(app, View::SINGLE)
}

/// Comme [`session_hint_only`], pour une fenêtre de la session.
pub fn hint_only(app: &App, view: View) -> bool {
    !session_overlay_busy(app, view) && window_hint(app, view)
}

/// Le trait de la barre se voit dans cette fenêtre : le geste est possible
/// (`session::bar_hint`) et la fenêtre montre son image.
fn window_hint(app: &App, view: View) -> bool {
    view_session(app, view).is_some_and(|s| session::bar_hint(app, s)) && (view.main || view.has_frame)
}

/// Autre chose que le trait : connexion, menu, barre, statistiques, capsule, bouton flottant.
fn session_overlay_busy(app: &App, view: View) -> bool {
    let Some(s) = view_session(app, view) else { return false };
    if !matches!(s.phase, Phase::Streaming) {
        return true;
    }
    // Une fenêtre qui n'a pas encore son image garde le fond de la connexion.
    if !view.main && !view.has_frame {
        return true;
    }
    let toast = !background_session(app, view) && app.toast.as_ref().is_some_and(|(_, t)| t.elapsed().as_secs_f32() < 4.2);
    let capsule = view.main && (s.notice.as_ref().is_some_and(|(_, t)| t.elapsed().as_secs_f32() < 4.2) || toast);
    // Les bandeaux du début de session (PyroWave, autre réseau que celui du test) se posent sur l'image.
    let banner = view.main && (s.pw_banner_visible() || s.auto_banner_visible() || s.reminder_visible());
    // Le bouton flottant se pose sur l'image de l'écran principal (docs/link-ui.md, « Bouton flottant »).
    let button = view.main && session::floating_button_shown(app, s);
    banner || button || s.menu || s.keys || s.shortcuts || s.share_panel || s.lend_panel || (view.main && app.confirm.is_some()) || (view.main && s.show_stats) || (s.bar && view.bar) || capsule || (view.main && s.console_overlay(app.layout))
}

/// L'échelle des éléments d'une interface par rapport aux maquettes du Deck
/// et du bureau (1280 × 800) : 1 ; salon : 1,5.
pub fn unit(layout: Layout) -> f32 {
    if layout == Layout::Tv { 1.5 } else { 1.0 }
}

/// Capsule passagère en bas de l'écran.
pub fn toast(app: &App, cv: &mut Canvas, msg: &str, at: &Instant) {
    let u = unit(app.layout);
    let t = at.elapsed().as_secs_f32();
    let a = if t > 3.6 { ((4.0 - t) / 0.4).clamp(0.0, 1.0) } else { 1.0 };
    let y = cv.h - if app.layout.console() { 120.0 } else { 90.0 } * u;
    widgets::capsule(cv, y, 38.0 * u, Text::new(Font::Regular, 14.0 * u, FROST.alpha(a)), msg, widgets::Mark::Dot(SPECTRE), a);
}

/// Le fond de l'accueil sans image : la signature de l'ordinateur (deux
/// lueurs dont la teinte vient de l'empreinte de son Admin) et le symbole en
/// filigrane, comme sur Windows.
pub fn signature(cv: &mut Canvas, fingerprint: Option<&str>, offline: bool) {
    let (w, h) = (cv.w, cv.h);
    cv.rect(0.0, 0.0, w, h, INK_BG);
    let hue = hue(fingerprint);
    let a = if offline { 0.18 } else { 0.34 };
    let c1 = hsl(hue, 0.9, 0.62);
    let c2 = hsl((hue + 7.0) % 360.0, 0.7, 0.55);
    cv.glow(w * 0.78, h * 0.22, w * 0.7, h * 0.75, c1.alpha(a));
    cv.glow(w * 0.18, h * 0.78, w * 0.55, h * 0.65, c2.alpha(a * 0.42));
    let s = h * 0.95;
    cv.mark(w - s * 0.76, h - s * 0.7, s, Rgba::hex(0x141B23).alpha(0.55), Rgba::hex(0x141B23).alpha(0.55), None);
}

/// Le fondu d'encre qui tient le texte de l'accueil lisible sur l'image,
/// celui de l'app Mac (HomeView) : à gauche sous le texte, en bas sous les
/// ordinateurs, un voile en haut.
pub fn shade(cv: &mut Canvas) {
    let (w, h) = (cv.w, cv.h);
    let ink = |a: f32| INK.alpha(a);
    cv.gradient(0.0, 0.0, w, h, true, &[(0.0, ink(0.88)), (0.38, ink(0.55)), (0.66, ink(0.0))]);
    cv.gradient(0.0, 0.0, w, h, false, &[(0.48, ink(0.0)), (0.76, ink(0.82)), (1.0, ink(1.0))]);
    cv.gradient(0.0, 0.0, w, h * 0.14, false, &[(0.0, ink(0.55)), (1.0, ink(0.0))]);
}

/// Teinte tirée de l'empreinte d'Admin (comme `hue()` de l'app Windows).
pub fn hue(fp: Option<&str>) -> f32 {
    let Some(fp) = fp else { return 258.0 };
    let hex: String = fp.chars().filter(|c| c.is_ascii_hexdigit()).take(4).collect();
    let v = u32::from_str_radix(&hex, 16).unwrap_or(0);
    (v % 360) as f32
}

pub fn hsl(h: f32, s: f32, l: f32) -> Rgba {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    Rgba(((r + m) * 255.0) as u8, ((g + m) * 255.0) as u8, ((b + m) * 255.0) as u8, 255)
}

/// La barre de titre du bureau (décorations côté client, Wayland et X11) :
/// le logo signé, la version, réglages, réduire, agrandir, fermer.
pub fn title_bar(app: &App, cv: &mut Canvas, f: &mut Frame) -> f32 {
    let h = 40.0;
    if app.fullscreen && app.screen != Screen::Settings {
        return 0.0;
    }
    cv.rect(0.0, 0.0, cv.w, h, Rgba(5, 7, 10, 153));
    cv.rect(0.0, h - 1.0, cv.w, 1.0, LINE);
    let lw = cv.logo_link(16.0, 9.0, 22.0, 1.0);
    let mut x = cv.w - 10.0;
    let buttons = if app.is_os() {
        Vec::new()
    } else if app.fullscreen {
        vec![(Target::WinClose, icons::Icon::Close)]
    } else {
        vec![(Target::WinClose, icons::Icon::Close), (Target::WinMaximize, icons::Icon::Square), (Target::WinMinimize, icons::Icon::Minus)]
    };
    for (t, icon) in buttons {
        x -= 34.0;
        let r = Rect::new(x, 3.0, 34.0, 34.0);
        let (focused, hover) = f.state(t, r);
        if hover || focused {
            cv.rrect(r.x, r.y, r.w, r.h, 6.0, if t == Target::WinClose { BAD.alpha(0.8) } else { Rgba(227, 237, 240, 22) });
        }
        cv.icon(&icon, x + 9.0, 12.0, 16.0, 1.4, MUTED);
    }
    if app.screen == Screen::Settings {
        // Retour explicite pour les réglages de l'app comme ceux d'un ordinateur, y compris en plein écran.
        let mut cx = 16.0 + lw + 14.0;
        let back = Rect::new(cx, 3.0, 34.0, 34.0);
        let (focused, hover) = f.state(Target::Back, back);
        if hover || focused {
            cv.rrect(back.x, back.y, back.w, back.h, 6.0, Rgba(227, 237, 240, 22));
        }
        cv.icon(&icons::Icon::Back, back.x + 9.0, 12.0, 16.0, 1.4, MUTED);
        cx += 48.0;
        // Fil d'Ariane (maquette) : logo › ordinateur › Réglages.
        let sep = Text::new(Font::Regular, 14.0, GHOST);
        let crumb = Text::new(Font::Regular, 14.0, MUTED);
        if !app.settings_global
            && let Some(h) = app.selected()
        {
            cx += cv.text(cx, 25.0, sep, "›") + 14.0;
            cx += cv.text_fit(cx, 25.0, crumb, &h.name, 360.0) + 14.0;
        }
        cx += cv.text(cx, 25.0, sep, "›") + 14.0;
        cv.text(cx, 25.0, Text::new(Font::Regular, 14.0, FROST), if app.settings_global { crate::i18n::tr("Réglages de l'app", "App settings") } else { crate::i18n::tr("Réglages", "Settings") });
        return h;
    }
    // L'accueil en trois écrans : ni réglages ni version, « Passer » est sous la barre.
    if app.screen == Screen::Welcome {
        return h;
    }
    x -= 36.0;
    let r = Rect::new(x, 3.0, 34.0, 34.0);
    let (focused, hover) = f.state(Target::AppSettings, r);
    if hover || focused {
        cv.rrect(r.x, r.y, r.w, r.h, 6.0, Rgba(227, 237, 240, 22));
    }
    cv.icon(&icons::Icon::Gear, x + 8.0, 11.0, 18.0, 1.6, MUTED);
    // Version, ou la mise à jour publiée.
    let vw = match &app.update {
        crate::app::UpdateState::Available { version, .. } => {
            let s = format!("{} {version} {}", crate::i18n::tr("Version", "Version"), crate::i18n::tr("disponible", "available"));
            let st = Text::new(Font::Mono, 11.0, SPECTRE).align(Align::Right);
            let w = cv.text_width(st, &s);
            let r = Rect::new(x - 16.0 - w, 8.0, w + 8.0, 24.0);
            f.state(Target::UpdateNotice, r);
            cv.text(x - 12.0, 24.0, st, &s)
        }
        _ => {
            // Sur le Pi, l'architecture suit la version (« 0.6.0 · aarch64 »), comme sur la maquette.
            let v = if app.machine.pi.is_some() { format!("{} · {}", app.version, std::env::consts::ARCH) } else { app.version.to_string() };
            cv.text(x - 12.0, 24.0, Text::new(Font::Mono, 11.0, FAINT).align(Align::Right), &v)
        }
    };
    // Sans compte, « Connecter un compte » à gauche de la version (docs/link-ui.md, « Accueil et compte KyberNow »).
    welcome::account_button(app, cv, f, x - 12.0 - vw - 16.0, 6.0, 28.0, 13.0);
    h
}

/// La zone de la barre de titre qu'on peut saisir pour déplacer la fenêtre.
pub fn title_drag_area(app: &App, w: f32) -> Option<Rect> {
    (app.layout == Layout::Desktop && !app.fullscreen).then(|| Rect::new(0.0, 0.0, w - 200.0, 40.0))
}
