//! La barre, la colonne du bouton flottant et la barre de la télé : mêmes groupes, même ordre.

use super::*;
use crate::vues::{symbol_in, when};

struct Group {
    pan: Pan,
    icon: &'static str,
    name: &'static str,
    state: String,
    lively: bool,
}

pub(super) fn channels(s: &Session, tv: bool) -> &str {
    if let Some(n) = s.sound.names.get(s.sound.channels).filter(|_| s.sound.channels > 0) { return n }
    match s.sound.channels { 0 => if tv && s.sound.names.is_empty() || s.sound.surround { tx("session.channels.51") } else { tx("session.channels.stereo") }, 1 => tx("session.channels.stereo"), 2 => tx("session.channels.51"), 3 => tx("session.channels.71"), _ => tx("session.channels.onTheComputer") }
}
pub(super) fn profile(i: usize) -> &'static str {
    tx(["session.profile.game", "session.profile.desktop", "session.profile.max", "session.profile.auto"][i.min(3)])
}
pub(super) fn guests(n0: usize) -> String {
    if n0 == 1 { tx("session.count.n1Guest").into() } else { n("session.count.guests", n0) }
}
pub(super) fn quality(i: usize) -> &'static str {
    tx(["session.guestQuality.auto", "session.guestQuality.sameAsHost", "session.guestQuality.n4k60Hz", "session.guestQuality.n1080p60Hz", "session.guestQuality.n720p30Hz"][i.min(4)])
}

fn groups(s: &Session, tv: bool) -> Vec<Group> {
    let sound = Group { pan: Pan::Sound, icon: if s.sound.muted { "muet" } else { "son" }, name: tx("session.group.sound"), state: if s.sound.muted { tx("session.common.soundOff").into() } else if s.console.is_some() { tx("session.channels.stereo").into() } else { channels(s, tv).into() }, lively: false };
    if let Some(c) = &s.console {
        let state = format!("{} · {}", if c.definition + c.rate + c.format > 0 { tx("session.profile.custom") } else { tx("session.profile.auto") }, console::codec(c));
        return vec![Group { pan: Pan::Image, icon: "image", name: tx("session.group.picture"), state, lively: false }, sound, Group { pan: Pan::Controls, icon: "commandes", name: tx("session.group.controls"), state: tx(if c.pad { "session.playstation.dualsense" } else { "session.playstation.keyboardAndMouse" }).into(), lively: false }];
    }
    let i = &s.image;
    let mut l = vec![
        Group {
            pan: Pan::Image,
            icon: "image",
            name: tx("session.group.picture"),
            state: match s.role { Role::Guest(_) => quality(i.quality).into(), Role::Friend => i.codec.name().into(), Role::Host => format!("{} · {}", if i.changed > 0 { tx("session.profile.custom") } else { profile(i.profile) }, i.codec.name()) },
            lively: false,
        },
        sound,
    ];
    if !s.watching() {
        let pads = s.controls.pads.len();
        let state = if !tv { tx(["session.mouse.auto", "session.mouse.desktopMouse", "session.mouse.gameMouse"][s.controls.mouse.min(2)]).into() } else if pads == 1 { tx("session.common.onScreenController").into() } else if pads > 1 { n("session.manettes.controllers", pads) } else { String::new() };
        l.push(Group { pan: Pan::Controls, icon: "commandes", name: tx("session.group.controls"), state, lively: false });
    }
    if s.host() {
        let h = &s.share;
        let state = if h.request.is_some() { tx("session.count.n1Request").into() } else if !h.guests.is_empty() { guests(h.guests.len()) } else if !h.code.is_empty() { h.code.clone() } else { tx("session.sharePages.withACode").into() };
        l.push(Group { pan: Pan::Share, icon: "partage", name: tx("session.group.share"), state, lively: h.request.is_some() });
    }
    l
}

