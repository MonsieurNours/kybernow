//! Les commandes en session de la 0.90 (docs/link-ui.md, « Session ») : ce que l'app sait devient une [`Session`], ce que la
//! personne choisit redevient les actions de l'app (façade de Linux : `apps/linux/src/crystal_session.rs`). Rien n'est donné
//! tant que rien ne change : tout fermé, la vidéo est seule. L'état reste à l'app ; [`Flow`] garde seulement ce qui a déjà été
//! dit ou montré. Une partie sur une console a encore sa barre d'avant.

use std::time::{Duration, Instant};

use kybernow_rules::limits::{Device, clamp_manual_mbps, manual_mbps};
use kybernow_ui::appli::session::{Command, note};
use kybernow_ui::appli::{LoanAsk, Order, Ui};
use kybernow_ui::lend::LendRequestUi;
use kybernow_ui::textes::{tx, txv};
use kybernow_ui::vues::manette::Pad as Kind;
use kybernow_ui::vues::pret::{Loan, View};
use kybernow_ui::vues::session::{Codec, Computer, Controls, Guest, Image, Link, Modal, Pad, Qr, Reply, Restart, Right, Role, SIZES, Said, Session, Share, Sound, Stats, Still, Toast, Tone};

use crate::app::{Action, App, HdrUi, LEND_DURATIONS, LendAvail, LendNoticeKind, LendOp, LendSteam, Phase, Screen, SessionUi, ShareAvail, ShareOp, ShareQuality, ShareRole, Target};
use crate::i18n::tr;
use crate::model::{Host, Profile, now_secs};

const AUDIO: [&str; 5] = ["auto", "stereo", "dolby", "surround", "computer"];
const QUALITIES: [ShareQuality; 5] = [ShareQuality::Auto, ShareQuality::Host, ShareQuality::P2160_60, ShareQuality::P1080_60, ShareQuality::P720_30];
/// Les profils, dans l'ordre des écrans.
pub const PROFILES: [Profile; 4] = [Profile::Jeu, Profile::Bureau, Profile::Max, Profile::Auto];

/// Un curseur que l'on tire ne demande rien à l'ordinateur avant de s'arrêter.
const SETTLES: f64 = 250.0;
/// Une coupure plus courte se rattrape sans rien demander.
const CUT: Duration = Duration::from_millis(1000);
/// La Station ne dit pas quand une demande est arrivée : deux minutes, depuis qu'on la voit.
const REQUEST: u64 = 120;

#[derive(Default)]
pub struct Flow {
    /// La session suivie, par l'heure de son début.
    of: Option<Instant>,
    given: Option<Session>,
    /// Une commande vient de partir : ce que l'écran montre est à confirmer par l'app.
    fresh: bool,
    notice: Option<Instant>,
    reminder: Option<Instant>,
    arrives: Option<f64>,
    network: Option<Instant>,
    lost: Option<Instant>,
    slowing: kybernow_ui::appli::session::Slowing,
    /// Le conseil du mode jeu a été dit, à la première ouverture du menu.
    advised: bool,
    /// Le débit choisi au curseur, et quand il ne bougera plus.
    bitrate: Option<(u32, f64)>,
    /// « Sur mesure » est choisi, même à la taille de l'écran.
    custom: bool,
    qr: [(String, Option<Qr>); 2],
    /// La demande de prêt affichée, et celles qui ont leur réponse.
    asked: Option<LendRequestUi>,
    answered: Vec<String>,
    /// La réponse en route, et ce qu'Admin a dit de celle qui n'est pas partie.
    sent: Option<String>,
    unsent: Option<(String, String)>,
    /// « Créneau annulé » se lit encore, jusque-là.
    cancelled: Option<f64>,
    /// La demande d'un autre appareil déjà montrée ici ; la liste des appareils prêts se demande.
    near: Option<String>,
    looks: bool,
    /// L'ordinateur à rejoindre de nouveau, dès que la session d'avant a fini.
    again: Option<String>,
}

impl Flow {
    /// Quelque chose arrivera sans que l'app change : un avis à venir, une coupure qui dure, un curseur lâché.
    pub fn waits(&self) -> bool {
        self.arrives.is_some() || self.lost.is_some() || self.bitrate.is_some() || self.again.is_some()
    }
}

fn at(l: &[&str], v: &str) -> usize {
    l.iter().position(|x| *x == v).unwrap_or(0)
}

