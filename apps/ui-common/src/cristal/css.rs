//! Lecture des feuilles de style des maquettes : la partie de CSS dont elles se servent, rien de plus. Une règle que ce
//! lecteur ne comprend pas est signalée par [`Sheet::unknown`], jamais devinée.

use super::dom::{Dom, Id, NONE, Name, Node, name};
use std::collections::HashMap;
use std::rc::Rc;

/// Une condition sur un élément.
#[derive(Debug, Clone)]
pub enum Part {
    Tag(Name),
    Class(Name),
    /// `#id`, pour les pages.
    Name(String),
    Attr(String, Op, String),
    /// Survol, appui, focus : donnés par l'app.
    Hover,
    Active,
    Focus,
    FocusVisible,
    FocusWithin,
    Checked,
    Root,
    Empty,
    OnlyChild,
    /// `an+b`, depuis la fin ou non, parmi les mêmes balises ou non.
    Nth(i32, i32, bool, bool),
    Is(Vec<Selector>),
    Not(Vec<Selector>),
    Has(Vec<Selector>),
    /// Jamais vrai (état propre au navigateur).
    Never,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op {
    There,
    Equals,
    Starts,
    Word,
    Contains,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Link {
    Inside,
    Child,
    Next,
    After,
}

/// De droite à gauche : l'élément visé d'abord. Le lien dit comment rejoindre le morceau suivant.
#[derive(Debug, Clone)]
pub struct Selector {
    pub parts: Vec<(Vec<Part>, Link)>,
    pub weight: u32,
    pub pseudo: Pseudo,
    /// Classes et balises qu'un ancêtre doit porter : un élément qui ne les a pas au-dessus de lui est écarté d'un coup.
    above: Trace,
}

/// Une empreinte de noms : si un nom y est, ses deux bits y sont.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Trace([u64; 4]);

impl Trace {
    fn add(&mut self, n: Name) {
        let h = (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        for b in [h >> 56, h >> 48 & 255] {
            self.0[b as usize >> 6] |= 1 << (b & 63);
        }
    }
    fn holds(&self, o: &Trace) -> bool {
        self.0.iter().zip(o.0).all(|(a, b)| a & b == b)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pseudo {
    None,
    Before,
    After,
    Placeholder,
    Track,
    Thumb,
    Other,
}

#[derive(Debug, Clone)]
pub struct Decl {
    pub prop: Rc<str>,
    pub value: Rc<str>,
    pub important: bool,
}

/// Une taille demandée à la fenêtre ou au conteneur.
#[derive(Debug, Clone, PartialEq)]
pub enum Cond {
    Width(bool, f32),
    Height(bool, f32),
    Reduced(bool),
    All(Vec<Cond>),
    Any(Vec<Cond>),
    Never,
}

#[derive(Debug)]
pub struct Rule {
    pub sel: Selector,
    pub decls: Rc<[Decl]>,
    pub order: u32,
    /// Conditions : `(nom du conteneur, vide pour la fenêtre ; condition)`.
    pub when: Rc<[(Option<String>, Cond)]>,
}

#[derive(Debug, Clone)]
pub struct Frame {
    pub at: Vec<f32>,
    pub decls: Rc<[Decl]>,
}

#[derive(Default)]
pub struct Sheet {
    pub rules: Vec<Rule>,
    pub keyframes: HashMap<String, Vec<Frame>>,
    pub unknown: Vec<String>,
    /// Les règles d'un nom (classe ou balise de l'élément visé) et d'un pseudo-élément ; celles qui n'ont pas de nom.
    /// À part, celles qui dépendent d'autre chose que de l'élément et de ses ancêtres : ses voisins, ce qu'il contient, le
    /// pointeur ([`loose`]).
    by_name: HashMap<(Name, Pseudo, bool), Vec<u32>>,
    rest: HashMap<(Pseudo, bool), Vec<u32>>,
    /// Les attributs que des sélecteurs regardent.
    asked: Vec<String>,
    /// Les règles qu'un ancêtre de ce nom rend possibles, et celles qui n'en demandent aucun.
    opens: HashMap<Name, Vec<u32>>,
    free: Rc<[u64]>,
}

/// Ce que les ancêtres d'un élément lui permettent : leurs noms, et les règles à regarder.
#[derive(Clone, Default)]
pub struct Above {
    trace: Trace,
    open: Rc<[u64]>,
}

/// L'état de l'écran que les sélecteurs regardent.
#[derive(Clone, Copy, Debug)]
pub struct Live {
    pub hover: Id,
    pub active: Id,
    pub focus: Id,
    pub ring: bool,
}

impl Default for Live {
    fn default() -> Self {
        Live { hover: NONE, active: NONE, focus: NONE, ring: false }
    }
}

impl Sheet {
    pub fn parse(css: &str) -> Sheet {
        let mut s = Sheet::default();
        let css = strip_comments(css);
        s.block(&css, &Rc::from([]));
        s.index();
        s
    }

    fn index(&mut self) {
        // Le nom d'ancêtre le plus rare d'une règle dit le mieux où elle peut servir.
        let above = |r: &Rule| -> Vec<Name> { r.sel.parts.iter().skip(1).filter(|p| matches!(p.1, Link::Inside | Link::Child)).flat_map(|p| &p.0).filter_map(|p| if let Part::Class(n) | Part::Tag(n) = p { Some(*n) } else { None }).collect() };
        let mut count: HashMap<Name, u32> = HashMap::new();
        self.rules.iter().flat_map(above).for_each(|n| *count.entry(n).or_default() += 1);
        let mut free = vec![0u64; self.rules.len().div_ceil(64)];
        for (i, r) in self.rules.iter().enumerate() {
            match above(r).into_iter().min_by_key(|n| count[n]) { Some(n) => self.opens.entry(n).or_default().push(i as u32), None => free[i >> 6] |= 1 << (i & 63) }
            let loose = loose(&r.sel, &mut self.asked);
            let mut keys = Vec::new();
            if keyed(&r.sel, &mut keys) {
                keys.sort_unstable();
                keys.dedup();
                keys.into_iter().for_each(|k| self.by_name.entry((k, r.sel.pseudo, loose)).or_default().push(i as u32));
            } else {
                self.rest.entry((r.sel.pseudo, loose)).or_default().push(i as u32);
            }
        }
        self.free = free.into();
    }

    /// Pour un élément sans parent.
    pub fn top(&self) -> Above {
        Above { trace: Trace::default(), open: self.free.clone() }
    }

    /// Pour les enfants de `x`, d'après ce qui vaut pour lui.
    pub fn under(&self, up: &Above, x: &Node) -> Above {
        let mut a = up.clone();
        for n in x.classes.iter().chain([&x.kind]) {
            a.trace.add(*n);
            if let Some(l) = self.opens.get(n).filter(|l| l.iter().any(|i| a.open[*i as usize >> 6] >> (i & 63) & 1 == 0)) {
                let mut o = a.open.to_vec();
                l.iter().for_each(|i| o[*i as usize >> 6] |= 1 << (i & 63));
                a.open = o.into();
            }
        }
        a
    }

    fn block(&mut self, css: &str, when: &Rc<[(Option<String>, Cond)]>) {
        let mut r = css;
        loop {
            r = r.trim_start();
            if r.is_empty() {
                return;
            }
            let Some(open) = top(r, |c| c == '{' || c == ';') else { return };
            let head = r[..open].trim();
            if r.as_bytes()[open] == b';' {
                r = &r[open + 1..];
                continue;
            }
            let close = closing(r, open);
            let body = &r[open + 1..close];
            r = &r[(close + 1).min(r.len())..];
            if let Some(h) = head.strip_prefix('@') {
                let (kind, q) = h.split_at(h.find(|c: char| c == ' ' || c == '(').unwrap_or(h.len()));
                let with = |c: (Option<String>, Cond)| -> Rc<[_]> { when.iter().cloned().chain([c]).collect() };
                match kind {
                    "media" => {
                        let w = with((None, cond(q.trim())));
                        self.block(body, &w)
                    }
                    "container" => {
                        let q = q.trim();
                        let (name, q) = if q.starts_with('(') { ("", q) } else { q.split_once(' ').unwrap_or((q, "")) };
                        let w = with((Some(name.to_string()), cond(q)));
                        self.block(body, &w)
                    }
                    "keyframes" => {
                        let mut frames = Vec::new();
                        let mut b = body;
                        while let Some(o) = b.find('{') {
                            let c = closing(b, o);
                            let at = b[..o].split(',').map(|p| match p.trim() { "from" => 0.0, "to" => 1.0, p => p.trim_end_matches('%').parse::<f32>().unwrap_or(0.0) / 100.0 }).collect();
                            frames.push(Frame { at, decls: decls(&b[o + 1..c]) });
                            b = &b[(c + 1).min(b.len())..];
                        }
                        self.keyframes.insert(q.trim().to_string(), frames);
                    }
                    // @supports (chronologie au défilement), @property : propres aux pages.
                    _ => {}
                }
                continue;
            }
            let d = decls(body);
            for one in split(head, ',') {
                match selector(one.trim()) {
                    Some(sel) => {
                        let order = self.rules.len() as u32;
                        self.rules.push(Rule { sel, decls: d.clone(), order, when: when.clone() });
                    }
                    None => self.unknown.push(one.trim().to_string()),
                }
            }
        }
    }

    /// Ce sélecteur vise-t-il cet élément ?
    pub fn hits(&self, d: &Dom, n: Id, q: &Selector) -> bool {
        matches(d, n, q, 0, &Live::default())
    }

    /// L'une des règles vise-t-elle cet élément ? (outils, essais)
    pub fn touches(&self, d: &Dom, n: Id) -> bool {
        self.rules.iter().any(|r| matches(d, n, &r.sel, 0, &Live::default()))
    }

    /// Un sélecteur regarde-t-il cet attribut ?
    pub fn asks(&self, attr: &str) -> bool {
        self.asked.iter().any(|a| a == attr)
    }

    /// Les règles d'un élément, de la moins forte à la plus forte. `above` : ce que ses ancêtres permettent.
    pub fn matching(&self, d: &Dom, n: Id, pseudo: Pseudo, live: &Live, above: &Above, out: &mut Vec<u32>) {
        out.clear();
        self.find(d, n, pseudo, live, above, false, out);
        self.find(d, n, pseudo, live, above, true, out);
        self.sort(out);
    }

    /// Les mêmes, sans leur ordre : celles qui ne dépendent que de l'élément et de ses ancêtres, ou (`loose`) les autres.
    #[allow(clippy::too_many_arguments)]
    pub fn find(&self, d: &Dom, n: Id, pseudo: Pseudo, live: &Live, above: &Above, loose: bool, out: &mut Vec<u32>) {
        let x = &d.nodes[n];
        for l in x.classes.iter().chain([&x.kind]).filter_map(|c| self.by_name.get(&(*c, pseudo, loose))).chain(self.rest.get(&(pseudo, loose))) {
            for &i in l {
                if above.open[i as usize >> 6] >> (i & 63) & 1 == 0 { continue }
                let r = &self.rules[i as usize];
                if above.trace.holds(&r.sel.above) && !out.contains(&i) && matches(d, n, &r.sel, 0, live) {
                    out.push(i);
                }
            }
        }
    }

    pub fn sort(&self, out: &mut [u32]) {
        out.sort_unstable_by_key(|i| (self.rules[*i as usize].sel.weight, *i));
    }
}

/// Ce sélecteur dépend-il d'autre chose que d'un élément et de ses ancêtres ? Note au passage les attributs qu'il lit.
fn loose(s: &Selector, asked: &mut Vec<String>) -> bool {
    let mut any = s.parts.iter().skip(1).any(|p| matches!(p.1, Link::Next | Link::After));
    let mut ask = |a: &str| if !asked.iter().any(|x| x == a) { asked.push(a.into()) };
    let mut inner = Vec::new();
    for p in s.parts.iter().flat_map(|p| &p.0) {
        match p {
            Part::Attr(k, ..) => ask(k),
            Part::Name(_) => ask("id"),
            Part::Checked => ask("checked"),
            Part::Is(l) | Part::Not(l) => inner.extend(l),
            Part::Has(l) => { any = true; inner.extend(l) }
            Part::Hover | Part::Active | Part::Focus | Part::FocusVisible | Part::FocusWithin | Part::Empty | Part::OnlyChild | Part::Nth(..) => any = true,
            Part::Tag(_) | Part::Class(_) | Part::Root | Part::Never => {}
        }
    }
    inner.into_iter().fold(any, |a, s| loose(s, asked) || a)
}

/// Les noms par lesquels un élément visé peut se reconnaître : une classe, une balise, ou l'un de ceux d'un `:is()`.
fn keyed(s: &Selector, out: &mut Vec<Name>) -> bool {
    let first = &s.parts[0].0;
    if let Some(Part::Class(c)) = first.iter().find(|p| matches!(p, Part::Class(_))) {
        out.push(*c);
        return true;
    }
    if let Some(Part::Tag(t)) = first.iter().find(|p| matches!(p, Part::Tag(_))) {
        out.push(*t);
        return true;
    }
    first.iter().any(|p| if let Part::Is(l) = p { let n = out.len(); let ok = l.iter().all(|s| keyed(s, out)); if !ok { out.truncate(n) } ok } else { false })
}

thread_local! {
    static HAS: std::cell::RefCell<HashMap<(usize, Id), bool>> = std::cell::RefCell::default();
}

/// À appeler avant de lire un autre arbre, ou un autre état.
pub fn forget_answers() {
    HAS.with_borrow_mut(HashMap::clear);
}

fn matches(d: &Dom, n: Id, s: &Selector, at: usize, live: &Live) -> bool {
    let (parts, _) = &s.parts[at];
    if !parts.iter().all(|p| holds(d, n, p, live)) {
        return false;
    }
    let Some((_, link)) = s.parts.get(at + 1) else { return true };
    match link {
        Link::Child => {
            let p = d.nodes[n].parent;
            p != NONE && p != 0 && matches(d, p, s, at + 1, live)
        }
        Link::Inside => {
            let mut p = d.nodes[n].parent;
            while p != NONE && p != 0 {
                if matches(d, p, s, at + 1, live) {
                    return true;
                }
                p = d.nodes[p].parent;
            }
            false
        }
        Link::Next => before(d, n).next().is_some_and(|b| matches(d, b, s, at + 1, live)),
        Link::After => before(d, n).any(|b| matches(d, b, s, at + 1, live)),
    }
}

/// Les éléments frères qui précèdent, du plus proche au plus lointain.
fn before(d: &Dom, n: Id) -> impl Iterator<Item = Id> + '_ {
    let p = d.nodes[n].parent;
    let kids: &[Id] = if p == NONE { &[] } else { &d.nodes[p].kids };
    let i = kids.iter().position(|k| *k == n).unwrap_or(0);
    kids[..i].iter().rev().copied().filter(|k| !d.nodes[*k].is_text())
}

fn inside(d: &Dom, mut n: Id, up: Id) -> bool {
    while n != NONE {
        if n == up {
            return true;
        }
        n = d.nodes[n].parent;
    }
    false
}

fn holds(d: &Dom, n: Id, p: &Part, live: &Live) -> bool {
    let x: &Node = &d.nodes[n];
    match p {
        Part::Tag(t) => x.kind == *t,
        Part::Class(c) => x.classes.contains(c),
        Part::Name(v) => x.attr("id") == Some(v),
        Part::Attr(k, op, v) => match (x.attr(k), op) {
            (None, _) => false,
            (Some(_), Op::There) => true,
            (Some(a), Op::Equals) => a == v,
            (Some(a), Op::Starts) => a.starts_with(v.as_str()),
            (Some(a), Op::Contains) => a.contains(v.as_str()),
            (Some(a), Op::Word) => a.split_ascii_whitespace().any(|w| w == v),
        },
        Part::Hover => live.hover != NONE && inside(d, live.hover, n),
        Part::Active => live.active != NONE && inside(d, live.active, n),
        Part::Focus => live.focus == n,
        Part::FocusVisible => live.focus == n && live.ring,
        Part::FocusWithin => inside(d, live.focus, n),
        Part::Checked => x.attr("checked").is_some(),
        Part::Root => x.parent == 0,
        Part::Empty => x.kids.is_empty(),
        Part::OnlyChild => d.elements(x.parent).count() == 1,
        Part::Nth(a, b, end, of_type) => {
            let same = |k: &Id| !of_type || d.nodes[*k].kind == x.kind;
            let i = 1 + if *end { d.elements(x.parent).rev().take_while(|k| *k != n).filter(same).count() } else { d.elements(x.parent).take_while(|k| *k != n).filter(same).count() } as i32;
            if *a == 0 { i == *b } else { (i - b) % a == 0 && (i - b) / a >= 0 }
        }
        Part::Is(l) => l.iter().any(|s| matches(d, n, s, 0, live)),
        Part::Not(l) => !l.iter().any(|s| matches(d, n, s, 0, live)),
        Part::Has(l) => {
            // La même question revient pour chaque élément de l'écran : la réponse se garde le temps d'une mise en page.
            let k = (l.as_ptr() as usize, n);
            if let Some(v) = HAS.with_borrow(|m| m.get(&k).copied()) {
                return v;
            }
            let v = l.iter().any(|s| has(d, n, s, live));
            HAS.with_borrow_mut(|m| m.insert(k, v));
            v
        }
        Part::Never => false,
    }
}

/// `:has()` : un descendant (ou un frère) qui convient, dont la chaîne remonte jusqu'à l'élément.
fn has(d: &Dom, n: Id, s: &Selector, live: &Live) -> bool {
    // Le dernier maillon porte le lien avec l'élément lui-même (`>`, `+`, `~`, ou rien).
    fn up(d: &Dom, x: Id, s: &Selector, at: usize, n: Id, live: &Live) -> bool {
        if !s.parts[at].0.iter().all(|p| holds(d, x, p, live)) {
            return false;
        }
        let last = at + 1 == s.parts.len();
        let link = if last { s.parts[0].1 } else { s.parts[at + 1].1 };
        let ok = |y: Id| if last { y == n } else { up(d, y, s, at + 1, n, live) };
        match link {
            Link::Child => ok(d.nodes[x].parent),
            Link::Inside => {
                let mut p = d.nodes[x].parent;
                while p != NONE {
                    if ok(p) {
                        return true;
                    }
                    p = d.nodes[p].parent;
                }
                false
            }
            Link::Next => before(d, x).next().is_some_and(ok),
            Link::After => before(d, x).any(ok),
        }
    }
    fn walk(d: &Dom, x: Id, f: &mut impl FnMut(Id) -> bool) -> bool {
        d.elements(x).any(|k| f(k) || walk(d, k, f))
    }
    let root = if matches!(s.parts[0].1, Link::Next | Link::After) { d.nodes[n].parent } else { n };
    root != NONE && walk(d, root, &mut |x| up(d, x, s, 0, n, live))
}

fn strip_comments(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut r = s;
    while let Some(i) = r.find("/*") {
        o.push_str(&r[..i]);
        r = r[i..].find("*/").map_or("", |e| &r[i + e + 2..]);
    }
    o.push_str(r);
    o
}

/// Le premier caractère voulu, hors des parenthèses, crochets et guillemets.
fn top(s: &str, want: impl Fn(char) -> bool) -> Option<usize> {
    let (mut depth, mut quote) = (0, None);
    for (i, c) in s.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, c) if depth == 0 && want(c) => return Some(i),
            (None, '(' | '[') => depth += 1,
            (None, ')' | ']') => depth -= 1,
            _ => {}
        }
    }
    None
}

/// Découpe hors des parenthèses et des guillemets.
pub fn split(s: &str, by: char) -> Vec<&str> {
    let mut o = Vec::new();
    let mut r = s;
    while let Some(i) = top(r, |c| c == by) {
        o.push(&r[..i]);
        r = &r[i + by.len_utf8()..];
    }
    o.push(r);
    o
}

/// Les mots d'une valeur : `inset 0 0 0 1px var(--l1)`.
pub fn words(s: &str) -> Vec<&str> {
    split(s.trim(), ' ').into_iter().filter(|w| !w.is_empty()).collect()
}

fn closing(s: &str, open: usize) -> usize {
    let mut depth = 0;
    for (i, c) in s[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return open + i;
                }
            }
            _ => {}
        }
    }
    s.len()
}

