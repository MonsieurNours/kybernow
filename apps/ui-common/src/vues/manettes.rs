//! Les manettes, à la télé et au salon : qui joue, l'essai de chaque touche, le réglage du HDR à l'œil, le test du profil Auto
//! en grand. La manette dessinée est à nous ; ses signes sont ceux du modèle en main.

use super::accueil::item;
use super::{picto, when};
use crate::autotest::{Choice, Step, StepState};
use crate::cristal::Html;
use crate::html;
use crate::textes::{tx, txv};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Model {
    #[default]
    Ps,
    Xbox,
}

/// Une manette, telle que l'app la voit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pad {
    pub name: String,
    pub model: Model,
    pub usb: bool,
    /// En pour cent ; `None` : elle ne le dit pas.
    pub battery: Option<u8>,
    pub rumble: bool,
    /// Ce que le système dit de sa charge ou de sa liaison, quand il ne donne pas de nombre.
    pub said: Option<String>,
}

/// Ce que l'on fait de ses doigts : les touches tenues, les deux sticks (-1 à 1), les gâchettes (0 à 1).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Touch {
    /// `croix rond carre tri l1 r1 l3 r3 du dd dl dr options create ps pave`
    pub held: Vec<&'static str>,
    pub sticks: [f32; 4],
    pub l2: f32,
    pub r2: f32,
}

/// Les quatre lumières du réglage du HDR, de 0 à 100 sur leur curseur.
pub const LIGHTS: [u32; 4] = [18, 20, 84, 48];

/// Ce que montre l'écran.
#[derive(Clone, Debug, PartialEq)]
pub enum Sheet {
    List,
    Try,
    /// « Lâchez les sticks » : deux secondes.
    Measure,
    /// Un stick corrigé, sain ou usé : la taille de son cercle.
    Adjust,
    /// 1 à 4 : ce que l'on règle ; 5 : fini.
    Light(usize),
    /// Le test du profil Auto : ses étapes, puis ce qu'il propose.
    Auto { steps: Vec<Step>, offer: Option<Vec<Choice>> },
    /// Il n'a pas pu joindre l'ordinateur.
    Failed,
}

/// Ce que le cœur dit des deux sticks à cet instant (`pad_zone::Shown`) ; 0 : le gauche, 1 : le droit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Told {
    /// Celui-ci bouge tout seul.
    pub drifts: Option<usize>,
    /// La mesure, de 0 à 1.
    pub done: f32,
    /// On tenait le stick, elle a recommencé.
    pub held: bool,
    /// Elle est finie ; vrai : le stick est usé.
    pub measured: Option<bool>,
    /// Son cercle vient de grandir.
    pub grew: Option<usize>,
    /// Les cercles, en pour cent de la course.
    pub zones: [u8; 2],
    /// Où sont les sticks, et ce que les jeux reçoivent.
    pub raw: [f32; 4],
    pub sent: [f32; 4],
}

/// Ce que la page demande au cœur pour un stick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StickAsk {
    Measure(usize),
    Cancel,
    Zone(usize, u8),
}

/// Corriger un stick qui bouge tout seul (docs/manettes.md). Ce qui se décide est au cœur ; ici, le chemin et le dessin.
#[derive(Clone, Debug, PartialEq)]
pub struct Stick {
    pub told: Told,
    /// La manette a donné une position ; avant, on ne sait rien de ses sticks.
    pub heard: bool,
    pub side: usize,
    /// Venu par « Régler les sticks » : on passe d'un stick à l'autre.
    pub choice: bool,
    pub worn: bool,
    pub held: bool,
    pub grew: bool,
    /// Gardé pour cette manette seule ; sinon, pour toutes celles de son modèle.
    pub one_pad: bool,
    /// L'appareil qui garde le réglage : `thisTv`, `thisComputer`.
    pub here: &'static str,
    pub asks: Vec<StickAsk>,
}

impl Default for Stick {
    fn default() -> Stick {
        Stick { told: Told::default(), heard: false, side: 0, choice: false, worn: false, held: false, grew: false, one_pad: true, here: "thisTv", asks: Vec::new() }
    }
}

/// La plus grande zone (`pad_zone::MOST`).
pub const MOST: u8 = 40;
const WANDER: &str = "M-8 4C10-22 34-8 22 14S52 34 30 22";

