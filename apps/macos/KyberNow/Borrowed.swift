// Les ordinateurs qu'on prête à cet appareil (docs/pret.md) : la liste, leur
// état, leur mot de passe. Le mot de passe ne part que vers une Station dont
// l'empreinte est comparée ou connue ; un lien remplit seulement : son empreinte
// se compare comme les autres, et ne change jamais une empreinte connue
// (essai : apps/macos/tests/lend). Commun au Mac, à l'iPhone, à l'iPad et à l'Apple TV.

import Combine
import Foundation
import KyberKit

/// L'ordinateur d'un ami, ajouté à l'accueil : la Station de l'invitation (ou
/// celle choisie sur le réseau), l'identifiant de l'ami, et ce que le dernier
/// statut a dit de l'hôte. Le mot de passe est au trousseau (« Retenir le mot
/// de passe »), sinon en mémoire le temps de l'app.
struct BorrowedComputer: Codable, Identifiable, Equatable {
    var id = UUID()
    var invite: LendInvite
    /// Le prénom de l'hôte (« Ordinateur de {hôte} »), d'après le dernier statut.
    var host: String = ""
    /// Le nom de l'ordinateur, d'après le dernier statut.
    var computer: String = ""
    var rememberPassword = true

    var login: String { invite.login }
    var target: LendTarget? { invite.target }

    /// {hôte} des textes : le prénom de l'hôte (celui du dernier statut, sinon
    /// celui du lien d'invitation), sinon le nom de l'ordinateur, sinon son adresse.
    var hostName: String {
        if !host.isEmpty { return host }
        if let name = invite.name { return name }
        return computer.isEmpty ? invite.host : computer
    }

    /// « Ordinateur de {hôte} ».
    var title: String { LendText.computerOf(hostName) }
}

/// L'état de la carte « Ordinateur de {hôte} ».
enum BorrowedState: Equatable {
    /// Pas encore de réponse.
    case checking
    /// La Station ne répond pas : « Hors ligne ».
    case offline
    case status(LendStatus)
    /// Un refus de la Station à montrer sous le nom (« Identifiant ou mot de passe refusé. »).
    case refused(String)

    var availability: LendAvailability? {
        if case let .status(s) = self { return s.state }
        return nil
    }

    /// « Disponible », « Occupé »…, « Hors ligne », ou rien tant qu'on ne sait
    /// pas ; le prêt en cours est le sien : « Prêté par {hôte} ».
    var label: String? {
        switch self {
        case .checking: return nil
        case .offline: return LinkText.status(false)
        case let .status(s): return s.mine && s.state == .lent ? LendText.lentBy(s.host) : s.state.label
        case .refused: return nil
        }
    }

    /// On peut demander l'ordinateur : libre (« Emprunter »), utilisé
    /// (« Demander à {hôte} »), ou déjà prêté à cet ami (« Revenir »).
    var canBorrow: Bool {
        guard case let .status(s) = self else { return false }
        return s.state == .free || s.state == .busy || (s.state == .lent && s.mine)
    }

    /// « Emprunter » répond, dans le menu d'une carte comme sur la page : libre ou occupé, mais aussi quand
    /// il ouvre d'abord une fenêtre, l'empreinte jamais comparée ou le mot de passe refusé. `changed` : sa
    /// Station n'est plus celle que l'on connaît, il ne reste qu'à le retirer.
    func answersBorrow(_ c: BorrowedComputer, changed: Bool) -> Bool {
        if changed { return false }
        if case .refused = self { return true }
        return canBorrow || self == .checking && c.invite.fingerprint == nil
    }

    /// Le prêt en cours est le sien : « Revenir ».
    var comesBack: Bool {
        guard case let .status(s) = self else { return false }
        return s.state == .lent && s.mine
    }
}

/// Ce qu'il reste à faire avant d'envoyer un mot de passe à la Station d'un ami.
enum BorrowProof: Equatable {
    /// Déjà comparée, ou connue de cet appareil.
    case sure
    /// À comparer à l'œil avec celle d'Admin.
    case compare(String)
    /// Une autre que celle connue, ou que celle du lien.
    case changed
    /// Rien ne répond.
    case silent
}

