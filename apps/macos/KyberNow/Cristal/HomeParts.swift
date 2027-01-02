// Les morceaux de l'accueil : la colonne de l'ordinateur choisi, son bandeau,
// la rangée des autres, l'en-tête, le menu du compte, l'accueil sans ordinateur.

import KyberKit
import SwiftUI

// MARK: - L'ordinateur choisi

struct HeroColumn: View {
    let hero: HomeHero
    /// Sans la rangée des titres : le nom plus grand, la phrase du profil dessous.
    let alone: Bool
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @State private var arrived = false
    @Environment(\.accessibilityReduceMotion) private var reduce
    @Environment(\.knFrozen) private var frozen

    private var tight: Bool { hero.banner != nil && !alone }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .firstTextBaseline, spacing: 10 * u) {
                KNDot(state: hero.dot, text: 16 * u).alignmentGuide(.firstTextBaseline) { $0[.bottom] }
                KNText(hero.state, .body(16, weight: 600), maxLines: 1)
                if let system = hero.system { KNText(system, .body(), color: kn.muted, maxLines: 1).padding(.leading, 4 * u) }
            }
            .accessibilityElement(children: .combine)
            .modifier(Rising(index: 0, arrived: arrived))
            ComputerName(hero.name, size: alone ? 64 : 58)
                .padding(.top, 10 * u).padding(.bottom, 12 * u)
                .modifier(Rising(index: 1, arrived: arrived))
            detail.modifier(Rising(index: 2, arrived: arrived))
            HStack(spacing: 10 * u) {
                ForEach(hero.actions) { HeroButton(action: $0) }
            }
            .padding(.top, (tight ? 16 : 22) * u)
            .modifier(Rising(index: 3, arrived: arrived))
            if let p = hero.profile {
                profile(p).modifier(Rising(index: 3, arrived: arrived))
            }
            if let banner = hero.banner {
                BannerView(banner: banner)
                    .frame(width: (alone ? 640 : 734) * u)
                    .padding(.top, (alone ? 22 : 12) * u)
                    .modifier(Rising(index: 3, arrived: arrived))
            }
        }
        .onAppear { arrived = true }
        .environment(\.knArrives, !reduce && frozen == nil)
    }

    @ViewBuilder private var detail: some View {
        switch hero.detail {
        case .none: EmptyView()
        case let .line(text): KNText(text, .body(), color: kn.muted)
        case let .problem(text):
            KNPressable(action: { hero.fixProblem?() }) { s in
                KNText(text, .body(16, weight: 550), color: s.hover ? kn.text : kn.warn)
            }
            .accessibilityLabel(Text(verbatim: text))
        case let .asked(who, wait):
            VStack(alignment: .leading, spacing: 0) {
                KNText(who, .strong(), maxLines: 1)
                KNText(wait, .body(), color: kn.muted)
            }
            .accessibilityElement(children: .combine)
        case let .silent(text, checks):
            VStack(alignment: .leading, spacing: 10 * u) {
                KNText(text, .body())
                if !checks.isEmpty { CheckList(items: checks, spacing: 5, inset: 20) }
            }
        }
    }

    @ViewBuilder private func profile(_ p: HomeHero.ProfileChoice) -> some View {
        let choice = KNChoice(label: Ecran.link("home.profileLabel"), options: Profile.allCases.map { .init(id: $0, title: $0.label) },
                              selection: p.selection, choose: p.choose).frame(width: 372 * u)
        let text = KNText(HomeHero.ProfileChoice.text(p.selection), .body(15), color: kn.muted)
        if alone {
            VStack(alignment: .leading, spacing: 10 * u) { choice; text }.padding(.top, 26 * u)
        } else {
            HStack(spacing: 18 * u) { choice; text }.padding(.top, (tight ? 12 : 18) * u)
        }
    }
}

