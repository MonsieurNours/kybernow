// Les deux pages de réglages de l'Apple TV, branchées sur l'app : un
// ordinateur, et ce qui vaut pour tous (docs/link-ui.md). Leur dessin est dans
// ReglagesTV.swift, leurs lignes dans ReglagesDeskTV.swift.

import AVFoundation
import Combine
import KyberKit
import Network
import SwiftUI

/// Le lien de l'Apple TV en ce moment.
@MainActor final class TVLink: ObservableObject {
    @Published private(set) var wired: Bool?
    private let monitor = NWPathMonitor()
    init() {
        #if DEBUG
        // `-demoLink Wi-Fi|Ethernet` : le lien affiché (captures, aides de PyroWave).
        if let demo = UserDefaults.standard.string(forKey: "demoLink") { wired = demo == "Ethernet"; return }
        #endif
        monitor.pathUpdateHandler = { [weak self] p in
            let w: Bool? = p.usesInterfaceType(.wiredEthernet) ? true : p.usesInterfaceType(.wifi) ? false : nil
            Task { @MainActor in self?.wired = w }
        }
        monitor.start(queue: .global())
    }
    deinit { monitor.cancel() }
}

@MainActor extension TVOwn {
    init(_ p: Preferences) {
        self.init(matches: p.matchFrameRate, spatial: p.spatialAudio, late: p.latencyAlert, backMenu: p.menuBack, combo: p.menuCombo, rumble: p.rumble,
                  padSpeed: Preferences.PadMouseSpeed.allCases.firstIndex(of: p.padMouseSpeed) ?? 1, guide: p.guideButton == .game ? 0 : p.guideButton == .longPress ? 1 : 2, order: p.padOrderFixed ? 1 : 0) { id, v in
            switch id {
            case "caler": p.matchFrameRate = v == 1
            case "spatial": p.spatialAudio = v == 1
            case "retard": p.latencyAlert = v == 1
            case "menuretour": p.menuBack = v == 1
            case "menucombo": p.menuCombo = v == 1
            case "vibrations": p.rumble = v == 1
            case "padsouris": p.padMouseSpeed = Preferences.PadMouseSpeed.allCases[v]
            case "guide": p.guideButton = v == 0 ? .game : v == 1 ? .longPress : .system
            case "ordre": p.padOrderFixed = v == 1
            default: break
            }
        }
    }
}

// MARK: - Un ordinateur

/// La page d'un ordinateur, d'après ses valeurs : la même dans l'app et dans la vitrine.
struct TVComputerPage: View {
    let desk: ComputerDesk
    let own: TVOwn
    let place: TVSettingsPlace
    /// Le code d'Admin, à scanner.
    var admin: String?
    var extra: [TVSetting] = []
    /// Le test d'Auto, dit à la place de l'explication : l'étape en cours, ou pourquoi il n'a pas abouti.
    var test: TVSettingsWords?
    let close: () -> Void
    var body: some View {
        TVSettingsFrame(place: place, title: title, alive: desk.alive, groups: groups, settings: { rows(RgSection(rawValue: $0) ?? .image) }, closed: closed, foot: { $0 == "apps" || $0 == "pret" ? (tvs("setThisUpOnA"), tvs("titlesFriendsAndTimeSlots")) : nil },
                        words: words, close: close) { preview($0) } extra: { aim in
            if test == nil, aim.section == "image", !["agrandir", "nettete", "garder", "caler", "ecranvirtuel"].contains(aim.setting) { TVEffects(desk: tried(aim)) }
        }
        .knTheme(desk.tint, alwaysDark: true)
    }

