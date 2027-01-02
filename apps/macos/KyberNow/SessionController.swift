// Une session avec un ordinateur, vue de l'interface : la fenêtre (plein
// écran, passage, composition), la barre au survol, la manette qui la
// pilote, les capsules, les mesures. Le déroulé lui-même (préparation par la
// console, connexion à Kyber, choix de l'écran, relances, reconnexions,
// signal de vie, fin vérifiée) est dans le cœur Rust, par `SessionEngine`
// (docs/coeur-apple.md) : le contrôleur lui donne les réglages et la vue,
// et traduit ses états, ses avis et ses mesures pour SwiftUI.
//
// Chaque session a sa fenêtre (docs/plusieurs-ordinateurs.md). La première
// s'ouvre à la place de l'accueil : le passage (Passage.swift) ouvre
// l'accueil photographié en deux sur l'image, la fenêtre passe en plein écran
// (ou prend tous les écrans), et les moitiés se referment à la fin. Chaque
// session suivante s'ouvre dans une fenêtre titrée du nom de l'ordinateur, par-
// dessus, sur l'écran de la fenêtre active, avec un seul écran (« Cet écran »,
// à la taille de la fenêtre) ; écrans, cadre et mode viennent du cœur
// (`SessionEngine.screensForExtraSession`, `extraSessionWindow`). Avec
// plusieurs écrans (docs/multi-ecrans.md), chaque autre écran de ce Mac a sa
// fenêtre plein écran (SessionScreens.swift) ; la fenêtre de la session est
// sur l'écran principal, qui montre la connexion ; une seule barre, posée sur
// l'écran où le geste a lieu. Chaque session s'inscrit au registre des
// sessions du cœur, qui la dit active ou non ; le gestionnaire
// (Sessions.swift) lui en donne l'état pour l'interface (`focusChanged`).

import AppKit
import Combine
import GameController
import KyberKit
import SwiftUI

@MainActor
final class SessionController: NSObject, ObservableObject {
    enum Phase: Equatable {
        case preparing, connecting, starting, streaming
        case reconnecting(Int)
        case ending
        case ended
        case failed(String)
    }

    /// Vérifications affichées en fin de session.
    struct Closing: Equatable {
        var displayRestored: Bool?
        var audioRestored: Bool?
        var error: String?
        var done = false
    }

    @Published private(set) var phase: Phase = .preparing
    /// Instant où l'image est apparue (gerbe de particules).
    @Published private(set) var revealedAt: Date?
    @Published private(set) var barVisible = false { didSet { if barVisible != oldValue { noteOverlays() } } }
    /// La manette pilote la barre (L1 + R1 + START + SELECT).
    @Published private(set) var padMode = false
    /// Le clavier parcourt la barre ouverte par ⌃⌥⌘B ou ⌃⌥⌘O : Tab, les
    /// flèches, Retour ; Échap le rend à l'ordinateur.
    @Published private(set) var keyMode = false
    /// Tab est sur la pastille : les flèches la déplacent.
    private var buttonChosen = false { didSet { floatingButton?.chosen = buttonChosen } }
    /// Une fenêtre centrale attend une réponse, et la manette la conduit.
    private var dialogPad: DialogPad?
    /// Les commandes à l'écran, quand la manette ou le clavier conduit.
    let deck = KNDeck()
    @Published private(set) var closing = Closing()
    @Published private(set) var host: Host
    @Published private(set) var modeLabel = ""
    /// Mode de l'écran de la session (celui obtenu de l'ordinateur).
    private var streamMode = (width: 0, height: 0, refresh: 0)
    /// Mode demandé à la console (celui de ce Mac) : « Comme cet écran » le
    /// compare à l'écran qui montre la session.
    private var requested: ScreenMode?
    /// La session a un écran virtuel (choix d'écran impossible dans la barre).
    private var virtualDisplay = true
    /// Mesures de l'image (décodage par l'app), une fois par seconde.
    @Published private(set) var stats: VideoStats?
    /// Latences des dernières secondes (courbe de la barre).
    @Published private(set) var latencyHistory: [Double] = []
    /// Mesures des 30 dernières secondes (panneau des mesures).
    @Published private(set) var statsHistory: [VideoStats] = []
    /// Pertes depuis le début de la session.
    @Published private(set) var sessionLosses = (frames: 0, packets: 0)
    /// La liste des raccourcis, ouverte sur l'image (⌃⌥⌘/, bouton de la
    /// barre, menus) : elle garde le clavier et la manette tant qu'elle l'est.
    @Published private(set) var shortcuts: ShortcutSheet?
    /// L'avis « ⌃⌥⌘/ : tous les raccourcis », en bas de l'image, à l'arrivée
    /// de la première image (5 s ; « Rappel à chaque session »).
    @Published private(set) var shortcutsReminder: ShortcutReminder?
    /// Souris en mode jeu en ce moment.
    @Published private(set) var mouseCaptured = false
    /// L'app est au premier plan (le trait de repère de la barre n'a de sens
    /// que là) ; suivi par les notifications d'activation.
    @Published private(set) var appActive = true
    /// Trait de repère allumé dans l'image en ce moment.
    private var markerShown = false
    /// Jeu en plein écran sur l'ordinateur, d'après la veille de la console.
    @Published private(set) var pcGame = false
    @Published private(set) var audioStats: AudioStats?
    /// Dernier recours de la connexion : la Station redémarre (« La Station
    /// redémarre… » à la place des étapes, jusqu'à la phase suivante).
    @Published private(set) var stationRestarting = false
    /// Rappel affiché quelques secondes, sur un événement de la session (jamais à
    /// l'arrivée de l'image, sauf les manettes indisponibles).
    enum Hint: Equatable {
        case mouse, fallback(String), notice(String, KN.Icon = .displays), request(ShareGuest), gamepads(String), arrival(String)
        /// « Le réseau ralentit » : le débit d'avant et celui d'à présent (Mbit/s).
        case weak(Int, Int)
        /// L'avis d'une demande se choisit.
        var takesClick: Bool {
            switch self {
            case .request, .weak: return true
            default: return false
            }
        }
    }
    /// Profil Bureau, écran de l'ordinateur passé à un autre mode : « Remettre
    /// 3840 × 2160 » dans la barre (le cœur le propose et le retire).
    @Published private(set) var modeRestoreOffer: String?
    /// Rappel affiché quelques secondes en haut de l'écran.
    @Published private(set) var hint: Hint? { didSet { if hint != oldValue { noteOverlays() } } }
    private var mouseHintShown = false
    /// « Manettes indisponibles sur cet ordinateur. » déjà dit dans cette session.
    private var gamepadsHintShown = false

    /// Mode d'un écran : définition réelle et fréquence.
    struct ScreenMode: Equatable {
        let width: Int
        let height: Int
        let refresh: Int
    }

