// Accueil (maquettes iOS, planche 1 : « Accueil iPhone » et « Accueil
// iPad ») : l'accueil du Mac et la scène de l'Apple TV, au doigt. La dernière
// image de l'ordinateur choisi occupe tout l'écran ; dessus, dans l'ordre de
// docs/link-ui.md et rien d'autre : son état, son nom, son système, l'écran
// que la session demandera, « Se connecter », le profil et sa phrase, ses
// réglages. En bas, la rangée « Vos ordinateurs » (nom et état) qui défile.
// Toucher une carte met son ordinateur en scène, un appui long propose ses
// réglages ou de le retirer ; + et le QR code ouvrent l'ajout. Les chiffres
// (latence, carte graphique, adresse) sont dans les réglages de l'ordinateur,
// rubrique Statistiques.
//
// iPad en pleine largeur : la composition de l'Apple TV ; en largeur réduite
// (Split View), celle de l'iPhone.
//
// Au lancement, le symbole et le nom arrivent du centre (là où LaunchView
// les a allumés) et filent à leur place en haut à gauche pendant que les
// blocs montent en cascade.

import KyberKit
import SwiftUI

struct HomeView: View {
    @EnvironmentObject private var app: AppModel

    var body: some View {
        // Les modèles observés directement : l'accueil suit la découverte,
        // iCloud, les images et les manettes, quels que soient les objets
        // d'environnement posés plus haut.
        HomeScreen(app: app, store: app.store, discovery: app.discovery, cloud: app.cloud,
                   imagery: app.store.imagery, pads: GamepadBridge.shared, borrowed: app.borrowed, playstation: app.playstation)
            .environmentObject(app.store.imagery)
    }

}

// MARK: - L'écran

struct HomeScreen: View {
    @ObservedObject var app: AppModel
    @ObservedObject var store: HostStore
    @ObservedObject var discovery: Discovery
    @ObservedObject var cloud: CloudSync
    @ObservedObject var imagery: HostImagery
    @ObservedObject var pads: GamepadBridge
    /// Les ordinateurs que des amis prêtent à cet appareil.
    @ObservedObject var borrowed: BorrowedStore
    /// Consoles PlayStation (docs/playstation.md), dans la même rangée.
    @ObservedObject var playstation: PlayStationStore
    @Environment(\.horizontalSizeClass) private var sizeClass
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    /// 1 : le symbole et le nom sont encore au centre, allumés (fin du
    /// lancement) ; 0 : à leur place dans la barre du haut.
    @State private var flight: CGFloat = 0
    /// Les blocs de l'accueil, montés (après le lancement) ou encore en bas.
    @State private var revealed = true
    /// Le décor (la dernière image), qui arrive en fondu après le lancement.
    @State private var sceneShown = true
    @State private var markFrame: CGRect = .zero
    @State private var wordFrame: CGRect = .zero
    /// Lumière du bouton principal : l'allumage de la charte à l'arrivée, la veille au survol.
    @State private var ctaGlow: NeonLevel = .off
    @State private var hovering = false
    @State private var retrying: UUID?
    /// La puce « HDR » inactive a été touchée : sa raison remplace la phrase du profil un moment.
    @State private var hdrReason: String?
    @State private var removing: Host?
    @State private var removingBorrowed: BorrowedComputer?
    @State private var removingConsole: PlayStationConsole?
    /// Adresses des ordinateurs annoncés sur le réseau, trouvées en arrière-plan.
    @State private var resolved: [String: Candidate] = [:]

    private static let space = "home"

    /// La confirmation demandée par le bandeau de la mise à jour de la Station.
    private var homeConfirm: StationConfirm? { store.stationConfirm.flatMap { $0.home ? $0 : nil } }

    /// La console PlayStation en scène : choisie, ou la première quand il
    /// n'y a ni ordinateur à soi ni ordinateur prêté.
    private var console: PlayStationConsole? {
        if let id = app.selected, let c = playstation.console(id) { return c }
        return store.hosts.isEmpty && borrowed.computers.isEmpty ? playstation.consoles.first : nil
    }
    private var host: Host? { console == nil ? app.selectedHost : nil }
    /// L'ordinateur d'un ami en scène (prêter l'ordinateur).
    private var friend: BorrowedComputer? { console == nil ? app.selectedBorrowed : nil }
    private var isPad: Bool { DeviceDisplay.isPad }
    /// iPad en pleine largeur (ou presque) : la scène de l'Apple TV.
    private var wide: Bool { isPad && sizeClass == .regular }
    /// En ligne, hors ligne, ou nil tant qu'il n'a pas répondu une fois (« Recherche… »).
    private func online(_ h: Host) -> Bool? { store.status[h.id]?.online }

