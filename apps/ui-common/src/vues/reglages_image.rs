//! La rubrique Image : les profils, le format et le débit, la comparaison des deux côtés de la coupe, et le test du profil
//! Auto.

use super::dispo::{self, Fonction};
use super::reglages::{Choice, Codec, Control, Image, More, Net, Picture, Row, Section, Test, View, attr, front, heading, percent, ready, segments, thousands};
use super::{bt, btv, picto, repere, when};
use crate::cristal::Html;
use crate::html;
use crate::textes::{list, tx, txv};

/// Des rangs de 1 à 5 : un ordre entre les choix, pas une mesure.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Effects {
    pub sharp: usize,
    pub delay: usize,
    /// Le texte du délai : 0 le plus court, 4 le réseau ne suit pas, 5 trente images.
    pub delay_text: usize,
    pub bitrate_text: usize,
    /// Plus que ce réseau ne tient.
    pub over: bool,
}

impl Effects {
    pub fn of(i: &Image, net: Net, limit: Option<u32>, screen: (u32, u32, u32)) -> Effects {
        let bpp = density(i);
        let mut n = if bpp < 0.018 { 1 } else if bpp < 0.06 { 2 } else if bpp < 0.3 { 4 } else { 5 };
        if i.colours != 1 && n == 5 { n = 4 }
        if i.colours != 1 && n == 4 && bpp < 0.17 { n = 3 }
        if i.colours == 1 && n == 4 { n = 5 }
        if !i.window && ((i.width * i.height) as f32) < (screen.0 * screen.1) as f32 * 0.8 { n = (n - 1).max(1) }
        let over = match limit { Some(l) => i.mbps > l, None => i.codec == Codec::PyroWave && net != Net::Cable };
        let (mut delay, mut text) = if i.codec == Codec::PyroWave { (1, 0) } else { (2, 1) };
        if i.transport == 1 { (delay, text) = (4, 3) } else if i.fps <= 60 { (delay, text) = if i.fps <= 30 { (4, 5) } else { (3, 2) } }
        if over { (delay, text) = (5, 4) }
        Effects { sharp: n, delay, delay_text: text, bitrate_text: match i.mbps { 0..=40 => 0, 41..=120 => 1, 121..=300 => 2, _ => 3 }, over }
    }
}

/// Bits par point, ramenés à ce que vaudrait du HEVC.
pub fn density(i: &Image) -> f32 {
    let k = match i.codec { Codec::Hevc => 1.0, Codec::H264 => 0.65, Codec::Av1 => 1.25, Codec::PyroWave => 0.45 };
    i.mbps as f32 * 1e6 / (i.width as f32 * i.height as f32 * i.fps as f32).max(1.0) * k
}

/// La place du débit sur son curseur, de 0 à 1000 : une échelle qui multiplie, pas qui ajoute.
pub fn slot_of(mbps: u32, max: u32) -> u32 {
    ((mbps as f64 / 5.0).ln() / (max as f64 / 5.0).ln() * 1000.0).round().max(0.0) as u32
}
/// Et le débit de cette place, par pas de 5.
pub fn mbps_at(slot: u32, max: u32) -> u32 {
    let v = 5.0 * (max as f64 / 5.0).powf(slot as f64 / 1000.0);
    (((v / 5.0).round() * 5.0) as u32).max(5)
}

/// La même image des deux côtés de la coupe : celle de l'ordinateur, puis celle que l'on reçoit.
pub struct Glass<'a> {
    pub class: &'a str,
    pub size: (f32, f32),
    /// Où passe la coupe : la somme de x et de y.
    pub cut: f32,
    pub pictures: (&'a str, &'a str),
    pub words: (String, String),
    pub label: &'a str,
    /// La seconde moitié est en HDR.
    pub hdr: bool,
    /// L'épaisseur du trait : elle dit le débit.
    pub line: f32,
    /// `0` : la rubrique, `1` : l'agrandissement.
    pub which: usize,
    /// La coupe se déplace.
    pub handle: bool,
}

pub fn first_cut(w: f32, h: f32) -> f32 {
    (w + h) * 0.47
}
/// La coupe reste dans l'image.
pub fn held_cut(c: f32, w: f32, h: f32) -> f32 {
    c.clamp(30.0, w + h - 30.0)
}

