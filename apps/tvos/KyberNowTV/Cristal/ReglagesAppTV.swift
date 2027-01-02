// Les réglages de l'app à la télé : les comptes, la langue, ce que cette télé
// sait faire, les raccourcis, et le journal envoyé par un QR code.

import AVFoundation
import KyberKit
import SwiftUI

enum TVAppSection: String, CaseIterable {
    case comptes, general, appareil, raccourcis, apropos
    var icon: KN.Icon { switch self { case .comptes: .accounts; case .general: .reglages; case .appareil: .tv; case .raccourcis: .pad; case .apropos: .info } }
    var title: String { self == .appareil ? tvs("thisTv") : rg("section.\(rawValue).title") }
    var about: String { Ecran.known("settings", "tv.section.\(rawValue).help") ?? rg("section.\(rawValue).help") }
}

/// Où en est l'envoi du journal.
enum TVJournal: Equatable {
    /// Ce qu'il contient, avant d'envoyer quoi que ce soit.
    case inside
    case preparing, uploading
    case code(url: String, minutes: Int)
    case opened, expired, unreachable, oldRelay, tooMany
}

/// Ce que montre la page de l'app.
struct TVAppDesk {
    var accounts: [(name: String, detail: String, tint: KN.Tint)] = []
    var facts: [(String, String)] = []
    var version = ""
    var rows: (TVAppSection) -> [TVSetting] = { _ in [] }
    var journal: TVJournal?
}

struct TVAppPage: View {
    let desk: TVAppDesk
    let place: TVSettingsPlace
    /// « Afficher le QR code », « Nouveau », « Réessayer » ; `finish` : fini, ou annulé.
    let send: () -> Void
    let finish: () -> Void
    let close: () -> Void

    var body: some View {
        TVSettingsFrame(place: place, title: title, alive: nil,
                        groups: [.init(id: 0, title: nil, items: TVAppSection.allCases.map { TVSetting(id: $0.rawValue, name: $0.title, help: $0.about, icon: $0.icon) })],
                        settings: { desk.rows(TVAppSection(rawValue: $0) ?? .comptes) }, steps: { $0 == "journal" ? steps : nil },
                        words: words, close: close) { preview($0) } extra: { _ in EmptyView() }
            .knTheme(.spectre, alwaysDark: true)
            // Retour quitte le journal : un dépôt pas encore ouvert est retiré.
            .onChange(of: place.level) { old, now in if old == 2, now < 2, desk.journal != nil { finish() } }
    }

    private func title(_ p: TVSettingsPlace) -> (String, String) {
        guard let s = TVAppSection(rawValue: p.section), p.level > 0 else { return ("KyberNow Link", tvs("appSettings")) }
        if p.level == 1 { return (tvs("appSettings"), s.title) }
        return p.setting == "journal" ? (tvs("appSettings"), tvs("endDates.sendTheLog")) : (s.title, desk.rows(s).first { $0.id == p.setting }?.name ?? "")
    }

    private func words(_ a: TVAim) -> TVSettingsWords {
        guard let s = TVAppSection(rawValue: a.section) else { return .none }
        if a.level == 2, a.setting == "journal" { return .none }
        guard a.level > 0, let r = desk.rows(s).first(where: { $0.id == a.setting }) else { return .init(title: s.title, text: s.about, note: tvs("forAllYourComputersOn")) }
        if a.level == 2, case let .choice(o, now) = r.kind, let i = a.option, let one = o[safe: i] { return .init(title: one.name, text: one.help, note: i == now ? tvs("rightNow") : "") }
        return .init(title: r.name, text: r.help, note: r.note)
    }

    // MARK: Le journal