    var body: some View {
        GeometryReader { geo in
            ZStack(alignment: .topLeading) {
                HomeBackdrop(host: host, online: host.map { online($0) != false } ?? true, wide: wide,
                             seed: console.map { $0.hostID.isEmpty ? $0.name : $0.hostID })
                    .ignoresSafeArea()
                    .opacity(sceneShown ? 1 : 0)
                if wide { wideLayout(geo.size) } else { compactLayout(geo.size) }
            }
            .frame(width: geo.size.width, height: geo.size.height)
            .overlay(alignment: .topLeading) { flyingBrand(geo.size) }
        }
        .coordinateSpace(.named(Self.space))
        .background(shortcuts)
        .confirmationDialog(StationText.removeQuestion(removing?.name ?? ""), isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } }), titleVisibility: .visible) {
            Button(StationText.removeConfirm, role: .destructive) { if let h = removing { remove(h) } }
            Button(StationText.cancel, role: .cancel) {}
        }
        // L'ordinateur d'un ami : « Retirer l'ordinateur de {hôte} de cet appareil ? ».
        // Une console : la même question qu'un ordinateur.
        .confirmationDialog(StationText.removeQuestion(removingConsole?.name ?? ""), isPresented: Binding(get: { removingConsole != nil }, set: { if !$0 { removingConsole = nil } }), titleVisibility: .visible) {
            Button(StationText.removeConfirm, role: .destructive) { if let c = removingConsole { removeConsole(c) } }
            Button(StationText.cancel, role: .cancel) {}
        }
        .confirmationDialog(LendText.removeQuestion(removingBorrowed?.hostName ?? ""), isPresented: Binding(get: { removingBorrowed != nil }, set: { if !$0 { removingBorrowed = nil } }), titleVisibility: .visible) {
            Button(StationText.removeConfirm, role: .destructive) { if let c = removingBorrowed { app.removeBorrowed(c) } }
            Button(StationText.cancel, role: .cancel) {}
        }
        // En données mobiles, « Sessions en données mobiles » coupé : on
        // demande avant d'ouvrir la session (AppModel.connect).
        .alert(Text("Se connecter en données mobiles ?"),
               isPresented: Binding(get: { app.mobileDataAsk != nil }, set: { if !$0 { app.mobileDataAsk = nil } }),
               presenting: app.mobileDataAsk) { id in
            Button("Se connecter") { app.connect(id, mobileDataOK: true) }
            Button("Toujours autoriser") {
                app.prefs.allowCellular = true
                app.connect(id)
            }
            Button("Annuler", role: .cancel) {}
        } message: { _ in
            Text("Une session peut consommer plusieurs gigaoctets par heure sur votre forfait.")
        }
        // « {appareil} est connecté » après « Mettre à jour » du bandeau : la confirmation des réglages.
        .alert(Text(homeConfirm?.title ?? ""), isPresented: Binding(get: { homeConfirm != nil && app.sheet == nil },
                                                                   set: { if !$0, let c = homeConfirm { store.stationConfirm = nil; store.cancelStationFromBanner(c.hostID) } }),
               presenting: homeConfirm) { c in
            Button(c.confirmLabel, role: .destructive) {
                store.stationConfirm = nil
                if let host = store.host(c.hostID) { store.updateStationFromBanner(host, force: true) }
            }
            Button(StationText.cancel, role: .cancel) {
                store.stationConfirm = nil
                store.cancelStationFromBanner(c.hostID)
            }
        } message: { c in
            Text(c.message)
        }
        .onAppear {
            if app.selected == nil { app.selected = store.ordered.first?.id }
            // Consoles PlayStation : cherchées tant que l'accueil est à l'écran (pas
            // pendant une session), la fenêtre d'ajout comprise.
            let model = app
            playstation.startSearching { [weak model] in
                guard let model else { return false }
                return !model.inSession && UIApplication.shared.applicationState == .active
            }
            #if DEBUG
            ConsoleDemo.apply(app)
            #endif
            if app.launched {
                igniteCTA(after: 0.9)
            } else if !reduceMotion {
                // Caché sous le lancement : le symbole attend au centre, les blocs en bas.
                flight = 1
                flying = true
                revealed = false
                sceneShown = false
            }
        }
        .onChange(of: app.launched) { _, launched in
            guard launched else { return }
            withAnimation(HomeCurve.rise(0.6)) { flight = 0; sceneShown = true }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.62) { flying = false }
            revealed = true
            igniteCTA(after: 0.9)
        }
        .task(id: discovery.found.map(\.id)) { await resolveFound() }
    }

    // MARK: Lancement : le symbole et le nom filent à leur place

    private var markSize: CGFloat { wide ? 28 : 22 }
    private var wordSize: CGFloat { wide ? 22 : 17 }

    /// Le symbole et le nom de la barre du haut, dessinés par-dessus tout
    /// pendant le vol : ils partent du centre (la place exacte où LaunchView
    /// les a laissés, allumés) et arrivent sur ceux de la barre, cachés le
    /// temps du vol.
    @ViewBuilder private func flyingBrand(_ size: CGSize) -> some View {
        if flying, markFrame != .zero {
            let center = CGPoint(x: size.width / 2, y: size.height / 2)
            let markScale = LaunchView.markSize / markSize
            let wordScale = LaunchView.nameSize / wordSize
            let wordTop = CGPoint(x: center.x, y: center.y + LaunchView.markSize / 2 + LaunchView.nameGap)
            ZStack(alignment: .topLeading) {
                Mark(size: markSize, level: flight > 0 ? .lit : .off)
                    .scaleEffect(1 + (markScale - 1) * flight)
                    .modifier(LaunchGlow(level: flight > 0 ? .lit : .off))
                    .position(x: markFrame.midX + (center.x - markFrame.midX) * flight,
                              y: markFrame.midY + (center.y - markFrame.midY) * flight)
                // Agrandi depuis son bord haut : le haut du nom reste à 22 pt sous le symbole.
                // L'étiquette « LINK » passe de sa taille au lancement à celle de la barre
                // (taille minimale) : affichée = taille × échelle du vol.
                Wordmark(size: wordSize, tagSize: flightTagSize(wordScale: wordScale))
                    .fixedSize()
                    .scaleEffect(1 + (wordScale - 1) * flight, anchor: .top)
                    .position(x: wordFrame.midX + (wordTop.x - wordFrame.midX) * flight,
                              y: wordFrame.midY + (wordTop.y - wordFrame.minY) * flight)
            }
            .frame(width: size.width, height: size.height, alignment: .topLeading)
            .allowsHitTesting(false)
        }
    }

    /// Taille d'étiquette du nom volant, avant son agrandissement : de celle
    /// du lancement (flight = 1) à celle de la barre (flight = 0).
    private func flightTagSize(wordScale: CGFloat) -> CGFloat {
        let bar = max(wordSize, Wordmark.minTagSize)
        let launch = max(LaunchView.nameSize, Wordmark.minTagSize)
        let shown = bar + (launch - bar) * flight
        return shown / (1 + (wordScale - 1) * flight)
    }

    /// Vrai pendant le lancement et le vol : la barre cache son propre
    /// symbole, que le symbole volant remplace jusqu'à l'arrivée.
    @State private var flying = false

    /// `name` : le nom à côté du symbole ; sans lui dans une fenêtre très
    /// étroite (320 points), où il pousserait les boutons hors de l'écran.
    private func brand(name: Bool) -> some View {
        HStack(spacing: wide ? 14 : 10) {
            Mark(size: markSize)
                .onGeometryChange(for: CGRect.self) { $0.frame(in: .named(Self.space)) } action: { markFrame = $0 }
            if name {
                Wordmark(size: wordSize)
                    .fixedSize()
                    .onGeometryChange(for: CGRect.self) { $0.frame(in: .named(Self.space)) } action: { wordFrame = $0 }
            }
        }
        .opacity(flying ? 0 : 1)
    }

    // MARK: Barre du haut

    /// Le symbole et le nom ; à droite, l'ajout (QR code, +) et les réglages de l'app.
    private func topBar(_ width: CGFloat) -> some View {
        HStack(spacing: 10) {
            brand(name: wide || width >= 360)
                .layoutPriority(1)
            Spacer(minLength: 0)
            Group {
                if wide {
                    // iPad : les libellés tant qu'ils tiennent, puis l'icône seule
                    // (QR code et partage d'abord, puis le compte et les réglages) ;
                    // un libellé ne passe jamais sur deux lignes (docs/link-ui.md, Principes).
                    ViewThatFits(in: .horizontal) {
                        topActions(labels: 3)
                        topActions(labels: 2)
                        topActions(labels: 1)
                        topActions(labels: 0)
                    }
                } else {
                    topActions(labels: 0)
                }
            }
            .homeRise(revealed, 0.1)
        }
        .padding(.leading, wide ? 0 : 4)
    }

    /// Les boutons de droite de la barre du haut. `labels` : 3, tous avec
    /// leur libellé ; 2, le QR code en icône ; 1, le compte seul avec le sien ;
    /// 0, des icônes seules (l'iPhone).
    private func topActions(labels: Int) -> some View {
        HStack(spacing: 10) {
            if labels >= 3 {
                Button { app.sheet = .addHost(nil) } label: {
                    HStack(spacing: 10) {
                        Image(systemName: "qrcode").font(.system(size: 17, weight: .regular))
                        Text("Scanner un QR code")
                    }
                }
                .buttonStyle(HomePillStyle())
            } else {
                Button { app.sheet = .addHost(nil) } label: {
                    Image(systemName: "qrcode").font(.system(size: 18, weight: .regular))
                }
                .buttonStyle(HomeCircleStyle())
                .accessibilityLabel(Text("Scanner un QR code"))
            }
            Button { app.sheet = .addHost(nil) } label: { Icon("plus", size: 20, bold: true) }
                .buttonStyle(HomeCircleStyle())
                .accessibilityLabel(Text(LinkText.addTitle))
            // KyberNow Share : rejoindre le partage de quelqu'un (sur iPhone : la carte de la rangée).
            if wide {
                if labels >= 2 {
                    Button { app.sheet = .join(nil) } label: {
                        HStack(spacing: 10) {
                            Icon("share-network", size: 18)
                            Text(ShareText.join)
                        }
                    }
                    .buttonStyle(HomePillStyle())
                } else {
                    Button { app.sheet = .join(nil) } label: { Icon("share-network", size: 18) }
                        .buttonStyle(HomeCircleStyle())
                        .accessibilityLabel(Text(ShareText.join))
                }
            }
            // Le bouton du compte : « Connecter un compte », ou le nom du compte et son menu (iPhone : l'icône seule ; WelcomeViews.swift).
            AccountTopButton(accounts: app.accounts, wide: labels >= 1)
            if labels >= 2 {
                Button { app.sheet = .appSettings } label: {
                    HStack(spacing: 10) {
                        Icon("sliders-horizontal", size: 18)
                        Text("Réglages de l'app")
                    }
                }
                .buttonStyle(HomePillStyle())
            } else {
                Button { app.sheet = .appSettings } label: { Icon("sliders-horizontal", size: 20) }
                    .buttonStyle(HomeCircleStyle())
                    .accessibilityLabel(Text("Réglages de l'app"))
            }
        }
        // Jamais serrés ni sur deux lignes : la barre passe aux icônes avant.
        .fixedSize()
    }

    /// Les réglages de l'ordinateur en scène : l'engrenage, à côté du profil.
    private func settingsButton(_ host: Host, wide: Bool) -> some View {
        Button { app.sheet = .settings(host.id) } label: {
            if wide {
                HStack(spacing: 9) {
                    Icon("gear-six", size: 20)
                    Text("Réglages").lineLimit(1).fixedSize()
                }
                .font(Theme.sans(15, .medium))
                .foregroundStyle(Theme.text)
                .padding(.leading, 14).padding(.trailing, 18)
                .frame(height: 52)
                .glass(12)
                .contentShape(Rectangle())
            } else {
                Icon("gear-six", size: 22)
                    .foregroundStyle(Theme.text)
                    .frame(width: 52, height: 52)
                    .glass(12)
                    .contentShape(Rectangle())
            }
        }
        .buttonStyle(HomePressStyle())
        .hoverEffect(.highlight)
        .accessibilityLabel(Text(LinkText.settingsTitle(host.name)))
    }

    private func openSettings() {
        if let console { app.openConsoleSettings(console) } else if let host { app.sheet = .settings(host.id) } else { app.sheet = .appSettings }
    }

    // MARK: Composition de l'iPhone (et de l'iPad en largeur réduite)

    private func compactLayout(_ size: CGSize) -> some View {
        VStack(spacing: 0) {
            topBar(size.width)
                .padding(.leading, 16).padding(.trailing, 16)
                .frame(height: 44)
                .zIndex(1)
            ScrollView(.vertical) {
                VStack(alignment: .leading, spacing: 0) {
                    Spacer(minLength: 24)
                    hero(wide: false)
                        .padding(.horizontal, 24)
                    actions(wide: false)
                        .padding(.horizontal, 24)
                        .padding(.top, 18)
                    // Au-dessus de l'indicateur d'accueil, sans le toucher.
                    shelf(width: size.width, wide: false)
                        .padding(.top, 20)
                        .padding(.bottom, 16)
                }
                .frame(minHeight: size.height - 44, alignment: .bottom)
            }
            .scrollBounceBehavior(.basedOnSize)
            .scrollIndicators(.hidden)
        }
    }

    // MARK: Composition de l'iPad (pleine largeur)

    private func wideLayout(_ size: CGSize) -> some View {
        let margin: CGFloat = size.width >= 1000 ? 72 : 48
        return VStack(spacing: 0) {
            topBar(size.width)
                .frame(height: 48)
                .padding(.top, 16)
                .padding(.horizontal, margin)
                .zIndex(1)
            ScrollView(.vertical) {
                VStack(alignment: .leading, spacing: 0) {
                    VStack(alignment: .leading, spacing: 18) {
                        hero(wide: true)
                        actions(wide: true).padding(.top, 18)
                    }
                    .frame(maxWidth: 820, alignment: .leading)
                    Spacer(minLength: 40)
                    shelf(width: size.width - 2 * margin, wide: true)
                        .padding(.bottom, 24)
                }
                // Portrait : l'ordinateur un peu plus bas, au tiers de l'écran.
                .padding(.top, size.height > 900 ? max(108, size.height * 0.16) : 48)
                .padding(.horizontal, margin)
                .frame(minHeight: size.height - 64, alignment: .top)
            }
            .scrollBounceBehavior(.basedOnSize)
            .scrollIndicators(.hidden)
        }
    }

    // MARK: L'ordinateur en scène

    @ViewBuilder private func hero(wide: Bool) -> some View {
        let gap: CGFloat = wide ? 16 : 11
        if let console {
            ConsoleStageHero(console: console, store: playstation, wide: wide, revealed: revealed)
                .id(console.id)
        } else if let friend {
            BorrowedHero(borrowed: borrowed, computer: friend, wide: wide)
                .homeRise(revealed, 0.1)
        } else if let host {
            let on = online(host)
            let info = store.status[host.id]?.info
            let problem = store.status[host.id]?.problem
            VStack(alignment: .leading, spacing: gap) {
                HomeChip(height: wide ? 32 : 30, fontSize: wide ? 14 : 13) {
                    HomeStatusDot(online: on, size: wide ? 8 : 7)
                    // Prêté par cet appareil : « Prêté à Léa » (« … jusqu'à 18 h »).
                    Text(LentHome.view(of: host.id, in: store).map(LentHome.line) ?? LinkText.status(on, away: store.status[host.id]?.away == true)).lineLimit(1)
                }
                .homeRise(revealed, 0.1)
                // Deux lignes au plus, interligne serré comme la maquette ; un nom long rétrécit.
                Text(host.name)
                    .font(Theme.display(wide ? 96 : 54, 680))
                    .tracking(wide ? -96 * 0.045 : -54 * 0.04)
                    .lineSpacing(wide ? -14 : -8)
                    .lineLimit(2)
                    .minimumScaleFactor(0.5)
                    .foregroundStyle(Theme.text)
                    .frame(minHeight: wide ? 172 : 100, alignment: .bottomLeading)
                    .homeRise(revealed, 0.18)
                    .accessibilityAddTraits(.isHeader)
                if let os = info?.os {
                    Text(verbatim: os)
                        .font(Theme.sans(wide ? 17 : 14.5))
                        .foregroundStyle(Theme.text2)
                        .lineLimit(1)
                        .homeRise(revealed, 0.24)
                }
                if let problem {
                    HStack(alignment: .firstTextBaseline, spacing: 8) {
                        Icon("warning", size: wide ? 17 : 15).foregroundStyle(Theme.warn)
                            .alignmentGuide(.firstTextBaseline) { $0[.bottom] - 3 }
                        Text(LinkText.problem(problem))
                            .font(Theme.sans(wide ? 15 : 13.5))
                            .foregroundStyle(Theme.warnText)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    .homeRise(revealed, 0.28)
                }
                HStack(alignment: .firstTextBaseline, spacing: wide ? 10 : 9) {
                    Icon("monitor", size: wide ? 19 : 17).foregroundStyle(Theme.accent)
                        .alignmentGuide(.firstTextBaseline) { $0[.bottom] - 3 }
                    Text(screenLine(host))
                        .font(Theme.sans(wide ? 16 : 13.5))
                        .foregroundStyle(Theme.text2)
                        .lineSpacing(2)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .homeRise(revealed, 0.32)
            }
            .animation(Theme.easeOut, value: on)
        } else {
            VStack(alignment: .leading, spacing: gap) {
                HStack(spacing: 9) {
                    Circle().fill(Theme.accent).frame(width: 6, height: 6)
                    Theme.eyebrow(String(localized: "Bienvenue"))
                }
                .homeRise(revealed, 0.1)
                // Sans aucun ordinateur (ni appairé ni d'un compte) : la maquette
                // « Retrouvez vos ordinateurs » (docs/link-ui.md, « Comptes KyberNow »).
                Text(AccountText.findTitle)
                    .font(Theme.display(wide ? 72 : 44, 680))
                    .tracking(wide ? -72 * 0.04 : -44 * 0.04)
                    .lineSpacing(wide ? -10 : -6)
                    .foregroundStyle(Theme.text)
                    .fixedSize(horizontal: false, vertical: true)
                    .homeRise(revealed, 0.18)
                    .accessibilityAddTraits(.isHeader)
                Text(AccountText.findText)
                    .font(Theme.sans(wide ? 17 : 14))
                    .foregroundStyle(Theme.text2)
                    .lineSpacing(2)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: 620, alignment: .leading)
                    .homeRise(revealed, 0.28)
            }
        }
    }

    // MARK: Se connecter, puis le profil

    /// Sous la rangée « Se connecter » et profils, un bandeau au plus : la
    /// mise à jour de la Station (docs/link-ui.md, « Mise à jour des Stations »).
    @ViewBuilder private func stationBanner(_ host: Host, wide: Bool) -> some View {
        if let banner = store.stationBanner(host) {
            StationBannerCard(banner: banner, wide: wide) {
                store.updateStationFromBanner(host)
            } later: {
                store.stationLater(host, version: banner.version)
            }
            .padding(.top, wide ? 4 : 2)
            .transition(.opacity)
        } else if app.welcome.showsPairedBanner(host, stationBanner: false) {
            // Sinon, après un appairage sans compte (un seul bandeau à la fois ; WelcomeViews.swift).
            PairedBannerCard(welcome: app.welcome, accounts: app.accounts, wide: wide)
                .padding(.top, wide ? 4 : 2)
                .transition(.opacity)
        }
        Color.clear.frame(height: 0)
            .task(id: "\(app.welcome.pairedPending?.uuidString ?? "")|\(store.stationBanner(host) != nil)") {
                app.welcome.revealPaired(host, stationBanner: store.stationBanner(host) != nil)
            }
    }

    @ViewBuilder private func actions(wide: Bool) -> some View {
        if let console {
            ConsoleStageActions(app: app, console: console, store: playstation, wide: wide, glow: ctaGlow)
                .homeRise(revealed, 0.48)
        } else if let friend {
            BorrowedActions(borrowed: borrowed, computer: friend, wide: wide) { removingBorrowed = friend }
                .homeRise(revealed, 0.48)
        } else if let host, let lent = LentHome.view(of: host.id, in: store) {
            // Prêté par cet appareil : « Reprendre l'ordinateur » à la place de « Se connecter ».
            LentActions(host: host, view: lent, wide: wide)
                .homeRise(revealed, 0.48)
        } else if let host {
            // « Recherche… » : Se connecter, comme en ligne. Hors ligne :
            // « Réveiller l'ordinateur » si l'app connaît une de ses cartes
            // réseau (le paquet part, puis l'ordinateur est sondé toutes les 2 s),
            // sinon « Réessayer ».
            let on = online(host) != false
            let canWake = !on && store.canWake(host)
            let waking = store.waking.contains(host.id)
            let busy = retrying == host.id || waking
            let cta = Button {
                if on { app.connect(host.id) } else if canWake { store.wake(host) } else { retry(host) }
            } label: {
                HStack(spacing: 12) {
                    // Le droit « Regarder » seul (compte KyberNow) : « Regarder » à la place de « Se connecter ».
                    Text(on ? (store.watchOnly(host) ? Share.watchWord(.action) : String(localized: "Se connecter")) : waking ? LinkText.waking : canWake ? LinkText.wake : String(localized: "Réessayer"))
                        .lineLimit(1)
                        .fixedSize()
                    if !wide { Spacer(minLength: 0) }
                    if busy {
                        HomeSpinner(size: 20)
                    } else {
                        Icon("arrow-right", size: 20, bold: true)
                    }
                }
                .padding(.leading, wide ? 22 : 20)
                .padding(.trailing, wide ? 26 : 18)
                .frame(maxWidth: wide ? nil : .infinity)
            }
            // Le réveil est une action franche, comme se connecter : même bouton allumé.
            .buttonStyle(HomeCTAStyle(online: on || canWake, height: wide ? 58 : 56, fontSize: wide ? 18 : 17,
                                      glow: hovering && on ? max(ctaGlow, .hover) : ctaGlow))
            .keyboardShortcut(.defaultAction)
            .onHover { hovering = $0 }
            .hoverEffect(.highlight)
            .disabled(busy)
            .accessibilityHint(on ? Text("Ouvre la session sur \(host.name)") : canWake ? Text(SettingsText.wakeHelp) : Text("Cherche l'ordinateur à nouveau"))

            // Auto sans test gardé : le panneau du test (AutoProfile.swift).
            let picker = HomeProfilePicker(selected: host.settings.profile, fill: !wide, height: 44, fontSize: wide ? 15 : 14) { p in
                app.autoTest.choose(p, for: host)
            }
            // HDR : seulement sur un écran HDR ; choix gardé pour l'ordinateur, à part du profil.
            let hdrState = host.settings.hdrState(store.status[host.id]?.info, screenHDR: HDRDisplay.isHDR(nil))
            let hdrChip = HomeHDRChip(state: hdrState, on: host.settings.hdr, height: 44, fontSize: wide ? 15 : 14) {
                var h = host
                h.settings.hdr.toggle()
                store.update(h)
            } showReason: {
                hdrReason = hdrState.reason
                DispatchQueue.main.asyncAfter(deadline: .now() + 4) { if hdrReason == hdrState.reason { hdrReason = nil } }
            }
            let hint = Text(hdrReason ?? store.wakeNote(host) ?? Profile.hint(host.settings.profile))
                .font(Theme.sans(wide ? 14 : 12.5))
                .foregroundStyle(Theme.muted)
                .lineSpacing(2)
                .fixedSize(horizontal: false, vertical: true)
                .id(hdrReason ?? store.wakeNote(host) ?? host.settings.profile?.rawValue ?? "")
                .transition(.opacity)

            if wide {
                VStack(alignment: .leading, spacing: 18) {
                    // Sur une ligne quand elle tient ; sinon les profils, le HDR et
                    // les réglages passent dessous, puis le HDR et les réglages sous
                    // les profils (iPad mini en portrait, fenêtre étroite) : un bouton
                    // ne passe jamais sur deux lignes (docs/link-ui.md, Principes).
                    ViewThatFits(in: .horizontal) {
                        HStack(spacing: 16) {
                            cta
                            picker
                            if hdrState.shown { hdrChip }
                            settingsButton(host, wide: true)
                        }
                        VStack(alignment: .leading, spacing: 14) {
                            cta
                            HStack(spacing: 16) {
                                picker
                                if hdrState.shown { hdrChip }
                                settingsButton(host, wide: true)
                            }
                        }
                        VStack(alignment: .leading, spacing: 14) {
                            cta
                            picker
                            HStack(spacing: 16) {
                                if hdrState.shown { hdrChip }
                                settingsButton(host, wide: true)
                            }
                        }
                    }
                    hint
                    stationBanner(host, wide: true)
                }
                .homeRise(revealed, 0.48)
                .animation(Theme.easeOut, value: host.settings.profile)
                .animation(Theme.easeOut, value: store.stationBanner(host))
            } else {
                VStack(alignment: .leading, spacing: 10) {
                    cta
                    // Petit iPhone, anglais : les profils seuls sur leur ligne quand
                    // le HDR et l'engrenage les serreraient.
                    ViewThatFits(in: .horizontal) {
                        HStack(spacing: 8) {
                            picker
                            if hdrState.shown { hdrChip }
                            settingsButton(host, wide: false)
                        }
                        VStack(alignment: .leading, spacing: 10) {
                            picker
                            HStack(spacing: 8) {
                                if hdrState.shown { hdrChip }
                                settingsButton(host, wide: false)
                            }
                        }
                    }
                    hint
                    stationBanner(host, wide: false)
                }
                .homeRise(revealed, 0.48)
                .animation(Theme.easeOut, value: host.settings.profile)
                .animation(Theme.easeOut, value: store.stationBanner(host))
            }
        } else {
            VStack(alignment: .leading, spacing: 12) {
            // Comptes KyberNow : la page du relais s'ouvre dans la fenêtre du
            // système ; pendant l'échange, « Connexion au compte… ». Sans compte,
            // sur le dernier relais : « Se connecter à {relais} », directement
            // (docs/relais-prive-et-sso.md, 5).
            let signingIn = app.accounts.signingIn
            Button { app.accounts.signInMain() } label: {
                HStack(spacing: 12) {
                    Text(signingIn ? AccountText.signingIn : app.accounts.signInTitle)
                        .lineLimit(2)
                        .multilineTextAlignment(.leading)
                    if !wide { Spacer(minLength: 0) }
                    if signingIn {
                        HomeSpinner(size: 20)
                    } else {
                        Icon("arrow-right", size: 20, bold: true)
                    }
                }
                .padding(.leading, wide ? 22 : 20)
                .padding(.trailing, wide ? 26 : 18)
                .frame(maxWidth: wide ? nil : .infinity)
            }
            .buttonStyle(HomeCTAStyle(online: true, height: wide ? 58 : 56, fontSize: wide ? 18 : 17, glow: ctaGlow))
            .keyboardShortcut(.defaultAction)
            .disabled(signingIn)
            .homeRise(revealed, 0.48)
            Text(AccountText.signInHelpWindow)
                .font(Theme.sans(wide ? 14 : 12.5))
                .foregroundStyle(Theme.muted)
                .lineSpacing(2)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: 620, alignment: .leading)
                .homeRise(revealed, 0.5)
            // « ou sans compte », puis les boutons de toujours.
            HStack(spacing: 12) {
                Rectangle().fill(Theme.line).frame(height: 1)
                Text(AccountText.withoutAccount)
                    .font(Theme.sans(wide ? 14 : 13))
                    .foregroundStyle(Theme.muted)
                    .fixedSize()
                Rectangle().fill(Theme.line).frame(height: 1)
            }
            .frame(maxWidth: wide ? 620 : .infinity)
            .padding(.vertical, 4)
            .homeRise(revealed, 0.52)
            // iPhone : l'un sous l'autre (les deux libellés ne tiennent pas côte à côte).
            let row = wide ? AnyLayout(HStackLayout(spacing: 12)) : AnyLayout(VStackLayout(spacing: 12))
            row {
                Button { app.sheet = .addHost(nil) } label: {
                    HStack(spacing: 10) {
                        Icon("plus", size: 18)
                        Text(LinkText.addTitle)
                    }
                    .font(Theme.sans(16, .medium))
                    .foregroundStyle(Theme.text)
                    .padding(.horizontal, 20)
                    .frame(maxWidth: wide ? nil : .infinity, minHeight: 50)
                    .glass(12)
                    .contentShape(Rectangle())
                }
                .buttonStyle(HomePressStyle())
                // KyberNow Share : rejoindre le partage de quelqu'un, sans ordinateur à soi.
                Button { app.sheet = .join(nil) } label: {
                    HStack(spacing: 10) {
                        Icon("share-network", size: 18)
                        Text(ShareText.join)
                    }
                    .font(Theme.sans(16, .medium))
                    .foregroundStyle(Theme.text)
                    .padding(.horizontal, 20)
                    .frame(maxWidth: wide ? nil : .infinity, minHeight: 50)
                    .glass(12)
                    .contentShape(Rectangle())
                }
                .buttonStyle(HomePressStyle())
            }
            .homeRise(revealed, 0.56)
            }
        }
    }

    // MARK: Vos ordinateurs

    private func shelf(width: CGFloat, wide: Bool) -> some View {
        let gap: CGFloat = wide ? 16 : 12
        let m = wide ? HomeCardMetrics.pad(width: floor((width - 5 * gap) / 6)) : .phone
        return VStack(alignment: .leading, spacing: wide ? 14 : 10) {
            Text(String(localized: "Vos ordinateurs").uppercased())
                .font(Theme.mono(wide ? 11 : 10.5, .medium)).tracking(0.85).foregroundStyle(Theme.muted)
                .padding(.horizontal, wide ? 0 : 24)
                .accessibilityAddTraits(.isHeader)
            ScrollViewReader { proxy in
                ScrollView(.horizontal) {
                    HStack(spacing: gap) {
                        ForEach(store.ordered) { h in
                            card(h, m: m, wide: wide).id(h.id)
                        }
                        // Les ordinateurs que des amis prêtent, à part des siens.
                        ForEach(borrowed.computers) { c in
                            borrowedCard(c, m: m).id(c.id)
                        }
                        // Les consoles PlayStation associées, dans la même rangée.
                        ForEach(playstation.consoles) { c in
                            consoleCard(c, m: m).id(c.id)
                        }
                        ForEach(app.newOnNetwork) { found in
                            Button { app.sheet = .addHost(resolved[found.id]) } label: {
                                HomeFoundCard(name: found.name, m: m, wide: wide)
                            }
                            .buttonStyle(HomePressStyle())
                            .hoverEffect(.lift)
                            .transition(.opacity.combined(with: .scale(scale: 0.96)))
                            .accessibilityLabel(Text("\(found.name), sur le réseau. Ajouter"))
                        }
                        // Une console sur le réseau, pas encore associée : « Associer ».
                        ForEach(playstation.newcomers, id: \.hostID) { found in
                            Button { playstation.pairing = PairTarget(found: found) } label: {
                                HomeFoundCard(name: found.name, m: m, wide: wide, detail: found.model, action: PSText.pair)
                            }
                            .buttonStyle(HomePressStyle())
                            .hoverEffect(.lift)
                            .transition(.opacity.combined(with: .scale(scale: 0.96)))
                            .accessibilityLabel(Text(verbatim: "\(found.name), \(found.model), \(String(localized: "Sur le réseau")). \(PSText.pair)"))
                        }
                        Button { app.sheet = .addHost(nil) } label: { HomeAddCard(m: m, wide: wide) }
                            .buttonStyle(HomePressStyle())
                            .hoverEffect(.lift)
                        Button { app.sheet = .join(nil) } label: { HomeJoinCard(m: m, wide: wide) }
                            .buttonStyle(HomePressStyle())
                            .hoverEffect(.lift)
                        // Sans compte, en dernier : la carte du compte (WelcomeViews.swift) ;
                        // sans ordinateur, l'accueil vide reste tel quel.
                        if host != nil, app.welcome.cardVisible {
                            HomeAccountCard(welcome: app.welcome, accounts: app.accounts, m: m, wide: wide)
                                .transition(.opacity.combined(with: .scale(scale: 0.96)))
                        }
                    }
                    .padding(.horizontal, wide ? 0 : 24)
                    .padding(.bottom, 8)
                    .animation(Theme.easeOut, value: app.newOnNetwork.map(\.id))
                    .animation(Theme.easeOut, value: playstation.newcomers.map(\.hostID))
                }
                .scrollIndicators(.hidden)
                .scrollClipDisabled()
                .onChange(of: app.selected) { _, id in
                    guard let id else { return }
                    withAnimation(Theme.easeOut) { proxy.scrollTo(id, anchor: .center) }
                }
            }
        }
        .homeRise(revealed, 0.56)
    }

    private func card(_ h: Host, m: HomeCardMetrics, wide: Bool) -> some View {
        let on = online(h)
        return Button {
            withAnimation(Theme.easeOut) { app.selected = h.id }
        } label: {
            // « En ligne · Mise à jour » quand sa Station en a une (docs/link-ui.md).
            let state = LinkText.status(on, away: store.status[h.id]?.away == true)
            HomeHostCard(host: h, online: on, status: h.id != host?.id && store.stationChip(h) ? StationOfferText.chipped(state) : state, selected: h.id == host?.id, m: m,
                         origin: app.accounts.origins[h.id])
        }
        .buttonStyle(HomePressStyle())
        .hoverEffect(.lift)
        .contextMenu {
            if on != false {
                if store.watchOnly(h) {
                    Button { app.watch(h.id) } label: { Label { Text(verbatim: Share.watchWord(.action)) } icon: { Image(systemName: "eye") } }
                } else {
                    Button { app.connect(h.id) } label: { Label { Text("Se connecter") } icon: { Image(systemName: "play.fill") } }
                    // Avec les deux droits du compte, « Regarder » est dans le menu de l'ordinateur.
                    if store.canWatch(h) {
                        Button { app.watch(h.id) } label: { Label { Text(verbatim: Share.watchWord(.action)) } icon: { Image(systemName: "eye") } }
                    }
                }
            }
            Button { app.sheet = .settings(h.id) } label: { Label { Text("Réglages") } icon: { Image(systemName: "slider.horizontal.3") } }
            // Un ordinateur d'un compte quitte l'accueil avec le compte (Réglages de l'app › Comptes).
            if h.account == nil {
                Button(role: .destructive) { removing = h } label: { Label { Text("Retirer") } icon: { Image(systemName: "trash") } }
            }
        }
        .accessibilityLabel(Text(verbatim: [h.name, app.accounts.origins[h.id], LinkText.status(on, away: store.status[h.id]?.away == true)].compactMap { $0 }.joined(separator: ", ")))
        .accessibilityAddTraits(h.id == host?.id ? [.isSelected] : [])
        .accessibilityHint(Text("Met l'ordinateur en scène ; appui long : réglages, retirer"))
    }

    private func consoleCard(_ c: PlayStationConsole, m: HomeCardMetrics) -> some View {
        let status = playstation.status(c)
        let paired = playstation.paired.contains(c.id)
        return Button {
            withAnimation(Theme.easeOut) { app.selected = c.id }
        } label: {
            HomeConsoleCard(console: c, status: status, selected: c.id == console?.id, m: m)
        }
        .buttonStyle(HomePressStyle())
        .hoverEffect(.lift)
        .contextMenu {
            if paired, status == .on || status == .away {
                Button { status == .away ? playstation.playAway(c, app: app) : playstation.play(c, app: app) } label: {
                    Label { Text(PSText.play) } icon: { Image(systemName: "play.fill") }
                }
            } else if !paired {
                Button { playstation.pairing = PairTarget(console: c, live: playstation.live(c)) } label: {
                    Label { Text(PSText.pair) } icon: { Image(systemName: "link") }
                }
            }
            Button { app.openConsoleSettings(c) } label: { Label { Text("Réglages") } icon: { Image(systemName: "slider.horizontal.3") } }
            Button(role: .destructive) { removingConsole = c } label: { Label { Text("Retirer") } icon: { Image(systemName: "trash") } }
        }
        .accessibilityLabel(Text(verbatim: "\(c.name), \(c.model), \(status.text)"))
        .accessibilityAddTraits(c.id == console?.id ? [.isSelected] : [])
    }

    private func borrowedCard(_ c: BorrowedComputer, m: HomeCardMetrics) -> some View {
        let state = borrowed.states[c.id] ?? .checking
        return Button {
            withAnimation(Theme.easeOut) { app.selected = c.id }
        } label: {
            BorrowedCard(computer: c, state: state, selected: c.id == friend?.id, m: m)
        }
        .buttonStyle(HomePressStyle())
        .hoverEffect(.lift)
        .contextMenu {
            if state.canBorrow {
                Button { app.borrow(c) } label: { Label { Text(LendText.borrow) } icon: { Image(systemName: "play.fill") } }
            }
            Button(role: .destructive) { removingBorrowed = c } label: { Label { Text(LendText.removeComputer) } icon: { Image(systemName: "trash") } }
        }
        .accessibilityLabel(Text(verbatim: [c.title, state.label].compactMap { $0 }.joined(separator: ", ")))
        .accessibilityAddTraits(c.id == friend?.id ? [.isSelected] : [])
    }

    // MARK: Clavier (iPad)

    /// ↩ se connecte (bouton principal), ⌘, ouvre les réglages, ⌘N l'ajout,
    /// les flèches passent d'une carte à l'autre.
    private var shortcuts: some View {
        ZStack {
            Button("Réglages") { openSettings() }.keyboardShortcut(",", modifiers: .command)
            Button(LinkText.addTitle) { app.sheet = .addHost(nil) }.keyboardShortcut("n", modifiers: .command)
            Button("Ordinateur précédent") { move(-1) }.keyboardShortcut(.leftArrow, modifiers: [])
            Button("Ordinateur suivant") { move(1) }.keyboardShortcut(.rightArrow, modifiers: [])
        }
        .opacity(0)
        .frame(width: 0, height: 0)
        .accessibilityHidden(true)
    }

    private func move(_ step: Int) {
        // Ordinateurs, ordinateurs prêtés et consoles, dans l'ordre de la rangée.
        let list = store.ordered.map(\.id) + borrowed.computers.map(\.id) + playstation.consoles.map(\.id)
        guard !list.isEmpty, app.sheet == nil else { return }
        let current = console?.id ?? friend?.id ?? host?.id
        let i = list.firstIndex { $0 == current } ?? 0
        let next = min(max(i + step, 0), list.count - 1)
        withAnimation(Theme.easeOut) { app.selected = list[next] }
    }

    // MARK: Actions

    private func retry(_ host: Host) {
        retrying = host.id
        Task {
            await store.retry(host)
            retrying = nil
            // Toujours rien sur ce réseau, sans route par le relais : peut-être « Hors de chez vous ? ».
            if app.welcome.offerAway(host, status: store.status[host.id]) { return }
            if !(store.status[host.id]?.online ?? false) {
                app.show(String(localized: "\(host.name) ne répond pas encore"))
            }
        }
    }

    private func removeConsole(_ c: PlayStationConsole) {
        let wasSelected = c.id == console?.id
        playstation.remove(c)
        removingConsole = nil
        if wasSelected { app.selected = store.ordered.first?.id ?? playstation.consoles.first?.id }
    }

    private func remove(_ h: Host) {
        let wasSelected = h.id == host?.id
        store.remove(h)
        removing = nil
        if wasSelected { app.selected = store.ordered.first?.id }
    }

    /// L'allumage de la charte sur le bouton principal, une fois à l'arrivée
    /// de l'accueil (trois éclairs, puis il s'éteint) : le seul néon de l'écran.
    private func igniteCTA(after delay: Double) {
        guard !reduceMotion else { return }
        let steps: [(Double, NeonLevel)] = [(0.08, .flash), (0.14, .off), (0.22, .lit), (0.31, .off), (0.42, .flash), (0.52, .lit), (1.0, .hover), (1.4, .off)]
        for (t, level) in steps {
            DispatchQueue.main.asyncAfter(deadline: .now() + delay + t) { ctaGlow = level }
        }
    }

    /// L'adresse des ordinateurs annoncés : la carte l'affiche, l'ajout s'ouvre pré-rempli.
    private func resolveFound() async {
        for found in app.newOnNetwork where resolved[found.id] == nil {
            if let c = await Discovery.resolve(found) { resolved[found.id] = c }
        }
    }

    // MARK: Textes

    /// L'écran que la session demandera (même calcul que la session) :
    /// virtuel, à la taille de cet écran ou sur mesure, ou ceux de l'ordinateur
    /// tels quels (réglage coupé, ou Station sans écran virtuel).
    private func screenLine(_ h: Host) -> String {
        let m = DeviceDisplay.mode(for: h.settings)
        let virtual = h.settings.display != .physical && (store.status[h.id]?.info?.virtualDisplay ?? true)
        return LinkText.screen(width: m.width, height: m.height, refresh: m.refresh, virtual: virtual,
                               sizedForThisScreen: h.settings.display != .custom,
                               hdr: h.settings.hdrOn(store.status[h.id]?.info, screenHDR: HDRDisplay.isHDR(nil)))
    }
}

/// Petit cercle qui tourne pendant qu'on cherche l'ordinateur (« Réessayer »).
struct HomeSpinner: View {
    var size: CGFloat = 20
    @State private var turn = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        Icon("arrows-clockwise", size: size, bold: true)
            .rotationEffect(.degrees(turn ? 360 : 0))
            .onAppear {
                guard !reduceMotion else { return }
                withAnimation(.linear(duration: 1).repeatForever(autoreverses: false)) { turn = true }
            }
    }
}
