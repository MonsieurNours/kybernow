// Les réglages branchés sur l'app : ce que ce Mac garde pour un ordinateur, et
// ce que la Station de cet ordinateur ouvre à un appareil de confiance
// (docs/droits.md). Un changement se voit tout de suite, puis la Station
// répond ; refusé, il revient en arrière et la raison s'affiche.

#if os(macOS)
import AppKit
import Combine
import ServiceManagement
#endif
import AVFoundation
import KyberKit
import SwiftUI

/// Les réglages de l'ordinateur, lus et changés par sa Station.
@MainActor
final class StationDesk: ObservableObject {
    @Published private var changes = RgChanges()
    /// Tous les réglages, avec les changements qui attendent leur réponse.
    var all: RgJSON { changes.shown }
    /// Ce que cet appareil peut faire, par ce chemin.
    @Published private(set) var rights: ComputerRights?
    @Published var apps = RgJSON()
    @Published var devices = RgJSON()
    @Published var friends = RgJSON()
    @Published var share = RgJSON()
    @Published var recordings = RgJSON()
    @Published var titles: RgTitles?
    /// La dernière lecture a échoué : pourquoi.
    @Published var failed: String?
    @Published var busy = ""
    @Published var chosen = ""
    @Published var presented: String?
    /// L'ordinateur dont on essaie le réveil depuis celui-ci.
    @Published var tried: UUID?
    /// Les changements partent l'un après l'autre, dans l'ordre des clics.
    private var queue: Task<Void, Never>?

    /// Une route, sa réponse ; un refus se retient et se dit.
    private func call(_ console: ConsoleClient?, _ method: String, _ path: String, _ body: [String: Any]? = nil) async -> RgJSON? {
        guard let console else { return nil }
        func send(_ body: [String: Any]?) async throws -> RgJSON { RgJSON(data: try await console.computer(method, path, body: body.flatMap { try? JSONSerialization.data(withJSONObject: $0) })) }
        do { return try await send(body) } catch let e as ComputerRefusal {
            // La Station veut un accord : elle dit pourquoi.
            if e.kind == "confirm" { return await confirm(e.text) ? try? await send((body ?? [:]).merging(["confirm": true]) { $1 }) : nil }
            if method == "GET", path.isEmpty { failed = e.text }
            if method != "GET" { tell(e.text) }
        } catch { if method != "GET" { tell(error.localizedDescription) } else if path.isEmpty { failed = error.localizedDescription } }
        return nil
    }

    /// Relit tout : les droits d'abord, puis les réglages s'ils se lisent d'ici.
    /// Appelé à l'ouverture, au retour dans l'app et à chaque rubrique : un droit
    /// donné dans Admin entre-temps ouvre la page tout de suite.
    func load(_ console: ConsoleClient?, _ id: UUID) async {
        guard let console else { return }
        let since = changes.turn
        do {
            let info = try await console.info()
            rights = info.rights
            Self.app?.store.seen(info, id)
        } catch {
            failed = error.localizedDescription
            return
        }
        failed = nil
        guard rights?.isReadable == true else { return changes = RgChanges() }
        if let j = await call(console, "GET", "") { changes.read(j, since: since) }
    }

    var gate: String? { rights?.settings }

    /// Ce qu'une rubrique lit en plus.
    func load(_ s: RgSection, _ console: ConsoleClient?) async {
        guard rights?.isReadable == true else { return }
        switch s {
        case .apps:
            if let j = await call(console, "GET", "apps/devices") { devices = j }
            if let j = await call(console, "GET", "apps") { apps = j }
            // Une Station d'avant les titres refuse : leurs lignes ne viennent pas.
            if let console { titles = (try? await console.titlesSettings()).map(RgTitles.init) }
        case .invites: if let j = await call(console, "GET", "share") { share = j }
        case .pret:
            if let j = await call(console, "GET", "lend/friends") { friends = j }
            if apps.root.count == 0, let j = await call(console, "GET", "apps") { apps = j }
        case .videos: if let j = await call(console, "GET", "recordings") { recordings = j }
        default: break
        }
    }

    /// `path` : la route ; `place` : où la valeur se lit dans tous les réglages.
    /// Montré tout de suite ; refusé, lui seul revient en arrière.
    func put(_ console: ConsoleClient?, _ id: UUID, _ path: String, _ body: [String: Any], _ place: String, _ value: Any?) {
        let mine = changes.begin(place, value), before = queue
        queue = Task {
            await before?.value
            let reply = await call(console, "PUT", path, body)
            if let reply {
                changes.accepted(mine)
                if path == "share" { share = reply }
            } else { changes.refused(mine) }
            // Refusé, le droit a peut-être changé ; sinon, une lecture après le dernier suffit.
            if reply == nil || mine == changes.turn { await load(console, id) }
        }
    }

    #if os(macOS)
    private static var app: AppModel? { AppModel.shared }
    private func confirm(_ words: String) async -> Bool {
        let a = NSAlert()
        a.messageText = words
        a.addButton(withTitle: String(localized: "Continuer")); a.addButton(withTitle: String(localized: "Annuler"))
        a.cancelsByDefault()
        return a.runModal() == .alertFirstButtonReturn
    }
    #else
    private static var app: AppModel? { AppModel.shared }
    /// La question de la Station, posée par la page (`StationAsking`).
    struct Question { let words: String, answer: (Bool) -> Void }
    @Published var question: Question?
    private func confirm(_ words: String) async -> Bool {
        await withCheckedContinuation { c in
            question?.answer(false)
            question = Question(words: words) { [weak self] yes in self?.question = nil; c.resume(returning: yes) }
        }
    }
    /// Une vidéo reçue : à lire, ou à confier au système (Fichiers, Photos, un message).
    struct Received: Identifiable {
        let id = UUID()
        let file: URL
        let play: Bool
    }
    @Published var received: Received?
    #endif
    private func tell(_ words: String) { Self.app?.show(words, warning: true) }

