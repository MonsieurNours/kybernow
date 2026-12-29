// Les appareils proches sur le Mac (docs/ecran-en-plus.md) : ce Mac se présente
// à ses ordinateurs tant que l'app tourne, montre leurs demandes, et devient un
// écran de plus de l'un d'eux. Depuis une session, « Ajouter un écran » demande
// à un autre appareil.

import AppKit
import Combine
import KyberKit
import SwiftUI

@MainActor
final class NearDesk: ObservableObject {
    let center: NearCenter
    /// « Utiliser cet appareil comme écran », ouvert depuis l'accueil.
    @Published var offering = false
    private weak var app: AppModel?
    private var watchers: Set<AnyCancellable> = []
    /// Une console par ordinateur et par chemin : la même tant que rien ne change.
    private var consoles: [UUID: (path: String, console: ConsoleClient)] = [:]

    init(defaults: UserDefaults) { center = NearCenter(defaults: defaults) }

    func attach(_ app: AppModel) {
        self.app = app
        guard Available.extraDisplay else { return }
        center.objectWillChange.sink { [weak self, weak app] _ in
            self?.objectWillChange.send()
            for s in app?.sessions.all ?? [] where !s.isVisitor { s.objectWillChange.send() }
        }.store(in: &watchers)
        center.onLeaving = { [weak app] id in app?.sessions.all.first { $0.near?.computerID == id }?.withdraw() }
        center.onOpen = { [weak app] in app?.openAsDisplay($0) }
        center.onEnd = { [weak app] id in app?.sessions.all.first { $0.near?.computerID == id }?.end() }
        center.$extras.sink { [weak app] extras in
            for s in app?.sessions.all ?? [] where !s.isVisitor { s.extraDisplayChanged(extras[s.host.id.uuidString]) }
        }.store(in: &watchers)
        center.$request.compactMap { $0 }.removeDuplicates().sink { [weak app] _ in if let app { NearDialogs.surface(app) } }.store(in: &watchers)
        center.$problem.compactMap { $0 }.sink { [weak app] in app?.show($0, warning: true) }.store(in: &watchers)
        // L'état des ordinateurs se relit toutes les quelques secondes : seuls les vrais changements comptent.
        Publishers.Merge3(app.store.objectWillChange.map { _ in () }, app.sessions.objectWillChange.map { _ in () },
                          NotificationCenter.default.publisher(for: NSApplication.didChangeScreenParametersNotification).map { _ in () })
            .debounce(for: .milliseconds(300), scheduler: DispatchQueue.main)
            .sink { [weak self] in self?.refresh() }
            .store(in: &watchers)
        refresh()
    }

    /// Les ordinateurs qui savent le faire, en ligne et à soi.
    /// `during` : même pendant une session ouverte sur lui.
    func able(_ h: Host, _ what: NearWhat = .screen, during: Bool = false) -> Bool {
        #if DEBUG
        if Vitrine.on { return AppModel.shared.store.status[h.id]?.online == true }
        #endif
        guard let app, !app.store.watchOnly(h), let s = app.store.status[h.id], s.online == true else { return false }
        return (during ? s.info?.nearDuring : s.info?.near)?.contains(what) == true
    }

    private func refresh() {
        guard let app else { return }
        let list = app.store.ordered.filter { h in NearWhat.offered.contains { able(h, $0) } }.compactMap { h -> NearComputer? in
            guard let fp = h.consoleFingerprint, let console = console(h) else { return nil }
            return NearComputer(id: h.id.uuidString, name: h.name, fingerprint: fp, console: console)
        }
        consoles = consoles.filter { id, _ in list.contains { $0.id == id.uuidString } }
        guard !list.isEmpty else { return center.stop() }
        let screen = (app.homeWindow?.screen ?? NSScreen.main).map { DisplayInfo.mode(for: $0) }
        // En session, ce Mac ne reçoit rien : il répond seulement pour la sienne.
        let hello = NearHello(screen: screen.map { .init(width: $0.width, height: $0.height, refresh: $0.refresh) }, can: app.sessions.isEmpty ? [.screen] : [])
        center.start(list, hello)
    }

    private func console(_ h: Host) -> ConsoleClient? {
        guard let app else { return nil }
        let away = app.store.status[h.id]?.away == true
        let path = "\(h.address):\(h.consolePort):\(h.username):\(h.consoleFingerprint ?? ""):\(away):\(h.account != nil)"
        if let kept = consoles[h.id], kept.path == path { return kept.console }
        guard let made = app.store.console(for: h) else { return nil }
        consoles[h.id] = (path, made)
        return made
    }
}

extension NearWhat {
    /// Ce que l'app sait faire aujourd'hui.
    static let offered: [NearWhat] = [.screen]
}

// MARK: - Ce Mac devient un écran

extension AppModel {
    func openAsDisplay(_ opened: NearOpened) {
        guard let id = UUID(uuidString: opened.computerID), let host = store.host(id), sessions.isEmpty else { return near.center.end(opened.computerID, opened.id) }
        near.offering = false
        let session = SessionController(near: opened, host: host, store: store, opening: .first(home: homeWindow)) { [weak self] in self?.sessionFinished($0) }
        session.onWindowClosed = { [weak self] in self?.sessionWindowClosed($0) }
        session.onEnded = { [weak self] in
            self?.sessionEnded($0)
            self?.show(Ecran.link("titles.useAsDisplay.fin", ["n": $0.host.name]))
        }
        session.start()
        sessions.add(session)
        sessions.refresh()
        hideHomeForFirstSession(true)
    }
}

/// Les dialogues de l'accueil : la demande d'un ordinateur, et se proposer soi-même.
struct NearDialogs: View {
    @ObservedObject var near: NearDesk
    @ObservedObject var app: AppModel
    /// La demande garde ses mots pendant qu'elle se referme.
    @State private var last: NearRequest?

    var body: some View {
        // Pendant une session, la demande s'y montre en avis (SessionNear.swift).
        let now = app.sessions.isEmpty ? near.center.request : nil
        KNDialog(shown: now != nil, cancel: { near.center.answer(.no) }) {
            if let r = now ?? last { KNNearRequest(request: r) { near.center.answer($0) } }
        }
        .onChange(of: now, initial: true) { _, r in if let r { last = r } }
        KNDialog(shown: near.offering, cancel: { near.offering = false }) {
            // Seulement ceux qui peuvent, maintenant : les autres ne feraient qu'allonger la liste.
            KNUseAsDisplay(computers: app.store.ordered.filter { near.able($0) }.map {
                .init(id: $0.id.uuidString, name: $0.name, tint: $0.crystal)
            }, chosen: app.selectedID?.uuidString) { id, place in
                near.offering = false
                near.center.offer(id, place: place)
            } cancel: { near.offering = false }
        }
    }
}

/// Une demande arrive alors que l'accueil est caché : il revient devant.
extension NearDialogs {
    static func surface(_ app: AppModel) {
        guard app.sessions.isEmpty, let home = app.homeWindow, !home.isKeyWindow else { return }
        app.route = .home
        home.makeKeyAndOrderFront(nil)
        NSApp.requestUserAttention(.informationalRequest)
    }
}
