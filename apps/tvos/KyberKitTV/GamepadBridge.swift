// Manettes et télécommande de l'Apple TV (GameController) → kynput.
//
// tvOS ne passe pas par SDL : chaque manette (Xbox, DualSense, DualShock,
// MFi) devient un joueur sur l'ordinateur, dans l'ordre où elle s'est
// allumée (J1 à J4), avec ses vibrations. La Siri Remote pilote l'app ; en
// session, son bouton Retour ouvre le menu, et son pavé peut servir de souris.
//
// iPhone et iPad : la manette à l'écran (`setScreenPad`, dessinée par l'app)
// prend aussi une place, la première libre, annoncée comme une manette
// Xbox 360 à son affichage et débranchée à son retrait, avec les mêmes
// paquets et les mêmes précautions que les autres (annonce après la
// connexion des entrées et à chaque reconnexion, tout relâché au menu, en
// arrière-plan et en fin de session) ; les vibrations du jeu qui la visent
// passent par le moteur de l'appareil. Elle ne vit que le temps d'une session.
//
// L1 + R1 + Start + Select (comme sur Mac) ouvre aussi le menu : la manette
// pilote alors KyberNow et le jeu ne reçoit plus rien. La combinaison et les
// touches tenues de chaque manette sont suivies par PadCombo (partagé avec le
// Mac), formée après 250 ms tenues. Le pont ne décide pas : il signale la
// combinaison, et c'est le contrôleur de session qui prend la manette
// (`setCaptured`) quand le menu s'ouvre vraiment. Hors session (connexion,
// reconnexion), rien n'est pris et la manette reste au jeu.
//
// Fils : tout GameController (manettes, télécommande, clavier et souris
// Bluetooth) arrive sur une seule file série `userInteractive`
// (`InputQueue.device`, partagée avec la couche de pointeur), jamais sur le
// fil principal, où une animation SwiftUI retarderait une touche de plusieurs
// millisecondes (pics au-delà de 16 ms). L'état interne (places, menu pris,
// manette en souris, axes en attente, moteurs) n'est touché que sur cette
// file ; seuls `pads`, `live`, `lastKind`, `remoteConnected`, `notice` et le
// rappel vers l'interface (`onMenuRequest`) remontent sur le fil principal. Les
// réglages venus de l'interface sont recopiés sur la file.
//
// Partie sur une console PlayStation (`attachConsole`) : les manettes vont au
// lecteur de manettes du cœur (`ConsolePads`) au lieu de la chaîne kynput ;
// le cœur suit lui-même Options + Create + L1 + R1 (la barre de la partie)
// et, barre ouverte, envoie une manette au repos à la console. Le pavé
// tactile de la DualSense y est un pavé (doigts et clic), pas Select ; ses
// mouvements partent aussi ; Home devient le bouton PS (réglage « Bouton
// Guide » sur Jeu ; « Appui long » n'y vaut pas : Options et Create doivent
// arriver tout de suite pour la combinaison). Vibrations et gâchettes adaptatives
// reviennent de la console par `ConsolePads.setFeedback`.

@_implementationOnly import CKyberNow
import Combine
import CoreHaptics
import GameController
import UIKit

public final class GamepadBridge: ObservableObject {
    public static let shared = GamepadBridge()

    public enum Kind: String, Sendable {
        case xbox, playstation, other
    }

    /// Une manette vue par l'app.
    public struct Pad: Identifiable, Equatable, Sendable {
        public let id: UInt32
        public let name: String
        public let kind: Kind
        /// Joueur sur l'ordinateur, de 1 à 4 ; 0 : en attente (cinquième
        /// manette, pas branchée sur l'ordinateur).
        public let player: Int
        public var battery: Float?
        public var charging: Bool
        public var rumbles: Bool
        /// Ce que l'essai peut lui demander d'appuyer, gâchettes comprises (`PadButton.name`, « l2 », « r2 », « touchpad »).
        public var buttons: Set<String> = []
        /// Cinquième manette (ou plus) : l'ordinateur n'en voit que quatre.
        public var waiting: Bool { player == 0 }
        /// « J2 », ou « en attente ».
        public var label: String { waiting ? String(localized: "en attente", bundle: .kyberKit) : String(localized: "J\(player)", bundle: .kyberKit) }
    }

    /// État en direct d'une manette (écran de test).
    public struct Live: Equatable, Sendable {
        public var pressed: Set<String> = []
        public var leftStick = CGPoint.zero
        public var rightStick = CGPoint.zero
        public var leftTrigger: Float = 0
        public var rightTrigger: Float = 0
        /// La manette a donné la position de ses sticks : avant, zéro ne veut
        /// rien dire (`PadSticks.tick`).
        public var heard = false
        /// Les sticks tels que la manette les donne, pour la page « Manettes ».
        public var raw: PadSticks.Raw { .init(left: leftStick, right: rightStick) }
        /// Penchée à droite, puis vers soi : de -1 à 1 ; nil : pas de capteur.
        public var tilt: CGPoint?
        public init() {}
    }

    /// File unique des entrées de GameController (manettes, télécommande,
    /// clavier et souris Bluetooth) et de la couche de pointeur : série,
    /// `userInteractive` (`InputQueue.device`, KyberKit).
    static let queue = InputQueue.device
    private var queue: DispatchQueue { Self.queue }

    // Publié sur le fil principal.
    @Published public private(set) var pads: [Pad] = []
    @Published public private(set) var remoteConnected = false
    /// Dernière manette utilisée : les glyphes de l'interface la suivent.
    @Published public private(set) var lastKind: Kind?
    /// États en direct, publiés 30 fois par seconde tant que `monitoring`.
    @Published public private(set) var live: [UInt32: Live] = [:]
    /// Message court pour la session (capsule) : manette en attente, ou qui
    /// prend une place libérée. Effacé au bout de 6 s.
    @Published public private(set) var notice: String?
    private var noticeClear: DispatchWorkItem?

    // Réglés du fil principal, recopiés sur la file (`config`).
    public var monitoring = false {
        didSet { let v = monitoring; queue.async { self.setMonitoring(v) } }
    }
    /// L1 + R1 + Start + Select, ou bouton Retour de la télécommande, en
    /// session. Appelé sur le fil principal.
    public var onMenuRequest: (() -> Void)?
    /// Un bouton appuyé pendant que l'app tient les manettes (`setCaptured`) :
    /// son nom (`PadButton.name` : « b »…), sur le fil principal. La liste
    /// des raccourcis de l'iPhone et de l'iPad se ferme ainsi par B.
    public var onCapturedPress: ((String) -> Void)?
    /// L'Apple TV est un écran de plus d'un ordinateur : rien ne part d'ici vers lui, et toute touche de la
    /// télécommande ou d'une manette le dit (fil principal).
    public var onDisplayPress: (() -> Void)? {
        didSet { let v = onDisplayPress != nil; configure { $0.display = v } }
    }
    /// La télécommande sert de souris (pavé = déplacement, clic = clic gauche).
    public var remoteMouse = false {
        didSet { let v = remoteMouse; configure { $0.remoteMouse = v } }
    }
    /// Le bouton Retour de la télécommande ouvre le menu de session.
    public var menuFromRemote = true {
        didSet { let v = menuFromRemote; configure { $0.menuFromRemote = v } }
    }
    /// L1 + R1 + Start + Select ouvre le menu de session.
    public var menuFromCombo = true {
        didSet { let v = menuFromCombo; configure { $0.menuFromCombo = v } }
    }
    /// Vibrations renvoyées par le jeu.
    public var rumbleEnabled = true {
        didSet { let v = rumbleEnabled; configure { $0.rumbleEnabled = v } }
    }
    /// Ordre fixe : chaque manette retrouve sa place (J1…J4) d'une session à l'autre.
    public var fixedOrder = false {
        didSet { let v = fixedOrder; configure { $0.fixedOrder = v } }
    }
    /// La manette sert de souris et de clavier (menu de session, profil Bureau) :
    /// stick gauche = pointeur, droit = molette, A / ✕ clic, X / □ clic droit,
    /// B / ○ clic du milieu, croix = flèches, L1 / R1 = Alt + Tab, Start =
    /// touche Windows, Select = Échap ; LT ralentit, RT accélère. Le jeu ne
    /// reçoit plus la manette ; coupé, elle redevient une manette.
    public var padMouse = false {
        didSet { let v = padMouse; queue.async { self.setPadMouse(v) } }
    }
    /// Face à une Station Mac (docs/link-ui.md, « Manette en souris ») : L1 / R1
    /// tiennent ⌘ au lieu d'Alt (⇧ ⌘ ⇥ / ⌘ ⇥), Start envoie ⌘ Espace (Spotlight).
    /// Faux pour un invité ou un ami qui emprunte (comportement d'un PC).
    public var macKeys = false {
        didSet { let v = macKeys; configure { $0.macKeys = v } }
    }
    /// Bouton Guide de la manette (Xbox, PS) : qui le reçoit.
    public enum GuideMode: String, CaseIterable, Sendable {
        /// Le bouton Home reste à tvOS (accueil, Centre de contrôle).
        case system
        /// Le bouton Home va au jeu (Steam Big Picture, Game Bar), si tvOS le
        /// laisse : demandé par `preferredSystemGestureState = .disabled`
        /// pendant la session (et l'écran de test), jamais garanti.
        case game
        /// Le bouton Home reste à tvOS ; Menu ou Options tenus 600 ms
        /// envoient Guide au jeu.
        case longPress
    }
    public var guideMode: GuideMode = .game {
        didSet { let v = guideMode; queue.async { self.setGuideMode(v) } }
    }
    /// Vitesse du pointeur à la manette (1 : normale).
    public var padMouseSpeed: Double = 1 {
        didSet { let v = padMouseSpeed; configure { $0.padMouseSpeed = v } }
    }
    /// Couche de pointeur de la vue de session (fil principal) : en mode
    /// bureau, elle tient la position du pointeur et l'envoie en absolu, sur
    /// cette même file ; nil : déplacements relatifs.
    func setPointer(_ layer: PointerLayer?) {
        queue.async { self.pointer = layer }
    }
    /// Sur la file seulement.
    private var pointer: PointerLayer?

    /// Copie des réglages, lue sur la file seulement.
    private struct Config {
        var monitoring = false
        var remoteMouse = false
        var menuFromRemote = true
        var menuFromCombo = true
        var rumbleEnabled = true
        var fixedOrder = false
        var padMouse = false
        var macKeys = false
        var padMouseSpeed = 1.0
        var guideMode = GuideMode.game
        var display = false
    }
    private var config = Config()

    private func configure(_ change: @escaping (inout Config) -> Void) {
        queue.async { change(&self.config) }
    }

    /// Vérifie (Debug) qu'on est bien sur la file des entrées.
    @inline(__always) private func onQueue() {
        #if DEBUG
        dispatchPrecondition(condition: .onQueue(Self.queue))
        #endif
    }

    private final class Slot {
        /// nil : la manette à l'écran (iPhone, iPad).
        let controller: GCController?
        let id: UInt32
        /// 1 à 4 ; 0 : en attente, rien ne part vers l'ordinateur.
        var player: Int
        var active: Bool { player > 0 }
        var live = Live()
        var motors: Motors?
        /// Bouton Guide par appui long : Menu ou Options tenus, pas encore
        /// envoyés (minuterie de 600 ms), et ceux qui tiennent le Guide.
        var deferred: [PadButton: DispatchWorkItem] = [:]
        var guideHeld = Set<PadButton>()
        /// Appui court rendu au relâchement : le relâchement suit 50 ms après.
        var tapRelease: [PadButton: DispatchWorkItem] = [:]
        /// Ce qu'un jeu de l'ordinateur demande à ses gâchettes et à sa lumière.
        var effect = GameEffect()
        /// Le clic du pavé tactile tenu est parti comme tel, pas en Select.
        var touchClick = false
        /// Ses capteurs tournent pour l'écran des manettes.
        var tilting = false
        var isScreen: Bool { controller == nil }
        private let since = ContinuousClock.now
        /// Un stick n'est pas à zéro, ou la manette a eu le temps de le dire.
        var heard: Bool { live.leftStick != .zero || live.rightStick != .zero || since.duration(to: .now) >= .milliseconds(500) }
        init(controller: GCController?, id: UInt32, player: Int) {
            self.controller = controller
            self.id = id
            self.player = player
        }
    }

