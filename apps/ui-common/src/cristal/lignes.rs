//! Un paragraphe : textes, symboles et boîtes posés sur des lignes, coupés comme le fait un navigateur.

use super::lettres::{self, Glyph};
use super::style::{Case, Computed, LineHeight, Space, TextAlign, Valign, Wrap};
use std::cell::RefCell;
use std::rc::Rc;

pub enum Item {
    Text { style: Rc<Computed>, text: Rc<str>, glyphs: Rc<[Glyph]>, node: usize },
    /// Début d'un élément en ligne : marge et bord à gauche.
    Open { style: Rc<Computed>, node: usize },
    Close { style: Rc<Computed> },
    /// Une boîte posée dans la ligne.
    Atom { tag: usize, valign: Valign, style: Rc<Computed> },
    Break,
}

/// Taille d'une boîte posée dans la ligne : marges comprises, et sa ligne de base depuis le haut.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct AtomSize {
    pub w: f32,
    pub h: f32,
    pub base: f32,
}

#[derive(Clone, Copy)]
struct Unit {
    item: u32,
    from: u32,
    to: u32,
    w: f32,
    space: bool,
    /// Une ligne peut finir après.
    cut: bool,
    hard: bool,
}

/// Un morceau posé : un texte (ses lettres), le fond d'un élément en ligne, ou une boîte.
#[derive(Clone, Debug)]
pub struct Piece {
    pub item: usize,
    pub glyphs: (u32, u32),
    pub x: f32,
    pub w: f32,
    /// Ligne de base (texte), ou haut (boîte), depuis le haut du paragraphe.
    pub y: f32,
    pub dots: bool,
}

#[derive(Clone, Debug, Default)]
pub struct LineBox {
    pub top: f32,
    pub height: f32,
    pub base: f32,
    pub pieces: Vec<Piece>,
}

#[derive(Clone, Debug, Default)]
pub struct Lines {
    pub lines: Vec<LineBox>,
    pub width: f32,
    pub height: f32,
}

pub struct Flow {
    pub items: Vec<Item>,
    pub root: Rc<Computed>,
    units: RefCell<Vec<Unit>>,
    done: RefCell<Vec<(u32, Rc<Lines>)>>,
    atoms: RefCell<Vec<AtomSize>>,
    sizes: RefCell<Option<(f32, f32)>>,
}

/// Un texte et le style qu'il porte, avant la mise en forme.
pub enum Raw {
    Text(Rc<Computed>, String, usize),
    Item(Item),
}

