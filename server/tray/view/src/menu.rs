//! Le menu du système (clic droit sous Windows et sur Mac, seul menu sous
//! GNOME et Plasma) : l'essentiel d'abord, le rare dans « Station ».
//!
//! Une entrée : `text`, `cmd` (ce qu'elle demande, [`crate::command`], ou
//! `page` du panneau), `disabled`, `dot` (`on`, `off`), `checked`, `strong`,
//! `value`, `key`, `items` (sous-menu) ; `{"separator": true}` entre deux groupes.

use serde_json::{Value, json};

use crate::pages::{command, open};
use crate::{Alert, Facts, Look, Os, when};

fn item(text: String, cmd: Value) -> Value {
    json!({ "text": text, "cmd": cmd })
}

fn line(text: String) -> Value {
    json!({ "text": text, "disabled": true })
}

fn disabled(mut item: Value, when: bool) -> Value {
    if when {
        item["disabled"] = true.into();
    }
    item
}

fn separator() -> Value {
    json!({ "separator": true })
}

/// « … » : l'entrée ouvre quelque chose à remplir ou à confirmer.
fn more(text: String) -> String {
    text + "…"
}

/// Première ligne : la Station en marche, arrêtée, ou ce qu'elle est en train de faire.
pub(crate) fn service(f: &Facts) -> String {
    if let Some(busy) = f.busy() {
        return f.s(&format!("station.busy.{busy}"), &[]);
    }
    match f.raw["kyber"].as_str() {
        Some("running") => f.s("systemMenu.stationRunning", &[]),
        Some("starting") => f.s("status.startingTheStation", &[]),
        Some("stopping") => f.s("station.busy.stopping", &[]),
        Some("missing") => f.s("station.missing", &[]),
        _ => f.s("systemMenu.stationStopped", &[]),
    }
}

/// Deuxième ligne : la session, le prêt, le partage, ou la dernière session.
pub(crate) fn status(f: &Facts) -> String {
    if f.lent() {
        return match f.taking_back() {
            Some(left) => f.s("status.takingBackIn", &[("t", &when::countdown(left))]),
            None => crate::pages::lent_to(f),
        };
    }
    if f.in_session() {
        return f.who();
    }
    if let Some(share) = f.share().filter(|s| s["origin"] == "local") {
        return f.s("share.sharingDisplay", &[("n", &share["display"]["index"].to_string())]);
    }
    if !f.answered() {
        return unanswered(f);
    }
    crate::pages::last_session(f)
}

/// Admin n'a rien dit : il démarre, il est muet, ou il ne parle qu'à une autre session.
pub(crate) fn unanswered(f: &Facts) -> String {
    // Au redémarrage d'Admin, l'ancien jeton est refusé un instant : rien avant dix secondes (`silent`).
    let key = match (f.raw["silent"] == true, f.raw["locked"] == true) {
        (true, true) => "station.otherAccount",
        (true, false) => "station.adminSilent",
        (false, _) => "status.aFewSeconds",
    };
    f.s(key, &[])
}

fn alert_text(f: &Facts, alert: Alert) -> (String, Value) {
    match alert {
        Alert::RemoteAdmin => (crate::pages::alert_title(f, alert), json!({ "cmd": "openAdmin", "page": "reseau" })),
        Alert::Permissions => (f.s("stationNotice.aPermissionIsMissing", &[]), command("permissions")),
        Alert::RestartPending | Alert::Relay | Alert::Silent => (crate::pages::alert_title(f, alert), command("openAdmin")),
    }
}

