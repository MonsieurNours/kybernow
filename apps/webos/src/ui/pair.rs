//! Ajouter un ordinateur : le code à six chiffres présenté aux Stations du
//! réseau (accepté dans Admin › Appareils Link), ou l'adresse d'Admin tapée
//! au pavé, avec son empreinte à comparer.

use super::canvas::{Align, Canvas, Font, Rgba, Text, H, W};
use super::icons::Icon;
use super::theme::*;
use super::widgets::{self, Key};
use super::Frame;
use crate::app::{AddStep, App, Rect, Target};
use crate::i18n::tr;

pub fn draw(app: &App, cv: &mut Canvas, f: &mut Frame) {
    cv.clear(INK);
    cv.line(1300.0, 1080.0, 1920.0, 460.0, 3.0, SPECTRE.alpha(0.08));
    // Les consoles PlayStation sont là aussi (docs/link-ui.md, « Consoles PlayStation »).
    widgets::label(cv, 96.0, 104.0, tr("Ajouter un ordinateur ou une console", "Add a computer or a console"));
    match &app.add.step {
        // Dessinés par les écrans de la 0.90 (`crystal_steps`).
        AddStep::List | AddStep::Added(_) | AddStep::AwayVerify { .. } | AddStep::Access { .. } => {}
        AddStep::Code => code(app, cv, f),
        AddStep::Address => address(app, cv, f),
        AddStep::InviteVerify { fingerprint } => verify(cv, f, &app.invitation.computer, 0, fingerprint),
        AddStep::Verify { address, port, fingerprint } | AddStep::FriendVerify { address, port, fingerprint } => verify(cv, f, address, *port, fingerprint),
        AddStep::Friend => friend(app, cv, f),
        AddStep::Invitation => invitation(app, cv, f),
    }
    let y = H - 48.0;
    let mut x = 96.0;
    x += widgets::hint(cv, x, y, Key::Ok, tr("Choisir", "Select")) + 40.0;
    widgets::hint(cv, x, y, Key::Back, tr("Retour", "Back"));
}

fn title(cv: &mut Canvas, s: &str) {
    cv.text(90.0, 196.0, Text::new(Font::Title, 64.0, FROST).tracking(-1.5), s);
}

fn message(app: &App, cv: &mut Canvas, x: f32, y: f32, w: f32) {
    if let Some(m) = &app.add.message {
        cv.rrect(x, y, w, 64.0, 14.0, SPECTRE.alpha(0.08));
        cv.rrect_stroke(x, y, w, 64.0, 14.0, 1.0, SPECTRE.alpha(0.3));
        cv.icon(&Icon::Info, x + 20.0, y + 18.0, 28.0, 1.6, SPECTRE);
        cv.text_fit(x + 64.0, y + 41.0, Text::new(Font::Regular, 21.0, FROST), m, w - 84.0);
    }
}

