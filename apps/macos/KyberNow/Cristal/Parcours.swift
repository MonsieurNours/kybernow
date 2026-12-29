// Les écrans des premiers pas (maquettes : scènes « ajouter », « compte »,
// « bienvenue ») : le bloc à gauche, qui raconte l'avancement ; une colonne à
// droite, un titre, une phrase, un geste. Éteint et sans image tant que
// l'ordinateur est inconnu, le bloc prend sa dernière image dès qu'il est ajouté.

import KyberKit
import SwiftUI

/// Un texte des premiers pas (`link.start`).
private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.link("start.\(key)", values) }

// MARK: - Ce que montre le bloc

extension JourneyModel.Page {
    var kind: HomeLayout.Kind { [.list, .join].contains(self) ? .small : .journey }
    /// La part éclairée de la coupe.
    var beam: Double {
        switch self {
        case .compare, .check: 0.35
        case .signingIn: 0.4
        case .joinWaiting, .waitingAccess: 0.5
        case .credentials: 0.7
        case .accessGranted: 1
        default: 0
        }
    }
    var back: Bool {
        switch self {
        case .joinWaiting, .joinDeclined, .joinSilent, .signingIn, .connected, .waitingAccess, .accessGranted, .accessRefused: false
        default: true
        }
    }
}

// MARK: - Les pages