    private func rows(_ s: RgSection) -> [TVSetting] { s == .fiche ? extra : desk.tvRows(s, own: own) }
    private func title(_ p: TVSettingsPlace) -> (String, String) {
        guard let s = RgSection(rawValue: p.section), p.level > 0 else { return (desk.name, tvs("yourComputer")) }
        return p.level == 1 ? (s == .fiche ? tvs("yourComputer") : desk.name, desk.tvTitle(s)) : (desk.tvTitle(s), rows(s).first { $0.id == p.setting }?.name ?? "")
    }
    private var groups: [TVSettingsGroup] {
        func items(_ l: [RgSection]) -> [TVSetting] { l.map { s in TVSetting(id: s.rawValue, name: desk.tvTitle(s), help: desk.tvAbout(s), icon: s.icon, locked: shut(s)) } }
        return [.init(id: 0, title: tvs("thisTv"), items: items(RgSection.device)), .init(id: 1, title: desk.name, computer: true, items: items(RgSection.computer + (extra.isEmpty ? [] : [.fiche])))]
    }
    /// Éteint, tout ce qui est à l'ordinateur attend, la veille aussi : son réveil est là.
    private func shut(_ s: RgSection) -> Bool {
        guard s.onComputer else { return false }
        if desk.lock == .offline { return true }
        return switch desk.lock(s) { case nil, .loading?, .lent?: false; default: true }
    }
    private func closed(_ id: String) -> TVClosed? {
        guard let s = RgSection(rawValue: id), shut(s) else { return nil }
        let back = TVSetting(id: "retour", name: tvs("back"), kind: .button, choose: { _ in place.up() })
        if desk.lock == .offline {
            let state = desk.waking?.state ?? .repos, by = desk.waking?.by ?? desk.wakers.last?.name ?? ""
            let v = ["c": desk.name, "par": by], known = Ecran.known("settings", "wake.\(state.rawValue)T")
            let text = state == .repos ? tvs("itsSettingsWillBeBack") : desk.wakeText ?? known.map { _ in rg("wake.\(state.rawValue)T", v) } ?? rg("wake.\(state.rawValue)", v)
            let wake = TVSetting(id: "reveiller", name: state == .envoi ? rg("wake.envoi") : state == .attente ? (by.isEmpty ? rg("wake.envoi") : rg("wake.attente", v)) : state == .rien ? rg("wake.encore") : tvs("wake"),
                                 off: state == .envoi || state == .attente, stands: true, choose: { _ in desk.act(.wake) })
            return TVClosed(title: tvs("isOffline", ["n": desk.name]), text: text, actions: (desk.canWake ? [wake] : []) + [back])
        }
        if case let .other(title, text)? = desk.lock { return TVClosed(title: title, text: text, actions: [back]) }
        return TVClosed(title: tvs("theseSettingsNeedATrusted"), text: tvs("youCanChooseYourPicture"), actions: [back])
    }

    private func words(_ a: TVAim) -> TVSettingsWords {
        if let test, a.section == "image", a.level > 0 { return test }
        guard let s = RgSection(rawValue: a.section) else { return .init(title: "", text: "") }
        let whole = tvs(s.onComputer ? "forAllYourDevices" : "forThisTvOnly")
        guard a.level > 0, !shut(s) else { return .init(title: desk.tvTitle(s), text: desk.tvAbout(s), note: whole) }
        guard let r = rows(s).first(where: { $0.id == a.setting }) else { return .init(title: desk.tvTitle(s), text: desk.tvAbout(s), note: whole) }
        if a.level == 2, case let .choice(o, now) = r.kind, let i = a.option, let one = o[safe: i] {
            return .init(title: one.name, text: one.help, note: one.refused ? tvs("notPossibleHere") : i == now ? tvs("rightNow") : "")
        }
        var note = r.note
        if a.level == 1, a.setting == "debit" {
            note = desk.settings.profile == nil && desk.picture.mbps != desk.usualBase ? tvs("setByHand") : tvs("chosenBy", ["p": rg("profils.noms.\(ComputerDesk.tvProfiles.firstIndex(of: desk.base ?? .jeu) ?? 0)")])
        }
        return .init(title: r.name, text: r.help, note: note)
    }

