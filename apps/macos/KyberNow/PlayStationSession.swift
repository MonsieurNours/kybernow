// Une partie avec une console PlayStation, dans sa fenêtre (textes :
// docs/link-ui.md, « Consoles PlayStation »). L'image passe par la même vue
// et le même rendu qu'une session d'ordinateur (StreamView, VideoToolbox,
// Metal, HDR sur un écran HDR) ; le protocole est dans le cœur
// (`PlayStationPlay`). La fenêtre s'ouvre aux deux tiers de l'écran, en
// 16:9, ou en plein écran (celui de macOS) selon les réglages de la console ;
// le plein écran rejoint ou quitté pendant la partie y est retenu.
//
// La barre de la partie (PlayStationBar.swift) est celle d'une session
// d'ordinateur : elle s'ouvre au pointeur contre le bord haut (souris libre)
// ou par Options + Create + L1 + R1 ; tant qu'elle est ouverte, la console
// reçoit une manette au repos et ni clavier ni souris.

import AppKit
import Combine
import GameController
import KyberKit
import SwiftUI

@MainActor
final class PlayStationSession: NSObject, ObservableObject, NSWindowDelegate {
    enum Phase: Equatable {
        case connecting, streaming
        /// Fin : le texte à montrer (nil : fermée par ce Mac).
        case ended(String?)
    }

    @Published private(set) var phase: Phase = .connecting
    /// La stèle, à la place de l'accueil : son trait suit les étapes, puis elle s'ouvre sur l'image.
    private let scene = DiveScene(frame: .zero)
    /// Les étapes de la connexion ; en veille, le réveil d'abord.
    private(set) lazy var steps = CrystalSteps(asleep == nil ? .console : .consoleAsleep, block: scene.block, reduced: NSWorkspace.shared.accessibilityDisplayShouldReduceMotion)
    /// Réveille la console et attend qu'elle réponde ; rend l'adresse à joindre, nil : pas de réponse.
    private let asleep: (() async -> String?)?
    /// L'attente du réveil : finie avec la fenêtre.
    private let waking = ConsoleWake()
    /// Le thème de l'accueil, repris par la connexion ; une dernière image derrière la stèle.
    private(set) var stageDark = true
    private(set) var stageHasPicture = false
    /// Le compte de la partie, dit dans la barre.
    let account: String?
    /// Le panneau ouvert sous la barre.
    @Published var panel: SessionBarPart? { didSet { if panel != oldValue { updateChrome() } } }
    private var overlayLog = OverlayLog()
    /// La conduite de la barre à la manette.
    let deck = KNDeck()
    /// Les mesures gardées à l'écran, et le débit des trente dernières secondes.
    @Published var pinned = false { didSet { updateChrome() } }
    @Published private(set) var rates: [Double?] = Array(repeating: nil, count: 31)
    /// Recommencer cette partie (« Réessayer »).
    var again: () -> Void = {}
    /// L'image est apparue (le passage s'est ouvert).
    private(set) var revealed = false
    /// Délai entre le début du flux et l'apparition, comme pour un ordinateur :
    /// les premières images irrégulières restent sous l'écran d'attente.
    private static let revealDelay: TimeInterval = 0.9
    /// Contenu protégé à l'écran de la console.
    @Published private(set) var cantDisplay = false

    let console: PlayStationConsole
    private var address: String
    /// Hors de chez soi : la console jointe par une Station et le relais, tenue
    /// le temps de la partie (signe de vie à Admin, tunnel ouvert).
    private var remote: PlayStation.Remote?
    /// Par où passe la partie : puce « Par le relais », ligne « Chemin ».
    @Published private(set) var path = RouteInfo.direct
    private let registered: String
    /// Réglages de la console (JSON du cœur, HDR compris) et disposition du clavier et de la souris.
    private let settings: String
    private var layout: String
    private let fullScreen: Bool
    private let onFullScreen: (Bool) -> Void
    private let onEnd: (PlayStationSession, PlayStationPlay.End?) -> Void
    private let streamView = StreamView(frame: .zero)
    /// Clavier et souris (au-dessus de l'image, sous les textes).
    private let input = PlayStationInputView(frame: .zero)
    /// Souris capturée : aide « ⌃⌥⌘M » montrée un instant, sinon l'invitation à cliquer.
    @Published private(set) var mouseCaptured = false
    @Published private(set) var showReleaseHint = false
    /// La console a ouvert son clavier : les touches y écrivent (bandeau en bas).
    @Published private(set) var consoleKeyboard = false
    private var play: PlayStationPlay?
    /// Une vraie image, pas une démonstration.
    var hasPlay: Bool { play != nil }
    private var window: NSWindow?
    private var end: PlayStationPlay.End?
    private var finished = false
    /// Mise en veille demandée ici : sa fin ne se dit pas.
    private(set) var resting = false

    // MARK: Barre de la partie

