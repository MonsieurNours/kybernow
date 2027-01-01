//! Accueil (docs/link-ui.md) : l'ordinateur choisi en plein cadre (son
//! image), son état, son nom, son système, l'écran que la session créera ;
//! « Se connecter », les profils et ses réglages ; en haut, les réglages de
//! l'app et les manettes branchées ; puis les ordinateurs en rangée.

use super::canvas::{Align, Canvas, Font, Rgba, Text, H, W};
use super::icons::Icon;
use super::theme::*;
use super::widgets::{self, Key};
use super::{Assets, Frame};
use crate::app::{ask_host, waiting_for, App, LendState, Online, Problem, Rect, Target};
use crate::i18n::{english, tr};
use crate::model::Profile;

pub fn draw(app: &App, cv: &mut Canvas, assets: &Assets, f: &mut Frame) {
    let host = app.selected();
    cv.clear(INK);

    // Fond : l'image de l'ordinateur, assombrie (plus à gauche, sous le texte).
    match host.and_then(|h| app.images.get(&h.id)) {
        Some(img) => {
            let offline = host.and_then(|h| app.live.get(&h.id)).is_some_and(|l| l.online == Online::Offline);
            cv.image_cover(img, 0.0, 0.0, W, H, if offline { 0.35 } else { 0.9 });
        }
        None => backdrop(cv),
    }
    cv.rect(0.0, 0.0, W, H, Rgba(5, 7, 10, 158));
    cv.rect(0.0, 0.0, 1100.0, H, Rgba(5, 7, 10, 140));
    cv.rect(0.0, H - 420.0, W, 420.0, Rgba(5, 7, 10, 90));

    cv.image(&assets.logo, 96.0, 60.0, 1.0);

    // En haut à droite : les réglages de l'app (atteignables à la croix, sans
    // touche particulière de la télécommande), les manettes branchées, et la
    // mise à jour de l'app quand il y en a une.
    let label = tr("Réglages de l'app", "App settings");
    let gw = widgets::icon_chip_width(cv, label);
    let mut x = W - 96.0 - gw;
    widgets::icon_chip(cv, f, Target::AppSettings, x, 64.0, Icon::Gear, label);
    // Le bouton du compte, à côté (docs/link-ui.md, « Accueil et compte KyberNow ») : sans compte « Connecter un
    // compte », avec un compte son nom (son menu : `welcome::account_menu`).
    if app.account_button_shown() {
        x -= 16.0 + super::welcome::account_button(app, cv, f, x - 16.0, 64.0);
    }
    x -= 36.0;
    let pads = pads_label(app.pads.len(), app.selected().is_some_and(|h| app.live.get(&h.id).is_some_and(|l| l.pads_unavailable)));
    let style = Text::new(Font::Regular, 22.0, FROST_2);
    let pw = cv.text_width(style, &pads);
    cv.text(x - pw, 100.0, style, &pads);
    cv.icon(&Icon::Gamepad, x - pw - 42.0, 77.0, 30.0, 1.6, FROST_2);
    x -= pw + 42.0 + 36.0;
    if let crate::app::UpdateState::Available { version, .. } = &app.update {
        let s = if english() { format!("Version {version} available") } else { format!("Version {version} disponible") };
        let style = Text::new(Font::Mono, 16.0, SPECTRE).tracking(1.0).align(Align::Right);
        cv.text(x, 99.0, style, &s.to_uppercase());
    }

    let mut primary = tr("Se connecter", "Connect");
    let mut borrow_hint = None;
    match host {
        // Une console PlayStation : sa carte à elle (docs/link-ui.md, « Consoles PlayStation »).
        None if app.selected_console().is_some() => {
            borrow_hint = Some(super::consoles::hero(app, cv, f));
        }
        // L'ordinateur d'un ami (prêt de l'ordinateur) : sa carte à lui.
        None if app.selected_borrowed().is_some() => {
            borrow_hint = Some(borrowed_hero(app, cv, f));
        }
        Some(h) => {
            let live = app.live.get(&h.id).cloned().unwrap_or_default();
            let (status, lit) = match live.online {
                Online::Online => (tr("En ligne", "Online").to_string(), true),
                // Joignable seulement par le relais (docs/relais.md).
                Online::Away => (tr("Hors de chez vous", "Away from home").to_string(), true),
                Online::Offline => (tr("Hors ligne", "Offline").to_string(), false),
                Online::Unknown => (tr("Recherche…", "Searching…").to_string(), false),
            };
            // Prêté (prêt de l'ordinateur) : « Prêté à Léa jusqu'à 18 h », et pendant la reprise « Reprise dans 1:42 ».
            let lent = live.lend_view.as_ref().filter(|v| v.lent());
            let status = match lent {
                Some(v) => {
                    let line = v.lent_line().unwrap_or_default();
                    match v.taking_back(crate::model::now_secs()) {
                        Some(t) => format!("{line} · {t}"),
                        None => line,
                    }
                }
                None => status,
            };
            // Une erreur prend une ligne de plus, le bandeau de la mise à jour de la Station la sienne : le bloc
            // remonte d'autant.
            // Sans compte, après un appairage : le bandeau du compte, à la même place (la mise à jour d'abord).
            let paired = app.home_banner(&h.id).is_none() && app.paired_banner(&h.id);
            let banner = app.home_banner(&h.id).is_some() || paired;
            let y0 = if live.problem.is_some() { 202.0 } else { 240.0 } - if banner { super::offer::BANNER_H - 22.0 } else { 0.0 };
            if lit {
                cv.circle(101.0, y0 - 6.0, 13.0, HALO.alpha(0.35));
                cv.circle(101.0, y0 - 6.0, 5.0, SPECTRE);
            } else {
                cv.circle(101.0, y0 - 6.0, 5.0, FROST_3);
            }
            cv.text(122.0, y0, Text::new(Font::Mono, 18.0, FROST_2).tracking(2.0), &status.to_uppercase());
            big_name(cv, y0 + 170.0, &h.name);

            // Sous le nom : l'erreur s'il y en a une, le système, l'écran.
            let mut yy = y0 + 232.0;
            let line = Text::new(Font::Regular, 25.0, FROST_2);
            if let Some(p) = live.problem {
                cv.text_fit(96.0, yy, line.color(DANGER), problem_text(p), 1100.0);
                yy += 38.0;
            }
            if let Some(os) = &h.os {
                cv.text_fit(96.0, yy, line, os, 1000.0);
                yy += 38.0;
            }
            cv.text_fit(96.0, yy, line, &app.screen_line(h), 1000.0);

            let by = yy + 44.0;
            let mut x = 96.0;
            if live.online == Online::Offline {
                primary = if app.waking() == Some(h.id.as_str()) {
                    tr("Réveil de l'ordinateur…", "Waking the computer…")
                } else if h.can_wake() {
                    tr("Réveiller l'ordinateur", "Wake the computer")
                } else {
                    tr("Réessayer", "Try again")
                };
            } else if app.host_watch_only(&h.id) {
                // Droit « Regarder » seul (ordinateur d'un compte) : « Regarder » à la place de « Se connecter ».
                primary = if app.watch_waiting(&h.id) { crate::app::watch_waiting_word() } else { crate::app::watch_word() };
            }
            // Prêté : « Reprendre l'ordinateur », puis, pendant la reprise, « Reprendre tout de suite ».
            if let Some(v) = lent {
                let (t, label) = if v.taking_back(crate::model::now_secs()).is_some() { (Target::TakeBackNow, tr("Reprendre tout de suite", "Take back now")) } else { (Target::TakeBack, tr("Reprendre l'ordinateur", "Take back the computer")) };
                primary = label;
                x += widgets::primary(cv, f, t, x, by, primary) + 28.0;
            } else {
                x += widgets::primary(cv, f, Target::Connect, x, by, primary) + 28.0;
            }
            let custom = h.settings.is_custom();
            let chips_x = x;
            for p in Profile::ALL {
                x += profile_chip(cv, f, p, x, by + 14.0, !custom && h.settings.profile == p) + 10.0;
            }
            if custom {
                x += widgets::chip_static(cv, x, by + 14.0, tr("Personnalisé", "Custom")) + 10.0;
            }
            // La puce « HDR », à côté du profil, seulement sur un écran HDR : allumée, éteinte, ou inactive avec sa
            // raison (dite sous les pastilles quand elle a le focus).
            let hdr = app.hdr_ui(h);
            if let Some(u) = hdr {
                x += 8.0;
                x += widgets::chip_state(cv, f, Target::HdrChip, x, by + 14.0, "HDR", u.on, u.available()) + 10.0;
            }
            x += 18.0;
            x += widgets::icon_chip(cv, f, Target::HostSettings, x, by + 14.0, Icon::Gear, tr("Réglages", "Settings")) + 10.0;
            // Les deux droits (« Ouvrir le bureau » et « Regarder ») : « Regarder » à côté de « Réglages »
            // (docs/link-ui.md, « Comptes KyberNow ») ; « Regarder… » le temps d'entrer dans le partage.
            if app.watch_in_menu(&h.id) && live.online != Online::Offline {
                let label = if app.watch_waiting(&h.id) { crate::app::watch_waiting_word() } else { crate::app::watch_word() };
                widgets::icon_chip(cv, f, Target::Watch, x, by + 14.0, Icon::Eye, label);
            }
            let phrase = match hdr {
                Some(u) if f.focus == Target::HdrChip => u.help(),
                _ if custom => tr("Vos propres réglages.", "Your own settings."),
                _ => profile_phrase(h.settings.profile),
            };
            match app.wake_note(&h.id).filter(|_| f.focus != Target::HdrChip) {
                // Sous toute la rangée, jusqu'à deux lignes : hors ligne, aucun bandeau ne vient dessous.
                Some(note) => {
                    cv.paragraph(100.0, by + 84.0 + 44.0, Text::new(Font::Regular, 22.0, FROST_2), note, W - 300.0, 32.0);
                }
                None => {
                    cv.text_fit(chips_x + 4.0, by + 84.0 + 44.0, Text::new(Font::Regular, 22.0, FROST_3), phrase, W - chips_x - 200.0);
                }
            }
            // La mise à jour de la Station, sous la rangée (docs/link-ui.md, « Mise à jour des Stations »).
            if paired {
                super::welcome::paired_banner(app, cv, f, by + 84.0 + 70.0);
            } else if banner {
                super::offer::banner(app, cv, f, &h.id, by + 84.0 + 70.0);
            }
        }
        // Sans ordinateur (docs/link-ui.md, « Comptes KyberNow ») : « Retrouvez vos ordinateurs », le texte,
        // « Connecter un compte » et son aide (le code) ; « ou sans compte » au-dessus de la rangée, où
        // sont « Ajouter un ordinateur ou une console » et « Rejoindre avec un code ».
        None => {
            let y0 = 250.0;
            cv.text(96.0, y0, Text::new(Font::Mono, 18.0, FROST_2).tracking(2.0), &tr("Bienvenue", "Welcome").to_uppercase());
            cv.text_fit(90.0, y0 + 110.0, Text::new(Font::Display, 96.0, FROST).tracking(-3.0), tr("Retrouvez vos ordinateurs", "Find your computers"), W - 200.0);
            cv.paragraph(
                96.0,
                y0 + 170.0,
                Text::new(Font::Regular, 24.0, FROST_2),
                tr(
                    "Avec un compte KyberNow, vos ordinateurs et ceux qu'on vous a ouverts arrivent ici, où que vous soyez.",
                    "With a KyberNow account, your computers and the ones opened to you show up here, wherever you are.",
                ),
                1100.0,
                36.0,
            );
            let by = y0 + 262.0;
            let bw = widgets::primary(cv, f, Target::AccountSignIn, 96.0, by, &app.connect_label());
            cv.paragraph(96.0 + bw + 36.0, by + 36.0, Text::new(Font::Regular, 22.0, FROST_3), crate::accounts::sign_in_help(), W - 96.0 - bw - 36.0 - 96.0, 30.0);
            // « ou sans compte » : au-dessus de la rangée, dont les seules cartes sont alors l'ajout et « Rejoindre ».
            if app.new_found().is_empty() && app.store.borrowed.is_empty() && super::consoles::card_count(app, FOUND_MAX) == (0, 0) {
                widgets::label(cv, 96.0, H - 120.0 - 168.0 - 44.0 - 22.0, tr("ou sans compte", "or without an account"));
            }
        }
    }

    cards(app, cv, f);

    // Aides.
    let y = H - 48.0;
    let mut x = 96.0;
    if let Some(h) = host {
        x += widgets::hint(cv, x, y, Key::Ok, primary) + 40.0;
        x += widgets::hint(cv, x, y, Key::Dots, &settings_for(&h.name)) + 40.0;
    } else if let Some(label) = &borrow_hint {
        x += widgets::hint(cv, x, y, Key::Ok, label) + 40.0;
        if let Some(c) = app.selected_console().filter(|c| !c.pairings.is_empty()) {
            x += widgets::hint(cv, x, y, Key::Dots, &settings_for(&c.name)) + 40.0;
        }
    }
    x += widgets::hint(cv, x, y, Key::Back, tr("Quitter", "Quit")) + 40.0;
    x += widgets::hint(cv, x, y, Key::Green, tr("Rejoindre avec un code", "Join with a code")) + 40.0;
    widgets::hint(cv, x, y, Key::Pointer, tr("Pointeur de la Magic Remote ou croix", "Magic Remote pointer or arrows"));
    cv.text(W - 96.0, y, Text::new(Font::Mono, 15.0, FROST_4).align(Align::Right), &format!("KyberNow Link {}", app.version));
}

