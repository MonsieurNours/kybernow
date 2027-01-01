// Les premiers pas au doigt (maquettes : scènes « bienvenue », « ajouter »,
// « compte », pour téléphone et tablette). Le parcours lui-même, ce qu'il
// demande et ce qu'il attend, est celui du Mac (ParcoursModel.swift) ; ses
// pièces aussi (Parcours.swift). Ici, leur place : au téléphone, le bloc en
// haut et les boutons sous le pouce ; sur iPad, le bloc à gauche.

import KyberKit
import SwiftUI
import UIKit

/// Un texte des premiers pas (`link.start`).
private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.link("start.\(key)", values) }

struct TouchJourney: View {
    @ObservedObject var model: JourneyModel
    let page: JourneyModel.Page
    let app: AppModel
    @ObservedObject var found: FoundComputers
    @ObservedObject var accounts: AccountStore
    let layout: TouchLayout
    let stage: StageDirector
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var phone: Bool { layout.isPhone }

    var body: some View {
        KNPage(id: page, back: !model.forward) { p in content(p) }
    }

    /// Une page : son titre, sa phrase, ce qu'elle montre, ses gestes.
    private func sheet(_ p: JourneyModel.Page, _ title: String, _ text: String? = nil, room: JourneyRoom = .full, @ViewBuilder body: @escaping () -> some View = { EmptyView() },
                       actions: [HomeAction], @ViewBuilder foot: @escaping () -> some View = { EmptyView() }) -> some View {
        Journey(layout: layout, stage: stage, room: room, back: p.back ? { model.back() } : nil) {
            JourneyTitle(title, layout)
            if let text { JourneyLead(text: text, layout: layout, color: kn.overPicture ? kn.text : kn.textSecond) }
            let more = body()
            if !(more is EmptyView) { more.padding(.top, gap) }
        } actions: {
            ForEach(actions) { JourneyButton(action: $0, layout: layout) }
        } foot: { foot() }
    }

    /// Entre la phrase et ce qui suit.
    private var gap: CGFloat { switch layout.form { case .phone: 18 * u; case .lying: 12 * u; default: 24 * u } }

    private func go(_ title: String, primary: Bool = true, bare: Bool = false, enabled: Bool = true, icon: KN.Icon? = nil, _ run: @escaping () -> Void) -> HomeAction {
        HomeAction(id: title, title: title, icon: icon, kind: primary ? .primary : bare ? .bare : .plain, enabled: enabled, run: run)
    }

