// Une partie avec une console PlayStation sur l'Apple TV (textes :
// docs/link-ui.md, « Consoles PlayStation »). Même API que la classe du Mac
// (apps/macos/KyberNow/PlayStationSession.swift), que le magasin partagé
// (PlayStation.swift) crée et tient ; l'écran est celui d'une session
// d'ordinateur : l'image seule dans un GCEventViewController, le menu par le
// bouton Retour de la télécommande ou par Options + Create + L1 + R1 tenus
// 250 ms (la « barre de la partie » des autres apps).
//
// Les manettes vont au lecteur de manettes du cœur (`GamepadBridge`, mode
// console) : menu ouvert, le cœur envoie une manette au repos à la console,
// et la manette pilote KyberNow par le focus de tvOS. Le téléviseur passe en
// HDR10 quand la partie le demande (comme pour un ordinateur), à la
// fréquence des images demandée si « Caler le téléviseur sur la session »
// est actif. Agrandissement MetalFX en SDR, à partir de tvOS 27.2.

import AVKit
import Combine
import GameController
import KyberKit
import SwiftUI

@MainActor
final class PlayStationSession: ObservableObject {
    enum Phase: Equatable {
        case connecting, streaming
        /// Fin : le texte à montrer (nil : fermée ici).
        case ended(String?)
    }

    /// La veille est retenue pendant la partie (`SleepGuard`), jusqu'à la carte de fin.
    @Published private(set) var phase: Phase = .connecting {
        didSet {
            let alive = if case .ended = phase { false } else { true }
            SleepGuard.hold(self, alive)
        }
    }
    /// Contenu protégé à l'écran de la console.
    @Published private(set) var cantDisplay = false
    @Published private(set) var menuOpen = false
    /// Les réglages de la console, ouverts depuis le menu.
    @Published var settingsOpen = false
    /// Mesures d'une seconde, et pertes depuis le début de la partie.
    @Published private(set) var stats: PlayStationPlay.Stats?
    @Published private(set) var lostTotal = 0
    @Published private(set) var repairedTotal = 0
    @Published private(set) var upscale: UpscaleReport?
    @Published private(set) var muted = false
    /// Par où passe la partie : puce « Par le relais », chemin des statistiques.
    @Published private(set) var path = RouteInfo.direct
    @Published private(set) var startedAt: Date?
    /// L'image est montrée (0,9 s après le début du flux, comme pour un
    /// ordinateur) : le passage s'ouvre ; nil pendant la connexion.
    @Published private(set) var revealedAt: Date?
    /// Le passage est dans la hiérarchie (il la quitte une fois ouvert).
    @Published private(set) var passageShown = true
    /// L'avis des raccourcis (docs/link-ui.md, « Avis à chaque session ») :
    /// « Retour : menu et raccourcis », en bas, à l'arrivée de la première
    /// image ; il remplace l'ancien rappel « Retour ou Options + Create + L1 + R1 : menu ».
    @Published private(set) var shortcutsReminder: ShortcutReminder?
    /// L'agrandissement vient de se couper tout seul.
    @Published private(set) var upscaleCut = false
    private var shortcutsReminderGeneration = 0

    let console: PlayStationConsole
    /// Images par seconde demandées (réglages).
    let requestedFps: Int
    /// HDR demandé à la console (puce « HDR » et téléviseur HDR).
    let hdr: Bool
    let streamView = StreamView(frame: CGRect(x: 0, y: 0, width: 1920, height: 1080))

    private let address: String
    private var remote: PlayStation.Remote?
    private let registered: String
    private let settings: String
    private var layout: String
    private let onEnd: (PlayStationSession, PlayStationPlay.End?) -> Void
    private var play: PlayStationPlay?
    private var end: PlayStationPlay.End?
    private var finished = false
    /// Mise en veille demandée ici : sa fin ne se dit pas.
    private var resting = false
    private var statsTask: Task<Void, Never>?
    private var displayCriteriaSet = false
    private static let revealDelay: TimeInterval = 0.9

    /// Mêmes paramètres que sur Mac ; `fullScreen` et `onFullScreen` n'ont pas
    /// cours sur un téléviseur (la partie est toujours en plein écran).
    init(console: PlayStationConsole, address: String, remote: PlayStation.Remote? = nil, registered: String, settings: String, layout: String, fullScreen: Bool,
         onFullScreen: @escaping (Bool) -> Void, onEnd: @escaping (PlayStationSession, PlayStationPlay.End?) -> Void) {
        self.console = console
        self.address = address
        self.remote = remote
        self.registered = registered
        self.settings = settings
        self.layout = layout
        self.onEnd = onEnd
        let s = try? JSONDecoder().decode(PSSettings.self, from: Data(settings.utf8))
        requestedFps = s?.fps ?? 60
        hdr = s?.hdr ?? false
        path = remote?.route ?? .direct
    }

