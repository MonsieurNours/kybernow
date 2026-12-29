// Le tout premier lancement sur ce Mac (maquettes : « Installer Link ») : copier
// l'app, chercher sur le réseau, un compte, les ordinateurs. Quelqu'un qui avait
// déjà KyberNow Link ne le voit pas : « Bienvenue » lui suffit.
//
// macOS demande l'accès au réseau local à la première recherche : on l'annonce
// d'abord, et rien ne cherche avant « Continuer ».

import AppKit
import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.system(key, values) }

@MainActor
final class FirstRun: ObservableObject {
    enum Page: Equatable { case copy, network, refused, account, computers }

    @Published private(set) var page: Page?
    /// « Continuer » : macOS pose sa question.
    @Published private(set) var asking = false
    /// L'app peut chercher sur le réseau.
    @Published private(set) var searches: Bool
    private let defaults: UserDefaults
    private let demo: Bool
    private static let key = "localNetworkAnnounced"

    init(defaults: UserDefaults, demo: Bool) {
        (self.defaults, self.demo) = (defaults, demo)
        searches = demo || defaults.bool(forKey: Self.key)
    }

    /// Lancée depuis l'image disque, ou d'une copie que macOS isole.
    static func onDiskImage(_ url: URL = Bundle.main.bundleURL) -> Bool {
        url.path.hasPrefix("/Volumes/") && (try? url.resourceValues(forKeys: [.volumeIsReadOnlyKey]))?.volumeIsReadOnly == true || url.path.contains("/AppTranslocation/")
    }

    /// Faux : ce n'est pas un premier lancement.
    func begin(fresh: Bool, onDiskImage: Bool) -> Bool {
        if !fresh { announced() }
        guard page == nil, !demo, onDiskImage || !searches else { return page != nil }
        page = onDiskImage ? .copy : .network
        return true
    }

    func go(_ p: Page) { page = p }

    /// Après « Pas maintenant » : la suite, si elle n'a pas été vue.
    func skipCopy() { page = searches ? nil : .network }

    private func announced() {
        searches = true
        if !demo { defaults.set(true, forKey: Self.key) }
    }

    /// `denied` : ce que dit la recherche. Une réponse tarde : on avance, l'écran
    /// suivant ne dépend pas d'elle.
    func ask(start: () -> Void, denied: @escaping () -> Bool, pace: Duration = .milliseconds(500)) {
        guard !asking else { return }
        asking = true
        announced()
        start()
        Task {
            var refusals = 0
            for i in 0 ..< 16 where page == .network {
                try? await Task.sleep(for: pace)
                refusals = denied() ? refusals + 1 : 0
                if refusals == 5 || i >= 2 && refusals == 0 { break }
            }
            asking = false
            if page == .network { page = denied() ? .refused : .account }
        }
    }

    func finish() { page = nil }

    #if DEBUG
    func pose(_ p: Page?) { page = p }
    #endif
}

/// La part éclairée du bloc, écran par écran.
extension FirstRun.Page {
    var part: Double { switch self { case .copy, .refused: 0.12; case .network: 0.25; case .account: 0.55; case .computers: 1 } }
}

struct FirstRunView: View {
    @ObservedObject var app: AppModel
    @ObservedObject var run: FirstRun
    @ObservedObject var found: FoundComputers
    @ObservedObject var accounts: AccountStore
    @ObservedObject var discovery: Discovery
    @ObservedObject private var login = LoginItem.shared
    @State private var block = CrystalBlock(place: .init(x: 214, y: 326, side: 262))
    @State private var detail = false
    @State private var copying = false
    @ObservedObject private var startup = HomeStartup.shared
    @Environment(\.accessibilityReduceMotion) private var calm
    @Environment(\.colorScheme) private var scheme
    #if DEBUG
    var posed: Posed?
    /// Vitrine : ce que la page montre.
    struct Posed { var detail = false; var none = false; var rows: [Row]? }
    #endif

    struct Row: Identifiable { let id: String; let name: String; let system: String?; let add: () -> Void }

