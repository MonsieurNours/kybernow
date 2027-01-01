//! Les dessins des réglages. Une seule grammaire : l'ordinateur en haut à gauche, vous en bas à droite, la coupe à 45° entre
//! les deux ; plein et clair, c'est allumé ; creux, c'est éteint ; ce qui a la teinte est ce qui passe. Au bureau, 922 × 176 ;
//! à la télé, 1010 × 568, sans un mot sous 26 points.

use super::reglages::{Loan, Rising, View, Wake, decimal};
use super::{picto_path, when};
use crate::cristal::Html;
use crate::html;
use crate::textes::{tx, txv};

const LEFT: &str = "M7 0L42.275 0A1.2 1.2 0 0 1 43.123 2.049L2.049 43.123A1.2 1.2 0 0 1 0 42.275L0 7A7 7 0 0 1 7 0Z";
const RIGHT: &str = "M48 5.725L48 41A7 7 0 0 1 41 48L5.725 48A1.2 1.2 0 0 1 4.877 45.951L45.951 4.877A1.2 1.2 0 0 1 48 5.725Z";

/// Un écran posé : son coin, sa taille, allumé ou non, ce qu'il montre.
pub fn screen(x: f32, y: f32, w: f32, h: f32, on: bool, inside: Html) -> Html {
    screen_on(x, y, w, h, on, inside, true)
}
fn screen_on(x: f32, y: f32, w: f32, h: f32, on: bool, inside: Html, foot: bool) -> Html {
    html!(
        "<g transform=\"translate({} {})\"><path class=\"s-c\" d=\"M0 0h{}v{}H0z\"></path><path class=\"{}\" d=\"M2.5 2.5h{}v{}H2.5z\"></path>{}{}</g>",
        x, y, w, h, if on { "s-l" } else { "s-n" }, w - 5.0, h - 5.0, inside,
        when(foot, || html!("<path class=\"s-c\" d=\"M{} {}h6v5h6v2.5h-18v-2.5h6z\"></path>", w / 2.0 - 3.0, h))
    )
}
/// Une image : un ciel, deux collines, un soleil carré. `class` : ce qui l'anime.
pub fn image(x: f32, y: f32, w: f32, h: f32, class: &str) -> Html {
    let s = h * 0.18;
    html!(
        "<g class=\"{}\"><path class=\"s-i\" d=\"M{} {}h{}v{}h-{}z\"></path><path class=\"s-m\" d=\"M{} {}l{} -{}l{} {}l{} -{}l{} {}z\"></path><path class=\"s-so\" d=\"M{} {}h{}v{}h-{}z\"></path></g>",
        class, x, y, w, h, w, x, y + h, w * 0.32, h * 0.5, w * 0.2, h * 0.28, w * 0.18, h * 0.22, w * 0.3, h * 0.44, x + w * 0.7, y + h * 0.18, s, s, s
    )
}
fn path(class: &str, d: &str) -> Html {
    html!("<path class=\"{}\" d=\"{}\"></path>", class, d)
}
fn wave(x: f32, y: f32) -> Html {
    let l: Vec<Html> = [0.0f32, 1.0, 2.0].iter().map(|i| html!("<path class=\"s-o\" style=\"--i:{}\" d=\"M{} {}q{} {} 0 {}\"></path>", i, x + i * 6.0, y - 4.0 - i * 3.0, 4.0 + i * 2.0, 4.0 + i * 3.0, 8.0 + i * 6.0)).collect();
    html!("{}", l)
}
fn cross(x: f32, y: f32) -> Html {
    html!("<path class=\"s-x\" d=\"M{} {}l10 10M{} {}l-10 10\"></path>", x - 5.0, y - 5.0, x + 5.0, y - 5.0)
}
fn moon(x: f32, y: f32) -> Html {
    html!("<path class=\"s-lu\" d=\"M{} {}a7.5 7.5 0 1 1-7-10a6 6 0 0 0 7 10z\"></path>", x + 7.0, y + 3.0)
}
fn person(x: f32, y: f32, class: &str) -> Html {
    html!("<g class=\"{}\"><circle cx=\"{}\" cy=\"{}\" r=\"4.6\"></circle><path d=\"M{} {}v-4a6 6 0 0 1 6-6h4a6 6 0 0 1 6 6v4z\"></path></g>", class, x, y, x - 8.0, y + 17.0)
}
fn key(x: f32, y: f32) -> Html {
    html!("<g class=\"s-k\"><circle cx=\"{}\" cy=\"{}\" r=\"4\"></circle><path d=\"M{} {}h11v4M{} {}v3\"></path></g>", x, y, x + 4.0, y, x + 11.0, y)
}
fn icon(n: &str, x: f32, y: f32, k: f32) -> Html {
    html!("<path class=\"c-pic on\" transform=\"translate({} {}) scale({})\" style=\"stroke-width:{}\" d=\"{}\"></path>", x, y, k, format!("{:.2}", 1.6 / k), picto_path(n))
}
/// Un mot. `class` : `g` en clair, `d` estompé, `m` un nombre ; `anchor` : start, middle, end.
fn word(x: f32, y: f32, t: &str, class: &str, anchor: &str) -> Html {
    html!("<text class=\"c-t {}\" x=\"{}\" y=\"{}\" text-anchor=\"{}\">{}</text>", class, x, y, anchor, t)
}
/// Ce qui passe d'un côté à l'autre.
fn wire(a: f32, b: f32, y: f32, class: &str) -> Html {
    html!("<path class=\"c-f {}\" d=\"M{} {}H{}\"></path>", class, a, y, b)
}
fn wire_to(d: &str, class: &str) -> Html {
    html!("<path class=\"c-f {}\" d=\"{}\"></path>", class, d)
}
fn grown(x: f32, y: f32, k: f32, h: Html) -> Html {
    html!("<g transform=\"translate({} {}) scale({})\">{}</g>", x, y, k, h)
}
fn on(b: bool, h: impl FnOnce() -> Html) -> Html {
    if b { h() } else { Html::default() }
}
/// La part d'un cadran : une demi-heure par tour d'horloge de six heures.
fn dial(duration: usize, x: f32, y: f32, r: f32) -> String {
    let a = [30.0f64, 60.0, 120.0, 359.9][duration.min(3)].to_radians();
    let (px, py) = (x as f64 + r as f64 * a.sin(), y as f64 - r as f64 * a.cos());
    format!("M{x} {y}V{}A{r} {r} 0 {} 1 {px:.1} {py:.1}Z", y - r, (duration == 3) as u8)
}

