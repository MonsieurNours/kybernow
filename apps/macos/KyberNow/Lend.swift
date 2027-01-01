// Prêter l'ordinateur (KyberNow Share) côté app (docs/pret.md ; textes :
// docs/link-ui.md, « Prêt de l'ordinateur », dans LinkUI.swift) : ce que le
// Mac, l'Apple TV, l'iPhone et l'iPad font de la même façon, une seule fois.
// L'ami : les ordinateurs qu'on lui prête (« Ordinateur de {hôte} », ajoutés
// par un lien d'invitation ou « Avec un compte d'ami », à part des
// ordinateurs appairés, mot de passe au trousseau), leur état, et l'emprunt
// (« Préparation de l'ordinateur », « En attente de {hôte}… », les refus du
// cœur) que chaque session d'emprunt mène avant de se connecter. L'hôte : le
// prêt de son ordinateur depuis sa session (code de séance, demandes,
// reprise) et ce que l'accueil en dit. Chaque app dessine ses écrans ; les
// appels et les règles sont ici.

import Combine
import Foundation
import KyberKit

// MARK: - Emprunter

/// Ce qu'il faut pour emprunter : la Station, le code ou le compte, le prénom
/// de l'ami, et {hôte} quand on le sait déjà (l'ordinateur d'un ami). La
/// session d'emprunt y ajoute l'écran de l'appareil (`BorrowRequest`), et le
/// garde pour « Revenir ».
struct BorrowSource: Equatable {
    let target: LendTarget
    let credentials: LendCredentials
    let name: String
    /// {hôte}, s'il est déjà connu (titre de la session avant l'accord).
    var hostHint: String = ""
    /// L'ordinateur de l'accueil d'où vient l'emprunt (son statut est relu à la fin).
    var computer: UUID?
    /// « Revenir » : le même prêt, repris.
    var returning = false
    /// Une app choisie dans la rangée de l'ordinateur prêté.
    var title: String?

    func request(screen: LendScreen) -> BorrowRequest {
        BorrowRequest(target: target, credentials: credentials, name: name, screen: screen, title: returning ? nil : title)
    }
}

/// L'emprunt, avant la session : « Préparation de l'ordinateur » (le mode
/// console se met en place, 30 s au plus), ou « En attente de {hôte}… » avec
/// « Annuler » (ordinateur utilisé : un appel tenu 30 s, rappelé jusqu'à
/// l'accord, au refus ou à l'expiration), puis le prêt (`onReady`) ou le
/// texte du refus. Chaque session d'emprunt (Mac, Apple TV, iPhone, iPad)
/// en a un.
@MainActor
final class BorrowFlow: ObservableObject {
    enum State: Equatable {
        case idle
        /// « Préparation de l'ordinateur ».
        case preparing
        /// « En attente de {hôte}… », avec « Annuler ».
        case waiting(host: String)
        /// Le prêt est là : la session se connecte.
        case ready
        /// Le texte du refus, à montrer tel quel.
        case failed(String)
    }

    @Published private(set) var state: State = .idle
    let source: BorrowSource
    private(set) var request: BorrowRequest?
    /// Le prêt, une fois obtenu.
    private(set) var loan: LendLoan?
    /// Le dernier refus : l'hôte a dit non, n'a pas répondu…
    private(set) var failure: LendError?
    var onReady: ((LendLoan) -> Void)?
    var onFailed: ((String) -> Void)?
    private var task: Task<Void, Never>?
    private var pending: LendPending?
    private var attempt = 0

    init(source: BorrowSource) {
        self.source = source
    }

    /// {hôte} : celui de la réponse, sinon celui déjà connu.
    var host: String {
        if let loan { return loan.host }
        if case let .waiting(host) = state { return host }
        return source.hostHint
    }

