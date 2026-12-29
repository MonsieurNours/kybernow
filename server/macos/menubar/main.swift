// KyberNow Station pour Mac : l'icône de la barre des menus (exécutable
// principal de « KyberNow Station.app », docs/icone-station.md et
// docs/station-macos.md, jalon 6). Clic : le panneau (Panel.swift) ; clic droit
// ou Ctrl + clic : le menu de macOS. Ce qui s'affiche est calculé par
// server/tray/view, le même code que sous Windows et Linux (View.swift).
//
// Autres usages du même exécutable :
//   --permissions check|request …   autorisations (Permissions.swift)
//   --check-strings                  catalogues fr/en alignés

import AppKit

final class StatusController: NSObject, NSMenuDelegate {
    private let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
    private let model = Model()
    private let panel = StationPanel()
    private let notifier = Notifier()
    private var view: JSON = [:]
    private var icon = ""
    /// Fenêtres de `kybernow-ui` ouvertes, par usage.
    private var windows: [String: pid_t] = [:]

    override init() {
        super.init()
        notifier.onOrder = { [weak self] in self?.order($0) }
        panel.onOrder = { [weak self] in self?.order($0) }
        panel.onVisible = { [weak self] visible in
            self?.model.watched = visible
            if !visible { self?.model.clearError() }
        }
        if let button = item.button {
            button.target = self
            button.action = #selector(clicked)
            button.sendAction(on: [.leftMouseDown, .rightMouseDown])
            button.setAccessibilityTitle("KyberNow Station")
        }
        showIcon("stopped")
        model.onChange = { [weak self] in self?.refresh() }
        model.start()
    }

    // MARK: Affichage

    private func refresh() {
        view = StationView.view(model.input())
        showIcon(view["icon"] as? String ?? "stopped")
        let tooltip = view["tooltip"] as? String
        if item.button?.toolTip != tooltip { item.button?.toolTip = tooltip }
        // Admin muet un instant : ses avis reviendraient comme neufs (STMAC-13).
        if model.answered { notifier.update(view["notices"] as? [JSON] ?? []) }
        if let state = view["panel"] as? JSON { panel.push(state) }
    }

    private func showIcon(_ name: String) {
        guard name != icon, let image = statusIcon(name) else { return }
        icon = name
        item.button?.image = image
    }

    @objc private func clicked() {
        let event = NSApp.currentEvent
        if event?.type == .rightMouseDown || event?.modifierFlags.contains(.control) == true { return openMenu() }
        if panel.isVisible { return panel.close() }
        if !panel.justClosed { show("home") }
    }

    func show(_ page: String) {
        guard let button = item.button else { return }
        view = StationView.view(model.input())
        panel.show(under: button, page: page, state: view["panel"] as? JSON ?? [:])
        model.refresh()
    }

    // MARK: Menu

    /// Fait au moment de l'ouvrir, et retiré ensuite : l'icône garde son clic.
    func openMenu() {
        panel.close()
        view = StationView.view(model.input())
        let menu = build(view["menu"] as? [JSON] ?? [])
        menu.delegate = self
        item.menu = menu
        item.button?.performClick(nil)
    }

    func menuDidClose(_ menu: NSMenu) {
        DispatchQueue.main.async { [weak self] in self?.item.menu = nil }
    }

    private func build(_ entries: [JSON]) -> NSMenu {
        let menu = NSMenu()
        menu.autoenablesItems = false
        for e in entries {
            if e["separator"] as? Bool == true {
                menu.addItem(.separator())
                continue
            }
            let text = e["text"] as? String ?? ""
            let line = NSMenuItem(title: text, action: nil, keyEquivalent: (e["key"] as? String) == "⌘Q" ? "q" : "")
            line.isEnabled = e["disabled"] as? Bool != true
            if let dot = e["dot"] as? String { line.image = Self.dot(on: dot == "on") }
            if let on = e["checked"] as? Bool { line.state = on ? .on : .off }
            if e["strong"] as? Bool == true {
                line.attributedTitle = NSAttributedString(string: text, attributes: [.font: NSFont.systemFont(ofSize: NSFont.menuFont(ofSize: 0).pointSize, weight: .semibold)])
            }
            if let value = e["value"] as? String { line.badge = NSMenuItemBadge(string: value) }
            if let items = e["items"] as? [JSON] {
                line.submenu = build(items)
            } else if let cmd = e["cmd"] as? JSON, line.isEnabled {
                line.representedObject = cmd
                line.target = self
                line.action = #selector(chosen(_:))
            }
            menu.addItem(line)
        }
        return menu
    }

    /// En marche : un point vert ; arrêtée : un point gris. Le texte le dit aussi.
    private static func dot(on: Bool) -> NSImage {
        NSImage(size: NSSize(width: 10, height: 10), flipped: false) { rect in
            (on ? NSColor.systemGreen : NSColor.tertiaryLabelColor).setFill()
            NSBezierPath(ovalIn: rect.insetBy(dx: 1, dy: 1)).fill()
            return true
        }
    }

    @objc private func chosen(_ sender: NSMenuItem) {
        if let cmd = sender.representedObject as? JSON { order(cmd) }
    }

    // MARK: Demandes

