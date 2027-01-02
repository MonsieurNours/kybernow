// L'ordinateur d'un ami, à la télé (docs/pret.md ; maquettes : `pret.ami.tele.*`) :
// ce qu'il en dit sur l'accueil et pendant l'emprunt, sa fin sur la dernière
// image, et quatre fenêtres : un lien reçu, un compte d'ami, une invitation, le
// mot de passe. Aucun identifiant ne part avant que l'empreinte soit comparée.

import KyberKit
import SwiftUI

private func start(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.link("start.\(key)", values) }

// MARK: - Un moment du prêt

/// L'état, le nom ou la phrase, le temps qui reste, les gestes.
struct TVLendColumn: View {
    let facts: LendFacts
    let focus: FocusState<String?>.Binding
    /// À l'accueil, Retour remonte d'abord au premier bouton.
    var home = false
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        if let c = facts.clock { TimelineView(.periodic(from: .now, by: 1)) { column(c, $0.date) } } else { column(nil, .now) }
    }

    private func words(_ s: String, _ c: LendClock?, _ now: Date) -> String {
        c.map { s.replacingOccurrences(of: "%t", with: LinkFormat.countdown($0.left(now).rounded(.up))) } ?? s
    }

    private func column(_ c: LendClock?, _ now: Date) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 15 * u) {
                KNDot(state: facts.dot, text: 31.5 * u).offset(y: 2 * u)
                KNText(facts.state, .body(31.5, weight: 600), maxLines: 1)
                if let s = facts.system { KNText(s, .body(31.5), color: kn.muted, maxLines: 1) }
            }
            .accessibilityElement(children: .combine)
            ComputerName(words(facts.title, c, now), size: 81, width: 998, leading: 1.02, lines: 3).frame(maxWidth: 998 * u, alignment: .leading).padding(.top, 18 * u).padding(.bottom, 21 * u)
            if let t = facts.text { KNText(words(t, c, now), .body(33), color: kn.textSecond).frame(maxWidth: 940 * u, alignment: .leading) }
            if let c, facts.bar { LendBar(part: c.part(now), warns: c.warns).frame(width: 660 * u, height: 18 * u).padding(.top, 35 * u) }
            if facts.working { LendWorking().frame(width: 450 * u, height: 12 * u).padding(.top, (facts.text == nil ? 24 : 42) * u) }
            if let t = facts.small { KNText(t, .body(27), color: kn.muted).padding(.top, 18 * u) }
            if !facts.actions.isEmpty {
                HStack(spacing: 15 * u) {
                    ForEach(Array(facts.actions.enumerated()), id: \.element.id) { i, a in
                        if home, i > 0 { TVActionItem(item: a, focus: focus).modifier(TVGoesUp()) } else { TVActionItem(item: a, focus: focus) }
                    }
                }
                    .padding(.top, 39 * u).frame(maxWidth: .infinity, alignment: .leading).focusSection()
            }
        }
        .accessibilityElement(children: .contain)
    }
}

/// On attend l'hôte, l'ordinateur se prépare, ou la réponse est non.
struct TVLendPage: View {
    let facts: LendFacts
    let layout: TVLayout
    let stage: StageDirector
    @FocusState private var focus: String?
    @State private var tv = TVFocus()
    @State private var owner = UUID()
    @Environment(\.knUnit) private var u

    private var first: String { facts.actions.first?.id ?? "cancel" }
    /// Retour fait ce que dit le dernier bouton : annuler, ou fermer.
    private func leave() { facts.actions.last?.run() }

    var body: some View {
        TVLendColumn(facts: facts, focus: $focus)
            .tvFits(1080 - 253.5 - 60)
            .frame(width: 1838 - TVLayout.lendColumn(u), alignment: .leading)
            .padding(.leading, TVLayout.lendColumn(u)).padding(.top, 253.5)
            .frame(width: 1920, height: 1080, alignment: .topLeading)
            .environment(\.tvFocus, tv)
            .defaultFocus($focus, first)
            .tvKeepsFocus($focus, first)
            .onExitCommand { if tv.takes { leave() } }
            // « En attente de Camille… » devient « Camille a refusé. » : un appui déjà parti ne ferme rien.
            .onChange(of: first + facts.title) { _, _ in
                tv.settles()
                #if DEBUG
                if TVVitrine.on { tv.shown = first }
                #endif
            }
            .onAppear {
                stage.pagePlace(layout.block(.lend), owner: owner)
                tv.settles()
                #if DEBUG
                if TVVitrine.on { tv.shown = first }
                #endif
            }
            .onChange(of: layout) { _, l in stage.pagePlace(l.block(.lend), owner: owner) }
            .onDisappear { stage.pagePlace(nil, owner: owner) }
    }
}