    @Published private(set) var barVisible = false
    /// La manette pilote la barre (ouverte par la combinaison, ou touchée barre ouverte).
    @Published private(set) var padMode = false
    /// La liste des raccourcis (rubrique « Partie PlayStation »), centrée sur
    /// l'image ; la console ne reçoit rien tant qu'elle est ouverte.
    @Published private(set) var shortcuts: ShortcutSheet?
    /// « ⌃⌥⌘/ : tous les raccourcis » (ou la combinaison de la manette), en
    /// bas de l'image, à l'arrivée de la première image.
    @Published private(set) var shortcutsReminder: ShortcutReminder?
    /// L'agrandissement vient de se couper tout seul.
    @Published private(set) var upscaleCut = false
    /// Les réglages de la console, pour l'agrandissement.
    private var enlarge = PSSettings()
    private var shortcutsKeys: ShortcutsKeyMonitor?
    private var shortcutsReminderGeneration = 0
    /// Dernières mesures (une fois par seconde) et pertes depuis le début de la partie.
    @Published private(set) var stats: PlayStationPlay.Stats?
    @Published private(set) var lostTotal = 0
    @Published private(set) var repairedTotal = 0
    @Published private(set) var muted = false
    @Published private(set) var isFullScreen = false
    /// Une manette branchée : pas de « Prendre la souris » ni d'invitation à cliquer.
    @Published private(set) var padConnected = PlayStationSession.padsSeen
    /// Une manette tient la partie : celles du lecteur du cœur, qui décide du
    /// clavier (MAC-24) ; avant qu'il tourne, celles de GameController.
    static var padsSeen: Bool {
        Core.gamepadCount.map { $0 > 0 } ?? !GCController.controllers().isEmpty
    }
    /// Images par seconde demandées à la console (réglages).
    let requestedFps: Int
    /// Rectangle de la barre dans la vue de la partie (origine en haut à gauche), mesuré par SwiftUI.
    var barRect: CGRect = .zero
    private var chrome: PlayStationChromeView?
    private var openBar: Task<Void, Never>?
    private var watchBar: Task<Void, Never>?
    private var statsTask: Task<Void, Never>?
    private var hideChrome: Task<Void, Never>?
    private var observers: [NSObjectProtocol] = []
    /// Le pointeur reste contre le bord haut ce temps-là pour ouvrir la barre
    /// (comme la barre d'une session d'ordinateur : 0,6 s depuis le 02/12/2026).
    private static let barOpenDelay: Duration = .milliseconds(600)
    /// La barre se referme ce temps après que le pointeur l'a quittée.
    private static let barCloseDelay: TimeInterval = 0.4
    /// « Contre le bord haut » : à 2 points au plus.
    private static let barEdge: CGFloat = 2
    private static let barMargin: CGFloat = 12
    /// Largeur de la barre avant sa première mesure.
    private static let barEstimatedWidth: CGFloat = 900

    /// Bande du haut où la barre prend les clics.
    var barHeight: CGFloat { barRect.isEmpty ? 60 : barRect.maxY }

    init(console: PlayStationConsole, address: String, remote: PlayStation.Remote? = nil, registered: String, settings: String, layout: String, fullScreen: Bool, account: String? = nil, asleep: (() async -> String?)? = nil,
         onFullScreen: @escaping (Bool) -> Void, onEnd: @escaping (PlayStationSession, PlayStationPlay.End?) -> Void) {
        self.console = console
        self.address = address
        self.remote = remote
        self.registered = registered
        self.settings = settings
        self.layout = layout
        #if DEBUG
        // Une démonstration reste dans sa fenêtre.
        self.fullScreen = fullScreen && RealNetwork.allowed  // Démonstration : le verrou est dans l'appel.
        #else
        self.fullScreen = fullScreen
        #endif
        self.account = account
        self.asleep = asleep
        self.onFullScreen = onFullScreen
        self.onEnd = onEnd
        requestedFps = (try? JSONDecoder().decode(PSSettings.self, from: Data(settings.utf8)))?.fps ?? 60
        super.init()
        path = remote?.route ?? .direct
    }

    /// L'écran où la partie s'ouvrira est HDR (celui de la fenêtre au premier plan).
    static var screenIsHDR: Bool {
        HDRDisplay.isHDR((NSApp.keyWindow ?? NSApp.mainWindow)?.screen ?? NSScreen.main)
    }

