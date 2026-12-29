//! De l'arbre aux places : styles, boîtes, mise en page (flex, grille et blocs par `taffy`, paragraphes par
//! [`super::lignes`]).

use super::css::{Above, Decl, Live, Pseudo, Sheet, decls, forget_answers};
use super::dom::{Dom, Id, NONE, Name};
use super::lignes::{AtomSize, Flow, Item, Lines, Raw};
use super::style::{self, Computed, Disp, Len, Space, Units, calc_value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use taffy::prelude::*;
use taffy::{Cache, CacheTree, LayoutBlockContainer, LayoutContainingBlock, LayoutInput, LayoutOutput, LayoutPartialTree, RunMode, SizingMode, compute_block_layout, compute_cached_layout, compute_flexbox_layout, compute_grid_layout, compute_hidden_layout, compute_leaf_layout, compute_oof_layout, compute_root_layout};

/// L'écran : taille en pixels réels, pixels par point, mouvement réduit.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Screen {
    pub w: f32,
    pub h: f32,
    pub k: f32,
    pub reduced: bool,
}

pub enum Kind {
    Block,
    Flex,
    Grid,
    /// Un paragraphe.
    Flow(Rc<Flow>),
    /// Une image ou un dessin : sa taille propre, zéro si inconnue.
    Picture(f32, f32),
    /// Un curseur : les styles de sa piste et de son bouton.
    Slider(Rc<Computed>, Rc<Computed>),
    /// Une case, cochée ou non.
    Check(bool),
}

pub struct Bx {
    /// L'élément (ou `NONE` pour une boîte sans élément), et s'il s'agit de `::before` ou `::after`.
    pub node: Id,
    pub pseudo: Pseudo,
    pub style: Rc<Computed>,
    pub kind: Kind,
    pub kids: Vec<usize>,
    pub hoisted: Vec<usize>,
    pub parent: usize,
    /// La boîte qui la place.
    pub holder: usize,
    pub layout: Layout,
    pub x: f32,
    pub y: f32,
    pub lines: Option<Rc<Lines>>,
    /// Décalage du texte centré en hauteur (bouton, champ).
    pub inset_top: f32,
    /// Ce que [`Tree::stick`] a ajouté à sa place.
    pub nudge: f32,
    pub center: bool,
    cache: Cache,
    grid: taffy::DetailedLayoutInfo,
}

pub struct Tree {
    pub boxes: Vec<Bx>,
}

/// Une empreinte de 128 bits : assez pour servir de nom sans garder ce qu'elle résume.
#[derive(Clone, Copy)]
struct Print(u64, u64);
impl Print {
    fn new() -> Print {
        Print(0x9E37_79B9_7F4A_7C15, 0xC2B2_AE3D_27D4_EB4F)
    }
    fn add(&mut self, v: u64) {
        self.0 = (self.0 ^ v).wrapping_mul(0xFF51_AFD7_ED55_8CCD).rotate_left(31);
        self.1 = (self.1.rotate_left(27) ^ v).wrapping_mul(0x9FB2_1C65_1E98_DF25);
    }
    fn text(&mut self, t: &str) {
        t.as_bytes().chunks(8).for_each(|c| self.add(c.iter().fold(0, |a, b| a << 8 | *b as u64)));
        self.add(t.len() as u64 | 1 << 63);
    }
    fn get(self) -> u128 {
        let m = |v: u64| { let v = (v ^ v >> 33).wrapping_mul(0xC4CE_B9FE_1A85_EC53); v ^ v >> 29 };
        (m(self.0) as u128) << 64 | m(self.1) as u128
    }
}

/// Des clés qui sont déjà des empreintes : rien à y remuer.
#[derive(Default)]
struct Same(u64);
impl std::hash::Hasher for Same {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, b: &[u8]) {
        b.iter().for_each(|b| self.0 = self.0.rotate_left(8) ^ *b as u64);
    }
    fn write_u128(&mut self, v: u128) {
        self.0 = v as u64;
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = v;
    }
}
type Prints<K, V> = HashMap<K, V, std::hash::BuildHasherDefault<Same>>;

#[derive(Default)]
struct Memo {
    styles: Prints<u128, Rc<Computed>>,
    /// Les règles d'un élément qui ne dépendent que de lui et de ses ancêtres, par leur empreinte.
    rules: Prints<u128, Rc<[u32]>>,
    inline: HashMap<String, Rc<[Decl]>>,
    next: u32,
    screen: Option<Screen>,
    /// Dernière largeur connue d'un conteneur, d'après ses classes et celles d'au-dessus : la première passe tombe presque
    /// toujours juste.
    widths: Prints<u128, (f32, f32)>,
}

/// La feuille, et les valeurs déjà calculées d'une image à l'autre.
pub struct Styler {
    pub sheet: Sheet,
    memo: RefCell<Memo>,
    /// Ce que la feuille demande et que le moteur ne connaît pas (essais).
    pub unknown: RefCell<Vec<String>>,
}

impl Styler {
    pub fn new(css: &str) -> Styler {
        Styler { sheet: Sheet::parse(css), memo: RefCell::default(), unknown: RefCell::default() }
    }
}