/// Le nom en grand, resserré pour tenir entier sur la largeur de l'écran (« DESKTOP-9XK2M4Q ») ; coupé seulement
/// au-delà.
pub fn big_name(cv: &mut Canvas, y: f32, name: &str) {
    let full = cv.text_width(Text::new(Font::Display, 168.0, FROST).tracking(-5.0), name);
    let size = (168.0 * (1700.0 / full.max(1.0))).clamp(84.0, 168.0);
    cv.text_fit(90.0, y, Text::new(Font::Display, size, FROST).tracking(-5.0 * size / 168.0), name, 1730.0);
}

/// « 2 manettes », « 1 manette », « Aucune manette » ; « Manettes indisponibles sur cet ordinateur » quand
/// l'ordinateur choisi n'en crée pas (docs/link-ui.md, « Manettes indisponibles »).
pub fn pads_label(n: usize, unavailable: bool) -> String {
    if unavailable {
        return tr("Manettes indisponibles sur cet ordinateur", "Controllers unavailable on this computer").into();
    }
    match n {
        0 => tr("Aucune manette", "No controller").into(),
        1 => tr("1 manette", "1 controller").into(),
        n => format!("{n} {}", tr("manettes", "controllers")),
    }
}

/// « Réglages de {nom} ».
pub fn settings_for(name: &str) -> String {
    crate::i18n::settings_for(name)
}

