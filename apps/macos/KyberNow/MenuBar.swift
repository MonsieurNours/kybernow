// L'icône de la barre des menus (docs/link-ui.md, « Icône près de l'horloge ») :
// un clic ouvre le panneau (Cristal/Horloge*.swift), un clic droit ce menu, le
// même contenu à la façon du système. Son dessin dit l'état (`ClockSign`).
//
// `NSStatusItem` et `NSMenu` plutôt que `MenuBarExtra` : le menu est
// reconstruit à chaque ouverture (les ordinateurs sont sondés tout de suite),
// et mis à jour sur place chaque seconde tant qu'il est ouvert (mesures, état
// des ordinateurs), ce que le menu de SwiftUI ne permet pas.

import AppKit
import Combine
import KyberKit
import SwiftUI

/// Ce que fait une ligne du menu (AppModel.perform, AppLife.swift). Les
/// commandes d'une session portent l'identifiant de son ordinateur.
enum MenuAction: Equatable {
    case disconnect(UUID), fullScreen(UUID), statistics(UUID), shortcuts(UUID), recording(UUID), show(UUID), keepSound(UUID)
    case mouse(UUID, MouseChoice), hdr(UUID)
    /// Un jeu ou une app d'un ordinateur.
    case title(UUID, String)
    case connect(UUID), wake(UUID), retry(UUID), profile(UUID, Profile), settings(UUID), admin(UUID), restart(UUID), update(UUID)
    case open, add, join, appSettings, checkForUpdates, quit
    /// « Reprendre » un ordinateur prêté ; une version à voir plus tard ; connecter un compte.
    case takeBack(UUID, now: Bool), later, signIn
    /// Une demande reçue pendant la session : son panneau, sur l'image.
    case request(UUID, borrows: Bool)
    /// Un compte KyberNow (`KyberAccount.key`) : « Changer de compte », « Gérer le compte », « Se déconnecter ».
    case switchAccount(String), manageAccount(String), signOutAccount(String)
}

/// Point d'état devant un ordinateur (couleurs d'état de brand/v2, `kybernow.css`).
enum StatusDot: String, Equatable {
    /// En ligne : `--kn-ok`.
    case ok
    /// Hors ligne : `--kn-bad`.
    case bad
    /// Réveil en cours : `--kn-warn`.
    case warn
    /// Recherche : `--kn-faint`.
    case faint

    /// Version sombre (menu sombre) et claire.
    private var colors: (dark: UInt32, light: UInt32) {
        switch self {
        case .ok: return (0x4CD68A, 0x138A4E)
        case .bad: return (0xFF6B6B, 0xC93A3A)
        case .warn: return (0xF5B841, 0xA86A00)
        case .faint: return (0x65737E, 0x74828D)
        }
    }

    private static func color(_ rgb: UInt32) -> NSColor {
        NSColor(srgbRed: CGFloat(rgb >> 16 & 0xFF) / 255, green: CGFloat(rgb >> 8 & 0xFF) / 255, blue: CGFloat(rgb & 0xFF) / 255, alpha: 1)
    }

    private static var cache: [StatusDot: NSImage] = [:]

    /// La version sombre, pour la barre de session (toujours sombre).
    var darkColor: NSColor { Self.color(colors.dark) }

    /// Point de 8 points, dessiné à chaque affichage selon l'apparence du
    /// menu (pas une image modèle : il garde sa couleur).
    @MainActor
    var image: NSImage {
        if let image = Self.cache[self] { return image }
        let colors = colors
        let image = NSImage(size: NSSize(width: 8, height: 8), flipped: false) { rect in
            let dark = NSAppearance.currentDrawing().bestMatch(from: [.aqua, .darkAqua]) == .darkAqua
            Self.color(dark ? colors.dark : colors.light).setFill()
            NSBezierPath(ovalIn: rect).fill()
            return true
        }
        image.isTemplate = false
        Self.cache[self] = image
        return image
    }
}