private struct KNArrivesKey: EnvironmentKey { static let defaultValue = false }
extension EnvironmentValues {
    /// Les éléments d'une colonne arrivent l'un après l'autre.
    var knArrives: Bool {
        get { self[KNArrivesKey.self] }
        set { self[KNArrivesKey.self] = newValue }
    }
}

/// L'arrivée d'une colonne neuve : dix points de montée en 320 ms, 40 ms d'écart.
struct Rising: ViewModifier {
    let index: Int
    let arrived: Bool
    @Environment(\.knArrives) private var arrives
    @Environment(\.knUnit) private var u
    func body(content: Content) -> some View {
        let there = arrived || !arrives
        content
            .opacity(there ? 1 : 0)
            .offset(y: there ? 0 : 10 * u)
            .animation(arrives ? KN.Curves.out.animation(KN.Motion.componentEnter).delay(Double(index) * 0.04) : nil, value: arrived)
    }
}

/// Le nom d'un ordinateur, en très grand : deux lignes au plus ; un mot trop
/// long pour la colonne fait baisser la taille au lieu d'être coupé.
struct ComputerName: View {
    let name: String
    let size: CGFloat
    var width: CGFloat = 640
    var leading: CGFloat = 1
    var tracking: CGFloat = -0.03
    var lines = 2
    @Environment(\.knUnit) private var u

    init(_ name: String, size: CGFloat, width: CGFloat = 640, leading: CGFloat = 1, tracking: CGFloat = -0.03, lines: Int = 2) {
        self.name = name
        self.size = size
        self.width = width
        self.leading = leading
        self.tracking = tracking
        self.lines = lines
    }

    var body: some View {
        let style = KNStyle.title(size, leading: leading, tracking: tracking)
        let longest = name.split(separator: " ").map { KNText.width(String($0), style) }.max() ?? 0
        let fitted = longest > width ? KNStyle.title((size * width / longest).rounded(.down), leading: leading, tracking: tracking) : style
        KNText(name, fitted, wrap: .balance, maxLines: lines)
            .padding(.leading, -0.03 * fitted.size * u)
            .accessibilityAddTraits(.isHeader)
    }
}

struct HeroButton: View {
    let action: HomeAction
    var body: some View {
        KNButton(action.title, icon: action.icon, kind: action.kind == .primary ? .primary : .outline, size: .large, action: action.run)
            .fixedSize()
            .disabled(!action.enabled)
            .help(action.help ?? "")
            .modifier(DefaultKey(on: action.kind == .primary))
    }
}

extension EnvironmentValues {
    /// Faux : une feuille est ouverte devant, Entrée est à elle.
    @Entry var knDefaultKeys = true
}

/// Entrée déclenche le bouton principal.
struct DefaultKey: ViewModifier {
    let on: Bool
    @Environment(\.knDefaultKeys) private var keys
    func body(content: Content) -> some View {
        if on, keys { content.keyboardShortcut(.defaultAction) } else { content }
    }
}

/// « À vérifier » : une petite case vide devant chaque ligne.
struct CheckList: View {
    let items: [String]
    var spacing: CGFloat = 7
    var inset: CGFloat = 22
    var wrap = KNTextLayout.Wrap.pretty
    var color: Color?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        VStack(alignment: .leading, spacing: spacing * u) {
            ForEach(items, id: \.self) { item in
                KNText(item, .body(), color: color ?? kn.textSecond, wrap: wrap)
                    .padding(.leading, inset * u)
                    .overlay(alignment: .topLeading) {
                        RoundedRectangle(cornerRadius: 2 * u, style: .circular).strokeBorder(kn.muted, lineWidth: u)
                            .frame(width: 11 * u, height: 11 * u)
                            .offset(x: u, y: (inset == 22 ? 6.2 : 6.52) * u)
                    }
            }
        }
    }
}

// MARK: - Bandeau