/// La phrase de chaque profil, sous les pastilles.
pub fn profile_phrase(p: Profile) -> &'static str {
    match p {
        Profile::Jeu => tr("La réactivité d'abord, pour jouer.", "Responsiveness first, for gaming."),
        Profile::Bureau => tr("Un texte net, pour travailler.", "Sharp text, for work."),
        Profile::Max => tr("La meilleure image que cet appareil affiche.", "The best picture this device can show."),
        Profile::Auto => crate::autotest::phrase(),
    }
}

/// La pastille d'un profil ; Auto avec son icône, la baguette (docs/link-ui.md). Rend sa largeur.
pub fn profile_chip(cv: &mut Canvas, f: &mut Frame, p: Profile, x: f32, y: f32, active: bool) -> f32 {
    match p {
        Profile::Auto => widgets::chip_icon(cv, f, Target::Chip(p), x, y, Icon::Sparkles, profile_label(p), active),
        _ => widgets::chip(cv, f, Target::Chip(p), x, y, profile_label(p), active),
    }
}

/// Ce qu'Admin refuse, dit sous le nom. Sur ce téléviseur, le compte vient
/// toujours du code : on le retire, puis on ajoute l'ordinateur de nouveau.
pub fn problem_text(p: Problem) -> &'static str {
    match p {
        Problem::Refused => tr(
            "Accès refusé : retirez cet ordinateur dans ses réglages, puis ajoutez-le à nouveau.",
            "Access refused: remove this computer in its settings, then add it again.",
        ),
        Problem::Reinstalled => tr(
            "La Station a été réinstallée : retirez cet ordinateur dans ses réglages, puis ajoutez-le à nouveau.",
            "The Station was reinstalled: remove this computer in its settings, then add it again.",
        ),
    }
}

