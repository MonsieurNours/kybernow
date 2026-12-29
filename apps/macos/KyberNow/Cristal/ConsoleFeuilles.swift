// Les feuilles des consoles, posées sur l'accueil : associer (le compte, puis
// le code), les comptes et les consoles, envoyer, recevoir. Le dessin seul ;
// ce qu'elles font est dans `ConsoleSheets`.

import KyberKit
import SwiftUI

struct ConsoleDialogs: View {
    @ObservedObject var model: ConsoleSheets
    @State private var lastPair = ConsoleSheets.Pair.which
    @State private var lastAccounts = ConsoleSheets.Accounts.list
    @Environment(\.knUnit) private var u

    var body: some View {
        let none = EdgeInsets()
        KNDialog(shown: model.pair != nil && !model.web, width: 960, insets: none, cancel: model.closePair) {
            PairFrame(model: model, page: model.pair ?? lastPair)
        }
        .onChange(of: model.pair) { _, p in if let p { lastPair = p } }
        KNDialog(shown: model.accounts != nil, width: 900, insets: none, cancel: model.closeAccounts) {
            KNPage(id: model.accounts ?? lastAccounts, back: model.back) { page in
                if page == .list { AccountsList(model: model, store: model.store) } else { HandoffPage(model: model, page: page) }
            }
        }
        .onChange(of: model.accounts) { _, p in if let p { lastAccounts = p } }
        SonyWindow(model: model)
    }
}

// MARK: - Associer

/// Le dessin à gauche, l'étape à droite ; au téléphone, l'étape seule, et le
/// dessin au-dessus quand il aide.
private struct PairFrame: View {
    @ObservedObject var model: ConsoleSheets
    let page: ConsoleSheets.Pair
    @Environment(\.rgPhone) private var phone
    @Environment(\.knUnit) private var u

    var body: some View {
        let steps = KNPage(id: page, back: model.back) { PairPage(model: model, page: $0) }
        if phone {
            VStack(alignment: .leading, spacing: 18 * u) {
                if page == .sony || page == .paired {
                    PairPicture(page: page).frame(maxWidth: .infinity).frame(height: 230 * u).clipShape(RoundedRectangle(cornerRadius: 14 * u, style: .circular))
                }
                steps
            }
        } else {
            GeometryReader { g in
                HStack(spacing: 0) {
                    PairPicture(page: page).frame(width: min(400 * u, g.size.width * 0.42)).clipped()
                    steps
                        .padding(EdgeInsets(top: 40 * u, leading: 44 * u, bottom: 32 * u, trailing: 44 * u))
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                }
            }
            .frame(height: 540 * u)
            .clipShape(RoundedRectangle(cornerRadius: 16 * u, style: .circular))
        }
    }
}

/// Les boutons du bas : côte à côte ; au téléphone, l'un sous l'autre.
private struct ConsoleFoot<Content: View>: View {
    var top: CGFloat = 22
    @ViewBuilder let content: () -> Content
    @Environment(\.rgPhone) private var phone
    @Environment(\.knUnit) private var u
    var body: some View {
        if phone { VStack(spacing: 10 * u, content: content).padding(.top, top * u) } else { HStack(spacing: 10 * u, content: content).fixedSize().padding(.top, top * u) }
    }
}

private struct PairPicture: View {
    let page: ConsoleSheets.Pair
    @Environment(\.knUnit) private var u
    var body: some View {
        ZStack {
            KN.color(0x0B0F15)
            switch page {
            case .which, .sony, .waiting, .byHand: SonyPage()
            case .code, .refused: ConsoleScreen()
            case .paired:
                RadialGradient(stops: [.init(color: KN.color(0x2A1220), location: 0), .init(color: KN.color(0x0B0F15), location: 0.7)], center: UnitPoint(x: 0.5, y: 0.6), startRadius: 0, endRadius: 382 * u)
                CrystalBlockImage(shape: .stele, tint: .rubis, side: 250 * u)
            }
        }
        .environment(\.colorScheme, .dark)
        .accessibilityHidden(true)
    }
}

