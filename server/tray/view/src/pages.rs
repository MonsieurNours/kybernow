//! Le panneau : son accueil et ses pages, textes compris. La page
//! (`server/tray/panel`) ne fait que poser ce qui vient d'ici.
//!
//! - `home` : `head`, puis `blocks` (ce qui se passe, avec ses boutons), puis
//!   `groups` de lignes ;
//! - `share`, `lend`, `web`, `station` : les pages ;
//! - `asks` : les confirmations (`q.end`, `q.stop`…), chacune une page de plus.

use serde_json::{Value, json};

use crate::text::trn;
use crate::{Alert, Facts, Look, Os, qr, when};

/// Une demande sans autre précision ([`crate::command`]).
pub(crate) fn command(name: &str) -> Value {
    json!({ "cmd": name })
}

/// Une page du panneau.
pub(crate) fn open(page: &str) -> Value {
    json!({ "page": page })
}

fn button(kind: &str, text: String, cmd: Value) -> Value {
    json!({ "kind": kind, "text": text, "cmd": cmd })
}

/// « 482 913 ».
pub(crate) fn spaced(code: &str) -> String {
    match code.len() {
        6 if code.is_ascii() => format!("{} {}", &code[..3], &code[3..]),
        _ => code.to_owned(),
    }
}

// ---------------------------------------------------------------------------
// Phrases partagées avec le menu et les avis

pub(crate) fn last_session(f: &Facts) -> String {
    let last = &f.state["activity"]["last"];
    match (last["name"].as_str(), last["ended_at"].as_i64()) {
        (Some(name), Some(at)) => f.s("status.lastSession", &[("appareil", name), ("quand", &f.ago(at))]),
        _ => f.s("station.nobodyYet", &[]),
    }
}

pub(crate) fn lent_to(f: &Facts) -> String {
    match f.lend().and_then(|l| l["borrower"]["until"].as_i64()) {
        Some(until) => f.s("status.lentToUntil", &[("personne", f.borrower()), ("heure", &f.hour_of(until))]),
        None => f.s("station.lentTo", &[("personne", f.borrower())]),
    }
}

/// « Encore 1 h 12 · avec son compte Steam ».
fn lent_text(f: &Facts) -> String {
    let borrower = &f.lend().unwrap_or(&Value::Null)["borrower"];
    let theirs = borrower["steam"] != "host";
    match borrower["until"].as_i64() {
        Some(until) => {
            let left = when::duration(f.lang, until - f.now);
            f.s(if theirs { "status.leftWithTheirSteamAccount" } else { "station.leftWithYourSteamAccount" }, &[("duree", &left)])
        }
        None => f.s(if theirs { "station.withTheirSteamAccount" } else { "station.withYourSteamAccount" }, &[]),
    }
}

fn away(who: &Value) -> bool {
    who["via"] == "relay"
}

/// « Jusqu'à 18 h, avec son compte Steam · hors de chez vous ».
pub(crate) fn borrow_text(f: &Facts, request: &Value, place: bool) -> String {
    let theirs = request["steam"] != "host";
    // Un créneau a sa fin ; un code, une durée qui part de l'accord.
    let until = request["until"].as_i64().or_else(|| Some(f.now + request["duration"].as_i64()?));
    let mut text = match until {
        Some(until) if theirs => f.s("notification.untilWithTheirSteamAccount", &[("heure", &f.hour_of(until))]),
        Some(until) => f.s("station.untilWithYourSteamAccount", &[("heure", &f.hour_of(until))]),
        None => f.s(if theirs { "station.withTheirSteamAccountStop" } else { "station.withYourSteamAccountStop" }, &[]),
    };
    if place && away(request) {
        text = format!("{} · {}", text.trim_end_matches('.'), f.s("station.away", &[]));
    }
    text
}

/// « Partage de l'écran 1 · hors de chez vous ».
pub(crate) fn join_text(f: &Facts, guest: &Value) -> String {
    let screen = f.share().map(|s| s["display"]["index"].to_string()).unwrap_or_default();
    if away(guest) {
        f.s("notification.sharingDisplayAwayFromHome", &[("ecran", &screen)])
    } else {
        f.s("share.sharingDisplay", &[("n", &screen)])
    }
}

/// Le nom du dossier des vidéos, s'il n'est pas « Vidéos › KyberNow ».
pub(crate) fn other_folder(f: &Facts) -> Option<String> {
    let recording = &f.state["recording"];
    if recording["default_folder"] != false {
        return None;
    }
    let path = recording["folder"].as_str()?;
    path.rsplit(['/', '\\']).find(|p| !p.is_empty()).map(str::to_owned)
}

