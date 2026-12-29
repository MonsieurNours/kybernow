//! Accueil (docs/link-ui.md, « Accueil ») : l'ordinateur choisi en plein
//! cadre (la dernière image de sa dernière session, sinon l'aperçu d'Admin,
//! sinon sa signature), son état, son nom, son système, l'écran que la session
//! demandera, « Se connecter », les profils et leur phrase, « Réglages » ; au
//! salon, les manettes. Rien de technique : les chiffres sont dans
//! Réglages › Statistiques. En bas les ordinateurs (nom et état) ; à la
//! manette, la légende des boutons.

use super::canvas::{Align, Canvas, Font, Rgba, Text};
use super::icons::Icon;
use super::theme::*;
use super::widgets::{self, card, eyebrow, legend, legend_width, primary, segments};
use super::{launch, shade, signature, title_bar, unit, Frame};
use crate::app::{ask_host, profile_phrase, waiting_for, App, Layout, LendState, NetKind, Online, Rect, Target};
use crate::i18n::{decimal, english, tr};
use crate::model::{Host, Profile};

pub fn draw(app: &App, cv: &mut Canvas, f: &mut Frame) {
    draw_body(app, cv, f, true);
}

/// L'accueil ; `logo` : dessiner le logo de l'en-tête (le lancement le pose lui-même).
pub fn draw_body(app: &App, cv: &mut Canvas, f: &mut Frame, logo: bool) {
    let host = app.selected();
    if let Some(c) = app.selected_console() {
        super::ps::backdrop(cv, c, app.ps_state(&c.host_id) == crate::ps::PsState::Offline);
        return match app.layout {
            Layout::Desktop => desktop(app, cv, f, None),
            Layout::Handheld | Layout::Tv => console(app, cv, f, None, logo),
        };
    }
    match app.selected_borrowed() {
        // L'ordinateur d'un ami : sa signature, d'après l'empreinte de son Admin.
        Some(b) => {
            signature(cv, b.fingerprint.as_deref(), app.lend_live.get(&b.id).and_then(|l| l.state) == Some(LendState::Offline));
            shade(cv);
        }
        None => backdrop(app, cv, host),
    }
    match app.layout {
        Layout::Desktop => desktop(app, cv, f, host),
        Layout::Handheld | Layout::Tv => console(app, cv, f, host, logo),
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

/// Le fond : l'image de l'ordinateur (assombrie hors ligne), sinon sa signature.
pub fn backdrop(app: &App, cv: &mut Canvas, host: Option<&Host>) {
    let offline = host.and_then(|h| app.live.get(&h.id)).is_some_and(|l| l.online == Online::Offline);
    match host.and_then(|h| app.images.get(&h.id)) {
        Some(img) => {
            cv.clear(INK_BG);
            let (w, h) = (cv.w, cv.h);
            cv.image_cover(img, 0.0, 0.0, w, h, if offline { 0.35 } else { 0.92 });
        }
        None => signature(cv, host.and_then(|h| h.fingerprint.as_deref()), offline),
    }
    shade(cv);
}

/// État de l'ordinateur : texte, couleur, lueur. Prêté (prêt de l'ordinateur) : « Prêté à Léa jusqu'à 18 h », et
/// pendant la reprise « Reprise dans 1:42 ».
fn status(app: &App, h: &Host) -> (String, Rgba, bool) {
    if let Some(v) = app.live.get(&h.id).and_then(|l| l.lend_view.as_ref()).filter(|v| v.lent()) {
        let line = v.lent_line().unwrap_or_default();
        return match v.taking_back(crate::model::now_secs()) {
            Some(t) => (format!("{line} · {t}"), WARN, true),
            None => (line, WARN, true),
        };
    }
    // Une erreur sous le nom, quand il y en a (docs/link-ui.md).
    if let Some(e) = app.live.get(&h.id).and_then(|l| l.error) {
        return (e.text().to_string(), WARN, false);
    }
    let t = match app.live.get(&h.id).map(|l| l.online).unwrap_or_default() {
        Online::Online => (tr("En ligne", "Online"), OK, true),
        // Joignable seulement par le relais (docs/relais.md).
        Online::Away => (tr("Hors de chez vous", "Away from home"), OK, true),
        Online::Offline => (tr("Hors ligne", "Offline"), FAINT, false),
        Online::Unknown => (tr("Recherche…", "Searching…"), FAINT, false),
    };
    (t.0.to_string(), t.1, t.2)
}

/// L'écran que la session demandera (même calcul qu'elle) : l'écran virtuel
/// à la taille de cet appareil (ou plusieurs, au bureau : le nombre d'écrans
/// que la session prendra), sur mesure, ou ceux de l'ordinateur tels
/// quels (réglage coupé, ou Station sans écran virtuel). Les chiffres en
/// Martian Mono.
fn display_parts(app: &App, h: &Host) -> Vec<(String, bool)> {
    if !app.virtual_display_usable(h) {
        return vec![(tr("Les écrans de l'ordinateur, tels quels", "The computer's own displays, as they are").into(), false)];
    }
    // HDR allumé et proposé : « …, en HDR » (docs/link-ui.md, « HDR »).
    let hdr = app.hdr_on(h).then(|| (tr(", en HDR", ", in HDR").to_string(), false));
    // Plusieurs écrans (bureau) : « 3 écrans, à la taille de ceux de cet appareil », le même calcul que la session.
    if app.multi_screens() && app.screens_plan.count >= 2 {
        let n = app.screens_plan.count.to_string();
        let mut v = if english() {
            vec![(n, true), (" displays, sized for this device's screens".into(), false)]
        } else {
            vec![(n, true), (" écrans, à la taille de ceux de cet appareil".into(), false)]
        };
        v.extend(hdr);
        return v;
    }
    let (w, hh, fps) = app.session_mode(h);
    let custom = h.settings.resolution != 0 || h.settings.fps != 0;
    let (size, hz) = (format!("{w} × {hh}"), format!("{fps} Hz"));
    let mut v = if english() {
        vec![(size, true), (" display at ".into(), false), (hz, true)]
    } else {
        vec![("Écran de ".into(), false), (size, true), (" à ".into(), false), (hz, true)]
    };
    if !custom {
        v.push((tr(", à la taille de cet écran", ", sized for this screen").into(), false));
    }
    v.extend(hdr);
    v
}

/// La puce « HDR » de cet ordinateur, à côté du profil (écran HDR seulement) ; rend sa largeur (avec l'écart qui la
/// suit) et son aide quand elle est survolée ou au focus.
#[allow(clippy::too_many_arguments)]
pub(super) fn hdr_chip(cv: &mut Canvas, f: &mut Frame, ui: Option<crate::app::HdrUi>, x: f32, y: f32, h: f32, size: f32, gap: f32) -> (f32, Option<&'static str>) {
    let Some(u) = ui else { return (0.0, None) };
    let (w, over) = widgets::hdr_chip(cv, f, x, y, h, size, u);
    (w + gap, over.then(|| u.help()))
}

/// Le même texte, d'une traite.
pub fn display_line(app: &App, h: &Host) -> String {
    display_parts(app, h).into_iter().map(|p| p.0).collect()
}

fn display_chip(app: &App, cv: &mut Canvas, h: &Host, x: f32, y: f32, ch: f32, size: f32) -> f32 {
    let parts = display_parts(app, h);
    let refs: Vec<(&str, bool)> = parts.iter().map(|(s, m)| (s.as_str(), *m)).collect();
    widgets::info_chip(cv, x, y, ch, size, Icon::Monitor, &refs)
}

/// « 2 manettes », « 1 manette », « Aucune manette ».
/// Les manettes branchées ; « Manettes indisponibles sur cet ordinateur » quand l'ordinateur n'en crée pas
/// (docs/link-ui.md, « Manettes indisponibles »).
fn pads_label(n: usize, unavailable: bool) -> String {
    if unavailable {
        return tr("Manettes indisponibles sur cet ordinateur", "Controllers unavailable on this computer").into();
    }
    match n {
        0 => tr("Aucune manette", "No controller").into(),
        1 => tr("1 manette", "1 controller").into(),
        n => format!("{n} {}", tr("manettes", "controllers")),
    }
}

/// Ce que fait le bouton principal (et A sur l'accueil) : cible, libellé, symbole ▶.
pub(super) fn main_action(app: &App, h: &Host) -> (Target, &'static str, bool) {
    // Prêté : « Reprendre l'ordinateur » ; pendant la reprise (préavis de 2 min), « Reprendre tout de suite ».
    if let Some(v) = app.live.get(&h.id).and_then(|l| l.lend_view.as_ref()).filter(|v| v.lent()) {
        return if v.taking_back(crate::model::now_secs()).is_some() {
            (Target::TakeBackNow, tr("Reprendre tout de suite", "Take back now"), false)
        } else {
            (Target::TakeBack, tr("Reprendre l'ordinateur", "Take back the computer"), false)
        };
    }
    let offline = app.live.get(&h.id).is_some_and(|l| l.online == Online::Offline);
    match (offline, h.can_wake()) {
        (true, true) if app.is_waking(&h.id) => (Target::Wake, tr("Réveil de l'ordinateur…", "Waking the computer…"), false),
        (true, true) => (Target::Wake, tr("Réveiller l'ordinateur", "Wake the computer"), false),
        (true, false) => (Target::Retry, tr("Réessayer", "Try again"), false),
        // Droit « Regarder » seul (ordinateur d'un compte) : « Regarder » à la place de « Se connecter ».
        _ if app.host_watch_only(&h.id) && app.watch_waiting(&h.id) => (Target::Connect, tr("Regarder…", "Watch…"), false),
        _ if app.host_watch_only(&h.id) => (Target::Connect, crate::app::watch_word(), true),
        _ => (Target::Connect, tr("Se connecter", "Connect"), true),
    }
}

/// Ce que fait A sur l'accueil, pour la légende.
fn main_label(app: &App, h: &Host) -> &'static str {
    main_action(app, h).1
}

/// Les profils, et « Personnalisé » quand les réglages s'en écartent (il ouvre les réglages).
fn profile_items(h: &Host) -> Vec<(Target, String, bool, bool)> {
    let custom = h.settings.custom();
    let mut items: Vec<(Target, String, bool, bool)> = Profile::ALL.iter().map(|p| (Target::Chip(*p), profile_label(*p).to_string(), !custom && h.settings.profile == *p, false)).collect();
    if custom {
        items.push((Target::CustomChip, tr("Personnalisé", "Custom").into(), true, false));
    }
    items
}

/// La rangée de l'accueil : le bouton principal, puis les profils, la puce HDR, « Réglages » et « Regarder » (un
/// ordinateur d'un compte avec les droits « Ouvrir le bureau » et « Regarder », docs/link-ui.md, « Comptes
/// KyberNow »). Sur une ligne quand elle tient dans `max` (la largeur de l'écran, marges ôtées), sinon les profils et la suite passent dessous
/// (docs/link-ui.md, « Principes » : un bouton ne passe jamais sur deux lignes, ni ne sort de l'écran). `bh` :
/// hauteur du bouton principal ; `ch`, `size` : hauteur et texte des autres ; `gap1` : écart après le bouton
/// principal, `gap` entre les autres. Rend la hauteur de la rangée et l'aide de la puce HDR.
#[allow(clippy::too_many_arguments)]
fn action_row(app: &App, cv: &mut Canvas, f: &mut Frame, hst: &Host, x0: f32, y: f32, max: f32, bh: f32, ch: f32, size: f32, gap1: f32, gap: f32) -> (f32, Option<&'static str>) {
    let (target, label, play) = main_action(app, hst);
    let items = profile_items(hst);
    let hdr = app.hdr_ui(hst);
    let watch = app.watch_in_menu(&hst.id) && !app.live.get(&hst.id).is_some_and(|l| l.online == Online::Offline);
    let watch_label = if app.watch_waiting(&hst.id) { tr("Regarder…", "Watch…") } else { crate::app::watch_word() };
    let mw = widgets::primary_width(cv, bh, label, play);
    let rest = widgets::segments_width(cv, ch, size, &items)
        + gap
        + if hdr.is_some() { widgets::hdr_chip_width(cv, size) + gap } else { 0.0 }
        + widgets::ghost_width(cv, size, true, tr("Réglages", "Settings"))
        + if watch { gap + widgets::ghost_width(cv, size, true, watch_label) } else { 0.0 };
    let one_line = mw + gap1 + rest <= max;
    primary(cv, f, target, x0, y, bh, label, play);
    let (mut x, cy, height) = if one_line { (x0 + mw + gap1, y + (bh - ch) / 2.0, bh) } else { (x0, y + bh + gap, bh + gap + ch) };
    x += segments(cv, f, x, cy, ch, size, &items) + gap;
    let (hw, help) = hdr_chip(cv, f, hdr, x, cy, ch, size, gap);
    x += hw;
    x += widgets::ghost(cv, f, Target::HostSettings, x, cy, ch, size, Some(Icon::Gear), tr("Réglages", "Settings"), MUTED) + gap;
    if watch {
        widgets::ghost(cv, f, Target::Watch, x, cy, ch, size, Some(Icon::Eye), watch_label, MUTED);
    }
    (height, help)
}

fn phrase(h: &Host) -> &'static str {
    profile_phrase((!h.settings.custom()).then_some(h.settings.profile))
}

