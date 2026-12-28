// Accueil (maquettes « App · Accueil » et « App · Premier contact » ;
// docs/link-ui.md) : l'image de l'ordinateur en plein cadre, son état, son
// nom en grand, un seul geste pour entrer ; en bas, les autres ordinateurs
// (nom et état), ceux trouvés sur le réseau, l'ajout.

import KyberKit
import SwiftUI

struct HomeView: View {
    @EnvironmentObject var app: AppModel
    @ObservedObject var playstation = AppModel.shared.playstation

    private var homeConfirm: StationConfirm? { app.store.stationConfirm.flatMap { $0.home ? $0 : nil } }

    var body: some View {
        HomeContent(imagery: app.store.imagery, discovery: app.discovery)
            .sheet(isPresented: $app.adding) { AddHostSheet(initialLink: app.pendingLink, initialTab: app.addTab) }
            .sheet(isPresented: $app.joining) { JoinSheet(initialLink: app.pendingJoin) }
            // Prêter l'ordinateur : le lien d'invitation d'un ami, le mot de passe d'un ordinateur prêté.
            .sheet(item: $app.inviting) { InviteSheet(invite: $0) }
            .sheet(item: $app.borrowPassword) { BorrowPasswordSheet(computer: $0) }
            // Consoles PlayStation : l'association (compte PSN, puis le code de la console).
            .sheet(item: $playstation.pairing) { PairConsoleSheet(target: $0) }
            // Après une mise à jour de l'app : les Stations à mettre à jour aussi (LinkUI.swift).
            .sheet(isPresented: Binding(get: { app.store.stationNotice != nil && app.route == .home },
                                        set: { if !$0, app.store.stationNotice != nil { app.store.noticeDismiss() } })) {
                StationNoticeSheet(store: app.store)
            }
            // « {appareil} est connecté » après « Mettre à jour » du bandeau : la confirmation des réglages.
            .alert(homeConfirm?.title ?? "", isPresented: Binding(get: { homeConfirm != nil && app.route == .home },
                                                               set: { if !$0, let c = homeConfirm { app.store.stationConfirm = nil; app.store.cancelStationFromBanner(c.hostID) } }),
                   presenting: homeConfirm) { c in
                Button(c.confirmLabel, role: .destructive) {
                    app.store.stationConfirm = nil
                    if let host = app.store.host(c.hostID) { app.store.updateStationFromBanner(host, force: true) }
                }
                Button(StationText.cancel, role: .cancel) {
                    app.store.stationConfirm = nil
                    app.store.cancelStationFromBanner(c.hostID)
                }
            } message: { c in
                Text(c.message)
            }
            // Accueil au premier lancement, « Hors de chez vous ? » (WelcomeViews.swift).
            .modifier(WelcomeLayer(welcome: app.welcome))
            .preferredColorScheme(.dark)
            .frame(minWidth: 1100, minHeight: 760)
    }
}

private struct HomeContent: View {
    @EnvironmentObject var app: AppModel
    @ObservedObject var imagery: HostImagery
    @ObservedObject var discovery: Discovery
    @ObservedObject var updates = UpdateChannels.shared
    @ObservedObject var borrowed = AppModel.shared.borrowed
    @ObservedObject var playstation = AppModel.shared.playstation
    @Environment(\.openSettings) private var openSettings
    /// Arrivée de l'écran : cascade et allumage du symbole, une fois.
    @State private var arrived = false
    @State private var ignite = 0

    private var hosts: [Host] { app.store.ordered }
    /// L'ordinateur d'un ami mis en avant (prêter l'ordinateur).
    private var featuredBorrowed: BorrowedComputer? {
        borrowed.computers.first { $0.id == app.selectedID } ?? (hosts.isEmpty ? borrowed.computers.first : nil)
    }
    /// La console PlayStation mise en avant (choisie, ou seule à montrer).
    private var featuredConsole: PlayStationConsole? {
        guard featuredBorrowed == nil else { return nil }
        return playstation.consoles.first { $0.id == app.selectedID } ?? (hosts.isEmpty ? playstation.consoles.first : nil)
    }
    private var featured: Host? { featuredBorrowed != nil || featuredConsole != nil ? nil : hosts.first { $0.id == app.selectedID } ?? hosts.first }
    private var others: [Host] { hosts.filter { $0.id != featured?.id } }
    private var otherBorrowed: [BorrowedComputer] { borrowed.computers.filter { $0.id != featuredBorrowed?.id } }
    private var otherConsoles: [PlayStationConsole] { playstation.consoles.filter { $0.id != featuredConsole?.id } }
    private var featuredID: UUID? { featuredBorrowed?.id ?? featuredConsole?.id ?? featured?.id }