/// La fin d'un emprunt, sur sa dernière image.
struct TVFarewell: View {
    let facts: LendFarewell
    let picture: CGImage?
    let layout: TVLayout
    let stage: StageDirector
    @FocusState private var focus: String?
    @State private var tv = TVFocus()
    @State private var owner = UUID()
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var first: String { facts.actions.first?.id ?? "close" }

    var body: some View {
        ZStack {
            Group {
                if let picture {
                    Image(decorative: picture, scale: 1).resizable().aspectRatio(contentMode: .fill).frame(width: 1920 * 1.06, height: 1080 * 1.06).clipped()
                        .blur(radius: 27).colorMultiply(Color(white: 0.42))
                } else { KN.color(0x05070A) }
            }
            .frame(width: 1920, height: 1080).background(KN.color(0x05070A)).clipped().accessibilityHidden(true)
            if let c = facts.clock { TimelineView(.periodic(from: .now, by: 1)) { words(c, $0.date) } } else { words(nil, .now) }
        }
        .frame(width: 1920, height: 1080)
        .environment(\.tvFocus, tv)
        .defaultFocus($focus, first)
        .tvKeepsFocus($focus, first)
        .onExitCommand { if tv.takes { facts.actions.last?.run() } }
        .onChange(of: first + facts.title) { _, _ in
                tv.settles()
                #if DEBUG
                if TVVitrine.on { tv.shown = first }
                #endif
            }
        .onAppear {
            stage.pagePlace(layout.away, owner: owner)
            tv.settles()
            #if DEBUG
            if TVVitrine.on { tv.shown = first }
            #endif
        }
        .onDisappear { stage.pagePlace(nil, owner: owner) }
        .accessibilityAddTraits(.isModal)
    }

    private func words(_ c: LendClock?, _ now: Date) -> some View {
        VStack(spacing: 0) {
            KNLogo(size: 22, product: .share, wedge: KN.color(0x1E2832)).environment(\.knUnit, 1.5 * u).padding(.bottom, 51 * u)
            KNText(facts.title, .title(87, leading: 1.06, tracking: -0.03), wrap: .balance, align: .center).frame(maxWidth: 1740 * u).accessibilityAddTraits(.isHeader)
            if let t = facts.text {
                KNText(c.map { t.replacingOccurrences(of: "%t", with: LinkFormat.countdown($0.left(now).rounded(.up))) } ?? t, .body(30), color: kn.textSecond, align: .center)
                    .frame(maxWidth: 900 * u).padding(.top, 24 * u)
            }
            if let c { LendBar(part: c.part(now)).frame(width: 660 * u, height: 18 * u).padding(.top, 33 * u) }
            HStack(spacing: 15 * u) { ForEach(facts.actions) { TVActionItem(item: $0, focus: $focus) } }.padding(.top, 39 * u).focusSection()
        }
    }
}

// MARK: - Les fenêtres

/// La fenêtre ouverte devant l'accueil ou un parcours.
enum TVFriendSheet: Identifiable {
    case link(LendInvite), account, invitation(InviteAddModel), password(BorrowedComputer)
    /// Les comptes et les consoles d'un autre appareil (ConsolesTV.swift).
    case receive
    /// « Utiliser cet appareil comme écran », et la demande d'un ordinateur (EcranEnPlusTV.swift).
    case display, asked(NearRequest)
    var id: String {
        switch self {
        case let .link(i): "lien \(i.id)"
        case .account: "compte"
        case let .invitation(m): "invitation \(ObjectIdentifier(m).hashValue)"
        case let .password(c): "motdepasse \(c.id)"
        case .receive: "recevoir"
        case .display: "ecran"
        case let .asked(r): "demande \(r.computerID) \(r.id)"
        }
    }
}

