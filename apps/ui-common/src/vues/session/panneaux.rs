//! Image et qualité, Son, Commandes, Partager. Mêmes noms, même ordre et mêmes valeurs que la page « Image » de « Votre
//! ordinateur ».

use super::barre::{profile, quality};
use super::*;
use crate::vues::dispo::{Fonction, has};
use crate::vues::{repere, when};

/// Ce que l'on reçoit, morceau par morceau.
pub(super) fn received(i: &Image) -> Vec<String> {
    let mut l = vec![size_text(i.size.0, i.size.1), n("session.common.fps", i.fps), i.codec.name().into()];
    if i.colours == 1 { l.push("4:4:4".into()) }
    if i.colours == 2 { l.push("HDR".into()) }
    l.push(mbit(i.now));
    l
}
fn received_line(i: &Image) -> Html {
    let on = i.restarting != Restart::No;
    html!("<p class=\"ks-rl {}\">{}</p>", if on { "encours" } else { "" }, if on { tx("session.common.thePictureIsRestarting").to_string() } else { received(i).join(" · ") })
}
fn received_card(i: &Image) -> Html {
    let on = i.restarting != Restart::No;
    let l: Vec<Html> = received(i).iter().map(|x| html!("<span>{}</span>", x)).collect();
    html!("<div class=\"ks-recu {}\"><h3>{}</h3><p>{}</p></div>", if on { "encours" } else { "" }, tx(if on { "session.common.thePictureIsRestarting" } else { "session.common.youReceive" }), l)
}

pub(super) fn sharpness(i: &Image, tv: bool) -> Html {
    let name = tx("settings.setting.nettete.label");
    let s = slide(&Slide { key: "nette", name, max: 100, step: 5, at: i.sharpness, said: percent(i.sharpness), less: ("nettePas", "-5".into(), format!("{name} −")), more: ("nettePas", "5".into(), format!("{name} +")) }, tv);
    html!("<div class=\"ks-l ks-ld\"><div><b>{}</b></div><div class=\"ks-deb\">{}</div></div>", name, s)
}

/// Le débit suit une échelle qui serre les petites valeurs : 0 à 1000 sur le curseur.
pub fn bitrate_at(v: u32, max: u32) -> u32 {
    ((v.max(5) as f64 / 5.0).ln() / (max as f64 / 5.0).ln() * 1000.0).round().clamp(0.0, 1000.0) as u32
}
pub fn bitrate_of(x: u32, max: u32) -> u32 {
    (((5.0 * (max as f64 / 5.0).powf(x as f64 / 1000.0)) / 5.0).round() * 5.0).max(5.0) as u32
}