/// Ce que le navigateur donne à chaque balise.
fn defaults(tag: &str) -> fn(&mut Computed) {
    fn block(c: &mut Computed) { c.disp = Disp::Block }
    fn none(c: &mut Computed) { c.disp = Disp::None }
    fn bold(c: &mut Computed) { c.font.weight = 700.0 }
    fn lean(c: &mut Computed) { c.font.slant = 14.0 }
    fn button(c: &mut Computed) {
        c.disp = Disp::InlineBlock;
        c.align = style::TextAlign::Center;
        c.lay.box_sizing = BoxSizing::BorderBox;
        plain(c);
    }
    // Un bouton et un champ ne prennent ni l'ombre, ni l'espacement, ni la casse du texte autour d'eux.
    fn plain(c: &mut Computed) {
        c.spacing = 0.0;
        c.case = style::Case::AsIs;
        c.text_shadow = Rc::from([]);
    }
    fn input(c: &mut Computed) {
        c.disp = Disp::InlineBlock;
        c.space = Space::Pre;
        plain(c);
        c.align = style::TextAlign::Left;
        c.lay.overflow = taffy::Point { x: taffy::Overflow::Clip, y: taffy::Overflow::Clip };
        let (x, y) = (LengthPercentage::length(2.0 * c.font.size / 16.0), LengthPercentage::length(1.0));
        c.lay.padding = taffy::Rect { left: x, right: x, top: y, bottom: y };
    }
    fn mono(c: &mut Computed) { c.font.mono = true }
    fn inline(_: &mut Computed) {}
    match tag {
        "div" | "p" | "section" | "header" | "footer" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "ul" | "ol" | "li" | "nav" | "dl" | "dd" | "dt" | "article" | "main" | "aside" | "form" | "figure" | "figcaption" | "html" | "body" | "racine" | "hr" | "fieldset" | "table" | "tr" | "tbody" | "thead" | "td" | "th" | "details" | "summary" | "blockquote" => block,
        "b" | "strong" => bold,
        "i" | "em" | "cite" => lean,
        "button" => button,
        "input" | "textarea" | "select" => input,
        "kbd" | "code" | "samp" => mono,
        "title" | "defs" | "clipPath" | "linearGradient" | "radialGradient" | "template" | "head" | "option" => none,
        _ => inline,
    }
}

struct Build<'a> {
    s: &'a Styler,
    d: &'a Dom,
    live: &'a Live,
    screen: Screen,
    /// Taille connue de chaque conteneur.
    sizes: &'a HashMap<Id, (f32, f32)>,
    styles: Vec<Option<Rc<Computed>>>,
    boxes: Vec<Bx>,
    above: &'a [Above],
    /// Chaque élément et ses ancêtres, en une empreinte : ce que les sélecteurs en lisent.
    lines: &'a [Print],
    /// L'empreinte de tout ce qui décide des places.
    print: u64,
    picture: &'a dyn Fn(&str) -> Option<(f32, f32)>,
    /// La classe `sr` : pour un lecteur d'écran seulement.
    sr: Name,
}

pub struct Page {
    print: u64,
    pub tree: Tree,
    pub styles: Vec<Option<Rc<Computed>>>,
}

/// Met un écran en page. `picture` donne la taille d'une image par son nom.
pub fn lay(s: &Styler, d: &Dom, live: &Live, screen: Screen, picture: &dyn Fn(&str) -> Option<(f32, f32)>, before: Option<&Page>) -> Page {
    forget_answers();
    // Les parents viennent toujours avant leurs enfants.
    let mut below: Vec<Option<Above>> = vec![None; d.nodes.len()];
    let mut above: Vec<Above> = Vec::with_capacity(d.nodes.len());
    for x in &d.nodes {
        above.push(match x.parent { NONE => s.sheet.top(), p => below[p].get_or_insert_with(|| s.sheet.under(&above[p], &d.nodes[p])).clone() });
    }
    let mut lines: Vec<Print> = Vec::with_capacity(d.nodes.len());
    for x in &d.nodes {
        let mut p = if x.parent == NONE { Print::new() } else { lines[x.parent] };
        if !x.is_text() {
            p.add(x.kind as u64 | 1 << 40);
            x.classes.iter().for_each(|c| p.add(*c as u64));
            x.attrs.iter().filter(|a| s.sheet.asks(&a.0)).for_each(|(k, v)| { p.text(k); p.text(v) });
        }
        lines.push(p);
    }
    {
        let mut m = s.memo.borrow_mut();
        if m.rules.len() > 20000 { m.rules.clear() }
        if m.screen != Some(screen) || m.styles.len() > 6000 || m.inline.len() > 4000 || m.widths.len() > 2000 {
            m.styles.clear();
            m.inline.clear();
            m.widths.clear();
            m.screen = Some(screen);
        }
    }
    let class_key = |n: Id| {
        let (mut k, mut n) = (Print::new(), n);
        for _ in 0..4 {
            if n == NONE { break }
            d.nodes[n].classes.iter().for_each(|c| k.add(*c as u64));
            k.add(u64::MAX);
            n = d.nodes[n].parent;
        }
        k.get()
    };
    let mut sizes: HashMap<Id, (f32, f32)> = HashMap::new();
    {
        let m = s.memo.borrow();
        if !m.widths.is_empty() {
            for i in d.nodes.iter().enumerate().filter(|(_, n)| !n.classes.is_empty()).map(|n| n.0) {
                if let Some(w) = m.widths.get(&class_key(i)) { sizes.insert(i, *w); }
            }
        }
    }
    let sr = super::dom::name("sr");
    let mut pass = 0;
    loop {
        super::step!(Cascade);
        let mut b = Build { s, d, live, screen, sizes: &sizes, styles: vec![None; d.nodes.len()], boxes: Vec::new(), above: &above, lines: &lines, print: 0, picture, sr };
        let root = Rc::new(Computed::root(screen.k));
        b.styles[0] = Some(root.clone());
        b.boxes.push(Bx::new(0, Pseudo::None, Rc::new(Computed { disp: Disp::Block, lay: Style { display: Display::Block, position: Position::Relative, size: taffy::Size { width: Dimension::length(screen.w), height: Dimension::length(screen.h) }, ..Style::DEFAULT }, ..(*root).clone() }), Kind::Block, 0));
        b.kids(0, 0);
        super::step!(Layout);
        let print = b.print;
        let mut tree = Tree { boxes: b.boxes };
        let styles = b.styles;
        // Rien n'a bougé depuis l'image d'avant (un survol, une couleur) : les places sont déjà connues.
        if let Some(p) = before.filter(|p| p.print == print && p.tree.boxes.len() == tree.boxes.len()) {
            for (x, y) in tree.boxes.iter_mut().zip(&p.tree.boxes) {
                (x.layout, x.x, x.y, x.lines, x.inset_top, x.holder, x.nudge) = (y.layout, y.x, y.y, y.lines.clone(), y.inset_top, y.holder, y.nudge);
                x.hoisted.clone_from(&y.hoisted);
            }
            return Page { print, tree, styles };
        }
        compute_root_layout(&mut tree, NodeId::from(0usize), taffy::Size { width: AvailableSpace::Definite(screen.w), height: AvailableSpace::Definite(screen.h) });
        tree.place(0, 0.0, 0.0);
        // Un conteneur n'a pas la taille prévue : tout ce qui s'y rapporte est à refaire.
        let mut moved = false;
        for x in &tree.boxes {
            if x.style.container.is_some() && x.node != NONE && x.pseudo == Pseudo::None {
                let now = x.content();
                let was = sizes.insert(x.node, now);
                moved |= was.is_none_or(|w| (w.0 - now.0).abs() > 0.02 || (w.1 - now.1).abs() > 0.02);
                s.memo.borrow_mut().widths.insert(class_key(x.node), now);
            }
        }
        pass += 1;
        if !moved || pass == 4 {
            return Page { print, tree, styles };
        }
    }
}

