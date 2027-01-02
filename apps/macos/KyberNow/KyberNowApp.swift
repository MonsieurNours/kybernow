// KyberNow Link pour macOS.

import Combine
import Sparkle
import KyberKit
import SwiftUI

enum Route: Equatable {
    case home
    case settings(UUID)
    /// Réglages de l'app.
    case app
    /// Réglages d'une console PlayStation.
    case console(UUID)
}

@MainActor
final class AppModel: ObservableObject {
    /// L'app n'a qu'un modèle : la scène SwiftUI, le délégué de l'app (icône
    /// de la barre des menus, notifications) et les fenêtres le partagent.
    static let shared = AppModel()

    let store: HostStore
    /// Les comptes KyberNow de ce Mac et leurs ordinateurs (Accounts.swift).
    let accounts: AccountStore
    /// Les ordinateurs que des amis prêtent à ce Mac (docs/pret.md), à part des siens.
    let borrowed: BorrowedStore
    /// Les consoles PlayStation associées à ce Mac (PlayStation.swift).
    let playstation: PlayStationStore
    /// Le panneau du test du profil Auto (AutoProfile.swift, AutoTestSheet.swift).
    let autoTest: AutoTestModel
    /// Accueil au premier lancement et incitation au compte KyberNow (Welcome.swift).
    let welcome: WelcomeStore
    /// Les appareils proches : devenir un écran, en ajouter un (Near.swift).
    let near: NearDesk
    @Published var route: Route = .home
    /// Ordinateur mis en avant sur l'accueil (le plus récent par défaut).
    @Published var selectedID: UUID?
    /// Où l'on est, pour savoir si l'on en est parti.
    private var place: String { "\(route) \(homePage) \(selectedID?.uuidString ?? "") \(journey.page.map { "\($0)" } ?? "")" }
    private var openCount: Int { sessions.all.count + playstation.sessions.count }
    private let connectTurn = AskTurn()
    /// Rubrique ouverte dans les réglages d'un ordinateur.
    @Published var section: RgSection = .image
    /// Le réglage à montrer à l'ouverture de la page (recherche ⌘K).
    var settingRow: String?
    /// Rubrique ouverte dans les réglages d'une console.
    @Published var consoleSection: ConsoleSection = .picture
    /// Associer une console, les comptes, envoyer et recevoir (`ConsoleDialogs`).
    lazy var consoles = ConsoleSheets(app: self)
    /// Vitrine : la définition de l'écran des maquettes.
    var demoScreen: String?
    /// Les sessions, une fenêtre chacune (plusieurs ordinateurs à la fois, Sessions.swift).
    let sessions = SessionManager()
    @Published var toast: String?
    /// Le dernier avis : il garde ses mots pendant qu'il se referme.
    private(set) var lastToast = ""
    private(set) var toastIcon = KN.Icon.ok
    /// Ce que montre la fenêtre de l'accueil (HomeView.swift).
    @Published var homePage: HomePage = .home
    /// Jeux et apps des ordinateurs (Titles.swift).
    let titles = TitleStore()
    /// Les réglages qu'un ordinateur n'a pas, lus par sa page : la recherche les tait. Une autre version de sa Station, et c'est oublié.
    var absentSettings: [UUID: (version: String?, rows: Set<String>)] = [:]
    var titleWatch: AnyCancellable?, plannedWatch: AnyCancellable?
    /// Clair, sombre ou comme le système (Réglages de l'app › Général).
    /// Le thème de l'app (Réglages, Apparence). Sombre d'office tant que les
    /// réglages et l'ajout d'un ordinateur n'ont pas leur dessin clair.
    @Published var appearance: KNAppearance = .dark {
        didSet { if appearance != oldValue { defaults.set(appearance.rawValue, forKey: Self.appearanceKey) } }
    }
    private static let appearanceKey = "appearance"
    #if DEBUG
    /// Les listes de la vitrine : leurs comptes n'existent pas.
    var demoLists: [UUID: String] = [:]
    var demoHomeList: String?
    /// Le menu ouvert d'emblée : `account` ou `add`.
    var demoMenu: String?
    /// La session tourne sur cet autre appareil, en direct sur la carte.
    var demoLive: String?
    /// Essai : ce qui ouvrirait une session, ou une partie, est dit ici au lieu de s'ouvrir.
    var trialOpens: ((String) -> Void)?
    /// Vitrine : ce que cherche « Tout voir ».
    var demoSearch = TitleSearch()
    #endif
    /// Ajouter, rejoindre, connecter un compte : dans la fenêtre de l'accueil (Cristal/ParcoursModel.swift).
    let journey = JourneyModel()
    /// Comptes et consoles PlayStation, dans leur feuille en attendant leur dessin.
    @Published var addingConsole = false
    /// « KyberNow Link {v} est prête ».
    @Published var updateReady = false
    /// Ordinateurs annoncés sur le réseau local (Bonjour), montrés sur l'accueil.
    let discovery = Discovery()
    /// Ordinateurs et accès publiés dans iCloud pour l'Apple TV.
    let cloud = CloudPublisher()
    /// « Version {v} disponible » : la vérification de Sparkle, à la demande.
    var checkForUpdates: () -> Void = {}
    /// La fenêtre de l'accueil, disponible aussi pendant les sessions (elles
    /// ont chacune la leur). Fermée, elle n'est que cachée : l'app continue
    /// dans la barre des menus (AppLife.swift).
    weak var homeWindow: NSWindow?
    /// Préférences de l'app (celles de la démonstration à part).
    let defaults: UserDefaults
    /// Le tout premier lancement (Cristal/PremierLancement.swift).
    let firstRun: FirstRun
    /// Les ordinateurs vus sur ce réseau.
    let found = FoundComputers()
    /// Notifications du système (Notifications.swift).
    let notifier = Notifier()
    /// Délégué de la fenêtre de l'accueil (fermer la cache), gardé ici : la fenêtre n'en garde qu'une référence faible.
    let homeDelegate = HomeWindowDelegate()
    /// Lancée à l'ouverture de session : la fenêtre reste cachée au démarrage.
    var startHidden = false
    /// Fin de l'app en attente de la fin des sessions : chaque fin dans le cœur l'appelle.
    var afterSessionEnded: ((SessionController) -> Void)?
    var watchers = Set<AnyCancellable>()