    var body: some View {
        GeometryReader { geo in
            ZStack(alignment: .topLeading) {
                Theme.background
                backdrop
                legibility
                if let computer = featuredBorrowed {
                    BorrowedHero(computer: computer, arrived: arrived, size: geo.size)
                        .id(computer.id)
                        .transition(.opacity)
                        .padding(.leading, 72)
                        .padding(.top, max(96, geo.size.height * 0.15))
                } else if let console = featuredConsole {
                    ConsoleHero(console: console, store: playstation, arrived: arrived, size: geo.size)
                        .id(console.id)
                        .transition(.opacity)
                        .padding(.leading, 72)
                        .padding(.top, max(96, geo.size.height * 0.15))
                } else if let host = featured {
                    Hero(host: host, arrived: arrived, size: geo.size)
                        .id(host.id)
                        .transition(.opacity)
                        .padding(.leading, 72)
                        .padding(.top, max(96, geo.size.height * 0.15))
                } else {
                    Welcome(arrived: arrived)
                        .padding(.leading, 72)
                        .padding(.top, max(150, geo.size.height * 0.24))
                }
                Shelf(featured: featuredID, others: others, borrowed: otherBorrowed, consoles: otherConsoles, playstation: playstation,
                      discovery: discovery, imagery: imagery, arrived: arrived)
                    .padding(.horizontal, 72)
                    .padding(.bottom, 34)
                    .frame(maxHeight: .infinity, alignment: .bottom)
                header
                if let toast = app.toast {
                    Toast(text: toast, warning: app.toastWarning)
                        .padding(24).padding(.top, 40)
                        .frame(maxWidth: .infinity, alignment: .topTrailing)
                        .transition(.move(edge: .top).combined(with: .opacity))
                }
            }
        }
        .ignoresSafeArea()
        .animation(.easeInOut(duration: 0.45), value: featuredID)
        .onAppear {
            discovery.start()
            // Consoles PlayStation : cherchées tant que l'accueil est à l'écran.
            playstation.startSearching { AppModel.shared.homeWindow?.isVisible ?? true }
            arrived = true
            ignite += 1
            #if DEBUG
            app.demoAppeared()
            if AppModel.demo, UserDefaults.standard.string(forKey: "screen") == "app" {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) { openSettings() }
            }
            #endif
        }
    }

    @ViewBuilder private var backdrop: some View {
        if let computer = featuredBorrowed {
            Signature(seed: computer.title)
                .id(computer.id)
                .transition(.opacity)
        } else if let console = featuredConsole {
            Signature(seed: console.name)
                .id(console.id)
                .transition(.opacity)
        } else if let host = featured {
            HostBackdrop(host: host, picture: imagery.pictures[host.id], online: app.store.status[host.id]?.online)
                .id(host.id)
                .transition(.opacity)
        } else {
            Signature(seed: "KyberNow")
        }
    }

    /// Voiles qui gardent le texte lisible, quel que soit le fond.
    private var legibility: some View {
        ZStack {
            LinearGradient(stops: [.init(color: Theme.background.opacity(0.88), location: 0), .init(color: Theme.background.opacity(0.55), location: 0.38), .init(color: .clear, location: 0.66)], startPoint: .leading, endPoint: .trailing)
            LinearGradient(stops: [.init(color: Theme.background, location: 0), .init(color: Theme.background.opacity(0.82), location: 0.24), .init(color: .clear, location: 0.52)], startPoint: .bottom, endPoint: .top)
            LinearGradient(colors: [Theme.background.opacity(0.55), .clear], startPoint: .top, endPoint: .init(x: 0.5, y: 0.14))
        }
        .allowsHitTesting(false)
    }

    /// Barre de titre transparente : symbole et nom, la mise à jour de l'app
    /// quand il y en a une, les réglages de l'app.
    private var header: some View {
        HStack(spacing: 10) {
            ZStack {
                Mark(size: 18)
                MarkIgnition(size: 18, trigger: ignite, delay: 0.3)
            }
            Wordmark(size: 14)
            Spacer()
            if let version = updates.available {
                Button { app.checkForUpdates() } label: {
                    HStack(spacing: 8) { Icon("arrows-clockwise", size: 15); Text("Version \(version) disponible") }
                }
                .buttonStyle(SignalButton(height: 32))
            }
            // Le bouton du compte : « Connecter un compte », ou le nom du compte et son menu (WelcomeViews.swift).
            AccountHeaderButton(accounts: app.accounts)
            SettingsLink {
                HStack(spacing: 8) { Icon("gear-six", size: 16); Text("Réglages de l'app").lineLimit(1) }
            }
            .fixedSize()
            .buttonStyle(GhostButton(height: 32))
        }
        .padding(.leading, 92)
        .padding(.trailing, 18)
        .frame(height: 56)
    }
}

// MARK: - L'ordinateur affiché

/// Pour l'ordinateur choisi, dans cet ordre et rien d'autre (docs/link-ui.md) :
/// état, nom, système, l'écran que la session demandera, « Se connecter »,
/// le profil et sa phrase, les réglages de l'ordinateur.
private struct Hero: View {
    @EnvironmentObject var app: AppModel
    let host: Host
    let arrived: Bool
    let size: CGSize

    private var width: CGFloat { size.width }
    /// Le nom en très grand, mais jamais au point de pousser le reste sur les autres ordinateurs.
    private var nameSize: CGFloat { min(104, size.width * 0.072, size.height * 0.095) }
    /// Assez de hauteur pour aérer les boutons.
    private var roomy: Bool { size.height > 920 }

    private var status: HostStatus? { app.store.status[host.id] }
    private var online: Bool? { status?.online }

    /// En session, le profil s'applique tout de suite, comme dans la barre.
    private var profile: Binding<Profile?> {
        Binding(get: { host.settings.profile }, set: { p in
            guard let p else { return }
            app.apply(p, to: host)
        })
    }

    private var screenLine: String { HomeScreen.line(for: host, info: status?.info) }
    /// Un bandeau sous les boutons (mise à jour de la Station, ou après un appairage).
    private var hasBanner: Bool {
        app.store.stationBanner(host) != nil || app.welcome.showsPairedBanner(host, stationBanner: false)
    }
    /// Prêté par cet appareil (« Prêté à Léa ») : l'état et « Reprendre l'ordinateur ».
    private var lent: LendView? { LentHome.view(of: host.id, in: app.store) }