    /// Une demande de la personne : du panneau, du menu ou d'une notification.
    private func order(_ message: JSON) {
        if message["cmd"] == nil, let page = message["page"] as? String { return show(page) }
        let order = StationView.command(message)
        if order["admin"] is JSON { return model.ask(order) }
        switch order["system"] as? String {
        case "start": model.run("starting") { startService(Labels.admin); startService(Labels.kyber); return waitFor(.running) }
        case "stop": model.run("stopping") { stopService(Labels.kyber); return waitFor(.stopped) }
        case "restart": model.run("restarting") { restartService(Labels.kyber); restartService(Labels.admin); return waitFor(.running) }
        case "update": model.update()
        case "startup":
            let on = order["on"] as? Bool ?? true
            model.run(nil) { setStartsWithMac(on); return nil }
        case "resetPassword": model.resetPassword { [weak self] in self?.open(adminURL()) }
        case "openAdmin": leave { self.open(adminURL(order["page"] as? String ?? "")) }
        case "whatsNew": leave { self.window("update") }
        case "permissions": leave { self.window("permissions") }
        case "uninstall": leave { self.window("uninstall") }
        case "openWeb":
            let web = (view["panel"] as? JSON)?["web"] as? JSON
            leave { self.open((web?["url"] as? String).flatMap(URL.init(string:))) }
        case "openVideos": leave { self.openVideo(last: false) }
        case "openVideo": leave { self.openVideo(last: true) }
        case "copy":
            NSPasteboard.general.clearContents()
            NSPasteboard.general.setString(order["text"] as? String ?? "", forType: .string)
        case "quit": NSApp.terminate(nil)
        case "stopAndQuit":
            stopService(Labels.kyber)
            NSApp.terminate(nil)
        default: break
        }
    }

    private func leave(_ then: () -> Void) {
        panel.close()
        then()
    }

    func openAdmin() { open(adminURL()) }

    private func open(_ url: URL?) {
        if let url { NSWorkspace.shared.open(url) }
    }

    /// Le dossier des vidéos, ou la dernière : rien d'autre ne s'ouvre d'ici.
    private func openVideo(last: Bool) {
        guard let recording = model.recording, let path = recording["folder"] as? String else { return }
        let folder = URL(fileURLWithPath: path, isDirectory: true)
        let name = ((recording["last"] as? JSON)?["file"] as? String).map { ($0 as NSString).lastPathComponent }
        if last, let name, name.lowercased().hasSuffix(".mp4") {
            let file = folder.appendingPathComponent(name)
            if FileManager.default.fileExists(atPath: file.path) { return open(file) }
        }
        if FileManager.default.fileExists(atPath: folder.path) {
            open(folder)
        } else {
            alert(t("error.noVideos", ["path": folder.path]))
        }
    }

    /// Fenêtre de `kybernow-ui` (mise à jour, désinstallation, autorisations),
    /// dans sa propre session de processus : elle survit à l'arrêt de l'icône
    /// (la désinstallation arrête ce service).
    private func window(_ mode: String) {
        #if ESSAI
        NSLog("essai : fenêtre \(mode)")
        #else
        if let pid = windows[mode], kill(pid, 0) == 0 {
            NSRunningApplication(processIdentifier: pid)?.activate()
            return
        }
        let exe = Paths.exe("kybernow-ui").path
        var attr: posix_spawnattr_t?
        posix_spawnattr_init(&attr)
        posix_spawnattr_setflags(&attr, Int16(POSIX_SPAWN_SETSID))
        var pid: pid_t = 0
        let args = [exe, "--mode", mode]
        var argv: [UnsafeMutablePointer<CChar>?] = args.map { strdup($0) } + [nil]
        if posix_spawn(&pid, exe, nil, &attr, &argv, environ) == 0 {
            windows[mode] = pid
            DispatchQueue.global().async { var status: Int32 = 0; waitpid(pid, &status, 0) }
        }
        posix_spawnattr_destroy(&attr)
        argv.forEach { free($0) }
        #endif
    }
}

/// Un message quand le panneau est fermé.
func alert(_ text: String) {
    let box = NSAlert()
    box.messageText = "KyberNow Station"
    box.informativeText = text
    NSApp.activate(ignoringOtherApps: true)
    box.runModal()
}

final class AppDelegate: NSObject, NSApplicationDelegate {
    var controller: StatusController?

    func applicationDidFinishLaunching(_ notification: Notification) {
        controller = StatusController()
        // La caméra de l'appareil (docs/webcam.md) : l'extension, si l'app l'a.
        CameraExtension.shared.activate()
        #if ESSAI
        // Essais : `KYBERNOW_ESSAI_PAGE=home` ouvre le panneau tout seul, `menu` le menu.
        if let page = ProcessInfo.processInfo.environment["KYBERNOW_ESSAI_PAGE"] {
            DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) { [weak self] in
                page == "menu" ? self?.controller?.openMenu() : self?.controller?.show(page)
            }
        }
        #endif
    }

    /// Seconde ouverture (KyberNow Station dans Applications) : Admin.
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        controller?.openAdmin()
        return false
    }
}

let arguments = Array(CommandLine.arguments.dropFirst())
if arguments.first == "--permissions" {
    exit(permissionsCommand(Array(arguments.dropFirst())))
}
if arguments.first == "--check-strings" {
    exit(checkStrings() ? 0 : 1)
}
if arguments.first == "--check-instance" {
    exit(checkInstance() ? 0 : 1)
}
#if !ESSAI
// Une seule icône (Single.swift) : une copie ouverte à la main passe la main
// au service launchd de l'icône.
if !claimSingleInstance() {
    exit(0)
}
#endif

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let delegate = AppDelegate()
app.delegate = delegate
app.run()