struct JourneyView: View {
    @ObservedObject var model: JourneyModel
    let page: JourneyModel.Page
    let app: AppModel
    @ObservedObject var found: FoundComputers
    @ObservedObject var accounts: AccountStore
    let layout: HomeLayout
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        KNPage(id: page, back: !model.forward) { p in JourneyColumn(layout: layout) { content(p) } }
        if page.back { BackButton { model.back() } }
    }

    @ViewBuilder private func content(_ p: JourneyModel.Page) -> some View {
        switch p {
        case .list: ComputerList(model: model, app: app, found: found, playstation: app.playstation)
        case .compare:
            JourneyHead(t("compareCode.compareThisCode"), t("compareCode.aRequestIsShowingOn", ["n": model.name]))
            JourneyCode(label: t("compareCode.thisDevicesCode"), code: model.code).padding(.top, 24 * u)
            JourneyWait(t("compareCode.waitingForYouToAccept", ["n": model.name]), t("compareCode.youOnlyDoThisOnce")).padding(.top, 24 * u)
            JourneyActions {
                KNButton(t("common.cancel"), size: .large) { model.list() }.keyboardShortcut(.cancelAction)
                KNButton(t("compareCode.imNotAtTheComputer"), kind: .bare) { model.notThere() }
            }
        case .declined:
            JourneyHead(t("compareCode.theRequestWasDeclinedOn", ["n": model.name]), t("compareCode.ifThatWasAMistake"))
            JourneyActions {
                KNButton(t("compareCode.askForANewCode"), kind: .primary, size: .large) { model.ask() }.keyboardShortcut(.defaultAction)
                KNButton(t("wrongComputer.backToTheList"), size: .large) { model.list() }
            }
        case .expired:
            JourneyHead(t("compareCode.theRequestHasExpired"), t("compareCode.nobodyAcceptedItInTime", ["n": model.name]))
            JourneyActions {
                KNButton(t("compareCode.askForANewCode"), kind: .primary, size: .large) { model.ask() }.keyboardShortcut(.defaultAction)
                KNButton(t("wrongComputer.backToTheList"), size: .large) { model.list() }
            }
        case .link:
            JourneyHead(t("scan.pasteTheLink"), t("scan.onTheComputerOpenAdmin"))
            JourneyField(t("scan.adminLink"), text: $model.link, prompt: "kybernow://", error: model.error, mono: true, starts: true) { model.open(link: model.link) }
                .frame(maxWidth: 520 * u).padding(.top, 24 * u)
            JourneyActions {
                KNButton(t("common.continue"), kind: .primary, size: .large) { model.open(link: model.link) }.disabled(model.link.isEmpty || model.busy).keyboardShortcut(.defaultAction)
                KNButton(t("scan.paste"), size: .large) { model.link = NSPasteboard.general.string(forType: .string)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? "" }
            }
        case .address:
            JourneyHead(t("address.enterTheComputersAddress"), t("address.itsShownInAdminOn"))
            VStack(alignment: .leading, spacing: 0) {
                JourneyField(t("address.address"), text: $model.address, prompt: "192.168.1.24", error: model.error, mono: true, starts: true) { model.openAddress() }.frame(maxWidth: 520 * u)
                if model.busy { JourneyWait(t("address.lookingForTheComputer")) }
            }
            .padding(.top, 24 * u)
            JourneyActions {
                KNButton(t("address.continue"), kind: .primary, size: .large) { model.openAddress() }.disabled(model.address.isEmpty || model.busy).keyboardShortcut(.defaultAction)
            }
        case .check: CheckComputer(model: model)
        case .wrong:
            JourneyHead(t("wrongComputer.dontGoAnyFurther"), t("wrongComputer.thisIsntTheComputerYou"))
            JourneyActions { KNButton(t("wrongComputer.backToTheList"), kind: .primary, size: .large) { model.list() }.keyboardShortcut(.defaultAction) }
        case .credentials:
            JourneyHead(t("credentials.yourAccessTo", ["n": model.name]), t("credentials.theUsernameAndPasswordChosen"))
            HStack(alignment: .top, spacing: 18 * u) {
                JourneyField(t("credentials.username"), text: $model.username, starts: true) { model.signInToComputer() }
                JourneyField(t("credentials.password"), text: $model.password, help: t("credentials.thisDeviceKeepsItIn"), error: model.error, secret: true) { model.signInToComputer() }
            }
            .padding(.top, 24 * u)
            JourneyActions {
                KNButton(t("credentials.addTheComputer"), kind: .primary, size: .large) { model.signInToComputer() }
                    .disabled(model.username.isEmpty || model.password.isEmpty || model.busy).keyboardShortcut(.defaultAction)
            }
        case .added:
            JourneyHead(t("added.hasBeenAdded", ["n": model.name]), t("added.hereIsItsLatestPicture"))
            JourneyActions {
                KNButton(t("common.connect"), kind: .primary, size: .large) { model.connectAdded() }.disabled(app.sessions.isFull).keyboardShortcut(.defaultAction)
                KNButton(t("common.backToHome"), size: .large) { model.close() }
            }
            if accounts.accounts.isEmpty {
                Separated(text: nil) { OptionRow(icon: .accounts, title: accounts.signInTitle, text: t("accountHint.findItAwayFromHomeAnd")) { model.signIn() } }
            }
        case .join: if let share = model.share { JoinPage(model: model, share: share) }
        case .joinWaiting:
            JourneyHead(t("joinWaiting.yourRequestHasBeenSent"), t("joinWaiting.thePersonSharingHasTo", ["p": model.share?.trimmedName ?? ""]))
            TimelineView(.periodic(from: .now, by: 1)) { now in
                let left = max(0, Int((model.joinEnds?.timeIntervalSince(now.date) ?? 0).rounded(.up)))
                JourneyWait(t("deviceAccess.waitingForTheirApproval"), t("joinWaiting.withNoAnswerTheRequest", ["s": "\(left / 60):" + String(format: "%02d", left % 60)]))
            }
            .padding(.top, 24 * u)
            JourneyActions { KNButton(t("common.cancel"), size: .large) { model.back() }.keyboardShortcut(.cancelAction) }
        case .joinDeclined: again(t("joinRefused.yourRequestWasDeclined"), t("joinRefused.checkWithThePersonSharing"))
        case .joinSilent: again(t("joinNoAnswer.nobodyAnswered"), t("joinNoAnswer.thePersonSharingDidntSee"))
        case .invitation: if let invite = model.invite { InvitationPage(invite: invite, app: app) }
        case .friend: FriendPage(app: app, invite: model.lent) { model.borrowed($0) }
        case .signingIn:
            JourneyHead(t("account.signingIn"), t("account.finishOnTheAccountPage"))
            JourneyWait(t("account.kybernowAccount", ["r": model.signingInTo])).padding(.top, 24 * u)
            JourneyActions {
                KNButton(t("common.cancel"), size: .large) { model.cancelSignIn() }.keyboardShortcut(.cancelAction)
                KNButton(t("tvAccount.anotherRelay"), kind: .bare) { model.anotherRelay() }
            }
        case .connected: ConnectedPage(model: model, app: app, accounts: accounts)
        case .relay: RelayPage(model: model, relay: model.relay)
        case .askAccess:
            JourneyHead(t("deviceAccess.thisRelayChoosesItsDevices"), t("deviceAccess.thePersonWhoManagesHas", ["r": model.relayName]))
            JourneyActions {
                KNButton(t("relay.requestAccess"), kind: .primary, size: .large) { model.requestAccess() }.keyboardShortcut(.defaultAction)
                KNButton(t("common.cancel"), size: .large) { model.back() }.keyboardShortcut(.cancelAction)
            }
        case .waitingAccess: WaitingAccess(model: model, relay: model.relay)
        case .accessGranted:
            JourneyHead(t("deviceAccess.accessGranted"), t("deviceAccess.youCanNowConnectYour", ["r": model.relayName]))
            JourneyActions { KNButton(t("account.connectAnAccount"), kind: .primary, size: .large) { model.signInApproved() }.keyboardShortcut(.defaultAction) }
        case .accessRefused:
            JourneyHead(t("deviceAccess.accessWasRefused"), t("deviceAccess.thePersonWhoManagesDidnt", ["r": model.relayName]))
            JourneyCode(label: t("deviceAccess.thisDevicesCode"), code: Self.device(model.relay.access?.code), size: 36).padding(.top, 24 * u)
            JourneyActions {
                KNButton(t("relay.requestAccess"), kind: .primary, size: .large) { model.requestAccess() }.keyboardShortcut(.defaultAction)
                KNButton(t("tvAccount.anotherRelay"), size: .large) { model.back() }
            }
        }
    }

    @ViewBuilder private func again(_ title: String, _ text: String) -> some View {
        JourneyHead(title, text)
        JourneyActions {
            KNButton(t("join.askAgain"), kind: .primary, size: .large) { model.sendJoin() }.keyboardShortcut(.defaultAction)
            KNButton(t("common.backToHome"), size: .large) { model.close() }
        }
    }

    /// « 7KD2-M9QX » se lit en deux groupes.
    static func device(_ code: String?) -> String { (code ?? Accounts.deviceCode ?? "").replacingOccurrences(of: "-", with: " ") }
}

// MARK: - Ajouter

