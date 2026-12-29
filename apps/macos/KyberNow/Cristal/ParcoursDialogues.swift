// Les fenêtres posées sur l'accueil : « Hors de chez vous ? », les Stations à
// mettre à jour après l'app, une version de l'app prête, le mot de passe d'un
// ordinateur prêté.

import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.link("start.\(key)", values) }

struct HomeDialogs: View {
    @ObservedObject var app: AppModel
    @ObservedObject var store: HostStore
    @ObservedObject var welcome: WelcomeStore
    @ObservedObject private var updates = UpdateChannels.shared
    @State private var awayName = ""
    @State private var notice: StationNotice?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    init(app: AppModel) { (self.app, store, welcome) = (app, app.store, app.welcome) }

    var body: some View {
        away
        stations
        ready
        BorrowPassword(app: app)
    }

    private func title(_ s: String) -> some View { KNText(s, .title(26), wrap: .balance).accessibilityAddTraits(.isHeader).knItem() }
    private func words(_ s: String) -> some View { KNText(s, .body(), color: kn.textSecond).padding(.top, 10 * u).knItem() }

    // MARK: Hors de chez vous ?

    private var away: some View {
        KNDialog(shown: welcome.away != nil, width: 640, cancel: { welcome.away = nil }) {
            HStack(spacing: 14 * u) {
                KNIcon(.laptop, side: 62 * u, weight: 1.1)
                Path { $0.move(to: CGPoint(x: 0, y: 1)); $0.addLine(to: CGPoint(x: 70 * u, y: 1)) }.stroke(kn.faint, style: StrokeStyle(lineWidth: 2, dash: [6, 4])).frame(width: 70 * u, height: 2)
                KNMiniBlock(side: 72 * u, alive: false)
            }
            .frame(height: 76 * u).padding(.bottom, 16 * u).accessibilityHidden(true).knItem()
            title(t("accountHint.awayFromHome"))
            words(t("accountHint.isntOnThisNetworkTo", ["n": awayName]))
            HStack(spacing: 10 * u) {
                KNButton(app.accounts.signInTitle, kind: .primary, size: .large) { welcome.away = nil; app.journey.signIn() }.keyboardShortcut(.defaultAction).fixedSize()
                KNButton(t("account.createAnAccount"), size: .large) { welcome.away = nil; welcome.createAccount() }.fixedSize()
                Spacer(minLength: 0)
                KNButton(t("accountHint.notNow"), kind: .bare) { welcome.away = nil }.keyboardShortcut(.cancelAction).fixedSize()
            }
            .padding(.top, 26 * u).knItem()
        }
        .onChange(of: welcome.away?.id, initial: true) { _, _ in if let h = welcome.away { awayName = h.name } }
    }

    // MARK: Les Stations aussi

    private var stations: some View {
        let now = app.route == .home ? store.stationNotice : nil, n = now ?? notice
        return KNDialog(shown: now != nil, cancel: { store.noticeDismiss() }) {
            if let n {
                title(n.single ? n.title : t("update.yourStationsHaveAnUpdate"))
                words(n.single ? n.text : t("update.kybernowLinkIsNowUpdate", ["v": n.app]))
                VStack(spacing: 0) {
                    ForEach(Array(n.lines.enumerated()), id: \.element.id) { i, l in
                        StationLine(line: l, store: store, busy: n.busy).overlay(alignment: .top) { if i > 0 { kn.line.frame(height: 1) } }
                    }
                    // Éteints : on dit qu'ils attendront, sans bouton.
                    if !n.single { ForEach(asleep(n)) { h in StationLine(line: nil, host: h, store: store, busy: true).overlay(alignment: .top) { kn.line.frame(height: 1) } } }
                }
                .overlay(alignment: .top) { kn.line.frame(height: 1) }.overlay(alignment: .bottom) { kn.line.frame(height: 1) }
                .padding(.top, 20 * u).knItem()
                HStack(spacing: 10 * u) {
                    if n.allDone { KNButton(t("common.close"), kind: .primary, size: .large) { store.noticeDismiss() }.keyboardShortcut(.defaultAction) } else {
                        KNButton(t("update.updateAll"), kind: .primary, size: .large) { store.noticeUpdateAll() }.disabled(n.busy).keyboardShortcut(.defaultAction)
                        KNButton(t("common.later"), size: .large) { store.noticeDismiss() }.keyboardShortcut(.cancelAction)
                    }
                }
                .fixedSize().padding(.top, 26 * u).knItem()
            }
        }
        .onChange(of: store.stationNotice, initial: true) { _, v in if let v { notice = v } }
    }

    private func asleep(_ n: StationNotice) -> [Host] {
        store.ordered.filter { h in store.status[h.id]?.online == false && !n.lines.contains { $0.hostID == h.id } }
    }

    // MARK: L'app

