// Les appareils proches sur le Mac (docs/ecran-en-plus.md) : ce Mac se présente
// à ses ordinateurs tant que l'app tourne, montre leurs demandes, et devient un
// écran de plus de l'un d'eux. Depuis une session, « Ajouter un écran » demande
// à un autre appareil.

import AppKit
import Combine
import KyberKit
import SwiftUI

extension NearDesk {
    func attach(_ app: AppModel) {
        guard Available.extraDisplay else { return }
        screen = { [weak app] in (app?.homeWindow?.screen ?? NSScreen.main).map { DisplayInfo.mode(for: $0) }.map { .init(width: $0.width, height: $0.height, refresh: $0.refresh) } }
        free = { [weak app] in app?.sessions.all.allSatisfy(\.hasLeft) ?? false }
        center.objectWillChange.sink { [weak app] _ in
            for s in app?.sessions.all ?? [] where !s.isVisitor { s.objectWillChange.send() }
            // L'accueil dit qui est en session, et où en est « Reprendre ici ».
            app?.objectWillChange.send()
        }.store(in: &watchers)
        live.$host.removeDuplicates().receive(on: DispatchQueue.main).sink { [weak app] _ in app?.objectWillChange.send() }.store(in: &watchers)
        center.onLeaving = { [weak app] id in app?.sessions.all.first { $0.near?.computerID == id }?.withdraw() }
        center.onOpen = { [weak app] in $0.what == .live ? app?.near.live.start($0) : $0.moves ? app?.openPassage($0) : app?.openAsDisplay($0) }
        ended = { [weak app] id, text in
            if let s = app?.sessions.all.first(where: { $0.host.id.uuidString == id && !$0.isVisitor && $0.phase == .streaming }) { s.nearHint(text) } else { app?.show(text, warning: true) }
        }
        center.sessionChanges.receive(on: DispatchQueue.main).sink { [weak app] _ in for s in app?.sessions.all ?? [] { s.movedChanged() } }.store(in: &watchers)
        center.onEnd = { [weak app] id in app?.sessions.all.first { $0.near?.computerID == id }?.end() }
        center.$extras.sink { [weak app] extras in
            for s in app?.sessions.all ?? [] where !s.isVisitor { s.extraDisplayChanged(extras[s.host.id.uuidString]) }
        }.store(in: &watchers)
        center.$request.compactMap { $0 }.removeDuplicates().sink { [weak app] _ in if let app { NearDialogs.surface(app) } }.store(in: &watchers)
        // Un partage de connexion compte comme des données mobiles.
        live.affordable = { NetworkLink.shared.online && !NetworkLink.shared.expensive }
        live.front = NSApp.isActive
        for (name, on) in [(NSApplication.didBecomeActiveNotification, true), (NSApplication.didResignActiveNotification, false)] {
            NotificationCenter.default.publisher(for: name).sink { [weak self] _ in MainActor.assumeIsolated { if let self, !self.away { self.live.front = on } } }.store(in: &watchers)
        }
        live.listen = { stirs in
            let monitor = NSEvent.addLocalMonitorForEvents(matching: [.mouseMoved, .leftMouseDown, .rightMouseDown, .keyDown, .scrollWheel]) { stirs(); return $0 }
            return { monitor.map(NSEvent.removeMonitor) }
        }
        center.onKept = { [weak app] r in
            // En session, l'accueil est caché : elle le dit sur son image.
            if let s = app?.sessions.all.first(where: { !$0.isVisitor && $0.phase == .streaming }) { s.nearHint(r.kept) } else { app?.show(r.kept) }
        }
        center.$problem.compactMap { $0 }.sink { [weak app] in app?.show($0, warning: true) }.store(in: &watchers)
        // Ce Mac verrouillé ne se propose plus ; un écran que personne ne voit s'arrête.
        NearSight(NearSight.mac { [weak app] w in app?.sessions.all.contains { $0.near != nil && $0.windows.contains { $0 === w as? NSWindow } } ?? false },
                          away: { [weak self] in self?.leave($0) }, abandon: { [weak self] in self?.center.abandon(all: true) }, end: { [weak app] in app?.sessions.all.first { $0.near != nil }?.end() }).store(in: &watchers)
        begin([app.sessions.objectWillChange.map { _ in () }.eraseToAnyPublisher(),
               NotificationCenter.default.publisher(for: NSApplication.didChangeScreenParametersNotification).map { _ in () }.eraseToAnyPublisher()])
    }
}

// MARK: - Ce Mac devient un écran

extension AppModel {
    func openAsDisplay(_ opened: NearOpened) {
        guard let id = UUID(uuidString: opened.computerID), let host = store.host(id), sessions.all.allSatisfy(\.hasLeft) else { return near.center.end(opened.computerID, opened.id) }
        // « La session continue sur… » se lisait encore ici : elle laisse la place.
        sessions.all.forEach { $0.dismissFailure() }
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

extension AppModel {
    /// La session d'un autre appareil vient ici : une session ordinaire, qui commence par son image.
    func openPassage(_ opened: NearOpened) {
        guard let id = UUID(uuidString: opened.computerID), let host = store.host(id), sessions.all.allSatisfy(\.hasLeft) else { return near.center.end(opened.computerID, opened.id) }
        // « La session continue sur… » se lisait encore ici : elle laisse la place.
        sessions.all.forEach { $0.dismissFailure() }
        near.keepLive(for: host)
        homePage = .home
        homeWindow?.makeKeyAndOrderFront(nil)
        openSession(host, passage: opened)
    }
}

/// Les dialogues de l'accueil : la demande d'un ordinateur, et se proposer soi-même.
struct NearDialogs: View {
    @ObservedObject var near: NearDesk
    @ObservedObject var app: AppModel
    @ObservedObject var auto: AutoTestModel
    /// On tape, ou une question est posée : la demande attend.
    let busy: Bool
    /// Elle est devant l'accueil, ou s'en va.
    let front: (Bool) -> Void
    @State private var memory = NearMemory<NearRequest>()

    var body: some View {
        let page = NearPage.now(session: !app.sessions.all.allSatisfy(\.hasLeft), busy: busy || auto.panel != nil, opening: near.center.opening, offering: near.offering, request: near.center.request?.id)
        let _ = memory.sees(page, near.center.request)
        KNDialog(shown: page != nil, cancel: { near.close(page, memory.gate) }) {
            KNNearPages(near: near, page: page, memory: memory, chosen: app.selectedID?.uuidString)
        }
        .onChange(of: page != nil) { _, on in front(on) }
    }
}

/// Une demande arrive alors que l'accueil est caché : il revient devant.
extension NearDialogs {
    static func surface(_ app: AppModel) {
        // Ce que l'on tapait reste à l'écran : la demande attend.
        guard app.sessions.all.allSatisfy(\.hasLeft), let home = app.homeWindow, !home.isKeyWindow, !(home.firstResponder is NSText) else { return }
        app.route = .home
        home.makeKeyAndOrderFront(nil)
        NSApp.requestUserAttention(.informationalRequest)
    }
}
