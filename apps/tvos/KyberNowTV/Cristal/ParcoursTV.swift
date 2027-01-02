// Les premiers pas à la télé : ajouter un ordinateur, rejoindre, connecter un
// compte (maquettes : `ajouter.tele.*`, `compte.tele.*`, `bienvenue.tele.b*`).
// Où l'on en est, et ce qui se passe : ParcoursModel.swift, commun avec le Mac et
// l'iPhone. Ici, les pages : le bloc à gauche, le texte et les boutons à droite.
// Le compte se connecte depuis un téléphone, par un code.

import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.link("start.\(key)", values) }

struct TVJourneyView: View {
    @ObservedObject var model: JourneyModel
    let page: JourneyModel.Page
    let app: AppModel
    @ObservedObject var found: FoundComputers
    let layout: TVLayout
    let stage: StageDirector
    @FocusState private var focus: String?
    @State private var gate = ListGate()
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        Group {
            switch page {
            case .join:
                if let share = model.share { TVJoin(model: model, share: share, layout: layout, stage: stage).environment(\.knUnit, 1) }
            case .signingIn:
                if let code = model.tvCode { TVAccountCode(model: model, code: code, layout: layout, stage: stage) }
            case .relay: TVRelay(model: model, relay: model.relay, layout: layout, stage: stage)
            default:
                TVColumn(layout: layout, stage: stage, small: page == .list, first: first, target: model.name + (model.seen ?? ""), back: { model.back() }, hint: page.tvBack, focus: $focus) { content }
                    .id(page)
            }
        }
        // Une demande arrive, une page change : l'appui déjà parti ne répond pas à sa place.
        .environment(\.listGate, gate)
        .onChange(of: page, initial: true) { _, p in gate.show(["\(p)"]) }
    }

    /// Le bouton qui a le focus à l'arrivée : l'action attendue, ou la plus sûre.
    private var first: String {
        switch page {
        case .list: newcomers.first.map { "pc-\($0.id)" } ?? "adresse"
        case .compare, .joinWaiting, .waitingAccess: "annuler"
        case .address: model.address.isEmpty ? "adresse" : "ok"
        case .check: "memes"
        case .credentials: model.username.isEmpty ? "identifiant" : "mdp"
        default: "ok"
        }
    }

    private var newcomers: [FoundComputers.Item] { app.store.demo && found.newcomers(app.store).isEmpty ? [] : found.newcomers(app.store) }

    @ViewBuilder private var content: some View {
        switch page {
        case .list: list
        case .compare:
            TVHeadline(t("compareCode.compareThisCode"))
            TVLead(t("compareCode.aRequestIsShowingOn", ["n": model.name]), color: kn.textSecond)
            TVCodeTiles(label: t("compareCode.thisDevicesCode"), code: model.code).padding(.top, 34 * u)
            TVWaiting(t("compareCode.waitingForYouToAccept", ["n": model.name]), t("compareCode.youOnlyDoThisOnce")).padding(.top, 40 * u)
            actions([.init(id: "annuler", title: t("common.cancel")) { model.back() }, .init(id: "loin", title: t("compareCode.imNotAtTheComputer"), kind: .bare) { model.notThere() }], top: 42)
        case .declined, .expired:
            TVHeadline(page == .declined ? t("compareCode.theRequestWasDeclinedOn", ["n": model.name]) : PairText.expired)
            TVLead(t("compareCode.ifThatWasAMistake"), color: kn.textSecond)
            actions([.init(id: "ok", title: t("compareCode.askForANewCode"), kind: .primary) { model.ask() }, .init(id: "liste", title: t("wrongComputer.backToTheList")) { model.list() }])
        case .address:
            TVHeadline(t("address.enterTheComputersAddress"))
            TVLead(t("address.itsShownInAdminOn"), color: kn.textSecond)
            TVEntry(label: t("address.address"), text: $model.address, id: "adresse", focus: $focus, width: 860, mono: true, error: model.error, submit: model.openAddress).padding(.top, 34 * u)
            if model.busy { TVWaiting(t("address.lookingForTheComputer")) }
            actions([.init(id: "ok", title: t("address.continue"), kind: .primary, enabled: !model.address.isEmpty && !model.busy) { model.openAddress() }], top: model.busy ? 44 : 42)
        case .check: check
        case .wrong:
            TVHeadline(t("wrongComputer.dontGoAnyFurther"))
            TVLead(t("wrongComputer.thisIsntTheComputerYou"), color: kn.textSecond)
            actions([.init(id: "ok", title: t("wrongComputer.backToTheList"), kind: .primary) { model.list() }])
        case .credentials:
            TVHeadline(t("credentials.yourAccessTo", ["n": model.name]))
            TVLead(t("credentials.theUsernameAndPasswordChosen"), color: kn.textSecond)
            HStack(alignment: .top, spacing: 30 * u) {
                TVEntry(label: t("credentials.username"), text: $model.username, id: "identifiant", focus: $focus, width: 465)
                TVEntry(label: t("credentials.password"), text: $model.password, id: "mdp", focus: $focus, width: 465, secure: true, error: model.error, help: t("credentials.thisDeviceKeepsItIn"), submit: model.signInToComputer)
            }
            .padding(.top, 34 * u).focusSection()
            actions([.init(id: "ok", title: t("credentials.addTheComputer"), kind: .primary, enabled: !model.username.isEmpty && !model.password.isEmpty && !model.busy) { model.signInToComputer() }])
        case .added:
            TVHeadline(t("added.hasBeenAdded", ["n": model.name]))
            TVLead(t("added.hereIsItsLatestPicture"))
            actions([.init(id: "ok", title: t("common.connect"), kind: .primary) { model.connectAdded() }, .init(id: "accueil", title: t("common.backToHome")) { model.close() }])
            if app.accounts.accounts.isEmpty {
                VStack(spacing: 0) {
                    Rectangle().fill(kn.line).frame(height: 1)
                    TVOption(id: "compte", focus: $focus, icon: .accounts, title: t("account.connectAnAccount"), text: t("accountHint.findItAwayFromHomeAnd")) { model.signIn() }.padding(.top, 34 * u)
                }
                .padding(.top, 44 * u).focusSection()
            }
        case .joinWaiting:
            TVHeadline(t("joinWaiting.yourRequestHasBeenSent"))
            TVLead(t("joinWaiting.thePersonSharingHasTo", ["p": model.share?.trimmedName ?? ""]), color: kn.textSecond)
            TimelineView(.periodic(from: .now, by: 1)) { time in
                TVWaiting(t("deviceAccess.waitingForTheirApproval"), model.joinEnds.map { t("joinWaiting.withNoAnswerTheRequest", ["s": LinkFormat.countdown(max(0, $0.timeIntervalSince(time.date)).rounded(.up))]) })
            }
            .padding(.top, 34 * u)
            actions([.init(id: "annuler", title: t("common.cancel")) { model.back() }], top: 42)
        case .joinDeclined, .joinSilent:
            TVHeadline(t(page == .joinDeclined ? "joinRefused.yourRequestWasDeclined" : "joinNoAnswer.nobodyAnswered"))
            TVLead(t(page == .joinDeclined ? "joinRefused.checkWithThePersonSharing" : "joinNoAnswer.thePersonSharingDidntSee"), color: kn.textSecond)
            actions([.init(id: "ok", title: t("join.askAgain"), kind: .primary) { model.sendJoin() }, .init(id: "accueil", title: t("common.backToHome")) { model.close() }])
        case .connected: TVConnected(app: app) ; actions([.init(id: "ok", title: t("tvAccount.seeMyComputers"), kind: .primary) { model.close() }])
        case .askAccess:
            TVHeadline(t("deviceAccess.thisRelayChoosesItsDevices"))
            TVLead(t("deviceAccess.thePersonWhoManagesHas", ["r": model.relayName]), color: kn.textSecond)
            actions([.init(id: "ok", title: t("relay.requestAccess"), kind: .primary) { model.requestAccess() }, .init(id: "annuler", title: t("common.cancel")) { model.back() }])
        case .waitingAccess, .accessRefused:
            let waits = page == .waitingAccess
            TVHeadline(t(waits ? "deviceAccess.requestSent" : "deviceAccess.accessWasRefused"))
            TVLead(waits ? t("deviceAccess.giveThisCodeToThe") : t("deviceAccess.thePersonWhoManagesDidnt", ["r": model.relayName]), color: kn.textSecond)
            TVCodeTiles(label: t("deviceAccess.thisDevicesCode"), code: JourneyWords.device(model.relay.access?.code)).padding(.top, 34 * u)
            if waits {
                TVWaiting(t("deviceAccess.waitingForTheirApproval")).padding(.top, 40 * u)
                actions([.init(id: "annuler", title: t("common.cancel")) { model.back() }], top: 42)
            } else {
                actions([.init(id: "ok", title: t("relay.requestAccess"), kind: .primary) { model.requestAccess() }, .init(id: "relais", title: t("relay.anotherRelay")) { model.back() }])
            }
        case .accessGranted:
            TVHeadline(t("deviceAccess.accessGranted"))
            TVLead(t("deviceAccess.youCanNowConnectYour", ["r": model.relayName]), color: kn.textSecond)
            actions([.init(id: "ok", title: t("account.connectAnAccount"), kind: .primary) { model.signInApproved() }])
        default: EmptyView()
        }
    }

    private func actions(_ a: [HomeAction], top: CGFloat = 44) -> some View {
        TVActions(actions: a.map { x in HomeAction(id: x.id, title: x.title, icon: x.icon, kind: x.kind, enabled: x.enabled) { gate.run(x.run) } }, focus: $focus, top: top)
    }

    // MARK: La liste

    private var list: some View {
        let near = newcomers
        return VStack(alignment: .leading, spacing: 0) {
            TVHeadline(t("add.addAComputer"))
            TVRoll {
                VStack(alignment: .leading, spacing: 0) {
                    if !synced.isEmpty { fromMac }
                    if near.isEmpty { TVWaiting(t("add.searchingThisNetwork")).padding(.top, 34 * u) } else { around(near) }
                    KNText(t("add.notInTheList"), .custom(28, weight: 600, leading: 1.06), color: kn.textSecond, maxLines: 1).padding(.top, 30 * u).padding(.bottom, 14 * u)
                    others
                }
            }
        }
        .onChange(of: near.map(\.id), initial: true) { _, ids in gate.show(["liste"] + ids) }
    }

    /// Ceux du Mac, par iCloud, quand ils n'arrivent pas tout seuls : leurs accès les suivent, rien à taper.
    private var synced: [CloudHost] { app.store.demo ? [] : app.cloud.hosts.filter { app.store.host($0.id) == nil && app.store.same($0.consoleFingerprint) == nil } }
    private var fromMac: some View {
        VStack(spacing: 14 * u) {
            ForEach(synced) { c in
                TVOption(id: "mac-\(c.id)", focus: $focus, icon: .devices, title: c.name, text: String(localized: "Depuis votre Mac"), height: 102) { gate.run { if app.addFromCloud(c) { model.addedElsewhere(c.id) } } }
            }
        }
        .padding(.top, 34 * u).focusSection()
    }

    /// Ceux qu'on voit sur ce réseau.
    private func around(_ near: [FoundComputers.Item]) -> some View {
        VStack(spacing: 14 * u) {
            ForEach(near) { item in
                TVOption(id: "pc-\(item.id)", focus: $focus, icon: .ecran, title: item.name, text: t("add.onThisNetwork"), height: 102) { gate.run { model.choose(item.candidate) } }
            }
        }
        .padding(.top, 34 * u).focusSection()
    }

    private var others: some View {
        VStack(spacing: 14 * u) {
            TVOption(id: "adresse", focus: $focus, icon: .network, title: t("add.enterAnAddress"), text: t("add.throughAVpnOrAnother"), height: 102) { model.enterAddress() }
            TVOption(id: "compte", focus: $focus, icon: .accounts, title: t("add.connectAnAccount"), text: t("add.yourComputersArriveByThemselves"), height: 102) { model.signIn() }
            TVOption(id: "rejoindre", focus: $focus, icon: .code, title: t("add.joinWithACode"), text: t("add.someoneIsSharingOrLending"), height: 102) { model.join() }
            if !Available.everything {
                // Pas dans les maquettes de la télé, et déjà dans l'app : le compte d'un ami, une console.
                TVOption(id: "ami", focus: $focus, icon: .lend, title: LendText.withFriendAccount, text: t("add.someoneIsSharingOrLending"), height: 102) { model.borrow(nil) }
                TVOption(id: "console", focus: $focus, icon: .pad, title: t("add.addAPlaystationConsole"), text: "PS5, PS4", height: 102) {
                    // Ouverte depuis la bienvenue, la page des consoles est sur l'accueil : elle y reste.
                    app.journeyReturn = .home
                    model.close()
                    app.consoles.openAccounts()
                }
            }
        }
        .focusSection()
    }

    private var check: some View {
        VStack(alignment: .leading, spacing: 0) {
            TVHeadline(t("checkComputer.isThisReally", ["n": model.name]))
            TVLead(t("checkComputer.lookAtAdminOnThe"), color: kn.textSecond)
            TVPrints(print: model.seen).padding(.top, 34 * u)
            actions([.init(id: "memes", title: t("checkComputer.theyMatch"), kind: .primary, enabled: model.seen != nil) { model.same() }, .init(id: "differents", title: t("checkComputer.theyreDifferent")) { model.different() }])
            KNText(t("checkComputer.adminCallsThemTheFingerprint"), .body(26), color: kn.muted, maxLines: 1).padding(.top, 25 * u)
        }
    }
}

