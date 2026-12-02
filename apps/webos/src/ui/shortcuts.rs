//! La liste des raccourcis (docs/link-ui.md, « Raccourcis ») sur le téléviseur : plein écran, à la télécommande. Le
//! titre « Raccourcis », sa croix « Fermer les raccourcis », puis les rubriques (titre, phrase d'en-tête) et leurs
//! lignes : les touches dans une étiquette de touche à gauche, ce qu'elles font à droite, en petit dessous quand ça
//! marche. Elle défile avec le focus, de ligne en ligne ; Retour la ferme. Les lignes passées hors de la partie visible
//! ne sont pas dessinées : rien n'est coupé. La liste et ses textes viennent du cœur (`App::shortcuts_sheet`).

use super::canvas::{Canvas, Font, Rgba, Text, H, W};
use super::icons::Icon;
use super::theme::*;
use super::widgets::{self, Key};
use super::Frame;
use crate::app::{App, Rect, Target};
use crate::i18n::tr;
use crate::shortcuts::ShortcutsView;

const KEY_W: f32 = 470.0;
const LINE_KEY: f32 = 30.0;
const LINE_ACTION: f32 = 34.0;
const LINE_WHEN: f32 = 28.0;
const LINE_NOTE: f32 = 30.0;
const SECTION_GAP: f32 = 30.0;

fn key_style(c: Rgba) -> Text {
    Text::new(Font::MonoMedium, 21.0, c)
}

fn action_style(c: Rgba) -> Text {
    Text::new(Font::Regular, 26.0, c)
}

fn when_style(c: Rgba) -> Text {
    Text::new(Font::Regular, 20.0, c)
}

fn note_style() -> Text {
    Text::new(Font::Regular, 21.0, FROST_2)
}