    func open() {
        let screen = NSApp.keyWindow?.screen ?? NSScreen.main ?? NSScreen.screens[0]
        let area = screen.visibleFrame
        var w = area.width * 2 / 3, h = w * 9 / 16
        if h > area.height * 0.85 { h = area.height * 0.85; w = h * 16 / 9 }
        let content = NSRect(x: area.midX - w / 2, y: area.midY - h / 2, width: w, height: h)
        let window = NSWindow(contentRect: content, styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
        window.title = console.name
        window.appearance = NSAppearance(named: .darkAqua)
        window.backgroundColor = .black
        window.contentAspectRatio = NSSize(width: 16, height: 9)
        window.collectionBehavior = [.fullScreenPrimary, .managed]
        window.tabbingMode = .disallowed
        window.isRestorable = false
        window.isReleasedWhenClosed = false
        let container = NSView(frame: NSRect(origin: .zero, size: content.size))
        container.autoresizingMask = [.width, .height]
        streamView.frame = container.bounds
        streamView.autoresizingMask = [.width, .height]
        container.addSubview(streamView)
        // Le passage, comme pour un ordinateur : par-dessus l'image jusqu'à son apparition.
        scene.frame = container.bounds
        scene.autoresizingMask = [.width, .height]
        container.addSubview(scene)
        let picture = AppModel.shared.store.imagery.cgImage(console.id)
        stageDark = AppModel.shared.appearance == .dark || (AppModel.shared.appearance == .system && NSApp.effectiveAppearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua)
        stageHasPicture = picture != nil
        scene.owner = self
        scene.stage = { [weak self] in self?.videoArea }
        scene.onHand = { [weak self] in if let self, let fade = self.scene.fade { self.play?.setFade(fade) } }
        scene.onGone = { [weak self] in
            self?.play?.setFade(nil)
            if self?.phase == .streaming { self?.scene.isHidden = true }
        }
        scene.onFall = { [weak self] in self?.followPainter() }
        scene.onStuck = { [weak self] in self?.scene.leaveStuckScreen(self?.window) { self?.leftFullScreen = true } }
        scene.prepare(BlockScene(id: console.id, stele: true, tint: .rubis, dark: stageDark, picture: picture), kind: .console)
        input.frame = container.bounds
        input.autoresizingMask = [.width, .height]
        input.onCapture = { [weak self] captured in self?.captureChanged(captured) }
        container.addSubview(input)
        let chrome = PlayStationChromeView(rootView: PlayStationChrome(session: self, store: AppModel.shared.playstation))
        chrome.session = self
        chrome.frame = container.bounds
        chrome.autoresizingMask = [.width, .height]
        self.chrome = chrome
        if !SurfacePainter.possible { container.addSubview(chrome) } else {
            let veil = PaintVeil(chrome)
            container.addSubview(veil)
            chromeVeil = veil
            let p = SurfacePainter(chrome, tint: .rubis)
            p.wanted = { [weak self] in self.map { [.init(id: "barre", frame: $0.barRect, shown: $0.barVisible)] } ?? [] }
            p.scale = { [weak self] in self?.streamView.pixelsPerPoint ?? 1 }
            p.page = { [weak self] in self?.pageShown ?? 0 }
            // Les étapes avancent seules ; un échec ne bouge pas.
            p.lasting = { [weak self] in self?.pageShown == 1 }
            p.push = { [weak self] here, home in
                self?.streamView.setOverlays(here + home)
                self?.scene.lay(here + home)
            }
            painter = p
            // Chaque changement d'état : ce qui se voit a pu changer.
            painting = objectWillChange.receive(on: RunLoop.main).sink { [weak self] _ in self?.followPainter() }
            chrome.postsFrameChangedNotifications = true
            resized = NotificationCenter.default.publisher(for: NSView.frameDidChangeNotification, object: chrome).sink { [weak self] _ in MainActor.assumeIsolated { self?.followPainter() } }
        }
        input.onPointerMoved = { [weak self] spot in self?.pointerMoved(spot) }
        input.onShortcut = { [weak self] key in self?.shortcut(key) ?? false }
        window.contentView = container
        window.delegate = self
        self.window = window
        followPainter()
        if tracing { painter?.rush() }
        window.makeKeyAndOrderFront(nil)
        window.makeFirstResponder(input)
        // Écran à cadence variable : la première image d'abord, comme pour un ordinateur.
        if fullScreen { if FullScreenForPicture.waits(window, traced: tracing) { fullScreenDue = true } else { FullScreenLine.shared.enter(window) } }
        steps.onStep = { [weak self] m in self?.followPainter(); if self?.revealed == false { SessionController.announce(ConnectionSteps.spoken(m, first: nil)) } }
        observe()
        guard let asleep else { return begin() }
        steps.at(.preparing)
        waking.start(asleep) { [weak self] found in
            guard let self, !finished else { return }
            guard let found else { return stateChanged(.ended(.unreachable)) }
            address = found
            begin()
        }
    }

    /// La console répond : la partie commence.
    private func begin() {
        steps.at(.connecting)
        #if DEBUG
        if !RealNetwork.allowed { return demoPlay() }  // Démonstration : le verrou est dans l'appel.
        #endif
        let play = PlayStationPlay(view: streamView)
        input.play = play
        play.onState = { [weak self] in self?.stateChanged($0) }
        play.onMenu = { [weak self] in self?.padCombo() }
        play.onStuck = { [weak self] in self?.screenStuck() }
        play.onNavigate = { [weak self] in self?.padNavigate($0) }
        play.onKeyboard = { [weak self] in self?.keyboardEvent($0) }
        input.onConsoleKeyboardDone = { [weak self] in self?.consoleKeyboard = false }
        enlarge = (try? JSONDecoder().decode(PSSettings.self, from: Data(settings.utf8))) ?? PSSettings()
        play.setUpscale(enlarge.upscaleSettings)
        play.onUpscaleCut = { [weak self] in self?.upscaleWasCut() }
        self.play = play
        if !play.start(address: address, registered: registered, settings: settings,
                       hevcDecoder: DecoderCapabilities.current.hevc, layout: layout) {
            stateChanged(.ended(.notPaired))
        }
    }

    #if DEBUG
    /// Démonstration : une partie sans console. `-demoGame echec` : elle ne répond pas.
    private func demoPlay() {
        let fails = UserDefaults.standard.string(forKey: "demoGame") == "echec"
        Task { [weak self] in
            try? await Task.sleep(for: .seconds(2))
            if fails { self?.stateChanged(.ended(.unreachable)); return }
            self?.stateChanged(.streaming(width: 1920, height: 1080, hdr: true))
            while let self, !self.finished {
                let s = PlayStationPlay.Stats(width: 1920, height: 1080, hevc: true, hdr: true, targetKbps: 15000, fps: 59.4, mbps: Double.random(in: 11...13), lost: 0, recovered: 0)
                stats = s
                rates = Array(rates.dropFirst()) + [s.mbps]
                try? await Task.sleep(for: .seconds(1))
            }
        }
    }
    #endif

    /// Comme pour un ordinateur : sortie du plein écran pendant la connexion, l'écran n'affichait plus rien.
    @Published private(set) var leftFullScreen = false

    /// Où l'image de la console se montre dans la fenêtre : entière, centrée.
    private var videoArea: CGRect? {
        let area = scene.bounds
        guard area.width > 0, picture.width > 0 else { return nil }
        let k = min(area.width / picture.width, area.height / picture.height), w = picture.width * k, h = picture.height * k
        return CGRect(x: (area.width - w) / 2, y: (area.height - h) / 2, width: w, height: h)
    }
    private var picture = CGSize(width: 1920, height: 1080)

    /// L'image a duré : elle sera derrière la stèle, à l'accueil.
    private func keepPicture() {
        // Un contenu protégé n'est que du noir : la dernière image d'avant reste.
        guard revealed, !cantDisplay, AppModel.shared.playstation.keepsPicture(console.id), let last = play?.snapshot() else { return }
        AppModel.shared.store.imagery.saveLast(last, for: .console(console.id))
    }

    /// Disposition changée dans les réglages : tout de suite dans la partie.
    func setLayout(_ json: String) {
        layout = json
        play?.setLayout(json)
    }

    /// L'agrandissement s'est coupé tout seul : dit six secondes, une fois.
    private func upscaleWasCut() {
        upscaleCut = true
        DispatchQueue.main.asyncAfter(deadline: .now() + 6) { [weak self] in self?.upscaleCut = false }
    }

    /// Coupé tout seul dans cette partie : l'interrupteur se montre éteint.
    var upscaleStopped: Bool { if case .tooSlow = play?.upscaleReport?.state { true } else { false } }
    /// La personne le rallume, sans que le réglage ait changé.
    func upscaleAgain(_ u: UpscaleSettings?) { play?.setUpscale(u, again: true) }

    /// Agrandissement changé dans les réglages : tout de suite dans la partie.
    func setUpscale(_ s: PSSettings) {
        enlarge = s
        play?.setUpscale(s.upscaleSettings)
    }

    /// Débranché ou rebranché pendant la partie, ou coupure retenue : la valeur
    /// d'office change, jamais le choix de la personne. Le même réglage ne fait rien.
    private func followPower() { play?.setUpscale(enlarge.upscaleSettings) }

    /// Intensités de la manette changées dans les réglages : tout de suite.
    func setIntensities(rumble: Int, triggers: Int) {
        play?.setIntensities(rumble: rumble, triggers: triggers)
    }

    /// Le clavier de la console : ouvert, texte renvoyé par la console, fermé.
    private func keyboardEvent(_ e: PlayStationPlay.KeyboardEvent) {
        switch e {
        case let .open(text):
            KyberLog.app.notice("PlayStation : clavier de la console ouvert")
            input.beginConsoleKeyboard(text: text)
            consoleKeyboard = true
        case let .text(text):
            input.setConsoleText(text)
        case .closed:
            KyberLog.app.notice("PlayStation : clavier de la console fermé")
            input.endConsoleKeyboard()
            consoleKeyboard = false
        }
    }

    func bringToFront() {
        NSApp.activate()
        window?.makeKeyAndOrderFront(nil)
    }

    func goToRest() {
        guard case .streaming = phase else { return }
        setBar(false)
        resting = true
        play?.gotoBed()
    }

    func toggleMute() {
        muted.toggle()
        play?.muted = muted
    }

    func toggleFullScreen() {
        // Encore en transition : un second appui n'en ajoute pas une autre.
        guard let window, !FullScreenLine.shared.holds(window) else { return }
        if window.styleMask.contains(.fullScreen) { FullScreenLine.shared.leave(window) } else { FullScreenLine.shared.enter(window) }
    }

    /// « Prendre la souris » / « Rendre la souris » (⌃⌥⌘M).
    func toggleMouse() {
        setBar(false)
        if mouseCaptured { input.releaseAll() } else { input.capture() }
    }

    func toggleStatsPanel() {
        guard phase == .streaming else { return }
        if panel == .state { return setBar(false) }
        setBar(true)
        panel = .state
    }

    /// « Réglages de {nom} » : l'accueil passe devant, aux réglages de la console.
    func openConsoleSettings(_ section: ConsoleSection? = nil) {
        setBar(false)
        AppModel.shared.openSettings(console, section: section)
        AppModel.shared.showWindow()
    }

    /// La fenêtre de la partie a le clavier (commandes du menu Session).
    var isKey: Bool { window?.isKeyWindow == true }

    /// ⌃⌥⌘D, ⌃⌥⌘F, ⌃⌥⌘S, ⌃⌥⌘/ : ceux du menu Session, pour cette partie.
    private func shortcut(_ key: String) -> Bool {
        switch key {
        case "d": close()
        case "f": toggleFullScreen()
        case "s": toggleStatsPanel()
        case String(Shortcuts.listKey): toggleShortcuts()
        default: return false
        }
        return true
    }

    // MARK: - Raccourcis (docs/link-ui.md, « Raccourcis »)

    private var shortcutsContext: ShortcutContext {
        ShortcutContext(device: .mac, session: true, keyboard: true, pad: padConnected, console: true)
    }

    /// ⌃⌥⌘/, le bouton de la barre, « Raccourcis… » du menu Session : la
    /// liste de la partie s'ouvre sur l'image, ou se ferme.
    func toggleShortcuts() {
        if shortcuts != nil { return closeShortcuts() }
        guard phase == .streaming, let sheet = Shortcuts.sheet(shortcutsContext) else { return }
        setBar(false)
        hideShortcutsReminder()
        if mouseCaptured { input.releaseAll() }
        input.suspended = true
        play?.setCaptured(true)
        withAnimation(Theme.easeOut) { shortcuts = sheet }
        shortcutsKeys = ShortcutsKeyMonitor(swallow: true) { [weak self] in self?.closeShortcuts() }
        updateChrome()
    }

    func closeShortcuts() {
        guard shortcuts != nil else { return }
        shortcutsKeys?.stop()
        shortcutsKeys = nil
        withAnimation(Theme.easeOut) { shortcuts = nil }
        if !barVisible {
            input.suspended = false
            play?.setCaptured(false)
            window?.makeFirstResponder(input)
        }
        updateChrome()
    }

    /// À l'arrivée de la première image (pas après une coupure) : 5 s en bas ;
    /// l'aide « Cliquez dans l'image… » attend la fin de l'avis.
    private func showShortcutsReminder() {
        guard let reminder = Shortcuts.reminder(shortcutsContext) else { return }
        shortcutsReminderGeneration += 1
        let generation = shortcutsReminderGeneration
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.2) { [weak self] in
            guard let self, self.shortcutsReminderGeneration == generation, self.phase == .streaming, self.shortcuts == nil else { return }
            withAnimation(.easeOut(duration: 0.35)) { self.shortcutsReminder = reminder }
            self.updateChrome()
            DispatchQueue.main.asyncAfter(deadline: .now() + 5) { [weak self] in
                guard let self, self.shortcutsReminderGeneration == generation else { return }
                self.hideShortcutsReminder()
            }
        }
    }