impl Bx {
    fn new(node: Id, pseudo: Pseudo, style: Rc<Computed>, kind: Kind, parent: usize) -> Bx {
        Bx { node, pseudo, style, kind, kids: Vec::new(), hoisted: Vec::new(), parent, holder: 0, layout: Layout::new(), x: 0.0, y: 0.0, lines: None, nudge: 0.0, inset_top: 0.0, center: false, cache: Cache::new(), grid: taffy::DetailedLayoutInfo::None }
    }
    fn turned(&self) -> bool {
        self.style.rotate != 0.0 || self.style.transform.iter().any(|t| matches!(t, style::Transform::Rotate(_)))
    }
    pub fn w(&self) -> f32 {
        self.layout.size.width
    }
    pub fn h(&self) -> f32 {
        self.layout.size.height
    }
    /// L'intérieur, marges intérieures ôtées.
    pub fn content(&self) -> (f32, f32) {
        let l = &self.layout;
        (l.size.width - l.padding.left - l.padding.right - l.border.left - l.border.right, l.size.height - l.padding.top - l.padding.bottom - l.border.top - l.border.bottom)
    }
    /// De combien l'intérieur peut défiler, en pixels entiers : la hauteur du contenu moins celle de la zone, chacune
    /// arrondie, comme dans un navigateur.
    pub fn reach(&self) -> (f32, f32) {
        let (w, h) = self.overflow();
        let b = &self.layout.border;
        let (x, y) = (self.w() - b.left - b.right, self.h() - b.top - b.bottom);
        ((x + w).round() - x.round(), (y + h).round() - y.round())
    }
    /// De combien l'intérieur dépasse : `(en largeur, en hauteur)`.
    /// Le bas de ce qu'un élément contient : la fin de la page, s'il défile.
    pub fn floor(&self) -> f32 {
        if self.style.lay.overflow.y == taffy::Overflow::Scroll { self.y + self.layout.border.top + self.layout.scrollable_overflow_rect.bottom() } else { self.y + self.h() - self.layout.padding.bottom }
    }
    pub fn overflow(&self) -> (f32, f32) {
        let r = &self.layout.scrollable_overflow_rect;
        let (w, h) = (self.w() - self.layout.border.left - self.layout.border.right, self.h() - self.layout.border.top - self.layout.border.bottom);
        // La page moins la fenêtre, chacune arrondie au pixel, comme dans un navigateur.
        ((r.right().round() - w.round()).max(0.0), (r.bottom().round() - h.round()).max(0.0))
    }
}