/// Une heure locale « 19:42 ».
fn clock() -> String {
    kybernow_ui::time::local_hhmm()
}

// MARK: - Bureau

fn desktop(app: &App, cv: &mut Canvas, f: &mut Frame, host: Option<&Host>) {
    let top = title_bar(app, cv, f);
    let (w, h) = (cv.w, cv.h);
    let x0 = 48.0;
    let hero_max = (w - 2.0 * x0).min(940.0);
    let mut y = top + 44.0;
    if let Some(b) = app.selected_borrowed() {
        borrowed_hero(app, cv, f, b, x0, y, 1.0, hero_max);
    }
    if let Some(c) = app.selected_console() {
        super::ps::hero(app, cv, f, c, x0, y, 1.0, hero_max);
    }
    match host.filter(|_| app.selected_borrowed().is_none() && app.selected_console().is_none()) {
        Some(hst) => {
            let (st, color, glow) = status(app, hst);
            widgets::dot(cv, x0 + 4.0, y + 7.0, 4.0, color, glow);
            eyebrow(cv, x0 + 16.0, y + 11.0, 11.0, color, &st);
            y += 26.0;
            cv.text_shrink(x0 - 2.0, y + 46.0, Text::new(Font::Display, 60.0, FROST).tracking(-1.2), &hst.name, hero_max);
            y += 68.0;
            if let Some(os) = &hst.os {
                cv.text_fit(x0, y + 12.0, Text::new(Font::Mono, 13.0, MUTED), os, hero_max);
                y += 28.0;
            }
            display_chip(app, cv, hst, x0, y, 36.0, 14.0);
            y += 36.0 + 24.0;
            // Le bouton principal, puis (sur la même ligne, ou dessous quand elle ne tient pas) profils, HDR, réglages.
            let (rh, help) = action_row(app, cv, f, hst, x0, y, w - 2.0 * x0, 52.0, 46.0, 14.0, 18.0, 12.0);
            y += rh + 30.0;
            // La rangée sur deux lignes dans la fenêtre la plus basse : le bandeau de la mise à jour prend la place
            // de la phrase du profil plutôt que de passer sur « Vos ordinateurs ».
            let room = h - 40.0 - 96.0 - 14.0 - 16.0;
            let banner_h = super::offer::height(app, cv, &hst.id, hero_max);
            if banner_h > 0.0 && y + 20.0 + banner_h > room {
                y -= 34.0;
            } else {
                match app.wake_note(&hst.id).filter(|_| help.is_none()) {
                    // Jusqu'à deux lignes : hors ligne, aucun bandeau ne vient dessous.
                    Some(note) => {
                        cv.paragraph(x0, y, Text::new(Font::Regular, 14.0, MUTED), note, hero_max, 20.0);
                    }
                    None => {
                        cv.text_fit(x0, y, Text::new(Font::Regular, 14.0, FAINT), help.unwrap_or_else(|| phrase(hst)), hero_max);
                    }
                }
            }
            // La mise à jour de la Station, sous la rangée (docs/link-ui.md, « Mise à jour des Stations »).
            let ob = super::offer::banner(app, cv, f, &hst.id, x0, y + 20.0, hero_max);
            // Sans compte, après un appairage : le bandeau du compte, sous celui de la mise à jour s'il y en a un.
            super::welcome::paired_banner(app, cv, f, &hst.id, x0, y + 20.0 + if ob > 0.0 { ob + 12.0 } else { 0.0 }, hero_max, h - 40.0 - 96.0 - 30.0);
        }
        None if app.selected_borrowed().is_some() || app.selected_console().is_some() => {}
        None => welcome(app, cv, f, x0, y, 1.0, hero_max),
    }
    // Les ordinateurs.
    let ch = 96.0;
    let cy = h - 40.0 - ch;
    eyebrow(cv, x0, cy - 14.0, 11.0, FAINT, tr("Vos ordinateurs", "Your computers"));
    cards(app, cv, f, x0, cy, 244.0, ch, 14.0, w - 2.0 * x0, 1.0, true);
}