    private func hideShortcutsReminder() {
        shortcutsReminderGeneration += 1
        guard shortcutsReminder != nil else { return }
        withAnimation(.easeIn(duration: 0.35)) { shortcutsReminder = nil }
        updateChrome()
    }

    // MARK: - Barre au pointeur

    /// Contre le bord haut de l'image, dans la largeur de la barre, centrée.
    private func inOpenZone(_ spot: CGPoint) -> Bool {
        let width = barRect.width > 0 ? barRect.width : Self.barEstimatedWidth
        return spot.y <= Self.barEdge && abs(spot.x - input.bounds.width / 2) <= width / 2
    }

    /// Sur la barre, à 12 points près, ou entre elle et le bord haut.
    private func keepsBarOpen(_ spot: CGPoint) -> Bool {
        let width = barRect.width > 0 ? barRect.width : Self.barEstimatedWidth
        let rect = barRect.isEmpty ? CGRect(x: (input.bounds.width - width) / 2, y: 0, width: width, height: 96) : barRect
        return spot.x >= rect.minX - Self.barMargin && spot.x <= rect.maxX + Self.barMargin && spot.y <= rect.maxY + Self.barMargin
    }

    /// La barre peut s'ouvrir au pointeur : partie en cours, app au premier
    /// plan, fenêtre clé, souris libre, aucun bouton tenu.
    private var pointerCanOpen: Bool {
        phase == .streaming && !barVisible && NSApp.isActive && window?.isKeyWindow == true && !mouseCaptured
    }