impl Build<'_> {
    fn container(&self, mut n: Id, name: &str) -> Option<(f32, f32)> {
        while n != NONE {
            if self.styles[n].as_ref().and_then(|s| s.container.as_deref()).is_some_and(|c| name.is_empty() || c == name) {
                return Some(self.sizes.get(&n).copied().unwrap_or((self.screen.w, self.screen.h)));
            }
            n = self.d.nodes[n].parent;
        }
        None
    }

    fn style(&self, n: Id, parent: &Rc<Computed>, pseudo: Pseudo) -> Rc<Computed> {
        let x = &self.d.nodes[n];
        let up = if pseudo == Pseudo::None { x.parent } else { n };
        let mut found = Vec::new();
        let mut key = self.lines[n];
        key.add(pseudo as u64);
        let sheet = &self.s.sheet;
        let known = self.s.memo.borrow().rules.get(&key.get()).cloned();
        match known {
            Some(l) => found.extend_from_slice(&l),
            None => {
                sheet.find(self.d, n, pseudo, self.live, &self.above[n], false, &mut found);
                self.s.memo.borrow_mut().rules.insert(key.get(), found.as_slice().into());
            }
        }
        sheet.find(self.d, n, pseudo, self.live, &self.above[n], true, &mut found);
        sheet.sort(&mut found);
        let k = self.screen.k;
        found.retain(|i| {
            self.s.sheet.rules[*i as usize].when.iter().all(|(who, c)| match who {
                None => c.holds(self.screen.w / k, self.screen.h / k, self.screen.reduced),
                Some(name) => self.container(up, name).is_some_and(|(w, h)| c.holds(w / k, h / k, self.screen.reduced)),
            })
        });
        let cq = self.container(up, "").map_or(self.screen.w, |c| c.0);
        let inline = if pseudo == Pseudo::None { x.attr("style").unwrap_or("") } else { "" };
        // Les dessins portent des attributs qui valent des styles.
        let styled = |a: &str| matches!(a, "fill" | "stroke" | "stroke-width" | "stroke-linecap" | "stroke-linejoin" | "stroke-dasharray" | "stroke-dashoffset" | "opacity" | "fill-opacity" | "text-anchor") || a.starts_with("font-");
        let hidden = pseudo == Pseudo::None && x.attr("hidden").is_some();
        let attrs = || x.attrs.iter().filter(|(a, _)| pseudo == Pseudo::None && styled(a));
        let mut key = Print::new();
        key.add((parent.id as u64) << 32 | x.kind as u64);
        key.add((cq.to_bits() as u64) << 32 | (hidden as u64) << 8 | pseudo as u64);
        found.iter().for_each(|i| key.add(*i as u64));
        for (a, v) in attrs() {
            key.text(a);
            key.text(v);
        }
        key.text(inline);
        let key = key.get();
        if let Some(c) = self.s.memo.borrow().styles.get(&key) {
            return c.clone();
        }
        let mut own = String::new();
        if hidden { own.push_str("display:none;") }
        for (a, v) in attrs() { own.push_str(&format!("{a}:{v};")) }
        let cached = |t: &str| self.s.memo.borrow_mut().inline.entry(t.to_string()).or_insert_with(|| decls(t)).clone();
        let (own, inline) = (cached(&own), cached(inline));
        let rules: Vec<&Decl> = found.iter().flat_map(|i| self.s.sheet.rules[*i as usize].decls.iter()).collect();
        let all: Vec<&Decl> = own.iter().chain(rules.iter().copied().filter(|d| !d.important)).chain(inline.iter().filter(|d| !d.important)).chain(rules.iter().copied().filter(|d| d.important)).chain(inline.iter().filter(|d| d.important)).collect();
        let units = Units { k, em: parent.font.size, ch: 0.5 * parent.font.size, cqw: cq / 100.0, vw: self.screen.w / 100.0, vh: self.screen.h / 100.0 };
        let mut unknown = Vec::new();
        let mut c = style::compute(parent, if pseudo == Pseudo::None { defaults(&x.tag) } else { |_| {} }, &all, units, &mut unknown);
        if !unknown.is_empty() {
            let mut u = self.s.unknown.borrow_mut();
            unknown.into_iter().for_each(|x| if !u.contains(&x) { u.push(x) });
        }
        if matches!(c.lay.position, Position::Absolute | Position::Fixed) || matches!(parent.disp, Disp::Flex | Disp::InlineFlex | Disp::Grid | Disp::InlineGrid) {
            c.disp = match c.disp { Disp::Inline | Disp::InlineBlock => Disp::Block, Disp::InlineFlex => Disp::Flex, Disp::InlineGrid => Disp::Grid, d => d };
        }
        c.lay.display = match c.disp { Disp::None => Display::None, Disp::Flex | Disp::InlineFlex => Display::Flex, Disp::Grid | Disp::InlineGrid => Display::Grid, Disp::InlineBlock => Display::FlowRoot, _ => Display::Block };
        c.lay.item_is_replaced = matches!(x.tag.as_str(), "img" | "svg" | "canvas") && pseudo == Pseudo::None;
        // Un bouton prend la largeur de son contenu, même mis en bloc.
        if x.tag == "button" && pseudo == Pseudo::None && !matches!(parent.disp, Disp::Flex | Disp::InlineFlex | Disp::Grid | Disp::InlineGrid) && c.lay.size.width.into_raw().is_auto() {
            c.lay.size.width = Dimension::fit_content();
        }
        // `width:100%` d'une image ne pousse pas la colonne qui la contient.
        c.lay.item_is_compressible_replaced = c.lay.item_is_replaced;
        let mut m = self.s.memo.borrow_mut();
        m.next += 1;
        c.id = m.next;
        c.seal();
        let c = Rc::new(c);
        m.styles.insert(key, c.clone());
        c
    }

    /// Les enfants d'un élément, textes et `::before`, `::after` compris.
    fn list(&mut self, n: Id, parent: &Rc<Computed>) -> Vec<Child> {
        let mut o = Vec::new();
        let pseudo = |b: &Self, p: Pseudo| {
            let c = b.style(n, parent, p);
            (c.content.is_some() && c.disp != Disp::None).then_some(Child { node: n, pseudo: p, style: c, text: None })
        };
        o.extend(pseudo(self, Pseudo::Before));
        let d = self.d;
        for &k in &d.nodes[n].kids {
            if d.nodes[k].is_text() {
                o.push(Child { node: k, pseudo: Pseudo::None, style: parent.clone(), text: Some(d.nodes[k].text.clone()) });
                continue;
            }
            // Pour un lecteur d'écran seulement.
            if d.nodes[k].classes.contains(&self.sr) {
                continue;
            }
            let c = self.style(k, parent, Pseudo::None);
            self.styles[k] = Some(c.clone());
            match c.disp {
                Disp::None => {}
                Disp::Contents => o.extend(self.list(k, &c)),
                _ => o.push(Child { node: k, pseudo: Pseudo::None, style: c, text: None }),
            }
        }
        o.extend(pseudo(self, Pseudo::After));
        if matches!(parent.disp, Disp::Flex | Disp::InlineFlex | Disp::Grid | Disp::InlineGrid) && o.iter().any(|c| c.text.is_none() && c.style.order != 0) {
            o.sort_by_key(|c| if c.text.is_some() { 0 } else { c.style.order });
        }
        o
    }

    fn mark(&mut self, v: u64) {
        self.print = (self.print.rotate_left(5) ^ v).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }

    fn mark_text(&mut self, t: &str) {
        t.as_bytes().chunks(8).for_each(|c| self.mark(c.iter().fold(0, |a, b| a << 8 | *b as u64)));
        self.mark(t.len() as u64);
    }

    fn add(&mut self, c: &Child, parent: usize) -> usize {
        self.mark(c.style.shape);
        self.mark((c.node as u64) << 20 | parent as u64);
        let tag = if c.pseudo == Pseudo::None { self.d.nodes[c.node].tag.as_str() } else { "" };
        let kind = match tag {
            "img" => { let s = (self.picture)(self.d.nodes[c.node].attr("src").unwrap_or("")).unwrap_or((0.0, 0.0)); Kind::Picture(s.0 * self.screen.k, s.1 * self.screen.k) }
            "svg" => {
                let x = &self.d.nodes[c.node];
                let a = |n: &str| x.attr(n).and_then(|v| v.trim_end_matches("px").parse::<f32>().ok());
                let v: Vec<f32> = x.attr("viewBox").map(|v| v.split([' ', ',']).filter_map(|n| n.parse().ok()).collect()).unwrap_or_default();
                let (vw, vh) = (v.get(2).copied().unwrap_or(300.0), v.get(3).copied().unwrap_or(150.0));
                let (w, h) = (a("width"), a("height"));
                let (w, h) = match (w, h) { (Some(w), Some(h)) => (w, h), (Some(w), None) => (w, w * vh / vw), (None, Some(h)) => (h * vw / vh, h), _ => (vw, vh) };
                Kind::Picture(w * self.screen.k, h * self.screen.k)
            }
            "canvas" => Kind::Picture(0.0, 0.0),
            _ => match c.style.disp { Disp::Flex | Disp::InlineFlex => Kind::Flex, Disp::Grid | Disp::InlineGrid => Kind::Grid, _ => Kind::Block },
        };
        if let Kind::Picture(w, h) = kind {
            self.mark((w.to_bits() as u64) << 32 | h.to_bits() as u64);
        }
        let picture = matches!(kind, Kind::Picture(..));
        let mut b = Bx::new(c.node, c.pseudo, c.style.clone(), kind, parent);
        b.center = matches!(tag, "button" | "input" | "select") && matches!(c.style.disp, Disp::Block | Disp::InlineBlock);
        if b.center {
            Rc::make_mut(&mut b.style).lay.align_content = AlignContent::CENTER;
        }
        if let Kind::Picture(w, h) = b.kind && w > 0.0 && h > 0.0 && c.style.lay.aspect_ratio.is_none() && (c.style.lay.size.width.into_raw().is_auto() || c.style.lay.size.height.into_raw().is_auto()) {
            // Une image garde ses proportions, même quand sa largeur est bornée.
            Rc::make_mut(&mut b.style).lay.aspect_ratio = Some(w / h);
        }
        let i = self.boxes.len();
        self.boxes.push(b);
        if tag == "input" || tag == "textarea" {
            self.field(c, i);
        } else if c.pseudo != Pseudo::None {
            let t = c.style.content.as_deref().unwrap_or("");
            self.mark_text(t);
            if !t.is_empty() {
                let f = Flow::new(c.style.clone(), vec![Raw::Text(c.style.clone(), t.to_string(), c.node)]);
                match self.boxes[i].kind {
                    Kind::Block => self.boxes[i].kind = Kind::Flow(Rc::new(f)),
                    _ => { self.anonymous(i, &c.style, f); }
                }
            }
        } else if !picture {
            self.kids(c.node, i);
        } else if tag == "svg" {
            self.drawing(c.node, &c.style);
        }
        i
    }

    /// Les traits d'un dessin ont leur style, sans boîte.
    fn drawing(&mut self, n: Id, up: &Rc<Computed>) {
        let kids: Vec<Id> = self.d.elements(n).collect();
        for k in kids {
            let c = self.style(k, up, Pseudo::None);
            self.styles[k] = Some(c.clone());
            self.drawing(k, &c);
        }
    }

    /// Un champ : sa valeur, sinon son exemple.
    fn field(&mut self, c: &Child, i: usize) {
        let x = &self.d.nodes[c.node];
        if x.attr("type") == Some("range") {
            // Ni marge intérieure, contrairement à un champ de texte.
            if !self.s.sheet.rules.is_empty() {
                let l = &mut Rc::make_mut(&mut self.boxes[i].style).lay;
                l.padding = taffy::Rect::zero();
            }
            self.boxes[i].kind = Kind::Slider(self.style(c.node, &c.style, Pseudo::Track), self.style(c.node, &c.style, Pseudo::Thumb));
            return;
        }
        if matches!(x.attr("type"), Some("checkbox" | "radio")) {
            self.boxes[i].kind = Kind::Check(x.attr("checked").is_some());
            return;
        }
        let v = x.attr("data-valeur").filter(|v| !v.is_empty());
        let (text, style) = match v {
            Some(v) => (if x.attr("type") == Some("password") { "•".repeat(v.chars().count()) } else { v.to_string() }, c.style.clone()),
            None => (x.attr("placeholder").unwrap_or("").to_string(), self.style(c.node, &c.style, Pseudo::Placeholder)),
        };
        self.mark_text(&text);
        let mut root = (*c.style).clone();
        root.line_height = style::LineHeight::Normal;
        let mut inner = (*style).clone();
        inner.line_height = style::LineHeight::Normal;
        self.boxes[i].kind = Kind::Flow(Rc::new(Flow::new(Rc::new(root), vec![Raw::Text(Rc::new(inner), text, c.node)])));
    }

    fn anonymous(&mut self, parent: usize, up: &Rc<Computed>, f: Flow) -> usize {
        let mut s = up.inherit();
        s.disp = Disp::Block;
        s.ellipsis = up.ellipsis;
        s.lay.display = Display::Block;
        let i = self.boxes.len();
        self.boxes.push(Bx::new(NONE, Pseudo::None, Rc::new(s), Kind::Flow(Rc::new(f)), parent));
        self.boxes[parent].kids.push(i);
        i
    }

    fn kids(&mut self, n: Id, at: usize) {
        let up = if at == 0 { self.styles[0].clone().unwrap() } else { self.boxes[at].style.clone() };
        let list = self.list(n, &up);
        let blank = |c: &Child| c.text.as_deref().is_some_and(|t| t.chars().all(|c| c.is_ascii_whitespace())) && !matches!(up.space, Space::Pre | Space::PreWrap);
        if matches!(self.boxes[at].kind, Kind::Flex | Kind::Grid) {
            for c in &list {
                if let Some(t) = &c.text {
                    if !blank(c) {
                        self.mark_text(t);
                        self.anonymous(at, &up, Flow::new(up.clone(), vec![Raw::Text(up.clone(), t.clone(), c.node)]));
                    }
                } else {
                    let k = self.add(c, at);
                    self.boxes[at].kids.push(k);
                }
            }
            return;
        }
        let in_line = |c: &Child| c.text.is_some() || matches!(c.style.disp, Disp::Inline | Disp::InlineBlock | Disp::InlineFlex | Disp::InlineGrid);
        if list.iter().all(in_line) {
            if list.iter().all(blank) {
                return;
            }
            // Une ligne de textes et d'éléments en ligne.
            let raw = self.inline(&list, at);
            self.boxes[at].kind = Kind::Flow(Rc::new(Flow::new(up, raw)));
            return;
        }
        let mut run: Vec<Child> = Vec::new();
        for c in list {
            if in_line(&c) {
                run.push(c);
                continue;
            }
            self.run(&mut run, at, &up);
            let k = self.add(&c, at);
            self.boxes[at].kids.push(k);
        }
        self.run(&mut run, at, &up);
    }

    fn run(&mut self, run: &mut Vec<Child>, at: usize, up: &Rc<Computed>) {
        let list = std::mem::take(run);
        if list.iter().all(|c| c.text.as_deref().is_some_and(|t| t.trim_matches([' ', '\n', '\t']).is_empty())) {
            return;
        }
        let i = self.boxes.len();
        let mut s = up.inherit();
        s.disp = Disp::Block;
        s.ellipsis = up.ellipsis;
        s.lay.display = Display::Block;
        let s = Rc::new(s);
        self.boxes.push(Bx::new(NONE, Pseudo::None, s.clone(), Kind::Block, at));
        self.boxes[at].kids.push(i);
        let raw = self.inline(&list, i);
        self.boxes[i].kind = Kind::Flow(Rc::new(Flow::new(s, raw)));
    }

    /// Les éléments en ligne, mis à plat.
    fn inline(&mut self, list: &[Child], at: usize) -> Vec<Raw> {
        let mut o = Vec::new();
        for c in list {
            if let Some(t) = &c.text {
                self.mark_text(t);
                o.push(Raw::Text(c.style.clone(), t.clone(), c.node));
                continue;
            }
            if self.d.nodes[c.node].tag == "br" && c.pseudo == Pseudo::None {
                self.mark(7);
                o.push(Raw::Item(Item::Break));
                continue;
            }
            let replaced = c.pseudo == Pseudo::None && matches!(self.d.nodes[c.node].tag.as_str(), "img" | "svg" | "input");
            if c.style.disp == Disp::Inline && !replaced {
                let inner = if c.pseudo != Pseudo::None { vec![Child { node: c.node, pseudo: Pseudo::None, style: c.style.clone(), text: Some(c.style.content.as_deref().unwrap_or("").to_string()) }] } else { self.list(c.node, &c.style) };
                if inner.iter().all(|k| k.text.is_some() || matches!(k.style.disp, Disp::Inline | Disp::InlineBlock | Disp::InlineFlex | Disp::InlineGrid) && !matches!(k.style.lay.position, Position::Absolute | Position::Fixed)) && !c.style.moved() {
                    self.mark(c.style.shape);
                    o.push(Raw::Item(Item::Open { style: c.style.clone(), node: if c.pseudo == Pseudo::None { c.node } else { NONE } }));
                    o.extend(self.inline(&inner, at));
                    o.push(Raw::Item(Item::Close { style: c.style.clone() }));
                    continue;
                }
                // Un élément en ligne qui contient un bloc ou un élément placé se comporte comme une boîte.
                let mut s = (*c.style).clone();
                s.disp = Disp::InlineBlock;
                s.lay.display = Display::FlowRoot;
                let k = self.add(&Child { style: Rc::new(s), ..c.clone() }, at);
                self.boxes[at].kids.push(k);
                o.push(Raw::Item(Item::Atom { tag: k, valign: c.style.valign, style: c.style.clone() }));
                continue;
            }
            let k = self.add(c, at);
            self.boxes[at].kids.push(k);
            o.push(Raw::Item(Item::Atom { tag: k, valign: c.style.valign, style: c.style.clone() }));
        }
        o
    }
}