struct BannerView: View {
    let banner: HomeBanner
    /// Sur téléphone : plus serré, et une croix à la place du second bouton.
    var compact = false
    /// Sa hauteur au moins, hors téléphone.
    var least: CGFloat = 52
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        if compact { phone } else { wide }
    }

    /// À côté du texte tant qu'il garde assez de large ; en très grand texte, le bouton passe dessous.
    private var phone: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 10 * u) {
                icon
                words.frame(minWidth: 110 * u, idealWidth: 110 * u, maxWidth: .infinity, alignment: .leading)
                if let b = banner.primary { KNButton(b.title, kind: .outline, size: .small, padding: 13, action: b.run).fixedSize() }
                cross
            }
            VStack(spacing: 8 * u) {
                HStack(spacing: 10 * u) {
                    icon
                    words.frame(maxWidth: .infinity, alignment: .leading)
                    cross
                }
                if let b = banner.primary { KNButton(b.title, kind: .outline, size: .small, padding: 13, wide: true, action: b.run).padding(.trailing, 8 * u) }
            }
        }
        .padding(EdgeInsets(top: 7 * u, leading: 14 * u, bottom: 7 * u, trailing: 6 * u))
        .frame(minHeight: 62 * u)
        .modifier(BannerGround())
    }

    private var words: some View {
        VStack(alignment: .leading, spacing: 0) {
            KNText(banner.title, .custom(15, weight: 620, leading: 1.3), wrap: .balance)
            if let text = banner.text { KNText(text, .body(14, leading: banner.primary == nil && banner.secondary != nil ? 1.25 : 1.3), color: kn.muted) }
        }
    }

    @ViewBuilder private var cross: some View {
        if let b = banner.secondary {
            KNIconButton(icon: .non, label: b.title, picto: KNIcon.side(for: 14), action: b.run)
                .padding(EdgeInsets(top: 0, leading: -6 * u, bottom: 0, trailing: -2 * u))
        }
    }

    private var wide: some View {
        HStack(spacing: 14 * u) {
            icon
            VStack(alignment: .leading, spacing: 0) {
                KNText(banner.title, .custom(15.5, weight: 620, leading: 1.3))
                if let text = banner.text { KNText(text, .body(14.5, leading: 1.3), color: kn.muted) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            HStack(spacing: 14 * u) {
                if let b = banner.primary { KNButton(b.title, kind: .outline, size: .small, action: b.run).fixedSize() }
                if let b = banner.secondary { KNButton(b.title, kind: .bare, size: .small, action: b.run).fixedSize() }
            }
        }
        .padding(EdgeInsets(top: 5 * u, leading: 16 * u, bottom: 5 * u, trailing: 6 * u))
        .frame(minHeight: least * u)
        .modifier(BannerGround())
    }

    @ViewBuilder private var icon: some View {
        let side = KNIcon.side(for: 17) * u
        switch banner.icon {
        case .update: UpdateChip()
        case .working: Spinner(side: side, color: kn.accent)
        case .done: KNIcon(.ok, side: side, color: kn.ok)
        case .failed: KNIcon(.non, side: side, color: kn.bad)
        case .account: KNIcon(.accounts, side: side, color: kn.accent)
        }
    }
}

/// Le fond d'un bandeau : ses textes n'ont pas l'ombre de ceux posés sur l'image.
struct BannerGround: ViewModifier {
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    func body(content: Content) -> some View {
        content
            .background {
                let r = RoundedRectangle(cornerRadius: 12 * u, style: .circular)
                r.fill(kn.surface.opacity(0.86)).overlay { r.strokeBorder(kn.lineStrong, lineWidth: 1) }
            }
            .environment(\.knTextShadowOff, true)
            .accessibilityElement(children: .contain)
    }
}

/// La petite tuile « mise à jour » : une flèche vers le haut, coin coupé.
private struct UpdateChip: View {
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        KNCutShape(radius: 5 * u, chamfer: 6 * u).fill(kn.fill)
            .overlay(alignment: .topLeading) {
                Path { p in
                    // Deux bords d'un carré de 7, tourné de 45° autour de son centre (10,5 ; 11,5).
                    let c = CGPoint(x: 10.5, y: 11.5), r = 6.0 * 2.0.squareRoot() / 2
                    p.move(to: CGPoint(x: c.x - r, y: c.y))
                    p.addLine(to: CGPoint(x: c.x, y: c.y - r))
                    p.addLine(to: CGPoint(x: c.x + r, y: c.y))
                }
                .applying(CGAffineTransform(scaleX: u, y: u))
                .stroke(kn.onFill, style: StrokeStyle(lineWidth: 2 * u, lineCap: .square, lineJoin: .miter))
            }
            .frame(width: 22 * u, height: 22 * u)
            .accessibilityHidden(true)
    }
}