/// Les ordinateurs prêtés à cet appareil, à part des ordinateurs appairés.
@MainActor
final class BorrowedStore: ObservableObject {
    @Published private(set) var computers: [BorrowedComputer] = []
    @Published private(set) var states: [UUID: BorrowedState] = [:]
    /// Leur mot de passe a changé : « Emprunter » le demande au lieu d'échouer.
    @Published private(set) var needsPassword: Set<UUID> = []
    /// Une autre Station répond à leur adresse : rien ne lui est envoyé.
    private(set) var changed: Set<UUID> = []
    /// L'empreinte que présente une Station, sans rien lui envoyer.
    static var probe: (String, UInt16) async -> String? = { host, port in
        await ConsoleClient(host: host, port: port, username: "", password: "", fingerprint: nil).probeFingerprint()
    }
    /// Démonstration (`-demo YES`, Debug) : préférences à part, rien sur le réseau.
    let demo: Bool
    /// Rien ne part : une démonstration sans Station d'essai.
    private var mute: Bool {
        #if DEBUG
        return demo && Self.trial == nil
        #else
        return false
        #endif
    }
    #if DEBUG
    /// `KN_ESSAI_AMI=identifiant:mot de passe`, avec `KN_ESSAI_STATION` : l'ordinateur
    /// d'un ami, sur la Station d'essai déclarée.
    static let trial: (login: String, password: String)? = ProcessInfo.processInfo.environment["KN_ESSAI_AMI"]
        .map { $0.split(separator: ":", maxSplits: 1).map(String.init) }.flatMap { $0.count == 2 ? ($0[0], $0[1]) : nil }
    private func joinTrial() {
        guard demo, let t = Self.trial, let (host, port) = ProcessInfo.processInfo.environment["KN_ESSAI_STATION"].flatMap({ CoreAddress.parse($0, defaultPort: Int(Host.adminPort)) }) else { return }
        for c in computers { remove(c) }
        let c = BorrowedComputer(invite: LendInvite(host: host, port: UInt16(port), fingerprint: nil, login: t.login))
        computers = [c]
        memory[c.id] = t.password
        startPolling()
    }
    #endif
    private let defaults: UserDefaults
    private let key = "borrowed"
    /// Mots de passe non retenus (et ceux de la démonstration) : le temps de l'app.
    private var memory: [UUID: String] = [:]
    private var polling: Task<Void, Never>?
    /// Le statut coûte un mot de passe vérifié chez la Station (dix essais par
    /// minute et par adresse) : un tour toutes les 30 s, et à la demande.
    private static let pollInterval: TimeInterval = 30

    init(demo: Bool = false) {
        self.demo = demo
        defaults = demo ? (UserDefaults(suiteName: AppSpace.demoSuite) ?? .standard) : .standard
        if let data = defaults.data(forKey: key), let saved = try? JSONDecoder().decode([BorrowedComputer].self, from: data) {
            computers = saved
        }
        if !demo { startPolling() }
        #if DEBUG
        joinTrial()
        #endif
    }

    func computer(_ id: UUID) -> BorrowedComputer? { computers.first { $0.id == id } }

    /// Déjà ajouté (même Station, même identifiant), même à une autre adresse.
    func existing(for invite: LendInvite) -> BorrowedComputer? {
        computers.first { $0.invite.same(as: invite) }
            ?? computers.first { $0.login == invite.login && Fingerprint.same($0.invite.fingerprint, invite.fingerprint) }
    }

    /// L'ordinateur de cette invitation. Une empreinte connue ne change jamais :
    /// un lien qui en donne une autre est refusé.
    private func trusted(_ invite: LendInvite) throws -> BorrowedComputer {
        guard var c = existing(for: invite) else { return BorrowedComputer(invite: invite) }
        if let known = c.invite.fingerprint {
            guard invite.fingerprint == nil || Fingerprint.same(known, invite.fingerprint) else { throw LendError.certificateChanged }
            c.invite = invite.fingerprint == nil ? invite.with(fingerprint: known) : invite
        } else { c.invite = invite }
        return c
    }

    /// Sans empreinte comparée, rien ne part.
    private func pinned(_ c: BorrowedComputer) -> BorrowedComputer? { c.invite.fingerprint == nil && !mute ? nil : c }

