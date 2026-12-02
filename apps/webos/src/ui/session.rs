//! La session : l'écran de connexion (ses trois étapes), puis rien par-dessus
//! l'image (transparent : le plan vidéo du téléviseur se voit), sauf les
//! états en capsule (reconnexion, manette branchée…), les statistiques à la
//! demande et le menu (bouton Retour, L1 + R1 + Start + Select).

use super::canvas::{Align, Canvas, Font, Rgba, Text, H, W};
use super::icons::Icon;
use super::theme::*;
use super::widgets::{self};
use super::Frame;
use crate::app::{share_tile, shortcuts, App, MenuItem, Phase, Rect, SessionUi, ShareAvail, Target};
use crate::i18n::{decimal, english, tr};
use crate::model::Profile;

pub fn draw(app: &App, cv: &mut Canvas, f: &mut Frame) {
    cv.clear_transparent();
    let Some(s) = &app.session else { return };
    match &s.phase {
        Phase::Preparing | Phase::Connecting | Phase::StationRestarting | Phase::FirstImages => arrival(app, cv, f, s),
        Phase::Ended { error } => ended(app, cv, f, s, error.as_deref()),
        Phase::Ending => {
            cv.rect(0.0, 0.0, W, H, Rgba(5, 7, 10, 200));
            capsule(cv, H / 2.0 - 32.0, tr("Déconnexion…", "Disconnecting…"), true);
        }
        Phase::Streaming | Phase::Reconnecting { .. } => {
            // Une console : le blocage du contenu protégé, sur l'image.
            if s.ps.as_ref().is_some_and(|p| p.cant_display) && !s.menu {
                super::consoles::cant_display(cv);
            }
            if let Some(ps) = s.ps.as_ref().filter(|p| p.keyboard.is_some()) {
                super::consoles::keyboard(cv, f, ps);
            } else if s.shortcuts {
                // La liste des raccourcis, plein écran par-dessus le menu (Retour y revient).
                super::shortcuts::overlay(app, cv, f);
            } else if s.menu {
                menu(app, cv, f, s);
            } else if s.lend_panel {
                super::lend::draw(app, cv, f, s);
            } else if s.watch_panel {
                super::quality::draw_screens(cv, f, s);
            } else if s.share_panel {
                // Un invité n'a pas de panneau d'hôte : le sien est la « Qualité de l'image ».
                if s.guest.is_some() {
                    super::quality::draw(cv, f, s);
                } else {
                    super::share::draw(app, cv, f, s);
                }
            } else if s.show_stats && s.ps.is_some() {
                super::consoles::stats(cv, s, 40.0);
            } else if s.show_stats {
                stats_pill(cv, s, 40.0);
                path_row(cv, s, 116.0);
            }
            // Profil Auto, réseau autre que celui du test : le bandeau discret du début (8 s ou la croix).
            if app.auto_banner_visible() {
                auto_banner(cv, f, s);
            }
            let mut low = false;
            if let Phase::Reconnecting { attempt, max } = s.phase {
                let msg = format!("{} ({attempt}/{max})", tr("Reconnexion", "Reconnecting"));
                capsule(cv, H - 140.0, &msg, true);
                low = true;
            } else if let Some((n, at)) = &s.notice
                && at.elapsed().as_secs_f32() < 4.0
                && !s.menu
            {
                // Les manettes indisponibles : avec l'icône de manette.
                if n == crate::app::pads_unavailable_notice() {
                    capsule_icon(cv, H - 140.0, n, Icon::Gamepad);
                } else {
                    capsule(cv, H - 140.0, n, false);
                }
                low = true;
            }
            // L'avis des raccourcis, en bas de l'image (au-dessus d'une capsule déjà là), sans menu ni panneau ouvert.
            if s.reminder_visible() && !s.menu && !s.share_panel && !s.lend_panel && !s.watch_panel && !s.shortcuts {
                reminder(cv, s, if low { H - 224.0 } else { H - 140.0 });
            }
        }
    }
}