    private func rise(_ i: Int) -> some ViewModifier { Rise(arrived: arrived, delay: 0.15 + Double(i) * 0.1) }

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            HStack(spacing: 10) {
                StatusPill(online: online, text: lent.map(LentHome.line) ?? LinkText.status(online, away: status?.away == true))
                // D'où vient l'ordinateur (« Compte », « Appairé »…), quand un compte KyberNow est connecté.
                if let origin = app.accounts.origins[host.id] { OriginBadge(text: origin, size: 13) }
            }
            .modifier(rise(0))
            VStack(alignment: .leading, spacing: 10) {
                Text(host.name)
                    .font(Theme.display(nameSize, .bold))
                    .tracking(-nameSize * 0.045)
                    // Un bandeau sous les boutons : le nom sur une ligne, pour laisser la place à la rangée du bas.
                    .lineLimit(hasBanner ? 1 : 2)
                    .minimumScaleFactor(0.5)
                    .foregroundStyle(Theme.text)
                    .frame(maxWidth: width * 0.56, alignment: .leading)
                if let os = status?.info?.os {
                    Text(verbatim: os).font(Theme.sans(16)).foregroundStyle(Theme.muted).lineLimit(1)
                }
                if let problem = status?.problem {
                    let line = HStack(spacing: 8) {
                        Icon("warning", size: 15, bold: true).foregroundStyle(Theme.warn)
                        Text(LinkText.problem(problem)).font(Theme.sans(14)).foregroundStyle(Theme.warnText)
                    }
                    // Le réglage qui le règle : le mot de passe (Station), l'empreinte (Statistiques).
                    Button { app.openSettings(host, section: problem == .passwordRefused ? .station : .statistics) } label: {
                        line.contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                }
            }
            .modifier(rise(1))
            HStack(spacing: 10) {
                Icon("monitor", size: 18).foregroundStyle(Theme.accent)
                Text(screenLine).font(Theme.sans(15)).foregroundStyle(Theme.text2)
            }
            .modifier(rise(2))
            actions
                .padding(.top, roomy ? 22 : 10)
                .modifier(rise(3))
            Text(app.store.wakeNote(host) ?? Profile.hint(host.settings.profile))
                .font(Theme.sans(13.5))
                .foregroundStyle(Theme.muted)
                .modifier(rise(4))
            // Sous la rangée « Se connecter » et profils, un bandeau au plus : la mise à jour de la Station.
            if let banner = app.store.stationBanner(host) {
                StationBannerView(host: host, banner: banner)
                    .padding(.top, 4)
                    .modifier(rise(5))
                    .transition(.opacity)
            } else if app.welcome.showsPairedBanner(host, stationBanner: false) {
                // Sinon, après un appairage sans compte : connecter un compte (WelcomeViews.swift).
                PairedBanner(welcome: app.welcome)
                    .padding(.top, 4)
                    .transition(.opacity)
            }
        }
        .animation(Theme.easeOut, value: app.store.stationBanner(host))
        .animation(Theme.easeOut, value: app.welcome.pairedBanner)
        // Le bandeau après un appairage, quand la place est libre (Welcome.swift).
        .task(id: "\(app.welcome.pairedPending?.uuidString ?? "")|\(app.store.stationBanner(host) != nil)") {
            app.welcome.revealPaired(host, stationBanner: app.store.stationBanner(host) != nil)
        }
        .frame(maxWidth: 820, alignment: .leading)
    }

    /// « Se connecter » puis les profils, le HDR et les réglages : sur une
    /// ligne quand la place le permet, sinon les profils passent dessous
    /// (avec Auto, la rangée dépasse les 820 points du bloc : les boutons ne
    /// doivent jamais passer sur deux lignes, docs/link-ui.md, Principes).
    private var actions: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 14) {
                primaryAction
                secondaryActions
            }
            VStack(alignment: .leading, spacing: 12) {
                primaryAction
                HStack(spacing: 14) { secondaryActions }
            }
        }
    }

    @ViewBuilder private var primaryAction: some View {
        Group {
            if let lent {
                LentActions(host: host, view: lent)
            } else if let session = app.sessions.session(for: host.id) {
                // Déjà en session (plusieurs ordinateurs) : sa fenêtre passe devant.
                Button { session.bringToFront() } label: {
                    HStack(spacing: 12) {
                        Icon("arrow-elbow-down-left", size: 14, bold: true)
                            .padding(.horizontal, 7).padding(.vertical, 4)
                            .background(Color.black.opacity(0.18), in: RoundedRectangle(cornerRadius: 5))
                        Text(LinkText.showSession).lineLimit(1)
                        Icon("arrow-right", size: 18, bold: true)
                    }
                }
                .buttonStyle(PrimaryButton(height: 56, lit: true))
                .fixedSize()
                .keyboardShortcut(.defaultAction)
            } else if online == false, app.store.waking.contains(host.id) {
                // Réveil en cours : l'ordinateur est sondé toutes les 2 s.
                Button {} label: {
                    HStack(spacing: 10) { ProgressView().controlSize(.small); Text(LinkText.waking).lineLimit(1) }
                }
                .buttonStyle(GhostButton(height: 56))
                .fixedSize()
                .disabled(true)
            } else if online == false, app.store.canWake(host) {
                Button { app.store.wake(host) } label: {
                    HStack(spacing: 10) { Icon("power", size: 18, bold: true); Text(LinkText.wake).lineLimit(1) }
                }
                .buttonStyle(PrimaryButton(height: 56))
                .fixedSize()
                .keyboardShortcut(.defaultAction)
            } else if online == false {
                Button {
                    // Toujours rien sur ce réseau : peut-être « Hors de chez vous ? » (WelcomeViews.swift).
                    Task { await app.retry(host) }
                } label: {
                    HStack(spacing: 10) { Icon("arrows-clockwise", size: 18); Text("Réessayer").lineLimit(1) }
                }
                .buttonStyle(GhostButton(height: 56))
                .fixedSize()
            } else {
                // Le droit « Regarder » seul (compte KyberNow) : « Regarder » à la place de « Se connecter ».
                Button { app.connect(host) } label: {
                    HStack(spacing: 12) {
                        Icon("arrow-elbow-down-left", size: 14, bold: true)
                            .padding(.horizontal, 7).padding(.vertical, 4)
                            .background(Color.black.opacity(0.18), in: RoundedRectangle(cornerRadius: 5))
                        Group {
                            if app.store.watchOnly(host) { Text(verbatim: Share.watchWord(.action)) } else { Text("Se connecter") }
                        }
                        .lineLimit(1)
                        Icon("arrow-right", size: 18, bold: true)
                    }
                }
                .buttonStyle(PrimaryButton(height: 56))
                // Jamais sur deux lignes : avec Auto, le profil prend plus de place
                // et la rangée serrait ce bouton (« Se / connecter »).
                .fixedSize()
                .keyboardShortcut(.defaultAction)
                // Quatre ordinateurs au plus en même temps.
                .disabled(app.sessions.isFull)
                .help(app.sessions.isFull ? LinkText.computersLimit : "")
            }
        }
    }

    @ViewBuilder private var secondaryActions: some View {
            Segmented(options: Profile.allCases.map { ($0, $0.label) }, selection: profile,
                      icons: Dictionary(uniqueKeysWithValues: Profile.allCases.map { ($0, $0.icon) }), height: 40)
                .fixedSize()
            HDRChip(host: host, info: status?.info)
            Button { app.openSettings(host) } label: {
                HStack(spacing: 8) { Icon("gear-six", size: 17); Text("Réglages").lineLimit(1) }
            }
            .fixedSize()
            .buttonStyle(GhostButton(height: 48))
            .help(LinkText.settingsTitle(host.name))
            .accessibilityLabel(LinkText.settingsTitle(host.name))
    }
}

