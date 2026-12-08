// Essai de la barre de session (SessionChrome, PlayStationBar), hors écran :
// avec tout ce qu'elle peut montrer à la fois et pour chaque rôle, elle tient
// dans la fenêtre à toute largeur, et le panneau des statistiques dans une
// fenêtre basse. Rien ne s'ouvre à l'écran (ni fenêtre, ni Dock).

import AppKit
import KyberKit
import SwiftUI

@MainActor enum BarTests {
    static let relay = RouteInfo(transport: .relay, relay: Relay.defaultServer, rttClient: 24, rttStation: 11)
    static var failures = 0

    /// `KyberDisplay` n'a pas d'initialiseur public : ses champs, dans l'ordre.
    static func display(_ id: UInt32, _ width: Int, _ height: Int) -> KyberDisplay {
        let p = UnsafeMutableRawPointer.allocate(byteCount: MemoryLayout<KyberDisplay>.stride, alignment: MemoryLayout<KyberDisplay>.alignment)
        defer { p.deallocate() }
        memset(p, 0, MemoryLayout<KyberDisplay>.stride)
        p.storeBytes(of: id, as: UInt32.self)
        p.storeBytes(of: width, toByteOffset: 8, as: Int.self)
        p.storeBytes(of: height, toByteOffset: 16, as: Int.self)
        return p.load(as: KyberDisplay.self)
    }

