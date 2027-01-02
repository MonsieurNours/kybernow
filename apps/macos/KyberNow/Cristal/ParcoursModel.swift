// Les premiers pas : ajouter un ordinateur, rejoindre, connecter un compte. Un
// seul parcours, dans la fenêtre de l'accueil ; ici, où l'on en est et ce qui
// se passe. Les écrans sont dans Parcours.swift, le code et le réseau dans le cœur.
//
// On choisit un ordinateur, et lui seul reçoit la demande : il affiche le code
// de cet appareil, on l'accepte là-bas. Pas devant lui : l'empreinte de son
// certificat se compare d'abord, puis l'identifiant.

import Combine
import KyberKit
import Network
import SwiftUI

@MainActor
final class JourneyModel: ObservableObject {
    enum Page: Equatable {
        // Ajouter
        case list, compare, declined, expired, link, address, check, wrong, credentials, added
        #if os(iOS)
        /// Le QR code, à la caméra.
        case scan
        #endif
        // Rejoindre
        case join, joinWaiting, joinDeclined, joinSilent
        // Compte
        case signingIn, connected, relay, askAccess, waitingAccess, accessGranted, accessRefused
    }

    /// nil : l'accueil.
    @Published private(set) var page: Page?
    /// On avance, ou l'on revient.
    @Published private(set) var forward = true

    // Ajouter
    @Published private(set) var name = ""
    /// « 482 913 » : le code de cette demande, calculé avec l'ordinateur ; six cases vides d'ici là.
    @Published private(set) var code = ""
    private static let noCode = String(repeating: "\u{2007}", count: 3) + " " + String(repeating: "\u{2007}", count: 3)
    /// L'empreinte que l'ordinateur présente.
    @Published private(set) var seen: String?
    @Published var link = "" { didSet { if link != oldValue { error = nil } } }
    @Published var address = "" { didSet { if address != oldValue { error = nil } } }
    @Published var username = ""
    @Published var password = "" { didSet { if password != oldValue { error = nil } } }
    @Published private(set) var error: String? { didSet { if let error, error != oldValue { UISounds.shared.play(.snag) } } }
    @Published private(set) var busy = false
    @Published private(set) var added: UUID?
    private(set) var candidate: Candidate? { didSet { compared = nil } }
    /// L'empreinte de cet ordinateur, comparée : une Station d'avant la 0.90 ne reçoit de code qu'ensuite.
    private var compared: String?
    /// On la compare pour cela : « Identiques » demande le code, pas l'identifiant.
    private var comparesForCode = false

    // Rejoindre
    @Published private(set) var share: ShareJoinModel?
    @Published private(set) var invite: InviteAddModel?
    /// Un lien de prêt à accepter, et « Avec un compte d'ami » : des fenêtres posées sur la page (PretDialogues.swift).
    @Published var lent: LendInvite?
    @Published var lentAccount = false
    /// La demande s'arrête à cette heure.
    @Published private(set) var joinEnds: Date?

    // Compte
    let relay = AccountRelayModel()
    #if os(tvOS)
    /// Le compte se connecte du téléphone, par un code.
    @Published private(set) var tvCode: AccountCodeModel?
    #endif
    /// Le relais où l'on se connecte.
    @Published private(set) var signingInTo = Accounts.defaultRelay

    weak var app: AppModel?
    /// La demande à l'hôte, puis au gestionnaire du relais, avance d'elle-même.
    private var follower: AnyCancellable?
    private lazy var accessFollower = relay.$access.receive(on: RunLoop.main).sink { [weak self] _ in self?.followAccess() }
    private var task: Task<Void, Never>?
    /// Chaque page en change : la réponse d'une page quittée est ignorée.
    private var turn = 0
    /// Où l'on revient si la connexion au compte est fermée.
    private var beforeAccount: Page?

    // MARK: Aller, revenir

