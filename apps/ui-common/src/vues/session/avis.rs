//! Ce qui se dit par-dessus l'image : les avis brefs, les témoins, les mesures épinglées, et au centre les questions
//! (coupure, reprise ailleurs, « Vous êtes toujours là ? ») et la liste des raccourcis.

use super::*;
use crate::vues::when;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tone {
    #[default]
    Plain,
    Warning,
    Recording,
}

/// Une réponse proposée : son texte, sa commande, sa valeur, et si c'est la principale.
#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    pub text: String,
    pub act: &'static str,
    pub value: String,
    pub main: bool,
}

/// Un mot bref.
#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub icon: &'static str,
    pub title: String,
    pub text: String,
    /// À la place du texte : une clé dont `{c}` est la combinaison de la manette, dessinée.
    pub combo: Option<&'static str>,
    pub replies: Vec<Reply>,
    pub tone: Tone,
    /// Où : `""` en haut, `sous` la barre, au `pied` de l'image.
    pub place: &'static str,
    pub motion: Move,
    pub swap: Option<Swap>,
}

pub(super) fn toast_body(s: &Session, v: &View, t: &Toast) -> Html {
    let r: Vec<Html> = t.replies.iter().map(|r| btn(&r.text, r.act, if r.main { "pr" } else { "" }, "", &r.value)).collect();
    let text = match t.combo { Some(k) => with_combo(k, s.console.is_some(), v.combo), None => keys(&t.text) };
    html!("{}<div>{}<span>{}</span></div>{}", when(!t.icon.is_empty(), || ic(t.icon)), when(!t.title.is_empty(), || html!("<b>{}</b>", t.title)), text, r)
}
/// Le contenu d'un avis, à garder pendant qu'un autre le remplace.
pub fn toast_content(s: &Session, v: &View, t: &Toast) -> Html {
    toast_body(s, v, t)
}

pub(super) fn toast(s: &Session, v: &View, t: &Toast) -> Html {
    let m = t.motion;
    let motion = if t.swap.is_some() && !m.closing { passing(&t.swap, ".ks-avis>*").unwrap() } else { html!(" data-mouv=\"{}\" data-t=\"{}\" data-co=\"12\"", if m.closing { "ferme" } else { "ouvre" }, m.since) };
    html!(
        "<div class=\"ks-avis la {} {} {}\" role=\"status\"{}>{}{}{}</div>",
        match t.tone { Tone::Plain => "", Tone::Warning => "averti", Tone::Recording => "rouge" },
        t.place,
        if t.replies.len() > 2 { "trois" } else { "" },
        motion,
        toast_body(s, v, t),
        ghost(&t.swap),
        (!m.closing && t.swap.is_none()).then(|| Html("<i class=\"m-front h\"></i>".into()))
    )
}

/// Barre fermée, ce qui enregistre ou envoie se voit toujours. Le bouton flottant porte les siens.
pub(super) fn witnesses(s: &Session, v: &View, floating: bool) -> Option<Html> {
    if floating || v.open { return None }
    let l = [
        s.recorded().map(|t| html!("<span class=\"rec\">{}{} <b class=\"ks-m\">{}</b></span>", ic("rond"), tx("session.recording.recording"), clock(t))),
        s.sound.camera.then(|| html!("<span class=\"rec\">{}{}</span>", ic("rond"), tx("session.common.camera"))),
        s.sound.mic.then(|| html!("<span role=\"img\" aria-label=\"{}\">{}</span>", tx("session.micro.microphoneSentToTheComputer"), ic("micro"))),
    ];
    l.iter().any(Option::is_some).then(|| html!("<div class=\"ks-temoins\">{}</div>", l.into_iter().flatten().collect::<Vec<_>>()))
}

/// Les mesures gardées à l'écran.
pub(super) fn pin(s: &Session) -> Html {
    html!("<div class=\"ks-epingle\"><span class=\"ks-m\">{}</span><span class=\"ks-m\">{}</span><span class=\"ks-m\">{}</span></div>", ms(s.stats.last()), n("session.common.fps", s.image.fps), mbit(s.image.now))
}

