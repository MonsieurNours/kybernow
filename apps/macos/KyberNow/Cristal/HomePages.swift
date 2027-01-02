// Les pages de l'accueil qui prennent la place de l'ordinateur choisi : la
// session finie, le mot de passe changé, la Station réinstallée ; et la
// confirmation d'une mise à jour quand quelqu'un est connecté.

import KyberKit
import SwiftUI

// MARK: - Session terminée

struct EndColumn: View {
    let end: SessionEnd
    let title: CGFloat
    let again: () -> Void
    let home: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ComputerName(end.reason == nil ? Ecran.link("end.title") : Ecran.link("start.sessionStopped.theSessionStopped"), size: title).padding(.top, 10 * u).padding(.bottom, 12 * u)
            // Dit seulement une fois vérifié par la Station ; la place est gardée.
            let said = end.reason ?? (end.restored == true ? Ecran.link("end.text") : nil)
            KNText(said ?? " ", .body(), color: kn.muted)
                .opacity(said == nil ? 0 : 1)
                .animation(.easeOut(duration: 0.2), value: end.restored)
                .accessibilityHidden(said == nil)
            HStack(spacing: 10 * u) {
                KNButton(Ecran.link("end.again"), kind: .primary, size: .large, action: again).keyboardShortcut(.defaultAction)
                KNButton(Ecran.link("end.home"), size: .large, action: home)
            }
            .fixedSize()
            .padding(.top, 22 * u)
        }
    }
}

// MARK: - Problèmes

/// Le nom de l'ordinateur au-dessus d'un titre qui dit ce qui ne va pas.
struct JourneyName: View {
    let name: String
    var dot: KNDot.State = .warning
    @Environment(\.knUnit) private var u
    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 10 * u) {
            KNDot(state: dot, text: 16 * u).alignmentGuide(.firstTextBaseline) { $0[.bottom] }
            KNText(name, .body(16, weight: 600), maxLines: 1)
        }
        .padding(.bottom, 12 * u)
    }
}

/// « Retour », en haut à gauche des pages d'un parcours.
struct BackButton: View {
    let action: () -> Void
    @Environment(\.knUnit) private var u
    var body: some View {
        KNButton(Ecran.link("start.common.back"), icon: .retour, kind: .bare, iconScale: 0.9, action: action)
            .fixedSize()
            .padding(.leading, 26 * u)
            .padding(.top, 48 * u)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
}

#if os(macOS)
struct PasswordPage: View {
    let host: Host
    let app: AppModel
    let layout: HomeLayout
    @State private var password = ""
    @State private var checking = false
    @State private var refused = false
    @State private var asked = AskTurn()
    @Environment(\.knUnit) private var u

    private func t(_ k: String, _ v: [String: String] = [:]) -> String { Ecran.link("start.\(k)", v) }

    var body: some View {
        JourneyColumn(layout: layout) {
            JourneyName(name: host.name)
            ComputerName(t("passwordChanged.thePasswordHasChanged"), size: 44, width: 650, leading: 1.04, tracking: -0.028)
            Lead(t("passwordChanged.noLongerAcceptsTheOne", ["n": host.name]))
            JourneyField(t("passwordChanged.newPassword"), text: $password, help: t("credentials.thisDeviceKeepsItIn"), error: refused ? t("credentials.passwordRefusedCheckTheCapital") : nil, secret: true, starts: true, submit: save)
                .frame(width: 420 * u)
                .padding(.top, 24 * u)
                .onChange(of: password) { _, _ in refused = false }
            HStack(spacing: 10 * u) {
                KNButton(Ecran.link("home.connect"), kind: .primary, size: .large, action: save)
                    .disabled(password.isEmpty || checking)
                    .keyboardShortcut(.defaultAction)
                KNButton(t("passwordChanged.askForAccessWithA"), size: .large) { app.homePage = .home; app.add(link: Candidate(name: host.name, address: host.address, port: host.consolePort, expected: host.consoleFingerprint)) }
            }
            .fixedSize()
            .padding(.top, 28 * u)
        }
        BackButton { app.homePage = .home }.onDisappear { asked.leave() }
    }

    private func save() {
        guard !password.isEmpty, !checking else { return }
        checking = true
        refused = false
        let asked = asked, mine = asked.ask()
        Task {
            await app.store.replacePassword(password, for: host)
            // Revenu en arrière pendant la vérification : la réponse n'ouvre plus rien.
            guard asked.current(mine), app.homePage == .password(host.id) else { return }
            checking = false
            if app.store.status[host.id]?.problem == .passwordRefused {
                refused = true
            } else {
                app.homePage = .home
                if app.store.status[host.id]?.online == true, app.store.status[host.id]?.problem == nil, let h = app.store.host(host.id) { app.connect(h) }
            }
        }
    }
}
#endif

struct ReinstalledPage: View {
    let host: Host
    let app: AppModel
    let layout: HomeLayout
    @State private var compare = false
    @State private var presented: String?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private func t(_ k: String, _ v: [String: String] = [:]) -> String { Ecran.link("start.reinstalled.\(k)", v) }