    /// Ordinateurs de démonstration (`-demo YES`, en Debug) : voir `HostStore.loadDemo`.
    static let demo: Bool = {
        #if DEBUG
        UserDefaults.standard.bool(forKey: "demo") || Vitrine.on
        #else
        false
        #endif
    }()

    /// Jamais ouverte sur ce Mac : ni ordinateur, ni console, ni compte, ni Bienvenue déjà vue.
    var neverUsed: Bool { store.hosts.isEmpty && playstation.consoles.isEmpty && borrowed.computers.isEmpty && welcome.neverSeen }

    private init() {
        // Le cœur Rust : son journal dans le journal unifié, la langue de l'app.
        Core.install()
        // La clé de cet appareil (relais privé), avant tout relais ou tunnel.
        #if DEBUG
        if !Vitrine.on { DeviceKey.install() }
        #else
        DeviceKey.install()
        #endif
        store = HostStore(demo: Self.demo)
        defer { journey.app = self }
        accounts = AccountStore(hosts: store)
        borrowed = BorrowedStore(demo: Self.demo)
        playstation = PlayStationStore(demo: Self.demo)
        autoTest = AutoTestModel(store: store)
        defaults = Self.demo ? (UserDefaults(suiteName: AppSpace.demoSuite) ?? .standard) : .standard
        welcome = WelcomeStore(accounts: accounts, defaults: defaults, demo: Self.demo)
        near = NearDesk(store: store, defaults: defaults)
        firstRun = FirstRun(defaults: defaults, demo: Self.demo)
        appearance = defaults.string(forKey: Self.appearanceKey).flatMap(KNAppearance.init(rawValue:)) ?? .dark
        // Les consoles passent hors de chez soi par une Station qui les voit (docs/relais.md).
        playstation.attach(hosts: store)
        playstation.woke = { _ in UISounds.shared.play(.lamp) }
        // Une console réveillée ou jointe de loin n'ouvre sa partie que si l'on est resté là, sans rien ouvrir
        // d'autre. `mayOpen` reste vide : sur Mac, une partie choisie s'ouvre à côté d'une session.
        playstation.staying = { [weak self] in
            let from = self?.place, open = self?.openCount
            return { self?.place == from && self?.openCount == open }
        }
        playstation.forgetPicture = { [store] in store.imagery.forget(.console($0)) }
        // L'écran du test du profil Auto : celui de la fenêtre de l'accueil, comme « Comme cet écran ».
        autoTest.screen = { [weak self] host in
            guard let screen = self?.homeWindow?.screen ?? NSScreen.main ?? NSScreen.screens.first else { return (1920, 1080, 60) }
            return DisplayInfo.mode(for: screen, codec: .hevc, limit4K: host.settings.limit4K)
        }
        // Les sessions (ouvertes, fermées, active) redessinent l'accueil et les menus.
        sessions.objectWillChange.sink { [weak self] _ in self?.objectWillChange.send() }.store(in: &watchers)
        borrowed.objectWillChange.sink { [weak self] _ in self?.objectWillChange.send() }.store(in: &watchers)
        followTitles()
        // Comptes KyberNow : l'accueil suit les comptes (pastilles, « Connexion au
        // compte… ») ; leurs avis, et l'adresse de leurs ordinateurs vus sur ce réseau.
        accounts.objectWillChange.sink { [weak self] _ in self?.objectWillChange.send() }.store(in: &watchers)
        accounts.onNotice = { [weak self] in self?.show($0) }
        welcome.objectWillChange.sink { [weak self] _ in self?.objectWillChange.send() }.store(in: &watchers)
        firstRun.objectWillChange.sink { [weak self] _ in self?.objectWillChange.send() }.store(in: &watchers)
        store.onLendView = { [weak self] id, view in
            guard let self, lending?.id == id else { return }
            lendModel?.heartbeat(view)
        }
        store.onLendBack = { [weak self] id in
            guard let self, sessions.session(for: id) == nil else { return }
            lendBack = id
            // Lu : une minute avec l'app sous les yeux, puis l'accueil ordinaire.
            Task { @MainActor [weak self] in
                var seen = 0
                while seen < 60 { try? await Task.sleep(for: .seconds(1)); if NSApp.isActive { seen += 1 } }
                if self?.lendBack == id { self?.lendBack = nil }
            }
        }
        welcome.onNotice = { [weak self] _ in self?.show(Ecran.link("start.welcomeScreen2.yourBrowserIsOpeningOnce"), icon: .navigateur) }
        discovery.$found
            .receive(on: DispatchQueue.main)
            .sink { [weak self] in self?.accounts.noteNetwork($0) }
            .store(in: &watchers)
        #if DEBUG
        if Self.demo {
            // La vitrine pose ses propres données (Cristal/Vitrine.swift).
            if Vitrine.on { near.demo = true; return }
            // Rien vers iCloud : les ordinateurs de démonstration restent sur ce Mac.
            store.loadDemo()
            applyDemoArguments()
            return
        }
        #endif
        near.attach(self)
        store.didSave = { [cloud] in cloud.publish($0) }
        store.passwordChanged = { [cloud] in cloud.passwordChanged($0) }
        cloud.publish(store.hosts)
        // Les comptes PlayStation et leurs associations, dans les deux sens.
        cloud.attach(playstation: playstation)
    }

    /// Ajouter un ordinateur : la liste, ou tout de suite celui-là.
    func add(link: Candidate? = nil) {
        // Les étapes du tout premier lancement mènent déjà aux ordinateurs.
        if link == nil, firstRun.page != nil { return showWindow() }
        enter()
        if let link { journey.choose(link) } else { journey.add() }
    }

    func addConsole() {
        if firstRun.page != nil { return showWindow() }
        if welcome.showing { welcome.finish() }
        route = .home
        addingConsole = true
    }

    /// « Rejoindre avec un code », avec le lien `kybernow://join?…` s'il y en a un.
    func join(link: ShareJoinLink? = nil) {
        // Comme « Ajouter » : aucune recherche sur le réseau avant la fin du tout premier lancement.
        if link == nil, firstRun.page != nil { return showWindow() }
        enter()
        journey.join(link)
    }

