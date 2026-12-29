#if DEBUG
import AppKit
import KyberKit

/// L'app d'essai se conduit de l'extérieur (`scripts/essai-geste.sh`), pour
/// l'éprouver sans prendre la souris ni le clavier du Mac : des clics, des
/// touches et des mouvements, posés dans sa propre file d'événements. Debug et
/// identité d'essai seulement ; jamais dans une app livrée.
@MainActor
enum TrialRemote {
    static let name = Notification.Name("fr.leslignesclaires.kybernow.essai.geste")
    private static var observer: NSObjectProtocol?

    static func start(_ app: AppModel) {
        guard AppSpace.isTrial, observer == nil else { return }
        observer = DistributedNotificationCenter.default().addObserver(forName: name, object: nil, queue: .main) { note in
            guard let line = note.object as? String else { return }
            MainActor.assumeIsolated { run(line, app) }
        }
    }

    private static func run(_ line: String, _ app: AppModel) {
        let words = line.split(separator: " ").map(String.init)
        guard let verb = words.first else { return }
        let numbers = words.dropFirst().compactMap(Double.init)
        switch verb {
        case "ouvre": // le premier ordinateur, ou celui de ce nom
            let wanted = words.dropFirst().joined(separator: " ")
            if let host = app.store.ordered.first(where: { wanted.isEmpty || $0.name == wanted }) { app.connect(host) }
        case "clic" where numbers.count == 2: mouse(numbers[0], numbers[1], click: true)
        case "souris" where numbers.count == 2: mouse(numbers[0], numbers[1], click: false)
        case "touche" where !numbers.isEmpty: key(UInt16(numbers[0]), words.last ?? "")
        case "clavier": app.sessions.commandTarget?.toggleBar() // ⌃⌥⌘B
        case "ordi": app.sessions.commandTarget?.toggleComputerPanel() // ⌃⌥⌘O
        case "barre": app.sessions.commandTarget?.setBar(words.last != "non")
        case "fin": app.sessions.commandTarget?.end()
        case "panneau": // image, sound, controls, share, computer, state, end ; « non » referme
            let part = words.count > 1 ? SessionBarPart(rawValue: words[1]) : nil
            if let s = app.sessions.commandTarget { if let part { s.openPanel(part) } else { s.closePanel() } }
        case "pastille": app.sessions.commandTarget?.edit { $0.menu = words.count > 1 && words[1] == "non" ? .bar : .button }
        case "manette": if words.count > 1 { app.sessions.commandTarget?.trialPad(words[1]) }
        case "etat": if words.count > 1 { (app.sessions.commandTarget ?? app.sessions.all.first)?.trial(words[1]) }
        case "console": // jouer, barre [non], panneau <nom>, etat <nom>, manette <touche>
            app.playstation.trial(Array(words.dropFirst()), app)
        case "raccourcis": app.sessions.commandTarget?.toggleShortcuts()
        case "onglet": if words.count > 1, let tab = SharingFacts.Tab(rawValue: words[1]) { app.sessions.commandTarget?.change(.tab(tab)) }
        case "cache": NSApp.hide(nil)
        case "montre": NSApp.unhideWithoutActivation()
        case "plein": window?.toggleFullScreen(nil)
        case "taille" where numbers.count == 2: window?.setContentSize(NSSize(width: numbers[0], height: numbers[1]))
        case "dessus": window?.orderFrontRegardless() // visible, sans prendre le clavier
        case "devant": NSApp.activate(ignoringOtherApps: true); window?.makeKeyAndOrderFront(nil)
        default: break
        }
    }

    /// La fenêtre la plus grande : l'accueil ou la session.
    private static var window: NSWindow? {
        NSApp.windows.filter { $0.isVisible && $0.canBecomeMain }.max { $0.frame.width * $0.frame.height < $1.frame.width * $1.frame.height }
    }

    /// En points depuis le coin haut gauche de la fenêtre, comme une capture.
    private static func mouse(_ x: Double, _ y: Double, click: Bool) {
        guard let w = window else { return }
        let at = NSPoint(x: x, y: w.frame.height - y)
        let kinds: [NSEvent.EventType] = click ? [.mouseMoved, .leftMouseDown, .leftMouseUp] : [.mouseMoved]
        for (i, kind) in kinds.enumerated() {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.06 * Double(i)) {
                guard let e = NSEvent.mouseEvent(with: kind, location: at, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
                                                 windowNumber: w.windowNumber, context: nil, eventNumber: i, clickCount: click ? 1 : 0,
                                                 pressure: kind == .leftMouseDown ? 1 : 0) else { return }
                NSApp.postEvent(e, atStart: false)
            }
        }
    }

    private static func key(_ code: UInt16, _ letters: String) {
        guard let w = window else { return }
        let text = Double(letters) == nil ? letters : ["36": "\r", "48": "\t", "49": " ", "53": "\u{1b}"][letters] ?? ""
        for down in [true, false] {
            guard let e = NSEvent.keyEvent(with: down ? .keyDown : .keyUp, location: .zero, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
                                           windowNumber: w.windowNumber, context: nil, characters: text, charactersIgnoringModifiers: text,
                                           isARepeat: false, keyCode: code) else { return }
            NSApp.postEvent(e, atStart: false)
        }
    }
}
#endif