/// Les déclarations d'un bloc, ou d'un attribut `style`.
pub fn decls(body: &str) -> Rc<[Decl]> {
    split(body, ';')
        .into_iter()
        .filter_map(|d| {
            let i = d.find(':')?;
            let (prop, mut v) = (d[..i].trim(), d[i + 1..].trim());
            let important = v.strip_suffix("!important").map(|x| v = x.trim_end()).is_some();
            (!prop.is_empty()).then(|| Decl { prop: if prop.starts_with("--") { prop.into() } else { prop.to_ascii_lowercase().into() }, value: v.split_ascii_whitespace().collect::<Vec<_>>().join(" ").into(), important })
        })
        .collect()
}

fn cond(q: &str) -> Cond {
    let q = q.trim();
    for (word, any) in [(" or ", true), (",", true), (" and ", false)] {
        let mut parts = Vec::new();
        let (mut depth, mut from) = (0, 0);
        for (i, c) in q.char_indices() {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ if depth == 0 && i >= from && q[i..].starts_with(word) => {
                    parts.push(&q[from..i]);
                    from = i + word.len();
                }
                _ => {}
            }
        }
        if !parts.is_empty() {
            parts.push(&q[from..]);
            let l = parts.into_iter().map(cond).collect();
            return if any { Cond::Any(l) } else { Cond::All(l) };
        }
    }
    let inner = q.trim_start_matches('(').trim_end_matches(')');
    let Some((k, v)) = inner.split_once(':') else { return Cond::Never };
    let px = || v.trim().trim_end_matches("px").parse().unwrap_or(0.0);
    match k.trim() {
        "min-width" => Cond::Width(true, px()),
        "max-width" => Cond::Width(false, px()),
        "min-height" => Cond::Height(true, px()),
        "max-height" => Cond::Height(false, px()),
        "prefers-reduced-motion" => Cond::Reduced(v.trim() == "reduce"),
        _ => Cond::Never,
    }
}

