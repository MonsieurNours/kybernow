// Les fenêtres du prêt, posées sur l'accueil : préparer un code, une demande,
// un créneau qui commence ; chez l'ami, son mot de passe, un lien d'invitation,
// un compte d'ami, une invitation avec mot de passe.

import KyberKit
import SwiftUI

/// Une fenêtre du prêt.
struct LendDialog<Content: View>: View {
    let shown: Bool
    var wide = false
    let cancel: () -> Void
    @ViewBuilder let content: () -> Content
    @Environment(\.knUnit) private var u
    var body: some View {
        KNDialog(shown: shown, width: wide ? 560 : 480, insets: EdgeInsets(top: 32, leading: 34, bottom: 28, trailing: 34), fades: true, cancel: cancel) { content() }
    }
}

/// Les gestes d'une fenêtre : côte à côte ; dans une feuille de téléphone, l'un sous l'autre, sur toute la largeur.
struct DialogActions<Content: View>: View {
    @ViewBuilder let content: () -> Content
    @Environment(\.rgPhone) private var phone
    @Environment(\.knUnit) private var u
    var body: some View {
        if phone { SheetButtons { VStack(spacing: 10 * u, content: content).environment(\.knWide, true) } } else { HStack(spacing: 10 * u, content: content).fixedSize() }
    }
}

/// Les boutons d'une feuille de téléphone. Trop haute pour l'écran, la feuille les prend et les garde en bas, entiers ; son texte défile.
struct SheetButtons<Content: View>: View {
    @ViewBuilder let content: () -> Content
    @Environment(\.knSheetPins) private var pins
    var body: some View {
        if pins { Color.clear.frame(height: 0).preference(key: SheetButtonsKey.self, value: AnyView(content())) } else { content() }
    }
}

struct SheetButtonsKey: PreferenceKey {
    static var defaultValue: AnyView? { nil }
    static func reduce(value: inout AnyView?, nextValue: () -> AnyView?) { value = nextValue() ?? value }
}

extension EnvironmentValues {
    /// La feuille ne tient pas à l'écran : elle pose elle-même ses boutons.
    @Entry var knSheetPins = false
}

struct DialogTitle: View {
    let text: String
    var size: CGFloat
    @Environment(\.rgPhone) private var phone
    init(_ text: String, size: CGFloat = 29) { self.text = text; self.size = size }
    var body: some View { KNText(text, .title(phone ? 25 : size, leading: 1.06, tracking: -0.024), wrap: .balance).accessibilityAddTraits(.isHeader).knItem() }
}

struct DialogWords: View {
    let text: String
    var small = false
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    init(_ text: String, small: Bool = false) { (self.text, self.small) = (text, small) }
    var body: some View { KNText(text, .body(16), color: small ? kn.muted : kn.textSecond).padding(.top, 10 * u).knItem() }
}

struct LendDialogs: View {
    @ObservedObject var app: AppModel
    @ObservedObject var store: HostStore
    @ObservedObject var journey: JourneyModel
    let found: FoundComputers
    init(app: AppModel, found: FoundComputers) { (self.app, store, journey, self.found) = (app, app.store, app.journey, found) }

    var body: some View {
        LendCodeDialog(app: app)
        LendAsked(app: app, store: store)
        BorrowPassword(app: app)
        LendInvited(app: app, journey: journey)
        LendAccount(app: app, journey: journey, found: found)
        LendRedeem(app: app, journey: journey)
    }
}

// MARK: - L'hôte