    func send(_ console: ConsoleClient?, _ method: String, _ path: String, _ body: [String: Any]? = nil, _ take: @escaping (StationDesk, RgJSON) -> Void) {
        Task { if let j = await call(console, method, path, body) { take(self, j) } }
    }

    // MARK: Les vidéos

    /// Ce qui descend, par nom : la part reçue ; nil, le réseau est coupé.
    @Published private(set) var downloads: [String: Double?] = [:]
    private let stops = Stops()
    /// Lu par le fil du transfert.
    private final class Stops: @unchecked Sendable {
        private let lock = NSLock()
        private var names: Set<String> = []
        func set(_ n: String, _ on: Bool) { lock.withLock { if on { names.insert(n) } else { names.remove(n) } } }
        func has(_ n: String) -> Bool { lock.withLock { names.contains(n) } }
    }
    private final class Pace: @unchecked Sendable { var bytes: UInt64 = 0, moved = Date(), told = Date.distantPast }

    /// La vidéo, dans Téléchargements : le même appel reprend là où il en était.
    /// `play` : l'ouvrir ensuite, sinon la montrer dans le Finder.
    func download(_ console: ConsoleClient?, _ name: String, play: Bool) {
        guard let console, downloads[name] == nil, let folder = Self.folder else { return }
        let to = folder.appending(path: URL(filePath: name).lastPathComponent)
        guard ReceivedVideo.name(name) else { return tell(Self.notVideo) }
        // Déjà là, entière : rien à refaire.
        if FileManager.default.fileExists(atPath: to.path) { return show(to, play) }
        downloads[name] = .some(0)
        stops.set(name, false)
        let stops = stops, pace = Pace()
        Task {
            do {
                let done = try await console.downloadRecording(name, to: to) { got, total in
                    let now = Date()
                    if got != pace.bytes { (pace.bytes, pace.moved) = (got, now) }
                    if now.timeIntervalSince(pace.told) > 0.25 {
                        pace.told = now
                        let part: Double? = now.timeIntervalSince(pace.moved) > 3 ? nil : total > 0 ? Double(got) / Double(total) : 0
                        Task { @MainActor [weak self] in if self?.downloads[name] != nil { self?.downloads[name] = .some(part) } }
                    }
                    return !stops.has(name)
                }
                downloads[name] = nil
                if done { show(to, play) }
            } catch {
                downloads[name] = nil
                tell(error.localizedDescription)
            }
        }
    }

    #if os(macOS)
    private static var folder: URL? { AppModel.demo ? FileManager.default.temporaryDirectory : FileManager.default.urls(for: .downloadsDirectory, in: .userDomainMask).first }
    #else
    /// Dans le cache de l'app : la personne la range elle-même où elle veut.
    private static var folder: URL? { FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first }
    #endif

    func stopDownload(_ name: String) { stops.set(name, true) }
    private static var notVideo: String { String(localized: "Ce fichier n'est pas une vidéo MP4 : KyberNow Link ne l'ouvre pas.") }
    /// Le nom et le contenu viennent de l'ordinateur : on n'ouvre qu'une vidéo.
    #if os(macOS)
    private func show(_ file: URL, _ play: Bool) {
        if AppModel.demo { return AppModel.shared.show(file.lastPathComponent) }
        guard play else { return NSWorkspace.shared.activateFileViewerSelecting([file]) }
        guard ReceivedVideo.opens(file) else { return tell(Self.notVideo) }
        NSWorkspace.shared.open(file)
    }
    #else
    private func show(_ file: URL, _ play: Bool) {
        guard ReceivedVideo.opens(file) else { return tell(Self.notVideo) }
        received = Received(file: file, play: play)
    }
    #endif

    // MARK: Les titres

    private var titleTurn = 0

    /// Montré tout de suite, puis ce que répond la Station au dernier changement ;
    /// refusé, on relit : les autres changements restent.
    func titles(_ console: ConsoleClient, _ change: (inout RgTitles) -> Void, _ send: @escaping () async throws -> TitlesSettings) {
        if var now = titles { change(&now); titles = now }
        titleTurn += 1
        let mine = titleTurn, before = queue
        queue = Task {
            await before?.value
            do {
                let now = try await send()
                if mine == titleTurn { titles = RgTitles(now) }
            } catch {
                tell((error as? TitlesError)?.message ?? error.localizedDescription)
                if mine == titleTurn, let now = try? await console.titlesSettings() { titles = RgTitles(now) }
            }
        }
    }

    /// Une action qui dure : le mot du bouton change le temps qu'il faut.
    func during(_ name: String, _ work: @escaping () async -> Void) {
        guard busy.isEmpty else { return }
        busy = name
        Task { await work(); if busy == name { busy = "" } }
    }
}

// MARK: - Ce que toutes les apps lisent et demandent