fn code(app: &App, cv: &mut Canvas, f: &mut Frame) {
    title(cv, tr("Avec un code", "With a code"));
    // Le code, en grand.
    let (x, y, w, h) = (96.0, 260.0, 860.0, 300.0);
    cv.neon(x, y, w, h, 26.0, 0.55);
    cv.rrect(x, y, w, h, 26.0, PANEL_SOLID);
    widgets::label(cv, x + 44.0, y + 64.0, tr("Code de ce téléviseur", "This TV's code"));
    let code = &app.add.code;
    let spaced = if code.len() == 6 { format!("{} {}", &code[..3], &code[3..]) } else { code.clone() };
    cv.text(x + w / 2.0, y + 210.0, Text::new(Font::MonoMedium, 120.0, FROST).tracking(10.0).align(Align::Center), &spaced);
    cv.paragraph(
        96.0,
        y + h + 64.0,
        Text::new(Font::Regular, 24.0, FROST_2),
        tr(
            "Sur l'ordinateur, ouvrez KyberNow Admin › Appareils Link (ou l'icône près de l'horloge) et acceptez ce code. Le téléviseur reçoit un compte à lui, que vous pourrez retirer dans Admin.",
            "On the computer, open KyberNow Admin › Link devices (or the icon by the clock) and accept this code. The TV gets an account of its own, which you can remove in Admin.",
        ),
        860.0,
        36.0,
    );
    message(app, cv, 96.0, y + h + 190.0, 860.0);

    // À droite : les Stations trouvées et l'ajout par adresse.
    let rx = 1060.0;
    let rw = W - 96.0 - rx;
    widgets::label(cv, rx, 300.0, tr("Stations sur le réseau", "Stations on the network"));
    let mut yy = 330.0;
    let found = app.new_found();
    if found.is_empty() {
        cv.rrect_dashed(rx, yy, rw, 120.0, 18.0, 1.5, BORDER);
        cv.paragraph(
            rx + 28.0,
            yy + 50.0,
            Text::new(Font::Regular, 21.0, FROST_2),
            tr("Aucune pour l'instant. L'ordinateur est-il allumé, sur le même réseau ?", "None yet. Is the computer on, on the same network?"),
            rw - 56.0,
            30.0,
        );
        yy += 140.0;
    }
    for (i, fd) in found.iter().enumerate().take(4) {
        let r = Rect::new(rx, yy, rw, 104.0);
        let focused = f.hit(Target::AddFound(i), r);
        if focused {
            cv.neon(r.x, r.y, r.w, r.h, 18.0, 0.9);
            cv.rrect(r.x, r.y, r.w, r.h, 18.0, Rgba(30, 28, 56, 255));
            cv.rrect_stroke(r.x, r.y, r.w, r.h, 18.0, 2.0, SPECTRE);
        } else {
            cv.rrect(r.x, r.y, r.w, r.h, 18.0, PANEL);
            cv.rrect_stroke(r.x, r.y, r.w, r.h, 18.0, 1.0, BORDER);
        }
        cv.icon(&Icon::Monitor, r.x + 26.0, r.y + 32.0, 40.0, 1.6, FROST);
        cv.text_fit(r.x + 88.0, r.y + 46.0, Text::new(Font::Semibold, 26.0, FROST), &fd.name, rw - 300.0);
        cv.text(r.x + 88.0, r.y + 78.0, Text::new(Font::Mono, 15.0, FROST_2), &format!("{}:{}", fd.address, fd.port));
        let asked = app.add.asked.iter().any(|(_, a)| a == &fd.address);
        let state = if asked { tr("en attente d'Admin", "waiting for Admin") } else { tr("présenter le code", "show the code") };
        cv.text(r.x + rw - 26.0, r.y + 60.0, Text::new(Font::Mono, 15.0, if asked { SPECTRE } else { FROST_3 }).align(Align::Right), state);
        yy += 120.0;
    }
    yy += 20.0;
    widgets::label(cv, rx, yy + 20.0, tr("Ou bien", "Or"));
    let bw = widgets::secondary(cv, f, Target::AddByAddress, rx, yy + 44.0, tr("Par adresse et port", "With address and port"), 24.0);
    // Prêt de l'ordinateur : l'ordinateur d'un ami, avec le compte qu'il a créé pour vous (Admin, page « Prêt »).
    widgets::secondary(cv, f, Target::AddFriend, rx + bw + 20.0, yy + 44.0, tr("Avec un compte d'ami", "With a friend account"), 24.0);
    // Les consoles PlayStation : comptes, consoles du réseau, recevoir d'un autre appareil.
    widgets::secondary(cv, f, Target::Ps(crate::ps::PsTarget::OpenTab), rx, yy + 130.0, "PlayStation", 24.0);
}

