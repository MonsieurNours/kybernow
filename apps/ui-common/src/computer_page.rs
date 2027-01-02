//! Ce que la Station donne d'elle-même, dans la page « Votre ordinateur » : ses rubriques, d'après les réglages lus
//! ([`Desk`]), et la demande qui part quand l'écran en change un. Commun à Linux et à LG ; les mots propres à l'app (une
//! mise à jour, un réveil, la fiche de l'ordinateur) restent chez elle.

use serde_json::{Value as Json, json};

use crate::appli::Value;
use crate::computer::{Ask, Desk};
use crate::i18n::tr;
use crate::textes::{list, tx, txv};
use crate::vues::reglages::{Control, Guest, Launch, Loan, Row, Scope, Section, Sharing, Video};

const TRIGGERS: [&str; 3] = ["apps", "all", "off"];
const FOLLOWS: [&str; 2] = ["follow", "restore"];
const GAMMAS: [&str; 2] = ["2.2", "srgb"];
const QUALITIES: [&str; 3] = ["standard", "hd", "studio"];
const SEEN_BY_GUESTS: [&str; 3] = ["none", "favourites", "home"];
const DURATIONS: [Option<u64>; 4] = [Some(3600), Some(7200), Some(14400), None];
const KEPT: [u64; 4] = [7, 30, 90, 0];
const CHANNELS: [&str; 2] = ["stable", "beta"];
const ROLES: [&str; 3] = ["spectator", "player", "kbm"];

/// Ce que l'app sait et que la Station ne dit pas.
#[derive(Clone, Copy, Debug, Default)]
pub struct Here<'a> {
    /// Le nom de cet appareil, tel que la Station le connaît.
    pub device: &'a str,
    /// À la télé ou sur une console portable : ni catalogue ni liste d'apps à cocher.
    pub console: bool,
    /// Une de ses cartes réseau attend un réveil.
    pub armed: bool,
    /// Un autre ordinateur dort, que l'on peut réveiller d'ici.
    pub sleeper: bool,
    /// Ce que l'enregistrement dit de sa touche, sur cet appareil.
    pub record_help: Option<&'a str>,
}

pub fn part(key: &'static str, icon: &'static str, scope: Scope, rows: Vec<Option<Row>>) -> Section {
    Section { key, icon, scope, rows: rows.into_iter().flatten().collect(), ..Section::default() }
}

fn at(l: &[&str], v: &str) -> usize {
    l.iter().position(|x| *x == v).unwrap_or(0)
}
fn bytes(n: f64) -> String {
    let g = n / 1e9;
    let (v, u) = if g >= 1.0 { (g, tr("Go", "GB")) } else { (n / 1e6, tr("Mo", "MB")) };
    format!("{} {u}", crate::i18n::decimal(v, (v < 10.0) as usize))
}
fn choice(d: &Desk, key: &'static str, place: &str, l: &[&str]) -> Option<Row> {
    d.has(place).then(|| Row::choice(key, at(l, d.text(place))))
}
fn switch(d: &Desk, key: &'static str, place: &str) -> Option<Row> {
    d.has(place).then(|| Row::switch(key, d.on(place)))
}

/// Les ordinateurs qui peuvent réveiller celui-ci : leur identifiant, leur nom.
pub fn wakers(d: &Desk) -> Vec<(String, String)> {
    let t = |v: &Json, k: &str| v[k].as_str().unwrap_or("").to_string();
    d.list("waking.computers").iter().filter(|c| c["wakes_this"] == true).map(|c| (t(c, "id"), t(c, "name"))).collect()
}
/// La place libre sur le disque des vidéos.
pub fn free(d: &Desk) -> Option<String> {
    d.part("recordings")["free"].as_f64().map(bytes)
}
/// Les versions que la Station reçoit.
pub fn channel(d: &Desk) -> Option<Row> {
    choice(d, "canal", "update.channel", &CHANNELS)
}