extension StationDesk {
    /// Ce que l'ordinateur dit de lui, dans la page. `names` : les noms de cet
    /// appareil ; `live` : sa session est ouverte ici.
    func fill(_ d: inout ComputerDesk, _ host: Host, _ info: HostInfo?, _ status: HostStatus?, store: HostStore, names: [String], live: Bool) {
        d.json = all
        (d.apps, d.friends, d.share, d.recordings) = (apps, friends, share, recordings)
        d.devices = devices
        d.chosenDevice = chosen.isEmpty ? devices.list("devices").first { names.contains($0.text("name") ?? "") }?.text("id") ?? "" : chosen
        d.busy = busy
        d.hostName = all.text("lend.host_name").flatMap { $0.isEmpty ? nil : $0 } ?? all.text("lend.host_default") ?? ""
        d.freeSpace = recordings.any("free").flatMap { ($0 as? NSNumber)?.int64Value }.map { $0.formatted(.byteCount(style: .file)) }
        d.presented = presented.map(Fingerprint.short)
        d.titles = titles
        d.downloads = downloads.mapValues { $0.map { String(localized: "Téléchargement : \($0.formatted(.percent.precision(.fractionLength(0))))") } ?? String(localized: "En attente du réseau…") }
        d.lock = switch StationGate.of(alive: d.alive, settings: gate, read: all.root.count > 0, failed: failed) {
        case .open: nil
        case .lent: .lent(title: LentHome.view(of: host.id, in: store).map(LentHome.line) ?? rg("section.pret.title"), text: rights?.text ?? "")
        case .untrusted: .untrusted
        case .invited: .other(title: rg("trust.manque"), text: rights?.text ?? "")
        case .tooOld: .other(title: String(localized: "KyberNow Station est trop ancienne"), text: rights?.text ?? "")
        case .offline: .offline
        case .loading: .loading
        case let .failed(why): .other(title: String(localized: "\(host.name) ne répond pas"), text: why)
        }
        d.trusted = rights?.isOpen == true
        // Connexion directe : absente face à une Station d'avant, grisée si Admin ne l'autorise pas.
        d.direct = host.settings.direct
        d.directKnown = info?.direct != nil
        d.directForAll = d.trusted && info?.direct?.allowed == false && all.bool("away.remote_access") == true
        d.directAllowed = info?.direct?.allowed ?? true || all.bool("away.direct") == true
        d.directGrant = d.directForAll && !d.directAllowed
        d.accessWords = rg(d.trusted ? "computerCard.acces" : "computerCard.accesNon")
        d.canRestart = rights?.restart ?? store.mayRestart(host)
        d.canUpdate = rights?.update ?? store.mayUpdate(host)
        let away = status?.away == true, known = store.stationInfo(host), j = all
        if !d.canRestart || !d.canUpdate { d.restartRefused = away || store.viaRelay(host) ? StationText.viaRelay : rights.flatMap { $0.text.isEmpty ? nil : $0.text } }
        d.release = .of(available: j.bool("update.available") ?? known?.updateAvailable ?? false, version: j.text("update.latest") ?? known?.updateVersion,
                        installable: j.bool("update.installable") ?? known?.installable ?? false, requiresSetup: j.bool("update.requires_setup") ?? known?.requiresSetup ?? false,
                        mayUpdate: d.canUpdate, away: away)
        if case let .ready(v, true) = d.release { d.releaseNote = StationOffer.awayNote(version: v) }
        switch store.stationTasks[host.id] {
        case .restarting?: d.stationTask = rg("stationUpdate.redemarre")
        case .updating?: d.stationTask = rg("stationUpdate.cours")
        case let .failed(t)?: (d.stationTask, d.stationTaskFailed) = (t, true)
        default: break
        }
        // Le réveil
        d.canWake = store.canWake(host)
        d.wake = d.canWake ? [.init(id: host.id.uuidString, name: host.name)] : []
        d.wakeArmed = info?.wake.contains { $0.armed != false } ?? d.canWake
        d.wakers = all.list("waking.computers").filter { $0.bool("wakes_this") == true }.map { .init(id: $0.text("id") ?? "", name: $0.text("name") ?? "") }
        d.wokenBy = all.text("waking.by")
        if !d.alive, let choice = Wake.choice(host.wake ?? [], name: host.name) {
            d.wokenBy = choice.by
            d.wakerNote = choice.text
            // Endormi, il ne dit plus qui il connaît : les autres ordinateurs de ce Mac.
            if d.wakers.isEmpty { d.wakers = store.hosts.compactMap { h in h.id == host.id ? nil : h.consoleFingerprint.map { .init(id: Self.name($0), name: h.name) } } }
        }
        if store.waking.contains(host.id) { d.waking = (.attente, store.wakeHelpers[host.id]); d.wakeText = store.wakeUnsent.contains(host.id) ? store.wakeNotes[host.id] : nil }
        else if store.unanswered.contains(host.id) { d.waking = (.rien, store.wakeHelpers[host.id]); d.wakeText = store.wakeHelpers[host.id] == nil ? store.wakeNotes[host.id] : nil }
        else if !d.alive, !d.canWake { d.wakeText = rg("wake.aucun") }
        // Celui-ci est allumé : de quoi essayer d'en réveiller un autre.
        if d.alive, all.has("waking"), let other = tried.flatMap(store.host) ?? store.hosts.first(where: { $0.id != host.id && store.status[$0.id]?.online == false && store.canWake($0) }) {
            d.sleeper = .init(id: other.id.uuidString, name: other.name)
            if store.waking.contains(other.id) { d.waking = (store.wakeNotes[other.id] == nil ? .envoi : .attente, host.name); d.wakeText = store.wakeNotes[other.id] }
            else if store.unanswered.contains(other.id) { d.waking = (.rien, host.name); d.wakeText = store.wakeNotes[other.id] }
            else if tried == other.id, store.status[other.id]?.online == true { d.waking = (.ligne, host.name) }
        }
        // Le prêt et le partage
        if let v = LentHome.view(of: host.id, in: store), let b = v.borrower { d.borrower = (b.name, b.until.map { $0.formatted(date: .omitted, time: .shortened) }) }
        d.canShare = live
        d.shareNote = live ? String(localized: "Hors de chez vous, vous acceptez chaque invité avant qu'il entre.") : d.shareNote
    }