/// « Ajouter un ordinateur » › « Avec un compte d'ami » (prêt de l'ordinateur, docs/link-ui.md) : la Station du réseau,
/// « Identifiant », « Mot de passe » (masqué), « Retenir le mot de passe », « Ajouter » ; le pavé des lettres à droite.
/// Un mot de passe redemandé pour « Emprunter » : l'ordinateur est choisi, l'identifiant donné, « Entrez votre mot de
/// passe pour emprunter. », le bouton dit « Emprunter ». Un lien d'invitation : sa Station (son adresse, pas de choix),
/// l'identifiant rempli, le titre « {hôte} vous prête son ordinateur. ».
fn friend(app: &App, cv: &mut Canvas, f: &mut Frame) {
    use crate::app::FriendField;
    let fr = &app.friend;
    let editing = fr.editing.as_ref().and_then(|id| app.store.borrowed(id));
    let title_text = match (editing, &fr.invite) {
        (Some(b), _) => b.title(),
        (None, Some(inv)) => inv.title(),
        (None, None) => tr("Avec un compte d'ami", "With a friend account").to_string(),
    };
    // Le titre a toute la largeur (« {hôte} vous prête son ordinateur. ») : le pavé des lettres commence dessous.
    cv.text_fit(90.0, 196.0, Text::new(Font::Title, 64.0, FROST).tracking(-1.5), &title_text, W - 180.0);
    let (x, w) = (96.0, 860.0);
    let mut y = 250.0;
    if editing.is_some() {
        // Le mot de passe n'est pas retenu : il est redemandé à « Emprunter ».
        cv.text_fit(x, y + 30.0, Text::new(Font::Regular, 24.0, FROST_2), tr("Entrez votre mot de passe pour emprunter.", "Enter your password to borrow."), w);
        y += 56.0;
    } else if let Some(inv) = &fr.invite {
        // Le lien d'invitation donne la Station : son adresse, rien à choisir.
        cv.text_fit(x, y + 30.0, Text::new(Font::Mono, 22.0, FROST_3), &format!("{}:{}", inv.address, inv.port), w);
        y += 56.0;
    }
    if editing.is_none() && fr.invite.is_none() {
        if app.found.is_empty() {
            cv.text_fit(x, y + 40.0, Text::new(Font::Regular, 22.0, FROST_2), tr("Aucune Station sur ce réseau pour l'instant.", "No Station on this network yet."), w);
            y += 70.0;
        } else {
            let mut cx = x;
            for (i, s) in app.found.iter().enumerate().take(3) {
                cx += widgets::chip(cv, f, Target::FriendStation(i), cx, y, &s.name, fr.station == i) + 10.0;
            }
            y += 80.0;
        }
    }
    let field = |cv: &mut Canvas, f: &mut Frame, t: Target, label: &str, value: &str, active: bool, y: f32| {
        widgets::label(cv, x, y + 20.0, label);
        let r = Rect::new(x, y + 34.0, w, 76.0);
        let focused = f.hit(t, r);
        cv.rrect(r.x, r.y, r.w, r.h, 16.0, PANEL);
        cv.rrect_stroke(r.x, r.y, r.w, r.h, 16.0, if active || focused { 2.0 } else { 1.0 }, if active || focused { SPECTRE } else { BORDER });
        cv.text_fit(r.x + 26.0, r.y + 50.0, Text::new(Font::Regular, 30.0, FROST), value, r.w - 52.0);
        34.0 + 76.0 + 20.0
    };
    if editing.is_none() {
        y += field(cv, f, Target::FriendLogin, tr("Identifiant", "Username"), &fr.login, fr.field == FriendField::Login, y);
    } else {
        widgets::label(cv, x, y + 20.0, tr("Identifiant", "Username"));
        cv.text_fit(x, y + 66.0, Text::new(Font::Regular, 30.0, FROST_2), &fr.login, w);
        y += 90.0;
    }
    let dots: String = "•".repeat(fr.password.chars().count());
    y += field(cv, f, Target::FriendPassword, tr("Mot de passe", "Password"), &dots, fr.field == FriendField::Password, y);
    // « Retenir le mot de passe » : un interrupteur.
    let r = Rect::new(x, y, w, 60.0);
    let focused = f.hit(Target::FriendRemember, r);
    if focused {
        cv.neon(r.x, r.y, r.w, r.h, 14.0, 0.6);
    }
    widgets::toggle(cv, x + 12.0, y + 14.0, fr.remember);
    cv.text(x + 110.0, y + 40.0, Text::new(Font::Regular, 25.0, FROST), tr("Retenir le mot de passe", "Remember password"));
    y += 90.0;
    let label = if editing.is_some() { tr("Emprunter", "Borrow") } else { tr("Ajouter", "Add") };
    let bw = widgets::primary_state(cv, f, Target::FriendGo, x, y, label, !fr.busy);
    if fr.busy {
        // La Station vérifie le compte.
        cv.circle(x + bw + 50.0, y + 40.0, 14.0, HALO.alpha(0.35));
        cv.circle(x + bw + 50.0, y + 40.0, 6.0, SPECTRE);
    } else if let Some(m) = &fr.message {
        cv.paragraph(x + bw + 36.0, y + 32.0, Text::new(Font::Regular, 23.0, DANGER), m, (w - bw - 36.0).max(300.0), 32.0);
    }
    super::join::letter_pad(fr.shift, cv, f);
}