/// Ce qu'un dessin lit des réglages.
pub(super) struct Facts<'a> {
    pub at: &'a dyn Fn(&str) -> usize,
    pub name: &'a str,
    pub device: &'a str,
    pub guests: Vec<(String, usize)>,
    /// La coupe à 45°, les moitiés et leurs noms : rien pour « Applications », « Invités » et « Prêt », dont le dessin nomme déjà.
    pub launch: (usize, String, String),
    /// Le nom de l'app qui s'ouvre, tel que la Station le donne.
    pub app: Option<String>,
    pub wake: Option<&'a Wake>,
    pub loan: &'a Loan,
    pub versions: (&'a str, &'a str),
    pub running: bool,
    pub steps: [f32; 6],
    pub tint: super::Tint,
    /// Le profil Bureau : à la télé, la télécommande sert de souris.
    pub desktop: bool,
}

fn s(k: &str) -> &'static str {
    tx(&format!("settings.scene.{k}"))
}
fn value(k: &str, i: usize) -> &'static str {
    tx(&format!("settings.value.{k}.{i}"))
}
fn role(i: usize) -> &'static str {
    tx(&format!("settings.guests.roles.{i}"))
}
fn app_name(i: usize) -> &'static str {
    tx(&format!("settings.apps.liste.{i}"))
}

