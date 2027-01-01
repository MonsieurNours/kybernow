//! Captures des écrans sur l'ordinateur de développement, avec des données de
//! démonstration (comme les captures Roborazzi de l'app Android) :
//!
//!     cargo run -p kybernow-webos --no-default-features -- --preview <dossier> [fr|en]
//!
//! Une image PNG par écran, en 1920 × 1080. Les écrans de session sont posés
//! sur une fausse image d'ordinateur (le plan vidéo du téléviseur).

use std::path::Path;
use std::time::{Duration, Instant};

use tiny_skia::Pixmap;

use crate::app::{
    AddStep, App, Found, HostLive, JoinField, JoinState, MenuItem, NetKind, Online, PadInfo, PathKind, Phase, Polled, Problem, RouteUi, Screen, Section, SessionUi, Setting, ShareAvail, ShareGuest, ShareQuality, ShareRelay, ShareRole, ShareView, StationKnown, StationLive, StationOp,
    StationPhase, StationRefusal, StationUi, Stats, Target, UpdateState, HOST_SECTIONS,
};
use crate::app::{BorrowSessionUi, BorrowSource, BorrowUi, Dialog, FriendForm, InvitationForm, InviteUi, LendAvail, LendCodeUi, LendHostState, LendHostView, LendLive, LendNoticeKind, LendRequestUi, LendSlotUi, LendState, LendSteam, LinkUi};
use crate::model::{Borrowed, Host, HostSettings, LastSession, Profile, Store, WakeTarget};
use crate::ui::{self, canvas::Canvas, Assets};

fn demo_image(seed: u32) -> Pixmap {
    let (w, h) = (480u32, 270u32);
    let mut p = Pixmap::new(w, h).unwrap();
    let d = p.data_mut();
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let t = y as f32 / h as f32;
            let sky = y < h * 6 / 10;
            let (r, g, b) = if sky {
                (40.0 + 30.0 * t, 58.0 + 40.0 * t, 85.0 + 60.0 * t)
            } else {
                (34.0 + (seed % 7) as f32, 48.0 + 20.0 * (1.0 - t), 42.0)
            };
            let sun = ((x as f32 - 330.0).powi(2) + (y as f32 - 90.0).powi(2)).sqrt() < 34.0;
            let (r, g, b) = if sun { (230.0, 200.0, 150.0) } else { (r, g, b) };
            d[i] = r as u8;
            d[i + 1] = g as u8;
            d[i + 2] = b as u8;
            d[i + 3] = 255;
        }
    }
    p
}

/// La mire d'une étape du « Réglage du HDR », approchée en SDR pour les captures (sur le téléviseur, c'est une
/// image HDR du plan vidéo, `crate::mires`) : même dessin, luminances ramenées à l'écran SDR.
fn mire_preview(step: crate::mires::Step, nits: f32) -> Pixmap {
    use crate::mires::Step;
    let (w, h) = (480usize, 270usize);
    // 1 000 nits et plus : blanc ; une courbe douce en dessous ; le noir relevé pour que la croix se voie.
    let tone = |l: f32| -> u8 {
        let v = if step == Step::Black { (l / 1.0).clamp(0.0, 1.0).powf(0.35) * 0.35 } else { (l / 1000.0).clamp(0.0, 1.0).powf(1.0 / 2.2) };
        (v * 255.0).round() as u8
    };
    let mut lum = vec![0f32; w * h];
    let cross = |lum: &mut Vec<f32>, arm: usize, width: usize, v: f32| {
        let (cx, cy) = (w / 2, h / 2);
        for y in 0..h {
            for x in 0..w {
                if (y.abs_diff(cy) < width / 2 && x.abs_diff(cx) < arm) || (x.abs_diff(cx) < width / 2 && y.abs_diff(cy) < arm) {
                    lum[y * w + x] = v;
                }
            }
        }
    };
    match step {
        Step::Peak => {
            let side = 114;
            for y in (h - side) / 2..(h + side) / 2 {
                for x in (w - side) / 2..(w + side) / 2 {
                    lum[y * w + x] = 10_000.0;
                }
            }
            cross(&mut lum, 30, 9, nits);
        }
        Step::Full => {
            lum.fill(10_000.0);
            cross(&mut lum, 50, 15, nits);
        }
        Step::Black => cross(&mut lum, 50, 15, nits),
        Step::White => {
            // Le bureau : un fond, une fenêtre blanche, des lignes de texte.
            lum.fill(nits * 0.25f32.powf(2.2));
            for y in 47..222 {
                for x in 90..390 {
                    let title = y < 61;
                    let text = (75..170).contains(&y) && (y - 75) % 15 < 6 && (105..340).contains(&x);
                    let v: f32 = if title { 0.91 } else if text { 0.08 } else { 1.0 };
                    lum[y * w + x] = nits * v.powf(2.2);
                }
            }
        }
    }
    // Luminosités en tons de gris SDR, pour la capture.
    let mut p = Pixmap::new(w as u32, h as u32).unwrap();
    for (i, px) in p.data_mut().chunks_exact_mut(4).enumerate() {
        let g = if step == Step::White { ((lum[i] / nits.max(1.0)).powf(1.0 / 2.2) * 255.0 * (nits / 480.0).powf(0.3).min(1.0)) as u8 } else { tone(lum[i]) };
        px.copy_from_slice(&[g, g, g, 255]);
    }
    p
}

fn host(id: &str, name: &str, addr: &str) -> Host {
    Host {
        id: id.into(),
        name: name.into(),
        address: addr.into(),
        port: 24811,
        fingerprint: Some("sha256:9f:3a:c2:71:0b:44:de:aa".into()),
        user: "link-g2-salon".into(),
        password: String::new(),
        os: Some("Windows 11 Pro 24H2".into()),
        gpu: Some("NVIDIA GeForce RTX 3080 Ti".into()),
        av1: true,
        mac: None,
        wake: Vec::new(),
        relay: None,
        settings: HostSettings::default(),
        last: None,
    }
}

/// Une carte Ethernet de démonstration, comme Admin la donne.
fn wake_target(mac: &str, ipv4: &str) -> WakeTarget {
    WakeTarget { mac: mac.into(), ipv4: Some(ipv4.into()), broadcast: Some("192.168.1.255".into()), kind: "ethernet".into(), armed: Some(true), name: "Intel(R) Ethernet Connection I219-V".into(), pass: None }
}

/// La Station de démonstration : 0.5.0, à jour.
fn station(version: &str) -> StationKnown {
    StationKnown::Info(StationLive { version: version.into(), ..Default::default() })
}

fn demo(english: bool) -> App {
    crate::i18n::set_english(english);
    let mut store = Store::default();
    let mut a = host("a", "Atelier", "192.168.1.20");
    let now = crate::model::now_secs();
    a.last = Some(LastSession {
        median: 8.9,
        p95: 14.2,
        seconds: 42 * 60 + 10,
        mode: "2560 × 1440 · HEVC".into(),
        mbps: 79.6,
        at: now - 86_400,
        width: 2560,
        height: 1440,
        refresh: 120,
        codec: "HEVC".into(),
        route: String::new(),
        hdr: true,
    });
    a.wake = vec![wake_target("3c:7c:3f:12:ab:cd", "192.168.1.20")];
    store.hosts.push(a);
    store.hosts.push(host("b", "Portable", "192.168.1.31"));
    store.selected = Some("a".into());
    let mut app = App::new(store);
    app.tv.model = "OLED83G2".into();
    app.tv.webos = "25".into();
    app.net.kind = NetKind::Wifi;
    app.live.insert("a".into(), HostLive { online: Online::Online, virtual_display: Some(true), station: station("0.5.0"), problem: None, own_device: Some(true), share: Some(ShareAvail::Available), lend: Some(crate::app::LendAvail::Available), lend_view: None, hdr: Some(crate::app::StationHdr::Available), ..Default::default() });
    app.live.insert("b".into(), HostLive { online: Online::Offline, ..Default::default() });
    app.images.insert("a".into(), demo_image(1));
    app.found.push(Found { name: "Salon-PC".into(), address: "192.168.1.42".into(), port: 31250, fingerprint: None });
    app.pads = vec![
        PadInfo { slot: 0, name: "DualSense".into(), rumble: true, trigger_rumble: true, buttons: 1, axes: [9000, -12000, 0, 0, 23000, 0], battery: Some("80 %".into()), motors: (0.6, 0.25) },
        PadInfo { slot: 1, name: "Xbox Wireless Controller".into(), rumble: true, trigger_rumble: false, buttons: 0, axes: [0; 6], battery: None, motors: (0.0, 0.0) },
    ];
    app
}

fn session(app: &App) -> SessionUi {
    SessionUi {
        phase: Phase::Streaming,
        streamed: true,
        menu: true,
        stats: Some(Stats { latency_ms: Some(18.9), fps: 120.0, mbps: 80.0, lost: 0, mode: "2560 × 1440".into(), codec: "HEVC".into(), hdr: true, path: [Some(0.9), Some(3.2), Some(0.3), Some(1.6), Some(0.6), Some(12.3)], ..Default::default() }),
        started: Instant::now() - Duration::from_millis(400),
        hdr: app.selected().and_then(|h| app.hdr_ui(h)),
        ..SessionUi::new("a", "Atelier", Profile::Jeu, app.selected().is_some_and(|h| h.settings.game_mode_hint))
    }
}

/// Les défauts de ce dessin (`ui::mesure`). Sur l'accueil, la rangée des ordinateurs glisse (`home::row_offset`) : une
/// carte coupée au bord de l'écran y est normale.
#[cfg(test)]
fn releve(app: &App, cv: &Canvas, name: &str) {
    let row = app.screen == Screen::Home && app.dialog.is_none() && app.station_notice.is_none();
    let aside = |x0: f32, x1: f32, y: f32| row && (740.0..1012.0).contains(&y) && (x0 < 0.0 || x1 > 1920.0);
    let textes: Vec<_> = cv.textes.iter().filter(|t| !aside(t.x0, t.x1, t.base)).cloned().collect();
    let hits: Vec<_> = app.hits.iter().filter(|(_, r)| !aside(r.x, r.x + r.w, r.y)).cloned().collect();
    ui::mesure::releve(name, &textes, &hits, 1920.0, 1080.0);
}

/// Les éléments de cet écran qu'on n'atteint pas à la croix depuis celui qui a le focus, en suivant les flèches comme
/// une personne.
#[cfg(test)]
fn unreached(app: &mut App, cv: &mut Canvas, assets: &Assets) -> Vec<String> {
    use crate::app::Nav;
    let (focus, hits, list_scroll) = (app.focus, app.hits.clone(), app.shortcuts_scroll);
    // Une flèche peut aussi changer une valeur : tout est remis avant la suivante.
    let before = (app.store.clone(), app.section, app.ps.account_menu);
    let mut seen = vec![focus];
    let mut next = 0;
    while next < seen.len() && !hits.is_empty() {
        app.focus = seen[next];
        // Sur l'accueil, la rangée glisse avec le focus : redessinée ; les menus ne bougent pas.
        if app.screen == Screen::Home {
            app.hits = ui::draw(app, cv, assets);
        }
        for n in [Nav::Up, Nav::Down, Nav::Left, Nav::Right] {
            app.focus = seen[next];
            app.nav(n);
            (app.store, app.section, app.ps.account_menu) = before.clone();
            if !seen.contains(&app.focus) {
                seen.push(app.focus);
            }
        }
        next += 1;
    }
    (app.focus, app.shortcuts_scroll) = (focus, list_scroll);
    app.hits = ui::draw(app, cv, assets);
    hits.iter().filter(|(t, _)| !seen.contains(t)).map(|(t, _)| format!("{t:?} n'est pas atteint à la croix")).collect()
}

/// Une capture : l'écran dessiné deux fois (la seconde avec le focus posé
/// sur un élément inscrit au premier dessin).
fn shot(app: &mut App, cv: &mut Canvas, assets: &Assets, video: Option<&Pixmap>, dir: &Path, name: &str) {
    let hits = ui::draw(app, cv, assets);
    app.hits = hits;
    let hits = ui::draw(app, cv, assets);
    app.hits = hits;
    #[cfg(test)]
    if name.contains("-tout-") {
        let far = unreached(app, cv, assets);
        ui::mesure::ajoute(name, far);
    }
    #[cfg(test)]
    releve(app, cv, name);
    // Sans dossier, seules les mesures comptent.
    if dir.as_os_str().is_empty() {
        return;
    }
    let out = match video {
        Some(v) => {
            // Le plan vidéo dessous, l'interface par-dessus (rien en jeu).
            let mut base = Pixmap::new(1920, 1080).unwrap();
            base.draw_pixmap(0, 0, v.as_ref(), &tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() }, tiny_skia::Transform::from_scale(4.0, 4.0), None);
            if app.screen != Screen::Session || ui::session_overlay_visible(app) {
                base.draw_pixmap(0, 0, cv.pix.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
            }
            base
        }
        None => cv.pix.clone(),
    };
    let path = dir.join(format!("{name}.png"));
    if let Some(bytes) = ui::canvas::encode_png(&out) {
        let _ = std::fs::write(&path, bytes);
        println!("{}", path.display());
    }
}

/// Profil Auto (docs/link-ui.md, « Profil Auto et débit adaptatif ») : le panneau du test en cours, son résumé, son
/// échec ; l'accueil et Réglages › Image en Auto (le débit adaptatif, « Choisi par le test du… ») ; le bandeau
/// « Autre réseau que celui du test » et le menu de la session. Les textes des étapes et du résumé viennent du cœur
/// sur le téléviseur : ceux-ci les recopient (catalogues `autotest.*`).
fn auto_shots(app: &mut App, cv: &mut Canvas, assets: &Assets, video: &Pixmap, dir: &Path, en: bool) {
    use crate::autotest::{Choice, Step, StepState};
    let saved = app.store.host("a").unwrap().settings.clone();
    let t = |fr: &str, e: &str| if en { e.to_string() } else { fr.to_string() };
    let step = |title: String, state: StepState| Step { title, state };
    let steps_done = vec![
        step(t("Liaison", "Connection"), StepState::Done(t("Câble", "Cable"))),
        step(t("Latence au repos", "Latency at rest"), StepState::Done(t("1,4 ms · gigue 0,3 ms", "1.4 ms · jitter 0.3 ms"))),
        step(t("Débit vers cet appareil", "Bitrate to this device"), StepState::Done(t("93 Mbit/s · latence en charge +2 ms", "93 Mbit/s · latency under load +2 ms"))),
        step(t("Décodage de cet appareil", "Decoding on this device"), StepState::Done(t("HEVC 4K : 120 i/s · AV1 4K : 60 i/s · H.264 4K : 60 i/s", "HEVC 4K: 120 fps · AV1 4K: 60 fps · H.264 4K: 60 fps"))),
        step(t("Encodeur de l'ordinateur", "The computer's encoder"), StepState::Done(t("jusqu'à 440 Mbit/s en HEVC", "up to 440 Mbit/s in HEVC"))),
    ];
    let choice = |title: String, value: String, reason: String| Choice { title, value, reason };
    let choices = vec![
        choice(t("Format vidéo", "Video format"), "HEVC".into(), t("le meilleur format que cet appareil décode", "the best format this device decodes")),
        choice(t("Définition", "Resolution"), t("3840 × 2160 à 120 Hz", "3840 × 2160 at 120 Hz"), t("comme cet écran", "matches this display")),
        choice(t("Texte net (4:4:4)", "Sharp text (4:4:4)"), t("Non", "Off"), t("cet appareil ne le décode pas", "this device can't decode it")),
        choice(t("Débit", "Bitrate"), "57 Mbit/s".into(), t("93 Mbit/s mesurés, avec une marge", "93 Mbit/s measured, with a margin")),
        choice(t("Transport de l'image", "Picture transport"), t("Rapide", "Fast"), t("réseau stable", "steady network")),
        choice(t("Débit adaptatif", "Adaptive bitrate"), t("Oui", "On"), t("suit le réseau pendant la session", "follows the network during the session")),
    ];
    let result = serde_json::json!({
        "at": crate::model::now_secs() - 3 * 86_400, "network": "Ethernet",
        "measures": { "link": "cable", "latency": { "min": 1.1, "median": 1.4, "jitter": 0.3 }, "bandwidth": { "mbps": 93.0, "loaded_delta": 2.0 }, "decode": [] },
        "codec": "hevc", "yuv444": false, "width": 3840, "height": 2160, "refresh": 120, "mbps": 24, "mode_mbps": 57, "reliable": false,
        "reasons": { "codec": "best_format", "mode": "matches_display", "yuv444": "yuv444_not_decoded", "bitrate": "measured", "transport": "steady" },
        "station": "Atelier"
    });

    // Le panneau : en cours (l'étape du débit), puis le résumé, puis l'échec.
    app.go(Screen::Home);
    let _ = app.activate(Target::Chip(Profile::Auto));
    let attempt = app.auto.as_ref().unwrap().attempt;
    let mut running = steps_done.clone();
    running[2].state = StepState::Running;
    running[3].state = StepState::Waiting;
    running[4].state = StepState::Waiting;
    app.auto_progress(attempt, running);
    shot(app, cv, assets, None, dir, "50-profil-auto-test");
    app.auto_progress(attempt, steps_done.clone());
    app.auto_finished(attempt, Ok((result.clone(), choices)));
    shot(app, cv, assets, None, dir, "50b-profil-auto-reglages-proposes");
    let _ = app.activate(Target::AutoAgain);
    let attempt = app.auto.as_ref().unwrap().attempt;
    let mut failed = steps_done.clone();
    failed[1].state = StepState::Waiting;
    failed[2].state = StepState::Waiting;
    failed[3].state = StepState::Waiting;
    failed[4].state = StepState::Waiting;
    app.auto_progress(attempt, failed);
    app.auto_finished(attempt, Err(t("Le test n'a pas pu joindre Atelier.", "The test couldn't reach Atelier.")));
    shot(app, cv, assets, None, dir, "50c-profil-auto-echec");
    let _ = app.activate(Target::AutoCancel);
    // Une Station d'avant : le débit passé, avec sa raison.
    let _ = app.activate(Target::Chip(Profile::Auto));
    let attempt = app.auto.as_ref().unwrap().attempt;
    let mut old = steps_done.clone();
    old[2].state = StepState::Skipped(t("Mettez à jour Atelier pour mesurer le débit.", "Update Atelier to measure the bitrate."));
    old[3].state = StepState::Running;
    old[4].state = StepState::Waiting;
    app.auto_progress(attempt, old);
    shot(app, cv, assets, None, dir, "50d-profil-auto-station-ancienne");
    let _ = app.activate(Target::AutoCancel);

    // Appliqué : l'accueil, puis Réglages › Image (le débit, le débit adaptatif).
    app.store.host_mut("a").unwrap().settings.apply_auto(result, app.tv.panel, app.tv.refresh);
    app.go(Screen::Home);
    app.focus = Target::Chip(Profile::Auto);
    shot(app, cv, assets, None, dir, "1j-accueil-auto");
    open(app, Section::Picture, Target::Setting(Setting::Adaptive));
    shot(app, cv, assets, None, dir, "6c-reglages-image-auto");
    app.focus = Target::AutoRetest;
    shot(app, cv, assets, None, dir, "6d-reglages-refaire-le-test");

    // En session : le bandeau « Autre réseau que celui du test », puis le menu (Auto parmi les profils).
    app.net.name = Some("Livebox-5G".into());
    let mut s = session(app);
    s.profile = Profile::Auto;
    s.menu = false;
    s.auto_banner = Some(Instant::now());
    s.auto_checked = true;
    app.session = Some(s);
    app.screen = Screen::Session;
    app.focus = Target::AutoBannerAgain;
    shot(app, cv, assets, Some(video), dir, "51-session-autre-reseau");
    let mut s = session(app);
    s.profile = Profile::Jeu;
    app.session = Some(s);
    app.focus = Target::Menu(MenuItem::Profile(Profile::Auto));
    shot(app, cv, assets, Some(video), dir, "51b-session-menu-auto");

    app.session = None;
    app.net.name = None;
    app.store.host_mut("a").unwrap().settings = saved;
    app.go(Screen::Home);
}

/// Ouvre une rubrique des réglages de l'ordinateur choisi.
fn open(app: &mut App, section: Section, focus: Target) {
    app.open_settings(false, Screen::Home);
    app.section = HOST_SECTIONS.iter().position(|s| *s == section).unwrap_or(0);
    app.focus = focus;
}

/// Un partage ouvert : le code, le lien, quatre invités, un par combinaison de droits (spectateur, manettes, clavier
/// et souris, les deux).
fn shared_view() -> ShareView {
    let now = crate::model::now_secs() as i64;
    ShareView {
        code: "482917".into(),
        link: "kybernow://join?host=192.168.1.20&port=24811&fp=sha256:9f:3a:c2:71:0b:44:de:aa&code=482917".into(),
        web: "https://192.168.1.20:24811/link/?join=482917".into(),
        relay: None,
        relay_since: None,
        guests: vec![
            ShareGuest { id: "g1".into(), name: "Léa".into(), role: ShareRole::Spectator, app: "ios".into(), since: Some(now - 4 * 60), quality: None, ..Default::default() },
            ShareGuest { id: "g2".into(), name: "Tom".into(), role: ShareRole::Player, app: "android".into(), since: Some(now - 35 * 60), quality: Some("1080p · 60 Hz".into()), ..Default::default() },
            ShareGuest { id: "g3".into(), name: "Hugo".into(), role: ShareRole::Kbm, app: "mac".into(), since: Some(now - 12 * 60), quality: None, ..Default::default() },
            ShareGuest { id: "g4".into(), name: "Camille".into(), role: ShareRole::PlayerKbm, app: "windows".into(), since: Some(now - 3700), quality: Some("720p · 30 Hz".into()), ..Default::default() },
        ],
    }
}

/// Une session d'invité à l'image, sur « Atelier ».
fn guest_session(role: ShareRole) -> SessionUi {
    let mut s = SessionUi::guest("share:g1", "Atelier", role);
    s.phase = Phase::Streaming;
    s.streamed = true;
    s.stats = Some(Stats { latency_ms: Some(9.4), fps: 60.0, mbps: 38.0, lost: 0, mode: "1920 × 1080".into(), codec: "HEVC".into(), hdr: false, ..Default::default() });
    s.started = Instant::now() - Duration::from_millis(400);
    // « Auto » demandé, 1080p à 60 Hz reçu : la tuile du menu montre la qualité reçue.
    if let Some(g) = s.guest.as_mut() {
        g.image = Some("1080p · 60 Hz".into());
    }
    s
}

/// KyberNow Share (docs/kybernow-share.md) : « Rejoindre un partage » (code, prénom, recherche, refus), le panneau
/// de l'hôte (ouverture, partage ouvert, « Partager » inactif), et la session d'invité (connexion, menu, rôles, fin).
fn share_shots(app: &mut App, cv: &mut Canvas, assets: &Assets, video: &Pixmap, dir: &Path, en: bool) {
    app.session = None;
    app.pointer = None;
    app.store.selected = Some("a".into());

    // Rejoindre : le code à taper, le prénom proposé ; le code en cours ; la recherche ; ce que le cœur a répondu ; le prénom.
    app.join = JoinState { name: "LG OLED83G2".into(), ..JoinState::new() };
    app.go(Screen::Join);
    shot(app, cv, assets, None, dir, "20-rejoindre");
    // « Qualité de l'image » : un autre choix, le focus dessus.
    app.join.quality = ShareQuality::P720_30;
    app.focus = Target::JoinQuality(ShareQuality::P720_30);
    shot(app, cv, assets, None, dir, "20f-rejoindre-qualite");
    app.join.quality = ShareQuality::Auto;
    app.focus = Target::Key('1');
    app.join.code = "4829".into();
    shot(app, cv, assets, None, dir, "20b-rejoindre-code");
    app.join.code = "482917".into();
    app.join.busy = true;
    shot(app, cv, assets, None, dir, "20c-rejoindre-recherche");
    app.join.busy = false;
    app.join.message = Some(crate::i18n::tr("Aucun partage avec ce code. Demandez-en un nouveau, ou ouvrez le lien ou le QR code de la personne qui vous invite.", "No share with this code. Ask for a new one, or open the link or QR code from the person inviting you.").into());
    shot(app, cv, assets, None, dir, "20d-rejoindre-refus");
    app.join.message = None;
    app.join.field = JoinField::Name;
    app.go(Screen::Join);
    shot(app, cv, assets, None, dir, "20e-rejoindre-prenom");
    app.join = JoinState::new();

    // L'hôte : le menu avec « Partager », le panneau, l'attente, le refus d'Admin, « Partager » inactif.
    let mut s = session(app);
    s.share = Some(shared_view());
    app.session = Some(s);
    app.screen = Screen::Session;
    app.focus = Target::Menu(MenuItem::Share);
    shot(app, cv, assets, Some(video), dir, "21-partage-menu");
    if let Some(s) = app.session.as_mut() {
        s.menu = false;
        s.share_panel = true;
    }
    app.focus = Target::ShareNewCode;
    shot(app, cv, assets, Some(video), dir, "21b-partage-panneau");
    if let Some(s) = app.session.as_mut() {
        s.share = Some(ShareView { guests: Vec::new(), ..shared_view() });
    }
    shot(app, cv, assets, Some(video), dir, "21c-partage-panneau-vide");
    if let Some(s) = app.session.as_mut() {
        s.share = None;
        s.share_busy = true;
    }
    shot(app, cv, assets, Some(video), dir, "21d-partage-ouverture");
    if let Some(s) = app.session.as_mut() {
        s.share_busy = false;
        s.share_error = Some(crate::i18n::tr("Une connexion est en cours sur cet ordinateur : partagez un écran une fois qu'elle est finie.", "A connection is in progress on this computer: share a screen once it has ended.").into());
    }
    shot(app, cv, assets, Some(video), dir, "21e-partage-refuse");
    // Station trop ancienne : la tuile est estompée mais se choisit ; le panneau qu'elle ouvre dit pourquoi.
    app.live.get_mut("a").unwrap().share = Some(ShareAvail::Unsupported);
    app.session = Some(session(app));
    app.focus = Target::Menu(MenuItem::Share);
    shot(app, cv, assets, Some(video), dir, "21f-partage-inactif");
    let mut s = session(app);
    s.menu = false;
    s.share_panel = true;
    app.session = Some(s);
    shot(app, cv, assets, Some(video), dir, "21g-partage-raison");
    // Partage ouvert, personne encore : la tuile du menu dit le code ; avec un invité, le nombre d'invités.
    app.live.get_mut("a").unwrap().share = Some(ShareAvail::Available);
    let mut s = session(app);
    s.share = Some(ShareView { guests: Vec::new(), ..shared_view() });
    app.session = Some(s);
    app.focus = Target::Menu(MenuItem::Share);
    shot(app, cv, assets, Some(video), dir, "21h-partage-menu-code");

    // L'invité : la connexion, le menu pour chaque combinaison de droits (aucun, manettes, clavier et souris, les deux), l'avis, la fin.
    let mut g = guest_session(ShareRole::Spectator);
    g.phase = Phase::Connecting;
    g.streamed = false;
    app.session = Some(g);
    app.focus = Target::CancelConnect;
    shot(app, cv, assets, None, dir, "22-invite-connexion");
    for (role, name) in [
        (ShareRole::Spectator, "22b-invite-spectateur"),
        (ShareRole::Player, "22c-invite-joueur"),
        (ShareRole::Kbm, "22d-invite-clavier-souris"),
        (ShareRole::PlayerKbm, "22d-invite-joueur-clavier"),
    ] {
        let mut g = guest_session(role);
        g.menu = true;
        app.session = Some(g);
        app.focus = Target::Menu(MenuItem::Resume);
        shot(app, cv, assets, Some(video), dir, name);
    }
    let mut g = guest_session(ShareRole::Player);
    g.notice = ShareRole::Player.notice(Some(ShareRole::Spectator)).map(|t| (t.to_string(), Instant::now()));
    app.session = Some(g);
    shot(app, cv, assets, Some(video), dir, "22e-invite-avis");
    // « Qualité de l'image » : la tuile du menu (la qualité reçue), puis ses cinq choix, puis l'avis de la Station.
    let mut g = guest_session(ShareRole::Spectator);
    g.menu = false;
    g.share_panel = true;
    app.session = Some(g);
    app.focus = Target::QualityPick(ShareQuality::Auto);
    shot(app, cv, assets, Some(video), dir, "22g-invite-qualite");
    let mut g = guest_session(ShareRole::Spectator);
    if let Some(u) = g.guest.as_mut() {
        u.quality = ShareQuality::P720_30;
        u.image = Some("720p · 30 Hz".into());
    }
    g.menu = true;
    g.notice = Some((crate::i18n::tr("Image allégée pour suivre.", "Picture lightened to keep up.").to_string(), Instant::now()));
    app.session = Some(g);
    app.focus = Target::Menu(MenuItem::Quality);
    shot(app, cv, assets, Some(video), dir, "22h-invite-image-allegee");
    let mut g = guest_session(ShareRole::Player);
    g.phase = Phase::Ended { error: Some(if en { "Léa stopped sharing." } else { "Léa a arrêté le partage." }.into()) };
    app.session = Some(g);
    app.focus = Target::Back;
    shot(app, cv, assets, None, dir, "22f-invite-fin");
    app.session = None;
    app.screen = Screen::Home;
}