    /// Le pointeur libre a bougé : resté un quart de seconde contre le bord
    /// haut, il ouvre la barre (un passage rapide ne l'ouvre pas).
    private func pointerMoved(_ spot: CGPoint?) {
        guard pointerCanOpen, let spot, inOpenZone(spot), NSEvent.pressedMouseButtons == 0 else {
            openBar?.cancel()
            openBar = nil
            return
        }
        guard openBar == nil else { return }
        openBar = Task { [weak self] in
            try? await Task.sleep(for: Self.barOpenDelay)
            guard !Task.isCancelled, let self else { return }
            self.openBar = nil
            guard self.pointerCanOpen, NSEvent.pressedMouseButtons == 0, let spot = self.input.pointerSpot, self.inOpenZone(spot) else { return }
            self.setBar(true)
        }
    }

    /// Barre ouverte au pointeur : elle se referme 0,4 s après qu'il l'a
    /// quittée (regardé dix fois par seconde : un pointeur sur ses boutons
    /// n'envoie plus de mouvement à l'image).
    private func watchPointer() {
        watchBar?.cancel()
        watchBar = Task { [weak self] in
            var awaySince: Date?
            while !Task.isCancelled {
                try? await Task.sleep(for: .milliseconds(100))
                guard let self, !Task.isCancelled, self.barVisible else { return }
                if self.padMode || self.panel != nil { awaySince = nil; continue }
                if let spot = self.input.pointerSpot, self.keepsBarOpen(spot) {
                    awaySince = nil
                } else if let since = awaySince {
                    if Date().timeIntervalSince(since) >= Self.barCloseDelay { self.setBar(false) }
                } else {
                    awaySince = Date()
                }
            }
        }
    }