extension AppModel {
    /// Rien d'autre n'est ouvert devant l'accueil, et l'on n'écrit pas.
    private var roomForRequest: Bool {
        switch journey.page { case .address?, .credentials?, .join?, .relay?: return false; default: break }
        return allTitles == nil && autoTest.panel == nil && !accountMenu && removing == nil && signingOut == nil && welcome.away == nil && store.stationConfirm == nil && store.stationNotice == nil
    }
    var friendSheet: TVFriendSheet? {
        if let c = borrowPassword { return .password(c) }
        if consoles.accounts == .receive { return .receive }
        if let i = journey.lent { return .link(i) }
        if let m = journey.invite { return .invitation(m) }
        if journey.lentAccount { return .account }
        if near.offering { return .display }
        // La dernière : ce que l'on tape reste.
        return roomForRequest ? near.center.request.map { .asked($0) } : nil
    }
    func closeFriendSheet() {
        if consoles.accounts == .receive { consoles.closeAccounts() }
        borrowPassword = nil
        near.offering = false
        journey.lent = nil
        journey.lentAccount = false
        if journey.invite != nil { journey.dropInvite() }
    }
    /// L'empreinte n'est pas la bonne : rien n'est parti, rien n'est ajouté.
    fileprivate func wrongFriend() {
        closeFriendSheet()
        show(start("wrongComputer.thisIsntTheComputerYou"), warning: true)
    }
}

struct TVFriendSheets: View {
    let sheet: TVFriendSheet
    let app: AppModel
    let found: FoundComputers
    var body: some View {
        switch sheet {
        case let .link(i): LinkSheet(app: app, invite: i)
        case .account: AccountSheet(app: app, found: found)
        case let .invitation(m): InvitationSheet(app: app, invite: m)
        case let .password(c): PasswordSheet(app: app, computer: c)
        case .receive: TVReceiveSheet(model: app.consoles)
        case .display: TVUseAsDisplay(app: app, near: app.near)
        case let .asked(r): TVNearRequest(near: app.near, request: r)
        }
    }
}

/// Une fenêtre : l'accueil s'assombrit, le focus reste dedans, Retour annule.
struct TVDialog<Content: View>: View {
    enum Look { case normal, wide, display }
    let first: String
    var look = Look.normal
    /// Ce que la fenêtre demande, quand cela change tout seul.
    var target = ""
    let cancel: () -> Void
    @ViewBuilder let content: (FocusState<String?>.Binding) -> Content
    @FocusState private var focus: String?
    @State private var tv = TVFocus()
    /// Le dernier champ : le clavier fermé, tvOS rend le focus d'une fenêtre à son élément d'office, donc à lui.
    @State private var held: String?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        let r = RoundedRectangle(cornerRadius: (look == .display ? 28 : 27) * u, style: .circular)
        ZStack {
            KN.color(0x05070A, look == .display ? 0.64 : 0.62)
            VStack(alignment: .leading, spacing: 0) { content($focus) }
                .frame(width: (look == .wide ? 880 : look == .display ? 980 : 798) * u, alignment: .leading)
                .padding(look == .display ? EdgeInsets(top: 64 * u, leading: 70 * u, bottom: 50 * u, trailing: 70 * u) : look == .wide ? EdgeInsets(top: 76 * u, leading: 180 * u, bottom: 70 * u, trailing: 180 * u) : EdgeInsets(top: 48 * u, leading: 51 * u, bottom: 48 * u, trailing: 51 * u))
                .background { r.fill(kn.surface).overlay { r.strokeBorder(look == .display ? kn.line : kn.lineStrong, lineWidth: 1) }.shadow(color: .black.opacity(look == .display ? 0 : 0.5), radius: 40 * u, y: 24 * u) }
        }
        .frame(width: 1920, height: 1080)
        .environment(\.knTextShadowOff, true)
        .environment(\.tvFocus, tv)
        .defaultFocus($focus, held ?? first)
        .onChange(of: focus) { _, now in if let now { held = now } }
        // Le clavier fermé, le focus reste au champ : il ne repart pas au premier.
        .tvKeepsFocus($focus, first, once: true)
        .onExitCommand(perform: cancel)
        .onChange(of: first + target) { _, _ in held = nil; tv.settles() }
        .onAppear {
            tv.settles()
            #if DEBUG
            if TVVitrine.on { tv.shown = TVVitrineState.focus ?? first }
            #endif
        }
        .accessibilityAddTraits(.isModal)
    }
}