pub(super) fn image(s: &Session, v: &View) -> Html {
    let (i, tv) = (&s.image, v.tv());
    let title = tx("session.panel.pictureAndQuality");
    match s.role {
        Role::Guest(_) => {
            let q: Vec<&str> = (0..5).map(quality).collect();
            return html!("{}<div class=\"ks-corps\">{}{}{}</div>", head(v, title, None, None), when(s.computer.guest_chooses && s.computer.displays.len() > 1, || super::ordi::screens(s, v)), li(tx("session.common.pictureQuality"), tx("session.qualite.theHostAlwaysComesFirst"), Some(segn("qualite", tx("session.common.pictureQuality"), &q, i.quality, tv)), "haut2 q5"), received_card(i));
        }
        Role::Friend => return html!("{}<div class=\"ks-corps\">{}{}</div>", head(v, title, None, None), when(!i.colours_absent.contains(&2), || lsw("hdr", i.colours == 2, tx("session.common.hdr"), tx("session.hdr.richerColoursAndBrighterHighlights"), None)), received_card(i)),
        Role::Host => {}
    }
    let p = profile(i.profile);
    let phrases = ["settings.profils.phrases.0", "settings.profils.phrases.1", "settings.profils.phrases.2", "settings.profils.phrases.3"];
    let one: Vec<Html> = (0..4)
        .map(|k| {
            let on = k == i.profile;
            html!(
                "<button role=\"radio\" aria-checked=\"{}\" class=\"{}\" data-a=\"regle\" data-v=\"prof:{}\" tabindex=\"{}\">{}<span><b>{}</b><small>{}</small></span></button>",
                on && i.changed == 0,
                if on && i.changed > 0 { "base" } else { "" },
                k,
                if on || tv { "0" } else { "-1" },
                ic(["jeu", "bureau", "max", "auto"][k]),
                profile(k),
                tx(phrases[k])
            )
        })
        .collect();
    let narrow = v.narrow();
    let note = if i.changed > 0 {
        let gap = if i.changed > 1 { txv("settings.profils.ecart", &[("x", &i.changed.to_string())]) } else { tx("settings.profils.ecart1").into() };
        Some(fold("perso", html!("<p class=\"ks-perso\"><span><b>{}</b> {}, {}</span>{}</p>", tx("session.profile.custom"), txv("settings.profils.depuis", &[("p", p)]), gap, btn(&txv("settings.profils.revenir", &[("p", p)]), "revenir", "nu", "retour", ""))))
    } else {
        narrow.then(|| html!("<p class=\"ks-dit\">{}</p>", tx(phrases[i.profile.min(3)])))
    };
    let profiles = html!("<div class=\"ks-profils m-groupe {}\" role=\"radiogroup\" aria-label=\"{}\">{}{}</div>{}", if i.changed > 0 { "sans" } else { "" }, tx("session.common.profile"), repere(), one, note);
    let rate = {
        let name = tx("settings.setting.debit.label");
        let at = bitrate_at(i.bitrate, i.max_bitrate);
        let s = slide(&Slide { key: "debit", name, max: 1000, step: 1, at, said: mbit(i.bitrate), less: ("debPas", "-10".into(), tx("session.debit.lowerTheBitrate").into()), more: ("debPas", "10".into(), tx("session.debit.raiseTheBitrate").into()) }, tv);
        html!(
            "<div class=\"ks-l ks-ld\"><div><b>{}</b><p>{}</p></div><div class=\"ks-deb\"><button class=\"ks-pil\" data-a=\"debAuto\" aria-pressed=\"{}\">{}</button>{}</div></div>",
            name,
            if i.by_hand { tx("settings.debit.main").to_string() } else { txv("settings.debit.choisi", &[("p", p)]) },
            !i.by_hand,
            tx("session.debit.auto"),
            s
        )
    };
    let up = has(Fonction::Agrandissement).then(|| {
        if i.upscale_hdr { return lsw("agr", false, tx("settings.setting.agrandir.label"), "", Some(&crate::vues::stretched())) }
        let help = if i.upscale_failed { tx("session.upscaling.turnedItselfOffThisDevice").to_string() } else if i.upscale_battery { tx("session.upscaling.offOnBatteryYouCanTurn").into() } else if !i.smaller { tx("session.upscaling.thePictureAlreadyMatchesThis").into() } else if i.upscale { txv("session.upscaling.fromToThisScreens", &[("n", &size_text(i.size.0, i.size.1)), ("m", &size_text(i.screen.0, i.screen.1))]) } else { tx("session.upscaling.sharpensThePictureWhenIt").into() };
        html!("{}{}", lsw_c("agr", i.upscale, tx("settings.setting.agrandir.label"), &help, None, if i.upscale_failed { " averti" } else { "" }), when(i.upscale, || fold("nette", sharpness(i, tv))))
    });
    let formats: Vec<(String, String)> = std::iter::once(("auto".to_string(), tx("session.format.auto").to_string())).chain(Codec::ALL.into_iter().filter(|c| !i.absent.contains(c)).map(|c| (c.id().to_string(), c.name().to_string()))).collect();
    let off: Vec<(String, String)> = i.refused.iter().map(|(c, w)| (c.id().to_string(), w.clone())).collect();
    let about = match i.chosen { Some(_) => tx(match i.codec { Codec::Hevc => "settings.formats.hevc", Codec::H264 => "settings.formats.h264", Codec::Av1 => "settings.formats.av1", Codec::PyroWave => "settings.formats.pyrowave" }), None => tx(["settings.formats.autoT.0", "settings.formats.autoT.1", "settings.formats.autoT.2"][i.auto_note.min(2)]) };
    let risk = i.risky.map(|r| if r == "relais" { tx("settings.formats.relais") } else { tx("settings.formats.wifi") });
    let format = li(tx("settings.setting.codec.label"), &format!("{about}{}", risk.map_or(String::new(), |r| format!(" {r}"))), Some(seg("format", tx("session.common.videoFormat"), &formats, i.chosen.map_or("auto", Codec::id), &off, tv)), if risk.is_some() { "haut2 averti" } else { "haut2" });
    let why = match i.codec { Codec::H264 => tx("settings.couleursNon.h264"), Codec::Av1 => tx("settings.couleursNon.av1"), _ => "" };
    let coff: Vec<(String, String)> = i.codec.refuses().iter().enumerate().filter(|(_, r)| **r).map(|(k, _)| (k.to_string(), why.to_string())).collect();
    let coff: Vec<(String, String)> = coff.into_iter().chain(i.colours_refused.iter().map(|(k, w)| (k.to_string(), w.clone()))).collect();
    let cv: Vec<(String, String)> = [tx("settings.value.couleurs.0"), tx("settings.value.couleurs.1"), tx("settings.value.couleurs.2")].iter().enumerate().filter(|(k, _)| !i.colours_absent.contains(k)).map(|(k, t)| (k.to_string(), t.to_string())).collect();
    let colours = when(cv.len() > 1, || li(
        tx("settings.setting.couleurs.label"),
        &format!("{}{}{}", tx(["settings.couleursT.0", "settings.couleursT.1", "settings.couleursT.2"][i.colours.min(2)]), if why.is_empty() { "" } else { " " }, why),
        Some(seg("coul", tx("settings.setting.couleurs.label"), &cv, &i.colours.to_string(), &coff, tv)),
        "haut2",
    ));
    let defs: Vec<(String, String)> = [(0, tx("settings.value.def.0")), (3, tx("settings.value.def.3")), (1, tx("settings.value.def.1")), (2, tx("settings.value.def.2"))].into_iter().filter(|(k, _)| if tv { k % 2 == 0 } else { *k != 3 || i.follows && has(Fonction::CommeLaFenetre) }).map(|(k, t)| (k.to_string(), t.to_string())).collect();
    let sizes: Vec<String> = if i.sizes.is_empty() { &SIZES[..] } else { &i.sizes }.iter().map(|z| size_text(z.0, z.1)).collect();
    let sizes: Vec<&str> = sizes.iter().map(String::as_str).collect();
    let def = li(tx("settings.setting.def.label"), "", Some(html!("{}{}", seg("def", tx("session.common.resolution"), &defs, &i.definition.to_string(), &[], tv), when(i.definition == 2, || fold("sur", segn("sur", tx("session.common.resolution"), &sizes, i.custom, tv))))), "");
    let fit = i.fit.as_ref().map(|(name, why)| li(name, why, Some(btn(tx("session.taille.match"), "adapter", "", "", "panneau")), "haut2"));
    let hz = li(tx("settings.setting.hz.label"), "", Some(segn("hz", tx("session.common.framesPerSecond"), &[tx("settings.value.hz.0"), tx("settings.value.hz.1"), tx("settings.value.hz.2")], i.rate, tv)), "");
    let seen = when(!tv, || li(tx("settings.setting.vus.label"), "", Some(segn("vus", tx("session.common.displays"), &[tx("settings.value.vus.0"), tx("settings.value.vus.1"), tx("settings.value.vus.2")], i.displays, tv)), ""));
    let rest = html!(
        "{}{}{}{}{}{}{}{}{}{}{}{}{}{}",
        effect("session.effet.appliesRightAway", "vite"),
        rate,
        lsw("adapt", i.adaptive, tx("settings.setting.adaptatif.label"), if i.codec == Codec::PyroWave { tx("settings.debit.pause") } else { tx("settings.setting.adaptatif.help") }, None),
        up,
        effect("session.effet.restartsThePictureBriefly", "relance"),
        i.light.map(|on| lsw("leger", on, tx("session.weakNetwork.lightenThePicture"), tx("session.weakNetwork.pictureAt19201080And"), None)),
        format,
        colours,
        def,
        fit,
        hz,
        seen,
        i.tip.as_ref().map(|[name, told, stop, v]| li(name, told, Some(btn(stop, "app", "", "", v)), "haut2")),
        btn(tx("session.common.allSettings"), "reglages", "nu", "reglages", "")
    );
    if narrow { html!("{}<div class=\"ks-corps img cp\">{}{}</div>", head(v, title, None, Some(received_line(i))), profiles, rest) } else { html!("{}<div class=\"ks-corps deux img\"><div class=\"ks-a\">{}{}</div><div class=\"ks-z\">{}</div></div>", head(v, title, None, None), profiles, received_card(i), rest) }
}