    /// Le téléviseur accepte le HDR10 (le magasin partagé le demande au lancement).
    static var screenIsHDR: Bool { HDRDisplay.isHDR() }

    /// La partie à l'écran, puis la connexion.
    func open() {
        AppModel.current?.presentConsole(self)
        let pads = GamepadBridge.shared
        pads.attachConsole()
        pads.onMenuRequest = { [weak self] in self?.toggleMenu() }
        matchDisplay(true)

        let play = PlayStationPlay(view: streamView)
        play.onState = { [weak self] in self?.stateChanged($0) }
        play.onMenu = { [weak self] in self?.toggleMenu() }
        // Menu ouvert, la manette pilote KyberNow par le focus de tvOS : les
        // touches de navigation du cœur ne servent pas ici.
        play.onNavigate = { _ in }
        let s = try? JSONDecoder().decode(PSSettings.self, from: Data(settings.utf8))
        play.setUpscale(s?.upscaleSettings)
        play.onUpscaleCut = { [weak self] in self?.upscaleWasCut() }
        self.play = play
        if !play.start(address: address, registered: registered, settings: settings,
                       hevcDecoder: DecoderCapabilities.current.hevc, layout: layout) {
            stateChanged(.ended(.notPaired))
        }
    }

    /// Déjà à l'écran : rien à faire de plus sur un téléviseur.
    func bringToFront() {
        AppModel.current?.presentConsole(self)
    }

    /// La partie a l'écran (le menu Session du Mac ; toujours vrai ici).
    var isKey: Bool { true }

    func setLayout(_ json: String) {
        layout = json
        play?.setLayout(json)
    }

    func setUpscale(_ s: PSSettings) {
        play?.setUpscale(s.upscaleSettings)
    }

    func setIntensities(rumble: Int, triggers: Int) {
        play?.setIntensities(rumble: rumble, triggers: triggers)
    }

    // MARK: Menu

    func toggleMenu() {
        if menuOpen { closeMenu() } else { openMenu() }
    }

    func openMenu() {
        guard phase == .streaming, revealedAt != nil, !menuOpen else { return }
        hideShortcutsReminder()
        play?.setCaptured(true)
        GamepadBridge.shared.setCaptured(true)
        withAnimation(Theme.easeOut) { menuOpen = true }
    }

    func closeMenu() {
        guard menuOpen else { return }
        settingsOpen = false
        play?.setCaptured(false)
        GamepadBridge.shared.setCaptured(false)
        withAnimation(Theme.easeOut) { menuOpen = false }
    }

    func toggleMute() {
        muted.toggle()
        play?.muted = muted
    }

    /// « Mettre la console en veille » : la partie se termine ensuite, sans message.
    func goToRest() {
        guard phase == .streaming else { return }
        resting = true
        closeMenu()
        play?.gotoBed()
    }

    var sessionMinutes: Int { startedAt.map { Int(Date().timeIntervalSince($0) / 60) } ?? 0 }

    // MARK: États

    private func stateChanged(_ s: PlayStationPlay.State) {
        switch s {
        case .connecting:
            phase = .connecting
        case let .streaming(w, h, hdr):
            KyberLog.app.notice("PlayStation : image \(w)x\(h) \(hdr ? "HDR" : "SDR", privacy: .public)")
            phase = .streaming
            startStats()
            // Comme un ordinateur : l'image n'apparaît que 0,9 s après le
            // début du flux, puis le passage s'ouvre et quitte la hiérarchie.
            guard revealedAt == nil else { return }
            DispatchQueue.main.asyncAfter(deadline: .now() + Self.revealDelay) { [weak self] in
                guard let self, self.revealedAt == nil, self.phase == .streaming else { return }
                withAnimation(.timingCurve(0.2, 0.9, 0.1, 1, duration: 1.5)) { self.revealedAt = Date() }
                self.startedAt = Date()
                self.showShortcutsReminder()
                DispatchQueue.main.asyncAfter(deadline: .now() + 1.7) { [weak self] in self?.passageShown = false }
            }
        case let .cantDisplay(on):
            cantDisplay = on
        case let .ended(e):
            guard !finished else { return }
            end = e
            cantDisplay = false
            closeMenu()
            statsTask?.cancel()
            statsTask = nil
            let text = resting ? nil : PSText.end(e)
            phase = .ended(text)
            stopPlay()
            // La carte de fin : Home et les touches reviennent à l'app (le
            // pont restait en mode console jusqu'à « Fermer »).
            GamepadBridge.shared.detachConsole()
            if text == nil { close() }
        }
    }

    /// La liste de la partie (rubrique « Partie PlayStation ») : la
    /// télécommande, une manette branchée, Retour tel que réglé.
    var shortcutsContext: ShortcutContext {
        let prefs = Preferences.shared
        return ShortcutContext(device: .appletv, session: true, pad: GCController.controllers().contains { $0.extendedGamepad != nil },
                               console: true, backMenu: prefs.menuBack, combo: prefs.menuCombo)
    }