impl Stick {
    /// Plus de position connue : la mesure attend.
    pub fn unheard(&mut self) {
        (self.heard, self.held, self.told.done, self.told.measured) = (false, false, 0.0, None);
    }
    pub fn zone(&self) -> u8 {
        self.told.zones[self.side]
    }
    fn name(side: usize) -> &'static str {
        tx(if side == 1 { "games.controllers.rightStick" } else { "games.controllers.leftStick" })
    }
    /// Le cadran : le point plein est ce que reçoivent les jeux, le pointillé la vraie position, le cercle ce qui ne compte plus.
    fn dial(&self, side: usize, zone: u8, warn: bool, ring: Option<f32>, wander: bool) -> Html {
        let (x, y) = (self.told.raw[side * 2], self.told.raw[side * 2 + 1]);
        let far = x.hypot(y);
        let sent = if zone > 0 && !warn { (self.told.sent[side * 2], self.told.sent[side * 2 + 1]) } else { (x, y) };
        let n = |v: f32| format!("{:.2}", v * 100.0);
        let name = Self::name(side);
        let said = if far < 0.02 { txv("games.stickFix.centred", &[("s", name)]) } else {
            let d = ((y.atan2(x) / std::f32::consts::PI * 2.0).round() as i32 + 4) % 4;
            txv("games.stickFix.fromTheCentre", &[("s", name), ("x", &((far * 100.0).round() as i32).to_string()), ("d", tx(&format!("games.stickFix.dir.{d}")))])
        };
        html!("<svg class=\"zm-c\" viewBox=\"-106 -106 212 212\" role=\"img\" aria-label=\"{}\"><circle class=\"co\" r=\"100\"></circle><path class=\"cx\" d=\"M-100 0H100M0-100V100\"></path>{}{}{}{}{}{}</svg>", said,
            when(zone > 0, || html!("<circle class=\"zo\" r=\"{}\"></circle>", zone)),
            when(wander, || html!("<path class=\"tr\" d=\"{}\"></path>", WANDER)),
            when(zone > 0 && sent == (0.0, 0.0) && far > 0.02, || html!("<circle class=\"om\" cx=\"{}\" cy=\"{}\" r=\"5\"></circle>", n(x), n(y))),
            when(warn, || html!("<circle class=\"ha\" cx=\"{}\" cy=\"{}\" r=\"10\"></circle>", n(x), n(y))),
            when(self.heard, || html!("<circle class=\"pt {}\" cx=\"{}\" cy=\"{}\" r=\"5\"></circle>", if warn { "av" } else { "" }, n(sent.0), n(sent.1))),
            ring.map(|r| html!("<circle class=\"an\" r=\"100\" pathLength=\"100\" stroke-dasharray=\"{} 100\"></circle>", format!("{:.1}", r * 100.0))))
    }
}

#[derive(Clone, Debug)]
pub struct Board {
    pub sheet: Sheet,
    /// Les quatre places.
    pub pads: Vec<Option<Pad>>,
    pub on: usize,
    /// Une cinquième manette attend.
    pub waiting: Option<String>,
    pub touch: Touch,
    /// Où le stick est passé, en points du dessin : gauche, droite.
    pub trail: [Vec<(f32, f32)>; 2],
    pub stick: Stick,
    pub tried: Vec<&'static str>,
    /// Le bouton Retour tenu pour finir l'essai, de 0 à 1.
    pub leaving: f32,
    pub lights: [u32; 4],
    /// L'ordinateur du test.
    pub computer: String,
    /// La mire est simulée : cet écran n'est pas en HDR.
    pub simulated: bool,
    /// L'app sait régler le HDR de cet écran.
    pub calibrates: bool,
    /// Les mires de cet appareil : montrées en HDR sous l'interface, qui les laisse voir.
    pub real: Option<Real>,
}

/// Des mires toutes prêtes, une par palier.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Real {
    /// Ce que dit chaque palier, étape par étape.
    pub levels: [Vec<String>; 4],
    /// Où recommencer, sur les curseurs.
    pub start: [u32; 4],
    /// Ce que la télé doit être pour que ce soit juste.
    pub hint: String,
}

impl Real {
    /// Le palier de cette étape (1 à 4) à cette place du curseur, et l'inverse.
    pub fn level(&self, step: usize, at: u32) -> usize {
        let n = self.levels[step - 1].len().max(1) - 1;
        ((at.min(100) as usize * n) as f32 / 100.0).round() as usize
    }
    pub fn place(&self, step: usize, level: usize) -> u32 {
        let n = self.levels[step - 1].len().max(2) - 1;
        (level.min(n) as f32 * 100.0 / n as f32).round() as u32
    }
}

impl Default for Board {
    fn default() -> Board {
        Board { sheet: Sheet::List, pads: Vec::new(), on: 0, waiting: None, touch: Touch::default(), trail: Default::default(), stick: Stick::default(), tried: Vec::new(), leaving: 0.0, lights: LIGHTS, computer: String::new(), simulated: false, calibrates: true, real: None }
    }
}