/// Un picto qui tourne pendant un travail ; immobile en mouvement réduit.
struct Spinner: View {
    let side: CGFloat
    let color: Color
    @Environment(\.accessibilityReduceMotion) private var reduce
    @Environment(\.knFrozen) private var frozen
    var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 30, paused: reduce || frozen != nil)) { t in
            KNIcon(.update, side: side, color: color)
                .rotationEffect(.degrees(reduce ? 0 : frozen.map { $0 / 1600 * 360 } ?? t.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 1.6) / 1.6 * 360))
        }
        .accessibilityHidden(true)
    }
}

// MARK: - Les autres

/// Les autres ordinateurs : autant que la place en montre, les suivants en glissant.
struct TileStrip: View {
    let tiles: [HomeTile]
    var spacing: CGFloat = 6
    /// Entre la vignette et le nom, puis au bout de la tuile.
    var gap: CGFloat = 20
    var trailing: CGFloat = 18
    /// « Vos ordinateurs », sous celui d'un ami : plus grands, l'état dit seulement s'il manque.
    var yours = false
    @Environment(\.knUnit) private var u

    var body: some View {
        ViewThatFits(in: .horizontal) {
            row
            ScrollView(.horizontal, showsIndicators: false) { row.padding(.vertical, 16 * u) }
                .padding(.vertical, -16 * u)
                .mask { LinearGradient(stops: [.init(color: .black, location: 0), .init(color: .black, location: 0.94), .init(color: .clear, location: 1)], startPoint: .leading, endPoint: .trailing).padding(.vertical, -16 * u) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var row: some View {
        HStack(spacing: spacing * u) { ForEach(tiles) { Tile(tile: $0, gap: gap, trailing: trailing, yours: yours) } }.fixedSize()
    }
}

private struct Tile: View {
    let tile: HomeTile
    let gap: CGFloat
    let trailing: CGFloat
    var yours = false
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        KNPressable(action: tile.choose, radius: KN.Radius.panel * u) { s in
            HStack(spacing: gap * u) {
                if let picture = tile.picture {
                    Thumbnail(picture: picture, tint: tile.tint, alive: tile.alive, hover: s.hover, width: yours ? 112 : 96, height: yours ? 63 : 54, stele: tile.kind == .console)
                } else {
                    // Sans dernière image : son bloc, ou sa stèle, prend la place.
                    CrystalBlockImage(shape: tile.kind == .console || tile.kind == .nearbyConsole ? .stele : .block, tint: tile.tint.block, alive: tile.alive, side: 54 * u)
                        .scaleEffect(s.hover ? 1.03 : 1)
                }
                VStack(alignment: .leading, spacing: 2 * u) {
                    KNText(tile.name, .strong(), maxLines: 1)
                    if !yours || tile.dot != .on {
                        HStack(spacing: 7 * u) {
                            KNDot(state: tile.dot, text: 14.5 * u)
                            KNText(tile.state, .body(14.5), color: kn.muted, maxLines: 1)
                        }
                    }
                }
            }
            .padding(EdgeInsets(top: 8 * u, leading: 8 * u, bottom: 8 * u, trailing: trailing * u))
            .background { RoundedRectangle(cornerRadius: KN.Radius.panel * u, style: .circular).fill(s.hover || s.pressed ? kn.surface.opacity(0.7) : .clear) }
        }
        .contextMenu { ForEach(tile.menu) { a in Button(a.title, action: a.run).disabled(!a.enabled) } }
        .accessibilityLabel(Text(verbatim: "\(tile.name), \(tile.state)"))
    }
}

/// La vignette d'un ordinateur : sa dernière image, son bloc posé dans le coin.
struct Thumbnail: View {
    let picture: CGImage
    let tint: KN.Tint
    let alive: Bool
    var hover = false
    var width: CGFloat = 96
    var height: CGFloat = 54
    var radius: CGFloat = 10
    var block: CGFloat = 34
    var overhang: CGFloat = 9
    /// Une console : sa stèle, à la place du bloc.
    var stele = false
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: radius * u, style: .circular)
        KNDimmedPicture(image: picture, dim: alive ? nil : (0.85, 0.5))
        .frame(width: width * u, height: height * u)
        .clipShape(shape)
        .overlay { shape.inset(by: -0.5).stroke(KN.color(0xE3EDF0, 0.1), lineWidth: 1) }
        .knShadow(shape, KN.color(0x05070A, 0.28), blur: 18 * u, y: 6 * u)
        .scaleEffect(hover ? 1.03 : 1)
        .overlay(alignment: .bottomTrailing) {
            CrystalBlockImage(shape: stele ? .stele : .block, tint: tint.block, alive: alive, side: (stele ? 42 : block) * u)
                .shadow(color: KN.color(0x05070A, 0.55), radius: 6.5 * u, y: 2 * u)
                // Par la mise en page, pas par un décalage : elle s'arrondit au pixel.
                .padding(.trailing, (stele ? -4 : -overhang) * u).padding(.bottom, (stele ? -11 : -overhang) * u)
        }
        .accessibilityHidden(true)
    }
}