pub fn profile_label(p: Profile) -> &'static str {
    match p {
        Profile::Jeu => tr("Jeu", "Game"),
        Profile::Bureau => tr("Bureau", "Desktop"),
        Profile::Max => "Max",
        Profile::Auto => "Auto",
    }
}

/// Fond sans image : les écrans de l'ordinateur, en filigrane.
fn backdrop(cv: &mut Canvas) {
    cv.rect(0.0, 0.0, W, H, INK_2);
    cv.rrect(820.0, 120.0, 900.0, 560.0, 10.0, Rgba::hex(0x111723));
    cv.rrect_stroke(820.0, 120.0, 900.0, 560.0, 10.0, 1.0, LINE);
    cv.rrect(1040.0, 220.0, 760.0, 440.0, 10.0, Rgba::hex(0x141B29));
    cv.rrect_stroke(1040.0, 220.0, 760.0, 440.0, 10.0, 1.0, LINE);
    // La couture à 45°, en filigrane.
    cv.line(1180.0, 980.0, 1900.0, 260.0, 3.0, SPECTRE.alpha(0.12));
}

/// L'écart entre deux cartes d'ordinateur (300 de large), et entre « Ajouter » et « Rejoindre » (168 de large).
const PITCH: f32 = 328.0;
const ACTION_PITCH: f32 = 196.0;
/// Les ordinateurs du réseau qu'on propose d'ajouter, au plus.
const FOUND_MAX: usize = 3;