    /// Emprunte avec l'écran de l'appareil (« Revenir » : le même, une fois de plus).
    func start(screen: LendScreen) {
        let request = source.request(screen: screen)
        self.request = request
        attempt += 1
        let mine = attempt
        task?.cancel()
        state = .preparing
        task = Task { [weak self] in
            do {
                switch try await Lend.borrow(request) {
                case let .ready(loan):
                    self?.finish(loan, mine: mine)
                case let .pending(pending):
                    guard let self, mine == self.attempt else {
                        Lend.cancel(pending)
                        return
                    }
                    self.pending = pending
                    self.state = .waiting(host: pending.host.isEmpty ? self.source.hostHint : pending.host)
                    await self.waitForHost(pending, mine: mine)
                }
            } catch {
                self?.fail(error, mine: mine)
            }
        }
    }

    #if DEBUG
    /// Démonstration : l'emprunt sans Station (`waiting` : « En attente de {hôte}… »).
    func demo(_ loan: LendLoan?, waiting: String? = nil) {
        if let waiting {
            state = .waiting(host: waiting)
            return
        }
        // Sans prêt : l'hôte a dit oui, l'ordinateur se prépare.
        guard let loan else { state = .preparing; return }
        self.loan = loan
        state = .ready
    }
    #endif

    private func waitForHost(_ pending: LendPending, mine: Int) async {
        while mine == attempt, !Task.isCancelled {
            do {
                if let loan = try await Lend.wait(pending) {
                    finish(loan, mine: mine)
                    return
                }
            } catch {
                fail(error, mine: mine)
                return
            }
        }
    }

    private func finish(_ loan: LendLoan, mine: Int) {
        guard mine == attempt, let onReady else {
            Lend.leave(loan)
            return
        }
        pending = nil
        self.loan = loan
        state = .ready
        onReady(loan)
    }

    private func fail(_ error: Error, mine: Int) {
        guard mine == attempt else { return }
        pending = nil
        let text = Self.text(error)
        failure = error as? LendError
        state = .failed(text)
        onFailed?(text)
    }

    /// « Annuler » pendant la préparation ou l'attente, ou la session qui se
    /// ferme avant le prêt : la demande en attente est retirée chez l'hôte.
    func cancel() {
        attempt += 1
        task?.cancel()
        task = nil
        if let pending {
            Lend.cancel(pending)
            self.pending = nil
        }
        if state == .preparing || state.isWaiting { state = .idle }
    }

    /// Le texte d'un refus : celui du cœur, en phrase.
    static func text(_ error: Error) -> String {
        let text = (error as? LendError)?.errorDescription ?? error.localizedDescription
        return ShareText.sentence(text)
    }
}

extension BorrowFlow.State {
    var isWaiting: Bool {
        if case .waiting = self { return true }
        return false
    }
}

/// Le temps qui reste à un emprunt, pour la barre et le lanceur : jusqu'au
/// préavis s'il y en a un, sinon jusqu'à la fin prévue ; nil sans fin
/// (« Jusqu'à ce que {hôte} reprenne »).
enum BorrowClock {
    static func remaining(until: Date?, notice: LendNotice?, now: Date = Date()) -> TimeInterval? {
        let end = notice?.at ?? until
        return end.map { max(0, $0.timeIntervalSince(now)) }
    }

    /// « Encore 1 h 20 » ou « Jusqu'à ce que {hôte} reprenne ».
    static func label(until: Date?, notice: LendNotice?, host: String, now: Date = Date()) -> String {
        guard let left = remaining(until: until, notice: notice, now: now) else { return LendText.untilTakesBack(host) }
        return LendText.timeLeft(left)
    }
}

// MARK: - Hôte

/// « Prêter l'ordinateur… » : possible, ou inactif avec la raison (Station trop
/// ancienne, prêt coupé dans Admin).
enum LendHostAvailability: Equatable {
    case available
    case unavailable(String)

    var isAvailable: Bool { self == .available }
    var reason: String? {
        if case let .unavailable(text) = self { return text }
        return nil
    }