    // Sur la file seulement.
    private var slots: [ObjectIdentifier: Slot] = [:]
    /// Combinaison du menu et touches tenues, par manette (`slot.id`).
    private let combo = PadCombo(on: GamepadBridge.queue)
    private var nextID: UInt32 = 1
    private weak var input: InputPipeline?
    /// Partie sur une console PlayStation : les manettes vont au lecteur du
    /// cœur (`ConsolePads`), pas à une chaîne d'entrées.
    private var console = false
    /// La manette pilote l'app (menu ouvert) : rien ne part vers l'ordinateur.
    private var captured = false
    private var liveTimer: DispatchSourceTimer?
    private var liveDirty = false
    private var lastTouch: CGPoint?
    private var lastTouchTime: TimeInterval = 0
    /// Écran de l'ordinateur (pixels) : la vitesse du pointeur s'y rapporte.
    private var hostSize = CGSize(width: 1920, height: 1080)
    private var batteryTimer: DispatchSourceTimer?
    private var publishedKind: Kind?
    private var remotePresent = false

    private init() {
        // Les notifications arrivent sur le fil principal ; tout le reste se
        // passe sur la file.
        NotificationCenter.default.addObserver(forName: .GCControllerDidConnect, object: nil, queue: .main) { [weak self] note in
            guard let self, let c = note.object as? GCController else { return }
            self.queue.async { self.connected(c) }
        }
        NotificationCenter.default.addObserver(forName: .GCControllerDidDisconnect, object: nil, queue: .main) { [weak self] note in
            guard let self, let c = note.object as? GCController else { return }
            self.queue.async { self.disconnected(c) }
        }
        combo.onFormed = { [weak self] id in self?.comboFormed(id) }
        let present = GCController.controllers()
        queue.async { present.forEach(self.connected) }
        GCController.startWirelessControllerDiscovery {}
        // Arrière-plan (bouton TV, autre app, veille) : les relâchements qui
        // suivent ne nous parviendront pas, rien ne doit rester enfoncé sur
        // l'ordinateur. Au retour, l'état réel des manettes est renvoyé.
        // Sans attendre la file depuis le fil principal (un appel lent du cœur
        // y figerait l'interface) : une tâche d'arrière-plan garde l'app
        // éveillée le temps que tout parte.
        for name in [UIApplication.willResignActiveNotification, UIApplication.didEnterBackgroundNotification] {
            NotificationCenter.default.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                guard let self else { return }
                let app = UIApplication.shared
                var task = UIBackgroundTaskIdentifier.invalid
                task = app.beginBackgroundTask(withName: "relâcher les manettes") {
                    app.endBackgroundTask(task)
                    task = .invalid
                }
                self.queue.async {
                    self.appLeft()
                    DispatchQueue.main.async {
                        guard task != .invalid else { return }
                        app.endBackgroundTask(task)
                        task = .invalid
                    }
                }
            }
        }
        NotificationCenter.default.addObserver(forName: UIApplication.didBecomeActiveNotification, object: nil, queue: .main) { [weak self] _ in
            guard let self else { return }
            self.queue.async { self.appBack() }
        }
        let battery = DispatchSource.makeTimerSource(queue: queue)
        battery.schedule(deadline: .now() + 30, repeating: 30, leeway: .seconds(1))
        battery.setEventHandler { [weak self] in
            guard let self else { return }
            self.publishPads()
            if let input = self.input { for slot in self.slots.values where slot.active { self.sendBattery(slot, to: input) } }
        }
        battery.resume()
        batteryTimer = battery
    }

    /// Écran de test : l'état en direct est publié 30 fois par seconde tant
    /// qu'il est à l'écran, et seulement alors.
    private func setMonitoring(_ on: Bool) {
        onQueue()
        config.monitoring = on
        // Les touches ne sont suivies qu'à l'écran de test : on repart de
        // celles réellement tenues.
        if on {
            for slot in slots.values {
                slot.live.pressed = Self.heldNames(slot)
                readSticks(slot)
            }
        }
        // Penchée, la manette fait pencher son dessin : ses capteurs ne tournent que le temps de l'écran.
        if !on { for slot in slots.values where slot.tilting { slot.tilting = false; slot.live.tilt = nil; setSensors(slot, on: false) } }
        if on, liveTimer == nil {
            let timer = DispatchSource.makeTimerSource(queue: queue)
            timer.schedule(deadline: .now(), repeating: 1.0 / 30, leeway: .milliseconds(5))
            timer.setEventHandler { [weak self] in self?.publishLive() }
            timer.resume()
            liveTimer = timer
            liveDirty = true
        } else if !on {
            liveTimer?.cancel()
            liveTimer = nil
        }
        applyHomeGesture()
    }

    private static func heldNames(_ slot: Slot) -> Set<String> {
        guard let pad = slot.controller?.extendedGamepad else { return [] }
        return Set(buttons(pad).filter { $0.0?.isPressed == true }.map(\.1.name))
    }

    /// GameController ne signale que les changements : un stick immobile et
    /// décalé garderait le zéro du départ.
    private func readSticks(_ slot: Slot) {
        guard let pad = slot.controller?.extendedGamepad else { return }
        slot.live.leftStick = CGPoint(x: CGFloat(pad.leftThumbstick.xAxis.value), y: CGFloat(pad.leftThumbstick.yAxis.value))
        slot.live.rightStick = CGPoint(x: CGFloat(pad.rightThumbstick.xAxis.value), y: CGFloat(pad.rightThumbstick.yAxis.value))
    }

    private func publishLive() {
        guard config.monitoring else { return }
        for slot in slots.values where !slot.live.heard && slot.heard {
            readSticks(slot)
            slot.live.heard = true
            liveDirty = true
        }
        for slot in slots.values {
            guard let m = slot.controller?.motion else { continue }
            if m.sensorsRequireManualActivation, !m.sensorsActive {
                if !slot.tilting { slot.tilting = true; setSensors(slot, on: true) }
                continue
            }
            let a = m.hasGravityAndUserAcceleration ? m.gravity : m.acceleration
            guard a.x != 0 || a.y != 0 || a.z != 0 else { continue }
            let tilt = CGPoint(x: (min(1, max(-1, a.x)) * 50).rounded() / 50, y: (min(1, max(-1, a.z)) * 50).rounded() / 50)
            if slot.live.tilt != tilt { slot.live.tilt = tilt; liveDirty = true }
        }
        guard liveDirty else { return }
        liveDirty = false
        let snapshot = Dictionary(uniqueKeysWithValues: slots.values.map { slot in
            var live = slot.live
            // Le clic du pavé vaut Select pour un ordinateur : ici, c'est le pavé qui s'allume.
            if live.pressed.contains("touchpad"), slot.controller?.extendedGamepad?.buttonOptions?.isPressed != true { live.pressed.remove("back") }
            return (slot.id, live)
        })
        DispatchQueue.main.async { self.live = snapshot }
    }

    /// Fil principal : rappel du contrôleur de session.
    private func requestMenu() {
        DispatchQueue.main.async { self.onMenuRequest?() }
    }

    // MARK: - Session

    /// Branche les manettes sur la chaîne d'entrées de la session (fil
    /// principal ; sans attendre : la file est série, ce qui suit y passe
    /// après).
    func attach(_ input: InputPipeline) {
        // Vibrations : reçues sur le fil de kynput, jouées depuis la file.
        input.onRumble = { [weak self] r in
            guard let self else { return }
            self.queue.async { self.rumble(r) }
        }
        // Gâchettes adaptatives, lumière, capteurs (docs/dualsense.md) : pareil.
        input.onPadEffect = { [weak self, weak input] id, report in
            guard let self else { return }
            self.queue.async {
                guard let input, self.input === input else { return }
                self.gameEffect(id, report)
            }
        }
        input.onPadMotionWanted = { [weak self, weak input] id, wanted in
            guard let self else { return }
            self.queue.async {
                guard let input, self.input === input, let slot = self.slots.values.first(where: { $0.id == id }) else { return }
                self.setSensors(slot, on: wanted)
            }
        }
        // Les manettes s'annoncent une fois les entrées reliées à l'ordinateur :
        // avant, l'annonce se perd, et l'ordinateur rejette ensuite les boutons
        // d'une manette qu'il ne connaît pas. (Une annonce en double est refusée
        // sans dommage ; après une reconnexion, elle est nécessaire.)
        input.onConnected = { [weak self, weak input] in
            guard let self else { return }
            self.queue.async {
                guard let input, self.input === input else { return }
                self.plugAll(input)
            }
        }
        queue.async { [self] in
            self.input = input
            if input.hostSize.width > 0, input.hostSize.height > 0 { hostSize = input.hostSize }
            // `captured` reste au contrôleur de session : l'image redémarre
            // (changement de profil) sans que le menu se ferme.
            for slot in slots.values { slot.motors?.setSession(true) }
            plugAll(input)
            updateMouseTimer()
            applyHomeGesture()
        }
    }

    private func plugAll(_ input: InputPipeline) {
        for slot in orderedSlots where slot.active {
            announce(slot, to: input)
        }
    }

    /// Une manette annoncée à l'ordinateur, avec ce qu'elle a au-delà de ses touches.
    private func announce(_ slot: Slot, to input: InputPipeline) {
        // Un écran de plus n'a pas de manette.
        guard !config.display else { return }
        guard let c = slot.controller else { return input.gamepadPlugOnScreen(id: slot.id) }
        let ids = Self.usbIDs(slot)
        input.gamepadPlug(id: slot.id, vendor: ids?.vendor, product: ids?.product)
        var features: Int32 = 0
        if c.motion?.hasRotationRate == true { features |= KN_PAD_FEATURE_MOTION }
        if c.extendedGamepad is GCDualSenseGamepad { features |= KN_PAD_FEATURE_TRIGGERS }
        if c.extendedGamepad is TouchpadGamepad { features |= KN_PAD_FEATURE_TOUCHPAD }
        if c.light != nil { features |= KN_PAD_FEATURE_LIGHTBAR }
        // Une manette Xbox n'a que des touches : l'ordinateur n'en apprend rien de plus.
        guard features != 0 else { return }
        input.gamepadFeatures(id: slot.id, UInt32(features | KN_PAD_FEATURE_BATTERY))
        sendBattery(slot, to: input)
    }

    private func sendBattery(_ slot: Slot, to input: InputPipeline) {
        guard let b = slot.controller?.battery, b.batteryState != .unknown else { return }
        input.gamepadBattery(id: slot.id, percent: UInt8(max(0, min(1, b.batteryLevel)) * 100), charging: b.batteryState != .discharging)
    }

    /// Un jeu demande des gâchettes ou une couleur à cette manette ; nil :
    /// plus aucun jeu ne la tient (droit retiré, autre vue, fin de session).
    private func gameEffect(_ id: UInt32, _ report: [UInt8]?) {
        onQueue()
        guard let slot = slots.values.first(where: { $0.id == id }) else { return }
        guard let report else { return giveBackEffect(slot, over: true) }
        guard let c = slot.controller,
              let now = slot.effect.asked(report, away: inBackground) else { return }
        ConsolePads.applyGame(report: now, to: c)
    }

    /// Fin de session, arrière-plan : gâchettes libres, couleur du joueur.
    private func giveBackEffect(_ slot: Slot, over: Bool) {
        guard over ? slot.effect.end() : slot.effect.leave(), let c = slot.controller else { return }
        if let ds = c.extendedGamepad as? GCDualSenseGamepad { ConsolePads.release(ds) }
        c.light?.color = Self.lightColor(slot.player)
    }

    /// L'écran de l'ordinateur a changé de taille : la vitesse du pointeur
    /// à la manette et à la Siri Remote suit la nouvelle définition.
    func setHostSize(_ size: CGSize) {
        guard size.width > 0, size.height > 0 else { return }
        queue.async { self.hostSize = size }
    }

    /// Fin de session (fil principal ; sans attendre). `keeping` : la chaîne
    /// d'entrées de la vue, gardée en vie jusqu'à ce que tout y soit relâché et
    /// débranché (la file ne la tient qu'en référence faible).
    func detach(keeping session: InputPipeline? = nil) {
        queue.async { [self] in
            defer { withExtendedLifetime(session) {} }
            for slot in slots.values {
                slot.motors?.stop()
                slot.motors?.setSession(false)
                giveBackEffect(slot, over: true)
                setSensors(slot, on: false)
            }
            if let input { releaseMouse(input) }
            stopMouseTimer()
            if let input {
                for slot in slots.values where slot.active {
                    releaseAll(slot, input: input)
                    input.gamepadUnplug(id: slot.id)
                }
            }
            input = nil
            captured = false
            rumbleLogged = []
            rumbleLoggedActive = []
            removeScreenPad()
            applyHomeGesture()
        }
    }

    /// Début d'une partie sur une console PlayStation (fil principal ;
    /// synchrone) : les manettes sont données au lecteur du cœur, leurs
    /// mouvements mesurés, et les retours de la console (vibrations,
    /// gâchettes adaptatives) joués sur la file.
    public func attachConsole() {
        ConsolePads.setFeedback { [weak self] e in
            guard let self else { return }
            self.queue.async { self.consoleFeedback(e) }
        }
        queue.async { [self] in
            guard !console else { return }
            console = true
            captured = false
            for slot in orderedSlots where slot.active {
                let ids = Self.usbIDs(slot)
                ConsolePads.plug(slot.id, vendor: ids?.vendor, product: ids?.product)
                slot.motors?.setSession(true)
                setSensors(slot, on: true)
            }
            applyHomeGesture()
            KyberLog.app.notice("manettes : partie sur une console (lecteur du cœur)")
        }
    }

    /// Fin de la partie (fil principal ; sans attendre) : tout est relâché et
    /// débranché du lecteur du cœur, gâchettes rendues libres.
    public func detachConsole() {
        ConsolePads.setFeedback(nil)
        queue.async { [self] in
            guard console else { return }
            for slot in slots.values {
                slot.motors?.stop()
                slot.motors?.setSession(false)
                setSensors(slot, on: false)
                if let ds = slot.controller?.extendedGamepad as? GCDualSenseGamepad { ConsolePads.release(ds) }
                if slot.active {
                    consoleReleaseAll(slot)
                    ConsolePads.unplug(slot.id)
                }
            }
            console = false
            captured = false
            rumbleLogged = []
            rumbleLoggedActive = []
            applyHomeGesture()
        }
    }

    /// Une touche vers la partie en cours : la console, ou l'ordinateur.
    private func sendButton(_ id: UInt32, _ button: PadButton, _ pressed: Bool) {
        if console {
            ConsolePads.button(id, button, pressed: pressed)
        } else {
            input?.gamepadButton(id: id, button, pressed: pressed)
        }
    }

    /// Partie sur console : touches tenues relâchées, axes au repos, doigts levés.
    private func consoleReleaseAll(_ slot: Slot) {
        dropLongPress(slot)
        for b in combo.pressed(slot.id) { ConsolePads.button(slot.id, b, pressed: false) }
        for a in PadAxis.allCases { ConsolePads.axis(slot.id, a, 0) }
        ConsolePads.touchClick(slot.id, pressed: false)
        ConsolePads.touch(slot.id, finger: 0, x: 0, y: 0)
        ConsolePads.touch(slot.id, finger: 1, x: 0, y: 0)
    }

    /// Mouvements de la manette mesurés (partie sur console) ou non.
    private func setSensors(_ slot: Slot, on: Bool) {
        guard let motion = slot.controller?.motion, motion.sensorsRequireManualActivation else { return }
        motion.sensorsActive = on
    }

    /// Retour de la console : vibrations sur les moteurs de la manette,
    /// gâchettes adaptatives sur une DualSense.
    private func consoleFeedback(_ e: ConsolePads.Feedback) {
        onQueue()
        guard console, !inBackground else { return }
        switch e {
        case let .rumble(r):
            guard let slot = slots.values.first(where: { $0.id == r.id }) else { return }
            if rumbleLogged.insert(r.id).inserted {
                KyberLog.app.notice("vibrations de la console : premier paquet pour \(self.name(slot), privacy: .public) (\(r.largeMotor)/\(r.smallMotor)) ; moteur \(slot.motors == nil ? "absent" : "prêt", privacy: .public)")
            }
            slot.motors?.play(large: r.largeMotor, small: r.smallMotor, durationMs: r.durationMs)
        case let .effect(id, report):
            guard let slot = slots.values.first(where: { $0.id == id }), let ds = slot.controller?.extendedGamepad as? GCDualSenseGamepad else { return }
            if rumbleLoggedActive.insert(id).inserted {
                KyberLog.app.notice("gâchettes adaptatives de la console : premier effet pour \(self.name(slot), privacy: .public)")
            }
            ConsolePads.apply(report: report, to: ds)
        }
    }

    /// Le menu s'ouvre (true) ou se ferme : la manette quitte ou rejoint le jeu.
    /// À l'ouverture, tout est remis à zéro sur l'ordinateur (touches tenues,
    /// six axes, et les clics et touches de la manette en souris) ; à la
    /// fermeture, un stick encore tenu est renvoyé tel quel.
    public func setCaptured(_ value: Bool) {
        queue.async { self.capture(value) }
    }

    private func capture(_ value: Bool) {
        onQueue()
        guard value != captured else { return }
        captured = value
        // Menu ouvert : le bouton Home revient à tvOS.
        applyHomeGesture()
        guard let input else { return }
        if value {
            for slot in slots.values { releaseAll(slot, input: input) }
            releaseMouse(input)
        } else {
            resync()
        }
    }

    /// Renvoie l'état réel des sticks et gâchettes : après une remise à zéro,
    /// GameController ne signale que les changements, et un stick tenu
    /// resterait muet. Les touches ne sont pas renvoyées (celle qui vient de
    /// fermer le menu ou de ramener l'app est encore enfoncée, le jeu ne doit
    /// pas la recevoir) ; seul leur état chez nous est remis d'aplomb, pour la
    /// combinaison et l'écran de test.
    private func resync() {
        for slot in slots.values { resync(slot) }
    }

    private func resync(_ slot: Slot) {
        guard input != nil || console, !captured, !config.padMouse, slot.active else { return }
        if slot.isScreen {
            resyncScreen(slot)
            return
        }
        guard let pad = slot.controller?.extendedGamepad else { return }
        let pressed = Set(Self.buttons(pad).filter { $0.0?.isPressed == true }.map(\.1))
        combo.set(pressed: pressed, for: slot.id)
        slot.live.pressed = Set(pressed.map(\.name))
        liveDirty = true
        axis(slot, .leftX, Self.stick(pad.leftThumbstick.xAxis.value))
        axis(slot, .leftY, Self.stick(-pad.leftThumbstick.yAxis.value))
        axis(slot, .rightX, Self.stick(pad.rightThumbstick.xAxis.value))
        axis(slot, .rightY, Self.stick(-pad.rightThumbstick.yAxis.value))
        axis(slot, .leftTrigger, Self.trigger(pad.leftTrigger.value))
        axis(slot, .rightTrigger, Self.trigger(pad.rightTrigger.value))
    }

    // MARK: - Arrière-plan

    private var inBackground = false

    private func appLeft() {
        // Les vibrations s'arrêtent avec l'app (un grondement continu durait
        // sur l'accueil de tvOS).
        if !inBackground { for slot in slots.values { slot.motors?.stop(); giveBackEffect(slot, over: false) } }
        if !inBackground, console {
            inBackground = true
            KyberLog.app.notice("app en arrière-plan : tout relâché sur la console")
            for slot in slots.values where slot.active { consoleReleaseAll(slot) }
            return
        }
        guard !inBackground, let input else { return }
        inBackground = true
        KyberLog.app.notice("app en arrière-plan : tout relâché sur l'ordinateur")
        for slot in slots.values { releaseAll(slot, input: input) }
        releaseMouse(input)
        // Clavier Bluetooth et tout le reste : l'ordinateur relâche de son côté.
        input.flushKeys()
    }

    private func appBack() {
        for slot in slots.values { slot.motors?.resume() }
        guard inBackground else { return }
        inBackground = false
        KyberLog.app.notice("app au premier plan")
        // L'ordinateur ne les redira pas : rien n'a changé pour lui.
        for slot in slots.values {
            if let c = slot.controller, let report = slot.effect.back() { ConsolePads.applyGame(report: report, to: c) }
        }
        resync()
    }

    // MARK: - Branchements

    /// Joueurs dans l'ordre, puis les manettes en attente dans leur ordre d'arrivée.
    private var orderedSlots: [Slot] {
        slots.values.sorted { ($0.active ? $0.player : 100, $0.id) < ($1.active ? $1.player : 100, $1.id) }
    }

    /// XInput n'expose que quatre manettes (ViGEm côté ordinateur) : une
    /// cinquième n'y serait jamais vue et pourrait prendre la place d'une autre.
    private static let maxPlayers = 4

    private func connected(_ c: GCController) {
        onQueue()
        // Ses gestionnaires sont appelés sur la file, pas sur le fil principal.
        c.handlerQueue = queue
        if c.extendedGamepad == nil {
            if c.microGamepad != nil { setUpRemote(c) }
            return
        }
        let key = ObjectIdentifier(c)
        guard slots[key] == nil else { return }
        let used = Set(slots.values.filter(\.active).map(\.player))
        let remembered = config.fixedOrder ? Self.rememberedPlayer(c) : nil
        let player = remembered.flatMap { used.contains($0) || $0 > Self.maxPlayers ? nil : $0 }
            ?? (1...Self.maxPlayers).first { !used.contains($0) } ?? 0
        let slot = Slot(controller: c, id: nextID, player: 0)
        nextID += 1
        slots[key] = slot
        // Sa zone, avant son premier axe ; aucun numéro de série ici : par modèle.
        let ids = Self.usbIDs(c)
        PadSticks.plug(slot.id, vendor: ids?.vendor, product: ids?.product, name: ids == nil ? c.vendorName ?? "" : Self.name(c))
        makeMotors(for: slot, key: key) { Motors(controller: c, label: Self.name(c)) }
        setUpPad(slot)
        if player > 0 {
            seat(slot, player)
        } else {
            c.playerIndex = .indexUnset
            KyberLog.app.notice("manette en attente : \(c.vendorName ?? "?", privacy: .public) (déjà quatre joueurs)")
            post(String(localized: "\(Self.name(c)) en attente : l'ordinateur ne voit que quatre manettes", bundle: .kyberKit))
        }
        publishPads()
    }

    /// Les moteurs d'une manette, créés sur la file des vibrations (Core
    /// Haptics peut y prendre des dizaines de millisecondes : la file des
    /// entrées ne les attend pas), puis posés sur la manette si elle est
    /// toujours là.
    private func makeMotors(for slot: Slot, key: ObjectIdentifier, _ make: @escaping () -> Motors?) {
        Motors.queue.async { [weak self] in
            let motors = make()
            guard let self else { return }
            self.queue.async {
                guard let current = self.slots[key], current === slot else { return }
                slot.motors = motors
                // Partie sur console comprise : sinon chaque (0, 0) arrêtait le moteur.
                motors?.setSession(self.input != nil || self.console)
                self.publishPads()
            }
        }
    }

    /// Donne une place (J1…J4) à une manette et l'annonce à l'ordinateur.
    private func seat(_ slot: Slot, _ player: Int) {
        slot.player = player
        if let c = slot.controller {
            Self.remember(c, player: player)
            c.playerIndex = GCControllerPlayerIndex(rawValue: player - 1) ?? .indexUnset
            c.light?.color = Self.lightColor(player)
        }
        if let input {
            announce(slot, to: input)
        } else if console {
            let ids = Self.usbIDs(slot)
            ConsolePads.plug(slot.id, vendor: ids?.vendor, product: ids?.product)
            setSensors(slot, on: true)
        }
        KyberLog.app.notice("manette branchée : \(slot.controller?.vendorName ?? "à l'écran", privacy: .public) (J\(player))")
        // Maintenant active : Home part au jeu si le réglage le veut (une
        // manette rallumée en pleine partie gardait Home à tvOS).
        applyHomeGesture()
    }

    /// Capsule de session (fil principal), effacée au bout de 6 s.
    private func post(_ text: String) {
        DispatchQueue.main.async {
            self.notice = text
            self.noticeClear?.cancel()
            let clear = DispatchWorkItem { [weak self] in self?.notice = nil }
            self.noticeClear = clear
            DispatchQueue.main.asyncAfter(deadline: .now() + 6, execute: clear)
        }
    }

    private func disconnected(_ c: GCController) {
        onQueue()
        if c.extendedGamepad == nil {
            setRemotePresent(GCController.controllers().contains { $0.extendedGamepad == nil && $0.microGamepad != nil && $0 !== c })
            return
        }
        guard let slot = slots.removeValue(forKey: ObjectIdentifier(c)) else { return }
        slot.motors?.stop()
        if slot.active, let input {
            releaseAll(slot, input: input)
            input.gamepadUnplug(id: slot.id)
        } else if slot.active, console {
            consoleReleaseAll(slot)
            ConsolePads.unplug(slot.id)
        }
        // Manette en souris coupée en plein glisser : le clic ne reste pas enfoncé.
        if config.padMouse, !combo.pressed(slot.id).isEmpty, let input { releaseMouse(input) }
        combo.forget(slot.id)
        PadSticks.unplug(slot.id)
        freed(slot)
        publishPads()
    }

    /// Une place se libère : la première manette en attente la prend.
    private func freed(_ slot: Slot) {
        guard slot.active, let next = orderedSlots.first(where: { !$0.active }) else { return }
        seat(next, slot.player)
        resync(next)
        applyHomeGesture()
        post(String(localized: "\(name(next)) rejoint l'ordinateur en J\(next.player)", bundle: .kyberKit))
    }

    private func publishPads() {
        onQueue()
        let list = orderedSlots.map { s in
            Pad(id: s.id, name: name(s), kind: s.controller.map(Self.kind) ?? .xbox, player: s.player,
                battery: s.controller?.battery.map { $0.batteryLevel }, charging: s.controller?.battery?.batteryState == .charging,
                rumbles: s.motors != nil, buttons: s.controller?.extendedGamepad.map(Self.names) ?? [])
        }
        DispatchQueue.main.async { if self.pads != list { self.pads = list } }
    }

    private func setRemotePresent(_ on: Bool) {
        guard on != remotePresent else { return }
        remotePresent = on
        DispatchQueue.main.async { self.remoteConnected = on }
    }

    // MARK: - Manettes

    /// Touches d'une manette et leur nom chez kynput ; le pavé tactile des
    /// manettes Sony compte comme Select.
    private static func buttons(_ pad: GCExtendedGamepad) -> [(GCControllerButtonInput?, PadButton)] {
        var buttons: [(GCControllerButtonInput?, PadButton)] = [
            (pad.buttonA, .a), (pad.buttonB, .b), (pad.buttonX, .x), (pad.buttonY, .y),
            (pad.leftShoulder, .leftShoulder), (pad.rightShoulder, .rightShoulder),
            (pad.buttonMenu, .start), (pad.buttonOptions, .back), (pad.buttonHome, .guide),
            (pad.leftThumbstickButton, .leftStick), (pad.rightThumbstickButton, .rightStick),
            (pad.dpad.up, .dpadUp), (pad.dpad.down, .dpadDown), (pad.dpad.left, .dpadLeft), (pad.dpad.right, .dpadRight),
        ]
        if let sony = pad as? TouchpadGamepad { buttons.append((sony.padClick, .back)) }
        return buttons
    }

    private static func names(_ pad: GCExtendedGamepad) -> Set<String> {
        let touchpad = pad as? TouchpadGamepad
        var all: Set<String> = ["l2", "r2"]
        for (element, button) in buttons(pad) {
            guard let element else { continue }
            if element === touchpad?.padClick { all.insert("touchpad") } else { all.insert(button.name) }
        }
        return all
    }

    private func setUpPad(_ slot: Slot) {
        guard let pad = slot.controller?.extendedGamepad else { return }
        let touchpad = pad as? TouchpadGamepad
        for (element, button) in Self.buttons(pad) {
            // Gestes du système (capture d'écran sur Options ou Partager) :
            // coupés, la touche part au jeu sans délai. Le bouton Home suit
            // le réglage « Bouton Guide » (`applyHomeGesture`).
            if button != .guide { element?.preferredSystemGestureState = .disabled }
            // Pavé tactile d'une manette Sony : Select pour un ordinateur, le
            // clic du pavé pour une console.
            if let element, element === touchpad?.padClick {
                element.pressedChangedHandler = { [weak self, weak slot] _, _, pressed in
                    guard let self, let slot else { return }
                    if self.config.monitoring {
                        if pressed { slot.live.pressed.insert("touchpad") } else { slot.live.pressed.remove("touchpad") }
                        self.liveDirty = true
                    }
                    if self.console {
                        guard slot.active else { return }
                        ConsolePads.touchClick(slot.id, pressed: pressed)
                    } else if pressed ? self.touchpadGoes(slot) : slot.touchClick {
                        // Les jeux voient un pavé tactile : son clic, pas Select.
                        slot.touchClick = pressed
                        self.input?.gamepadTouchClick(id: slot.id, pressed: pressed)
                    } else {
                        self.button(slot, button, pressed: pressed)
                    }
                }
                continue
            }
            element?.pressedChangedHandler = { [weak self, weak slot] _, _, pressed in
                guard let self, let slot else { return }
                self.button(slot, button, pressed: pressed)
            }
        }
        // Doigts sur le pavé et mouvements : une console, ou un ordinateur
        // dont les jeux voient une manette PlayStation.
        for (index, finger) in (touchpad?.padFingers ?? []).enumerated() {
            finger.valueChangedHandler = { [weak self, weak slot] _, x, y in
                self?.finger(slot, UInt32(index), x, y)
            }
        }
        slot.controller?.motion?.valueChangedHandler = { [weak self, weak slot] m in
            guard let self, let slot, slot.active, !self.captured else { return }
            if self.console {
                ConsolePads.motion(slot.id, m)
            } else if let input = self.input, !self.config.padMouse, !self.inBackground {
                let us = UInt64(ProcessInfo.processInfo.systemUptime * 1_000_000)
                let (gyro, accel) = ConsolePads.measures(m)
                input.gamepadSensor(id: slot.id, gyro: false, accel, us: us)
                if let gyro { input.gamepadSensor(id: slot.id, gyro: true, gyro, us: us) }
            }
        }
        pad.leftThumbstick.valueChangedHandler = { [weak self, weak slot] _, x, y in
            guard let self, let slot else { return }
            slot.live.leftStick = CGPoint(x: CGFloat(x), y: CGFloat(y))
            self.wakeMouse()
            self.axis(slot, .leftX, Self.stick(x))
            self.axis(slot, .leftY, Self.stick(-y))
        }
        pad.rightThumbstick.valueChangedHandler = { [weak self, weak slot] _, x, y in
            guard let self, let slot else { return }
            slot.live.rightStick = CGPoint(x: CGFloat(x), y: CGFloat(y))
            self.wakeMouse()
            self.axis(slot, .rightX, Self.stick(x))
            self.axis(slot, .rightY, Self.stick(-y))
        }
        pad.leftTrigger.valueChangedHandler = { [weak self, weak slot] _, value, _ in
            guard let self, let slot else { return }
            slot.live.leftTrigger = value
            self.axis(slot, .leftTrigger, Self.trigger(value))
        }
        pad.rightTrigger.valueChangedHandler = { [weak self, weak slot] _, value, _ in
            guard let self, let slot else { return }
            slot.live.rightTrigger = value
            self.axis(slot, .rightTrigger, Self.trigger(value))
        }
    }

    /// Le pavé tactile de cette manette va aux jeux de l'ordinateur.
    private func touchpadGoes(_ slot: Slot) -> Bool {
        guard let input, slot.active, !captured, !config.padMouse, !inBackground else { return false }
        return input.gamepadWorks(id: slot.id, KN_PAD_FEATURE_TOUCHPAD)
    }

    private func finger(_ slot: Slot?, _ index: UInt32, _ x: Float, _ y: Float) {
        guard let slot, slot.active else { return }
        if console {
            ConsolePads.touch(slot.id, finger: index, x: x, y: y)
        } else if let input {
            // Un doigt levé part toujours ; posé, seulement si la manette est au jeu.
            let at = ConsolePads.touchPoint(x, y)
            if at == nil || (!captured && !config.padMouse && !inBackground) { input.gamepadTouch(id: slot.id, finger: index, at) }
        }
    }

    private func button(_ slot: Slot, _ button: PadButton, pressed: Bool) {
        onQueue()
        // La combinaison ne s'arme qu'en session, si le réglage le permet ; la
        // touche part au jeu comme les autres (formée après 250 ms, voir PadCombo).
        // Appel au cœur seulement quand l'état change, pas à chaque appui.
        let armed = config.menuFromCombo && input != nil
        if combo.enabled != armed { combo.enabled = armed }
        combo.button(slot.id, button, pressed: pressed)
        // L'état en direct ne sert qu'à l'écran de test (`String(describing:)` à chaque appui sinon).
        if config.monitoring {
            if pressed { slot.live.pressed.insert(button.name) } else { slot.live.pressed.remove(button.name) }
            liveDirty = true
        }
        noteKind(slot.controller.map(Self.kind) ?? .xbox)
        if config.display {
            if pressed { DispatchQueue.main.async { self.onDisplayPress?() } }
            return
        }
        if console {
            consoleButton(slot, button, pressed: pressed)
            return
        }
        guard let input else { return }
        guard !captured else {
            if pressed {
                let name = button.name
                DispatchQueue.main.async { self.onCapturedPress?(name) }
            }
            return
        }
        if config.padMouse {
            mouseButton(slot, button, pressed: pressed, input: input)
            return
        }
        guard slot.active else { return }
        // Manette à l'écran : son Guide est un bouton à lui, rien à partager
        // avec le système.
        if slot.isScreen {
            input.gamepadButton(id: slot.id, button, pressed: pressed)
            return
        }
        if button == .guide {
            // Système, ou appui long : le Guide ne vient pas du bouton Home.
            guard config.guideMode == .game else { return }
            if pressed, !guideLogged {
                guideLogged = true
                KyberLog.app.notice("bouton Home reçu par l'app : envoyé au jeu comme Guide")
            }
        }
        if config.guideMode == .longPress, button == .start || button == .back {
            longPress(slot, button, pressed: pressed)
            return
        }
        input.gamepadButton(id: slot.id, button, pressed: pressed)
    }

    /// Partie sur console : la touche va au lecteur du cœur, même barre
    /// ouverte (le cœur y suit la combinaison et la navigation, et envoie une
    /// manette au repos à la console). Home : le bouton PS, avec le réglage
    /// « Bouton Guide » sur Jeu.
    private func consoleButton(_ slot: Slot, _ button: PadButton, pressed: Bool) {
        guard slot.active else { return }
        if slot.isScreen {
            ConsolePads.button(slot.id, button, pressed: pressed)
            return
        }
        // « Appui long » n'a pas cours ici : Options et Create doivent arriver
        // tout de suite au cœur, qui forme avec eux la combinaison de la barre.
        if button == .guide, config.guideMode != .game { return }
        ConsolePads.button(slot.id, button, pressed: pressed)
    }

    private var guideLogged = false
    private static let guideHold: DispatchTimeInterval = .milliseconds(600)

    /// Réglage « Bouton Guide » sur Appui long : Menu (Start) ou Options
    /// (Select) tenus 600 ms partent au jeu comme Guide, tant qu'on les
    /// tient ; un appui plus court part au relâchement, et son relâchement
    /// 50 ms plus tard (un jeu XInput lit l'état une fois par image : un appui
    /// et un relâchement collés passeraient inaperçus). Le prix : Start et
    /// Select arrivent au jeu au relâchement.
    private func longPress(_ slot: Slot, _ button: PadButton, pressed: Bool) {
        if pressed {
            if let pending = slot.tapRelease.removeValue(forKey: button) {
                pending.cancel()
                sendButton(slot.id, button, false)
            }
            slot.deferred[button]?.cancel()
            armGuide(slot, button, after: Self.guideHold)
        } else if let item = slot.deferred.removeValue(forKey: button) {
            item.cancel()
            sendButton(slot.id, button, true)
            let release = DispatchWorkItem { [weak self, weak slot] in
                guard let self, let slot, slot.tapRelease.removeValue(forKey: button) != nil, self.input != nil || self.console else { return }
                self.sendButton(slot.id, button, false)
            }
            slot.tapRelease[button] = release
            queue.asyncAfter(deadline: .now() + .milliseconds(50), execute: release)
        } else if slot.guideHeld.remove(button) != nil, slot.guideHeld.isEmpty {
            sendButton(slot.id, .guide, false)
        }
    }

    private func armGuide(_ slot: Slot, _ button: PadButton, after delay: DispatchTimeInterval) {
        let item = DispatchWorkItem { [weak self, weak slot] in
            guard let self, let slot, slot.deferred[button] != nil, self.input != nil || self.console, !self.captured else { return }
            // L1 ou R1 tenus : la combinaison du menu est peut-être en train
            // de se former ; pas de Guide au jeu juste avant le menu.
            if !self.combo.pressed(slot.id).isDisjoint(with: [.leftShoulder, .rightShoulder]) {
                self.armGuide(slot, button, after: .milliseconds(100))
                return
            }
            slot.deferred[button] = nil
            if slot.guideHeld.isEmpty { self.sendButton(slot.id, .guide, true) }
            slot.guideHeld.insert(button)
        }
        slot.deferred[button] = item
        queue.asyncAfter(deadline: .now() + delay, execute: item)
    }

    /// Oublie les appuis longs en cours (combinaison formée, menu, réglage
    /// changé) et relâche le Guide qu'ils tenaient.
    private func dropLongPress(_ slot: Slot) {
        slot.deferred.values.forEach { $0.cancel() }
        slot.deferred.removeAll()
        for (button, release) in slot.tapRelease {
            release.cancel()
            if slot.active { sendButton(slot.id, button, false) }
        }
        slot.tapRelease.removeAll()
        if !slot.guideHeld.isEmpty, slot.active { sendButton(slot.id, .guide, false) }
        slot.guideHeld.removeAll()
    }

    private func setGuideMode(_ mode: GuideMode) {
        onQueue()
        guard mode != config.guideMode else { return }
        config.guideMode = mode
        for slot in slots.values { dropLongPress(slot) }
        applyHomeGesture()
    }

    /// Bouton Home au jeu : demandé à tvOS pendant la session (menu fermé) et
    /// sur l'écran de test, avec le réglage Jeu. `.disabled` et non
    /// `.alwaysReceive` : ce dernier (déprécié avec tvOS 27) laisse aussi
    /// tvOS agir, qui renverrait à l'accueil. tvOS peut refuser : l'écran de
    /// test le montre (Home allumé, ou retour à l'accueil).
    private func applyHomeGesture() {
        let toGame = config.guideMode == .game && (((input != nil || console) && !captured) || config.monitoring)
        let state: GCControllerElement.SystemGestureState = toGame ? .disabled : .enabled
        for slot in slots.values {
            // Manette en attente : rien ne part au jeu, Home reste à tvOS.
            let wanted = slot.active ? state : .enabled
            guard let home = slot.controller?.extendedGamepad?.buttonHome, home.preferredSystemGestureState != wanted else { continue }
            home.preferredSystemGestureState = wanted
        }
    }

    /// Combinaison formée (quatre touches tenues 250 ms, voir PadCombo) : la
    /// suite est au contrôleur de session : prendre la manette (les touches
    /// tenues sont alors relâchées pour l'ordinateur), ou la rendre.
    private func comboFormed(_ id: UInt32) {
        onQueue()
        guard config.menuFromCombo, input != nil, let slot = slots.values.first(where: { $0.id == id }), !slot.isScreen else { return }
        KyberLog.app.notice("combinaison L1 + R1 + Start + Select")
        // Appui long sur Start ou Select en cours : il n'aboutit pas.
        dropLongPress(slot)
        requestMenu()
    }

    /// Les glyphes de l'interface suivent la dernière manette utilisée.
    private func noteKind(_ kind: Kind) {
        guard kind != publishedKind else { return }
        publishedKind = kind
        DispatchQueue.main.async { self.lastKind = kind }
    }

    /// Axe d'une manette qui joue : InputPipeline le filtre (au 1/512 de la
    /// course), regroupe par tranche de 4 ms et réessaie les retours au repos.
    private func axis(_ slot: Slot, _ axis: PadAxis, _ value: Int16) {
        onQueue()
        liveDirty = true
        if console {
            // Barre ouverte : le cœur envoie de lui-même une manette au repos.
            guard slot.active else { return }
            ConsolePads.axis(slot.id, axis, value)
            return
        }
        guard let input, !captured, !config.padMouse, slot.active else { return }
        input.gamepadAxis(id: slot.id, axis, value: value)
    }

    // MARK: - Manette à l'écran (iPhone, iPad)

    /// Clé de la manette à l'écran parmi les places (elle n'a pas de GCController).
    private static let screenToken = NSObject()
    private static var screenKey: ObjectIdentifier { ObjectIdentifier(screenToken) }
    /// Son nom dans les capsules (« Manette à l'écran »), donné par l'app.
    private var screenName = ""

    /// Affiche (true) ou retire la manette à l'écran : affichée, elle prend
    /// la première place libre (J1…J4, ou en attente) et s'annonce à
    /// l'ordinateur ; retirée, tout ce qu'elle tient est relâché, elle est
    /// débranchée et sa place revient à une manette en attente. Fil
    /// principal ; la fin de session la retire d'elle-même (`detach`).
    public func setScreenPad(_ shown: Bool, name: String) {
        queue.async {
            self.screenName = name
            if shown { self.addScreenPad() } else { self.removeScreenPad() }
        }
    }

    /// Touche de la manette à l'écran (fil principal).
    public func screenPadButton(_ button: PadButton, pressed: Bool) {
        queue.async {
            guard let slot = self.slots[Self.screenKey] else { return }
            self.button(slot, button, pressed: pressed)
        }
    }

    /// Stick de la manette à l'écran, de -1 à 1, vers le haut positif
    /// (comme GameController ; fil principal).
    public func screenPadStick(right: Bool, x: Float, y: Float) {
        queue.async {
            guard let slot = self.slots[Self.screenKey] else { return }
            if right {
                slot.live.rightStick = CGPoint(x: CGFloat(x), y: CGFloat(y))
                self.wakeMouse()
                self.axis(slot, .rightX, Self.stick(x))
                self.axis(slot, .rightY, Self.stick(-y))
            } else {
                slot.live.leftStick = CGPoint(x: CGFloat(x), y: CGFloat(y))
                self.wakeMouse()
                self.axis(slot, .leftX, Self.stick(x))
                self.axis(slot, .leftY, Self.stick(-y))
            }
        }
    }

    /// Gâchette de la manette à l'écran, de 0 à 1 (fil principal).
    public func screenPadTrigger(right: Bool, value: Float) {
        queue.async {
            guard let slot = self.slots[Self.screenKey] else { return }
            if right {
                slot.live.rightTrigger = value
                self.axis(slot, .rightTrigger, Self.trigger(value))
            } else {
                slot.live.leftTrigger = value
                self.axis(slot, .leftTrigger, Self.trigger(value))
            }
        }
    }

    private func addScreenPad() {
        onQueue()
        guard slots[Self.screenKey] == nil else { return }
        let used = Set(slots.values.filter(\.active).map(\.player))
        let player = (1...Self.maxPlayers).first { !used.contains($0) } ?? 0
        let slot = Slot(controller: nil, id: nextID, player: 0)
        nextID += 1
        slots[Self.screenKey] = slot
        #if os(iOS)
        // Les vibrations du jeu passent par le moteur de l'appareil (iPhone).
        makeMotors(for: slot, key: Self.screenKey) { Motors.device() }
        #endif
        if player > 0 {
            seat(slot, player)
        } else {
            KyberLog.app.notice("manette à l'écran en attente (déjà quatre joueurs)")
            post(String(localized: "\(screenName) en attente : l'ordinateur ne voit que quatre manettes", bundle: .kyberKit))
        }
        publishPads()
    }

    private func removeScreenPad() {
        onQueue()
        guard let slot = slots.removeValue(forKey: Self.screenKey) else { return }
        slot.motors?.stop()
        slot.motors?.setSession(false)
        if slot.active, let input {
            releaseAll(slot, input: input)
            input.gamepadUnplug(id: slot.id)
        } else if slot.active, console {
            // Partie sur console : débranchée du lecteur du cœur (sinon le
            // clavier et la souris resteraient exclus).
            consoleReleaseAll(slot)
            ConsolePads.unplug(slot.id)
        }
        combo.forget(slot.id)
        KyberLog.app.notice("manette à l'écran débranchée")
        freed(slot)
        publishPads()
    }

    /// Après le menu ou le retour au premier plan : ses sticks et gâchettes
    /// tels que l'app les tient (le doigt n'a peut-être pas bougé depuis).
    private func resyncScreen(_ slot: Slot) {
        let l = slot.live.leftStick, r = slot.live.rightStick
        axis(slot, .leftX, Self.stick(Float(l.x)))
        axis(slot, .leftY, Self.stick(-Float(l.y)))
        axis(slot, .rightX, Self.stick(Float(r.x)))
        axis(slot, .rightY, Self.stick(-Float(r.y)))
        axis(slot, .leftTrigger, Self.trigger(slot.live.leftTrigger))
        axis(slot, .rightTrigger, Self.trigger(slot.live.rightTrigger))
    }

    // MARK: - Manette en souris

    // Clics et touches tenus par la manette en souris et la télécommande :
    // tenus par la chaîne d'entrées du cœur (« tout relâcher » : menu,
    // arrière-plan, fin de session).
    /// Alt (⌘ face à un Mac) tenu par L1 / R1 : la touche réellement enfoncée,
    /// relâchée telle quelle même si l'ordinateur change entre-temps.
    private var altHeld: UInt16?
    private var altRelease: DispatchWorkItem?
    private var mouseTimer: DispatchSourceTimer?
    private var moveRest = (x: 0.0, y: 0.0)
    private var wheelRest = (x: 0.0, y: 0.0)

    // Usages HID (page 7) des touches envoyées.
    private static let keyUp: UInt16 = 0x52, keyDown: UInt16 = 0x51, keyLeft: UInt16 = 0x50, keyRight: UInt16 = 0x4F
    private static let keyTab: UInt16 = 0x2B, keyEscape: UInt16 = 0x29, keySpace: UInt16 = 0x2C
    private static let keyLeftShift: UInt16 = 0xE1, keyLeftAlt: UInt16 = 0xE2, keyLeftGUI: UInt16 = 0xE3

    private func setPadMouse(_ on: Bool) {
        onQueue()
        guard on != config.padMouse else { return }
        config.padMouse = on
        if let input {
            if on {
                // Le jeu lâche la manette : rien ne reste enfoncé chez lui.
                for slot in slots.values { releaseAll(slot, input: input) }
            } else {
                releaseMouse(input)
            }
        }
        updateMouseTimer()
    }

    private func key(_ usage: UInt16, _ pressed: Bool, input: InputPipeline) {
        guard let scancode = Keymap.scancode(usage: usage) else { return }
        input.key(scancode: scancode, pressed: pressed)
    }

    private func tap(_ usage: UInt16, input: InputPipeline) {
        key(usage, true, input: input)
        key(usage, false, input: input)
    }

    /// Clic de la manette en souris ou de la télécommande (suivi, pour être
    /// relâché au menu, en arrière-plan ou en fin de session). Les
    /// déplacements partent de cette même file (PointerLayer) : un clic reste
    /// derrière le déplacement qui le précède.
    private func click(_ b: InputPipeline.MouseButton, _ pressed: Bool, input: InputPipeline) {
        input.mouseButton(b, pressed: pressed)
    }

    private func mouseButton(_ slot: Slot, _ button: PadButton, pressed: Bool, input: InputPipeline) {
        func click(_ b: InputPipeline.MouseButton) { self.click(b, pressed, input: input) }
        // Touches de la combinaison du menu : elles agissent au relâchement,
        // sauf si la combinaison a été formée entre-temps.
        let released = !pressed && !combo.formed(slot.id)
        switch button {
        case .a: click(.left)
        case .x: click(.right)
        case .b: click(.middle)
        case .dpadUp: key(Self.keyUp, pressed, input: input)
        case .dpadDown: key(Self.keyDown, pressed, input: input)
        case .dpadLeft: key(Self.keyLeft, pressed, input: input)
        case .dpadRight: key(Self.keyRight, pressed, input: input)
        case .start:
            guard released else { break }
            if config.macKeys {
                // ⌘ Espace : Spotlight (⊞ seule ne fait rien sur un Mac).
                key(Self.keyLeftGUI, true, input: input)
                tap(Self.keySpace, input: input)
                key(Self.keyLeftGUI, false, input: input)
            } else {
                tap(Self.keyLeftGUI, input: input)
            }
        case .back: if released { tap(Self.keyEscape, input: input) }
        case .rightShoulder: if released { altTab(forward: true, input: input) }
        case .leftShoulder: if released { altTab(forward: false, input: input) }
        default: break
        }
    }

    /// Alt (⌘ face à un Mac) reste tenu tant qu'on enchaîne (sélecteur de
    /// fenêtres ou d'apps ouvert), puis il est relâché : le choix passe devant.
    private func altTab(forward: Bool, input: InputPipeline) {
        let modifier = config.macKeys ? Self.keyLeftGUI : Self.keyLeftAlt
        if let held = altHeld, held != modifier {
            key(held, false, input: input)
            altHeld = nil
        }
        if altHeld == nil {
            key(modifier, true, input: input)
            altHeld = modifier
        }
        if !forward { key(Self.keyLeftShift, true, input: input) }
        tap(Self.keyTab, input: input)
        if !forward { key(Self.keyLeftShift, false, input: input) }
        altRelease?.cancel()
        let release = DispatchWorkItem { [weak self] in
            guard let self, let held = self.altHeld, let input = self.input else { return }
            self.key(held, false, input: input)
            self.altHeld = nil
        }
        altRelease = release
        queue.asyncAfter(deadline: .now() + 0.9, execute: release)
    }

    /// Position absolue par la couche de pointeur ; à défaut, déplacement
    /// relatif (sous-pixels gardés d'un appel à l'autre).
    private func move(dx: Double, dy: Double, input: InputPipeline) {
        if let pointer {
            pointer.move(dx: dx, dy: dy)
            return
        }
        moveRest.x += dx
        moveRest.y += dy
        let ix = Int16(clamping: Int(moveRest.x.rounded(.towardZero)))
        let iy = Int16(clamping: Int(moveRest.y.rounded(.towardZero)))
        moveRest.x -= Double(ix)
        moveRest.y -= Double(iy)
        if ix != 0 || iy != 0 { input.mouseMove(dx: ix, dy: iy) }
    }

    /// Relâche clics et touches de la manette en souris (boutons d'abord, puis
    /// touches, Alt compris).
    private func releaseMouse(_ input: InputPipeline) {
        altRelease?.cancel()
        altHeld = nil
        input.releaseAll()
    }

    /// Armée seulement quand un stick sort de sa zone morte (`wakeMouse`), et
    /// arrêtée quand ils reviennent au repos : avant, 120 réveils par seconde
    /// toute la session en profil Bureau, sticks au repos ou menu ouvert.
    private func updateMouseTimer() {
        guard config.padMouse, input != nil, sticksMoving else {
            stopMouseTimer()
            return
        }
        guard mouseTimer == nil else { return }
        let timer = DispatchSource.makeTimerSource(queue: queue)
        timer.schedule(deadline: .now(), repeating: 1.0 / 120, leeway: .milliseconds(1))
        timer.setEventHandler { [weak self] in self?.mouseTick() }
        timer.resume()
        mouseTimer = timer
    }

    /// Un stick a bougé : la minuterie de la manette en souris repart si besoin.
    private func wakeMouse() {
        guard config.padMouse, mouseTimer == nil, input != nil, sticksMoving else { return }
        updateMouseTimer()
    }

    /// Un stick hors de sa zone morte (mêmes seuils que `mouseTick`).
    private var sticksMoving: Bool {
        slots.values.contains { slot in
            let (l, near) = mouseStick(slot, .left), (r, notch) = mouseStick(slot, .right)
            return hypot(l.x, l.y) > near || abs(r.x) > notch || abs(r.y) > notch
        }
    }

    /// Un stick pour la souris à la manette, et le seuil où il compte : la zone
    /// de la manette s'il en a une, sinon celle de la souris, jamais les deux.
    private func mouseStick(_ slot: Slot, _ side: PadSticks.Side) -> (CGPoint, Double) {
        let at = side == .left ? slot.live.leftStick : slot.live.rightStick
        guard PadSticks.zone(slot.id, side) == 0 else { return (PadSticks.corrected(slot.id, side, at), 0) }
        return (at, side == .left ? 0.12 : 0.15)
    }

    private func stopMouseTimer() {
        mouseTimer?.cancel()
        mouseTimer = nil
        moveRest = (0, 0)
        wheelRest = (0, 0)
    }

    /// 120 fois par seconde : le stick gauche déplace le pointeur (lent près
    /// du centre, rapide à fond), le droit fait tourner la molette.
    private func mouseTick() {
        // App en arrière-plan : le stick tenu ne pousse plus le pointeur.
        guard config.padMouse, !captured, !inBackground, let input else { return }
        let dt = 1.0 / 120
        var dx = 0.0, dy = 0.0, wx = 0.0, wy = 0.0
        for slot in slots.values {
            let (left, near) = mouseStick(slot, .left)
            let m = Double(hypot(left.x, left.y))
            if m > near {
                let n = min(1, (m - near) / (1 - near))
                let precision = 1 - 0.7 * Double(slot.live.leftTrigger)
                let boost = 1 + 1.5 * Double(slot.live.rightTrigger)
                let speed = Self.fullSpeed(hostSize) * Self.curve(n) * config.padMouseSpeed * precision * boost
                dx += Double(left.x) / m * speed * dt
                dy -= Double(left.y) / m * speed * dt
            }
            let (right, notch) = mouseStick(slot, .right)
            // Jusqu'à 14 crans de molette par seconde ; stick vers le haut =
            // défilement vers le haut (kynput : dy positif = vers le bas).
            if abs(right.y) > notch { wy -= Double(right.y) * 14 * dt }
            if abs(right.x) > notch { wx += Double(right.x) * 14 * dt }
        }
        if dx != 0 || dy != 0 { move(dx: dx, dy: dy, input: input) }
        wheelRest.x += wx
        wheelRest.y += wy
        if abs(wheelRest.y) >= 0.25 || abs(wheelRest.x) >= 0.25 {
            input.wheel(dx: Float(wheelRest.x), dy: Float(wheelRest.y))
            wheelRest = (0, 0)
        }
        // Sticks revenus au repos : plus de réveil jusqu'au prochain mouvement.
        if !sticksMoving { stopMouseTimer() }
    }

    /// Courbe d'accélération du pointeur (manette et Siri Remote) : lent près
    /// de zéro, pour viser, rapide à fond.
    private static func curve(_ n: Double) -> Double { pow(min(1, max(0, n)), 2.2) }

    /// Pointeur à fond (pixels par seconde) : l'écran de l'ordinateur traversé
    /// en 1,5 s, quelle que soit sa définition (2 560 px/s en 4K).
    private static func fullSpeed(_ host: CGSize) -> Double { Double(host.width) / 1.5 }

    private func releaseAll(_ slot: Slot, input: InputPipeline) {
        guard slot.active else { return }
        dropLongPress(slot)
        for b in combo.pressed(slot.id) { input.gamepadButton(id: slot.id, b, pressed: false) }
        input.gamepadAxesRest(id: slot.id)
        input.gamepadExtrasRest()
        slot.touchClick = false
    }

    /// Axe de -1…1 vers l'entier signé de SDL (vers le bas : positif).
    private static func stick(_ v: Float) -> Int16 {
        Int16(clamping: Int((max(-1, min(1, v)) * 32767).rounded()))
    }

    private static func trigger(_ v: Float) -> Int16 {
        Int16(clamping: Int((max(0, min(1, v)) * 32767).rounded()))
    }

    // MARK: - Siri Remote

    private func setUpRemote(_ c: GCController) {
        setRemotePresent(true)
        guard let micro = c.microGamepad else { return }
        micro.reportsAbsoluteDpadValues = true
        micro.allowsRotation = false
        micro.buttonMenu.pressedChangedHandler = { [weak self] _, _, pressed in
            if let self, pressed, self.config.display { return DispatchQueue.main.async { self.onDisplayPress?() } }
            guard let self, pressed, self.config.menuFromRemote, self.input != nil || self.console, !self.captured else { return }
            self.requestMenu()
        }
        // Doigt sur le pavé : bouton « surface tactile » de la Siri Remote
        // (2ᵉ génération et suivantes), dont l'état `touched` dit si le doigt
        // est posé, centre du pavé compris. Sans lui (1ʳᵉ génération), (0, 0)
        // reste le seul signe d'un doigt levé.
        let surface = c.physicalInputProfile.buttons[GCInputDirectionalTouchSurfaceButton]
        surface?.touchedChangedHandler = { [weak self] _, _, _, touched in
            if !touched { self?.lastTouch = nil }
        }
        micro.dpad.valueChangedHandler = { [weak self, weak surface] _, x, y in
            guard let self, self.config.remoteMouse, !self.captured, let input = self.input else { return }
            self.remoteMoved(x: x, y: y, touched: surface?.isTouched, input: input)
        }
        micro.buttonA.pressedChangedHandler = { [weak self] _, _, pressed in
            if let self, pressed, self.config.display { return DispatchQueue.main.async { self.onDisplayPress?() } }
            guard let self, self.config.remoteMouse, !self.captured, let input = self.input else { return }
            self.click(.left, pressed, input: input)
        }
        micro.buttonX.pressedChangedHandler = { [weak self] _, _, pressed in
            if let self, pressed, self.config.display { return DispatchQueue.main.async { self.onDisplayPress?() } }
            guard let self, self.config.remoteMouse, !self.captured, let input = self.input else { return }
            self.click(.right, pressed, input: input)
        }
    }

    /// Pavé de la Siri Remote en souris (positions absolues de -1 à 1) : le
    /// déplacement du doigt devient un déplacement du pointeur, avec la courbe
    /// de la manette en souris appliquée à la vitesse du doigt, et rapporté à
    /// la largeur de l'écran de l'ordinateur (un gain fixe serait lent en 4K).
    private func remoteMoved(x: Float, y: Float, touched: Bool?, input: InputPipeline) {
        let now = ProcessInfo.processInfo.systemUptime
        let lifted = touched.map { !$0 } ?? (x == 0 && y == 0)
        guard !lifted else {
            lastTouch = nil
            return
        }
        let point = CGPoint(x: CGFloat(x), y: CGFloat(y))
        defer {
            lastTouch = point
            lastTouchTime = now
        }
        guard let last = lastTouch else { return }
        let dx = Double(point.x - last.x), dy = Double(last.y - point.y)
        let distance = hypot(dx, dy)
        // Saut (doigt reposé ailleurs, échantillon parasite au lever) : on
        // repart de là sans bouger.
        guard distance > 0, distance < 0.6 else { return }
        let dt = min(0.05, max(0.004, now - lastTouchTime))
        // Vitesse du doigt en pavés (2 unités) par seconde ; pleine vitesse
        // vers 2,5 pavés par seconde (balayage rapide).
        let n = distance / 2 / dt / 2.5
        // Pixels par unité de pavé : doigt lent, un pavé = 40 % de l'écran
        // (pour viser) ; vite, la courbe en ajoute jusqu'à 2,4 écrans de plus.
        let gain = Double(hostSize.width) * (0.2 + 1.2 * Self.curve(n))
        move(dx: dx * gain, dy: dy * gain, input: input)
    }

    // MARK: - Vibrations

    /// Manettes dont le premier paquet `Rumble` de la session, puis le premier
    /// qui vibre vraiment (un jeu commence souvent par (0, 0)), sont au journal.
    private var rumbleLogged = Set<UInt32>()
    private var rumbleLoggedActive = Set<UInt32>()

    private func rumble(_ r: GamepadRumble) {
        onQueue()
        guard !inBackground else { return }
        let slot = slots.values.first(where: { $0.id == r.id })
        // Une fois par session et par manette : le paquet arrive-t-il, et
        // trouve-t-il sa manette (« rien n'arrive » ou « le moteur ne joue pas »).
        let active = r.largeMotor > 0 || r.smallMotor > 0
        if rumbleLogged.insert(r.id).inserted || (active && rumbleLoggedActive.insert(r.id).inserted) {
            if active { rumbleLoggedActive.insert(r.id) }
            let which = active ? "premier paquet qui vibre" : "premier paquet"
            if let slot {
                KyberLog.app.notice("vibrations : \(which, privacy: .public) pour \(self.name(slot), privacy: .public) (J\(slot.player)) : \(r.largeMotor)/\(r.smallMotor), \(r.durationMs) ms ; moteur \(slot.motors == nil ? "absent" : "prêt", privacy: .public), réglage \(self.config.rumbleEnabled ? "actif" : "coupé", privacy: .public)")
            } else {
                KyberLog.app.notice("vibrations : \(which, privacy: .public) pour la manette \(r.id), sans place ici")
            }
        }
        // Fin de session : un paquet en retard ne relance pas le moteur.
        guard input != nil, config.rumbleEnabled, let slot else { return }
        slot.motors?.play(large: r.largeMotor, small: r.smallMotor, durationMs: r.durationMs)
    }

    /// « Tester la vibration » (écran des manettes).
    public func testRumble(_ id: UInt32) {
        queue.async {
            guard let slot = self.slots.values.first(where: { $0.id == id }) else { return }
            slot.motors?.play(large: 52000, small: 30000, durationMs: 450)
        }
    }

    // MARK: - Identité

    /// Place retenue pour une manette (ordre fixe) : nom et modèle, faute
    /// d'identifiant stable dans GameController.
    private static func key(_ c: GCController) -> String { "\(c.vendorName ?? "?")|\(c.productCategory)" }

    private static func rememberedPlayer(_ c: GCController) -> Int? {
        (UserDefaults.standard.dictionary(forKey: "padPlayers") as? [String: Int])?[key(c)]
    }

    private static func remember(_ c: GCController, player: Int) {
        var map = UserDefaults.standard.dictionary(forKey: "padPlayers") as? [String: Int] ?? [:]
        map[key(c)] = player
        UserDefaults.standard.set(map, forKey: "padPlayers")
    }

    private static func kind(_ c: GCController) -> Kind {
        switch c.extendedGamepad {
        case is GCXboxGamepad: return .xbox
        case is GCDualSenseGamepad, is GCDualShockGamepad: return .playstation
        default: return .other
        }
    }

    private static func name(_ c: GCController) -> String {
        switch c.extendedGamepad {
        case is GCXboxGamepad: return "Xbox Wireless Controller"
        case is GCDualSenseGamepad: return "DualSense"
        case is GCDualShockGamepad: return "DualShock 4"
        default: return c.vendorName ?? String(localized: "Manette", bundle: .kyberKit)
        }
    }

    /// Nom d'une manette dans les capsules : celui de la manette à l'écran
    /// est donné par l'app.
    private func name(_ slot: Slot) -> String {
        slot.controller.map(Self.name) ?? screenName
    }

    /// La manette à l'écran se présente comme une manette Xbox 360 filaire
    /// (045E:028E), quel que soit le réglage « Manette vue par les jeux ».
    private static func usbIDs(_ slot: Slot) -> (vendor: UInt16, product: UInt16)? {
        guard let c = slot.controller else { return (0x045E, 0x028E) }
        return usbIDs(c)
    }

    /// Identifiants USB que SDL donnerait sur Mac : l'ordinateur choisit la
    /// manette virtuelle d'après eux (Xbox 360, ou DualShock 4 pour les manettes Sony).
    private static func usbIDs(_ c: GCController) -> (vendor: UInt16, product: UInt16)? {
        switch c.extendedGamepad {
        case is GCXboxGamepad: return (0x045E, 0x0B13)
        case is GCDualSenseGamepad: return (0x054C, 0x0CE6)
        case is GCDualShockGamepad: return (0x054C, 0x09CC)
        default: return nil
        }
    }

    /// Couleur de la barre lumineuse (Sony) : Spectre pour J1, puis des teintes bien distinctes.
    private static func lightColor(_ player: Int) -> GCColor {
        switch player {
        case 1: return GCColor(red: 0.43, green: 0.36, blue: 1)
        case 2: return GCColor(red: 1, green: 0.55, blue: 0.2)
        case 3: return GCColor(red: 0.3, green: 0.84, blue: 0.54)
        default: return GCColor(red: 1, green: 0.42, blue: 0.62)
        }
    }
}

