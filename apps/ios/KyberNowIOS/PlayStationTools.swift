// Ce que les écrans des consoles demandent à iOS : la touche ou le bouton de
// souris qu'on choisit pour une action, et la page de connexion de Sony. Les
// écrans sont ceux du Mac (Cristal/ConsoleFeuilles.swift, ConsoleReglages.swift).

import GameController
import KyberKit
import SwiftUI
import WebKit

/// Attend la touche (clavier branché, usage HID par GameController) ou le
/// bouton de la souris d'une action : Échap annule, Effacement retire la
/// touche qu'on changeait. Les gestionnaires d'avant (une partie en cours
/// sous les réglages) sont rendus à la fin.
@MainActor
final class KeyCatcher: ObservableObject {
    struct Wait: Equatable {
        var action: String
        /// La touche qu'on change (nil : une de plus).
        var replacing: PSInput?
    }

    enum Outcome {
        case input(PSInput)
        case remove
        case cancel
    }

    @Published private(set) var waiting: Wait?
    private var done: ((Wait, Outcome) -> Void)?
    private var savedKeys: GCKeyboardValueChangedHandler??
    private var savedButtons: [(GCControllerButtonInput, GCControllerButtonValueChangedHandler?)] = []

    func start(_ wait: Wait, done: @escaping (Wait, Outcome) -> Void) {
        stop()
        waiting = wait
        self.done = done
        if let input = GCKeyboard.coalesced?.keyboardInput {
            savedKeys = .some(input.keyChangedHandler)
            input.keyChangedHandler = { [weak self] _, _, code, pressed in
                guard pressed else { return }
                let usage = UInt16(truncatingIfNeeded: code.rawValue)
                DispatchQueue.main.async { self?.key(usage) }
            }
        }
        for mouse in GCMouse.mice() {
            guard let m = mouse.mouseInput else { continue }
            let list: [(GCControllerButtonInput?, UInt8)] = [(m.leftButton, 0), (m.rightButton, 1), (m.middleButton, 2)]
                + (m.auxiliaryButtons ?? []).prefix(2).enumerated().map { ($0.element, UInt8(3 + $0.offset)) }
            for case let (button?, index) in list {
                savedButtons.append((button, button.pressedChangedHandler))
                button.pressedChangedHandler = { [weak self] _, _, pressed in
                    guard pressed else { return }
                    DispatchQueue.main.async { self?.finish(.input(.mouse(index))) }
                }
            }
        }
    }

    func stop() {
        if let saved = savedKeys { GCKeyboard.coalesced?.keyboardInput?.keyChangedHandler = saved }
        savedKeys = nil
        for (button, handler) in savedButtons { button.pressedChangedHandler = handler }
        savedButtons = []
        waiting = nil
        done = nil
    }

    private func key(_ usage: UInt16) {
        switch usage {
        case 0x29: finish(.cancel)  // Échap
        case 0x2A: finish(.remove)  // Effacement
        default: finish(.input(.key(usage)))
        }
    }

    private func finish(_ outcome: Outcome) {
        guard let wait = waiting else { return }
        let callback = done
        stop()
        callback?(wait, outcome)
    }
}

/// La page de connexion de Sony. Son adresse de retour n'est jamais
/// chargée : elle est rendue à `onRedirect`. Rien n'est gardé (ni cookies
/// ni cache) une fois la feuille fermée.
struct PSNWebView: UIViewRepresentable {
    /// La première page est arrivée.
    var onLoaded: () -> Void = {}
    let onRedirect: (URL) -> Void

    func makeCoordinator() -> Coordinator { Coordinator(onLoaded: onLoaded, onRedirect: onRedirect) }

    func makeUIView(context: Context) -> WKWebView {
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .nonPersistent()
        // Comme Safari : la page de Sony refuse certains navigateurs intégrés.
        config.applicationNameForUserAgent = "Version/18.0 Mobile/15E148 Safari/604.1"
        let view = WKWebView(frame: .zero, configuration: config)
        view.isOpaque = false
        view.backgroundColor = .clear
        view.navigationDelegate = context.coordinator
        if RealNetwork.allowed, let url = PlayStation.loginURL { view.load(URLRequest(url: url)) }
        return view
    }

    func updateUIView(_ view: WKWebView, context: Context) {}

    final class Coordinator: NSObject, WKNavigationDelegate {
        let onLoaded: () -> Void
        let onRedirect: (URL) -> Void
        private var done = false

        init(onLoaded: @escaping () -> Void, onRedirect: @escaping (URL) -> Void) {
            self.onLoaded = onLoaded
            self.onRedirect = onRedirect
        }

        func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
            onLoaded()
        }

        private func caught(_ url: URL?) -> Bool {
            guard let url, PlayStation.isRedirect(url) else { return false }
            if !done {
                done = true
                onRedirect(url)
            }
            return true
        }

        func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction, decisionHandler: @escaping @MainActor (WKNavigationActionPolicy) -> Void) {
            decisionHandler(caught(action.request.url) ? .cancel : .allow)
        }

        func webView(_ webView: WKWebView, didReceiveServerRedirectForProvisionalNavigation navigation: WKNavigation!) {
            if caught(webView.url) { webView.stopLoading() }
        }

        func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
            let url = (error as NSError).userInfo[NSURLErrorFailingURLErrorKey] as? URL
            if !caught(url) {
                KyberLog.app.notice("PlayStation : page de Sony pas chargée (\(error.localizedDescription, privacy: .public))")
            }
        }
    }
}

#if DEBUG
/// Démonstration (simulateur) : `-consoleIndex N` met la console N en scène
/// (avec `-demo YES -demoPlayStation YES`), `-screen consoleSettings` ouvre
/// ses réglages (`-consoleSection picture|controls`).
enum ConsoleDemo {
    @MainActor
    static func apply(_ app: AppModel) {
        let d = UserDefaults.standard
        guard d.bool(forKey: "demoPlayStation") else { return }
        let list = app.playstation.consoles
        if d.object(forKey: "consoleIndex") != nil, list.indices.contains(d.integer(forKey: "consoleIndex")) {
            app.selected = list[d.integer(forKey: "consoleIndex")].id
        }
        if d.string(forKey: "screen") == "consoleSettings", let c = list.first(where: { $0.id == app.selected }) ?? list.first {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { app.openConsoleSettings(c) }
        }
    }
}
#endif