/// L'état d'un ordinateur, dit pareil dans le menu de l'icône et dans le
/// menu « Ordinateurs » de la barre de session : « {nom} — En ligne » et son
/// point (ambre pendant le réveil, un redémarrage ou une mise à jour de la
/// Station, comme la rubrique Station).
@MainActor
struct ComputerState {
    let name: String
    let online: Bool?
    /// Joignable seulement par le relais : « Hors de chez vous ».
    let away: Bool
    let waking: Bool
    let restarting: Bool
    let updating: Bool

    init(_ host: Host, store: HostStore) {
        let status = store.status[host.id]
        name = host.name
        online = status?.online
        away = status?.away == true
        waking = store.waking.contains(host.id)
        let station = status?.info?.station
        let task = store.stationTasks[host.id]
        var restarting = station?.restarting == true
        var updating = station?.installing == true
        if case .restarting? = task { restarting = true }
        if case .updating? = task { updating = true }
        self.restarting = restarting
        self.updating = updating
    }

    var title: String { "\(name) — \(LinkText.status(online, away: away))" }

    var dot: StatusDot { waking || restarting || updating ? .warn : online == true ? .ok : online == false ? .bad : .faint }
}

/// Une ligne du menu, tirée de l'état de l'app.
struct MenuEntry: Equatable {
    var title = ""
    var enabled = true
    var checked = false
    var action: MenuAction?
    var children: [MenuEntry]?
    var separator = false
    var key = ""
    /// Point d'état (ordinateurs) ; le texte de l'état reste dans le titre.
    var dot: StatusDot?
    /// Aide au survol (une ligne inactive dit pourquoi).
    var help: String?

    static let line = MenuEntry(separator: true)
}

/// Le contenu du menu, dans l'ordre du contrat.
@MainActor
enum MenuContent {
    static func entries(_ app: AppModel) -> [MenuEntry] {
        let store = app.store
        var out = sessionBlock(app)
        let hosts = store.ordered
        for host in hosts {
            out.append(computer(host, store: store, sessions: app.sessions))
        }
        let recents = ClockDesk.recents(app)
        if !recents.isEmpty { out.append(MenuEntry(title: tray("recentGamesAndApps"), children: recents.map { MenuEntry(title: "\($0.name) — \(app.store.host($0.host)?.name ?? "")", action: .title($0.host, $0.title.id)) })) }
        if !hosts.isEmpty { out.append(.line) }
        // Avec un compte : « Compte : {nom} » et ses trois actions, une ligne par compte.
        for account in app.accounts.accounts {
            out.append(MenuEntry(title: AccountText.menuAccount(account.displayName), children: accountActions(account)))
        }
        out.append(MenuEntry(title: tray("openKybernowLink"), action: .open))
        // L'accueil n'est plus la fenêtre d'une session : l'ajout et les réglages passent par-dessus les sessions.
        out.append(MenuEntry(title: tray("addAComputerOrA") + "…", action: .add))
        // KyberNow Share : l'écran du code et du prénom (une fenêtre : points de suspension).
        out.append(MenuEntry(title: ShareText.join + "…", action: .join))
        out.append(MenuEntry(title: tray("appSettings") + "…", action: .appSettings))
        out.append(MenuEntry(title: UpdateChannels.shared.available.map { tray("kybernowLinkIsReady", ["version": $0]) } ?? tray("checkForUpdates") + "…", action: .checkForUpdates))
        out.append(.line)
        out.append(MenuEntry(title: tray("quitKybernowLink"), action: .quit, key: "q"))
        return out
    }

    private static func tray(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.system("linkMenu." + key, values) }

    /// Les trois actions d'un compte, mêmes dans le menu de l'icône et sous le
    /// bouton du compte de l'accueil (docs/link-ui.md, « Bouton du compte »).
    static func accountActions(_ account: KyberAccount) -> [MenuEntry] {
        // « Gérer » en premier : la première ligne ne déconnecte pas.
        [MenuEntry(title: AccountText.manage, action: .manageAccount(account.key)),
         MenuEntry(title: AccountText.switchAccount, action: .switchAccount(account.key)),
         MenuEntry(title: AccountText.signOut, action: .signOutAccount(account.key))]
    }