    /// « Connecter un compte », ailleurs que sur l'accueil (réglages, fin de session).
    func signIn(_ relay: String? = nil) {
        enter()
        journey.signIn(relay)
    }

    /// « Utiliser un autre relais », du premier lancement.
    func anotherRelay() {
        enter()
        journey.anotherRelay()
    }

    /// Un parcours commence : l'accueil devant, rien par-dessus (aussi pendant les
    /// sessions). La bienvenue le cacherait : elle est finie.
    private func enter() {
        if welcome.showing { welcome.finish() }
        firstRun.leave()
        route = .home
        homePage = .home
        addingConsole = false
        showWindow()
    }

    /// Réglages d'un ordinateur, à la rubrique ouverte la dernière fois.
    /// `row` : un réglage trouvé par la recherche, montré et éclairé.
    func openSettings(_ host: Host, section: RgSection? = nil, row: String? = nil) {
        self.section = section ?? .image
        settingRow = row
        route = .settings(host.id)
    }

    /// Réglages de l'app (⌘,) : dans la fenêtre de l'accueil.
    func openAppSettings(row: String? = nil) {
        settingRow = row
        route = .app
        showWindow()
    }

    /// Réglages d'une console PlayStation.
    func openSettings(_ console: PlayStationConsole, section: ConsoleSection? = nil) {
        if let section { consoleSection = section }
        route = .console(console.id)
    }

    /// kybernow://adresse:port?name=…&fp=… (QR code ou lien de la console).
    func open(_ url: URL) {
        guard let kind = LinkKind.parse(url.absoluteString) else { return }
        // kybernow://join?… : un partage à rejoindre (le code est déjà dans le lien).
        guard case let .computer(candidate) = kind else {
            if case let .join(link) = kind { join(link: link) }
            // kybernow://borrow?… : un ami prête son ordinateur ; illisible, on le dit.
            if case let .borrow(invite) = kind { openInvite(invite) }
            if case .badInvite = kind {
                showWindow()
                show(LendText.badInvite, warning: true)
            }
            return
        }
        // Fenêtre cachée (l'app vivait dans la barre des menus) : elle revient pour l'ajout.
        showWindow()
        if known(candidate) {
            show(String(localized: "\(candidate.name) est déjà dans vos ordinateurs"))
            return
        }
        enter()
        journey.open(candidate)
    }

    // MARK: Prêter l'ordinateur (l'ami)

    /// Le mot de passe d'un ordinateur prêté, demandé à « Emprunter ».
    @Published var borrowPassword: BorrowedComputer?
    #if DEBUG
    /// Vitrine : le refus écrit dans la fenêtre.
    var demoLendError: String?
    #endif

    // MARK: Prêter l'ordinateur (l'hôte)

    /// « Prêter {ordinateur} », ouvert sur cet ordinateur.
    @Published var lendModel: LendHostModel?
    @Published var lendApps: [LendAllowed.App] = []
    @Published var lending: Host? { didSet { if let h = lending, h.id != oldValue?.id { prepareLend(h) } } }
    /// Repris ou rendu : l'accueil le dit une fois.
    @Published var lendBack: UUID?

    /// « {hôte} vous prête son ordinateur. » : l'ajout, identifiant rempli.
    func openInvite(_ invite: LendInvite) {
        enter()
        journey.open(invite)
    }

    /// Une console à associer depuis la feuille PlayStation : elle se ferme d'abord.
    func pair(fromAddSheet target: PairTarget) {
        addingConsole = false
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { self.playstation.pairing = target }
    }

    /// « Emprunter » (« Demander à {hôte} », « Revenir ») : la session
    /// d'emprunt, avec le compte d'ami ; sans mot de passe retenu, il est demandé.
    func borrow(_ computer: BorrowedComputer, title: GameTitle? = nil) {
        if let session = sessions.all.first(where: { $0.borrowSource?.computer == computer.id }) {
            session.bringToFront()
            return
        }
        guard let target = computer.target else { return }
        // Sans empreinte comparée, la fenêtre s'ouvre : elle la montre avant de demander le mot de passe.
        guard computer.invite.fingerprint != nil || borrowed.demo, let password = borrowed.password(for: computer), !borrowed.needsPassword.contains(computer.id) else {
            borrowPassword = computer
            return
        }
        openBorrowSession(BorrowSource(target: target, credentials: .account(login: computer.login, password: password),
                                       name: GuestName.proposed, hostHint: computer.hostName, computer: computer.id, title: title?.id), title: title)
    }

    /// « Retirer cet ordinateur » : l'ordinateur d'un ami, retiré de cet appareil
    /// après confirmation (« Retirer l'ordinateur de {hôte} de cet appareil ? »).
    func removeBorrowed(_ computer: BorrowedComputer) {
        let alert = NSAlert()
        alert.messageText = LendText.removeQuestion(computer.hostName)
        alert.addButton(withTitle: StationText.removeConfirm)
        alert.addButton(withTitle: StationText.cancel)
        alert.cancelsByDefault()
        guard alert.runModal() == .alertFirstButtonReturn else { return }
        borrowed.remove(computer)
        if selectedID == computer.id { selectedID = nil }
    }

