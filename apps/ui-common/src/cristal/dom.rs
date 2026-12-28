//! L'arbre d'un écran. Les écrans s'écrivent en gabarits, mot pour mot ceux des maquettes ([`html!`](crate::html)) ;
//! ils se lisent ici. Une valeur glissée dans un gabarit est toujours protégée : le nom d'un ordinateur ne peut pas
//! devenir une balise.

use std::fmt::{self, Display, Write};

/// Un morceau de gabarit, déjà sûr.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Html(pub String);

impl Html {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Ce qui se glisse dans un gabarit : un texte (protégé), un nombre, ou un autre gabarit (tel quel).
pub trait Slot {
    fn put(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result;
}

impl Slot for str {
    fn put(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for c in self.chars() {
            match c {
                '&' => f.write_str("&amp;")?,
                '<' => f.write_str("&lt;")?,
                '>' => f.write_str("&gt;")?,
                '"' => f.write_str("&quot;")?,
                c => f.write_char(c)?,
            }
        }
        Ok(())
    }
}
impl Slot for String {
    fn put(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.as_str().put(f)
    }
}
impl Slot for Html {
    fn put(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl<T: Slot> Slot for Option<T> {
    fn put(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.as_ref().map_or(Ok(()), |v| v.put(f))
    }
}
impl<T: Slot> Slot for Vec<T> {
    fn put(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.iter().try_for_each(|v| v.put(f))
    }
}
impl<T: Slot + ?Sized> Slot for &T {
    fn put(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).put(f)
    }
}
macro_rules! plain { ($($t:ty)*) => { $(impl Slot for $t { fn put(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{self}") } })* } }
plain!(u8 u16 u32 u64 usize i32 i64 f32 f64 bool char);

pub struct Put<'a, T: Slot + ?Sized>(pub &'a T);
impl<T: Slot + ?Sized> Display for Put<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.put(f)
    }
}

/// Un gabarit : `html!("<b class=\"nom\">{}</b>", nom)`. Les valeurs se donnent toujours à la suite : `{nom}` seul ne se
/// compile pas (`concat!`), ce qui garantit que tout passe par [`Slot`].
#[macro_export]
macro_rules! html {
    ($f:literal $(,)?) => { $crate::cristal::dom::Html(::std::format!(::std::concat!("", $f))) };
    ($f:literal, $($a:expr),+ $(,)?) => { $crate::cristal::dom::Html(::std::format!(::std::concat!("", $f), $($crate::cristal::dom::Put(&$a)),+)) };
}

/// Un nom de classe ou de balise, réduit à un numéro : les règles se comparent sans relire de texte.
pub type Name = u32;

thread_local! {
    static NAMES: std::cell::RefCell<std::collections::HashMap<Box<str>, Name>> = std::cell::RefCell::default();
}

pub fn name(s: &str) -> Name {
    NAMES.with_borrow_mut(|m| m.get(s).copied().unwrap_or_else(|| {
        let n = m.len() as Name + 1;
        m.insert(s.into(), n);
        n
    }))
}

pub type Id = usize;
pub const NONE: Id = usize::MAX;

/// Un élément, ou un texte (`tag` vide).
#[derive(Debug)]
pub struct Node {
    pub tag: String,
    pub text: String,
    pub kind: Name,
    pub classes: Vec<Name>,
    pub attrs: Vec<(String, String)>,
    pub parent: Id,
    pub kids: Vec<Id>,
}

impl Node {
    pub fn attr(&self, n: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == n).map(|(_, v)| v.as_str())
    }
    pub fn has_class(&self, c: &str) -> bool {
        self.classes.contains(&name(c))
    }
    pub fn is_text(&self) -> bool {
        self.tag.is_empty()
    }
}

#[derive(Default, Debug)]
pub struct Dom {
    pub nodes: Vec<Node>,
}

const VOID: [&str; 4] = ["br", "input", "hr", "wbr"];

impl Dom {
    /// Lit un gabarit. Il vient de l'app : une balise mal fermée est une faute d'écriture, réparée au mieux.
    pub fn parse(s: &str) -> Dom {
        let mut d = Dom { nodes: Vec::with_capacity(s.len() / 40) };
        d.push(NONE, "racine".into());
        let (b, mut i, mut at) = (s.as_bytes(), 0usize, 0 as Id);
        while i < b.len() {
            if b[i] != b'<' {
                let e = s[i..].find('<').map_or(b.len(), |n| i + n);
                let t = unescape(&s[i..e]);
                if !t.is_empty() {
                    let n = d.push(at, String::new());
                    d.nodes[n].text = t;
                }
                i = e;
                continue;
            }
            if s[i..].starts_with("<!--") {
                i = s[i..].find("-->").map_or(b.len(), |n| i + n + 3);
                continue;
            }
            if b.get(i + 1) == Some(&b'/') {
                let e = s[i..].find('>').map_or(b.len(), |n| i + n);
                let name = &s[i + 2..e];
                let mut up = at;
                while up != 0 && d.nodes[up].tag != name {
                    up = d.nodes[up].parent;
                }
                if up != 0 {
                    at = d.nodes[up].parent;
                }
                i = e + 1;
                continue;
            }
            // Une balise ouvrante et ses attributs.
            i += 1;
            let st = i;
            while i < b.len() && !matches!(b[i], b' ' | b'>' | b'/' | b'\n' | b'\t') {
                i += 1;
            }
            let n = d.push(at, s[st..i].to_string());
            let mut closed = false;
            while i < b.len() {
                match b[i] {
                    b'>' => {
                        i += 1;
                        break;
                    }
                    b'/' => {
                        closed = true;
                        i += 1;
                    }
                    b' ' | b'\n' | b'\t' => i += 1,
                    _ => {
                        let st = i;
                        while i < b.len() && !matches!(b[i], b'=' | b' ' | b'>' | b'/' | b'\n') {
                            i += 1;
                        }
                        let k = &s[st..i];
                        let mut v = String::new();
                        if b.get(i) == Some(&b'=') {
                            i += 1;
                            if b.get(i) == Some(&b'"') {
                                let e = s[i + 1..].find('"').map_or(b.len(), |n| i + 1 + n);
                                v = unescape(&s[i + 1..e]);
                                i = (e + 1).min(b.len());
                            } else {
                                let st = i;
                                while i < b.len() && !matches!(b[i], b' ' | b'>' | b'\n') {
                                    i += 1;
                                }
                                v = unescape(&s[st..i]);
                            }
                        }
                        if k == "class" {
                            d.nodes[n].classes = v.split_ascii_whitespace().map(name).collect();
                            d.nodes[n].attrs.push(("class".into(), v));
                        } else {
                            d.nodes[n].attrs.push((k.to_string(), v));
                        }
                    }
                }
            }
            if !closed && !VOID.contains(&d.nodes[n].tag.as_str()) {
                at = n;
            }
        }
        d
    }

    fn push(&mut self, parent: Id, tag: String) -> Id {
        let n = self.nodes.len();
        self.nodes.push(Node { kind: name(&tag), tag, text: String::new(), classes: Vec::new(), attrs: Vec::new(), parent, kids: Vec::new() });
        if parent != NONE {
            self.nodes[parent].kids.push(n);
        }
        n
    }

    /// Les enfants qui sont des éléments.
    pub fn elements(&self, n: Id) -> impl DoubleEndedIterator<Item = Id> + '_ {
        self.nodes[n].kids.iter().copied().filter(|k| !self.nodes[*k].is_text())
    }

    /// Le texte d'un élément, enfants compris (lecteur d'écran, relevé du banc).
    pub fn text_of(&self, n: Id) -> String {
        let x = &self.nodes[n];
        if x.is_text() { x.text.clone() } else { x.kids.iter().map(|k| self.text_of(*k)).collect() }
    }
}

fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut o = String::with_capacity(s.len());
    let mut r = s;
    while let Some(i) = r.find('&') {
        o.push_str(&r[..i]);
        r = &r[i..];
        let (c, n) = match r {
            _ if r.starts_with("&amp;") => ('&', 5),
            _ if r.starts_with("&lt;") => ('<', 4),
            _ if r.starts_with("&gt;") => ('>', 4),
            _ if r.starts_with("&quot;") => ('"', 6),
            _ if r.starts_with("&nbsp;") => ('\u{A0}', 6),
            _ => ('&', 1),
        };
        o.push(c);
        r = &r[n..];
    }
    o.push_str(r);
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_valeur_ne_devient_jamais_une_balise() {
        let h = html!("<b title=\"{}\">{}</b>{}", "a\"b", "<i>PC & Cie</i>", html!("<i></i>"));
        let d = Dom::parse(&h.0);
        let b = d.nodes[0].kids[0];
        assert_eq!(d.nodes[b].attr("title"), Some("a\"b"));
        assert_eq!(d.text_of(b), "<i>PC & Cie</i>");
        assert_eq!(d.elements(0).count(), 2);
    }

    #[test]
    fn balises_seules_et_espaces() {
        let d = Dom::parse("<p class=\"a  b\">x<br>y</p>\n<input data-valeur=\"z\"><svg><path d=\"M0 0\"></path></svg>");
        assert_eq!(d.nodes[1].classes, [name("a"), name("b")]);
        assert_eq!(d.elements(0).count(), 3);
    }
}
