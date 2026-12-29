//! Captures des écrans, avec des données de démonstration, sans SDL ni cœur
//! (sur Mac aussi) :
//!
//!     cargo run -p kybernow-linux --no-default-features -- --preview <dossier> [fr|en]
//!
//! Une image PNG par écran et par interface : bureau (1280 × 800, en pixels
//! doubles : écran HiDPI ; et la fenêtre la plus étroite, 960 × 600), Steam
//! Deck (1280 × 800) et salon (1920 × 1080). Les écrans de session sont posés
//! sur une fausse image d'ordinateur.

use std::path::Path;
use std::time::{Duration, Instant};

use tiny_skia::Pixmap;

use crate::app::{AddStep, App, BarMenu, BorrowSessionUi, BorrowSource, BorrowUi, Confirm, Found, FriendForm, HostLive, InvitationForm, InviteUi, JoinField, JoinState, Layout, LendAvail, LendCodeUi, LendHostState, LendHostView, LendLive, LendNoticeKind, LendRequestUi, LendSlotUi, LendState, LendSteam, LinkUi, MenuItem, NetKind, Online, PadInfo, PathKind, Phase, RouteUi, Screen, ScreensPlan, Section, SessionUi, Setting, ShareAvail, ShareGuest, ShareQuality, ShareRelay, ShareRole, ShareView, StationKind, StationLive, StationOp, StationStep, Stats, Target};
use crate::model::{Borrowed, Host, HostSettings, LastSession, Profile, Store, WakeCard};
use crate::ui::{self, canvas::Canvas};

fn demo_image(seed: u32) -> Pixmap {
    let (w, h) = (640u32, 400u32);
    let mut p = Pixmap::new(w, h).unwrap();
    let d = p.data_mut();
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let t = y as f32 / h as f32;
            let sky = y < h * 6 / 10;
            let (r, g, b) = if sky { (40.0 + 30.0 * t, 58.0 + 40.0 * t, 85.0 + 60.0 * t) } else { (34.0 + (seed % 7) as f32, 48.0 + 20.0 * (1.0 - t), 42.0) };
            let sun = ((x as f32 - 440.0).powi(2) + (y as f32 - 120.0).powi(2)).sqrt() < 44.0;
            let (r, g, b) = if sun { (230.0, 200.0, 150.0) } else { (r, g, b) };
            d[i] = r as u8;
            d[i + 1] = g as u8;
            d[i + 2] = b as u8;
            d[i + 3] = 255;
        }
    }
    p
}

/// Une Station 0.5.0 ; `update` : une version publiée, installable depuis un appareil.
fn station(version: &str, update: Option<&str>) -> StationLive {
    StationLive {
        version: version.into(),
        supported: true,
        available: update.is_some(),
        update_version: update.map(str::to_string),
        installable: update.is_some(),
        ..Default::default()
    }
}

pub(crate) fn host(id: &str, name: &str, addr: &str) -> Host {
    Host {
        id: id.into(),
        name: name.into(),
        address: addr.into(),
        port: 24811,
        fingerprint: Some("sha256:7c:3a:91:e0:4b:2d:a8:1f".into()),
        user: "steamdeck-salon".into(),
        password: String::new(),
        os: Some("Windows 11 Pro 24H2".into()),
        gpu: Some("GeForce RTX 4070".into()),
        av1: true,
        pyrowave: false,
        mac: None,
        wake: vec![WakeCard { mac: "3C:7C:3F:12:AB:CD".into(), ipv4: Some(addr.into()), kind: "ethernet".into(), armed: Some(true), ..Default::default() }],
        relay: None,
        settings: HostSettings::default(),
        last: None,
    }
}

pub(crate) fn demo(english: bool, layout: Layout) -> App {
    crate::i18n::set_english(english);
    let mut store = Store::default();
    let mut a = host("a", "Tour du salon", "192.168.1.42");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    a.last = Some(LastSession { hdr: false, median: 6.8, p95: 9.4, seconds: 4320, mode: "1920 × 1200".into(), hz: 120, codec: "HEVC".into(), mbps: 38.0, at: now - 86400, screens: 1, route: String::new() });
    store.hosts.push(a);
    let mut b = host("b", "Portable pro", "100.84.12.9");
    b.os = Some("Windows 11 Pro".into());
    b.gpu = None;
    store.hosts.push(b);
    let mut c = host("c", "Mini du bureau", "192.168.1.60");
    c.gpu = Some("Radeon 780M".into());
    store.hosts.push(c);
    store.selected = Some("a".into());
    let mut app = App::new(store, layout);
    app.device_name = if layout == Layout::Desktop { "fedora-bureau".into() } else { "Steam Deck".into() };
    let m = &mut app.machine;
    match layout {
        Layout::Desktop => {
            m.os = "Fedora Linux 42".into();
            m.desktop = "GNOME 48, Wayland".into();
            m.gpu = "Mesa Gallium driver 25.1 for AMD Radeon 780M (radeonsi, phoenix, ACO)".into();
            m.display = (2560, 1600);
            m.refresh = 165;
            m.vrr = Some(true);
            m.audio_name = "PipeWire".into();
        }
        Layout::Handheld => {
            m.os = "SteamOS 3.7".into();
            m.desktop = "gamescope".into();
            m.model = "Steam Deck OLED".into();
            m.gpu = "Mesa Gallium driver 25.0 for AMD Custom GPU 0932 (radeonsi, vangogh, ACO)".into();
            m.display = (1280, 800);
            m.refresh = 90;
            m.vrr = Some(false);
            m.battery = Some((68, false));
            m.audio_name = "PipeWire".into();
        }
        Layout::Tv => {
            m.os = "SteamOS 3.7".into();
            m.desktop = "gamescope".into();
            m.gpu = "Mesa Gallium driver 25.1 for AMD Radeon RX 7600 (radeonsi, navi33, ACO)".into();
            m.hw_av1 = true;
            m.display = (3840, 2160);
            m.refresh = 120;
            m.vrr = Some(true);
            m.display_name = "LG C4, HDMI 2.1".into();
            m.audio_channels = 6;
            m.audio_name = "HDMI · Denon AVR".into();
        }
    }
    app.net.kind = if layout == Layout::Tv { NetKind::Ethernet } else { NetKind::Wifi };
    app.net.link_mbps = Some(2500);
    app.net.band = Some("5 GHz".into());
    app.live.insert("a".into(), HostLive { hdr: None, online: Online::Online, virtual_display: Some(true), station: Some(station("0.5.0", None)), own_device: Some(true), max_screens: Some(4), share: Some(crate::app::ShareAvail::Available), lend: Some(crate::app::LendAvail::Available), lend_view: None, ..Default::default() });
    app.live.insert("b".into(), HostLive { online: Online::Offline, ..Default::default() });
    app.live.insert("c".into(), HostLive { hdr: None, online: Online::Online, virtual_display: Some(true), station: Some(station("0.5.0", None)), own_device: Some(true), max_screens: Some(4), share: Some(crate::app::ShareAvail::Available), lend: Some(crate::app::LendAvail::Available), lend_view: None, ..Default::default() });
    app.images.insert("a".into(), demo_image(1));
    app.image_is_last.insert("a".into(), true);
    app.found.push(Found { name: "MINI-PC".into(), address: "192.168.1.57".into(), port: 31207, fingerprint: Some("sha256:7c:3a:91:e0:4b:2d:a8:1f".into()) });
    app.pads = vec![
        PadInfo { slot: 0, name: "Xbox Wireless Controller".into(), rumble: true, trigger_rumble: true, buttons: 1, axes: [9000, -12000, 0, 0, 23000, 0], battery: Some("80 %".into()), motors: (0.6, 0.25) },
        PadInfo { slot: 1, name: "DualSense Wireless Controller".into(), rumble: true, trigger_rumble: false, buttons: 0, axes: [0; 6], battery: None, motors: (0.0, 0.0) },
    ];
    app
}

fn session(app: &App) -> SessionUi {
    let (w, h, fps) = app.session_mode(app.selected().unwrap());
    let mut s = SessionUi::new(1, "a", "Tour du salon", Profile::Jeu, false, true, 1);
    s.phase = Phase::Streaming;
    s.menu = true;
    s.stats = Some(Stats {
        latency_ms: Some(7.4),
        fps: fps as f64,
        mbps: 31.0,
        lost: 0,
        mode: format!("{w} × {h}"),
        decoder: "VA-API HEVC".into(),
        audio: Some((8.0, 4.0)),
        // Pertes des 30 dernières secondes : une image et quelques paquets, une image clé ; la session.
        losses: vec![(0, 0, 0), (0, 3, 0), (1, 6, 1), (0, 0, 0)],
        session_lost: (4, 21),
        aim: None,
        session_keys: 2,
        rtt_ms: Some(2.1),
        measured: Some(98.0),
        history: vec![7.0, 7.4, 6.9, 8.1, 7.2, 7.6, 6.8, 9.0, 7.1, 7.3, 7.0, 7.5],
        // Le trajet d'une image : les mesures de l'ordinateur (capture, encodage, envoi, réseau) et de l'appareil.
        stages: Stats::stages(Some([0.8, 2.2, 0.4, 0.8, 1.3, 1.9]), None),
        hdr: false,
        lost_frames: 0,
        lowered: None,
        // Le débit des dernières secondes, et le débit visé : baissé par le débit automatique, puis remonté.
        bitrate_history: [31.0, 30.2, 32.5, 29.8, 24.1, 21.7, 22.4, 26.0, 29.5, 30.8, 31.4, 31.0].iter().zip([60.0, 60.0, 60.0, 60.0, 42.0, 42.0, 42.0, 50.0, 60.0, 60.0, 60.0, 60.0]).map(|(m, t)| (*m, Some(t))).collect(),
        target: Some((crate::i18n::tr("Débit visé", "Target bitrate").into(), crate::i18n::tr("60 Mbit/s · adaptatif", "60 Mbit/s · adaptive").into())),
    });
    s.started = Instant::now() - Duration::from_millis(2100);
    s.opened_at = Some(Instant::now() - Duration::from_secs(30));
    s
}

/// Une capture : l'écran dessiné deux fois (la seconde avec le focus posé
/// sur un élément inscrit au premier dessin).
fn shot(app: &mut App, cv: &mut Canvas, video: Option<&Pixmap>, dir: &Path, name: &str) {
    shot_view(app, cv, video, dir, name, ui::View::SINGLE);
}

/// Les défauts de ce dessin (`ui::mesure`), et, dans les captures « tout », ce qu'on n'atteint pas aux flèches. Les
/// réglages défilent (`App::scroll`) : ce qui est sous la barre du haut ou celle du bas n'est pas le sujet.
#[cfg(test)]
fn releve(app: &mut App, cv: &mut Canvas, name: &str, view: ui::View) {
    if name.contains("-tout-") && app.screen != Screen::Session || name.contains("-tout-menu") {
        ui::mesure::ajoute(name, unreached(app, cv, view));
    }
    let scrolls = app.screen == Screen::Settings && app.confirm.is_none();
    let v = app.settings_view.get();
    let hidden = |y0: f32, y1: f32| scrolls && (y1 > v.bottom || y0 < v.top);
    // Notés en pixels (l'écran des manettes change d'échelle le temps de son dessin).
    let k = cv.k;
    let textes: Vec<_> = cv.textes.iter().map(|t| ui::mesure::Texte { x0: t.x0 / k, x1: t.x1 / k, base: t.base / k, corps: t.corps / k, ..t.clone() }).filter(|t| t.x0 < v.left || !hidden(t.base - t.corps, t.base)).collect();
    let hits: Vec<_> = app.hits.iter().filter(|(_, r)| r.x < v.left || !hidden(r.y, r.y + r.h)).cloned().collect();
    ui::mesure::releve(name, &textes, &hits, cv.w, cv.h);
}

/// Les éléments de cet écran qu'on n'atteint pas aux flèches (croix de la manette, clavier) depuis celui qui a le focus,
/// en suivant les flèches comme une personne.
#[cfg(test)]
fn unreached(app: &mut App, cv: &mut Canvas, view: ui::View) -> Vec<String> {
    use crate::app::Nav;
    let (focus, hits, scroll, list_scroll) = (app.focus, app.hits.clone(), app.scroll, app.shortcuts_scroll);
    // Une flèche peut aussi changer d'ordinateur ou de valeur : tout est remis avant la suivante.
    let before = (app.store.clone(), app.section, app.ps.account_menu);
    // Le même écran en tout petit : seule la place des éléments compte, et le dessin coûte bien moins.
    let (pw, ph, k) = (cv.pix.width(), cv.pix.height(), cv.k);
    cv.resize((cv.w * 0.1).ceil() as u32, (cv.h * 0.1).ceil() as u32, 0.1);
    let mut seen = vec![focus];
    let mut next = 0;
    while next < seen.len() && !hits.is_empty() {
        app.focus = seen[next];
        // Les menus ne bougent pas avec le focus ; l'accueil et les réglages, si.
        if app.screen != Screen::Session {
            app.hits = ui::draw_view(app, cv, view);
        }
        let at = app.scroll;
        for n in [Nav::Up, Nav::Down, Nav::Left, Nav::Right] {
            (app.focus, app.scroll) = (seen[next], at);
            app.nav(n);
            (app.store, app.section, app.ps.account_menu) = before.clone();
            if !seen.contains(&app.focus) {
                seen.push(app.focus);
            }
        }
        next += 1;
    }
    (app.focus, app.scroll, app.shortcuts_scroll) = (focus, scroll, list_scroll);
    cv.resize(pw, ph, k);
    app.hits = ui::draw_view(app, cv, view);
    hits.iter().filter(|(t, _)| !seen.contains(t)).map(|(t, _)| format!("{t:?} n'est pas atteint aux flèches")).collect()
}

/// Une capture d'une fenêtre d'une session à plusieurs écrans (voir `ui::View`).
fn shot_view(app: &mut App, cv: &mut Canvas, video: Option<&Pixmap>, dir: &Path, name: &str, view: ui::View) {
    let hits = ui::draw_view(app, cv, view);
    app.hits = hits;
    let hits = ui::draw_view(app, cv, view);
    app.hits = hits;
    #[cfg(test)]
    releve(app, cv, name, view);
    // Sans dossier, seules les mesures comptent.
    if dir.as_os_str().is_empty() {
        return;
    }
    let out = match video {
        Some(v) => {
            let (pw, ph) = (cv.pix.width(), cv.pix.height());
            let mut base = Pixmap::new(pw, ph).unwrap();
            let s = (pw as f32 / v.width() as f32).max(ph as f32 / v.height() as f32);
            base.draw_pixmap(0, 0, v.as_ref(), &tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() }, tiny_skia::Transform::from_scale(s, s), None);
            base.draw_pixmap(0, 0, cv.pix.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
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

/// Plusieurs écrans (docs/multi-ecrans.md) : la ligne de l'accueil, la ligne « Écrans » des
/// réglages (Auto, Tous les écrans, inactive), le nombre d'écrans des statistiques, et chaque
/// fenêtre de la session : la connexion sur l'écran principal, le fond des autres, un écran
/// que l'ordinateur n'a pas pu créer, le trait du haut, la barre sans « Plein écran ».
fn multi_shots(app: &mut App, cv: &mut Canvas, video: &Pixmap, dir: &Path, prefix: &str) {
    let name = |n: &str| format!("{prefix}-{n}");
    app.set_session(None);
    app.store.selected = Some("a".into());
    // L'accueil : trois écrans, à la taille de ceux de l'appareil.
    app.screens_plan = ScreensPlan { count: 3, enabled: true, shown: 0 };
    app.go(Screen::Home);
    shot(app, cv, None, dir, &name("15-accueil-ecrans"));
    // Les réglages : Auto, puis Tous les écrans, puis inactive (définition sur mesure).
    app.open_host_section(Section::Picture, Screen::Home);
    shot(app, cv, None, dir, &name("15b-reglages-ecrans-auto"));
    if let Some(h) = app.store.host_mut("a") {
        h.settings.displays = "all".into();
    }
    app.screens_plan = ScreensPlan { count: 3, enabled: true, shown: 2 };
    app.open_host_section(Section::Picture, Screen::Home);
    shot(app, cv, None, dir, &name("15c-reglages-ecrans-tous"));
    if let Some(h) = app.store.host_mut("a") {
        h.settings.resolution = 1080;
    }
    app.screens_plan = ScreensPlan { count: 1, enabled: false, shown: 1 };
    app.open_host_section(Section::Picture, Screen::Home);
    shot(app, cv, None, dir, &name("15d-reglages-ecrans-inactif"));
    // Inactive faute d'écran virtuel (réglage coupé, Station sans pilote) : la ligne grisée sur « Cet écran », sans aide.
    if let Some(h) = app.store.host_mut("a") {
        h.settings.resolution = 0;
    }
    app.open_host_section(Section::Picture, Screen::Home);
    shot(app, cv, None, dir, &name("15f-reglages-ecrans-sans-ecran-virtuel"));
    if let Some(h) = app.store.host_mut("a") {
        h.settings.displays = "auto".into();
    }
    // Les statistiques : leur nombre d'abord, puis l'écran principal et le débit total.
    let last = app.store.host_mut("a").and_then(|h| h.last.take());
    if let Some(h) = app.store.host_mut("a") {
        h.last = Some(LastSession { hdr: false, median: 8.9, p95: 14.2, seconds: 2520, mode: "3840 × 2160".into(), hz: 160, codec: "HEVC".into(), mbps: 120.0, at: 0, screens: 3, route: String::new() });
    }
    app.open_host_section(Section::Statistics, Screen::Home);
    shot(app, cv, None, dir, &name("15e-reglages-statistiques-ecrans"));
    if let Some(h) = app.store.host_mut("a") {
        h.last = last;
    }
    app.screens_plan = ScreensPlan::default();

    // La session à trois écrans : la connexion sur l'écran principal, le fond sur les autres.
    let mut s = session(app);
    s.menu = false;
    s.relative = false;
    s.screens = 3;
    s.expected_screens = 3;
    s.phase = Phase::Connecting;
    s.opened_at = None;
    app.set_session(Some(s));
    app.screen = Screen::Session;
    app.focus = Target::CancelConnect;
    let main = ui::View { session: None, main: true, bar: false, missing: false, has_frame: false };
    let other = ui::View { session: None, main: false, bar: false, missing: false, has_frame: false };
    shot_view(app, cv, None, dir, &name("16-connexion-ecrans-principal"), main);
    shot_view(app, cv, None, dir, &name("16b-connexion-ecrans-autre"), other);
    shot_view(app, cv, None, dir, &name("16c-ecran-non-cree"), ui::View { missing: true, ..other });
    // Écran suivant : l'image, le trait du haut seul ; la barre dans la fenêtre du geste, sans « Plein écran ».
    let mut s = session(app);
    s.menu = false;
    s.relative = false;
    s.screens = 3;
    s.expected_screens = 3;
    s.opened_at = Some(Instant::now() - Duration::from_secs(30));
    app.set_session(Some(s));
    let shown = ui::View { session: None, main: false, bar: false, missing: false, has_frame: true };
    shot_view(app, cv, Some(video), dir, &name("16d-ecrans-image-trait"), shown);
    if let Some(s) = app.session_mut() {
        s.bar = true;
    }
    app.pointer = Some((700.0, 20.0));
    shot_view(app, cv, Some(video), dir, &name("16e-ecrans-barre"), ui::View { bar: true, ..shown });
    app.pointer = None;
    app.set_session(None);
    app.screen = Screen::Home;
}

/// « Bouton flottant » (docs/link-ui.md, « Clic ») : la colonne qu'il ouvre, à droite du bouton en haut à gauche ; à
/// gauche du bouton placé à droite, avec le menu de la souris à côté de sa ligne ; « Partager » et ses pastilles.
fn floating_shots(app: &mut App, cv: &mut Canvas, video: &Pixmap, dir: &Path, prefix: &str) {
    let name = |n: &str| format!("{prefix}-{n}");
    app.store.selected = Some("a".into());
    let (w, h) = (cv.w, cv.h);
    for (at, menu, shot_name) in [([16.0 / w, 16.0 / h], None, "17m-bouton-flottant-colonne"), ([0.8, 0.55], Some(BarMenu::Mouse), "17n-colonne-gauche-menu")] {
        if let Some(host) = app.store.hosts.iter_mut().find(|x| x.id == "a") {
            host.settings.menu = "button".into();
            host.settings.menu_button = Some(at);
        }
        let mut s = session(app);
        s.menu = false;
        s.relative = false;
        s.share = Some(shared_view());
        s.opened_at = Some(Instant::now() - Duration::from_secs(30));
        app.set_session(Some(s));
        app.screen = Screen::Session;
        let b = app.floating_button_rect(app.session().unwrap(), w, h);
        if let Some(s) = app.session_mut() {
            s.bar = true;
            s.bar_anchor = Some(b);
            s.bar_menu = menu;
        }
        app.pointer = None;
        shot(app, cv, Some(video), dir, &name(shot_name));
    }
    if let Some(host) = app.store.hosts.iter_mut().find(|x| x.id == "a") {
        host.settings.menu = "bar".into();
        host.settings.menu_button = None;
    }
    app.set_session(None);
    app.screen = Screen::Home;
}

/// Plusieurs ordinateurs (docs/plusieurs-ordinateurs.md) : le menu « Ordinateurs » de la barre (autres
/// ordinateurs, point et état, « Se connecter » ou « Réveiller », puis « Afficher » et le raccourci avec deux
/// sessions, la limite de quatre), le haut-parleur « Garder le son » allumé et son nom au survol, la
/// fenêtre d'une session de plus avec sa connexion et son « Plein écran ».
fn computers_shots(app: &mut App, cv: &mut Canvas, video: &Pixmap, dir: &Path, prefix: &str) {
    let name = |n: &str| format!("{prefix}-{n}");
    app.store.selected = Some("a".into());
    // Une session sur « Tour du salon » : le menu montre les deux autres, l'un hors ligne (réveil possible), l'autre en ligne.
    let mut s = session(app);
    s.menu = false;
    s.relative = false;
    s.bar = true;
    s.bar_menu = Some(BarMenu::Computers);
    app.set_session(Some(s));
    app.screen = Screen::Session;
    app.pointer = Some((700.0, 20.0));
    shot(app, cv, Some(video), dir, &name("17-barre-ordinateurs"));
    // Deux sessions : « Mini du bureau » est ouverte, devant ; le menu la coche avec « Afficher », et dit le raccourci.
    let mut second = SessionUi::new(2, "c", "Mini du bureau", Profile::Bureau, false, false, 1);
    second.phase = Phase::Streaming;
    second.opened_at = Some(Instant::now() - Duration::from_secs(30));
    second.bar = true;
    second.bar_menu = Some(BarMenu::Computers);
    app.open_session(second);
    shot(app, cv, Some(video), dir, &name("17b-ordinateurs-deux-sessions"));
    // « Garder le son » allumé sur cette session, et son nom au survol du haut-parleur.
    if let Some(s) = app.session_mut() {
        s.bar_menu = None;
        s.keep_sound = true;
    }
    let hits = ui::draw(app, cv);
    if let Some((_, r)) = hits.iter().find(|(t, _)| *t == Target::BarSound) {
        app.pointer = Some((r.x + r.w / 2.0, r.y + r.h / 2.0));
    }
    shot(app, cv, Some(video), dir, &name("17c-barre-garder-le-son"));
    // Quatre ordinateurs : « Se connecter » est inactif, avec la raison.
    for (id, host, label) in [(3, "d", "Atelier"), (4, "e", "Salon du haut")] {
        if app.store.host(host).is_none() {
            app.store.hosts.push(crate::model::Host { id: host.into(), name: label.into(), ..app.store.hosts[2].clone() });
            app.live.insert(host.into(), HostLive { online: Online::Online, ..Default::default() });
        }
        let mut s = SessionUi::new(id, host, label, Profile::Jeu, false, false, 1);
        s.phase = Phase::Streaming;
        s.opened_at = Some(Instant::now() - Duration::from_secs(30));
        app.open_session(s);
    }
    app.store.hosts.push(crate::model::Host { id: "f".into(), name: "Bureau de Léa".into(), ..app.store.hosts[2].clone() });
    app.live.insert("f".into(), HostLive { online: Online::Online, ..Default::default() });
    if let Some(s) = app.session_mut() {
        s.bar = true;
        s.bar_menu = Some(BarMenu::Computers);
    }
    app.pointer = Some((700.0, 20.0));
    shot(app, cv, Some(video), dir, &name("17e-ordinateurs-quatre-au-plus"));
    // La fenêtre d'une session de plus : sa connexion s'affiche dans sa fenêtre, pendant que l'autre garde son image.
    app.pointer = None;
    app.set_session(None);
    let mut first = session(app);
    first.menu = false;
    first.relative = false;
    app.open_session(first);
    let mut next = SessionUi::new(2, "c", "Mini du bureau", Profile::Bureau, false, false, 1);
    next.phase = Phase::Connecting;
    app.open_session(next);
    app.focus = Target::CancelConnect;
    shot_view(app, cv, None, dir, &name("17d-fenetre-suivante"), ui::View { session: Some(2), ..ui::View::SINGLE });
    // Une fois à l'image, sa barre propose « Plein écran » (elle n'a qu'un écran).
    if let Some(s) = app.session_mut() {
        s.phase = Phase::Streaming;
        s.opened_at = Some(Instant::now() - Duration::from_secs(30));
        s.bar = true;
    }
    app.pointer = Some((700.0, 20.0));
    shot_view(app, cv, Some(video), dir, &name("17f-fenetre-suivante-barre"), ui::View { session: Some(2), ..ui::View::SINGLE });
    // La plus petite fenêtre d'un autre ordinateur (480 × 270) : la barre et le menu Profil restent dedans (LINAPP-19).
    let (ow, oh) = (cv.pix.width(), cv.pix.height());
    cv.resize(480, 270, 1.0);
    app.pointer = Some((300.0, 20.0));
    shot_view(app, cv, Some(video), dir, &name("17g-fenetre-etroite-barre"), ui::View { session: Some(2), ..ui::View::SINGLE });
    if let Some(s) = app.session_mut() {
        s.bar_menu = Some(BarMenu::Profile);
    }
    shot_view(app, cv, Some(video), dir, &name("17h-fenetre-etroite-profil"), ui::View { session: Some(2), ..ui::View::SINGLE });
    // Le menu « Plus » de la barre étroite (LINAPP-19) : les commandes qui n'y tiennent plus.
    if let Some(s) = app.session_mut() {
        s.bar_menu = Some(BarMenu::More);
    }
    shot_view(app, cv, Some(video), dir, &name("17i-fenetre-etroite-plus"), ui::View { session: Some(2), ..ui::View::SINGLE });
    cv.resize(ow, oh, 1.0);
    // Le menu de la souris (LINAPP-53) : « Auto », « Souris du bureau », « Souris des jeux ».
    if let Some(s) = app.session_mut() {
        s.bar_menu = Some(BarMenu::Mouse);
    }
    shot_view(app, cv, Some(video), dir, &name("17j-barre-souris"), ui::View { session: Some(2), ..ui::View::SINGLE });
    // La ligne « Stylet » sous les choix de la souris (un stylet a servi, l'ordinateur le reçoit).
    if let Some(s) = app.session_mut() {
        s.pen_shown = true;
    }
    shot_view(app, cv, Some(video), dir, &name("17k-barre-souris-stylet"), ui::View { session: Some(2), ..ui::View::SINGLE });
    if let Some(s) = app.session_mut() {
        s.bar_menu = None;
        s.pen_shown = false;
    }
    app.pointer = None;
    app.set_session(None);
    app.screen = Screen::Home;
}

/// Une session d'hôte avec un partage ouvert : le code, le lien, quatre invités, un par combinaison de droits
/// (spectateur, manettes, clavier et souris, les deux).
fn shared_view() -> ShareView {
    let now = crate::model::now_secs() as i64;
    ShareView {
        code: "482917".into(),
        link: "kybernow://join?host=192.168.1.42&port=24811&fp=sha256:7c:3a:91:e0:4b:2d:a8:1f&code=482917".into(),
        web: "https://192.168.1.42:24811/link/?join=482917".into(),
        relay: None,
        relay_since: None,
        guests: vec![
            ShareGuest { id: "g1".into(), name: "Léa".into(), role: ShareRole::Spectator, app: "ios".into(), since: Some(now - 4 * 60), quality: None, ..Default::default() },
            ShareGuest { id: "g2".into(), name: "Tom".into(), role: ShareRole::Player, app: "webos".into(), since: Some(now - 35 * 60), quality: Some("1080p · 60 Hz".into()), ..Default::default() },
            ShareGuest { id: "g3".into(), name: "Hugo".into(), role: ShareRole::Kbm, app: "mac".into(), since: Some(now - 12 * 60), quality: None, ..Default::default() },
            ShareGuest { id: "g4".into(), name: "Camille".into(), role: ShareRole::PlayerKbm, app: "windows".into(), since: Some(now - 3700), quality: Some("720p · 30 Hz".into()), ..Default::default() },
        ],
        guests_speak: Some(false),
    }
}

/// Une session d'invité à l'image, sur « Atelier ».
fn guest_session(role: ShareRole) -> SessionUi {
    let mut s = SessionUi::guest(1, "share:g1", "Atelier", role);
    s.phase = Phase::Streaming;
    s.stats = Some(Stats { latency_ms: Some(8.1), fps: 60.0, mbps: 24.0, lost: 0, mode: "1920 × 1080".into(), decoder: "VA-API HEVC".into(), audio: Some((10.0, 4.0)), history: vec![8.0, 8.4, 7.9, 9.1, 8.2, 8.0, 8.8, 8.1], ..Default::default() });
    s.started = Instant::now() - Duration::from_millis(2100);
    s.opened_at = Some(Instant::now() - Duration::from_secs(30));
    // « Auto » demandé, 1080p à 60 Hz reçu : la puce de la barre et la tuile du menu montrent la qualité reçue.
    if let Some(g) = s.guest.as_mut() {
        g.image = Some("1080p · 60 Hz".into());
    }
    s
}

/// KyberNow Share (docs/kybernow-share.md) : « Rejoindre un partage » (code, prénom, recherche, refus), le panneau
/// de l'hôte (ouverture, partage ouvert, « Partager » inactif), et la session d'invité (connexion, barre réduite,
/// rôles, fin).
fn share_shots(app: &mut App, cv: &mut Canvas, video: &Pixmap, dir: &Path, prefix: &str) {
    let name = |n: &str| format!("{prefix}-{n}");
    let console = app.layout.console();
    app.set_session(None);
    app.pointer = None;
    app.store.selected = Some("a".into());

    // Rejoindre : le code à taper, le prénom proposé ; le code en cours ; la recherche ; ce que le cœur a répondu ; le prénom.
    app.join = JoinState { name: "Atelier de Léa".into(), ..JoinState::new() };
    app.go(Screen::Join);
    shot(app, cv, None, dir, &name("20-rejoindre"));
    // « Qualité de l'image » : un autre choix, le focus dessus.
    app.join.quality = ShareQuality::P720_30;
    app.focus = Target::JoinQuality(ShareQuality::P720_30);
    shot(app, cv, None, dir, &name("20f-rejoindre-qualite"));
    app.join.quality = ShareQuality::Auto;
    app.focus = if console { Target::Key('1') } else { Target::JoinCode };
    app.join.code = "4829".into();
    shot(app, cv, None, dir, &name("20b-rejoindre-code"));
    app.join.code = "482917".into();
    app.join.busy = true;
    shot(app, cv, None, dir, &name("20c-rejoindre-recherche"));
    app.join.busy = false;
    app.join.message = Some(crate::i18n::tr("Aucun partage avec ce code sur le réseau.", "No share with this code on your network.").into());
    shot(app, cv, None, dir, &name("20d-rejoindre-refus"));
    app.join.message = None;
    app.join.field = JoinField::Name;
    app.go(Screen::Join);
    shot(app, cv, None, dir, &name("20e-rejoindre-prenom"));
    app.join = JoinState::new();

    // L'hôte : la barre avec « Partager » et la pastille, le panneau, l'attente, « Partager » inactif.
    let mut s = session(app);
    s.menu = false;
    s.relative = false;
    s.share = Some(shared_view());
    s.opened_at = Some(Instant::now() - Duration::from_secs(30));
    if !console {
        s.bar = true;
        app.set_session(Some(s));
        app.screen = Screen::Session;
        app.pointer = Some((700.0, 20.0));
        shot(app, cv, Some(video), dir, &name("21-partage-barre"));
        if let Some(s) = app.session_mut() {
            s.bar_menu = Some(BarMenu::Share);
            s.share_copied = Some((Instant::now(), true));
        }
        shot(app, cv, Some(video), dir, &name("21b-partage-panneau"));
        if let Some(s) = app.session_mut() {
            s.share_copied = Some((Instant::now(), false));
            s.share = Some(ShareView { guests: Vec::new(), ..shared_view() });
        }
        shot(app, cv, Some(video), dir, &name("21c-partage-panneau-vide"));
        if let Some(s) = app.session_mut() {
            s.share = None;
            s.share_busy = true;
        }
        shot(app, cv, Some(video), dir, &name("21d-partage-ouverture"));
        // Refusé par Admin.
        if let Some(s) = app.session_mut() {
            s.share_busy = false;
            s.share_error = Some(crate::i18n::tr("Une connexion est en cours sur cet ordinateur : partagez un écran une fois qu'elle est finie.", "A connection is in progress on this computer: share a screen once it has ended.").into());
        }
        shot(app, cv, Some(video), dir, &name("21e-partage-refuse"));
        // Station trop ancienne : le bouton est éteint, son nom dit pourquoi.
        if let Some(s) = app.session_mut() {
            s.bar_menu = None;
            s.share_error = None;
            s.share = None;
        }
        app.live.insert("a".into(), HostLive { share: Some(ShareAvail::Unsupported), ..app.live.get("a").cloned().unwrap_or_default() });
        let hits = ui::draw(app, cv);
        if let Some((_, r)) = hits.iter().find(|(t, _)| *t == Target::BarShare) {
            app.pointer = Some((r.x + r.w / 2.0, r.y + r.h / 2.0));
        }
        shot(app, cv, Some(video), dir, &name("21f-partage-inactif"));
        app.live.insert("a".into(), HostLive { share: Some(ShareAvail::Available), ..app.live.get("a").cloned().unwrap_or_default() });
    } else {
        s.share_panel = true;
        app.set_session(Some(s));
        app.screen = Screen::Session;
        app.focus = Target::ShareNewCode;
        shot(app, cv, Some(video), dir, &name("21-partage-panneau"));
        if let Some(s) = app.session_mut() {
            s.share = Some(ShareView { guests: Vec::new(), ..shared_view() });
        }
        shot(app, cv, Some(video), dir, &name("21c-partage-panneau-vide"));
        // Le menu, avec la tuile « Partager » et le partage ouvert.
        let mut s = session(app);
        s.share = Some(shared_view());
        app.set_session(Some(s));
        app.screen = Screen::Session;
        app.focus = Target::Menu(MenuItem::Share);
        shot(app, cv, Some(video), dir, &name("21g-partage-menu"));
        // Partage ouvert, personne encore : la tuile dit le code.
        let mut s = session(app);
        s.share = Some(ShareView { guests: Vec::new(), ..shared_view() });
        app.set_session(Some(s));
        shot(app, cv, Some(video), dir, &name("21h-partage-menu-code"));
        // Station trop ancienne : la tuile est estompée mais se choisit ; le panneau qu'elle ouvre dit pourquoi.
        app.live.insert("a".into(), HostLive { share: Some(ShareAvail::Unsupported), ..app.live.get("a").cloned().unwrap_or_default() });
        app.set_session(Some(session(app)));
        shot(app, cv, Some(video), dir, &name("21i-partage-inactif"));
        let mut s = session(app);
        s.menu = false;
        s.share_panel = true;
        app.set_session(Some(s));
        shot(app, cv, Some(video), dir, &name("21j-partage-raison"));
        app.live.insert("a".into(), HostLive { share: Some(ShareAvail::Available), ..app.live.get("a").cloned().unwrap_or_default() });
    }

    // L'invité : la connexion, la barre ou le menu d'un spectateur, d'un joueur, le rôle changé, la fin.
    app.pointer = None;
    let mut g = guest_session(ShareRole::Spectator);
    g.phase = Phase::Connecting;
    g.opened_at = None;
    app.set_session(Some(g));
    app.screen = Screen::Session;
    app.focus = Target::CancelConnect;
    shot(app, cv, None, dir, &name("22-invite-connexion"));
    let mut g = guest_session(ShareRole::Spectator);
    if console {
        g.menu = true;
    } else {
        g.bar = true;
        app.pointer = Some((700.0, 20.0));
    }
    app.set_session(Some(g));
    app.screen = Screen::Session;
    app.focus = Target::Menu(MenuItem::Resume);
    shot(app, cv, Some(video), dir, &name("22b-invite-spectateur"));
    // « Qualité de l'image » : au bureau le menu de la puce de la barre, à la manette la tuile du menu puis ses quatre
    // choix ; puis l'avis de la Station (image allégée).
    let mut g = guest_session(ShareRole::Spectator);
    if console {
        g.menu = false;
        g.share_panel = true;
        app.focus = Target::QualityPick(ShareQuality::Auto);
    } else {
        g.bar = true;
        g.bar_menu = Some(BarMenu::Quality);
        app.pointer = None;
    }
    app.set_session(Some(g));
    shot(app, cv, Some(video), dir, &name("22f-invite-qualite"));
    let mut g = guest_session(ShareRole::Spectator);
    if let Some(u) = g.guest.as_mut() {
        u.quality = ShareQuality::P720_30;
        u.image = Some("720p · 30 Hz".into());
    }
    g.notice = Some((crate::i18n::tr("Image allégée pour suivre.", "Picture lightened to keep up.").to_string(), Instant::now()));
    if console {
        g.menu = true;
    } else {
        g.bar = true;
    }
    app.set_session(Some(g));
    app.focus = Target::Menu(MenuItem::Quality);
    shot(app, cv, Some(video), dir, &name("22g-invite-image-allegee"));
    // Chaque droit donné par l'hôte, avec son avis : les manettes, le clavier et la souris, puis les deux.
    for (role, from, n) in [
        (ShareRole::Player, ShareRole::Spectator, "22c-invite-joueur"),
        (ShareRole::Kbm, ShareRole::Spectator, "22d-invite-clavier-souris"),
        (ShareRole::PlayerKbm, ShareRole::Player, "22d-invite-joueur-clavier"),
    ] {
        let mut g = guest_session(role);
        if console {
            g.menu = true;
        } else {
            g.bar = true;
        }
        g.notice = role.notice(Some(from)).map(|t| (t.to_string(), Instant::now()));
        app.set_session(Some(g));
        shot(app, cv, Some(video), dir, &name(n));
    }
    app.pointer = None;
    let mut g = guest_session(ShareRole::Player);
    g.phase = Phase::Ended { error: Some(crate::i18n::tr("Léa a arrêté le partage.", "Léa stopped sharing.").into()) };
    app.set_session(Some(g));
    app.focus = Target::Back;
    shot(app, cv, None, dir, &name("22e-invite-fin"));
    app.set_session(None);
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
    v.link = "kybernow://join?host=192.168.1.42&port=24811&fp=sha256:7c:3a:91:e0:4b:2d:a8:1f&code=482917&relay=share.kybernow.app&sid=ocean7xk3qdhvm2wpa5fzt4ylb".into();
    v.web = "https://share.kybernow.app/j/482917".into();
    v.relay = relay;
    v
}

/// Une session d'hôte par le relais (chemin, aller-retour mesuré).
fn relayed(kind: PathKind) -> RouteUi {
    RouteUi { kind, rtt_client: Some(18.0), rtt_station: Some(2.5) }
}

/// Le relais (docs/relais.md, textes de docs/link-ui.md, « Hors de chez vous » et « Partage ») : l'ordinateur joignable
/// seulement par le relais sur l'accueil, « Rejoindre » avec l'attente de l'accord de l'hôte et ce qu'il répond, le
/// panneau de l'hôte avec ses demandes, la session d'invité et d'hôte par le relais.
fn relay_shots(app: &mut App, cv: &mut Canvas, video: &Pixmap, dir: &Path, prefix: &str) {
    let name = |n: &str| format!("{prefix}-{n}");
    let console = app.layout.console();
    app.set_session(None);
    app.pointer = None;
    app.store.selected = Some("a".into());

    // L'accueil : « Hors de chez vous » à la place de « En ligne », le bouton reste « Se connecter ».
    app.live.insert("a".into(), HostLive { online: Online::Away, ..app.live.get("a").cloned().unwrap_or_default() });
    app.go(Screen::Home);
    shot(app, cv, None, dir, &name("01f-accueil-hors-de-chez-vous"));
    app.live.insert("a".into(), HostLive { online: Online::Online, ..app.live.get("a").cloned().unwrap_or_default() });

    // Rejoindre par le relais : l'attente de l'accord de l'hôte (« Annuler »), puis ce que l'hôte répond.
    app.join = JoinState { name: "Atelier de Léa".into(), code: "482917".into(), busy: true, waiting: true, ..JoinState::new() };
    app.go(Screen::Join);
    app.focus = Target::JoinCancel;
    shot(app, cv, None, dir, &name("20g-rejoindre-attente"));
    app.join.busy = false;
    app.join.waiting = false;
    app.focus = if console { Target::Key('1') } else { Target::JoinCode };
    for (n, fr, en) in [("20h-rejoindre-refuse", "L'hôte a refusé.", "The host declined."), ("20i-rejoindre-sans-reponse", "L'hôte n'a pas répondu.", "The host did not answer."), ("20j-rejoindre-relais-muet", "Le relais ne répond pas.", "The relay is not answering.")] {
        app.join.message = Some(crate::i18n::tr(fr, en).into());
        shot(app, cv, None, dir, &name(n));
    }
    app.join = JoinState::new();

    // Le panneau de l'hôte : le relais joint (lien et QR code du relais, aide, « hors de chez vous », demandes), puis injoignable.
    let mut s = session(app);
    s.menu = false;
    s.relative = false;
    s.share = Some(relay_view(Some(ShareRelay::Joined)));
    if console {
        s.share_panel = true;
    } else {
        s.bar = true;
        s.bar_menu = Some(BarMenu::Share);
        app.pointer = Some((700.0, 20.0));
    }
    app.set_session(Some(s));
    app.screen = Screen::Session;
    app.focus = Target::ShareAccept(2);
    shot(app, cv, Some(video), dir, &name("21k-partage-relais"));
    if let Some(s) = app.session_mut() {
        s.share = Some(ShareView { guests: relay_view(None).guests.into_iter().take(2).collect(), ..relay_view(Some(ShareRelay::Unreachable)) });
    }
    app.focus = Target::ShareNewCode;
    shot(app, cv, Some(video), dir, &name("21l-partage-relais-injoignable"));
    // Le lien du relais en préparation : le lien du réseau encore, « Copier le lien » inactif, le QR code attend.
    if let Some(s) = app.session_mut() {
        let lan = shared_view();
        s.share = Some(ShareView { link: lan.link, web: lan.web, relay_since: Some(Instant::now()), ..relay_view(Some(ShareRelay::Connecting)) });
        if let Some(v) = s.share.as_mut() {
            v.guests.truncate(1);
        }
    }
    shot(app, cv, Some(video), dir, &name("21o-partage-relais-preparation"));
    // Les quatre places prises : « Accepter » est inactif (« Quatre invités au plus. »), « Refuser » reste, le focus y commence.
    let mut complet = relay_view(Some(ShareRelay::Joined));
    complet.guests.truncate(1);
    complet.guests.extend((0..3).map(|i| ShareGuest { id: format!("f{i}"), name: ["Zoé", "Luc", "Nina"][i].into(), app: "mac".into(), ..Default::default() }));
    complet.guests.push(ShareGuest { id: "g5".into(), name: "Eva".into(), app: "ios".into(), pending: true, via_relay: true, ..Default::default() });
    app.focus = Target::ShareRefuse(complet.guests.len() - 1);
    if let Some(s) = app.session_mut() {
        s.share = Some(complet);
    }
    shot(app, cv, Some(video), dir, &name("21n-partage-relais-complet"));
    // La barre fermée sur le panneau : les deux pastilles, invités et demandes.
    if !console {
        if let Some(s) = app.session_mut() {
            s.bar_menu = None;
            s.share = Some(relay_view(Some(ShareRelay::Joined)));
        }
        shot(app, cv, Some(video), dir, &name("21m-partage-relais-barre"));
    }

    // Une session par le relais : la puce (bureau) ou la tuile (menu), les statistiques avec leur ligne « Chemin », le repli TCP.
    app.pointer = None;
    for (kind, n) in [(PathKind::Relay, "23-session-relais"), (PathKind::RelayTcp, "23b-session-relais-tcp")] {
        let mut s = session(app);
        s.route = Some(relayed(kind));
        s.show_stats = true;
        if console {
            s.menu = true;
        } else {
            s.menu = false;
            s.bar = true;
            app.pointer = Some((700.0, 20.0));
        }
        app.set_session(Some(s));
        app.screen = Screen::Session;
        app.focus = Target::Menu(MenuItem::Resume);
        shot(app, cv, Some(video), dir, &name(n));
    }
    // Un invité venu par le relais.
    let mut g = guest_session(ShareRole::Spectator);
    g.route = Some(relayed(PathKind::Relay));
    if console {
        g.menu = true;
    } else {
        g.bar = true;
    }
    app.set_session(Some(g));
    shot(app, cv, Some(video), dir, &name("23c-invite-relais"));
    app.pointer = None;
    app.set_session(None);
    app.screen = Screen::Home;
}

/// L'ordinateur de Matthieu, emprunté avec un compte d'ami (prêt de l'ordinateur).
fn borrowed() -> Borrowed {
    Borrowed { hdr_off: false, mic: false, pen_mouse: false, id: "lend:m".into(), host: "Matthieu".into(), computer: "PC-SALON".into(), address: "192.168.1.42".into(), port: 24811, fingerprint: Some("sha256:3e:91:0a:7c:55:d2:18:b4".into()), relay: None, sid: None, login: "lea".into(), password: "secret".into(), remember: true }
}

/// Un emprunt à l'image : l'ordinateur de Matthieu, jusqu'à dans 1 h 20.
fn borrow_session(source: BorrowSource) -> SessionUi {
    let until = crate::model::now_secs() + 80 * 60 + 30;
    let mut s = SessionUi::borrower(1, "lend:m", BorrowSessionUi::new("Matthieu", "PC-SALON", Some(until), source));
    s.phase = Phase::Streaming;
    s.stats = Some(Stats { latency_ms: Some(9.2), fps: 60.0, mbps: 28.0, lost: 0, mode: "1920 × 1080".into(), decoder: "VA-API HEVC".into(), audio: Some((9.0, 4.0)), history: vec![9.0, 9.4, 8.9, 10.1, 9.2, 9.0, 9.8, 9.1], ..Default::default() });
    s.started = Instant::now() - Duration::from_millis(2100);
    s.opened_at = Some(Instant::now() - Duration::from_secs(30));
    s
}

/// La vue du prêt chez l'hôte : un code de séance (2 heures, son compte Steam), et une demande s'il en faut une.
fn lend_view(code: bool, request: bool) -> LendHostView {
    LendHostView {
        enabled: true,
        code: code.then(|| LendCodeUi { code: "731402".into(), link: "kybernow://join?host=192.168.1.42&port=24811&fp=sha256:7c:3a:91:e0:4b:2d:a8:1f&code=731402".into(), web: "https://192.168.1.42:24811/link/?join=731402".into(), duration: Some(7200), steam: LendSteam::Friend, relay: None, relay_since: None }),
        requests: if request { vec![LendRequestUi { id: "r1".into(), name: "Léa".into(), app: "ios".into(), via_relay: true, ..Default::default() }] } else { Vec::new() },
        ..Default::default()
    }
}

/// Le prêt de l'ordinateur (docs/pret.md ; textes : docs/link-ui.md, « Prêt de l'ordinateur ») : chez l'ami, la carte
/// « Ordinateur de {hôte} » (libre, occupé avec un créneau), l'attente de l'accord, un refus, « Avec un compte d'ami »,
/// un code de prêt dans « Rejoindre », la session d'emprunt (connexion, barre ou menu, préavis, « Rendre
/// l'ordinateur », fins) ; chez l'hôte, le panneau « Prêter l'ordinateur… » (sans code, avec un code, une demande,
/// Station trop ancienne), et l'accueil de l'ordinateur prêté.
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
            pill: tr("Enregistrement · {time}", "Recording · {time}").into(),
            record_tooltip: tr("Enregistrer la session sur l'ordinateur (Ctrl+Alt+Maj+R)", "Record the session on the computer (Ctrl+Alt+Shift+R)").into(),
            stop_tooltip: tr("Arrêter l'enregistrement (Ctrl+Alt+Maj+R)", "Stop recording (Ctrl+Alt+Shift+R)").into(),
            stop: tr("Arrêter l'enregistrement", "Stop recording").into(),
            on_computer: tr("Sur l'ordinateur", "On the computer").into(),
            guest_pill: tr("Enregistrement", "Recording").into(),
            guest_tooltip: tr("Atelier enregistre la session.", "Atelier is recording the session.").into(),
            disabled: tr("L'enregistrement est coupé sur cet ordinateur (Admin › Enregistrements).", "Recording is turned off on this computer (Admin › Recordings).").into(),
        },
    }
}