private struct TVDialogTitle: View {
    let text: String
    init(_ text: String) { self.text = text }
    var body: some View { KNText(text, .title(43.5, leading: 1.06, tracking: -0.024), wrap: .balance).accessibilityAddTraits(.isHeader) }
}

private struct TVDialogWords: View {
    let text: String
    init(_ text: String) { self.text = text }
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View { KNText(text, .body(28.5), color: kn.textSecond).padding(.top, 15 * u) }
}

private struct TVDialogActions: View {
    let actions: [HomeAction]
    let focus: FocusState<String?>.Binding
    @Environment(\.knUnit) private var u
    var body: some View { HStack(spacing: 15 * u) { ForEach(actions) { TVActionItem(item: $0, focus: focus) } }.frame(maxWidth: .infinity, alignment: .leading).focusSection() }
}

/// Un champ d'une fenêtre. Un mot de passe se montre avec « Afficher », à sa droite.
private struct TVDialogField: View {
    let label: String
    @Binding var text: String
    let id: String
    let focus: FocusState<String?>.Binding
    var prompt = ""
    var width: CGFloat = 798
    var mono = false
    var secret = false
    var bad = false
    var submit: () -> Void = {}
    @State private var shown = false
    @Environment(\.knUnit) private var u
    /// « Afficher » : dans le champ, à droite ; le foyer y va par la droite.
    private static let eye: CGFloat = 156

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            KNText(label, .custom(26.25, weight: 600), maxLines: 1).frame(height: 47 * u, alignment: .topLeading).accessibilityHidden(true)
            HStack(spacing: 0) {
                TVField(prompt: prompt, text: $text, id: id, focus: focus, width: width - (secret ? Self.eye : 0), height: 69, size: 26.25, mono: mono, secure: secret && !shown, bad: bad, side: 21, shell: width, submit: submit)
                    .accessibilityLabel(Text(verbatim: label))
                if secret { TVItem(title: start(shown ? "common.hide" : "common.show"), id: id + "-voir", focus: focus, look: .bar) { shown.toggle() }.frame(width: Self.eye * u) }
            }
        }
    }
}

/// « Est-ce bien {nom} ? », dans la fenêtre.
private struct TVDialogCompare: View {
    let name: String
    let print: String
    /// Celui qui prête, s'il dit son prénom : il lit les groupes dans son Admin.
    var who: String?
    let focus: FocusState<String?>.Binding
    let same: () -> Void
    let different: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        TVDialogTitle(start("checkComputer.isThisReally", ["n": name]))
        TVDialogWords(who.map { start("checkComputer.askToReadYouThese", ["n": $0]) } ?? start("checkComputer.askThePersonWhoInvited"))
        TVPrintGroups(print: print, size: 42, gap: 12, pad: 20, tall: 22, radius: 14, mini: false).padding(.top, 30 * u)
        KNText(PairText.compare, .body(25), color: kn.muted).padding(.top, 15 * u)
        TVDialogActions(actions: [.init(id: "memes", title: start("checkComputer.theyMatch"), kind: .primary, run: same), .init(id: "differents", title: start("checkComputer.theyreDifferent"), run: different)], focus: focus).padding(.top, 33 * u)
    }
}

private struct TVDialogError: View {
    let text: String?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View { if let text { KNText(text, .body(25, weight: 550), color: kn.bad).padding(.top, 21 * u) } }
}

/// « Camille vous prête son ordinateur. » : il s'ajoute, le mot de passe viendra à « Emprunter ».
private struct LinkSheet: View {
    let app: AppModel
    let invite: LendInvite
    @Environment(\.knUnit) private var u
    var body: some View {
        TVDialog(first: "ajoute", cancel: app.closeFriendSheet) { focus in
            KNMiniBlock(side: 156 * u).padding(EdgeInsets(top: -12 * u, leading: -12 * u, bottom: 19.5 * u, trailing: 0)).accessibilityHidden(true)
            TVDialogTitle((invite.name ?? app.borrowed.existing(for: invite)?.hostName).map { lend("isLendingYouTheirComputer", ["h": $0]) } ?? lend("withAFriendAccount"))
            TVDialogWords(lend("itsAddedToYourHome", ["identifiant": invite.login]))
            TVDialogActions(actions: [.init(id: "ajoute", title: lend("add"), kind: .primary, run: add), .init(id: "annuler", title: lend("cancel"), kind: .bare, run: app.closeFriendSheet)], focus: focus).padding(.top, 33 * u)
        }
    }
    private func add() {
        do {
            let c = try app.borrowed.keep(invite)
            app.closeFriendSheet()
            app.journey.borrowed(c)
        } catch {
            app.closeFriendSheet()
            app.show(BorrowTrust.changed(app.borrowed.existing(for: invite)?.hostName ?? invite.host), warning: true)
        }
    }
}