fn desk(id: &str, f: &Facts) -> Html {
    let v = |k: &str| (f.at)(k);
    let mut o: Vec<Html> = Vec::new();
    match id {
        "son" => {
            let (n, far) = ([2, 2, 6, 8, 0][v("voies").min(4)], v("voies") == 4);
            o.push(screen(84.0, 40.0, 104.0, 66.0, true, image(2.5, 2.5, 99.0, 61.0, "")));
            o.push(if far { wave(204.0, 72.0) } else { cross(210.0, 72.0) });
            o.push(word(136.0, 142.0, if far { s("son") } else { s("muet") }, "d", "middle"));
            o.push(screen(776.0, 34.0, 104.0, 66.0, true, image(2.5, 2.5, 99.0, 61.0, "s-ap")));
            for (i, (a, b)) in [(772, 22), (884, 22), (828, 10), (764, 60), (892, 60), (828, 128), (778, 118), (878, 118)].iter().take(n).enumerate() {
                o.push(html!("<g class=\"s-pl\" style=\"--i:{}\"><path class=\"s-so\" d=\"M{} {}h8v8h-8z\"></path></g>", i, a - 4, b - 4));
            }
            if !far {
                o.push(wire(236.0, 744.0, 50.0, ""));
                o.push(word(566.0, 42.0, &format!("{} {}", s("son"), value("voies", v("voies"))), "", "start"));
            }
            let mic = v("micro") == 1;
            o.push(wire(744.0, 236.0, 92.0, if mic { "r" } else { "off" }));
            o.push(word(566.0, 84.0, if mic { s("micro") } else { s("micOff") }, if mic { "" } else { "d" }, "start"));
            o.push(wire(744.0, 236.0, 134.0, "off"));
            o.push(word(566.0, 126.0, &format!("{} {}, {}", s("camera"), value("camera", v("camera")), s("camEt")), "d", "start"));
        }
        "commandes" => {
            for (i, (k, p)) in [("souris", "curseur"), ("stylet", "stylet"), ("immersif", "clavier"), ("manette", "pad")].iter().enumerate() {
                let y = 44.0 + i as f32 * 32.0;
                o.push(icon(p, 862.0, y - 13.0, 1.08));
                o.push(word(850.0, y + 5.0, s(&format!("vous.{k}")), "", "end"));
                o.push(wire(728.0, 304.0, y, "r"));
                o.push(word(286.0, y + 5.0, s(&format!("recus.{k}.{}", v(k))), "g", "end"));
            }
        }
        // Une app qui ne mesure pas chaque étape montre seulement le trajet.
        "connexion" if f.steps.iter().all(|m| *m == 0.0) => o.extend([screen(136.0, 34.0, 104.0, 66.0, true, image(2.5, 2.5, 99.0, 61.0, "s-ap")), wire(262.0, 742.0, 68.0, ""), screen(776.0, 34.0, 104.0, 66.0, true, image(2.5, 2.5, 99.0, 61.0, "s-ap"))]),
        "connexion" => {
            let mut a = 247.0;
            for (i, m) in f.steps.iter().enumerate() {
                let (w, y) = (m * 50.0, 20.0 + i as f32 * 27.0);
                o.push(html!("<path class=\"c-b {} s-pl\" style=\"--i:{}\" d=\"M{} {}h{}v12h-{}z\"></path>", if i == 3 { "mi" } else if i > 3 { "dr" } else { "" }, i, a, y - 6.0, w, w));
                let (name, ms) = (s(&format!("etapes.{i}")), format!("{} ms", decimal(*m)));
                if i < 3 { o.extend([word(a - 12.0, y + 5.0, name, "g", "end"), word(a + w + 10.0, y + 5.0, &ms, "m", "start")]) } else { o.extend([word(a + w + 12.0, y + 5.0, name, "g", "start"), word(a + w + 104.0, y + 5.0, &ms, "m", "start")]) }
                a += w;
            }
        }
        "ecrans" => {
            let own = v("virtuel") == 2;
            for x in [56.0, 150.0] { o.push(screen(x, 46.0, 84.0, 54.0, own, on(own, || image(2.5, 2.5, 79.0, 49.0, "")))) }
            if !own { o.extend([path("s-c s-ap", "M262 40h104v66H262z"), image(264.5, 42.5, 99.0, 61.0, "s-ap"), word(314.0, 132.0, s("cree"), "g", "middle"), word(145.0, 132.0, s("eteints"), "d", "middle")]) }
            let from = if own { 248.0 } else { 382.0 };
            o.extend([wire(from, 742.0, 64.0, ""), screen(776.0, 34.0, 104.0, 66.0, true, image(2.5, 2.5, 99.0, 61.0, "s-ap"))]);
            if v("sonpc") == 2 { o.push(wave(242.0, 72.0)) } else { o.extend([wire(from, 742.0, 96.0, "fin"), word(566.0, 88.0, s("son"), "", "start"), wave(890.0, 68.0)]) }
        }
        "veille" => match f.wake {
            Some(w) => {
                let (up, sent) = (w.state == Rising::Online, matches!(w.state, Rising::Sending | Rising::Waiting));
                o.push(screen(70.0, 44.0, 112.0, 72.0, up, on(up, || image(2.5, 2.5, 107.0, 67.0, "s-ap"))));
                if !up { o.push(moon(126.0, 82.0)) }
                o.push(word(126.0, 148.0, &if up { txv("settings.wake.ligne", &[("c", f.name)]) } else { s("veille").into() }, if up { "g" } else { "d" }, "middle"));
                if let Some((_, by)) = &w.by {
                    o.extend([screen(413.0, 48.0, 104.0, 64.0, true, path("s-so", "M34 24h36v16H34z")), word(465.0, 148.0, by, "g", "middle"), wire(396.0, 204.0, 80.0, if sent { "" } else if up { "fin" } else { "off" })]);
                    if w.state == Rising::Silent { o.push(cross(300.0, 80.0)) }
                    o.push(wire(746.0, 534.0, 80.0, if sent || up { "fin" } else { "off" }));
                }
                o.push(screen(764.0, 44.0, 112.0, 72.0, true, image(2.5, 2.5, 107.0, 67.0, "")));
            }
            None => {
                let awake = v("eveille") == 1;
                o.push(screen(120.0, 40.0, 124.0, 78.0, awake, on(awake, || image(2.5, 2.5, 119.0, 73.0, "s-ap"))));
                if !awake { o.extend([moon(182.0, 80.0), word(182.0, 150.0, s("veille"), "d", "middle")]) }
                o.extend([wire(700.0, 268.0, 78.0, "r"), word(566.0, 68.0, s("reveil"), "", "start"), screen(776.0, 42.0, 104.0, 66.0, true, path("s-so", "M36 26h32v14H36z"))]);
            }
        },
        "apps" => {
            let (a, kind, device) = (f.launch.0, &f.launch.1, &f.launch.2);
            let inside: Vec<Html> = match a {
                0 => (0..3).map(|i| path("s-v", &format!("M10 {}h12v12H10z", 11 + i * 20))).chain([path("s-b", "M4 101h168v6H4z")]).collect(),
                1 => std::iter::once(path("s-i", "M2.5 2.5h171v107H2.5z")).chain((0..4).map(|i| path(if i > 0 { "s-b" } else { "s-so" }, &format!("M{} 34h31v46H{}z", 14 + i * 39, 14 + i * 39)))).collect(),
                2 => [path("s-i", "M2.5 2.5h171v107H2.5z"), path("s-b", "M10 12h36v88H10z")].into_iter().chain((0..8).map(|i| path(if i > 0 { "s-v" } else { "s-so" }, &format!("M{} {}h21v34h-21z", 56 + i % 4 * 28, 14 + (i > 3) as i32 * 44)))).collect(),
                _ => vec![path("s-p1", "M58 26h60v56H58z"), path("s-t", "M88 40v28M74 54h28")],
            };
            o.extend([screen(136.0, 20.0, 176.0, 112.0, true, html!("{}", inside)), word(224.0, 158.0, if a > 0 { f.app.as_deref().unwrap_or_else(|| app_name(a)) } else { s("rien") }, "g", "middle"), wire(720.0, 330.0, 76.0, "r"), icon(kind, 772.0, 34.0, 3.4), word(812.0, 146.0, device, "g", "middle")]);
        }
        "invites" => {
            o.push(screen(120.0, 40.0, 124.0, 78.0, true, image(2.5, 2.5, 119.0, 73.0, "s-ap")));
            for (i, (n, r)) in f.guests.iter().enumerate() {
                let x = 640.0 + i as f32 * 96.0;
                o.extend([grown(x, 62.0, 1.7, person(0.0, 0.0, "s-p")), word(x, 122.0, n, "g", "middle"), word(x, 142.0, role(*r), "d", "middle")]);
            }
            if f.guests.is_empty() { o.push(cross(510.0, 78.0)) } else { o.push(wire(268.0, 596.0, 78.0, "")) }
        }
        "pret" => {
            let (ok, lent) = (v("pretok") == 1, f.loan.lent.is_some());
            o.push(screen(120.0, 40.0, 124.0, 78.0, ok, on(lent, || image(2.5, 2.5, 119.0, 73.0, "s-ap"))));
            o.push(grown(182.0, 76.0, 1.7, on(!lent && ok, || key(-8.0, 0.0))));
            o.push(if ok { wire(268.0, 600.0, 78.0, if lent { "" } else { "off" }) } else { cross(510.0, 78.0) });
            o.extend([grown(646.0, 58.0, 1.8, person(0.0, 0.0, if lent { "s-p" } else { "s-p off" })), word(646.0, 128.0, f.guests.first().filter(|_| lent).map_or("", |g| g.0.as_str()), "g", "middle"), Html("<circle class=\"s-cd\" cx=\"812\" cy=\"80\" r=\"46\"></circle>".into()), path("s-so s-ap", &dial(v("duree"), 812.0, 80.0, 36.0)), word(812.0, 152.0, value("duree", v("duree")), "g", "middle")]);
        }
        "videos" => {
            let n = [3, 6, 9, 14][v("gardervid").min(3)];
            for i in 0..14usize { o.push(html!("<path class=\"{} s-pl\" style=\"--i:{}\" d=\"M{} {}h16V118h-16z\"></path>", if i + n < 14 { "s-v" } else if i == 13 { "s-so" } else { "s-b" }, 13 - i, 50 + i * 24, 54 + i % 3 * 9)) }
            o.extend([path("s-t", "M46 126h340"), word(386.0, 150.0, s("jours"), "d", "end"), word(50.0, 150.0, value("gardervid", v("gardervid")), "g", "start"), wire(400.0, 720.0, 86.0, "fin")]);
            o.push(screen_on(752.0, 34.0, 128.0, 82.0, true, html!("{}{}{}", image(2.5, 2.5, 123.0, 77.0, "s-ap"), when(v("enreg") == 1, || Html("<circle class=\"s-rec\" cx=\"114\" cy=\"13\" r=\"4.5\"></circle>".into())), path("c-lire", "M52 27v28l24-14z")), false));
        }
        "maj" => {
            o.extend([grown(150.0, 34.0, 2.0, html!("{}{}", super::crystal_half("h", f.tint), path("s-pla", RIGHT))), word(198.0, 158.0, &format!("Station {}", f.versions.0), "g", "middle")]);
            o.extend([grown(720.0, 34.0, 2.0, html!("{}{}", path("s-pla", LEFT), super::crystal_half("b", f.tint))), word(768.0, 158.0, &format!("Link {}", f.versions.1), "g", "middle"), wire(272.0, 694.0, 82.0, if f.running { "r" } else { "fin" })]);
        }
        _ => {}
    }
    html!("{}", o)
}