/// L'enregistrement de la session (docs/link-ui.md, « Enregistrement de la session ») : au bureau, « Enregistrer »
/// dans la barre (son infobulle), la pastille rouge pendant, coupé dans Admin, la barre d'un invité ; à la manette,
/// la tuile, pendant, et celle d'un invité.
fn recording_shots(app: &mut App, cv: &mut Canvas, video: &Pixmap, dir: &Path, prefix: &str) {
    let name = |n: &str| format!("{prefix}-{n}");
    let console = app.layout.console();
    app.pointer = None;
    let host = |app: &App, rec: crate::app::RecordingUi| {
        let mut s = session(app);
        s.menu = console;
        s.bar = !console;
        s.relative = false;
        s.recording = Some(rec);
        s
    };
    let point_at = |app: &mut App, cv: &mut Canvas, t: Target| {
        app.pointer = None;
        let hits = ui::draw(app, cv);
        if let Some((_, r)) = hits.iter().find(|(h, _)| *h == t) {
            app.pointer = Some((r.x + r.w / 2.0, r.y + r.h / 2.0));
        }
    };
    let s = host(app, recording_sample(true, false, false, 0));
    app.set_session(Some(s));
    app.screen = Screen::Session;
    if console {
        app.focus = Target::Menu(MenuItem::Record);
    } else {
        point_at(app, cv, Target::BarRecord);
    }
    shot(app, cv, Some(video), dir, &name("27-enregistrer"));
    let s = host(app, recording_sample(true, true, false, 134));
    app.set_session(Some(s));
    if !console {
        point_at(app, cv, Target::BarRecord);
    }
    shot(app, cv, Some(video), dir, &name("27b-enregistrement"));
    let s = host(app, recording_sample(false, false, false, 0));
    app.set_session(Some(s));
    if !console {
        point_at(app, cv, Target::BarRecord);
    }
    shot(app, cv, Some(video), dir, &name("27c-enregistrement-coupe"));
    // L'invité : la pastille sans action (son infobulle), la tuile inactive.
    app.pointer = None;
    let mut s = guest_session(ShareRole::Spectator);
    s.menu = console;
    s.bar = !console;
    s.recording = Some(recording_sample(true, true, true, 40));
    app.set_session(Some(s));
    app.focus = Target::Menu(MenuItem::Resume);
    if !console {
        let hits = ui::draw(app, cv);
        // La pastille de l'invité n'est pas une cible : juste avant le séparateur de « Quitter le partage ».
        if let Some((_, r)) = hits.iter().find(|(h, _)| *h == Target::BarQuit) {
            app.pointer = Some((r.x - 60.0, r.y + r.h / 2.0));
        }
    }
    shot(app, cv, Some(video), dir, &name("27d-enregistrement-invite"));
    app.pointer = None;
    app.set_session(None);
}

fn lend_shots(app: &mut App, cv: &mut Canvas, video: &Pixmap, dir: &Path, prefix: &str) {
    let name = |n: &str| format!("{prefix}-{n}");
    let console = app.layout.console();
    app.set_session(None);
    app.pointer = None;
    let now = crate::model::now_secs();
    let hour = now - now % 3600;

    // L'ami : la carte de l'ordinateur emprunté, libre pendant son créneau ; occupé, le prochain créneau ; l'attente ; un refus.
    app.store.borrowed = vec![borrowed()];
    app.store.selected = Some("lend:m".into());
    app.lend_live.insert("lend:m".into(), LendLive { state: Some(LendState::Free), slot: Some(LendSlotUi { now: true, start: hour - 3600, end: hour + 3 * 3600 }) });
    app.go(Screen::Home);
    shot(app, cv, None, dir, &name("24-pret-accueil"));
    app.lend_live.insert("lend:m".into(), LendLive { state: Some(LendState::Busy), slot: Some(LendSlotUi { now: false, start: hour + 2 * 86400, end: hour + 2 * 86400 + 4 * 3600 }) });
    shot(app, cv, None, dir, &name("24b-pret-accueil-occupe"));
    app.borrow = BorrowUi { id: "lend:m".into(), busy: true, waiting: true, ..BorrowUi::default() };
    app.focus = Target::BorrowCancel;
    shot(app, cv, None, dir, &name("24c-pret-attente"));
    app.borrow = BorrowUi { id: "lend:m".into(), message: Some(crate::i18n::tr("Matthieu a refusé.", "Matthieu declined.").into()), ..BorrowUi::default() };
    app.focus = Target::Borrow;
    shot(app, cv, None, dir, &name("24d-pret-refus"));
    app.borrow = BorrowUi::default();

    // « Ajouter un ordinateur » › « Avec un compte d'ami ».
    app.friend = FriendForm { login: "lea".into(), password: "secret".into(), ..FriendForm::default() };
    app.add.step = AddStep::Friend;
    app.go(Screen::Add);
    shot(app, cv, None, dir, &name("24e-pret-compte-ami"));
    // Un lien d'invitation avec le prénom de l'hôte : sa Station, l'identifiant rempli.
    app.add.step = AddStep::Code;
    app.go(Screen::Home);
    app.open_link(LinkUi::Invite(InviteUi { address: "192.168.1.42".into(), port: 24811, fingerprint: Some("sha256:3e:91:0a:7c".into()), login: "lea".into(), name: Some("Matthieu".into()), ..InviteUi::default() }));
    shot(app, cv, None, dir, &name("24h-pret-invitation"));
    app.add.step = AddStep::Code;
    app.friend = FriendForm::default();
    // Un lien d'invitation illisible : l'avis sur l'accueil.
    app.go(Screen::Home);
    app.open_link(LinkUi::BadInvite);
    shot(app, cv, None, dir, &name("24i-pret-lien-illisible"));
    app.toast = None;
    // Le mot de passe n'est pas retenu : « Emprunter » le redemande.
    app.store.borrowed[0].remember = false;
    app.store.borrowed[0].password.clear();
    app.lend_live.insert("lend:m".into(), LendLive { state: Some(LendState::Free), slot: None });
    app.go(Screen::Home);
    app.activate(Target::Borrow);
    shot(app, cv, None, dir, &name("24j-pret-mot-de-passe"));
    app.store.borrowed = vec![borrowed()];
    app.add.step = AddStep::Code;
    app.friend = FriendForm::default();
    // « Retirer cet ordinateur » : la confirmation.
    app.go(Screen::Home);
    app.confirm = Some(Confirm::Remove { host: "lend:m".into(), name: borrowed().title() });
    app.focus = Target::ConfirmNo;
    shot(app, cv, None, dir, &name("24k-pret-retirer"));
    app.confirm = None;

    // « Rejoindre avec un code » tombe sur un code de prêt : la préparation de l'ordinateur, puis l'attente de l'hôte.
    app.join = JoinState { name: "Léa".into(), code: "731402".into(), busy: true, lending: true, ..JoinState::new() };
    app.go(Screen::Join);
    shot(app, cv, None, dir, &name("24f-pret-code-preparation"));
    app.join.waiting = true;
    app.join.wait_host = Some("Matthieu".into());
    app.focus = Target::JoinCancel;
    shot(app, cv, None, dir, &name("24g-pret-code-attente"));
    app.join = JoinState::new();

    // Invitations : « Rejoindre avec un code » tombe sur un code d'invitation : « Ajouter {ordinateur} », le mot de
    // passe, l'appel, le refus sous le champ.
    app.join = JoinState { name: "Léa".into(), code: "123456".into(), busy: true, attempt: 1, ..JoinState::new() };
    app.screen = Screen::Join;
    app.join_invited(1, "PC du salon");
    shot(app, cv, None, dir, &name("24l-invitation"));
    app.invitation.password = "k7mq-p2xa-9fz3".into();
    app.invitation.busy = true;
    shot(app, cv, None, dir, &name("24m-invitation-ajout"));
    app.invitation.busy = false;
    app.invitation.message = Some(crate::i18n::tr("Mot de passe refusé.", "Password refused.").into());
    shot(app, cv, None, dir, &name("24n-invitation-refus"));
    app.invitation = InvitationForm::default();
    app.add.step = AddStep::Code;
    app.join = JoinState::new();

    // La session d'emprunt : la connexion (« Préparation de l'ordinateur »), la barre ou le menu, le préavis, « Rendre
    // l'ordinateur », la fin dite par le prêt, la fin sans le prêt (« Revenir »).
    let source = BorrowSource::Account { id: "lend:m".into(), attempt: 1 };
    let mut s = borrow_session(source.clone());
    s.phase = Phase::Connecting;
    s.opened_at = None;
    app.set_session(Some(s));
    app.screen = Screen::Session;
    app.focus = Target::CancelConnect;
    shot(app, cv, None, dir, &name("25-emprunt-connexion"));
    let mut s = borrow_session(source.clone());
    if console {
        s.menu = true;
    } else {
        s.bar = true;
        app.pointer = Some((700.0, 20.0));
    }
    app.set_session(Some(s));
    app.focus = Target::Menu(MenuItem::Resume);
    shot(app, cv, Some(video), dir, &name("25b-emprunt-barre"));
    let mut s = borrow_session(source.clone());
    if let Some(b) = s.borrow.as_mut() {
        b.notice = Some(now + 110);
    }
    s.notice = Some((crate::i18n::tr("Matthieu reprend l'ordinateur dans 2 min : sauvegardez votre partie.", "Matthieu is taking back the computer in 2 min: save your game.").into(), Instant::now()));
    if !console {
        s.bar = true;
    }
    app.set_session(Some(s));
    shot(app, cv, Some(video), dir, &name("25c-emprunt-preavis"));
    app.pointer = None;
    app.set_session(Some(borrow_session(source.clone())));
    app.confirm = Some(Confirm::GiveBack { session: 1, host: "Matthieu".into() });
    app.focus = Target::ConfirmNo;
    shot(app, cv, Some(video), dir, &name("25d-emprunt-rendre"));
    app.confirm = None;
    let mut s = borrow_session(source.clone());
    s.phase = Phase::Ended { error: Some(crate::i18n::tr("Matthieu a repris l'ordinateur.", "Matthieu took back the computer.").into()) };
    if let Some(b) = s.borrow.as_mut() {
        b.ended_by_lend = true;
    }
    app.set_session(Some(s));
    app.focus = Target::Back;
    shot(app, cv, None, dir, &name("25e-emprunt-fin"));
    let mut s = borrow_session(source);
    s.phase = Phase::Ended { error: Some(crate::i18n::tr("L'ordinateur prêté ne répond plus.", "The lent computer is not responding.").into()) };
    app.set_session(Some(s));
    app.focus = Target::ComeBack;
    shot(app, cv, None, dir, &name("25f-emprunt-revenir"));
    app.set_session(None);
    app.store.borrowed.clear();
    app.store.selected = Some("a".into());

    // L'hôte : le panneau « Prêter l'ordinateur… » sans code (avertissement, durée, compte Steam), avec un code, avec une
    // demande ; Station trop ancienne.
    let mut s = session(app);
    s.menu = false;
    s.relative = false;
    let open = |s: &mut SessionUi| {
        if console {
            s.lend_panel = true;
        } else {
            s.bar = true;
            s.bar_menu = Some(BarMenu::Lend);
        }
    };
    open(&mut s);
    app.set_session(Some(s));
    app.screen = Screen::Session;
    app.pointer = if console { None } else { Some((700.0, 20.0)) };
    app.focus = Target::LendCreate;
    shot(app, cv, Some(video), dir, &name("26-pret-panneau"));
    app.store.app.lend_warned = true;
    if let Some(s) = app.session_mut() {
        s.lend = Some(lend_view(true, false));
    }
    app.focus = Target::LendCancelCode;
    shot(app, cv, Some(video), dir, &name("26b-pret-code"));
    // Le relais du code : le lien du relais en préparation (le cercle d'attente à la place du QR code), puis le
    // relais pas joignable (le lien du réseau, « Pas encore joignable hors de chez vous. »).
    let relay_code = |relay: ShareRelay, since: Option<Instant>| {
        let mut v = lend_view(true, false);
        if let Some(c) = v.code.as_mut() {
            c.relay = Some(relay);
            c.relay_since = since;
        }
        v
    };
    if let Some(s) = app.session_mut() {
        s.lend = Some(relay_code(ShareRelay::Connecting, Some(Instant::now())));
    }
    shot(app, cv, Some(video), dir, &name("26b2-pret-code-relais-preparation"));
    if let Some(s) = app.session_mut() {
        s.lend = Some(relay_code(ShareRelay::Connecting, Instant::now().checked_sub(crate::app::RELAY_LINK_WAIT + Duration::from_secs(1))));
    }
    shot(app, cv, Some(video), dir, &name("26b3-pret-code-relais-muet"));
    if let Some(s) = app.session_mut() {
        s.lend = Some(lend_view(false, true));
    }
    app.focus = Target::LendAccept(0);
    shot(app, cv, Some(video), dir, &name("26c-pret-demande"));
    // La demande d'un créneau : son texte, « Accepter » seul.
    if let Some(s) = app.session_mut() {
        let mut v = lend_view(false, true);
        v.requests[0].slot = true;
        v.requests[0].via_relay = false;
        s.lend = Some(v);
    }
    shot(app, cv, Some(video), dir, &name("26c2-pret-demande-creneau"));
    app.live.insert("a".into(), HostLive { lend: Some(LendAvail::Unsupported), ..app.live.get("a").cloned().unwrap_or_default() });
    if let Some(s) = app.session_mut() {
        s.lend = None;
    }
    app.focus = Target::LendClose;
    shot(app, cv, Some(video), dir, &name("26d-pret-inactif"));
    app.live.insert("a".into(), HostLive { lend: Some(LendAvail::Impossible), ..app.live.get("a").cloned().unwrap_or_default() });
    shot(app, cv, Some(video), dir, &name("26d2-pret-impossible"));
    app.live.insert("a".into(), HostLive { lend: Some(LendAvail::Available), ..app.live.get("a").cloned().unwrap_or_default() });
    // Le menu : la tuile « Prêter l'ordinateur… » (une demande attend).
    if console {
        let mut s = session(app);
        s.lend = Some(lend_view(true, true));
        app.set_session(Some(s));
        app.focus = Target::Menu(MenuItem::Lend);
        shot(app, cv, Some(video), dir, &name("26e-pret-menu"));
    }
    app.store.app.lend_warned = false;
    app.pointer = None;
    app.set_session(None);

    // L'accueil de l'ordinateur prêté : « Prêté à Léa jusqu'à 18 h », « Reprendre l'ordinateur » ; pendant la reprise.
    let lent = |notice: Option<(LendNoticeKind, u64)>| LendHostView { enabled: true, state: LendHostState::Lent, borrower: Some(("Léa".into(), Some(now + 2 * 3600))), notice, ..Default::default() };
    app.live.insert("a".into(), HostLive { lend_view: Some(lent(None)), ..app.live.get("a").cloned().unwrap_or_default() });
    app.go(Screen::Home);
    app.focus = Target::TakeBack;
    shot(app, cv, None, dir, &name("26f-pret-accueil-prete"));
    app.live.insert("a".into(), HostLive { lend_view: Some(lent(Some((LendNoticeKind::TakenBack, now + 102)))), ..app.live.get("a").cloned().unwrap_or_default() });
    app.focus = Target::TakeBackNow;
    shot(app, cv, None, dir, &name("26g-pret-accueil-reprise"));
    app.live.insert("a".into(), HostLive { lend_view: None, ..app.live.get("a").cloned().unwrap_or_default() });
    app.screen = Screen::Home;
}