private struct ComputerList: View {
    @ObservedObject var model: JourneyModel
    let app: AppModel
    @ObservedObject var found: FoundComputers
    @ObservedObject var playstation: PlayStationStore
    /// Rien trouvé après quelques secondes : ce qu'il faut sur l'ordinateur.
    @State private var late = false
    @Environment(\.listGate) private var gate
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        let news = found.newcomers(app.store), known = found.known(app.store), consoles = playstation.newcomers
        let rows = news.count + consoles.count + known.count
        if rows < 3 {
            // Les deux premiers trouvés, comme l'aide tardive, montent le titre :
            // les choix du bas ne bougent pas.
            VStack(alignment: .leading, spacing: 24 * u) { head; JourneyWait(t("add.searchingThisNetwork")) }.hidden()
                .frame(maxWidth: .infinity, alignment: .leading)
                .overlay(alignment: .bottomLeading) { VStack(alignment: .leading, spacing: 24 * u) { head; list(news, consoles, known) }.fixedSize(horizontal: false, vertical: true) }
        } else {
            head
            list(news, consoles, known).padding(.top, 24 * u)
        }
        VStack(alignment: .leading, spacing: 0) {
            KNText(t("add.notInTheList"), .body(16, weight: 600, leading: 1.06), color: kn.textSecond).padding(.top, 22 * u).padding(.bottom, 8 * u).accessibilityAddTraits(.isHeader)
            VStack(spacing: 8 * u) {
                HStack(spacing: 8 * u) {
                    OptionRow(icon: .biais, paired: true, title: t("add.pasteALink"), text: t("add.theOneInAdminOn")) { gate.run { model.pasteLink() } }
                    OptionRow(icon: .network, paired: true, title: t("add.enterAnAddress"), text: t("add.throughAVpnOrAnother")) { gate.run { model.enterAddress() } }
                }
                .fixedSize(horizontal: false, vertical: true)
                HStack(spacing: 8 * u) {
                    OptionRow(icon: .accounts, paired: true, title: t("add.connectAnAccount"), text: t("add.yourComputersArriveByThemselves")) { gate.run { model.signIn() } }
                    OptionRow(icon: .code, paired: true, title: t("add.joinWithACode"), text: t("add.someoneIsSharingOrLending")) { gate.run { model.join() } }
                }
                .fixedSize(horizontal: false, vertical: true)
            }
        }
        HStack(spacing: 26 * u) {
            JourneyLink(t("add.addAPlaystationConsole")) { gate.run { model.close(); app.addConsole() } }
            JourneyLink(LendText.withFriendAccount) { gate.run { model.borrow(nil) } }
        }
        .padding(.top, 18 * u)
        .task { try? await Task.sleep(for: .seconds(6)); late = true }
    }

    private var head: some View { VStack(alignment: .leading, spacing: 0) { JourneyHead(t("add.addAComputer")) } }

    @ViewBuilder private func list(_ news: [FoundComputers.Item], _ consoles: [PlayStation.Found], _ known: [Host]) -> some View {
        if news.isEmpty, known.isEmpty, consoles.isEmpty {
            JourneyWait(t("add.searchingThisNetwork"), late ? t("add.kybernowStationHasToBe") : nil)
        } else {
            VStack(spacing: 8 * u) {
                ForEach(news) { n in FoundRow(name: n.name, detail: t("add.onThisNetwork")) { gate.run { model.choose(n.candidate) } } }
                ForEach(consoles, id: \.hostID) { c in
                    FoundRow(name: c.name, detail: t("add.onThisNetwork"), stele: true) { gate.run { model.close(); playstation.pairing = PairTarget(found: c) } }
                }
                ForEach(known, id: \.id) { h in KnownRow(host: h, picture: app.store.imagery.thumbnail(h.id)) }
            }
            .accessibilityElement(children: .contain).accessibilityLabel(Text(verbatim: t("add.onThisNetwork")))
        }
    }
}