/// Combien la rangée a glissé vers la gauche : rien tant qu'elle tient dans l'écran ; sinon juste de quoi montrer
/// en entier la carte qui a le focus (ou, hors de la rangée, l'ordinateur choisi). Elle ne dépend que du focus :
/// tous les ordinateurs, puis « Ajouter » et « Rejoindre », restent atteignables à la croix, et la Magic Remote
/// fait glisser la rangée en survolant la carte coupée au bord.
pub fn row_offset(app: &App, focus: Target) -> f32 {
    let paired = app.store.hosts.len();
    let (consoles, found_consoles) = super::consoles::card_count(app, FOUND_MAX);
    let hosts = paired + app.store.borrowed.len() + consoles;
    let found = app.new_found().len().min(FOUND_MAX);
    let x_add = 96.0 + (hosts + found + found_consoles) as f32 * PITCH;
    let join_end = x_add + ACTION_PITCH + 168.0;
    // Sans compte : la carte du compte, après « Rejoindre avec un code ».
    let end = if app.account_card_shown() { join_end + 28.0 + super::welcome::CARD_W } else { join_end };
    let limit = W - 96.0;
    if end <= limit {
        return 0.0;
    }
    let selected = app.selected().and_then(|h| app.store.hosts.iter().position(|x| x.id == h.id)).unwrap_or(0);
    let right = match focus {
        Target::Host(i) => 96.0 + i as f32 * PITCH + 300.0,
        Target::Borrowed(i) => 96.0 + (paired + i) as f32 * PITCH + 300.0,
        Target::Found(i) => 96.0 + (hosts + i) as f32 * PITCH + 300.0,
        Target::Ps(crate::ps::PsTarget::Card(i)) => 96.0 + (paired + app.store.borrowed.len() + super::consoles::card_slot(app, i)) as f32 * PITCH + 300.0,
        Target::Ps(crate::ps::PsTarget::FoundCard(i)) => 96.0 + (hosts + found + i) as f32 * PITCH + 300.0,
        Target::AddCard => x_add + 168.0,
        Target::JoinCard => join_end,
        Target::WelcomeCardConnect | Target::WelcomeCardClose => end,
        _ => 96.0 + selected as f32 * PITCH + 300.0,
    };
    (right - limit).clamp(0.0, end - limit)
}