/// Un partage ouvert par une Station dont le relais est joint : un invité sur le réseau, un autre venu par le relais, et
/// deux demandes qui attendent l'accord de l'hôte.
fn relay_view(relay: Option<ShareRelay>) -> ShareView {
    let now = crate::model::now_secs() as i64;
    let mut v = shared_view();
    v.guests.truncate(2);
    v.guests[1] = ShareGuest { id: "g2".into(), name: "Tom".into(), role: ShareRole::Spectator, app: "android".into(), since: Some(now - 3 * 60), quality: None, pending: false, via_relay: true };
    v.guests.push(ShareGuest { id: "g5".into(), name: "Eva".into(), role: ShareRole::Spectator, app: "ios".into(), since: Some(now - 20), quality: None, pending: true, via_relay: true });
    v.guests.push(ShareGuest { id: "g6".into(), name: "Hugo".into(), role: ShareRole::Spectator, app: "web".into(), since: Some(now - 5), quality: None, pending: true, via_relay: true });
    v.link = "kybernow://join?host=192.168.1.20&port=24811&fp=sha256:9f:3a:c2:71:0b:44:de:aa&code=482917&relay=share.kybernow.app&sid=ocean7xk3qdhvm2wpa5fzt4ylb".into();
    v.web = "https://share.kybernow.app/j/482917".into();
    v.relay = relay;
    v
}

/// Une session par le relais (chemin, aller-retour mesuré).
fn relayed(kind: PathKind) -> RouteUi {
    RouteUi { kind, rtt_client: Some(18.0), rtt_station: Some(2.5) }
}

/// Le relais (docs/relais.md, textes de docs/link-ui.md, « Hors de chez vous » et « Partage ») : l'ordinateur joignable
/// seulement par le relais sur l'accueil, « Rejoindre » avec l'attente de l'accord de l'hôte et ce qu'il répond, le
/// panneau de l'hôte avec ses demandes, la session d'invité et d'hôte par le relais.
fn relay_shots(app: &mut App, cv: &mut Canvas, assets: &Assets, video: &Pixmap, dir: &Path) {
    app.session = None;
    app.pointer = None;
    app.store.selected = Some("a".into());

    // L'accueil : « Hors de chez vous » à la place de « En ligne », le bouton reste « Se connecter ».
    app.live.insert("a".into(), HostLive { online: Online::Away, ..app.live.get("a").cloned().unwrap_or_default() });
    app.go(Screen::Home);
    shot(app, cv, assets, None, dir, "1f-accueil-hors-de-chez-vous");
    app.live.insert("a".into(), HostLive { online: Online::Online, ..app.live.get("a").cloned().unwrap_or_default() });

    // Rejoindre par le relais : l'attente de l'accord de l'hôte (« Annuler »), puis ce que l'hôte répond.
    app.join = JoinState { name: "LG OLED83G2".into(), code: "482917".into(), busy: true, waiting: true, ..JoinState::new() };
    app.go(Screen::Join);
    app.focus = Target::JoinCancel;
    shot(app, cv, assets, None, dir, "20g-rejoindre-attente");
    app.join.busy = false;
    app.join.waiting = false;
    app.focus = Target::Key('1');
    for (n, fr, en) in [("20h-rejoindre-refuse", "L'hôte a refusé.", "The host declined."), ("20i-rejoindre-sans-reponse", "L'hôte n'a pas répondu.", "The host did not answer."), ("20j-rejoindre-relais-muet", "Le relais ne répond pas.", "The relay is not answering.")] {
        app.join.message = Some(crate::i18n::tr(fr, en).into());
        shot(app, cv, assets, None, dir, n);
    }
    app.join = JoinState::new();

    // Le panneau de l'hôte : le relais joint (lien et QR code du relais, aide, « hors de chez vous », demandes), puis injoignable.
    let mut s = session(app);
    s.menu = false;
    s.share_panel = true;
    s.share = Some(relay_view(Some(ShareRelay::Joined)));
    app.session = Some(s);
    app.screen = Screen::Session;
    app.focus = Target::ShareAccept(2);
    shot(app, cv, assets, Some(video), dir, "21k-partage-relais");
    if let Some(s) = app.session.as_mut() {
        s.share = Some(ShareView { guests: relay_view(None).guests.into_iter().take(2).collect(), ..relay_view(Some(ShareRelay::Unreachable)) });
    }
    app.focus = Target::ShareNewCode;
    shot(app, cv, assets, Some(video), dir, "21l-partage-relais-injoignable");
    // Le lien du relais en préparation : le lien du réseau encore, le QR code et l'adresse attendent.
    if let Some(s) = app.session.as_mut() {
        let lan = shared_view();
        let mut v = ShareView { link: lan.link, web: lan.web, relay_since: Some(Instant::now()), ..relay_view(Some(ShareRelay::Connecting)) };
        v.guests.truncate(1);
        s.share = Some(v);
    }
    shot(app, cv, assets, Some(video), dir, "21o-partage-relais-preparation");
    // Les quatre places prises : « Accepter » est inactif (« Quatre invités au plus. »), « Refuser » reste, le focus y commence.
    let mut complet = relay_view(Some(ShareRelay::Joined));
    complet.guests.truncate(1);
    complet.guests.extend((0..3).map(|i| ShareGuest { id: format!("f{i}"), name: ["Zoé", "Luc", "Nina"][i].into(), app: "mac".into(), ..Default::default() }));
    complet.guests.push(ShareGuest { id: "g5".into(), name: "Eva".into(), app: "ios".into(), pending: true, via_relay: true, ..Default::default() });
    app.focus = Target::ShareRefuse(complet.guests.len() - 1);
    if let Some(s) = app.session.as_mut() {
        s.share = Some(complet);
    }
    shot(app, cv, assets, Some(video), dir, "21n-partage-relais-complet");
    // Le menu : la tuile « Partager » dit « 2 demandes · 1 invité ».
    let mut s = session(app);
    s.share = Some(relay_view(Some(ShareRelay::Joined)));
    s.route = Some(relayed(PathKind::Relay));
    app.session = Some(s);
    app.focus = Target::Menu(MenuItem::Share);
    shot(app, cv, assets, Some(video), dir, "21m-partage-relais-menu");

    // Une session par le relais : la tuile « Par le relais », les statistiques avec leur ligne « Chemin », le repli TCP.
    for (kind, n) in [(PathKind::Relay, "23-session-relais"), (PathKind::RelayTcp, "23b-session-relais-tcp")] {
        let mut s = session(app);
        s.route = Some(relayed(kind));
        app.session = Some(s);
        app.focus = Target::Menu(MenuItem::Resume);
        shot(app, cv, assets, Some(video), dir, n);
    }
    // Un invité venu par le relais.
    let mut g = guest_session(ShareRole::Spectator);
    g.menu = true;
    g.route = Some(relayed(PathKind::Relay));
    app.session = Some(g);
    app.focus = Target::Menu(MenuItem::Resume);
    shot(app, cv, assets, Some(video), dir, "23c-invite-relais");
    app.session = None;
    app.screen = Screen::Home;
}

pub fn run(dir: &Path, lang: &str) {
    let _ = std::fs::create_dir_all(dir);
    let en = lang == "en";
    let mut app = demo(en);
    let mut cv = Canvas::new();
    let assets = Assets::load();
    let video = demo_image(3);

    // Accueil.
    app.go(Screen::Home);
    shot(&mut app, &mut cv, &assets, None, dir, "1-accueil");
    app.update = UpdateState::Available { version: "0.5.1".into(), channel: "stable".into(), page: String::new() };
    shot(&mut app, &mut cv, &assets, None, dir, "1b-accueil-mise-a-jour");
    app.update = UpdateState::Unknown;

    app.store.selected = Some("b".into());
    app.go(Screen::Home);
    shot(&mut app, &mut cv, &assets, None, dir, "1c-accueil-hors-ligne");
    app.store.host_mut("b").unwrap().wake = vec![wake_target("a4:bb:6d:01:02:03", "192.168.1.31")];
    app.live.get_mut("b").unwrap().problem = Some(Problem::Reinstalled);
    shot(&mut app, &mut cv, &assets, None, dir, "1d-accueil-reveil-erreur");
    app.live.get_mut("b").unwrap().problem = None;
    let _ = app.activate(Target::Connect);
    // Par un autre ordinateur (textes du cœur, français dans les deux langues ici), puis il ne revient pas.
    app.wake_note = Some(("b".into(), "Demande envoyée par Mac de l'atelier. Le démarrage peut prendre une minute.".into(), "Mac de l'atelier a envoyé la demande, mais rien ne prouve que PC du grenier l'a reçue. Vérifiez qu'il est en veille, relié à la box par un câble, et que le réveil par le réseau y est activé.".into()));
    shot(&mut app, &mut cv, &assets, None, dir, "1g-accueil-reveil-en-cours");
    app.waking = None;
    shot(&mut app, &mut cv, &assets, None, dir, "1g2-accueil-reveil-sans-reponse");
    app.wake_note = None;
    app.store.host_mut("b").unwrap().wake.clear();
    app.store.selected = Some("a".into());

    // HDR (docs/hdr.md) : la puce à côté du profil (focus : son aide), puis inactive avec sa raison, à l'accueil et
    // dans Réglages › Image.
    app.go(Screen::Home);
    app.focus = Target::HdrChip;
    shot(&mut app, &mut cv, &assets, None, dir, "1h-accueil-hdr");
    app.live.get_mut("a").unwrap().hdr = Some(crate::app::StationHdr::Off);
    shot(&mut app, &mut cv, &assets, None, dir, "1i-accueil-hdr-inactif");
    open(&mut app, Section::Picture, Target::Setting(Setting::Hdr));
    shot(&mut app, &mut cv, &assets, None, dir, "6b-reglages-image-hdr-inactif");
    app.live.get_mut("a").unwrap().hdr = Some(crate::app::StationHdr::Available);

    // Profil personnalisé, définition sur mesure, Station sans écran virtuel.
    let saved = app.store.host("a").unwrap().settings.clone();
    {
        let st = &mut app.store.host_mut("a").unwrap().settings;
        st.mbps = 60;
        st.resolution = 1080;
        st.fps = 60;
    }
    app.pads.truncate(1);
    app.go(Screen::Home);
    shot(&mut app, &mut cv, &assets, None, dir, "1e-accueil-personnalise");
    app.live.get_mut("a").unwrap().virtual_display = Some(false);
    app.live.get_mut("a").unwrap().online = Online::Unknown;
    let pads = std::mem::take(&mut app.pads);
    shot(&mut app, &mut cv, &assets, None, dir, "1f-accueil-recherche-tels-quels");
    app.pads = pads;
    app.live.get_mut("a").unwrap().virtual_display = Some(true);
    app.live.get_mut("a").unwrap().online = Online::Online;
    app.store.host_mut("a").unwrap().settings = saved;
    app.pads = demo(en).pads;

    let mut empty = App::new(Store::default());
    empty.found = app.found.clone();
    empty.tv = app.tv.clone();
    empty.net = app.net.clone();
    empty.go(Screen::Home);
    shot(&mut empty, &mut cv, &assets, None, dir, "2-accueil-vide");
    crate::i18n::set_english(en);

    // Ajout.
    app.add.code = "482913".into();
    app.add.step = AddStep::Code;
    app.add.asked = vec![("Salon-PC".into(), "192.168.1.42".into())];
    app.add.message = Some(if en { "Code shown to Salon-PC: accept it in Admin" } else { "Code présenté à Salon-PC : acceptez-le dans Admin" }.into());
    app.go(Screen::Add);
    shot(&mut app, &mut cv, &assets, None, dir, "3-ajout-code");

    app.add.step = AddStep::Address;
    app.add.address = "192.168.1.20:248".into();
    app.add.message = None;
    app.go(Screen::Add);
    app.focus = Target::Key('1');
    shot(&mut app, &mut cv, &assets, None, dir, "4-ajout-adresse");

    app.add.step = AddStep::Verify { address: "192.168.1.20".into(), port: 24811, fingerprint: "sha256:9f:3a:c2:71:0b:44:de:aa".into() };
    app.go(Screen::Add);
    shot(&mut app, &mut cv, &assets, None, dir, "5-ajout-empreinte");

    // Réglages de l'ordinateur.
    open(&mut app, Section::Picture, Target::Setting(Setting::Fps));
    shot(&mut app, &mut cv, &assets, None, dir, "6-reglages-image");
    open(&mut app, Section::Sound, Target::Section(1));
    shot(&mut app, &mut cv, &assets, None, dir, "7-reglages-son");
    open(&mut app, Section::Controls, Target::Section(2));
    shot(&mut app, &mut cv, &assets, None, dir, "8-reglages-commandes");
    open(&mut app, Section::Network, Target::Setting(Setting::Transport));
    shot(&mut app, &mut cv, &assets, None, dir, "9-reglages-reseau");
    let wake = std::mem::take(&mut app.store.host_mut("a").unwrap().wake);
    open(&mut app, Section::Network, Target::Section(3));
    shot(&mut app, &mut cv, &assets, None, dir, "9b-reglages-reseau-sans-adresse");
    app.store.host_mut("a").unwrap().wake = wake;
    open(&mut app, Section::Statistics, Target::Section(4));
    shot(&mut app, &mut cv, &assets, None, dir, "10-reglages-statistiques");
    let last = app.store.host_mut("a").unwrap().last.take();
    open(&mut app, Section::Statistics, Target::Chip(Profile::Jeu));
    shot(&mut app, &mut cv, &assets, None, dir, "10b-reglages-statistiques-sans-session");
    app.store.host_mut("a").unwrap().last = last;

    // Station.
    let set_station = |app: &mut App, st: StationKnown| app.live.get_mut("a").unwrap().station = st;
    open(&mut app, Section::Station, Target::Setting(Setting::Restart));
    shot(&mut app, &mut cv, &assets, None, dir, "11-reglages-station-a-jour");
    let available = StationKnown::Info(StationLive {
        version: "0.5.0".into(),
        update_available: true,
        update_version: Some("0.5.1".into()),
        installable: true,
        ..Default::default()
    });
    set_station(&mut app, available.clone());
    open(&mut app, Section::Station, Target::Setting(Setting::Update));
    shot(&mut app, &mut cv, &assets, None, dir, "11b-reglages-station-mise-a-jour-disponible");
    set_station(&mut app, StationKnown::Info(StationLive {
        version: "0.5.0".into(),
        update_available: true,
        update_version: Some("0.6.0".into()),
        requires_setup: true,
        ..Default::default()
    }));
    open(&mut app, Section::Station, Target::Setting(Setting::Restart));
    shot(&mut app, &mut cv, &assets, None, dir, "11c-reglages-station-installateur");
    set_station(&mut app, available);
    open(&mut app, Section::Station, Target::Section(5));
    app.station = Some(StationUi { host: "a".into(), phase: StationPhase::Asking(StationOp::Update), message: None, done: false });
    shot(&mut app, &mut cv, &assets, None, dir, "11d-reglages-station-mise-a-jour-en-cours");
    app.station = Some(StationUi { host: "a".into(), phase: StationPhase::Waiting { op: StationOp::Restart, since: Instant::now(), down: true, target: None }, message: None, done: false });
    shot(&mut app, &mut cv, &assets, None, dir, "11e-reglages-station-redemarre");
    // Retour de la Station après la mise à jour : le message de fin.
    app.station = Some(StationUi { host: "a".into(), phase: StationPhase::Waiting { op: StationOp::Update, since: Instant::now(), down: true, target: Some("0.5.1".into()) }, message: None, done: false });
    app.polled("a", Polled { online: true, station: station("0.5.1"), virtual_display: Some(true), ..Default::default() });
    open(&mut app, Section::Station, Target::Setting(Setting::Restart));
    shot(&mut app, &mut cv, &assets, None, dir, "11f-reglages-station-mise-a-jour-faite");
    app.station = Some(StationUi { host: "a".into(), phase: StationPhase::Asking(StationOp::Restart), message: None, done: false });
    app.station_answer("a", StationOp::Restart, Err(StationRefusal::TooSoon));
    open(&mut app, Section::Station, Target::Setting(Setting::Restart));
    shot(&mut app, &mut cv, &assets, None, dir, "11g-reglages-station-trop-tot");
    app.station = Some(StationUi { host: "a".into(), phase: StationPhase::Asking(StationOp::Restart), message: None, done: false });
    app.station_answer("a", StationOp::Restart, Err(StationRefusal::InSession(Some("Pixel 9".into()))));
    shot(&mut app, &mut cv, &assets, None, dir, "11h-reglages-station-appareil-en-session");
    app.dialog = None;
    app.station = None;
    set_station(&mut app, StationKnown::Old(Some("0.4.9".into())));
    open(&mut app, Section::Station, Target::Setting(Setting::Remove));
    shot(&mut app, &mut cv, &assets, None, dir, "11i-reglages-station-ancienne");
    set_station(&mut app, station("0.5.0"));
    let _ = app.nav(crate::app::Nav::Ok);
    shot(&mut app, &mut cv, &assets, None, dir, "11j-reglages-station-retirer");
    app.dialog = None;

    // Réglages de l'app.
    app.update = UpdateState::Available { version: "0.5.1".into(), channel: "stable".into(), page: String::new() };
    for (i, name) in ["12-reglages-app-televiseur", "12b-reglages-app-manettes"].iter().enumerate() {
        app.open_settings(true, Screen::Home);
        app.section = i;
        app.focus = Target::Section(i);
        shot(&mut app, &mut cv, &assets, None, dir, name);
    }
    app.update = UpdateState::Unknown;

    // « Réglage du HDR » (docs/hdr.md) : ouvert depuis les réglages de l'app, les quatre étapes sur leur mire.
    app.open_settings(true, Screen::Home);
    app.focus = Target::Setting(Setting::HdrCalibration);
    let _ = app.activate(Target::Setting(Setting::HdrCalibration));
    for (i, name) in ["18-reglage-hdr-maximale", "18b-reglage-hdr-plein-ecran", "18c-reglage-hdr-noir", "18d-reglage-hdr-blanc"].iter().enumerate() {
        let c = app.calibration.as_mut().unwrap();
        c.step = i;
        // Des paliers où la croix se voit encore (sur l'aperçu SDR, tout ce qui passe 1 000 nits est blanc).
        match i {
            0 => c.idx[0] = 8,
            1 => c.idx[1] = 4,
            2 => c.idx[2] = 5,
            _ => {}
        }
        let step = c.step();
        let nits = crate::mires::values(step)[c.idx[i]];
        app.focus = if i == 3 { Target::CalNext } else { Target::CalMore };
        let mire = mire_preview(step, nits);
        shot(&mut app, &mut cv, &assets, Some(&mire), dir, name);
    }
    let _ = app.activate(Target::CalCancel);

    app.pad_selected = 0;
    app.go(Screen::Gamepads);
    shot(&mut app, &mut cv, &assets, None, dir, "13-manettes");

    auto_shots(&mut app, &mut cv, &assets, &video, dir, en);
    // La mise à jour des Stations (docs/link-ui.md) : le bandeau de l'accueil et ses états, la puce, l'avis.
    offer_shots(&mut app, &mut cv, &assets, dir, en);
    // Accueil et compte KyberNow (docs/link-ui.md) : les trois écrans, la carte, « Hors de chez vous ? », le bandeau.
    welcome_shots(en, &mut cv, &assets, dir);

    // Session.
    let mut s = session(&app);
    s.phase = Phase::Connecting;
    s.streamed = false;
    s.menu = false;
    app.session = Some(s);
    app.screen = Screen::Session;
    app.focus = Target::CancelConnect;
    shot(&mut app, &mut cv, &assets, None, dir, "14-session-connexion");

    let mut s = session(&app);
    s.phase = Phase::FirstImages;
    s.streamed = false;
    s.menu = false;
    app.session = Some(s);
    shot(&mut app, &mut cv, &assets, None, dir, "14b-session-premieres-images");

    let mut s = session(&app);
    s.phase = Phase::StationRestarting;
    s.streamed = false;
    s.menu = false;
    app.session = Some(s);
    shot(&mut app, &mut cv, &assets, None, dir, "14c-session-station-redemarre");

    let mut s = session(&app);
    s.menu = false;
    app.session = Some(s);
    shot(&mut app, &mut cv, &assets, Some(&video), dir, "15-session-image");

    app.session = Some(session(&app));
    app.focus = Target::Menu(MenuItem::Resume);
    shot(&mut app, &mut cv, &assets, Some(&video), dir, "16-session-menu");

    let mut s = session(&app);
    s.keys = true;
    app.session = Some(s);
    app.focus = Target::Shortcut(0);
    shot(&mut app, &mut cv, &assets, Some(&video), dir, "17-session-touches");

    let mut s = session(&app);
    s.menu = false;
    s.show_stats = true;
    app.session = Some(s);
    shot(&mut app, &mut cv, &assets, Some(&video), dir, "18-session-statistiques");

    // Station sans mesures de l'image : seuls le décodage et l'affichage du téléviseur.
    let mut s = session(&app);
    s.menu = false;
    s.show_stats = true;
    if let Some(st) = s.stats.as_mut() {
        st.latency_ms = None;
        st.path = [None, None, None, None, Some(0.6), Some(12.3)];
    }
    app.session = Some(s);
    shot(&mut app, &mut cv, &assets, Some(&video), dir, "18e-session-statistiques-sans-mesures");

    let mut s = session(&app);
    s.streamed = false;
    s.phase = Phase::Ended { error: Some(if en { "Admin did not answer: is the computer still on the network?" } else { "Admin ne répond plus : l'ordinateur est-il toujours sur le réseau ?" }.into()) };
    app.session = Some(s);
    app.focus = Target::Back;
    shot(&mut app, &mut cv, &assets, None, dir, "19-session-echec");

    let mut s = session(&app);
    s.phase = Phase::Ended { error: Some(if en { "the computer is no longer responding" } else { "l'ordinateur ne répond plus" }.into()) };
    app.session = Some(s);
    shot(&mut app, &mut cv, &assets, None, dir, "19b-session-fin");

    // KyberNow Share : rejoindre, le panneau de l'hôte, la session d'invité.
    share_shots(&mut app, &mut cv, &assets, &video, dir, en);
    // Hors de chez soi (docs/relais.md) : l'accueil, l'attente de l'hôte, ses demandes, une session par le relais.
    relay_shots(&mut app, &mut cv, &assets, &video, dir);
    // Le prêt de l'ordinateur (docs/pret.md) : l'ami (carte, attente, compte d'ami, session d'emprunt), l'hôte.
    lend_shots(&mut app, &mut cv, &assets, &video, dir);
    recording_shots(&mut app, &mut cv, &assets, &video, dir);
    // Les consoles PlayStation (docs/playstation.md ; textes : docs/link-ui.md, « Consoles PlayStation »).
    playstation_shots(&mut app, &mut cv, &assets, &video, dir);
    // Les comptes KyberNow (docs/comptes.md) : accueil vide, code, accueil avec un compte, réglages.
    account_shots(en, &mut cv, &assets, dir);
    // « Envoyer le journal » (docs/link-ui.md, « Réglages de l'app › À propos ») : la ligne, puis les étapes.
    log_shots(en, &mut cv, &assets, dir);
    // Tout à la fois : les menus, les panneaux et les rangées les plus chargés.
    full_shots(en, &mut cv, &assets, &video, dir);
}

// MARK: - Envoyer le journal

fn log_shots(en: bool, cv: &mut Canvas, assets: &Assets, dir: &Path) {
    use crate::log_send::{LogDeposit, LogFail, LogRemote};
    let mut app = empty(en);
    app.open_settings(true, Screen::Home);
    app.section = crate::app::APP_SECTIONS.iter().position(|s| *s == Section::About).unwrap_or(0);
    app.focus = Target::Setting(Setting::SendLog);
    shot(&mut app, cv, assets, None, dir, "80-a-propos-journal");
    app.log_send();
    shot(&mut app, cv, assets, None, dir, "81-journal-preparation");
    let deposit = LogDeposit {
        relay: String::new(),
        id: "Q2xhdWRlLUtOSjEtZGVwb3Q".into(),
        owner: "jeton".into(),
        url: "https://share.kybernow.app/journal/Q2xhdWRlLUtOSjEtZGVwb3Q#k=AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8".into(),
        until: Instant::now() + Duration::from_secs(3600),
    };
    app.log_sent(app.log_attempt, Ok(deposit));
    shot(&mut app, cv, assets, None, dir, "82-journal-qr-code");
    app.log_state(app.log_attempt, LogRemote::Opened);
    shot(&mut app, cv, assets, None, dir, "83-journal-ouvert");
    app.log_send();
    app.log_sent(app.log_attempt, Err(LogFail::Unreachable));
    shot(&mut app, cv, assets, None, dir, "84-journal-relais-injoignable");
}

// MARK: - Comptes KyberNow

fn kn_lea() -> crate::model::KnAccount {
    crate::model::KnAccount { relay: "share.kybernow.app".into(), token: "jeton".into(), account: crate::model::KnUser { id: "acc_lea".into(), name: "Léa Martin".into(), email: "lea@exemple.org".into() }, ..Default::default() }
}

fn kn_computer(station: &str, name: &str, owner: Option<&str>) -> crate::model::KnComputer {
    crate::model::KnComputer {
        account: kn_lea().key(),
        relay: "share.kybernow.app".into(),
        station: station.into(),
        name: name.into(),
        mine: owner.is_none(),
        owner: crate::model::KnOwner { kind: "person".into(), name: owner.unwrap_or("Léa Martin").into(), ..Default::default() },
        online: true,
        admin_fp: Some(format!("sha256:{station}")),
        ..Default::default()
    }
}

fn kn_code() -> crate::accounts::TvCodeUi {
    crate::accounts::TvCodeUi {
        code: "KQ7M-4XPA".into(),
        url_label: "share.kybernow.app/tv".into(),
        url_complete: "https://share.kybernow.app/compte/appareil?code=KQ7M-4XPA".into(),
        relay: "share.kybernow.app".into(),
        expires_at: crate::model::now_secs() + 9 * 60 - 20,
    }
}

/// Le téléviseur sans ordinateur.
fn empty(en: bool) -> App {
    let demo = demo(en);
    let mut app = App::new(Store::default());
    app.tv = demo.tv.clone();
    app.net = demo.net.clone();
    app
}

/// Un compte connecté : ses ordinateurs à l'accueil, à côté d'un ordinateur appairé, avec leurs pastilles (calculées
/// par le pilote, ici écrites à la main).
fn with_account(en: bool) -> App {
    let mut app = demo(en);
    app.store.hosts.truncate(1);
    app.found.clear();
    app.store.put_account(kn_lea());
    let list = vec![kn_computer("st_atelier", "Bureau", None), kn_computer("st_hugo", "PC d'Hugo", Some("Hugo Bernard"))];
    app.account_computers(&kn_lea().key(), list.clone());
    app.set_account_hosts(&list, std::collections::HashMap::new());
    let ids: Vec<String> = app.store.account_hosts.iter().map(|a| a.id.clone()).collect();
    let mut origins = std::collections::HashMap::new();
    origins.insert("a".to_string(), crate::i18n::tr("Appairé", "Paired").to_string());
    origins.insert(ids[0].clone(), crate::i18n::tr("Compte", "Account").to_string());
    origins.insert(ids[1].clone(), if en { "Opened by Hugo".to_string() } else { "Ouvert par Hugo".to_string() });
    app.accounts.origins = origins;
    app.live.insert(ids[0].clone(), HostLive { online: Online::Away, ..Default::default() });
    app.live.insert(ids[1].clone(), HostLive { online: Online::Offline, ..Default::default() });
    app
}

/// Les comptes KyberNow (docs/link-ui.md, « Comptes KyberNow »).
fn account_shots(en: bool, cv: &mut Canvas, assets: &Assets, dir: &Path) {
    let mut app = empty(en);
    app.go(Screen::Home);
    shot(&mut app, cv, assets, None, dir, "40-comptes-accueil-vide");
    app.activate(Target::AccountSignIn);
    shot(&mut app, cv, assets, None, dir, "41a-comptes-code-demande");
    let attempt = app.accounts.flow.attempt;
    app.account_code(attempt, Ok(kn_code()));
    shot(&mut app, cv, assets, None, dir, "41-comptes-code");
    app.account_signed_in(attempt, Err(crate::accounts::SignInFail::Denied));
    shot(&mut app, cv, assets, None, dir, "42-comptes-code-refuse");
    app.activate(Target::AccountOtherRelay);
    for c in "relais.exemple.org:9443".chars() {
        app.nav(crate::app::Nav::Char(c));
    }
    app.activate(Target::AccountRelayGo);
    shot(&mut app, cv, assets, None, dir, "43a-comptes-autre-relais-verification");
    // La réponse du relais (textes du cœur, recopiés ici) : sans comptes.
    let seq = app.accounts.flow.check_seq;
    app.account_probed(
        seq,
        Ok(crate::accounts::RelayProbeUi {
            accounts: false,
            approval: false,
            status: crate::i18n::tr("Relais joint · version 0.11.11 · sans comptes", "Relay reached · version 0.11.11 · no accounts").into(),
            help: Some(crate::i18n::tr("Ce relais n'a pas de comptes KyberNow. Vos ordinateurs s'en servent par leur Station (Admin › Hors de chez vous).", "This relay has no KyberNow accounts. Your computers use it through their Station (Admin › Away from home).").into()),
        }),
    );
    shot(&mut app, cv, assets, None, dir, "43-comptes-autre-relais");
    // Un relais privé (appareils approuvés) : « Demander l'accès », puis l'attente de l'accord du gestionnaire.
    private_relay(&mut app);
    app.focus = Target::AccountRelayGo;
    shot(&mut app, cv, assets, None, dir, "43b-comptes-relais-prive");
    app.activate(Target::AccountRelayGo);
    access_pending(&mut app);
    shot(&mut app, cv, assets, None, dir, "43c-comptes-relais-prive-attente");

    let mut app = with_account(en);
    app.store.selected = Some(app.store.account_hosts[0].id.clone());
    app.go(Screen::Home);
    shot(&mut app, cv, assets, None, dir, "44-comptes-accueil");
    // Le bouton du compte : son menu (une rubrique par compte).
    app.activate(Target::AccountMenu);
    shot(&mut app, cv, assets, None, dir, "44b-comptes-menu");
    app.store.put_account(crate::model::KnAccount { relay: "relais.exemple.org:9443".into(), token: "jeton".into(), account: crate::model::KnUser { id: "acc_hugo".into(), name: "Hugo Bernard".into(), email: "hugo@exemple.org".into() }, ..Default::default() });
    shot(&mut app, cv, assets, None, dir, "44c-comptes-menu-deux-comptes");
    app.store.accounts.truncate(1);
    app.go(Screen::Home);
    app.open_settings(true, Screen::Home);
    app.section = crate::app::APP_SECTIONS.iter().position(|s| *s == Section::Accounts).unwrap_or(1);
    app.focus = Target::Setting(crate::app::Setting::AccountManage(0));
    // La clé de l'appareil réglée : « Code de cet appareil : {code} » en bas.
    app.accounts.device_code = Some("KQ7M-4XPA".into());
    shot(&mut app, cv, assets, None, dir, "45-comptes-reglages");
    app.adjust_for_preview(crate::app::Setting::AccountSignOut(0));
    shot(&mut app, cv, assets, None, dir, "46-comptes-se-deconnecter");
    app.dialog = None;
    app.adjust_for_preview(crate::app::Setting::AccountManage(0));
    shot(&mut app, cv, assets, None, dir, "47-comptes-gerer");
    watch_shots(en, cv, assets, dir);
}