    private func go(_ p: Page?, back: Bool = false) {
        turn += 1
        task?.cancel()
        task = nil
        (busy, error, comparesForCode) = (false, nil, false)
        forward = !back
        page = p
        switch p {
        case .accessGranted?: UISounds.shared.play(.key)
        case .declined?, .expired?, .wrong?, .joinDeclined?, .joinSilent?, .accessRefused?: UISounds.shared.play(.snag)
        default: break
        }
    }

    /// « Retour ».
    func back() {
        switch page {
        case .compare, .declined, .expired, .link, .address, .check, .wrong, .credentials: go(.list, back: true)
        #if os(iOS)
        case .scan: go(beforeScan ?? .list, back: true)
        #endif
        case .joinWaiting, .joinDeclined, .joinSilent:
            share?.cancel()
            go(share == nil ? nil : .join, back: true)
        case .askAccess, .waitingAccess, .accessRefused:
            relay.stopAccess()
            go(.relay, back: true)
        case .relay:
            relay.reset()
            go(beforeAccount, back: true)
        default: close()
        }
    }

    /// L'accueil.
    func close() {
        clear()
        go(nil, back: true)
    }

    /// Un parcours en remplace un autre (lien ouvert d'ailleurs, retour à
    /// l'accueil) : rien de l'ancien ne reste, ni demande, ni nom, ni identifiant.
    private func clear() {
        if page == .signingIn { stopSignIn() }
        share?.cancel(); share?.stop()
        invite?.cancel()
        (share, invite, lent, joinEnds, follower) = (nil, nil, nil, nil, nil)
        lentAccount = false
        relay.reset()
        (candidate, seen, added, beforeAccount) = (nil, nil, nil, nil)
        (name, code, link, address, username, password) = ("", "", "", "", "", "")
    }

    // MARK: Ajouter

    func add() { clear(); go(.list) }
    func pasteLink() { link = ""; go(.link) }
    func enterAddress() { address = ""; go(.address) }
    func list() { go(.list, back: true) }
    #if os(iOS)
    /// D'où l'on a ouvert la caméra : la liste, « Rejoindre », ou l'accueil.
    private var beforeScan: Page?
    func scan() {
        if page == nil { clear() }
        beforeScan = page == .join ? .join : .list
        go(.scan)
    }
    /// Un QR code lu : un lien d'Admin, d'un partage ou d'un prêt ; ou les six chiffres d'un partage.
    func scanned(_ text: String) {
        guard page == .scan, !busy, error == nil else { return }
        UIImpactFeedbackGenerator(style: .medium).impactOccurred()
        let digits = text.filter(\.isNumber)
        if digits.count == 6, text.count <= 7 {
            join()
            share?.code = digits
            return sendJoin()
        }
        open(link: text, seen: true)
        // Un autre code peut être présenté dans un instant.
        if error != nil { Task { try? await Task.sleep(for: .seconds(2.5)); if page == .scan { error = nil } } }
    }
    #endif

    /// Un ordinateur de la liste, ou de la rangée de l'accueil.
    func choose(_ c: Candidate) {
        clear()
        (candidate, name) = (c, c.name)
        ask()
    }

    /// Demande à cet ordinateur d'accepter cet appareil.
    func ask() {
        guard let c = candidate else { return list() }
        go(.compare)
        code = Self.noCode
        guard mayAsk(c) else { return }
        let mine = turn
        task = Task {
            let console = ConsoleClient(host: c.address, port: c.port, username: "", password: "", fingerprint: compared)
            let asked: ConsoleClient.PairAsk
            do { asked = try await console.pairAsk(compared: compared != nil) } catch {
                if mine == turn { refused(PairRefusal(error)) }
                return
            }
            guard mine == turn else { return }
            let id: String
            switch asked {
            case let .old(print):
                // Annoncé avec une autre empreinte que celle qu'il présente : on s'arrête là.
                guard c.expected == nil || Fingerprint.same(c.expected, print) else { return go(.wrong) }
                seen = print
                go(.check)
                return comparesForCode = true
            case let .ready(asked, digits, print):
                guard c.expected == nil || Fingerprint.same(c.expected, print) else { return go(.wrong) }
                id = asked
                code = "\(digits.prefix(3)) \(digits.suffix(3))"
            }
            var misses = 0
            while mine == turn, !Task.isCancelled {
                try? await Task.sleep(for: Self.pace)
                guard mine == turn else { return }
                let state: ConsoleClient.PairState
                do { (state, misses) = (try await console.pairStatus(id), 0) } catch {
                    // Un réseau qui hoquette ne coupe pas la demande ; un ordinateur éteint, si.
                    misses += 1
                    if mine == turn, misses == 10 { refused(PairRefusal(error)) }
                    continue
                }
                guard mine == turn else { return }
                switch state {
                case .pending: continue
                case .refused: return go(.declined)
                // Personne n'a répondu là-bas : rien ne repart sans un geste.
                case .expired: return go(.expired)
                case let .accepted(username, password):
                    return await finish(c, username: username, password: password, fingerprint: console.fingerprint, byCode: true)
                }
            }
        }
    }