    /// La session d'un ami qui emprunte, dans sa fenêtre comme toute session
    /// (comptée parmi les quatre) : elle emprunte d'abord (« Préparation de
    /// l'ordinateur », « En attente de {hôte}… »), puis se connecte.
    func openBorrowSession(_ source: BorrowSource, title: GameTitle? = nil) {
        #if DEBUG
        if let trialOpens { return trialOpens("emprunt \(source.hostHint)") }
        #endif
        DispatchQueue.main.async { [self] in
            guard !sessions.isFull else { return }
            let first = sessions.isEmpty
            let opening: SessionController.Opening = first ? .first(home: homeWindow) : .next(anchor: sessions.anchorWindow)
            let session = SessionController(borrow: source, store: store, opening: opening) { [weak self] in self?.sessionFinished($0) }
            session.onWindowClosed = { [weak self] in self?.sessionWindowClosed($0) }
            // Son nom : pour dire que l'app choisie ne s'ouvre pas.
            session.wantedTitle = title
            session.onEnded = { [weak self] in
                self?.sessionEnded($0)
                // La carte de l'accueil dit de nouveau l'état de l'ordinateur.
                if let id = source.computer, let c = self?.borrowed.computer(id) { Task { await self?.borrowed.refresh(c) } }
            }
            if !first { Dock.comeForward() }
            #if DEBUG
            if Self.demo, !UserDefaults.standard.bool(forKey: "demoCore") {
                let args = UserDefaults.standard
                session.demoBorrow(waiting: args.bool(forKey: "demoBorrowWaiting"),
                                   until: args.bool(forKey: "demoBorrowOpen") ? nil : Date().addingTimeInterval(80 * 60))
                sessions.add(session)
                sessions.refresh()
                hideHomeForFirstSession(first)
                return
            }
            #endif
            session.start()
            sessions.add(session)
            sessions.refresh()
            hideHomeForFirstSession(first)
        }
    }

    private func known(_ c: Candidate) -> Bool {
        store.hosts.contains { Fingerprint.same($0.consoleFingerprint, c.expected) || ($0.address == c.address && $0.consolePort == c.port) }
    }

    /// « Se connecter » : la session de cet ordinateur dans sa fenêtre. Déjà
    /// en session, sa fenêtre passe devant ; quatre sessions, rien. La première
    /// prend la place de l'accueil (plein écran, ou tous les écrans), les
    /// suivantes s'ouvrent dans une fenêtre par-dessus (« Cet écran »).
    /// `title` : un jeu ou une app de l'accueil, ouvert avec la session.
    func connect(_ host: Host, title: GameTitle? = nil) {
        homePage = .home
        #if DEBUG
        if let trialOpens { return trialOpens("\(host.name)\(title.map { " : \($0.name)" } ?? "")") }
        #endif
        // Le droit « Regarder » seul : « Se connecter » n'est pas proposé, on regarde.
        if store.watchOnly(host) {
            watch(host)
            return
        }
        // Ordinateur du compte : ses réglages synchronisés relus juste avant (1,5 s au plus). Un autre choisi
        // entre-temps : celui-ci ne s'ouvre plus.
        let turn = connectTurn.ask()
        if let accounts = store.accounts, accounts.syncsBeforeSession(host), sessions.session(for: host.id) == nil {
            Task {
                await accounts.beforeSession(host)
                guard connectTurn.current(turn) else { return }
                openSession(store.host(host.id) ?? host, title: title)
            }
            return
        }
        openSession(host, title: title)
    }

    /// « Regarder » un ordinateur du compte (droit `view`) : une session
    /// d'invité spectateur dans sa fenêtre, comptée parmi les quatre, étapes
    /// titrées « Regarder {nom} ». Déjà regardé : sa fenêtre passe devant.
    func watch(_ host: Host) {
        if let existing = sessions.all.first(where: { $0.watchHost?.id == host.id && $0.isLive }) {
            existing.bringToFront()
            return
        }
        guard !sessions.isFull else { return }
        let first = sessions.isEmpty
        let opening: SessionController.Opening = first ? .first(home: homeWindow) : .next(anchor: sessions.anchorWindow)
        let session = SessionController(watch: host, store: store, opening: opening) { [weak self] in self?.sessionFinished($0) }
        session.onWindowClosed = { [weak self] in self?.sessionWindowClosed($0) }
        session.onEnded = { [weak self] in self?.sessionEnded($0) }
        if !first { Dock.comeForward() }
        #if DEBUG
        if Self.demo, !UserDefaults.standard.bool(forKey: "demoCore") {
            session.demoWatch()
            sessions.add(session)
            sessions.refresh()
            hideHomeForFirstSession(first)
            return
        }
        #endif
        session.start()
        sessions.add(session)
        sessions.refresh()
        hideHomeForFirstSession(first)
    }

    func openSession(_ host: Host, title: GameTitle? = nil, demo: String? = nil, passage: NearOpened? = nil) {
        if let existing = sessions.session(for: host.id) {
            existing.bringToFront()
            if let title { existing.open(title) }
            return
        }
        guard !sessions.isFull else { return }
        let first = sessions.isEmpty
        let opening: SessionController.Opening = first ? .first(home: homeWindow) : .next(anchor: sessions.anchorWindow)
        let session = SessionController(host: host, store: store, opening: opening) { [weak self] in self?.sessionFinished($0) }
        session.wantedTitle = title
        session.passage = passage
        session.onWindowClosed = { [weak self] in self?.sessionWindowClosed($0) }
        session.onEnded = { [weak self] in self?.sessionEnded($0) }
        // L'accueil attend derrière, sur « Session terminée » (Cristal/HomePages.swift).
        session.onEnding = { [weak self] s in
            guard let self, self.sessions.all.allSatisfy({ $0 === s }) else { return }
            self.selectedID = host.id
            // Des réglages ouverts dans l'accueil le restent : « Session terminée » attend derrière.
            self.homePage = .ended(SessionEnd(host: host.id, name: s.host.name))
        }
        session.onStopped = { [weak self] host, reason in
            guard case var .ended(end)? = self?.homePage, end.host == host.id else { return }
            end.reason = reason
            self?.homePage = .ended(end)
        }
        // La console confirme la remise en état après la fin de la session.
        session.onReport = { [weak self] host, closing in
            let elide = French.elides(host.name)
            if closing.displayRestored == true, closing.audioRestored == true, closing.error == nil {
                if case var .ended(end)? = self?.homePage, end.host == host.id {
                    end.restored = true
                    self?.homePage = .ended(end)
                } else if self?.store.lends[host.id]?.isLent != true {
                    self?.show(String(localized: "\(host.name) a retrouvé ses écrans et son son"))
                }
            } else if closing.displayRestored == false {
                self?.show(elide
                    ? String(localized: "Les écrans d'\(host.name) ne répondent pas encore : ils reviendront au prochain démarrage de KyberNow Station")
                    : String(localized: "Les écrans de \(host.name) ne répondent pas encore : ils reviendront au prochain démarrage de KyberNow Station"), warning: true)
            } else {
                self?.show(elide
                    ? String(localized: "Le son d'\(host.name) n'est pas encore rétabli : il reviendra au prochain démarrage de KyberNow Station")
                    : String(localized: "Le son de \(host.name) n'est pas encore rétabli : il reviendra au prochain démarrage de KyberNow Station"), warning: true)
            }
        }
        if !first { Dock.comeForward() }
        // Sa fenêtre s'ouvre (l'accueil photographié pour le passage tel qu'il
        // était, avant « Afficher la session »), puis elle rejoint les sessions.
        #if DEBUG
        // Démonstration : la session sans ordinateur derrière, rien sur le réseau
        // (`-demoCore YES` : une vraie session du cœur vers une adresse que rien
        // ne route, pour essayer le registre des sessions).
        if Self.demo, !UserDefaults.standard.bool(forKey: "demoCore") {
            session.demo(demo ?? "session")
            sessions.add(session)
            sessions.refresh()
            hideHomeForFirstSession(first)
            return
        }
        #endif
        // Inscrite au registre des sessions du cœur à son départ : elle devient active.
        session.start()
        sessions.add(session)
        sessions.refresh()
        hideHomeForFirstSession(first)
    }