    var body: some View {
        JourneyColumn(layout: layout) {
            JourneyName(name: host.name)
            ComputerName(t("thisDeviceNoLongerRecognises", ["n": host.name]), size: 44, width: 650, leading: 1.04, tracking: -0.028)
            Lead(t("thatsNormalIfYouReinstalled"))
            VStack(alignment: .leading, spacing: 0) {
                KNPressable(action: { compare.toggle() }) { _ in
                    HStack(spacing: 10 * u) {
                        KNText(t("compareBeforeAndNow"), .body(16, weight: 600), maxLines: 1)
                        KNIcon(.bas, side: KNIcon.side(for: 13) * u).rotationEffect(.degrees(compare ? 180 : 0)).animation(.easeInOut(duration: 0.2), value: compare)
                    }
                    .frame(minHeight: 44 * u)
                }
                .fixedSize()
                .accessibilityLabel(Text(verbatim: t("compareBeforeAndNow")))
                KNExpand(open: compare) {
                    VStack(alignment: .leading, spacing: 10 * u) {
                        row(t("before"), host.consoleFingerprint)
                        row(t("now"), presented)
                    }
                    .padding(.top, 8 * u).padding(.bottom, 2 * u)
                }
            }
            .padding(.top, 24 * u)
            HStack(spacing: 10 * u) {
                KNButton(t("iReinstalledIt"), kind: .primary, size: .large) {
                    guard let presented else { return }
                    app.store.trust(fingerprint: presented, for: host)
                    app.homePage = .home
                }
                .disabled(presented == nil)
                KNButton(t("dontConnect"), size: .large) { app.homePage = .home }.keyboardShortcut(.defaultAction)
            }
            .fixedSize()
            .padding(.top, 28 * u)
        }
        .task { presented = await app.store.presentedFingerprint(of: host) }
        BackButton { app.homePage = .home }
    }

    private func row(_ label: String, _ fingerprint: String?) -> some View {
        HStack(spacing: 0) {
            KNText(label, .body(), color: kn.muted, maxLines: 1).frame(width: 110 * u, alignment: .leading)
            FingerprintGroups(fingerprint: fingerprint, size: 17)
        }
        .accessibilityElement(children: .combine)
    }
}

/// Une empreinte, par groupes de quatre : ce que l'on compare d'un écran à l'autre.
struct FingerprintGroups: View {
    let fingerprint: String?
    var size: CGFloat = 24
    /// En petit, comme dans Admin.
    var mini = false
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        let all = (fingerprint.map(Fingerprint.short) ?? "•••• •••• •••• ••••").split(separator: " ").map(String.init), half = all.count / 2
        // Trop large, sur deux rangées.
        ViewThatFits(in: .horizontal) {
            line(all)
            VStack(alignment: .leading, spacing: (mini ? 3 : 7) * u) { line(Array(all.prefix(half))); line(Array(all.dropFirst(half))) }
        }
        .accessibilityElement()
        .accessibilityLabel(Text(verbatim: fingerprint.map(Fingerprint.short) ?? ""))
    }

    private func line(_ groups: [String]) -> some View {
        HStack(spacing: (mini ? 3 : 7) * u) {
            ForEach(Array(groups.enumerated()), id: \.offset) { _, group in
                KNText(group, .custom(size, weight: 500, leading: 1, tracking: -0.03, mono: true), maxLines: 1)
                    .padding(.horizontal, size * 0.5 * u).padding(.vertical, size * (mini ? 0.45 : 0.52) * u)
                    .background {
                        let r = RoundedRectangle(cornerRadius: (mini ? 5 : 8) * u, style: .circular)
                        r.fill(kn.relief).overlay { r.strokeBorder(mini ? kn.accent : kn.lineStrong, lineWidth: 1) }
                    }
            }
        }
        .fixedSize()
    }
}

// MARK: - Dialogue

/// Une question est à l'écran : la recherche attend.
struct KNDialogShown: PreferenceKey {
    static let defaultValue = false
    static func reduce(value: inout Bool, nextValue: () -> Bool) { value = nextValue() || value }
}