    /// L'empreinte d'une Station telle que les Stations se nomment entre elles.
    private static func name(_ fingerprint: String) -> String {
        String((fingerprint.lowercased().hasPrefix("sha256:") ? fingerprint.dropFirst(7) : fingerprint[...]).lowercased().filter(\.isHexDigit))
    }

    /// Ce que la Station fait elle-même ; faux : à l'app de le faire.
    func act(_ a: ComputerDesk.Act, _ host: Host, store: HostStore, _ console: ConsoleClient?) -> Bool {
        switch a {
        case .trust: Task { if let p = await store.presentedFingerprint(of: host) { store.trust(fingerprint: p, for: host); self.presented = nil } }
        case let .rename(n): if var h = store.host(host.id) { h.name = n; store.update(h) }
        case let .tint(t): if var h = store.host(host.id) { h.tint = t.rawValue; store.update(h) }
        case .wake: store.wake(host)
        case .stopWaking: store.stopWaking(host)
        case let .tryWake(id): if let other = UUID(uuidString: id).flatMap(store.host) { self.tried = other.id; store.wake(other, by: host) }
        case .tryScreen: self.during("essai") { self.send(console, "POST", "screen/try") { _, _ in }; try? await Task.sleep(for: .seconds(15)) }
        case .restoreScreens: self.send(console, "POST", "screen/restore") { _, _ in }
        case .restart: store.restartStation(host)
        case .update: store.updateStation(host)
        case .check: self.during("version") { _ = try? await console?.stationCheck(); await store.refresh(host); await self.load(console, host.id) }
        case .shareStop: self.send(console, "DELETE", "share") { $0.share = $1 }
        case .shareCode: self.send(console, "POST", "share/code") { $0.share = $1 }
        case let .guest(id, action): self.send(console, "POST", "share/guest/\(id)/\(action)") { $0.share = $1 }
        case let .guestRole(id, role): self.send(console, "POST", "share/guest/\(id)", ["role": role]) { $0.share = $1 }
        case let .guestOut(id): self.send(console, "DELETE", "share/guest/\(id)") { $0.share = $1 }
        case .takeBack: Task { if let e = await store.takeBack(host, now: false) { Self.app?.show(e, warning: true) } }
        case let .launch(device, l): self.send(console, "PUT", "apps/devices/\(device)", ["launch": l ?? NSNull()]) { $0.devices = $1 }
        case let .friendSlots(id, slots): self.send(console, "PUT", "lend/friends/\(id)", ["slots": slots]) { d, _ in Task { await d.load(.pret, console) } }
        case let .play(n): self.download(console, n, play: true)
        case let .download(n): self.download(console, n, play: false)
        case let .stopDownload(n): self.stopDownload(n)
        case let .deleteRecording(n): self.send(console, "DELETE", "recordings/files/\(n.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? n)") { $0.recordings = $1 }
        case let .folder(f): self.put(console, host.id, "recordings", ["folder": f], "recordings.folder", f)
        case let .wokenBy(id):
            if let console { self.put(console, host.id, "wake/by", ["computer": id ?? NSNull()], "waking.by", id); return true }
            // Il dort : ce Mac garde le choix avec ses cartes, et le lui dira à son retour.
            if var h = store.host(host.id), let cards = Wake.choose(h.wake ?? [], by: id) { h.wake = cards; store.update(h) }
        case let .titlesShow(on): if let console { self.titles(console, { $0.show = on }) { try await console.setTitlesShown(on) } }
        case let .titlesGuests(i): if let console { self.titles(console, { $0.guests = i }) { try await console.setTitlesGuests(TitlesGuests.allCases[i]) } }
        case let .titleShown(id, on): if let console { self.titles(console, { t in if let i = t.list.firstIndex(where: { $0.id == id }) { t.list[i].shown = on } }) { try await console.setTitle(id, shown: on) } }
        case let .titleFavourite(id, on):
            if let console { self.titles(console, { t in if let i = t.list.firstIndex(where: { $0.id == id }) { t.list[i].favourite = on } }) {
                _ = try await console.setFavourite(computer: host.id.uuidString, title: id, on)
                return try await console.titlesSettings()
            } }
        case let .refresh(section): Task { await self.load(section, console) }
        default: return false
        }
        return true
    }
}