extension AppModel {
    /// La fenêtre « Prêter » s'ouvre : son code en cours, les apps permises, les demandes.
    func prepareLend(_ host: Host) {
        let m = LendHostModel(console: store.console(for: host)) { [store] in store.lendAvailability(of: host.id) }
        #if DEBUG
        m.demo = store.demo
        #endif
        lendModel = m
        lendApps = []
        guard !store.demo else { return }
        Task {
            await m.load()
            // Sans session, personne d'autre ne redit la vue : le lien « hors de chez
            // vous » d'un code neuf arrive ainsi, puis les demandes.
            Task { [weak self, weak m] in
                while let self, let m, lendModel === m, lending?.id == host.id {
                    try? await Task.sleep(for: .seconds(2))
                    if m.relay == .connecting, let view = try? await store.console(for: host)?.lendState() { store.setLend(view, for: host.id) }
                }
            }
            guard let console = store.console(for: host), let data = try? await console.computer("GET", "lend", body: nil) else { return }
            let j = RgJSON(data: data), shelf = titles.shelves[host.id]
            var apps = j.list("apps").compactMap { a in a.text("name").map { n in LendAllowed.App(id: a.text("target") ?? n, name: n, cover: shelf?.cover(named: n)) } }
            // Steam seulement si l'hôte le permet.
            if j.bool("steam") == true, (store.status[host.id]?.info?.os ?? "").contains("Windows") { apps.insert(.init(id: "steam", name: "Steam", cover: nil, steam: true), at: 0) }
            if lending?.id == host.id { lendApps = apps }
        }
    }
}

/// « Prêter {ordinateur} » : la durée, le compte Steam, puis le code.
private struct LendCodeDialog: View {
    @ObservedObject var app: AppModel
    @State private var last: Host?
    var body: some View {
        let host = app.lending ?? last
        LendDialog(shown: app.lending != nil, wide: true, cancel: { app.lending = nil }) {
            if let host, let model = app.lendModel { LendCodePage(app: app, host: host, model: model) }
        }
        .onChange(of: app.lending?.id, initial: true) { _, _ in if let h = app.lending { last = h } }
    }
}

private struct LendCodePage: View {
    let app: AppModel
    let host: Host
    @ObservedObject var model: LendHostModel
    @State private var copied = false
    @Environment(\.rgPhone) private var phone
    private static var friend: String { Available.everything ? "Sam" : String(localized: "Votre ami") }
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        DialogTitle(lend("lend", ["n": host.name]))
        if let code = model.code { ready(code) } else { create }
        if let e = model.error { KNText(e, .body(16, weight: 550), color: kn.bad).padding(.top, 14 * u) }
    }

    @ViewBuilder private var create: some View {
        row(lend("duration"), KNChoice(label: lend("duration"), options: LendDuration.allCases.enumerated().map { .init(id: $1, title: lend("dureeV.\($0)")) }, selection: model.duration, narrow: phone) { model.duration = $0 })
        row(lend("steamAccount"), KNChoice(label: lend("steamAccount"), options: LendSteam.allCases.map { .init(id: $0, title: lend("steamV.\($0.rawValue)")) }, selection: model.steam, narrow: phone) { model.steam = $0 })
        KNText(lend("steamT.\(model.steam.rawValue)", ["a": Self.friend]), .body(), color: kn.textSecond).padding(.top, 10 * u)
        LendAllowed(apps: app.lendApps).padding(.top, 18 * u)
        VStack(alignment: .leading, spacing: 14 * u) { kn.line.frame(height: 1); KNText(lend("aGameCanReadYour"), .body(15), color: kn.muted) }.padding(.top, 14 * u)
        DialogActions {
            KNButton(lend("createACode"), kind: .primary, size: .large) { Task { await model.createCode() } }.disabled(model.busy).keyboardShortcut(.defaultAction)
            KNButton(lend("cancel"), kind: .bare, size: .large) { app.lending = nil }.keyboardShortcut(.cancelAction)
        }
        .padding(.top, 22 * u)
    }

    @ViewBuilder private func ready(_ code: LendCodeView) -> some View {
        RgColumns(spacing: 24, gap: 18) {
            VStack(alignment: .leading, spacing: 0) {
                KNCodeTiles(Share.formatCode(code.code), size: 33).padding(.bottom, 12 * u)
                KNText(lend("forOneSessionValidFor"), .body(), color: kn.muted)
                HStack(spacing: 10 * u) {
                    KNButton(lend(copied ? "linkCopied" : "copyLink"), icon: copied ? .ok : nil, size: .small) {
                        guard let link = model.linkToCopy else { return }
                        PlainCopy.set(link)
                        copied = true
                        Task { try? await Task.sleep(for: .seconds(2)); copied = false }
                    }
                    .disabled(model.linkToCopy == nil)
                    KNButton(lend("cancelTheCode"), kind: .bare, size: .small) { Task { await model.cancelCode() } }.disabled(model.busy)
                }
                .fixedSize().padding(.top, 22 * u)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if let link = model.linkToCopy { SessionQR(link: link, framed: true).frame(width: 152 * u, height: 152 * u).frame(maxWidth: phone ? .infinity : nil) }
        }
        .padding(.top, 20 * u)
        LendAllowed(apps: app.lendApps).padding(.top, 18 * u)
        KNText(lend("yourFriendEntersThisCode"), .body(), color: kn.textSecond).padding(.top, 14 * u)
        // Fermer sans rien annuler : Échap, ou un clic à côté.
        Button("") { app.lending = nil }.keyboardShortcut(.cancelAction).opacity(0).frame(width: 0, height: 0).accessibilityHidden(true)
    }

    private func row(_ name: String, _ choice: some View) -> some View {
        RgColumns(alignment: .center, spacing: 12, gap: 8) { KNText(name, .body(16, weight: 600), maxLines: 1).frame(width: 150 * u, alignment: .leading).accessibilityHidden(true); choice }.padding(.top, 18 * u).knItem()
    }
}

