//! Les réglages à trois mètres : une liste à gauche, un aperçu qui garde sa place à droite. Trois niveaux, la rubrique, le
//! réglage, le choix. L'aperçu montre ce que l'on vise, avant de valider ; tout se fait aux flèches et à OK.

use super::accueil::Computer;
use super::reglages::{AppSettings, ComputerSettings, Control, Image, Rising, Row, Scope, Section, Update, percent, ready, side, thousands};
use super::reglages_image::{Glass, choice_words, first_cut, five, glass, line_of};
use super::reglages_schemas::{Facts, tv_scene};
use super::{CRISP, Effects, HERE, PLAIN, SOFT, picto, picto_c, petit, symbol, when};
use crate::cristal::Html;
use crate::html;
use crate::textes::{fill, list, maybe, tx, txv};

/// La taille de l'aperçu, en points.
pub const GLASS: (u32, u32) = (1010, 568);

/// Où en est l'envoi du journal.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Log {
    /// Ce qu'il contient, avant d'envoyer quoi que ce soit.
    #[default]
    Inside,
    Preparing,
    Sending,
    /// Le code à scanner, et les minutes qui lui restent.
    Code(u32),
    Opened,
    Expired,
    NoRelay,
    OldRelay,
    TooMany,
}

/// Ce que montre l'écran. `level` : 0 les rubriques, 1 les réglages, 2 les choix.
#[derive(Clone, Debug, Default)]
pub struct Tele {
    pub app: bool,
    pub level: u8,
    pub section: String,
    pub row: String,
    /// L'élément visé.
    pub focus: String,
    /// La place du curseur en cours de réglage.
    pub slider: u32,
    /// L'étape du test Auto.
    pub test: Option<usize>,
    pub log: Option<Log>,
    /// De combien la liste a avancé, et si quelque chose dépasse en haut, en bas.
    pub shift: f32,
    pub more: (bool, bool),
    /// Un mot bref : lequel, depuis quand, en train de partir.
    pub notice: Option<(String, f64, bool)>,
}

#[derive(Clone, Copy)]
pub struct TvView<'a> {
    pub who: &'a Computer,
    pub set: &'a ComputerSettings,
    pub own: &'a AppSettings,
    pub on: &'a Tele,
    /// Le QR code du journal : son tracé, son côté en modules.
    pub qr: Option<&'a (String, u32)>,
}

/// Un choix, tel qu'il se lit.
pub struct Option_ {
    pub name: String,
    pub told: String,
    /// Pourquoi il est impossible ici.
    pub off: bool,
}

/// Une valeur qui se règle à gauche et à droite.
pub fn slides(key: &str) -> bool {
    matches!(key, "debit" | "nettete")
}

fn t(k: &str) -> &'static str {
    tx(&format!("settings.tv.{k}"))
}