/// Écrans et son, veille, applications, invités, prêt, enregistrements.
pub fn sections(d: &Desk, h: Here) -> Vec<Section> {
    let (pc, console) = (Scope::Computer, h.console);
    let mut l = vec![
        part("ecrans", "ecran", pc, vec![
            choice(d, "virtuel", "screen.trigger", &TRIGGERS).map(Row::next),
            choice(d, "jeudef", "screen.on_mode_change", &FOLLOWS),
            d.has("screen.hdr").then(|| Row::switch("hdrpc", d.text("screen.hdr") != "never")),
            choice(d, "gamma", "screen.hdr_desktop_gamma", &GAMMAS),
            choice(d, "sonpc", "sound.trigger", &TRIGGERS).map(Row::next),
            choice(d, "qualite", "sound.quality", &QUALITIES),
            d.has("screen").then(|| { let mut r = Row::action("essai"); if d.busy == Some("essai") { r.control = Control::Action { names: Vec::new(), busy: Some(0) } } r }),
        ]),
        part("veille", "power", pc, vec![
            d.read().then(|| Row::fixed("reveil", tx(if h.armed { "settings.value.reveil.0" } else { "settings.value.reveil.1" }))),
            d.has("waking").then(|| {
                let l = wakers(d);
                let on = l.iter().position(|w| w.0 == d.text("waking.by")).map_or(0, |i| i + 1);
                let mut names = vec![tx("settings.value.reveilpar.0").to_string()];
                names.extend(l.into_iter().map(|w| w.1));
                Row::choice("reveilpar", on).values(names)
            }),
            switch(d, "reveille", "waking.others"),
            (d.has("waking") && h.sleeper).then(|| Row::action("essaireveil")),
            switch(d, "eveille", "awake.session"),
            d.has("idle").then(|| {
                let all: Vec<u64> = d.list("idle.choices").iter().filter_map(Json::as_u64).collect();
                let words = all.iter().map(|m| if *m == 0 { tx("settings.value.inactives.0").to_string() } else { format!("{m}\u{a0}min") }).collect();
                Row::choice("inactives", all.iter().position(|m| Some(*m) == d.number("idle.minutes")).unwrap_or(0)).values(words)
            }),
            switch(d, "demarrer", "startup.with_computer"),
        ]),
        part("apps", "apps", pc, {
            let mine = launches(d, h.device).into_iter().next();
            let first = !console || mine.as_ref().is_some_and(|l| l.mine);
            let ready = first && !d.items("devices", "devices").is_empty();
            vec![
                ready.then(|| Row::choice("ouvrir", mine.as_ref().map_or(0, |l| l.app)).values(app_words(d, console))),
                ready.then(|| Row::switch("fermer", mine.as_ref().is_some_and(|l| l.close))),
                ready.then(|| Row::switch("saufbureau", mine.as_ref().is_some_and(|l| l.not_desktop))),
                switch(d, "titres", "titles.show"),
                (d.has("titles") && !console).then(|| Row::new("catalogue")),
                choice(d, "titresinv", "titles.guests", &SEEN_BY_GUESTS),
                (d.has("titles") && d.has("lend") && !console).then(|| Row::action("titrespret")),
            ]
        }),
        part("invites", "guests", pc, vec![
            switch(d, "partage", "share.enabled"),
            sharing(d).map(|_| Row::switch("parler", d.part("share")["share"]["guests_speak"] == true)),
        ]),
        part("pret", "lend", pc, if d.has("lend") && d.on("lend.available") { vec![
            switch(d, "pretok", "lend.enabled"),
            d.has("lend").then(|| Row::choice("duree", DURATIONS.iter().position(|x| *x == d.number("lend.duration")).unwrap_or(1))),
            (d.has("lend.steam") && d.on("lend.steam_found")).then(|| Row::choice("steam", d.on("lend.steam") as usize)),
            (!console).then(|| Row::new("permises")),
            Some(Row::text("prenom", Some(d.text("lend.host_name")).filter(|n| !n.is_empty()).unwrap_or(d.text("lend.host_default")))),
        ] } else { Vec::new() }),
        part("videos", "recordings", pc, vec![
            switch(d, "enreg", "recordings.allowed").map(|r| Row { help: h.record_help.map(String::from), ..r }),
            d.number("recordings.keep_days").map(|n| Row::choice("gardervid", KEPT.iter().position(|k| *k == n).unwrap_or(1))),
            d.has("recordings.folder").then(|| Row::text("dossier", d.text("recordings.folder")).named(tx("settings.setting.dossier.label"), free(d).map_or(String::new(), |f| txv("settings.setting.dossier.help", &[("place", &f)])))),
        ]),
    ];
    // Lu, une rubrique vide n'existe pas sur cette Station ; avant, elles se montrent fermées.
    if d.read() { l.retain(|s| !s.rows.is_empty()) }
    l
}