pub(crate) fn permissions(f: &Facts, granted: usize) -> String {
    if granted == 3 { f.s("stationPage.n3Of3", &[]) } else { f.s("station.permissionsOf3", &[("n", &granted.to_string())]) }
}

pub(crate) fn alert_title(f: &Facts, alert: Alert) -> String {
    match alert {
        Alert::RemoteAdmin => {
            let names: Vec<String> = f.state["remote_admin_sessions"].as_array().into_iter().flatten().filter_map(|n| n.as_str().map(str::to_owned)).collect();
            f.s("stationNotice.adminIsOpenRemotelyBy", &[("personne", &list(f, &names))])
        }
        Alert::RestartPending => f.s("stationNotice.restartPending", &[]),
        Alert::Permissions => f.s("stationNotice.aPermissionIsMissing", &[]),
        Alert::Relay => f.s("stationNotice.theRelayIsntAnswering", &[]),
        Alert::Silent if f.raw["locked"] == true => f.s("station.otherAccount", &[]),
        Alert::Silent => f.s("station.adminSilent", &[]),
    }
}

/// « Léa », « Léa et Max », « Léa, Max et Zoé ».
fn list(f: &Facts, names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => f.s("station.list", &[("rest", &rest.join(", ")), ("last", last)]),
    }
}

/// Ce que manque le Mac, par ordre d'importance.
fn missing_permission(f: &Facts) -> &'static str {
    let p = &f.raw["permissions"];
    if p["screen"] != true {
        "stationNotice.withoutScreenRecordingYourDevices"
    } else if p["accessibility"] != true {
        "station.withoutAccessibility"
    } else {
        "station.withoutMicrophone"
    }
}

/// Pourquoi la Station attend pour redémarrer.
fn pending_text(f: &Facts) -> String {
    let all: Vec<&Value> = f.state["pending_access"].as_array().into_iter().flatten().collect();
    let names = |grant: bool| {
        let names: Vec<String> = all.iter().filter(|p| (p["grant"] == true) == grant).filter_map(|p| p["device"].as_str().map(str::to_owned)).collect();
        list(f, &names)
    };
    match (names(true).as_str(), names(false).as_str()) {
        ("", "") => f.s("stationNotice.toApplyTheAccountsThe", &[]),
        (granted, "") => f.s("station.pendingGrant", &[("names", granted)]),
        ("", revoked) => f.s("station.pendingRevoke", &[("names", revoked)]),
        (granted, revoked) => f.s("station.pendingBoth", &[("granted", granted), ("revoked", revoked)]),
    }
}

// ---------------------------------------------------------------------------
// Accueil

/// L'en-tête : `title`, `text`, `dot` (`on`, `half`, `alert`, `off`), et
/// `countdown` (instant de fin) quand le titre est un décompte.
pub(crate) fn head(f: &Facts) -> Value {
    let ready = || f.s("status.isReady", &[("n", &f.computer())]);
    let made = |dot: &str, title: String, text: String| json!({ "dot": dot, "title": title, "text": text });
    if f.moving() {
        let key = f.busy().unwrap_or(if f.raw["kyber"] == "stopping" { "stopping" } else { "starting" });
        return made("off", f.s(&format!("station.busy.{key}"), &[]), f.s("status.aFewSeconds", &[]));
    }
    match f.look() {
        Look::Stopped if f.raw["kyber"] == "missing" => made("off", f.s("station.missing", &[]), f.s("station.reinstall", &[])),
        Look::Stopped => made("off", f.s("status.theStationIsStopped", &[]), f.s("status.yourDevicesCantConnect", &[])),
        Look::Attention => {
            let title = match (f.requests(), f.alert()) {
                (0, Some(alert)) => alert_title(f, alert),
                (1, _) => f.s("status.aRequestIsWaitingFor", &[]),
                (2, _) => f.s("status.twoRequestsAreWaitingFor", &[]),
                (n, _) => f.s("station.requestsWaiting", &[("n", &n.to_string())]),
            };
            made("alert", title, if f.lent() { lent_to(f) } else if f.in_session() { f.who() } else { ready() })
        }
        Look::Recording => made("on", f.s("status.theSessionIsBeingRecorded", &[]), f.who()),
        Look::Lent => match f.taking_back() {
            Some(left) => {
                let mut head = made("half", f.s("status.takingBackIn", &[("t", &when::countdown(left))]), f.s("status.isSavingTheirGame", &[("personne", f.borrower())]));
                head["countdown"] = json!({ "left": left, "text": f.s("status.takingBackIn", &[]) });
                head
            }
            None => made("half", lent_to(f), lent_text(f)),
        },
        Look::Session => match f.live() {
            Some(live) => made("on", f.who(), session_text(f, live)),
            None if f.in_session() => made("on", f.who(), f.state["user"].as_str().map(|u| f.s("station.account", &[("user", u)])).unwrap_or_default()),
            // Un écran partagé depuis l'ordinateur : ses invités se lisent sur sa ligne.
            None => made("on", ready(), last_session(f)),
        },
        // Au lancement, le temps qu'Admin réponde.
        Look::Idle if !f.answered() => made("on", ready(), f.s("status.aFewSeconds", &[])),
        Look::Idle | Look::Update => made("on", ready(), last_session(f)),
    }
}