/// « Apps permises » : combien, et les six premières.
struct LendAllowed: View {
    struct App: Identifiable { var id: String, name: String, cover: URL?, steam = false }
    let apps: [App]
    @Environment(\.rgPhone) private var phone
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    static func words(_ apps: [App]) -> String {
        func number(_ n: Int) -> String { Ecran.known("settings", "lend.nombres.\(n)") ?? "\(n)" }
        let games = apps.filter { !$0.steam }.count
        let s = apps.contains(where: \.steam) && games > 1 ? lend("steamAndGames", ["n": number(games)]) : lend("apps", ["n": number(apps.count)])
        return s.prefix(1).uppercased() + s.dropFirst()
    }

    var body: some View {
        if !apps.isEmpty {
            HStack(spacing: 18 * u) {
                VStack(alignment: .leading, spacing: 0) {
                    KNText(lend("allowedApps"), .body(16, weight: 620, leading: 1.35))
                    KNText(Self.words(apps), .body(15, leading: 1.35), color: kn.muted)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                HStack(spacing: (phone ? 3 : 6) * u) {
                    ForEach(apps.prefix(6)) { a in
                        Group {
                            if let c = a.cover { RemotePicture(url: c) } else {
                                LinearGradient(stops: [.init(color: KN.color(0x2C3A48), location: 0), .init(color: KN.color(0x101820), location: 0.55), .init(color: KN.color(0x2A2368), location: 1)], startPoint: .topLeading, endPoint: .bottomTrailing)
                                    .overlay { KNIcon(.apps, side: KNIcon.side(for: 15) * u, color: KN.color(0xC9BFFF)) }
                            }
                        }
                        .frame(width: (phone ? 25 : 32) * u, height: (phone ? 35 : 44) * u).clipShape(RoundedRectangle(cornerRadius: 5 * u, style: .circular))
                    }
                }
                .accessibilityHidden(true)
            }
            .padding(.top, 16 * u).overlay(alignment: .top) { kn.line.frame(height: 1) }
            .accessibilityElement(children: .combine)
        }
    }
}

/// « Sam veut emprunter l'ordinateur. » ; un créneau qui commence. En session,
/// l'avis de la session le dit à sa place.
private struct LendAsked: View {
    @ObservedObject var app: AppModel
    @ObservedObject var store: HostStore
    @State private var last: Asked?
    @State private var seen: Set<String> = []
    @State private var busy = false
    @State private var gate = ListGate()

    private struct Asked: Equatable { var host: Host, request: LendRequest }

