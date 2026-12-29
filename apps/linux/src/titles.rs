//! Jeux et apps de l'ordinateur (docs/titres.md) : un premier usage, dans les réglages de l'ordinateur choisi, une
//! ligne par titre : le toucher l'ouvre. La rangée de l'accueil vient avec la refonte de l'app. La liste, son ordre et ses
//! textes viennent du cœur (`device::titles`) ; ici, seulement des mots, pour les captures et les essais.

use crate::app::{Action, App, ButtonStyle, Online, Row, RowKind, Section, Setting};

/// Un titre, prêt à montrer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TitleRow {
    pub id: String,
    pub name: String,
    /// « Steam · Hier, 1 h 20 ».
    pub detail: String,
    /// D'où il vient : la clé (`steam`, `app`…) et le mot ; quand il a été ouvert, en mots.
    pub source: String,
    pub source_name: String,
    pub when: String,
    pub opened: bool,
    /// Un jeu, sinon une app.
    pub game: bool,
    pub favourite: bool,
    /// Le fichier de sa jaquette ou de son icône ; sans lui, ses initiales sur une des huit teintes.
    pub image: Option<String>,
    pub initials: String,
    pub tone: u8,
}

/// Ce que la rangée de l'accueil a à montrer pour un ordinateur (`titles::Shelf` du cœur).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shown {
    #[default]
    Hidden,
    Reading,
    Empty,
    Ready,
}

/// Les rubriques d'un ordinateur qui montre des titres : les siennes, puis eux.
pub const SECTIONS: [Section; 8] =
    [Section::Profile, Section::Picture, Section::Sound, Section::Controls, Section::Network, Section::Statistics, Section::Station, Section::Titles];

impl App {
    /// Les titres de l'ordinateur choisi ; vide : pas de rubrique (Station d'avant, titres coupés, rien de permis).
    pub fn selected_titles(&self) -> &[TitleRow] {
        self.selected().and_then(|h| self.titles.get(&h.id)).map_or(&[], Vec::as_slice)
    }

    /// « 812 autres titres ne sont pas dans cette liste… », après une espace ; vide : rien.
    pub fn title_note(&self) -> String {
        self.selected().and_then(|h| self.title_notes.get(&h.id)).map(|n| format!(" {n}")).unwrap_or_default()
    }

    pub fn title_rows(&self) -> Vec<Row> {
        // Éteint, ou prêté : la liste se lit, rien ne s'ouvre.
        let ready = self.selected().is_some_and(|h| !self.host_lent(&h.id) && !self.live.get(&h.id).is_some_and(|l| l.online == Online::Offline));
        self.selected_titles()
            .iter()
            .enumerate()
            .map(|(i, t)| Row { setting: Setting::Title(i as u16), label: t.name.clone(), hint: t.detail.clone(), kind: RowKind::Button { text: t.name.clone(), style: ButtonStyle::Ghost }, enabled: ready, tag: None })
            .collect()
    }

    /// Un titre choisi : la session s'ouvre avec ce titre, qui passe avant l'app du début.
    pub fn open_title(&mut self, i: usize) -> Vec<Action> {
        let row = self.title_rows().get(i).is_some_and(|r| r.enabled).then(|| self.selected_titles()[i].clone());
        let (Some(t), Some(h)) = (row, self.selected()) else { return Vec::new() };
        let (host, profile) = (h.id.clone(), h.settings.profile);
        self.title_wanted = Some((host.clone(), t));
        vec![Action::Connect { host, profile }]
    }

    /// Le titre à ouvrir avec la session de cet ordinateur : une seule fois.
    pub fn take_title(&mut self, host: &str) -> Option<TitleRow> {
        self.title_wanted.take().filter(|(h, _)| h == host).map(|(_, t)| t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{HostLive, Screen, Target};

    fn app() -> App {
        let mut app = App::new(crate::model::Store::default(), crate::app::Layout::Desktop);
        app.store.hosts.push(crate::app::tests::host());
        app.live.insert("a".into(), HostLive { online: Online::Online, ..Default::default() });
        app.titles.insert("a".into(), vec![TitleRow { id: "steam-101".into(), name: "Valrouge".into(), detail: "Steam · Hier".into(), ..Default::default() }, TitleRow { id: "app-1".into(), name: "Navigateur".into(), detail: "Apps".into(), ..Default::default() }]);
        app
    }

    #[test]
    fn une_station_d_avant_n_a_pas_la_rubrique() {
        let mut app = app();
        app.titles.clear();
        app.open_settings(false, Screen::Home);
        assert!(!app.sections().contains(&Section::Titles));
    }

    #[test]
    fn ouvrir_un_titre_ouvre_la_session_avec_lui() {
        let mut app = app();
        app.open_settings(false, Screen::Home);
        assert_eq!(app.sections().last(), Some(&Section::Titles));
        let rows = app.rows(Section::Titles);
        assert_eq!(rows.iter().map(|r| (r.label.as_str(), r.enabled)).collect::<Vec<_>>(), [("Valrouge", true), ("Navigateur", true)]);
        assert!(matches!(&app.activate(Target::Setting(Setting::Title(0)))[..], [Action::Connect { host, .. }] if host == "a"));
        assert_eq!(app.take_title("a").map(|t| t.id), Some("steam-101".into()));
        assert_eq!(app.take_title("a"), None, "une seule fois");
        // Une autre session s'ouvre entre-temps : le titre n'est pas pour elle.
        app.activate(Target::Setting(Setting::Title(1)));
        assert_eq!((app.take_title("b"), app.take_title("a")), (None, None));
    }

    #[test]
    fn une_liste_coupee_le_dit() {
        let mut app = app();
        app.open_settings(false, Screen::Home);
        assert_eq!(app.title_note(), "");
        app.title_notes.insert("a".into(), "3 autres titres…".into());
        assert_eq!(app.title_note(), " 3 autres titres…");
    }

    #[test]
    fn eteint_la_liste_se_lit_sans_s_ouvrir() {
        let mut app = app();
        app.live.get_mut("a").unwrap().online = Online::Offline;
        app.open_settings(false, Screen::Home);
        assert!(app.rows(Section::Titles).iter().all(|r| !r.enabled));
        assert!(app.activate(Target::Setting(Setting::Title(0))).is_empty() && app.title_wanted.is_none());
    }
}