    /// D'après ce que la Station dit d'elle-même (`info.lend`). Tant qu'on ne
    /// l'a pas lue, possible ; absente : Station trop ancienne ; `available`
    /// faux : « Le prêt n'est pas possible sur cet ordinateur. ».
    static func of(_ info: HostInfo?) -> LendHostAvailability {
        guard let info else { return .available }
        guard let lend = info.lend else { return .unavailable(LendText.tooOld) }
        guard lend.available else { return .unavailable(LendText.notPossible) }
        return lend.enabled ? .available : .unavailable(LendText.offInAdmin)
    }
}

/// La durée d'un code de séance : « 1 heure », « 2 heures » (proposé),
/// « 4 heures », « Jusqu'à ce que je reprenne ».
enum LendDuration: Int, CaseIterable, Identifiable {
    case oneHour = 3600
    case twoHours = 7200
    case fourHours = 14400
    case untilTakenBack = 0

    var id: Int { rawValue }
    /// En secondes ; nil : sans fin.
    var seconds: Int? { self == .untilTakenBack ? nil : rawValue }

    var label: String {
        switch self {
        case .oneHour: return String(localized: "1 heure")
        case .twoHours: return String(localized: "2 heures")
        case .fourHours: return String(localized: "4 heures")
        case .untilTakenBack: return String(localized: "Jusqu'à ce que je reprenne")
        }
    }
}

extension LendSteam {
    var label: String {
        switch self {
        case .friend: return String(localized: "Son compte Steam")
        case .host: return String(localized: "Votre compte Steam")
        }
    }
}

/// Le prêt de l'ordinateur depuis la session de l'hôte : « Prêter
/// l'ordinateur… » ouvre son panneau (durée, compte Steam, « Créer un code »,
/// code, lien, QR code, « Annuler le code »), les demandes arrivent avec
/// « Accepter » et « Refuser ». La vue se met à jour avec le signe de vie du
/// cœur (`SessionEngine.onLend`).
@MainActor
final class LendHostModel: ObservableObject {
    @Published private(set) var view: LendView? {
        didSet {
            announceNewRequest(since: oldValue)
            updateRelay()
        }
    }
    /// Le relais du code tel que le panneau le montre, comme celui du partage
    /// (`ShareHostModel.relay`, docs/link-ui.md) : `connecting` 10 s au plus
    /// depuis que l'app voit l'attente pour ce code, puis `unreachable`.
    @Published private(set) var relay: ShareState.Relay?
    /// « Préparation du lien hors de chez vous… » : « Copier le lien » et le QR code attendent.
    var waitingForRelayLink: Bool { relay == .connecting }
    private let relayWait = RelayLinkWait()
    @Published var duration: LendDuration = .twoHours { didSet { if !proposing { chosen = true } } }
    /// La personne a choisi : la proposition d'Admin ne change plus rien.
    private var chosen = false
    private var proposing = false
    private func propose() {
        guard !chosen, let s = view?.proposed else { return }
        // Une durée que l'app n'offre pas : deux heures.
        proposing = true
        duration = LendDuration(rawValue: s) ?? .twoHours
        proposing = false
    }
    @Published var steam: LendSteam = .friend
    @Published private(set) var busy = false
    @Published private(set) var error: String?
    /// Une demande vient d'arriver : « {prénom} veut emprunter l'ordinateur. »
    /// (chaque app le montre à sa façon ; le choisir ouvre le panneau).
    var onRequest: ((LendRequest) -> Void)?
    var availability: LendHostAvailability { availabilityOf() }
    private let availabilityOf: @MainActor () -> LendHostAvailability
    private var console: ConsoleClient?
    private static let warningKey = "kybernow.lendWarningSeen"

    init(console: ConsoleClient?, availability: @escaping @MainActor () -> LendHostAvailability) {
        self.console = console
        availabilityOf = availability
    }

    func setConsole(_ console: ConsoleClient?) { self.console = console }

