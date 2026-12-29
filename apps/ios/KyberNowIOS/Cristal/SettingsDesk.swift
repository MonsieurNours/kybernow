// Les réglages d'un ordinateur sur iPhone et iPad, branchés sur l'app : ce que
// cet appareil garde pour lui, et ce que sa Station ouvre à un appareil de
// confiance (docs/droits.md). Les pages, la lecture de la Station et les
// demandes qu'on lui fait sont celles du Mac (Reglages*.swift).

import AVFoundation
import AVKit
import Combine
import GameController
import KyberKit
import Network
import SwiftUI
import UIKit

/// La page de réglages ouverte par-dessus l'accueil ou la session.
enum SettingsPage: Equatable { case computer(UUID, RgSection?), app(RgAppSection?), console(UUID) }

struct SettingsLayer: View {
    @ObservedObject var app: AppModel
    let size: CGSize
    let insets: EdgeInsets
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        ZStack {
            switch app.settingsPage {
            case let .computer(id, section)?: ComputerSettings(app: app, store: app.store, hostID: id, start: section, size: size, insets: insets).id(id).transition(move)
            case let .app(section)?: AppSettings(app: app, accounts: app.accounts, cloud: app.cloud, playstation: app.playstation, near: app.near.center, start: section, size: size, insets: insets).transition(move)
            case let .console(id)?:
                if let c = app.playstation.console(id) { ConsoleSettingsPage(app: app, console: c, store: app.playstation, size: size, insets: insets).id(id).transition(move) }
                else { Color.clear.onAppear { app.settingsPage = nil } }
            case nil: EmptyView()
            }
        }
        .animation(reduce ? .linear(duration: 0.15) : KN.Motion.markerCurve.animation(KN.Motion.markerDuration), value: app.settingsPage == nil)
    }

    private var move: AnyTransition { reduce ? .opacity : .opacity.combined(with: .offset(y: 18)) }
}

struct ComputerSettings: View {
    @ObservedObject var app: AppModel
    @ObservedObject var store: HostStore
    let hostID: UUID
    var start: RgSection?
    let size: CGSize
    let insets: EdgeInsets
    @ObservedObject private var prefs = Preferences.shared
    @StateObject private var station = StationDesk()
    @StateObject private var link = SettingsLink()
    @State private var section: String?
    @State private var query = ""
    @State private var aim: String?
    @State private var route = AudioRoute.current
    @State private var micDenied = false
    @State private var password = ""
    @State private var pads = 0
    /// Ce que les jeux voient des manettes, si la session de cet ordinateur est ouverte.
    @State private var reading: PadReading?

    private var tablet: Bool { DeviceDisplay.isPad }

    var body: some View {
        if let host = store.host(hostID) { page(host) } else { Color.clear.onAppear { app.settingsPage = nil } }
    }

    private func page(_ host: Host) -> some View {
        let desk = desk(host)
        return SettingsFrame(groups: groups(desk), notes: [0: rg("vautMoi"), 1: rg("vautPc")], home: host.name, section: $section, first: RgSection.image.rawValue,
                             admin: { app.openAdmin(host) }, query: $query, hits: desk.search(query), aim: { aim = $0.id; section = $0.section.rawValue },
                             close: { app.settingsPage = nil }, size: size, insets: insets) {
            if SettingsFrame<EmptyView, EmptyView>.wide(size) { RgComputerHead(desk: desk, on: section == RgSection.fiche.rawValue) { section = RgSection.fiche.rawValue } }
            else { SettingsComputerHead(desk: desk) { section = RgSection.fiche.rawValue } }
        } page: { id in RgComputerPage(desk: desk, section: RgSection(rawValue: id) ?? .image) }
        .environment(\.rgAim, aim)
        .knTheme(host.crystal)
        .modifier(StationAsking(station: station))
        .onReceive(app.session.flatMap { $0.host.id == hostID ? $0.$padReading.eraseToAnyPublisher() : nil } ?? Just(nil).eraseToAnyPublisher()) { if reading != $0 { reading = $0 } }
        .onAppear { if let s = app.session, s.host.id == hostID { s.readPads() } }
        .modifier(StationQuestion(host: host, store: store))
        .onAppear { if section == nil, let start { section = start.rawValue } }
        .onChange(of: section) { old, _ in if old != nil { aim = nil } }
        .onReceive(NotificationCenter.default.publisher(for: UIApplication.didBecomeActiveNotification)) { _ in Task { await read(host) } }
        .onReceive(NotificationCenter.default.publisher(for: AVAudioSession.routeChangeNotification).receive(on: DispatchQueue.main)) { _ in route = .current }
        .onReceive(NotificationCenter.default.publisher(for: .GCControllerDidConnect)) { _ in pads += 1 }
        .onReceive(NotificationCenter.default.publisher(for: .GCControllerDidDisconnect)) { _ in pads += 1 }
        // Un droit donné ou retiré dans Admin pendant qu'on est sur la page.
        .onChange(of: store.rights(host)) { _, r in if r != station.rights { Task { await read(host) } } }
        .task(id: "\(store.status[hostID]?.online == true)") {
            await read(host)
            while station.failed != nil, !Task.isCancelled { try? await Task.sleep(for: .seconds(6)); if !Task.isCancelled { await read(host) } }
        }
        .task(id: section) {
            await read(host)
            // Un partage vit tout seul : des gens arrivent, partent, demandent.
            while section == RgSection.invites.rawValue, !Task.isCancelled {
                try? await Task.sleep(for: .seconds(3))
                if station.share.bool("share.open") == true { await station.load(.invites, console(host)) }
            }
        }
        .task(id: "\(String(describing: store.status[hostID]?.problem))") {
            station.presented = store.status[hostID]?.problem == .certificateChanged ? await store.presentedFingerprint(of: host) : nil
        }
    }