    private var steps: TVClosed {
        let e = { tvs("endDates." + $0) }
        func go(_ id: String, _ key: String) -> TVSetting { TVSetting(id: id, name: e(key), kind: .button, stands: true, choose: { _ in send() }) }
        func leave(_ key: String, stands: Bool = false) -> TVSetting { TVSetting(id: key == "done" ? "fini" : "annuler", name: e(key), kind: .button, stands: stands, choose: { _ in place.up() }) }
        func page(_ a: String, _ b: String? = nil, waits: Bool = false, _ actions: [TVSetting]) -> TVClosed { TVClosed(title: e(a), text: b.map(e) ?? "", actions: actions, locked: false, waits: waits) }
        return switch desk.journal ?? .inside {
        case .inside: page("aTextFileThatTells", "nothingHasBeenSentYet", [go("voir", "showTheQrCode"), leave("cancel")])
        case .preparing: page("preparingTheLog", waits: true, [leave("cancel")])
        case .uploading: page("uploadingTheLog", waits: true, [leave("cancel")])
        case .code: page("scanThisQrCodeWith", "encryptedOnThisDeviceOnly", [leave("done")])
        case .opened: page("logOpenedOnThePhone", "saveItOrShareIt", [leave("done", stands: true)])
        case .expired: page("thisQrCodeHasExpired", "theUploadedLogHasBeen", [go("nouveau", "newQrCode"), leave("cancel")])
        case .unreachable: page("theRelayIsntAnswering", "checkTheInternetConnectionThen", [go("encore", "tryAgain"), leave("cancel")])
        case .oldRelay: page("thisRelayDoesntTakeLogs", "itsManagerNeedsToUpdate", [leave("done")])
        case .tooMany: page("tooManyUploads", "tryAgainInAnHour", [leave("done")])
        }
    }

    // MARK: Les fiches

    @ViewBuilder private func preview(_ a: TVAim) -> some View {
        if a.setting == "journal", a.level == 2 { TVJournalSheet(journal: desk.journal ?? .inside) }
        else if a.setting == "journal" { TVJournalSheet(journal: .inside) }
        else {
            switch TVAppSection(rawValue: a.section) ?? .comptes {
            case .comptes: TVAccountsSheet(accounts: desk.accounts)
            case .general:
                TVSheet {
                    VStack(alignment: .leading, spacing: 0) {
                        KNMiniBlock(side: 190).padding(EdgeInsets(top: -10, leading: -14, bottom: 14, trailing: 0))
                        TVSheetTitle(tvs("langue.0"), size: 76).padding(.bottom, 8)
                        TVMuted(tvs("langue.1"), size: 34)
                    }
                }
            case .appareil: TVFacts(title: tvs("faits.whatThisTvCanDo"), rows: desk.facts)
            case .raccourcis: TVFacts(title: TVAppSection.raccourcis.title, rows: (0 ..< 5).map { (tvs("raccourcis.\($0).0"), tvs("raccourcis.\($0).1")) })
            case .apropos:
                TVSheet(align: .center) {
                    VStack(spacing: 0) {
                        KNMark(product: .link, side: 210).padding(.bottom, 34)
                        TVSheetTitle("KyberNow Link", size: 52).padding(.bottom, 6)
                        TVMuted(desk.version, size: 30, mono: true)
                    }
                }
            }
        }
    }
}

private struct TVMuted: View {
    let text: String
    let size: CGFloat
    var mono = false
    @Environment(\.kn) private var kn
    init(_ text: String, size: CGFloat, mono: Bool = false) { (self.text, self.size, self.mono) = (text, size, mono) }
    var body: some View { KNText(text, .custom(size, leading: 1.35, tracking: mono ? -0.04 : 0, mono: mono), color: mono ? kn.text : kn.muted) }
}