extension PadButton {
    /// Nom stable pour l'écran de test.
    public var name: String { String(describing: self) }
}

// MARK: - Moteurs de vibration (Core Haptics)

/// Deux moteurs quand la manette les expose (poignées gauche et droite),
/// sinon un seul. Chaque moteur joue en boucle un motif continu dont
/// l'intensité suit chaque paquet `Rumble` (`hapticIntensityControl`) : un
/// lecteur recréé à chaque paquet hacherait la vibration (effet
/// « mitraillette ») et coûterait plusieurs millisecondes. Le moteur Core
/// Haptics reste démarré pendant la session ; la vibration ne s'arrête vraiment
/// que sur (0, 0), au bout de la durée demandée, ou en fin de session.
///
/// La DualSense refuse le lecteur avancé de Core Haptics : `makeAdvancedPlayer`
/// échoue (NSCocoaErrorDomain 4097, connexion perdue avec
/// `gamecontrollerd.haptics`) et laisse le moteur inutilisable, alors que le
/// lecteur simple marche, intensité dynamique comprise (essais du 03/11/2026
/// sur une DualSense en Bluetooth, macOS 27.2 ; même manette muette sur
/// iPhone et Apple TV). Chaque moteur essaie donc le lecteur avancé (en
/// boucle, celui de la manette Xbox) et, s'il est refusé, recrée son moteur
/// et passe au lecteur simple. Sur la DualSense, un motif lancé va au bout
/// quoi qu'on demande (arrêt du lecteur, du moteur, intensité à 0) : la
/// vibration y est faite de motifs de 0,3 s enchaînés, chacun à l'intensité du
/// moment, et s'arrête 0,3 s au plus après la demande.
///
/// Autres replis, pour une manette dont les moteurs ne jouent toujours pas
/// (les en-têtes de GameController ne disent rien de propre à une manette,
/// seulement que `.default` et `.all` existent toujours) : les moteurs
/// gauche et droit, sinon un seul sur `.handles`,
/// sinon un seul sur `.default` ; on descend d'un cran si un moteur ne peut
/// pas être créé ou si son premier départ échoue. Un motif de 30 s (le plus
/// long d'un événement continu) refusé est refait plus court ; une intensité
/// dynamique refusée fait recréer le motif à chaque palier de 10 %. Une
/// manette qui marche ne passe par aucun de ces replis. Tout est au journal
/// (`KyberLog.app`, « vibrations de … »).
///
/// Les appels à Core Haptics sont synchrones vers le service haptique (le
/// premier démarrage du moteur peut prendre des dizaines de millisecondes) :
/// ils ont leur propre file, pour ne jamais retarder une touche sur la file
/// des entrées. Les méthodes publiques y passent elles-mêmes.
final class Motors {
    static let queue = DispatchQueue(label: "fr.leslignesclaires.kybernow.vibrations", qos: .userInitiated)
    private var large: Motor?
    private var small: Motor?
    private let queue: DispatchQueue
    private var expiry: DispatchWorkItem?
    /// En session, le moteur Core Haptics reste démarré entre deux vibrations ;
    /// hors session (vibration d'essai), il s'arrête après.
    private var session = false
    /// Les moteurs de la manette (nil : l'appareil lui-même).
    private let haptics: GCDeviceHaptics?
    /// « DualSense », pour le journal.
    private let label: String
    private enum Layout: Int {
        case pair, handles, single
        var name: String {
            switch self {
            case .pair: return "gauche et droite"
            case .handles: return "poignées"
            case .single: return "par défaut"
            }
        }
    }
    private var layout: Layout?
    /// Dernières intensités demandées, rejouées après un repli.
    private var last: (large: Float, small: Float) = (0, 0)