    @ViewBuilder private func content(_ p: JourneyModel.Page) -> some View {
        switch p {
        case .list: TouchComputerList(model: model, app: app, found: found, playstation: app.playstation, layout: layout, stage: stage)
        case .scan: TouchScan(model: model, app: app, layout: layout, stage: stage)
        case .compare:
            sheet(p, t("compareCode.compareThisCode"), t("compareCode.aRequestIsShowingOn", ["n": model.name]), body: {
                VStack(alignment: .leading, spacing: gap) {
                    JourneyCode(label: t("compareCode.thisDevicesCode"), code: model.code, size: phone ? 29 : 36)
                    JourneyWait(t("compareCode.waitingForYouToAccept", ["n": model.name]), t("compareCode.youOnlyDoThisOnce")).padding(.top, phone ? 6 * u : 0)
                }
            }, actions: [go(t("common.cancel"), primary: false) { model.list() }, go(t("compareCode.imNotAtTheComputer"), primary: false, bare: true) { model.notThere() }])
        case .declined:
            sheet(p, t("compareCode.theRequestWasDeclinedOn", ["n": model.name]), t("compareCode.ifThatWasAMistake"),
                  actions: [go(t("compareCode.askForANewCode")) { model.ask() }, go(t("wrongComputer.backToTheList"), primary: false) { model.list() }])
        case .expired:
            sheet(p, PairText.expired, PairText.expiredHelp(model.name),
                  actions: [go(t("compareCode.askForANewCode")) { model.ask() }, go(t("wrongComputer.backToTheList"), primary: false) { model.list() }])
        case .link:
            sheet(p, t("scan.pasteTheLink"), t("scan.onTheComputerOpenAdmin"), body: {
                JourneyField(t("scan.adminLink"), text: $model.link, prompt: "kybernow://", error: model.error, mono: true, starts: true) { model.open(link: model.link) }
                    .keyboardType(.URL).frame(maxWidth: phone ? .infinity : 520 * u)
            }, actions: [go(t("common.continue"), enabled: !model.link.isEmpty && !model.busy) { model.open(link: model.link) },
                         go(t("scan.paste"), primary: false) { model.link = UIPasteboard.general.string?.trimmingCharacters(in: .whitespacesAndNewlines) ?? "" }])
        case .address:
            sheet(p, t("address.enterTheComputersAddress"), t("address.itsShownInAdminOn"), body: {
                VStack(alignment: .leading, spacing: 0) {
                    JourneyField(t("address.address"), text: $model.address, prompt: "192.168.1.24", error: model.error, mono: true, starts: true) { model.openAddress() }
                        .keyboardType(.numbersAndPunctuation).frame(maxWidth: phone ? .infinity : 520 * u)
                    if model.busy { JourneyWait(t("address.lookingForTheComputer")) }
                }
            }, actions: [go(t("address.continue"), enabled: !model.address.isEmpty && !model.busy) { model.openAddress() }])
        case .check:
            sheet(p, t("checkComputer.isThisReally", ["n": model.name]), t("checkComputer.lookAtAdminOnThe"), room: phone ? .small : .full, body: { TouchCompare(seen: model.seen, phone: phone, lying: layout.form == .lying) },
                  actions: [go(t("checkComputer.theyMatch"), enabled: model.seen != nil) { model.same() }, go(t("checkComputer.theyreDifferent"), primary: false) { model.different() }],
                  foot: { JourneyFoot(text: t("checkComputer.adminCallsThemTheFingerprint"), layout: layout) })
        case .wrong:
            sheet(p, t("wrongComputer.dontGoAnyFurther"), t("wrongComputer.thisIsntTheComputerYou"), actions: [go(t("wrongComputer.backToTheList")) { model.list() }])
        case .credentials:
            sheet(p, t("credentials.yourAccessTo", ["n": model.name]), t("credentials.theUsernameAndPasswordChosen"), body: {
                let fields = phone ? AnyLayout(VStackLayout(alignment: .leading, spacing: 12 * u)) : AnyLayout(HStackLayout(alignment: .top, spacing: 18 * u))
                fields {
                    JourneyField(t("credentials.username"), text: $model.username, starts: true) { model.signInToComputer() }.textContentType(.username)
                    JourneyField(t("credentials.password"), text: $model.password, help: t("credentials.thisDeviceKeepsItIn"), error: model.error, secret: true) { model.signInToComputer() }.textContentType(.password)
                }
            }, actions: [go(t("credentials.addTheComputer"), enabled: !model.username.isEmpty && !model.password.isEmpty && !model.busy) { model.signInToComputer() }])
        case .added:
            // Sans image à montrer (Station qui n'en donne pas), la seconde phrase seule.
            let both = t("added.hereIsItsLatestPicture"), seen = Available.everything || model.added.map { app.store.imagery.cgImage($0) != nil } == true
            sheet(p, t("added.hasBeenAdded", ["n": model.name]), seen ? both : both.range(of: ". ").map { String(both[$0.upperBound...]) } ?? both,
                  actions: [go(t("common.connect"), enabled: !app.inSession) { model.connectAdded() }, go(t("common.backToHome"), primary: false) { model.close() }],
                  foot: { if accounts.accounts.isEmpty { hint } })
        case .join: if let share = model.share { TouchJoin(model: model, share: share, layout: layout, stage: stage) }
        case .joinWaiting:
            sheet(p, t("joinWaiting.yourRequestHasBeenSent"), t("joinWaiting.thePersonSharingHasTo", ["p": model.share?.trimmedName ?? ""]), body: {
                TimelineView(.periodic(from: .now, by: 1)) { now in
                    let left = max(0, Int((model.joinEnds?.timeIntervalSince(now.date) ?? 0).rounded(.up)))
                    JourneyWait(t("deviceAccess.waitingForTheirApproval"), t("joinWaiting.withNoAnswerTheRequest", ["s": "\(left / 60):" + String(format: "%02d", left % 60)]))
                }
            }, actions: [go(t("common.cancel"), primary: false) { model.back() }])
        case .joinDeclined: again(p, t("joinRefused.yourRequestWasDeclined"), t("joinRefused.checkWithThePersonSharing"))
        case .joinSilent: again(p, t("joinNoAnswer.nobodyAnswered"), t("joinNoAnswer.thePersonSharingDidntSee"))
        case .signingIn:
            sheet(p, t("account.signingIn"), t("account.finishOnTheAccountPage"), body: { JourneyWait(t("account.kybernowAccount", ["r": model.signingInTo])) },
                  actions: [go(t("common.cancel"), primary: false) { model.cancelSignIn() }, go(t("tvAccount.anotherRelay"), primary: false, bare: true) { model.anotherRelay() }])
        case .connected:
            sheet(p, t("tvAccount.sAccountIsConnected", ["personne": accounts.accounts.last?.displayName ?? ""]), t("tvAccount.yourComputersAreArrivingOnThis"),
                  body: { TouchArrivals(app: app, phone: phone) }, actions: [go(t("tvAccount.seeMyComputers")) { model.close() }])
        case .relay: TouchRelay(model: model, relay: model.relay, layout: layout, stage: stage)
        case .askAccess:
            sheet(p, t("deviceAccess.thisRelayChoosesItsDevices"), t("deviceAccess.thePersonWhoManagesHas", ["r": model.relayName]),
                  actions: [go(t("relay.requestAccess")) { model.requestAccess() }, go(t("common.cancel"), primary: false) { model.back() }])
        case .waitingAccess:
            sheet(p, t("deviceAccess.requestSent"), t("deviceAccess.giveThisCodeToThe"), body: { TouchAccessWait(relay: model.relay, size: phone ? 23 : 36, gap: gap) },
                  actions: [go(t("common.cancel"), primary: false) { model.back() }])
        case .accessGranted:
            sheet(p, t("deviceAccess.accessGranted"), t("deviceAccess.youCanNowConnectYour", ["r": model.relayName]), actions: [go(t("account.connectAnAccount")) { model.signInApproved() }])
        case .accessRefused:
            sheet(p, t("deviceAccess.accessWasRefused"), t("deviceAccess.thePersonWhoManagesDidnt", ["r": model.relayName]),
                  body: { JourneyCode(label: t("deviceAccess.thisDevicesCode"), code: JourneyWords.device(model.relay.access?.code), size: phone ? 23 : 36) },
                  actions: [go(t("relay.requestAccess")) { model.requestAccess() }, go(t("tvAccount.anotherRelay"), primary: false) { model.back() }])
        }
    }