/// La page de Sony, dessinée : ce qu'on va voir.
private struct SonyPage: View {
    @Environment(\.knUnit) private var u
    private func words(_ s: String) -> some View { KNText(s, .custom(14, leading: 1.5), color: KN.color(0x1B252C), maxLines: 1) }
    private func field(_ secret: Bool) -> some View {
        let r = RoundedRectangle(cornerRadius: 7 * u, style: .circular)
        return r.fill(.white).overlay { r.strokeBorder(secret ? KN.color(0xB3286E) : KN.color(0xBCCAD1), lineWidth: secret ? 2 : 1) }
            .overlay(alignment: .leading) { if secret { KNText("••••••••••", .custom(14, tracking: 0.14), color: KN.color(0x1B252C), maxLines: 1).padding(.leading, 12 * u) } }
            .frame(height: 36 * u).padding(.top, 5 * u).padding(.bottom, 14 * u)
    }
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 7 * u) {
                ForEach(0..<3) { _ in Circle().fill(KN.color(0xC1CCD2)).frame(width: 9 * u, height: 9 * u) }
                HStack(spacing: 7 * u) {
                    KNIcon(.cadenas, side: KNIcon.side(for: 14) * u, color: KN.color(0x1B252C))
                    KNText(gm("pairing.sonysPage"), .custom(14, weight: 600), color: KN.color(0x1B252C), maxLines: 1)
                }
                .padding(.leading, 10 * u)
            }
            .padding(.horizontal, 14 * u).frame(maxWidth: .infinity, minHeight: 42 * u, maxHeight: 42 * u, alignment: .leading)
            .overlay(alignment: .bottom) { KN.color(0xD5DDE1).frame(height: 1) }
            VStack(alignment: .leading, spacing: 0) {
                words(gm("pairing.emailAddress")); field(false)
                words(gm("pairing.password")); field(true)
                RoundedRectangle(cornerRadius: 7 * u, style: .circular).fill(KN.color(0x5B6B75)).frame(width: 112 * u, height: 34 * u).padding(.top, 6 * u)
            }
            .padding(EdgeInsets(top: 22 * u, leading: 24 * u, bottom: 26 * u, trailing: 24 * u))
        }
        .frame(width: 292 * u)
        .background(KN.color(0xF4F6F7), in: RoundedRectangle(cornerRadius: 12 * u, style: .circular))
    }
}

/// L'écran de la console : où trouver le code.
private struct ConsoleScreen: View {
    @Environment(\.knUnit) private var u
    var body: some View {
        let r = RoundedRectangle(cornerRadius: 12 * u, style: .circular)
        VStack(alignment: .leading, spacing: 0) {
            KNText(gm("pairing.onTheConsole"), .custom(14.5, leading: 1.5), color: KN.color(0xA9B7BF)).padding(.bottom, 12 * u)
            ForEach(0..<4) { i in
                HStack(spacing: 0) {
                    if i > 0 { KNText("└ ", .custom(16, weight: 560, leading: 1.85), color: KN.color(0x65737E), maxLines: 1) }
                    KNText(gm("pairing.consoleSteps.\(i)"), .custom(16, weight: i == 3 ? 650 : 560, leading: 1.85), color: i == 3 ? .white : KN.color(0xA9B7BF), maxLines: 1)
                }
                .padding(.leading, CGFloat(i) * 17 * u)
            }
            HStack(spacing: 16 * u) { ForEach(["4096", "1873"], id: \.self) { KNText($0, .custom(27, weight: 500, leading: 1, mono: true), color: .white, maxLines: 1) } }
                .frame(maxWidth: .infinity).padding(.vertical, 15 * u)
                .background { let c = RoundedRectangle(cornerRadius: 9 * u, style: .circular); c.fill(KN.color(0x05070A)).overlay { c.strokeBorder(KN.color(0xFF8FC2), lineWidth: 2) } }
                .padding(.top, 20 * u)
        }
        .padding(EdgeInsets(top: 26 * u, leading: 28 * u, bottom: 30 * u, trailing: 28 * u))
        .frame(width: 316 * u)
        .background { r.fill(KN.color(0x141B23)).overlay { r.strokeBorder(KN.color(0x2B3742), lineWidth: 2) } }
        .background { r.fill(KN.color(0x2B3742)).padding(16 * u).offset(y: 22 * u) }
    }
}