    func setSession(_ on: Bool) {
        queue.async {
            self.session = on
            if !on { self.shutdown() }
        }
    }

    #if os(iOS)
    /// Le moteur de l'appareil lui-même (iPhone ; l'iPad n'en a pas) : un
    /// seul moteur, pour la manette à l'écran.
    static func device() -> Motors? {
        guard CHHapticEngine.capabilitiesForHardware().supportsHaptics else { return nil }
        return Motors(engine: try? CHHapticEngine())
    }

    private init?(engine: CHHapticEngine?) {
        queue = Self.queue
        haptics = nil
        label = "l'appareil"
        layout = .single
        large = Motor(engine, sharpness: 0.4, queue: queue, label: label) { try? CHHapticEngine() }
        if large == nil { return nil }
    }
    #endif

    init?(controller: GCController, label: String) {
        guard let haptics = controller.haptics else {
            KyberLog.app.notice("vibrations de \(label, privacy: .public) : aucune (la manette n'en annonce pas)")
            return nil
        }
        queue = Self.queue
        self.haptics = haptics
        self.label = label
        let localities = haptics.supportedLocalities.map(\.rawValue).sorted().joined(separator: ", ")
        KyberLog.app.notice("vibrations de \(label, privacy: .public) : localités \(localities, privacy: .public)")
        guard build(after: nil) else { return nil }
    }