/// Un ordinateur trouvé, à ajouter.
struct FoundRow: View {
    let name: String
    let detail: String
    var stele = false
    let action: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        KNPressable(action: action, radius: 12 * u) { s in
            HStack(spacing: 16 * u) {
                if stele { CrystalBlockImage(shape: .stele, tint: .rubis, alive: true, side: 46 * u).padding(.horizontal, -3 * u) } else { KNMiniBlock(side: 46 * u, alive: false).padding(.horizontal, -3 * u) }
                VStack(alignment: .leading, spacing: 2 * u) {
                    KNText(name, .custom(16.5, weight: 620, leading: 1.25), maxLines: 1)
                    HStack(spacing: 8 * u) { KNDot(state: .waiting, text: 14.5 * u); KNText(detail, .body(14.5, leading: 1.3), color: kn.muted, maxLines: 1) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                KNText(t("add.add"), .custom(15, weight: 600), color: kn.onFill, maxLines: 1)
                    .padding(.horizontal, 18 * u).padding(.vertical, 12 * u)
                    .background { KNCutShape(radius: 6 * u, chamfer: 10 * u).fill(s.hover ? kn.fillHover : kn.fill) }
            }
            .padding(EdgeInsets(top: 8 * u, leading: 16 * u, bottom: 8 * u, trailing: 18 * u))
            .frame(maxWidth: .infinity, minHeight: 78 * u)
            .background { let r = RoundedRectangle(cornerRadius: 12 * u, style: .circular); r.fill(s.hover ? kn.relief : kn.surface.opacity(0.62)).overlay { r.strokeBorder(kn.accent.opacity(0.7), lineWidth: 1.5) } }
        }
        .accessibilityLabel(Text(verbatim: "\(name), \(t("add.add"))"))
    }
}

/// Déjà là : on le voit, sans rien à faire.
private struct KnownRow: View {
    let host: Host
    let picture: CGImage?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        HStack(spacing: 16 * u) {
            if let picture { Thumbnail(picture: picture, tint: host.crystal, alive: true, width: 64, height: 38, radius: 6, block: 22, overhang: 6) } else { KNMiniBlock(side: 46 * u) }
            VStack(alignment: .leading, spacing: 2 * u) {
                KNText(host.name, .custom(16.5, weight: 620, leading: 1.25), maxLines: 1)
                HStack(spacing: 8 * u) { KNDot(state: .on, text: 14.5 * u); KNText(host.os ?? t("add.onThisNetwork"), .body(14.5, leading: 1.3), color: kn.muted, maxLines: 1) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            KNText(t("add.alreadyAdded"), .custom(15, weight: 600), color: kn.muted, maxLines: 1)
        }
        .padding(EdgeInsets(top: 8 * u, leading: 16 * u, bottom: 8 * u, trailing: 18 * u))
        .frame(maxWidth: .infinity, minHeight: 68 * u)
        .background { let r = RoundedRectangle(cornerRadius: 12 * u, style: .circular); r.fill(kn.surface.opacity(0.62)).overlay { r.strokeBorder(kn.line, lineWidth: 1) } }
        .accessibilityElement(children: .combine)
    }
}

/// Quatre groupes à comparer, et où les lire dans Admin.
private struct CheckComputer: View {
    @ObservedObject var model: JourneyModel
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        JourneyHead(t("checkComputer.isThisReally", ["n": model.name]), t("checkComputer.lookAtAdminOnThe"))
        HStack(alignment: .top, spacing: 28 * u) {
            VStack(alignment: .leading, spacing: 10 * u) {
                KNText(t("checkComputer.onThisDevice"), .body(15), color: kn.muted)
                FingerprintGroups(fingerprint: model.seen)
                // À côté de la vignette, plus haute : rien ne descend.
                KNText(t("checkComputer.compareWithWhatAdminShows"), .body(15), color: kn.muted).padding(.bottom, -14 * u)
            }
            VStack(alignment: .leading, spacing: 10 * u) {
                KNText(t("checkComputer.inAdmin"), .body(15), color: kn.muted)
                VStack(alignment: .leading, spacing: 10 * u) {
                    kn.line.frame(height: 1).padding(.horizontal, -10 * u).padding(.top, 15 * u)
                    HStack(spacing: 7 * u) { ForEach(0..<3, id: \.self) { i in RoundedRectangle(cornerRadius: 2.5 * u).fill(i == 1 ? kn.accent : kn.lineStrong).frame(width: 34 * u, height: 5 * u) } }
                    // Jamais l'empreinte reçue : les deux côtés seraient toujours identiques.
                    FingerprintGroups(fingerprint: nil, size: 13, mini: true)
                }
                .padding(.horizontal, 10 * u).padding(.bottom, 10 * u)
                .frame(width: 226 * u, alignment: .leading)
                .background { let r = RoundedRectangle(cornerRadius: 8 * u, style: .circular); r.fill(kn.band).overlay { r.strokeBorder(kn.line, lineWidth: 1) } }
            }
            .accessibilityHidden(true)
        }
        .padding(.top, 24 * u)
        JourneyActions {
            KNButton(t("checkComputer.theyMatch"), kind: .primary, size: .large) { model.same() }.disabled(model.seen == nil)
            KNButton(t("checkComputer.theyreDifferent"), size: .large) { model.different() }
        }
        KNText(t("checkComputer.adminCallsThemTheFingerprint"), .body(15), color: kn.muted).padding(.top, 18 * u)
    }
}

// MARK: - Rejoindre

private struct JoinPage: View {
    let model: JourneyModel
    @ObservedObject var share: ShareJoinModel
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var said: String? {
        switch share.failure {
        case .noShare?: t("join.noShareWithThisCode")
        case .full?: t("join.thisShareIsFullFour")
        default: if case let .failed(text) = share.state { text } else { nil }
        }
    }

    var body: some View {
        JourneyHead(t("join.joinWithACode"), t("join.theCodeOfAShare"))
        VStack(alignment: .leading, spacing: 20 * u) {
            VStack(alignment: .leading, spacing: 0) {
                KNText(t("join.sixDigitCode"), .custom(14.5, weight: 600)).padding(.bottom, 8 * u).accessibilityHidden(true)
                CodeEntry(code: $share.code, wrong: said != nil) { model.sendJoin() }.disabled(share.busy)
                HStack(spacing: 8 * u) {
                    if share.looking { KNDot(state: .waiting, text: 15 * u); KNText(t("join.lookingForTheShare"), .body(15)) } else if let said { KNText(said, .custom(15, weight: 550), color: kn.bad) }
                }
                .frame(minHeight: 24 * u, alignment: .top).padding(.top, 12 * u)
                .accessibilityElement(children: .combine)
            }
            VStack(alignment: .leading, spacing: 16 * u) {
                JourneyField(t("join.yourName"), text: $share.name, help: t("join.thePersonSharingWillSee")) { model.sendJoin() }.frame(maxWidth: 380 * u).disabled(share.busy)
                VStack(alignment: .leading, spacing: 8 * u) {
                    KNText(t("join.pictureQuality"), .custom(14.5, weight: 600)).accessibilityHidden(true)
                    KNChoice(label: t("join.pictureQuality"), options: ShareQuality.allCases.enumerated().map { .init(id: $1, title: Ecran.known("link", "start.join.qualities.\($0)") ?? $1.label) }, selection: share.quality) { share.quality = $0 }
                        .fixedSize().disabled(share.busy)
                }
            }
        }
        .padding(.top, 24 * u)
        JourneyActions {
            KNButton(t("join.join"), kind: .primary, size: .large) { model.sendJoin() }.disabled(!share.canJoin).keyboardShortcut(.defaultAction)
            if share.looking { KNButton(t("common.cancel"), size: .large) { share.cancel() } }
        }
        .onChange(of: share.code) { _, _ in share.codeChanged() }
    }
}

/// Six cases, et un champ invisible par-dessus.
private struct CodeEntry: View {
    @Binding var code: String
    let wrong: Bool
    let submit: () -> Void
    @FocusState private var focused: Bool
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.knFrozen) private var frozen
    var body: some View {
        let digits = Array(code.filter(\.isNumber)), size: CGFloat = 32
        HStack(spacing: 5 * u) {
            ForEach(0..<6, id: \.self) { i in
                if i == 3 { Color.clear.frame(width: 0.3 * size * u, height: 1) }
                KNText(digits.indices.contains(i) ? String(digits[i]) : " ", .custom(size, weight: 500, leading: 1, mono: true), maxLines: 1)
                    .frame(width: 1.42 * size * u, height: 1.86 * size * u)
                    .background {
                        let r = RoundedRectangle(cornerRadius: 6 * u, style: .circular), here = i == digits.count
                        r.fill(kn.band).overlay { r.strokeBorder(wrong ? kn.bad : here ? kn.accent : kn.lineStrong, lineWidth: wrong ? 1.5 : here ? 2 : 1) }
                    }
            }
        }
        .accessibilityHidden(true)
        .overlay {
            TextField("", text: $code).textFieldStyle(.plain).font(.system(size: 24)).foregroundStyle(.clear).tint(.clear).focusEffectDisabled()
                .focused($focused).onSubmit(submit).opacity(0.02)
                .frame(maxWidth: .infinity, maxHeight: .infinity).contentShape(Rectangle())
                .accessibilityLabel(Text(verbatim: t("join.sixDigitCode")))
        }
        .fixedSize()
        .onTapGesture { focused = true }
        .onAppear { if frozen == nil { focused = true } }
    }
}