    /// L'écran que l'invité montrera.
    private static var screen: ShareScreen {
        #if os(macOS)
        DisplayInfo.shareScreen(NSApp.keyWindow?.screen)
        #elseif os(tvOS)
        let tv = TVDisplay.native
        return ShareScreen(pixelWidth: tv.width, pixelHeight: tv.height, refresh: tv.refresh)
        #else
        DeviceDisplay.shareScreen()
        #endif
    }

    /// Entre deux questions à l'ordinateur.
    static var pace = Duration.seconds(1.5)

    /// La demande n'est pas partie : sa vraie raison, sur la liste.
    private func refused(_ why: PairRefusal) {
        let text: String
        switch why {
        // Une Station qui ne connaît pas les codes : l'identifiant.
        case .noCodes: return compared == nil ? notThere() : go(.credentials)
        case .tooMany: text = PairText.tooMany
        case .silent: text = words("address.nothingAnswersAtThisAddress")
        case let .said(s): text = ShareText.sentence(s)
        }
        app?.show(text, warning: true)
        list()
    }

    /// Une démonstration ne demande rien à un vrai ordinateur : ce Mac, ou la Station d'essai.
    private func mayAsk(_ c: Candidate) -> Bool {
        #if DEBUG
        if app?.store.demo == true { return c.address.hasPrefix("127.") || ProcessInfo.processInfo.environment["KN_ESSAI_STATION"]?.hasPrefix(c.address + ":") == true }
        #endif
        return true
    }

    /// L'empreinte de cet ordinateur, vue d'ici ; nil : rien ne répond. Une démonstration n'appelle personne.
    private func probe(_ c: Candidate) async -> String? {
        #if DEBUG
        if !mayAsk(c) {
            try? await Task.sleep(for: .milliseconds(700))
            return c.address.hasSuffix(".9") ? nil : "sha256:7f3a09c2e41b5d60"
        }
        #endif
        return await ConsoleClient(host: c.address, port: c.port, username: "", password: "", fingerprint: nil).probeFingerprint()
    }

    /// « Je ne suis pas devant l'ordinateur » : son empreinte, puis l'identifiant.
    func notThere() {
        guard let c = candidate else { return list() }
        go(.check)
        let mine = turn
        task = Task {
            let print = await probe(c)
            guard mine == turn else { return }
            verified(c, print)
        }
    }

    /// L'empreinte vue : différente de celle annoncée, on arrête ; sinon on la compare une fois. Seul le QR code
    /// d'Admin, lu devant l'ordinateur (`there`), s'en passe.
    private func verified(_ c: Candidate, _ print: String?, there: Bool = false) {
        guard let print else {
            app?.show(words("address.nothingAnswersAtThisAddress"), warning: true)
            return list()
        }
        seen = print
        if let expected = c.expected {
            guard Fingerprint.same(expected, print) else { return go(.wrong) }
            if there { return go(.credentials) }
        }
        if page != .check { go(.check) }
    }

    func same() {
        guard comparesForCode else { return go(.credentials) }
        compared = seen
        ask()
    }
    func different() { go(.wrong) }