    /// Crée les moteurs du premier agencement possible après `previous`.
    @discardableResult
    private func build(after previous: Layout?) -> Bool {
        guard let haptics else { return false }
        let localities = haptics.supportedLocalities
        var next: Layout? = previous.flatMap { Layout(rawValue: $0.rawValue + 1) } ?? (previous == nil ? .pair : nil)
        while let layout = next {
            switch layout {
            case .pair where localities.contains(.leftHandle) && localities.contains(.rightHandle):
                // Gros moteur à gauche (grave), petit à droite (aigu), comme XInput.
                let left = motor(haptics, .leftHandle, sharpness: 0.2, layout: layout, side: "gauche")
                let right = motor(haptics, .rightHandle, sharpness: 0.8, layout: layout, side: "droite")
                if let left, let right {
                    use(layout, large: left, small: right)
                    return true
                }
            case .handles where localities.contains(.handles):
                if let m = motor(haptics, .handles, sharpness: 0.4, layout: layout, side: "poignées") {
                    use(layout, large: m, small: nil)
                    return true
                }
            case .single:
                if let m = motor(haptics, .default, sharpness: 0.4, layout: layout, side: "par défaut") {
                    use(layout, large: m, small: nil)
                    return true
                }
            default:
                break
            }
            next = Layout(rawValue: layout.rawValue + 1)
        }
        KyberLog.app.error("vibrations de \(self.label, privacy: .public) : aucun moteur")
        return false
    }