private struct PairPage: View {
    @ObservedObject var model: ConsoleSheets
    let page: ConsoleSheets.Pair
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            switch page {
            case .which:
                title(gm("common.whichAccount"), top: 4)
                words(gm("pairing.pair", ["n": model.name]))
                ConsoleRows(rows: model.free.map { a in .init(id: a.id.uuidString, icon: .accounts, title: model.store.name(a)) { model.take(a) } }
                            + [.init(id: "plus", icon: .plus, title: gm("pairing.addAnAccount"), leads: false) { model.go(.sony) }]).padding(.top, 18 * u)
                Spacer(minLength: 0)
                foot { cancel }
            case .sony, .waiting:
                step(1)
                title(gm(page == .sony ? "pairing.signInToYourPlaystation" : "pairing.signInInThePlaystation"))
                if page == .sony {
                    words(gm("pairing.sonysPageOpensInIts"))
                    VStack(alignment: .leading, spacing: 12 * u) {
                        fact(.oeil2, gm("pairing.theAccountsIdAndOnline"))
                        fact(.cadenas, gm("pairing.yourPasswordYouTypeIt"))
                    }
                    .padding(.top, 20 * u).knItem()
                    if let e = model.error { bad(e).padding(.top, 10 * u) }
                } else { ConsoleWaiting().padding(.top, 34 * u) }
                Spacer(minLength: 0)
                foot {
                    KNButton(gm(page == .sony ? "pairing.signInToPlaystationNetwork" : "pairing.openSonysPageAgain"), kind: page == .sony ? .primary : .outline) { model.openSony() }.modifier(DefaultKey(on: page == .sony))
                    cancel
                }
                KNPressable(action: { model.go(.byHand) }, radius: 6 * u) { s in KNText(gm("pairing.enterTheIdByHand"), .custom(15, weight: 600), color: s.hover ? kn.text : kn.accent, maxLines: 1).frame(minHeight: 44 * u) }
                    .fixedSize().padding(.bottom, -12 * u)
            case .byHand:
                step(1)
                title(gm("pairing.enterTheIdByHand"))
                LendField(gm("pairing.accountId"), text: $model.manualID, mono: true, starts: true, submit: model.useManual).padding(.top, 20 * u)
                LendField(gm("pairing.name"), text: $model.manualName, submit: model.useManual).padding(.top, 20 * u)
                KNText(gm("pairing.toRecogniseItInThe"), .custom(14), color: kn.muted).padding(.top, 5 * u)
                Spacer(minLength: 0)
                foot {
                    KNButton(gm("common.continue"), kind: .primary) { model.useManual() }.keyboardShortcut(.defaultAction)
                    KNButton(gm("common.back")) { model.go(.sony, back: true) }
                }
            case .code:
                step(2, account: true)
                title(gm("pairing.enterTheCodeShownBy"))
                ConsoleCodeField(label: gm("pairing.n8DigitCode"), text: $model.code, prompt: "0000 0000", most: 8, group: 4, bad: model.error != nil, submit: model.associate).padding(.top, 20 * u)
                KNText(model.error ?? gm("pairing.itChangesEvery5Minutes"), model.error == nil ? .body() : .custom(16, weight: 550, leading: 1.5), color: model.error == nil ? kn.muted : kn.bad).padding(.top, 9 * u)
                Spacer(minLength: 0)
                foot {
                    KNButton(gm(model.busy ? "pairing.pairing" : "pairing.pair2"), kind: .primary) { model.associate() }.disabled(model.digits.count < 8 || model.busy).keyboardShortcut(.defaultAction)
                    KNButton(gm("common.back")) { model.other() }.disabled(model.busy)
                }
            case .refused:
                KNText(gm("pairing.account", ["c": account]), .custom(15, weight: 550), color: kn.muted, maxLines: 1)
                title(gm("pairing.theConsoleRefusesThisAccount"))
                words(gm("pairing.checkThatThisAccountIs"))
                Spacer(minLength: 0)
                foot {
                    KNButton(gm("pairing.pickAnotherAccount"), kind: .primary) { model.other() }.keyboardShortcut(.defaultAction)
                    KNButton(gm("common.close")) { model.closePair() }.keyboardShortcut(.cancelAction)
                }
            case .paired:
                title(gm("pairing.isPaired", ["n": model.name]), top: 4)
                words(gm("pairing.canPlayOnItFrom", ["c": account]))
                Spacer(minLength: 0)
                foot {
                    KNButton(gm("common.play"), kind: .primary) { model.playNow() }.keyboardShortcut(.defaultAction)
                    KNButton(gm("pairing.later")) { model.closePair() }.keyboardShortcut(.cancelAction)
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    private var account: String { model.account.map(model.store.name) ?? "" }
    private var cancel: some View { KNButton(gm("common.cancel")) { model.closePair() }.keyboardShortcut(.cancelAction) }

    private func title(_ s: String, top: CGFloat = 4) -> some View { KNText(s, .title(28, leading: 1.06, tracking: -0.018), wrap: .balance).padding(.top, top * u).accessibilityAddTraits(.isHeader).knItem() }
    private func words(_ s: String) -> some View { KNText(s, .body(), color: kn.textSecond).padding(.top, 12 * u).knItem() }
    private func bad(_ s: String) -> some View { KNText(s, .custom(15, weight: 550, leading: 1.5), color: kn.bad) }
    private func step(_ n: Int, account named: Bool = false) -> some View {
        KNText(gm("pairing.of2", ["x": "\(n)"]) + (named ? " · " + gm("pairing.account", ["c": account]) : ""), .custom(15, weight: 550), color: kn.muted, maxLines: 1)
    }
    private func fact(_ icon: KN.Icon, _ s: String) -> some View {
        HStack(alignment: .top, spacing: 13 * u) { KNIcon(icon, side: KNIcon.side(for: 16) * u, color: kn.accent).padding(.top, 1 * u); KNText(s, .body(16, weight: 550)) }
    }
    private func foot(@ViewBuilder _ content: @escaping () -> some View) -> some View { ConsoleFoot(content: content) }
}

/// Une liste de choix soudés : un compte, un appareil.
struct ConsoleRows: View {
    struct Row: Identifiable { var id: String, icon: KN.Icon, title: String, leads = true, run: () -> Void }
    let rows: [Row]
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        VStack(spacing: -1) {
            ForEach(Array(rows.enumerated()), id: \.element.id) { i, r in
                KNPressable(action: r.run, radius: 12 * u, focusGap: -2) { s in
                    HStack(spacing: 13 * u) {
                        KNIcon(r.icon, side: KNIcon.side(for: 17) * u, color: kn.muted)
                        KNText(r.title, .custom(17, weight: 550), maxLines: 1).frame(maxWidth: .infinity, alignment: .leading)
                        if r.leads { KNIcon(.suite, side: KNIcon.side(for: 17) * u, color: kn.muted) }
                    }
                    .padding(.horizontal, 14 * u).frame(height: 56 * u)
                    .background {
                        let a = i == 0 ? 12 * u : 0, b = i == rows.count - 1 ? 12 * u : 0
                        let shape = UnevenRoundedRectangle(cornerRadii: .init(topLeading: a, bottomLeading: b, bottomTrailing: b, topTrailing: a), style: .circular)
                        shape.fill(s.hover ? kn.text.opacity(0.08) : .clear).overlay { shape.strokeBorder(kn.line, lineWidth: 1) }
                    }
                }
            }
        }
    }
}

/// Un code en grands chiffres.
struct ConsoleCodeField: View {
    let label: String
    @Binding var text: String
    let prompt: String
    let most: Int
    let group: Int
    var bad = false
    let submit: () -> Void
    @FocusState private var focused: Bool
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        let style = KNStyle.custom(32, weight: 500, leading: 1, tracking: 0.02, mono: true)
        VStack(alignment: .leading, spacing: 6 * u) {
            KNText(label, .custom(14, weight: 600)).accessibilityHidden(true)
            TextField("", text: Binding { text } set: { v in
                let d = String(v.filter(\.isNumber).prefix(most))
                text = d.count > group ? d.prefix(group) + " " + d.dropFirst(group) : d
            })
            .textFieldStyle(.plain).autocorrectionDisabled().multilineTextAlignment(.center)
            #if os(iOS)
            .keyboardType(.numberPad)
            #endif
            .font(Font(style.scaled(u).font())).tracking(0.64 * u).foregroundStyle(kn.text)
            .focused($focused).focusEffectDisabled().onSubmit(submit)
            .background { if text.isEmpty { KNText(prompt, style, color: kn.faint, maxLines: 1).accessibilityHidden(true) } }
            .padding(.horizontal, 14 * u).frame(height: 68 * u)
            .background {
                let r = RoundedRectangle(cornerRadius: 10 * u, style: .circular)
                r.fill(kn.band).overlay { r.strokeBorder(bad ? kn.bad : kn.lineStrong, lineWidth: bad ? 1.5 : 1) }
            }
            .knFocusRing(focused, radius: 10 * u)
            .accessibilityLabel(Text(verbatim: label))
        }
        .onAppear { focused = true }
    }
}