pub fn glass(g: &Glass) -> Html {
    let ((w, h), c) = (g.size, g.cut);
    let x = c - h / 2.0;
    let (hx, hy) = (x.clamp(6.0, w - 6.0) - 22.0, h / 2.0 - 22.0 + if x < 6.0 { x - 6.0 } else if x > w - 6.0 { x - w + 6.0 } else { 0.0 });
    html!(
        "<div class=\"vitre {} {}\" data-a=\"coupe\" data-v=\"{}\" style=\"width:{}px;height:{}px;--ep:{}px\"><img src=\"{}\"></img><img class=\"v-ici\" src=\"{}\" style=\"clip-path:polygon({}px -1000px,{}px 1000px,{}px 1000px)\"></img><span class=\"v-a\">{}</span><span class=\"v-b\">{}</span><div class=\"v-ligne\" style=\"width:{}px;transform:translate({}px,0px) rotate(135deg)\"><i></i></div>{}</div>",
        g.class, if g.hdr { "hdr" } else { "" }, g.which, w, h, format!("{:.2}", g.line), g.pictures.0, g.pictures.1,
        c + 1000.0, c - 1000.0, c + 1000.0, g.words.0, g.words.1, h * std::f32::consts::SQRT_2, c,
        html!("<button class=\"v-main\" role=\"slider\" aria-label=\"{}\" aria-valuenow=\"{}\" {} data-a=\"coupe\" data-v=\"{}\" style=\"transform:translate({}px,{}px)\"></button>", g.label, (c / (w + h) * 100.0).round(), if g.handle { "" } else { "tabindex=\"-1\"" }, g.which, hx, hy)
    )
}

/// L'épaisseur du trait, d'après le débit.
pub fn line_of(mbps: u32) -> f32 {
    1.4 + (mbps.max(5) as f32 / 5.0).log2() * 0.42
}

pub fn five(n: usize, class: &str) -> Html {
    let l: Vec<Html> = (1..=5).map(|i| html!("<i class=\"{}\"></i>", if i <= n { "on" } else { "" })).collect();
    html!("<span class=\"rg-f5 {}\">{}</span>", class, l)
}

pub fn choice_words(c: &Choice) -> (String, String) {
    (format!("{} · {} Mbit/s", c.codec.name(), thousands(c.mbps)), format!("{} · {}", tx(&format!("settings.value.couleurs.{}", c.colours)), tx(&format!("settings.value.transport.{}", c.transport))))
}

/// « 2560 × 1440 »
pub fn size_text(w: u32, h: u32) -> String {
    format!("{w} × {h}")
}

/// Les noms des images que la comparaison dessine ([`crate::comparaison`]).
pub const PLAIN: &str = "comparaison:ordinateur";
pub const HERE: &str = "comparaison:ici";
pub const SOFT: &str = "comparaison:etiree";
pub const CRISP: &str = "comparaison:agrandie";

