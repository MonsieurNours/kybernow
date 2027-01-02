//! Les commandes en session de la 0.90 (docs/link-ui.md, « Session ») : ce que l'app sait devient une
//! [`Session`], ce que la personne choisit redevient les actions de l'app. Rien n'est donné tant que rien ne change : tout
//! fermé, la vidéo est seule. L'état reste à l'app ; [`Flow`] garde seulement ce qui a déjà été dit ou montré.

use std::time::{Duration, Instant};

use kybernow_rules::limits::{Device, manual_mbps};
use kybernow_rules::upscale::Held;
use kybernow_ui::appli::session::{Board, Command, PM, PT};
use kybernow_ui::appli::{LoanAsk, Order, Ui};
use kybernow_ui::definitions;
use kybernow_ui::lend::LendRequestUi;
use kybernow_ui::textes::tx;
use kybernow_ui::vues::manette::Pad as Kind;
use kybernow_ui::vues::pret::{Loan, View};
use kybernow_ui::vues::session::{Codec, Computer, Console, Controls, Guest, Image, Link, Modal, Other, Pad, Pan, Qr, Reply, Restart, Right, Role, SIZES, Said, Session, Share, Sound, Stats, Still, Toast, Tone};

use crate::app::{Action, App, Ask, CameraState, HdrUi, IMMERSIVE, IdleUi, LEND_DURATIONS, LendAvail, LendNoticeKind, LendOp, LendSteam, MENU, Online, Phase, Screen, Section, SessionId, SessionUi, ShareAvail, ShareOp, ShareQuality, ShareRole, Target};
use crate::i18n::{decimal, tr};
use crate::model::{Host, Profile, now_secs};
use crate::window_follow::Kind as Fit;

const MOUSE: [&str; 3] = ["auto", "desktop", "game"];
const AUDIO: [&str; 5] = ["auto", "stereo", "5.1", "7.1", "computer"];
const DISPLAYS: [&str; 3] = ["auto", "this", "all"];
const QUALITIES: [ShareQuality; 5] = [ShareQuality::Auto, ShareQuality::Host, ShareQuality::P2160_60, ShareQuality::P1080_60, ShareQuality::P720_30];
const DEFINITIONS: [&str; 5] = ["auto", "p1080", "p720", "p540", "p360"];
const FORMATS: [&str; 3] = ["auto", "h264", "h265"];

/// Un curseur que l'on tire ne demande rien à l'ordinateur avant de s'arrêter.
const SETTLES: f64 = 250.0;
/// Une coupure plus courte se rattrape sans rien demander.
const CUT: Duration = Duration::from_millis(1000);
const BANNER: f64 = 8000.0;
/// La Station ne dit pas quand une demande est arrivée : deux minutes, depuis qu'on la voit.
const REQUEST: u64 = 120;

#[derive(Default)]
pub struct Flow {
    of: Option<SessionId>,
    given: Option<Session>,
    /// Une commande vient de partir : ce que l'écran montre est à confirmer par l'app.
    fresh: bool,
    notice: Option<Instant>,
    reminder: Option<Instant>,
    arrives: Option<f64>,
    captured: Option<Instant>,
    typing: Option<String>,
    pyrowave: Option<Instant>,
    network: Option<Instant>,
    lost: Option<Instant>,
    slowing: kybernow_ui::appli::session::Slowing,
    /// Le débit choisi au curseur, et quand il ne bougera plus.
    bitrate: Option<(u32, f64)>,
    /// « Sur mesure » est choisi, même à la taille d'un autre choix.
    custom: bool,
    qr: [(String, Option<Qr>); 2],
    /// La session dont l'avis d'inactivité est affiché ici.
    still: Option<SessionId>,
    /// La demande de prêt affichée, et celles qui ont leur réponse.
    asked: Option<LendRequestUi>,
    answered: Vec<String>,
    /// La réponse en route, et ce qu'Admin a dit de celle qui n'est pas partie.
    sent: Option<String>,
    unsent: Option<(String, String)>,
    /// « Créneau annulé » se lit encore, jusque-là.
    cancelled: Option<f64>,
    /// L'avis de « Comme la fenêtre » déjà montré ici.
    fit: Option<Instant>,
    /// La demande d'un autre appareil déjà montrée ici ; la liste des appareils prêts se demande.
    near: Option<String>,
    looks: bool,
    /// L'ordinateur à rejoindre de nouveau, dès que la session d'avant a fini.
    again: Option<String>,
}

fn at(l: &[&str], v: &str) -> usize {
    l.iter().position(|x| *x == v).unwrap_or(0)
}

/// Deux textes qui se lisent pareil : le cœur et les écrans n'écrivent pas l'apostrophe ni les espaces de la même façon.
fn same(a: &str, b: &str) -> bool {
    let f = |t: &str| t.trim_end_matches('.').chars().map(|c| match c { '’' => '\'', '\u{a0}' | '\u{202f}' => ' ', c => c }).collect::<String>();
    f(a) == f(b)
}

fn live(s: &SessionUi) -> bool {
    s.opened_at.is_some() && !matches!(s.phase, Phase::Ending | Phase::Ended { .. })
}

// MARK: Ce que l'app sait

fn codec(s: &SessionUi, app: &App) -> Codec {
    let seen = s.stats.as_ref().and_then(|t| t.decoder.rsplit(' ').next()).and_then(|n| Codec::ALL.into_iter().find(|c| c.name() == n));
    seen.or_else(|| Codec::of(app.store.host(&s.host).map_or("hevc", |h| app.session_codec(s.id, h)))).unwrap_or_default()
}

/// Les formats que l'ordinateur ou cet appareil ne fait pas, et pourquoi.
fn refused(app: &App, h: &Host) -> Vec<(Codec, String)> {
    use crate::pyrowave as pw;
    let m = &app.machine;
    let who = m.pi.as_ref().map_or(pw::Decoder::Device, |p| pw::Decoder::Pi { generation: p.generation, link_os: app.is_os() });
    let here = || tr("Cet appareil ne décode pas ce format.", "This device can't decode this format.").to_string();
    [
        (Codec::Hevc, (!m.decodes("hevc")).then(here)),
        (Codec::Av1, if h.av1 { (!m.decodes("av1")).then(here) } else { Some(tx("session.formatRefused.thisComputerCannotEncodeAv1").to_string()) }),
        (Codec::PyroWave, pw::unavailable(&h.name, h.pyrowave, m.pyrowave, who)),
    ]
    .into_iter()
    .filter_map(|(c, w)| Some((c, w?)))
    .collect()
}

/// Les définitions « sur mesure » de cet écran (après « Comme cet écran »), et celle qui est choisie.
fn picks(app: &App, h: &Host) -> (Vec<definitions::Size>, usize) {
    definitions::four(&SIZES.map(|z| z.1), app.machine.display, (h.settings.resolution_width, h.settings.resolution))
}

/// Les mêmes, en pixels ; aucune choisie : le rang d'après la dernière.
fn sizes(app: &App, h: &Host) -> (Vec<(u32, u32)>, usize) {
    let (l, at) = picks(app, h);
    let l: Vec<_> = l[1..].iter().map(|s| definitions::pixels(app.machine.display, *s)).collect();
    let at = if at == 0 { l.len() } else { at - 1 };
    (l, at)
}

/// « 2560 × 1440 »
fn size_of(mode: &str) -> Option<(u32, u32)> {
    let mut n = mode.split('×').map(|p| p.chars().filter(char::is_ascii_digit).collect::<String>().parse::<u32>());
    Some((n.next()?.ok()?, n.next()?.ok()?))
}

fn image(app: &App, s: &SessionUi, flow: &Flow) -> Image {
    let st = s.stats.clone().unwrap_or_default();
    let h = app.store.host(&s.host);
    let received = codec(s, app);
    let hdr = s.hdr.is_some_and(|u| u.lit());
    let size = s.picture_size.or_else(|| size_of(&st.mode)).unwrap_or((1920, 1080));
    let screen = app.machine.display;
    let i = Image {
        codec: received,
        colours: if hdr { 2 } else { 0 },
        now: st.mbps.round() as u32,
        aim: st.aim.map_or(0, |a| a.0),
        size,
        fps: st.fps.round() as u32,
        screen,
        smaller: kybernow_rules::upscale::worth(size, screen),
        // Une image HDR a sa propre surface, que rien n'agrandit encore.
        upscale_hdr: hdr,
        // L'écran qui suit la fenêtre change sans rien annoncer : la dernière image reste telle quelle.
        restarting: if s.follows || matches!(s.phase, Phase::Streaming | Phase::Reconnecting { .. }) { Restart::No } else { Restart::Now },
        follows: s.can_follow,
        quality: s.guest.as_ref().and_then(|g| QUALITIES.iter().position(|q| *q == g.quality)).unwrap_or(0),
        ..Image::default()
    };
    let Some(h) = h.filter(|_| !s.visitor()) else { return i };
    let set = &h.settings;
    let (battery, slow) = (app.machine.on_battery(), app.cuts.has(set.profile.id()));
    let held = set.upscale_held(battery, slow);
    let pyrowave = set.codec == "pyrowave" || received == Codec::PyroWave;
    let chosen = if s.pw_hevc { Some(Codec::Hevc) } else { Codec::of(&set.codec) };
    let hdr_off = match s.hdr {
        None => Some(tr("Cet écran n'est pas en HDR.", "This display isn't in HDR.").to_string()),
        Some(HdrUi { reason, .. }) => reason.map(|r| r.text().to_string()),
    };
    let (sizes, sizes_at) = sizes(app, h);
    Image {
        profile: crate::crystal::profile_index(s.profile).unwrap_or(0),
        changed: set.changes(),
        chosen,
        auto: Codec::of(app.codec_for(h)).unwrap_or_default(),
        refused: refused(app, h),
        auto_note: match (chosen, received) {
            (None, Codec::PyroWave) => 2,
            (None, _) if h.pyrowave && app.machine.pyrowave && !s.pw_wired && matches!(s.profile, Profile::Max | Profile::Auto) => 1,
            _ => 0,
        },
        risky: s.pyrowave_risk().map(|r| match r { crate::pyrowave::Risk::Wifi => "wifi", crate::pyrowave::Risk::Relay => "relais" }),
        colours: if hdr { 2 } else { set.yuv444 as usize },
        colours_refused: hdr_off.map(|w| (2, w)).into_iter().collect(),
        tested: set.auto_view().is_some(),
        bitrate: flow.bitrate.map(|b| b.0).or((set.mbps > 0).then_some(set.mbps)).or(st.aim.map(|a| a.1)).unwrap_or_else(|| st.mbps.round().max(5.0) as u32),
        by_hand: flow.bitrate.map_or(set.mbps, |b| b.0) > 0,
        max_bitrate: manual_mbps(Device::Computer, pyrowave).1,
        adaptive: set.adaptive,
        upscale: set.upscales(battery, slow) && !s.upscale_cut,
        upscale_failed: s.upscale_cut || held == Some(Held::Slow),
        upscale_battery: held == Some(Held::Battery),
        sharpness: u32::from(set.sharpness),
        definition: match set.resolution { _ if s.follows => 3, 0 => 0, 2160 if !flow.custom => 1, _ => 2 },
        fit: s.follow.as_ref().filter(|f| f.kind != Fit::Failed).map(|f| (f.buttons.last().cloned().unwrap_or_default(), f.text.clone())),
        custom: sizes_at,
        sizes,
        // Une autre fréquence, choisie dans les réglages : aucune des trois n'est cochée.
        rate: match set.fps { 0 => 0, 60 => 1, 30 => 2, _ => 3 },
        displays: at(&DISPLAYS, &set.displays),
        light: Some(s.light),
        ..i
    }
}

fn sound(app: &App, s: &SessionUi) -> Sound {
    let mic = s.mic.as_ref().filter(|m| m.shown);
    Sound {
        channels: app.store.host(&s.host).filter(|_| !s.visitor()).map_or(0, |h| at(&AUDIO, &h.settings.audio)),
        surround: app.machine.audio_channels >= 6 && s.console.is_none() && s.guest.is_none(),
        muted: s.muted,
        keep: s.keep_sound,
        has_mic: mic.is_some(),
        has_camera: s.camera_offered,
        mic: mic.is_some_and(|m| m.lit),
        camera: s.camera != CameraState::Off,
        mic_refused: mic.and_then(|m| m.reason.clone()),
        camera_refused: None,
        cameras: s.cameras.iter().map(|c| c.1.clone()).collect(),
        camera_at: s.camera_current.as_ref().and_then(|c| s.cameras.iter().position(|x| x.0 == *c)).unwrap_or(0),
        ..Sound::default()
    }
}

fn controls(app: &App, s: &SessionUi) -> Controls {
    let h = app.store.host(&s.host).filter(|_| !s.visitor());
    Controls {
        mouse: at(&MOUSE, app.mouse_setting(s)),
        pen: (s.pen == crate::pen::MOUSE) as usize,
        no_pen: !s.pen_shown,
        immersive: at(&IMMERSIVE, app.immersive_of(s.id)),
        clipboard: app.clipboard_shared(s),
        pads: app.pads.iter().map(|p| Pad { name: p.name.clone(), seen: kybernow_ui::pad_view::at(s.pads_seen), xbox: Kind::of(&p.name, 0) == Kind::Xbox && kybernow_ui::pad_view::as_xbox(&s.pads_report, p.slot as u32).unwrap_or(s.pads_seen != "dualsense"), features: kybernow_ui::pad_view::features(&s.pads_report, p.slot as u32) }).collect(),
        pads_refused: app.live.get(&s.host).is_some_and(|l| l.pads_unavailable),
        rumble: !s.no_rumble,
        // Aucune télécommande n'arrive à cette app autrement qu'en flèches.
        remote: false,
        remote_mouse: false,
        pad_mouse: s.pad_mouse,
        pad_mouse_here: true,
        mac: app.session_mac(s),
        ctrl_command: h.is_none_or(|h| h.settings.ctrl_command.unwrap_or(true)),
        ..Controls::default()
    }
}

/// Un QR code ne se recalcule que si son lien change.
fn qr(slot: &mut (String, Option<Qr>), link: &str) -> Option<Qr> {
    if slot.0 != link { *slot = (link.to_string(), crate::crystal_steps::qr(link)) }
    slot.1.clone()
}