/// Les noms proposés d'abord : aucune app, deux suggestions de la Station, puis toutes les autres.
fn app_words(d: &Desk, console: bool) -> Vec<String> {
    let l = list("settings.apps.liste");
    let mut w = vec![l[0].to_string()];
    w.extend(d.items("apps", "suggestions").iter().take(2).filter_map(|a| a["name"].as_str().map(String::from)));
    if !console { w.push(l[3].to_string()) }
    w
}
/// Toutes les apps que la Station sait ouvrir.
pub fn catalogue(d: &Desk) -> Vec<&Json> {
    d.items("apps", "suggestions").iter().chain(d.items("apps", "apps")).collect()
}

/// L'app au début de la session de chaque appareil ; celui-ci d'abord.
pub fn launches(d: &Desk, mine: &str) -> Vec<Launch> {
    let first: Vec<&str> = d.items("apps", "suggestions").iter().take(2).filter_map(|a| a["target"].as_str()).collect();
    let mut l: Vec<Launch> = d
        .items("devices", "devices")
        .iter()
        .map(|x| {
            let t = |k: &str| x[k].as_str().unwrap_or("").to_string();
            let w = &x["launch"];
            let near = w["target"].as_str().and_then(|t| first.iter().position(|f| *f == t));
            Launch {
                kind: match t("kind").as_str() { "phone" | "android" | "ios" => "phone", "tablet" | "ipad" => "tablet", "tv" | "tvos" | "webos" | "androidtv" => "tv", _ => "laptop" }.into(),
                mine: t("name") == mine,
                name: t("name"),
                app: if w.is_null() { 0 } else { near.map_or(first.len() + 1, |i| i + 1) },
                other: w["name"].as_str().filter(|_| near.is_none()).map(String::from),
                close: w["close_at_end"] == true,
                not_desktop: w["skip_desktop"] == true,
            }
        })
        .collect();
    l.sort_by_key(|x| !x.mine);
    l
}
/// L'appareil au même rang dans la réponse de la Station.
fn device<'a>(d: &'a Desk, mine: &str, i: usize) -> Option<&'a Json> {
    let mut l: Vec<&Json> = d.items("devices", "devices").iter().collect();
    l.sort_by_key(|x| x["name"].as_str() != Some(mine));
    l.get(i).copied()
}

