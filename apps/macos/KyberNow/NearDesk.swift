// Les appareils proches, vus d'une app (docs/ecran-en-plus.md) : quels
// ordinateurs savent le faire, et l'attente de leurs demandes. Commun au Mac, à
// l'iPhone et à l'iPad ; ce que l'app montre est dans son `Near.swift`
// (`NearTouch.swift` au doigt), et les vues dans apps/apple/Cristal/KNNear.swift.

import Combine
import KyberKit
import SwiftUI

@MainActor
final class NearDesk: ObservableObject {
    /// L'image en direct de l'ordinateur à l'écran.
    #if !os(tvOS)
    let live: LiveLook
    #endif
    /// Celui de l'app, pour ses sessions.
    static weak var shared: NearDesk?

    let center: NearCenter
    /// « Utiliser cet appareil comme écran », ouvert depuis l'accueil.
    @Published var offering = false
    private let store: HostStore
    /// L'écran de cet appareil, en pixels ; nul : il ne peut pas en devenir un.
    var screen: () -> SessionEngine.Mode? = { nil }
    /// Un appui déjà parti ne répond pas à une demande qui arrive (docs/link-ui.md).
    private let gate = ListGate()
    /// Aucune session : l'appareil peut recevoir.
    var free: () -> Bool = { true }
    var watchers: Set<AnyCancellable> = []
    /// Une console par ordinateur et par chemin : la même tant que rien ne change.
    private var consoles: [UUID: (path: String, console: ConsoleClient)] = [:]
    /// L'app n'est plus au premier plan (iPhone et iPad).
    private(set) var away = false
    #if DEBUG
    /// Vitrine : tout ordinateur en ligne sait le faire.
    var demo = false
    #endif

    init(store: HostStore, defaults: UserDefaults) {
        self.store = store
        center = NearCenter(defaults: defaults)
        #if !os(tvOS)
        center.showsWatchers = true
        #endif
        #if !os(tvOS)
        live = LiveLook(store: store, center: center)
        #endif
        Self.shared = self
    }

    /// `changes` : ce qui peut changer la présentation ; l'état des ordinateurs
    /// se relit toutes les quelques secondes, seuls les vrais changements comptent.
    func begin(_ changes: [AnyPublisher<Void, Never>]) {
        center.objectWillChange.sink { [weak self] _ in self?.objectWillChange.send() }.store(in: &watchers)
        #if !os(tvOS)
        live.$host.removeDuplicates().dropFirst().receive(on: DispatchQueue.main).sink { [weak self] _ in self?.objectWillChange.send() }.store(in: &watchers)
        center.$sessions.removeDuplicates().receive(on: DispatchQueue.main).sink { [weak self] _ in self?.live.follow() }.store(in: &watchers)
        #endif
        center.$request.sink { [gate] r in gate.show([r?.id ?? ""]) }.store(in: &watchers)
        // Une demande d'ici qui n'aboutit pas dit pourquoi.
        center.onEnding = { [weak self] computer, text in self?.ended(computer, text) }
        // Une demande frappe, comme celles d'un partage ou d'un prêt (docs/sons.md).
        center.$request.compactMap { $0?.id }.removeDuplicates().sink { UISounds.shared.play(.knock, id: "near." + $0) }.store(in: &watchers)
        Publishers.MergeMany(changes + [store.objectWillChange.map { _ in () }.eraseToAnyPublisher()])
            .debounce(for: .milliseconds(300), scheduler: DispatchQueue.main)
            .sink { [weak self] in self?.refresh() }
            .store(in: &watchers)
        refresh()
    }

    /// Une demande de session finie sans aboutir ; l'app la dit, en session ou à l'accueil.
    var ended: (_ computer: String, _ text: String) -> Void = { _, _ in }

    /// La réponse de la personne à la demande montrée.
    func answer(_ a: NearCenter.Answer, for id: String? = nil) { gate.run { center.answer(a, for: id) } }