    private func read(_ host: Host) async {
        guard !store.demo else { return }
        await station.load(console(host), host.id)
        if let s = section.flatMap(RgSection.init(rawValue:)) { await station.load(s, console(host)) }
    }
    private func console(_ host: Host) -> ConsoleClient? { store.status[host.id]?.online == false ? nil : store.console(for: host) }

    private func groups(_ d: ComputerDesk) -> [RgNavGroup] {
        func items(_ l: [RgSection]) -> [RgNavItem] { l.map { .init(id: $0.rawValue, title: d.t("section.\($0.rawValue).title"), icon: $0.icon, locked: d.lock($0).map { $0 != .loading } ?? false) } }
        return [.init(id: 0, title: d.here, items: items(RgSection.device)), .init(id: 1, title: d.name, computer: true, items: items(RgSection.computer))]
    }

    // MARK: Ce que l'on sait

    private func desk(_ host: Host) -> ComputerDesk {
        let status = store.status[host.id], info = status?.info, s = host.settings, own = DeviceDisplay.native()
        let caps = DecoderCapabilities.current, hdr = s.hdrState(info, screenHDR: HDRDisplay.isHDR(nil)), relay = store.viaRelay(host)
        var d = ComputerDesk(name: host.name, os: info?.os ?? host.os ?? "–", screen: .init(width: own.width, height: own.height, hz: own.refresh))
        d.device = tablet ? .tablet : .phone
        d.here = Self.here
        d.hereInline = Self.hereInline
        d.tint = host.crystal
        d.alive = status?.online != false
        d.isMac = host.isMac
        d.isWindows = (info?.os ?? host.os ?? "").contains("Windows")
        d.gpu = info?.gpu
        d.address = "\(host.address):\(host.consolePort)"
        d.fingerprint = host.consoleFingerprint.map(Fingerprint.short)
        d.stationVersion = info?.stationVersion
        d.settings = s
        let scale = streamScale
        d.windowSize = (Int(size.width * scale) & ~1, Int(size.height * scale) & ~1)
        d.link = relay ? .relay : link.kind == .ethernet ? .cable : .wifi
        if let r = s.auto, r.sameNetwork(relay ? "relay" : CurrentNetwork.name) {
            d.limit = RgJSON(text: r.json).any("measures.bandwidth.mbps").flatMap { ($0 as? NSNumber)?.doubleValue }.map { Int($0.rounded()) }
            d.limitDate = r.at.formatted(.dateTime.day().month(.wide).locale(Locale(identifier: LanguageChoice.effective)))
        }
        if link.kind == .cellular { d.rateNote = Self.mobile(d.picture.mbps) }
        if !caps.av1 { d.refused["av1"] = tablet ? String(localized: "AV1 : cet iPad ne le décode pas en matériel.") : String(localized: "AV1 : cet iPhone ne le décode pas en matériel.") }
        else if info != nil, info?.av1 != true { d.refused["av1"] = host.isMac ? d.t("formats.av1Mac") : rg("formats.av1Non") }
        d.pyrowave = caps.pyrowave && info?.pyrowave?.available == true
        if !caps.pyrowave { d.refused["pyrowave"] = tablet ? String(localized: "Cet iPad ne sait pas décoder PyroWave.") : String(localized: "Cet iPhone ne sait pas décoder PyroWave.") }
        else if info != nil, !d.pyrowave { d.refused["pyrowave"] = d.t("formats.pyroNon") }
        d.hdrShown = hdr.shown
        d.hdrRefused = hdr.shown && !hdr.available ? HDRText.help(hdr) : nil
        d.padsRefused = host.gamepadsAvailable ? nil : LinkText.controllersUnavailable
        if micDenied { d.micHelp = MicText.permission }
        if s.audio == .surround51 && route.channels < 6 || s.audio == .surround71 && route.channels < 8 {
            d.soundNote = String(localized: "\(s.audio.label) : il faut une sortie qui le porte (ampli HDMI ou USB-C) ou l'audio spatial ; sinon, le son est mixé en stéréo.")
        }
        if let l = LastSessionSummary(host), let median = l.median { d.last = .init(when: l.when, median: median, p95: l.p95, chain: nil) }
        station.fill(&d, host, info, status, store: store, names: [UIDevice.current.name], live: app.session?.host.id == host.id)
        // En session, « Affichage des images » attend la prochaine : la page le dit.
        d.inSession = app.session?.host.id == host.id
        d.padParts = (reading?.pads.first { !$0.told.isEmpty }?.told ?? []).compactMap { f in f.name.map { ($0, f.works) } }
        d.first = touch()
        d.autoKeyboard = prefs.autoKeyboard
        d.more = { more($0, host) }
        d.edit = { change in edit(host, change) }
        d.put = { path, body, place, value in station.put(console(host), host.id, path, body, place, value) }
        d.pickDevice = { station.chosen = $0 }
        d.act = { act($0, host) }
        return d
    }