/// « Depuis 34 min · 2560 × 1440 à 120 Hz ».
fn session_text(f: &Facts, live: &Value) -> String {
    let since = when::duration(f.lang, f.now - live["started_at"].as_i64().unwrap_or(f.now));
    let mode = &live["mode"];
    match (mode["width"].as_u64(), mode["height"].as_u64(), mode["refresh"].as_f64()) {
        (Some(w), Some(h), Some(hz)) => f.s("status.forAtHz", &[("duree", &since), ("definition", &format!("{w} × {h}")), ("hz", &hz.round().to_string())]),
        _ => f.s("station.since", &[("duree", &since)]),
    }
}

/// « 2 invités », « 1 invité · 1 demande ».
fn guests(f: &Facts) -> String {
    let (guests, asks) = (f.guests().count(), f.joining().count());
    let mut parts = vec![];
    if guests > 0 {
        parts.push(trn(f.lang, "station.guests", guests));
    }
    if asks > 0 {
        parts.push(trn(f.lang, "station.requests", asks));
    }
    if parts.is_empty() { f.s("station.nobodyInShare", &[]) } else { parts.join(" · ") }
}

pub(crate) fn old_app(f: &Facts, o: &Value) -> String {
    f.s("station.oldApp", &[("n", o["name"].as_str().unwrap_or_default())])
}

fn requests(f: &Facts) -> Vec<Value> {
    let mut out = vec![];
    for r in f.pairing() {
        out.push(json!({
            "id": r["id"], "title": f.s("request.isAskingForAccess", &[("n", r["name"].as_str().unwrap_or_default())]),
            "text": f.s("request.compareThisCodeWithThe", &[]), "tiles": r["code"].as_str().map(spaced),
            "buttons": [
                button("primary", f.s("request.checkInAdmin", &[]), json!({ "cmd": "openAdmin", "page": "appareils" })),
                button("plain", f.s("request.decline", &[]), json!({ "cmd": "pairRefuse", "id": r["id"] })),
            ],
        }));
    }
    // Un seul bouton plein à la fois : celui de la première demande.
    let lead = |out: &Vec<Value>| if out.is_empty() { "primary" } else { "plain" };
    for r in f.borrowing() {
        let kind = lead(&out);
        out.push(json!({
            "id": r["id"], "title": f.s("request.wantsToBorrowTheComputer", &[("personne", r["name"].as_str().unwrap_or_default())]),
            "text": borrow_text(f, r, true),
            "buttons": [
                button(kind, f.s("request.accept", &[]), json!({ "cmd": "lendAnswer", "id": r["id"], "accept": true, "steam": r["steam"] })),
                button("plain", f.s("request.decline", &[]), json!({ "cmd": "lendAnswer", "id": r["id"], "accept": false })),
            ],
        }));
    }
    for g in f.joining() {
        let kind = lead(&out);
        out.push(json!({
            "id": g["id"], "title": f.s("notification.asksToJoin", &[("personne", g["name"].as_str().unwrap_or_default())]),
            "text": join_text(f, g),
            "buttons": [
                button(kind, f.s("request.accept", &[]), json!({ "cmd": "shareAnswer", "id": g["id"], "accept": true })),
                button("plain", f.s("request.decline", &[]), json!({ "cmd": "shareAnswer", "id": g["id"], "accept": false })),
            ],
        }));
    }
    out
}

fn alert_block(f: &Facts, alert: Alert) -> Value {
    let admin = |page: &str| button("plain", f.s("stationMenu.openAdmin", &[]), json!({ "cmd": "openAdmin", "page": page }));
    let (text, button) = match alert {
        Alert::RemoteAdmin => (f.s("stationNotice.throughKybernowShareNotExpected", &[]), admin("reseau")),
        Alert::RestartPending => (pending_text(f), button("plain", f.s("stationPage.restartTheStation", &[]), open("q.restart"))),
        Alert::Permissions => (f.s(missing_permission(f), &[]), button("primary", f.s("stationNotice.openSystemSettings", &[]), command("permissions"))),
        Alert::Relay => (f.s("stationNotice.atHomeNothingChangesAway", &[]), admin("reseau")),
        Alert::Silent if f.raw["locked"] == true => (f.s("station.otherAccountText", &[]), admin("")),
        Alert::Silent => (f.s("station.adminSilentText", &[]), button("plain", f.s("stationPage.restartTheStation", &[]), open("q.restart"))),
    };
    json!({ "text": text, "buttons": [button] })
}