/// Le mot de passe d'une invitation (jamais dessinée : la forme de « Votre accès »).
private struct InvitationPage: View {
    @ObservedObject var invite: InviteAddModel
    let app: AppModel
    @Environment(\.knUnit) private var u
    var body: some View {
        JourneyHead(invite.title, InviteText.help)
        VStack(alignment: .leading, spacing: 0) {
            JourneyField(InviteText.password, text: $invite.password, prompt: InviteText.placeholder, error: invite.failure, mono: true, secret: true, starts: true) { invite.add(to: app.store) }.frame(maxWidth: 420 * u)
            if invite.adding { JourneyWait(InviteText.adding(invite.computer)) }
        }
        .padding(.top, 24 * u)
        .onChange(of: invite.password) { _, _ in invite.passwordChanged() }
        JourneyActions { KNButton(InviteText.add, kind: .primary, size: .large) { invite.add(to: app.store) }.disabled(!invite.canAdd).keyboardShortcut(.defaultAction) }
    }
}

/// L'ordinateur qu'un ami prête, avec son compte d'ami (jamais dessiné : la forme de « Votre accès »).
private struct FriendPage: View {
    let app: AppModel
    let invite: LendInvite?
    let added: (BorrowedComputer) -> Void
    @State private var login = ""
    @State private var password = ""
    @State private var remember = true
    @State private var picked: String?
    @State private var working = false
    @State private var error: String?
    @StateObject private var near = FoundComputers()
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var target: LendInvite? {
        if let invite { return invite.with(login: login.trimmed) }
        guard let c = near.all.first(where: { $0.id == picked })?.candidate else { return nil }
        return LendInvite(host: c.address, port: c.port, fingerprint: c.expected, login: login.trimmed)
    }

    var body: some View {
        JourneyHead(invite == nil ? LendText.withFriendAccount : LendText.invitationTitle(invite?.name ?? invite.flatMap(app.borrowed.existing)?.hostName), invite?.host)
        VStack(alignment: .leading, spacing: 18 * u) {
            if invite == nil {
                if near.all.isEmpty { JourneyWait(t("add.searchingThisNetwork")) } else {
                    KNChoice(label: t("add.onThisNetwork"), options: near.all.map { .init(id: $0.id, title: $0.name) }, selection: picked) { picked = $0 }.fixedSize()
                }
            }
            HStack(alignment: .top, spacing: 18 * u) {
                JourneyField(LendText.username, text: $login, starts: invite == nil)
                JourneyField(LendText.password, text: $password, error: error, secret: true) { add() }
            }
            KNSwitchRow(title: LendText.rememberPassword, on: $remember)
        }
        .padding(.top, 24 * u)
        .onAppear { if let invite { login = invite.login } }
        .task(id: app.discovery.found.map(\.id)) { await near.resolve(app.discovery.found) }
        JourneyActions { KNButton(LendText.add, kind: .primary, size: .large, action: add).disabled(target == nil || login.trimmed.isEmpty || password.isEmpty || working).keyboardShortcut(.defaultAction) }
    }

    private func add() {
        guard !working, let target, !password.isEmpty else { return }
        (working, error) = (true, nil)
        let (password, remember) = (password, remember)
        Task {
            defer { working = false }
            do { added(try await app.borrowed.add(invite: target, password: password, remember: remember)) } catch { self.error = BorrowFlow.text(error) }
        }
    }
}

// MARK: - Compte