/// Le bandeau « Autre réseau que celui du test » (docs/link-ui.md, « En session ») : en haut, discret, qui
/// s'efface à la fin de ses 8 s. « Refaire le test » (touche verte, ou le pointeur de la Magic Remote) ouvre le panneau
/// du test à la fin de la session : pendant elle, le décodeur du téléviseur montre l'image. La croix le ferme.
fn auto_banner(cv: &mut Canvas, f: &mut Frame, s: &SessionUi) {
    let t = s.auto_banner.map(|t| t.elapsed().as_secs_f32()).unwrap_or(0.0);
    let a = if t > crate::autotest::BANNER_SECONDS - 0.4 { ((crate::autotest::BANNER_SECONDS - t) / 0.4).clamp(0.0, 1.0) } else { 1.0 };
    let title = Text::new(Font::Semibold, 24.0, FROST.alpha(a));
    let text = Text::new(Font::Regular, 21.0, FROST_2.alpha(a));
    let again = crate::autotest::again();
    let button = Text::new(Font::Semibold, 21.0, FROST.alpha(a));
    let bw = cv.text_width(button, again) + 42.0 + 40.0;
    let tw = cv.text_width(title, crate::autotest::other_network()).max(cv.text_width(text, crate::autotest::other_network_text()));
    let (h, pad) = (104.0, 32.0);
    let w = pad + 40.0 + 18.0 + tw + 36.0 + bw + 18.0 + 52.0 + pad;
    let (x, y) = ((W - w) / 2.0, 40.0);
    cv.rrect(x, y, w, h, 24.0, Rgba(14, 19, 28, (235.0 * a) as u8));
    cv.rrect_stroke(x, y, w, h, 24.0, 1.5, SPECTRE.alpha(0.5 * a));
    cv.icon(&Icon::Wifi, x + pad, y + 32.0, 40.0, 1.7, SPECTRE.alpha(a));
    let tx = x + pad + 40.0 + 18.0;
    cv.text(tx, y + 44.0, title, crate::autotest::other_network());
    cv.text(tx, y + 78.0, text, crate::autotest::other_network_text());
    // « Refaire le test », avec la touche verte de la télécommande devant.
    let (bx, by, bh) = (tx + tw + 36.0, y + 24.0, 56.0);
    let focused = f.hit(Target::AutoBannerAgain, Rect::new(bx, by, bw, bh));
    if focused {
        cv.rrect(bx, by, bw, bh, 28.0, CORE.alpha(a));
    } else {
        cv.rrect(bx, by, bw, bh, 28.0, Rgba(227, 237, 240, (20.0 * a) as u8));
        cv.rrect_stroke(bx, by, bw, bh, 28.0, 1.0, BORDER.alpha(a));
    }
    cv.circle(bx + 30.0, by + bh / 2.0, 10.0, Rgba::hex(0x4CD68A).alpha(a));
    cv.text(bx + 52.0, by + 36.0, if focused { button.color(INK.alpha(a)) } else { button }, again);
    // La croix.
    let (cx, cy) = (bx + bw + 18.0, by);
    let focused = f.hit(Target::AutoBannerClose, Rect::new(cx, cy, 52.0, bh));
    if focused {
        cv.rrect(cx, cy, 52.0, bh, 26.0, CORE.alpha(a));
    }
    cv.icon(&Icon::Close, cx + 12.0, cy + 14.0, 28.0, 1.8, if focused { INK.alpha(a) } else { FROST_2.alpha(a) });
}

/// Capsule d'état, centrée.
fn capsule(cv: &mut Canvas, y: f32, msg: &str, lit: bool) {
    let style = Text::new(Font::Regular, 24.0, FROST);
    let w = cv.text_width(style, msg) + if lit { 104.0 } else { 72.0 };
    let x = (W - w) / 2.0;
    cv.rrect(x, y, w, 64.0, 32.0, Rgba(14, 19, 28, 235));
    cv.rrect_stroke(x, y, w, 64.0, 32.0, 1.5, SPECTRE.alpha(if lit { 0.7 } else { 0.35 }));
    let mut tx = x + 36.0;
    if lit {
        cv.circle(x + 44.0, y + 32.0, 14.0, HALO.alpha(0.35));
        cv.circle(x + 44.0, y + 32.0, 6.0, SPECTRE);
        tx += 32.0;
    }
    cv.text(tx, y + 41.0, style, msg);
}

/// L'avis bref des raccourcis (docs/link-ui.md, « Avis à chaque session ») : la capsule des avis, son icône (manette,
/// télécommande), centrée en bas ; elle s'efface dans sa dernière demi-seconde.
fn reminder(cv: &mut Canvas, s: &SessionUi, y: f32) {
    let Some((r, at)) = &s.reminder else { return };
    let a = ((kybernow_ui::shortcuts::REMINDER_SECONDS - at.elapsed().as_secs_f32()) / 0.5).clamp(0.0, 1.0);
    let icon = match r.icon {
        kybernow_ui::shortcuts::Icon::Keyboard => Icon::Keyboard,
        kybernow_ui::shortcuts::Icon::Gamepad => Icon::Gamepad,
        kybernow_ui::shortcuts::Icon::Remote => Icon::Remote,
    };
    let style = Text::new(Font::Regular, 24.0, FROST.alpha(a));
    let w = (cv.text_width(style, &r.text) + 112.0).min(W - 64.0);
    let x = (W - w) / 2.0;
    cv.rrect(x, y, w, 64.0, 32.0, Rgba(14, 19, 28, (235.0 * a) as u8));
    cv.rrect_stroke(x, y, w, 64.0, 32.0, 1.5, SPECTRE.alpha(0.35 * a));
    cv.icon(&icon, x + 32.0, y + 17.0, 30.0, 1.6, SPECTRE.alpha(a));
    cv.text(x + 76.0, y + 41.0, style, &r.text);
}

/// La même capsule, avec une icône devant le texte.
fn capsule_icon(cv: &mut Canvas, y: f32, msg: &str, icon: Icon) {
    let style = Text::new(Font::Regular, 24.0, FROST);
    let w = cv.text_width(style, msg) + 112.0;
    let x = (W - w) / 2.0;
    cv.rrect(x, y, w, 64.0, 32.0, Rgba(14, 19, 28, 235));
    cv.rrect_stroke(x, y, w, 64.0, 32.0, 1.5, SPECTRE.alpha(0.35));
    cv.icon(&icon, x + 32.0, y + 17.0, 30.0, 1.6, SPECTRE);
    cv.text(x + 76.0, y + 41.0, style, msg);
}