/// Deux textes qui se lisent pareil : le cœur et les écrans n'écrivent pas l'apostrophe ni les espaces de la même façon.
fn same(a: &str, b: &str) -> bool {
    let f = |t: &str| t.trim_end_matches('.').chars().map(|c| match c { '’' => '\'', '\u{a0}' | '\u{202f}' => ' ', c => c }).collect::<String>();
    f(a) == f(b)
}

/// L'image est là, et la session n'est pas finie : ses commandes existent.
pub fn live(s: &SessionUi) -> bool {
    s.ps.is_none() && s.streamed && !matches!(s.phase, Phase::Ending | Phase::Ended { .. })
}

// MARK: Ce que l'app sait

/// Les voies que ce téléviseur sait sortir, dans l'ordre de [`AUDIO`].
pub fn channels() -> Vec<String> {
    ["Auto", tr("Stéréo", "Stereo"), "5.1 Dolby", "5.1 PCM", tr("Sur l'ordinateur", "On the computer")].map(String::from).to_vec()
}

/// Pourquoi l'AV1 ne se peut pas ici.
pub fn av1_refused(app: &App, h: &Host) -> Option<String> {
    if !app.tv.av1 { return Some(tx("settings.tv.thisTvCantDecodeAv1").into()) }
    if !h.av1 { return Some(tx("session.formatRefused.thisComputerCannotEncodeAv1").into()) }
    // Les LG le montrent à 60 images par seconde au plus.
    (app.session_mode(h).2 > 60).then(|| tr("AV1 jusqu'à 60 Hz sur les téléviseurs LG.", "AV1 up to 60 Hz on LG TVs.").into())
}

/// Combien de réglages s'écartent du profil.
pub fn changes(h: &Host) -> usize {
    let s = &h.settings;
    (s.codec != "auto") as usize + (s.mbps != 0) as usize + !s.transport.is_empty() as usize
}

pub fn profile_index(p: Profile) -> usize {
    PROFILES.iter().position(|x| *x == p).unwrap_or(0)
}

pub fn max_mbps() -> u32 {
    manual_mbps(Device::LgTv, false).1
}

fn codec(s: &SessionUi, app: &App) -> Codec {
    let seen = s.stats.as_ref().and_then(|t| Codec::ALL.into_iter().find(|c| c.name() == t.codec));
    seen.or_else(|| Codec::of(app.store.host(&s.host).map_or("hevc", |h| app.codec_for(h)))).unwrap_or_default()
}

/// « 2560 × 1440 »
fn size_of(mode: &str) -> Option<(u32, u32)> {
    let mut n = mode.split('×').map(|p| p.chars().filter(char::is_ascii_digit).collect::<String>().parse::<u32>());
    Some((n.next()?.ok()?, n.next()?.ok()?))
}

/// Le conseil du mode jeu de la télé, que l'app ne peut pas changer elle-même.
pub fn game_mode_advice() -> &'static str {
    tr(
        "Pour la latence la plus basse : bouton Réglages de la Magic Remote › Image › Mode › Optimiseur de jeu. L'app ne peut pas le changer elle-même.",
        "For the lowest latency: Magic Remote Settings button › Picture › Mode › Game Optimizer. The app cannot change it itself.",
    )
}