    /// L'empreinte de cette Station est-elle sûre ? Sinon, celle vue d'ici, à comparer.
    /// Hors de portée, par le relais : celle qu'il exigera.
    func proof(of invite: LendInvite) async -> BorrowProof {
        #if DEBUG
        // `-demoPrint YES` : l'empreinte d'un ordinateur d'essai, à comparer.
        if mute, UserDefaults.standard.bool(forKey: "demoPrint") { return .compare("sha256:7f3a09c2e41b5d60") }
        #endif
        if mute { return .sure }
        let said = invite.fingerprint ?? invite.claimed
        if let known = existing(for: invite)?.invite.fingerprint { return said == nil || Fingerprint.same(known, said) ? .sure : .changed }
        let seen = await Self.probe(invite.host, invite.port)
        if let said, let seen, !Fingerprint.same(said, seen) { return .changed }
        if let seen { return .compare(seen) }
        if let said, invite.byRelay { return .compare(said) }
        return .silent
    }

    /// « Elles sont identiques » : cette empreinte, et aucune autre, désormais.
    func compared(_ computer: BorrowedComputer, _ fingerprint: String) {
        guard var c = self.computer(computer.id), c.invite.fingerprint == nil else { return }
        c.invite = c.invite.with(fingerprint: fingerprint)
        update(c)
    }

    /// Les apps que l'hôte prête, demandées une fois à l'ouverture de la carte ;
    /// nul : rien à montrer, ou pas de quoi le demander.
    func titles(_ id: UUID) async -> HomeTitles? {
        guard !mute, let c = computer(id), states[id]?.canBorrow == true, !needsPassword.contains(id), !changed.contains(id),
              c.invite.fingerprint != nil, let target = c.target, let password = password(for: c) else { return nil }
        return try? await target.titles(login: c.login, password: password)
    }

    func password(for computer: BorrowedComputer) -> String? {
        if demo || !computer.rememberPassword { return memory[computer.id] }
        return Keychain.get(computer.id)
    }

    private func setPassword(_ password: String, for computer: BorrowedComputer) {
        if demo || !computer.rememberPassword {
            memory[computer.id] = password
            if !demo { Keychain.delete(computer.id) }
        } else {
            Keychain.set(password, for: computer.id)
            memory[computer.id] = nil
        }
    }

    /// « Ajouter » : l'identifiant et le mot de passe sont vérifiés auprès de la
    /// Station (le statut donne aussi le prénom de l'hôte). Un refus de la
    /// Station est rendu tel quel ; une Station injoignable n'empêche pas
    /// l'ajout (la carte dira « Hors ligne »). Déjà là : mis à jour.
    @discardableResult
    func add(invite: LendInvite, password: String, remember: Bool) async throws -> BorrowedComputer {
        var computer = try trusted(invite)
        computer.rememberPassword = remember
        var state = BorrowedState.offline
        #if DEBUG
        if demo {
            computer.host = "Matthieu"
            computer.computer = "PC-SALON"
            state = .status(LendStatus(state: .free, host: "Matthieu", computer: "PC-SALON"))
        }
        #endif
        if !demo, let sure = pinned(computer), let target = sure.target {
            do {
                let status = try await Lend.status(target, login: invite.login, password: password)
                computer.host = status.host
                computer.computer = status.computer
                state = .status(status)
            } catch let error as LendError where !error.unreachable {
                throw error
            } catch {
                state = .offline
            }
        }
        if let i = computers.firstIndex(where: { $0.id == computer.id }) { computers[i] = computer } else { computers.append(computer) }
        setPassword(password, for: computer)
        states[computer.id] = state
        needsPassword.remove(computer.id)
        save()
        return computer
    }

    /// Un lien de prêt accepté : l'ordinateur vient à l'accueil. Son empreinte se
    /// comparera, puis son mot de passe sera demandé, à « Emprunter ». Un QR code
    /// s'envoie comme un lien : il se compare aussi.
    func keep(_ invite: LendInvite) throws -> BorrowedComputer {
        var c = try trusted(invite)
        if existing(for: invite)?.invite.fingerprint == nil { c.invite = invite.unproven }
        if let i = computers.firstIndex(where: { $0.id == c.id }) { computers[i] = c } else { computers.append(c) }
        if states[c.id] == nil { states[c.id] = .checking }
        save()
        Task { await refresh(c) }
        return c
    }

