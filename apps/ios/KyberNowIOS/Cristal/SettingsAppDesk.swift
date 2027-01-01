// Les réglages de l'app sur iPhone et iPad : ce qui vaut pour tous les
// ordinateurs, et ce que cet appareil sait faire. Les pages sont celles du Mac
// (ReglagesApp.swift). La mise à jour de l'app vient de l'App Store ou de la
// source d'installation : elle n'a pas de rubrique ici.

import AVFoundation
import GameController
import KyberKit
import SwiftUI
import UIKit

struct AppSettings: View {
    @ObservedObject var app: AppModel
    @ObservedObject var accounts: AccountStore
    @ObservedObject var cloud: CloudSync
    @ObservedObject var playstation: PlayStationStore
    @ObservedObject var near: NearCenter
    var start: RgAppSection?
    let size: CGSize
    let insets: EdgeInsets
    @ObservedObject private var prefs = Preferences.shared
    @ObservedObject private var sounds = UISounds.shared
    @StateObject private var link = SettingsLink()
    @State private var section: String?
    @State private var query = ""
    @State private var aim: String?
    @State private var language = LanguageChoice.current
    @State private var route = AudioRoute.current
    @State private var microphones: [MicDevice] = []
    @State private var microphone = MicrophonePrefs.device
    @State private var echo = MicrophonePrefs.voiceProcessing
    @State private var calibrating = false
    @State private var pads = 0
    @State private var journal = false
    @State private var sheet: ShortcutSheet?
    @Environment(\.openURL) private var openURL
    private static let launched = LanguageChoice.current
    private var tablet: Bool { DeviceDisplay.isPad }

    var body: some View {
        let desk = desk
        SettingsFrame(groups: [.init(id: 0, items: RgAppSection.allCases.filter { $0 != .majapp && $0 != .manettes }.map { .init(id: $0.rawValue, title: title($0, desk), icon: $0 == .appareil ? (tablet ? .tablet : .phone) : $0.icon) })],
                      home: rg("app.titre"), section: $section, first: RgAppSection.comptes.rawValue, admin: nil, query: $query, hits: desk.search(query),
                      aim: { h in aim = h.id; section = (RgAppSection.allCases.first { $0.lines.contains(h.id) } ?? .comptes).rawValue },
                      close: { app.settingsPage = nil }, size: size, insets: insets) {
            if SettingsFrame<EmptyView, EmptyView>.wide(size) { RgAppHead() } else { SettingsAppHead() }
        } page: { id in RgAppPage(desk: desk, section: RgAppSection(rawValue: id) ?? .comptes) }
        .environment(\.rgAim, aim)
        .knTheme(.spectre)
        .overlay {
            if let sheet {
                ZStack {
                    KN.color(0x05070A, 0.58).ignoresSafeArea().onTapGesture { self.sheet = nil }
                    ShortcutBoard(facts: ShortcutBoardFacts(sheet), size: CGSize(width: size.width - insets.leading - insets.trailing, height: size.height - insets.top - insets.bottom)) { self.sheet = nil }
                }
                .environment(\.knUnit, 16 / 15).environment(\.colorScheme, .dark)
                .accessibilityAction(.escape) { self.sheet = nil }
                .transition(.opacity)
            }
        }
        .hdrCalibrationCover(isPresented: $calibrating)
        .onAppear { if section == nil, let start { section = start.rawValue }; microphones = MicrophoneDevices.list(); near.loadAgreements() }
        .onChange(of: section) { old, _ in if old != nil { aim = nil } }
        .onReceive(NotificationCenter.default.publisher(for: AVAudioSession.routeChangeNotification).receive(on: DispatchQueue.main)) { _ in
            route = .current
            microphones = MicrophoneDevices.list()
        }
        .onReceive(NotificationCenter.default.publisher(for: .GCControllerDidConnect)) { _ in pads += 1 }
        .onReceive(NotificationCenter.default.publisher(for: .GCControllerDidDisconnect)) { _ in pads += 1 }
    }

    private func title(_ s: RgAppSection, _ d: AppDesk) -> String { s == .appareil ? d.here : d.t("section.\(s.rawValue).title") }