/// La rangée des ordinateurs : enregistrés (tous), trouvés sur le réseau, ajouter, rejoindre. Quand elle est plus
/// large que l'écran elle glisse (`row_offset`).
fn cards(app: &App, cv: &mut Canvas, f: &mut Frame) {
    let y = H - 120.0 - 168.0 - 44.0;
    let selected = app.selected_borrowed().map(|b| b.id.clone()).or_else(|| app.selected().map(|h| h.id.clone()));
    let mut x = 96.0 - row_offset(app, f.focus);
    // Une carte entièrement hors de l'écran n'est pas dessinée, mais reste choisissable : le focus la ramène.
    let on_screen = |x: f32, w: f32| x + w > 0.0 && x < W;
    for (i, h) in app.store.hosts.iter().enumerate() {
        let r = Rect::new(x, y, 300.0, 168.0);
        let focused = f.hit(Target::Host(i), r);
        if on_screen(x, 300.0) {
            let live = app.live.get(&h.id).map(|l| l.online).unwrap_or_default();
            let dim = if live == Online::Offline { 0.6 } else { 1.0 };
            if focused {
                cv.neon(r.x, r.y, r.w, r.h, 14.0, 1.0);
            }
            cv.rrect(r.x, r.y, r.w, r.h, 14.0, Rgba(26, 34, 50, (255.0 * dim) as u8));
            if let Some(img) = app.images.get(&h.id) {
                cv.image_cover_rounded(img, r.x, r.y, r.w, r.h, 14.0, dim);
            }
            let border = if focused { CORE } else if selected.as_deref() == Some(&h.id) { Rgba(227, 237, 240, 128) } else { BORDER };
            cv.rrect_stroke(r.x, r.y, r.w, r.h, 14.0, if focused { 3.0 } else { 2.0 }, border);
            // La pastille d'origine (« Compte », « Appairé »…), seulement quand un compte est connecté.
            if let Some(o) = app.origin(&h.id) {
                let style = Text::new(Font::Mono, 14.0, FROST).tracking(1.0);
                let text = o.to_uppercase();
                let pw = cv.text_width(style, &text).min(r.w - 48.0) + 24.0;
                cv.rrect(r.x + 12.0, r.y + 12.0, pw, 32.0, 16.0, Rgba(5, 7, 10, 200));
                cv.text_fit(r.x + 24.0, r.y + 33.0, style, &text, pw - 24.0);
            }
            let name = Text::new(Font::Semibold, 21.0, FROST.alpha(dim));
            cv.text_fit(r.x, y + 168.0 + 34.0, name, &h.name, 300.0);
            let state = match live {
                Online::Online => tr("En ligne", "Online"),
                Online::Away => tr("Hors de chez vous", "Away from home"),
                Online::Offline => tr("Hors ligne", "Offline"),
                Online::Unknown => "",
            };
            // Prêté (vu de l'hôte) : « Prêté à Léa » à la place de son état.
            let lent = app.live.get(&h.id).and_then(|l| l.lend_view.as_ref()).and_then(|v| v.lent_line());
            // « En ligne · Mise à jour » : la Station a une mise à jour que ce téléviseur peut proposer.
            let state = if lent.is_none() && app.live.get(&h.id).is_some_and(|l| l.offer.chip) { format!("{state}{}", crate::station_offer::chip_suffix()) } else { state.to_string() };
            cv.text_shrink(r.x, y + 168.0 + 62.0, Text::new(Font::Regular, 17.0, if lent.is_some() { WARN } else { FROST_3 }), lent.as_deref().unwrap_or(&state), 300.0);
        }
        x += PITCH;
    }
    // Les ordinateurs empruntés (prêt de l'ordinateur) : « Ordinateur de {hôte} » et son état.
    for (i, b) in app.store.borrowed.iter().enumerate() {
        let r = Rect::new(x, y, 300.0, 168.0);
        let focused = f.hit(Target::Borrowed(i), r);
        if on_screen(x, 300.0) {
            let state = app.lend_live.get(&b.id).and_then(|l| l.state);
            let dim = if state == Some(LendState::Offline) { 0.6 } else { 1.0 };
            if focused {
                cv.neon(r.x, r.y, r.w, r.h, 14.0, 1.0);
            }
            cv.rrect(r.x, r.y, r.w, r.h, 14.0, Rgba(26, 34, 50, (255.0 * dim) as u8));
            cv.icon(&Icon::Lend, r.x + 120.0, r.y + 54.0, 60.0, 1.6, FROST_3);
            let border = if focused { CORE } else if selected.as_deref() == Some(&b.id) { Rgba(227, 237, 240, 128) } else { BORDER };
            cv.rrect_stroke(r.x, r.y, r.w, r.h, 14.0, if focused { 3.0 } else { 2.0 }, border);
            cv.text_fit(r.x, y + 168.0 + 34.0, Text::new(Font::Semibold, 21.0, FROST.alpha(dim)), &b.title(), 300.0);
            cv.text_fit(r.x, y + 168.0 + 62.0, Text::new(Font::Regular, 17.0, FROST_3), state.map(LendState::label).unwrap_or(""), 300.0);
        }
        x += PITCH;
    }
    // Les consoles PlayStation associées, après les ordinateurs empruntés.
    super::consoles::cards(app, cv, f, &mut x, y, PITCH);
    for (i, found) in app.new_found().iter().enumerate().take(FOUND_MAX) {
        let r = Rect::new(x, y, 300.0, 168.0);
        let focused = f.hit(Target::Found(i), r);
        if on_screen(x, 300.0) {
            if focused {
                cv.neon(r.x, r.y, r.w, r.h, 14.0, 1.0);
                cv.rrect(r.x, r.y, r.w, r.h, 14.0, Rgba(30, 28, 56, 255));
            }
            cv.rrect_dashed(r.x, r.y, r.w, r.h, 14.0, 1.5, SPECTRE.alpha(0.6));
            cv.text(r.x + 150.0, r.y + 90.0, Text::new(Font::Mono, 15.0, SPECTRE).tracking(2.0).align(Align::Center), &tr("Sur le réseau", "On your network").to_uppercase());
            cv.text_fit(r.x, y + 168.0 + 34.0, Text::new(Font::Regular, 21.0, FROST), &found.name, 300.0);
        }
        x += PITCH;
    }
    // Les consoles trouvées sur le réseau et pas encore associées.
    super::consoles::found_cards(app, cv, f, &mut x, y, PITCH, FOUND_MAX);
    action_card(cv, f, Target::AddCard, Rect::new(x, y, 168.0, 168.0), Icon::Plus, tr("Ajouter un ordinateur ou une console", "Add a computer or a console"));
    // KyberNow Share : rejoindre le partage de quelqu'un, à côté de « Ajouter un ordinateur ».
    action_card(cv, f, Target::JoinCard, Rect::new(x + ACTION_PITCH, y, 168.0, 168.0), Icon::Share, tr("Rejoindre avec un code", "Join with a code"));
    // Sans compte : la carte du compte, en dernier, avec la lueur de « Sur le réseau ».
    if app.account_card_shown() {
        super::welcome::account_card(app, cv, f, x + ACTION_PITCH + 168.0 + 28.0, y);
    }
}