    static func show(_ session: SessionController, _ size: CGSize, snapshot: String? = nil) async {
        let host = NSHostingView(rootView: SessionChrome(session: session).frame(width: size.width, height: size.height)
            .background(Color(white: 0.3)))
        host.frame = NSRect(origin: .zero, size: size)
        let window = NSWindow(contentRect: host.frame, styleMask: [.borderless], backing: .buffered, defer: false)
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        try? await Task.sleep(for: .milliseconds(250))
        host.layoutSubtreeIfNeeded()
        // KYBERNOW_BAR_SNAPSHOTS=dossier : l'image de la vue, pour la regarder.
        if let snapshot, let dir = ProcessInfo.processInfo.environment["KYBERNOW_BAR_SNAPSHOTS"],
           let rep = host.bitmapImageRepForCachingDisplay(in: host.bounds) {
            host.cacheDisplay(in: host.bounds, to: rep)
            let lang = Locale.preferredLanguages.first?.prefix(2) ?? "fr"
            try? rep.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: dir).appendingPathComponent("\(snapshot)-\(lang).png"))
        }
        withExtendedLifetime(window) {}
    }

    static func expect(_ ok: Bool, _ text: String) {
        if !ok { failures += 1 }
        print((ok ? "ok      " : "ÉCHEC   ") + text)
    }

    static func bar(_ name: String, _ session: SessionController) async {
        for width in [2000.0, 1512, 1280, 1000, 860, 640, 480] {
            await show(session, CGSize(width: width, height: 420))
            let r = session.barRect
            expect(r.width > 0 && r.minX >= 0 && r.maxX <= width, "\(name), fenêtre de \(Int(width)) : barre de \(Int(r.minX)) à \(Int(r.maxX))")
        }
    }

    static func host(_ app: AppModel, recording: Bool, banner: String?) async -> SessionController {
        let s = SessionController(host: app.store.ordered.first!, store: app.store, opening: .first(home: nil)) { _ in }
        s.share.demo = true
        await s.share.openIfNeeded()
        for name in ["Léa", "Hugo", "Sam", "Zoé"] { s.share.demoAddGuest(name: name, app: "ios", role: .player, viaRelay: true) }
        for name in ["Inès", "Noé"] { s.share.demoAddGuest(name: name, app: "mac", pending: true, viaRelay: true) }
        s.demoHeadless()
        s.demoPath(relay)
        s.demoLendRequest(name: "Léa")
        s.demoEverything(recording: recording, banner: banner, screens: [display(1, 3840, 2160), display(2, 2560, 1440)])
        return s
    }

    static func run() async {
        let app = AppModel.shared
        await bar("hôte qui enregistre", await host(app, recording: true, banner: nil))
        await bar("hôte, PyroWave en Wi-Fi", await host(app, recording: false, banner: "pyrowave"))
        for role in [ShareRole.spectator, .playerKbm] {
            let s = SessionController(guest: ShareFound(demoComputer: "PC-DE-MATTHIEU", host: "Matthieu", role: role, viaRelay: true), store: app.store,
                                      opening: .first(home: nil)) { _ in }
            s.demoHeadless()
            s.demoPath(relay)
            s.demoEverything(recording: true)
            await bar("invité (\(role))", s)
        }
        let screens = [ShareWatchScreen(demoID: 1, label: "Écran 1 — 3840 × 2160"), ShareWatchScreen(demoID: 2, label: "Écran 2 — 2560 × 1440")]
        let watch = SessionController(watch: app.store.ordered.first!, store: app.store, opening: .first(home: nil)) { _ in }
        watch.demoWatchHeadless(screens)
        watch.demoPath(relay)
        watch.demoEverything(recording: true)
        await bar("regarder", watch)
        let source = BorrowSource(target: LendTarget(host: "192.0.2.1", port: 1, fingerprint: nil), credentials: .code("482915"), name: "Camille", hostHint: "Matthieu")
        let friend = SessionController(borrow: source, store: app.store, opening: .first(home: nil)) { _ in }
        friend.demoHeadlessBorrow(waiting: false)
        friend.demoPath(relay)
        friend.demoEverything(recording: false, banner: "pyrowave")
        await bar("ami", friend)
        // La colonne du bouton flottant (docs/link-ui.md, « Bouton flottant », « Clic ») : à droite du
        // bouton dans la moitié gauche, à gauche dans la droite, à 8 points de lui, 220 à 320 points de
        // large, dans l'image (elle défile dans une fenêtre basse).
        for (size, button, right) in [
            (CGSize(width: 1280, height: 900), CGRect(x: 16, y: 16, width: 36, height: 36), true),
            (CGSize(width: 1280, height: 900), CGRect(x: 1100, y: 700, width: 36, height: 36), false),
            (CGSize(width: 1000, height: 420), CGRect(x: 300, y: 200, width: 36, height: 36), true),
        ] {
            let s = await host(app, recording: true, banner: nil)
            s.demoFloatingBar(at: button)
            await show(s, size, snapshot: "colonne-\(Int(size.width))x\(Int(size.height))-\(right ? "droite" : "gauche")")
            let r = s.barRect
            let name = "colonne, fenêtre de \(Int(size.width)) × \(Int(size.height)), bouton en \(Int(button.minX)),\(Int(button.minY))"
            expect(r.width >= 220 && r.width <= 320, "\(name) : largeur \(Int(r.width))")
            expect(right ? abs(r.minX - (button.maxX + 8)) < 1 : abs(r.maxX - (button.minX - 8)) < 1,
                   "\(name) : \(right ? "à droite" : "à gauche") du bouton (de \(Int(r.minX)) à \(Int(r.maxX)))")
            expect(r.minY >= 0 && r.maxY <= size.height, "\(name) : dans l'image (de \(Int(r.minY)) à \(Int(r.maxY)))")
        }
        // Le panneau des statistiques : sa croix à l'écran, aussi dans une fenêtre basse.
        let stats = await host(app, recording: true, banner: "pyrowave")
        stats.setBar(false)
        stats.toggleStatsPanel()
        for height in [900.0, 620, 420] {
            await show(stats, CGSize(width: 1000, height: height))
            let r = stats.statsCloseRect
            expect(r.width > 0 && r.minY >= 0 && r.maxY <= height, "statistiques, fenêtre haute de \(Int(height)) : croix de \(Int(r.minY)) à \(Int(r.maxY))")
        }
        // Jamais de séparateur de milliers dans une définition (docs/link-ui.md).
        expect(stats.modeRestoreOffer?.contains("2560 × 1440") == true, "définition à remettre : \(stats.modeRestoreOffer ?? "—")")
        print(failures == 0 ? "Barre de session : tout tient." : "Barre de session : \(failures) échec(s).")
        exit(failures == 0 ? 0 : 1)
    }
}

setbuf(stdout, nil)
MainActor.assumeIsolated {
    NSApplication.shared.setActivationPolicy(.prohibited)
    Theme.registerFonts()
    Task { @MainActor in await BarTests.run() }
    NSApplication.shared.run()
}