pub fn run(dir: &Path, lang: &str) {
    let _ = std::fs::create_dir_all(dir);
    let en = lang == "en";
    let video = demo_image(3);
    for (layout, prefix, (pw, ph, k)) in [(Layout::Desktop, "bureau", (2560u32, 1600u32, 2.0f32)), (Layout::Desktop, "bureau-etroit", (960, 600, 1.0)), (Layout::Handheld, "deck", (1280, 800, 1.0)), (Layout::Tv, "salon", (1920, 1080, 1.0))] {
        let mut app = demo(en, layout);
        let mut cv = Canvas::new();
        cv.resize(pw, ph, k);
        let p = |n: &str| format!("{prefix}-{n}");
        let narrow = prefix == "bureau-etroit";

        if layout.console() {
            app.launched = Instant::now() - Duration::from_millis(1000);
            app.screen = Screen::Launch;
            shot(&mut app, &mut cv, None, dir, &p("00-lancement"));
            app.launched = Instant::now() - Duration::from_millis(2100);
            shot(&mut app, &mut cv, None, dir, &p("00b-lancement-relais"));
        }
        app.go(Screen::Home);
        if layout == Layout::Desktop {
            app.pointer = Some((140.0, 330.0));
        }
        shot(&mut app, &mut cv, None, dir, &p("01-accueil"));
        app.pointer = None;
        // Hors ligne : réveiller l'ordinateur (une carte apprise d'Admin), le réveil en cours,
        // puis sans carte ni MAC : Réessayer.
        app.store.selected = Some("b".into());
        app.go(Screen::Home);
        shot(&mut app, &mut cv, None, dir, &p("01b-accueil-hors-ligne"));
        app.waking = Some(("b".into(), Instant::now()));
        // Par un autre ordinateur (textes du cœur, français dans les deux langues ici), puis il ne revient pas.
        app.wake_note = Some(("b".into(), "Demande envoyée par Mac de l'atelier. Le démarrage peut prendre une minute.".into(), "Mac de l'atelier a envoyé la demande, mais rien ne prouve que PC du grenier l'a reçue. Vérifiez qu'il est en veille, relié à la box par un câble, et que le réveil par le réseau y est activé.".into()));
        shot(&mut app, &mut cv, None, dir, &p("01d-accueil-reveil-en-cours"));
        app.waking = None;
        shot(&mut app, &mut cv, None, dir, &p("01d2-accueil-reveil-sans-reponse"));
        app.wake_note = None;
        let wake_b = app.store.host_mut("b").map(|h| std::mem::take(&mut h.wake)).unwrap_or_default();
        app.go(Screen::Home);
        shot(&mut app, &mut cv, None, dir, &p("01e-accueil-reessayer"));
        if let Some(h) = app.store.host_mut("b") {
            h.wake = wake_b;
        }
        // Les réglages s'écartent du profil : Personnalisé.
        app.store.selected = Some("c".into());
        if let Some(h) = app.store.host_mut("c") {
            h.settings.mbps = 80;
        }
        app.go(Screen::Home);
        shot(&mut app, &mut cv, None, dir, &p("01c-accueil-personnalise"));
        app.store.selected = Some("a".into());
        app.go(Screen::Home);
        app.images.clear();
        app.update = crate::app::UpdateState::Available { version: "0.5.1".into(), channel: "stable".into(), page: String::new(), file: String::new(), url: String::new(), sha256: String::new(), size: 0 };
        shot(&mut app, &mut cv, None, dir, &p("02-accueil-signature"));
        app.update = crate::app::UpdateState::Unknown;
        app.images.insert("a".into(), demo_image(1));

        let mut empty = App::new(Store::default(), layout);
        empty.found = app.found.clone();
        empty.machine = app.machine.clone();
        empty.net = app.net.clone();
        empty.go(Screen::Home);
        shot(&mut empty, &mut cv, None, dir, &p("03-accueil-vide"));

        if !narrow {
            app.add.code = "482917".into();
            app.add.step = AddStep::Code;
            app.add.asked = vec![("MINI-PC".into(), "192.168.1.57".into())];
            app.add.message = None;
            app.go(Screen::Add);
            shot(&mut app, &mut cv, None, dir, &p("04-ajout-code"));
            app.add.step = AddStep::Address;
            app.add.address = "192.168.1.20:248".into();
            app.go(Screen::Add);
            app.focus = Target::Key('1');
            shot(&mut app, &mut cv, None, dir, &p("05-ajout-adresse"));
            app.add.step = AddStep::Verify { address: "192.168.1.20".into(), port: 24811, fingerprint: "sha256:7c:3a:91:e0:4b:2d:a8:1f".into() };
            app.go(Screen::Add);
            shot(&mut app, &mut cv, None, dir, &p("06-ajout-empreinte"));
            app.add.step = AddStep::Mac;
            app.add.mac = "3C:7C:3F:12:A".into();
            app.go(Screen::Add);
            app.focus = Target::Key('B');
            shot(&mut app, &mut cv, None, dir, &p("06b-reveil-mac"));
        }

        // Les réglages de l'ordinateur, rubrique par rubrique.
        let sections: &[(Section, &str)] = &[
            (Section::Profile, "07a-reglages-profil"),
            (Section::Picture, "07b-reglages-image"),
            (Section::Sound, "07c-reglages-son"),
            (Section::Controls, "07d-reglages-commandes"),
            (Section::Network, "07e-reglages-reseau"),
            (Section::Statistics, "07f-reglages-statistiques"),
            (Section::Station, "07h-reglages-station"),
        ];
        for (section, name) in sections {
            // Le profil est une rangée de boutons de la colonne du bureau.
            if *section == Section::Profile && layout == Layout::Desktop {
                continue;
            }
            app.open_host_section(*section, Screen::Home);
            if layout.console() && *section == Section::Picture {
                app.focus = Target::Setting(Setting::Display);
            }
            shot(&mut app, &mut cv, None, dir, &p(name));
        }
        // Réseau : pas encore de carte apprise.
        let wake_a = app.store.host_mut("a").map(|h| std::mem::take(&mut h.wake)).unwrap_or_default();
        app.open_host_section(Section::Network, Screen::Home);
        shot(&mut app, &mut cv, None, dir, &p("07e2-reglages-reseau-sans-adresse"));
        if let Some(h) = app.store.host_mut("a") {
            h.wake = wake_a;
        }
        // Statistiques sans session.
        let last = app.store.host_mut("a").and_then(|h| h.last.take());
        app.open_host_section(Section::Statistics, Screen::Home);
        shot(&mut app, &mut cv, None, dir, &p("07g-reglages-statistiques-vide"));
        if let Some(h) = app.store.host_mut("a") {
            h.last = last;
        }
        // La Station : une version disponible ; la mise à jour en cours ; faite ;
        // une version qui demande l'installateur ; une Station ancienne.
        let set_station = |app: &mut App, s: StationLive| {
            if let Some(l) = app.live.get_mut("a") {
                l.station = Some(s);
            }
        };
        set_station(&mut app, station("0.5.0", Some("0.5.1")));
        app.open_host_section(Section::Station, Screen::Home);
        app.focus = Target::Setting(Setting::StationUpdate);
        shot(&mut app, &mut cv, None, dir, &p("07i-reglages-station-version"));
        app.station_op = Some(StationOp { host: "a".into(), kind: StationKind::Update, step: StationStep::Waiting { since: Instant::now(), target: Some("0.5.1".into()), saw_down: true } });
        app.focus = Target::Section(6);
        shot(&mut app, &mut cv, None, dir, &p("07j-reglages-station-en-cours"));
        app.station_op = Some(StationOp { host: "a".into(), kind: StationKind::Update, step: StationStep::Done(if en { "KyberNow Station 0.5.1 is installed.".into() } else { "KyberNow Station 0.5.1 est en place.".into() }) });
        set_station(&mut app, station("0.5.1", None));
        shot(&mut app, &mut cv, None, dir, &p("07k-reglages-station-faite"));
        app.station_op = None;
        let mut setup = station("0.5.0", Some("0.6.0"));
        setup.installable = false;
        setup.requires_setup = true;
        set_station(&mut app, setup);
        app.open_host_section(Section::Station, Screen::Home);
        shot(&mut app, &mut cv, None, dir, &p("07l-reglages-station-installateur"));
        set_station(&mut app, StationLive { version: "0.4.9".into(), ..Default::default() });
        app.open_host_section(Section::Station, Screen::Home);
        shot(&mut app, &mut cv, None, dir, &p("07m-reglages-station-ancienne"));
        set_station(&mut app, station("0.5.0", Some("0.5.1")));
        app.open_host_section(Section::Station, Screen::Home);
        app.confirm = Some(Confirm::Force { host: "a".into(), kind: StationKind::Restart, device: "iPad de Léa".into() });
        app.focus = Target::ConfirmNo;
        shot(&mut app, &mut cv, None, dir, &p("07n-reglages-station-confirmation"));
        app.confirm = Some(Confirm::Remove { host: "a".into(), name: "Tour du salon".into() });
        shot(&mut app, &mut cv, None, dir, &p("07o-reglages-retirer"));
        app.confirm = None;
        set_station(&mut app, station("0.5.0", None));

        app.open_settings(true, Screen::Home);
        shot(&mut app, &mut cv, None, dir, &p("08-reglages-app"));
        if narrow {
            continue;
        }

        app.pad_selected = 0;
        app.go(Screen::Gamepads);
        shot(&mut app, &mut cv, None, dir, &p("09-manettes"));

        // La connexion : ses étapes, puis l'image seule.
        let mut s = session(&app);
        s.phase = Phase::Connecting;
        s.opened_at = None;
        s.menu = false;
        app.set_session(Some(s));
        app.screen = Screen::Session;
        app.focus = Target::CancelConnect;
        shot(&mut app, &mut cv, None, dir, &p("10-connexion"));
        // Le dernier recours : la Station redémarre, puis les étapes reprennent.
        if let Some(s) = app.session_mut() {
            s.phase = Phase::StationRestarting;
        }
        shot(&mut app, &mut cv, None, dir, &p("10a-connexion-station-redemarre"));
        let mut s = session(&app);
        s.phase = Phase::Ended { error: Some(if en { "Admin did not answer: is the computer still on the network?" } else { "Admin ne répond plus : l'ordinateur est-il toujours sur le réseau ?" }.into()) };
        s.opened_at = None;
        app.set_session(Some(s));
        app.focus = Target::Back;
        shot(&mut app, &mut cv, None, dir, &p("10b-connexion-echec"));
        let mut s = session(&app);
        s.menu = false;
        s.opened_at = Some(Instant::now() - Duration::from_millis(100));
        app.set_session(Some(s));
        let overlay = ui::session_overlay_visible(&app);
        assert!(!overlay, "l'image seule dès la première image");
        shot(&mut app, &mut cv, Some(&video), dir, &p("10c-image-seule"));
        // Au bureau, souris du bureau : le trait qui signale la barre, seul par-dessus l'image.
        if layout == Layout::Desktop {
            let mut s = session(&app);
            s.menu = false;
            s.relative = false;
            app.set_session(Some(s));
            assert!(ui::session_hint_only(&app));
            shot(&mut app, &mut cv, Some(&video), dir, &p("10d-image-trait-barre"));
        }

        let mut s = session(&app);
        if layout == Layout::Desktop {
            s.menu = false;
            s.bar = true;
            s.bar_menu = Some(BarMenu::Profile);
            app.pointer = Some((700.0, 20.0));
        }
        app.set_session(Some(s));
        app.focus = Target::Menu(MenuItem::Resume);
        shot(&mut app, &mut cv, Some(&video), dir, &p("11-session"));
        app.pointer = None;

        let mut s = session(&app);
        s.keys = true;
        app.set_session(Some(s));
        app.focus = Target::Shortcut(0);
        shot(&mut app, &mut cv, Some(&video), dir, &p("12-session-touches"));

        let mut s = session(&app);
        s.menu = false;
        s.show_stats = true;
        app.set_session(Some(s));
        shot(&mut app, &mut cv, Some(&video), dir, &p("13-session-statistiques"));
        // Le trajet d'une image sans les mesures de l'ordinateur (Station trop ancienne) : « — », l'appareil garde
        // ses temps de décodage et d'affichage ; image en HDR.
        if let Some(st) = app.session_mut().and_then(|s| s.stats.as_mut()) {
            st.stages = Stats::stages(None, Some((1.4, 2.1)));
            st.hdr = true;
        }
        shot(&mut app, &mut cv, Some(&video), dir, &p("13b-session-statistiques-sans-mesures"));
        // L'aide d'une étape, au survol (bureau, Deck ; pas au salon).
        if layout != Layout::Tv {
            let mut s = session(&app);
            s.menu = false;
            s.show_stats = true;
            s.stats_help = Some(1);
            app.set_session(Some(s));
            shot(&mut app, &mut cv, Some(&video), dir, &p("13c-session-statistiques-aide"));
        }
        // Avant la première image : la phrase de link-ui seule.
        let mut s = session(&app);
        s.menu = false;
        s.show_stats = true;
        s.stats = None;
        app.set_session(Some(s));
        shot(&mut app, &mut cv, Some(&video), dir, &p("13d-session-statistiques-avant-image"));

        let mut s = session(&app);
        s.phase = Phase::Ended { error: Some(if en { "Admin did not answer: is the computer still on the network?" } else { "Admin ne répond plus : l'ordinateur est-il toujours sur le réseau ?" }.into()) };
        app.set_session(Some(s));
        app.focus = Target::Back;
        shot(&mut app, &mut cv, None, dir, &p("14-session-fin"));
        app.set_session(None);
        // Plusieurs écrans : seulement au bureau (le Deck, le salon et l'OS restent sur un écran).
        if layout == Layout::Desktop {
            multi_shots(&mut app, &mut cv, &video, dir, prefix);
            computers_shots(&mut app, &mut cv, &video, dir, prefix);
            floating_shots(&mut app, &mut cv, &video, dir, prefix);
        }
        // KyberNow Share : rejoindre, le panneau de l'hôte, la session d'invité.
        share_shots(&mut app, &mut cv, &video, dir, prefix);
        // Hors de chez soi (docs/relais.md) : l'accueil, l'attente de l'hôte, ses demandes, une session par le relais.
        relay_shots(&mut app, &mut cv, &video, dir, prefix);
        // Le prêt de l'ordinateur (docs/pret.md) : l'ami (carte, attente, compte d'ami, session d'emprunt), l'hôte.
        lend_shots(&mut app, &mut cv, &video, dir, prefix);
        // L'enregistrement de la session (docs/enregistrement.md) : la barre, la pastille, les tuiles, l'invité.
        recording_shots(&mut app, &mut cv, &video, dir, prefix);
        // Les consoles PlayStation (docs/playstation.md) : accueil, ajout, réglages, partie.
        ps_shots(&mut app, &mut cv, &video, dir, prefix);
        // Le HDR (docs/hdr.md) : sur un écran HDR (bureau Wayland avec la gestion des couleurs).
        hdr_shots(&mut app, &mut cv, &video, dir, prefix);
        // PyroWave (docs/link-ui.md, « PyroWave ») : Format vidéo, avertissements, bandeau, puce, statistiques.
        pyrowave_shots(&mut app, &mut cv, &video, dir, prefix);
        // Profil Auto et débit adaptatif (docs/link-ui.md) : le test, la carte « Débit », le bandeau en session.
        auto_shots(&mut app, &mut cv, &video, dir, prefix);
        // La mise à jour des Stations (docs/link-ui.md) : le bandeau de l'accueil et ses états, la puce, l'avis.
        offer_shots(&mut app, &mut cv, dir, prefix);
        // Les comptes KyberNow (docs/comptes.md) : accueil vide, connexion, accueil avec un compte, réglages.
        account_shots(en, layout, &mut cv, dir, prefix);
        // L'accueil en trois écrans et l'incitation au compte (docs/link-ui.md, « Accueil et compte KyberNow »).
        welcome_shots(en, layout, &mut cv, dir, prefix);
        // Tout à la fois : la barre, les menus, les panneaux et les rangées les plus chargés.
        full_shots(en, layout, &mut cv, &video, dir, prefix);
        // Regarder (droit « Regarder » d'un compte) : la carte, le menu de l'ordinateur, la session de qui regarde.
        watch_shots(en, layout, &mut cv, &video, dir, prefix);
    }

    // Raspberry Pi 5 sous Raspberry Pi OS (interface Bureau, écran 1080p) : les
    // écrans des maquettes « App sur Raspberry Pi OS », en pixels simples.
    let mut app = demo(en, Layout::Desktop);
    raspberry(&mut app);
    let mut cv = Canvas::new();
    cv.resize(1280, 800, 1.0);
    app.go(Screen::Home);
    shot(&mut app, &mut cv, None, dir, "rpi-01-accueil");
    app.open_host_section(Section::Picture, Screen::Home);
    shot(&mut app, &mut cv, None, dir, "rpi-07b-reglages-image");
    app.open_host_section(Section::Sound, Screen::Home);
    shot(&mut app, &mut cv, None, dir, "rpi-07c-reglages-son");
    app.open_host_section(Section::Statistics, Screen::Home);
    shot(&mut app, &mut cv, None, dir, "rpi-07f-reglages-statistiques");
    app.open_host_section(Section::Station, Screen::Home);
    shot(&mut app, &mut cv, None, dir, "rpi-07h-reglages-station");
    app.open_settings(true, Screen::Home);
    shot(&mut app, &mut cv, None, dir, "rpi-08-reglages-app");
    pi_pyrowave_shots(&mut app, &mut cv, dir);

    os_shots(en, dir);
}

// MARK: - Accueil et compte KyberNow

/// Un premier ordinateur, appairé sans compte (l'accueil des maquettes « sans compte »).
pub(crate) fn one_computer(en: bool, layout: Layout) -> App {
    let mut app = demo(en, layout);
    app.store.hosts.truncate(1);
    app.store.app.welcome.welcome_done();
    app
}

/// L'accueil en trois écrans (au salon, l'écran 2 par code, et refusé), l'accueil sans compte (bouton et carte du
/// compte, carte revenue), « Hors de chez vous ? », le bandeau après un appairage, et ce même accueil quand la
/// Station a une mise à jour (un seul bandeau : celui de la mise à jour).
fn welcome_shots(en: bool, layout: Layout, cv: &mut Canvas, dir: &Path, prefix: &str) {
    let name = |n: &str| format!("{prefix}-{n}");
    let mut app = empty(en, layout);
    app.found = demo(en, layout).found;
    app.home_or_welcome();
    shot(&mut app, cv, None, dir, &name("70-bienvenue-1"));
    app.activate(Target::WelcomeNext);
    if app.sign_in_by_code() {
        shot(&mut app, cv, None, dir, &name("71a-bienvenue-2-code-demande"));
        let attempt = app.accounts.flow.attempt;
        app.account_code(attempt, Ok(kn_code()));
        shot(&mut app, cv, None, dir, &name("71-bienvenue-2"));
        app.account_signed_in(attempt, Err(crate::accounts::SignInFail::Denied));
        shot(&mut app, cv, None, dir, &name("71b-bienvenue-2-refuse"));
    } else {
        shot(&mut app, cv, None, dir, &name("71-bienvenue-2"));
        app.activate(Target::WelcomeSignUp);
        shot(&mut app, cv, None, dir, &name("71b-bienvenue-2-creer-un-compte"));
        app.toast = None;
    }
    app.activate(Target::WelcomeNoAccount);
    shot(&mut app, cv, None, dir, &name("72-bienvenue-3"));
    app.found.clear();
    app.go(crate::app::Screen::Welcome);
    shot(&mut app, cv, None, dir, &name("72b-bienvenue-3-sans-ordinateur"));

    let mut app = one_computer(en, layout);
    app.go(Screen::Home);
    shot(&mut app, cv, None, dir, &name("73-sans-compte"));
    app.store.app.welcome.close_card(1);
    shot(&mut app, cv, None, dir, &name("73b-sans-compte-carte-revenue"));
    // Sans ordinateur sur le réseau : la carte prend deux places (« Créer un compte » au bureau).
    let found = std::mem::take(&mut app.found);
    shot(&mut app, cv, None, dir, &name("73c-sans-compte-carte-large"));
    app.found = found;
    // Hors ligne, loin de chez soi.
    app.live.insert("a".into(), HostLive { online: Online::Offline, ..Default::default() });
    app.images.clear();
    if let Some(h) = app.store.host_mut("a") {
        h.wake.clear();
    }
    app.go(Screen::Home);
    app.activate(Target::Retry);
    shot(&mut app, cv, None, dir, &name("74-hors-de-chez-vous"));
    // Après un appairage.
    let mut app = one_computer(en, layout);
    let h = app.store.hosts.remove(0);
    let id = app.paired(h);
    app.toast = None;
    shot(&mut app, cv, None, dir, &name("75-apres-appairage"));
    // La Station a une mise à jour : son bandeau seul, le bouton et la carte du compte restent.
    app.live.entry(id).or_default().offer.banner = crate::station_offer::OfferBanner::Update("0.11.3".into());
    shot(&mut app, cv, None, dir, &name("75b-apres-appairage-mise-a-jour-d-abord"));
}

// MARK: - Comptes KyberNow

/// Léa, sur le relais public.
fn kn_lea() -> crate::model::KnAccount {
    crate::model::KnAccount { relay: "share.kybernow.app".into(), token: "jeton".into(), account: crate::model::KnUser { id: "acc_lea".into(), name: "Léa Martin".into(), email: "lea@exemple.org".into() }, ..Default::default() }
}

/// Un ordinateur du compte de Léa.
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

/// Un code de téléviseur de démonstration, valable encore 9 minutes.
pub(crate) fn kn_code() -> crate::accounts::TvCodeUi {
    crate::accounts::TvCodeUi {
        code: "KQ7M-4XPA".into(),
        url_label: "share.kybernow.app/tv".into(),
        url_complete: "https://share.kybernow.app/compte/appareil?code=KQ7M-4XPA".into(),
        relay: "share.kybernow.app".into(),
        expires_at: crate::model::now_secs() + 9 * 60 - 20,
    }
}

/// L'appli d'une interface, sans ordinateur.
fn empty(en: bool, layout: Layout) -> App {
    let demo = demo(en, layout);
    let mut app = App::new(Store::default(), layout);
    app.machine = demo.machine.clone();
    app.net = demo.net.clone();
    app.device_name = demo.device_name.clone();
    app
}

/// Un compte connecté : ses ordinateurs à l'accueil (dont un ouvert par Hugo), à côté d'un ordinateur appairé, avec
/// leurs pastilles (calculées par le pilote, ici écrites à la main).
fn with_account(en: bool, layout: Layout) -> App {
    let mut app = demo(en, layout);
    app.store.hosts.truncate(1);
    app.store.put_account(kn_lea());
    let list = vec![kn_computer("st_atelier", "Atelier", None), kn_computer("st_hugo", "PC d'Hugo", Some("Hugo Bernard"))];
    app.account_computers(&kn_lea().key(), list.clone());
    app.set_account_hosts(&list, std::collections::HashMap::new());
    let mut origins = std::collections::HashMap::new();
    origins.insert("a".to_string(), crate::i18n::tr("Appairé", "Paired").to_string());
    let ids: Vec<String> = app.store.account_hosts.iter().map(|a| a.id.clone()).collect();
    origins.insert(ids[0].clone(), crate::i18n::tr("Compte", "Account").to_string());
    origins.insert(ids[1].clone(), if en { "Opened by Hugo".to_string() } else { "Ouvert par Hugo".to_string() });
    app.accounts.origins = origins;
    app.live.insert(ids[0].clone(), HostLive { online: Online::Away, ..Default::default() });
    app.live.insert(ids[1].clone(), HostLive { online: Online::Offline, ..Default::default() });
    app
}

/// Les comptes KyberNow (docs/link-ui.md, « Comptes KyberNow ») : l'accueil vide, l'écran du code (et refusé, un autre
/// relais), au bureau la page du relais ouverte et le relais d'abord, l'accueil avec un compte et ses pastilles,
/// Réglages › Comptes, « Se déconnecter », et au salon « Gérer le compte ».
fn account_shots(en: bool, layout: Layout, cv: &mut Canvas, dir: &Path, prefix: &str) {
    let name = |n: &str| format!("{prefix}-{n}");
    let mut app = empty(en, layout);
    app.go(Screen::Home);
    shot(&mut app, cv, None, dir, &name("60-comptes-accueil-vide"));
    app.activate(Target::AccountSignIn);
    if app.sign_in_by_code() {
        shot(&mut app, cv, None, dir, &name("61a-comptes-code-demande"));
        let attempt = app.accounts.flow.attempt;
        app.account_code(attempt, Ok(kn_code()));
        shot(&mut app, cv, None, dir, &name("61-comptes-code"));
        app.account_signed_in(attempt, Err(crate::accounts::SignInFail::Denied));
        shot(&mut app, cv, None, dir, &name("62-comptes-code-refuse"));
    } else {
        shot(&mut app, cv, None, dir, &name("61-comptes-page-du-relais"));
        app.back();
        app.open_settings(true, Screen::Home);
        app.account_choose(Setting::AccountAdd);
        shot(&mut app, cv, None, dir, &name("62-comptes-relais-d-abord"));
    }
    app.activate(Target::AccountOtherRelay);
    for c in "relais.exemple.org:9443".chars() {
        app.nav(crate::app::Nav::Char(c));
    }
    shot(&mut app, cv, None, dir, &name("63a-comptes-autre-relais-verification"));
    // La réponse du relais (textes du cœur, recopiés ici) : sans comptes, puis avec.
    app.accounts.flow.check_at = None;
    app.accounts.flow.check = crate::accounts::RelayCheck::Reached(crate::accounts::RelayProbeUi {
        accounts: false,
        approval: false,
        status: crate::i18n::tr("Relais joint · version 0.11.11 · sans comptes", "Relay reached · version 0.11.11 · no accounts").into(),
        help: Some(crate::i18n::tr("Ce relais n'a pas de comptes KyberNow. Vos ordinateurs s'en servent par leur Station (Admin › Hors de chez vous).", "This relay has no KyberNow accounts. Your computers use it through their Station (Admin › Away from home).").into()),
    });
    shot(&mut app, cv, None, dir, &name("63-comptes-autre-relais"));
    // Un relais privé (appareils approuvés) : « Demander l'accès », puis l'attente de l'accord du gestionnaire.
    app.accounts.flow.check = crate::accounts::RelayCheck::Reached(private_relay_probe());
    app.focus = Target::AccountRelayGo;
    shot(&mut app, cv, None, dir, &name("63c-comptes-relais-prive"));
    app.activate(Target::AccountRelayGo);
    access_pending(&mut app);
    shot(&mut app, cv, None, dir, &name("63d-comptes-relais-prive-attente"));
    app.accounts.flow.check = crate::accounts::RelayCheck::Reached(crate::accounts::RelayProbeUi { accounts: true, approval: false, status: crate::i18n::tr("Relais joint · version 0.11.11 · comptes activés", "Relay reached · version 0.11.11 · accounts on").into(), help: None });
    shot(&mut app, cv, None, dir, &name("63b-comptes-autre-relais-comptes"));

    let mut app = with_account(en, layout);
    app.store.selected = Some(app.store.account_hosts[0].id.clone());
    app.go(Screen::Home);
    shot(&mut app, cv, None, dir, &name("64-comptes-accueil"));
    // Le bouton du compte : son menu (une rubrique par compte).
    app.activate(Target::AccountTop);
    shot(&mut app, cv, None, dir, &name("64b-comptes-menu"));
    app.store.put_account(crate::model::KnAccount { relay: "relais.exemple.org:9443".into(), token: "jeton".into(), account: crate::model::KnUser { id: "acc_hugo".into(), name: "Hugo Bernard".into(), email: "hugo@exemple.org".into() }, ..Default::default() });
    shot(&mut app, cv, None, dir, &name("64c-comptes-menu-deux-comptes"));
    app.store.accounts.truncate(1);
    app.go(Screen::Home);
    app.open_settings(true, Screen::Home);
    app.section = crate::app::APP_SECTIONS.iter().position(|s| *s == Section::Accounts).unwrap_or(1);
    app.focus = Target::Setting(Setting::AccountManage(0));
    // La clé de l'appareil réglée : « Code de cet appareil : {code} » en bas.
    app.accounts.device_code = Some("KQ7M-4XPA".into());
    shot(&mut app, cv, None, dir, &name("65-comptes-reglages"));
    app.account_choose(Setting::AccountSignOut(0));
    shot(&mut app, cv, None, dir, &name("66-comptes-se-deconnecter"));
    app.confirm = None;
    if app.admin_by_qr() {
        app.account_choose(Setting::AccountManage(0));
        shot(&mut app, cv, None, dir, &name("67-comptes-gerer"));
    }
}

/// Un relais privé sans comptes (appareils approuvés), avec les textes du cœur.
fn private_relay_probe() -> crate::accounts::RelayProbeUi {
    crate::accounts::RelayProbeUi {
        accounts: false,
        approval: true,
        status: crate::i18n::core_text("account.probe_no_accounts", &[("version", "0.11.12")]),
        help: Some(crate::i18n::core_text("account.probe_no_accounts_help", &[])),
    }
}

/// « Demander l'accès » pressé, la demande notée par le relais : l'attente de l'accord du gestionnaire (texte du cœur).
fn access_pending(app: &mut App) {
    let (attempt, seq) = (app.accounts.flow.attempt, app.accounts.flow.access_seq);
    let request = crate::accounts::AccessRequestUi { relay: "relais.exemple.org:9443".into(), code: "KQ7M-4XPA".into(), status: "pending".into() };
    let text = crate::i18n::core_text("account.access_waiting", &[("code", "KQ7M-4XPA")]);
    app.account_access(attempt, seq, Ok((request, text)));
}

/// Les droits d'un ordinateur du compte de Léa à l'accueil (« Atelier », le premier).
fn set_rights(app: &mut App, rights: &[&str]) {
    if let Some(c) = app.store.account_computers.iter_mut().find(|c| c.station == "st_atelier") {
        c.rights = rights.iter().map(|r| r.to_string()).collect();
    }
}

/// La session de qui regarde « Atelier », à deux écrans : celui regardé, le second.
pub(crate) fn watch_session(app: &App) -> SessionUi {
    let host = app.store.account_hosts.first().map(|a| a.id.clone()).unwrap_or_default();
    let screens = vec![(7, crate::i18n::tr("Écran 1 — 3840 × 2160", "Screen 1 — 3840 × 2160").to_string()), (8, crate::i18n::tr("Écran 2 — 1920 × 1080", "Screen 2 — 1920 × 1080").to_string())];
    let mut s = SessionUi::watcher(1, "share:g1", "Atelier", ShareRole::Spectator, crate::app::WatchUi { host, screens, menu: true, display: 7 });
    s.phase = Phase::Streaming;
    s.stats = Some(Stats { latency_ms: Some(9.4), fps: 60.0, mbps: 22.0, lost: 0, mode: "3840 × 2160".into(), decoder: "VA-API HEVC".into(), audio: Some((11.0, 4.0)), history: vec![9.0, 9.4, 8.9, 10.1, 9.2, 9.0], ..Default::default() });
    s.started = Instant::now() - Duration::from_millis(2100);
    s.opened_at = Some(Instant::now() - Duration::from_secs(30));
    if let Some(g) = s.guest.as_mut() {
        g.image = Some("1080p · 60 Hz".into());
    }
    s
}

/// Regarder (docs/link-ui.md, lignes « Regarder… » de « Comptes KyberNow ») : « Regarder » à la place de « Se
/// connecter » (droit seul), dans le menu de l'ordinateur (les deux droits), un refus, la connexion « Regarder Atelier »,
/// la barre (« Écran », « Arrêter de regarder ») ou le menu à la manette, la liste des écrans, la fin.
fn watch_shots(en: bool, layout: Layout, cv: &mut Canvas, video: &Pixmap, dir: &Path, prefix: &str) {
    let name = |n: &str| format!("{prefix}-{n}");
    let console = layout.console();
    let mut app = with_account(en, layout);
    let host = app.store.account_hosts[0].id.clone();
    app.store.selected = Some(host.clone());
    app.go(Screen::Home);
    set_rights(&mut app, &["view"]);
    app.focus = Target::Connect;
    shot(&mut app, cv, None, dir, &name("68-regarder-seul"));
    set_rights(&mut app, &["session", "view"]);
    app.focus = if console { Target::Connect } else { Target::Watch };
    shot(&mut app, cv, None, dir, &name("68b-regarder-menu"));
    set_rights(&mut app, &["view"]);
    app.watch(&host);
    app.watch_failed(&host, crate::i18n::tr("Atelier est prêté en ce moment.", "Atelier is lent right now.").into());
    shot(&mut app, cv, None, dir, &name("68c-regarder-refus"));
    app.toast = None;

    let mut s = watch_session(&app);
    s.phase = Phase::Connecting;
    s.opened_at = None;
    app.set_session(Some(s));
    app.screen = Screen::Session;
    app.focus = Target::CancelConnect;
    shot(&mut app, cv, None, dir, &name("69-regarder-connexion"));
    let mut s = watch_session(&app);
    if console {
        s.menu = true;
        app.focus = Target::Menu(MenuItem::Screen);
    } else {
        s.bar = true;
        app.pointer = Some((700.0, 20.0));
    }
    app.set_session(Some(s));
    shot(&mut app, cv, Some(video), dir, &name("69b-regarder-barre"));
    let mut s = watch_session(&app);
    if console {
        s.watch_panel = true;
        app.focus = Target::ScreenPick(7);
    } else {
        s.bar = true;
        s.bar_menu = Some(BarMenu::Screen);
        app.pointer = None;
    }
    app.set_session(Some(s));
    shot(&mut app, cv, Some(video), dir, &name("69c-regarder-ecran"));
    let mut s = watch_session(&app);
    s.phase = Phase::Ended { error: Some(crate::i18n::tr("Matthieu vous a retiré.", "Matthieu removed you.").into()) };
    app.set_session(Some(s));
    app.focus = Target::Back;
    shot(&mut app, cv, None, dir, &name("69d-regarder-fin"));
    app.set_session(None);
}

/// Les écrans de KyberNow Link OS (maquettes « KyberNow Link OS ») : le
/// lancement avec son chargement, le premier démarrage, l'accueil salon, les
/// réglages de l'appareil.
fn os_shots(en: bool, dir: &Path) {
    use crate::app::{BtDevice, OsInfo, SetupStep, UpdateState, WifiNet, OS_SECTIONS};
    let mut app = demo(en, Layout::Tv);
    raspberry(&mut app);
    app.os = Some(OsInfo { version: "0.6.0".into(), slot: "A".into(), other: "B".into(), other_version: String::new(), ab: true, pending: String::new(), failed: String::new(), tryboot: false, ssh: false, built: "2026-10-02".into() });
    app.machine.display = (3840, 2160);
    app.machine.refresh = 60;
    app.machine.max_hz_1080p = 120;
    app.machine.audio_channels = 6;
    app.machine.audio_name = "vc4hdmi0".into();
    if let Some(h) = app.store.host_mut("a") {
        h.settings.profile = Profile::Jeu;
        h.last = Some(LastSession { hdr: false, median: 9.8, p95: 14.0, seconds: 6000, mode: "3840 × 2160".into(), hz: 60, codec: "HEVC".into(), mbps: 60.0, at: 0, screens: 1, route: String::new() });
    }
    let mut cv = Canvas::new();
    cv.resize(1920, 1080, 1.0);
    // Le lancement : la scène tient, le chargement sous le nom.
    app.screen = Screen::Launch;
    app.launched = Instant::now() - Duration::from_millis(1500);
    app.screen_since = Instant::now() - Duration::from_millis(2000);
    app.os_loading = Some((if en { "network · bluetooth" } else { "réseau · bluetooth" }.into(), 0.45));
    shot(&mut app, &mut cv, None, dir, "os-00-demarrage-chargement");
    app.os_loading = None;
    // Le premier démarrage.
    app.start_setup();
    app.setup.bt_listening = true;
    app.setup.bt = vec![BtDevice { mac: "AC:8E:BD:12:34:56".into(), name: "Xbox Wireless Controller".into(), paired: true, connected: true }];
    shot(&mut app, &mut cv, None, dir, "os-01-manette");
    app.setup.step = SetupStep::Language;
    app.go(Screen::Setup);
    shot(&mut app, &mut cv, None, dir, "os-02-langue");
    // Anglais : les États-Unis proposés, et leur fuseau (LINAPP-30).
    app.activate(Target::SetupLang(0));
    app.setup.step = SetupStep::Language;
    app.focus = Target::SetupZone;
    shot(&mut app, &mut cv, None, dir, "os-02b-langue-pays-fuseau");
    app.setup.lang = 1;
    app.setup.step = SetupStep::Network;
    app.net.kind = NetKind::Unknown;
    app.setup.wifi = vec![
        WifiNet { ssid: "Maison".into(), signal: 92, secured: true, active: false },
        WifiNet { ssid: "Maison 5 GHz".into(), signal: 80, secured: true, active: false },
        WifiNet { ssid: "Freebox-7A2C".into(), signal: 54, secured: true, active: false },
        WifiNet { ssid: "Invités".into(), signal: 31, secured: false, active: false },
    ];
    app.go(Screen::Setup);
    shot(&mut app, &mut cv, None, dir, "os-03-reseau");
    app.setup.wifi_pick = Some(0);
    app.setup.password = "corrige".into();
    app.go(Screen::Setup);
    shot(&mut app, &mut cv, None, dir, "os-03b-reseau-mot-de-passe");
    app.setup.wifi_pick = None;
    app.net.kind = NetKind::Ethernet;
    app.net.link_mbps = Some(1000);
    app.setup.step = SetupStep::Usage;
    app.go(Screen::Setup);
    shot(&mut app, &mut cv, None, dir, "os-04-usage");
    // L'accueil salon, une version prête.
    app.setup.active = false;
    app.store.app.os_setup_done = true;
    app.update = UpdateState::Available { version: "0.6.1".into(), channel: "stable".into(), page: String::new(), file: "KyberNow-Link-OS.img.xz".into(), url: String::new(), sha256: String::new(), size: 412_000_000 };
    app.os_update.ready = Some(Path::new("/var/lib/kybernow/update/KyberNow-Link-OS.img.xz").to_path_buf());
    app.go(Screen::Home);
    shot(&mut app, &mut cv, None, dir, "os-10-accueil");
    // La même, à jour (le site la montre).
    let (update, ready) = (std::mem::replace(&mut app.update, UpdateState::UpToDate), app.os_update.ready.take());
    shot(&mut app, &mut cv, None, dir, "os-10b-accueil-a-jour");
    (app.update, app.os_update.ready) = (update, ready);
    // Les réglages de l'ordinateur : Admin par un QR code (pas de navigateur sur l'OS).
    app.open_host_section(Section::Station, Screen::Home);
    shot(&mut app, &mut cv, None, dir, "os-07h-reglages-station");
    app.open_host_section(Section::Statistics, Screen::Home);
    shot(&mut app, &mut cv, None, dir, "os-07f-reglages-statistiques");
    // Les réglages de l'appareil : la mise à jour, puis l'écran.
    app.open_device_settings(Screen::Home);
    app.device_section = OS_SECTIONS.iter().position(|s| *s == crate::app::Section::OsUpdate).unwrap_or(5);
    app.focus = Target::DeviceSection(app.device_section);
    shot(&mut app, &mut cv, None, dir, "os-11-reglages-appareil");
    app.device_section = 3;
    app.focus = Target::DeviceSection(3);
    shot(&mut app, &mut cv, None, dir, "os-11b-reglages-ecran");
    app.device_section = 2;
    app.focus = Target::DeviceSection(2);
    shot(&mut app, &mut cv, None, dir, "os-11c-reglages-manettes");
    // KyberNow Link OS au bureau : Admin par le QR code aussi.
    app.layout = Layout::Desktop;
    app.open_host_section(Section::Station, Screen::Home);
    shot(&mut app, &mut cv, None, dir, "os-bureau-07h-reglages-station");
}

/// PyroWave sur le Raspberry Pi (docs/pyrowave-client-pi.md) : la carte « Cet appareil » d'un Pi 5 qui le décode,
/// Réglages › Image avec PyroWave choisi (étiquette « carte graphique »), puis la valeur inactive et sa raison sur un
/// Pi 5 sous un système trop ancien, et sur un Pi 4.
fn pi_pyrowave_shots(app: &mut App, cv: &mut Canvas, dir: &Path) {
    let machine = app.machine.clone();
    app.machine.pyrowave = true;
    if let Some(h) = app.store.host_mut("a") {
        h.pyrowave = true;
        h.settings.codec = "pyrowave".into();
    }
    app.open_settings(true, Screen::Home);
    shot(app, cv, None, dir, "rpi-46-pyrowave-carte");
    app.open_host_section(Section::Picture, Screen::Home);
    app.focus = Target::Setting(crate::app::Setting::Codec);
    shot(app, cv, None, dir, "rpi-46b-pyrowave-image");
    app.machine.pyrowave = false;
    shot(app, cv, None, dir, "rpi-46c-pyrowave-inactif-pi5");
    if let Some(p) = app.machine.pi.as_mut() {
        p.model = "Raspberry Pi 4 Model B".into();
        p.generation = 4;
    }
    shot(app, cv, None, dir, "rpi-46d-pyrowave-inactif-pi4");
    app.machine = machine;
    if let Some(h) = app.store.host_mut("a") {
        h.pyrowave = false;
        h.settings.codec = "auto".into();
    }
    app.focus = Target::Connect;
}