/// Sans ordinateur (docs/link-ui.md, « Comptes KyberNow ») : « Retrouvez vos ordinateurs », le texte, « Connecter un
/// compte » et son aide (la page du relais au bureau, un code au salon) ; puis « ou sans compte » et les
/// boutons de toujours : « Ajouter un ordinateur ou une console », « Rejoindre avec un code ».
fn welcome(app: &App, cv: &mut Canvas, f: &mut Frame, x0: f32, y: f32, u: f32, max: f32) {
    eyebrow(cv, x0, y + 11.0 * u, 11.0 * u, FAINT, tr("Bienvenue", "Welcome"));
    let style = Text::new(Font::Display, 48.0 * u, FROST).tracking(-1.0 * u);
    cv.text_shrink(x0 - 2.0, y + 64.0 * u, style, tr("Retrouvez vos ordinateurs", "Find your computers"), max);
    let text_w = max.min(640.0 * u);
    let mut yy = y + 100.0 * u;
    yy += cv.paragraph(
        x0,
        yy,
        Text::new(Font::Regular, 15.0 * u, MUTED),
        tr(
            "Avec un compte KyberNow, vos ordinateurs et ceux qu'on vous a ouverts arrivent ici, où que vous soyez.",
            "With a KyberNow account, your computers and the ones opened to you show up here, wherever you are.",
        ),
        text_w,
        23.0 * u,
    );
    yy += 4.0 * u;
    // Au bureau, le choix du relais reste accessible à côté du bouton, y compris sur le relais public.
    let bw = primary(cv, f, Target::AccountSignIn, x0, yy, 52.0 * u, &app.connect_label(), false);
    if !app.sign_in_by_code() {
        widgets::ghost(cv, f, Target::AccountChooseRelay, x0 + bw + 18.0 * u, yy + 4.0 * u, 44.0 * u, 15.0 * u, None, crate::accounts::another_relay_label(), MUTED);
    }
    yy += 52.0 * u + 24.0 * u;
    yy += cv.paragraph(x0, yy, Text::new(Font::Regular, 13.5 * u, FAINT), crate::accounts::sign_in_help(app.sign_in_by_code()), text_w, 20.0 * u);
    yy += 8.0 * u;
    // « ou sans compte », puis l'ajout et « Rejoindre avec un code » (KyberNow Share, prêt, invitation).
    let sep = Text::new(Font::Mono, 11.0 * u, GHOST).tracking(1.2 * u);
    let sw = cv.text(x0, yy + 22.0 * u + 4.0 * u, sep, &tr("ou sans compte", "or without an account").to_uppercase());
    let mut bx = x0 + sw + 18.0 * u;
    bx += widgets::ghost(cv, f, Target::AddCard, bx, yy, 44.0 * u, 14.5 * u, Some(Icon::Plus), tr("Ajouter un ordinateur ou une console", "Add a computer or a console"), MUTED) + 10.0 * u;
    widgets::ghost(cv, f, Target::JoinCard, bx, yy, 44.0 * u, 14.5 * u, Some(Icon::Share), tr("Rejoindre avec un code", "Join with a code"), MUTED);
}