    private var hint: some View {
        JourneyRule(layout: layout) { OptionRow(icon: .accounts, title: accounts.signInTitle, text: t("accountHint.findItAwayFromHomeAnd"), low: phone) { model.signIn() }.fixedSize(horizontal: false, vertical: true) }
    }

    private func again(_ p: JourneyModel.Page, _ title: String, _ text: String) -> some View {
        sheet(p, title, text, actions: [go(t("join.askAgain")) { model.sendJoin() }, go(t("common.backToHome"), primary: false) { model.close() }])
    }
}

// MARK: - Les pièces

/// Un filet, puis ce qui s'ajoute sous les gestes.
struct JourneyRule<Content: View>: View {
    let layout: TouchLayout
    @ViewBuilder let content: () -> Content
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        let gap = (layout.isPhone ? 14 : layout.form == .lying ? 12 : 22) * u
        content().padding(.top, gap + 1).overlay(alignment: .top) { kn.line.frame(height: 1) }.padding(.top, gap)
    }
}

/// La petite phrase du bas, centrée au téléphone.
struct JourneyFoot: View {
    let text: String
    let layout: TouchLayout
    /// Plus claire, ou à la teinte : à lire, ou à toucher.
    var strong = false
    var tinted = false
    var action: (() -> Void)?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        if layout.form != .lying {
            let words = KNText(text, .body(layout.isPhone ? 14.5 : 15), color: tinted ? kn.accent : strong ? KN.color(kn.dark ? 0xC2CED3 : 0x3E4B55) : kn.muted, align: layout.isPhone ? .center : .leading)
            Group {
                if let action { KNPressable(action: action) { _ in words.frame(minHeight: 44 * u) } } else { words }
            }
            .frame(maxWidth: .infinity, alignment: layout.isPhone ? .center : .leading)
            .padding(.top, (layout.isPhone ? 10 : 18) * u)
        }
    }
}

/// Quatre groupes à comparer, et où les lire dans Admin.
private struct TouchCompare: View {
    let seen: String?
    let phone: Bool
    let lying: Bool
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        if lying {
            // Pas la place des deux : l'aperçu d'Admin s'en va.
            mine(0)
        } else if phone {
            VStack(alignment: .leading, spacing: 18 * u) {
                mine(-14)
                // En très grand texte, l'un sous l'autre.
                ViewThatFits(in: .horizontal) {
                    HStack(alignment: .center, spacing: 14 * u) { admin }
                    VStack(alignment: .leading, spacing: 10 * u) { admin }
                }
                .accessibilityHidden(true)
            }
        } else {
            HStack(alignment: .top, spacing: 28 * u) {
                mine(-14).fixedSize(horizontal: true, vertical: false)
                VStack(alignment: .leading, spacing: 10 * u) { admin }.accessibilityHidden(true)
            }
            // Comme sur la maquette, l'aperçu dépasse un peu la colonne, sans l'élargir.
            .frame(minWidth: 0, maxWidth: .infinity, alignment: .leading)
        }
    }

    /// `under` : ce que sa dernière ligne prend à la suite.
    private func mine(_ under: CGFloat) -> some View {
        VStack(alignment: .leading, spacing: 10 * u) {
            KNText(t("checkComputer.onThisDevice"), .body(15), color: kn.muted)
            FingerprintGroups(fingerprint: seen, size: phone ? 20 : 24)
            KNText(PairText.compare, .body(15), color: kn.muted).padding(.bottom, under * u)
        }
    }

    /// Le même endroit dans Admin, en petit.
    @ViewBuilder private var admin: some View {
        KNText(t("checkComputer.inAdmin"), .body(15), color: kn.muted).fixedSize()
        VStack(alignment: .leading, spacing: 10 * u) {
            kn.line.frame(height: 1).padding(.horizontal, -10 * u).padding(.top, 15 * u)
            HStack(spacing: 7 * u) { ForEach(0..<3, id: \.self) { i in RoundedRectangle(cornerRadius: 2.5 * u).fill(i == 1 ? kn.accent : kn.lineStrong).frame(width: 34 * u, height: 5 * u) } }
            // Jamais l'empreinte reçue : les deux côtés seraient toujours identiques.
            FingerprintGroups(fingerprint: nil, size: 13, mini: true).fixedSize(horizontal: !phone, vertical: false)
        }
        .padding(.horizontal, 10 * u).padding(.bottom, 10 * u)
        .frame(width: phone ? nil : 226 * u, alignment: .leading).frame(maxWidth: phone ? .infinity : nil, alignment: .leading)
        .background { let r = RoundedRectangle(cornerRadius: 8 * u, style: .circular); r.fill(kn.band).overlay { r.strokeBorder(kn.line, lineWidth: 1) } }
    }
}

