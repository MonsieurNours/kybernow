// Une partie avec une console PlayStation sur l'iPhone et l'iPad (textes :
// docs/link-ui.md, « Consoles PlayStation »), le pendant de
// SessionController pour une console : même image (StreamView, VideoToolbox,
// Metal, HDR sur un écran HDR, agrandissement MetalFX), même barre, mêmes
// statistiques et même façon de quitter. Le protocole est dans le cœur
// (`PlayStationPlay`, partagé avec le Mac et l'Apple TV) ; le modèle (comptes,
// consoles, réglages) vient de l'app Mac (`PlayStationStore`), qui crée la
// partie et l'ouvre : ici, `open()` la fait passer en plein écran
// (`AppModel.consoleSession`).
//
// Entrées (docs/playstation.md) :
// - manettes (GameController) : le mode console de `GamepadBridge`
//   (partagé avec l'Apple TV, `ConsolePads`), une DualSense telle
//   quelle, les autres lues comme elle ; vibrations simples (iOS ne donne
//   pas la carte son de la DualSense : pas de vibrations HD) ;
// - la manette à l'écran de l'app (bouton de la barre, retenue pour chaque
//   console), avec les signes PlayStation ;
// - clavier et souris de l'iPad (GameController) traduits en manette par le
//   cœur, comme sur Mac (`PlayStationKeyMouse`) ; une manette les exclut ;
// - le clavier de la console : un champ au-dessus de l'image (clavier du
//   système sur iPhone, clavier branché sur iPad).
//
// La barre s'ouvre par la languette, en glissant depuis le bord haut, ou par
// Options + Create + L1 + R1 ; ouverte, la console reçoit une manette au
// repos (et ni clavier ni souris), la manette la parcourt.

import Combine
import GameController
import KyberKit
import SwiftUI
import UIKit

@MainActor
final class PlayStationSession: ObservableObject {
    enum Phase: Equatable {
        case connecting, streaming
        /// Fin : le texte à montrer (nil : fermée ici).
        case ended(String?)
    }

    /// La partie qui s'ouvre (`AppModel` la met en plein écran).
    static var onOpen: ((PlayStationSession) -> Void)?

    /// L'écran de la partie est HDR (celui de l'appareil ; PlayStationStore.play).
    static var screenIsHDR: Bool { HDRDisplay.isHDR(nil) }