    private func tried(_ a: TVAim) -> ComputerDesk {
        guard a.level == 2, let s = RgSection(rawValue: a.section), let r = rows(s).first(where: { $0.id == a.setting }) else { return desk }
        if case let .choice(o, _) = r.kind, a.option.flatMap({ o[safe: $0] })?.refused != false { return desk }
        return desk.trying(s, a.setting, a.option, own: own)
    }

    @ViewBuilder private func preview(_ a: TVAim) -> some View {
        let s = RgSection(rawValue: a.section) ?? .image
        if s == .fiche { TVComputerFacts(desk: desk, admin: a.setting == "admin" ? admin : nil) }
        else if s == .image {
            let d = tried(a), up = a.setting == "agrandir" || a.setting == "nettete"
            TVGlass(desk: d, text: d.settings.profile == .bureau || d.picture.colours == 1, upscale: up ? (d.upscale.on, a.setting == "nettete" ? a.option ?? d.upscale.sharpness : d.upscale.sharpness) : nil)
        } else { desk.tvScene(s, a.setting, a.option) }
    }
}

/// Ce que l'on sait de l'ordinateur ; sur « Voir Admin », son code à scanner.
private struct TVComputerFacts: View {
    let desk: ComputerDesk
    let admin: String?
    @Environment(\.kn) private var kn
    var body: some View {
        if let admin {
            TVSheet(align: .center) {
                VStack(spacing: 22) {
                    SessionQR(link: admin).frame(width: 340, height: 340).environment(\.knUnit, 1).environment(\.sessionSizes, .tele(1))
                    KNText(StationText.adminScan, .custom(28, leading: 1.35), color: kn.textSecond, align: .center)
                    KNText(admin, .custom(24, leading: 1.2, tracking: -0.04, mono: true), color: kn.muted, maxLines: 1)
                }
            }
        } else {
            TVFacts(title: desk.name, rows: [(StatsText.system, desk.os), (StatsText.graphics, desk.gpu ?? "–"), ("KyberNow Station", desk.stationVersion ?? "–"), (StatsText.address, desk.address)])
        }
    }
}

struct TVComputerSettings: View {
    let hostID: UUID
    /// Ouverts par-dessus une session : la refermer y revient.
    var onClose: (() -> Void)?
    var live: SessionController?
    @EnvironmentObject private var app: AppModel
    @EnvironmentObject private var store: HostStore
    @ObservedObject private var prefs = Preferences.shared
    @StateObject private var station = StationDesk()
    @StateObject private var link = TVLink()
    @ObservedObject var auto: AutoTestModel
    @State private var place = TVSettingsPlace()
    @State private var asked: String?
    @State private var typing = false
    @State private var presented: String?
    /// Le résultat gardé avant le test en cours : changé, c'est qu'on l'a appliqué.
    @State private var tested: String?

    private func close() { if let onClose { onClose() } else { app.screen = .home } }

    var body: some View {
        if let host = store.host(hostID) { page(host) } else { Color.clear.onAppear(perform: close) }
    }

