//! Éléments communs : bouton principal, pastilles de profil, tuiles du menu,
//! lignes de réglage, interrupteurs, aides en bas d'écran. Le focus se voit
//! comme sur les maquettes : cœur du néon (#F4F1FF) et halo Spectre.

use super::canvas::{Align, Canvas, Font, Rgba, Text};
use super::icons::Icon;
use super::theme::*;
use super::Frame;
use crate::app::{Rect, Target};

pub const MONO_LABEL: Text = Text::new(Font::Mono, 16.0, FROST_3).tracking(3.0);

/// Petite étiquette en capitales Martian Mono (« PRÊT À JOUER »).
pub fn label(cv: &mut Canvas, x: f32, y: f32, s: &str) {
    cv.text(x, y, MONO_LABEL, &s.to_uppercase());
}

/// Bouton principal (« Se connecter ») ; rend sa largeur.
pub fn primary(cv: &mut Canvas, f: &mut Frame, t: Target, x: f32, y: f32, s: &str) -> f32 {
    primary_state(cv, f, t, x, y, s, true)
}

/// Le bouton principal, éteint quand il ne peut pas partir (« Rejoindre » sans code) : il reste
/// choisissable, et dit ce qui manque en y menant le focus.
pub fn primary_state(cv: &mut Canvas, f: &mut Frame, t: Target, x: f32, y: f32, s: &str, enabled: bool) -> f32 {
    let style = Text::new(Font::Semibold, 30.0, INK);
    let w = cv.text_width(style, s) + 104.0;
    let h = 84.0;
    let focused = f.hit(t, Rect::new(x, y, w, h));
    if focused {
        cv.neon(x, y, w, h, 14.0, 1.0);
        cv.rrect(x, y, w, h, 14.0, if enabled { CORE } else { FROST_2 });
        cv.text(x + 52.0, y + 53.0, style, s);
    } else if enabled {
        cv.rrect(x, y, w, h, 14.0, FLAT);
        cv.text(x + 52.0, y + 53.0, style.color(CORE), s);
    } else {
        cv.rrect(x, y, w, h, 14.0, Rgba(227, 237, 240, 22));
        cv.text(x + 52.0, y + 53.0, style.color(FROST_3), s);
    }
    w
}

/// Bouton secondaire (contour) ; rend sa largeur.
pub fn secondary(cv: &mut Canvas, f: &mut Frame, t: Target, x: f32, y: f32, s: &str, size: f32) -> f32 {
    let style = Text::new(Font::Semibold, size, FROST);
    let w = cv.text_width(style, s) + size * 2.0;
    let h = size * 2.4;
    let focused = f.hit(t, Rect::new(x, y, w, h));
    if focused {
        cv.neon(x, y, w, h, 12.0, 0.9);
        cv.rrect(x, y, w, h, 12.0, CORE);
        cv.text(x + size, y + h / 2.0 + size * 0.36, style.color(INK), s);
    } else {
        cv.rrect(x, y, w, h, 12.0, Rgba(227, 237, 240, 15));
        cv.rrect_stroke(x, y, w, h, 12.0, 1.5, BORDER);
        cv.text(x + size, y + h / 2.0 + size * 0.36, style, s);
    }
    w
}

/// Pastille de profil (Jeu, Bureau, Max) ; rend sa largeur.
pub fn chip(cv: &mut Canvas, f: &mut Frame, t: Target, x: f32, y: f32, s: &str, active: bool) -> f32 {
    chip_state(cv, f, t, x, y, s, active, true)
}