pub(super) fn sound(s: &Session, v: &View) -> Html {
    let (so, tv) = (&s.sound, v.tv());
    let all = [tx("session.channels.auto"), tx("session.channels.stereo"), tx("session.channels.51"), tx("session.channels.71"), tx("session.channels.onTheComputer")];
    let own: Vec<&str> = so.names.iter().map(String::as_str).collect();
    let all = if own.is_empty() { &all[..] } else { &own[..] };
    let list = &all[..5.min(all.len())];
    let keep = when(s.computer.others.iter().any(|o| o.open), || lsw("garder", so.keep, tx("session.common.keepSound"), tx("session.garder.thisSessionStaysAudibleWhen"), None));
    let mic = when(s.mic_here() && !tv, || {
        let bars: Vec<Html> = (0..24).map(|_| Html("<i></i>".into())).collect();
        html!("{}{}", lsw("micro", so.mic, tx("session.common.microphone"), tx("session.micro.sendsThisDevicesMicrophoneTo"), so.mic_refused.as_deref()), when(so.mic, || fold("vu", html!("<div class=\"ks-vu\">{}</div>", bars))))
    });
    let camera = when(s.camera_here(), || {
        if tv && so.cameras.is_empty() { return li(tx("session.common.camera"), tx("session.camera.offAtTheStartOf"), Some(btn(tx("session.camera.chooseAnIphoneOrIpad"), "bascule", "", if so.camera { "cam" } else { "camno" }, "cam")), "haut2") }
        let names: Vec<&str> = so.cameras.iter().map(String::as_str).collect();
        html!("{}{}", lsw("cam", so.camera, tx("session.common.camera"), tx("session.camera.offAtTheStartOf"), so.camera_refused.as_deref()), when(so.camera && names.len() > 1, || fold("camsrc", li(tx("session.camera.cameraToSend"), "", Some(segn("camSrc", tx("session.camera.cameraToSend"), &names, so.camera_at, tv)), "haut2"))))
    });
    html!("{}<div class=\"ks-corps\">{}{}{}{}{}</div>", head(v, so.title.as_deref().unwrap_or(tx(if tv { "session.panel.soundAndCamera" } else { "session.panel.soundMicrophoneAndCamera" })), None, None), when(s.host(), || li(tx("session.common.sound"), "", Some(segn("voies", tx("session.common.sound"), list, so.channels, tv)), "haut2")), lsw("muet", so.muted, tx("session.common.muteHere"), tx("session.muted.soundKeepsPlayingOnThe"), None), keep, mic, camera)
}

