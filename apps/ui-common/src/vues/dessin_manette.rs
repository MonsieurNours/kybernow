//! La manette dessinée, la même pour les touches d'une console et pour l'essai d'une manette : une silhouette à nous, les
//! signes du modèle. Un bouton tenu s'allume, les sticks suivent.

use crate::cristal::Html;
use crate::html;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Model {
    #[default]
    Ps,
    Xbox,
}

/// Ce que la manette fait en ce moment.
#[derive(Clone, Debug, Default)]
pub struct Lit {
    /// Les boutons tenus, sous leur nom du dessin.
    pub on: Vec<&'static str>,
    /// Ceux que l'on a déjà essayés.
    pub done: Vec<&'static str>,
    /// Stick gauche, stick droit, de -1 à 1 ; gâchettes, de 0 à 1.
    pub axes: [f32; 4],
    pub triggers: [f32; 2],
    /// Celui dont on parle.
    pub aimed: Option<&'static str>,
}

const BODY: &str = "M250 128C330 112 405 116 500 116S670 112 750 128C846 142 884 196 908 292C938 412 954 522 906 572C868 608 818 590 780 530C748 480 718 464 658 464H342C282 464 252 480 220 530C182 590 132 608 94 572C46 522 62 412 92 292C116 196 154 142 250 128Z";

pub fn drawing(model: Model, class: &str, l: &Lit) -> Html {
    let x = model == Model::Xbox;
    let (left, cross) = if x { ((235, 240), (372, 384)) } else { ((372, 384), (235, 240)) };
    let state = |id: &str| {
        let held = l.on.contains(&id) || id == "l2" && l.triggers[0] > 0.02 || id == "r2" && l.triggers[1] > 0.02;
        format!("{} {} {}", if held { "on" } else { "" }, if l.done.contains(&id) { "deja" } else { "" }, if l.aimed == Some(id) { "vise" } else { "" })
    };
    let trigger = |id: &str, d: &str, at: i32, v: f32| {
        let name = match (x, id) { (true, "l2") => "LT", (true, _) => "RT", (_, "l2") => "L2", _ => "R2" };
        html!("<g class=\"g-gac {}\" data-b=\"{}\"><path class=\"fo\" d=\"{}\"></path><clipPath id=\"g-{}\"><path d=\"{}\"></path></clipPath><rect class=\"ni\" x=\"{}\" y=\"{}\" width=\"220\" height=\"82\" clip-path=\"url(#g-{})\"></rect><text x=\"{}\" y=\"68\">{}</text></g>", state(id), id, d, id, d, at - 110, 102.0 - 82.0 * v, id, at, name)
    };
    let small = |id: &str, inner: Html| html!("<g data-b=\"{}\" class=\"g-pt {}\">{}</g>", id, state(id), inner);
    let bar = |ax: i32, side: bool| if x { html!("<rect x=\"{}\" y=\"232\" width=\"34\" height=\"34\" rx=\"17\"></rect>", ax) } else { html!("<rect x=\"{}\" y=\"150\" width=\"20\" height=\"46\" rx=\"10\"></rect>", if side { 632 } else { 348 }) };
    let arrows: Vec<Html> = [("du", 0), ("dr", 90), ("dd", 180), ("dl", -90)].iter().map(|(id, r)| html!("<g data-b=\"{}\" class=\"{}\"><path transform=\"translate({} {}) rotate({})\" d=\"M-20-66Q-20-74-12-74H12Q20-74 20-66V-34L0-14L-20-34Z\"></path></g>", id, state(id), cross.0, cross.1, r)).collect();
    let faces: Vec<Html> = [("croix", "A", 765, 306), ("rond", "B", 831, 240), ("carre", "X", 699, 240), ("tri", "Y", 765, 174)].iter().map(|(id, letter, a, b)| {
        let sign = match (x, *id) {
            (true, _) => html!("<text x=\"{}\" y=\"{}\">{}</text>", a, b + 10, letter),
            (_, "croix") => html!("<path d=\"M{} {}l26 26m0-26l-26 26\"></path>", a - 13, b - 13),
            (_, "rond") => html!("<circle cx=\"{}\" cy=\"{}\" r=\"15\"></circle>", a, b),
            (_, "carre") => html!("<path d=\"M{} {}h26v26h-26z\"></path>", a - 13, b - 13),
            _ => html!("<path d=\"M{} {}l16 27h-32z\"></path>", a, b - 16),
        };
        html!("<g data-b=\"{}\" class=\"g-fb {}\"><circle cx=\"{}\" cy=\"{}\" r=\"32\"></circle>{}</g>", id, state(id), a, b, sign)
    }).collect();
    let stick = |id: &str, (a, b): (i32, i32), (dx, dy): (f32, f32)| {
        let (px, py) = (dx * 30.0, dy * 30.0);
        html!("<g class=\"g-stick {} {}\" data-b=\"{}\"><circle class=\"tr\" cx=\"{}\" cy=\"{}\" r=\"62\"></circle><g class=\"th\" transform=\"translate({} {})\"><circle cx=\"{}\" cy=\"{}\" r=\"42\"></circle><circle class=\"in\" cx=\"{}\" cy=\"{}\" r=\"27\"></circle></g></g>", if px.hypot(py) > 2.4 { "bouge" } else { "" }, state(id), id, a, b, px, py, a, b, a, b)
    };
    html!(
        "<svg class=\"g-pad {} {}\" viewBox=\"0 0 1000 620\"><g class=\"g-corps\">{}{}<g data-b=\"l1\" class=\"g-ep {}\"><path d=\"M156 142C190 108 270 98 346 104L342 124C272 118 204 124 164 156Z\"></path></g><g data-b=\"r1\" class=\"g-ep {}\"><path d=\"M844 142C810 108 730 98 654 104L658 124C728 118 796 124 836 156Z\"></path></g><path class=\"co\" d=\"{}\"></path>{}{}{}{}<g class=\"g-cx\">{}</g>{}{}{}</g></svg>",
        if x { "xb" } else { "ps" },
        class,
        trigger("l2", "M176 100C184 44 214 26 256 26C300 26 322 50 326 98Z", 250, l.triggers[0]),
        trigger("r2", "M824 100C816 44 786 26 744 26C700 26 678 50 674 98Z", 750, l.triggers[1]),
        state("l1"),
        state("r1"),
        BODY,
        if x { small("pave", Html("<rect x=\"474\" y=\"292\" width=\"52\" height=\"24\" rx=\"12\"></rect>".into())) } else { html!("<g data-b=\"pave\" class=\"g-pv {}\"><path d=\"M398 142H602L590 268Q588 282 574 282H426Q412 282 410 268Z\"></path><circle class=\"doigt\" cx=\"500\" cy=\"210\" r=\"17\"></circle></g>", state("pave")) },
        small("create", bar(424, false)),
        small("options", bar(542, true)),
        small("ps", html!("<circle cx=\"500\" cy=\"{}\" r=\"{}\"></circle>", if x { 184 } else { 384 }, if x { 28 } else { 21 })),
        arrows,
        faces,
        stick("ls", left, (l.axes[0], l.axes[1])),
        stick("rs", (628, 384), (l.axes[2], l.axes[3]))
    )
}