/// Le dessin d'une rubrique à la télé.
fn tv(id: &str, f: &Facts) -> Html {
    let v = |k: &str| (f.at)(k);
    let mut o: Vec<Html> = Vec::new();
    const PC: [f32; 4] = [56.0, 110.0, 344.0, 206.0];
    const TV: [f32; 4] = [610.0, 262.0, 344.0, 206.0];
    let at = |r: [f32; 4], lit: bool, inside: Html| screen(r[0], r[1], r[2], r[3], lit, inside);
    let full = |r: [f32; 4]| image(2.5, 2.5, r[2] - 5.0, r[3] - 5.0, "s-ap");
    let (go, back) = ("M412 236L598 344", "M598 344L412 236");
    match id {
        "son" => {
            let far = v("voies") == 4;
            let n = [6, 2, 6, 8, 0][v("voies").min(4)];
            o.extend([at(PC, true, image(2.5, 2.5, 339.0, 201.0, "")), at(TV, true, full(TV)), if far { grown(430.0, 210.0, 2.2, wave(0.0, 0.0)) } else { wire_to(go, "") }]);
            for (i, (a, b)) in [(586, 300), (978, 300), (782, 236), (586, 420), (978, 420), (660, 520), (904, 520), (782, 520)].iter().take(n).enumerate() {
                o.push(html!("<path class=\"s-so s-pl\" style=\"--i:{}\" d=\"M{} {}h18v18h-18z\"></path>", i, a - 9, b - 9));
            }
            o.extend([word(56.0, 372.0, if far { s("son") } else { s("muet") }, "d", "start"), word(954.0, if far { 236.0 } else { 208.0 }, &if far { String::new() } else { format!("{} · {}", s("son"), value("voies", v("voies"))) }, "g", "end")]);
        }
        "commandes" => {
            let c = |i: usize| tx(&format!("settings.tv.cmd.{i}"));
            let l = [("tv", c(0), if v("telesouris") == 1 || f.desktop { c(1) } else { c(2) }), ("pad", c(3), s(&format!("recus.manette.{}", v("manette")))), ("clavier", c(4), s("recus.immersif.1"))];
            for (i, (p, a, b)) in l.iter().enumerate() {
                let y = 168.0 + i as f32 * 112.0;
                o.extend([word(56.0, y + 9.0, b, "g", "start"), wire_to(&format!("M652 {y}H446"), "r"), word(868.0, y + 9.0, a, "", "end"), icon(p, 892.0, y - 31.0, 2.6)]);
            }
        }
        "connexion" if f.steps.iter().all(|m| *m == 0.0) => o.extend([at(PC, true, full(PC)), wire_to(go, ""), at(TV, true, full(TV))]),
        "connexion" => {
            let mut a = 56.0;
            for (i, m) in f.steps.iter().enumerate() {
                let (w, y) = (m * 100.8, 112.0 + i as f32 * 64.0);
                o.push(html!("<path class=\"c-b {} s-pl\" style=\"--i:{}\" d=\"M{} {}h{}v30h-{}z\"></path>", if i == 3 { "mi" } else if i > 3 { "dr" } else { "" }, i, a, y, w, w));
                o.push(word(if i < 3 { a + w + 16.0 } else { a - 16.0 }, y + 24.0, &format!("{} {} ms", s(&format!("etapes.{i}")), decimal(*m)), "g", if i < 3 { "start" } else { "end" }));
                a += w;
            }
        }
        "ecrans" => {
            let own = v("virtuel") == 2;
            for x in [56.0, 240.0] { o.push(screen(x, 100.0, 164.0, 100.0, own, on(own, || image(2.5, 2.5, 159.0, 95.0, "")))) }
            if !own { o.extend([word(56.0, 252.0, s("eteints"), "d", "start"), path("s-c", "M56 292h210v130H56z"), image(59.0, 295.0, 204.0, 124.0, "s-ap"), word(56.0, 466.0, s("cree"), "g", "start")]) }
            o.extend([wire_to(if own { "M420 170L598 330" } else { "M284 358H596" }, ""), at(TV, true, full(TV))]);
            if v("sonpc") != 2 { o.extend([word(954.0, 222.0, s("son"), "g", "end"), wire_to(if own { "M420 206L598 366" } else { "M284 392H596" }, "fin")]) }
        }
        "veille" => match f.wake {
            Some(w) => {
                let (up, sent) = (w.state == Rising::Online, matches!(w.state, Rising::Sending | Rising::Waiting));
                o.push(screen(40.0, 96.0, 270.0, 164.0, up, on(up, || image(2.5, 2.5, 265.0, 159.0, "s-ap"))));
                if !up { o.push(grown(175.0, 178.0, 2.6, moon(0.0, 0.0))) }
                o.push(word(40.0, 318.0, &if up { txv("settings.wake.ligne", &[("c", f.name)]) } else { s("veille").into() }, if up { "g" } else { "d" }, "start"));
                if let Some((_, by)) = &w.by {
                    o.extend([screen(402.0, 214.0, 206.0, 128.0, true, path("s-so", "M70 48h66v32H70z")), word(632.0, 250.0, by, "g", "start"), wire_to("M390 254L322 214", if sent { "" } else if up { "fin" } else { "off" }), wire_to("M690 372L620 330", if sent || up { "fin" } else { "off" })]);
                }
                o.push(screen(702.0, 318.0, 268.0, 164.0, true, image(2.5, 2.5, 263.0, 159.0, "s-ap")));
            }
            None => {
                let awake = v("eveille") == 1;
                o.push(at(PC, awake, on(awake, || full(PC))));
                if !awake { o.extend([grown(228.0, 212.0, 3.0, moon(0.0, 0.0)), word(56.0, 372.0, s("veille"), "d", "start")]) }
                o.extend([wire_to(back, ""), at(TV, true, path("s-so", "M106 76h132v52H106z")), word(954.0, 222.0, s("reveil"), "g", "end")]);
            }
        },
        "apps" => {
            let a = f.launch.0;
            let inside: Vec<Html> = match a {
                0 => (0..3).map(|i| path("s-v", &format!("M22 {}h28v28H22z", 22 + i * 46))).chain([path("s-b", "M10 186h324v10H10z")]).collect(),
                1 => std::iter::once(path("s-i", "M2.5 2.5h339v201H2.5z")).chain((0..4).map(|i| path(if i > 0 { "s-b" } else { "s-so" }, &format!("M{} 58h64v92H{}z", 26 + i * 76, 26 + i * 76)))).collect(),
                _ => [path("s-i", "M2.5 2.5h339v201H2.5z"), path("s-b", "M18 20h68v166H18z")].into_iter().chain((0..8).map(|i| path(if i > 0 { "s-v" } else { "s-so" }, &format!("M{} {}h42v70h-42z", 108 + i % 4 * 56, 24 + (i > 3) as i32 * 84)))).collect(),
            };
            let inside = html!("{}", inside);
            o.extend([at(PC, true, inside.clone()), wire_to(go, ""), at(TV, true, inside), word(56.0, 372.0, if a > 0 { f.app.as_deref().unwrap_or_else(|| app_name(a)) } else { s("rien") }, "g", "start")]);
        }
        "invites" => {
            o.push(at(PC, true, full(PC)));
            if v("partage") == 1 {
                o.push(wire_to("M412 236L640 344", ""));
                for (i, (n, r)) in f.guests.iter().take(2).enumerate() {
                    let x = 724.0 + i as f32 * 150.0;
                    o.extend([grown(x, 330.0, 5.0, person(0.0, 0.0, "s-p")), word(x, 486.0, n, "g", "middle"), word(x, 520.0, role(*r), "d", "middle")]);
                }
            } else {
                o.extend([grown(500.0, 290.0, 3.0, cross(0.0, 0.0)), word(954.0, 400.0, tx("settings.guests.personne"), "d", "end")]);
            }
        }
        "pret" => {
            let (ok, lent) = (v("pretok") == 1, f.loan.lent.is_some());
            o.push(at(PC, ok, on(lent, || full(PC))));
            if !lent && ok { o.push(grown(228.0, 213.0, 4.4, key(-8.0, 0.0))) }
            o.push(if ok { wire_to("M412 236L560 322", if lent { "" } else { "off" }) } else { grown(480.0, 280.0, 3.0, cross(0.0, 0.0)) });
            o.extend([grown(626.0, 330.0, 5.0, person(0.0, 0.0, if lent { "s-p" } else { "s-p off" })), word(626.0, 486.0, f.guests.first().map_or("", |g| g.0.as_str()), "g", "middle"), Html("<circle class=\"s-cd\" cx=\"846\" cy=\"340\" r=\"96\"></circle>".into()), path("s-so", &dial(v("duree"), 846.0, 340.0, 78.0)), word(846.0, 486.0, value("duree", v("duree")), "g", "middle")]);
        }
        "videos" => {
            let n = [3, 6, 9, 14][v("gardervid").min(3)];
            for i in 0..14usize {
                let h = (120 + [40, 110, 70][i % 3] + i % 5 * 14) as f32;
                o.push(html!("<path class=\"{} s-pl\" style=\"--i:{}\" d=\"M{} {}h46V430h-46z\"></path>", if i + n < 14 { "s-v" } else if i == 13 { "s-so" } else { "s-b" }, 13 - i, 56.0 + i as f32 * 65.2, 430.0 - h));
            }
            o.extend([path("s-t", "M56 446h898"), word(56.0, 490.0, value("gardervid", v("gardervid")), "g", "start"), word(954.0, 490.0, s("jours"), "d", "end")]);
        }
        "maj" => {
            o.extend([grown(80.0, 104.0, 4.6, html!("{}{}", super::crystal_half("h", f.tint), path("s-pla", RIGHT))), word(80.0, 372.0, &format!("Station {}", f.versions.0), "g", "start"), grown(712.0, 232.0, 4.6, html!("{}{}", path("s-pla", LEFT), super::crystal_half("b", f.tint))), word(932.0, 206.0, &format!("Link {}", f.versions.1), "g", "end"), wire_to("M328 230L690 340", if f.running { "r" } else { "" })]);
        }
        _ => {}
    }
    html!("{}", o)
}

