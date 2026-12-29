// Le panneau sous l'icône : une fenêtre transparente avec une vue web qui
// affiche server/tray/panel, la même page que sous Windows et Linux. La page
// dessine la surface, son ombre et son ouverture depuis l'icône.
//
// La vue web n'est créée qu'à la première ouverture et rendue deux minutes
// après la fermeture : au repos, l'icône ne garde que son image.

import AppKit
import WebKit

/// Reçoit le clavier sans faire passer KyberNow Station au premier plan.
private final class KeyPanel: NSPanel {
    override var canBecomeKey: Bool { true }
}

/// Les fichiers du panneau, et eux seuls (Contents/Resources/panel).
private final class PanelFiles: NSObject, WKURLSchemeHandler {
    static let types = ["html": "text/html", "css": "text/css", "js": "text/javascript", "woff2": "font/woff2"]
    static let files: Set<String> = ["index.html", "panel.css", "panel.js", "kybernow.css", "symboles.js", "mouvement.js", "archivo.woff2", "martian.woff2"]

    func webView(_ webView: WKWebView, start task: WKURLSchemeTask) {
        guard let url = task.request.url else { return }
        let name = url.lastPathComponent.isEmpty || url.path == "/" ? "index.html" : url.lastPathComponent
        guard Self.files.contains(name), let folder = Bundle.main.resourceURL?.appendingPathComponent("panel"),
              let data = try? Data(contentsOf: folder.appendingPathComponent(name)) else {
            task.didFailWithError(URLError(.fileDoesNotExist))
            return
        }
        let type = Self.types[(name as NSString).pathExtension] ?? "application/octet-stream"
        let headers = ["Content-Type": type.hasPrefix("text") ? "\(type); charset=utf-8" : type, "Content-Length": "\(data.count)"]
        guard let response = HTTPURLResponse(url: url, statusCode: 200, httpVersion: "HTTP/1.1", headerFields: headers) else { return }
        task.didReceive(response)
        task.didReceive(data)
        task.didFinish()
    }

    func webView(_ webView: WKWebView, stop task: WKURLSchemeTask) {}
}

final class StationPanel: NSObject, WKScriptMessageHandler, WKNavigationDelegate, NSWindowDelegate {
    /// Autour de la surface : la place de son ombre (panel.css, « .mac »).
    private static let side: CGFloat = 60
    private static let top: CGFloat = 7
    private static let below: CGFloat = 72
    private static let width: CGFloat = 392
    private static let keepAlive: TimeInterval = 120

    private let window: KeyPanel
    private var web: WKWebView?
    private var ready = false
    private var pending: (JSON, String)?
    private var opened = false
    private var height: CGFloat = 320
    private var anchor = NSRect.zero
    private var outside: Any?
    private var release: Timer?
    private var hiddenAt = Date.distantPast

    /// Une demande de la page (`StationView.command`).
    var onOrder: ((JSON) -> Void)?
    /// Ouvert ou fermé.
    var onVisible: ((Bool) -> Void)?