fn share(app: &App, s: &SessionUi, flow: &mut Flow) -> Share {
    let line = |l: [Option<&str>; 3]| Some(l.into_iter().flatten().collect::<Vec<_>>().join(" ")).filter(|t| !t.is_empty());
    let mut h = Share { refused: app.share_avail(s).filter(|a| *a != ShareAvail::Available).and_then(ShareAvail::text).map(Into::into), note: s.share_error.clone(), ..Share::default() };
    if let Some(v) = &s.share {
        h.code = v.code.clone();
        h.waits = v.relay_wait_text().filter(|_| v.relay_preparing()).map(Into::into);
        h.qr = (!v.relay_preparing()).then(|| qr(&mut flow.qr[0], &v.link)).flatten();
        let full = v.full() && !v.requests().is_empty();
        h.note = line([s.share_error.as_deref(), v.relay_wait_text().or(v.relay_down_text()), full.then(|| tr("Quatre invités au plus.", "Four guests at most."))]);
        h.request = v.requests().first().map(|(_, g)| (g.name.clone(), g.request_meta()));
        h.guests = v.accepted().iter().map(|(_, g)| Guest { name: g.name.clone(), pad: g.role.pads(), keyboard: g.role.kbm(), about: g.meta(now_secs() as i64) }).collect();
        h.speak = v.guests_speak.unwrap_or(false);
        h.silent = v.guests_speak.is_none();
        h.refused = None;
    }
    h.lend_refused = app.lend_avail(s).filter(|a| *a != LendAvail::Available).and_then(LendAvail::text).map(Into::into);
    h.lend_note = s.lend_error.clone();
    if let Some(c) = s.lend.as_ref().and_then(|l| l.code.as_ref()) {
        h.lend_code = c.code.clone();
        h.lend_waits = c.relay_wait_text().filter(|_| c.relay_preparing()).map(Into::into);
        h.lend_qr = (!c.relay_preparing()).then(|| qr(&mut flow.qr[1], &c.link)).flatten();
        h.lend_note = line([s.lend_error.as_deref(), c.relay_wait_text().or(c.relay_down_text()), None]);
        h.lend_refused = None;
    }
    h.record_refused = match &s.recording {
        None => Some(tr("La Station de cet ordinateur n'enregistre pas les sessions : mettez-la à jour.", "This computer's Station doesn't record sessions: update it.").into()),
        Some(r) => r.blocked().then(|| r.texts.disabled.clone()),
    };
    h
}

fn computer(app: &App, s: &SessionUi) -> Computer {
    if let Some(w) = s.watch().filter(|w| w.menu) {
        // Les libellés de la Station disent la taille après le nom : « Écran 1 — 3840 × 2160 ».
        let size = |l: &str| l.rsplit('—').next().and_then(size_of).unwrap_or((0, 0));
        return Computer { guest_chooses: true, displays: w.screens.iter().map(|x| size(&x.1)).collect(), shown: w.screens.iter().position(|x| x.0 == w.display).unwrap_or(0), ..Computer::default() };
    }
    if s.visitor() { return Computer::default() }
    if !app.multi_sessions() {
        let mut c = Computer::default();
        extra(app, s, &mut c);
        return c;
    }
    let others = app.store.hosts.iter().filter(|h| h.id != s.host).map(|h| {
        let open = app.session_of_host(&h.id).is_some();
        let online = open || !app.live.get(&h.id).is_some_and(|l| l.online == Online::Offline);
        Other { id: h.id.clone(), name: h.name.clone(), online, waking: !online && app.is_waking(&h.id), open, ..Other::default() }
    });
    let mut c = Computer { others: others.collect(), ..Computer::default() };
    extra(app, s, &mut c);
    c
}

/// « Ajouter un écran » : face à une Station qui le permet pendant une session.
fn extra(app: &App, s: &SessionUi, c: &mut Computer) {
    let able = app.live.get(&s.host).map(|l| l.near).unwrap_or_default();
    kybernow_ui::near::fill(&app.near, &s.host, able, s.picture_size.unwrap_or_default(), s.screens, c);
}

fn stats(s: &SessionUi) -> Stats {
    let Some(t) = &s.stats else { return Stats::default() };
    let mut more = Vec::new();
    if s.via_relay() && !same(s.path().label(), tx("session.common.viaTheRelay")) { more.push((tx("session.statistics.connection").to_string(), s.path().label().to_string())) }
    if let Some((how, _)) = t.decoder.split_once(' ') { more.push((tx("session.step.decoding").to_string(), if how == "CPU" { tr("processeur", "processor") } else { tr("matériel", "hardware") }.to_string())) }
    if let Some(l) = &t.lowered { more.push((tx("session.common.resolution").to_string(), l.trim_end_matches('.').to_string())) }
    if let Some(p) = t.measured { more.push((tx("session.statistics.measurements").to_string(), format!("{:.0}{}", p, tr("\u{a0}% des images", "% of frames")))) }
    if let Some(l) = &s.camera_line { more.push((tx("session.common.camera").to_string(), l.clone())) }
    Stats {
        steps: t.stages.map(|v| v.unwrap_or(-1.0)),
        latency: t.history.clone(),
        bitrate: t.bitrate_history.iter().map(|b| b.0).collect(),
        round_trip: s.route.and_then(|r| r.total_ms()).filter(|_| s.via_relay()).or(t.rtt_ms).unwrap_or(0.0),
        sound: t.audio.map(|(b, o)| format!("{} {} ms · {} {} ms", tr("tampon", "buffer"), decimal(b, 0), tr("sortie", "output"), decimal(o, 0))).unwrap_or_default(),
        lost_frames: t.session_lost.0.min(u32::MAX.into()) as u32,
        lost_packets: t.session_lost.1.min(u32::MAX.into()) as u32,
        keyframes: t.session_keys.min(u32::MAX.into()) as u32,
        more,
    }
}

fn console(app: &App, s: &SessionUi) -> Option<Console> {
    let p = s.console.as_ref()?;
    let c = app.store.console(&p.host_id);
    let ps4 = c.is_some_and(|c| c.ps4());
    Some(Console {
        account: c.and_then(|c| c.pairing()).and_then(|k| app.store.ps_account(&k.account)).map(|a| a.label()).unwrap_or_default(),
        model: if ps4 { "PS4" } else { "PS5" }.into(),
        ps4,
        hdr: p.hdr,
        settings: true,
        pad: p.pads,
        captured: s.relative,
        definition: c.map_or(0, |c| at(&DEFINITIONS, &c.settings.resolution)),
        rate: c.is_some_and(|c| c.settings.fps == 30) as usize,
        format: c.map_or(0, |c| at(&FORMATS, &c.settings.codec)),
        rumble: c.map_or(100, |c| c.settings.rumble.min(100) as u32),
        triggers: c.map_or(100, |c| c.settings.triggers.min(100) as u32),
        fps: p.fps.round() as u32,
        bitrate: p.mbps as f64,
        asked: p.target_kbps / 1000,
        repaired: p.recovered.min(u32::MAX as u64) as u32,
    })
}

/// La session inactive à dire ici : la sienne, sinon celle d'une autre fenêtre que personne ne voit.
fn idle<'a>(app: &'a App, s: &'a SessionUi) -> Option<(&'a SessionUi, &'a IdleUi, bool)> {
    if let Some(i) = &s.idle { return Some((s, i, false)) }
    if app.active != Some(s.id) { return None }
    app.sessions.iter().filter(|o| o.id != s.id && live(o)).find_map(|o| o.idle.as_ref().filter(|i| !i.visible).map(|i| (o, i, true)))
}

fn question(app: &App, s: &SessionUi, flow: &mut Flow) -> Option<Modal> {
    flow.still = None;
    if matches!(s.phase, Phase::Reconnecting { .. }) {
        // Le cœur réessaie sans attendre : il n'y a pas d'essai à venir à compter.
        return (flow.lost.get_or_insert_with(Instant::now).elapsed() >= CUT).then_some(Modal::Lost(0));
    }
    flow.lost = None;
    let (o, i, away) = idle(app, s)?;
    flow.still = Some(o.id);
    let secs = i.secs();
    let said = Said {
        title: if away { i.away.clone() } else { i.title.clone() },
        text: i.text.clone(),
        stay: i.stay.clone(),
        left: if secs.is_some() { i.left.clone() } else { String::new() },
        away,
    };
    Some(Modal::Still(Still { minutes: 0, left: secs.unwrap_or(0) as u32, of: i.of.max(1) as u32, said: Some(said) }))
}

/// La place du bouton : gardée en parts de l'image, coin haut gauche ; montrée de 0 à 1 dans la place qu'il a.
fn button(at: Option<[f32; 2]>, size: (f32, f32)) -> (f32, f32) {
    let one = |f: f32, d: f32| ((f * d - PM) / (d - 2.0 * PM - PT).max(1.0)).clamp(0.0, 1.0);
    at.map_or((0.0, 0.0), |[x, y]| (one(x, size.0), one(y, size.1)))
}
fn button_kept((x, y): (f32, f32), size: (f32, f32)) -> [f32; 2] {
    let one = |v: f32, d: f32| (PM + v * (d - 2.0 * PM - PT).max(1.0)) / d.max(1.0);
    [one(x, size.0), one(y, size.1)]
}

/// Tout ce que l'app sait de cette session.
fn build(app: &App, s: &SessionUi, size: (f32, f32), flow: &mut Flow) -> Session {
    let h = app.store.host(&s.host);
    let relay = s.via_relay() || s.console.as_ref().is_some_and(|c| c.relayed);
    let (name, host) = match (&s.guest, &s.borrow) {
        (Some(g), _) => (g.computer.clone(), g.computer.clone()),
        (_, Some(b)) => (b.computer.clone(), b.host.clone()),
        _ => (s.name.clone(), String::new()),
    };
    let left = s.borrow.as_ref().map(|b| b.time_left(now_secs()));
    // « Encore 1 h 20 » : la barre écrit le mot, l'app donne la durée.
    let short = left.as_ref().and_then(|l| l.strip_prefix("Encore ").or_else(|| l.strip_suffix(" left"))).map(str::to_string);
    let lowered = flow.slowing.see(s.stats.as_ref().and_then(|t| t.aim).map(|a| (a.0, a.1)), Instant::now());
    Session {
        name,
        role: match (&s.guest, &s.borrow) {
            (Some(g), _) => Role::Guest(Right::of(g.role.pads(), g.role.kbm())),
            (_, Some(_)) => Role::Friend,
            _ => Role::Host,
        },
        friend: s.borrow.as_ref().map(|b| b.host.clone()).unwrap_or_default(),
        endless: left.is_some() && short.is_none(),
        left: short.or(left).unwrap_or_default(),
        host,
        link: if matches!(s.phase, Phase::Reconnecting { .. }) { Link::Lost } else if lowered { Link::Weak } else { Link::Ok },
        // En direct, le relais n'est plus le chemin ; la session reste hors de chez soi.
        relay: relay && s.path() != crate::app::PathKind::DirectAway,
        away: relay || app.live.get(&s.host).is_some_and(|l| l.online == Online::Away),
        direct: h.is_some_and(|h| h.settings.direct),
        direct_said: s.direct.clone().filter(|_| !s.visitor()),
        console: console(app, s),
        floating: app.floating_button(s),
        button: button(h.map_or(s.own.button, |h| h.settings.menu_button), size),
        pad: !app.pads.is_empty() && h.is_none_or(|h| h.settings.combo),
        image: image(app, s, flow),
        sound: sound(app, s),
        controls: controls(app, s),
        share: if s.visitor() { Share::default() } else { share(app, s, flow) },
        computer: computer(app, s),
        stats: stats(s),
        recording: s.recording.as_ref().filter(|r| r.active).map(|r| r.secs() as u32),
        pinned: s.show_stats,
        full_screen: s.fullscreen || s.multi() || app.layout.console(),
        wall: s.console.as_ref().is_some_and(|c| c.protected),
        question: question(app, s, flow),
        ..Session::default()
    }
}

// MARK: D'accord avec l'app

/// Une phrase de l'app, à moins que l'écran ne vienne de la dire.
pub fn say(ui: &mut Ui, icon: &'static str, text: &str) {
    if let Some(b) = &mut ui.board && !same(b.told_now(), text) { b.say(icon, text.to_string()) }
}

/// Une session a l'image : ses commandes suivent l'app.
pub fn sync(ui: &mut Ui, app: &App, s: &SessionUi, flow: &mut Flow) {
    if flow.of != Some(s.id) {
        *flow = Flow { again: flow.again.take(), of: Some(s.id), notice: s.notice.as_ref().map(|n| n.1), ..Flow::default() };
        ui.board = None;
    }
    if !live(s) || !ui.in_session() {
        if let Some(b) = &mut ui.board { b.close() }
        return;
    }
    let mut n = build(app, s, ui.size, flow);
    if let Some(b) = &ui.board {
        // Une demande à Admin est en route : ce que la personne vient de choisir reste montré jusqu'à la réponse.
        let shown = &b.session;
        if s.share_busy {
            let note = n.share.note.take();
            (n.share.code, n.share.qr, n.share.request, n.share.guests, n.share.speak) = (shown.share.code.clone(), shown.share.qr.clone(), shown.share.request.clone(), shown.share.guests.clone(), shown.share.speak);
            n.share.note = note;
        }
        if s.lend_busy { (n.share.lend_code, n.share.lend_qr) = (shown.share.lend_code.clone(), shown.share.lend_qr.clone()) }
        if s.recording_busy { n.recording = shown.recording }
    }
    if ui.board.is_none() || flow.fresh || flow.given.as_ref() != Some(&n) {
        flow.fresh = false;
        flow.given = Some(n.clone());
        ui.set_session(n);
        if let Some(b) = &mut ui.board { b.outside = true }
    }
    lending(ui, app, s, flow);
    told(ui, app, s, flow);
}