    /// Un lien collé, ou un QR code lu ici (`seen`) : d'Admin, d'un partage ou d'un prêt.
    func open(link text: String, seen: Bool = false) {
        guard !busy else { return }
        switch LinkKind.parse(text.trimmingCharacters(in: .whitespacesAndNewlines)) {
        case let .computer(c)?: seen ? look(at: c) : open(c)
        case let .join(l)?: join(l)
        case let .borrow(i)?: borrow(i)
        case .badInvite?: error = LendText.badInvite
        case nil: error = words("scan.thisLinkIsntCompleteCopy")
        }
    }

    /// Un lien, ouvert d'ailleurs ou collé : une page neuve, son adresse remplie, quoi qu'on
    /// ait été en train de faire. Rien ne part avant « Continuer », et l'empreinte qu'il porte
    /// ne vaut pas confiance : n'importe qui écrit un lien. On compare celle vue d'ici.
    func open(_ c: Candidate) {
        clear()
        address = c.port == Host.adminPort ? c.address : "\(c.address):\(c.port)"
        go(.address)
    }

    /// Un QR code lu dans l'app, devant l'ordinateur : son empreinte est dedans.
    private func look(at c: Candidate) {
        (candidate, name, seen) = (c, c.name, nil)
        (username, password) = ("", "")
        busy = true
        let mine = turn
        task = Task {
            let print = await probe(c)
            guard mine == turn else { return }
            busy = false
            if print == nil { error = words("address.nothingAnswersAtThisAddress") } else { verified(c, print, there: true) }
        }
    }

    /// « 192.168.1.24 », avec un port s'il n'est pas celui d'Admin. Une console répond aussi à son adresse.
    func openAddress() {
        guard !busy, let (host, port) = CoreAddress.parse(address.trimmingCharacters(in: .whitespaces), defaultPort: Int(Host.adminPort)) else {
            return error = words("address.nothingAnswersAtThisAddress")
        }
        error = nil
        busy = true
        let mine = turn
        let c = Candidate(name: host, address: host, port: UInt16(clamping: port), expected: nil)
        let searches = mayAsk(c)
        task = Task {
            async let consoles = IPv4Address(host) == nil || !searches ? [] : Task.detached(priority: .userInitiated) { PlayStation.search(direct: [host], wait: 1500) }.value
            let print = await probe(c)
            guard mine == turn else { return }
            if let print {
                (candidate, name, seen) = (c, c.name, print)
                (username, password) = ("", "")
                return go(.check)
            }
            let console = await consoles.first { $0.address == host }
            guard mine == turn else { return }
            busy = false
            guard let console, let app else { return error = words("address.nothingAnswersAtThisAddress") }
            app.playstation.remember(address: host, found: console)
            close()
            app.playstation.pairing = app.playstation.console(hostID: console.hostID).map { PairTarget(console: $0, live: console) } ?? PairTarget(found: console)
        }
    }

    /// L'identifiant et le mot de passe, vérifiés par la Station (certificat épinglé).
    func signInToComputer() {
        guard let c = candidate, !busy, !username.isEmpty, !password.isEmpty else { return }
        busy = true
        let mine = turn, (user, secret) = (username, password), print = seen
        task = Task {
            #if DEBUG
            if !mayAsk(c) {
                try? await Task.sleep(for: .seconds(3))
                guard mine == turn else { return }
                if secret == "faux" { (busy, error) = (false, words("credentials.passwordRefusedCheckTheCapital")) } else { await finish(c, username: user, password: secret, fingerprint: print, byCode: false) }
                return
            }
            #endif
            do {
                _ = try await ConsoleClient(host: c.address, port: c.port, username: user, password: secret, fingerprint: print).info()
            } catch ConsoleError.http(401, _) {
                guard mine == turn else { return }
                (busy, error) = (false, words("credentials.passwordRefusedCheckTheCapital"))
                return
            } catch ConsoleError.http(404, _) {
                // Une Station d'avant : le compte n'a pas pu être vérifié, on le garde.
            } catch {
                guard mine == turn else { return }
                (busy, self.error) = (false, ShareText.sentence(error.localizedDescription))
                return
            }
            if mine == turn { await finish(c, username: user, password: secret, fingerprint: print, byCode: false) }
        }
    }

