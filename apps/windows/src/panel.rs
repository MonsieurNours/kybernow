//! Le panneau de l'icône près de l'horloge (docs/refonte-0.90/SYSTEME.md) : ce qu'il montre, à partir du même état que
//! le menu ([`menu::State`]). La page est celle de la Station (`server/tray/panel`), qui pose ce qu'on lui donne ; ici,
//! rien de Windows : la fenêtre est dans `ui/tray_panel.rs`.

use serde_json::{Value, json};

use crate::menu::{self, Cmd, Computer, Dot, Pick, State, Tr};

/// Une question de plus, sur sa propre page : quelqu'un se sert de l'ordinateur qu'on veut redémarrer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Confirm {
    pub id: String,
    pub title: String,
    pub text: String,
    pub yes: String,
    pub cmd: Cmd,
}

/// Le nom d'une commande et ce qu'elle porte : la page la rend telle quelle.
fn json_of(cmd: &Cmd) -> Value {
    let one = |name: &str, id: &str| json!({ "cmd": name, "id": id });
    match cmd {
        Cmd::Fullscreen(id) => one("fullscreen", id),
        Cmd::Mouse(id, mode) => json!({ "cmd": "mouse", "id": id, "value": mode }),
        Cmd::Statistics(id) => one("statistics", id),
        Cmd::Shortcuts(id) => one("shortcuts", id),
        Cmd::Recording(id) => one("recording", id),
        Cmd::Disconnect(id) => one("disconnect", id),
        Cmd::Show(id) => one("show", id),
        Cmd::KeepSound(id) => one("keepSound", id),
        Cmd::Hdr(id) => one("hdr", id),
        Cmd::Connect(id) => one("connect", id),
        Cmd::Watch(id) => one("watch", id),
        Cmd::Wake(id) => one("wake", id),
        Cmd::Retry(id) => one("retry", id),
        Cmd::TakeBack(id, now) => json!({ "cmd": "takeBack", "id": id, "now": now }),
        Cmd::Answer(id, request, yes) => json!({ "cmd": "answer", "id": id, "request": request, "yes": yes }),
        Cmd::Title(id, title) => json!({ "cmd": "title", "id": id, "title": title }),
        Cmd::Profile(id, p) => json!({ "cmd": "profile", "id": id, "value": p }),
        Cmd::Settings(id) => one("settings", id),
        Cmd::Admin(id) => one("admin", id),
        Cmd::Restart(id) => one("restart", id),
        Cmd::Update(id) => one("update", id),
        Cmd::Open => json!({ "cmd": "open" }),
        Cmd::Add => json!({ "cmd": "add" }),
        Cmd::Join => json!({ "cmd": "join" }),
        Cmd::AppSettings => json!({ "cmd": "appSettings" }),
        Cmd::CheckUpdates => json!({ "cmd": "checkUpdates" }),
        Cmd::Install => json!({ "cmd": "install" }),
        Cmd::Later => json!({ "cmd": "later" }),
        Cmd::SwitchAccount(key) => one("switchAccount", key),
        Cmd::ManageAccount(key) => one("manageAccount", key),
        Cmd::SignOutAccount(key) => one("signOut", key),
        Cmd::Quit => json!({ "cmd": "quit" }),
    }
}

