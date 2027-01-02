// Une session avec un ordinateur, sur l'Apple TV, vue de l'interface : le
// passage et les étapes de la connexion, le menu (bouton Retour ou L1 + R1 +
// Start + Select) et ses mesures, les avis, la fréquence du téléviseur. Le déroulé lui-même
// (préparation par Admin : écran virtuel à la taille du téléviseur, 4K
// à 60 Hz au plus, son au format de la sortie ; connexion à Kyber, choix de
// l'écran, relances, reconnexions, repli quand l'image ne passe pas, signal
// de vie, fin vérifiée) est dans le cœur Rust, par `SessionEngine`, comme
// sur Mac (docs/coeur-apple.md).
//
// L'état et les réactions communes à l'iPhone et à l'iPad (partage, prêt,
// enregistrement, PyroWave, avis, étapes) sont dans `SessionModel`
// (SessionModel.swift, audit IOS-21).

import AVFoundation
import AVKit
import Combine
import CoreMedia
import GameController
import KyberKit
import SwiftUI
import UIKit

final class SessionController: SessionModel {
    @Published private(set) var menuOpen = false
    /// Mesures de chaque seconde, dans un objet à part : seul le menu les
    /// observe ; menu fermé, la vue de session n'est plus recalculée chaque seconde.
    let meter = SessionMeter()
    private(set) var stats: VideoStats? {
        get { meter.stats }
        set { meter.stats = newValue }
    }
    private(set) var audioStats: AudioStats?
    @Published private(set) var remoteMouse = false
    /// La manette sert de souris et de clavier (actif d'office en profil Bureau).
    @Published private(set) var padMouse = false
    /// Le panneau ouvert au-dessus de la barre ; nil : la barre seule.
    @Published var panel: SessionBarPart?
    /// L'onglet de « Partager ».
    @Published var sharingTab: SharingFacts.Tab = .share
    /// Une page par-dessus la session, menu ouvert.
    enum Sheet: Equatable { case pads, settings, typing, shortcuts }
    @Published var sheet: Sheet?
    /// « Lien copié » n'existe pas ici : l'Apple TV n'a pas de presse-papiers.
    var copied: String?
    /// « Garder à l'écran » : trois mesures en bas à droite.
    @Published var figuresPinned = false
    /// Le son de l'ordinateur, coupé sur cet appareil.
    @Published var soundMuted = false { didSet { engine?.muted = soundMuted } }
    /// Mesures des 30 dernières secondes (Statistiques).
    private(set) var statsHistory: [VideoStats] = []
    /// Ce que la session a pris au départ : changé depuis, il attend la prochaine.
    private(set) var startedAudio = AudioChoice.auto
    /// Ce que les jeux voient de chaque manette (SessionTouchDesk.swift).
    @Published var padReading: PadReading?
    /// Écrans de l'ordinateur (choix dans la barre, sans écran virtuel).
    @Published private(set) var screens: [KyberDisplay] = []
    @Published private(set) var shownDisplay: UInt32?
    @Published private(set) var virtualDisplay = true
    /// L'ordinateur à ouvrir une fois la question du départ répondue.
    var leavingFor: Host?
    /// « Vous êtes toujours là ? » (Cristal/SessionBoardTV.swift).
    @Published var idle: IdleShown?
    private var idleTold: UInt64?
    /// HDR (docs/hdr.md) : le téléviseur accepte le HDR10, et les écrans de la
    /// session en HDR au dernier démarrage de l'image (`onHDR` du cœur).
    @Published private(set) var screenHDR = HDRDisplay.isHDR()
    @Published private(set) var hdrScreens: [Bool] = []
    private var hdrObservers: [NSObjectProtocol] = []
    /// Des critères d'affichage ont été donnés au téléviseur (à retirer à la fin).
    private var displayCriteriaSet = false

    // MARK: Le bloc et ses pages (Cristal/Stage.swift)

    /// La scène de l'app : le bloc s'ouvre sur l'image, et se referme sur elle.
    private var stage: StageDirector? { AppModel.shared?.stage }
    /// L'emprunt : une réponse de l'hôte, ou sa fin, plein cadre.
    @Published private var lendPage: StagePage?
    /// La demande est partie à cette heure : le temps qui reste se compte ici.
    private let askedAt = Date()
    /// La dernière image d'un emprunt, gardée pour sa fin.
    private var farewell: CGImage?
    /// L'échec affiché, et quoi faire.
    @Published private(set) var problem: SessionProblem?
    /// Les trois étapes de la connexion (docs/plongee.md, « Les étapes ») : un
    /// objet par connexion ; le trait du bloc les suit tout seul.
    private lazy var steps: CrystalSteps = {
        let s = CrystalSteps(.computer, block: stage?.driver.block, reduced: UIAccessibility.isReduceMotionEnabled)
        s.onStep = { [weak self] m in
            guard let self, case .steps = self.stagePage else { return }
            UIAccessibility.post(notification: .announcement, argument: ConnectionSteps.spoken(m, first: self.firstStep))
        }
        return s
    }()
    /// L'accueil d'où l'on part montrait ses titres : le bloc y est plus haut.
    private(set) var stageTitles = false
    /// La Station a redémarré pendant cette connexion.
    private var restartedStation = false
    /// Ce que montre le bloc pour l'ordinateur d'un autre, qui n'est pas dans la liste.
    let sceneID = UUID()

    private let onFinish: (SessionController) -> Void
    private var routeObserver: NSObjectProtocol?
    private var interruptionObserver: NSObjectProtocol?
    /// L'app est passée en arrière-plan (débit plafonné, image figée).
    private var backgroundObservers: [NSObjectProtocol] = []
    private var inBackground = false
    /// Repli quand l'image ne passe pas : un débit plus bas que sur Mac.
    private static let fallbackBitrate: UInt32 = 150_000_000

    // MARK: - Création

    init(host: Host, store: HostStore, onFinish: @escaping (SessionController) -> Void) {
        self.onFinish = onFinish
        super.init(.computer, host: host, store: store, streamView: Self.makeView())
        remoteMouse = host.settings.profile == .bureau || host.settings.mouse == .desktop
        padMouse = host.settings.profile == .bureau
    }

    /// Une session d'invité : une Station qui a accepté un code (`Share.joinAnywhere`).
    /// Le pavé et la manette ne font souris que si l'hôte donne la souris :
    /// ensuite, « Pavé en souris ».
    init(guest found: ShareFound, store: HostStore, onFinish: @escaping (SessionController) -> Void) {
        self.onFinish = onFinish
        super.init(.guest(found), store: store, streamView: Self.makeView())
    }

    /// « Regarder » un ordinateur du compte : la session d'un invité spectateur,
    /// qui entre au départ (`start`), étapes titrées « Regarder {nom} ».
    init(watch computer: Host, store: HostStore, onFinish: @escaping (SessionController) -> Void) {
        self.onFinish = onFinish
        super.init(.watch(computer), store: store, streamView: Self.makeView())
    }

    /// Une session d'emprunt : l'ordinateur d'un ami, par un code de prêt ou un
    /// compte d'ami ; l'écran virtuel que la Station fait à la taille du
    /// téléviseur. L'emprunt se fait au départ de la session (`start`).
    init(borrow source: BorrowSource, store: HostStore, onFinish: @escaping (SessionController) -> Void) {
        self.onFinish = onFinish
        super.init(.borrow(source), store: store, streamView: Self.makeView())
    }

    /// Cette Apple TV devient un écran de `host` : la Station vient de le faire. Ni son, ni manette, ni HDR.
    init(near opened: NearOpened, host: Host, store: HostStore, onFinish: @escaping (SessionController) -> Void) {
        self.onFinish = onFinish
        super.init(.display(opened, host), store: store, streamView: Self.makeView())
        self.host.settings.hdr = false
        streamView.absoluteOnly = true
        // Rien ne part à l'ordinateur avant la première image.
        streamView.holdsInputs = true
    }

    // MARK: Un écran de plus (docs/ecran-en-plus.md)

    /// « Ajouter un écran », en session (SessionNear.swift).
    @Published var addingDisplay = false
    @Published var addPlace = NearPlace.right
    /// Le même panneau, pour « Continuer sur… ».
    @Published var continuing = false
    var asking = false
    var stirred = 0
    var lastStir = 0.0
    /// Une session commence sur l'ordinateur : cet écran se retire.
    @Published private(set) var withdrawing = false
    /// « Arrêter » est à l'écran.
    @Published private(set) var stopShown = false
    private var stopHidden = Date.distantPast
    private var stopRest: DispatchWorkItem?

    /// Une touche, ou l'arrivée de l'image : « Arrêter » se montre quelques secondes.
    func showStop() {
        guard near != nil, phase == .streaming, revealedAt != nil, !withdrawing, Date().timeIntervalSince(stopHidden) > 0.4 else { return }
        if !stopShown { stopShown = true }
        stopRest?.cancel()
        // Le lecteur d'écran a besoin du bouton : il reste.
        guard !UIAccessibility.isVoiceOverRunning else { return }
        let rest = DispatchWorkItem { [weak self] in self?.hideStop() }
        stopRest = rest
        DispatchQueue.main.asyncAfter(deadline: .now() + 4.2, execute: rest)
    }