/// La puce « HDR » de l'accueil, à côté du profil (docs/link-ui.md, section
/// HDR) : seulement sur un écran HDR ; allumée ou éteinte (le choix de cet
/// ordinateur, allumé la première fois) ; inactive avec la raison. À part du
/// profil : la changer ne le fait pas passer en « Personnalisé ». En
/// session, elle s'applique tout de suite, comme dans la barre.
struct HDRChip: View {
    @EnvironmentObject var app: AppModel
    @StateObject private var screen = HDRScreenWatch()
    let host: Host
    let info: HostInfo?

    var body: some View {
        let state = host.settings.hdrState(info, screenHDR: screen.hdr)
        if state.shown {
            HDRChipButton(on: state.on(host.settings.hdr), available: state.available, help: HDRText.help(state)) {
                app.setHDR(!host.settings.hdr, for: host)
            }
        }
    }
}

/// L'apparence de la puce « HDR » : ordinateurs et consoles PlayStation.
struct HDRChipButton: View {
    let on: Bool
    let available: Bool
    let help: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 8) {
                Icon("sparkle", size: 16, bold: true)
                Text(verbatim: HDRText.label).lineLimit(1)
            }
            .font(Theme.sans(14, .semibold))
            .foregroundStyle(on ? Theme.accent : Theme.text2)
            .padding(.horizontal, 16)
            .frame(height: 40)
            .background(on ? Theme.accentSoft : Color.white.opacity(0.04), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(on ? Theme.accentLine : Theme.line2))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        // Jamais « HD / R » sur deux lignes.
        .fixedSize()
        .disabled(!available)
        .opacity(available ? 1 : 0.45)
        .help(help)
        .accessibilityLabel(HDRText.accessibility(on))
        .accessibilityHint(help)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// L'écran de la fenêtre de l'accueil est-il HDR ? Suivi quand la fenêtre
/// change d'écran ou que les écrans changent.
@MainActor
final class HDRScreenWatch: ObservableObject {
    @Published private(set) var hdr = HomeScreen.screenHDR
    private var observers: [NSObjectProtocol] = []

    init() {
        let update: () -> Void = { [weak self] in
            MainActor.assumeIsolated {
                guard let self else { return }
                let now = HomeScreen.screenHDR
                if now != self.hdr { self.hdr = now }
            }
        }
        observers = HDRDisplay.observe(update)
        observers.append(NotificationCenter.default.addObserver(forName: NSWindow.didChangeScreenNotification, object: nil, queue: .main) { _ in update() })
        observers.append(NotificationCenter.default.addObserver(forName: NSWindow.didBecomeKeyNotification, object: nil, queue: .main) { _ in update() })
    }

    deinit { observers.forEach(NotificationCenter.default.removeObserver) }
}

extension AppModel {
    /// La puce « HDR » de l'accueil ou l'interrupteur des réglages : gardé
    /// pour l'ordinateur ; en session, appliqué tout de suite (comme le profil).
    func setHDR(_ on: Bool, for host: Host) {
        if let session = sessions.session(for: host.id), session.isLive {
            session.setHDR(on)
            return
        }
        guard var h = store.host(host.id) else { return }
        h.settings.hdr = on
        store.update(h)
    }
}

/// L'écran que la session demandera, dit comme sur toutes les apps : même
/// calcul que la session (`SessionController.start`).
enum HomeScreen {
    /// L'écran de la fenêtre de l'accueil (ou l'écran principal) est HDR.
    static var screenHDR: Bool {
        HDRDisplay.isHDR((NSApp.keyWindow ?? NSApp.mainWindow)?.screen ?? NSScreen.main)
    }

    static func line(for host: Host, info: HostInfo?) -> String {
        let s = host.settings
        let screen = NSScreen.main ?? NSScreen.screens[0]
        let virtual = s.display != .physical && (info?.virtualDisplay ?? true)
        // HDR allumé et possible : « …, en HDR » (plusieurs écrans : dès qu'un écran de ce Mac l'est).
        let hdrScreen = NSScreen.screens.contains { HDRDisplay.isHDR($0) }
        // Plusieurs écrans : le nombre que prendra la session, calculé par le cœur.
        if let count = HomeScreen.screenCount(for: host, info: info) {
            return LinkText.screens(count, hdr: s.hdrOn(info, screenHDR: hdrScreen))
        }
        let hdr = s.hdrOn(info, screenHDR: screenHDR)
        switch s.display {
        case .custom:
            return LinkText.screen(width: s.customWidth, height: s.customHeight, refresh: s.customRefresh, virtual: virtual, sizedForThisScreen: false, hdr: hdr)
        case .window:
            // Session fenêtrée : l'écran prendra la taille de la fenêtre, en pixels.
            let window = NSApp.keyWindow ?? NSApp.mainWindow
            let content = window?.contentLayoutRect.size ?? screen.frame.size
            let scale = CGFloat(DisplayInfo.nativePixels(screen).width) / screen.frame.width
            let w = Int(content.width * scale) / 2 * 2, h = Int(content.height * scale) / 2 * 2
            guard virtual else { return LinkText.screen(width: w, height: h, refresh: 0, virtual: false, sizedForThisScreen: false) }
            return hdr ? String(localized: "Écran de \(LinkFormat.dims(w, h)) à \(max(30, screen.maximumFramesPerSecond)) Hz, à la taille de cette fenêtre, en HDR")
                : String(localized: "Écran de \(LinkFormat.dims(w, h)) à \(max(30, screen.maximumFramesPerSecond)) Hz, à la taille de cette fenêtre")
        case .match, .physical:
            let m = DisplayInfo.mode(for: screen, codec: s.codec, limit4K: s.limit4K)
            return LinkText.screen(width: m.width, height: m.height, refresh: m.refresh, virtual: virtual, sizedForThisScreen: !s.limit4K || m.width == DisplayInfo.mode(for: screen, codec: s.codec).width, hdr: hdr)
        }
    }
}