/// Qui ne répond pas depuis longtemps, et ce qui se passera.
#[derive(Clone, Debug, PartialEq)]
pub struct Still {
    /// Depuis combien de minutes, et les secondes qui restent pour répondre.
    pub minutes: u32,
    pub left: u32,
    /// Combien de secondes au départ.
    pub of: u32,
    /// Ce que dit le cœur, à la place des phrases des maquettes.
    pub said: Option<Said>,
}

/// L'avis d'une session inactive, déjà écrit pour cette personne.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said {
    pub title: String,
    pub text: String,
    pub stay: String,
    /// « Il reste {time} » ; vide : la fin attend, rien ne se décompte.
    pub left: String,
    /// La session est derrière celle que l'on regarde : ici, on ne peut que la garder.
    pub away: bool,
}

/// Une question au centre : il faut y répondre.
#[derive(Clone, Debug, PartialEq)]
pub enum Modal {
    Shortcuts,
    /// La connexion est coupée ; le prochain essai, en secondes (0 : en cours).
    Lost(u32),
    /// Un autre appareil a pris la main, ou la session a été fermée.
    Elsewhere,
    /// La session continue sur cet appareil.
    Continued(String),
    /// La console a arrêté la partie.
    ConsoleStopped,
    Still(Still),
}

impl Modal {
    fn name(&self) -> &'static str {
        match self { Modal::Shortcuts => "raccourcis", Modal::Lost(_) => "coupe", Modal::Still(_) => "absent", Modal::Continued(_) => "suite", _ => "autre" }
    }
    pub fn same(&self, o: &Modal) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(o)
    }
}