    private func page(_ host: Host) -> some View {
        let d = desk(host), now = store.status[host.id]
        return TVComputerPage(desk: d, own: TVOwn(prefs), place: place, admin: store.adminURL(for: host)?.absoluteString, extra: card(host), test: testing(host), close: close)
            .disabled(typing)
            .overlay {
                if typing {
                    TVPasswordAgain(host: host, save: { store.updatePassword($0, for: host); typing = false }) { typing = false }
                }
            }
            .tvAsk(question(host))
            .onAppear {
                if let s = app.settingsSection.desk { place.kept[""] = s.rawValue; if s != .image || live != nil { place.open(section: s.rawValue) } }
            }
            // Le test d'Auto se suit ici ; fini ou raté, sa page prend le relais (`AutoTestPresenter`) : rien ne
            // change avant « Appliquer ». Remonter pendant qu'il tourne l'arrête.
            .onChange(of: auto.panel) { old, now in
                guard now == nil, old?.origin == .settings, old?.hostID == host.id, place.busy else { return }
                place.busy = false
                guard store.host(host.id)?.settings.autoResult != tested else { return }
                place.level = 1
                place.say(tvs("chosenByTheTestJust"))
            }
            .onChange(of: place.level) { _, l in if l < 2 { place.busy = false; stopTest(host) } }
            .onDisappear { stopTest(host) }
            // Un droit donné ou retiré dans Admin pendant qu'on est sur la page.
            .onChange(of: store.rights(host)) { _, r in if r != station.rights { Task { await read(host) } } }
            .onReceive(NotificationCenter.default.publisher(for: UIApplication.didBecomeActiveNotification)) { _ in Task { await read(host) } }
            .task(id: now?.online == true) {
                await read(host)
                while station.failed != nil, !Task.isCancelled { try? await Task.sleep(for: .seconds(6)); if !Task.isCancelled { await read(host) } }
            }
            .task(id: place.focusedSection) { await read(host) }
            .task(id: "\(String(describing: now?.problem))") { presented = now?.problem == .certificateChanged ? await store.presentedFingerprint(of: host) : nil }
    }

    private func mine(_ host: Host) -> Bool { auto.panel?.origin == .settings && auto.panel?.hostID == host.id }
    private func testing(_ host: Host) -> TVSettingsWords? {
        guard mine(host) else { return nil }
        switch auto.phase {
        case let .running(steps):
            let i = steps.firstIndex { $0.state == .running } ?? 0
            return .init(title: tvs("testRunning"), text: steps[safe: i]?.title ?? "", note: "\(i + 1) / \(max(5, steps.count))")
        case .done, .failed: return nil
        }
    }
    private func stopTest(_ host: Host) { if mine(host), case .running = auto.phase { auto.cancel() } }

    private func read(_ host: Host) async {
        guard !store.demo else { return }
        await station.load(console(host), host.id)
        if let s = place.focusedSection.flatMap(RgSection.init(rawValue:)) { await station.load(s, console(host)) }
    }
    /// En démonstration, personne au bout : rien ne part sur le réseau.
    private func console(_ host: Host) -> ConsoleClient? { store.demo || store.status[host.id]?.online == false ? nil : store.console(for: host) }

    // MARK: Ce que l'on sait

    private func desk(_ host: Host) -> ComputerDesk {
        let status = store.status[host.id], info = status?.info, s = host.settings, tv = TVDisplay.native
        let caps = DecoderCapabilities.current, hdr = s.hdrState(info, screenHDR: app.screenHDR), relay = store.viaRelay(host)
        var d = ComputerDesk(name: host.name, os: info?.os ?? host.os ?? "–", screen: .init(width: tv.width, height: tv.height, hz: tv.refresh))
        d.device = .tv
        (d.here, d.hereInline) = (tvs("thisTv"), tvs("thisTv2"))
        d.tint = host.crystal
        d.alive = status?.online != false
        d.isMac = host.isMac
        d.isWindows = (info?.os ?? host.os ?? "").contains("Windows")
        d.gpu = info?.gpu
        d.address = "\(host.address):\(host.consolePort)"
        d.stationVersion = info?.stationVersion
        d.settings = s
        d.link = relay ? .relay : link.wired == true ? .cable : .wifi
        if let r = s.auto, r.sameNetwork(relay ? "relay" : CurrentNetwork.name) {
            d.limit = RgJSON(text: r.json).any("measures.bandwidth.mbps").flatMap { ($0 as? NSNumber)?.doubleValue }.map { Int($0.rounded()) }
        }
        d.refused["av1"] = tvs("thisTvCantDecodeAv1")
        if !caps.hevc { d.refused["hevc"] = String(localized: "Cette Apple TV ne le décode pas en matériel.") }
        d.pyrowave = caps.pyrowave && info?.pyrowave?.available == true
        if !caps.pyrowave { d.refused["pyrowave"] = String(localized: "Cette Apple TV ne sait pas décoder PyroWave.") } else if info != nil, !d.pyrowave { d.refused["pyrowave"] = d.t("formats.pyroNon") }
        d.hdrShown = hdr.shown
        d.hdrRefused = hdr.shown && !hdr.available ? HDRText.help(hdr) : nil
        d.padsRefused = host.gamepadsAvailable ? nil : LinkText.controllersUnavailable
        d.cameraShown = host.cameraOffered == true
        d.noVirtual = info?.virtualDisplay == false
        let route = AudioRoute.current
        if s.audio == .surround51 && route.channels < 6 || s.audio == .surround71 && route.channels < 8 { d.soundNote = String(localized: "Il faut un ampli qui le porte ; sinon, le son est mixé en stéréo") }
        if link.wired == false, d.picture.mbps > 150, d.picture.codec != .pyrowave { d.rateNote = String(localized: "En Wi-Fi, 50 à 80 Mbit/s suffisent en 4K60 ; en Ethernet, jusqu'à 150.") }
        if let l = LastSessionSummary(host), let median = l.median { d.last = .init(when: l.when, median: median, p95: l.p95, chain: nil) }
        station.fill(&d, host, info, status, store: store, names: [UIDevice.current.name], live: live != nil)
        d.inSession = live != nil
        d.edit = { edit(host, $0) }
        d.put = { station.put(console(host), host.id, $0, $1, $2, $3) }
        d.act = { act($0, host) }
        return d
    }