/// « Continuer » sur un relais privé sans comptes (appareils approuvés), avec les textes du cœur.
fn private_relay(app: &mut App) {
    app.activate(Target::AccountRelayGo);
    let seq = app.accounts.flow.check_seq;
    let probe = crate::accounts::RelayProbeUi {
        accounts: false,
        approval: true,
        status: crate::i18n::core_text("account.probe_no_accounts", &[("version", "0.11.12")]),
        help: Some(crate::i18n::core_text("account.probe_no_accounts_help", &[])),
    };
    app.account_probed(seq, Ok(probe));
}

/// « Demander l'accès » pressé, la demande notée par le relais : l'attente de l'accord du gestionnaire (texte du cœur).
fn access_pending(app: &mut App) {
    let (attempt, seq) = (app.accounts.flow.attempt, app.accounts.flow.access_seq);
    let request = crate::accounts::AccessRequestUi { relay: "relais.exemple.org:9443".into(), code: "KQ7M-4XPA".into(), status: "pending".into() };
    let text = crate::i18n::core_text("account.access_waiting", &[("code", "KQ7M-4XPA")]);
    app.account_access(attempt, seq, Ok((request, text)));
}

/// Les droits du compte sur « Bureau » (le premier ordinateur du compte de `with_account`).
fn set_rights(app: &mut App, rights: &[&str]) {
    if let Some(c) = app.store.account_computers.iter_mut().find(|c| c.station == "st_atelier") {
        c.rights = rights.iter().map(|r| r.to_string()).collect();
    }
}

/// La session de qui regarde « Bureau », à deux écrans : celui regardé, le second.
fn watch_session(app: &App) -> SessionUi {
    let host = app.store.account_hosts.first().map(|a| a.id.clone()).unwrap_or_default();
    let screens = vec![(7, crate::i18n::tr("Écran 1 — 3840 × 2160", "Screen 1 — 3840 × 2160").to_string()), (8, crate::i18n::tr("Écran 2 — 1920 × 1080", "Screen 2 — 1920 × 1080").to_string())];
    let mut s = SessionUi::watcher("share:g1", "Bureau", ShareRole::Spectator, crate::app::WatchUi { host, screens, menu: true, display: 7 });
    s.phase = Phase::Streaming;
    s.streamed = true;
    s.stats = Some(Stats { latency_ms: Some(9.4), fps: 60.0, mbps: 22.0, lost: 0, mode: "3840 × 2160".into(), codec: "HEVC".into(), hdr: false, ..Default::default() });
    s.started = Instant::now() - Duration::from_millis(400);
    if let Some(g) = s.guest.as_mut() {
        g.image = Some("1080p · 60 Hz".into());
    }
    s
}

/// Regarder (docs/link-ui.md, lignes « Regarder… » de « Comptes KyberNow ») : « Regarder » à la place de « Se
/// connecter » (droit seul), à côté de « Réglages » (les deux droits), un refus, la connexion « Regarder Bureau », le menu
/// (« Écran », « Arrêter de regarder »), la liste des écrans.
fn watch_shots(en: bool, cv: &mut Canvas, assets: &Assets, dir: &Path) {
    let mut app = with_account(en);
    let host = app.store.account_hosts[0].id.clone();
    app.store.selected = Some(host.clone());
    set_rights(&mut app, &["view"]);
    app.go(Screen::Home);
    shot(&mut app, cv, assets, None, dir, "48-regarder-accueil");
    app.watch(&host);
    app.watch_failed(&host, crate::i18n::tr("Bureau est prêté en ce moment.", "Bureau is lent right now.").into());
    shot(&mut app, cv, assets, None, dir, "48b-regarder-refus");
    app.toast = None;
    set_rights(&mut app, &["session", "view"]);
    app.focus = Target::Watch;
    shot(&mut app, cv, assets, None, dir, "48c-regarder-deux-droits");
    let mut s = watch_session(&app);
    s.phase = Phase::Connecting;
    s.streamed = false;
    app.session = Some(s);
    app.screen = Screen::Session;
    app.focus = Target::CancelConnect;
    shot(&mut app, cv, assets, None, dir, "48d-regarder-connexion");
    let mut s = watch_session(&app);
    s.menu = true;
    app.session = Some(s);
    app.focus = Target::Menu(MenuItem::Screen);
    shot(&mut app, cv, assets, None, dir, "48e-regarder-menu");
    app.activate(Target::Menu(MenuItem::Screen));
    shot(&mut app, cv, assets, None, dir, "48f-regarder-ecrans");
    app.session = None;
    app.go(Screen::Home);
}

/// Une PS5 associée avec deux comptes, une PS4 trouvée sur le réseau, un appareil qui attend un envoi.
fn playstation_demo(app: &mut App) {
    use crate::ps::{PsFound, PsLive, PsState, PsWaiting};
    let ps = &mut app.store.playstation;
    *ps = Default::default();
    let (a, _) = ps.put_account("AAAAAAAAAAE=", Some("MonsieurNours".into()));
    let (b, _) = ps.put_account("AAAAAAAAAAI=", Some("Lea_42".into()));
    let c = ps.put_console("F8461C0A1B2C", "PS5-Salon", "PS5", "ps5_v1", Some("192.168.1.110"));
    c.pairings.insert(a.clone(), serde_json::json!({}));
    c.pairings.insert(b, serde_json::json!({}));
    c.account = Some(a);
    app.ps.found = vec![
        PsFound { address: "192.168.1.110".into(), host_id: "F8461C0A1B2C".into(), name: "PS5-Salon".into(), model: "PS5".into(), state: PsState::On, target: "ps5_v1".into(), running_app: Some("Astro Bot".into()) },
        PsFound { address: "192.168.1.111".into(), host_id: "A0B1C2D3E4F5".into(), name: "PS4-Chambre".into(), model: "PS4".into(), state: PsState::Standby, target: "ps4_v10".into(), running_app: None },
    ];
    app.ps.live.insert("F8461C0A1B2C".into(), PsLive { state: PsState::On, running_app: Some("Astro Bot".into()), seen: Some(Instant::now()) });
    app.ps.add.waiting = vec![PsWaiting { name: "Apple TV du salon".into(), platform: "tvos".into(), address: "192.168.1.60:52011".into() }];
    app.tv.hdr = true;
    app.tv.hdr_decoder = true;
}

/// Les consoles PlayStation : l'accueil (allumée, en veille, plusieurs comptes, réveil), l'écran « PlayStation » de
/// l'ajout (comptes et consoles, recevoir, saisie à la main, choix du compte, code, envoi), les réglages, la partie
/// (connexion, barre, mesures, clavier de la console, fin).
fn playstation_shots(app: &mut App, cv: &mut Canvas, assets: &Assets, video: &Pixmap, dir: &Path) {
    use crate::ps::{PsPairing, PsSessionUi, PsState, PsStats, PsStep, PsTarget};
    let saved = app.store.playstation.clone();
    let saved_selected = app.store.selected.clone();
    playstation_demo(app);
    app.session = None;
    app.store.selected = Some("ps:F8461C0A1B2C".into());
    app.go(Screen::Home);
    shot(app, cv, assets, None, dir, "30-console-accueil");
    app.focus = Target::Ps(PsTarget::HdrChip);
    shot(app, cv, assets, None, dir, "30b-console-accueil-hdr");
    app.focus = Target::Ps(PsTarget::AccountChip);
    let _ = app.activate(Target::Ps(PsTarget::AccountChip));
    shot(app, cv, assets, None, dir, "30c-console-choix-du-compte");
    app.ps.account_menu = false;
    app.ps.live.get_mut("F8461C0A1B2C").unwrap().state = PsState::Standby;
    app.focus = Target::Ps(PsTarget::Primary);
    shot(app, cv, assets, None, dir, "30d-console-en-veille");
    app.ps.waking = Some("F8461C0A1B2C".into());
    shot(app, cv, assets, None, dir, "30e-console-reveil");
    app.ps.waking = None;
    app.ps.live.get_mut("F8461C0A1B2C").unwrap().state = PsState::On;
    app.focus = Target::Ps(PsTarget::FoundCard(0));
    shot(app, cv, assets, None, dir, "30f-console-sur-le-reseau");

    // L'ajout : l'écran « PlayStation ».
    app.add.step = AddStep::Code;
    app.go(Screen::Add);
    app.focus = Target::Ps(PsTarget::OpenTab);
    shot(app, cv, assets, None, dir, "31-ajout-playstation-bouton");
    let _ = app.ps_open(Screen::Add);
    app.ps.add.step = PsStep::Main;
    app.ps.add.waiting = vec![crate::ps::PsWaiting { name: "Apple TV du salon".into(), platform: "tvos".into(), address: "192.168.1.60:52011".into() }];
    app.focus = Target::Ps(PsTarget::Pair(1));
    shot(app, cv, assets, None, dir, "31b-ajout-playstation");
    let _ = app.activate(Target::Ps(PsTarget::Receive));
    app.ps.add.receive_code = Some("482913".into());
    shot(app, cv, assets, None, dir, "31c-recevoir");
    app.ps.add.receive_expired = true;
    shot(app, cv, assets, None, dir, "31d-recevoir-expire");
    let _ = app.activate(Target::Ps(PsTarget::Manual));
    app.ps.add.manual_id = "2961472053014".into();
    app.ps.add.manual_name = "Hugo".into();
    app.ps.add.manual_field = crate::ps::ManualField::Name;
    shot(app, cv, assets, None, dir, "31e-saisie-a-la-main");
    let _ = app.ps_back();
    let p = PsPairing { host_id: "A0B1C2D3E4F5".into(), name: "PS4-Chambre".into(), model: "PS4".into(), address: "192.168.1.111".into(), target: "ps4_v10".into(), account: None };
    let _ = app.ps_start_pairing(p);
    shot(app, cv, assets, None, dir, "31f-avec-quel-compte");
    let _ = app.activate(Target::Ps(PsTarget::Choose(0)));
    app.ps.add.code = "1234".into();
    shot(app, cv, assets, None, dir, "31g-code-de-la-console");
    app.ps.add.code = "12345678".into();
    app.ps_pair_failed(crate::ps::PairError::WrongCode);
    shot(app, cv, assets, None, dir, "31h-code-refuse");
    app.ps.add.pairing = None;
    app.ps.add.message = None;
    let _ = app.ps_back();
    let _ = app.activate(Target::Ps(PsTarget::SendTo(0)));
    app.ps.add.send_code = "48291".into();
    shot(app, cv, assets, None, dir, "31i-envoyer");
    app.ps.add.message = None;
    app.ps.add.step = PsStep::Main;
    app.ps.dialog = Some(crate::ps::PsDialog::RemoveAccount(app.store.playstation.accounts[0].id.clone()));
    app.focus = Target::Ps(PsTarget::DialogCancel);
    shot(app, cv, assets, None, dir, "31j-retirer-un-compte");
    app.ps.dialog = None;

    // Les réglages d'une console.
    app.ps_open_settings("F8461C0A1B2C", Screen::Home);
    app.focus = Target::Ps(PsTarget::Setting(crate::ps::PsSetting::Resolution));
    shot(app, cv, assets, None, dir, "32-console-reglages-image");
    let _ = app.activate(Target::Ps(PsTarget::Section(1)));
    shot(app, cv, assets, None, dir, "32b-console-reglages-commandes");
    let _ = app.activate(Target::Ps(PsTarget::Section(2)));
    shot(app, cv, assets, None, dir, "32c-console-reglages-console");

    // La partie : la connexion (l'écran d'un ordinateur), la barre, les mesures, le clavier de la console, la fin.
    let mut s = SessionUi::new("ps:F8461C0A1B2C", "PS5-Salon", Profile::Jeu, false);
    s.ps = Some(PsSessionUi { host_id: "F8461C0A1B2C".into(), waking: true, ..Default::default() });
    s.phase = Phase::Connecting;
    s.started = Instant::now() - Duration::from_millis(400);
    app.session = Some(s);
    app.screen = Screen::Session;
    app.focus = Target::CancelConnect;
    shot(app, cv, assets, None, dir, "33-console-connexion");
    let stats = PsStats { width: 1920, height: 1080, fps_target: 60, hevc: true, hdr: true, target_kbps: 15_000, fps: 59.0, mbps: 12.4, lost: 3, recovered: 2 };
    if let Some(s) = app.session.as_mut() {
        s.phase = Phase::Streaming;
        s.streamed = true;
        s.menu = true;
        s.ps.as_mut().unwrap().stats = Some(stats);
    }
    app.focus = Target::Menu(MenuItem::Resume);
    shot(app, cv, assets, Some(video), dir, "33b-console-barre");
    if let Some(s) = app.session.as_mut() {
        s.menu = false;
        s.show_stats = true;
    }
    shot(app, cv, assets, Some(video), dir, "33c-console-mesures");
    if let Some(s) = app.session.as_mut() {
        s.show_stats = false;
        s.ps.as_mut().unwrap().keyboard = Some("Astro".into());
    }
    app.focus = Target::Key('b');
    shot(app, cv, assets, Some(video), dir, "33d-console-clavier");
    if let Some(s) = app.session.as_mut() {
        s.ps.as_mut().unwrap().keyboard = None;
    }
    app.ps_ended(crate::ps::PsEnd::InUse);
    shot(app, cv, assets, None, dir, "33e-console-fin");
    app.session = None;
    app.store.playstation = saved;
    app.store.selected = saved_selected;
    app.ps = Default::default();
}

/// L'ordinateur de Matthieu, emprunté avec un compte d'ami (prêt de l'ordinateur).
fn borrowed() -> Borrowed {
    Borrowed { id: "lend:m".into(), host: "Matthieu".into(), computer: "PC-SALON".into(), address: "192.168.1.42".into(), port: 24811, fingerprint: Some("sha256:3e:91:0a:7c".into()), relay: None, sid: None, login: "lea".into(), password: "secret".into(), remember: true, hdr: true }
}

/// Un emprunt à l'image : l'ordinateur de Matthieu, jusqu'à dans 1 h 20.
fn borrow_session() -> SessionUi {
    let until = crate::model::now_secs() + 80 * 60 + 30;
    let mut s = SessionUi::borrower("lend:m", BorrowSessionUi::new("Matthieu", "PC-SALON", Some(until), BorrowSource::Account { id: "lend:m".into(), attempt: 1 }));
    s.phase = Phase::Streaming;
    s.streamed = true;
    s.stats = Some(Stats { latency_ms: Some(9.4), fps: 60.0, mbps: 40.0, lost: 0, mode: "3840 × 2160".into(), codec: "HEVC".into(), hdr: true, ..Default::default() });
    s.hdr = Some(crate::app::HdrUi { on: true, reason: None });
    s
}

/// La vue du prêt chez l'hôte : un code de séance, et une demande s'il en faut une.
fn lend_view(code: bool, request: bool) -> LendHostView {
    LendHostView {
        enabled: true,
        code: code.then(|| LendCodeUi { code: "731402".into(), link: "kybernow://join?host=192.168.1.42&port=24811&code=731402".into(), web: "https://192.168.1.42:24811/link/?join=731402".into(), duration: Some(7200), steam: LendSteam::Friend, relay: None, relay_since: None }),
        requests: if request { vec![LendRequestUi { id: "r1".into(), name: "Léa".into(), app: "ios".into(), via_relay: true, ..Default::default() }] } else { Vec::new() },
        ..Default::default()
    }
}

/// Le prêt de l'ordinateur (docs/pret.md ; textes : docs/link-ui.md, « Prêt de l'ordinateur ») : chez l'ami, la carte
/// « Ordinateur de {hôte} », l'attente, « Avec un compte d'ami », un code de prêt dans « Rejoindre », la session
/// d'emprunt (menu, « Rendre l'ordinateur », fins) ; chez l'hôte, le panneau « Prêter l'ordinateur… » et l'accueil de
/// l'ordinateur prêté.
/// L'enregistrement d'essai, avec les textes de link-ui dans la langue de la capture.
pub fn recording_sample(allowed: bool, active: bool, guest: bool, elapsed: u64) -> crate::app::RecordingUi {
    use crate::i18n::tr;
    crate::app::RecordingUi {
        allowed,
        active,
        guest,
        elapsed,
        since: Instant::now(),
        texts: crate::app::RecordingTexts {
            record: tr("Enregistrer", "Record").into(),
            stop: tr("Arrêter l'enregistrement", "Stop recording").into(),
            on_computer: tr("Sur l'ordinateur", "On the computer").into(),
            guest_pill: tr("Enregistrement", "Recording").into(),
            guest_tooltip: tr("Atelier enregistre la session.", "Atelier is recording the session.").into(),
            disabled: tr("L'enregistrement est coupé sur cet ordinateur (Admin › Enregistrements).", "Recording is turned off on this computer (Admin › Recordings).").into(),
        },
    }
}

/// L'enregistrement de la session (docs/link-ui.md, « Enregistrement de la session ») : la tuile « Enregistrer »,
/// pendant (« Arrêter l'enregistrement », le temps en rouge), coupé dans Admin, la tuile inactive d'un invité.
fn recording_shots(app: &mut App, cv: &mut Canvas, assets: &Assets, video: &Pixmap, dir: &Path) {
    app.screen = Screen::Session;
    for (rec, name) in [(recording_sample(true, false, false, 0), "27-enregistrer"), (recording_sample(true, true, false, 134), "27b-enregistrement"), (recording_sample(false, false, false, 0), "27c-enregistrement-coupe")] {
        let mut s = session(app);
        s.recording = Some(rec);
        app.session = Some(s);
        app.focus = Target::Menu(MenuItem::Record);
        shot(app, cv, assets, Some(video), dir, name);
    }
    let mut s = guest_session(ShareRole::Spectator);
    s.menu = true;
    s.recording = Some(recording_sample(true, true, true, 40));
    app.session = Some(s);
    app.focus = Target::Menu(MenuItem::Resume);
    shot(app, cv, assets, Some(video), dir, "27d-enregistrement-invite");
    app.session = None;
}

fn lend_shots(app: &mut App, cv: &mut Canvas, assets: &Assets, video: &Pixmap, dir: &Path) {
    let now = crate::model::now_secs();
    let hour = now - now % 3600;
    app.session = None;
    app.pointer = None;
    app.store.borrowed = vec![borrowed()];
    app.store.selected = Some("lend:m".into());
    app.lend_live.insert("lend:m".into(), LendLive { state: Some(LendState::Free), slot: Some(LendSlotUi { now: true, start: hour - 3600, end: hour + 3 * 3600 }) });
    app.go(Screen::Home);
    shot(app, cv, assets, None, dir, "24-pret-accueil");
    app.lend_live.insert("lend:m".into(), LendLive { state: Some(LendState::Busy), slot: None });
    app.borrow = BorrowUi { id: "lend:m".into(), busy: true, waiting: true, ..BorrowUi::default() };
    app.focus = Target::BorrowCancel;
    shot(app, cv, assets, None, dir, "24b-pret-attente");
    app.borrow = BorrowUi::default();
    app.friend = FriendForm { login: "lea".into(), password: "secret".into(), ..FriendForm::default() };
    app.add.step = AddStep::Friend;
    app.go(Screen::Add);
    shot(app, cv, assets, None, dir, "24c-pret-compte-ami");
    app.add.step = AddStep::Code;
    app.friend = FriendForm::default();
    // Un lien d'invitation avec le prénom de l'hôte (paramètres de lancement) : sa Station, l'identifiant rempli.
    app.go(Screen::Home);
    app.open_link(LinkUi::Invite(InviteUi { address: "192.168.1.42".into(), port: 24811, fingerprint: Some("sha256:3e:91:0a:7c".into()), login: "lea".into(), name: Some("Matthieu".into()), ..InviteUi::default() }));
    shot(app, cv, assets, None, dir, "24e-pret-invitation");
    app.add.step = AddStep::Code;
    app.friend = FriendForm::default();
    // Un lien d'invitation illisible : l'avis sur l'accueil.
    app.go(Screen::Home);
    app.open_link(LinkUi::BadInvite);
    shot(app, cv, assets, None, dir, "24f-pret-lien-illisible");
    app.toast = None;
    // Le mot de passe n'est pas retenu : « Emprunter » le redemande.
    app.store.borrowed[0].remember = false;
    app.store.borrowed[0].password.clear();
    app.lend_live.insert("lend:m".into(), LendLive { state: Some(LendState::Free), slot: None });
    app.go(Screen::Home);
    app.activate(Target::Borrow);
    shot(app, cv, assets, None, dir, "24g-pret-mot-de-passe");
    app.store.borrowed = vec![borrowed()];
    app.add.step = AddStep::Code;
    app.friend = FriendForm::default();
    // « Retirer cet ordinateur » : la confirmation.
    app.go(Screen::Home);
    app.dialog = Some(Dialog::Remove { host: "lend:m".into(), name: borrowed().title() });
    app.focus = Target::DialogCancel;
    shot(app, cv, assets, None, dir, "24h-pret-retirer");
    app.dialog = None;

    // Invitations : « Rejoindre avec un code » tombe sur un code d'invitation : « Ajouter {ordinateur} », le mot de
    // passe (masqué, puis affiché), l'appel, le refus sous le champ.
    app.join = JoinState { name: "LG OLED83G2".into(), code: "123456".into(), busy: true, attempt: 1, ..JoinState::new() };
    app.screen = Screen::Join;
    app.join_invited(1, "PC du salon");
    shot(app, cv, assets, None, dir, "24i-invitation");
    app.invitation.password = "k7mq-p2xa-9fz3".into();
    app.focus = Target::InvitationReveal;
    shot(app, cv, assets, None, dir, "24j-invitation-mot-de-passe");
    app.invitation.reveal = true;
    app.invitation.busy = true;
    app.focus = Target::InvitationCancel;
    shot(app, cv, assets, None, dir, "24k-invitation-ajout");
    app.invitation.busy = false;
    app.invitation.message = Some(crate::i18n::tr("Mot de passe refusé.", "Password refused.").into());
    app.focus = Target::Key('1');
    shot(app, cv, assets, None, dir, "24l-invitation-refus");
    app.invitation = InvitationForm::default();
    app.add.step = AddStep::Code;
    app.join = JoinState::new();
    app.join = JoinState { name: "Léa".into(), code: "731402".into(), busy: true, waiting: true, lending: true, wait_host: Some("Matthieu".into()), ..JoinState::new() };
    app.go(Screen::Join);
    app.focus = Target::JoinCancel;
    shot(app, cv, assets, None, dir, "24d-pret-code-attente");
    app.join = JoinState::new();

    // La session d'emprunt : le menu, « Rendre l'ordinateur », la fin dite par le prêt, la fin sans le prêt.
    let mut s = borrow_session();
    s.menu = true;
    app.session = Some(s);
    app.screen = Screen::Session;
    app.focus = Target::Menu(MenuItem::Resume);
    shot(app, cv, assets, Some(video), dir, "25-emprunt-menu");
    app.dialog = Some(Dialog::GiveBack { host: "Matthieu".into() });
    app.focus = Target::DialogCancel;
    shot(app, cv, assets, Some(video), dir, "25b-emprunt-rendre");
    app.dialog = None;
    let mut s = borrow_session();
    s.phase = Phase::Ended { error: Some(crate::i18n::tr("Matthieu a repris l'ordinateur.", "Matthieu took back the computer.").into()) };
    if let Some(b) = s.borrow.as_mut() {
        b.ended_by_lend = true;
    }
    app.session = Some(s);
    app.focus = Target::Back;
    shot(app, cv, assets, None, dir, "25c-emprunt-fin");
    let mut s = borrow_session();
    s.phase = Phase::Ended { error: Some(crate::i18n::tr("L'ordinateur prêté ne répond plus.", "The lent computer is not responding.").into()) };
    app.session = Some(s);
    app.focus = Target::ComeBack;
    shot(app, cv, assets, None, dir, "25d-emprunt-revenir");
    app.store.borrowed.clear();
    app.store.selected = Some("a".into());

    // L'hôte : la tuile du menu, le panneau sans code, avec un code, avec une demande ; l'accueil de l'ordinateur prêté.
    let mut s = session(app);
    s.lend = Some(lend_view(false, true));
    app.session = Some(s);
    app.screen = Screen::Session;
    app.focus = Target::Menu(MenuItem::Lend);
    shot(app, cv, assets, Some(video), dir, "26-pret-menu");
    let mut s = session(app);
    s.menu = false;
    s.lend_panel = true;
    app.session = Some(s);
    app.focus = Target::LendCreate;
    shot(app, cv, assets, Some(video), dir, "26b-pret-panneau");
    app.store.app.lend_warned = true;
    if let Some(s) = app.session.as_mut() {
        s.lend = Some(lend_view(true, false));
    }
    app.focus = Target::LendCancelCode;
    shot(app, cv, assets, Some(video), dir, "26c-pret-code");
    // Le relais du code : le lien du relais en préparation (l'indicateur d'attente à la place du QR code), puis le
    // relais pas joignable (le lien du réseau, « Pas encore joignable hors de chez vous. »).
    let relay_code = |relay: ShareRelay, since: Option<Instant>| {
        let mut v = lend_view(true, false);
        if let Some(c) = v.code.as_mut() {
            c.relay = Some(relay);
            c.relay_since = since;
        }
        v
    };
    if let Some(s) = app.session.as_mut() {
        s.lend = Some(relay_code(ShareRelay::Connecting, Some(Instant::now())));
    }
    shot(app, cv, assets, Some(video), dir, "26c2-pret-code-relais-preparation");
    if let Some(s) = app.session.as_mut() {
        s.lend = Some(relay_code(ShareRelay::Connecting, Instant::now().checked_sub(crate::app::RELAY_LINK_WAIT + Duration::from_secs(1))));
    }
    shot(app, cv, assets, Some(video), dir, "26c3-pret-code-relais-muet");
    if let Some(s) = app.session.as_mut() {
        s.lend = Some(lend_view(false, true));
    }
    app.focus = Target::LendAccept(0);
    shot(app, cv, assets, Some(video), dir, "26d-pret-demande");
    // La demande d'un créneau : son texte, « Accepter » seul.
    if let Some(s) = app.session.as_mut() {
        let mut v = lend_view(false, true);
        v.requests[0].slot = true;
        v.requests[0].via_relay = false;
        s.lend = Some(v);
    }
    shot(app, cv, assets, Some(video), dir, "26d2-pret-demande-creneau");
    // Le prêt n'est pas possible sur cet ordinateur : le panneau réduit à la raison.
    app.live.insert("a".into(), HostLive { lend: Some(LendAvail::Impossible), ..app.live.get("a").cloned().unwrap_or_default() });
    if let Some(s) = app.session.as_mut() {
        s.lend = None;
    }
    app.focus = Target::LendClose;
    shot(app, cv, assets, Some(video), dir, "26d3-pret-impossible");
    app.live.insert("a".into(), HostLive { lend: Some(LendAvail::Available), ..app.live.get("a").cloned().unwrap_or_default() });
    app.store.app.lend_warned = false;
    app.session = None;
    let lent = |notice: Option<(LendNoticeKind, u64)>| LendHostView { enabled: true, state: LendHostState::Lent, borrower: Some(("Léa".into(), Some(hour + 3 * 3600))), notice, ..Default::default() };
    app.live.insert("a".into(), HostLive { lend_view: Some(lent(None)), ..app.live.get("a").cloned().unwrap_or_default() });
    app.go(Screen::Home);
    app.focus = Target::TakeBack;
    shot(app, cv, assets, None, dir, "26e-pret-accueil-prete");
    app.live.insert("a".into(), HostLive { lend_view: Some(lent(Some((LendNoticeKind::TakenBack, now + 102)))), ..app.live.get("a").cloned().unwrap_or_default() });
    app.focus = Target::TakeBackNow;
    shot(app, cv, assets, None, dir, "26f-pret-accueil-reprise");
    app.live.insert("a".into(), HostLive { lend_view: None, ..app.live.get("a").cloned().unwrap_or_default() });
    app.go(Screen::Home);
}

