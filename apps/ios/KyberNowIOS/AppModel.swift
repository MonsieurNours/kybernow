// État de l'app : ordinateurs, découverte sur le réseau, iCloud, écran en
// cours, session. L'accueil, et par-dessus l'ajout, les réglages ou la
// session (plein écran, toujours en paysage sur iPhone).

import Combine
import KyberKit
import Network
import SwiftUI

@MainActor
final class AppModel: ObservableObject {
    /// Les premiers pas : ajouter, rejoindre, un compte (Cristal/TouchJourney.swift).
    let journey = JourneyModel()
    /// Le mot de passe d'un ordinateur prêté, demandé à « Emprunter ».
    @Published var borrowPassword: BorrowedComputer?
    /// « Prêter {ordinateur} », depuis l'accueil ou les réglages.
    @Published var lending: Host? { didSet { if let h = lending, h.id != oldValue?.id { prepareLend(h) } } }
    /// Associer une console, les comptes, envoyer et recevoir (`ConsoleDialogs`).
    lazy var consoles = ConsoleSheets(app: self)
    @Published var consoleSection = ConsoleSection.picture
    @Published var lendModel: LendHostModel?
    /// Un prêt vient de finir : « L'ordinateur est de nouveau à vous », lu une fois.
    @Published var lendBack: UUID?
    @Published var lendApps: [LendAllowed.App] = []
    #if DEBUG
    var demoLendError: String?
    /// Vitrine : la définition de l'écran des maquettes.
    var demoScreen: String?
    #endif
    /// Les réglages, une page par-dessus l'accueil ou la session (Cristal/SettingsDesk.swift).
    @Published var settingsPage: SettingsPage? {
        // Ouverts pendant une session : elle prend ce qui a changé.
        didSet {
            session?.covered = settingsPage != nil
            if settingsPage == nil, oldValue != nil { session?.settingsReturned() }
        }
    }
    /// L'écran « Réglage du HDR » ouvert depuis l'accueil (démonstration) ;
    /// les réglages l'ouvrent eux-mêmes, par-dessus leur fiche.
    @Published var calibrating = false { didSet { session?.covered = calibrating || settingsPage != nil } }
    /// Ordinateur mis en avant sur l'accueil.
    @Published var selected: UUID?
    @Published private(set) var session: SessionController? {
        // « Refaire le test » ou Auto choisi pendant la session : le panneau du test à sa fin.
        didSet { if session == nil, let id = oldValue?.host.id { autoTest.sessionEnded(id) } }
    }
    /// La partie en cours sur une console PlayStation (une session à la fois).
    @Published private(set) var consoleSession: PlayStationSession?
    /// Le modèle de l'app (la partie l'atteint pour ouvrir les réglages de la console).
    static weak var shared: AppModel?
    /// Le lancement animé (une fois par démarrage de l'app).
    @Published var launched = false
    @Published var toast: String?
    /// Le dernier avis, le temps qu'il se referme, et son signe.
    private(set) var lastToast = ""
    private(set) var toastWarning = false
    private(set) var toastIcon = KN.Icon.ok
    private var toastCount = 0
    /// Ce que montre l'accueil : lui-même, un mot de passe changé, une Station réinstallée.
    @Published var homePage: HomePage = .home
    /// La feuille ou le menu ouvert par-dessus l'accueil.
    @Published var panel: HomePanel?
    @Published var menu: HomeMenu?
    /// « Retirer », « Se déconnecter du compte » : à confirmer.
    @Published var removing: HomeRemoval?
    @Published var signingOut: KyberAccount?
    /// Clair, sombre, ou comme l'appareil.
    @Published var appearance = KNAppearance(rawValue: UserDefaults.standard.string(forKey: "appearance") ?? "") ?? .system {
        didSet { UserDefaults.standard.set(appearance.rawValue, forKey: "appearance") }
    }
    /// La rubrique à ouvrir dans les réglages d'un ordinateur.
    /// La place de l'ordinateur montré, dans la suite de l'accueil.
    var lastIndex = 0
    /// Le bloc de cristal : né avec l'app, jamais pendant une session (docs/plongee.md).
    let stage = StageDirector()
    let titles = TitleStore()
    #if DEBUG
    /// Vitrine : les listes de l'accueil et leurs noms.
    var demoLists: [UUID: String] = [:]
    var demoHomeList: String?
    var demoMenu: String?
    @Published var vitrine: VitrinePage?
    /// L'écran refuse de se coucher : la vue se couche seule.
    @Published var vitrineTurned = false
    @Published var vitrineInstant: Double?
    @Published var vitrineBanner: HomeBanner?
    @Published var vitrineState: String?
    @Published var vitrineSession: TouchVitrineSession?
    @Published var vitrineSettings: TouchVitrineSettings?
    #endif
    /// Ordinateur à ouvrir une fois l'accord donné : l'appareil est en
    /// données mobiles et « Sessions en données mobiles » est coupé.
    @Published var mobileDataAsk: UUID?
    /// La question des données mobiles posée pour « Regarder » : l'accord regarde.
    private var watchAfterMobileData: UUID?
    /// Le titre choisi avant cette question : il s'ouvre avec la session.
    var titleAfterMobileData: GameTitle?
    /// Un titre choisi attend son ordinateur (Cristal/Modele.swift).
    var plannedWatch: AnyCancellable?