    /// Ce que l'on sait de lui, et ce qui l'éloigne d'ici : à la suite des rubriques.
    private func card(_ host: Host) -> [TVSetting] {
        let info = store.status[host.id]?.info, problem = store.status[host.id]?.problem
        func fact(_ id: String, _ name: String, _ value: String, _ help: String = "") -> TVSetting { TVSetting(id: id, name: name, help: help, value: value, kind: .fact) }
        var r = [TVSetting(id: "admin", name: StationText.openAdmin, help: StationText.adminScan, kind: .fact)]
        if problem == .certificateChanged, let presented {
            r.append(TVSetting(id: "confiance", name: StatsText.trust, help: LinkText.problem(.certificateChanged) + " " + StatsText.presented + " " + Fingerprint.short(presented) + ". " + StatsText.compare, kind: .button) { _ in store.trust(fingerprint: presented, for: host) })
        }
        if problem == .passwordRefused { r.append(TVSetting(id: "motdepasse", name: StationText.newPassword, help: StationText.passwordHelp, kind: .button) { _ in typing = true }) }
        r.append(fact("compte", StationText.account, host.username, store.ownDevice(host) ? StationText.ownAccess : ""))
        r.append(fact("systeme", StatsText.system, info?.os ?? host.os ?? "–"))
        r.append(fact("empreinte", StatsText.fingerprint, host.consoleFingerprint.map(Fingerprint.short) ?? "–", StatsText.compare))
        if let mac = SettingsText.wakeAddress(host) { r.append(fact("mac", SettingsText.wakeTitle, mac, SettingsText.wakeHelp)) }
        if let l = LastSessionSummary(host), let m = l.median { r.append(fact("derniere", rg("lastSession.titre"), LinkFormat.decimal(m) + " ms", l.when)) }
        // Pas pendant une session : il disparaîtrait sous elle.
        if live == nil { r.append(TVSetting(id: "retirer", name: StationText.remove, help: String(localized: "Ses accès sont effacés de cette Apple TV."), kind: .button) { _ in asked = "remove" }) }
        return r
    }