private struct ConnectedPage: View {
    let model: JourneyModel
    let app: AppModel
    @ObservedObject var accounts: AccountStore
    @Environment(\.knUnit) private var u
    var body: some View {
        let mine = app.store.ordered.filter { $0.account != nil || AppModel.demo }
        JourneyHead(t("tvAccount.sAccountIsConnected", ["personne": accounts.accounts.last?.displayName ?? ""]), t("tvAccount.yourComputersAreArrivingOnThis"))
        if !mine.isEmpty {
            HStack(alignment: .top, spacing: 26 * u) {
                ForEach(mine.prefix(3)) { h in
                    let on = app.store.status[h.id]?.online != false
                    VStack(alignment: .leading, spacing: 14 * u) {
                        if let p = app.store.imagery.cgImage(h.id) { Thumbnail(picture: p, tint: h.crystal, alive: on, width: 150, height: 84) } else { KNMiniBlock(side: 84 * u, alive: on).frame(width: 150 * u, height: 84 * u) }
                        KNText(h.name, .custom(15.5, weight: 600), maxLines: 2)
                    }
                    .frame(width: 150 * u, alignment: .leading)
                    .accessibilityElement(children: .combine)
                }
            }
            .padding(.top, 24 * u)
        }
        JourneyActions { KNButton(t("tvAccount.seeMyComputers"), kind: .primary, size: .large) { model.close() }.keyboardShortcut(.defaultAction) }
    }
}

private struct RelayPage: View {
    @ObservedObject var model: JourneyModel
    @ObservedObject var relay: AccountRelayModel
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private enum Said { case none, checking, ok, noAccounts, approval, silent(String) }
    private var said: Said {
        switch relay.check {
        case .idle: .none
        case .checking: .checking
        case let .reached(p): p.accounts ? .ok : p.approval ? .approval : .noAccounts
        case let .refused(text): .silent(text)
        }
    }

    var body: some View {
        JourneyHead(t("relay.anotherRelay"), t("relay.forAnAccountOpenedAt", ["relais": Accounts.defaultRelay]))
        VStack(alignment: .leading, spacing: 0) {
            JourneyField(t("relay.relayAddress"), text: $relay.text, prompt: "relais.exemple.org:9443", error: { if case let .silent(e) = said { e } else { nil } }(), mono: true, starts: true) { relay.submit { _ in model.signInToRelay() } }
                .frame(maxWidth: 520 * u)
                .onChange(of: relay.text) { _, _ in relay.changed() }
            switch said {
            case .checking: line(.waiting, t("relay.checking"))
            case .ok: line(.on, t("relay.relayReachedAccountsOn"))
            case .approval: line(.warning, t("deviceAccess.thisRelayChoosesItsDevices"))
            case .noAccounts:
                line(.warning, t("relay.relayReachedNoAccounts"))
                KNText(t("relay.thisRelayHasNoKybernow"), .body(), color: kn.textSecond).frame(maxWidth: 480 * u, alignment: .leading).padding(.top, 8 * u)
            default: EmptyView()
            }
        }
        .padding(.top, 24 * u)
        JourneyActions {
            if case .approval = said { KNButton(t("relay.requestAccess"), kind: .primary, size: .large) { model.askAccess() } } else {
                KNButton(t("relay.continue"), kind: .primary, size: .large) { model.signInToRelay() }.disabled(!relay.canContinue).keyboardShortcut(.defaultAction)
            }
            KNButton(t("relay.backTo", ["relais": Accounts.defaultRelay]), kind: .bare) { model.usualRelay() }
        }
    }

    private func line(_ dot: KNDot.State, _ text: String) -> some View {
        HStack(spacing: 10 * u) { KNDot(state: dot, text: 16 * u); KNText(text, .body(16, weight: 600)) }.padding(.top, 4 * u).accessibilityElement(children: .combine)
    }
}

private struct WaitingAccess: View {
    let model: JourneyModel
    @ObservedObject var relay: AccountRelayModel
    @Environment(\.knUnit) private var u
    var body: some View {
        JourneyHead(t("deviceAccess.requestSent"), t("deviceAccess.giveThisCodeToThe"))
        JourneyCode(label: t("deviceAccess.thisDevicesCode"), code: JourneyView.device(relay.access?.code)).padding(.top, 24 * u)
        JourneyWait(t("deviceAccess.waitingForTheirApproval"), relay.accessError).padding(.top, 24 * u)
        JourneyActions { KNButton(t("common.cancel"), size: .large) { model.back() }.keyboardShortcut(.cancelAction) }
    }
}

// MARK: - Bienvenue