    private var asked: Asked? {
        guard app.route == .home else { return nil }
        for h in store.ordered where app.sessions.session(for: h.id) == nil {
            if let r = store.lends[h.id]?.requests.first(where: { !seen.contains($0.id) }) { return Asked(host: h, request: r) }
        }
        return nil
    }

    var body: some View {
        let now = asked, a = now ?? last
        LendDialog(shown: now != nil, cancel: { if let r = now?.request { seen.insert(r.id) } }) {
            if let a {
                LendAskWords(request: a.request)
                LendAskActions(request: a.request, keys: true) { yes in gate.run { if let yes { answer(a, yes) } else { seen.insert(a.request.id) } } }.disabled(busy)
            }
        }
        .onChange(of: now, initial: true) { _, n in
            gate.show([n?.request.id ?? ""])
            if let n { last = n }
        }
    }

    private func answer(_ a: Asked, _ yes: Bool) {
        busy = true
        Task {
            if let why = await store.answerLend(a.host, a.request, accept: yes) { app.show(why, warning: true) } else {
                seen.insert(a.request.id)
                if yes { app.homePage = .home; app.selectedID = a.host.id }
                if !yes { app.show(a.request.slot ? lend("timeSlotCancelled") : lend("youDeclinedSRequest", ["a": a.request.name])) }
            }
            busy = false
        }
    }
}

// MARK: - L'ami

/// « Emprunter à {hôte} » : son identifiant et son mot de passe, vérifiés avant d'ouvrir une session.
private struct BorrowPassword: View {
    @ObservedObject var app: AppModel
    @State private var last: BorrowedComputer?
    @State private var login = ""
    @State private var password = ""
    @State private var remember = true
    @State private var error: String?
    @State private var busy = false
    @State private var asked = AskTurn()
    @State private var proof: BorrowProof?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        let c = app.borrowPassword ?? last, h = c?.hostName ?? ""
        LendDialog(shown: app.borrowPassword != nil, cancel: close) {
            if case let .compare(print)? = proof, let c {
                LendCompare(name: c.title, fingerprint: print, who: h.isEmpty ? nil : h) { app.borrowed.compared(c, print); proof = .sure } different: { close(); app.show(Ecran.link("start.wrongComputer.thisIsntTheComputerYou"), warning: true) }
            } else {
            DialogTitle(lend("borrowFrom", ["h": h]))
            DialogWords(lend("withTheAccountGaveYou", ["h": h]))
            VStack(alignment: .leading, spacing: 14 * u) {
                LendField(lend("username"), text: $login, error: error != nil) { borrow() }
                LendField(lend("password"), text: $password, error: error != nil, secret: true, starts: true) { borrow() }
                LendCheck(title: lend("rememberThePassword"), on: $remember)
                if let error { KNText(error, .body(16, weight: 550), color: kn.bad) }
                DialogActions {
                    KNButton(lend("borrow"), kind: .primary, size: .large, action: borrow).disabled(password.isEmpty || login.isEmpty || busy).keyboardShortcut(.defaultAction)
                    KNButton(lend("cancel"), kind: .bare, size: .large, action: close).keyboardShortcut(.cancelAction)
                }
                .padding(.top, 4 * u)
            }
            .padding(.top, 18 * u).knItem()
            }
        }
        .onChange(of: app.borrowPassword?.id, initial: true) { _, _ in
            asked.leave()
            guard let n = app.borrowPassword else { return }
            (last, login, password, remember, busy) = (n, n.login, "", n.rememberPassword, false)
            error = nil
            proof = n.invite.fingerprint == nil ? nil : .sure
            if proof == nil { prove(n) }
            #if DEBUG
            if Available.everything { (password, error) = ("meridien", app.demoLendError) }
            #endif
        }
        .onChange(of: password) { _, _ in if !Available.everything { error = nil } }
    }