/// La commande qu'un bouton de la page renvoie ; rien pour une commande inconnue.
pub fn parse(v: &Value) -> Option<Cmd> {
    let text = |k: &str| v[k].as_str().map(str::to_owned);
    let id = || text("id");
    let among = |all: [&'static str; 4]| all.into_iter().find(|x| v["value"] == **x);
    Some(match v["cmd"].as_str()? {
        "fullscreen" => Cmd::Fullscreen(id()?),
        "mouse" => Cmd::Mouse(id()?, among(["auto", "bureau", "jeu", "jeu"])?),
        "statistics" => Cmd::Statistics(id()?),
        "shortcuts" => Cmd::Shortcuts(id()?),
        "recording" => Cmd::Recording(id()?),
        "disconnect" => Cmd::Disconnect(id()?),
        "show" => Cmd::Show(id()?),
        "keepSound" => Cmd::KeepSound(id()?),
        "hdr" => Cmd::Hdr(id()?),
        "connect" => Cmd::Connect(id()?),
        "watch" => Cmd::Watch(id()?),
        "wake" => Cmd::Wake(id()?),
        "retry" => Cmd::Retry(id()?),
        "takeBack" => Cmd::TakeBack(id()?, v["now"] == true),
        "answer" => Cmd::Answer(id()?, text("request")?, v["yes"] == true),
        "title" => Cmd::Title(id()?, text("title")?),
        "profile" => Cmd::Profile(id()?, among(menu::PROFILES)?),
        "settings" => Cmd::Settings(id()?),
        "admin" => Cmd::Admin(id()?),
        "restart" => Cmd::Restart(id()?),
        "update" => Cmd::Update(id()?),
        "open" => Cmd::Open,
        "add" => Cmd::Add,
        "join" => Cmd::Join,
        "appSettings" => Cmd::AppSettings,
        "checkUpdates" => Cmd::CheckUpdates,
        "install" => Cmd::Install,
        "later" => Cmd::Later,
        "switchAccount" => Cmd::SwitchAccount(id()?),
        "manageAccount" => Cmd::ManageAccount(id()?),
        "signOut" => Cmd::SignOutAccount(id()?),
        "quit" => Cmd::Quit,
        _ => return None,
    })
}

/// Le panneau se ferme derrière une commande qui montre autre chose ; il reste pour ce qui se lit ici.
pub fn closes(cmd: &Cmd) -> bool {
    !matches!(
        cmd,
        Cmd::Fullscreen(_)
            | Cmd::Mouse(..)
            | Cmd::KeepSound(_)
            | Cmd::Hdr(_)
            | Cmd::Recording(_)
            | Cmd::Disconnect(_)
            | Cmd::Wake(_)
            | Cmd::Retry(_)
            | Cmd::TakeBack(..)
            | Cmd::Answer(..)
            | Cmd::Profile(..)
            | Cmd::Restart(_)
            | Cmd::Update(_)
            | Cmd::CheckUpdates
            | Cmd::Later
    )
}

fn button(kind: &str, text: String, cmd: &Cmd) -> Value {
    json!({ "kind": kind, "text": text, "cmd": json_of(cmd) })
}

fn row(icon: &str, text: String, cmd: Value) -> Value {
    json!({ "icon": icon, "text": text, "cmd": cmd })
}

fn page(name: &str) -> Value {
    json!({ "page": name })
}

/// La page d'un ordinateur.
fn computer_page(id: &str) -> String {
    format!("c.{id}")
}

fn dot_name(d: Dot) -> &'static str {
    match d {
        Dot::Ok => "",
        Dot::Warn => "half",
        Dot::Bad | Dot::Faint => "off",
    }
}

/// Un ordinateur de la liste : son image, son état, une commande.
fn computer(s: &State, c: &Computer, first: bool, tr: Tr) -> Value {
    let link = |k: &str| tr(&format!("linkMenu.{k}"), &[]);
    let pick = menu::pick(s, c);
    let (seen, dot) = menu::status(c);
    let text = match (&c.lent, c.waking && c.online != Some(true)) {
        (Some(l), _) if c.online == Some(true) => menu::lent_text(l, tr),
        (_, true) => c.waking_by.as_ref().map_or_else(|| link("waking"), |by| tr("linkMenu.requestSentBy", &[("n", by)])),
        _ => tr(&format!("tray.{}", seen.code()), &[]),
    };
    let kind = if first { "primary" } else { "plain" };
    let still = |text: String| json!({ "kind": "plain", "text": text, "disabled": true, "cmd": {} });
    let watching = c.watch.as_ref().filter(|w| w.only);
    let act = match pick {
        Pick::Connect(_) if s.connecting.contains(&c.id) => still(link("connecting")),
        Pick::Show => button("plain", link("show"), &Cmd::Show(c.id.clone())),
        Pick::TakeBack(now) => button("plain", link("takeBack"), &Cmd::TakeBack(c.id.clone(), now)),
        Pick::Wake => button("plain", link("wake"), &Cmd::Wake(c.id.clone())),
        Pick::Waking => still(link("waking")),
        Pick::Retry => button("plain", tr("tray.retry", &[]), &Cmd::Retry(c.id.clone())),
        Pick::Busy => still(match c.station.as_ref().and_then(|st| st.busy) {
            Some(menu::Busy::Updating) => tr("tray.updating_short", &[]),
            _ => tr("tray.restarting_short", &[]),
        }),
        Pick::Connect(free) => match (watching, free) {
            (Some(w), true) => button(kind, w.word.clone(), &Cmd::Watch(c.id.clone())),
            (Some(w), false) => still(w.word.clone()),
            (None, true) => button(kind, link("connect"), &Cmd::Connect(c.id.clone())),
            (None, false) => still(link("connect")),
        },
    };
    json!({
        "name": c.name,
        "label": format!("{}, {}", c.name, link("computerSettings")),
        "text": text,
        "dot": dot_name(dot),
        "image": c.picture,
        "off": c.online == Some(false) && !c.waking,
        "cmd": page(&computer_page(&c.id)),
        "button": act,
    })
}