pub fn overlay(app: &App, cv: &mut Canvas, f: &mut Frame) {
    let sheet = app.shortcuts_sheet();
    f.hits.clear();
    cv.rect(0.0, 0.0, W, H, Rgba(2, 3, 4, 238));
    let (x, y, w, h) = (220.0, 56.0, W - 440.0, H - 56.0 - 110.0);
    let panel = Rect::new(x, y, w, h);
    cv.rrect(x, y, w, h, 28.0, PANEL_SOLID);
    cv.rrect_stroke(x, y, w, h, 28.0, 1.0, BORDER);
    let pad = 56.0;
    let ix = x + pad;
    let col_w = w - 2.0 * pad;
    let key_text_w = KEY_W - 32.0;
    let action_w = col_w - KEY_W - 28.0;
    // Le titre et la croix.
    let cr = Rect::new(x + w - pad - 64.0 + 16.0, y + 28.0, 64.0, 64.0);
    cv.text_shrink(ix, y + 78.0, Text::new(Font::Title, 40.0, FROST), &sheet.title, cr.x - ix - 24.0);
    let focused = f.hit(Target::ShortcutsClose, cr);
    if focused {
        cv.neon(cr.x, cr.y, cr.w, cr.h, 32.0, 1.0);
        cv.rrect(cr.x, cr.y, cr.w, cr.h, 32.0, CORE);
    }
    cv.icon(&Icon::Close, cr.x + 16.0, cr.y + 16.0, 32.0, 1.8, if focused { INK } else { FROST_2 });
    // Les mesures : la tête de chaque rubrique, chaque ligne.
    let mut items: Vec<(usize, f32, Vec<f32>)> = Vec::new();
    for (i, sec) in sheet.sections.iter().enumerate() {
        let mut head = 30.0;
        if let Some(n) = &sec.note {
            head += cv.line_count(note_style(), n, col_w) as f32 * LINE_NOTE + 8.0;
        }
        head += 10.0;
        let rows = sec
            .rows
            .iter()
            .map(|r| {
                let k = cv.line_count(key_style(FROST), &r.keys, key_text_w) as f32 * LINE_KEY + 20.0;
                let a = cv.line_count(action_style(FROST), &r.action, action_w) as f32 * LINE_ACTION + r.when.as_ref().map_or(0.0, |wh| cv.line_count(when_style(FROST_3), wh, action_w) as f32 * LINE_WHEN) + 20.0;
                k.max(a) + 12.0
            })
            .collect();
        items.push((i, head, rows));
    }
    let content: f32 = items.iter().map(|(_, hd, rows)| hd + rows.iter().sum::<f32>() + SECTION_GAP).sum::<f32>() - SECTION_GAP;
    let top = y + 122.0;
    let bottom = y + h - 36.0;
    let view_h = bottom - top;
    let scroll = app.shortcuts_scroll.clamp(0.0, (content - view_h).max(0.0));
    let visible = |a: f32, b: f32| a - scroll >= -0.5 && b - scroll <= view_h + 0.5;
    let mut rows_at = Vec::new();
    let mut cy = 0.0f32;
    let mut index = 0;
    for (i, head, rows) in &items {
        let sec = &sheet.sections[*i];
        // Le titre seulement avec sa première ligne : jamais seul en bas.
        if visible(cy, cy + head + rows.first().copied().unwrap_or(0.0)) {
            let sy = top + cy - scroll;
            cv.text(ix, sy + 22.0, Text::new(Font::Mono, 16.0, FROST_3).tracking(3.0), &sec.title.to_uppercase());
            if let Some(n) = &sec.note {
                cv.paragraph(ix, sy + 58.0, note_style(), n, col_w, LINE_NOTE);
            }
        }
        cy += head;
        for (r, rh) in sec.rows.iter().zip(rows) {
            rows_at.push((cy, cy + rh));
            if visible(cy, cy + rh) {
                let ry = top + cy - scroll;
                let rect = Rect::new(ix - 16.0, ry, col_w + 32.0, rh - 6.0);
                let focused = f.hit(Target::ShortcutsRow(index), rect);
                if focused {
                    cv.neon(rect.x, rect.y, rect.w, rect.h, 16.0, 0.8);
                    cv.rrect(rect.x, rect.y, rect.w, rect.h, 16.0, CORE);
                }
                let (fg, sub, line) = if focused { (INK, INK, Rgba(5, 7, 10, 90)) } else { (FROST, FROST_3, BORDER) };
                // L'étiquette de touche épouse son texte (une ligne), ou prend la colonne (plusieurs).
                let lines = cv.line_count(key_style(fg), &r.keys, key_text_w);
                let kw = if lines <= 1 { (cv.text_width(key_style(fg), &r.keys) + 32.0).min(KEY_W) } else { KEY_W };
                let kh = lines as f32 * LINE_KEY + 20.0;
                cv.rrect(ix, ry + 6.0, kw, kh, 10.0, if focused { Rgba(5, 7, 10, 30) } else { Rgba(227, 237, 240, 14) });
                cv.rrect_stroke(ix, ry + 6.0, kw, kh, 10.0, 1.5, line);
                cv.paragraph(ix + 16.0, ry + 6.0 + 10.0 + LINE_KEY * 0.72, key_style(fg), &r.keys, key_text_w, LINE_KEY);
                let ax = ix + KEY_W + 28.0;
                let first = ry + 6.0 + LINE_ACTION * 0.74;
                let used = cv.paragraph(ax, first, action_style(fg), &r.action, action_w, LINE_ACTION);
                if let Some(wh) = &r.when {
                    cv.paragraph(ax, ry + 6.0 + used + LINE_WHEN * 0.78, when_style(sub), wh, action_w, LINE_WHEN);
                }
            }
            cy += rh;
            index += 1;
        }
        cy += SECTION_GAP;
    }
    *app.shortcuts_view.borrow_mut() = ShortcutsView { rows: rows_at, view: view_h, content, panel };
    // Plus haut ou plus bas : un fondu le dit.
    if scroll > 0.5 {
        cv.rect(x + 1.0, top - 2.0, w - 2.0, 2.0, LINE);
    }
    if scroll + view_h < content - 0.5 {
        cv.rect(x + 1.0, bottom, w - 2.0, 2.0, LINE);
    }
    // La légende sur un fond plein : celle de l'écran dessous (réglages) ne se voit pas au travers.
    cv.rect(0.0, y + h + 2.0, W, H - y - h - 2.0, INK);
    widgets::hint(cv, 96.0, H - 48.0, Key::Back, tr("Retour", "Back"));
}
