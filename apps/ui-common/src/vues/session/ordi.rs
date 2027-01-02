//! Le panneau de l'ordinateur (ses écrans, continuer ailleurs, les autres ordinateurs), les statistiques, partir.

use super::barre::guests;
use super::panneaux::received;
use super::*;
use crate::vues::dispo::{Fonction, has, shows_all};
use crate::vues::{petit, repere, when};

/// Les écrans de l'ordinateur : celui que l'on voit, un autre d'un geste.
pub(super) fn screens(s: &Session, v: &View) -> Html {
    let (c, tv) = (&s.computer, v.tv());
    let displays: Vec<Html> = c
        .displays
        .iter()
        .enumerate()
        .map(|(i, z)| {
            let on = c.shown == i;
            // La taille d'un écran que l'on ne sait pas ne s'écrit pas.
            let size = if z.0 > 0 { size_text(z.0, z.1) } else { String::new() };
            html!("<button role=\"radio\" class=\"e{}\" aria-checked=\"{}\" tabindex=\"{}\" data-a=\"regle\" data-v=\"ecran:{}\"><b>{}</b><small class=\"ks-m\">{}</small></button>", if i == 0 { 1 } else { 2 }, on, if on || tv { "0" } else { "-1" }, i + 1, n("session.displays.display", i + 1), size)
        })
        .collect();
    let added = c.added.as_ref().filter(|a| !a.1).map(|a| &a.0);
    let tile = || added.map(|a| html!("<span class=\"ks-aj\" data-k=\"aj\">{}<b>{}</b></span>", ic(a.kind), a.name));
    html!(
        "<h3>{}</h3><div class=\"ks-ecr m-groupe\">{}{}<div role=\"radiogroup\" aria-label=\"{}\">{}</div>{}{}</div>",
        tx("session.displays.displayShown"),
        repere(),
        c.added_left.then(tile),
        tx("session.displays.displayShown"),
        displays,
        (!c.added_left).then(tile),
        when(added.is_none() && s.host() && (c.adds || shows_all()), || html!("<button class=\"ks-plus\" data-a=\"sous\" data-v=\"ecran\">{}<span>{}</span></button>", ic("plus"), tx("session.displays.addADisplay")))
    )
}

pub(super) fn computer(s: &Session, v: &View) -> Html {
    let (c, tv) = (&s.computer, v.tv());
    let added = c.added.as_ref().filter(|a| !a.1).map(|a| &a.0);
    let side = added.map(|_| {
        let two = [("g".to_string(), tx("session.side.left").to_string()), ("d".to_string(), tx("session.side.right").to_string())];
        fold("aj", li(tx("session.common.itsPlace"), "", Some(html!("<div class=\"ks-cc\">{}{}</div>", when(shows_all(), || seg("cote", tx("session.common.itsPlace"), &two, if c.added_left { "g" } else { "d" }, &[], tv)), btn(tx("session.displays.remove"), "retireEcran", "", "", ""))), ""))
    });
    let away = c.elsewhere.as_ref().map(|(w, a)| fold("ail", li(w, &n("session.continueOn.on", &a.name), Some(btn(tx("session.continueOn.bringBackHere"), "reprendFen", "", "", "")), "")));
    let go = when(s.host() && (c.passes || shows_all()), || li(tx("session.continueOn.continueOn"), &if shows_all() { tx("session.continueOn.yourSessionOrJustOne").to_string() } else { crate::near::word("continue_help", &[]) }, Some(btn(tx("session.continueOn.choose"), "sous", "", "", "suite")), ""));
    let full = c.others.iter().filter(|o| o.open).count() >= 3;
    let others: Vec<Html> = c
        .others
        .iter()
        .map(|o| {
            let state = if o.open { "session.displays.inSession" } else if o.waking { "session.displays.wakingTheComputer" } else if o.online { "session.displays.online" } else { "session.displays.offline" };
            let act = if o.open { "session.displays.show" } else if o.online { "session.displays.open" } else { "session.displays.wake" };
            html!(
                "<li data-k=\"{}\">{}<div><b>{}</b><small>{}</small></div>{}</li>",
                o.id,
                petit(o.tint, o.online || o.waking),
                o.name,
                tx(state),
                when(!o.waking && (!full || o.open), || btn(tx(act), if o.online { "ouvreOrdi" } else { "reveille" }, "", "", &o.id))
            )
        })
        .collect();
    let others = when(!others.is_empty(), || html!("<h3>{}</h3><ul class=\"ks-ords\">{}</ul>", tx("session.displays.yourOtherComputers"), others));
    html!(
        "{}<div class=\"ks-corps\">{}{}{}{}{}{}<div class=\"ks-pied\">{}</div></div>",
        head(v, &s.name, None, None),
        when(!c.displays.is_empty(), || screens(s, v)),
        side,
        away,
        go,
        others,
        full.then(|| html!("<p class=\"ks-note\">{}</p>", tx("session.displays.fourComputersAtMostAt"))),
        btn(tx("session.displays.yourComputer"), "reglages", "nu", "reglages", "")
    )
}

