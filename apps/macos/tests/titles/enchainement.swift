// Du titre choisi à l'accueil jusqu'à la demande reçue par la Station, sans
// fenêtre : le vrai magasin (Titles.swift), le vrai enchaînement du Mac
// (TitresMac.swift), le vrai moteur (KyberKit). Seuls l'accueil et la fenêtre
// de session sont simulés.

import Combine
import Foundation
import KyberKit
import SwiftUI

struct Host: Identifiable { let id = UUID(); var name = "PC-ESSAI" }
struct HostStatus { var online: Bool, away = false }
struct Lent { var isLent: Bool }
enum Ecran { static func link(_ k: String, _ v: [String: String] = [:]) -> String { k } }
enum Vitrine { static let on = false }
enum KN { enum Icon { case ok, etoile } }

@MainActor final class HostStore: ObservableObject {
    @Published var hosts = [Host()]
    var ordered: [Host] { hosts }
    @Published var status: [UUID: HostStatus] = [:]
    @Published var waking: Set<UUID> = []
    var lends: [UUID: Lent] = [:], trialHost: UUID?
    /// L'ordinateur a été prêté depuis la dernière réponse.
    var lentSince = false
    var onAnswer: ((UUID, ConsoleClient) -> Void)?, onRemoved: ((UUID) -> Void)?
    let port: UInt16
    init(port: UInt16) { self.port = port }
    func host(_ id: UUID) -> Host? { hosts.first { $0.id == id } }
    func console(for h: Host) -> ConsoleClient? { ConsoleClient(host: "127.0.0.1", port: port, username: "essai", password: "essai", fingerprint: nil) }
    func canWake(_ h: Host) -> Bool { false }
    func wake(_ h: Host) {}
    func retry(_ h: Host) async { await refresh(h) }
    func refresh(_ h: Host) async {
        guard let c = console(for: h) else { return }
        do { _ = try await c.info(); status[h.id] = HostStatus(online: true); if lentSince { lends[h.id] = Lent(isLent: true) }; onAnswer?(h.id, c) } catch { status[h.id] = HostStatus(online: false) }
    }
}

@MainActor final class AppModel: ObservableObject {
    static let demo = true
    let titles = TitleStore(), store: HostStore, port: UInt16
    var titleWatch: AnyCancellable?, plannedWatch: AnyCancellable?
    var sessions: [SessionEngine] = [], said: [String] = []
    /// Où l'on est dans l'app.
    enum Route { case home, settings }
    enum HomePage { case home, password }
    struct Journey { var page: Int? }
    var route = Route.home, homePage = HomePage.home, journey = Journey(), selectedID: UUID?
    init(port: UInt16) { self.port = port; store = HostStore(port: port); store.trialHost = store.hosts[0].id; followTitles() }
    func show(_ t: String, warning: Bool = false, icon: KN.Icon = .ok) { said.append(t) }
    var outside = 0
    func connectFromOutside(_ h: Host, title: GameTitle? = nil) { outside += 1; connect(h, title: title) }
    /// La même chose que `SessionController.start` : le titre dans les paramètres.
    func connect(_ h: Host, title: GameTitle? = nil) {
        let e = SessionEngine(view: StreamView(frame: CGRect(x: 0, y: 0, width: 640, height: 360)))
        var p = SessionEngine.Params(host: "127.0.0.1", consolePort: port, username: "essai", password: "essai", consoleFingerprint: nil, mode: .init(width: 1280, height: 720, refresh: 60),
                                     audioChannels: 2, virtualDisplay: false, settings: .init(profile: nil, codec: .hevc, yuv444: false, mbps: 20, reliable: false))
        p.title = title?.id
        p.autoReconnect = false
        try? e.start(p)
        sessions.append(e)
    }
}