// MARK: - En-tête et compte

struct Header: View {
    let app: AppModel
    @ObservedObject var accounts: AccountStore
    let version: String?
    let open: Bool
    let openSettings: () -> Void
    /// Sans ordinateur, le compte est déjà le premier bouton de la page.
    var account = true
    /// Une console est choisie : ses comptes, à la place de celui des ordinateurs.
    var consoles: (() -> Void)?
    /// Ouvre la recherche.
    var search: () -> Void = {}
    let toggle: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        HStack(spacing: 2 * u) {
            // L'App Store s'occupe de l'app sur iPhone, iPad et Apple TV.
            #if os(macOS)
            if let version { KNButton(Ecran.link("start.update.versionAvailable", ["v": version]), icon: .update, kind: .bare, tint: kn.accent) { app.updateReady = true } }
            #endif
            if Available.palette { KNButton(Ecran.link("titles.search.ouvrir"), icon: .loupe, kind: .bare, key: "⌘K", action: search).knCommand("search") }
            KNButton(Ecran.link("home.settings"), icon: .reglages, kind: .bare, action: openSettings)
            if let consoles { KNButton(gm("common.accountsAndConsoles"), icon: .pad, kind: .bare, action: consoles) } else if account {
                KNButton(name, icon: .accounts, kind: .bare) { accounts.accounts.isEmpty ? app.journey.signIn() : toggle() }
                    .disabled(accounts.signingIn)
                    .knCommand("account")
            }
        }
        .fixedSize()
        .padding(.top, 42 * u)
        .padding(.trailing, 28 * u)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing)
    }

    private var name: String {
        if accounts.signingIn { return Ecran.link("start.account.signingIn") }
        return accounts.accounts.isEmpty ? accounts.signInTitle : AccountText.buttonName(accounts.accounts)
    }
}