/// La connexion (docs/link-ui.md) : le nom, les trois étapes et Annuler,
/// rien d'autre ; puis l'image seule. Pendant le dernier recours (la Station
/// redémarre), « La Station redémarre… » à la place des étapes.
fn arrival(app: &App, cv: &mut Canvas, f: &mut Frame, s: &SessionUi) {
    cv.clear(INK);
    if let Some(img) = app.images.get(&s.host) {
        cv.image_cover(img, 0.0, 0.0, W, H, 0.55);
        cv.rect(0.0, 0.0, W, H, Rgba(5, 7, 10, 150));
    }
    // La couture à 45° qui s'allume.
    let t = s.started.elapsed().as_secs_f32();
    let glow = 0.4 + 0.3 * (t * 2.2).sin().abs();
    for i in 0..6 {
        cv.line(560.0 - i as f32, 1080.0, 1640.0 - i as f32, 0.0, 14.0 - i as f32 * 2.0, HALO.alpha(glow * 0.12));
    }
    cv.line(560.0, 1080.0, 1640.0, 0.0, 3.0, SPECTRE.alpha(glow + 0.2));

    let mut current: usize = match s.phase {
        Phase::Preparing => 0,
        Phase::Connecting => 1,
        _ => 2,
    };
    let mut steps = vec![
        // Un emprunt : la Station a déjà mis l'ordinateur en mode console.
        if s.borrow.is_some() { tr("Préparation de l'ordinateur", "Preparing the computer") } else { tr("Préparation de l'écran", "Preparing the display") },
        tr("Connexion", "Connecting"),
        tr("Premières images", "First frames"),
    ];
    // Une console : le même écran, ses étapes à elle (docs/link-ui.md, « Consoles PlayStation ») : le réveil si elle
    // était en veille (hors de chez soi : la Station jointe d'abord), la connexion, les premières images.
    if let Some(ps) = &s.ps {
        steps = vec![tr("Connexion à la console", "Connecting to the console"), tr("Premières images", "First frames")];
        if ps.waking {
            steps.insert(0, tr("Réveil de la console", "Waking the console"));
        } else {
            current = current.saturating_sub(1);
        }
    }
    let (w, h) = (900.0, 400.0);
    let (x, y) = ((W - w) / 2.0, (H - h) / 2.0);
    cv.rrect(x, y, w, h, 28.0, Rgba(14, 19, 28, 240));
    cv.rrect_stroke(x, y, w, h, 28.0, 1.5, SPECTRE.alpha(0.6));
    cv.text_fit(x + 60.0, y + 112.0, Text::new(Font::Display, 58.0, FROST).tracking(-1.5), &s.name, w - 120.0);
    if s.phase == Phase::StationRestarting {
        let (cx, cy) = (x + 76.0, y + 172.0);
        cv.circle(cx, cy, 14.0, HALO.alpha(0.2 + glow * 0.3));
        cv.circle(cx, cy, 6.0, SPECTRE);
        cv.text(cx + 30.0, cy + 9.0, Text::new(Font::Regular, 25.0, FROST), tr("La Station redémarre…", "The Station is restarting…"));
    } else {
        // Faites, en cours (avec « … »), à venir.
        for (i, label) in steps.iter().enumerate() {
            let (cx, cy) = (x + 76.0, y + 172.0 + i as f32 * 48.0);
            let style = Text::new(Font::Regular, 25.0, if i > current { FROST_4 } else { FROST });
            if i < current {
                cv.icon(&Icon::Check, cx - 14.0, cy - 14.0, 28.0, 2.2, SPECTRE);
                cv.text(cx + 30.0, cy + 9.0, style.color(FROST_2), label);
            } else if i == current {
                cv.circle(cx, cy, 14.0, HALO.alpha(0.2 + glow * 0.3));
                cv.circle(cx, cy, 6.0, SPECTRE);
                cv.text(cx + 30.0, cy + 9.0, style, &format!("{label}…"));
            } else {
                cv.circle_stroke(cx, cy, 6.0, 1.5, FROST_4);
                cv.text(cx + 30.0, cy + 9.0, style, label);
            }
        }
    }
    let bw = 220.0;
    let r = Rect::new(x + w - bw - 40.0, y + h - 84.0, bw, 56.0);
    let focused = f.hit(Target::CancelConnect, r);
    if focused {
        cv.rrect(r.x, r.y, r.w, r.h, 14.0, CORE);
    } else {
        cv.rrect_stroke(r.x, r.y, r.w, r.h, 14.0, 1.5, BORDER);
    }
    cv.text(r.x + r.w / 2.0, r.y + 37.0, Text::new(Font::Semibold, 22.0, if focused { INK } else { FROST }).align(Align::Center), tr("Annuler", "Cancel"));
}