/// « Avec un compte d'ami » : son ordinateur, vu sur ce réseau ou à son adresse, l'identifiant et le mot de passe.
private struct AccountSheet: View {
    let app: AppModel
    @ObservedObject var found: FoundComputers
    @State private var picked: FoundComputers.Item?
    @State private var address = ""
    @State private var login = ""
    @State private var password = ""
    @State private var error: String?
    @State private var busy = false
    /// L'empreinte à comparer, et l'invitation qui la prendra.
    @State private var compare: LendInvite?
    @State private var asked = AskTurn()
    @State private var gate = ListGate()
    @Environment(\.knUnit) private var u

    private var near: [FoundComputers.Item] { Available.everything || app.store.demo ? [] : Array(found.all.prefix(3)) }
    private var ready: Bool { (picked != nil || !address.trimmed.isEmpty) && !login.trimmed.isEmpty && !password.isEmpty && !busy }

    var body: some View {
        TVDialog(first: compare != nil ? "memes" : picked.map { "pc-\($0.id)" } ?? "adresse", target: compare?.fingerprint ?? "", cancel: { if compare != nil { compare = nil } else { close() } }) { focus in
            if let c = compare {
                TVDialogCompare(name: c.host, print: c.fingerprint ?? "", focus: focus) { compare = nil; send(c) } different: { app.wrongFriend() }
            } else {
                TVDialogTitle(lend("withAFriendAccount"))
                TVDialogWords(lend("onTheSameNetworkAs", ["h": Available.everything ? "Camille" : String(localized: "votre ami")]))
                if !near.isEmpty {
                    VStack(alignment: .leading, spacing: 9 * u) {
                        ForEach(near) { n in TVItem(title: n.name, id: "pc-\(n.id)", focus: focus, icon: picked?.id == n.id ? .ok : .ecran, look: .choice(on: picked?.id == n.id)) { gate.run { (picked, address, error) = (picked?.id == n.id ? nil : n, "", nil) } } }
                    }
                    .padding(.top, 24 * u).frame(maxWidth: .infinity, alignment: .leading).focusSection()
                    .accessibilityElement(children: .contain).accessibilityLabel(Text(verbatim: start("add.onThisNetwork")))
                }
                if picked == nil { TVDialogField(label: lend("addressOfTheComputer"), text: $address, id: "adresse", focus: focus, prompt: "192.168.1.24:9443", mono: true).padding(.top, 27 * u) }
                HStack(alignment: .top, spacing: 21 * u) {
                    TVDialogField(label: lend("username"), text: $login, id: "identifiant", focus: focus, width: 338)
                    TVDialogField(label: lend("password"), text: $password, id: "mdp", focus: focus, width: 439, secret: true, bad: error != nil, submit: add)
                }
                .padding(.top, 24 * u).focusSection()
                TVDialogError(text: error)
                TVDialogActions(actions: [.init(id: "ajoute", title: lend("add"), kind: .primary, enabled: ready, run: add), .init(id: "annuler", title: lend("cancel"), kind: .bare, run: close)], focus: focus).padding(.top, 27 * u)
            }
        }
        .onChange(of: near.map(\.id), initial: true) { _, ids in
            gate.show(ids)
            if let p = picked, !ids.contains(p.id) { picked = nil }
        }
        .onChange(of: address + login + password) { _, _ in if !Available.everything { error = nil } }
        .onAppear {
            #if DEBUG
            if Available.everything { (address, login, password) = ("192.168.1.24:8080", "sam", "meridien") }
            #endif
        }
        // Partie pendant une question : sa réponse n'ajoute rien.
        .onDisappear { asked.leave() }
    }

    private func close() { asked.leave(); app.closeFriendSheet() }