    private func close() { app.borrowPassword = nil }
    /// L'empreinte d'abord : comparée ou connue, et le mot de passe peut partir.
    private func prove(_ c: BorrowedComputer) {
        (busy, error) = (true, nil)
        let asked = asked, mine = asked.ask()
        Task {
            let p = await app.borrowed.proof(of: c.invite)
            guard asked.current(mine), app.borrowPassword?.id == c.id else { return }
            busy = false
            switch p {
            case .changed: close(); app.show(Ecran.link("start.wrongComputer.thisIsntTheComputerYou"), warning: true)
            case .silent: error = Ecran.link("start.address.nothingAnswersAtThisAddress")
            default: proof = p
            }
        }
    }
    private func borrow() {
        guard !busy, let c = app.borrowPassword else { return }
        guard proof == .sure else { return prove(c) }
        guard !password.isEmpty else { return }
        busy = true
        let asked = asked, mine = asked.ask()
        Task {
            let why = await app.borrowed.check(password, login: login.trimmed, remember: remember, for: c)
            // Fermée pendant la vérification : ni session, ni erreur sur la suivante.
            guard asked.current(mine), app.borrowPassword?.id == c.id else { return }
            busy = false
            // Refusé : la fenêtre le dit, sans ouvrir de session pour rien.
            if let why { error = why; return }
            close()
            if let now = app.borrowed.computer(c.id) { app.borrow(now) }
        }
    }
}

/// « Camille vous prête son ordinateur. » : il s'ajoute, le mot de passe viendra à « Emprunter ».
private struct LendInvited: View {
    @ObservedObject var app: AppModel
    @ObservedObject var journey: JourneyModel
    @State private var last: LendInvite?
    @Environment(\.knUnit) private var u
    var body: some View {
        let i = journey.lent ?? last
        LendDialog(shown: journey.lent != nil, cancel: { journey.lent = nil }) {
            if let i {
                KNMiniBlock(side: 104 * u).padding(.top, -8 * u).padding(.leading, -8 * u).padding(.bottom, 13 * u).accessibilityHidden(true)
                DialogTitle((i.name ?? app.borrowed.existing(for: i)?.hostName).map { lend("isLendingYouTheirComputer", ["h": $0]) } ?? lend("withAFriendAccount"))
                DialogWords(lend("itsAddedToYourHome", ["identifiant": i.login]))
                DialogActions {
                    KNButton(lend("add"), kind: .primary, size: .large) { 
                        do { let c = try app.borrowed.keep(i); journey.lent = nil; journey.borrowed(c) } catch { journey.lent = nil; app.show(BorrowTrust.changed(app.borrowed.existing(for: i)?.hostName ?? i.host), warning: true) }
                    }.keyboardShortcut(.defaultAction)
                    KNButton(lend("cancel"), kind: .bare, size: .large) { journey.lent = nil }.keyboardShortcut(.cancelAction)
                }
                .padding(.top, 22 * u).knItem()
            }
        }
        .onChange(of: journey.lent, initial: true) { _, n in if let n { last = n } }
    }
}

/// « Avec un compte d'ami » : son ordinateur (trouvé sur ce réseau, ou son
/// adresse), l'identifiant et le mot de passe. Sans empreinte annoncée, elle se
/// compare avant que le mot de passe parte.
private struct LendAccount: View {
    @ObservedObject var app: AppModel
    @ObservedObject var journey: JourneyModel
    @ObservedObject var found: FoundComputers
    @State private var picked: FoundComputers.Item?
    @State private var address = ""
    @State private var login = ""
    @State private var password = ""
    @State private var error: String?
    @State private var busy = false
    /// L'empreinte à comparer, et l'invitation qui la prendra.
    @State private var compare: LendInvite?
    @State private var gate = ListGate()
    @State private var asked = AskTurn()
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var near: [FoundComputers.Item] { Available.everything ? [] : Array(found.all.prefix(4)) }

    var body: some View {
        LendDialog(shown: journey.lentAccount, wide: true, cancel: close) {
            if let compare { check(compare) } else { form }
        }
        .onChange(of: near.map(\.id), initial: true) { _, ids in
            gate.show(ids)
            if let p = picked, !ids.contains(p.id) { picked = nil }
        }
        .onChange(of: journey.lentAccount, initial: true) { _, on in
            asked.leave()
            guard on else { return }
            (picked, address, login, password, error, busy, compare) = (nil, "", "", "", nil, false, nil)
            #if DEBUG
            if Available.everything { (address, login, password) = ("192.168.1.24:8080", "sam", "meridien") }
            #endif
        }
    }