/// Les touches que cet appareil garde pour lui, face à un PC ou à un Mac : leur nom ici, leur texte, ce qu'elles font.
pub const KEYS: [(&str, &str, &str); 10] = [
    ("cad", "session.keys.ctrlAltDel", "session.keys.lockSwitchUser"),
    ("win", "session.keys.alone", "session.keys.startMenu"),
    ("tab", "session.keys.altTab", "session.keys.switchApps"),
    ("imp", "session.keys.printScreen", "session.keys.screenshot"),
    ("d", "session.keys.d", "session.keys.desktop"),
    ("l", "session.keys.l", "session.keys.lock"),
    ("f4", "session.keys.altF4", "session.keys.closeTheWindow"),
    ("esc", "session.keys.esc", "session.keys.cancel"),
    ("gest", "session.keys.ctrlShiftEsc", "session.keys.taskManager"),
    ("f11", "session.keys.f11", "session.keys.fullScreen"),
];
pub const MAC_KEYS: [(&str, &str, &str); 6] = [("m1", "session.keys.m1", "session.keys.switchApp"), ("m2", "session.keys.space", "session.keys.spotlight"), ("m3", "session.keys.q", "session.keys.lock"), ("m4", "session.keys.n5", "session.keys.screenshot"), ("m5", "session.keys.esc2", "session.keys.forceQuit"), ("esc", "session.keys.esc", "session.keys.cancel")];