impl Flow {
    /// Resserre les espaces d'un bout à l'autre du paragraphe, puis met chaque texte en forme.
    pub fn new(root: Rc<Computed>, raw: Vec<Raw>) -> Flow {
        let mut items = Vec::with_capacity(raw.len());
        let mut space = true;
        for r in raw {
            match r {
                Raw::Item(i) => {
                    match i {
                        Item::Atom { .. } => space = false,
                        Item::Break => {
                            trim_end(&mut items);
                            space = true;
                        }
                        _ => {}
                    }
                    items.push(i);
                }
                Raw::Text(style, t, node) => {
                    let mut o = String::with_capacity(t.len());
                    if matches!(style.space, Space::Pre | Space::PreWrap) {
                        // Entre deux espaces, un caractère qui disparaît emporte la seconde.
                        let mut gone = false;
                        for c in t.chars() {
                            if !lettres::shows(&style.font, c) { gone = true; continue }
                            if !(gone && c == ' ' && (o.is_empty() || o.ends_with(' '))) { o.push(c) }
                            gone = false;
                        }
                        space = false;
                    } else {
                        for c in t.chars() {
                            if matches!(c, ' ' | '\n' | '\t' | '\r') {
                                if !space {
                                    o.push(' ');
                                }
                                space = true;
                            } else if c != '\u{AD}' && lettres::shows(&style.font, c) {
                                o.push(c);
                                space = false;
                            }
                        }
                    }
                    if style.case == Case::Upper {
                        o = o.to_uppercase();
                    }
                    if !o.is_empty() {
                        items.push(text_item(style, o, node));
                    }
                }
            }
        }
        trim_end(&mut items);
        Flow { items, root, units: RefCell::default(), done: RefCell::default(), atoms: RefCell::default(), sizes: RefCell::default() }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Donne la taille des boîtes posées dans les lignes, dans l'ordre.
    pub fn set_atoms(&self, a: Vec<AtomSize>) {
        if *self.atoms.borrow() != a || self.units.borrow().is_empty() {
            *self.atoms.borrow_mut() = a;
            self.done.borrow_mut().clear();
            *self.sizes.borrow_mut() = None;
            *self.units.borrow_mut() = self.cut();
        }
    }

    fn cut(&self) -> Vec<Unit> {
        let mut o: Vec<Unit> = Vec::new();
        let atoms = self.atoms.borrow();
        let mut seen = 0;
        for (n, it) in self.items.iter().enumerate() {
            let item = n as u32;
            let blank = Unit { item, from: 0, to: 0, w: 0.0, space: false, cut: false, hard: false };
            match it {
                Item::Text { style, text, glyphs, .. } => {
                    let nowrap = matches!(style.space, Space::NoWrap | Space::Pre);
                    let mut i = 0;
                    while i < glyphs.len() {
                        let at = glyphs[i].at;
                        let mut j = i;
                        let mut w = 0.0;
                        while j < glyphs.len() && glyphs[j].at == at {
                            w += glyphs[j].advance * style.font.size;
                            j += 1;
                        }
                        let end = glyphs.get(j).map_or(text.len(), |g| g.at as usize);
                        let c = text[at as usize..].chars().next().unwrap_or(' ');
                        let next = text[end.max(at as usize)..].chars().next();
                        let hard = c == '\n' && matches!(style.space, Space::Pre | Space::PreWrap);
                        let space = c == ' ' || hard;
                        let before = text[..at as usize].chars().next_back();
                        let cut = !nowrap && (space || style.anywhere && next.is_some() || breaks(before, c, next));
                        o.push(Unit { from: i as u32, to: j as u32, w: if hard { 0.0 } else { w + style.spacing }, space, cut, hard, ..blank });
                        i = j;
                    }
                }
                Item::Open { style, .. } => o.push(Unit { w: edge(style, true), ..blank }),
                Item::Close { style } => {
                    // La coupure permise à la fin du texte reste possible après la fermeture de son élément.
                    let last = o.last().copied();
                    o.push(Unit { w: edge(style, false), cut: last.is_some_and(|u| u.cut), space: last.is_some_and(|u| u.space) && edge(style, false) == 0.0, ..blank });
                }
                Item::Atom { .. } => {
                    let wrap = !matches!(self.root.space, Space::NoWrap | Space::Pre);
                    if wrap && let Some(l) = o.last_mut() {
                        l.cut = true;
                    }
                    o.push(Unit { w: atoms.get(seen).map_or(0.0, |a| a.w), cut: wrap, ..blank });
                    seen += 1;
                }
                Item::Break => o.push(Unit { hard: true, cut: true, space: true, ..blank }),
            }
        }
        o
    }

    /// Largeurs `(la plus petite, la plus grande)`.
    pub fn widths(&self) -> (f32, f32) {
        if let Some(s) = *self.sizes.borrow() {
            return s;
        }
        let (mut min, mut max, mut word, mut line, mut hang, mut whang) = (0f32, 0f32, 0f32, 0f32, 0f32, 0f32);
        for u in self.units.borrow().iter() {
            line += u.w;
            word += u.w;
            hang = if u.space { hang + u.w } else { 0.0 };
            whang = if u.space { whang + u.w } else { 0.0 };
            if u.hard {
                max = max.max(line - hang);
                (line, hang) = (0.0, 0.0);
            }
            if u.cut {
                min = min.max(word - whang);
                (word, whang) = (0.0, 0.0);
            }
        }
        // Un navigateur compte en 64es de pixel et arrondit la largeur d'un texte au-dessus.
        let up = |v: f32| (v * 64.0).ceil() / 64.0;
        let s = (up(min.max(word - whang)), up(max.max(line - hang)));
        *self.sizes.borrow_mut() = Some(s);
        s
    }

    /// Les fins de ligne pour une largeur : indices de la première unité de la ligne suivante.
    fn wrap(&self, max: f32) -> Vec<usize> {
        let units = self.units.borrow();
        let (mut ends, mut from, mut w, mut good) = (Vec::new(), 0, 0.0, None);
        let mut i = 0;
        while i < units.len() {
            let u = &units[i];
            w += u.w;
            if !u.space && w > max + 0.03 && i > from && let Some(g) = good.filter(|g| *g > from) {
                ends.push(g);
                from = g;
                w = 0.0;
                good = None;
                i = from;
                continue;
            }
            if u.cut {
                good = Some(i + 1);
            }
            if u.hard {
                ends.push(i + 1);
                from = i + 1;
                w = 0.0;
                good = None;
            }
            i += 1;
        }
        if from < units.len() || ends.is_empty() {
            ends.push(units.len());
        }
        ends
    }

    fn width_of(&self, a: usize, b: usize) -> f32 {
        let units = self.units.borrow();
        let mut e = b;
        while e > a && units[e - 1].space {
            e -= 1;
        }
        units[a..e].iter().map(|u| u.w).sum()
    }

    fn chosen(&self, max: f32) -> Vec<usize> {
        let ends = self.wrap(max);
        if ends.len() < 2 || self.units.borrow().iter().any(|u| u.hard) {
            return ends;
        }
        match self.root.wrap {
            Wrap::Normal => ends,
            // Des lignes de même longueur : la plus petite largeur qui garde le même nombre de lignes.
            Wrap::Balance if ends.len() <= 6 => {
                let (mut lo, mut hi) = (max / ends.len() as f32 * 0.5, max);
                while hi - lo > 0.5 {
                    let m = (lo + hi) / 2.0;
                    let e = self.wrap(m);
                    if e.len() <= ends.len() && self.fits(&e, m) { hi = m } else { lo = m }
                }
                self.wrap(hi)
            }
            Wrap::Balance => ends,
            Wrap::Pretty => self.pretty(ends, max),
        }
    }

    fn fits(&self, ends: &[usize], max: f32) -> bool {
        let mut a = 0;
        ends.iter().all(|b| {
            let ok = self.width_of(a, *b) <= max + 0.03;
            a = *b;
            ok
        })
    }

    /// Pas de mot seul sur la dernière ligne : les quatre dernières se partagent alors le texte autrement. Deux mots courts
    /// restent où ils sont, comme dans Chrome.
    fn pretty(&self, ends: Vec<usize>, max: f32) -> Vec<usize> {
        let n = ends.len();
        let start = |i: usize| if i == 0 { 0 } else { ends[i - 1] };
        let alone = !self.units.borrow()[start(n - 1)..ends[n - 1]].iter().any(|u| u.space);
        if !alone || self.width_of(start(n - 1), ends[n - 1]) >= max / 3.0 {
            return ends;
        }
        let first = n.saturating_sub(4);
        let (from, to) = (start(first), ends[n - 1]);
        let cuts: Vec<usize> = std::iter::once(from).chain((from..to - 1).filter(|i| self.units.borrow()[*i].cut).map(|i| i + 1)).chain([to]).collect();
        // Le meilleur partage : la somme des vides au carré, sauf la dernière ligne ; un mot seul coûte cher. À égalité, la
        // ligne la plus courte vient d'abord (400 textes comparés à Chrome).
        let m = cuts.len();
        let mut best = vec![(f32::INFINITY, 0usize, 0usize); m];
        best[0] = (0.0, 0, 0);
        for j in 1..m {
            for i in (0..j).rev() {
                let w = self.width_of(cuts[i], cuts[j]);
                if w > max + 0.03 {
                    break;
                }
                let gap = (max - w) / max;
                let last = j == m - 1;
                let word = || !self.units.borrow()[cuts[i]..cuts[j]].iter().any(|u| u.space);
                let cost = best[i].0 + if !last { gap * gap } else if word() { 100.0 } else { 0.0 };
                if cost <= best[j].0 + 1e-6 && best[i].0.is_finite() {
                    best[j] = (cost, i, best[i].2 + 1);
                }
            }
        }
        if !best[m - 1].0.is_finite() || best[m - 1].2 != n - first {
            return ends;
        }
        let mut tail = Vec::new();
        let mut j = m - 1;
        while j > 0 {
            tail.push(cuts[j]);
            j = best[j].1;
        }
        tail.reverse();
        ends[..first].iter().copied().chain(tail).collect()
    }

    /// Les lignes posées dans une largeur.
    pub fn lines(&self, max: f32) -> Rc<Lines> {
        let key = max.to_bits();
        if let Some((_, l)) = self.done.borrow().iter().find(|(k, _)| *k == key) {
            return l.clone();
        }
        let l = Rc::new(self.lay(max));
        self.done.borrow_mut().push((key, l.clone()));
        l
    }

    fn lay(&self, max: f32) -> Lines {
        let ends = if max.is_finite() { self.chosen(max) } else { self.wrap(f32::INFINITY) };
        let units = self.units.borrow();
        let atoms = self.atoms.borrow();
        let mut o = Lines::default();
        let strut = extents(&self.root);
        let (mut a, mut top) = (0, 0.0f32);
        let mut open: Vec<Rc<Computed>> = Vec::new();
        let mut atom_at = 0;
        for b in ends {
            let mut e = b;
            while e > a && units[e - 1].space {
                e -= 1;
            }
            let width: f32 = units[a..e].iter().map(|u| u.w).sum();
            let ellipsis = self.root.ellipsis && width > max + 0.03;
            let mut x = match self.root.align { TextAlign::Left => 0.0, TextAlign::Center => ((max - width) / 2.0).max(0.0), TextAlign::Right => (max - width).max(0.0) };
            if !max.is_finite() {
                x = 0.0;
            }
            let (mut up, mut down) = strut;
            for s in &open {
                let (u, d) = extents(s);
                (up, down) = (up.max(u), down.max(d));
            }
            let mut pieces: Vec<Piece> = Vec::new();
            // La place gardée pour « … ».
            let dots = if ellipsis { lettres::shape(&self.root.font, false, "…").iter().map(|g| g.advance).sum::<f32>() * self.root.font.size } else { 0.0 };
            for u in &units[a..e] {
                if ellipsis && x + u.w > max - dots + 0.03 {
                    pieces.push(Piece { item: u.item as usize, glyphs: (0, 0), x, w: dots, y: 0.0, dots: true });
                    break;
                }
                match &self.items[u.item as usize] {
                    Item::Text { style, .. } => {
                        let (au, ad) = extents(style);
                        let r = raise(style.valign, &self.root);
                        (up, down) = (up.max(au + r), down.max(ad - r));
                        match pieces.last_mut() {
                            Some(p) if p.item == u.item as usize && !p.dots => {
                                p.glyphs.1 = u.to;
                                p.w += u.w;
                            }
                            _ => pieces.push(Piece { item: u.item as usize, glyphs: (u.from, u.to), x, w: u.w, y: -r, dots: false }),
                        }
                    }
                    Item::Open { style, .. } => {
                        let (au, ad) = extents(style);
                        (up, down) = (up.max(au), down.max(ad));
                        open.push(style.clone());
                        pieces.push(Piece { item: u.item as usize, glyphs: (0, 0), x, w: u.w, y: 0.0, dots: false });
                    }
                    Item::Close { .. } => {
                        open.pop();
                        pieces.push(Piece { item: u.item as usize, glyphs: (0, 0), x, w: u.w, y: 0.0, dots: false });
                    }
                    Item::Atom { valign, .. } => {
                        let s = atoms.get(atom_at).copied().unwrap_or_default();
                        atom_at += 1;
                        let above = match valign {
                            Valign::Middle => s.h / 2.0 + lettres::x_height(&self.root.font) / 2.0,
                            Valign::Raise(r) => s.base + r,
                            Valign::Top => up,
                            Valign::Bottom => s.h - down,
                            Valign::Baseline => s.base,
                        };
                        (up, down) = (up.max(above), down.max(s.h - above));
                        pieces.push(Piece { item: u.item as usize, glyphs: (0, 0), x, w: u.w, y: -above, dots: false });
                    }
                    Item::Break => {}
                }
                x += u.w;
            }
            let base = top + up;
            pieces.iter_mut().for_each(|p| p.y += base);
            let height = up + down;
            o.lines.push(LineBox { top, height, base, pieces });
            o.width = o.width.max(width);
            top += height;
            a = b;
        }
        o.height = top;
        o
    }
}

fn text_item(style: Rc<Computed>, text: String, node: usize) -> Item {
    let glyphs = lettres::shape(&style.font, style.spacing != 0.0, &text);
    Item::Text { style, text: text.into(), glyphs, node }
}

/// Une espace en fin de paragraphe ne compte pas.
fn trim_end(items: &mut Vec<Item>) {
    for i in (0..items.len()).rev() {
        match &items[i] {
            Item::Text { style, text, node, .. } if !matches!(style.space, Space::Pre | Space::PreWrap) => {
                let t = text.trim_end_matches(' ');
                if t.len() == text.len() {
                    return;
                }
                let (style, t, node) = (style.clone(), t.to_string(), *node);
                if t.is_empty() {
                    items.remove(i);
                } else {
                    items[i] = text_item(style, t, node);
                    return;
                }
            }
            Item::Close { .. } | Item::Open { .. } => {}
            _ => return,
        }
    }
}

/// Hauteur d'une ligne de ce style : `(au-dessus, au-dessous)` de la ligne de base.
pub fn extents(s: &Computed) -> (f32, f32) {
    let (a, d) = lettres::metrics(&s.font);
    let lh = line_height(s);
    let lead = ((lh - (a + d)) / 2.0).floor();
    (a + lead, lh - a - lead)
}

pub fn line_height(s: &Computed) -> f32 {
    match s.line_height {
        LineHeight::Normal => { let (a, d) = lettres::metrics(&s.font); a + d }
        // En f64, comme Chrome : 1,06 × 50 fait 53, pas 52,98.
        LineHeight::Times(n) => ((n as f64 * 1e5).round() / 1e5 * s.font.size as f64 * 64.0 + 1e-6).floor() as f32 / 64.0,
        LineHeight::Px(v) => v,
    }
}

fn raise(v: Valign, _root: &Computed) -> f32 {
    if let Valign::Raise(r) = v { r } else { 0.0 }
}

fn edge(s: &Computed, left: bool) -> f32 {
    let l = &s.lay;
    let g = |v: taffy::CompactLength| if v.is_auto() { 0.0 } else { v.value() };
    if left {
        g(l.margin.left.into_raw()) + g(l.border.left.into_raw()) + g(l.padding.left.into_raw())
    } else {
        g(l.margin.right.into_raw()) + g(l.border.right.into_raw()) + g(l.padding.right.into_raw())
    }
}

/// Une ligne peut-elle finir après `c` ? (UAX 14, pour nos langues et les noms d'ordinateur)
fn breaks(before: Option<char>, c: char, next: Option<char>) -> bool {
    let Some(n) = next else { return false };
    if n == ' ' || matches!(n, '\u{A0}' | '\u{202F}' | ',' | '.' | ';' | ':' | '!' | '?' | ')' | ']' | '»' | '…' | '%' | '’' | '”' | '/') {
        return false;
    }
    match c {
        '-' | '\u{2010}' => before.is_some_and(|b| b.is_alphanumeric()) && n.is_alphabetic(),
        '–' | '—' => n != '—',
        '/' => n.is_alphabetic(),
        c if c as u32 >= 0x2E80 => n as u32 >= 0x2E80,
        _ => n == '—',
    }
}