    @ViewBuilder private var form: some View {
        DialogTitle(lend("withAFriendAccount"))
        DialogWords(lend("onTheSameNetworkAs", ["h": Available.everything ? "Camille" : String(localized: "votre ami")]))
        VStack(alignment: .leading, spacing: 14 * u) {
            if !near.isEmpty {
                VStack(spacing: 6 * u) { ForEach(near) { n in LendNear(name: n.name, on: picked?.id == n.id) { gate.run { picked = picked?.id == n.id ? nil : n; address = ""; error = nil } } } }
                    .accessibilityElement(children: .contain).accessibilityLabel(Text(verbatim: Ecran.link("start.add.onThisNetwork")))
            }
            if picked == nil { LendField(lend("addressOfTheComputer"), text: $address, prompt: "192.168.1.24:9443", mono: true, starts: near.isEmpty) { add() } }
            RgColumns(spacing: 14, gap: 14) {
                LendField(lend("username"), text: $login) { add() }.rgWidth(206)
                LendField(lend("password"), text: $password, error: error != nil, secret: true) { add() }
            }
            if let error { KNText(error, .body(16, weight: 550), color: kn.bad) }
            DialogActions {
                KNButton(lend("add"), kind: .primary, size: .large, action: add).disabled(picked == nil && address.trimmed.isEmpty || login.trimmed.isEmpty || password.isEmpty || busy).keyboardShortcut(.defaultAction)
                KNButton(lend("cancel"), kind: .bare, size: .large, action: close).keyboardShortcut(.cancelAction)
            }
            .padding(.top, 4 * u)
        }
        .padding(.top, 18 * u).knItem()
    }

    /// La forme de « Est-ce bien {nom} ? », dans la fenêtre. Rien n'est parti encore.
    @ViewBuilder private func check(_ i: LendInvite) -> some View {
        LendCompare(name: i.host, fingerprint: i.fingerprint) { compare = nil; send(i) } different: { close(); app.show(Ecran.link("start.wrongComputer.thisIsntTheComputerYou"), warning: true) }
    }

    private func close() { journey.lentAccount = false }

    private func add() {
        guard !busy, !login.trimmed.isEmpty, !password.isEmpty else { return }
        let nothing = Ecran.link("start.address.nothingAnswersAtThisAddress")
        guard let (host, port) = picked.map({ ($0.candidate.address, Int($0.candidate.port)) }) ?? CoreAddress.parse(address.trimmed, defaultPort: Int(Host.adminPort)) else { return error = nothing }
        let invite = LendInvite(host: host, port: UInt16(clamping: port), fingerprint: nil, login: login.trimmed)
        // Déjà connu : son empreinte aussi.
        if let known = app.borrowed.existing(for: invite)?.invite.fingerprint { return send(invite.with(fingerprint: known)) }
        (busy, error) = (true, nil)
        let asked = asked, mine = asked.ask(), announced = picked?.candidate.expected
        Task {
            let seen = await BorrowedStore.probe(invite.host, invite.port)
            guard asked.current(mine), journey.lentAccount else { return }
            busy = false
            if let announced, let seen, !Fingerprint.same(announced, seen) { close(); return app.show(Ecran.link("start.wrongComputer.thisIsntTheComputerYou"), warning: true) }
            if let seen { compare = invite.with(fingerprint: seen) } else { error = nothing }
        }
    }

