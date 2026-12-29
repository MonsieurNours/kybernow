// Les jeux et les apps d'un ordinateur, à l'accueil (docs/titres.md). Le cœur
// garde la liste et les images de chaque ordinateur sur ce Mac (KyberKit/
// TitlesCore.swift) ; ici, ce que la rangée en montre, quand la relire, et le
// titre choisi pendant que son ordinateur dormait. La vitrine remplit le même
// modèle avec les données des maquettes.

import Combine
import Foundation
import KyberKit

extension GameTitle {
    init(_ t: HomeTitle) {
        self.init(id: t.id, name: t.name, origin: t.source, source: t.sourceText, isApp: !t.game, cover: t.image, art: nil,
                  lastPlayed: t.when.isEmpty || t.when == Ecran.link("titles.jamais") ? nil : t.when, data: t.data, initials: t.initials, hue: t.tint)
    }
}

extension TitleList {
    init(_ v: HomeTitles) {
        titles = v.titles.map(GameTitle.init)
        heading = v.heading
        canLaunch = v.canLaunch
        resume = titles.first { $0.id == v.resume }
        favorites = Set(v.titles.filter(\.favourite).map(\.id))
        sources = v.sources.map { Source(key: $0.key, text: $0.text) }
        note = v.note
    }

    #if DEBUG
    /// Vitrine : le premier est celui que l'on reprend, puis les favoris, puis les récents.
    init(demo all: [GameTitle], favorites f: Set<String>) {
        let rest = all.dropFirst()
        titles = all.prefix(1) + rest.filter { f.contains($0.id) } + rest.filter { !f.contains($0.id) }
        heading = Ecran.link(all.allSatisfy(\.isApp) ? "titles.apps" : "titles.mixte")
        resume = all.first
        favorites = f
        sources = ["steam", "epic", "gog", "ubisoft", "app"].filter { k in all.contains { $0.origin == k } }.map { k in Source(key: k, text: Ecran.link("titles.sources.\(k)")) }
    }
    #endif
}

@MainActor
final class TitleStore: ObservableObject {
    enum Shelf: Equatable {
        case reading, empty
        case titles(TitleList)

        init?(_ v: HomeTitles) {
            switch v.shelf {
            case .hidden: return nil
            case .reading: self = .reading
            case .empty: self = .empty
            case .ready: self = .titles(TitleList(v))
            }
        }

        var list: TitleList? { if case let .titles(l) = self { l } else { nil } }

        /// La jaquette du titre de ce nom.
        func cover(named n: String) -> URL? { list?.titles.first { $0.name.caseInsensitiveCompare(n) == .orderedSame }?.cover }
    }

    /// Un titre choisi pendant que son ordinateur dormait : il s'ouvre quand il répond.
    struct Planned: Equatable { let host: UUID, title: GameTitle, until: Date }

    /// Une rangée par ordinateur ; absente : le bloc prend la place.
    @Published private(set) var shelves: [UUID: Shelf] = [:]
    @Published private(set) var planned: Planned?

    /// L'ordinateur du titre gardé répond.
    var ready: (Host, GameTitle) -> Void = { _, _ in }
    /// Une session est déjà ouverte.
    var busy: () -> Bool = { false }
    /// Un favori refusé : pourquoi.
    var refused: (String) -> Void = { _ in }

    private weak var store: HostStore?
    private var watchers = Set<AnyCancellable>()
    /// Le cœur lit et écrit ses fichiers ici, dans l'ordre, jamais sur le fil de l'interface.
    private let files = DispatchQueue(label: "titres", qos: .userInitiated)
    private var asked: [UUID: Date] = [:], syncing: Set<UUID> = []
    /// Un favori part : une liste lue avant lui ne l'efface pas.
    private var starring: [UUID: Int] = [:]
    /// Le réveil dure deux minutes ; après, rien ne s'ouvre plus de soi-même.
    private static let patience: TimeInterval = 120

    // MARK: Relire

    /// Suit les ordinateurs : la liste de chacun se relit quand il répond, et
    /// part avec lui.
    func follow(_ store: HostStore, folder: URL) {
        self.store = store
        let known = store.hosts.map(\.id.uuidString)
        files.async { Titles.open(directory: folder); Titles.keepOnly(known) }
        store.hosts.forEach { show($0.id) }
        store.$hosts.map { Set($0.map(\.id)) }.removeDuplicates().scan((Set<UUID>(), Set<UUID>())) { ($0.1, $1) }
            .sink { [weak self] before, now in before.subtracting(now).forEach { self?.forget($0) } }.store(in: &watchers)
        store.$status.receive(on: DispatchQueue.main).sink { [weak self] all in self?.answered(all) }.store(in: &watchers)
        // « Ne plus attendre », ou deux minutes sans réponse : le titre n'est plus gardé.
        store.$waking.scan((Set<UUID>(), Set<UUID>())) { ($0.1, $1) }.receive(on: DispatchQueue.main).sink { [weak self] before, now in
            guard let self, let p = planned, before.contains(p.host), !now.contains(p.host), store.status[p.host]?.online != true else { return }
            planned = nil
        }.store(in: &watchers)
    }

