// La page de connexion de PlayStation Network, dans sa fenêtre
// (Cristal/ConsoleFeuilles.swift, `SonyWindow`).

import KyberKit
import SwiftUI
import WebKit

/// La page de connexion de Sony. Son adresse de retour n'est jamais
/// chargée : elle est rendue à `onRedirect`. Rien n'est gardé (ni cookies
/// ni cache) une fois la feuille fermée.
struct PSNWebView: NSViewRepresentable {
    let onRedirect: (URL) -> Void

    /// Safari de bureau : la page de Sony refuse certains navigateurs intégrés.
    private static let userAgent = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15"

    func makeCoordinator() -> Coordinator { Coordinator(onRedirect: onRedirect) }

    func makeNSView(context: Context) -> WKWebView {
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .nonPersistent()
        let view = WKWebView(frame: .zero, configuration: config)
        view.customUserAgent = Self.userAgent
        view.navigationDelegate = context.coordinator
        if RealNetwork.allowed, let url = PlayStation.loginURL { view.load(URLRequest(url: url)) }
        return view
    }

    func updateNSView(_ view: WKWebView, context: Context) {}

    final class Coordinator: NSObject, WKNavigationDelegate {
        let onRedirect: (URL) -> Void
        private var done = false

        init(onRedirect: @escaping (URL) -> Void) { self.onRedirect = onRedirect }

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