    /// Le menu du bouton du compte de l'accueil : les trois actions ; avec
    /// plusieurs comptes, une rubrique par compte (son nom, puis ses actions).
    static func accountMenu(_ accounts: [KyberAccount]) -> [MenuEntry] {
        guard accounts.count > 1 else { return accounts.first.map(accountActions) ?? [] }
        var out: [MenuEntry] = []
        for (i, account) in accounts.enumerated() {
            if i > 0 { out.append(.line) }
            out.append(MenuEntry(title: account.displayName, enabled: false))
            out += accountActions(account)
        }
        return out
    }

    /// En tête du menu, la session active (celle de la fenêtre au premier
    /// plan), puis un trait ; rien sans session en cours.
    #if DEBUG
    /// Vitrine : sans vraie session.
    static var demo: [MenuEntry]?
    #endif
    static func sessionBlock(_ app: AppModel) -> [MenuEntry] {
        #if DEBUG
        if let demo { return demo }
        #endif
        guard let session = app.sessions.active, session.isLive else { return [] }
        let id = session.host.id
        var out: [MenuEntry] = []
        // Un invité : « Invité sur {nom} », la barre réduite (rôle, mesures), « Quitter le partage ».
        if session.isBorrower {
            // Un ami : « Prêté par {hôte} », le temps restant et les mesures.
            out.append(MenuEntry(title: LendText.lentBy(session.lendHost), enabled: false))
            out.append(MenuEntry(title: BorrowClock.label(until: session.loan?.until, notice: session.lendNotice, host: session.lendHost) + " · " + metrics(session), enabled: false))
        } else if session.isGuest {
            out.append(MenuEntry(title: session.title, enabled: false))
            out.append(MenuEntry(title: ShareText.role(session.shareRole) + " · " + metrics(session), enabled: false))
        } else {
            out.append(MenuEntry(title: tray("inSessionOn", ["n": session.host.name]), enabled: false))
            out.append(MenuEntry(title: metrics(session), enabled: false))
        }
        if session.isVisitor { out.append(MenuEntry(title: tray("show"), action: .show(id))) }
        out.append(MenuEntry(title: session.isBorrower ? tray("giveTheComputerBack") : session.isWatching ? Share.watchWord(.stop) : session.isGuest ? tray("leaveTheShare") : tray("disconnect"), action: .disconnect(id)))
        // Le reste, un niveau plus loin.
        let head = out
        out = []
        // Plusieurs écrans : les fenêtres restent en plein écran, pas de « Plein écran ».
        if session.canToggleFullScreen {
            out.append(MenuEntry(title: String(localized: "Plein écran"), checked: session.isFullScreen, action: .fullScreen(id)))
        }
        // Les trois modes, comme le menu Souris de la barre de session ; gardé pour l'ordinateur.
        // Un invité ne les a que si l'hôte lui a donné le clavier et la souris.
        if !session.isGuest || session.shareRole.keyboardAndMouse {
            let mice = MouseChoice.allCases.map { MenuEntry(title: $0.label, checked: $0 == session.host.settings.mouse, action: .mouse(id, $0)) }
            out.append(MenuEntry(title: String(localized: "Souris"), children: mice))
        }
        // « HDR », cochable, comme dans la barre : sur un écran HDR, jamais pour un invité.
        let hdr = session.hdrState
        if hdr.shown {
            out.append(MenuEntry(title: HDRText.label, enabled: hdr.available, checked: hdr.on(session.host.settings.hdr),
                                 action: .hdr(id), help: hdr.reason))
        }
        out.append(MenuEntry(title: String(localized: "Statistiques"), action: .statistics(id)))
        // « Raccourcis… » : la liste, sur l'image de la session (docs/link-ui.md, « Raccourcis »).
        out.append(MenuEntry(title: Shortcuts.menuTitle, checked: session.shortcuts != nil, action: .shortcuts(id)))
        // Enregistrement (hôte, Station qui enregistre) : « Enregistrer la session »,
        // « Arrêter l'enregistrement (02:14) », relu chaque seconde menu ouvert.
        // Coupé dans Admin : inactif, la raison au survol.
        if !session.isVisitor, let recording = session.recordingShown {
            let enabled = recording.allowed || recording.active
            out.append(MenuEntry(title: recording.menuItem(), enabled: enabled, action: .recording(id),
                                 help: enabled ? nil : recording.texts.disabled))
        }
        return head + [MenuEntry(title: tray("sessionControls"), children: out), .line]
    }