extension JourneyModel.Page {
    /// « Retour », en haut : partout où la page elle-même ne dit pas comment en sortir.
    var tvBack: Bool { back || self == .added }
}

// MARK: - Les pièces

/// Ce qu'on attend, et ce que l'on en sait.
struct TVWaiting: View {
    let text: String
    let help: String?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    init(_ text: String, _ help: String? = nil) { (self.text, self.help) = (text, help) }
    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 20 * u) {
            KNDot(state: .waiting, text: 28 * u)
            VStack(alignment: .leading, spacing: 2 * u) {
                KNText(text, .body(28, weight: 600), maxLines: 1)
                if let help { KNText(help, .body(26), color: kn.muted) }
            }
        }
        .accessibilityElement(children: .combine)
    }
}

/// Un code, lettre par lettre.
struct TVCodeTiles: View {
    var label: String?
    let code: String
    var size: CGFloat = 64
    var gap: CGFloat = 9
    /// Le bord des cases ; nil : celui du thème.
    var edge: Color?
    /// Là où l'on écrit : la case suivante, et si le code n'est pas bon.
    var typed: (next: Int, bad: Bool)?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        VStack(alignment: .leading, spacing: 18 * u) {
            if let label { KNText(label, .body(26), color: kn.muted, maxLines: 1) }
            HStack(spacing: gap * u) {
                ForEach(Array(code.enumerated()), id: \.offset) { i, c in
                    if c == " " { Color.clear.frame(width: size * 0.3 * u, height: 1) } else {
                        let r = RoundedRectangle(cornerRadius: 6 * u, style: .circular), here = typed.map { $0.next == i } ?? false
                        KNText(c == "·" ? "" : String(c), .custom(size, weight: 500, leading: 1, mono: true), maxLines: 1)
                            .frame(width: 1.42 * size * u, height: 1.86 * size * u)
                            .background { r.fill(typed == nil ? kn.relief : kn.band).overlay { r.strokeBorder(typed?.bad == true ? kn.bad : here ? kn.accent : edge ?? kn.lineStrong, lineWidth: typed?.bad == true ? 1.5 : here ? 2 : 1) } }
                    }
                }
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(verbatim: [label, code.filter { !$0.isWhitespace && $0 != "·" }.map(String.init).joined(separator: " ")].compactMap { $0?.isEmpty == false ? $0 : nil }.joined(separator: ", ")))
    }
}

