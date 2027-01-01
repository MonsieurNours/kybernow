//! La recherche (Ctrl+K) : un ordinateur, un titre, un réglage, une action.

use super::{Kind, Machine, Mode, Order, Role, Ui};
use crate::textes::{list, maybe, tx};
use crate::vues::accueil::{self as vue, Hit, HitIcon, Layer};
use crate::vues::dispo::{Fonction, has};
use kybernow_rules::titles::plain;

/// Une réponse possible.
#[derive(Clone, Debug)]
pub struct Found {
    /// `pc:main`, `ti:main:col`, `rg:computer:image:codec`, `ac:compte`, `ps`
    pub id: String,
    group: &'static str,
    hit: Hit,
    /// D'autres mots qui y mènent.
    words: String,
}

#[derive(Clone, Debug, Default)]
pub struct Pal {
    pub q: String,
    pub on: usize,
    /// Les réponses, groupe par groupe, dans l'ordre de l'écran.
    pub groups: Vec<(&'static str, Vec<Found>)>,
    pub hits: Vec<Found>,
}

impl Ui {
    fn everything(&self) -> Vec<Found> {
        let mut l = Vec::new();
        let mine: Vec<&Machine> = self.world.machines.iter().filter(|m| m.role == Role::Host).collect();
        for m in &mine {
            let off = m.state.dark();
            let place = self.world.lists.get(m.list).cloned().unwrap_or_default();
            let detail = if place.is_empty() { m.state.text() } else { format!("{} · {place}", m.state.text()) };
            l.push(Found { id: format!("pc:{}", part(&m.id)), group: "ordis", hit: Hit { icon: HitIcon::Block(m.tint, !off), name: m.name.clone(), detail, verb: tx(if !m.connects() { "link.titles.search.aller" } else if off { "link.titles.reveiller" } else { "link.titles.search.connecter" }).into() }, words: m.os.clone() });
        }
        if let Some((name, state, _)) = &self.world.console {
            l.push(Found { id: "ps".into(), group: "ordis", hit: Hit { icon: HitIcon::Picto("pad"), name: name.clone(), detail: state.clone(), verb: tx("link.titles.search.jouer").into() }, words: "playstation console".into() });
        }
        for m in mine.iter().filter(|m| m.locked().is_none()) {
            for e in m.entries() {
                let detail = if e.title.app { m.name.clone() } else { format!("{} · {}", m.name, e.title.source) };
                l.push(Found { id: format!("ti:{}:{}", part(&m.id), part(&e.title.id)), group: "titres", hit: Hit { icon: HitIcon::Cover(e.title.clone()), name: e.title.name.clone(), detail, verb: tx(if m.state.dark() { "link.titles.reveiller" } else { "link.titles.search.lancer" }).into() }, words: e.title.source.clone() });
            }
        }
        for (page, section, id) in &self.world.settings {
            let Some(name) = maybe(&format!("settings.setting.{id}.label")) else { continue };
            let title = if section.is_empty() { "" } else { self.section_title(section) };
            let who = if *page == "computer" { self.machine().name.clone() } else { tx("link.titles.search.app").to_string() };
            let detail = if title.is_empty() { who } else { format!("{who} · {title}") };
            let words = format!("{} {title}", maybe(&format!("settings.searchWords.{id}")).unwrap_or(""));
            l.push(Found { id: format!("rg:{page}:{section}:{id}"), group: "reglages", hit: Hit { icon: HitIcon::Picto("reglages"), name: name.into(), detail, verb: tx("link.titles.search.regler").into() }, words });
        }
        for (id, name, icon) in [("installer", "link.home.add", "plus"), ("rejoindre", "link.home.join", "code"), ("ecran", "link.titles.useAsDisplay.menu", "ecranplus"), ("reglagesapp", "link.home.settings", "reglages"), ("compte", "link.home.accountMenu.switch", "accounts")] {
            if id == "ecran" && !has(Fonction::EcranEnPlus) {
                continue;
            }
            l.push(Found { id: format!("ac:{id}"), group: "actions", hit: Hit { icon: HitIcon::Picto(icon), name: tx(name).into(), detail: String::new(), verb: tx("link.titles.search.aller").into() }, words: tx(&format!("link.titles.search.mots.{id}")).into() });
        }
        l
    }

    /// La rubrique de l'appareil porte son nom.
    fn section_title(&self, key: &str) -> &str {
        if key == "appareil" && !self.world.app.device.is_empty() { &self.world.app.device } else { tx(&format!("settings.section.{key}.title")) }
    }