    /// « 12,4 ms · 60 i/s · 80 Mbit/s » : la latence de la barre de session,
    /// les images par seconde, le débit ; avant l'image, l'étape de la connexion.
    static func metrics(_ session: SessionController) -> String {
        if let stats = session.stats {
            var parts: [String] = []
            if let ms = stats.latencyMs { parts.append(Moment.ms(ms)) }
            if stats.fps > 0 { parts.append(String(localized: "\(Int(stats.fps.rounded())) i/s")) }
            if stats.mbps > 0 { parts.append("\(Int(stats.mbps.rounded())) Mbit/s") }
            if !parts.isEmpty { return parts.joined(separator: " · ") }
        }
        switch session.phase {
        case .preparing: return String(localized: "Préparation de l'écran")
        case .connecting: return session.stationRestarting ? StationText.restarting : String(localized: "Connexion")
        case .starting: return String(localized: "Premières images")
        case .reconnecting: return String(localized: "Reconnexion à \(session.host.name)…")
        default: return "—"
        }
    }

    /// « {nom} — En ligne » et son sous-menu.
    static func computer(_ host: Host, store: HostStore, sessions: SessionManager) -> MenuEntry {
        let state = ComputerState(host, store: store)
        let online = state.online
        let station = store.stationInfo(host)
        let restarting = state.restarting, updating = state.updating
        let session = sessions.session(for: host.id)
        var items: [MenuEntry] = []
        var title = state.title, dot = state.dot

        if session == nil, let v = store.lends[host.id], v.isLent, let b = v.borrower {
            title = "\(host.name) — " + (b.until.map { tray("lentToUntil", ["personne": b.name, "heure": LinkFormat.clock($0)]) } ?? LendText.lentTo(b.name))
            dot = .warn
            items.append(MenuEntry(title: v.notice?.reason == .takenBack ? lend("takeBackRightNow") : tray("takeBack"), action: .takeBack(host.id, now: v.notice?.reason == .takenBack)))
        } else if let session {
            // En session : sa fenêtre devant, son son gardé (plusieurs sessions), sa fin.
            items.append(MenuEntry(title: String(localized: "Afficher"), action: .show(host.id)))
            // « Garder le son » à partir de deux sessions ouvertes, comme dans la barre.
            if sessions.count >= 2 {
                items.append(MenuEntry(title: String(localized: "Garder le son"), checked: session.keepSound, action: .keepSound(host.id)))
            }
            items.append(MenuEntry(title: String(localized: "Se déconnecter"), action: .disconnect(host.id)))
        } else if online == false, restarting || updating {
            // La Station revient : ni réveil ni nouvel essai, la connexion attend son retour.
            items.append(MenuEntry(title: String(localized: "Se connecter (\(host.settings.profileLabel))"), enabled: false))
        } else if online == false {
            if store.waking.contains(host.id) {
                items.append(MenuEntry(title: LinkText.waking, enabled: false))
            } else if store.canWake(host) {
                items.append(MenuEntry(title: LinkText.wake, action: .wake(host.id)))
            } else {
                items.append(MenuEntry(title: String(localized: "Réessayer"), action: .retry(host.id)))
            }
        } else {
            // Comme le bouton de l'accueil (aussi pendant « Recherche… ») ; quatre ordinateurs au plus.
            items.append(MenuEntry(title: String(localized: "Se connecter (\(host.settings.profileLabel))"), enabled: !sessions.isFull,
                                   action: .connect(host.id), help: sessions.isFull ? LinkText.computersLimit : nil))
        }

        let current = host.settings.profile
        var profiles = Profile.allCases.map { MenuEntry(title: $0.label, checked: $0 == current, action: .profile(host.id, $0)) }
        if current == nil { profiles.append(MenuEntry(title: Profile.label(nil), enabled: false, checked: true)) }
        items.append(.line)
        items.append(MenuEntry(title: String(localized: "Profil"), children: profiles))
        items.append(MenuEntry(title: String(localized: "Réglages…"), action: .settings(host.id)))

        // Admin, redémarrer, mettre à jour.
        var admin: [MenuEntry] = []
        if online == true { admin.append(MenuEntry(title: StationText.openAdmin, action: .admin(host.id))) }
        // Selon ce que la Station permet à cet appareil par ce chemin (docs/droits.md) ;
        // de loin, « Redémarrer la Station » reste, inactif, avec la raison.
        let relayed = store.viaRelay(host)
        if restarting {
            admin.append(MenuEntry(title: StationText.restarting, enabled: false))
        } else if relayed, online == true, !store.mayRestart(host) {
            admin.append(MenuEntry(title: StationText.restart, enabled: false, help: StationText.viaRelay))
        } else if updating || (online == true && station != nil && store.mayRestart(host)) {
            admin.append(MenuEntry(title: StationText.restart, enabled: !updating, action: .restart(host.id)))
        }
        if updating {
            admin.append(MenuEntry(title: StationText.updating, enabled: false))
        } else if online == true, store.mayUpdate(host), let station, station.updateAvailable, station.installable, let v = station.updateVersion {
            admin.append(MenuEntry(title: String(localized: "Mettre à jour la Station (\(v))"), enabled: !restarting, action: .update(host.id)))
        }
        if !admin.isEmpty {
            items.append(.line)
            items += admin
        }
        return MenuEntry(title: title, checked: session != nil, children: items, dot: dot)
    }