/// Un champ, son nom au-dessus, ce qu'il faut en savoir dessous.
struct TVEntry: View {
    let label: String
    @Binding var text: String
    let id: String
    let focus: FocusState<String?>.Binding
    var width: CGFloat = 860
    var mono = false
    var secure = false
    var error: String?
    var help: String?
    var submit: () -> Void = {}
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            KNText(label, .body(26, weight: 600), maxLines: 1).padding(.bottom, 11 * u)
            TVField(prompt: "", text: $text, id: id, focus: focus, width: width, size: mono ? 28 : 31, mono: mono, secure: secure, bad: error != nil, submit: submit).accessibilityLabel(Text(verbatim: label))
            KNText(error ?? help ?? " ", .custom(25, weight: error == nil ? 400 : 550), color: error == nil ? kn.muted : kn.bad).frame(maxWidth: width * u, minHeight: 35 * u, alignment: .topLeading).padding(.top, 12 * u)
        }
        .accessibilityElement(children: .contain)
    }
}

/// Les quatre groupes d'une empreinte ; nil : des points.
struct TVPrintGroups: View {
    let print: String?
    let size: CGFloat
    let gap: CGFloat
    let pad: CGFloat
    let tall: CGFloat
    let radius: CGFloat
    /// En petit, comme dans Admin.
    let mini: Bool
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        let all = (print.map(Fingerprint.short) ?? "•••• •••• •••• ••••").split(separator: " ").map(String.init), r = RoundedRectangle(cornerRadius: radius * u, style: .circular)
        HStack(spacing: gap * u) {
            ForEach(Array(all.enumerated()), id: \.offset) { _, g in
                KNText(g, .custom(size, weight: 500, leading: 1, tracking: -0.03, mono: true), maxLines: 1).fixedSize()
                    .padding(.horizontal, pad * u).padding(.vertical, tall * u)
                    .background { r.fill(kn.relief).overlay { r.strokeBorder(mini ? kn.accent : kn.lineStrong, lineWidth: 1) } }
            }
        }
        .accessibilityElement().accessibilityLabel(Text(verbatim: print.map(Fingerprint.short) ?? ""))
    }
}

