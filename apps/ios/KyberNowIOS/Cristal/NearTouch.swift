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
        free = { [weak app] in app?.inSession == false || app?.session?.hasLeft == true }
        center.objectWillChange.sink { [weak app] _ in
            if let s = app?.session, !s.isVisitor { s.objectWillChange.send() }
            // L'accueil dit qui est en session, et où en est « Reprendre ici ».
            app?.objectWillChange.send()
        }.store(in: &watchers)
        center.onOpen = { [weak app] in $0.what == .live ? app?.near.live.start($0) : $0.moves ? app?.openPassage($0) : app?.openAsDisplay($0) }
        ended = { [weak app] id, text in
            if let s = app?.session, !s.isVisitor, s.phase == .streaming, s.host.id.uuidString == id { s.show(notice: text, for: 6) } else { app?.show(text, warning: true) }
        }
        center.sessionChanges.receive(on: DispatchQueue.main).sink { [weak app] _ in app?.session?.movedChanged() }.store(in: &watchers)
        live.affordable = { [weak app] in app?.onMobileData == false }
        for (name, on) in [(UIApplication.didBecomeActiveNotification, true), (UIApplication.willResignActiveNotification, false)] {
            NotificationCenter.default.publisher(for: name).sink { [weak self] _ in MainActor.assumeIsolated { if let self, !self.away { self.live.front = on } } }.store(in: &watchers)
        }
        live.listen = { stirs in
            let window = UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.keyWindow }.first
            let touch = window.map { IdleTouch($0) { _ in stirs() } }
            return { touch?.remove() }
        }
        live.$host.removeDuplicates().receive(on: DispatchQueue.main).sink { [weak app] _ in app?.objectWillChange.send() }.store(in: &watchers)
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
        // Une démonstration ne se présente à personne, sauf à la Station d'essai déclarée : ce qu'elle montre est posé.
        if app.store.demo, RealNetwork.trial == nil { return center.objectWillChange.sink { [weak self] _ in self?.objectWillChange.send() }.store(in: &watchers) }
        #endif
        begin([app.$session.map { _ in () }.eraseToAnyPublisher(), app.$consoleSession.map { _ in () }.eraseToAnyPublisher()])
    }
}

/// Les feuilles de l'accueil : la demande d'un ordinateur, et se proposer soi-même.
struct NearSheets: View {
    @ObservedObject var near: NearDesk
    @ObservedObject var app: AppModel
    @ObservedObject var auto: AutoTestModel
    let layout: TouchLayout
    @State private var memory = NearMemory<NearRequest>()

    var body: some View {
        let page = NearPage.now(session: app.inSession && app.session?.hasLeft != true, busy: app.asks || auto.panel != nil, opening: near.center.opening, offering: near.offering, request: near.center.request?.id)
        let _ = memory.sees(page, near.center.request)
        Sheet(shown: page != nil, layout: layout, gap: 0, card: true, close: { near.close(page, memory.gate) }) {
            KNNearPages(near: near, page: page, memory: memory, chosen: app.selected?.uuidString, stacked: layout.isPhone)
        }
        .allowsHitTesting(page != nil)
    }
}

extension AppModel {
    /// L'écran est fait : l'image vient du côté où l'appareil est posé.
    func openAsDisplay(_ opened: NearOpened) {
        guard let id = UUID(uuidString: opened.computerID), let host = store.host(id), !inSession || session?.hasLeft == true else { return near.center.end(opened.computerID, opened.id) }
        // « La session continue sur… » se lisait encore ici : elle laisse la place.
        session?.dismissFailure()
        near.offering = false
        (settingsPage, panel, menu) = (nil, nil, nil)
        selected = id
        let controller = SessionController(near: opened, host: host, store: store) { [weak self] s in
            self?.endSession()
            if s.revealedAt != nil { self?.show(Ecran.link("titles.useAsDisplay.fin", ["n": s.host.name])) }
        }
        begin(controller)
    }
}

extension AppModel {
    /// La session d'un autre appareil vient ici : une session ordinaire, qui commence par son image.
    func openPassage(_ opened: NearOpened) {
        guard let id = UUID(uuidString: opened.computerID), let host = store.host(id), !inSession || session?.hasLeft == true else { return near.center.end(opened.computerID, opened.id) }
        // « La session continue sur… » se lisait encore ici : elle laisse la place.
        session?.dismissFailure()
        near.keepLive(for: host)
        (settingsPage, panel, menu) = (nil, nil, nil)
        selected = id
        let controller = SessionController(host: host, store: store) { [weak self] _ in self?.endSession() }
        controller.passage = opened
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