    /// La veille est retenue pendant la partie (`SleepGuard`), jusqu'à la carte de fin.
    @Published private(set) var phase: Phase = .connecting {
        didSet {
            let alive = if case .ended = phase { false } else { true }
            SleepGuard.hold(self, alive)
        }
    }
    /// Les étapes de la connexion, la lumière dans le bloc.
    private(set) lazy var steps = CrystalSteps(.console, block: stage?.driver.block, reduced: UIAccessibility.isReduceMotionEnabled)
    private var stage: StageDirector? { AppModel.shared?.stage }
    /// L'image est apparue (le passage s'est ouvert) ; une coupure ensuite
    /// remet les étapes par-dessus la dernière image.
    @Published private(set) var revealed = false
    /// Comme pour un ordinateur : les premières images irrégulières restent
    /// sous l'écran de connexion.
    private static let revealDelay: TimeInterval = 0.9
    /// Contenu protégé à l'écran de la console.
    @Published private(set) var cantDisplay = false
    @Published private(set) var barOpen = false
    /// La manette pilote la barre (ouverte par la combinaison).
    @Published private(set) var padMode = false
    let deck = KNDeck()
    /// Le panneau ouvert dans le tiroir.
    @Published var panel: SessionBarPart?
    /// « Garder à l'écran » : les mesures en bas à droite.
    @Published var pinned = false
    /// Les débits de la demi-minute.
    private(set) var rates: [Double?] = Array(repeating: nil, count: 31)
    /// La dernière mesure que personne ne regardait.
    private var unread: PlayStationPlay.Stats?
    /// La liste des raccourcis (rubrique « Partie PlayStation ») : panneau
    /// sur l'iPad, feuille sur l'iPhone ; la console ne reçoit rien tant
    /// qu'elle est ouverte.
    @Published var shortcuts: ShortcutSheet?
    @Published private(set) var shortcutsReachable = SessionController.keyboardPlugged || SessionController.padPlugged
    /// L'avis de l'arrivée de la première image, en bas (5 s).
    @Published private(set) var shortcutsReminder: ShortcutReminder?
    /// L'agrandissement vient de se couper tout seul.
    @Published private(set) var upscaleCut = false
    /// Les réglages de la console, pour l'agrandissement.
    private var enlarge = PSSettings()
    private var shortcutsReminderGeneration = 0
    @Published private(set) var stats: PlayStationPlay.Stats?
    private(set) var lostTotal = 0
    private(set) var repairedTotal = 0
    @Published private(set) var muted = false
    /// Manettes branchées (GameController) : clavier et souris ne comptent plus.
    @Published private(set) var padCount = GCController.controllers().count
    /// La manette à l'écran (retenue pour cette console).
    @Published private(set) var screenPad: Bool
    @Published private(set) var screenPadLayout: ScreenPadLayout = .full
    /// La console a ouvert son clavier : le champ et son texte.
    @Published private(set) var consoleKeyboard = false
    @Published var consoleText = ""
    /// Par où passe la partie : puce « Par le relais », ligne « Chemin ».
    @Published private(set) var path = RouteInfo.direct
    /// Mesures de l'agrandissement (statistiques).
    @Published private(set) var upscale: UpscaleReport?

    let console: PlayStationConsole
    /// Le compte de la partie.
    var account: String? { AppModel.shared.flatMap { a in a.playstation.chosenAccount(console).map(a.playstation.name) } }
    var padConnected: Bool { padCount > 0 || screenPad }
    let streamView = StreamView(frame: .zero)
    /// Images par seconde demandées à la console (réglages).
    let requestedFps: Int
    private let address: String
    /// Hors de chez soi : la console jointe par une Station et le relais, tenue
    /// le temps de la partie.
    private var remote: PlayStation.Remote?
    private let registered: String
    private let settings: String
    private var layout: String
    private let onEnd: (PlayStationSession, PlayStationPlay.End?) -> Void
    private var play: PlayStationPlay?
    private let keyMouse = PlayStationKeyMouse()
    private var end: PlayStationPlay.End?
    private var finished = false
    private var resting = false
    /// Le texte que la console a vu en dernier (pour ne pas lui renvoyer le sien).
    private var sentText = ""
    private var statsTask: Task<Void, Never>?
    private var bag: Set<AnyCancellable> = []
    private var observers: [NSObjectProtocol] = []

    private static func screenPadKey(_ c: PlayStationConsole) -> String { "playstation.screenPad.\(c.hostID)" }

    init(console: PlayStationConsole, address: String, remote: PlayStation.Remote? = nil, registered: String, settings: String, layout: String, fullScreen: Bool,
         onFullScreen: @escaping (Bool) -> Void, onEnd: @escaping (PlayStationSession, PlayStationPlay.End?) -> Void) {
        self.console = console
        self.address = address
        self.remote = remote
        self.registered = registered
        self.settings = settings
        self.layout = layout
        self.onEnd = onEnd
        requestedFps = (try? JSONDecoder().decode(PSSettings.self, from: Data(settings.utf8)))?.fps ?? 60
        screenPad = UserDefaults.standard.bool(forKey: Self.screenPadKey(console))
        path = remote?.route ?? .direct
        // Sur iPhone et iPad, la partie est toujours en plein écran.
        _ = (fullScreen, onFullScreen)
    }

    /// Une seule partie à la fois, toujours devant.
    var isKey: Bool { true }

    func bringToFront() {}