/// L'empreinte vue d'ici, et où la lire dans Admin.
struct TVPrints: View {
    let print: String?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        VStack(alignment: .leading, spacing: 16 * u) {
            KNText(t("checkComputer.onThisDevice"), .body(26), color: kn.muted, maxLines: 1)
            TVPrintGroups(print: print, size: 48, gap: 14, pad: 24, tall: 25, radius: 16, mini: false)
            KNText(t("checkComputer.inAdmin"), .body(26), color: kn.muted, maxLines: 1).padding(.top, 18 * u)
            VStack(alignment: .leading, spacing: 10 * u) {
                HStack(spacing: 7 * u) { ForEach(0 ..< 3, id: \.self) { i in RoundedRectangle(cornerRadius: 3 * u).fill(i == 1 ? kn.accent : kn.lineStrong).frame(width: 60 * u, height: 8 * u) } }
                // Jamais l'empreinte reçue : les deux côtés seraient toujours identiques.
                TVPrintGroups(print: nil, size: 24, gap: 7, pad: 12, tall: 11, radius: 10, mini: true)
            }
            .padding(EdgeInsets(top: 36 * u, leading: 18 * u, bottom: 18 * u, trailing: 18 * u))
            .background { let r = RoundedRectangle(cornerRadius: 8 * u, style: .circular); r.fill(kn.band).overlay { r.strokeBorder(kn.line, lineWidth: 1) }.overlay(alignment: .top) { kn.line.frame(height: 1).padding(.top, 25 * u) } }
            .accessibilityHidden(true)
        }
    }
}