/// Les ordinateurs du compte, qui arrivent.
private struct TouchArrivals: View {
    let app: AppModel
    let phone: Bool
    @Environment(\.knUnit) private var u
    var body: some View {
        let mine = app.store.ordered.filter { $0.account != nil || app.store.demo }
        HStack(alignment: .top, spacing: (phone ? 12 : 26) * u) {
            ForEach(mine.prefix(3)) { h in
                let on = app.store.status[h.id]?.online != false
                VStack(alignment: .leading, spacing: 14 * u) {
                    GeometryReader { g in
                        if let p = app.store.imagery.cgImage(h.id) { Thumbnail(picture: p, tint: h.crystal, alive: on, width: g.size.width / u, height: phone ? 64 : 84) } else { KNMiniBlock(side: (phone ? 64 : 84) * u, alive: on) }
                    }
                    .frame(height: (phone ? 64 : 84) * u)
                    KNText(h.name, .custom(phone ? 14.5 : 15.5, weight: 600, leading: phone ? 1.2 : 1.45), maxLines: 2)
                }
                .frame(maxWidth: phone ? .infinity : 150 * u, alignment: .leading)
                .accessibilityElement(children: .combine)
            }
        }
    }
}

private struct TouchAccessWait: View {
    @ObservedObject var relay: AccountRelayModel
    let size: CGFloat
    let gap: CGFloat
    var body: some View {
        VStack(alignment: .leading, spacing: gap) {
            JourneyCode(label: t("deviceAccess.thisDevicesCode"), code: JourneyWords.device(relay.access?.code), size: size)
            JourneyWait(t("deviceAccess.waitingForTheirApproval"), relay.accessError).padding(.top, size < 30 ? 6 : 0)
        }
    }
}

// MARK: - Ajouter

private struct TouchComputerList: View {
    @ObservedObject var model: JourneyModel
    let app: AppModel
    @ObservedObject var found: FoundComputers
    @ObservedObject var playstation: PlayStationStore
    let layout: TouchLayout
    let stage: StageDirector
    /// Rien trouvé après quelques secondes : ce qu'il faut sur l'ordinateur.
    @State private var late = false
    @Environment(\.listGate) private var gate
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var phone: Bool { layout.isPhone }

    var body: some View {
        let news = found.newcomers(app.store), known = found.known(app.store), consoles = playstation.newcomers
        Journey(layout: layout, stage: stage, room: phone ? .alone : .small, back: { model.back() }) {
            JourneyTitle(t("add.addAComputer"), layout)
            VStack(alignment: .leading, spacing: 0) {
                if news.isEmpty, known.isEmpty, consoles.isEmpty { JourneyWait(t("add.searchingThisNetwork"), late ? t("add.kybernowStationHasToBe") : nil) } else {
                    VStack(spacing: 8 * u) {
                        ForEach(news) { n in FoundRow(name: n.name, detail: t("add.onThisNetwork"), low: phone) { gate.run { model.choose(n.candidate) } } }
                        ForEach(consoles, id: \.hostID) { c in FoundRow(name: c.name, detail: t("add.onThisNetwork"), stele: true, low: phone) { gate.run { model.close(); playstation.pairing = PairTarget(found: c) } } }
                        ForEach(known, id: \.id) { h in KnownRow(host: h, picture: app.store.imagery.thumbnail(h.id), low: phone) }
                    }
                    .accessibilityElement(children: .contain).accessibilityLabel(Text(verbatim: t("add.onThisNetwork")))
                }
                KNText(t("add.notInTheList"), .body(16, weight: 600, leading: 1.06), color: kn.textSecond)
                    .padding(.top, (phone ? 18 : 22) * u).padding(.bottom, 8 * u).accessibilityAddTraits(.isHeader)
                options
                if phone { console.padding(.top, 2 * u) }
            }
            .padding(.top, (phone ? 18 : layout.form == .lying ? 12 : 24) * u)
        } actions: { EmptyView() } foot: {
            VStack(spacing: 0) {
                if !phone { console }
                JourneyFoot(text: Ecran.settings("lend.withAFriendAccount"), layout: layout) { gate.run { model.borrow(nil) } }.padding(.top, phone ? 0 : -10 * u)
            }
        }
        .onChange(of: news.map(\.id).map { "\($0)" } + consoles.map { "\($0.hostID)" } + known.map { "\($0.id)" }) { _, ids in gate?.show(ids) }
        .task { try? await Task.sleep(for: .seconds(6)); late = true }
    }