    /// KyberNow Share : la session d'un invité, dans sa fenêtre comme toute
    /// session (la première prend la place de l'accueil, les suivantes
    /// s'ouvrent par-dessus), comptée parmi les quatre. Aucun ordinateur
    /// n'est ajouté à la liste de cet appareil. La feuille « Rejoindre » se
    /// ferme d'abord : l'accueil est photographié sans elle pour le passage.
    func openGuestSession(_ found: ShareFound) {
        DispatchQueue.main.async { [self] in
            // Quatre ordinateurs au plus, invités compris : une session ouverte
            // entre-temps a pris la dernière place, l'invité repart tout de suite.
            guard !sessions.isFull else {
                Share.leave(found)
                return
            }
            let first = sessions.isEmpty
            let opening: SessionController.Opening = first ? .first(home: homeWindow) : .next(anchor: sessions.anchorWindow)
            let session = SessionController(guest: found, store: store, opening: opening) { [weak self] in self?.sessionFinished($0) }
            session.onWindowClosed = { [weak self] in self?.sessionWindowClosed($0) }
            session.onEnded = { [weak self] in self?.sessionEnded($0) }
            if !first { Dock.comeForward() }
            #if DEBUG
            if Self.demo, !UserDefaults.standard.bool(forKey: "demoCore") {
                session.demoGuest(role: found.role)
                sessions.add(session)
                sessions.refresh()
                hideHomeForFirstSession(first)
                return
            }
            #endif
            session.start()
            sessions.add(session)
            sessions.refresh()
            hideHomeForFirstSession(first)
        }
    }

    /// La première session a pris la place de l'accueil : il se cache
    /// derrière elle, la dernière session le ramènera.
    func hideHomeForFirstSession(_ first: Bool) {
        guard first, let home = homeWindow, home.isVisible, !home.styleMask.contains(.fullScreen) else { return }
        home.orderOut(nil)
        sessions.homeHidden = true
        windowsChanged()
    }

    @Published var toastWarning = false
    private var toastCount = 0

    func show(_ text: String, warning: Bool = false, icon: KN.Icon = .ok) {
        toastIcon = icon
        toastWarning = warning
        lastToast = text
        toast = text
        toastCount += 1
        let count = toastCount
        DispatchQueue.main.asyncAfter(deadline: .now() + (warning ? 8 : 4)) { [weak self] in
            // Un avis plus récent garde sa durée entière.
            if let self, self.toastCount == count { self.toast = nil }
        }
    }

    #if DEBUG
    /// Démonstration : `-hostIndex 0|1|2` (ordinateur choisi, dans l'ordre
    /// de l'accueil), `-screen settings|app|connecting|failed|session`,
    /// `-section picture|sound|controls|network|statistics|station`,
    /// `-demoUpdate 0.5.1` (mise à jour de l'app proposée).
    private static var demoHandoffModel: PSHandoffModel?

    private func demoHandoff(_ what: String) {
        let model = PSHandoffModel()
        Self.demoHandoffModel = model
        Task { @MainActor in
            if what == "receive" {
                model.startReceiving(store: playstation)
                KyberLog.app.notice("Démonstration : code \(model.code ?? "", privacy: .public)")
                var last: String?
                for _ in 0..<600 {
                    try? await Task.sleep(for: .milliseconds(200))
                    if model.received != last, let r = model.received {
                        last = r
                        KyberLog.app.notice("Démonstration : \(r, privacy: .public) Comptes : \(self.playstation.accounts.map { self.playstation.name($0) }.joined(separator: ", "), privacy: .public) ; consoles : \(self.playstation.consoles.map { "\($0.name) [\(self.playstation.pairedAccounts($0).count)]" }.joined(separator: ", "), privacy: .public)")
                    }
                }
                return
            }
            model.startDiscovery()
            for _ in 0..<50 where model.waiting.isEmpty { try? await Task.sleep(for: .milliseconds(200)) }
            guard let w = model.waiting.first else { KyberLog.app.notice("Démonstration : aucun appareil en attente"); return }
            model.choose(w)
            model.send(code: what, store: playstation)
            while model.sending || model.sendResult == nil { try? await Task.sleep(for: .milliseconds(200)) }
            KyberLog.app.notice("Démonstration : \(model.sendResult?.text ?? "", privacy: .public)")
        }
    }