    /// Retour, ou rien pendant quatre secondes : l'image seule.
    func hideStop() {
        guard stopShown else { return }
        stopRest?.cancel()
        stopHidden = Date()
        stopShown = false
        linger()
    }

    /// « Arrêter ». Entrée tapée au clavier va à l'ordinateur : elle n'arrête rien au passage.
    func stopDisplay() {
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { [weak self] in
            guard let self, !self.streamView.typing else { return }
            self.end()
        }
    }

    /// Le mot se lit, puis l'image se referme. La Station attend une seconde et demie.
    func withdraw() {
        guard near != nil, !withdrawing else { return }
        (withdrawing, stopShown) = (true, false)
        streamView.holdsInputs = true
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.1) { [weak self] in self?.end() }
    }

    /// Un mot bref des appareils proches (SessionNear.swift).
    func nearHint(_ text: String) { show(notice: text, for: 4, icon: "monitor") }

    private static func makeView() -> StreamView {
        StreamView(frame: CGRect(x: 0, y: 0, width: 1920, height: 1080))
    }

    /// L'hôte vient d'accepter un emprunt ici : la session va se fermer pour lui.
    var lendAccepted = false
    /// La session a fini sans raison : on demande si l'ordinateur est prêté.
    private var askingLoan = false

    // MARK: « Le réseau ralentit »

    /// Ce que le débit visait, et ce qu'il est (Mbit/s).
    @Published private(set) var weakNotice: (from: Int, to: Int)?
    private var weakSince: Date?
    private var weakToldAt = Date.distantPast
    /// L'image a été allégée pour cette session.
    private var lightened = false

    /// Le débit visé reste sous les deux tiers de celui voulu depuis trois
    /// secondes : dit une fois toutes les dix minutes, avec de quoi y répondre.
    private func followNetwork(_ s: VideoStats) {
        guard !isVisitor, let aim = s.target, aim.reason == 1, aim.profile > 0, Double(aim.bitrate) < 0.67 * Double(aim.profile) else { weakSince = nil; return }
        let since = weakSince ?? Date()
        weakSince = since
        guard Date().timeIntervalSince(since) >= 3, Date().timeIntervalSince(weakToldAt) > 600, panel == nil, noticeShown == nil else { return }
        weakToldAt = Date()
        tellWeak(Int(aim.profile / 1_000_000), Int(aim.bitrate / 1_000_000))
    }
    func tellWeak(_ from: Int, _ to: Int) {
        weakNotice = (from, to)
        let told = weakToldAt
        DispatchQueue.main.asyncAfter(deadline: .now() + 14) { [weak self] in if self?.weakToldAt == told { self?.weakNotice = nil } }
    }
    func seeWhy() { weakNotice = nil; openPanel(.state) }
    /// L'image peut encore s'alléger : plus grande que 1080p à 60 images par seconde, sur un écran fait pour la session.
    var canLighten: Bool {
        let m = streamMode
        return !lightened && host.settings.display != .physical && m.width * m.height * max(m.refresh, 60) > 1920 * 1080 * 60
    }
    /// « Alléger l'image » : 1920 × 1080 à 60 Hz, pour cette session seulement.
    func lighten() {
        weakNotice = nil
        guard canLighten else { return }
        lightened = true
        engine?.setMode(SessionEngine.Mode(width: 1920, height: 1080, refresh: 60))
        show(notice: Ecran.session("weakNetwork.pictureAt19201080And"))
    }

    // MARK: PyroWave

    /// Images montrées et perdues des 30 dernières secondes (« Images perdues »).
    private var lossWindow: [(shown: Double, lost: Int)] = []
    private var linkWatch: NSObjectProtocol?

    /// Ce que les avis du début proposaient, gardé dans le panneau Image :
    /// passer en HEVC, refaire le test du profil Auto.
    var pictureOffers: [(id: String, title: String)] {
        guard !isVisitor else { return [] }
        var all: [(id: String, title: String)] = []
        if receivedCodec == .pyrowave, codecOverride == nil, pyrowaveChip != nil || pyrowaveStrained { all.append(("hevc", PyroWaveText.switchToHEVC)) }
        if autoOtherNetwork { all.append(("test", AutoText.again)) }
        return all
    }

    /// « Images perdues » : part des images des 30 dernières secondes.
    var lostFramesShare: Double {
        let shown = lossWindow.reduce(0) { $0 + $1.shown }
        let lost = Double(lossWindow.reduce(0) { $0 + $1.lost })
        return shown + lost > 0 ? lost / (shown + lost) * 100 : 0
    }

    /// Une seconde de mesures : les pertes, le format reçu et les bandeaux du début.
    private func videoStats(_ stats: VideoStats) {
        let wasWeak = networkWeak
        statsHistory.append(stats)
        if statsHistory.count > 30 { statsHistory.removeFirst() }
        self.stats = stats
        if networkWeak != wasWeak { objectWillChange.send() }
        lossWindow.append((stats.fps, stats.lostFrames))
        if lossWindow.count > 30 { lossWindow.removeFirst(lossWindow.count - 30) }
        followCodec()
        followNetwork(stats)
    }

    /// Le débit que l'Apple TV tient vers l'ordinateur : en Ethernet, le
    /// Gigabit de l'Apple TV (≈ 940 Mbit/s utiles) ; en Wi-Fi, inconnu (tvOS
    /// ne donne pas le débit du lien) : la Station et le débit réglé plafonnent seuls.
    static var linkMbps: UInt32? { NetworkLink.shared.wired ? 940 : nil }

    // MARK: HDR

    /// Ce que la Station dit du HDR. Un ami qui emprunte n'a pas l'info de la
    /// Station : la puce reste active et le cœur décide au départ de l'image.
    private var hdrOffer: HDROffer? {
        isBorrower ? HDROffer(available: true) : store.status[host.id]?.info?.hdr
    }

    /// « HDR » du menu de session : caché pour un invité (c'est automatique pour lui)
    /// et sur un téléviseur sans HDR ; l'ami qui emprunte l'a, comme un hôte.
    var hdrState: HDRState {
        guard !isGuest else { return .hidden }
        return HDRSupport.state(offer: hdrOffer, profile: engineSettings.profile, codec: engineSettings.codec, screenHDR: screenHDR)
    }

    /// Le HDR est demandé pour cette session.
    var hdrOn: Bool { hdrState.on(host.settings.hdr) }

    /// Un écran de la session est en HDR : « HDR » dans les statistiques.
    var streamHDR: Bool { hdrScreens.contains(true) }
    var sessionHDR: Bool { streamHDR }
    /// Quand le HDR a été demandé en session.
    private var hdrAsked: Date?
    /// Voulu, possible, et vraiment dans l'image (`SessionRules.showsHDR`).
    var hdrShown: Bool { SessionRules.showsHDR(wanted: hdrOn, active: sessionHDR, asked: hdrAsked) }

    /// « HDR » coché ou décoché dans le menu : gardé pour l'ordinateur (pas
    /// pour un ami qui emprunte), le cœur relance l'image, le téléviseur suit.
    func setHDR(_ on: Bool) {
        guard !isGuest, hdrState.available, on != host.settings.hdr else { return }
        commit { $0.settings.hdr = on }
        hdrAsked = on ? Date() : nil
        if on { DispatchQueue.main.asyncAfter(deadline: .now() + SessionRules.hdrPatience) { [weak self] in self?.objectWillChange.send() } }
        engine?.setHDR(on)
        matchDisplay(streamMode.refresh)
    }

    /// Le téléviseur gagne ou perd le HDR (sortie changée, téléviseur éteint) :
    /// le cœur fait repasser l'image en SDR ou en HDR, sans message ; le choix reste.
    private func screenHDRChanged() {
        let hdr = HDRDisplay.isHDR()
        guard hdr != screenHDR else { return }
        screenHDR = hdr
        engine?.screenHDRChanged(0, hdr: hdr, luminance: HDRCalibrationStore.session(.current(), hdr: hdr))
        if isLive, streamMode.refresh > 0 { matchDisplay(streamMode.refresh) }
    }

    // MARK: - Déroulé

    /// La scène et « Annuler », avant même que la connexion parte.
    private var settled = false
    func settle() {
        guard !settled else { return }
        settled = true
        stageTitles = near == nil && Available.titles && AppModel.current?.titles.shelves[host.id] != nil
        stage?.sessionBegins()
        if let near { stage?.byEdge(near.place) }
        stepChanged()
    }

    func start() {
        settle()
        let settings = host.settings
        let mode = near.map { (width: $0.mode.width, height: $0.mode.height, refresh: $0.mode.refresh) } ?? TVDisplay.mode(for: settings)
        streamMode = mode
        modeLabel = SessionModel.modeLabel(mode.width, mode.height, mode.refresh)
        matchDisplay(mode.refresh)
        hdrObservers = HDRDisplay.observe { [weak self] in
            MainActor.assumeIsolated { self?.screenHDRChanged() }
        }
        let gamepads = GamepadBridge.shared
        gamepads.onMenuRequest = { [weak self] in self?.menuRequested() }
        if near != nil { gamepads.onDisplayPress = { [weak self] in self?.showStop() } }
        // Changés en session (« Tous les réglages »), ils valent tout de suite, comme le dit l'aide de la barre.
        menuKeys = [prefs.$menuBack.sink { gamepads.menuFromRemote = $0 }, prefs.$menuCombo.sink { gamepads.menuFromCombo = $0 },
                    prefs.$rumble.sink { gamepads.rumbleEnabled = $0 }, prefs.$padMouseSpeed.sink { gamepads.padMouseSpeed = $0.factor }]
        // Manette en souris face à une Station Mac : ⌘ ⇥ et ⌘ Espace (invité, ami : d'un PC).
        gamepads.macKeys = !isVisitor && host.isMac
        padsWatch = gamepads.$pads.receive(on: RunLoop.main).sink { [weak self] pads in
            if !pads.isEmpty { self?.padsUnavailableNotice() }
        }
        streamView.padMouse = padMouse
        streamView.remoteMouse = remoteMouse
        streamView.appleISOKeyboard = prefs.appleISOKeyboard
        routeObserver = NotificationCenter.default.addObserver(forName: AVAudioSession.routeChangeNotification, object: nil, queue: .main) { [weak self] _ in
            Task { @MainActor in self?.route = AudioRoute.current }
        }
        watchCameras()
        // Siri, une autre app qui prend le son : à la fin de l'interruption,
        // la session audio repart.
        interruptionObserver = NotificationCenter.default.addObserver(forName: AVAudioSession.interruptionNotification, object: nil, queue: .main) { note in
            let raw = note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt
            guard raw.flatMap(AVAudioSession.InterruptionType.init(rawValue:)) == .ended else { return }
            KyberLog.app.notice("fin de l'interruption du son : session audio reprise")
            try? AVAudioSession.sharedInstance().setActive(true)
        }
        observeBackground()
        watchSignals()
        let tv = TVDisplay.native
        let hdr = HDRDisplay.isHDR() && host.settings.hdr
        begin(shareScreen: ShareScreen(pixelWidth: tv.width, pixelHeight: tv.height, refresh: tv.refresh),
              lendScreen: LendScreen(width: mode.width, height: mode.height, refresh: mode.refresh, hdr: hdr,
                                     luminance: HDRCalibrationStore.session(.current(), hdr: hdr))) { [weak self] password in
            self?.launch(settings: settings, password: password, mode: mode)
        }
    }

    /// L'app passe en arrière-plan (bouton TV, autre app) : débit plafonné à
    /// celui de l'Apple TV (8 Mbit/s, le cœur) et image figée sans panne,
    /// rendus au retour (TRANS-40) ; rien ne reste enfoncé sur l'ordinateur.
    private func observeBackground() {
        let center = NotificationCenter.default
        backgroundObservers = [
            center.addObserver(forName: UIScene.willDeactivateNotification, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated {
                    guard let self, !self.inBackground, SessionRules.reactsToBackground(self.phase.stage) else { return }
                    KyberLog.app.notice("app en arrière-plan : image figée, débit réduit")
                    self.inBackground = true
                    // Les manettes quittent le jeu : tout est relâché sur l'ordinateur.
                    GamepadBridge.shared.setCaptured(true)
                    self.engine?.setBackground(true)
                }
            },
            center.addObserver(forName: UIScene.didActivateNotification, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated {
                    guard let self, self.inBackground else { return }
                    KyberLog.app.notice("app au premier plan : image et débit repris")
                    self.inBackground = false
                    self.holdInputs()
                    if let id = self.idle?.notice.id { self.idleDisplayed(id) }
                    self.engine?.setBackground(false)
                }
            },
        ]
    }

    /// La session du cœur : celle de l'ordinateur, d'un invité ou d'un ami qui emprunte.
    private func launch(settings: ConnectionSettings, password: String, mode: (width: Int, height: Int, refresh: Int)) {
        let engine = SessionEngine(view: streamView)
        wire(engine)
        startedAudio = settings.audio
        engine.onDisplays = { [weak self] in self?.screens = $0 }
        engine.onShownDisplay = { [weak self] in self?.shownDisplay = $0.id }
        // La Station ne ferme une session oubliée que si l'appareil sait prévenir (docs/sessions-inactives.md).
        engine.onIdle = { [weak self] in self?.idleChanged($0) }
        engine.onIdleEnd = { [weak self] in self?.idleEnded = $0 }
        engine.onMode = { [weak self] mode, virtualDisplay in
            guard let self else { return }
            self.virtualDisplay = virtualDisplay
            self.streamMode = (mode.width, mode.height, mode.refresh)
            self.modeLabel = SessionModel.modeLabel(mode.width, mode.height, mode.refresh)
        }
        engine.onVideoStats = { [weak self] in self?.videoStats($0) }
        engine.onHDR = { [weak self] screens in self?.hdrScreens = screens }
        engine.onAudioStats = { [weak self] in self?.audioStats = $0 }

        // Son : celui de la sortie (ampli 5.1 ou 7.1, sinon stéréo), ou resté sur l'ordinateur.
        let channels = near != nil || settings.audio == .off ? 0 : settings.audio.channels
        var params = self.params(mode: mode, password: password, channels: channels)
        params.clipboard = false
        params.vsync = true
        params.fallbackBitrate = Self.fallbackBitrate
        params.screenHDR = screenHDR
        // Les lumières du téléviseur (réglées à l'œil, sinon par défaut), gardées jusqu'à la fin.
        params.screenLuminance = HDRCalibrationStore.session(.current(), hdr: screenHDR)
        params.hdrOffer = hdrOffer
        KyberLog.app.notice("session : \(mode.width)×\(mode.height) à \(mode.refresh) Hz, son \(channels) canaux, \(settings.consoleProfile, privacy: .public)")
        do {
            try engine.start(params)
            // PyroWave (« Définition ramenée ») : le débit du lien, juste après le démarrage.
            engine.setLinkMbps(Self.linkMbps)
            linkWatch = NotificationCenter.default.addObserver(forName: NetworkLink.changed, object: nil, queue: .main) { [weak self] _ in
                Task { @MainActor in self?.engine?.setLinkMbps(Self.linkMbps) }
            }
        } catch {
            fail(error.localizedDescription)
        }
    }

    /// Le téléviseur passe à la fréquence de la session (réglage « Ajuster la
    /// fréquence » de tvOS) et en HDR10 quand le HDR est demandé (réglage
    /// « Adapter la plage dynamique » ; sans lui, le HDR suit la sortie
    /// choisie dans tvOS), puis revient à la fin (`hz` nil).
    private func matchDisplay(_ hz: Int?) {
        guard let window = UIApplication.shared.connectedScenes.compactMap({ ($0 as? UIWindowScene)?.keyWindow }).first else { return }
        let hdr = hdrOn
        guard let hz, prefs.matchFrameRate || hdr else {
            if displayCriteriaSet {
                window.avDisplayManager.preferredDisplayCriteria = nil
                displayCriteriaSet = false
            }
            return
        }
        // « Caler le téléviseur sur la session » coupé, HDR demandé : la
        // fréquence du téléviseur telle qu'elle est, pour ne demander que le
        // HDR (un critère porte toujours une fréquence) ; l'utilisateur a
        // choisi de ne pas la faire suivre la session.
        let rate = prefs.matchFrameRate ? hz : TVDisplay.native.refresh
        // Image à la définition de la session : le téléviseur garde sa
        // définition ; la fréquence suit, et la plage dynamique pour le HDR.
        guard let criteria = HDRDisplay.criteria(refresh: rate, width: streamMode.width, height: streamMode.height, hdr: hdr) else { return }
        window.avDisplayManager.preferredDisplayCriteria = criteria
        displayCriteriaSet = true
        KyberLog.app.notice("téléviseur : \(rate) Hz\(hdr ? ", HDR10" : "", privacy: .public) demandés ; \(HDRDisplay.describeTV(window), privacy: .public)")
    }

    /// La liste des raccourcis (docs/link-ui.md, « Raccourcis ») : la
    /// télécommande toujours, une manette branchée, Retour et la combinaison
    /// tels que réglés ; face à une Station Mac, ses touches.
    override var shortcutsContext: ShortcutContext {
        ShortcutContext(device: .appletv, session: true, pad: GCController.controllers().contains { $0.extendedGamepad != nil },
                        macStation: !isVisitor && host.isMac, backMenu: prefs.menuBack, combo: prefs.menuCombo)
    }
    override var fadeDuration: Double { 0.35 }
    /// Le téléviseur ne change pas en session : pas d'adaptation à dire.
    override var tellsAdaptation: Bool { false }
    override var sharePanelOpen: Bool { menuOpen && panel == .share && sharingTab == .share }
    override var lendPanelOpen: Bool { menuOpen && panel == .share && sharingTab == .lend }
    override func restoreOfferHint(_ offer: String) -> String { String(localized: " · « \(offer) » dans le menu") }
    override func openAutoTestAfterSession() {
        AppModel.current?.autoTest.openAfterSession(host)
        closeMenu()
    }

    /// Les droits de l'invité ont changé (`SessionModel`) : le clavier et la
    /// souris retirés, le pavé et la manette ne font plus souris.
    override func rightsChanged(_ role: ShareRole) {
        // Un panneau dont le droit est retiré se ferme.
        if !role.keyboardAndMouse, sheet == .typing { sheet = nil }
        if !role.keyboardAndMouse, !role.pads {
            if panel == .controls { panel = nil }
            if sheet == .pads { sheet = nil }
        }
        guard !role.keyboardAndMouse else { return }
        if remoteMouse { toggleRemoteMouse() }
        if padMouse { togglePadMouse() }
    }

    /// Un iPhone ou un iPad est relié comme caméra (Caméra de continuité) :
    /// tenu à jour quand il se relie ou s'en va, pas relu à chaque rendu.
    /// Le choix de tvOS (« Choisir un iPhone ou un iPad… ») est demandé.
    @Published var cameraPicking = false
    @Published private(set) var cameraReady = !CameraCapture.cameras().isEmpty
    private var cameraWatch: [NSObjectProtocol] = []

    private func watchCameras() {
        let center = NotificationCenter.default
        cameraWatch = [AVCaptureDevice.wasConnectedNotification, AVCaptureDevice.wasDisconnectedNotification].map { name in
            center.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.cameraReady = !CameraCapture.cameras().isEmpty }
            }
        }
    }

    /// La tuile « Caméra » : allume ou éteint la caméra de l'iPhone choisi.
    /// `chosen` : celle que le choix de tvOS vient de rendre ; sinon celle que
    /// le système préfère, puis la première.
    func toggleCamera(chosen: String? = nil) {
        guard let engine, cameraOffered else { return }
        if cameraState == .off {
            let list = CameraCapture.cameras()
            cameraReady = !list.isEmpty
            let preferred = AVCaptureDevice.systemPreferredCamera?.uniqueID
            let id = [chosen, preferred].compactMap { $0 }.first { id in list.contains { $0.id == id } } ?? chosen ?? list.first?.id
            engine.cameraOn(id: id, resolution1080: host.settings.camera1080)
        } else {
            engine.cameraOff()
        }
    }

    // MARK: - Le bloc et ses pages

    override var entersOnPicture: Bool { true }

    /// Ce que le cœur annonce fait avancer les étapes, dans un sens ou dans l'autre.
    override func stepChanged() {
        guard revealedAt == nil else { return }
        if stationRestarting {
            restartedStation = true
            return steps.at(.restarting)
        }
        switch phase {
        case .preparing: steps.at(.preparing)
        case .connecting: steps.at(.connecting)
        case .starting: steps.at(.firstImages)
        default: break
        }
    }

    /// La première image est affichée, sous le bloc : il s'ouvre et l'on y entre.
    override func revealed() {
        steps.picture()
        // L'écran se retire déjà : l'image arrive trop tard pour rendre les commandes.
        if near != nil, !withdrawing {
            streamView.holdsInputs = false
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.9) { [weak self] in self?.showStop() }
        }
        stage?.enter(video: videoArea) { [weak self] in self?.engine?.snapshot(maxWidth: 1600) }
    }

    /// Où l'image se montre dans la fenêtre, en points : entière, centrée, bandes noires comprises.
    private var videoArea: CGRect {
        let area = streamView.window?.bounds ?? streamView.bounds, m = streamMode
        guard area.width > 0, m.width > 0, m.height > 0 else { return area }
        let k = min(area.width / CGFloat(m.width), area.height / CGFloat(m.height))
        let w = CGFloat(m.width) * k, h = CGFloat(m.height) * k
        return CGRect(x: (area.width - w) / 2, y: (area.height - h) / 2, width: w, height: h)
    }

    /// La page à côté du bloc.
    var stagePage: StagePage {
        if let lendPage { return lendPage }
        if let problem { return .problem(problem) }
        guard revealedAt == nil else { return .none }
        switch phase {
        case .preparing where borrowFlow != nil && loan == nil:
            // L'emprunt d'abord : l'hôte, ou l'ordinateur qui se prépare.
            let stop: () -> Void = { [weak self] in self?.end() }
            if case let .waiting(h)? = borrowFlow?.state { return .lend(.waiting(h, computer: title, since: askedAt, cancel: stop)) }
            return .lend(.preparing(computer: title, cancel: stop))
        // Coupée avant la première image, la connexion continue : ses étapes restent, et « Annuler » avec elles.
        case .preparing, .connecting, .starting, .reconnecting:
            return .steps(ConnectionSteps(title: isVisitor ? title : host.name, source: .live(steps), first: firstStep) { [weak self] in self?.end() })
        default: return .none
        }
    }

    /// La première étape, dite autrement pour l'ordinateur d'un ami.
    private var firstStep: String? {
        if case let .waiting(host)? = borrowFlow?.state { return LendText.waiting(host) }
        return isBorrower ? LendText.preparing : nil
    }

    /// L'emprunt refusé, resté sans réponse, ou fini. nil : une autre panne, que son message dit mieux.
    private func lendFinished(_ reason: String) -> StagePage? {
        let h = lendHost, close = HomeAction(id: "close", title: lendWords("close")) { [weak self] in self?.dismissFailure() }
        if loan == nil {
            switch borrowFlow?.failure {
            case .refused?: return .lend(.declined(h, computer: title, close: close))
            case .expired?: return .lend(.unanswered(h, computer: title, again: { [weak self] in self?.comeBack() }, close: close))
            // On revenait, et le code ne sert plus : le prêt a fini entre-temps.
            case .noCode? where borrowSource?.returning == true: return .farewell(LendFarewell(title: String(localized: "Le prêt est terminé.").replacingOccurrences(of: "'", with: "’"), actions: [close]), farewell)
            default: return nil
            }
        }
        // Le nom de l'appareil n'est pas un prénom : la phrase s'arrête avant « À bientôt ».
        let name = borrowSource?.name ?? "", whole = lendWords("yourGamesAreClosedSee", ["a": name])
        let bye = name.isEmpty || name == GuestName.deviceName ? whole.range(of: ". ").map { String(whole[..<$0.lowerBound]) + "." } ?? whole : whole
        if let text = lendEndText {
            let words = switch lendEnd { case .takenBack?: lendWords("tookBackTheComputer", ["h": h]); case .left?: LendFarewell.gaveBack; default: text.replacingOccurrences(of: "'", with: "’") }
            return .farewell(LendFarewell(title: words, text: bye, actions: [close]), farewell)
        }
        guard canComeBack else { return nil }
        return .farewell(LendFarewell(title: lendWords("theConnectionDropped"), text: lendWords("theComputerWillWaitFor", ["t": "%t"]), clock: LendClock(end: Date().addingTimeInterval(900), total: 900),
                                      actions: [HomeAction(id: "back", title: lendWords("comeBack"), kind: .primary) { [weak self] in self?.comeBack() }, close]), farewell)
    }

    /// L'appareil qui a la session ne répond plus, ou de nouveau : le bouton le suit, le bloc ne bouge pas.
    func movedChanged() {
        if let moved, case .failed = phase, problem != nil { problem = movedPage(moved) }
    }

    private func movedPage(_ moved: NearWho) -> SessionProblem {
        movedPage(moved, again: { [weak self] in self?.again() }, close: { [weak self] in self?.dismissFailure() }, home: SessionProblem.backHome(true) { [weak self] in self?.dismissFailure() })
    }

    /// La même connexion, dans une nouvelle session.
    private func again() {
        let host = host
        dismissFailure()
        AppModel.shared?.reconnect(host)
    }

    /// Un échec : ce que l'on sait tout de suite, puis ce que l'ordinateur en dit, une fois interrogé.
    private func showProblem(_ message: String) {
        let home = SessionProblem.backHome(true) { [weak self] in self?.dismissFailure() }
        let again: () -> Void = { [weak self] in self?.again() }
        let reason = message.prefix(1).uppercased() + message.dropFirst(), name = isVisitor ? title : host.name
        steps.stop()
        stage?.trouble()
        // Passée à un autre appareil : rien ne s'est arrêté, et elle se redemande d'ici (docs/envoyer.md).
        if let moved {
            problem = movedPage(moved)
            return
        }
        // Elle n'est pas venue : rien n'a changé là-bas.
        if let notPassed {
            problem = .notPassed(name, why: notPassed, again: again, home: home)
            return
        }
        // Le jeton n'a servi qu'une fois : on recommence d'ici, ou de l'ordinateur.
        if near != nil {
            problem = SessionProblem(name: name, title: revealedAt != nil ? Ecran.link("start.sessionStopped.theSessionStopped") : String(localized: "La connexion a échoué"), lead: String(reason), actions: [home])
            return
        }
        if let text = shareEndText {
            let join = HomeAction(id: "join", title: Ecran.link("home.join"), kind: .primary) { [weak self] in
                self?.dismissFailure()
                AppModel.shared?.join()
            }
            problem = .ended(name, sentence: text, lead: nil, actions: isWatching ? [home] : [join, home])
            return
        }
        if isBorrower {
            if canComeBack { watchLoan() }
            if let page = lendFinished(String(reason)) { lendPage = page; return }
            let back = HomeAction(id: "back", title: LendText.comeBack, kind: .primary) { [weak self] in self?.comeBack() }
            if let text = lendEndText {
                problem = .ended(name, sentence: text, lead: canComeBack ? LendText.comeBackHint : nil, actions: canComeBack ? [back, home] : [home])
            } else {
                problem = SessionProblem(name: name, title: Ecran.link("start.sessionStopped.theSessionStopped"), lead: canComeBack ? "\(reason) \(LendText.comeBackHint)" : String(reason),
                                         actions: canComeBack ? [back, home] : [home], journal: true)
            }
            return
        }
        if isGuest {
            problem = SessionProblem(name: name, title: revealedAt != nil ? Ecran.link("start.sessionStopped.theSessionStopped") : String(localized: "La connexion a échoué"), lead: String(reason), actions: [home], journal: true)
            return
        }
        if message == RelayFailure.accessOff.text(name: name) {
            problem = .remoteOff(name, home: home)
            return
        }
        problem = revealedAt != nil ? .stopped(name, reason: String(reason), again: again, home: home)
            : restartedStation ? .noPicture(name, again: again, home: home)
            : .failed(name, reason: String(reason), again: again, home: home)
        guard revealedAt == nil, !restartedStation else { return }
        if AppModel.shared?.offline == true {
            problem = .offline(name, again: again, home: home)
            return
        }
        // Répond-il encore ? Son état dit souvent la vraie raison.
        Task { [weak self] in
            guard let self else { return }
            await self.store.refresh(self.host)
            guard case .failed = self.phase, let s = self.store.status[self.host.id] else { return }
            switch (s.online, s.problem) {
            // En données mobiles, sans relais : il ne peut être que sur un autre réseau.
            case (false, _) where self.host.account == nil && self.host.relayRoute == nil && AppModel.shared?.cellularOnly == true:
                self.problem = .away(name, signIn: { [weak self] in
                    self?.dismissFailure()
                    AppModel.shared?.journey.signIn()
                }, home: home)
            case (false, _) where self.store.canWake(self.host):
                self.problem = .asleep(name, wake: { [weak self] in
                    guard let self else { return }
                    self.store.wake(self.host)
                    self.dismissFailure()
                }, home: home)
            case (false, _): self.problem = .silent(name, again: again, home: home)
            case (true, .passwordRefused?), (true, .certificateChanged?):
                let fix: () -> Void = { [weak self] in
                    guard let self, let p = s.problem else { return }
                    self.dismissFailure()
                    AppModel.shared?.fix(p, of: self.host)
                }
                self.problem = s.problem == .passwordRefused ? .password(name, enter: fix, home: home) : .reinstalled(name, check: fix, home: home)
            default: break
            }
        }
    }

    // MARK: - Menu

    /// Bouton Retour de la télécommande, ou combinaison à la manette : elle ferme
    /// tout d'un coup, d'où que l'on soit ; une question posée, elle, attend sa réponse.
    private func menuRequested() {
        guard idle == nil, SessionRules.opensMenu(phase.stage) else { return }
        if menuOpen { closeMenu() } else { openMenu() }
    }

    func openMenu() {
        guard !menuOpen, phase == .streaming else { return }
        if near != nil { return showStop() }
        hideShortcutsReminder()
        #if DEBUG
        if demoLateAudio { route = AudioRoute(kind: .airpods, name: "AirPods Pro", channels: 6, latencyMs: 172) } else { route = AudioRoute.current }
        #else
        route = AudioRoute.current
        #endif
        menuOpen = true
        holdInputs()
        refreshSignals()
    }

    /// Ce qui se retire (barre, panneau, avis) reste dessiné le temps de son geste,
    /// puis plus rien n'est au-dessus de l'image.
    @Published private(set) var boardLingers = false
    private var boardClose: DispatchWorkItem?
    private func linger() {
        boardClose?.cancel()
        if !boardLingers { boardLingers = true }
        let close = DispatchWorkItem { [weak self] in self?.boardLingers = false }
        boardClose = close
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.7, execute: close)
    }

    /// La manette et la télécommande pilotent KyberNow : menu ouvert, question posée, coupure.
    var ownsInputs: Bool { stopShown || menuOpen || idle != nil || phase != .streaming }
    private func holdInputs() { GamepadBridge.shared.setCaptured(menuOpen || idle != nil || near != nil) }

    /// Ouvre un panneau (et le menu s'il le faut), comme si la commande de la barre avait le focus.
    func openPanel(_ part: SessionBarPart) {
        if !menuOpen { openMenu() }
        guard menuOpen else { return }
        if part == .share, sharingTab == .lend || !lend.requests.isEmpty { Task { await lend.load() } }
        if part == .controls { readPads() }
        if part != .computer, addingDisplay { setAddingDisplay(false) }
        panel = part
    }

    #if DEBUG
    private var demoLateAudio = false

    /// Les textes du cœur, sans Station (français : seulement pour voir l'écran).
    private static func demoRecording(active: Bool) -> String {
        #"{"available":true,"allowed":true,"active":\#(active),"elapsed":134,"texts":{"record":"Enregistrer","stop":"Arrêter l'enregistrement","on_computer":"Sur l'ordinateur","guest_pill":"Enregistrement","guest_tooltip":"Matthieu enregistre la session.","disabled":""}}"#
    }
    #endif

    func closeMenu() {
        guard menuOpen else { return }
        linger()
        let settings = sheet == .settings
        (menuOpen, panel, sheet, leavingFor) = (false, nil, nil, nil)
        if addingDisplay { setAddingDisplay(false) }
        // La page des réglages fermée d'un coup (combinaison, question, coupure) : ce qu'on y a changé vaut aussi.
        if settings { settingsReturned() }
        holdInputs()
        refreshSignals()
    }

    /// Retour de la télécommande quand l'app a la main (`SessionView`).
    func exitCommand() {
        if stopShown {
            hideStop()
        } else if idle != nil, phase == .streaming {
            stay()
        } else if menuOpen {
            closeMenu()
        } else if case .failed = phase {
            dismissFailure()
        } else if case .reconnecting = phase, revealedAt != nil {
            // Une question est posée (« Se déconnecter », « Réessayer ») : on y répond.
        } else if phase == .streaming {
            openMenu()
        } else {
            // Préparation, connexion : l'attente est annulée.
            end()
        }
    }

    func togglePadMouse() {
        padMouse.toggle()
        streamView.padMouse = padMouse
    }

    func toggleRemoteMouse() {
        remoteMouse.toggle()
        streamView.remoteMouse = remoteMouse
    }

    func type(_ text: String) {
        streamView.type(text)
    }

    // MARK: - Ce que les panneaux changent (SessionTouchDesk.swift)

    /// Face à une Station Mac, ses touches ; un invité ou un ami : celles d'un PC.
    var macKeys: Bool { !isVisitor && host.isMac }

    func chord(_ held: [UInt16], _ usage: UInt16) { streamView.chord(held, usage) }

    /// Le mode que demandent les réglages, sur ce téléviseur.
    var wantedMode: (width: Int, height: Int, refresh: Int) { TVDisplay.mode(for: host.settings) }

    /// Sans écran virtuel : afficher un autre écran de l'ordinateur.
    var canPickScreen: Bool { !virtualDisplay && screens.count > 1 }

    func showScreen(_ id: UInt32) {
        guard id != shownDisplay else { return }
        engine?.pickDisplay(id)
    }

    /// « Tous les réglages » : ceux de l'ordinateur, par-dessus la session ;
    /// refermés, elle prend ce qui a changé.
    func allSettings() {
        guard !isVisitor else { return }
        sheet = .settings
    }

    func settingsReturned() {
        guard !isVisitor, isLive, let saved = store.host(host.id), saved.settings != host.settings else { settingsWait = false; return }
        // Coupée, la session ne sait rien relancer : un départ refusé la finirait. Le réglage attend l'image.
        settingsWait = phase != .streaming
        guard !settingsWait else { return }
        let old = host.settings
        host = saved
        if saved.settings.codec != old.codec { codecOverride = nil }
        engine?.setSettings(engineSettings)
        // Le HDR a son chemin dans le cœur ; le son attend la prochaine session, et le panneau le dit.
        if saved.settings.hdr != old.hdr {
            host.settings.hdr = old.hdr
            setHDR(saved.settings.hdr)
        }
        if saved.settings.padView != old.padView { padViewChanged() }
        resize { _ in }
    }

    /// Ouvrir un autre ordinateur : une session à la fois, celle-ci se termine.
    func goTo(_ other: Host) {
        if leaveFacts != nil {
            leavingFor = other
            return openPanel(.end)
        }
        end()
        AppModel.shared?.reconnect(other)
    }

    /// « Réessayer », pendant une coupure : une nouvelle session, tout de suite.
    func connectAgain() {
        let host = host
        end()
        AppModel.shared?.reconnect(host)
    }

    /// Partir : la question d'abord quand cela arrête autre chose.
    func leave() {
        leavingFor = nil
        if leaveFacts == nil { end() } else { openPanel(.end) }
    }

    // MARK: - « Vous êtes toujours là ? » (docs/sessions-inactives.md)

    /// Ce que la Station dit à chaque signe de vie ; nil : quelqu'un est là.
    private func idleChanged(_ notice: IdleNotice?) {
        guard phase == .streaming, let notice else { return idleCleared() }
        let fresh = idle?.notice.id != notice.id
        idle = IdleShown(notice)
        // Personne ne joue depuis longtemps : la télécommande va à la question.
        if fresh { closeMenu() }
        holdInputs()
        guard SessionRules.confirmsIdle(background: inBackground, settings: false) else { return }
        if fresh { UIAccessibility.post(notification: .announcement, argument: notice.title + " " + notice.text) }
        if idleTold == notice.id { engine?.idleWarned(notice.id) }
    }

    /// L'avis est vraiment dessiné.
    func idleDisplayed(_ id: UInt64) {
        guard idle?.notice.id == id else { return }
        idleTold = id
        if SessionRules.confirmsIdle(background: inBackground, settings: false) { engine?.idleWarned(id) }
    }

    /// « Rester », ou Retour.
    func stay() {
        engine?.stay()
        idleCleared()
    }

    private func idleCleared() {
        idleTold = nil
        guard idle != nil else { return }
        idle = nil
        holdInputs()
    }

    func idleActions(stay title: String, held: Bool) -> [NoticeAction] {
        let stay = NoticeAction("stay", title, primary: true) { [weak self] in self?.stay() }
        if held {
            guard !isVisitor else { return [stay] }
            return [NoticeAction("stop", Ecran.session("stillThere.stopRecording")) { [weak self] in self?.stay(); self?.toggleRecording() }, stay]
        }
        let leave = isBorrower ? LendText.giveBack : isWatching ? Share.watchWord(.stop) : Ecran.session(isGuest ? "leave.leave" : "common.disconnect")
        return [NoticeAction("leave", leave) { [weak self] in
            guard let self else { return }
            if isBorrower { giveBack() } else { end() }
        }, stay]
    }

    // MARK: - Témoins

    /// Ce qui part de cet appareil ou s'enregistre, menu fermé : tracé dans
    /// l'image elle-même, sans rien poser au-dessus d'elle.
    private var signals: SignalFacts {
        guard phase == .streaming, !menuOpen else { return SignalFacts() }
        return SignalFacts(recording: recordingActive ? isGuest ? "" : recording?.clock() : nil, camera: cameraState == .sending)
    }
    private var drawnSignals = SignalFacts()
    private var signalsClock: Timer?
    private var signalsWatch: Set<AnyCancellable> = []
    private var menuKeys: [AnyCancellable] = []
    /// Les demandes en attente, la dernière fois que le partage ou le prêt a changé.
    private var asked: [String] = []
    /// Un réglage changé, la connexion coupée : il attend l'image.
    private var settingsWait = false

    /// L'enregistrement, la caméra et l'état de la session : les témoins suivent.
    private func watchSignals() {
        let again: () -> Void = { [weak self] in DispatchQueue.main.async { self?.refreshSignals() } }
        $recording.sink { _ in again() }.store(in: &signalsWatch)
        $cameraState.sink { _ in again() }.store(in: &signalsWatch)
        // Une demande arrive, ou a sa réponse : le partage et le prêt le savent, l'écran de la session doit le montrer.
        share.objectWillChange.merge(with: lend.objectWillChange).receive(on: DispatchQueue.main).sink { [weak self] _ in
            guard let self else { return }
            // Les demandes elles-mêmes, pas l'avis : arrivée panneau ouvert, une demande n'en avait pas encore.
            let now = share.requests.map(\.id) + lend.requests.map(\.id), before = asked
            guard now != before else { return }
            asked = now
            if phase == .streaming, before.contains(where: { !now.contains($0) }) { linger() }
            objectWillChange.send()
        }.store(in: &signalsWatch)
        // Un avis qui part se retire en un geste.
        Publishers.Merge5($notice.map { $0 == nil }, $fallbackNote.map { $0 == nil }, $shortcutsReminder.map { $0 == nil }, $pyrowaveBanner.map(!), $autoNetworkBanner.map(!))
            .sink { [weak self] gone in if gone, self?.phase == .streaming { self?.linger() } }.store(in: &signalsWatch)
        $phase.sink { [weak self] p in
            // Coupée, la question prend la place du menu.
            if case .reconnecting = p { DispatchQueue.main.async { self?.closeMenu() } }
            if p == .streaming { DispatchQueue.main.async { if self?.settingsWait == true { self?.settingsReturned() } } }
            again()
        }.store(in: &signalsWatch)
    }

    func refreshSignals() {
        let now = signals, ticks = now.recording?.isEmpty == false && engine != nil
        if ticks != (signalsClock != nil) {
            signalsClock?.invalidate()
            signalsClock = ticks ? Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in MainActor.assumeIsolated { self?.refreshSignals() } } : nil
        }
        guard now != drawnSignals, let engine else { return }
        if now.any, now.camera != drawnSignals.camera || (now.recording == nil) != (drawnSignals.recording == nil) {
            UIAccessibility.post(notification: .announcement, argument: now.spoken)
        }
        drawnSignals = now
        guard now.any else { return engine.setSignals(nil) }
        // Le tracé pose 14 points à gauche ; la maquette en demande 44.
        let drawing = ImageRenderer(content: SessionSignals(facts: now).padding(.leading, 30).environment(\.sessionFlat, true).environment(\.knUnit, 26 / 15)
            .environment(\.sessionSizes, .tele(1)).environment(\.kn, KNPalette(dark: true, tint: host.crystal)).environment(\.colorScheme, .dark))
        drawing.scale = streamView.window?.screen.scale ?? 1
        engine.setSignals(drawing.cgImage, top: 44)
    }

    var sessionMinutes: Int { Int(Date().timeIntervalSince(startedAt) / 60) }

    #if DEBUG
    enum Demo { case connecting, restarting, passage, menu }

    /// Démonstration (simulateur), sans ordinateur : les étapes de la
    /// connexion (arrêtées sur « Connexion »), l'image seule, ou le menu.
    func demo(_ kind: Demo) {
        stageTitles = near == nil && Available.titles && AppModel.current?.titles.shelves[host.id] != nil
        stage?.sessionBegins()
        if let near {
            stage?.byEdge(near.place)
            GamepadBridge.shared.onDisplayPress = { [weak self] in self?.showStop() }
        }
        phase = .preparing
        // KyberNow Share : le partage et le prêt se jouent ici, sans Station.
        share.demo = true
        lend.demo = true
        streamView.startTestPattern()
        watchSignals()
        if kind == .connecting || kind == .restarting {
            DispatchQueue.main.asyncAfter(deadline: .now() + 1) { [weak self] in
                self?.phase = .connecting
                if kind == .restarting { self?.stationRestarting = true }
                // `-demoCut YES` : coupée avant la première image.
                if UserDefaults.standard.bool(forKey: "demoCut") { DispatchQueue.main.asyncAfter(deadline: .now() + 1) { self?.phase = .reconnecting(1) } }
            }
            return
        }
        // `-demoSlowImage 6` : la première image se fait attendre.
        DispatchQueue.main.asyncAfter(deadline: .now() + max(1.6, UserDefaults.standard.double(forKey: "demoSlowImage"))) { [weak self] in
            guard let self else { return }
            self.revealedAt = Date()
            self.phase = .streaming
            self.revealed()
            self.startedAt = Date().addingTimeInterval(-42 * 60)
            self.modeLabel = String(localized: "\(LinkFormat.dims(3840, 2160)) à \(60) Hz")
            var stats = VideoStats()
            stats.latencyMs = 9.1
            (stats.width, stats.height) = (3840, 2160)
            stats.fps = 60
            stats.mbps = 78
            stats.target = TargetBitrate(bitrate: 60_000_000, profile: 60_000_000, reason: 0)
            stats.format = self.hdrOn ? "4:2:0 10 bits" : "4:2:0 8 bits"
            stats.decodeMs = 2.1
            stats.displayMs = 7.4
            // Trajet d'une image ; `-demoChain NO` : une Station qui n'envoie pas ses étapes.
            if UserDefaults.standard.object(forKey: "demoChain") == nil || UserDefaults.standard.bool(forKey: "demoChain") {
                var c = ChainTimes()
                (c.capture, c.encode, c.send, c.network, c.decode, c.display) = (0.9, 3.4, 0.6, 1.3, 2.1, 5.3)
                stats.chain = c
            }
            // `-demoPyroWave wifi|relay` : l'image en PyroWave choisi à la main, en Wi-Fi ou par le relais
            // (bandeau du début, tuile du menu, « Images perdues »).
            if let pw = UserDefaults.standard.string(forKey: "demoPyroWave") {
                self.demoLink = pw == "relay" ? .relay : .wifi
                if pw == "relay" { self.path = RouteInfo(transport: .relay, relay: Relay.defaultServer, rttClient: 24, rttStation: 11) }
                self.host.settings.codec = .pyrowave
                self.receivedCodec = .pyrowave
                stats.mbps = 290
                stats.target = TargetBitrate(bitrate: 320_000_000, profile: 320_000_000, reason: 3)
                stats.decodeMs = 0.9
                stats.lostFrames = 1
                self.lossWindow = Array(repeating: (60, 0), count: 24) + [(59, 1), (60, 0), (58, 2), (60, 0), (59, 1), (60, 0)]
                // `-demoStrained YES` : le bandeau du réseau qui sature à la place de celui du début.
                self.pyrowaveStrained = UserDefaults.standard.bool(forKey: "demoStrained")
                withAnimation(.easeOut(duration: 0.35)) { self.pyrowaveBanner = kind != .menu }
                // `-demoLowered YES` : la définition ramenée (bandeau, ligne des statistiques).
                if UserDefaults.standard.bool(forKey: "demoLowered") {
                    stats.lowered = LoweredMode(width: 2560, height: 1440, refresh: 60, mbps: 300)
                    self.loweredText = PyroWaveRules.loweredText(width: 2560, height: 1440, refresh: 60, mbps: 300)
                }
            }
            self.stats = stats
            self.statsHistory = (0 ..< 24).map { i in
                var s = stats
                s.latencyMs = 9.1 + 0.5 * sin(Double(i))
                s.mbps = stats.mbps + 6 * cos(Double(i) * 0.7)
                return s
            }
            // Le HDR demandé (`-hdrScreen YES`) : l'écran de la démonstration est « en HDR ».
            self.hdrScreens = [self.hdrOn]
            // `-demoMenu all` (avec `-screen menu`, ou un invité, un emprunt) : tout ce que le menu peut
            // montrer à la fois (caméra, enregistrement, Auto sur un autre réseau, définition à remettre,
            // son en retard, caméra dans les statistiques) ; `recording` : l'enregistrement en cours.
            if let all = UserDefaults.standard.string(forKey: "demoMenu") {
                self.cameraOffered = true
                let active = all == "recording"
                self.recording = RecordingState(json: Self.demoRecording(active: active))
                if !self.isVisitor {
                    self.autoOtherNetwork = true
                    self.modeRestoreOffer = String(localized: "Remettre \(LinkFormat.dims(2560, 1440))")
                }
                self.demoLateAudio = true
            }
            if kind == .menu {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { self.openMenu() }
            }
            // `-demoEnd reason|relay|returned|none` : la session se termine 3 s plus tard, comme le cœur l'annonce :
            // avec une raison, refusée par le relais, l'ordinateur rendu, ou sans rien (fermé ailleurs ; un invité, coupé).
            if let end = UserDefaults.standard.string(forKey: "demoEnd") {
                DispatchQueue.main.asyncAfter(deadline: .now() + 3) {
                    self.givingBack = end == "returned"
                    let name = self.host.name
                    self.phaseChanged(.ended(error: end == "reason" ? "panne pour essai" : end == "relay" ? RelayFailure.accessOff.text(name: name) : nil, report: nil))
                }
            }
            // `-demoQuality YES` (invité, avec `-screen guest-menu`) : le choix de la qualité de l'image ouvert.
            if UserDefaults.standard.bool(forKey: "demoQuality") {
                DispatchQueue.main.asyncAfter(deadline: .now() + 1) { self.openPanel(.picture) }
            }
            // `-demoIdle YES` : « Vous êtes toujours là ? », 2 s plus tard ; `-demoCut YES` : la connexion coupée, puis revenue.
            if UserDefaults.standard.bool(forKey: "demoIdle") {
                DispatchQueue.main.asyncAfter(deadline: .now() + 2) {
                    self.idleChanged(IdleNotice(json: #"{"id":1,"ends_in":120,"title":"Vous êtes toujours là ?","text":"Rien n'a bougé depuis 30 min.","away":"","stay":"Rester"}"#))
                }
            }
            if UserDefaults.standard.bool(forKey: "demoCut") {
                DispatchQueue.main.asyncAfter(deadline: .now() + 2) { self.phase = .reconnecting(1) }
                DispatchQueue.main.asyncAfter(deadline: .now() + 9) { if case .reconnecting = self.phase { self.phase = .streaming } }
            }
            // `-demoRelay YES` : la session passe par le relais (puce « Par le relais », « Chemin » des mesures).
            if UserDefaults.standard.bool(forKey: "demoRelay") {
                self.path = RouteInfo(transport: .relay, relay: Relay.defaultServer, rttClient: 24, rttStation: 11)
            }
            // `-demoRequests 1|2` : le partage de l'hôte, relais joint, avec ce nombre de demandes en attente
            // (`-demoShareRelay unreachable` : relais réglé mais pas joint), le panneau ouvert.
            let requests = UserDefaults.standard.integer(forKey: "demoRequests")
            if requests > 0 || UserDefaults.standard.string(forKey: "demoShareRelay") != nil {
                Task {
                    await self.share.openIfNeeded()
                    self.share.demoSetRelay(ShareState.Relay(wire: UserDefaults.standard.string(forKey: "demoShareRelay") ?? "joined"))
                    if requests > 0 { self.share.demoAddGuest(name: "Léa", app: "ios", pending: true, viaRelay: true) }
                    if requests > 1 { self.share.demoAddGuest(name: "Hugo", app: "tvos", pending: true, viaRelay: true) }
                    self.share.demoAddGuest(name: "Sam", app: "android", role: .player, viaRelay: true)
                    self.share.demoAddGuest(name: "Zoé", app: "mac", role: .kbm)
                    self.sharingTab = .share
                    self.openPanel(.share)
                }
            }
            // `-demoAsk YES` : Léa demande à rejoindre, aucun panneau ouvert.
            if UserDefaults.standard.bool(forKey: "demoAsk") {
                Task { await self.share.openIfNeeded(); self.share.demoAddGuest(name: "Léa", app: "ios", pending: true, viaRelay: true) }
            }
            // `-demoLend code|request` : le panneau du prêt ouvert, avec un code créé, ou une demande.
            if let kind = UserDefaults.standard.string(forKey: "demoLend"), !self.isVisitor {
                Task {
                    if kind == "code" { await self.lend.createCode() }
                    if kind == "request" { self.demoLendRequest(name: "Léa") }
                    self.sharingTab = .lend
                    self.openPanel(.share)
                }
            }
            // `-demoShare YES` : le partage ouvert, quatre invités, le panneau de l'hôte.
            if UserDefaults.standard.bool(forKey: "demoShare") {
                Task {
                    await self.share.openIfNeeded()
                    // Léa et Sam reçoivent une image à part (leur qualité se voit) ; Hugo suit l'hôte ; Zoé : rien de su.
                    self.share.demoAddGuest(name: "Léa", app: "ios", role: .player, image: ShareImage.demo("1080p60", 1920, 1080, 60, follows: false))
                    self.share.demoAddGuest(name: "Hugo", app: "tvos", image: ShareImage.demo("host", 3840, 2160, 60, follows: true))
                    self.share.demoAddGuest(name: "Sam", app: "web", role: .playerKbm, image: ShareImage.demo("720p30", 1280, 720, 30, follows: false))
                    self.share.demoAddGuest(name: "Zoé", app: "mac", role: .kbm, image: ShareImage.demo("auto"))
                    self.sharingTab = .share
                    self.openPanel(.share)
                }
            }
            // `-demoRoleThen spectator|player|kbm|player_kbm|end-stopped|end-removed` : ce que l'hôte fait 6 s plus tard (invité).
            if let then = UserDefaults.standard.string(forKey: "demoRoleThen") {
                DispatchQueue.main.asyncAfter(deadline: .now() + 6) {
                    switch then {
                    case "spectator": self.demoRoleChanged(.spectator)
                    case "player": self.demoRoleChanged(.player)
                    case "kbm": self.demoRoleChanged(.kbm)
                    case "player_kbm": self.demoRoleChanged(.playerKbm)
                    case "end-stopped": self.demoShareEnded(removed: false)
                    case "end-removed": self.demoShareEnded(removed: true)
                    case "lag": self.demoImageNotice(limit: false)
                    case "limit": self.demoImageNotice(limit: true)
                    default: break
                    }
                }
            }
        }
    }

    /// Démonstration : la session d'un invité (sans Station), au rôle demandé.
    /// Démonstration : regarder un ordinateur du compte, deux écrans dans « Écran ».
    func demoWatch(menu: Bool) {
        let screens = [ShareWatchScreen(demoID: 1, label: "Écran 1 — 3840 × 2160"), ShareWatchScreen(demoID: 2, label: "Écran 2 — 2560 × 1440")]
        guest = ShareFound(demoComputer: host.name, host: host.name, role: .spectator, watch: ShareWatch(demoScreens: screens))
        demoGuest(role: .spectator, menu: menu)
    }

    func demoGuest(role: ShareRole, menu: Bool) {
        shareRole = role
        // La qualité reçue dans le menu : une image à part en 1080p · 60 Hz.
        shareImage = ShareImage.demo("1080p60", 1920, 1080, 60, follows: false)
        demo(menu ? .menu : .passage)
    }

    /// Démonstration : la session d'emprunt (sans Station) : `waiting`
    /// (« En attente de {hôte}… »), sinon en image (`menu` : le menu ouvert),
    /// le prêt jusqu'à `until` ; `then` : `notice`, `taken_back`, `lost` 6 s plus tard.
    func demoBorrow(waiting: Bool, menu: Bool, until: Date?, then: String?) {
        let host = borrowSource?.hostHint.nonEmpty ?? "Matthieu"
        if waiting {
            phase = .preparing
            lend.demo = true
            streamView.startTestPattern()
            borrowFlow?.demo(nil, waiting: host)
            return
        }
        loan = LendLoan(demoComputer: "PC-SALON", host: host, until: until)
        demo(menu ? .menu : .passage)
        // `-demoGiveBack YES` : « Rendre l'ordinateur à {hôte} ? » ouvert dans le menu.
        if menu, UserDefaults.standard.bool(forKey: "demoGiveBack") {
            DispatchQueue.main.asyncAfter(deadline: .now() + 2.5) { [weak self] in self?.openPanel(.end) }
        }
        guard let then else { return }
        DispatchQueue.main.asyncAfter(deadline: .now() + 6) { [weak self] in self?.demoLend(then) }
    }

    #endif

    // MARK: - Fin

    /// Fin de session : le cœur rend la main à Admin (écrans et son de
    /// l'ordinateur rétablis, latence de la session donnée à ses appareils).
    /// Une session d'au moins 3 s devient la « Dernière session » des Statistiques.
    override func end() {
        guard phase != .ending && phase != .ended else { return }
        // « Annuler » pendant la préparation ou l'attente de l'hôte : la demande est retirée.
        if loan == nil { borrowFlow?.cancel() }
        GamepadBridge.shared.onMenuRequest = nil
        padsWatch = nil
        GamepadBridge.shared.macKeys = false
        streamView.padMouse = false
        // Dernière image et statistiques (rien pour un visiteur).
        let last = engine?.snapshot(maxWidth: 1920), area = videoArea, entered = revealedAt != nil
        recordEnd(last: last, hdr: streamHDR)
        (menuOpen, panel, sheet) = (false, nil, nil)
        phase = .ending
        steps.stop()
        // L'image rentre dans le bloc, qui reprend sa place à l'accueil ; annulée avant elle, l'accueil revient tout de suite.
        if entered {
            stage?.leave(video: area, last: last) { [weak self] in self?.finish() }
            tearDown()
        } else {
            tearDown()
            stage?.cancel()
            finish()
        }
    }

    /// Un échec refermé : l'accueil reprend la place.
    func dismissFailure() {
        stage?.cancel()
        finish()
    }

    override func finish() {
        loanWatch.stop()
        if let linkWatch { NotificationCenter.default.removeObserver(linkWatch) }
        linkWatch = nil
        guard phase != .ended else { return }
        phase = .ended
        if !isVisitor { store.setSessionViaRelay(host, false) }
        // L'emprunt pas encore abouti : la demande est retirée chez l'hôte.
        borrowFlow?.cancel()
        onFinish(self)
    }

    /// Invité ou ami, sans raison donnée : un mot à l'accueil.
    override func onStopped() { AppModel.current?.show(Ecran.link("start.sessionStopped.theSessionStopped")) }

    /// Jamais un retour muet à l'accueil : ce qui a pu se passer, et de quoi reprendre.
    override func closedElsewhere() {
        let taken = Ecran.session("openElsewhere.anotherDeviceTookOverOr")
        guard !askingLoan else { return }
        guard !isVisitor, store.status[host.id]?.info?.lend?.available != false, let console = store.demo ? nil : store.console(for: host) else { return demoLoan() ? end() : fail(taken) }
        let expected = LendRules.expected(lend.view, accepted: lendAccepted)
        lendAccepted = false
        askingLoan = true
        Task {
            // Un ami arrive (accord donné ici ou dans Admin, code, créneau) : l'accueil dit « Prêté à {prénom} ».
            let view = await LendRules.lent(expected: expected) {
                await withTaskGroup(of: LendView?.self) { g in
                    g.addTask { try? await console.lendState() }
                    g.addTask { try? await Task.sleep(for: .milliseconds(1500)); return nil }
                    defer { g.cancelAll() }
                    return await g.next() ?? nil
                }
            }
            askingLoan = false
            guard isLive else { return }
            guard let view else { return fail(taken) }
            store.setLend(view, for: host.id)
            end()
        }
    }

    private let loanWatch = LoanWatch()
    /// La Station dit si le prêt de cet ami tient encore ; fini, « Revenir » s'en va.
    /// Venu par un code, elle n'en dit rien : le quart d'heure décide.
    private func watchLoan() {
        guard !store.demo else { return }
        loanWatch.start(ask: { [weak self] in
            guard let source = self?.borrowSource, case let .account(login, password) = source.credentials else { return nil }
            return (try? await Lend.status(source.target, login: login, password: password))?.mine
        }, over: { [weak self] in
            guard let self, self.canComeBack, case .failed = self.phase else { return }
            let text = String(localized: "Le prêt est terminé.")
            self.lendEndText = text
            self.lendPage = self.lendFinished(text)
        })
    }

    /// `-demoEnd lent` : l'ordinateur vient d'être prêté à Léa.
    private func demoLoan() -> Bool {
        #if DEBUG
        guard store.demo, UserDefaults.standard.string(forKey: "demoEnd") == "lent" else { return false }
        store.setDemoLend(LendView(state: .lent, borrower: LendBorrower(name: "Léa", until: Date().addingTimeInterval(3 * 3600)), notice: nil), for: host.id)
        return true
        #else
        return false
        #endif
    }

    override func fail(_ message: String) {
        KyberLog.app.error("session : \(message, privacy: .public)")
        // Tombée en route : sa dernière image et ses mesures se gardent comme une fin voulue.
        if revealedAt != nil {
            let last = engine?.snapshot(maxWidth: 1920)
            if isBorrower { farewell = last }
            recordEnd(last: last, hdr: streamHDR)
        }
        GamepadBridge.shared.onMenuRequest = nil
        padsWatch = nil
        GamepadBridge.shared.macKeys = false
        tearDown()
        (menuOpen, panel, sheet) = (false, nil, nil)
        phase = .failed(message)
        showProblem(message)
        if revealedAt == nil { rereadLoan() }
    }

    /// Ouvert du Top Shelf, l'app n'avait pas encore lu le prêt : s'il y en a un, l'accueil dit « Prêté à… ».
    private func rereadLoan() {
        guard !isVisitor, store.lends[host.id]?.isLent != true, store.status[host.id]?.info?.lend?.available != false else { return }
        #if DEBUG
        if store.demo {
            guard UserDefaults.standard.bool(forKey: "demoLateLoan") else { return }
            return loaned(LendView(state: .lent, borrower: LendBorrower(name: "Léa", until: Date().addingTimeInterval(3 * 3600)), notice: nil))
        }
        #endif
        guard let console = store.console(for: host) else { return }
        Task { if let view = try? await console.lendState() { loaned(view) } }
    }
    private func loaned(_ view: LendView) {
        guard view.isLent, case .failed = phase else { return }
        store.setLend(view, for: host.id)
        dismissFailure()
    }

    /// Ce que `end()` et `fail()` défont tous les deux (avant, l'échec gardait
    /// l'observateur du son et la manette en souris).
    private func tearDown() {
        stopRest?.cancel()
        (stopShown, withdrawing) = (false, false)
        if near != nil { GamepadBridge.shared.onDisplayPress = nil }
        if addingDisplay { setAddingDisplay(false) }
        boardClose?.cancel()
        boardLingers = false
        signalsWatch = []
        signalsClock?.invalidate()
        signalsClock = nil
        idle = nil
        streamView.padMouse = false
        streamView.detach()
        engine?.stop()
        matchDisplay(nil)
        hdrObservers.forEach(NotificationCenter.default.removeObserver)
        hdrObservers = []
        if let routeObserver { NotificationCenter.default.removeObserver(routeObserver) }
        routeObserver = nil
        if let interruptionObserver { NotificationCenter.default.removeObserver(interruptionObserver) }
        interruptionObserver = nil
        cameraWatch.forEach(NotificationCenter.default.removeObserver)
        cameraWatch = []
        backgroundObservers.forEach(NotificationCenter.default.removeObserver)
        backgroundObservers = []
        if inBackground {
            inBackground = false
            GamepadBridge.shared.setCaptured(false)
        }
    }
}

/// Les mesures de la session (image), observées par le menu seulement.
@MainActor
final class SessionMeter: ObservableObject {
    @Published var stats: VideoStats?
}

/// Un texte du prêt ; dans la session, `lend` est autre chose.
private func lendWords(_ key: String, _ values: [String: String] = [:]) -> String { lend(key, values) }