/// Le grand dessin d'une rubrique, au bureau.
pub(super) fn desk_scene(id: &str, f: &Facts) -> Html {
    let named = !matches!(id, "apps" | "invites" | "pret");
    html!("<div class=\"rg-scene\" data-sc=\"{}\"><i class=\"rg-pl\"></i><i class=\"rg-cr\"></i><svg viewBox=\"0 0 922 176\"><path class=\"c-tr\" d=\"M553 0L377 176\"></path>{}</svg><span class=\"rg-g\">{}</span><span class=\"rg-d\">{}</span></div>", id, desk(id, f), f.name, if named { f.device } else { "" })
}

/// Le même, à la télé.
pub(super) fn tv_scene(id: &str, f: &Facts) -> Html {
    html!(
        "<div class=\"h-sc\" data-k=\"sc-{}\" data-sc=\"{}\"><i class=\"pl\"></i><i class=\"cr\"></i><svg viewBox=\"0 0 1010 568\"><path class=\"c-tr\" d=\"M793 0L225 568\"></path>{}</svg><span class=\"g\">{}</span>{}</div>",
        id, id, tv(id, f), f.name, when(id != "videos", || html!("<span class=\"d\">{}</span>", if matches!(id, "invites" | "pret") { "" } else { f.device }))
    )
}