    private func applyDemoArguments() {
        let args = UserDefaults.standard
        let ordered = store.ordered
        let index = args.integer(forKey: "hostIndex")
        if ordered.indices.contains(index) { selectedID = ordered[index].id }
        // Prêter l'ordinateur : `-demoBorrowed free|busy|lent|mine|locked|off|offline|refused|slot|slot-now`
        // (« Ordinateur de Matthieu » sur l'accueil, mis en avant avec `-demoBorrowedSelected YES`) ;
        // `-demoLent YES|notice` : la Tour prêtée à Léa (« Prêté à Léa », « Reprendre l'ordinateur »).
        if let state = args.string(forKey: "demoBorrowed") {
            borrowed.loadDemo(state)
            if args.bool(forKey: "demoBorrowedSelected") { selectedID = borrowed.computers.first?.id }
        }
        if let lent = args.string(forKey: "demoLent"), let tour = ordered.first {
            store.setDemoLend(LendDemo.lentView(notice: lent == "notice"), for: tour.id)
        }
        store.joinTrialStation()
        if let id = store.trialHost { selectedID = id; followTitles() }
        // `-demoTitle <identifiant>` : le choisir à l'accueil de la Station d'essai ; `-demoTitleAsleep YES` : une fois qu'elle ne répond plus.
        if let title = args.string(forKey: "demoTitle"), let id = store.trialHost {
            let asleep = args.bool(forKey: "demoTitleAsleep")
            Task { [weak self] in
                while let self {
                    try? await Task.sleep(for: .seconds(1))
                    guard let host = store.host(id), store.status[id]?.online == !asleep, let t = titles.list(id)?.titles.first(where: { $0.id == title }) else { continue }
                    return open(t, on: host)
                }
            }
        }
        if let raw = args.string(forKey: "section"), let s = RgSection(rawValue: raw) { section = s }
        if args.string(forKey: "screen") == "settings", let id = selectedID ?? ordered.first?.id { route = .settings(id) }
        if let v = args.string(forKey: "demoUpdate") { UpdateChannels.shared.available = v }
        // Consoles PlayStation : `-demoPlayStation YES` (comptes et consoles de démonstration),
        // `-demoAdd playstation|network|address` (la fenêtre d'ajout à cet onglet),
        // `-demoPair <identifiant>` (l'association de cette console : DEMO-LEA, DEMO-SALON).
        if args.bool(forKey: "demoPlayStation") {
            playstation.loadDemo()
            if let console = playstation.consoles.first { selectedID = console.id }
        }
        if let tab = args.string(forKey: "demoAdd") {
DispatchQueue.main.asyncAfter(deadline: .now() + 1) { if tab == "playstation" { self.addConsole() } else { self.add(); if tab == "address" { self.journey.enterAddress() } } }
        }
        // Plusieurs appareils, essai sans l'interface : `-demoHandoff receive`
        // (attente d'un envoi dès le lancement, le code au journal) ou
        // `-demoHandoff <code>` (envoi au premier appareil en attente).
        if let h = args.string(forKey: "demoHandoff") { demoHandoff(h) }
        // Accueil et compte KyberNow : `-demoWelcome 1|2|3`, `-demoAccountCard YES|final`,
        // `-demoPairedHint YES`, `-demoAway YES` (Welcome.swift).
        welcome.applyDemo(selected: store.ordered.first(where: { $0.id == selectedID }) ?? ordered.first)
        if let host = args.string(forKey: "demoPair"), let f = playstation.onNetwork.first(where: { $0.hostID == host }) {
            DispatchQueue.main.asyncAfter(deadline: .now() + 1) {
                self.playstation.pairing = self.playstation.console(hostID: host).map { PairTarget(console: $0, live: f) } ?? PairTarget(found: f)
            }
        }
        // `-demoWake YES` : le réveil de l'ordinateur choisi lancé d'emblée.
        if args.bool(forKey: "demoWake"), let host = store.ordered.first(where: { $0.id == selectedID }) ?? ordered.first {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { [store] in store.wake(host) }
        }
        // `-stationAction restart|update` : l'action lancée d'emblée (confirmation, état en cours).
        if let action = args.string(forKey: "stationAction"), let host = store.ordered.first(where: { $0.id == selectedID }) ?? ordered.first {
            DispatchQueue.main.asyncAfter(deadline: .now() + 1.2) { [store] in
                if action == "update" { store.updateStation(host) } else { store.restartStation(host) }
            }
        }
    }

    /// Démonstration : `-demoWindow 1100x760`, taille du contenu de la fenêtre ;
    /// `-demoSnapshot <fichier.png> -demoDelay 4` : la fenêtre (ou celle des
    /// réglages de l'app, `-screen app`) dessinée dans un PNG, puis l'app se
    /// ferme (vérification des écrans même quand l'écran du Mac est verrouillé).
    func demoWindow() {
        guard Self.demo else { return }
        let args = UserDefaults.standard
        if let size = args.string(forKey: "demoWindow")?.split(separator: "x").compactMap({ Double($0) }), size.count == 2 {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) {
                guard let window = NSApp.windows.first(where: { $0.canBecomeMain }) else { return }
                window.setContentSize(NSSize(width: size[0], height: size[1]))
                window.center()
            }
        }
        if let path = args.string(forKey: "demoSnapshot") {
            let delay = args.double(forKey: "demoDelay") > 0 ? args.double(forKey: "demoDelay") : 4
            DispatchQueue.main.asyncAfter(deadline: .now() + delay) {
                let settings = args.string(forKey: "screen") == "app"
                let windows = NSApp.windows.filter { $0.contentView != nil && $0.frame.width > 300 }
                let window = settings ? windows.last(where: { !$0.canBecomeMain || $0.title != "KyberNow Link" }) ?? windows.last : windows.first(where: { $0.canBecomeMain })
                if let view = window?.contentView?.superview ?? window?.contentView,
                   let rep = view.bitmapImageRepForCachingDisplay(in: view.bounds) {
                    view.cacheDisplay(in: view.bounds, to: rep)
                    try? rep.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: path))
                }
                NSApp.terminate(nil)
            }
        }
    }

    /// Démonstration, une fois l'accueil affiché : la connexion (sans
    /// ordinateur derrière), son échec, la session, les réglages de l'app.
    func demoAppeared() {
        guard Self.demo, sessions.isEmpty else { return }
        let screen = UserDefaults.standard.string(forKey: "screen")
        switch screen {
        case "connecting", "restarting", "failed", "session", "bar", "stats":
            guard let host = store.ordered.first(where: { $0.id == selectedID }) ?? store.ordered.first else { return }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.8) { [weak self] in
                self?.openSession(host, demo: screen)
            }
        case "hdrCalibration":
            // `-screen hdrCalibration -calibrationStep 0…3 [-calibrationScreen n]` : le réglage du HDR à cette étape.
            let args = UserDefaults.standard
            let screens = NSScreen.screens
            let index = args.integer(forKey: "calibrationScreen")
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.8) {
                HDRCalibrationWindow.open(on: screens.indices.contains(index) ? screens[index] : nil, step: args.integer(forKey: "calibrationStep"))
            }
        default: break
        }
    }
    #endif
}