/// La machine de démonstration devient un Raspberry Pi 5 (8 Go, Raspberry Pi
/// OS Trixie, HEVC par rpivid, téléviseur 1080p à 120 Hz au plus, Ethernet).
fn raspberry(app: &mut App) {
    app.device_name = "Raspberry Pi 5".into();
    let m = &mut app.machine;
    m.os = "Raspberry Pi OS (Trixie)".into();
    m.desktop = "labwc, Wayland".into();
    m.model = "Raspberry Pi 5".into();
    m.gpu = "VideoCore VII".into();
    m.vaapi = false;
    m.hw_h264 = false;
    m.hw_hevc = true;
    m.hw_av1 = false;
    m.hw_hevc444 = false;
    m.display = (1920, 1080);
    m.refresh = 60;
    m.vrr = Some(false);
    m.display_name = "LG C4".into();
    m.audio_name = "PipeWire".into();
    m.audio_rate = 48000;
    m.audio_channels = 2;
    m.battery = None;
    m.pi = Some(crate::app::Pi { model: "Raspberry Pi 5".into(), generation: 5, ram_gb: 8, v4l2_h264: false, v4l2_hevc: true });
    m.temp_c = Some(52.0);
    m.max_hz_1080p = 120;
    m.max_mode = (3840, 2160, 60);
    app.net.kind = NetKind::Ethernet;
    app.net.link_mbps = Some(1000);
    app.net.band = None;
    if let Some(h) = app.store.host_mut("a") {
        h.settings.profile = Profile::Bureau;
        h.last = Some(LastSession { hdr: false, median: 11.2, p95: 15.0, seconds: 6000, mode: "1920 × 1080".into(), hz: 60, codec: "HEVC".into(), mbps: 28.0, at: 0, screens: 1, route: String::new() });
    }
}

// MARK: - Tout à la fois

/// Un partage plein : quatre invités aux noms longs, trois demandes qui attendent, le relais joint, « Laisser les
/// invités parler ».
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
fn long_stats(s: &mut SessionUi, decoder: &str) {
    if let Some(st) = s.stats.as_mut() {
        st.latency_ms = Some(118.9);
        st.fps = 165.0;
        st.mbps = 1000.0;
        st.lost = 12_345;
        st.mode = "3840 × 2160".into();
        st.hdr = true;
        st.decoder = decoder.into();
        st.session_lost = (12_345, 123_456);
    }
}

/// Tout à la fois : la barre, le menu à la manette et les panneaux les plus chargés, pour chaque rôle (hôte, invité,
/// spectateur, ami qui emprunte, console), et les rangées les plus larges de l'accueil. L'essai
/// `everything_at_once_fits` les mesure à chaque taille : rien hors de l'écran, rien l'un sur l'autre, aucun texte coupé.
fn full_shots(en: bool, layout: Layout, cv: &mut Canvas, video: &Pixmap, dir: &Path, prefix: &str) {
    let name = |n: &str| format!("{prefix}-{n}");
    let t = |fr: &str, e: &str| if en { e.to_string() } else { fr.to_string() };
    let desktop = layout == Layout::Desktop;
    let hdr = Some(crate::app::HdrUi { on: true, reason: None });
    let relay = Some(RouteUi { kind: PathKind::RelayTcp, rtt_client: Some(118.0), rtt_station: Some(22.5) });
    let mic = || Some(crate::micro::MicView { on: true, state: "on".into(), lit: true, sent: true, reason: None, label: t("Micro", "Microphone"), tooltip: t("Couper le micro", "Turn off the microphone"), tile: t("Envoyé", "Sending"), shown: true });
    let admin = t("Admin ne répond plus : l'ordinateur est-il toujours sur le réseau ?", "Admin did not answer: is the computer still on the network?");
    let mut app = demo(en, layout);
    let app = &mut app;
    app.machine.pyrowave = true;
    app.store.app.welcome.welcome_done();
    app.screen = Screen::Session;

    // L'hôte : partage, prêt, enregistrement, HDR, micro, caméra, stylet, relais, PyroWave.
    let host = |app: &App, p: Profile| {
        let mut s = session(app);
        s.profile = p;
        long_stats(&mut s, "PyroWave");
        s.hdr = hdr;
        s.route = relay;
        s.mic = mic();
        s.pen_shown = true;
        s.camera_offered = true;
        s.camera = crate::app::CameraState::Sending;
        s.cameras = vec![("/dev/video0".into(), "Logitech BRIO Ultra HD Pro Webcam".into()), ("/dev/video2".into(), "OBS Virtual Camera".into())];
        s.camera_line = Some("1280 × 720 · 30 i/s · H.264 · 1,4 Mbit/s".into());
        s.share = Some(full_share());
        s.lend = Some(lend_view(true, true));
        s.recording = Some(recording_sample(true, true, false, 3734));
        s.relative = true;
        s.menu = false;
        s
    };
    for (i, p) in Profile::ALL.into_iter().enumerate() {
        let mut s = host(app, p);
        s.menu = true;
        app.set_session(Some(s));
        app.focus = Target::Menu(MenuItem::Resume);
        shot(app, cv, Some(video), dir, &name(&format!("90-tout-menu-hote-{}", ["jeu", "bureau", "max", "auto"][i])));
    }
    let mut s = host(app, Profile::Bureau);
    (s.share, s.lend, s.recording) = (None, None, Some(recording_sample(true, false, false, 0)));
    s.menu = true;
    app.set_session(Some(s));
    shot(app, cv, Some(video), dir, &name("90b-tout-menu-hote-ferme"));
    if desktop {
        // La barre, puis chacun de ses menus.
        let menus = [None, Some(BarMenu::More), Some(BarMenu::Profile), Some(BarMenu::Keys), Some(BarMenu::Mouse), Some(BarMenu::Camera), Some(BarMenu::Share), Some(BarMenu::Lend)];
        for (i, m) in menus.into_iter().enumerate() {
            let mut s = host(app, Profile::Bureau);
            s.bar = true;
            s.bar_menu = m;
            app.set_session(Some(s));
            app.focus = Target::BarQuit;
            shot(app, cv, Some(video), dir, &name(&format!("91{}-tout-barre-hote", (b'a' + i as u8) as char)));
        }
    }
    // Les panneaux du partage et du prêt, une erreur en plus.
    for (n, code, warned) in [("92-tout-panneaux", true, true), ("92b-tout-panneaux-sans-code", false, false)] {
        for lending in [false, true] {
            let mut s = host(app, Profile::Bureau);
            s.share_error = Some(admin.clone());
            s.lend_error = Some(admin.clone());
            let mut v = lend_view(code, true);
            if let Some(c) = v.code.as_mut() {
                (c.relay, c.duration) = (Some(ShareRelay::Unreachable), None);
            }
            v.requests.push(LendRequestUi { id: "r2".into(), name: "Jean-Baptiste".into(), app: "android".into(), slot: true, ..Default::default() });
            s.lend = Some(v);
            if !code {
                if let Some(v) = s.share.as_mut() {
                    v.guests.truncate(4);
                    v.relay = Some(ShareRelay::Unreachable);
                }
            }
            (s.bar, s.bar_menu) = (desktop, desktop.then_some(if lending { BarMenu::Lend } else { BarMenu::Share }));
            (s.share_panel, s.lend_panel) = (!desktop && !lending, !desktop && lending);
            app.set_session(Some(s));
            app.store.app.lend_warned = warned;
            app.focus = if lending { Target::LendAccept(0) } else { Target::ShareNewCode };
            shot(app, cv, Some(video), dir, &name(&format!("{n}{}", if lending { "-pret" } else { "-partage" })));
        }
    }
    app.store.app.lend_warned = false;
    // Les statistiques, définition ramenée ; les deux bandeaux du début.
    let mut s = host(app, Profile::Bureau);
    s.show_stats = true;
    s.camera = crate::app::CameraState::Off;
    if let Some(st) = s.stats.as_mut() {
        st.lowered = Some(crate::pyrowave::lowered(1920, 1080, 300));
    }
    app.set_session(Some(s));
    shot(app, cv, Some(video), dir, &name("93-tout-statistiques"));
    let mut s = host(app, Profile::Auto);
    s.camera = crate::app::CameraState::Off;
    s.pyrowave_seen();
    s.notice = Some((crate::pyrowave::lowered(1920, 1080, 300), Instant::now()));
    app.set_session(Some(s));
    shot(app, cv, Some(video), dir, &name("93b-tout-bandeau-pyrowave"));
    let mut s = host(app, Profile::Auto);
    s.camera = crate::app::CameraState::Off;
    s.auto_banner = Some(Instant::now());
    app.set_session(Some(s));
    shot(app, cv, Some(video), dir, &name("93c-tout-bandeau-auto"));

    // Les raccourcis (docs/link-ui.md, « Raccourcis ») : la liste sur l'image (une manette branchée : toutes les
    // rubriques d'une session), sa fin après le focus de ligne en ligne, l'avis de la première image.
    let mut s = host(app, Profile::Bureau);
    s.camera = crate::app::CameraState::Off;
    app.set_session(Some(s));
    app.activate(Target::BarShortcuts);
    shot(app, cv, Some(video), dir, &name("87-tout-raccourcis"));
    for _ in 0..40 {
        app.nav(crate::app::Nav::Down);
        app.hits = ui::draw(app, cv);
    }
    shot(app, cv, Some(video), dir, &name("87b-tout-raccourcis-fin"));
    let mut s = host(app, Profile::Bureau);
    s.camera = crate::app::CameraState::Off;
    app.set_session(Some(s));
    app.first_image(1);
    shot(app, cv, Some(video), dir, &name("87c-tout-avis-raccourcis"));

    // L'invité, pour chaque rôle ; qui regarde ; l'ami qui emprunte, avec une fin ou jusqu'à ce que l'hôte reprenne.
    let watcher = with_account(en, layout);
    let mut visitors: Vec<(String, SessionUi)> = Vec::new();
    for (i, role) in [ShareRole::Spectator, ShareRole::Player, ShareRole::Kbm, ShareRole::PlayerKbm].into_iter().enumerate() {
        visitors.push((format!("94-tout-menu-invite-{}", ["spectateur", "joueur", "clavier", "joueur-clavier"][i]), guest_session(role)));
    }
    visitors.push(("94b-tout-menu-regarder".into(), watch_session(&watcher)));
    for (n, until) in [("95-tout-menu-emprunt", true), ("95b-tout-menu-emprunt-sans-fin", false)] {
        let mut s = borrow_session(BorrowSource::Account { id: "lend:m".into(), attempt: 1 });
        s.hdr = hdr;
        if let Some(b) = s.borrow.as_mut() {
            b.host = "Jean-Baptiste".into();
            if !until {
                b.until = None;
            }
        }
        visitors.push((n.into(), s));
    }
    for (n, mut s) in visitors {
        long_stats(&mut s, "VA-API HEVC");
        s.route = relay;
        s.mic = mic();
        s.pen_shown = true;
        s.camera_offered = s.borrow.is_some();
        s.recording = Some(recording_sample(true, true, true, 3734));
        s.menu = true;
        app.set_session(Some(s.clone()));
        app.focus = Target::Menu(MenuItem::Resume);
        shot(app, cv, Some(video), dir, &name(&n));
        if desktop {
            (s.menu, s.bar) = (false, true);
            app.set_session(Some(s));
            app.focus = Target::BarQuit;
            shot(app, cv, Some(video), dir, &name(&n.replace("menu", "barre")));
        }
    }
    app.confirm = Some(Confirm::GiveBack { session: 1, host: "Jean-Baptiste".into() });
    app.focus = Target::ConfirmNo;
    shot(app, cv, Some(video), dir, &name("95c-tout-menu-rendre"));
    app.confirm = None;

    // Une console : par le relais, un nom long, les mesures les plus longues.
    ps_demo(app);
    app.store.ps_consoles[0].name = "PS5-de-Jean-Baptiste".into();
    for (n, menu, stats) in [("96-tout-menu-console", true, false), ("96b-tout-barre-console", false, false), ("96c-tout-mesures-console", false, true)] {
        let mut s = ps_session(app);
        s.name = "PS5-de-Jean-Baptiste".into();
        s.phase = Phase::Streaming;
        s.opened_at = Some(Instant::now() - Duration::from_secs(30));
        (s.menu, s.bar, s.show_stats, s.muted) = (menu, desktop && !menu && !stats, stats, true);
        if let Some(c) = s.console.as_mut() {
            (c.relayed, c.hdr, c.hevc, c.pads) = (true, true, true, false);
            (c.width, c.height, c.max_fps, c.target_kbps, c.fps, c.mbps, c.lost, c.recovered) = (1920, 1080, 60, 100_000, 59.0, 112.4, 12_345, 12_345);
        }
        app.set_session(Some(s));
        app.screen = Screen::Session;
        app.focus = Target::Menu(MenuItem::Resume);
        shot(app, cv, Some(video), dir, &name(n));
    }
    // La liste d'une partie : sa rubrique seule.
    let mut s = ps_session(app);
    (s.phase, s.menu) = (Phase::Streaming, false);
    app.set_session(Some(s));
    app.activate(Target::BarShortcuts);
    shot(app, cv, Some(video), dir, &name("96d-tout-raccourcis-console"));
    app.set_session(None);

    // L'accueil d'une console en veille : deux comptes, HDR, « Personnalisé ».
    app.screen_hdr = Some(crate::hdr::Luminance { max: 600.0, full_frame: 350.0, min: 0.005, sdr_white: 203.0 });
    app.store.ps_consoles[0].settings.codec = "h265".into();
    app.store.ps_consoles[0].settings.hdr = true;
    app.ps.live.get_mut("A1B2C3D4E5F6").unwrap().state = crate::ps::PsState::Standby;
    app.store.selected = Some("ps:A1B2C3D4E5F6".into());
    app.go(Screen::Home);
    shot(app, cv, None, dir, &name("99-tout-console-accueil"));
    app.open_settings(false, Screen::Home);
    shot(app, cv, None, dir, &name("99b-tout-console-reglages"));

    // L'accueil : la rangée la plus large de chaque état, avec un nom de Windows par défaut (« DESKTOP-9XK2M4Q »).
    let mut app = with_account(en, layout);
    let app = &mut app;
    app.store.app.welcome.welcome_done();
    app.screen_hdr = Some(crate::hdr::Luminance { max: 600.0, full_frame: 350.0, min: 0.005, sdr_white: 203.0 });
    let id = app.store.account_hosts[0].id.clone();
    app.store.selected = Some(id.clone());
    set_rights(app, &["session", "view"]);
    if let Some(h) = app.store.host_mut(&id) {
        h.name = "DESKTOP-9XK2M4Q".into();
        h.settings.profile = Profile::Auto;
        h.settings.mbps = 30;
        h.wake = host_wake();
    }
    let full = HostLive { hdr: Some(crate::app::StationHdr::Available), ..Default::default() };
    let hour = crate::model::now_secs() / 3600 * 3600;
    let lent = |notice| LendHostView { enabled: true, state: LendHostState::Lent, borrower: Some(("Jean-Baptiste".into(), Some(hour + 3 * 3600))), notice, ..Default::default() };
    let update = crate::station_offer::StationOffer { banner: crate::station_offer::OfferBanner::Update("0.11.9".into()), chip: true, ..Default::default() };
    app.update = crate::app::UpdateState::Available { version: "0.11.9".into(), channel: "stable".into(), page: String::new(), file: String::new(), url: String::new(), sha256: String::new(), size: 0 };
    let cases = [
        ("97-tout-accueil", HostLive { online: Online::Away, ..full.clone() }),
        ("97b-tout-accueil-maj", HostLive { online: Online::Online, offer: update, ..full.clone() }),
        ("97c-tout-accueil-reveil", HostLive { online: Online::Offline, ..full.clone() }),
        ("97d-tout-accueil-prete", HostLive { online: Online::Online, lend_view: Some(lent(None)), ..full.clone() }),
        ("97e-tout-accueil-reprise", HostLive { online: Online::Online, lend_view: Some(lent(Some((LendNoticeKind::TakenBack, crate::model::now_secs() + 102)))), ..full.clone() }),
    ];
    for (n, live) in cases {
        app.live.insert(id.clone(), live);
        app.go(Screen::Home);
        shot(app, cv, None, dir, &name(n));
    }
    app.update = crate::app::UpdateState::Unknown;
    // L'ordinateur d'un ami : la demande la plus longue, puis « Retirer ».
    let mut b = borrowed();
    b.host = "Jean-Baptiste".into();
    app.store.borrowed = vec![b];
    app.store.selected = Some("lend:m".into());
    app.lend_live.insert("lend:m".into(), LendLive { state: Some(LendState::Busy), slot: Some(LendSlotUi { now: true, start: hour - 3600, end: hour + 3 * 3600 }) });
    app.go(Screen::Home);
    shot(app, cv, None, dir, &name("98-tout-emprunt-accueil"));
    app.confirm = Some(Confirm::Remove { host: "lend:m".into(), name: app.store.borrowed[0].title() });
    app.focus = Target::ConfirmNo;
    shot(app, cv, None, dir, &name("98b-tout-emprunt-retirer"));
    app.confirm = None;

    // Dernier relais (docs/relais-prive-et-sso.md, 5) : « Se connecter à {relais} » partout où « Connecter un compte »
    // se montre, avec une longue adresse, port compris ; au bureau, « Un autre relais… » à côté.
    let last = "relais.cabinet-dupont-associes.fr:9443";
    let mut app = empty(en, layout);
    app.store.app.welcome.welcome_done();
    app.store.app.last_relay = last.into();
    app.go(Screen::Home);
    shot(&mut app, cv, None, dir, &name("87-tout-dernier-relais-accueil-vide"));
    app.open_welcome();
    app.activate(Target::WelcomeNext);
    if app.sign_in_by_code() {
        let attempt = app.accounts.flow.attempt;
        let mut code = kn_code();
        code.relay = last.into();
        code.url_label = format!("{last}/tv");
        app.account_code(attempt, Ok(code));
    }
    shot(&mut app, cv, None, dir, &name("87b-tout-dernier-relais-bienvenue"));
    app.open_settings(true, Screen::Home);
    app.section = crate::app::APP_SECTIONS.iter().position(|s| *s == Section::Accounts).unwrap();
    app.focus = if desktop { Target::Setting(Setting::AccountAdd) } else { Target::Section(app.section) };
    shot(&mut app, cv, None, dir, &name("87c-tout-dernier-relais-reglages"));
    let mut app = one_computer(en, layout);
    app.store.app.last_relay = last.into();
    let h = app.store.hosts.remove(0);
    app.paired(h);
    app.toast = None;
    shot(&mut app, cv, None, dir, &name("87d-tout-dernier-relais-apres-appairage"));
    app.live.insert("a".into(), HostLive { online: Online::Offline, ..Default::default() });
    if let Some(h) = app.store.host_mut("a") {
        h.wake.clear();
    }
    app.welcome.paired = None;
    app.go(Screen::Home);
    app.activate(Target::Retry);
    shot(&mut app, cv, None, dir, &name("87e-tout-dernier-relais-hors-de-chez-vous"));

    // Réglages de l'app › Raccourcis, puis « Voir les raccourcis » : toute la liste de l'app, par-dessus les réglages.
    let mut app = demo(en, layout);
    app.open_settings(true, Screen::Home);
    app.section = crate::app::APP_SECTIONS.iter().position(|s| *s == Section::Shortcuts).unwrap();
    app.focus = if desktop { Target::Setting(Setting::ShortcutsSee) } else { Target::Section(app.section) };
    shot(&mut app, cv, None, dir, &name("88-tout-reglages-raccourcis"));
    app.activate(Target::Setting(Setting::ShortcutsSee));
    shot(&mut app, cv, None, dir, &name("88b-tout-raccourcis-reglages"));
    for _ in 0..60 {
        app.nav(crate::app::Nav::Down);
        app.hits = ui::draw(&app, cv);
    }
    shot(&mut app, cv, None, dir, &name("88c-tout-raccourcis-reglages-fin"));

    // À la manette, les réglages de l'image les plus longs : la dernière ligne s'atteint et se voit entière.
    if !desktop {
        let mut app = demo(en, layout);
        app.machine.pyrowave = true;
        app.screen_hdr = Some(crate::hdr::Luminance { max: 600.0, full_frame: 350.0, min: 0.005, sdr_white: 203.0 });
        if let Some(l) = app.live.get_mut("a") {
            l.hdr = Some(crate::app::StationHdr::Available);
        }
        if let Some(h) = app.store.host_mut("a") {
            h.pyrowave = true;
            h.settings.codec = "pyrowave".into();
        }
        app.open_host_section(Section::Picture, Screen::Home);
        shot(&mut app, cv, None, dir, &name("89-tout-reglages-image"));
        app.nav(crate::app::Nav::Right);
        for _ in 0..30 {
            app.nav(crate::app::Nav::Down);
            app.hits = ui::draw(&app, cv);
        }
        shot(&mut app, cv, None, dir, &name("89b-reglages-image-fin"));
    }
}