/// Le partage ouvert. Celui d'un « Regarder » n'a pas de code à donner.
pub fn sharing(d: &Desk) -> Option<Sharing> {
    let s = &d.part("share")["share"];
    if s["open"] != true || !s["watch"].is_null() { return None }
    let t = |v: &Json, k: &str| v[k].as_str().unwrap_or("").to_string();
    let l = s["guests"].as_array().map_or(&[][..], Vec::as_slice);
    Some(Sharing {
        code: t(s, "code"),
        copied: d.busy == Some("copie"),
        request: l.iter().find(|g| g["pending"] == true).map(|g| (t(g, "name"), [t(g, "device"), tr("demande à entrer", "asks to join").into()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "))),
        guests: entered(d).map(|g| Guest { name: t(g, "name"), detail: t(g, "device"), role: ROLES.iter().position(|r| *r == t(g, "role")).unwrap_or(2) }).collect(),
    })
}
fn entered(d: &Desk) -> impl Iterator<Item = &Json> {
    d.part("share")["share"]["guests"].as_array().into_iter().flatten().filter(|g| g["pending"] != true)
}
fn asking(d: &Desk) -> Option<String> {
    d.part("share")["share"]["guests"].as_array()?.iter().find(|g| g["pending"] == true)?["id"].as_str().map(String::from)
}

/// Le prêt : ce qui est permis, et la semaine. `lent` : la phrase d'un prêt en cours.
pub fn loan(d: &Desk, lent: Option<String>) -> Loan {
    let apps: Vec<String> = d.list("lend.apps").iter().filter_map(|a| a["name"].as_str().map(String::from)).collect();
    let mut week: [Option<(String, u8, u8)>; 7] = Default::default();
    for f in d.items("friends", "friends").iter().filter(|f| f["enabled"] != false) {
        for s in f["slots"].as_array().into_iter().flatten() {
            let hour = |k: &str| s[k].as_str().and_then(|t| t.split(':').next()?.parse::<u8>().ok()).unwrap_or(0);
            let (a, b) = (hour("start"), hour("end"));
            for day in s["days"].as_array().into_iter().flatten().filter_map(Json::as_u64) {
                if let Some(x @ None) = week.get_mut(day as usize) { *x = Some((f["name"].as_str().unwrap_or("").into(), a.max(8), if b <= a { 24 } else { b }.max(a.max(8)))) }
            }
        }
    }
    Loan {
        lent: lent.map(|t| (t, String::new())),
        more: catalogue(d).into_iter().filter_map(|a| a["name"].as_str()).filter(|n| !apps.iter().any(|a| a == n)).map(String::from).collect(),
        apps,
        week,
    }
}

pub fn videos(d: &Desk) -> Vec<Video> {
    d.items("recordings", "files")
        .iter()
        .filter(|f| f["in_progress"] != true)
        .map(|f| {
            let name = f["name"].as_str().unwrap_or("").to_string();
            let at = f["modified"].as_u64().unwrap_or(0);
            let detail = match d.downloads.get(&name) {
                Some(Some(p)) => format!("{} {}\u{a0}%", tr("Téléchargement\u{202f}:", "Downloading:"), (p * 100.0).round()),
                Some(None) => tr("En attente du réseau…", "Waiting for the network…").into(),
                None => [f["duration_ms"].as_u64().map(|m| lasted(m / 1000)), f["size"].as_f64().map(bytes)].into_iter().flatten().collect::<Vec<_>>().join(" · "),
            };
            Video { id: name, when: format!("{}, {}", crate::time::relative_day(at), crate::time::hour_label(at)), detail, picture: None }
        })
        .collect()
}

/// « 42 min », « 1 h 12 », « 40 s ».
pub fn lasted(s: u64) -> String {
    let m = s / 60;
    if m >= 60 { format!("{} h {:02}", m / 60, m % 60) } else if m == 0 { format!("{s} s") } else { format!("{m} min") }
}

/// Admin permet-il la connexion directe (docs/connexion-directe.md) ? `None` : une Station d'avant, rien à montrer.
pub fn direct_allowed(rights: Option<&crate::computer::Rights>, d: &Desk) -> Option<bool> {
    Some(rights?.direct? || d.on("away.direct"))
}
/// Refusée, mais cet appareil peut l'autoriser lui-même.
pub fn direct_grant(rights: Option<&crate::computer::Rights>, d: &Desk) -> bool {
    direct_allowed(rights, d) == Some(false) && rights.is_some_and(|r| r.open()) && d.on("away.remote_access")
}
/// Allumer l'interrupteur l'autorise, ou vient de l'autoriser, pour tous les appareils ajoutés : la page le dit.
pub fn direct_for_all(rights: Option<&crate::computer::Rights>, d: &Desk) -> bool {
    rights.is_some_and(|r| r.direct == Some(false) && r.open()) && d.on("away.remote_access")
}
/// L'autorise dans Admin.
pub fn allow_direct(d: &mut Desk) -> Ask {
    d.put("away", json!({ "direct": true }), "away.direct", json!(true))
}

/// Ses réglages ne peuvent pas se lire d'ici : le droit manque, ou la première lecture a échoué. Pas encore lus, on ne le sait pas.
pub fn unreadable(rights: Option<&crate::computer::Rights>, d: &Desk) -> bool {
    rights.is_some_and(|r| !r.readable()) || !d.read() && d.failed.is_some()
}

/// Pourquoi ses réglages sont fermés : le titre, la phrase. `None` : ils sont ouverts, ou c'est le droit de cet appareil qui
/// manque, et la page le dit. `lent` : la phrase d'un prêt en cours.
pub fn closed(rights: Option<&crate::computer::Rights>, d: &Desk, name: &str, lent: Option<String>) -> Option<(String, String)> {
    let silent = || (txv("settings.notAnswering", &[("n", name)]), d.failed.clone().unwrap_or_default());
    let reading = || (tr("Lecture des réglages…", "Reading the settings…").to_string(), String::new());
    let missing = || tx("settings.trust.manque").to_string();
    match rights {
        None if d.failed.is_some() => Some(silent()),
        None => Some(reading()),
        Some(r) => match r.kind.as_str() {
            "lent" => Some((lent.unwrap_or_else(missing), r.text.clone())),
            "station_too_old" => Some((tr("KyberNow Station est trop ancienne", "KyberNow Station is too old").into(), r.text.clone())),
            "invited" => Some((missing(), r.text.clone())),
            "open" if d.read() => None,
            "open" if d.failed.is_some() => Some(silent()),
            "open" => Some(reading()),
            _ => None,
        },
    }
}

// MARK: Ce que l'écran demande

fn call(method: &'static str, path: String, body: Option<Json>) -> Option<Ask> {
    Some(Ask::Call { method, path, body })
}

/// Un réglage de la Station change. `None` : cette clé n'est pas à elle ; `Some(None)` : rien à demander.
pub fn set(d: &mut Desk, mine: &str, key: &str, v: &Value) -> Option<Option<Ask>> {
    let i = match v { Value::Number(n) => *n, Value::For { value, .. } => *value, _ => 0 };
    let on = i == 1;
    if let Value::For { device: n, value, other } = v { return Some(launch(d, mine, key, *n, *value, other.as_deref())) }
    let text = if let Value::Text(t) = v { Some(t.clone()) } else { None };
    let mut put = |route: &str, field: &str, place: &str, to: Json| Some(Some(d.put(route, json!({ field: to.clone() }), place, to)));
    match key {
        "virtuel" => put("screen", "trigger", "screen.trigger", json!(TRIGGERS[i.min(2)])),
        "jeudef" => put("screen", "on_mode_change", "screen.on_mode_change", json!(FOLLOWS[i.min(1)])),
        "hdrpc" => put("screen", "hdr", "screen.hdr", json!(if on { "auto" } else { "never" })),
        "gamma" => put("screen", "hdr_desktop_gamma", "screen.hdr_desktop_gamma", json!(GAMMAS[i.min(1)])),
        "sonpc" => put("sound", "trigger", "sound.trigger", json!(TRIGGERS[i.min(2)])),
        "qualite" => put("sound", "quality", "sound.quality", json!(QUALITIES[i.min(2)])),
        "eveille" => put("awake", "session", "awake.session", json!(on)),
        "demarrer" => put("startup", "with_computer", "startup.with_computer", json!(on)),
        "inactives" => {
            let Some(m) = d.list("idle.choices").get(i).and_then(Json::as_u64) else { return Some(None) };
            Some(Some(d.put("idle", json!({ "minutes": m }), "idle.minutes", json!(m))))
        }
        "reveille" => put("wake/others", "enabled", "waking.others", json!(on)),
        "reveilpar" => {
            let by = i.checked_sub(1).and_then(|i| wakers(d).into_iter().nth(i)).map(|w| w.0);
            Some(Some(d.put("wake/by", json!({ "computer": by }), "waking.by", json!(by))))
        }
        "titres" => put("titles", "show", "titles.show", json!(on)),
        "titresinv" => put("titles", "guests", "titles.guests", json!(SEEN_BY_GUESTS[i.min(2)])),
        "partage" => put("share", "enabled", "share.enabled", json!(on)),
        "parler" => put("share", "guests_speak", "share.guests_speak", json!(on)),
        "pretok" => put("lend", "enabled", "lend.enabled", json!(on)),
        "duree" => put("lend", "duration", "lend.duration", json!(DURATIONS[i.min(3)])),
        "steam" => put("lend", "steam", "lend.steam", json!(on)),
        "prenom" => text.map_or(Some(None), |t| put("lend", "host_name", "lend.host_name", json!(t))),
        "enreg" => put("recordings", "allowed", "recordings.allowed", json!(on)),
        "gardervid" => put("recordings", "keep_days", "recordings.keep_days", json!(KEPT[i.min(3)])),
        "dossier" => text.map_or(Some(None), |t| put("recordings", "folder", "recordings.folder", json!(t))),
        "canal" => put("update", "channel", "update.channel", json!(CHANNELS[i.min(1)])),
        _ => None,
    }
}

/// Ce qui s'ouvre au début de la session d'un appareil.
fn launch(d: &Desk, mine: &str, key: &str, n: usize, value: usize, other: Option<&str>) -> Option<Ask> {
    let x = device(d, mine, n)?;
    let path = format!("apps/devices/{}", x["id"].as_str().unwrap_or(""));
    let now = &x["launch"];
    let body = |kind: &Json, target: &Json, close: bool, skip: bool| json!({ "launch": { "kind": kind, "target": target, "close_at_end": close, "skip_desktop": skip } });
    let (close, skip) = (now["close_at_end"] == true, now["skip_desktop"] == true);
    let to = match key {
        "fermer" if !now.is_null() => body(&now["kind"], &now["target"], value == 1, skip),
        "saufbureau" if !now.is_null() => body(&now["kind"], &now["target"], close, value == 1),
        "ouvrir" if value == 0 && other.is_none() => json!({ "launch": null }),
        "ouvrir" => {
            let all = catalogue(d);
            let a = match other { Some(n) => all.iter().find(|a| a["name"] == n), None => all.get(value - 1) }?;
            // La première app choisie garde ce que l'on fait d'habitude : fermée à la fin, rien au profil Bureau.
            body(&a["kind"], &a["target"], now.is_null() || close, now.is_null() || skip)
        }
        _ => return None,
    };
    call("PUT", path, Some(to))
}

/// Les apps permises pendant un prêt.
fn permit(d: &mut Desk, change: impl FnOnce(&Desk, &mut Vec<Json>)) -> Option<Ask> {
    let mut l = d.list("lend.apps").to_vec();
    change(d, &mut l);
    let asked: Vec<Json> = l.iter().map(|a| json!({ "kind": a["kind"], "target": a["target"] })).collect();
    Some(d.put("lend", json!({ "apps": asked }), "lend.apps", json!(l)))
}

/// Une action de la Station. `None` : ce nom n'est pas à elle ; `Some(None)` : rien à demander.
pub fn act(d: &mut Desk, name: &str, value: &str) -> Option<Option<Ask>> {
    let i: usize = value.parse().unwrap_or(0);
    let guest = |d: &Desk, i: usize| entered(d).nth(i).and_then(|g| g["id"].as_str()).map(String::from);
    Some(match name {
        "essai" if i == 0 => {
            d.busy = Some("essai");
            Some(Ask::TryScreen)
        }
        "essai" => call("POST", "screen/restore".into(), None),
        // Chercher une version ; l'installer est à l'app.
        "version" => {
            d.busy = Some("version");
            Some(Ask::Check)
        }
        "partager" if sharing(d).is_some() => call("DELETE", "share".into(), None),
        "nouveau" => call("POST", "share/code".into(), None),
        "accepte" | "refuse" => asking(d).and_then(|g| call("POST", format!("share/guest/{g}/{}", if name == "accepte" { "accept" } else { "refuse" }), None)),
        "sort" => guest(d, i).and_then(|g| call("DELETE", format!("share/guest/{g}"), None)),
        "role" => value.split_once('|').and_then(|(a, b)| Some((guest(d, a.parse().ok()?)?, b.parse::<usize>().ok()?))).and_then(|(who, r)| call("POST", format!("share/guest/{who}"), Some(json!({ "role": ROLES[r.min(2)] })))),
        "retapp" => permit(d, |_, l| if i < l.len() { l.remove(i); }),
        "ajapp" => permit(d, |d, l| if let Some(a) = catalogue(d).into_iter().find(|a| a["name"] == value) { l.push(a.clone()) }),
        "favori" | "montrer" => d.items("titles", "titles").iter().find(|t| t["id"] == value).and_then(|t| {
            let body = if name == "favori" { json!({ "favourite": t["favourite"] != true }) } else { json!({ "shown": t["shown"] != true }) };
            call("PUT", format!("titles/{}", escaped(value)), Some(body))
        }),
        "lire" | "telecharger" => (crate::computer::video_name(value) && !d.downloads.contains_key(value)).then(|| {
            d.downloads.insert(value.into(), Some(0.0));
            Ask::Download { name: value.into(), play: name == "lire" }
        }),
        "efface" => call("DELETE", format!("recordings/files/{}", escaped(value)), None),
        _ => return None,
    })
}

/// Une partie d'une adresse.
fn escaped(t: &str) -> String {
    t.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