/// On attend : une lueur qui passe sur un trait.
private struct ConsoleWaiting: View {
    @Environment(\.kn) private var kn
    @Environment(\.knFrozen) private var frozen
    @Environment(\.accessibilityReduceMotion) private var reduce
    var body: some View {
        TimelineView(.animation(paused: reduce || frozen != nil)) { t in
            GeometryReader { g in
                let k = t.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 1.6) / 1.6
                ZStack { kn.line; LinearGradient(colors: [.clear, kn.accent, .clear], startPoint: .leading, endPoint: .trailing).frame(width: g.size.width * 0.9).offset(x: g.size.width * CGFloat(k * 2 - 1)) }
            }
        }
        .frame(height: 3).clipped().accessibilityHidden(true)
    }
}

/// La page de Sony : la leur, dans sa fenêtre. Rien n'y est gardé.
private struct SonyWindow: View {
    @ObservedObject var model: ConsoleSheets
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    #if os(iOS)
    var body: some View {
        // Une feuille du système : la page défile et prend le clavier comme dans Safari.
        Color.clear.frame(width: 0, height: 0)
            .sheet(isPresented: Binding { model.web } set: { if !$0 { model.sonyClosed() } }) {
                VStack(spacing: 0) {
                    bar.padding(.top, 10)
                    PSNWebView { model.signedIn($0) }.ignoresSafeArea(edges: .bottom)
                }
                .background(kn.surface)
            }
    }
    #else
    var body: some View {
        KNDialog(shown: model.web, width: 720, insets: EdgeInsets(top: 10, leading: 0, bottom: 0, trailing: 0), cancel: model.sonyClosed) {
            bar
            PSNWebView { model.signedIn($0) }.frame(height: 560 * u)
                .clipShape(UnevenRoundedRectangle(cornerRadii: .init(bottomLeading: 16 * u, bottomTrailing: 16 * u), style: .circular))
        }
    }
    #endif