    /// Refait la liste des réponses.
    pub(super) fn look_up(&mut self) {
        let l = self.everything();
        let q = plain(self.pal.q.trim());
        let mut groups: Vec<(&'static str, Vec<Found>)> = Vec::new();
        if q.is_empty() {
            let recent: Vec<Found> = self.world.recent.iter().filter_map(|i| l.iter().find(|x| x.id == *i)).take(4).cloned().collect();
            let rest = |g: &str, n: usize| l.iter().filter(|x| x.group == g && !recent.iter().any(|r| r.id == x.id)).take(n).cloned().collect::<Vec<_>>();
            let (a, b) = (rest("ordis", 4), rest("actions", 3));
            groups.extend([("recents", recent), ("ordis", a), ("actions", b)]);
        } else {
            let words: Vec<&str> = q.split_whitespace().collect();
            let mut found: Vec<(u32, Found)> = l.into_iter().filter_map(|x| Some((score(&x, &words)?, x))).collect();
            found.sort_by_key(|x| x.0);
            let mut seen: Vec<String> = Vec::new();
            for (n, x) in found {
                if x.group == "titres" {
                    // Le même titre sur deux ordinateurs ne prend pas deux lignes, sauf s'il est seul en cause.
                    let t = x.id.rsplit(':').next().unwrap_or("").to_string();
                    if seen.contains(&t) && seen.len() > 1 && n > 0 { continue }
                    if !seen.contains(&t) { seen.push(t) }
                }
                match groups.iter_mut().find(|g| g.0 == x.group) { Some(g) => g.1.push(x), None => groups.push((x.group, vec![x])) }
            }
            for g in &mut groups { g.1.truncate(if g.0 == "reglages" { 5 } else { 4 }) }
        }
        groups.retain(|g| !g.1.is_empty());
        self.pal.hits = groups.iter().flat_map(|g| g.1.iter().cloned()).collect();
        self.pal.groups = groups;
        self.pal.on = 0;
    }

    pub(super) fn search(&mut self) {
        if self.is_open(Kind::Search) { self.close(Kind::Search); return }
        if self.is_open(Kind::Request) { return }
        self.layers.clear();
        self.pal = Pal::default();
        self.look_up();
        self.open(Kind::Search, "a=palette");
        self.want = Some(".pal input".into());
    }

    pub(super) fn search_layer(&self) -> Layer {
        let g: Vec<(&'static str, Vec<Hit>)> = self.pal.groups.iter().map(|g| (g.0, g.1.iter().map(|f| f.hit.clone()).collect())).collect();
        vue::palette(&self.pal.q, &g, self.pal.on)
    }

    /// La ligne choisie.
    pub(super) fn found(&mut self) {
        let Some(id) = self.pal.hits.get(self.pal.on).map(|h| h.id.clone()) else { return };
        self.world.recent.retain(|r| *r != id);
        self.world.recent.insert(0, id.clone());
        self.world.recent.truncate(6);
        self.orders.push(Order::Recent(self.world.recent.clone()));
        self.sound("notch");
        self.close(Kind::Search);
        let p: Vec<String> = id.split(':').map(whole).collect();
        let p: Vec<&str> = p.iter().map(String::as_str).collect();
        let index = |u: &Ui, id: &str| u.world.machines.iter().position(|m| m.id == id);
        match p[..] {
            ["pc", m] => if let Some(i) = index(self, m) {
                let m = &self.world.machines[i];
                // Un voisin n'est pas encore à soi : la page d'ajout, qui ne présente de code qu'à celui qu'on y choisit. Un
                // ordinateur emprunté, une console : on le montre, et ses propres boutons disent quoi faire.
                if m.door { self.orders.push(Order::Page { name: "ajouter", value: String::new() }) } else if m.connects() { self.pick(i); self.connect(None) } else { self.pick(i) }
            },
            ["ti", m, t] => if let Some(i) = index(self, m).filter(|i| self.world.machines[*i].connects()) { self.pick(i); self.connect(Some(t.into())) },
            ["rg", page, section, id] => {
                let (page, value) = if page == "computer" { ("ordinateur.reglage", format!("{}|{section}|{id}", self.machine().id)) } else { ("reglages.reglage", format!("{section}|{id}")) };
                self.orders.push(Order::Page { name: page, value });
            }
            ["ac", "ecran"] => self.open_display(),
            ["ac", "compte"] if self.world.account.is_none() => self.orders.push(Order::Page { name: "compte", value: String::new() }),
            ["ac", "compte"] => { self.open(Kind::Account, "a=menu"); self.want = Some(".sf.menu button".into()) }
            ["ac", a] => self.orders.push(Order::Page { name: match a { "installer" => "ajouter", "rejoindre" => "rejoindre", _ => "reglages" }, value: String::new() }),
            ["ps"] => self.orders.push(Order::Page { name: "console", value: String::new() }),
            _ => {}
        }
    }

    fn pick(&mut self, i: usize) {
        if i != self.at || self.mode != Mode::Home || self.machine().role != Role::Host {
            self.show(i, None);
        }
    }

    /// Les touches de la légende (essais).
    pub fn search_keys() -> Vec<&'static str> {
        list("link.titles.search.touches")
    }
}

/// Plus le mot est près du début du nom, mieux c'est ; `None` : un mot manque.
/// Un identifiant dans une réponse : ses deux-points ne la découpent pas.
fn part(id: &str) -> String {
    id.replace('%', "%25").replace(':', "%3A")
}
fn whole(part: &str) -> String {
    part.replace("%3A", ":").replace("%25", "%")
}

fn score(x: &Found, words: &[&str]) -> Option<u32> {
    let n = plain(&x.hit.name);
    let d = plain(&format!("{} {}", x.hit.detail, x.words));
    let (sn, sd) = (format!(" {n}"), format!(" {d}"));
    words.iter().try_fold(0, |p, w| {
        let sw = format!(" {w}");
        Some(p + if n.starts_with(w) { 0 } else if sn.contains(&sw) { 1 } else if n.contains(w) { 3 } else if sd.contains(&sw) { 4 } else if w.len() > 2 && d.contains(w) { 6 } else { return None })
    })
}