/// Les deux menus de session, en tout petit : l'image dessous, la commande à sa place.
fn sketch(bar: bool) -> Html {
    let top = if bar { "<path class=\"v\" d=\"M18 1h68v6l-4 4H18z\"></path><path class=\"t\" d=\"M39 11L49 1\"></path>" } else { "<path class=\"v\" d=\"M8 8h11v7l-4 4H8z\"></path><path class=\"t\" d=\"M9.500 17.500l8-8\"></path><path class=\"v d\" d=\"M23 8h25v30l-4 4H23z\"></path>" };
    html!("<svg class=\"ks-ap\" viewBox=\"0 0 104 62\"><path class=\"e\" d=\"M.5.5h103v61H.5z\"></path><path class=\"f\" d=\"M1 61L62 1h41v60z\"></path>{}</svg>", Html(top.into()))
}

fn pads(s: &Session, v: &View) -> Html {
    let (c, tv) = (&s.controls, v.tv());
    let names = [tx("session.gamepadView.auto"), tx("session.gamepadView.dualsense"), tx("session.gamepadView.xbox")];
    let detail = |p: &Pad| {
        if p.xbox { return html!("<p class=\"ks-dit\">{}</p>", tx("session.gamepadView.gamesSeeItAsAn")) }
        let known = if crate::vues::dispo::shows_all() {
            let whole = p.seen != 2;
            let say = |k: &str| tx(&format!("session.gamepadFeatures.{k}")).to_string();
            [("gyroscope", whole, false), ("touchpad", whole, false), ("adaptiveTriggers", whole, false), ("hdRumble", whole, true), ("rumble", true, false)].map(|(k, ok, usb)| (say(k), ok, if !ok { say("notAsXbox") } else if usb { say("overUsb") } else { String::new() })).to_vec()
        } else { p.features.clone() };
        let l: Vec<Html> = known.into_iter().map(|(name, ok, why)| html!("<li class=\"{}\">{}<span>{}{}</span></li>", if ok { "" } else { "non" }, ic(if ok { "ok" } else { "non" }), name, (!why.is_empty()).then(|| html!(" <small>{}</small>", why)))).collect();
        let l = (!l.is_empty()).then(|| html!("<ul class=\"ks-marche\">{}</ul>", l));
        html!("{}{}", li(tx("settings.setting.manette.label"), &format!("{} {}", tx(["session.gamepadViewHelp.theDualsenseForGamesThat", "session.gamepadViewHelp.gamesShowTheDualsenseButtons", "session.gamepadViewHelp.forGamesThatOnlyKnow"][p.seen.min(2)]), tx("session.gamepadView.theControllerReconnectsForA")), Some(seg("manVue", tx("session.common.controllerSeenByGames"), &["auto", "ds", "xbox"].iter().zip(names).map(|(k, t)| (k.to_string(), t.to_string())).collect::<Vec<_>>(), ["auto", "ds", "xbox"][p.seen.min(2)], &[], tv)), "haut2"), l)
    };
    let all: Vec<Html> = c
        .pads
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let k = i + 1;
            let open = v.pad == k && has(Fonction::ManetteVue);
            let colon = if crate::i18n::english() { ": " } else { "\u{a0}: " };
            let seen = has(Fonction::ManetteVue).then(|| format!(" · {}{colon}{}", tx("session.gamepadView.seenByGames"), names[if p.xbox { 2 } else { p.seen.min(2) }])).unwrap_or_default();
            html!(
                "<li data-k=\"m{}\"><button class=\"ks-ml\" data-a=\"{}\" data-v=\"{}\" aria-expanded=\"{}\">{}<span><b>{}</b><small>{}{}</small></span>{}</button>{}</li>",
                k,
                // Sans détail à déplier, la manette mène à la page qui l'essaie.
                if has(Fonction::ManetteVue) { "manOuv" } else { "manettes" },
                k,
                open,
                ic("pad"),
                p.name,
                n("session.common.player", k),
                seen,
                when(has(Fonction::ManetteVue), || ic_c("bas", "ks-chv")),
                when(open, || fold(&format!("d{k}"), detail(p)))
            )
        })
        .collect();
    html!("<div class=\"ks-man\"><h3>{}</h3>{}<ul>{}</ul></div>", tx("session.common.controllers"), c.pads_refused.then(|| html!("<p class=\"ks-note av\">{}</p>", tx("session.controllers.controllersUnavailableOnThisComputer"))), all)
}