/// Les touches à essayer, selon le modèle.
pub fn buttons(m: Model) -> Vec<&'static str> {
    let mut l = vec!["croix", "rond", "carre", "tri", "l1", "r1", "l2", "r2", "l3", "r3", "du", "dd", "dl", "dr", "options", "create", "ps"];
    if m == Model::Ps { l.push("pave") }
    l
}

const BODY: &str = "M250 128C330 112 405 116 500 116S670 112 750 128C846 142 884 196 908 292C938 412 954 522 906 572C868 608 818 590 780 530C748 480 718 464 658 464H342C282 464 252 480 220 530C182 590 132 608 94 572C46 522 62 412 92 292C116 196 154 142 250 128Z";

/// La manette, avec ce qui est tenu et ce qui a déjà été essayé.
pub fn drawing(m: Model, t: &Touch, trail: &[Vec<(f32, f32)>; 2], tried: &[&str]) -> Html {
    let x = m == Model::Xbox;
    let class = |k: &str| {
        let on = match k { "ls" => t.held.contains(&"l3"), "rs" => t.held.contains(&"r3"), "l2" => t.l2 > 0.02, "r2" => t.r2 > 0.02, k => t.held.contains(&k) };
        let seen = tried.contains(&match k { "ls" => "l3", "rs" => "r3", k => k });
        format!("{}{}", if on { " on" } else { "" }, if seen { " deja" } else { "" })
    };
    let ((lx, ly), (dx, dy)) = if x { ((235.0, 240.0), (372, 384)) } else { ((372.0, 384.0), (235, 240)) };
    let stick = |id: &str, a: f32, b: f32, i: usize| {
        let (sx, sy) = (t.sticks[i * 2] * 30.0, t.sticks[i * 2 + 1] * 30.0);
        let far = sx.hypot(sy) > 2.4;
        let points = trail[i].iter().map(|p| format!("{:.1},{:.1}", a + p.0 * 58.0, b + p.1 * 58.0)).collect::<Vec<_>>().join(" ");
        html!("<g class=\"g-stick{}{}\" data-b=\"{}\"><circle class=\"tr\" cx=\"{}\" cy=\"{}\" r=\"62\"></circle><polyline class=\"tn\" points=\"{}\"></polyline><g class=\"th\" transform=\"translate({} {})\"><circle cx=\"{}\" cy=\"{}\" r=\"42\"></circle><circle class=\"in\" cx=\"{}\" cy=\"{}\" r=\"27\"></circle></g></g>", class(id), if far { " bouge" } else { "" }, id, a, b, points, sx, sy, a, b, a, b)
    };
    let trigger = |id: &str, d: &str, a: i32, v: f32, name: &str| html!(
        "<g class=\"g-gac{}\" data-b=\"{}\"><path class=\"fo\" d=\"{}\"></path><clipPath id=\"g-{}\"><path d=\"{}\"></path></clipPath><rect class=\"ni\" x=\"{}\" y=\"{}\" width=\"220\" height=\"82\" clip-path=\"url(#g-{})\"></rect><text x=\"{}\" y=\"68\">{}</text></g>",
        class(id), id, d, id, d, a - 110, 102.0 - 82.0 * v, id, a, name
    );
    let round = |k: &str, a: i32, b: i32, sign: &str| {
        let shape = match (k, x) {
            ("croix", false) => html!("<path d=\"M{} {}l26 26m0-26l-26 26\"></path>", a - 13, b - 13),
            ("rond", false) => html!("<circle cx=\"{}\" cy=\"{}\" r=\"15\"></circle>", a, b),
            ("carre", false) => html!("<path d=\"M{} {}h26v26h-26z\"></path>", a - 13, b - 13),
            ("tri", false) => html!("<path d=\"M{} {}l16 27h-32z\"></path>", a, b - 16),
            _ => html!("<text x=\"{}\" y=\"{}\">{}</text>", a, b + 10, sign),
        };
        html!("<g data-b=\"{}\" class=\"g-fb{}\"><circle cx=\"{}\" cy=\"{}\" r=\"32\"></circle>{}</g>", k, class(k), a, b, shape)
    };
    let small = |k: &str, a: i32| if x { html!("<g data-b=\"{}\" class=\"g-pt{}\"><rect x=\"{}\" y=\"232\" width=\"34\" height=\"34\" rx=\"17\"></rect></g>", k, class(k), if a == 0 { 424 } else { 542 }) } else { html!("<g data-b=\"{}\" class=\"g-pt{}\"><rect x=\"{}\" y=\"150\" width=\"20\" height=\"46\" rx=\"10\"></rect></g>", k, class(k), if a == 0 { 348 } else { 632 }) };
    let cross: Vec<Html> = [("du", 0), ("dr", 90), ("dd", 180), ("dl", -90)].iter().map(|(k, r)| html!("<g data-b=\"{}\" class=\"{}\"><path transform=\"translate({} {}) rotate({})\" d=\"M-20 -66Q-20 -74 -12 -74H12Q20 -74 20 -66V-34L0 -14L-20 -34Z\"></path></g>", k, class(k), dx, dy, r)).collect();
    let signs = if x { ["A", "B", "X", "Y"] } else { ["", "", "", ""] };
    html!(
        "<svg class=\"g-pad {}\" viewBox=\"0 0 1000 620\" role=\"img\" aria-label=\"{}\"><g class=\"g-corps\">{}{}<g data-b=\"l1\" class=\"g-ep{}\"><path d=\"M156 142C190 108 270 98 346 104L342 124C272 118 204 124 164 156Z\"></path></g><g data-b=\"r1\" class=\"g-ep{}\"><path d=\"M844 142C810 108 730 98 654 104L658 124C728 118 796 124 836 156Z\"></path></g><path class=\"co\" d=\"{}\"></path>{}{}{}<g data-b=\"ps\" class=\"g-pt{}\"><circle cx=\"500\" cy=\"{}\" r=\"{}\"></circle></g><g class=\"g-cx\">{}</g>{}{}{}{}{}{}</g></svg>",
        if x { "xb" } else { "ps" }, if x { "Xbox" } else { "DualSense" },
        trigger("l2", "M176 100C184 44 214 26 256 26C300 26 322 50 326 98Z", 250, t.l2, if x { "LT" } else { "L2" }),
        trigger("r2", "M824 100C816 44 786 26 744 26C700 26 678 50 674 98Z", 750, t.r2, if x { "RT" } else { "R2" }),
        class("l1"), class("r1"), BODY,
        if x { html!("<g data-b=\"pave\" class=\"g-pt\"><rect x=\"474\" y=\"292\" width=\"52\" height=\"24\" rx=\"12\"></rect></g>") } else { html!("<g data-b=\"pave\" class=\"g-pv{}\"><path d=\"M398 142H602L590 268Q588 282 574 282H426Q412 282 410 268Z\"></path><circle class=\"doigt\" cx=\"500\" cy=\"210\" r=\"17\"></circle></g>", class("pave")) },
        small("create", 0), small("options", 1), class("ps"), if x { 184 } else { 384 }, if x { 28 } else { 21 }, cross,
        round("croix", 765, 306, signs[0]), round("rond", 831, 240, signs[1]), round("carre", 699, 240, signs[2]), round("tri", 765, 174, signs[3]),
        stick("ls", lx, ly, 0), stick("rs", 628.0, 384.0, 1)
    )
}