    override init() {
        window = KeyPanel(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: true)
        super.init()
        window.title = "KyberNow Station"
        window.isOpaque = false
        window.backgroundColor = .clear
        window.hasShadow = false
        window.level = .popUpMenu
        window.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .transient]
        window.isReleasedWhenClosed = false
        window.delegate = self
    }

    var isVisible: Bool { window.isVisible }

    /// Fermé à l'instant par le clic même qui voudrait le rouvrir.
    var justClosed: Bool { Date().timeIntervalSince(hiddenAt) < 0.3 }

    // MARK: Ouvrir, fermer

    func show(under button: NSStatusBarButton, page: String, state: JSON) {
        release?.invalidate()
        if !window.isVisible, let bar = button.window {
            anchor = bar.convertToScreen(button.convert(button.bounds, to: nil))
            height = 320
            place()
        }
        if web == nil { build() }
        window.makeKeyAndOrderFront(nil)
        if let web { window.makeFirstResponder(web) }
        // Un clic dans une autre app, ou sur la barre des menus.
        if outside == nil {
            outside = NSEvent.addGlobalMonitorForEvents(matching: [.leftMouseDown, .rightMouseDown]) { [weak self] _ in self?.close() }
        }
        onVisible?(true)
        reveal(state, page)
    }

    func push(_ state: JSON) {
        if window.isVisible, opened { run("kn.state(\(jsonText(state)))") }
    }

    func close() {
        guard window.isVisible else { return }
        hiddenAt = Date()
        if ready, opened { run("kn.close()") } else { hide() }
    }

    private func hide() {
        opened = false
        pending = nil
        hiddenAt = Date()
        window.orderOut(nil)
        if let outside { NSEvent.removeMonitor(outside) }
        outside = nil
        onVisible?(false)
        release?.invalidate()
        let timer = Timer(timeInterval: Self.keepAlive, repeats: false) { [weak self] _ in self?.drop() }
        timer.tolerance = 30
        RunLoop.main.add(timer, forMode: .common)
        release = timer
    }

    private func drop() {
        guard !window.isVisible else { return }
        web?.configuration.userContentController.removeAllScriptMessageHandlers()
        window.contentView = nil
        web = nil
        ready = false
    }

    // MARK: Page

    private func build() {
        let config = WKWebViewConfiguration()
        config.setURLSchemeHandler(PanelFiles(), forURLScheme: "kn")
        config.userContentController.add(self, name: "kn")
        config.websiteDataStore = .nonPersistent()
        let view = WKWebView(frame: window.contentLayoutRect, configuration: config)
        // Ce que la page ne dessine pas reste transparent, et les clics le traversent.
        view.setValue(false, forKey: "drawsBackground")
        view.navigationDelegate = self
        view.autoresizingMask = [.width, .height]
        view.allowsMagnification = false
        window.contentView = view
        web = view
        ready = false
        opened = false
        view.load(URLRequest(url: URL(string: "kn://localhost/")!))
    }

    private func run(_ script: String) {
        if ready { web?.evaluateJavaScript(script) }
    }

    private func reveal(_ state: JSON, _ page: String) {
        guard ready else {
            pending = (state, page)
            return
        }
        run("kn.state(\(jsonText(state)))")
        if opened {
            run("kn.show(\(jsonText(page)))")
            return
        }
        opened = true
        // L'icône dans le repère de la page, d'où naît le panneau.
        let f = window.frame
        let from: JSON = ["x": anchor.minX - f.minX, "y": f.maxY - anchor.maxY, "width": anchor.width, "height": anchor.height]
        run("kn.open(\(jsonText(["page": page, "from": from])))")
    }

    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
        guard let text = message.body as? String,
              let order = (try? JSONSerialization.jsonObject(with: Data(text.utf8))) as? JSON else { return }
        switch order["cmd"] as? String {
        case "ready":
            ready = true
            run("kn.boot(\(jsonText(["texts": StationView.texts(), "os": "mac", "lang": lang == .fr ? "fr" : "en"] as JSON)))")
            if let (state, page) = pending {
                pending = nil
                reveal(state, page)
            }
        case "size":
            height = order["height"] as? CGFloat ?? height
            place()
        case "hide": hide()
        default: onOrder?(order)
        }
    }

    /// Rien d'autre que le panneau dans cette fenêtre.
    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction, decisionHandler: @escaping @MainActor (WKNavigationActionPolicy) -> Void) {
        decisionHandler(action.request.url?.scheme == "kn" ? .allow : .cancel)
    }

    /// La vue web s'est arrêtée (mémoire) : refaite à la prochaine ouverture.
    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        ready = false
        hide()
        drop()
    }

    // MARK: Place

    /// Sous l'icône, sans sortir de l'écran ; le haut ne bouge pas.
    private func place() {
        let screen = NSScreen.screens.first { $0.frame.intersects(anchor) } ?? NSScreen.main
        guard let area = screen?.visibleFrame else { return }
        let x = min(max(anchor.midX - Self.width / 2, area.minX + 12), area.maxX - Self.width - 12)
        let top = anchor.minY
        let tall = min(height, top - area.minY - Self.top - 12)
        let all = NSRect(x: x - Self.side, y: top - Self.top - tall - Self.below, width: Self.width + 2 * Self.side, height: Self.top + tall + Self.below)
        window.setFrame(all, display: true)
    }

    func windowDidResignKey(_ notification: Notification) { close() }
}