// MARK: - Tout à la fois

/// Un partage plein : quatre invités aux noms longs, trois demandes qui attendent, le relais joint.
fn full_share() -> ShareView {
    let mut v = relay_view(Some(ShareRelay::Joined));
    let asking: Vec<ShareGuest> = ["Maximilien", "Anne-Charlotte", "Jean-Baptiste"]
        .iter()
        .enumerate()
        .map(|(i, n)| ShareGuest { id: format!("d{i}"), name: n.to_string(), role: ShareRole::Spectator, app: "android".into(), since: Some(crate::model::now_secs() as i64 - 20), quality: None, pending: true, via_relay: true })
        .collect();
    v.guests = shared_view().guests;
    v.guests[0].name = "Marie-Antoinette".into();
    v.guests.extend(asking);
    v
}

/// Les mesures les plus longues.
fn long_stats() -> Stats {
    Stats { latency_ms: Some(118.9), fps: 120.0, mbps: 1000.0, lost: 12_345, mode: "3840 × 2160".into(), codec: "H.264".into(), hdr: true, path: [Some(10.9), Some(13.2), Some(10.3), Some(101.6), Some(10.6), Some(12.3)], ..Default::default() }
}

/// Tout à la fois : les menus et les panneaux les plus chargés, pour chaque rôle (hôte, invité, spectateur, ami qui
/// emprunte, console), et les rangées les plus larges de l'accueil. L'essai `everything_at_once_fits` les mesure : rien
/// hors de l'écran, rien l'un sur l'autre, aucun texte coupé.
fn full_shots(en: bool, cv: &mut Canvas, assets: &Assets, video: &Pixmap, dir: &Path) {
    let t = |fr: &str, e: &str| if en { e.to_string() } else { fr.to_string() };
    let mut app = demo(en);
    let app = &mut app;
    app.store.welcome.welcome_done();
    app.tv.hdr = true;
    app.screen = Screen::Session;
    let hdr = Some(crate::app::HdrUi { on: true, reason: None });
    let relay = Some(RouteUi { kind: PathKind::RelayTcp, rtt_client: Some(118.0), rtt_station: Some(22.5) });

    // L'hôte : partage, prêt, enregistrement, HDR, relais, le conseil du mode jeu, pour chaque profil en cours.
    for (i, p) in Profile::ALL.into_iter().enumerate() {
        let mut s = session(app);
        s.profile = p;
        s.stats = Some(long_stats());
        s.hdr = hdr;
        s.route = relay;
        s.game_hint = i % 2 == 0;
        s.share = Some(full_share());
        s.lend = Some(lend_view(true, true));
        s.recording = Some(recording_sample(true, true, false, 3734));
        app.session = Some(s);
        app.focus = Target::Menu(MenuItem::Record);
        shot(app, cv, assets, Some(video), dir, &format!("90-tout-hote-{}", ["jeu", "bureau", "max", "auto"][i]));
    }
    // L'enregistrement proposé, rien d'ouvert.
    let mut s = session(app);
    s.hdr = hdr;
    s.route = relay;
    s.recording = Some(recording_sample(true, false, false, 0));
    app.session = Some(s);
    app.focus = Target::Menu(MenuItem::Resume);
    shot(app, cv, assets, Some(video), dir, "90b-tout-hote-ferme");
    // Ses panneaux : le partage plein, avec une erreur, puis le lien du relais qui se prépare ; le prêt, code, demandes
    // et erreur.
    let mut s = session(app);
    s.menu = false;
    s.share_panel = true;
    s.share = Some(full_share());
    app.session = Some(s);
    app.focus = Target::ShareNewCode;
    shot(app, cv, assets, Some(video), dir, "91-tout-partage");
    let mut s = session(app);
    s.menu = false;
    s.share_panel = true;
    let mut v = full_share();
    v.relay = Some(ShareRelay::Connecting);
    v.guests.remove(4);
    s.share = Some(v);
    s.share_error = Some(t("Admin ne répond plus : l'ordinateur est-il toujours sur le réseau ?", "Admin did not answer: is the computer still on the network?"));
    app.session = Some(s);
    shot(app, cv, assets, Some(video), dir, "91b-tout-partage-erreur");
    for (name, code, warned) in [("92-tout-pret", true, true), ("92b-tout-pret-sans-code", false, false)] {
        let mut s = session(app);
        s.menu = false;
        s.lend_panel = true;
        let mut v = lend_view(code, true);
        if let Some(c) = v.code.as_mut() {
            c.relay = Some(ShareRelay::Connecting);
            c.duration = None;
        }
        v.requests.push(LendRequestUi { id: "r2".into(), name: "Jean-Baptiste".into(), app: "android".into(), slot: true, ..Default::default() });
        s.lend = Some(v);
        s.lend_error = Some(t("Admin ne répond plus : l'ordinateur est-il toujours sur le réseau ?", "Admin did not answer: is the computer still on the network?"));
        app.session = Some(s);
        app.store.app.lend_warned = warned;
        app.focus = Target::LendAccept(0);
        shot(app, cv, assets, Some(video), dir, name);
    }
    app.store.app.lend_warned = false;

    // Par-dessus l'image : les statistiques par le relais, le bandeau du profil Auto.
    let mut s = session(app);
    s.menu = false;
    s.show_stats = true;
    s.route = relay;
    s.stats = Some(long_stats());
    app.session = Some(s);
    shot(app, cv, assets, Some(video), dir, "93-tout-mesures");

    // L'invité, pour chaque rôle ; qui regarde, avec plusieurs écrans.
    for (i, role) in [ShareRole::Spectator, ShareRole::Player, ShareRole::Kbm, ShareRole::PlayerKbm].into_iter().enumerate() {
        let mut g = guest_session(role);
        g.menu = true;
        g.route = relay;
        g.stats = Some(long_stats());
        g.recording = Some(recording_sample(true, true, true, 3734));
        app.session = Some(g);
        app.focus = Target::Menu(MenuItem::Resume);
        shot(app, cv, assets, Some(video), dir, &format!("94-tout-invite-{}", ["spectateur", "joueur", "clavier", "joueur-clavier"][i]));
    }
    {
        let mut app = with_account(en);
        let mut w = watch_session(&app);
        w.menu = true;
        w.route = relay;
        w.recording = Some(recording_sample(true, true, true, 3734));
        app.session = Some(w);
        app.screen = Screen::Session;
        app.focus = Target::Menu(MenuItem::Screen);
        shot(&mut app, cv, assets, Some(video), dir, "94b-tout-regarder");
    }

    // L'ami qui emprunte : avec une fin, puis jusqu'à ce que l'hôte reprenne.
    for (name, until) in [("95-tout-emprunt", true), ("95b-tout-emprunt-sans-fin", false)] {
        let mut s = borrow_session();
        s.menu = true;
        s.hdr = hdr;
        s.route = relay;
        s.stats = Some(long_stats());
        if let Some(b) = s.borrow.as_mut() {
            b.host = "Jean-Baptiste".into();
            if !until {
                b.until = None;
            }
        }
        app.session = Some(s);
        app.focus = Target::Menu(MenuItem::GiveBack);
        shot(app, cv, assets, Some(video), dir, name);
    }
    app.dialog = Some(Dialog::GiveBack { host: "Jean-Baptiste".into() });
    app.focus = Target::DialogCancel;
    shot(app, cv, assets, Some(video), dir, "95c-tout-emprunt-rendre");
    app.dialog = None;

    // Les raccourcis (docs/link-ui.md, « Raccourcis ») : la liste plein écran par-dessus le menu (une manette
    // branchée : manette, manette en souris, télécommande), sa fin après le focus de ligne en ligne, l'avis de la
    // première image.
    let mut s = session(app);
    s.hdr = hdr;
    app.session = Some(s);
    app.activate(Target::Menu(MenuItem::Shortcuts));
    shot(app, cv, assets, Some(video), dir, "92-tout-raccourcis");
    for _ in 0..40 {
        app.nav(crate::app::Nav::Down);
        app.hits = ui::draw(app, cv, assets);
    }
    shot(app, cv, assets, Some(video), dir, "92b-tout-raccourcis-fin");
    let mut s = session(app);
    s.menu = false;
    app.session = Some(s);
    app.first_image();
    shot(app, cv, assets, Some(video), dir, "92c-tout-avis-raccourcis");
    // Réglages de l'app › Raccourcis, puis « Voir les raccourcis » : toute la liste de l'app.
    app.session = None;
    app.open_settings(true, Screen::Home);
    app.section = crate::app::APP_SECTIONS.iter().position(|s| *s == Section::Shortcuts).unwrap();
    app.focus = Target::Setting(crate::app::Setting::ShortcutsSee);
    shot(app, cv, assets, None, dir, "92d-tout-reglages-raccourcis");
    app.activate(Target::Setting(crate::app::Setting::ShortcutsSee));
    shot(app, cv, assets, None, dir, "92e-tout-raccourcis-reglages");
    for _ in 0..60 {
        app.nav(crate::app::Nav::Down);
        app.hits = ui::draw(app, cv, assets);
    }
    shot(app, cv, assets, None, dir, "92f-tout-raccourcis-reglages-fin");
    app.nav(crate::app::Nav::Back);
    app.screen = Screen::Session;

    // Une console : par le relais, un nom long, les mesures les plus longues.
    {
        use crate::ps::{PsSessionUi, PsStats};
        let mut s = SessionUi::new("ps:F8461C0A1B2C", "PS5-de-Jean-Baptiste", Profile::Jeu, false);
        s.ps = Some(PsSessionUi { host_id: "F8461C0A1B2C".into(), muted: true, stats: Some(PsStats { width: 1920, height: 1080, fps_target: 60, hevc: true, hdr: true, target_kbps: 100_000, fps: 59.0, mbps: 112.4, lost: 12_345, recovered: 12_345 }), ..Default::default() });
        s.phase = Phase::Streaming;
        s.streamed = true;
        s.menu = true;
        s.route = relay;
        app.session = Some(s);
        app.focus = Target::Menu(MenuItem::Resume);
        shot(app, cv, assets, Some(video), dir, "96-tout-console");        // La liste d'une partie : sa rubrique seule (Retour, la combinaison de la manette).
        app.activate(Target::Menu(MenuItem::Shortcuts));
        shot(app, cv, assets, Some(video), dir, "96b-tout-raccourcis-console");
    }
    app.session = None;

    // Dernier relais (docs/relais-prive-et-sso.md, 5) : « Se connecter à {relais} » partout où « Connecter un compte »
    // se montre, avec une longue adresse, port compris.
    {
        let last = "relais.cabinet-dupont-associes.fr:9443";
        let mut lr = empty(en);
        lr.update = UpdateState::Unknown;
        lr.store.app.last_relay = last.into();
        lr.store.welcome.welcome_done();
        lr.go(Screen::Home);
        shot(&mut lr, cv, assets, None, dir, "87-tout-dernier-relais-accueil-vide");
        lr.open_welcome();
        lr.activate(Target::WelcomeNext);
        let attempt = lr.accounts.flow.attempt;
        let mut code = kn_code();
        code.relay = last.into();
        code.url_label = format!("{last}/tv");
        lr.account_code(attempt, Ok(code));
        shot(&mut lr, cv, assets, None, dir, "87b-tout-dernier-relais-bienvenue");
        lr.welcome_finish();
        lr.open_settings(true, Screen::Home);
        lr.section = crate::app::APP_SECTIONS.iter().position(|s| *s == Section::Accounts).unwrap();
        lr.focus = Target::Setting(crate::app::Setting::AccountAdd);
        shot(&mut lr, cv, assets, None, dir, "87c-tout-dernier-relais-reglages");
        let mut lr = demo(en);
        lr.update = UpdateState::Unknown;
        lr.store.app.last_relay = last.into();
        lr.store.welcome.welcome_done();
        lr.store.selected = Some("a".into());
        lr.welcome.paired = Some("a".into());
        lr.go(Screen::Home);
        lr.focus = Target::WelcomePairedConnect;
        shot(&mut lr, cv, assets, None, dir, "87d-tout-dernier-relais-apres-appairage");
        lr.welcome.paired = None;
        lr.focus = Target::WelcomeCardConnect;
        shot(&mut lr, cv, assets, None, dir, "87e-tout-dernier-relais-carte");
        lr.store.selected = Some("b".into());
        lr.go(Screen::Home);
        lr.activate(Target::Connect);
        shot(&mut lr, cv, assets, None, dir, "87f-tout-dernier-relais-hors-de-chez-vous");
    }

    // L'accueil : la rangée la plus large de chaque état, avec un nom de Windows par défaut (« DESKTOP-9XK2M4Q »).
    let mut app = with_account(en);
    let app = &mut app;
    app.store.welcome.welcome_done();
    app.tv.hdr = true;
    let id = app.store.account_hosts[0].id.clone();
    app.store.selected = Some(id.clone());
    set_rights(app, &["session", "view"]);
    if let Some(h) = app.store.host_mut(&id) {
        h.name = "DESKTOP-9XK2M4Q".into();
        h.settings.profile = Profile::Auto;
        h.settings.mbps = 30;
        h.wake = vec![wake_target("3c:7c:3f:12:ab:cd", "192.168.1.20")];
    }
    let full = HostLive { hdr: Some(crate::app::StationHdr::Available), ..Default::default() };
    let hour = crate::model::now_secs() / 3600 * 3600;
    let lent = |notice| LendHostView { enabled: true, state: LendHostState::Lent, borrower: Some(("Jean-Baptiste".into(), Some(hour + 3 * 3600))), notice, ..Default::default() };
    let banner = |v: crate::station_offer::OfferBanner| crate::station_offer::StationOffer { banner: v, chip: true, ..Default::default() };
    let cases = [
        ("97-tout-accueil", HostLive { online: Online::Away, ..full.clone() }, Target::Connect),
        ("97b-tout-accueil-maj", HostLive { online: Online::Online, problem: Some(Problem::Reinstalled), offer: banner(crate::station_offer::OfferBanner::Update("0.11.9".into())), ..full.clone() }, Target::Connect),
        ("97c-tout-accueil-reveil", HostLive { online: Online::Offline, ..full.clone() }, Target::Connect),
        ("97d-tout-accueil-prete", HostLive { online: Online::Online, lend_view: Some(lent(None)), ..full.clone() }, Target::TakeBack),
        ("97e-tout-accueil-reprise", HostLive { online: Online::Online, lend_view: Some(lent(Some((LendNoticeKind::TakenBack, crate::model::now_secs() + 102)))), ..full.clone() }, Target::TakeBackNow),
    ];
    for (name, live, focus) in cases {
        app.live.insert(id.clone(), live);
        app.go(Screen::Home);
        app.focus = focus;
        shot(app, cv, assets, None, dir, name);
    }

    // L'ordinateur d'un ami : la demande la plus longue, puis l'attente.
    let mut b = borrowed();
    b.host = "Jean-Baptiste".into();
    app.store.borrowed = vec![b];
    app.store.selected = Some("lend:m".into());
    app.lend_live.insert("lend:m".into(), LendLive { state: Some(LendState::Busy), slot: Some(LendSlotUi { now: true, start: hour - 3600, end: hour + 3 * 3600 }) });
    app.go(Screen::Home);
    shot(app, cv, assets, None, dir, "98-tout-emprunt-accueil");
    app.dialog = Some(Dialog::Remove { host: "lend:m".into(), name: app.store.borrowed[0].title() });
    app.focus = Target::DialogCancel;
    shot(app, cv, assets, None, dir, "98b-tout-emprunt-retirer");
    app.dialog = None;
    app.store.borrowed.clear();

    // Une console : deux comptes, HDR, « Personnalisé », le réveil.
    playstation_demo(app);
    app.store.selected = Some("ps:F8461C0A1B2C".into());
    if let Some(c) = app.store.playstation.consoles.iter_mut().find(|c| c.host_id == "F8461C0A1B2C") {
        c.name = "PS5-de-Jean-Baptiste".into();
        c.settings.codec = "h265".into();
    }
    app.ps.live.get_mut("F8461C0A1B2C").unwrap().state = crate::ps::PsState::Standby;
    app.go(Screen::Home);
    shot(app, cv, assets, None, dir, "99-tout-console-accueil");
    app.ps.account_menu = true;
    shot(app, cv, assets, None, dir, "99b-tout-console-comptes");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{
        app_label, duration_label, format_code, guests_label, share_tile, Action, LendOp, Nav, ShareMove, ShareOp, NAME_MAX,
    };

    // MARK: - Comptes KyberNow

    /// Les éléments choisissables tiennent dans l'écran et ne se chevauchent pas.
    fn fits(hits: &[(Target, crate::app::Rect)], what: &str) {
        for (t, r) in hits {
            assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= 1920.5 && r.y + r.h <= 1080.5, "{what} : {t:?} sort de l'écran ({r:?})");
        }
        for (i, (a, ra)) in hits.iter().enumerate() {
            for (b, rb) in hits.iter().skip(i + 1) {
                let overlap = ra.x < rb.x + rb.w - 0.5 && rb.x < ra.x + ra.w - 0.5 && ra.y < rb.y + rb.h - 0.5 && rb.y < ra.y + ra.h - 0.5;
                assert!(!overlap || a == b, "{what} : {a:?} et {b:?} se chevauchent");
            }
        }
    }

    /// Tout à la fois (`full_shots`), en français et en anglais : rien hors de l'écran, rien l'un sur l'autre, aucun
    /// texte coupé ni qui sorte de son bouton ; chaque élément s'atteint à la croix. `KN_TOUT=dossier` garde les
    /// captures (toutes celles de l'app, dont les défauts sont alors écrits).
    #[test]
    fn everything_at_once_fits() {
        let assets = Assets::load();
        let mut cv = Canvas::new();
        let keep = std::env::var_os("KN_TOUT").map(std::path::PathBuf::from);
        let mut bad = Vec::new();
        for en in [false, true] {
            crate::i18n::force_english(en);
            let lang = if en { "en" } else { "fr" };
            match &keep {
                Some(dir) => run(&dir.join(lang), lang),
                None => full_shots(en, &mut cv, &assets, &demo_image(3), Path::new("")),
            }
            crate::i18n::set_english(false);
            for (name, defects) in ui::mesure::releves() {
                bad.extend(defects.into_iter().map(|d| format!("{lang} {name} : {d}")));
            }
        }
        assert!(bad.is_empty(), "{} défauts :\n{}", bad.len(), bad.join("\n"));
    }

    /// Sans ordinateur : « Se connecter à un compte KyberNow » a le focus, au-dessus de la rangée (ajout, « Rejoindre
    /// avec un code ») ; les réglages de l'app restent à la croix ; tout tient, en français et en anglais.
    #[test]
    fn empty_home_offers_an_account() {
        let assets = Assets::load();
        for en in [false, true] {
            crate::i18n::force_english(en);
            let mut app = empty(en);
            let mut cv = Canvas::new();
            app.go(Screen::Home);
            assert_eq!(app.focus, Target::AccountSignIn);
            let hits = ui::draw(&app, &mut cv, &assets);
            fits(&hits, "accueil vide");
            let signin = hits.iter().find(|(t, _)| *t == Target::AccountSignIn).expect("se connecter").1;
            let add = hits.iter().find(|(t, _)| *t == Target::AddCard).expect("ajouter").1;
            assert!(add.y > signin.y + signin.h);
            app.hits = hits;
            app.nav(Nav::Down);
            assert!(matches!(app.focus, Target::AddCard | Target::JoinCard), "la croix mène aux boutons de toujours");
            app.nav(Nav::Up);
            app.nav(Nav::Up);
            assert_eq!(app.focus, Target::AppSettings);
        }
    }

    /// L'écran du code, refusé, un autre relais (le pavé d'une adresse), et « Gérer le compte » : tout tient.
    #[test]
    fn account_screens_fit() {
        crate::i18n::force_english(false);
        let assets = Assets::load();
        let mut cv = Canvas::new();
        let mut app = empty(false);
        app.activate(Target::AccountSignIn);
        let attempt = app.accounts.flow.attempt;
        app.account_code(attempt, Ok(kn_code()));
        let hits = ui::draw(&app, &mut cv, &assets);
        fits(&hits, "code");
        assert!(hits.iter().any(|(t, _)| *t == Target::AccountOtherRelay) && hits.iter().any(|(t, _)| *t == Target::AccountBack));
        app.account_signed_in(attempt, Err(crate::accounts::SignInFail::Denied));
        let hits = ui::draw(&app, &mut cv, &assets);
        fits(&hits, "refusé");
        assert!(hits.iter().any(|(t, _)| *t == Target::AccountNewCode));
        app.activate(Target::AccountOtherRelay);
        let hits = ui::draw(&app, &mut cv, &assets);
        fits(&hits, "autre relais");
        for t in [Target::Key('.'), Target::Key(':'), Target::KeyErase, Target::KeyOk, Target::AccountRelayGo] {
            assert!(hits.iter().any(|(x, _)| *x == t), "{t:?}");
        }
        let rect = |hits: &[(Target, crate::app::Rect)], t: Target| hits.iter().find(|(x, _)| *x == t).map(|(_, r)| *r).unwrap_or_else(|| panic!("{t:?}"));
        // Vérifié, sans comptes : l'état et l'aide tiennent, en anglais aussi.
        for c in "relais.exemple.org:9443".chars() {
            app.nav(crate::app::Nav::Char(c));
        }
        app.activate(Target::AccountRelayGo);
        let seq = app.accounts.flow.check_seq;
        let help = "This relay has no KyberNow accounts. Your computers use it through their Station (Admin › Away from home).";
        app.account_probed(seq, Ok(crate::accounts::RelayProbeUi { accounts: false, approval: false, status: "Relay reached · version 0.11.11 · no accounts".into(), help: Some(help.into()) }));
        let hits = ui::draw(&app, &mut cv, &assets);
        fits(&hits, "autre relais vérifié");
        let go = rect(&hits, Target::AccountRelayGo);
        assert!(go.y + go.h < 1000.0, "« Continuer » au-dessus de l'aide du bas");
        // Le menu du compte, avec deux comptes : sous le bouton, seules ses lignes se choisissent.
        let mut app = with_account(false);
        app.store.put_account(crate::model::KnAccount { relay: "relais.exemple.org:9443".into(), token: "t".into(), account: crate::model::KnUser { id: "acc_hugo".into(), name: "Hugo Bernard".into(), ..Default::default() }, ..Default::default() });
        app.go(Screen::Home);
        let hits = ui::draw(&app, &mut cv, &assets);
        let button = rect(&hits, Target::AccountMenu);
        assert!(button.x > 1000.0 && button.y < 100.0, "en haut à droite");
        app.activate(Target::AccountMenu);
        let hits = ui::draw(&app, &mut cv, &assets);
        fits(&hits, "menu du compte");
        assert_eq!(hits.len(), 6);
        assert!(rect(&hits, Target::AccountMenuSwitch(0)).y > button.y + button.h);
        app.hits = hits;
        app.nav(crate::app::Nav::Down);
        assert_eq!(app.focus, Target::AccountMenuManage(0));
        let mut app = with_account(false);
        app.open_settings(true, Screen::Home);
        app.section = crate::app::APP_SECTIONS.iter().position(|s| *s == Section::Accounts).unwrap();
        app.accounts.device_code = Some("KQ7M-4XPA".into());
        let hits = ui::draw(&app, &mut cv, &assets);
        fits(&hits, "réglages");
        for s in [crate::app::Setting::AccountManage(0), crate::app::Setting::AccountSignOut(0), crate::app::Setting::AccountAdd] {
            assert!(hits.iter().any(|(t, _)| *t == Target::Setting(s)), "{s:?}");
        }
        app.adjust_for_preview(crate::app::Setting::AccountManage(0));
        let hits = ui::draw(&app, &mut cv, &assets);
        fits(&hits, "gérer");
        // L'accueil : trois ordinateurs, un exemplaire chacun.
        let mut app = with_account(false);
        app.go(Screen::Home);
        let hits = ui::draw(&app, &mut cv, &assets);
        assert_eq!(hits.iter().filter(|(t, _)| matches!(t, Target::Host(_))).count(), 3);
        assert_eq!(app.origin("a"), Some("Appairé"));
    }

    /// Relais privé (appareils approuvés) : « Demander l'accès » à la place de « Continuer », sous l'aide ; il s'atteint
    /// à la croix depuis le pavé, OK l'envoie ; l'attente de l'accord du gestionnaire, puis le refus, tiennent, en
    /// français et en anglais, et le focus reste sur le bouton (inactif). Réglages › Comptes : le code de l'appareil en
    /// bas, avec trois comptes aussi.
    #[test]
    fn private_relay_request_access_fits() {
        let assets = Assets::load();
        let mut cv = Canvas::new();
        for en in [false, true] {
            crate::i18n::force_english(en);
            let mut app = empty(en);
            app.activate(Target::AccountSignIn);
            app.activate(Target::AccountOtherRelay);
            for c in "relais.exemple.org:9443".chars() {
                app.nav(Nav::Char(c));
            }
            private_relay(&mut app);
            let hits = ui::draw(&app, &mut cv, &assets);
            fits(&hits, &format!("relais privé {en}"));
            let go = hits.iter().find(|(t, _)| *t == Target::AccountRelayGo).expect("Demander l'accès").1;
            assert!(go.y + go.h < 1000.0, "{en} : au-dessus de l'aide du bas");
            // À la croix, depuis le pavé (le focus en arrivant), jusqu'au bouton.
            app.hits = hits;
            app.focus = Target::Key('a');
            for _ in 0..12 {
                if app.focus == Target::AccountRelayGo {
                    break;
                }
                let n = if matches!(app.focus, Target::Key(_) | Target::KeyErase | Target::KeyOk | Target::AccountRelayCancel) { Nav::Left } else { Nav::Down };
                app.nav(n);
            }
            assert_eq!(app.focus, Target::AccountRelayGo, "{en} : à la croix");
            let acts = app.nav(Nav::Ok);
            assert!(matches!(&acts[..], [Action::AccountRequestAccess { relay, .. }] if relay == "relais.exemple.org:9443"), "{en} : {acts:?}");
            let hits = ui::draw(&app, &mut cv, &assets);
            fits(&hits, &format!("relais privé, envoi {en}"));
            assert!(hits.iter().any(|(t, _)| *t == app.focus), "{en} : le focus reste sur le bouton");
            access_pending(&mut app);
            let hits = ui::draw(&app, &mut cv, &assets);
            fits(&hits, &format!("relais privé, attente {en}"));
            assert!(hits.iter().any(|(t, _)| *t == app.focus), "{en} : le focus reste sur le bouton");
            let (attempt, seq) = (app.accounts.flow.attempt, app.accounts.flow.access_seq);
            let denied = crate::accounts::AccessRequestUi { relay: "relais.exemple.org:9443".into(), code: "KQ7M-4XPA".into(), status: "denied".into() };
            app.account_access(attempt, seq, Ok((denied, crate::i18n::core_text("relay.approval_denied", &[]))));
            let hits = ui::draw(&app, &mut cv, &assets);
            fits(&hits, &format!("relais privé, refusé {en}"));
            // Réglages › Comptes, trois comptes (le plus long) : le code de l'appareil tient en bas.
            let mut app = with_account(en);
            for (id, name) in [("acc_hugo", "Hugo Bernard"), ("acc_ines", "Inès Moreau")] {
                app.store.put_account(crate::model::KnAccount { relay: "relais.exemple.org:9443".into(), token: "t".into(), account: crate::model::KnUser { id: id.into(), name: name.into(), email: format!("{id}@exemple.org") }, ..Default::default() });
            }
            app.accounts.device_code = Some("KQ7M-4XPA".into());
            app.open_settings(true, Screen::Home);
            app.section = crate::app::APP_SECTIONS.iter().position(|s| *s == Section::Accounts).unwrap();
            let hits = ui::draw(&app, &mut cv, &assets);
            fits(&hits, &format!("réglages, trois comptes {en}"));
            let welcome = hits.iter().find(|(t, _)| *t == Target::Setting(crate::app::Setting::WelcomeAgain)).expect("revoir l'accueil").1;
            assert!(welcome.y + welcome.h + 14.0 + 92.0 <= 1080.0, "{en} : la ligne du code tient sous « Revoir l'accueil »");
        }
    }

    /// La rangée la plus large de l'accueil (docs/link-ui.md, « Principes ») : « Se connecter », les quatre profils
    /// avec Auto et « Personnalisé », la puce HDR, « Réglages » et « Regarder », en français et en anglais ; puis
    /// « Reprendre l'ordinateur » (prêté) ; sans compte, avec le bandeau de la mise à jour de la Station, puis celui
    /// du compte : chaque bouton est entier dans l'écran, sans chevauchement.
    #[test]
    fn widest_home_row_fits() {
        use crate::app::StationHdr;
        let assets = Assets::load();
        let mut cv = Canvas::new();
        let widest = |app: &mut App, id: &str| {
            app.tv.hdr = true;
            let live = app.live.entry(id.to_string()).or_default();
            live.online = Online::Away;
            live.hdr = Some(StationHdr::Available);
            let h = app.store.host_mut(id).expect("ordinateur");
            h.settings.profile = Profile::Auto;
            h.settings.mbps = 30;
        };
        for en in [true, false] {
            crate::i18n::force_english(en);
            let what = |s: &str| format!("{s} ({})", if en { "en" } else { "fr" });
            let mut app = with_account(en);
            let id = app.store.account_hosts[0].id.clone();
            app.store.selected = Some(id.clone());
            set_rights(&mut app, &["session", "view"]);
            widest(&mut app, &id);
            app.go(Screen::Home);
            let hits = ui::draw(&app, &mut cv, &assets);
            let visible: Vec<_> = hits.iter().filter(|(t, _)| !matches!(t, Target::Host(_) | Target::AddCard | Target::JoinCard | Target::Borrowed(_))).cloned().collect();
            fits(&visible, &what("rangée avec compte"));
            for t in [Target::Connect, Target::Chip(Profile::Auto), Target::HdrChip, Target::HostSettings, Target::Watch] {
                assert!(hits.iter().any(|(x, _)| *x == t), "{} : {t:?} manque", what("rangée avec compte"));
            }
            // Sans compte : la mise à jour de la Station, le bandeau du compte.
            let mut app = demo(en);
            app.store.welcome.welcome_done();
            app.store.selected = Some("a".into());
            widest(&mut app, "a");
            app.go(Screen::Home);
            for (offer, paired) in [(true, false), (false, true)] {
                app.live.get_mut("a").unwrap().offer.banner = if offer { crate::station_offer::OfferBanner::Update("0.11.3".into()) } else { crate::station_offer::OfferBanner::None };
                app.welcome.paired = paired.then(|| "a".to_string());
                let hits = ui::draw(&app, &mut cv, &assets);
                let visible: Vec<_> = hits.iter().filter(|(_, r)| r.x >= 0.0 && r.x + r.w <= 1920.5).cloned().collect();
                fits(&visible, &what("rangée et bandeau"));
                for t in [Target::Connect, Target::HdrChip, Target::HostSettings] {
                    let r = hits.iter().find(|(x, _)| *x == t).unwrap_or_else(|| panic!("{} : {t:?} manque", what("rangée et bandeau"))).1;
                    assert!(r.x + r.w <= 1920.0, "{} : {t:?} sort de l'écran", what("rangée et bandeau"));
                }
            }
        }
        crate::i18n::force_english(false);
    }

    /// Regarder, sur l'accueil (docs/link-ui.md, « Droit « Regarder » seul ») : le droit seul fait du bouton principal
    /// « Regarder » (OK aussi) ; avec « Ouvrir le bureau », « Se connecter » reste et « Regarder » est à côté de
    /// « Réglages », atteint à la croix ; sans le droit, rien. Une demande en cours n'est pas refaite ; un refus vient en
    /// avis ; hors ligne, le bouton réveille comme pour les autres. Tout tient, en français et en anglais.
    #[test]
    fn watch_from_the_home_card() {
        let assets = Assets::load();
        let mut cv = Canvas::new();
        for en in [false, true] {
            crate::i18n::force_english(en);
            let mut app = with_account(en);
            let host = app.store.account_hosts[0].id.clone();
            app.store.selected = Some(host.clone());
            app.live.insert(host.clone(), HostLive { online: Online::Away, ..Default::default() });
            app.go(Screen::Home);
            // Sans le droit : ni « Regarder », ni rien à demander.
            assert!(!app.host_can_watch(&host));
            assert!(app.activate(Target::Watch).is_empty());
            assert!(matches!(app.activate(Target::Connect).as_slice(), [Action::Connect { .. }]));
            // Le droit seul : « Regarder » à la place de « Se connecter », pas de seconde pastille.
            set_rights(&mut app, &["view"]);
            assert!(app.host_watch_only(&host) && !app.watch_in_menu(&host));
            let hits = ui::draw(&app, &mut cv, &assets);
            fits(&hits, "regarder seul");
            assert!(hits.iter().any(|(t, _)| *t == Target::Connect) && !hits.iter().any(|(t, _)| *t == Target::Watch));
            assert_eq!(app.activate(Target::Connect), vec![Action::Watch { host: host.clone() }]);
            assert!(app.activate(Target::Connect).is_empty(), "une demande à la fois");
            assert!(app.watch_waiting(&host));
            app.watch_failed(&host, "Bureau est prêté en ce moment.".into());
            assert_eq!(app.toast.as_ref().map(|t| t.0.as_str()), Some("Bureau est prêté en ce moment."));
            assert!(app.watch_pending.is_none());
            // Une réponse arrivée après coup : rien n'est dit, et l'invité entré repart (`watch_answered` faux).
            app.toast = None;
            app.watch_failed(&host, "tard".into());
            assert!(app.toast.is_none() && !app.watch_answered(&host));
            // Hors ligne : le bouton sonde ou réveille, comme pour un autre ordinateur.
            app.live.insert(host.clone(), HostLive { online: Online::Offline, ..Default::default() });
            assert_eq!(app.activate(Target::Connect), vec![Action::Poll(host.clone())]);
            app.live.insert(host.clone(), HostLive { online: Online::Away, ..Default::default() });
            // Les deux droits : « Se connecter », et « Regarder » à côté de « Réglages », dans l'écran, à la croix.
            set_rights(&mut app, &["session", "view"]);
            assert!(matches!(app.activate(Target::Connect).as_slice(), [Action::Connect { .. }]));
            app.focus = Target::HostSettings;
            let hits = ui::draw(&app, &mut cv, &assets);
            fits(&hits, "deux droits");
            let settings = hits.iter().find(|(t, _)| *t == Target::HostSettings).expect("réglages").1;
            let watch = hits.iter().find(|(t, _)| *t == Target::Watch).expect("« Regarder » manque").1;
            assert!(watch.x > settings.x + settings.w && watch.x + watch.w <= 1920.0, "{watch:?}");
            app.hits = hits;
            app.nav(Nav::Right);
            assert_eq!(app.focus, Target::Watch, "la croix y mène");
            assert_eq!(app.activate(Target::Watch), vec![Action::Watch { host: host.clone() }]);
            assert!(app.watch_answered(&host));
            // Pendant une session, rien à demander.
            app.session = Some(watch_session(&app));
            assert!(app.activate(Target::Watch).is_empty());
        }
        crate::i18n::force_english(false);
    }

    /// Regarder, en session (docs/link-ui.md, « Regarder, connexion » et « Regarder, barre ») : titrée « Regarder
    /// {nom} », le menu d'un invité avec « Arrêter de regarder » à la place de « Quitter le partage », et « Écran » avec
    /// plusieurs écrans (l'écran regardé en sous-titre) ; la tuile ouvre la liste (l'écran regardé coché, le focus
    /// dessus), Retour revient au menu ; un autre écran se demande, le même non ; un seul écran : pas d'« Écran ».
    #[test]
    fn watch_session_menu_and_screens() {
        crate::i18n::force_english(false);
        let assets = Assets::load();
        let mut cv = Canvas::new();
        let mut app = with_account(false);
        app.screen = Screen::Session;
        let mut s = watch_session(&app);
        assert_eq!(s.name, "Regarder Bureau");
        assert_eq!(s.leave_label(), "Arrêter de regarder");
        assert_eq!(guest_session(ShareRole::Spectator).leave_label(), "Quitter le partage");
        s.menu = true;
        app.session = Some(s);
        let hits = ui::draw(&app, &mut cv, &assets);
        fits(&hits, "menu de qui regarde");
        for t in [MenuItem::Quality, MenuItem::Screen, MenuItem::Disconnect] {
            assert!(hits.iter().any(|(h, _)| *h == Target::Menu(t)), "{t:?} manque");
        }
        assert!(!hits.iter().any(|(h, _)| matches!(h, Target::Menu(MenuItem::Share | MenuItem::Settings | MenuItem::Lend))));
        assert_eq!(app.session.as_ref().unwrap().watch().unwrap().shown(), "Écran 1 — 3840 × 2160");
        assert_eq!(app.activate(Target::Menu(MenuItem::Screen)), vec![Action::ReleaseAll]);
        let s = app.session.as_ref().unwrap();
        assert!(s.watch_panel && !s.menu);
        assert!(ui::session_overlay_visible(&app));
        assert_eq!(app.focus, Target::ScreenPick(7));
        let items = crate::ui::watch_screen_items(app.session.as_ref().unwrap());
        assert_eq!(items.iter().map(|i| (i.0, i.3)).collect::<Vec<_>>(), vec![(Target::ScreenPick(7), true), (Target::ScreenPick(8), false)]);
        let hits = ui::draw(&app, &mut cv, &assets);
        fits(&hits, "écrans");
        assert_eq!(hits.iter().filter(|(t, _)| matches!(t, Target::ScreenPick(_))).count(), 2);
        assert!(hits.iter().all(|(t, _)| !matches!(t, Target::Menu(_) | Target::QualityPick(_))), "rien d'autre que les écrans");
        // Le menu de session ne s'ouvre pas par-dessus ; Retour revient au menu, sur « Écran ».
        assert!(app.open_menu().is_empty());
        assert!(app.session_back().is_empty());
        let s = app.session.as_ref().unwrap();
        assert!(!s.watch_panel && s.menu, "Retour revient au menu");
        assert_eq!(app.focus, Target::Menu(MenuItem::Screen));
        // Le même écran : rien ; un autre : demandé, coché tout de suite, retour à l'image.
        app.activate(Target::Menu(MenuItem::Screen));
        assert!(app.activate(Target::ScreenPick(7)).is_empty(), "l'écran déjà regardé ne demande rien");
        app.activate(Target::Menu(MenuItem::Screen));
        assert_eq!(app.activate(Target::ScreenPick(8)), vec![Action::WatchScreen(8)]);
        let s = app.session.as_ref().unwrap();
        assert!(!s.watch_panel && !s.menu, "le choix revient à l'image");
        assert_eq!(s.watch().unwrap().display, 8);
        assert!(app.activate(Target::ScreenPick(9)).is_empty(), "un écran inconnu");
        // Le cœur dit un autre écran (un autre spectateur l'a changé) : la coche suit.
        app.watch_display(Some(7));
        assert_eq!(app.session.as_ref().unwrap().watch().unwrap().display, 7);
        app.watch_display(None);
        assert_eq!(app.session.as_ref().unwrap().watch().unwrap().display, 7);
        // Un seul écran : pas d'« Écran », la tuile ne fait rien de plus que l'invité.
        let mut one = watch_session(&app);
        one.menu = true;
        if let Some(w) = one.guest.as_mut().and_then(|g| g.watch.as_mut()) {
            w.menu = false;
        }
        app.session = Some(one);
        let hits = ui::draw(&app, &mut cv, &assets);
        assert!(!hits.iter().any(|(t, _)| *t == Target::Menu(MenuItem::Screen)));
        // Un invité d'un code n'a ni « Écran » ni rien à choisir.
        let mut g = guest_session(ShareRole::Spectator);
        g.menu = true;
        app.session = Some(g);
        assert!(app.activate(Target::Menu(MenuItem::Screen)).is_empty() && !app.session.as_ref().unwrap().watch_panel);
        assert!(app.activate(Target::ScreenPick(7)).is_empty());
        // En anglais.
        crate::i18n::force_english(true);
        let s = watch_session(&app);
        assert_eq!((s.name.as_str(), s.leave_label()), ("Watching Bureau", "Stop watching"));
        assert_eq!(crate::app::watch_word(), "Watch");
        assert_eq!(crate::app::watch_screen_word(), "Screen");
        crate::i18n::force_english(false);
    }

    /// Les réglages s'atteignent à la croix depuis « Se connecter », sans
    /// touche particulière de la télécommande (télécommande tierce, manette).
    #[test]
    fn settings_reachable_with_arrows() {
        let mut app = demo(false);
        let mut cv = Canvas::new();
        let assets = Assets::load();
        let mut redraw = |app: &mut App| app.hits = ui::draw(app, &mut cv, &assets);
        app.go(Screen::Home);
        redraw(&mut app);
        // Se connecter, Jeu, Bureau, Max, Auto, HDR, Réglages.
        for _ in 0..6 {
            app.nav(Nav::Right);
            redraw(&mut app);
        }
        assert_eq!(app.focus, Target::HostSettings);
        app.nav(Nav::Ok);
        assert_eq!((app.screen, app.settings_global), (Screen::Settings, false));
        app.nav(Nav::Back);
        assert_eq!(app.screen, Screen::Home);

        app.go(Screen::Home);
        redraw(&mut app);
        app.nav(Nav::Up);
        // Sans compte : « Connecter un compte », à côté des réglages de l'app.
        assert_eq!(app.focus, Target::AccountSignIn);
        redraw(&mut app);
        app.nav(Nav::Right);
        assert_eq!(app.focus, Target::AppSettings);
        app.nav(Nav::Ok);
        assert_eq!((app.screen, app.settings_global), (Screen::Settings, true));

        // Sans ordinateur ajouté aussi.
        let mut empty = App::new(Store::default());
        empty.go(Screen::Home);
        redraw(&mut empty);
        empty.nav(Nav::Up);
        assert_eq!(empty.focus, Target::AppSettings);
    }

    // MARK: - Le relais

    /// Les captures du relais se produisent, dans les deux langues.
    #[test]
    fn relay_shots_are_produced() {
        let dir = std::env::temp_dir().join(format!("kn-webos-relais-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let assets = Assets::load();
        for en in [false, true] {
            let mut app = demo(en);
            let mut cv = Canvas::new();
            relay_shots(&mut app, &mut cv, &assets, &demo_image(3), &dir);
        }
        for n in ["1f-accueil-hors-de-chez-vous", "20g-rejoindre-attente", "21k-partage-relais", "21n-partage-relais-complet", "23-session-relais", "23c-invite-relais"] {
            assert!(dir.join(format!("{n}.png")).exists(), "{n}");
        }
        crate::i18n::force_english(false);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Le panneau de l'hôte avec le relais joint tient à l'écran, boutons compris, avec deux invités et deux demandes,
    /// et même avec quatre invités et trois demandes : chaque « Accepter », « Refuser » et bouton d'invité y est entier,
    /// rien ne se chevauche.
    #[test]
    fn share_panel_with_requests_fits_the_screen() {
        for (guests, requests) in [(2usize, 2usize), (4, 1), (2, 3), (4, 3)] {
            let mut app = tv();
            let mut cv = Canvas::new();
            let assets = Assets::load();
            let mut view = relay_view(Some(ShareRelay::Joined));
            view.guests.truncate(2);
            while view.guests.iter().filter(|g| !g.pending).count() < guests {
                view.guests.insert(0, ShareGuest { id: format!("x{}", view.guests.len()), name: "Zoé".into(), app: "mac".into(), ..Default::default() });
            }
            while view.guests.iter().filter(|g| g.pending).count() < requests {
                view.guests.push(ShareGuest { id: format!("y{}", view.guests.len()), name: "Luc".into(), app: "web".into(), pending: true, via_relay: true, ..Default::default() });
            }
            let mut s = session(&app);
            s.menu = false;
            s.share_panel = true;
            s.share = Some(view.clone());
            app.session = Some(s);
            app.screen = Screen::Session;
            let hits = ui::draw(&app, &mut cv, &assets);
            let rect = |t: Target| hits.iter().find(|(h, _)| *h == t).unwrap_or_else(|| panic!("{t:?} absent du panneau ({guests} invités, {requests} demandes)")).1;
            let mut need = vec![Target::ShareNewCode, Target::ShareStop];
            for (i, g) in view.guests.iter().enumerate() {
                if g.pending {
                    need.push(Target::ShareRefuse(i));
                    // Les quatre places prises : « Accepter » est dessiné inactif, il n'est pas inscrit (ni focus ni clic).
                    if view.full() {
                        assert!(!hits.iter().any(|(h, _)| *h == Target::ShareAccept(i)), "« Accepter » doit être inactif ({guests} invités, {requests} demandes)");
                    } else {
                        need.push(Target::ShareAccept(i));
                    }
                } else {
                    need.extend([Target::SharePads(i), Target::ShareKbm(i), Target::ShareKick(i)]);
                }
            }
            let rects: Vec<crate::app::Rect> = need.iter().map(|t| rect(*t)).collect();
            for (t, r) in need.iter().zip(&rects) {
                assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= 1920.0 && r.y + r.h <= 1080.0 - 60.0, "{t:?} dépasse l'écran ({guests} invités, {requests} demandes) : {r:?}");
            }
            for (i, a) in rects.iter().enumerate() {
                for (j, b) in rects.iter().enumerate().skip(i + 1) {
                    let overlap = a.x < b.x + b.w - 0.5 && b.x < a.x + a.w - 0.5 && a.y < b.y + b.h - 0.5 && b.y < a.y + a.h - 0.5;
                    assert!(!overlap, "{:?} et {:?} se chevauchent ({guests} invités, {requests} demandes)", need[i], need[j]);
                }
            }
        }
    }

    /// « En attente de l'accord de l'hôte… » se dessine avec « Annuler », atteignable à la télécommande : Retour la retire.
    #[test]
    fn waiting_for_the_host_draws_and_cancels() {
        let mut app = tv();
        let mut cv = Canvas::new();
        let assets = Assets::load();
        app.go(Screen::Join);
        app.join.code = "482917".into();
        app.join.name = "LG".into();
        let acts = app.activate(Target::JoinGo);
        assert_eq!(acts.last(), Some(&Action::JoinShare { code: "482917".into(), name: "LG".into(), quality: ShareQuality::Auto }));
        let attempt = app.join.attempt;
        app.join_pending(attempt);
        assert!(app.join.waiting && app.focus == Target::JoinCancel);
        let hits = ui::draw(&app, &mut cv, &assets);
        let cancel = hits.iter().find(|(t, _)| *t == Target::JoinCancel).expect("« Annuler »").1;
        assert!(cancel.x + cancel.w <= 1160.0, "« Annuler » ne passe pas sous le pavé : {cancel:?}");
        assert_eq!(app.activate(Target::JoinCancel), vec![Action::JoinCancel]);
        assert!(!app.join.busy && !app.join.waiting && app.screen == Screen::Join);
        app.activate(Target::JoinGo);
        let attempt = app.join.attempt;
        app.join_pending(attempt);
        assert_eq!(app.nav(Nav::Back), vec![Action::JoinCancel]);
        assert!(app.screen == Screen::Home && !app.join_current(attempt));
    }

    /// Une session par le relais montre sa tuile « Par le relais » et sa ligne « Chemin » ; directe, rien de plus.
    #[test]
    fn a_session_through_the_relay_says_so() {
        let mut app = tv();
        let mut cv = Canvas::new();
        let assets = Assets::load();
        let mut s = session(&app);
        s.share = None;
        app.session = Some(s);
        app.screen = Screen::Session;
        let tiles = |app: &App, cv: &mut Canvas| ui::draw(app, cv, &assets).iter().filter(|(t, _)| matches!(t, Target::Menu(_))).count();
        let direct = tiles(&app, &mut cv);
        app.session.as_mut().unwrap().route = Some(relayed(PathKind::Relay));
        assert_eq!(tiles(&app, &mut cv), direct + 1, "la tuile « Par le relais »");
        app.session.as_mut().unwrap().route = Some(relayed(PathKind::RelayTcp));
        assert_eq!(tiles(&app, &mut cv), direct + 1);
    }

    /// Rejoindre hors de chez soi : le code part, l'hôte n'a pas répondu (« En attente de l'accord de l'hôte… »,
    /// « Annuler »), puis il refuse ou ne répond pas ; « Annuler » retire la demande ; la réponse tardive d'une demande
    /// retirée n'ouvre rien.
    #[test]
    fn joining_a_share_through_the_relay() {
        let mut app = tv();
        app.go(Screen::Home);
        app.activate(Target::JoinCard);
        app.join.code = "482917".into();
        app.join.name = "LG".into();
        app.activate(Target::JoinGo);
        let attempt = app.join.attempt;
        app.join_pending(attempt + 1);
        assert!(!app.join.waiting, "la demande d'une autre recherche n'attend rien ici");
        app.join_pending(attempt);
        assert!(app.join.busy && app.join.waiting && app.focus == Target::JoinCancel);
        assert!(app.activate(Target::JoinGo).is_empty(), "une demande à la fois");
        assert_eq!(app.activate(Target::JoinCancel), vec![Action::JoinCancel]);
        assert!(!app.join.busy && !app.join.waiting && !app.join_current(attempt) && app.screen == Screen::Join);
        assert!(app.activate(Target::JoinCancel).is_empty(), "rien à annuler");
        app.activate(Target::JoinGo);
        let attempt = app.join.attempt;
        app.join_pending(attempt);
        app.join_failed(attempt, "L'hôte a refusé.".into());
        assert!(!app.join.busy && !app.join.waiting);
        assert_eq!(app.join.message.as_deref(), Some("L'hôte a refusé."));
        // Retour pendant une simple recherche : rien à retirer.
        app.activate(Target::JoinGo);
        assert!(app.nav(Nav::Back).is_empty());
    }

    /// Les textes du relais, en français et en anglais : le chemin, la pastille des demandes, la ligne d'un invité et
    /// d'une demande, l'aide du panneau selon le relais.
    #[test]
    fn the_words_of_the_relay() {
        for (en, relay, tcp, one, two, wants, from, help_lan, help_relay, down, tile) in [
            (
                false,
                "Par le relais",
                "Par le relais (TCP)",
                "1 demande",
                "2 demandes",
                "Tom demande à rejoindre",
                "Android · hors de chez vous",
                "Sur le même réseau : « Rejoindre avec un code » dans KyberNow Link, ou ce lien dans un navigateur.",
                "Sur le même réseau ou ailleurs : « Rejoindre avec un code » dans KyberNow Link, ou ce lien dans un navigateur. Hors de chez vous, vous acceptez chaque invité.",
                "Pas encore joignable hors de chez vous.",
                "2 demandes · 2 invités",
            ),
            (
                true,
                "Via the relay",
                "Via the relay (TCP)",
                "1 request",
                "2 requests",
                "Tom wants to join",
                "Android · away from home",
                "On the same network: “Join with a code” in KyberNow Link, or this link in a browser.",
                "On the same network or elsewhere: “Join with a code” in KyberNow Link, or this link in a browser. Away from home, you accept each guest.",
                "Not reachable away from home yet.",
                "2 requests · 2 guests",
            ),
        ] {
            crate::i18n::force_english(en);
            assert_eq!((PathKind::Relay.label(), PathKind::RelayTcp.label(), PathKind::Direct.label()), (relay, tcp, "Direct"));
            assert_eq!((crate::app::requests_label(1), crate::app::requests_label(2)), (one.to_string(), two.to_string()));
            let tom = ShareGuest { id: "g".into(), name: "Tom".into(), app: "android".into(), pending: true, via_relay: true, ..Default::default() };
            assert_eq!((tom.request_line().as_str(), tom.request_meta().as_str()), (wants, from));
            // L'avis bref de la demande qui arrive : la même phrase, avec son point.
            assert_eq!(tom.request_notice(), format!("{wants}."));
            let view = |relay| ShareView { code: "482917".into(), relay, ..Default::default() };
            assert_eq!(view(None).help(), help_lan);
            assert_eq!(view(Some(ShareRelay::Unreachable)).help(), help_lan);
            assert_eq!(view(Some(ShareRelay::Joined)).help(), help_relay);
            assert_eq!((view(None).relay_down_text(), view(Some(ShareRelay::Joined)).relay_down_text(), view(Some(ShareRelay::Unreachable)).relay_down_text()), (None, None, Some(down)));
            // Le lien du relais en préparation : l'aide du même réseau et la ligne d'attente, puis, l'attente passée,
            // comme un relais injoignable.
            let wait = if en { "Getting the away-from-home link ready…" } else { "Préparation du lien hors de chez vous…" };
            let soon = ShareView { relay_since: Some(Instant::now()), ..view(Some(ShareRelay::Connecting)) };
            assert_eq!((soon.help(), soon.relay_wait_text(), soon.relay_down_text(), soon.relay_preparing()), (help_lan, Some(wait), None, true));
            let late = ShareView { relay_since: Instant::now().checked_sub(crate::app::RELAY_LINK_WAIT + Duration::from_secs(1)), ..soon.clone() };
            assert_eq!((late.help(), late.relay_wait_text(), late.relay_down_text(), late.relay_preparing(), late.relay_wait_redraw()), (help_lan, None, Some(down), false, false));
            // La tuile « Partager » : les demandes d'abord, une demande n'est pas un invité.
            assert_eq!(share_tile(Some(&relay_view(Some(ShareRelay::Joined)))), (tile.to_string(), true));
        }
        crate::i18n::force_english(false);
        let g = ShareGuest { id: "g".into(), name: "Léa".into(), app: "ios".into(), since: Some(1_000), via_relay: true, ..Default::default() };
        assert_eq!(g.meta(1_000 + 3 * 60), "iPhone ou iPad · hors de chez vous · depuis 3 min");
        assert_eq!(ShareGuest { via_relay: false, ..g }.meta(1_000 + 3 * 60), "iPhone ou iPad · depuis 3 min");
    }

    /// L'accueil : un ordinateur absent du réseau mais connecté au relais se dit « Hors de chez vous » et se joint comme un
    /// ordinateur en ligne (« Se connecter »), pas comme un ordinateur hors ligne (réveil, « Réessayer »). Le sondage
    /// garde le relais de l'ordinateur d'un `info` réussi à l'autre.
    #[test]
    fn a_computer_away_from_home() {
        let mut app = tv();
        let relay = crate::model::HostRelay { server: "share.kybernow.app".into(), id: "abcdefghijklmnopqrstuvwxyz".into(), remote_access: true };
        // Un sondage réussi donne le relais : il est gardé (et enregistré).
        assert!(app.polled("a", Polled { online: true, relay: Some(relay.clone()), ..Default::default() }));
        assert_eq!(app.store.host("a").unwrap().relay.as_ref(), Some(&relay));
        // Plus de réponse du réseau, le relais dit l'ordinateur connecté : « Hors de chez vous », le relais reste.
        app.polled("a", Polled { away: true, ..Default::default() });
        assert_eq!(app.live.get("a").unwrap().online, Online::Away);
        assert_eq!(app.store.host("a").unwrap().relay.as_ref(), Some(&relay));
        app.store.selected = Some("a".into());
        assert!(matches!(app.activate(Target::Connect).as_slice(), [Action::Connect { .. }]), "se connecter, comme en ligne");
        // Sans réponse du relais non plus : hors ligne.
        app.polled("a", Polled::default());
        assert_eq!(app.live.get("a").unwrap().online, Online::Offline);
        // Le relais réglé chez lui puis retiré (Admin) : l'ordinateur ne le garde plus.
        assert!(app.polled("a", Polled { online: true, relay: None, ..Default::default() }));
        assert!(app.store.host("a").unwrap().relay.is_none());
    }

    /// Une session par le relais : « Direct » tant que le cœur n'a rien dit, puis son chemin (tuile « Par le relais »,
    /// ligne « Chemin », « Par le relais (TCP) » au repli).
    #[test]
    fn the_path_of_a_session() {
        crate::i18n::force_english(false);
        let mut s = SessionUi::new("a", "Atelier", Profile::Jeu, false);
        assert_eq!((s.path(), s.via_relay()), (PathKind::Direct, false));
        s.route = Some(relayed(PathKind::Relay));
        assert_eq!((s.path().label(), s.via_relay(), s.route.and_then(|r| r.total_ms())), ("Par le relais", true, Some(20.5)));
        s.route = Some(relayed(PathKind::RelayTcp));
        assert_eq!(s.path().label(), "Par le relais (TCP)");
        s.route = Some(RouteUi::default());
        assert!(!s.via_relay());
        assert_eq!((PathKind::Direct.as_str(), PathKind::Relay.as_str(), PathKind::RelayTcp.as_str()), ("direct", "relay", "relay_tcp"));
    }

    /// Le panneau de l'hôte : les demandes venues par le relais sont à part des invités (elles ne comptent pas dans la
    /// limite de quatre) ; « Accepter » et « Refuser » visent la demande, pas un invité ; une demande qui arrive pendant
    /// la session se signale d'un avis bref (sauf panneau ouvert).
    #[test]
    fn requests_through_the_relay() {
        let mut app = tv();
        let mut s = session(&app);
        s.menu = false;
        app.session = Some(s);
        app.screen = Screen::Session;
        let guest = |id: &str, name: &str, pending: bool| ShareGuest { id: id.into(), name: name.into(), app: "ios".into(), pending, via_relay: pending, ..Default::default() };
        let view = |guests: Vec<ShareGuest>| ShareView { code: "482917".into(), link: "kybernow://join?x".into(), web: "https://h:1/j/482917".into(), relay: Some(ShareRelay::Joined), relay_since: None, guests };
        app.share_reply(Ok(Some(view(Vec::new()))));
        // Une demande arrive avec le signe de vie : l'avis bref, pas de panneau ouvert.
        app.share_guests(Some(view(vec![guest("g1", "Léa", false), guest("g2", "Tom", true)])));
        let s = app.session.as_ref().unwrap();
        assert_eq!(s.notice.as_ref().map(|(t, _)| t.as_str()), Some("Tom demande à rejoindre."));
        let v = s.share.as_ref().unwrap();
        assert_eq!((v.requests().len(), v.accepted().len()), (1, 1));
        // Le même signe de vie plus tard : pas de second avis pour la même demande.
        app.session.as_mut().unwrap().notice = None;
        app.share_guests(Some(view(vec![guest("g1", "Léa", false), guest("g2", "Tom", true)])));
        assert!(app.session.as_ref().unwrap().notice.is_none());
        // Le panneau montré : la demande y est, pas d'avis par-dessus ; le focus commence sur « Accepter ».
        app.session.as_mut().unwrap().share_panel = true;
        app.share_guests(Some(view(vec![guest("g1", "Léa", false), guest("g2", "Tom", true), guest("g3", "Eva", true)])));
        assert!(app.session.as_ref().unwrap().notice.is_none(), "le panneau la montre");
        app.session.as_mut().unwrap().share_panel = false;
        assert_eq!(app.activate(Target::Menu(MenuItem::Share)), vec![Action::ReleaseAll]);
        assert_eq!(app.focus, Target::ShareAccept(1), "la première demande");
        // « Accepter » et « Refuser » : une demande à Admin, une à la fois ; l'indice vise la liste complète.
        assert_eq!(app.activate(Target::ShareAccept(1)), vec![Action::Share(ShareOp::Accept("g2".into()))]);
        assert!(app.activate(Target::ShareRefuse(2)).is_empty(), "une demande à la fois");
        app.share_reply(Ok(Some(view(vec![guest("g1", "Léa", false), guest("g2", "Tom", false), guest("g3", "Eva", true)]))));
        assert_eq!(app.activate(Target::ShareRefuse(2)), vec![Action::Share(ShareOp::Refuse("g3".into()))]);
        // Un invité déjà accepté n'est pas une demande : rien ne part.
        app.share_reply(Ok(Some(view(vec![guest("g1", "Léa", false), guest("g2", "Tom", false)]))));
        assert!(app.activate(Target::ShareAccept(1)).is_empty() && app.activate(Target::ShareRefuse(0)).is_empty());
    }

    /// Les quatre places prises, « Accepter » est inactif (« Refuser » répond encore, le focus commence sur lui) ;
    /// en dessous, « Accepter » répond.
    #[test]
    fn accept_is_inactive_when_the_four_places_are_taken() {
        let mut app = tv();
        let mut s = session(&app);
        s.menu = false;
        app.session = Some(s);
        app.screen = Screen::Session;
        let guest = |id: &str, pending: bool| ShareGuest { id: id.into(), name: id.to_uppercase(), app: "ios".into(), pending, via_relay: pending, ..Default::default() };
        let view = |guests: Vec<ShareGuest>| ShareView { code: "482917".into(), link: "kybernow://join?x".into(), web: "https://share.kybernow.app/j/482917".into(), relay: Some(ShareRelay::Joined), relay_since: None, guests };
        // Trois invités et une demande : il reste une place.
        app.share_reply(Ok(Some(view(vec![guest("g1", false), guest("g2", false), guest("g3", false), guest("r1", true)]))));
        assert!(!app.session.as_ref().unwrap().share.as_ref().unwrap().full());
        assert_eq!(app.activate(Target::ShareAccept(3)), vec![Action::Share(ShareOp::Accept("r1".into()))]);
        // Quatre invités et une demande : « Accepter » ne part pas, « Refuser » oui ; le focus commence sur « Refuser ».
        let full = || view(vec![guest("g1", false), guest("g2", false), guest("g3", false), guest("g4", false), guest("r1", true)]);
        app.share_reply(Ok(Some(full())));
        assert!(app.session.as_ref().unwrap().share.as_ref().unwrap().full());
        assert!(app.activate(Target::ShareAccept(4)).is_empty(), "plus de place");
        assert_eq!(app.activate(Target::ShareRefuse(4)), vec![Action::Share(ShareOp::Refuse("r1".into()))]);
        app.share_reply(Ok(Some(full())));
        assert_eq!(app.activate(Target::Menu(MenuItem::Share)), vec![Action::ReleaseAll]);
        assert_eq!(app.focus, Target::ShareRefuse(4), "« Accepter » est inactif : le focus commence sur « Refuser »");
    }

    /// Par le relais (hors de chez soi, ou la session de l'ordinateur y passe), ni redémarrage ni mise à jour de la
    /// Station : Admin les refuse. Les deux lignes disparaissent, la raison est dite à leur place ; rien ne part.
    #[test]
    fn no_station_restart_or_update_through_the_relay() {
        let mut app = tv();
        let mut cv = Canvas::new();
        let assets = Assets::load();
        let available = StationKnown::Info(StationLive { version: "0.5.0".into(), update_available: true, update_version: Some("0.5.1".into()), installable: true, ..Default::default() });
        app.live.get_mut("a").unwrap().station = available;
        let has_rows = |app: &mut App, cv: &mut Canvas, assets: &Assets| {
            open(app, Section::Station, Target::Section(5));
            let hits = ui::draw(app, cv, assets);
            (hits.iter().any(|(t, _)| *t == Target::Setting(Setting::Restart)), hits.iter().any(|(t, _)| *t == Target::Setting(Setting::Update)))
        };
        // Sur le réseau : les deux lignes sont là, et redémarrer part.
        assert!(!app.station_via_relay("a"));
        assert_eq!(has_rows(&mut app, &mut cv, &assets), (true, true));
        assert_eq!(app.activate(Target::Setting(Setting::Restart)), vec![Action::Station { host: "a".into(), op: StationOp::Restart, force: false }]);
        app.station_answer("a", StationOp::Restart, Err(StationRefusal::TooSoon));
        // La session de l'ordinateur passe par le relais (tuile « Par le relais ») : les lignes disparaissent, rien ne part.
        let mut s = session(&app);
        s.route = Some(relayed(PathKind::Relay));
        app.session = Some(s);
        assert!(app.station_via_relay("a"));
        assert_eq!(has_rows(&mut app, &mut cv, &assets), (false, false));
        assert!(app.activate(Target::Setting(Setting::Restart)).is_empty() && app.activate(Target::Setting(Setting::Update)).is_empty());
        // Elle repasse par le réseau : de nouveau possibles.
        app.session.as_mut().unwrap().route = Some(RouteUi::default());
        assert!(!app.station_via_relay("a"));
        assert_eq!(has_rows(&mut app, &mut cv, &assets), (true, true));
        // Hors de chez soi : de même.
        app.session = None;
        app.live.get_mut("a").unwrap().online = Online::Away;
        assert!(app.station_via_relay("a"));
        assert_eq!(has_rows(&mut app, &mut cv, &assets), (false, false));
        assert!(app.activate(Target::Setting(Setting::Restart)).is_empty());
        // La raison, dans les deux langues.
        crate::i18n::force_english(false);
        assert_eq!(crate::app::station_via_relay_text(), "Hors de chez vous, l'app ne peut ni redémarrer ni mettre à jour la Station.");
        crate::i18n::force_english(true);
        assert_eq!(crate::app::station_via_relay_text(), "Away from home, the app can neither restart nor update the Station.");
        crate::i18n::force_english(false);
    }

    // MARK: - KyberNow Share

    /// Un téléviseur avec un ordinateur « a » en ligne, dont le partage est possible.
    fn tv() -> App {
        crate::i18n::force_english(false);
        let mut app = demo(false);
        app.tv.model = "OLED83G2".into();
        app.live.get_mut("a").unwrap().share = Some(ShareAvail::Available);
        app
    }

    /// « Rejoindre avec un code » : l'écran s'ouvre sur le prénom proposé (« LG … », puis celui de la fois d'avant),
    /// les chiffres se tapent (six au plus, rien d'autre ; le sixième porte le focus sur « Rejoindre »), « Rejoindre »
    /// ne part qu'avec six chiffres et un prénom et retient le prénom ; le refus du cœur s'affiche ; Retour abandonne.
    #[test]
    fn joining_a_share_with_the_remote() {
        let mut app = tv();
        app.go(Screen::Home);
        assert!(app.activate(Target::JoinCard).is_empty());
        assert_eq!((app.screen, app.join.name.as_str(), app.join.field, app.focus), (Screen::Join, "LG OLED83G2", JoinField::Code, Target::Key('1')));
        // Les touches chiffrées de la télécommande, ou le pavé ; une lettre n'entre pas dans le code.
        for c in "48a29 17x3".chars() {
            app.nav(Nav::Char(c));
        }
        assert_eq!((app.join.code.as_str(), app.focus), ("482917", Target::JoinGo));
        // Sans prénom : le focus va au prénom, rien ne part.
        app.join.name.clear();
        assert!(app.activate(Target::JoinGo).is_empty());
        assert_eq!((app.join.field, app.focus, app.join.busy), (JoinField::Name, Target::Key('q'), false));
        app.activate(Target::KeyShift);
        app.activate(Target::Key('é'));
        app.activate(Target::Key('m'));
        app.activate(Target::Key('i'));
        assert_eq!(app.join.name, "Émi");
        app.activate(Target::KeyErase);
        assert_eq!(app.join.name, "Ém");
        let acts = app.activate(Target::JoinGo);
        assert_eq!(acts, vec![Action::Save, Action::JoinShare { code: "482917".into(), name: "Ém".into(), quality: ShareQuality::Auto }]);
        assert!(app.join.busy && app.store.app.share_name == "Ém");
        assert!(app.activate(Target::JoinGo).is_empty(), "une recherche à la fois");
        let attempt = app.join.attempt;
        app.join_failed(attempt + 1, "autre".into());
        assert!(app.join.busy);
        app.join_failed(attempt, "Aucun partage avec ce code. Demandez-en un nouveau, ou ouvrez le lien ou le QR code de la personne qui vous invite.".into());
        assert!(!app.join.busy && app.join.message.is_some());
        // Retour abandonne : l'accueil, et la recherche en vol n'ouvre plus rien.
        app.join.busy = true;
        assert!(app.join_current(attempt));
        app.nav(Nav::Back);
        assert!(app.screen == Screen::Home && !app.join_current(attempt));
        // La touche verte rouvre l'écran, avec le prénom retenu ; ailleurs elle ne fait rien.
        app.nav(Nav::Join);
        assert_eq!((app.screen, app.join.name.as_str()), (Screen::Join, "Ém"));
        assert!(app.nav(Nav::Join).is_empty());
        // Le prénom ne dépasse pas sa longueur.
        app.activate(Target::JoinName);
        for _ in 0..40 {
            app.activate(Target::Key('x'));
        }
        assert_eq!(app.join.name.chars().count(), NAME_MAX);
    }

    /// Une Station qui ne partage pas : la tuile « Partager » se choisit et ouvre le panneau réduit à la raison ; avant la
    /// première réponse d'Admin, le panneau attend cette réponse (jamais une tuile muette) ; avec un partage possible, il
    /// ouvre le panneau et demande l'ouverture à Admin, une fois ; ses invités : les manettes et le clavier et la souris, donnés
    /// ou repris chacun sans toucher à l'autre, « Retirer » ; B referme le panneau, le signe de vie le met à jour.
    #[test]
    fn sharing_from_the_menu() {
        let mut app = tv();
        let mut s = SessionUi::new("a", "Atelier", Profile::Jeu, false);
        s.phase = Phase::Streaming;
        s.menu = true;
        app.session = Some(s);
        app.screen = Screen::Session;
        // Sans réponse d'Admin : le panneau s'ouvre et attend, Admin est sondé de nouveau.
        app.live.get_mut("a").unwrap().share = None;
        assert_eq!(app.activate(Target::Menu(MenuItem::Share)), vec![Action::ReleaseAll, Action::Poll("a".into())]);
        let s = app.session.as_ref().unwrap();
        assert!(s.share_wait && s.share_busy && s.share_panel && !s.menu);
        // Ordinateur injoignable (rien de neuf) : la demande part quand même, son refus dira pourquoi.
        assert_eq!(app.share_known("a"), vec![Action::Share(ShareOp::Open)]);
        assert!(!app.session.as_ref().unwrap().share_wait && app.session.as_ref().unwrap().share_busy);
        app.share_reply(Err("Admin injoignable".into()));
        assert_eq!(app.session.as_ref().unwrap().share_error.as_deref(), Some("Admin injoignable"));
        assert!(app.share_known("a").is_empty(), "plus rien n'attend");
        // Le panneau refermé pendant l'attente n'ouvre rien.
        assert!(app.session_back().is_empty());
        app.session.as_mut().unwrap().menu = true;
        assert_eq!(app.activate(Target::Menu(MenuItem::Share)), vec![Action::ReleaseAll, Action::Poll("a".into())]);
        assert!(app.session_back().is_empty());
        assert!(app.share_known("a").is_empty() && !app.session.as_ref().unwrap().share_busy);
        // La réponse dit que le partage est impossible : le panneau se réduit à la raison, rien ne part.
        app.session.as_mut().unwrap().menu = true;
        assert_eq!(app.activate(Target::Menu(MenuItem::Share)), vec![Action::ReleaseAll, Action::Poll("a".into())]);
        app.live.get_mut("a").unwrap().share = Some(ShareAvail::Unsupported);
        assert!(app.share_known("a").is_empty());
        let s = app.session.as_ref().unwrap();
        assert!(s.share_panel && !s.share_busy && s.share.is_none());
        assert!(app.session_back().is_empty() && !app.session.as_ref().unwrap().share_panel);
        // Déjà su impossible : la tuile se choisit, le panneau s'ouvre réduit à la raison, sans rien demander.
        for a in [ShareAvail::Unsupported, ShareAvail::Disabled] {
            app.live.get_mut("a").unwrap().share = Some(a);
            app.session.as_mut().unwrap().menu = true;
            assert_eq!(app.activate(Target::Menu(MenuItem::Share)), vec![Action::ReleaseAll]);
            let s = app.session.as_ref().unwrap();
            assert!(s.share_panel && !s.menu && !s.share_busy && s.share.is_none() && s.notice.is_none());
            assert!(app.session_back().is_empty() && !app.session.as_ref().unwrap().share_panel);
        }
        app.live.get_mut("a").unwrap().share = Some(ShareAvail::Available);
        app.session.as_mut().unwrap().menu = true;
        assert_eq!(app.activate(Target::Menu(MenuItem::Share)), vec![Action::ReleaseAll, Action::Share(ShareOp::Open)]);
        let s = app.session.as_ref().unwrap();
        assert!(s.share_panel && !s.menu && s.share_busy);
        assert!(app.activate(Target::ShareNewCode).is_empty(), "une demande à la fois");
        // Un signe de vie parti avant l'ouverture ne la défait pas.
        app.share_guests(None);
        assert!(app.session.as_ref().unwrap().share_panel);
        let guest = |role| ShareGuest { id: "g1".into(), name: "Léa".into(), role, app: "ios".into(), since: Some(1), quality: None, ..Default::default() };
        let view = |role| ShareView { code: "482917".into(), link: "kybernow://join?x".into(), web: "https://h:1/link/?join=482917".into(), relay: None, relay_since: None, guests: vec![guest(role)] };
        app.share_reply(Ok(Some(view(ShareRole::Spectator))));
        assert_eq!(app.focus, Target::ShareNewCode);
        let role = |r| vec![Action::Share(ShareOp::Role("g1".into(), r))];
        // Deux droits indépendants, chacun donné ou repris sans toucher à l'autre. Une seule demande à la fois,
        // jusqu'à la réponse d'Admin : le rôle voulu se calcule d'après celui qui est montré, deux clics rapides
        // sur les deux droits s'annuleraient sinon (Spectator → Kbm écraserait Player).
        assert_eq!(app.activate(Target::SharePads(0)), role(ShareRole::Player));
        assert!(app.activate(Target::ShareKbm(0)).is_empty() && app.activate(Target::SharePads(0)).is_empty() && app.activate(Target::ShareKick(0)).is_empty());
        app.share_reply(Ok(Some(view(ShareRole::Player)))); // les manettes données
        let ask = |app: &mut App, t: Target, to: ShareRole| {
            assert_eq!(app.activate(t), role(to), "{t:?}");
            app.share_reply(Ok(Some(view(to))));
        };
        ask(&mut app, Target::ShareKbm(0), ShareRole::PlayerKbm); // puis le clavier et la souris, les manettes gardées
        ask(&mut app, Target::SharePads(0), ShareRole::Kbm); // les manettes reprises, le clavier et la souris gardés
        ask(&mut app, Target::SharePads(0), ShareRole::PlayerKbm); // rendues
        ask(&mut app, Target::ShareKbm(0), ShareRole::Player); // le clavier et la souris repris, les manettes gardées
        ask(&mut app, Target::SharePads(0), ShareRole::Spectator); // plus aucun droit
        ask(&mut app, Target::ShareKbm(0), ShareRole::Kbm); // le clavier et la souris seuls, sans passer par les manettes
        ask(&mut app, Target::ShareKbm(0), ShareRole::Spectator);
        assert_eq!(app.activate(Target::ShareKick(0)), vec![Action::Share(ShareOp::Kick("g1".into()))]);
        app.share_reply(Ok(Some(ShareView { guests: Vec::new(), ..view(ShareRole::Spectator) })));
        assert_eq!(app.activate(Target::ShareNewCode), vec![Action::Share(ShareOp::NewCode)]);
        app.share_reply(Ok(Some(view(ShareRole::Spectator))));
        // Le signe de vie met la liste à jour ; B referme le panneau, l'image reprend (pas le menu).
        app.share_guests(Some(ShareView { guests: vec![guest(ShareRole::Spectator), guest(ShareRole::Player)], ..view(ShareRole::Spectator) }));
        assert_eq!(app.session.as_ref().unwrap().share.as_ref().map(|v| v.guests.len()), Some(2));
        // Le lien du relais en préparation : l'app garde le moment où elle a vu ce code en préparation (les signes de
        // vie suivants ne relancent pas l'attente), un nouveau code la relance.
        let soon = |code: &str| ShareView { code: code.into(), relay: Some(ShareRelay::Connecting), ..view(ShareRole::Spectator) };
        let since = |app: &App| app.session.as_ref().unwrap().share.as_ref().unwrap().relay_since;
        app.share_guests(Some(soon("482917")));
        let first = since(&app);
        assert!(first.is_some() && app.session.as_ref().unwrap().share.as_ref().unwrap().relay_preparing());
        app.share_guests(Some(soon("482917")));
        assert_eq!(since(&app), first);
        app.share_reply(Ok(Some(soon("111222"))));
        assert!(since(&app).is_some());
        app.share_guests(Some(view(ShareRole::Spectator)));
        assert_eq!(since(&app), None);
        assert!(app.session_back().is_empty());
        let s = app.session.as_ref().unwrap();
        assert!(!s.share_panel && !s.menu);
        // Le menu rouvre le panneau sans redemander l'ouverture ; « Arrêter le partage » le ferme.
        assert!(app.open_menu().len() == 1);
        assert_eq!(app.activate(Target::Menu(MenuItem::Share)), vec![Action::ReleaseAll]);
        assert_eq!(app.activate(Target::ShareStop), vec![Action::Share(ShareOp::Close)]);
        app.share_reply(Ok(None));
        assert!(app.session.as_ref().unwrap().share.is_none() && !app.session.as_ref().unwrap().share_panel);
        // Un signe de vie parti avant l'arrêt ne rouvre rien (3 s) ; un plus tardif, si.
        app.share_guests(Some(view(ShareRole::Spectator)));
        assert!(app.session.as_ref().unwrap().share.is_none());
        app.session.as_mut().unwrap().share_closed = Some(Instant::now() - Duration::from_secs(4));
        app.share_guests(Some(view(ShareRole::Spectator)));
        assert!(app.session.as_ref().unwrap().share.is_some());
        // Le partage fermé par ailleurs (Admin) longtemps après son ouverture : il se ferme ; juste après, non.
        app.share_guests(None);
        assert!(app.session.as_ref().unwrap().share.is_some(), "ouvert il y a moins de 8 s");
        app.session.as_mut().unwrap().share_opened = Some(Instant::now() - Duration::from_secs(9));
        app.share_guests(None);
        assert!(app.session.as_ref().unwrap().share.is_none());
        app.share_reply(Ok(None));
        // Un refus d'Admin reste dans le panneau.
        app.session.as_mut().unwrap().share_panel = true;
        app.share_reply(Err("Aucun partage en cours.".into()));
        assert_eq!(app.session.as_ref().unwrap().share_error.as_deref(), Some("Aucun partage en cours."));
    }

    /// Manette en souris, menu : les mouvements et le pavé tactile ne vont plus au jeu.
    #[test]
    fn la_manette_en_souris_ne_tourne_pas_dans_le_jeu() {
        let mut app = tv();
        app.session = Some(SessionUi::guest("share:g1", "Atelier", ShareRole::PlayerKbm));
        app.screen = Screen::Session;
        let s = app.session.as_mut().unwrap();
        (s.phase, s.streamed) = (Phase::Streaming, true);
        assert!(app.in_game() && app.pads_play());
        app.session.as_mut().unwrap().pad_mouse = true;
        assert!(app.in_game() && !app.pads_play(), "elle pilote le pointeur");
        let s = app.session.as_mut().unwrap();
        (s.pad_mouse, s.menu) = (false, true);
        assert!(!app.in_game() && !app.pads_play(), "elle pilote le menu");
    }

    /// Une session d'invité : titrée « Invité sur … », jamais dans la liste des ordinateurs ; le clavier et la souris
    /// seulement avec ce rôle ; l'avis du rôle changé (dont « Vous regardez de nouveau. ») ; ni « Partager » ni profil.
    #[test]
    fn a_guest_session() {
        let mut app = tv();
        app.session = Some(SessionUi::guest("share:g1", "Atelier", ShareRole::Spectator));
        app.screen = Screen::Session;
        let s = app.session.as_ref().unwrap();
        assert_eq!((s.name.as_str(), s.role(), s.keyboard_mouse()), ("Invité sur Atelier", Some(ShareRole::Spectator), false));
        assert!(app.store.host(&s.host).is_none());
        assert!(app.activate(Target::Menu(MenuItem::Share)).is_empty() && !app.session.as_ref().unwrap().share_panel);
        let notice = |app: &App| app.session.as_ref().unwrap().notice.as_ref().map(|n| n.0.clone());
        app.share_role_changed(ShareRole::Player, Some(ShareRole::Spectator));
        assert_eq!(notice(&app).as_deref(), Some("Vous pouvez jouer à la manette."));
        assert!(!app.session.as_ref().unwrap().keyboard_mouse());
        // Le clavier et la souris donnés par-dessus les manettes : un avis pour le droit donné seulement.
        app.share_role_changed(ShareRole::PlayerKbm, Some(ShareRole::Player));
        assert_eq!(notice(&app).as_deref(), Some("Vous avez le clavier et la souris."));
        assert!(app.session.as_ref().unwrap().keyboard_mouse());
        {
            let s = app.session.as_mut().unwrap();
            s.keys = true;
            s.remote_mouse = true;
            s.pad_mouse = true;
        }
        // Les manettes reprises : le clavier et la souris restent ouverts (touches, Magic Remote, manette en souris).
        app.share_role_changed(ShareRole::Kbm, Some(ShareRole::PlayerKbm));
        let s = app.session.as_ref().unwrap();
        assert_eq!(notice(&app).as_deref(), Some("Les manettes sont reprises."));
        assert!(s.keys && s.remote_mouse && s.pad_mouse && s.keyboard_mouse());
        // Les manettes rendues, puis le clavier et la souris repris : ce qu'ils ouvraient se ferme.
        app.share_role_changed(ShareRole::PlayerKbm, Some(ShareRole::Kbm));
        assert_eq!(notice(&app).as_deref(), Some("Vous pouvez jouer à la manette."));
        app.share_role_changed(ShareRole::Player, Some(ShareRole::PlayerKbm));
        let s = app.session.as_ref().unwrap();
        assert_eq!(notice(&app).as_deref(), Some("Le clavier et la souris sont repris."));
        assert!(!s.keys && !s.remote_mouse && !s.pad_mouse && !s.keyboard_mouse());
        // Plus aucun droit : « Vous regardez de nouveau. » à la place de l'avis de reprise.
        app.share_role_changed(ShareRole::Spectator, Some(ShareRole::Player));
        assert_eq!(notice(&app).as_deref(), Some("Vous regardez de nouveau."));
        // Les quatre rôles, de l'un à l'autre : un seul avis ; les deux droits changés d'un coup, le droit donné
        // avant le droit repris, les manettes avant le clavier et la souris ; plus aucun droit : « Vous regardez
        // de nouveau. » à la place de l'avis de reprise.
        use ShareRole::{Kbm, Player, PlayerKbm, Spectator};
        let said = |to: ShareRole, from: ShareRole| to.notice(Some(from));
        assert_eq!(said(Player, Spectator), Some("Vous pouvez jouer à la manette."));
        assert_eq!(said(Kbm, Spectator), Some("Vous avez le clavier et la souris."));
        assert_eq!(said(PlayerKbm, Spectator), Some("Vous pouvez jouer à la manette."), "deux droits donnés : les manettes d'abord");
        assert_eq!(said(PlayerKbm, Kbm), Some("Vous pouvez jouer à la manette."));
        assert_eq!(said(PlayerKbm, Player), Some("Vous avez le clavier et la souris."));
        assert_eq!(said(Kbm, Player), Some("Vous avez le clavier et la souris."), "un droit donné, un repris : le donné d'abord");
        assert_eq!(said(Player, Kbm), Some("Vous pouvez jouer à la manette."), "un droit donné, un repris : le donné d'abord");
        assert_eq!(said(Spectator, Player), Some("Vous regardez de nouveau."));
        assert_eq!(said(Spectator, Kbm), Some("Vous regardez de nouveau."));
        assert_eq!(said(Spectator, PlayerKbm), Some("Vous regardez de nouveau."), "deux droits repris : plus aucun, un seul avis");
        assert_eq!(said(Kbm, PlayerKbm), Some("Les manettes sont reprises."));
        assert_eq!(said(Player, PlayerKbm), Some("Le clavier et la souris sont repris."));
        // Le rôle de départ (avant la connexion) et un rôle inchangé n'ont pas d'avis.
        assert_eq!(Spectator.notice(None), None);
        for r in [Spectator, Player, Kbm, PlayerKbm] {
            assert_eq!(r.notice(Some(r)), None);
        }
        crate::i18n::force_english(true);
        assert_eq!(said(Player, Spectator), Some("You can play with a controller."));
        assert_eq!(said(Kbm, Spectator), Some("You have the keyboard and mouse."));
        assert_eq!(said(Spectator, Player), Some("You are watching again."));
        assert_eq!(said(Kbm, PlayerKbm), Some("The controllers were taken back."));
        assert_eq!(said(Player, PlayerKbm), Some("The keyboard and mouse were taken back."));
        crate::i18n::force_english(false);
        // Les deux droits : « Joueur » dès qu'il y en a un ; chacun donné ou repris sans toucher à l'autre.
        assert_eq!([Spectator, Player, Kbm, PlayerKbm].map(|r| (r.label(), r.pads(), r.kbm(), r.plays())), [("Spectateur", false, false, false), ("Joueur", true, false, true), ("Joueur", false, true, true), ("Joueur", true, true, true)]);
        for (pads, kbm) in [(false, false), (true, false), (false, true), (true, true)] {
            let r = ShareRole::of(pads, kbm);
            assert_eq!((r.pads(), r.kbm()), (pads, kbm));
            for on in [false, true] {
                assert_eq!((r.with_pads(on).pads(), r.with_pads(on).kbm()), (on, kbm), "{r:?} : les manettes, le clavier et la souris tels quels");
                assert_eq!((r.with_kbm(on).pads(), r.with_kbm(on).kbm()), (pads, on), "{r:?} : le clavier et la souris, les manettes telles quelles");
            }
        }
        // Quitter le partage : « Se déconnecter ».
        assert_eq!(app.activate(Target::Menu(MenuItem::Disconnect)), vec![Action::Disconnect]);
    }

    /// « Qualité de l'image » à « Rejoindre » : « Auto » est proposé, les cinq choix se prennent (croix, OK, Magic Remote), le
    /// choix est retenu avec le prénom (`kybernow.json`) et revient la fois suivante ; il part avec « Rejoindre » ; pendant la
    /// recherche, il ne change plus ; un nom inconnu du fichier se lit « Auto ». La croix y mène du prénom à « Rejoindre ».
    #[test]
    fn joining_a_share_with_a_picture_quality() {
        let mut app = tv();
        app.go(Screen::Home);
        app.activate(Target::JoinCard);
        assert_eq!(app.join.quality, ShareQuality::Auto, "« Auto » proposé");
        assert_eq!(ShareQuality::ALL.map(ShareQuality::label), ["Auto", "Comme l'hôte", "4K · 60 Hz", "1080p · 60 Hz", "720p · 30 Hz"]);
        crate::i18n::force_english(true);
        assert_eq!(ShareQuality::ALL.map(ShareQuality::label), ["Auto", "Same as host", "4K · 60 Hz", "1080p · 60 Hz", "720p · 30 Hz"]);
        crate::i18n::force_english(false);
        assert_eq!(ShareQuality::ALL.map(ShareQuality::as_str), ["auto", "host", "2160p60", "1080p60", "720p30"], "les noms de l'échange avec Admin, dans l'ordre des choix");
        for q in ShareQuality::ALL {
            assert!(app.activate(Target::JoinQuality(q)).is_empty());
            assert_eq!(app.join.quality, q);
            assert_eq!(ShareQuality::parse(q.as_str()), q, "le nom retenu se relit");
        }
        assert_eq!((ShareQuality::parse(""), ShareQuality::parse("4k240")), (ShareQuality::Auto, ShareQuality::Auto));
        // La croix : du prénom aux cinq choix, de l'un à l'autre, puis « Rejoindre ».
        let mut cv = Canvas::new();
        let assets = Assets::load();
        app.hits = ui::draw(&app, &mut cv, &assets);
        app.focus = Target::JoinName;
        app.nav(Nav::Down);
        assert!(matches!(app.focus, Target::JoinQuality(_)), "{:?}", app.focus);
        app.focus = Target::JoinQuality(ShareQuality::Auto);
        app.nav(Nav::Right);
        assert_eq!(app.focus, Target::JoinQuality(ShareQuality::Host));
        app.nav(Nav::Ok);
        assert_eq!(app.join.quality, ShareQuality::Host, "OK choisit");
        app.nav(Nav::Right);
        assert_eq!(app.focus, Target::JoinQuality(ShareQuality::P2160_60), "« 4K · 60 Hz » après « Comme l'hôte »");
        app.nav(Nav::Right);
        assert_eq!(app.focus, Target::JoinQuality(ShareQuality::P1080_60));
        app.nav(Nav::Left);
        app.nav(Nav::Ok);
        assert_eq!(app.join.quality, ShareQuality::P2160_60);
        app.nav(Nav::Down);
        assert_eq!(app.focus, Target::JoinGo);
        // « 4K · 60 Hz » part avec le code et le prénom, et il est retenu (`2160p60`) pour la fois suivante.
        for c in "482917".chars() {
            app.nav(Nav::Char(c));
        }
        let acts = app.activate(Target::JoinGo);
        assert_eq!(acts, vec![Action::Save, Action::JoinShare { code: "482917".into(), name: "LG OLED83G2".into(), quality: ShareQuality::P2160_60 }]);
        assert_eq!(app.store.app.share_quality, "2160p60");
        app.nav(Nav::Back);
        app.activate(Target::JoinCard);
        assert_eq!(app.join.quality, ShareQuality::P2160_60, "4K retenu pour la fois suivante");
        app.nav(Nav::Back);
        app.activate(Target::JoinCard);
        // Le choix part avec le code et le prénom, et il est retenu.
        app.activate(Target::JoinQuality(ShareQuality::P720_30));
        for c in "482917".chars() {
            app.nav(Nav::Char(c));
        }
        let acts = app.activate(Target::JoinGo);
        assert_eq!(acts, vec![Action::Save, Action::JoinShare { code: "482917".into(), name: "LG OLED83G2".into(), quality: ShareQuality::P720_30 }]);
        assert_eq!(app.store.app.share_quality, "720p30");
        app.activate(Target::JoinQuality(ShareQuality::Host));
        assert_eq!(app.join.quality, ShareQuality::P720_30, "pendant la recherche, le choix ne bouge plus");
        // La fois suivante : le choix retenu ; un fichier à la main avec un nom inconnu : « Auto ».
        app.nav(Nav::Back);
        app.activate(Target::JoinCard);
        assert_eq!(app.join.quality, ShareQuality::P720_30);
        app.nav(Nav::Back);
        app.store.app.share_quality = "4k240".into();
        app.activate(Target::JoinCard);
        assert_eq!(app.join.quality, ShareQuality::Auto);
    }

    /// La qualité de l'image en session : la tuile montre la qualité reçue (le choix tant que Kyber ne la donne pas) ; elle
    /// ouvre les cinq choix sur l'image, Retour revient au menu ; un choix part à la Station, est retenu, revient à
    /// l'image ; le même choix ne demande rien ; l'avis de la Station s'affiche en capsule ; l'hôte n'a pas ce choix.
    #[test]
    fn picture_quality_in_a_guest_session() {
        let mut app = tv();
        app.session = Some(SessionUi::guest("share:g1", "Atelier", ShareRole::Spectator));
        app.session.as_mut().unwrap().phase = Phase::Streaming;
        app.screen = Screen::Session;
        let shown = |app: &App| app.session.as_ref().unwrap().guest.as_ref().unwrap().shown().to_string();
        assert_eq!(shown(&app), "Auto", "la qualité reçue n'est pas connue : le choix");
        app.share_image(Some("1080p · 60 Hz".into()), None);
        assert_eq!(shown(&app), "1080p · 60 Hz");
        assert!(app.session.as_ref().unwrap().notice.is_none());
        // La tuile ouvre le panneau, le focus sur le choix en place ; Retour revient au menu.
        app.session.as_mut().unwrap().menu = true;
        assert_eq!(app.activate(Target::Menu(MenuItem::Quality)), vec![Action::ReleaseAll]);
        let s = app.session.as_ref().unwrap();
        assert!(s.share_panel && !s.menu);
        assert_eq!(app.focus, Target::QualityPick(ShareQuality::Auto));
        assert!(app.session_back().is_empty());
        let s = app.session.as_ref().unwrap();
        assert!(!s.share_panel && s.menu, "Retour revient au menu");
        assert_eq!(app.focus, Target::Menu(MenuItem::Quality));
        // Un choix : il part à la Station, il est retenu, l'image reprend.
        app.activate(Target::Menu(MenuItem::Quality));
        let acts = app.activate(Target::QualityPick(ShareQuality::P720_30));
        assert_eq!(acts, vec![Action::ShareQuality(ShareQuality::P720_30), Action::Save]);
        let s = app.session.as_ref().unwrap();
        assert!(!s.share_panel && !s.menu, "le choix revient à l'image");
        assert_eq!((s.guest.as_ref().unwrap().quality, app.store.app.share_quality.as_str()), (ShareQuality::P720_30, "720p30"));
        // La Station répond : la qualité reçue et l'avis bref ; puis Kyber ne sait plus la taille : le choix se montre.
        app.share_image(Some("720p · 30 Hz".into()), Some("Picture lightened to keep up.".into()));
        assert_eq!(shown(&app), "720p · 30 Hz");
        assert_eq!(app.session.as_ref().unwrap().notice.as_ref().map(|n| n.0.as_str()), Some("Picture lightened to keep up."));
        // « 4K · 60 Hz » en cours de session : il part à la Station, est retenu, et la tuile dit la qualité reçue.
        app.session.as_mut().unwrap().menu = true;
        app.activate(Target::Menu(MenuItem::Quality));
        let acts = app.activate(Target::QualityPick(ShareQuality::P2160_60));
        assert_eq!(acts, vec![Action::ShareQuality(ShareQuality::P2160_60), Action::Save]);
        assert_eq!(app.store.app.share_quality, "2160p60");
        app.share_image(Some("4K · 60 Hz".into()), None);
        assert_eq!(shown(&app), "4K · 60 Hz");
        app.session.as_mut().unwrap().menu = true;
        app.activate(Target::Menu(MenuItem::Quality));
        app.activate(Target::QualityPick(ShareQuality::P720_30));
        app.share_image(Some("720p · 30 Hz".into()), None);
        app.share_image(None, None);
        assert!(app.session.as_ref().unwrap().guest.as_ref().unwrap().image.is_none());
        assert_eq!(shown(&app), "720p · 30 Hz");
        app.session.as_mut().unwrap().menu = true;
        app.activate(Target::Menu(MenuItem::Quality));
        assert!(app.activate(Target::QualityPick(ShareQuality::P720_30)).is_empty(), "le même choix : rien à demander");
        // Une session d'hôte n'a pas ce choix.
        let mut host = session(&app);
        host.menu = true;
        app.session = Some(host);
        assert!(app.activate(Target::Menu(MenuItem::Quality)).is_empty() && !app.session.as_ref().unwrap().share_panel);
        assert!(app.activate(Target::QualityPick(ShareQuality::Host)).is_empty());
        app.share_image(Some("1080p · 60 Hz".into()), Some("x".into()));
        assert!(app.session.as_ref().unwrap().notice.is_none(), "rien pour un hôte");
    }

    /// Le menu d'un invité a la tuile « Qualité de l'image » (sa qualité reçue en sous-titre), pour chaque rôle, dans l'écran ;
    /// son panneau montre les cinq choix, rien d'autre ; l'hôte n'a ni l'une ni l'autre.
    #[test]
    fn picture_quality_draws() {
        let mut app = tv();
        let mut cv = Canvas::new();
        let assets = Assets::load();
        let mut host = session(&app);
        host.menu = true;
        app.session = Some(host);
        app.screen = Screen::Session;
        assert!(ui::draw(&app, &mut cv, &assets).iter().all(|(t, _)| *t != Target::Menu(MenuItem::Quality)), "pas pour l'hôte");
        for role in [ShareRole::Spectator, ShareRole::Player, ShareRole::Kbm, ShareRole::PlayerKbm] {
            let mut g = guest_session(role);
            g.menu = true;
            app.session = Some(g);
            let hits = ui::draw(&app, &mut cv, &assets);
            let tile = hits.iter().find(|(t, _)| *t == Target::Menu(MenuItem::Quality)).unwrap_or_else(|| panic!("{role:?} : la tuile")).1;
            assert!(tile.x >= 0.0 && tile.x + tile.w <= 1920.0 && tile.y + tile.h <= 1080.0, "{role:?} : {tile:?}");
            app.activate(Target::Menu(MenuItem::Quality));
            let hits = ui::draw(&app, &mut cv, &assets);
            let picks: Vec<_> = hits.iter().filter(|(t, _)| matches!(t, Target::QualityPick(_))).collect();
            assert_eq!(picks.len(), ShareQuality::ALL.len(), "{role:?}");
            for (t, r) in &picks {
                assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= 1920.0 && r.y + r.h <= 1032.0, "{role:?} : {t:?} sort : {r:?}");
            }
            assert!(hits.iter().all(|(t, _)| !matches!(t, Target::Menu(_) | Target::ShareNewCode)), "{role:?} : rien d'autre que les choix");
        }
    }

    /// Les mots du panneau : durée, app, pastille, code.
    #[test]
    fn share_words() {
        crate::i18n::force_english(false);
        assert_eq!(duration_label(0), "moins d'une minute");
        assert_eq!(duration_label(59), "moins d'une minute");
        assert_eq!(duration_label(60), "1 min");
        assert_eq!(duration_label(3 * 60 + 40), "3 min");
        assert_eq!(duration_label(59 * 60 + 59), "59 min");
        assert_eq!(duration_label(3600), "1 h 00");
        assert_eq!(duration_label(3600 + 12 * 60), "1 h 12");
        assert_eq!(duration_label(2 * 3600 + 5 * 60), "2 h 05");
        assert_eq!((app_label("ios"), app_label("webos"), app_label("web"), app_label("tvos")), ("iPhone ou iPad".to_string(), "Téléviseur LG".to_string(), "Navigateur".to_string(), "Apple TV".to_string()));
        assert_eq!((guests_label(0), guests_label(1), guests_label(2)), ("0 invité".to_string(), "1 invité".to_string(), "2 invités".to_string()));
        assert_eq!(format_code("482917"), "482 917");
        // Le sous-titre de la tuile « Partager » : les invités, sinon le code, sinon « Code et QR code ».
        let view = |n: usize| ShareView { code: "482917".into(), guests: (0..n).map(|i| ShareGuest { id: format!("g{i}"), name: "Léa".into(), ..Default::default() }).collect(), ..Default::default() };
        assert_eq!(share_tile(None), ("Code et QR code".to_string(), false));
        assert_eq!(share_tile(Some(&view(0))), ("482 917".to_string(), true));
        assert_eq!(share_tile(Some(&view(1))), ("1 invité".to_string(), true));
        assert_eq!(share_tile(Some(&view(3))), ("3 invités".to_string(), true));
        let g = ShareGuest { id: "g".into(), name: "Léa".into(), role: ShareRole::PlayerKbm, app: "ios".into(), since: Some(1_000), quality: None, ..Default::default() };
        assert_eq!(g.line(), "Léa · Joueur, clavier et souris");
        assert_eq!(g.meta(1_000 + 4 * 60), "iPhone ou iPad · depuis 4 min");
        assert_eq!(g.meta(1_000 + 20), "iPhone ou iPad · depuis moins d'une minute");
        // Une horloge du téléviseur en retard sur celle de la Station : jamais de durée négative.
        assert_eq!(g.meta(1_000 - 90), "iPhone ou iPad · depuis moins d'une minute");
        assert_eq!(ShareGuest { since: None, ..g.clone() }.meta(5), "iPhone ou iPad");
        assert_eq!(ShareGuest { since: Some(0), ..g }.meta(5), "iPhone ou iPad");
        crate::i18n::force_english(true);
        assert_eq!(
            (duration_label(20), duration_label(3 * 60), duration_label(3600 + 12 * 60), guests_label(1), guests_label(3), app_label("webos")),
            ("under a minute".to_string(), "3 min".to_string(), "1 h 12".to_string(), "1 guest".to_string(), "3 guests".to_string(), "LG TV".to_string())
        );
        assert_eq!(
            [ShareRole::Spectator, ShareRole::Player, ShareRole::Kbm, ShareRole::PlayerKbm].map(|r| r.long_label()),
            ["Spectator", "Player", "Keyboard and mouse", "Player, keyboard and mouse"]
        );
        // Actions sur un invité : deux droits indépendants, chacun donné ou repris, jamais « Faire jouer » ni « Faire regarder ».
        let labels = |r: ShareRole| ShareMove::ALL.map(|m| m.label(r));
        assert_eq!(labels(ShareRole::Spectator), ["Give controllers", "Give keyboard and mouse"]);
        assert_eq!(labels(ShareRole::Player), ["Take back controllers", "Give keyboard and mouse"]);
        assert_eq!(labels(ShareRole::Kbm), ["Give controllers", "Take back keyboard and mouse"]);
        assert_eq!(labels(ShareRole::PlayerKbm), ["Take back controllers", "Take back keyboard and mouse"]);
        crate::i18n::force_english(false);
        assert_eq!(labels(ShareRole::Spectator), ["Donner les manettes", "Donner le clavier et la souris"]);
        assert_eq!(labels(ShareRole::Player), ["Reprendre les manettes", "Donner le clavier et la souris"]);
        assert_eq!(labels(ShareRole::Kbm), ["Donner les manettes", "Reprendre le clavier et la souris"]);
        assert_eq!(labels(ShareRole::PlayerKbm), ["Reprendre les manettes", "Reprendre le clavier et la souris"]);
        // Les libellés d'un invité : « Léa · Spectateur », « · Joueur », « · Clavier et souris », « · Joueur, clavier et souris ».
        let lines = [ShareRole::Spectator, ShareRole::Player, ShareRole::Kbm, ShareRole::PlayerKbm].map(|role| ShareGuest { name: "Léa".into(), role, ..Default::default() }.line());
        assert_eq!(lines, ["Léa · Spectateur", "Léa · Joueur", "Léa · Clavier et souris", "Léa · Joueur, clavier et souris"]);
        crate::i18n::force_english(false);
    }

    /// L'accueil propose « Rejoindre avec un code » à côté de « Ajouter un ordinateur », sans perdre d'ordinateur ;
    /// « Partager » et l'invité se dessinent : le panneau tient à l'écran avec quatre invités, la barre d'un invité
    /// n'a ni profil, ni réglages, ni « Partager », et la manette et le clavier ne figurent qu'avec leur rôle.
    #[test]
    fn share_screens_draw() {
        let mut app = tv();
        let mut cv = Canvas::new();
        let assets = Assets::load();
        app.go(Screen::Home);
        let hits = ui::draw(&app, &mut cv, &assets);
        let add = hits.iter().find(|(t, _)| *t == Target::AddCard).expect("ajouter").1;
        let join = hits.iter().find(|(t, _)| *t == Target::JoinCard).expect("rejoindre").1;
        assert!(join.x >= add.x + add.w && (join.y - add.y).abs() < 1.0 && join.x + join.w <= 1920.0, "côte à côte, dans l'écran");
        assert_eq!(hits.iter().filter(|(t, _)| matches!(t, Target::Host(_))).count(), 2);
        // Rejoindre : les champs, le pavé de chaque champ, tout à l'écran.
        app.join = JoinState { name: "LG OLED83G2".into(), message: Some("Aucun partage avec ce code. Demandez-en un nouveau, ou ouvrez le lien ou le QR code de la personne qui vous invite.".into()), ..JoinState::new() };
        app.go(Screen::Join);
        let hits = ui::draw(&app, &mut cv, &assets);
        for t in [Target::JoinCode, Target::JoinName, Target::JoinGo, Target::Key('0'), Target::KeyErase] {
            assert!(hits.iter().any(|(h, _)| *h == t), "{t:?}");
        }
        assert!(hits.iter().all(|(t, _)| *t != Target::Key('q')));
        // « Qualité de l'image » : les cinq choix en rangée sous le prénom, entre lui et « Rejoindre », sans passer sous le pavé.
        let quality: Vec<crate::app::Rect> = ShareQuality::ALL.iter().map(|q| hits.iter().find(|(h, _)| *h == Target::JoinQuality(*q)).unwrap_or_else(|| panic!("{q:?}")).1).collect();
        assert!(quality.windows(2).all(|w| w[0].x + w[0].w <= w[1].x && (w[0].y - w[1].y).abs() < 0.5), "une ligne, dans l'ordre");
        let (name, go) = (hits.iter().find(|(t, _)| *t == Target::JoinName).unwrap().1, hits.iter().find(|(t, _)| *t == Target::JoinGo).unwrap().1);
        assert!(name.y + name.h <= quality[0].y && quality[0].y + quality[0].h <= go.y, "sous le prénom, au-dessus de « Rejoindre »");
        let pad_x = hits.iter().filter(|(t, _)| matches!(t, Target::Key(_))).map(|(_, r)| r.x).fold(f32::MAX, f32::min);
        assert!(quality.last().unwrap().x + quality.last().unwrap().w < pad_x, "les choix ne passent pas sous le pavé");
        app.join.field = JoinField::Name;
        let hits = ui::draw(&app, &mut cv, &assets);
        for t in [Target::Key('q'), Target::Key('é'), Target::Key(' '), Target::KeyShift, Target::KeyErase] {
            assert!(hits.iter().any(|(h, _)| *h == t), "{t:?}");
        }
        for (t, r) in &hits {
            assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= 1920.0 && r.y + r.h <= 1080.0, "{t:?} sort de l'écran : {r:?}");
        }
        // Le panneau de l'hôte, avec quatre invités (un par combinaison de droits), tient à l'écran, boutons du bas
        // compris ; chaque invité a ses deux boutons de droits et « Retirer », côte à côte, dans la largeur du panneau.
        let view = shared_view();
        assert_eq!(view.guests.len(), 4);
        let mut s = session(&app);
        s.menu = false;
        s.share = Some(view);
        s.share_panel = true;
        app.session = Some(s);
        app.screen = Screen::Session;
        assert!(ui::session_overlay_visible(&app));
        let hits = ui::draw(&app, &mut cv, &assets);
        let rect = |t: Target| hits.iter().find(|(h, _)| *h == t).unwrap_or_else(|| panic!("{t:?} absent du panneau")).1;
        let mut need = vec![Target::ShareNewCode, Target::ShareStop];
        for i in 0..4 {
            need.extend([Target::SharePads(i), Target::ShareKbm(i), Target::ShareKick(i)]);
        }
        for t in need {
            let r = rect(t);
            assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= 1920.0 && r.y + r.h <= 1032.0, "{t:?} sort de l'écran : {r:?}");
        }
        let right = rect(Target::ShareStop);
        for i in 0..4 {
            let (p, k, x) = (rect(Target::SharePads(i)), rect(Target::ShareKbm(i)), rect(Target::ShareKick(i)));
            assert!(p.x + p.w <= k.x && k.x + k.w <= x.x, "ligne {i} : boutons qui se chevauchent : {p:?} {k:?} {x:?}");
            assert!(x.x + x.w <= right.x + right.w, "ligne {i} : « Retirer » sort du panneau : {x:?} contre {right:?}");
        }
        let per_guest = hits.iter().filter(|(t, _)| matches!(t, Target::SharePads(_) | Target::ShareKbm(_) | Target::ShareKick(_))).count();
        assert_eq!(per_guest, 12, "trois boutons par invité, jamais « Faire jouer » ni « Faire regarder »");
        // Le menu d'un hôte (trois rangées : « Partager » y est, le rappel du mode jeu ne les recouvre pas), puis d'un invité.
        let mut s = session(&app);
        s.menu = true;
        s.game_hint = true;
        app.session = Some(s);
        let hits = ui::draw(&app, &mut cv, &assets);
        let share = hits.iter().find(|(t, _)| *t == Target::Menu(MenuItem::Share)).expect("la tuile Partager").1;
        let dismiss = hits.iter().find(|(t, _)| *t == Target::HintDismiss).expect("le rappel").1;
        let last = hits.iter().filter(|(t, _)| matches!(t, Target::Menu(_))).map(|(_, r)| r.y + r.h).fold(0.0, f32::max);
        assert!(share.w > 0.0 && dismiss.y >= last, "le rappel est sous les tuiles ({dismiss:?}, {last})");
        for role in [ShareRole::Spectator, ShareRole::Player, ShareRole::Kbm, ShareRole::PlayerKbm] {
            let mut g = guest_session(role);
            g.menu = true;
            app.session = Some(g);
            let hits = ui::draw(&app, &mut cv, &assets);
            let has = |t: Target| hits.iter().any(|(h, _)| *h == t);
            assert!(!has(Target::Menu(MenuItem::Share)) && !has(Target::Menu(MenuItem::Settings)) && !has(Target::Menu(MenuItem::Profile(Profile::Bureau))), "{role:?}");
            assert_eq!(has(Target::Menu(MenuItem::Keys)), role.kbm(), "{role:?} : touches");
            assert_eq!(has(Target::Menu(MenuItem::RemoteMouse)), role.kbm(), "{role:?} : Magic Remote en souris");
            assert_eq!(has(Target::Menu(MenuItem::PadMouse)), role.kbm(), "{role:?} : manette en souris");
            assert_eq!(has(Target::Menu(MenuItem::Gamepads)), role.pads(), "{role:?} : les manettes seulement avec les manettes");
            assert!(has(Target::Menu(MenuItem::Resume)) && has(Target::Menu(MenuItem::Stats)) && has(Target::Menu(MenuItem::Disconnect)));
        }
    }

    /// Une rangée de l'accueil avec `n` ordinateurs (les deux de la démonstration et `n - 2` autres), le focus sur le premier.
    fn home_with(n: usize) -> App {
        let mut app = tv();
        for i in 0..n.saturating_sub(2) {
            let id = format!("x{i}");
            app.store.hosts.push(host(&id, &format!("Ordinateur {i}"), "192.168.1.90"));
            app.live.insert(id, HostLive { online: Online::Online, ..Default::default() });
        }
        app.go(Screen::Home);
        app.focus = Target::Host(0);
        app
    }

    fn rect_of(app: &App, t: Target) -> crate::app::Rect {
        app.hits.iter().find(|(h, _)| *h == t).map(|(_, r)| *r).unwrap_or_else(|| panic!("{t:?} absent"))
    }

    /// Avec beaucoup d'ordinateurs, la rangée de l'accueil glisse : tous restent atteignables à la croix (puis la carte du
    /// réseau, « Ajouter » et « Rejoindre »), la carte qui a le focus est toujours entière à l'écran, et un retour vers la
    /// gauche ramène la rangée. Avec peu d'ordinateurs elle ne bouge pas.
    #[test]
    fn home_row_scrolls_to_reach_every_computer() {
        let mut cv = Canvas::new();
        let assets = Assets::load();
        // Peu d'ordinateurs : la rangée tient, « Rejoindre » est entier à l'écran sans que rien ne glisse.
        let mut app = home_with(2);
        app.hits = ui::draw(&app, &mut cv, &assets);
        assert_eq!(rect_of(&app, Target::Host(0)).x, 96.0);
        let join = rect_of(&app, Target::JoinCard);
        assert!(join.x + join.w <= 1920.0 - 96.0);
        // Six ordinateurs : la croix passe par chaque carte, dans l'ordre, et chacune est entière à l'écran.
        let n = 6;
        let mut app = home_with(n);
        app.hits = ui::draw(&app, &mut cv, &assets);
        assert_eq!(app.hits.iter().filter(|(t, _)| matches!(t, Target::Host(_))).count(), n, "tous les ordinateurs sont inscrits");
        assert_eq!(rect_of(&app, Target::Host(0)).x, 96.0, "la rangée commence à sa place");
        let cut = rect_of(&app, Target::Host(5));
        assert!(cut.x + cut.w > 1920.0 - 96.0 && cut.x < 1920.0, "le sixième est coupé au bord : {cut:?}");
        let mut order = vec![Target::Host(0)];
        while app.focus != Target::JoinCard && order.len() < n + 4 {
            app.nav(Nav::Right);
            app.hits = ui::draw(&app, &mut cv, &assets);
            order.push(app.focus);
            let r = rect_of(&app, app.focus);
            assert!(r.x >= 0.0 && r.x + r.w <= 1920.0, "{:?} sort de l'écran : {r:?}", app.focus);
        }
        let mut expected: Vec<Target> = (0..n).map(Target::Host).collect();
        expected.extend([Target::Found(0), Target::AddCard, Target::JoinCard]);
        assert_eq!(order, expected, "la croix passe par chaque carte, dans l'ordre");
        // Le retour, un pas à gauche : la carte d'avant, entière.
        app.nav(Nav::Left);
        app.hits = ui::draw(&app, &mut cv, &assets);
        assert_eq!(app.focus, Target::AddCard);
        let r = rect_of(&app, Target::AddCard);
        assert!(r.x >= 0.0 && r.x + r.w <= 1920.0);
        // La Magic Remote : la carte coupée au bord se choisit en la survolant, et vient en entier.
        app.focus = Target::Host(0);
        app.hits = ui::draw(&app, &mut cv, &assets);
        let cut = rect_of(&app, Target::Host(5));
        app.pointer_moved(cut.x + 20.0, cut.y + 20.0);
        assert_eq!(app.focus, Target::Host(5));
        app.hits = ui::draw(&app, &mut cv, &assets);
        let r = rect_of(&app, Target::Host(5));
        assert!(r.x + r.w <= 1920.0 - 96.0 + 0.5, "{r:?}");
    }

    /// Hors de la rangée (« Se connecter » a le focus), l'ordinateur choisi reste visible, même au bout de la rangée.
    #[test]
    fn home_row_keeps_the_selected_computer_visible() {
        let mut cv = Canvas::new();
        let assets = Assets::load();
        let mut app = tv();
        for i in 0..6 {
            app.store.hosts.push(host(&format!("x{i}"), &format!("Ordinateur {i}"), "192.168.1.90"));
        }
        app.store.selected = Some("x5".into());
        app.go(Screen::Home);
        let hits = ui::draw(&app, &mut cv, &assets);
        let r = hits.iter().find(|(t, _)| *t == Target::Host(7)).map(|(_, r)| *r).unwrap();
        assert!(r.x >= 0.0 && r.x + r.w <= 1920.0, "{r:?}");
    }

    /// « Partager » impossible : le panneau que la tuile ouvre est réduit à la raison (ni code, ni invités, ni bouton),
    /// et tient à l'écran.
    #[test]
    fn share_panel_reduced_to_the_reason() {
        let mut cv = Canvas::new();
        let assets = Assets::load();
        let mut app = tv();
        app.live.get_mut("a").unwrap().share = Some(ShareAvail::Unsupported);
        let mut s = session(&app);
        s.menu = true;
        app.session = Some(s);
        app.screen = Screen::Session;
        let hits = ui::draw(&app, &mut cv, &assets);
        assert!(hits.iter().any(|(t, _)| *t == Target::Menu(MenuItem::Share)), "la tuile se choisit");
        app.activate(Target::Menu(MenuItem::Share));
        assert!(app.session.as_ref().unwrap().share_panel);
        let hits = ui::draw(&app, &mut cv, &assets);
        assert!(hits.iter().all(|(t, _)| !matches!(t, Target::ShareNewCode | Target::ShareStop | Target::ShareKick(_) | Target::SharePads(_) | Target::ShareKbm(_))));
    }

    // MARK: - Prêt de l'ordinateur

    /// « Rejoindre avec un code » tombe sur un code de prêt : « En attente de {hôte}… », « Annuler » retire la demande
    /// d'emprunt ; puis un refus du cœur.
    #[test]
    fn a_lend_code_from_join() {
        let mut app = tv();
        app.join = JoinState { code: "731402".into(), name: "Léa".into(), ..JoinState::new() };
        app.go(Screen::Join);
        app.activate(Target::JoinGo);
        let attempt = app.join.attempt;
        assert!(app.join_lending(attempt));
        app.borrow_pending(&BorrowSource::Code { attempt }, "Matthieu");
        assert_eq!((app.join.wait_host.as_deref(), app.focus), (Some("Matthieu"), Target::JoinCancel));
        assert_eq!(app.activate(Target::JoinCancel), vec![Action::BorrowCancel]);
        app.activate(Target::JoinGo);
        let attempt = app.join.attempt;
        app.join_lending(attempt);
        app.borrow_failed(&BorrowSource::Code { attempt }, "Matthieu a refusé.".into());
        assert_eq!(app.join.message.as_deref(), Some("Matthieu a refusé."));
    }

    // MARK: - Invitations

    /// « Rejoindre avec un code » tombe sur un code d'invitation (docs/invitations.md) : « Ajouter {ordinateur} »
    /// demande le mot de passe, masqué (« Afficher » le montre) ; « Ajouter l'ordinateur » est inactif tant que le champ
    /// est vide ; le refus va sous le champ ; Retour ramène à « Rejoindre avec un code » et une réponse tardive ne change
    /// plus l'écran ; la réussite garde l'ordinateur (le même, par son empreinte, sans doublon), le choisit et le dit.
    #[test]
    fn an_invite_code_from_join() {
        use crate::app::{invitation_added_notice, InvitationForm};
        let mut app = tv();
        let hosts = app.store.hosts.len();
        app.join = JoinState { code: "123456".into(), name: "Léa".into(), ..JoinState::new() };
        app.go(Screen::Join);
        app.activate(Target::JoinGo);
        let attempt = app.join.attempt;
        assert!(!app.join_invited(attempt + 1, "PC du salon"), "une autre recherche n'ouvre rien");
        assert!(app.join_invited(attempt, "PC du salon"));
        assert_eq!((app.screen, app.add.step.clone(), app.focus, app.join.busy), (Screen::Add, AddStep::Invitation, Target::Key('1'), false));
        assert_eq!((app.invitation.title(), app.invitation.adding()), ("Ajouter PC du salon".to_string(), "Ajout de PC du salon…".to_string()));
        assert_eq!(InvitationForm { computer: "Atelier".into(), ..InvitationForm::default() }.adding(), "Ajout d'Atelier…");
        assert!(app.activate(Target::InvitationGo).is_empty(), "inactif tant que le champ est vide");
        for c in "k7mq-p2xa".chars() {
            app.nav(Nav::Char(c));
        }
        app.nav(Nav::Erase);
        assert_eq!(app.invitation.password, "k7mq-p2x");
        assert!(!app.invitation.reveal);
        app.activate(Target::InvitationReveal);
        assert!(app.invitation.reveal);
        app.focus = Target::InvitationPassword;
        let acts = app.nav(Nav::Ok);
        let first = app.invitation.attempt;
        assert!(matches!(&acts[..], [Action::InviteLook { attempt, .. }] if *attempt == first), "l'empreinte d'abord");
        assert!(app.invitation_looked(first, crate::app::InviteSeen::Compare("sha256:aa".into())).is_empty());
        assert!(matches!(&app.add.step, AddStep::InviteVerify { .. }) && app.focus == Target::VerifyOk);
        let acts = app.activate(Target::VerifyOk);
        let first = app.invitation.attempt;
        assert_eq!(acts, vec![Action::RedeemInvite { attempt: first, compared: "sha256:aa".into(), password: "k7mq-p2x".into() }]);
        app.invitation_failed(first, "Mot de passe refusé.".into());
        assert_eq!((app.invitation.busy, app.invitation.message.as_deref()), (false, Some("Mot de passe refusé.")));
        // Retour pendant l'appel : « Rejoindre avec un code », le code toujours là ; la réponse n'y change rien.
        app.activate(Target::InvitationGo);
        let second = app.invitation.attempt;
        app.nav(Nav::Back);
        assert_eq!((app.screen, app.join.code.as_str()), (Screen::Join, "123456"));
        app.invitation_failed(second, "Mot de passe refusé.".into());
        assert_eq!(app.invitation.message, None);
        // Un autre essai, réussi : le même ordinateur (même empreinte d'Admin) prend le nouvel accès.
        app.activate(Target::JoinGo);
        let attempt = app.join.attempt;
        assert!(app.join_invited(attempt, ""));
        assert_eq!(app.invitation.title(), "Ajouter l'ordinateur");
        for c in "k7mqp2xa9fz3".chars() {
            app.activate(Target::Key(c));
        }
        app.activate(Target::InvitationGo);
        let third = app.invitation.attempt;
        let known = app.store.hosts[0].clone();
        let invited = Host { id: "n".into(), address: "10.8.0.4".into(), user: "LG-ab12".into(), ..known.clone() };
        assert_eq!(app.invitation_added(third, invited), vec![Action::Save, Action::Poll(known.id.clone())]);
        assert_eq!((app.screen, app.store.selected.as_deref(), app.store.hosts.len()), (Screen::Home, Some(known.id.as_str()), hosts));
        assert_eq!((app.store.hosts[0].address.as_str(), app.store.hosts[0].user.as_str()), ("10.8.0.4", "LG-ab12"));
        assert_eq!(app.toast.as_ref().map(|t| t.0.clone()), Some(format!("{} est ajouté.", known.name)));
        crate::i18n::force_english(true);
        assert_eq!(invitation_added_notice("PC"), "PC has been added.");
        crate::i18n::force_english(false);
    }

    /// La carte d'un ordinateur emprunté : « Emprunter » avec le mot de passe retenu ; « Rendre l'ordinateur » en session
    /// demande sa confirmation ; la fin sans le prêt laisse « Revenir ».
    #[test]
    fn borrowing_and_giving_back() {
        let mut app = tv();
        app.store.borrowed.push(borrowed());
        app.activate(Target::Borrowed(0));
        assert!(app.selected().is_none());
        app.go(Screen::Home);
        assert_eq!(app.focus, Target::Borrow);
        assert_eq!(app.activate(Target::Borrow), vec![Action::Borrow { id: "lend:m".into(), password: "secret".into() }]);
        app.borrow_done(&app.borrow_source());
        let mut s = borrow_session();
        s.menu = true;
        app.session = Some(s);
        app.screen = Screen::Session;
        app.activate(Target::Menu(MenuItem::GiveBack));
        assert_eq!(app.dialog, Some(Dialog::GiveBack { host: "Matthieu".into() }));
        assert!(app.nav(Nav::Back).is_empty() && app.dialog.is_none(), "Retour annule");
        app.activate(Target::Menu(MenuItem::GiveBack));
        assert_eq!(app.activate(Target::DialogOk), vec![Action::GiveBack]);
        if let Some(s) = app.session.as_mut() {
            s.phase = Phase::Ended { error: Some("L'ordinateur prêté ne répond plus.".into()) };
        }
        let acts = app.activate(Target::ComeBack);
        assert!(matches!(&acts[..], [Action::ComeBack(BorrowSource::Account { id, .. })] if id == "lend:m"));
        assert!(app.session.is_none() && app.borrow.busy);
    }

    /// L'enregistrement : pas de tuile sans `recording` ; « Enregistrer » part (une demande à la fois), le refus en
    /// avis ; pendant, le temps en sous-titre ; coupé dans Admin, la raison en avis ; la tuile d'un invité ne fait rien.
    #[test]
    fn recording_from_the_menu() {
        let mut cv = Canvas::new();
        let assets = Assets::load();
        let mut app = tv();
        let mut s = session(&app);
        s.menu = true;
        app.session = Some(s);
        app.screen = Screen::Session;
        let hits = ui::draw(&app, &mut cv, &assets);
        assert!(!hits.iter().any(|(t, _)| *t == Target::Menu(MenuItem::Record)), "Station qui n'enregistre pas");
        app.recording_changed(recording_sample(true, false, false, 0), None);
        let hits = ui::draw(&app, &mut cv, &assets);
        assert!(hits.iter().any(|(t, _)| *t == Target::Menu(MenuItem::Record)));
        assert_eq!(app.activate(Target::Menu(MenuItem::Record)), vec![Action::Recording(true)]);
        assert!(!app.session.as_ref().unwrap().menu);
        assert!(app.activate(Target::Menu(MenuItem::Record)).is_empty(), "une demande à la fois");
        app.recording_reply(Err("Moins de 2 Go libres sur l'ordinateur : impossible d'enregistrer.".into()));
        assert_eq!(app.session.as_ref().unwrap().notice.as_ref().map(|n| n.0.as_str()), Some("Moins de 2 Go libres sur l'ordinateur : impossible d'enregistrer."));
        app.recording_reply(Ok(Some(recording_sample(true, true, false, 134))));
        let r = app.session.as_ref().unwrap().recording.clone().unwrap();
        assert_eq!(r.tile().1, "02:14");
        app.session.as_mut().unwrap().menu = true;
        assert!(app.recording_tick().is_some_and(|t| t >= 134));
        assert_eq!(app.activate(Target::Menu(MenuItem::Record)), vec![Action::Recording(false)]);
        app.recording_reply(Ok(Some(recording_sample(false, false, false, 0))));
        app.session.as_mut().unwrap().menu = true;
        assert!(app.activate(Target::Menu(MenuItem::Record)).is_empty());
        assert_eq!(app.session.as_ref().unwrap().notice.as_ref().map(|n| n.0.as_str()), Some(crate::i18n::tr("L'enregistrement est coupé sur cet ordinateur (Admin › Enregistrements).", "Recording is turned off on this computer (Admin › Recordings).")));
        // Un invité : la tuile inactive, rien ne part.
        let mut g = guest_session(ShareRole::Spectator);
        g.menu = true;
        app.session = Some(g);
        app.recording_changed(recording_sample(true, true, true, 3), Some("Atelier enregistre la session.".into()));
        let hits = ui::draw(&app, &mut cv, &assets);
        assert!(hits.iter().any(|(t, _)| *t == Target::Menu(MenuItem::Record)));
        assert!(app.activate(Target::Menu(MenuItem::Record)).is_empty());
        assert_eq!(crate::app::recording_clock(3734), "1:02:14");
    }

    /// L'hôte : la tuile « Prêter l'ordinateur… » ouvre le panneau ; « Créer un code » part avec la durée et le compte
    /// Steam choisis ; Station trop ancienne : le panneau se réduit à la raison.
    #[test]
    fn lending_from_the_menu() {
        let mut cv = Canvas::new();
        let assets = Assets::load();
        let mut app = tv();
        let mut s = session(&app);
        s.menu = true;
        app.session = Some(s);
        app.screen = Screen::Session;
        app.activate(Target::Menu(MenuItem::Lend));
        assert!(app.session.as_ref().unwrap().lend_panel);
        assert_eq!(app.focus, Target::LendCreate);
        app.activate(Target::LendDuration(0));
        let acts = app.activate(Target::LendCreate);
        assert_eq!(acts, vec![Action::Lend(LendOp::Code(Some(3600), LendSteam::Friend)), Action::Save]);
        app.lend_reply(Ok(lend_view(true, false)));
        assert_eq!(app.focus, Target::LendCancelCode);
        let hits = ui::draw(&app, &mut cv, &assets);
        assert!(hits.iter().any(|(t, _)| *t == Target::LendCancelCode));
        app.live.get_mut("a").unwrap().lend = Some(crate::app::LendAvail::Unsupported);
        let hits = ui::draw(&app, &mut cv, &assets);
        assert!(hits.iter().all(|(t, _)| !matches!(t, Target::LendCreate | Target::LendCancelCode)));
    }

    /// Un lien d'invitation (paramètres de lancement) ouvre l'ajout « Avec un compte d'ami » : titre avec le prénom de
    /// l'hôte, identifiant rempli, sa Station et son relais partent avec « Ajouter » ; Retour : l'accueil. Pendant une
    /// session il attend ; un lien illisible le dit en avis.
    #[test]
    fn an_invitation_link() {
        crate::i18n::force_english(false);
        let mut app = tv();
        let inv = InviteUi { address: "192.168.1.42".into(), port: 24811, fingerprint: Some("sha256:aa".into()), login: "lea".into(), relay: Some("share.kybernow.app".into()), sid: Some("abcdefghijklmnopqrstuvwxyz".into()), name: Some("Hugo".into()) };
        assert_eq!(inv.title(), "Hugo vous prête son ordinateur.");
        assert_eq!(InviteUi { name: None, ..inv.clone() }.title(), "Avec un compte d'ami");
        let mut s = session(&app);
        s.menu = true;
        app.session = Some(s);
        app.screen = Screen::Session;
        assert!(app.open_link(LinkUi::Invite(inv)).is_empty());
        assert!(app.pending_link.is_some() && app.screen == Screen::Session, "pendant une session, le lien attend");
        app.session = None;
        app.go(Screen::Home);
        app.poll_link();
        assert_eq!((app.screen, app.add.step.clone(), app.friend.login.as_str()), (Screen::Add, AddStep::Friend, "lea"));
        for c in "secret".chars() {
            app.nav(Nav::Char(c));
        }
        let acts = app.activate(Target::FriendGo);
        assert_eq!(acts, vec![Action::FriendProbe { address: "192.168.1.42".into(), port: 24811 }], "le lien ne fait pas foi");
        // Hors de portée : l'empreinte du lien se compare, le relais l'exigera.
        app.friend_probed("192.168.1.42".into(), 24811, None);
        assert_eq!(app.add.step, AddStep::FriendVerify { address: "192.168.1.42".into(), port: 24811, fingerprint: "sha256:aa".into() });
        let acts = app.activate(Target::VerifyOk);
        assert!(matches!(&acts[..], [Action::FriendAdd { address, relay: Some(_), sid: Some(_), login, editing: None, .. }] if address == "192.168.1.42" && login == "lea"), "{acts:?}");
        app.friend.busy = false;
        app.nav(Nav::Back);
        assert_eq!(app.screen, Screen::Home);
        app.open_link(LinkUi::BadInvite);
        assert_eq!(app.toast.as_ref().map(|(t, _)| t.as_str()), Some("Ce lien d'invitation est illisible."));
    }

    /// Les textes ajoutés à la réunion des apps (docs/link-ui.md, « Textes des apps ») ; « Se déconnecter » dans le menu
    /// de l'ami ; la demande d'un créneau ne se refuse pas ; le code de prêt attend le lien du relais comme le partage.
    #[test]
    fn lend_app_words_and_relay() {
        let mut cv = Canvas::new();
        let assets = Assets::load();
        crate::i18n::force_english(false);
        assert_eq!(crate::app::remove_borrowed_question("Hugo"), "Retirer l'ordinateur d'Hugo de cet appareil ?");
        assert_eq!(crate::app::remove_borrowed_question("Matthieu"), "Retirer l'ordinateur de Matthieu de cet appareil ?");
        assert_eq!(LendAvail::Impossible.text(), Some("Le prêt n'est pas possible sur cet ordinateur."));
        assert_eq!(crate::app::time_left_label(2 * 3600), "Encore 2 h");
        assert_eq!(crate::app::time_left_label(80 * 60), "Encore 1 h 20");
        assert_eq!(crate::app::time_left_label(20), "Encore moins d'une minute");
        let slot = LendRequestUi { id: "r1".into(), name: "Hugo".into(), app: "ios".into(), slot: true, ..Default::default() };
        assert_eq!(slot.line(), "Créneau d'Hugo\u{202F}: l'ordinateur lui est prêté dans 2 min.");
        crate::i18n::force_english(true);
        assert_eq!(crate::app::remove_borrowed_question("Hugo"), "Remove Hugo's computer from this device?");
        assert_eq!(crate::app::time_left_label(20), "Less than a minute left");
        crate::i18n::force_english(false);
        // L'ami : « Se déconnecter » et « Rendre l'ordinateur » dans le menu.
        let mut app = tv();
        let mut s = borrow_session();
        s.menu = true;
        app.session = Some(s);
        app.screen = Screen::Session;
        let hits = ui::draw(&app, &mut cv, &assets);
        assert!(hits.iter().any(|(t, _)| *t == Target::Menu(MenuItem::Disconnect)) && hits.iter().any(|(t, _)| *t == Target::Menu(MenuItem::GiveBack)));
        assert_eq!(app.activate(Target::Menu(MenuItem::Disconnect)), vec![Action::Disconnect]);
        // L'hôte : un créneau ne se refuse pas.
        let mut app = tv();
        let mut s = session(&app);
        s.lend_panel = true;
        app.session = Some(s);
        app.screen = Screen::Session;
        app.lend_reply(Ok(LendHostView { enabled: true, requests: vec![slot], ..Default::default() }));
        let hits = ui::draw(&app, &mut cv, &assets);
        assert!(hits.iter().all(|(t, _)| *t != Target::LendRefuse(0)), "pas de « Refuser » pour un créneau");
        assert!(app.activate(Target::LendRefuse(0)).is_empty());
        app.lend_reply(Err(String::new()));
        // Le lien du relais en préparation, gardé tant que le code reste le même ; puis le lien du réseau.
        let code = |relay| LendCodeUi { code: "731402".into(), web: "https://h:1/link/?join=731402".into(), relay, ..Default::default() };
        app.lend_reply(Ok(LendHostView { enabled: true, code: Some(code(Some(ShareRelay::Connecting))), ..Default::default() }));
        let c = app.session.as_ref().unwrap().lend.as_ref().unwrap().code.clone().unwrap();
        assert!(c.relay_preparing() && c.relay_since.is_some());
        assert_eq!(c.relay_wait_text(), Some("Préparation du lien hors de chez vous…"));
        app.lend_changed(Some(LendHostView { enabled: true, code: Some(code(Some(ShareRelay::Connecting))), ..Default::default() }));
        assert_eq!(app.session.as_ref().unwrap().lend.as_ref().unwrap().code.as_ref().unwrap().relay_since, c.relay_since);
        let late = LendCodeUi { relay_since: Instant::now().checked_sub(crate::app::RELAY_LINK_WAIT + Duration::from_secs(1)), ..c };
        assert_eq!((late.relay_preparing(), late.relay_wait_text(), late.relay_down_text()), (false, None, Some("Pas encore joignable hors de chez vous.")));
    }
}