    /// L'identifiant et le mot de passe tapés à « Emprunter » : rend le refus, ou
    /// les garde. Une Station injoignable n'est pas un refus.
    func check(_ password: String, login: String, remember: Bool, for computer: BorrowedComputer) async -> String? {
        guard var c = self.computer(computer.id) else { return nil }
        let old = c.invite
        if login != old.login { c.invite = old.with(login: login) }
        guard pinned(c) != nil else { return BorrowFlow.text(LendError.certificateChanged) }
        if !mute, let target = c.target {
            do { states[c.id] = .status(try await Lend.status(target, login: login, password: password)) } catch let e as LendError where !e.unreachable {
                switch e {
                case .badCredentials, .certificateChanged, .tooMany: return BorrowFlow.text(e)
                default: break
                }
            } catch {}
        }
        c.rememberPassword = remember
        update(c)
        setPassword(password, for: c)
        needsPassword.remove(c.id)
        return nil
    }

    /// Un nouveau mot de passe (refusé, ou pas retenu) : gardé, puis vérifié.
    func updatePassword(_ password: String, remember: Bool, for computer: BorrowedComputer) {
        guard var c = self.computer(computer.id) else { return }
        c.rememberPassword = remember
        update(c)
        setPassword(password, for: c)
        needsPassword.remove(c.id)
        Task { await refresh(c) }
    }

    /// « Emprunter » a buté sur ce mot de passe : il sera redemandé.
    func passwordRefused(_ id: UUID) { if computer(id) != nil { needsPassword.insert(id) } }

    func remove(_ computer: BorrowedComputer) {
        computers.removeAll { $0.id == computer.id }
        states[computer.id] = nil
        memory[computer.id] = nil
        needsPassword.remove(computer.id)
        if !demo { Keychain.delete(computer.id) }
        save()
    }

    private func update(_ computer: BorrowedComputer) {
        guard let i = computers.firstIndex(where: { $0.id == computer.id }) else { return }
        computers[i] = computer
        save()
    }

    private func save() {
        #if DEBUG
        // L'ordinateur de l'ami d'essai ne survit pas à l'essai.
        if demo, Self.trial != nil { return }
        #endif
        if let data = try? JSONEncoder().encode(computers) { defaults.set(data, forKey: key) }
    }

    private func startPolling() {
        polling = Task { [weak self] in
            while !Task.isCancelled {
                await self?.refreshAll()
                try? await Task.sleep(for: .seconds(Self.pollInterval))
            }
        }
    }

    func refreshAll() async {
        await withTaskGroup(of: Void.self) { group in
            for c in computers { group.addTask { await self.refresh(c) } }
        }
    }

    /// Le statut de la carte (« Disponible », « Occupé »…). Sans mot de passe
    /// (pas retenu, app relancée), rien n'est demandé : l'ami le tapera à « Emprunter ».
    func refresh(_ computer: BorrowedComputer) async {
        guard !mute else { return }
        // Refusé une fois, il ne repart pas : dix essais par minute, et personne ne l'a retapé.
        guard let password = password(for: computer), !needsPassword.contains(computer.id) else {
            if states[computer.id] == nil { states[computer.id] = .checking }
            return
        }
        guard pinned(computer) != nil, let target = computer.target else {
            // À comparer à « Emprunter ».
            if self.computer(computer.id) != nil { states[computer.id] = .checking }
            return
        }
        do {
            let status = try await Lend.status(target, login: computer.login, password: password)
            // Retiré pendant l'attente : rien n'est recréé pour lui (MAC-19).
            guard self.computer(computer.id) != nil else { return }
            changed.remove(computer.id)
            states[computer.id] = .status(status)
            if var c = self.computer(computer.id), c.host != status.host || c.computer != status.computer {
                c.host = status.host
                c.computer = status.computer
                update(c)
            }
        } catch let error as LendError where !error.unreachable {
            guard self.computer(computer.id) != nil else { return }
            if case .badCredentials = error { needsPassword.insert(computer.id) }
            if case .certificateChanged = error { changed.insert(computer.id) } else { changed.remove(computer.id) }
            states[computer.id] = .refused(ShareText.sentence(error.localizedDescription))
        } catch {
            if self.computer(computer.id) != nil { states[computer.id] = .offline }
        }
    }