struct AccountMenu: View {
    let app: AppModel
    @ObservedObject var accounts: AccountStore
    let close: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        VStack(spacing: 0) {
            #if os(iOS)
            if accounts.accounts.isEmpty {
                KNMenuRow(accounts.signInTitle, icon: .accounts) { act { accounts.signInMain() } }
                KNMenuRow(Ecran.link("start.account.createAnAccount"), icon: .plus) { act { app.welcome.createAccount() } }
            }
            #endif
            ForEach(Array(accounts.accounts.enumerated()), id: \.element.key) { i, account in
                VStack(alignment: .leading, spacing: 0) {
                    KNText(account.displayName, .strong(), maxLines: 1)
                    if !account.email.isEmpty, account.email != account.displayName { KNText(account.email, .body(14.5), color: kn.muted, maxLines: 1) }
                }
                .padding(EdgeInsets(top: 10 * u, leading: 14 * u, bottom: 12 * u, trailing: 14 * u))
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.bottom, 1)
                .overlay(alignment: .bottom) { Rectangle().fill(kn.line).frame(height: 1) }
                .padding(.top, i > 0 ? 6 * u : 0)
                .padding(.bottom, 4 * u)
                .knItem()
                KNMenuRow(Ecran.link("home.accountMenu.manage"), icon: .reglages) { act { app.perform(.manageAccount(account.key)) } }
                KNMenuRow(Ecran.link("home.accountMenu.switch"), icon: .accounts) { act { app.perform(.switchAccount(account.key)) } }
                KNMenuRow(Ecran.link("home.accountMenu.signOut"), icon: .retour) { act { app.perform(.signOutAccount(account.key)) } }
            }
        }
        .padding(6 * u)
        .frame(width: 270 * u)
        .knPanel()
        .accessibilityElement(children: .contain)
    }

    private func act(_ body: @escaping () -> Void) {
        close()
        body()
    }
}

/// Sans compte : la carte du compte, au bout de la rangée.
struct AccountInvite: View {
    @ObservedObject var welcome: WelcomeStore
    @ObservedObject var accounts: AccountStore
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private func signIn() {
        #if os(macOS)
        AppModel.shared.journey.signIn()
        #elseif os(iOS)
        // Se connecter, ou créer un compte : le menu du haut propose les deux.
        AppModel.shared?.menu = .account
        #else
        AppModel.shared?.journey.signIn()
        #endif
    }

    var body: some View {
        let r = RoundedRectangle(cornerRadius: 12 * u, style: .circular)
        HStack(spacing: 0) {
            KNPressable(action: signIn, radius: 12 * u) { _ in
                HStack(spacing: 14 * u) {
                    KNIcon(.accounts, side: KNIcon.side(for: 19) * u, color: kn.accent)
                    VStack(alignment: .leading, spacing: 0) {
                        KNText(Ecran.link("start.accountHint.findYourComputersEverywhere"), .strong(15.5), maxLines: 1)
                        KNText(Ecran.link("start.accountHint.onAllYourDevicesEven"), .body(14.5), color: kn.muted, maxLines: 1)
                    }
                }
                .padding(EdgeInsets(top: 8 * u, leading: 18 * u, bottom: 8 * u, trailing: 4 * u))
                .frame(minHeight: 62 * u)
            }
            .disabled(accounts.signingIn)
            .accessibilityLabel(Text(verbatim: Ecran.link("start.accountHint.findYourComputersEverywhere")))
            KNIconButton(icon: .non, label: Ecran.link(welcome.cardCloseIsFinal ? "start.accountHint.dontShowAgain" : "start.common.close"), picto: KNIcon.side(for: 14)) { welcome.closeCard() }
        }
        .background { r.fill(kn.surface.opacity(0.8)).overlay { r.strokeBorder(kn.accent.opacity(0.55), lineWidth: 1) } }
    }
}

// MARK: - Sans aucun ordinateur