/// Ce qui vient d'arriver et se dit une fois.
fn told(ui: &mut Ui, app: &App, s: &SessionUi, flow: &mut Flow) {
    let now = ui.now();
    if let Some((t, w)) = s.notice.as_ref().filter(|n| flow.notice != Some(n.1)) {
        flow.notice = Some(*w);
        // Une demande a déjà son avis, avec ses réponses ; la fin d'un prêt aussi.
        let requests = s.share.iter().flat_map(|v| v.requests()).any(|(_, g)| same(&g.request_notice(), t));
        let loans = s.lend.iter().any(|v| v.requests.iter().any(|r| same(&r.line(), t)) || v.slot_notice().is_some_and(|x| same(&x, t))) || s.borrow.as_ref().is_some_and(|b| b.notice.is_some());
        if !requests && !loans { say(ui, "", t) }
    }
    if let Some((_, w)) = s.reminder.as_ref().filter(|r| flow.reminder != Some(r.1)) {
        flow.reminder = Some(*w);
        flow.arrives = Some(now + 1000.0);
    }
    if flow.arrives.is_some_and(|t| t <= now) && ui.board.as_ref().is_some_and(|b| b.view.toast.is_none()) {
        // Un autre avis se lit : celui-ci attend son tour. Jamais les deux.
        flow.arrives = None;
        if let Some(b) = ui.board.as_mut() { b.arrival(s.reminder.as_ref().filter(|_| !s.first_steps).map(|r| r.0.text.clone())) }
    }
    let Some(b) = &mut ui.board else { return };
    let reply = |text: &str, value: &str| Reply { text: text.into(), act: "app", value: value.into(), main: true };
    let toast = |icon, title: &str, text: &str, tone, replies| Toast { icon, title: title.into(), text: text.into(), combo: None, replies, tone, place: "", motion: Default::default(), swap: None };
    if s.pw_banner.is_some() && s.pw_banner != flow.pyrowave && let Some(title) = s.pw_banner_title() {
        b.toast(toast("stats", title, crate::pyrowave::banner_text(), Tone::Warning, vec![reply(crate::pyrowave::switch_to_hevc(), "hevc")]), BANNER);
    } else if s.auto_banner.is_some() && s.auto_banner != flow.network {
        b.toast(toast("auto", crate::autotest::other_network(), crate::autotest::other_network_text(), Tone::Plain, vec![reply(crate::autotest::again(), "test")]), BANNER);
    }
    (flow.pyrowave, flow.network) = (s.pw_banner, s.auto_banner);
    b.near_notice(kybernow_ui::near::notice(&app.near, &s.host).filter(|_| !s.visitor()), &mut flow.near);
    fit(b, s, flow);
    let Some(c) = &s.console else { return };
    // Le clavier de la console est ouvert : ce que l'on tape se lit en bas, jusqu'à ce qu'il se ferme.
    if c.keyboard != flow.typing {
        flow.typing = c.keyboard.clone();
        match &c.keyboard {
            Some(t) => {
                b.toast(Toast { place: "pied", ..toast("clavier", t, tx("session.playstation.typeYourTextReturnTo"), Tone::Plain, Vec::new()) }, 1.0);
                b.stay();
            }
            None => b.quiet(),
        }
    }
    if c.captured_at != flow.captured {
        flow.captured = c.captured_at;
        if c.captured_at.is_some() { say(ui, "souris", tx("session.playstation.ctrlAltShiftMTo")) }
    }
    let _ = app;
}

/// L'écran et la fenêtre : une proposition, une question ou un échec se dit une fois. Effacée sans réponse, sa commande
/// reste dans le panneau Image.
fn fit(b: &mut Board, s: &SessionUi, flow: &mut Flow) {
    let Some(f) = &s.follow else {
        if flow.fit.take().is_some() && b.fitting() { b.quiet() }
        return;
    };
    let toast = b.view.toast.as_ref().filter(|t| !t.motion.closing);
    // Un avis qui attend déjà une réponse la garde ; l'ancienne proposition, elle, laisse la place.
    if flow.fit == Some(f.at) || !b.fitting() && toast.is_some_and(|t| !t.replies.is_empty()) { return }
    flow.fit = Some(f.at);
    match f.kind {
        Fit::Failed => b.toast(Toast { icon: "image", title: String::new(), text: f.text.clone(), combo: None, replies: Vec::new(), tone: Tone::Warning, place: "", motion: Default::default(), swap: None }, 6000.0),
        // Le panneau Image, ouvert, a déjà la commande.
        Fit::Offer if b.view.pan == Some(Pan::Image) => {}
        _ => b.fit(&f.title, &f.text, &f.buttons),
    }
}

/// Un prêt se dit par-dessus la session : une demande ou un créneau à l'hôte, la reprise à l'ami.
fn lending(ui: &mut Ui, app: &App, s: &SessionUi, flow: &mut Flow) {
    let now = now_secs();
    let ends = |ui: &Ui, left: u64| Some(ui.now() + left as f64 * 1000.0);
    if let Some(b) = &s.borrow {
        let Some(at) = b.notice else { return };
        let said = s.notice.as_ref().map(|n| n.0.clone());
        let left = at.saturating_sub(now);
        if ui.loan_view() != Some(View::Playing) {
            let ends = ends(ui, left);
            ui.show_loan(View::Playing, Loan { host: b.host.clone(), computer: b.computer.clone(), notice: true, told: said, ends, ..Loan::default() });
        }
        return;
    }
    // La carte reste jusqu'à la réponse de la Station ; pas partie, elle dit pourquoi et se refait.
    if !s.lend_busy && let Some(id) = flow.sent.take() {
        match &s.lend_error {
            Some(e) => flow.unsent = Some((id, e.clone())),
            None => {
                // À un créneau, une seule réponse part d'ici : « Pas cette fois ».
                if let Some(r) = flow.asked.take_if(|r| r.slot && r.id == id) && let Some(h) = app.store.host(&s.host) {
                    flow.cancelled = Some(ui.now() + 6000.0);
                    ui.show_loan(View::NoticeCancelled, Loan { friend: r.name, ..crate::crystal_lend::of_host(app, h) });
                }
                flow.answered.push(id);
            }
        }
    }
    let request = s.lend.as_ref().filter(|v| !v.lent() && !s.visitor()).and_then(|v| v.requests.iter().find(|r| !flow.answered.contains(&r.id)).map(|r| (v, r)));
    let Some((v, r)) = request else {
        flow.asked = None;
        if flow.cancelled.is_some_and(|at| ui.now() < at) { return }
        flow.cancelled = None;
        if ui.loan_view().is_some_and(|v| v.host() && v.over_video()) { ui.leave_loan() }
        return;
    };
    if flow.asked.as_ref().is_some_and(|a| a.id == r.id) {
        if let Some(l) = ui.loan_mut() {
            l.busy = s.lend_busy;
            l.said = flow.unsent.as_ref().filter(|u| u.0 == r.id).map(|u| u.1.clone()).unwrap_or_default();
        }
        return;
    }
    let Some(h) = app.store.host(&s.host) else { return };
    let slot = v.notice.filter(|n| n.0 == LendNoticeKind::SlotStart).map(|n| n.1.saturating_sub(now));
    let ends = ends(ui, slot.unwrap_or(REQUEST));
    let l = Loan { request: r.id.clone(), friend: r.name.clone(), from: r.meta(), told: (!r.slot).then(|| crate::crystal_lend::steam_line(&r.name, r.steam)), ends, ..crate::crystal_lend::of_host(app, h) };
    (flow.asked, flow.cancelled) = (Some(r.clone()), None);
    ui.show_loan(if r.slot { View::NoticeSlot } else { View::NoticeRequest }, l);
}

/// L'app apprend ce que l'écran tient, et ce qu'elle doit faire maintenant : un débit qui ne bouge plus, un avis affiché.
pub fn put(ui: &mut Ui, app: &mut App, session: Option<SessionId>, flow: &mut Flow) -> Vec<Action> {
    if flow.again.as_ref().is_some_and(|h| !app.sessions.iter().any(|s| s.host == *h)) {
        ui.orders.extend(flow.again.take().map(|machine| Order::Connect { machine, title: None }));
    }
    let Some(id) = session else {
        *flow = Flow::default();
        return Vec::new();
    };
    let Some(s) = app.session_by_mut(id) else { return Vec::new() };
    for a in std::mem::take(&mut s.asks) {
        match a {
            Ask::Menu => ui.toggle_menu(),
            Ask::Key(k) => if let Some(b) = &mut ui.board { b.shortcut(k); }
        }
    }
    let here = ui.in_session() && ui.board.is_some() && live(s);
    let looks = here && ui.board.as_ref().is_some_and(|b| b.view.open && b.view.sub.is_some());
    let held = here && ui.holds_input();
    let mut acts = Vec::new();
    if std::mem::replace(&mut flow.looks, looks) != looks { acts.push(Action::NearLook(looks)) }
    // Ce qui est tenu se relâche chez l'ordinateur, une fois, à l'ouverture.
    if held && !s.held { acts.push(Action::ReleaseAll(id)) }
    (s.crystal, s.held) = (here, held);
    let host = s.host.clone();
    if let Some((v, _)) = flow.bitrate.filter(|b| b.1 <= ui.now()) {
        flow.bitrate = None;
        if let Some(h) = app.store.host_mut(&host) { h.settings.mbps = v }
        acts.extend(relaunch(app, id));
    }
    // L'avis est à l'écran depuis l'image d'avant : le cœur peut compter.
    let shown = here && ui.board.as_ref().and_then(|b| b.view.modal.as_ref()).is_some_and(|(m, mv)| matches!(m, Modal::Still(_)) && !mv.closing && mv.since < ui.now());
    if shown && let Some(o) = flow.still && let Some(i) = app.session_by_mut(o).and_then(|s| s.idle.as_mut()).filter(|i| !i.warned) {
        i.warned = true;
        acts.push(Action::IdleWarned(o, i.id));
    }
    acts
}

/// Une session inactive que personne n'a sous les yeux, quand l'app elle-même est derrière ou réduite : le système le dit.
pub fn idle_behind(app: &mut App) -> Vec<Action> {
    let l = app.sessions.iter_mut().filter(|s| live(s));
    l.filter_map(|s| {
        let i = s.idle.as_mut().filter(|i| !i.visible && !i.warned)?;
        i.warned = true;
        Some(Action::Notify { session: s.id, idle: i.id, title: i.away.clone(), text: i.text.clone() })
    })
    .collect()
}

// MARK: Ce que la personne demande

/// Les réglages de l'ordinateur viennent de changer : l'image les prend.
fn relaunch(app: &App, id: SessionId) -> Vec<Action> {
    app.session_by(id).map(|s| vec![Action::SetProfile(id, s.profile), Action::Save]).unwrap_or_default()
}

/// Les touches envoyées, d'après leur nom à l'écran.
fn keys(k: &str) -> &'static [u16] {
    let pc = ["cad", "win", "tab", "imp", "d", "l", "f4", "esc", "gest", "f11"].iter().position(|x| *x == k);
    let mac = ["m1", "m2", "m3", "m4", "m5"].iter().position(|x| *x == k);
    pc.and_then(|i| crate::app::SHORTCUTS.get(i)).or_else(|| mac.and_then(|i| crate::app::MAC_SHORTCUTS.get(i))).map_or(&[], |s| s.keys)
}

/// Une réponse à un avis du prêt posé sur la session.
fn loan(ui: &mut Ui, app: &mut App, id: SessionId, a: &LoanAsk, flow: &mut Flow) -> Option<Vec<Action>> {
    let accept = match a { LoanAsk::Accept => Some(true), LoanAsk::Decline | LoanAsk::NotThisTime => Some(false), LoanAsk::SlotSeen | LoanAsk::Close => None, _ => return None };
    if accept.is_none() && flow.cancelled.take().is_some() { return Some(Vec::new()) }
    let r = flow.asked.clone()?;
    let Some(yes) = accept else {
        flow.asked = None;
        ui.leave_loan();
        flow.answered.push(r.id);
        return Some(Vec::new());
    };
    let acts = app.lend_op(id, LendOp::Answer(r.id.clone(), yes, r.steam));
    if !acts.is_empty() { (flow.sent, flow.unsent) = (Some(r.id), None) }
    Some(acts)
}

/// Ce que l'écran demande pour la session ; `None` : ce n'est pas pour elle.
pub fn obey(ui: &mut Ui, app: &mut App, session: Option<SessionId>, o: &Order, flow: &mut Flow) -> Option<Vec<Action>> {
    let c = match o {
        Order::Session(c) => c.clone(),
        Order::Lend(a) if ui.in_session() => return loan(ui, app, session?, a, flow),
        _ => return None,
    };
    let id = session?;
    flow.fresh = true;
    let mut acts = command(ui, app, id, c, flow);
    // Un geste sur la barre ne passe pas par l'ordinateur : il compte quand même comme une présence.
    if app.session_by(id).is_some_and(|s| s.console.is_none()) { acts.push(Action::Stay(id)) }
    Some(acts)
}