pub(super) fn leave(s: &Session) -> &'static str {
    if s.guest() { tx("session.leave.leave") } else { tx("session.common.disconnect") }
}

fn under(s: &Session) -> String {
    match s.role {
        Role::Guest(r) => tx(r.key()).into(),
        Role::Friend if s.endless => s.left.clone(),
        Role::Friend => txv("session.borrower.left", &[("duree", &s.left)]),
        Role::Host => if s.relay { tx("session.common.viaTheRelay").into() } else if let Some(c) = &s.console { format!("{} · {}", c.model, c.account) } else { tx("session.common.directConnection").into() },
    }
}

/// Le symbole de l'ordinateur, ou la stèle d'une console.
fn mark(s: &Session, class: &str) -> Html {
    if s.console.is_some() { html!("<i class=\"g-ps {}\"><i></i><i></i></i>", class) } else { symbol_in("link", s.tint) }
}

fn state(s: &Session) -> Html {
    let (class, word) = match s.link { Link::Ok => ("ok", "session.state.smooth"), Link::Weak => ("faible", "session.state.weakNetwork"), Link::Lost => ("coupe", "session.state.reconnecting") };
    let what = if let Some(c) = &s.console { n("session.common.fps", c.fps) } else { ms(s.stats.last()) };
    html!("<i class=\"ks-lien {}\"></i><span class=\"ks-2\"><b>{}</b><small class=\"ks-m\">{}</small></span>", class, tx(word), what)
}

pub(super) fn item(v: &View, pan: Pan, icon: &str, name: &str, state: &str, class: &str, lively: bool) -> Html {
    html!(
        "<button class=\"ks-b {}\" data-a=\"pan\" data-v=\"{}\" aria-expanded=\"{}\">{}<span class=\"ks-2\"><b>{}</b><small class=\"{}\">{}</small></span></button>",
        class,
        pan.name(),
        v.pan == Some(pan),
        ic(icon),
        name,
        if lively { "vif" } else { "" },
        state
    )
}

fn tog(key: &str, on: bool, icon: &str, name: &str, class: &str, non: Option<&str>) -> Html {
    html!("<button class=\"ks-i {} {}\" data-a=\"bascule\" data-v=\"{}\" aria-pressed=\"{}\" aria-label=\"{}\"{}>{}</button>", if on { "on" } else { "" }, class, key, on, name, non.map(|n| html!(" aria-disabled=\"true\" data-non=\"{}\"", n)), ic(icon))
}
fn tool(act: &str, icon: &str, name: &str, on: Option<bool>) -> Html {
    html!("<button class=\"ks-i {}\" data-a=\"{}\"{} aria-label=\"{}\">{}</button>", if on == Some(true) { "on" } else { "" }, act, on.map(|o| html!(" aria-pressed=\"{}\"", o)), name, ic(icon))
}

/// L'enregistrement en cours. L'invité le voit, sans pouvoir l'arrêter.
fn recording(s: &Session) -> Option<Html> {
    let t = s.recorded()?;
    let name = if s.guest() { tx("session.recording.recording") } else { tx("session.recording.stopRecording") };
    Some(html!("<button class=\"ks-rec\"{} aria-label=\"{}\">{}<span class=\"ks-m\">{}</span></button>", if s.guest() { Html(" aria-disabled=\"true\"".into()) } else { Html(" data-a=\"stopEnreg\"".into()) }, name, ic("rond"), clock(t)))
}