/// La rangée des ordinateurs : enregistrés (nom et état), trouvés sur le
/// réseau, ajouter.
#[allow(clippy::too_many_arguments)]
fn cards(app: &App, cv: &mut Canvas, f: &mut Frame, x0: f32, y: f32, cw: f32, ch: f32, gap: f32, width: f32, u: f32, add_card: bool) {
    let fit = (((width + gap) / (cw + gap)).floor() as usize).max(1);
    let selected = app.store.selected.clone().filter(|s| s.starts_with(crate::ps::SELECTED)).or_else(|| app.selected_borrowed().map(|b| b.id.clone())).or_else(|| app.selected().map(|h| h.id.clone()));
    let mut slots = fit;
    let found = app.new_found();
    if add_card {
        slots = slots.saturating_sub(1);
    }
    // La carte du compte (sans compte) : seulement sur des places libres, après les ordinateurs, les consoles et ceux
    // du réseau ; elle n'en pousse aucun hors de la rangée (docs/link-ui.md, « Accueil et compte KyberNow »).
    let others = app.store.hosts.len() + app.store.borrowed.len() + app.store.ps_consoles.len() + found.len();
    let account = if add_card { super::welcome::card_slots(app, slots.saturating_sub(others)) } else { 0 };
    slots -= account;
    let gap_row = gap;
    let mut x = x0;
    // Les ordinateurs empruntés et les consoles gardent leur place dans la rangée (une au moins reste aux ordinateurs
    // appairés).
    let reserved = (app.store.borrowed.len() + app.store.ps_consoles.len()).min(slots.saturating_sub(1));
    for (i, h) in app.store.hosts.iter().enumerate() {
        if slots <= reserved {
            break;
        }
        let live = app.live.get(&h.id).map(|l| l.online).unwrap_or_default();
        let (dot, line) = match live {
            Online::Online => (OK, tr("En ligne", "Online")),
            Online::Away => (OK, tr("Hors de chez vous", "Away from home")),
            Online::Offline => (GHOST, tr("Hors ligne", "Offline")),
            Online::Unknown => (FAINT, tr("Recherche…", "Searching…")),
        };
        // Prêté (vu de l'hôte) : « Prêté à Léa » à la place de son état.
        let lent = app.live.get(&h.id).and_then(|l| l.lend_view.as_ref()).and_then(|v| v.lent_line());
        let (dot, line) = match &lent {
            Some(l) => (WARN, l.as_str()),
            None => (dot, line),
        };
        // « En ligne · Mise à jour » : la Station a une mise à jour que cet appareil peut proposer (« Plus tard » ne
        // l'enlève pas).
        let line = if lent.is_none() && app.live.get(&h.id).is_some_and(|l| l.offer.chip) { format!("{line}{}", crate::station_offer::chip_suffix()) } else { line.to_string() };
        // La pastille d'origine (« Compte », « Appairé »…), seulement quand un compte est connecté.
        let lines: Vec<&str> = std::iter::once(line.as_str()).chain(app.origin(&h.id)).collect();
        card(cv, f, Target::Host(i), Rect::new(x, y, cw, ch), u, &h.name, Some(dot), None, &lines, selected.as_deref() == Some(&h.id), false, live == Online::Offline);
        x += cw + gap;
        slots -= 1;
    }
    // Les ordinateurs empruntés (prêt de l'ordinateur) : « Ordinateur de {hôte} » et son état.
    for (i, b) in app.store.borrowed.iter().enumerate() {
        if slots == 0 {
            break;
        }
        let state = app.lend_live.get(&b.id).and_then(|l| l.state);
        let (dot, _) = lend_color(state);
        let line = state.map(LendState::label).unwrap_or(tr("Recherche…", "Searching…"));
        card(cv, f, Target::Borrowed(i), Rect::new(x, y, cw, ch), u, &b.title(), Some(dot), None, &[line], selected.as_deref() == Some(&b.id), false, state == Some(LendState::Offline));
        x += cw + gap;
        slots -= 1;
    }
    // Les consoles PlayStation : associées, puis celles du réseau pas encore associées.
    super::ps::cards(app, cv, f, &mut x, y, cw, ch, gap, u, &mut slots, selected.as_deref());
    for (i, fd) in found.iter().enumerate() {
        if slots == 0 {
            break;
        }
        card(cv, f, Target::Found(i), Rect::new(x, y, cw, ch), u, &fd.name, None, None, &[tr("Sur le réseau", "On your network")], false, true, false);
        x += cw + gap;
        slots -= 1;
    }
    if add_card {
        // Deux cartes dans la place d'une : « Ajouter un ordinateur » et, dessous, « Rejoindre avec un
        // code » (KyberNow Share) ; la rangée ne perd pas un ordinateur de plus.
        let gap = 8.0 * u;
        let hh = (ch - gap) / 2.0;
        action_card(cv, f, Target::AddCard, Rect::new(x, y, cw, hh), u, Icon::Plus, tr("Ajouter un ordinateur ou une console", "Add a computer or a console"));
        action_card(cv, f, Target::JoinCard, Rect::new(x, y + hh + gap, cw, hh), u, Icon::Share, tr("Rejoindre avec un code", "Join with a code"));
        // La carte du compte, en dernier.
        if account > 0 {
            let aw = account as f32 * cw + (account - 1) as f32 * gap_row;
            super::welcome::account_card(app, cv, f, Rect::new(x + cw + gap_row, y, aw, ch), u, account >= 2);
        }
    }
}