#if os(macOS)
struct ComputerSettings: View {
    let hostID: UUID
    /// Ce que les jeux voient des manettes, si une session de cet ordinateur est ouverte.
    @State private var reading: PadReading?
    @ObservedObject private var app = AppModel.shared
    @ObservedObject private var store = AppModel.shared.store
    @StateObject private var station = StationDesk()
    @State private var section = RgSection.image
    @State private var query = ""
    @State private var aim: String?
    @State private var wired = NetworkLink.shared.wired
    @State private var trusted = ImmersiveKeyboard.trusted
    @State private var micDenied = false
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        if let host = store.host(hostID) { page(host) } else { Color.clear.onAppear { app.route = .home } }
    }

    private func page(_ host: Host) -> some View {
        let desk = desk(host)
        return RgShell(groups: groups(desk), selection: section.rawValue, admin: { app.openAdmin(host) }, query: $query, hits: desk.search(query), back: { app.route = .home },
                go: { section = RgSection(rawValue: $0) ?? .image; aim = nil }, aim: { section = $0.section; aim = $0.id }) {
            RgComputerHead(desk: desk, on: section == .fiche) { section = .fiche; aim = nil }
        } page: { id in RgComputerPage(desk: desk, section: RgSection(rawValue: id) ?? .image) }
        .environment(\.rgAim, aim)
        .knTheme(host.crystal)
        .preferredColorScheme(app.appearance.scheme)
        .frame(minWidth: HomeLayout.minimum.width, minHeight: HomeLayout.minimum.height)
        .overlay(alignment: .bottom) { if let t = app.toast { KNNotice(text: t, warning: app.toastWarning).padding(.bottom, 28).transition(.opacity) } }
        .modifier(StationQuestion(host: host))
        .onReceive(NotificationCenter.default.publisher(for: NetworkLink.changed)) { _ in wired = NetworkLink.shared.wired }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in
            trusted = ImmersiveKeyboard.trusted
            Task { await read(host) }
        }
        // Un droit donné ou retiré dans Admin pendant qu'on est sur la page.
        .onChange(of: store.rights(host)) { _, r in if r != station.rights { Task { await read(host) } } }
        .onAppear { section = app.section; aim = app.settingRow; app.settingRow = nil; app.sessions.session(for: host.id)?.readPads() }
        .onReceive(app.sessions.session(for: host.id)?.$padReading.eraseToAnyPublisher() ?? Just(nil).eraseToAnyPublisher()) { reading = $0 }
        .onChange(of: app.section) { _, s in section = s }
        .onChange(of: section) { _, s in if app.section != s { app.section = s } }
        .task(id: "\(store.status[hostID]?.online == true)") {
            await read(host)
            // Une première lecture ratée se refait toute seule.
            while station.failed != nil, !Task.isCancelled { try? await Task.sleep(for: .seconds(6)); if !Task.isCancelled { await read(host) } }
        }
        .task(id: section) {
            await read(host)
            // Un partage vit tout seul : des gens arrivent, partent, demandent.
            while section == .invites, !Task.isCancelled { try? await Task.sleep(for: .seconds(3)); if station.share.bool("share.open") == true { await station.load(.invites, console(host)) } }
        }
        .task(id: "\(String(describing: store.status[hostID]?.problem))") {
            station.presented = store.status[hostID]?.problem == .certificateChanged ? await store.presentedFingerprint(of: host) : nil
        }
    }

    private func read(_ host: Host) async {
        await station.load(console(host), host.id)
        let d = desk(host)
        if d.lock == nil { app.absentSettings[host.id] = (d.stationVersion, Set(["demarrer", "reveille"].filter { !d.shows($0) } + (d.wakers.isEmpty ? ["reveilpar"] : []))) }
        await station.load(section, console(host))
    }
    private func console(_ host: Host) -> ConsoleClient? { store.status[host.id]?.online == false ? nil : store.console(for: host) }

    private func groups(_ d: ComputerDesk) -> [RgNavGroup] {
        func items(_ l: [RgSection]) -> [RgNavItem] { l.map { .init(id: $0.rawValue, title: d.t("section.\($0.rawValue).title"), icon: $0.icon, locked: d.lock($0).map { $0 != .loading } ?? false) } }
        return [.init(id: 0, title: d.here, items: items(RgSection.device)), .init(id: 1, title: d.name, computer: true, items: items(RgSection.computer))]
    }

    // MARK: Ce que l'on sait

    private func desk(_ host: Host) -> ComputerDesk {
        let status = store.status[host.id], info = status?.info, s = host.settings
        let main = NSScreen.main ?? NSScreen.screens[0], m = DisplayInfo.mode(for: main, codec: s.codec, limit4K: false)
        let caps = DecoderCapabilities.current, hdr = s.hdrState(info, screenHDR: HomeScreen.screenHDR), relay = store.viaRelay(host)
        var d = ComputerDesk(name: host.name, os: info?.os ?? host.os ?? "–", screen: .init(width: m.width, height: m.height, hz: m.refresh))
        d.tint = host.crystal
        d.alive = status?.online != false
        d.isMac = host.isMac
        d.isWindows = (info?.os ?? host.os ?? "").contains("Windows")
        d.gpu = info?.gpu
        d.address = "\(host.address):\(host.consolePort)"
        d.fingerprint = host.consoleFingerprint.map(Fingerprint.short)
        d.stationVersion = info?.stationVersion
        d.settings = s
        let area = main.visibleFrame, k = main.backingScaleFactor
        d.windowSize = (Int(area.width * 0.8 * k) & ~1, Int(area.height * 0.8 * k) & ~1)
        d.link = relay ? .relay : wired ? .cable : .wifi
        if let r = host.relay { d.relayName = r.server }
        if let r = s.auto, r.sameNetwork(relay ? "relay" : CurrentNetwork.name) {
            d.limit = RgJSON(text: r.json).any("measures.bandwidth.mbps").flatMap { ($0 as? NSNumber)?.doubleValue }.map { Int($0.rounded()) }
            d.limitDate = r.at.formatted(.dateTime.day().month(.wide).locale(Locale(identifier: LanguageChoice.effective)))
        }
        if !caps.hevc { d.refused["hevc"] = String(localized: "Ce Mac ne décode pas l'HEVC en matériel.") }
        if !caps.av1 { d.refused["av1"] = String(localized: "Ce Mac ne décode pas l'AV1 en matériel.") } else if info != nil, info?.av1 != true { d.refused["av1"] = host.isMac ? d.t("formats.av1Mac") : rg("formats.av1Non") }
        d.pyrowave = caps.pyrowave && info?.pyrowave?.available == true
        if !caps.pyrowave || info != nil && !d.pyrowave { d.refused["pyrowave"] = d.t("formats.pyroNon") }
        d.hdrShown = hdr.shown
        d.hdrRefused = hdr.shown && !hdr.available ? HDRText.help(hdr) : nil
        d.padsRefused = host.gamepadsAvailable ? nil : LinkText.controllersUnavailable
        d.padParts = (reading?.pads.first { !$0.told.isEmpty }?.told ?? []).compactMap { f in f.name.map { ($0, f.works) } }
        d.immersiveDenied = !trusted
        if micDenied || s.microphone && AVCaptureDevice.authorizationStatus(for: .audio) == .denied { d.micHelp = MicText.permission }
        if let l = LastSessionSummary(host), let median = l.median { d.last = .init(when: l.when, median: median, p95: l.p95, chain: nil) }
        station.fill(&d, host, info, status, store: store, names: [ProcessInfo.processInfo.hostName, Foundation.Host.current().localizedName].compactMap { $0 }, live: app.sessions.session(for: host.id)?.isLive == true)
        d.inSession = app.sessions.live.contains { $0.host.id == host.id }
        d.edit = { change in
            // En session, ce qui peut s'appliquer tout de suite s'applique.
            if let live = app.sessions.session(for: host.id), live.isLive { live.edit(change) } else if var h = store.host(host.id) { change(&h.settings); store.update(h) }
        }
        d.put = { path, body, place, value in station.put(console(host), host.id, path, body, place, value) }
        d.pickDevice = { station.chosen = $0 }
        d.act = { act($0, host) }
        return d
    }

    // MARK: Ce que l'on demande

    private func act(_ a: ComputerDesk.Act, _ host: Host) {
        let console = console(host), s = station
        if s.act(a, host, store: store, console) { return }
        switch a {
        case let .profile(p): app.apply(p, to: host)
        case .test: app.runAutoTest(host)
        case let .hdr(on): app.setHDR(on, for: host)
        case .admin: app.openAdmin(host)
        case .remove: app.route = .home; store.remove(host); app.selectedID = nil
        case .shareStart: app.sessions.session(for: host.id)?.openSharePanel(); app.sessions.session(for: host.id)?.bringToFront()
        case .shareCopy:
            guard let link = s.share.text("share.url") ?? s.share.text("share.link") ?? s.share.text("share.code") else { return }
            NSPasteboard.general.clearContents(); NSPasteboard.general.setString(link, forType: .string)
            s.during("copie") { try? await Task.sleep(for: .seconds(2)) }
        case .lend: lend(host)
        case let .microphone(on):
            if let live = app.sessions.session(for: host.id), live.isLive { return live.setMicrophone(on) }
            guard on else { return change(host) { $0.microphone = false } }
            MicrophoneAccess.request { granted in
                micDenied = !granted
                if granted { change(host) { $0.microphone = true } }
            }
        case .accessibility: ImmersiveKeyboard.openSettings()
        case let .open(there): section = there; aim = nil
        default: break
        }
    }

    private func change(_ host: Host, _ edit: (inout ConnectionSettings) -> Void) { if var h = store.host(host.id) { edit(&h.settings); store.update(h) } }

    /// En session, le panneau « Prêter » de la barre ; sinon, la fenêtre de l'accueil.
    private func lend(_ host: Host) {
        guard let live = app.sessions.session(for: host.id), live.isLive else {
            app.route = .home
            app.selectedID = host.id
            app.lending = host
            return
        }
        live.openLendPanel()
        live.bringToFront()
    }
}