/// Un QR code sur son carton blanc, à la place du bloc.
struct TVQRCard: View {
    let link: String?
    var side: CGFloat = 520
    let label: String
    /// Posé sur l'écran, avec son ombre ; faux : dans une carte.
    var lifted = true
    @State private var image: CGImage?
    @Environment(\.knUnit) private var u
    var body: some View {
        RoundedRectangle(cornerRadius: 22 * u, style: .circular).fill(.white).shadow(color: .black.opacity(lifted ? 0.5 : 0), radius: 25 * u, y: 24 * u)
            .overlay {
                if let image { Image(decorative: SessionQR.bare(image), scale: 1).interpolation(.none).resizable().padding(side * 0.06 * u) }
                else { ProgressView() }
            }
            .frame(width: side * u, height: side * u)
            .onChange(of: link, initial: true) { _, l in image = l.flatMap { Share.qrImage(for: $0) } }
            .accessibilityElement().accessibilityLabel(Text(verbatim: label)).accessibilityAddTraits(.isImage)
    }
}

// MARK: - Rejoindre

private struct TVJoin: View {
    @ObservedObject var model: JourneyModel
    @ObservedObject var share: ShareJoinModel
    let layout: TVLayout
    let stage: StageDirector
    @FocusState private var focus: String?
    @State private var tv = TVFocus()
    @State private var owner = UUID()
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var digits: String { String(share.code.filter(\.isNumber).prefix(6)) }
    private var failed: String? {
        switch share.failure {
        case .noShare?: t("join.noShareWithThisCode")
        case .full?: t("join.thisShareIsFullFour")
        default: if case let .failed(why) = share.state { why } else { nil }
        }
    }
    private var shown: String {
        let d = Array(digits) + Array(repeating: Character("·"), count: max(0, 6 - digits.count))
        return String(d.prefix(3)) + " " + String(d.suffix(3))
    }