fn blocks(f: &Facts) -> Vec<Value> {
    let mut out = vec![];
    if let Some(code) = f.raw["setup_code"].as_str() {
        out.push(json!({
            "id": "setup", "title": f.s("stationNotice.setupCode", &[]), "text": f.s("stationNotice.enterItWhenAdminOpens", &[]), "code": code,
            "buttons": [button("copy", f.s("stationNotice.copyTheCode", &[]), json!({ "cmd": "copy", "text": code }))],
        }));
    }
    if f.moving() {
        return out;
    }
    if !f.running() {
        if f.raw["kyber"] != "missing" {
            out.push(json!({ "bare": true, "buttons": [button("primary", f.s("stationMenu.startTheStation", &[]), command("start"))] }));
        }
        return out;
    }
    out.extend(requests(f));
    out.extend(f.old_apps().map(|o| json!({ "id": o["id"], "title": old_app(f, o), "text": f.s("station.oldAppText", &[]), "buttons": [] })));
    let alert = f.alert();
    if let Some(alert) = alert {
        out.push(alert_block(f, alert));
    }
    if f.lent() {
        let borrower = &f.lend().unwrap_or(&Value::Null)["borrower"];
        let part = |left: i64, all: i64| json!({ "left": left.max(0), "all": all.max(1) });
        let (bar, action) = match f.taking_back() {
            Some(left) => (part(left, 120), button("plain", f.s("stationMenu.takeBackRightAway", &[]), json!({ "cmd": "lendTakeBack", "now": true }))),
            None => {
                let bar = match (borrower["since"].as_i64(), borrower["until"].as_i64()) {
                    (Some(since), Some(until)) => part(until - f.now, until - since),
                    _ => Value::Null,
                };
                // Une demande a déjà le bouton plein.
                let kind = if f.look() == Look::Lent { "primary" } else { "plain" };
                (bar, button(kind, f.s("stationMenu.takeBackTheComputer", &[]), open("q.takeBack")))
            }
        };
        out.push(json!({ "bare": true, "bar": bar, "buttons": [action] }));
    }
    // Un appareil est un écran de cet ordinateur : dit tant qu'il l'est, même s'il s'est proposé lui-même.
    if let Some(on) = extra_displays(f).find(|a| a["state"] == "open").filter(|_| f.answered()) {
        out.push(json!({
            "title": is_display(f, on), "text": f.s(if on["place"] == "left" { "station.display.leftText" } else { "station.display.rightText" }, &[]),
            "buttons": [button("plain", f.s("station.display.remove", &[]), json!({ "cmd": "displayStop", "id": on["id"] }))],
        }));
    }
    // Pas d'image sans œil, ici non plus (docs/envoyer.md).
    for w in watchers(f) {
        out.push(json!({
            "title": watches(f, w), "text": f.s("station.watch.text", &[]),
            "buttons": [button("plain", f.s("station.watch.stop", &[]), json!({ "cmd": "displayStop", "id": w["id"] }))],
        }));
    }
    if let Some(recording) = f.recording() {
        let folder = other_folder(f).map_or_else(|| f.s("stationMenu.inVideosKybernow", &[]), |name| f.s("station.inFolder", &[("dossier", &name)]));
        out.push(json!({
            "recording": { "elapsed": recording["elapsed"].as_i64().unwrap_or_default(), "text": folder },
            "buttons": [
                button("plain", f.s("stationMenu.stopRecording", &[]), command("stopRecording")),
                button("bare", f.s("stationMenu.openTheFolder", &[]), command("openVideos")),
            ],
        }));
    }
    // Toujours là en session, enregistrement et redémarrage en attente compris (SYSTEME.md, § 4).
    if f.in_session() {
        out.push(json!({ "bare": true, "buttons": [button("plain", f.s("stationMenu.endTheSession", &[]), open("q.end"))] }));
    }
    if let Some(version) = f.update().filter(|_| f.look() == Look::Update) {
        out.push(json!({
            "title": f.s("status.versionIsReady", &[("version", version)]),
            "text": f.s("status.aboutAMinuteAfterwardsIs", &[("n", &f.computer())]),
            "buttons": [
                button("primary", f.s("stationMenu.updateTheStation", &[]), command("update")),
                button("bare", f.s("stationMenu.whatsNew", &[]), command("whatsNew")),
            ],
        }));
    }
    out
}

fn row(icon: &str, text: String, cmd: Value) -> Value {
    json!({ "icon": icon, "text": text, "cmd": cmd })
}