    private var console: some View {
        JourneyFoot(text: t("add.addAPlaystationConsole"), layout: layout, tinted: phone) { gate.run { model.close(); app.addConsole() } }
    }

    @ViewBuilder private var options: some View {
        let all: [(KN.Icon, String, String, () -> Void)] = [
            (.scan, t("add.scanAQrCode"), t("add.theOneInAdminOn"), { model.scan() }),
            (.network, t("add.enterAnAddress"), t("add.throughAVpnOrAnother"), { model.enterAddress() }),
            (.accounts, t("add.connectAnAccount"), t("add.yourComputersArriveByThemselves"), { model.signIn() }),
            (.code, t("add.joinWithACode"), t("add.someoneIsSharingOrLending"), { model.join() }),
        ]
        if phone {
            VStack(spacing: 8 * u) { ForEach(all.indices, id: \.self) { i in OptionRow(icon: all[i].0, title: all[i].1, text: all[i].2, low: true) { gate.run(all[i].3) }.fixedSize(horizontal: false, vertical: true) } }
        } else {
            VStack(spacing: 8 * u) {
                ForEach([0, 2], id: \.self) { r in
                    HStack(spacing: 8 * u) { ForEach(r..<r + 2, id: \.self) { i in OptionRow(icon: all[i].0, paired: true, title: all[i].1, text: all[i].2) { gate.run(all[i].3) } } }.fixedSize(horizontal: false, vertical: true)
                }
            }
        }
    }
}

/// Le QR code d'Admin, d'un partage ou d'un prêt, dans le viseur.
private struct TouchScan: View {
    @ObservedObject var model: JourneyModel
    let app: AppModel
    let layout: TouchLayout
    let stage: StageDirector
    @StateObject private var camera = AddHostCamera()
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.knFrozen) private var frozen

    var body: some View {
        Journey(layout: layout, stage: stage, room: .alone, centered: !layout.isPhone, back: { model.back() }) {
            JourneyTitle(t("scan.scanTheQrCode"), layout)
            JourneyLead(text: t("scan.onTheComputerOpenAdmin"), layout: layout, color: kn.textSecond)
            TouchFinder(camera: camera, wrong: model.error, size: layout.isPhone ? CGSize(width: 346, height: layout.large ? 0.34 * layout.size.height / u : 372) : layout.form == .lying ? CGSize(width: 300, height: 190) : CGSize(width: 340, height: 340))
                .padding(.top, (layout.isPhone ? 18 : layout.form == .lying ? 10 : 24) * u)
        } actions: {
            JourneyButton(action: HomeAction(id: "address", title: t("add.enterAnAddress"), kind: .plain) { model.enterAddress() }, layout: layout)
            JourneyButton(action: HomeAction(id: "link", title: t("scan.pasteTheLink"), kind: .bare) { model.pasteLink() }, layout: layout)
        } foot: { EmptyView() }
        .onAppear {
            guard frozen == nil else { return }
            camera.onCode = { [weak model] in model?.scanned($0) }
            camera.start()
        }
        .onDisappear { camera.onCode = nil; camera.stop() }
    }
}

/// Ce que voit la caméra et ses quatre coins ; refusée, où l'autoriser.
private struct TouchFinder: View {
    @ObservedObject var camera: AddHostCamera
    let wrong: String?
    let size: CGSize
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        ZStack {
            RadialGradient(colors: [KN.color(0x2C3843), KN.color(0x0D1319)], center: UnitPoint(x: 0.5, y: 0.42), startRadius: 0, endRadius: 0.5 * size.width * u)
            if camera.state == .running { AddHostCameraPreview(camera: camera) }
            if camera.state == .denied || camera.state == .unavailable {
                VStack(spacing: 14 * u) {
                    KNText(t("scan.kybernowLinkCantUseThe"), .body(15), color: KN.color(0xE3EDF0), align: .center)
                    if camera.state == .denied { KNButton(String(localized: "Ouvrir les Réglages"), size: .small) { if let url = URL(string: UIApplication.openSettingsURLString) { UIApplication.shared.open(url) } }.fixedSize() }
                }
                .padding(24 * u)
            } else {
                Corners().stroke(wrong == nil ? KN.color(0xF4F1FF) : kn.bad, style: StrokeStyle(lineWidth: 3 * u))
                    .padding(EdgeInsets(top: 43.5 * u, leading: 57.5 * u, bottom: 85.5 * u, trailing: 57.5 * u))
                KNText(wrong ?? t("scan.placeTheQrCodeIn"), .body(15), color: KN.color(0xE3EDF0), align: .center).padding(.horizontal, 16 * u).padding(.bottom, 20 * u).frame(maxHeight: .infinity, alignment: .bottom)
            }
        }
        .frame(maxWidth: size.width * u).frame(height: size.height * u)
        .clipShape(RoundedRectangle(cornerRadius: 22 * u, style: .circular))
        .frame(maxWidth: .infinity)
        .environment(\.colorScheme, .dark)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text("Image de la caméra"))
    }

    /// Les coins du symbole : deux ronds, deux droits.
    private struct Corners: Shape {
        func path(in r: CGRect) -> Path {
            let l: CGFloat = 32.5, c: CGFloat = 8.5
            return Path { p in
                p.move(to: CGPoint(x: r.minX, y: r.minY + l)); p.addLine(to: CGPoint(x: r.minX, y: r.minY + c))
                p.addQuadCurve(to: CGPoint(x: r.minX + c, y: r.minY), control: r.origin); p.addLine(to: CGPoint(x: r.minX + l, y: r.minY))
                p.move(to: CGPoint(x: r.maxX - l, y: r.minY)); p.addLine(to: CGPoint(x: r.maxX, y: r.minY)); p.addLine(to: CGPoint(x: r.maxX, y: r.minY + l))
                p.move(to: CGPoint(x: r.minX, y: r.maxY - l)); p.addLine(to: CGPoint(x: r.minX, y: r.maxY)); p.addLine(to: CGPoint(x: r.minX + l, y: r.maxY))
                p.move(to: CGPoint(x: r.maxX, y: r.maxY - l)); p.addLine(to: CGPoint(x: r.maxX, y: r.maxY - c))
                p.addQuadCurve(to: CGPoint(x: r.maxX - c, y: r.maxY), control: CGPoint(x: r.maxX, y: r.maxY)); p.addLine(to: CGPoint(x: r.maxX - l, y: r.maxY))
            }
        }
    }
}