/// « Redémarrer » ou « Mettre à jour » pendant que quelqu'un s'en sert : on demande d'abord.
struct StationQuestion: ViewModifier {
    let host: Host
    @ObservedObject private var store = AppModel.shared.store
    func body(content: Content) -> some View {
        let c = store.stationConfirm.flatMap { $0.hostID == host.id ? $0 : nil }
        content.alert(c?.title ?? "", isPresented: Binding(get: { c != nil }, set: { if !$0 { store.stationConfirm = nil } }), presenting: c) { c in
            Button(c.confirmLabel, role: .destructive) {
                store.stationConfirm = nil
                if c.kind == .restart { store.restartStation(host, force: true) } else { store.updateStation(host, force: true) }
            }
            Button(StationText.cancel, role: .cancel) { store.stationConfirm = nil }
        } message: { c in Text(c.message) }
    }
}
#endif

/// En haut du menu : l'ordinateur, son état, et sa fiche.
struct RgComputerHead: View {
    let desk: ComputerDesk
    let on: Bool
    let open: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        KNPressable(action: open, radius: 9 * u) { s in
            HStack(spacing: 12 * u) {
                KNMiniBlock(side: 48 * u, alive: desk.alive)
                VStack(alignment: .leading, spacing: 0) {
                    KNText(desk.name, .custom(18, weight: 640, width: 110, leading: 1.2, tracking: -0.015), maxLines: 1).frame(maxWidth: .infinity, alignment: .leading)
                    HStack(spacing: 7 * u) {
                        KNDot(state: desk.alive ? .on : .off, text: 14 * u)
                        KNText(desk.alive ? desk.os : Ecran.link("home.states.offline"), .custom(14, leading: 1.35), color: kn.muted, maxLines: 1)
                    }
                }
                KNIcon(.suite, side: KNIcon.side(for: 13) * u, color: kn.faint)
            }
            .padding(.leading, 6 * u).padding(.trailing, 10 * u).frame(minHeight: 62 * u)
            .background { RoundedRectangle(cornerRadius: 9 * u, style: .circular).fill(on || s.hover ? kn.surface : .clear) }
        }
        .accessibilityElement(children: .combine).accessibilityHint(Text(verbatim: rg("fiche"))).accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// En haut du menu des réglages de l'app.
struct RgAppHead: View {
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        HStack(spacing: 12 * u) {
            KNMark(product: .link, side: 36 * u).padding(.leading, 6 * u).padding(.trailing, 4 * u)
            VStack(alignment: .leading, spacing: 0) {
                KNText(rg("app.titre"), .custom(18, weight: 640, width: 110, leading: 1.2, tracking: -0.015), maxLines: 1)
                KNText(rg("vautApp"), .custom(14, leading: 1.35), color: kn.muted, maxLines: 1)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.leading, 6 * u).padding(.trailing, 10 * u).frame(minHeight: 62 * u)
        .accessibilityElement(children: .combine)
    }
}

#if os(macOS)
// MARK: - Réglages de l'app

struct AppSettings: View {
    @ObservedObject private var app = AppModel.shared
    @ObservedObject private var accounts = AppModel.shared.accounts
    @ObservedObject private var cloud = AppModel.shared.cloud
    @ObservedObject private var playstation = AppModel.shared.playstation
    @ObservedObject private var login = LoginItem.shared
    @ObservedObject private var sounds = UISounds.shared
    @ObservedObject private var updates = UpdateChannels.shared
    @AppStorage(UpdateChannels.betaKey) private var beta = false
    @AppStorage(Shortcuts.reminderKey) private var reminder = true
    @State private var section = RgAppSection.comptes
    @State private var query = ""
    @State private var aim: String?
    @State private var language = LanguageChoice.current
    @State private var microphones: [MicDevice] = []
    @State private var microphone = MicrophonePrefs.device
    @State private var echo = MicrophonePrefs.voiceProcessing
    @State private var calibrated = 0
    @State private var journal = false
    @State private var sheet: ShortcutSheet?
    @State private var keys: ShortcutsKeyMonitor?
    @Environment(\.openURL) private var openURL
    private static let launched = LanguageChoice.current