    #if DEBUG
    /// Démonstration : « Ordinateur de Matthieu » sur l'accueil, dans l'état demandé
    /// (`-demoBorrowed free|busy|lent|locked|off|offline|slot`).
    func loadDemo(_ state: String) {
        for c in computers { remove(c) }
        guard let invite = LendInvite(json: #"{"host":"192.168.1.30","port":37462,"fingerprint":"sha256:ab12","login":"camille"}"#) else { return }
        let c = BorrowedComputer(invite: invite, host: "Matthieu", computer: "PC-SALON")
        computers = [c]
        memory[c.id] = "demo"
        setDemoState(state, for: c.id)
    }

    /// Vitrine : l'ordinateur de cet ami.
    func demoAdd(host: String, login: String) -> BorrowedComputer {
        for c in computers { remove(c) }
        let c = BorrowedComputer(invite: LendInvite(host: "192.0.2.24", port: 9443, fingerprint: nil, login: login), host: host)
        computers = [c]
        return c
    }
    func demoState(_ s: BorrowedState, for id: UUID) { states[id] = s }

    func setDemoState(_ state: String, for id: UUID) {
        let now = Date()
        switch state {
        case "offline": states[id] = .offline
        case "refused": states[id] = .refused(String(localized: "Identifiant ou mot de passe refusé."))
        case "mine":
            states[id] = .status(LendStatus(state: .lent, host: "Matthieu", computer: "PC-SALON", mine: true))
        case "slot":
            states[id] = .status(LendStatus(state: .busy, host: "Matthieu", computer: "PC-SALON",
                                            slot: LendSlot(now: false, next: LendPeriod(start: now.addingTimeInterval(86400 * 2), end: now.addingTimeInterval(86400 * 2 + 4 * 3600)))))
        case "slot-now":
            states[id] = .status(LendStatus(state: .free, host: "Matthieu", computer: "PC-SALON",
                                            slot: LendSlot(now: true, next: LendPeriod(start: now.addingTimeInterval(-3600), end: now.addingTimeInterval(2 * 3600)))))
        default:
            states[id] = .status(LendStatus(state: LendAvailability(rawValue: state) ?? .free, host: "Matthieu", computer: "PC-SALON"))
        }
    }
    #endif
}

extension LendInvite {
    private var fields: [String: Any] { (try? JSONSerialization.jsonObject(with: Data(json.utf8))) as? [String: Any] ?? [:] }

    /// Ce qu'un lien dit de l'empreinte, tant qu'elle n'est pas comparée.
    var claimed: String? { fields["claimed"] as? String }
    /// Le lien donne aussi un chemin par le relais.
    var byRelay: Bool { fields["route"] is [String: Any] }
    /// Son empreinte n'est plus qu'un dire.
    var unproven: LendInvite {
        guard let said = fingerprint ?? relayFingerprint else { return self }
        var j = fields
        j["fingerprint"] = nil
        j["claimed"] = said
        return (try? JSONSerialization.data(withJSONObject: j)).flatMap { String(data: $0, encoding: .utf8) }.flatMap(LendInvite.init(json:)) ?? self
    }

    private func with(_ key: String, _ value: String) -> LendInvite {
        var j = fields
        j[key] = value
        return (try? JSONSerialization.data(withJSONObject: j)).flatMap { String(data: $0, encoding: .utf8) }.flatMap(LendInvite.init(json:)) ?? self
    }

    /// L'invitation avec l'identifiant tapé par l'ami, la Station et la route du lien gardées.
    func with(login: String) -> LendInvite { login.isEmpty || login == self.login ? self : with("login", login) }

    /// La même, avec l'empreinte de sa Station : celle que le relais exigera aussi.
    func with(fingerprint: String) -> LendInvite {
        var j = fields
        j["fingerprint"] = fingerprint
        if var route = j["route"] as? [String: Any] {
            route["admin_fp"] = fingerprint
            j["route"] = route
        }
        return (try? JSONSerialization.data(withJSONObject: j)).flatMap { String(data: $0, encoding: .utf8) }.flatMap(LendInvite.init(json:)) ?? self
    }

    /// L'empreinte que donne la route du lien, quand le lien n'en a pas d'autre.
    private var relayFingerprint: String? { (fields["route"] as? [String: Any])?["admin_fp"] as? String }
}
