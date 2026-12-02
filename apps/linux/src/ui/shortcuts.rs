//! La liste des raccourcis (docs/link-ui.md, « Raccourcis ») : un panneau titré « Raccourcis », sa croix « Fermer les
//! raccourcis », centré sur l'image (en session) ou sur la fenêtre (depuis les réglages). Au bureau, deux colonnes de
//! rubriques quand la place le permet ; sur le Deck, au salon et sur KyberNow Link OS, une colonne, jusqu'à toute la
//! hauteur de l'écran au-dessus de la légende, le focus de ligne en ligne. Partout, la hauteur de son contenu, bornée par
//! l'écran, puis il défile. Chaque rubrique : son titre,
//! sa phrase d'en-tête, ses lignes (les touches dans une étiquette de touche à gauche, ce qu'elles font à droite, en
//! petit dessous quand ça marche). La liste et ses textes viennent du cœur (`App::shortcuts_sheet`). Les lignes passées
//! hors de la partie visible ne sont pas dessinées : rien n'est coupé.

use super::canvas::{Canvas, Font, Rgba, Text};
use super::icons::Icon;
use super::theme::*;
use super::widgets::{self, eyebrow, legend};
use super::{unit, Frame};
use crate::app::{App, Layout, Rect, Target};
use crate::i18n::tr;
use crate::shortcuts::ShortcutsView;
use kybernow_ui::shortcuts::Section;

/// Une rubrique mesurée : sa hauteur, celle de chaque ligne.
struct Measured {
    head: f32,
    rows: Vec<f32>,
}

impl Measured {
    fn height(&self, gap: f32) -> f32 {
        self.head + self.rows.iter().sum::<f32>() + gap
    }
}

/// Les mesures communes : tailles et largeurs.
struct Metrics {
    u: f32,
    col_w: f32,
    key_w: f32,
    key: Text,
    action: Text,
    when: Text,
    note: Text,
    line_key: f32,
    line_action: f32,
    line_when: f32,
    line_note: f32,
    section_gap: f32,
}

impl Metrics {
    fn new(u: f32, col_w: f32) -> Self {
        let key_w = (col_w * 0.42).clamp(140.0 * u, 320.0 * u);
        Self {
            u,
            col_w,
            key_w,
            key: Text::new(Font::MonoMedium, 12.5 * u, FROST),
            action: Text::new(Font::Regular, 14.0 * u, FROST),
            when: Text::new(Font::Regular, 12.0 * u, FAINT),
            note: Text::new(Font::Regular, 12.5 * u, MUTED),
            line_key: 17.0 * u,
            line_action: 19.0 * u,
            line_when: 16.0 * u,
            line_note: 18.0 * u,
            section_gap: 18.0 * u,
        }
    }

    /// La largeur du texte d'une étiquette de touche, et celle de ce qu'elle fait.
    fn key_text_w(&self) -> f32 {
        self.key_w - 20.0 * self.u
    }

    fn action_w(&self) -> f32 {
        self.col_w - self.key_w - 16.0 * self.u
    }

    fn measure(&self, cv: &mut Canvas, sec: &Section) -> Measured {
        let u = self.u;
        let mut head = 22.0 * u;
        if let Some(n) = &sec.note {
            head += cv.line_count(self.note, n, self.col_w) as f32 * self.line_note + 6.0 * u;
        }
        head += 4.0 * u;
        let rows = sec
            .rows
            .iter()
            .map(|r| {
                let k = cv.line_count(self.key, &r.keys, self.key_text_w()) as f32 * self.line_key + 12.0 * u;
                let a = cv.line_count(self.action, &r.action, self.action_w()) as f32 * self.line_action + r.when.as_ref().map_or(0.0, |w| cv.line_count(self.when, w, self.action_w()) as f32 * self.line_when) + 10.0 * u;
                k.max(a) + 8.0 * u
            })
            .collect();
        Measured { head, rows }
    }
}