    private var desk: AppDesk {
        let info = Bundle.main.infoDictionary, own = DeviceDisplay.native(), caps = DecoderCapabilities.current, bright = HDRDisplay.isHDR(nil)
        var d = AppDesk()
        d.platform = .ios
        (d.here, d.hereInline) = (ComputerSettings.here, ComputerSettings.hereInline)
        d.accounts = accounts.accounts.map { .init(id: $0.key, name: $0.displayName, email: $0.name.isEmpty ? "" : $0.email, relay: $0.relayLabel) }
        d.signingIn = accounts.signingIn
        d.icloud = prefs.icloudSync
        if prefs.icloudSync {
            let n = cloud.hosts.count
            d.icloudNote = (n == 0 ? String(localized: "Aucun ordinateur dans iCloud pour l'instant.") : n == 1 ? String(localized: "1 ordinateur dans iCloud.") : String(localized: "\(n) ordinateurs dans iCloud."), false)
        }
        d.sync = accounts.accounts.isEmpty ? nil : accounts.syncSettings
        d.deviceCode = Accounts.deviceCode
        d.language = language == .fr ? 0 : language == .en ? 1 : nil
        d.languageNote = language != Self.launched ? String(localized: "Relancez KyberNow Link pour changer de langue.")
            : tablet ? String(localized: "Auto : la langue de l'iPad ; pour KyberNow Link seulement.") : String(localized: "Auto : la langue de l'iPhone ; pour KyberNow Link seulement.")
        d.appearance = app.appearance
        d.sounds = sounds.on
        d.chip = String(localized: "Écran")
        d.screen = [LinkFormat.dims(own.width, own.height), "\(own.refresh) Hz", bright ? "HDR" : nil].compactMap { $0 }.joined(separator: " · ")
        let no = tablet ? String(localized: "Pas sur cet iPad") : String(localized: "Pas sur cet iPhone")
        d.decoders = [.init(id: "HEVC", on: caps.hevc, detail: !caps.hevc ? no : caps.hevc444 ? rg("app.decodeL.0.1") : rg("app.decodeOui")), .init(id: "H.264", on: caps.h264, detail: caps.h264 ? rg("app.decodeOui") : no),
                      .init(id: "AV1", on: caps.av1, detail: caps.av1 ? rg("app.decodeL.2.1") : no), .init(id: "PyroWave", on: caps.pyrowave, detail: caps.pyrowave ? rg("app.decodeL.3.1") : no)]
        if bright { d.hdr = HDRText.calibrationState(HDRCalibrationStore.luminance(for: HDRCalibrationStore.ScreenRef(UIScreen.main)).calibrated) }
        d.microphones = [MicText.systemDefault] + microphones.map(\.name)
        d.microphone = microphone.flatMap { id in microphones.firstIndex { $0.id == id } }.map { $0 + 1 } ?? 0
        d.echo = echo
        d.pad = GCController.controllers().first { $0.extendedGamepad != nil }.map { $0.vendorName ?? Ecran.session("common.controller") }
        d.reminder = prefs.shortcutsReminder
        // Les raccourcis de cet appareil sont dans leur liste : la page y mène.
        d.psn = playstation.accounts.map { a in .init(id: a.id.uuidString, name: a.name ?? String(localized: "Compte PlayStation"), detail: "", paired: true) }
        d.consoles = playstation.consoles.map { c in .init(id: c.id.uuidString, name: c.name, detail: c.model, paired: playstation.paired.contains(c.id)) }
        d.accepted = near.lines
        let build = info?["CFBundleVersion"] as? String ?? ""
        d.version = AppSpace.shownVersion + (build.isEmpty ? "" : " (\(build))")
        d.system = "\(tablet ? "iPadOS" : "iOS") \(UIDevice.current.systemVersion)"
        d.updates = false
        d.journalBusy = journal
        d.more = more
        d.set = set
        d.act = act
        return d
    }

    // MARK: Ce que seul cet appareil règle