/// « Emprunter », ou « Demander à {hôte} » quand l'ordinateur est utilisé.
pub fn borrow_label(app: &App, b: &crate::model::Borrowed) -> String {
    match app.lend_live.get(&b.id).and_then(|l| l.state) {
        Some(LendState::Busy) => ask_host(&b.host),
        Some(LendState::Mine) => tr("Revenir", "Come back").into(),
        _ => tr("Emprunter", "Borrow").into(),
    }
}

/// La couleur de l'état de l'ordinateur d'un ami : vert libre, ambre occupé, éteint ailleurs.
fn lend_color(state: Option<LendState>) -> (Rgba, bool) {
    match state {
        Some(LendState::Free) => (OK, true),
        Some(LendState::Busy) => (WARN, true),
        Some(LendState::Offline) => (GHOST, false),
        _ => (FAINT, false),
    }
}

/// L'ordinateur d'un ami (prêt de l'ordinateur) : son état (« Disponible », « Occupé »…), « Ordinateur de {hôte} », le
/// nom de l'ordinateur, le créneau ; « Emprunter » (« Demander à {hôte} » s'il est utilisé), ou pendant l'emprunt
/// « Préparation de l'ordinateur… », « En attente de {hôte}… » et « Annuler » ; ce que la Station a refusé ;
/// « Retirer cet ordinateur ».
#[allow(clippy::too_many_arguments)]
fn borrowed_hero(app: &App, cv: &mut Canvas, f: &mut Frame, b: &crate::model::Borrowed, x0: f32, y0: f32, u: f32, hero_max: f32) {
    let desktop = app.layout == Layout::Desktop;
    let live = app.lend_live.get(&b.id);
    let state = live.and_then(|l| l.state);
    let (color, glow) = lend_color(state);
    let mut y = y0;
    widgets::dot(cv, x0 + 4.0 * u, y + 7.0 * u, 4.0 * u, color, glow);
    eyebrow(cv, x0 + 16.0 * u, y + 11.0 * u, if desktop { 11.0 } else { 12.0 * u }, color, state.map(LendState::label).unwrap_or(tr("Recherche…", "Searching…")));
    y += 26.0 * u;
    let size = if desktop { 60.0 } else { 64.0 * u };
    cv.text_shrink(x0 - 2.0, y + 46.0 * u, Text::new(Font::Display, size, FROST).tracking(-1.2 * u), &b.title(), hero_max);
    y += 68.0 * u;
    cv.text_fit(x0, y + 12.0 * u, Text::new(Font::Mono, 13.0 * u, MUTED), &b.computer, hero_max);
    y += 28.0 * u;
    if let Some(slot) = live.and_then(|l| l.slot) {
        widgets::info_chip(cv, x0, y, 36.0 * u, 14.0 * u, Icon::Lend, &[(&slot.text(), false)]);
        y += 36.0 * u + 24.0 * u;
    } else {
        y += 12.0 * u;
    }
    let bh = if desktop { 52.0 } else { 60.0 * u };
    let busy = app.borrow.busy && app.borrow.id == b.id;
    if busy {
        // L'emprunt en cours : le cercle d'attente, l'étape, et « Annuler » pendant l'attente de l'accord de l'hôte.
        let t = app.borrow.started.elapsed().as_secs_f32();
        let (cx, cy) = (x0 + 12.0 * u, y + bh / 2.0);
        let a0 = if app.reduce_motion { 0.0 } else { t * 4.0 };
        let pts: Vec<(f32, f32)> = (0..=16)
            .map(|i| {
                let a = a0 + i as f32 * 0.28;
                (cx + 10.0 * u * a.cos(), cy + 10.0 * u * a.sin())
            })
            .collect();
        cv.polyline(&pts, 2.2 * u, SPECTRE);
        let text = if app.borrow.waiting { waiting_for(&b.host) } else { format!("{}…", tr("Préparation de l'ordinateur", "Preparing the computer")) };
        let tw = cv.text(x0 + 34.0 * u, cy + 6.0 * u, Text::new(Font::Regular, 17.0 * u, FROST), &text);
        if app.borrow.waiting {
            widgets::ghost(cv, f, Target::BorrowCancel, x0 + 34.0 * u + tw + 20.0 * u, cy - 22.0 * u, 44.0 * u, 15.0 * u, None, tr("Annuler", "Cancel"), MUTED);
        }
    } else {
        let enabled = state.is_none_or(LendState::borrowable);
        let bw = widgets::primary_state(cv, f, Target::Borrow, x0, y, bh, &borrow_label(app, b), true, enabled);
        // La puce « HDR » de l'ami, comme celle d'un hôte (écran HDR seulement).
        let (hw, help) = hdr_chip(cv, f, app.borrowed_hdr_ui(&b.id), x0 + bw + 18.0 * u, y + 3.0 * u, bh - 6.0 * u, 14.0 * u, 12.0 * u);
        widgets::ghost(cv, f, Target::BorrowRemove, x0 + bw + 18.0 * u + hw, y + 3.0 * u, bh - 6.0 * u, 14.0 * u, None, tr("Retirer cet ordinateur", "Remove this computer"), MUTED);
        if let Some(help) = help {
            cv.text_fit(x0, y + bh + 26.0 * u, Text::new(Font::Regular, 15.0 * u, FAINT), help, hero_max);
        }
    }
    y += bh + 26.0 * u;
    if let Some(m) = app.borrow.message.as_ref().filter(|_| app.borrow.id == b.id && !busy) {
        cv.text_fit(x0, y, Text::new(Font::Regular, 15.0 * u, WARN), m, hero_max);
    }
}