    func open() {
        stage?.sessionBegins()
        Self.onOpen?(self)
        steps.at(.connecting)
        streamView.touchAsMouse = false
        streamView.onTopEdgeSwipe = { [weak self] in self?.setBar(true) }
        streamView.onTap = { [weak self] in
            guard let self else { return }
            if self.barOpen { self.setBar(false) }
        }
        let play = PlayStationPlay(view: streamView)
        play.onState = { [weak self] in self?.stateChanged($0) }
        play.onMenu = { [weak self] in self?.padCombo() }
        play.onNavigate = { [weak self] in self?.padNavigate($0) }
        play.onKeyboard = { [weak self] in self?.keyboardEvent($0) }
        enlarge = (try? JSONDecoder().decode(PSSettings.self, from: Data(settings.utf8))) ?? PSSettings()
        play.setUpscale(enlarge.upscaleSettings)
        play.onUpscaleCut = { [weak self] in self?.upscaleWasCut() }
        self.play = play
        GamepadBridge.shared.attachConsole()
        GamepadBridge.shared.$pads
            .map(\.count)
            .removeDuplicates()
            .sink { [weak self] n in self?.padsChanged(n) }
            .store(in: &bag)
        keyMouse.attach(play)
        // Souris ou trackpad de l'iPad : pointeur verrouillé pendant la partie, barre fermée.
        streamView.consolePointerLock = true
        keyMouse.onShortcut = { [weak self] key in self?.shortcut(key) ?? false }
        observe()
        if !play.start(address: address, registered: registered, settings: settings,
                       hevcDecoder: DecoderCapabilities.current.hevc, layout: layout) {
            stateChanged(.ended(.notPaired))
        }
    }

    // MARK: - Réglages pendant la partie

    func setLayout(_ json: String) {
        layout = json
        play?.setLayout(json)
    }

    /// Coupé tout seul dans cette partie : l'interrupteur se montre éteint.
    var upscaleStopped: Bool { if case .tooSlow = play?.upscaleReport?.state { true } else { false } }
    /// La personne le rallume, sans que le réglage ait changé.
    func upscaleAgain(_ u: UpscaleSettings?) { play?.setUpscale(u, again: true) }

    func setUpscale(_ s: PSSettings) {
        enlarge = s
        play?.setUpscale(s.upscaleSettings)
    }

    /// Débranché ou rebranché pendant la partie, ou coupure retenue : la valeur
    /// d'office change, jamais le choix de la personne. Le même réglage ne fait rien.
    private func followPower() { play?.setUpscale(enlarge.upscaleSettings) }

    func setIntensities(rumble: Int, triggers: Int) { play?.setIntensities(rumble: rumble, triggers: triggers) }

    // MARK: - Barre

    /// Ouvre ou ferme la barre (`pad` : ouverte par la manette, qui la pilote).
    /// Ouverte, la console reçoit une manette au repos, ni clavier ni souris.
    func setBar(_ open: Bool, pad: Bool = false) {
        guard open != barOpen else { return }
        if open {
            guard phase == .streaming else { return }
            deck.clear()
            padMode = pad
            panel = nil
        } else {
            padMode = false
            deck.clear()
        }
        if open, let s = unread { (stats, unread) = (s, nil) }
        keyMouse.suspended = open
        streamView.consolePointerLock = !open
        play?.setCaptured(open)
        barOpen = open
    }

    /// Le tiroir refermé pour de bon : la prochaine fois, il s'ouvre sur son début.
    func drawerGone() { if !barOpen { panel = nil } }

    func act(_ a: DrawerAction) {
        switch a {
        case .close: setBar(false)
        case let .open(part): if part != .computer { panel = part }
        case .pad: toggleScreenPad()
        case .rest: goToRest()
        case .end: close()
        default: break
        }
    }

    /// ⌃⌥⌘S : les statistiques, dans le tiroir.
    func toggleStats() {
        guard phase == .streaming else { return }
        if barOpen, panel == .state { return setBar(false) }
        setBar(true)
        panel = .state
    }