pub(super) fn modal(s: &Session, v: &View, (m, mv): &(Modal, Move)) -> Html {
    let leave = super::barre::leave(s);
    let home = (tx("session.openElsewhere.backToHome"), "accueil", "");
    let part = (leave, "part", "");
    // Reprendre du début n'est qu'à l'hôte : un invité ou un ami attend, ou s'en va.
    let mine = matches!(m, Modal::Lost(_) | Modal::Elsewhere | Modal::Continued(_));
    let (title, text, more, a, b) = match m {
        Modal::Shortcuts => return wrap(v, m, mv, shortcuts(s, v), "ks-racc"),
        Modal::Lost(next) => (tx("session.connectionLost.theConnectionDropped").to_string(), tx("session.connectionLost.yourComputerKeepsRunningThe").to_string(), Some(html!("<p class=\"ks-essai\" role=\"status\">{}</p>", if *next > 0 { n("session.connectionLost.nextTryInS", next) } else { tx("session.connectionLost.reconnecting").into() })), part, (tx("session.connectionLost.tryAgain"), "reessayer", "")),
        Modal::Elsewhere => (n("session.openElsewhere.theSessionOnHasEnded", &s.name), tx("session.openElsewhere.anotherDeviceTookOverOr").into(), None, home, (tx("session.openElsewhere.takeBackControl"), "main", "")),
        Modal::Continued(d) => (n("session.continueOn.theSessionContinuesOn", d), tx("session.continueOn.everythingStayedOpenYouCan").into(), None, home, (tx("session.continueOn.bringBackHere"), "main", "")),
        Modal::ConsoleStopped => (tx("session.playstation.theGameStopped").into(), tx("session.playstation.theConsoleIsAlreadyBeing").into(), None, (tx("session.common.close"), "accueil", ""), (tx("session.playstation.tryAgain"), "main", "")),
        Modal::Still(w) => {
            let since = format!("{}\u{a0}min", w.minutes);
            let vars = [("duree", since.as_str()), ("n", s.friend.as_str())];
            let rec = s.recorded().filter(|_| s.host());
            let text = txv(if rec.is_some() { "session.stillThere.nothingHasMovedForThe" } else { match s.role { Role::Host => "session.stillThere.nothingHasMovedForWith", Role::Guest(_) => "session.stillThere.nothingHasMovedForWithNo", Role::Friend => "session.stillThere.nothingHasMovedForWithNoAnswer" } }, &vars);
            let left = format!("{}:{:02}", w.left / 60, w.left % 60);
            let more = match rec {
                Some(t) => html!("<p class=\"ks-tps\">{}<span class=\"ks-m\">{}</span></p>", ic("rond"), clock(t)),
                None => html!("<p class=\"ks-dec ks-m {}\">{}</p><i class=\"ks-jauge\"><u style=\"transform:scaleX({})\"></u></i>", if w.left <= 30 { "tard" } else { "" }, left, w.left as f32 / w.of.max(1) as f32),
            };
            if let Some(d) = &w.said {
                let more = match rec {
                    Some(t) if !d.away => Some(html!("<p class=\"ks-tps\">{}<span class=\"ks-m\">{}</span></p>", ic("rond"), clock(t))),
                    _ if d.left.is_empty() => None,
                    _ => Some(html!("<p class=\"ks-dec ks-m {}\">{}</p><i class=\"ks-jauge\"><u style=\"transform:scaleX({})\"></u></i>", if w.left <= 30 { "tard" } else { "" }, d.left.replace("{time}", &left), w.left as f32 / w.of.max(1) as f32)),
                };
                let go = when(!d.away, || if rec.is_some() { btn(tx("session.stillThere.stopRecording"), "stopAbsent", "", "", "") } else { btn(leave, "part", "", "", "absent") });
                let body = html!("<h2>{}</h2><p>{}</p>{}<div class=\"ks-pied\">{}{}</div>", d.title, d.text, more, go, btn(&d.stay, "reste", "pr", "", ""));
                return wrap(v, m, mv, body, "");
            }
            (tx("session.stillThere.areYouStillThere").into(), text, Some(more), if rec.is_some() { (tx("session.stillThere.stopRecording"), "stopAbsent", "") } else { (leave, "part", "absent") }, (tx("session.stillThere.stay"), "reste", ""))
        }
    };
    let body = html!("<h2>{}</h2><p>{}</p>{}<div class=\"ks-pied\">{}{}</div>", title, text, more, btn(a.0, a.1, "", "", a.2), when(!mine || s.host(), || btn(b.0, b.1, "pr", "", b.2)));
    wrap(v, m, mv, body, "")
}

fn wrap(v: &View, m: &Modal, mv: &Move, body: Html, class: &str) -> Html {
    html!(
        "<div class=\"ks-modal\" data-m=\"{}\"><div class=\"ks-carte {}\" role=\"{}\" data-mouv=\"{}\" data-t=\"{}\" data-co=\"{}\"{} data-items=\".ks-carte>:not(.ks-corps),.ks-corps section\">{}{}</div></div>",
        m.name(),
        class,
        if *m == Modal::Shortcuts { "dialog" } else { "alertdialog" },
        if mv.closing { "ferme" } else { "ouvre" },
        mv.since,
        if v.tv() { 40 } else { 22 },
        (*m == Modal::Shortcuts && v.open).then(|| Html(" data-de=\"a=raccourcis\"".into())),
        body,
        (!mv.closing).then(|| Html("<i class=\"m-front h\"></i>".into()))
    )
}

/// Un raccourci sert-il à cette personne, sur cet appareil ?
pub fn allowed(s: &Session, tv: bool, k: char) -> bool {
    !(s.console.is_some() && "COPRV".contains(k)
        || s.guest() && "OCR".contains(k)
        || s.friend() && "OR".contains(k)
        || s.watching() && "VMP".contains(k)
        || tv && "FCV".contains(k)
        || k == 'V' && s.console.is_none() && !s.sound.has_mic
        || k == 'C' && s.console.is_none() && !s.sound.has_camera)
}