/// Le panneau, par-dessus tout ce qui est dessous : seuls ses éléments se choisissent.
pub fn overlay(app: &App, cv: &mut Canvas, f: &mut Frame) {
    let sheet = app.shortcuts_sheet();
    let desktop = app.layout == Layout::Desktop;
    let u = if desktop { 1.0 } else { unit(app.layout) };
    let (w, h) = (cv.w, cv.h);
    f.hits.clear();
    cv.rect(0.0, 0.0, w, h, Rgba(5, 7, 10, 200));
    let pad = 28.0 * u;
    let footer = if desktop { 0.0 } else { 56.0 * u };
    // Deux colonnes au bureau quand la place le permet ; une seule à la manette (le focus va de ligne en ligne).
    let two = desktop && w >= 920.0 && sheet.sections.len() >= 2;
    let cw = if two { (w - 64.0).min(1040.0) } else if desktop { (w - 48.0).min(620.0) } else { (w - 96.0 * u).min(1000.0 * u) };
    let gap = 36.0 * u;
    let col_w = if two { (cw - 2.0 * pad - gap) / 2.0 } else { cw - 2.0 * pad };
    let m = Metrics::new(u, col_w);
    let measured: Vec<Measured> = sheet.sections.iter().map(|s| m.measure(cv, s)).collect();
    // Les rubriques dans l'ordre, la première colonne jusqu'à la moitié de la hauteur.
    let heights: Vec<f32> = measured.iter().map(|x| x.height(m.section_gap)).collect();
    let total: f32 = heights.iter().sum();
    let split = if two {
        let mut acc = 0.0;
        let mut k = heights.len();
        for (i, hh) in heights.iter().enumerate() {
            if acc > 0.0 && acc + hh / 2.0 > total / 2.0 {
                k = i;
                break;
            }
            acc += hh;
        }
        k.clamp(1, heights.len().saturating_sub(1).max(1))
    } else {
        heights.len()
    };
    let content = if two { heights[..split].iter().sum::<f32>().max(heights[split..].iter().sum()) } else { total } - m.section_gap;
    let head = 64.0 * u;
    let max_h = h - footer - if desktop { 48.0 } else { 32.0 * u };
    // La hauteur de son contenu, bornée par l'écran (à la manette, toute la hauteur au-dessus de la légende), puis elle
    // défile (docs/link-ui.md, « Quand tout ne tient pas »).
    let ch = (head + content + pad).min(max_h);
    let (x, y) = ((w - cw) / 2.0, if desktop { ((h - ch) / 2.0).max(16.0) } else { ((h - footer - ch) / 2.0).max(16.0 * u) });
    let panel = Rect::new(x, y, cw, ch);
    cv.rrect(x, y, cw, ch, 16.0 * u, Rgba(9, 13, 18, 245));
    cv.rrect_stroke(x, y, cw, ch, 16.0 * u, 1.0, LINE_2);
    // Le titre et la croix.
    let ix = x + pad;
    let cr = Rect::new(x + cw - pad - 30.0 * u + 6.0 * u, y + 18.0 * u, 30.0 * u, 30.0 * u);
    cv.text_shrink(ix, y + 44.0 * u, Text::new(Font::Display, 26.0 * u, FROST).tracking(-0.3 * u), &sheet.title, cr.x - ix - 12.0 * u);
    let (focused, hover) = f.state(Target::ShortcutsClose, cr);
    if hover || focused {
        cv.rrect(cr.x, cr.y, cr.w, cr.h, 7.0 * u, Rgba(227, 237, 240, 16));
    }
    if focused {
        widgets::ring(cv, cr, 7.0 * u);
    }
    cv.icon(&Icon::Close, cr.x + 7.0 * u, cr.y + 7.0 * u, cr.w - 14.0 * u, 1.6, MUTED);
    // La partie qui défile.
    let top = y + head;
    let bottom = y + ch - if desktop { pad * 0.6 } else { pad };
    let view_h = (bottom - top).max(0.0);
    let scroll = app.shortcuts_scroll.clamp(0.0, (content - view_h).max(0.0));
    let mut rows_at: Vec<(f32, f32)> = Vec::new();
    let mut index = 0;
    for (col, range) in [(0usize, 0..split), (1, split..sheet.sections.len())] {
        if range.is_empty() {
            continue;
        }
        let cx = ix + col as f32 * (col_w + gap);
        let mut cy = 0.0f32;
        for i in range {
            let (sec, mes) = (&sheet.sections[i], &measured[i]);
            let visible = |a: f32, b: f32| a - scroll >= -0.5 && b - scroll <= view_h + 0.5;
            // Le titre de la rubrique et sa phrase.
            // Le titre seulement avec sa première ligne : jamais seul en bas.
            if visible(cy, cy + mes.head + mes.rows.first().copied().unwrap_or(0.0)) {
                let sy = top + cy - scroll;
                eyebrow(cv, cx, sy + 14.0 * u, 10.5 * u, FAINT, &sec.title);
                if let Some(n) = &sec.note {
                    cv.paragraph(cx, sy + 36.0 * u, m.note, n, col_w, m.line_note);
                }
            }
            cy += mes.head;
            for (r, rh) in sec.rows.iter().zip(&mes.rows) {
                rows_at.push((cy, cy + rh));
                if visible(cy, cy + rh) {
                    row(cv, f, &m, Target::ShortcutsRow(index), cx, top + cy - scroll, *rh, r);
                }
                cy += rh;
                index += 1;
            }
            cy += m.section_gap;
        }
    }
    // Plus bas ou plus haut : un trait fondu le dit.
    if scroll > 0.5 {
        cv.gradient(x + 1.0, top, cw - 2.0, 18.0 * u, false, &[(0.0, Rgba(9, 13, 18, 245)), (1.0, Rgba(9, 13, 18, 0))]);
    }
    if scroll + view_h < content - 0.5 {
        cv.gradient(x + 1.0, bottom - 18.0 * u, cw - 2.0, 18.0 * u, false, &[(0.0, Rgba(9, 13, 18, 0)), (1.0, Rgba(9, 13, 18, 245))]);
    }
    *app.shortcuts_view.borrow_mut() = ShortcutsView { rows: rows_at, view: view_h, content, panel };
    if hover {
        super::session::tooltip(cv, cr, cr.y + cr.h + 4.0 * u, &sheet.close);
    }
    // À la manette : B ferme.
    if !desktop {
        // Opaque : la légende de l'écran dessous (réglages) ne se voit pas au travers.
        cv.rect(0.0, h - footer, w, footer, Rgba(5, 7, 10, 255));
        cv.rect(0.0, h - footer, w, 1.0, LINE);
        let x0 = if app.layout == Layout::Tv { 96.0 } else { 48.0 };
        legend(cv, x0, h - footer / 2.0, 26.0 * u, &["B"], tr("Retour", "Back"));
    }
}