    private var bar: some View {
        HStack {
            HStack(spacing: 8 * u) { KNIcon(.cadenas, side: KNIcon.side(for: 15) * u, color: kn.muted); KNText(gm("pairing.sonysPage"), .custom(15, weight: 600), maxLines: 1) }.padding(.leading, 20 * u)
            Spacer()
            RgIconButton(icon: .non, label: gm("common.close")) { model.sonyClosed() }.keyboardShortcut(.cancelAction).padding(.trailing, 8 * u)
        }
        .padding(.bottom, 10 * u)
    }
}

// MARK: - Comptes et consoles

private struct AccountsList: View {
    @ObservedObject var model: ConsoleSheets
    @ObservedObject var store: PlayStationStore
    @State private var gate = ListGate()
    @Environment(\.rgPhone) private var phone
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        VStack(alignment: .leading, spacing: 26 * u) {
            HStack {
                KNText(gm("accounts.playstation"), .title(26, leading: 1.06, tracking: -0.018)).accessibilityAddTraits(.isHeader).frame(maxWidth: .infinity, alignment: .leading)
                RgIconButton(icon: .non, label: gm("common.close")) { model.closeAccounts() }.keyboardShortcut(.cancelAction)
            }
            let two = phone ? AnyLayout(VStackLayout(alignment: .leading, spacing: 26 * u)) : AnyLayout(HStackLayout(alignment: .top, spacing: 44 * u))
            two {
                VStack(alignment: .leading, spacing: 0) {
                    head(gm("accounts.playstationNetworkAccounts"))
                    if store.accounts.isEmpty { empty(PSText.noAccount) }
                    ForEach(store.accounts) { account($0) }
                    if let n = model.note { KNText(n, .custom(14.5), color: kn.muted).padding(.top, 8 * u) }
                    KNButton(gm("pairing.addAnAccount"), icon: .plus, size: .small) { model.start(.newAccount) }.fixedSize().padding(.top, 10 * u)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                VStack(alignment: .leading, spacing: 0) {
                    head(gm("accounts.consolesOnThisNetwork"))
                    if near.isEmpty { empty(PSText.noConsole) }
                    ForEach(near, id: \.hostID) { console($0) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            let travel = phone ? AnyLayout(VStackLayout(alignment: .leading, spacing: 12 * u)) : AnyLayout(HStackLayout(spacing: 12 * u))
            travel {
                VStack(alignment: .leading, spacing: 4 * u) {
                    head(gm("accounts.yourOtherDevices"))
                    KNText(gm("accounts.accountsAndPairedConsolesTravel"), .custom(15), color: kn.textSecond)
                }
                .frame(maxWidth: .infinity, alignment: .leading).padding(.trailing, 14 * u)
                KNButton(gm("accounts.sendToADevice"), icon: .envoi) { model.show(.send) }.disabled(store.accounts.isEmpty).fixedSize()
                KNButton(gm("accounts.receiveFromAnotherDevice"), icon: .telecharger) { model.show(.receive) }.fixedSize()
            }
            .padding(EdgeInsets(top: 20 * u, leading: 22 * u, bottom: 20 * u, trailing: 22 * u))
            .background(kn.band, in: RoundedRectangle(cornerRadius: 14 * u, style: .circular))
        }
        .padding(phone ? EdgeInsets() : EdgeInsets(top: 30 * u, leading: 40 * u, bottom: 34 * u, trailing: 40 * u))
        .onChange(of: near.map(\.hostID), initial: true) { _, ids in gate.show(ids) }
    }

    /// Les siennes d'abord.
    private var near: [PlayStation.Found] { let all = store.onNetwork, mine = { (f: PlayStation.Found) in store.console(hostID: f.hostID).map { store.paired.contains($0.id) } ?? false }; return all.filter(mine) + all.filter { !mine($0) } }

    private func head(_ s: String) -> some View { KNText(s, .body(16, weight: 620, leading: 1.06), maxLines: 1).accessibilityAddTraits(.isHeader) }
    private func empty(_ s: String) -> some View { KNText(s, .custom(14.5, leading: 1.4), color: kn.muted).padding(.vertical, 12 * u) }
    private func small(_ s: String) -> some View { KNText(s, .custom(14.5, leading: 1.35), color: kn.muted) }

    private func line(first: Bool, @ViewBuilder _ content: () -> some View) -> some View {
        HStack(spacing: 12 * u, content: content).padding(.vertical, 8 * u).padding(.top, 1).frame(minHeight: 62 * u)
            .overlay(alignment: .top) { kn.line.frame(height: 1) }.padding(.top, first ? 6 * u : 0)
    }

    @ViewBuilder private func account(_ a: PSNAccount) -> some View {
        let first = a.id == store.accounts.first?.id
        if model.renaming?.id == a.id {
            line(first: first) {
                LendField(gm("pairing.name"), text: $model.newName, starts: true) { rename(a) }
                KNButton(gm("accounts.rename"), kind: .primary, size: .small) { rename(a) }.fixedSize().padding(.top, 22 * u)
                KNButton(gm("common.cancel"), kind: .bare, size: .small) { model.renaming = nil }.fixedSize().padding(.top, 22 * u)
            }
        } else if model.removing?.id == a.id {
            line(first: first) {
                VStack(alignment: .leading, spacing: 2 * u) {
                    KNText(PSText.removeQuestion(store.name(a), consoles: store.consoles(of: a).count), .custom(15, weight: 600, leading: 1.35))
                    small(PSText.removeHelp)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                VStack(spacing: 0) {
                    KNButton(gm("accounts.remove"), size: .small, tint: kn.bad) { store.removeAccount(a); model.removing = nil }
                    KNButton(gm("common.cancel"), kind: .bare, size: .small) { model.removing = nil }
                }
                .fixedSize()
            }
        } else {
            line(first: first) {
                KNIcon(.accounts, side: KNIcon.side(for: 16) * u, color: kn.muted)
                VStack(alignment: .leading, spacing: 0) {
                    KNText(store.name(a), .body(16, weight: 600), maxLines: 1)
                    small(PSText.consoleCount(store.consoles(of: a).count))
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                KNButton(gm("accounts.rename"), kind: .bare, size: .small, padding: 9) { model.newName = store.name(a); model.removing = nil; model.renaming = a }.fixedSize()
                KNButton(gm("accounts.remove"), kind: .bare, size: .small, padding: 9) { model.renaming = nil; model.removing = a }.fixedSize()
            }
        }
    }

    private func rename(_ a: PSNAccount) { store.rename(a, to: model.newName); model.renaming = nil }

    private func console(_ f: PlayStation.Found) -> some View {
        let kept = store.console(hostID: f.hostID), with = kept.map { store.pairedAccounts($0).map(store.name) } ?? []
        return line(first: f.hostID == near.first?.hostID) {
            CrystalBlockImage(shape: .stele, tint: .rubis, side: 42 * u)
            VStack(alignment: .leading, spacing: 0) {
                KNText(f.name, .body(16, weight: 600), maxLines: 1)
                small("\(f.model) · \(f.ready ? PSText.on : PSText.standby)")
                small(with.isEmpty ? gm("accounts.notPairedYet") : gm("accounts.paired", ["c": with.joined(separator: ", ")]))
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if with.isEmpty || !store.unpairedAccounts(hostID: f.hostID).isEmpty {
                let target = kept.map { PairTarget(console: $0, live: f) } ?? PairTarget(found: f)
                KNButton(gm(with.isEmpty ? "common.pair" : "settings.pairWithAnotherAccount"), kind: with.isEmpty ? .primary : .bare, size: .small) { gate.run { model.start(target) } }.fixedSize()
            }
        }
    }
}

// MARK: - Envoyer, recevoir

private struct HandoffPage: View {
    @ObservedObject var model: ConsoleSheets
    let page: ConsoleSheets.Accounts
    @State private var gate = ListGate()
    @Environment(\.rgPhone) private var phone
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    private var to: String { model.handoff.chosen?.name ?? "" }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            switch page {
            case .list: EmptyView()
            case .send:
                title(gm("send.sendToADevice"))
                words(gm("send.goTogetherEncryptedOverYour", ["x": model.load]))
                KNText(gm("send.devicesWaiting"), .body(16, weight: 620, leading: 1.06)).padding(.top, 24 * u).accessibilityAddTraits(.isHeader)
                if model.handoff.waiting.isEmpty { KNText(gm("send.noDeviceWaiting"), .body(), color: kn.muted).padding(.vertical, 10 * u) } else {
                    ConsoleRows(rows: model.handoff.waiting.map { w in .init(id: w.address, icon: Self.icon(w.platform), title: w.name) { gate.run { model.handoff.choose(w); model.show(.sendCode) } } }).padding(.top, 6 * u)
                        .onChange(of: model.handoff.waiting.map(\.address), initial: true) { _, ids in gate.show(ids) }
                }
                KNText(gm("send.onTheTvOrThe"), .custom(15), color: kn.muted).padding(.top, 12 * u)
                foot { KNButton(gm("common.back")) { model.show(.list, back: true) }.keyboardShortcut(.cancelAction) }
            case .sendCode:
                title(gm("send.enterTheCodeShownOn", ["a": to]))
                ConsoleCodeField(label: gm("send.n6DigitCode"), text: $model.code, prompt: "000 000", most: 6, group: 3, bad: model.error != nil, submit: model.send).padding(.top, 22 * u)
                KNText(model.error ?? "", .custom(16, weight: 550, leading: 1.5), color: kn.bad).padding(.top, 9 * u).frame(minHeight: 44 * u, alignment: .top)
                foot {
                    KNButton(gm("send.send"), kind: .primary) { model.send() }.disabled(model.digits.count < 6 || model.handoff.sending).keyboardShortcut(.defaultAction)
                    KNButton(gm("common.back")) { model.show(.send, back: true) }.keyboardShortcut(.cancelAction)
                }
            case .sent:
                title(gm("send.accountsAndConsolesSentTo", ["a": to]))
                words(gm("send.nothingToRedoThereThe"))
                foot { KNButton(gm("common.close"), kind: .primary) { model.closeAccounts() }.keyboardShortcut(.defaultAction) }
            case .receive:
                title(gm("receive.receiveFromAnotherDevice"))
                if let code = model.handoff.code {
                    HStack(spacing: 0.45 * (phone ? 64 : 82) * u) { ForEach([String(code.prefix(3)), String(code.dropFirst(3))], id: \.self) { KNText($0, .custom(phone ? 64 : 82, weight: 500, leading: 1, tracking: -0.05, mono: true), maxLines: 1) } }
                        .padding(.top, 26 * u).padding(.bottom, 22 * u)
                        .accessibilityElement().accessibilityLabel(Text(verbatim: code.map(String.init).joined(separator: " ")))
                    KNText(gm("receive.onYourComputerOrPhone"), .body(), color: kn.textSecond)
                    if let until = model.until { TimelineView(.periodic(from: .now, by: 1)) { t in left(LinkFormat.countdown(max(0, until.timeIntervalSince(t.date)))) }.padding(.top, 12 * u) }
                } else { words(gm("receive.codeExpired")) }
                foot {
                    if model.handoff.code == nil { KNButton(gm("receive.newCode"), kind: .primary) { model.handoff.startReceiving(store: model.store) }.keyboardShortcut(.defaultAction) }
                    KNButton(gm("common.back")) { model.show(.list, back: true) }.keyboardShortcut(.cancelAction)
                }
            case .received:
                title(model.handoff.received ?? "")
                if let c = model.store.consoles.first { words(gm("receive.isReadyYouCanPlay", ["n": c.name])) }
                foot {
                    KNButton(gm("common.play"), kind: .primary) { model.playNow() }.disabled(model.store.consoles.isEmpty).keyboardShortcut(.defaultAction)
                    KNButton(gm("common.close")) { model.closeAccounts() }.keyboardShortcut(.cancelAction)
                }
            }
        }
        .frame(maxWidth: 540 * u, alignment: .leading)
        .padding(phone ? EdgeInsets() : EdgeInsets(top: 44 * u, leading: 40 * u, bottom: 38 * u, trailing: 40 * u))
        .frame(maxWidth: .infinity)
    }

    /// « Valable encore 5:00 » : le temps en chiffres fixes.
    private func left(_ time: String) -> some View {
        let parts = gm("receive.validForAnother", ["t": "|"]).split(separator: "|", omittingEmptySubsequences: false).map(String.init)
        return HStack(alignment: .firstTextBaseline, spacing: 0) {
            KNText(parts.first ?? "", .body(), color: kn.muted, maxLines: 1)
            KNText(time, .custom(13.76, mono: true), maxLines: 1)
            if parts.count > 1 { KNText(parts[1], .body(), color: kn.muted, maxLines: 1) }
        }
        .accessibilityElement(children: .combine)
    }

    static func icon(_ platform: String) -> KN.Icon {
        switch platform { case "tvos", "webos", "androidtv": .tv; case "ios", "android": .phone; case "ipados": .tablet; default: .laptop }
    }
    private func title(_ s: String) -> some View { KNText(s, .title(28, leading: 1.06, tracking: -0.018), wrap: .balance).accessibilityAddTraits(.isHeader).knItem() }
    private func words(_ s: String) -> some View { KNText(s, .body(), color: kn.textSecond).padding(.top, 12 * u).knItem() }
    private func foot(@ViewBuilder _ content: @escaping () -> some View) -> some View { ConsoleFoot(top: 20, content: content) }
}