private struct TVAccountsSheet: View {
    let accounts: [(name: String, detail: String, tint: KN.Tint)]
    @Environment(\.kn) private var kn
    var body: some View {
        TVSheet {
            VStack(alignment: .leading, spacing: 0) {
                TVSheetTitle(tvs("comptes.0")).padding(.bottom, 26)
                if accounts.isEmpty { TVMuted(AccountText.none, size: 28) }
                ForEach(Array(accounts.prefix(2).enumerated()), id: \.offset) { _, a in
                    HStack(spacing: 28) {
                        KNMiniBlock(side: 100).environment(\.kn, KNPalette(dark: true, tint: a.tint))
                        VStack(alignment: .leading, spacing: 0) {
                            KNText(a.name, .custom(32, weight: 620, leading: 1.35), maxLines: 1)
                            KNText(a.detail, .custom(28, leading: 1.35), color: kn.muted, maxLines: 1)
                        }
                    }
                    .padding(.vertical, 16).padding(.top, 2)
                    .overlay(alignment: .top) { kn.line.frame(height: 2) }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                TVMuted(tvs("comptes.1"), size: 28).frame(maxWidth: 840, alignment: .leading).padding(.top, 22)
            }
        }
    }
}

/// À droite du journal : ce qu'il contient, le code, ou comment ça s'est fini.
private struct TVJournalSheet: View {
    let journal: TVJournal
    @Environment(\.kn) private var kn
    var body: some View {
        switch journal {
        case .inside:
            TVSheet(insets: EdgeInsets(top: 44, leading: 54, bottom: 44, trailing: 54)) {
                HStack(alignment: .top, spacing: 54) {
                    list(tvs("endDates.whatTheLogContains"), (0 ..< 4).map { tvs("endDates.oui.\($0)") }, .ok, kn.ok).frame(width: 471)
                    list(tvs("endDates.neverInIt"), (0 ..< 3).map { tvs("endDates.refused.\($0)") }, .non, kn.bad).frame(width: 377)
                }
            }
        case .preparing, .uploading: TVSheet(align: .center) { TVCode(link: "https://share.kybernow.app/journal").opacity(0.1).blur(radius: 7) }
        case let .code(url, minutes):
            TVSheet(align: .center) {
                VStack(spacing: 22) {
                    TVCode(link: url)
                    KNText(tvs("endDates.minLeft", ["m": "\(minutes)"]), .custom(27, leading: 1.35, tracking: -0.04, mono: true), color: kn.muted, maxLines: 1)
                }
            }
        case .opened: TVSheet(align: .center) { KNIcon(.phone, side: 230 * KN.Size.iconScale, color: kn.textSecond, weight: 1).overlay { KNIcon(.ok, side: 84 * KN.Size.iconScale, color: kn.ok, weight: 2.4).offset(y: -7) } }
        case .expired: end(.horloge)
        case .unreachable: end(.nuage)
        case .oldRelay, .tooMany: end(.info)
        }
    }
    private func end(_ i: KN.Icon) -> some View { TVSheet(align: .center) { KNIcon(i, side: 230 * KN.Size.iconScale, color: kn.warn, weight: 1) } }
    private func list(_ title: String, _ items: [String], _ icon: KN.Icon, _ ink: Color) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            TVSheetTitle(title, size: 32).frame(minHeight: 67.84, alignment: .bottomLeading).padding(.bottom, 14)
            ForEach(items, id: \.self) { t in
                HStack(alignment: .top, spacing: 16) {
                    KNIcon(icon, side: KNIcon.side(for: 27), color: ink).padding(.top, 3)
                    KNText(t, .custom(27, leading: 1.28)).frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.vertical, 14).padding(.top, 2)
                .overlay(alignment: .top) { kn.line.frame(height: 2) }
            }
        }
    }
}

private struct TVCode: View {
    let link: String
    @State private var image: CGImage?
    var body: some View {
        RoundedRectangle(cornerRadius: 18, style: .circular).fill(.white)
            .overlay { if let i = image ?? Share.qrImage(for: link) { Image(decorative: SessionQR.bare(i), scale: 1).interpolation(.none).resizable().padding(25) } }
            .frame(width: 420, height: 420)
            .onAppear { image = Share.qrImage(for: link) }
            .accessibilityLabel(Text(verbatim: tvs("endDates.qrCodeForTheLog")))
    }
}

// MARK: - Branchée sur l'app

struct TVAppSettings: View {
    @EnvironmentObject private var app: AppModel
    @EnvironmentObject private var cloud: CloudSync
    @EnvironmentObject private var pads: GamepadBridge
    @EnvironmentObject private var accounts: AccountStore
    @ObservedObject private var prefs = Preferences.shared
    @State private var place = TVSettingsPlace()
    @State private var language = LanguageChoice.current
    @State private var route = AudioRoute.current
    @State private var shortcuts: ShortcutSheet?
    @State private var dropping: NearConsent?
    @StateObject private var journal = TVJournalBox()
    private static let launched = LanguageChoice.current