/// Une carte Ethernet à réveiller.
fn host_wake() -> Vec<WakeCard> {
    host("z", "z", "192.168.1.42").wake
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Nav;

    /// Les éléments choisissables tiennent dans l'écran et ne se chevauchent pas.
    fn fits(hits: &[(Target, crate::app::Rect)], w: f32, h: f32, what: &str) {
        for (t, r) in hits {
            assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= w + 0.5 && r.y + r.h <= h + 0.5, "{what} : {t:?} sort de l'écran ({r:?})");
        }
        for (i, (a, ra)) in hits.iter().enumerate() {
            for (b, rb) in hits.iter().skip(i + 1) {
                let overlap = ra.x < rb.x + rb.w - 0.5 && rb.x < ra.x + ra.w - 0.5 && ra.y < rb.y + rb.h - 0.5 && rb.y < ra.y + ra.h - 0.5;
                assert!(!overlap || a == b, "{what} : {a:?} et {b:?} se chevauchent");
            }
        }
    }

    fn sizes() -> [(Layout, f32, f32); 4] {
        [(Layout::Desktop, 1280.0, 800.0), (Layout::Desktop, 960.0, 600.0), (Layout::Handheld, 1280.0, 800.0), (Layout::Tv, 1920.0, 1080.0)]
    }

    /// Tout à la fois (`full_shots`), à chaque taille, en français et en anglais : rien hors de l'écran, rien l'un sur
    /// l'autre, aucun texte coupé ni qui sorte de son bouton ; chaque élément des menus et de l'accueil s'atteint aux
    /// flèches. `KN_TOUT=dossier` garde les captures (avec `KN_TOUT_APP`, celles de toute l'app, dont les défauts sont
    /// alors écrits).
    #[test]
    fn everything_at_once_fits() {
        let mut bad = Vec::new();
        let keep = std::env::var_os("KN_TOUT").map(std::path::PathBuf::from);
        for en in [false, true] {
            crate::i18n::force_english(en);
            let lang = if en { "en" } else { "fr" };
            let dir = keep.as_ref().map(|d| d.join(lang)).unwrap_or_default();
            if keep.is_some() {
                let _ = std::fs::create_dir_all(&dir);
            }
            if keep.is_some() && std::env::var_os("KN_TOUT_APP").is_some() {
                run(&dir, lang);
            } else {
                // Les tailles visées, et les écrans les plus étroits que l'échelle permet (`ui_scale`).
                let sizes = [("bureau", Layout::Desktop, 1280, 800), ("bureau-etroit", Layout::Desktop, 960, 600), ("deck", Layout::Handheld, 1280, 800), ("deck-etroit", Layout::Handheld, 1100, 825), ("salon", Layout::Tv, 1920, 1080), ("salon-etroit", Layout::Tv, 1700, 1275)];
                for (prefix, layout, w, h) in sizes {
                    let mut cv = Canvas::new();
                    // Sans captures à garder, dessiné en tout petit : les mesures sont les mêmes, bien plus vite.
                    let k = if keep.is_some() { 1.0 } else { 0.1 };
                    cv.resize((w as f32 * k) as u32, (h as f32 * k) as u32, k);
                    full_shots(en, layout, &mut cv, &demo_image(3), &dir, prefix);
                }
            }
            crate::i18n::set_english(false);
            for (name, defects) in ui::mesure::releves() {
                bad.extend(defects.into_iter().map(|d| format!("{lang} {name} : {d}")));
            }
        }
        assert!(bad.is_empty(), "{} défauts :\n{}", bad.len(), bad.join("\n"));
    }

    /// Réglages à la manette : la rubrique la plus longue (Image : PyroWave, HDR, batterie) défile avec le focus, jusqu'à
    /// sa dernière ligne, jamais sous la légende ni sous l'en-tête ; remonter la ramène en haut.
    #[test]
    fn console_settings_follow_the_focus() {
        for (layout, w, h) in [(Layout::Handheld, 1280, 800), (Layout::Handheld, 1100, 825), (Layout::Tv, 1920, 1080), (Layout::Tv, 1700, 1275)] {
            for en in [false, true] {
                crate::i18n::force_english(en);
                let mut app = demo(en, layout);
                app.machine.pyrowave = true;
                app.screen_hdr = Some(crate::hdr::Luminance { max: 600.0, full_frame: 350.0, min: 0.005, sdr_white: 203.0 });
                app.live.get_mut("a").unwrap().hdr = Some(crate::app::StationHdr::Available);
                let host = app.store.host_mut("a").unwrap();
                host.pyrowave = true;
                host.settings.codec = "pyrowave".into();
                let mut cv = Canvas::new();
                cv.resize(w, h, 1.0);
                app.open_host_section(Section::Picture, Screen::Home);
                let last = *app.rows(Section::Picture).iter().rev().find(|r| r.enabled).map(|r| &r.setting).unwrap();
                let mut seen_last = false;
                app.hits = ui::draw(&app, &mut cv);
                app.nav(Nav::Right);
                for n in std::iter::repeat_n(Nav::Down, 30).chain(std::iter::repeat_n(Nav::Up, 30)) {
                    app.nav(n);
                    app.hits = ui::draw(&app, &mut cv);
                    let (top, bottom) = (56.0 * ui::unit(layout), cv.h - 56.0 * ui::unit(layout));
                    let r = app.hits.iter().find(|(t, _)| *t == app.focus).expect("le focus est à l'écran").1;
                    assert!(r.y >= top && r.y + r.h <= bottom + 0.5, "{layout:?} {en} : {:?} caché ({r:?})", app.focus);
                    seen_last |= app.focus == Target::Setting(last);
                }
                assert!(seen_last, "{layout:?} {en} : {last:?} atteinte");
                assert!(app.scroll < 1.0, "{layout:?} {en} : revenue en haut ({})", app.scroll);
            }
        }
    }

    /// La rangée la plus large de l'accueil (docs/link-ui.md, « Principes ») : « Se connecter », les quatre profils
    /// avec Auto et « Personnalisé », la puce HDR, « Réglages » et « Regarder », en anglais et en français, à chaque
    /// interface et dans la fenêtre la plus étroite du bureau (960 × 600) : chaque bouton est entier dans l'écran, sans
    /// chevauchement ; sans compte, avec le bandeau de la mise à jour de la Station, puis celui du compte, aussi.
    #[test]
    fn widest_home_row_fits() {
        use crate::app::StationHdr;
        for en in [true, false] {
            // Plus les écrans les plus étroits que l'échelle permet (`ui_scale` : 1100 points au Deck, 1700 au salon, en 4:3).
            for (layout, w, h) in sizes().into_iter().chain([(Layout::Handheld, 1100.0, 825.0), (Layout::Tv, 1700.0, 1275.0)]) {
                crate::i18n::force_english(en);
                let what = |s: &str| format!("{s} {layout:?} {w}×{h} {en}");
                let widest = |app: &mut App, id: &str| {
                    app.screen_hdr = Some(crate::hdr::Luminance { max: 600.0, full_frame: 350.0, min: 0.005, sdr_white: 203.0 });
                    app.live.entry(id.to_string()).or_default().hdr = Some(StationHdr::Available);
                    let hst = app.store.host_mut(id).expect("ordinateur");
                    hst.settings.profile = Profile::Auto;
                    hst.settings.mbps = 30;
                };
                let mut cv = Canvas::new();
                cv.resize(w as u32, h as u32, 1.0);
                // Avec un compte : « Regarder » à côté de « Réglages ».
                let mut app = with_account(en, layout);
                let id = app.store.account_hosts[0].id.clone();
                app.store.selected = Some(id.clone());
                set_rights(&mut app, &["session", "view"]);
                widest(&mut app, &id);
                app.go(Screen::Home);
                let hits = ui::draw(&app, &mut cv);
                fits(&hits, w, h, &what("rangée avec compte"));
                for t in [Target::Connect, Target::Chip(Profile::Auto), Target::CustomChip, Target::HdrChip, Target::HostSettings, Target::Watch] {
                    assert!(hits.iter().any(|(x, _)| *x == t), "{} : {t:?} manque", what("rangée avec compte"));
                }
                // Sur deux lignes, la flèche bas mène de « Se connecter » à la seconde ligne, même avec le bandeau
                // de la mise à jour dessous.
                let rect = |t: Target| hits.iter().find(|(x, _)| *x == t).unwrap().1;
                if rect(Target::HostSettings).y >= rect(Target::Connect).y + rect(Target::Connect).h {
                    app.live.entry(id.clone()).or_default().offer.banner = crate::station_offer::OfferBanner::Update("0.11.3".into());
                    app.hits = ui::draw(&app, &mut cv);
                    fits(&app.hits, w, h, &what("deux lignes et mise à jour"));
                    app.focus = Target::Connect;
                    app.nav(Nav::Down);
                    assert!(matches!(app.focus, Target::Chip(_) | Target::CustomChip | Target::HdrChip | Target::HostSettings | Target::Watch), "{} : {:?}", what("flèche bas"), app.focus);
                }
                // Sans compte, après un appairage : la mise à jour de la Station, puis le bandeau du compte.
                let mut app = one_computer(en, layout);
                let hst = app.store.hosts.remove(0);
                let id = app.paired(hst);
                app.go(Screen::Home);
                widest(&mut app, &id);
                let hits = ui::draw(&app, &mut cv);
                fits(&hits, w, h, &what("rangée sans compte"));
                app.live.entry(id.clone()).or_default().offer.banner = crate::station_offer::OfferBanner::Update("0.11.3".into());
                let hits = ui::draw(&app, &mut cv);
                fits(&hits, w, h, &what("rangée et mise à jour"));
                for t in [Target::Connect, Target::CustomChip, Target::HdrChip, Target::HostSettings, Target::OfferUpdate] {
                    assert!(hits.iter().any(|(x, _)| *x == t), "{} : {t:?} manque", what("rangée et mise à jour"));
                }
            }
        }
    }

    /// L'accueil en trois écrans, l'accueil sans compte (bouton, carte, bandeau après un appairage, bandeau de la
    /// mise à jour) et « Hors de chez vous ? » : tout tient sans chevauchement, en français et en anglais, dans chaque
    /// interface et dans la fenêtre la plus petite du bureau (les boutons, d'une ligne, ne sortent pas de l'écran).
    #[test]
    fn welcome_and_account_hints_fit() {
        for en in [false, true] {
            for (layout, w, h) in sizes() {
                crate::i18n::force_english(en);
                let mut cv = Canvas::new();
                cv.resize(w as u32, h as u32, 1.0);
                let what = |s: &str| format!("{s} {layout:?} {w}×{h} {en}");
                let mut app = empty(en, layout);
                app.found = super::demo(en, layout).found;
                app.home_or_welcome();
                assert_eq!(app.screen, Screen::Welcome);
                fits(&ui::draw(&app, &mut cv), w, h, &what("écran 1"));
                app.activate(Target::WelcomeNext);
                if app.sign_in_by_code() {
                    let attempt = app.accounts.flow.attempt;
                    app.account_code(attempt, Ok(kn_code()));
                }
                let hits = ui::draw(&app, &mut cv);
                fits(&hits, w, h, &what("écran 2"));
                assert!(hits.iter().any(|(t, _)| *t == Target::WelcomeNoAccount));
                app.activate(Target::WelcomeNoAccount);
                let hits = ui::draw(&app, &mut cv);
                fits(&hits, w, h, &what("écran 3"));
                assert!(hits.iter().any(|(t, _)| *t == Target::WelcomeFound(0)) && hits.iter().any(|(t, _)| *t == Target::WelcomeJoin));
                // Sans compte, après un appairage : bouton, carte, bandeau ; puis la mise à jour de la Station d'abord.
                let mut app = one_computer(en, layout);
                let hst = app.store.hosts.remove(0);
                let id = app.paired(hst);
                app.go(Screen::Home);
                let hits = ui::draw(&app, &mut cv);
                fits(&hits, w, h, &what("sans compte"));
                // La fenêtre la plus étroite (trois places : l'ordinateur, celui du réseau, l'ajout) n'a pas de place libre pour la carte.
                let narrow = layout == Layout::Desktop && w < 1000.0;
                assert_eq!(hits.iter().any(|(x, _)| *x == Target::CardSignIn), !narrow, "{}", what("carte"));
                for t in [Target::AccountTop] {
                    assert!(hits.iter().any(|(x, _)| *x == t), "{} : {t:?}", what("sans compte"));
                }
                if layout != Layout::Desktop || h >= 800.0 {
                    assert!(hits.iter().any(|(x, _)| *x == Target::PairedSignIn), "{}", what("bandeau"));
                }
                app.live.entry(id.clone()).or_default().offer.banner = crate::station_offer::OfferBanner::Update("0.11.3".into());
                let hits = ui::draw(&app, &mut cv);
                fits(&hits, w, h, &what("mise à jour d'abord"));
                assert!(hits.iter().any(|(x, _)| *x == Target::OfferUpdate) && !hits.iter().any(|(x, _)| *x == Target::PairedSignIn));
                assert!(hits.iter().any(|(x, _)| *x == Target::AccountTop) && (narrow || hits.iter().any(|(x, _)| *x == Target::CardSignIn)));
                app.live.entry(id.clone()).or_default().offer.banner = crate::station_offer::OfferBanner::None;
                // Hors de chez vous.
                app.live.entry(id.clone()).or_default().online = Online::Offline;
                app.activate(Target::Retry);
                let hits = ui::draw(&app, &mut cv);
                fits(&hits, w, h, &what("hors de chez vous"));
                assert!(hits.iter().any(|(t, _)| *t == Target::AwaySignIn));
            }
        }
    }

    /// Sans ordinateur : « Connecter un compte » a le focus, avec « Ajouter » et « Rejoindre avec un
    /// code » ; tout tient, en français et en anglais, dans la fenêtre la plus basse du bureau aussi.
    #[test]
    fn empty_home_offers_an_account() {
        for en in [false, true] {
            for (layout, w, h) in sizes() {
                crate::i18n::force_english(en);
                let mut app = empty(en, layout);
                let mut cv = Canvas::new();
                cv.resize(w as u32, h as u32, 1.0);
                app.go(Screen::Home);
                assert_eq!(app.focus, Target::AccountSignIn);
                let hits = ui::draw(&app, &mut cv);
                let signin = hits.iter().find(|(t, _)| *t == Target::AccountSignIn).expect("se connecter").1;
                // Les boutons de toujours sont sous le bouton du compte (et la rangée des cartes, plus bas).
                for t in [Target::AddCard, Target::JoinCard] {
                    let r = hits.iter().find(|(x, _)| *x == t).expect("bouton de toujours").1;
                    assert!(r.y > signin.y + signin.h, "{layout:?} {en} : {t:?} sous le compte");
                }
                let cards_top = hits.iter().filter(|(t, _)| *t == Target::AddCard).map(|(_, r)| r.y).fold(0.0f32, f32::max);
                let welcome_bottom = hits.iter().filter(|(t, _)| *t == Target::JoinCard).map(|(_, r)| r.y + r.h).fold(f32::MAX, f32::min);
                assert!(welcome_bottom <= cards_top, "{layout:?} {w}×{h} {en} : l'accueil vide touche la rangée");
                fits(&hits, w, h, &format!("accueil vide {layout:?} {w}×{h}"));
                app.hits = hits;
                let acts = app.nav(Nav::Ok);
                assert!(matches!(acts.first(), Some(crate::app::Action::AccountCode { .. } | crate::app::Action::AccountBrowser { .. })));
            }
        }
    }

    /// L'écran du code : les trois étapes, le code, son QR code, l'attente, le relais ; « Un autre relais… » et
    /// « Retour » à la manette ; refusé, « Nouveau code ». Tout tient au Deck et au salon.
    #[test]
    fn code_screen() {
        for (layout, w, h) in [(Layout::Handheld, 1280.0, 800.0), (Layout::Tv, 1920.0, 1080.0)] {
            crate::i18n::force_english(false);
            let mut app = empty(false, layout);
            let mut cv = Canvas::new();
            cv.resize(w as u32, h as u32, 1.0);
            app.go(Screen::Home);
            app.activate(Target::AccountSignIn);
            let attempt = app.accounts.flow.attempt;
            app.account_code(attempt, Ok(kn_code()));
            let hits = ui::draw(&app, &mut cv);
            fits(&hits, w, h, &format!("code {layout:?}"));
            for t in [Target::AccountOtherRelay, Target::AccountBack] {
                assert!(hits.iter().any(|(x, _)| *x == t), "{layout:?} : {t:?}");
            }
            assert_eq!(app.focus, Target::AccountBack);
            // Le QR code : des modules sombres sur une carte claire, à droite.
            let mut dark = 0;
            for x in (w as u32 * 3 / 4)..(w as u32 - 60) {
                if let Some(p) = cv.pix.pixel(x, (h * 0.3) as u32) {
                    dark += (p.red() < 40) as usize;
                }
            }
            assert!(dark > 10, "{layout:?} : le QR code");
            app.account_signed_in(attempt, Err(crate::accounts::SignInFail::Denied));
            let hits = ui::draw(&app, &mut cv);
            assert!(hits.iter().any(|(t, _)| *t == Target::AccountNewCode));
            fits(&hits, w, h, &format!("refusé {layout:?}"));
            // Un autre relais : le champ, le pavé d'une adresse (point, deux-points), « Continuer ».
            app.activate(Target::AccountOtherRelay);
            let hits = ui::draw(&app, &mut cv);
            for t in [Target::AccountRelayField, Target::AccountRelayGo, Target::AccountRelayCancel, Target::Key('.'), Target::Key(':'), Target::KeyErase] {
                assert!(hits.iter().any(|(x, _)| *x == t), "{layout:?} : {t:?}");
            }
            fits(&hits, w, h, &format!("autre relais {layout:?}"));
            app.activate(Target::Key('a'));
            app.activate(Target::Key('.'));
            assert_eq!(app.accounts.flow.field, "a.");
        }
    }

    /// Le bouton du compte avec un compte : son nom, et son menu (deux comptes) qui tient dans chaque fenêtre, sous le
    /// bouton ; « Un autre relais » avec l'état le plus long (sans comptes, avec l'aide) tient aussi.
    #[test]
    fn account_menu_and_relay_check_fit() {
        for en in [false, true] {
            for (layout, w, h) in sizes() {
                crate::i18n::force_english(en);
                let mut app = with_account(en, layout);
                app.store.put_account(crate::model::KnAccount { relay: "relais.exemple.org:9443".into(), token: "t".into(), account: crate::model::KnUser { id: "acc_hugo".into(), name: "Hugo Bernard".into(), email: "hugo@exemple.org".into() }, ..Default::default() });
                let mut cv = Canvas::new();
                cv.resize(w as u32, h as u32, 1.0);
                app.go(Screen::Home);
                let hits = ui::draw(&app, &mut cv);
                let top = hits.iter().find(|(t, _)| *t == Target::AccountTop).expect("bouton du compte").1;
                app.hits = hits;
                app.activate(Target::AccountTop);
                let hits = ui::draw(&app, &mut cv);
                let what = format!("menu du compte {layout:?} {w}×{h} {en}");
                fits(&hits, w, h, &what);
                for i in 0..2u8 {
                    for t in [Target::AccountMenuSwitch(i), Target::AccountMenuManage(i), Target::AccountMenuSignOut(i)] {
                        let r = hits.iter().find(|(x, _)| *x == t).unwrap_or_else(|| panic!("{what} : {t:?}")).1;
                        assert!(r.y >= top.y + top.h || h < 700.0, "{what} : sous le bouton");
                    }
                }
                assert!(!hits.iter().any(|(t, _)| *t == Target::Connect), "{what} : seules ses lignes se choisissent");
                app.hits = hits;
                app.nav(Nav::Down);
                assert_eq!(app.focus, Target::AccountMenuManage(0), "{what}");
                // « Un autre relais », sans comptes : l'état et l'aide.
                let mut app = empty(en, layout);
                app.go(Screen::Home);
                app.activate(Target::AccountSignIn);
                app.activate(Target::AccountOtherRelay);
                for c in "relais.exemple.org:9443".chars() {
                    app.nav(Nav::Char(c));
                }
                app.accounts.flow.check_at = None;
                app.accounts.flow.check = crate::accounts::RelayCheck::Reached(crate::accounts::RelayProbeUi {
                    accounts: false,
                    approval: false,
                    status: "Relay reached · version 0.11.11 · no accounts".into(),
                    help: Some("Ce relais n'a pas de comptes KyberNow. Vos ordinateurs s'en servent par leur Station (Admin › Hors de chez vous).".into()),
                });
                let hits = ui::draw(&app, &mut cv);
                fits(&hits, w, h, &format!("autre relais vérifié {layout:?} {w}×{h} {en}"));
                assert!(hits.iter().any(|(t, _)| *t == Target::AccountRelayGo));
            }
        }
    }

    /// Relais privé (appareils approuvés) : « Demander l'accès » à la place de « Continuer », sous l'aide ; il s'atteint
    /// aux flèches depuis le champ (et depuis le pavé au salon), A l'envoie ; l'attente de l'accord du gestionnaire, puis
    /// le refus, tiennent à chaque taille, en français et en anglais, et le focus reste sur le bouton (inactif).
    #[test]
    fn private_relay_request_access_fits() {
        for en in [false, true] {
            for (layout, w, h) in sizes() {
                crate::i18n::force_english(en);
                let what = format!("relais privé {layout:?} {w}×{h} {en}");
                let mut app = empty(en, layout);
                let mut cv = Canvas::new();
                cv.resize(w as u32, h as u32, 1.0);
                app.go(Screen::Home);
                app.activate(Target::AccountSignIn);
                app.activate(Target::AccountOtherRelay);
                for c in "relais.exemple.org:9443".chars() {
                    app.nav(Nav::Char(c));
                }
                app.accounts.flow.check_at = None;
                app.accounts.flow.check = crate::accounts::RelayCheck::Reached(private_relay_probe());
                let hits = ui::draw(&app, &mut cv);
                fits(&hits, w, h, &what);
                let go = hits.iter().find(|(t, _)| *t == Target::AccountRelayGo).unwrap_or_else(|| panic!("{what} : Demander l'accès")).1;
                let field = hits.iter().find(|(t, _)| *t == Target::AccountRelayField).expect("champ").1;
                assert!(go.y > field.y + field.h, "{what} : sous le champ et l'aide");
                // Aux flèches : du champ (et, au salon, d'une touche du pavé, par le champ) jusqu'au bouton.
                app.hits = hits;
                app.focus = if layout.console() { Target::Key('a') } else { Target::AccountRelayField };
                for _ in 0..12 {
                    if app.focus == Target::AccountRelayGo {
                        break;
                    }
                    // « Annuler », à droite du bouton : à gauche.
                    let n = if matches!(app.focus, Target::Key(_) | Target::KeyErase | Target::AccountRelayCancel) { Nav::Left } else { Nav::Down };
                    app.nav(n);
                }
                assert_eq!(app.focus, Target::AccountRelayGo, "{what} : aux flèches");
                let acts = app.nav(Nav::Ok);
                assert!(matches!(&acts[..], [crate::app::Action::AccountRequestAccess { relay, .. }] if relay == "relais.exemple.org:9443"), "{what} : {acts:?}");
                let hits = ui::draw(&app, &mut cv);
                fits(&hits, w, h, &format!("{what} (envoi)"));
                assert!(hits.iter().any(|(t, _)| *t == app.focus), "{what} : le focus reste sur le bouton");
                access_pending(&mut app);
                let hits = ui::draw(&app, &mut cv);
                fits(&hits, w, h, &format!("{what} (attente)"));
                assert!(hits.iter().any(|(t, _)| *t == app.focus), "{what} : le focus reste sur le bouton");
                assert!(!app.access_can_request());
                let (attempt, seq) = (app.accounts.flow.attempt, app.accounts.flow.access_seq);
                let denied = crate::accounts::AccessRequestUi { relay: "relais.exemple.org:9443".into(), code: "KQ7M-4XPA".into(), status: "denied".into() };
                app.account_access(attempt, seq, Ok((denied, crate::i18n::core_text("relay.approval_denied", &[]))));
                let hits = ui::draw(&app, &mut cv);
                fits(&hits, w, h, &format!("{what} (refusé)"));
            }
        }
    }

    /// Au bureau : « Connexion au compte… » pendant que la page du relais est ouverte, le relais d'abord pour
    /// « Un autre relais… » ; tout tient dans la fenêtre la plus étroite.
    #[test]
    fn desktop_sign_in_screens() {
        for (w, h) in [(1280.0, 800.0), (960.0, 600.0)] {
            crate::i18n::force_english(false);
            let mut app = empty(false, Layout::Desktop);
            let mut cv = Canvas::new();
            cv.resize(w as u32, h as u32, 1.0);
            app.go(Screen::Home);
            app.activate(Target::AccountSignIn);
            let hits = ui::draw(&app, &mut cv);
            fits(&hits, w, h, "page du relais");
            app.back();
            app.open_settings(true, Screen::Home);
            app.account_choose(Setting::AccountOtherRelay);
            let hits = ui::draw(&app, &mut cv);
            assert!(hits.iter().any(|(t, _)| *t == Target::AccountRelayDefault) && hits.iter().any(|(t, _)| *t == Target::AccountOtherRelay));
            fits(&hits, w, h, "relais d'abord");
        }
    }

    /// Avec un compte : ses ordinateurs à l'accueil, chacun une fois, avec la pastille d'origine sur sa carte ; sans
    /// compte, pas de pastille.
    #[test]
    fn account_computers_have_their_badge() {
        crate::i18n::force_english(false);
        let mut app = with_account(false, Layout::Desktop);
        let mut cv = Canvas::new();
        cv.resize(1280, 800, 1.0);
        app.go(Screen::Home);
        let hits = ui::draw(&app, &mut cv);
        assert_eq!(hits.iter().filter(|(t, _)| matches!(t, Target::Host(_))).count(), 3);
        assert_eq!(app.origin("a"), Some("Appairé"));
        let id = app.store.account_hosts[1].id.clone();
        assert_eq!(app.origin(&id), Some("Ouvert par Hugo"));
        app.store.forget_account(&kn_lea().key());
        assert_eq!(app.store.hosts.len(), 1, "l'appairé reste");
        assert_eq!(app.origin("a"), None);
    }

    /// Regarder, sur l'accueil (docs/link-ui.md, « Droit « Regarder » seul ») : le droit seul fait du bouton principal
    /// « Regarder » (A aussi) ; avec « Ouvrir le bureau », « Se connecter » reste et « Regarder » est à côté ; sans le
    /// droit, rien. Une demande en cours n'est pas refaite ; un refus vient en avis ; un ordinateur déjà regardé passe
    /// devant. Tout tient, à chaque interface.
    #[test]
    fn watch_from_the_home_card() {
        crate::i18n::force_english(false);
        for (layout, w, h) in sizes() {
            let mut app = with_account(false, layout);
            let mut cv = Canvas::new();
            cv.resize(w as u32, h as u32, 1.0);
            let host = app.store.account_hosts[0].id.clone();
            app.store.selected = Some(host.clone());
            app.go(Screen::Home);
            // Sans le droit : ni « Regarder », ni rien à demander.
            assert!(!app.host_can_watch(&host));
            assert_eq!(crate::ui::home_main_label(&app, app.selected().unwrap()), "Se connecter");
            assert!(app.activate(Target::Watch).is_empty());
            // Le droit seul : « Regarder » à la place de « Se connecter ».
            set_rights(&mut app, &["view"]);
            assert!(app.host_watch_only(&host) && !app.watch_in_menu(&host));
            assert_eq!(crate::ui::home_main_label(&app, app.selected().unwrap()), "Regarder");
            let hits = ui::draw(&app, &mut cv);
            assert!(hits.iter().any(|(t, _)| *t == Target::Connect) && !hits.iter().any(|(t, _)| *t == Target::Watch), "{layout:?}");
            assert_eq!(app.activate(Target::Connect), vec![crate::app::Action::Watch { host: host.clone() }]);
            assert!(app.activate(Target::Connect).is_empty(), "une demande à la fois");
            assert_eq!(crate::ui::home_main_label(&app, app.selected().unwrap()), "Regarder…");
            app.watch_failed(&host, "Atelier est prêté en ce moment.".into());
            assert_eq!(app.toast.as_ref().map(|t| t.0.as_str()), Some("Atelier est prêté en ce moment."));
            assert!(app.watch_pending.is_none());
            // Une réponse arrivée après coup (autre demande) : rien n'est dit.
            app.toast = None;
            app.watch_failed(&host, "tard".into());
            assert!(app.toast.is_none());
            // Les deux droits : « Se connecter », et « Regarder » à côté, dans la fenêtre.
            set_rights(&mut app, &["session", "view"]);
            assert_eq!(crate::ui::home_main_label(&app, app.selected().unwrap()), "Se connecter");
            assert!(matches!(app.activate(Target::Connect).as_slice(), [crate::app::Action::Connect { .. }]));
            let hits = ui::draw(&app, &mut cv);
            let r = hits.iter().find(|(t, _)| *t == Target::Watch).unwrap_or_else(|| panic!("{layout:?} : « Regarder » manque")).1;
            assert!(r.x >= 0.0 && r.x + r.w <= w && r.y + r.h <= h, "{layout:?} : « Regarder » sort de la fenêtre : {r:?}");
            assert_eq!(app.activate(Target::Watch), vec![crate::app::Action::Watch { host: host.clone() }]);
            app.watch_answered(&host);
            // Déjà regardé : « Regarder » ramène la session.
            app.open_session(watch_session(&app));
            assert_eq!(app.watch_session(&host), Some(1));
            assert_eq!(app.activate(Target::Watch), vec![crate::app::Action::ShowSession(1)]);
        }
    }

    /// Regarder, en session (docs/link-ui.md, « Regarder, barre ») : la barre d'un invité, « Arrêter de regarder » à la
    /// place de « Quitter le partage », « Écran » et sa liste avec plusieurs écrans (l'écran regardé coché) ; un autre
    /// écran se demande, le même non ; un seul écran : pas d'« Écran ». À la manette, la tuile « Écran » ouvre la
    /// liste, B revient au menu.
    #[test]
    fn watch_session_bar_and_menu() {
        crate::i18n::force_english(false);
        let mut app = with_account(false, Layout::Desktop);
        let mut cv = Canvas::new();
        cv.resize(960, 600, 1.0);
        let mut s = watch_session(&app);
        assert_eq!(s.name, "Regarder Atelier");
        assert_eq!(s.leave_label(), "Arrêter de regarder");
        assert_eq!(guest_session(ShareRole::Spectator).leave_label(), "Quitter le partage");
        s.bar = true;
        app.set_session(Some(s));
        app.screen = Screen::Session;
        let hits = ui::draw(&app, &mut cv);
        for t in [Target::BarScreen, Target::BarQuality, Target::BarQuit] {
            let r = hits.iter().find(|(h, _)| *h == t).unwrap_or_else(|| panic!("{t:?} manque")).1;
            assert!(r.x >= 0.0 && r.x + r.w <= 960.0, "{t:?} sort de la fenêtre : {r:?}");
        }
        assert!(app.activate(Target::BarScreen).is_empty());
        assert_eq!(app.session().unwrap().bar_menu, Some(BarMenu::Screen));
        let items = crate::ui::watch_screen_items(app.session().unwrap());
        assert_eq!(items.iter().map(|i| (i.0, i.3)).collect::<Vec<_>>(), vec![(Target::ScreenPick(7), true), (Target::ScreenPick(8), false)]);
        let hits = ui::draw(&app, &mut cv);
        assert!(hits.iter().any(|(t, _)| *t == Target::ScreenPick(8)));
        assert!(app.activate(Target::ScreenPick(7)).is_empty(), "l'écran déjà regardé ne demande rien");
        assert_eq!(app.activate(Target::ScreenPick(8)), vec![crate::app::Action::WatchScreen(1, 8)]);
        assert_eq!(app.session().unwrap().watch().unwrap().display, 8);
        assert_eq!(app.session().unwrap().bar_menu, None);
        // Le cœur dit un autre écran (un autre spectateur l'a changé) : la coche suit.
        app.watch_display(1, Some(7));
        assert_eq!(app.session().unwrap().watch().unwrap().display, 7);
        // Un seul écran : pas d'« Écran ».
        let mut one = watch_session(&app);
        one.bar = true;
        if let Some(w) = one.guest.as_mut().and_then(|g| g.watch.as_mut()) {
            w.menu = false;
        }
        app.set_session(Some(one));
        let hits = ui::draw(&app, &mut cv);
        assert!(!hits.iter().any(|(t, _)| *t == Target::BarScreen));

        // À la manette.
        let mut app = with_account(false, Layout::Handheld);
        cv.resize(1280, 800, 1.0);
        let mut s = watch_session(&app);
        s.menu = true;
        app.set_session(Some(s));
        app.screen = Screen::Session;
        let hits = ui::draw(&app, &mut cv);
        assert!(hits.iter().any(|(t, _)| *t == Target::Menu(MenuItem::Screen)));
        app.activate(Target::Menu(MenuItem::Screen));
        let s = app.session().unwrap();
        assert!(s.watch_panel && !s.menu);
        assert_eq!(app.focus, Target::ScreenPick(7));
        let hits = ui::draw(&app, &mut cv);
        assert!(hits.iter().any(|(t, _)| *t == Target::ScreenPick(8)));
        app.back();
        let s = app.session().unwrap();
        assert!(!s.watch_panel && s.menu, "B revient au menu");
        assert_eq!(app.focus, Target::Menu(MenuItem::Screen));
        app.activate(Target::Menu(MenuItem::Screen));
        assert_eq!(app.activate(Target::ScreenPick(8)), vec![crate::app::Action::WatchScreen(1, 8)]);
        assert!(!app.session().unwrap().watch_panel && !app.session().unwrap().menu, "le choix revient à l'image");
    }

    /// Réglages de l'app › Comptes, et la confirmation de « Se déconnecter » : tout tient.
    #[test]
    fn accounts_settings_fit() {
        for (layout, w, h) in sizes() {
            crate::i18n::force_english(false);
            let mut app = with_account(false, layout);
            let mut cv = Canvas::new();
            cv.resize(w as u32, h as u32, 1.0);
            app.open_settings(true, Screen::Home);
            app.section = crate::app::APP_SECTIONS.iter().position(|s| *s == Section::Accounts).unwrap();
            let hits = ui::draw(&app, &mut cv);
            for t in [Setting::AccountManage(0), Setting::AccountSignOut(0), Setting::AccountAdd] {
                assert!(hits.iter().any(|(x, _)| *x == Target::Setting(t)), "{layout:?} : {t:?}");
            }
            app.account_choose(Setting::AccountSignOut(0));
            let hits = ui::draw(&app, &mut cv);
            assert!(hits.iter().any(|(t, _)| *t == Target::ConfirmYes));
            fits(&hits, w, h, &format!("se déconnecter {layout:?}"));
        }
    }

    /// À la manette, les réglages s'atteignent par Y, et l'accueil par B.
    #[test]
    fn console_navigation() {
        let mut app = demo(false, Layout::Handheld);
        let mut cv = Canvas::new();
        cv.resize(1280, 800, 1.0);
        app.go(Screen::Home);
        app.hits = ui::draw(&app, &mut cv);
        assert_eq!(app.focus, Target::Connect);
        app.nav(Nav::Options);
        assert_eq!((app.screen, app.settings_global), (Screen::Settings, false));
        app.hits = ui::draw(&app, &mut cv);
        app.nav(Nav::Ok);
        app.hits = ui::draw(&app, &mut cv);
        assert!(matches!(app.focus, Target::Setting(_)));
        app.nav(Nav::Back);
        app.nav(Nav::Back);
        assert_eq!(app.screen, Screen::Home);
        // ‹ › sur « Se connecter » changent d'ordinateur.
        app.hits = ui::draw(&app, &mut cv);
        app.nav(Nav::Right);
        assert_eq!(app.selected().unwrap().id, "b");
    }

    /// Au Deck et au salon, « Réglages » se voit sur l'accueil : le toucher et la souris l'ouvrent.
    #[test]
    fn console_settings_target() {
        for layout in [Layout::Handheld, Layout::Tv] {
            let mut app = demo(false, layout);
            let mut cv = Canvas::new();
            cv.resize(if layout == Layout::Tv { 1920 } else { 1280 }, if layout == Layout::Tv { 1080 } else { 800 }, 1.0);
            app.go(Screen::Home);
            app.hits = ui::draw(&app, &mut cv);
            let (_, r) = *app.hits.iter().find(|(t, _)| *t == Target::HostSettings).expect("Réglages sur l'accueil");
            app.pointer_click(r.x + 4.0, r.y + 4.0);
            assert_eq!((app.screen, app.settings_global), (Screen::Settings, false));
        }
    }

    /// Dès la première image, rien par-dessus : ni passage, ni capsule.
    #[test]
    fn picture_alone() {
        let mut app = demo(false, Layout::Handheld);
        let mut cv = Canvas::new();
        cv.resize(1280, 800, 1.0);
        let mut s = session(&app);
        s.menu = false;
        s.opened_at = Some(Instant::now() - Duration::from_millis(50));
        app.set_session(Some(s));
        app.screen = Screen::Session;
        assert!(!ui::session_overlay_visible(&app));
        ui::draw(&app, &mut cv);
        assert_eq!(cv.pix.pixel(200, 400).unwrap().alpha(), 0);
    }

    /// Une session à l'image : barre fermée, menus fermés, souris du bureau.
    fn streaming(layout: Layout) -> (App, Canvas) {
        // Les captures en anglais des autres tests changent la langue de tous les fils : celui de cet essai reste en
        // français (les largeurs de la barre en dépendent).
        crate::i18n::force_english(false);
        let mut app = demo(false, layout);
        let mut cv = Canvas::new();
        cv.resize(1280, 800, 1.0);
        let mut s = session(&app);
        s.menu = false;
        s.relative = false;
        s.opened_at = Some(Instant::now() - Duration::from_secs(30));
        app.set_session(Some(s));
        app.screen = Screen::Session;
        (app, cv)
    }

    /// Le trajet d'une image : au bureau et au Deck, chaque étape a sa ligne sous le pointeur (son aide), dans
    /// l'ordre, et rien hors du panneau ni panneau fermé ; au salon, pas d'aide. Le panneau tient dans la fenêtre la
    /// plus basse (960 × 600) et la rangée du salon dans son écran, avec et sans mesures de l'ordinateur.
    #[test]
    fn frame_path_rows_and_sizes() {
        let rows = |app: &App, ux: f32| {
            let s = app.session().unwrap();
            let mut seen: Vec<usize> = Vec::new();
            for uy in 0..800 {
                if let Some(i) = ui::stats_stage_at(app, s, ux, uy as f32)
                    && seen.last() != Some(&i)
                {
                    seen.push(i);
                }
            }
            seen
        };
        for layout in [Layout::Desktop, Layout::Handheld, Layout::Tv] {
            let (mut app, _) = streaming(layout);
            assert!(rows(&app, 100.0).is_empty(), "statistiques fermées");
            app.session_mut().unwrap().show_stats = true;
            if layout == Layout::Tv {
                assert!(rows(&app, 100.0).is_empty(), "pas d'aide au salon");
            } else {
                assert_eq!(rows(&app, 100.0), vec![0, 1, 2, 3, 4, 5]);
                assert!(rows(&app, 700.0).is_empty(), "hors du panneau");
            }
            for local in [false, true] {
                if local && let Some(st) = app.session_mut().unwrap().stats.as_mut() {
                    st.stages = Stats::stages(None, Some((1.4, 2.1)));
                    st.hdr = true;
                }
                let mut cv = Canvas::new();
                let (w, h) = if layout == Layout::Tv { (1920, 1080) } else { (960, 600) };
                cv.resize(w, h, 1.0);
                ui::draw(&app, &mut cv);
                // Sous le panneau (bureau, Deck) et à droite de la rangée (salon), l'image reste visible.
                assert_eq!(cv.pix.pixel(100, h - 8).unwrap().alpha(), 0, "{layout:?}");
                assert_eq!(cv.pix.pixel(w - 8, 100).unwrap().alpha(), 0, "{layout:?}");
            }
        }
    }

    /// Au bureau, à la souris du bureau, barre fermée : un trait de 220 × 3 points,
    /// centré contre le bord haut, seul par-dessus l'image (un bandeau, rien à
    /// chaque seconde). Ni en souris des jeux, ni au Deck, ni au salon, ni barre ouverte.
    #[test]
    fn bar_hint_only_on_desktop_mouse() {
        let (mut app, mut cv) = streaming(Layout::Desktop);
        assert!(ui::session_overlay_visible(&app) && ui::session_hint_only(&app));
        app.hits = ui::draw(&app, &mut cv);
        assert!(app.hits.is_empty());
        let alpha = |cv: &Canvas, x: u32, y: u32| cv.pix.pixel(x, y).unwrap().alpha();
        assert!((80..=95).contains(&alpha(&cv, 640, 1)), "capsule blanche à 35 %");
        assert_eq!(alpha(&cv, 640 - 112, 1), 0);
        assert_eq!(alpha(&cv, 640 + 112, 1), 0);
        assert_eq!(alpha(&cv, 640, 4), 0);
        assert_eq!(alpha(&cv, 200, 400), 0);

        // Barre ouverte : la barre à la place du trait, l'interface entière.
        app.session_mut().unwrap().bar = true;
        assert!(ui::session_overlay_visible(&app) && !ui::session_hint_only(&app));
        app.hits = ui::draw(&app, &mut cv);
        assert!(!app.hits.is_empty());
        // Souris des jeux : le pointeur est capturé, ni trait ni barre.
        app.session_mut().unwrap().bar = false;
        app.session_mut().unwrap().relative = true;
        assert!(!ui::session_overlay_visible(&app) && !ui::session_hint_only(&app));
        // Un réglage ouvert depuis la session : l'écran n'est plus la session.
        app.session_mut().unwrap().relative = false;
        app.screen = Screen::Settings;
        assert!(!ui::session_hint_only(&app));
        for layout in [Layout::Handheld, Layout::Tv] {
            let (app, _) = streaming(layout);
            assert!(!ui::session_overlay_visible(&app), "salon et console : rien ne change");
        }
    }

    /// « Bouton flottant » (docs/link-ui.md) : la pastille de 36 points en haut à gauche (16 points des bords), à 60 %,
    /// au lieu du trait du bord haut, qui n'ouvre plus rien ; cachée en souris des jeux et sous un panneau, inversée
    /// barre ouverte ; la barre qu'elle ouvre se place à côté d'elle, sa place gardée en fractions et ramenée dans
    /// l'image ; le réglage, sous « Mode immersif », au bureau seulement ; une partie PlayStation garde le bord haut.
    #[test]
    fn floating_button_replaces_the_top_edge() {
        let (mut app, mut cv) = streaming(Layout::Desktop);
        let host = app.session().unwrap().host.clone();
        fn st<'a>(app: &'a mut App, host: &str) -> &'a mut HostSettings {
            &mut app.store.hosts.iter_mut().find(|h| h.id == host).unwrap().settings
        }
        // Le réglage : juste sous « Mode immersif », « Barre en haut » par défaut.
        let rows = app.rows(Section::Controls);
        let i = rows.iter().position(|r| r.setting == Setting::Immersive).unwrap();
        assert_eq!(rows[i + 1].setting, Setting::Menu);
        assert_eq!(app.menu_of(app.session().unwrap().id), "bar");
        st(&mut app, &host).menu = "button".into();
        let s = app.session().cloned().unwrap();
        assert!(app.floating_button(&s) && ui::floating_button_shown(&app, &s));
        assert!(ui::session_overlay_visible(&app) && !ui::session_hint_only(&app), "le bouton, pas le trait");
        let w = cv.w;
        assert!(!ui::at_bar_edge(&mut cv, &app, &s, w, 640.0, 0.0), "le bord haut n'ouvre plus rien");
        app.hits = ui::draw(&app, &mut cv);
        let alpha = |cv: &Canvas, x: u32, y: u32| cv.pix.pixel(x, y).unwrap().alpha();
        assert_eq!(alpha(&cv, 640, 1), 0, "plus de trait");
        assert!((130..=160).contains(&alpha(&cv, 20, 34)), "la pastille à 60 % ({})", alpha(&cv, 20, 34));
        assert_eq!(alpha(&cv, 10, 34), 0);
        assert_eq!(app.floating_button_rect(&s, 1280.0, 800.0), crate::app::Rect::new(16.0, 16.0, 36.0, 36.0));
        // Survolée : pleine.
        app.pointer = Some((34.0, 34.0));
        app.hits = ui::draw(&app, &mut cv);
        assert!(alpha(&cv, 20, 34) > 220);
        app.pointer = None;
        // Sa place : en fractions de l'image, ramenée dans l'image.
        st(&mut app, &host).menu_button = Some([0.5, 0.9]);
        assert_eq!(app.floating_button_rect(&s, 1000.0, 400.0), crate::app::Rect::new(500.0, 360.0, 36.0, 36.0));
        st(&mut app, &host).menu_button = Some([0.99, 0.99]);
        assert_eq!(app.floating_button_rect(&s, 1000.0, 400.0), crate::app::Rect::new(964.0, 364.0, 36.0, 36.0));
        // Ouverte par le bouton (docs/link-ui.md, « Clic ») : en colonne, à 8 points de lui, à droite dans la moitié
        // gauche de l'image, à gauche dans la droite ; 220 à 320 points de large ; le bouton reste, inversé (fond clair,
        // plein) ; rien en haut.
        let none: Vec<(Target, crate::app::Rect)> = Vec::new();
        for (at, right) in [([0.1, 0.1], true), ([0.85, 0.7], false)] {
            st(&mut app, &host).menu_button = Some(at);
            let b = app.floating_button_rect(&s, 1280.0, 800.0);
            {
                let s = app.session_mut().unwrap();
                s.bar = true;
                s.bar_anchor = Some(b);
                s.bar_scroll = 0;
            }
            let s = app.session().cloned().unwrap();
            assert!(ui::floating_button_shown(&app, &s), "barre ouverte : le bouton reste");
            app.hits = ui::draw(&app, &mut cv);
            let (sx, sy) = (b.x + 18.0, b.y + 18.0);
            // Inversé : le fond clair rgb(245 247 250), plein même sans survol ; le symbole du fond de la barre.
            let disc = cv.pix.pixel((b.x + 4.0) as u32, sy as u32).unwrap();
            assert_eq!((disc.red(), disc.green(), disc.blue(), disc.alpha()), (245, 247, 250, 255), "pastille inversée");
            let dark = (b.x as u32 + 9..b.x as u32 + 27).flat_map(|x| (b.y as u32 + 9..b.y as u32 + 27).map(move |y| (x, y))).any(|(x, y)| {
                let p = cv.pix.pixel(x, y).unwrap();
                p.alpha() == 255 && p.red() < 40 && p.green() < 40 && p.blue() < 40
            });
            assert!(dark, "le symbole en sombre");
            let col = app.hits.iter().filter(|(t, _)| matches!(t, Target::BarStats | Target::BarQuit | Target::BarProfile)).map(|(_, r)| *r).collect::<Vec<_>>();
            assert_eq!(col.len(), 3, "les mesures, le profil, « Se déconnecter »");
            let (left, right_edge) = (col.iter().map(|r| r.x).fold(f32::MAX, f32::min) - 6.0, col.iter().map(|r| r.x + r.w).fold(0.0, f32::max) + 6.0);
            let width = right_edge - left;
            assert!((220.0..=320.0).contains(&width), "largeur {width}");
            if right {
                assert!((left - (b.x + b.w + 8.0)).abs() < 0.5, "à droite du bouton ({left})");
            } else {
                assert!((right_edge - (b.x - 8.0)).abs() < 0.5, "à gauche du bouton ({right_edge})");
            }
            let stats = col.iter().find(|r| r.y == col.iter().map(|r| r.y).fold(f32::MAX, f32::min)).unwrap();
            let quit = app.hits.iter().find(|(t, _)| *t == Target::BarQuit).unwrap().1;
            assert!(stats.y < quit.y && quit.y + quit.h <= 800.0, "les mesures en haut, « Se déconnecter » en bas, dans l'image");
            assert_eq!(alpha(&cv, 640, 30), 0, "rien en haut");
            assert!(ui::over_bar(&mut cv, &app, &s, w, &none, sx, sy), "le bouton tient la colonne ouverte");
            assert!(ui::over_bar(&mut cv, &app, &s, w, &none, quit.x + 4.0, quit.y + 4.0));
            assert!(!ui::over_bar(&mut cv, &app, &s, w, &none, 640.0, 400.0));
            // Un menu s'ouvre à côté de sa ligne, du côté de la colonne.
            app.session_mut().unwrap().bar_menu = Some(BarMenu::Mouse);
            app.hits = ui::draw(&app, &mut cv);
            let line = app.hits.iter().find(|(t, _)| *t == Target::BarMouse).unwrap().1;
            let pick = app.hits.iter().find(|(t, _)| *t == Target::BarMousePick(0)).unwrap().1;
            assert!(if right { pick.x > right_edge } else { pick.x + pick.w < left }, "le menu à côté ({} / {left}..{right_edge})", pick.x);
            assert!((pick.y - line.y).abs() < 80.0, "à hauteur de sa ligne");
            app.session_mut().unwrap().bar_menu = None;
        }
        // Une fenêtre basse : la colonne tient dans l'image et défile, d'une ligne à la fois.
        {
            let (ow, oh, ok) = (cv.pix.width(), cv.pix.height(), cv.k);
            cv.resize(1000, 360, 1.0);
            let b = app.floating_button_rect(&app.session().cloned().unwrap(), 1000.0, 360.0);
            app.session_mut().unwrap().bar_anchor = Some(b);
            let s = app.session().cloned().unwrap();
            let max = ui::column_max_scroll(&mut cv, &app, &s, 1000.0, 360.0);
            assert!(max > 0, "elle défile");
            app.hits = ui::draw(&app, &mut cv);
            assert!(app.hits.iter().all(|(_, r)| r.y >= 0.0 && r.y + r.h <= 360.0), "rien hors de l'image");
            assert!(!app.hits.iter().any(|(t, _)| *t == Target::BarQuit), "« Se déconnecter » plus bas, hors de vue");
            app.session_mut().unwrap().bar_scroll = max;
            app.hits = ui::draw(&app, &mut cv);
            assert!(app.hits.iter().any(|(t, _)| *t == Target::BarQuit), "au bout : « Se déconnecter »");
            assert!(app.hits.iter().all(|(_, r)| r.y >= 0.0 && r.y + r.h <= 360.0));
            cv.resize(ow, oh, ok);
        }
        // Barre refermée : de nouveau à 60 %.
        {
            let s = app.session_mut().unwrap();
            s.bar = false;
            s.bar_anchor = None;
        }
        st(&mut app, &host).menu_button = None;
        app.hits = ui::draw(&app, &mut cv);
        assert!((130..=160).contains(&alpha(&cv, 20, 34)), "redevenu normal ({})", alpha(&cv, 20, 34));
        // Un panneau sur l'image (il remplace la barre) : caché.
        app.session_mut().unwrap().keys = true;
        assert!(!ui::floating_button_shown(&app, app.session().unwrap()));
        app.session_mut().unwrap().keys = false;
        // Souris des jeux : caché.
        app.session_mut().unwrap().relative = true;
        assert!(!ui::floating_button_shown(&app, app.session().unwrap()));
        // Au Deck et au salon : ni réglage ni bouton.
        for layout in [Layout::Handheld, Layout::Tv] {
            let (app, _) = streaming(layout);
            assert!(!app.rows(Section::Controls).iter().any(|r| r.setting == Setting::Menu));
        }
        // Une partie PlayStation garde le geste du bord haut.
        let ps = ps_session(&app);
        assert!(!app.floating_button(&ps));
    }

    /// Un clic sur les mesures de la barre ouvre « Statistiques », un second les ferme (docs/link-ui.md).
    #[test]
    fn bar_measures_open_statistics() {
        let (mut app, mut cv) = streaming(Layout::Desktop);
        app.session_mut().unwrap().bar = true;
        app.hits = ui::draw(&app, &mut cv);
        let r = app.hits.iter().find(|(t, _)| *t == Target::BarStats).map(|(_, r)| *r).expect("les mesures sont une cible");
        app.pointer_click(r.x + r.w / 2.0, r.y + r.h / 2.0);
        assert!(app.session().unwrap().show_stats);
        app.hits = ui::draw(&app, &mut cv);
        app.pointer_click(r.x + r.w / 2.0, r.y + r.h / 2.0);
        assert!(!app.session().unwrap().show_stats);
    }

    /// La zone d'ouverture est celle de la barre : sa largeur réelle, centrée, à 2
    /// points du bord haut ; la barre reste ouverte sur son rectangle (petite marge).
    #[test]
    fn bar_zone_is_bar_width() {
        let (mut app, mut cv) = streaming(Layout::Desktop);
        app.session_mut().unwrap().bar = true;
        app.hits = ui::draw(&app, &mut cv);
        // Où la barre est dessinée : première et dernière colonne peintes sur une ligne de la barre.
        let painted: Vec<u32> = (0..cv.pix.width()).filter(|x| cv.pix.pixel(*x, 30).unwrap().alpha() > 0).collect();
        let (left, right) = (*painted.first().unwrap() as f32, *painted.last().unwrap() as f32 + 1.0);
        assert!(left > 100.0 && right < 1180.0 && ((left + right) / 2.0 - 640.0).abs() < 1.0, "centrée, plus étroite que la fenêtre");
        let mut s = app.session().cloned().unwrap();
        let w = cv.w;
        s.fullscreen = true;
        for y in [0.0, 1.0, 2.0] {
            assert!(ui::at_bar_edge(&mut cv, &app, &s, w, left + 2.0, y) && ui::at_bar_edge(&mut cv, &app, &s, w, right - 2.0, y));
            assert!(!ui::at_bar_edge(&mut cv, &app, &s, w, left - 2.0, y) && !ui::at_bar_edge(&mut cv, &app, &s, w, right + 2.0, y));
        }
        assert!(!ui::at_bar_edge(&mut cv, &app, &s, w, 640.0, 2.5), "plein écran : au-delà de 2 points, pas contre le bord");
        // Dans une fenêtre, le bord touche la barre de titre du système : 8 points.
        s.fullscreen = false;
        assert!(ui::at_bar_edge(&mut cv, &app, &s, w, 640.0, 7.5), "fenêtre : 8 points");
        assert!(!ui::at_bar_edge(&mut cv, &app, &s, w, 640.0, 8.5), "fenêtre : au-delà de 8 points, pas contre le bord");
        // Rester ouverte : sur la barre (même hors de ses boutons) et 8 points autour, pas plus loin.
        let none: Vec<(Target, crate::app::Rect)> = Vec::new();
        assert!(ui::over_bar(&mut cv, &app, &s, w, &none, 640.0, 30.0));
        assert!(ui::over_bar(&mut cv, &app, &s, w, &none, right + 7.0, 20.0));
        assert!(!ui::over_bar(&mut cv, &app, &s, w, &none, right + 9.0, 20.0));
        assert!(ui::over_bar(&mut cv, &app, &s, w, &none, left - 7.0, 20.0));
        assert!(ui::over_bar(&mut cv, &app, &s, w, &none, 640.0, 46.0 + 7.0));
        assert!(!ui::over_bar(&mut cv, &app, &s, w, &none, 640.0, 46.0 + 9.0), "plus de bande de 58 points");
        assert!(!ui::over_bar(&mut cv, &app, &s, w, &none, 100.0, 20.0), "pas sur toute la largeur");
    }

    /// Plusieurs écrans : ce que montre chaque fenêtre de la session. L'écran principal porte la
    /// connexion ; les autres le même fond sans texte (sa couleur, pas la photo de l'accueil), ou
    /// la ligne d'un écran que l'ordinateur n'a pas pu créer ; chaque écran passe à son image
    /// dès sa première image ; le trait du haut dans toutes, la barre dans une seule.
    #[test]
    fn windows_of_several_displays() {
        let (mut app, mut cv) = streaming(Layout::Desktop);
        app.session_mut().unwrap().screens = 3;
        app.session_mut().unwrap().expected_screens = 3;
        let main = ui::View { session: None, main: true, bar: false, missing: false, has_frame: false };
        let other = ui::View { session: None, main: false, bar: false, missing: false, has_frame: false };
        // La connexion : l'écran principal dessine les étapes, les autres un aplat sans texte.
        app.session_mut().unwrap().phase = Phase::Connecting;
        app.session_mut().unwrap().opened_at = None;
        assert!(ui::overlay_visible(&app, main) && ui::overlay_visible(&app, other));
        ui::draw_view(&app, &mut cv, other);
        let flat = (cv.pix.pixel(10, 10).unwrap(), cv.pix.pixel(640, 400).unwrap(), cv.pix.pixel(1270, 790).unwrap());
        assert!(flat.0 == flat.1 && flat.1 == flat.2, "un aplat : pas de photo, pas de tube, pas de texte");
        assert_eq!((flat.0.red(), flat.0.green(), flat.0.blue(), flat.0.alpha()), (5, 7, 10, 255));
        let hits = ui::draw_view(&app, &mut cv, main);
        assert!(hits.iter().any(|(t, _)| *t == Target::CancelConnect), "Annuler : sur l'écran principal");
        // Un écran que l'ordinateur n'a pas pu créer : le même fond, avec une seule ligne.
        ui::draw_view(&app, &mut cv, ui::View { missing: true, ..other });
        let lit = (0..cv.pix.width()).filter(|x| cv.pix.pixel(*x, 400).unwrap() != flat.0).count();
        assert!(lit > 100, "la ligne d'un écran non créé se lit au milieu");
        let hits = ui::draw_view(&app, &mut cv, ui::View { missing: true, ..other });
        assert!(hits.is_empty());

        // À l'image : un écran qui n'a pas encore la sienne garde le fond ; avec elle, le trait seul.
        app.session_mut().unwrap().phase = Phase::Streaming;
        app.session_mut().unwrap().opened_at = Some(Instant::now() - Duration::from_secs(30));
        assert!(ui::overlay_visible(&app, other) && !ui::hint_only(&app, other), "pas d'image : le fond de la connexion");
        let shown = ui::View { has_frame: true, ..other };
        assert!(ui::hint_only(&app, shown) && ui::hint_only(&app, ui::View { has_frame: true, ..main }), "le trait du haut dans chaque fenêtre");
        // Barre ouverte dans une fenêtre : elle y est seule ; les autres montrent l'image seule.
        app.session_mut().unwrap().bar = true;
        let bar = ui::View { bar: true, ..shown };
        assert!(!ui::hint_only(&app, bar) && ui::overlay_visible(&app, bar));
        let hits = ui::draw_view(&app, &mut cv, bar);
        assert!(!hits.is_empty() && hits.iter().any(|(t, _)| *t == Target::BarQuit));
        assert!(!hits.iter().any(|(t, _)| *t == Target::BarFullscreen), "« Plein écran » n'est pas proposé avec plusieurs écrans");
        assert!(!ui::overlay_visible(&app, shown), "ni trait ni barre ailleurs : l'image seule");
        let hits = ui::draw_view(&app, &mut cv, shown);
        assert!(hits.is_empty());
        // Une seule fenêtre : tout est comme avant, avec « Plein écran ».
        app.session_mut().unwrap().screens = 1;
        app.session_mut().unwrap().expected_screens = 1;
        let hits = ui::draw(&app, &mut cv);
        assert!(hits.iter().any(|(t, _)| *t == Target::BarFullscreen));
    }

    /// La barre de plusieurs écrans dit leur nombre et n'a pas de « Plein écran » : plus étroite ;
    /// chaque fenêtre a sa largeur (le geste d'ouverture est centré sur la sienne).
    #[test]
    fn bar_of_several_displays() {
        let width = |cv: &Canvas| {
            let painted: Vec<u32> = (0..cv.pix.width()).filter(|x| cv.pix.pixel(*x, 30).unwrap().alpha() > 0).collect();
            (*painted.first().unwrap(), *painted.last().unwrap() + 1)
        };
        let (mut app, mut cv) = streaming(Layout::Desktop);
        app.session_mut().unwrap().bar = true;
        ui::draw(&app, &mut cv);
        let one = width(&cv);
        app.session_mut().unwrap().screens = 3;
        ui::draw(&app, &mut cv);
        let three = width(&cv);
        assert!(three.1 - three.0 > 100 && one != three, "la barre de plusieurs écrans a sa propre largeur : son texte dit leur nombre, sans le bouton « Plein écran »");
        // La zone d'ouverture est celle de la barre, centrée sur la fenêtre dont on donne la largeur.
        let s = app.session().cloned().unwrap();
        let (left, right) = (three.0 as f32, three.1 as f32);
        assert!(ui::at_bar_edge(&mut cv, &app, &s, 1280.0, left + 2.0, 1.0));
        for w in [1920.0f32, 2560.0] {
            let shift = (w - 1280.0) / 2.0;
            assert!(ui::at_bar_edge(&mut cv, &app, &s, w, left + shift + 2.0, 1.0) && ui::at_bar_edge(&mut cv, &app, &s, w, right + shift - 2.0, 1.0));
            assert!(!ui::at_bar_edge(&mut cv, &app, &s, w, left + shift - 2.0, 1.0) && !ui::at_bar_edge(&mut cv, &app, &s, w, right + shift + 2.0, 1.0));
        }
    }

    /// Plusieurs ordinateurs (docs/link-ui.md) : la barre a le menu « Ordinateurs », présenté comme « Touches »
    /// (une icône, dans le même groupe) s'il y a un autre ordinateur, et le haut-parleur « Garder le son » à
    /// partir de deux sessions ouvertes ; au bureau seulement. Le menu liste les autres ordinateurs, jamais celui
    /// de la session ; chaque bouton se nomme au survol.
    #[test]
    fn bar_of_several_computers() {
        let (mut app, mut cv) = streaming(Layout::Desktop);
        app.session_mut().unwrap().bar = true;
        let hits = ui::draw(&app, &mut cv);
        let has = |hits: &[(Target, crate::app::Rect)], t: Target| hits.iter().any(|(h, _)| *h == t);
        // Une seule session : « Ordinateurs » à côté de « Touches », pas de haut-parleur (la barre reste comme avant).
        assert!(has(&hits, Target::BarComputers) && !has(&hits, Target::BarSound));
        let rect = |hits: &[(Target, crate::app::Rect)], t: Target| hits.iter().find(|(h, _)| *h == t).map(|(_, r)| *r).unwrap();
        let (computers, keys) = (rect(&hits, Target::BarComputers), rect(&hits, Target::BarKeys));
        assert!((computers.y, computers.w, computers.h) == (keys.y, keys.w, keys.h) && computers.x + computers.w == keys.x, "même bouton, juste avant « Touches »");
        // Le menu : les deux autres ordinateurs (b et c), pas « Tour du salon » (a), celui de la session.
        app.session_mut().unwrap().bar_menu = Some(BarMenu::Computers);
        let hits = ui::draw(&app, &mut cv);
        assert!(has(&hits, Target::BarComputer(1)) && has(&hits, Target::BarComputer(2)) && !has(&hits, Target::BarComputer(0)));
        // Une seconde session ouverte : le haut-parleur apparaît.
        app.session_mut().unwrap().bar_menu = None;
        let mut second = SessionUi::new(2, "c", "Mini du bureau", Profile::Bureau, false, false, 1);
        second.phase = Phase::Streaming;
        app.open_session(second);
        app.activate_session(1);
        app.session_mut().unwrap().bar = true;
        let hits = ui::draw(&app, &mut cv);
        assert!(has(&hits, Target::BarSound));
        // « Garder le son » allumé : le bouton est teinté, comme souris et plein écran allumés.
        let r = rect(&hits, Target::BarSound);
        let before = cv.pix.pixel((r.x + 2.0) as u32, (r.y + 2.0) as u32).unwrap();
        app.session_mut().unwrap().keep_sound = true;
        ui::draw(&app, &mut cv);
        let on = cv.pix.pixel((r.x + 2.0) as u32, (r.y + 2.0) as u32).unwrap();
        assert!(on != before && on.alpha() > 0, "le bouton allumé se voit");
        // Le survol nomme le bouton, sous la barre ; hors survol, rien sous la barre.
        let below = |cv: &Canvas| cv.pix.pixel((r.x + r.w / 2.0) as u32, 46 + 4 + 13).unwrap().alpha();
        app.pointer = None;
        ui::draw(&app, &mut cv);
        assert_eq!(below(&cv), 0);
        app.pointer = Some((r.x + r.w / 2.0, r.y + r.h / 2.0));
        ui::draw(&app, &mut cv);
        assert!(below(&cv) > 0, "« Garder le son » sous le haut-parleur");
        // Un seul ordinateur enregistré : pas de menu ; deux sessions : le haut-parleur reste.
        app.pointer = None;
        app.store.hosts.truncate(1);
        let hits = ui::draw(&app, &mut cv);
        assert!(!has(&hits, Target::BarComputers) && has(&hits, Target::BarSound));
        // Le Steam Deck, le salon et KyberNow Link OS gardent une session : ni l'un ni l'autre.
        for layout in [Layout::Handheld, Layout::Tv] {
            let (mut app, mut cv) = streaming(layout);
            app.session_mut().unwrap().bar = true;
            let hits = ui::draw(&app, &mut cv);
            assert!(!has(&hits, Target::BarComputers) && !has(&hits, Target::BarSound), "{layout:?}");
        }
        let (mut app, mut cv) = streaming(Layout::Desktop);
        app.os = Some(crate::app::OsInfo::default());
        app.session_mut().unwrap().bar = true;
        let hits = ui::draw(&app, &mut cv);
        assert!(!has(&hits, Target::BarComputers) && !has(&hits, Target::BarSound), "KyberNow Link OS");
    }

    /// Chaque fenêtre dessine la session qui est la sienne : celle qui n'est pas active garde sa
    /// connexion (avec son Annuler) ou son image, même quand la session active montre un autre écran.
    #[test]
    fn each_window_draws_its_own_session() {
        let (mut app, mut cv) = streaming(Layout::Desktop);
        let mut b = SessionUi::new(2, "c", "Mini du bureau", Profile::Bureau, false, false, 1);
        b.phase = Phase::Connecting;
        app.open_session(b);
        app.activate_session(1);
        let own = |id| ui::View { session: Some(id), ..ui::View::SINGLE };
        let hits = ui::draw_view(&app, &mut cv, own(2));
        assert!(hits.iter().any(|(t, _)| *t == Target::CancelConnect), "la connexion de la session de la fenêtre, active ou non");
        let hits = ui::draw_view(&app, &mut cv, own(1));
        assert!(!hits.iter().any(|(t, _)| *t == Target::CancelConnect), "la session à l'image n'a pas de connexion");
        // La session active montre les manettes : l'autre fenêtre garde sa session.
        app.screen = Screen::Gamepads;
        let hits = ui::draw_view(&app, &mut cv, own(2));
        assert!(hits.iter().any(|(t, _)| *t == Target::CancelConnect));
        assert!(ui::overlay_visible(&app, own(2)) && !ui::overlay_visible(&app, own(1)), "la fenêtre de la session active est l'écran des manettes, pas l'image seule");
        // Seule la session active a une barre (le trait du haut) : une session qui n'est pas active ne reçoit rien.
        app.screen = Screen::Session;
        app.session_by_mut(2).unwrap().phase = Phase::Streaming;
        assert!(ui::hint_only(&app, own(1)) && !ui::overlay_visible(&app, own(2)));
        app.activate_session(2);
        assert!(ui::hint_only(&app, own(2)) && !ui::overlay_visible(&app, own(1)));
        // Une session finie sur une erreur : « Fermer » avec d'autres sessions, « Revenir à l'accueil » seule.
        app.session_by_mut(2).unwrap().phase = Phase::Ended { error: Some("coupée".into()) };
        app.session_by_mut(2).unwrap().opened_at = None;
        let lit = |cv: &Canvas| (0..cv.pix.width()).filter(|x| cv.pix.pixel(*x, 400).unwrap().alpha() > 0).count();
        ui::draw_view(&app, &mut cv, own(2));
        let with_others = lit(&cv);
        app.close_session(1);
        ui::draw_view(&app, &mut cv, own(2));
        assert!(with_others > 0 && lit(&cv) > 0);
    }

    /// Les captures de plusieurs ordinateurs se produisent, dans les deux langues.
    #[test]
    fn several_computers_shots() {
        let dir = std::env::temp_dir().join(format!("kn-linux-ordinateurs-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        for en in [false, true] {
            let mut app = demo(en, Layout::Desktop);
            let mut cv = Canvas::new();
            cv.resize(1280, 800, 1.0);
            computers_shots(&mut app, &mut cv, &demo_image(3), &dir, "bureau");
        }
        assert!(dir.join("bureau-17-barre-ordinateurs.png").exists() && dir.join("bureau-17d-fenetre-suivante.png").exists());
        assert!(dir.join("bureau-17h-fenetre-etroite-profil.png").exists() && dir.join("bureau-17i-fenetre-etroite-plus.png").exists() && dir.join("bureau-17j-barre-souris.png").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// LINAPP-19 : dans la fenêtre la plus petite d'un autre ordinateur (480 × 270), « Se déconnecter » et le menu
    /// Profil ouvert restent dans la fenêtre, en français et en anglais.
    #[test]
    fn narrow_extra_window_keeps_bar_and_menu_inside() {
        for en in [false, true] {
            crate::i18n::force_english(en);
            let mut app = demo(en, Layout::Desktop);
            let mut s = session(&app);
            s.menu = false;
            s.bar = true;
            s.bar_menu = Some(BarMenu::Profile);
            app.set_session(Some(s));
            app.screen = Screen::Session;
            let mut cv = Canvas::new();
            cv.resize(480, 270, 1.0);
            let hits = ui::draw(&app, &mut cv);
            let quit = hits.iter().find(|(t, _)| *t == Target::BarQuit).expect("« Se déconnecter »").1;
            assert!(quit.x >= 0.0 && quit.x + quit.w <= 480.0, "{en} : {quit:?}");
            for (t, r) in hits.iter().filter(|(t, _)| matches!(t, Target::BarPick(_))) {
                assert!(r.x >= 0.0 && r.x + r.w <= 480.0 && r.y + r.h <= 270.0, "{en} {t:?} : {r:?}");
            }
        }
        crate::i18n::force_english(false);
    }

    /// LINAPP-19, 53 : la barre étroite (docs/link-ui.md, « Menu « Plus » ») : les commandes passent dans « Plus »,
    /// jamais le profil, « Partager », « Se déconnecter » ; elle tient dans la fenêtre. Large, elle a tout : la
    /// pastille « Presse-papiers », la souris en menu, « Touches » à dix entrées, les infobulles avec raccourci.
    #[test]
    fn narrow_bar_moves_controls_into_more() {
        for en in [false, true] {
            crate::i18n::force_english(en);
            let mut app = demo(en, Layout::Desktop);
            let mut s = session(&app);
            s.menu = false;
            s.bar = true;
            app.set_session(Some(s));
            app.screen = Screen::Session;
            let mut cv = Canvas::new();
            cv.resize(1920, 1080, 1.0);
            let hits = ui::draw(&app, &mut cv);
            for t in [Target::BarKeys, Target::BarMouse, Target::BarClipboard, Target::BarFullscreen, Target::BarShare] {
                assert!(hits.iter().any(|(h, _)| *h == t) || t == Target::BarClipboard, "{en} : {t:?} dans la barre large");
            }
            assert!(!hits.iter().any(|(h, _)| *h == Target::BarMore), "{en} : pas de « Plus » quand tout tient");
            // Étroite : « Plus » ; le reste tient dans la fenêtre.
            cv.resize(480, 270, 1.0);
            let hits = ui::draw(&app, &mut cv);
            assert!(hits.iter().any(|(h, _)| *h == Target::BarMore), "{en} : « Plus »");
            for t in [Target::BarProfile, Target::BarShare, Target::BarQuit] {
                let r = hits.iter().find(|(h, _)| *h == t).unwrap_or_else(|| panic!("{en} : {t:?} jamais dans « Plus »")).1;
                assert!(r.x >= 0.0 && r.x + r.w <= 480.0, "{en} {t:?} : {r:?}");
            }
            assert!(!hits.iter().any(|(h, _)| *h == Target::BarKeys), "{en} : « Touches » passée dans « Plus »");
            // « Plus » ouvert : les commandes retirées, qui font ce que fait leur icône.
            app.session_mut().unwrap().bar_menu = Some(BarMenu::More);
            let hits = ui::draw(&app, &mut cv);
            assert!(hits.iter().any(|(h, _)| *h == Target::BarKeys), "{en} : « Touches » dans « Plus »");
            for (t, r) in hits.iter().filter(|(t, _)| matches!(t, Target::BarKeys | Target::BarMouse | Target::BarFullscreen)) {
                assert!(r.x >= 0.0 && r.x + r.w <= 480.0, "{en} {t:?} : {r:?}");
            }
            // « Touches » choisie depuis « Plus » : son menu, dix entrées, les quatre de link-ui en tête.
            app.activate(Target::BarKeys);
            assert_eq!(app.session().unwrap().bar_menu, Some(BarMenu::Keys));
            let names: Vec<&str> = crate::app::SHORTCUTS.iter().map(|k| k.name()).collect();
            assert_eq!(names.len(), 10);
            assert_eq!(names[..4], if en { ["Ctrl + Alt + Del", "Windows key alone", "Alt + Tab", "Print Screen"] } else { ["Ctrl + Alt + Suppr", "Touche Windows seule", "Alt + Tab", "Impr. écran"] });
            assert_eq!(crate::app::SHORTCUTS[8].inline(), if en { "Task Manager: Ctrl + Shift + Esc" } else { "Gestionnaire des tâches : Ctrl + Maj + Échap" });
        }
        crate::i18n::force_english(false);
        assert_eq!(crate::app::mouse_tooltip(), "Souris : Auto passe en souris des jeux quand un jeu est en plein écran sur l'ordinateur (Ctrl+Alt+Maj+M bascule)");
    }

    /// « Envoyer le journal » (docs/link-ui.md, « Réglages de l'app › À propos ») : par QR code au salon et sur le Deck,
    /// par e-mail au bureau, « Télécharger le journal » sans app d'e-mail. `KN_SHOTS=dossier` écrit les captures.
    #[test]
    fn send_the_log() {
        use crate::app::Action;
        use crate::journal::{JournalDone, JournalStep};
        let dir = std::env::var_os("KN_SHOTS").map(std::path::PathBuf::from);
        for en in [false, true] {
            crate::i18n::force_english(en);
            for (layout, w, h, name) in [(Layout::Tv, 1920, 1080, "salon"), (Layout::Handheld, 1280, 800, "deck")] {
                let mut app = demo(en, layout);
                app.go(Screen::Settings);
                assert!(app.journal_by_qr());
                assert_eq!(app.send_log(), vec![Action::SendLog]);
                assert_eq!(app.journal, Some(JournalStep::Preparing));
                let mut cv = Canvas::new();
                cv.resize(w, h, 1.0);
                let url = "https://share.kybernow.app/journal/AAAAAAAAAAAAAAAAAAAAAA#k=BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB".to_string();
                for (i, step) in [JournalStep::Preparing, JournalStep::Uploading, JournalStep::Qr { url }, JournalStep::Opened, JournalStep::Expired, JournalStep::RelayDown, JournalStep::OldRelay, JournalStep::TooMany].into_iter().enumerate() {
                    app.journal = Some(step.clone());
                    let hits = ui::draw(&app, &mut cv);
                    let b = hits.iter().find(|(t, _)| *t == Target::JournalButton).unwrap_or_else(|| panic!("{name} {step:?} : bouton")).1;
                    assert!(b.y + b.h <= h as f32 && b.x >= 0.0, "{name} {step:?} : {b:?}");
                    assert_eq!(hits.len(), 1, "{name} {step:?} : seul le bouton se choisit");
                    if let Some(d) = &dir {
                        let _ = std::fs::create_dir_all(d);
                        shot(&mut app, &mut cv, None, d, &format!("journal-{name}-{i}-{}", if en { "en" } else { "fr" }));
                    }
                }
                // « Nouveau QR code » relance ; « Terminé » ferme (le dépôt est retiré par le pilote).
                app.journal = Some(JournalStep::Expired);
                assert_eq!(app.activate(Target::JournalButton), vec![Action::SendLog]);
                app.journal = Some(JournalStep::Opened);
                assert_eq!(app.activate(Target::JournalButton), vec![Action::JournalClose]);
                assert_eq!(app.journal, None);
            }
            // Au bureau : la préparation, puis « Télécharger le journal » sans app d'e-mail.
            let mut app = demo(en, Layout::Desktop);
            app.go(Screen::Settings);
            assert!(!app.journal_by_qr());
            assert!(matches!(app.journal_row().kind, crate::app::RowKind::Button { .. }));
            assert_eq!(app.send_log(), vec![Action::SendLog]);
            assert_eq!(app.journal, Some(JournalStep::Preparing));
            assert!(matches!(app.journal_row().kind, crate::app::RowKind::Info(ref t) if t == crate::journal::preparing()));
            assert!(app.send_log().is_empty(), "une préparation à la fois");
            assert!(app.rows(crate::app::Section::App).iter().any(|r| r.setting == crate::app::Setting::SendLog), "À propos, dans les Réglages de l'app");

            let id = app.journal_id;
            let path = "/tmp/kybernow-journal-test/kybernow-journal.txt".to_string();
            let saved = "/home/alice-dupont-martin/Documents/Assistance/KyberNow/decembre-2026/kybernow-journal.txt".to_string();
            let download = JournalStep::Download { path: path.clone() };
            let failed = JournalStep::SaveFailed { path: path.clone(), reason: crate::i18n::tr("il n'y a plus de place sur le disque", "the disk is full").into() };
            assert!(app.journal_done(id, JournalDone::Download(path.clone())).is_empty());
            assert_eq!(app.journal, Some(download.clone()));
            // Chaque étape a ses boutons, dans l'écran : « Terminé » à côté tant qu'un fichier attend, aucun pendant
            // l'enregistrement.
            let mut cv = Canvas::new();
            for (w, h) in [(1280, 800), (560, 480)] {
                cv.resize(w, h, 1.0);
                for (i, (step, buttons)) in [
                    (JournalStep::Preparing, vec![Target::JournalButton]),
                    (download.clone(), vec![Target::JournalButton, Target::JournalDone]),
                    (JournalStep::Saving { path: path.clone() }, vec![]),
                    (JournalStep::Saved { path: saved.clone() }, vec![Target::JournalButton]),
                    (failed.clone(), vec![Target::JournalButton, Target::JournalDone]),
                ]
                .into_iter()
                .enumerate()
                {
                    app.journal = Some(step.clone());
                    let hits = ui::draw(&app, &mut cv);
                    assert_eq!(hits.iter().map(|(t, _)| *t).collect::<Vec<_>>(), buttons, "{step:?}");
                    for (t, b) in &hits {
                        assert!(b.x >= 0.0 && b.y >= 0.0 && b.x + b.w <= w as f32 && b.y + b.h <= h as f32, "{step:?} {t:?} {b:?}");
                    }
                    if let Some(d) = &dir {
                        let _ = std::fs::create_dir_all(d);
                        shot(&mut app, &mut cv, None, d, &format!("journal-bureau-{w}-{i}-{}", if en { "en" } else { "fr" }));
                    }
                }
            }
            // Au clavier : d'un bouton à l'autre ; « Terminé » renonce, le fichier temporaire est effacé.
            app.journal = Some(download.clone());
            app.focus = Target::JournalButton;
            app.nav(Nav::Right);
            assert_eq!(app.focus, Target::JournalDone);
            app.nav(Nav::Left);
            assert_eq!(app.focus, Target::JournalButton);
            app.nav(Nav::Right);
            assert_eq!(app.nav(Nav::Ok), vec![Action::JournalClose, Action::DiscardLog(path.clone())]);
            assert_eq!(app.journal, None);

            // Une annulation ne dit rien et ramène les boutons ; un échec est dit dans le panneau, et se réessaie.
            app.toast = None;
            app.send_log();
            let id = app.journal_id;
            app.journal_done(id, JournalDone::Download(path.clone()));
            assert_eq!(app.activate(Target::JournalButton), vec![Action::DownloadLog(path.clone())]);
            assert_eq!(app.journal, Some(JournalStep::Saving { path: path.clone() }));
            assert!(app.activate(Target::JournalButton).is_empty(), "un enregistrement à la fois");
            app.journal_done(id, JournalDone::Cancelled { path: path.clone() });
            assert_eq!(app.journal, Some(download.clone()));
            app.activate(Target::JournalButton);
            let JournalStep::SaveFailed { reason, .. } = failed.clone() else { unreachable!() };
            app.journal_done(id, JournalDone::SaveFailed { path: path.clone(), reason: reason.clone() });
            assert_eq!(app.journal, Some(failed));
            assert_eq!(app.activate(Target::JournalButton), vec![Action::DownloadLog(path.clone())]);
            app.journal_done(id, JournalDone::Saved(saved.clone()));
            assert_eq!(app.journal, Some(JournalStep::Saved { path: saved.clone() }), "le chemin reste affiché jusqu'à « Terminé »");
            assert!(app.toast.is_none());
            assert_eq!(app.activate(Target::JournalButton), vec![Action::JournalClose]);

            // Fermé (Échap) pendant l'enregistrement, puis un nouvel envoi : la réponse du premier ne touche pas le
            // panneau du second, et n'est pas perdue.
            app.send_log();
            let first = app.journal_id;
            app.journal_done(first, JournalDone::Download(path.clone()));
            app.activate(Target::JournalButton);
            assert_eq!(app.nav(Nav::Back), vec![Action::JournalClose]);
            app.send_log();
            assert_eq!(app.journal_done(first, JournalDone::Cancelled { path: path.clone() }), vec![Action::DiscardLog(path.clone())]);
            assert!(app.toast.is_none(), "une annulation ne dit rien");
            assert_eq!(app.journal_done(first, JournalDone::SaveFailed { path: path.clone(), reason: reason.clone() }), vec![Action::DiscardLog(path.clone())]);
            assert!(app.toast.take().is_some_and(|(t, _)| t.contains(&reason)));
            assert!(app.journal_done(first, JournalDone::Saved(saved.clone())).is_empty());
            assert!(app.toast.take().is_some_and(|(t, _)| t.contains(&saved)));
            app.journal_step(first, JournalStep::Expired);
            assert_eq!((app.journal.clone(), app.journal_preparing), (Some(JournalStep::Preparing), true));
        }
        crate::i18n::force_english(false);
    }

    /// LINAPP-30 : à l'écran Langue de Link OS, le pays suit la langue (France pour le français, États-Unis pour
    /// l'anglais) tant qu'on ne l'a pas choisi ; ‹ › le changent, le fuseau aussi pour un pays qui en a plusieurs ;
    /// continuer le donne au système ; Réglages de l'appareil › Langue a les mêmes lignes.
    #[test]
    fn link_os_country_and_time_zone() {
        use crate::app::{Action, Nav, OsAction, SetupStep};
        let mut app = demo(false, Layout::Tv);
        app.os = Some(crate::app::OsInfo::default());
        app.start_setup();
        app.setup.step = SetupStep::Language;
        app.go(Screen::Setup);
        assert_eq!(app.setup.country.code, "FR");
        // La langue choisie propose son pays.
        app.setup.lang = 0;
        app.focus = Target::SetupCountry;
        let hits = ui::draw(&app, &mut { let mut cv = Canvas::new(); cv.resize(1920, 1080, 1.0); cv });
        assert!(hits.iter().any(|(t, _)| *t == Target::SetupCountry));
        app.nav(Nav::Right);
        assert!(app.setup.country_chosen && app.setup.country.code != "FR", "‹ › changent le pays");
        app.nav(Nav::Left);
        assert_eq!(app.setup.country.code, "FR");
        // Un pays à plusieurs fuseaux : la ligne du fuseau.
        while app.setup.country.code != "US" {
            app.nav(Nav::Right);
        }
        assert_eq!(app.setup.zone, "America/New_York");
        app.focus = Target::SetupZone;
        app.nav(Nav::Right);
        assert_eq!(app.setup.zone, "America/Chicago");
        if let Some(d) = std::env::var_os("KN_SHOTS").map(std::path::PathBuf::from) {
            let _ = std::fs::create_dir_all(&d);
            let mut cv = Canvas::new();
            cv.resize(1920, 1080, 1.0);
            shot(&mut app, &mut cv, None, &d, "os-langue-pays-fuseau");
        }
        // Continuer : le pays, le fuseau et le clavier vont au système.
        let acts = app.activate(Target::SetupLang(1));
        assert!(acts.contains(&Action::Os(OsAction::Locale("COUNTRY=US\nTIMEZONE=America/Chicago\nKEYMAP=us\n".into()))), "{acts:?}");
        assert_eq!((app.store.app.os_country.as_str(), app.store.app.os_timezone.as_str()), ("US", "America/Chicago"));
        // Réglages de l'appareil › Langue : « Pays » et « Fuseau horaire ».
        let rows = app.rows(crate::app::Section::OsLanguage);
        assert!(rows.iter().any(|r| r.setting == crate::app::Setting::OsCountry) && rows.iter().any(|r| r.setting == crate::app::Setting::OsTimezone));
    }

    /// TRANS-38 : le panneau « Statistiques » de link-ui (titre, croix « Fermer les statistiques », latence, trajet,
    /// courbes, pertes sur 30 s, chemin, réseau, image, mesures, son) tient dans la fenêtre, à chaque interface, en
    /// français et en anglais ; la croix le ferme. `KN_SHOTS=dossier` y écrit les captures.
    #[test]
    fn statistics_panel_is_complete_and_fits() {
        let dir = std::env::var_os("KN_SHOTS").map(std::path::PathBuf::from);
        for en in [false, true] {
            crate::i18n::force_english(en);
            for (layout, w, h, name) in [(Layout::Desktop, 1280, 800, "bureau"), (Layout::Desktop, 960, 600, "fenetre"), (Layout::Handheld, 1280, 800, "deck"), (Layout::Tv, 1920, 1080, "salon")] {
                let mut app = demo(en, layout);
                let mut s = session(&app);
                s.menu = false;
                s.show_stats = true;
                s.camera_line = Some("1280 × 720 · 30 i/s · H.264 · 1,4 Mbit/s".into());
                app.set_session(Some(s));
                app.screen = Screen::Session;
                let mut cv = Canvas::new();
                cv.resize(w, h, 1.0);
                let hits = ui::draw(&app, &mut cv);
                let close = hits.iter().find(|(t, _)| *t == Target::StatsClose).unwrap_or_else(|| panic!("{name} {en} : croix")).1;
                assert!(close.x + close.w <= w as f32 && close.y >= 0.0, "{name} {en} : {close:?}");
                if let Some(d) = &dir {
                    let _ = std::fs::create_dir_all(d);
                    shot(&mut app, &mut cv, Some(&demo_image(1)), d, &format!("stats-{name}-{}", if en { "en" } else { "fr" }));
                }
                app.activate(Target::StatsClose);
                assert!(!app.session().unwrap().show_stats, "{name} : la croix ferme");
            }
        }
        crate::i18n::force_english(false);
    }

    /// Les captures de plusieurs écrans se produisent, dans les deux langues.
    #[test]
    fn several_displays_shots() {
        let dir = std::env::temp_dir().join(format!("kn-linux-ecrans-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        for en in [false, true] {
            let mut app = demo(en, Layout::Desktop);
            let mut cv = Canvas::new();
            cv.resize(1280, 800, 1.0);
            multi_shots(&mut app, &mut cv, &demo_image(3), &dir, "bureau");
        }
        assert!(dir.join("bureau-16c-ecran-non-cree.png").exists() && dir.join("bureau-15e-reglages-statistiques-ecrans.png").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Les sept rubriques des réglages de l'ordinateur se dessinent aux trois
    /// interfaces, avec et sans dernière session, Station ancienne comprise.
    #[test]
    fn host_sections_draw() {
        for (layout, w, h) in [(Layout::Desktop, 960, 600), (Layout::Handheld, 1280, 800), (Layout::Tv, 1920, 1080)] {
            let mut app = demo(true, layout);
            let mut cv = Canvas::new();
            cv.resize(w, h, 1.0);
            for s in crate::app::HOST_SECTIONS {
                app.open_host_section(s, Screen::Home);
                app.hits = ui::draw(&app, &mut cv);
            }
            app.live.get_mut("a").unwrap().station = Some(StationLive { version: "0.4.9".into(), ..Default::default() });
            app.store.host_mut("a").unwrap().last = None;
            app.open_host_section(Section::Station, Screen::Home);
            app.hits = ui::draw(&app, &mut cv);
            assert!(!app.hits.iter().any(|(t, _)| *t == Target::Setting(Setting::StationRestart)), "Station ancienne : pas de redémarrage");
            app.open_host_section(Section::Statistics, Screen::Home);
            ui::draw(&app, &mut cv);
        }
    }

    /// Le bureau : survol puis clic sur un segment de profil.
    #[test]
    fn desktop_mouse() {
        let mut app = demo(false, Layout::Desktop);
        let mut cv = Canvas::new();
        cv.resize(1280, 800, 1.0);
        app.go(Screen::Home);
        app.hits = ui::draw(&app, &mut cv);
        let (_, r) = *app.hits.iter().find(|(t, _)| *t == Target::Chip(Profile::Max)).unwrap();
        let acts = app.pointer_click(r.x + 2.0, r.y + 2.0);
        assert_eq!(acts, vec![crate::app::Action::Save]);
        assert_eq!(app.selected().unwrap().settings.profile, Profile::Max);
    }

    // MARK: - Le relais

    /// Les captures du relais se produisent au bureau et au salon, dans les deux langues.
    #[test]
    fn relay_shots_are_produced() {
        let dir = std::env::temp_dir().join(format!("kn-linux-relais-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        for (layout, prefix, size) in [(Layout::Desktop, "bureau", (1280, 800)), (Layout::Tv, "salon", (1280, 720))] {
            for en in [false, true] {
                let mut app = demo(en, layout);
                let mut cv = Canvas::new();
                cv.resize(size.0, size.1, 1.0);
                relay_shots(&mut app, &mut cv, &demo_image(3), &dir, prefix);
            }
        }
        for n in ["01f-accueil-hors-de-chez-vous", "20g-rejoindre-attente", "21k-partage-relais", "21n-partage-relais-complet", "23-session-relais", "23c-invite-relais"] {
            assert!(dir.join(format!("bureau-{n}.png")).exists() && dir.join(format!("salon-{n}.png")).exists(), "{n}");
        }
        crate::i18n::force_english(false);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Le panneau de l'hôte avec le relais joint, quatre « places » (deux invités et deux demandes) ou quatre invités et
    /// trois demandes, tient dans la fenêtre la plus basse (960 × 600) : chaque bouton qu'il inscrit y est entier, les
    /// demandes ont « Accepter » et « Refuser », rien ne se chevauche.
    #[test]
    fn share_panel_with_requests_fits_the_smallest_window() {
        for (guests, requests) in [(2usize, 2usize), (4, 3)] {
            let (mut app, mut cv) = hosting(0, (960, 600));
            let mut view = relay_view(Some(ShareRelay::Joined));
            view.guests.truncate(2);
            while view.guests.iter().filter(|g| !g.pending).count() < guests {
                view.guests.insert(0, ShareGuest { id: format!("x{}", view.guests.len()), name: "Zoé".into(), app: "mac".into(), ..Default::default() });
            }
            while view.guests.iter().filter(|g| g.pending).count() < requests {
                view.guests.push(ShareGuest { id: format!("y{}", view.guests.len()), name: "Luc".into(), app: "web".into(), pending: true, via_relay: true, ..Default::default() });
            }
            app.session_mut().unwrap().share = Some(view.clone());
            let hits = ui::draw(&app, &mut cv);
            let rect = |t: Target| hits.iter().find(|(h, _)| *h == t).unwrap_or_else(|| panic!("{t:?} absent du panneau ({guests} invités, {requests} demandes)")).1;
            let mut need = vec![Target::ShareClose, Target::ShareCopy, Target::ShareNewCode, Target::ShareStop];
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
                assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= 960.0 && r.y + r.h <= 600.0 - 8.0, "{t:?} dépasse la fenêtre ({guests} invités, {requests} demandes) : {r:?}");
            }
            for (i, a) in rects.iter().enumerate() {
                for (j, b) in rects.iter().enumerate().skip(i + 1) {
                    let overlap = a.x < b.x + b.w - 0.5 && b.x < a.x + a.w - 0.5 && a.y < b.y + b.h - 0.5 && b.y < a.y + a.h - 0.5;
                    assert!(!overlap, "{:?} et {:?} se chevauchent ({guests} invités, {requests} demandes)", need[i], need[j]);
                }
            }
        }
    }

    /// À la manette, le panneau de l'hôte (salon, Deck) avec ses demandes reste dans l'écran : ses boutons y sont entiers.
    #[test]
    fn share_panel_with_requests_fits_a_pad_screen() {
        // Trois invités (« Accepter » actif) ou quatre (les quatre places sont prises : « Accepter » est dessiné inactif).
        for (layout, w, h, extra) in [(Layout::Handheld, 1280u32, 800u32, 1usize), (Layout::Handheld, 1280, 800, 2), (Layout::Tv, 1920, 1080, 1), (Layout::Tv, 1920, 1080, 2)] {
            let mut app = demo(false, layout);
            let mut cv = Canvas::new();
            cv.resize(w, h, 1.0);
            let mut s = session(&app);
            s.menu = false;
            s.share_panel = true;
            let mut view = relay_view(Some(ShareRelay::Joined));
            for (id, name) in [("x", "Zoé"), ("w", "Nina")].into_iter().take(extra) {
                view.guests.insert(0, ShareGuest { id: id.into(), name: name.into(), app: "mac".into(), ..Default::default() });
            }
            assert_eq!(view.full(), extra == 2);
            s.share = Some(view.clone());
            app.set_session(Some(s));
            app.screen = Screen::Session;
            let hits = ui::draw(&app, &mut cv);
            for (i, g) in view.guests.iter().enumerate().filter(|(_, g)| g.pending) {
                // Les quatre places prises : « Accepter » n'est pas inscrit (ni focus ni clic), « Refuser » l'est.
                assert_eq!(hits.iter().any(|(h, _)| *h == Target::ShareAccept(i)), !view.full(), "« Accepter » inactif quand les quatre places sont prises");
                for t in [Target::ShareAccept(i), Target::ShareRefuse(i)].into_iter().filter(|t| !(view.full() && matches!(t, Target::ShareAccept(_)))) {
                    let r = hits.iter().find(|(h, _)| *h == t).unwrap_or_else(|| panic!("{t:?} absent")).1;
                    assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= w as f32 && r.y + r.h <= h as f32 - 56.0, "{t:?} hors de l'écran de {layout:?} : {r:?} ({})", g.name);
                }
            }
        }
    }

    /// Une session par le relais montre sa puce « Par le relais » dans la barre, ses statistiques leur ligne « Chemin » ;
    /// directe, rien de plus.
    #[test]
    fn a_session_through_the_relay_says_so() {
        crate::i18n::force_english(false);
        let mut app = demo(false, Layout::Desktop);
        let mut cv = Canvas::new();
        cv.resize(1280, 800, 1.0);
        let lit = |app: &App, cv: &mut Canvas| {
            cv.clear(crate::ui::theme::INK_BG);
            ui::draw(app, cv);
            cv.pix.data().chunks(4).filter(|p| p[3] > 0).count()
        };
        let mut s = session(&app);
        s.menu = false;
        s.bar = true;
        s.show_stats = true;
        app.set_session(Some(s));
        app.screen = Screen::Session;
        app.pointer = Some((700.0, 20.0));
        let direct = lit(&app, &mut cv);
        app.session_mut().unwrap().route = Some(relayed(PathKind::Relay));
        let relay = lit(&app, &mut cv);
        assert_ne!(direct, relay, "la puce et le chemin se dessinent");
    }

    // MARK: - KyberNow Share

    /// Un hôte au bureau, partage ouvert, panneau déployé, `n` invités, dans une fenêtre de `(w, h)` points.
    fn hosting(n: usize, size: (u32, u32)) -> (App, Canvas) {
        crate::i18n::force_english(false);
        let mut app = demo(false, Layout::Desktop);
        let mut cv = Canvas::new();
        cv.resize(size.0, size.1, 1.0);
        let mut view = shared_view();
        view.guests.truncate(n);
        while view.guests.len() < n {
            view.guests.push(ShareGuest { id: format!("x{}", view.guests.len()), name: "Zoé".into(), role: ShareRole::Spectator, app: "android".into(), since: None, quality: None, ..Default::default() });
        }
        let mut s = session(&app);
        s.menu = false;
        s.relative = false;
        s.bar = true;
        s.bar_menu = Some(BarMenu::Share);
        s.share = Some(view);
        s.opened_at = Some(Instant::now() - Duration::from_secs(30));
        app.set_session(Some(s));
        app.screen = Screen::Session;
        app.pointer = Some((size.0 as f32 / 2.0, 20.0));
        (app, cv)
    }

    /// Le panneau de l'hôte au bureau tient dans la fenêtre la plus basse (960 × 600) avec quatre invités, chaque
    /// bouton qu'il inscrit y est entier ; il a tout ce que dit link-ui : code, QR code, aide, invités, actions, boutons du bas.
    /// Chaque invité a ses deux boutons de droits et « Retirer », sans chevauchement, dans la largeur du panneau.
    #[test]
    fn share_panel_fits_the_smallest_window() {
        let (app, mut cv) = hosting(4, (960, 600));
        let hits = ui::draw(&app, &mut cv);
        let rect = |t: Target| hits.iter().find(|(h, _)| *h == t).unwrap_or_else(|| panic!("{t:?} absent du panneau")).1;
        let mut need = vec![Target::ShareClose, Target::ShareCopy, Target::ShareNewCode, Target::ShareStop];
        for i in 0..4 {
            need.extend([Target::SharePads(i), Target::ShareKbm(i), Target::ShareKick(i)]);
        }
        for t in need {
            let r = rect(t);
            assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= 960.0 && r.y + r.h <= 600.0, "{t:?} sort de la fenêtre : {r:?}");
        }
        // Sur une ligne : manettes, clavier et souris, « Retirer », côte à côte et dans la largeur du panneau.
        let right = rect(Target::ShareStop);
        for i in 0..4 {
            let (p, k, x) = (rect(Target::SharePads(i)), rect(Target::ShareKbm(i)), rect(Target::ShareKick(i)));
            assert!(p.x + p.w <= k.x && k.x + k.w <= x.x, "ligne {i} : boutons qui se chevauchent : {p:?} {k:?} {x:?}");
            assert!(x.x + x.w <= right.x + right.w, "ligne {i} : « Retirer » sort du panneau : {x:?} contre {right:?}");
        }
        // Le panneau ne chevauche pas la barre, et le bouton du bas est sous le dernier invité.
        let bottom = rect(Target::ShareKick(3));
        let foot = rect(Target::ShareNewCode);
        assert!(foot.y >= bottom.y + bottom.h);
        // Sans invité : « Personne pour l'instant. » et rien à faire sur une ligne.
        let (app, mut cv) = hosting(0, (1280, 800));
        let hits = ui::draw(&app, &mut cv);
        assert!(hits.iter().all(|(t, _)| !matches!(t, Target::SharePads(_) | Target::ShareKbm(_) | Target::ShareKick(_))));
        assert!(hits.iter().any(|(t, _)| *t == Target::ShareStop));
    }

    /// À la manette, le panneau prend l'image : ses boutons sont entiers à l'écran, sans « Copier le lien » ni croix
    /// (pas de presse-papiers utile, B referme) ; au salon comme au Deck.
    #[test]
    fn share_panel_on_a_pad_has_no_copy() {
        for (layout, size) in [(Layout::Handheld, (1280, 800)), (Layout::Tv, (1920, 1080))] {
            crate::i18n::force_english(false);
            let mut app = demo(false, layout);
            let mut cv = Canvas::new();
            cv.resize(size.0, size.1, 1.0);
            let mut s = session(&app);
            s.menu = false;
            s.share = Some(shared_view());
            s.share_panel = true;
            app.set_session(Some(s));
            app.screen = Screen::Session;
            assert!(ui::session_overlay_visible(&app), "le panneau est une surimpression");
            let hits = ui::draw(&app, &mut cv);
            assert!(hits.iter().all(|(t, _)| *t != Target::ShareCopy && *t != Target::ShareClose));
            for (t, r) in &hits {
                assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= size.0 as f32 && r.y + r.h <= (size.1 - 40) as f32, "{layout:?} : {t:?} sort de l'écran : {r:?}");
            }
            assert!(hits.iter().any(|(t, _)| *t == Target::ShareStop) && hits.iter().any(|(t, _)| *t == Target::ShareKick(3)));
        }
    }

    /// La barre d'un hôte propose « Partager » (éteint sans Station qui partage), celle d'un invité n'a ni profil ni
    /// « Partager » ; le clavier et la souris n'y sont qu'avec ce rôle ; « Quitter le partage » remplace « Se déconnecter ».
    #[test]
    fn bar_of_a_host_and_of_a_guest() {
        crate::i18n::force_english(false);
        let mut app = demo(false, Layout::Desktop);
        let mut cv = Canvas::new();
        cv.resize(1280, 800, 1.0);
        let mut s = session(&app);
        s.menu = false;
        s.relative = false;
        s.bar = true;
        s.opened_at = Some(Instant::now() - Duration::from_secs(30));
        app.set_session(Some(s));
        app.screen = Screen::Session;
        let hits = ui::draw(&app, &mut cv);
        for t in [Target::BarProfile, Target::BarKeys, Target::BarMouse, Target::BarShare, Target::BarQuit] {
            assert!(hits.iter().any(|(h, _)| *h == t), "{t:?} manque à la barre de l'hôte");
        }
        // Le partage ouvert : la pastille « 4 invités » rouvre le panneau ; elle a sa cible (un arrêt de plus au clavier).
        app.session_mut().unwrap().share = Some(shared_view());
        let hits = ui::draw(&app, &mut cv);
        assert_eq!(hits.iter().filter(|(h, _)| *h == Target::BarShare).count(), 1);
        assert_eq!(hits.iter().filter(|(h, _)| *h == Target::BarSharePill).count(), 1);
        // Au clavier, un seul anneau : chaque élément a sa cible.
        let targets: Vec<_> = hits.iter().map(|(t, _)| *t).filter(|t| matches!(t, Target::BarShare | Target::BarSharePill | Target::BarShareRequests)).collect();
        assert!(targets.windows(2).all(|w| w[0] != w[1]), "{targets:?}");
        // Un invité, avec chacun des quatre rôles : touches et souris seulement avec le clavier et la souris.
        for role in [ShareRole::Spectator, ShareRole::Player, ShareRole::Kbm, ShareRole::PlayerKbm] {
            let keys = role.kbm();
            let mut g = guest_session(role);
            g.bar = true;
            app.set_session(Some(g));
            let hits = ui::draw(&app, &mut cv);
            for t in [Target::BarProfile, Target::BarShare, Target::BarComputers, Target::BarPick(Profile::Jeu)] {
                assert!(hits.iter().all(|(h, _)| *h != t), "{role:?} : {t:?} n'a pas sa place à la barre d'un invité");
            }
            assert_eq!(hits.iter().any(|(h, _)| *h == Target::BarKeys), keys, "{role:?} : touches");
            assert_eq!(hits.iter().any(|(h, _)| *h == Target::BarMouse), keys, "{role:?} : souris");
            assert!(hits.iter().any(|(h, _)| *h == Target::BarQuit) && hits.iter().any(|(h, _)| *h == Target::BarFullscreen));
        }
        // La zone du geste suit la largeur de la barre réduite.
        let g = guest_session(ShareRole::Spectator);
        app.set_session(Some(g));
        let s = app.session().unwrap().clone();
        assert!(ui::at_bar_edge(&mut cv, &app, &s, 1280.0, 640.0, 0.0));
    }

    /// « Stylet : Pression / Souris » (docs/link-ui.md) : la ligne « Stylet » du menu de la souris et la tuile du menu
    /// n'existent que quand le cœur les montre (`pen_shown`) ; les deux choix sous ceux de la souris, le menu dans la
    /// fenêtre la plus étroite.
    #[test]
    fn pen_row_only_when_shown() {
        crate::i18n::force_english(false);
        let mut app = demo(false, Layout::Desktop);
        let mut cv = Canvas::new();
        for size in [(1280, 800), (960, 600)] {
            cv.resize(size.0, size.1, 1.0);
            let mut s = session(&app);
            s.menu = false;
            s.relative = false;
            s.bar = true;
            s.bar_menu = Some(BarMenu::Mouse);
            s.opened_at = Some(Instant::now() - Duration::from_secs(30));
            app.set_session(Some(s));
            app.screen = Screen::Session;
            let pens = |hits: &[(Target, crate::app::Rect)]| hits.iter().filter(|(t, _)| matches!(t, Target::BarPenPick(_))).map(|(t, r)| (*t, *r)).collect::<Vec<_>>();
            let hits = ui::draw(&app, &mut cv);
            assert!(pens(hits.as_slice()).is_empty(), "sans stylet : pas de ligne « Stylet »");
            assert_eq!(hits.iter().filter(|(t, _)| matches!(t, Target::BarMousePick(_))).count(), 3);
            app.session_mut().unwrap().pen_shown = true;
            let hits = ui::draw(&app, &mut cv);
            let pen = pens(hits.as_slice());
            assert_eq!(pen.iter().map(|p| p.0).collect::<Vec<_>>(), vec![Target::BarPenPick(0), Target::BarPenPick(1)], "{size:?}");
            let last_mouse = hits.iter().filter(|(t, _)| matches!(t, Target::BarMousePick(_))).map(|(_, r)| r.y + r.h).fold(0.0f32, f32::max);
            assert!(pen.iter().all(|(_, r)| r.y >= last_mouse && r.y + r.h <= size.1 as f32 && r.x >= 0.0 && r.x + r.w <= size.0 as f32), "{size:?} : {pen:?}");
            // La tuile du menu à la manette, avec la même règle.
            let mut s = app.session().unwrap().clone();
            s.bar_menu = None;
            s.menu = true;
            app.set_session(Some(s));
            let tiles = ui::draw(&app, &mut cv);
            assert!(tiles.iter().any(|(t, _)| *t == Target::Menu(MenuItem::Pen)));
            app.session_mut().unwrap().pen_shown = false;
            let tiles = ui::draw(&app, &mut cv);
            assert!(tiles.iter().all(|(t, _)| *t != Target::Menu(MenuItem::Pen)));
        }
    }

    /// « Qualité de l'image » d'un invité, au bureau : une puce dans la barre (la qualité reçue), les cinq choix dans son
    /// menu ; l'hôte n'en a pas. Même dans la fenêtre la plus étroite (960 points), avec tous les droits et la qualité reçue
    /// la plus longue, la barre reste dans la fenêtre.
    #[test]
    fn picture_quality_on_the_bar_of_a_guest() {
        crate::i18n::force_english(false);
        for size in [(960u32, 600u32), (1280, 800)] {
            let mut app = demo(false, Layout::Desktop);
            let mut cv = Canvas::new();
            cv.resize(size.0, size.1, 1.0);
            let mut host = session(&app);
            host.menu = false;
            host.bar = true;
            app.set_session(Some(host));
            app.screen = Screen::Session;
            let hits = ui::draw(&app, &mut cv);
            assert!(hits.iter().all(|(t, _)| !matches!(t, Target::BarQuality | Target::QualityPick(_))), "{size:?} : l'hôte n'a pas de qualité d'image");
            for role in [ShareRole::Spectator, ShareRole::PlayerKbm] {
                let mut g = guest_session(role);
                g.bar = true;
                if let Some(u) = g.guest.as_mut() {
                    u.quality = ShareQuality::Host;
                    u.image = Some("2160p · 120 Hz".into());
                }
                app.set_session(Some(g));
                let hits = ui::draw(&app, &mut cv);
                assert_eq!(hits.iter().filter(|(t, _)| *t == Target::BarQuality).count(), 1, "{size:?} {role:?} : la puce");
                assert!(hits.iter().all(|(t, _)| !matches!(t, Target::QualityPick(_))), "menu fermé");
                for (t, r) in &hits {
                    assert!(r.x >= 0.0 && r.x + r.w <= size.0 as f32, "{size:?} {role:?} : {t:?} sort de la fenêtre : {r:?}");
                }
                // Le menu : les cinq choix, dans la fenêtre, chacun choisissable.
                app.session_mut().unwrap().bar_menu = Some(BarMenu::Quality);
                let hits = ui::draw(&app, &mut cv);
                let picks: Vec<_> = hits.iter().filter(|(t, _)| matches!(t, Target::QualityPick(_))).collect();
                assert_eq!(picks.len(), ShareQuality::ALL.len(), "{size:?} {role:?}");
                for (t, r) in &picks {
                    assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= size.0 as f32 && r.y + r.h <= size.1 as f32, "{size:?} : {t:?} sort : {r:?}");
                }
            }
        }
    }

    /// « Qualité de l'image » d'un invité à la manette : la tuile du menu (sa qualité reçue en sous-titre), puis le panneau des
    /// cinq choix ; rien de cela pour l'hôte.
    #[test]
    fn picture_quality_in_the_menu_of_a_guest() {
        crate::i18n::force_english(false);
        for (layout, size) in [(Layout::Handheld, (1280u32, 800u32)), (Layout::Tv, (1920, 1080))] {
            let mut app = demo(false, layout);
            let mut cv = Canvas::new();
            cv.resize(size.0, size.1, 1.0);
            let mut host = session(&app);
            host.menu = true;
            app.set_session(Some(host));
            app.screen = Screen::Session;
            assert!(ui::draw(&app, &mut cv).iter().all(|(t, _)| *t != Target::Menu(MenuItem::Quality)), "{layout:?} : pas pour l'hôte");
            let mut g = guest_session(ShareRole::PlayerKbm);
            g.menu = true;
            app.set_session(Some(g));
            let hits = ui::draw(&app, &mut cv);
            let tile = hits.iter().find(|(t, _)| *t == Target::Menu(MenuItem::Quality)).unwrap_or_else(|| panic!("{layout:?} : la tuile")).1;
            assert!(tile.x + tile.w <= size.0 as f32 && tile.y + tile.h <= size.1 as f32, "{layout:?} : {tile:?}");
            // Le panneau.
            app.activate(Target::Menu(MenuItem::Quality));
            let hits = ui::draw(&app, &mut cv);
            let picks: Vec<_> = hits.iter().filter(|(t, _)| matches!(t, Target::QualityPick(_))).collect();
            assert_eq!(picks.len(), ShareQuality::ALL.len(), "{layout:?}");
            for (t, r) in &picks {
                assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= size.0 as f32 && r.y + r.h <= size.1 as f32, "{layout:?} : {t:?} sort : {r:?}");
            }
            assert_eq!(app.focus, Target::QualityPick(ShareQuality::Auto));
            assert!(hits.iter().all(|(t, _)| !matches!(t, Target::Menu(_) | Target::ShareNewCode)), "{layout:?} : rien d'autre que les choix");
        }
    }

    /// Le menu à la manette d'un invité : « Quitter le partage » en dernier, rien d'un hôte (profils, « Alléger », « Partager »),
    /// le clavier, la souris et la manette en souris seulement avec ce rôle ; celui d'un hôte a la tuile « Partager ».
    #[test]
    fn menu_of_a_guest_and_of_a_host() {
        crate::i18n::force_english(false);
        let mut app = demo(false, Layout::Handheld);
        let mut cv = Canvas::new();
        cv.resize(1280, 800, 1.0);
        let items = |app: &App, cv: &mut Canvas| -> Vec<Target> { ui::draw(app, cv).into_iter().map(|(t, _)| t).filter(|t| matches!(t, Target::Menu(_))).collect() };
        let mut host = session(&app);
        host.menu = true;
        app.set_session(Some(host));
        app.screen = Screen::Session;
        let t = items(&app, &mut cv);
        assert!(t.contains(&Target::Menu(MenuItem::Share)) && t.contains(&Target::Menu(MenuItem::Profile(Profile::Bureau))));
        assert_eq!(t.last(), Some(&Target::Menu(MenuItem::Disconnect)));
        for role in [ShareRole::Spectator, ShareRole::Player, ShareRole::Kbm, ShareRole::PlayerKbm] {
            let mut g = guest_session(role);
            g.menu = true;
            app.set_session(Some(g));
            let t = items(&app, &mut cv);
            assert!(t.iter().all(|i| !matches!(i, Target::Menu(MenuItem::Share | MenuItem::Light | MenuItem::Profile(_)))), "{role:?} : {t:?}");
            assert_eq!(t.contains(&Target::Menu(MenuItem::Keys)), role.kbm(), "{role:?}");
            assert_eq!(t.contains(&Target::Menu(MenuItem::Keyboard)), role.kbm(), "{role:?}");
            assert_eq!(t.contains(&Target::Menu(MenuItem::PadMouse)), role.kbm(), "{role:?}");
            assert_eq!(t.contains(&Target::Menu(MenuItem::Gamepads)), role.pads(), "{role:?} : les manettes seulement avec les manettes");
            assert_eq!(t.last(), Some(&Target::Menu(MenuItem::Disconnect)));
            assert!(t.contains(&Target::Menu(MenuItem::Resume)) && t.contains(&Target::Menu(MenuItem::Sound)) && t.contains(&Target::Menu(MenuItem::Stats)));
        }
    }

    /// « Rejoindre un partage » se dessine pour chaque interface : les champs, « Rejoindre », et à la manette le pavé qui suit le champ
    /// (chiffres pour le code, lettres pour le prénom) ; rien ne sort de l'écran.
    #[test]
    fn join_screen_draws_for_every_interface() {
        for (layout, size) in [(Layout::Desktop, (960, 600)), (Layout::Desktop, (1280, 800)), (Layout::Handheld, (1280, 800)), (Layout::Tv, (1920, 1080))] {
            crate::i18n::force_english(false);
            let mut app = demo(false, layout);
            let mut cv = Canvas::new();
            cv.resize(size.0, size.1, 1.0);
            app.join = JoinState { name: "Atelier de Léa".into(), message: Some("Aucun partage avec ce code sur le réseau.".into()), ..JoinState::new() };
            app.go(Screen::Join);
            let hits = ui::draw(&app, &mut cv);
            for t in [Target::JoinCode, Target::JoinName, Target::JoinGo] {
                assert!(hits.iter().any(|(h, _)| *h == t), "{layout:?} : {t:?}");
            }
            // « Qualité de l'image » : les cinq choix, sous le prénom ; à la manette, ils ne passent pas sous le pavé.
            let quality: Vec<crate::app::Rect> = ShareQuality::ALL.iter().map(|q| hits.iter().find(|(h, _)| *h == Target::JoinQuality(*q)).unwrap_or_else(|| panic!("{layout:?} : {q:?}")).1).collect();
            if layout.console() {
                let pad_x = hits.iter().filter(|(t, _)| matches!(t, Target::Key(_))).map(|(_, r)| r.x).fold(f32::MAX, f32::min);
                let last = quality.last().unwrap();
                assert!(last.x + last.w < pad_x, "{layout:?} : les choix passent sous le pavé ({} > {pad_x})", last.x + last.w);
            }
            for (t, r) in &hits {
                assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= size.0 as f32 && r.y + r.h <= size.1 as f32, "{layout:?} {size:?} : {t:?} sort de l'écran : {r:?}");
            }
            let digits = hits.iter().filter(|(t, _)| matches!(t, Target::Key(c) if c.is_ascii_digit())).count();
            if layout.console() {
                assert_eq!(digits, 10, "le pavé des chiffres");
                assert!(hits.iter().all(|(t, _)| *t != Target::Key('q')));
                app.join.field = JoinField::Name;
                let hits = ui::draw(&app, &mut cv);
                assert!(hits.iter().any(|(t, _)| *t == Target::Key('q')) && hits.iter().any(|(t, _)| *t == Target::KeyShift) && hits.iter().any(|(t, _)| *t == Target::Key(' ')));
            } else {
                assert_eq!(digits, 0, "au bureau, le clavier");
            }
        }
    }

    /// Sur l'accueil, « Rejoindre avec un code » est à côté de « Ajouter un ordinateur » (deux cartes dans la place d'une),
    /// et le Select (⧉) le porte à la manette ; sans ordinateur, un bouton à côté de l'ajout.
    #[test]
    fn home_offers_to_join() {
        for layout in [Layout::Desktop, Layout::Handheld, Layout::Tv] {
            crate::i18n::force_english(false);
            let mut app = demo(false, layout);
            let mut cv = Canvas::new();
            let size = if layout == Layout::Tv { (1920, 1080) } else { (1280, 800) };
            cv.resize(size.0, size.1, 1.0);
            app.go(Screen::Home);
            let hits = ui::draw(&app, &mut cv);
            let add = hits.iter().find(|(t, _)| *t == Target::AddCard).expect("ajouter").1;
            let join = hits.iter().find(|(t, _)| *t == Target::JoinCard).expect("rejoindre").1;
            assert!((add.x - join.x).abs() < 1.0 && join.y >= add.y + add.h, "{layout:?} : une carte sous l'autre");
            // Les ordinateurs gardent leur place : trois cartes d'ordinateur et la paire.
            assert_eq!(hits.iter().filter(|(t, _)| matches!(t, Target::Host(_))).count(), 3);
            let mut empty = App::new(Store::default(), layout);
            empty.machine = app.machine.clone();
            empty.go(Screen::Home);
            let hits = ui::draw(&empty, &mut cv);
            assert!(hits.iter().any(|(t, _)| *t == Target::AddCard) && hits.iter().any(|(t, _)| *t == Target::JoinCard), "{layout:?} : accueil vide");
        }
    }

    /// La barre d'un hôte qui partage, avec « Ordinateurs » et « Garder le son » (plusieurs sessions) et les quatre
    /// invités, tient dans la fenêtre la plus étroite (960 points) : « Partager » et sa pastille « 4 invités »
    /// restent entiers (sinon la pastille, qui rouvre le panneau, sortirait de la fenêtre).
    #[test]
    fn bar_with_a_share_fits_the_narrowest_window() {
        let (mut app, mut cv) = hosting(4, (960, 600));
        let mut second = SessionUi::new(2, "c", "Mini du bureau", Profile::Bureau, false, false, 1);
        second.phase = Phase::Streaming;
        app.open_session(second);
        app.activate_session(1);
        app.session_mut().unwrap().bar = true;
        app.session_mut().unwrap().bar_menu = None;
        let hits = ui::draw(&app, &mut cv);
        let shares: Vec<_> = hits.iter().filter(|(t, _)| matches!(t, Target::BarShare | Target::BarSharePill)).map(|(_, r)| *r).collect();
        assert_eq!(shares.len(), 2, "le bouton et la pastille");
        for (t, r) in &hits {
            assert!(r.x >= 0.0 && r.x + r.w <= 960.0, "{t:?} sort de la fenêtre étroite : {r:?}");
        }
        // Partage ouvert sans invité : le bouton seul, pas de pastille « 0 invité ».
        let (mut app, mut cv) = hosting(0, (960, 600));
        app.session_mut().unwrap().bar_menu = None;
        let hits = ui::draw(&app, &mut cv);
        assert_eq!(hits.iter().filter(|(t, _)| *t == Target::BarShare).count(), 1);
    }

    /// Le panneau d'un hôte dont le partage est ouvert propose à chaque invité les deux droits, quel que soit son rôle
    /// (spectateur, manettes, clavier et souris, les deux) : « Donner » ou « Reprendre les manettes », « Donner » ou
    /// « Reprendre le clavier et la souris », puis « Retirer » ; jamais « Faire jouer » ni « Faire regarder ».
    #[test]
    fn share_panel_offers_both_rights_to_every_guest() {
        let (app, mut cv) = hosting(4, (1280, 800));
        let hits = ui::draw(&app, &mut cv);
        let has = |t: Target| hits.iter().any(|(h, _)| *h == t);
        for i in 0..4 {
            assert!(has(Target::SharePads(i)) && has(Target::ShareKbm(i)) && has(Target::ShareKick(i)), "invité {i}");
        }
        // Un seul bouton par droit et par invité : trois cibles par ligne, pas une de plus.
        let per_guest = hits.iter().filter(|(t, _)| matches!(t, Target::SharePads(_) | Target::ShareKbm(_) | Target::ShareKick(_))).count();
        assert_eq!(per_guest, 12);
    }

    /// Partage impossible : à la souris le bouton de la barre est estompé et son infobulle dit pourquoi ; sur l'interface
    /// de console la tuile « Partager » est estompée, se choisit, et le panneau qu'elle ouvre est réduit à la raison
    /// (ni code, ni invités) ; avant la réponse d'Admin, ni l'un ni l'autre n'est estompé.
    #[test]
    fn share_unavailable_is_dimmed_and_says_why() {
        crate::i18n::force_english(false);
        let reason = |a: ShareAvail| a.text().unwrap();
        // Le bureau.
        let (mut app, mut cv) = streaming(Layout::Desktop);
        app.session_mut().unwrap().bar = true;
        let share_rect = |app: &App, cv: &mut Canvas| ui::draw(app, cv).iter().find(|(t, _)| *t == Target::BarShare).map(|(_, r)| *r).unwrap();
        // Le pixel du bouton : la couleur de l'icône (estompée, ou non).
        let icon_ink = |app: &App, cv: &mut Canvas, r: crate::app::Rect| {
            ui::draw(app, cv);
            let mut best = 0u32;
            for y in (r.y as u32 + 8)..(r.y as u32 + 26) {
                for x in (r.x as u32 + 8)..(r.x as u32 + 26) {
                    let p = cv.pix.pixel(x, y).unwrap();
                    best = best.max(p.red() as u32 + p.green() as u32 + p.blue() as u32);
                }
            }
            best
        };
        app.live.get_mut("a").unwrap().share = None;
        let r = share_rect(&app, &mut cv);
        let unknown = icon_ink(&app, &mut cv, r);
        app.live.get_mut("a").unwrap().share = Some(ShareAvail::Available);
        let available = icon_ink(&app, &mut cv, r);
        assert_eq!(unknown, available, "avant la réponse d'Admin, le bouton n'est pas estompé");
        app.live.get_mut("a").unwrap().share = Some(ShareAvail::Unsupported);
        assert!(icon_ink(&app, &mut cv, r) < available, "estompé");
        // L'infobulle : la raison, sous la barre, au survol.
        app.pointer = Some((r.x + r.w / 2.0, r.y + r.h / 2.0));
        ui::draw(&app, &mut cv);
        assert!(cv.pix.pixel((r.x + r.w / 2.0) as u32, 46 + 4 + 13).unwrap().alpha() > 0, "{}", reason(ShareAvail::Unsupported));
        // La console : la tuile est choisissable, le panneau est réduit à la raison.
        for layout in [Layout::Handheld, Layout::Tv] {
            let (mut app, mut cv) = streaming(layout);
            app.live.get_mut("a").unwrap().share = Some(ShareAvail::Disabled);
            app.session_mut().unwrap().menu = true;
            let hits = ui::draw(&app, &mut cv);
            assert!(hits.iter().any(|(t, _)| *t == Target::Menu(MenuItem::Share)), "{layout:?} : la tuile se choisit");
            app.activate(Target::Menu(MenuItem::Share));
            assert!(app.session().unwrap().share_panel);
            let hits = ui::draw(&app, &mut cv);
            assert!(hits.iter().all(|(t, _)| !matches!(t, Target::ShareNewCode | Target::ShareStop | Target::ShareKick(_))), "{layout:?} : rien d'autre que la raison");
        }
    }

    /// Le refus du cœur sous « Rejoindre » (jusqu'à deux lignes : un refus long d'Admin) reste dans la fenêtre
    /// la plus basse (960 × 600), sous le bouton.
    #[test]
    fn join_refusal_fits_the_smallest_window() {
        crate::i18n::force_english(false);
        let mut app = demo(false, Layout::Desktop);
        let mut cv = Canvas::new();
        cv.resize(960, 600, 1.0);
        let long = "Admin : le partage demandé n'existe plus sur cet ordinateur ; vérifiez le code affiché chez la personne qui partage, puis réessayez dans un instant (412).";
        app.join = JoinState { name: "Atelier de Léa".into(), code: "482917".into(), message: Some(long.into()), ..JoinState::new() };
        app.go(Screen::Join);
        let hits = ui::draw(&app, &mut cv);
        let go = hits.iter().find(|(t, _)| *t == Target::JoinGo).expect("rejoindre").1;
        // Le texte est à droite du bouton, deux lignes de 22 points au plus : il ne sort ni du bas ni du côté de la fenêtre.
        assert!(go.y + go.h <= 600.0 && go.x + go.w + 24.0 < 960.0 / 2.0, "le bouton est dans la fenêtre : {go:?}");
        let ink_below = (go.y + go.h + 4.0) as u32..600;
        let lit = |cv: &Canvas, rows: std::ops::Range<u32>, from: u32| rows.into_iter().any(|y| (from..960u32).any(|x| cv.pix.pixel(x, y).is_some_and(|p| p.alpha() > 0 && p.red() > 150 && p.green() > 120)));
        assert!(!lit(&cv, ink_below, 0), "rien sous le bouton : le refus est à sa droite");
        assert!(lit(&cv, go.y as u32..(go.y + go.h) as u32, (go.x + go.w + 24.0) as u32), "le refus se lit à droite du bouton");
    }
}