fn ended(app: &App, cv: &mut Canvas, f: &mut Frame, s: &SessionUi, error: Option<&str>) {
    cv.clear(INK);
    // Une session d'emprunt : la fin dite par le prêt et « Fermer » ; sans le prêt (réseau perdu), « Vous pouvez
    // revenir pendant 15 min. », « Revenir » et « Fermer ».
    if let Some(b) = &s.borrow {
        let _ = app;
        let (w, h) = (1000.0, if b.ended_by_lend { 300.0 } else { 340.0 });
        let (x, y) = ((W - w) / 2.0, (H - h) / 2.0);
        cv.rrect(x, y, w, h, 28.0, PANEL_SOLID);
        cv.rrect_stroke(x, y, w, h, 28.0, 1.0, if b.ended_by_lend { BORDER } else { DANGER_LINE });
        cv.text(x + 60.0, y + 80.0, Text::new(Font::Mono, 16.0, FROST_3).tracking(3.0), "KYBERNOW SHARE");
        cv.text_fit(x + 60.0, y + 140.0, Text::new(Font::Title, 40.0, FROST), &s.name, w - 120.0);
        let mut yy = y + 188.0;
        if let Some(e) = error.filter(|e| !e.is_empty()) {
            yy += cv.paragraph(x + 60.0, yy, Text::new(Font::Regular, 21.0, FROST_2), e, w - 120.0, 30.0);
        }
        if b.ended_by_lend {
            widgets::secondary(cv, f, Target::Back, x + w - 220.0, y + h - 96.0, tr("Fermer", "Close"), 22.0);
        } else {
            cv.text_fit(x + 60.0, yy + 6.0, Text::new(Font::Regular, 21.0, FROST), tr("Vous pouvez revenir pendant 15 min.", "You can come back for 15 min."), w - 120.0);
            let bw = widgets::primary(cv, f, Target::ComeBack, x + 60.0, y + h - 110.0, tr("Revenir", "Come back"));
            widgets::secondary(cv, f, Target::Back, x + 60.0 + bw + 28.0, y + h - 100.0, tr("Fermer", "Close"), 22.0);
        }
        return;
    }
    let (w, h) = (1000.0, 300.0);
    let (x, y) = ((W - w) / 2.0, (H - h) / 2.0);
    cv.rrect(x, y, w, h, 28.0, PANEL_SOLID);
    cv.rrect_stroke(x, y, w, h, 28.0, 1.0, BORDER);
    cv.text(x + 60.0, y + 80.0, Text::new(Font::Mono, 16.0, FROST_3).tracking(3.0), &s.name.to_uppercase());
    let title = match (error.is_some(), s.streamed) {
        (true, false) => tr("La connexion a échoué", "The connection failed"),
        (true, true) => tr("La session s'est arrêtée", "The session stopped"),
        _ => tr("Session terminée", "Session ended"),
    };
    cv.text(x + 60.0, y + 140.0, Text::new(Font::Title, 40.0, FROST), title);
    if let Some(e) = error {
        cv.paragraph(x + 60.0, y + 188.0, Text::new(Font::Regular, 21.0, FROST_2), e, w - 120.0, 30.0);
    }
    widgets::secondary(cv, f, Target::Back, x + w - 260.0, y + h - 96.0, tr("Retour à l'accueil", "Back to home"), 22.0);
}

/// Santé du flux : latence, images par seconde, débit, mode, pertes.
fn stats_pill(cv: &mut Canvas, s: &SessionUi, y: f32) {
    let Some(st) = &s.stats else {
        capsule(cv, y, tr("Mesures…", "Measuring…"), true);
        return;
    };
    let lat = st.latency_ms.map(|v| format!("{} ms", decimal(v, 1))).unwrap_or_else(|| "— ms".into());
    let lost = if st.lost == 0 { tr("0 perte", "0 loss").to_string() } else { format!("{} {}", st.lost, tr("pertes", "losses")) };
    // « Chemin » : Direct, Par le relais, Par le relais (TCP) ; par le relais, l'aller-retour mesuré s'y ajoute.
    let ms = s.route.and_then(|r| r.total_ms()).filter(|_| s.via_relay()).map(|v| format!(" · {} ms", decimal(v, 0))).unwrap_or_default();
    let path = format!("{}{} {}{ms}", tr("Chemin", "Path"), if english() { ":" } else { " :" }, s.path().label());
    let format = if st.hdr { format!("{} · {} · HDR", st.mode, st.codec) } else { format!("{} · {}", st.mode, st.codec) };
    let parts = [lat, format!("{} {}", st.fps.round(), tr("i/s", "fps")), format!("{} Mbit/s", st.mbps.round()), format, lost, path];
    let style = Text::new(Font::Mono, 19.0, FROST);
    let gap = 36.0;
    let widths: Vec<f32> = parts.iter().map(|p| cv.text_width(style, p)).collect();
    let total = widths.iter().sum::<f32>() + gap * (parts.len() as f32 - 1.0) + 72.0 + 20.0;
    let x = (W - total) / 2.0;
    cv.rrect(x, y, total, 60.0, 30.0, Rgba(14, 19, 28, 235));
    cv.rrect_stroke(x, y, total, 60.0, 30.0, 1.0, SPECTRE.alpha(0.5));
    cv.circle(x + 40.0, y + 30.0, 5.0, SPECTRE);
    let mut xx = x + 56.0;
    for (i, p) in parts.iter().enumerate() {
        cv.text(xx, y + 38.0, if i >= 3 { style.color(FROST_2) } else { style }, p);
        xx += widths[i] + gap;
    }
}