    var code: LendCodeView? { view?.code }
    var requests: [LendRequest] { view?.requests ?? [] }
    /// « Copier le lien » : l'adresse du client web, à défaut le lien des apps.
    /// Rien tant que le lien du relais se prépare (`waitingForRelayLink`).
    var linkToCopy: String? {
        guard let code, !waitingForRelayLink else { return nil }
        return code.web.isEmpty ? code.link : code.web
    }

    /// L'avertissement se montre une fois (puis dans Admin).
    var showWarning: Bool { !UserDefaults.standard.bool(forKey: Self.warningKey) }
    func warningSeen() {
        #if DEBUG
        // La démonstration ne touche pas aux préférences de l'app.
        if demo { return }
        #endif
        UserDefaults.standard.set(true, forKey: Self.warningKey)
    }

    /// À l'ouverture du panneau : la vue du moment (le code en cours, s'il y en a un).
    func load() async {
        #if DEBUG
        if demo { return }
        #endif
        await run { try await $0.lendState() }
        propose()
    }

    func createCode() async {
        #if DEBUG
        if demo { return demoCode() }
        #endif
        let duration = duration.seconds, steam = steam
        await run { try await $0.lendCode(duration: duration, steam: steam) }
    }

    func cancelCode() async {
        #if DEBUG
        if demo { return demoUpdate { $0.code = nil } }
        #endif
        await run { try await $0.lendCancelCode() }
    }

    /// « Accepter » (avec le compte Steam choisi) ou « Refuser ». Accepter
    /// ferme la session de l'hôte (« Votre session va se fermer. »).
    /// Rend la raison si la réponse n'est pas partie.
    @discardableResult
    func answer(_ request: LendRequest, accept: Bool) async -> String? {
        #if DEBUG
        if demo { demoUpdate { $0.requests.removeAll { $0.id == request.id } }; return nil }
        #endif
        // Un autre appel en cours (code, vue) : elle attend son tour, elle ne se perd pas.
        while busy { try? await Task.sleep(for: .milliseconds(50)) }
        // Le compte Steam proposé par la demande (celui du compte d'ami, ou du code).
        let steam = request.steam
        await run { try await $0.lendAnswer(request.id, accept: accept, steam: steam) }
        return console == nil ? LendText.notPossible : error
    }

    /// Ce que le signe de vie du cœur dit du prêt.
    func heartbeat(_ view: LendView?) {
        if self.view != view { self.view = view }
    }

    /// Recalcule `relay` (`RelayLinkWait`, comme le partage).
    private func updateRelay() {
        let next = relayWait.phase(code: code?.code, relay: code?.relay) { [weak self] in self?.updateRelay() }
        if relay != next { relay = next }
    }

    private func announceNewRequest(since previous: LendView?) {
        let known = Set((previous?.requests ?? []).map(\.id))
        if let request = requests.first(where: { !known.contains($0.id) }) { onRequest?(request) }
    }

    private func run(_ call: @escaping @Sendable (ConsoleClient) async throws -> LendView) async {
        guard let console, !busy else { return }
        busy = true
        defer { busy = false }
        do {
            view = try await call(console)
            error = nil
        } catch {
            self.error = ShareText.sentence(error.localizedDescription)
        }
    }

    #if DEBUG
    // MARK: Démonstration

    /// Démonstration (`-demo YES`, Debug) : sans Station, le prêt se joue ici.
    var demo = false
    /// Démonstration : le relais des codes créés (nil : pas de relais réglé).
    var demoRelay: ShareState.Relay?

    private func demoCode() {
        let code = String(format: "%06d", Int.random(in: 100_000 ... 999_999))
        let joined = demoRelay == .joined
        demoUpdate {
            $0.code = LendCodeView(code: code, link: "kybernow://join?host=192.168.1.20&port=37462&fp=sha256:c41be0f2&code=\(code)"
                                       + (joined ? "&relay=share.kybernow.app&sid=k7f3q9" : ""),
                                   web: joined ? "https://share.kybernow.app/s/k7f3q9/link/?join=\(code)" : "https://192.168.1.20:37462/link/?join=\(code)",
                                   duration: self.duration.seconds, steam: self.steam,
                                   expires: Date().addingTimeInterval(86400), relay: self.demoRelay)
        }
    }

