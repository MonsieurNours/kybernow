// État de l'app : ordinateurs, consoles PlayStation, découverte sur le
// réseau, iCloud, écran en cours, session. Un seul écran à la fois, comme une
// app de TV : l'accueil, et par-dessus l'ajout, les réglages, les manettes,
// la session ou la partie sur une console.

import Combine
import KyberKit
import Network
import SwiftUI
import TVServices

@MainActor
final class AppModel: ObservableObject {
    enum Screen: Equatable {
        case home
        case settings(UUID)
        case appSettings
        case gamepads
        /// « Réglage du HDR » du téléviseur (docs/hdr.md), depuis les Réglages de l'app ou Réglages › Image.
        case hdrCalibration
        case session(UUID)
        /// Une partie sur une console PlayStation (docs/playstation.md).
        case console(UUID)
        /// « Réglages de {nom} » d'une console.
        case consoleSettings(UUID)
        /// Comptes KyberNow (docs/comptes.md) : les comptes de cette Apple TV
        /// (Réglages de l'app › Comptes).
        case accounts
        /// L'accueil du premier lancement, en trois écrans (Welcome.swift, Cristal/BienvenueTV.swift).
        case welcome
    }

    /// L'app en cours (le magasin des consoles, partagé avec le Mac, ouvre
    /// la partie par la session sans connaître l'interface).
    private(set) static weak var current: AppModel?

    @Published var screen: Screen = .home
    /// Ordinateur mis en avant sur l'accueil.
    @Published var selected: UUID?
    @Published private(set) var session: SessionController? {
        // « Refaire le test » pendant la session : le panneau du test à sa fin.
        didSet {
            if session == nil, let id = oldValue?.host.id { autoTest.sessionEnded(id) }
            store.sessionOpen = session != nil || consoleSession != nil
        }
    }
    /// Le panneau du test du profil Auto (AutoProfile.swift, Cristal/TestAutoTV.swift).
    let autoTest: AutoTestModel
    /// La partie en cours sur une console.
    @Published private(set) var consoleSession: PlayStationSession? {
        // Mise à jour des Stations : ni bandeau ni vérification en session ; l'avis attend la fin.
        didSet {
            store.sessionOpen = session != nil || consoleSession != nil
            // Une partie sur console : rien n'est demandé aux ordinateurs pour leurs titres.
            Titles.pause(consoleSession != nil)
        }
    }
    /// Un avis bref sur l'accueil (« Ce lien d'invitation est illisible. »), effacé après 6 s.
    @Published private(set) var notice: String?
    private(set) var noticeWarning = false
    private(set) var noticeIcon = KN.Icon.ok
    private var noticeCount = 0
    /// Ce que montre l'accueil : lui-même, un mot de passe changé, une Station réinstallée.
    @Published var homePage: HomePage = .home
    /// « L'ordinateur est de nouveau à vous » (Pret.swift) : la télé ne le montre pas encore.
    @Published var lendBack: UUID?
    /// La place de l'ordinateur montré : on y reste s'il disparaît.
    var lastIndex = 0
    /// « Tout voir », ouvert sur cet ordinateur.
    @Published var allTitles: UUID?
    /// L'ordinateur à qui « Ajouter » enverra son code, déjà choisi.
    var adding: Candidate?
    /// Le menu du compte ; « Retirer », « Se déconnecter du compte » : à confirmer.
    @Published var accountMenu = false
    @Published var removing: HomeRemoval?
    @Published var signingOut: KyberAccount?
    /// Le bloc de cristal : né avec l'app, jamais pendant une session (docs/plongee.md).
    let stage = StageDirector()
    let titles = TitleStore()
    /// Le réseau de cette Apple TV : ce qu'un échec doit dire.
    private let path = NWPathMonitor()
    var offline: Bool { path.currentPath.status == .unsatisfied }
    var cellularOnly: Bool { false }
    /// Un titre choisi attend son ordinateur (Cristal/Modele.swift).
    var plannedWatch: AnyCancellable?
    #if DEBUG
    /// Vitrine (Cristal/VitrineTV.swift) : ce que la planche impose.
    var demoLists: [UUID: String] = [:]
    var demoHomeList: String?
    var demoMenu: String?
    @Published var vitrine: VitrinePage?
    @Published var vitrineInstant: Double?
    @Published var vitrineSession: (id: String, scene: TVVitrineSession)?
    @Published var vitrineSettings: (id: String, scene: TVVitrineSettings)?
    @Published var vitrineCover: (id: String, view: AnyView)?
    @Published var vitrineBanner: HomeBanner?
    @Published var vitrineState: String?
    @Published var vitrineFocus: String?
    var vitrineHeader: Set<String> = []
    var vitrineTile: HomeTile?
    var vitrineOthers = 3
    var vitrineWindowFocus: String?
    #endif
    /// Écran où revient le test des manettes (accueil ou réglages de l'app).
    var gamepadsReturn: Screen = .home
    /// Écran où revient « Réglage du HDR » (Réglages de l'app ou d'un ordinateur).
    var calibrationReturn: Screen = .appSettings
    /// Rubrique ouverte à l'arrivée dans les réglages d'un ordinateur.
    var settingsSection: ComputerSection = .picture
    /// La ligne des réglages de l'app d'où une page s'est ouverte : on y revient.
    var appSettingsPlace: (String, String)?