/// Le trajet d'une image (docs/link-ui.md, « Statistiques ») : les six étapes en une rangée lisible de loin,
/// regroupées par lieu, avec le total de chaque lieu ; « — » sans mesure.
fn path_row(cv: &mut Canvas, s: &SessionUi, y: f32) {
    let Some(st) = &s.stats else { return };
    let p = st.path;
    let value = |v: Option<f64>| v.map(|v| decimal(v, 1)).unwrap_or_else(|| "—".into());
    // Le total d'un lieu : seulement si toutes ses étapes sont mesurées.
    let total = |i: std::ops::Range<usize>| p[i].iter().copied().sum::<Option<f64>>().map(|v| format!("{} ms", decimal(v, 1))).unwrap_or_else(|| "—".into());
    let step = |name: &str, i: usize| format!("{name} {}", value(p[i]));
    let groups = [
        (tr("Sur l'ordinateur", "On the computer").to_uppercase(), total(0..3), [step(tr("Capture", "Capture"), 0), step(tr("Encodage", "Encoding"), 1), step(tr("Envoi", "Sending"), 2)].join("  ·  ")),
        (tr("Réseau", "Network").to_uppercase(), total(3..4), String::new()),
        (tr("Sur ce téléviseur", "On this TV").to_uppercase(), total(4..6), [step(tr("Décodage", "Decoding"), 4), step(tr("Affichage", "Display"), 5)].join("  ·  ")),
    ];
    let label = Text::new(Font::Mono, 15.0, FROST_3).tracking(2.5);
    let big = Text::new(Font::Semibold, 34.0, FROST);
    let small = Text::new(Font::Regular, 21.0, FROST_2);
    let pad = 44.0;
    let widths: Vec<f32> = groups
        .iter()
        .map(|(l, t, st)| cv.text_width(label, l).max(cv.text_width(big, t)).max(cv.text_width(small, st)))
        .collect();
    let total_w = widths.iter().sum::<f32>() + pad * 2.0 * groups.len() as f32;
    let (h, mut x) = (128.0, (W - total_w) / 2.0);
    cv.rrect(x, y, total_w, h, 24.0, Rgba(14, 19, 28, 235));
    cv.rrect_stroke(x, y, total_w, h, 24.0, 1.0, SPECTRE.alpha(0.5));
    for (i, (l, t, st)) in groups.iter().enumerate() {
        if i > 0 {
            cv.line(x, y + 22.0, x, y + h - 22.0, 1.0, BORDER);
        }
        let tx = x + pad;
        cv.text(tx, y + 34.0, label, l);
        cv.text(tx, y + 78.0, big, t);
        cv.text(tx, y + 110.0, small, st);
        x += widths[i] + pad * 2.0;
    }
}

/// La place des tuiles du menu : cinq par rangée, sur deux rangées d'ordinaire. Plus il y en a, plus elles se serrent ;
/// à quatre rangées (tout à la fois : partage, prêt, enregistrement, relais, HDR), les mesures et le nom remontent
/// aussi, pour que le conseil du mode jeu et l'aide du bas gardent leur place.
struct MenuLayout {
    /// Le haut des mesures, la ligne du nom, le haut des tuiles, leur hauteur et l'écart entre elles.
    stats: f32,
    head: f32,
    top: f32,
    tile_h: f32,
    gap: f32,
    /// Le haut du conseil du mode jeu.
    tip: f32,
}

const MENU_COLS: usize = 5;

impl MenuLayout {
    fn new(tiles: usize) -> Self {
        match tiles.div_ceil(MENU_COLS) {
            0..=2 => Self { stats: 70.0, head: 200.0, top: 270.0, tile_h: 190.0, gap: 26.0, tip: 760.0 },
            3 => Self { stats: 70.0, head: 200.0, top: 250.0, tile_h: 168.0, gap: 26.0, tip: 820.0 },
            _ => Self { stats: 40.0, head: 148.0, top: 178.0, tile_h: 152.0, gap: 18.0, tip: 854.0 },
        }
    }

    fn rect(&self, i: usize) -> Rect {
        let (x0, gap) = (180.0, 26.0);
        let w = (W - 2.0 * x0 - gap * (MENU_COLS as f32 - 1.0)) / MENU_COLS as f32;
        let (c, r) = (i % MENU_COLS, i / MENU_COLS);
        Rect::new(x0 + c as f32 * (w + gap), self.top + r as f32 * (self.tile_h + self.gap), w, self.tile_h)
    }
}

/// Le sous-titre de la tuile « Raccourcis » : les titres de ses premières rubriques (« Manette, Télécommande »), du
/// catalogue du cœur ; une partie PlayStation, la sienne.
fn shortcuts_sub(app: &App, s: &SessionUi) -> String {
    let sheet = kybernow_ui::shortcuts::sheet(&app.shortcuts_context(Some(s)));
    sheet.sections.iter().take(2).map(|x| x.title.as_str()).collect::<Vec<_>>().join(", ")
}

/// Le sous-titre de la tuile « Par le relais » : l'aller-retour mesuré, « 20 ms », sinon « Hors de chez vous ».
fn route_sub(s: &SessionUi) -> String {
    match s.route.and_then(|r| r.total_ms()) {
        Some(ms) => format!("{} ms", decimal(ms, 0)),
        None => tr("Hors de chez vous", "Away from home").into(),
    }
}

/// Les mesures, et dessous l'ordinateur et son profil ; pour un invité, son rôle (il n'a pas de profil).
fn menu_head(cv: &mut Canvas, s: &SessionUi, l: &MenuLayout) {
    let head_y = if s.ps.is_some() {
        // Les mesures d'une console tiennent sur trois lignes, quatre par le relais : le nom reste dessous.
        (30.0 + super::consoles::stats(cv, s, 30.0) + 32.0).max(l.head)
    } else {
        stats_pill(cv, s, l.stats);
        l.head
    };
    let head = match (&s.guest, &s.borrow) {
        (Some(g), _) => format!("{} · {}", s.name.to_uppercase(), g.role.label().to_uppercase()),
        // Un emprunt : « Prêté par {hôte} · Encore 1 h 20 ».
        (None, Some(b)) => format!("{} · {}", b.lent_by().to_uppercase(), b.time_left(crate::model::now_secs()).to_uppercase()),
        (None, None) if s.ps.is_some() => s.name.to_uppercase(),
        (None, None) => format!("{} · {} {}", s.name.to_uppercase(), tr("PROFIL", "PROFILE"), super::home::profile_label(s.profile).to_uppercase()),
    };
    cv.text(W / 2.0, head_y, Text::new(Font::Mono, 16.0, FROST_3).tracking(3.0).align(Align::Center), &head);
}