fn image(app: &App, s: &SessionUi, flow: &Flow) -> Image {
    let none = crate::app::Stats::default();
    let st = s.stats.as_ref().unwrap_or(&none);
    let hdr = st.hdr || s.stats.is_none() && s.hdr.is_some_and(|u| u.lit());
    let size = size_of(&st.mode).filter(|z| z.0 > 0).unwrap_or((1920, 1080));
    let screen = app.tv.panel;
    let i = Image {
        codec: codec(s, app),
        colours: if hdr { 2 } else { 0 },
        now: st.mbps.round() as u32,
        aim: st.aim.map_or(0, |a| a.0),
        size,
        fps: st.fps.round() as u32,
        screen,
        smaller: size.0 < screen.0 && size.1 < screen.1,
        restarting: if matches!(s.phase, Phase::Streaming | Phase::Reconnecting { .. }) { Restart::No } else { Restart::Now },
        quality: s.guest.as_ref().and_then(|g| QUALITIES.iter().position(|q| *q == g.quality)).unwrap_or(0),
        absent: vec![Codec::PyroWave],
        // Ni texte net, que la télé ne décode pas, ni HDR sur un écran qui n'en a pas.
        colours_absent: if s.hdr.is_some() { vec![1] } else { vec![1, 2] },
        ..Image::default()
    };
    let Some(h) = app.store.host(&s.host).filter(|_| !s.visitor()) else { return i };
    let set = &h.settings;
    Image {
        profile: profile_index(s.profile),
        changed: changes(h),
        chosen: Codec::of(&set.codec),
        auto: Codec::of(app.codec_for(h)).unwrap_or_default(),
        refused: av1_refused(app, h).map(|w| (Codec::Av1, w)).into_iter().collect(),
        // Ce qui est choisi, même si l'image ne l'a pas encore : elle se relance.
        colours: s.hdr.map_or(i.colours, |u| if u.lit() { 2 } else { 0 }),
        colours_refused: s.hdr.and_then(|u| u.reason).map(|r| (2, r.text().to_string())).into_iter().collect(),
        tested: set.auto_brief().is_some(),
        bitrate: flow.bitrate.map(|b| b.0).or((set.mbps > 0).then_some(set.mbps)).or(st.aim.map(|a| a.1)).unwrap_or_else(|| st.mbps.round().max(5.0) as u32).min(max_mbps()),
        by_hand: flow.bitrate.map_or(set.mbps, |b| b.0) > 0,
        max_bitrate: max_mbps(),
        adaptive: set.adaptive,
        definition: if set.resolution == 0 && !flow.custom { 0 } else { 2 },
        custom: SIZES.iter().position(|z| z.1 == set.resolution).unwrap_or(SIZES.len()),
        // Une autre fréquence, choisie dans les réglages : aucune des trois n'est cochée.
        rate: match set.fps { 0 => 0, 60 => 1, 30 => 2, _ => 3 },
        light: Some(s.light),
        tip: s.game_hint.then(|| [tr("Mode jeu de la télé", "TV game mode"), game_mode_advice(), tr("Ne plus le dire", "Don't remind me"), "modejeu"].map(String::from)),
        ..i
    }
}

fn sound(app: &App, s: &SessionUi) -> Sound {
    Sound {
        channels: app.store.host(&s.host).filter(|_| !s.visitor()).map_or(0, |h| at(&AUDIO, &h.settings.audio)),
        muted: s.muted,
        // Chez quelqu'un d'autre, le son est toujours en stéréo.
        names: if s.visitor() { channels()[1..2].to_vec() } else { channels() },
        title: Some(tx("session.common.sound").into()),
        ..Sound::default()
    }
}

