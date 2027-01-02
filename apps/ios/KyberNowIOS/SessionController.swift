// Une session avec un ordinateur, sur l'iPhone ou l'iPad, vue de
// l'interface : le passage, l'écran de connexion et ses trois étapes, la
// barre (languette, glissement depuis le bord haut, ou L1 + R1 + Start +
// Select à la manette), le clavier et sa rangée de touches, le menu Touches,
// les statistiques, les capsules des événements. Dès la première image,
// l'image seule : rien ne s'affiche de lui-même à l'arrivée. Le déroulé
// lui-même (préparation par Admin, connexion à Kyber, choix de l'écran,
// relances, reconnexions, repli, signal de vie, fin vérifiée) est dans le
// cœur Rust, par `SessionEngine`, comme sur Mac et Apple TV
// (docs/coeur-apple.md).
//
// Manette à l'écran : bouton de la barre, retenue pour chaque ordinateur
// (`host.settings.screenPad`) ; affichée, elle prend une place de joueur
// (GamepadBridge) et le toucher ne sert plus de souris. Le clavier de
// l'écran se replie d'un toucher sur l'image (StreamView).
//
// Écran externe : l'image y passe, à sa définition, et l'appareil devient le
// pupitre (pavé tactile sur toute la surface, barre permanente, mesures,
// Touches et clavier sans jamais couvrir l'image) ; débranché, l'image
// revient sur l'appareil sans couper la session. Stage Manager : la session
// vit dans sa fenêtre ; perdre le premier plan relâche tout sur
// l'ordinateur et ramène le débit, comme l'arrière-plan.
//
// L'état et les réactions communes à l'Apple TV (partage, prêt,
// enregistrement, PyroWave, avis, étapes) sont dans `SessionModel`
// (apps/tvos/KyberNowTV/SessionModel.swift, audit IOS-21).

import AVFoundation
import Combine
import GameController
import KyberKit
import SwiftUI

/// Les textes du prêt ; dans la session, `lend` est l'hôte qui prête.
private func said(_ key: String, _ values: [String: String] = [:]) -> String { lend(key, values) }
import UIKit

final class SessionController: SessionModel {
    /// Barre de session ouverte.
    @Published private(set) var barOpen = false
    /// La manette pilote la barre (L1 + R1 + Start + Select).
    @Published private(set) var padMode = false
    /// Une mesure par seconde ; elles ne redessinent rien tant que personne ne les lit (`measured`).
    private(set) var stats: VideoStats?
    private(set) var audioStats: AudioStats?
    /// Latences des dernières secondes (courbe de la barre).
    private(set) var latencyHistory: [Double] = []
    /// Mesures des 30 dernières secondes (feuille des mesures).
    private(set) var statsHistory: [VideoStats] = []
    /// Pertes depuis le début de la session.
    private(set) var sessionLosses = (frames: 0, packets: 0)

    /// Les caméras de cet appareil (avant, arrière), relues à l'ouverture du menu.
    @Published private(set) var cameras: [CameraChoice] = []
    /// Clavier de l'écran ouvert.
    @Published private(set) var keyboardShown = false
    /// Ouvert par l'ordinateur, sur un champ de texte (docs/clavier-automatique.md).
    private var keyboardAuto = false
    /// Un clavier demandé pendant l'arrivée de l'image.
    private var keyboardWaiting: Task<Void, Never>?
    /// Manette à l'écran affichée (retenu pour cet ordinateur).
    @Published private(set) var screenPad = false
    /// Ctrl, Alt, ⊞ collants allumés (rangée de touches).
    @Published private(set) var sticky: Set<UInt16> = []
    /// Le panneau ouvert dans le tiroir ; nil : le tiroir lui-même.
    @Published var panel: SessionBarPart? { didSet { if panel == .controls, panel != oldValue { readPads() } } }
    /// Ce que les jeux voient des manettes, dit par le cœur.
    @Published var padReading: PadReading?
    /// L'onglet de « Partager ».
    @Published var sharingTab: SharingFacts.Tab = .share
    /// « Lien copié. »
    @Published var copied: String?
    /// « Garder à l'écran » : trois mesures en bas à droite.
    @Published var figuresPinned = false { didSet { if figuresPinned != oldValue { measuresShown() } } }
    /// Le son de l'ordinateur, coupé sur cet appareil.
    @Published var soundMuted = false { didSet { engine?.muted = soundMuted } }
    /// « Vous êtes toujours là ? » (Cristal/SessionIdle.swift).
    @Published var idle: IdleShown?
    var idleTold: UInt64?
    /// Où est l'avis : le toucher d'un de ses boutons n'est pas « Rester ».
    var idleRect = CGRect.zero
    var idleTouch: IdleTouch?
    var lastStay = Date.distantPast
    func confirmIdle(_ id: UInt64) { engine?.idleWarned(id) }
    func idleStay() { engine?.stay() }
    /// Les demandes de prêt déjà vues.
    @Published var lendSeen: Set<String> = []
    @Published var shareAnswered: Set<String> = []
    /// À l'arrivée, les trois premières fois : où est le menu.
    @Published private(set) var menuReminder = false
    /// Cette session dit où est le menu : le rappel des raccourcis se tait.
    private var menuComesFirst = false
    /// « Le réseau ralentit » : du débit voulu à celui visé (Mbit/s).
    @Published private(set) var weakNotice: (from: Int, to: Int)?
    private var weakNetwork = WeakNetwork()
    /// L'image a été allégée pour cette session.
    private var lightened = false
    private let loanWatch = LoanWatch()
    /// Ce que la session a pris au départ : changé depuis, il attend la prochaine.
    private(set) var startedAudio = AudioChoice.auto
    private(set) var startedClipboard = true
    /// La manette dans le tiroir.
    let deck = KNDeck()
    /// L'appareil est un écran de plus (Cristal/NearTouch.swift) : « Arrêter » revient, ou l'écran se retire.
    @Published var stirred = 0
    var lastStir = 0.0
    @Published private(set) var withdrawing = false
    /// « Ajouter un écran » a pris la place du panneau de l'ordinateur.
    @Published var addingDisplay = false
    @Published var addPlace = NearPlace.right
    /// Le même panneau, pour « Continuer sur… ».
    @Published var continuing = false
    /// Une demande est partie d'ici : son échec se dit.
    @Published var asking = false
    /// Écrans de l'ordinateur (choix dans la barre, sans écran virtuel).
    @Published private(set) var screens: [KyberDisplay] = []
    @Published private(set) var shownDisplay: UInt32?
    @Published private(set) var virtualDisplay = true
    /// L'image est sur l'écran externe : l'appareil est le pupitre.
    @Published private(set) var external = false
    /// HDR (docs/hdr.md) : l'écran qui montre l'image est HDR ; un écran au
    /// moins de la session est en HDR (`onHDR` du cœur, statistiques).
    @Published private(set) var screenHDR = false
    /// Les valeurs HDR de cet écran, dites au cœur (automatiques ou réglées à l'œil).
    private var screenLuminance: HDRLuminance?
    @Published private(set) var sessionHDR = false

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
    /// On vient d'accepter de prêter l'ordinateur ; la Station dit s'il l'est.
    private var lendAccepted = false
    private var askingLoan = false
    /// Ce que montre le bloc pour l'ordinateur d'un autre, qui n'est pas dans la liste.
    let sceneID = UUID()

    private let onFinish: (SessionController) -> Void
    private var observers: [NSObjectProtocol] = []
    private var externalWatch: AnyCancellable?
    /// La fenêtre de la session est passée en arrière-plan (débit plafonné, image figée).
    private(set) var inBackground = false

    // MARK: KyberNow Share

    /// Le panneau de l'hôte (code, QR code, invités) est ouvert.

    // MARK: Prêt de l'ordinateur

    /// Face à une Station Mac : menu Touches et rangée du clavier du Mac
    /// (docs/link-ui.md). Un invité ou un ami ne connaît pas le système de
    /// l'ordinateur : touches d'un PC.
    var macKeys: Bool { !isVisitor && host.isMac }

    // MARK: - Création

    init(host: Host, store: HostStore, onFinish: @escaping (SessionController) -> Void) {
        self.onFinish = onFinish
        super.init(.computer, host: host, store: store, streamView: Self.makeView())
    }

    /// Une session d'invité : une Station qui a accepté un code (`Share.joinAnywhere`).
    /// Pas d'écran virtuel, la souris du bureau, rien de partagé.
    init(guest found: ShareFound, store: HostStore, onFinish: @escaping (SessionController) -> Void) {
        self.onFinish = onFinish
        super.init(.guest(found), store: store, streamView: Self.makeView())
        virtualDisplay = false
    }

    /// « Regarder » un ordinateur du compte : la session d'un invité spectateur,
    /// qui entre au départ (`start`), étapes titrées « Regarder {nom} ».
    init(watch computer: Host, store: HostStore, onFinish: @escaping (SessionController) -> Void) {
        self.onFinish = onFinish
        super.init(.watch(computer), store: store, streamView: Self.makeView())
        virtualDisplay = false
    }

    /// Une session d'emprunt : l'ordinateur d'un ami, par un code de prêt ou un
    /// compte d'ami. L'emprunt se fait au départ de la session (`start`) ;
    /// l'écran virtuel que la Station fait à la taille de cet appareil.
    init(borrow source: BorrowSource, store: HostStore, onFinish: @escaping (SessionController) -> Void) {
        self.onFinish = onFinish
        super.init(.borrow(source), store: store, streamView: Self.makeView())
    }