/// La lumière que dit un curseur, en nits.
pub fn nits(step: usize, at: u32) -> String {
    let (lo, hi) = [(400.0f64, 4000.0), (100.0, 1200.0), (0.005, 1.0), (80.0, 480.0)][step - 1];
    let v = lo * (hi / lo).powf(at as f64 / 100.0);
    let number = |t: String| if crate::i18n::english() { t } else { t.replace('.', ",") };
    if step == 3 { return txv("games.hdr.nits2", &[("x", &number(if v < 0.1 { format!("{v:.3}") } else { format!("{v:.2}") }))]) }
    let n = ((v / 10.0).round() * 10.0) as u32;
    let said = if n >= 1000 { format!("{}{}{:03}", n / 1000, if crate::i18n::english() { "," } else { "\u{a0}" }, n % 1000) } else { n.to_string() };
    txv("games.hdr.nits", &[("x", &said)])
}

const SYMBOL: &str = "M7 0H42Q45 0 43 2L2 43Q0 45 0 42V7Q0 0 7 0ZM48 6V41Q48 48 41 48H6Q3 48 5 46L46 5Q48 3 48 6Z";

fn go(id: &str, text: &str, class: &str, icon: &str) -> Html {
    item(id, html!("{}<span>{}</span>", when(!icon.is_empty(), || picto(icon)), text), class, "")
}

impl Board {
    /// La mire est sous l'interface : rien d'autre que ses commandes ne se dessine.
    pub fn sees_through(&self) -> bool {
        self.real.is_some() && matches!(self.sheet, Sheet::Light(1..=4))
    }
    fn said(&self, step: usize) -> String {
        let at = self.lights[step - 1];
        self.real.as_ref().and_then(|r| r.levels[step - 1].get(r.level(step, at)).cloned()).unwrap_or_else(|| nits(step, at))
    }
    pub fn pad(&self) -> Option<&Pad> {
        self.pads.get(self.on).and_then(Option::as_ref).or_else(|| self.pads.iter().flatten().next())
    }
    fn draw(&self, tried: &[&str]) -> Html {
        drawing(self.pad().map_or(Model::Ps, |p| p.model), &self.touch, &self.trail, tried)
    }