struct WelcomePage: View {
    @ObservedObject var welcome: WelcomeStore
    let app: AppModel
    @ObservedObject var accounts: AccountStore
    @ObservedObject var found: FoundComputers
    let layout: HomeLayout
    @Environment(\.listGate) private var gate
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private static let perks: [(KN.Icon, String, String)] = [(.route, "awayFromHome", "reachYourComputerFromAnywhere"), (.devices, "allYourDevices", "yourComputersShowUpOn"),
                                                             (.guests, "shareAndLend", "inviteAFriendToPlay"), (.reglages, "yourSettings", "profileFormatAndBitrateFollow")]
    var body: some View {
        let page = welcome.page
        KNPage(id: page, back: false) { p in JourneyColumn(layout: layout) { content(p) } }
        KNLogo().padding(.leading, 48 * u).padding(.top, 60 * u).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        KNButton(t(page == .computer ? "common.later" : "welcome.skip"), kind: .bare) { welcome.finish() }.keyboardShortcut(.cancelAction).fixedSize()
            .padding(.top, 48 * u).padding(.trailing, 28 * u).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing)
        HStack(spacing: 8 * u) { ForEach(1...3, id: \.self) { i in RoundedRectangle(cornerRadius: 2 * u).fill(i <= page.rawValue ? kn.text : kn.lineStrong).frame(width: 44 * u, height: 4 * u) } }
            .padding(.bottom, 26 * u).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
            .accessibilityElement().accessibilityLabel(Text(verbatim: t("welcome.screenOf3", ["n": "\(page.rawValue)"])))
    }

    @ViewBuilder private func content(_ p: WelcomeStore.Page) -> some View {
        switch p {
        case .intro:
            ComputerName(t("welcomeScreen1.yourComputerOnAllYour"), size: 58, width: 610, leading: 1.04, tracking: -0.028, lines: 3)
            KNText(t("welcomeScreen1.playWorkAndGetBack"), .body(20)).padding(.top, 14 * u)
            JourneyActions { KNButton(t("common.continue"), kind: .primary, size: .large) { welcome.next() }.keyboardShortcut(.defaultAction) }
        case .account:
            JourneyHead(t("welcomeScreen2.withAnAccountEverythingFollows"), t("welcomeScreen2.yourComputersAreWaitingWherever"), wide: true)
            Grid(alignment: .topLeading, horizontalSpacing: 34 * u, verticalSpacing: 24 * u) {
                ForEach([0, 2], id: \.self) { i in GridRow { perk(i); perk(i + 1) } }
            }
            .padding(.top, 24 * u)
            JourneyActions(top: 34) {
                KNButton(accounts.signInTitle, kind: .primary, size: .large) { app.journey.signIn() }.disabled(accounts.signInBusy).keyboardShortcut(.defaultAction)
                KNButton(t("account.createAnAccount"), size: .large) { welcome.createAccount() }
                KNButton(t("account.continueWithoutAnAccount"), kind: .bare) { welcome.next() }
            }
            KNText(t("welcomeScreen2.youTypeYourPasswordOn", ["relais": welcome.relayLabel]), .body(15), color: kn.muted).padding(.top, 18 * u)
        case .computer:
            JourneyHead(t("welcomeScreen3.addYourComputer"), t("welcomeScreen3.kybernowStationGoesOnThe"))
            VStack(alignment: .leading, spacing: 8 * u) {
                let news = found.newcomers(app.store)
                if news.isEmpty { JourneyWait(t("add.searchingThisNetwork")).padding(.bottom, -8 * u) }
                ForEach(news) { n in FoundRow(name: n.name, detail: t("welcomeScreen3.onThisNetwork")) { gate.run { app.add(link: n.candidate) } } }
                OptionRow(icon: .code, title: t("welcomeScreen3.didAFriendGiveYou"), text: t("welcomeScreen3.enterItToOpenTheir")) { gate.run { app.join() } }.fixedSize(horizontal: false, vertical: true)
                OptionRow(icon: .telecharger, title: t("welcomeScreen3.stationNotInstalledYet"), text: t("welcomeScreen3.wwwKybernowAppEnDownload"), trailing: .biais) { gate.run { welcome.openStationDownload() } }.fixedSize(horizontal: false, vertical: true)
            }
            .padding(.top, 24 * u)
        }
    }

    private func perk(_ i: Int) -> some View {
        let (icon, title, text) = Self.perks[i]
        return HStack(alignment: .top, spacing: 15 * u) {
            KNIcon(icon, side: KNIcon.side(for: 20) * u, color: kn.accent).padding(.top, 1 * u)
            VStack(alignment: .leading, spacing: 3 * u) {
                KNText(t("welcomeScreen2.\(title)"), .custom(17, weight: 600))
                KNText(t("welcomeScreen2.\(text)"), .custom(15.5, leading: 1.4), color: kn.overPicture ? kn.text : kn.textSecond)
            }
        }
        .frame(maxWidth: .infinity, alignment: .topLeading)
        .accessibilityElement(children: .combine)
    }
}

/// Le logo de KyberNow Link : le symbole, le nom, et « Link » sur sa cale.
struct KNLogo: View {
    /// Corps du nom, en points de la maquette.
    var size: CGFloat = 25
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        let tag = max(0.26 * size, 9)
        HStack(alignment: .top, spacing: 0.34 * size * u) {
            KNMark(product: .link, side: 1.042 * size * u).padding(.top, -0.02 * size * u).padding(.leading, -0.02 * size * u)
            VStack(alignment: .trailing, spacing: 0) {
                HStack(spacing: 0) {
                    KNText("Kyber", .custom(size, weight: 480, width: 125, leading: 1), maxLines: 1).fixedSize()
                    KNText("Now", .custom(size, weight: 720, width: 125, leading: 1), maxLines: 1).fixedSize()
                }
                KNText("LINK", .custom(tag, weight: 500, leading: 1.42, tracking: 0.02, mono: true), color: kn.textSecond, maxLines: 1).fixedSize()
                    .padding(.leading, 1.55 * tag * u).padding(.trailing, 0.38 * tag * u)
                    .background { LogoWedge(cut: 1.42 * tag * u).fill(kn.line) }
                    .padding(.top, -0.02 * tag * u).padding(.trailing, 0.2 * tag * u)
            }
        }
        .fixedSize()
        .accessibilityElement().accessibilityLabel(Text(verbatim: "KyberNow Link"))
    }
}

private struct LogoWedge: Shape {
    let cut: CGFloat
    func path(in r: CGRect) -> Path {
        Path { $0.addLines([CGPoint(x: r.minX + cut, y: r.minY), CGPoint(x: r.maxX, y: r.minY), CGPoint(x: r.maxX, y: r.maxY), CGPoint(x: r.minX, y: r.maxY)]); $0.closeSubpath() }
    }
}

// MARK: - Les pièces