fn command(ui: &mut Ui, app: &mut App, id: SessionId, c: Command, flow: &mut Flow) -> Vec<Action> {
    use Command as C;
    let Some(s) = app.session_by(id) else { return Vec::new() };
    let (host, visitor, console) = (s.host.clone(), s.visitor(), s.console.as_ref().map(|c| c.host_id.clone()));
    // Un réglage de cet ordinateur ; quelqu'un d'autre n'en a pas.
    macro_rules! set {
        (|$h:ident| $e:expr) => {
            match app.store.host_mut(&host).filter(|_| !visitor) { Some(x) => { let $h = &mut x.settings; $e; true } None => false }
        };
    }
    macro_rules! session {
        (|$s:ident| $e:expr) => { if let Some($s) = app.session_by_mut(id) { $e } };
    }
    match c {
        C::Leave { give_back: true } => vec![Action::GiveBack(id)],
        C::Leave { .. } | C::Home => vec![Action::Disconnect(id)],
        // Reprendre du début : la demande attend que la session d'avant ait fini.
        C::Retry | C::TakeOver => {
            if visitor { return Vec::new() }
            flow.again = Some(host);
            vec![Action::Disconnect(id)]
        }
        C::Stay => {
            let id = flow.still.take().unwrap_or(id);
            session_of(app, id, |s| s.idle = None);
            vec![Action::Stay(id)]
        }

        // Image
        C::Profile(p) => {
            let p = Profile::ALL.iter().copied().find(|x| crate::crystal::profile_index(*x) == Some(p)).unwrap_or(Profile::Jeu);
            if visitor || p == Profile::Auto && app.session_auto_pending() { return Vec::new() }
            flow.bitrate = None;
            session!(|s| (s.profile, s.light, s.pw_hevc) = (p, false, false));
            app.set_profile(&host, p);
            relaunch(app, id)
        }
        C::BackToProfile => {
            flow.bitrate = None;
            session!(|s| s.pw_hevc = false);
            set!(|h| h.pick_profile(h.profile));
            relaunch(app, id)
        }
        C::Format(f) => {
            session!(|s| s.pw_hevc = false);
            let was = set!(|h| {
                let before = std::mem::replace(&mut h.codec, f.map_or("auto", Codec::id).to_string());
                if before == "pyrowave" && h.codec != "pyrowave" && h.mbps > 0 { h.mbps = kybernow_rules::limits::mbps_after_pyrowave(h.mbps) }
                h.mbps = crate::app::snap_mbps(h.mbps, h.codec == "pyrowave");
            });
            if was { relaunch(app, id) } else { Vec::new() }
        }
        C::Colours(v) => {
            let before = app.session_by(id).and_then(|s| s.hdr);
            let on = v == 2;
            if on && let Some(r) = before.map_or(Some(tr("Cet écran n'est pas en HDR.", "This display isn't in HDR.")), |u| u.reason.map(|r| r.text())) {
                say(ui, "", r);
                return Vec::new();
            }
            let mut acts = Vec::new();
            if let Some(u) = before && u.on != on {
                session!(|s| s.hdr = Some(HdrUi { on, reason: u.reason }));
                if !set!(|h| h.hdr = on) && let Some(b) = app.store.borrowed.iter_mut().find(|b| b.id == host) { b.hdr_off = !on }
                acts.push(Action::SetHdr(id, on));
            }
            if set!(|h| h.yuv444 = v == 1) { acts.extend(relaunch(app, id)) } else { acts.push(Action::Save) }
            acts
        }
        C::Bitrate(0) => {
            flow.bitrate = None;
            if set!(|h| h.mbps = 0) { relaunch(app, id) } else { Vec::new() }
        }
        C::Bitrate(v) => {
            if !visitor { flow.bitrate = Some((v, ui.now() + SETTLES)) }
            Vec::new()
        }
        C::Adaptive(v) => if set!(|h| h.adaptive = v) { relaunch(app, id) } else { Vec::new() },
        // L'image en place change de dessin, elle ne repart pas (`device::follow_upscale`).
        C::Upscale(v) => {
            if !set!(|h| h.upscale = Some(v)) { return Vec::new() }
            session!(|s| (s.upscale_again, s.upscale_cut) = (v, false));
            if v {
                let profile = app.store.host(&host).map(|h| h.settings.profile.id()).unwrap_or_default();
                app.cuts.forgive(profile);
                app.keep_cuts();
            }
            vec![Action::Save]
        }
        C::Sharpness(v) => if set!(|h| h.sharpness = v.min(100) as u8) { vec![Action::Save] } else { Vec::new() },
        C::Definition(_) | C::CustomSize(_) | C::Rate(_) => {
            let screen = app.machine.display.1;
            let picks = app.store.host(&host).map(|h| picks(app, h).0).unwrap_or_default();
            let window = app.session_by(id).is_some_and(|s| s.can_follow);
            let done = set!(|h| match c {
                C::Definition(3) if window => { h.follow(); flow.custom = false }
                C::Definition(0 | 3) => { h.set_size(0, 0); flow.custom = false }
                // « Au plus 4K » : un écran plus petit garde sa définition.
                C::Definition(1) => { h.set_size(0, if screen > 2160 { 2160 } else { 0 }); flow.custom = false }
                C::Definition(_) => {
                    flow.custom = true;
                    if h.resolution == 0 { h.set_size(0, 1080) }
                }
                C::CustomSize(n) => {
                    let (w, x) = picks[(n + 1).min(picks.len() - 1)];
                    h.set_size(w, x);
                    flow.custom = true;
                }
                C::Rate(n) => h.fps = [0, 60, 30][n.min(2)],
                _ => {}
            });
            if !done { return Vec::new() }
            session!(|s| s.light = false);
            if !matches!(c, C::Rate(_)) { session!(|s| (s.follows, s.follow) = (window && matches!(c, C::Definition(3)), None)) }
            // Une définition choisie ne prend qu'un écran : le plan se refait avec l'image.
            vec![Action::Displays(id), Action::Light(id, false), Action::Save]
        }
        // « Garder » vaut pour cette taille ; un avis qui s'efface seul n'est pas une réponse, et ne passe pas par ici.
        C::MatchWindow(yes) => match app.session_by_mut(id).filter(|s| s.follows) {
            Some(s) => {
                s.follow = None;
                vec![Action::FitWindow(id, yes)]
            }
            None => Vec::new(),
        },
        C::Displays(n) => if set!(|h| h.displays = DISPLAYS[n.min(2)].into()) { vec![Action::Displays(id), Action::Save] } else { Vec::new() },
        C::Quality(n) => app.quality_pick(QUALITIES[n.min(4)]),
        C::Lighten if visitor => app.quality_pick(ShareQuality::P1080_60),
        C::Lighten => {
            session!(|s| s.light = true);
            vec![Action::Light(id, true)]
        }
        C::Whole => {
            session!(|s| s.light = false);
            vec![Action::Light(id, false)]
        }

        // Son
        C::Channels(n) => {
            let done = set!(|h| h.audio = AUDIO[n.min(4)].into());
            // Les voies se demandent au début d'une session.
            if done { say(ui, "son", tx("settings.prochaine")); vec![Action::Save] } else { Vec::new() }
        }
        C::Mute(on) => {
            session!(|s| s.muted = on);
            vec![Action::Mute(id, on)]
        }
        C::KeepSound(on) => {
            session!(|s| s.keep_sound = on);
            vec![Action::KeepSound(id, on)]
        }
        C::Mic(on) => if app.session_by(id).and_then(|s| s.mic.as_ref()).is_some_and(|m| m.on != on) { app.toggle_mic(id, true) } else { Vec::new() },
        C::Camera(on) => match app.session_by_mut(id) {
            Some(s) if (s.camera != CameraState::Off) != on => s.toggle_camera(),
            _ => Vec::new(),
        },
        C::CameraSource(n) => app.activate(Target::BarCameraPick(n)),

        // Commandes
        C::Keys(k) => vec![Action::Shortcut(id, keys(k).to_vec())],
        C::Mouse(n) => app.pick_mouse(n),
        C::Pen(n) => app.pick_pen(n),
        C::Immersive(n) => {
            let v = IMMERSIVE[n.min(2)];
            if !set!(|h| h.immersive = v.into()) { session!(|s| s.own.immersive = Some(v.into())) }
            vec![Action::Save]
        }
        C::FloatingMenu(on) => {
            let v = MENU[on as usize];
            if !set!(|h| h.menu = v.into()) { session!(|s| s.own.menu = Some(v.into())) }
            vec![Action::Save]
        }
        C::ButtonAt(x, y) => {
            let at = Some(button_kept((x, y), ui.size));
            if !set!(|h| h.menu_button = at) { session!(|s| s.own.button = at) }
            vec![Action::Save]
        }
        C::Clipboard(on) => if set!(|h| h.clipboard = on) { vec![Action::Clipboard(id, on), Action::Save] } else { Vec::new() },
        C::Direct(on) => if set!(|h| h.direct = on) { vec![Action::Direct(host, on), Action::Save] } else { Vec::new() },
        C::CtrlCommand(on) => if set!(|h| h.ctrl_command = Some(on)) { vec![Action::ControlAsCommand(host, on), Action::Save] } else { Vec::new() },
        // Le choix vaut pour l'ordinateur : toutes ses manettes, gardé sauf pour un invité ou un ami.
        C::PadSeen { seen, .. } => {
            let k = kybernow_ui::pad_view::of(seen);
            set!(|h| h.see_pads(k));
            session!(|s| s.pads_seen = k);
            vec![Action::Save]
        }
        C::Rumble(on) => {
            session!(|s| s.no_rumble = !on);
            #[cfg(feature = "device")]
            kybernow_core::playstation::dualsense::hd_haptics().set_still(!on);
            Vec::new()
        }
        C::PadMouse(on) => {
            session!(|s| s.pad_mouse = on);
            vec![Action::PadMouse(id, on)]
        }
        C::TypeText => vec![Action::OpenKeyboard(Some(id))],

        // Partager, prêter, enregistrer
        C::ShareCode => share_code(app, id),
        C::CopyShare => app.session_by(id).and_then(|s| s.share.as_ref()).filter(|v| !v.relay_preparing()).map(|v| vec![Action::CopyText(v.web.clone())]).unwrap_or_default(),
        C::StopShare => app.share_op(id, ShareOp::Close),
        C::Admit(yes) => {
            let i = app.session_by(id).and_then(|s| s.share.as_ref()).and_then(|v| v.requests().first().map(|r| r.0));
            let acts = i.map(|i| app.share_answer(i, yes)).unwrap_or_default();
            if yes && acts.is_empty() && i.is_some() { say(ui, "partage", tr("Quatre invités au plus.", "Four guests at most.")) }
            acts
        }
        C::Right { guest, pad, keyboard } => match accepted(app, id, guest) {
            Some(g) => app.share_op(id, ShareOp::Role(g, ShareRole::of(pad, keyboard))),
            None => Vec::new(),
        },
        C::Remove(n) => match accepted(app, id, n) {
            Some(g) => app.share_op(id, ShareOp::Kick(g)),
            None => Vec::new(),
        },
        C::Speak(on) => app.share_op(id, ShareOp::Speak(on)),
        C::LendCode { duration, own_steam } => {
            app.store.app.lend_warned = true;
            let mut acts = app.lend_op(id, LendOp::Code(LEND_DURATIONS[duration.min(LEND_DURATIONS.len() - 1)], if own_steam { LendSteam::Host } else { LendSteam::Friend }));
            acts.push(Action::Save);
            acts
        }
        C::CopyLend => app.session_by(id).and_then(|s| s.lend.as_ref()?.code.as_ref()).filter(|c| !c.relay_preparing()).map(|c| vec![Action::CopyText(c.web.clone())]).unwrap_or_default(),
        C::CancelLend => app.lend_op(id, LendOp::CancelCode),
        C::Record(on) => if app.session_by(id).and_then(|s| s.recording.as_ref()).is_some_and(|r| r.active != on) { app.recording_toggle(true) } else { Vec::new() },

        // Ordinateur
        C::Display(n) => match app.session_by(id).and_then(|s| s.watch()?.screens.get(n).map(|x| x.0)) {
            Some(d) => app.screen_pick(d),
            None => Vec::new(),
        },
        C::OpenComputer(h) | C::WakeComputer(h) => app.open_computer(&h),
        C::Settings => {
            leave_board(ui);
            if console.is_some() { return app.activate(Target::BarPsSettings) }
            app.store.selected = Some(host);
            app.open_settings(false, Screen::Session);
            Vec::new()
        }
        C::OpenPads => {
            leave_board(ui);
            app.back_to = Screen::Session;
            app.go(Screen::Gamepads);
            Vec::new()
        }
        C::Pin(on) => {
            session!(|s| s.show_stats = on);
            Vec::new()
        }
        C::FullScreen => vec![Action::ToggleFullscreen(Some(id))],
        C::Answer(a) if a == "hevc" => app.pyrowave_to_hevc(),
        C::Answer(a) if a.starts_with("ecran") => {
            let l = app.near.answer_notice(&host, &a);
            app.near_do(l)
        }
        C::Answer(_) => app.activate(Target::AutoBannerRetest),

        // Un autre appareil devient un écran de cet ordinateur
        C::AddDisplay(d) if !visitor => {
            let left = app.near.left;
            let l = app.near.ask(&host, &d, !left);
            app.near_do(l)
        }
        // La session continue sur un autre appareil
        C::Continue { device, .. } if !visitor => {
            let l = app.near.send(&host, &device);
            app.near_do(l)
        }
        C::CancelContinue => {
            let l = app.near.stop_going(&host);
            app.near_do(l)
        }
        C::CancelDisplay | C::RemoveDisplay => {
            let l = app.near.stop(&host);
            app.near_do(l)
        }
        C::DisplayLeft(left) => {
            app.near.left = left;
            Vec::new()
        }

        // Partie sur une console
        C::ConsoleRest => app.activate(Target::BarPsRest),
        C::CaptureMouse(on) => if app.session_by(id).is_some_and(|s| s.relative != on) { vec![Action::ToggleMouse(id)] } else { Vec::new() },
        C::ConsoleKeys => {
            leave_board(ui);
            let acts = app.activate(Target::BarPsSettings);
            if let Some(i) = app.sections().iter().position(|s| *s == Section::Controls) { app.section = i }
            acts
        }
        C::ConsoleDefinition(_) | C::ConsoleRate(_) | C::ConsoleFormat(_) | C::ConsoleRumble(_) | C::ConsoleTriggers(_) => {
            let Some(k) = console.and_then(|k| app.store.console_mut(&k)) else { return Vec::new() };
            let ps4 = k.ps4();
            let t = &mut k.settings;
            match c {
                C::ConsoleDefinition(n) => t.resolution = DEFINITIONS[n.min(4)].into(),
                C::ConsoleRate(n) => t.fps = if n == 1 { 30 } else { 60 },
                C::ConsoleFormat(n) if !ps4 => t.codec = FORMATS[n.min(2)].into(),
                C::ConsoleRumble(v) => t.rumble = v.min(100) as u8,
                C::ConsoleTriggers(v) => t.triggers = v.min(100) as u8,
                _ => {}
            }
            let host_id = k.host_id.clone();
            vec![Action::Save, Action::Ps(crate::ps::PsAction::Changed { host_id })]
        }
        // Leur moteur n'est pas encore là : rien ne les propose (`vues::dispo`).
        C::RemoteMouse(_) | C::AddDisplay(_) | C::Continue { .. } | C::BringBack => Vec::new(),
    }
}

fn session_of(app: &mut App, id: SessionId, f: impl FnOnce(&mut SessionUi)) {
    if let Some(s) = app.session_by_mut(id) { f(s) }
}

/// Un écran de l'app s'ouvre à la place de la session.
fn leave_board(ui: &mut Ui) {
    if let Some(b) = &mut ui.board { b.close() }
}

/// L'invité accepté de ce rang.
fn accepted(app: &App, id: SessionId, n: usize) -> Option<String> {
    app.session_by(id)?.share.as_ref()?.accepted().get(n).map(|(_, g)| g.id.clone())
}