// MARK: - Consoles PlayStation

/// Une PS5 du salon associée avec deux comptes, une PS4 avec un seul, une PS5 du réseau pas encore associée.
fn ps_demo(app: &mut App) {
    use crate::model::{PsAccount, PsConsole, PsPairing};
    use crate::ps::{PsFound, PsLive, PsState};
    app.store.ps_accounts = vec![
        PsAccount { id: "acc-lea".into(), name: Some("LeaDu75".into()), psn_id: "AAAAAAAAAAA=".into() },
        PsAccount { id: "acc-tom".into(), name: Some("Tom_42".into()), psn_id: "BBBBBBBBBBB=".into() },
    ];
    let pairing = |a: &str| PsPairing { account: a.into(), registered: serde_json::json!({}) };
    app.store.ps_consoles = vec![
        PsConsole { host_id: "A1B2C3D4E5F6".into(), name: "PS5 du salon".into(), model: "PS5".into(), pairings: vec![pairing("acc-lea"), pairing("acc-tom")], account: Some("acc-lea".into()), ..Default::default() },
        PsConsole { host_id: "0F1E2D3C4B5A".into(), name: "PS4 de la chambre".into(), model: "PS4".into(), pairings: vec![pairing("acc-lea")], account: Some("acc-lea".into()), ..Default::default() },
    ];
    app.ps.live.insert("A1B2C3D4E5F6".into(), PsLive { state: PsState::Ready, address: Some("192.168.1.110".into()), running_app: Some("Astro Bot".into()), ..Default::default() });
    app.ps.live.insert("0F1E2D3C4B5A".into(), PsLive { state: PsState::Standby, address: Some("192.168.1.111".into()), ..Default::default() });
    app.ps.found = vec![
        PsFound { host_id: "A1B2C3D4E5F6".into(), name: "PS5 du salon".into(), model: "PS5".into(), state: PsState::Ready, address: "192.168.1.110".into(), target: "ps5_v1".into(), running_app: Some("Astro Bot".into()) },
        PsFound { host_id: "99AA88BB77CC".into(), name: "PS5 de Hugo".into(), model: "PS5".into(), state: PsState::Standby, address: "192.168.1.120".into(), target: "ps5_v1".into(), running_app: None },
    ];
    app.store.selected = Some("ps:A1B2C3D4E5F6".into());
}