#[derive(Clone)]
struct Child {
    node: Id,
    pseudo: Pseudo,
    style: Rc<Computed>,
    text: Option<String>,
}

impl Tree {
    fn at(&self, n: NodeId) -> &Bx {
        &self.boxes[usize::from(n)]
    }

    /// Des places relatives aux places dans l'écran.
    fn place(&mut self, i: usize, x: f32, y: f32) {
        (self.boxes[i].x, self.boxes[i].y) = (x, y);
        let kids: Vec<usize> = self.boxes[i].kids.iter().copied().filter(|k| !matches!(self.boxes[*k].style.lay.position, Position::Absolute | Position::Fixed)).chain(self.boxes[i].hoisted.iter().copied()).collect();
        for k in kids {
            let l = self.boxes[k].layout.location;
            self.boxes[k].holder = i;
            let (x, y) = (x + l.x, y + l.y);
            // Ce qui tourne se pose d'abord sur un pixel : un navigateur ne garde pas la fraction au-delà.
            if self.boxes[k].turned() { self.place(k, x.round(), y.round()) } else { self.place(k, x, y) }
        }
    }

    /// Un élément collé avance d'une longueur qui n'est pas ronde : cette poussière s'ajoute à la place de tout ce qu'il
    /// contient, comme dans un navigateur, et le reste du chemin se fait en pixels entiers.
    pub fn stick(&mut self, scrolled: impl Fn(&Bx) -> f32) {
        for i in 0..self.boxes.len() {
            if !self.boxes[i].style.sticky { continue }
            let b = &self.boxes[i];
            let mut z = b.parent;
            while z != 0 && self.boxes[z].style.lay.overflow.y != taffy::Overflow::Scroll { z = self.boxes[z].parent }
            let (s, p) = (&self.boxes[z], &self.boxes[b.holder]);
            let y = b.y - b.nudge;
            let room = (p.floor() - y - b.h()).max(0.0);
            let scroll = scrolled(s);
            let off = if scroll > 0.0 { ((s.y + s.layout.border.top).round() + s.layout.padding.top + scroll + b.style.stick_top - y).clamp(0.0, room) } else { 0.0 };
            let d = off - off.round() - b.nudge;
            self.boxes[i].nudge += d;
            if d != 0.0 { self.shift(i, d) }
        }
    }
    fn shift(&mut self, i: usize, d: f32) {
        self.boxes[i].y += d;
        let kids: Vec<usize> = self.boxes[i].kids.iter().copied().filter(|k| !matches!(self.boxes[*k].style.lay.position, Position::Absolute | Position::Fixed)).chain(self.boxes[i].hoisted.iter().copied()).collect();
        for k in kids {
            // Ce qui tourne reste sur un pixel.
            let d = if self.boxes[k].turned() { (self.boxes[i].y + self.boxes[k].layout.location.y).round() - self.boxes[k].y } else { d };
            self.shift(k, d)
        }
    }

