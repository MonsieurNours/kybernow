// Les appareils proches sur l'iPhone et l'iPad (docs/ecran-en-plus.md) : tant
// que l'app est au premier plan, elle se présente à ses ordinateurs et montre
// leurs demandes ; acceptée, ou proposée d'ici, elle devient un écran de plus.
// Les pièces sont celles du Mac (apps/apple/Cristal/KNNear.swift).

import Combine
import KyberKit
import SwiftUI
import UIKit

extension NearDesk {
    func attach(_ app: AppModel) {
        guard Available.extraDisplay else { return }
        screen = {
            let n = DeviceDisplay.native()
            return .init(width: n.width, height: n.height, refresh: n.refresh)
        }
        free = { [weak app] in app?.inSession == false }
        center.objectWillChange.sink { [weak app] _ in
            if let s = app?.session, !s.isVisitor { s.objectWillChange.send() }
        }.store(in: &watchers)
        center.onOpen = { [weak app] in app?.openAsDisplay($0) }
        center.onLeaving = { [weak app] id in if app?.session?.near?.computerID == id { app?.session?.withdraw() } }
        center.onEnd = { [weak app] id in if app?.session?.near?.computerID == id { app?.session?.end() } }
        center.$problem.compactMap { $0 }.sink { [weak app] in app?.show($0, warning: true) }.store(in: &watchers)
        // Une demande arrive : ce qui couvre l'accueil s'en va, sauf ce que l'on tape.
        center.$request.compactMap { $0 }.removeDuplicates().sink { [weak app] _ in app?.menu = nil }.store(in: &watchers)
        let center = NotificationCenter.default
        center.publisher(for: UIApplication.didEnterBackgroundNotification).sink { [weak self] _ in self?.leave(true) }.store(in: &watchers)
        center.publisher(for: UIApplication.willEnterForegroundNotification).sink { [weak self] _ in self?.leave(false) }.store(in: &watchers)
        begin([app.$session.map { _ in () }.eraseToAnyPublisher(), app.$consoleSession.map { _ in () }.eraseToAnyPublisher()])
    }
}

/// Les feuilles de l'accueil : la demande d'un ordinateur, et se proposer soi-même.
struct NearSheets: View {
    @ObservedObject var near: NearDesk
    @ObservedObject var app: AppModel
    let layout: TouchLayout
    /// La demande garde ses mots pendant qu'elle se referme.
    @State private var last: NearRequest?

    var body: some View {
        // Pendant une session, la demande s'y montre en avis.
        let now = app.inSession ? nil : near.center.request
        ZStack {
            Sheet(shown: now != nil, layout: layout, gap: 0, card: true, close: { near.center.answer(.no) }) {
                if let r = now ?? last { KNNearRequest(request: r, stacked: layout.isPhone) { near.center.answer($0) } }
            }
            Sheet(shown: near.offering, layout: layout, gap: 0, card: true, close: { near.offering = false }) {
                KNUseAsDisplay(computers: near.computers.map { .init(id: $0.id.uuidString, name: $0.name, tint: $0.crystal) },
                               chosen: app.selected?.uuidString, stacked: layout.isPhone) { id, place in
                    near.offering = false
                    near.center.offer(id, place: place)
                } cancel: { near.offering = false }
            }
        }
        .allowsHitTesting(now != nil || near.offering)
        .onChange(of: now, initial: true) { _, r in if let r { last = r } }
    }
}

extension AppModel {
    /// L'écran est fait : l'image vient du côté où l'appareil est posé.
    func openAsDisplay(_ opened: NearOpened) {
        guard let id = UUID(uuidString: opened.computerID), let host = store.host(id), !inSession else { return near.center.end(opened.computerID, opened.id) }
        near.offering = false
        (settingsPage, panel, menu) = (nil, nil, nil)
        selected = id
        begin(SessionController(near: opened, host: host, store: store) { [weak self] s in
            self?.endSession()
            if s.revealedAt != nil { self?.show(Ecran.link("titles.useAsDisplay.fin", ["n": s.host.name])) }
        })
    }
}

/// Ce qui se pose sur l'image quand l'appareil est un écran : un mot et
/// « Arrêter », au début puis d'un geste depuis le bord haut.
struct AsDisplayBoard: View {
    @ObservedObject var session: SessionController
    let near: NearOpened
    let insets: EdgeInsets

    var body: some View {
        if session.phase == .streaming {
            KNAsDisplay(name: session.host.name, place: near.place, stirred: session.stirred, leaving: session.withdrawing, top: max(14, insets.top + 6)) { session.end() }
        }
    }
}
