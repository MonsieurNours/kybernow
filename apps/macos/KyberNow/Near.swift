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
        center.onLeaving = { [weak app] id in app?.sessions.all.first { $0.near?.computerID == id }?.withdraw() }
        center.onOpen = { [weak app] in $0.moves ? app?.openPassage($0) : app?.openAsDisplay($0) }
        ended = { [weak app] id, text in
            if let s = app?.sessions.all.first(where: { $0.host.id.uuidString == id && !$0.isVisitor && $0.phase == .streaming }) { s.nearHint(text) } else { app?.show(text, warning: true) }
        }
        center.$sessions.dropFirst().receive(on: DispatchQueue.main).sink { [weak app] _ in for s in app?.sessions.all ?? [] { s.movedChanged() } }.store(in: &watchers)
        center.onEnd = { [weak app] id in app?.sessions.all.first { $0.near?.computerID == id }?.end() }
        center.$extras.sink { [weak app] extras in
            for s in app?.sessions.all ?? [] where !s.isVisitor { s.extraDisplayChanged(extras[s.host.id.uuidString]) }
        }.store(in: &watchers)
        center.$request.compactMap { $0 }.removeDuplicates().sink { [weak app] _ in if let app { NearDialogs.surface(app) } }.store(in: &watchers)
        center.$problem.compactMap { $0 }.sink { [weak app] in app?.show($0, warning: true) }.store(in: &watchers)
        begin([app.sessions.objectWillChange.map { _ in () }.eraseToAnyPublisher(),
               NotificationCenter.default.publisher(for: NSApplication.didChangeScreenParametersNotification).map { _ in () }.eraseToAnyPublisher()])
    }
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

extension AppModel {
    /// La session d'un autre appareil vient ici : une session ordinaire, qui commence par son image.
    func openPassage(_ opened: NearOpened) {
        guard let id = UUID(uuidString: opened.computerID), let host = store.host(id), sessions.all.allSatisfy(\.hasLeft) else { return near.center.end(opened.computerID, opened.id) }
        // « La session continue sur… » se lisait encore ici : elle laisse la place.
        sessions.all.forEach { $0.dismissFailure() }
        homePage = .home
        homeWindow?.makeKeyAndOrderFront(nil)
        openSession(host, passage: opened)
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
        KNDialog(shown: now != nil, cancel: { near.answer(.no) }) {
            if let r = now ?? last { KNNearRequest(request: r) { near.answer($0) } }
        }
        .onChange(of: now, initial: true) { _, r in if let r { last = r } }
        KNDialog(shown: near.offering, cancel: { near.offering = false }) {
            // Seulement ceux qui peuvent, maintenant : les autres ne feraient qu'allonger la liste.
            KNUseAsDisplay(computers: near.computers.map {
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
