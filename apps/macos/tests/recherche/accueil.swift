// La recherche (⌘K) dans le vrai accueil, du clavier et du clic jusqu'à l'action. La fenêtre est
// créée, jamais montrée (pour un clic, posée loin de tous les écrans et transparente) ; ce qui ouvrirait une session est noté au lieu de s'ouvrir.
import AppKit
import KyberKit
import SwiftUI

/// Une fenêtre qui n'est à l'écran nulle part, et qui se croit active : SwiftUI donne alors le clavier au champ.
final class HiddenWindow: NSWindow {
    override var canBecomeKey: Bool { true }
    override var canBecomeMain: Bool { true }
    override var isKeyWindow: Bool { true }
    /// macOS ramènerait la fenêtre sur un écran.
    override func constrainFrameRect(_ r: NSRect, to screen: NSScreen?) -> NSRect { r }
}

@MainActor enum SearchTest {
    static let app = AppModel.shared
    static var failures = 0, opened: [String] = [], window: NSWindow!, host: NSView!

    static func expect(_ ok: Bool, _ text: String) { if !ok { failures += 1 }; print((ok ? "ok      " : "ÉCHEC   ") + text) }
    static func pause(_ ms: Int) async { try? await Task.sleep(for: .milliseconds(ms)); host.layoutSubtreeIfNeeded() }