    fn compute(&mut self, node: NodeId, inputs: LayoutInput, ctx: Option<&mut taffy::BlockContext<'_>>) -> LayoutOutput {
        if inputs.run_mode == RunMode::PerformHiddenLayout {
            return compute_hidden_layout(self, node);
        }
        compute_cached_layout(self, node, inputs, |t, node, inputs| {
            let b = t.at(node);
            let mut out = match (&b.kind, b.kids.is_empty()) {
                (Kind::Flow(f), _) => { let f = f.clone(); t.flow(node, &f, inputs) }
                (Kind::Picture(w, h), _) => {
                    let (w, h) = (*w, *h);
                    let mut o = compute_leaf_layout(inputs, &b.style.lay, calc_value, |known, _| match (known.width, known.height) {
                        (Some(w), Some(h)) => taffy::Size { width: w, height: h },
                        (Some(k), None) => taffy::Size { width: k, height: if w > 0.0 { k * h / w } else { h } },
                        (None, Some(k)) => taffy::Size { width: if h > 0.0 { k * w / h } else { w }, height: k },
                        _ => taffy::Size { width: w, height: h },
                    });
                    // Une image ne déborde pas de son cadre, quelle que soit sa taille d'origine.
                    o.scrollable_overflow_rect = (taffy::Rect { left: 0.0, top: 0.0, right: o.size.width, bottom: o.size.height }, taffy::Point { x: false, y: false }).into();
                    o
                }
                (_, true) => compute_leaf_layout(inputs, &b.style.lay, calc_value, |_, _| taffy::Size::ZERO),
                (Kind::Flex | Kind::Slider(..) | Kind::Check(_), _) => {
                    let free = matches!(b.style.lay.position, Position::Absolute | Position::Fixed) && inputs.known_dimensions.width.is_none();
                    let out = compute_flexbox_layout(t, node, inputs);
                    match inputs.available_space.width {
                        // Une rangée posée à part, plus longue que la place qui lui reste : elle s'y replie, sans descendre
                        // sous ses mots les plus longs.
                        AvailableSpace::Definite(room) if free && out.size.width > room => {
                            let least = compute_flexbox_layout(t, node, LayoutInput { available_space: taffy::Size { width: AvailableSpace::MinContent, ..inputs.available_space }, ..inputs }).size.width;
                            compute_flexbox_layout(t, node, LayoutInput { known_dimensions: taffy::Size { width: Some(room.max(least)), ..inputs.known_dimensions }, ..inputs })
                        }
                        _ => out,
                    }
                }
                (Kind::Grid, _) => compute_grid_layout(t, node, inputs),
                (Kind::Block, _) => { let c = if b.style.lay.display == Display::FlowRoot || b.center { None } else { ctx }; compute_block_layout(t, node, inputs, c) }
            };
            if inputs.run_mode == RunMode::PerformLayout {
                compute_oof_layout(t, node, &mut out);
            }
            out
        })
    }