    private func demoUpdate(_ change: (inout LendView) -> Void) {
        var next = view ?? LendView()
        change(&next)
        view = next
    }

    func demoSet(_ view: LendView?) { self.view = view }
    #endif
}

extension HostStore {
    /// « Prêter l'ordinateur… » avec cet ordinateur.
    func lendAvailability(of id: UUID) -> LendHostAvailability {
        // La Station dit aussi si cet appareil a le droit de prêter (docs/droits.md).
        let known = LendHostAvailability.of(status[id]?.info)
        guard known.isAvailable, let host = host(id), let r = rights(host), !r.lend else { return known }
        return .unavailable(r.text.isEmpty ? LendText.notPossible : r.text)
    }

    /// Répondre à une demande depuis l'accueil, sans session ouverte. Rend le texte d'un refus.
    func answerLend(_ host: Host, _ request: LendRequest, accept: Bool) async -> String? {
        #if DEBUG
        if demo, host.id != trialHost { return nil }
        #endif
        guard let console = console(for: host) else { return nil }
        do { setLend(try await console.lendAnswer(request.id, accept: accept, steam: request.steam), for: host.id); return nil } catch { return ShareText.sentence(error.localizedDescription) }
    }

    /// « Reprendre l'ordinateur » (préavis de 2 min) ou « Reprendre tout de
    /// suite », depuis l'accueil de cet ordinateur. Rend le texte d'un refus.
    @discardableResult
    func takeBack(_ host: Host, now: Bool) async -> String? {
        #if DEBUG
        if demo, host.id != trialHost {
            guard var view = lends[host.id], let borrower = view.borrower else { return nil }
            if now {
                setDemoLend(nil, for: host.id)
            } else {
                view.state = .ending
                view.notice = LendNotice(reason: .takenBack, at: Date().addingTimeInterval(120))
                view.borrower = borrower
                setDemoLend(view, for: host.id)
            }
            return nil
        }
        #endif
        guard let console = console(for: host) else { return nil }
        do {
            let view = try await console.lendTakeBack(now: now)
            setLend(view, for: host.id)
            return nil
        } catch {
            // Rendu entre-temps : rien à reprendre, l'accueil le dit.
            if let view = try? await console.lendState() {
                setLend(view, for: host.id)
                if !view.isLent { return nil }
            }
            return ShareText.sentence(error.localizedDescription)
        }
    }
}

/// Ce que dit l'accueil d'un ordinateur prêté par cet appareil : « Prêté à
/// {prénom} » (« … jusqu'à 18 h »), « Reprendre l'ordinateur », et pendant le
/// préavis « Reprise dans 1:42 » et « Reprendre tout de suite ».
@MainActor
enum LentHome {
    /// La vue, seulement si l'ordinateur est prêté.
    static func view(of id: UUID, in store: HostStore) -> LendView? {
        guard let view = store.lends[id], view.isLent else { return nil }
        return view
    }

    static func line(_ view: LendView) -> String {
        guard let borrower = view.borrower else { return "" }
        if let until = borrower.until { return LendText.lentTo(borrower.name, until: until) }
        return LendText.lentTo(borrower.name)
    }

    /// Le préavis de reprise en cours (« Reprise dans 1:42 »).
    static func takingBack(_ view: LendView, now: Date = Date()) -> String? {
        guard let notice = view.notice, notice.reason == .takenBack else { return nil }
        return LendText.takingBackIn(max(0, notice.at.timeIntervalSince(now)))
    }
}

extension String {
    var trimmed: String { trimmingCharacters(in: .whitespacesAndNewlines) }

    /// Le texte, ou nil s'il est vide (après les espaces).
    var nonEmpty: String? {
        let t = trimmingCharacters(in: .whitespacesAndNewlines)
        return t.isEmpty ? nil : t
    }
}
