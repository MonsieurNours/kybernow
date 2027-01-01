//! Le corps de chaque rubrique des réglages, sauf Image : son dessin, ce qui lui est propre, puis ses lignes.

use super::accueil::cover;
use super::parcours::tiles;
use super::reglages::{Codec, Control, Launch, More, Net, RelayCheck, Rising, Row, Section, Update, View, Wake, attr, heading};
use super::{Tint, bt, btv, petit, picto, symbol, voyant, when};
use crate::cristal::Html;
use crate::html;
use crate::textes::{tx, txv};

/// Les origines des titres, et leur nom court.
const SOURCES: [(&str, &str); 4] = [("steam", "Steam"), ("epic", "Epic"), ("gog", "GOG"), ("ubisoft", "Ubisoft")];
/// Titres montrés avant « Voir les titres ».
const FIRST_TITLES: usize = 8;

fn control(c: Html) -> More {
    More { control: Some(c), ..More::default() }
}
fn wide(c: Html) -> More {
    More { control: Some(c), large: Some(true), ..More::default() }
}
fn icon_button(act: &str, value: &str, icon: &str, name: &str) -> Html {
    html!("<button class=\"o-ic\" data-a=\"{}\" data-v=\"{}\" aria-label=\"{}\">{}</button>", act, value, name, picto(icon))
}