/// Micro, caméra, souris d'une partie, plein écran, veille de la console.
fn tools(s: &Session) -> Html {
    let so = &s.sound;
    html!(
        "{}{}{}{}{}",
        when(s.mic_here(), || tog("micro", so.mic, if so.mic { "micro" } else { "microno" }, tx(if so.mic { "session.micro.microphoneSentToTheComputer" } else { "session.micro.microphoneOff" }), "", so.mic_refused.as_deref())),
        when(s.camera_here(), || tog("cam", so.camera, if so.camera { "cam" } else { "camno" }, tx(if so.camera { "session.camera.turnOffCamera" } else { "session.camera.turnOnCamera" }), "cam", so.camera_refused.as_deref())),
        s.console.as_ref().filter(|c| !c.pad).map(|c| tool("prendSouris", "souris", tx(if c.captured { "session.playstation.releaseTheMouse" } else { "session.playstation.captureTheMouse" }), Some(c.captured))),
        tool("plein", "plein", tx("session.common.fullScreen"), None),
        when(s.console.is_some(), || tool("veille", "lune", tx("session.playstation.putTheConsoleInRest"), None))
    )
}

fn computer(s: &Session, v: &View, fixed: bool) -> Html {
    html!(
        "<button class=\"ks-b ks-ordi\" data-a=\"pan\" data-v=\"ordi\" aria-expanded=\"{}\"{}>{}<span class=\"ks-2\"><b>{}</b><small>{}</small></span></button>",
        v.pan == Some(Pan::Computer),
        fixed.then(|| Html(" aria-disabled=\"true\"".into())),
        mark(s, "ks-ste"),
        s.title(),
        under(s)
    )
}
fn health(s: &Session, v: &View) -> Html {
    let word = match s.link { Link::Ok => tx("session.state.smooth"), Link::Weak => tx("session.state.weakNetwork"), Link::Lost => tx("session.state.reconnecting") };
    html!("<button class=\"ks-b ks-etat\" data-a=\"pan\" data-v=\"stats\" aria-expanded=\"{}\" aria-label=\"{}, {}\">{}</button>", v.pan == Some(Pan::Stats), tx("session.group.statistics"), word, state(s))
}

/// La barre du haut (ou du bas, à la télé), ou la colonne du bouton flottant.
pub(super) fn bar(s: &Session, v: &View, m: Move) -> Html {
    let tv = v.tv();
    let col = !tv && s.floating;
    let body = if col { column(s, v) } else if tv { salon(s, v) } else { desk(s, v) };
    let class = if col { "col" } else if tv { TIGHT_TV[v.tight.min(2)] } else { TIGHT[v.tight.min(3)] };
    let style = if col { format!("left:{}px;top:{}px", v.column_at.0, v.column_at.1) } else if tv || v.tight >= 3 { String::new() } else { "max-width:none".into() };
    html!(
        "<div class=\"ks-barre {}\" role=\"toolbar\" aria-label=\"{}\" data-k=\"{}\" style=\"{}\" data-mouv=\"{}\" data-t=\"{}\" data-de=\"{}\" data-co=\"{}\" data-items=\".ks-g>*,.ks-d>*,.ks-couture,.ks-t1>*,.col>.ks-b,.ks-t3>*\">{}{}</div>",
        class,
        tx("session.common.sessionBar"),
        if col { "col" } else { "barre" },
        style,
        if m.closing { "ferme" } else { "ouvre" },
        m.since,
        if tv { "" } else if col { "a=bouton" } else { "a=ouvrir" },
        if tv { 30 } else { 16 },
        body,
        (!m.closing).then(|| Html("<i class=\"m-front h\"></i>".into()))
    )
}

/// Ce qui décide de la largeur de la barre.
pub fn shape(s: &Session, tv: bool) -> String {
    let mut o = format!("{}|{}|{}{}{}{}", s.title(), under(s), s.recorded().is_some(), s.mic_here(), s.camera_here(), s.link == Link::Ok);
    for g in groups(s, tv) { o += "|"; o += &g.state }
    o
}

fn seam(s: &Session) -> Html {
    html!("<i class=\"ks-couture {}\"></i>", match s.link { Link::Ok => "ok", Link::Weak => "faible", Link::Lost => "coupe" })
}