    /// Retirer, interrompre l'appareil connecté, ou l'accord que demande la Station : « Annuler » a le focus.
    private func question(_ host: Host) -> TVQuestion? {
        if asked == "remove" {
            return TVQuestion(id: "remove", title: StationText.removeQuestion(host.name), action: StationText.removeConfirm, cancel: StationText.cancel) { yes in
                asked = nil
                if yes { store.remove(host); close() }
            }
        }
        if let q = station.question { return TVQuestion(id: "station.ask", title: q.words, action: String(localized: "Continuer"), cancel: StationText.cancel) { q.answer($0) } }
        if let c = store.stationConfirm, c.hostID == host.id {
            return TVQuestion(id: "station", title: c.title, message: c.message, action: c.confirmLabel, cancel: StationText.cancel) { yes in
                store.stationConfirm = nil
                guard yes else { return }
                if c.kind == .restart { store.restartStation(host, force: true) } else { store.updateStation(host, force: true) }
            }
        }
        return nil
    }

    // MARK: Ce que l'on demande

    private func edit(_ host: Host, _ change: (inout ConnectionSettings) -> Void) {
        guard var h = store.host(host.id) else { return }
        let kept = h.settings.keepLastImage
        change(&h.settings)
        store.update(h)
        if kept, !h.settings.keepLastImage { store.imagery.forgetLast(h) }
    }

    /// Pendant une session, le test attend sa fin : il mesurerait le réseau occupé par l'image. La page se ferme, et l'avis le dit.
    private func test(_ host: Host) {
        if let live { close(); return live.runAutoTest() }
        place.busy = true
        tested = host.settings.autoResult
        place.setting = "profil"
        place.level = 2
        auto.open(host, origin: .settings)
    }

    private func act(_ a: ComputerDesk.Act, _ host: Host) {
        switch a {
        case let .profile(p):
            if p == .auto, host.settings.auto == nil { return test(host) }
            auto.choose(p, for: store.host(host.id) ?? host, origin: .settings)
        case .test: test(host)
        case let .hdr(on): edit(host) { $0.hdr = on }
        case .admin: place.kept[RgSection.fiche.rawValue] = "admin"; place.open(section: RgSection.fiche.rawValue)
        case .remove: if live == nil { asked = "remove" }
        default: _ = station.act(a, host, store: store, console(host))
        }
    }
}

extension TVSettingsPlace {
    /// La rubrique ouverte : c'est elle que l'on relit.
    var focusedSection: String? { level > 0 ? section : nil }
}

extension ComputerSection {
    /// Les anciennes rubriques, là où elles sont maintenant.
    var desk: RgSection? {
        switch self {
        case .picture: .image
        case .sound: .son
        case .controls: .commandes
        case .network: .connexion
        case .statistics, .station: .fiche
        }
    }
}

/// Le nouveau mot de passe de la Station, tapé au clavier de l'Apple TV ou de l'iPhone.
private struct TVPasswordAgain: View {
    let host: Host
    let save: (String) -> Void
    let close: () -> Void
    @State private var text = ""
    @FocusState private var focus: String?
    @Environment(\.kn) private var kn
    var body: some View {
        ZStack {
            KN.color(0x05070A, 0.72)
            VStack(alignment: .leading, spacing: 30) {
                KNText(StationText.newPassword, .title(50))
                KNText(LinkText.problem(.passwordRefused), .body(28), color: kn.warn)
                SecureField(StationText.password, text: $text).focused($focus, equals: "texte")
                HStack(spacing: 18) {
                    TVItem(title: StationText.save, id: "garder", focus: $focus, look: .primary, enabled: !text.isEmpty) { save(text) }
                    TVItem(title: StationText.cancel, id: "annuler", focus: $focus, action: close)
                }
            }
            .padding(EdgeInsets(top: 64, leading: 70, bottom: 50, trailing: 70))
            .frame(width: 1120, alignment: .leading)
            .background { RoundedRectangle(cornerRadius: 28, style: .circular).fill(kn.surface) }
        }
        .frame(width: 1920, height: 1080)
        .tvKeepsFocus($focus, "texte", once: true)
        .onExitCommand(perform: close)
        .onAppear { TVBusy.shared.set("motdepasse", true) }
        .onDisappear { TVBusy.shared.set("motdepasse", false) }
    }
}