/// Une pastille qui peut être inactive (la puce « HDR » quand l'ordinateur ne le propose pas) : estompée, en
/// pointillés, elle reste choisissable et dit pourquoi.
#[allow(clippy::too_many_arguments)]
pub fn chip_state(cv: &mut Canvas, f: &mut Frame, t: Target, x: f32, y: f32, s: &str, active: bool, enabled: bool) -> f32 {
    let active = active && enabled;
    let style = Text::new(if active { Font::Semibold } else { Font::Regular }, 22.0, if active { FROST } else { FROST_2 });
    let w = cv.text_width(style, s) + 56.0;
    let h = 56.0;
    let focused = f.hit(t, Rect::new(x, y, w, h));
    if focused {
        cv.neon(x, y, w, h, 28.0, 0.8);
        cv.rrect(x, y, w, h, 28.0, if enabled { CORE } else { FROST_2 });
        cv.text(x + 28.0, y + 36.0, style.color(INK), s);
    } else if !enabled {
        cv.rrect_dashed(x, y, w, h, 28.0, 1.5, BORDER);
        cv.text(x + 28.0, y + 36.0, style.color(FROST_3), s);
    } else if active {
        cv.rrect(x, y, w, h, 28.0, SPECTRE.alpha(0.18));
        cv.rrect_stroke(x, y, w, h, 28.0, 1.5, SPECTRE);
        cv.text(x + 28.0, y + 36.0, style, s);
    } else {
        cv.rrect(x, y, w, h, 28.0, Rgba(227, 237, 240, 15));
        cv.rrect_stroke(x, y, w, h, 28.0, 1.0, BORDER);
        cv.text(x + 28.0, y + 36.0, style, s);
    }
    w
}

/// Pastille de profil avec son icône (Auto : la baguette) ; rend sa largeur.
#[allow(clippy::too_many_arguments)]
pub fn chip_icon(cv: &mut Canvas, f: &mut Frame, t: Target, x: f32, y: f32, icon: Icon, s: &str, active: bool) -> f32 {
    let style = Text::new(if active { Font::Semibold } else { Font::Regular }, 22.0, if active { FROST } else { FROST_2 });
    let w = cv.text_width(style, s) + 24.0 + 26.0 + 10.0 + 28.0;
    let h = 56.0;
    let focused = f.hit(t, Rect::new(x, y, w, h));
    let fg = if focused { INK } else if active { FROST } else { FROST_2 };
    if focused {
        cv.neon(x, y, w, h, 28.0, 0.8);
        cv.rrect(x, y, w, h, 28.0, CORE);
    } else if active {
        cv.rrect(x, y, w, h, 28.0, SPECTRE.alpha(0.18));
        cv.rrect_stroke(x, y, w, h, 28.0, 1.5, SPECTRE);
    } else {
        cv.rrect(x, y, w, h, 28.0, Rgba(227, 237, 240, 15));
        cv.rrect_stroke(x, y, w, h, 28.0, 1.0, BORDER);
    }
    cv.icon(&icon, x + 22.0, y + 15.0, 26.0, 1.6, fg);
    cv.text(x + 22.0 + 26.0 + 10.0, y + 36.0, style.color(fg), s);
    w
}

/// Pastille active qu'on ne choisit pas (« Personnalisé ») ; rend sa largeur.
pub fn chip_static(cv: &mut Canvas, x: f32, y: f32, s: &str) -> f32 {
    let style = Text::new(Font::Semibold, 22.0, FROST);
    let w = cv.text_width(style, s) + 56.0;
    cv.rrect(x, y, w, 56.0, 28.0, SPECTRE.alpha(0.18));
    cv.rrect_dashed(x, y, w, 56.0, 28.0, 1.5, SPECTRE);
    cv.text(x + 28.0, y + 36.0, style, s);
    w
}

/// Largeur d'une pastille à icône (pour l'aligner à droite).
pub fn icon_chip_width(cv: &mut Canvas, s: &str) -> f32 {
    cv.text_width(Text::new(Font::Regular, 22.0, FROST), s) + 28.0 + 30.0 + 12.0 + 28.0
}