    var body: some View {
        TimelineView(.periodic(from: .now, by: 30)) { time in
            TVAppPage(desk: desk(time.date), place: place, send: { journal.start(relay: accounts.accounts.first?.relay) }, finish: { journal.finish() }) { app.screen = .home }
        }
        .fullScreenCover(isPresented: Binding(get: { shortcuts != nil }, set: { if !$0 { shortcuts = nil } })) {
            if let shortcuts { ShortcutsScreenTV(sheet: shortcuts) { self.shortcuts = nil } }
        }
        .onAppear { if let back = app.appSettingsPlace { place.open(section: back.0); place.kept[back.0] = back.1; app.appSettingsPlace = nil } }
        .onDisappear { journal.finish() }
        .task { app.near.center.loadAgreements() }
        .tvAsk(dropping.map { c in
            TVQuestion(id: c.id, title: Near.word("accepted_drop") + " · " + (c.from?.name ?? c.computerName), message: Near.word("accepted_help"), action: Near.word("accepted_drop"), cancel: StationText.cancel) { yes in
                dropping = nil
                if yes { app.near.center.revoke(c) }
            }
        })
        .onReceive(NotificationCenter.default.publisher(for: AVAudioSession.routeChangeNotification).receive(on: RunLoop.main)) { _ in route = .current }
    }

    /// Une page de l'app s'ouvre : on revient sur la ligne d'où l'on est parti.
    private func leave(_ s: TVAppSection, _ id: String, _ go: () -> Void) { app.appSettingsPlace = (s.rawValue, id); go() }

    private func desk(_ now: Date) -> TVAppDesk {
        let tv = TVDisplay.native, caps = DecoderCapabilities.current, info = Bundle.main.infoDictionary, build = info?["CFBundleVersion"] as? String ?? ""
        var d = TVAppDesk()
        d.accounts = accounts.accounts.map { ($0.displayName, $0.name.isEmpty ? $0.relayLabel : $0.email, .spectre) }
        d.version = AppSpace.shownVersion + (build.isEmpty ? "" : " (\(build))")
        d.facts = [(tvs("faits.rows.0.0"), String(localized: "\(LinkFormat.dims(tv.width, tv.height)) à \(tv.refresh) Hz") + (app.screenHDR ? ", HDR" : "")), (tvs("faits.rows.1.0"), caps.summary),
                   (tvs("faits.rows.2.0"), caps.hevc444 ? String(localized: "décodé") : String(localized: "non décodé")), (tvs("faits.rows.3.0"), "\(route.name) · \(route.channelsLabel)"), (tvs("faits.rows.4.0"), "\(route.latencyMs) ms")]
        d.journal = journal.state(now)
        d.rows = rows
        return d
    }