impl View<'_> {
    pub(super) fn body(&self, key: &str, s: Option<&Section>) -> Html {
        let Some(s) = s else { return if key == "fiche" { self.card() } else { Html::default() } };
        match key {
            "image" => self.picture_body(s),
            "son" | "ecrans" => html!("{}{}", self.scene(key), self.rows(s, "", |_| None)),
            "commandes" => html!("{}{}", self.scene(key), self.rows(s, "", |r| match r.key {
                "menu" => Some(wide(self.session_menu(r))),
                "manette" => Some(More { after: Some(self.pad_view(r)), ..More::default() }),
                _ => None,
            })),
            "connexion" => self.network(s),
            "veille" => self.sleep(s),
            "apps" => self.apps(s),
            "invites" => self.guests(s),
            "pret" => self.lending(s),
            "videos" => self.videos(s),
            "maj" => self.station(s),
            "comptes" => self.accounts(s),
            "appareil" => self.device(s),
            "raccourcis" => self.shortcuts(s),
            "playstation" => self.playstation(s),
            "majapp" => self.rows(s, "", |r| (r.key == "versionapp").then(|| self.app_version(r))),
            "apropos" => html!("<div class=\"rg-apr\">{}<p><b>KyberNow Link</b><span class=\"mono\">{}</span></p></div>{}", symbol("link"), self.own.version, self.rows(s, "", |_| None)),
            _ => self.plain_rows(Some(s)),
        }
    }

    /// Ce que les jeux voient : sans le pilote, une manette Xbox quoi que l'on choisisse.
    fn pad_view(&self, r: &Row) -> Html {
        let (at, known) = (r.at(), self.set.pad_driver);
        let (driver, xbox) = (known == Some(true), at == 2 || known == Some(false));
        let l: Vec<Html> = (if xbox { [2, 2, 0, 0, 0, 0] } else { [2, 2, 2, 2, 2, 1] }).iter().enumerate().map(|(i, k)| {
            let (icon, said) = match k { 2 => ("ok", "oui"), 1 => ("horloge", "pas"), _ => ("non", "non") };
            html!("<li data-k=\"m{}\" class=\"e{}\">{}<span>{}</span><small>{}</small></li>", i, k, picto(icon), tx(&format!("settings.gamepadView.rows.{i}")), tx(&format!("settings.gamepadView.{said}")))
        }).collect();
        html!(
            "<div class=\"rg-marche\">{}{}<p class=\"rg-nb\">{}</p></div>",
            // Rien ne se promet tant que l'ordinateur n'a pas répondu.
            (known.is_some() || at == 2).then(|| html!("<h5>{}</h5><ul>{}</ul>", tx("settings.gamepadView.titre"), l)),
            when(!driver && known.is_some() && self.set.pad_driver_installs && at != 2, || html!("<div data-pli=\"pil\"><p class=\"rg-av\">{}</p></div>", self.say(tx("settings.gamepadView.pilote")))),
            tx("settings.gamepadView.triche")
        )
    }

    fn network(&self, s: &Section) -> Html {
        let blocked = !self.set.direct_allowed;
        html!("{}{}{}", when(self.set.last.is_some(), || self.scene("connexion")), self.last_session(), self.rows(s, "", |r| match r.key {
            "chemin" => Some(wide(self.route())),
            "directe" if blocked => Some(More { off: true, after: Some(html!("<p class=\"rg-av\">{}</p>", self.say(tx("settings.path.adm")))), ..control(html!("<span class=\"o-etat\">{}</span>", tx("settings.no"))) }),
            "directe" if self.set.direct_for_all => Some(More { after: Some(html!("<p class=\"rg-av\">{}</p>", self.say(tx("settings.path.tous")))), ..More::default() }),
            "invrelais" => Some(control(html!("<span class=\"o-etat rg-fixe\">{}{}</span>", picto("cadenas"), tx("settings.path.toujours")))),
            _ => None,
        }))
    }

    /// Où en est le réveil de cet ordinateur. `here` : c'est le sien, pas celui d'un voisin.
    fn rising(&self, w: &Wake, here: bool) -> Html {
        let by = w.by.as_ref().map_or("", |b| b.1.as_str());
        let k = match w.state { Rising::Rest => "repos", Rising::Sending => "envoi", Rising::Waiting => "attente", Rising::Silent => "rien", Rising::Online => "ligne" };
        let going = matches!(w.state, Rising::Sending | Rising::Waiting);
        let say = |k: &str| txv(&format!("settings.wake.{k}"), &[("c", &w.who), ("par", by)]);
        let told = if let Some(s) = &w.said { s.clone() } else if w.state == Rising::Sending { String::new() } else if w.by.is_none() { tx("settings.wake.aucun").into() } else { say(&format!("{k}T")) };
        let note = self.set.demo.wake.as_ref();
        let end = match &w.by {
            Some((id, _)) if here && w.state != Rising::Online => Some(html!("<div class=\"rg-bts\" {}>{}{}</div>", attr(going, "inert=\"\""), btv(tx(if w.state == Rising::Silent { "settings.wake.encore" } else { "settings.wake.bouton" }), "reveille", &format!("{}|{id}", w.who_id), "pr", ""), note.map(|n| html!("<small>{}</small>", n)))),
            _ if here => None,
            _ => note.map(|n| html!("<p class=\"rg-mq\">{}</p>", n)),
        };
        html!(
            "<div class=\"rg-rev e-{}\"><div role=\"status\">{}<h4>{}</h4><p>{}</p></div>{}{}</div>",
            k, voyant(match w.state { Rising::Online => "", _ if going => "veille", _ => "eteint" }), say(k), told,
            when(w.state == Rising::Silent, || { let l: Vec<Html> = (0..3).map(|i| html!("<li>{}</li>", tx(&format!("settings.wake.pistes.{i}")))).collect(); html!("<div data-pli=\"pis\"><ul class=\"rg-pis\">{}</ul></div>", l) }),
            end
        )
    }

    fn sleep(&self, s: &Section) -> Html {
        let (asleep, near) = (self.set.asleep.as_ref(), self.set.neighbour.as_ref().filter(|_| self.set.asleep.is_none()));
        let by = |r: &Row| wide(super::reglages::segments(r.key, &r.words(), r.at(), &[], &r.label(), &(0..r.words().len()).collect::<Vec<_>>()));
        let rest = Section { rows: s.rows.iter().filter(|r| (r.key != "reveilpar" || asleep.is_none()) && (r.key != "essaireveil" || near.is_some())).cloned().collect(), ..s.clone() };
        let list = self.rows(&rest, "", |r| match r.key {
            "reveil" => {
                let said = if let Control::Fixed(t) = &r.control { t.clone() } else { tx("settings.value.reveil.0").into() };
                Some(control(html!("<span class=\"o-etat\">{}{}</span>{}", voyant(""), said, bt(tx("settings.button.reveil.label"), "admin", "pt", ""))))
            }
            "reveilpar" => Some(by(r)),
            "essaireveil" => near.map(|w| More {
                help: Some(txv("settings.setting.essaireveil.help", &[("c", &w.who), ("n", &self.who.name)])),
                off: self.at("reveille") == 0 || matches!(w.state, Rising::Sending | Rising::Waiting),
                after: when(w.state != Rising::Rest, || html!("<div data-pli=\"rv\">{}</div>", self.rising(w, false))),
                ..control(btv(&txv("settings.button.essaireveil.label", &[("c", &w.who)]), "reveille", &format!("{}|{}", w.who_id, w.by.as_ref().map_or("", |b| b.0.as_str())), "pt", ""))
            }),
            _ => None,
        });
        let first = asleep.map(|w| html!("{}<ul class=\"rg-ls rg-seul\">{}</ul>", self.rising(w, true), s.rows.iter().find(|r| r.key == "reveilpar").map(|r| self.row(r, by(r)))));
        html!("{}{}{}", self.scene("veille"), first, if self.off() { html!("{}<div inert=\"\">{}</div>", self.lock("hors"), list) } else { list })
    }

    fn apps(&self, s: &Section) -> Html {
        let l = &self.set.launches;
        let none = Launch::default();
        let now = l.get(self.on.device).unwrap_or(&none);
        let names = s.rows.iter().find(|r| r.key == "ouvrir").map(|r| r.words()).unwrap_or_default();
        let last = names.len().saturating_sub(1);
        let app = |a: &Launch| match &a.other { Some(o) if a.app >= last => o.clone(), _ => names.get(a.app.min(last)).map_or(String::new(), |n| n.replace('…', "")) };
        let devices: Vec<Html> = l.iter().enumerate().map(|(i, d)| html!(
            "<button role=\"radio\" aria-checked=\"{}\" data-a=\"dev\" data-v=\"{}\">{}<span><b>{}</b><small>{}</small></span></button>",
            i == self.on.device, i, picto(&d.kind), if d.mine { &self.own.device } else { &d.name }, app(d)
        )).collect();
        let tiles_of = |r: &Row| {
            let l: Vec<Html> = r.words().iter().enumerate().map(|(i, n)| {
                let more = i == last;
                html!("<button role=\"radio\" aria-checked=\"{}\" data-a=\"{}\" data-v=\"lance|{}\" {}>{}{}</button>", i == now.app.min(last), if more { "autre" } else { "val" }, i, attr(more && self.on.menu.as_ref().is_some_and(|m| m.of == "autre" && !m.closing), "aria-expanded=\"true\""), now.other.as_ref().filter(|_| more).unwrap_or(n), when(more, || picto("bas")))
            }).collect();
            wide(html!("<div class=\"rg-tuiles\" role=\"radiogroup\" aria-label=\"{}\">{}</div>", r.label(), l))
        };
        let part = |k: &[&str], yes: bool| Section { rows: s.rows.iter().filter(|r| k.contains(&r.key) == yes).cloned().map(|mut r| { match r.key { "fermer" => r.set(now.close as usize), "saufbureau" => r.set(now.not_desktop as usize), _ => {} } r }).collect(), ..s.clone() };
        const OF_TITLES: [&str; 4] = ["titres", "catalogue", "titresinv", "titrespret"];
        let titles = part(&OF_TITLES, true);
        html!(
            "{}<div class=\"rg-apps\"><div class=\"rg-devs\" role=\"radiogroup\" aria-label=\"{}\">{}</div>{}</div>{}",
            self.scene("apps"), tx("settings.apps.pour"), devices,
            self.rows(&part(&OF_TITLES, false), "", |r| match r.key { "ouvrir" => Some(tiles_of(r)), "fermer" | "saufbureau" => Some(More { off: now.app == 0, ..More::default() }), _ => None }),
            when(titles.rows.iter().any(|r| super::reglages::ready(r.key)), || self.titles(&titles))
        )
    }

    /// Les titres trouvés : par origine, avec leur étoile et leur œil.
    fn titles(&self, s: &Section) -> Html {
        let all = &self.set.found;
        let on = self.at("titres") == 1;
        let source = self.on.source.as_deref();
        let many = |k: Option<&str>| all.iter().filter(|t| k.is_none_or(|k| t.source == k)).count();
        let shown: Vec<_> = all.iter().filter(|t| source.is_none_or(|k| t.source == k)).collect();
        let one = |t: &&super::reglages::Found| {
            let (n, id) = (&t.title.name, &t.title.id);
            let from = SOURCES.iter().find(|s| s.0 == t.source).map_or(tx("settings.titles.app"), |s| s.1);
            html!(
                "<li data-k=\"t{}\" class=\"{}\"><span class=\"rg-jaq\">{}</span><span><b>{}</b><small>{}{}</small></span><button class=\"o-ic et\" aria-pressed=\"{}\" data-a=\"favori\" data-v=\"{}\" aria-label=\"{}\">{}</button><button class=\"o-ic oe\" aria-pressed=\"{}\" data-a=\"montrer\" data-v=\"{}\" aria-label=\"{}\">{}</button></li>",
                id, if t.shown { "" } else { "cache" }, cover(&t.title), n, from, if t.shown { String::new() } else { format!(" · {}", tx("settings.titles.cache")) },
                t.title.favourite, id, txv("settings.titles.fav", &[("a", n)]), picto("etoile"), t.shown, id, txv("settings.titles.montre", &[("a", n)]), picto(if t.shown { "oeil" } else { "oeilnon" })
            )
        };
        let list = |l: &[&super::reglages::Found]| l.iter().map(one).collect::<Vec<Html>>();
        let mut chips = vec![(None, tx("settings.titles.tous"))];
        chips.extend(SOURCES.iter().map(|s| (Some(s.0), s.1)));
        chips.push((Some("app"), tx("settings.titles.apps")));
        let chips: Vec<Html> = chips.into_iter().filter(|c| c.0.is_none() || many(c.0) > 0).map(|(k, n)| html!("<button role=\"radio\" aria-checked=\"{}\" data-a=\"filtre\" data-v=\"{}\">{}<small>{}</small></button>", k == source, k.unwrap_or(""), n, many(k))).collect();
        let cut = FIRST_TITLES.min(shown.len());
        let every = self.on.every_title;
        let catalogue = html!(
            "<div class=\"rg-tis\"><div class=\"rg-chips\" role=\"radiogroup\" aria-label=\"{}\">{}</div><ul class=\"rg-titres\">{}</ul>{}<p class=\"rg-nb\" role=\"status\">{}</p></div>",
            tx("settings.titles.filtre"), chips, list(&shown[..cut]),
            when(shown.len() > cut, || html!("{}<button class=\"lien rg-tout\" data-a=\"tout\" aria-expanded=\"{}\"><span>{}</span></button>", when(every, || html!("<div data-pli=\"tout\"><ul class=\"rg-titres suite\">{}</ul></div>", list(&shown[cut..]))), every, if every { tx("settings.titles.moins").to_string() } else { txv("settings.titles.tout", &[("x", &shown.len().to_string())]) })),
            txv("settings.titles.compte", &[("x", &all.iter().filter(|t| t.shown).count().to_string()), ("y", &all.len().to_string())])
        );
        self.rows(s, "rg-lt", |r| match r.key {
            "catalogue" => Some(More { off: !on, ..wide(catalogue.clone()) }),
            "titresinv" => Some(More { off: !on, ..More::default() }),
            "titrespret" => Some(More { help: Some(txv("settings.setting.titrespret.help", &[("a", &self.set.loan.apps.join(", "))])), ..More::default() }),
            _ => None,
        })
    }

    fn guests(&self, s: &Section) -> Html {
        let g = |k: &str| tx(&format!("settings.guests.{k}"));
        let head = match &self.set.sharing {
            None => html!("<div class=\"rg-appel\" {}>{}<p>{}</p></div>", attr(self.at("partage") == 0, "inert=\"\""), bt(g("partager"), "partager", "pr gr", ""), g("away")),
            Some(p) => {
                let ask = p.request.as_ref().map(|(a, b)| html!("<li class=\"rg-dem\">{}<span><b>{}</b><small>{}</small></span>{}{}</li>", voyant("veille"), a, b, bt(g("accepter"), "accepte", "pr pt", ""), bt(g("refuser"), "refuse", "nu pt", "")));
                let l: Vec<Html> = p.guests.iter().enumerate().map(|(i, x)| {
                    let open = self.on.menu.as_ref().is_some_and(|m| m.of == format!("role|{i}") && !m.closing);
                    let role = tx(&format!("settings.guests.roles.{}", x.role));
                    html!("<li><span><b>{}</b><small>{}</small></span><button class=\"rg-sel\" data-a=\"role\" data-v=\"{}\" aria-expanded=\"{}\" aria-label=\"{}, {}\"><span>{}</span>{}</button>{}</li>", x.name, x.detail, i, open, txv("settings.guests.role", &[("p", &x.name)]), role, role, picto("bas"), icon_button("sort", &i.to_string(), "non", &format!("{} {}", g("retirer"), x.name)))
                }).collect();
                html!(
                    "<div class=\"rg-part\"><div class=\"rg-code\"><h4>{}</h4>{}<p>{}</p><div class=\"rg-bts\">{}{}</div></div><ul class=\"rg-gens\">{}{}<li class=\"rg-fin\">{}</li></ul></div>",
                    g("code"), tiles(&p.code), g("aide"), bt(g(if p.copied { "copie" } else { "copier" }), "copier", "pt", if p.copied { "ok" } else { "" }), bt(g("nouveau"), "nouveau", "nu pt", ""), ask, l, bt(g("arreter"), "partager", "pt", "")
                )
            }
        };
        html!("{}{}{}", self.scene("invites"), head, self.rows(s, "", |_| None))
    }

    fn lending(&self, s: &Section) -> Html {
        let p = |k: &str| tx(&format!("settings.pret.{k}"));
        let (l, ok) = (&self.set.loan, self.at("pretok") == 1);
        let closed = || attr(!ok, "inert=\"\"");
        let said = match &l.lent { Some((a, b)) => html!("<b>{}</b> {}", a, b), None => html!("{}", p("note")) };
        let week: Vec<Html> = l.week.iter().enumerate().map(|(i, d)| {
            let day = tx(&format!("settings.pret.jours.{i}"));
            let hour = if crate::i18n::english() { "h" } else { "h" };
            let bar = d.as_ref().map(|(_, a, b)| html!("<i style=\"top:{}%;height:{}%\"></i>", (*a as f32 - 8.0) / 16.0 * 100.0, (b - a) as f32 / 16.0 * 100.0));
            html!("<button data-a=\"creneau\" data-v=\"{}\" aria-pressed=\"{}\"><b>{}</b><span class=\"rg-jour\">{}</span><small>{}</small></button>", i, d.is_some(), day, bar, d.as_ref().map_or("\u{a0}".into(), |(n, a, b)| format!("{n} {a}–{b}\u{a0}{hour}")))
        }).collect();
        let rows = self.rows(s, "", |r| match r.key {
            "permises" => {
                let chips: Vec<Html> = l.apps.iter().enumerate().map(|(i, a)| html!("<button data-a=\"retapp\" data-v=\"{}\" aria-label=\"{}\">{}{}</button>", i, txv("settings.pret.retireApp", &[("a", a)]), a, picto("non"))).collect();
                Some(More { off: !ok, ..control(html!("<span class=\"rg-puces\">{}</span>{}", chips, bt(p("app"), "ajapp", "pt", "plus"))) })
            }
            "pretok" => None,
            _ => Some(More { off: !ok, ..More::default() }),
        });
        html!(
            "{}<div class=\"rg-appel\" {}>{}<p>{}</p></div>{}<div class=\"rg-sem\" {}><div class=\"rg-st\"><div><h4>{}</h4><p>{}</p></div>{}</div><div class=\"rg-jours\">{}</div></div>",
            self.scene("pret"), closed(), bt(p(if l.lent.is_some() { "reprendre" } else { "preter" }), "preter", if l.lent.is_some() { "gr" } else { "pr gr" }, ""), said, rows, closed(), p("semaine"), p("semaineT"), bt(p("ami"), "ami", "pt", "plus"), week
        )
    }

    fn videos(&self, s: &Section) -> Html {
        let v = |k: &str| tx(&format!("settings.videos.{k}"));
        let cannot = matches!(self.set.picture.now.codec, Codec::PyroWave | Codec::Av1);
        let l: Vec<Html> = self.set.videos.iter().enumerate().map(|(i, x)| {
            if self.on.confirm.as_deref() == Some(&format!("v{i}")) {
                return html!("<li><span>{}</span>{}{}</li>", v("confirme"), btv(v("supprimer"), "efface", &x.id, "pt", ""), bt(v("annuler"), "conf", "nu pt", ""));
            }
            let name = |k: &str| format!("{}, {}", v(k), x.when);
            html!(
                "<li>{}<span><b>{}</b><small>{}</small></span>{}{}{}</li>",
                x.picture.as_ref().map(|p| html!("<i class=\"rg-min\" style=\"background-image:url({})\"></i>", p)), x.when, x.detail,
                icon_button("lire", &x.id, "lire", &name("lire")), icon_button("telecharger", &x.id, "telecharger", &name("telecharger")), icon_button("conf", &format!("v{i}"), "corbeille", &name("supprimer"))
            )
        }).collect();
        html!(
            "{}{}{}{}<ul class=\"rg-vids\">{}</ul>",
            self.scene("videos"), when(cannot, || html!("<p class=\"rg-av bloc-av\">{}</p>", self.say(v("format")))), self.rows(s, "", |_| None), heading(v("titre")),
            if l.is_empty() { html!("<li class=\"d2\">{}</li>", v("vide")) } else { html!("{}", l) }
        )
    }

    fn station(&self, s: &Section) -> Html {
        let u = |k: &str| tx(&format!("settings.stationUpdate.{k}"));
        let rows = self.rows(s, "", |r| (r.key == "version" && !matches!(r.control, Control::Fixed(_))).then(|| control(match &self.set.update {
            Update::Running => html!("<span class=\"o-etat\">{}{}</span>", voyant("veille"), u("cours")),
            Update::Ready(n) => html!("<span class=\"o-etat\">{}{}</span>{}", voyant("veille"), txv("settings.stationUpdate.dispo", &[("version", n)]), btv(tx("settings.button.version.done"), "fait", "version|1", "pr pt", "")),
            now => html!("<span class=\"o-etat\">{}{}</span>{}", voyant(""), u("ajour"), btv(if *now == Update::Checking { u("cherche") } else { tx("settings.button.version.label") }, "fait", "version|0", "pt", "")),
        })));
        html!("{}{}{}", self.scene("maj"), rows, when(self.set.picture.net == Net::Relay, || html!("<p class=\"d2 rg-pied\">{}</p>", u("away"))))
    }

    /// La fiche : son nom, sa teinte, ce que l'on sait de lui, le retirer.
    fn card(&self) -> Html {
        let c = |k: &str| tx(&format!("settings.computerCard.{k}"));
        let name = match &self.on.typing { Some(("nom", t)) => t.clone(), _ => self.who.name.clone() };
        let facts = self.set.facts.iter().cloned().chain([c(if self.set.trusted { "acces" } else { "accesNon" }).to_string()]);
        let l: Vec<Html> = facts.enumerate().filter(|f| !f.1.is_empty()).map(|(i, v)| html!("<div><dt>{}</dt><dd class=\"{}\">{}</dd></div>", tx(&format!("settings.computerCard.lignes.{i}")), if i == 2 || i == 3 { "mono" } else { "" }, v)).chain(self.set.more_facts.iter().map(|(k, v)| html!("<div><dt>{}</dt><dd>{}</dd></div>", k, v))).collect();
        let tints: Vec<Html> = [Tint::Spectre, Tint::Glacier].iter().map(|t| html!("<button role=\"radio\" aria-checked=\"{}\" data-a=\"teinte\" data-v=\"{}\">{}{}</button>", *t == self.who.tint, t.name(), petit(*t, true), tx(&format!("link.teintes.{}", t.name())))).collect();
        let sure = self.on.confirm.as_deref() == Some("pc");
        html!(
            "<div class=\"rg-fiche\"><div class=\"rg-gros\">{}</div><div><label class=\"champ\"><span>{}</span><input data-a=\"champ\" data-v=\"nom\" data-ch=\"nom\" data-valeur=\"{}\"></label><h4>{}</h4><p class=\"d2\">{}</p><div class=\"rg-teintes\" role=\"radiogroup\" aria-label=\"{}\">{}</div></div></div>{}<dl class=\"rg-dl\">{}</dl><div class=\"rg-ret\"><p>{}<small>{}</small></p>{}</div>",
            petit(self.who.tint, !self.off()), c("nom"), name, c("teinte"), c("teinteT"), c("teinte"), tints, heading(c("infos")), l,
            if sure { self.say(c("confirme")) } else { c("retirer").into() }, self.set.kept.clone().unwrap_or_else(|| self.say(c("retirerT"))),
            if self.set.kept.is_some() { Html::default() } else if sure { html!("{}{}", bt(c("oui"), "retire", "pt", ""), bt(c("non"), "conf", "nu pt", "")) } else { btv(c("oui"), "conf", "pc", "pt", "") }
        )
    }

    // MARK: Les réglages de l'app

    fn accounts(&self, s: &Section) -> Html {
        let a = |k: &str| tx(&format!("settings.app.{k}"));
        let l: Vec<Html> = self.own.accounts.iter().enumerate().map(|(i, c)| {
            let end = if self.on.confirm.as_deref() == Some(&format!("c{i}")) {
                html!("<em>{}</em>{}{}", self.say(a("sortirQ")), btv(a("sortir"), "sortir", &c.id, "pt", ""), bt(a("annuler"), "conf", "nu pt", ""))
            } else {
                html!("{}{}", btv(a("gerer"), "gerer", &c.id, "pt", ""), btv(a("sortir"), "conf", &format!("c{i}"), "nu pt", ""))
            };
            html!("<li>{}<span><b>{}</b><small>{}{}</small><small class=\"mono\">{}</small></span>{}</li>", petit(c.tint, true), c.name, c.mail, when(c.sso, || html!(", {}", a("sso"))), c.relay, end)
        }).collect();
        let relay = when(self.on.relay_open, || {
            let (class, said) = match self.own.relay {
                RelayCheck::Wrong => ("p-err", a("relaisF").to_string()),
                RelayCheck::Found => ("d2", a("relaisV").into()),
                RelayCheck::None => ("d2", txv("settings.app.relaisT", &[("relais", &self.own.usual_relay)])),
            };
            html!("<div data-pli=\"relais\"><div class=\"rg-relais\"><label class=\"champ {}\"><span>{}</span><input id=\"rg-relais\" class=\"mono\" data-a=\"champ\" data-v=\"relais\" data-ch=\"relais\" placeholder=\"{}\" data-valeur=\"{}\"></label>{}<p class=\"{}\" role=\"status\">{}</p></div></div>", if self.own.relay == RelayCheck::Wrong { "faux" } else { "" }, a("relais"), a("relaisE"), self.on.relay_text, bt(a("continuer"), "relaisok", "pr", ""), class, said)
        });
        html!(
            "<ul class=\"rg-cpts\">{}</ul><div class=\"rg-bts\">{}{}</div>{}{}",
            l, bt(a("ajouter"), "ajoutercompte", "", "plus"), bt(&format!("{}…", a("relais")), "relais", "nu", ""), relay, self.rows(s, "", |_| None)
        )
    }

    fn device(&self, s: &Section) -> Html {
        let a = |k: &str| tx(&format!("settings.app.{k}"));
        let l: Vec<Html> = self.own.decodes.iter().map(|(n, how)| html!("<li>{}<b>{}</b><span>{}</span></li>", voyant(""), n, if how.is_empty() { a("decodeOui") } else { how })).collect();
        html!(
            "<div class=\"rg-dec\"><div><h4>{}</h4><p>{}</p><dl class=\"rg-dl\"><div><dt>{}</dt><dd>{}</dd></div></dl></div><ul>{}</ul></div>{}",
            self.say(a("decode")), a("decodeT"), self.own.chip, self.own.display, l,
            self.rows(s, "", |r| match r.key {
                "hdrcal" => Some(control(html!("<span class=\"o-etat\">{}</span>{}", self.own.hdr, bt(tx("settings.button.hdrcal.label"), "hdrcal", "pt", "")))),
                "testpad" => Some(More { after: when(self.on.pad_open, || { use super::manette::{Button, Pad, glyphs}; let l: Vec<Html> = [Button::A, Button::B, Button::X, Button::Y].iter().flat_map(|b| glyphs(Pad::Ps, *b)).chain(["L1", "R1", "L2", "R2"].iter().map(|k| html!("{}", k))).map(|k| html!("<button>{}</button>", k)).collect(); html!("<div data-pli=\"pad\"><div class=\"rg-pad\" role=\"group\">{}</div></div>", l) }), ..More::default() }),
                _ => None,
            })
        )
    }

    fn shortcuts(&self, s: &Section) -> Html {
        let l: Vec<Html> = self.own.shortcuts.iter().map(|(k, n)| html!("<li><kbd>{}</kbd><span>{}</span></li>", k, n)).collect();
        html!("<p class=\"rg-tenez\">{}</p><ul class=\"rg-touches\">{}</ul>{}", self.own.shortcuts_lead, l, self.rows(s, "", |_| None))
    }

    fn playstation(&self, s: &Section) -> Html {
        let a = |k: &str| tx(&format!("settings.app.{k}"));
        self.rows(s, "", |r| match r.key {
            "psn" => {
                let l: Vec<Html> = self.own.psn.iter().map(|(n, k)| html!("<li>{}<b>{}</b><span>{}</span></li>", picto("accounts"), n, k)).collect();
                Some(wide(html!("<ul class=\"rg-psn\">{}</ul><div class=\"rg-bts\">{}{}</div>", l, bt(a("ajouterPsn"), "ajouterpsn", "pt", "plus"), bt(a("envoyer"), "envoyerpsn", "nu pt", ""))))
            }
            "consoles" => {
                let l: Vec<Html> = self.own.consoles.iter().map(|c| html!("<li>{}<b>{}</b><span>{}</span>{}</li>", picto("pad"), c.name, c.detail, if c.paired { html!("<em>{}{}</em>", voyant(""), a("associee")) } else { btv(a("associer"), "associer", &c.id, "pt", "") })).collect();
                Some(wide(html!("<ul class=\"rg-psn\">{}</ul>", l)))
            }
            _ => None,
        })
    }

    fn app_version(&self, r: &Row) -> More {
        let words = r.words();
        let busy = matches!(r.control, Control::Action { busy: Some(_), .. });
        control(html!("<span class=\"o-etat\">{}{}</span>{}", when(self.own.up_to_date, || voyant("")), when(self.own.up_to_date, || html!("{}", tx("settings.app.derniere"))), btv(if busy { tx("settings.stationUpdate.cherche") } else { words.first().filter(|w| !w.is_empty()).map_or(tx("settings.button.versionapp.label"), |w| w) }, "fait", "versionapp|0", "pt", "")))
    }
}