/// Canaux des mises à jour : le flux du site liste toutes les versions, les
/// bêtas marquées `sparkle:channel` beta. Elles ne sont proposées que si
/// « Recevoir les versions bêta » est coché ; une stable plus récente l'est
/// toujours (sans canal, elle est permise à tous).
final class UpdateChannels: NSObject, SPUUpdaterDelegate, ObservableObject {
    static let shared = UpdateChannels()
    /// Réglage de l'app (KyberNow Link › Réglages…), dans `UserDefaults`.
    static let betaKey = "receiveBetaUpdates"
    /// Version trouvée par la dernière vérification (« Version {v} disponible »
    /// en haut de l'accueil), nil si l'app est à jour.
    @Published var available: String?
    /// Ses nouveautés, en quelques lignes. Pas encore données par les versions : la vitrine seule les pose.
    @Published var news: [String] = []

    func allowedChannels(for updater: SPUUpdater) -> Set<String> {
        UserDefaults.standard.bool(forKey: Self.betaKey) ? ["beta"] : []
    }

    func updater(_ updater: SPUUpdater, didFindValidUpdate item: SUAppcastItem) {
        let version = item.displayVersionString
        DispatchQueue.main.async { self.available = version }
    }

    func updaterDidNotFindUpdate(_ updater: SPUUpdater) {
        DispatchQueue.main.async { self.available = nil }
    }
}

/// Les Mac installés avant la 0.4.3 ont l'app sous « KyberNow.app » : Sparkle
/// met à jour le paquet en place, sans le renommer. Au lancement, avant que
/// Sparkle démarre, l'app prend son nom « KyberNow Link.app » et se relance
/// depuis ce chemin. Seulement dans un dossier Applications (pas un build, une
/// image disque ou un dossier translocalisé), si le dossier est modifiable et
/// le nom libre ; en cas d'échec, l'app reprend son nom et continue.
enum BundleRename {
    static let ran: Void = run()

    private static func run() {
        let fm = FileManager.default
        let old = Bundle.main.bundleURL
        let dir = old.deletingLastPathComponent()
        let new = dir.appendingPathComponent("KyberNow Link.app")
        guard old.lastPathComponent == "KyberNow.app", dir.lastPathComponent == "Applications",
              !fm.fileExists(atPath: new.path), fm.isWritableFile(atPath: dir.path) else { return }
        do { try fm.moveItem(at: old, to: new) } catch { return }
        let open = Process()
        open.executableURL = URL(fileURLWithPath: "/usr/bin/open")
        open.arguments = ["-n", new.path]
        if (try? open.run()) != nil {
            open.waitUntilExit()
            if open.terminationStatus == 0 { exit(0) }
        }
        try? fm.moveItem(at: new, to: old)
    }
}

@main
struct KyberNowApp: App {
    /// Avant toute autre propriété (Sparkle compris) : voir `BundleRename`.
    private let renamed: Void = BundleRename.ran

    @ViewBuilder private var route: some View {
        switch app.route {
        case .home: HomeView()
        case let .settings(id): ComputerSettings(hostID: id)
        case .app: AppSettings()
        case let .console(id): ConsoleSettingsView(consoleID: id)
        }
    }

    /// Icône de la barre des menus, Dock, démarrage, fin de l'app (AppLife.swift).
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var delegate
    @StateObject private var app = AppModel.shared
    /// Mises à jour (Sparkle) : vérification quotidienne, et à la demande.
    /// Le délégué est gardé par `UpdateChannels.shared` (Sparkle n'en garde
    /// qu'une référence faible).
    private let updater = SPUStandardUpdaterController(startingUpdater: !AppModel.demo && !AppSpace.isTrial, updaterDelegate: UpdateChannels.shared, userDriverDelegate: nil)

    init() {
        // Arrêtée en pleine session, l'accueil caché : macOS retenait « aucune
        // fenêtre » et l'app se relançait sans rien montrer. La place de la
        // fenêtre est gardée à part.
        UserDefaults.standard.register(defaults: ["ApplePersistenceIgnoreState": true])
        // Le texte tapé dans un champ, aussi fin que le reste : macOS l'épaissit d'office.
        UserDefaults.standard.set(0, forKey: "AppleFontSmoothing")
        Theme.registerFonts()
        AppModel.shared.checkForUpdates = { [updater] in updater.checkForUpdates(nil) }
        // Décodeurs sondés (PyroWave compris : une image de test décodée par le GPU)
        // et pipeline Metal compilé hors du fil principal, avant le premier flux.
        DispatchQueue.global(qos: .userInitiated).async { DecoderCapabilities.prepare() }
        // Câble Ethernet ou non (« Auto » et PyroWave, docs/pyrowave-client-mac.md).
        NetworkLink.start()
    }