/// Partager et prêter : deux lignes, avec la raison quand ce n'est pas possible.
fn share_rows(f: &Facts) -> Vec<Value> {
    let mut share = row("partage", f.s("stationMenu.shareAScreen", &[]), open("share"));
    if let Some(open) = f.share() {
        let local = open["origin"] == "local";
        share["value"] = if local && open["watch"].is_null() && f.guests().count() + f.joining().count() == 0 { Value::Null } else { guests(f).into() };
    } else {
        let why = if !f.answered() {
            Some(String::new())
        } else if f.state["share_enabled"] == false {
            Some(f.s("station.shareOff", &[]))
        } else if f.in_session() && f.alert() != Some(Alert::RestartPending) {
            Some(f.s("stationMenu.startedFromTheDeviceIn", &[]))
        } else {
            None
        };
        if let Some(why) = why {
            share["disabled"] = true.into();
            share["note"] = why.into();
        }
    }
    let mut lend = row("lend", f.s("stationMenu.lendTheComputer", &[]), open("lend"));
    if let Some(code) = f.lend().and_then(|l| l["code"]["code"].as_str()) {
        lend["value"] = spaced(code).into();
    } else if f.lend().is_none_or(|l| l["enabled"] == false) {
        lend["disabled"] = true.into();
        lend["note"] = if f.answered() { f.s("station.lendOff", &[]) } else { String::new() }.into();
    }
    let mut rows = vec![share, lend];
    if adds_displays(f) {
        let mut add = row("ecranplus", f.s("station.display.title", &[]), open("display"));
        if let Some(on) = extra_displays(f).find(|a| a["state"] == "open") {
            add["value"] = on["to_name"].clone();
        }
        rows.insert(0, add);
    }
    rows
}

/// Cet ordinateur sait prendre un appareil comme écran (docs/ecran-en-plus.md).
fn adds_displays(f: &Facts) -> bool {
    f.answered() && f.state["near"]["can"].as_array().is_some_and(|c| c.iter().any(|w| w == "screen"))
}

/// Les demandes d'écran, d'ici ou d'un appareil, la dernière à la fin.
pub(crate) fn extra_displays<'a>(f: &Facts<'a>) -> impl DoubleEndedIterator<Item = &'a Value> + use<'a> {
    f.state["near"]["asked"].as_array().into_iter().flatten().filter(|a| a["what"] == "screen")
}

/// Ceux qui regardent la session en direct depuis leur accueil.
pub(crate) fn watchers<'a>(f: &Facts<'a>) -> impl Iterator<Item = &'a Value> + use<'a> {
    f.state["near"]["watched"].as_array().filter(|_| f.answered()).into_iter().flatten().filter(|w| w["what"] == "live")
}

/// « iPad regarde la session ».
pub(crate) fn watches(f: &Facts, w: &Value) -> String {
    f.s("station.watch.watches", &[("n", w["name"].as_str().unwrap_or_default())])
}

/// « iPad est un écran de cet ordinateur ».
pub(crate) fn is_display(f: &Facts, ask: &Value) -> String {
    f.s("station.display.isDisplay", &[("n", ask["to_name"].as_str().unwrap_or_default())])
}

/// « Ajouter un écran » : les appareils dont l'app est ouverte, un bouton par côté.
fn display(f: &Facts) -> Value {
    if !adds_displays(f) {
        return Value::Null;
    }
    let s = |key: &str| f.s(&format!("station.display.{key}"), &[]);
    let live = extra_displays(f).find(|a| a["state"] != "ended");
    let stop = |a: &Value, text: String| button("plain", text, json!({ "cmd": "displayStop", "id": a["id"] }));
    let people: Vec<Value> = match live {
        Some(a) => {
            let text = match a["state"].as_str() {
                Some("open") if a["place"] == "left" => s("shownLeft"),
                Some("open") => s("shownRight"),
                Some("accepted") => s("opening"),
                _ => s("waiting"),
            };
            let label = if a["state"] == "open" { s("remove") } else { s("cancel") };
            vec![json!({ "id": a["id"], "name": a["to_name"], "text": text, "buttons": [stop(a, label)] })]
        }
        None => {
            let ready = f.state["near"]["devices"].as_array().into_iter().flatten().filter(|d| d["can"].as_array().is_some_and(|c| c.iter().any(|w| w == "screen")));
            ready
                .map(|d| {
                    if d["busy"] == true {
                        return json!({ "id": d["id"], "name": d["name"], "text": s("busy") });
                    }
                    let side = |place: &str| button("plain", s(place), json!({ "cmd": "displayAsk", "id": d["id"], "place": place }));
                    json!({ "id": d["id"], "name": d["name"], "text": "", "buttons": [side("left"), side("right")] })
                })
                .collect()
        }
    };
    // Pourquoi la dernière demande n'a rien donné ; rien quand on l'a arrêtée soi-même.
    let why = extra_displays(f).next_back().filter(|_| live.is_none()).and_then(|a| match a["end"].as_str() {
        Some(k @ ("refused" | "expired" | "gone" | "failed")) => Some(s(k)),
        _ => None,
    });
    let empty = people.is_empty();
    json!({ "title": s("title"), "text": if empty { s("nobody") } else { s("intro") }, "why": why, "people": people })
}

