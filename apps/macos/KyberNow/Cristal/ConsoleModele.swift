// Ce que font les feuilles des consoles : associer (le compte, puis le code),
// les comptes, envoyer et recevoir. Aucun dessin ici.

import Combine
import KyberKit
import SwiftUI

@MainActor
final class ConsoleSheets: ObservableObject {
    enum Pair: Equatable { case which, sony, waiting, byHand, code, refused, paired }
    enum Accounts: Equatable { case list, send, sendCode, sent, receive, received }

    @Published var pair: Pair?
    @Published var accounts: Accounts?
    /// La page précédente revient du même côté.
    @Published private(set) var back = false
    @Published private(set) var target: PairTarget?
    /// Le compte avec lequel on associe.
    @Published var account: PSNAccount?
    @Published var code = ""
    @Published var error: String?
    @Published private(set) var busy = false
    @Published var manualID = ""
    @Published var manualName = ""
    /// La page de Sony, dans sa fenêtre.
    @Published var web = false
    /// Un compte à renommer ou à retirer, dans la liste.
    @Published var renaming: PSNAccount?
    @Published var newName = ""
    @Published var removing: PSNAccount?
    @Published var note: String?
    let handoff = PSHandoffModel()
    /// « Valable encore 5:00 ».
    @Published var until: Date?
    private(set) var pairedID: UUID?
    private var turn = 0
    private var watch: Set<AnyCancellable> = []

    unowned let app: AppModel
    var store: PlayStationStore { app.playstation }

    init(app: AppModel) {
        self.app = app
        handoff.objectWillChange.receive(on: DispatchQueue.main).sink { [weak self] _ in self?.objectWillChange.send() }.store(in: &watch)
        handoff.$received.compactMap { $0 }.sink { [weak self] _ in
            guard let self, self.accounts == .receive else { return }
            // Reçu pendant une association : elle reprend, avec le compte arrivé.
            if let t = self.target, t.found != nil, self.pair != nil, !self.free.isEmpty { self.closeAccounts(); return self.start(t) }
            self.pair = nil
            self.show(.received)
        }.store(in: &watch)
        handoff.$code.sink { [weak self] c in self?.until = c == nil ? nil : Date().addingTimeInterval(300) }.store(in: &watch)
    }

    // MARK: Associer

    var name: String { target?.found?.name ?? "" }
    var free: [PSNAccount] { target?.found.map { store.unpairedAccounts(hostID: $0.hostID) } ?? [] }
    var digits: String { code.filter(\.isNumber) }
    var manualValid: Bool { Data(base64Encoded: manualID.trimmingCharacters(in: .whitespaces))?.count == 8 }
    /// Sans console : un compte de plus, rien à associer ensuite.
    var alone: Bool { target?.found == nil }

    func start(_ t: PairTarget) {
        (target, account, code, error, manualID, manualName, back, busy) = (t, nil, "", nil, "", "", false, false)
        accounts = nil
        let free = self.free
        if t.found != nil, free.count == 1 { account = free[0]; pair = .code } else { pair = t.found != nil && free.count > 1 ? .which : .sony }
    }

    func go(_ p: Pair, back: Bool = false) { (self.back, error) = (back, nil); if p == .code { code = "" }; pair = p }
    func take(_ a: PSNAccount) { account = a; go(.code) }
    /// Le choix du compte, ou celui de Sony quand il n'y en a pas d'autre.
    /// Pas pendant l'envoi du code : la console répondrait pour un autre compte que celui affiché.
    func other() { guard !busy else { return }; go(free.isEmpty ? .sony : .which, back: true) }
    func closePair() { turn += 1; (pair, web, busy) = (nil, false, false) }

    func openSony() { error = nil; web = true; if pair != .waiting { go(.waiting) } }
    func sonyClosed() { if web { web = false }; if pair == .waiting, !busy { go(.sony, back: true) } }