impl<'a> TvView<'a> {
    pub fn sections(&self) -> &'a [Section] {
        if self.on.app { &self.own.sections } else { &self.set.sections }
    }
    pub fn section(&self) -> Option<&'a Section> {
        self.sections().iter().find(|s| s.key == self.on.section)
    }
    pub fn rows(&self) -> impl Iterator<Item = &'a Row> {
        self.section().into_iter().flat_map(|s| &s.rows).filter(|r| ready(r.key))
    }
    pub fn row(&self, key: &str) -> Option<&'a Row> {
        self.sections().iter().flat_map(|s| &s.rows).find(|r| r.key == key)
    }
    fn is_tv(&self) -> bool {
        self.own.device_inline == tx("settings.tv.thisTv2")
    }
    pub fn off(&self) -> bool {
        self.who.state.dark()
    }
    /// Pourquoi une rubrique est fermée.
    pub fn locked(&self, s: &Section) -> Option<&'static str> {
        if s.scope != Scope::Computer { return None }
        if self.off() { Some("hors") } else if !self.set.trusted { Some("manque") } else { None }
    }
    /// Un texte, avec ses noms. Une phrase qui parle d'une touche de clavier ne sert à rien ici.
    fn say(&self, x: &str, more: &[(&str, &str)]) -> String {
        let (w, h, hz) = self.set.picture.screen;
        let (w, h, hz) = (w.to_string(), h.to_string(), hz.to_string());
        let vars = if self.on.app { &self.own.vars } else { &self.set.vars };
        let mut v: Vec<(&str, &str)> = more.to_vec();
        v.extend([("n", self.who.name.as_str()), ("moi", &self.own.device), ("lemoi", &self.own.device_inline), ("l", &w), ("h", &h), ("hz", &hz)]);
        v.extend(vars.iter().map(|(k, v)| (*k, v.as_str())));
        let x = fill(x, &v);
        if !x.contains(['⌃', '⌘']) { return x }
        sentences(&x).filter(|s| !s.contains(['⌃', '⌘'])).collect::<Vec<_>>().join(" ")
    }
    fn title_of(&self, key: &str) -> String {
        if key == "appareil" { return self.own.device.clone() }
        if let Some(n) = self.sections().iter().find(|s| s.key == key).and_then(|s| s.name.as_deref()) { return self.say(n, &[]) }
        self.say(maybe(&format!("settings.tv.section.{key}.label")).unwrap_or_else(|| tx(&format!("settings.section.{key}.title"))), &[])
    }
    fn help_of(&self, key: &str) -> String {
        if let Some(n) = self.sections().iter().find(|s| s.key == key).and_then(|s| s.help.as_deref()) { return self.say(n, &[]) }
        self.say(maybe(&format!("settings.tv.section.{key}.help")).unwrap_or_else(|| tx(&format!("settings.section.{key}.help"))), &[])
    }
    fn label(&self, r: &Row) -> String {
        r.name.clone().unwrap_or_else(|| self.say(maybe(&format!("settings.tv.setting.{}.label", r.key)).map_or_else(|| r.label(), String::from).as_str(), &[]))
    }
    fn told(&self, r: &Row) -> String {
        if r.key == "profil" { return tx(&format!("settings.profils.phrases.{}", self.set.picture.profile)).into() }
        let x = r.help.clone().or_else(|| maybe(&format!("settings.tv.setting.{}.help", r.key)).map(String::from)).unwrap_or_else(|| r.told());
        let x = self.say(&x, &[("a", "")]);
        match r.key {
            "directe" if !self.set.direct_allowed => self.say(tx("settings.path.adm"), &[]),
            "directe" if self.set.direct_for_all => format!("{x} {}", tx("settings.path.tous")),
            _ => x,
        }
    }

    /// Les choix d'un réglage.
    pub fn options(&self, r: &Row) -> Vec<Option_> {
        let p = &self.set.picture;
        let words = r.words();
        words.iter().enumerate().take(if matches!(r.key, "ouvrir" | "def") && !matches!(&r.control, Control::Choice { values, .. } if !values.is_empty()) { 3 } else { usize::MAX }).map(|(i, n)| {
            let why = r.why_not(i);
            let told = match (r.key, why) {
                (_, Some(w)) => w.to_string(),
                ("profil", _) => tx(&format!("settings.profils.phrases.{i}")).into(),
                ("codec", _) => match i { 0 => tx(&format!("settings.formats.autoT.{}", if p.profiles[p.profile].is_some_and(|c| c.codec == super::reglages::Codec::PyroWave) { 2 } else { 0 })), 1 => tx("settings.formats.hevc"), 2 => tx("settings.formats.h264"), 3 => tx("settings.formats.av1"), _ => tx("settings.formats.pyrowave") }.into(),
                ("couleurs", _) => tx(&format!("settings.couleursT.{i}")).into(),
                ("transport", _) => tx(&format!("settings.transportT.{i}")).into(),
                ("def", _) if i == 0 => self.say(tx("settings.setting.def.help"), &[]),
                ("def", _) if matches!(&r.control, Control::Choice { values, .. } if !values.is_empty()) => { let n = self.set.preview.image(self.set, r.key, i); super::reglages_image::size_text(n.width, n.height) }
                ("def", _) if i == 1 => "3840 × 2160".into(),
                ("def", _) => format!("{} × {}. {}", p.custom.0, p.custom.1, sentences(tx("settings.customResolution.aide")).next().unwrap_or("")),
                ("steam", _) => txv(&format!("settings.lend.steamT.{i}"), &[("a", self.friend()), ("ami", self.friend()), ("personne", self.friend())]),
                _ => self.told(r),
            };
            Option_ { name: n.clone(), told, off: why.is_some() }
        }).collect()
    }
    fn friend(&self) -> &str {
        self.set.vars.iter().find(|v| v.0 == "ami").map_or("", |v| v.1.as_str())
    }
    /// La valeur, en un mot.
    fn value(&self, r: &Row) -> String {
        match &r.control {
            Control::Switch(on) => tx(if *on { "settings.yes" } else { "settings.no" }).into(),
            Control::Slider { at, .. } if r.key == "debit" => format!("{} Mbit/s", thousands(*at)),
            Control::Slider { at, .. } => percent(*at),
            Control::Choice { on, .. } => self.options(r).get(*on).map_or(String::new(), |o| o.name.clone()),
            Control::Action { busy: Some(_), .. } => tx("settings.stationUpdate.cherche").into(),
            Control::Action { .. } if r.key == "version" => match &self.set.update { Update::Ready(_) => tx("settings.button.version.done").into(), Update::Checking => tx("settings.stationUpdate.cherche").into(), Update::Running => tx("settings.stationUpdate.cours").into(), Update::UpToDate => tx("settings.button.versionapp.label").into() },
            Control::Action { .. } => maybe(&format!("settings.tv.button.{}", r.key)).map_or_else(|| r.words().first().cloned().unwrap_or_default(), String::from),
            Control::Text(t) => t.clone(),
            Control::Fixed(x) => x.clone(),
            Control::None => String::new(),
        }
    }

    // MARK: La liste

    fn item(&self, id: &str, name: &str, value: &str, class: &str, before: Html, after: Html, more: Html) -> Html {
        html!(
            "<button class=\"h-it {} {}\" data-k=\"{}\" data-id=\"{}\" data-a=\"ok\" data-v=\"{}\" tabindex=\"-1\" {}>{}<span class=\"n\">{}</span>{}{}</button>",
            class, if id == self.on.focus { "vu" } else { "" }, id, id, id, more, before, name, when(!value.is_empty(), || html!("<span class=\"v\">{}</span>", value)), after
        )
    }
    fn plain(&self, id: &str, name: &str, class: &str) -> Html {
        self.item(id, name, "", class, Html::default(), Html::default(), Html::default())
    }

    fn list(&self) -> Html {
        if let Some(l) = &self.on.log { return self.log_list(l) }
        let none = Html::default;
        if self.on.level == 0 {
            let one = |s: &Section| { let shut = self.locked(s).is_some(); self.item(s.key, &self.title_of(s.key), "", if shut { "verr" } else { "" }, picto(s.icon), picto_c(if shut { "cadenas" } else { "suite" }, "fl"), none()) };
            let of = |k: Scope| self.sections().iter().filter(|s| s.scope == k).map(one).collect::<Vec<Html>>();
            if self.on.app { return html!("{}", of(Scope::App)) }
            let group = |k: Scope, name: &str| { let l = of(k); when(!l.is_empty(), || html!("<h2 class=\"h-gr\">{}{}</h2>{}", side(k == Scope::Computer), name, l)) };
            return html!("{}{}", group(Scope::Device, &self.own.device), group(Scope::Computer, &self.who.name));
        }
        let Some(s) = self.section() else { return none() };
        if let Some(why) = self.locked(s) {
            let w = self.set.asleep.as_ref();
            let by = w.and_then(|w| w.by.as_ref()).map_or("", |b| b.1.as_str());
            let vars = [("c", self.who.name.as_str()), ("par", by)];
            let state = w.map_or(Rising::Rest, |w| w.state);
            let (title, told, call) = if why == "hors" {
                let told = match state { Rising::Sending => tx("settings.wake.envoi").into(), Rising::Waiting => txv("settings.wake.attenteT", &vars), Rising::Silent => txv("settings.wake.rienT", &vars), _ => self.say(t("itsSettingsWillBeBack"), &vars) };
                let call = match state { Rising::Sending => tx("settings.wake.envoi").into(), Rising::Waiting => txv("settings.wake.attente", &vars), _ => t("wake").to_string() };
                (self.say(t("isOffline"), &[]), told, Some(call))
            } else {
                (t("theseSettingsNeedATrusted").to_string(), t("youCanChooseYourPicture").to_string(), None)
            };
            return html!("<div class=\"h-verr\">{}<h2>{}</h2><p>{}</p></div>{}{}", picto("cadenas"), title, told, call.map(|c| self.plain("reveiller", &c, "pr")), self.plain("retour", t("back"), ""));
        }
        if self.on.level == 1 {
            let l: Vec<Html> = self.rows().map(|r| {
                let (class, more) = match r.control { Control::Switch(on) => (if on { "oui" } else { "nonn" }, html!("role=\"switch\" aria-checked=\"{}\"", on)), _ if self.dead(r) => ("off", Html("aria-disabled=\"true\"".into())), _ => ("", none()) };
                self.item(r.key, &self.label(r), &self.value(r), class, none(), none(), more)
            }).collect();
            let phone = when(matches!(s.key, "apps" | "pret"), || html!("<p class=\"h-tel-n\">{}<span><b>{}</b>{}</span></p>", picto("phone"), t("setThisUpOnA"), t("titlesFriendsAndTimeSlots")));
            return html!("{}{}", l, phone);
        }
        let Some(r) = self.row(&self.on.row) else { return none() };
        if slides(r.key) {
            let v = self.on.slider;
            let max = if let Control::Slider { max, .. } = r.control { max } else { 100 };
            let debit = r.key == "debit";
            let part = if debit { (v as f32 / 5.0).ln() / (max as f32 / 5.0).ln() } else { v as f32 / 100.0 };
            let said = if debit { thousands(v) } else { percent(v) };
            return html!(
                "<button class=\"h-reg h-it {}\" data-k=\"reg\" data-id=\"reg\" data-a=\"ok\" data-v=\"reg\" tabindex=\"-1\" role=\"slider\" aria-label=\"{}\"><span class=\"g\"><b>{}</b>{}</span><i class=\"pi\" style=\"--p:{}%\"></i><span class=\"b\"><kbd>{}</kbd><kbd>{}</kbd>{}</span></button>{}",
                if self.on.focus == "reg" { "vu" } else { "" }, self.label(r), said, when(debit, || Html("<small>Mbit/s</small>".into())), format!("{:.1}", part.clamp(0.0, 1.0) * 100.0), picto("retour"), picto("suite"), t("adjust"),
                when(debit && self.set.picture.mbps_by_hand, || self.plain("debauto", &txv("settings.debit.reprendre", &[("x", &thousands(self.set.picture.now.auto_mbps))]), ""))
            );
        }
        let on = r.at();
        let l: Vec<Html> = self.options(r).iter().enumerate().map(|(i, o)| {
            let class = format!("op{}{}", if i == on { " la" } else { "" }, if o.off { " off" } else { "" });
            self.item(&format!("o{i}"), &o.name, "", &class, Html("<i class=\"co\"></i>".into()), none(), html!("role=\"radio\" aria-checked=\"{}\" {}", i == on, super::reglages::attr(o.off, "aria-disabled=\"true\"")))
        }).collect();
        html!("{}", l)
    }
    /// Sans effet tant qu'un autre réglage est coupé.
    pub fn dead(&self, r: &Row) -> bool {
        r.off || r.key == "nettete" && self.row("agrandir").is_some_and(|a| a.at() == 0)
    }

    fn head(&self) -> Html {
        let (a, b) = if self.on.log.is_some() { (t("appSettings").into(), tx("settings.setting.journal.label").to_string()) } else {
            let name = || if self.on.app { t("appSettings").to_string() } else { self.who.name.clone() };
            match self.on.level {
                0 if self.on.app => ("KyberNow Link".to_string(), t("appSettings").to_string()),
                0 => (self.who.name.clone(), t("yourComputer").into()),
                1 => (name(), self.title_of(&self.on.section)),
                _ => (self.title_of(&self.on.section), self.row(&self.on.row).map_or(String::new(), |r| self.label(r))),
            }
        };
        html!("{}<div><p>{}</p><h1>{}</h1></div>", if self.on.app { symbol("link") } else { petit(self.who.tint, !self.off()) }, a, b)
    }

    fn hints(&self) -> Html {
        let back = html!("<span><kbd>{}</kbd>{}</span>", picto("retour"), t("back"));
        if self.on.level == 2 && slides(&self.on.row) { return html!("{}<span><kbd class=\"r\"></kbd>{}</span>", back, t("confirm")) }
        html!("{}<span><kbd class=\"hb\"></kbd>{}</span><span><kbd class=\"r\"></kbd>{}</span>", back, t("move"), t("choose"))
    }

    // MARK: L'aperçu

    /// Le réglage visé, et le choix que l'on essaie du regard.
    pub fn aimed(&self) -> (&'a str, Option<usize>) {
        match self.on.level {
            1 => (self.row(&self.on.focus).map_or("", |r| r.key), None),
            2 if slides(&self.on.row) => (self.row(&self.on.row).map_or("", |r| r.key), Some(self.on.slider as usize)),
            2 => {
                let Some(r) = self.row(&self.on.row) else { return ("", None) };
                let i = self.on.focus.strip_prefix('o').and_then(|i| i.parse().ok()).filter(|i| r.why_not(*i).is_none());
                (r.key, i)
            }
            _ => ("", None),
        }
    }
    /// L'image telle qu'elle serait avec ce que l'on vise.
    pub fn picture(&self) -> Image {
        let (key, k) = self.aimed();
        k.map_or(self.set.picture.now, |k| self.set.preview.image(self.set, key, k))
    }
    /// L'aperçu montre l'agrandissement plutôt que la vidéo ; et du texte plutôt que le jeu.
    pub fn shows_upscale(&self) -> bool {
        self.is_picture() && matches!(self.aimed().0, "agrandir" | "nettete")
    }
    pub fn shows_text(&self) -> bool {
        let (key, k) = self.aimed();
        (if key == "profil" { k.unwrap_or(self.set.picture.profile) } else { self.set.picture.profile }) == 1 || self.picture().colours == 1
    }
    fn is_picture(&self) -> bool {
        !self.on.app && self.on.log.is_none() && self.on.section == "image"
    }
    /// L'aperçu a besoin des images de la comparaison.
    pub fn compares(&self) -> bool {
        self.is_picture()
    }

    fn preview(&self) -> Html {
        if let Some(l) = &self.on.log { return self.log_view(l) }
        let (key, k) = self.aimed();
        if self.is_picture() {
            let size = (GLASS.0 as f32, GLASS.1 as f32);
            let base = Glass { class: "h-vi", size, cut: first_cut(size.0, size.1), pictures: (PLAIN, HERE), words: Default::default(), label: "", hdr: false, line: 3.0, which: 0, handle: false };
            if self.shows_upscale() {
                let before = tx("settings.upscaling.avant").to_string();
                let on = if key == "agrandir" { k.unwrap_or(self.at("agrandir")) } else { self.at("agrandir") } == 1;
                return glass(&Glass { pictures: (SOFT, CRISP), words: (before.clone(), if on { tx("settings.upscaling.apres").into() } else { before }), ..base });
            }
            let i = self.picture();
            return glass(&Glass { words: (self.who.name.clone(), tx("settings.comparison.ici").into()), hdr: i.colours == 2 && !self.shows_text(), line: line_of(i.mbps), ..base });
        }
        if self.on.app {
            return match self.on.section.as_str() {
                "appareil" if key == "journal" => self.log_inside(),
                s => self.card(s),
            };
        }
        let at = |x: &str| match k { Some(k) if x == key => k, _ => self.at(x) };
        let launch = self.set.launches.first();
        let app = if key == "ouvrir" { k } else { None }.or(launch.map(|l| l.app)).unwrap_or(self.at("ouvrir"));
        let guests = match &self.set.sharing { Some(s) if self.on.section != "pret" => s.guests.iter().map(|g| (g.name.clone(), g.role)).collect(), _ => vec![(self.friend().to_string(), 1)] };
        tv_scene(&self.on.section, &Facts {
            at: &at,
            name: &self.who.name,
            device: &self.own.device,
            guests,
            launch: (app, String::new(), String::new()),
            wake: self.set.asleep.as_ref(),
            loan: &self.set.loan,
            versions: (&self.set.versions.0, &self.set.versions.1),
            running: self.set.update == Update::Running,
            app: self.row("ouvrir").and_then(|r| r.words().get(r.at()).cloned()),
            steps: self.set.last.as_ref().map_or([0.0; 6], |l| l.steps),
            tint: self.who.tint,
            desktop: self.set.picture.profile == 1,
        })
    }
    fn at(&self, key: &str) -> usize {
        self.row(key).map_or(0, Row::at)
    }

    /// Les réglages de l'app : une fiche par rubrique.
    fn card(&self, s: &str) -> Html {
        let pairs = |l: &[(String, String)]| l.iter().map(|(a, b)| html!("<div><dt>{}</dt><dd>{}</dd></div>", a, b)).collect::<Vec<Html>>();
        match s {
            "comptes" => {
                let l: Vec<Html> = self.own.accounts.iter().map(|a| html!("<li>{}<span><b>{}</b><small>{}</small></span></li>", petit(a.tint, true), a.name, a.mail)).collect();
                html!("<div class=\"h-fi cp\"><h3>{}</h3><ul>{}</ul><p>{}</p></div>", t("comptes.0"), l, t("comptes.1"))
            }
            "general" => html!("<div class=\"h-fi la\">{}<h3>{}</h3><p>{}</p></div>", petit(super::Tint::Spectre, true), t("langue.0"), t("langue.1")),
            "appareil" => html!("<div class=\"h-fi\"><h3>{}</h3><dl>{}</dl></div>", if self.is_tv() { t("faits.whatThisTvCanDo") } else { &self.own.device }, pairs(&self.own.facts)),
            "raccourcis" => html!("<div class=\"h-fi\"><h3>{}</h3><dl>{}</dl></div>", tx("settings.section.raccourcis.title"), pairs(&self.own.shortcuts)),
            "apropos" => html!("<div class=\"h-fi ap\">{}<h3>KyberNow Link</h3><p class=\"mono\">{}</p></div>", symbol("link"), self.own.version),
            _ => Html::default(),
        }
    }

    // MARK: Ce qu'il fait, et ce que ça change

    fn legend(&self) -> Html {
        if self.on.log.is_some() { return Html::default() }
        let p = &self.set.picture;
        if let Some(i) = self.on.test {
            return html!("<div class=\"h-l1\"><h2>{}</h2><em>{} / 5</em></div><p>{}</p>", t("testRunning"), i + 1, self.say(list("settings.test.etapes").get(i).copied().unwrap_or(""), &[]));
        }
        let (title, told, note) = match self.on.level {
            0 => {
                let s = self.sections().iter().find(|s| s.key == self.on.focus);
                let note = if self.on.app { "forAllYourComputersOn" } else if s.is_some_and(|s| s.scope == Scope::Computer) { "forAllYourDevices" } else { "forThisTvOnly" };
                let note = match note {
                    // Un boîtier ou un ordinateur branché à la télé n'est pas la télé.
                    "forThisTvOnly" if !self.is_tv() => txv("settings.seulMoi", &[("lemoi", &self.own.device_inline)]),
                    "forAllYourComputersOn" if !self.is_tv() => tx("settings.vautApp").into(),
                    n => t(n).to_string(),
                };
                (self.title_of(&self.on.focus), self.help_of(&self.on.focus), note)
            }
            _ if self.section().is_some_and(|s| self.locked(s).is_some()) => (self.title_of(&self.on.section), self.help_of(&self.on.section), t("forAllYourDevices").into()),
            1 => {
                let Some(r) = self.row(&self.on.focus) else { return Html::default() };
                let told = if r.next { format!("{} {}.", self.told(r), tx("settings.prochaine")) } else { self.told(r) };
                let note = if r.key != "debit" { String::new() } else if p.mbps_by_hand { t("setByHand").into() } else { txv("settings.tv.chosenBy", &[("p", tx(&format!("settings.profils.noms.{}", p.profile)))]) };
                (self.label(r), told, note)
            }
            _ => {
                let Some(r) = self.row(&self.on.row) else { return Html::default() };
                if slides(r.key) { (self.label(r), self.told(r), String::new()) } else {
                    let i = self.on.focus.strip_prefix('o').and_then(|i| i.parse::<usize>().ok()).unwrap_or(0);
                    let l = self.options(r);
                    let Some(o) = l.get(i) else { return Html::default() };
                    (o.name.clone(), o.told.clone(), if o.off { t("notPossibleHere").into() } else if i == r.at() { t("rightNow").into() } else { String::new() })
                }
            }
        };
        let effects = when(self.is_picture() && !matches!(self.aimed().0, "agrandir" | "nettete" | "garder" | "caler"), || {
            let i = self.picture();
            let e = Effects::of(&i, p.net, p.limit.as_ref().map(|l| l.0), p.screen);
            let f = |k: &str| tx(&format!("settings.effets.{k}"));
            html!(
                "<dl class=\"h-ef\"><div><dt>{}</dt><dd>{}<span>{}</span></dd></div><div><dt>{}</dt><dd>{}<span>{}</span></dd></div><div><dt>{}</dt><dd><b>{} Mbit/s</b><span>{}</span></dd></div></dl>",
                f("net"), five(e.sharp, ""), f(&format!("netT.{}", e.sharp - 1)), f("delai"), five(e.delay, if e.over { "mal" } else { "" }), f(&format!("delaiT.{}", e.delay_text)), f("debit"), thousands(i.mbps), f(&format!("debitT.{}", e.bitrate_text))
            )
        });
        html!("<div class=\"h-l1\"><h2>{}</h2>{}</div><p>{}</p>{}", title, when(!note.is_empty(), || html!("<em>{}</em>", note)), told, effects)
    }

    // MARK: Le journal

    fn log_list(&self, l: &Log) -> Html {
        let e = |k: &str| tx(&format!("settings.tv.endDates.{k}"));
        let said = |a: &str, b: &str| html!("<div class=\"h-jt\"><p class=\"gd\">{}</p>{}</div>", a, when(!b.is_empty(), || html!("<p>{}</p>", b)));
        let cancel = || self.plain("annuler", tx("settings.test.annuler"), "");
        let done = |c: &str| self.plain("fini", e("done"), c);
        let wait = |k: &str| html!("<div class=\"h-jt\"><p class=\"gd\">{}</p><i class=\"h-att\"></i></div>{}", e(k), cancel());
        match l {
            Log::Inside => html!("{}{}{}", said(e("aTextFileThatTells"), e("nothingHasBeenSentYet")), self.plain("voir", e("showTheQrCode"), "pr"), cancel()),
            Log::Preparing => wait("preparingTheLog"),
            Log::Sending => wait("uploadingTheLog"),
            Log::Code(_) => html!("{}{}", said(e("scanThisQrCodeWith"), e("encryptedOnThisDeviceOnly")), done("")),
            Log::Opened => html!("{}{}", said(e("logOpenedOnThePhone"), e("saveItOrShareIt")), done("pr")),
            Log::Expired => html!("{}{}{}", said(e("thisQrCodeHasExpired"), e("theUploadedLogHasBeen")), self.plain("nouveau", e("newQrCode"), "pr"), cancel()),
            Log::NoRelay => html!("{}{}{}", said(e("theRelayIsntAnswering"), e("checkTheInternetConnectionThen")), self.plain("encore", tx("settings.wake.encore"), "pr"), cancel()),
            Log::OldRelay => html!("{}{}", said(e("thisRelayDoesntTakeLogs"), e("itsManagerNeedsToUpdate")), done("")),
            Log::TooMany => html!("{}{}", said(e("tooManyUploads"), e("tryAgainInAnHour")), done("")),
        }
    }
    fn log_inside(&self) -> Html {
        let e = |k: &str| tx(&format!("settings.tv.endDates.{k}"));
        let l = |k: &str, icon: &str| { let l: Vec<Html> = list(&format!("settings.tv.endDates.{k}")).iter().map(|x| html!("<li>{}<span>{}</span></li>", picto(icon), x)).collect(); l };
        html!("<div class=\"h-fi jo\"><div><h3>{}</h3><ul class=\"oui\">{}</ul></div><div><h3>{}</h3><ul class=\"non\">{}</ul></div></div>", e("whatTheLogContains"), l("oui", "ok"), e("neverInIt"), l("refused", "non"))
    }
    fn log_view(&self, l: &Log) -> Html {
        let code = || self.qr.map(|(p, n)| super::parcours::qr(p, *n));
        match l {
            Log::Inside => self.log_inside(),
            Log::Code(left) => html!("<div class=\"h-qr\">{}<b class=\"mono\">{}</b></div>", code(), txv("settings.tv.endDates.minLeft", &[("m", &left.to_string())])),
            Log::Preparing | Log::Sending => html!("<div class=\"h-qr att\">{}</div>", code()),
            Log::Opened => html!("<div class=\"h-fi ce\">{}{}</div>", picto_c("phone", "gr"), picto_c("ok", "ok")),
            l => html!("<div class=\"h-fi ce mal\">{}</div>", picto_c(match l { Log::Expired => "horloge", Log::NoRelay => "nuage", _ => "info" }, "gr")),
        }
    }

    /// L'écran entier. `turn` : la liste vient de changer (son heure, en revenant), et celle qui s'efface.
    pub fn html(&self, turn: Option<(f64, bool, Html)>) -> Html {
        let (moves, ghost) = match turn {
            Some((at, back, h)) => {
                let way = if back { "-1" } else { "1" };
                (html!("data-mouv=\"passe\" data-t=\"{}\" data-sens=\"{}\" data-items=\".h-li>*\"", at, way), Some(html!("<div class=\"m-fantome\" data-mouv=\"fantome\" data-t=\"{}\" data-sens=\"{}\">{}</div>", at, way, h)))
            }
            None => (Html::default(), None),
        };
        let (up, down) = self.on.more;
        html!(
            "<div class=\"h-tv\"><header class=\"h-th\">{}</header><div class=\"h-cadre {} {}\"><div class=\"h-li\" style=\"translate:0px {}px\" {}>{}{}</div></div><section class=\"h-ap\">{}</section><div class=\"h-leg\" role=\"status\">{}</div><div class=\"t-aide h-aide d2\">{}</div>{}</div>",
            self.head(), if up { "ha" } else { "" }, if down { "ba" } else { "" }, -self.on.shift, moves, self.list(), ghost, self.preview(), self.legend(), self.hints(),
            self.on.notice.as_ref().map(|(x, at, closing)| html!("<p class=\"h-dit\" role=\"status\" data-mouv=\"{}\" data-t=\"{}\" data-items=\"none\">{}<span>{}</span>{}</p>", if *closing { "ferme" } else { "ouvre" }, at, picto("ok"), x, when(!closing, super::reglages::front)))
        )
    }
    pub fn leaving(&self) -> Html {
        self.list()
    }
}

/// Les phrases d'un texte.
fn sentences(x: &str) -> impl Iterator<Item = &str> {
    x.split_inclusive(". ").map(|s| s.trim_end())
}

/// Ce que choisit un profil, en une ligne.
pub fn profile_line(c: &super::reglages::Choice) -> String {
    let (a, b) = choice_words(c);
    format!("{a} · {b}")
}