/// Une carte en pointillés, une action : son icône et son libellé, centrés.
fn action_card(cv: &mut Canvas, f: &mut Frame, t: Target, r: Rect, u: f32, icon: Icon, label: &str) {
    let (focused, hover) = f.state(t, r);
    if focused {
        widgets::ring(cv, r, 10.0 * u);
    }
    cv.rrect(r.x, r.y, r.w, r.h, 10.0 * u, if hover { Rgba(20, 27, 35, 235) } else { CARD });
    cv.rrect_dashed(r.x, r.y, r.w, r.h, 10.0 * u, 1.0, LINE_2);
    let mut size = 15.0 * u;
    let style = |size: f32| Text::new(Font::Regular, size, if hover { FROST } else { MUTED });
    let isz = 18.0 * u;
    let max = r.w - 24.0 * u - isz - 10.0 * u;
    // « Ajouter un ordinateur ou une console » : sur deux lignes plutôt que coupé.
    let two = cv.text_width(style(size), label) > max;
    if two {
        size = 13.5 * u;
    }
    let tw = cv.text_width(style(size), label).min(max) + isz + 10.0 * u;
    let tx = r.x + (r.w - tw) / 2.0;
    cv.icon(&icon, tx, r.y + (r.h - isz) / 2.0, isz, 1.8, MUTED);
    let (x, y) = (tx + isz + 10.0 * u, r.y + r.h / 2.0 + size * 0.36);
    if two {
        cv.two_lines_up(x, y + 8.5 * u, style(size), label, max, 17.0 * u);
    } else {
        cv.text(x, y, style(size), label);
    }
}

// MARK: - Console (Deck, salon)

