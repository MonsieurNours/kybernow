//! Une partie sur une console PlayStation : la même barre, ses propres réglages, qui valent à la prochaine partie.

use super::panneaux::sharpness;
use super::*;
use crate::vues::dispo::{Fonction, has};
use crate::vues::when;

pub(super) fn codec(c: &Console) -> &'static str {
    if c.ps4 || c.format == 1 { "H.264" } else { "H.265" }
}
fn received(c: &Console, i: &Image) -> Vec<String> {
    let mut l = vec![size_text(i.size.0, i.size.1), n("session.common.fps", if c.rate == 1 { 30 } else { 60 }), codec(c).into()];
    if c.hdr && c.format != 1 { l.push("HDR".into()) }
    l
}

pub(super) fn image(s: &Session, v: &View, c: &Console) -> Html {
    let (i, tv) = (&s.image, v.tv());
    let sizes = (size_text(i.size.0, i.size.1), size_text(i.screen.0, i.screen.1));
    html!(
        "{}<div class=\"ks-corps\">{}{}{}{}{}</div>",
        head(v, tx("session.group.picture"), None, v.narrow().then(|| html!("<p class=\"ks-rl\">{}</p>", received(c, i).join(" · ")))),
        when(has(Fonction::AgrandissementConsole), || html!("{}{}{}", effect("session.effet.appliesRightAway", "vite"), lsw("agr", i.upscale && !i.upscale_hdr, tx("settings.setting.agrandir.label"), &txv("session.upscaling.fromToThisScreens", &[("n", &sizes.0), ("m", &sizes.1)]), i.upscale_hdr.then(crate::vues::stretched).as_deref()), when(i.upscale && !i.upscale_hdr, || fold("nette", sharpness(i, tv))))),
        effect("session.playstation.fromTheNextGame", "relance"),
        li(tx("session.common.resolution"), "", Some(segn("cdef", tx("session.common.resolution"), &["Auto", "1080p", "720p", "540p"], c.definition, tv)), "haut2"),
        li(tx("session.common.framesPerSecond"), "", Some(segn("chz", tx("session.common.framesPerSecond"), &["60", "30"], c.rate, tv)), ""),
        li(tx("session.common.videoFormat"), if c.ps4 { tx("session.playstation.264") } else { "" }, (!c.ps4).then(|| segn("cfmt", tx("session.common.videoFormat"), &["Auto", "H.264", "H.265"], c.format, tv)), "")
    )
}

fn force(key: &str, name: &str, at: u32, tv: bool) -> Html {
    let s = slide(&Slide { key, name, max: 100, step: 10, at, said: percent(at), less: ("cPas", format!("{key}:-10"), format!("{name} −")), more: ("cPas", format!("{key}:10"), format!("{name} +")) }, tv);
    html!("<div class=\"ks-l ks-ld\"><div><b>{}</b></div><div class=\"ks-deb\">{}</div></div>", name, s)
}

pub(super) fn controls(v: &View, c: &Console) -> Html {
    let tv = v.tv();
    let body = if c.pad {
        html!("<h3>{}</h3>{}{}<p class=\"ks-note\">{}</p>", tx("session.playstation.dualsense"), force("cvib", tx("session.common.rumble"), c.rumble, tv), force("cgach", tx("session.gamepadFeatures.adaptiveTriggers"), c.triggers, tv), tx("session.playstation.hdHapticsGoThroughThe"))
    } else {
        html!("<p class=\"ks-intro\">{}</p>{}", tx("session.playstation.theKeyboardAndMouseStand"), li(tx("session.playstation.mouse"), tx("session.playstation.capturedItTurnsTheCamera"), Some(btn(tx(if c.captured { "session.playstation.releaseTheMouse" } else { "session.playstation.captureTheMouse" }), "prendSouris", "", "", "")), ""))
    };
    let foot = if tv { btn(tx("session.common.shortcuts"), "raccourcis", "", "aide", "") } else { btn(tx("session.playstation.setUpTheKeys"), "consoleR", "", "clavier", "") };
    html!("{}<div class=\"ks-corps\">{}<div class=\"ks-pied\">{}{}</div></div>", head(v, tx("session.group.controls"), (!tv).then(|| btn(tx("session.common.shortcuts"), "raccourcis", "nu", "aide", "")), None), body, when(tv && c.settings, || btn(tx("session.common.allSettings"), "reglages", "", "reglages", "")), foot)
}

pub(super) fn stats(s: &Session, v: &View, c: &Console) -> Html {
    let rows = vec![
        ("session.playstation.received", format!("{} · {}", n("session.common.fps", c.fps), mbit(number(c.bitrate, 1)))),
        ("session.group.picture", received(c, &s.image).join(" · ")),
        ("session.playstation.requestedBitrate", mbit(c.asked)),
        ("session.statistics.connection", tx(if s.relay { "session.common.viaTheRelay" } else { "session.common.direct" }).into()),
        ("session.statistics.lostFrames", s.stats.lost_frames.to_string()),
        ("session.playstation.repairedFrames", c.repaired.to_string()),
    ];
    html!("{}<div class=\"ks-corps sta1\">{}{}{}</div>", head(v, tx("session.statistics.statistics"), None, None), ordi::curve(s, v, false), ordi::table(rows), lsw("epingle", s.pinned, tx("session.statistics.keepOnScreen"), "", None))
}