    var body: some Scene {
        WindowGroup("KyberNow Link") {
            Group {
                #if DEBUG
                if Vitrine.on {
                    Color.clear
                } else {
                    route
                }
                #else
                route
                #endif
            }
            .animation(.easeInOut(duration: 0.25), value: app.route)
            .environmentObject(app)
            .modifier(AutoTestPresenter(model: app.autoTest))
            .onOpenURL { app.open($0) }
            .onReceive(app.store.objectWillChange) { app.objectWillChange.send() }
            // La fenêtre de l'accueil : fermée, elle se cache (AppLife.swift) ; un
            // lien kybernow:// la reprend au lieu d'en ouvrir une autre.
            .background(WindowReader { app.attach(window: $0) })
            .handlesExternalEvents(preferring: ["*"], allowing: ["*"])
            .onAppear {
                #if DEBUG
                TrialRemote.start(app)
                app.demoWindow()
                #endif
            }
        }
        .windowStyle(.hiddenTitleBar)
        .defaultSize(HomeLayout.reference)
        .commands {
            CommandGroup(after: .appInfo) {
                Button("Rechercher des mises à jour…") { updater.checkForUpdates(nil) }
            }
            // Réglages de l'app (⌘,) ; ceux de connexion vont par ordinateur.
            CommandGroup(replacing: .appSettings) {
                Button(rg("app.titre") + "…") { app.openAppSettings() }.keyboardShortcut(",")
            }
            // Une seule fenêtre d'accueil : « Ouvrir KyberNow Link » (barre des menus) la montre.
            CommandGroup(replacing: .newItem) {}
            // Les commandes vont à la session de la fenêtre clé (même en échec),
            // sinon à la session active du registre ; relue au moment du clic.
            // La fenêtre d'une partie sur console a le clavier : à cette partie
            // (ses raccourcis passent aussi par sa vue, PlayStationInputView).
            CommandMenu("Session") {
                let target = app.sessions.commandTarget
                // Un invité quitte le partage (docs/link-ui.md, « Partage »).
                Button(target?.isWatching == true ? Share.watchWord(.stop) : target?.isGuest == true ? ShareText.leave : String(localized: "Se déconnecter")) {
                    if let ps = app.playstation.keySession { return ps.close() }
                    guard let s = app.sessions.commandTarget else { return }
                    s.askToLeave()
                }
                .keyboardShortcut("d", modifiers: [.control, .option, .command])
                .disabled(target == nil)
                // Plusieurs écrans : pas de « Plein écran » (docs/link-ui.md).
                if target?.canToggleFullScreen ?? true {
                    Button("Plein écran") {
                        if let ps = app.playstation.keySession { return ps.toggleFullScreen() }
                        app.sessions.commandTarget?.toggleFullScreen()
                    }
                        .keyboardShortcut("f", modifiers: [.control, .option, .command])
                        .disabled(target?.isLive != true)
                }
                // La souris seulement avec le clavier et la souris (invité : s'ils lui sont donnés).
                Button("Souris des jeux ou du bureau") {
                    if let ps = app.playstation.keySession { return ps.toggleMouse() }
                    app.sessions.commandTarget?.toggleMouseCapture()
                }
                    .keyboardShortcut("m", modifiers: [.control, .option, .command])
                    .disabled(target?.isLive != true || target?.hasKeyboardAndMouse != true)
                // « Stylet : Pression / Souris » (docs/link-ui.md, « Stylet ») : le
                // choix en cours, textes du cœur ; ⌃⌥⌘P bascule, retenu pour l'ordinateur.
                Button((target?.host.settings.pen ?? .pressure).notice) {
                    if app.playstation.keySession != nil { return }
                    app.sessions.commandTarget?.togglePenMode()
                }
                    .keyboardShortcut("p", modifiers: [.control, .option, .command])
                    .disabled(target?.isLive != true || target?.hasKeyboardAndMouse != true || app.playstation.keySession != nil)
                // Micro (docs/micro.md) : allumé ou coupé, retenu pour l'ordinateur.
                if target?.micShown ?? true {
                    Toggle(MicText.label, isOn: Binding(get: { target?.micOn == true },
                                                        set: { _ in app.sessions.commandTarget?.toggleMicrophone() }))
                    .keyboardShortcut("v", modifiers: [.control, .option, .command])
                    .disabled(target?.isLive != true || target?.mic.reason != nil)
                }
                Button("Statistiques") {
                    if let ps = app.playstation.keySession { return ps.toggleStatsPanel() }
                    app.sessions.commandTarget?.toggleStatsPanel()
                }
                    .keyboardShortcut("s", modifiers: [.control, .option, .command])
                    .disabled(target?.isLive != true)
                // « Raccourcis… » (docs/link-ui.md, « Raccourcis ») : la liste sur l'image ;
                // ⌃⌥⌘/ suit la disposition du clavier dans la vue de session (StreamView).
                Button(Shortcuts.menuTitle) {
                    if let ps = app.playstation.keySession { return ps.toggleShortcuts() }
                    app.sessions.commandTarget?.toggleShortcuts()
                }
                    .keyboardShortcut("/", modifiers: [.control, .option, .command])
                    .disabled(target?.isLive != true && app.playstation.keySession == nil)
                // Enregistrement (docs/link-ui.md) : l'hôte seul, face à une Station qui enregistre.
                // Coupé dans Admin, il reste actif : ⌃⌥⌘R donne la raison en avis.
                if let target, !target.isVisitor, let recording = target.recordingShown {
                    Button(recording.active ? recording.texts.stop : recording.texts.recordMenu) {
                        if app.playstation.keySession != nil { return }
                        app.sessions.commandTarget?.toggleRecording()
                    }
                        .keyboardShortcut("r", modifiers: [.control, .option, .command])
                        .disabled(!target.canToggleRecording || app.playstation.keySession != nil)
                }
                // La caméra de ce Mac vers l'ordinateur (docs/webcam.md) : seulement s'il la propose.
                Button(target?.cameraState == .off || target == nil ? CameraText.turnOn : CameraText.turnOff) {
                    app.sessions.commandTarget?.toggleCamera()
                }
                    .keyboardShortcut("c", modifiers: [.control, .option, .command])
                    .disabled(target?.cameraOffered != true)
                Button(Ecran.session("shortcuts.openOrCloseTheBar")) { app.sessions.commandTarget?.toggleBar() }
                    .keyboardShortcut("b", modifiers: [.control, .option, .command])
                    .disabled(target?.isLive != true || app.playstation.keySession != nil)
                // Un seul ordinateur ouvert ou plusieurs : le panneau dit où aller.
                Button(Ecran.session("shortcuts.displaysAndOtherComputers")) { app.sessions.commandTarget?.toggleComputerPanel() }
                    .keyboardShortcut("o", modifiers: [.control, .option, .command])
                    .disabled(target?.isLive != true || target?.isVisitor == true || app.playstation.keySession != nil)
                // Plusieurs ordinateurs : la fenêtre de l'ordinateur suivant, dans l'ordre d'ouverture.
                Button("Ordinateur suivant") { app.sessions.showNext() }.disabled(app.sessions.count < 2)
            }
        }
    }
}