#if os(macOS)
struct EmptyHome: View {
    let app: AppModel
    let found: FoundComputers.Item?
    let layout: HomeLayout
    @Environment(\.listGate) private var gate
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        JourneyColumn(layout: layout) {
            if let found {
                ComputerName(Ecran.link("start.emptyHome.isNearby", ["n": found.name]), size: 44, width: 650, leading: 1.04, tracking: -0.028)
                Lead(Ecran.link("start.emptyHome.kybernowStationIsInstalledOn"), color: kn.textSecond)
                HStack(spacing: 10 * u) {
                    KNButton(Ecran.link("start.emptyHome.add", ["n": found.name]), kind: .primary, size: .large) { gate.run { app.add(link: found.candidate) } }.keyboardShortcut(.defaultAction)
                        // Un autre ordinateur trouvé : un autre bouton, l'appui commencé ne le vise pas.
                        .id(found.id)
                    KNButton(Ecran.link("home.join"), size: .large) { gate.run { app.join() } }
                }
                .padding(.top, 28 * u)
                Separated(text: nil) {
                    OptionRow(icon: .accounts, title: app.accounts.signInTitle, text: Ecran.link("start.add.yourComputersArriveByThemselves")) { gate.run { app.journey.signIn() } }
                }
            } else {
                ComputerName(Ecran.link("start.emptyHome.findYourComputers"), size: 44, width: 651, leading: 1.04, tracking: -0.028)
                Lead(Ecran.link("start.emptyHome.withAKybernowAccountYour"), color: kn.textSecond)
                HStack(spacing: 10 * u) {
                    KNButton(app.accounts.signInTitle, kind: .primary, size: .large) { gate.run { app.journey.signIn() } }.keyboardShortcut(.defaultAction).disabled(app.accounts.signingIn)
                    KNButton(Ecran.link("start.account.createAnAccount"), size: .large) { gate.run { app.welcome.createAccount() } }
                }
                .padding(.top, 28 * u)
                Separated(text: Ecran.link("start.emptyHome.orWithoutAnAccount")) {
                    HStack(spacing: 8 * u) {
                        OptionRow(icon: .plus, paired: true, title: Ecran.link("start.emptyHome.addAComputer"), text: Ecran.link("start.emptyHome.searchingThisNetwork"), waiting: true) { gate.run { app.add() } }
                        OptionRow(icon: .code, paired: true, title: Ecran.link("start.emptyHome.joinWithACode"), text: Ecran.link("start.add.someoneIsSharingOrLending")) { gate.run { app.join() } }
                    }
                    .fixedSize(horizontal: false, vertical: true)
                }
            }
        }
    }
}
#endif

/// La colonne des parcours : centrée en hauteur, à côté du bloc.
struct JourneyColumn<Content: View>: View {
    let layout: HomeLayout
    @ViewBuilder let content: () -> Content
    @Environment(\.knUnit) private var u
    var body: some View {
        let p = layout.point(layout.column.x, 64)
        VStack(alignment: .leading, spacing: 0) { content() }
            .frame(width: layout.column.width * u, alignment: .leading)
            .frame(height: (800 - 64 - 24) * u, alignment: .center)
            .padding(.leading, p.x)
            .padding(.top, p.y)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
}

/// La phrase sous un grand titre.
struct Lead: View {
    let text: String
    let color: Color?
    @Environment(\.knUnit) private var u
    init(_ text: String, color: Color? = nil) {
        self.text = text
        self.color = color
    }
    /// 56 caractères de large au plus (`max-width: 56ch` : 56 fois le zéro).
    static let width: CGFloat = 56 * KNText.width("0", .body(17.5))
    var body: some View {
        KNText(text, .body(17.5), color: color)
            .frame(maxWidth: Self.width * u, alignment: .leading)
            .padding(.top, 14 * u)
    }
}

/// Un trait fin, puis d'autres façons de faire.
struct Separated<Content: View>: View {
    let text: String?
    @ViewBuilder let content: () -> Content
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Rectangle().fill(kn.line).frame(height: 1)
            if let text { KNText(text, .body(15), color: kn.muted).padding(.top, 20 * u).padding(.bottom, 10 * u) } else { Color.clear.frame(height: 20 * u) }
            content()
        }
        .padding(.top, 28 * u)
    }
}

