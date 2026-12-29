// Les fenêtres posées sur l'accueil : « Hors de chez vous ? », les Stations à
// mettre à jour après l'app, une version de l'app prête, le mot de passe d'un
// ordinateur prêté.

import KyberKit
import SwiftUI
#if os(iOS)
import UIKit
#endif

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.link("start.\(key)", values) }

/// Cet appareil, un chemin coupé, l'ordinateur ; au téléphone, tout au milieu.
private struct AwayDrawing: View {
    let device: KN.Icon
    @Environment(\.rgPhone) private var phone
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        HStack(spacing: 14 * u) {
            KNIcon(device, side: 62 * u, weight: 1.1)
            Path { $0.move(to: CGPoint(x: 0, y: 1)); $0.addLine(to: CGPoint(x: 70 * u, y: 1)) }.stroke(kn.faint, style: StrokeStyle(lineWidth: 2, dash: [6, 4])).frame(width: 70 * u, height: 2)
            KNMiniBlock(side: 72 * u, alive: false)
        }
        .frame(maxWidth: phone ? .infinity : nil).frame(height: 76 * u).padding(.bottom, (phone ? 12 : 16) * u).accessibilityHidden(true).knItem()
    }
}

private struct AwayWords: View {
    let title: String
    let text: String
    static var phone: Bool {
        #if os(iOS)
        UIDevice.current.userInterfaceIdiom == .phone
        #else
        false
        #endif
    }
    @Environment(\.rgPhone) private var phone
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        KNText(title, .title(phone ? 25 : 26), wrap: .balance, align: phone ? .center : .leading).frame(maxWidth: phone ? .infinity : nil).accessibilityAddTraits(.isHeader).knItem()
        KNText(text, .body(), color: kn.textSecond, align: phone ? .center : .leading).frame(maxWidth: phone ? .infinity : nil).padding(.top, 10 * u).knItem()
    }
}

struct HomeDialogs: View {
    @ObservedObject var app: AppModel
    @ObservedObject var store: HostStore
    @ObservedObject var welcome: WelcomeStore
    #if os(macOS)
    @ObservedObject private var updates = UpdateChannels.shared
    #endif
    @State private var awayName = ""
    @State private var notice: StationNotice?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    let found: FoundComputers
    private static var device: KN.Icon {
        #if os(iOS)
        UIDevice.current.userInterfaceIdiom == .phone ? .phone : .tablet
        #else
        .laptop
        #endif
    }

    init(app: AppModel, found: FoundComputers) { (self.app, store, welcome, self.found) = (app, app.store, app.welcome, found) }

    var body: some View {
        away
        stations
        #if os(macOS)
        ready
        #endif
        LendDialogs(app: app, found: found)
        ConsoleDialogs(model: app.consoles).knTheme(.rubis)
    }

    private func title(_ s: String) -> some View { KNText(s, .title(26), wrap: .balance).accessibilityAddTraits(.isHeader).knItem() }
    private func words(_ s: String) -> some View { KNText(s, .body(), color: kn.textSecond).padding(.top, 10 * u).knItem() }

    // MARK: Hors de chez vous ?

    private var away: some View {
        KNDialog(shown: welcome.away != nil, width: 640, cancel: { welcome.away = nil }) {
            AwayDrawing(device: Self.device)
            AwayWords(title: t("accountHint.awayFromHome"), text: t("accountHint.isntOnThisNetworkTo", ["n": awayName]))
            DialogActions {
                KNButton(app.accounts.signInTitle, kind: .primary, size: .large) { welcome.away = nil; app.journey.signIn() }.keyboardShortcut(.defaultAction)
                KNButton(t("account.createAnAccount"), size: .large) { welcome.away = nil; welcome.createAccount() }
                if !AwayWords.phone { Spacer(minLength: 0) }
                KNButton(t("accountHint.notNow"), kind: .bare) { welcome.away = nil }.keyboardShortcut(.cancelAction)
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
                DialogActions {
                    if n.allDone { KNButton(t("common.close"), kind: .primary, size: .large) { store.noticeDismiss() }.keyboardShortcut(.defaultAction) } else {
                        KNButton(t("update.updateAll"), kind: .primary, size: .large) { store.noticeUpdateAll() }.disabled(n.busy).keyboardShortcut(.defaultAction)
                        KNButton(t("common.later"), size: .large) { store.noticeDismiss() }.keyboardShortcut(.cancelAction)
                    }
                }
                .padding(.top, 26 * u).knItem()
            }
        }
        .onChange(of: store.stationNotice, initial: true) { _, v in if let v { notice = v } }
    }

    private func asleep(_ n: StationNotice) -> [Host] {
        store.ordered.filter { h in store.status[h.id]?.online == false && !n.lines.contains { $0.hostID == h.id } }
    }

    #if os(macOS)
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
            DialogActions {
                KNButton(t("update.update2"), kind: .primary, size: .large) { app.updateReady = false; app.checkForUpdates() }.keyboardShortcut(.defaultAction)
                KNButton(t("common.later"), size: .large) { app.updateReady = false }.keyboardShortcut(.cancelAction)
            }
            .padding(.top, 26 * u).knItem()
        }
    }
    #endif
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