/// Une ligne : l'étiquette de touche, ce qu'elle fait, quand ça marche ; l'anneau du focus autour.
#[allow(clippy::too_many_arguments)]
fn row(cv: &mut Canvas, f: &mut Frame, m: &Metrics, t: Target, x: f32, y: f32, h: f32, r: &kybernow_ui::shortcuts::Row) {
    let u = m.u;
    let rr = Rect::new(x - 8.0 * u, y, m.col_w + 16.0 * u, h - 4.0 * u);
    let (focused, _) = f.state(t, rr);
    if focused {
        cv.rrect(rr.x, rr.y, rr.w, rr.h, 8.0 * u, Rgba(227, 237, 240, 12));
        widgets::ring(cv, rr, 8.0 * u);
    }
    let key_lines = cv.line_count(m.key, &r.keys, m.key_text_w()) as f32;
    let kh = key_lines * m.line_key + 12.0 * u;
    let kw = (lines_width(cv, m.key, &r.keys, m.key_text_w()) + 20.0 * u).min(m.key_w);
    cv.rrect(x, y + 4.0 * u, kw, kh, 6.0 * u, INK_3);
    cv.rrect_stroke(x, y + 4.0 * u, kw, kh, 6.0 * u, 1.0, LINE_2);
    cv.paragraph(x + 10.0 * u, y + 4.0 * u + 6.0 * u + m.line_key * 0.72, m.key, &r.keys, m.key_text_w(), m.line_key);
    let ax = x + m.key_w + 16.0 * u;
    let mut ay = y + 4.0 * u + m.line_action * 0.78;
    ay += cv.paragraph(ax, ay, m.action, &r.action, m.action_w(), m.line_action);
    if let Some(w) = &r.when {
        cv.paragraph(ax, ay - m.line_action * 0.78 + m.line_when * 0.8, m.when, w, m.action_w(), m.line_when);
    }
}

/// La largeur de la plus longue ligne d'un texte coupé aux mots (l'étiquette de touche épouse son texte).
fn lines_width(cv: &mut Canvas, style: Text, s: &str, max: f32) -> f32 {
    if cv.line_count(style, s, max) <= 1 {
        return cv.text_width(style, s).min(max);
    }
    max
}
