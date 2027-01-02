// Essais de NearRules.swift, lancés par run.sh. Rien ne s'affiche.

import AppKit

var failures = 0
func check(_ ok: Bool, _ what: String, line: Int = #line) {
    print(ok ? "ok   " : "ÉCHEC", what, ok ? "" : "(ligne \(line))")
    if !ok { failures += 1 }
}

MainActor.assumeIsolated {
    // Une seule fenêtre : se proposer, répondre, attendre.
    check(NearPage.now(session: false, opening: nil, offering: false, request: nil) == nil, "rien à montrer")
    check(NearPage.now(session: false, opening: "pc", offering: false, request: nil) == .waits("pc"), "l'écran se prépare : l'attente se voit")
    check(NearPage.now(session: false, opening: "pc", offering: true, request: "1") == .waits("pc"), "l'attente passe devant")
    check(NearPage.now(session: false, opening: nil, offering: true, request: "1") == .offer, "la demande attend que l'on ait fini de se proposer")
    check(NearPage.now(session: false, busy: true, opening: nil, offering: false, request: "1") == nil, "la demande attend la fin d'une saisie, d'une question ou du test Auto")
    check(NearPage.now(session: false, busy: true, opening: "pc", offering: false, request: nil) == .waits("pc"), "l'attente d'un écran, elle, se voit toujours")
    check(NearPage.now(session: false, opening: nil, offering: false, request: "1") != NearPage.now(session: false, opening: nil, offering: false, request: "2"), "une autre demande est une autre fenêtre")
    check(NearPage.now(session: true, opening: "pc", offering: true, request: "1") == nil, "en session, l'accueil ne montre rien")

    // La fenêtre se referme avec ce qu'elle montrait, et un double appui n'annule pas l'attente.
    var clock = 10.0, cancels = 0
    let memory = NearMemory<String>(gate: ListGate { clock })
    memory.sees(.asked("1"), "demande 1"); clock += 5
    memory.sees(.waits("pc"), nil); clock += 0.2
    memory.sees(.waits("pc"), nil); memory.gate.run { cancels += 1 }
    check(cancels == 0, "un second appui sur « Accepter » n'annule pas l'attente")
    clock += 0.4; memory.gate.run { cancels += 1 }
    check(cancels == 1, "ensuite, « Annuler » annule")
    // Une demande reçue pendant une saisie, montrée ensuite : un second Entrée ne l'accepte pas.
    memory.sees(nil, "demande 2"); clock += 30
    var yes = 0
    memory.sees(.asked("2"), "demande 2"); memory.gate.run { yes += 1 }
    check(yes == 0, "montrée en retard, la demande attend encore une demi-seconde")
    clock += 0.6; memory.gate.run { yes += 1 }
    check(yes == 1, "puis elle répond")
    memory.sees(.waits("pc"), nil)
    memory.sees(nil, nil)
    check(memory.page == .waits("pc") && memory.request == "demande 2", "refermée, elle garde ses mots")

    // Les commandes.
    check(NearRules.holds(display: true, shown: false, leaving: false), "avant la première image : retenues")
    check(!NearRules.holds(display: true, shown: true, leaving: false), "l'image est là : elles partent")
    check(NearRules.holds(display: true, shown: true, leaving: true), "l'écran se retire : retenues")
    check(NearRules.holds(display: true, shown: false, leaving: true), "l'image arrive pendant qu'il se retire : toujours retenues")
    check(!NearRules.holds(display: false, shown: false, leaving: false), "une session ordinaire n'est pas concernée")

    // « Toujours accepter » dit qui demandait.
    check(NearRules.asker(computer: "Atelier", device: nil) == "Atelier", "demandé de l'ordinateur")
    check(NearRules.asker(computer: "Atelier", device: "iPad de Léa") == "Atelier (iPad de Léa)", "demandé d'un appareil")

    // « Arrêter » et « Annuler » : une demi-seconde, à chaque fois qu'ils apparaissent.
    var now = 10.0, stops = 0
    let gate = ListGate { now }
    gate.show(["stop"])
    now += 0.3; gate.run { stops += 1 }
    check(stops == 0, "un appui déjà parti n'arrête rien")
    now += 0.3; gate.run { stops += 1 }
    check(stops == 1, "ensuite, il arrête")
    gate.show([]); now += 5; gate.show(["stop"]); now += 0.1; gate.run { stops += 1 }
    check(stops == 1, "revenu, il attend encore")

    // Plus personne ne regarde.
    let local = NotificationCenter(), workspace = NotificationCenter(), system = NotificationCenter()
    let mine = NSObject(), other = NSObject()
    var said: [String] = []
    var sight: NearSight? = NearSight(NearSight.mac(local: local, workspace: workspace, system: system) { $0 as AnyObject? === mine },
                                      away: { said.append($0 ? "absent" : "revenu") }, abandon: { said.append("renonce") }, end: { said.append("fin") })
    func says(_ center: NotificationCenter, _ name: Notification.Name, _ object: Any? = nil) -> [String] {
        said = []
        center.post(name: name, object: object)
        return said
    }
    let locked = Notification.Name("com.apple.screenIsLocked"), unlocked = Notification.Name("com.apple.screenIsUnlocked")
    check(says(system, locked) == ["absent", "fin"], "Mac verrouillé : il ne se propose plus, l'écran s'arrête")
    check(says(system, unlocked) == ["revenu"], "déverrouillé : il se propose de nouveau")
    check(says(workspace, NSWorkspace.sessionDidResignActiveNotification) == ["absent", "fin"], "un autre utilisateur prend le Mac")
    check(says(workspace, NSWorkspace.willSleepNotification) == ["renonce", "fin"], "le Mac s'endort : rien ne s'ouvrira au réveil")
    check(says(local, NSWindow.didMiniaturizeNotification, mine) == ["fin"], "la fenêtre de l'écran réduite")
    check(says(local, NSWindow.didMiniaturizeNotification, other) == [], "une autre fenêtre réduite n'arrête rien")
    check(says(local, NSApplication.didHideNotification) == ["fin"], "l'app cachée")
    check(says(local, NSApplication.didResignActiveNotification) == [], "une autre app devant : l'écran reste")
    sight = nil
    check(says(system, locked) == [], "parti, il n'écoute plus")

    // Le vrai canal du système, avec un nom à nous : reçu même si l'app n'est pas devant.
    let name = Notification.Name("fr.leslignesclaires.kybernow.essai.\(UUID().uuidString)")
    var heard = false
    sight = NearSight([.init(center: DistributedNotificationCenter.default(), name: name, news: .gone)], away: { _ in heard = true }, end: {})
    DistributedNotificationCenter.default().suspended = true
    DistributedNotificationCenter.default().postNotificationName(name, object: nil, userInfo: nil, deliverImmediately: false)
    let limit = Date() + 3
    RunLoop.main.add(Timer(timeInterval: 0.05, repeats: true) { _ in }, forMode: .default)
    _ = (0 ..< 60).first { _ in RunLoop.main.run(mode: .default, before: limit); return heard || Date() > limit }
    check(heard, "le verrouillage arrive tout de suite, app derrière une autre")
    _ = sight
}

print(failures == 0 ? "Écran en plus : tout passe." : "\(failures) essai(s) raté(s).")
exit(failures == 0 ? 0 : 1)