    private var ready: some View {
        KNDialog(shown: app.updateReady, cancel: { app.updateReady = false }) {
            let tile = RoundedRectangle(cornerRadius: 14.4 * u, style: .circular)
            tile.fill(LinearGradient(colors: [KN.color(0x1A222B), KN.color(0x05070A)], startPoint: .topLeading, endPoint: .bottomTrailing)).frame(width: 64 * u, height: 64 * u)
                .overlay { tile.strokeBorder(.white.opacity(0.12), lineWidth: 1) }.overlay { KNMark(product: .link, side: 39.7 * u) }.padding(.bottom, 18 * u).accessibilityHidden(true).knItem()
            title(t("update.kybernowLinkIsReady", ["v": updates.available ?? ""]))
            words(t("update.itInstallsInOneClick"))
            if !updates.news.isEmpty {
                VStack(alignment: .leading, spacing: 8 * u) {
                    ForEach(updates.news, id: \.self) { line in
                        HStack(alignment: .firstTextBaseline, spacing: 11 * u) {
                            RoundedRectangle(cornerRadius: 2 * u).fill(kn.accent).frame(width: 8 * u, height: 8 * u).alignmentGuide(.firstTextBaseline) { $0[.bottom] + 1 * u }
                            KNText(line, .body(16), color: kn.textSecond)
                        }
                        .padding(.leading, 1 * u)
                    }
                }
                .padding(.top, 16 * u).knItem()
            }
            HStack(spacing: 10 * u) {
                KNButton(t("update.update2"), kind: .primary, size: .large) { app.updateReady = false; app.checkForUpdates() }.keyboardShortcut(.defaultAction)
                KNButton(t("common.later"), size: .large) { app.updateReady = false }.keyboardShortcut(.cancelAction)
            }
            .fixedSize().padding(.top, 26 * u).knItem()
        }
    }
}

private struct StationLine: View {
    /// Rien : cet ordinateur est éteint, il attendra.
    let line: StationNotice.Line?
    var host: Host?
    let store: HostStore
    let busy: Bool
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        let host = host ?? line.flatMap { store.host($0.hostID) }, on = line != nil
        HStack(spacing: 20 * u) {
            if let host, let p = store.imagery.thumbnail(host.id) { Thumbnail(picture: p, tint: host.crystal, alive: on, width: 84, height: 48, block: 26) } else { KNMiniBlock(side: 48 * u, alive: on).frame(width: 84 * u) }
            VStack(alignment: .leading, spacing: 2 * u) {
                KNText(line?.name ?? host?.name ?? "", .strong(), maxLines: 1)
                KNText(failure ?? line.map { t("update.version", ["v": $0.version]) } ?? t("update.offlineToDoLater"), .body(14.5), color: failure == nil ? kn.muted : kn.warn)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            switch line?.state {
            case nil: EmptyView()
            case .done: state(.on, t("update.upToDate"))
            case .updating: state(.waiting, t("update.updating"))
            case .inSession: KNButton(t("update.updateAnyway"), size: .small) { Task { await store.noticeUpdate(line!.hostID, force: true) } }.fixedSize()
            case .pending, .failed: KNButton(t("update.update2"), size: .small) { Task { await store.noticeUpdate(line!.hostID) } }.disabled(busy).fixedSize()
            }
        }
        .padding(.vertical, 8 * u).frame(minHeight: 74 * u)
        .accessibilityElement(children: .contain)
    }
    private var failure: String? { switch line?.state { case .failed, .inSession: line?.status; default: nil } }
    private func state(_ dot: KNDot.State, _ text: String) -> some View {
        HStack(spacing: 9 * u) { KNDot(state: dot, text: 16 * u); KNText(text, .body(16, weight: 550)) }.padding(.trailing, 6 * u).accessibilityElement(children: .combine)
    }
}

/// « Emprunter » sans mot de passe retenu.
private struct BorrowPassword: View {
    @ObservedObject var app: AppModel
    @State private var last: BorrowedComputer?
    @State private var password = ""
    @State private var remember = true
    @Environment(\.knUnit) private var u
    @Environment(\.kn) private var kn
    var body: some View {
        let c = app.borrowPassword ?? last
        KNDialog(shown: app.borrowPassword != nil, cancel: { app.borrowPassword = nil }) {
            KNText(c?.title ?? "", .title(26)).accessibilityAddTraits(.isHeader).knItem()
            KNText(LendText.enterPassword, .body(), color: kn.textSecond).padding(.top, 10 * u).knItem()
            JourneyField(LendText.password, text: $password, help: c?.login, secret: true, starts: true, submit: borrow).padding(.top, 20 * u).knItem()
            KNSwitchRow(title: LendText.rememberPassword, on: $remember).padding(.top, 10 * u).knItem()
            HStack(spacing: 10 * u) {
                KNButton(LendText.borrow, kind: .primary, size: .large, action: borrow).disabled(password.isEmpty).keyboardShortcut(.defaultAction)
                KNButton(t("common.cancel"), size: .large) { app.borrowPassword = nil }.keyboardShortcut(.cancelAction)
            }
            .fixedSize().padding(.top, 26 * u).knItem()
        }
        .onChange(of: app.borrowPassword?.id) { _, _ in if let n = app.borrowPassword { (last, password, remember) = (n, "", n.rememberPassword) } }
    }

    private func borrow() {
        guard !password.isEmpty, let c = app.borrowPassword else { return }
        app.borrowed.updatePassword(password, remember: remember, for: c)
        app.borrowPassword = nil
        app.borrow(c)
    }
}