    private func motor(_ haptics: GCDeviceHaptics, _ locality: GCHapticsLocality, sharpness: Float, layout: Layout, side: String) -> Motor? {
        let name = "\(label), \(side)"
        let m = Motor(haptics.createEngine(withLocality: locality), sharpness: sharpness, queue: queue, label: name) {
            haptics.createEngine(withLocality: locality)
        }
        KyberLog.app.notice("vibrations de \(name, privacy: .public) : moteur \(m == nil ? "impossible à créer" : "créé", privacy: .public)")
        m?.onFirstFailure = { [weak self] in self?.failed(layout) }
        return m
    }

    private func use(_ layout: Layout, large: Motor, small: Motor?) {
        self.layout = layout
        self.large = large
        self.small = small
        KyberLog.app.notice("vibrations de \(self.label, privacy: .public) : moteurs \(layout.name, privacy: .public)")
    }

    /// Le premier départ d'un moteur a échoué : un cran plus simple, et la
    /// vibration en cours reprend dessus.
    private func failed(_ failing: Layout) {
        queue.async {
            guard self.layout == failing, self.haptics != nil else { return }
            KyberLog.app.notice("vibrations de \(self.label, privacy: .public) : repli après « \(failing.name, privacy: .public) »")
            self.shutdown()
            self.large = nil
            self.small = nil
            self.layout = nil
            guard self.build(after: failing) else { return }
            if self.last.large > 0 || self.last.small > 0 { self.setLevels(self.last.large, self.last.small) }
        }
    }