/// « Deux en ligne, un hors ligne ».
fn count_text(on: usize, off: usize, tr: Tr) -> String {
    let number = |n: usize| if (1..=9).contains(&n) { tr(&format!("tray.numbers.{n}"), &[]) } else { n.to_string() };
    let part = |key: &str, n: usize| (n > 0).then(|| tr(key, &[("count", &number(n))]));
    let text = [part("tray.count_on", on), part("tray.count_off", off)].into_iter().flatten().collect::<Vec<_>>().join(", ");
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// Tout ce que la page peut montrer, textes compris. `ask` : une confirmation en attente.
pub fn view(s: &State, ask: Option<&Confirm>, tr: Tr) -> Value {
    let link = |k: &str| tr(&format!("linkMenu.{k}"), &[]);
    let session = s.active_session();
    let online = s.computers.iter().filter(|c| c.online == Some(true)).count();

    // ── En tête ───────────────────────────────────────────────────────────
    let head = match session {
        Some(x) => json!({ "title": menu::session_title(x, tr), "text": menu::measures(x, tr), "mono": true }),
        None if !s.asks.is_empty() => json!({ "title": tr("status.aRequestIsWaitingFor", &[]), "text": count_text(online, s.computers.len() - online, tr) }),
        None if s.computers.is_empty() => json!({ "title": tr("tray.no_computer", &[]), "text": tr("tray.no_computer_text", &[]) }),
        None if online == 0 && s.computers.iter().all(|c| c.online == Some(false)) => json!({ "title": link("noComputerOnline"), "text": link("checkYourNetworkOrWake") }),
        None => json!({ "title": link("yourComputers"), "text": count_text(online, s.computers.len() - online, tr) }),
    };
    let mut blocks = Vec::new();
    if let Some(v) = &s.app_update {
        blocks.push(json!({
            "title": tr("linkMenu.kybernowLinkIsReady", &[("version", v)]),
            "text": link("itInstallsInOneClick"),
            "buttons": [button("primary", tr("notification.update", &[]), &Cmd::Install), button("bare", tr("notification.later", &[]), &Cmd::Later)],
        }));
    }
    for a in &s.asks {
        let answer = |yes: bool| Cmd::Answer(a.computer.clone(), a.request.clone(), yes);
        blocks.push(json!({
            "title": a.title,
            "text": a.text,
            "buttons": [button("primary", tr("request.accept", &[]), &answer(true)), button("plain", tr("request.decline", &[]), &answer(false))],
        }));
    }

    // ── Les ordinateurs, puis les derniers titres ─────────────────────────
    let own = session.filter(|x| menu::own(x)).map(|x| x.id.as_str());
    // Une seule commande pleine, celle qu'on vient chercher : aucune quand le panneau dit autre chose d'abord.
    let lent = s.computers.iter().any(|c| c.lent.is_some());
    let mut first = session.is_none() && s.app_update.is_none() && s.asks.is_empty() && !lent;
    let computers: Vec<Value> = s
        .computers
        .iter()
        .filter(|c| own != Some(c.id.as_str()))
        .map(|c| {
            let main = first && matches!(menu::pick(s, c), Pick::Connect(true));
            first &= !main;
            computer(s, c, main, tr)
        })
        .collect();
    let recents: Vec<Value> = s
        .recents
        .iter()
        .map(|r| json!({ "name": r.name, "hint": format!("{}, {}", r.name, tr("linkMenu.on", &[("n", &r.on)])), "image": r.image, "initials": r.initials, "tint": r.tint, "cmd": json_of(&Cmd::Title(r.computer.clone(), r.title.clone())) }))
        .collect();
    let mut last = Vec::new();
    // Un invité et un ami ont leurs commandes dans la barre de session, et dans le menu du clic droit.
    if session.is_some_and(menu::own) {
        last.push(row("menuClavier", link("sessionControls"), page("session")));
    }
    let mut open = row("home", link("openKybernowLink"), json_of(&Cmd::Open));
    open["outside"] = json!(true);
    last.extend([open, row("plus", link("addOrJoin"), page("add")), row("accounts", link("accountSettingsQuit"), page("more"))]);

    let mut home = json!({ "head": head, "blocks": blocks, "computers": computers, "groups": [last] });
    if let Some(x) = session {
        home["picture"] = json!({ "image": x.picture, "recorded": x.recorded });
        home["actions"] = json!([button("primary", link("show"), &Cmd::Show(x.id.clone())), button("plain", menu::leave(x, tr), &Cmd::Disconnect(x.id.clone()))]);
    } else if !recents.is_empty() && online > 0 && s.app_update.is_none() && s.asks.is_empty() {
        home["titles"] = json!({ "title": link("recentGamesAndApps"), "items": recents });
    }

    // ── Second niveau ─────────────────────────────────────────────────────
    let mut pages = serde_json::Map::new();
    if let Some(x) = session {
        pages.insert("session".into(), controls(s, x, tr));
    }
    for c in &s.computers {
        pages.insert(computer_page(&c.id), of_computer(c, tr));
    }
    let with_note = |mut r: Value, note: String| {
        r["note"] = json!(note);
        r
    };
    pages.insert(
        "add".into(),
        json!({ "title": link("addOrJoin"), "groups": [[
            with_note(row("plus", link("addAComputerOrA"), json_of(&Cmd::Add)), link("onThisNetworkByAccount")),
            with_note(row("code", link("joinWithACode"), json_of(&Cmd::Join)), link("aShareOrAComputer")),
        ]] }),
    );
    let mut groups: Vec<Value> = s
        .accounts
        .iter()
        .map(|a| {
            let mut manage = row("navigateur", link("manageAccount"), json_of(&Cmd::ManageAccount(a.key.clone())));
            manage["outside"] = json!(true);
            json!([row("accounts", tr("linkMenu.switchAccount", &[]), json_of(&Cmd::SwitchAccount(a.key.clone()))), manage, row("sso", link("signOut"), json_of(&Cmd::SignOutAccount(a.key.clone())))])
        })
        .collect();
    let mut settings = row("reglages", link("appSettings"), json_of(&Cmd::AppSettings));
    settings["outside"] = json!(true);
    groups.push(json!([settings, row("update", link("checkForUpdates"), json_of(&Cmd::CheckUpdates))]));
    let mut quit = row("fin", link("quitKybernowLink"), json_of(&Cmd::Quit));
    if !s.sessions.is_empty() {
        quit["note"] = json!(link("sessionsInProgressWillEnd"));
    }
    groups.push(json!([quit]));
    // Un seul compte : la page porte son nom ; plusieurs : ils se suivent, chacun sous ses trois lignes.
    let more = match s.accounts.as_slice() {
        [one] => tr("linkMenu.account", &[("personne", &one.name)]),
        _ => link("accountSettingsQuit"),
    };
    let names: Vec<&str> = if s.accounts.len() > 1 { s.accounts.iter().map(|a| a.name.as_str()).collect() } else { Vec::new() };
    pages.insert("more".into(), json!({ "title": more, "groups": groups, "headings": names }));

    let mut asks = serde_json::Map::new();
    if let Some(a) = ask {
        asks.insert("q.confirm".into(), json!({ "title": a.title, "text": a.text, "ok": a.yes, "cmd": json_of(&a.cmd), "parent": computer_page(&a.id) }));
    }
    json!({ "home": home, "pages": pages, "asks": asks })
}

/// « Commandes de la session ».
fn controls(s: &State, x: &menu::Session, tr: Tr) -> Value {
    let link = |k: &str| tr(&format!("linkMenu.{k}"), &[]);
    let id = &x.id;
    let toggle = |icon: &str, text: String, on: bool, cmd: Cmd| json!({ "icon": icon, "text": text, "on": on, "cmd": json_of(&cmd) });
    let mut fields = Vec::new();
    if !menu::as_display(x) && x.guest.is_none_or(crate::sharing::has_keyboard_mouse) {
        let modes = [("auto", "0"), ("bureau", "1"), ("jeu", "2")];
        let options: Vec<Value> = modes.iter().map(|(m, n)| json!({ "text": link(&format!("mouseChoices.{n}")), "on": x.mouse == *m, "cmd": json_of(&Cmd::Mouse(id.clone(), m)) })).collect();
        fields.push(json!({ "label": link("mouse"), "options": options }));
    }
    let mut on = Vec::new();
    if !x.multi {
        on.push(toggle("plein", link("fullScreen"), x.fullscreen, Cmd::Fullscreen(id.clone())));
    }
    if let Some(hdr) = x.hdr {
        on.push(toggle("ecran", link("hdr"), hdr, Cmd::Hdr(id.clone())));
    }
    if s.sessions.len() >= 2 {
        on.push(toggle("sound", link("keepSound"), x.keep_sound, Cmd::KeepSound(id.clone())));
    }
    let mut more = if menu::as_display(x) { Vec::new() } else { vec![row("stats", link("statistics"), json_of(&Cmd::Statistics(id.clone()))), row("menuClavier", s.shortcuts.clone(), json_of(&Cmd::Shortcuts(id.clone())))] };
    if let Some((text, enabled)) = x.recording.as_ref().filter(|_| menu::own(x)) {
        let mut r = row("rec", text.clone(), json_of(&Cmd::Recording(id.clone())));
        r["disabled"] = json!(!enabled);
        r["alert"] = json!(x.recorded.is_some());
        more.push(r);
    }
    let groups: Vec<Vec<Value>> = [on, more].into_iter().filter(|g| !g.is_empty()).collect();
    json!({ "title": link("sessionControls"), "fields": fields, "groups": groups })
}

/// La page d'un ordinateur : son profil, ses réglages, sa Station.
fn of_computer(c: &Computer, tr: Tr) -> Value {
    let link = |k: &str| tr(&format!("linkMenu.{k}"), &[]);
    let options: Vec<Value> = menu::PROFILES
        .iter()
        .enumerate()
        .map(|(i, p)| json!({ "text": link(&format!("profils.{i}")), "on": !c.custom && c.profile == *p, "cmd": json_of(&Cmd::Profile(c.id.clone(), p)) }))
        .collect();
    let fields = if c.watch.as_ref().is_some_and(|w| w.only) { Vec::new() } else { vec![json!({ "label": link("profile"), "options": options })] };
    let mut open = row("reglages", link("computerSettings"), json_of(&Cmd::Settings(c.id.clone())));
    open["outside"] = json!(true);
    let mut groups = vec![vec![open]];
    let reach = menu::reach(c);
    if reach.admin {
        let mut admin = row("security", link("openAdmin"), json_of(&Cmd::Admin(c.id.clone())));
        admin["outside"] = json!(true);
        groups[0].push(admin);
    }
    if let Some(st) = &c.station {
        let mut heavy = Vec::new();
        let busy = |text: String, icon: &str| json!({ "icon": icon, "text": text, "cmd": {}, "disabled": true });
        match st.busy {
            Some(menu::Busy::Restarting) => heavy.push(busy(tr("tray.restarting", &[]), "update")),
            Some(menu::Busy::Updating) => heavy.push(busy(tr("tray.updating", &[]), "telecharger")),
            None => {
                if reach.restart {
                    heavy.push(row("update", link("restartTheStation"), json_of(&Cmd::Restart(c.id.clone()))));
                }
                if let Some(v) = st.update.as_ref().filter(|_| reach.update) {
                    heavy.push(row("telecharger", tr("linkMenu.updateTheStation", &[("version", v)]), json_of(&Cmd::Update(c.id.clone()))));
                }
            }
        }
        if !heavy.is_empty() {
            groups.push(heavy);
        }
    }
    json!({ "title": c.name, "fields": fields, "groups": groups })
}

/// Les textes que la page prend telle quelle.
pub fn words(tr: Tr) -> Value {
    json!({ "product": "link", "back": tr("page.back", &[]), "cancel": tr("linuxDownload.cancel", &[]), "copied": tr("linuxDownload.copied", &[]) })
}

#[cfg(test)]
mod vitrine;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{Account, Ask, Lent, Recent, Session, Station};
    use kybernow_core::i18n::{Catalog, Lang};

    static APP: Catalog = Catalog::new(include_str!("i18n/fr.json"), include_str!("i18n/en.json"));

    /// Un texte manquant reste sa clé : aucun ne doit passer.
    fn tr(key: &str, params: &[(&str, &str)]) -> String {
        let text = if menu::screen_key(key) { crate::screens::text(Lang::Fr, key, params) } else { crate::text::fill(&APP.tr(Lang::Fr, key, &[]), params, true) };
        assert_ne!(text, key, "texte manquant");
        text
    }

    fn pc(id: &str) -> Computer {
        Computer { id: id.into(), name: format!("PC {id}"), online: Some(true), profile: "jeu".into(), station: Some(Station { busy: None, update: Some("0.91.0".into()) }), ..Default::default() }
    }

    fn cmds(v: &Value, out: &mut Vec<Value>) {
        match v {
            Value::Object(o) => {
                if o.get("cmd").is_some_and(Value::is_string) {
                    out.push(v.clone());
                }
                o.values().for_each(|x| cmds(x, out));
            }
            Value::Array(a) => a.iter().for_each(|x| cmds(x, out)),
            _ => {}
        }
    }

    /// Toute commande que la page peut renvoyer se relit, et redonne la même.
    fn round(v: &Value) {
        let mut all = Vec::new();
        cmds(v, &mut all);
        assert!(!all.is_empty());
        for c in all {
            let parsed = parse(&c).unwrap_or_else(|| panic!("commande inconnue : {c}"));
            assert_eq!(json_of(&parsed), c);
        }
    }

    #[test]
    fn au_repos() {
        let s = State {
            computers: vec![pc("a"), Computer { online: Some(false), can_wake: true, ..pc("b") }],
            recents: vec![Recent { computer: "a".into(), on: "PC a".into(), title: "steam-1".into(), name: "Cap".into(), ..Default::default() }],
            accounts: vec![Account { key: "k".into(), name: "Camille".into() }],
            ..Default::default()
        };
        let v = view(&s, None, &tr);
        round(&v);
        assert_eq!(v["home"]["head"]["title"], "Vos ordinateurs");
        assert_eq!(v["home"]["head"]["text"], "Un en ligne, un hors ligne");
        // Une seule commande pleine : le premier ordinateur joignable.
        assert_eq!((&v["home"]["computers"][0]["button"]["kind"], &v["home"]["computers"][1]["button"]["text"]), (&json!("primary"), &json!("Réveiller")));
        assert_eq!(v["home"]["computers"][1]["off"], true);
        assert_eq!(v["home"]["titles"]["items"][0]["hint"], "Cap, Sur PC a");
        assert_eq!(v["pages"]["more"]["title"], "Compte\u{202f}: Camille");
        assert_eq!(v["pages"]["c.a"]["groups"][1][1]["text"], "Mettre à jour la Station (0.91.0)");
        // Éteint : ni Admin, ni sa Station.
        assert_eq!(v["pages"]["c.b"]["groups"].as_array().unwrap().len(), 1);
        assert!(v["home"].get("picture").is_none());
    }

    #[test]
    fn en_session() {
        let x = Session { id: "a".into(), name: "PC a".into(), latency_ms: Some(11.6), fps: Some(60), mbps: Some(80), mouse: "jeu".into(), fullscreen: true, recording: Some(("Arrêter l'enregistrement (02:14)".into(), true)), recorded: Some(134), ..Default::default() };
        let s = State { sessions: vec![x.clone()], active: Some("a".into()), computers: vec![pc("a"), pc("b")], shortcuts: "Raccourcis".into(), ..Default::default() };
        let v = view(&s, None, &tr);
        round(&v);
        assert_eq!((&v["home"]["head"]["title"], &v["home"]["head"]["text"]), (&json!("En session sur PC a"), &json!("11,6 ms · 60 i/s · 80 Mbit/s")));
        assert_eq!(v["home"]["picture"]["recorded"], 134);
        // Son ordinateur est en tête, pas dans la liste ; rien d'autre n'est plein que « Afficher ».
        assert_eq!(v["home"]["computers"].as_array().unwrap().len(), 1);
        assert_eq!(v["home"]["computers"][0]["button"]["kind"], "plain");
        assert_eq!(v["pages"]["session"]["fields"][0]["options"][2]["on"], true);
        assert!(v["home"].get("titles").is_none());
        // Invité : son rôle, « Quitter le partage », et tous les ordinateurs dans la liste.
        let guest = Session { id: "g".into(), guest: Some(kybernow_core::share::ShareRole::Spectator), mbps: None, recording: None, recorded: None, ..x.clone() };
        let v = view(&State { sessions: vec![guest], ..s.clone() }, None, &tr);
        assert_eq!(v["home"]["actions"][1]["text"], "Quitter le partage");
        assert_eq!(v["home"]["computers"].as_array().unwrap().len(), 2);
        assert!(v["pages"]["session"]["fields"].as_array().unwrap().is_empty());
        // Emprunt : le temps qui reste.
        let lent = Session { borrow: Some(menu::Borrow { host: "Camille".into(), left: Some("1 h 20 min".into()) }), ..x };
        let v = view(&State { sessions: vec![lent], ..s }, None, &tr);
        assert_eq!((&v["home"]["head"]["title"], &v["home"]["head"]["text"]), (&json!("Prêté par Camille"), &json!("Encore 1 h 20 min · 11,6 ms · 60 i/s")));
        assert_eq!(v["home"]["actions"][1]["text"], "Rendre l’ordinateur");
    }

    #[test]
    fn prete_demande_et_confirmation() {
        let lent = Computer { lent: Some(Lent { name: "Sam".into(), until: Some("22:00".into()), ending: false }), ..pc("a") };
        let s = State {
            computers: vec![lent],
            asks: vec![Ask { computer: "a".into(), request: "7".into(), title: "Sam veut emprunter l’ordinateur".into(), text: "Jusqu’à 22:00".into() }],
            app_update: Some("0.91.0".into()),
            ..Default::default()
        };
        let ask = Confirm { id: "a".into(), title: "Redémarrer ?".into(), text: "Tablette est connecté.".into(), yes: "Redémarrer quand même".into(), cmd: Cmd::Restart("a".into()) };
        let v = view(&s, Some(&ask), &tr);
        round(&v);
        assert_eq!(v["home"]["computers"][0]["text"], "Prêté à Sam jusqu’à 22:00");
        assert_eq!(v["home"]["computers"][0]["button"]["cmd"], json!({ "cmd": "takeBack", "id": "a", "now": false }));
        assert_eq!(v["home"]["blocks"].as_array().unwrap().len(), 2);
        assert_eq!(v["asks"]["q.confirm"]["parent"], "c.a");
        assert!(parse(&json!({ "cmd": "profile", "id": "a", "value": "autre" })).is_none() && parse(&json!({ "cmd": "rien" })).is_none());
    }

    #[test]
    fn rien_encore() {
        let v = view(&State::default(), None, &tr);
        assert_eq!(v["home"]["head"]["title"], "Aucun ordinateur");
        let off = view(&State { computers: vec![Computer { online: Some(false), ..pc("a") }], ..Default::default() }, None, &tr);
        assert_eq!(off["home"]["head"]["title"], "Aucun ordinateur en ligne");
    }
}