struct JourneyHead: View {
    let title: String
    let text: String?
    var wide = false
    @Environment(\.kn) private var kn
    init(_ title: String, _ text: String? = nil, wide: Bool = false) { (self.title, self.text, self.wide) = (title, text, wide) }
    var body: some View {
        ComputerName(title, size: 44, width: wide ? 776 : 651, leading: 1.04, tracking: -0.028)
        if let text { Lead(text, color: kn.overPicture ? kn.text : kn.textSecond) }
    }
}

struct JourneyActions<Content: View>: View {
    var top: CGFloat = 28
    @ViewBuilder let content: () -> Content
    @Environment(\.knUnit) private var u
    var body: some View { HStack(spacing: 10 * u, content: content).fixedSize().padding(.top, top * u) }
}

/// « En attente… » : le voyant, ce que l'on attend, et une précision.
struct JourneyWait: View {
    let title: String
    let text: String?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    init(_ title: String, _ text: String? = nil) { (self.title, self.text) = (title, text) }
    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 12 * u) {
            KNDot(state: .waiting, text: 16 * u).alignmentGuide(.firstTextBaseline) { $0[.bottom] }
            VStack(alignment: .leading, spacing: 2 * u) {
                KNText(title, .body(16, weight: 600))
                if let text { KNText(text, .body(15), color: kn.muted) }
            }
        }
        .accessibilityElement(children: .combine).accessibilityAddTraits(.updatesFrequently)
    }
}

struct JourneyCode: View {
    let label: String
    let code: String
    var size: CGFloat = 36
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        VStack(alignment: .leading, spacing: 10 * u) {
            KNText(label, .body(15), color: kn.muted)
            KNCodeTiles(code, size: size)
        }
        .accessibilityElement(children: .combine)
    }
}

struct JourneyLink: View {
    let title: String
    let action: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    init(_ title: String, action: @escaping () -> Void) { (self.title, self.action) = (title, action) }
    var body: some View {
        KNPressable(action: action) { s in
            KNText(title, .custom(15.5, weight: 600), color: kn.accent, maxLines: 1)
                .overlay(alignment: .bottom) { if s.hover { Rectangle().fill(kn.accent).frame(height: 1).padding(.bottom, 2 * u) } }
                .frame(minHeight: 44 * u)
        }
        .fixedSize().accessibilityLabel(Text(verbatim: title)).accessibilityAddTraits(.isLink)
    }
}

/// Un champ, son nom au-dessus, son aide ou son refus dessous.
struct JourneyField: View {
    let label: String
    @Binding var text: String
    var prompt = ""
    var help: String?
    var error: String?
    var mono = false
    var secret = false
    /// Prend le clavier en arrivant.
    var starts = false
    var submit: () -> Void = {}
    @State private var shown = false
    @FocusState private var focused: Bool
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.knFrozen) private var frozen

    init(_ label: String, text: Binding<String>, prompt: String = "", help: String? = nil, error: String? = nil, mono: Bool = false, secret: Bool = false, starts: Bool = false, submit: @escaping () -> Void = {}) {
        (self.label, _text, self.prompt, self.help, self.error) = (label, text, prompt, help, error)
        (self.mono, self.secret, self.starts, self.submit) = (mono, secret, starts, submit)
    }

    var body: some View {
        let style: KNStyle = mono ? .custom(15.5, tracking: -0.03, mono: true) : .body(17)
        VStack(alignment: .leading, spacing: 7 * u) {
            KNText(label, .custom(14.5, weight: 600)).accessibilityHidden(true)
            Group { if secret, !shown { SecureField("", text: $text) } else { TextField("", text: $text) } }
                .textFieldStyle(.plain).autocorrectionDisabled()
                .font(Font(style.scaled(u).font())).foregroundStyle(kn.text)
                .focused($focused).focusEffectDisabled().onSubmit(submit)
                .background(alignment: .leading) { if text.isEmpty { KNText(prompt, style, color: kn.faint, maxLines: 1).accessibilityHidden(true) } }
                .padding(.leading, 16 * u).padding(.trailing, (secret ? 104 : 16) * u)
                .frame(height: 50 * u)
                .background {
                    let r = RoundedRectangle(cornerRadius: 10 * u, style: .circular)
                    r.fill(kn.band.opacity(kn.overPicture ? 0.82 : 1)).overlay { r.strokeBorder(error == nil ? kn.lineStrong : kn.bad, lineWidth: error == nil ? 1 : 1.5) }
                }
                .overlay(alignment: .trailing) {
                    if secret {
                        KNPressable(action: { shown.toggle(); focused = true }, radius: 8 * u) { s in
                            KNText(t(shown ? "common.hide" : "common.show"), .custom(14.5, weight: 600), color: s.hover ? kn.text : kn.textSecond, maxLines: 1).padding(.horizontal, 14 * u).frame(height: 44 * u)
                        }
                        .fixedSize().padding(.trailing, 4 * u)
                    }
                }
                .knFocusRing(focused, radius: 10 * u, gap: 1)
                .accessibilityLabel(Text(verbatim: label))
            KNText(error ?? help ?? " ", error == nil ? .body(14.5) : .custom(14.5, weight: 550), color: error == nil ? kn.muted : kn.bad)
                .frame(minHeight: 20.3 * u, alignment: .top).accessibilityHidden(error == nil && help == nil)
        }
        .onAppear { if starts, frozen == nil { focused = true } }
    }
}

/// Une phrase et son interrupteur, dans une colonne de parcours.
struct KNSwitchRow: View {
    let title: String
    @Binding var on: Bool
    @Environment(\.knUnit) private var u
    var body: some View {
        HStack(spacing: 14 * u) { RgSwitch(label: title, on: on) { on = $0 }; KNText(title, .body()).accessibilityHidden(true) }
    }
}
