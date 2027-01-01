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
    /// Le menu se retire encore : ce qui le dessine reste le temps qu'il parte.
    @Published private(set) var boardLingers = false
    /// Le panneau ouvert au-dessus de la barre.
    @Published var panel: SessionBarPart?
    /// Une page devant la partie : les manettes, les réglages de la console, les raccourcis.
    enum Sheet: Equatable { case pads, settings, shortcuts }
    @Published var sheet: Sheet?
    /// « Garder à l'écran » : les mesures en bas à droite.
    @Published var pinned = false
    /// Les débits de la demi-minute.
    private(set) var rates: [Double?] = Array(repeating: nil, count: 31)
    /// La dernière mesure que personne ne regardait.
    private var unread: PlayStationPlay.Stats?
    /// Les étapes de la connexion, la lumière dans la stèle.
    private(set) lazy var steps = CrystalSteps(.console, block: stage?.driver.block, reduced: UIAccessibility.isReduceMotionEnabled)
    private var stage: StageDirector? { AppModel.current?.stage }
    /// Le compte de la partie.
    var account: String? { AppModel.current.flatMap { a in a.playstation.chosenAccount(console).map(a.playstation.name) } }
    var padConnected: Bool {
        #if DEBUG
        if demoPad { return true }
        #endif
        return GCController.controllers().contains { $0.extendedGamepad != nil }
    }
    #if DEBUG
    private var demoPad = false
    #endif
    /// Mesures d'une seconde, et pertes depuis le début de la partie.
    @Published private(set) var stats: PlayStationPlay.Stats?
    @Published private(set) var lostTotal = 0
    @Published private(set) var repairedTotal = 0
    @Published private(set) var upscale: UpscaleReport?
    @Published private(set) var muted = false
    /// Par où passe la partie : puce « Par le relais », chemin des statistiques.
    @Published private(set) var path = RouteInfo.direct
    @Published private(set) var startedAt: Date?
    /// L'image est montrée, 0,9 s après le début du flux, comme pour un ordinateur : la stèle s'ouvre.
    @Published private(set) var revealed = false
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
        stage?.sessionBegins()
        AppModel.current?.presentConsole(self)
        steps.at(.connecting)
        let pads = GamepadBridge.shared
        pads.attachConsole()
        pads.onMenuRequest = { [weak self] in self?.toggleMenu() }
        // Les mêmes réglages qu'en session d'ordinateur.
        pads.menuFromRemote = Preferences.shared.menuBack
        matchDisplay(true)

        let play = PlayStationPlay(view: streamView)
        play.onState = { [weak self] in self?.stateChanged($0) }
        // La combinaison est suivie par le cœur ; coupée dans les réglages, elle n'ouvre rien.
        play.onMenu = { [weak self] in if Preferences.shared.menuCombo { self?.toggleMenu() } }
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
        guard phase == .streaming, revealed, !menuOpen else { return }
        hideShortcutsReminder()
        panel = nil
        if let s = unread { (stats, unread) = (s, nil) }
        play?.setCaptured(true)
        GamepadBridge.shared.setCaptured(true)
        menuOpen = true
    }

    func closeMenu() {
        guard menuOpen else { return }
        sheet = nil
        play?.setCaptured(false)
        GamepadBridge.shared.setCaptured(false)
        (menuOpen, panel) = (false, nil)
        linger()
    }

    private var boardClose: DispatchWorkItem?
    private func linger() {
        boardClose?.cancel()
        boardLingers = true
        let close = DispatchWorkItem { [weak self] in self?.boardLingers = false }
        boardClose = close
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.7, execute: close)
    }

    /// Retour, quand l'app a la main : il ferme le menu, ou annule la connexion. Arrêtée en cours de partie, une
    /// question est posée : on y répond.
    func exitCommand() {
        if menuOpen { return closeMenu() }
        if case .ended = phase, revealed { return }
        if phase == .streaming, revealed { openMenu() } else { close() }
    }

    /// Coupé tout seul dans cette partie : l'interrupteur se montre éteint.
    var upscaleStopped: Bool { if case .tooSlow = play?.upscaleReport?.state { true } else { false } }
    /// La personne le rallume, sans que le réglage ait changé.
    func upscaleAgain(_ u: UpscaleSettings?) { play?.setUpscale(u, again: true) }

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
            if !revealed { steps.at(.connecting) }
            phase = .connecting
        case let .streaming(w, h, hdr):
            KyberLog.app.notice("PlayStation : image \(w)x\(h) \(hdr ? "HDR" : "SDR", privacy: .public)")
            startStats()
            // Une partie reprise après une coupure : l'image revient seule.
            guard !revealed else { phase = .streaming; return }
            steps.at(.firstImages)
            DispatchQueue.main.asyncAfter(deadline: .now() + Self.revealDelay) { [weak self] in
                guard let self, !self.revealed, !self.finished, self.phase == .connecting else { return }
                self.revealed = true
                self.phase = .streaming
                self.startedAt = Date()
                self.steps.picture()
                self.stage?.enter(video: self.videoArea) { [weak self] in self?.play?.snapshot() }
                self.showShortcutsReminder()
            }
        case let .cantDisplay(on):
            cantDisplay = on
        case let .ended(e):
            guard !finished else { return }
            end = e
            closeMenu()
            statsTask?.cancel()
            statsTask = nil
            let text = resting ? nil : PSText.end(e)
            steps.stop()
            // Voulue : `close` referme l'image dans la stèle. Subie : la raison, face à elle, ou sur la dernière image.
            if text == nil { return close() }
            phase = .ended(text)
            stopPlay()
            // Après `stopPlay` : d'un contenu protégé, rien n'est gardé.
            cantDisplay = false
            // Home et les touches reviennent à l'app : le pont restait en mode console jusqu'à « Fermer ».
            GamepadBridge.shared.detachConsole()
            if !revealed { stage?.trouble() }
        }
    }

    /// La dernière image d'une partie : elle sera derrière la stèle, à l'accueil.
    private func keepPicture() {
        // Un contenu protégé n'est que du noir : la dernière image d'avant reste.
        guard !cantDisplay, let app = AppModel.current, app.playstation.keepsPicture(console.id), let last = play?.snapshot() else { return }
        app.store.imagery.saveLast(last, for: .console(console.id))
    }

    /// Où l'image se montre, en points : entière, centrée.
    private var videoArea: CGRect {
        let area = streamView.window?.bounds ?? streamView.bounds, w0 = CGFloat(stats?.width ?? 1920), h0 = CGFloat(stats?.height ?? 1080)
        guard area.width > 0, w0 > 0, h0 > 0 else { return area }
        let k = min(area.width / w0, area.height / h0)
        return CGRect(x: (area.width - w0 * k) / 2, y: (area.height - h0 * k) / 2, width: w0 * k, height: h0 * k)
    }

    /// La console ne reconnaît plus cet appareil : réessayer n'y changerait rien, on l'associe.
    var unpaired: Bool { end == .notPaired }
    func retry() { unpaired ? pairAgain() : again() }
    private func pairAgain() {
        let old = console
        close()
        DispatchQueue.main.async {
            guard let store = AppModel.current?.playstation else { return }
            let c = store.console(old.id) ?? old
            store.pairing = PairTarget(console: c, live: store.live(c))
        }
    }

    /// La même console, par le chemin du moment : le relais hors de chez soi, un réveil si elle dort.
    func again() {
        let id = console.id
        close()
        DispatchQueue.main.async {
            guard let app = AppModel.current, let c = app.playstation.console(id) else { return }
            app.playstation.resume(c, app: app)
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
            if s.lost > 0 { self.lostTotal += s.lost }
            if s.recovered > 0 { self.repairedTotal += s.recovered }
            self.rates = Array(self.rates.dropFirst()) + [s.mbps]
            // Chaque seconde, seulement si quelqu'un les lit : rien ne se redessine sur l'image.
            if self.menuOpen || self.pinned || self.stats == nil { self.stats = s } else { self.unread = s }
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
        keepPicture()
        guard let play else { return }
        self.play = nil
        PlayStationPart.stop(play, keeping: remote)
        remote = nil
    }

    #if DEBUG
    /// Démonstration, sans console : `-screen consoleConnecting|consoleFirstFrames|consoleFailed|consoleStopped|consoleMenu|consolePlay`.
    func demo(_ step: String) {
        stage?.sessionBegins()
        steps.at(.connecting)
        switch step {
        case "consoleFirstFrames": steps.at(.firstImages)
        case "consoleFailed":
            steps.stop()
            phase = .ended(PSText.end(.unreachable))
            stage?.trouble()
        case "consoleStopped", "consoleUnpaired", "consoleMenu", "consolePlay":
            streamView.startTestPattern()
            revealed = true
            phase = .streaming
            startedAt = Date().addingTimeInterval(-23 * 60)
            stats = PlayStationPlay.Stats(width: 1920, height: 1080, hevc: true, hdr: hdr, targetKbps: 15_000, fps: 59.6, mbps: 12.4, lost: 0, recovered: 0)
            (lostTotal, repairedTotal) = (3, 2)
            rates = (0 ..< 31).map { 11 + Double($0 % 4) * 0.4 }
            upscale = UpscaleReport(state: .active(width: 3840, height: 2160), gpuMs: 0.9)
            stage?.enter(video: CGRect(x: 0, y: 0, width: 1920, height: 1080)) { nil }
            DispatchQueue.main.asyncAfter(deadline: .now() + 2) { [weak self] in
                guard let self else { return }
                if step == "consoleMenu" { self.openMenu() } else if step == "consolePlay" { self.showShortcutsReminder() } else {
                    self.end = step == "consoleUnpaired" ? .notPaired : .inUse
                    self.phase = .ended(PSText.end(self.end ?? .inUse))
                }
            }
        default: break
        }
    }

    /// Vitrine : des mesures, sans partie.
    func demoFacts(_ s: PlayStationPlay.Stats, rates r: [Double?], lost: Int, repaired: Int) {
        (stats, rates, lostTotal, repairedTotal, revealed, demoPad) = (s, r, lost, repaired, true, true)
        phase = .streaming
    }
    #endif

    /// « Se déconnecter », « Fermer » après une fin, ou la fin voulue ici.
    func close() {
        guard !finished else { return }
        finished = true
        SleepGuard.hold(self, false)
        statsTask?.cancel()
        steps.stop()
        let entered = revealed && phase == .streaming, last = entered && !cantDisplay ? play?.snapshot() : nil, area = videoArea
        (menuOpen, panel, sheet, boardLingers) = (false, nil, nil, false)
        if entered { phase = .ended(nil) }
        stopPlay()
        GamepadBridge.shared.onMenuRequest = nil
        GamepadBridge.shared.detachConsole()
        matchDisplay(false)
        streamView.detach()
        // L'image se referme dans la stèle, à sa place de l'accueil.
        let done = { [self] in onEnd(self, end); AppModel.current?.consoleEnded(self) }
        if entered { stage?.leave(video: area, last: last, then: done) ?? done() } else {
            stage?.cancel()
            done()
        }
    }
}