fn menu(app: &App, cv: &mut Canvas, f: &mut Frame, s: &SessionUi) {
    cv.rect(0.0, 0.0, W, H, Rgba(2, 3, 4, 175));
    if s.keys {
        menu_head(cv, s, &MenuLayout::new(0));
        keys(cv, f, app.session_mac());
        return;
    }

    // Une console : la même barre, avec ce qui a du sens pour elle.
    if let Some(ps) = &s.ps {
        console_menu(app, cv, f, s, ps);
        return;
    }

    // Les tuiles de l'hôte ; un invité n'a ni profil, ni réglages de l'ordinateur, ni « Partager », et la
    // Magic Remote en souris, les touches et la manette en souris seulement avec le clavier et la souris
    // donnés, la tuile des manettes seulement avec les manettes (KyberNow Share).
    // Un emprunt est un visiteur aussi : ni profil, ni réglages, ni « Partager », ni « Prêter l'ordinateur… ».
    let guest = s.visitor();
    let kbm = s.keyboard_mouse();
    let pads = s.role().is_none_or(|r| r.pads());
    let mut tiles: Vec<(MenuItem, Icon, String, Option<String>, bool, bool)> = vec![(MenuItem::Resume, Icon::Play, tr("Reprendre", "Resume").into(), None, false, false)];
    if !guest {
        for p in Profile::ALL.iter().copied().filter(|p| *p != s.profile) {
            let sub = match p {
                Profile::Jeu => tr("faible latence", "low latency"),
                Profile::Bureau => tr("texte net", "sharp text"),
                Profile::Max => tr("tout au plus haut", "everything highest"),
                Profile::Auto => app.auto_tile_sub(&s.host),
            };
            let icon = if p == Profile::Auto { Icon::Sparkles } else { Icon::Monitor };
            tiles.push((MenuItem::Profile(p), icon, format!("{} {}", tr("Profil", "Profile"), super::home::profile_label(p)), Some(sub.into()), false, false));
        }
    }
    // « HDR », cochable, près du profil (écran HDR ; hôte et emprunt) : la changer relance l'image.
    if let Some(u) = s.hdr {
        tiles.push((MenuItem::Hdr, Icon::Image, "HDR".into(), None, false, u.lit()));
    }
    if kbm {
        tiles.push((MenuItem::RemoteMouse, Icon::Pointer, "Magic Remote".into(), Some(tr("en souris · OK = clic", "as mouse · OK = click").into()), false, s.remote_mouse));
        tiles.push((MenuItem::PadMouse, Icon::Gamepad, tr("Manette en souris", "Controller as mouse").into(), Some(tr("stick gauche", "left stick").into()), false, s.pad_mouse));
        // Face à une Station Mac, les touches du Mac (docs/link-ui.md, « Face à une Station Mac »).
        let keys_sub = if app.session_mac() { tr("⌥ ⌘ Échap…", "⌥ ⌘ Esc…") } else { tr("Ctrl+Alt+Suppr…", "Ctrl+Alt+Del…") };
        tiles.push((MenuItem::Keys, Icon::Keys, tr("Touches", "Keys").into(), Some(keys_sub.into()), false, false));
    }
    // « Raccourcis », après « Touches » (pour tous, invité compris) : ses rubriques en sous-titre.
    tiles.push((MenuItem::Shortcuts, Icon::Help, app.shortcuts_texts(Some(s)).entry, Some(shortcuts_sub(app, s)), false, false));
    tiles.push((MenuItem::Stats, Icon::Chart, tr("Statistiques", "Statistics").into(), Some(tr("en haut de l'image", "over the picture").into()), false, s.show_stats));
    if pads {
        tiles.push((MenuItem::Gamepads, Icon::Gamepad, tr("Manettes", "Controllers").into(), Some(format!("{} {}", app.pads.len(), tr("branchée(s)", "connected"))), false, false));
    }
    if let Some(b) = &s.borrow {
        if s.via_relay() {
            tiles.push((MenuItem::Route, Icon::Wifi, s.path().label().into(), Some(route_sub(s)), false, false));
        }
        // « Se déconnecter » : la session se ferme sans rendre l'ordinateur, on peut revenir pendant 15 min.
        tiles.push((MenuItem::Disconnect, Icon::Logout, tr("Se déconnecter", "Disconnect").into(), None, false, false));
        // « Rendre l'ordinateur » : sa confirmation ; le sous-titre dit le temps qui reste.
        tiles.push((MenuItem::GiveBack, Icon::Logout, tr("Rendre l'ordinateur", "Give back the computer").into(), Some(b.time_left(crate::model::now_secs())), true, false));
    } else if let Some(g) = &s.guest {
        // « Qualité de l'image » : la tuile montre la qualité reçue (le choix tant que Kyber ne la donne pas) et ouvre les cinq choix.
        tiles.push((MenuItem::Quality, Icon::Monitor, tr("Qualité de l'image", "Picture quality").into(), Some(g.shown().into()), false, false));
        // Qui regarde un ordinateur à plusieurs écrans : « Écran », qui montre l'écran regardé (comme les autres choix).
        if s.watch_menu()
            && let Some(w) = &g.watch
        {
            tiles.push((MenuItem::Screen, Icon::Monitor, crate::app::watch_screen_word().into(), Some(w.shown()), false, false));
        }
        // Par le relais : le chemin, en tuile (rien à choisir).
        if s.via_relay() {
            tiles.push((MenuItem::Route, Icon::Wifi, s.path().label().into(), Some(route_sub(s)), false, false));
        }
        // L'hôte enregistre : la tuile « Enregistrement », inactive (« {nom} enregistre la session. »).
        if let Some(r) = s.recording.as_ref().filter(|r| r.active) {
            let (title, sub) = r.tile();
            tiles.push((MenuItem::Record, Icon::Record, title, Some(sub), true, false));
        }
        tiles.push((MenuItem::Disconnect, Icon::Logout, s.leave_label().into(), Some(s.name.clone()), true, false));
    } else {
        // « Partager » : son sous-titre dit « 2 invités », le code ou « Code et QR code » (`share_tile`). Impossible,
        // elle est estompée mais se choisit : elle ouvre le panneau réduit à la raison.
        let (sub, on) = share_tile(s.share.as_ref());
        tiles.push((MenuItem::Share, Icon::Share, tr("Partager", "Share").into(), Some(sub), false, on));
        // « Prêter l'ordinateur… » : le code en cours, une demande, sinon « Code et QR code ».
        let (sub, on) = super::lend::tile(s);
        tiles.push((MenuItem::Lend, Icon::Lend, tr("Prêter l'ordinateur…", "Lend the computer…").into(), Some(sub), false, on));
        // « Enregistrer » / « Sur l'ordinateur » ; pendant : « Arrêter l'enregistrement » / « 02:14 », en rouge.
        if let Some(r) = &s.recording {
            let (title, sub) = r.tile();
            tiles.push((MenuItem::Record, Icon::Record, title, Some(sub), r.active, false));
        }
        if s.via_relay() {
            tiles.push((MenuItem::Route, Icon::Wifi, s.path().label().into(), Some(route_sub(s)), false, false));
        }
        tiles.push((MenuItem::Settings, Icon::Gear, tr("Réglages", "Settings").into(), Some(tr("prochaine session", "next session").into()), false, false));
        tiles.push((MenuItem::Disconnect, Icon::Logout, tr("Se déconnecter", "Disconnect").into(), None, true, false));
    }

    let layout = MenuLayout::new(tiles.len());
    menu_head(cv, s, &layout);
    let share_blocked = !guest && s.share.is_none() && app.share_avail().is_some_and(|a| a != ShareAvail::Available);
    let lend_blocked = !guest && app.lend_avail().is_some_and(|a| a != crate::app::LendAvail::Available);
    for (i, (item, icon, title, sub, danger, on)) in tiles.iter().enumerate() {
        let rect = layout.rect(i);
        let hdr_blocked = s.hdr.is_some_and(|u| !u.available());
        let rec_blocked = s.recording.as_ref().is_some_and(|r| r.guest || r.blocked());
        let dim = (*item == MenuItem::Share && share_blocked) || (*item == MenuItem::Lend && lend_blocked) || (*item == MenuItem::Hdr && hdr_blocked) || (*item == MenuItem::Record && rec_blocked);
        widgets::tile(cv, f, Target::Menu(*item), rect, *icon, title, sub.as_deref(), *danger, *on, dim);
    }

    if s.game_hint {
        let (x, y, w, h) = (180.0, layout.tip, W - 360.0, 96.0);
        cv.rrect(x, y, w, h, 18.0, Rgba(14, 19, 28, 230));
        cv.rrect_stroke(x, y, w, h, 18.0, 1.0, BORDER);
        cv.icon(&Icon::Info, x + 30.0, y + 31.0, 34.0, 1.6, SPECTRE);
        let msg = tr(
            "Pour la latence la plus basse : bouton Réglages de la Magic Remote › Image › Mode › Optimiseur de jeu. L'app ne peut pas le changer elle-même.",
            "For the lowest latency: Magic Remote Settings button › Picture › Mode › Game Optimizer. The app cannot change it itself.",
        );
        cv.paragraph(x + 84.0, y + 40.0, Text::new(Font::Regular, 20.0, FROST), msg, w - 400.0, 28.0);
        let label = tr("Ne plus le dire", "Don't remind me");
        let lw = cv.text_width(Text::new(Font::Semibold, 20.0, FROST), label) + 40.0;
        widgets::secondary(cv, f, Target::HintDismiss, x + w - lw - 30.0, y + 22.0, label, 20.0);
    }

    // Sans les manettes, un invité n'envoie aucune touche de manette : pas de combinaison (Start, Select ou B ouvrent le menu).
    let hint = if pads {
        tr("Menu : bouton Retour de la Magic Remote, ou L1 + R1 + Start + Select · pendant le menu, l'ordinateur ne reçoit rien", "Menu: Magic Remote Back, or L1 + R1 + Start + Select · while the menu is open, the computer receives nothing")
    } else {
        tr("Menu : bouton Retour de la Magic Remote, ou Start, Select ou B d'une manette", "Menu: Magic Remote Back, or Start, Select or B on a controller")
    };
    cv.text(W / 2.0, H - 70.0, Text::new(Font::Regular, 19.0, FROST_3).align(Align::Center), hint);
}