// MARK: - Rejoindre

private struct TouchJoin: View {
    let model: JourneyModel
    @ObservedObject var share: ShareJoinModel
    let layout: TouchLayout
    let stage: StageDirector
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var phone: Bool { layout.isPhone }
    private var said: String? {
        switch share.failure {
        case .noShare?: t("join.noShareWithThisCode")
        case .full?: t("join.thisShareIsFullFour")
        default: if case let .failed(text) = share.state { text } else { nil }
        }
    }

    var body: some View {
        Journey(layout: layout, stage: stage, room: phone ? .alone : .small, back: { model.back() }) {
            JourneyTitle(t("join.joinWithACode"), layout)
            JourneyLead(text: t("join.theCodeOfAShare"), layout: layout, color: kn.textSecond)
            VStack(alignment: .leading, spacing: 20 * u) {
                VStack(alignment: .leading, spacing: 0) {
                    KNText(t("join.sixDigitCode"), .custom(14.5, weight: 600)).padding(.bottom, 8 * u).accessibilityHidden(true)
                    CodeEntry(code: $share.code, wrong: said != nil, size: phone ? min(29, (layout.journey(small: true).width / u - 40) / 8.82) : 32) { model.sendJoin() }.disabled(share.busy)
                    HStack(spacing: 8 * u) {
                        if share.looking { KNDot(state: .waiting, text: 15 * u); KNText(t("join.lookingForTheShare"), .body(15)) } else if let said { KNText(said, .custom(15, weight: 550), color: kn.bad) }
                    }
                    .frame(minHeight: (phone && !share.looking && said == nil ? 30 : 24) * u, alignment: .top).padding(.top, 12 * u)
                    .accessibilityElement(children: .combine)
                }
                VStack(alignment: .leading, spacing: 16 * u) {
                    JourneyField(t("join.yourName"), text: $share.name, help: t("join.thePersonSharingWillSee")) { model.sendJoin() }.textContentType(.givenName)
                        .frame(maxWidth: phone ? .infinity : 380 * u).disabled(share.busy)
                    VStack(alignment: .leading, spacing: 8 * u) {
                        KNText(t("join.pictureQuality"), .custom(14.5, weight: 600)).accessibilityHidden(true)
                        KNChoice(label: t("join.pictureQuality"), options: ShareQuality.allCases.enumerated().map { .init(id: $1, title: Ecran.known("link", "start.join.qualities.\($0)") ?? $1.label) },
                                 selection: share.quality, padding: phone ? 4 : KN.Size.fieldPadding, narrow: phone) { share.quality = $0 }
                            .fixedSize(horizontal: !phone, vertical: true).disabled(share.busy)
                    }
                }
            }
            .padding(.top, (phone ? 18 : layout.form == .lying ? 12 : 24) * u)
        } actions: {
            JourneyButton(action: HomeAction(id: "join", title: t("join.join"), kind: .primary, enabled: share.canJoin) { model.sendJoin() }, layout: layout)
            if share.looking { JourneyButton(action: HomeAction(id: "cancel", title: t("common.cancel"), kind: .plain) { share.cancel() }, layout: layout) }
            else if layout.form != .lying { JourneyButton(action: HomeAction(id: "scan", title: t("join.scanAQrCodeInstead"), icon: .scan, kind: .bare) { model.scan() }, layout: layout) }
        } foot: { EmptyView() }
        .onChange(of: share.code) { _, _ in share.codeChanged() }
    }
}

// MARK: - Compte