    static var here: String { DeviceDisplay.isPad ? String(localized: "Cet iPad") : rg("thisPhone") }
    static var hereInline: String { DeviceDisplay.isPad ? here.prefix(1).lowercased() + here.dropFirst() : rg("thisPhoneInline") }
    private var streamScale: CGFloat { UIScreen.main.nativeScale }

    /// « En données mobiles : environ 9 Go par heure à ce débit. »
    private static func mobile(_ mbps: Int) -> String {
        let gb = Double(mbps) * 3600 / 8 / 1000, words = gb >= 10 ? String(Int(gb.rounded())) : LinkFormat.decimal(gb)
        return mbps > 30 ? String(localized: "Gros débit en données mobiles : environ \(words) Go par heure, et des images perdues si le réseau faiblit.")
            : String(localized: "En données mobiles : environ \(words) Go par heure à ce débit.")
    }

    // MARK: Ce que seul un appareil touché règle

    private func choice(_ id: String, _ title: String, _ help: String, _ titles: [String], _ i: Int?, _ set: @escaping (Int) -> Void) -> RgRow {
        RgRow(id: id, title: title, help: help, control: AnyView(RgChoice(label: title, titles: titles, selection: i, choose: set)))
    }
    private func toggle(_ id: String, _ title: String, _ help: String, _ on: Bool, _ set: @escaping (Bool) -> Void) -> RgRow {
        RgRow(id: id, title: title, help: help, beside: true, control: AnyView(RgSwitch(label: title, on: on, change: set)))
    }

    /// En tête des commandes : le doigt, puis le clavier de l'écran.
    private func touch() -> [RgRow] {
        var rows = [choice("toucher", String(localized: "Toucher"), String(localized: "Pavé tactile : tout l'écran déplace le pointeur ; toucher clique, deux doigts font le clic droit et la molette. Toucher direct : le pointeur va là où le doigt touche."),
                           [String(localized: "Pavé tactile"), String(localized: "Toucher direct")], prefs.directTouch ? 1 : 0) { prefs.directTouch = $0 == 1 }]
        if !prefs.directTouch {
            let speeds = [1.0, 1.4, 2.0]
            rows.append(choice("vitesse", String(localized: "Vitesse du pointeur"), String(localized: "Au pavé tactile et à la manette."),
                               [String(localized: "Lente"), String(localized: "Normale"), String(localized: "Rapide")],
                               speeds.indices.min { abs(speeds[$0] - prefs.pointerSpeed) < abs(speeds[$1] - prefs.pointerSpeed) }) { prefs.pointerSpeed = speeds[$0] })
        }
        rows.append(toggle("clavauto", rg("setting.clavauto.label"), rg("setting.clavauto.help"), prefs.autoKeyboard) { prefs.autoKeyboard = $0 })
        return rows
    }