/// La barre d'une partie sur une console (docs/link-ui.md, « Barre de la partie ») : Reprendre, Statistiques, le son,
/// les manettes, « Par le relais », « Réglages de {nom} », la mise en veille de la console, « Se déconnecter ». Ni
/// profil, ni écrans, ni partage ; pas de souris sur un téléviseur.
fn console_menu(app: &App, cv: &mut Canvas, f: &mut Frame, s: &SessionUi, ps: &crate::ps::PsSessionUi) {
    let mut tiles: Vec<(MenuItem, Icon, String, Option<String>, bool, bool)> = vec![(MenuItem::Resume, Icon::Play, tr("Reprendre", "Resume").into(), None, false, false)];
    tiles.push((MenuItem::Stats, Icon::Chart, tr("Statistiques", "Statistics").into(), Some(tr("en haut de l'image", "over the picture").into()), false, s.show_stats));
    // « Raccourcis » : la liste de la partie (docs/link-ui.md, « Raccourcis », barre de la partie PlayStation).
    tiles.push((MenuItem::Shortcuts, Icon::Help, app.shortcuts_texts(Some(s)).entry, Some(shortcuts_sub(app, s)), false, false));
    let mute = if ps.muted { tr("Rétablir le son", "Unmute") } else { tr("Couper le son", "Mute") };
    tiles.push((MenuItem::Mute, Icon::Speaker, mute.into(), None, false, ps.muted));
    tiles.push((MenuItem::Gamepads, Icon::Gamepad, tr("Manettes", "Controllers").into(), Some(format!("{} {}", app.pads.len(), tr("branchée(s)", "connected"))), false, false));
    if s.via_relay() {
        tiles.push((MenuItem::Route, Icon::Wifi, s.path().label().into(), Some(route_sub(s)), false, false));
    }
    // « Réglages de {nom} » et « Mettre la console en veille » : le libellé entier en sous-titre (la tuile est étroite).
    tiles.push((MenuItem::Settings, Icon::Gear, tr("Réglages", "Settings").into(), Some(crate::ps::settings_for(&s.name)), false, false));
    tiles.push((MenuItem::ConsoleSleep, Icon::Power, tr("Veille", "Rest mode").into(), Some(tr("Mettre la console en veille", "Put the console in rest mode").into()), false, false));
    tiles.push((MenuItem::Disconnect, Icon::Logout, tr("Se déconnecter", "Disconnect").into(), None, true, false));
    let layout = MenuLayout::new(tiles.len());
    menu_head(cv, s, &layout);
    for (i, (item, icon, title, sub, danger, on)) in tiles.iter().enumerate() {
        let rect = layout.rect(i);
        widgets::tile(cv, f, Target::Menu(*item), rect, *icon, title, sub.as_deref(), *danger, *on, false);
    }
    let hint = tr(
        "Barre : bouton Retour de la Magic Remote, ou Options + Create + L1 + R1 · pendant la barre, la console reçoit une manette au repos",
        "Bar: Magic Remote Back, or Options + Create + L1 + R1 · while the bar is open, the console gets a controller at rest",
    );
    cv.text(W / 2.0, H - 70.0, Text::new(Font::Regular, 19.0, FROST_3).align(Align::Center), hint);
}