    private func rows(_ s: TVAppSection) -> [TVSetting] {
        func name(_ id: String) -> String { Ecran.known("settings", "tv.setting.\(id).label") ?? rg("setting.\(id).label") }
        func help(_ id: String) -> String { TVWords.spoken(Ecran.known("settings", "tv.setting.\(id).help") ?? rg("setting.\(id).help", ["lemoi": tvs("thisTv2")])) }
        func button(_ id: String, _ value: String, title: String? = nil, about: String? = nil, _ act: @escaping () -> Void) -> TVSetting {
            TVSetting(id: id, name: title ?? name(id), help: about ?? help(id), value: value, kind: .button) { _ in act() }
        }
        func flip(_ id: String, _ on: Bool, title: String? = nil, about: String? = nil, _ set: @escaping (Bool) -> Void) -> TVSetting {
            TVSetting(id: id, name: title ?? name(id), help: about ?? help(id), value: rg(on ? "yes" : "no"), kind: .toggle(on)) { set($0 == 1) }
        }
        switch s {
        case .comptes:
            let n = cloud.hosts.count
            let found = !prefs.icloudSync ? help("icloud") : n == 0 ? String(localized: "Aucun ordinateur dans iCloud pour l'instant.") : n == 1 ? String(localized: "1 ordinateur dans iCloud.") : String(localized: "\(n) ordinateurs dans iCloud.")
            return [button("comptes", "", title: AccountText.section, about: tvs("comptes.1")) { leave(s, "comptes") { app.showAccounts() } },
                    flip("icloud", prefs.icloudSync, about: found) { on in
                        prefs.icloudSync = on
                        // Activée : ceux déjà publiés arrivent tout de suite.
                        if on { for c in cloud.hosts { _ = app.addFromCloud(c) } }
                    }]
        case .general:
            let all = LanguageChoice.allCases
            let about = language == Self.launched ? String(localized: "Auto : la langue de l'Apple TV ; pour KyberNow Link seulement") : String(localized: "Relancez KyberNow Link pour changer de langue.")
            return [TVSetting(id: "langue", name: name("langue"), help: about, value: language.label, kind: .choice(all.map { .init(name: $0.label, help: about) }, all.firstIndex(of: language))) { i in
                        language = all[i]
                        LanguageChoice.current = all[i]
                    },
                    button("accueil", tvs("button.accueil")) { app.welcome.replay() }]
        case .appareil:
            var r: [TVSetting] = []
            if app.screenHDR {
                let done = HDRCalibrationStore.ScreenRef.current().map { HDRCalibrationStore.luminance(for: $0).calibrated } ?? false
                r.append(button("hdrcal", tvs("button.hdrcal"), about: help("hdrcal") + " " + HDRText.calibrationState(done) + ".") { leave(s, "hdrcal") { app.showCalibration(from: .appSettings) } })
            }
            r.append(button("manettes", tvs("button.manettes"), about: plugged) { leave(s, "manettes") { app.showGamepads(from: .appSettings) } })
            r.append(flip("iso", prefs.appleISOKeyboard, title: KeyboardText.appleISO, about: KeyboardText.appleISOHelp) { prefs.appleISOKeyboard = $0 })
            // Ceux dont les demandes passent sans question ; rien tant qu'il n'y en a pas.
            r += app.near.center.accepted.map { c in
                let detail = c.never ? Near.word("accepted_never", ["computer": c.computerName]) : c.from == nil ? Near.word("accepted_here") : Near.word("accepted_from", ["computer": c.computerName])
                return button("accepte-\(c.id)", "", title: c.from?.name ?? c.computerName, about: Near.word("accepted") + ". " + detail + ". " + Near.word("accepted_help")) { dropping = c }
            }
            r.append(TVSetting(id: "journal", name: name("journal"), help: help("journal"), value: tvs("button.journal"), kind: .opens))
            return r
        case .raccourcis:
            let words = Shortcuts.texts(.settings(.appletv))
            let how = Shortcuts.reminder(ShortcutContext(device: .appletv, session: true, backMenu: prefs.menuBack, combo: prefs.menuCombo), always: true)
            return [button("liste", "", title: words.see, about: how?.text ?? words.entry) { shortcuts = Shortcuts.sheet(.settings(.appletv)) },
                    flip("rappel", prefs.shortcutsReminder, title: words.reminder, about: words.reminderHelp) { prefs.shortcutsReminder = $0 }]
        case .apropos: return [TVSetting(id: "versionapp", name: rg("setting.versionapp.label", ["version": AppSpace.shownVersion]), help: String(localized: "KyberNow Link pour l'Apple TV"), kind: .fact),
                               TVSetting(id: "licences", name: name("licences"), help: help("licences"), kind: .fact)]
        }
    }

    private var plugged: String {
        let n = pads.pads.count, waiting = pads.pads.filter(\.waiting).count
        var t = LinkText.controllers(n)
        if waiting > 0 { t += " " + String(localized: "(\(waiting) en attente : quatre au plus sur l'ordinateur)") }
        if pads.remoteConnected { t += ", " + String(localized: "1 télécommande") }
        return t + "."
    }
}

/// L'envoi en cours, tel que la page le lit.
@MainActor private final class TVJournalBox: ObservableObject {
    @Published private var send: JournalSend?
    private var watch: Any?
    func start(relay: String?) {
        send?.finish()
        let s = JournalSend(relay: relay)
        watch = s.objectWillChange.sink { [weak self] _ in self?.objectWillChange.send() }
        send = s
        s.start()
    }
    func finish() { send?.finish(); send = nil; watch = nil }
    func state(_ now: Date) -> TVJournal? {
        switch send?.step {
        case nil: nil
        case .preparing: .preparing
        case .uploading: .uploading
        case let .code(d): .code(url: d.url, minutes: max(0, Int(d.expires.timeIntervalSince(now) / 60)))
        case .opened: .opened
        case .expired: .expired
        case let .failed(f): switch f { case .oldRelay: .oldRelay; case .tooMany: .tooMany; default: .unreachable }
        }
    }
}