    let store: HostStore
    /// Les comptes KyberNow de cette Apple TV et leurs ordinateurs (Accounts.swift).
    let accounts: AccountStore
    /// Accueil au premier lancement et incitation au compte KyberNow (Welcome.swift).
    let welcome: WelcomeStore
    /// Écran où revient l'écran du code (accueil ou comptes).
    /// Les premiers pas : ajouter, rejoindre, un compte (Cristal/ParcoursTV.swift) ; et l'écran où ils ramènent.
    let journey = JourneyModel()
    /// Les appareils proches : devenir un écran de plus, ou en demander un (EcranEnPlusTV.swift).
    let near: NearDesk
    /// Associer une console, ses comptes, envoyer et recevoir.
    lazy var consoles = ConsoleSheets(app: self)
    /// Le mot de passe d'un ordinateur prêté, demandé à « Emprunter ».
    @Published var borrowPassword: BorrowedComputer?
    var journeyReturn: Screen = .home
    /// Écran où revient « Comptes » (réglages de l'app, ou l'accueil pour
    /// « Gérer le compte » du bouton du compte).
    var accountsReturn: Screen = .appSettings
    /// « Gérer le compte » depuis l'accueil : le QR code de ce compte
    /// (`KyberAccount.key`), ouvert à l'arrivée dans « Comptes ».
    @Published var accountsManaging: String?
    /// Les consoles PlayStation et les comptes PlayStation Network (magasin
    /// commun avec le Mac, apps/macos/KyberNow/PlayStation.swift).
    let playstation: PlayStationStore
    /// Comptes et associations des consoles dans iCloud, dans les deux sens
    /// (sous « Synchroniser avec iCloud », comme les ordinateurs).
    private var playstationCloud: PlayStationCloud?
    /// Les ordinateurs que des amis prêtent à cette Apple TV (docs/pret.md), à part des siens.
    let borrowed: BorrowedStore
    let discovery = Discovery()
    let cloud = CloudSync()
    let prefs = Preferences.shared
    private var bag: Set<AnyCancellable> = []
    /// Le téléviseur accepte le HDR10 (docs/hdr.md) : la puce « HDR » de
    /// l'accueil et l'interrupteur de Réglages › Image n'existent qu'alors.
    /// Suivi quand le téléviseur gagne ou perd le HDR.
    @Published private(set) var screenHDR = HDRDisplay.isHDR()
    private var hdrObservers: [NSObjectProtocol] = []
    /// Démonstration du rendu HDR (`-demoHDR YES`) : la mire PQ en plein écran.
    private(set) var hdrDemo: HDRDemo?