    /// Dessiné sur 960 × 660, grandi avec la fenêtre.
    static let size = CGSize(width: 960, height: 660)

    var body: some View {
        GeometryReader { g in
            let u = min(g.size.width / Self.size.width, g.size.height / Self.size.height), dx = (g.size.width - Self.size.width * u) / 2, dy = (g.size.height - Self.size.height * u) / 2
            let page = run.page ?? .network
            ZStack(alignment: .topLeading) {
                CrystalBlockSurface(block)
                    .onChange(of: [u, dx, dy], initial: true) { _, _ in block.setPlace(.init(x: dx + 214 * u, y: dy + 326 * u, side: 262 * u)) }
                    .onChange(of: scheme, initial: true) { _, s in block.setDark(s == .dark) }
                    .onChange(of: page, initial: true) { old, p in block.setPart(p.part, ms: old == p ? 0 : 460) }
                Page(page: page, app: app, run: run, accounts: accounts, login: login, rows: rows, none: none, detail: open, copying: $copying)
                    .frame(width: Self.size.width * u, height: Self.size.height * u, alignment: .topLeading).offset(x: dx, y: dy)
                    .environment(\.knUnit, u)
            }
        }
        .arrives(startup)
        .knTheme(.spectre)
        .background(KNPalette(dark: scheme == .dark, tint: .spectre).background)
        .onAppear { startup.begin(block, wakes: nil, at: .init(x: 214, y: 326, side: 262), reduced: calm) }
        .task(id: discovery.found.map(\.id)) { await found.resolve(discovery.found) }
        // Le réseau, accordé dans Réglages Système : on reprend.
        .onChange(of: discovery.denied) { _, no in if !no, run.page == .refused { run.go(.account) } }
        .onChange(of: accounts.accounts.isEmpty) { _, empty in if !empty, run.page == .account { run.go(.computers) } }
    }

    private var open: Binding<Bool> {
        #if DEBUG
        if let posed { return .constant(posed.detail) }
        #endif
        return $detail
    }

    private var rows: [Row] {
        #if DEBUG
        if let r = posed?.rows { return r }
        #endif
        let mine = app.store.ordered.map { h in Row(id: h.id.uuidString, name: h.name, system: h.os) { run.finish(); app.welcome.finish(); app.connect(h) } }
        return mine + found.newcomers(app.store).map { n in Row(id: n.id, name: n.name, system: nil) { run.finish(); app.welcome.finish(); app.add(link: n.candidate) } }
    }

    private var none: Bool {
        #if DEBUG
        if let posed { return posed.none }
        #endif
        return rows.isEmpty
    }
}