    /// Cet appareil devient un écran de `host` : la Station vient de faire l'écran.
    init(near opened: NearOpened, host: Host, store: HostStore, onFinish: @escaping (SessionController) -> Void) {
        self.onFinish = onFinish
        super.init(.display(opened, host), store: store, streamView: Self.makeView())
        holdInputs()
    }

    /// Un mot bref des appareils proches (SessionNear.swift).
    func nearHint(_ text: String) { show(notice: text, for: 4, icon: "monitor") }

    /// Une session commence sur l'ordinateur : le mot se lit, puis l'image se
    /// referme. La Station attend une seconde et demie.
    func withdraw() {
        guard near != nil, !withdrawing else { return }
        withdrawing = true
        holdInputs()
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.1) { [weak self] in self?.end() }
    }

    /// Un écran de plus : rien ne part avant sa première image, ni pendant qu'il se retire (NearRules.swift).
    private func holdInputs() {
        streamView.holdsInputs = NearRules.holds(display: near != nil, shown: revealedAt != nil, leaving: withdrawing)
    }

    private static func makeView() -> StreamView {
        StreamView(frame: CGRect(x: 0, y: 0, width: 874, height: 402))
    }

    // MARK: - HDR

    /// L'écran qui montre l'image : l'écran externe s'il la porte, sinon celui de l'appareil.
    private var imageScreen: UIScreen {
        external ? ExternalDisplay.shared.screen ?? deviceScreen : deviceScreen
    }

    /// « HDR » de la barre : comme la puce de l'accueil. Un invité du partage
    /// n'en a pas (c'est automatique) ; l'ami qui emprunte l'a, comme un hôte :
    /// sans info de la Station du prêt ici, la règle complète est celle du cœur.
    var hdrState: HDRState {
        if isGuest { return .hidden }
        if isBorrower {
            return HDRSupport.state(offer: HDROffer(available: true), profile: engineSettings.profile, codec: engineSettings.codec, screenHDR: screenHDR)
        }
        return host.settings.hdrState(store.status[host.id]?.info, screenHDR: screenHDR)
    }

    /// Quand le HDR a été demandé en session.
    private var hdrAsked: Date?
    /// Voulu, possible, et vraiment dans l'image (`SessionRules.showsHDR`).
    var hdrShown: Bool { SessionRules.showsHDR(wanted: hdrOn, active: sessionHDR, asked: hdrAsked) }

    /// « HDR » coché dans la barre.
    var hdrOn: Bool { hdrState.on(host.settings.hdr) }

    /// « HDR » de la barre : gardé pour l'ordinateur (pas le profil), puis le
    /// cœur relance l'image (étape « Premières images »).
    /// La caméra choisie dans la liste, gardée pour cet appareil (pas par ordinateur).
    static var cameraChoice: String? {
        get { UserDefaults.standard.string(forKey: "kybernow.camera") }
        set { UserDefaults.standard.set(newValue, forKey: "kybernow.camera") }
    }

    /// Le bouton « Caméra » : allume ou éteint la caméra.
    func toggleCamera() {
        guard let engine, cameraOffered else {
            KyberLog.app.notice("caméra : bouton sans offre de l'ordinateur")
            return
        }
        if cameraState == .off {
            cameras = CameraCapture.cameras()
            let id = Self.cameraChoice.flatMap { id in cameras.contains { $0.id == id } ? id : nil }
            engine.cameraOn(id: id, resolution1080: host.settings.camera1080)
        } else {
            engine.cameraOff()
        }
    }

    /// « Caméra avant » / « Caméra arrière » : gardée, prise tout de suite si elle est allumée.
    func pickCamera(_ id: String) {
        Self.cameraChoice = id
        guard let engine, cameraState != .off else { return }
        engine.cameraOn(id: id, resolution1080: host.settings.camera1080)
    }

    var currentCamera: String? { engine?.cameraID ?? Self.cameraChoice ?? CameraCapture.defaultCamera() }

    func setHDR(_ on: Bool) {
        guard !isGuest, hdrState.available, on != host.settings.hdr else { return }
        commit { $0.settings.hdr = on }
        hdrAsked = on ? Date() : nil
        engine?.setHDR(on)
    }

    // MARK: - Micro (docs/micro.md)

    /// Le micro tel que le cœur le montre (`MicUI` : « Micro » de la barre,
    /// tuile « Envoyé », « Envoi… », « Coupé », icône près de l'onglet).
    private lazy var micUI = MicUI(on: host.settings.microphone)
    @Published private(set) var mic = MicView()

    /// « Micro » allumé : le choix de l'ordinateur, sauf refus.
    var micOn: Bool { mic.lit }
    /// Envoyé à l'ordinateur : l'icône de micro près de l'onglet de la session.
    var micSending: Bool { mic.sent }
    /// Un invité que l'hôte ne laisse pas parler n'a pas « Micro ».
    var micShown: Bool { mic.shown }
    /// Le sous-titre de la tuile : « Envoyé », « Envoi… » ou « Coupé ».
    var micSubtitle: String { mic.tile }

    private func refreshMic() { mic = micUI.view(shortcut: "", guest: isGuest) }

    /// « Micro » touché : allumé ou coupé, gardé pour l'ordinateur ;
    /// l'autorisation du système est demandée la première fois qu'on
    /// l'allume. Refusé par l'ordinateur : sa raison, en avis.
    func toggleMicrophone() {
        switch micUI.tap() {
        case .refused: if let reason = mic.reason { show(notice: reason, for: 5) }
        case .turnOn: setMicrophone(true)
        case .turnOff: setMicrophone(false)
        }
    }

    func setMicrophone(_ on: Bool) {
        guard on != host.settings.microphone else { return }
        guard on else { return applyMicrophone(false) }
        MicrophoneAccess.request { [weak self] granted in
            guard let self else { return }
            guard granted else {
                self.micUI.denied()
                self.refreshMic()
                return self.show(notice: MicText.permission, for: 6, opensSettings: true)
            }
            self.applyMicrophone(true)
        }
    }

    private func applyMicrophone(_ on: Bool) {
        commit { $0.settings.microphone = on }
        if on { UISounds.shared.hush() }
        micUI.set(on)
        refreshMic()
        engine?.setMicrophone(on)
    }

    /// Le cœur dit l'état du micro (la capture suit déjà dans `SessionEngine`) ;
    /// l'avis « Micro envoyé à {nom}. » vient quand il le prend.
    private func microphoneChanged(_ state: MicState) {
        let notice = micUI.changed(state, computer: host.name)
        refreshMic()
        if let notice { show(notice: notice, for: 3) }
    }

    /// Réglages de l'app changés (micro choisi, écho et bruit) : la capture reprend avec eux.
    func microphoneSettingsChanged() { engine?.microphoneSettingsChanged() }

    // MARK: - Stylet : Pression / Souris (docs/link-ui.md, « Stylet »)

    /// La tuile « Stylet », textes du cœur ; relue à l'ouverture de la barre
    /// et quand l'Apple Pencil touche ou survole l'image.
    @Published private(set) var pen = PenView()

    /// La tuile a sa place : l'Apple Pencil a servi (dans cette session, ou
    /// déjà dans l'app sur cet iPad) et l'ordinateur reçoit le stylet ;
    /// seulement avec le clavier et la souris.
    var penShown: Bool { pen.shown && (!isGuest || shareRole.keyboardAndMouse) }

    func refreshPen() {
        let view = engine?.penView(deviceHasPen: PenView.deviceHasPen) ?? PenView()
        if view != pen { pen = view }
    }

    /// L'Apple Pencil touche ou survole l'image : retenu pour cet iPad.
    private func pencilArrived() {
        if !PenView.deviceHasPen { PenView.deviceHasPen = true }
        refreshPen()
    }

    /// « Pression » ou « Souris » (tuile, réglage de l'ordinateur) : gardé
    /// pour l'ordinateur, appliqué tout de suite.
    func setPenMode(_ mode: PenMode) {
        guard mode != host.settings.pen else { return }
        commit { $0.settings.pen = mode }
        engine?.setPenMode(mode)
        refreshPen()
    }

    /// La tuile « Stylet » touchée : bascule entre Pression et Souris.
    func togglePenMode() { setPenMode(host.settings.pen.toggled) }

    /// « HDR » inactif touché dans la barre : sa raison, en avis.
    func explainHDR() {
        if let reason = hdrState.reason { show(notice: reason, for: 4) }
    }

    /// L'écran de l'image gagne ou perd le HDR (écran externe, réglages) :
    /// le cœur fait repasser l'image en SDR ou en HDR, sans message.
    private func updateScreenHDR() {
        let hdr = HDRDisplay.isHDR(imageScreen)
        let luminance = HDRCalibrationStore.session(.current(imageScreen), hdr: hdr)
        guard hdr != screenHDR || luminance != screenLuminance else { return }
        screenHDR = hdr
        screenLuminance = luminance
        engine?.screenHDRChanged(0, hdr: hdr, luminance: luminance)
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
        // Où est le menu : les trois premières sessions d'un ordinateur ici.
        // Un invité ou un ami garde le rappel des raccourcis.
        // Un écran de plus n'a pas de menu.
        menuComesFirst = !isVisitor && near == nil && ArrivalNotice.due(for: host.id)
        if menuComesFirst {
            DispatchQueue.main.asyncAfter(deadline: .now() + 1.2) { [weak self] in
                guard let self, self.phase == .streaming, !self.barOpen else { return }
                self.menuReminder = true
                DispatchQueue.main.asyncAfter(deadline: .now() + 5) { [weak self] in self?.menuReminder = false }
            }
        }
        watchTouches()
        holdInputs()
        steps.picture()
        stage?.enter(video: videoArea) { [weak self] in self?.engine?.snapshot(maxWidth: 1600) }
    }

    override func showShortcutsReminder(after delay: TimeInterval) {
        if !menuComesFirst { super.showShortcutsReminder(after: delay) }
    }

    /// La Station dit si le prêt de cet ami tient encore ; fini, « Revenir » s'en va.
    /// Venu par un code, elle n'en dit rien : le quart d'heure décide.
    private func watchLoan() {
        guard !store.demo else { return }
        loanWatch.start(ask: { [weak self] in
            guard let source = self?.borrowSource, case let .account(login, password) = source.credentials else { return nil }
            return (try? await Lend.status(source.target, login: login, password: password))?.mine
        }, over: { [weak self] in
            guard let self, canComeBack, case .failed = phase else { return }
            lendEndText = String(localized: "Le prêt est terminé.")
            let close = HomeAction(id: "close", title: said("close")) { [weak self] in self?.dismissFailure() }
            lendPage = .farewell(LendFarewell(title: String(localized: "Le prêt est terminé.").replacingOccurrences(of: "'", with: "’"), actions: [close]), farewell)
        })
    }

    // MARK: Le réseau ralentit

    private func followNetwork(_ s: VideoStats) {
        guard !isVisitor, near == nil, let aim = s.target else { return }
        guard weakNetwork.tells(wanted: Double(aim.profile), aimed: Double(aim.bitrate), byNetwork: aim.reason == 1, free: phase == .streaming && !barOpen && noticeShown == nil) else { return }
        weakNotice = (Int(aim.profile / 1_000_000), Int(aim.bitrate / 1_000_000))
        let told = weakNetwork.told
        DispatchQueue.main.asyncAfter(deadline: .now() + 14) { [weak self] in if self?.weakNetwork.told == told { self?.weakNotice = nil } }
    }

    func dismissWeak() { weakNotice = nil }
    func seeWhy() { weakNotice = nil; openPanel(.state) }

    /// L'image peut encore s'alléger : plus grande que 1080p à 60 images par seconde, sur un écran fait pour la session.
    var canLighten: Bool {
        let m = streamMode
        return virtualDisplay && !lightened && host.settings.display != .physical && m.width * m.height * max(m.refresh, 60) > 1920 * 1080 * 60
    }

    /// « Alléger l'image » : 1920 × 1080 à 60 Hz, pour cette session seulement.
    func lighten() {
        weakNotice = nil
        guard canLighten else { return }
        lightened = true
        engine?.setMode(SessionEngine.Mode(width: 1920, height: 1080, refresh: 60))
        show(notice: Ecran.session("weakNetwork.pictureAt19201080And"))
    }

    /// Où l'image se montre dans la fenêtre, en points : entière, centrée, bandes noires comprises.
    private var videoArea: CGRect {
        let area = streamView.window?.bounds ?? streamView.bounds, m = streamMode
        guard !external, area.width > 0, m.width > 0, m.height > 0 else { return area }
        let k = min(area.width / CGFloat(m.width), area.height / CGFloat(m.height))
        let w = CGFloat(m.width) * k, h = CGFloat(m.height) * k
        return CGRect(x: (area.width - w) / 2, y: (area.height - h) / 2, width: w, height: h)
    }

    /// La page à côté du bloc.
    var stagePage: StagePage {
        if let lendPage { return lendPage }
        if let problem { return .problem(problem) }
        // Un écran de plus aussi : le bloc attend au bord, les étapes et « Annuler » à leur place.
        guard revealedAt == nil else { return .none }
        switch phase {
        case .preparing where borrowFlow != nil && loan == nil:
            // L'emprunt d'abord : l'hôte, ou l'ordinateur qui se prépare.
            let stop: () -> Void = { [weak self] in self?.end() }
            if case let .waiting(h)? = borrowFlow?.state { return .lend(.waiting(h, computer: title, since: askedAt, cancel: stop)) }
            return .lend(.preparing(computer: title, cancel: stop))
        case .preparing, .connecting, .starting:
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
        let h = lendHost, close = HomeAction(id: "close", title: said("close")) { [weak self] in self?.dismissFailure() }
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
        let name = borrowSource?.name ?? "", whole = said("yourGamesAreClosedSee", ["a": name])
        let bye = name.isEmpty || name == GuestName.deviceName ? whole.range(of: ". ").map { String(whole[..<$0.lowerBound]) + "." } ?? whole : whole
        if let text = lendEndText {
            let words = switch lendEnd { case .takenBack?: said("tookBackTheComputer", ["h": h]); case .left?: LendFarewell.gaveBack; default: text.replacingOccurrences(of: "'", with: "’") }
            return .farewell(LendFarewell(title: words, text: bye, actions: [close]), farewell)
        }
        guard canComeBack else { return nil }
        watchLoan()
        return .farewell(LendFarewell(title: said("theConnectionDropped"), text: said("theComputerWillWaitFor", ["t": "%t"]), clock: LendClock(end: Date().addingTimeInterval(900), total: 900),
                                      actions: [HomeAction(id: "back", title: said("comeBack"), kind: .primary) { [weak self] in self?.comeBack() }, close]), farewell)
    }

    /// L'appareil qui a la session ne répond plus, ou de nouveau : le bouton le suit.
    /// Rien d'autre ne bouge : le bloc est déjà en place, il ne se referme pas une seconde fois.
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
        // Une session oubliée n'est pas une panne : rien ne sonne.
        stage?.trouble(quiet: idleEnded != nil || moved != nil || notPassed != nil)
        if let moved {
            problem = movedPage(moved)
            return
        }
        if let notPassed {
            problem = .notPassed(name, why: notPassed, again: again, home: home)
            return
        }
        if let idleEnded, !isBorrower {
            let back = idleEnded.comeBack.map { HomeAction(id: "back", title: $0, kind: .primary) { [weak self] in self?.comeBackIdle() } }
            problem = .ended(name, sentence: idleEnded.text, lead: nil, actions: [back, home].compactMap { $0 })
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
                    AppModel.shared?.accounts.signInMain()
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

    #if DEBUG
    func demoProblem(_ message: String) { showProblem(message) }
    #endif

    // MARK: - Déroulé

    func start() {
        let settings = host.settings
        stageTitles = Available.titles && AppModel.shared?.titles.shelves[host.id] != nil
        stage?.sessionBegins()
        if let near { stage?.byEdge(near.place, in: windowSize) }
        // « Comme cet écran » : l'écran externe s'il est branché, sinon celui de l'appareil.
        let mode = near.map { (width: $0.mode.width, height: $0.mode.height, refresh: $0.mode.refresh) }
            ?? ExternalDisplay.shared.mode(for: settings) ?? DeviceDisplay.mode(for: settings, screen: deviceScreen)
        modeLabel = SessionModel.modeLabel(mode.width, mode.height, mode.refresh)
        streamMode = mode
        configureView()
        observeApp()
        if near == nil, ExternalDisplay.shared.scene != nil { useExternal(true, adapt: false) }
        // Après la mise à jour : `@Published` émet avant l'affectation, et
        // `useExternal` relit l'écran (mode et HDR de la TV branchée).
        externalWatch = ExternalDisplay.shared.$scene.dropFirst().receive(on: DispatchQueue.main).sink { [weak self] scene in
            self?.useExternal(scene != nil, adapt: true)
        }
        padsWatch = GamepadBridge.shared.$pads.receive(on: RunLoop.main).sink { [weak self] pads in
            if !pads.isEmpty { self?.padsUnavailableNotice() }
        }
        watchShortcutDevices()
        // Les témoins suivent ce qui change dans la session.
        signalsWatch = objectWillChange.receive(on: DispatchQueue.main).sink { [weak self] _ in self?.refreshSignals() }
        let hdr = HDRDisplay.isHDR(imageScreen) && host.settings.hdr
        begin(shareScreen: DeviceDisplay.shareScreen(),
              lendScreen: LendScreen(width: mode.width, height: mode.height, refresh: mode.refresh, hdr: hdr,
                                     luminance: HDRCalibrationStore.session(.current(imageScreen), hdr: hdr))) { [weak self] password in
            self?.startEngine(mode: mode, password: password)
        }
    }

    /// La session du cœur : celle de l'ordinateur, d'un invité ou d'un ami qui emprunte.
    private func startEngine(mode: (width: Int, height: Int, refresh: Int), password: String) {
        let settings = host.settings
        (startedAudio, startedClipboard) = (settings.audio, settings.clipboard)
        let engine = SessionEngine(view: streamView)
        wire(engine)
        engine.onDisplays = { [weak self] in self?.screens = $0 }
        engine.onShownDisplay = { [weak self] in self?.shownDisplay = $0.id }
        engine.onMode = { [weak self] mode, virtualDisplay in
            guard let self else { return }
            self.modeLabel = SessionModel.modeLabel(mode.width, mode.height, mode.refresh)
            self.streamMode = (mode.width, mode.height, mode.refresh)
            self.virtualDisplay = virtualDisplay
        }
        engine.onVideoStats = { [weak self] in self?.received($0) }
        engine.onAudioStats = { [weak self] in self?.audioStats = $0 }
        engine.onGamepadCombo = { [weak self] in self?.gamepadCombo() }
        engine.onHDR = { [weak self] screens in self?.sessionHDR = screens.contains(true) }
        engine.onMicrophone = { [weak self] in self?.microphoneChanged($0) }
        engine.onKeyboard = { [weak self] in self?.autoKeyboard($0) }
        engine.onIdle = { [weak self] in self?.idleChanged($0) }
        engine.onIdleEnd = { [weak self] in self?.idleEnded = $0 }
        followUpscale(engine)
        streamView.tapGoesThroughKeyboard = { [weak self, weak engine] in
            self?.keyboardAuto == true && engine?.keyboardTapGoesThrough == true
        }

        // Son : celui de la sortie (AirPods en audio spatial, ampli HDMI), ou resté sur l'ordinateur.
        let channels = settings.audio == .off ? 0 : (settings.audio == .auto ? AudioOutput.channels() : settings.audio.channels)
        var params = self.params(mode: mode, password: password, channels: channels)
        // Un visiteur n'a pas de presse-papiers (`Host.visitor`).
        params.clipboard = settings.clipboard
        params.vsync = settings.vsync
        screenHDR = HDRDisplay.isHDR(imageScreen)
        params.screenHDR = screenHDR
        // Les lumières de l'écran (automatiques ou réglées à l'œil), gardées jusqu'à la fin.
        params.screenLuminance = HDRCalibrationStore.session(.current(imageScreen), hdr: screenHDR)
        screenLuminance = params.screenLuminance
        params.hdrOffer = isVisitor ? nil : store.status[host.id]?.info?.hdr
        // Le micro retenu pour cet ordinateur, si le système le permet encore.
        params.microphone = settings.microphone && MicrophoneAccess.status == .granted
        if settings.microphone, MicrophoneAccess.status == .denied {
            micUI.denied()
            show(notice: MicText.permission, for: 6, opensSettings: true)
        }
        refreshMic()
        // « Stylet : Pression / Souris » retenu pour cet ordinateur.
        params.penMode = settings.pen
        // Le clavier de l'écran, sur un champ de texte de l'ordinateur.
        params.autoKeyboard = prefs.autoKeyboard
        KyberLog.app.notice("session : \(mode.width)×\(mode.height) à \(mode.refresh) Hz, son \(channels) canaux, \(settings.consoleProfile, privacy: .public)")
        // Joignable par le relais seulement (ou relais forcé pour essayer) : la radio
        // cellulaire s'allume d'abord, par une requête de l'app vers le relais.
        if let relay = params.relay, store.status[host.id]?.away == true || Relay.mode == .force {
            Task { @MainActor [weak self] in
                await Relay.wakeRadio(server: relay.server)
                guard let self, self.phase == .preparing else { return }
                self.launch(engine, params)
            }
        } else {
            launch(engine, params)
        }
    }

    // MARK: - Agrandissement (docs/agrandissement.md)

    private var upscaleWatch: AnyCancellable?
    private var upscalePower: AnyCancellable?

    /// Le réglage suit l'ordinateur, d'où qu'on le change : panneau Image,
    /// Réglages ouverts par-dessus la session, profil. L'image ne repart pas.
    private func followUpscale(_ engine: SessionEngine) {
        DevicePower.read()
        engine.setUpscale(host.settings.upscaleSettings)
        engine.onUpscaleCut = { [weak self] in self?.show(notice: UpscaleRule.cutNotice, for: 6, icon: "monitor") }
        upscaleWatch = $host.map(\.settings).removeDuplicates { ($0.upscale, $0.upscaleSettings) == ($1.upscale, $1.upscaleSettings) }.dropFirst()
            .sink { [weak self, weak engine] new in
                // `host` a encore son ancienne valeur ici.
                guard let self else { return }
                engine?.setUpscale(new.upscaleSettings, again: SessionRules.upscaleAgain(was: self.host.settings.upscale, now: new.upscale))
            }
        // Débranché ou rebranché : la valeur d'office change, jamais le choix de la personne.
        upscalePower = NotificationCenter.default.publisher(for: UIDevice.batteryStateDidChangeNotification).receive(on: DispatchQueue.main)
            .sink { [weak self, weak engine] _ in
                DevicePower.read()
                guard let self else { return }
                engine?.setUpscale(self.host.settings.upscaleSettings)
                self.objectWillChange.send()
            }
    }

    /// Ce que dit le cœur, et s'il s'est coupé tout seul ; nil : cet appareil ne sait pas le faire.
    var upscaleState: (help: String, cut: Bool)? {
        // Stage Manager, écran partagé : l'image tient dans une fenêtre.
        let windowed = !external && (streamView.window.map { $0.bounds.size != $0.screen.bounds.size } ?? false)
        guard let engine, let help = engine.upscaleHelp(window: windowed) else { return nil }
        if case .tooSlow = engine.upscaleReport?.state { return (help, true) }
        return (help, false)
    }

    /// L'interrupteur du panneau. Coupé tout seul, le réglage n'a pas changé : on
    /// lui redonne sa chance ici.
    func setUpscale(_ on: Bool) {
        let same = host.settings.upscale == on
        edit(live: false) { $0.upscale = on }
        if on, same { engine?.setUpscale(host.settings.upscaleSettings, again: true) }
    }

    private func launch(_ engine: SessionEngine, _ params: SessionEngine.Params) {
        do {
            try engine.start(params)
            // Un clavier déjà branché : rien à ouvrir, tant qu'il est là.
            followPhysicalKeyboard()
            // PyroWave (« Définition ramenée ») : le débit du lien, inconnu ici
            // (iOS ne donne ni la vitesse d'un adaptateur Ethernet ni celle du
            // Wi-Fi) ; la Station et le débit réglé plafonnent seuls.
            engine.setLinkMbps(nil)
        } catch {
            fail(error.localizedDescription)
        }
    }

    // MARK: - Écrans

    /// L'écran de l'appareil (celui de la fenêtre de l'app).
    var deviceScreen: UIScreen {
        UIApplication.shared.connectedScenes
            .compactMap { $0 as? UIWindowScene }
            .first { $0.session.role == .windowApplication }?.screen ?? UIScreen.main
    }

    /// La fenêtre de l'app, zones sûres comprises (Stage Manager : pas tout l'écran).
    private var windowSize: CGSize {
        UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
            .first { $0.session.role == .windowApplication }?.keyWindow?.bounds.size ?? deviceScreen.bounds.size
    }

    private var deviceName: String {
        DeviceDisplay.isPad ? String(localized: "l'iPad") : String(localized: "l'iPhone")
    }

    /// L'image passe sur l'écran externe, ou revient sur l'appareil. En cours
    /// de session (`adapt`), Admin refait l'écran virtuel à la taille du
    /// nouvel écran, puis l'image repart dessus (avis « adaptation »).
    private func useExternal(_ on: Bool, adapt: Bool) {
        // Un écran de l'ordinateur reste celui de cet appareil.
        guard near == nil, on != external, phase != .ending, phase != .ended else { return }
        let display = ExternalDisplay.shared
        external = on
        keepInputs()
        updateScreenHDR()
        streamView.showImage(in: on ? display.imageHost : nil)
        display.showingImage(on)
        // Sur l'iPad qui sert de pavé, les mesures restent sous les yeux.
        if DeviceDisplay.isPad { figuresPinned = on }
        guard adapt else { return }
        show(notice: on ? String(localized: "L'image passe sur l'écran externe") : String(localized: "L'image est revenue sur \(deviceName)"))
        let mode = on ? display.mode(for: host.settings) : DeviceDisplay.mode(for: host.settings, screen: deviceScreen)
        if let mode, virtualDisplay, host.settings.display != .custom {
            engine?.setMode(SessionEngine.Mode(width: mode.width, height: mode.height, refresh: mode.refresh))
        }
    }

    private func configureView() {
        // Un écran de plus se touche là où l'on pose le doigt (la Station refuse les mouvements sans position).
        streamView.directTouch = prefs.directTouch || near != nil
        streamView.pointerSpeed = prefs.pointerSpeed
        streamView.appleISOKeyboard = prefs.appleISOKeyboard
        // Face à une Station Mac, ⌘ part comme ⌘ (réglage ni montré ni appliqué).
        streamView.commandAsControl = host.commandAsControl
        streamView.mouseMode = host.settings.mouse.streamMode
        streamView.onTap = { [weak self] in self?.setBar(false) }
        streamView.onTopEdgeSwipe = { [weak self] in self?.near == nil ? self?.setBar(true) : self?.stir() }
        streamView.onStickyChanged = { [weak self] in self?.sticky = $0 }
        streamView.onPencil = { [weak self] in self?.pencilArrived() }
        // Clavier de l'iPad : ⌃⌥⌘C, D, P, R, S, V comme sur Mac, et ⌃⌥⌘/
        // pour la liste des raccourcis (docs/link-ui.md, « Raccourcis »).
        streamView.shortcutLetters = Self.shortcutKeys
        streamView.onShortcut = { [weak self] key in self?.keyShortcut(key) }
        streamView.onKeptKey = { [weak self] in self?.stayed() }
        let gamepads = GamepadBridge.shared
        gamepads.onMenuRequest = { [weak self] in self?.gamepadCombo() }
        gamepads.menuFromCombo = prefs.menuCombo
        gamepads.rumbleEnabled = prefs.rumble
        // La manette à l'écran de la dernière fois : elle prend sa place tout
        // de suite, et s'annonce dès que les entrées rejoignent l'ordinateur.
        if near == nil, host.settings.screenPad { showScreenPad(true) }
    }

    /// La fenêtre de la session perd le premier plan (autre app, verrouillage,
    /// autre fenêtre dans Stage Manager) : rien ne reste enfoncé sur
    /// l'ordinateur, le débit est plafonné, l'image se fige ; au retour, tout
    /// revient. Suivi par scène : avec Stage Manager, l'app peut rester
    /// visible sans avoir le clavier ni le toucher.
    private func observeApp() {
        let center = NotificationCenter.default
        observers = [
        ] + HDRDisplay.observe { [weak self] in
            MainActor.assumeIsolated { self?.updateScreenHDR() }
        } + [
            center.addObserver(forName: UIScene.willDeactivateNotification, object: nil, queue: .main) { [weak self] note in
                MainActor.assumeIsolated {
                    guard let self, self.isSessionScene(note.object), SessionRules.reactsToBackground(self.phase.stage) else { return }
                    self.streamView.releaseAll()
                    // Sur l'écran externe, l'image reste vivante : on la regarde
                    // encore, ce n'est pas l'arrière-plan (débit et image gardés).
                    if !self.external {
                        KyberLog.app.notice("fenêtre de la session inactive : image figée, débit réduit")
                        self.inBackground = true
                        self.engine?.setBackground(true)
                    }
                    // Un écran de plus ne continue pas : il s'arrête en arrière-plan.
                    if self.near == nil { self.show(notice: String(localized: "KyberNow Link continue en arrière-plan"), for: 4) }
                }
            },
            center.addObserver(forName: UIScene.didActivateNotification, object: nil, queue: .main) { [weak self] note in
                MainActor.assumeIsolated {
                    guard let self, self.isSessionScene(note.object), self.inBackground else { return }
                    KyberLog.app.notice("fenêtre de la session active : image et débit repris")
                    self.inBackground = false
                    self.engine?.setBackground(false)
                    self.stayed()
                }
            },
            center.addObserver(forName: AVAudioSession.routeChangeNotification, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.route = AudioRoute.current }
            },
            // Appel, Siri, alarme : à la fin de l'interruption, la session audio
            // repart et le micro allumé reprend sa capture.
            center.addObserver(forName: AVAudioSession.interruptionNotification, object: nil, queue: .main) { [weak self] note in
                let raw = note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt
                MainActor.assumeIsolated { self?.audioInterrupted(raw.flatMap(AVAudioSession.InterruptionType.init(rawValue:))) }
            },
            center.addObserver(forName: .GCControllerDidConnect, object: nil, queue: .main) { [weak self] note in
                MainActor.assumeIsolated {
                    guard let self, let c = note.object as? GCController, c.extendedGamepad != nil else { return }
                    // Face à un ordinateur qui n'en crée pas, l'avis des manettes indisponibles d'abord.
                    if !self.isVisitor, !self.host.gamepadsAvailable, !self.padsUnavailableTold { return }
                    self.show(notice: String(localized: "\(c.vendorName ?? String(localized: "Manette")) branchée"), for: 3)
                }
            },
        ]
    }

    private func audioInterrupted(_ type: AVAudioSession.InterruptionType?) {
        switch type {
        case .began:
            KyberLog.app.notice("son interrompu (appel, Siri, alarme)")
        case .ended:
            KyberLog.app.notice("fin de l'interruption du son : session audio reprise")
            try? AVAudioSession.sharedInstance().setActive(true)
            if micOn { engine?.microphoneSettingsChanged() }
        default:
            break
        }
    }

    /// La scène de la fenêtre de la session (pas celle de l'écran externe).
    private func isSessionScene(_ object: Any?) -> Bool {
        guard let scene = object as? UIWindowScene, scene.session.role == .windowApplication else { return false }
        return streamView.window?.windowScene.map { $0 === scene } ?? true
    }

    private func received(_ stats: VideoStats) {
        let wasWeak = networkWeak
        self.stats = stats
        if let ms = stats.latencyMs {
            latencyHistory.append(ms)
            if latencyHistory.count > 40 { latencyHistory.removeFirst() }
        }
        statsHistory.append(stats)
        if statsHistory.count > 30 { statsHistory.removeFirst() }
        sessionLosses.frames += stats.lostFrames
        sessionLosses.packets += stats.lostPackets
        followCodec()
        followNetwork(stats)
        if measured || networkWeak != wasWeak { objectWillChange.send() }
    }

    /// Les droits de l'invité ont changé (`SessionModel`) : le clavier et la
    /// souris retirés, la souris de l'iPad n'est plus capturée et le clavier
    /// de l'écran se replie ; les manettes retirées, la manette à l'écran se
    /// retire (elle n'envoie plus rien).
    override func rightsChanged(_ role: ShareRole) {
        streamView.mouseMode = role.keyboardAndMouse ? host.settings.mouse.streamMode : .desktop
        if !role.keyboardAndMouse, keyboardShown { toggleKeyboard() }
        if !role.pads, screenPad { toggleScreenPad() }
    }

    override var sharePanelOpen: Bool { barOpen && panel == .share && sharingTab == .share }
    override var lendPanelOpen: Bool { barOpen && panel == .share && sharingTab == .lend }
    override func restoreOfferHint(_ offer: String) -> String { String(localized: " · « \(offer) » dans la barre") }
    override func openAutoTestAfterSession() { AppModel.shared?.autoTest.openAfterSession(host) }

    override func cameraOfferChanged(_ offered: Bool) {
        if offered { cameras = CameraCapture.cameras() }
    }

    // MARK: - Barre

    func setBar(_ open: Bool) {
        // Un écran de l'ordinateur n'a pas de menu : un mot, et « Arrêter ».
        guard near == nil else { return }
        guard phase == .streaming || !open else { return }
        if !open {
            if addingDisplay { setAddingDisplay(false) }
            padMode = false
            deck.clear()
        }
        guard open != barOpen else { return }
        // La tuile « Stylet » : relue à l'ouverture de la barre.
        if open { refreshPen() }
        if open { panel = nil }
        barOpen = open
        measuresShown()
        refreshSignals()
        // Pupitre : tout l'écran reste le pavé tactile, barre ouverte ou non.
        keepInputs()
    }

    /// Les réglages sont ouverts par-dessus la session.
    var covered = false {
        didSet {
            guard covered != oldValue else { return }
            keepInputs()
            // L'avis attendait derrière : il se voit maintenant.
            if !covered, let idle { idleDisplayed(idle.notice.id) }
        }
    }

    /// Une fenêtre de l'app devant l'image garde le clavier, la souris et la
    /// manette ; elle fermée, tout revient à l'ordinateur.
    private func keepInputs() {
        let keep = SessionRules.keepsInputs(drawer: barOpen, shortcuts: shortcuts != nil, settings: covered, external: external)
        // Le clavier de l'écran couvrirait la fenêtre, et taperait derrière elle.
        // Sur un écran externe aussi : le tiroir est alors sur l'iPhone.
        if keep || barOpen, keyboardShown { toggleKeyboard() }
        streamView.keyboardKeptByApp = keep
        streamView.touchesSuspended = keep
        // À la manette, le tiroir reste à elle même sur un écran externe.
        let pad = keep || padMode || streamView.holdsInputs
        GamepadBridge.shared.onCapturedPress = pad ? { [weak self] in self?.padPressed($0) } : nil
        GamepadBridge.shared.setCaptured(pad)
    }

    /// L1 + R1 + Start + Select : la barre s'ouvre et la manette la pilote, ou
    /// se ferme et la manette revient à l'ordinateur.
    private func gamepadCombo() {
        guard phase == .streaming else { return }
        // Un écran de l'ordinateur n'a pas de menu : « Arrêter » se montre.
        if near != nil { return stir() }
        if shortcuts != nil { return closeShortcuts() }
        if padMode || barOpen && !external {
            setBar(false)
        } else {
            deck.clear()
            padMode = true
            setBar(true)
            keepInputs()
        }
    }

    /// La manette dans le tiroir : la croix va d'une commande à l'autre, A
    /// choisit, B revient d'un pas.
    private func padPressed(_ button: String) {
        // L'ordinateur ne reçoit pas ces appuis : c'est ici que l'on dit être là.
        stayed()
        if covered || dialogPad != nil { return }
        if shortcuts != nil { return button == PadButton.b.name ? closeShortcuts() : () }
        // Ouvert au doigt, le tiroir passe à la manette dès qu'elle parle.
        if barOpen, !padMode { padMode = true }
        switch button {
        case PadButton.dpadLeft.name: deck.move(-1, 0)
        case PadButton.dpadRight.name: deck.move(1, 0)
        case PadButton.dpadUp.name: deck.move(0, -1)
        case PadButton.dpadDown.name: deck.move(0, 1)
        case PadButton.a.name: deck.press()
        case PadButton.b.name: if panel != nil { panel = nil } else { setBar(false) }
        default: break
        }
    }

    // MARK: La manette dans une fenêtre du milieu

    private var dialogPad: DialogPad?
    /// La manette conduit « La connexion est coupée » : l'anneau se montre.
    @Published private(set) var padDialog = false

    /// La connexion coupée, plus rien ne lit la manette : l'app la lit elle-même,
    /// tiroir ouvert ou non, le temps de la fenêtre.
    func dialogShown(_ on: Bool) {
        guard on != (dialogPad != nil) else { return }
        dialogPad?.stop()
        dialogPad = on ? DialogPad { [weak self] in self?.dialogKey($0) } : nil
        if !on, padDialog {
            padDialog = false
            deck.clear()
        }
    }

    private func dialogKey(_ key: PadKey) {
        // Le premier appui montre où l'on est, sans rien choisir.
        guard padDialog else { return padDialog = true }
        switch key {
        case .left: deck.move(-1, 0)
        case .right: deck.move(1, 0)
        case .up: deck.move(0, -1)
        case .down: deck.move(0, 1)
        case .accept: deck.press()
        case .back: break
        }
    }

    /// Ouvre un panneau du tiroir, et le tiroir s'il le faut.
    func openPanel(_ part: SessionBarPart) {
        if !barOpen { setBar(true) }
        guard barOpen else { return }
        if part == .share, sharingTab == .lend || !lend.requests.isEmpty { Task { await lend.load() } }
        panel = part
    }

    /// Le tiroir s'est refermé.
    func drawerGone() { if !barOpen { panel = nil } }

    /// Les mesures arrivent chaque seconde : elles ne redessinent l'interface
    /// que si quelqu'un les lit.
    private var measured: Bool { barOpen || figuresPinned }
    private func measuresShown() { if measured { objectWillChange.send() } }

    /// « Tous les réglages » : ceux de l'ordinateur, par-dessus la session ;
    /// refermés, elle prend ce qui a changé.
    func allSettings() {
        guard !isVisitor else { return }
        setBar(false)
        AppModel.shared?.openSettings(host)
    }

    /// Reprend l'ordinateur de la liste tel que les réglages l'ont laissé : nom, couleur, profil et le reste.
    func settingsReturned() {
        guard !isVisitor, let saved = store.host(host.id), saved != host else { return }
        let old = host.settings
        host = saved
        guard isLive, saved.settings != old else { return }
        if saved.settings.codec != old.codec { codecOverride = nil }
        engine?.setSettings(engineSettings)
        streamView.mouseMode = saved.settings.mouse.streamMode
        streamView.commandAsControl = host.commandAsControl
        takeLive(old, saved.settings)
        if saved.settings.screenPad != screenPad { showScreenPad(saved.settings.screenPad) }
        resize { _ in }
    }

    /// HDR, micro, stylet : chacun a son chemin dans le cœur, pris tout de suite.
    /// Le son et l'écran de l'ordinateur attendent la prochaine session, et le panneau le dit.
    private func takeLive(_ old: ConnectionSettings, _ new: ConnectionSettings) {
        if new.hdr != old.hdr {
            host.settings.hdr = old.hdr
            setHDR(new.hdr)
        }
        if new.pen != old.pen {
            host.settings.pen = old.pen
            setPenMode(new.pen)
        }
        if new.padView != old.padView { padViewChanged() }
        if new.direct != old.direct { engine?.setDirect(new.direct) }
        if new.microphone != old.microphone {
            host.settings.microphone = old.microphone
            setMicrophone(new.microphone)
        }
    }

    /// L'ordinateur à ouvrir une fois la question du départ répondue.
    var leavingFor: Host?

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

    func setAutoKeyboard(_ on: Bool) {
        prefs.autoKeyboard = on
        followPhysicalKeyboard()
    }

    /// Le mode que demandent les réglages, sur l'écran qui montre l'image.
    var wantedMode: (width: Int, height: Int, refresh: Int) {
        ExternalDisplay.shared.mode(for: host.settings) ?? DeviceDisplay.mode(for: host.settings, screen: deviceScreen)
    }

    /// Couché, l'encoche est-elle à droite ?
    var notchRight: Bool { streamView.window?.windowScene?.interfaceOrientation == .landscapeLeft }

    // MARK: - Témoins

    /// Ce qui part de cet appareil ou s'enregistre, tiroir fermé : tracé dans
    /// l'image elle-même, sans rien poser au-dessus d'elle.
    private var signals: SignalFacts {
        guard phase == .streaming, !barOpen else { return SignalFacts() }
        return SignalFacts(recording: recordingActive ? isGuest ? "" : recording?.clock() : nil, camera: cameraState == .sending, microphone: micShown && micOn && mic.reason == nil, watchers: watcherNames)
    }
    private var drawnSignals = SignalFacts()
    private var signalsClock: Timer?
    private var signalsWatch: AnyCancellable?

    func refreshSignals() {
        let now = signals, ticks = now.recording?.isEmpty == false && engine != nil
        if ticks != (signalsClock != nil) {
            signalsClock?.invalidate()
            signalsClock = ticks ? Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in MainActor.assumeIsolated { self?.refreshSignals() } } : nil
        }
        guard now != drawnSignals, let engine else { return }
        if now.any, now.camera != drawnSignals.camera || now.microphone != drawnSignals.microphone || now.watchers != drawnSignals.watchers || (now.recording == nil) != (drawnSignals.recording == nil) {
            UIAccessibility.post(notification: .announcement, argument: now.spoken)
        }
        drawnSignals = now
        guard now.any else { return engine.setSignals(nil) }
        let drawing = ImageRenderer(content: SessionSignals(facts: now).environment(\.sessionFlat, true).environment(\.knUnit, 16 / 15)
            .environment(\.kn, KNPalette(dark: true, tint: host.crystal)).environment(\.colorScheme, .dark))
        drawing.scale = streamView.window?.screen.scale ?? 3
        engine.setSignals(drawing.cgImage, top: streamView.bounds.width <= 600 ? 54 : 14)
    }

    /// Souris : Auto (jeu en plein écran), Bureau, Jeu.
    func setMouse(_ choice: MouseChoice) {
        commit { $0.settings.mouse = choice }
        streamView.mouseMode = choice.streamMode
    }

    // MARK: - Raccourcis (docs/link-ui.md, « Raccourcis »)

    /// La liste des raccourcis ouverte : panneau centré sur l'image (iPad),
    /// feuille (iPhone). Elle garde le clavier et la manette.
    @Published var shortcuts: ShortcutSheet?
    /// Un clavier ou une manette est branché : « Raccourcis » dans la barre.
    @Published private(set) var shortcutsReachable = SessionController.keyboardPlugged || SessionController.padPlugged
    private var shortcutsWatch: [NSObjectProtocol] = []

    /// ⌃⌥⌘ + ces touches restent à l'app ; « / » : la touche qui écrit « / ».
    static let shortcutKeys: Set<String> = ["c", "d", "p", "r", "s", "v", String(Shortcuts.listKey)]
    static var keyboardPlugged: Bool { GCKeyboard.coalesced != nil }
    static var padPlugged: Bool { GCController.controllers().contains { $0.extendedGamepad != nil } }

    override var shortcutsContext: ShortcutContext {
        ShortcutContext(device: .ios, session: true, keyboard: Self.keyboardPlugged, pad: Self.padPlugged,
                        macStation: macKeys, combo: prefs.menuCombo)
    }

    /// Les claviers et manettes qui vont et viennent : l'entrée de la barre suit.
    private func watchShortcutDevices() {
        let center = NotificationCenter.default
        shortcutsWatch = [Notification.Name.GCKeyboardDidConnect, .GCKeyboardDidDisconnect, .GCControllerDidConnect, .GCControllerDidDisconnect].map { name in
            center.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated {
                    let reachable = Self.keyboardPlugged || Self.padPlugged
                    if self?.shortcutsReachable != reachable { self?.shortcutsReachable = reachable }
                    self?.followPhysicalKeyboard()
                }
            }
        }
    }

    /// ⌃⌥⌘/, « Raccourcis » de la barre : la liste s'ouvre, ou se ferme.
    func toggleShortcuts() {
        if shortcuts != nil { return closeShortcuts() }
        guard phase == .streaming, let sheet = Shortcuts.sheet(shortcutsContext), !sheet.sections.isEmpty else { return }
        setBar(false)
        hideShortcutsReminder()
        shortcuts = sheet
        keepInputs()
    }

    /// Échap, ⌃⌥⌘/, la croix, un toucher à côté, B : la liste se ferme,
    /// le clavier et la manette reviennent à l'ordinateur.
    func closeShortcuts() {
        guard shortcuts != nil else { return }
        shortcuts = nil
        keepInputs()
    }

    /// ⌃⌥⌘ + touche au clavier de l'iPad : ce que font les tuiles et les
    /// boutons de la barre ; Échap, liste ouverte, la ferme.
    private func keyShortcut(_ key: String) {
        if key == "escape" {
            // Échap, d'un pas : la liste, le panneau, puis le tiroir. Les réglages ont le leur.
            if covered { return }
            if shortcuts != nil { return closeShortcuts() }
            if panel != nil { panel = nil } else { setBar(false) }
            return
        }
        if key == String(Shortcuts.listKey) { return toggleShortcuts() }
        guard phase == .streaming else { return }
        if shortcuts != nil { closeShortcuts() }
        switch key {
        case "p":
            togglePenMode()
            show(notice: host.settings.pen.notice, for: 2)
        case "c": toggleCamera()
        case "d": act(.end)
        case "r": if recordingShown { toggleRecording() }
        case "s": barOpen && panel == .state ? setBar(false) : openPanel(.state)
        case "v": if micShown { toggleMicrophone() }
        default: break
        }
    }

    // MARK: - Manette à l'écran

    /// Bouton de la barre : la manette s'affiche (et se branche sur
    /// l'ordinateur) ou se retire (et se débranche) ; retenu pour cet ordinateur.
    func toggleScreenPad() {
        let on = !host.settings.screenPad
        commit { $0.settings.screenPad = on }
        showScreenPad(host.settings.screenPad)
    }

    private func showScreenPad(_ on: Bool) {
        screenPad = on
        // La manette à l'écran se tient à deux mains : l'iPhone se couche.
        Orientation.lockLandscape(on)
        streamView.touchAsMouse = !on
        GamepadBridge.shared.setScreenPad(on, name: ScreenPadText.name)
    }

    /// Le petit bouton de la manette : Complète ou Simple, retenu pour cet
    /// ordinateur. La manette reste branchée, à la même place.
    func toggleScreenPadLayout() {
        let layout: ScreenPadLayout = host.settings.screenPadLayout == .full ? .simple : .full
        commit { $0.settings.screenPadLayout = layout }
    }

    /// Pavé tactile ou toucher direct.
    func setDirectTouch(_ on: Bool) {
        prefs.directTouch = on
        streamView.directTouch = on
    }

    var directTouch: Bool { prefs.directTouch }

    /// Sans écran virtuel : afficher un autre écran de l'ordinateur.
    var canPickScreen: Bool { !virtualDisplay && screens.count > 1 }

    func showScreen(_ id: UInt32) {
        guard id != shownDisplay else { return }
        engine?.pickDisplay(id)
    }

    // MARK: - Clavier et touches

    func toggleKeyboard() {
        keyboardWaiting?.cancel()
        keyboardShown.toggle()
        if keyboardShown {
            // Ouvert à la main : le clavier de toujours, que l'ordinateur ne referme pas.
            useKeys(.text, auto: false)
            engine?.keyboardByHand(true)
            setBar(false)
            streamView.showKeyboard()
        } else {
            keyboardFolded()
            engine?.keyboardByHand(false)
            streamView.hideKeyboard()
        }
    }

    private func useKeys(_ keys: KeyboardKeys, auto: Bool) {
        keyboardAuto = auto
        streamView.keys = keys
    }

    /// L'ordinateur a un champ de texte que la personne vient de toucher, ou
    /// l'a quitté (nil) : le clavier de l'écran suit. Pas par-dessus la
    /// manette à l'écran, la barre ou une feuille, ni sans le droit de taper ;
    /// pendant l'arrivée de l'image, il attend qu'elle soit là.
    private func autoKeyboard(_ keys: KeyboardKeys?) {
        keyboardWaiting?.cancel()
        guard let keys else {
            if keyboardShown, keyboardAuto {
                // Refermé par l'ordinateur, pas par la personne : le même
                // toucher peut donner un autre champ juste après.
                keyboardFolded()
                streamView.hideKeyboard()
            }
            return
        }
        if [.preparing, .connecting, .starting].contains(phase.stage) {
            keyboardWaiting = Task { @MainActor [weak self] in
                try? await Task.sleep(for: .milliseconds(200))
                if !Task.isCancelled { self?.autoKeyboard(keys) }
            }
            return
        }
        let busy = barOpen || screenPad || shortcuts != nil || streamView.touchesSuspended
        if !keyboardShown, phase != .streaming || busy || (isGuest && !shareRole.keyboardAndMouse) {
            engine?.keyboardByHand(false)
            return
        }
        useKeys(keys, auto: true)
        guard !keyboardShown else { return }
        keyboardShown = true
        streamView.showKeyboard()
    }

    /// « ABC » sur le pavé du code PIN : un code de Windows peut avoir des lettres.
    func keyboardLetters() {
        if engine?.keyboardLetters() == true { useKeys(.password, auto: true) }
    }

    /// Un clavier physique branché : rien à ouvrir, tant qu'il est là.
    private func followPhysicalKeyboard() {
        engine?.setAutoKeyboard(prefs.autoKeyboard && !Self.keyboardPlugged)
    }

    /// iOS annonce que le clavier de l'écran se replie. Il le fait aussi quand
    /// le clavier change seulement de touches (texte, mot de passe, nombre) :
    /// replié pour de bon, la vue ne le tient plus un instant après.
    func keyboardHiding() {
        DispatchQueue.main.async { [weak self] in
            guard let self, !self.streamView.isFirstResponder || Self.keyboardPlugged else { return }
            self.keyboardHidden()
        }
    }

    /// Replié par sa propre touche, un toucher sur l'image ou le système. Par
    /// l'app, c'est déjà fait.
    private func keyboardHidden() {
        guard keyboardShown else { return }
        keyboardFolded()
        engine?.keyboardByHand(false)
    }

    /// Les touches collantes (Ctrl, Alt, ⊞) ne restent pas enfoncées sur
    /// l'ordinateur.
    private func keyboardFolded() {
        keyboardShown = false
        useKeys(.text, auto: false)
        streamView.releaseStickyModifiers()
    }

    func tap(_ usage: UInt16) { streamView.tap(usage: usage) }
    func toggleSticky(_ usage: UInt16) { streamView.toggleSticky(usage) }
    func chord(_ modifiers: [UInt16], _ usage: UInt16) { streamView.chord(modifiers, usage) }

    #if DEBUG
    enum Demo { case connecting, restarting, image, bar }

    /// Démonstration (simulateur), sans ordinateur : l'écran de connexion
    /// arrêté à son étape « Connexion » (ou au redémarrage de la Station,
    /// dernier recours), ou le passage puis l'image (une mire) seule, ou avec
    /// la barre ouverte.
    func demo(_ what: Demo) {
        phase = .preparing
        // KyberNow Share : le partage et le prêt se jouent ici, sans Station.
        share.demo = true
        lend.demo = true
        configureView()
        stage?.sessionBegins()
        if let near { stage?.byEdge(near.place, in: windowSize) }
        streamMode = (2622, 1206, 120)
        streamView.startTestPattern()
        // HDR : l'écran de démonstration (`-hdrScreen YES` au simulateur), et un écran en HDR dès l'image.
        screenHDR = HDRDisplay.isHDR(imageScreen)
        sessionHDR = hdrOn
        guard what != .connecting, what != .restarting else {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.8) { [weak self] in
                self?.phase = .connecting
                if what == .restarting { self?.stationRestarting = true }
                // `-demoFailure silent|asleep|picture|stopped` : l'échec, deux secondes après.
                if let f = UserDefaults.standard.string(forKey: "demoFailure") {
                    DispatchQueue.main.asyncAfter(deadline: .now() + 2) { self?.fail(f == "stopped" ? "la Station ne répond plus" : String(localized: "la Station ne répond pas")) }
                }
            }
            return
        }
        externalWatch = ExternalDisplay.shared.$scene.sink { [weak self] scene in
            DispatchQueue.main.async { self?.useExternal(scene != nil, adapt: true) }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) { [weak self] in self?.phase = .starting }
        // `-demoSlowImage 6` : la première image se fait attendre.
        DispatchQueue.main.asyncAfter(deadline: .now() + max(1.6, UserDefaults.standard.double(forKey: "demoSlowImage"))) { [weak self] in
            guard let self, self.phase != .ending, self.phase != .ended else { return }
            self.revealedAt = Date()
            self.phase = .streaming
            self.revealed()
            self.startedAt = Date().addingTimeInterval(-12 * 60)
            self.modeLabel = "2622 × 1206 · 120 Hz"
            // `-demoPyroWave wifi|relay` : l'image en PyroWave choisi à la main, en Wi-Fi ou par le relais
            // (bandeau du début, puce de la barre, « Images perdues » des statistiques).
            let pyrowave = UserDefaults.standard.string(forKey: "demoPyroWave")
            if let pyrowave {
                self.demoLink = pyrowave == "relay" ? .relay : .wifi
                if pyrowave == "relay" { self.path = RouteInfo(transport: .relay, relay: Relay.defaultServer, rttClient: 24, rttStation: 11) }
                self.host.settings.codec = .pyrowave
                self.receivedCodec = .pyrowave
            }
            for i in 0..<30 {
                var s = VideoStats()
                s.latencyMs = 8.4 + Double(i % 7) * 0.4
                s.fps = 120
                s.mbps = pyrowave == nil ? 46 : 290
                s.target = pyrowave == nil ? TargetBitrate(bitrate: 60_000_000, profile: 60_000_000, reason: 0)
                    : TargetBitrate(bitrate: 320_000_000, profile: 320_000_000, reason: 3)
                s.format = "4:2:0 8 bits"
                s.width = 2622
                s.height = 1206
                if pyrowave != nil, i % 9 == 4 { s.lostFrames = 2 }
                // `-demoLowered YES` : la définition ramenée (bandeau, ligne des statistiques).
                if pyrowave != nil, UserDefaults.standard.bool(forKey: "demoLowered") {
                    s.lowered = LoweredMode(width: 1920, height: 880, refresh: 60, mbps: 300)
                }
                self.received(s)
            }
            if pyrowave != nil, UserDefaults.standard.bool(forKey: "demoLowered") {
                self.loweredText = PyroWaveRules.loweredText(width: 1920, height: 880, refresh: 60, mbps: 300)
            }
            // `-demoStrained YES` : le bandeau du réseau qui sature à la place de celui du début.
            if pyrowave != nil { self.showPyroWaveBanner(strained: UserDefaults.standard.bool(forKey: "demoStrained")) }
            self.demoEverything()
            // `-demoStats YES` : les statistiques ouvertes.
            if UserDefaults.standard.bool(forKey: "demoStats") {
                DispatchQueue.main.asyncAfter(deadline: .now() + 2) { self.openPanel(.state) }
            }
            if what == .bar { DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { self.setBar(true) } }
            if UserDefaults.standard.bool(forKey: "demoKeyboard") {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) { self.toggleKeyboard() }
            }
            // `-demoShare YES` : le partage ouvert, quatre invités, le panneau de l'hôte.
            if UserDefaults.standard.bool(forKey: "demoShare") {
                Task {
                    await self.share.openIfNeeded()
                    // Léa et Sam reçoivent une image à part (leur qualité se voit) ; Hugo suit l'hôte ; Zoé : rien de su.
                    self.share.demoAddGuest(name: "Léa", app: "ios", role: .player, image: ShareImage.demo("1080p60", 1920, 1080, 60, follows: false))
                    self.share.demoAddGuest(name: "Hugo", app: "tvos", image: ShareImage.demo("host", 2560, 1440, 120, follows: true))
                    self.share.demoAddGuest(name: "Sam", app: "web", role: .playerKbm, image: ShareImage.demo("720p30", 1280, 720, 30, follows: false))
                    self.share.demoAddGuest(name: "Zoé", app: "mac", role: .kbm, image: ShareImage.demo("auto"))
                    self.sharingTab = .share; self.openPanel(.share)
                }
            }
            // `-demoLend YES` : le panneau « Prêter l'ordinateur… » ouvert ; `-demoLendRequest Léa` :
            // une demande d'emprunt arrive (capsule, puis panneau) ; `-demoLendCode YES` : un code créé.
            if UserDefaults.standard.bool(forKey: "demoLend") || UserDefaults.standard.string(forKey: "demoLendRequest") != nil {
                Task {
                    if UserDefaults.standard.bool(forKey: "demoLendCode") { await self.lend.createCode() }
                    if let name = UserDefaults.standard.string(forKey: "demoLendRequest") {
                        self.demoLendRequest(name: name)
                    }
                    if UserDefaults.standard.bool(forKey: "demoLend") { self.sharingTab = .lend; self.openPanel(.share) }
                }
            }
            // `-demoRelay YES` : la session passe par le relais (puce « Par le relais », ligne « Chemin »).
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
                    if UserDefaults.standard.bool(forKey: "demoSheetClosed") == false { self.sharingTab = .share; self.openPanel(.share) }
                }
            }
            // `-demoRole spectator|player|kbm|player_kbm` : séance d'invité (`-screen guest`), les droits d'abord ;
            // `-demoRoleThen spectator|player|kbm|player_kbm|end-stopped|end-removed` : ce que l'hôte fait 6 s plus tard.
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

    /// `-demoMenu all` (avec `-screen bar`, ou un invité, un emprunt) : tout ce que la barre peut montrer à
    /// la fois (caméra, micro, stylet, enregistrement, écrans de l'ordinateur, Auto sur un autre réseau,
    /// définition à remettre) ; `recording` : l'enregistrement en cours ; `restored` : en plus, l'avis de
    /// la définition à remettre.
    private func demoEverything() {
        guard let all = UserDefaults.standard.string(forKey: "demoMenu") else { return }
        let english = Locale.preferredLanguages.first?.hasPrefix("en") == true
        cameraOffered = true
        cameraState = .sending
        micUI.set(true)
        _ = micUI.changed(.on, computer: host.name)
        refreshMic()
        var stylus = PenView()
        stylus.shown = true
        stylus.title = english ? "Pen" : "Stylet"
        stylus.label = english ? "Pressure" : "Pression"
        pen = stylus
        // Les textes du cœur, sans Station.
        let texts = english
            ? #"{"record":"Record","pill":"Recording · {time}","stop":"Stop recording","on_computer":"On the computer","guest_pill":"Recording","guest_tooltip":"Matthieu is recording the session.","disabled":""}"#
            : #"{"record":"Enregistrer","pill":"Enregistrement · {time}","stop":"Arrêter l'enregistrement","on_computer":"Sur l'ordinateur","guest_pill":"Enregistrement","guest_tooltip":"Matthieu enregistre la session.","disabled":""}"#
        recording = RecordingState(json: #"{"available":true,"allowed":true,"active":\#(all == "recording"),"elapsed":134,"texts":\#(texts)}"#)
        guard !isVisitor else { return }
        autoOtherNetwork = true
        modeRestoreOffer = String(localized: "Remettre \(LinkFormat.dims(2560, 1440))")
        virtualDisplay = false
        if all == "restored" { show(notice: String(localized: "L'ordinateur est passé en \(LinkFormat.dims(3840, 2160))")) }
    }

    /// Démonstration : la session d'un invité (sans Station), au rôle demandé.
    /// Démonstration : regarder un ordinateur du compte, deux écrans dans « Écran ».
    func demoWatch() {
        let screens = [ShareWatchScreen(demoID: 1, label: "Écran 1 — 3840 × 2160"), ShareWatchScreen(demoID: 2, label: "Écran 2 — 2560 × 1440")]
        guest = ShareFound(demoComputer: host.name, host: host.name, role: .spectator, watch: ShareWatch(demoScreens: screens))
        demoGuest(role: .spectator)
    }

    func demoGuest(role: ShareRole) {
        shareRole = role
        // La qualité reçue dans la barre : une image à part en 1080p · 60 Hz.
        shareImage = ShareImage.demo("1080p60", 1920, 1080, 60, follows: false)
        demo(.bar)
    }

    /// Démonstration : la session d'emprunt (sans Station) : `waiting`
    /// (« En attente de {hôte}… »), sinon en image, le prêt jusqu'à `until` ;
    /// `-demoBorrowThen notice|taken_back|time_up|slot_end|lost` : ce qui arrive 5 s plus tard.
    func demoBorrow(waiting: Bool, until: Date?) {
        let host = borrowSource?.hostHint.nonEmpty ?? "Matthieu"
        if waiting {
            phase = .preparing
            configureView()
            stage?.sessionBegins()
            borrowFlow?.demo(nil, waiting: host)
            return
        }
        loan = LendLoan(demoComputer: "PC-SALON", host: host, until: until)
        demo(.bar)
        if let then = UserDefaults.standard.string(forKey: "demoBorrowThen") {
            DispatchQueue.main.asyncAfter(deadline: .now() + 5) { self.demoLend(then) }
        }
    }

    #endif

    // MARK: - Fin

    /// Fin de session : le cœur rend la main à Admin (écrans et son de
    /// l'ordinateur rétablis, latence donnée à ses appareils).
    override func end() {
        guard phase != .ending && phase != .ended else { return }
        // « Annuler » pendant la préparation ou l'attente de l'hôte : la demande est retirée.
        if loan == nil { borrowFlow?.cancel() }
        GamepadBridge.shared.onMenuRequest = nil
        streamView.hideKeyboard()
        // Dernière image et statistiques (rien pour un visiteur).
        let last = engine?.snapshot(maxWidth: 1600)
        let area = videoArea, entered = revealedAt != nil
        recordEnd(last: last, hdr: sessionHDR)
        barOpen = false
        shortcuts = nil
        phase = .ending
        steps.stop()
        // L'image rentre dans le bloc, qui reprend sa place à l'accueil ; annulée avant elle, l'accueil revient tout de suite.
        if entered {
            stage?.leave(video: area, last: last) { [weak self] in self?.finish() }
        } else {
            stage?.cancel()
            finish()
        }
        tearDown()
    }

    /// Fin de session : l'écran externe retrouve son image d'attente.
    private func leaveExternal() {
        externalWatch = nil
        guard external else { return }
        external = false
        streamView.showImage(in: nil)
        ExternalDisplay.shared.showingImage(false)
    }

    override func finish() {
        guard phase != .ended else { return }
        loanWatch.stop()
        phase = .ended
        if !isVisitor { store.setSessionViaRelay(host, false) }
        // L'emprunt pas encore abouti : la demande est retirée chez l'hôte.
        borrowFlow?.cancel()
        onFinish(self)
    }

    override func requestKnocks(_ id: String) { UISounds.shared.play(.knock, id: id) }
    override func recordingBegins() { UISounds.shared.play(.clap) }
    override func onStopped() { AppModel.shared?.show(Ecran.link("start.sessionStopped.theSessionStopped")) }

    /// La réponse donnée ici à une demande de prêt : accepter ferme la session, parfois avant que la réponse ne revienne.
    func answerLoan(_ q: LendRequest, _ yes: Bool) {
        lendAccepted = yes
        Task { if await lend.answer(q, accept: yes) != nil { lendAccepted = false } }
    }

    /// La Station a fermé la session sans dire pourquoi. Un prêt qui commence ? On le lui demande, comme sur
    /// Mac, et l'accueil dit à qui l'ordinateur est prêté ; sinon, un autre appareil a pris la main.
    override func closedElsewhere() {
        guard !askingLoan else { return }
        guard !isVisitor, store.status[host.id]?.info?.lend?.available != false, let console = store.console(for: host) else { return takenOver() }
        let expected = LendRules.expected(lend.view, accepted: lendAccepted)
        lendAccepted = false
        askingLoan = true
        Task {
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
            guard let view else { return takenOver() }
            store.setLend(view, for: host.id)
            end()
        }
    }

    /// Jamais un retour muet à l'accueil : ce qui a pu se passer, et de quoi reprendre.
    private func takenOver() { fail(Ecran.session("openElsewhere.anotherDeviceTookOverOr")) }

    override func fail(_ message: String) {
        KyberLog.app.error("session : \(message, privacy: .public)")
        GamepadBridge.shared.onMenuRequest = nil
        // Une session vraiment commencée garde sa dernière image, même finie par une panne.
        if revealedAt != nil {
            let last = engine?.snapshot(maxWidth: 1600)
            if isBorrower { farewell = last }
            recordEnd(last: last, hdr: sessionHDR)
        }
        tearDown()
        barOpen = false
        shortcuts = nil
        phase = .failed(message)
        showProblem(message)
    }

    /// Un échec refermé : l'accueil reprend la place.
    func dismissFailure() {
        stage?.cancel()
        finish()
    }

    /// Ce que `end()` et `fail()` défont tous les deux : écran externe, entrées,
    /// moteur, observateurs, et la rangée du clavier (qui tient ce contrôleur :
    /// sans la lâcher, chaque session restait en mémoire).
    private func tearDown() {
        dialogShown(false)
        idleCleared()
        idleTouch?.remove()
        idleTouch = nil
        hideShortcutsReminder()
        shortcutsWatch.forEach(NotificationCenter.default.removeObserver)
        shortcutsWatch = []
        streamView.keyboardKeptByApp = false
        leaveExternal()
        streamView.detach()
        streamView.keyboardAccessory = nil
        streamView.pinPad = nil
        keyboardShown = false
        Orientation.lockLandscape(false)
        engine?.stop()
        observers.forEach(NotificationCenter.default.removeObserver)
        observers = []
        padsWatch = nil
        signalsWatch = nil
        signalsClock?.invalidate()
        signalsClock = nil
        GamepadBridge.shared.onCapturedPress = nil
        deck.clear()
    }
}