    static func event(_ chars: String, _ code: UInt16, _ flags: NSEvent.ModifierFlags = []) -> NSEvent {
        NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: flags, timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber, context: nil, characters: chars, charactersIgnoringModifiers: chars, isARepeat: false, keyCode: code)!
    }
    @discardableResult static func commandK(_ w: NSWindow? = nil) -> Bool { (w ?? window).performKeyEquivalent(with: event("k", 40, .command)) }
    static func enter() { window.sendEvent(event("\r", 36)) }
    static func escape() { window.sendEvent(event("\u{1B}", 53)) }
    static func down() { window.sendEvent(event("\u{F701}", 125, [.function, .numericPad])) }
    static func up() { window.sendEvent(event("\u{F700}", 126, [.function, .numericPad])) }
    static func type(_ s: String) { for c in s { window.sendEvent(event(String(c), 0)) } }
    static func click(_ x: CGFloat, _ y: CGFloat) async {
        let at = host.convert(CGPoint(x: x, y: host.isFlipped ? y : host.bounds.height - y), to: nil)
        for k in [NSEvent.EventType.leftMouseDown, .leftMouseUp] {
            window.sendEvent(NSEvent.mouseEvent(with: k, location: at, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber, context: nil, eventNumber: 1, clickCount: 1, pressure: k == .leftMouseDown ? 1 : 0)!)
            await pause(60)
        }
    }
    /// Ce que lit un lecteur d'écran, par la même porte que VoiceOver, depuis un autre fil : « rôle nom ».
    static func spoken() async -> [String] {
        NSApp.accessibilitySetValue(true, forAttribute: NSAccessibility.Attribute(rawValue: "AXEnhancedUserInterface"))
        await pause(300)
        return await withCheckedContinuation { done in
            Thread.detachNewThread {
                var names: [String] = [], left = 3000
                func get(_ e: AXUIElement, _ k: String) -> CFTypeRef? { var v: CFTypeRef?; return AXUIElementCopyAttributeValue(e, k as CFString, &v) == .success ? v : nil }
                func walk(_ e: AXUIElement) {
                    guard left > 0 else { return }
                    left -= 1
                    let said = [kAXTitleAttribute, kAXDescriptionAttribute, kAXValueAttribute].compactMap { get(e, $0) as? String }.first { !$0.isEmpty }
                    if let said { names.append("\(get(e, kAXRoleAttribute) as? String ?? "?") \(said)") }
                    for c in get(e, kAXChildrenAttribute) as? [AXUIElement] ?? [] { walk(c) }
                }
                let app = AXUIElementCreateApplication(getpid())
                AXUIElementSetMessagingTimeout(app, 3)
                let windows = get(app, kAXWindowsAttribute) as? [AXUIElement] ?? []
                (windows.isEmpty ? [app] : windows).forEach(walk)
                done.resume(returning: names)
            }
        }
    }
    /// SwiftUI n'écoute la souris que dans une fenêtre que macOS connaît : loin de tous les écrans, et transparente.
    static func away(_ act: () async -> Void) async {
        func touches() -> Bool { NSScreen.screens.contains { $0.frame.intersects(window.frame) } }
        window.alphaValue = 0
        window.setFrameOrigin(NSPoint(x: (NSScreen.screens.map(\.frame.maxX).max() ?? 0) + 4000, y: (NSScreen.screens.map(\.frame.maxY).max() ?? 0) + 4000))
        guard !touches() else { return expect(false, "la fenêtre d'essai toucherait un écran : pas ouverte") }
        window.orderFrontRegardless()
        defer { window.orderOut(nil) }
        guard !touches() else { return expect(false, "la fenêtre d'essai est venue sur un écran") }
        await pause(300)
        await act()
    }
    /// Le milieu de la ligne `i` du premier groupe, accueil de 1280 × 800 : 92 du haut, champ 65, marge 6, titre 39.
    static func row(_ i: Int) -> CGPoint { CGPoint(x: 640, y: CGFloat(228 + 52 * i)) }

    static func field(_ v: NSView? = nil) -> NSTextField? {
        let v = v ?? host!
        if let f = v as? NSTextField, f.isEditable { return f }
        for s in v.subviews { if let f = field(s) { return f } }
        return nil
    }
    static var isOpen: Bool { field() != nil }
    /// Une machine chargée répond moins vite : jusqu'à trois secondes.
    static func until(_ ok: () -> Bool) async { for _ in 0..<30 where !ok() { await pause(100) } }
    static func fresh() async { if isOpen { escape(); await until { !isOpen }; await pause(200) }; commandK(); await until { isOpen }; await pause(900) }

    static func snapshot(_ name: String) {
        guard let dir = ProcessInfo.processInfo.environment["KYBERNOW_BAR_SNAPSHOTS"], let rep = host.bitmapImageRepForCachingDisplay(in: host.bounds) else { return }
        host.cacheDisplay(in: host.bounds, to: rep)
        try? rep.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: dir).appendingPathComponent("recherche-\(name)-\(LanguageChoice.effective).png"))
    }

    static func put(_ view: some View) {
        let h = NSHostingView(rootView: AnyView(view.environmentObject(app)))
        h.frame = NSRect(x: 0, y: 0, width: 1280, height: 800)
        let w = HiddenWindow(contentRect: h.frame, styleMask: [.borderless], backing: .buffered, defer: false)
        w.isReleasedWhenClosed = false
        w.contentView = h
        (window, host) = (w, h)
    }

    static func run() async {
        app.defaults.removeObject(forKey: FoundRecents.key)
        app.trialOpens = { opened.append($0) }
        app.playstation.loadDemo()
        let hosts = app.store.ordered
        guard let tower = hosts.first(where: { app.store.status[$0.id]?.online == true }), let other = hosts.first(where: { $0.id != tower.id }) else { return expect(false, "deux ordinateurs de démonstration") }
        app.selectedID = tower.id
        func game(_ id: String, _ n: String) -> GameTitle { GameTitle(id: id, name: n, origin: "steam", source: "Steam", isApp: false, cover: nil, art: nil, initials: String(n.prefix(2)), tint: 2) }
        app.titles.set(.titles([game("1", "Zéphyr d'Été"), game("2", "Quinconce")]), for: tower.id)
        app.titles.set(.titles([game("3", "Wagonnet")]), for: other.id)
        app.store.setDemoLend(LendDemo.lentView(notice: false), for: other.id)
        HomeStartup.shared.skip()
        put(HomeView())
        await pause(1500)
        snapshot("accueil")

        // ⌘K, et seulement dans la fenêtre de l'accueil.
        expect(!isOpen, "fermée au départ")
        let session = HiddenWindow(contentRect: NSRect(x: 0, y: 0, width: 400, height: 300), styleMask: [.borderless], backing: .buffered, defer: false)
        session.contentView = NSHostingView(rootView: Color.black)
        expect(!commandK(session), "⌘K dans une autre fenêtre (une session) n'est pas pris")
        await pause(400)
        expect(!isOpen, "… et n'ouvre rien")
        expect(commandK(), "⌘K à l'accueil est pris")
        await pause(150)
        enter()
        await pause(900)
        expect(isOpen && opened.isEmpty, "Entrée juste après l'ouverture : rien")
        expect(window.firstResponder is NSTextView, "le champ a le clavier")
        snapshot("vide")
        window.sendEvent(event("\t", 48))
        await pause(200)
        expect(window.firstResponder is NSTextView, "Tab ne part pas vers l'accueil")
        commandK()
        await pause(600)
        expect(!isOpen, "⌘K referme")
        await fresh()
        escape()
        await pause(600)
        expect(!isOpen && app.route == .home, "Échap referme")

        // Taper sans attendre : la surface s'ouvre encore, aucune lettre ne se perd.
        commandK()
        // Une machine chargée met parfois plus d'un instant à poser le champ : on tape dès qu'il est là.
        for _ in 0..<200 where !(window.firstResponder is NSTextView) { await pause(10) }
        for c in "zephyr quinconce" { type(String(c)); await pause(50) }
        await pause(300)
        expect(field()?.stringValue == "zephyr quinconce", "tapé pendant l'ouverture : tout y est, « \(field()?.stringValue ?? "") »")

        // Un titre, au clavier.
        await fresh()
        type("zephyr")
        enter()
        await pause(200)
        expect(opened.isEmpty, "Entrée aussitôt tapé attend la demi-seconde")
        await pause(700)
        expect(opened == ["\(tower.name) : Zéphyr d'Été"], "… puis ouvre le titre : \(opened)")
        expect(!isOpen, "… et la recherche se ferme")
        expect(app.defaults.stringArray(forKey: FoundRecents.key) == ["ti:\(tower.id.uuidString):1"], "le choix est retenu, sans son nom")

        // Les flèches : le dernier choix, puis les ordinateurs dans l'ordre de l'accueil.
        opened = []
        await fresh()
        down(); up(); down()
        await pause(300)
        snapshot("fleche")
        enter()
        await pause(900)
        let first = hosts[0]
        expect(opened == (app.answers(first) && app.store.status[first.id]?.online != false ? [first.name] : []) && app.selectedID == first.id, "flèche bas, Entrée : la ligne suivante, \(opened)")

        // Flèche haut depuis la première ligne : la dernière, amenée à l'écran.
        await fresh()
        up()
        await pause(400)
        snapshot("bas")

        // Un titre tapé puis effacé avant la demi-seconde.
        opened = []
        await fresh()
        type("quinconce"); enter(); type("zzz")
        await pause(900)
        expect(opened.isEmpty && isOpen, "la recherche a changé : l'Entrée d'avant n'ouvre rien")
        snapshot("rien")

        // Un état change ailleurs pendant la demi-seconde : l'Entrée tient tant que la ligne est la même.
        let asleep = app.store.status[other.id]
        await fresh()
        type("zephyr"); enter()
        await pause(150)
        app.store.setDemoStatus(HostStatus(online: asleep?.online == false, info: asleep?.info), for: other.id)
        await pause(900)
        expect(opened == ["\(tower.name) : Zéphyr d'Été"] && !isOpen, "un autre ordinateur change d'état : l'Entrée tient, \(opened)")
        app.store.setDemoStatus(asleep, for: other.id)
        opened = []
        await fresh()
        type("zephyr"); enter()
        await pause(300)
        app.titles.set(.titles([game("1", "Zéphyr d'Été"), game("2", "Quinconce"), game("4", "Zéphyr d'Hiver")]), for: tower.id)
        await pause(350)
        expect(opened.isEmpty && isOpen, "la liste change : la demi-seconde repart")
        await pause(700)
        expect(opened == ["\(tower.name) : Zéphyr d'Été"], "… puis la même ligne s'ouvre : \(opened)")
        opened = []
        await fresh()
        type("zephyr"); enter()
        await pause(150)
        app.titles.set(.titles([game("2", "Quinconce"), game("4", "Zéphyr d'Hiver")]), for: tower.id)
        await pause(1200)
        expect(opened.isEmpty && isOpen, "la ligne choisie n'est plus là : l'Entrée n'ouvre pas celle qui la remplace")
        app.titles.set(.titles([game("1", "Zéphyr d'Été"), game("2", "Quinconce")]), for: tower.id)

        // Le clic : le bouton de l'accueil, puis une ligne.
        escape()
        await pause(600)
        await away {
        await click(840, 64)
        await pause(900)
        expect(isOpen, "le bouton « Rechercher » ouvre la recherche")
        type("quinconce")
        await pause(100)
        await click(row(0).x, row(0).y)
        await pause(300)
        expect(opened.isEmpty && isOpen, "un clic juste après un changement : rien")
        await pause(400)
        snapshot("titre")
        let read = await spoken()
        expect(read.contains { $0.hasPrefix("AXTextField \(Ecran.link("titles.search.nom"))") } && read.contains { $0.hasPrefix("AXButton Quinconce, \(tower.name)") }, "le lecteur d'écran lit le champ et la réponse")
        if !read.contains(where: { $0.contains("Quinconce, ") }) { print(read) }
        await click(row(0).x, row(0).y)
        await pause(400)
        expect(opened == ["\(tower.name) : Quinconce"] && !isOpen, "un clic ouvre le titre : \(opened)")
        }

        // Prêté : il se voit, il ne s'ouvre pas.
        opened = []
        await fresh()
        type("wagonnet")
        await pause(700)
        snapshot("prete")
        enter()
        await away { await click(row(0).x, row(0).y) }
        await pause(400)
        expect(opened.isEmpty && isOpen && app.selectedID != other.id, "un titre d'un ordinateur prêté se voit sans s'ouvrir")
        expect(app.searchable(tower).first { $0.name == "Wagonnet" }?.opens == false, "… et dit pourquoi")

        // Une console.
        await fresh()
        type("ps5")
        await pause(700)
        enter()
        await until { !opened.isEmpty }
        expect(opened.count == 1 && opened[0].hasPrefix("console PS5"), "une console : \(opened)")
        opened = []
        app.selectedID = tower.id

        // Un ordinateur prêté : montré, pas repris.
        await fresh()
        type(other.name.lowercased())
        await pause(700)
        enter()
        await until { app.selectedID == other.id }
        expect(opened.isEmpty && app.selectedID == other.id, "un ordinateur prêté est montré, pas repris")
        app.selectedID = tower.id

        // L'ordinateur d'un ami : trouvé par son nom, ouvert seulement s'il le peut.
        app.borrowed.loadDemo("free")
        guard let friend = app.borrowed.computers.first else { return expect(false, "l'ordinateur d'un ami, de démonstration") }
        await fresh()
        type("matthieu")
        await pause(700)
        snapshot("ami")
        enter()
        await until { !opened.isEmpty }
        expect(opened == ["emprunt Matthieu"] && app.selectedID == friend.id, "l'ordinateur d'un ami s'emprunte : \(opened)")
        opened = []
        app.selectedID = tower.id

        // Il se met à s'en servir au dernier moment : « Emprunter » devient « Demander à… ».
        func verb() -> String? { app.searchable(tower).first { $0.act == .friend(friend.id) }?.verb }
        await fresh()
        type("matthieu"); enter()
        await pause(150)
        app.borrowed.setDemoState("busy", for: friend.id)
        expect(verb() == LendText.ask("Matthieu"), "occupé, il se demande : \(verb() ?? "")")
        await pause(1200)
        expect(opened.isEmpty && isOpen && app.selectedID == tower.id, "l'Entrée tenue ne demande rien à l'ami")
        app.borrowed.setDemoState("free", for: friend.id)
        await pause(700)
        await away {
            app.borrowed.setDemoState("busy", for: friend.id)
            await pause(50)
            await click(row(0).x, row(0).y)
            await pause(200)
            expect(opened.isEmpty && isOpen, "un clic juste après ce changement : rien")
            await pause(600)
            await click(row(0).x, row(0).y)
            await until { !opened.isEmpty }
            expect(opened == ["emprunt Matthieu"], "… la demi-seconde passée, il demande : \(opened)")
        }
        opened = []
        app.selectedID = tower.id
        app.borrowed.setDemoState("offline", for: friend.id)
        await fresh()
        type("pc-salon")
        await pause(700)
        enter()
        await until { app.selectedID == friend.id }
        await pause(300)
        expect(opened.isEmpty && app.selectedID == friend.id && app.borrowPassword == nil, "hors ligne, il est montré, pas emprunté")
        app.borrowed.remove(friend)
        app.selectedID = tower.id

        // Les réglages que cet ordinateur n'a pas.
        func rows(_ h: Host) -> Set<String> { Set(app.searchable(h).compactMap { if case let .setting(false, _, row) = $0.act { row } else { nil } }) }
        let before = app.store.status[tower.id]
        let old = rows(tower)
        expect(old.isDisjoint(with: ["directe", "titres", "catalogue", "titresinv", "titrespret"]) && old.isSuperset(of: ["codec", "demarrer"]), "une Station d'avant : ni connexion directe, ni jeux et apps")
        app.store.setDemoStatus(HostStatus(online: true, info: HostInfo(os: "Windows 11", adminVersion: "1", rights: .demo)), for: tower.id)
        expect(rows(tower).isSuperset(of: ["titres", "catalogue", "titresinv", "titrespret"]), "une Station à jour : ses jeux et ses apps se règlent")
        app.absentSettings[tower.id] = ("1", ["demarrer", "reveille"])
        expect(rows(tower).isDisjoint(with: ["demarrer", "reveille", "essaireveil"]), "ce que sa page n'a pas trouvé ne se propose plus")
        app.store.setDemoStatus(HostStatus(online: true, info: HostInfo(os: "Windows 11", adminVersion: "2", rights: .demo)), for: tower.id)
        expect(rows(tower).isSuperset(of: ["demarrer", "reveille"]), "… jusqu'à ce que sa Station change de version")
        app.absentSettings[tower.id] = nil
        app.store.setDemoStatus(before, for: tower.id)

        // Les actions.
        await fresh()
        type(Ecran.link("home.join").lowercased())
        await pause(700)
        enter()
        await until { app.journey.page == .join }
        await pause(600)
        expect(app.journey.page == .join, "« Rejoindre » ouvre sa page")
        commandK()
        await pause(500)
        expect(app.journey.page == .join && !opened.contains { _ in true }, "⌘K attend pendant un parcours")
        snapshot("parcours")
        app.journey.close()
        await pause(900)

        // Une question par-dessus l'accueil.
        app.updateReady = true
        await pause(600)
        commandK()
        await pause(600)
        expect(!isOpen, "⌘K attend sous une question")
        app.updateReady = false
        await pause(900)
        await fresh()
        expect(isOpen, "… et revient après")
        app.updateReady = true
        await until { !isOpen }
        expect(!isOpen, "une question ferme la recherche")
        app.updateReady = false
        await pause(900)

        // Un réglage de l'ordinateur, puis de l'app, jusqu'à sa ligne.
        await fresh()
        type("vsync")
        await pause(700)
        snapshot("reglage")
        enter()
        await until { app.route != .home }
        expect(app.route == .settings(tower.id) && app.section == .image && app.settingRow == "sync", "un réglage de l'ordinateur ouvre sa rubrique")
        put(ComputerSettings(hostID: tower.id))
        await pause(900)
        expect(app.settingRow == nil, "… et sa page prend la ligne à montrer")
        snapshot("reglage-page")
        app.route = .home
        put(HomeView())
        await pause(1200)
        await fresh()
        type(rg("setting.langue.label").lowercased())
        await pause(700)
        enter()
        await until { app.route == .app }
        expect(app.route == .app && app.settingRow == "langue", "un réglage de l'app ouvre ses réglages : \(app.route), \(app.settingRow ?? "rien")")
        put(AppSettings())
        await pause(900)
        expect(app.settingRow == nil, "… et sa page prend la ligne à montrer")
        snapshot("reglage-app")

        expect(!NSApp.windows.contains { $0.isVisible }, "aucune fenêtre ne s'est montrée")
    }
}

setbuf(stdout, nil)
MainActor.assumeIsolated {
    NSApplication.shared.setActivationPolicy(.prohibited)
    Theme.registerFonts()
    Task { @MainActor in
        await SearchTest.run()
        print(SearchTest.failures == 0 ? "Recherche : tout tient." : "Recherche : \(SearchTest.failures) échec(s).")
        exit(SearchTest.failures == 0 ? 0 : 1)
    }
    NSApplication.shared.run()
}