    func leave(_ on: Bool) {
        away = on
        guard on else {
            #if !os(tvOS)
            live.front = true
            #endif
            return refresh()
        }
        #if !os(tvOS)
        live.front = false
        #endif
        center.leave()
    }

    #if !os(tvOS)
    /// La session regardée vient ici : le bloc s'ouvre avec l'image du direct.
    func keepLive(for host: Host) {
        if let image = live.handOver(host.id) { store.imagery.hold(image, for: host) }
    }
    #endif

    /// Les ordinateurs qui savent le faire, en ligne et à soi.
    /// `during` : même pendant une session ouverte sur lui.
    func able(_ h: Host, _ what: NearWhat = .screen, during: Bool = false) -> Bool {
        #if DEBUG
        if demo { return store.status[h.id]?.online == true }
        #endif
        guard !store.watchOnly(h), let s = store.status[h.id], s.online == true else { return false }
        return (during ? s.info?.nearDuring : s.info?.near)?.contains(what) == true
    }

    /// Ceux à qui proposer cet appareil ; vide, la commande ne se montre pas.
    var computers: [Host] { store.ordered.filter { able($0) } }

    /// L'empreinte de chaque ordinateur ; retiré de l'app, ses accords s'effacent avec lui.
    private var known: [UUID: String] = [:]
    func forgetRemoved() {
        let now = Dictionary(store.hosts.compactMap { h in h.consoleFingerprint.map { (h.id, $0) } }) { a, _ in a }
        for (id, print) in known where store.host(id) == nil && !now.values.contains(print) { center.forget(fingerprint: print) }
        known = now
    }

    /// Ce que l'appareil peut recevoir a changé, ou les ordinateurs.
    func refresh() {
        forgetRemoved()
        guard !away else { return }
        let list = store.ordered.filter { h in NearWhat.offered.contains { able(h, $0) } }.compactMap { h -> NearComputer? in
            guard let fp = h.consoleFingerprint, !store.demo || h.id == store.trialHost, let console = console(h) else { return nil }
            return NearComputer(id: h.id.uuidString, name: h.name, fingerprint: fp, console: console)
        }
        consoles = consoles.filter { id, _ in list.contains { $0.id == id.uuidString } }
        guard !list.isEmpty else { return center.stop() }
        // En session, l'appareil ne reçoit rien : il répond seulement pour la sienne.
        #if os(tvOS)
        let can = NearWhat.offered
        #else
        let can = NearWhat.offered + [.live]
        #endif
        center.start(list, NearHello(screen: screen(), can: free() ? can : []))
    }

    private func console(_ h: Host) -> ConsoleClient? {
        let path = "\(h.address):\(h.consolePort):\(h.username):\(h.consoleFingerprint ?? ""):\(store.status[h.id]?.away == true):\(h.account != nil)"
        if let kept = consoles[h.id], kept.path == path { return kept.console }
        guard let made = store.console(for: h) else { return nil }
        consoles[h.id] = (path, made)
        return made
    }
}

extension NearWhat {
    /// Ce que l'app sait faire aujourd'hui.
    #if os(tvOS)
    // L'Apple TV rend la session, et ne la reçoit pas encore (docs/envoyer.md).
    static let offered: [NearWhat] = [.screen]
    #else
    static let offered: [NearWhat] = [.screen, .session]
    #endif
}

#if !os(tvOS)
extension NearCenter {
    /// « Appareils acceptés », dans les réglages de l'app.
    var lines: [AppDesk.Accepted] {
        accepted.map { c in
            .init(id: c.id, name: c.from?.name ?? c.computerName,
                  detail: c.never ? Near.word("accepted_never", ["computer": c.computerName]) : c.from == nil ? Near.word("accepted_here") : Near.word("accepted_from", ["computer": c.computerName]),
                  icon: c.from == nil ? .displays : .ecranplus)
        }
    }

    func drop(_ line: String) {
        if let c = accepted.first(where: { $0.id == line }) { revoke(c) }
    }
}
#endif