    func toggleMute() {
        muted.toggle()
        play?.muted = muted
    }

    /// « Manette à l'écran » : retenue pour la console ; affichée, une manette
    /// de plus pour la console.
    func toggleScreenPad() {
        screenPad.toggle()
        UserDefaults.standard.set(screenPad, forKey: Self.screenPadKey(console))
        GamepadBridge.shared.setScreenPad(screenPad && phase == .streaming, name: ScreenPadText.name)
        Orientation.lockLandscape(screenPad)
        setBar(false)
    }

    func toggleScreenPadLayout() {
        screenPadLayout = screenPadLayout == .full ? .simple : .full
    }

    /// Les réglages de la console, par-dessus la partie.
    func openConsoleSettings(_ section: ConsoleSection? = nil) {
        setBar(false)
        AppModel.shared?.openSettings(console, section: section)
    }

    func goToRest() {
        guard case .streaming = phase else { return }
        setBar(false)
        resting = true
        play?.gotoBed()
    }

    // MARK: - Manette

    private func padCombo() {
        guard phase == .streaming else { return }
        if shortcuts != nil { return closeShortcuts() }
        setBar(!barOpen, pad: true)
    }

    private func padNavigate(_ key: PadKey) {
        // La liste des raccourcis ouverte : ○ (B) la ferme.
        if shortcuts != nil {
            if key == .back { closeShortcuts() }
            return
        }
        guard barOpen else { return }
        if !padMode, key != .back {
            deck.clear()
            padMode = true
            return
        }
        switch key {
        case .left: deck.move(-1, 0)
        case .right: deck.move(1, 0)
        case .up: deck.move(0, -1)
        case .down: deck.move(0, 1)
        case .accept: deck.press()
        case .back: if panel == nil { setBar(false) } else { deck.clear(); panel = nil }
        }
    }

    private func padsChanged(_ n: Int) {
        padCount = n
        refreshShortcutsReachable()
    }

    private func refreshShortcutsReachable() {
        let reachable = SessionController.keyboardPlugged || SessionController.padPlugged || padCount > 0
        guard reachable != shortcutsReachable else { return }
        shortcutsReachable = reachable
    }

    /// ⌃⌥⌘D, ⌃⌥⌘S, ⌃⌥⌘/ au clavier de l'iPad : ceux d'une session ;
    /// Échap ferme la liste des raccourcis.
    private func shortcut(_ key: String) -> Bool {
        switch key {
        case "d": close()
        case "s": toggleStats()
        case String(Shortcuts.listKey): toggleShortcuts()
        case "escape":
            guard shortcuts != nil else { return false }
            closeShortcuts()
        default: return false
        }
        return true
    }

    // MARK: - Raccourcis (docs/link-ui.md, « Raccourcis »)

    var shortcutsContext: ShortcutContext {
        ShortcutContext(device: .ios, session: true, keyboard: SessionController.keyboardPlugged,
                        pad: SessionController.padPlugged || padCount > 0, console: true)
    }

    /// ⌃⌥⌘/, « Raccourcis » de la barre : la liste de la partie, ou la fermer.
    func toggleShortcuts() {
        if shortcuts != nil { return closeShortcuts() }
        guard phase == .streaming, let sheet = Shortcuts.sheet(shortcutsContext), !sheet.sections.isEmpty else { return }
        setBar(false)
        hideShortcutsReminder()
        keyMouse.suspended = true
        streamView.consolePointerLock = false
        play?.setCaptured(true)
        withAnimation(Theme.easeOut) { shortcuts = sheet }
    }

    func closeShortcuts() {
        guard shortcuts != nil else { return }
        withAnimation(Theme.easeOut) { shortcuts = nil }
        keyMouse.suspended = barOpen
        streamView.consolePointerLock = !barOpen
        play?.setCaptured(barOpen)
    }