fn console(app: &App, cv: &mut Canvas, f: &mut Frame, host: Option<&Host>, logo: bool) {
    let u = unit(app.layout);
    let tv = app.layout == Layout::Tv;
    let (w, h) = (cv.w, cv.h);
    let x0 = if tv { 96.0 } else { 40.0 };
    let header = 56.0 * u + if tv { 12.0 } else { 0.0 };
    // En-tête : logo, réseau, batterie, heure.
    if logo {
        let (lx, ly, lh) = launch::header_logo(app.layout);
        cv.logo_link(lx, ly, lh, 1.0);
    }
    let left = status_line(app, cv, w - x0, header / 2.0 + 5.0 * u, u);
    // Sans compte : « Connecter un compte », à gauche du réseau et de l'heure.
    super::welcome::account_button(app, cv, f, left - 24.0 * u, header / 2.0 - 17.0 * u, 34.0 * u, 14.0 * u);
    let hero_max = (w - 2.0 * x0).min(if tv { 1300.0 } else { 900.0 });
    let mut y = header + 36.0 * u;
    if let Some(b) = app.selected_borrowed() {
        borrowed_hero(app, cv, f, b, x0, y, u, hero_max);
    }
    if let Some(c) = app.selected_console() {
        super::ps::hero(app, cv, f, c, x0, y, u, hero_max);
    }
    match host.filter(|_| app.selected_borrowed().is_none() && app.selected_console().is_none()) {
        Some(hst) => {
            let (st, color, glow) = status(app, hst);
            widgets::dot(cv, x0 + 4.0 * u, y + 8.0 * u, 4.0 * u, color, glow);
            eyebrow(cv, x0 + 16.0 * u, y + 12.0 * u, 12.0 * u, color, &st);
            y += 28.0 * u;
            // ‹ nom › : la croix change d'ordinateur quand le bouton principal a le focus.
            let many = app.store.hosts.len() > 1;
            let arrows = Text::new(Font::Mono, 22.0 * u, GHOST);
            let mut nx = x0;
            if many {
                nx += cv.text(x0, y + 44.0 * u, arrows, "‹") + 18.0 * u;
            }
            let name_w = cv.text_shrink(nx - 2.0, y + 50.0 * u, Text::new(Font::Display, 64.0 * u, FROST).tracking(-1.3 * u), &hst.name, hero_max - 140.0 * u);
            if many {
                let ax = nx + name_w + 18.0 * u;
                let aw = cv.text(ax, y + 44.0 * u, arrows, "›");
                let n = app.selected_index().unwrap_or(0) + 1;
                cv.text(ax + aw + 14.0 * u, y + 42.0 * u, Text::new(Font::Mono, 13.0 * u, FAINT), &format!("{n} / {}", app.store.hosts.len()));
            }
            y += 72.0 * u;
            if let Some(os) = &hst.os {
                cv.text_fit(x0, y + 10.0 * u, Text::new(Font::Mono, 14.0 * u, MUTED), os, hero_max);
                y += 26.0 * u;
            }
            let cw = display_chip(app, cv, hst, x0, y, 40.0 * u, 16.0 * u);
            // Au salon (et sur KyberNow Link OS), les manettes branchées.
            if tv {
                widgets::info_chip(cv, x0 + cw + 14.0 * u, y, 40.0 * u, 16.0 * u, Icon::Gamepad, &[(&pads_label(app.pads.len(), app.live.get(&hst.id).is_some_and(|l| l.pads_unavailable)), false)]);
            }
            y += 40.0 * u + 28.0 * u;
            // « Réglages » se voit et se touche (écran tactile du Deck, souris) ; Y l'ouvre aussi. Sur une ligne, ou
            // les profils et la suite dessous quand elle ne tient pas.
            let (rh, help) = action_row(app, cv, f, hst, x0, y, w - 2.0 * x0, 60.0 * u, 52.0 * u, 17.0 * u, 22.0 * u, 14.0 * u);
            y += rh + 30.0 * u;
            match app.wake_note(&hst.id).filter(|_| help.is_none()) {
                Some(note) => {
                    cv.paragraph(x0, y, Text::new(Font::Regular, 15.0 * u, MUTED), note, hero_max, 22.0 * u);
                }
                None => {
                    cv.text_fit(x0, y, Text::new(Font::Regular, 15.0 * u, FAINT), help.unwrap_or_else(|| phrase(hst)), hero_max);
                }
            }
            // La mise à jour de la Station, sous la rangée ; la flèche bas depuis « Se connecter » y mène.
            let ob = super::offer::banner(app, cv, f, &hst.id, x0, y + 22.0 * u, hero_max);
            let limit = h - 56.0 * u - if tv { 4.0 } else { 0.0 } - 28.0 * u - if tv { 132.0 } else { 96.0 } - 30.0 * u;
            super::welcome::paired_banner(app, cv, f, &hst.id, x0, y + 22.0 * u + if ob > 0.0 { ob + 12.0 * u } else { 0.0 }, hero_max, limit);
        }
        None if app.selected_borrowed().is_some() || app.selected_console().is_some() => {}
        None => welcome(app, cv, f, x0, y, u, hero_max),
    }

    // Les ordinateurs.
    let footer = 56.0 * u + if tv { 4.0 } else { 0.0 };
    let (cw, ch) = if tv { (320.0, 132.0) } else { (224.0, 96.0) };
    let cy = h - footer - 28.0 * u - ch;
    eyebrow(cv, x0, cy - 14.0 * u, 12.0 * u, FAINT, tr("Vos ordinateurs", "Your computers"));
    cards(app, cv, f, x0, cy, cw, ch, 14.0 * u, w - 2.0 * x0, u, true);

    // La légende des boutons.
    cv.rect(0.0, h - footer, w, footer, Rgba(5, 7, 10, 178));
    cv.rect(0.0, h - footer, w, 1.0, LINE);
    let gy = h - footer / 2.0;
    let g = 26.0 * u;
    let mut x = x0;
    if let Some(hst) = host {
        x += legend(cv, x, gy, g, &["A"], main_label(app, hst)) + 28.0 * u;
        x += legend(cv, x, gy, g, &["Y"], tr("Réglages", "Settings")) + 28.0 * u;
    } else if let Some(b) = app.selected_borrowed() {
        x += legend(cv, x, gy, g, &["A"], &borrow_label(app, b)) + 28.0 * u;
    } else if let Some(c) = app.selected_console() {
        x += legend(cv, x, gy, g, &["A"], super::ps::legend_label(app, c)) + 28.0 * u;
        x += legend(cv, x, gy, g, &["Y"], tr("Réglages", "Settings")) + 28.0 * u;
    }
    x += legend(cv, x, gy, g, &["X"], tr("Ajouter un ordinateur ou une console", "Add a computer or a console")) + 28.0 * u;
    x += legend(cv, x, gy, g, &["⧉"], tr("Rejoindre avec un code", "Join with a code")) + 28.0 * u;
    let label = if app.is_os() { tr("Réglages de l'appareil", "Device settings") } else { tr("Réglages de l'app", "App settings") };
    let lw = legend_width(cv, g, &["☰"], label);
    // « Profil » (L1 R1) seulement s'il tient avant ☰ (et ⏻ sur l'OS) : un écran étroit (4:3) le laisse de côté
    // plutôt que de le passer sous « Réglages de l'app ».
    let os_w = if app.is_os() { 28.0 * u + legend_width(cv, g, &["⏻"], tr("Veille", "Standby")) } else { 0.0 };
    if host.is_some() && x + legend_width(cv, g, &["L1", "R1"], tr("Profil", "Profile")) + 28.0 * u <= w - x0 - lw - os_w {
        legend(cv, x, gy, g, &["L1", "R1"], tr("Profil", "Profile"));
    }
    let mut rx = w - x0 - lw;
    if app.is_os() {
        // ⏻ Veille, à gauche de ☰ (le bouton Guide ou PS de la manette aussi).
        let sl = tr("Veille", "Standby");
        let sw = legend_width(cv, g, &["⏻"], sl);
        let sx = rx - 28.0 * u - sw;
        let sr = Rect::new(sx - 8.0, gy - g * 0.7, sw + 16.0, g * 1.4);
        let (sf, sh) = f.state(Target::Setting(crate::app::Setting::OsStandby), sr);
        if sf || sh {
            cv.rrect(sr.x, sr.y, sr.w, sr.h, 8.0, Rgba(227, 237, 240, 18));
        }
        if sf {
            widgets::ring(cv, sr, 8.0);
        }
        legend(cv, sx, gy, g, &["⏻"], sl);
        rx = w - x0 - lw;
    }
    let r = Rect::new(rx - 8.0, gy - g * 0.7, lw + 16.0, g * 1.4);
    let (focused, hover) = f.state(Target::AppSettings, r);
    if focused || hover {
        cv.rrect(r.x, r.y, r.w, r.h, 8.0, Rgba(227, 237, 240, 18));
    }
    if focused {
        widgets::ring(cv, r, 8.0);
    }
    legend(cv, rx, gy, g, &["☰"], label);
    // La mise à jour de l'app (sur l'OS, la pastille de l'en-tête le dit déjà).
    if let crate::app::UpdateState::Available { version, .. } = &app.update
        && !app.is_os()
    {
        // À droite de « Vos ordinateurs » : la légende n'a plus de place pour elle.
        let s = format!("{} {version} {}", tr("Version", "Version"), tr("disponible", "available"));
        cv.text(w - x0, cy - 14.0 * u, Text::new(Font::Mono, 12.0 * u, SPECTRE).align(Align::Right), &s.to_uppercase());
    }
}