fn desk(s: &Session, v: &View) -> Html {
    let g: Vec<Html> = groups(s, false).iter().map(|x| item(v, x.pan, x.icon, x.name, &x.state, &format!("g-{}", x.pan.name()), x.lively)).collect();
    html!(
        "<div class=\"ks-g\">{}{}</div>{}<div class=\"ks-d\">{}{}<i class=\"ks-tr\"></i>{}<button class=\"ks-b ks-fin\" data-a=\"{}\" data-v=\"fin\" aria-label=\"{}\">{}<b>{}</b></button></div>",
        computer(s, v, !s.host() || s.console.is_some()),
        health(s, v),
        seam(s),
        g,
        recording(s),
        tools(s),
        if s.friend() { "pan" } else { "fin" },
        leave(s),
        ic("fin"),
        leave(s)
    )
}

fn salon(s: &Session, v: &View) -> Html {
    let g: Vec<Html> = groups(s, true).iter().map(|x| item(v, x.pan, x.icon, x.name, &x.state, "", x.lively)).collect();
    let word = |act: &str, value: &str, class: &str, icon: &str, t: &str| html!("<button class=\"ks-b {}\" data-a=\"{}\" data-v=\"{}\">{}<span class=\"ks-2\"><b>{}</b></span></button>", class, act, value, ic(icon), t);
    html!(
        "<div class=\"ks-g\">{}{}</div>{}<div class=\"ks-d\">{}{}{}{}{}{}</div>",
        computer(s, v, !s.host() || s.console.is_some()),
        health(s, v),
        seam(s),
        word("fermer", "", "ks-rep", "lire", tx("session.common.resume")),
        g,
        when(s.console.is_some(), || word("veille", "", "", "lune", tx("session.playstation.restMode"))),
        recording(s),
        when(s.friend(), || word("pan", "fin", "", "cle", tx("session.leave.giveBackTheComputer"))),
        word("fin", "", "ks-fin", "fin", leave(s))
    )
}

fn column(s: &Session, v: &View) -> Html {
    let g: Vec<Html> = groups(s, false).iter().map(|x| item(v, x.pan, x.icon, x.name, &x.state, "", x.lively)).collect();
    html!(
        "<div class=\"ks-t1\">{}{}</div>{}<div class=\"ks-t3\">{}{}</div><button class=\"ks-b ks-fin\" data-a=\"fin\">{}<b>{}</b></button>",
        computer(s, v, s.console.is_some()),
        health(s, v),
        g,
        recording(s),
        tools(s),
        ic("fin"),
        leave(s)
    )
}

/// Le bouton flottant : une plaque de verre, ses signes à côté. Au repos il s'efface à moitié ; ses signes, jamais.
pub(super) fn button(s: &Session, v: &View) -> Html {
    let so = &s.sound;
    let signs: Vec<Html> = [
        s.recorded().map(|_| ("rond", "rec")),
        (s.link == Link::Weak).then_some(("stats", "averti")),
        so.mic.then_some(("micro", "")),
        so.camera.then_some(("cam", "rec")),
    ]
    .into_iter()
    .flatten()
    .map(|(i, c)| html!("<i class=\"{}\">{}</i>", c, ic(i)))
    .collect();
    let (x, y) = s.button;
    html!(
        "<button class=\"ks-bouton {} {}\" data-a=\"bouton\" aria-label=\"{}\" aria-expanded=\"{}\" data-coin=\"{}\" data-cote=\"{}\" style=\"left:{}px;top:{}px\"><i class=\"bf\"></i>{}<span class=\"ks-bs\">{}</span></button>",
        if v.open { "inv" } else { "" },
        match v.button { ButtonLook::Awake => "", ButtonLook::Resting => "repos", ButtonLook::Held => "tient" },
        if v.open { tx("session.common.closeTheSessionBar") } else { tx("session.common.sessionMenuDragItOr") },
        v.open,
        if x + y > 1.0 { "hg" } else { "bd" },
        if x > 0.5 { "g" } else { "d" },
        v.button_at.0,
        v.button_at.1,
        mark(s, "sym"),
        signs
    )
}