/// La mise à jour des Stations (docs/link-ui.md, « Mise à jour des Stations ») : le bandeau (à mettre à jour, avec le
/// focus, pendant, échec, hors de chez vous), la puce « · Mise à jour » d'une autre carte, l'avis pour une Station et
/// pour plusieurs (une à jour, une refusée, une en cours).
fn offer_shots(app: &mut App, cv: &mut Canvas, assets: &Assets, dir: &Path, en: bool) {
    use crate::station_offer::{OfferBanner, RowState};
    let selected = app.store.selected.clone();
    let ids: Vec<String> = app.store.hosts.iter().map(|h| h.id.clone()).collect();
    let (first, other) = (ids[0].clone(), ids.get(1).cloned().unwrap_or_default());
    app.store.selected = Some(first.clone());
    let before = app.live.get(&first).cloned().unwrap_or_default();
    if let Some(l) = app.live.get_mut(&first) {
        l.online = Online::Online;
        l.station = StationKnown::Info(StationLive { version: "0.11.2".into(), update_available: true, update_version: Some("0.11.3".into()), installable: true, ..Default::default() });
        l.offer.banner = OfferBanner::Update("0.11.3".into());
    }
    if let Some(l) = app.live.get_mut(&other) {
        l.offer.chip = true;
    }
    app.go(Screen::Home);
    app.focus = Target::OfferUpdate;
    shot(app, cv, assets, None, dir, "40-maj-station-bandeau");
    app.station_origin = crate::station_offer::Origin::Banner;
    app.station = Some(StationUi { host: first.clone(), phase: StationPhase::Asking(StationOp::Update), message: None, done: false });
    app.focus = Target::Connect;
    shot(app, cv, assets, None, dir, "40b-maj-station-pendant");
    let late = if en { "The Station is taking a while to come back. Open Admin to find out more." } else { "La Station tarde à revenir. Ouvrez Admin pour en savoir plus." };
    app.station = Some(StationUi { host: first.clone(), phase: StationPhase::Idle, message: Some(late.into()), done: false });
    app.focus = Target::OfferUpdate;
    shot(app, cv, assets, None, dir, "40c-maj-station-echec");
    app.station = None;
    app.station_origin = Default::default();
    if let Some(l) = app.live.get_mut(&first) {
        l.offer.banner = OfferBanner::Away("0.11.3".into());
    }
    app.focus = Target::OfferLater;
    shot(app, cv, assets, None, dir, "40d-maj-station-hors-de-chez-vous");
    if let Some(l) = app.live.get_mut(&first) {
        l.offer.banner = OfferBanner::None;
    }
    let name = |id: &str| app.store.host(id).map(|h| h.name.clone()).unwrap_or_default();
    let rows = vec![(first.clone(), name(&first), "0.11.3".to_string())];
    let many: Vec<(String, String, String)> = ids.iter().take(3).map(|id| (id.clone(), name(id), "0.11.3".to_string())).collect();
    app.open_station_notice(rows, "0.11.3");
    shot(app, cv, assets, None, dir, "41-maj-station-avis");
    app.open_station_notice(many, "0.11.3");
    if let Some(n) = app.station_notice.as_mut() {
        n.rows[0].state = RowState::Done;
        if n.rows.len() > 1 {
            n.rows[1].state = RowState::Refused("Pixel 9".into());
        }
        if n.rows.len() > 2 {
            n.rows[2].state = RowState::Busy;
        }
    }
    shot(app, cv, assets, None, dir, "41b-maj-station-avis-plusieurs");
    app.station_notice = None;
    if let Some(l) = app.live.get_mut(&other) {
        l.offer.chip = false;
    }
    app.live.insert(first, before);
    app.store.selected = selected;
}

