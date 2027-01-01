// Les jeux et les apps d'un ordinateur, à l'accueil (docs/titres.md,
// docs/link-ui.md « Jeux et apps à l'accueil »). La liste vient du cœur, gardée
// sur l'appareil : la rangée reste là, ordinateur éteint.
// Mac, iPhone, iPad, Apple TV.

import Foundation
import KyberKit

struct GameTitle: Identifiable, Equatable {
    let id: String
    let name: String
    /// `steam`, `epic`, `gog`, `ubisoft` ou `app` ; `source` : son nom affiché.
    let origin: String
    var source: String
    let isApp: Bool
    /// La jaquette (un carré pour une app), et l'image large d'un jeu (maquettes).
    let cover: URL?
    let art: URL?
    /// « Hier, 1 h 20 ».
    var lastPlayed: String?
    /// Sans jaquette, l'app la dessine : ces lettres, une teinte parmi huit.
    var initials = ""
    var tint = 0
    /// La jaquette elle-même : les apps d'un prêt, jamais gardées sur l'appareil.
    var data: Data?
}

extension GameTitle {
    init(_ t: HomeTitle) {
        self.init(id: t.id, name: t.name, origin: t.source, source: t.sourceText, isApp: !t.game, cover: t.image, art: nil,
                  lastPlayed: t.when, initials: t.initials, tint: t.tint, data: t.data)
    }
}

@MainActor
final class TitleStore: ObservableObject {
    enum Shelf: Equatable {
        case reading
        /// Du plus récent au plus ancien.
        case titles([GameTitle])

        /// La jaquette du titre de ce nom.
        func cover(named n: String) -> URL? {
            guard case let .titles(l) = self else { return nil }
            return l.first { $0.name.caseInsensitiveCompare(n) == .orderedSame }?.cover
        }
    }

    /// Ce que l'accueil doit savoir en plus de la liste.
    private struct Extra: Equatable {
        /// Déjà dans l'ordre de l'accueil (le cœur) : rien à retrier.
        var sorted = false
        /// Le premier se reprend (« Reprendre »).
        var resumes = true
        /// Un invité voit les titres sans pouvoir les ouvrir.
        var opens = true
        /// Les apps d'un ordinateur emprunté : ouvertes sans favoris.
        var lent = false
        /// Des titres laissés de côté, à dire sous « Tout voir ».
        var note: String?
    }

    /// Un titre choisi, ordinateur éteint : il s'ouvrira quand celui-ci répondra.
    struct Planned: Equatable {
        let host: UUID
        let title: GameTitle
        /// Au bout de deux minutes, l'app l'oublie : il ne s'ouvre jamais seul bien après.
        var since = Date()
    }

    @Published private(set) var shelves: [UUID: Shelf] = [:]
    @Published private(set) var favorites: [UUID: Set<String>] = [:]
    @Published private var extras: [UUID: Extra] = [:]
    @Published var planned: Planned?

    /// Ce que fait l'app d'un titre choisi, et la réponse d'un ordinateur.
    var open: (GameTitle, UUID) -> Void = { _, _ in }
    var starred: (GameTitle, UUID, Bool) -> Void = { _, _, _ in }
    /// La console d'un ordinateur, pour garder un favori chez lui.
    var console: (UUID) -> ConsoleClient? = { _ in nil }
    /// Un favori refusé par l'ordinateur : pourquoi.
    var refused: (String) -> Void = { _ in }
    /// Quand la liste de chaque ordinateur est arrivée ou a changé d'ordre.
    private var moved: [UUID: TimeInterval] = [:]
    private var live = false
    private var syncing: Set<UUID> = []

    // MARK: Le cœur

    /// Au lancement : la copie de l'appareil, à l'écran avant toute réponse.
    func start(_ hosts: [UUID], directory: URL) {
        live = true
        Task {
            await Task.detached(priority: .userInitiated) {
                Titles.open(directory: directory)
                Titles.keepOnly(hosts.map(\.uuidString))
            }.value
            for id in hosts { await reload(id) }
        }
    }

    /// Un dossier privé de l'app, hors d'iCloud et des sauvegardes.
    static var directory: URL {
        #if os(tvOS)
        let base = FileManager.SearchPathDirectory.cachesDirectory
        #else
        let base = FileManager.SearchPathDirectory.applicationSupportDirectory
        #endif
        return FileManager.default.urls(for: base, in: .userDomainMask)[0].appendingPathComponent("KyberNow/Titres", isDirectory: true)
    }