    var body: some View {
        let desk = desk
        RgShell(groups: [.init(id: 0, items: RgAppSection.allCases.filter { $0 != .majapp || desk.updates }.map { .init(id: $0.rawValue, title: desk.t("section.\($0.rawValue).title"), icon: $0.icon) })],
                selection: section.rawValue, admin: nil, query: $query, hits: desk.search(query), back: { app.route = .home },
                go: { section = RgAppSection(rawValue: $0) ?? .comptes; aim = nil },
                aim: { h in section = RgAppSection.allCases.first { $0.lines.contains(h.id) } ?? .comptes; aim = h.id }) {
            RgAppHead()
        } page: { id in RgAppPage(desk: desk, section: RgAppSection(rawValue: id) ?? .comptes) }
        .environment(\.rgAim, aim)
        .knTheme(.spectre)
        .preferredColorScheme(app.appearance.scheme)
        .frame(minWidth: HomeLayout.minimum.width, minHeight: HomeLayout.minimum.height)
        .overlay { if let sheet { ShortcutsOverlay(sheet: sheet, close: closeShortcuts) } }
        .overlay(alignment: .bottom) { if let t = app.toast { KNNotice(text: t, warning: app.toastWarning).padding(.bottom, 28).transition(.opacity) } }
        .onAppear {
            guard let row = app.settingRow else { return }
            app.settingRow = nil
            section = RgAppSection.allCases.first { $0.lines.contains(row) } ?? .comptes
            aim = row
        }
        .onAppear { login.refresh(); microphones = MicrophoneDevices.list(); app.near.center.loadAgreements() }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in login.refresh(); microphones = MicrophoneDevices.list() }
        .onReceive(NotificationCenter.default.publisher(for: HDRCalibrationWindow.changed)) { _ in calibrated += 1 }
    }

    private var desk: AppDesk {
        let info = Bundle.main.infoDictionary, screen = NSScreen.main ?? NSScreen.screens[0], native = DisplayInfo.nativePixels(screen), caps = DecoderCapabilities.current
        var d = AppDesk()
        d.accounts = accounts.accounts.map { .init(id: $0.key, name: $0.displayName, email: $0.name.isEmpty ? "" : $0.email, relay: $0.relayLabel) }
        d.signingIn = accounts.signingIn
        d.icloud = cloud.enabled
        d.icloudNote = cloudNote
        d.sync = accounts.accounts.isEmpty ? nil : accounts.syncSettings
        d.deviceCode = Accounts.deviceCode
        d.language = language == .fr ? 0 : language == .en ? 1 : nil
        d.languageNote = language != Self.launched ? String(localized: "Relancez KyberNow Link pour changer de langue.") : String(localized: "Auto : la langue de macOS. Ce choix ne vaut que pour KyberNow Link.")
        d.appearance = app.appearance
        d.sounds = sounds.on
        d.opensAtLogin = login.enabled
        d.loginNote = login.needsApproval ? String(localized: "À autoriser dans Réglages Système › Général.") : nil
        d.chip = Self.chip
        d.screen = [LinkFormat.dims(native.width, native.height), DisplayInfo.refreshLabel(screen), HDRDisplay.isHDR(screen) ? "HDR" : nil].compactMap { $0 }.joined(separator: " · ")
        let no = String(localized: "Pas sur ce Mac")
        d.decoders = [.init(id: "HEVC", on: caps.hevc, detail: !caps.hevc ? no : caps.hevc444 ? rg("app.decodeL.0.1") : rg("app.decodeOui")), .init(id: "H.264", on: caps.h264, detail: caps.h264 ? rg("app.decodeOui") : no),
                      .init(id: "AV1", on: caps.av1, detail: caps.av1 ? rg("app.decodeL.2.1") : no), .init(id: "PyroWave", on: caps.pyrowave, detail: caps.pyrowave ? rg("app.decodeL.3.1") : no)]
        if HDRDisplay.isHDR(screen), let ref = HDRCalibrationStore.ScreenRef.current(screen) { d.hdr = HDRText.calibrationState(HDRCalibrationStore.luminance(for: ref).calibrated) }
        d.microphones = [MicText.systemDefault] + microphones.map(\.name)
        d.microphone = microphone.flatMap { id in microphones.firstIndex { $0.id == id } }.map { $0 + 1 } ?? 0
        d.echo = echo
        d.reminder = reminder
        d.keysLead = rg("app.avecT")
        d.keys = (0..<10).map { (rg("app.touches.\($0).0"), rg("app.touches.\($0).1")) }.map { $0.0 == "O" ? ("O", Ecran.session("shortcuts.displaysAndOtherComputers")) : $0 } + [("B", Ecran.session("common.openTheSessionBar"))]
        d.psn = playstation.accounts.map { a in .init(id: a.id.uuidString, name: a.name ?? String(localized: "Compte PlayStation"), detail: "", paired: true) }
        d.consoles = playstation.consoles.map { c in .init(id: c.id.uuidString, name: c.name, detail: c.model, paired: playstation.paired.contains(c.id)) }
        d.accepted = app.near.center.lines
        d.version = info?["CFBundleShortVersionString"] as? String ?? "–"
        let v = ProcessInfo.processInfo.operatingSystemVersion
        d.system = "macOS \(v.majorVersion)" + (v.minorVersion > 0 ? ".\(v.minorVersion)" : "")
        d.trial = (info?["KNTrial"] as? String).map { String(localized: "essai \($0)") }
        d.newest = updates.available
        d.updates = !AppSpace.isTrial
        d.beta = beta
        d.journalBusy = journal
        d.set = set
        d.act = act
        return d
    }