    private func send(_ invite: LendInvite) {
        (busy, error) = (true, nil)
        let password = password, asked = asked, mine = asked.ask(), known = app.borrowed.existing(for: invite) != nil
        Task {
            let done: Result<BorrowedComputer, Error>
            do { done = .success(try await app.borrowed.add(invite: invite, password: password, remember: true)) } catch { done = .failure(error) }
            guard asked.current(mine), journey.lentAccount else {
                // Annulé pendant cette question : rien n'est ajouté.
                if case let .success(c) = done, !known { app.borrowed.remove(c) }
                return
            }
            busy = false
            switch done {
            case let .success(c): close(); journey.borrowed(c)
            case .failure(LendError.certificateChanged): error = BorrowTrust.changed(app.borrowed.existing(for: invite)?.hostName ?? invite.host)
            case let .failure(e): error = BorrowFlow.text(e)
            }
        }
    }
}

/// « Est-ce bien {nom} ? » : l'empreinte vue d'ici, à comparer avec Admin, avant tout mot de passe.
private struct LendCompare: View {
    let name: String
    let fingerprint: String?
    /// Celui qui prête, s'il dit son prénom : il lit les groupes dans son Admin.
    let who: String?
    let same: () -> Void
    let different: () -> Void
    @State private var gate = ListGate()
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    init(name: String, fingerprint: String?, who: String? = nil, same: @escaping () -> Void, different: @escaping () -> Void) { (self.name, self.fingerprint, self.who, self.same, self.different) = (name, fingerprint, who, same, different) }
    var body: some View {
        DialogTitle(Ecran.link("start.checkComputer.isThisReally", ["n": name])).onAppear { gate.show([fingerprint ?? ""]) }
        DialogWords(who.map { Ecran.link("start.checkComputer.askToReadYouThese", ["n": $0]) } ?? Ecran.link("start.checkComputer.askThePersonWhoInvited"))
        VStack(alignment: .leading, spacing: 10 * u) {
            FingerprintGroups(fingerprint: fingerprint)
            KNText(PairText.compare, .body(15), color: kn.muted)
        }
        .padding(.top, 20 * u).knItem()
        DialogActions {
            KNButton(Ecran.link("start.checkComputer.theyMatch"), kind: .primary, size: .large) { gate.run(same) }
            KNButton(Ecran.link("start.checkComputer.theyreDifferent"), size: .large) { gate.run(different) }
        }
        .padding(.top, 22 * u).knItem()
    }
}

/// Un ordinateur trouvé, à choisir.
private struct LendNear: View {
    let name: String
    let on: Bool
    let action: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        KNPressable(action: action, radius: 8 * u) { s in
            HStack(spacing: 12 * u) {
                KNMiniBlock(side: 30 * u, alive: on)
                KNText(name, .body(16, weight: 600), maxLines: 1).frame(maxWidth: .infinity, alignment: .leading)
                if on { KNIcon(.ok, side: 16 * u, color: kn.accent) }
            }
            .padding(.horizontal, 12 * u).frame(maxWidth: .infinity, minHeight: 46 * u)
            .background { let r = RoundedRectangle(cornerRadius: 8 * u, style: .circular); r.fill(s.hover ? kn.relief : kn.surface.opacity(0.62)).overlay { r.strokeBorder(on ? kn.accent : kn.line, lineWidth: on ? 1.5 : 1) } }
        }
        .accessibilityLabel(Text(verbatim: name)).accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// Un lien donne une autre empreinte que celle qu'on connaît : on garde la nôtre.
enum BorrowTrust {
    static func changed(_ host: String) -> String {
        String(localized: "Ce lien ne vient pas de l'ordinateur que vous connaissez chez \(host). Si \(host) a réinstallé KyberNow Station, retirez cet ordinateur, puis ajoutez-le de nouveau.")
    }
}

/// « Ajouter PC du bureau » : le mot de passe donné avec le code d'une invitation.
private struct LendRedeem: View {
    let app: AppModel
    @ObservedObject var journey: JourneyModel
    @State private var last: InviteAddModel?
    var body: some View {
        LendDialog(shown: journey.invite != nil, cancel: { journey.dropInvite() }) {
            if let m = journey.invite ?? last { LendRedeemPage(app: app, invite: m, cancel: { journey.dropInvite() }) }
        }
        .onChange(of: journey.invite.map(ObjectIdentifier.init), initial: true) { _, _ in if let n = journey.invite { last = n } }
    }
}

private struct LendRedeemPage: View {
    let app: AppModel
    @ObservedObject var invite: InviteAddModel
    let cancel: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        if case let .compare(print)? = invite.proof {
            LendCompare(name: invite.computer, fingerprint: print, same: invite.same, different: invite.different)
        } else { form }
    }