/// Pastille à icône (Réglages…), atteignable à la croix ; rend sa largeur.
#[allow(clippy::too_many_arguments)]
pub fn icon_chip(cv: &mut Canvas, f: &mut Frame, t: Target, x: f32, y: f32, icon: Icon, s: &str) -> f32 {
    let style = Text::new(Font::Regular, 22.0, FROST);
    let w = icon_chip_width(cv, s);
    let h = 56.0;
    let focused = f.hit(t, Rect::new(x, y, w, h));
    let fg = if focused { INK } else { FROST };
    if focused {
        cv.neon(x, y, w, h, 28.0, 0.8);
        cv.rrect(x, y, w, h, 28.0, CORE);
    } else {
        cv.rrect(x, y, w, h, 28.0, Rgba(227, 237, 240, 15));
        cv.rrect_stroke(x, y, w, h, 28.0, 1.0, BORDER);
    }
    cv.icon(&icon, x + 26.0, y + 13.0, 30.0, 1.6, fg);
    cv.text(x + 26.0 + 30.0 + 12.0, y + 36.0, style.color(fg), s);
    w
}

/// Tuile du menu de session.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
pub fn tile(cv: &mut Canvas, f: &mut Frame, t: Target, r: Rect, icon: Icon, title: &str, sub: Option<&str>, danger: bool, on: bool, dim: bool) {
    let focused = f.hit(t, r);
    let (bg, fg) = if focused {
        cv.neon(r.x, r.y, r.w, r.h, 22.0, 1.0);
        (CORE, INK)
    } else if danger {
        (DANGER_BG, DANGER)
    } else {
        (Rgba(14, 19, 28, 225), FROST)
    };
    cv.rrect(r.x, r.y, r.w, r.h, 22.0, bg);
    if !focused {
        cv.rrect_stroke(r.x, r.y, r.w, r.h, 22.0, 1.0, if danger { DANGER_LINE } else if on { SPECTRE } else { BORDER });
    }
    // Une tuile estompée (« Partager » impossible) se choisit quand même.
    let fg = if dim && !focused { fg.alpha(0.45) } else { fg };
    // Le dernier rang d'un menu plein laisse moins de haut aux tuiles : l'icône remonte.
    let top = if r.h < 160.0 { 18.0 } else { 26.0 };
    cv.icon(&icon, r.x + 28.0, r.y + top, 40.0, 1.8, fg);
    if on && !focused {
        cv.circle(r.x + r.w - 32.0, r.y + 34.0, 7.0, SPECTRE);
    }
    // Le titre se resserre pour rester entier ; un sous-titre trop long passe sur deux lignes, le titre remonte.
    let title_style = Text::new(Font::Semibold, 26.0, fg);
    let max = r.w - 56.0;
    match sub {
        Some(sub) => {
            let sub_color = if focused { Rgba(5, 7, 10, 170) } else if danger { DANGER } else if dim { FROST_2.alpha(0.55) } else { FROST_2 };
            let style = Text::new(Font::Mono, 14.0, sub_color);
            let two = cv.text_width(style, sub) > max;
            cv.text_shrink(r.x + 28.0, r.y + r.h - if two { 66.0 } else { 54.0 }, title_style, title, max);
            if two {
                cv.two_lines(r.x + 28.0, r.y + r.h - 42.0, style, sub, max, 20.0);
            } else {
                cv.text(r.x + 28.0, r.y + r.h - 26.0, style, sub);
            }
        }
        None => {
            cv.text_shrink(r.x + 28.0, r.y + r.h - 30.0, title_style, title, max);
        }
    }
}

/// Le titre d'une confirmation, sur autant de lignes qu'il faut ; `title_height` : ce qu'elles ajoutent à la première.
const DIALOG_TITLE: Text = Text::new(Font::Title, 40.0, FROST);
const DIALOG_LINE: f32 = 50.0;

pub fn title_height(cv: &mut Canvas, title: &str, max: f32) -> f32 {
    (cv.line_count(DIALOG_TITLE, title, max).max(1) - 1) as f32 * DIALOG_LINE
}