fn home(f: &Facts, head: Value) -> Value {
    let running = f.running();
    let mut groups = vec![];
    if running && !f.lent() && f.requests() < 2 {
        groups.push(json!(share_rows(f)));
    }
    let mut admin = row("security", f.s("stationMenu.openAdmin", &[]), command("openAdmin"));
    admin["disabled"] = (f.raw["admin"] == "missing").into();
    admin["outside"] = true.into();
    let mut rows = vec![admin];
    if running {
        let mut web = row("navigateur", f.s("stationMenu.openInABrowser", &[]), open("web"));
        web["disabled"] = (!f.answered()).into();
        rows.push(web);
    }
    let mut station = row("reglages", f.s("stationMenu.station", &[]), open("station"));
    station["value"] = if running {
        match f.state["relay"]["state"].as_str() {
            Some("joined") => f.s("stationMenu.runningRelayConnected", &[]),
            Some("unreachable") => f.s("stationMenu.runningRelayUnreachable", &[]),
            _ => f.s("station.running", &[]),
        }
    } else if f.raw["kyber"] == "missing" {
        String::new()
    } else {
        f.s("stationMenu.stopped", &[])
    }
    .into();
    rows.push(station);
    groups.push(json!(rows));
    json!({ "head": head, "blocks": blocks(f), "groups": groups })
}

// ---------------------------------------------------------------------------
// Pages

fn station(f: &Facts) -> Value {
    let mac = f.os == Os::Mac;
    let running = f.running();
    let missing = f.raw["kyber"] == "missing";
    let off = |mut row: Value, off: bool| {
        row["disabled"] = off.into();
        row
    };
    let mut first = vec![off(row("update", f.s("stationPage.restartTheStation", &[]), open("q.restart")), !running)];
    first.push(if running {
        row("stop", f.s("stationPage.stopTheStation", &[]), open("q.stop"))
    } else {
        off(row("lire", f.s("stationMenu.startTheStation", &[]), command("start")), f.moving() || missing)
    });
    if let Some(on) = f.raw["startup"].as_bool() {
        let mut auto = row("power", f.s(if mac { "stationPage.startWithTheMac" } else { "stationPage.startWithTheComputer" }, &[]), json!({ "cmd": "startup", "on": !on }));
        auto["on"] = on.into();
        first.push(off(auto, f.busy().is_some()));
    }
    let mut updates = match f.update() {
        // Prête, mais un appareil est connecté : Admin dit quand l'installer.
        Some(version) => {
            let mut update = row("update", f.s("stationMenu.updateTheStation", &[]), command("update"));
            update["value"] = version.into();
            update
        }
        None => {
            let mut check = row("update", f.s("stationPage.checkForUpdates", &[]), command("checkUpdates"));
            check["value"] = if f.raw["checked"] == true { f.s("stationPage.upToDate", &[]).into() } else { Value::Null };
            check
        }
    };
    updates["hint"] = f.state["version"].clone();
    let mut second = vec![off(updates, !f.answered())];
    if let Some(n) = f.permissions() {
        let mut row = row("ok", f.s("stationPage.permissions", &[]), command("permissions"));
        row["value"] = permissions(f, n).into();
        second.push(row);
    }
    second.push(off(row("cadenas", f.s("stationPage.resetTheAdminPassword", &[]), open("q.password")), f.raw["admin"] == "missing" || f.moving()));
    if mac {
        second.push(row("corbeille", f.s("stationPage.uninstallKybernowStation", &[]), command("uninstall")));
    }
    let close = row("non", f.s("stationPage.closeTheIcon", &[]), if running { open("q.close") } else { command("quit") });
    json!({ "title": f.s("stationPage.station", &[]), "groups": [first, second, [close]] })
}

/// Où en est le lien du relais pour un code : `ready` (à donner), `waiting`
/// (en préparation), `local` (pas joignable hors de chez vous), nul sans relais.
fn link_state(code: &Value) -> Value {
    match code["relay"]["state"].as_str() {
        Some("joined") => "ready".into(),
        Some("connecting") => "waiting".into(),
        Some(_) => "local".into(),
        None => Value::Null,
    }
}

fn code(shared: &Value) -> Value {
    let link = shared["link"].as_str();
    json!({
        "code": shared["code"].as_str().map(spaced),
        "web": shared["web"],
        "qr": link.and_then(qr::svg),
        "state": link_state(shared),
    })
}