    private func finish(_ c: Candidate, username: String, password: String, fingerprint: String?, byCode: Bool) async {
        let mine = turn
        let info = mayAsk(c) ? try? await ConsoleClient(host: c.address, port: c.port, username: username, password: password, fingerprint: fingerprint).info() : nil
        // Annulé pendant cette dernière question : rien n'est ajouté.
        guard let app, mine == turn else { return }
        let host: Host
        if let known = app.store.same(fingerprint) {
            // Le même ordinateur, avec un nouvel accès : jamais deux fois.
            host = app.store.renew(known, address: c.address, port: c.port, username: username, password: password, byCode: byCode)
        } else {
            var new = Host(name: info?.hostname ?? c.name, address: c.address, consolePort: c.port, username: username)
            new.consoleFingerprint = fingerprint
            new.pairedByCode = byCode
            app.store.add(new, password: password)
            host = new
        }
        app.selectedID = host.id
        app.paired(host)
        guard mine == turn else { return }
        (added, name) = (host.id, host.name)
        (self.username, self.password) = ("", "")
        go(.added)
        // L'ordinateur a dit oui à cet appareil, qui attendait.
        if byCode { UISounds.shared.play(.key) }
    }

    #if os(tvOS)
    /// Ajouté sans rien demander : ses accès sont venus d'iCloud.
    func addedElsewhere(_ id: UUID) {
        guard let app, let host = app.store.host(id) else { return }
        app.selectedID = id
        app.paired(host)
        (added, name) = (id, host.name)
        go(.added)
    }
    #endif

    /// « Se connecter », juste après l'ajout.
    func connectAdded() {
        let host = added.flatMap { app?.store.host($0) }
        close()
        if let host { app?.connect(host) }
    }

    // MARK: Rejoindre

    func join(_ link: ShareJoinLink? = nil) {
        clear()
        let m = ShareJoinModel(link: link) { Self.screen }
        // Quatre ordinateurs au plus, invités compris : refusé après coup, avec la limite.
        m.onJoined = { [weak self, weak m] found in
            guard let self, let app else { return Share.leave(found) }
            guard !app.sessions.isFull else { Share.leave(found); m?.refuse(LinkText.computersLimit); return follow() }
            let waited = page == .joinWaiting
            close()
            app.openGuestSession(found)
            if waited { UISounds.shared.play(.key) }
        }
        m.onLend = { [weak self, weak m] source in
            guard let self, let app else { return }
            guard !app.sessions.isFull else { m?.refuse(LinkText.computersLimit); return follow() }
            close()
            app.openBorrowSession(source)
        }
        m.onInvite = { [weak self] found in self?.invited(found) }
        share = m
        follower = m.$state.dropFirst().receive(on: RunLoop.main).sink { [weak self] _ in self?.follow() }
        go(.join)
        m.start()
    }

    /// « Rejoindre », ou « Demander de nouveau ».
    func sendJoin() {
        guard let share, let app, share.canJoin else { return }
        if page != .join { go(.join) }
        share.join(hosts: app.store.hosts)
    }

    /// La demande avance : la page la suit.
    func follow() {
        guard let share, [.join, .joinWaiting].contains(page) else { return }
        switch share.state {
        case .waiting where page == .join:
            joinEnds = Date().addingTimeInterval(120)
            go(.joinWaiting)
        case .failed:
            switch share.failure {
            case .refused?: go(.joinDeclined)
            case .expired?: go(.joinSilent)
            default: if page != .join { go(.join, back: true) }
            }
        default: break
        }
    }