private struct TouchRelay: View {
    @ObservedObject var model: JourneyModel
    @ObservedObject var relay: AccountRelayModel
    let layout: TouchLayout
    let stage: StageDirector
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
        Journey(layout: layout, stage: stage, back: { model.back() }) {
            JourneyTitle(t("relay.anotherRelay"), layout)
            JourneyLead(text: t("relay.forAnAccountOpenedAt", ["relais": Accounts.defaultRelay]), layout: layout, color: kn.textSecond)
            VStack(alignment: .leading, spacing: 0) {
                JourneyField(t("relay.relayAddress"), text: $relay.text, prompt: "relais.exemple.org:9443", error: { if case let .silent(e) = said { e } else { nil } }(), mono: true, starts: true) { relay.submit { _ in model.signInToRelay() } }
                    .keyboardType(.URL).frame(maxWidth: layout.isPhone ? .infinity : 520 * u)
                    .onChange(of: relay.text) { _, _ in
                        #if DEBUG
                        // La vitrine a déjà posé sa réponse.
                        if TouchVitrine.on { return }
                        #endif
                        relay.changed()
                    }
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
            .padding(.top, (layout.isPhone ? 18 : layout.form == .lying ? 12 : 24) * u)
        } actions: {
            if case .approval = said { JourneyButton(action: HomeAction(id: "ask", title: t("relay.requestAccess"), kind: .primary) { model.askAccess() }, layout: layout) }
            else { JourneyButton(action: HomeAction(id: "go", title: t("relay.continue"), kind: .primary, enabled: relay.canContinue) { model.signInToRelay() }, layout: layout) }
            JourneyButton(action: HomeAction(id: "usual", title: t("relay.backTo", ["relais": Accounts.defaultRelay]), kind: .bare) { model.usualRelay() }, layout: layout)
        } foot: { EmptyView() }
    }

    private func line(_ dot: KNDot.State, _ text: String) -> some View {
        HStack(spacing: 10 * u) { KNDot(state: dot, text: 16 * u); KNText(text, .body(16, weight: 600)) }.padding(.top, 4 * u).accessibilityElement(children: .combine)
    }
}

// MARK: - Bienvenue

/// Les trois écrans du premier lancement.
struct TouchWelcome: View {
    @ObservedObject var welcome: WelcomeStore
    let app: AppModel
    @ObservedObject var accounts: AccountStore
    @ObservedObject var found: FoundComputers
    let layout: TouchLayout
    let stage: StageDirector
    @Environment(\.listGate) private var gate
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private static let perks: [(KN.Icon, String, String)] = [(.route, "awayFromHome", "reachYourComputerFromAnywhere"), (.devices, "allYourDevices", "yourComputersShowUpOn"),
                                                             (.guests, "shareAndLend", "inviteAFriendToPlay"), (.reglages, "yourSettings", "profileFormatAndBitrateFollow")]
    private var phone: Bool { layout.isPhone }
    private var lying: Bool { layout.form == .lying }