extension HomeScreen {
    /// Écrans que prendra la session (au moins deux), nil pour un : le plan
    /// du cœur, le même que celui de la session (docs/multi-ecrans.md).
    static func screenCount(for host: Host, info: HostInfo?) -> Int? {
        let s = host.settings
        let current = (NSApp.keyWindow ?? NSApp.mainWindow)?.screen ?? NSScreen.main
        // L'écran virtuel utilisable sur la Station est dans `request` : le cœur décide.
        let request = DisplayInfo.deviceScreens(current: current, settings: s, info: info).request
        return SessionEngine.sessionPlan(request, profile: s.profile?.rawValue, virtualDisplay: s.display != .physical, codec: s.codec)?.count
    }
}

/// Aucun ordinateur pour l'instant.
private struct Welcome: View {
    @EnvironmentObject var app: AppModel
    let arrived: Bool

    /// Sans aucun ordinateur (ni appairé ni d'un compte) : « Retrouvez vos
    /// ordinateurs » (docs/link-ui.md, « Comptes KyberNow »), la connexion à un
    /// compte d'abord, puis « ou sans compte » et les boutons de toujours.
    var body: some View {
        let signingIn = app.accounts.signingIn
        VStack(alignment: .leading, spacing: 18) {
            Text(AccountText.findTitle)
                .font(Theme.display(64, .bold)).tracking(-64 * 0.045)
                .foregroundStyle(Theme.text)
                .frame(maxWidth: 900, alignment: .leading)
                .fixedSize(horizontal: false, vertical: true)
                .modifier(Rise(arrived: arrived, delay: 0.25))
            Text(AccountText.findText)
                .font(Theme.sans(16)).foregroundStyle(Theme.text2)
                .frame(maxWidth: 560, alignment: .leading)
                .fixedSize(horizontal: false, vertical: true)
                .modifier(Rise(arrived: arrived, delay: 0.35))
            VStack(alignment: .leading, spacing: 10) {
                // Sans compte, sur le dernier relais : « Se connecter à {relais} », directement (relais-prive-et-sso.md, 5).
                Button { app.accounts.signInMain() } label: {
                    HStack(spacing: 12) {
                        if signingIn { ProgressView().controlSize(.small) } else { Icon("user", size: 18, bold: true) }
                        Text(signingIn ? AccountText.signingIn : app.accounts.signInTitle).lineLimit(1).minimumScaleFactor(0.7)
                    }
                }
                .buttonStyle(PrimaryButton(height: 56))
                .disabled(signingIn)
                Text(AccountText.signInHelpWindow)
                    .font(Theme.sans(13)).foregroundStyle(Theme.muted)
                    .frame(maxWidth: 560, alignment: .leading)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .padding(.top, 18)
            .modifier(Rise(arrived: arrived, delay: 0.45))
            HStack(spacing: 12) {
                Rectangle().fill(Theme.line2).frame(width: 48, height: 1)
                Text(AccountText.withoutAccount).font(Theme.sans(13)).foregroundStyle(Theme.muted)
                Rectangle().fill(Theme.line2).frame(width: 48, height: 1)
            }
            .modifier(Rise(arrived: arrived, delay: 0.5))
            HStack(spacing: 14) {
                Button { app.add() } label: {
                    HStack(spacing: 12) { Icon("plus", size: 18, bold: true); Text(LinkText.addTitle) }
                }
                .buttonStyle(GhostButton(height: 48))
                // KyberNow Share : rejoindre le partage de quelqu'un, sans ordinateur à soi.
                Button { app.join() } label: {
                    HStack(spacing: 12) { Icon("share-network", size: 18, bold: true); Text(ShareText.join) }
                }
                .buttonStyle(GhostButton(height: 48))
            }
            .modifier(Rise(arrived: arrived, delay: 0.55))
        }
    }
}

// MARK: - Les autres ordinateurs

private struct Shelf: View {
    @EnvironmentObject var app: AppModel
    let featured: UUID?
    let others: [Host]
    /// Les ordinateurs que des amis prêtent à ce Mac, à part des siens.
    let borrowed: [BorrowedComputer]
    /// Consoles PlayStation associées, dans la même rangée.
    let consoles: [PlayStationConsole]
    @ObservedObject var playstation: PlayStationStore
    @ObservedObject var discovery: Discovery
    @ObservedObject var imagery: HostImagery
    let arrived: Bool
    /// Annonces dont l'adresse a été obtenue : une console répond vraiment
    /// derrière. Une annonce périmée (console arrêtée sans retirer son
    /// annonce, gardée en cache jusqu'à 75 min) ne se résout pas : on la tait.
    @State private var resolved: [String: Candidate] = [:]