    private func more(_ s: RgSection, _ host: Host) -> [RgRow] {
        let k = host.settings
        switch s {
        case .image:
            let missing = store.status[host.id]?.info?.virtualDisplay == false && k.display != .physical
            var r = toggle("ecranvirtuel", String(localized: "Écran virtuel"), SettingsText.virtualDisplayHelp, k.display != .physical) { on in edit(host) { $0.display = on ? .match : .physical } }
            if missing { r.below = AnyView(RgWarn(String(localized: "Le pilote d'écran virtuel ne répond pas sur l'ordinateur : vous verrez ses écrans tels quels."))) }
            return [r]
        case .son:
            return [toggle("spatial", String(localized: "Audio spatial dans les AirPods"), String(localized: "Le 5.1 ou le 7.1 du jeu, autour de vous ; sans suivi de la tête."), prefs.spatialAudio) { prefs.spatialAudio = $0; route = .current },
                    toggle("retard", String(localized: "Prévenir d'un son en retard"), String(localized: "AirPods, enceintes Bluetooth, AirPlay : une alerte au-delà de 40 ms ajoutées."), prefs.latencyAlert) { prefs.latencyAlert = $0 }]
        case .commandes: return pad(host)
        case .fiche: return access(host)
        default: return []
        }
    }

    /// La manette à l'écran, puis ce qui vaut pour toutes les manettes.
    private func pad(_ host: Host) -> [RgRow] {
        let k = host.settings
        var rows = [
            choice("padforme", ScreenPadText.name, String(localized: "Complète : une manette Xbox entière. Simple : le stick gauche, la croix, A, B, X, Y et Menu. Le petit bouton en haut de la manette passe de l'une à l'autre."),
                   ScreenPadLayout.allCases.map(\.label), ScreenPadLayout.allCases.firstIndex(of: k.screenPadLayout)) { i in edit(host) { $0.screenPadLayout = ScreenPadLayout.allCases[i] } },
            choice("padtaille", String(localized: "Taille"), String(localized: "Toucher deux fois un stick l'enfonce (L3, R3). Plus le doigt touche une gâchette bas, plus elle s'enfonce."),
                   ScreenPadSize.allCases.map(\.label), ScreenPadSize.allCases.firstIndex(of: k.screenPadSize)) { i in edit(host) { $0.screenPadSize = ScreenPadSize.allCases[i] } },
        ]
        let part = Int((k.screenPadOpacity * 100).rounded()), words = LanguageChoice.effective == "fr" ? "\(part)\u{A0}%" : "\(part)%"
        var clear = RgRow(id: "padopacite", title: String(localized: "Opacité"), help: String(localized: "Un bouton touché s'allume toujours, même quand la manette est très transparente."))
        clear.stack = true
        clear.control = AnyView(HStack(spacing: 18) {
            RgSlider(label: String(localized: "Opacité"), spoken: words, value: (k.screenPadOpacity - 0.2) / 0.8, step: 0.0625) { v, done in
                if done { edit(host) { $0.screenPadOpacity = ((0.2 + v * 0.8) * 20).rounded() / 20 } }
            }
            KNText(words, .custom(20, leading: 1, tracking: -0.06, mono: true), maxLines: 1).frame(minWidth: 64, alignment: .trailing)
        })
        rows.append(clear)
        if PadHaptics.available {
            rows.append(choice("haptique", String(localized: "Retour haptique"), String(localized: "Un clic à chaque appui ; un tic quand un stick quitte le centre, change de direction ou arrive en butée."),
                               ScreenPadHaptics.allCases.map(\.label), ScreenPadHaptics.allCases.firstIndex(of: k.screenPadHaptics)) { i in edit(host) { $0.screenPadHaptics = ScreenPadHaptics.allCases[i] } })
        }
        rows.append(toggle("vibrations", String(localized: "Vibrations"), PadHaptics.available
            ? String(localized: "Renvoyées par le jeu, sur chaque manette, et sur l'iPhone quand la manette à l'écran est affichée.")
            : String(localized: "Renvoyées par le jeu, sur chaque manette."), prefs.rumble) { prefs.rumble = $0 })
        rows.append(toggle("combinaison", String(localized: "Barre avec L1 + R1 + Start + Select"), String(localized: "Ouvre la barre de session depuis la manette, sans toucher l'écran."), prefs.menuCombo) { prefs.menuCombo = $0 })
        // Face à une Station Mac, ⌘ part comme ⌘ ; sans clavier branché, un iPhone n'a pas de ⌘.
        if !host.isMac, tablet || GCKeyboard.coalesced != nil {
            rows.append(toggle("cmd", String(localized: "⌘ envoyée comme Ctrl"), String(localized: "Clavier externe : ⌘C fait Ctrl+C sur l'ordinateur."), k.commandAsControl) { on in edit(host) { $0.commandAsControl = on } })
        }
        return rows
    }