    var body: some View {
        ZStack(alignment: .topLeading) {
            VStack(alignment: .leading, spacing: 0) {
                TVHeadline(t("join.joinWithACode"))
                TVLead(t("join.theCodeOfAShare"), color: kn.textSecond)
                HStack(alignment: .top, spacing: 90 * u) {
                    VStack(alignment: .leading, spacing: 0) {
                        KNText(t("join.sixDigitCode"), .body(26, weight: 600), maxLines: 1).padding(.bottom, 12 * u)
                        TVCodeTiles(code: shown, size: 62, typed: (digits.count >= 3 ? digits.count + 1 : digits.count, failed != nil))
                        Group {
                            if let failed { KNText(failed, .custom(27, weight: 550), color: kn.bad) }
                            else if share.looking { TVWaiting(t("join.lookingForTheShare")) }
                            else { Color.clear.frame(height: 40 * u) }
                        }
                        .frame(maxWidth: 760 * u, minHeight: 40 * u, alignment: .leading).padding(.top, failed == nil ? 29 * u : 18 * u).padding(.bottom, 10 * u)
                        pad
                    }
                    .frame(width: 760 * u, alignment: .leading)
                    .focusSection()
                    VStack(alignment: .leading, spacing: 0) {
                        TVEntry(label: t("join.yourName"), text: $share.name, id: "prenom", focus: $focus, width: 850, help: t("join.thePersonSharingWillSee"))
                        KNText(t("join.pictureQuality"), .body(26, weight: 600), maxLines: 1).padding(.top, 31 * u).padding(.bottom, 12 * u)
                        HStack(spacing: 4 * u) {
                            ForEach(Array(ShareQuality.allCases.enumerated()), id: \.offset) { i, q in
                                TVItem(title: Ecran.known("link", "start.join.qualities.\(i)") ?? q.label, id: "q\(i)", focus: $focus, look: .choice(on: share.quality == q)) { share.quality = q }
                            }
                        }
                        .padding(.leading, -14 * u).focusSection()
                        TVItem(title: t("join.join"), id: "ok", focus: $focus, look: .primary, enabled: share.canJoin) { model.sendJoin() }.padding(.top, 126 * u)
                    }
                    .focusSection()
                }
                .padding(.top, 34 * u)
            }
            .padding(.leading, 110 * u).padding(.top, 140 * u)
            HStack(spacing: 12 * u) {
                TVKey(sign: .icon(.retour))
                KNText(t("common.back"), .body(26), color: kn.textSecond, maxLines: 1)
            }
            .padding(.leading, 90 * u).padding(.top, 58 * u).accessibilityHidden(true)
        }
        .frame(width: 1920, height: 1080, alignment: .topLeading)
        .environment(\.tvFocus, tv)
        .defaultFocus($focus, digits.isEmpty ? "c1" : "ok")
        .tvKeepsFocus($focus, "c1", once: true)
        .onExitCommand { model.back() }
        .onAppear {
            stage.pagePlace(layout.away, owner: owner)
            tv.settles()
            #if DEBUG
            if TVVitrine.on { tv.shown = failed != nil ? "ok" : "c1" }
            #endif
        }
        .onDisappear { stage.pagePlace(nil, owner: owner) }
        .onChange(of: share.code) { old, new in if new.count > old.count, digits.count == 6 { focus = "ok"; tv.settles() } }
    }

    private var pad: some View { TVDigitKeys(focus: $focus, type: type) }

    private func type(_ k: String) {
        guard !share.busy else { return }
        if k == "<" { share.code = String(digits.dropLast()) } else if digits.count < 6 { share.code = digits + k }
    }
}

// MARK: - Le compte, depuis le téléphone

/// Le QR code et le code, à vérifier sur le téléphone ; un refus, et un nouveau code.
private struct TVAccountCode: View {
    @ObservedObject var model: JourneyModel
    @ObservedObject var code: AccountCodeModel
    let layout: TVLayout
    let stage: StageDirector
    @FocusState private var focus: String?
    @State private var tv = TVFocus()
    @State private var owner = UUID()
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var shown: AccountTVCode? { if case let .showing(c) = code.state { c } else { nil } }
    private var refused: String? {
        switch code.state { case let .denied(why), let .failed(why): why; default: nil }
    }