    /// Sony a rendu son adresse de retour : l'identifiant et le pseudo en sont tirés.
    func signedIn(_ url: URL) {
        guard !busy else { return }
        (busy, web) = (true, false)
        turn += 1
        let mine = turn
        Task {
            let result = await Task.detached { PlayStation.account(redirect: url) }.value
            guard mine == turn else { return }
            busy = false
            switch result {
            case let .success(read): kept(read.id, name: read.onlineID)
            case let .failure(e):
                KyberLog.app.notice("PlayStation : identifiant du compte non lu (\(e.detail, privacy: .public))")
                go(.sony, back: true)
                error = gm("pairing.couldntReadTheAccountId")
            }
        }
    }

    func useManual() { if manualValid { kept(manualID.trimmingCharacters(in: .whitespaces), name: manualName) } }

    private func kept(_ id: String, name: String?) {
        let (a, existed) = store.keep(accountID: id, name: name)
        guard !alone else { closePair(); accounts = .list; note = existed ? PSText.alreadyHere : nil; return }
        account = a
        go(.code)
    }

    func associate() {
        guard digits.count == 8, !busy, let found = target?.found, let account, let id = store.accountID(account), let pin = UInt32(digits) else { return }
        #if DEBUG
        guard RealNetwork.allowed else { return }  // Démonstration : le verrou est dans l'appel.
        #endif
        (busy, error) = (true, nil)
        turn += 1
        let mine = turn
        Task {
            let result = await Task.detached { PlayStation.regist(address: found.address, target: found.target, account: id, pin: pin) }.value
            // Associée quand même si la feuille a été fermée entre-temps.
            var done: PlayStationConsole?
            if case let .success(r) = result { done = store.paired(found, registered: r, account: account.id) }
            guard mine == turn else { return }
            busy = false
            // Le compte associé, pas celui qu'on regarderait entre-temps.
            self.account = account
            if let done { pairedID = done.id; app.selectedID = done.id; return go(.paired) }
            guard case let .failure(e) = result else { return }
            if e == .account { go(.refused) } else { error = Self.words(e) }
        }
    }

    static func words(_ e: PlayStation.RegistError) -> String {
        switch e {
        case .wrongCode: gm("pairing.codeRefusedItChangesEvery")
        case .noAnswer: gm("pairing.theConsoleIsntAnsweringKeep")
        default: PSText.regist(e)
        }
    }

    func playNow() {
        let id = pairedID
        closePair(); closeAccounts()
        guard let c = id.flatMap(store.console) ?? store.consoles.last else { return }
        app.selectedID = c.id
        store.status(c) == .standby ? store.wakeAndPlay(c, app: app) : store.play(c, app: app)
    }

    // MARK: Comptes, envoyer, recevoir

    func openAccounts(_ page: Accounts = .list) { (pair, back, note) = (nil, false, nil); show(page) }
    func show(_ p: Accounts, back: Bool = false) {
        (self.back, renaming, removing, error) = (back, nil, nil, nil)
        if accounts != p {
            if p == .send { handoff.startDiscovery() }
            if p == .receive { handoff.startReceiving(store: store) } else if accounts == .receive { handoff.stopReceiving() }
            if p == .sendCode { code = "" }
        }
        accounts = p
    }
    func closeAccounts() { handoff.stop(); (accounts, renaming, removing) = (nil, nil, nil) }

    /// « 2 comptes et 2 consoles ».
    var load: String {
        let n = store.accounts.count
        let a = n == 1 ? String(localized: "1 compte") : String(localized: "\(n) comptes"), c = PSText.consoleCount(store.consoles.count)
        return String(localized: "\(a) et \(c)")
    }

    func send() {
        guard digits.count == 6, let to = handoff.chosen else { return }
        error = nil
        handoff.send(code: digits, store: store)
        Task {
            while handoff.sending { try? await Task.sleep(for: .milliseconds(60)) }
            guard accounts == .sendCode, handoff.chosen == to, let r = handoff.sendResult else { return }
            if r.ok { show(.sent) } else { error = r.text }
        }
    }
}