/// Invitations (docs/invitations.md, docs/link-ui.md « Invitations ») : « Rejoindre avec un code » est tombé sur un
/// code d'invitation. « Ajouter {ordinateur} », le texte, le champ « Mot de passe » (masqué, exemple grisé
/// `xxxx-xxxx-xxxx`) avec « Afficher » / « Masquer » à sa droite, « Ajouter l'ordinateur » (inactif tant que le champ
/// est vide) et « Annuler » ; le pavé des lettres à droite (chiffres, lettres, tiret : de quoi taper le mot de passe à
/// la télécommande). Pendant l'appel, « Ajout de {ordinateur}… » ; un refus, sous le champ.
fn invitation(app: &App, cv: &mut Canvas, f: &mut Frame) {
    let inv = &app.invitation;
    cv.text_fit(90.0, 196.0, Text::new(Font::Title, 64.0, FROST).tracking(-1.5), &inv.title(), W - 180.0);
    let (x, w) = (96.0, 860.0);
    let mut y = 250.0;
    y += cv.paragraph(
        x,
        y + 30.0,
        Text::new(Font::Regular, 24.0, FROST_2),
        tr("Cette invitation ajoute l'ordinateur à vos appareils. Entrez le mot de passe donné avec le code.", "This invitation adds the computer to your devices. Enter the password given with the code."),
        w,
        36.0,
    ) + 40.0;
    // Le champ « Mot de passe », et « Afficher » / « Masquer » à sa droite.
    widgets::label(cv, x, y + 20.0, tr("Mot de passe", "Password"));
    let reveal = if inv.reveal { tr("Masquer", "Hide") } else { tr("Afficher", "Show") };
    let label_w = |cv: &mut Canvas, s: &str| cv.text_width(Text::new(Font::Semibold, 22.0, FROST), s) + 44.0;
    // La place du plus long des deux : le champ ne bouge pas quand le libellé change.
    let rw = label_w(cv, tr("Afficher", "Show")).max(label_w(cv, tr("Masquer", "Hide")));
    let r = Rect::new(x, y + 34.0, w - rw - 16.0, 76.0);
    let focused = f.hit(Target::InvitationPassword, r);
    cv.rrect(r.x, r.y, r.w, r.h, 16.0, PANEL);
    cv.rrect_stroke(r.x, r.y, r.w, r.h, 16.0, 2.0, if focused { CORE } else { SPECTRE });
    if inv.password.is_empty() {
        cv.text(r.x + 26.0, r.y + 50.0, Text::new(Font::Mono, 30.0, FROST_4), "xxxx-xxxx-xxxx");
    } else if inv.reveal {
        cv.text_fit(r.x + 26.0, r.y + 50.0, Text::new(Font::Mono, 30.0, FROST), &inv.password, r.w - 52.0);
    } else {
        let dots: String = "•".repeat(inv.password.chars().count());
        cv.text_fit(r.x + 26.0, r.y + 50.0, Text::new(Font::Regular, 30.0, FROST), &dots, r.w - 52.0);
    }
    let gw = label_w(cv, reveal);
    widgets::secondary(cv, f, Target::InvitationReveal, x + w - gw, y + 34.0 + (76.0 - 52.8) / 2.0, reveal, 22.0);
    y += 34.0 + 76.0 + 16.0;
    // Le refus, sous le champ.
    if let (Some(m), false) = (&inv.message, inv.busy) {
        y += cv.paragraph(x, y + 30.0, Text::new(Font::Regular, 23.0, DANGER), m, w, 32.0) + 12.0;
    }
    y += 24.0;
    // « Ajouter l'ordinateur », « Annuler » ; pendant l'appel, « Ajout de {ordinateur}… ».
    let bw = widgets::primary_state(cv, f, Target::InvitationGo, x, y, tr("Ajouter l'ordinateur", "Add the computer"), inv.ready());
    widgets::secondary(cv, f, Target::InvitationCancel, x + bw + 20.0, y + (84.0 - 57.6) / 2.0, tr("Annuler", "Cancel"), 24.0);
    if inv.busy {
        let (cx, cy) = (x + 20.0, y + 84.0 + 56.0);
        cv.circle(cx, cy, 14.0, HALO.alpha(0.35));
        cv.circle(cx, cy, 6.0, SPECTRE);
        cv.text(cx + 30.0, cy + 9.0, Text::new(Font::Regular, 25.0, FROST), &inv.adding());
    }
    super::join::letter_pad(inv.shift, cv, f);
}

const KEYS: [char; 12] = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '.', '0', ':'];