fn controls(app: &App, s: &SessionUi) -> Controls {
    Controls {
        no_pen: true,
        no_text: true,
        no_keys: !s.keyboard_mouse(),
        pads: app.pads.iter().map(|p| Pad { name: p.name.clone(), seen: kybernow_ui::pad_view::at(s.pads_seen), xbox: Kind::of(&p.name, 0) == Kind::Xbox && kybernow_ui::pad_view::as_xbox(&s.pads_report, p.slot as u32).unwrap_or(s.pads_seen != "dualsense"), features: kybernow_ui::pad_view::features(&s.pads_report, p.slot as u32) }).collect(),
        pads_refused: app.live.get(&s.host).is_some_and(|l| l.pads_unavailable),
        rumble: !s.no_rumble,
        remote: true,
        remote_mouse: s.remote_mouse,
        pad_mouse: s.pad_mouse,
        mac: app.session_mac(),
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
    let mut h = Share { refused: app.share_avail().filter(|a| *a != ShareAvail::Available).and_then(ShareAvail::text).map(Into::into), note: s.share_error.clone(), silent: true, ..Share::default() };
    if let Some(v) = &s.share {
        h.code = v.code.clone();
        h.waits = v.relay_wait_text().filter(|_| v.relay_preparing()).map(Into::into);
        h.qr = (!v.relay_preparing()).then(|| qr(&mut flow.qr[0], &v.link)).flatten();
        let full = v.full() && !v.requests().is_empty();
        h.note = line([s.share_error.as_deref(), v.relay_wait_text().or(v.relay_down_text()), full.then(|| tr("Quatre invités au plus.", "Four guests at most."))]);
        h.request = v.requests().first().map(|(_, g)| (g.name.clone(), g.request_meta()));
        h.guests = v.accepted().iter().map(|(_, g)| Guest { name: g.name.clone(), pad: g.role.pads(), keyboard: g.role.kbm(), about: g.meta(now_secs() as i64) }).collect();
        h.refused = None;
    }
    h.lend_refused = app.lend_avail().filter(|a| *a != LendAvail::Available).and_then(LendAvail::text).map(Into::into);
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

/// Qui regarde un ordinateur à plusieurs écrans choisit celui qu'il voit. Un téléviseur n'ouvre qu'une session.
fn computer(app: &App, s: &SessionUi) -> Computer {
    let Some(w) = s.watch().filter(|w| w.menu) else {
        // « Ajouter un écran » : face à une Station qui le permet pendant une session.
        let mut c = Computer::default();
        if !s.visitor() { kybernow_ui::near::fill(&app.near, &s.host, app.live.get(&s.host).map(|l| l.near).unwrap_or_default(), app.tv.panel, 1, &mut c) }
        return c;
    };
    // Les libellés de la Station disent la taille après le nom : « Écran 1 — 3840 × 2160 ».
    let size = |l: &str| l.rsplit('—').next().and_then(size_of).unwrap_or((0, 0));
    Computer { guest_chooses: true, displays: w.screens.iter().map(|x| size(&x.1)).collect(), shown: w.screens.iter().position(|x| x.0 == w.display).unwrap_or(0), ..Computer::default() }
}

fn stats(s: &SessionUi) -> Stats {
    let Some(t) = &s.stats else { return Stats::default() };
    let mut more = Vec::new();
    if s.via_relay() && !same(s.path().label(), tx("session.common.viaTheRelay")) { more.push((tx("session.statistics.connection").to_string(), s.path().label().to_string())) }
    if let Some(p) = t.measured { more.push((tx("session.statistics.measurements").to_string(), format!("{:.0}{}", p, tr("\u{a0}% des images", "% of frames")))) }
    Stats {
        steps: t.path.map(|v| v.unwrap_or(-1.0)),
        latency: t.history.clone(),
        bitrate: t.bitrate_history.clone(),
        round_trip: s.route.and_then(|r| r.total_ms()).filter(|_| s.via_relay()).or(t.rtt_ms).unwrap_or(0.0),
        lost_frames: t.session_lost.0.min(u32::MAX.into()) as u32,
        lost_packets: t.session_lost.1.min(u32::MAX.into()) as u32,
        keyframes: t.session_keys.min(u32::MAX.into()) as u32,
        more,
        ..Stats::default()
    }
}

fn question(s: &SessionUi, flow: &mut Flow) -> Option<Modal> {
    if matches!(s.phase, Phase::Reconnecting { .. }) {
        // Le cœur réessaie sans attendre : il n'y a pas d'essai à venir à compter.
        return (flow.lost.get_or_insert_with(Instant::now).elapsed() >= CUT).then_some(Modal::Lost(0));
    }
    flow.lost = None;
    let i = s.idle.as_ref()?;
    let secs = i.secs();
    let said = Said { title: i.title.clone(), text: i.text.clone(), stay: i.stay.clone(), left: if secs.is_some() { i.left.clone() } else { String::new() }, away: false };
    Some(Modal::Still(Still { minutes: 0, left: secs.unwrap_or(0) as u32, of: i.of.max(1) as u32, said: Some(said) }))
}

/// Tout ce que l'app sait de cette session.
fn build(app: &App, s: &SessionUi, flow: &mut Flow) -> Session {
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
        relay: s.via_relay() && s.path() != crate::app::PathKind::DirectAway,
        away: s.via_relay(),
        direct: app.store.host(&s.host).is_some_and(|h| h.settings.direct),
        direct_said: s.direct.clone().filter(|_| !s.visitor()),
        pad: !app.pads.is_empty() && app.store.host(&s.host).is_none_or(|h| h.settings.combo),
        image: image(app, s, flow),
        sound: sound(app, s),
        controls: controls(app, s),
        share: if s.visitor() { Share::default() } else { share(app, s, flow) },
        computer: computer(app, s),
        stats: stats(s),
        recording: s.recording.as_ref().filter(|r| r.active).map(|r| r.secs() as u32),
        pinned: s.show_stats,
        full_screen: true,
        question: question(s, flow),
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
    if flow.of != Some(s.started) {
        *flow = Flow { again: flow.again.take(), of: Some(s.started), notice: s.notice.as_ref().map(|n| n.1), ..Flow::default() };
        ui.board = None;
    }
    if !live(s) || !ui.in_session() {
        if let Some(b) = &mut ui.board { b.close() }
        return;
    }
    let mut n = build(app, s, flow);
    if let Some(b) = &ui.board {
        // Une demande à Admin est en route : ce que la personne vient de choisir reste montré jusqu'à la réponse.
        let shown = &b.session;
        if s.share_busy {
            (n.share.code, n.share.qr, n.share.request, n.share.guests) = (shown.share.code.clone(), shown.share.qr.clone(), shown.share.request.clone(), shown.share.guests.clone());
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
        if !requests && !loans { say(ui, if t == crate::app::pads_unavailable_notice() { "pad" } else { "" }, t) }
    }
    if let Some((_, w)) = s.reminder.as_ref().filter(|r| flow.reminder != Some(r.1)) {
        flow.reminder = Some(*w);
        flow.arrives = Some(now + 1000.0);
    }
    if flow.arrives.is_some_and(|t| t <= now) {
        flow.arrives = None;
        if let Some(b) = ui.board.as_mut().filter(|b| b.view.toast.is_none()) { b.arrival(None) }
    }
    let Some(b) = &mut ui.board else { return };
    b.near_notice(kybernow_ui::near::notice(&app.near, &s.host).filter(|_| !s.visitor()), &mut flow.near);
    if s.auto_banner.is_some() && s.auto_banner != flow.network {
        let replies = vec![Reply { text: crate::autotest::again().into(), act: "app", value: "test".into(), main: true }];
        b.toast(Toast { title: crate::autotest::other_network().into(), replies, tone: Tone::Plain, ..note("auto", crate::autotest::other_network_text().into()) }, f64::from(crate::autotest::BANNER_SECONDS) * 1000.0);
    }
    // Répondu d'une touche de la télécommande : l'avis s'en va.
    if flow.network.is_some() && s.auto_banner.is_none() && same(b.told_now(), crate::autotest::other_network()) { b.quiet() }
    flow.network = s.auto_banner;
    // La première fois que le menu s'ouvre : le mode de la télé, que l'app ne change pas elle-même.
    let advice = b.told_now() == game_mode_advice();
    // Un panneau s'ouvre : l'avis lui laisse la place.
    if advice && b.view.pan.is_some() { b.quiet() }
    if s.game_hint && b.view.open && b.view.pan.is_none() && !std::mem::replace(&mut flow.advised, true) {
        b.toast(note("aide", game_mode_advice().into()), 9000.0);
    }
}

/// Un prêt se dit par-dessus la session : une demande ou un créneau à l'hôte, la reprise à l'ami.
fn lending(ui: &mut Ui, app: &App, s: &SessionUi, flow: &mut Flow) {
    let now = now_secs();
    let ends = |ui: &Ui, left: u64| Some(ui.now() + left as f64 * 1000.0);
    if let Some(b) = &s.borrow {
        let Some(at) = b.notice else { return };
        if ui.loan_view() != Some(View::Playing) {
            let ends = ends(ui, at.saturating_sub(now));
            ui.show_loan(View::Playing, Loan { host: b.host.clone(), computer: b.computer.clone(), notice: true, told: s.notice.as_ref().map(|n| n.0.clone()), ends, ..Loan::default() });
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
    let steam = || txv(&format!("settings.lend.steamT.{}", (r.steam == LendSteam::Host) as usize), &[("a", &r.name)]);
    let l = Loan { request: r.id.clone(), friend: r.name.clone(), from: r.meta(), told: (!r.slot).then(steam), ends, ..crate::crystal_lend::of_host(app, h) };
    (flow.asked, flow.cancelled) = (Some(r.clone()), None);
    ui.show_loan(if r.slot { View::NoticeSlot } else { View::NoticeRequest }, l);
}

/// L'app apprend ce que l'écran tient, et ce qu'elle doit faire maintenant : un débit qui ne bouge plus, un avis affiché.
pub fn put(ui: &mut Ui, app: &mut App, flow: &mut Flow) -> Vec<Action> {
    let Some(s) = app.session.as_mut() else {
        ui.orders.extend(flow.again.take().map(|machine| Order::Connect { machine, title: None }));
        *flow = Flow::default();
        return Vec::new();
    };
    if s.ps.is_some() { return Vec::new() }
    if std::mem::take(&mut s.menu_asked) { ui.toggle_menu() }
    let here = ui.in_session() && ui.board.is_some() && live(s);
    let held = here && ui.holds_input();
    let mut acts = Vec::new();
    let looks = here && ui.board.as_ref().is_some_and(|b| b.view.open && b.view.sub.is_some());
    if std::mem::replace(&mut flow.looks, looks) != looks { acts.push(Action::NearLook(looks)) }
    // Ce qui est tenu se relâche chez l'ordinateur, une fois, à l'ouverture.
    if held && !s.held { acts.push(Action::ReleaseAll) }
    s.held = held;
    // L'avis est à l'écran depuis l'image d'avant : le cœur peut compter.
    let shown = here && ui.board.as_ref().and_then(|b| b.view.modal.as_ref()).is_some_and(|(m, mv)| matches!(m, Modal::Still(_)) && !mv.closing && mv.since < ui.now());
    if shown && let Some(i) = s.idle.as_mut().filter(|i| !i.warned) {
        i.warned = true;
        acts.push(Action::IdleWarned(i.id));
    }
    let host = s.host.clone();
    if let Some((v, _)) = flow.bitrate.filter(|b| b.1 <= ui.now()) {
        flow.bitrate = None;
        if let Some(h) = app.store.host_mut(&host) { h.settings.mbps = v }
        acts.extend(relaunch(app));
    }
    acts
}

// MARK: Ce que la personne demande

/// Les réglages de l'ordinateur viennent de changer : l'image les prend.
fn relaunch(app: &App) -> Vec<Action> {
    app.session.as_ref().map(|s| vec![Action::SetProfile(s.profile), Action::Save]).unwrap_or_default()
}

/// Les touches envoyées, d'après leur nom à l'écran.
fn keys(k: &str) -> &'static [u16] {
    let pc = ["cad", "win", "tab", "imp", "d", "l", "f4", "esc", "gest", "f11"].iter().position(|x| *x == k);
    let mac = ["m1", "m2", "m3", "m4", "m5"].iter().position(|x| *x == k);
    pc.and_then(|i| crate::app::SHORTCUTS.get(i)).or_else(|| mac.and_then(|i| crate::app::MAC_SHORTCUTS.get(i))).map_or(&[], |s| s.keys)
}

/// Une réponse à un avis du prêt posé sur la session.
fn loan(ui: &mut Ui, app: &mut App, a: &LoanAsk, flow: &mut Flow) -> Option<Vec<Action>> {
    let accept = match a { LoanAsk::Accept => Some(true), LoanAsk::Decline | LoanAsk::NotThisTime => Some(false), LoanAsk::SlotSeen | LoanAsk::Close => None, _ => return None };
    if accept.is_none() && flow.cancelled.take().is_some() { return Some(Vec::new()) }
    let r = flow.asked.clone()?;
    let Some(yes) = accept else {
        flow.asked = None;
        ui.leave_loan();
        flow.answered.push(r.id);
        return Some(Vec::new());
    };
    let acts = app.lend_op(LendOp::Answer(r.id.clone(), yes, r.steam));
    if !acts.is_empty() { (flow.sent, flow.unsent) = (Some(r.id), None) }
    Some(acts)
}

/// Ce que l'écran demande pour la session ; `None` : ce n'est pas pour elle.
pub fn obey(ui: &mut Ui, app: &mut App, o: &Order, flow: &mut Flow) -> Option<Vec<Action>> {
    if app.session.as_ref().is_none_or(|s| s.ps.is_some()) { return None }
    let c = match o {
        Order::Session(c) => c.clone(),
        Order::Lend(a) if ui.in_session() => return loan(ui, app, a, flow),
        _ => return None,
    };
    flow.fresh = true;
    let mut acts = command(ui, app, c, flow);
    // Un geste sur la barre ne passe pas par l'ordinateur : il compte quand même comme une présence.
    acts.push(Action::Stay);
    Some(acts)
}

fn command(ui: &mut Ui, app: &mut App, c: Command, flow: &mut Flow) -> Vec<Action> {
    use Command as C;
    let Some(s) = app.session.as_ref() else { return Vec::new() };
    let (host, visitor, kbm) = (s.host.clone(), s.visitor(), s.keyboard_mouse());
    // Un réglage de cet ordinateur ; quelqu'un d'autre n'en a pas.
    macro_rules! set {
        (|$h:ident| $e:expr) => {
            match app.store.host_mut(&host).filter(|_| !visitor) { Some(x) => { let $h = &mut x.settings; $e; true } None => false }
        };
    }
    macro_rules! session {
        (|$s:ident| $e:expr) => { if let Some($s) = app.session.as_mut() { $e } };
    }
    match c {
        C::Leave { give_back: true } => vec![Action::GiveBack],
        C::Leave { .. } | C::Home => vec![Action::Disconnect],
        // Reprendre du début : la demande attend que la session d'avant ait fini.
        C::Retry | C::TakeOver => {
            if visitor { return Vec::new() }
            flow.again = Some(host);
            vec![Action::Disconnect]
        }
        C::Stay => {
            session!(|s| s.idle = None);
            vec![Action::Stay]
        }

        // Image
        C::Profile(p) => {
            let p = PROFILES[p.min(3)];
            if visitor { return Vec::new() }
            flow.bitrate = None;
            // Auto sans résultat gardé : le décodeur montre l'image, le test attend la fin de la session.
            if p == Profile::Auto && app.store.host(&host).is_none_or(|h| h.settings.auto_brief().is_none()) {
                app.auto_after = Some(host);
                return Vec::new();
            }
            session!(|s| (s.profile, s.light) = (p, false));
            pick_profile(app, &host, p);
            relaunch(app)
        }
        C::BackToProfile => {
            flow.bitrate = None;
            let Some(p) = app.store.host(&host).map(|h| h.settings.profile).filter(|_| !visitor) else { return Vec::new() };
            pick_profile(app, &host, p);
            relaunch(app)
        }
        C::Format(f) if f.is_none_or(|f| f != Codec::PyroWave) => if set!(|h| h.codec = f.map_or("auto", Codec::id).into()) { relaunch(app) } else { Vec::new() },
        C::Colours(v) => {
            let on = v == 2;
            let Some(u) = app.session.as_ref().and_then(|s| s.hdr) else { return Vec::new() };
            if on && let Some(r) = u.reason {
                say(ui, "", r.text());
                return Vec::new();
            }
            if u.on == on { return Vec::new() }
            session!(|s| s.hdr = Some(HdrUi { on, reason: u.reason }));
            // Le même choix que dans les réglages : gardé pour cet ordinateur, ou pour celui que l'on emprunte.
            if !set!(|h| h.hdr = on) && let Some(b) = app.store.borrowed.iter_mut().find(|b| b.id == host) { b.hdr = on }
            vec![Action::SetHdr(on), Action::Save]
        }
        C::Bitrate(0) => {
            flow.bitrate = None;
            if set!(|h| h.mbps = 0) { relaunch(app) } else { Vec::new() }
        }
        C::Bitrate(v) => {
            if !visitor { flow.bitrate = Some((clamp_manual_mbps(v, Device::LgTv, false), ui.now() + SETTLES)) }
            Vec::new()
        }
        C::Adaptive(v) => if set!(|h| h.adaptive = v) { relaunch(app) } else { Vec::new() },
        C::Definition(_) | C::CustomSize(_) | C::Rate(_) => {
            let done = set!(|h| match c {
                C::Definition(0) => (h.resolution, flow.custom) = (0, false),
                C::Definition(_) => {
                    flow.custom = true;
                    if !SIZES.iter().any(|z| z.1 == h.resolution) { h.resolution = 1080 }
                }
                C::CustomSize(n) => (h.resolution, flow.custom) = (SIZES[n.min(SIZES.len() - 1)].1, true),
                C::Rate(n) => h.fps = [0, 60, 30][n.min(2)],
                _ => {}
            });
            if !done { return Vec::new() }
            session!(|s| s.light = false);
            vec![Action::Light(false), Action::Save]
        }
        C::Quality(n) => app.quality_pick(QUALITIES[n.min(4)]),
        C::Lighten if app.session.as_ref().is_some_and(|s| s.guest.is_some()) => app.quality_pick(ShareQuality::P1080_60),
        C::Lighten | C::Whole if visitor => Vec::new(),
        C::Lighten | C::Whole => {
            let on = c == C::Lighten;
            session!(|s| s.light = on);
            vec![Action::Light(on)]
        }

        // Son
        C::Direct(on) => if set!(|h| h.direct = on) { vec![Action::Direct(host, on), Action::Save] } else { Vec::new() },
        C::Channels(n) => {
            let done = set!(|h| h.audio = AUDIO[n.min(4)].into());
            // Les voies se demandent au début d'une session.
            if done { say(ui, "son", tx("settings.prochaine")); vec![Action::Save] } else { Vec::new() }
        }
        C::Mute(on) => {
            session!(|s| s.muted = on);
            vec![Action::Mute(on)]
        }

        // Commandes
        C::Keys(k) if kbm => vec![Action::Shortcut(keys(k).to_vec())],
        C::RemoteMouse(on) if kbm => {
            session!(|s| s.remote_mouse = on);
            vec![Action::RemoteMouse(on)]
        }
        C::PadMouse(on) if kbm => {
            session!(|s| s.pad_mouse = on);
            vec![Action::PadMouse(on)]
        }
        // Le choix vaut pour l'ordinateur : toutes ses manettes, gardé sauf pour un invité ou un ami.
        C::PadSeen { seen, .. } => {
            let k = kybernow_ui::pad_view::of(seen);
            set!(|h| h.see_pads(k));
            session!(|s| s.pads_seen = k);
            vec![Action::Save]
        }
        C::Rumble(on) => {
            session!(|s| s.no_rumble = !on);
            Vec::new()
        }

        // Partager, prêter, enregistrer
        C::ShareCode => share_code(app),
        C::StopShare => app.share_op(ShareOp::Close),
        C::Admit(yes) => {
            let i = app.session.as_ref().and_then(|s| s.share.as_ref()).and_then(|v| v.requests().first().map(|r| r.0));
            let acts = i.map(|i| app.share_answer(i, yes)).unwrap_or_default();
            if yes && acts.is_empty() && i.is_some() { say(ui, "partage", tr("Quatre invités au plus.", "Four guests at most.")) }
            acts
        }
        C::Right { guest, pad, keyboard } => accepted(app, guest).map(|g| app.share_op(ShareOp::Role(g, ShareRole::of(pad, keyboard)))).unwrap_or_default(),
        C::Remove(n) => accepted(app, n).map(|g| app.share_op(ShareOp::Kick(g))).unwrap_or_default(),
        C::LendCode { duration, own_steam } => {
            if visitor { return Vec::new() }
            let mut acts = app.lend_op(LendOp::Code(LEND_DURATIONS[duration.min(LEND_DURATIONS.len() - 1)], if own_steam { LendSteam::Host } else { LendSteam::Friend }));
            if !acts.is_empty() && !std::mem::replace(&mut app.store.app.lend_warned, true) { acts.push(Action::Save) }
            acts
        }
        C::CancelLend => app.lend_op(LendOp::CancelCode),
        C::Record(on) => if app.session.as_ref().and_then(|s| s.recording.as_ref()).is_some_and(|r| r.active != on) { app.recording_toggle() } else { Vec::new() },

        // Ordinateur
        C::Display(n) => match app.session.as_ref().and_then(|s| s.watch()?.screens.get(n).map(|x| x.0)) {
            Some(d) => app.screen_pick(d),
            None => Vec::new(),
        },
        C::Settings => {
            if let Some(b) = &mut ui.board { b.close() }
            app.store.selected = Some(host);
            app.open_settings(false, Screen::Session);
            Vec::new()
        }
        C::OpenPads => {
            if let Some(b) = &mut ui.board { b.close() }
            app.back_to = Screen::Session;
            app.go(Screen::Gamepads);
            Vec::new()
        }
        C::Pin(on) => {
            session!(|s| s.show_stats = on);
            Vec::new()
        }
        C::Answer(a) if a.starts_with("ecran") => {
            let l = app.near.answer_notice(&host, &a);
            app.near_do(l)
        }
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
        C::Answer(a) if a == "modejeu" => app.activate(Target::HintDismiss),
        C::Answer(a) if a == "test" => app.activate(Target::AutoBannerAgain),
        // Ce qu'un téléviseur n'a pas (micro, caméra, stylet, fenêtre, plusieurs écrans, presse-papiers) : rien ne le propose.
        _ => Vec::new(),
    }
}

/// Choisit un profil : Auto reprend le résultat gardé de son test.
pub fn pick_profile(app: &mut App, id: &str, p: Profile) {
    let (panel, refresh) = (app.tv.panel, app.tv.refresh);
    let Some(h) = app.store.host_mut(id) else { return };
    match h.settings.auto.clone().filter(|_| p == Profile::Auto && h.settings.auto_brief().is_some()) {
        Some(r) => h.settings.apply_auto(r, panel, refresh),
        None => h.settings.apply(p),
    }
}

/// L'invité accepté de ce rang.
fn accepted(app: &App, n: usize) -> Option<String> {
    app.session.as_ref()?.share.as_ref()?.accepted().get(n).map(|(_, g)| g.id.clone())
}

/// « Créer un code », ou un nouveau. Tant qu'Admin n'a pas dit ce que l'ordinateur permet, la demande attend sa réponse.
fn share_code(app: &mut App) -> Vec<Action> {
    let Some(s) = app.session.as_ref() else { return Vec::new() };
    if s.share.is_some() { return app.share_op(ShareOp::NewCode) }
    if s.visitor() || s.share_busy { return Vec::new() }
    let known = app.share_avail();
    if known.is_some_and(|a| a != ShareAvail::Available) { return Vec::new() }
    let Some(s) = app.session.as_mut() else { return Vec::new() };
    (s.share_busy, s.share_error, s.share_wait) = (true, None, known.is_none());
    vec![if known.is_some() { Action::Share(ShareOp::Open) } else { Action::Poll(s.host.clone()) }]
}

#[cfg(test)]
#[path = "crystal_session_tests.rs"]
mod tests;