impl View<'_> {
    fn picture(&self) -> &Picture {
        &self.set.picture
    }

    fn profiles(&self) -> Html {
        let p = self.picture();
        let cards: Vec<Html> = list("settings.profils.noms").iter().enumerate().map(|(i, n)| {
            let on = i == p.profile;
            let chosen = match &p.profiles[i] { Some(c) => { let (a, b) = choice_words(c); html!("<i>{}</i><i>{}</i>", a, b) } None => html!("<i>{}</i>", tx("settings.profils.aTester")) };
            html!("<button role=\"radio\" aria-checked=\"{}\" class=\"{}\" {} data-a=\"profil\" data-v=\"{}\"><b>{}</b><span class=\"rg-ph\">{}</span><span class=\"rg-sp\">{}</span></button>", on && p.changed == 0, if on { "base" } else { "" }, attr(on, "data-la=\"\""), i, n, tx(&format!("settings.profils.phrases.{i}")), chosen)
        }).collect();
        let name = tx(&format!("settings.profils.noms.{}", p.profile));
        html!(
            "<div class=\"rg-prof m-groupe {}\" role=\"radiogroup\" aria-label=\"{}\">{}{}</div>{}",
            if p.changed > 0 { "perso" } else { "" }, tx("settings.profils.titre"), if p.changed > 0 { Html("<i class=\"m-repere vide\"></i>".into()) } else { repere() }, cards,
            when(p.changed > 0, || html!(
                "<div data-pli=\"perso\"><div class=\"rg-perso\" role=\"status\"><b>{}</b><span>{}, {}</span>{}</div></div>",
                tx("settings.profils.perso"), txv("settings.profils.depuis", &[("p", name)]),
                if p.changed > 1 { txv("settings.profils.ecart", &[("x", &p.changed.to_string())]) } else { tx("settings.profils.ecart1").into() },
                bt(&txv("settings.profils.revenir", &[("p", name)]), "revenir", "pt", "retour")
            ))
        )
    }

    fn formats(&self, r: &Row) -> Html {
        let p = self.picture();
        let from = p.profiles[p.profile].map_or(Codec::Hevc, |c| c.codec);
        let auto = if from == Codec::PyroWave { 2 } else if p.profile >= 2 && p.pyrowave && p.net != Net::Cable { 1 } else { 0 };
        let on = r.at();
        let l: Vec<Html> = ["auto", "hevc", "h264", "av1", "pyrowave"].iter().zip(r.words()).enumerate().map(|(i, (k, n))| {
            let help = match r.why_not(i) { Some(w) => w.to_string(), None if i == 0 => tx(&format!("settings.formats.autoT.{auto}")).into(), None => tx(&format!("settings.formats.{k}")).into() };
            html!("<button role=\"radio\" aria-checked=\"{}\" {} data-a=\"format\" data-v=\"{}\"><i></i><b>{}</b><span>{}</span></button>", i == on, attr(r.why_not(i).is_some(), "aria-disabled=\"true\""), k, n, help)
        }).collect();
        let now = p.now.codec;
        let warn = when(now == Codec::PyroWave && p.net != Net::Cable, || html!("<p class=\"rg-av\">{}</p>", tx(if p.net == Net::Relay { "settings.formats.relais" } else { "settings.formats.wifi" })));
        html!("<div class=\"rg-fmt\" role=\"radiogroup\" aria-label=\"{}\">{}</div>{}{}", r.label(), l, warn, when(matches!(now, Codec::PyroWave | Codec::Av1), || html!("<p class=\"rg-nb\">{}</p>", tx("settings.formats.video"))))
    }

    fn bitrate(&self, r: &Row) -> Html {
        let p = self.picture();
        let max = if let Control::Slider { max, .. } = r.control { max } else { 500 };
        let (at, limit) = (r.at() as u32, p.limit.as_ref().map(|l| l.0));
        let marks: &[u32] = if max > 500 { &[5, 50, 250, 1000, 2500] } else { &[5, 20, 50, 100, 250, 500] };
        let warn = if limit.is_some_and(|l| at > l) { tx("settings.debit.trop") } else if p.net == Net::Wifi && p.now.codec != Codec::PyroWave && at > 300 { tx("settings.debit.exces") } else { "" };
        let profile = tx(&format!("settings.profils.noms.{}", p.profile));
        let by = if p.mbps_by_hand { tx("settings.debit.main").into() } else if p.codec_by_hand { txv("settings.debit.pour", &[("p", p.now.codec.name())]) } else { txv("settings.debit.choisi", &[("p", profile)]) };
        let slot = slot_of(at, max);
        let marks: Vec<Html> = marks.iter().map(|v| html!("<i style=\"left:{}%\">{}</i>", slot_of(*v, max) as f32 / 10.0, thousands(*v))).collect();
        html!(
            "<div class=\"rg-deb\"><p class=\"rg-val\"><output>{}</output> Mbit/s<span>{}</span>{}</p><div class=\"rg-cur\" style=\"--p:{}%;--l:{}%\"><i class=\"rg-piste\"></i><input type=\"range\" min=\"0\" max=\"1000\" data-a=\"curseur\" data-v=\"debit\" value=\"{}\" aria-label=\"{}\"><span class=\"rg-grad\">{}</span></div>{}<div class=\"rg-lim\"><p>{}</p>{}</div></div>",
            thousands(at), by,
            when(p.mbps_by_hand, || html!("<button class=\"lien\" data-a=\"debitauto\"><span>{}</span></button>", txv("settings.debit.reprendre", &[("x", &thousands(p.now.auto_mbps))]))),
            slot as f32 / 10.0, limit.filter(|l| *l < max).map_or(100.0, |l| slot_of(l, max) as f32 / 10.0), slot, r.label(), marks,
            when(!warn.is_empty(), || html!("<p class=\"rg-av\">{}</p>", warn)),
            match &p.limit { Some((l, when)) => html!("<b>{}</b><span>{}</span>", txv("settings.debit.limite", &[("x", &thousands(*l))]), txv("settings.debit.limiteD", &[("date", when)])), None => html!("<span>{}</span>", tx("settings.debit.jamais")) },
            bt(tx(if p.limit.is_some() { "settings.debit.refaire" } else { "settings.debit.tester" }), "tester", "pt", "")
        )
    }

    fn sizes(&self, r: &Row) -> More {
        let on = r.at();
        let order: Vec<usize> = [0, 3, 1, 2].into_iter().filter(|i| *i != 3 || dispo::has(Fonction::CommeLaFenetre)).collect();
        let off = if let Control::Choice { off, .. } = &r.control { off.clone() } else { Vec::new() };
        let after = match on {
            2 => {
                let p = self.picture();
                let typed = |k: &'static str, v: u32| match &self.on.typing { Some((t, s)) if *t == k => s.clone(), _ => v.to_string() };
                let field = |k: &'static str, name: &str, v: u32| html!("<label class=\"champ\"><span>{}</span><input class=\"mono\" data-a=\"champ\" data-v=\"{}\" data-ch=\"{}\" data-valeur=\"{}\"></label>", tx(name), k, k, typed(k, v));
                let quick: Vec<Html> = [("1080p", 1920, 1080), ("1440p", 2560, 1440), ("4K", 3840, 2160)].iter().map(|(n, w, h)| btv(n, "sur", &format!("{w}x{h}"), "pt", "")).chain([75, 50].map(|n| { let (n, (w, h)) = crate::definitions::share((p.screen.0 as u32, p.screen.1 as u32), n); btv(&n, "sur", &format!("{w}x{h}"), "pt", "") })).collect();
                Some(html!("<div data-pli=\"sur\"><div class=\"rg-sur\">{}{}{}<p>{}</p></div></div>", field("largeur", "settings.customResolution.width", p.custom.0), field("hauteur", "settings.customResolution.height", p.custom.1), quick, tx("settings.customResolution.aide")))
            }
            3 => {
                let l: Vec<Html> = WINDOWS.iter().enumerate().map(|(i, d)| html!("<li><svg viewBox=\"0 0 84 54\">{}</svg><b>{}</b><span>{}</span></li>", Html((*d).into()), tx(&format!("settings.windowSize.{i}.0")), self.say(tx(&format!("settings.windowSize.{i}.1"))))).collect();
                Some(html!("<div data-pli=\"fen\"><div class=\"rg-fen\"><ul>{}</ul><p>{}</p></div></div>", l, self.say(tx("settings.windowSizeNote"))))
            }
            _ => None,
        };
        More { control: Some(segments("def", &r.words(), on, &off, &r.label(), &order)), after, large: Some(true), ..More::default() }
    }

    /// L'agrandissement : la même image en plus petit, étirée d'un côté, agrandie et rendue plus nette de l'autre.
    fn upscale(&self) -> Html {
        let (p, on) = (self.picture(), self.at("agrandir") == 1);
        let (i, s) = (p.now, p.screen);
        let small = !i.window && kybernow_rules::upscale::worth((i.width as u32, i.height as u32), (s.0 as u32, s.1 as u32));
        let said = if small { txv(if on { "settings.upscaling.etat" } else { "settings.upscaling.coupe" }, &[("a", &size_text(i.width, i.height)), ("b", &size_text(s.0, s.1))]) } else { tx(if i.window { "settings.upscaling.fen" } else { "settings.upscaling.rien" }).into() };
        let before = tx("settings.upscaling.avant").to_string();
        let after = if on { tx("settings.upscaling.apres").to_string() } else { before.clone() };
        html!("<div class=\"rg-agr\"><div class=\"rg-agv\">{}</div><p>{}</p></div>", glass(&Glass { class: "", size: (540.0, 158.0), cut: self.on.cut[1], pictures: (SOFT, CRISP), words: (before, after), label: tx("settings.upscaling.aria"), hdr: false, line: 2.0, which: 1, handle: true }), said)
    }

    fn effects(&self) -> Html {
        let p = self.picture();
        let limit = p.limit.as_ref().map(|l| l.0);
        let e = Effects::of(&p.now, p.net, limit, p.screen);
        let top = (p.now.mbps.max(limit.unwrap_or(0)).max(100)) as f32 * 1.12;
        let share = |v: u32| format!("{:.1}", v as f32 / top * 100.0);
        html!(
            "<h4 class=\"rg-ett\">{}</h4><dl class=\"rg-eff\"><div><dt>{}</dt><dd>{}<p>{}</p></dd></div><div><dt>{}</dt><dd>{}<p>{}</p></dd></div><div><dt>{}</dt><dd><span class=\"rg-jauge {}\"><i style=\"width:{}%\"></i>{}</span><p>{}</p></dd></div></dl>",
            tx("settings.effets.titre"), tx("settings.effets.net"), five(e.sharp, ""), tx(&format!("settings.effets.netT.{}", e.sharp - 1)),
            tx("settings.effets.delai"), five(e.delay, if e.over { "mal" } else { "" }), tx(&format!("settings.effets.delaiT.{}", e.delay_text)),
            tx("settings.effets.debit"), if e.over { "mal" } else { "" }, share(p.now.mbps), limit.map(|l| html!("<b style=\"left:{}%\"></b>", share(l))),
            if limit.is_some() && e.over { tx("settings.debit.trop") } else { tx(&format!("settings.effets.debitT.{}", e.bitrate_text)) }
        )
    }

    pub(super) fn picture_body(&self, s: &Section) -> Html {
        let p = self.picture();
        const FIRST: [&str; 4] = ["codec", "debit", "couleurs", "transport"];
        let part = |first: bool| -> Section { Section { rows: s.rows.iter().filter(|r| FIRST.contains(&r.key) == first && ready(r.key)).cloned().collect(), ..s.clone() } };
        let special = |r: &Row| -> Option<More> {
            let segs = |r: &Row| { let off = if let Control::Choice { off, .. } = &r.control { off.clone() } else { Vec::new() }; let n = r.words(); segments(r.key, &n, r.at(), &off, &r.label(), &(0..n.len()).collect::<Vec<_>>()) };
            let wide = |c: Html| Some(More { control: Some(c), large: Some(true), ..More::default() });
            match r.key {
                "codec" => wide(self.formats(r)),
                "debit" => wide(self.bitrate(r)),
                "couleurs" => {
                    // Un choix impossible dit pourquoi, une fois.
                    let mut why: Vec<&str> = Vec::new();
                    if let Control::Choice { off, .. } = &r.control { for (_, w) in off { if !why.contains(&w.as_str()) { why.push(w) } } }
                    let why = why.iter().map(|w| format!(" {w}")).collect::<String>();
                    wide(html!("{}<p class=\"rg-eff1\">{}{}</p>", segs(r), tx(&format!("settings.couleursT.{}", r.at())), why))
                }
                "transport" => wide(html!("{}<p class=\"rg-eff1\">{}</p>", segs(r), tx(&format!("settings.transportT.{}", r.at())))),
                "adaptatif" if p.now.codec == Codec::PyroWave => Some(More { help: Some(format!("{} {}", r.told(), tx("settings.debit.pause"))), ..More::default() }),
                "def" => Some(self.sizes(r)),
                "agrandir" => Some(More { after: (!r.off).then(|| self.upscale()), ..More::default() }),
                "nettete" => {
                    let v = r.at() as u32;
                    Some(More { control: Some(html!("<div class=\"rg-cur sec\" style=\"--p:{}%;--l:100%\"><i class=\"rg-piste\"></i><input type=\"range\" min=\"0\" max=\"100\" data-a=\"curseur\" data-v=\"nettete\" value=\"{}\" aria-label=\"{}\"></div><output class=\"rg-pc\">{}</output>", v, v, r.label(), percent(v))), large: Some(true), off: self.at("agrandir") == 0, ..More::default() })
                }
                _ => matches!(r.control, Control::Choice { .. }).then(|| More { large: Some(true), ..More::default() }),
            }
        };
        let view = self.on.view;
        let words: Vec<String> = [0, 1].iter().map(|i| tx(&format!("settings.comparison.vues.{i}")).to_string()).collect();
        let look = glass(&Glass { class: "", size: (346.0, 226.0), cut: self.on.cut[0], pictures: (PLAIN, HERE), words: (self.who.name.clone(), tx("settings.comparison.ici").into()), label: tx("settings.comparison.aria"), hdr: p.now.colours == 2 && view == 0, line: line_of(p.now.mbps), which: 0, handle: true });
        html!(
            "{}<div class=\"rg-deux\"><div>{}{}{}{}</div><aside><div class=\"rg-vitre\">{}</div><div class=\"rg-vues\">{}<p>{}</p></div><div class=\"rg-effets\">{}</div>{}</aside></div>",
            self.profiles(), heading(tx("settings.groupes.0")), self.rows(&part(true), "serre", special), heading(tx("settings.groupes.1")), self.rows(&part(false), "serre", special),
            look, segments("vue", &words, view, &[], "", &[0, 1]), tx("settings.comparison.note"), self.effects(), self.set.demo.network.as_ref()
        )
    }

    // MARK: Le test du profil Auto

    pub(super) fn test(&self, t: &Test) -> Html {
        let sample = |tag: &str| self.set.demo.test.as_ref().map(|d| html!("<small>{}</small>", d)).filter(|_| !tag.is_empty());
        let body = if t.at < 5 {
            let l: Vec<Html> = list("settings.test.etapes").iter().enumerate().map(|(i, name)| {
                let (class, mark, said) = if i < t.at { ("fait", picto("ok"), t.measured.get(i).cloned().unwrap_or_default()) } else if i == t.at { ("la", Html("<i></i>".into()), tx("settings.test.encours").into()) } else { ("", Html("<i></i>".into()), tx("settings.test.attente").into()) };
                html!("<li class=\"{}\">{}<b>{}</b><span class=\"{}\">{}</span></li>", class, mark, self.say(name), if i < t.at { "mono" } else { "" }, said)
            }).collect();
            html!("<h2>{}</h2><p>{}</p><ol class=\"rg-et\">{}</ol><div class=\"rg-bts\">{}{}</div>", tx("settings.test.titre"), self.say(tx("settings.test.intro")), l, bt(tx("settings.test.annuler"), "annuletest", "", ""), sample("dedans"))
        } else {
            let l: Vec<Html> = t.offer.iter().map(|(a, b, c)| html!("<div><dt>{}</dt><dd><b>{}</b><span>{}</span></dd></div>", a, b, c)).collect();
            html!("<h2>{}</h2><dl class=\"rg-prop\">{}</dl><div class=\"rg-bts\">{}{}{}</div>{}", tx("settings.test.propose"), l, bt(tx("settings.test.appliquer"), "applique", "pr gr", ""), bt(tx("settings.test.annuler"), "annuletest", "gr", ""), bt(tx("settings.test.refaire"), "tester", "nu pt", ""), sample("apres"))
        };
        let moves = match t.turned { Some(at) => html!("data-mouv=\"passe\" data-t=\"{}\" data-sens=\"1\" data-items=\"h2,.rg-prop>div,.rg-bts,.rg-tc>small\"", at), None => Html::default() };
        html!(
            "<div class=\"rg-voile la\" data-mouv=\"{}\" data-t=\"{}\"><div class=\"rg-test\" role=\"dialog\" aria-label=\"{}\" data-co=\"28\" data-mouv=\"{}\" data-t=\"{}\" data-de=\"a=tester\" data-items=\".rg-tc>:not(ol),.rg-et li\"><div class=\"rg-tb\" data-trou=\"\"></div><div class=\"rg-tc\" {}>{}</div>{}</div></div>",
            if t.closing { "devoile" } else { "voile" }, t.since, tx("settings.test.titre"), if t.closing { "ferme" } else { "ouvre" }, t.since, moves, body, when(!t.closing, front)
        )
    }
}

/// Les trois cas de « Comme la fenêtre » : on lâche le bord, l'ordinateur refuse, le plein écran.
const WINDOWS: [&str; 3] = [
    "<path class=\"s-l\" d=\"M5 5h74v44H5z\"></path><path class=\"s-v\" d=\"M14 11h40v26H14z\"></path><path class=\"s-i\" d=\"M14 11h54v32H14z\"></path><path class=\"s-f\" d=\"M14 11h54v32H14zM68 37v6h-6\"></path>",
    "<path class=\"s-l\" d=\"M5 5h74v44H5z\"></path><path class=\"s-i\" d=\"M14 11h54v32H14z\"></path><path class=\"s-c\" d=\"M24 18h36v19H24z\"></path><path class=\"s-so\" d=\"M43 28h12v5H43z\"></path><path class=\"s-t\" d=\"M29 23h20\"></path>",
    "<path class=\"s-l\" d=\"M5 5h74v44H5z\"></path><path class=\"s-i\" d=\"M5 5h74v44H5z\"></path><path class=\"s-f\" d=\"M12 20v-8h8M72 34v8h-8\"></path>",
];