impl View<'_> {
    /// Le dessin de cette rubrique, d'après ses réglages du moment.
    pub(super) fn scene(&self, id: &str) -> Html {
        let c = self.set;
        let l = c.launches.get(self.on.device);
        let guests = match (&c.sharing, id) {
            (Some(s), "invites") => s.guests.iter().map(|g| (g.name.clone(), g.role)).collect(),
            (_, "pret") => c.vars.iter().find(|v| v.0 == "ami").map(|v| (v.1.clone(), 0)).into_iter().collect(),
            _ => Vec::new(),
        };
        desk_scene(id, &Facts {
            at: &|k| self.at(k),
            name: &self.who.name,
            device: &self.own.device,
            guests,
            launch: l.map_or_else(Default::default, |l| (l.app, l.kind.clone(), if self.on.device == 0 { self.own.device.clone() } else { l.name.clone() })),
            app: l.and_then(|l| l.other.clone().or_else(|| self.find("ouvrir").and_then(|r| r.words().get(l.app).cloned()))),
            wake: c.asleep.as_ref(),
            loan: &c.loan,
            versions: (&c.versions.0, &c.versions.1),
            running: c.update == super::reglages::Update::Running,
            steps: c.last.as_ref().map_or([0.0; 6], |l| l.steps),
            tint: self.who.tint,
            desktop: c.picture.profile == 1,
        })
    }

    /// Le chemin de l'image : directement, ou par le relais.
    pub(super) fn route(&self) -> Html {
        use super::reglages::Path;
        let p = self.set.path;
        let (k, direct) = match p { Path::Local => ("local", true), Path::Far => ("loin", true), Path::Relay => ("relais", false) };
        let (w, a) = (922.0f32, 54.0f32);
        let (b, m) = (w - 54.0, w / 2.0);
        let past = if direct { "off" } else { "r" };
        let svg = html!(
            "{}{}<path class=\"c-f fl {}\" d=\"M{} 68L{} 24H{}\"></path><path class=\"c-f fl {}\" d=\"M{} 24H{}L{} 68\"></path><path class=\"c-f fl {}\" d=\"M{} 82H{}\"></path><g class=\"{}\" transform=\"translate({} 9) scale(.62)\"><path d=\"{}\" class=\"{}\"></path><path d=\"{}\" class=\"{}\"></path></g>{}",
            icon("ecran", 4.0, 56.0, 1.7), icon(self.own.device_icon, w - 45.0, 56.0, 1.7), past, a, a + 44.0, m - 26.0, past, m + 26.0, b - 44.0, b, if direct { "r" } else { "off" }, a + 6.0, b - 6.0,
            if direct { "mort" } else { "" }, m - 15.0, LEFT, if direct { "c-mu" } else { "c-pl" }, RIGHT, if direct { "c-mu" } else { "c-cr" }, word(m + 22.0, 46.0, tx("settings.path.noeud"), if direct { "d" } else { "g" }, "start")
        );
        let told = txv(&format!("settings.path.{k}T"), &[("relais", &self.set.relay)]);
        let away = if p == Path::Local && self.at("directe") == 0 { format!(" {}", tx("settings.path.relaisA")) } else { String::new() };
        html!("<div class=\"rg-che\" data-k=\"{}\"><svg viewBox=\"0 0 922 104\">{}</svg><p>{}<b>{}</b> <span>{}{}</span></p></div>", k, svg, super::voyant(""), tx(&format!("settings.path.{k}")), told, away)
    }

    /// Combien de temps chaque image a mis, dans la dernière session : la médiane, et 95 % d'entre elles.
    pub(super) fn last_session(&self) -> Html {
        let Some(l) = &self.set.last else { return Html::default() };
        let q = |v: f32| v / 20.0 * 922.0;
        let marks: Vec<Html> = [(6.25f32, "160 Hz"), (8.33, "120 Hz"), (16.67, "60 Hz")].iter().map(|(v, n)| html!("<path class=\"s-t\" d=\"M{} 26v16\"></path>{}", q(*v), word(q(*v) + if *v < 9.0 { -6.0 } else { 6.0 }, 14.0, n, "m", if *v < 9.0 { "end" } else { "start" }))).collect();
        let (a, b) = (q(l.median.min(20.0)), q(l.p95.min(20.0)));
        html!(
            "<div class=\"rg-dern\"><div class=\"rg-dt\"><h4>{}</h4><p>{}</p></div><p class=\"rg-med\"><b>{}</b> ms <span>{}</span></p><svg viewBox=\"0 0 922 64\"><path class=\"s-t\" d=\"M0 34H922\"></path><path class=\"c-band\" d=\"M{} 28H{}v12H{}z\"></path><path class=\"c-med\" d=\"M{} 18V50\"></path>{}{}{}</svg><p>{}. {}</p></div>",
            tx("settings.lastSession.0"), l.when, decimal(l.median), tx("settings.scene.mediane"), a, b, a, a, marks, word(0.0, 60.0, "0", "m", "start"), word(922.0, 60.0, "20 ms", "m", "end"),
            txv("settings.scene.sous", &[("latence", &decimal(l.p95))]), tx("settings.lastSession.1")
        )
    }

    /// Le menu de session, en haut de l'image ou dans un bouton : deux aperçus.
    pub(super) fn session_menu(&self, r: &super::reglages::Row) -> Html {
        let line = |x: i32, y: i32, w: i32, c: &str| html!("<path class=\"e-t {}\" d=\"M{} {}h{}\"></path>", c, x, y, w);
        let sign = |x: i32, y: i32, k: f32| html!("<g transform=\"translate({} {}) scale({})\"><path d=\"{}\" fill=\"#E3EDF0\"></path><path d=\"{}\" class=\"e-sa\"></path></g>", x, y, k, LEFT, RIGHT);
        let cursor = path("e-cur", "M0 0l13 10.5-6.5.3-3.3 5.7z");
        let column = |x: i32, c: &str| {
            let l: Vec<Html> = [62, 82, 102].iter().map(|y| html!("{}{}", line(x + 12, *y, 9, ""), line(x + 30, *y, 38 + y % 19, ""))).collect();
            html!("<g class=\"e-col {}\"><path class=\"e-v\" d=\"M{} 20h112v106l-10 10h-102z\"></path><path class=\"e-l\" d=\"M{} 46h112\"></path>{}{}{}{}</g>", c, x, x, line(x + 12, 33, 46, ""), line(x + 84, 33, 14, "ok"), l, line(x + 12, 122, 34, "q"))
        };
        let draw = |k: usize| if k == 1 {
            html!("{}{}<g class=\"e-btn\"><path class=\"e-v\" d=\"M0 6a6 6 0 0 1 6-6h16a6 6 0 0 1 6 6v16a6 6 0 0 1-6 6h-16a6 6 0 0 1-6-6z\"></path>{}<circle class=\"e-rec\" cx=\"28\" cy=\"1\" r=\"4\"></circle></g>{}", column(52, "g"), column(276, "d"), sign(6, 6, 0.34), cursor.clone())
        } else {
            let l: Vec<Html> = (0..4).map(|j| html!("{}{}", line(204 + j * 34, 17, 8, ""), line(216 + j * 34, 17, 14, ""))).collect();
            html!("<g class=\"e-bar\"><path class=\"e-v\" d=\"M52 0h336v24l-10 10h-326z\"></path>{}{}{}<path class=\"e-c\" d=\"M190 0l-34 34\"></path>{}{}</g>{}", sign(62, 8, 0.38), line(88, 17, 50, ""), line(150, 17, 14, "ok"), l, line(346, 17, 26, "q"), cursor.clone())
        };
        let l: Vec<Html> = r.words().iter().enumerate().map(|(k, n)| html!(
            "<button role=\"radio\" aria-checked=\"{}\" data-a=\"val\" data-v=\"menu|{}\"><span class=\"rg-ecr m{}\"><svg viewBox=\"0 0 440 168\" preserveAspectRatio=\"xMidYMin slice\">{}</svg></span><b><i></i>{}</b><span>{}</span></button>",
            k == r.at(), k, k, draw(k), n, tx(&format!("settings.menuT.{k}"))
        )).collect();
        html!("<div class=\"rg-modes\" role=\"radiogroup\" aria-label=\"{}\">{}</div>", r.label(), l)
    }
}