fn ps_session(app: &App) -> SessionUi {
    let mut s = SessionUi::new(9, "ps:A1B2C3D4E5F6", "PS5 du salon", Profile::Jeu, false, false, 1);
    s.console = Some(crate::ps::PsSessionUi { host_id: "A1B2C3D4E5F6".into(), width: 1920, height: 1080, hevc: true, max_fps: 60, target_kbps: 15_000, fps: 59.0, mbps: 12.4, lost: 3, recovered: 2, ..Default::default() });
    s.fullscreen = app.layout.console();
    s.started = Instant::now() - Duration::from_millis(2100);
    s
}

/// Le HDR, sur un écran HDR (docs/link-ui.md, « HDR ») : la puce de l'accueil allumée, éteinte, inactive avec sa
/// raison ; « en HDR » sur la ligne de l'écran ; Réglages › Image (« HDR », texte net inactif) ; « HDR » dans la barre
/// (bureau) ou le menu (console), et dans les mesures ; la puce d'une console PS5.
fn hdr_shots(app: &mut App, cv: &mut Canvas, video: &Pixmap, dir: &Path, prefix: &str) {
    use crate::app::{HdrUi, StationHdr};
    let name = |n: &str| format!("{prefix}-{n}");
    let desktop = app.layout == Layout::Desktop;
    let (selected, consoles) = (app.store.selected.clone(), app.store.ps_consoles.clone());
    app.set_session(None);
    app.pointer = None;
    app.screen_hdr = Some(crate::hdr::Luminance { max: 600.0, full_frame: 350.0, min: 0.005, sdr_white: 203.0 });
    app.store.selected = Some("a".into());
    app.live.entry("a".into()).or_default().hdr = Some(StationHdr::Available);
    app.go(Screen::Home);
    app.focus = Target::HdrChip;
    shot(app, cv, None, dir, &name("40-hdr-accueil"));
    if let Some(h) = app.store.host_mut("a") {
        h.settings.hdr = false;
    }
    shot(app, cv, None, dir, &name("40b-hdr-accueil-eteint"));
    if let Some(h) = app.store.host_mut("a") {
        h.settings.hdr = true;
    }
    app.live.entry("a".into()).or_default().hdr = Some(StationHdr::Windows);
    app.keyboard_focus = true;
    shot(app, cv, None, dir, &name("40c-hdr-accueil-inactif"));
    app.keyboard_focus = app.layout.console();
    app.live.entry("a".into()).or_default().hdr = Some(StationHdr::Available);
    app.open_host_section(Section::Picture, Screen::Home);
    shot(app, cv, None, dir, &name("40d-hdr-reglages-image"));
    // En session : « HDR » dans la barre (bureau) ou dans le menu (console), et après le format dans les mesures.
    let mut s = session(app);
    s.hdr = Some(HdrUi { on: true, reason: None });
    if let Some(st) = s.stats.as_mut() {
        st.hdr = true;
        st.mode = "3840 × 2160".into();
    }
    if desktop {
        s.menu = false;
        s.relative = false;
        s.bar = true;
        app.pointer = Some((700.0, 20.0));
    }
    s.show_stats = true;
    app.set_session(Some(s));
    app.screen = Screen::Session;
    shot(app, cv, Some(video), dir, &name("40e-hdr-session"));
    app.set_session(None);
    app.pointer = None;
    // Une console PS5 : la puce, avant « Auto ».
    ps_demo(app);
    app.go(Screen::Home);
    app.focus = Target::HdrChip;
    shot(app, cv, None, dir, &name("40f-hdr-console"));
    app.screen_hdr = None;
    app.store.selected = selected;
    app.store.ps_consoles = consoles;
    app.go(Screen::Home);
}