    var body: some View {
        Group {
            if let refused {
                TVColumn(layout: layout, stage: stage, first: "ok", focus: $focus) {
                    if case .denied = code.state {
                        TVHeadline(t("tvAccount.signInDeclinedOnThe")); TVLead(t("tvAccount.ifYouDidntMeanTo"), color: kn.textSecond)
                    } else { TVHeadline(t("tvAccount.connectAKybernowAccount")); TVLead(refused, color: kn.warn) }
                    TVActions(actions: [.init(id: "ok", title: t("tvAccount.newCode"), kind: .primary) { code.restart() }, .init(id: "sans", title: t("account.continueWithoutAnAccount")) { model.cancelSignIn() }], focus: $focus)
                }
                .onExitCommand { model.cancelSignIn() }
            } else { waiting }
        }
        .task(id: code.attempt) {
            #if DEBUG
            if TVVitrine.on { return }
            if model.app?.store.demo == true { code.demo(); return }
            #endif
            await code.run()
        }
    }

    private var waiting: some View {
        let x = TVLayout.column(u)
        return ZStack(alignment: .topLeading) {
            TVQRCard(link: shown?.urlComplete, label: t("tvAccount.qrCodeToSignIn")).tvBesideText(x)
            VStack(alignment: .leading, spacing: 0) {
                ComputerName(t("tvAccount.connectAKybernowAccount"), size: 62, width: 700, leading: 1.04, tracking: -0.03, lines: 2)
                VStack(alignment: .leading, spacing: 26 * u) {
                    step(1, t("tvAccount.scanTheQrCodeWith"))
                    VStack(alignment: .leading, spacing: 20 * u) {
                        step(2, t("tvAccount.checkThatThisCodeAlso"))
                        TVCodeTiles(code: (shown?.code ?? "···· ····").replacingOccurrences(of: "-", with: " "), size: 58).padding(.leading, 52 * u)
                    }
                    step(3, t("tvAccount.tapConnect"))
                }
                .padding(.top, 34 * u)
                KNText(t("tvAccount.withoutScanningOpenAndEnter", ["a": shown?.urlLabel ?? code.relayLabel + "/tv"]), .body(27), color: kn.muted, maxLines: 1).padding(.top, 27 * u)
                TVWaiting(t("tvAccount.waitingForYourPhone"), t("tvAccount.theCodeChangesInMin", ["n": "\(code.minutesLeft)"])).padding(.top, 23 * u)
                HStack(spacing: 18 * u) {
                    TVItem(title: t("account.continueWithoutAnAccount"), id: "sans", focus: $focus, look: .bar) { model.cancelSignIn() }
                    TVItem(title: t("tvAccount.relay", ["r": code.relayLabel]) + " · " + t("tvAccount.anotherRelay"), id: "relais", focus: $focus, look: .bar) { model.anotherRelay() }
                }
                .padding(.top, 46 * u).focusSection()
                KNText(t("tvAccount.noAccountYetCreateIt"), .body(26), color: kn.muted, maxLines: 1).padding(.top, 26 * u)
            }
            .tvFits(960).frame(width: 1810 - x, height: 960, alignment: .leading).padding(.leading, x).padding(.top, 60)
        }
        .frame(width: 1920, height: 1080, alignment: .topLeading)
        .environment(\.tvFocus, tv)
        .defaultFocus($focus, "sans").tvKeepsFocus($focus, "sans", once: true)
        .onExitCommand { model.cancelSignIn() }
        .onAppear {
            stage.pagePlace(layout.away, owner: owner)
            tv.settles()
            #if DEBUG
            if TVVitrine.on { tv.shown = "sans" }
            #endif
        }
        .onDisappear { stage.pagePlace(nil, owner: owner) }
    }

    private func step(_ n: Int, _ text: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 0) {
            KNText("\(n)", .custom(32, weight: 640, width: 125, leading: 1.45), color: kn.accent, maxLines: 1).frame(width: 52 * u, alignment: .leading)
            KNText(text, .body(32), maxLines: 1)
        }
        .accessibilityElement(children: .combine)
    }
}