fn shortcuts(s: &Session, v: &View) -> Html {
    let (tv, con) = (v.tv(), s.console.is_some());
    let row = |a: &str, b: &str| html!("<li><kbd>{}</kbd><span>{}</span></li>", keys(a), keys(b));
    let block = |t: &str, help: &str, l: Vec<Html>| html!("<section><h3>{}</h3>{}<ul>{}</ul></section>", t, (!help.is_empty()).then(|| html!("<p>{}</p>", help)), l);
    let two = |l: &[(&str, &str)]| l.iter().map(|(a, b)| row(tx(a), tx(b))).collect::<Vec<_>>();
    let mut pad = vec![html!("<li><kbd class=\"k\">{}</kbd><span>{}</span></li>", combo(con, v.combo), tx(if tv || s.floating { "session.shortcuts.openOrCloseTheMenu" } else { "session.shortcuts.openOrCloseTheBar" }))];
    pad.extend(two(&[("session.shortcuts.dPadAB", "session.shortcuts.inTheBarOrMenu")]));
    let pad = block(tx("session.shortcuts.controller"), "", pad);
    let body = if tv {
        let mouse = block(tx("session.shortcuts.controllerAsMouse"), "", two(&[("session.shortcuts.leftStick", "session.shortcuts.pointer"), ("session.shortcuts.rightStick", "session.shortcuts.scrollWheel"), ("session.shortcuts.aXB", "session.shortcuts.clickRightClickMiddleClick"), ("session.shortcuts.l1R1", "session.shortcuts.previousNextWindow")]));
        let remote = block(tx("session.shortcuts.remote"), "", two(&[("session.shortcuts.back", "session.shortcuts.menu"), ("session.shortcuts.arrowsOkPlay", "session.shortcuts.arrowKeysReturnSpace")]));
        if v.first_long { html!("<div>{}{}</div><div>{}</div>", pad, mouse, remote) } else { html!("<div>{}</div><div>{}{}</div>", pad, mouse, remote) }
    } else {
        let all = [('/', "session.shortcuts.allShortcuts"), ('B', "session.shortcuts.openOrCloseTheBar"), ('C', "session.shortcuts.cameraOnOrOff"), ('D', "session.shortcuts.disconnect"), ('F', "session.shortcuts.fullScreen"), ('M', if con { "session.shortcuts.captureOrReleaseTheMouse" } else { "session.shortcuts.gameOrDesktopMouse" }), ('O', "session.shortcuts.displaysAndOtherComputers"), ('P', "session.shortcuts.penPressureOrMouse"), ('R', "session.shortcuts.recordOrStop"), ('S', "session.shortcuts.statistics"), ('V', "session.shortcuts.microphoneOnOrOff")];
        let l = all.iter().filter(|(k, _)| allowed(s, tv, *k)).map(|(k, t)| row(&format!("{}{k}", tx("session.shortcuts.ctrlAltShift")), tx(t))).collect();
        let keys = block(tx(if con { "session.shortcuts.playstationGame" } else { "session.shortcuts.keyboard" }), if con { "" } else { tx("session.shortcuts.theseKeysStayWithThe") }, l);
        let immersive = when(!con, || block(tx("session.shortcuts.immersiveMode"), tx("session.shortcuts.inFullScreenTheWhole"), two(&[("session.shortcuts.altTabCtrlEsc", "session.shortcuts.goToTheComputer"), ("session.shortcuts.ctrlAltDel", "session.shortcuts.staysOnThisPcFor")])));
        html!("{}<div>{}{}</div>", keys, immersive, pad)
    };
    html!("<header class=\"ks-tete\"><h2>{}</h2><button class=\"ks-x\" data-a=\"fermeModal\" aria-label=\"{}\">{}</button></header><div class=\"ks-corps\">{}</div>", tx("session.common.shortcuts"), tx("session.raccourcis.closeShortcuts"), ic("non"), body)
}