    /// Ouvre ou ferme la barre (`pad` : ouverte par la manette, qui la pilote).
    /// Ouverte, la souris est rendue et la console ne reçoit plus rien.
    func setBar(_ visible: Bool, pad: Bool = false) {
        openBar?.cancel()
        openBar = nil
        if visible {
            guard phase == .streaming, !barVisible else { return }
            deck.clear()
            if mouseCaptured { input.releaseAll() }
            input.suspended = true
            play?.setCaptured(true)
            padMode = pad
            barVisible = true
            watchPointer()
        } else {
            guard barVisible else { return }
            watchBar?.cancel()
            watchBar = nil
            padMode = false
            panel = nil
            barVisible = false
            input.suspended = false
            play?.setCaptured(false)
            window?.makeFirstResponder(input)
        }
        updateChrome()
    }

    /// La couche de la barre n'est dans la fenêtre que si elle a quelque chose
    /// à montrer (l'image va ainsi directement à l'écran) ; le trait de repère
    /// s'allume là où le geste qui ouvre la barre est possible.
    private func updateChrome() {
        var now: Set<String> = []
        if phase == .streaming {
            if barVisible { now.insert("barre") }
            if let panel { now.insert("panneau \(panel.rawValue)") }
            if pinned { now.insert("mesures épinglées") }
            if notice != nil { now.insert("avis") }
            if shortcuts != nil { now.insert("raccourcis") }
        }
        overlayLog.note(now, on: window)
        let needed = phase != .streaming || !revealed || barVisible || pinned || notice != nil || shortcuts != nil
        hideChrome?.cancel()
        hideChrome = nil
        if leavingPicture {
            // La fenêtre sort du plein écran : l'image seule, sans SwiftUI par-dessus.
            chrome?.isHidden = true
        } else if needed {
            chrome?.isHidden = false
        } else if chrome?.isHidden == false {
            // Le temps que la barre s'en aille.
            hideChrome = Task { [weak self] in
                try? await Task.sleep(for: .milliseconds(400))
                guard let self, !Task.isCancelled, !self.barVisible, !self.pinned, self.shortcuts == nil, self.notice == nil, self.phase == .streaming else { return }
                self.chrome?.isHidden = true
            }
        }
        play?.setTopMarker(phase == .streaming && !barVisible && NSApp.isActive && window?.isKeyWindow == true && !mouseCaptured)
    }

    // MARK: - Manette

    /// Options + Create + L1 + R1 : la barre s'ouvre et la manette la pilote,
    /// ou se ferme.
    private func padCombo() {
        guard phase == .streaming else { return }
        if shortcuts != nil { return closeShortcuts() }
        if barVisible {
            setBar(false)
        } else {
            setBar(true, pad: true)
        }
    }

    private func padNavigate(_ key: PadKey) {
        // La liste des raccourcis ouverte : B (○) la ferme.
        if shortcuts != nil {
            if key == .back { closeShortcuts() }
            return
        }
        guard barVisible else { return }
        // Barre ouverte au pointeur, la manette la prend.
        if !padMode, key != .back {
            deck.clear()
            padMode = true
            updateChrome()
            return
        }
        switch key {
        case .left: deck.move(-1, 0)
        case .right: deck.move(1, 0)
        case .up: deck.move(0, -1)
        case .down: deck.move(0, 1)
        case .accept: deck.press()
        case .back: if panel != nil { panel = nil } else { setBar(false) }
        }
    }

    #if DEBUG
    func trialPad(_ key: String) {
        let keys: [String: PadKey] = ["gauche": .left, "droite": .right, "haut": .up, "bas": .down, "croix": .accept, "rond": .back]
        if let k = keys[key] { padNavigate(k) }
    }
    #endif

    /// Écran à cadence variable : le plein écran attend la première image.
    private var fullScreenDue = false
    /// Le passage en plein écran, avant la plongée : rien n'est écrit à côté du bloc.
    private(set) var enteringPicture = false
    private var leavingPicture = false
    /// Ancien dessin au-dessus de la vidéo : rien n'y change tout seul (docs/surimpressions-mac.md).
    var stillOnVideo: Bool { phase == .streaming && !tracing && isFullScreen && chrome?.isHidden == false && window.map { FullScreenForPicture.waits($0, traced: false) } == true }