    private func more(_ s: RgAppSection) -> [RgRow] {
        func toggle(_ id: String, _ title: String, _ help: String, _ on: Bool, warns: Bool = false, _ set: @escaping (Bool) -> Void) -> RgRow {
            RgRow(id: id, title: title, help: warns ? "" : help, beside: true, control: AnyView(RgSwitch(label: title, on: on, change: set)), below: warns ? AnyView(RgWarn(help)) : nil)
        }
        switch s {
        case .general:
            var rows = [toggle("mobile", String(localized: "Sessions en données mobiles"),
                               prefs.allowCellular ? String(localized: "Une session peut consommer plusieurs gigaoctets par heure sur votre forfait.") : String(localized: "En données mobiles, KyberNow Link demande avant de se connecter."),
                               prefs.allowCellular, warns: prefs.allowCellular) { prefs.allowCellular = $0 }]
            // Clavier : l'iPad, et l'iPhone avec un clavier branché.
            if tablet || GCKeyboard.coalesced != nil {
                let all = KeyboardLayout.allCases, names = all.map { KeyboardText.label($0) }, now = all.firstIndex(of: prefs.keyboardLayout)
                rows.append(RgRow(id: "disposition", title: KeyboardText.layout, help: KeyboardText.layoutHelp, control: AnyView(RgPicker(label: KeyboardText.layout, titles: names, selection: now) { prefs.keyboardLayout = all[$0] })))
                rows.append(toggle("iso", KeyboardText.appleISO, KeyboardText.appleISOHelp, prefs.appleISOKeyboard) { prefs.appleISOKeyboard = $0 })
            }
            return rows
        case .appareil:
            func fact(_ id: String, _ title: String, _ value: String, _ help: String) -> RgRow { RgRow(id: id, title: title, help: help, control: AnyView(RgState(value))) }
            var sound = fact("sortie", String(localized: "Sortie du son"), "\(route.name) · \(route.channelsLabel) · \(route.latencyMs) ms", String(localized: "Retard mesuré, mis à jour à chaque changement de sortie."))
            if route.isLate { sound.control = AnyView(RgState("\(route.name) · \(route.channelsLabel) · \(route.latencyMs) ms", dot: .warning)) }
            return [sound, fact("lien", String(localized: "Réseau"), link.label, String(localized: "Le lien de cet appareil en ce moment."))]
        default: return []
        }
    }

    private func set(_ id: String, _ v: Int) {
        switch id {
        case "icloud":
            prefs.icloudSync = v == 1
            // Activée : ceux déjà publiés arrivent tout de suite, sans attendre un changement d'iCloud.
            if prefs.icloudSync { for c in cloud.hosts { _ = app.addFromCloud(c) } }
        case "synchro": accounts.syncSettings = v == 1
        case "langue": language = v == 0 ? .auto : v == 1 ? .fr : .en; LanguageChoice.current = language
        case "apparence": app.appearance = [.system, .light, .dark][v]
        case "quelmicro": microphone = v == 0 ? nil : microphones[safe: v - 1]?.id; MicrophonePrefs.device = microphone; app.session?.microphoneSettingsChanged()
        case "echo": echo = v == 1; MicrophonePrefs.voiceProcessing = echo; app.session?.microphoneSettingsChanged()
        case "sons": sounds.on = v == 1
        case "rappel": prefs.shortcutsReminder = v == 1
        default: break
        }
    }

    private func act(_ a: AppDesk.Act) {
        switch a {
        case let .manage(id): app.perform(.manageAccount(id))
        case let .signOut(id): if let c = accounts.accounts.first(where: { $0.key == id }) { accounts.signOut(c) }
        case let .signIn(relay): accounts.signIn(relay: relay)
        case .welcome:
            app.settingsPage = nil
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { [app] in app.welcome.replay() }
        case .calibrate: calibrating = true
        case .shortcuts: sheet = Shortcuts.sheet(.settings(.ios))
        case .journal:
            journal = true
            app.sendJournal()
            Task { try? await Task.sleep(for: .seconds(2)); journal = false }
        case .licences: if let u = URL(string: "https://github.com/MonsieurNours/kybernow/blob/main/LICENSE") { openURL(u) }
        case .addPSN: app.settingsPage = nil; app.consoles.start(.newAccount)
        case .send: app.settingsPage = nil; app.consoles.openAccounts(.send)
        case let .pair(id): if let c = playstation.consoles.first(where: { $0.id.uuidString == id }) { app.settingsPage = nil; playstation.pairing = PairTarget(console: c, live: playstation.live(c)) }
        case let .console(id): if let c = playstation.consoles.first(where: { $0.id.uuidString == id }) { app.openSettings(c) }
        case let .dropAccepted(id): near.drop(id)
        case .update, .loginSettings: break
        }
    }
}

struct ShareSheet: UIViewControllerRepresentable {
    let items: [Any]
    func makeUIViewController(context: Context) -> UIActivityViewController { UIActivityViewController(activityItems: items, applicationActivities: nil) }
    func updateUIViewController(_ controller: UIActivityViewController, context: Context) {}
}