    /// Annoncés sur le réseau, joignables, pas encore ajoutés.
    private var newcomers: [(found: Discovery.Found, candidate: Candidate)] {
        discovery.found.compactMap { f in
            guard let c = resolved[f.id] else { return nil }
            let known = app.store.hosts.contains { h in
                Fingerprint.same(h.consoleFingerprint, f.fingerprint) || (h.address == c.address && h.consolePort == c.port)
            }
            return known ? nil : (f, c)
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Theme.eyebrow(featured == nil ? String(localized: "Sur ce réseau") : String(localized: "Vos autres ordinateurs"), color: Theme.muted)
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 16) {
                    ForEach(Array(others.enumerated()), id: \.element.id) { i, host in
                        HostCard(host: host, picture: imagery.pictures[host.id]) {
                            app.selectedID = host.id
                        }
                        .modifier(Rise(arrived: arrived, delay: 0.8 + Double(i) * 0.08))
                    }
                    ForEach(borrowed) { computer in
                        BorrowedCard(computer: computer) { app.selectedID = computer.id }
                            .modifier(Rise(arrived: arrived, delay: 0.9))
                    }
                    ForEach(consoles) { console in
                        ConsoleCard(console: console, store: playstation) { app.selectedID = console.id }
                            .modifier(Rise(arrived: arrived, delay: 0.9))
                    }
                    ForEach(newcomers, id: \.found.id) { item in
                        FoundCard(found: item.found, candidate: item.candidate)
                            .modifier(Rise(arrived: arrived, delay: 1.0))
                            .transition(.scale(scale: 0.96).combined(with: .opacity))
                    }
                    ForEach(playstation.newcomers, id: \.hostID) { found in
                        ConsoleFoundCard(found: found) { playstation.pairing = PairTarget(found: found) }
                            .modifier(Rise(arrived: arrived, delay: 1.0))
                            .transition(.scale(scale: 0.96).combined(with: .opacity))
                    }
                    AddCard { app.add() }
                        .modifier(Rise(arrived: arrived, delay: 1.1))
                    JoinCard { app.join() }
                        .modifier(Rise(arrived: arrived, delay: 1.2))
                    // Sans compte, en dernier : la carte du compte (WelcomeViews.swift) ;
                    // sans ordinateur, l'accueil vide reste tel quel.
                    if featured != nil, app.welcome.cardVisible {
                        AccountShelfCard(welcome: app.welcome)
                            .modifier(Rise(arrived: arrived, delay: 1.3))
                            .transition(.scale(scale: 0.96).combined(with: .opacity))
                    }
                }
                .padding(.vertical, 18)
                .padding(.horizontal, 2)
                .animation(Theme.easeOut, value: newcomers.map(\.found.id))
            }
            .task(id: discovery.found.map(\.id)) {
                for found in discovery.found where resolved[found.id] == nil {
                    if let c = await Discovery.resolve(found) { resolved[found.id] = c }
                }
            }
            .padding(.vertical, -18)
            .scrollClipDisabled()
        }
    }
}

let cardSize = CGSize(width: 244, height: 164)

/// Un autre ordinateur : son nom et son état, rien d'autre.
private struct HostCard: View {
    @EnvironmentObject var app: AppModel
    let host: Host
    let picture: HostImagery.Picture?
    let select: () -> Void
    @State private var hovering = false

    private var status: HostStatus? { app.store.status[host.id] }

    var body: some View {
        Button(action: select) {
            VStack(alignment: .leading, spacing: 0) {
                HostBackdrop(host: host, picture: picture, online: status?.online, drift: false)
                    .frame(height: 86)
                    .clipped()
                    .overlay(alignment: .topLeading) {
                        if let origin = app.accounts.origins[host.id] { OriginBadge(text: origin, size: 11).padding(8) }
                    }
                VStack(alignment: .leading, spacing: 4) {
                    Text(host.name).font(Theme.sans(15, .semibold)).foregroundStyle(status?.online == false ? Theme.muted : Theme.text).lineLimit(1)
                    HStack(spacing: 7) {
                        Circle()
                            .fill(status?.online == true ? Theme.ok : .clear)
                            .overlay(Circle().strokeBorder(status?.online == true ? .clear : Theme.faint))
                            .frame(width: 6, height: 6)
                        // « En ligne · Mise à jour » quand sa Station en a une (docs/link-ui.md).
                        let state = LinkText.status(status?.online, away: status?.away == true)
                        Text(app.store.stationChip(host) ? StationOfferText.chipped(state) : state).font(Theme.sans(12)).foregroundStyle(Theme.muted).lineLimit(1)
                    }
                }
                .padding(.horizontal, 14).padding(.vertical, 11)
            }
            .frame(width: cardSize.width, height: cardSize.height, alignment: .top)
            .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
            .glass(14)
            .offset(y: hovering ? -3 : 0)
            .shadow(color: .black.opacity(hovering ? 0.5 : 0), radius: 18, y: 12)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { h in withAnimation(Theme.easeOut) { hovering = h } }
        .contextMenu {
            if let session = app.sessions.session(for: host.id) {
                Button(LinkText.showSession) { session.bringToFront() }
            } else {
                if app.store.watchOnly(host) {
                    Button(Share.watchWord(.action)) { app.watch(host) }.disabled(status?.online != true || app.sessions.isFull)
                } else {
                    Button("Se connecter") { app.connect(host) }.disabled(status?.online != true || app.sessions.isFull)
                    // Avec les deux droits du compte, « Regarder » est dans le menu de l'ordinateur.
                    if app.store.canWatch(host) {
                        Button(Share.watchWord(.action)) { app.watch(host) }.disabled(status?.online != true || app.sessions.isFull)
                    }
                }
            }
            Button(LinkText.settingsTitle(host.name)) { app.openSettings(host) }
        }
    }
}

// MARK: - Mise à jour des Stations

/// Le bandeau de l'accueil (maquette « MajStationBandeau ») : sous la rangée
/// « Se connecter », sur sa largeur ; la flèche, le texte, « Mettre à jour »
/// et « Plus tard » ; la suite d'une mise à jour lancée ici.
private struct StationBannerView: View {
    @EnvironmentObject var app: AppModel
    let host: Host
    let banner: StationBanner

    private var failed: Bool { if case .failed = banner { return true } else { return false } }

    var body: some View {
        HStack(spacing: 14) {
            Group {
                switch banner {
                case .updating: ProgressView().controlSize(.small)
                case .done: Icon("check-circle", size: 20).foregroundStyle(Theme.ok)
                case .failed: Icon("warning", size: 20).foregroundStyle(Theme.warn)
                default: Icon("arrow-up", size: 20, bold: true).foregroundStyle(Theme.accent)
                }
            }
            .frame(width: 24)
            Text(banner.text)
                .font(Theme.sans(14))
                .foregroundStyle(failed ? Theme.warnText : Theme.text2)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
            if banner.canUpdate {
                Button(banner.updateLabel) { app.store.updateStationFromBanner(host) }
                    .buttonStyle(PrimaryButton(height: 36))
                    .fixedSize()
            }
            if banner.canLater {
                Button(StationOfferText.later) { app.store.stationLater(host, version: banner.version) }
                    .buttonStyle(GhostButton(height: 36))
                    .fixedSize()
            }
        }
        .padding(.horizontal, 16).padding(.vertical, 12)
        .glass(12)
        .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(failed ? Theme.warnLine : Theme.accentLine.opacity(0.6)))
    }
}