fn address(app: &App, cv: &mut Canvas, f: &mut Frame) {
    title(cv, tr("Par adresse", "With an address"));
    cv.paragraph(
        96.0,
        262.0,
        Text::new(Font::Regular, 24.0, FROST_2),
        tr(
            "L'adresse et le port d'Admin sont dans KyberNow Admin › Appareils Link, sous le QR code. L'adresse seule d'une console PlayStation (par un VPN ou depuis un autre réseau) marche aussi. Un clavier branché à la télé aussi.",
            "Admin's address and port are in KyberNow Admin › Link devices, under the QR code. The address alone of a PlayStation console (over a VPN or from another network) works too. So does a keyboard plugged into the TV.",
        ),
        820.0,
        36.0,
    );
    // Le champ.
    let (x, y, w) = (96.0, 380.0, 820.0);
    cv.rrect(x, y, w, 110.0, 18.0, PANEL_SOLID);
    cv.rrect_stroke(x, y, w, 110.0, 18.0, 2.0, SPECTRE);
    let shown = if app.add.address.is_empty() { crate::app::ADDRESS_EXAMPLE } else { app.add.address.as_str() };
    let color = if app.add.address.is_empty() { FROST_4 } else { FROST };
    let tw = cv.text(x + 36.0, y + 72.0, Text::new(Font::MonoMedium, 44.0, color), shown);
    if !app.add.address.is_empty() {
        cv.rect(x + 40.0 + tw, y + 28.0, 4.0, 56.0, SPECTRE);
    }
    message(app, cv, 96.0, 530.0, 820.0);

    // Le pavé.
    let (kx, ky, kw, kh, gap) = (1060.0, 260.0, 170.0, 120.0, 18.0);
    for (i, c) in KEYS.iter().enumerate() {
        let (col, rowi) = (i % 3, i / 3);
        let r = Rect::new(kx + col as f32 * (kw + gap), ky + rowi as f32 * (kh + gap), kw, kh);
        key(cv, f, Target::Key(*c), r, &c.to_string(), false);
    }
    let r = Rect::new(kx + 3.0 * (kw + gap), ky, kw, kh * 2.0 + gap);
    key(cv, f, Target::KeyErase, r, "⌫", false);
    let r = Rect::new(kx + 3.0 * (kw + gap), ky + 2.0 * (kh + gap), kw, kh * 2.0 + gap);
    key(cv, f, Target::KeyOk, r, "OK", true);
}

pub(super) fn key(cv: &mut Canvas, f: &mut Frame, t: Target, r: Rect, s: &str, primary: bool) {
    let focused = f.hit(t, r);
    let (bg, fg) = if focused {
        cv.neon(r.x, r.y, r.w, r.h, 18.0, 0.9);
        (CORE, INK)
    } else if primary {
        (FLAT, CORE)
    } else {
        (Rgba(14, 19, 28, 230), FROST)
    };
    cv.rrect(r.x, r.y, r.w, r.h, 18.0, bg);
    if !focused && !primary {
        cv.rrect_stroke(r.x, r.y, r.w, r.h, 18.0, 1.0, BORDER);
    }
    if s == "⌫" {
        cv.icon(&Icon::Back, r.x + r.w / 2.0 - 20.0, r.y + r.h / 2.0 - 20.0, 40.0, 2.0, fg);
    } else {
        cv.text(r.x + r.w / 2.0, r.y + r.h / 2.0 + 16.0, Text::new(Font::MonoMedium, 44.0, fg).align(Align::Center), s);
    }
}

fn verify(cv: &mut Canvas, f: &mut Frame, address: &str, port: u16, fingerprint: &str) {
    title(cv, tr("Vérifier l'ordinateur", "Check the computer"));
    cv.paragraph(
        96.0,
        262.0,
        Text::new(Font::Regular, 24.0, FROST_2),
        tr(
            "Comparez cette empreinte avec celle de KyberNow Admin › Appareils Link. Si elles sont identiques, c'est bien votre ordinateur.",
            "Compare this fingerprint with the one in KyberNow Admin › Link devices. If they match, it really is your computer.",
        ),
        1200.0,
        36.0,
    );
    let (x, y, w, h) = (96.0, 380.0, 1200.0, 220.0);
    cv.rrect(x, y, w, h, 24.0, PANEL_SOLID);
    cv.rrect_stroke(x, y, w, h, 24.0, 1.0, BORDER);
    widgets::label(cv, x + 40.0, y + 58.0, &format!("{address}:{port}"));
    let shown = super::settings::fingerprint_groups(fingerprint);
    cv.text(x + 40.0, y + 160.0, Text::new(Font::MonoMedium, 64.0, FROST).tracking(4.0), &shown);
    let by = y + h + 60.0;
    let bw = widgets::primary(cv, f, Target::VerifyOk, 96.0, by, tr("C'est la même", "It matches"));
    widgets::secondary(cv, f, Target::VerifyNo, 96.0 + bw + 28.0, by + 10.0, tr("Annuler", "Cancel"), 26.0);
}