    init() {
        #if DEBUG
        // Ordinateurs de démonstration : `-demo YES` (LinkUI.swift, `loadDemo`).
        let demo = UserDefaults.standard.bool(forKey: "demo") || TVVitrine.on
        #else
        let demo = false
        #endif
        // La clé de cet appareil (relais privé), avant tout relais ou tunnel.
        DeviceKey.install()
        store = HostStore(demo: demo)
        near = NearDesk(store: store, defaults: demo ? UserDefaults(suiteName: "demo.near") ?? .standard : .standard)
        accounts = AccountStore(hosts: store)
        welcome = WelcomeStore(accounts: accounts, demo: demo)
        borrowed = BorrowedStore(demo: demo)
        playstation = PlayStationStore(demo: demo)
        // L'écran du test du profil Auto : le téléviseur (« Comme cet écran »).
        autoTest = AutoTestModel(store: store)
        autoTest.screen = { _ in TVDisplay.native }
        playstation.attach(hosts: store)
        // Une console réveillée ou jointe de loin répond parfois après plus d'une minute : partie
        // ailleurs entre-temps, ou une session à l'écran, la partie ne s'ouvre pas toute seule.
        playstation.staying = { [weak self] in
            let from = self?.place
            return { self?.place == from }
        }
        playstation.mayOpen = { [weak self] in self?.session == nil && self?.consoleSession == nil }
        hdrObservers = HDRDisplay.observe { [weak self] in
            MainActor.assumeIsolated {
                guard let self else { return }
                let hdr = HDRDisplay.isHDR()
                if hdr != self.screenHDR { self.screenHDR = hdr }
            }
        }
        if HDRDemo.requested { hdrDemo = HDRDemo() }
        // Comptes KyberNow : leurs avis (« Connecté à {compte}. », compte
        // déconnecté), et l'adresse de leurs ordinateurs vus sur ce réseau.
        accounts.onNotice = { [weak self] in self?.show(notice: $0) }
        // L'accueil à l'écran : un écran de l'app, comme les autres ; vu, l'accueil revient.
        welcome.objectWillChange.sink { [weak self] _ in self?.objectWillChange.send() }.store(in: &bag)
        // Un parcours se déroule à la place de l'accueil ; fermé, l'écran d'où il venait revient.
        journey.app = self
        journey.objectWillChange.sink { [weak self] _ in self?.objectWillChange.send() }.store(in: &bag)
        consoles.objectWillChange.sink { [weak self] _ in self?.objectWillChange.send() }.store(in: &bag)
        journey.$page.map { $0 == nil }.removeDuplicates().dropFirst().receive(on: DispatchQueue.main).sink { [weak self] gone in
            guard let self, gone, journey.page == nil else { return }
            let back = journeyReturn
            journeyReturn = .home
            // Un ordinateur est là, ou une session commence : la bienvenue a fini son travail.
            if welcome.showing, session != nil || !store.hosts.isEmpty || !borrowed.computers.isEmpty { return welcome.finish() }
            if back != .home, screen == .home, session == nil { screen = back }
        }.store(in: &bag)
        welcome.$showing
            .removeDuplicates()
            .receive(on: DispatchQueue.main)
            .sink { [weak self] showing in
                guard let self else { return }
                if showing { self.screen = .welcome } else if self.screen == .welcome { self.screen = .home }
            }
            .store(in: &bag)
        discovery.$found
            .receive(on: DispatchQueue.main)
            .sink { [weak self] in self?.accounts.noteNetwork($0) }
            .store(in: &bag)
        near.attach(self)
        // Une démonstration et la vitrine n'écoutent ni ne parlent au réseau.
        if !demo {
            discovery.start()
            path.start(queue: DispatchQueue(label: "fr.leslignesclaires.kybernow.path"))
        }
        selected = store.ordered.first?.id ?? playstation.consoles.first?.id
        Self.current = self
        startTitles()
        #if DEBUG
        // La vitrine pose ses propres données (Cristal/VitrineTV.swift).
        if TVVitrine.on {
            DispatchQueue.main.async { TVVitrine.run(self) }
            return
        }
        #endif
        // Consoles : cherchées toutes les 3 s environ à l'accueil et à l'ajout.
        playstation.startSearching { [weak self] in
            guard let self else { return false }
            switch self.screen {
            case .home: return true
            default: return false
            }
        }

        // « Associer », depuis l'accueil commun : l'écran de l'association.
        playstation.$pairing
            .compactMap { $0 }
            .receive(on: DispatchQueue.main)
            .sink { [weak self] target in
                self?.playstation.pairing = nil
                self?.consoles.start(target)
                self?.screen = .home
            }
            .store(in: &bag)

        // Le Top Shelf suit les ordinateurs, leur état et leurs images.
        store.objectWillChange.merge(with: store.imagery.objectWillChange)
            .debounce(for: .seconds(1), scheduler: RunLoop.main)
            .sink { [weak self] in self?.publishTopShelf() }
            .store(in: &bag)
        // iCloud : les ordinateurs du Mac arrivent tout seuls si la synchro est active.
        cloud.$hosts
            .sink { [weak self] list in self?.importCloud(list) }
            .store(in: &bag)
        // Les consoles et leurs comptes : dans les deux sens, sous le même réglage.
        if !demo {
            let ps = PlayStationCloud(store: playstation) { Preferences.shared.icloudSync }
            playstationCloud = ps
            prefs.$icloudSync
                .removeDuplicates()
                .sink { [weak ps] on in
                    // `sink` reçoit la valeur avant qu'elle soit posée : la synchro lit la suivante.
                    DispatchQueue.main.async { if on { ps?.schedule() } else { ps?.forget() } }
                }
                .store(in: &bag)
            // Le Trousseau iCloud arrive parfois après la liste : revu au retour au premier plan.
            NotificationCenter.default.publisher(for: UIApplication.didBecomeActiveNotification)
                .sink { [weak ps] _ in ps?.schedule() }
                .store(in: &bag)
        }
        // Mise à jour des Stations : la version lancée, et l'avis au premier
        // lancement après une mise à jour de l'app (LinkUI.swift).
        store.stationNoticeAtLaunch()
        #if DEBUG
        if demo {
            store.loadDemo()
            // `-demoAccount YES` : un compte connecté, son menu en haut de l'accueil.
            if UserDefaults.standard.bool(forKey: "demoAccount") { accounts.setDemo(name: "Camille", email: "camille@example.org") }
            // `-demoStationNotice YES` : l'avis des Stations à mettre à jour, au premier lancement après une mise à jour de l'app.
            if UserDefaults.standard.bool(forKey: "demoStationNotice") {
                store.stationNotice = StationNotice(lines: store.ordered.prefix(2).map { .init(hostID: $0.id, name: $0.name, version: "0.91") }, app: "0.91")
            }
            // `-demoOpenAfter 6` : le lien du Top Shelf vers un autre ordinateur en ligne, six secondes plus tard.
            let after = UserDefaults.standard.double(forKey: "demoOpenAfter")
            if after > 0 {
                DispatchQueue.main.asyncAfter(deadline: .now() + after) { [weak self] in
                    guard let self, let h = self.store.ordered.dropFirst().first(where: { self.store.status[$0.id]?.online == true }), let url = URL(string: "kybernow-tv://connect/\(h.id.uuidString)") else { return }
                    self.open(url)
                }
            }
            // `-demoLink connect|show|join|borrow -demoLinkAfter 5` : un lien ouvert d'ailleurs ; `-demoLateLoan YES` : la
            // connexion échoue deux secondes plus tard, l'ordinateur est prêté.
            if let kind = UserDefaults.standard.string(forKey: "demoLink"), let h = store.ordered.first {
                let text = ["join": "join?host=192.0.2.9&port=37462&fp=sha256:ab12&code=305718", "borrow": "borrow?host=192.0.2.9&port=37462&fp=sha256:ab12&login=camille"][kind] ?? "\(kind)/\(h.id.uuidString)"
                DispatchQueue.main.asyncAfter(deadline: .now() + max(0.1, UserDefaults.standard.double(forKey: "demoLinkAfter"))) { [weak self] in
                    if let url = URL(string: "kybernow-tv://" + text) { self?.open(url) }
                    guard UserDefaults.standard.bool(forKey: "demoLateLoan") else { return }
                    DispatchQueue.main.asyncAfter(deadline: .now() + 2) { [weak self] in self?.session?.fail(PSText.unreachable) }
                }
            }
            // `-demoNoWake YES` : aucun ordinateur ne sait se réveiller, « Réessayer » à la place de « Réveiller ».
            if UserDefaults.standard.bool(forKey: "demoNoWake") { for var h in store.ordered { h.wake = nil; store.update(h) } }
            // `-demoOne YES` : un seul ordinateur.
            if UserDefaults.standard.bool(forKey: "demoOne") { for h in store.ordered.dropFirst() { store.remove(h) } }
            // `-demoPlayStation YES` : deux comptes, une console associée aux deux, une autre sur le réseau.
            if UserDefaults.standard.bool(forKey: "demoPlayStation") {
                playstation.loadDemo()
            } else {
                // Aucune console laissée par un essai précédent.
                playstation.demoSet(consoles: [], accounts: [], pairings: [:], found: [:], away: nil)
            }
            let ordered = store.ordered
            let i = UserDefaults.standard.integer(forKey: "hostIndex")
            selected = ordered.indices.contains(i) ? ordered[i].id : ordered.first?.id
            // `-demoWatch YES` : l'ordinateur choisi vient d'un compte qui a les deux droits, « Regarder » à côté de
            // « Se connecter » (la rangée la plus longue de l'accueil).
            if UserDefaults.standard.bool(forKey: "demoWatch"), var h = selected.flatMap(store.host) {
                h.account = AccountLink(key: "demo", relay: Relay.defaultServer, station: "demo")
                store.update(h)
            }
            // `-demoConsoleFirst YES` : la console mise en avant.
            if UserDefaults.standard.bool(forKey: "demoConsoleFirst") { selected = playstation.consoles.first?.id }
            // `-demoBorrowed free|busy|lent|locked|off|offline|slot|slot-now|refused` : « Ordinateur de Matthieu »
            // sur l'accueil, mis en avant ; `-demoLent YES` : la Tour est prêtée à Léa (`-demoLentNotice YES` : préavis).
            // Rien ne reste d'une démonstration d'avant.
            borrowed.computers.forEach(borrowed.remove)
            if let state = UserDefaults.standard.string(forKey: "demoBorrowed") {
                borrowed.loadDemo(state)
                selected = borrowed.computers.first?.id
            }
            // `-demoLend code|request` (menu de session) ou `-demoLendInfo on|off` : la Station de la Tour sait prêter
            // (prêt activé, ou coupé dans Admin) ; sans eux, une Station d'avant la 0.9.0 (pas de tuile du prêt).
            let lendInfo = UserDefaults.standard.string(forKey: "demoLendInfo") ?? (UserDefaults.standard.string(forKey: "demoLend") != nil ? "on" : nil)
            if let lendInfo, let first = ordered.first, let i = store.status[first.id]?.info {
                let info = HostInfo(hostname: i.hostname, gpu: i.gpu, av1: i.av1, virtualDisplay: i.virtualDisplay, speakers: i.speakers, os: i.os,
                                    adminVersion: i.adminVersion, station: i.station, wake: i.wake, ownDevice: i.ownDevice, maxScreens: i.maxScreens,
                                    share: i.share, relay: i.relay, lend: LendInfo(available: true, enabled: lendInfo == "on"), hdr: i.hdr)
                store.setDemoStatus(HostStatus(online: true, info: info), for: first.id)
            }
            if UserDefaults.standard.bool(forKey: "demoLent"), let first = ordered.first {
                let notice = UserDefaults.standard.bool(forKey: "demoLentNotice") ? LendNotice(reason: .takenBack, at: Date().addingTimeInterval(102)) : nil
                store.setDemoLend(LendView(state: .lent, borrower: LendBorrower(name: "Léa", until: Date().addingTimeInterval(3 * 3600)), notice: notice), for: first.id)
            }
        }
        // Vérification des écrans sans télécommande :
        // `-screen add|app|gamepads|settings|menu|passage|connecting|restarting`,
        // `-section picture|sound|controls|network|statistics|station`,
        // `-stationAction restart|update`.
        if let section = UserDefaults.standard.string(forKey: "section").flatMap(ComputerSection.init(rawValue:)) {
            settingsSection = section
        }
        // `-demoNearby YES` : les ordinateurs savent recevoir un écran, et deux appareils sont prêts ;
        // `-demoAsked YES` : le premier ordinateur demande celui-ci, quatre secondes plus tard ; `-demoAskedTwice 8` : une
        // autre demande la remplace alors. `-demoPatience 3` : au lieu de 60 s. `-demoAccepted 20 [-demoForget YES]` : des
        // appareils acceptés, d'un ordinateur qui est retiré au bout de trois secondes.
        // `-demoPassage …` : la session passe d'un appareil à l'autre (EcranEnPlusTV.swift).
        near.demo = UserDefaults.standard.bool(forKey: "demoNearby")
        if near.demo, let h = store.ordered.first {
            let devices = [h.id.uuidString: [NearDevice(id: "1", name: "Tablette de la cuisine", kind: "tablet"), NearDevice(id: "2", name: "iPhone de Camille", kind: "phone", busy: true)]]
            near.center.show(devices: devices)
            if let scene = UserDefaults.standard.string(forKey: "demoPassage") { near.plays(scene, on: h, devices: devices, app: self) }
            let args = UserDefaults.standard, patience = args.double(forKey: "demoPatience")
            if patience > 0 { NearCenter.patience = .seconds(patience) }
            near.center.pose(accepted: args.integer(forKey: "demoAccepted"), computer: h.name, fingerprint: h.consoleFingerprint ?? "demo")
            if args.bool(forKey: "demoForget") { DispatchQueue.main.asyncAfter(deadline: .now() + 3) { [weak self] in self?.store.remove(h) } }
            let twice = args.double(forKey: "demoAskedTwice")
            if twice > 0 {
                DispatchQueue.main.asyncAfter(deadline: .now() + twice) { [weak self] in
                    self?.near.center.show(request: NearRequest(id: "2", what: .screen, place: .left, from: NearWho(id: "9", name: "iPad de Léa"), computerID: h.id.uuidString, computer: h.name, until: Date().addingTimeInterval(60)), devices: devices)
                }
            }
            if UserDefaults.standard.bool(forKey: "demoAsked") {
                DispatchQueue.main.asyncAfter(deadline: .now() + 4) { [weak self] in
                    self?.near.center.show(request: NearRequest(id: "1", what: .screen, place: .right, from: nil, computerID: h.id.uuidString, computer: h.name, until: Date().addingTimeInterval(60)), devices: devices)
                }
            }
        }
        // Accueil et compte KyberNow : `-demoWelcome 1|2|3`, `-demoAccountCard YES|final`,
        // `-demoPairedHint YES`, `-demoAway YES` (Welcome.swift).
        welcome.applyDemo(selected: selected.flatMap(store.host) ?? store.ordered.first)
        // `-demoLate 6` : un ordinateur qui se montre après ce délai, pendant qu'on lit la page.
        let late = UserDefaults.standard.double(forKey: "demoLate")
        if late > 0 {
            Task { [weak self] in
                try? await Task.sleep(for: .seconds(late))
                FoundComputers.demo = [.init(id: "192.0.2.40", name: "PC du salon", candidate: Candidate(name: "PC du salon", address: "192.0.2.40", port: 9443, expected: nil), fingerprint: nil)]
                self?.welcome.objectWillChange.send()
            }
        }
        switch UserDefaults.standard.string(forKey: "screen") {
        case "add":
            // `-demoNear YES` : deux ordinateurs vus sur un réseau d'essai, cinq avec `-demoMany YES` ; rien ne leur est demandé.
            if UserDefaults.standard.bool(forKey: "demoNear") {
                FoundComputers.demo = ([("PC du salon", "192.0.2.40"), ("PC du bureau d'à côté", "192.0.2.41")]
                    + (UserDefaults.standard.bool(forKey: "demoMany") ? [("Mac de l'atelier", "192.0.2.42"), ("PC du grenier", "192.0.2.43"), ("PC de la chambre", "192.0.2.44")] : [])).map { .init(id: $0.1, name: $0.0, candidate: Candidate(name: $0.0, address: $0.1, port: 9443, expected: nil), fingerprint: nil) }
            }
            journey.add()
        case "join": journey.join()
        // `-screen display [-demoPlace left] [-demoDisplayThen leaving|lost|touch]` : cette télé, écran de plus du premier ordinateur.
        case "display":
            if let h = store.ordered.first, let o = NearOpened(demo: "1", computer: h.id.uuidString, name: h.name, place: UserDefaults.standard.string(forKey: "demoPlace") == "left" ? .left : .right) { open(o) }
            let then = UserDefaults.standard.string(forKey: "demoDisplayThen")
            DispatchQueue.main.asyncAfter(deadline: .now() + 9) { [weak self] in
                if then == "leaving" { self?.session?.withdraw() } else if then == "lost" { self?.session?.phase = .reconnecting(1) } else if then == "touch" { GamepadBridge.shared.onDisplayPress?() }
            }
        // `-screen journey -demoPage joinWaiting|joinDeclined|joinSilent|connected|askAccess|waitingAccess|accessGranted|accessRefused`.
        case "journey":
            let pages: [JourneyModel.Page] = [.joinWaiting, .joinDeclined, .joinSilent, .connected, .askAccess, .waitingAccess, .accessGranted, .accessRefused]
            journey.join()
            if let p = pages.first(where: { "\($0)" == UserDefaults.standard.string(forKey: "demoPage") }) { journey.pose(p, joinEnds: Date().addingTimeInterval(120)) }
        case "guest", "guest-menu":
            // `-screen guest|guest-menu -demoRole spectator|player|kbm|player_kbm` : la session d'un invité, sans Station.
            let role: ShareRole = switch UserDefaults.standard.string(forKey: "demoRole") { case "player": .player; case "kbm": .kbm; case "player_kbm": .playerKbm; default: .spectator }
            openGuestSession(ShareFound(demoComputer: "PC-DE-MATTHIEU", host: "Matthieu", role: role))
        case "borrow", "borrow-waiting", "borrow-menu":
            // `-screen borrow|borrow-waiting|borrow-menu [-demoBorrowThen notice|taken_back|lost] [-demoBorrowOpen YES]` :
            // la session d'emprunt, sans Station (« En attente de {hôte}… », en image, menu ouvert).
            let target = LendTarget(host: "192.168.1.30", port: 37462, fingerprint: nil)
            openBorrowSession(BorrowSource(target: target, credentials: .code("482915"), name: "Apple TV", hostHint: "Matthieu"))
        case "invite":
            if let invite = Lend.parseInvite("kybernow://borrow?host=192.168.1.30&port=37462&fp=sha256:ab12&login=camille") { journey.open(invite) }
        case "app": screen = .appSettings
        // Consoles (avec `-demoPlayStation YES`) : `-screen consoleSettings|consolePair|consoleAccount|consoleMenu|consoleConnecting|consoleFirstFrames|consoleFailed`.
        case "consoleSettings": if let c = playstation.consoles.first { screen = .consoleSettings(c.id) }
        case "consolePair":
            if let c = playstation.consoles.first { consoles.start(PairTarget(console: c, live: playstation.live(c))) }
            if let a = playstation.accounts.first { consoles.take(a) }
        case "consoleAccount": consoles.start(.newAccount)
        case "consoleConnecting", "consoleFirstFrames", "consoleFailed", "consoleStopped", "consoleUnpaired", "consoleMenu", "consolePlay":
            if let c = playstation.consoles.first {
                let s = PlayStationSession(console: c, address: c.address, registered: "{}", settings: PlayStation.defaultSettings, layout: "{}", fullScreen: true,
                                           onFullScreen: { _ in }) { _, _ in }
                presentConsole(s)
                s.demo(UserDefaults.standard.string(forKey: "screen") ?? "")
            }
        case "hdrCalibration": screen = .hdrCalibration
        case "gamepads": screen = .gamepads
        case "settings": if let id = selected { screen = .settings(id) }
        case "menu", "passage", "connecting", "restarting":
            if let host = selected.flatMap(store.host) {
                let controller = SessionController(host: host, store: store) { [weak self] _ in
                    self?.session = nil
                    self?.screen = .home
                }
                session = controller
                screen = .session(host.id)
                switch UserDefaults.standard.string(forKey: "screen") {
                case "menu": controller.demo(.menu)
                case "connecting": controller.demo(.connecting)
                case "restarting": controller.demo(.restarting)
                default: controller.demo(.passage)
                }
            }
        default: break
        }
        // `-wakeNow YES` : « Réveiller l'ordinateur » choisi, appuyé à l'arrivée.
        if UserDefaults.standard.bool(forKey: "wakeNow"), let host = selected.flatMap(store.host) {
            DispatchQueue.main.asyncAfter(deadline: .now() + 1) { [store] in store.wake(host) }
        }
        // `-stationAction restart|update` : l'action de la rubrique Station, lancée à l'arrivée.
        if let action = UserDefaults.standard.string(forKey: "stationAction"), let host = selected.flatMap(store.host) {
            DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) { [store] in
                if action == "update" { store.updateStation(host) } else { store.restartStation(host) }
            }
        }
        #endif
    }

    /// Un avis bref, en bas de l'écran du moment.
    func show(_ text: String, warning: Bool = false, icon: KN.Icon = .ok) {
        noticeWarning = warning
        noticeIcon = warning ? .info : icon
        notice = text
        noticeCount += 1
        let count = noticeCount
        UIAccessibility.post(notification: .announcement, argument: text)
        DispatchQueue.main.asyncAfter(deadline: .now() + (warning ? 8 : 5)) { [weak self] in
            // Un avis plus récent garde sa durée entière.
            if let self, self.noticeCount == count { self.notice = nil }
        }
    }

    func show(notice text: String) { show(text) }

    #if DEBUG
    func hideNotice() { notice = nil }
    #endif

    /// « Réglage du HDR », seulement sur un téléviseur HDR.
    func showCalibration(from: Screen) {
        guard screenHDR else { return }
        calibrationReturn = from
        screen = .hdrCalibration
    }

    /// « Se connecter à un compte KyberNow » : l'écran du code (relais vide :
    /// share.kybernow.app) ; il revient d'où il a été ouvert.
    func showAccountCode(relay: String = "", from: Screen) {
        leaveFor(from)
        journey.signIn(relay)
    }

    /// Le bouton principal sans compte (accueil, bouton du compte, carte et
    /// bandeau du compte) : le code sur le dernier relais s'il est proposé
    /// (« Se connecter à {relais} », docs/relais-prive-et-sso.md, 5), sinon
    /// sur share.kybernow.app. « Un autre relais… » reste sur l'écran du code.
    func showMainAccountCode(from: Screen) {
        showAccountCode(relay: accounts.signInRelay, from: from)
    }

    /// Réglages de l'app › « Comptes » ; `managing` : le QR code de la page
    /// de ce compte, déjà ouvert (« Gérer le compte » du bouton du compte).
    func showAccounts(from: Screen = .appSettings, managing: String? = nil) {
        accountsReturn = from
        accountsManaging = managing
        screen = .accounts
    }

    func showGamepads(from: Screen) {
        gamepadsReturn = from
        screen = .gamepads
    }

    /// Réglages d'un ordinateur, sur une rubrique.
    func showSettings(_ id: UUID, section: ComputerSection = .picture) {
        settingsSection = section
        screen = .settings(id)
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
        guard prefs.icloudSync, !store.demo else { return }
        // Le même ordinateur, ajouté ici par un code : son empreinte le dit, il n'arrive pas deux fois.
        for c in list where store.host(c.id) == nil && store.same(c.consoleFingerprint) == nil {
            if let password = cloud.password(for: c.id) {
                store.add(cloud.host(c), password: password)
            }
        }
    }

    func addFromCloud(_ c: CloudHost) -> Bool {
        guard store.host(c.id) == nil, store.same(c.consoleFingerprint) == nil, let password = cloud.password(for: c.id) else { return false }
        store.add(cloud.host(c), password: password)
        return true
    }

    // MARK: - Consoles

    /// La partie d'une console à l'écran (`PlayStationSession.open`).
    func presentConsole(_ s: PlayStationSession) {
        guard session == nil else { return }
        selected = s.console.id
        consoleSession = s
        screen = .console(s.console.id)
    }

    /// La partie s'est fermée : retour à l'accueil, sur la console.
    func consoleEnded(_ s: PlayStationSession) {
        guard consoleSession === s else { return }
        consoleSession = nil
        screen = .home
    }

    /// Où en est la personne, le temps d'une réponse (HomeRules.swift).
    private var place: HomePlace<HomePage> { HomePlace(page: homePage, selected: selected, covered: screen != .home || homeCovered) }

    /// Une fenêtre ou une question est ouverte devant l'accueil.
    var homeCovered: Bool {
        journey.page != nil || TVConsolePages.shows(consoles) || friendSheet != nil || allTitles != nil || autoTest.panel != nil || accountMenu || removing != nil || signingOut != nil || welcome.away != nil || store.stationConfirm != nil || store.stationNotice != nil
    }

    /// « Jouer », « Réveiller et jouer », ou « Jouer » hors de chez soi.
    func play(_ c: PlayStationConsole) {
        guard session == nil, consoleSession == nil else { return }
        switch playstation.status(c) {
        case .on: playstation.play(c, app: self)
        case .standby: playstation.wakeAndPlay(c, app: self)
        case .away: playstation.playAway(c, app: self)
        default: break
        }
    }

    // MARK: - Session

    /// `-demoSlowSync YES` : la relecture des réglages prend trois secondes (essai à la télécommande).
    private var slowSync: Bool {
        #if DEBUG
        store.demo && UserDefaults.standard.bool(forKey: "demoSlowSync")
        #else
        false
        #endif
    }

    /// `title` : le jeu ou l'app à ouvrir au début de la session.
    func connect(_ id: UUID, title: GameTitle? = nil) {
        guard session == nil, consoleSession == nil, let host = store.host(id) else { return }
        // Le droit « Regarder » seul : « Se connecter » n'est pas proposé, on regarde.
        if store.watchOnly(host) {
            watch(id)
            return
        }
        selected = id
        closeWindows()
        let controller = SessionController(host: host, store: store) { [weak self] _ in
            self?.session = nil
            self?.screen = .home
        }
        controller.openedTitle = title
        session = controller
        screen = .session(id)
        guard let accounts = store.accounts, accounts.syncsBeforeSession(host) || slowSync else { return controller.start() }
        // Ordinateur du compte : ses réglages synchronisés relus juste avant (1,5 s au plus), la scène déjà posée.
        controller.settle()
        Task {
            await accounts.beforeSession(host)
            if slowSync { try? await Task.sleep(for: .seconds(3)) }
            // Annulée pendant ce temps : rien ne s'ouvre tout seul.
            guard session === controller, controller.phase == .preparing else { return }
            if let fresh = store.host(id) { controller.host = fresh }
            controller.start()
        }
    }

    /// « Regarder » un ordinateur du compte (droit `view`) : une session
    /// d'invité spectateur, étapes titrées « Regarder {nom} ». Une session à
    /// la fois, comme « Se connecter ».
    func watch(_ id: UUID) {
        guard session == nil, consoleSession == nil, let host = store.host(id) else { return }
        selected = id
        let controller = SessionController(watch: host, store: store) { [weak self] _ in
            self?.session = nil
            self?.screen = .home
        }
        session = controller
        screen = .session(controller.host.id)
        #if DEBUG
        if store.demo {
            controller.demoWatch(menu: UserDefaults.standard.string(forKey: "screen") == "watch-menu")
            return
        }
        #endif
        controller.start()
    }

    /// Ce que l'appareil reçoit : un écran de plus, ou la session d'un autre appareil, qui commence par son image
    /// puis est une session ordinaire (docs/envoyer.md).
    func open(_ opened: NearOpened) {
        guard let id = UUID(uuidString: opened.computerID), let host = store.host(id), !inSession || session?.hasLeft == true else { return near.center.end(opened.computerID, opened.id) }
        // « La session continue sur… » se lisait encore ici : elle laisse la place.
        session?.dismissFailure()
        near.offering = false
        autoTest.cancel()
        closeWindows()
        selected = id
        let moves = opened.moves
        let controller = moves ? SessionController(host: host, store: store) { [weak self] _ in
            self?.session = nil
            self?.screen = .home
        } : SessionController(near: opened, host: host, store: store) { [weak self] s in
            self?.session = nil
            self?.screen = .home
            if s.revealedAt != nil { self?.show(Ecran.link("titles.useAsDisplay.fin", ["n": s.host.name]), icon: .ecranplus) }
        }
        if moves { controller.passage = opened }
        session = controller
        screen = .session(id)
        #if DEBUG
        if store.demo { return controller.demo(.passage) }
        #endif
        controller.start()
    }

    /// KyberNow Share : la session d'un invité (une Station qui a accepté un
    /// code). Comme « Se connecter », sans ordinateur ajouté à cet appareil ;
    /// rien n'est gardé après le partage.
    func openGuestSession(_ found: ShareFound) {
        // Une session s'est ouverte entre-temps : l'invité repart tout de suite.
        guard session == nil else {
            Share.leave(found)
            return
        }
        let controller = SessionController(guest: found, store: store) { [weak self] _ in
            self?.session = nil
            self?.screen = .home
        }
        session = controller
        screen = .session(controller.host.id)
        #if DEBUG
        if store.demo {
            controller.demoGuest(role: found.role, menu: UserDefaults.standard.string(forKey: "screen") == "guest-menu")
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
        selected = computer.id
        // Sans empreinte comparée : elle se montre avant le mot de passe.
        guard computer.invite.fingerprint != nil || borrowed.demo, !borrowed.needsPassword.contains(computer.id), let password = borrowed.password(for: computer) else {
            borrowPassword = computer
            return
        }
        openBorrowSession(BorrowSource(target: target, credentials: .account(login: computer.login, password: password),
                                       name: GuestName.proposed, hostHint: computer.hostName, computer: computer.id))
    }

    /// « Retirer » un ordinateur prêté de cette Apple TV.
    func removeBorrowed(_ computer: BorrowedComputer) {
        borrowed.remove(computer)
        if selected == computer.id { selected = store.ordered.first?.id ?? borrowed.computers.first?.id }
    }

    /// La session d'un ami qui emprunte : elle emprunte d'abord
    /// (« Préparation de l'ordinateur », « En attente de {hôte}… »), puis se
    /// connecte ; « Revenir » en ouvre une nouvelle avec la même demande.
    func openBorrowSession(_ source: BorrowSource) {
        guard session == nil else { return }
        let controller = SessionController(borrow: source, store: store) { [weak self] _ in
            self?.session = nil
            self?.screen = .home
            // La carte de l'accueil dit de nouveau l'état de l'ordinateur.
            if let self, let id = source.computer, let c = self.borrowed.computer(id) { Task { await self.borrowed.refresh(c) } }
        }
        controller.onComeBack = { [weak self] source in
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { self?.openBorrowSession(source) }
        }
        session = controller
        screen = .session(controller.host.id)
        #if DEBUG
        if store.demo {
            let args = UserDefaults.standard
            controller.demoBorrow(waiting: args.string(forKey: "screen") == "borrow-waiting", menu: args.string(forKey: "screen") == "borrow-menu",
                                  until: args.bool(forKey: "demoBorrowOpen") ? nil : Date().addingTimeInterval(80 * 60),
                                  then: args.string(forKey: "demoBorrowThen"))
            return
        }
        #endif
        controller.start()
    }

    /// Liens du Top Shelf : `kybernow-tv://connect/<id>` ou `show/<id>` ;
    /// `kybernow-tv://join?host=…&port=…&fp=…&code=…` : un partage à rejoindre
    /// (le lien `kybernow://join` de l'hôte, sous le schéma de l'Apple TV).
    func open(_ url: URL) {
        // Une partie sur une console : un lien ne la touche pas, ni rien dessous.
        guard consoleSession == nil else { return }
        if url.scheme == "kybernow-tv", url.host == "join" {
            let text = url.absoluteString.replacingOccurrences(of: "kybernow-tv://", with: "kybernow://")
            if session == nil, let link = Share.parseLink(text) { join(link: link) }
            return
        }
        // `kybernow-tv://borrow?…` : l'invitation d'un ami qui prête son ordinateur (le lien `kybernow://borrow`).
        if url.scheme == "kybernow-tv", url.host == "borrow" {
            let text = url.absoluteString.replacingOccurrences(of: "kybernow-tv://", with: "kybernow://")
            guard session == nil else { return }
            if let invite = Lend.parseInvite(text) {
                leaveFor(.home)
                journey.open(invite)
            } else {
                // Un lien d'invitation que le cœur ne lit pas : on le dit.
                show(notice: LendText.badInvite)
            }
            return
        }
        guard url.scheme == "kybernow-tv", let id = UUID(uuidString: url.lastPathComponent), store.host(id) != nil else { return }
        // Prêté : l'accueil le dit, avec de quoi le reprendre.
        if url.host == "connect", store.status[id]?.online != false, store.lends[id]?.isLent != true {
            connect(id)
        } else if session == nil {
            closeWindows()
            selected = id
            screen = .home
        }
    }

    private func publishTopShelf() {
        guard !store.demo else { return }
        let entries = store.ordered.map { h in
            TopShelfEntry(id: h.id, name: h.name, online: store.status[h.id]?.online ?? false,
                          reach: store.status[h.id]?.online == true ? "en ligne" : "hors ligne",
                          lastSession: h.lastSession, imageFile: store.imagery.file(h.id), imageDate: store.imagery.date(h.id))
        }
        // Rien de changé (signe de vie du prêt, statut répété) : ni écriture
        // ni rechargement du Top Shelf.
        guard entries != lastTopShelf else { return }
        lastTopShelf = entries
        TopShelfStore.write(entries)
        TVTopShelfContentProvider.topShelfContentDidChange()
    }

    private var lastTopShelf: [TopShelfEntry]?
}