    /// « Comme cet écran », écran de ce Mac changé en session (écran externe
    /// branché ou débranché, définition changée) : mode proposé pour l'écran
    /// de l'ordinateur, jamais appliqué sans l'accord de l'utilisateur
    /// (capsule, puis puce dans la barre).
    @Published private(set) var screenOffer: ScreenMode?
    /// Capsule de la proposition, en haut de l'image (quelques secondes).
    @Published private(set) var screenOfferShown = false
    /// Capsule de la proposition, dans le repère de la vue de session : seul
    /// endroit cliquable hors de la barre.
    var screenOfferRect: CGRect = .zero
    /// L'avis d'une demande (« Léa demande à rejoindre. »), dans le repère de la
    /// vue de session : il se choisit, il ouvre le panneau du partage.
    var hintRect: CGRect = .zero
    /// La demande d'emprunt ou le créneau qui attend l'hôte (`SessionLend`), et sa place.
    @Published private var lendAsked: LendRequest?
    var lendAskedRect: CGRect = .zero
    /// L'hôte vient d'accepter : la session se ferme pour l'ami.
    private var lendAccepted = false
    /// La réponse est partie, la Station n'a pas encore répondu.
    @Published private(set) var lendAnswering = false
    private let loanWatch = LoanWatch()
    // « Vous êtes toujours là ? » (Cristal/Inactif.swift)
    @Published var idle: IdleShown?
    /// L'avis d'une autre session, montré ici parce qu'on regarde celle-ci.
    @Published var idleAway: SessionController?
    var idleRect: CGRect = .zero
    var idleTold: UInt64?
    var idleNotified: UInt64?
    // « Comme la fenêtre » (Cristal/SuiviFenetre.swift)
    var follower: WindowFollower?
    /// Ce qui a été annoncé : le plus grand écran branché, et l'échelle du début.
    var followRoom: (width: Int, height: Int, scale: Int)?
    @Published var followShown: FollowShown?
    var followRect: CGRect = .zero
    /// L'heure des avis de « Comme la fenêtre » ; simulée dans les essais.
    let followClock = FollowClock()
    /// Une demande d'invité qui arrive en jeu : ses boutons attendent une demi-seconde.
    let noticeGate = ListGate()
    /// Les demandes du panneau « Partager », la même demi-seconde.
    let sharingGate = ListGate()
    var askingNow: [String] { share.requests.map(\.id) + lend.requests.map(\.id) }
    private(set) lazy var followGate = ListGate { [followClock] in followClock.now() }
    var followHide: Task<Void, Never>?
    @Published var followSize: String?
    var followSizeHide: Task<Void, Never>?
    /// La session s'est fermée faute d'activité : la raison, et « Revenir ».
    private(set) var idleEnded: IdleEnd?
    private var idleMonitor: Any?
    var windowsHidden: Bool { occluded }
    func confirmIdle(_ id: UInt64) { engine?.idleWarned(id) }
    func idleStay() { engine?.stay() }
    /// La chaîne d'entrées ne voit ni la barre et ses panneaux, ni ce que fait
    /// quelqu'un qui regarde sans jouer.
    private func watchPresence() {
        guard idleMonitor == nil else { return }
        idleMonitor = NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .leftMouseDown, .rightMouseDown, .otherMouseDown, .scrollWheel]) { [weak self] event in
            guard let self, isGuest || barVisible || panel != nil || idle != nil, let w = event.window, owns(w), event.type != .keyDown || !event.isARepeat else { return event }
            // Un clic sur l'avis choisit son bouton.
            if idle != nil, event.type == .leftMouseDown, idleRect.contains(CGPoint(x: event.locationInWindow.x, y: (w.contentView?.bounds.height ?? 0) - event.locationInWindow.y)) { return event }
            if idle != nil { stay() } else { engine?.stay() }
            return event
        }
    }
    private var askingLoan = false
    /// Le bandeau de PyroWave (« Passer en HEVC », croix), dans le repère de
    /// la vue de session : il prend les clics.
    var pyrowaveBannerRect: CGRect = .zero
    private var screenObservers: [NSObjectProtocol] = []
    private var activeObservers: [NSObjectProtocol] = []
    private var screenCheck: Task<Void, Never>?
    private var screenOfferHide: Task<Void, Never>?
    /// Plein écran recalé sur l'écran restant, en cours.
    private var refitting = false
    /// Mode demandé avant une adaptation, à reprendre si elle est refusée.
    private var requestedBeforeAdapt: ScreenMode?

    /// La session s'est arrêtée sans « Se déconnecter » : Admin ou un autre
    /// appareil y a mis fin, ou une erreur (`endError`). Dit par une
    /// notification quand l'app n'est pas au premier plan.
    private(set) var endedByComputer = false
    private(set) var endError: String?
    /// Appelé une fois la session finie dans le cœur (`ended`) : Admin a dit la remise en état.
    var onEnded: ((SessionController) -> Void)?
    /// La session est finie dans le cœur (`onEnded` est passé).
    private(set) var coreEnded = false

    /// Où s'ouvre la fenêtre de la session (docs/plusieurs-ordinateurs.md).
    enum Opening {
        /// La première session : à la place de l'accueil (photographié pour le
        /// passage s'il est à l'écran), puis plein écran ou tous les écrans,
        /// selon les réglages de l'ordinateur.
        case first(home: NSWindow?)
        /// Une session de plus : une fenêtre sur l'écran de `anchor` (la
        /// fenêtre active), centrée, aux deux tiers de l'écran en 16:9, avec un
        /// seul écran à la taille de la fenêtre, comme toute session fenêtrée.
        case next(anchor: NSWindow?)
    }

    let opening: Opening
    var isFirst: Bool {
        if case .first = opening { return true }
        return false
    }

    // MARK: KyberNow Share

    /// KyberNow Share, session d'invité : la Station qui a accepté le code.
    /// Un invité n'a ni compte, ni profil, ni écran virtuel ; son ordinateur
    /// n'est pas dans la liste de cet appareil (`host` n'est qu'un nom et une
    /// adresse), rien n'est gardé après le partage (docs/kybernow-share.md).
    @Published private(set) var guest: ShareFound?
    /// Regarder un ordinateur du compte (droit `view`, docs/comptes.md) :
    /// l'ordinateur de l'accueil ; la personne entre au départ de la session
    /// (`AccountStore.watch`), puis la session est celle d'un invité.
    let watchHost: Host?
    var isWatching: Bool { watchHost != nil }
    var isGuest: Bool { guest != nil || watchHost != nil }
    /// Le rôle de l'invité (« Spectateur », « Joueur »), changé par l'hôte en cours de partage.
    @Published private(set) var shareRole: ShareRole = .spectator
    /// La « Qualité de l'image » de l'invité (celle demandée, changée dans la
    /// barre) et l'image qu'il reçoit (`on_share_image`) ; la barre montre
    /// « 1080p · 60 Hz » quand le cœur sait la dire (`shareImageLabel`).
    @Published private(set) var shareQuality: ShareQuality = .auto
    @Published private(set) var shareImage: ShareImage?
    /// La qualité reçue dans la barre, ou la qualité choisie tant que la taille n'est pas sue.
    var shareImageLabel: String { GuestQuality.barLabel(image: shareImage, quality: shareQuality) }
    /// La raison de la fin de la session d'invité par le partage (« {hôte} a
    /// arrêté le partage. ») : elle reste à l'écran, jamais « Reprendre la main ».
    @Published private(set) var shareEndText: String?
    /// Arrêté par l'hôte, ou cet invité retiré ; nil : l'entrée elle-même a échoué.
    private var shareEndKind: ShareEnd?
    /// Le partage de cette session d'hôte (« Partager » dans la barre) :
    /// propre à chaque session, comme la barre qui le montre.
    let share: ShareHostModel

    /// Par où passe la session (docs/relais.md) : direct sur le réseau, ou par le
    /// relais hors de chez soi (puce « Par le relais » dans la barre, ligne
    /// « Chemin » des statistiques). Donné par le cœur, au départ puis quand il change.
    @Published private(set) var path = RouteInfo.direct
    /// La connexion directe hors de chez soi ; nil sur le réseau, ou avec une Station d'avant.
    @Published private(set) var directPath: DirectPath?

    // MARK: Prêt de l'ordinateur

    /// Session d'emprunt (docs/pret.md) : d'où vient l'emprunt (la Station, le
    /// code ou le compte, le prénom), gardé pour « Revenir ». Comme un invité,
    /// un ami ne change rien sur l'ordinateur et ne garde rien sur cet appareil ;
    /// il a le clavier, la souris et les manettes, sans presse-papiers.
    let borrowSource: BorrowSource?
    var isBorrower: Bool { borrowSource != nil }
    /// Un invité ou un ami qui emprunte : ni profil, ni réglages, ni dernière image.
    var isVisitor: Bool { isGuest || isBorrower || near != nil }
    /// Ce Mac est un écran de plus de l'ordinateur (docs/ecran-en-plus.md).
    let near: NearOpened?
    /// Chaque geste sur l'image fait revenir « Arrêter ».
    @Published var stirred = 0
    var lastStir = 0.0
    /// « Ajouter un écran » a pris la place du panneau de l'ordinateur.
    @Published var addingDisplay = false
    @Published var addPlace = NearPlace.right
    /// Le même panneau, pour « Continuer sur… ».
    @Published var continuing = false
    /// La session d'un autre appareil vient ici (docs/envoyer.md) ; puis c'est une session ordinaire.
    var passage: NearOpened?
    /// Elle continue sur cet appareil.
    private(set) var moved: NearWho?
    /// Partie, il ne reste que sa page : l'appareil peut de nouveau recevoir.
    var hasLeft: Bool { if moved != nil, case .failed = phase { true } else { false } }
    /// Elle n'est pas venue : pourquoi.
    private var notPassed: String?
    @Published private(set) var withdrawing = false
    /// Une demande est partie d'ici : son échec se dit.
    @Published var asking = false
    /// L'emprunt avant la session : « Préparation de l'ordinateur », « En attente de {hôte}… ».
    let borrowFlow: BorrowFlow?
    /// Les vues lisent `borrowFlow.state` à travers la session : chaque
    /// changement de l'emprunt (« En attente de {hôte}… ») les redessine.
    private var borrowWatch: AnyCancellable?
    /// Le prêt obtenu : la fin prévue (« Encore 1 h 20 ») et {hôte}.
    @Published private(set) var loan: LendLoan?
    /// Le préavis de 2 minutes en cours (le temps restant le suit).
    @Published private(set) var lendNotice: LendNotice?
    /// La fin par le prêt (« {hôte} a repris l'ordinateur. ») ou un refus de
    /// l'emprunt : elle reste à l'écran, avec « Fermer ».
    @Published private(set) var lendEndText: String?
    /// L'ami a demandé « Rendre l'ordinateur » : la fin est voulue.
    private var givingBack = false
    /// {hôte} des textes du prêt.
    var lendHost: String { loan?.host ?? borrowFlow?.host.nonEmpty ?? borrowSource?.hostHint.nonEmpty ?? host.name }
    /// La session d'emprunt s'est coupée sans fin du prêt (réseau perdu) : l'ami
    /// peut revenir pendant 15 minutes (« Revenir »).
    var canComeBack: Bool { isBorrower && loan != nil && lendEndText == nil && !givingBack }
    /// Le prêt de cet ordinateur, depuis la session de l'hôte (« Prêter l'ordinateur… »).
    let lend: LendHostModel

    // MARK: Enregistrement de la session

    /// L'enregistrement, d'après le dernier signe de vie (docs/enregistrement.md) :
    /// nil tant que la Station n'en a rien dit (Station qui n'enregistre pas :
    /// ni bouton, ni pastille). Hôte comme invité ; l'ami qui emprunte n'a rien.
    @Published private(set) var recording: RecordingState?
    /// Une demande « lancer » ou « arrêter » attend la réponse d'Admin.
    @Published private(set) var recordingBusy = false

    /// Le titre de la session : le nom de l'ordinateur, « Invité sur {nom} »,
    /// ou « Ordinateur de {hôte} ».
    var title: String {
        if isBorrower { return LendText.computerOf(lendHost) }
        if let watchHost { return Share.watchTitle(watchHost.name) }
        return guest.map { ShareText.guestOn($0.computer) } ?? host.name
    }

    /// Regarder : « Écran » dans la barre (plusieurs écrans qu'on peut changer).
    var watchScreens: [ShareWatchScreen] {
        guard let watch = guest?.watch, watch.menu else { return [] }
        return watch.screens
    }

    /// Regarder : l'écran regardé, à cocher dans « Écran ».
    var watchDisplay: UInt32 {
        let shown = engine?.watchDisplay ?? 0
        return shown != 0 ? shown : guest?.watch?.display ?? 0
    }

    /// Regarder : un autre écran ; la session se reconnecte dessus.
    func watchScreen(_ id: UInt32) {
        guard isWatching, isLive, phase != .ending, id != watchDisplay else { return }
        engine?.watchScreen(id)
        objectWillChange.send()
    }

    /// « Partager » avec cet ordinateur : disponible, ou inactif avec la raison
    /// (d'après ce que la Station dit d'elle-même, relu à chaque sondage).
    var shareAvailability: ShareAvailability { share.availability }

    /// Session active : sa fenêtre est (ou a été la dernière) au premier
    /// plan. Elle seule reçoit le clavier, la souris, les manettes, le
    /// presse-papiers et le son (le registre du cœur s'en charge) ; lu dans le
    /// registre par le gestionnaire (`focusChanged`), pour l'interface.
    @Published private(set) var focusActive = true
    /// Ancien dessin, en plein écran sur un écran à cadence variable : au-dessus de la vidéo, rien ne
    /// change tout seul. Une vue SwiftUI qui change là a bloqué un écran (docs/surimpressions-mac.md).
    @Published private(set) var stillOnVideo = false
    private var heldLosses = (frames: 0, packets: 0)
    /// « Garder le son » : la session reste audible même quand elle n'est
    /// pas active ; éteint au départ, pour cette session (registre du cœur).
    @Published private(set) var keepSound = false
    /// La fenêtre d'une session de plus, donnée par le cœur (`start`).
    private(set) var extraWindow: SessionEngine.ExtraWindow?
    /// La session s'est terminée par la fermeture de sa fenêtre (bouton rouge,
    /// ⌘W) : la dernière ne ramène pas l'accueil, l'app reste dans l'icône.
    private(set) var closedByWindow = false
    /// La session du cœur a démarré : sa fin (`onEnded`) viendra.
    var coreStarted: Bool { engine?.hasSession == true }

    /// La session tient encore (ni finie, ni en échec).
    var isLive: Bool {
        switch phase {
        case .ended, .failed: return false
        default: return true
        }
    }

    let store: HostStore
    private let onFinish: (SessionController) -> Void

    private let streamView = StreamView(frame: .zero)
    /// Le bloc de cristal, par-dessus l'image tant que l'on n'y est pas entré.
    private let scene = DiveScene(frame: .zero)
    /// La vidéo a pris toute la place : le bloc est sorti de la composition.
    private var inside = false
    /// La connexion et la fin, telles qu'elles se lisent à côté du bloc (ConnectionStage.swift).
    @Published private(set) var stageKind: HomeLayout.Kind = .alone
    /// Un emprunt refusé, ou fini : sa page, à la place du message d'une session.
    @Published private(set) var lendPage: StagePage?
    /// Par quoi le prêt a fini, et la dernière image vue.
    private var lendEnd: LendEnd?
    private var farewell: CGImage?
    private var askedAt = Date()
    /// L'échec affiché, et quoi faire.
    @Published private(set) var problem: SessionProblem?
    /// Les trois étapes de la connexion (docs/plongee.md, « Les étapes ») : un
    /// objet par connexion ; le trait du bloc les suit tout seul.
    private lazy var steps: CrystalSteps = makeSteps()

    private func makeSteps() -> CrystalSteps {
        let s = CrystalSteps(.computer, block: scene.block, reduced: NSWorkspace.shared.accessibilityDisplayShouldReduceMotion)
        s.onStep = { [weak self] m in
            self?.repaint()
            guard let self, case .steps = self.stagePage else { return }
            Self.announce(ConnectionSteps.spoken(m, first: self.firstStep))
        }
        return s
    }

    /// On attendait l'accord de l'hôte.
    private var awaited = false
    /// L'accord donné, le temps passé à l'attendre ne compte pas : les étapes repartent de zéro.
    private func followHost() {
        let waits = waitsForHost, granted = awaited && !waits
        if waits, !awaited { askedAt = Date() }
        awaited = waits
        guard granted, revealedAt == nil, phase == .preparing else { return }
        // Appelé après coup (`updateCompositing`) : la vue tient encore l'ancien objet.
        objectWillChange.send()
        steps.stop()
        steps = makeSteps()
        steps.at(.preparing)
    }
    private var waitsForHost: Bool { if case .waiting? = borrowFlow?.state { true } else { false } }
    /// Le texte de la connexion s'efface pendant que le bloc s'ouvre.
    @Published private(set) var stageLeaving = false
    /// L'image est rentrée dans le bloc : « Session terminée » peut paraître.
    @Published private(set) var endReady = false
    /// La barre se referme : sa coupe revient avant que la couche ne parte.
    @Published private(set) var barLeaving = false
    /// La Station a redémarré pendant cette connexion.
    private var restartedStation = false
    /// Le thème de l'accueil, repris par la connexion.
    private(set) var stageDark = true
    private(set) var stageHasPicture = false
    private let windowDelegate = SessionWindowDelegate()
    /// Barre, rappels, panneaux (SwiftUI), par-dessus l'image. Retirée de la
    /// composition quand elle n'a rien à montrer : l'image peut aller
    /// directement à l'écran (présentation directe en plein écran).
    private var chrome: ChromeHostingView?
    private var compositing: AnyCancellable?
    /// Le bouton flottant (« Menu de session », docs/link-ui.md), sur l'image
    /// de l'écran principal ; une vue AppKit à part, hors de la couche SwiftUI.
    private var floatingButton: FloatingMenuButton?
    /// La barre s'est ouverte en souris des jeux (raccourci, menu de l'icône,
    /// manette) : la souris redevient celle du bureau le temps de la barre,
    /// mais le bouton flottant reste caché jusqu'à sa fermeture.
    private var barOpenedCaptured = false
    /// Suit le « Menu de session » de l'ordinateur dans le magasin : un
    /// changement dans les réglages ou venu du compte vaut tout de suite.
    private var menuWatch: AnyCancellable?
    /// Le passage (accueil ouvert en deux) sort de la composition une fois ouvert.
    private var sceneHide: Task<Void, Never>?
    private var occluded = false
    /// Délai entre le démarrage du flux et l'apparition : le décodeur et la
    /// synchronisation du son se calent, les premières images irrégulières
    /// restent sous l'écran d'attente.
    private static let revealDelay: TimeInterval = 0.9
    private(set) var window: NSWindow?
    private(set) var engine: SessionEngine?
    var hasEngine: Bool { engine != nil }
    /// La seule session ouverte, dans sa première fenêtre.
    var isAlone: Bool { isFirst && AppModel.shared.sessions.all.allSatisfy { $0 === self } }
    /// Le cœur dit l'image en cours (l'apparition attend `revealDelay`).
    private var engineStreaming = false
    /// Une image de l'ordinateur est décodée ; le flux s'est calé (`reveal`).
    private var pictureSeen = false
    private var settled = false
    /// Minuteurs de la barre au pointeur : l'ouverture (le pointeur reste
    /// contre le bord haut) et la fermeture (le pointeur a quitté la barre).
    private var openBar: Task<Void, Never>?
    private var hideBar: Task<Void, Never>?
    /// Écrans de l'ordinateur, pour le choix dans la barre (sans écran virtuel).
    @Published private(set) var screens: [KyberDisplay] = []

    // MARK: Multi-écrans

    /// La surface de la fenêtre de la session, et celles des autres écrans de
    /// ce Mac pris par la session (leurs fenêtres sont à la session).
    private var mainSurface: ScreenSurface?
    private var extraSurfaces: [ScreenSurface] = []
    /// Les écrans de ce Mac tels qu'ils ont été donnés au cœur (l'index d'un
    /// écran dans cette liste est celui du cœur), et leur description.
    private var deviceScreens: [NSScreen] = []
    private var screensRequest: SessionEngine.DeviceScreens?
    /// Les vues de la session, ensemble pour la règle Auto de la souris.
    private let viewGroup = StreamViewGroup()
    /// Surface qui porte la couche SwiftUI : l'écran principal pendant la
    /// connexion, l'écran du geste quand la barre s'ouvre.
    private var chromeSurface: ScreenSurface?
    /// Minuteur d'ouverture de la barre : sa surface.
    private var openBarSurface: ScreenSurface?
    /// Chemin poussé vers le haut contre le bord, depuis l'arrivée dans la zone.
    private var edgePush: CGFloat = 0
    /// Un clic au bord haut (un onglet de l'ordinateur) : la barre ne s'ouvre
    /// plus avant que le pointeur ait quitté la zone.
    private var barSpent = false
    /// Écrans pris par la session (Statistiques), et écrans attendus (étape
    /// « Préparation des écrans »).
    @Published private(set) var screenCount = 1
    @Published private(set) var expectedScreens = 1
    /// La connexion a repris à sa première étape en session (écrans de ce
    /// Mac ou profil changés) : les étapes reviennent sur l'écran principal.
    @Published private(set) var replanning = false

    /// Plusieurs écrans dans cette session (pris ou attendus).
    var multiScreen: Bool { screenCount > 1 || expectedScreens > 1 || !extraSurfaces.isEmpty }
    /// « Plein écran » n'est proposé qu'avec un écran (barre, menu, raccourci).
    var canToggleFullScreen: Bool { !multiScreen }
    /// Écran affiché en ce moment.
    @Published private(set) var shownDisplay: UInt32?

    // MARK: Caméra de l'appareil (docs/webcam.md)

    /// L'ordinateur propose la caméra (entrée « Caméra » de la barre et du menu).
    @Published private(set) var cameraOffered = false
    @Published private(set) var cameraState: CameraState = .off
    /// Les caméras de ce Mac, relues à chaque ouverture du menu.
    @Published private(set) var cameras: [CameraChoice] = []

    // MARK: HDR (docs/hdr.md)

    /// Les écrans de la session en HDR, au dernier démarrage de l'image
    /// (`onHDR` du cœur), dans l'ordre des écrans pris.
    @Published private(set) var hdrScreens: [Bool] = []
    /// Un écran au moins de la session est en HDR (« HDR » des statistiques).
    var hdrStreaming: Bool { hdrScreens.contains(true) }
    // MARK: Micro (docs/micro.md)

    /// Le micro tel que le cœur le montre (`MicUI` : puce « Micro », infobulle
    /// avec ⌃⌥⌘V, raison d'un refus, menu Session).
    private lazy var micUI = MicUI(on: host.settings.microphone)
    @Published private(set) var mic = MicView()

    /// La puce « Micro » est allumée : le choix de l'ordinateur, sauf refus.
    var micOn: Bool { mic.lit }
    /// Un invité que l'hôte ne laisse pas parler n'a pas la puce (docs/link-ui.md, « Partage »).
    var micShown: Bool { mic.shown }
    /// Le micro part vers l'ordinateur : aucun son de l'interface.
    var sendsMicrophone: Bool { micShown && micOn && mic.reason == nil }
    /// L'image est à l'écran, jusqu'à ce qu'elle se referme.
    var showsPicture: Bool { revealedAt != nil && isLive && phase != .ending }

    private func refreshMic() { mic = micUI.view(shortcut: "⌃⌥⌘V", guest: isGuest) }

    /// ⌃⌥⌘V et le menu Session.
    func toggleMicrophone() {
        switch micUI.tap() {
        case .refused: if let reason = mic.reason { showHint(.notice(reason, .microno), after: 0, for: 5) }
        case .turnOn: setMicrophone(true)
        case .turnOff: setMicrophone(false)
        }
    }

    /// « Micro » de la barre, du menu ou des réglages de l'ordinateur : le
    /// choix est gardé pour l'ordinateur ; l'autorisation du système est
    /// demandée la première fois qu'on l'allume, jamais avant.
    func setMicrophone(_ on: Bool) {
        guard on != host.settings.microphone else { return }
        guard on else { return applyMicrophone(false) }
        // L'ordinateur ne le prend pas : la raison (au clavier ; la puce est inactive).
        if let reason = mic.reason {
            return showHint(.notice(reason, .microno), after: 0, for: 5)
        }
        MicrophoneAccess.request { [weak self] granted in
            guard let self else { return }
            guard granted else {
                self.micUI.denied()
                self.refreshMic()
                return self.showHint(.notice(MicText.permission, .microno), after: 0, for: 6)
            }
            self.applyMicrophone(true)
        }
    }

    private func applyMicrophone(_ on: Bool) {
        if on { UISounds.shared.hush() }
        commit { $0.settings.microphone = on }
        micUI.set(on)
        refreshMic()
        engine?.setMicrophone(on)
    }

    /// Le cœur dit l'état du micro (la capture suit déjà dans `SessionEngine`) ;
    /// l'avis « Micro envoyé à {nom}. » vient quand il le prend.
    private func microphoneChanged(_ state: MicState) {
        let notice = micUI.changed(state, computer: host.name)
        refreshMic()
        if let notice { showHint(.notice(notice, .micro), after: 0, for: 3) }
    }

    /// Réglages de l'app changés (micro choisi, écho et bruit) : la capture reprend avec eux.
    func microphoneSettingsChanged() { engine?.microphoneSettingsChanged() }

    // MARK: Stylet : Pression / Souris (docs/link-ui.md, « Stylet »)

    /// La ligne « Stylet » du menu « Souris », textes du cœur ; relue à
    /// l'ouverture de la barre et de ce menu, et quand une tablette approche.
    @Published private(set) var pen = PenView()

    /// La ligne a sa place : un stylet a servi ou ce Mac a une tablette, et
    /// l'ordinateur reçoit le stylet ; seulement avec le clavier et la souris.
    var penShown: Bool { pen.shown && hasKeyboardAndMouse }

    func refreshPen() {
        let view = engine?.penView(deviceHasPen: PenView.deviceHasPen) ?? PenView()
        if view != pen { pen = view }
    }

    /// Une tablette graphique approche : retenue pour ce Mac, la ligne peut paraître.
    private func penNear() {
        if !PenView.deviceHasPen { PenView.deviceHasPen = true }
        refreshPen()
    }

    /// « Pression » ou « Souris » (barre, réglage de l'ordinateur, ⌃⌥⌘P) :
    /// gardé pour l'ordinateur, appliqué tout de suite.
    func setPenMode(_ mode: PenMode) {
        guard mode != host.settings.pen else { return }
        commit { $0.settings.pen = mode }
        engine?.setPenMode(mode)
        refreshPen()
    }

    /// ⌃⌥⌘P : bascule, avec l'avis bref « Stylet : souris » / « Stylet : pression ».
    func togglePenMode() {
        guard hasKeyboardAndMouse else { return }
        let mode = host.settings.pen.toggled
        setPenMode(mode)
        showHint(.notice(mode.notice, .commandes), after: 0, for: 2)
    }

    /// L'écran de ce Mac qui montre chaque écran de la session est HDR, par
    /// index d'écran de l'appareil (session à un écran : 0, l'écran de la fenêtre).
    @Published private var deviceHDR: [Int: Bool] = [:]

    /// Un écran de la session est sur un écran HDR de ce Mac (avant le
    /// départ : l'écran de la fenêtre).
    var sessionScreenHDR: Bool {
        deviceHDR.isEmpty ? HDRDisplay.isHDR(window?.screen ?? NSScreen.main) : deviceHDR.values.contains(true)
    }

    /// « HDR » de la barre et du menu de l'icône : l'hôte et l'ami qui
    /// emprunte l'ont, jamais un invité du partage (c'est automatique pour lui).
    var hdrState: HDRState {
        guard !isGuest else { return .hidden }
        return host.settings.hdrState(store.status[host.id]?.info, screenHDR: sessionScreenHDR)
    }

    /// « HDR » coché ou non dans la barre ou le menu : le choix est gardé pour
    /// l'ordinateur (sans passer le profil en Personnalisé), le cœur relance
    /// l'image (étape « Premières images »).
    func setHDR(_ on: Bool) {
        guard !isGuest, on != host.settings.hdr else { return }
        commit { $0.settings.hdr = on }
        engine?.setHDR(on)
    }

    /// L'écran de ce Mac sous chaque écran de la session a-t-il changé (HDR
    /// ou non) ? Le cœur fait repasser l'image de cet écran en SDR ou en HDR,
    /// sans message.
    private func updateDeviceHDR() {
        var now: [Int: Bool] = [:]
        var values: [Int: HDRLuminance] = [:]
        func note(_ i: Int, _ screen: NSScreen?) {
            let hdr = HDRDisplay.isHDR(screen)
            now[i] = hdr
            if let l = HDRCalibrationStore.session(.current(screen), hdr: hdr) { values[i] = l }
        }
        if extraSurfaces.isEmpty {
            note(0, window?.screen)
        } else {
            for i in deviceScreens.indices where surface(forDevice: i) != nil { note(i, deviceScreens[i]) }
        }
        guard now != deviceHDR || values != deviceLuminance else { return }
        if engine != nil {
            // Un écran qui gagne ou perd le HDR, ou un autre écran HDR aux valeurs différentes.
            for (i, hdr) in now.sorted(by: { $0.key < $1.key })
            where deviceHDR[i] != nil && (deviceHDR[i] != hdr || deviceLuminance[i] != values[i]) {
                engine?.screenHDRChanged(i, hdr: hdr, luminance: values[i])
            }
        }
        deviceHDR = now
        deviceLuminance = values
    }

    /// Les valeurs HDR de l'écran de ce Mac sous chaque écran de la session (écrans HDR seulement).
    private var deviceLuminance: [Int: HDRLuminance] = [:]

    /// Hauteur de la bande où vit la barre au survol.
    static let barBand: CGFloat = 96
    /// Le pointeur doit rester contre le bord haut de l'image ce temps-là pour
    /// ouvrir la barre : un passage rapide ne l'ouvre pas, ni le temps de viser
    /// un onglet de l'ordinateur et de cliquer (0,25 s jusqu'à la 0.11.10,
    /// signalé le 02/12/2026).
    private static let barOpenDelay: Duration = .milliseconds(600)
    /// Pousser la souris vers le haut contre le bord, de ce chemin (points),
    /// ouvre la barre tout de suite (comme la barre des menus en plein écran).
    private static let barPush: CGFloat = 40
    /// La barre se referme ce temps après que le pointeur l'a quittée.
    private static let barCloseDelay: Duration = .milliseconds(400)
    /// « Contre le bord haut » : à 2 points au plus du haut de l'image.
    private static let barEdge: CGFloat = 2
    /// Marge autour de la barre où le pointeur la tient encore ouverte.
    private static let barMargin: CGFloat = 12
    /// Largeur de la barre avant sa première mesure (zone d'ouverture).
    private static let barEstimatedWidth: CGFloat = 1020
    /// Rectangle de la barre dans la vue de session (origine en haut à
    /// gauche), mesuré par SwiftUI ; gardé quand la barre se ferme, pour que
    /// la zone d'ouverture ait sa largeur réelle.
    var barRect: CGRect = .zero
    /// Un menu de la barre est ouvert : elle reste là tant qu'il l'est, puis
    /// se referme si le pointeur est resté loin d'elle.
    // MARK: Le panneau de la barre

    /// La commande dont le panneau est ouvert ; nil : la barre seule.
    @Published private(set) var panel: SessionBarPart? { didSet {
        guard panel != oldValue else { return }
        barMenuOpen = panel != nil
        // La question fermée sans partir, de quelque façon que ce soit : le prochain départ ne vient plus du bouton rouge.
        if oldValue == .end { leavesByWindow = false }
        noteOverlays()
    } }
    /// Où il se tient : ses clics sont à l'app, un clic ailleurs le referme.
    var panelRect: CGRect = .zero
    /// Le cadre de la commande qui l'ouvre : le front en part.
    var panelCommand: CGRect?
    /// La barre et les panneaux, tracés dans l'image au lieu d'une couche par-dessus.
    private(set) var painter: SurfacePainter?
    /// L'écran n'affichait plus rien pendant la connexion : la fenêtre est sortie du plein écran, et la page le dit.
    @Published private(set) var leftFullScreen = false
    /// Cette session trace dans l'image, de la connexion à la fin : d'office si l'un de ses écrans est à cadence variable.
    @Published private(set) var tracing = false
    /// La page que la vue dessine en ce moment (`StagePageKey`).
    var pageShown = 0 { didSet { if pageShown != oldValue { repaint() } } }
    /// Ce que montre la vue a pu changer ; rien à faire quand elle n'est pas tracée.
    private func repaint() { if tracing { painter?.poke() } }
    @Published var sharingTab: SharingFacts.Tab = .share
    /// « Lien copié. », ou l'adresse à copier à la main.
    @Published var copied: String?
    @Published var figuresPinned = UserDefaults.standard.bool(forKey: "figuresPinned") { didSet { UserDefaults.standard.set(figuresPinned, forKey: "figuresPinned") } }
    /// « Couper le son ici », pour cette session.
    @Published var soundMuted = false { didSet { engine?.muted = soundMuted } }
    /// Ce avec quoi la session a commencé : le changer vaut à la prochaine.
    private(set) var startedAudio: AudioChoice = .auto
    private(set) var startedClipboard = true
    /// Ce que les jeux voient des manettes, dit par le cœur.
    @Published var padReading: PadReading?
    /// La définition demandée ou reçue.
    var mode: (width: Int, height: Int, refresh: Int) { streamMode }

    func openPanel(_ part: SessionBarPart) {
        guard part.hasPanel else { return }
        if !barVisible { setBar(true) }
        copied = nil
        if part == .controls { refreshPen(); readPads() }
        if part == .computer { Task { await store.refreshAll() } }
        if part == .share, sharingTab == .lend { Task { await lend.load() } }
        panel = part
    }

    /// ⌃⌥⌘B : la barre s'ouvre et reste, ou se ferme.
    func toggleBar() {
        guard phase == .streaming else { return }
        setBar(!barVisible)
        if barVisible { enterKeyMode() }
    }

    /// ⌃⌥⌘O : le panneau « Ordinateur », au clavier aussi.
    func toggleComputerPanel() {
        guard phase == .streaming else { return }
        togglePanel(.computer)
        if panel != nil { enterKeyMode() }
    }

    private func enterKeyMode() {
        guard !padMode, !keyMode else { return }
        deck.clear()
        keyMode = true
        barView.window?.makeFirstResponder(barView)
    }

    private func leaveKeyMode() {
        guard keyMode else { return }
        keyMode = false
        buttonChosen = false
    }

    /// La barre a le clavier : rien ne part à l'ordinateur.
    private func keyTaken(_ event: NSEvent) -> Bool {
        guard keyMode, phase == .streaming, barVisible else { return false }
        let arrows: [UInt16: (Double, Double)] = [123: (-1, 0), 124: (1, 0), 125: (0, 1), 126: (0, -1)]
        switch event.keyCode {
        case 53: if !event.isARepeat { _ = escapeWithBar() }
        case 48:
            let back = event.modifierFlags.contains(.shift)
            // Avec la pastille, elle vient après la dernière commande.
            if buttonChosen { buttonChosen = false; deck.enter(last: back) } else if !deck.step(back ? -1 : 1, wraps: barAnchor == nil || panel != nil) {
                deck.leave()
                buttonChosen = true
            }
        case 36, 49, 76:
            guard !event.isARepeat else { break }
            if buttonChosen { setBar(false) } else { deck.press() }
        case let code:
            guard let (dx, dy) = arrows[code] else { break }
            if buttonChosen, let floatingButton {
                Self.announce(floatingButton.step(Int(dx), Int(dy)))
                barAnchor = floatingButton.targetFromTop
            } else { deck.move(dx, dy) }
        }
        return true
    }

    func togglePanel(_ part: SessionBarPart) { panel == part ? closePanel() : openPanel(part) }

    func closePanel() {
        if addingDisplay { setAddingDisplay(false) }
        guard panel != nil else { return }
        panel = nil
        panelRect = .zero
        window?.makeFirstResponder(streamView)
    }

    /// Une session commence sur l'ordinateur dont ce Mac est un écran : le mot se
    /// lit, puis l'image se referme. La Station attend une seconde et demie.
    func withdraw() {
        guard near != nil, !withdrawing else { return }
        withdrawing = true
        holdInputs()
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.1) { [weak self] in self?.end() }
    }

    /// Un écran de plus : rien ne part avant sa première image, ni pendant qu'il se retire (NearRules.swift).
    private func holdInputs() {
        let holds = NearRules.holds(display: near != nil, shown: revealedAt != nil, leaving: withdrawing)
        allViews.forEach { $0.holdsInputs = holds }
    }

    /// L'ordinateur a un écran de plus, ou n'en a plus (Near.swift) : le pointeur
    /// y passe par le bord de ce côté, en plein écran.
    func extraDisplayChanged(_ extra: NearExtra?) {
        engine?.setExtraDisplay(extra?.display)
        streamView.extraSide = extra?.place
    }

    /// Un réglage changé depuis un panneau : gardé, et donné au cœur.
    func edit(live: Bool = true, _ change: @escaping (inout ConnectionSettings) -> Void) {
        guard !isVisitor else { return }
        let before = host.settings
        commit { change(&$0.settings) }
        if host.settings.padView != before.padView { padViewChanged() }
        if host.settings.codec != before.codec { codecOverride = nil }
        // Ici, donc aussi depuis Réglages › Image pendant une session.
        if host.settings.upscaleSettings != before.upscaleSettings {
            applyUpscale(again: host.settings.upscale == true && before.upscale != true)
        }
        guard live else { return }
        engine?.setSettings(engineSettings)
        engine?.setDirect(host.settings.direct)
    }

    /// L'agrandissement : ce que dit le cœur, et s'il s'est coupé tout seul ;
    /// nil : ce Mac ne sait pas le faire.
    var upscaleState: (help: String, cut: Bool)? {
        #if DEBUG
        if let rule = demoUpscale {
            let cut = if case .tooSlow = rule.report()?.state { true } else { false }
            return rule.help(window: false).map { ($0, cut) }
        }
        #endif
        guard let engine, let help = engine.upscaleHelp(window: !isFullScreen) else { return nil }
        if case .tooSlow = engine.upscaleReport?.state { return (help, true) }
        return (help, false)
    }

    /// L'agrandissement et sa netteté : ce Mac seul, l'image ne repart pas.
    /// `again` : la personne le rallume, même sans que le réglage ait changé
    /// (il s'était coupé tout seul).
    func editUpscale(again: Bool = false, _ change: @escaping (inout ConnectionSettings) -> Void) {
        edit(live: false, change)
        if again { applyUpscale(again: true) }
    }

    /// Ce que valent maintenant les réglages, choix de la personne ou valeur
    /// d'office du profil : la même image, redessinée sur place.
    private func applyUpscale(again: Bool = false) {
        #if DEBUG
        demoUpscale?.set(host.settings.upscaleSettings)
        if again { demoUpscale?.retry() }
        #endif
        engine?.setUpscale(host.settings.upscaleSettings, again: again)
    }

    /// « Manette vue par les jeux » : tout de suite, la manette se reconnecte un instant.
    private func padViewChanged() {
        givePadView(host.settings.padView.rawValue)
        if isLive, GCController.controllers().contains(where: { $0.extendedGamepad != nil }) {
            showHint(.notice(Ecran.session("gamepadView.theControllerReconnectsForA"), .pad), after: 0, for: 3)
        }
        // L'ordinateur répond une fois la manette revenue.
        DispatchQueue.main.asyncAfter(deadline: .now() + 1) { [weak self] in self?.readPads() }
    }
    private func givePadView(_ view: String) {
        #if DEBUG
        trialPadViews.append(view)
        #endif
        engine?.setPadView(view)
    }
    #if DEBUG
    /// Essai : les choix donnés au moteur, dans l'ordre (tests/session-bar).
    private(set) var trialPadViews: [String] = []
    #endif
    /// Celui du départ. Un invité ou un ami ne règle rien chez l'hôte : « Auto ».
    var startPadView: PadView { isVisitor ? .auto : host.settings.padView }

    /// Ce que les jeux voient des manettes, relu à l'ouverture de « Commandes », après un changement et quand une manette arrive ou part.
    func readPads() {
        let now = PadReading.read(engine?.padChoice())
        if now != padReading { padReading = now }
    }

    /// Une autre définition ou cadence : l'écran de l'ordinateur est refait, l'image relancée.
    func resize(_ change: @escaping (inout ConnectionSettings) -> Void) {
        edit(change)
        followWindow()
        // En plein écran, la fenêtre redonnera sa taille au retour.
        if follower != nil, window?.styleMask.contains(.fullScreen) == true { return clearScreenOffer() }
        // D'autres écrans, ou un seul : la description part au cœur.
        screensChoiceChanged()
        guard virtualDisplay, host.settings.display != .physical, expectedScreens <= 1, let screen = window?.screen ?? NSScreen.main else { return }
        let m = wantedMode(host.settings, on: screen), next = ScreenMode(width: m.width, height: m.height, refresh: m.refresh)
        // Même pendant un autre changement : le cœur garde la dernière demande, et répond toujours.
        guard next != requested else { return }
        clearScreenOffer()
        requestedBeforeAdapt = requestedBeforeAdapt ?? requested
        requested = next
        KyberLog.app.notice("définition changée en session : \(m.width)×\(m.height) à \(m.refresh) Hz")
        engine?.setMode(SessionEngine.Mode(width: m.width, height: m.height, refresh: m.refresh))
    }

    /// « Écrans affichés » : la session se refait avec le bon nombre d'écrans.
    func screensChoiceChanged() {
        guard let request = refreshDeviceScreens() else { return updateExpectedScreens() }
        updateExpectedScreens()
        engine?.setScreens(request)
    }

    func sendKeys(_ held: [UInt16], _ key: UInt16) { barView.chord(held, key) }

    var deviceScreen: NSScreen { window?.screen ?? NSScreen.main ?? NSScreen.screens[0] }

    var barMenuOpen = false {
        didSet {
            guard barMenuOpen != oldValue else { return }
            if barMenuOpen { cancelBarTimers() } else if let surface = chromeSurface { pointerMoved(barView.pointerSpot, on: surface) }
        }
    }
    /// « Menu de session » en bouton flottant (docs/link-ui.md, « Bouton
    /// flottant ») : le geste du bord haut n'ouvre plus rien, le trait de
    /// repère disparaît, la barre s'ouvre par le bouton.
    @Published private(set) var menuButton = false
    /// La place du bouton flottant à l'ouverture de la barre (repère de la vue
    /// de session, origine en haut à gauche) : la barre s'ouvre centrée sur
    /// lui, dessous (au-dessus dans la moitié basse de l'image). Nil : la
    /// barre est en haut, centrée.
    @Published private(set) var barAnchor: CGRect?
    /// La barre posée près du bouton : seul son rectangle prend les clics
    /// (`ChromeHostingView.hitTest`) ; nil : la bande du haut (`barHeight`).
    var barHitRect: CGRect? {
        guard barAnchor != nil, !barRect.isEmpty else { return nil }
        return barRect.insetBy(dx: -4, dy: -4)
    }
    /// Bande occupée par la barre, depuis le bord haut de l'image (plus haute
    /// avec le bandeau manette) : la barre mesurée et de quoi voir son ombre ;
    /// avant la première mesure, la bande prévue.
    var barHeight: CGFloat {
        guard !barRect.isEmpty else { return padMode ? 150 : Self.barBand }
        return barRect.maxY + (padMode ? 84 : 30)
    }

    init(host: Host, store: HostStore, opening: Opening, onFinish: @escaping (SessionController) -> Void) {
        self.host = host
        self.store = store
        self.opening = opening
        self.onFinish = onFinish
        guest = nil
        watchHost = nil
        borrowSource = nil
        borrowFlow = nil
        near = nil
        share = ShareHostModel(console: nil) { [store, id = host.id] in ShareHostModel.availability(of: id, in: store) }
        lend = LendHostModel(console: nil) { [store, id = host.id] in store.lendAvailability(of: id) }
    }

    /// Ce Mac devient un écran de `host` : la Station vient de faire l'écran.
    init(near opened: NearOpened, host: Host, store: HostStore, opening: Opening, onFinish: @escaping (SessionController) -> Void) {
        var own = host
        own.settings.mouse = .desktop
        own.settings.display = .match
        self.host = own
        self.store = store
        self.opening = opening
        self.onFinish = onFinish
        guest = nil
        watchHost = nil
        borrowSource = nil
        borrowFlow = nil
        near = opened
        share = ShareHostModel(console: nil) { .available }
        lend = LendHostModel(console: nil) { .available }
    }

    /// Une session d'invité : un invité d'une Station qui a accepté un code (`Share.joinAnywhere`).
    init(guest found: ShareFound, store: HostStore, opening: Opening, onFinish: @escaping (SessionController) -> Void) {
        host = Host.visitor(guest: found)
        self.store = store
        self.opening = opening
        self.onFinish = onFinish
        guest = found
        watchHost = nil
        borrowSource = nil
        borrowFlow = nil
        near = nil
        shareRole = found.role
        shareQuality = found.quality
        share = ShareHostModel(console: nil) { .available }
        lend = LendHostModel(console: nil) { .available }
    }

    /// « Regarder » un ordinateur du compte : la session d'un invité spectateur,
    /// qui entre au départ (`start`), étapes titrées « Regarder {nom} ».
    init(watch computer: Host, store: HostStore, opening: Opening, onFinish: @escaping (SessionController) -> Void) {
        host = Host.visitor(watch: computer)
        self.store = store
        self.opening = opening
        self.onFinish = onFinish
        guest = nil
        watchHost = computer
        borrowSource = nil
        borrowFlow = nil
        near = nil
        shareQuality = GuestQuality.proposed
        share = ShareHostModel(console: nil) { .available }
        lend = LendHostModel(console: nil) { .available }
    }

    /// Une session d'emprunt : l'ordinateur d'un ami, par un code de prêt ou un
    /// compte d'ami. L'emprunt se fait au départ de la session (`start`).
    init(borrow source: BorrowSource, store: HostStore, opening: Opening, onFinish: @escaping (SessionController) -> Void) {
        host = Host.visitor(borrow: source)
        self.store = store
        self.opening = opening
        self.onFinish = onFinish
        guest = nil
        watchHost = nil
        borrowSource = source
        borrowFlow = BorrowFlow(source: source)
        near = nil
        stageKind = .lend
        share = ShareHostModel(console: nil) { .available }
        lend = LendHostModel(console: nil) { .available }
    }

    // MARK: - Fenêtre

    /// Les réglages de l'ordinateur vus par cette session : une session de
    /// plus prend « Cet écran », à la taille de sa fenêtre (sauf sans écran
    /// virtuel), quel que soit le réglage « Écrans ».
    private var settings: ConnectionSettings {
        var s = host.settings
        if !isFirst, s.display != .physical { s.display = .window }
        return s
    }

    /// Les écrans de ce Mac donnés au cœur ; pour une session de plus, sa
    /// règle : « Cet écran », celui de la fenêtre active (`current`).
    private func deviceScreens(current: NSScreen?) -> (screens: [NSScreen], request: SessionEngine.DeviceScreens) {
        let devices = DisplayInfo.deviceScreens(current: current, settings: settings, info: store.status[host.id]?.info)
        guard !isFirst else { return devices }
        return (devices.screens, SessionEngine.screensForExtraSession(devices.request))
    }

    /// La fenêtre de la session. La première prend la place de l'accueil
    /// (avec plusieurs écrans, centrée sur l'écran principal `primary`),
    /// barre de titre masquée comme lui ; les suivantes ont leur barre de
    /// titre, au nom de l'ordinateur, et passent par-dessus une session en
    /// plein écran (`.fullScreenAuxiliary`, échangé contre
    /// `.fullScreenPrimary` le temps de leur propre plein écran).
    private func makeWindow(on primary: NSScreen?, home: NSWindow?) -> NSWindow {
        let window: NSWindow
        switch opening {
        case .first:
            let fallback = NSScreen.main ?? NSScreen.screens[0]
            var frame = home?.frame ?? Self.centered(NSSize(width: 1100, height: 788), on: fallback)
            if let primary, (home?.screen ?? fallback) != primary {
                frame = Self.centered(frame.size, on: primary)
            }
            window = NSWindow(contentRect: frame, styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
                              backing: .buffered, defer: false)
            window.setFrame(frame, display: false)
            window.titlebarAppearsTransparent = true
            window.titleVisibility = .hidden
            window.collectionBehavior = [.fullScreenPrimary, .managed]
        case let .next(anchor):
            // La zone d'image « centrée, aux deux tiers de l'écran, en 16:9 »,
            // règle du cœur ; la barre de titre s'ajoute autour.
            let fallback = Self.centered(NSSize(width: 1100, height: 788), on: anchor?.screen ?? NSScreen.main ?? NSScreen.screens[0])
            let content = extraWindow.map { DisplayInfo.cocoaRect(x: $0.x, y: $0.y, width: $0.width, height: $0.height) } ?? fallback
            window = NSWindow(contentRect: content, styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
            window.setFrame(window.frameRect(forContentRect: content), display: false)
            window.appearance = NSAppearance(named: .darkAqua)
            window.collectionBehavior = [.fullScreenAuxiliary, .managed]
        }
        window.title = title
        window.tabbingMode = .disallowed
        window.isRestorable = false
        window.isReleasedWhenClosed = false
        window.backgroundColor = .black
        return window
    }

    /// Un cadre de cette taille (au plus la partie utile de l'écran), centré sur `screen`.
    private static func centered(_ size: NSSize, on screen: NSScreen) -> NSRect {
        let area = screen.visibleFrame
        let w = min(size.width, area.width), h = min(size.height, area.height)
        return NSRect(x: area.midX - w / 2, y: area.midY - h / 2, width: w, height: h)
    }

    /// `primary` : avec plusieurs écrans, la fenêtre s'ouvre sur l'écran
    /// principal de ce Mac (celui de la connexion).
    private func openWindow(on primary: NSScreen? = nil) {
        var home: NSWindow?
        if case let .first(window) = opening, let window, window.isVisible, !window.isMiniaturized { home = window }
        let window = makeWindow(on: primary, home: home)
        self.window = window
        let container = NSView(frame: NSRect(origin: .zero, size: window.contentRect(forFrameRect: window.frame).size))
        container.autoresizingMask = [.width, .height]
        streamView.frame = container.bounds
        streamView.autoresizingMask = [.width, .height]
        container.addSubview(streamView)
        scene.frame = container.bounds
        scene.autoresizingMask = [.width, .height]
        container.addSubview(scene)
        stageDark = AppModel.shared.appearance == .dark || (AppModel.shared.appearance == .system && NSApp.effectiveAppearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua)
        let picture = isVisitor ? nil : store.imagery.cgImage(host.id)
        stageHasPicture = picture != nil
        scene.owner = self
        scene.stage = { [weak self] in self?.videoArea }
        scene.onHand = { [weak self] in self?.uncover() }
        scene.onGone = { [weak self] in
            guard let self, self.phase == .streaming else { return }
            self.inside = true
            self.engine?.setFade(nil, on: self.streamView)
            self.updateCompositing()
        }
        scene.prepare(BlockScene(id: host.id, tint: host.crystal, dark: stageDark, picture: picture), kind: stageKind)
        if let near { DispatchQueue.main.async { [weak scene] in scene?.slide(to: near.place) } }
        let chrome = ChromeHostingView(rootView: SessionChrome(session: self))
        chrome.session = self
        chrome.frame = container.bounds
        chrome.autoresizingMask = [.width, .height]
        scene.onFall = { [weak self] in self?.updateCompositing() }
        scene.onStuck = { [weak self] in self?.scene.leaveStuckScreen(self?.window) { self?.leftFullScreen = true } }
        mount(chrome, in: container, painted: SurfacePainter.possible)
        // Le bouton flottant, au-dessus de tout, caché tant qu'il n'a pas lieu d'être.
        let button = FloatingMenuButton(hostID: host.id, tint: host.crystal)
        button.onClick = { [weak self] in self?.floatingButtonClicked() }
        button.isHidden = true
        button.onRedraw = { [weak self] in self?.repaint() }
        container.addSubview(button)
        floatingButton = button
        window.contentView = container
        let main = ScreenSurface(main: streamView, container: container, window: window)
        main.installBackdrop()
        // Première connexion : le passage sert de fond ; le fond des écrans ne revient qu'en session.
        main.backdrop.isHidden = true
        mainSurface = main
        chromeSurface = main
        configure(main)
        // « Menu de session » : tel qu'il est, puis à chaque changement (réglages, compte).
        // Un invité, un ami ou « Regarder » (hors du magasin) gardent la barre en haut.
        menuWatch = store.$hosts
            .map { [id = host.id] hosts in hosts.first { $0.id == id }?.settings.menu }
            .removeDuplicates()
            .receive(on: RunLoop.main)
            .sink { [weak self] choice in self?.menuChanged(choice) }
        // Après chaque changement d'état : ce qui n'a rien à montrer sort de la composition.
        compositing = objectWillChange.receive(on: RunLoop.main).sink { [weak self] _ in self?.updateCompositing() }
        main.observe(occlusion: { [weak self] in self?.occlusionChanged($0) },
                     fullScreen: { [weak self] in self?.fullScreenEntered($0) })
        // Écran branché, débranché, définition changée ; fenêtre passée sur un autre écran.
        screenObservers = [
            NotificationCenter.default.addObserver(forName: NSApplication.didChangeScreenParametersNotification, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.screensChanged() }
            },
            NotificationCenter.default.addObserver(forName: NSWindow.didChangeScreenNotification, object: window, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.screensChanged() }
            },
        ]
        appActive = NSApp.isActive
        activeObservers = [NSApplication.didBecomeActiveNotification, NSApplication.didResignActiveNotification].map { name in
            NotificationCenter.default.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.appActive = NSApp.isActive }
            }
        } + [
            // Une manette branchée face à un ordinateur qui n'en crée pas.
            NotificationCenter.default.addObserver(forName: .GCControllerDidConnect, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.gamepadsUnavailableHint(after: 0) }
            },
        ] + [Notification.Name.GCControllerDidConnect, .GCControllerDidDisconnect].map { name in
            // Le cœur la voit de son côté : une seconde pour qu'elle soit annoncée.
            NotificationCenter.default.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                DispatchQueue.main.asyncAfter(deadline: .now() + 1) { MainActor.assumeIsolated { self?.readPads() } }
            }
        }
        // Fermer la fenêtre (bouton rouge, ⌘W), c'est se déconnecter : elle
        // se ferme d'elle-même une fois la session finie.
        windowDelegate.onClose = { [weak self] in self?.closeRequested() }
        windowDelegate.onExitFullScreen = { [weak self] in self?.fullScreenExited() }
        window.delegate = windowDelegate
        window.acceptsMouseMovedEvents = true
        // Ni fondu ni agrandissement du système : le bloc fait le passage, et
        // l'accueil est déjà derrière, à l'identique.
        window.animationBehavior = .none
        updateCompositing()
        if tracing { painter?.rush() }
        window.makeKeyAndOrderFront(nil)
        window.makeFirstResponder(streamView)
        // La première session passe en plein écran, sauf fenêtrée ; les
        // suivantes restent dans leur fenêtre (« Plein écran » dans la barre).
        // Démonstration : la fenêtre reste telle quelle, pour la capturer
        // (`-demoFullScreen YES` : plein écran comme en vrai).
        if isFirst, settings.display != .window, !window.styleMask.contains(.fullScreen),
           !AppModel.demo || UserDefaults.standard.bool(forKey: "demoFullScreen") {
            if FullScreenForPicture.waits(window, traced: tracing) { fullScreenDue = true } else { FullScreenLine.shared.enter(window) }
        }
    }
    /// Écran à cadence variable : le plein écran attend la première image (`reveal`).
    private var fullScreenDue = false
    /// Le passage en plein écran, entre la première image et la plongée : rien n'est écrit à côté du bloc.
    private var enteringPicture = false
    /// Le passage hors du plein écran, avant la fin : l'image seule.
    private var leavingPicture = false
    /// Vrai : la fenêtre sort du plein écran, `then` viendra après.
    @discardableResult
    private func leavePicture(_ from: NSWindow?, holding image: CGImage?, then: @escaping () -> Void) -> Bool {
        leavingPicture = FullScreenForPicture.leave(from, holding: image, under: scene, traced: tracing) { [weak self] in
            let waited = self?.leavingPicture == true
            self?.leavingPicture = false
            then()
            if waited { self?.updateCompositing() }
        }
        if leavingPicture { updateCompositing() }
        return leavingPicture
    }

    /// Bouton rouge, ⌘W : la session se termine (un échec affiché se ferme).
    private func closeRequested() {
        guard phase != .ended else { return }
        // La question d'abord, s'il y en a une ; redemandé pendant qu'elle est là, la fenêtre se ferme.
        if panel != .end, asksBeforeLeaving { leavesByWindow = true; return openPanel(.end) }
        closedByWindow = true
        if isLive { end() } else { dismissFailure() }
    }
    private var leavesByWindow = false
    private var asksBeforeLeaving: Bool { phase == .streaming && leaveFacts != nil }

    /// Partir, d'où que ce soit (barre, ⌃⌥⌘D, horloge) : ce que cela arrête est dit avant, une seule fois.
    func askToLeave(front: Bool = false) {
        guard isLive else { return dismissFailure() }
        guard asksBeforeLeaving else { return end() }
        leavesByWindow = false
        if front { bringToFront() }
        if panel != .end { openPanel(.end) }
        // Ouvert sans souris, il se lit et se choisit au clavier ; la barre ouverte rend la souris du jeu.
        enterKeyMode()
    }
    #if DEBUG
    /// Essai : le bouton rouge de la fenêtre.
    func trialRedButton() { closeRequested() }
    #endif

    /// « Se déconnecter », une fois la question lue.
    func leaveConfirmed() {
        if leavesByWindow { closedByWindow = true }
        end()
    }

    /// Où l'image se dessine vraiment : tout le contenu, barre de titre comprise.
    static func pictureArea(_ window: NSWindow) -> CGSize { window.contentView?.bounds.size ?? window.frame.size }

    /// La définition et la cadence que ces réglages demandent sur cet écran.
    func wantedMode(_ settings: ConnectionSettings, on screen: NSScreen) -> (width: Int, height: Int, refresh: Int) {
        switch settings.display {
        case .custom:
            return (settings.customWidth, settings.customHeight, settings.customRefresh)
        case .window where extraWindow != nil:
            // Session de plus : le mode de sa zone d'image, calculé par le cœur.
            let m = extraWindow?.mode ?? SessionEngine.Mode(width: 0, height: 0, refresh: 0)
            return (m.width, m.height, m.refresh)
        case .window:
            // Session fenêtrée : l'écran virtuel prend la taille de l'image, en pixels ; elle passe sous la barre de titre.
            // Pixels de la dalle par point (moins que l'échelle de macOS en mode « plus d'espace »).
            let content = window.map(Self.pictureArea) ?? screen.frame.size
            let scale = CGFloat(DisplayInfo.nativePixels(screen).width) / screen.frame.width
            return (Int(content.width * scale) / 2 * 2, Int(content.height * scale) / 2 * 2, max(30, screen.maximumFramesPerSecond))
        case .match, .physical:
            let m = DisplayInfo.mode(for: screen, codec: settings.codec, limit4K: settings.limit4K)
            return (m.width, m.height, m.refresh)
        }
    }

    // MARK: Les témoins

    /// Ce qui part de cet appareil ou s'enregistre, montré barre fermée.
    var signals: SignalFacts {
        guard phase == .streaming, !barVisible, !menuButton else { return SignalFacts() }
        return SignalFacts(recording: recordingShown.flatMap { $0.active ? $0.clock() : nil }, camera: cameraState == .sending, microphone: micShown && micOn && mic.reason == nil, watchers: watcherNames)
    }
    /// Les mêmes, accolés à la pastille quand le menu est en bouton flottant.
    private var signs: [SessionSign] {
        guard phase == .streaming else { return [] }
        var out: [SessionSign] = []
        if recordingShown?.active == true { out.append(.init(id: "rec", icon: .rond, tone: .live, label: Ecran.session("recording.recording"))) }
        if networkWeak { out.append(.init(id: "weak", icon: .sessionStats, tone: .warn, label: Ecran.session("state.weakNetwork"))) }
        if micShown, micOn, mic.reason == nil { out.append(.init(id: "mic", icon: .micro, label: Ecran.session("micro.microphoneSentToTheComputer"))) }
        if let who = watcherNames { out.append(.init(id: "eye", icon: .oeil, label: Near.word("watches", ["device": who]))) }
        if cameraState == .sending { out.append(.init(id: "cam", icon: .cam, tone: .live, label: Ecran.session("common.camera"))) }
        return out
    }
    /// Où est la pastille entre les bords, de 0 à 1.
    var buttonSpot: CGPoint {
        #if DEBUG
        if let demoSpot { return demoSpot }
        #endif
        return floatingButton?.spot ?? .zero
    }
    #if DEBUG
    private var demoSpot: CGPoint?
    #endif
    private var drawnSignals = SignalFacts()
    private var signalsTop: CGFloat = 14
    private var signalsClock: Timer?

    /// Les témoins, tracés dans l'image ; le temps de l'enregistrement suit chaque seconde.
    private func refreshSignals() {
        let now = signals
        let ticks = now.recording != nil && engine != nil
        if ticks != (signalsClock != nil) {
            signalsClock?.invalidate()
            signalsClock = ticks ? Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in MainActor.assumeIsolated { self?.refreshSignals() } } : nil
        }
        // Dans une fenêtre, sous les boutons du titre.
        let top = 14 + (isFullScreen ? 0 : streamView.safeAreaInsets.top)
        guard now != drawnSignals || now.any && top != signalsTop, let engine else { return }
        signalsTop = top
        if now.camera != drawnSignals.camera || now.microphone != drawnSignals.microphone || now.watchers != drawnSignals.watchers || (now.recording == nil) != (drawnSignals.recording == nil), now.any {
            Self.announce(now.spoken)
        }
        drawnSignals = now
        guard now.any else { return engine.setSignals(nil) }
        let scale = window?.backingScaleFactor ?? 2
        let drawing = ImageRenderer(content: SessionSignals(facts: now).environment(\.sessionFlat, true).environment(\.kn, KNPalette(dark: true, tint: host.crystal)).environment(\.colorScheme, .dark))
        drawing.scale = scale
        engine.setSignals(drawing.cgImage, top: top)
    }

    /// Pendant le flux, seule la couche Metal doit rester dans la composition
    /// de la fenêtre pour que l'image aille directement à l'écran : la couche
    /// SwiftUI est cachée tant qu'elle n'a rien à montrer (barre, manette,
    /// rappel, panneau des mesures, fin), et le passage une fois
    /// ouvert (son animation dure 1,1 s). Hors flux, tout revient.
    func updateCompositing() {
        let streaming = phase == .streaming
        followDialog()
        followHost()
        // Les témoins (enregistrement, caméra, micro) restent toute la session :
        // ils sont tracés dans l'image (`setSignals`), pas dans cette couche.
        refreshSignals()
        followTracing()
        let still = streaming && !tracing && chromeSurface?.window.map { $0.styleMask.contains(.fullScreen) && $0.screen.map(DisplayInfo.variableRefresh) == true } == true
        if still != stillOnVideo { stillOnVideo = still }
        let needed = !streaming || stageLeaving || barVisible || barLeaving || figuresPinned && !still || padMode || hint != nil || screenOfferShown
            || pyrowaveBanner || (engine == nil && signals.any) || shortcuts != nil || shortcutsReminder != nil || lendShown != nil || isBorrower && lendNotice != nil || idleHere != nil || followShown?.notice == true || followSize != nil
        if leavingPicture {
            // La fenêtre sort du plein écran : rien de SwiftUI par-dessus, pas même la barre qui s'en va.
            chromeHide?.cancel()
            chromeHide = nil
            if chrome?.isHidden == false { chrome?.isHidden = true }
        } else if needed {
            chromeHide?.cancel()
            chromeHide = nil
            if chrome?.isHidden == true { chrome?.isHidden = false }
        } else if chrome?.isHidden == false, chromeHide == nil {
            // Une seule sortie de la composition, après la fin des gestes : un avis qui part
            // s'anime encore, et un autre peut le suivre aussitôt.
            chromeHide = Task { [weak self] in
                try? await Task.sleep(for: .seconds(1))
                guard let self, !Task.isCancelled else { return }
                self.chromeHide = nil
                self.chrome?.isHidden = true
                self.noteOverlays()
            }
        }
        noteOverlays()
        followPainter(streaming)
        // Trait de repère de la barre, tracé dans l'image : là où le geste qui
        // ouvre la barre est possible (app au premier plan, session active,
        // souris du bureau, barre fermée), pas ailleurs.
        // Avec le bouton flottant, le bord haut n'ouvre rien : pas de trait.
        let marker = streaming && !barVisible && appActive && focusActive && !mouseCaptured && !menuButton
        if marker != markerShown {
            markerShown = marker
            engine?.setTopMarker(marker)
        }
        // Le bouton flottant : souris du bureau, image là ; barre ouverte, il
        // reste à sa place, inversé (un clic la referme).
        let captured = barVisible ? barOpenedCaptured : mouseCaptured
        let button = streaming && menuButton && !captured
        if let floatingButton {
            if floatingButton.isHidden == button { floatingButton.isHidden = !button }
            floatingButton.active = button && barVisible
            floatingButton.signs = button ? signs : []
        }
        if streaming {
            // Le bloc le dit lui-même quand on est entré ; au plus tard deux
            // secondes et demie après (fenêtre cachée : son horloge dort).
            if inside || scene.isHidden { engine?.setCovered(nil) }
            if inside, !scene.isHidden {
                scene.isHidden = true
                return
            }
            guard sceneHide == nil, !scene.isHidden else { return }
            sceneHide = Task { [weak self] in
                try? await Task.sleep(for: .milliseconds(2500))
                guard let self, !Task.isCancelled, self.phase == .streaming else { return }
                self.inside = true
                self.scene.isHidden = true
                self.engine?.setFade(nil, on: self.streamView)
                self.engine?.setCovered(nil)
            }
        } else {
            sceneHide?.cancel()
            sceneHide = nil
            // Une reprise garde l'image figée : le bloc ne revient qu'à la fin ou sur un échec.
            if phase == .ending || problem != nil || revealedAt == nil {
                inside = false
                if scene.isHidden { scene.isHidden = false }
            }
        }
    }

    /// La vidéo paraît, avec la dernière image du bloc qui s'y efface.
    private func uncover() {
        if let fade = scene.fade { engine?.setFade(fade, on: streamView) }
        engine?.setCovered(nil)
    }

    /// La vue de l'interface, ou l'enveloppe qui la rend transparente quand la vidéo la dessine.
    private var chromeBody: NSView? { chromeVeil ?? chrome }
    private var chromeVeil: PaintVeil?

    /// Pose l'interface dans la fenêtre ; `painted` : dessinée dans l'image (docs/surimpressions-mac.md).
    private func mount(_ chrome: ChromeHostingView, in container: NSView, painted: Bool) {
        self.chrome = chrome
        guard painted else { return container.addSubview(chrome) }
        let veil = PaintVeil(chrome)
        container.addSubview(veil)
        chromeVeil = veil
        let p = SurfacePainter(chrome, tint: host.crystal)
        p.wanted = { [weak self] in
            guard let self else { return [] }
            return [.init(id: "barre", frame: barRect, shown: barVisible, command: barAnchor),
                    .init(id: "panneau", frame: panelRect, shown: barVisible && panel != nil, command: panelCommand)] + (floatingButton?.painted ?? [])
        }
        p.page = { [weak self] in self?.pageShown ?? 0 }
        // Étapes, attente d'un ami et comptes à rebours ; un échec et la fin, eux, ne bougent pas.
        p.lasting = { [weak self] in
            guard let self, chrome.isHidden == false else { return false }
            return [1, 4, 5, StagePageKey.cut].contains(pageShown) || replanning
        }
        p.scale = { [weak self] in self?.chromeSurface?.streamView.pixelsPerPoint ?? 1 }
        p.push = { [weak self] here, home in
            guard let self else { return }
            guard let main = mainSurface else { return scene.lay(here + home) }
            let bar = chromeSurface ?? main
            // Devant la vidéo, le bloc ; il passe la main sans que rien ne clignote : les deux les ont.
            for s in surfaces { s.streamView.setOverlays((s === bar ? here : []) + (s === main ? home : [])) }
            scene.lay((bar === main ? here : []) + home)
        }
        painter = p
        // Une autre taille, c'est une autre mise en page.
        chrome.postsFrameChangedNotifications = true
        resized = NotificationCenter.default.publisher(for: NSView.frameDidChangeNotification, object: chrome).sink { [weak self] _ in
            MainActor.assumeIsolated { self?.repaint() }
        }
        followTracing()
    }
    private var resized: AnyCancellable?

    /// Les écrans de la session décident, et le réglage caché l'emporte.
    private func followTracing() {
        guard painter != nil else { return }
        let windows = surfaces.isEmpty ? [window] : surfaces.map(\.window)
        // Une fenêtre en train de partir n'a plus d'écran : on garde le dernier avis.
        let screens = windows.compactMap { $0?.screen }
        var variable = screens.contains(where: DisplayInfo.variableRefresh), scale = streamView.pixelsPerPoint, known = !screens.isEmpty
        #if DEBUG
        scale = trialPixels ?? scale
        if let trialVariable { (variable, known) = (trialVariable, true) }
        #endif
        guard known || SurfacePainter.asked != nil else { return }
        let now = SurfacePainter.traces(variable: variable)
        scene.trace(now, scale: scale)
        if now != tracing { tracing = now }
    }

    /// Tout ce que montre la vue passe dans l'image, celle du bloc ou celle de la vidéo. Sans l'une ni l'autre
    /// (écran bloqué, session prise ailleurs), aucune couche Metal n'est présentée : la vue se montre.
    private func followPainter(_ streaming: Bool) {
        guard let painter, let chrome else { return }
        #if DEBUG
        let picture = engine != nil || trialPicture
        #else
        let picture = engine != nil
        #endif
        func stuck(_ s: ScreenSurface?) -> Bool { s.map { stuckSurfaces[ObjectIdentifier($0)] != nil } ?? false }
        func carries(_ s: ScreenSurface?) -> Bool {
            if (s ?? mainSurface) === mainSurface, scene.carries { return true }
            #if DEBUG
            // Une image coupée reste celle de la vidéo.
            if trialPicture { if case .reconnecting = phase { return true }; return streaming }
            #endif
            return picture && !stuck(s) && (s?.streamView.carriesOverlays ?? false)
        }
        #if DEBUG
        let here = tracing && carries(chromeSurface) && !trialStuck
        #else
        let here = tracing && carries(chromeSurface)
        #endif
        chromeVeil?.isClear = here
        chromeVeil?.settle()
        // Le bouton reste sur l'écran principal, où que soit la barre.
        let home = tracing && streaming && carries(mainSurface)
        floatingButton?.isPainted = home
        for s in surfaces { s.streamView.paintsPointer = tracing && streaming && picture && !stuck(s) }
        painter.here = here
        // Rien d'ouvert : rien à peindre, aucun coût.
        if !here, !home { painter.clear() } else if chrome.isHidden == false || floatingButton?.isHidden == false || painter.showing { painter.poke() }
    }

    #if DEBUG
    /// Essai hors écran (tests/peinture) : l'interface posée comme dans l'app, une image supposée là.
    private var trialPicture = false
    /// L'écran de la barre est bloqué, pas celui du bouton.
    var trialStuck = false { didSet { updateCompositing() } }
    func trialMount(in container: NSView, button on: Bool, push: @escaping ([OverlayPiece], [OverlayPiece]) -> Void) -> ChromeHostingView {
        trialPicture = true
        let chrome = ChromeHostingView(rootView: SessionChrome(session: self))
        chrome.session = self
        chrome.frame = container.bounds
        chrome.autoresizingMask = [.width, .height]
        mount(chrome, in: container, painted: true)
        let button = FloatingMenuButton(hostID: host.id, tint: host.crystal)
        button.isHidden = true
        button.onRedraw = { [weak self] in self?.repaint() }
        container.addSubview(button)
        floatingButton = button
        setBar(false)
        menuChanged(on ? .button : .bar)
        painter?.push = push
        painter?.scale = { 3840.0 / 3008 }
        compositing = objectWillChange.receive(on: RunLoop.main).sink { [weak self] _ in self?.updateCompositing() }
        updateCompositing()
        return chrome
    }
    var trialVeil: NSView? { chromeVeil }
    /// Essai hors écran : la connexion, son bloc et ses textes, tracés comme dans l'app.
    func trialStage(in container: NSView, picture: CGImage?, scale: CGFloat) -> (chrome: ChromeHostingView, scene: DiveScene) {
        trialPicture = true
        trialPixels = scale
        scene.frame = container.bounds
        scene.owner = self
        scene.stage = { [weak self] in self?.videoArea }
        scene.onGone = { [weak self] in self?.inside = true; self?.updateCompositing() }
        container.addSubview(scene)
        stageHasPicture = picture != nil
        scene.prepare(BlockScene(id: host.id, tint: host.crystal, dark: stageDark, picture: picture), kind: stageKind)
        let chrome = ChromeHostingView(rootView: SessionChrome(session: self))
        chrome.session = self
        chrome.frame = container.bounds
        phase = .connecting
        mount(chrome, in: container, painted: true)
        painter?.scale = { scale }
        scene.onStuck = { [weak self] in self?.scene.leaveStuckScreen(container.window) {} }
        compositing = objectWillChange.receive(on: RunLoop.main).sink { [weak self] _ in self?.updateCompositing() }
        steps.at(.connecting)
        updateCompositing()
        painter?.rush()
        return (chrome, scene)
    }
    private var trialPixels: CGFloat?
    private var trialVariable: Bool?
    private var retried: (() -> Void)?
    func trialStep(_ s: CrystalSteps.Stage) { steps.at(s) }
    /// La première image, l'image coupée, l'échec.
    func trialReveal() { revealedAt = Date(); enter() }
    func trialPage(_ page: StagePage) { lendPage = page; phase = .failed("") }
    /// « Réessayer » d'un essai : jamais une vraie session.
    var trialRetry: (() -> Void)? { get { retried } set { retried = newValue } }
    func trialLeft() { leftFullScreen = true }
    /// L'écran annoncé par macOS, et l'avis qu'il a changé.
    func trialScreen(variable: Bool, tell: Bool) { trialVariable = variable; if tell { screensChanged() } }
    func trialCut() { phase = .reconnecting(1) }
    func trialFail(_ text: String) { showProblem(text); phase = .failed(text) }
    /// L'ancien affichage, pour comparer.
    func trialUnpaint() { trialPicture = false; updateCompositing() }
    /// La carte d'une demande de prêt, puis son départ.
    func trialLendCard(gone: Bool = false) { lendAsked = gone ? nil : lend.view?.requests.last }
    #endif

    private var overlayLog = OverlayLog()
    private var chromeHide: Task<Void, Never>?
    /// L'écran où se tient le pointeur, pour le journal.
    private weak var pointedSurface: ScreenSurface?

    /// Au journal : ce qui est posé sur l'image en ce moment (barre, panneau, avis, mesures, bloc).
    private func noteOverlays() {
        var now: Set<String> = []
        if phase == .streaming {
            if barVisible { now.insert("barre") }
            if barLeaving { now.insert("barre qui se retire") }
            if let panel { now.insert("panneau \(panel.rawValue)") }
            if let id = noticeShown?.id {
                // Les autres identifiants portent le texte de l'avis.
                let known = ["copied", "auto", "pyrowave", "screen", "mouse", "weak", "follow.question", "follow.offer"]
                now.insert("avis \(known.contains(id) ? id : id.hasPrefix("ask.") ? "demande" : "rappel")")
            }
            if figuresPinned, !stillOnVideo { now.insert("mesures épinglées") }
            if shortcuts != nil { now.insert("raccourcis") }
            if shortcutsReminder != nil { now.insert("rappel des raccourcis") }
            if lendShown != nil { now.insert("carte du prêt") }
            if idleHere != nil { now.insert("inactivité") }
            if followSize != nil { now.insert("taille de la fenêtre") }
            if floatingButton?.isHidden == false { now.insert("bouton flottant") }
            if !scene.isHidden { now.insert("bloc") }
            if chrome?.isHidden == false { now.insert("couche de l'interface") }
        }
        overlayLog.note(now, on: chromeSurface?.window ?? window)
    }

    /// Fenêtre plus visible (autre espace, réduite dans le Dock, recouverte) :
    /// plus de rendu (`nextDrawable` y attendrait jusqu'à 1 s par image) et débit plafonné
    /// à celui d'un ordinateur en arrière-plan (20 Mbit/s, le cœur) ; au retour, rendu et
    /// débit du profil reviennent.
    private func occlusionChanged(_ surface: ScreenSurface) {
        guard window != nil else { return }
        // Plusieurs écrans : chaque fenêtre arrête et reprend son propre rendu
        // (une fenêtre qui passe en plein écran est vue occultée un instant) ;
        // à la reprise, son image est redessinée et une image clé demandée.
        if multiScreen, let index = deviceIndex(of: surface) {
            let hidden = surface.occluded
            engine?.setScreenOccluded(hidden, screen: index)
            KyberLog.app.notice("fenêtre de l'écran \(index) \(hidden ? "occultée : son rendu attend" : "visible : son rendu reprend", privacy: .public)")
            if !hidden { engine?.refreshScreen(index) }
        }
        // Débit réduit et veille d'image en attente seulement quand aucune fenêtre ne se voit.
        let hidden = surfaces.allSatisfy(\.occluded)
        guard hidden != occluded else { return }
        occluded = hidden
        engine?.setBackground(hidden)
        let which = multiScreen ? "toutes les fenêtres" : "fenêtre"
        KyberLog.app.notice("\(which, privacy: .public) \(hidden ? "occultée(s) : rendu arrêté, débit réduit" : "visible(s) : rendu et débit repris", privacy: .public)")
    }

    /// Multi-écrans : une fenêtre a fini de passer en plein écran : son image
    /// est redessinée à sa taille et une image clé est demandée (une image
    /// présentée pendant l'animation a pu être écartée par l'écran).
    private func fullScreenEntered(_ surface: ScreenSurface) {
        if surface === mainSurface, leftFullScreen { leftFullScreen = false }
        if let index = stuckSurfaces.removeValue(forKey: ObjectIdentifier(surface)) {
            KyberLog.app.notice("écran \(index) : de nouveau en plein écran, l'image reprend")
            surface.backdrop.message = nil
            surface.backdrop.isHidden = true
            engine?.setScreenStuck(false, screen: index, rearm: true)
            engine?.refreshScreen(index)
            updateCompositing()
        }
        guard multiScreen, let index = deviceIndex(of: surface) else { return }
        KyberLog.app.notice("fenêtre de l'écran \(index) en plein écran")
        engine?.refreshScreen(index)
    }

    /// Les surfaces dont l'écran n'affichait plus rien, et leur écran (index du cœur).
    private var stuckSurfaces: [ObjectIdentifier: Int] = [:]

    /// Rien ne s'affiche depuis 2 s : le moteur n'envoie déjà plus d'image à cet écran. En plein
    /// écran, la fenêtre en sort et le dit ; le son, les entrées et les autres écrans continuent.
    /// Jamais quand l'écran dort ou que le Mac est verrouillé (EcranRegles.swift).
    /// Dans une fenêtre, l'image est redessinée et reprend, comme avant.
    private func screenStuck(_ index: Int) {
        let found = multiScreen ? surface(forDevice: index) : mainSurface
        let window = found?.window, state = window.map { ScreenState.now($0) }
        guard phase == .streaming, let surface = found, let window, let state, state.verdict == .stop else {
            engine?.setScreenStuck(false, screen: index, rearm: state?.verdict == .wait)
            if state?.verdict == .redraw { engine?.refreshScreen(index) }
            return
        }
        KyberLog.app.error("écran \(index) : rien d'affiché en 2 s (\(OverlayLog.place(window), privacy: .public)), plus d'image vers lui, sortie du plein écran")
        stuckSurfaces[ObjectIdentifier(surface)] = index
        if chromeSurface === surface { setBar(false) }
        surface.installBackdrop()
        surface.backdrop.message = LinkText.screenStuck
        surface.backdrop.isHidden = false
        // Plus d'image pour porter l'interface : elle se montre de nouveau.
        updateCompositing()
        FullScreenLine.shared.leave(window)
    }

    /// Un nouveau départ : chaque écran a de nouveau sa chance.
    private func clearStuck() {
        for s in surfaces where stuckSurfaces[ObjectIdentifier(s)] != nil {
            s.backdrop.message = nil
            s.backdrop.isHidden = true
        }
        stuckSurfaces = [:]
    }

    /// L'écran de ce Mac (index du cœur) que montre cette surface.
    private func deviceIndex(of surface: ScreenSurface) -> Int? {
        deviceScreens.indices.first { self.surface(forDevice: $0) === surface }
    }

    /// Photographie de l'accueil, pour les deux moitiés du passage.
    static func photograph(_ view: NSView) -> CGImage? {
        guard let rep = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { return nil }
        view.cacheDisplay(in: view.bounds, to: rep)
        return rep.cgImage
    }

    func toggleFullScreen() {
        guard canToggleFullScreen, let window else { return }
        // Une session de plus : sa fenêtre passe par-dessus le plein écran
        // d'une autre (auxiliaire) ; pour le sien, elle prend son propre espace.
        if !window.styleMask.contains(.fullScreen), window.collectionBehavior.contains(.fullScreenAuxiliary) {
            window.collectionBehavior = [.fullScreenPrimary, .managed]
        }
        // Encore en transition : un second appui n'en ajoute pas une autre.
        guard !FullScreenLine.shared.holds(window) else { return }
        if window.styleMask.contains(.fullScreen) { FullScreenLine.shared.leave(window) } else { FullScreenLine.shared.enter(window) }
    }

    /// Sortie du plein écran : une session de plus redevient une fenêtre qui
    /// peut passer par-dessus le plein écran d'une autre.
    private func fullScreenExited() {
        placeLights()
        guard !isFirst, phase != .ended, let window, !window.styleMask.contains(.fullScreen) else { return }
        window.collectionBehavior = [.fullScreenAuxiliary, .managed]
    }

    /// La fenêtre de la session est en plein écran.
    var isFullScreen: Bool { window?.styleMask.contains(.fullScreen) == true }

    // MARK: - Mode immersif (docs/link-ui.md)

    /// Le réglage tel qu'il est maintenant : les réglages de l'ordinateur
    /// restent ouverts pendant la session, un changement vaut tout de suite.
    var immersiveChoice: ImmersiveChoice { (store.host(host.id) ?? host).settings.immersive }

    /// Le mode pourrait servir à cette session (le crochet reste posé).
    var immersiveWanted: Bool { isLive && hasKeyboardAndMouse && immersiveChoice != .never }

    /// La vue qui prend tout le clavier en ce moment : l'app au premier plan,
    /// une fenêtre de la session clé avec son image qui a le clavier (pas un
    /// champ ou un menu de la barre), en plein écran selon le réglage (avec
    /// plusieurs écrans, les fenêtres le sont toujours).
    var immersiveView: StreamView? {
        guard phase == .streaming, hasKeyboardAndMouse, NSApp.isActive, let key = NSApp.keyWindow else { return nil }
        // Bouton flottant, barre ouverte : le mode est suspendu (⌘ ⇥ revient
        // au Mac) ; il reprend à la touche qui suit sa fermeture.
        if menuButton || keyMode, barVisible { return nil }
        let choice = immersiveChoice
        guard choice != .never, let surface = surfaces.first(where: { $0.window === key }),
              key.firstResponder === surface.streamView else { return nil }
        if choice == .fullScreen, !multiScreen, !key.styleMask.contains(.fullScreen) { return nil }
        return surface.streamView
    }

    /// Les fenêtres de la session (celle de la session, puis celles des autres écrans).
    var windows: [NSWindow] { surfaces.compactMap(\.window) }

    /// Cette fenêtre est-elle à la session ?
    func owns(_ window: NSWindow) -> Bool {
        windows.contains { $0 === window }
    }

    /// « Afficher », « Ordinateur suivant », « Se connecter » sur un
    /// ordinateur déjà en session : sa fenêtre passe devant (son espace, en
    /// plein écran ; celles de ses autres écrans aussi).
    func bringToFront() {
        guard let window else { return }
        Dock.comeForward()
        for extra in extraSurfaces { extra.window?.orderFront(nil) }
        if window.isMiniaturized { window.deminiaturize(nil) }
        window.makeKeyAndOrderFront(nil)
    }

    /// L'identifiant de la session dans le registre du cœur (nil avant son
    /// départ, hors registre ou une fois finie).
    var focusID: Int64? { engine?.focusID }

    /// La fenêtre de la session passe au premier plan : elle devient active
    /// dans le registre du cœur, qui coupe les entrées et le son des autres.
    func focusActivate() {
        engine?.focusActivate()
    }

    /// « Garder le son », par le registre du cœur (démonstration, sans cœur :
    /// l'interface seule).
    func setKeepSound(_ on: Bool) {
        guard let engine, engine.focusID != nil else {
            keepSound = on
            return
        }
        engine.keepSound = on
        KyberLog.app.notice("\(self.host.name, privacy: .public) : garder le son \(on ? "allumé" : "éteint", privacy: .public)")
    }

    /// L'état du registre, pour l'interface (Sessions.swift) : une session
    /// inactive n'allume pas le trait de repère, ferme sa barre, ignore la
    /// combinaison de la manette et ne suit plus le pointeur dans ses
    /// fenêtres d'autres écrans. Les entrées, le son, le presse-papiers et
    /// les manettes, le cœur s'en est déjà chargé.
    func focusChanged(active: Bool) {
        if let engine, engine.focusID != nil, keepSound != engine.keepSound { keepSound = engine.keepSound }
        guard focusActive != active else { return }
        focusActive = active
        KyberLog.app.notice("\(self.host.name, privacy: .public) : session \(active ? "active" : "inactive", privacy: .public)")
        let multi = multiScreen
        allViews.forEach { $0.tracksInActiveApp = multi && active }
        if !active { setBar(false) }
    }

    /// Les couches SwiftUI captent-elles tout (attente, fin) ?
    var chromeCapturesAll: Bool {
        phase != .streaming || shortcuts != nil
    }

    // MARK: - Écrans de ce Mac (multi-écrans)

    /// Toutes les surfaces de la session, celle de sa fenêtre d'abord.
    private var surfaces: [ScreenSurface] { [mainSurface].compactMap { $0 } + extraSurfaces }

    /// Toutes les vues de session.
    private var allViews: [StreamView] { surfaces.map(\.streamView) }

    /// Réglages d'une vue de session (la même pour chaque écran).
    private func configure(_ surface: ScreenSurface) {
        let view = surface.streamView
        let settings = host.settings
        // Face à une Station Mac, ⌘ part comme ⌘ (réglage ni montré ni appliqué).
        view.commandAsControl = host.commandAsControl
        // Un écran en plus : la Station refuse les mouvements sans position (docs/ecran-en-plus.md).
        view.mouseMode = near == nil ? settings.mouse.streamMode : .desktop
        view.pcGameFullscreen = pcGame
        view.tracksInActiveApp = multiScreen && focusActive
        view.onPointerMoved = { [weak self, weak surface] spot in
            guard let self, let surface else { return }
            if self.near != nil { return self.stir() }
            self.pointerMoved(spot, on: surface)
        }
        view.onPenNear = { [weak self] in self?.penNear() }
        view.onClickTaken = { [weak self] in self?.imageClickedWithBar() ?? false }
        view.onEscapeTaken = { [weak self] in self?.escapeWithBar() ?? false }
        view.onKeyTaken = { [weak self] in self?.keyTaken($0) ?? false }
        view.onShortcutsList = { [weak self] in self?.toggleShortcuts() }
        view.onRelativeChanged = { [weak self] on in
            guard let self else { return }
            self.mouseCaptured = self.allViews.contains(where: \.isRelative)
            // Premier passage en mode jeu : on dit comment reprendre la souris.
            guard on, !self.mouseHintShown else { return }
            self.mouseHintShown = true
            self.showHint(.mouse, after: 0)
        }
        view.holdsInputs = NearRules.holds(display: near != nil, shown: revealedAt != nil, leaving: withdrawing)
        viewGroup.add(view)
    }

    /// Une fenêtre de plus, plein écran sur un autre écran de ce Mac.
    @discardableResult
    private func addSurface(for screen: NSScreen) -> ScreenSurface {
        let surface = ScreenSurface(screen: screen, title: title) { [weak self] in
            guard let self, self.phase != .ended else { return }
            self.end()
        }
        surface.observe(occlusion: { [weak self] in self?.occlusionChanged($0) },
                        fullScreen: { [weak self] in self?.fullScreenEntered($0) })
        extraSurfaces.append(surface)
        // La fenêtre de la session suit aussi les mouvements d'un écran à l'autre (session active).
        let active = focusActive
        allViews.forEach { $0.tracksInActiveApp = active }
        configure(surface)
        KyberLog.app.notice("fenêtre ouverte sur l'écran \(surface.screenID ?? 0)")
        return surface
    }

    private func closeSurface(_ surface: ScreenSurface) {
        if chromeSurface === surface, let main = mainSurface { moveChrome(to: main) }
        if openBarSurface === surface { cancelBarTimers() }
        viewGroup.remove(surface.streamView)
        surface.streamView.detach()
        surface.close()
        extraSurfaces.removeAll { $0 === surface }
        if let index = stuckSurfaces.removeValue(forKey: ObjectIdentifier(surface)) { engine?.setScreenStuck(false, screen: index) }
        KyberLog.app.notice("fenêtre fermée sur l'écran \(surface.screenID ?? 0)")
    }

    /// La surface d'un écran de ce Mac (fenêtre de la session si elle y est).
    private func surface(on screen: NSScreen) -> ScreenSurface? {
        guard let id = DisplayInfo.displayID(screen) else { return nil }
        if let main = mainSurface, let w = window?.screen, DisplayInfo.displayID(w) == id { return main }
        return extraSurfaces.first { $0.screenID == id }
    }

    /// La surface de l'écran `index` de la liste donnée au cœur.
    private func surface(forDevice index: Int) -> ScreenSurface? {
        guard index >= 0, index < deviceScreens.count else { return nil }
        return surface(on: deviceScreens[index])
    }

    /// Le cœur sait quelle vue montre chaque écran de ce Mac.
    private func syncEngineViews() {
        var map: [Int: StreamView] = [:]
        for i in deviceScreens.indices {
            if let s = surface(forDevice: i) { map[i] = s.streamView }
        }
        engine?.setScreenViews(map)
    }

    /// Les écrans pris par la session (avant leurs images) : les fenêtres
    /// manquantes s'ouvrent, celles que la session ne prend plus se ferment
    /// (Station à un écran, principal seul accepté, session repassée à un
    /// écran), un écran que l'ordinateur n'a pas pu créer garde le fond avec
    /// sa ligne (docs/link-ui.md).
    private func screensTaken(_ streams: [SessionEngine.StreamScreen], _ notCreated: [Int]) {
        // HDR : les écrans de ce Mac sous la session, une fois les fenêtres posées.
        defer { updateDeviceHDR() }
        // Un seul flux, sans écran non créé : une session à un écran (ou le
        // principal seul accepté). Jamais de fenêtre de plus : l'image va dans
        // la fenêtre de la session, quel que soit l'écran que le cœur nomme.
        if streams.count == 1, notCreated.isEmpty, let only = streams.first, let main = mainSurface {
            extraSurfaces.forEach(closeSurface)
            engine?.setScreenViews([only.index: main.streamView])
            main.backdrop.message = nil
            screenCount = 1
            expectedScreens = 1
            main.streamView.tracksInActiveApp = false
            if phase != .streaming || replanning { moveChrome(to: main) }
            return
        }
        let wanted = Set(streams.map(\.index) + notCreated)
        for i in wanted.sorted() where i < deviceScreens.count && surface(forDevice: i) == nil {
            addSurface(for: deviceScreens[i]).backdrop.isHidden = false
        }
        for extra in extraSurfaces where !wanted.contains(where: { surface(forDevice: $0) === extra }) {
            closeSurface(extra)
        }
        syncEngineViews()
        for i in notCreated {
            guard let s = surface(forDevice: i) else { continue }
            s.backdrop.message = LinkText.screenNotCreated
            s.backdrop.isHidden = false
        }
        for st in streams { surface(forDevice: st.index)?.backdrop.message = nil }
        screenCount = max(1, streams.count)
        expectedScreens = max(1, streams.count + notCreated.count)
        let multi = multiScreen && focusActive
        allViews.forEach { $0.tracksInActiveApp = multi }
        // La connexion s'affiche sur l'écran principal.
        if phase != .streaming || replanning, let p = streams.first(where: \.primary), let s = surface(forDevice: p.index) {
            moveChrome(to: s)
        }
    }

    /// La couche SwiftUI (connexion, barre, rappels, mesures) passe sur cette surface.
    private func moveChrome(to surface: ScreenSurface) {
        guard let body = chromeBody, body.superview !== surface.container else {
            chromeSurface = surface
            return
        }
        body.removeFromSuperview()
        body.frame = surface.container.bounds
        surface.container.addSubview(body, positioned: .above, relativeTo: nil)
        chromeSurface = surface
    }

    /// La connexion reprend en session : chaque écran retrouve le fond de la
    /// connexion jusqu'à sa première image. Tracée, la capsule des étapes est dans
    /// l'image, qui reste figée dessous : rien ne la couvre.
    private func showBackdrops() {
        let capsule = tracing ? surface(forDevice: 0) ?? mainSurface : nil
        for s in surfaces {
            s.backdrop.message = nil
            s.backdrop.isHidden = s === capsule
        }
    }

    /// Les écrans de ce Mac donnés au cœur, à jour ; les fenêtres d'écrans
    /// débranchés se ferment tout de suite. Rend la nouvelle description si
    /// elle a changé.
    private func refreshDeviceScreens() -> SessionEngine.DeviceScreens? {
        let devices = deviceScreens(current: window?.screen)
        let ids = Set(devices.screens.compactMap(DisplayInfo.displayID))
        for extra in extraSurfaces where !(extra.screenID.map(ids.contains) ?? false) { closeSurface(extra) }
        deviceScreens = devices.screens
        syncEngineViews()
        guard devices.request != screensRequest else { return nil }
        screensRequest = devices.request
        return devices.request
    }

    /// Écrans attendus d'après le plan du cœur (étape « Préparation des écrans »).
    private func updateExpectedScreens() {
        guard let request = screensRequest else { return }
        let plan = SessionEngine.sessionPlan(request, profile: settings.profile?.rawValue,
                                             virtualDisplay: virtualDisplay, codec: settings.codec)
        expectedScreens = plan?.count ?? 1
    }

    // MARK: - Barre au survol

    /// La vue où vit la barre (celle de la surface qui porte la couche SwiftUI).
    private var barView: StreamView { chromeSurface?.streamView ?? streamView }

    /// Largeur de la zone d'ouverture : celle de la barre, mesurée ou estimée.
    private var barWidth: CGFloat { barRect.width > 0 ? barRect.width : Self.barEstimatedWidth }

    /// Contre le bord haut de l'image, dans la largeur de la barre, centrée.
    private func inOpenZone(_ spot: CGPoint, of view: StreamView) -> Bool {
        spot.y <= Self.barEdge && abs(spot.x - view.bounds.width / 2) <= barWidth / 2
    }

    /// Sur la barre, à 12 points près, ou entre elle et le bord haut de
    /// l'image (là où le pointeur l'a ouverte).
    private func keepsBarOpen(_ spot: CGPoint) -> Bool {
        // Barre ouverte par le bouton : sur elle, sur la place du bouton ou entre les deux.
        if let anchor = barAnchor {
            let area = barRect.isEmpty ? anchor : barRect.union(anchor)
            return area.insetBy(dx: -Self.barMargin, dy: -Self.barMargin).contains(spot)
        }
        let rect = barRect.isEmpty
            ? CGRect(x: (barView.bounds.width - barWidth) / 2, y: 0, width: barWidth, height: Self.barBand)
            : barRect
        return spot.x >= rect.minX - Self.barMargin && spot.x <= rect.maxX + Self.barMargin && spot.y <= rect.maxY + Self.barMargin
    }

    private func cancelBarTimers() {
        openBar?.cancel()
        openBar = nil
        openBarSurface = nil
        hideBar?.cancel()
        hideBar = nil
    }

    /// Le pointeur a bougé sur `surface` (`spot` : sa place sur l'image de
    /// cette surface, nil s'il n'y est plus). Barre fermée, le rester contre
    /// le bord haut, dans la largeur de la barre, la fait venir sur cet écran,
    /// sauf un bouton de la souris tenu (une fenêtre de l'ordinateur glissée
    /// contre le bord) ; barre ouverte, la quitter la fait partir. Dans les
    /// deux cas par un minuteur : un pointeur immobile n'envoie plus rien, et
    /// il a fini de passer ou de partir quand le minuteur sonne.
    private func pointerMoved(_ spot: CGPoint?, on surface: ScreenSurface) {
        // Son entrée peut faire passer un écran de cadence variable à fixe.
        if spot != nil, pointedSurface !== surface {
            pointedSurface = surface
            KyberLog.app.notice("pointeur : entre sur l'image (\(OverlayLog.place(surface.window), privacy: .public))")
        } else if spot == nil, pointedSurface === surface {
            pointedSurface = nil
            KyberLog.app.notice("pointeur : quitte l'image (\(OverlayLog.place(surface.window), privacy: .public))")
        }
        // La liste des raccourcis ouverte : la barre ne vient pas.
        guard phase == .streaming, shortcuts == nil else { return }
        if barVisible {
            openBar?.cancel()
            openBar = nil
            openBarSurface = nil
            // La manette ou un menu tient la barre ouverte.
            guard !padMode, !keyMode, !barMenuOpen else {
                hideBar?.cancel()
                hideBar = nil
                return
            }
            // Un autre écran : le pointeur a quitté la barre.
            let onBar = surface === chromeSurface ? spot : nil
            if let onBar, keepsBarOpen(onBar) {
                hideBar?.cancel()
                hideBar = nil
            } else if hideBar == nil {
                hideBar = Task { [weak self] in
                    try? await Task.sleep(for: Self.barCloseDelay)
                    guard !Task.isCancelled else { return }
                    self?.closeBarIfAway()
                }
            }
        } else if menuButton {
            // Bouton flottant : le bord haut n'ouvre plus rien.
            if openBar != nil {
                openBar?.cancel()
                openBar = nil
                openBarSurface = nil
            }
            barSpent = false
            edgePush = 0
        } else if let spot, inOpenZone(spot, of: surface.streamView), NSEvent.pressedMouseButtons == 0, !barSpent {
            // La souris poussée vers le haut contre le bord (le pointeur ne bouge
            // plus, l'événement dit encore le mouvement) : la barre vient tout de suite.
            if let e = NSApp.currentEvent, e.type == .mouseMoved, e.deltaY < 0 {
                edgePush -= e.deltaY
                if edgePush >= Self.barPush {
                    edgePush = 0
                    openBar?.cancel()
                    openBar = nil
                    openBarSurface = nil
                    openBarIfAtEdge(on: surface)
                    return
                }
            }
            if openBar == nil || openBarSurface !== surface {
                openBar?.cancel()
                openBarSurface = surface
                openBar = Task { [weak self, weak surface] in
                    try? await Task.sleep(for: Self.barOpenDelay)
                    guard !Task.isCancelled, let surface else { return }
                    self?.openBarIfAtEdge(on: surface)
                }
            }
        } else {
            if let spot, inOpenZone(spot, of: surface.streamView) {
                // Un bouton tenu au bord : la barre attend que le pointeur en parte.
                if NSEvent.pressedMouseButtons != 0 { barSpent = true }
            } else {
                barSpent = false
                edgePush = 0
            }
            if openBarSurface == nil || openBarSurface === surface {
                openBar?.cancel()
                openBar = nil
                openBarSurface = nil
            }
        }
    }

    /// Un clic (n'importe quel bouton) depuis moins de `barOpenDelay` : le
    /// pointeur au bord visait l'ordinateur (un onglet), pas la barre.
    private var clickedDuringOpenDelay: Bool {
        let types: [CGEventType] = [.leftMouseDown, .rightMouseDown, .otherMouseDown]
        let since = types.map { CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: $0) }.min() ?? .infinity
        return since < 0.6
    }

    /// Une fenêtre de la session a le clavier (avec plusieurs écrans,
    /// n'importe laquelle : la barre s'ouvre là où est le pointeur).
    private func sessionWindowIsKey(_ surface: ScreenSurface) -> Bool {
        guard multiScreen else { return window?.isKeyWindow == true }
        return surfaces.contains { $0.window?.isKeyWindow == true }
    }

    /// Le pointeur est resté contre le bord : la barre s'ouvre si tout y est
    /// encore (app au premier plan, fenêtre de la session clé, pointeur sur
    /// l'image, souris en mode bureau, aucun bouton tenu), sur cet écran.
    private func openBarIfAtEdge(on surface: ScreenSurface) {
        openBar = nil
        openBarSurface = nil
        guard phase == .streaming, !barVisible, !menuButton, NSApp.isActive, sessionWindowIsKey(surface), !surface.streamView.isRelative,
              NSEvent.pressedMouseButtons == 0, let spot = surface.streamView.pointerSpot, inOpenZone(spot, of: surface.streamView) else { return }
        if clickedDuringOpenDelay {
            barSpent = true
            return
        }
        if surface !== chromeSurface {
            moveChrome(to: surface)
            surface.window?.makeKey()
        }
        setBar(true)
    }

    /// Le pointeur a quitté la barre : elle se ferme, sauf s'il y est revenu
    /// (aucun mouvement n'arrive tant qu'il est sur ses boutons : on regarde où il est).
    private func closeBarIfAway() {
        hideBar = nil
        guard phase == .streaming, barVisible, !padMode, !keyMode, !barMenuOpen else { return }
        if let spot = barView.pointerSpot, keepsBarOpen(spot) { return }
        setBar(false)
    }

    func setBar(_ visible: Bool) {
        // Un écran de l'ordinateur n'a pas de barre : un raccourci montre « Arrêter ».
        if visible, near != nil { return stir() }
        cancelBarTimers()
        if !visible { closePanel(); leaveKeyMode() }
        if !visible, padMode {
            padMode = false
            engine?.setGamepadCaptured(false)
        }
        guard visible != barVisible else { return }
        // La couche reste le temps que la barre se referme, puis s'en va.
        barLeaving = !visible
        if !visible {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.35) { [weak self] in
                guard let self, !self.barVisible else { return }
                self.barLeaving = false
            }
        }
        // La ligne « Stylet » du menu « Souris » : relue à l'ouverture de la barre.
        if visible {
            refreshPen()
            // Bouton flottant : la barre vient près de lui (quel que soit le moyen de l'ouvrir).
            barAnchor = floatingAnchor()
            // Avant que la barre ne rende la souris du bureau (`relativeSuspended`).
            barOpenedCaptured = mouseCaptured
        }
        withAnimation(.spring(response: 0.32, dampingFraction: 0.86)) { barVisible = visible }
        placeLights()
        // Bouton flottant : l'image retrouve le clavier à la fermeture (un
        // clic dans la barre a pu le lui prendre), le mode immersif reprend.
        if !visible, menuButton, let chrome, let w = barView.window, let fr = w.firstResponder as? NSView,
           fr === chrome || fr.isDescendant(of: chrome) {
            w.makeFirstResponder(barView)
        }
        // La bande du haut n'est à l'app qu'avec la barre en haut.
        let topBand = visible && barAnchor == nil
        for view in allViews {
            view.reservedTopBand = topBand && view === barView ? 150 : 0
            view.relativeSuspended = visible
            view.window?.invalidateCursorRects(for: view)
        }
    }

    /// En fenêtre, la barre tient le bord haut : les trois feux lui laissent
    /// la place. En plein écran, le système les range lui-même : ils restent
    /// permis, pour revenir avec la fenêtre.
    private func placeLights() {
        for surface in surfaces {
            guard let w = surface.window else { continue }
            let covered = barVisible && barAnchor == nil && surface.streamView === barView && !w.styleMask.contains(.fullScreen)
            for b in [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton] { w.standardWindowButton(b)?.isHidden = covered }
        }
    }

    // MARK: - Bouton flottant (docs/link-ui.md, « Bouton flottant »)

    /// Le « Menu de session » de l'ordinateur a changé (ou vient d'être lu) :
    /// nil pour une session hors du magasin (invité, ami, « Regarder »), qui
    /// garde la barre en haut.
    private func menuChanged(_ choice: SessionMenuChoice?) {
        let button = choice == .button
        guard button != menuButton else { return }
        menuButton = button
        KyberLog.app.notice("\(self.host.name, privacy: .public) : menu de session \(button ? "en bouton flottant" : "en barre en haut", privacy: .public)")
        // Ce qui était en cours d'un côté ne vaut plus de l'autre.
        openBar?.cancel()
        openBar = nil
        openBarSurface = nil
        barSpent = false
        edgePush = 0
        if barVisible, !padMode { setBar(false) }
        // La barre ne sera plus au même endroit : seule sa largeur mesurée reste.
        if !barVisible { barRect = CGRect(x: 0, y: 0, width: barRect.width, height: 0) }
    }

    /// La place du bouton pour la barre qui s'ouvre : seulement s'il est là
    /// (bouton flottant, souris du bureau) et la barre sur l'écran principal.
    private func floatingAnchor() -> CGRect? {
        guard menuButton, !mouseCaptured, let floatingButton, let main = mainSurface, chromeSurface === main else { return nil }
        return floatingButton.rectFromTop
    }

    /// Un clic sur le bouton : la barre s'ouvre sur l'écran principal, près de
    /// lui. Barre ouverte (le bouton est alors inversé), le clic la referme,
    /// comme Échap : un menu de la barre ouvert se referme seul et la barre reste.
    private func floatingButtonClicked() {
        guard phase == .streaming, menuButton, let main = mainSurface else { return }
        if barVisible {
            if !barMenuOpen { setBar(false) }
            return
        }
        if chromeSurface !== main { moveChrome(to: main) }
        main.window?.makeKey()
        setBar(true)
    }

    /// Bouton flottant, barre ouverte : un clic sur l'image la referme, sans
    /// partir à l'ordinateur ; un menu de la barre ouvert se referme seul et
    /// la barre reste. Vrai : le clic est pris.
    private func imageClickedWithBar() -> Bool {
        if panel != nil { closePanel(); return true }
        guard menuButton, barVisible, !padMode else { return false }
        if !barMenuOpen { setBar(false) }
        return true
    }

    /// Bouton flottant, barre ouverte : Échap la referme (sans partir à l'ordinateur).
    private func escapeWithBar() -> Bool {
        if panel != nil { closePanel(); return true }
        guard barVisible else { return false }
        setBar(false)
        return true
    }

    // MARK: - Manette

    /// L1 + R1 + START + SELECT : la barre s'ouvre et la manette la pilote,
    /// ou se ferme et la manette revient à l'ordinateur. Hors session
    /// (connexion, reconnexion), rien : la manette reste à l'ordinateur.
    private func gamepadCombo() {
        // Seule la session active a la manette (plusieurs ordinateurs).
        #if DEBUG
        let ours = focusActive || engine == nil
        #else
        let ours = focusActive
        #endif
        guard phase == .streaming, ours else { return }
        if shortcuts != nil { return closeShortcuts() }
        if padMode {
            setBar(false)
        } else {
            leaveKeyMode()
            deck.clear()
            withAnimation(.easeOut(duration: 0.2)) { padMode = true }
            engine?.setGamepadCaptured(true)
            setBar(true)
        }
    }

    private var dialogUp: Bool {
        if takenOver != nil { return true }
        if case .reconnecting = phase { return true }
        return false
    }

    /// « La connexion est coupée », « Reprendre la main » : la manette conduit la
    /// fenêtre, et rien d'elle ne part à l'ordinateur.
    private func followDialog() {
        let up = dialogUp
        guard up != (dialogPad != nil), phase != .ended else { return }
        if up {
            deck.clear()
            engine?.setGamepadCaptured(true)
            if DialogPad.connected { padMode = true }
            dialogPad = DialogPad { [weak self] in self?.dialogKey($0) }
        } else {
            dialogPad?.stop()
            dialogPad = nil
            padMode = false
            engine?.setGamepadCaptured(false)
        }
    }

    private func dialogKey(_ key: PadKey) {
        // Plusieurs ordinateurs : la fenêtre qui est devant.
        guard NSApp.isActive, NSApp.keyWindow.map(owns) ?? false else { return }
        answerDialog(key)
    }

    private func answerDialog(_ key: PadKey) {
        // Le premier geste montre où l'on est ; le suivant agit.
        guard padMode else { padMode = true; return }
        // Cran : seulement si le choix a bougé.
        let before = deck.current
        defer { if deck.current != before { UISounds.shared.play(.notch) } }
        switch key {
        case .left: deck.move(-1, 0)
        case .right: deck.move(1, 0)
        case .up: deck.move(0, -1)
        case .down: deck.move(0, 1)
        case .accept: deck.press()
        case .back: break
        }
    }

    private func gamepadNavigate(_ key: PadKey) {
        // La liste des raccourcis ouverte : B la ferme, le reste n'y fait rien.
        if shortcuts != nil {
            if key == .back { closeShortcuts() }
            return
        }
        // Une fenêtre centrale : l'app lit la manette elle-même (`DialogPad`).
        guard padMode, dialogPad == nil else { return }
        switch key {
        case .left: deck.move(-1, 0)
        case .right: deck.move(1, 0)
        case .up: deck.move(0, -1)
        case .down: deck.move(0, 1)
        case .accept: deck.press()
        case .back: if panel != nil { closePanel() } else { setBar(false) }
        }
    }

    /// Change de profil en cours de session : le cœur change le débit en
    /// direct, ou relance l'image si le 4:4:4, le format ou le transport
    /// changent (une seconde environ) ; le repli de la session repart de zéro.
    func select(_ profile: Profile) {
        // Un invité ou un ami ne change rien chez l'hôte : ni profil, ni réglages.
        guard !isVisitor, profile != host.settings.profile else { return }
        commit { $0.settings.apply(profile) }
        // Un profil choisi en session reprend la main sur « Passer en HEVC ».
        codecOverride = nil
        // Multi-écrans : le nombre d'écrans suit le profil tout de suite (le
        // cœur refait la session s'il change).
        updateExpectedScreens()
        engine?.setSettings(engineSettings)
        applyUpscale()
    }

    /// Les réglages de l'image, pour le cœur (il calcule le débit du mode).
    /// `wired` : ce Mac est relié par câble, pour « Auto » et PyroWave
    /// (docs/pyrowave-client-mac.md).
    private var engineSettings: SessionEngine.Settings {
        host.settings.engineSettings(codecOverride: codecOverride)
    }

    // MARK: - PyroWave

    /// « Passer en HEVC » : le format de cette session seulement ; le choix
    /// de l'ordinateur (PyroWave) reste dans ses réglages.
    private var codecOverride: VideoCodec?
    /// Le format que la Station envoie vraiment (dernier paquet de codec).
    @Published private(set) var receivedCodec: VideoCodec?
    /// Le bandeau du début de session (« PyroWave en Wi-Fi ») ou celui du
    /// réseau qui sature (« Le réseau sature ») est affiché.
    @Published private(set) var pyrowaveBanner = false
    /// Le bandeau affiché est celui du réseau qui sature.
    @Published private(set) var pyrowaveStrained = false
    private var pyrowaveBannerDone = false
    private var pyrowaveBannerClose: DispatchWorkItem?
    /// Le bandeau affiché est celui du profil Auto sur un autre réseau que
    /// celui du test (même forme, 8 s ou la croix ; docs/link-ui.md).
    @Published private(set) var autoNetworkBanner = false
    private var autoNetworkBannerDone = false
    /// La définition ramenée par le cœur pour tenir dans le débit
    /// (`VideoStats.lowered`, Statistiques) ; nil sans.
    @Published private(set) var lowered: LoweredMode?
    private var linkObserver: NSObjectProtocol?

    /// Comment ce Mac joint l'ordinateur : câble, Wi-Fi, relais.
    var pyrowaveLink: PyroWaveLink {
        #if DEBUG
        if let demoLink { return demoLink }
        #endif
        return PyroWaveLink(wired: NetworkLink.shared.wired, relay: path.viaRelay)
    }
    #if DEBUG
    private var demoLink: PyroWaveLink?
    /// Démonstration : l'agrandissement, sans image.
    var demoUpscale: UpscaleRule?
    #endif

    /// La puce ambre de la barre : l'image est en PyroWave sans câble ou par le relais.
    var pyrowaveChip: String? {
        receivedCodec == .pyrowave && pyrowaveLink != .cable ? PyroWaveText.chip(pyrowaveLink) : nil
    }

    /// Le format reçu, la définition ramenée, et le bandeau du début
    /// (PyroWave choisi à la main, en Wi-Fi ou par le relais, une fois par session).
    private func followCodec(_ stats: VideoStats) {
        guard let engine else { return }
        let codec = engine.receivedCodec
        if codec != receivedCodec { receivedCodec = codec }
        if stats.lowered != lowered { lowered = stats.lowered }
        // Auto, sur un autre réseau (ou par le relais) que celui du test : une fois, au début.
        if !autoNetworkBannerDone, !pyrowaveBanner {
            autoNetworkBannerDone = true
            if !isVisitor, AppModel.shared.store.autoOtherNetwork(host, viaRelay: path.viaRelay) { showAutoNetworkBanner() }
        }
        guard !pyrowaveBannerDone, codec == .pyrowave, host.settings.codec == .pyrowave, pyrowaveLink != .cable else { return }
        showPyroWaveBanner()
    }

    /// Titre du bandeau : « PyroWave en Wi-Fi » / « … hors de chez vous »,
    /// ou « Le réseau sature ».
    var pyrowaveBannerTitle: String {
        pyrowaveStrained ? PyroWaveText.strained : PyroWaveText.chip(pyrowaveLink)
    }

    private func showAutoNetworkBanner() {
        KyberLog.app.notice("profil Auto : autre réseau que celui du test")
        autoNetworkBanner = true
        withAnimation(Theme.easeOut) { pyrowaveBanner = true }
        pyrowaveBannerClose?.cancel()
        let close = DispatchWorkItem { [weak self] in self?.closePyroWaveBanner() }
        pyrowaveBannerClose = close
        DispatchQueue.main.asyncAfter(deadline: .now() + PyroWaveSession.bannerSeconds, execute: close)
    }

    /// « Refaire le test » (bandeau, réglages) ou Auto choisi sans test : le
    /// panneau du test s'ouvre à la fin de la session (le test mesure le réseau libre).
    func runAutoTest() {
        if autoNetworkBanner { closePyroWaveBanner() }
        AppModel.shared.autoTest.openAfterSession(host)
        showHint(.notice(AutoText.afterSession), after: 0, for: PyroWaveSession.bannerSeconds)
    }

    private func showPyroWaveBanner(strained: Bool = false) {
        pyrowaveBannerDone = true
        autoNetworkBanner = false
        pyrowaveStrained = strained
        withAnimation(Theme.easeOut) { pyrowaveBanner = true }
        // Un bandeau qui en remplace un autre garde ses 8 s.
        pyrowaveBannerClose?.cancel()
        let close = DispatchWorkItem { [weak self] in self?.closePyroWaveBanner() }
        pyrowaveBannerClose = close
        DispatchQueue.main.asyncAfter(deadline: .now() + PyroWaveSession.bannerSeconds, execute: close)
    }

    /// Le cœur dit que le réseau sature en PyroWave depuis 5 s (une fois par
    /// session, hôte seulement) : « Le réseau sature », « Passer en HEVC ».
    private func pyrowaveStrainedNotice() {
        guard !isVisitor, codecOverride == nil else { return }
        KyberLog.app.notice("PyroWave : le réseau sature, « Passer en HEVC » proposé")
        showPyroWaveBanner(strained: true)
    }

    /// La croix du bandeau.
    func closePyroWaveBanner() {
        guard pyrowaveBanner else { return }
        withAnimation(Theme.easeOut) { pyrowaveBanner = false }
        pyrowaveBannerRect = .zero
    }

    /// PyroWave : « Définition ramenée à {l} × {h} pour tenir dans {n} Mbit/s. »
    /// (texte du cœur, langue de l'app) en rappel en haut de l'image ; les
    /// Statistiques suivent `VideoStats.lowered` ; rien quand elle revient.
    private func resolutionLowered(_ mode: LoweredMode?, _ text: String?) {
        guard let mode else { return }
        KyberLog.app.notice("PyroWave : définition ramenée à \(mode.width)×\(mode.height) (\(mode.mbps) Mbit/s)")
        showHint(.notice(text ?? PyroWaveRules.loweredText(width: mode.width, height: mode.height, refresh: mode.refresh, mbps: mode.mbps)), after: 0, for: PyroWaveSession.bannerSeconds)
    }

    /// « Passer en HEVC » : l'image repart en HEVC pour cette session.
    func switchToHEVC() {
        guard !isVisitor, codecOverride == nil else { return }
        codecOverride = DecoderCapabilities.current.hevc ? .hevc : .h264
        closePyroWaveBanner()
        KyberLog.app.notice("PyroWave : passage en HEVC pour cette session")
        engine?.setSettings(engineSettings)
    }

    /// Le débit que ce Mac sait tenir (vitesse de son interface) et son
    /// câble, donnés au cœur au départ puis à chaque changement de lien :
    /// « Auto » et la définition ramenée de PyroWave.
    private func followLink() {
        guard !isVisitor else { return }
        if linkObserver == nil {
            linkObserver = NotificationCenter.default.addObserver(forName: NetworkLink.changed, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated {
                    guard let self, self.isLive else { return }
                    self.engine?.setSettings(self.engineSettings)
                    self.followLink()
                }
            }
        }
        let wired = NetworkLink.shared.wired
        DispatchQueue.global(qos: .utility).async { [weak self] in
            let mbps = LinkRate.usableMbps(wired: wired)
            DispatchQueue.main.async {
                guard let self, self.isLive else { return }
                KyberLog.app.notice("lien : \(mbps.map { "\($0) Mbit/s" } ?? "débit inconnu", privacy: .public)")
                self.engine?.setLinkMbps(mbps)
            }
        }
    }

    // MARK: - Déroulé

    func start() {
        let settings = self.settings
        // L'écran où s'ouvre la fenêtre : celui de l'accueil, ou de la fenêtre active.
        let current: NSScreen
        switch opening {
        case let .first(home): current = home?.screen ?? NSScreen.main ?? NSScreen.screens[0]
        case let .next(anchor): current = anchor?.screen ?? NSScreen.main ?? NSScreen.screens[0]
        }
        // Multi-écrans : le cœur décide du nombre d'écrans (réglage, profil,
        // Station) ; plusieurs, la fenêtre passe sur l'écran principal, et
        // chaque autre écran pris a sa fenêtre.
        let devices = deviceScreens(current: current)
        var request = devices.request
        // Une session de plus : sa fenêtre, cadre et mode, règle du cœur.
        if !isFirst { extraWindow = SessionEngine.extraSessionWindow(request) }
        // Un invité n'a qu'un écran : celui de l'hôte, sans écran virtuel ni plan.
        // Une session qui vient d'un autre appareil n'a que son écran principal.
        let plan = isVisitor || passage != nil ? nil : SessionEngine.sessionPlan(request, profile: settings.profile?.rawValue,
                                                             virtualDisplay: settings.display != .physical, codec: settings.codec)
        let primary = plan != nil ? devices.screens.first : nil
        deviceScreens = devices.screens
        expectedScreens = plan?.count ?? 1
        openWindow(on: primary)
        // « Cet écran » : celui où est maintenant la fenêtre (l'écran
        // principal, sauf une fenêtre déjà en plein écran ailleurs).
        let mainID = (window?.screen).flatMap(DisplayInfo.displayID)
        request.current = deviceScreens.firstIndex { DisplayInfo.displayID($0) == mainID } ?? request.current
        screensRequest = request
        if let plan {
            for p in plan where surface(forDevice: p.device) == nil {
                addSurface(for: deviceScreens[p.device])
            }
        }
        // Un invité n'a pas de compte : le code a suffi (un ami : le prêt).
        let password = isVisitor && near == nil ? "" : store.password(for: host)
        guard let password else {
            fail(String(localized: "mot de passe introuvable dans le Trousseau"))
            return
        }
        let screen = window?.screen ?? primary ?? current
        let mode = wantedMode(settings, on: screen)
        startedAudio = settings.audio
        startedClipboard = settings.clipboard
        modeLabel = "\(mode.width) × \(mode.height) · \(mode.refresh) Hz"
        streamMode = mode
        requested = ScreenMode(width: mode.width, height: mode.height, refresh: mode.refresh)
        virtualDisplay = settings.display != .physical

        // Regarder : la personne entre d'abord dans le partage de l'ordinateur
        // (« Préparation de l'écran »), puis la session est celle d'un invité.
        if let watchHost, guest == nil {
            phase = .preparing
            let quality = shareQuality
            let device = DisplayInfo.shareScreen(window?.screen ?? screen)
            Task { [weak self] in
                guard let accounts = self?.store.accounts else { return }
                do {
                    let found = try await accounts.watch(watchHost, quality: quality, screen: device)
                    guard let self, self.isLive, self.phase != .ending else {
                        Share.leave(found)
                        return
                    }
                    self.guest = found
                    self.shareRole = found.role
                    self.launch(settings: settings, password: password, mode: mode, request: request)
                } catch {
                    guard let self, self.isLive, self.phase != .ending else { return }
                    let text = ShareJoinModel.text(error)
                    self.shareEndText = text
                    self.fail(text)
                }
            }
            return
        }

        // Prêt de l'ordinateur : l'emprunt d'abord (« Préparation de
        // l'ordinateur », ou « En attente de {hôte}… »), avec l'écran de ce Mac ;
        // la session se connecte une fois le prêt obtenu.
        if let flow = borrowFlow, loan == nil {
            phase = .preparing
            borrowWatch = flow.objectWillChange.sink { [weak self] _ in self?.objectWillChange.send() }
            flow.onReady = { [weak self] loan in
                guard let self, self.isLive, self.phase != .ending else {
                    Lend.leave(loan)
                    return
                }
                // L'hôte a dit oui.
                if self.awaited { UISounds.shared.play(.key) }
                self.loan = loan
                self.host.name = LendText.computerOf(loan.host)
                self.window?.title = self.title
                self.launch(settings: settings, password: password, mode: mode, request: request)
            }
            flow.onFailed = { [weak self] text in
                guard let self, self.isLive else { return }
                self.lendEndText = text
                self.fail(text)
            }
            #if DEBUG
            if AppModel.demo, BorrowedStore.trial == nil { return }
            #endif
            let hdr = HDRDisplay.isHDR(window?.screen) && host.settings.hdr
            flow.start(screen: LendScreen(width: mode.width, height: mode.height, refresh: mode.refresh, hdr: hdr,
                                          luminance: HDRCalibrationStore.session(.current(window?.screen), hdr: hdr)))
            return
        }
        launch(settings: settings, password: password, mode: mode, request: request)
    }

    /// La session du cœur : celle de l'ordinateur, d'un invité ou d'un ami qui emprunte.
    private func launch(settings: ConnectionSettings, password: String, mode: (width: Int, height: Int, refresh: Int), request: SessionEngine.DeviceScreens) {
        let engine = SessionEngine(view: streamView)
        engine.onPhase = { [weak self] in self?.phaseChanged($0) }
        engine.onNotice = { [weak self] in self?.notice($0) }
        engine.onCameraOffer = { [weak self] offered in
            guard let self else { return }
            cameraOffered = offered
            if offered {
                cameras = CameraCapture.cameras()
                if host.cameraOffered != true { commit { $0.cameraOffered = true } }
            }
        }
        engine.onCameraState = { [weak self] in self?.cameraState = $0 }
        engine.onCameraNotice = { [weak self] text in self?.showHint(.notice(text, .cam), after: 0, for: 4) }
        engine.onDisplays = { [weak self] in self?.screens = $0 }
        engine.onShownDisplay = { [weak self] in self?.shownDisplay = $0.id }
        engine.onMode = { [weak self] mode, virtualDisplay in
            guard let self else { return }
            self.streamMode = (mode.width, mode.height, mode.refresh)
            self.modeLabel = "\(mode.width) × \(mode.height) · \(mode.refresh) Hz"
            self.virtualDisplay = virtualDisplay
            // L'écran a suivi la fenêtre : c'est ce mode-là qui est demandé maintenant.
            if self.follower != nil, self.requestedBeforeAdapt == nil { self.requested = ScreenMode(width: mode.width, height: mode.height, refresh: mode.refresh) }
        }
        engine.onVideoStats = { [weak self] stats in
            guard let self else { return }
            self.followNetwork(stats)
            self.followCodec(stats)
            self.heldLosses.frames += stats.lostFrames
            self.heldLosses.packets += stats.lostPackets
            // Ancien dessin, écran à cadence variable : les mesures s'arrêtent tant que la couche se voit.
            guard !(self.stillOnVideo && self.chrome?.isHidden == false) else { return }
            self.stats = stats
            if let ms = stats.latencyMs {
                self.latencyHistory.append(ms)
                if self.latencyHistory.count > 40 { self.latencyHistory.removeFirst() }
            }
            self.statsHistory.append(stats)
            if self.statsHistory.count > 30 { self.statsHistory.removeFirst() }
            self.sessionLosses.frames += self.heldLosses.frames
            self.sessionLosses.packets += self.heldLosses.packets
            self.heldLosses = (0, 0)
        }
        engine.onLowered = { [weak self] mode, text in self?.resolutionLowered(mode, text) }
        engine.onPyroWaveStrained = { [weak self] in self?.pyrowaveStrainedNotice() }
        engine.onEncoderCeiling = { [weak self] mbps in
            guard let self, !self.isVisitor else { return }
            self.commit { $0.settings.encoderMax = mbps }
        }
        engine.setUpscale(host.settings.upscaleSettings)
        engine.onUpscaleCut = { [weak self] in self?.showHint(.notice(UpscaleRule.cutNotice, .ecran), after: 0, for: 6) }
        engine.onAudioStats = { [weak self] in if let self, !(self.stillOnVideo && self.chrome?.isHidden == false) { self.audioStats = $0 } }
        engine.onGamepadCombo = { [weak self] in self?.gamepadCombo() }
        engine.onGamepadNavigate = { [weak self] in self?.gamepadNavigate($0) }
        engine.onScreens = { [weak self] in self?.screensTaken($0, $1) }
        engine.onScreenStuck = { [weak self] in self?.screenStuck($0) }
        engine.onScreenImage = { [weak self] index in
            // Un écran arrêté garde sa ligne.
            guard let self, !self.stuckSurfaces.values.contains(index) else { return }
            // Une seule fenêtre : celle de la session, quel que soit l'écran nommé.
            (self.extraSurfaces.isEmpty ? self.mainSurface : self.surface(forDevice: index))?.backdrop.isHidden = true
        }
        engine.onPicture = { [weak self] in
            guard let self else { return }
            self.pictureSeen = true
            self.reveal()
        }
        engine.onGameFullscreen = { [weak self] game in
            guard let self, game != self.pcGame else { return }
            KyberLog.app.notice("ordinateur : \(game ? "jeu en plein écran" : "pas de jeu en plein écran", privacy: .public)")
            self.pcGame = game
        }
        // KyberNow Share : la liste des invités (hôte), le rôle et la fin (invité).
        engine.onGuests = { [weak self] in self?.share.heartbeat($0) }
        share.onRequest = { [weak self] in self?.requestArrived($0) }
        engine.onShareRole = { [weak self] role, previous in self?.shareRoleChanged(role, previous: previous) }
        engine.onShareEnd = { [weak self] kind, text in
            self?.shareEndKind = kind
            self?.shareEnded(text)
        }
        engine.onShareImage = { [weak self] image, _, notice in self?.shareImageChanged(image, notice: notice) }
        // Prêt de l'ordinateur : la vue du prêt (hôte), le préavis et la fin (ami).
        engine.onLend = { [weak self] view in
            guard let self else { return }
            self.lend.heartbeat(view)
            self.store.setLend(view, for: self.host.id)
            self.updateCompositing()
        }
        lend.onRequest = { [weak self] in self?.lendRequestArrived($0) }
        engine.onLendNotice = { [weak self] notice, text in self?.lendNoticed(notice, text: text) }
        engine.onLendEnd = { [weak self] end, text in self?.lendEnded(end, text: text) }
        // Enregistrement : l'état de la barre et du menu de l'icône, et l'avis bref du cœur.
        engine.onRecording = { [weak self] state, notice in self?.recordingChanged(state, notice: notice) }
        engine.onIdle = { [weak self] in self?.idleChanged($0) }
        engine.onIdleEnd = { [weak self] in self?.idleEnded = $0 }
        watchPresence()
        engine.onRoute = { [weak self] in self?.routeChanged($0) }
        engine.onDirect = { [weak self] in self?.directPath = $0 }
        engine.onDirectNotice = { [weak self] in self?.showHint(.notice($0, self?.path.transport == .directAway ? .vite : .globe), after: 0, for: 4) }
        engine.onTitle = { [weak self] in self?.titleChanged($0) }
        engine.onPassage = { [weak self] in
            guard let self else { return }
            switch $0 {
            case .taken: self.store.imagery.settle(self.host, kept: true)
            case let .failed(why): self.notPassed = why; self.store.imagery.settle(self.host, kept: false)
            default: break
            }
        }
        engine.onMoved = { [weak self] in self?.moved = $0 }
        engine.onMicrophone = { [weak self] in self?.microphoneChanged($0) }
        engine.onHDR = { [weak self] screens in
            guard let self else { return }
            KyberLog.app.notice("HDR des écrans de la session : \(screens.map { $0 ? "oui" : "non" }.joined(separator: ", "), privacy: .public)")
            self.hdrScreens = screens
        }
        self.engine = engine
        clearStuck()
        // Derrière le bloc, la vidéo se décode sans se présenter ; `onHand` la laisse paraître.
        engine.setCovered(revealedAt == nil && !scene.isHidden ? streamView : nil)
        syncEngineViews()
        if !isVisitor {
            share.setConsole(store.console(for: host))
            lend.setConsole(store.console(for: host))
        }

        var console = host.address
        #if DEBUG
        // Démonstration avec `-demoCore YES` : une vraie session du cœur (pour
        // le registre des sessions), vers une adresse de documentation que rien
        // ne route (RFC 5737) : jamais une Station, elle échoue au bout de 5 s.
        // Sauf la Station d'essai déclarée (`KN_ESSAI_STATION`) : une vraie session.
        if AppModel.demo, host.id != store.trialHost { console = "192.0.2.1" }
        #endif
        var params: SessionEngine.Params
        if let loan {
            // Un ami : la Station du prêt, sur l'écran virtuel qu'elle a fait pour ce Mac.
            params = SessionEngine.Params(borrower: loan, audioChannels: settings.audio.channels, settings: engineSettings)
        } else if let guest {
            // Un invité : la Station qui a accepté le code, sans compte ni écran virtuel.
            params = SessionEngine.Params(guest: guest, audioChannels: settings.audio.channels, settings: engineSettings)
        } else {
            params = SessionEngine.Params(
                host: console, consolePort: host.consolePort, username: host.username, password: password,
                consoleFingerprint: host.consoleFingerprint,
                mode: SessionEngine.Mode(width: mode.width, height: mode.height, refresh: mode.refresh),
                audioChannels: settings.audio.channels, virtualDisplay: virtualDisplay, settings: engineSettings
            )
            params.clipboard = settings.clipboard
            params.screens = passage == nil ? request : nil
            // Hors de chez soi : le réseau d'abord, puis le relais si l'accès est actif.
            params.relay = host.sessionRelay
            // Un ordinateur d'un compte KyberNow : le compte et sa Station, sans compte Kyber.
            params.account = store.sessionAccount(for: host)
            params.near = near ?? passage
        }
        // Par le relais, une fin faute de joindre l'ordinateur le dit avec son nom (l'ordinateur du partage pour un invité).
        params.computerName = host.name
        params.title = isBorrower ? nil : wantedTitle?.id
        params.autoReconnect = settings.autoReconnect
        params.direct = settings.direct
        params.gamepadAsXbox360 = settings.gamepad == .xbox360
        params.padView = startPadView.rawValue
        // Pour toute la session : jamais basculée sur une couche affichée. Un changement vaut à la suivante.
        params.vsync = settings.vsync
        // HDR : l'écran de ce Mac qui reçoit la session (multi-écrans : `screens.list[i].hdr`),
        // et ce que la Station en dit ; le cœur décide avec le choix de l'ordinateur.
        updateDeviceHDR()
        params.screenHDR = HDRDisplay.isHDR(window?.screen)
        // Ses lumières (automatiques ou réglées à l'œil) : la session les garde jusqu'à la fin.
        params.screenLuminance = HDRCalibrationStore.session(.current(window?.screen), hdr: params.screenHDR)
        params.hdrOffer = store.status[host.id]?.info?.hdr
        // Inscrite au registre des sessions du cœur dès son départ (plusieurs ordinateurs).
        params.focusName = host.name
        // Le micro retenu pour cet ordinateur, si le système le permet encore ;
        // autorisation retirée depuis : coupé pour cette session, avec l'avis.
        params.microphone = settings.microphone && MicrophoneAccess.status == .granted
        if settings.microphone, MicrophoneAccess.status == .denied {
            micUI.denied()
            showHint(.notice(MicText.permission), after: 2, for: 6)
        }
        refreshMic()
        // « Stylet : Pression / Souris » retenu pour cet ordinateur.
        params.penMode = host.settings.pen
        KyberLog.app.notice("session : \(mode.width)×\(mode.height) à \(mode.refresh) Hz, son \(settings.audio.channels) canaux, \(settings.consoleProfile, privacy: .public)")
        do {
            try engine.start(params)
            if !isVisitor { extraDisplayChanged(AppModel.shared.near.center.extras[host.id.uuidString]) }
            // PyroWave : le débit du lien, juste après le démarrage (définition ramenée).
            followLink()
            followWindow()
        } catch SessionEngine.StartError.tooManyComputers {
            fail(LinkText.computersLimit)
        } catch {
            fail(error.localizedDescription)
        }
    }

    /// Les états du cœur : l'image n'apparaît qu'après `revealDelay`, les
    /// fins voulues et les fins en erreur se séparent ici.
    private func phaseChanged(_ p: SessionEngine.Phase) {
        // Après `end()` : un état déjà en file (connexion, reprise, image) ne
        // fait pas revivre la session ; seule sa fin dans le cœur compte.
        var incomingIsEnded = false
        if case .ended = p { incomingIsEnded = true }
        if SessionRules.ignoresAfterEnd(ending: phase == .ending || phase == .ended, incomingIsEnded: incomingIsEnded) { return }
        if case .failed = phase {
            // Échec dit par l'app (registre plein…) : la session du cœur finit
            // quand même ; plus rien à attendre d'elle (fin de l'app).
            if case let .ended(error, _) = p, !coreEnded {
                coreEnded = true
                endError = endError ?? error
                // Finie d'ailleurs : la raison est sûre maintenant.
                if takenOver != nil {
                    if let error, !error.isEmpty { takenOver?.reason = error.prefix(1).uppercased() + error.dropFirst() }
                    takenOver?.known = true
                }
                onEnded?(self)
            }
            return
        }
        engineStreaming = p == .streaming
        if p != .connecting { stationRestarting = false }
        switch p {
        case .preparing:
            // En session : la connexion reprend à sa première étape (écrans
            // de ce Mac ou profil changés), sur l'écran principal ; chaque
            // écran retrouve le fond de la connexion jusqu'à sa première image.
            if revealedAt != nil, phase != .preparing {
                setBar(false)
                replanning = true
                showBackdrops()
                if let primary = surface(forDevice: 0) ?? mainSurface { moveChrome(to: primary) }
            }
            phase = .preparing
            tell(.preparing)
        case .connecting:
            phase = .connecting
            tell(.connecting)
        case .starting:
            if revealedAt == nil || replanning { phase = .starting }
            tell(.firstImages)
        case .streaming:
            guard revealedAt == nil else {
                replanning = false
                phase = .streaming
                if let since = droppedAt {
                    droppedAt = nil
                    let n = max(1, Int(Date().timeIntervalSince(since).rounded()))
                    showHint(.notice(Ecran.session("connectionLost.youreBackAfterAS", ["n": "\(n)"]), .ok), after: 0.2, for: 4.2)
                }
                return
            }
            phase = .starting
            DispatchQueue.main.asyncAfter(deadline: .now() + Self.revealDelay) { [weak self] in
                self?.settled = true
                self?.reveal()
            }
        case let .reconnecting(attempt, _):
            if droppedAt == nil {
                droppedAt = Date()
                // Plus tard, le flux coupé n'aurait plus d'image à garder.
                lastSeen = engine?.snapshot(maxWidth: 1600)
                setBar(false)
                clearShortcuts()
                Self.announce(Ecran.session("connectionLost.theConnectionDropped"))
            }
            phase = .reconnecting(attempt)
        case .ending:
            guard phase != .ending, phase != .ended else { break }
            endedByComputer = true
            // Avant la première image, sans « Se déconnecter » demandé : la
            // connexion a échoué (mot de passe, refus, certificat, Kyber…).
            // La capsule de la connexion reste ; `ended` en dit la raison
            // (« La connexion a échoué »), comme sur Windows et Linux.
            if revealedAt == nil { break }
            // Passée à un autre appareil : l'image rentre dans le bloc, et se reprend d'ici.
            if let moved {
                fail(Ecran.session("continueOn.theSessionContinuesOn", ["n": moved.name]))
                return
            }
            // Fermée faute d'activité : ni une panne, ni l'hôte.
            if let idleEnded, !isBorrower {
                idleCleared()
                fail(idleEnded.text)
                return
            }
            // Un invité dont l'hôte a arrêté ou retiré le partage : la raison
            // reste à l'écran (jamais « Reprendre la main »), pas de passage qui se referme.
            if isGuest, let reason = shareEndText {
                fail(reason)
                return
            }
            // Un ami : la fin du prêt (« {hôte} a repris l'ordinateur. ») reste à
            // l'écran, avec « Fermer » ; rendu, le passage se referme.
            if isBorrower, let reason = lendEndText {
                fail(reason)
                return
            }
            // La connexion perdue pendant un prêt : « Revenir », tant qu'il tient encore.
            if canComeBack {
                fail(String(localized: "l'ordinateur prêté ne répond plus"))
                watchLoan()
                return
            }
            // Fin demandée par la console, un autre appareil, ou connexion perdue
            // sans reprise : l'image reste, et la personne choisit.
            // Le réseau perdu : la raison suit, l'accueil la dit (« La session s'est arrêtée »).
            if isVisitor || droppedAt != nil { end() } else { lendOrTakenOver() }
        case let .ended(error, report):
            if phase != .ending, phase != .ended { endedByComputer = true }
            endError = error
            defer {
                coreEnded = true
                onEnded?(self)
            }
            if let error, phase != .ending, phase != .ended {
                fail(error)
                return
            }
            // La Station dit encore si l'ordinateur est prêté : la fin attend sa réponse.
            if !askingLoan, phase != .ending, phase != .ended { end() }
            closing.displayRestored = report?.displayRestored ?? false
            closing.audioRestored = report?.audioRestored ?? false
            closing.error = error ?? report?.error
            closing.done = true
            if let stopReason { onStopped?(host, stopReason) }
            // Le bilan d'Admin seulement : sans lui (Admin injoignable, session
            // jamais préparée), rien à dire des écrans ni du son sur l'accueil.
            if report != nil { onReport?(host, closing) }
        }
    }

    // MARK: - Hors de chez soi

    /// Le chemin de la session a changé (au départ, puis toutes les 5 s au plus
    /// s'il change) : la puce « Par le relais » suit. Par le relais, le partage de
    /// l'hôte passe aussi par lui (Admin n'est plus joignable sur le réseau).
    private func routeChanged(_ info: RouteInfo) {
        guard isLive, phase != .ending, info != path else { return }
        let wasRelay = path.viaRelay
        path = info
        if info.viaRelay != wasRelay, !isVisitor {
            share.setConsole(store.console(for: host, route: info.viaRelay ? .relay : .direct))
            lend.setConsole(store.console(for: host, route: info.viaRelay ? .relay : .direct))
            // Par le relais, l'app ne redémarre ni ne met à jour la Station (réglages, menu).
            store.setSessionViaRelay(host, info.viaRelay)
        }
    }

    // MARK: - KyberNow Share

    /// L'hôte a changé les droits de l'invité (« Vous pouvez jouer à la
    /// manette. ») ; au départ (`previous` nil), le rôle seulement.
    private func shareRoleChanged(_ role: ShareRole, previous: ShareRole?) {
        // Une session finie, ou qui se ferme, n'affiche plus rien.
        guard isLive, phase != .ending else { return }
        shareRole = role
        // Sans le clavier et la souris, rien ne part vers l'ordinateur : le
        // pointeur du Mac n'est plus capturé (souris des jeux) ; avec, le choix
        // de la barre reprend.
        for view in allViews { view.mouseMode = role.keyboardAndMouse ? host.settings.mouse.streamMode : .desktop }
        if let text = ShareText.roleNotice(role, previous: previous) {
            showHint(.notice(text, .pad), after: 0, for: 4)
        }
    }

    /// Fin par le partage : « {hôte} a arrêté le partage. », « {hôte} vous a
    /// retiré du partage. » ; le texte vient du cœur. Dit avant `.ending`.
    private func shareEnded(_ text: String) {
        shareEndText = text
    }

    /// « Qualité de l'image » dans la barre : le cœur relance l'image de
    /// l'invité seulement (jamais celle de l'hôte) ; la qualité est retenue
    /// pour la fois suivante. La qualité reçue est inconnue jusqu'à
    /// `on_share_image` : la barre dit d'ici là la qualité choisie.
    func setShareQuality(_ quality: ShareQuality) {
        guard isGuest, isLive, phase != .ending, quality != shareQuality else { return }
        shareQuality = quality
        shareImage = nil
        GuestQuality.remember(quality)
        engine?.setShareQuality(quality)
    }

    /// Le format de l'image reçue : celui de son image (un invité), à défaut
    /// celui de l'hôte, sinon celui des réglages.
    var imageCodec: VideoCodec { receivedCodec ?? shareImage?.codec ?? guest?.codec ?? host.settings.codec }

    /// L'image que reçoit l'invité a changé (au départ, ou après un changement
    /// de qualité, un retard, une limite de l'ordinateur) ; l'avis du cœur
    /// (« Image allégée pour suivre. ») s'affiche en capsule comme les autres.
    private func shareImageChanged(_ image: ShareImage, notice: String?) {
        guard isGuest, isLive, phase != .ending else { return }
        shareImage = image
        if let notice, !notice.isEmpty { showHint(.notice(notice), after: 0, for: 4) }
    }

    /// Les avis du cœur, en capsules.
    private func notice(_ n: SessionEngine.Notice) {
        switch n {
        case .relaunched:
            showHint(.notice(String(localized: "L'image a été relancée.")), after: 0, for: 4)
        case let .modeChanged(width, height, back):
            streamMode = (width, height, streamMode.refresh)
            modeLabel = "\(width) × \(height) · \(streamMode.refresh) Hz"
            var text = back ? String(localized: "L'ordinateur est revenu en \(LinkFormat.dims(width, height)).") : String(localized: "L'ordinateur est passé en \(LinkFormat.dims(width, height)).")
            if let offer = modeRestoreOffer { text += " " + String(localized: "« \(offer) » dans la barre.") }
            showHint(.notice(text), after: 0, for: 5)
        case let .fallback(level, mbps):
            showHint(.fallback(level == 1 ? String(localized: "L'image ne passait pas : débit ramené à \(mbps) Mbit/s pour cette session.") : String(localized: "L'image ne passait pas : 4:2:0 pour cette session.")), after: 0, for: 6)
        case let .adapting(width, height):
            showHint(.notice(String(localized: "Adaptation de l'image à \(LinkFormat.dims(width, height))…")), after: 0, for: 3)
        case let .adapted(width, height):
            requestedBeforeAdapt = nil
            showHint(.notice(String(localized: "Image adaptée à \(LinkFormat.dims(width, height)).")), after: 0, for: 4)
            // L'écran a pu changer encore pendant l'adaptation.
            checkScreenMode()
        case let .adaptFailed(message):
            // L'ancien mode reste celui demandé (reconnexion, écran virtuel perdu).
            // Un autre changement a pu réussir entre-temps : le mode en place fait foi.
            requested = ScreenMode(width: streamMode.width, height: streamMode.height, refresh: streamMode.refresh)
            requestedBeforeAdapt = nil
            showHint(.fallback(String(localized: "L'écran de l'ordinateur n'a pas pu être adapté : \(message)")), after: 0, for: 6)
        case let .restoreOffer(mode):
            modeRestoreOffer = mode.map { String(localized: "Remettre \(LinkFormat.dims($0.width, $0.height))") }
        case .stationRestarting:
            stationRestarting = true
            tell(.restarting)
            restartedStation = true
        case let .hdrRefused(text):
            // Windows a refusé le HDR : une fois par session ; le texte du cœur.
            showHint(.notice(text), after: 0, for: 6)
        }
    }

    // MARK: - Écran de ce Mac

    /// Les écrans changent par rafales (branchement, réveil, plein écran qui
    /// se recale) : on attend qu'ils se posent.
    private func screensChanged() {
        // HDR : tout de suite (fenêtre glissée sur un autre écran, écran branché).
        if isLive { updateDeviceHDR() }
        // Le tracé aussi : il dépend de la cadence de l'écran, et la connexion peut durer sans rien annoncer.
        updateCompositing()
        screenCheck?.cancel()
        screenCheck = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(800))
            guard let self, !Task.isCancelled else { return }
            self.screenCheck = nil
            // macOS peut avoir annoncé un instant une cadence fixe.
            self.updateCompositing()
            // Le cœur reçoit les écrans à jour : il refait la session si le
            // nombre ou la disposition change (multi-écrans).
            if self.isLive, !self.isVisitor, let request = self.refreshDeviceScreens() {
                self.updateExpectedScreens()
                self.engine?.setScreens(request)
            }
            self.refitWindowIfNeeded()
            self.followScreens()
            if !self.multiScreen { self.checkScreenMode() }
        }
    }

    /// Écran de la fenêtre débranché : macOS la passe sur un écran restant,
    /// mais une fenêtre en plein écran peut y garder la taille et la place de
    /// l'ancien. On sort du plein écran, on la pose sur l'écran principal et
    /// on y revient en plein écran. Fenêtre restée hors de tout écran : recentrée.
    private func refitWindowIfNeeded() {
        // Avant l'image, la fenêtre peut être encore en train de passer en plein écran.
        guard let window, !refitting, revealedAt != nil, phase != .ending, phase != .ended else { return }
        let screens = NSScreen.screens
        guard let main = NSScreen.main ?? screens.first else { return }
        if window.styleMask.contains(.fullScreen) {
            if let screen = window.screen, abs(window.frame.width - screen.frame.width) < 2,
               screen.frame.insetBy(dx: -1, dy: -1).contains(window.frame) { return }
            refitting = true
            KyberLog.app.notice("plein écran sur un écran débranché : retour en plein écran sur l'écran restant")
            windowDelegate.onExitFullScreen = { [weak self] in
                guard let self else { return }
                self.windowDelegate.onExitFullScreen = { [weak self] in self?.fullScreenExited() }
                let area = (NSScreen.main ?? main).visibleFrame
                self.window?.setFrame(area.insetBy(dx: area.width * 0.1, dy: area.height * 0.1), display: true)
                DispatchQueue.main.async { [weak self] in
                    guard let self else { return }
                    self.refitting = false
                    guard self.phase != .ending, self.phase != .ended else { return }
                    if let window = self.window, !window.styleMask.contains(.fullScreen) { FullScreenLine.shared.enter(window) }
                }
            }
            FullScreenLine.shared.leave(window)
            // Sortie du plein écran refusée (transition en cours) : on n'attend pas sans fin.
            DispatchQueue.main.asyncAfter(deadline: .now() + 4) { [weak self] in
                guard let self, self.refitting else { return }
                self.refitting = false
                self.windowDelegate.onExitFullScreen = { [weak self] in self?.fullScreenExited() }
            }
        } else if !screens.contains(where: { $0.frame.intersects(window.frame) }) {
            var frame = window.frame
            frame.size.width = min(frame.width, main.visibleFrame.width)
            frame.size.height = min(frame.height, main.visibleFrame.height)
            frame.origin = CGPoint(x: main.visibleFrame.midX - frame.width / 2, y: main.visibleFrame.midY - frame.height / 2)
            window.setFrame(frame, display: true)
        }
    }

    /// « Comme cet écran » : si le mode de l'écran qui montre la session
    /// (définition réelle, fréquence) n'est plus celui demandé à la console,
    /// on propose d'adapter l'image ; revenu au mode demandé, la proposition part.
    private func checkScreenMode() {
        guard phase == .streaming, requestedBeforeAdapt == nil else { return }
        guard settings.display == .match, virtualDisplay, let r = requested,
              let screen = window?.screen ?? NSScreen.main else {
            clearScreenOffer()
            return
        }
        let m = DisplayInfo.mode(for: screen, codec: host.settings.codec, limit4K: host.settings.limit4K)
        let mode = ScreenMode(width: m.width, height: m.height, refresh: m.refresh)
        guard mode != r else {
            clearScreenOffer()
            return
        }
        guard mode != screenOffer else { return }
        KyberLog.app.notice("écran de ce Mac : \(mode.width)×\(mode.height) à \(mode.refresh) Hz, l'ordinateur est en \(r.width)×\(r.height) à \(r.refresh) Hz : adaptation proposée")
        screenOffer = mode
        screenOfferHide?.cancel()
        withAnimation(Theme.easeOut) { screenOfferShown = true }
        // La capsule s'efface ; la puce reste dans la barre.
        screenOfferHide = Task { [weak self] in
            try? await Task.sleep(for: .seconds(15))
            guard !Task.isCancelled else { return }
            self?.dismissScreenOffer()
        }
    }

    private func clearScreenOffer() {
        screenOfferHide?.cancel()
        screenOffer = nil
        if screenOfferShown { withAnimation(.easeIn(duration: 0.25)) { screenOfferShown = false } }
        screenOfferRect = .zero
    }

    /// « Plus tard » : la capsule part, la puce reste dans la barre.
    func dismissScreenOffer() {
        screenOfferHide?.cancel()
        withAnimation(.easeIn(duration: 0.25)) { screenOfferShown = false }
        screenOfferRect = .zero
    }

    /// « Adapter » : le cœur fait refaire l'écran virtuel au mode de cet écran
    /// par la console, puis relance l'image dessus (avis « adaptation »,
    /// « adaptée » ou « refusée »).
    func adaptToScreen() {
        guard let offer = screenOffer, let engine, phase == .streaming, requestedBeforeAdapt == nil else { return }
        clearScreenOffer()
        requestedBeforeAdapt = requested
        requested = offer
        KyberLog.app.notice("adaptation à l'écran de ce Mac : \(offer.width)×\(offer.height) à \(offer.refresh) Hz demandé")
        engine.setMode(SessionEngine.Mode(width: offer.width, height: offer.height, refresh: offer.refresh))
    }

    // MARK: - Mode et écrans de l'ordinateur

    /// « Remettre » : la console remet le mode demandé au début de la session.
    func restoreMode() {
        modeRestoreOffer = nil
        engine?.restoreMode()
    }

    /// Sans écran virtuel : afficher un autre écran de l'ordinateur.
    var canPickScreen: Bool { !virtualDisplay && screens.count > 1 }

    func showScreen(_ id: UInt32) {
        guard id != shownDisplay else { return }
        engine?.pickDisplay(id)
    }

    // MARK: - Fin

    /// Fin de session : l'image se referme, la console rallume les écrans de
    /// l'ordinateur et rétablit son son, l'app affiche ce qui a été vérifié.
    func end() {
        guard phase != .ending && phase != .ended else { return }
        // « Annuler » pendant la préparation ou l'attente de l'hôte : la demande est retirée.
        if loan == nil { borrowFlow?.cancel() }
        setBar(false)
        // La fin ferme toutes les fenêtres : la connexion se referme sur l'écran principal.
        if let main = mainSurface { moveChrome(to: main) }
        extraSurfaces.forEach(closeSurface)
        // La dernière image : gardée pour l'accueil, et figée sous le passage qui se referme.
        let last = engine?.snapshot(maxWidth: 1600) ?? lastSeen
        // Un invité ne laisse rien sur cet appareil : ni dernière image, ni statistiques.
        if let last { keepLast(last) }
        recordSession()
        // Les moitiés se referment, puis la fenêtre se ferme tout de suite ; la
        // console vérifie la remise en état en arrière-plan (onReport).
        if !isVisitor, revealedAt != nil { onEnding?(self) }
        scene.isHidden = false
        inside = false
        steps.stop()
        if revealedAt != nil {
            let broken = droppedAt != nil
            // La session se retient jusque-là : la fin doit arriver même si le gestionnaire l'a lâchée.
            leavePicture(window, holding: last) { self.closeScene(last, broken: broken) }
        } else {
            // Annulée avant l'image : l'accueil revient tout de suite, tel qu'il était.
            DispatchQueue.main.async { [weak self] in self?.finish() }
        }
        withAnimation(.easeInOut(duration: 0.3)) { phase = .ending }
        engineStreaming = false
        clearScreenOffer()
        streamView.detach()
        engine?.stop()
        stats = nil
        audioStats = nil
        clearShortcuts()
        #if DEBUG
        // Démonstration, sans cœur derrière : le bilan d'Admin un instant après.
        if engine == nil, AppModel.demo {
            DispatchQueue.main.asyncAfter(deadline: .now() + 1) { [weak self] in
                guard let self else { return }
                self.closing.done = true
                self.coreEnded = true
                self.onEnded?(self)
            }
        }
        #endif
    }

    /// L'image se referme dans le bloc, puis la fenêtre se ferme.
    private func closeScene(_ last: CGImage?, broken: Bool) {
        // Le texte de fin attend que l'image soit rentrée dans le bloc.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.55) { [weak self] in
            withAnimation(.easeOut(duration: 0.24)) { self?.endReady = true }
        }
        scene.close(last: last, broken: broken) { [weak self] in self?.finish() }
        // Secours : une animation que le serveur d'affichage ne joue pas
        // (fenêtre occultée, autre espace, écran en veille) ne rend jamais
        // sa complétion ; la fin ne l'attend pas plus de 1,5 s (`finish` ne
        // passe qu'une fois). Sans lui, l'image restait figée, sans bouton.
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) { [weak self] in self?.finish() }
    }

    /// Dernière session (rubrique Statistiques) : médiane et 95e centile de
    /// la latence (le cœur les donne aussi à la console), durée, mode, format
    /// et débit demandés ; gardée si elle a duré au moins 3 s.
    private func recordSession() {
        guard let revealedAt, !isVisitor else { return }
        let m = streamMode
        let latency = engine?.sessionLatency, codec = host.settings.codec, mbps = sessionMbps, screens = screenCount
        // Par où la session est passée (ligne « Chemin » de la « Dernière session »).
        let route = path.transport
        let hdr = hdrStreaming
        commit { $0.recordSession(start: revealedAt, latency: latency, width: m.width, height: m.height, refresh: m.refresh,
                                  codec: codec, mbps: mbps, screens: screens, route: route, hdr: hdr) }
    }

    /// Débit de la session en Mbit/s : avec plusieurs écrans, sur la somme
    /// de leurs pixels par seconde (le débit total, comme le cœur).
    private var sessionMbps: Int {
        let m = streamMode
        guard screenCount > 1, let request = screensRequest else {
            return host.settings.bitrate(width: m.width, height: m.height, refresh: m.refresh)
        }
        let plan = SessionEngine.sessionPlan(request, profile: host.settings.profile?.rawValue,
                                             virtualDisplay: virtualDisplay, codec: host.settings.codec) ?? []
        let rate = plan.reduce(0.0) { $0 + Double($1.width * $1.height * $1.refresh) }
        guard rate > 0 else { return host.settings.bitrate(width: m.width, height: m.height, refresh: m.refresh) }
        return host.settings.bitrate(pixelRate: rate)
    }

    /// Résultat de la remise en état par la console, après le retour à l'accueil.
    var onReport: ((Host, Closing) -> Void)?

    /// L'avis d'une demande choisi : la barre s'ouvre et le panneau du partage avec elle.
    func openSharePanel() {
        guard !isVisitor, phase == .streaming else { return }
        withAnimation(.easeIn(duration: 0.2)) { hint = nil }
        hintRect = .zero
        sharingTab = .share
        openPanel(.share)
    }

    /// Une demande vient d'arriver pendant la session : l'avis bref « {prénom}
    /// demande à rejoindre. » (6 s ; la barre, ouverte, montre déjà la pastille).
    private func requestArrived(_ request: ShareGuest) {
        guard isLive, phase != .ending else { return }
        UISounds.shared.knock(request.id, person: request.name, borrows: false, host: host)
        guard panel != .share else { return }
        showHint(.request(request), after: 0, for: 14)
    }

    /// Un mot bref des appareils proches (Cristal/SessionNear.swift).
    func nearHint(_ text: String) { showHint(.notice(text, .laptop), after: 0, for: 4) }

    func showHint(_ which: Hint, after delay: TimeInterval = 1.6, for duration: TimeInterval = 3.4) {
        // Chaque rappel a son numéro : le même rappel reposé reste sa durée
        // entière, la minuterie du précédent ne l'efface plus (MAC-24).
        hintGeneration += 1
        hintEnds = Date().addingTimeInterval(delay + duration)
        let generation = hintGeneration
        if let words = which.spoken { DispatchQueue.main.asyncAfter(deadline: .now() + delay) { Self.announce(words) } }
        DispatchQueue.main.asyncAfter(deadline: .now() + delay) { [weak self] in
            guard let self, self.hintGeneration == generation else { return }
            withAnimation(.easeOut(duration: 0.35)) { self.hint = which }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + delay + duration) { [weak self] in
            guard let self, self.hintGeneration == generation, self.hint == which else { return }
            withAnimation(.easeIn(duration: 0.35)) { self.hint = nil }
        }
    }
    private var hintGeneration = 0
    /// Quand l'avis montré (ou qui vient) s'en ira.
    private var hintEnds = Date.distantPast

    /// Un avis qui n'est pas urgent : il attend la fin de celui qui est là,
    /// et n'en efface aucun (« Manettes indisponibles », puis l'arrivée).
    private func queueHint(_ which: Hint, after delay: TimeInterval, for duration: TimeInterval) {
        let wait = max(delay, hintEnds.timeIntervalSinceNow + 0.5)
        DispatchQueue.main.asyncAfter(deadline: .now() + wait) { [weak self] in
            guard let self, self.isLive, self.phase != .ending else { return }
            guard self.hintEnds <= Date() else { return self.queueHint(which, after: 0, for: duration) }
            self.showHint(which, after: 0, for: duration)
        }
    }

    /// Un titre choisi à l'accueil, la session déjà ouverte.
    func open(_ title: GameTitle) {
        guard isLive, !isVisitor else { return }
        wantedTitle = title
        titleHint = nil
        engine?.openTitle(title.id)
    }

    /// Où en est le titre choisi : un avis bref par étape, sans jamais retenir
    /// la session ; ouvert, il se voit, rien à dire (docs/titres.md).
    private func titleChanged(_ p: TitleProgress) {
        guard let title = wantedTitle else { return }
        let (text, problem, _) = p.said(title: title.name, computer: host.name)
        titleSaid = text.isEmpty ? nil : .notice(text, problem ? .aide : title.isApp ? .apps : .pad)
        if titleSaid == nil, titleHint != nil, hint == titleHint { dismissHint() } else { showTitle() }
    }

    /// Avant l'image, l'avis attend l'arrivée ; derrière un autre, son tour, et
    /// seule la dernière étape se montre. Cinq secondes, même si le titre est
    /// encore en route : rien ne reste posé sur la vidéo.
    private func showTitle() {
        guard let said = titleSaid, revealedAt != nil, isLive, phase != .ending else { return }
        let mine = hint != nil && hint == titleHint, wait = hintEnds.timeIntervalSinceNow
        if !mine, wait > 0 {
            DispatchQueue.main.asyncAfter(deadline: .now() + wait + 0.5) { [weak self] in self?.showTitle() }
            return
        }
        titleSaid = nil
        // La même étape redite n'est pas montrée deux fois.
        guard said != titleHint else { return }
        titleHint = said
        showHint(said, after: 0, for: 5)
    }

    /// Le titre ouvert avec la session, ou pendant elle.
    var wantedTitle: GameTitle?
    private var titleSaid: Hint?
    /// Le dernier avis montré pour lui.
    private var titleHint: Hint?

    /// Un avis choisi, ou fermé.
    func dismissHint() {
        hintGeneration += 1
        hintEnds = .distantPast
        withAnimation(.easeIn(duration: 0.2)) { hint = nil }
        hintRect = .zero
    }

    /// VoiceOver lit ce qui paraît sur l'image sans prendre le clavier.
    static func announce(_ words: String) {
        NSAccessibility.post(element: NSApp as Any, notification: .announcementRequested,
                             userInfo: [.announcement: words, .priority: NSAccessibilityPriorityLevel.high.rawValue])
    }

    // MARK: - « Le réseau ralentit »

    private var weakSince: Date?
    private var weakToldAt = Date.distantPast
    /// L'image a été allégée pour cette session.
    private var lightened = false

    /// Le débit visé tombe au-dessous des deux tiers de celui voulu, depuis 3 s :
    /// dit une fois toutes les dix minutes, avec de quoi y répondre.
    private func followNetwork(_ s: VideoStats) {
        guard !isVisitor, let aim = s.target, aim.reason == 1, aim.profile > 0, Double(aim.bitrate) < 0.67 * Double(aim.profile) else { weakSince = nil; return }
        let since = weakSince ?? Date()
        weakSince = since
        guard Date().timeIntervalSince(since) >= 3, Date().timeIntervalSince(weakToldAt) > 600, hint == nil, panel == nil else { return }
        weakToldAt = Date()
        KyberLog.app.notice("réseau faible : \(aim.bitrate / 1_000_000) sur \(aim.profile / 1_000_000) Mbit/s")
        showHint(.weak(Int(aim.profile / 1_000_000), Int(aim.bitrate / 1_000_000)), after: 0, for: 14)
    }

    /// Le mode allégé proposé ; nil quand l'image l'est déjà, ou que l'ordinateur garde son écran.
    var lighterMode: ScreenMode? {
        let m = streamMode
        guard virtualDisplay, !lightened, !multiScreen, host.settings.display != .physical, m.width * m.height * max(m.refresh, 60) > 1920 * 1080 * 60 else { return nil }
        return ScreenMode(width: 1920, height: 1080, refresh: 60)
    }

    /// « Alléger l'image » : 1920 × 1080 à 60 Hz, pour cette session seulement.
    func lighten() {
        dismissHint()
        guard let next = lighterMode, requestedBeforeAdapt == nil else { return }
        clearScreenOffer()
        lightened = true
        requestedBeforeAdapt = requested
        requested = next
        engine?.setMode(SessionEngine.Mode(width: next.width, height: next.height, refresh: next.refresh))
        showHint(.notice(Ecran.session("weakNetwork.pictureAt19201080And"), .ok), after: 0.2, for: 5)
    }

    // MARK: - Coupure, session prise ailleurs

    /// Depuis quand l'image est coupée.
    private var droppedAt: Date?
    private var lastSeen: CGImage?

    /// La session a été finie d'ailleurs : la dernière image, et pourquoi.
    struct TakenOver: Equatable {
        var picture: CGImage?
        /// La raison, si le cœur en donne une ; sinon un autre appareil, ou Admin.
        var reason: String?
        /// Le cœur a fini : la raison est sûre.
        var known = false
    }
    @Published private(set) var takenOver: TakenOver?

    /// Un ami arrive (accord donné ici ou dans Admin, code, créneau) : l'accueil dit
    /// « Prêté à {prénom} ». Sinon, sans réponse en une seconde et demie, la fin ordinaire.
    private func lendOrTakenOver() {
        guard store.status[host.id]?.info?.lend?.available != false, let console = store.console(for: host) else { return showTakenOver() }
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
            guard let view else { return showTakenOver() }
            store.setLend(view, for: host.id)
            keepLastPicture()
            recordSession()
            finish()
        }
    }

    /// Ni pour un invité, ni pour un ordinateur retiré pendant sa session.
    private func keepLast(_ image: CGImage) {
        guard !isVisitor, store.host(host.id) != nil else { return }
        store.imagery.saveLast(image, for: host)
    }

    /// Un autre appareil a pris la main, ou Admin y a mis fin : l'image reste, assombrie,
    /// et la personne choisit (« Reprendre la main », « Revenir à l'accueil »).
    private func showTakenOver() {
        let last = engine?.snapshot(maxWidth: 1600) ?? lastSeen
        if let last { keepLast(last) }
        recordSession()
        clearScreenOffer()
        clearShortcuts()
        setBar(false)
        if let main = mainSurface { moveChrome(to: main) }
        extraSurfaces.forEach(closeSurface)
        replanning = false
        engineStreaming = false
        streamView.detach()
        // Le cœur finit de lui-même ; l'arrêter ici ferait passer la fin pour voulue, sans raison.
        stats = nil
        audioStats = nil
        withAnimation(Theme.easeOut) { hint = nil; pyrowaveBanner = false }
        takenOver = TakenOver(picture: last, reason: nil, known: !hasEngine)
        phase = .failed("")
        Self.announce(Ecran.session("openElsewhere.theSessionOnHasEnded", ["n": host.name]))
    }

    /// Recommencer tout de suite : « Réessayer » d'une coupure, « Reprendre la main ».
    func connectAgain() {
        if phase != .failed("") { keepLastPicture(); recordSession() }
        engine?.stop()
        retry()
    }

    /// La dernière image, gardée pour le bloc. Un invité ne laisse rien ici.
    private func keepLastPicture() {
        guard revealedAt != nil, !isVisitor else { return }
        // Coupée, la session n'a plus que l'image prise à la coupure.
        if let last = droppedAt == nil ? engine?.snapshot(maxWidth: 1600) ?? lastSeen : lastSeen ?? engine?.snapshot(maxWidth: 1600) { keepLast(last) }
    }

    /// « Manettes indisponibles sur cet ordinateur. » (docs/link-ui.md) : une
    /// fois par session, à l'arrivée de l'image si une manette est branchée,
    /// sinon quand la première se branche. Pas pour un invité ni un ami, qui ne
    /// savent pas ce que l'ordinateur crée.
    private func gamepadsUnavailableHint(after delay: TimeInterval = 1.6) {
        guard !isVisitor, !host.gamepadsAvailable, !gamepadsHintShown, revealedAt != nil,
              GCController.controllers().contains(where: { $0.extendedGamepad != nil }) else { return }
        gamepadsHintShown = true
        queueHint(.gamepads(LinkText.controllersUnavailableNotice), after: delay, for: 5)
    }

    /// ⌃⌥⌘S : panneau des mesures détaillées.
    func toggleStatsPanel() {
        togglePanel(.state)
    }

    // MARK: - Raccourcis (docs/link-ui.md, « Raccourcis »)

    /// Ce qu'est cette session pour la liste : face à une Station Mac (pas
    /// pour un invité ni un ami, qui ne connaissent pas son système), le
    /// mode immersif de l'ordinateur, une manette branchée.
    var shortcutsContext: ShortcutContext {
        ShortcutContext(device: .mac, session: true, keyboard: true,
                        pad: GCController.controllers().contains { $0.extendedGamepad != nil },
                        macStation: !isVisitor && host.isMac, immersive: immersiveChoice.shortcutsCode)
    }

    /// ⌃⌥⌘/, le bouton de la barre, « Raccourcis… » des menus : la liste
    /// s'ouvre sur l'image, ou se ferme.
    func toggleShortcuts() {
        if shortcuts != nil { return closeShortcuts() }
        guard phase == .streaming, let sheet = Shortcuts.sheet(shortcutsContext) else { return }
        setBar(false)
        hideShortcutsReminder()
        withAnimation(Theme.easeOut) { shortcuts = sheet }
        // Le clavier et la manette restent à l'app : l'image n'a plus le
        // clavier (tout ce qui était tenu est relâché sur l'ordinateur).
        if let key = NSApp.keyWindow, owns(key) { key.makeFirstResponder(nil) }
        window?.makeFirstResponder(nil)
        for view in allViews { view.relativeSuspended = true }
        engine?.setGamepadCaptured(true)
        shortcutsKeys = ShortcutsKeyMonitor(swallow: true) { [weak self] in self?.closeShortcuts() }
    }

    /// Échap, ⌃⌥⌘/, la croix, un clic à côté, B : la liste se ferme, l'image
    /// reprend le clavier.
    func closeShortcuts() {
        guard shortcuts != nil else { return }
        clearShortcuts()
        guard phase == .streaming else { return }
        let key = NSApp.keyWindow.flatMap { w in surfaces.first { $0.window === w } } ?? mainSurface
        key?.window?.makeFirstResponder(key?.streamView)
    }

    /// Sans animation ni clavier rendu (fin de session).
    private func clearShortcuts() {
        shortcutsKeys?.stop()
        shortcutsKeys = nil
        hideShortcutsReminder()
        guard shortcuts != nil else { return }
        withAnimation(Theme.easeOut) { shortcuts = nil }
        for view in allViews { view.relativeSuspended = barVisible }
        if !padMode { engine?.setGamepadCaptured(false) }
    }

    private var shortcutsKeys: ShortcutsKeyMonitor?
    private var shortcutsReminderGeneration = 0

    /// À l'arrivée de la première image (pas après une reconnexion ni un
    /// changement d'écran) : « ⌃⌥⌘/ : tous les raccourcis », en bas, 5 s,
    /// une fois le passage ouvert.
    private func showShortcutsReminder() {
        // Les trois premières sessions d'un ordinateur : où est le menu, en haut de
        // l'image. Ensuite, le rappel des raccourcis (docs/link-ui.md, « Avis à chaque session »).
        // Souris des jeux prise, ou manette branchée : approcher le pointeur du
        // bord ne mène à rien, c'est le rappel des raccourcis qui dit le chemin.
        let pointer = !mouseCaptured && host.settings.mouse != .game && shortcutsContext.pad != true
        if !isVisitor, Shortcuts.reminderOn, pointer, ArrivalNotice.due(for: host.id) {
            return queueHint(.arrival(Ecran.session(menuButton ? "arrival.theMenuIsInThis" : "arrival.theMenuIsAtThe")), after: 0.9, for: 5)
        }
        guard let reminder = Shortcuts.reminder(shortcutsContext) else { return }
        shortcutsReminderGeneration += 1
        let generation = shortcutsReminderGeneration
        showReminder(reminder, generation, after: 1.2)
    }

    /// Un seul avis à la fois : derrière un autre (le jeu qui s'ouvre), le rappel attend son tour, et les suivants attendent le sien.
    private func showReminder(_ reminder: ShortcutReminder, _ generation: Int, after delay: TimeInterval) {
        DispatchQueue.main.asyncAfter(deadline: .now() + delay) { [weak self] in
            guard let self, self.shortcutsReminderGeneration == generation, self.phase == .streaming, self.shortcuts == nil else { return }
            let wait = self.hintEnds.timeIntervalSinceNow
            if wait > 0 { return self.showReminder(reminder, generation, after: wait + 0.5) }
            self.hintEnds = Date().addingTimeInterval(5)
            withAnimation(.easeOut(duration: 0.35)) { self.shortcutsReminder = reminder }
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
    }

    /// La caméra choisie dans la liste, gardée pour ce Mac (pas par ordinateur).
    static var cameraChoice: String? {
        get { UserDefaults.standard.string(forKey: "kybernow.camera") }
        set { UserDefaults.standard.set(newValue, forKey: "kybernow.camera") }
    }

    /// ⌃⌥⌘C, la puce, le menu : allume ou éteint la caméra.
    func toggleCamera() {
        guard let engine, cameraOffered else { return }
        if cameraState == .off {
            cameras = CameraCapture.cameras()
            let id = Self.cameraChoice.flatMap { id in cameras.contains { $0.id == id } ? id : nil }
            engine.cameraOn(id: id, resolution1080: host.settings.camera1080)
        } else {
            engine.cameraOff()
        }
    }

    /// Une caméra de la liste : gardée, et prise tout de suite si la caméra est allumée.
    func pickCamera(_ id: String) {
        Self.cameraChoice = id
        guard let engine, cameraState != .off else { return }
        engine.cameraOn(id: id, resolution1080: host.settings.camera1080)
    }

    /// La caméra choisie (pour la coche du menu).
    var currentCamera: String? {
        engine?.cameraID ?? Self.cameraChoice ?? CameraCapture.defaultCamera()
    }

    /// La ligne « Caméra » des statistiques (nil : éteinte).
    var cameraStatsLine: String? { engine?.cameraStatsLine }

    /// « Définition de la caméra » changée dans les réglages en session.
    func cameraResolutionChanged(_ on1080: Bool) {
        engine?.cameraSetResolution(on1080)
    }

    /// ⌃⌥⌘M : mode jeu si la souris est en mode bureau, et inversement.
    func toggleMouseCapture() {
        // Capturée sur n'importe quel écran : ⌃⌥⌘M la libère (MAC-12).
        setMouse(mouseCaptured ? .desktop : .game)
    }

    /// Le clavier et la souris de ce Mac partent vers l'ordinateur : une
    /// session d'hôte, ou un invité à qui l'hôte les a donnés.
    var hasKeyboardAndMouse: Bool { !isGuest || shareRole.keyboardAndMouse }

    /// Choix de la barre ou de ⌃⌥⌘M, gardé pour cet ordinateur.
    func setMouse(_ choice: MouseChoice) {
        // Un invité sans le clavier et la souris n'a pas de souris à régler.
        guard hasKeyboardAndMouse, near == nil else { return }
        commit { $0.settings.mouse = choice }
        // Tous les écrans de la session, pas seulement le principal (MAC-12).
        for view in allViews { view.mouseMode = choice.streamMode }
    }

    /// Ce que la session change de son ordinateur (profil, souris, dernière
    /// session) : sur sa copie, et sur celle du magasin telle qu'elle est
    /// maintenant (l'accueil et les réglages restent ouverts pendant les
    /// sessions : ce qu'on y a changé n'est pas écrasé).
    private func commit(_ change: (inout Host) -> Void) {
        change(&host)
        guard var latest = store.host(host.id) else { return }
        change(&latest)
        store.update(latest)
    }

    /// Fin de la session côté interface : le gestionnaire la retire, puis sa
    /// fenêtre se ferme (en plein écran, une fois sortie, sur l'accueil
    /// photographié, comme elle s'était ouverte).
    func finish() {
        guard phase != .ended else { return }
        phase = .ended
        if !isVisitor { store.setSessionViaRelay(host, false) }
        // L'emprunt pas encore abouti : la demande est retirée chez l'hôte.
        borrowFlow?.cancel()
        loanWatch.stop()
        dialogPad?.stop()
        dialogPad = nil
        teardown()
        onFinish(self)
        closeWindow()
    }

    private func teardown() {
        windowDelegate.onClose = nil
        compositing = nil
        idleCleared()
        idleMonitor.map(NSEvent.removeMonitor)
        idleMonitor = nil
        steps.stop()
        sceneHide?.cancel()
        // Seules les moitiés du passage restent à l'écran pendant la fermeture.
        chromeBody?.removeFromSuperview()
        chrome = nil
        chromeVeil = nil
        screenObservers.forEach { NotificationCenter.default.removeObserver($0) }
        screenObservers = []
        activeObservers.forEach { NotificationCenter.default.removeObserver($0) }
        activeObservers = []
        if let linkObserver { NotificationCenter.default.removeObserver(linkObserver) }
        linkObserver = nil
        screenCheck?.cancel()
        screenOfferHide?.cancel()
        stopFollowing()
        window?.makeFirstResponder(nil)
        extraSurfaces.forEach(closeSurface)
        mainSurface?.close()
    }

    /// La fenêtre de la session se ferme ; en plein écran, après en être
    /// sortie (3 s au plus : une sortie refusée pendant une transition).
    ///
    /// Le contrôleur se retient lui-même jusque-là : le gestionnaire l'a déjà
    /// retiré (`onFinish`) et le cœur a pu le dire fini. Libéré avant la
    /// sortie du plein écran, il ne fermait jamais sa fenêtre : elle restait
    /// par-dessus tout, figée sur l'accueil photographié, et l'accueil ne
    /// revenait pas (« l'app ne répond plus » en fin de session).
    private func closeWindow() {
        guard let window else { return }
        guard window.styleMask.contains(.fullScreen) || FullScreenLine.shared.holds(window) else { return dropWindow() }
        windowDelegate.onExitFullScreen = nil
        // Après celles des autres écrans ; retenue forte jusqu'à `dropWindow`.
        FullScreenLine.shared.leave(window) { self.dropWindow() }
    }

    private func dropWindow() {
        guard let window else { return }
        self.window = nil
        windowDelegate.onExitFullScreen = nil
        window.delegate = nil
        window.orderOut(nil)
        window.close()
        onWindowClosed?(self)
    }

    // MARK: - Prêt de l'ordinateur

    /// L'avis d'une demande d'emprunt choisi : la barre s'ouvre, le panneau du prêt avec elle.
    func openLendPanel() {
        guard !isVisitor, phase == .streaming else { return }
        withAnimation(.easeIn(duration: 0.2)) { hint = nil }
        hintRect = .zero
        sharingTab = .lend
        openPanel(.share)
    }

    /// Une demande d'emprunt ou un créneau pendant la session : une carte en
    /// haut à droite, deux minutes au plus ; l'image et le clavier restent à l'hôte.
    private func lendRequestArrived(_ request: LendRequest) {
        guard isLive, phase != .ending else { return }
        if !request.slot { UISounds.shared.knock(request.id, person: request.name, borrows: true, host: host) }
        lendAsked = request
        Self.announce(request.slot ? LendText.slotStarts(request.name) : LendText.wantsToBorrow(request.name) + " " + lendWords("ifYouAcceptYourSession"))
    }

    /// La carte à montrer : la demande tient encore, et le panneau du prêt ne la dit pas déjà.
    var lendShown: LendRequest? {
        guard let asked = lendAsked, phase == .streaming, panel != .share, lend.requests.contains(where: { $0.id == asked.id }) else { return nil }
        return asked
    }

    /// nil : compris, le créneau suit son cours.
    func answerLend(_ request: LendRequest, _ yes: Bool?) {
        guard let yes else { return lendAsked = nil }
        guard !lendAnswering else { return }
        lendAnswering = true
        // Accepter ferme la session : la réponse peut arriver après.
        lendAccepted = yes
        Task {
            let why = await lend.answer(request, accept: yes)
            lendAnswering = false
            // Pas partie : la carte reste, on peut recommencer.
            if let why {
                lendAccepted = false
                if isLive { showHint(.fallback(why), after: 0, for: 6) }
                return
            }
            if lendAsked?.id == request.id { lendAsked = nil }
            if !yes, isLive { showHint(.notice(request.slot ? lendWords("timeSlotCancelled") : lendWords("youDeclinedSRequest", ["a": request.name]), .lend), after: 0, for: 4) }
        }
    }

    /// Les textes du prêt ; ici, `lend` est le modèle.
    private func lendWords(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.settings("lend." + key, values) }

    // MARK: Enregistrement de la session

    /// L'enregistrement montré : Station qui enregistre, jamais pour l'ami qui emprunte.
    var recordingShown: RecordingState? {
        guard !isBorrower, let recording, recording.available else { return nil }
        return recording
    }

    /// L'hôte peut lancer ou arrêter (barre, ⌃⌥⌘R, menu de l'icône) ; un
    /// invité voit la pastille, sans action.
    var canToggleRecording: Bool { !isVisitor && isLive && phase != .ending && recordingShown != nil }

    /// Clap : l'enregistrement demandé d'ici a vraiment commencé, une fois.
    private var claps = false
    private func clapped() {
        guard claps, recording?.active == true else { return }
        claps = false
        UISounds.shared.play(.clap)
    }

    /// L'état change (jamais pour le temps qui passe) ; l'avis du cœur
    /// (« Enregistrement lancé sur l'ordinateur. »…) en capsule, comme le partage.
    private func recordingChanged(_ state: RecordingState, notice: String?) {
        guard !isBorrower, isLive, phase != .ending else { return }
        if state.active != recording?.active || state.allowed != recording?.allowed || state.available != recording?.available {
            KyberLog.app.notice("enregistrement : \(state.active ? "en cours" : "arrêté", privacy: .public)\(state.allowed ? "" : " (coupé dans Admin)", privacy: .public)")
        }
        let changed = state != recording
        recording = state
        clapped()
        // Le menu Session (« Enregistrer la session », ⌃⌥⌘R) se relit.
        if changed { AppModel.shared.sessions.objectWillChange.send() }
        if let notice, !notice.isEmpty { showHint(.notice(notice, state.active ? .rec : isGuest ? .oeil : .ok), after: 0, for: 5) }
    }

    /// « Enregistrer » ou la pastille (un clic l'arrête), ⌃⌥⌘R, le menu de
    /// l'icône : lance ou arrête l'enregistrement de cette session. Coupé
    /// dans Admin : la raison en avis (le bouton est inactif à la souris, le
    /// raccourci et le menu passent ici). Un refus : l'avis du cœur.
    func toggleRecording() {
        guard canToggleRecording, !recordingBusy, let state = recordingShown else { return }
        if !state.allowed && !state.active {
            showHint(.notice(state.texts.disabled, .rec), after: 0, for: 5)
            return
        }
        guard let console = store.console(for: host) else { return }
        let record = !state.active
        recordingBusy = true
        claps = record
        Task { [weak self] in
            do {
                let now = try await console.recording(deviceId: ConsoleClient.thisDeviceID, record: record)
                guard let self else { return }
                self.recordingBusy = false
                // L'état tout de suite ; l'avis vient du signe de vie suivant (le cœur).
                if let now, now.available, self.isLive, now != self.recording {
                    self.recording = now
                    self.clapped()
                    AppModel.shared.sessions.objectWillChange.send()
                }
            } catch {
                guard let self else { return }
                self.recordingBusy = false
                self.claps = false
                let text = (error as? RecordingFailure)?.message ?? error.localizedDescription
                KyberLog.app.notice("enregistrement refusé : \(text, privacy: .public)")
                if !text.isEmpty, self.isLive { self.showHint(.notice(text, .rec), after: 0, for: 6) }
            }
        }
    }

    /// Le préavis de 2 minutes, chez l'ami : l'avis reste 10 s, le temps
    /// restant de la barre suit la fin du préavis.
    private func lendNoticed(_ notice: LendNotice, text: String) {
        guard isBorrower, isLive, phase != .ending else { return }
        // `LendLeaving` le montre jusqu'au bout ; VoiceOver le lit une fois.
        let known = lendNotice == notice
        lendNotice = notice
        guard !known else { return }
        if !text.isEmpty { Self.announce(text) }
        for r in LendRules.reminders(notice.at) {
            DispatchQueue.main.asyncAfter(deadline: .now() + r.after) { [weak self] in
                guard let self, isLive, lendNotice == notice else { return }
                Self.announce(lendWords("takingBackIn2", ["t": LinkFormat.countdown(Double(r.left))]) + " " + lendWords("saveYourGame"))
            }
        }
    }

    /// La fin par le prêt, dite juste avant `.ending` : rendu (« Vous avez rendu
    /// l'ordinateur. »), repris, ou arrêté, elle reste à l'écran sur la dernière
    /// image (`LendFarewell`).
    private func lendEnded(_ end: LendEnd, text: String) {
        guard isBorrower else { return }
        lendEnd = end
        // Le flux s'arrête juste après : la dernière image reste derrière la fin.
        lastSeen = engine?.snapshot(maxWidth: 1600) ?? lastSeen
        if end == .left { givingBack = true }
        lendEndText = text.isEmpty ? (end == .left ? LendFarewell.gaveBack : nil) : text
    }

    /// La Station dit si le prêt de cet ami tient encore ; sinon il est fini, et
    /// rien n'attend : « Revenir » s'en va. Venu par un code, le quart d'heure décide.
    private func watchLoan() {
        loanWatch.start(ask: { [weak self] in
            guard let source = self?.borrowSource, case let .account(login, password) = source.credentials else { return nil }
            return (try? await Lend.status(source.target, login: login, password: password))?.mine
        }, over: { [weak self] in
            guard let self, canComeBack, case .failed = phase else { return }
            lendEndText = String(localized: "Le prêt est terminé.")
            lendPage = lendFinished("")
        })
    }

    /// « Rendre l'ordinateur » : la confirmation (« Rendre l'ordinateur à {hôte} ? »), puis le prêt finit.
    func askGiveBack() {
        guard isBorrower, isLive, phase != .ending else { return }
        // La barre pose la question dans son panneau.
        openPanel(.end)
    }

    /// Rendre l'ordinateur : le prêt finit.
    func giveBackNow(asking: Bool = false) {
        guard isBorrower, isLive, phase != .ending else { return }
        #if DEBUG
        if engine == nil, AppModel.demo {
            givingBack = true
            end()
            return
        }
        #endif
        guard asking else {
            givingBack = true
            engine?.giveBack()
            return
        }
        let alert = NSAlert()
        alert.messageText = LendText.giveBackQuestion(lendHost)
        alert.addButton(withTitle: LendText.giveBack)
        alert.addButton(withTitle: String(localized: "Annuler"))
        alert.cancelsByDefault()
        let answer: (NSApplication.ModalResponse) -> Void = { [weak self] response in
            guard response == .alertFirstButtonReturn, let self, self.isLive else { return }
            self.givingBack = true
            self.engine?.giveBack()
        }
        if let window { alert.beginSheetModal(for: window, completionHandler: answer) } else { answer(alert.runModal()) }
    }

    /// « Revenir » (carte de fin) : le même emprunt, dans une nouvelle session.
    func comeBack() {
        guard var borrowSource else { return }
        borrowSource.returning = loan != nil
        finish()
        AppModel.shared.openBorrowSession(borrowSource)
    }

    /// « Revenir » après une session oubliée : la même connexion, refaite.
    private func comeBackIdle() {
        if let watchHost {
            finish()
            AppModel.shared.watch(watchHost)
        } else if isGuest {
            finish()
            AppModel.shared.join()
        } else { retry() }
    }

    /// Appelé une fois la fenêtre fermée : l'app ramène l'accueil après la
    /// dernière session (AppLife.swift).
    var onWindowClosed: ((SessionController) -> Void)?

    /// Session finie en erreur : l'image s'assombrit, le message reste jusqu'à
    /// « Fermer » ; le cœur a prévenu la console.
    private func fail(_ message: String) {
        KyberLog.app.error("session : \(message, privacy: .public)")
        // Une session coupée après l'image compte aussi.
        if revealedAt != nil { keepLastPicture(); recordSession() }
        if isBorrower, revealedAt != nil { farewell = engine?.snapshot(maxWidth: 1600) ?? lastSeen }
        clearScreenOffer()
        engine?.stop()
        stats = nil
        audioStats = nil
        clearShortcuts()
        setBar(false)
        // L'échec se lit sur l'écran principal ; les autres fenêtres se ferment.
        if let main = mainSurface { moveChrome(to: main) }
        extraSurfaces.forEach(closeSurface)
        replanning = false
        streamView.detach()
        showProblem(message)
        phase = .failed(message)
    }

    // MARK: - Le bloc et ses pages

    /// La session finit après l'image : l'accueil prépare « Session terminée ».
    var onEnding: ((SessionController) -> Void)?
    /// Elle s'est arrêtée d'elle-même : la raison, dite à la place de « Session terminée ».
    var onStopped: ((Host, String) -> Void)?
    var stopReason: String? {
        guard endedByComputer, let endError, !endError.isEmpty, !isVisitor else { return nil }
        let text = ShareText.sentence(endError)
        return text
    }

    /// On entre dans l'image quand elle existe vraiment (`onPicture`) et que
    /// le flux s'est calé (`revealDelay`) : le cœur annonce le flux avant sa
    /// première image, plusieurs secondes parfois (encodeur logiciel). D'ici là,
    /// « Premières images » reste à l'écran, avec « Annuler ».
    private func reveal() {
        guard settled, pictureSeen, revealedAt == nil, engineStreaming, engine != nil, phase == .starting, !enteringPicture else { return }
        if fullScreenDue, let window {
            fullScreenDue = false
            if !window.styleMask.contains(.fullScreen) {
                // Le texte s'efface d'abord, puis la fenêtre passe en plein écran, puis l'on plonge.
                enteringPicture = true
                objectWillChange.send()
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) { [weak self] in
                    guard let self, self.phase == .starting, let window = self.window else { self?.enteringPicture = false; return }
                    FullScreenLine.shared.enter(window) { [weak self] in
                        self?.enteringPicture = false
                        self?.reveal()
                    }
                }
                return
            }
        }
        // Dès la première image, l'image seule : ni capsule, ni barre, ni chiffre.
        revealedAt = Date()
        enter()
        window?.makeFirstResponder(streamView)
        // L'écran de ce Mac a pu changer pendant la connexion.
        checkScreenMode()
        gamepadsUnavailableHint()
        showShortcutsReminder()
        showTitle()
    }

    /// La première image est là : le bloc s'ouvre et l'on y entre ; le texte
    /// de la connexion s'efface en même temps.
    private func enter() {
        steps.picture()
        holdInputs()
        stageLeaving = true
        phase = .streaming
        KyberLog.app.notice("départ : \(SurfacePainter.says(self.tracing), privacy: .public) (\(self.surfaces.map { OverlayLog.place($0.window) }.joined(separator: " ; "), privacy: .public))")
        scene.open { [weak self] in self?.engine?.snapshot(maxWidth: 1600) }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { [weak self] in self?.stageLeaving = false }
    }

    /// Où l'image de l'ordinateur se montre dans la fenêtre, en points,
    /// origine en haut : entière, centrée, bandes noires comprises.
    private var videoArea: CGRect? {
        let area = scene.bounds
        let m = streamMode
        guard area.width > 0, m.width > 0, m.height > 0 else { return nil }
        let k = min(area.width / CGFloat(m.width), area.height / CGFloat(m.height))
        let w = CGFloat(m.width) * k, h = CGFloat(m.height) * k
        return CGRect(x: (area.width - w) / 2, y: (area.height - h) / 2, width: w, height: h)
    }

    /// Ce que le cœur annonce de la connexion ; reprise en session (écrans ou
    /// profil changés), elle garde sa capsule sur l'image.
    private func tell(_ stage: CrystalSteps.Stage) {
        guard revealedAt == nil else { return }
        steps.at(stage)
    }

    /// La page à côté du bloc.
    var stagePage: StagePage {
        if let lendPage { return lendPage }
        if let problem { return .problem(problem) }
        switch phase {
        case .preparing where borrowFlow != nil && loan == nil:
            // L'emprunt d'abord : l'hôte, ou l'ordinateur qui se prépare.
            let stop: () -> Void = { [weak self] in self?.end() }
            if case let .waiting(h)? = borrowFlow?.state { return .lend(.waiting(h, computer: title, since: askedAt, cancel: stop)) }
            return .lend(.preparing(computer: title, cancel: stop))
        case .preparing, .connecting, .starting:
            // La connexion reprise en session (écrans ou profil changés) garde sa capsule sur l'image.
            guard revealedAt == nil, !enteringPicture else { return .none }
            return .steps(connection)
        case .ending: return revealedAt != nil && !isVisitor && endReady ? .ended : .none
        default: return .none
        }
    }

    private var connection: ConnectionSteps {
        ConnectionSteps(title: wantedTitle?.name ?? (isVisitor ? title : host.name), detail: wantedTitle.map { _ in Ecran.link("titles.sur", ["n": host.name]) }, source: .live(steps), first: firstStep, patient: waitsForHost,
                        left: !leftFullScreen ? nil : .init(text: LinkText.leftFullScreen, back: canToggleFullScreen ? { [weak self] in self?.toggleFullScreen() } : nil)) { [weak self] in self?.end() }
    }

    /// La première étape, dite autrement : l'ordinateur d'un ami, plusieurs écrans.
    private var firstStep: String? {
        if case let .waiting(host)? = borrowFlow?.state { return LendText.waiting(host) }
        if isBorrower { return LendText.preparing }
        return expectedScreens > 1 ? Ecran.link("connection.displays") : nil
    }

    /// Un échec : ce que l'on sait tout de suite, puis ce que l'ordinateur en
    /// dit, une fois interrogé.
    private func showProblem(_ message: String) {
        let alone = isFirst && AppModel.shared.sessions.all.allSatisfy { $0 === self }
        let home = SessionProblem.backHome(alone) { [weak self] in self?.dismissFailure() }
        let again: () -> Void = { [weak self] in self?.retry() }
        let reason = message.prefix(1).uppercased() + message.dropFirst()
        let name = host.name
        stageKind = .journey
        stageLeaving = false
        scene.isHidden = false
        inside = false
        steps.stop()
        // Une fin annoncée (inactivité, prêt repris, partage arrêté) n'est pas une panne.
        let sound: UISound = revealedAt != nil && (moved != nil || idleEnded != nil || shareEndText != nil || lendEndText != nil) || notPassed != nil ? .back : .snag
        let waits = leavePicture(revealedAt == nil ? nil : window, holding: lastSeen) { [weak self] in
            guard let self, self.phase != .ending, self.phase != .ended else { return }
            self.scene.trouble(sound)
            // La fin d'un emprunt a sa place à elle.
            if self.stageKind == .lend { self.scene.resume(.lend) }
        }
        defer { updateCompositing() }
        if let moved {
            problem = movedPage(moved, again: again, close: { [weak self] in self?.dismissFailure() }, home: home)
            return
        }
        if let notPassed {
            problem = .notPassed(name, why: notPassed, again: again, home: home)
            return
        }
        if let idleEnded, !isBorrower {
            problem = .ended(name, sentence: idleEnded.text, lead: nil, actions: (idleEnded.comeBack.map { [HomeAction(id: "back", title: $0, kind: .primary) { [weak self] in self?.comeBackIdle() }] } ?? []) + [home])
            return
        }
        if let text = shareEndText {
            let join: () -> Void = { [weak self] in
                self?.dismissFailure()
                AppModel.shared.join()
            }
            switch shareEndKind {
            case .removed: problem = .shareRemoved(name, sentence: text, home: home)
            case .stopped: problem = .shareStopped(name, sentence: text, join: join, home: home)
            default: problem = .ended(name, sentence: text, lead: nil, actions: [HomeAction(id: "join", title: Ecran.link("home.join"), kind: .primary, run: join), home])
            }
            return
        }
        if isBorrower {
            if let page = lendFinished(String(reason)) {
                stageKind = .lend
                // En train de sortir du plein écran : le bloc la prendra une fois sorti.
                if !waits { scene.resume(.lend) }
                lendPage = page
                return
            }
            // Son mot de passe a changé : la fenêtre qui le demande, à l'accueil.
            if case .badCredentials? = borrowFlow?.failure, let id = borrowSource?.computer {
                AppModel.shared.borrowed.passwordRefused(id)
                problem = .password(name, enter: { [weak self] in
                    self?.dismissFailure()
                    AppModel.shared.showWindow()
                    AppModel.shared.borrowPassword = AppModel.shared.borrowed.computer(id)
                }, home: home)
                return
            }
            problem = SessionProblem(name: name, title: Ecran.link("start.sessionStopped.theSessionStopped"), lead: String(reason), actions: [home], journal: true)
            return
        }
        if isGuest || watchHost != nil {
            problem = SessionProblem(name: name, title: String(localized: "La connexion a échoué"), lead: String(reason), actions: [home], journal: true)
            return
        }
        if message == RelayFailure.accessOff.text(name: name) {
            problem = .remoteOff(name, home: home)
            return
        }
        if !NetworkLink.shared.online {
            problem = .offline(name, again: again, home: home)
            return
        }
        problem = revealedAt != nil ? .stopped(name, reason: String(reason), again: again, home: home)
            : restartedStation ? .noPicture(name, again: again, home: home)
            : .failed(name, reason: String(reason), again: again, home: home)
        guard revealedAt == nil, !restartedStation else { return }
        // Répond-il encore ? Son état dit souvent la vraie raison.
        Task { [weak self] in
            guard let self else { return }
            await self.store.refresh(self.host, explicit: true)
            guard case .failed = self.phase, let s = self.store.status[self.host.id] else { return }
            switch (s.online, s.problem) {
            case (false, _) where self.store.canWake(self.host):
                self.problem = .asleep(name, wake: { [weak self] in
                    guard let self else { return }
                    self.store.wake(self.host)
                    self.dismissFailure()
                }, home: home)
            // Même règle que « Hors de chez vous ? » à l'accueil.
            case (false, _) where AppModel.shared.welcome.offerAway(self.host, status: s, ask: false):
                self.problem = .away(name, signIn: { [weak self] in
                    self?.dismissFailure()
                    AppModel.shared.signIn()
                }, home: home)
            case (false, _): self.problem = .silent(name, again: again, home: home)
            case (true, .passwordRefused?), (true, .certificateChanged?):
                let fix: () -> Void = { [weak self] in
                    guard let self, let p = s.problem else { return }
                    self.dismissFailure()
                    AppModel.shared.fix(p, of: self.host)
                }
                self.problem = s.problem == .passwordRefused ? .password(name, enter: fix, home: home) : .reinstalled(name, check: fix, home: home)
            default: break
            }
        }
    }

    /// L'emprunt refusé, resté sans réponse, ou fini. nil : une autre panne, que son message dit mieux.
    private func lendFinished(_ reason: String) -> StagePage? {
        let h = lendHost, close = HomeAction(id: "close", title: rg("lend.close")) { [weak self] in self?.dismissFailure() }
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
        let name = borrowSource?.name ?? "", whole = rg("lend.yourGamesAreClosedSee", ["a": name])
        let bye = name.isEmpty || name == GuestName.deviceName ? whole.range(of: ". ").map { String(whole[..<$0.lowerBound]) + "." } ?? whole : whole
        if let text = lendEndText {
            let said = switch lendEnd { case .takenBack?: rg("lend.tookBackTheComputer", ["h": h]); case .left?: LendFarewell.gaveBack; default: text.replacingOccurrences(of: "'", with: "’") }
            return .farewell(LendFarewell(title: said, text: bye, actions: [close]), farewell)
        }
        guard canComeBack else { return nil }
        return .farewell(LendFarewell(title: rg("lend.theConnectionDropped"), text: rg("lend.theComputerWillWaitFor", ["t": "%t"]), clock: LendClock(end: Date().addingTimeInterval(900), total: 900),
                                      actions: [HomeAction(id: "back", title: rg("lend.comeBack"), kind: .primary) { [weak self] in self?.comeBack() }, close]), farewell)
    }

    #if DEBUG
    /// Essai : l'hôte reprend l'ordinateur pendant la session d'un ami. Rend la place du bloc.
    func trialTakenBack() -> HomeLayout.Kind {
        lendEnd = .takenBack
        lendEndText = "Camille a repris l'ordinateur."
        showProblem("fin")
        return scene.kind
    }
    #endif

    /// L'appareil qui a la session ne répond plus, ou de nouveau : le bouton le suit.
    func movedChanged() {
        guard let moved, case .failed = phase, problem != nil else { return }
        let alone = isFirst && AppModel.shared.sessions.all.allSatisfy { $0 === self }
        problem = movedPage(moved, again: { [weak self] in self?.retry() }, close: { [weak self] in self?.dismissFailure() }, home: SessionProblem.backHome(alone) { [weak self] in self?.dismissFailure() })
    }

    /// « Réessayer » : la même connexion, dans une nouvelle session.
    func retry() {
        #if DEBUG
        if let trialRetry { return trialRetry() }
        #endif
        // Un titre jamais arrivé jusqu'à l'image est encore voulu.
        let again = host, title = revealedAt == nil ? wantedTitle : nil
        finish()
        AppModel.shared.reconnect(again, title: title)
    }

    func dismissFailure() {
        finish()
    }

    #if DEBUG
    /// Démonstration (`-demo YES -screen connecting|failed|session`) : la
    /// fenêtre de session sans ordinateur derrière, à l'étape demandée.
    func demo(_ screen: String) {
        if window == nil { openWindow() }
        // KyberNow Share : le partage et le prêt se jouent ici, sans Station.
        share.demo = true
        lend.demo = true
        modeLabel = "2560 × 1440 · 120 Hz"
        // `-demoCancel 50` : « Annuler » tant de millisecondes après le début.
        let cancel = UserDefaults.standard.integer(forKey: "demoCancel")
        if cancel > 0 { DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(cancel)) { [weak self] in self?.end() } }
        switch screen {
        case "failed":
            phase = .connecting
            // `-demoFailure accessoff|asleep|relay` : un refus du relais, avec le nom de l'ordinateur (le texte du cœur,
            // choisi par son code), à la place de la connexion.
            let text: String
            switch UserDefaults.standard.string(forKey: "demoFailure") {
            case "accessoff": text = RelayFailure.accessOff.text(name: host.name)
            case "asleep": text = RelayFailure.stationOffline.text(name: host.name)
            case "relay": text = RelayFailure.unreachable.text(name: host.name)
            default: text = String(localized: "la Station ne répond pas")
            }
            DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) { [weak self] in
                self?.showProblem(text)
                self?.phase = .failed(text)
            }
        case "restarting":
            phase = .connecting
            stationRestarting = true
            tell(.restarting)
        case "session", "bar", "stats":
            phase = .connecting
            tell(.connecting)
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.7) { [weak self] in
                self?.phase = .starting
                self?.tell(.firstImages)
            }
            DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) { [weak self] in
                guard let self else { return }
                self.revealedAt = Date()
                self.enter()
                if screen == "bar" { self.setBar(true) }
                if screen == "stats" { self.toggleStatsPanel() }
                self.demoStats()
            }
        default:
            phase = .connecting
            tell(.connecting)
        }
    }

    /// Démonstration : des mesures qui bougent, une fois par seconde (barre,
    /// menu de la barre des menus ; mode commun, comme les mesures du cœur
    /// qui arrivent par la file principale, aussi menu ouvert).
    private func demoStats() {
        #if DEBUG
        // `-demoPyroWave wifi|relay` : l'image en PyroWave choisi à la main, en Wi-Fi ou par
        // le relais (bandeau du début, puce de la barre, « Images perdues » et définition
        // ramenée des statistiques).
        let pyrowave = UserDefaults.standard.string(forKey: "demoPyroWave")
        if let pyrowave {
            demoLink = pyrowave == "relay" ? .relay : .wifi
            if pyrowave == "relay" { path = RouteInfo(transport: .relay, relay: Relay.defaultServer, rttClient: 24, rttStation: 11) }
            receivedCodec = .pyrowave
            lowered = LoweredMode(width: 1920, height: 1080, refresh: 60, mbps: 300)
            // `-demoStrained YES` : le bandeau du réseau qui sature à la place de celui du début.
            showPyroWaveBanner(strained: UserDefaults.standard.bool(forKey: "demoStrained"))
        }
        #else
        let pyrowave: String? = nil
        #endif
        let timer = Timer(timeInterval: 1, repeats: true) { [weak self] timer in
            MainActor.assumeIsolated {
                guard let self, self.phase == .streaming else { timer.invalidate(); return }
                var s = VideoStats()
                s.latencyMs = 11.5 + Double.random(in: 0 ... 1.6)
                s.fps = 60 + Double.random(in: -0.4 ... 0.4)
                s.mbps = pyrowave == nil ? 80 + Double.random(in: -3 ... 3) : 290 + Double.random(in: -8 ... 8)
                s.target = pyrowave == nil ? TargetBitrate(bitrate: 80_000_000, profile: 80_000_000, reason: 0)
                    : TargetBitrate(bitrate: 320_000_000, profile: 320_000_000, reason: 3)
                s.width = 2560
                s.height = 1440
                s.format = "4:2:0 8 bits"
                if pyrowave != nil, Int.random(in: 0 ..< 6) == 0 { s.lostFrames = 1 }
                self.stats = s
                self.followNetwork(s)
                self.statsHistory.append(s)
                if self.statsHistory.count > 30 { self.statsHistory.removeFirst() }
                self.latencyHistory.append(s.latencyMs ?? 0)
                if self.latencyHistory.count > 40 { self.latencyHistory.removeFirst() }
            }
        }
        RunLoop.main.add(timer, forMode: .common)
    }

    /// Démonstration : la manette (combo, gauche, droite, haut, bas, a, b).
    func trialPad(_ key: String) {
        let go: (PadKey) -> Void = { [weak self] in if self?.dialogPad != nil { self?.answerDialog($0) } else { self?.gamepadNavigate($0) } }
        switch key {
        case "combo": gamepadCombo()
        case "gauche": go(.left)
        case "droite": go(.right)
        case "haut": go(.up)
        case "bas": go(.down)
        case "a": go(.accept)
        default: go(.back)
        }
    }

    /// Démonstration : un état de la session, demandé de l'extérieur (Trial.swift).
    func trial(_ state: String) {
        switch state {
        case "accord": borrowFlow?.demo(nil, waiting: nil)
        case "coupe": phaseChanged(.reconnecting(attempt: 1, of: 5))
        case "reprise": phaseChanged(.streaming)
        case "ailleurs":
            endedByComputer = true
            showTakenOver()
            takenOver?.known = false
            DispatchQueue.main.asyncAfter(deadline: .now() + 1.2) { [weak self] in self?.phaseChanged(.ended(error: nil, report: nil)) }
        case "faible": showHint(.weak(55, 24), after: 0, for: 14)
        case "demande": showHint(.request(ShareGuest(id: "d", name: "Nadia", app: "ios", role: .spectator, pending: true, viaRelay: true)), after: 0, for: 14)
        case "micro": micUI.set(true); refreshMic(); showHint(.notice(Ecran.session("micro.microphoneSentTo", ["n": host.name]), .micro), after: 0, for: 4)
        case "tout": demoEverything(recording: true); cameraState = .sending
        default: break
        }
    }

    /// Essai hors écran : une seconde de mesures de plus (tests/peinture).
    func trialMeasures(_ latency: Double) {
        var s = stats ?? VideoStats()
        s.latencyMs = latency
        stats = s
        statsHistory.append(s)
    }

    /// Démonstration sans fenêtre : la session « en image », sa barre ouverte,
    /// pour la dessiner dans un PNG (`bar-render`, SharePanel.swift) sans rien
    /// ouvrir à l'écran.
    func demoHeadless() {
        share.demo = true
        lend.demo = true
        phase = .streaming
        revealedAt = Date()
        modeLabel = "2560 × 1440 · 120 Hz"
        var s = VideoStats()
        s.latencyMs = 11.8
        s.fps = 120
        s.mbps = 80
        s.width = 2560
        s.height = 1440
        s.format = "4:2:0 8 bits"
        stats = s
        latencyHistory = (0..<40).map { 11 + Double($0 % 7) * 0.35 }
        setBar(true)
    }

    /// Démonstration : tout ce que la barre peut montrer à la fois (caméra, micro, enregistrement, écrans de
    /// l'ordinateur, écran du Mac changé, définition à remettre) ; `recording` : l'enregistrement en cours.
    /// `banner` : PyroWave en Wi-Fi (`pyrowave`) ou Auto sur un autre réseau (`network`), bandeau compris.
    func demoEverything(recording active: Bool, banner: String? = nil, screens list: [KyberDisplay] = []) {
        cameraOffered = true
        micUI.set(true)
        _ = micUI.changed(.on, computer: host.name)
        refreshMic()
        // Les textes du cœur, sans Station.
        let texts = Locale.preferredLanguages.first?.hasPrefix("en") == true
            ? #"{"record":"Record","pill":"Recording · {time}","stop":"Stop recording","on_computer":"On the computer","guest_pill":"Recording","guest_tooltip":"Matthieu is recording the session.","disabled":""}"#
            : #"{"record":"Enregistrer","pill":"Enregistrement · {time}","stop":"Arrêter l'enregistrement","on_computer":"Sur l'ordinateur","guest_pill":"Enregistrement","guest_tooltip":"Matthieu enregistre la session.","disabled":""}"#
        recording = RecordingState(json: #"{"available":true,"allowed":true,"active":\#(active),"elapsed":134,"texts":\#(texts)}"#)
        guard !isVisitor else { return }
        demoUpscale = UpscaleRule()
        demoUpscale?.set(host.settings.upscaleSettings)
        demoUpscale?.demo(cut: false)
        modeRestoreOffer = String(localized: "Remettre \(LinkFormat.dims(2560, 1440))")
        screenOffer = ScreenMode(width: 3024, height: 1964, refresh: 120)
        virtualDisplay = false
        screens = list
        if banner == "pyrowave" {
            demoLink = .wifi
            receivedCodec = .pyrowave
            showPyroWaveBanner()
        } else if banner == "network" {
            showAutoNetworkBanner()
        }
    }

    /// Essai de la colonne du bouton flottant (tests/session-bar) : la barre
    /// ouverte comme par un clic sur un bouton posé là (repère de la vue de
    /// session, origine en haut à gauche).
    func demoFloatingBar(at button: CGRect, spot: CGPoint = .zero) {
        demoSpot = spot
        barVisible = true
        barAnchor = button
    }

    /// Démonstration : la session d'un invité (sans Station), à l'étape demandée
    /// (`-demoGuest spectator|player|player_kbm`).
    func demoGuest(role: ShareRole) {
        demo("session")
        shareRole = role
    }

    /// Démonstration sans fenêtre : regarder un ordinateur du compte, sa barre ouverte (tests/session-bar).
    func demoWatchHeadless(_ screens: [ShareWatchScreen]) {
        guest = ShareFound(demoComputer: host.name, host: host.name, role: .spectator, watch: ShareWatch(demoScreens: screens))
        shareImage = ShareImage.demo("1080p60", 1920, 1080, 60, follows: false)
        demoHeadless()
    }

    /// Démonstration : regarder un ordinateur du compte, deux écrans dans « Écran ».
    func demoWatch() {
        let screens = [ShareWatchScreen(demoID: 1, label: "Écran 1 — 3840 × 2160"), ShareWatchScreen(demoID: 2, label: "Écran 2 — 2560 × 1440")]
        guest = ShareFound(demoComputer: host.name, host: host.name, role: .spectator, watch: ShareWatch(demoScreens: screens))
        demo("session")
    }

    /// Démonstration : l'image que reçoit l'invité (nil : encore inconnue), avec
    /// l'avis du cœur s'il y en a un (`moment-render:lag|limit`).
    func demoShareImage(_ image: ShareImage?, notice: String? = nil) {
        guard isGuest else { return }
        if let image { shareImageChanged(image, notice: notice) } else { shareImage = nil }
    }

    /// Démonstration : la session passe par le relais (`RouteInfo`), pour dessiner
    /// la puce « Par le relais » et la ligne « Chemin ».
    func demoPath(_ info: RouteInfo) {
        path = info
    }

    /// Démonstration : l'hôte change le rôle de l'invité.
    func demoRoleChanged(_ role: ShareRole) {
        guard isGuest else { return }
        let previous = shareRole
        shareRoleChanged(role, previous: previous)
    }

    /// Démonstration : la session d'emprunt (sans Station) : `waiting`
    /// (« En attente de {hôte}… »), sinon en image, le prêt jusqu'à `until`.
    func demoBorrow(waiting: Bool, until: Date?) {
        openWindow()
        modeLabel = "2560 × 1440 · 120 Hz"
        let host = borrowSource?.hostHint.nonEmpty ?? "Matthieu"
        if waiting {
            phase = .preparing
            // Comme au vrai démarrage : la vue suit l'emprunt.
            borrowWatch = borrowFlow?.objectWillChange.sink { [weak self] _ in self?.objectWillChange.send() }
            borrowFlow?.demo(nil, waiting: host)
            return
        }
        loan = LendLoan(demoComputer: "PC-SALON", host: host, until: until)
        demo("session")
    }

    /// Démonstration : le préavis, ou la fin du prêt (`taken_back`, `time_up`,
    /// `slot_end`, `lost` : réseau perdu, « Revenir »).
    func demoLend(_ moment: String) {
        guard isBorrower, isLive else { return }
        let host = lendHost
        switch moment {
        case "notice":
            lendNoticed(LendNotice(reason: .takenBack, at: Date().addingTimeInterval(120)),
                        text: LendNotice(reason: .takenBack, at: Date()).text(name: host))
        case "lost":
            endedByComputer = true
            fail(String(localized: "l'ordinateur prêté ne répond plus"))
        default:
            let text = moment == "time_up" ? String(localized: "Le prêt est terminé.")
                : moment == "slot_end" ? String(localized: "Votre créneau est terminé.") : String(localized: "\(host) a repris l'ordinateur.")
            lendEndText = text
            endedByComputer = true
            fail(text)
        }
    }

    /// Démonstration sans fenêtre : la session d'emprunt en image, sa barre
    /// ouverte (prêt jusqu'à dans 1 h 20), ou l'attente de l'hôte.
    func demoHeadlessBorrow(waiting: Bool) {
        if waiting {
            phase = .preparing
            borrowFlow?.demo(nil, waiting: lendHost)
            return
        }
        loan = LendLoan(demoComputer: "PC-SALON", host: lendHost, until: Date().addingTimeInterval(80 * 60 + 30))
        demoHeadless()
    }

    /// Démonstration : une demande d'emprunt arrive dans la session de l'hôte.
    func demoLendRequest(name: String, slot: Bool = false) {
        lend.demo = true
        var view = lend.view ?? LendView()
        view.requests.append(LendRequest(id: UUID().uuidString, name: name, app: "ios", viaRelay: true, since: Date(), slot: slot))
        lend.demoSet(view)
    }

    /// Démonstration : l'hôte arrête le partage ou retire l'invité.
    func demoShareEnded(removed: Bool) {
        guard isGuest, isLive else { return }
        let host = guest?.host ?? "Léa"
        shareEnded(removed ? String(localized: "\(host) vous a retiré du partage.") : String(localized: "\(host) a arrêté le partage."))
        endedByComputer = true
        fail(shareEndText ?? "")
    }

    /// Démonstration : fin venue de l'ordinateur (Admin, un autre appareil),
    /// ou erreur (`error`), comme le cœur les dit.
    func demoEndedByComputer(error: String?) {
        guard isLive else { return }
        endedByComputer = true
        endError = error
        end()
    }
    #endif
}