pub(crate) fn menu(f: &Facts) -> Vec<Value> {
    let stopped = f.look() == Look::Stopped;
    let missing = f.raw["kyber"] == "missing";
    let mac = f.os == Os::Mac;
    let occupied = f.in_session();
    let mut out = vec![json!({ "text": service(f), "disabled": true, "dot": if stopped { "off" } else { "on" } })];
    if !stopped {
        out.push(line(status(f)));
    }
    if occupied {
        out.push(item(f.s("stationMenu.endTheSession", &[]), open("q.end")));
    }
    for w in crate::pages::watchers(f) {
        out.push(json!({ "text": crate::pages::watches(f, w), "items": [item(f.s("station.watch.stop", &[]), json!({ "cmd": "displayStop", "id": w["id"] }))] }));
    }
    if let Some(recording) = f.recording() {
        let since = when::elapsed(recording["elapsed"].as_i64().unwrap_or_default());
        out.push(item(f.s("stationMenu.stopRecordingSince", &[("heure", &since)]), command("stopRecording")));
        out.push(item(f.s("systemMenu.openTheVideosFolder", &[]), command("openVideos")));
    }
    if f.lent() {
        out.push(match f.taking_back() {
            Some(_) => item(f.s("stationMenu.takeBackRightAway", &[]), json!({ "cmd": "lendTakeBack", "now": true })),
            None => item(f.s("stationMenu.takeBackTheComputer", &[]), open("q.takeBack")),
        });
    }
    if let Some(alert) = f.alert() {
        let (text, cmd) = alert_text(f, alert);
        out.push(json!({ "text": text, "cmd": cmd, "strong": true }));
    }
    for r in f.pairing() {
        let (id, name) = (&r["id"], r["name"].as_str().unwrap_or_default());
        let mut items = vec![];
        if let Some(code) = r["code"].as_str() {
            items.push(line(crate::pages::spaced(code)));
        }
        items.push(item(more(f.s("request.checkInAdmin", &[])), json!({ "cmd": "openAdmin", "page": "appareils" })));
        items.push(item(f.s("request.decline", &[]), json!({ "cmd": "pairRefuse", "id": id })));
        out.push(json!({ "text": f.s("request.isAskingForAccess", &[("n", name)]), "items": items }));
    }
    for r in f.borrowing() {
        let name = r["name"].as_str().unwrap_or_default();
        out.push(json!({ "text": f.s("request.wantsToBorrowTheComputer", &[("personne", name)]), "items": [
            item(f.s("request.accept", &[]), json!({ "cmd": "lendAnswer", "id": r["id"], "accept": true, "steam": r["steam"] })),
            item(f.s("request.decline", &[]), json!({ "cmd": "lendAnswer", "id": r["id"], "accept": false })),
        ] }));
    }
    for g in f.joining() {
        let name = g["name"].as_str().unwrap_or_default();
        out.push(json!({ "text": f.s("notification.asksToJoin", &[("personne", name)]), "items": [
            item(f.s("request.accept", &[]), json!({ "cmd": "shareAnswer", "id": g["id"], "accept": true })),
            item(f.s("request.decline", &[]), json!({ "cmd": "shareAnswer", "id": g["id"], "accept": false })),
        ] }));
    }
    if stopped {
        out.push(disabled(item(f.s("stationMenu.startTheStation", &[]), command("start")), f.moving() || missing));
    }
    out.push(separator());
    if !stopped && !f.lent() {
        let share = f.share().is_none() && (occupied || f.state["share_enabled"] == false || !f.answered());
        // Sans panneau (Windows sans WebView2), un partage ouvert s'arrête d'ici.
        out.push(if f.raw["no_panel"] == true && f.share().is_some() {
            item(f.s("share.stopSharing", &[]), command("shareStop"))
        } else {
            disabled(item(more(f.s("stationMenu.shareAScreen", &[])), open("share")), share)
        });
        out.push(disabled(item(more(f.s("stationMenu.lendTheComputer", &[])), open("lend")), f.lend().is_none_or(|l| l["enabled"] == false)));
        out.push(separator());
    }
    out.push(disabled(item(f.s("stationMenu.openAdmin", &[]), command("openAdmin")), f.raw["admin"] == "missing"));
    if !stopped {
        out.push(disabled(item(more(f.s("stationMenu.openInABrowser", &[])), open("web")), !f.answered()));
    }
    out.push(separator());
    if let Some(version) = f.update().filter(|_| f.look() == Look::Update) {
        out.push(json!({ "text": more(format!("{} ({version})", f.s("stationMenu.updateTheStation", &[]))), "cmd": command("update"), "strong": true }));
    }
    let mut station = vec![disabled(item(f.s("stationPage.restartTheStation", &[]), open("q.restart")), stopped)];
    station.push(if stopped {
        disabled(item(f.s("stationMenu.startTheStation", &[]), command("start")), f.moving() || missing)
    } else {
        item(f.s("stationPage.stopTheStation", &[]), open("q.stop"))
    });
    if let Some(on) = f.raw["startup"].as_bool() {
        let text = f.s(if mac { "stationPage.startWithTheMac" } else { "stationPage.startWithTheComputer" }, &[]);
        station.push(disabled(json!({ "text": text, "cmd": { "cmd": "startup", "on": !on }, "checked": on }), f.busy().is_some()));
    }
    station.push(separator());
    station.push(disabled(item(more(f.s("systemMenu.updates", &[])), open("station")), !f.answered()));
    if let Some(n) = f.permissions() {
        station.push(json!({ "text": more(f.s("stationPage.permissions", &[])), "cmd": command("permissions"), "value": crate::pages::permissions(f, n) }));
    }
    station.push(disabled(item(more(f.s("stationPage.resetTheAdminPassword", &[])), open("q.password")), f.raw["admin"] == "missing" || f.moving()));
    if mac {
        station.push(item(more(f.s("stationPage.uninstallKybernowStation", &[])), command("uninstall")));
    }
    out.push(json!({ "text": f.s("stationMenu.station", &[]), "items": station }));
    out.push(separator());
    let mut close = item(f.s("stationPage.closeTheIcon", &[]), if stopped { command("quit") } else { open("q.close") });
    if mac {
        close["key"] = "⌘Q".into();
    }
    out.push(close);
    out
}