    private func add() {
        guard ready else { return }
        let nothing = start("address.nothingAnswersAtThisAddress")
        guard let (host, port) = picked.map({ ($0.candidate.address, Int($0.candidate.port)) }) ?? CoreAddress.parse(address.trimmed, defaultPort: Int(Host.adminPort)) else { return error = nothing }
        let invite = LendInvite(host: host, port: UInt16(clamping: port), fingerprint: nil, login: login.trimmed), announced = picked?.candidate.expected
        (busy, error) = (true, nil)
        let asked = asked, mine = asked.ask()
        Task {
            let proof = await app.borrowed.proof(of: invite)
            guard asked.current(mine) else { return }
            busy = false
            switch proof {
            // Déjà connu : son empreinte aussi.
            case .sure: send(app.borrowed.existing(for: invite)?.invite.fingerprint.map { invite.with(fingerprint: $0) } ?? invite)
            case let .compare(seen):
                if let announced, !Fingerprint.same(announced, seen) { return app.wrongFriend() }
                compare = invite.with(fingerprint: seen)
            case .changed: app.wrongFriend()
            case .silent: error = nothing
            }
        }
    }

    private func send(_ invite: LendInvite) {
        (busy, error) = (true, nil)
        let password = password, asked = asked, mine = asked.ask(), known = app.borrowed.existing(for: invite) != nil
        Task {
            let done: Result<BorrowedComputer, Error>
            do { done = .success(try await app.borrowed.add(invite: invite, password: password, remember: true)) } catch { done = .failure(error) }
            guard asked.current(mine) else {
                if case let .success(c) = done, !known { app.borrowed.remove(c) }
                return
            }
            busy = false
            switch done {
            case let .success(c): app.closeFriendSheet(); app.journey.borrowed(c)
            case .failure(LendError.certificateChanged): error = BorrowTrust.changed(app.borrowed.existing(for: invite)?.hostName ?? invite.host)
            case let .failure(e): error = BorrowFlow.text(e)
            }
        }
    }
}

/// « Ajouter PC du bureau » : le mot de passe donné avec le code d'une invitation.
private struct InvitationSheet: View {
    let app: AppModel
    @ObservedObject var invite: InviteAddModel
    @Environment(\.knUnit) private var u

    private var print: String? { if case let .compare(p)? = invite.proof { p } else { nil } }

    var body: some View {
        TVDialog(first: print != nil ? "memes" : "mdp", target: print ?? "", cancel: app.closeFriendSheet) { focus in
            if let print {
                TVDialogCompare(name: invite.computer, print: print, focus: focus, same: invite.same, different: invite.different)
            } else {
                TVDialogTitle(lend("add2", ["n": invite.computer]))
                TVDialogWords(lend("thisInvitationAddsTheComputer"))
                TVDialogField(label: lend("password"), text: $invite.password, id: "mdp", focus: focus, prompt: InviteText.placeholder, secret: true, bad: invite.failure != nil) { invite.add(to: app.store) }.padding(.top, 27 * u)
                TVDialogError(text: invite.failure)
                TVDialogActions(actions: [invite.proof == .silent ? .init(id: "ajoute", title: Ecran.session("connectionLost.tryAgain"), kind: .primary) { invite.look(in: app.store) }
                                            : .init(id: "ajoute", title: lend("addTheComputer"), kind: .primary, enabled: invite.canAdd || Available.everything) { invite.add(to: app.store) },
                                          .init(id: "annuler", title: lend("cancel"), kind: .bare, run: app.closeFriendSheet)], focus: focus).padding(.top, 27 * u)
            }
        }
        .onChange(of: invite.password) { _, _ in if invite.proof == .sure { invite.passwordChanged() } }
        .onChange(of: invite.proof == .changed) { _, wrong in if wrong { app.wrongFriend() } }
    }
}

/// « Emprunter à {hôte} » : son identifiant et son mot de passe, vérifiés avant d'ouvrir une session.
private struct PasswordSheet: View {
    let app: AppModel
    let computer: BorrowedComputer
    @State private var login = ""
    @State private var password = ""
    @State private var remember = true
    @State private var error: String?
    @State private var busy = false
    @State private var proof: BorrowProof?
    @State private var asked = AskTurn()
    @Environment(\.knUnit) private var u