/// L'avis après une mise à jour de l'app (maquette « MajStationAvis ») : une
/// feuille ; une Station, ou une ligne par Station avec « Tout mettre à jour ».
struct StationNoticeSheet: View {
    @ObservedObject var store: HostStore

    var body: some View {
        if let notice = store.stationNotice {
            VStack(alignment: .leading, spacing: 18) {
                HStack(spacing: 12) {
                    Icon("arrow-up", size: 22, bold: true).foregroundStyle(Theme.accent)
                    Text(notice.title).font(Theme.sans(20, .semibold)).foregroundStyle(Theme.text)
                }
                Text(notice.text).font(Theme.sans(14)).foregroundStyle(Theme.muted).fixedSize(horizontal: false, vertical: true)
                if notice.single, let line = notice.lines.first {
                    if let status = line.status { lineStatus(line, status) }
                } else {
                    VStack(spacing: 0) {
                        ForEach(notice.lines) { line in
                            row(line)
                            if line.id != notice.lines.last?.id { Divider().overlay(Theme.line) }
                        }
                    }
                    .glass(12)
                }
                HStack(spacing: 10) {
                    Spacer()
                    Button(notice.dismissLabel) { store.noticeDismiss() }
                        .buttonStyle(GhostButton(height: 38))
                        .keyboardShortcut(.cancelAction)
                    if !notice.allDone {
                        if notice.single, let line = notice.lines.first {
                            if case .inSession = line.state {
                                Button(StationConfirm(hostID: line.hostID, kind: .update, device: "").confirmLabel) { Task { await store.noticeUpdate(line.hostID, force: true) } }
                                    .buttonStyle(PrimaryButton(height: 38))
                            } else {
                                Button(StationText.update) { Task { await store.noticeUpdate(line.hostID) } }
                                    .buttonStyle(PrimaryButton(height: 38))
                                    .disabled(notice.busy)
                                    .keyboardShortcut(.defaultAction)
                            }
                        } else {
                            Button(StationOfferText.updateAll) { store.noticeUpdateAll() }
                                .buttonStyle(PrimaryButton(height: 38))
                                .disabled(notice.busy)
                                .keyboardShortcut(.defaultAction)
                        }
                    }
                }
            }
            .padding(28)
            .frame(width: 520)
            .background(Theme.surface)
            .preferredColorScheme(.dark)
        }
    }

    private func lineStatus(_ line: StationNotice.Line, _ status: String) -> some View {
        HStack(spacing: 8) {
            if line.state == .updating { ProgressView().controlSize(.small) }
            if line.state == .done { Icon("check", size: 14, bold: true).foregroundStyle(Theme.ok) }
            Text(status).font(Theme.sans(13)).foregroundStyle(lineColor(line))
        }
    }

    private func lineColor(_ line: StationNotice.Line) -> Color {
        switch line.state {
        case .failed, .inSession: return Theme.warnText
        case .done: return Theme.ok
        default: return Theme.muted
        }
    }

    private func row(_ line: StationNotice.Line) -> some View {
        HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 3) {
                Text(line.name).font(Theme.sans(14.5, .semibold)).foregroundStyle(Theme.text).lineLimit(1)
                if let status = line.status {
                    lineStatus(line, status)
                } else {
                    Text(StationOfferText.version(line.version)).font(Theme.sans(13)).foregroundStyle(Theme.muted)
                }
            }
            Spacer(minLength: 12)
            switch line.state {
            case .pending, .failed:
                Button(StationOfferText.update) { Task { await store.noticeUpdate(line.hostID) } }
                    .buttonStyle(GhostButton(height: 32))
                    .disabled(store.stationNotice?.busy == true)
            case .inSession:
                Button(StationConfirm(hostID: line.hostID, kind: .update, device: "").confirmLabel) { Task { await store.noticeUpdate(line.hostID, force: true) } }
                    .buttonStyle(GhostButton(height: 32))
            case .updating, .done:
                EmptyView()
            }
        }
        .padding(.horizontal, 14).padding(.vertical, 11)
    }
}

/// La pastille d'origine d'un ordinateur (docs/link-ui.md, « Comptes
/// KyberNow ») : « Compte », « Compte · {relais} », l'organisation, « Ouvert
/// par {prénom} », « Appairé ». Le texte vient du cœur.
struct OriginBadge: View {
    let text: String
    var size: CGFloat = 12

    var body: some View {
        Text(verbatim: text)
            .font(Theme.sans(size, .medium))
            .foregroundStyle(Theme.text2)
            .lineLimit(1)
            .padding(.horizontal, size * 0.7).padding(.vertical, size * 0.3)
            .background(Capsule().fill(Theme.background.opacity(0.72)))
            .overlay(Capsule().strokeBorder(Theme.line2))
    }
}

/// Ordinateur annoncé sur le réseau : il s'allume en apparaissant, puis reste en veille.
/// Aussi sur l'écran 3 de l'accueil (« Ordinateurs à portée »), avec son propre « Ajouter ».
struct FoundCard: View {
    @EnvironmentObject var app: AppModel
    let found: Discovery.Found
    let candidate: Candidate
    var onAdd: (() -> Void)? = nil
    @State private var ignite = 0
    @State private var breathe = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            VStack(alignment: .leading, spacing: 6) {
                HStack(spacing: 7) {
                    Icon("wifi-high", size: 14)
                    Theme.eyebrow(String(localized: "Sur le réseau"), color: Theme.accentLight)
                }
                .foregroundStyle(Theme.accentLight)
                Text(found.name).font(Theme.display(22, .semibold)).tracking(-0.4).foregroundStyle(Theme.text).lineLimit(1)
            }
            Spacer(minLength: 0)
            Button("Ajouter") { if let onAdd { onAdd() } else { app.add(link: candidate) } }
            .buttonStyle(SignalButton(height: 32))
        }
        .padding(16)
        .frame(width: cardSize.width, height: cardSize.height, alignment: .topLeading)
        .background(Theme.accentFill.opacity(0.12), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        .background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).strokeBorder(Theme.accent.opacity(breathe ? 0.5 : 0.75)))
        .shadow(color: Theme.accentFill.opacity(breathe ? 0.2 : 0.35), radius: breathe ? 10 : 18)
        .neonIgnition(trigger: ignite, delay: 0.6)
        .task {
            ignite += 1
            if !reduceMotion {
                try? await Task.sleep(for: .seconds(1.8))
                Theme.breathe { breathe = $0 }
            }
        }
    }
}