@main struct Essai {
    @MainActor static func main() async {
        let dir = CommandLine.arguments[1], port = UInt16(try! String(contentsOfFile: dir + "/port", encoding: .utf8))!
        var failed = 0
        func check(_ what: String, _ ok: Bool) { if !ok { failed += 1 }; print(ok ? "ok     " : "ÉCHEC  ", what) }
        func mode(_ m: String) { try! m.write(toFile: dir + "/mode", atomically: true, encoding: .utf8) }
        func heard(_ s: String) -> [Substring] { (try! String(contentsOfFile: dir + "/recu", encoding: .utf8)).split(separator: "\n").filter { $0.contains(s) } }
        func until(_ ok: @MainActor () -> Bool) async -> Bool {
            for _ in 0 ..< 60 { if ok() { return true }; try? await Task.sleep(for: .milliseconds(250)) }
            return ok()
        }
        func prepares() -> [Substring] { heard("/api/stream/prepare") }

        // 1. La liste, sa jaquette, le dernier ouvert.
        mode("normal")
        var app = AppModel(port: port); var h = app.store.hosts[0]
        await app.store.refresh(h)
        check("la rangée vient de la Station", await until { app.titles.list(h.id)?.titles.count == 2 })
        let l = app.titles.list(h.id)
        check("celui que l'on reprend, sa jaquette sur le disque", l?.resume?.id == "steam-1" && l?.resume?.cover.map { FileManager.default.fileExists(atPath: $0.path) } == true)
        check("sans jaquette, ses initiales", l?.titles[1].cover == nil && l?.titles[1].initials == "CM")
        // 2. Un favori part à la Station et remonte.
        app.titles.toggleFavorite(l!.titles[1], of: h.id)
        check("un favori se voit tout de suite, puis chez l'ordinateur", app.titles.isFavorite(l!.titles[1], of: h.id) && app.said.contains("titles.mis"))
        check("la Station l'a reçu", await until { !heard("PUT /api/computer/titles/steam-2").isEmpty })
        // 3. Un clic : la session demande l'ordinateur avec ce titre.
        app.open(l!.titles[1], on: h)
        check("un clic : la demande de session porte le titre", await until { prepares().contains { $0.contains("\"steam-2\"") } })
        app.sessions.forEach { $0.stop() }
        // 4. Prêté : rien.
        app.sessions = []; app.store.lends[h.id] = Lent(isLent: true)
        app.open(l!.titles[0], on: h)
        check("prêté : aucun clic n'ouvre", app.sessions.isEmpty && app.titles.planned == nil)
        app.store.lends = [:]
        // 5. Depuis l'horloge ou le menu : la même règle, sur un état relu.
        app.store.lentSince = true
        await app.openFromOutside("steam-1", on: h.id)
        check("horloge : tout juste prêté, rien ne s'ouvre", app.store.lends[h.id]?.isLent == true && app.sessions.isEmpty && app.outside == 0 && app.titles.planned == nil)
        app.store.lentSince = false; app.store.lends = [:]
        let sent = prepares().count
        await app.openFromOutside("steam-2", on: h.id)
        check("horloge : libre, la session s'ouvre avec le titre", await until { prepares().count == sent + 1 && prepares().last!.contains("\"steam-2\"") } && app.outside == 1)
        app.sessions.forEach { $0.stop() }; app.sessions = []
        // 6. Éteint : gardé, puis ouvert dès qu'il répond.
        mode("eteint")
        await app.store.refresh(h)
        check("éteint : la rangée reste", app.store.status[h.id]?.online == false && app.titles.list(h.id)?.titles.count == 2)
        app.open(l!.titles[0], on: h)
        check("un clic garde le titre, sans session", app.titles.planned?.title.id == "steam-1" && app.sessions.isEmpty)
        mode("normal")
        await app.store.refresh(h)
        check("il répond : la session s'ouvre avec le titre gardé", await until { prepares().contains { $0.contains("\"steam-1\"") } })
        check("une seule fois", app.titles.planned == nil && app.sessions.count == 1)
        app.sessions.forEach { $0.stop() }
        // Parti ailleurs pendant qu'il s'éveille : le titre ne prend pas l'écran.
        for (place, leave) in [("dans les réglages", { app.route = .settings }), ("sur un autre ordinateur", { app.selectedID = UUID() }), ("sur la page d'ajout", { app.journey.page = 1 })] as [(String, () -> Void)] {
            app.sessions = []; mode("eteint")
            await app.store.refresh(h)
            app.open(l!.titles[0], on: h)
            let kept = app.titles.planned != nil, asked = prepares().count
            leave(); mode("normal")
            await app.store.refresh(h)
            let gone = await until { app.titles.planned == nil }
            try? await Task.sleep(for: .seconds(1))
            check("il répond, mais l'on est \(place) : rien ne s'ouvre", kept && gone && app.sessions.isEmpty && prepares().count == asked)
            app.route = .home; app.selectedID = nil; app.journey.page = nil
        }
        // 7. Un invité voit, sans ouvrir ni étoile.
        mode("invite")
        app = AppModel(port: port); h = app.store.hosts[0]
        await app.store.refresh(h)
        check("un invité voit les titres", await until { app.titles.list(h.id)?.titles.count == 2 })
        let g = app.titles.list(h.id), before = prepares().count
        app.open(g!.titles[0], on: h); await app.openFromOutside("steam-1", on: h.id); app.titles.toggleFavorite(g!.titles[0], of: h.id)
        try? await Task.sleep(for: .seconds(1))
        check("sans « Reprendre », et la liste le dit : il n'ouvre pas", g?.canLaunch == false && g?.resume == nil)
        check("ses clics n'ouvrent rien", app.sessions.isEmpty && app.titles.planned == nil && prepares().count == before)
        check("ni étoile à voir, ni favori envoyé", g?.favorites.isEmpty == true && heard("PUT").count == 1)
        print(failed == 0 ? "tout est bon" : "\(failed) échec(s)")
        exit(failed == 0 ? 0 : 1)
    }
}