    fn flow(&mut self, node: NodeId, f: &Rc<Flow>, inputs: LayoutInput) -> LayoutOutput {
        let i = usize::from(node);
        let kids = self.boxes[i].kids.clone();
        let mut atoms = Vec::new();
        for &k in &kids {
            let m = self.boxes[k].style.lay.margin;
            let g = |v: LengthPercentageAuto| { let v = v.into_raw(); if v.is_auto() { 0.0 } else { v.value() } };
            let ask = LayoutInput { run_mode: RunMode::PerformLayout, sizing_mode: SizingMode::InherentSize, known_dimensions: taffy::Size::NONE, parent_size: inputs.parent_size, available_space: taffy::Size { width: AvailableSpace::MaxContent, height: AvailableSpace::MaxContent }, ..inputs };
            let o = self.compute(NodeId::from(k), ask, None);
            let empty = matches!(&self.boxes[k].kind, Kind::Block | Kind::Picture(..)) && self.boxes[k].kids.is_empty();
            let base = if empty { o.size.height + g(m.bottom) } else { o.baselines.last.or(o.baselines.first).unwrap_or(o.size.height + g(m.bottom)) };
            atoms.push(AtomSize { w: o.size.width + g(m.left) + g(m.right), h: o.size.height + g(m.top) + g(m.bottom), base: base + g(m.top) });
        }
        f.set_atoms(atoms);
        let style = self.boxes[i].style.clone();
        let (min, max) = f.widths();
        let mut out = compute_leaf_layout(inputs, &style.lay, calc_value, |known, avail| {
            let w = known.width.unwrap_or(match avail.width { AvailableSpace::Definite(w) => max.min(w.max(min)), AvailableSpace::MinContent => min, AvailableSpace::MaxContent => max });
            let l = f.lines(w);
            taffy::Size { width: known.width.unwrap_or(if l.lines.len() > 1 && matches!(avail.width, AvailableSpace::Definite(_)) { w } else { w }), height: known.height.unwrap_or(l.height) }
        });
        let basis = inputs.parent_size.width.unwrap_or(0.0);
        let r = |v: LengthPercentage| raw(v.into_raw(), basis);
        let (p, b) = (&style.lay.padding, &style.lay.border);
        let (left, top) = (r(p.left) + r(b.left), r(p.top) + r(b.top));
        let lines = f.lines((out.size.width - left - r(p.right) - r(b.right)).max(0.0));
        let room = out.size.height - top - r(p.bottom) - r(b.bottom);
        let down = if self.boxes[i].center { (room - lines.height) / 2.0 } else { 0.0 };
        out.baselines.first = lines.lines.first().map(|l| top + down + l.base);
        out.baselines.last = lines.lines.last().map(|l| top + down + l.base);
        if inputs.run_mode == RunMode::PerformLayout {
            for l in &lines.lines {
                for p in &l.pieces {
                    if let Item::Atom { tag, .. } = f.items[p.item] {
                        let m = self.boxes[tag].style.lay.margin;
                        let g = |v: LengthPercentageAuto| { let v = v.into_raw(); if v.is_auto() { 0.0 } else { v.value() } };
                        let o = self.compute(NodeId::from(tag), LayoutInput { run_mode: RunMode::PerformLayout, sizing_mode: SizingMode::InherentSize, known_dimensions: taffy::Size::NONE, parent_size: inputs.parent_size, available_space: taffy::Size { width: AvailableSpace::MaxContent, height: AvailableSpace::MaxContent }, ..inputs }, None);
                        let s = self.boxes[tag].style.lay.clone();
                        let rr = |v: LengthPercentage| raw(v.into_raw(), basis);
                        self.boxes[tag].layout = Layout { size: o.size, location: taffy::Point { x: left + p.x + g(m.left), y: top + down + p.y + g(m.top) }, scrollable_overflow_rect: o.scrollable_overflow_rect, padding: taffy::Rect { left: rr(s.padding.left), right: rr(s.padding.right), top: rr(s.padding.top), bottom: rr(s.padding.bottom) }, border: taffy::Rect { left: rr(s.border.left), right: rr(s.border.right), top: rr(s.border.top), bottom: rr(s.border.bottom) }, ..Layout::new() };
                    }
                }
            }
            self.boxes[i].inset_top = down;
            self.boxes[i].lines = Some(lines);
        }
        out
    }
}