    fn list(&self) -> Html {
        let c = |k: &str| tx(&format!("games.controllers.{k}"));
        let Some(now) = self.pad() else {
            return html!(
                "<div class=\"g-mv\"><div class=\"g-sc eteinte\">{}</div><div><h1>{}</h1><p>{}</p><ul><li>{}</li><li>{}</li></ul><p class=\"d2\">{}</p></div></div>",
                drawing(Model::Ps, &Touch::default(), &Default::default(), &[]), c("noController"), c("turnOneOnOrPlug"), c("profiles.dualsenseHoldCreateAndPs"), c("profiles.xboxHoldThePairingButton"), c("profiles.whenItsLightFlashesFast")
            );
        };
        let places: Vec<Html> = (0..4).map(|i| {
            let n = txv("games.controllers.p", &[("x", &(i + 1).to_string())]);
            html!("<div role=\"listitem\">{}</div>", match self.pads.get(i).and_then(Option::as_ref) {
                Some(p) => {
                    let battery = p.battery.map(|b| html!("<span class=\"g-batt {}\"><i><u style=\"width:{}%\"></u></i>{}</span>", if b < 50 { "bas" } else { "" }, b, super::reglages::percent(b as u32)));
                    item(&format!("j{i}"), html!("<b class=\"g-j\">{}</b><span><b>{}</b><small>{}</small></span>{}", n, p.name, p.said.clone().unwrap_or_else(|| c(if p.usb { "usb" } else { "bluetooth" }).into()), battery), if i == self.on { "g-pp actif" } else { "g-pp" }, "")
                }
                None => html!("<div class=\"g-pp vide\"><b class=\"g-j\">{}</b><span><b>{}</b><small>{}</small></span></div>", n, c("freeSlot"), c("turnOnAControllerTo")),
            })
        }).collect();
        let told = c(if now.model == Model::Ps { "tiltTheControllerTheDrawing" } else { "pressTheButtonLightsUp" });
        let right = match self.stick.told.drifts {
            Some(side) => self.drifting(side, now),
            None => html!(
                "<div class=\"g-md\"><div class=\"g-sc\">{}</div><p class=\"g-mt\" role=\"status\">{}</p><div class=\"t-act\">{}{}{}</div></div>",
                self.draw(&[]), told, go("essai", c("tryEveryButton"), "pr", ""),
                if now.rumble { go("vibre", c("testRumble"), "", "vibre") } else { html!("<p class=\"d2\">{}</p>", c("thisControllerHasNoRumble")) },
                when(self.calibrates, || go("hdr", c("hdrCalibration"), "ac", "ecran"))
            ),
        };
        html!(
            "<div class=\"g-ml\"><h1>{}</h1><p class=\"d2\">{}</p><div class=\"g-pl\" role=\"list\">{}</div>{}{}</div>{}",
            c("controllers"), c("eachControllerIsAPlayer"), places,
            self.waiting.as_ref().map(|n| html!("<p class=\"g-at\">{}<span><b>{}</b> {}</span></p>", picto("pad"), txv("games.controllers.isWaitingForASlot", &[("n", n)]), c("fourPlayersAtMostIt"))),
            go("sticks", tx("games.stickFix.adjustTheSticks"), "ac", ""), right
        )
    }

    /// À côté de la liste : le stick qui bouge tout seul, et de quoi le corriger.
    fn drifting(&self, side: usize, now: &Pad) -> Html {
        let z = |k: &str| tx(&format!("games.stickFix.{k}"));
        // La manette se dessine comme elle est, pas comme les jeux la voient.
        let as_is = Touch { sticks: self.stick.told.raw, ..self.touch.clone() };
        html!(
            "<div class=\"zt-d\"><div class=\"zt-v\"><div class=\"g-sc derive {}\">{}</div>{}</div><h2>{}</h2><p role=\"status\">{}</p><div class=\"t-act\">{}{}{}</div></div>",
            if side == 1 { "d" } else { "g" }, drawing(now.model, &as_is, &Default::default(), &[]), self.stick.dial(side, 0, true, None, false),
            z(if side == 1 { "drifting.theRightStickMovesOn" } else { "drifting.theLeftStickMovesOn" }),
            z(if side == 1 { "driftingHelp.nobodyIsTouchingItAndIt" } else { "driftingHelp.nobodyIsTouchingItAnd" }),
            go("mesurer", z("fixThisStick"), "pr", ""), go("essai", tx("games.controllers.tryEveryButton"), "", ""), when(now.rumble, || go("vibre", tx("games.controllers.testRumble"), "", ""))
        )
    }

