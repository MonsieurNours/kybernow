//! Le panneau « Envoyer le journal » (docs/link-ui.md, « Réglages de l'app › À propos ») : QR code sur Steam Deck en
//! mode Jeu, au salon et sur KyberNow Link OS ; au bureau sans app d'e-mail, « Télécharger le journal ». Par-dessus
//! les réglages : le titre, l'étape (et le chemin du fichier enregistré), sous le QR code la phrase du chiffrement, et
//! un bouton (« Terminé », « Nouveau QR code », « Réessayer ») ; tant qu'un fichier attend d'être enregistré, « Terminé »
//! est à côté. Aucun bouton pendant l'enregistrement.

use super::canvas::{Canvas, Font, Rgba, Text};
use super::theme::*;
use super::widgets;
use super::{unit, Frame};
use crate::app::{App, Layout, Target};
use crate::journal::{self, JournalStep};

pub fn overlay(app: &App, cv: &mut Canvas, f: &mut Frame) {
    let Some(step) = &app.journal else { return };
    let desktop = app.layout == Layout::Desktop;
    let u = if desktop { 1.0 } else { unit(app.layout) };
    let (w, h) = (cv.w, cv.h);
    // Seuls ses boutons se choisissent.
    f.hits.clear();
    cv.rect(0.0, 0.0, w, h, Rgba(5, 7, 10, 200));
    let pad = 32.0 * u;
    let cw = (560.0 * u).min(w - 48.0);
    let iw = cw - 2.0 * pad;
    let text = Text::new(Font::Regular, 16.0 * u, MUTED);
    let note = Text::new(Font::Regular, 13.0 * u, FAINT);
    let bh = if desktop { 44.0 } else { 52.0 * u };
    let qr_side = (260.0 * u).min(h - 300.0 * u).max(120.0);
    let qr = matches!(step, JournalStep::Qr { .. });
    let saving = matches!(step, JournalStep::Saving { .. });
    let message = match step {
        JournalStep::SaveFailed { reason, .. } => format!("{} {reason}.", step.text()),
        _ => step.text().to_string(),
    };
    let path = match step {
        JournalStep::Saved { path } => path_lines(cv, text, path, iw),
        _ => Vec::new(),
    };
    // La hauteur d'abord, puis le dessin.
    let text_h = (cv.line_count(text, &message, iw) + path.len()) as f32 * 23.0 * u;
    let note_h = if qr { cv.line_count(note, journal::encrypted_note(), iw) as f32 * 19.0 * u + 12.0 * u } else { 0.0 };
    let ch = (pad + 34.0 * u + 18.0 * u + text_h + if qr { 20.0 * u + qr_side + 16.0 * u } else { 0.0 } + note_h + if saving { 0.0 } else { 24.0 * u + bh } + pad).min(h - 24.0);
    let (x, y) = ((w - cw) / 2.0, ((h - ch) / 2.0).max(12.0));
    cv.rrect(x, y, cw, ch, 16.0 * u, Rgba(9, 13, 18, 245));
    cv.rrect_stroke(x, y, cw, ch, 16.0 * u, 1.0, LINE_2);
    let ix = x + pad;
    let mut yy = y + pad + 28.0 * u;
    cv.text_shrink(ix, yy, Text::new(Font::Display, 26.0 * u, FROST).tracking(-0.3 * u), journal::title(), iw);
    yy += 24.0 * u;
    let color = match step {
        JournalStep::RelayDown | JournalStep::OldRelay | JournalStep::TooMany | JournalStep::Expired | JournalStep::SaveFailed { .. } => WARN,
        JournalStep::Opened | JournalStep::Saved { .. } => OK,
        _ => MUTED,
    };
    yy += cv.paragraph(ix, yy + 16.0 * u, text.color(color), &message, iw, 23.0 * u);
    for line in &path {
        cv.text(ix, yy + 16.0 * u, text, line);
        yy += 23.0 * u;
    }
    if let JournalStep::Qr { url } = step {
        yy += 20.0 * u;
        if let Some(side) = widgets::qr_card(cv, url, x + (cw - qr_side) / 2.0, yy, qr_side) {
            yy += side + 16.0 * u;
        }
        yy += cv.paragraph(ix, yy + 12.0 * u, note, journal::encrypted_note(), iw, 19.0 * u);
    }
    // Pendant l'enregistrement, la fenêtre du bureau a la main ; pendant la préparation et l'envoi, « Terminé » arrête tout.
    if saving {
        return;
    }
    let by = (yy + 24.0 * u).min(y + ch - pad - bh);
    let used = widgets::primary(cv, f, Target::JournalButton, ix, by, bh, step.button(), false);
    if step.downloadable().is_some() {
        widgets::ghost(cv, f, Target::JournalDone, ix + used + 12.0 * u, by, bh, bh * 0.34, None, journal::done(), MUTED);
    }
}

/// Un chemin coupé à la largeur `max`, de préférence après un « / », sinon au milieu d'un nom.
fn path_lines(cv: &mut Canvas, style: Text, path: &str, max: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for part in path.split_inclusive('/') {
        if cv.text_width(style, &format!("{line}{part}")) <= max {
            line.push_str(part);
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        for c in part.chars() {
            line.push(c);
            if line.chars().count() > 1 && cv.text_width(style, &line) > max {
                line.pop();
                lines.push(std::mem::replace(&mut line, c.to_string()));
            }
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un long chemin tient dans le panneau, en entier.
    #[test]
    fn chemin_coupe_a_la_largeur() {
        let mut cv = Canvas::new();
        cv.resize(1280, 800, 1.0);
        let style = Text::new(Font::Regular, 16.0, MUTED);
        let long = format!("/home/alice/{}/kybernow-journal.txt", "tres-long-nom-de-dossier-sans-coupure".repeat(4));
        for path in ["/home/alice/Reçus/kybernow-journal.txt", "/home/alice-dupont-martin/Mes documents/Assistance/KyberNow/decembre-2026/kybernow-journal.txt", &long] {
            let lines = path_lines(&mut cv, style, path, 496.0);
            assert_eq!(lines.concat(), path);
            for l in &lines {
                assert!(cv.text_width(style, l) <= 496.0, "{l}");
            }
        }
        assert_eq!(path_lines(&mut cv, style, "/home/alice/Reçus/kybernow-journal.txt", 496.0).len(), 1);
    }
}