fn share(f: &Facts) -> Value {
    let Some(open) = f.share() else {
        // Le choix de l'écran ; la liste vient d'Admin à l'ouverture de la page.
        let screens = f.raw["displays"].as_array().map(|all| {
            all.iter()
                .map(|d| {
                    let size = format!("{} × {}", d["width"], d["height"]);
                    json!({ "title": d["label"], "text": size, "ratio": [d["width"], d["height"]], "image": d["image"], "cmd": { "cmd": "shareOpen", "display": d["id"] } })
                })
                .collect::<Vec<_>>()
        });
        // Ouverte malgré tout pendant une session : elle dit d'où l'on partage.
        let why = f.in_session().then(|| f.s("stationMenu.startedFromTheDeviceIn", &[]));
        return json!({ "open": false, "title": f.s("share.shareAScreen", &[]), "why": why, "screens": screens });
    };
    let local = open["origin"] == "local";
    let title = if local { f.s("share.sharingDisplay", &[("n", &open["display"]["index"].to_string())]) } else { f.s("station.sharingComputer", &[("n", &f.computer())]) };
    let watch = open["watch"].as_str();
    let role = |pads: bool, keys: bool| match (pads, keys) {
        (true, true) => "player_kbm",
        (true, false) => "player",
        (false, true) => "kbm",
        (false, false) => "spectator",
    };
    // Les demandes d'un partage ouvert par un appareil attendent sur cet appareil.
    let pending: Vec<&Value> = open["guests"].as_array().into_iter().flatten().filter(|g| g["pending"] == true).collect();
    let mut people: Vec<Value> = pending
        .iter()
        .map(|g| {
            let text = if away(g) { f.s("share.asksToJoinAwayFrom", &[]) } else { f.s("station.asksToJoin", &[]) };
            json!({ "id": g["id"], "name": g["name"], "text": text, "buttons": [
                button("primary", f.s("request.accept", &[]), json!({ "cmd": "shareAnswer", "id": g["id"], "accept": true })),
                button("plain", f.s("request.decline", &[]), json!({ "cmd": "shareAnswer", "id": g["id"], "accept": false })),
            ] })
        })
        .collect();
    for g in f.guests() {
        let pads = matches!(g["role"].as_str(), Some("player" | "player_kbm"));
        let keys = matches!(g["role"].as_str(), Some("kbm" | "player_kbm"));
        let text = f.s(
            match (pads, keys) {
                (true, true) => "share.playerKeyboardAndMouse",
                (true, false) => "share.player",
                (false, true) => "share.keyboardAndMouse",
                (false, false) => "share.viewer",
            },
            &[],
        );
        let give = |on: bool, taken: &str, given: &str| f.s(if on { taken } else { given }, &[]);
        people.push(json!({ "id": g["id"], "name": g["name"], "text": text, "actions": [
            { "icon": "pad", "on": pads, "text": give(pads, "share.takeBackTheControllers", "share.giveTheControllers"), "cmd": { "cmd": "shareRole", "id": g["id"], "role": role(!pads, keys) } },
            { "icon": "menuClavier", "on": keys, "text": give(keys, "share.takeBackTheKeyboardAnd", "share.giveTheKeyboardAndMouse"), "cmd": { "cmd": "shareRole", "id": g["id"], "role": role(pads, !keys) } },
            { "icon": "non", "text": f.s("share.remove", &[]), "cmd": { "cmd": "shareRemove", "id": g["id"] } },
        ] }));
    }
    let mut buttons = vec![button("plain", f.s("share.stopSharing", &[]), command("shareStop"))];
    if watch.is_none() {
        buttons.push(button("bare", f.s("share.newCode", &[]), command("shareCode")));
    }
    json!({
        "open": true, "title": title,
        "code": if watch.is_some() { Value::Null } else { code(open) },
        "text": match watch {
            Some(name) => f.s("station.watchFor", &[("name", name)]),
            None if local => f.s("share.joinWithACodeIn", &[]),
            None => f.s("station.openedBy", &[("name", open["host"].as_str().unwrap_or_default())]),
        },
        "away": if link_state(open) == "local" { f.s("station.notReachableAway", &[]).into() } else { Value::Null },
        "people": people, "buttons": buttons,
    })
}