/// Réseau, batterie et heure, alignés à droite en `right`.
/// Les pastilles de l'en-tête sur KyberNow Link OS (maquette) : texte en
/// Martian Mono 16 dans un contour arrondi de 40 pt, alignées à droite de `right`.
pub(super) fn pills(cv: &mut Canvas, right: f32, cy: f32, items: &[(String, Rgba)]) {
    let mono = Text::new(Font::Mono, 16.0, MUTED);
    let widths: Vec<f32> = items.iter().map(|(s, _)| cv.text_width(mono, s) + 32.0).collect();
    let total: f32 = widths.iter().sum::<f32>() + 16.0 * items.len().saturating_sub(1) as f32;
    let mut x = right - total;
    for ((s, c), w) in items.iter().zip(widths) {
        cv.rrect(x, cy - 20.0, w, 40.0, 20.0, Rgba(9, 13, 18, 191));
        cv.rrect_stroke(x, cy - 20.0, w, 40.0, 20.0, 1.0, if *c == WARN { WARN.alpha(0.4) } else { LINE_2 });
        cv.text(x + 16.0, cy + 6.0, mono.color(*c), s);
        x += w + 16.0;
    }
}

/// Rend le bord gauche de ce qui est écrit.
fn status_line(app: &App, cv: &mut Canvas, right: f32, y: f32, u: f32) -> f32 {
    if app.is_os() && app.layout == Layout::Tv {
        let mut items: Vec<(String, Rgba)> = Vec::new();
        if let crate::app::UpdateState::Available { version, .. } = &app.update {
            items.push((format!("{version} {} · {}", tr("prête", "ready"), tr("redémarrer", "restart")), WARN));
        }
        match app.net.kind {
            NetKind::Wifi => items.push((match &app.net.band { Some(b) => format!("Wi-Fi · {b}"), None => "Wi-Fi".into() }, MUTED)),
            NetKind::Ethernet => items.push((match app.net.link_mbps { Some(m) => format!("Ethernet {}", gbit(m)), None => "Ethernet".into() }, MUTED)),
            NetKind::Unknown => {}
        }
        items.push((clock(), MUTED));
        pills(cv, right, y - 6.0 * u, &items);
        let mono = Text::new(Font::Mono, 16.0, MUTED);
        let total: f32 = items.iter().map(|(s, _)| cv.text_width(mono, s) + 32.0).sum::<f32>() + 16.0 * items.len().saturating_sub(1) as f32;
        return right - total;
    }
    let mono = Text::new(Font::Mono, 13.0 * u, MUTED);
    let mut parts: Vec<(Option<Icon>, String)> = Vec::new();
    match app.net.kind {
        NetKind::Wifi => parts.push((Some(Icon::Wifi), match &app.net.band { Some(b) => format!("Wi-Fi · {b}"), None => "Wi-Fi".into() })),
        NetKind::Ethernet => parts.push((Some(Icon::Ethernet), match app.net.link_mbps { Some(m) if m >= 1000 => format!("Ethernet {}", gbit(m)), Some(m) => format!("Ethernet {m} Mbit/s"), None => "Ethernet".into() })),
        NetKind::Unknown => {}
    }
    if let Some((pct, _)) = app.machine.battery {
        parts.push((Some(Icon::Battery), format!("{pct} %")));
    }
    parts.push((None, clock()));
    let gap = 16.0 * u;
    let isz = 16.0 * u;
    let mut total = 0.0;
    let mut widths = Vec::new();
    for (i, s) in &parts {
        let w = cv.text_width(mono, s) + if i.is_some() { isz + 6.0 * u } else { 0.0 };
        widths.push(w);
        total += w + gap;
    }
    let left = right - total + gap;
    let mut x = left;
    for ((i, s), w) in parts.iter().zip(widths) {
        let mut tx = x;
        if let Some(icon) = i {
            cv.icon(icon, tx, y - isz + 3.0 * u, isz, 1.8, MUTED);
            tx += isz + 6.0 * u;
        }
        cv.text(tx, y, mono, s);
        x += w + gap;
    }
    left
}

pub fn gbit(m: u32) -> String {
    if m % 1000 == 0 { format!("{} Gbit/s", m / 1000) } else { format!("{} Gbit/s", decimal(m as f64 / 1000.0, 1)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{HostError, HostLive};

    /// TRANS-39 : l'erreur de la dernière sonde, sous le nom, à la place de l'état (docs/link-ui.md, « Accueil »).
    #[test]
    fn erreur_sous_le_nom() {
        crate::i18n::force_english(false);
        let mut app = crate::preview::demo(false, crate::app::Layout::Desktop);
        let h = app.store.hosts[0].clone();
        app.live.insert(h.id.clone(), HostLive { online: Online::Offline, error: Some(HostError::PasswordRefused), ..Default::default() });
        assert_eq!(status(&app, &h).0, "Mot de passe refusé : mettez-le à jour dans les réglages.");
        app.live.get_mut(&h.id).unwrap().error = Some(HostError::Reinstalled);
        assert_eq!(status(&app, &h).0, "La Station a été réinstallée : vérifiez son empreinte dans les réglages.");
        app.live.get_mut(&h.id).unwrap().error = None;
        assert_eq!(status(&app, &h).0, "Hors ligne");
    }
}
