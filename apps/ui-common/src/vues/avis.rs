//! Les avis qui demandent une réponse, par-dessus l'accueil : un ordinateur d'un autre réseau, un appareil encore connecté,
//! les Stations à mettre à jour, une question.

use super::accueil::{Command, Computer, Layer, item_text, thumb};
use super::{Place, Tint, bt_off, btv, petit, picto, voyant, when};
use crate::cristal::Html;
use crate::html;
use crate::textes::{tx, txv};

/// Où en est la mise à jour d'une Station.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Row {
    #[default]
    Ready,
    Running,
    Done,
    /// Éteinte, ou autre chose à dire : la phrase.
    Said(String),
    /// Refusée ou ratée : la phrase, et le bouton reste.
    Again(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    /// Un ordinateur que l'on ne joint pas d'ici.
    Away { name: String },
    /// Mettre à jour couperait la session de cet appareil.
    Busy { title: String },
    Stations { title: String, text: String, version: String, rows: Vec<(Computer, Row)>, main: Option<String>, later: String },
    /// Une version de l'app est prête : ce qu'elle apporte.
    Update { version: String, text: String, news: Vec<String> },
    /// `careful` : ce qui se retire ne revient pas ; « Annuler » a le foyer.
    Question { title: String, text: String, acts: Vec<Command>, careful: bool },
    /// Un QR code à scanner : son tracé, son côté en modules.
    Scan { title: String, text: String, qr: (String, u32), acts: Vec<Command> },
}

pub fn notice(n: &Notice, place: Place, focus: &str) -> Layer {
    let tv = place != Place::Desk;
    let t = |k: &str| tx(&format!("link.start.{k}"));
    let b = |label: &str, act: &str, main: bool, bare: bool, off: bool| {
        if tv { item_text(act, label, if main { "pr" } else if bare { "ac" } else { "" }, focus) } else { bt_off(label, act, if main { "pr gr" } else if bare { "nu" } else { "gr" }, "", off) }
    };
    let row = |l: Vec<Html>| html!("<div class=\"sf-bts\">{}</div>", l);
    let body = match n {
        Notice::Away { name } => html!(
            "<div class=\"sf-t\"><div class=\"sf-pass\">{}<i class=\"q-coupe\"></i>{}</div><h2>{}</h2><p>{}</p></div>{}",
            picto("laptop"),
            petit(Tint::Spectre, false),
            t("accountHint.awayFromHome"),
            txv("link.start.accountHint.isntOnThisNetworkTo", &[("n", name)]),
            row([Some(b(t("account.connectAnAccount"), "compte", true, false, false)), (!tv).then(|| b(t("account.createAnAccount"), "creer", false, false, false)), Some(b(t("accountHint.notNow"), "ferme", false, true, false))].into_iter().flatten().collect())
        ),
        Notice::Busy { title } => html!(
            "<div class=\"sf-t\"><h2>{}</h2><p>{}</p></div>{}",
            title,
            t("update.theUpdateWillCutIts"),
            row(vec![b(t("update.updateAnyway"), "majforce", true, false, false), b(t("common.cancel"), "ferme", false, false, false)])
        ),
        Notice::Stations { title, text, version, rows, main, later } => {
            let l: Vec<Html> = rows
                .iter()
                .map(|(c, r)| {
                    let line = match r { Row::Said(x) | Row::Again(x) => x.clone(), _ => txv("link.start.update.version", &[("v", version)]) };
                    let end = match r {
                        Row::Running => html!("<em>{}{}</em>", voyant("veille"), t("update.updating")),
                        Row::Done => html!("<em>{}{}</em>", voyant(""), t("update.upToDate")),
                        Row::Said(_) => Html::default(),
                        _ if tv => item_text(&format!("majun-{}", c.id), t("update.update2"), "", focus),
                        _ => btv(t("update.update2"), "majun", &c.id, "gr pt", ""),
                    };
                    html!("<li>{}<div><b>{}</b><small role=\"status\">{}</small></div>{}</li>", thumb(c), c.name, line, end)
                })
                .collect();
            let running = rows.iter().any(|r| r.1 == Row::Running);
            html!(
                "<h2>{}</h2><p>{}</p>{}{}",
                title,
                text,
                when(!l.is_empty(), || html!("<ul class=\"q-stl\">{}</ul>", l)),
                row([main.as_ref().map(|m| b(m, "majtout", true, false, running)), Some(b(later, "ferme", main.is_none(), false, false))].into_iter().flatten().collect())
            )
        }
        Notice::Update { version, text, news } => html!(
            "<div class=\"sf-t\"><span class=\"y-app\" style=\"--p:{}px\">{}</span><h2>{}</h2><p>{}</p>{}</div>{}",
            if tv { 110 } else { 64 },
            super::symbol("link"),
            txv("link.start.update.kybernowLinkIsReady", &[("v", version)]),
            text,
            when(!news.is_empty(), || html!("<ul class=\"q-nou\">{}</ul>", news.iter().map(|n| html!("<li>{}</li>", n)).collect::<Vec<_>>())),
            row(vec![b(t("update.update2"), "majapp", true, false, false), b(t("common.later"), "ferme", false, false, false)])
        ),
        Notice::Scan { title, text, qr: (d, n), acts } => html!(
            "<div class=\"sf-t\"><h2>{}</h2><p>{}</p><svg class=\"lo-q\" viewBox=\"-2 -2 {} {}\"><path fill=\"#fff\" d=\"M-2-2h{}v{}h-{}z\"></path><path fill=\"#05070A\" d=\"{}\"></path></svg></div>{}",
            title, text, n + 4, n + 4, n + 4, n + 4, n + 4, d, row(acts.iter().map(|c| b(&c.label, c.act, c.main, false, c.off)).collect())
        ),
        Notice::Question { title, text, acts, .. } => html!("<div class=\"sf-t\"><h2>{}</h2>{}</div>{}", title, when(!text.is_empty(), || html!("<p>{}</p>", text)), row(acts.iter().map(|c| b(&c.label, c.act, c.main, false, c.off)).collect())),
    };
    Layer { class: "dia q-dia".into(), veil: true, body }
}