/// Les ordinateurs qui arrivent avec le compte.
private struct TVConnected: View {
    let app: AppModel
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @ViewBuilder private func picture(_ h: Host, _ off: Bool) -> some View {
        if let image = app.store.imagery.cgImage(h.id) { Color.clear.overlay { Image(decorative: image, scale: 1).resizable().interpolation(.high).scaledToFill() }.grayscale(off ? 1 : 0).brightness(off ? -0.2 : 0).clipped() } else { kn.surface }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            TVHeadline(t("tvAccount.sAccountIsConnected", ["personne": app.accounts.accounts.last?.displayName ?? ""]))
            TVLead(t("tvAccount.yourComputersAreArrivingOn"))
            HStack(alignment: .top, spacing: 34 * u) {
                ForEach(app.store.ordered.prefix(3)) { h in
                    let off = app.store.status[h.id]?.online == false
                    VStack(alignment: .leading, spacing: 21 * u) {
                        picture(h, off).frame(width: 250 * u, height: 140 * u).clipShape(RoundedRectangle(cornerRadius: 10 * u, style: .circular))
                            .overlay { RoundedRectangle(cornerRadius: 11 * u, style: .circular).strokeBorder(KN.color(0xE3EDF0, 0.1), lineWidth: 1).padding(-1) }
                            .shadow(color: .black.opacity(0.35), radius: 10 * u, y: 8 * u)
                            .overlay(alignment: .bottomTrailing) { KNMiniBlock(side: 54 * u, alive: !off).environment(\.kn, KNPalette(dark: true, tint: h.crystal)).offset(x: 9 * u, y: 9 * u) }
                        KNText(h.name, .body(27, weight: 600), maxLines: 1).frame(maxWidth: 250 * u, alignment: .leading)
                    }
                }
            }
            .padding(.top, 34 * u)
            .accessibilityElement(children: .combine)
        }
    }
}

// MARK: - Un autre relais

private struct TVRelay: View {
    @ObservedObject var model: JourneyModel
    @ObservedObject var relay: AccountRelayModel
    let layout: TVLayout
    let stage: StageDirector
    @FocusState private var focus: String?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var refused: String? { if case let .refused(why) = relay.check { why } else { nil } }
    /// Il choisit ses appareils : on demande l'accès d'abord.
    private var noAccounts: Bool { if case let .reached(p) = relay.check { !p.accounts && !asks } else { false } }
    private var asks: Bool { if case let .reached(p) = relay.check { !p.accounts && p.approval } else { false } }

    var body: some View {
        TVColumn(layout: layout, stage: stage, first: asks || relay.canContinue ? "ok" : "adresse", back: { model.back() }, focus: $focus) {
            TVHeadline(t("relay.anotherRelay"))
            TVLead(t("relay.forAnAccountOpenedAt", ["relais": Accounts.defaultRelay]), color: kn.textSecond)
            TVEntry(label: t("relay.relayAddress"), text: $relay.text, id: "adresse", focus: $focus, width: 860, mono: true, error: refused).padding(.top, 34 * u)
            if case .checking = relay.check { TVWaiting(t("relay.checking")).padding(.top, 8 * u) }
            else if case let .reached(p) = relay.check {
                VStack(alignment: .leading, spacing: 11 * u) {
                    HStack(spacing: 18 * u) { KNDot(state: p.accounts ? .on : .warning, text: 28 * u); KNText(t(p.accounts ? "relay.relayReachedAccountsOn" : asks ? "deviceAccess.thisRelayChoosesItsDevices" : "relay.relayReachedNoAccounts"), .body(28, weight: 600), maxLines: 2) }
                    if !p.accounts, !asks { KNText(t("relay.thisRelayHasNoKybernow"), .custom(28, leading: 1.28), color: kn.textSecond).frame(maxWidth: 800 * u, alignment: .leading) }
                }
                .padding(.top, 8 * u)
            }
            TVActions(actions: [.init(id: "ok", title: asks ? t("relay.requestAccess") : t("relay.continue"), kind: .primary, enabled: asks || relay.canContinue) { asks ? model.askAccess() : model.signInToRelay() },
                                .init(id: "habituel", title: t("relay.backTo", ["relais": Accounts.defaultRelay]), kind: .bare) { model.usualRelay() }], focus: $focus, top: noAccounts ? 51 : 44)
        }
    }
}