    /// Paquet `Rumble` : intensités de 0 à 65535 ; durée en millisecondes,
    /// -1 (ou 0) : jusqu'à nouvel ordre, 5 s au plus faute de (0, 0), comme
    /// kynput avec SDL sur Mac.
    func play(large l: UInt16, small s: UInt16, durationMs: Int) {
        queue.async { self.apply(large: l, small: s, durationMs: durationMs) }
    }

    private func apply(large l: UInt16, small s: UInt16, durationMs: Int) {
        expiry?.cancel()
        expiry = nil
        setLevels(Float(l) / 65535, Float(s) / 65535)
        guard l > 0 || s > 0 else {
            if !session { shutdown() }
            return
        }
        let seconds = durationMs > 0 ? Double(durationMs) / 1000 : 5
        let item = DispatchWorkItem { [weak self] in self?.apply(large: 0, small: 0, durationMs: 0) }
        expiry = item
        queue.asyncAfter(deadline: .now() + seconds, execute: item)
    }

    private func setLevels(_ li: Float, _ si: Float) {
        last = (li, si)
        if let small {
            large?.set(li)
            small.set(si)
        } else {
            large?.set(max(li, si))
        }
    }

    /// Fin de session ou manette débranchée : vibration et moteur arrêtés.
    /// Retour de l'app au premier plan : une vibration encore demandée reprend
    /// sur un moteur arrêté par le système entre-temps.
    func resume() {
        queue.async {
            self.large?.resume()
            self.small?.resume()
        }
    }