/// Une ligne à choisir : un picto, un titre, une phrase, une flèche.
struct OptionRow: View {
    let icon: KN.Icon
    /// À côté d'une autre : les deux ont la même hauteur.
    var paired = false
    let title: String
    let text: String
    var waiting = false
    /// Au téléphone : plus bas, plus serré.
    var low = false
    /// Au téléphone couché : le nom seul ; la phrase reste au lecteur d'écran.
    var terse = false
    var trailing: KN.Icon = .suite
    let action: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        KNPressable(action: action, radius: 12 * u) { s in
            HStack(spacing: 16 * u) {
                KNIcon(icon, side: KNIcon.side(for: 19) * u, color: kn.accent)
                VStack(alignment: .leading, spacing: 2 * u) {
                    KNText(title, .custom(16.5, weight: 620, leading: 1.25))
                    if !terse { HStack(spacing: 8 * u) {
                        if waiting { KNDot(state: .waiting, text: 14.5 * u) }
                        KNText(text, .body(14.5, leading: 1.3), color: kn.muted, wrap: .plain)
                    } }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                KNIcon(trailing, side: KNIcon.side(for: 13) * u, color: kn.muted)
            }
            .padding(EdgeInsets(top: (terse ? 4 : low ? 6 : 8) * u, leading: (terse ? 12 : low ? 14 : 16) * u, bottom: (terse ? 4 : low ? 6 : 8) * u, trailing: (low ? 14 : 18) * u))
            .frame(maxWidth: .infinity, minHeight: (terse ? 52 : low ? 60 : 68) * u, maxHeight: paired ? .infinity : nil)
            .background {
                let r = RoundedRectangle(cornerRadius: 12 * u, style: .circular)
                r.fill(s.hover || s.pressed ? kn.relief : kn.surface.opacity(0.62)).overlay { r.strokeBorder(s.hover ? kn.lineStrong : kn.line, lineWidth: 1) }
            }
        }
        .accessibilityLabel(Text(verbatim: title))
        .accessibilityHint(Text(verbatim: text))
    }
}

// MARK: - Trouvés sur le réseau

/// Les ordinateurs annoncés sur le réseau dont l'adresse a été obtenue : une
/// Station répond vraiment derrière. Une annonce périmée (Station arrêtée sans
/// la retirer, gardée jusqu'à 75 min) ne se résout pas : on la tait.
@MainActor
final class FoundComputers: ObservableObject {
    struct Item: Identifiable {
        let id: String
        let name: String
        let candidate: Candidate
        let fingerprint: String?
    }
    @Published private var resolved: [Item] = []
    #if DEBUG
    /// Vitrine : ce qui se trouve sur le réseau.
    static var demo: [Item]?
    private var items: [Item] { get { Self.demo ?? resolved } set { resolved = newValue } }
    #else
    private var items: [Item] { get { resolved } set { resolved = newValue } }
    #endif

    func resolve(_ found: [Discovery.Found]) async {
        items.removeAll { i in !found.contains { $0.id == i.id } }
        for f in found where !items.contains(where: { $0.id == f.id }) {
            if let c = await Discovery.resolve(f), !Task.isCancelled { items.append(Item(id: f.id, name: f.name, candidate: c, fingerprint: f.fingerprint)) }
        }
    }

    var all: [Item] { items }
    /// Ceux de ce réseau que l'on a déjà.
    func known(_ store: HostStore) -> [Host] {
        let new = Set(newcomers(store).map(\.id))
        return items.filter { !new.contains($0.id) }.compactMap { i in
            store.hosts.first { Fingerprint.same($0.consoleFingerprint, i.fingerprint) || ($0.address == i.candidate.address && $0.consolePort == i.candidate.port) }
        }
    }

    /// Ceux qui ne sont pas encore ajoutés.
    func newcomers(_ store: HostStore) -> [Item] {
        items.filter { i in
            !store.hosts.contains { Fingerprint.same($0.consoleFingerprint, i.fingerprint) || ($0.address == i.candidate.address && $0.consolePort == i.candidate.port) }
        }
    }
}