    private func answered(_ all: [UUID: HostStatus]) {
        guard let store else { return }
        for (id, s) in all where s.online && s.problem == nil {
            if let p = planned, p.host == id { opens(p) }
            guard !syncing.contains(id), Date().timeIntervalSince(asked[id] ?? .distantPast) > (shelves[id]?.list == nil ? 6 : 20),
                  let host = store.host(id), let console = store.console(for: host) else { continue }
            asked[id] = Date()
            syncing.insert(id)
            Task {
                _ = try? await console.syncTitles(computer: id.uuidString)
                syncing.remove(id)
                show(id)
            }
        }
    }

    /// La rangée, d'après la copie de ce Mac.
    private func show(_ id: UUID) {
        files.async { [weak self] in
            let v = Titles.view(computer: id.uuidString)
            DispatchQueue.main.async { self?.set(v, for: id) }
        }
    }

    private func set(_ v: HomeTitles, for id: UUID) {
        guard store?.host(id) != nil, starring[id, default: 0] == 0 else { return }
        set(Shelf(v), for: id)
    }

    /// Les apps d'un ordinateur emprunté : jamais gardées sur ce Mac.
    func showLent(_ v: HomeTitles?, for id: UUID) {
        guard let v, case var .titles(l)? = Shelf(v) else { return set(nil, for: id) }
        l.lent = true
        set(.titles(l), for: id)
    }

    private func forget(_ id: UUID) {
        shelves[id] = nil
        asked[id] = nil
        if planned?.host == id { planned = nil }
        files.async { Titles.forget(computer: id.uuidString) }
    }

    func set(_ shelf: Shelf?, for id: UUID) { if shelves[id] != shelf { shelves[id] = shelf } }

    #if DEBUG
    /// Vitrine : aucune rangée de titres.
    func forget() { shelves = [:] }
    /// Vitrine : ce titre attend.
    func demoPlan(_ t: GameTitle, on id: UUID) { planned = .init(host: id, title: t, until: .distantFuture) }
    #endif

    // MARK: Garder un titre

    func plan(_ title: GameTitle, on host: Host) {
        let p = Planned(host: host.id, title: title, until: Date().addingTimeInterval(Self.patience))
        planned = p
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.patience) { [weak self] in if self?.planned == p { self?.planned = nil } }
    }

    func dropPlan() { planned = nil }

    private func opens(_ p: Planned) {
        guard let store, let host = store.host(p.host) else { return }
        planned = nil
        Task {
            // Prêté entre-temps ? Son état ne vient qu'avec la réponse entière.
            await store.refresh(host)
            guard TitleChoice.opensKept(until: p.until, now: Date(), online: store.status[host.id]?.online == true, lent: store.lends[host.id]?.isLent == true, busy: busy()) else { return }
            ready(host, p.title)
        }
    }

    // MARK: Favoris

    func isFavorite(_ title: GameTitle, of id: UUID) -> Bool { shelves[id]?.list?.favorites.contains(title.id) == true }

    /// Se voit tout de suite ; la réponse remet la liste dans son ordre.
    func toggleFavorite(_ title: GameTitle, of id: UUID) {
        guard case var .titles(l)? = shelves[id], l.canStar else { return }
        let on = !l.favorites.contains(title.id)
        if on { l.favorites.insert(title.id) } else { l.favorites.remove(title.id) }
        shelves[id] = .titles(l)
        guard let store, let host = store.host(id) else { return }
        guard let console = store.console(for: host) else { return show(id) }
        starring[id, default: 0] += 1
        Task {
            do {
                let v = try await console.setFavourite(computer: id.uuidString, title: title.id, on)
                starring[id, default: 1] -= 1
                set(v, for: id)
            } catch {
                starring[id, default: 1] -= 1
                show(id)
                if let why = (error as? TitlesError)?.message, !why.isEmpty { refused(why) }
            }
        }
    }
}

// MARK: - Ouvrir

extension AppModel {
    /// Les titres des vrais ordinateurs ; une démonstration sans Station n'en a pas.
    func followTitles() {
        #if DEBUG
        guard !Vitrine.on, !Self.demo || store.trialHost != nil else { return }
        #endif
        let folder = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent(AppSpace.folder, isDirectory: true)
        titles.busy = { [weak self] in self?.sessions.isEmpty != true }
        titles.ready = { [weak self] host, title in self?.connect(host, title: title) }
        titles.refused = { [weak self] in self?.show($0, warning: true) }
        titles.follow(store, folder: folder.appendingPathComponent(Self.demo ? "Titres d'essai" : "Titres", isDirectory: true))
    }

    /// Un titre choisi à l'accueil : la session s'ouvre avec lui. Endormi,
    /// l'ordinateur est réveillé et le titre l'attend.
    func open(_ title: GameTitle, on host: Host) {
        switch TitleChoice.of(canLaunch: titles.shelves[host.id]?.list?.canLaunch == true, lent: store.lends[host.id]?.isLent == true,
                              online: store.status[host.id]?.online, canWake: store.canWake(host)) {
        case .nothing: break
        case .open: connect(host, title: title)
        case let .keep(wake):
            titles.plan(title, on: host)
            if store.waking.contains(host.id) { return }
            if wake { store.wake(host) } else { Task { await store.retry(host) } }
        }
    }
}