pub(super) fn controls(s: &Session, v: &View) -> Html {
    let (c, tv) = (&s.controls, v.tv());
    let keys: &[(&str, &str, &str)] = if c.mac { &MAC_KEYS } else { &KEYS };
    let keys: Vec<Html> = keys.iter().map(|(k, a, b)| html!("<button data-a=\"touche\" data-v=\"{}\"><b>{}</b><small>{}</small></button>", k, super::keys(tx(a)), super::keys(tx(b)))).collect();
    let keys = html!("<div class=\"ks-tch\"><h3>{}</h3><p>{}</p><div class=\"ks-gr\">{}</div></div>", tx("session.common.keys"), tx("session.touches.sentToTheComputerEven"), keys);
    let rest = if tv {
        html!(
            "{}{}{}{}<div class=\"ks-pied\">{}{}</div>",
            pads(s, v),
            when(c.remote && !c.no_keys, || lsw("teleSouris", c.remote_mouse, tx("session.tvMouse.remoteAsMouse"), "", None)),
            when(!c.no_keys, || lsw("manSouris", c.pad_mouse, tx("session.tvMouse.controllerAsMouse"), tx("session.tvMouse.leftStickPointerAClick"), None)),
            lsw("vib", c.rumble, tx("session.common.rumble"), "", None),
            when(!c.no_text, || btn(tx("session.tvMouse.typeText"), "texte", "", "texte", "")),
            btn(tx("session.common.shortcuts"), "raccourcis", "", "aide", "")
        )
    } else {
        let menus: Vec<Html> = [("barre", false, tx("settings.value.menu.0")), ("bouton", true, tx("settings.value.menu.1"))]
            .into_iter()
            .map(|(k, f, t)| html!("<button role=\"radio\" data-a=\"regle\" data-v=\"menu:{}\" aria-checked=\"{}\" tabindex=\"{}\">{}<span>{}</span></button>", k, s.floating == f, if s.floating == f { "0" } else { "-1" }, sketch(!f), t))
            .collect();
        html!(
            "{}{}{}{}{}{}{}{}",
            li(tx("session.common.mouse"), tx("session.souris.autoSwitchesToTheGame"), Some(segn("souris", tx("session.common.mouse"), &[tx("session.mouseChoice.auto"), tx("session.mouseChoice.desktop"), tx("session.mouseChoice.game")], c.mouse, tv)), "haut2"),
            when(!c.no_pen, || li(tx("session.common.pen"), "", Some(segn("stylet", tx("session.common.pen"), &[tx("session.statistics.pressure"), tx("session.statistics.mouse")], c.pen, tv)), "")),
            when(c.mac, || lsw("ctrlCmd", c.ctrl_command, tx("session.common.ctrlActsAs"), tx("session.ctrlCmd.copyPasteAndTheMacs"), None)),
            when(s.host(), || li(tx("session.common.immersiveMode"), tx("session.immersif.altTabTheKeyAnd"), Some(segn("immersif", tx("session.common.immersiveMode"), &[tx("session.immersive.inFullScreen"), tx("session.immersive.always"), tx("session.immersive.never")], c.immersive, tv)), "haut2")),
            when(s.host(), || li(tx("session.common.sessionMenu"), "", Some(html!("<div class=\"ks-mm m-groupe\" role=\"radiogroup\" aria-label=\"{}\">{}{}</div>", tx("session.common.sessionMenu"), repere(), menus)), "haut2")),
            when(s.host(), || lsw("presse", c.clipboard, tx("session.common.sharedClipboard"), "", None)),
            pads(s, v),
            when(c.pad_mouse_here && !c.pads.is_empty(), || lsw("manSouris", c.pad_mouse, tx("session.tvMouse.controllerAsMouse"), tx("session.tvMouse.leftStickPointerAClick"), None))
        )
    };
    if tv && c.no_keys { return html!("{}<div class=\"ks-corps\">{}</div>", head(v, tx("session.group.controls"), None, None), rest) }
    html!("{}<div class=\"ks-corps deux com\"><div class=\"ks-a\">{}</div><div class=\"ks-z\">{}</div></div>", head(v, tx("session.group.controls"), (!tv).then(|| btn(tx("session.common.shortcuts"), "raccourcis", "nu", "aide", "")), None), keys, rest)
}