/// PyroWave (docs/link-ui.md, « PyroWave » ; docs/pyrowave-client-linux.md) : Réglages › Image avec PyroWave choisi
/// par câble, en Wi-Fi (avertissement), par le relais ; « Auto » par câble et sans câble ; la valeur inactive (cet
/// appareil ne le décode pas) ; le 4:4:4 avec PyroWave ; en session, le bandeau du début, la puce ambre de la barre
/// (bureau) ou la tuile du menu (console), et les statistiques (« Images perdues », « Définition ramenée »).
fn pyrowave_shots(app: &mut App, cv: &mut Canvas, video: &Pixmap, dir: &Path, prefix: &str) {
    use crate::app::NetKind;
    let name = |n: &str| format!("{prefix}-{n}");
    let desktop = app.layout == Layout::Desktop;
    let (selected, net, machine) = (app.store.selected.clone(), app.net.clone(), app.machine.clone());
    app.set_session(None);
    app.pointer = None;
    app.store.selected = Some("a".into());
    app.machine.pyrowave = true;
    let set = |app: &mut App, codec: &str, yuv444: bool| {
        if let Some(h) = app.store.host_mut("a") {
            h.pyrowave = true;
            h.settings.codec = codec.into();
            h.settings.yuv444 = yuv444;
        }
    };
    app.net.kind = NetKind::Ethernet;
    set(app, "pyrowave", true);
    app.open_host_section(Section::Picture, Screen::Home);
    app.focus = Target::Setting(crate::app::Setting::Codec);
    shot(app, cv, None, dir, &name("45-pyrowave-cable"));
    app.net.kind = NetKind::Wifi;
    set(app, "pyrowave", false);
    shot(app, cv, None, dir, &name("45b-pyrowave-wifi"));
    set(app, "auto", false);
    app.net.kind = NetKind::Ethernet;
    shot(app, cv, None, dir, &name("45c-pyrowave-auto-cable"));
    app.net.kind = NetKind::Wifi;
    shot(app, cv, None, dir, &name("45d-pyrowave-auto-wifi"));
    app.machine.pyrowave = false;
    shot(app, cv, None, dir, &name("45e-pyrowave-inactif"));
    app.machine.pyrowave = true;
    // En session, PyroWave en Wi-Fi : le bandeau du début, la puce (barre) ou la tuile (menu), les statistiques.
    set(app, "pyrowave", false);
    let mut s = session(app);
    if let Some(st) = s.stats.as_mut() {
        st.decoder = "PyroWave".into();
        st.mode = "2560 × 1440".into();
        st.mbps = 312.0;
        st.lost_frames = 1;
        st.fps = 119.0;
    }
    s.pw_wired = false;
    s.pyrowave_seen();
    if let Some(st) = s.stats.as_mut() {
        st.lowered = Some(crate::pyrowave::lowered(1920, 1080, 300));
    }
    // Le cœur le dit aussi en capsule, au moment où il ramène la définition (`Notice::ResolutionLowered`).
    s.notice = Some((crate::pyrowave::lowered(1920, 1080, 300), Instant::now()));
    if desktop {
        s.menu = false;
        s.relative = false;
        s.bar = true;
        app.pointer = Some((700.0, 20.0));
    }
    s.show_stats = true;
    app.set_session(Some(s));
    app.screen = Screen::Session;
    if !desktop {
        app.focus = Target::Menu(crate::app::MenuItem::PyroWaveHevc);
    }
    shot(app, cv, Some(video), dir, &name("45f-pyrowave-session-wifi"));
    if let Some(s) = app.session_mut() {
        s.menu = false;
        s.show_stats = false;
    }
    app.pointer = None;
    app.focus = Target::PwHevc;
    shot(app, cv, Some(video), dir, &name("45g-pyrowave-bandeau"));
    // Par câble, le réseau sature (avis `PyroWaveStrained` du cœur) : le même bandeau, titré « Le réseau sature ».
    if let Some(s) = app.session_mut() {
        s.pw_wired = true;
        s.notice = None;
        s.pyrowave_strained();
    }
    shot(app, cv, Some(video), dir, &name("45i-pyrowave-reseau-sature"));
    // Les statistiques seules (à la manette, le menu les cachait) : « Images perdues », « Définition ramenée ».
    if let Some(s) = app.session_mut() {
        s.show_stats = true;
        s.pw_banner = None;
        s.pw_wired = false;
        s.notice = None;
    }
    shot(app, cv, Some(video), dir, &name("45h-pyrowave-statistiques"));
    app.set_session(None);
    app.store.selected = selected;
    app.net = net;
    app.machine = machine;
    set(app, "auto", false);
    if let Some(h) = app.store.host_mut("a") {
        h.pyrowave = false;
    }
    app.go(Screen::Home);
}

/// Profil Auto (docs/link-ui.md, « Profil Auto et débit adaptatif ») : l'accueil avec Auto (et ses étincelles), le
/// panneau du test (en cours, ses réglages proposés, l'échec), la carte « Débit » (« Débit adaptatif », « Choisi par le
/// test du… », « Refaire le test ») et le bandeau « Autre réseau que celui du test » en session.
/// La mise à jour des Stations (docs/link-ui.md, « Mise à jour des Stations ») : le bandeau (à mettre à jour, avec le
/// focus à la manette, pendant, échec, installateur, hors de chez vous), la puce « · Mise à jour » d'une autre carte,
/// l'avis pour une Station et pour plusieurs (une à jour, une refusée, une en cours).
fn offer_shots(app: &mut App, cv: &mut Canvas, dir: &Path, prefix: &str) {
    use crate::station_offer::{OfferBanner, RowState};
    let name = |n: &str| format!("{prefix}-{n}");
    let en = crate::i18n::english();
    let selected = app.store.selected.clone();
    app.set_session(None);
    app.pointer = None;
    app.store.selected = Some("a".into());
    let before = app.live.get("a").cloned().unwrap_or_default();
    if let Some(l) = app.live.get_mut("a") {
        l.station = Some(station("0.11.2", Some("0.11.3")));
        l.offer.banner = OfferBanner::Update("0.11.3".into());
    }
    if let Some(l) = app.live.get_mut("c") {
        l.offer.chip = true;
    }
    app.go(Screen::Home);
    app.focus = if app.layout.console() { Target::OfferUpdate } else { Target::Connect };
    shot(app, cv, None, dir, &name("40-maj-station-bandeau"));
    app.station_origin = crate::station_offer::Origin::Banner;
    app.station_op = Some(StationOp { host: "a".into(), kind: StationKind::Update, step: StationStep::Asking });
    app.focus = Target::Connect;
    shot(app, cv, None, dir, &name("40b-maj-station-pendant"));
    app.station_op = Some(StationOp {
        host: "a".into(),
        kind: StationKind::Update,
        step: StationStep::Failed(if en { "The Station is taking a while to come back. Open Admin to find out more." } else { "La Station tarde à revenir. Ouvrez Admin pour en savoir plus." }.into()),
    });
    shot(app, cv, None, dir, &name("40c-maj-station-echec"));
    app.station_op = None;
    app.station_origin = Default::default();
    if let Some(l) = app.live.get_mut("a") {
        l.offer.banner = OfferBanner::Away("0.11.3".into());
    }
    shot(app, cv, None, dir, &name("40d-maj-station-hors-de-chez-vous"));
    if let Some(l) = app.live.get_mut("a") {
        l.offer.banner = OfferBanner::Setup("0.12.0".into());
    }
    shot(app, cv, None, dir, &name("40e-maj-station-installateur"));
    if let Some(l) = app.live.get_mut("a") {
        l.offer.banner = OfferBanner::None;
    }
    app.open_station_notice(vec![("a".into(), "Tour du salon".into(), "0.11.3".into())], "0.11.3");
    shot(app, cv, None, dir, &name("41-maj-station-avis"));
    app.open_station_notice(vec![("a".into(), "Tour du salon".into(), "0.11.3".into()), ("c".into(), "Bureau".into(), "0.11.3".into()), ("b".into(), "Portable".into(), "0.11.3".into())], "0.11.3");
    if let Some(n) = app.station_notice.as_mut() {
        n.rows[0].state = RowState::Done;
        n.rows[1].state = RowState::Refused("iPad".into());
        n.rows[2].state = RowState::Busy;
    }
    shot(app, cv, None, dir, &name("41b-maj-station-avis-plusieurs"));
    app.station_notice = None;
    if let Some(l) = app.live.get_mut("c") {
        l.offer.chip = false;
    }
    app.live.insert("a".into(), before);
    app.store.selected = selected;
}

fn auto_shots(app: &mut App, cv: &mut Canvas, video: &Pixmap, dir: &Path, prefix: &str) {
    use crate::autotest::{Choice, Panel, State, Step, StepState};
    let name = |n: &str| format!("{prefix}-{n}");
    let en = crate::i18n::english();
    let t = |fr: &'static str, e: &'static str| -> String { if en { e.into() } else { fr.into() } };
    let (selected, settings) = (app.store.selected.clone(), app.store.host("a").map(|h| h.settings.clone()));
    app.set_session(None);
    app.pointer = None;
    app.store.selected = Some("a".into());
    // Le panneau, pendant le test : liaison cochée, latence cochée, débit en cours, décodage et encodeur en attente.
    app.go(Screen::Home);
    let steps = vec![
        Step { title: t("Liaison", "Connection"), state: StepState::Done(t("Câble", "Cable")) },
        Step { title: t("Latence au repos", "Latency at rest"), state: StepState::Done(t("2,1 ms · gigue 0,4 ms", "2.1 ms · jitter 0.4 ms")) },
        Step { title: t("Débit vers cet appareil", "Bitrate to this device"), state: StepState::Running },
        Step { title: t("Décodage de cet appareil", "Decoding on this device"), state: StepState::Waiting },
        Step { title: t("Encodeur de l'ordinateur", "The computer's encoder"), state: StepState::Waiting },
    ];
    app.autotest = Some(Panel { host: "a".into(), name: "Tour du salon".into(), attempt: 1, state: State::Running(steps) });
    app.autotest_back = Some(Target::Connect);
    app.focus = Target::AutoCancel;
    shot(app, cv, None, dir, &name("47-auto-test"));
    // Une Station d'avant : l'étape du débit passée avec sa raison.
    let steps = vec![
        Step { title: t("Liaison", "Connection"), state: StepState::Done("Wi-Fi".into()) },
        Step { title: t("Latence au repos", "Latency at rest"), state: StepState::Done(t("4,8 ms · gigue 2,3 ms", "4.8 ms · jitter 2.3 ms")) },
        Step { title: t("Débit vers cet appareil", "Bitrate to this device"), state: StepState::Skipped(t("Mettez à jour Tour du salon pour mesurer le débit.", "Update Tour du salon to measure the bitrate.")) },
        Step { title: t("Décodage de cet appareil", "Decoding on this device"), state: StepState::Running },
        Step { title: t("Encodeur de l'ordinateur", "The computer's encoder"), state: StepState::Waiting },
    ];
    app.autotest.as_mut().unwrap().state = State::Running(steps);
    shot(app, cv, None, dir, &name("47b-auto-test-station-ancienne"));
    // Les réglages proposés.
    let choices = vec![
        Choice { title: t("Format vidéo", "Video format"), value: "PyroWave".into(), reason: t("relié par câble, et le réseau le porte", "connected by cable, and the network can carry it") },
        Choice { title: t("Définition", "Resolution"), value: t("3840 × 2160 à 120 Hz", "3840 × 2160 at 120 Hz"), reason: t("comme cet écran", "matches this display") },
        Choice { title: t("Texte net (4:4:4)", "Sharp text (4:4:4)"), value: t("Oui", "On"), reason: t("le réseau et le décodage le permettent", "the network and decoding allow it") },
        Choice { title: t("Débit", "Bitrate"), value: "420 Mbit/s".into(), reason: t("940 Mbit/s mesurés, avec une marge", "940 Mbit/s measured, with a margin") },
        Choice { title: t("Transport de l'image", "Picture transport"), value: t("Rapide", "Fast"), reason: t("réseau stable", "steady network") },
        Choice { title: t("Débit adaptatif", "Adaptive bitrate"), value: t("Oui", "On"), reason: t("suit le réseau pendant la session", "follows the network during the session") },
    ];
    let result = serde_json::json!({ "at": 1_795_000_000u64, "network": "Ethernet", "codec": "pyrowave", "yuv444": true, "width": 3840, "height": 2160, "refresh": 120, "mbps": 300, "mode_mbps": 420, "reliable": false, "station": "Tour du salon" });
    app.autotest.as_mut().unwrap().state = State::Done { choices, result: result.clone(), encoder_max: None };
    app.focus = Target::AutoApply;
    shot(app, cv, None, dir, &name("47c-auto-reglages-proposes"));
    // L'échec.
    app.autotest.as_mut().unwrap().state = State::Failed(crate::autotest::unreachable("Tour du salon"));
    app.focus = Target::AutoRetry;
    shot(app, cv, None, dir, &name("47d-auto-echec"));
    app.autotest = None;
    // Appliqué : l'accueil en Auto, puis la carte « Débit » des réglages.
    if let Some(h) = app.store.host_mut("a") {
        h.settings.auto = Some(result);
        h.settings.pick_profile(Profile::Auto);
    }
    app.go(Screen::Home);
    shot(app, cv, None, dir, &name("47e-auto-accueil"));
    app.open_host_section(Section::Picture, Screen::Home);
    app.focus = Target::Setting(crate::app::Setting::Adaptive);
    if app.layout == Layout::Desktop {
        app.scroll = 520.0;
    }
    shot(app, cv, None, dir, &name("47f-auto-carte-debit"));
    app.scroll = 0.0;
    if app.layout.console() {
        app.open_host_section(Section::Profile, Screen::Home);
        app.focus = Target::Setting(crate::app::Setting::AutoRetest);
        shot(app, cv, None, dir, &name("47g-auto-reglages-profil"));
    }
    // En session, sur un autre réseau que celui du test : le bandeau.
    let mut s = session(app);
    s.profile = Profile::Auto;
    s.menu = false;
    s.show_stats = false;
    s.auto_banner = Some(Instant::now());
    s.auto_checked = true;
    app.set_session(Some(s));
    app.screen = Screen::Session;
    app.focus = Target::AutoBannerRetest;
    shot(app, cv, Some(video), dir, &name("47h-auto-autre-reseau"));
    app.set_session(None);
    app.store.selected = selected;
    if let (Some(h), Some(st)) = (app.store.host_mut("a"), settings) {
        h.settings = st;
    }
    app.go(Screen::Home);
}

fn ps_shots(app: &mut App, cv: &mut Canvas, video: &Pixmap, dir: &Path, prefix: &str) {
    use crate::ps::{PsState, PsStep, PsWaiting};
    let name = |n: &str| format!("{prefix}-{n}");
    let desktop = app.layout == Layout::Desktop;
    let (selected, accounts, consoles) = (app.store.selected.clone(), app.store.ps_accounts.clone(), app.store.ps_consoles.clone());
    app.set_session(None);
    app.pointer = None;
    ps_demo(app);
    // L'accueil : allumée (deux comptes : la puce), en veille, le réveil, hors ligne, hors de chez vous, le choix du compte.
    app.go(Screen::Home);
    shot(app, cv, None, dir, &name("30-console-accueil"));
    app.ps.account_menu = true;
    app.focus = Target::PsAccountPick(1);
    shot(app, cv, None, dir, &name("30b-console-choix-du-compte"));
    app.ps.account_menu = false;
    app.store.selected = Some("ps:0F1E2D3C4B5A".into());
    app.go(Screen::Home);
    shot(app, cv, None, dir, &name("30c-console-en-veille"));
    app.ps.live.get_mut("0F1E2D3C4B5A").unwrap().waking = Some(Instant::now());
    shot(app, cv, None, dir, &name("30d-console-reveil"));
    let l = app.ps.live.get_mut("0F1E2D3C4B5A").unwrap();
    l.waking = None;
    l.state = PsState::Offline;
    app.ps.message = Some(("0F1E2D3C4B5A".into(), crate::i18n::tr("La console ne répond pas.", "The console isn't answering.").into()));
    shot(app, cv, None, dir, &name("30e-console-hors-ligne"));
    app.ps.message = None;
    app.ps.live.get_mut("0F1E2D3C4B5A").unwrap().state = PsState::Away;
    if let Some(c) = app.store.console_mut("0F1E2D3C4B5A") {
        c.settings.resolution = "p720".into();
    }
    shot(app, cv, None, dir, &name("30f-console-hors-de-chez-vous-personnalise"));
    app.ps.live.get_mut("0F1E2D3C4B5A").unwrap().state = PsState::Standby;
    app.store.selected = Some("ps:A1B2C3D4E5F6".into());

    // L'ajout : la fenêtre (le bouton PlayStation), l'onglet, ses étapes.
    app.add.step = AddStep::Code;
    app.add.code = "482913".into();
    app.go(Screen::Add);
    shot(app, cv, None, dir, &name("31-ajout-sur-le-reseau"));
    app.ps_open_step(PsStep::Tab);
    if desktop {
        app.ps.add.devices = vec![PsWaiting { name: "Salon".into(), platform: "tvos".into(), addr: "192.168.1.30:51000".into() }, PsWaiting { name: "OLED65C3".into(), platform: "webos".into(), addr: "192.168.1.31:51001".into() }];
    }
    shot(app, cv, None, dir, &name("31b-ajout-playstation"));
    let (acc, cons) = (std::mem::take(&mut app.store.ps_accounts), std::mem::take(&mut app.store.ps_consoles));
    let found = std::mem::take(&mut app.ps.found);
    app.ps.add.devices.clear();
    app.ps_open_step(PsStep::Tab);
    shot(app, cv, None, dir, &name("31c-ajout-playstation-sans-compte"));
    app.ps_open_step(PsStep::Account { console: Some("99AA88BB77CC".into()) });
    shot(app, cv, None, dir, &name("31d-compte"));
    app.store.ps_accounts = acc;
    app.store.ps_consoles = cons;
    app.ps.found = found;
    if desktop {
        app.ps_open_step(PsStep::Paste { console: None });
        app.ps.add.fields[0] = "https://remoteplay.dl.playstation.net/remoteplay/redirect?code=v3.Abc12".into();
        shot(app, cv, None, dir, &name("31e-compte-adresse-de-sony"));
    }
    app.ps_open_step(PsStep::ByHand { console: None });
    app.ps.add.fields = ["AbCdEfGhIjk=".into(), "Léa".into()];
    app.ps.add.field = 1;
    shot(app, cv, None, dir, &name("31f-compte-a-la-main"));
    app.ps_open_step(PsStep::WhichAccount { console: "99AA88BB77CC".into() });
    shot(app, cv, None, dir, &name("31g-quel-compte"));
    app.ps_open_step(PsStep::Code { console: "99AA88BB77CC".into(), account: "acc-tom".into() });
    app.ps.add.fields[0] = "1234".into();
    shot(app, cv, None, dir, &name("31h-code"));
    app.ps.add.fields[0] = "12345678".into();
    app.ps.add.message = Some(crate::ps::regist_error_text("wrong_code").into());
    shot(app, cv, None, dir, &name("31i-code-refuse"));
    if desktop {
        app.ps_open_step(PsStep::Send { name: "Salon".into(), addr: "192.168.1.30:51000".into() });
        app.ps.add.fields[0] = "482".into();
        shot(app, cv, None, dir, &name("31j-envoyer-code"));
    }
    app.ps_open_step(PsStep::Receive);
    app.ps.add.receive_code = Some("482913".into());
    shot(app, cv, None, dir, &name("31k-recevoir"));
    app.ps.add.done = Some(crate::ps::received_label(2, 1));
    shot(app, cv, None, dir, &name("31l-recu"));
    app.ps.add.done = None;
    app.ps.add.receive_expired = true;
    shot(app, cv, None, dir, &name("31m-code-expire"));
    app.ps_open_step(PsStep::Tab);
    app.confirm = Some(Confirm::RemovePsAccount { account: "acc-lea".into(), name: "LeaDu75".into(), consoles: 2 });
    app.focus = Target::ConfirmNo;
    shot(app, cv, None, dir, &name("31n-retirer-le-compte"));
    app.confirm = None;

    // Les réglages de la console.
    app.go(Screen::Home);
    app.open_settings(false, Screen::Home);
    shot(app, cv, None, dir, &name("32-console-reglages-image"));
    app.section = 1;
    app.go(Screen::Settings);
    if !desktop {
        app.focus = Target::Section(1);
    }
    shot(app, cv, None, dir, &name("32b-console-reglages-commandes"));
    if desktop {
        app.ps.capture = Some(4);
        shot(app, cv, None, dir, &name("32c-console-reglages-touche"));
        app.ps.capture = None;
    }

    // La partie : la même connexion (réveil, connexion), l'image, la barre et les statistiques, le clavier de la
    // console, le contenu protégé, une fin.
    let mut s = ps_session(app);
    s.phase = Phase::Preparing;
    s.console.as_mut().unwrap().waking = true;
    app.set_session(Some(s));
    app.focus = Target::CancelConnect;
    shot(app, cv, None, dir, &name("33-partie-reveil"));
    let mut s = ps_session(app);
    s.phase = Phase::Connecting;
    app.set_session(Some(s));
    shot(app, cv, None, dir, &name("33b-partie-connexion"));
    let mut s = ps_session(app);
    s.phase = Phase::Streaming;
    s.opened_at = Some(Instant::now());
    app.set_session(Some(s.clone()));
    shot(app, cv, Some(video), dir, &name("33c-partie"));
    if desktop {
        s.bar = true;
        s.console.as_mut().unwrap().relayed = true;
        app.set_session(Some(s.clone()));
        app.pointer = Some((cv.w / 2.0 + 60.0, 20.0));
        shot(app, cv, Some(video), dir, &name("33d-partie-barre-relais"));
        app.pointer = None;
        s.bar = false;
    }
    if !desktop {
        s.menu = true;
        app.set_session(Some(s.clone()));
        app.focus = Target::Menu(crate::app::MenuItem::PsSettings);
        shot(app, cv, Some(video), dir, &name("33d-partie-menu"));
        s.menu = false;
    }
    s.show_stats = true;
    s.console.as_mut().unwrap().captured_at = Some(Instant::now() - Duration::from_secs(10));
    app.set_session(Some(s.clone()));
    shot(app, cv, Some(video), dir, &name("33e-partie-statistiques"));
    s.show_stats = false;
    s.console.as_mut().unwrap().keyboard = Some("Astro".into());
    app.set_session(Some(s.clone()));
    shot(app, cv, Some(video), dir, &name("33f-partie-clavier-de-la-console"));
    s.console.as_mut().unwrap().keyboard = None;
    s.console.as_mut().unwrap().protected = true;
    app.set_session(Some(s.clone()));
    shot(app, cv, Some(video), dir, &name("33g-partie-contenu-protege"));
    let mut s = ps_session(app);
    s.phase = Phase::Ended { error: crate::ps::PsEnd::InUse.text().map(str::to_string) };
    s.opened_at = Some(Instant::now());
    app.set_session(Some(s));
    app.focus = Target::Back;
    shot(app, cv, None, dir, &name("33h-partie-fin"));
    app.set_session(None);

    app.store.selected = selected;
    app.store.ps_accounts = accounts;
    app.store.ps_consoles = consoles;
    app.ps = crate::ps::PsUi::default();
    app.go(Screen::Home);
}
