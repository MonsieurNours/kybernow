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
        center.onKept = { [weak app] r in
            // En session, l'accueil est caché : elle le dit sur son image.
            if let s = app?.session, !s.isVisitor, s.phase == .streaming { s.nearHint(r.kept) } else { app?.show(r.kept) }
        }
        // En arrière-plan ou verrouillé, l'appareil ne se propose plus, et un écran en cours s'arrête.
        NearSight(NearSight.touch(), away: { [weak self] in self?.leave($0) }, end: { [weak app] in if let s = app?.session, s.near != nil { s.end() } }).store(in: &watchers)
        #if DEBUG
        // Une démonstration ne se présente à personne : ce qu'elle montre est posé.
        if app.store.demo { return center.objectWillChange.sink { [weak self] _ in self?.objectWillChange.send() }.store(in: &watchers) }
        #endif
        begin([app.$session.map { _ in () }.eraseToAnyPublisher(), app.$consoleSession.map { _ in () }.eraseToAnyPublisher()])
    }
}

/// Les feuilles de l'accueil : la demande d'un ordinateur, et se proposer soi-même.
struct NearSheets: View {
    @ObservedObject var near: NearDesk
    @ObservedObject var app: AppModel
    let layout: TouchLayout
    @State private var gate = ListGate()

    var body: some View {
        let page = NearPage.now(session: app.inSession, opening: near.center.opening, offering: near.offering, request: near.center.request?.id)
        Sheet(shown: page != nil, layout: layout, gap: 0, card: true, close: { near.close(page, gate) }) {
            KNNearPages(near: near, page: page, gate: gate, chosen: app.selected?.uuidString, stacked: layout.isPhone) { UUID(uuidString: $0).flatMap(app.store.host)?.name ?? "" }
        }
        .allowsHitTesting(page != nil)
    }
}

extension AppModel {
    /// L'écran est fait : l'image vient du côté où l'appareil est posé.
    func openAsDisplay(_ opened: NearOpened) {
        guard let id = UUID(uuidString: opened.computerID), let host = store.host(id), !inSession else { return near.center.end(opened.computerID, opened.id) }
        near.offering = false
        (settingsPage, panel, menu) = (nil, nil, nil)
        selected = id
        let controller = SessionController(near: opened, host: host, store: store) { [weak self] s in
            self?.endSession()
            if s.revealedAt != nil { self?.show(Ecran.link("titles.useAsDisplay.fin", ["n": s.host.name])) }
        }
        #if DEBUG
        if store.demo { session = controller; return controller.demo(.image) }
        #endif
        begin(controller)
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