    fn measure(&self, still: bool) -> Html {
        let s = &self.stick;
        let z = |k: &str| tx(&format!("games.stickFix.{k}"));
        let (title, text) = if !s.heard { ("moveTheStickThenLet", "thisControllerHasntSentAnything") } else if s.held { ("theStickMovedWhileMeasuring", "putTheControllerDownWithout") } else { ("letGoOfTheSticks", "putTheControllerDownOne") };
        let done = if still { (s.told.done * 4.0).floor() / 4.0 } else { s.told.done };
        html!("<div class=\"zt-m\">{}<h1>{}</h1><p role=\"status\">{}</p></div>", s.dial(s.side, 0, false, Some(done), s.held), z(title), z(text))
    }

    fn adjust(&self) -> Html {
        let s = &self.stick;
        let z = |k: &str| tx(&format!("games.stickFix.{k}"));
        let (zone, worn) = (s.zone(), s.worn);
        let title = if worn { z("thisStickIsWornOut") } else if zone == 0 { Stick::name(s.side) } else { z(if s.side == 1 { "fixed.theRightStickIsFixed" } else { "fixed.theLeftStickIsFixed" }) };
        let text = z(if worn { "atRestItStopsToo" } else if zone > 0 { "whateverMovesInsideTheCircle" } else if s.heard { "itComesBackToThe" } else { "thisControllerHasntSentAnything" });
        let sticks = when(s.choice, || {
            let one = |id: &str, side: usize| html!("<button role=\"radio\" aria-checked=\"{}\" class=\"t-it pf {}\" data-id=\"{}\" data-a=\"ok\" data-v=\"{}\"><span>{}</span></button>", side == s.side, if side == s.side { "actif" } else { "" }, id, id, Stick::name(side));
            html!("<div class=\"t-prof\" role=\"radiogroup\" aria-label=\"{}\">{}{}</div>", z("adjustTheSticks"), one("stickg", 0), one("stickd", 1))
        });
        let said = super::reglages::percent(zone as u32);
        let size = when(!worn, || html!(
            "<div class=\"la\"><b>{}</b><small>{}</small></div><div class=\"zm-cu\"><div class=\"g-hc\" role=\"slider\" tabindex=\"0\" data-id=\"cercle\" data-a=\"cercle\" aria-label=\"{}\" aria-valuemin=\"0\" aria-valuemax=\"{}\" aria-valuenow=\"{}\" aria-valuetext=\"{}\"><i><u style=\"width:{}%\"></u></i></div><b class=\"mono\">{}</b></div>",
            z("circleSize"), z("orDeadZone"), z("circleSize"), MOST, zone, said, zone as f32 * 100.0 / MOST as f32, said
        ));
        let acts = if worn { html!("{}{}", go("mesurer", z("measureAgain"), "pr", ""), go("finiz", z("done"), "", "")) } else {
            html!("{}{}{}", go("finiz", z("done"), "pr", ""), go("mesurer", z(if zone > 0 { "measureAgain" } else { "measureAnyway" }), "", ""), when(zone > 0, || go("avantz", z("putItBackAsIt"), "", "")))
        };
        let kept = when(!worn && zone > 0, || {
            let here = z(s.here);
            let whose = if s.one_pad { txv("games.stickFix.keptForThisControllerOn", &[("a", here)]) } else { txv("games.stickFix.appliesToAllYourControllers", &[("n", self.pad().map_or("", |p| &p.name)), ("a", here)]) };
            html!("<p class=\"pe\">{}<br>{}</p>", z(if s.grew { "itSettledALittleFurther" } else { "tryItMoveTheStick" }), whose)
        });
        html!("<div class=\"zt-r\">{}<div>{}<h1>{}</h1><p role=\"status\">{}</p>{}<div class=\"t-act\">{}</div>{}</div></div>", s.dial(s.side, zone, worn, None, false), sticks, title, text, size, acts, kept)
    }