    private static let chip: String = {
        var n = 0
        sysctlbyname("machdep.cpu.brand_string", nil, &n, nil, 0)
        var s = [CChar](repeating: 0, count: max(1, n))
        sysctlbyname("machdep.cpu.brand_string", &s, &n, nil, 0)
        return String(cString: s)
    }()

    private var cloudNote: (text: String, warning: Bool)? {
        switch cloud.state {
        case .off: return nil
        case .unavailable: return AppSpace.isTrial ? nil : (String(localized: "Cette version de KyberNow Link n'est pas signée pour iCloud : rien n'est publié."), true)
        case let .failed(m): return (m, true)
        case let .published(n):
            if cloud.signedOut { return (String(localized: "Aucun compte iCloud sur ce Mac : la liste partira à la connexion."), true) }
            return (n == 0 ? String(localized: "Aucun ordinateur à publier pour l'instant.") : n == 1 ? String(localized: "1 ordinateur publié.") : String(localized: "\(n) ordinateurs publiés."), false)
        }
    }

    private func set(_ id: String, _ v: Int) {
        switch id {
        case "icloud": if !AppModel.demo { cloud.enabled = v == 1 }
        case "synchro": accounts.syncSettings = v == 1
        case "langue": language = v == 0 ? .auto : v == 1 ? .fr : .en; LanguageChoice.current = language
        case "apparence": app.appearance = [.system, .light, .dark][v]
        case "sons": sounds.on = v == 1
        case "ouverture": login.set(v == 1)
        case "quelmicro": microphone = v == 0 ? nil : microphones[safe: v - 1]?.id; MicrophonePrefs.device = microphone; app.sessions.all.forEach { $0.microphoneSettingsChanged() }
        case "echo": echo = v == 1; MicrophonePrefs.voiceProcessing = echo; app.sessions.all.forEach { $0.microphoneSettingsChanged() }
        case "rappel": reminder = v == 1
        case "canalapp": beta = v == 1
        default: break
        }
    }

    private func act(_ a: AppDesk.Act) {
        switch a {
        case let .manage(id): if let c = accounts.accounts.first(where: { $0.key == id }), let url = URL(string: c.console) { openURL(url) }
        case let .signOut(id): if let c = accounts.accounts.first(where: { $0.key == id }) { accounts.signOut(c) }
        case let .signIn(relay): app.signIn(relay)
        case .welcome: app.route = .home; app.welcome.replay()
        case .calibrate: HDRCalibrationWindow.open(on: NSApp.keyWindow?.screen ?? NSScreen.main)
        case .shortcuts: if sheet == nil, let s = Shortcuts.sheet(.settings(.mac)) { sheet = s; keys = ShortcutsKeyMonitor(swallow: false) { closeShortcuts() } }
        case .update: app.checkForUpdates()
        case .journal: sendJournal()
        case .licences: if let u = URL(string: "https://github.com/MonsieurNours/kybernow/blob/main/LICENSE") { openURL(u) }
        case .addPSN: app.addConsole()
        case let .pair(id): if let c = playstation.consoles.first(where: { $0.id.uuidString == id }) { playstation.pairing = PairTarget(console: c, live: playstation.live(c)) }
        case let .console(id): if let c = playstation.consoles.first(where: { $0.id.uuidString == id }) { app.openSettings(c) }
        case .send: app.addConsole()
        case let .dropAccepted(id): app.near.center.drop(id)
        case .loginSettings: SMAppService.openSystemSettingsLoginItems()
        }
    }

    private func closeShortcuts() { keys?.stop(); keys = nil; sheet = nil }

    private func sendJournal() {
        journal = true
        Task { @MainActor in
            defer { journal = false }
            guard let url = try? await AppJournal.file(), let v = NSApp.keyWindow?.contentView else { return }
            NSSharingServicePicker(items: [url]).show(relativeTo: NSRect(x: v.bounds.maxX - 180, y: v.bounds.midY, width: 1, height: 1), of: v, preferredEdge: .minY)
        }
    }
}
#endif