impl Cond {
    pub fn holds(&self, w: f32, h: f32, reduced: bool) -> bool {
        match self {
            Cond::Width(min, v) => if *min { w >= *v } else { w <= *v },
            Cond::Height(min, v) => if *min { h >= *v } else { h <= *v },
            Cond::Reduced(v) => reduced == *v,
            Cond::All(l) => l.iter().all(|c| c.holds(w, h, reduced)),
            Cond::Any(l) => l.iter().any(|c| c.holds(w, h, reduced)),
            Cond::Never => false,
        }
    }
}

pub fn selector(s: &str) -> Option<Selector> {
    let mut chain: Vec<(Vec<Part>, Link)> = Vec::new();
    let (mut weight, mut pseudo) = (0u32, Pseudo::None);
    let mut r = s.trim();
    let mut link = Link::Inside;
    if let Some(c) = r.chars().next().filter(|c| matches!(c, '>' | '+' | '~')) {
        link = match c { '>' => Link::Child, '+' => Link::Next, _ => Link::After };
        r = r[1..].trim_start();
    }
    while !r.is_empty() {
        let end = top(r, |c| matches!(c, ' ' | '>' | '+' | '~')).unwrap_or(r.len());
        let (parts, w) = compound(&r[..end], &mut pseudo)?;
        weight += w;
        chain.push((parts, link));
        r = &r[end..];
        let t = r.trim_start();
        link = match t.chars().next() {
            Some('>') => Link::Child,
            Some('+') => Link::Next,
            Some('~') => Link::After,
            _ => Link::Inside,
        };
        r = if link == Link::Inside { t } else { t[1..].trim_start() };
    }
    if chain.is_empty() {
        return None;
    }
    // De droite à gauche. Le lien d'un maillon est celui qui le relie au maillon déjà lu ; le premier garde le lien
    // de tête, pour `:has(>…)`.
    let head = chain[0].1;
    chain.reverse();
    let links: Vec<Link> = chain.iter().map(|c| c.1).collect();
    for i in (1..chain.len()).rev() {
        chain[i].1 = links[i - 1];
    }
    chain[0].1 = head;
    let mut above = Trace::default();
    for i in 1..chain.len() {
        // Un frère n'est pas un ancêtre ; ses propres ancêtres, si.
        if matches!(chain[i].1, Link::Inside | Link::Child) {
            chain[i].0.iter().for_each(|p| if let Part::Class(n) | Part::Tag(n) = p { above.add(*n) });
        }
    }
    Some(Selector { parts: chain, weight, pseudo, above })
}

