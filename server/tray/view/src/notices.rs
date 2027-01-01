//! Les avis, montrés par les notifications du système : une fois chacun, et
//! retirés quand ils n'ont plus lieu d'être. `id` les reconnaît d'un relevé à
//! l'autre ; `open` est ce qu'ouvre un clic ; `reveal` : sous Windows, le
//! panneau s'ouvre de lui-même (un code à comparer, Admin ouvert à distance) ;
//! `knock` : quelqu'un demande, « Toc toc » (docs/sons.md). Les autres avis sont
//! muets, et tous le sont dès qu'une session est ouverte : la Station capte ce
//! que joue son ordinateur.

use serde_json::{Value, json};

use crate::pages::{command, open};
use crate::{Facts, when};

pub(crate) fn notices(f: &Facts) -> Vec<Value> {
    let mut out = vec![];
    let knock = !f.in_session() && !f.lent();
    let id = |kind: &str, of: &Value| format!("{kind}:{}", of.as_str().map_or_else(|| of.to_string(), str::to_owned));
    for r in f.pairing() {
        out.push(json!({
            "id": id("pair", &r["id"]), "knock": knock, "reveal": true, "open": open("home"),
            "title": f.s("request.isAskingForAccess", &[("n", r["name"].as_str().unwrap_or_default())]),
            "text": f.s("request.compareThisCodeWithThe", &[]),
            "buttons": [{ "text": f.s("request.checkInAdmin", &[]), "cmd": { "cmd": "openAdmin", "page": "appareils" } }],
        }));
    }
    for o in f.old_apps() {
        out.push(json!({
            "id": id("old", &o["id"]), "open": open("home"),
            "title": crate::pages::old_app(f, o), "text": f.s("station.oldAppText", &[]), "buttons": [],
        }));
    }
    for r in f.borrowing() {
        // Accepter ouvre la session à quelqu'un : pas depuis un écran verrouillé.
        out.push(json!({
            "id": id("borrow", &r["id"]), "knock": knock, "open": open("home"),
            "title": f.s("notification.wantsToBorrowTheComputer", &[("personne", r["name"].as_str().unwrap_or_default())]),
            "text": crate::pages::borrow_text(f, r, false),
            "buttons": [
                { "text": f.s("request.accept", &[]), "cmd": { "cmd": "lendAnswer", "id": r["id"], "accept": true, "steam": r["steam"] }, "unlocked": true },
                { "text": f.s("request.decline", &[]), "cmd": { "cmd": "lendAnswer", "id": r["id"], "accept": false } },
            ],
        }));
    }
    for g in f.joining() {
        out.push(json!({
            "id": id("join", &g["id"]), "knock": knock, "open": open("share"),
            "title": f.s("notification.asksToJoin", &[("personne", g["name"].as_str().unwrap_or_default())]),
            "text": crate::pages::join_text(f, g),
            "buttons": [
                { "text": f.s("request.accept", &[]), "cmd": { "cmd": "shareAnswer", "id": g["id"], "accept": true }, "unlocked": true },
                { "text": f.s("request.decline", &[]), "cmd": { "cmd": "shareAnswer", "id": g["id"], "accept": false } },
            ],
        }));
    }
    if f.answered() {
        for who in f.state["remote_admin_sessions"].as_array().into_iter().flatten() {
            out.push(json!({
                "id": id("remote", who), "reveal": true, "open": open("home"), "buttons": [],
                "title": f.s("stationNotice.adminIsOpenRemotelyBy", &[("personne", who.as_str().unwrap_or_default())]),
                "text": f.s("stationNotice.throughKybernowShareNotExpected", &[]),
            }));
        }
        if let Some(lend) = f.lend().filter(|l| l["notice"]["reason"] == "slot_start") {
            out.push(json!({
                "id": id("slot", &lend["notice"]["at"]), "reveal": true, "open": open("home"), "buttons": [],
                "title": f.s("station.slotStart", &[("personne", f.borrower())]),
                "text": f.s("station.slotStartText", &[]),
            }));
        }
        // Un appareil s'est proposé lui-même : qui est devant l'ordinateur doit le savoir.
        if let Some(on) = crate::pages::extra_displays(f).find(|a| a["state"] == "open" && a["here"] == false) {
            out.push(json!({
                "id": id("display", &on["id"]), "open": open("display"),
                "title": crate::pages::is_display(f, on),
                "text": f.s("station.display.notice", &[]),
                "buttons": [{ "text": f.s("station.display.remove", &[]), "cmd": { "cmd": "displayStop", "id": on["id"] } }],
            }));
        }
        // La dernière vidéo, tant qu'elle est toute fraîche.
        let last = &f.state["recording"]["last"];
        if let Some(at) = last["ended_at"].as_i64().filter(|at| f.now - at < 300) {
            out.push(json!({
                "id": format!("video:{at}"), "open": command("openVideos"),
                "title": f.s("notification.theRecordingIsReady", &[]),
                "text": video_text(f, last["seconds"].as_i64().unwrap_or_default()),
                "buttons": [
                    { "text": f.s("notification.watchTheVideo", &[]), "cmd": command("openVideo") },
                    { "text": f.s("stationMenu.openTheFolder", &[]), "cmd": command("openVideos") },
                ],
            }));
        }
    }
    // « Personne n'est connecté » : l'avis attend que ce soit vrai.
    if let Some(version) = f.update().filter(|_| f.look() == crate::Look::Update) {
        out.push(json!({
            "id": format!("update:{version}"), "once": true, "open": open("home"),
            "title": f.s("notification.kybernowStationIsReady", &[("version", version)]),
            "text": f.s("notification.aboutAMinuteNobodyIs", &[]),
            "buttons": [
                { "text": f.s("notification.update", &[]), "cmd": command("update"), "unlocked": true },
                { "text": f.s("notification.later", &[]), "cmd": command("later") },
            ],
        }));
    }
    out
}

fn video_text(f: &Facts, seconds: i64) -> String {
    let length = when::duration(f.lang, seconds);
    match crate::pages::other_folder(f) {
        Some(folder) => f.s("station.videoIn", &[("duree", &length), ("dossier", &folder)]),
        None => f.s("notification.inVideosKybernow", &[("duree", &length)]),
    }
}
