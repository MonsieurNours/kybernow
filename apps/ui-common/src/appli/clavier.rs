//! Le clavier à l'écran d'une télé et d'une console portable, pour un champ d'un parcours : OK sur le champ l'ouvre, la croix
//! va de touche en touche, X efface, Y passe en majuscule, Start valide. Un vrai clavier marche aussi.

use super::{Event, Key, Mode, Ui};
use crate::cristal::{Html, Id, NONE, Window};
use crate::html;
use crate::vues::boitier::{self as vue, Keyboard};
use crate::vues::manette::Button;

/// Ce qu'une touche a fait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Press {
    Stay,
    Done,
}

impl Keyboard {
    pub(super) fn put(&mut self, c: char) {
        if self.digits && !c.is_ascii_digit() || self.max > 0 && self.text.chars().count() >= self.max { return }
        self.text.push(c);
        self.wrong = false;
    }
    pub(super) fn erase(&mut self) {
        self.text.pop();
        self.wrong = false;
    }
    /// La touche `id` du gabarit.
    pub(super) fn press(&mut self, id: &str) -> Press {
        match id {
            "k_eff" => self.erase(),
            "k_esp" => self.put(' '),
            "k_maj" => self.upper = !self.upper,
            "k_num" => self.symbols = !self.symbols,
            "k_voir" => self.hidden = !self.hidden,
            "k_ok" => return Press::Done,
            id => if let Some(c) = id.strip_prefix("k-").and_then(|s| s.chars().next()) {
                if std::mem::take(&mut self.upper) { for c in c.to_uppercase() { self.put(c) } } else { self.put(c) }
            },
        }
        Press::Stay
    }
}

/// Un champ rempli au clavier de l'écran.
#[derive(Clone, Debug, Default)]
pub struct Typing {
    field: String,
    keys: Keyboard,
    since: f64,
}

impl Ui {
    /// La page montrée a des champs : un parcours, une feuille des consoles, une fenêtre du prêt.
    pub(super) fn has_fields(&self) -> bool {
        self.on_sheet() || self.top().is_none() && matches!(self.mode, Mode::Journey | Mode::Lend)
    }
    /// Ouvre le clavier pour ce champ, avec ce qui y est déjà.
    pub(super) fn type_in(&mut self, field: &str, win: &Window) {
        let n = win.find(&format!("[data-ch=\"{field}\"]"));
        let text = self.step_value(field);
        let title = win.dom.nodes.get(n).and_then(|n| n.attr("data-nom")).unwrap_or("").to_string();
        let secret = matches!(field, "p" | "mdp");
        let digits = field.starts_with("code");
        let keys = Keyboard { title, text, secret, hidden: false, symbols: field == "adr", digits, max: if digits && self.on_sheet() && field == "code" { 8 } else if digits { 6 } else { 400 }, ..Keyboard::default() };
        let first = vue::keys(&keys)[0].chars().next().unwrap_or('a');
        self.typing = Some(Typing { field: field.into(), keys, since: self.now });
        self.want = Some(format!(".kb [data-id=\"k-{first}\"]"));
        self.sound("notch");
    }

    pub(super) fn typing_html(&self) -> Option<Html> {
        let t = self.typing.as_ref()?;
        let p = self.pad.unwrap_or_default();
        Some(html!("<div class=\"sf-c\" data-scene=\"tv\"><div class=\"sf-v\" data-mouv=\"voile\" data-t=\"{}\"></div><div class=\"sf dia kb {}\" data-mouv=\"ouvre\" data-t=\"{}\" data-items=\"none\">{}</div></div>", t.since, if t.keys.digits { "court" } else { "" }, t.since, vue::keyboard(&t.keys, p)))
    }

    /// X, Y et Start, clavier ouvert. Vrai : le bouton était pour lui.
    pub fn typing_button(&mut self, b: Button) -> bool {
        let Some(t) = &mut self.typing else { return false };
        match b {
            Button::X => t.keys.erase(),
            Button::Y => t.keys.upper = !t.keys.upper,
            Button::Start => self.typed_in(true),
            _ => {}
        }
        self.sound("notch");
        true
    }

    /// Le clavier se ferme ; ce qui a été tapé va dans le champ, qui reprend le foyer.
    fn typed_in(&mut self, keep: bool) {
        let Some(t) = self.typing.take() else { return };
        if keep { self.step_text(&t.field, |x| *x = t.keys.text.clone()) }
        self.want = Some(format!("[data-ch={}]", t.field));
    }

    pub(super) fn typing_event(&mut self, e: Event, win: &mut Window) {
        let Some(t) = &mut self.typing else { return };
        let root = win.find(".sf.kb");
        let of = |win: &Window, mut n: Id| { while n != NONE && win.dom.nodes[n].attr("data-id").is_none() { n = win.dom.nodes[n].parent } n };
        let mut chosen = NONE;
        match e {
            Event::Move(x, y) => { win.point(Some((x, y))); let n = of(win, win.hovered()); if n != NONE && win.within(n, root) { win.set_focus(n, true) } }
            Event::Down(x, y) => { win.point(Some((x, y))); win.press(true) }
            Event::Up(x, y) => { win.point(Some((x, y))); win.press(false); chosen = of(win, win.hovered()) }
            Event::Choose(q) => chosen = win.find_in(&q, root),
            Event::Text(s) => for c in s.chars().filter(|c| !c.is_control()) { t.keys.put(c) },
            Event::Key { key, repeat, .. } => match key {
                Key::Back => t.keys.erase(),
                Key::Escape => self.typed_in(false),
                Key::Enter if !repeat => chosen = win.focused(),
                Key::Left | Key::Right | Key::Up | Key::Down => {
                    let (dx, dy) = match key { Key::Left => (-1, 0), Key::Right => (1, 0), Key::Up => (0, -1), _ => (0, 1) };
                    let l = win.all(".t-it", root);
                    let n = win.neighbour(win.focused(), &l, dx, dy);
                    if n != NONE { win.set_focus(n, true); self.sound("notch") }
                }
                _ => {}
            },
            _ => {}
        }
        if chosen != NONE && win.within(chosen, root) && let Some(t) = &mut self.typing {
            win.set_focus(chosen, true);
            let id = win.dom.nodes[chosen].attr("data-id").unwrap_or("").to_string();
            if t.keys.press(&id) == Press::Done { self.typed_in(true) } else { self.sound("notch") }
        }
    }
}