    /// Une fois le passage ouvert (1,5 s), 5 s en bas de l'image.
    private func showShortcutsReminder() {
        guard let reminder = Shortcuts.reminder(shortcutsContext) else { return }
        shortcutsReminderGeneration += 1
        let generation = shortcutsReminderGeneration
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) { [weak self] in
            guard let self, self.shortcutsReminderGeneration == generation, self.phase == .streaming, !self.menuOpen else { return }
            withAnimation(Theme.easeOut) { self.shortcutsReminder = reminder }
            DispatchQueue.main.asyncAfter(deadline: .now() + 5) { [weak self] in
                guard let self, self.shortcutsReminderGeneration == generation else { return }
                self.hideShortcutsReminder()
            }
        }
    }

    /// L'agrandissement s'est coupé tout seul : dit six secondes, une fois.
    private func upscaleWasCut() {
        withAnimation(Theme.easeOut) { upscaleCut = true }
        DispatchQueue.main.asyncAfter(deadline: .now() + 6) { [weak self] in
            withAnimation(Theme.easeOut) { self?.upscaleCut = false }
        }
    }

    private func hideShortcutsReminder() {
        shortcutsReminderGeneration += 1
        guard shortcutsReminder != nil else { return }
        withAnimation(Theme.easeOut) { shortcutsReminder = nil }
    }

    private func startStats() {
        guard statsTask == nil else { return }
        statsTask = PlayStationPart.statsLoop(play: { [weak self] in self?.play }, remote: { [weak self] in self?.remote }) { [weak self] second in
            guard let self else { return }
            if let route = second.route, route != self.path { self.path = route }
            if second.upscale != self.upscale { self.upscale = second.upscale }
            guard let s = second.stats else { return }
            self.lostTotal += s.lost
            self.repairedTotal += s.recovered
            self.stats = s
        }
    }

    /// Le téléviseur en HDR10 si la partie le demande ; à la fréquence des
    /// images demandée avec « Caler le téléviseur sur la session » ; rendu à
    /// la fin (`on` faux).
    private func matchDisplay(_ on: Bool) {
        guard let window = UIApplication.shared.connectedScenes.compactMap({ ($0 as? UIWindowScene)?.keyWindow }).first else { return }
        let prefs = Preferences.shared
        guard on, prefs.matchFrameRate || hdr else {
            if displayCriteriaSet {
                window.avDisplayManager.preferredDisplayCriteria = nil
                displayCriteriaSet = false
            }
            return
        }
        let rate = prefs.matchFrameRate ? requestedFps : TVDisplay.native.refresh
        guard let criteria = HDRDisplay.criteria(refresh: rate, width: 1920, height: 1080, hdr: hdr) else { return }
        window.avDisplayManager.preferredDisplayCriteria = criteria
        displayCriteriaSet = true
        KyberLog.app.notice("téléviseur : \(rate) Hz\(self.hdr ? ", HDR10" : "", privacy: .public) demandés pour la console")
    }

    /// Arrêt de la partie hors du fil principal (`kn_ps_stop` attend sa fin).
    private func stopPlay() {
        guard let play else { return }
        self.play = nil
        PlayStationPart.stop(play, keeping: remote)
        remote = nil
    }

    #if DEBUG
    /// Démonstration (`-screen consoleConnecting|consoleFirstFrames|consoleFailed`) :
    /// l'écran de connexion d'un ordinateur sur la scène de la console, sans console.
    func demoConnecting(_ step: String) {
        switch step {
        case "consoleFirstFrames": phase = .streaming
        case "consoleFailed": phase = .ended(PSText.end(.unreachable))
        default: phase = .connecting
        }
    }

    /// Démonstration (`-screen consoleMenu`) : le menu ouvert, sans console.
    func demoMenu() {
        phase = .streaming
        revealedAt = Date()
        passageShown = false
        startedAt = Date().addingTimeInterval(-23 * 60)
        stats = PlayStationPlay.Stats(width: 1920, height: 1080, hevc: true, hdr: hdr, targetKbps: 15_000, fps: 59.6, mbps: 12.4, lost: 0, recovered: 0)
        lostTotal = 3
        repairedTotal = 2
        upscale = UpscaleReport(state: .active(width: 3840, height: 2160), gpuMs: 0.9)
        menuOpen = true
    }
    #endif

    /// « Se déconnecter », « Fermer » après une fin, ou la fin voulue ici.
    func close() {
        guard !finished else { return }
        finished = true
        SleepGuard.hold(self, false)
        statsTask?.cancel()
        stopPlay()
        GamepadBridge.shared.onMenuRequest = nil
        GamepadBridge.shared.detachConsole()
        matchDisplay(false)
        streamView.detach()
        onEnd(self, end)
        AppModel.current?.consoleEnded(self)
    }
}