    @ViewBuilder private var form: some View {
        DialogTitle(lend("add2", ["n": invite.computer]))
        DialogWords(lend("thisInvitationAddsTheComputer"))
        VStack(alignment: .leading, spacing: 14 * u) {
            LendField(lend("password"), text: $invite.password, prompt: InviteText.placeholder, error: invite.failure != nil, secret: true, starts: true) { invite.add(to: app.store) }
            if let e = invite.failure { KNText(e, .body(16, weight: 550), color: kn.bad) }
            DialogActions {
                if invite.proof == .silent {
                    KNButton(Ecran.session("connectionLost.tryAgain"), kind: .primary, size: .large) { invite.look(in: app.store) }.keyboardShortcut(.defaultAction)
                } else {
                    KNButton(lend("addTheComputer"), kind: .primary, size: .large) { invite.add(to: app.store) }.disabled(!invite.canAdd && !Available.everything).keyboardShortcut(.defaultAction)
                }
                KNButton(lend("cancel"), kind: .bare, size: .large, action: cancel).keyboardShortcut(.cancelAction)
            }
            .padding(.top, 4 * u)
        }
        .padding(.top, 18 * u)
        .onChange(of: invite.password) { _, _ in if invite.proof == .sure { invite.passwordChanged() } }
        // Dès l'arrivée : « Ils sont différents » se dit sur la page d'avant.
        .onChange(of: invite.proof == .changed, initial: true) { _, wrong in
            if wrong { cancel(); app.show(Ecran.link("start.wrongComputer.thisIsntTheComputerYou"), warning: true) }
        }
    }
}

// MARK: - Les pièces

/// Un texte mis dans le presse-papiers de l'appareil.
enum PlainCopy {
    static func set(_ text: String) {
        #if os(macOS)
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
        #else
        UIPasteboard.general.string = text
        #endif
    }
}

/// Un champ d'une fenêtre du prêt : le même, sans la ligne d'aide dessous.
struct LendField: View {
    let label: String
    @Binding var text: String
    var prompt = ""
    var error = false
    var mono = false
    var secret = false
    var starts = false
    var submit: () -> Void = {}
    init(_ label: String, text: Binding<String>, prompt: String = "", error: Bool = false, mono: Bool = false, secret: Bool = false, starts: Bool = false, submit: @escaping () -> Void = {}) {
        (self.label, _text, self.prompt, self.error, self.mono, self.secret, self.starts, self.submit) = (label, text, prompt, error, mono, secret, starts, submit)
    }
    var body: some View { JourneyField(label, text: $text, prompt: prompt, error: error ? "" : nil, mono: mono, secret: secret, starts: starts, plain: true, submit: submit) }
}

struct LendCheck: View {
    let title: String
    @Binding var on: Bool
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.rgPhone) private var phone
    var body: some View {
        KNPressable(action: { on.toggle() }, radius: 6 * u) { s in
            HStack(spacing: 15 * u) {
                let r = RoundedRectangle(cornerRadius: 5 * u, style: .circular)
                r.fill(on ? kn.fill : .clear).overlay { r.strokeBorder(on ? .clear : s.hover ? kn.text : kn.muted, lineWidth: 1.5) }
                    .overlay { if on { KNIcon(.ok, side: 16 * u, color: kn.onFill) } }
                    .frame(width: 22 * u, height: 22 * u)
                KNText(title, .body())
            }
            .padding(.leading, 4 * u).frame(minHeight: 44 * u)
        }
        .fixedSize(horizontal: !phone, vertical: true)
        .accessibilityLabel(Text(verbatim: title)).accessibilityValue(Text(verbatim: rg(on ? "yes" : "no"))).accessibilityAddTraits(.isToggle)
    }
}