    /// La première image est là : on y entre.
    private func reveal() {
        guard !revealed, !finished, phase == .connecting, !enteringPicture else { return }
        if fullScreenDue, let window {
            fullScreenDue = false
            if !window.styleMask.contains(.fullScreen) {
                enteringPicture = true
                objectWillChange.send()
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) { [weak self] in
                    guard let self, !self.finished, let window = self.window else { self?.enteringPicture = false; return }
                    FullScreenLine.shared.enter(window) { [weak self] in
                        self?.enteringPicture = false
                        self?.reveal()
                    }
                }
                return
            }
        }
        revealed = true
        phase = .streaming
        steps.picture()
        KyberLog.app.notice("départ (console) : \(SurfacePainter.says(self.tracing), privacy: .public) (\(OverlayLog.place(self.window), privacy: .public))")
        scene.open { [weak self] in self?.play?.snapshot() }
        updateChrome()
        showShortcutsReminder()
    }

    // MARK: - Mesures

    /// Une fois par seconde pendant la partie : les mesures, et les pertes
    /// additionnées depuis le début.
    private func startStats() {
        guard statsTask == nil else { return }
        statsTask = PlayStationPart.statsLoop(play: { [weak self] in self?.play }, remote: { [weak self] in self?.remote }) { [weak self] second in
            guard let self else { return }
            if let route = second.route, route != self.path { self.path = route }
            self.followPower()
            guard let s = second.stats else { return }
            self.lostTotal += s.lost
            self.repairedTotal += s.recovered
            // Ancien dessin, écran à cadence variable : les mesures s'arrêtent tant que la barre se voit.
            guard !self.stillOnVideo else { return }
            self.stats = s
            self.rates = Array(self.rates.dropFirst()) + [s.mbps]
            if s.width > 0 { self.picture = CGSize(width: s.width, height: s.height) }
        }
    }

    /// App au premier plan ou non, manettes branchées ou débranchées.
    private func observe() {
        let center = NotificationCenter.default
        for name in [NSApplication.didBecomeActiveNotification, NSApplication.didResignActiveNotification] {
            observers.append(center.addObserver(forName: name, object: nil, queue: .main) { [weak self] note in
                MainActor.assumeIsolated {
                    // Spotlight, ⌘Espace : la fenêtre peut garder le clavier,
                    // rien ne doit rester tenu sur la console (MAC-17).
                    if note.name == NSApplication.didResignActiveNotification { self?.input.releaseAll() }
                    self?.updateChrome()
                }
            })
        }
        // L'écran ou sa cadence change : le tracé dans l'image en dépend.
        for (name, object) in [(NSApplication.didChangeScreenParametersNotification, nil), (NSWindow.didChangeScreenNotification, window)] as [(Notification.Name, Any?)] {
            observers.append(center.addObserver(forName: name, object: object, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.followPainter() }
                // Relu une fois l'écran posé : macOS peut annoncer un instant une cadence fixe.
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.8) { [weak self] in self?.followPainter() }
            })
        }
        for name in [Notification.Name.GCControllerDidConnect, .GCControllerDidDisconnect] {
            observers.append(center.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated {
                    guard let self else { return }
                    // Ce que voit le cœur (SDL), qui décide du clavier ; SDL la
                    // voit un peu après GameController : relu aussi 1 s plus tard.
                    self.padConnected = Self.padsSeen
                    self.updateChrome()
                    DispatchQueue.main.asyncAfter(deadline: .now() + 1) { [weak self] in
                        guard let self else { return }
                        self.padConnected = Self.padsSeen
                        self.updateChrome()
                    }
                }
            })
        }
    }

    private func stateChanged(_ s: PlayStationPlay.State) {
        switch s {
        case .connecting:
            // Aussi pour une partie reprise après une coupure : les étapes
            // reviennent par-dessus la dernière image.
            phase = .connecting
            if !revealed { steps.at(.connecting) }
        case let .streaming(w, h, hdr):
            if w > 0 { picture = CGSize(width: w, height: h) }
            KyberLog.app.notice("PlayStation : image \(w)x\(h) \(hdr ? "HDR" : "SDR", privacy: .public)")
            // Le lecteur du cœur tourne maintenant : ses manettes font foi.
            padConnected = Self.padsSeen
            if revealed {
                // Partie reprise après une coupure : l'image revient seule.
                phase = .streaming
            } else {
                steps.at(.firstImages)
                DispatchQueue.main.asyncAfter(deadline: .now() + Self.revealDelay) { [weak self] in
                    self?.reveal()
                }
            }
            startStats()
        case let .cantDisplay(on):
            cantDisplay = on
        case let .ended(e):
            guard !finished else { return }
            end = e
            input.endConsoleKeyboard()
            consoleKeyboard = false
            setBar(false)
            pinned = false
            keepPicture()
            cantDisplay = false
            closeShortcuts()
            hideShortcutsReminder()
            statsTask?.cancel()
            statsTask = nil
            // Fin voulue ici (fenêtre fermée) ou mise en veille : la fenêtre se ferme.
            let text = resting ? nil : PSText.end(e)
            steps.stop()
            phase = .ended(text)
            if text != nil {
                scene.isHidden = false
                let last = play?.snapshot()
                leavingPicture = FullScreenForPicture.leave(revealed ? window : nil, holding: last, under: scene, traced: tracing) { [weak self] in
                    guard let self else { return }
                    self.leavingPicture = false
                    guard !self.finished else { return }
                    self.scene.trouble()
                    self.updateChrome()
                }
            }
            stopPlay()
            if text == nil { close() }
        }
        updateChrome()
    }

    /// Arrêt de la partie hors du fil principal (`kn_ps_stop` attend sa fin).
    private func stopPlay() {
        guard let play else { return }
        self.play = nil
        // Par le relais, la Station reste jointe jusqu'à la fin de l'arrêt (DISCONNECT).
        PlayStationPart.stop(play, keeping: remote)
        remote = nil
    }

    private func captureChanged(_ captured: Bool) {
        mouseCaptured = captured
        showReleaseHint = captured
        // Un clic dans l'image (souris prise) ferme la barre.
        if captured { setBar(false) }
        updateChrome()
        if captured {
            DispatchQueue.main.asyncAfter(deadline: .now() + 3) { [weak self] in self?.showReleaseHint = false }
        }
    }

    func close() {
        guard !finished else { return }
        finished = true
        waking.stop()
        keepPicture()
        steps.stop()
        openBar?.cancel()
        watchBar?.cancel()
        statsTask?.cancel()
        hideChrome?.cancel()
        shortcutsKeys?.stop()
        shortcutsKeys = nil
        observers.forEach { NotificationCenter.default.removeObserver($0) }
        observers = []
        input.onPointerMoved = nil
        input.onShortcut = nil
        input.releaseAll()
        input.play = nil
        stopPlay()
        streamView.detach()
        // En plein écran : sortie d'abord (sinon un espace noir reste), puis
        // fermeture ; 3 s au plus. La session se retient jusque-là.
        if let window, window.styleMask.contains(.fullScreen) || FullScreenLine.shared.holds(window) {
            FullScreenLine.shared.leave(window) { self.dropWindow() }
        } else {
            dropWindow()
        }
    }

    /// Une fois sortie du plein écran (ou tout de suite) : fenêtre fermée, fin dite.
    private func dropWindow() {
        guard let window else { return }
        self.window = nil
        window.delegate = nil
        window.orderOut(nil)
        window.close()
        onEnd(self, end)
    }

    /// La barre, les panneaux et les avis, tracés dans l'image au lieu d'une couche par-dessus.
    private(set) var painter: SurfacePainter?
    private var painting: AnyCancellable?
    private var resized: AnyCancellable?
    /// Comme pour un ordinateur : d'office sur un écran à cadence variable, de la connexion à la fin.
    @Published private(set) var tracing = false
    var pageShown = 0 { didSet { if pageShown != oldValue, tracing { painter?.poke() } } }
    private var chromeVeil: PaintVeil?

    private func followPainter() {
        guard let painter, let chrome else { return }
        if window?.screen != nil || SurfacePainter.asked != nil {
            let now = SurfacePainter.traces(variable: window?.screen.map(DisplayInfo.variableRefresh) == true)
            scene.trace(now, scale: streamView.pixelsPerPoint)
            if now != tracing { tracing = now }
        }
        // Le bloc, puis la vidéo. Arrêtée (`stuck`), l'image ne porterait plus rien : la vue se montre.
        let paints = tracing && (scene.carries || hasPlay && !stuck && streamView.carriesOverlays)
        chromeVeil?.isClear = paints
        chromeVeil?.settle()
        if !paints { painter.clear() } else if !chrome.isHidden || painter.showing { painter.poke() }
    }

    /// L'écran n'affichait plus l'image : elle est arrêtée jusqu'au prochain plein écran.
    @Published private(set) var stuck = false

    /// Rien ne s'affiche depuis 2 s : comme pour un ordinateur (EcranRegles.swift).
    private func screenStuck() {
        let verdict = window.map { ScreenState.now($0).verdict }
        guard phase == .streaming, let window, verdict == .stop else {
            play?.setStuck(false, rearm: verdict == .wait)
            return
        }
        KyberLog.app.error("console : rien d'affiché en 2 s (\(OverlayLog.place(window), privacy: .public)), plus d'image, sortie du plein écran")
        stuck = true
        setBar(false)
        updateChrome()
        FullScreenLine.shared.leave(window)
    }

    // MARK: NSWindowDelegate

    /// Plein écran sans barre des menus ni Dock, comme une session
    /// d'ordinateur : le haut de l'écran est à la barre de la partie (sinon
    /// la barre des menus et la barre de titre descendent et la cachent).
    nonisolated func window(_ window: NSWindow, willUseFullScreenPresentationOptions proposedOptions: NSApplication.PresentationOptions = []) -> NSApplication.PresentationOptions {
        [.fullScreen, .hideDock, .hideMenuBar]
    }

    /// La fenêtre perd le clavier : souris rendue, tout relâché.
    nonisolated func windowDidResignKey(_ notification: Notification) {
        MainActor.assumeIsolated {
            input.releaseAll()
            updateChrome()
        }
    }

    nonisolated func windowDidBecomeKey(_ notification: Notification) {
        MainActor.assumeIsolated { updateChrome() }
    }

    nonisolated func windowDidEnterFullScreen(_ notification: Notification) {
        MainActor.assumeIsolated {
            isFullScreen = true
            onFullScreen(true)
            if leftFullScreen { leftFullScreen = false }
            // Repassée en plein écran : on réessaie.
            if stuck { stuck = false; play?.setStuck(false, rearm: true) }
        }
    }

    nonisolated func windowDidExitFullScreen(_ notification: Notification) {
        MainActor.assumeIsolated {
            isFullScreen = false
            onFullScreen(false)
        }
    }

    nonisolated func windowShouldClose(_ sender: NSWindow) -> Bool {
        MainActor.assumeIsolated { close() }
        return false
    }
}