    func stop() {
        queue.async {
            self.expiry?.cancel()
            self.expiry = nil
            self.shutdown()
        }
    }

    private func shutdown() {
        last = (0, 0)
        large?.shutdown()
        small?.shutdown()
    }

    private final class Motor {
        private var engine: CHHapticEngine
        /// Nouveau moteur, quand le premier ne vaut plus rien (lecteur avancé refusé).
        private let remake: () -> CHHapticEngine?
        private let sharpness: Float
        private let queue: DispatchQueue
        /// « DualSense, gauche », pour le journal.
        private let label: String
        private var player: CHHapticPatternPlayer?
        /// Lecteur avancé (motif en boucle) ; false : la manette le refuse
        /// (DualSense), courts motifs simples enchaînés (`setChained`).
        private var advanced = true
        /// Numéro du motif court en cours : le suivant n'est lancé que par lui.
        private var generation = 0
        /// Durée d'un motif court : la vibration s'arrête au plus tard à sa fin.
        private static let chunk: TimeInterval = 0.3
        private var running = false
        private var playing = false
        private var level: Float = 0
        /// Durée du motif joué en boucle : le maximum d'un événement continu,
        /// ou plus court si le moteur le refuse.
        private var span: TimeInterval = 30
        /// L'intensité suit le paramètre dynamique ; false : le moteur le
        /// refuse, le motif est recréé à chaque palier (`staticLevel`).
        private var dynamic = true
        private var staticLevel: Float = 0
        /// Le moteur a déjà joué : un échec plus tard n'est pas un repli.
        private var played = false
        /// Premier départ manqué (Motors descend d'un cran).
        var onFirstFailure: (() -> Void)?

        init?(_ engine: CHHapticEngine?, sharpness: Float, queue: DispatchQueue, label: String,
              remake: @escaping () -> CHHapticEngine?) {
            guard let engine else { return nil }
            self.engine = engine
            self.remake = remake
            self.sharpness = sharpness
            self.queue = queue
            self.label = label
            configure(engine)
        }

        /// Les arrêts après lesquels le moteur repart tout de suite ; les autres
        /// (app suspendue, son interrompu, veille, manette partie, fin voulue)
        /// attendent le retour de l'app ou la vibration suivante.
        static func restartsAtOnce(_ reason: CHHapticEngine.StoppedReason) -> Bool {
            switch reason {
            case .systemError: true
            case .audioSessionInterrupt, .applicationSuspended, .idleTimeout, .notifyWhenFinished,
                 .engineDestroyed, .gameControllerDisconnect: false
            @unknown default: false
            }
        }

        /// Au retour de l'app : une vibration encore demandée reprend.
        func resume() {
            guard level > 0, !running else { return }
            set(level)
        }

        private func configure(_ engine: CHHapticEngine) {
            engine.isAutoShutdownEnabled = false
            engine.playsHapticsOnly = true
            // Rappels de Core Haptics sur un fil à lui : on repasse sur la file.
            engine.stoppedHandler = { [weak self] reason in
                guard let self else { return }
                queue.async {
                    // Plus de relance des motifs courts sur un moteur arrêté.
                    self.generation += 1
                    self.running = false
                    self.player = nil
                    self.playing = false
                    KyberLog.app.notice("vibrations de \(self.label, privacy: .public) : moteur arrêté par le système (\(reason.rawValue))")
                    // Panne du serveur haptique : la vibration en cours reprend
                    // tout de suite. App suspendue, son interrompu (Siri), veille :
                    // elle reprend au retour de l'app (`Motors.resume`).
                    if Self.restartsAtOnce(reason), self.level > 0 { self.set(self.level) }
                }
            }
            // Serveur haptique relancé : les lecteurs ne valent plus rien ; la
            // vibration en cours reprend.
            engine.resetHandler = { [weak self] in
                guard let self else { return }
                queue.async {
                    self.running = false
                    self.player = nil
                    self.playing = false
                    if self.level > 0 { self.set(self.level) }
                }
            }
        }

        /// Règle l'intensité (0…1) : 0 arrête le lecteur, le moteur reste démarré.
        func set(_ value: Float) {
            let v = min(1, max(0, value))
            level = v
            guard advanced else {
                setChained(v)
                return
            }
            guard v > 0.01 else {
                if playing {
                    try? player?.stop(atTime: CHHapticTimeImmediate)
                    playing = false
                }
                return
            }
            var step = "démarrage du moteur"
            do {
                if !running {
                    try engine.start()
                    running = true
                }
                if dynamic {
                    step = "création du motif"
                    let p = try player ?? makePlayer(intensity: 1)
                    player = p
                    let intensity = [CHHapticDynamicParameter(parameterID: .hapticIntensityControl, value: v, relativeTime: 0)]
                    if !playing {
                        // Intensité donnée avant le départ si Core Haptics la
                        // garde : pas d'à-coup à pleine intensité.
                        try? p.sendParameters(intensity, atTime: CHHapticTimeImmediate)
                        step = "départ du motif"
                        try p.start(atTime: CHHapticTimeImmediate)
                        playing = true
                    }
                    do {
                        try p.sendParameters(intensity, atTime: CHHapticTimeImmediate)
                    } catch {
                        KyberLog.app.error("vibrations de \(self.label, privacy: .public) : intensité dynamique refusée (\(error.localizedDescription, privacy: .public)), motif recréé à chaque palier")
                        try? p.stop(atTime: CHHapticTimeImmediate)
                        player = nil
                        playing = false
                        dynamic = false
                    }
                }
                if !dynamic {
                    // Paliers de 10 % : le motif est refait à l'intensité voulue.
                    let q = max(0.1, (v * 10).rounded() / 10)
                    if !playing || q != staticLevel {
                        try? player?.stop(atTime: CHHapticTimeImmediate)
                        playing = false
                        step = "création du motif"
                        let p = try makePlayer(intensity: q)
                        player = p
                        step = "départ du motif"
                        try p.start(atTime: CHHapticTimeImmediate)
                        playing = true
                        staticLevel = q
                    }
                }
                if !played {
                    played = true
                    KyberLog.app.notice("vibrations de \(self.label, privacy: .public) : premier départ")
                }
            } catch {
                KyberLog.app.error("vibrations de \(self.label, privacy: .public) : \(step, privacy: .public) impossible (\(error.localizedDescription, privacy: .public))")
                // Lecteur avancé refusé (DualSense) : moteur recréé, lecteur simple.
                if advanced, !played, let fresh = remake() {
                    KyberLog.app.notice("vibrations de \(self.label, privacy: .public) : lecteur avancé refusé, lecteur simple sur un nouveau moteur")
                    player = nil
                    playing = false
                    running = false
                    engine.stop(completionHandler: nil)
                    advanced = false
                    engine = fresh
                    configure(fresh)
                    set(value)
                    return
                }
                // Un lecteur qui tourne encore ne doit pas rester à pleine
                // intensité sans personne pour l'arrêter.
                try? player?.stop(atTime: CHHapticTimeImmediate)
                player = nil
                playing = false
                running = false
                if !played, let fail = onFirstFailure {
                    onFirstFailure = nil
                    fail()
                }
            }
        }

        /// Motif continu, en boucle ; l'intensité réelle vient du paramètre
        /// dynamique (ou du motif lui-même, sans lui). Un motif de 30 s refusé
        /// est refait sur 4 s.
        private func makePlayer(intensity: Float) throws -> CHHapticPatternPlayer {
            do {
                return try pattern(intensity: intensity)
            } catch where span > 4 {
                KyberLog.app.error("vibrations de \(self.label, privacy: .public) : motif de \(Int(self.span)) s refusé (\(error.localizedDescription, privacy: .public)), essai sur 4 s")
                span = 4
                return try pattern(intensity: intensity)
            }
        }

        /// Motifs courts déjà faits, par palier de 10 % : avant, un motif neuf
        /// toutes les 0,26 s, même à intensité constante.
        private var chunkPatterns: [Int: CHHapticPattern] = [:]

        private func pattern(intensity: Float) throws -> CHHapticPatternPlayer {
            if !advanced {
                let step = max(1, min(10, Int((intensity * 10).rounded())))
                if let cached = chunkPatterns[step] { return try engine.makePlayer(with: cached) }
                let event = CHHapticEvent(eventType: .hapticContinuous, parameters: [
                    CHHapticEventParameter(parameterID: .hapticIntensity, value: Float(step) / 10),
                    CHHapticEventParameter(parameterID: .hapticSharpness, value: sharpness),
                ], relativeTime: 0, duration: Self.chunk)
                let made = try CHHapticPattern(events: [event], parameters: [])
                chunkPatterns[step] = made
                return try engine.makePlayer(with: made)
            }
            let event = CHHapticEvent(eventType: .hapticContinuous, parameters: [
                CHHapticEventParameter(parameterID: .hapticIntensity, value: intensity),
                CHHapticEventParameter(parameterID: .hapticSharpness, value: sharpness),
            ], relativeTime: 0, duration: advanced ? span : Self.chunk)
            let pattern = try CHHapticPattern(events: [event], parameters: [])
            guard advanced else { return try engine.makePlayer(with: pattern) }
            let p = try engine.makeAdvancedPlayer(with: pattern)
            p.loopEnabled = true
            p.loopEnd = span
            return p
        }

        /// Lecteur simple (DualSense) : une fois lancé, un motif va au bout,
        /// quoi qu'on demande (arrêt du lecteur, du moteur, intensité à 0).
        /// La vibration est donc faite de motifs de 0,3 s enchaînés, chacun à
        /// l'intensité du moment ; elle s'arrête quand on n'en relance plus.
        private func setChained(_ v: Float) {
            guard v > 0.01, !playing else { return }
            playChunk()
        }

        private func playChunk() {
            var step = "démarrage du moteur"
            do {
                if !running {
                    try engine.start()
                    running = true
                }
                step = "création du motif"
                let p = try pattern(intensity: level)
                step = "départ du motif"
                try p.start(atTime: CHHapticTimeImmediate)
                player = p
                playing = true
                if !played {
                    played = true
                    KyberLog.app.notice("vibrations de \(self.label, privacy: .public) : premier départ (motifs courts)")
                }
                generation += 1
                let mine = generation
                // Le suivant part un peu avant la fin, sans trou.
                queue.asyncAfter(deadline: .now() + Self.chunk - 0.04) { [weak self] in
                    guard let self, self.generation == mine else { return }
                    self.playing = false
                    self.player = nil
                    if self.level > 0.01 { self.playChunk() }
                }
            } catch {
                KyberLog.app.error("vibrations de \(self.label, privacy: .public) : \(step, privacy: .public) impossible (\(error.localizedDescription, privacy: .public))")
                player = nil
                playing = false
                running = false
                if !played, let fail = onFirstFailure {
                    onFirstFailure = nil
                    fail()
                }
            }
        }

        func shutdown() {
            // Motifs courts : plus de relance, le dernier finit en 0,3 s au plus.
            generation += 1
            if playing { try? player?.stop(atTime: CHHapticTimeImmediate) }
            player = nil
            playing = false
            level = 0
            if running {
                engine.stop(completionHandler: nil)
                running = false
            }
        }
    }
}