    /// À l'arrivée de la première image (pas après une coupure) : 5 s en bas.
    private func showShortcutsReminder() {
        guard let reminder = Shortcuts.reminder(shortcutsContext) else { return }
        shortcutsReminderGeneration += 1
        let generation = shortcutsReminderGeneration
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.2) { [weak self] in
            guard let self, self.shortcutsReminderGeneration == generation, self.phase == .streaming, self.shortcuts == nil else { return }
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

    // MARK: - Clavier de la console

    private func keyboardEvent(_ e: PlayStationPlay.KeyboardEvent) {
        switch e {
        case let .open(text):
            KyberLog.app.notice("PlayStation : clavier de la console ouvert")
            sentText = text
            consoleText = text
            keyMouse.consoleKeyboard = true
            withAnimation(Theme.easeOut) { consoleKeyboard = true }
        case let .text(text):
            sentText = text
            consoleText = text
        case .closed:
            KyberLog.app.notice("PlayStation : clavier de la console fermé")
            closeKeyboard()
        }
    }

    /// Le champ a changé : le texte entier part à la console.
    func consoleTextChanged() {
        guard consoleKeyboard, consoleText != sentText else { return }
        sentText = consoleText
        play?.keyboardText(consoleText)
    }

    /// Entrée (ou « OK » du clavier de l'écran) : le texte est validé.
    func consoleKeyboardAccept() {
        consoleTextChanged()
        play?.keyboardAccept()
        closeKeyboard()
    }

    /// Échap, ou « Annuler » : le texte est refusé.
    func consoleKeyboardReject() {
        play?.keyboardReject()
        closeKeyboard()
    }

    private func closeKeyboard() {
        keyMouse.consoleKeyboard = false
        withAnimation(Theme.easeOut) { consoleKeyboard = false }
    }

    // MARK: - Mesures

    private func startStats() {
        guard statsTask == nil else { return }
        statsTask = PlayStationPart.statsLoop(play: { [weak self] in self?.play }, remote: { [weak self] in self?.remote }) { [weak self] second in
            guard let self else { return }
            if let route = second.route, route != self.path { self.path = route }
            self.followPower()
            if self.barOpen { self.upscale = second.upscale }
            guard let s = second.stats else { return }
            self.lostTotal += s.lost
            self.repairedTotal += s.recovered
            self.rates = Array(self.rates.dropFirst()) + [s.mbps]
            // Chaque seconde, seulement si quelqu'un les lit : rien ne se redessine sur l'image.
            if self.barOpen || self.pinned || self.stats == nil { self.stats = s } else { self.unread = s }
        }
    }

    // MARK: - Déroulé

    /// Arrière-plan : la console reçoit une manette au repos ; au retour, tout revient.
    private func observe() {
        let center = NotificationCenter.default
        for name in [Notification.Name.GCKeyboardDidConnect, .GCKeyboardDidDisconnect] {
            observers.append(center.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.refreshShortcutsReachable() }
            })
        }
        observers.append(center.addObserver(forName: UIApplication.willResignActiveNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let self else { return }
                self.play?.setCaptured(true)
                self.keyMouse.suspended = true
            }
        })
        observers.append(center.addObserver(forName: UIApplication.didBecomeActiveNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let self else { return }
                self.play?.setCaptured(self.barOpen)
                self.keyMouse.suspended = self.barOpen
            }
        })
    }

    private func stateChanged(_ s: PlayStationPlay.State) {
        switch s {
        case .connecting:
            if !revealed { steps.at(.connecting) }
            phase = .connecting
        case let .streaming(w, h, hdr):
            KyberLog.app.notice("PlayStation : image \(w)x\(h) \(hdr ? "HDR" : "SDR", privacy: .public)")
            guard phase != .streaming else { break }
            if revealed {
                // Partie reprise après une coupure : l'image revient seule.
                withAnimation(Theme.easeOut) { phase = .streaming }
            } else {
                steps.at(.firstImages)
                DispatchQueue.main.asyncAfter(deadline: .now() + Self.revealDelay) { [weak self] in
                    guard let self, !self.revealed, !self.finished, self.phase == .connecting else { return }
                    self.revealed = true
                    self.phase = .streaming
                    self.steps.picture()
                    self.stage?.enter(video: self.videoArea) { [weak self] in self?.play?.snapshot() }
                    GamepadBridge.shared.setScreenPad(self.screenPad, name: ScreenPadText.name)
                    // On joue comme on tient l'appareil ; la manette à l'écran le couche.
                    if self.screenPad { Orientation.lockLandscape(true) }
                    self.showShortcutsReminder()
                }
            }
            startStats()
        case let .cantDisplay(on):
            cantDisplay = on
        case let .ended(e):
            guard !finished else { return }
            end = e
            closeKeyboard()
            setBar(false)
            closeShortcuts()
            hideShortcutsReminder()
            statsTask?.cancel()
            statsTask = nil
            let text = resting ? nil : PSText.end(e)
            steps.stop()
            // Voulue : `close` referme l'image dans la stèle. Subie : la raison, face au bloc.
            if text == nil { return close() }
            phase = .ended(text)
            stopPlay()
            // Après `stopPlay` : d'un contenu protégé, rien n'est gardé.
            cantDisplay = false
            stage?.trouble()
        }
    }

    /// La dernière image d'une partie : elle sera derrière la stèle, à l'accueil.
    private func keepPicture() {
        // Un contenu protégé n'est que du noir : la dernière image d'avant reste.
        guard !cantDisplay, let app = AppModel.shared, app.playstation.keepsPicture(console.id), let last = play?.snapshot() else { return }
        app.store.imagery.saveLast(last, for: .console(console.id))
    }

    /// Arrêt hors du fil principal (`kn_ps_stop` attend sa fin).
    private func stopPlay() {
        keepPicture()
        GamepadBridge.shared.setScreenPad(false, name: ScreenPadText.name)
        GamepadBridge.shared.detachConsole()
        bag.removeAll()
        keyMouse.detach()
        streamView.consolePointerLock = false
        guard let play else { return }
        self.play = nil
        PlayStationPart.stop(play, keeping: remote)
        remote = nil
    }

    /// Où l'image se montre, en points : entière, centrée.
    private var videoArea: CGRect {
        let area = streamView.window?.bounds ?? streamView.bounds, w0 = CGFloat(stats?.width ?? 1920), h0 = CGFloat(stats?.height ?? 1080)
        guard area.width > 0, w0 > 0, h0 > 0 else { return area }
        let k = min(area.width / w0, area.height / h0)
        return CGRect(x: (area.width - w0 * k) / 2, y: (area.height - h0 * k) / 2, width: w0 * k, height: h0 * k)
    }

    /// « Se déconnecter », « Fermer » : la partie s'arrête et l'accueil revient.
    func close() {
        guard !finished else { return }
        finished = true
        SleepGuard.hold(self, false)
        statsTask?.cancel()
        observers.forEach { NotificationCenter.default.removeObserver($0) }
        observers = []
        Orientation.lockLandscape(false)
        steps.stop()
        let entered = revealed && phase == .streaming, last = entered && !cantDisplay ? play?.snapshot() : nil, area = videoArea
        barOpen = false
        shortcuts = nil
        if entered { phase = .ended(nil) }
        stopPlay()
        streamView.detach()
        if entered { stage?.leave(video: area, last: last) { [self] in onEnd(self, end) } } else {
            stage?.cancel()
            onEnd(self, end)
        }
    }

    // MARK: - La page à côté de la stèle

    var stagePage: StagePage {
        switch phase {
        case .streaming: return .none
        case .connecting:
            // Reprise après une coupure : l'image reste, le tiroir le dit.
            return revealed ? .none : .steps(ConnectionSteps(title: console.name, source: .live(steps)) { [weak self] in self?.close() })
        case let .ended(text):
            guard let text else { return .none }
            let home = SessionProblem.backHome(true) { [weak self] in self?.close() }
            return .problem(SessionProblem(name: console.name, title: Ecran.session("playstation.theGameStopped"), lead: text,
                                           actions: [HomeAction(id: "again", title: Ecran.session("playstation.tryAgain"), kind: .primary) { [weak self] in self?.again() }, home]))
        }
    }

    /// La même console, par le chemin du moment : le relais hors de chez soi, un réveil si elle dort.
    private func again() {
        let console = console
        close()
        DispatchQueue.main.async {
            guard let app = AppModel.shared, let c = app.playstation.console(console.id) else { return }
            app.playstation.resume(c, app: app)
        }
    }

    func barFacts(custom: Bool) -> SessionBarFacts {
        func t(_ key: String, _ v: [String: String] = [:]) -> String { Ecran.session(key, v) }
        let codec = stats.map { $0.hevc ? "H.265" : "H.264" } ?? (console.hasHDR ? "H.265" : "H.264"), lost = phase == .connecting
        return SessionBarFacts(
            name: console.name, place: path.viaRelay ? t("common.viaTheRelay") : [console.model, account].compactMap { $0 }.joined(separator: " · "),
            link: lost ? .lost : .ok, state: t(lost ? "state.reconnecting" : "state.smooth"), latency: stats.map { t("common.fps", ["n": "\(Int($0.fps.rounded()))"]) } ?? "–",
            picture: t(custom ? "profile.custom" : "profile.auto") + " · " + codec, sound: t(muted ? "common.soundOff" : "channels.stereo"), muted: muted,
            controls: padCount > 0 ? t("playstation.dualsense") : screenPad ? ScreenPadText.name : t("playstation.keyboardAndMouse"),
            end: t("common.disconnect"), stele: true)
    }
}