    /// Le menu en texte, pour le vérifier (démonstration) : ✓ coché, ▸ sous-menu, [inactif].
    static func text(_ entries: [MenuEntry], depth: Int = 0) -> String {
        entries.map { e -> String in
            let pad = String(repeating: "    ", count: depth)
            if e.separator { return pad + "────────" }
            var line = pad + (e.checked ? "✓ " : "  ") + (e.dot.map { "(\($0.rawValue)) " } ?? "") + e.title
            if e.children != nil { line += "  ▸" }
            if !e.enabled { line += "  [inactif]" }
            if let help = e.help { line += "  (aide : \(help))" }
            if !e.key.isEmpty { line += "  ⌘\(e.key.uppercased())" }
            if let c = e.children { line += "\n" + text(c, depth: depth + 1) }
            return line
        }.joined(separator: "\n")
    }
}

// MARK: - Icône et menu

@MainActor
final class MenuBarController: NSObject, NSMenuDelegate {
    private let app: AppModel
    let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
    let menu = NSMenu()
    /// Mise à jour du menu ouvert, chaque seconde.
    private var timer: Timer?
    private var watchers = Set<AnyCancellable>()
    let panel: ClockWindow
    private var sign: ClockSign?

    final class ActionBox: NSObject {
        let action: MenuAction
        init(_ action: MenuAction) { self.action = action }
    }

    init(app: AppModel) {
        self.app = app
        panel = ClockWindow(app: app)
        super.init()
        menu.delegate = self
        menu.autoenablesItems = false
        item.button?.target = self
        item.button?.action = #selector(clicked)
        item.button?.sendAction(on: [.leftMouseUp, .rightMouseUp])
        panel.onVisible = { [weak self] on in self?.item.button?.highlight(on) }
        item.button?.imagePosition = .imageOnly
        updateIcon()
        // L'icône s'allume pendant une session (le gestionnaire relaie aussi leurs changements d'état).
        app.objectWillChange.receive(on: DispatchQueue.main).throttle(for: .milliseconds(300), scheduler: DispatchQueue.main, latest: true).sink { [weak self] _ in self?.updateIcon() }.store(in: &watchers)
        app.store.objectWillChange.receive(on: DispatchQueue.main).throttle(for: .milliseconds(300), scheduler: DispatchQueue.main, latest: true).sink { [weak self] _ in self?.updateIcon() }.store(in: &watchers)
        UpdateChannels.shared.objectWillChange.receive(on: DispatchQueue.main).sink { [weak self] _ in self?.updateIcon() }.store(in: &watchers)
    }

    /// Un clic : le panneau. Clic droit, ou Ctrl + clic : le menu.
    @objc private func clicked() {
        guard let button = item.button else { return }
        let e = NSApp.currentEvent
        if e?.type == .rightMouseUp || e?.modifierFlags.contains(.control) == true { openMenu() } else { panel.toggle(under: button) }
    }