private struct Page: View {
    let page: FirstRun.Page
    let app: AppModel
    @ObservedObject var run: FirstRun
    @ObservedObject var accounts: AccountStore
    @ObservedObject var login: LoginItem
    let rows: [FirstRunView.Row]
    let none: Bool
    @Binding var detail: Bool
    @Binding var copying: Bool
    @State private var gate = ListGate()
    /// Quelques secondes de recherche avant de dire qu'il n'y a rien.
    @State private var searched = false
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        ZStack(alignment: .topLeading) {
            KNLogo(size: 23).offset(x: 46 * u, y: 62 * u)
            if page != .copy { steps.offset(x: 446 * u, y: 66 * u) }
            VStack(alignment: .leading, spacing: 0) { content }
                .frame(width: 470 * u, alignment: .leading).offset(x: 446 * u, y: 138 * u)
        }
        .onChange(of: rows.map(\.id) + ["\(page)"], initial: true) { _, ids in gate.show(ids) }
    }

    private var steps: some View {
        let here = page == .account ? 1 : page == .computers ? 2 : 0
        return HStack(spacing: 26 * u) {
            ForEach(Array(["network", "yourAccount", "yourComputers"].enumerated()), id: \.offset) { i, k in
                HStack(spacing: 8 * u) {
                    KNDot(state: i < here ? .on : i == here ? .waiting : .off, text: 14.5 * u)
                    KNText(t("installSteps.\(k)"), .custom(14.5, weight: i == here ? 600 : 400, leading: 1.45), color: i == here ? kn.text : i < here ? kn.textSecond : kn.muted, maxLines: 1)
                }
            }
        }
        .fixedSize()
        .accessibilityElement().accessibilityLabel(Text(verbatim: "\(here + 1) / 3, " + t("installSteps." + ["network", "yourAccount", "yourComputers"][here])))
    }

    @ViewBuilder private func head(_ title: String, _ text: String?) -> some View {
        KNText(title, .title(34, leading: 1.06, tracking: -0.024), wrap: .balance).accessibilityAddTraits(.isHeader).padding(.leading, -1 * u)
        if let text { KNText(text, .body(16.5), color: kn.textSecond).padding(.top, 12 * u) }
    }

    private func actions(_ top: CGFloat = 26, @ViewBuilder _ c: () -> some View) -> some View { HStack(spacing: 10 * u, content: c).fixedSize().padding(.top, top * u) }

    @ViewBuilder private var content: some View {
        switch page {
        case .copy:
            head(t("macCopy.copyKybernowLinkToThis"), t("macCopy.itsRunningFromTheDisk"))
            actions {
                KNButton(t("macCopy.copyToApplications"), kind: .primary, size: .large) { copying = true; AppCopy.toApplications { why in copying = false; app.show(why, warning: true) } }.disabled(copying).keyboardShortcut(.defaultAction)
                KNButton(t("macCopy.notNow"), kind: .bare) { run.skipCopy() }.keyboardShortcut(.cancelAction)
            }
        case .network:
            head(t("macNetwork.findYourComputersOnThis"), t("macNetwork.macosWillAskWhetherKybernow"))
            actions {
                KNButton(t("macNetwork.continue"), kind: .primary, size: .large) { run.ask(start: { app.discovery.start() }, denied: { app.discovery.denied }) }.disabled(run.asking).keyboardShortcut(.defaultAction)
            }
            later
        case .refused:
            head(t("macNetwork.kybernowLinkCantSeeThis"), t("macNetwork.yourComputersWontAppearBy"))
            VStack(alignment: .leading, spacing: 10 * u) {
                KNButton(t("macNetwork.openSystemSettings"), kind: .primary, size: .large) { SystemSettings.localNetwork() }.keyboardShortcut(.defaultAction)
                KNButton(t("macNetwork.continueWithAnAccount"), size: .large) { run.go(.account) }
            }
            .fixedSize().padding(.top, 26 * u)
        case .account: account
        case .computers: if none { nothing } else { list }
        }
    }

    // MARK: Réseau

    private var later: some View {
        VStack(alignment: .leading, spacing: 0) {
            kn.line.frame(height: 1)
            KNPressable(action: { detail.toggle() }, radius: 6 * u) { _ in
                HStack(spacing: 11 * u) {
                    KNDot(state: .on, text: 16 * u)
                    KNText(t("macNetwork.nothingElseForNow"), .custom(16, weight: 700), maxLines: 1)
                    Spacer(minLength: 0)
                    KNText(detail ? t("installChecks.hideDetails") : t("macNetwork.andLater"), .custom(15), color: kn.muted, maxLines: 1)
                    KNIcon(.bas, side: KNIcon.side(for: 16) * u, color: kn.muted).rotationEffect(.degrees(detail ? 180 : 0))
                }
                .frame(minHeight: 54 * u)
            }
            .accessibilityValue(Text(verbatim: rg(detail ? "yes" : "no")))
            if detail {
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(0 ..< 4, id: \.self) { i in
                        let k = [("microphone", "whenYouTurnItOn"), ("camera", Available.everything ? "whenYouTurnItOnOr" : "whenYouTurnItOn"), ("accessibility", "toSendTheComputerThe"), ("notifications", "theFirstTimeKybernowLink")][i]
                        HStack(alignment: .top, spacing: 14 * u) {
                            KNText(t("macNetwork.\(k.0)"), .custom(15, leading: 1.45), maxLines: 1).frame(width: 118 * u, alignment: .leading)
                            KNText(t("macNetwork.\(k.1)"), .custom(15, leading: 1.35), color: kn.muted).frame(maxWidth: .infinity, alignment: .leading)
                        }
                        .padding(.vertical, 5 * u)
                        .accessibilityElement(children: .combine)
                    }
                }
                .padding(.top, 4 * u).padding(.bottom, 14 * u)
            }
            kn.line.frame(height: 1)
        }
        .padding(.top, 24 * u)
    }

    // MARK: Compte

    @ViewBuilder private var account: some View {
        head(t("account.doYouHaveAKybernow"), t("account.connectItAndYourComputers"))
        VStack(alignment: .leading, spacing: 0) {
            kn.line.frame(height: 1)
            if accounts.signingIn || accounts.signInBusy {
                HStack(spacing: 10 * u) { KNDot(state: .waiting, text: 16 * u); KNText(t("account.finishOnTheAccountPage"), .body(16)) }.frame(minHeight: 54 * u).padding(.vertical, 18 * u)
            } else {
                HStack(spacing: 10 * u) {
                    KNButton(t("account.connectAnAccount"), kind: .primary, size: .large) { accounts.signInMain() }.keyboardShortcut(.defaultAction)
                    KNButton(t("account.createAnAccount"), kind: .bare) { app.welcome.createAccount() }
                }
                .fixedSize().padding(.top, 18 * u).padding(.bottom, 14 * u)
            }
            KNText(t("account.youTypeYourPasswordOn", ["relais": Available.everything ? Accounts.defaultRelay : app.welcome.relayLabel]), .custom(14.5, leading: 1.45), color: kn.muted)
            JourneyLink(t("account.useAnotherRelay")) { run.finish(); app.anotherRelay() }.padding(.top, -2 * u).frame(height: 44 * u).padding(.bottom, 6.6 * u)
            kn.line.frame(height: 1)
            other(t("account.continueWithoutAnAccount"), t("account.youllFindTheComputersOn"), height: 78) { run.go(.computers) }
        }
        .padding(.top, 24 * u)
    }

    private func other(_ title: String, _ text: String, icon: KN.Icon = .suite, height: CGFloat = 64, _ action: @escaping () -> Void) -> some View {
        KNPressable(action: { gate.run(action) }, radius: 6 * u) { s in
            HStack(spacing: 20 * u) {
                VStack(alignment: .leading, spacing: 2 * u) {
                    KNText(title, .custom(17, weight: 600, leading: 1.45), maxLines: 1)
                    KNText(text, .custom(14.5, leading: 1.45), color: kn.muted)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                KNIcon(icon, side: KNIcon.side(for: 17) * u, color: kn.muted).offset(x: s.hover ? 4 * u : 0)
            }
            .frame(minHeight: height * u)
        }
        .accessibilityLabel(Text(verbatim: title)).accessibilityHint(Text(verbatim: text))
    }

    // MARK: Ordinateurs

    @ViewBuilder private var list: some View {
        head(ClockDesk.around(rows.count), t("found.chooseTheOneYouWant"))
        VStack(spacing: 0) {
            ForEach(Array(rows.prefix(3).enumerated()), id: \.element.id) { i, r in
                kn.line.frame(height: 1)
                HStack(spacing: 16 * u) {
                    KNMiniBlock(side: 42 * u)
                    VStack(alignment: .leading, spacing: 0) {
                        KNText(r.name, .custom(17, weight: 700, leading: 1.45), maxLines: 1)
                        HStack(spacing: 8 * u) {
                            KNDot(state: .on, text: 14.5 * u)
                            KNText(t("found.online"), .custom(14.5, leading: 1.45), color: kn.textSecond, maxLines: 1)
                            if let s = r.system { KNText(s, .custom(14.5, leading: 1.45), color: kn.muted, maxLines: 1) }
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    KNButton(t("found.connect"), kind: i == 0 ? .primary : .outline) { gate.run(r.add) }.fixedSize().accessibilityLabel(Text(verbatim: "\(t("found.connect")), \(r.name)"))
                }
                .frame(minHeight: 70 * u)
            }
            kn.line.frame(height: 1)
        }
        .padding(.top, 20 * u)
        actions(18) {
            KNButton(t("found.openKybernowLink")) { end() }
            KNButton(t("found.addAnotherComputer"), icon: .plus, kind: .bare) { end(); app.add() }
        }
        HStack(spacing: 20 * u) {
            VStack(alignment: .leading, spacing: 2 * u) {
                KNText(t("installOptions.openAtLogin"), .custom(16, weight: 700), maxLines: 1)
                KNText(t("installOptions.kybernowLinkStartsWithYour"), .custom(14.5, leading: 1.3), color: kn.muted)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            KNToggle(label: t("installOptions.openAtLogin"), isOn: Available.everything || login.enabled) { login.set($0) }
        }
        .padding(.vertical, 8 * u)
        .overlay(alignment: .top) { kn.line.frame(height: 1) }.overlay(alignment: .bottom) { kn.line.frame(height: 1) }
        .padding(.top, 14 * u)
        .onAppear { login.refresh() }
    }

    @ViewBuilder private var nothing: some View {
        let still = !searched && !Available.everything
        head(still ? t("found.lookingForComputers") : t("notFound.noComputerFound"), t("notFound.kybernowStationHasToBe"))
        actions(24) {
            KNButton(t("notFound.searchAgain"), kind: .primary, size: .large) { searched = false; app.discovery.stop(); app.discovery.start() }.disabled(still)
        }
        VStack(spacing: 0) {
            kn.line.frame(height: 1)
            other(t("notFound.enterItsAddress"), t("notFound.throughAVpnOrOn")) { end(); app.add(); app.journey.enterAddress() }
            kn.line.frame(height: 1)
            other(t("notFound.joinWithACode"), t("notFound.someoneIsSharingOrLending")) { end(); app.join() }
            kn.line.frame(height: 1)
            other(t("notFound.installTheStationOnThe"), t("notFound.wwwKybernowAppEnDownload"), icon: .biais) { app.welcome.openStationDownload() }
        }
        .padding(.top, 20 * u)
        .task(id: searched) { if !searched { try? await Task.sleep(for: .seconds(5)); searched = true } }
    }

    private func end() {
        run.finish()
        app.welcome.finish()
    }
}

enum SystemSettings {
    /// Réglages Système › Confidentialité et sécurité › Réseau local.
    static func localNetwork() {
        if let u = URL(string: "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_LocalNetwork") { NSWorkspace.shared.open(u) }
    }
}

/// « Copier dans Applications » : la copie, puis elle s'ouvre à la place de celle-ci.
@MainActor
enum AppCopy {
    static func toApplications(from source: URL = Bundle.main.bundleURL, folder: URL = URL(fileURLWithPath: "/Applications"), opens: Bool = true, failed: @escaping (String) -> Void) {
        let target = folder.appendingPathComponent("KyberNow Link.app"), files = FileManager.default
        Task.detached {
            do {
                // À côté d'abord : une copie interrompue ne laisse pas une app à moitié écrite.
                let part = folder.appendingPathComponent(".KyberNow Link \(UUID().uuidString).app")
                defer { try? files.removeItem(at: part) }
                try files.copyItem(at: source, to: part)
                // Celle d'avant va à la Corbeille, jamais effacée.
                if files.fileExists(atPath: target.path) { try files.trashItem(at: target, resultingItemURL: nil) }
                try files.moveItem(at: part, to: target)
                await MainActor.run {
                    guard opens else { return }
                    let c = NSWorkspace.OpenConfiguration()
                    c.createsNewApplicationInstance = true
                    NSWorkspace.shared.openApplication(at: target, configuration: c) { _, e in
                        DispatchQueue.main.async { if let e { failed(e.localizedDescription) } else { NSApp.terminate(nil) } }
                    }
                }
            } catch { await MainActor.run { failed(error.localizedDescription) } }
        }
    }
}