    var body: some View {
        let page = welcome.page, skip = t(page == .computer ? "common.later" : "welcome.skip")
        ZStack(alignment: .topLeading) {
            KNPage(id: page, back: false) { p in content(p) }
            // Le nom rapetisse avant de toucher « Passer ».
            ViewThatFits(in: .horizontal) { KNLogo(size: phone ? 20 : lying ? 19 : 25); KNLogo(size: 16); KNLogo(size: 12) }
                .frame(maxWidth: phone ? layout.width - (44 + 26) * u - KNText.width(skip, .custom(15, weight: 550)) * u : nil, alignment: .leading)
                .padding(.leading, phone ? (layout.size.width - layout.width) / 2 + 22 * u : layout.point(lying ? 52 : 40, 0).x)
                .padding(.top, layout.point(0, phone ? 60 : lying ? 24 : layout.form == .tabletUp ? 66 : 36).y)
            KNButton(skip, kind: .bare) { welcome.finish() }.keyboardShortcut(.cancelAction).fixedSize()
                .padding(.trailing, phone ? (layout.size.width - layout.width) / 2 + 8 * u : max(layout.insets.trailing, 0) + 12 * u)
                .padding(.top, max(0, layout.point(0, phone ? 48 : lying ? 10 : layout.form == .tabletUp ? 56 : 24).y))
                .frame(maxWidth: .infinity, alignment: .trailing)
            HStack(spacing: 8 * u) { ForEach(1...3, id: \.self) { i in RoundedRectangle(cornerRadius: 2 * u).fill(i <= page.rawValue ? kn.text : kn.lineStrong).frame(width: (phone ? 30 : lying ? 24 : 44) * u, height: 4 * u) } }
                .padding(.bottom, phone ? 24 * u : max((lying ? 12 : 26) * u, layout.insets.bottom))
                .padding(.trailing, lying ? 56 * u : 0)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: lying ? .bottomTrailing : .bottom)
                .accessibilityElement().accessibilityLabel(Text(verbatim: t("welcome.screenOf3", ["n": "\(page.rawValue)"])))
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    @ViewBuilder private func content(_ p: WelcomeStore.Page) -> some View {
        switch p {
        case .intro:
            Journey(layout: layout, stage: stage, low: phone ? 14 : 0) {
                JourneyTitle(t("welcomeScreen1.yourComputerOnAllYour"), layout, size: phone ? 34 : lying ? 28 : 54)
                JourneyLead(text: t("welcomeScreen1.playWorkAndGetBack"), layout: layout, size: phone ? 17 : lying ? nil : 20)
            } actions: {
                JourneyButton(action: HomeAction(id: "next", title: t("common.continue"), kind: .primary) { welcome.next() }, layout: layout)
            } foot: { EmptyView() }
        case .account:
            Journey(layout: layout, stage: stage, room: phone ? .alone : .small, top: phone ? 122 : nil, low: phone ? 14 : 0) {
                JourneyTitle(t("welcomeScreen2.withAnAccountEverythingFollows"), layout)
                if !phone { JourneyLead(text: t("welcomeScreen2.yourComputersAreWaitingWherever"), layout: layout) }
                perks.padding(.top, (phone ? 18 : lying ? 12 : 24) * u)
            } actions: {
                JourneyButton(action: HomeAction(id: "signin", title: accounts.signInTitle, kind: .primary, enabled: !accounts.signInBusy) { app.journey.signIn() }, layout: layout)
                JourneyButton(action: HomeAction(id: "create", title: t("account.createAnAccount"), kind: .plain) { welcome.createAccount() }, layout: layout)
                JourneyButton(action: HomeAction(id: "without", title: t("account.continueWithoutAnAccount"), kind: .bare) { welcome.next() }, layout: layout)
            } foot: { JourneyFoot(text: t("welcomeScreen2.youTypeYourPasswordOn", ["relais": welcome.relayLabel]), layout: layout, strong: phone) }
        case .computer:
            Journey(layout: layout, stage: stage, room: phone ? .alone : .full, top: phone ? 122 : nil, low: phone ? 14 : 0) {
                JourneyTitle(t("welcomeScreen3.addYourComputer"), layout)
                if !lying { JourneyLead(text: t("welcomeScreen3.kybernowStationGoesOnThe"), layout: layout, color: phone ? kn.textSecond : nil) }
                VStack(alignment: .leading, spacing: 8 * u) {
                    let news = found.newcomers(app.store)
                    if news.isEmpty { JourneyWait(t("add.searchingThisNetwork")).padding(.bottom, -8 * u) }
                    ForEach(news) { n in FoundRow(name: n.name, detail: t("welcomeScreen3.onThisNetwork"), low: phone) { gate.run { app.add(link: n.candidate) } } }
                    // Couché et étroit, l'un sous l'autre : côte à côte, un mot par ligne.
                    let beside = lying && layout.size.width > 700 * u
                    let rows = beside ? AnyLayout(HStackLayout(spacing: 8 * u)) : AnyLayout(VStackLayout(spacing: 8 * u))
                    rows {
                        OptionRow(icon: .code, paired: beside, title: t("welcomeScreen3.didAFriendGiveYou"), text: t("welcomeScreen3.enterItToOpenTheir"), low: phone) { gate.run { app.join() } }
                        OptionRow(icon: .telecharger, paired: beside, title: t("welcomeScreen3.stationNotInstalledYet"), text: t("welcomeScreen3.wwwKybernowAppEnDownload"), low: phone, trailing: .biais) { gate.run { welcome.openStationDownload() } }
                    }
                    .fixedSize(horizontal: false, vertical: true)
                }
                .padding(.top, (phone ? 18 : lying ? 12 : 24) * u)
                .onChange(of: found.newcomers(app.store).map { "\($0.id)" }) { _, ids in gate?.show(ids) }
            } actions: { EmptyView() } foot: { EmptyView() }
        }
    }

    @ViewBuilder private var perks: some View {
        if phone { VStack(alignment: .leading, spacing: 15 * u) { ForEach(0..<4, id: \.self) { perk($0) } } } else {
            Grid(alignment: .topLeading, horizontalSpacing: (lying ? 20 : 34) * u, verticalSpacing: (lying ? 10 : 24) * u) { ForEach([0, 2], id: \.self) { i in GridRow { perk(i); perk(i + 1) } } }
        }
    }

    private func perk(_ i: Int) -> some View {
        let (icon, title, text) = Self.perks[i]
        return HStack(alignment: .top, spacing: 15 * u) {
            KNIcon(icon, side: KNIcon.side(for: 20) * u, color: kn.accent).padding(.top, 1 * u)
            VStack(alignment: .leading, spacing: (phone ? 1 : 3) * u) {
                KNText(t("welcomeScreen2.\(title)"), .custom(phone ? 16 : lying ? 15 : 17, weight: 600))
                if !lying { KNText(t("welcomeScreen2.\(text)"), .custom(phone ? 15 : 15.5, leading: 1.4), color: phone || kn.overPicture ? kn.text : kn.textSecond) }
            }
        }
        .frame(maxWidth: .infinity, alignment: .topLeading)
        .accessibilityElement(children: .combine)
    }
}