fn choose(devices: &[Apparatus], nobody: &str, act: &str) -> Html {
    if devices.is_empty() { return html!("<p class=\"ks-note\">{}</p>", crate::near::word(nobody, &[])) }
    let l: Vec<Html> = devices.iter().map(|d| html!("<li><button data-a=\"{}\" data-v=\"{}\"{}>{}<b>{}</b>{}</button></li>", act, d.id, when(d.busy, || Html(" disabled=\"\"".into())), ic(d.kind), if d.busy { format!("{} · {}", d.name, crate::near::word("busy", &[])) } else { d.name.clone() }, ic_c("suite", "ks-chv"))).collect();
    html!("<h3>{}</h3><ul class=\"ks-apps\">{}</ul>", tx("session.addDisplay.whichDevice"), l)
}
fn waiting(a: &Apparatus, act: &str) -> Html {
    html!("<div class=\"ks-att\" role=\"status\">{}<b>{}</b><p>{}</p>{}</div>", ic(a.kind), n("session.addDisplay.requestSentTo", &a.name), tx("session.addDisplay.acceptItOnThatDevice"), btn(tx("session.addDisplay.cancel"), act, "", "", ""))
}
fn page(v: &View, title: &str, h: Html) -> Html {
    html!("{}<div class=\"ks-corps\"><div class=\"ks-pg\"{}>{}{}</div></div>", head(v, title, None, None), passing(&v.page, ".ks-pg>*"), h, ghost(&v.page))
}

/// Un autre appareil devient un écran de cet ordinateur.
pub(super) fn display(s: &Session, v: &View) -> Html {
    let h = match s.computer.added.as_ref().filter(|a| a.1) { Some((a, _)) => waiting(a, "annuleEcran"), None => html!("<p class=\"ks-intro\">{}</p>{}{}", n("session.addDisplay.anotherDeviceBecomesADisplay", &s.name), when(!shows_all() && !s.computer.devices.is_empty(), || { let two = [("g".to_string(), tx("session.side.left").to_string()), ("d".to_string(), tx("session.side.right").to_string())]; li(tx("session.common.itsPlace"), "", Some(seg("cote", tx("session.common.itsPlace"), &two, if s.computer.added_left { "g" } else { "d" }, &[], v.tv())), "haut2") }), choose(&s.computer.devices, "nobody", "demandeEcran")) };
    page(v, tx("session.displays.addADisplay"), h)
}

/// Toute la session, ou une fenêtre, continue ailleurs.
pub(super) fn continuing(s: &Session, v: &View) -> Html {
    let tv = v.tv();
    let h = match &s.computer.going {
        Some(a) => waiting(a, "annuleEnvoi"),
        // Envoyer une seule fenêtre n'existe pas (docs/envoyer.md) : la vitrine seule en montre le dessin.
        None if !shows_all() => html!("<p class=\"ks-intro\">{}</p>{}", crate::near::word("continue_help", &[]), choose(&s.computer.takers, "nobody_session", "envoie")),
        None => {
            let two = [("tout".to_string(), tx("session.continueWhat.theWholeSession").to_string()), ("fen".to_string(), tx("session.continueWhat.oneWindow").to_string())];
            let names: Vec<&str> = s.computer.windows.iter().map(String::as_str).collect();
            html!(
                "{}{}{}",
                li(tx("session.common.whatMoves"), "", Some(seg("quoi", tx("session.common.whatMoves"), &two, if v.one_window { "fen" } else { "tout" }, &[], tv)), "haut2"),
                when(v.one_window, || fold("fen", li(tx("session.common.window"), "", Some(segn("fen", tx("session.common.window"), &names, v.window, tv)), "haut2"))),
                choose(&s.computer.devices, "nobody", "envoie")
            )
        }
    };
    page(v, tx("session.continueOn.continueOn"), h)
}

/// Le nom d'une étape du trajet, et ce qu'elle mesure.
const STEPS: [&str; 6] = ["session.step.capture", "session.step.encoding", "session.step.sending", "session.step.network", "session.step.decoding", "session.step.display"];