    let store: HostStore
    /// Les comptes KyberNow de cet appareil et leurs ordinateurs (Accounts.swift).
    let accounts: AccountStore
    /// Les ordinateurs que des amis prêtent à cet appareil (docs/pret.md), à part des siens.
    let borrowed: BorrowedStore
    /// Consoles PlayStation : comptes PSN, consoles, associations (docs/playstation.md).
    let playstation: PlayStationStore
    /// Le panneau du test du profil Auto (AutoProfile.swift, AutoTestView.swift).
    let autoTest: AutoTestModel
    /// Les appareils proches : devenir un écran, en ajouter un (Cristal/NearTouch.swift).
    let near: NearDesk
    /// Accueil au premier lancement et incitation au compte KyberNow (Welcome.swift).
    let welcome: WelcomeStore
    /// Comptes et associations PlayStation par iCloud, dans les deux sens.
    private var playstationCloud: PlayStationCloud?
    let discovery = Discovery()
    let cloud = CloudSync()
    let prefs = Preferences.shared
    private var bag: Set<AnyCancellable> = []
    /// Chemin réseau de l'appareil, lu au moment de se connecter.
    private let path = NWPathMonitor()

    init() {
        DevicePower.watch()
        #if DEBUG && targetEnvironment(simulator)
        let demo = UserDefaults.standard.bool(forKey: "demo") || TouchVitrine.on
        #else
        let demo = false
        #endif
        // La clé de cet appareil (relais privé), avant tout relais ou tunnel.
        DeviceKey.install()
        store = HostStore(demo: demo)
        accounts = AccountStore(hosts: store)
        welcome = WelcomeStore(accounts: accounts, demo: demo)
        borrowed = BorrowedStore(demo: demo)
        playstation = PlayStationStore(demo: demo)
        near = NearDesk(store: store, defaults: .standard)
        playstation.woke = { _ in UISounds.shared.play(.lamp) }
        // L'écran du test du profil Auto : celui de l'appareil (« Comme cet écran »).
        autoTest = AutoTestModel(store: store)
        defer { journey.app = self }
        autoTest.screen = { _ in DeviceDisplay.native() }
        // L'accueil suit l'état de ses ordinateurs ; pendant une session, rien ne le redessine.
        store.objectWillChange.sink { [weak self] _ in
            guard let self, HomeRules.redraws(session: session != nil, console: consoleSession != nil) else { return }
            objectWillChange.send()
        }.store(in: &bag)
        borrowed.objectWillChange.sink { [weak self] _ in self?.objectWillChange.send() }.store(in: &bag)
        playstation.attach(hosts: store)
        playstation.staying = { [weak self] in
            let from = self?.place
            return { self?.place == from }
        }
        playstation.mayOpen = { [weak self] in self?.session == nil && self?.playstation.sessions.isEmpty != false }
        playstation.woke = { _ in UISounds.shared.play(.lamp) }
        playstation.forgetPicture = { [store] in store.imagery.forget(.console($0)) }
        playstation.objectWillChange.sink { [weak self] _ in self?.objectWillChange.send() }.store(in: &bag)
        // La partie s'ouvre en plein écran ; finie, l'accueil revient.
        PlayStationSession.onOpen = { [weak self] s in
            withAnimation(Theme.join) { self?.consoleSession = s }
        }
        playstation.$sessions
            .filter(\.isEmpty)
            .sink { [weak self] _ in
                guard self?.consoleSession != nil else { return }
                withAnimation(Theme.join) { self?.consoleSession = nil }
            }
            .store(in: &bag)
        // Comptes KyberNow : leurs avis (« Connecté à {compte}. », compte
        // déconnecté), et l'adresse de leurs ordinateurs vus sur ce réseau.
        accounts.objectWillChange.sink { [weak self] _ in self?.objectWillChange.send() }.store(in: &bag)
        discovery.$found
            .receive(on: DispatchQueue.main)
            .sink { [weak self] in self?.accounts.noteNetwork($0) }
            .store(in: &bag)
        accounts.onNotice = { [weak self] in self?.show($0) }
        welcome.objectWillChange.sink { [weak self] _ in self?.objectWillChange.send() }.store(in: &bag)
        welcome.onNotice = { [weak self] in self?.show($0) }
        store.onLendBack = { [weak self] id in
            guard let self, session?.host.id != id else { return }
            lendBack = id
            // Lu : une minute avec l'app sous les yeux, puis l'accueil ordinaire.
            Task { @MainActor [weak self] in
                var seen = 0
                while seen < 60, self?.lendBack == id {
                    try? await Task.sleep(for: .seconds(1))
                    if UIApplication.shared.applicationState == .active { seen += 1 }
                }
                if self?.lendBack == id { self?.lendBack = nil }
            }
        }
        defer { Self.shared = self }
        #if DEBUG
        // La vitrine ne parle ni n'écoute le réseau : aucun vrai ordinateur sur une photographie.
        if !TouchVitrine.on { listen() }
        // Face à la Station d'essai déclarée, rien n'est posé.
        near.demo = demo && RealNetwork.trial == nil
        if !TouchVitrine.on { near.attach(self) }
        #else
        listen()
        near.attach(self)
        #endif
        selected = store.ordered.first?.id
        // iCloud : les ordinateurs du Mac arrivent tout seuls si la synchro est
        // active (pas en démonstration : ses ordinateurs restent les siens).
        if !demo {
            cloud.$hosts
                .sink { [weak self] list in self?.importCloud(list) }
                .store(in: &bag)
            // Les consoles : publiées et reprises (comptes, associations), même
            // réglage (PlayStationCloud, commun aux apps Apple).
            let prefs = prefs
            let consoles = PlayStationCloud(store: playstation) { prefs.icloudSync }
            playstationCloud = consoles
            prefs.$icloudSync
                .removeDuplicates()
                .sink { [weak consoles] on in if on { consoles?.schedule() } else { consoles?.forget() } }
                .store(in: &bag)
            // Retour au premier plan, autre compte iCloud : le Trousseau iCloud arrive parfois après la liste.
            NotificationCenter.default.publisher(for: UIApplication.didBecomeActiveNotification)
                .sink { [weak consoles] _ in consoles?.schedule() }
                .store(in: &bag)
            NotificationCenter.default.publisher(for: .NSUbiquityIdentityDidChange)
                .sink { [weak consoles] _ in
                    consoles?.forget()
                    consoles?.schedule()
                }
                .store(in: &bag)
        }
        // Mise à jour des Stations : la version lancée, et l'avis au premier
        // lancement après une mise à jour de l'app (LinkUI.swift).
        store.stationNoticeAtLaunch()
        startTitles()
        #if DEBUG && targetEnvironment(simulator)
        // Vérification des écrans sans Station (simulateur) : `-demo YES`, les
        // ordinateurs de démonstration de LinkUI.swift (`-demoState`, `-demoStation`,
        // `-demoProblem`…), `-hostIndex 0|1|2` (l'ordinateur choisi, dans l'ordre de
        // l'accueil), `-demoWaking YES` (son réveil en cours), `-screen
        // settings|app|add|connecting|restarting|session|bar`, `-section
        // picture|sound|controls|network|statistics|station` (rubrique des réglages).
        // Manette à l'écran : `-demoPad full|simple` (affichée), `-demoPadSize
        // small|medium|large`, `-demoPadOpacity 0.3`, `-demoPadHaptics
        // off|light|medium|strong`, `-demoPadPress a,lt,dpad,leftStick`
        // (commandes montrées appuyées) ; `-demoKeyboard YES` : clavier sorti.
        // Prêter l'ordinateur : `-demoBorrowed free|busy|lent|locked|off|offline|refused|slot|slot-now`
        // (« Ordinateur de Matthieu » sur l'accueil, en scène avec `-demoBorrowedSelected YES`) ;
        // `-screen borrow` : la session d'emprunt (`-demoBorrowWaiting YES` : « En attente de Matthieu… »,
        // `-demoBorrowOpen YES` : sans fin prévue, `-demoBorrowThen notice|taken_back|lost`) ;
        // `-screen invite` : un lien d'invitation ouvert ; `-screen bar -demoLend YES` (`-demoLendCode YES`,
        // `-demoLendRequest Léa`) : le panneau « Prêter l'ordinateur… » ; `-demoLent YES` : le premier
        // ordinateur prêté à Léa (`-demoLent notice` : pendant le préavis de reprise).
        guard demo else { return }
        // La vitrine pose ses propres données (Cristal/VitrineTouch.swift).
        if TouchVitrine.on {
            DispatchQueue.main.async { TouchVitrine.run(self) }
            return
        }
        store.loadDemo()
        // La Station d'essai déclarée, la première de la liste (Model.swift).
        store.joinTrialStation()
        // `-demoPlayStation YES` : deux comptes PSN, une console associée avec les deux, une autre sur le réseau.
        if UserDefaults.standard.bool(forKey: "demoPlayStation") { playstation.loadDemo() }
        let list = store.ordered
        let index = UserDefaults.standard.integer(forKey: "hostIndex")
        selected = list.indices.contains(index) ? list[index].id : list.first?.id
        if let host = selectedHost { demoPad(host) }
        // `-demoWatch YES` : l'ordinateur choisi vient d'un compte qui a les deux droits ; `-screen watch` : le regarder.
        if UserDefaults.standard.bool(forKey: "demoWatch"), var h = selectedHost {
            h.account = AccountLink(key: "demo", relay: Relay.defaultServer, station: "demo")
            store.update(h)
        }
        if let state = UserDefaults.standard.string(forKey: "demoBorrowed") {
            borrowed.loadDemo(state)
            if UserDefaults.standard.bool(forKey: "demoBorrowedSelected") { selected = borrowed.computers.first?.id }
        }
        // Une Station qui sait prêter (0.9.0), pour « Prêter l'ordinateur… » et l'accueil d'un ordinateur prêté.
        let lendDemo = UserDefaults.standard.string(forKey: "demoLent") != nil || UserDefaults.standard.bool(forKey: "demoLend")
            || UserDefaults.standard.string(forKey: "demoLendRequest") != nil
        if lendDemo, let host = selectedHost {
            let i = store.status[host.id]?.info
            store.setDemoStatus(HostStatus(online: true, info: HostInfo(hostname: i?.hostname ?? host.name, gpu: i?.gpu, av1: i?.av1 ?? false, os: i?.os,
                                                                        adminVersion: "0.9.0", station: i?.station, maxScreens: i?.maxScreens ?? 1,
                                                                        lend: LendInfo(available: true, enabled: true), hdr: i?.hdr ?? .none)), for: host.id)
        }
        if let lent = UserDefaults.standard.string(forKey: "demoLent"), let host = selectedHost {
            store.setDemoLend(LendView(state: .lent, borrower: LendBorrower(name: "Léa", until: Date().addingTimeInterval(2 * 3600)),
                                       notice: lent == "notice" ? LendNotice(reason: .takenBack, at: Date().addingTimeInterval(102)) : nil), for: host.id)
        }
        if UserDefaults.standard.bool(forKey: "skipLaunch") { launched = true }
        // Accueil et compte KyberNow : `-demoWelcome 1|2|3`, `-demoAccountCard YES|final`,
        // `-demoPairedHint YES`, `-demoAway YES` (Welcome.swift).
        welcome.applyDemo(selected: selectedHost)
        // `-demoWaking YES` : le réveil de l'ordinateur choisi, déjà lancé.
        if UserDefaults.standard.bool(forKey: "demoWaking"), let host = selectedHost { store.wake(host) }
        demoNear()
        switch UserDefaults.standard.string(forKey: "screen") {
        case "add": add()
        case "join": join()
        case "guest":
            // `-screen guest -demoRole spectator|player|kbm|player_kbm` : la session d'un invité, sans Station.
            launched = true
            let role: ShareRole = switch UserDefaults.standard.string(forKey: "demoRole") { case "player": .player; case "kbm": .kbm; case "player_kbm": .playerKbm; default: .spectator }
            openGuestSession(ShareFound(demoComputer: "PC-DE-MATTHIEU", host: "Matthieu", role: role))
        case "borrow":
            launched = true
            let target = LendTarget(host: "192.168.1.30", port: 37462, fingerprint: nil)
            openBorrowSession(BorrowSource(target: target, credentials: .code("482915"), name: "Camille", hostHint: "Matthieu"))
        case "watch": if let id = selectedHost?.id { watch(id) }
        case "invite":
            if let invite = Lend.parseInvite("kybernow://borrow?host=192.168.1.30&port=37462&fp=sha256:ab12&login=camille") { journey.open(invite) }
        case "app": settingsPage = .app(nil)
        // `-screen psSession -demoPlayStation YES -psDemo bar|padbar|stats|keyboard|pad|connecting|ended` :
        // une partie sur console, sans console (une mire).
        case "psSession":
            launched = true
            if let c = playstation.consoles.first {
                let s = PlayStationSession(console: c, address: c.address, registered: "", settings: "{}", layout: "{}", fullScreen: true,
                                           onFullScreen: { _ in }) { [weak self] _, _ in self?.consoleSession = nil }
                s.demo(UserDefaults.standard.string(forKey: "psDemo"))
            }
        // `-screen hdrCalibration -calibrationStep 0…3` (avec `-hdrScreen YES`) : l'écran « Réglage du HDR ».
        case "hdrCalibration": calibrating = true
        case "settings": if let id = selected { settingsPage = .computer(id, Self.demoSection?.page) }
        // `-screen display [-demoPlace left] [-demoSlowImage 6] [-demoDisplayThen leaving]` : cet appareil, écran de plus du premier ordinateur.
        case "display":
            launched = true
            // L'accueil d'abord, comme en vrai : le bloc en part.
            DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) { [weak self] in
                guard let self, let h = store.ordered.first, let o = NearOpened(demo: "1", computer: h.id.uuidString, name: h.name, place: UserDefaults.standard.string(forKey: "demoPlace") == "left" ? .left : .right) else { return }
                openAsDisplay(o)
            }
            if UserDefaults.standard.string(forKey: "demoDisplayThen") == "leaving" {
                DispatchQueue.main.asyncAfter(deadline: .now() + 9) { [weak self] in self?.session?.withdraw() }
            }
        case "connecting", "restarting", "session", "bar":
            if let host = selectedHost {
                launched = true
                let controller = SessionController(host: host, store: store) { [weak self] _ in self?.session = nil }
                session = controller
                switch UserDefaults.standard.string(forKey: "screen") {
                case "connecting": controller.demo(.connecting)
                case "restarting": controller.demo(.restarting)
                case "bar": controller.demo(.bar)
                default: controller.demo(.image)
                }
            }
        default: break
        }
        #endif
    }

    /// Les ordinateurs annoncés sur ce réseau, et le chemin par lequel on y est.
    private func listen() {
        discovery.start()
        path.start(queue: DispatchQueue(label: "fr.leslignesclaires.kybernow.path"))
    }

    #if DEBUG && targetEnvironment(simulator)
    /// Réglages de la manette à l'écran de démonstration (`-demoPad…`).
    private func demoPad(_ host: Host) {
        var h = host
        let d = UserDefaults.standard
        if let layout = d.string(forKey: "demoPad").flatMap(ScreenPadLayout.init(rawValue:)) {
            h.settings.screenPad = true
            h.settings.screenPadLayout = layout
        }
        if let size = d.string(forKey: "demoPadSize").flatMap(ScreenPadSize.init(rawValue:)) { h.settings.screenPadSize = size }
        if d.object(forKey: "demoPadOpacity") != nil { h.settings.screenPadOpacity = min(1, max(0.2, d.double(forKey: "demoPadOpacity"))) }
        if let haptics = d.string(forKey: "demoPadHaptics").flatMap(ScreenPadHaptics.init(rawValue:)) { h.settings.screenPadHaptics = haptics }
        store.update(h)
    }
    #endif

    #if DEBUG
    /// Rubrique ouverte d'emblée dans les réglages d'un ordinateur (`-section`).
    static var demoSection: ComputerSection? {
        UserDefaults.standard.string(forKey: "section").flatMap(ComputerSection.init(rawValue:))
    }
    #endif

    var selectedHost: Host? {
        guard selectedBorrowed == nil else { return nil }
        return selected.flatMap { store.host($0) } ?? store.ordered.first
    }

    /// L'ordinateur d'un ami en scène (choisi, ou le seul quand il n'y a pas d'ordinateur à soi).
    var selectedBorrowed: BorrowedComputer? {
        borrowed.computers.first { $0.id == selected } ?? (store.hosts.isEmpty ? borrowed.computers.first : nil)
    }

    // MARK: - Réseau

    /// Annoncés sur le réseau et pas encore ajoutés.
    var newOnNetwork: [Discovery.Found] {
        discovery.found.filter { found in
            !store.hosts.contains { $0.name == found.name || Fingerprint.same($0.consoleFingerprint, found.fingerprint) }
        }
    }

    // MARK: - iCloud

    private func importCloud(_ list: [CloudHost]) {
        // Démonstration : les ordinateurs d'iCloud n'entrent pas dans le magasin de démo.
        guard prefs.icloudSync, !store.demo else { return }
        // La même empreinte : il est déjà là, ajouté d'ici.
        for c in list where store.host(c.id) == nil && store.same(c.consoleFingerprint) == nil {
            if let password = cloud.password(for: c.id) {
                store.add(cloud.host(c), password: password)
            }
        }
    }

    func addFromCloud(_ c: CloudHost) -> Bool {
        HomeRules.fromCloud(known: store.host(c.id) ?? store.same(c.consoleFingerprint), password: cloud.password(for: c.id),
                            refused: { store.status[$0.id]?.problem == .passwordRefused },
                            add: { store.add(cloud.host(c), password: $0) },
                            renew: { _ = store.renew($0, address: c.address, port: c.consolePort, username: c.username, password: $1, relay: c.relay, byCode: $0.pairedByCode == true) })
    }

    // MARK: - Session

    /// `mobileDataOK` : l'accord est donné (alerte de l'accueil), la session
    /// part même en données mobiles.
    /// `title` : le jeu ou l'app à ouvrir au début de la session.
    func connect(_ id: UUID, title: GameTitle? = nil, mobileDataOK: Bool = false, synced: Bool = false) {
        // Une session à la fois : pas d'ordinateur pendant une partie sur console.
        guard session == nil, consoleSession == nil, let host = store.host(id) else { return }
        if !mobileDataOK, !prefs.allowCellular, onMobileData {
            watchAfterMobileData = nil
            titleAfterMobileData = title
            mobileDataAsk = id
            return
        }
        if watchAfterMobileData == id {
            watchAfterMobileData = nil
            watch(id, mobileDataOK: true)
            return
        }
        // Le droit « Regarder » seul : « Se connecter » n'est pas proposé, on regarde.
        if store.watchOnly(host) {
            watch(id, mobileDataOK: true)
            return
        }
        // Ordinateur du compte : ses réglages synchronisés relus juste avant (1,5 s au plus).
        if !synced, let accounts = store.accounts, accounts.syncsBeforeSession(host) {
            selected = id
            Task {
                let from = place
                await accounts.beforeSession(host)
                // Parti ailleurs pendant ce temps : la session ne s'ouvre pas toute seule.
                guard place == from else { return }
                connect(id, title: title, mobileDataOK: true, synced: true)
            }
            return
        }
        selected = id
        let controller = SessionController(host: host, store: store) { [weak self] _ in
            self?.session = nil
        }
        controller.openedTitle = title ?? titleAfterMobileData
        titleAfterMobileData = nil
        session = controller
        controller.start()
    }

    /// Une session d'un autre fichier de l'app (Cristal/NearTouch.swift).
    func begin(_ controller: SessionController) {
        session = controller
        #if DEBUG
        if store.demo, controller.near != nil { return controller.demo(.image) }
        #endif
        controller.start()
    }
    func endSession() { session = nil }

    #if DEBUG
    /// Comme sur l'Apple TV : `-demoAsked YES`, le premier ordinateur demande cet appareil quatre secondes plus tard ;
    /// `-demoAskedTwice 8`, une autre demande la remplace alors ; `-demoPatience 3`, au lieu de 60 s ; `-demoWaiting 20`, l'écran se prépare.
    private func demoNear() {
        let args = UserDefaults.standard, patience = args.double(forKey: "demoPatience")
        guard store.demo, let h = store.ordered.first else { return }
        if patience > 0 { NearCenter.patience = .seconds(patience) }
        func ask(_ id: String, _ from: NearWho?, after: Double) {
            DispatchQueue.main.asyncAfter(deadline: .now() + after) { [weak self] in
                self?.near.center.show(request: NearRequest(id: id, what: .screen, place: .right, from: from, computerID: h.id.uuidString, computer: h.name, until: Date().addingTimeInterval(60)))
            }
        }
        if args.bool(forKey: "demoAsked") { ask("1", nil, after: 4) }
        if args.double(forKey: "demoAskedTwice") > 0 { ask("2", NearWho(id: "9", name: "iPad de Léa"), after: args.double(forKey: "demoAskedTwice")) }
        // Après l'arrivée au premier plan, qui annule ce qui se préparait.
        let wait = args.double(forKey: "demoWaiting")
        if wait > 0, let o = NearOpened(demo: "1", computer: h.id.uuidString, name: h.name, place: .right) {
            DispatchQueue.main.asyncAfter(deadline: .now() + 2) { [weak self] in self?.near.center.pose(opening: o, after: wait) }
        }
    }
    #endif

    /// « Regarder » un ordinateur du compte (droit `view`) : une session
    /// d'invité spectateur, étapes titrées « Regarder {nom} ». Une session à
    /// la fois, comme « Se connecter » (même question en données mobiles).
    func watch(_ id: UUID, mobileDataOK: Bool = false) {
        guard session == nil, consoleSession == nil, let host = store.host(id) else { return }
        if !mobileDataOK, !prefs.allowCellular, onMobileData {
            mobileDataAsk = id
            watchAfterMobileData = id
            return
        }
        selected = id
        let controller = SessionController(watch: host, store: store) { [weak self] _ in
            self?.session = nil
        }
        session = controller
        #if DEBUG && targetEnvironment(simulator)
        if store.demo {
            launched = true
            controller.demoWatch()
            return
        }
        #endif
        controller.start()
    }

    /// Aucun réseau, ou le réseau mobile seul : ce qu'un échec doit dire.
    var offline: Bool { path.currentPath.status == .unsatisfied }
    var cellularOnly: Bool {
        let p = path.currentPath
        return p.status == .satisfied && p.usesInterfaceType(.cellular)
    }

    /// Données mobiles, ou partage de connexion d'un iPhone (Wi-Fi « coûteux »
    /// pour le système) : c'est le forfait qui paie la session. Ethernet et
    /// Wi-Fi ordinaire ne demandent rien.
    private var onMobileData: Bool {
        let p = path.currentPath
        return p.status == .satisfied && (p.usesInterfaceType(.cellular) || p.isExpensive)
    }

    /// KyberNow Share : la session d'un invité (une Station qui a accepté un
    /// code). Une session à la fois : comme « Se connecter », sans ordinateur
    /// ajouté à cet appareil ; rien n'est gardé après le partage.
    func openGuestSession(_ found: ShareFound) {
        // Une session s'est ouverte entre-temps : l'invité repart tout de suite.
        guard session == nil else {
            Share.leave(found)
            return
        }
        let controller = SessionController(guest: found, store: store) { [weak self] _ in
            self?.session = nil
        }
        session = controller
        #if DEBUG && targetEnvironment(simulator)
        if store.demo {
            launched = true
            controller.demoGuest(role: found.role)
            return
        }
        #endif
        controller.start()
    }

    // MARK: - Prêter l'ordinateur (l'ami)

    /// « Emprunter » (« Demander à {hôte} », « Revenir ») : la session
    /// d'emprunt, avec le compte d'ami ; sans mot de passe retenu, il est demandé.
    func borrow(_ computer: BorrowedComputer) {
        guard session == nil, let target = computer.target else { return }
        // Sans empreinte comparée : elle se montre avant le mot de passe.
        guard computer.invite.fingerprint != nil || borrowed.demo, !borrowed.needsPassword.contains(computer.id), let password = borrowed.password(for: computer) else {
            borrowPassword = computer
            return
        }
        selected = computer.id
        openBorrowSession(BorrowSource(target: target, credentials: .account(login: computer.login, password: password),
                                       name: GuestName.proposed, hostHint: computer.hostName, computer: computer.id))
    }

    /// La session d'un ami qui emprunte : elle emprunte d'abord (« Préparation
    /// de l'ordinateur », « En attente de {hôte}… »), puis se connecte. Une
    /// session à la fois, comme « Se connecter ».
    func openBorrowSession(_ source: BorrowSource) {
        guard session == nil else { return }
        let controller = SessionController(borrow: source, store: store) { [weak self] _ in
            self?.session = nil
            // La carte de l'accueil dit de nouveau l'état de l'ordinateur.
            if let id = source.computer, let self, let c = self.borrowed.computer(id) { Task { await self.borrowed.refresh(c) } }
        }
        // « Revenir » : le même emprunt, une fois la session fermée.
        controller.onComeBack = { [weak self] source in
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { self?.openBorrowSession(source) }
        }
        session = controller
        #if DEBUG && targetEnvironment(simulator)
        if store.demo {
            launched = true
            let d = UserDefaults.standard
            controller.demoBorrow(waiting: d.bool(forKey: "demoBorrowWaiting"),
                                  until: d.bool(forKey: "demoBorrowOpen") ? nil : Date().addingTimeInterval(80 * 60))
            return
        }
        #endif
        controller.start()
    }

    /// « Retirer » un ordinateur prêté de cet appareil (après la confirmation de l'accueil).
    func removeBorrowed(_ computer: BorrowedComputer) {
        borrowed.remove(computer)
        if selected == computer.id { selected = store.ordered.first?.id ?? borrowed.computers.first?.id }
    }

    /// kybernow://adresse:port?name=…&fp=… (QR code ou lien d'Admin,
    /// AirDrop, Messages) : l'ajout s'ouvre, pré-rempli. kybernow://join?… :
    /// l'écran « Rejoindre », le code déjà rempli.
    func open(_ url: URL) {
        guard session == nil, let kind = LinkKind.parse(url.absoluteString) else { return }
        guard case let .computer(candidate) = kind else {
            if case let .join(link) = kind { join(link: link) }
            // kybernow://borrow?… : un ami prête son ordinateur ; illisible, on le dit.
            if case let .borrow(invite) = kind { journey.open(invite) }
            if case .badInvite = kind { show(LendText.badInvite) }
            return
        }
        if store.hosts.contains(where: { Fingerprint.same($0.consoleFingerprint, candidate.expected) || ($0.address == candidate.address && $0.consolePort == candidate.port) }) {
            show(String(localized: "\(candidate.name) est déjà dans vos ordinateurs"))
            return
        }
        journey.open(candidate)
    }

    /// Les avis des consoles PlayStation (comme le Mac : `warning`, sans effet ici).
    func show(_ text: String, warning: Bool) { show(text, warning: warning, icon: .ok) }

    func present(_ p: HomePanel) {
        menu = nil
        panel = p
    }

    /// « Réglages de {nom} » d'une console, depuis l'accueil ou la barre de la partie.
    func openSettings(_ c: PlayStationConsole, section: ConsoleSection? = nil) {
        if let section { consoleSection = section }
        settingsPage = .console(c.id)
    }

    /// Une session (ordinateur ou console) est à l'écran.
    var inSession: Bool { session != nil || consoleSession != nil }

    func show(_ text: String, warning: Bool = false, icon: KN.Icon = .ok) {
        toastWarning = warning
        toastIcon = icon
        lastToast = text
        toast = text
        toastCount += 1
        let count = toastCount
        UIAccessibility.post(notification: .announcement, argument: text)
        DispatchQueue.main.asyncAfter(deadline: .now() + (warning ? 8 : 4)) { [weak self] in
            // Un avis plus récent garde sa durée entière.
            if let self, self.toastCount == count { self.toast = nil }
        }
    }
}