fn raw(v: taffy::CompactLength, basis: f32) -> f32 {
    if v.is_plain_calc() { calc_value(v.calc_value(), basis) } else if v.uses_percentage() { v.value() * basis } else { v.value() }
}

/// Une longueur de style, pour le dessin.
pub fn len(l: &Len, basis: f32) -> f32 {
    l.get(basis)
}

pub struct Ids(std::vec::IntoIter<usize>);
impl Iterator for Ids {
    type Item = NodeId;
    fn next(&mut self) -> Option<NodeId> {
        self.0.next().map(NodeId::from)
    }
}

impl taffy::TraversePartialTree for Tree {
    type ChildIter<'a> = Ids;
    fn child_ids(&self, n: NodeId) -> Ids {
        Ids(if matches!(self.at(n).kind, Kind::Flow(_)) { Vec::new() } else { self.at(n).kids.clone() }.into_iter())
    }
    fn child_count(&self, n: NodeId) -> usize {
        if matches!(self.at(n).kind, Kind::Flow(_)) { 0 } else { self.at(n).kids.len() }
    }
    fn get_child_id(&self, n: NodeId, i: usize) -> NodeId {
        NodeId::from(self.at(n).kids[i])
    }
}
impl taffy::TraverseTree for Tree {}

impl LayoutPartialTree for Tree {
    type CoreContainerStyle<'a> = &'a Style;
    type CustomIdent = String;
    fn get_core_container_style(&self, n: NodeId) -> &Style {
        &self.at(n).style.lay
    }
    fn set_unrounded_layout(&mut self, n: NodeId, l: &Layout) {
        self.boxes[usize::from(n)].layout = *l;
    }
    fn resolve_calc_value(&self, v: taffy::CalcHandle, basis: f32) -> f32 {
        calc_value(v, basis)
    }
    fn compute_child_layout(&mut self, n: NodeId, i: LayoutInput) -> LayoutOutput {
        self.compute(n, i, None)
    }
}
impl LayoutContainingBlock for Tree {
    type OofItemStyle<'a> = &'a Style;
    fn get_oof_item_style(&self, n: NodeId) -> &Style {
        &self.at(n).style.lay
    }
    fn clear_hoisted_children(&mut self, n: NodeId) {
        self.boxes[usize::from(n)].hoisted.clear();
    }
    fn add_hoisted_children(&mut self, n: NodeId, h: &[NodeId]) {
        self.boxes[usize::from(n)].hoisted.extend(h.iter().map(|n| usize::from(*n)));
    }
    fn get_detailed_layout_info(&self, n: NodeId) -> &taffy::DetailedLayoutInfo {
        &self.at(n).grid
    }
}
impl CacheTree for Tree {
    fn cache_get(&self, n: NodeId, i: &LayoutInput) -> Option<LayoutOutput> {
        self.at(n).cache.get(i)
    }
    fn cache_store(&mut self, n: NodeId, i: &LayoutInput, o: LayoutOutput) {
        self.boxes[usize::from(n)].cache.store(i, o);
    }
    fn cache_clear(&mut self, n: NodeId) {
        self.boxes[usize::from(n)].cache.clear();
    }
}
impl taffy::LayoutFlexboxContainer for Tree {
    type FlexboxContainerStyle<'a> = &'a Style;
    type FlexboxItemStyle<'a> = &'a Style;
    fn get_flexbox_container_style(&self, n: NodeId) -> &Style {
        &self.at(n).style.lay
    }
    fn get_flexbox_child_style(&self, n: NodeId) -> &Style {
        &self.at(n).style.lay
    }
}
impl taffy::LayoutGridContainer for Tree {
    type GridContainerStyle<'a> = &'a Style;
    type GridItemStyle<'a> = &'a Style;
    fn get_grid_container_style(&self, n: NodeId) -> &Style {
        &self.at(n).style.lay
    }
    fn get_grid_child_style(&self, n: NodeId) -> &Style {
        &self.at(n).style.lay
    }
}
impl LayoutBlockContainer for Tree {
    type BlockContainerStyle<'a> = &'a Style;
    type BlockItemStyle<'a> = &'a Style;
    fn get_block_container_style(&self, n: NodeId) -> &Style {
        &self.at(n).style.lay
    }
    fn get_block_child_style(&self, n: NodeId) -> &Style {
        &self.at(n).style.lay
    }
    fn compute_block_child_layout(&mut self, n: NodeId, i: LayoutInput, c: Option<&mut taffy::BlockContext<'_>>) -> LayoutOutput {
        self.compute(n, i, c)
    }
}