    func openMenu() {
        panel.close()
        item.menu = menu
        item.button?.performClick(nil)
        // Rendu au clic : le suivant ouvre le panneau.
        item.menu = nil
    }

    private func updateIcon() {
        let live = app.sessions.live, now = ClockSign.of(app)
        if now != sign {
            sign = now
            item.button?.image = now.image
        }
        var tip: String
        switch live.count {
        case 0: tip = "KyberNow Link"
        case 1: tip = live[0].isVisitor ? "KyberNow Link · \(live[0].title)" : String(localized: "KyberNow Link · en session sur \(live[0].host.name)")
        default: tip = String(localized: "KyberNow Link · en session sur \(live.count) ordinateurs")
        }
        if live.isEmpty, now != .idle { tip += " · " + now.name }
        item.button?.toolTip = tip
        item.button?.setAccessibilityLabel(tip)
    }

    // MARK: Menu

    func menuNeedsUpdate(_ menu: NSMenu) {
        render()
    }

    /// À l'ouverture : les ordinateurs sondés tout de suite, puis le menu suivi chaque seconde.
    func menuWillOpen(_ menu: NSMenu) {
        Task { await app.store.refreshAll() }
        timer?.invalidate()
        let timer = Timer(timeInterval: 1, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.render() }
        }
        // Mode commun : le minuteur tourne pendant que le menu est ouvert.
        RunLoop.main.add(timer, forMode: .common)
        self.timer = timer
    }

    func menuDidClose(_ menu: NSMenu) {
        timer?.invalidate()
        timer = nil
    }

    func render() {
        apply(MenuContent.entries(app), to: menu)
    }

    /// Même forme (mêmes lignes, mêmes sous-menus) : mise à jour sur place, le
    /// menu ouvert ne bouge pas ; sinon, reconstruit.
    private func apply(_ entries: [MenuEntry], to menu: NSMenu) {
        guard Self.sameShape(entries, menu.items) else {
            menu.removeAllItems()
            for e in entries { menu.addItem(makeItem(e)) }
            return
        }
        for (e, it) in zip(entries, menu.items) where !e.separator {
            configure(it, e)
            if let children = e.children, let sub = it.submenu { apply(children, to: sub) }
        }
    }

    private static func sameShape(_ entries: [MenuEntry], _ items: [NSMenuItem]) -> Bool {
        guard entries.count == items.count else { return false }
        for (e, it) in zip(entries, items) {
            if e.separator != it.isSeparatorItem || (e.children != nil) != (it.submenu != nil) { return false }
            if let children = e.children, let sub = it.submenu, !sameShape(children, sub.items) { return false }
        }
        return true
    }

    private func makeItem(_ e: MenuEntry) -> NSMenuItem {
        if e.separator { return .separator() }
        let it = NSMenuItem()
        configure(it, e)
        if let children = e.children {
            let sub = NSMenu(title: e.title)
            sub.autoenablesItems = false
            for c in children { sub.addItem(makeItem(c)) }
            it.submenu = sub
        }
        return it
    }

    private func configure(_ it: NSMenuItem, _ e: MenuEntry) {
        if it.title != e.title { it.title = e.title }
        if it.isEnabled != e.enabled { it.isEnabled = e.enabled }
        let state: NSControl.StateValue = e.checked ? .on : .off
        if it.state != state { it.state = state }
        if it.keyEquivalent != e.key { it.keyEquivalent = e.key }
        if it.toolTip != e.help { it.toolTip = e.help }
        let image = e.dot?.image
        if it.image !== image { it.image = image }
        // macOS 27 cache d'ordinaire les images des menus : le point d'état reste visible.
        if #available(macOS 27.0, *) { it.preferredImageVisibility = image == nil ? .automatic : .visible }
        if let action = e.action {
            it.target = self
            it.action = #selector(run(_:))
            if (it.representedObject as? ActionBox)?.action != action { it.representedObject = ActionBox(action) }
        } else {
            it.target = nil
            it.action = nil
            it.representedObject = nil
        }
    }

    @objc private func run(_ sender: NSMenuItem) {
        guard let action = (sender.representedObject as? ActionBox)?.action else { return }
        app.perform(action)
    }
}