    /// Le compte de la Station, et le nouveau mot de passe s'il est refusé.
    private func access(_ host: Host) -> [RgRow] {
        let has = store.password(for: host) != nil
        var who = RgRow(id: "compte", title: StationText.account, help: store.ownDevice(host) ? StationText.ownAccess
            : has ? (tablet ? String(localized: "Mot de passe dans le Trousseau de cet iPad.") : String(localized: "Mot de passe dans le Trousseau de cet iPhone."))
            : String(localized: "Mot de passe introuvable : retirez puis ajoutez de nouveau l'ordinateur."))
        who.control = AnyView(RgState(host.username))
        who.beside = true
        guard store.status[host.id]?.problem == .passwordRefused else { return [who] }
        var fresh = RgRow(id: "motdepasse", title: StationText.newPassword, help: StationText.passwordHelp)
        fresh.stack = true
        fresh.control = AnyView(RgColumns(alignment: .bottom, spacing: 8, gap: 10) {
            KNField(prompt: StationText.password, text: $password, secure: true) { save(host) }.rgWidth(340)
            KNButton(StationText.save, kind: .primary, size: .small) { save(host) }.disabled(password.isEmpty)
        })
        return [who, fresh]
    }

    private func save(_ host: Host) {
        guard !password.isEmpty else { return }
        store.updatePassword(password, for: host)
        password = ""
    }

    // MARK: Ce que l'on demande

    /// En session, ce qui peut s'appliquer tout de suite s'applique, à partir de l'ordinateur
    /// tel que la liste l'a (un nom, une couleur ou un profil y sont peut-être déjà changés).
    private func edit(_ host: Host, _ change: (inout ConnectionSettings) -> Void) {
        let kept = host.settings.keepLastImage
        if let live = app.session, live.host.id == host.id { live.settingsReturned(); live.edit(change) } else if var h = store.host(host.id) { change(&h.settings); store.update(h) }
        if kept, store.host(host.id)?.settings.keepLastImage == false { store.imagery.forgetLast(host) }
    }

    private func act(_ a: ComputerDesk.Act, _ host: Host) {
        guard !station.act(a, host, store: store, console(host)) else { return }
        let live = app.session.flatMap { $0.host.id == host.id ? $0 : nil }
        switch a {
        case let .profile(p): if let live { live.settingsReturned(); live.select(p) } else { app.apply(p, to: host) }
        case .test: if live != nil { live?.runAutoTest() } else { app.autoTest.open(host, origin: .settings) }
        case let .hdr(on): if let live { live.setHDR(on) } else { edit(host) { $0.hdr = on } }
        case .admin: app.openAdmin(host)
        case .remove: app.settingsPage = nil; app.remove(.computer(host))
        case .shareStart: share(live, .share)
        case .shareCopy:
            UIPasteboard.general.string = station.share.text("share.url") ?? station.share.text("share.link") ?? station.share.text("share.code")
            station.during("copie") { try? await Task.sleep(for: .seconds(2)) }
        case .lend: lend(host, live)
        case let .microphone(on):
            if let live { return live.setMicrophone(on) }
            guard on else { return edit(host) { $0.microphone = false } }
            MicrophoneAccess.request { granted in
                micDenied = !granted
                if granted { edit(host) { $0.microphone = true } }
            }
        case let .open(s): section = s.rawValue
        default: break
        }
    }