private struct AddCard: View {
    let action: () -> Void
    @State private var hovering = false

    var body: some View {
        Button(action: action) {
            VStack(alignment: .leading, spacing: 12) {
                Icon("plus", size: 22, bold: true).foregroundStyle(Theme.accent)
                Spacer()
                Text(LinkText.addTitle).font(Theme.sans(15, .semibold)).foregroundStyle(Theme.text)
                    .multilineTextAlignment(.leading)
            }
            .padding(16)
            .frame(width: cardSize.width, height: cardSize.height, alignment: .topLeading)
            .background {
                RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .fill(Theme.background.opacity(0.5))
                    .overlay(Hatching().clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous)))
            }
            .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).strokeBorder(Color.white.opacity(hovering ? 0.2 : 0.1)))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { hovering = $0 }
    }
}

/// « Rejoindre avec un code » (KyberNow Share), à côté de l'ajout d'un ordinateur.
private struct JoinCard: View {
    let action: () -> Void
    @State private var hovering = false

    var body: some View {
        Button(action: action) {
            VStack(alignment: .leading, spacing: 12) {
                Icon("share-network", size: 22, bold: true).foregroundStyle(Theme.accent)
                Spacer()
                Text(ShareText.join).font(Theme.sans(15, .semibold)).foregroundStyle(Theme.text)
                    .multilineTextAlignment(.leading)
            }
            .padding(16)
            .frame(width: cardSize.width, height: cardSize.height, alignment: .topLeading)
            .background {
                RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .fill(Theme.background.opacity(0.5))
                    .overlay(Hatching().clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous)))
            }
            .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).strokeBorder(Color.white.opacity(hovering ? 0.2 : 0.1)))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { hovering = $0 }
    }
}

/// Hachures à 45° très discrètes (la carte « ajouter »).
private struct Hatching: View {
    var body: some View {
        Canvas { ctx, size in
            var p = Path()
            var x: CGFloat = -size.height
            while x < size.width {
                p.move(to: CGPoint(x: x, y: size.height))
                p.addLine(to: CGPoint(x: x + size.height, y: 0))
                x += 10
            }
            ctx.stroke(p, with: .color(Color.white.opacity(0.03)), lineWidth: 1)
        }
    }
}

// MARK: - Outils

/// Arrivée en cascade : opacité et petite montée, une fois.
struct Rise: ViewModifier {
    let arrived: Bool
    let delay: Double
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func body(content: Content) -> some View {
        content
            .opacity(arrived || reduceMotion ? 1 : 0)
            .offset(y: arrived || reduceMotion ? 0 : 18)
            .animation(Animation.timingCurve(0.2, 0.9, 0.1, 1, duration: 0.8).delay(delay), value: arrived)
    }
}

/// Dates, durées et mesures dites comme on les dit.
enum Moment {
    /// Français : « 14 h 05 », « le 3 octobre » ; anglais : heure et date
    /// dans le format de la région du Mac.
    private static var french: Bool { LanguageChoice.effective == "fr" }

    static func describe(_ date: Date, now: Date = Date()) -> String {
        let cal = Calendar.current
        let time = french
            ? date.formatted(.dateTime.hour(.twoDigits(amPM: .omitted)).minute(.twoDigits).locale(Locale(identifier: "fr_FR")))
                .replacingOccurrences(of: ":", with: " h ")
            : date.formatted(date: .omitted, time: .shortened)
        if cal.isDateInToday(date) {
            return now.timeIntervalSince(date) < 120 ? String(localized: "à l'instant") : String(localized: "aujourd'hui, \(time)")
        }
        if cal.isDateInYesterday(date) { return String(localized: "hier, \(time)") }
        let days = cal.dateComponents([.day], from: cal.startOfDay(for: date), to: cal.startOfDay(for: now)).day ?? 0
        if days < 7 { return String(localized: "il y a \(days) jours") }
        let day = french
            ? date.formatted(.dateTime.day().month(.wide).locale(Locale(identifier: "fr_FR")))
            : date.formatted(.dateTime.day().month(.wide))
        return String(localized: "le \(day)")
    }

    static func duration(_ seconds: TimeInterval) -> String {
        let minutes = Int(seconds / 60)
        if minutes < 60 { return "\(max(1, minutes)) min" }
        let rest = String(format: "%02d", minutes % 60)
        return "\(minutes / 60) h \(rest)"
    }

    /// Une décimale sous 100 ms, virgule en français, point en anglais.
    static func ms(_ value: Double, unit: Bool = true) -> String {
        var text = value >= 100 ? String(Int(value.rounded())) : String(format: "%.1f", value)
        if french { text = text.replacingOccurrences(of: ".", with: ",") }
        return unit ? "\(text) ms" : text
    }
}

struct Toast: View {
    let text: String
    var warning = false

    var body: some View {
        HStack(spacing: 12) {
            Icon(warning ? "warning" : "check", size: 14, bold: true)
                .foregroundStyle(warning ? Theme.warn : Theme.ok)
            Text(text).font(Theme.sans(13)).foregroundStyle(Theme.text)
        }
        .padding(.horizontal, 16).padding(.vertical, 13)
        .glass(12, tint: 0.6)
        .shadow(color: .black.opacity(0.45), radius: 20, y: 10)
    }
}