fn qr(q: &Option<Qr>) -> Option<Html> {
    let (d, side) = q.as_ref()?;
    let k = side + 4;
    Some(html!("<div class=\"ks-qr\" role=\"img\" aria-label=\"{}\"><svg viewBox=\"-2 -2 {} {}\"><path fill=\"#fff\" d=\"M-2-2h{}v{}h-{}z\"></path><path fill=\"#05070A\" d=\"{}\"></path></svg></div>", tx("session.share.qrCodeForTheShare"), k, k, k, k, k, d))
}
fn code(c: &str, q: &Option<Qr>, help: &str, acts: Html) -> Html {
    html!("<div class=\"ks-code\">{}<div><span class=\"ks-chiffres\" aria-label=\"{} {}\">{}</span><p>{}</p><div class=\"ks-pied\">{}</div></div></div>", qr(q), tx("session.share.code"), c, c, help, acts)
}

pub(super) fn share(s: &Session, v: &View) -> Html {
    let (h, tv) = (&s.share, v.tv());
    let tabs: Vec<Html> = [("partager", Tab::Share, tx("session.sharePages.share")), ("preter", Tab::Lend, tx("session.sharePages.lend")), ("enreg", Tab::Record, tx("session.sharePages.record"))]
        .into_iter()
        .map(|(k, t, x)| html!("<button role=\"radio\" data-a=\"onglet\" data-v=\"{}\" aria-checked=\"{}\" tabindex=\"{}\">{}</button>", k, v.tab == t, if v.tab == t || tv { "0" } else { "-1" }, x))
        .collect();
    // Le lien n'est pas encore prêt : le bouton le dit au lieu de copier.
    let copy = |waits: &Option<String>| when(!tv, || match waits { Some(w) => html!("<button class=\"ks-bt \" data-a=\"lien\" data-v=\"\" aria-disabled=\"true\" data-non=\"{}\"><span>{}</span></button>", w, tx("session.share.copyLink")), None => btn(tx("session.share.copyLink"), "lien", "", "", "") });
    let note = |n: &Option<String>| n.as_ref().map(|n| html!("<p class=\"ks-note av\">{}</p>", n));
    let (title, page) = match v.tab {
        Tab::Share if h.refused.is_some() => (n("session.share.share", &s.name), html!("<p class=\"ks-intro\">{}</p>", h.refused.as_deref().unwrap_or(""))),
        Tab::Lend if h.lend_refused.is_some() => (n("session.lend.lend", &s.name), html!("<p class=\"ks-intro\">{}</p>", h.lend_refused.as_deref().unwrap_or(""))),
        Tab::Record if h.record_refused.is_some() && s.recording.is_none() => (tx("session.recording.recordTheSession").to_string(), html!("<p class=\"ks-intro\">{}</p><p class=\"ks-note av\">{}</p>", tx("session.recording.thePictureAndSoundGo"), h.record_refused.as_deref().unwrap_or(""))),
        Tab::Share if h.code.is_empty() => (n("session.share.share", &s.name), html!("<p class=\"ks-intro\">{}</p>{}<div class=\"ks-pied\">{}</div>", tx("session.share.someoneWatchesOrPlaysWith"), note(&h.note), btn(tx("session.share.createACode"), "codePartage", "pr", "", ""))),
        Tab::Share => {
            let request = h.request.as_ref().map(|(who, about)| fold("dem", html!("<div class=\"ks-dem\"><div><b>{}</b><small>{}</small></div>{}{}</div>", n("session.share.wantsToJoin", who), about, btn(tx("session.common.decline"), "refuse", "", "", ""), btn(tx("session.common.accept"), "accepte", "pr", "", ""))));
            let l: Vec<Html> = h
                .guests
                .iter()
                .enumerate()
                .map(|(i, g)| {
                    let right = |k: &str, on: bool, icon: &str, t: &str| html!("<button class=\"ks-pil\" data-a=\"droit\" data-v=\"{}:{}\" aria-pressed=\"{}\">{}{}</button>", i, k, on, ic(if on { "ok" } else { icon }), t);
                    html!(
                        "<div class=\"ks-inv\" data-k=\"{}\"><div><b>{}</b> · {}<small>{}</small></div><div class=\"ks-pied\">{}{}<button class=\"ks-pil nu\" data-a=\"retire\" data-v=\"{}\">{}</button></div></div>",
                        g.name,
                        g.name,
                        tx(Right::of(g.pad, g.keyboard).key()),
                        g.about,
                        right("m", g.pad, "pad", tx("session.share.controllers")),
                        right("c", g.keyboard, "clavier", tx("session.share.keyboardAndMouse")),
                        i,
                        tx("session.share.remove")
                    )
                })
                .collect();
            let list = if l.is_empty() { html!("<p>{}</p>", tx("session.share.nobodyYet")) } else { html!("{}", l) };
            (
                n("session.share.share", &s.name),
                html!(
                    "{}{}{}<div class=\"ks-invs\"><h3>{}</h3>{}</div>{}<div class=\"ks-pied\">{}</div>",
                    code(&h.code, &h.qr, tx("session.share.joinWithACodeIn"), html!("{}{}", copy(&h.waits), btn(tx("session.share.newCode"), "codePartage", "nu", "", ""))),
                    note(&h.note),
                    request,
                    tx("session.share.guests"),
                    list,
                    when(!h.silent, || lsw("parler", h.speak, tx("session.share.letGuestsSpeak"), "", None)),
                    btn(tx("session.share.stopSharing"), "arrete", "", "", "")
                ),
            )
        }
        Tab::Lend if !h.lend_code.is_empty() => (n("session.lend.lend", &s.name), html!("{}{}<p class=\"ks-intro\">{}</p>", code(&h.lend_code, &h.lend_qr, tx("session.lend.forOneSessionValidFor"), html!("{}{}", copy(&h.lend_waits), btn(tx("session.lend.cancelCode"), "annulePret", "nu", "", ""))), note(&h.lend_note), tx("session.lend.yourFriendPlaysAloneOn"))),
        Tab::Lend => (
            n("session.lend.lend", &s.name),
            html!(
                "<p class=\"ks-intro\">{}</p>{}{}{}<p class=\"ks-note\">{}</p><div class=\"ks-pied\">{}</div>",
                tx("session.lend.yourFriendPlaysAloneOn"),
                note(&h.lend_note),
                li(tx("session.lend.duration"), "", Some(segn("duree", tx("session.lend.duration"), &[tx("session.lend.n1Hour"), tx("session.lend.n2Hours"), tx("session.lend.n4Hours"), tx("session.lend.untilITakeItBack")], v.duration, tv)), "haut2 deuxl"),
                li(tx("session.lend.steamAccount"), "", Some(segn("steam", tx("session.lend.steamAccount"), &[tx("session.lend.theirSteamAccount"), tx("session.lend.yourSteamAccount")], v.steam, tv)), "haut2"),
                tx("session.lend.theySeeNeitherYourDesktop"),
                btn(tx("session.share.createACode"), "codePret", "pr", "", "")
            ),
        ),
        Tab::Record => {
            let on = s.recording;
            (
                tx("session.recording.recordTheSession").to_string(),
                html!(
                    "<p class=\"ks-intro\">{}</p>{}<div class=\"ks-pied\">{}</div>",
                    tx("session.recording.thePictureAndSoundGo"),
                    on.map(|t| html!("<p class=\"ks-tps\">{}<span class=\"ks-m\">{}</span></p>", ic("rond"), clock(t))),
                    if on.is_some() { btn(tx("session.recording.stopRecording"), "stopEnreg", "pr", "", "") } else { btn(tx("session.recording.record"), "enreg", "pr", "rond", "") }
                ),
            )
        }
    };

    html!("{}<div class=\"ks-corps\"><div class=\"ks-seg ks-ong m-groupe\" role=\"radiogroup\" aria-label=\"{}\">{}{}</div><div class=\"ks-pg\"{}>{}{}</div></div>", head(v, &title, None, None), tx("session.group.share"), repere(), tabs, passing(&v.page, ".ks-pg>*"), page, ghost(&v.page))
}