/// Une carte carrée, une action : son icône, et son libellé dessous sur deux lignes au plus.
fn action_card(cv: &mut Canvas, f: &mut Frame, t: Target, r: Rect, icon: Icon, label: &str) {
    let focused = f.hit(t, r);
    if focused {
        cv.neon(r.x, r.y, r.w, r.h, 14.0, 1.0);
        cv.rrect(r.x, r.y, r.w, r.h, 14.0, CORE);
        cv.icon(&icon, r.x + 62.0, r.y + 62.0, 44.0, 1.8, INK);
    } else {
        cv.rrect(r.x, r.y, r.w, r.h, 14.0, Rgba(227, 237, 240, 15));
        cv.rrect_stroke(r.x, r.y, r.w, r.h, 14.0, 1.0, BORDER);
        cv.icon(&icon, r.x + 62.0, r.y + 62.0, 44.0, 1.5, FROST);
    }
    cv.paragraph(r.x, r.y + 168.0 + 34.0, Text::new(Font::Regular, 21.0, FROST), label, 184.0, 27.0);
}

/// L'ordinateur d'un ami (prêt de l'ordinateur) : son état (« Disponible », « Occupé »…), « Ordinateur de {hôte} », le
/// nom de l'ordinateur, le créneau ; « Emprunter » (« Demander à {hôte} » s'il est utilisé, « Revenir » pour son prêt),
/// ou pendant l'emprunt « Préparation de l'ordinateur… », « En attente de {hôte}… » et « Annuler » ; le refus ;
/// « Retirer cet ordinateur ». Rend ce que fait OK, pour l'aide du bas.
fn borrowed_hero(app: &App, cv: &mut Canvas, f: &mut Frame) -> String {
    let Some(b) = app.selected_borrowed() else { return String::new() };
    let live = app.lend_live.get(&b.id);
    let state = live.and_then(|l| l.state);
    let y0 = 240.0;
    let (color, lit) = match state {
        Some(LendState::Free) | Some(LendState::Mine) => (SPECTRE, true),
        Some(LendState::Busy) => (WARN, true),
        _ => (FROST_3, false),
    };
    if lit {
        cv.circle(101.0, y0 - 6.0, 13.0, color.alpha(0.35));
    }
    cv.circle(101.0, y0 - 6.0, 5.0, color);
    let status = state.map(LendState::label).unwrap_or(tr("Recherche…", "Searching…"));
    cv.text(122.0, y0, Text::new(Font::Mono, 18.0, FROST_2).tracking(2.0), &status.to_uppercase());
    // « Ordinateur de Matthieu » est plus long qu'un nom d'ordinateur : la taille se resserre pour tenir en entier.
    let title = b.title();
    let full = cv.text_width(Text::new(Font::Display, 150.0, FROST).tracking(-4.0), &title);
    let size = (150.0 * (1700.0 / full.max(1.0))).clamp(84.0, 150.0);
    cv.text_fit(90.0, y0 + 170.0, Text::new(Font::Display, size, FROST).tracking(-4.0 * size / 150.0), &title, 1730.0);
    let line = Text::new(Font::Regular, 25.0, FROST_2);
    let mut yy = y0 + 232.0;
    cv.text_fit(96.0, yy, line, &b.computer, 1000.0);
    yy += 38.0;
    if let Some(slot) = live.and_then(|l| l.slot) {
        cv.text_fit(96.0, yy, line, &slot.text(), 1000.0);
        yy += 38.0;
    }
    let by = yy + 44.0;
    let label = match state {
        Some(LendState::Busy) => ask_host(&b.host),
        Some(LendState::Mine) => tr("Revenir", "Come back").to_string(),
        _ => tr("Emprunter", "Borrow").to_string(),
    };
    let busy = app.borrow.busy && app.borrow.id == b.id;
    if busy {
        let t = app.borrow.started.elapsed().as_secs_f32();
        let (cx, cy) = (116.0, by + 40.0);
        cv.circle(cx, cy, 14.0, HALO.alpha(0.2 + 0.3 * (t * 4.0).sin().abs()));
        cv.circle(cx, cy, 6.0, SPECTRE);
        let text = if app.borrow.waiting { waiting_for(&b.host) } else { format!("{}…", tr("Préparation de l'ordinateur", "Preparing the computer")) };
        let tw = cv.text(cx + 30.0, cy + 9.0, Text::new(Font::Regular, 27.0, FROST), &text);
        if app.borrow.waiting {
            widgets::secondary(cv, f, Target::BorrowCancel, cx + 30.0 + tw + 40.0, cy - 30.0, tr("Annuler", "Cancel"), 22.0);
        }
        return tr("Annuler", "Cancel").to_string();
    }
    let enabled = state.is_none_or(LendState::borrowable);
    let bw = widgets::primary_state(cv, f, Target::Borrow, 96.0, by, &label, enabled);
    let mut x = 96.0 + bw + 28.0;
    // La puce « HDR » de l'ami, comme celle d'un hôte (écran HDR seulement).
    if let Some(u) = app.borrowed_hdr_ui(&b.id) {
        x += widgets::chip_state(cv, f, Target::HdrChip, x, by + 14.0, "HDR", u.on, u.available()) + 28.0;
        if f.focus == Target::HdrChip {
            cv.text_fit(100.0, by + 84.0 + 44.0, Text::new(Font::Regular, 22.0, FROST_3), u.help(), W - 200.0);
        }
    }
    widgets::secondary(cv, f, Target::BorrowRemove, x, by + 10.0, tr("Retirer cet ordinateur", "Remove this computer"), 22.0);
    if let Some(m) = app.borrow.message.as_ref().filter(|_| app.borrow.id == b.id) {
        cv.text_fit(96.0, by + 130.0, Text::new(Font::Regular, 25.0, DANGER), m, 1400.0);
    }
    label
}