// MARK: - Accueil et compte KyberNow

/// L'accueil au premier lancement (docs/link-ui.md, « Accueil et compte KyberNow ») : les trois écrans (l'écran 2 avec
/// son code, puis refusé), la carte du compte de la rangée (puis revenue : « Ne plus afficher »), « Hors de chez
/// vous ? », le bandeau après un appairage.
fn welcome_shots(en: bool, cv: &mut Canvas, assets: &Assets, dir: &Path) {
    let mut app = demo(en);
    app.update = UpdateState::Unknown;
    app.welcome_at_launch();
    shot(&mut app, cv, assets, None, dir, "70-bienvenue-1");
    app.activate(Target::WelcomeNext);
    let attempt = app.accounts.flow.attempt;
    shot(&mut app, cv, assets, None, dir, "70b-bienvenue-2-demande");
    app.account_code(attempt, Ok(kn_code()));
    shot(&mut app, cv, assets, None, dir, "70c-bienvenue-2");
    app.account_signed_in(attempt, Err(crate::accounts::SignInFail::Denied));
    shot(&mut app, cv, assets, None, dir, "70d-bienvenue-2-refuse");
    app.activate(Target::WelcomeNext);
    shot(&mut app, cv, assets, None, dir, "70e-bienvenue-3");
    app.activate(Target::WelcomeSkip);

    // La carte du compte, en fin de rangée (la rangée glisse jusqu'à elle).
    app.store.selected = Some("a".into());
    app.go(Screen::Home);
    app.focus = Target::WelcomeCardConnect;
    shot(&mut app, cv, assets, None, dir, "71-compte-carte");
    app.store.welcome.card_closed = 1;
    app.focus = Target::WelcomeCardClose;
    shot(&mut app, cv, assets, None, dir, "71b-compte-carte-revenue");
    app.store.welcome.card_closed = 0;
    app.focus = Target::AccountSignIn;
    shot(&mut app, cv, assets, None, dir, "71c-compte-bouton");

    // « Hors de chez vous ? » sur « Portable », hors ligne.
    app.store.selected = Some("b".into());
    app.go(Screen::Home);
    app.activate(Target::Connect);
    shot(&mut app, cv, assets, None, dir, "72-hors-de-chez-vous");
    app.dialog = None;

    // Le bandeau après un appairage.
    app.store.selected = Some("a".into());
    app.welcome.paired = Some("a".into());
    app.go(Screen::Home);
    app.focus = Target::WelcomePairedConnect;
    shot(&mut app, cv, assets, None, dir, "73-apres-appairage");
    app.welcome.paired = None;
}