    fn trial(&self) -> Html {
        let c = |k: &str| tx(&format!("games.controllers.{k}"));
        let (m, name) = self.pad().map_or((Model::Ps, ""), |p| (p.model, p.name.as_str()));
        let all = buttons(m);
        let n = all.iter().filter(|k| self.tried.contains(k)).count();
        let axis = |v: f32| { let t = format!("{v:.2}"); if crate::i18n::english() { t } else { t.replace('.', ",") } };
        let stick = |k: &str, name: &str, i: usize| html!("<p data-j=\"{}\"><b>{}</b><span class=\"mono\">x {}  y {}</span></p>", k, name, axis(self.touch.sticks[i]), axis(self.touch.sticks[i + 1]));
        let bar = |k: &str, name: &str, v: f32| html!("<p data-j=\"{}\"><b>{}</b><i><u style=\"width:{}%\"></u></i></p>", k, name, v * 100.0);
        // Le bouton à tenir se montre dans la phrase même.
        let hold = txv("games.controllers.holdToFinish", &[("b", "\u{1}")]);
        let (a, b) = hold.split_once('\u{1}').unwrap_or((&hold, ""));
        let key = if m == Model::Ps { Html("<i></i>".into()) } else { Html("B".into()) };
        html!(
            "<div class=\"g-es\"><header><h1>{}</h1><p class=\"d2\">{}</p></header><div class=\"g-sc\">{}</div><div class=\"g-jx\">{}{}{}{}</div><footer><p class=\"g-nb\" role=\"status\">{}</p><p class=\"g-so\"><svg viewBox=\"0 0 44 44\"><circle cx=\"22\" cy=\"22\" r=\"18\"></circle><circle class=\"a\" cx=\"22\" cy=\"22\" r=\"18\" pathLength=\"100\" style=\"stroke-dashoffset:{}\"></circle></svg><span>{}<kbd>{}</kbd>{}</span></p></footer></div>",
            name, c("whileTryingTheButtonsNo"), self.draw(&self.tried), stick("ls", c("leftStick"), 0), stick("rs", c("rightStick"), 2),
            bar("l2", if m == Model::Ps { "L2" } else { "LT" }, self.touch.l2), bar("r2", if m == Model::Ps { "R2" } else { "RT" }, self.touch.r2),
            if n == all.len() { c("everythingWorks").to_string() } else { txv("games.controllers.ofButtonsTried", &[("x", &n.to_string()), ("y", &all.len().to_string())]) },
            100.0 - self.leaving * 100.0, a, key, b
        )
    }

    /// Le réglage du HDR : la mire remplit l'écran, le panneau dit ce qu'il faut chercher, avec trois dessins.
    fn light(&self, n: usize) -> Html {
        let h = |k: &str| tx(&format!("games.hdr.{k}"));
        if n > 4 {
            let l: Vec<Html> = (1..=4).map(|i| html!("<li><b>{}</b><span class=\"mono\">{}</span></li>", h(&i.to_string()), self.said(i))).collect();
            return html!("<div class=\"g-hf\"><h1>{}</h1><p>{}</p><ul>{}</ul><div class=\"t-act\">{}{}{}</div></div>", h("thisScreenIsCalibrated"), h("gamesNowKnowItsReal"), l, go("fini", h("done"), "pr", ""), go("refait", h("startAgain"), "", ""), go("autohdr", h("backToAutomatic"), "ac", ""));
        }
        let v = self.lights[n - 1] as f32;
        // Ce que l'œil verrait : le symbole se fond quand la valeur est la bonne.
        let ink = match n {
            1 | 2 => { let ok = [60.0, 52.0][n - 1]; let d = ((ok - v) / ok).max(0.0) * 96.0 + if v < ok { 4.0 } else { 0.0 }; let g = 255.0 - d; format!("rgb({g} {g} {g})") }
            _ => { let d = ((v - 42.0) / 58.0).max(0.0) * 110.0; format!("rgb({} {} {})", d, d * 1.04, d * 1.1) }
        };
        let field = if n == 4 {
            html!("<div class=\"g-pgb\" style=\"--b:{}\"><h2>{}</h2><p>{}</p><i></i><i></i><i></i></div>", 0.5 + v / 200.0, h("page.0"), h("page.1"))
        } else {
            html!("<div class=\"g-mire\"><svg viewBox=\"0 0 48 48\" style=\"fill:{}\"><path d=\"{}\"></path></svg></div>", ink, SYMBOL)
        };
        let small = |i: usize, k: &str| {
            let (ground, sign) = if n == 3 { ("#030405", ["#6a747c", "#1b2024", "#030405"][i]) } else { ("#fff", ["#aab4ba", "#eef1f2", "#fff"][i]) };
            html!("<li><svg viewBox=\"0 0 96 60\"><rect width=\"96\" height=\"60\" rx=\"7\" fill=\"{}\"></rect><g transform=\"translate(30 12) scale(.75)\" fill=\"{}\"><path d=\"{}\"></path></g></svg><span>{}</span></li>", ground, sign, SYMBOL, h(k))
        };
        let guide = if n < 4 {
            html!("<ol class=\"g-h3\">{}{}{}</ol>", small(0, "visibleKeepGoing"), small(1, "barelyVisibleThatsIt"), small(2, "goneGoBackALittle"))
        } else {
            let l: Vec<Html> = ["softLight", "officeLight", "veryBrightRoom"].iter().map(|k| html!("<li><span>{}</span></li>", h(k))).collect();
            html!("<ol class=\"g-h3 mots\">{}</ol>", l)
        };
        let (todo, why) = [("raiseItUntilTheSymbol", "aSunASparkBeyond"), ("raiseItUntilTheSymbol", "aFieldOfSnowA"), ("lowerItUntilTheSymbol", "aCellarAtNightToo"), ("pickAWhitePageThat", "yourDocumentsAndMenusGames")][n - 1];
        html!(
            "{}<section class=\"g-hp\"><header><h1>{}</h1><span class=\"d2\">{}</span></header><p class=\"g-hq\">{}</p><p class=\"d2\">{}</p>{}<div class=\"g-hr\"><span>{}</span><div class=\"g-hc\" role=\"slider\" tabindex=\"0\" data-id=\"lumiere\" data-a=\"lumiere\" aria-label=\"{}\" aria-valuenow=\"{}\"><i><u style=\"width:{}%\"></u></i></div><span>{}</span><span class=\"mono g-nit\">{}</span></div><div class=\"t-act\">{}{}{}</div></section>",
            when(self.real.is_none(), || html!("<div class=\"g-hm h{}\">{}</div>", n, field)), h(&n.to_string()), txv("games.hdr.of4", &[("x", &n.to_string())]), h(todo), h(why), guide, picto("retour"), h(&n.to_string()), v, v, picto("suite"), self.said(n),
            go("suivant", h(if n == 4 { "done" } else { "next" }), "pr", ""), go("recule", if n == 1 { tx("games.common.cancel") } else { h("back") }, "", ""),
            when(self.simulated, || html!("<p class=\"g-sdr\">{}</p>", h("thisMockUpShowsWithout")))
                .or_else(|| self.real.as_ref().map(|r| html!("<p class=\"g-sdr\">{}</p>", r.hint)))
        )
    }