    private var print: String? { if case let .compare(p)? = proof { p } else { nil } }

    var body: some View {
        let h = computer.hostName
        TVDialog(first: print != nil ? "differents" : computer.login.isEmpty ? "identifiant" : "mdp", target: print ?? "", cancel: close) { focus in
            if let print {
                TVDialogCompare(name: computer.title, print: print, who: h.isEmpty ? nil : h, focus: focus) { app.borrowed.compared(computer, print); proof = .sure } different: { app.wrongFriend() }
            } else {
                TVDialogTitle(lend("borrowFrom", ["h": h]))
                TVDialogWords(lend("withTheAccountGaveYou", ["h": h]))
                TVDialogField(label: lend("username"), text: $login, id: "identifiant", focus: focus, bad: error != nil).padding(.top, 27 * u)
                TVDialogField(label: lend("password"), text: $password, id: "mdp", focus: focus, secret: true, bad: error != nil, submit: borrow).padding(.top, 24 * u)
                TVDialogCheck(title: lend("rememberThePassword"), on: $remember, id: "retenir", focus: focus).padding(.top, 21 * u)
                TVDialogError(text: error)
                TVDialogActions(actions: [.init(id: "emprunter", title: lend("borrow"), kind: .primary, enabled: !busy && (proof != .sure || !password.isEmpty && !login.trimmed.isEmpty), run: borrow),
                                          .init(id: "annuler", title: lend("cancel"), kind: .bare, run: close)], focus: focus).padding(.top, 27 * u)
            }
        }
        .onAppear {
            (login, remember) = (computer.login, computer.rememberPassword)
            proof = computer.invite.fingerprint == nil && !Available.everything ? nil : .sure
            if proof == nil { prove() }
            #if DEBUG
            if Available.everything { password = "meridien" }
            #endif
        }
        .onChange(of: login + password) { _, _ in if proof == .sure { error = nil } }
        .onDisappear { asked.leave() }
    }

    private func close() { asked.leave(); app.closeFriendSheet() }

    /// L'empreinte d'abord : comparée ou connue, et le mot de passe peut partir.
    private func prove() {
        (busy, error) = (true, nil)
        let asked = asked, mine = asked.ask()
        Task {
            let p = await app.borrowed.proof(of: computer.invite)
            guard asked.current(mine) else { return }
            busy = false
            switch p {
            case .changed: app.wrongFriend()
            case .silent: error = start("address.nothingAnswersAtThisAddress")
            default: proof = p
            }
        }
    }

    private func borrow() {
        guard !busy else { return }
        guard proof == .sure else { return prove() }
        guard !password.isEmpty, !login.trimmed.isEmpty else { return }
        busy = true
        let asked = asked, mine = asked.ask()
        Task {
            let why = await app.borrowed.check(password, login: login.trimmed, remember: remember, for: computer)
            // Fermée pendant la vérification : ni session, ni erreur sur la suivante.
            guard asked.current(mine) else { return }
            busy = false
            if let why { error = why; return }
            app.closeFriendSheet()
            if let now = app.borrowed.computer(computer.id) { app.borrow(now) }
        }
    }
}

private struct TVDialogCheck: View {
    let title: String
    @Binding var on: Bool
    let id: String
    let focus: FocusState<String?>.Binding
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        TVPress(id: id, focus: focus) { on.toggle() } label: { here in
            HStack(spacing: 22.5 * u) {
                let r = RoundedRectangle(cornerRadius: 7.5 * u, style: .circular)
                r.fill(on ? kn.fill : .clear).overlay { r.strokeBorder(on ? .clear : kn.muted, lineWidth: 2) }
                    .overlay { if on { KNIcon(.ok, side: 24 * u, color: kn.onFill) } }
                    .frame(width: 33 * u, height: 33 * u)
                KNText(title, .body(28.5), maxLines: 1)
            }
            .padding(.leading, 6 * u).padding(.trailing, 18 * u).frame(height: 66 * u)
            .knFocusRing(here, radius: 12 * u)
        }
        .frame(maxWidth: .infinity, alignment: .leading).focusSection()
        .accessibilityLabel(Text(verbatim: title)).accessibilityValue(Text(verbatim: rg(on ? "yes" : "no"))).accessibilityAddTraits(.isToggle)
    }
}