    /// Prêter se fait depuis la session : son panneau, ou l'accueil d'où l'ouvrir.
    private func lend(_ host: Host, _ live: SessionController?) {
        if live != nil { return share(live, .lend) }
        app.settingsPage = nil
        app.selected = host.id
        app.lending = host
    }

    private func share(_ live: SessionController?, _ tab: SharingFacts.Tab) {
        guard let live else { return }
        app.settingsPage = nil
        live.sharingTab = tab
        live.openPanel(.share)
    }
}

/// « Redémarrer » ou « Mettre à jour » pendant que quelqu'un s'en sert : on demande d'abord.
private struct StationQuestion: ViewModifier {
    let host: Host
    @ObservedObject var store: HostStore
    func body(content: Content) -> some View {
        let c = store.stationConfirm.flatMap { $0.hostID == host.id ? $0 : nil }
        content.alert(c?.title ?? "", isPresented: Binding(get: { c != nil }, set: { if !$0 { store.stationConfirm = nil } }), presenting: c) { c in
            Button(c.confirmLabel, role: .destructive) {
                store.stationConfirm = nil
                if c.kind == .restart { store.restartStation(host, force: true) } else { store.updateStation(host, force: true) }
            }
            Button(StationText.cancel, role: .cancel) { store.stationConfirm = nil }
        } message: { c in Text(c.message) }
    }
}

/// Une question de la Station, et une vidéo reçue : à lire ici, ou à ranger.
private struct StationAsking: ViewModifier {
    @ObservedObject var station: StationDesk
    func body(content: Content) -> some View {
        content
            .alert(station.question?.words ?? "", isPresented: Binding(get: { station.question != nil }, set: { if !$0 { station.question?.answer(false) } })) {
                Button(String(localized: "Continuer")) { station.question?.answer(true) }
                Button(String(localized: "Annuler"), role: .cancel) { station.question?.answer(false) }
            }
            // La page quittée : la question reste sans accord.
            .onDisappear { station.question?.answer(false) }
            .sheet(item: $station.received) { r in
                if r.play { VideoSheet(file: r.file).ignoresSafeArea() } else { ShareSheet(items: [r.file]).ignoresSafeArea() }
            }
    }
}

private struct VideoSheet: UIViewControllerRepresentable {
    let file: URL
    func makeUIViewController(context: Context) -> AVPlayerViewController {
        let c = AVPlayerViewController()
        c.player = AVPlayer(url: file)
        c.player?.play()
        return c
    }
    func updateUIViewController(_ c: AVPlayerViewController, context: Context) {}
    static func dismantleUIViewController(_ c: AVPlayerViewController, coordinator: ()) { c.player?.pause() }
}

// MARK: - Le réseau de l'appareil

/// Le lien de l'appareil en ce moment : Ethernet, Wi-Fi ou données mobiles.
@MainActor
final class SettingsLink: ObservableObject {
    enum Kind { case unknown, ethernet, wifi, cellular, offline }

    @Published private(set) var kind: Kind = .unknown
    private let monitor = NWPathMonitor()

    init() {
        #if DEBUG
        // `-demoLink wifi|ethernet` : le lien affiché (captures, aides de PyroWave).
        if let demo = UserDefaults.standard.string(forKey: "demoLink") {
            kind = demo == "ethernet" ? .ethernet : .wifi
            return
        }
        #endif
        monitor.pathUpdateHandler = { [weak self] path in
            let kind: Kind = path.status != .satisfied ? .offline
                : path.usesInterfaceType(.wiredEthernet) ? .ethernet
                : path.usesInterfaceType(.wifi) ? .wifi
                : path.usesInterfaceType(.cellular) ? .cellular : .unknown
            Task { @MainActor in self?.kind = kind }
        }
        monitor.start(queue: DispatchQueue(label: "fr.leslignesclaires.kybernow.settings-link"))
    }

    deinit { monitor.cancel() }

    var label: String {
        switch kind {
        case .unknown: return String(localized: "Réseau")
        case .ethernet: return "Ethernet"
        case .wifi: return "Wi-Fi"
        case .cellular: return String(localized: "Données mobiles")
        case .offline: return String(localized: "Hors réseau")
        }
    }
}