    fn auto(&self, steps: &[Step], offer: &Option<Vec<Choice>>) -> Html {
        let a = |k: &str| tx(&format!("games.autoTest.{k}"));
        let l: Vec<Html> = steps.iter().map(|s| {
            let (class, mark, said) = match &s.state {
                StepState::Done(x) => ("fait", Some(picto("ok")), x.as_str()),
                StepState::Skipped(x) => ("saute", Some(picto("suite")), x.as_str()),
                StepState::Running => ("cours", None, a("running")),
                StepState::Waiting => ("att", None, a("waiting")),
            };
            html!("<li class=\"{}\"><i>{}</i><div><b>{}</b><p>{}</p></div></li>", class, mark, s.title, said)
        }).collect();
        let skipped = steps.iter().any(|s| matches!(s.state, StepState::Skipped(_)));
        let result = offer.as_ref().map(|o| {
            let l: Vec<Html> = o.iter().map(|c| html!("<div><dt>{}</dt><dd><b>{}</b><span>{}</span></dd></div>", c.title, c.value, c.reason)).collect();
            html!("<section class=\"g-ar\"><h2>{}</h2><p class=\"d2\">{}</p><dl>{}</dl><div class=\"t-act\">{}{}</div></section>", a("suggestedSettings"), a(if skipped { "twoStepsWereSkippedThe" } else { "nothingChangesUntilYouAgree" }), l, go("applique", a("apply"), "pr", ""), go("encoreauto", a("runTheTestAgain"), "", ""))
        });
        html!(
            "<div class=\"g-au\"><section><h1>{}</h1><p class=\"d2\">{}</p><ol>{}</ol>{}</section>{}</div>",
            a("autoProfile"), a("kybernowMeasuresYourNetworkAnd"), l, when(offer.is_none(), || html!("<div class=\"t-act\">{}</div>", go("annuleauto", tx("games.common.cancel"), "", ""))), result
        )
    }

    /// `still` : mouvement réduit.
    pub fn html(&self, still: bool) -> Html {
        let (class, body) = match &self.sheet {
            Sheet::List if self.pad().is_none() => ("vide", self.list()),
            Sheet::List => ("liste", self.list()),
            Sheet::Try => ("essai", self.trial()),
            Sheet::Measure => ("mesure", self.measure(still)),
            Sheet::Adjust => ("regle", self.adjust()),
            Sheet::Light(n) => ("hdr", self.light(*n)),
            Sheet::Auto { steps, offer } => ("auto", self.auto(steps, offer)),
            Sheet::Failed => {
                let a = |k: &str| tx(&format!("games.autoTest.{k}"));
                ("auto", html!("<div class=\"g-au g-ae\"><h1>{}</h1><p>{}</p><div class=\"t-act\">{}{}</div></div>", txv("games.autoTest.theTestCouldntReach", &[("n", &self.computer)]), a("yourSettingsHaventChangedCheck"), go("encoreauto", tx("games.common.tryAgain"), "pr", ""), go("annuleauto", tx("games.common.cancel"), "", "")))
            }
        };
        html!("<div class=\"g-mu v-{}\"{}>{}</div>", class, self.sees_through().then(|| Html(" style=\"background:none\"".into())), body)
    }
}