fn compound(s: &str, pseudo: &mut Pseudo) -> Option<(Vec<Part>, u32)> {
    let (mut o, mut w, mut r) = (Vec::new(), 0u32, s);
    let ident = |s: &str| s.find(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_')).unwrap_or(s.len());
    while let Some(c) = r.chars().next() {
        match c {
            '*' => r = &r[1..],
            '.' | '#' => {
                let e = ident(&r[1..]) + 1;
                if c == '.' {
                    o.push(Part::Class(name(&r[1..e])));
                    w += 1 << 10;
                } else {
                    o.push(Part::Name(r[1..e].into()));
                    w += 1 << 20;
                }
                r = &r[e..];
            }
            '[' => {
                let e = r.find(']')?;
                let q = &r[1..e];
                let (k, op, v) = match q.find('=') {
                    None => (q, Op::There, ""),
                    Some(i) => match q.as_bytes()[i - 1] {
                        b'^' => (&q[..i - 1], Op::Starts, &q[i + 1..]),
                        b'*' => (&q[..i - 1], Op::Contains, &q[i + 1..]),
                        b'~' => (&q[..i - 1], Op::Word, &q[i + 1..]),
                        _ => (&q[..i], Op::Equals, &q[i + 1..]),
                    },
                };
                o.push(Part::Attr(k.trim().into(), op, v.trim_matches(|c| c == '"' || c == '\'').into()));
                w += 1 << 10;
                r = &r[e + 1..];
            }
            ':' => {
                let double = r.starts_with("::");
                let q = r.trim_start_matches(':');
                let e = ident(q);
                let name = &q[..e];
                let (arg, after) = if q[e..].starts_with('(') {
                    let c = matching_paren(q, e)?;
                    (&q[e + 1..c], &q[c + 1..])
                } else {
                    ("", &q[e..])
                };
                r = after;
                if double || matches!(name, "before" | "after") {
                    *pseudo = match name { "before" => Pseudo::Before, "after" => Pseudo::After, "placeholder" => Pseudo::Placeholder, "-webkit-slider-runnable-track" => Pseudo::Track, "-webkit-slider-thumb" => Pseudo::Thumb, _ => Pseudo::Other };
                    w += 1;
                    continue;
                }
                let list = |a: &str| split(a, ',').into_iter().map(|x| selector(x.trim())).collect::<Option<Vec<_>>>();
                let most = |l: &[Selector]| l.iter().map(|s| s.weight).max().unwrap_or(0);
                let (p, pw) = match name {
                    "is" | "matches" => list(arg).map(|l| (most(&l), l)).map(|(m, l)| (Part::Is(l), m))?,
                    "where" => (Part::Is(list(arg)?), 0),
                    "not" => list(arg).map(|l| (most(&l), l)).map(|(m, l)| (Part::Not(l), m))?,
                    "has" => list(arg).map(|l| (most(&l), l)).map(|(m, l)| (Part::Has(l), m))?,
                    _ => (
                        match name {
                            "hover" => Part::Hover,
                            "active" => Part::Active,
                            "focus" => Part::Focus,
                            "focus-visible" => Part::FocusVisible,
                            "focus-within" => Part::FocusWithin,
                            "checked" => Part::Checked,
                            "root" => Part::Root,
                            "empty" => Part::Empty,
                            "only-child" => Part::OnlyChild,
                            "first-child" => Part::Nth(0, 1, false, false),
                            "last-child" => Part::Nth(0, 1, true, false),
                            "first-of-type" => Part::Nth(0, 1, false, true),
                            "last-of-type" => Part::Nth(0, 1, true, true),
                            "nth-child" => nth(arg, false, false)?,
                            "nth-last-child" => nth(arg, true, false)?,
                            "nth-of-type" => nth(arg, false, true)?,
                            "disabled" => Part::Attr("disabled".into(), Op::There, String::new()),
                            _ => Part::Never,
                        },
                        1 << 10,
                    ),
                };
                o.push(p);
                w += pw;
            }
            c if c.is_alphabetic() => {
                let e = ident(r);
                o.push(Part::Tag(name(&r[..e].to_ascii_lowercase())));
                w += 1;
                r = &r[e..];
            }
            _ => return None,
        }
    }
    // Ce qui se lit d'un coup d'abord : la plupart des éléments s'arrêtent là.
    o.sort_by_key(|p| match p {
        Part::Never | Part::Focus | Part::FocusVisible | Part::Class(_) | Part::Tag(_) | Part::Root | Part::Empty => 0,
        Part::Name(_) | Part::Attr(..) | Part::Checked => 1,
        Part::Hover | Part::Active | Part::FocusWithin => 2,
        Part::Is(_) | Part::Not(_) => 3,
        Part::OnlyChild | Part::Nth(..) => 4,
        Part::Has(_) => 5,
    });
    Some((o, w))
}

fn matching_paren(s: &str, open: usize) -> Option<usize> {
    let mut depth = 0;
    s[open..].char_indices().find_map(|(i, c)| {
        depth += match c { '(' => 1, ')' => -1, _ => 0 };
        (depth == 0).then_some(open + i)
    })
}

fn nth(a: &str, end: bool, of_type: bool) -> Option<Part> {
    let a: String = a.chars().filter(|c| !c.is_whitespace()).collect();
    Some(match a.as_str() {
        "even" => Part::Nth(2, 0, end, of_type),
        "odd" => Part::Nth(2, 1, end, of_type),
        a => match a.split_once('n') {
            None => Part::Nth(0, a.parse().ok()?, end, of_type),
            Some((k, b)) => Part::Nth(match k { "" => 1, "-" => -1, k => k.parse().ok()? }, if b.is_empty() { 0 } else { b.trim_start_matches('+').parse().ok()? }, end, of_type),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(css: &str, html: &str, class: &str) -> Vec<String> {
        let (s, d) = (Sheet::parse(css), Dom::parse(html));
        let n = d.nodes.iter().position(|n| n.has_class(class)).unwrap();
        let mut v = Vec::new();
        forget_answers();
        let mut line = Vec::new();
        let mut p = d.nodes[n].parent;
        while p != NONE {
            line.push(p);
            p = d.nodes[p].parent;
        }
        let above = line.iter().rev().fold(s.top(), |a, p| s.under(&a, &d.nodes[*p]));
        s.matching(&d, n, Pseudo::None, &Live::default(), &above, &mut v);
        v.iter().map(|i| s.rules[*i as usize].decls[0].value.to_string()).collect()
    }

    #[test]
    fn selecteurs() {
        let h = "<div class=\"a\" data-t=\"x\"><p class=\"b\"></p><p class=\"c vu\"><i class=\"d\"></i></p></div>";
        assert_eq!(found(".a .d{v:1}.a>.d{v:2}.c>.d{v:3}i{v:4}.b .d{v:5}", h, "d"), ["4", "1", "3"]);
        assert_eq!(found(".b+.c{v:1}.b~p{v:2}p:nth-child(2){v:3}p:not(.vu){v:4}[data-t=x] p{v:5}", h, "c"), ["2", "3", "5", "1"]);
        assert_eq!(found(".a:has(.d){v:1}.a:has(>.d){v:2}.a:has(>.b+.vu>i){v:3}:is(.z,.a){v:4}", h, "a"), ["4", "1", "3"]);
        assert_eq!(found(".b:has(+.vu){v:1}.b:has(+.b){v:2}", h, "b"), ["1"]);
    }

    #[test]
    fn blocs_et_conditions() {
        let s = Sheet::parse("/* x */.a{b:c;d:url(a;b)!important}@media (max-width:899px){.b{c:d}}@container ks (min-width:1000px) or (max-width:600px){.c{d:e}}@keyframes m{from{o:0}82%,100%{o:1}}");
        assert_eq!(s.rules.len(), 3);
        assert_eq!(&*s.rules[0].decls[1].value, "url(a;b)");
        assert!(s.rules[0].decls[1].important);
        assert_eq!(s.rules[1].when[0], (None, Cond::Width(false, 899.0)));
        assert!(s.rules[2].when[0].1.holds(500.0, 0.0, false) && !s.rules[2].when[0].1.holds(800.0, 0.0, false));
        assert_eq!(s.keyframes["m"][1].at, [0.82, 1.0]);
        assert!(s.unknown.is_empty());
    }
}