    /// L'ordinateur a répondu : sa liste si elle a changé, puis les images qui manquent.
    func answered(_ id: UUID, _ console: ConsoleClient) {
        guard live, syncing.insert(id).inserted else { return }
        Task {
            defer { syncing.remove(id) }
            if (try? await console.syncTitles(computer: id.uuidString)) == true { await reload(id) }
        }
    }

    /// L'ordinateur est retiré de l'app : ses titres et leurs images partent.
    func forget(_ id: UUID) {
        set(nil, for: id)
        if planned?.host == id { planned = nil }
        guard live else { return }
        Task.detached { Titles.forget(computer: id.uuidString) }
    }

    private func reload(_ id: UUID) async {
        show(await Task.detached(priority: .userInitiated) { Titles.view(computer: id.uuidString) }.value, for: id)
    }

    /// Les apps qu'un ami prête, demandées à l'ouverture de sa carte.
    func showLent(_ v: HomeTitles?, for id: UUID) {
        guard let v else { return set(nil, for: id) }
        show(v, for: id)
        if extras[id]?.lent != true { extras[id]?.lent = true }
    }

    private func show(_ v: HomeTitles, for id: UUID) {
        let shelf: Shelf? = switch v.shelf {
        case .hidden: nil
        case .reading: .reading
        case .empty: .titles([])
        case .ready: .titles(v.titles.map(GameTitle.init))
        }
        let extra = Extra(sorted: true, resumes: v.resume != nil && v.titles.first?.id == v.resume, opens: v.canLaunch, note: v.note)
        let stars = Set(v.titles.filter(\.favourite).map(\.id)), before = ordered(id).map(\.id)
        defer { if ordered(id).map(\.id) != before { settles(id) } }
        if shelves[id] != shelf { shelves[id] = shelf }
        if favorites[id] != stars { favorites[id] = stars }
        if extras[id] != extra { extras[id] = extra }
    }

    // MARK: Les vues

    /// La vitrine et les démonstrations : une liste donnée.
    func set(_ shelf: Shelf?, favorites f: Set<String> = [], for id: UUID) {
        shelves[id] = shelf
        favorites[id] = f
        extras[id] = nil
    }

    #if DEBUG
    /// Vitrine : aucune rangée de titres, comme face à une Station d'avant.
    func forget() { shelves = [:] }
    #endif

    func isFavorite(_ title: GameTitle, of id: UUID) -> Bool { favorites[id]?.contains(title.id) == true }
    func resumes(_ id: UUID) -> Bool { extras[id]?.resumes ?? true }
    func opens(_ id: UUID) -> Bool { extras[id]?.opens ?? true }
    func lent(_ id: UUID) -> Bool { extras[id]?.lent ?? false }
    func note(_ id: UUID) -> String? { extras[id]?.note }

    /// La rangée ou « Tout voir » arrive, ou change : une demi-seconde sans appui.
    /// Un double appui sur « Tout voir » n'ouvre pas le titre qui se pose dessous,
    /// et une jaquette qui change de place ne prend pas l'appui d'une autre.
    func settles(_ id: UUID) { moved[id] = ProcessInfo.processInfo.systemUptime }
    func settling(_ id: UUID) -> Bool { ProcessInfo.processInfo.systemUptime - (moved[id] ?? -1) < 0.5 }
    /// L'appui sur une jaquette, ou sur son étoile.
    func choose(_ title: GameTitle, _ id: UUID) { if !settling(id) { open(title, id) } }
    func star(_ title: GameTitle, of id: UUID) { if !settling(id) { toggleFavorite(title, of: id) } }

    func toggleFavorite(_ title: GameTitle, of id: UUID) {
        guard opens(id), !lent(id) else { return }
        let before = ordered(id).map(\.id)
        defer { if ordered(id).map(\.id) != before { settles(id) } }
        let on = !isFavorite(title, of: id)
        // Tout de suite à l'écran ; la réponse remet la liste dans son ordre.
        if on { favorites[id, default: []].insert(title.id) } else { favorites[id]?.remove(title.id) }
        starred(title, id, on)
        guard live, let console = console(id) else { return }
        Task {
            do { show(try await console.setFavourite(computer: id.uuidString, title: title.id, on), for: id) } catch {
                await reload(id)
                if let why = (error as? TitlesError)?.message, !why.isEmpty { refused(why) }
            }
        }
    }

    /// Celui que l'on reprend, puis les favoris, puis les plus récents.
    func ordered(_ id: UUID) -> [GameTitle] {
        guard case let .titles(all)? = shelves[id], let first = all.first else { return [] }
        if extras[id]?.sorted == true { return all }
        let rest = all.dropFirst()
        return [first] + rest.filter { isFavorite($0, of: id) } + rest.filter { !isFavorite($0, of: id) }
    }
}