pub fn title(cv: &mut Canvas, x: f32, y: f32, title: &str, max: f32) {
    cv.paragraph(x, y, DIALOG_TITLE, title, max, DIALOG_LINE);
}

/// La valeur d'une ligne de réglage.
pub enum Value<'a> {
    Text(String),
    Toggle(bool),
    Choices(&'a [String], usize),
    Unavailable(&'a str),
    Danger(&'a str),
}

/// Ligne de réglage (libellé, aide, valeur à droite). Hauteur 92.
#[allow(clippy::too_many_arguments)]
pub fn row(cv: &mut Canvas, f: &mut Frame, t: Option<Target>, x: f32, y: f32, w: f32, title: &str, help: &str, value: Value) -> f32 {
    let h = 92.0;
    let focused = t.is_some_and(|t| f.hit(t, Rect::new(x, y, w, h)));
    let dashed = matches!(value, Value::Unavailable(_));
    let danger_title = matches!(value, Value::Danger(_));
    if focused {
        cv.neon(x, y, w, h, 16.0, 0.8);
        cv.rrect(x, y, w, h, 16.0, Rgba(30, 28, 56, 255));
        cv.rrect_stroke(x, y, w, h, 16.0, 2.0, SPECTRE);
    } else if dashed {
        cv.rrect_dashed(x, y, w, h, 16.0, 1.5, BORDER);
    } else {
        cv.rrect(x, y, w, h, 16.0, PANEL);
        cv.rrect_stroke(x, y, w, h, 16.0, 1.0, LINE);
    }
    let title_color = if dashed { FROST_2 } else { FROST };
    let right = x + w - 28.0;
    let value_w = match &value {
        Value::Text(s) => cv.text(right, y + 54.0, Text::new(Font::Mono, 20.0, FROST).align(Align::Right), s),
        Value::Unavailable(s) => cv.text(right, y + 54.0, Text::new(Font::Mono, 17.0, FROST_3).align(Align::Right), s),
        Value::Danger(s) => cv.text(right, y + 54.0, Text::new(Font::Semibold, 21.0, DANGER).align(Align::Right), s),
        Value::Toggle(on) => {
            toggle(cv, right - 72.0, y + 26.0, *on);
            72.0
        }
        Value::Choices(opts, sel) => {
            let mut xx = right;
            for (i, o) in opts.iter().enumerate().rev() {
                let style = Text::new(Font::Mono, 18.0, if i == *sel { FROST } else { FROST_3 });
                let tw = cv.text_width(style, o) + 30.0;
                xx -= tw;
                if i == *sel {
                    cv.rrect(xx, y + 24.0, tw, 44.0, 10.0, SPECTRE.alpha(0.2));
                    cv.rrect_stroke(xx, y + 24.0, tw, 44.0, 10.0, 1.0, SPECTRE);
                }
                cv.text(xx + 15.0, y + 53.0, style, o);
                xx -= 8.0;
            }
            right - xx
        }
    };
    // Sans aide, le libellé est centré dans la ligne.
    let title_style = Text::new(Font::Regular, 25.0, if danger_title { DANGER } else { title_color });
    if help.is_empty() {
        cv.text_fit(x + 28.0, y + 55.0, title_style, title, w - 90.0 - value_w);
    } else {
        // Une aide trop longue passe sur deux lignes, le libellé remonte.
        let style = Text::new(Font::Regular, 17.0, FROST_3);
        let two = cv.text_width(style, help) > w - 90.0 - value_w;
        cv.text_fit(x + 28.0, y + if two { 34.0 } else { 40.0 }, title_style, title, w - 90.0 - value_w);
        cv.two_lines(x + 28.0, y + if two { 58.0 } else { 70.0 }, style, help, w - 90.0 - value_w, 21.0);
    }
    if focused && matches!(value, Value::Choices(..)) {
        // Flèches : gauche et droite changent la valeur.
        cv.text(x + w - 8.0, y + 54.0, Text::new(Font::Mono, 16.0, SPECTRE).align(Align::Right), "›");
    }
    h
}

pub fn toggle(cv: &mut Canvas, x: f32, y: f32, on: bool) {
    if on {
        cv.rrect(x, y, 72.0, 40.0, 20.0, FLAT);
        cv.circle(x + 52.0, y + 20.0, 16.0, CORE);
    } else {
        cv.rrect(x, y, 72.0, 40.0, 20.0, Rgba(227, 237, 240, 40));
        cv.circle(x + 20.0, y + 20.0, 16.0, FROST_2);
    }
}

/// Aide en bas d'écran : une touche et ce qu'elle fait.
pub enum Key {
    Ok,
    Back,
    Dots,
    Pointer,
    /// La touche verte de la télécommande.
    Green,
}

pub fn hint(cv: &mut Canvas, x: f32, y: f32, key: Key, s: &str) -> f32 {
    let mut xx = x;
    match key {
        Key::Ok => {
            cv.rrect_stroke(xx, y - 24.0, 44.0, 30.0, 15.0, 1.5, FROST_3);
            cv.text(xx + 22.0, y - 4.0, Text::new(Font::MonoMedium, 13.0, FROST_3).align(Align::Center), "OK");
            xx += 56.0;
        }
        Key::Back => {
            cv.icon(&Icon::Back, xx, y - 26.0, 30.0, 1.6, FROST_3);
            xx += 42.0;
        }
        Key::Dots => {
            cv.icon(&Icon::Dots, xx, y - 26.0, 30.0, 1.6, FROST_3);
            xx += 42.0;
        }
        Key::Pointer => {
            cv.icon(&Icon::Pointer, xx, y - 26.0, 30.0, 1.6, FROST_3);
            xx += 42.0;
        }
        Key::Green => {
            cv.circle(xx + 14.0, y - 10.0, 11.0, Rgba::hex(0x4CD68A));
            xx += 42.0;
        }
    }
    let w = cv.text(xx, y, Text::new(Font::Regular, 19.0, FROST_3), s);
    xx + w - x
}

/// Un QR code (modules sombres sur fond clair, avec sa marge) dans un carré de côté `side`, aux pixels
/// entiers pour des modules nets. Correction faible : affiché à l'écran, il ne s'abîme pas, et ses modules
/// sont plus gros. Rend le côté du carré, ou rien si le texte est trop long pour un QR code.
pub fn qr(cv: &mut Canvas, text: &str, x: f32, y: f32, side: f32) -> Option<f32> {
    use qrcodegen::{QrCode, QrCodeEcc};
    // Le dernier QR code calculé, gardé (WEBOS-20) : les écrans qui le montrent se redessinent souvent, son texte
    // change rarement.
    thread_local! {
        static LAST: std::cell::RefCell<Option<(String, QrCode)>> = const { std::cell::RefCell::new(None) };
    }
    let code = LAST.with(|last| {
        let mut last = last.borrow_mut();
        if last.as_ref().is_none_or(|(t, _)| t != text) {
            *last = Some((text.to_string(), QrCode::encode_text(text, QrCodeEcc::Low).ok()?));
        }
        last.as_ref().map(|(_, c)| c.clone())
    })?;
    let n = code.size();
    let total = n + 8;
    let module = (side / total as f32).floor().max(1.0);
    let drawn = module * total as f32;
    let (x0, y0) = ((x + (side - drawn) / 2.0).round(), (y + (side - drawn) / 2.0).round());
    cv.rrect(x, y, side, side, 12.0, FROST);
    for my in 0..n {
        for mx in 0..n {
            if code.get_module(mx, my) {
                cv.rect(x0 + (mx + 4) as f32 * module, y0 + (my + 4) as f32 * module, module, module, INK);
            }
        }
    }
    Some(side)
}