fn lend(f: &Facts) -> Value {
    let title = f.s("lend.lend", &[("n", &f.computer())]);
    // Ouverte depuis le bureau ou le menu alors que rien ne peut se prêter : la raison, jamais une page vide.
    let why = if !f.running() {
        Some(crate::menu::service(f))
    } else if !f.answered() {
        Some(crate::menu::unanswered(f))
    } else if f.lend().is_none_or(|l| l["enabled"] == false) {
        Some(f.s("station.lendOff", &[]))
    } else {
        None
    };
    if let Some(why) = why {
        return json!({ "title": title, "why": why });
    }
    let Some(view) = f.lend() else { return json!({ "title": title }) };
    let warning = view["input_warning"].as_str();
    if view["code"].is_object() {
        return json!({
            "title": title, "code": code(&view["code"]),
            "text": format!("{} {}", f.s("lend.forOneSessionValidFor", &[]), f.s("lend.yourFriendEntersThisCode", &[])),
            "away": if link_state(&view["code"]) == "local" { f.s("station.notReachableAway", &[]).into() } else { Value::Null },
            "buttons": [button("plain", f.s("lend.cancelCode", &[]), command("lendCancel"))],
        });
    }
    // La durée proposée se règle dans Admin ; une Station d'avant ne la dit pas : 2 heures.
    let proposed = match view.get("proposed_duration") {
        Some(Value::Null) => Value::Null,
        Some(d) if matches!(d.as_u64(), Some(3600 | 7200 | 14400)) => d.clone(),
        _ => 7200.into(),
    };
    json!({ "title": title, "durations": [3600, 7200, 14400, null], "proposed": proposed, "warning": warning })
}

fn web(f: &Facts) -> Value {
    let Some(address) = f.state["address"].as_str().filter(|_| f.answered()) else { return Value::Null };
    let port = f.state["console_port"].as_u64().unwrap_or(443);
    let host = if port == 443 { address.to_owned() } else { format!("{address}:{port}") };
    let url = format!("https://{host}/link/");
    json!({ "lines": ["https://", host, "/link/"], "url": url, "qr": qr::svg(&url) })
}

fn asks(f: &Facts) -> Value {
    let sharing: Vec<String> = f.guests().filter_map(|g| g["name"].as_str().map(str::to_owned)).collect();
    let text = |key: &str, shared: &str| {
        if f.in_session() {
            f.s(&format!("confirm.{key}.textDuringSession"), &[])
        } else if f.lent() {
            f.s("station.cutsLoan", &[("personne", f.borrower())])
        } else if !sharing.is_empty() {
            f.s(shared, &[("names", &list(f, &sharing))])
        } else {
            f.s(&format!("confirm.{key}.text"), &[])
        }
    };
    let ask = |key: &str, text: String, parent: &str, cmd: Value| json!({ "title": f.s(&format!("confirm.{key}.title"), &[]), "text": text, "parent": parent, "ok": f.s(&format!("confirm.{key}.confirm"), &[]), "cmd": cmd });
    let mut close = ask("closeIcon", f.s("confirm.closeIcon.text", &[]), "station", command("quit"));
    // Arrêter aussi la Station coupe quelqu'un : la même question que pour l'arrêter.
    let cut = f.in_session() || f.lent() || !sharing.is_empty();
    close["other"] = json!({ "text": f.s("confirm.closeIcon.alternative", &[]), "cmd": if cut { open("q.stopQuit") } else { command("stopAndQuit") } });
    let mut asks = json!({});
    if f.in_session() {
        asks["q.end"] = ask("endSession", f.s("confirm.endSession.text", &[]), "home", command("endSession"));
    }
    if cut {
        asks["q.stopQuit"] = ask("stopStation", text("stopStation", "station.stopSharing"), "q.close", command("stopAndQuit"));
    }
    let mut back = ask("takeBack", f.s("confirm.takeBack.text", &[("personne", f.borrower())]), "home", json!({ "cmd": "lendTakeBack", "now": false }));
    back["to"] = "home".into();
    // Une question n'existe que tant qu'elle a lieu d'être : la session finie, le panneau revient à l'accueil.
    if f.lent() && f.taking_back().is_none() {
        asks["q.takeBack"] = back;
    }
    asks["q.stop"] = ask("stopStation", text("stopStation", "station.stopSharing"), "station", command("stop"));
    asks["q.restart"] = ask("restartStation", text("restartStation", "station.restartSharing"), "station", command("restart"));
    asks["q.password"] = ask("resetPassword", f.s("confirm.resetPassword.text", &[]), "station", command("resetPassword"));
    asks["q.close"] = close;
    asks
}

pub(crate) fn panel(f: &Facts, head: Value) -> Value {
    json!({
        "os": f.raw["os"], "lang": f.lang.code(),
        "home": home(f, head),
        "station": station(f),
        "share": share(f), "lend": lend(f), "web": web(f), "display": display(f),
        "asks": asks(f),
        "waiting": f.raw["waiting"] == true || f.busy().is_some(),
        // Une action longue (démarrer, mettre à jour) : ce qui attend se voit tout de suite.
        "busy": f.busy().is_some(),
        "error": f.raw["error"],
    })
}