    /// Le code d'une invitation : son mot de passe, puis l'ordinateur est ajouté.
    private func invited(_ found: InviteCodeFound) {
        let m = InviteAddModel(found: found)
        m.onAdded = { [weak self] host in
            guard let self, let app else { return }
            app.selectedID = host.id
            app.paired(host)
            (added, name) = (host.id, host.name)
            go(.added)
        }
        invite = m
        if let store = app?.store { m.look(in: store) }
    }

    /// L'ordinateur qu'un ami prête : son lien, ou son compte d'ami.
    func borrow(_ i: LendInvite?) {
        if let i { lent = i } else { lentAccount = true }
    }

    /// Un lien de prêt ouvert d'ailleurs : l'ajout en cours s'arrête.
    func open(_ i: LendInvite) {
        close()
        lent = i
    }

    /// « Annuler » une invitation : on reste où l'on était.
    func dropInvite() {
        invite?.cancel()
        invite = nil
    }

    func borrowed(_ c: BorrowedComputer) {
        close()
        app?.selectedID = c.id
    }

    // MARK: Compte

    /// « Connecter un compte » : la page du relais s'ouvre par-dessus. `relay` vide : le dernier, sinon celui de KyberNow.
    func signIn(_ relay: String? = nil) {
        guard let app else { return }
        #if !os(tvOS)
        guard !app.accounts.signInBusy else { return }
        #endif
        if page != .signingIn, page != .relay { beforeAccount = page }
        let to = relay ?? app.accounts.signInRelay
        signingInTo = to.isEmpty ? Accounts.defaultRelay : to
        go(.signingIn)
        #if os(tvOS)
        let m = AccountCodeModel(accounts: app.accounts, relay: to)
        m.onDone = { [weak self, weak m] in if let self, page == .signingIn, tvCode === m { go(.connected) } }
        tvCode = m
        #else
        app.accounts.onSignIn = { [weak self] done in
            guard let self, page == .signingIn else { return }
            if done { go(.connected) } else { go(beforeAccount, back: true) }
        }
        app.accounts.signIn(relay: to)
        #endif
    }

    private func stopSignIn() {
        #if os(tvOS)
        tvCode = nil
        #else
        app?.accounts.onSignIn = nil
        app?.accounts.cancelSignIn()
        #endif
    }

    func cancelSignIn() {
        #if os(tvOS)
        stopSignIn()
        #else
        app?.accounts.cancelSignIn()
        #endif
        if page == .signingIn { go(beforeAccount, back: true) }
    }

    func anotherRelay() {
        stopSignIn()
        go(.relay)
    }

    /// « Revenir à share.kybernow.app ».
    func usualRelay() {
        relay.reset()
        go(nil, back: true)
        page = beforeAccount
        signIn("")
    }

    func signInToRelay() { if let p = relay.probe { signIn(p.relay) } }
    func askAccess() { go(.askAccess) }
    func requestAccess() {
        _ = accessFollower
        relay.requestAccess()
        go(.waitingAccess)
    }
    /// La personne qui gère le relais a répondu.
    func followAccess() {
        guard page == .waitingAccess, let a = relay.access else { return }
        if a.status == .accepted { go(.accessGranted) } else if a.status == .denied { go(.accessRefused) }
    }
    /// L'adresse du relais qui demande une approbation.
    var relayName: String { if case let .reached(p) = relay.check { p.relay } else { relay.text } }
    /// Accès accordé : on se connecte, sur ce relais.
    func signInApproved() { let r = relayName; signIn(r) }

    #if DEBUG
    /// Vitrine : une page, avec ses valeurs.
    func demoInvite(_ computer: String) { invite = InviteAddModel(found: InviteCodeFound(demoComputer: computer)) }
    func pose(_ p: Page?, name: String = "", code: String = "", seen: String? = nil, error: String? = nil, busy: Bool = false, added: UUID? = nil, joinEnds: Date? = nil) {
        go(p)
        (self.name, self.code, self.seen, self.busy, self.added, self.joinEnds) = (name, code, seen, busy, added, joinEnds)
        self.error = error
    }
    func pose(share: ShareJoinModel?) { self.share = share }
    #endif
}

private func words(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.link("start.\(key)", values) }