/// Une mesure par seconde, la dernière à droite.
pub(super) fn curve(s: &Session, v: &View, latency: bool) -> Html {
    let (l, i) = (if latency { &s.stats.latency } else { &s.stats.bitrate }, &s.image);
    if l.is_empty() { return Html::default() }
    let now = s.console.as_ref().map_or(i.now as f64, |c| c.bitrate);
    let mark = if latency { 1000.0 / i.fps.max(1) as f64 } else { now };
    let top = l.iter().copied().fold(mark, f64::max) * 1.18;
    let (w, h) = (300.0, 60.0);
    let y = |a: f64| h - a / top * h;
    let step = (l.len() - 1).max(1) as f64;
    let p = l.iter().enumerate().map(|(k, a)| format!("{:.1} {:.1}", k as f64 * w / step, y(*a))).collect::<Vec<_>>().join("L");
    let near = latency && (l.iter().sum::<f64>() / l.len() as f64 / mark - 1.05).abs() < 0.3;
    let last = *l.last().unwrap();
    let say = |a: f64| if latency { ms(a) } else { mbit(number(a, 0)) };
    let probe = v.probe.filter(|p| p.0 == latency && p.1 < l.len()).map(|(_, k)| {
        let at = k as f64 / step * 100.0;
        html!("<i class=\"cur\" style=\"left:{}%\"></i><span class=\"bul {}\" style=\"left:{}%\">{} · {}</span>", at, if k > 18 { "g" } else { "" }, at, say(l[k]), n("session.statistics.sAgo", l.len() - 1 - k))
    });
    html!(
        "<div class=\"ks-gph\" data-g=\"{}\"><p><b>{}</b><small>{}</small><span class=\"ks-m\">{}</span></p><div class=\"ks-tr2\" role=\"img\"><svg viewBox=\"0 0 300 60\" preserveAspectRatio=\"none\"><path class=\"aire\" d=\"M{}L300 60L0 60Z\"></path><path class=\"ref\" d=\"M0 {}H300\"></path><path class=\"tra\" d=\"M{}\"></path></svg><em class=\"{}\" style=\"top:{}%\">{}</em><i class=\"pt\" style=\"top:{}%\"></i>{}</div></div>",
        if latency { "lat" } else { "deb" },
        tx(if latency { "session.statistics.latency" } else { "session.statistics.bitrate" }),
        tx("session.statistics.last30Seconds"),
        say(last),
        p,
        y(mark),
        p,
        if near { "bas" } else { "" },
        y(mark) / h * 100.0,
        tx(if latency { "session.statistics.n1Frame" } else { "session.statistics.targetBitrate" }),
        y(last) / h * 100.0,
        probe
    )
}

pub(super) fn table(l: Vec<(&str, String)>) -> Html {
    let l: Vec<Html> = l.into_iter().map(|(k, x)| html!("<div><dt>{}</dt><dd>{}</dd></div>", tx(k), x)).collect();
    html!("<dl class=\"ks-dl\">{}</dl>", l)
}