#[cfg(test)]
mod welcome_tests {
    use super::*;
    use crate::app::{Nav, Online};
    use crate::station_offer::OfferBanner;

    /// Les éléments choisissables tiennent dans l'écran et ne se chevauchent pas.
    fn fits(hits: &[(Target, crate::app::Rect)], what: &str) {
        for (t, r) in hits {
            assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= 1920.5 && r.y + r.h <= 1080.5, "{what} : {t:?} sort de l'écran ({r:?})");
        }
        for (i, (a, ra)) in hits.iter().enumerate() {
            for (b, rb) in hits.iter().skip(i + 1) {
                let overlap = ra.x < rb.x + rb.w - 0.5 && rb.x < ra.x + ra.w - 0.5 && ra.y < rb.y + rb.h - 0.5 && rb.y < ra.y + ra.h - 0.5;
                assert!(!overlap || a == b, "{what} : {a:?} et {b:?} se chevauchent");
            }
        }
    }

    fn rect(hits: &[(Target, crate::app::Rect)], t: Target) -> crate::app::Rect {
        hits.iter().find(|(x, _)| *x == t).unwrap_or_else(|| panic!("{t:?}")).1
    }

    /// Les trois écrans, la carte du compte, le bandeau après un appairage, la mise à jour de la Station avec la carte
    /// et le bouton du compte : tout tient, rien ne se chevauche, en français et en anglais ; chaque bouton tient sur
    /// une ligne (un bouton n'a qu'une ligne de texte : sa hauteur ne bouge pas).
    #[test]
    fn welcome_screens_fit() {
        let assets = Assets::load();
        for en in [false, true] {
            crate::i18n::force_english(en);
            let mut cv = Canvas::new();
            let mut app = demo(en);
            app.found.push(Found { name: "Bureau-Salon".into(), address: "192.168.1.43".into(), port: 31250, fingerprint: None });
            app.found.push(Found { name: "Grenier".into(), address: "192.168.1.44".into(), port: 31250, fingerprint: None });
            app.welcome_at_launch();
            for step in 1..=3u8 {
                assert_eq!(app.welcome.step, step);
                let hits = ui::draw(&app, &mut cv, &assets);
                fits(&hits, &format!("accueil {step}"));
                assert!(rect(&hits, Target::WelcomeSkip).h < 60.0);
                if step == 2 {
                    let attempt = app.accounts.flow.attempt;
                    app.account_code(attempt, Ok(kn_code()));
                    fits(&ui::draw(&app, &mut cv, &assets), "accueil 2, le code");
                    app.account_signed_in(attempt, Err(crate::accounts::SignInFail::Denied));
                    let hits = ui::draw(&app, &mut cv, &assets);
                    fits(&hits, "accueil 2, refusé");
                    assert!(hits.iter().any(|(t, _)| *t == Target::AccountNewCode));
                }
                if step == 3 {
                    assert!(hits.iter().any(|(t, _)| *t == Target::Found(1)) && !hits.iter().any(|(t, _)| *t == Target::Found(2)), "deux ordinateurs du réseau au plus");
                    app.hits = hits;
                    app.nav(Nav::Right);
                    app.nav(Nav::Right);
                    assert_eq!(app.focus, Target::JoinCard);
                    break;
                }
                app.hits = hits;
                app.activate(Target::WelcomeNext);
            }

            // L'accueil sans compte : le bouton du haut, la carte (la rangée glisse jusqu'à elle), avec et sans le
            // bandeau de la mise à jour de la Station, et le bandeau après un appairage.
            let mut app = demo(en);
            app.update = UpdateState::Available { version: "0.11.3".into(), channel: "stable".into(), page: String::new() };
            app.store.welcome.welcome_done();
            app.go(Screen::Home);
            for (what, offer, paired) in [("accueil", false, false), ("mise à jour", true, false), ("appairage", false, true), ("les deux", true, true)] {
                app.live.get_mut("a").unwrap().offer.banner = if offer { OfferBanner::Update("0.11.3".into()) } else { OfferBanner::None };
                app.welcome.paired = paired.then(|| "a".to_string());
                for focus in [Target::Connect, Target::WelcomeCardConnect] {
                    app.focus = focus;
                    let hits = ui::draw(&app, &mut cv, &assets);
                    // La rangée glisse : les cartes hors de l'écran restent inscrites, sans être dessinées.
                    let visible: Vec<_> = hits.iter().filter(|(_, r)| r.x >= 0.0 && r.x + r.w <= 1920.5).cloned().collect();
                    fits(&visible, what);
                    let button = rect(&hits, Target::AccountSignIn);
                    assert!(button.h < 60.0 && button.x > 1000.0, "{what} : le bouton du compte, en haut à droite");
                    assert!(button.x + button.w <= rect(&hits, Target::AppSettings).x, "{what}");
                    let card = rect(&hits, Target::WelcomeCardConnect);
                    assert!(card.h < 50.0 && card.y > rect(&hits, Target::Connect).y, "{what}");
                    if focus == Target::WelcomeCardConnect {
                        let close = rect(&hits, Target::WelcomeCardClose);
                        assert!(card.x >= 0.0 && close.x + close.w <= 1824.5, "{what} : la carte entière à l'écran");
                    }
                    // Un seul bandeau : la mise à jour d'abord.
                    assert_eq!(hits.iter().any(|(t, _)| *t == Target::WelcomePairedConnect), paired && !offer, "{what}");
                    assert_eq!(hits.iter().any(|(t, _)| *t == Target::OfferUpdate), offer, "{what}");
                }
            }

            // « Hors de chez vous ? ».
            app.live.get_mut("a").unwrap().offer.banner = OfferBanner::None;
            app.welcome.paired = None;
            app.store.selected = Some("b".into());
            app.go(Screen::Home);
            assert_eq!(app.live.get("b").map(|l| l.online), Some(Online::Offline));
            app.activate(Target::Connect);
            assert!(matches!(app.dialog, Some(crate::app::Dialog::Away { .. })));
            let hits = ui::draw(&app, &mut cv, &assets);
            fits(&hits, "hors de chez vous");
            assert_eq!(hits.len(), 2);
        }
        crate::i18n::force_english(false);
    }

    /// Les captures de l'accueil se produisent, dans les deux langues.
    #[test]
    fn welcome_shots_are_produced() {
        let dir = std::env::temp_dir().join(format!("kn-webos-accueil-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let assets = Assets::load();
        for en in [false, true] {
            let mut cv = Canvas::new();
            welcome_shots(en, &mut cv, &assets, &dir);
        }
        for n in ["70-bienvenue-1", "70c-bienvenue-2", "70e-bienvenue-3", "71-compte-carte", "72-hors-de-chez-vous", "73-apres-appairage"] {
            assert!(dir.join(format!("{n}.png")).exists(), "{n}");
        }
        crate::i18n::force_english(false);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