/// « Créer un code », ou un nouveau. Tant qu'Admin n'a pas dit ce que l'ordinateur permet, la demande attend sa réponse.
fn share_code(app: &mut App, id: SessionId) -> Vec<Action> {
    let Some(s) = app.session_by(id) else { return Vec::new() };
    if s.share.is_some() { return app.share_op(id, ShareOp::NewCode) }
    if s.visitor() || s.share_busy { return Vec::new() }
    let known = app.share_avail(s);
    if known.is_some_and(|a| a != ShareAvail::Available) { return Vec::new() }
    let Some(s) = app.session_by_mut(id) else { return Vec::new() };
    (s.share_busy, s.share_error, s.share_wait) = (true, None, known.is_none());
    vec![if known.is_some() { Action::Share(id, ShareOp::Open) } else { Action::Poll }]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{GuestUi, IdleEndUi, Layout, LendHostView, PadInfo, ShareGuest, ShareView, WatchUi};
    use crate::crystal::tests::Test;
    use kybernow_ui::appli::{Event, Key, Mode};
    use kybernow_ui::lend::{BorrowSessionUi, BorrowSource, LendCodeUi};
    use kybernow_ui::vues::session::Tab;

    /// Finie d'ailleurs : rien ne change avant de savoir si l'ordinateur est prêté, et un appui parti dans le jeu ne demande rien,
    /// ni pendant l'attente, ni quand la page ou l'accueil arrive.
    #[test]
    fn la_page_d_une_fin_venue_d_ailleurs_attend_la_station() {
        for layout in [Layout::Desktop, Layout::Handheld, Layout::Tv] {
            for lent in [None, Some(false), Some(true)] {
                let (mut t, id) = playing(layout);
                let s = t.app.session_by_mut(id).unwrap();
                (s.elsewhere, s.phase, s.lend_wait) = (true, Phase::Ended { error: Some("ailleurs".into()) }, Some(Instant::now() + std::time::Duration::from_millis(600)));
                let press = |t: &mut Test| {
                    let mut acts = Vec::new();
                    for key in [Key::Enter, Key::Escape, Key::Enter] {
                        t.c.ui.event(Event::Key { key, ctrl: false, shift: false, repeat: false }, &mut t.win, t.now);
                        t.c.ui.event(Event::KeyUp(key), &mut t.win, t.now);
                        acts.extend(t.run(32.0));
                    }
                    acts
                };
                let mut acts = t.run(100.0);
                acts.extend(press(&mut t));
                assert!(!t.has("[data-a=relier]") && t.c.ui.mode == Mode::Session, "{layout:?} : ni page, ni accueil : {}", t.text());
                match lent {
                    None => std::thread::sleep(std::time::Duration::from_millis(650)),
                    Some(false) => t.app.session_by_mut(id).unwrap().lend_wait = None,
                    // Prêté : la session se ferme, et l'accueil le dit.
                    Some(true) => { t.app.close_session(id); }
                }
                acts.extend(t.run(50.0));
                acts.extend(press(&mut t));
                assert!(acts.is_empty(), "{layout:?}, prêté {lent:?} : {acts:?}");
                t.run(900.0);
                assert_eq!(t.has("[data-a=relier]"), lent != Some(true), "{layout:?} : {}", t.text());
            }
        }
    }

    /// Une session dont l'image est là, le bloc parti.
    fn playing(layout: Layout) -> (Test, SessionId) {
        let mut t = Test::new(layout);
        let id = t.open();
        t.run(300.0);
        image(&mut t, id);
        (t, id)
    }
    fn image(t: &mut Test, id: SessionId) {
        let s = t.app.session_by_mut(id).unwrap();
        s.phase = Phase::Streaming;
        s.opened_at = Some(Instant::now());
        t.run(2500.0);
        assert!(t.c.gone(), "la vidéo a l'écran");
    }
    fn s(t: &mut Test, id: SessionId) -> &mut SessionUi {
        t.app.session_by_mut(id).unwrap()
    }
    fn send(t: &mut Test, c: Command) -> Vec<Action> {
        t.c.ui.orders.push(Order::Session(c));
        let mut acts = t.run(32.0);
        acts.retain(|a| !matches!(a, Action::Stay(_)));
        acts
    }
    fn settings(t: &Test) -> &crate::model::HostSettings {
        &t.app.store.hosts[0].settings
    }
    fn key(t: &mut Test, k: Key) -> Vec<Action> {
        t.c.ui.event(Event::Key { key: k, ctrl: false, shift: false, repeat: false }, &mut t.win, t.now);
        t.run(32.0)
    }
    fn menu(t: &mut Test, id: SessionId) -> Vec<Action> {
        t.app.ask(id, Ask::Menu);
        t.run(400.0)
    }
    fn board(t: &Test) -> &kybernow_ui::appli::session::Board {
        t.c.ui.board.as_ref().unwrap()
    }
    fn guest(role: ShareRole) -> GuestUi {
        GuestUi { computer: "Atelier".into(), role, quality: ShareQuality::Auto, image: None, watch: None }
    }

    /// Tout fermé : aucun élément, aucune minuterie, rien de redonné à l'écran, et les entrées vont à l'ordinateur.
    #[test]
    fn tout_ferme_rien_n_est_pose_ni_attendu() {
        for layout in [Layout::Desktop, Layout::Handheld, Layout::Tv] {
            let (mut t, id) = playing(layout);
            t.run(9000.0);
            let ui = &t.c.ui;
            assert!(!ui.shown() && !ui.holds_input(), "{layout:?}");
            assert!(ui.next().is_infinite(), "aucune image n'est attendue : {}", ui.next());
            assert_eq!(t.text().trim(), "");
            assert!(!t.has(".ks-barre") && !t.has(".ks-avis") && !t.has("button"));
            let given = t.c.live.given.clone();
            assert!(t.run(500.0).is_empty(), "rien n'est demandé non plus");
            assert!(given == t.c.live.given && !t.c.live.fresh && !s(&mut t, id).held && !s(&mut t, id).ui_owns_input());
            // Une mesure arrive : l'état change, l'écran reste vide.
            s(&mut t, id).stats = Some(crate::app::Stats { fps: 60.0, mbps: 42.0, history: vec![9.0], ..Default::default() });
            t.run(50.0);
            assert!(t.c.live.given != given && !t.c.ui.shown());
        }
    }

    /// La combinaison de la manette ouvre, puis referme ; ce qui est tenu se relâche une fois chez l'ordinateur.
    #[test]
    fn la_combinaison_ouvre_et_ferme_le_menu() {
        for layout in [Layout::Desktop, Layout::Handheld, Layout::Tv] {
            let (mut t, id) = playing(layout);
            let acts = menu(&mut t, id);
            assert!(t.has(".ks-barre") && matches!(&acts[..], [Action::ReleaseAll(i)] if *i == id), "{acts:?}");
            assert!(s(&mut t, id).held && s(&mut t, id).ui_owns_input());
            // Menu ouvert, les touches lui arrivent : tenues ensemble, elles le ferment.
            for i in 0..4 { t.c.ui.board.as_mut().unwrap().combo(i, true) }
            t.run(800.0);
            assert!(!t.c.ui.holds_input() && !t.c.ui.shown() && !s(&mut t, id).held);
            for i in 0..4 { t.c.ui.board.as_mut().unwrap().combo(i, false) }
            // Fermé, c'est l'app qui les reconnaît : ici, elles ne font rien d'elles-mêmes.
            for i in 0..4 { t.c.ui.board.as_mut().unwrap().combo(i, true) }
            t.run(600.0);
            assert!(!t.c.ui.holds_input());
        }
    }

    #[test]
    fn les_commandes_d_image() {
        let (mut t, id) = playing(Layout::Desktop);
        t.app.machine.hw_hevc = true;
        let acts = send(&mut t, Command::Profile(2));
        assert!(matches!(&acts[..], [Action::SetProfile(i, Profile::Max), Action::Save] if *i == id), "{acts:?}");
        assert_eq!((settings(&t).profile, board(&t).session.image.profile), (Profile::Max, 2));
        // Auto sans test : le profil reste, le test attend la fin de la session.
        assert!(send(&mut t, Command::Profile(3)).is_empty());
        assert_eq!((settings(&t).profile, t.app.autotest_pending.as_deref(), board(&t).session.image.profile), (Profile::Max, Some("a"), 2));
        send(&mut t, Command::Format(Some(Codec::H264)));
        assert_eq!((settings(&t).codec.as_str(), board(&t).session.image.changed), ("h264", 1));
        send(&mut t, Command::Format(None));
        assert_eq!(settings(&t).codec, "auto");
        // L'agrandissement : la valeur du profil (Max : allumé), puis le choix, gardé ; l'image ne repart pas.
        kybernow_ui::vues::dispo::upscales(true);
        let image = |t: &Test| { let i = &board(t).session.image; (i.upscale, i.sharpness, i.upscale_failed) };
        assert_eq!((settings(&t).upscale, image(&t)), (None, (true, 40, false)));
        assert!(matches!(&send(&mut t, Command::Sharpness(65))[..], [Action::Save]));
        s(&mut t, id).upscale_cut = true;
        t.run(50.0);
        assert_eq!((settings(&t).upscale, image(&t)), (None, (false, 65, true)), "coupé tout seul, le choix reste");
        assert!(matches!(&send(&mut t, Command::Upscale(true))[..], [Action::Save]));
        assert_eq!((settings(&t).upscale, image(&t)), (Some(true), (true, 65, false)));
        assert!(std::mem::take(&mut s(&mut t, id).upscale_again), "rallumé par la personne : une coupure s'efface");
        send(&mut t, Command::Upscale(false));
        assert_eq!((settings(&t).upscale, image(&t).0), (Some(false), false));
        // Rien de choisi : sur batterie ou après une coupure retenue, éteint, et le panneau dit pourquoi.
        let why = |t: &Test| { let i = &board(t).session.image; (i.upscale, i.upscale_failed, i.upscale_battery) };
        t.app.store.host_mut("a").unwrap().settings.upscale = None;
        t.app.machine.battery = Some((50, false));
        t.run(50.0);
        assert_eq!(why(&t), (false, false, true));
        t.app.machine.battery = None;
        t.app.cuts.add("max");
        t.run(50.0);
        assert_eq!(why(&t), (false, true, false));
        send(&mut t, Command::Upscale(true));
        assert!(why(&t) == (true, false, false) && !t.app.cuts.has("max") && t.app.store.app.upscale_cuts.is_empty());
        kybernow_ui::vues::dispo::upscales(false);
        // Le curseur du débit ne demande qu'une fois arrêté.
        assert!(send(&mut t, Command::Bitrate(80)).is_empty() && send(&mut t, Command::Bitrate(120)).is_empty());
        assert_eq!((settings(&t).mbps, board(&t).session.image.bitrate), (0, 120));
        let acts = t.run(300.0);
        assert!(matches!(&acts[..], [Action::SetProfile(..), Action::Save]), "{acts:?}");
        assert_eq!(settings(&t).mbps, 120);
        send(&mut t, Command::BackToProfile);
        assert_eq!((settings(&t).mbps, settings(&t).changes()), (0, 0));
        send(&mut t, Command::Adaptive(false));
        assert!(!settings(&t).adaptive);
        send(&mut t, Command::Colours(1));
        assert!(settings(&t).yuv444);
        // Un écran sans HDR : la raison, et rien ne change.
        assert!(send(&mut t, Command::Colours(2)).is_empty());
        assert!(settings(&t).yuv444 && board(&t).session.image.colours == 1 && t.text().contains("HDR"), "{}", t.text());
        s(&mut t, id).hdr = Some(HdrUi { on: false, reason: None });
        let acts = send(&mut t, Command::Colours(2));
        assert!(matches!(&acts[..], [Action::SetHdr(_, true), Action::SetProfile(..), Action::Save]), "{acts:?}");
        assert!(settings(&t).hdr && !settings(&t).yuv444 && board(&t).session.image.colours == 2);
        let acts = send(&mut t, Command::Definition(2));
        assert!(matches!(&acts[..], [Action::Displays(_), Action::Light(_, false), Action::Save]), "{acts:?}");
        assert_eq!((settings(&t).resolution, board(&t).session.image.definition), (1080, 2));
        send(&mut t, Command::CustomSize(0));
        assert_eq!((settings(&t).resolution, board(&t).session.image.definition, board(&t).session.image.custom), (2160, 2, 0));
        // Un écran 16:10 : les tailles sont celles qui partent, sa moitié exacte s'y trouve, et une définition tapée se montre.
        t.app.machine.display = (3840, 2400);
        send(&mut t, Command::CustomSize(2));
        let h = t.app.store.hosts[0].clone();
        assert_eq!((t.app.session_mode(&h).0, t.app.session_mode(&h).1), (1920, 1200));
        assert_eq!((board(&t).session.image.sizes.clone(), board(&t).session.image.custom), (vec![(3456, 2160), (2304, 1440), (1920, 1200), (1728, 1080)], 2));
        t.app.store.hosts[0].settings.set_size(1600, 900);
        send(&mut t, Command::Definition(2));
        let i = &board(&t).session.image;
        assert_eq!((i.sizes[i.custom], settings(&t).resolution_width), ((1600, 900), 1600), "choisir « Sur mesure » ne l'efface pas");
        send(&mut t, Command::Definition(0));
        send(&mut t, Command::Rate(1));
        assert_eq!((settings(&t).resolution, settings(&t).fps, board(&t).session.image.rate), (0, 60, 1));
        let acts = send(&mut t, Command::Displays(2));
        assert!(matches!(&acts[..], [Action::Displays(_), Action::Save]) && settings(&t).displays == "all", "{acts:?}");
        let acts = send(&mut t, Command::Lighten);
        assert!(matches!(&acts[..], [Action::Light(_, true)]) && s(&mut t, id).light, "{acts:?}");
        assert!(matches!(&send(&mut t, Command::Whole)[..], [Action::Light(_, false)]) && board(&t).session.image.light == Some(false));
    }

    /// Une session au bureau, qui suit sa fenêtre.
    fn following() -> (Test, SessionId) {
        let (mut t, id) = playing(Layout::Desktop);
        s(&mut t, id).can_follow = true;
        t.app.store.hosts[0].settings.follow();
        s(&mut t, id).follows = true;
        t.run(32.0);
        (t, id)
    }
    fn told_by_core(t: &mut Test, id: SessionId, kind: Fit) {
        let buttons: &[&str] = match kind { Fit::Offer => &["Adapter l’écran"], Fit::Question => &["Garder", "Adapter"], Fit::Failed => &[] };
        let title = if kind == Fit::Question { "Adapter l’écran à cette fenêtre ?" } else { "" };
        let text = match kind { Fit::Offer => "Quelques secondes.", Fit::Question => "Un jeu est ouvert.", Fit::Failed => "Taille refusée." };
        s(t, id).follow = Some(crate::window_follow::Shown { kind, title: title.into(), text: text.into(), buttons: buttons.iter().map(|b| b.to_string()).collect(), at: Instant::now() });
        t.run(64.0);
    }
    fn picture_panel(t: &mut Test) {
        t.c.ui.board.as_mut().unwrap().panel(Pan::Image, true, None);
        t.run(600.0);
    }
    fn click(t: &mut Test, q: &str) -> Vec<Action> {
        assert!(t.has(q), "{q} : {}", t.text());
        let mut acts = t.choose(q);
        acts.retain(|a| !matches!(a, Action::Stay(_)));
        acts
    }

    #[test]
    fn comme_la_fenetre_se_choisit_et_se_quitte_en_session() {
        let (mut t, id) = playing(Layout::Desktop);
        s(&mut t, id).can_follow = true;
        picture_panel(&mut t);
        let acts = click(&mut t, "[data-v=\"def:3\"]");
        assert!(acts.iter().any(|a| matches!(a, Action::Displays(_))) && acts.iter().any(|a| matches!(a, Action::Light(_, false))) && acts.contains(&Action::Save), "{acts:?}");
        assert!(settings(&t).follow_window && settings(&t).resolution == 0 && s(&mut t, id).follows);
        t.run(64.0);
        assert_eq!(board(&t).session.image.definition, 3);
        // Une fréquence choisie ne quitte pas la fenêtre ; une définition, si, et retire ce qui était proposé.
        send(&mut t, Command::Rate(1));
        assert!(s(&mut t, id).follows && settings(&t).follow_window);
        told_by_core(&mut t, id, Fit::Offer);
        send(&mut t, Command::Definition(2));
        assert!(!s(&mut t, id).follows && s(&mut t, id).follow.is_none() && !settings(&t).follow_window);
        assert_eq!((settings(&t).resolution, board(&t).session.image.definition), (1080, 2));
        send(&mut t, Command::Definition(3));
        send(&mut t, Command::Definition(0));
        assert!(!s(&mut t, id).follows && !settings(&t).follow_window && board(&t).session.image.definition == 0);
    }

    /// Une session de plus, un invité, un ami, une télé, une console portable : le choix ne se montre pas et ne se prend pas.
    #[test]
    fn comme_la_fenetre_n_est_que_pour_la_premiere_session_au_bureau() {
        for layout in [Layout::Desktop, Layout::Handheld, Layout::Tv] {
            let (mut t, id) = playing(layout);
            picture_panel(&mut t);
            assert!(t.has("[data-v=\"def:0\"]") && !t.has("[data-v=\"def:3\"]"), "{layout:?}");
            send(&mut t, Command::Definition(3));
            assert!(!s(&mut t, id).follows && !settings(&t).follow_window, "{layout:?}");
            // Choisi au bureau, le réglage ne fait rien ailleurs.
            t.app.store.hosts[0].settings.follow();
            assert_eq!(t.app.follows_window(&t.app.store.hosts[0]), layout == Layout::Desktop);
        }
        for friend in [false, true] {
            let (mut t, id) = playing(Layout::Desktop);
            if friend { s(&mut t, id).borrow = Some(BorrowSessionUi::new("Sam", "Atelier", None, BorrowSource::Code { attempt: 1 })) } else { s(&mut t, id).guest = Some(guest(ShareRole::Player)) }
            t.run(64.0);
            assert!(send(&mut t, Command::Definition(3)).is_empty() && !settings(&t).follow_window);
        }
    }

    #[test]
    fn la_proposition_s_efface_et_reste_dans_le_panneau_image() {
        let (mut t, id) = following();
        told_by_core(&mut t, id, Fit::Offer);
        assert!(board(&t).fitting() && t.text().contains("Quelques secondes."), "{}", t.text());
        // L'avis s'efface : ce n'est pas une réponse, rien ne part.
        assert!(t.run(13_000.0).is_empty());
        assert!(!t.has(".ks-avis") && s(&mut t, id).follow.is_some());
        picture_panel(&mut t);
        assert!(t.text().contains("Adapter l’écran"), "{}", t.text());
        let acts = click(&mut t, "[data-a=adapter][data-v=panneau]");
        assert!(matches!(&acts[..], [Action::FitWindow(i, true)] if *i == id), "{acts:?}");
        t.run(64.0);
        assert!(s(&mut t, id).follow.is_none() && !t.has("[data-a=adapter]"));
        // La fenêtre reprend sa taille : le cœur retire tout.
        t.c.ui.board.as_mut().unwrap().close();
        t.run(600.0);
        told_by_core(&mut t, id, Fit::Offer);
        assert!(board(&t).fitting());
        s(&mut t, id).follow = None;
        t.run(600.0);
        assert!(!t.has(".ks-avis"));
    }

    #[test]
    fn la_question_ignore_ce_qui_la_touche_trop_tot() {
        for (button, yes) in [("garderTaille", false), ("adapter", true)] {
            let (mut t, id) = following();
            told_by_core(&mut t, id, Fit::Question);
            assert!(t.text().contains("Adapter l’écran à cette fenêtre ?") && t.text().contains("Un jeu est ouvert."), "{}", t.text());
            let q = format!("[data-a={button}]");
            assert!(click(&mut t, &q).is_empty() && s(&mut t, id).follow.is_some(), "la souris vient de lâcher la fenêtre");
            t.run(8000.0);
            assert!(board(&t).fitting(), "dix secondes pour répondre");
            let acts = click(&mut t, &q);
            assert!(matches!(&acts[..], [Action::FitWindow(i, y)] if *i == id && *y == yes), "{acts:?}");
            t.run(600.0);
            assert!(!t.has(".ks-avis") && s(&mut t, id).follow.is_none());
        }
    }

    #[test]
    fn la_question_s_efface_et_reste_dans_le_panneau_image() {
        let (mut t, id) = following();
        told_by_core(&mut t, id, Fit::Question);
        assert!(t.run(12_000.0).iter().all(|a| !matches!(a, Action::FitWindow(..))), "se taire n'est pas répondre");
        assert!(!t.has(".ks-avis") && s(&mut t, id).follow.is_some());
        picture_panel(&mut t);
        let acts = click(&mut t, "[data-a=adapter][data-v=panneau]");
        assert!(matches!(&acts[..], [Action::FitWindow(i, true)] if *i == id), "{acts:?}");
    }

    #[test]
    fn l_echec_est_un_avis_simple() {
        let (mut t, id) = following();
        told_by_core(&mut t, id, Fit::Failed);
        assert!(t.has(".ks-avis.averti") && !t.has(".ks-avis button") && t.text().contains("Taille refusée."), "{}", t.text());
        t.run(7000.0);
        assert!(!t.has(".ks-avis"), "dit une fois");
        picture_panel(&mut t);
        assert!(!t.has("[data-a=adapter]"));
    }

    /// Pendant le changement, l'image reste : ni écran de connexion, ni voile, ni avis.
    #[test]
    fn l_ecran_change_sans_rien_poser_sur_l_image() {
        let (mut t, id) = following();
        t.run(9000.0);
        for phase in [Phase::FirstImages, Phase::Streaming] {
            s(&mut t, id).phase = phase;
            t.run(300.0);
            assert!(t.c.gone() && !t.c.ui.shown() && t.text().trim().is_empty(), "{}", t.text());
        }
    }

    #[test]
    fn les_commandes_de_son_et_de_jeu() {
        let (mut t, id) = playing(Layout::Desktop);
        s(&mut t, id).mic = Some(crate::micro::MicView { shown: true, ..Default::default() });
        (s(&mut t, id).camera_offered, s(&mut t, id).cameras) = (true, vec![("/dev/video0".into(), "Webcam".into()), ("/dev/video1".into(), "Autre".into())]);
        t.run(32.0);
        assert!(board(&t).session.mic_here() && board(&t).session.camera_here());
        assert!(matches!(&send(&mut t, Command::Channels(2))[..], [Action::Save]) && settings(&t).audio == "5.1");
        assert!(t.text().contains("prochaine connexion"), "{}", t.text());
        assert!(matches!(&send(&mut t, Command::Mute(true))[..], [Action::Mute(_, true)]) && board(&t).session.sound.muted);
        assert!(matches!(&send(&mut t, Command::KeepSound(true))[..], [Action::KeepSound(_, true)]));
        assert!(matches!(&send(&mut t, Command::Mic(true))[..], [Action::SetMic(_, true), Action::Save]));
        assert!(matches!(&send(&mut t, Command::Camera(true))[..], [Action::CameraOn(..)]) && board(&t).session.sound.camera);
        assert!(matches!(&send(&mut t, Command::CameraSource(1))[..], [Action::CameraPick(p), Action::CameraOn(..)] if p == "/dev/video1"));
        assert!(matches!(&send(&mut t, Command::Camera(false))[..], [Action::CameraOff(_)]));
        assert!(matches!(&send(&mut t, Command::Mouse(2))[..], [Action::SetMouse(_, m), Action::Save] if m == "game"));
        assert!(matches!(&send(&mut t, Command::Pen(1))[..], [Action::Save]) && settings(&t).pen == "mouse");
        send(&mut t, Command::Immersive(1));
        assert_eq!((settings(&t).immersive.as_str(), board(&t).session.controls.immersive), ("always", 1));
        assert!(matches!(&send(&mut t, Command::Clipboard(false))[..], [Action::Clipboard(_, false), Action::Save]) && !settings(&t).clipboard);
        assert!(matches!(&send(&mut t, Command::Direct(true))[..], [Action::Direct(h, true), Action::Save] if h == "a") && settings(&t).direct);
        assert!(matches!(&send(&mut t, Command::CtrlCommand(false))[..], [Action::ControlAsCommand(h, false), Action::Save] if h == "a"));
        send(&mut t, Command::Rumble(false));
        assert!(s(&mut t, id).no_rumble);
        assert!(matches!(&send(&mut t, Command::PadMouse(true))[..], [Action::PadMouse(_, true)]));
        assert!(matches!(&send(&mut t, Command::TypeText)[..], [Action::OpenKeyboard(Some(_))]));
        for (k, codes) in [("cad", &[0x1D, 0x38, 0xE053][..]), ("f11", &[0x57]), ("m1", &[0xE05B, 0x0F]), ("m5", &[0x38, 0xE05B, 0x01])] {
            assert!(matches!(&send(&mut t, Command::Keys(k))[..], [Action::Shortcut(_, c)] if c == codes), "{k}");
        }
        for (k, ..) in kybernow_ui::vues::session::KEYS.iter().chain(&kybernow_ui::vues::session::MAC_KEYS) { assert!(!keys(k).is_empty(), "{k}") }
    }

    #[test]
    fn le_bouton_flottant_garde_sa_place() {
        let (mut t, id) = playing(Layout::Desktop);
        send(&mut t, Command::FloatingMenu(true));
        assert!(settings(&t).menu == "button" && t.has(".ks-bouton") && t.c.ui.shown() && !t.c.ui.holds_input());
        send(&mut t, Command::ButtonAt(1.0, 0.5));
        let kept = settings(&t).menu_button.unwrap();
        assert!((kept[0] - (1280.0 - 60.0) / 1280.0).abs() < 0.001 && (kept[1] - 0.47).abs() < 0.01, "{kept:?}");
        let at = board(&t).session.button;
        assert!((at.0 - 1.0).abs() < 0.001 && (at.1 - 0.5).abs() < 0.001, "{at:?}");
        send(&mut t, Command::FloatingMenu(false));
        t.run(8000.0);
        assert!(!t.c.ui.shown());
        // Chez quelqu'un d'autre, le choix vaut pour la session.
        s(&mut t, id).guest = Some(guest(ShareRole::Player));
        s(&mut t, id).host = "ailleurs".into();
        send(&mut t, Command::FloatingMenu(true));
        send(&mut t, Command::Immersive(2));
        assert!(t.has(".ks-bouton") && t.app.immersive_of(id) == "never" && settings(&t).menu == "bar");
    }

    #[test]
    fn partager_de_la_demande_au_depart() {
        let (mut t, id) = playing(Layout::Desktop);
        t.app.live.get_mut("a").unwrap().share = Some(ShareAvail::Available);
        let acts = send(&mut t, Command::ShareCode);
        assert!(matches!(&acts[..], [Action::Share(i, ShareOp::Open)] if *i == id), "{acts:?}");
        assert!(send(&mut t, Command::ShareCode).is_empty(), "une demande à la fois");
        let g = |id: &str, name: &str, pending| ShareGuest { id: id.into(), name: name.into(), app: "android".into(), pending, ..Default::default() };
        let view = ShareView { code: "482913".into(), link: "kybernow://join?c=482913".into(), web: "https://exemple/482913".into(), guests: vec![g("1", "Léa", false)], guests_speak: Some(false), ..Default::default() };
        t.app.share_reply(id, Ok(Some(view.clone())));
        t.run(50.0);
        let h = &board(&t).session.share;
        assert!(h.code == "482913" && h.qr.is_some() && h.guests.len() == 1 && !h.silent);
        assert!(matches!(&send(&mut t, Command::CopyShare)[..], [Action::CopyText(w)] if w == "https://exemple/482913"));
        t.c.ui.board.as_mut().unwrap().act("droit", "0:m", None);
        let acts = t.run(32.0);
        assert!(matches!(&acts[0], Action::Share(_, ShareOp::Role(g, ShareRole::Player)) if g == "1"), "{acts:?}");
        assert!(board(&t).session.share.guests[0].pad, "montré avant la réponse");
        t.app.share_reply(id, Ok(Some(view.clone())));
        assert!(matches!(&send(&mut t, Command::Speak(true))[..], [Action::Share(_, ShareOp::Speak(true))]));
        t.app.share_reply(id, Ok(Some(view.clone())));
        // Quelqu'un demande : l'avis a ses réponses, une seule fois.
        t.app.share_guests(id, Some(ShareView { guests: vec![g("1", "Léa", false), g("2", "Noé", true)], ..view.clone() }));
        t.run(400.0);
        assert!(t.text().contains("Noé demande à rejoindre") && !t.c.ui.holds_input());
        let acts = t.choose("[data-a=accepte]");
        assert!(acts.iter().any(|a| matches!(a, Action::Share(_, ShareOp::Accept(g)) if g == "2")), "{acts:?}");
        t.run(400.0);
        assert!(!t.has(".ks-avis [data-a=accepte]"), "la réponse en route, l'avis ne revient pas");
        t.app.share_reply(id, Ok(Some(view.clone())));
        assert!(matches!(&send(&mut t, Command::Remove(0))[..], [Action::Share(_, ShareOp::Kick(g))] if g == "1"));
        t.app.share_reply(id, Ok(Some(view)));
        assert!(matches!(&send(&mut t, Command::StopShare)[..], [Action::Share(_, ShareOp::Close)]));
        // Partage coupé : la raison, sans bouton.
        t.app.share_reply(id, Ok(None));
        t.app.live.get_mut("a").unwrap().share = Some(ShareAvail::Disabled);
        t.c.ui.board.as_mut().unwrap().panel(Pan::Share, true, None);
        t.run(400.0);
        assert!(t.text().contains("Le partage est coupé") && !t.has("[data-a=codePartage]"), "{}", t.text());
    }

    #[test]
    fn preter_et_enregistrer() {
        let (mut t, id) = playing(Layout::Desktop);
        let acts = send(&mut t, Command::LendCode { duration: 3, own_steam: true });
        assert!(matches!(&acts[..], [Action::Lend(_, LendOp::Code(None, LendSteam::Host)), Action::Save]), "{acts:?}");
        t.app.lend_reply(id, Ok(LendHostView { enabled: true, code: Some(LendCodeUi { code: "305718".into(), link: "kybernow://borrow?c=305718".into(), web: "https://exemple/p".into(), ..Default::default() }), ..Default::default() }));
        t.run(50.0);
        assert!(board(&t).session.share.lend_code == "305718" && board(&t).session.share.lend_qr.is_some());
        assert!(matches!(&send(&mut t, Command::CopyLend)[..], [Action::CopyText(w)] if w == "https://exemple/p"));
        assert!(matches!(&send(&mut t, Command::CancelLend)[..], [Action::Lend(_, LendOp::CancelCode)]));
        // Une Station qui n'enregistre pas : l'onglet le dit.
        assert!(send(&mut t, Command::Record(true)).is_empty());
        let b = t.c.ui.board.as_mut().unwrap();
        b.panel(Pan::Share, true, None);
        b.view.tab = Tab::Record;
        t.run(400.0);
        assert!(!t.has("[data-a=enreg]"), "{}", t.text());
        s(&mut t, id).recording = Some(crate::app::tests::recording_sample(true, false, false, 0));
        t.run(400.0);
        let acts = t.choose("[data-a=enreg]");
        assert!(acts.iter().any(|a| matches!(a, Action::Recording(_, true))), "{acts:?}");
        assert!(board(&t).session.recording.is_some(), "en route");
        t.app.recording_reply(id, Ok(Some(crate::app::tests::recording_sample(true, true, false, 5))));
        t.run(50.0);
        assert_eq!(board(&t).session.recording, Some(5));
        assert!(std::mem::take(&mut t.app.clap), "il a vraiment commencé");
        t.app.recording_reply(id, Ok(Some(crate::app::tests::recording_sample(true, true, false, 6))));
        assert!(!t.app.clap, "une seule fois");
        assert!(matches!(&send(&mut t, Command::Record(false))[..], [Action::Recording(_, false)]));
    }

    #[test]
    fn autres_ordinateurs_reglages_et_depart() {
        let (mut t, id) = playing(Layout::Desktop);
        let mut b = crate::app::tests::host();
        (b.id, b.name) = ("b".into(), "Bureau".into());
        t.app.store.hosts.push(b);
        t.run(50.0);
        assert_eq!(board(&t).session.computer.others.iter().map(|o| o.name.as_str()).collect::<Vec<_>>(), ["Bureau"]);
        assert!(matches!(&send(&mut t, Command::OpenComputer("b".into()))[..], [Action::Connect { host, .. }] if host == "b"));
        assert!(send(&mut t, Command::Pin(true)).is_empty() && t.has(".ks-epingle") && t.c.ui.shown());
        send(&mut t, Command::Pin(false));
        assert!(matches!(&send(&mut t, Command::FullScreen)[..], [Action::ToggleFullscreen(Some(i))] if *i == id));
        t.c.ui.board.as_mut().unwrap().panel(Pan::Image, true, None);
        t.run(100.0);
        send(&mut t, Command::Settings);
        assert!(t.app.screen == Screen::Settings && t.app.back_to == Screen::Session && !t.c.ui.holds_input());
        t.app.go(Screen::Session);
        assert!(matches!(&send(&mut t, Command::Leave { give_back: false })[..], [Action::Disconnect(i)] if *i == id));
        // Les appareils à une session n'en ouvrent pas d'autre.
        let (mut t, _) = playing(Layout::Tv);
        assert!(board(&t).session.computer.others.is_empty());
        // La page qui essaie une manette, et l'on en revient.
        t.app.pads.push(PadInfo { name: "Manette".into(), ..Default::default() });
        t.run(50.0);
        send(&mut t, Command::OpenPads);
        assert!(t.app.screen == Screen::Gamepads && t.app.back_to == Screen::Session);
    }

    #[test]
    fn les_raccourcis_vont_aux_commandes() {
        let (mut t, id) = playing(Layout::Desktop);
        t.app.ask(id, Ask::Key('S'));
        t.run(400.0);
        assert!(board(&t).view.pan == Some(Pan::Stats) && t.c.ui.holds_input());
        t.app.ask(id, Ask::Key('/'));
        t.run(400.0);
        assert!(t.has(".ks-racc"));
        key(&mut t, Key::Escape);
        t.run(400.0);
        t.app.ask(id, Ask::Key('D'));
        let acts = t.run(50.0);
        assert!(acts.iter().any(|a| matches!(a, Action::Disconnect(_))), "{acts:?}");
        // Avant l'image, il n'y a rien à commander.
        let mut t = Test::new(Layout::Desktop);
        let id = t.open();
        t.app.ask(id, Ask::Key('S'));
        assert!(s(&mut t, id).asks.is_empty());
    }

    /// Un avis à réponses, à la manette : le menu demandé lui donne d'abord le choix ; redemandé, il s'ouvre.
    #[test]
    fn a_la_tele_un_avis_se_repond_a_la_manette() {
        for layout in [Layout::Tv, Layout::Handheld, Layout::Desktop] {
            let (mut t, id) = playing(layout);
            let ask = |n: &str| ShareView { code: "482913".into(), guests: vec![ShareGuest { id: n.into(), name: n.into(), pending: true, ..Default::default() }], ..Default::default() };
            t.app.share_guests(id, Some(ask("Noé")));
            t.run(400.0);
            assert!(!t.c.ui.holds_input(), "le jeu garde la manette tant que personne ne demande le menu");
            menu(&mut t, id);
            assert!(t.c.ui.holds_input() && !t.has(".ks-barre"), "{layout:?}");
            // B : le jeu reprend, l'avis reste.
            key(&mut t, Key::Escape);
            assert!(!t.c.ui.holds_input() && t.has(".ks-avis [data-a=accepte]"));
            menu(&mut t, id);
            let acts = key(&mut t, Key::Enter);
            assert!(acts.iter().any(|a| matches!(a, Action::Share(_, ShareOp::Accept(g)) if g == "Noé")), "{layout:?} : {acts:?}");
            t.run(400.0);
            assert!(!t.c.ui.holds_input());
            // Une autre demande, et le menu demandé deux fois.
            t.app.share_reply(id, Ok(Some(ShareView { code: "482913".into(), ..Default::default() })));
            t.run(50.0);
            t.app.share_guests(id, Some(ask("Zoé")));
            t.run(100.0);
            menu(&mut t, id);
            menu(&mut t, id);
            assert!(t.has(".ks-barre") && board(&t).session.share.request.is_some(), "{layout:?}");
        }
    }

    #[test]
    fn pas_cette_fois_annule_le_creneau_pendant_la_session() {
        let (mut t, id) = playing(Layout::Desktop);
        let view = |id: &str| LendHostView { enabled: true, requests: vec![LendRequestUi { id: id.into(), name: "Sam".into(), app: "ios".into(), slot: true, ..Default::default() }], notice: Some((LendNoticeKind::SlotStart, now_secs() + 90)), ..Default::default() };
        for r in ["r1", "r2"] {
            t.app.lend_changed(id, Some(view(r)));
            t.run(900.0);
            assert!(t.c.ui.loan_view() == Some(View::NoticeSlot) && t.text().contains("1:"), "{}", t.text());
            let acts = t.choose(".h-avis [data-a=pasfois]");
            assert!(acts.iter().any(|a| matches!(a, Action::Lend(_, LendOp::Answer(g, false, _)) if g == r)), "{acts:?}");
            t.app.lend_reply(id, Ok(view(r)));
            t.run(300.0);
            assert!(t.c.ui.loan_view() == Some(View::NoticeCancelled) && t.text().contains("Créneau annulé"), "{}", t.text());
        }
        t.run(6500.0);
        assert!(t.c.ui.loan_view().is_none() && !t.has(".h-avis"), "il s'en va seul");
    }

    /// En HDR, l'image reste étirée : la ligne reste, grisée, et le dit ; plus de netteté, et le choix se garde.
    #[test]
    fn en_hdr_la_ligne_d_agrandissement_reste_grisee() {
        let (mut t, id) = playing(Layout::Desktop);
        t.app.machine.upscales = true;
        t.app.store.hosts[0].settings.upscale = Some(true);
        t.app.ask(id, Ask::Key('B'));
        t.run(400.0);
        t.c.ui.board.as_mut().unwrap().panel(kybernow_ui::vues::session::Pan::Image, true, None);
        t.run(600.0);
        const ROW: &str = "[data-a=bascule][data-v=agr]";
        let off = |t: &Test| t.has(&format!("{ROW}[aria-disabled=true]"));
        assert!(t.has(ROW) && !off(&t) && t.text().contains("Netteté"), "{}", t.text());
        s(&mut t, id).hdr = Some(HdrUi { on: true, reason: None });
        t.run(300.0);
        assert!(off(&t) && t.has(&format!("{ROW}[aria-checked=false]")) && t.text().contains("En HDR, l’image reste étirée.") && !t.text().contains("Netteté"), "{}", t.text());
        t.choose(ROW);
        assert_eq!(t.app.store.hosts[0].settings.upscale, Some(true));
        // Demandé, mais l'image n'est pas en HDR : elle s'agrandit.
        s(&mut t, id).hdr = Some(HdrUi { on: true, reason: Some(crate::app::HdrReason::Format) });
        t.run(300.0);
        assert!(t.has(ROW) && !off(&t) && t.text().contains("Netteté"));
    }

    #[test]
    fn une_demande_de_pret_se_pose_sur_la_session() {
        for layout in [Layout::Desktop, Layout::Tv] {
            let (mut t, id) = playing(layout);
            let r = |n: &str| LendRequestUi { id: n.into(), name: n.into(), app: "ios".into(), ..Default::default() };
            t.app.lend_changed(id, Some(LendHostView { enabled: true, requests: vec![r("Léa")], ..Default::default() }));
            t.run(700.0);
            assert!(t.c.ui.loan_view() == Some(View::NoticeRequest) && t.has(".h-avis") && !t.has(".ks-avis") && t.c.gone());
            assert!(!t.c.ui.holds_input() && !s(&mut t, id).held, "le jeu continue");
            let acts = if layout == Layout::Desktop {
                // La barre s'ouvre à côté.
                t.app.ask(id, Ask::Key('B'));
                t.run(400.0);
                assert!(t.has(".ks-barre") && t.has(".h-avis"));
                t.app.ask(id, Ask::Key('B'));
                t.run(400.0);
                t.choose(".h-avis [data-a=accepter]")
            } else {
                menu(&mut t, id);
                assert!(t.c.ui.holds_input() && !t.has(".ks-barre"));
                key(&mut t, Key::Enter)
            };
            assert!(acts.iter().any(|a| matches!(a, Action::Lend(i, LendOp::Answer(g, true, _)) if *i == id && g == "Léa")), "{layout:?} : {acts:?}");
            t.run(300.0);
            assert!(t.has(".h-avis [data-a=accepter][disabled]"), "la carte reste jusqu'à la réponse");
            t.app.lend_reply(id, Err("Admin ne répond pas.".into()));
            t.run(300.0);
            assert!(t.has(".h-avis") && t.text().contains("Admin ne répond pas."), "{}", t.text());
            let acts = if layout == Layout::Desktop { t.choose(".h-avis [data-a=accepter]") } else { key(&mut t, Key::Enter) };
            assert!(acts.iter().any(|a| matches!(a, Action::Lend(_, LendOp::Answer(_, true, _)))), "{layout:?} : on recommence : {acts:?}");
            t.app.lend_reply(id, Ok(LendHostView { enabled: true, requests: vec![r("Léa")], ..Default::default() }));
            t.run(300.0);
            assert!(!t.has(".h-avis") && !t.c.ui.holds_input() && !t.c.ui.shown());
        }
    }

    #[test]
    fn un_emprunt_dit_le_temps_et_la_reprise() {
        let mut t = Test::new(Layout::Desktop);
        let id = t.app.new_session_id();
        t.app.open_session(SessionUi::borrower(id, "code:1", BorrowSessionUi::new("Camille", "PC du bureau", Some(now_secs() + 4790), BorrowSource::Code { attempt: 1 })));
        t.app.go(Screen::Session);
        t.run(300.0);
        s(&mut t, id).phase = Phase::Streaming;
        s(&mut t, id).opened_at = Some(Instant::now());
        t.run(5000.0);
        assert!(t.c.gone() && board(&t).session.friend() && board(&t).session.left == "1 h 20", "{:?}", board(&t).session.left);
        t.app.lend_notice(id, "Camille reprend l'ordinateur dans 2 min.".into(), now_secs() + 120);
        t.run(400.0);
        assert!(t.text().contains("Camille reprend") && !t.has(".ks-avis") && !t.c.ui.holds_input(), "{}", t.text());
        menu(&mut t, id);
        assert!(t.has(".ks-barre"));
        assert!(matches!(&send(&mut t, Command::Leave { give_back: true })[..], [Action::GiveBack(i)] if *i == id));
        s(&mut t, id).borrow.as_mut().unwrap().until = None;
        s(&mut t, id).borrow.as_mut().unwrap().notice = None;
        t.run(50.0);
        assert!(board(&t).session.endless && board(&t).session.left.contains("Camille reprenne"));
    }

    #[test]
    fn un_invite_a_ses_commandes_et_ses_ecrans() {
        let (mut t, id) = playing(Layout::Tv);
        s(&mut t, id).guest = Some(GuestUi { watch: Some(WatchUi { host: "a".into(), screens: vec![(7, "Écran 1 — 3840 × 2160".into()), (9, "Écran 2 — 1920 × 1080".into())], menu: true, display: 7 }), ..guest(ShareRole::Spectator) });
        t.run(50.0);
        let c = &board(&t).session;
        assert!(c.watching() && c.computer.displays == [(3840, 2160), (1920, 1080)] && c.name == "Atelier");
        t.c.ui.board.as_mut().unwrap().panel(Pan::Image, true, None);
        t.run(400.0);
        assert!(t.text().contains("Écran affiché"), "{}", t.text());
        let acts = t.choose("[data-v=\"ecran:2\"]");
        assert!(acts.iter().any(|a| matches!(a, Action::WatchScreen(_, 9))), "{acts:?}");
        let acts = send(&mut t, Command::Quality(4));
        assert!(matches!(&acts[..], [Action::ShareQuality(_, ShareQuality::P720_30), Action::Save]), "{acts:?}");
        let before = settings(&t).clone();
        for c in [Command::Profile(1), Command::Format(None), Command::Bitrate(100), Command::Rate(1), Command::ShareCode, Command::Displays(1)] { send(&mut t, c); }
        t.run(400.0);
        assert!(*settings(&t) == before, "rien de l'ordinateur d'un autre ne change ici");
    }

    #[test]
    fn une_coupure_se_dit_puis_se_rattrape() {
        let (mut t, id) = playing(Layout::Desktop);
        s(&mut t, id).phase = Phase::Reconnecting { attempt: 1, max: 5 };
        t.run(50.0);
        assert!(!t.has(".ks-modal"), "une coupure brève ne demande rien");
        std::thread::sleep(CUT);
        t.run(400.0);
        assert!(t.has(".ks-modal") && t.c.ui.holds_input());
        t.run(600.0);
        let acts = t.choose("[data-a=reessayer]");
        assert!(acts.iter().any(|a| matches!(a, Action::Disconnect(_))), "{acts:?}");
        // La session d'avant se ferme, puis la même connexion repart.
        s(&mut t, id).phase = Phase::Ending;
        assert!(t.run(100.0).is_empty());
        t.app.close_session(id);
        t.app.go(Screen::Home);
        let acts = t.run(100.0);
        assert!(acts.iter().any(|a| matches!(a, Action::Connect { host, .. } if host == "a")), "{acts:?}");
        let (mut t, id) = playing(Layout::Tv);
        s(&mut t, id).phase = Phase::Reconnecting { attempt: 1, max: 5 };
        t.run(50.0);
        std::thread::sleep(CUT);
        t.run(400.0);
        s(&mut t, id).phase = Phase::Streaming;
        t.run(400.0);
        assert!(!t.c.ui.holds_input() && t.text().contains("C’est reparti"), "{}", t.text());
    }

    #[test]
    fn les_avis_de_l_app_se_disent_une_fois() {
        let (mut t, id) = playing(Layout::Desktop);
        s(&mut t, id).notice = Some(("Écran virtuel : 2560 × 1440".into(), Instant::now()));
        t.run(200.0);
        assert!(t.text().contains("Écran virtuel : 2560 × 1440") && !t.c.ui.holds_input());
        t.run(6000.0);
        assert!(!t.c.ui.shown());
        s(&mut t, id).stats = Some(crate::app::Stats { decoder: "PyroWave".into(), ..Default::default() });
        s(&mut t, id).pyrowave_strained();
        t.run(300.0);
        assert!(t.text().contains("Le réseau sature"), "{}", t.text());
        let acts = t.choose("[data-a=app]");
        assert!(acts.iter().any(|a| matches!(a, Action::PyroWaveToHevc(_))), "{acts:?}");
        t.run(400.0);
        s(&mut t, id).auto_banner = Some(Instant::now());
        t.run(300.0);
        t.choose("[data-a=app]");
        assert_eq!(t.app.autotest_pending.as_deref(), Some("a"));
        // À l'arrivée : où est le menu, une seconde après l'image.
        t.run(6000.0);
        t.app.first_image(id);
        t.run(1500.0);
        assert!(t.text().contains("Le menu est en haut"), "{}", t.text());
    }

    fn quiet(id: u64, visible: bool) -> IdleUi {
        IdleUi { id, title: "Vous êtes toujours là ?".into(), away: "PC du salon : vous êtes toujours là ?".into(), text: "Rien n'a bougé depuis 28 minutes.".into(), stay: "Rester".into(), left: "Il reste {time}".into(), ends_in: Some(118), of: 118, visible, at: Instant::now(), warned: false }
    }

    #[test]
    fn une_session_inactive_previent_et_se_garde() {
        for layout in [Layout::Desktop, Layout::Handheld, Layout::Tv] {
            let (mut t, id) = playing(layout);
            s(&mut t, id).idle = Some(quiet(4, true));
            // Rien n'est confirmé avant que l'avis soit à l'écran.
            t.now += 16.0;
            let ui = t.app.session().cloned().unwrap();
            t.c.sync(&t.app, Some(&ui), t.now);
            assert!(t.c.orders(&mut t.app, Some(id)).iter().all(|a| !matches!(a, Action::IdleWarned(..))));
            let acts = t.run(400.0);
            assert_eq!(acts.iter().filter(|a| matches!(a, Action::IdleWarned(i, 4) if *i == id)).count(), 1, "{acts:?}");
            assert!(t.text().contains("28 minutes") && t.text().contains("Il reste 1:5"), "{}", t.text());
            let since = board(&t).view.modal.as_ref().unwrap().1.since;
            // Le même avis, redit : confirmé de nouveau, sans rejouer son arrivée.
            s(&mut t, id).idle = Some(IdleUi { ends_in: Some(60), of: 118, ..quiet(4, true) });
            let acts = t.run(100.0);
            assert_eq!(acts.iter().filter(|a| matches!(a, Action::IdleWarned(..))).count(), 1);
            assert!(board(&t).view.modal.as_ref().unwrap().1.since == since && t.text().contains("Il reste 1:00") || t.text().contains("0:59"));
            let acts = key(&mut t, Key::Enter);
            assert!(acts.iter().any(|a| matches!(a, Action::Stay(i) if *i == id)), "{layout:?} : {acts:?}");
            t.run(600.0);
            assert!(!t.c.ui.shown() && !t.c.ui.holds_input());
            // Un enregistrement tient la session : rien ne se décompte.
            s(&mut t, id).idle = Some(IdleUi { ends_in: None, ..quiet(5, true) });
            t.run(400.0);
            assert!(!t.text().contains("Il reste"));
        }
    }

    #[test]
    fn une_session_derriere_se_dit_sur_celle_que_l_on_regarde() {
        let (mut t, a) = playing(Layout::Desktop);
        let b = t.app.new_session_id();
        let mut other = SessionUi::new(b, "b", "Bureau", Profile::Jeu, false, false, 1);
        (other.phase, other.opened_at, other.idle) = (Phase::Streaming, Some(Instant::now()), Some(quiet(9, false)));
        t.app.sessions.push(other);
        assert_eq!(t.app.active_id(), Some(a));
        let acts = t.run(400.0);
        assert!(t.text().contains("PC du salon : vous êtes toujours là") && !t.has("[data-a=part]"), "{}", t.text());
        assert!(acts.iter().any(|x| matches!(x, Action::IdleWarned(i, 9) if *i == b)), "{acts:?}");
        let acts = t.choose("[data-a=reste]");
        assert!(acts.iter().any(|x| matches!(x, Action::Stay(i) if *i == b)), "{acts:?}");
        // L'app est derrière : le système le dit, une fois par envoi.
        s(&mut t, b).idle = Some(quiet(9, false));
        let acts = idle_behind(&mut t.app);
        assert!(matches!(&acts[..], [Action::Notify { session, idle: 9, title, .. }] if *session == b && title.starts_with("PC du salon")), "{acts:?}");
        assert!(idle_behind(&mut t.app).is_empty());
    }

    #[test]
    fn la_fin_d_une_session_inactive_n_est_pas_une_panne() {
        let (mut t, id) = playing(Layout::Desktop);
        let text = "Session fermée après 30 minutes sans activité.";
        s(&mut t, id).idle_end = Some(IdleEndUi { text: text.into(), come_back: Some("Revenir".into()) });
        s(&mut t, id).phase = Phase::Ended { error: Some(text.into()) };
        t.run(600.0);
        assert!(t.text().contains("Session fermée après 30 minutes") && t.text().contains("Revenir") && !t.has("[data-a=journal]"), "{}", t.text());
        let acts = t.choose("[data-a=relier]");
        assert!(acts.iter().any(|a| matches!(a, Action::Connect { host, .. } if host == "a")), "{acts:?}");
        // Un ordinateur prêté est rendu : on ne peut que fermer.
        let mut t = Test::new(Layout::Tv);
        let id = t.app.new_session_id();
        t.app.open_session(SessionUi::borrower(id, "code:1", BorrowSessionUi::new("Camille", "PC", None, BorrowSource::Code { attempt: 1 })));
        s(&mut t, id).idle_end = Some(IdleEndUi { text: "L'ordinateur est rendu à Camille.".into(), come_back: None });
        s(&mut t, id).phase = Phase::Ended { error: Some("L'ordinateur est rendu à Camille.".into()) };
        t.run(600.0);
        assert!(t.text().contains("rendu à Camille") && !t.has("[data-a=relier]") && t.has("[data-a=accueil]"), "{}", t.text());
        // Un invité qui regardait redemande à regarder.
        let (mut t, id) = playing(Layout::Desktop);
        s(&mut t, id).guest = Some(GuestUi { watch: Some(WatchUi { host: "a".into(), ..Default::default() }), ..guest(ShareRole::Spectator) });
        s(&mut t, id).idle_end = Some(IdleEndUi { text: text.into(), come_back: Some("Revenir".into()) });
        s(&mut t, id).phase = Phase::Ended { error: Some(text.into()) };
        t.run(600.0);
        let acts = t.choose("[data-a=relier]");
        assert!(acts.iter().any(|a| matches!(a, Action::Watch { host } if host == "a")), "{acts:?}");
    }

    #[test]
    fn une_partie_sur_console_a_ses_commandes() {
        let (mut t, _) = playing(Layout::Desktop);
        t.app.sessions.clear();
        t.app.active = None;
        t.app.go(Screen::Home);
        t.run(1500.0);
        t.app.store.ps_consoles.push(serde_json::from_value(serde_json::json!({ "host_id": "AA", "name": "PS5 du salon", "model": "PS5" })).unwrap());
        let id = t.app.new_session_id();
        let mut one = SessionUi::new(id, "ps:AA", "PS5 du salon", Profile::Jeu, false, false, 1);
        one.console = Some(crate::ps::PsSessionUi { host_id: "AA".into(), fps: 59.8, mbps: 14.2, ..Default::default() });
        t.app.open_session(one);
        t.app.go(Screen::Session);
        t.run(300.0);
        image(&mut t, id);
        let c = board(&t).session.console.clone().unwrap();
        assert!(c.model == "PS5" && c.fps == 60 && !c.pad);
        assert!(matches!(&send(&mut t, Command::CaptureMouse(true))[..], [Action::ToggleMouse(_)]));
        let acts = send(&mut t, Command::ConsoleDefinition(2));
        assert!(matches!(&acts[..], [Action::Save, Action::Ps(crate::ps::PsAction::Changed { .. })]), "{acts:?}");
        for c in [Command::ConsoleRate(1), Command::ConsoleFormat(1), Command::ConsoleRumble(40), Command::ConsoleTriggers(60)] { send(&mut t, c); }
        let k = &t.app.store.ps_consoles[0].settings;
        assert_eq!((k.resolution.as_str(), k.fps, k.codec.as_str(), k.rumble, k.triggers), ("p720", 30, "h264", 40, 60));
        // Son clavier est ouvert : ce que l'on tape se lit jusqu'à ce qu'il se ferme.
        s(&mut t, id).console.as_mut().unwrap().keyboard = Some("bonjour".into());
        t.run(8000.0);
        assert!(t.text().contains("bonjour") && !t.c.ui.holds_input(), "{}", t.text());
        s(&mut t, id).console.as_mut().unwrap().keyboard = None;
        t.run(500.0);
        assert!(!t.c.ui.shown());
        s(&mut t, id).console.as_mut().unwrap().protected = true;
        t.run(50.0);
        assert!(t.has(".ks-mur"));
        assert!(send(&mut t, Command::ConsoleRest).iter().any(|a| matches!(a, Action::Ps(crate::ps::PsAction::Rest(_)))));
    }

    #[test]
    fn ce_que_dit_la_barre_vient_de_l_app() {
        let (mut t, id) = playing(Layout::Tv);
        t.app.pads.push(PadInfo { name: "DualSense".into(), ..Default::default() });
        t.app.live.get_mut("a").unwrap().pads_unavailable = true;
        let st = crate::app::Stats { latency_ms: Some(8.4), fps: 119.6, mbps: 61.2, decoder: "VA-API HEVC".into(), mode: "2560 × 1440".into(), history: vec![8.0, 8.4], stages: [Some(1.0); 6], aim: Some((50, 90, true)), measured: Some(98.0), session_lost: (3, 40), rtt_ms: Some(2.5), ..Default::default() };
        s(&mut t, id).stats = Some(st);
        t.c.live.slowing = kybernow_ui::appli::session::Slowing::WEAK;
        t.run(50.0);
        let c = &board(&t).session;
        assert_eq!((c.image.codec, c.image.size, c.image.fps, c.image.now, c.image.aim, c.image.bitrate, c.link), (Codec::Hevc, (2560, 1440), 120, 61, 50, 90, Link::Weak));
        assert_eq!((c.stats.lost_frames, c.stats.lost_packets, c.stats.steps[0], c.controls.pads.len(), c.controls.pads_refused), (3, 40, 1.0, 1, true));
        assert!(t.text().contains("Le réseau ralentit"), "{}", t.text());
    }

    /// « Manette vue par les jeux » : le choix du panneau vaut tout de suite et se garde ; ce qui marche vient du cœur, et rien
    /// ne se promet quand l'ordinateur ne dit rien.
    #[test]
    fn la_manette_que_voient_les_jeux() {
        let (mut t, id) = playing(Layout::Desktop);
        t.app.pads = vec![crate::app::PadInfo { slot: 0, name: "DualSense".into(), rumble: true, trigger_rumble: true, buttons: 0, axes: [0; 6], battery: None, motors: (0.0, 0.0) }];
        let pad = |t: &mut Test| { t.run(64.0); board(t).session.controls.pads[0].clone() };
        assert!(pad(&mut t).features.is_empty(), "l'ordinateur n'a rien dit");
        s(&mut t, id).pads_report = serde_json::json!({ "pads": [{ "id": 0, "seen": "dualsense", "features": [{ "key": "touchpad", "works": true, "why": null }, { "key": "adaptiveTriggers", "works": false, "why": "computer" }] }] });
        let p = pad(&mut t);
        assert_eq!((p.seen, p.features.iter().map(|f| f.1).collect::<Vec<_>>()), (0, vec![true, false, true]));
        for (seen, k) in [(2, "xbox"), (1, "dualsense"), (0, "auto")] {
            assert!(send(&mut t, Command::PadSeen { pad: 0, seen }).contains(&Action::Save));
            assert_eq!((s(&mut t, id).pads_seen, settings(&t).pads_seen(), pad(&mut t).seen), (k, k, seen));
        }
    }
}