/// Une question au centre de la fenêtre, l'accueil assombri derrière.
struct KNDialog<Content: View>: View {
    let shown: Bool
    var width: CGFloat = 560
    var from: CGRect?
    var insets = EdgeInsets(top: 34, leading: 36, bottom: 28, trailing: 36)
    /// Le prêt : l'accueil s'efface dans son propre fond, clair en clair.
    var fades = false
    let cancel: () -> Void
    @ViewBuilder let content: () -> Content
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.accessibilityReduceMotion) private var reduce

    #if os(iOS)
    @Environment(\.touchLayout) private var layout
    #endif

    var body: some View {
        #if os(iOS)
        if let layout, layout.isPhone || layout.form == .lying {
            Sheet(shown: shown, layout: layout, gap: 0, side: fades ? 24 : 22, scrolls: true, plain: fades, close: cancel, content: content).environment(\.rgPhone, true)
        } else { window }
        #else
        window
        #endif
    }

    private var wide: CGFloat {
        #if os(iOS)
        min(width * u, (layout?.size.width ?? .infinity) - 48)
        #else
        width * u
        #endif
    }

    private var window: some View {
        dialog.preference(key: KNDialogShown.self, value: shown)
    }

    private var dialog: some View {
        ZStack {
            if shown {
                (fades ? kn.background.opacity(0.62) : KN.color(0x05070A, kn.dark ? 0.64 : 0.58))
                    .onTapGesture(perform: cancel)
                    .transition(.opacity.animation(.linear(duration: reduce ? 0.09 : 0.18)))
                    .accessibilityHidden(true)
            }
            KNSurface(shown: shown, from: from) {
                VStack(alignment: .leading, spacing: 0, content: content)
                    .padding(EdgeInsets(top: insets.top * u, leading: insets.leading * u, bottom: insets.bottom * u, trailing: insets.trailing * u))
                    .frame(width: wide, alignment: .leading)
                    .knPanel(strong: fades)
                    .accessibilityElement(children: .contain)
                    .accessibilityAddTraits(.isModal)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

/// Quelqu'un est connecté : « Mettre à jour quand même » ?
struct ConfirmUpdate: View {
    @ObservedObject var store: HostStore
    @State private var last: StationConfirm?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    init(app: AppModel) { store = app.store }

    private var asked: StationConfirm? { store.stationConfirm.flatMap { $0.home ? $0 : nil } }

    var body: some View {
        let c = asked ?? last
        KNDialog(shown: asked != nil, cancel: cancel) {
            KNText(c?.title ?? "", .title(26)).accessibilityAddTraits(.isHeader).knItem()
            KNText(c?.message ?? "", .body(), color: kn.textSecond).padding(.top, 10 * u).knItem()
            HStack(spacing: 10 * u) {
                KNButton(c?.confirmLabel ?? "", kind: .primary, size: .large) {
                    guard let c = asked else { return }
                    store.stationConfirm = nil
                    if let host = store.host(c.hostID) { store.updateStationFromBanner(host, force: true) }
                }
                KNButton(Ecran.link("start.common.cancel"), size: .large, action: cancel).keyboardShortcut(.cancelAction)
            }
            .fixedSize()
            .padding(.top, 26 * u)
            .knItem()
        }
        .onChange(of: asked) { _, new in if let new { last = new } }
    }

    private func cancel() {
        guard let c = asked else { return }
        store.stationConfirm = nil
        store.cancelStationFromBanner(c.hostID)
    }
}

// MARK: - Le modèle

extension HostStore {
    /// Un nouveau mot de passe, puis la réponse d'Admin.
    func replacePassword(_ password: String, for host: Host) async {
        updatePassword(password, for: host)
        await refresh(host)
    }
}

extension AppModel {
    /// La liste où se range un ordinateur : chez soi (vide), ou l'organisation dont il vient.
    func homeList(_ host: Host) -> String {
        #if DEBUG
        if let l = demoLists[host.id] { return l }
        #endif
        guard host.account != nil, let owner = accounts.computer(for: host)?.owner, owner.kind == "organization" else { return "" }
        return owner.name
    }

    func homeListName(_ list: String) -> String {
        #if DEBUG
        if list.isEmpty, let demoHomeList { return demoHomeList }
        #endif
        return list.isEmpty ? String(localized: "Chez vous") : list
    }

    /// « Se reconnecter », après la fin d'une session.
    func connectAgain(_ end: SessionEnd) {
        homePage = .home
        if let host = store.host(end.host) { connect(host) }
    }
}

#if os(macOS)
extension AppModel {
    /// « Réessayer », après un échec : une nouvelle session dès que la fenêtre de l'ancienne s'est fermée.
    func reconnect(_ host: Host, title: GameTitle? = nil, attempt: Int = 0) {
        let busy = sessions.session(for: host.id) != nil || (sessions.isEmpty && homeWindow?.isVisible != true)
        if busy, attempt < 40 {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { self.reconnect(host, title: title, attempt: attempt + 1) }
            return
        }
        if let h = store.host(host.id) { connect(h, title: title) }
    }

    /// « Envoyer le journal » : préparé, puis la feuille de partage du système.
    func sendJournal() {
        Task { @MainActor in
            guard let url = try? await AppJournal.file(), let view = NSApp.keyWindow?.contentView else { return }
            let spot = view.convert(NSApp.keyWindow?.mouseLocationOutsideOfEventStream ?? .zero, from: nil)
            NSSharingServicePicker(items: [url]).show(relativeTo: NSRect(x: spot.x - 1, y: spot.y - 1, width: 2, height: 2), of: view, preferredEdge: .minY)
        }
    }
}
#endif