#if DEBUG
extension PlayStationSession {
    /// Démonstration au simulateur, sans console (`-screen psSession`) : une
    /// mire à la place de l'image ; `-psDemo bar|padbar|stats|keyboard|pad|connecting|frames|failed|ended`
    /// (`frames` : l'étape « Premières images » ; `failed` : échec avant l'image ;
    /// `ended` : fin en cours de partie).
    func demo(_ what: String?) {
        stage?.sessionBegins()
        Self.onOpen?(self)
        steps.at(.connecting)
        streamView.touchAsMouse = false
        streamView.onTopEdgeSwipe = { [weak self] in self?.setBar(true) }
        streamView.onTap = { [weak self] in if self?.barOpen == true { self?.setBar(false) } }
        switch what {
        case "connecting": return
        case "frames":
            steps.at(.firstImages)
            return
        case "failed":
            phase = .ended(PSText.end(.unreachable))
            return
        case "ended":
            revealed = true
            phase = .ended(PSText.end(.inUse))
            return
        default: break
        }
        streamView.startTestPattern()
        revealed = true
        phase = .streaming
        var st = PlayStationPlay.Stats()
        (st.width, st.height, st.hevc, st.hdr, st.targetKbps, st.fps, st.mbps) = (1920, 1080, true, true, 15000, 59.6, 12.4)
        stats = st
        lostTotal = 3
        repairedTotal = 2
        switch what {
        case "bar": setBar(true)
        case "padbar": setBar(true, pad: true)
        case "stats": toggleStats()
        case "keyboard":
            consoleText = "Astro"
            consoleKeyboard = true
        case "pad": screenPad = true
        default: break
        }
    }
}
#endif

/// Textes des consoles propres à l'iPhone et à l'iPad (docs/link-ui.md,
/// « Consoles PlayStation »).
extension PSText {
    static var upscaleHelpDevice: String {
        String(localized: "La console envoie du 1080p au plus : l'image est agrandie aux pixels de votre écran par la puce graphique de l'appareil. Coupé de lui-même si cet appareil est trop lent.")
    }
    /// Le clavier de la console, sans clavier branché.
    static var typeYourText: String { String(localized: "Tapez votre texte") }
}