fn keys(cv: &mut Canvas, f: &mut Frame, mac: bool) {
    cv.text(W / 2.0, 290.0, Text::new(Font::Title, 40.0, FROST).align(Align::Center), tr("Touches", "Keys"));
    let (x0, y0, cols, gap) = (300.0, 340.0, 2usize, 22.0);
    let w = (W - 2.0 * x0 - gap) / cols as f32;
    for (i, k) in shortcuts(mac).iter().enumerate() {
        let (c, r) = (i % cols, i / cols);
        let rect = Rect::new(x0 + c as f32 * (w + gap), y0 + r as f32 * 96.0, w, 80.0);
        let focused = f.hit(Target::Shortcut(i), rect);
        if focused {
            cv.neon(rect.x, rect.y, rect.w, rect.h, 16.0, 0.9);
            cv.rrect(rect.x, rect.y, rect.w, rect.h, 16.0, CORE);
        } else {
            cv.rrect(rect.x, rect.y, rect.w, rect.h, 16.0, Rgba(14, 19, 28, 235));
            cv.rrect_stroke(rect.x, rect.y, rect.w, rect.h, 16.0, 1.0, BORDER);
        }
        // Le nom, et son indication en petit dessous (« verrouiller, changer »).
        let color = if focused { INK } else { FROST };
        match k.hint() {
            Some(hint) => {
                cv.text(rect.x + 30.0, rect.y + 36.0, Text::new(Font::Semibold, 24.0, color), k.name());
                cv.text(rect.x + 30.0, rect.y + 64.0, Text::new(Font::Regular, 18.0, if focused { INK } else { FROST_3 }), hint);
            }
            None => {
                cv.text(rect.x + 30.0, rect.y + 50.0, Text::new(Font::Semibold, 24.0, color), k.name());
            }
        }
    }
}