pub(super) fn stats(s: &Session, v: &View) -> Html {
    let (t, i) = (&s.stats, &s.image);
    let (sum, one) = (t.steps.iter().map(|v| v.max(0.0)).sum::<f64>(), 1000.0 / i.fps.max(1) as f64);
    let most = (sum * 1.08).max(one * 1.12);
    let mut x = 0.0;
    let mut places = Vec::new();
    for (name, class, l) in [("session.statistics.onTheComputer", "l-ordi", 0..3), ("", "l-reseau", 3..4), ("session.statistics.onThisDevice", "l-ici", 4..6)] {
        let rows: Vec<Html> = l
            .clone()
            .map(|k| {
                let a = x;
                let step = t.steps[k].max(0.0);
                x += step;
                html!("<div class=\"ks-et\"><span>{}</span><i><u style=\"left:{}%;width:{}%\"></u></i><span class=\"ks-m\">{}</span></div>", tx(STEPS[k]), a / most * 100.0, step / most * 100.0, if t.steps[k] < 0.0 { "—".into() } else { number(step, 1) })
            })
            .collect();
        places.push(html!("<div class=\"ks-lieu {}\">{}{}</div>", class, (!name.is_empty()).then(|| html!("<p><b>{}</b><span class=\"ks-m\">{}</span></p>", tx(name), number(t.steps[l].iter().map(|v| v.max(0.0)).sum(), 1))), rows));
    }
    let cascade = html!("<div class=\"ks-casc\" style=\"--im:{}%\"><span class=\"ks-une\"><em>{}</em></span>{}</div>", one / most * 100.0, tx("session.statistics.n1Frame"), places);
    let path = if s.guest() {
        s.relay.then(|| li(tx("session.common.viaTheRelay"), tx("session.path.aGuestAlwaysGoesThrough"), None, ""))
    } else {
        let title = tx("settings.setting.directe.label");
        match &s.direct_said {
            _ if !s.away || !has(Fonction::ConnexionDirecte) => None,
            Some((said, true)) => Some(lsw("directe", s.direct, title, said, None)),
            Some((why, false)) => Some(lsw("directe", false, title, "", Some(why))),
            None => shows_all().then(|| lsw("directe", s.direct, title, tx(if s.direct && !s.direct_works { "session.path.thisNetworkDoesntAllowIt" } else { "session.path.oftenFasterThanTheRelay" }), None)),
        }
    };
    let aim = if s.link == Link::Weak {
        txv("session.statistics.mbitSLoweredNetworkSaturated", &[("n", &s.aim().to_string()), ("m", &i.bitrate.to_string())])
    } else {
        n(if i.codec == Codec::PyroWave { "session.statistics.mbitSPyrowaveAutoPaused" } else if !i.adaptive { "session.statistics.mbitSFixed" } else if i.by_hand { "session.statistics.mbitSSetByHand" } else { "session.statistics.mbitSAuto" }, s.aim())
    };
    let mut got = received(i);
    got.pop();
    let mut rows = vec![("session.statistics.targetBitrate", aim), ("session.statistics.connection", tx(if s.relay { "session.common.viaTheRelay" } else { "session.common.direct" }).into()), ("session.statistics.network", n("session.statistics.roundTripMs", number(t.round_trip, 1))), ("session.group.picture", got.join(" · "))];
    if !t.sound.is_empty() { rows.push(("session.group.sound", t.sound.clone())) }
    rows.extend([("session.statistics.lostFrames", t.lost_frames.to_string()), ("session.statistics.lostPackets", t.lost_packets.to_string()), ("session.statistics.keyframes", t.keyframes.to_string())]);
    let more: Vec<Html> = t.more.iter().map(|(k, x)| html!("<div><dt>{}</dt><dd>{}</dd></div>", k, x)).collect();
    html!(
        "{}<div class=\"ks-corps deux sta\"><div class=\"ks-a\"><p class=\"ks-gros\"><b>{}</b><span>ms</span><small>{}</small></p>{}{}{}</div><div class=\"ks-z\">{}{}{}{}</div></div>",
        head(v, tx("session.statistics.statistics"), None, None),
        number(t.last(), 1),
        tx("session.statistics.fromCaptureToYourScreen"),
        cascade,
        path,
        lsw("epingle", s.pinned, tx("session.statistics.keepOnScreen"), "", None),
        curve(s, v, true),
        curve(s, v, false),
        table(rows),
        when(!more.is_empty(), || html!("<dl class=\"ks-dl\">{}</dl>", more))
    )
}

/// Partir demande confirmation si un enregistrement ou des invités sont en cours ; un ami choisit entre partir et rendre.
pub(super) fn leave(s: &Session, v: &View) -> Html {
    if s.friend() {
        return html!("{}<div class=\"ks-corps\"><p class=\"ks-intro\">{} {}</p><div class=\"ks-pied\">{}{}</div></div>", head(v, &n("session.leave.giveTheComputerBackTo", &s.friend), None, None), tx("session.leave.disconnectingClosesTheSessionYou"), tx("session.leave.givingItBackEndsThe"), btn(tx("session.leave.giveBackTheComputer"), "part", "", "cle", "rend"), btn(tx("session.common.disconnect"), "part", "pr", "", ""));
    }
    html!(
        "{}<div class=\"ks-corps\">{}{}<div class=\"ks-pied\">{}{}</div></div>",
        head(v, &n("session.leave.disconnectFrom", &s.name), None, None),
        s.recording.map(|t| html!("<p class=\"ks-intro\">{} <span class=\"ks-m\">{}</span>. {}</p>", tx("session.recording.recording"), clock(t), tx("session.leave.recordingStopsAndTheFile"))),
        when(!s.share.guests.is_empty(), || html!("<p class=\"ks-intro\">{}</p>", n("session.leave.sharingStops", guests(s.share.guests.len())))),
        btn(tx("session.leave.stay"), "fermerPan", "", "", ""),
        btn(super::barre::leave(s), "part", "pr", "", "")
    )
}
