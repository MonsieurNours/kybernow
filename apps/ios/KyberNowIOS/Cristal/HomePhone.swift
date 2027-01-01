// L'accueil au téléphone (maquette : scène `phone`) : le bloc en haut, que l'on
// fait glisser pour passer d'un ordinateur à l'autre ; son nom, son état ; ses
// jeux et ses apps ; en bas, à portée de pouce, le profil et « Se connecter ».
// Couché, le bloc passe à gauche (`bienvenue.couche`).

import KyberKit
import SwiftUI

struct HomePhone: View {
    let board: HomeBoard
    let app: AppModel
    @ObservedObject var titles: TitleStore
    let layout: TouchLayout
    let stage: StageDirector
    /// La hauteur de la page et de ses boutons ; ils quittent la page quand elle doit défiler.
    @State private var tall: CGFloat = 0
    @State private var buttons: CGFloat = 0
    @State private var pinned = false
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        if let hero = board.hero.map(board.phone) {
            let zone = PhoneZone(hero: hero, shelf: board.shelf, loin: loin(hero), banner: hero.banner != nil || invite != nil)
            GeometryReader { geo in
                let low = max(24 * u, layout.insets.bottom - 10 * u), foot = buttons + 2 * u + low
                // La page ne tient pas : elle défile avec le profil, et ses boutons restent à l'écran, entiers.
                let over = buttons > 1 && tall + (pinned ? foot : 0) > geo.size.height + 1
                VStack(spacing: 11 * u) {
                ScrollView(.vertical) {
                    PhoneStack(viewport: geo.size.height, u: u, zone: zone, top: layout.origin.y + 48 * u, bottom: low, pinned: pinned ? buttons : nil) {
                        PhoneTop(app: app, accounts: app.accounts).layoutValue(key: PhonePart.self, value: .top)
                        SwipeZone(board: board, app: app, zone: zone, stage: stage).layoutValue(key: PhonePart.self, value: .zone)
                        if board.items.count > 1 { Dots(count: board.items.count, index: board.index).layoutValue(key: PhonePart.self, value: .dots) }
                        PhoneText(hero: hero, loin: loin(hero)).id(hero.id).layoutValue(key: PhonePart.self, value: .text)
                        if let banner = hero.banner ?? invite { BannerSlot(banner: banner, invite: hero.banner == nil).layoutValue(key: PhonePart.self, value: .banner) }
                        if let host = board.host, let shelf = board.shelf, !hero.isSilent {
                            PhoneTitles(host: host, shelf: shelf, titles: titles, off: board.off, app: app).onChange(of: host.id, initial: true) { _, id in titles.settles(id) }.layoutValue(key: PhonePart.self, value: .titles)
                        }
                        if !pinned { actions(hero).layoutValue(key: PhonePart.self, value: .actions) } else if hero.profile != nil || hero.players.count > 1 {
                            PhoneActions(hero: hero, buttons: false).layoutValue(key: PhonePart.self, value: .actions)
                        }
                        PhoneBar(app: app).layoutValue(key: PhonePart.self, value: .bar)
                    }
                    .frame(width: layout.width)
                    .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { tall = $0 }
                    .frame(maxWidth: .infinity)
                }
                .scrollBounceBehavior(.basedOnSize)
                .knPlainEdges()
                .modifier(ScrollHint(on: pinned))
                if pinned { actions(hero).frame(width: layout.width - 40 * u).padding(.bottom, max(12 * u, layout.insets.bottom)) }
                }
                .onChange(of: over) { _, on in pinned = on }
            }
        }
    }

    private func actions(_ hero: HomeHero) -> some View {
        PhoneActions(hero: hero, choices: !pinned).onGeometryChange(for: CGFloat.self) { $0.size.height } action: { buttons = $0 }
    }

    /// Sous l'état : le chemin de la connexion, ou ce que dit l'ordinateur éteint.
    private func loin(_ hero: HomeHero) -> String? {
        if board.away, hero.banner == nil { return "\(Ecran.link("phone.home.away")).\n\(Ecran.link("phone.home.awayHelp"))" }
        if board.shelf.map({ if case .titles = $0 { true } else { false } }) == true, let host = board.host {
            if !app.titles.opens(host.id) { return Ecran.link("titles.inviteT", ["personne": host.name]) }
            if board.off, hero.detail.isPlain, app.titles.planned?.host != host.id { return Ecran.link("titles.eteint") }
        }
        guard case let .line(text) = hero.detail else { return nil }
        // Chez soi, l'écran demandé n'est pas dit : la page n'a que ce qui sert.
        if let host = board.host, !board.off, text == HomeScreen.line(for: host, info: app.store.status[host.id]?.info) { return nil }
        return text
    }

    /// Sans compte : la carte du compte prend la place du bandeau.
    private var invite: HomeBanner? {
        guard app.welcome.cardVisible, board.host != nil else { return nil }
        return HomeBanner(icon: .account, title: Ecran.link("start.accountHint.findItAwayFromHome"), text: app.accounts.signInTitle,
                          primary: .init(id: "account", title: app.accounts.signInTitle) { app.present(.account) },
                          secondary: .init(id: "close", title: Ecran.link(app.welcome.cardCloseIsFinal ? "start.accountHint.dontShowAgain" : "start.common.later")) { app.welcome.closeCard() })
    }
}

extension HomeBoard {
    /// Au téléphone, le profil et « Votre ordinateur » restent à leur place pendant un réveil.
    func phone(_ hero: HomeHero) -> HomeHero {
        // « Hors de chez vous » se lit dessous, avec le chemin : l'état reste « En ligne ».
        if away, hero.banner == nil, hero.dot == .on, hero.detail.isPlain, hero.state == Ecran.link("home.states.away") { return hero.saying(Ecran.link("home.states.online")) }
        guard let host, off else { return hero }
        var h = hero
        h.profile = .init(selection: host.settings.profile) { app.apply($0, to: host) }
        if h.isSilent, let i = h.actions.firstIndex(where: { $0.kind == .plain }) {
            h.actions[i] = HomeAction(id: "settings", title: Ecran.link("home.computer")) { app.openSettings(host) }
        }
        return h
    }
}

extension HomeHero {
    var isSilent: Bool { if case let .silent(_, checks) = detail { !checks.isEmpty } else { false } }
}

// MARK: - La mise en page

/// Les cotes de la page selon ce qu'elle montre ; le bloc suit sa zone.
struct PhoneZone: Equatable {
    /// Hauteur de la zone, place du bloc dedans, ce qui suit, en points des maquettes depuis le haut de la zone.
    let height, center, side, neighbour, dots, text, titles: CGFloat

    init(hero: HomeHero, shelf: TitleStore.Shelf?, loin: String?, banner: Bool) {
        if banner, shelf != nil {
            (height, center, side, neighbour, dots, text, titles) = (180, 83, 132, 44, 164, 182, 180)
        } else if shelf == nil, !hero.isSilent {
            (height, center, side, neighbour, dots, text, titles) = (300, 144, 248, 98, 304, 336, 108)
        } else if loin == nil, hero.detail.isPlain {
            // Chez soi, rien sous l'état : les titres remontent, le bloc aussi.
            (height, center, side, neighbour, dots, text, titles) = (232, 109, 180, 66, 230, 250, 88)
        } else {
            (height, center, side, neighbour, dots, text, titles) = (232, 112, 196, 66, 230, 250, 108)
        }
    }

    private init(lent: Void) { (height, center, side, neighbour, dots, text, titles) = (288, 148, 228, 98, 283, 304, 0) }
    /// Un ordinateur prêté.
    static let lent = PhoneZone(lent: ())

    /// Le bloc quand la zone mesure `h` : il rapetisse avec elle.
    func block(in r: CGRect, u: CGFloat) -> CrystalBlock.Place {
        let k = min(1, r.height / (height * u))
        return .init(x: r.midX, y: r.minY + center * u * k, side: side * u * k)
    }
}

extension HomeHero.Detail {
    var isPlain: Bool { switch self { case .line, .none: true; default: false } }
}

private enum PhonePart: LayoutValueKey {
    case top, zone, dots, text, banner, titles, actions, bar
    static let defaultValue = PhonePart.top
}

/// Tout à sa place des maquettes tant que l'écran le permet. Plus court, la zone
/// du bloc rend sa hauteur la première ; ensuite seulement, la page défile.
private struct PhoneStack: Layout {
    let viewport: CGFloat
    let u: CGFloat
    let zone: PhoneZone
    let top: CGFloat
    let bottom: CGFloat
    /// La hauteur des boutons, posés sous la page qui défile ; nil : ils sont dedans.
    let pinned: CGFloat?

    private struct Plan { var frames: [Int: CGRect] = [:]; var height: CGFloat = 0 }

    private func plan(_ s: Subviews, _ width: CGFloat) -> Plan {
        var at: [PhonePart: Int] = [:]
        for i in s.indices { at[s[i][PhonePart.self]] = i }
        func height(_ p: PhonePart, _ w: CGFloat) -> CGFloat { at[p].map { s[$0].sizeThatFits(ProposedViewSize(width: w, height: nil)).height } ?? 0 }
        let side = 20 * u, inner = width - 2 * side
        let text = height(.text, inner), banner = height(.banner, inner), titles = height(.titles, width)
        let choices = height(.actions, inner), part = pinned == nil || at[.actions] == nil ? 0 : choices + 11 * u
        let actions = pinned.map { $0 + (part > 0 ? choices + 10 * u : 0) } ?? choices, bar = height(.bar, width - 20 * u)

        /// La page pour une zone de cette hauteur : le bas de ce qui suit le bloc.
        func body(_ z: CGFloat) -> (text: CGFloat, banner: CGFloat, titles: CGFloat, end: CGFloat) {
            let zoneTop = top + 40 * u, shift = z - zone.height * u
            let t = zoneTop + zone.text * u + shift
            let b = at[.banner] == nil ? t : max(t + 102 * u, t + text + 8 * u)
            var end = at[.banner] == nil ? t + text : b + banner
            var h = t + zone.titles * u
            if at[.banner] != nil { h = max(h, b + banner - 10 * u) } else { h = max(h, t + text - 4 * u) }
            if at[.titles] != nil { end = h + titles }
            return (t, b, h, end)
        }
        let foot = actions + 11 * u + bar + bottom, gap = 4 * u
        var z = zone.height * u
        let over = body(z).end + gap + foot - viewport
        if over > 0 { z = max(z - over, min(z, 118 * u)) }
        let y = body(z), total = pinned == nil ? max(viewport, y.end + gap + foot) : y.end + gap + part + bar + 8 * u, end = pinned == nil ? bottom : 8 * u

        var p = Plan(height: total)
        func put(_ part: PhonePart, _ r: CGRect) { if let i = at[part] { p.frames[i] = r } }
        put(.top, CGRect(x: 12 * u, y: top, width: width - 24 * u, height: 44 * u))
        put(.zone, CGRect(x: 0, y: top + 40 * u, width: width, height: z))
        put(.dots, CGRect(x: 0, y: top + 40 * u + zone.dots * u + z - zone.height * u, width: width, height: 7 * u))
        put(.text, CGRect(x: side, y: y.text, width: inner, height: text))
        put(.banner, CGRect(x: side, y: y.banner, width: inner, height: banner))
        put(.titles, CGRect(x: 0, y: y.titles, width: width, height: titles))
        put(.bar, CGRect(x: 10 * u, y: total - end - bar, width: width - 20 * u, height: bar))
        put(.actions, CGRect(x: side, y: total - end - bar - 11 * u - choices, width: inner, height: choices))
        return p
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let w = proposal.width ?? 390 * u
        return CGSize(width: w, height: plan(subviews, w).height)
    }

    func placeSubviews(in b: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for (i, r) in plan(subviews, b.width).frames {
            subviews[i].place(at: CGPoint(x: b.minX + r.minX, y: b.minY + r.minY), proposal: ProposedViewSize(r.size))
        }
    }
}

// MARK: - Le haut et le bas

/// Un bouton rond, un picto seul.
struct RoundButton: View {
    let icon: KN.Icon
    let label: String
    let action: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        KNPressable(action: action, radius: 22 * u, name: label) { s in
            KNIcon(icon, side: KNIcon.side(for: 17) * u, color: kn.textSecond)
                .frame(width: 44 * u, height: 44 * u)
                .background { Circle().fill(s.hover || s.pressed ? kn.relief : .clear) }
        }
        .accessibilityLabel(Text(verbatim: label))
    }
}

struct PhoneTop: View {
    let app: AppModel
    @ObservedObject var accounts: AccountStore
    var body: some View {
        HStack {
            RoundButton(icon: .accounts, label: accounts.accounts.isEmpty ? accounts.signInTitle : AccountText.menuAccount(AccountText.names(accounts.accounts))) {
                app.present(.account)
            }
            .disabled(accounts.signingIn)
            Spacer()
            RoundButton(icon: .reglages, label: Ecran.link("home.settings")) { app.openSettings() }
        }
    }
}

/// Ajouter, rejoindre, scanner : au ras du pouce.
struct PhoneBar: View {
    let app: AppModel
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        VStack(spacing: 4 * u) {
            Rectangle().fill(kn.line).frame(height: 1)
            // En très grand texte, deux par rangée : aucun mot n'est coupé.
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 0), count: u > 1.45 ? 2 : Available.extraDisplay ? 4 : 3), spacing: 0) {
                item(.plus, Ecran.link("tel.add"), Ecran.link("home.add")) { app.add() }
                item(.code, Ecran.link("tel.join"), Ecran.link("home.join")) { app.join() }
                item(.scan, Ecran.link("tel.scan"), Ecran.link("phone.home.scan")) { app.scan() }
                if !app.near.computers.isEmpty { item(.ecranplus, Ecran.link("titles.useAsDisplay.court"), Ecran.link("titles.useAsDisplay.menu")) { app.near.offering = true } }
            }
        }
    }

    private func item(_ icon: KN.Icon, _ short: String, _ full: String, _ run: @escaping () -> Void) -> some View {
        KNPressable(action: run, radius: 9 * u, name: full) { s in
            VStack(spacing: 3 * u) {
                KNIcon(icon, side: KNIcon.side(for: 16) * u, color: kn.textSecond)
                KNText(short, .body(14, weight: 550), color: kn.textSecond, maxLines: 1)
            }
            .frame(maxWidth: .infinity, minHeight: 50 * u)
            .opacity(s.pressed ? 0.6 : 1)
        }
        .accessibilityLabel(Text(verbatim: full))
    }
}

// MARK: - Le bloc et ses voisins

private struct Dots: View {
    let count: Int
    let index: Int
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.accessibilityReduceMotion) private var reduce
    var body: some View {
        HStack(spacing: 8 * u) {
            ForEach(0 ..< count, id: \.self) { i in
                RoundedRectangle(cornerRadius: 2 * u, style: .circular)
                    .fill(i == index ? kn.text : kn.lineStrong)
                    .frame(width: (i == index ? 18 : 7) * u, height: 7 * u)
            }
        }
        .frame(maxWidth: .infinity)
        .animation(reduce ? nil : .easeOut(duration: 0.2), value: index)
        .accessibilityHidden(true)
    }
}

/// La page d'un ordinateur prêté : le même geste, le bloc à sa place.
struct PhoneSwipe: View {
    let board: HomeBoard
    let app: AppModel
    let stage: StageDirector
    let top, height: CGFloat
    @Environment(\.knUnit) private var u
    var body: some View {
        ZStack(alignment: .topLeading) {
            SwipeZone(board: board, app: app, zone: .lent, stage: stage).frame(height: height)
            if board.items.count > 1 { Dots(count: board.items.count, index: board.index).padding(.top, height - 5 * u) }
        }
        .padding(.top, top)
    }
}

/// La place du bloc : il suit le doigt, et au-delà de 64 points on passe au voisin.
private struct SwipeZone: View {
    let board: HomeBoard
    let app: AppModel
    let zone: PhoneZone
    let stage: StageDirector
    @State private var frame: CGRect = .zero
    @Environment(\.knUnit) private var u
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        Color.clear
            .contentShape(Rectangle())
            // Au lecteur d'écran, le bloc se balaie d'un ordinateur à l'autre et porte les actions de l'appui long.
            .accessibilityElement()
            .accessibilityLabel(Text(verbatim: Ecran.link("tel.swipe")))
            .accessibilityValue(Text(verbatim: board.current.map { board.tileLook($0).name } ?? ""))
            .accessibilityAdjustableAction { d in go(d == .increment ? 1 : -1) }
            .accessibilityActions { if let item = board.current { ForEach(board.menu(item)) { a in if a.enabled { Button(a.title, action: a.run) } } } }
            .overlay(alignment: .topLeading) { neighbour(-1) }
            .overlay(alignment: .topTrailing) { neighbour(1) }
            .clipped()
            .onGeometryChange(for: CGRect.self) { $0.frame(in: .named(KNStage.space)) } action: { r in
                frame = r
                stage.homePlace(zone.block(in: r, u: u))
            }
            .onChange(of: zone) { _, z in stage.homePlace(z.block(in: frame, u: u), moving: true) }
            .gesture(drag)
            // L'appui long sur le bloc : se connecter, regarder, régler, retirer.
            .contextMenu { if let item = board.current { ForEach(board.menu(item)) { a in Button(a.title, role: a.id == "remove" ? .destructive : nil, action: a.run).disabled(!a.enabled) } } }
    }

    @ViewBuilder private func neighbour(_ step: Int) -> some View {
        let i = board.index + step
        if board.items.indices.contains(i) {
            let t = board.tileLook(board.items[i])
            KNPressable(action: { go(step) }, name: "(voisin)") { _ in
                CrystalBlockImage(shape: t.stele ? .stele : .block, tint: t.tint.block, alive: t.alive, side: 92 * u).opacity(0.62)
                    .frame(width: 92 * u)
            }
            .offset(x: CGFloat(step) * 46 * u, y: zone.neighbour * u * min(1, frame.height / max(1, zone.height * u)))
            .accessibilityLabel(Text(verbatim: "\(Ecran.link(step < 0 ? "tel.prev" : "tel.next")), \(t.name)"))
        }
    }

    private var drag: some Gesture {
        DragGesture(minimumDistance: 6, coordinateSpace: .local)
            .onChanged { g in
                let dx = g.translation.width
                guard abs(dx) > abs(g.translation.height) else { return }
                let edge = dx > 0 && board.index == 0 || dx < 0 && board.index == board.items.count - 1
                let d = dx * (edge ? 0.3 : 1)
                var p = zone.block(in: frame, u: u)
                p.x += d
                stage.driver.block.setPlace(p)
                stage.driver.block.lean(x: min(12, max(-12, -d / u / 14)) / 9, y: 0, now: true)
            }
            .onEnded { g in
                stage.driver.block.lean(x: 0, y: 0)
                let d = g.translation.width
                if abs(d) > 64 * u, abs(d) > abs(g.translation.height), board.items.indices.contains(board.index + (d < 0 ? 1 : -1)) {
                    go(d < 0 ? 1 : -1)
                } else {
                    stage.driver.block.move(to: zone.block(in: frame, u: u), ms: 300)
                }
            }
    }

    private func go(_ step: Int) {
        let i = board.index + step
        guard board.items.indices.contains(i) else { return }
        // Le suivant arrive du côté où l'on va, un peu plus bas et plus petit.
        if !reduce {
            let p = zone.block(in: frame, u: u)
            stage.entry = .init(x: p.x + CGFloat(step) * 230 * u, y: p.y + 30 * u, side: p.side * 0.62)
        }
        app.choose(board.items[i].id)
    }
}

extension HomeBoard {
    func tileLook(_ item: Item) -> (name: String, tint: KN.Tint, alive: Bool, stele: Bool) {
        switch item {
        case let .computer(h): (h.name, h.crystal, app.store.status[h.id]?.online != false, false)
        case let .borrowed(c): (c.title, .spectre, app.borrowed.states[c.id] != .offline, false)
        case let .console(c): (c.name, .rubis, app.playstation.status(c).online != false, true)
        case let .nearby(n): (n.name, .spectre, false, false)
        case let .nearbyConsole(f): (f.name, .rubis, false, true)
        }
    }
}

// MARK: - Le nom et l'état

struct PhoneText: View {
    let hero: HomeHero
    let loin: String?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.knFrozen) private var frozen
    @Environment(\.accessibilityReduceMotion) private var reduce
    @State private var arrived = false

    var body: some View {
        VStack(spacing: 0) {
            CenteredName(name: hero.name, size: 30).modifier(Rising(index: 0, arrived: arrived))
            state.padding(.top, 7 * u).modifier(Rising(index: 1, arrived: arrived))
            detail.modifier(Rising(index: 2, arrived: arrived))
        }
        .frame(maxWidth: .infinity)
        .environment(\.knArrives, !reduce && frozen == nil)
        .onAppear { arrived = true }
    }

    private var state: some View {
        ViewThatFits(in: .horizontal) {
            line(system: true)
            line(system: false)
            KNText(hero.state, .body(16, weight: 600), wrap: .balance, align: .center)
        }
        .accessibilityElement(children: .combine)
    }

    private func line(system: Bool) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 9 * u) {
            KNDot(state: hero.dot, text: 16 * u).alignmentGuide(.firstTextBaseline) { $0[.bottom] }
            KNText(hero.state, .body(16, weight: 600), maxLines: 1).layoutPriority(1)
            if system, let s = hero.system { KNText(s, .body(), color: kn.muted, maxLines: 1).fixedSize() }
        }
    }

    @ViewBuilder private var detail: some View {
        switch hero.detail {
        case .line, .none:
            if let loin { KNText(loin, .body(15, leading: 1.35), color: kn.muted, wrap: .balance, align: .center).padding(.top, 3 * u) }
        case let .problem(text):
            KNPressable(action: { hero.fixProblem?() }) { _ in KNText(text, .body(15, weight: 550, leading: 1.35), color: kn.warn, wrap: .balance, align: .center) }
                .padding(.top, 3 * u)
                .accessibilityLabel(Text(verbatim: text))
        case let .asked(who, wait):
            VStack(spacing: 0) {
                KNText(who, .custom(15, weight: 620, leading: 1.4), wrap: .balance, align: .center)
                KNText(wait, .body(15, leading: 1.4), color: kn.muted, wrap: .balance, align: .center)
            }
            .padding(.top, 8 * u)
            .accessibilityElement(children: .combine)
        case let .silent(text, checks):
            VStack(spacing: 14 * u) {
                KNText(text, .body(15, leading: 1.4), wrap: .plain, align: .center)
                if !checks.isEmpty { SilentChecks(items: checks) }
            }
            .padding(.top, 8 * u)
        }
    }
}

/// « À vérifier », dans un cadre : lisible sur n'importe quelle image.
private struct SilentChecks: View {
    let items: [String]
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        VStack(alignment: .leading, spacing: 9 * u) {
            ForEach(items, id: \.self) { item in
                KNText(item, .body(15, leading: 1.4), color: kn.textSecond, wrap: .plain)
                    .padding(.leading, 20 * u)
                    .overlay(alignment: .topLeading) {
                        // 9 points et son trait de 1,5 autour, comme le bord d'un pseudo-élément.
                        RoundedRectangle(cornerRadius: 2 * u, style: .circular).strokeBorder(kn.muted, lineWidth: 1.5 * u)
                            .frame(width: 12 * u, height: 12 * u)
                            .offset(x: u, y: 6.3 * u)
                    }
            }
        }
        .padding(EdgeInsets(top: 16 * u, leading: 18 * u, bottom: 16 * u, trailing: 18 * u))
        .frame(maxWidth: .infinity, alignment: .leading)
        .modifier(FaintCard(opacity: 0.52))
    }
}

/// Un cadre à peine posé sur l'image.
struct FaintCard: ViewModifier {
    var opacity: Double = 0.46
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    func body(content: Content) -> some View {
        content.background {
            let r = RoundedRectangle(cornerRadius: 14 * u, style: .circular)
            r.fill(kn.background.opacity(opacity)).overlay { r.strokeBorder(kn.line, lineWidth: 1) }
        }
    }
}

/// Un nom centré, deux lignes au plus ; un mot trop long fait baisser la taille.
struct CenteredName: View {
    let name: String
    let size: CGFloat
    var leading: CGFloat = 1.06
    var tracking: CGFloat = -0.028
    @State private var width: CGFloat = 0
    @Environment(\.knUnit) private var u
    var body: some View {
        let style = KNStyle.title(size, leading: leading, tracking: tracking)
        let longest = name.split(separator: " ").map { KNText.width(String($0), style) }.max() ?? 0
        let room = width / u
        let fitted = room > 0 && longest > room ? KNStyle.title((size * room / longest).rounded(.down), leading: leading, tracking: tracking) : style
        KNText(name, fitted, wrap: .balance, maxLines: 2, align: .center)
            .frame(maxWidth: .infinity)
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
            .accessibilityAddTraits(.isHeader)
    }
}

// MARK: - Le bandeau

struct BannerSlot: View {
    let banner: HomeBanner
    let invite: Bool
    var body: some View {
        if invite || banner.icon == .account { AccountBanner(banner: banner) } else { BannerView(banner: banner, compact: true) }
    }
}

/// Le compte, proposé : tout le bandeau mène à la connexion, la croix le range.
private struct AccountBanner: View {
    let banner: HomeBanner
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        HStack(spacing: 10 * u) {
            KNPressable(action: { banner.primary?.run() }) { _ in
                HStack(spacing: 13 * u) {
                    KNIcon(.accounts, side: KNIcon.side(for: 18) * u, color: kn.accent)
                    VStack(alignment: .leading, spacing: 0) {
                        KNText(banner.title, .custom(15, weight: 620, leading: 1.3), wrap: .balance)
                        KNText(banner.primary?.title ?? "", .custom(14, weight: 600, leading: 1.3), color: kn.accent)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .frame(minHeight: 50 * u)
            }
            .accessibilityLabel(Text(verbatim: "\(banner.title). \(banner.primary?.title ?? "")"))
            if let b = banner.secondary {
                KNIconButton(icon: .non, label: b.title, picto: KNIcon.side(for: 14), action: b.run)
                    .padding(EdgeInsets(top: 0, leading: -6 * u, bottom: 0, trailing: -2 * u))
            }
        }
        .padding(EdgeInsets(top: 7 * u, leading: 14 * u, bottom: 7 * u, trailing: 6 * u))
        .modifier(BannerGround())
    }
}

// MARK: - Profil et boutons

struct PhoneActions: View {
    let hero: HomeHero
    /// Le profil et les boutons se séparent quand la page défile.
    var choices = true
    var buttons = true
    @Environment(\.knUnit) private var u

    var body: some View {
        VStack(spacing: 10 * u) {
            if choices, let p = hero.profile { ProfileChooser(profile: p) }
            if choices, hero.players.count > 1 {
                KNChoice(label: PSText.legacyAccount, options: hero.players.map { .init(id: $0.id, title: $0.name) }, selection: hero.players.first(where: \.chosen)?.id) { id in
                    hero.players.first { $0.id == id }?.choose()
                }
            }
            // Côte à côte tant que chacun tient sur sa ligne.
            if buttons { ViewThatFits(in: .horizontal) {
                KNShareRow(spacing: 8 * u) { ForEach(hero.actions) { button($0) } }
                VStack(spacing: 8 * u) { ForEach(hero.actions) { button($0) } }
            } }
        }
    }

    private func button(_ a: HomeAction) -> some View {
        KNButton(a.title, icon: a.icon, kind: a.kind == .primary ? .primary : .outline, size: .large, padding: 14,
                 fontSize: a.kind == .primary ? 17 : 16, wide: true, action: a.run)
            .disabled(!a.enabled)
            .modifier(DefaultKey(on: a.kind == .primary))
    }
}

/// Les quatre profils ; trop larges pour la place, ils passent sur deux lignes.
struct ProfileChooser: View {
    let profile: HomeHero.ProfileChoice
    var body: some View {
        KNChoice(label: Ecran.link("home.profileLabel"), options: Profile.allCases.map { .init(id: $0, title: $0.label) }, selection: profile.selection, choose: profile.choose)
    }
}

// MARK: - Jeux et apps

struct PhoneTitles: View {
    let host: Host
    let shelf: TitleStore.Shelf
    @ObservedObject var titles: TitleStore
    let off: Bool
    let app: AppModel
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        switch shelf {
        case .reading: VStack(spacing: 0) { head(Ecran.link("titles.mixte"), enabled: false); reading }
        case .titles:
            let all = titles.ordered(host.id)
            if all.isEmpty { empty } else {
                VStack(spacing: 0) {
                    head(Ecran.link(all.allSatisfy(\.isApp) ? "titles.apps" : "titles.mixte"), enabled: !lent)
                    if lent {
                        KNText(Ecran.link("titles.prete"), .body(15), color: kn.muted)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(EdgeInsets(top: 0, leading: 20 * u, bottom: 8 * u, trailing: 20 * u))
                    }
                    row(Array(all.prefix(8)))
                }
            }
        }
    }

    private var lent: Bool { app.titlesLent(host.id) }

    private func headRow(_ name: String, all: Bool) -> some View {
        HStack(spacing: 0) {
            KNText(name, .custom(17, weight: 620, leading: 1.06), maxLines: all ? 1 : 2).fixedSize(horizontal: all, vertical: false).accessibilityAddTraits(.isHeader)
            Spacer(minLength: 8 * u)
            HStack(spacing: 4 * u) {
                if all { KNText(Ecran.link("titles.tout"), .body(15, weight: 550), color: kn.muted, maxLines: 1).fixedSize() }
                KNIcon(.suite, side: KNIcon.side(for: 12) * u, color: kn.muted)
            }
            .opacity(lent ? 0 : 1)
        }
    }

    private func head(_ name: String, enabled: Bool) -> some View {
        KNPressable(action: { titles.settles(host.id); app.present(.titles(host.id)) }) { _ in
            // « Tout voir » ne tient pas à côté : sa flèche le dit.
            ViewThatFits(in: .horizontal) {
                if !lent { headRow(name, all: true) }
                headRow(name, all: false)
            }
            .padding(.horizontal, 20 * u)
            .frame(height: 44 * u)
        }
        .disabled(!enabled)
        .accessibilityLabel(Text(verbatim: lent ? name : "\(name), \(Ecran.link("titles.tout"))"))
        .accessibilityRemoveTraits(lent ? .isButton : [])
    }

    private func row(_ all: [GameTitle]) -> some View {
        let opens = app.titlesOpen(host.id)
        return ScrollView(.horizontal) {
            HStack(spacing: 10 * u) {
                ForEach(Array(all.enumerated()), id: \.element.id) { i, t in PhoneCover(title: t, first: i == 0 && opens && titles.resumes(host.id), favorite: opens && titles.isFavorite(t, of: host.id), off: off || lent) {
                    titles.choose(t, host.id)
                } star: { titles.star(t, of: host.id) }
                    .modifier(OnlySeen(on: !opens)) }
            }
            .padding(EdgeInsets(top: 4 * u, leading: 20 * u, bottom: 14 * u, trailing: 20 * u))
        }
        #if DEBUG
        .modifier(VitrineScroll(offset: TouchVitrineState.titles))
        #endif
        .scrollIndicators(.hidden)
        .knPlainEdges()
    }

    private var reading: some View {
        // Cinq places, la dernière coupée par le bord : elles ne poussent pas la page.
        ScrollView(.horizontal) { HStack(spacing: 10 * u) {
            ForEach(0 ..< 5, id: \.self) { i in
                let r = RoundedRectangle(cornerRadius: 9 * u, style: .circular)
                r.fill(kn.text.opacity(0.09)).overlay { r.strokeBorder(kn.line, lineWidth: 1) }
                    .frame(width: 82 * u, height: 123 * u)
                    .modifier(Waiting(delay: i % 3 == 2 ? 0.36 : i % 2 == 1 ? 0.18 : 0))
            }
        }
        .padding(EdgeInsets(top: 4 * u, leading: 20 * u, bottom: 14 * u, trailing: 0)) }
        .scrollDisabled(true)
        .scrollIndicators(.hidden)
        .accessibilityElement()
        .accessibilityLabel(Text(verbatim: Ecran.link("titles.lecture", ["n": host.name])))
    }

    private var empty: some View {
        VStack(spacing: 4 * u) {
            KNText(Ecran.link("titles.vide.0"), .strong(), align: .center)
            KNText(Ecran.link("titles.vide.1", ["n": host.name]), .body(15), color: kn.muted, wrap: .balance, align: .center)
        }
        .padding(EdgeInsets(top: 18 * u, leading: 20 * u, bottom: 18 * u, trailing: 20 * u))
        .frame(maxWidth: .infinity)
        .modifier(FaintCard())
        .padding(EdgeInsets(top: 22 * u, leading: 20 * u, bottom: 0, trailing: 20 * u))
    }
}

/// Un invité voit les titres sans pouvoir les ouvrir : ni bouton, ni favori.
struct OnlySeen: ViewModifier {
    let on: Bool
    func body(content: Content) -> some View {
        content.allowsHitTesting(!on).accessibilityRemoveTraits(on ? .isButton : [])
    }
}

/// Une jaquette de la rangée : « Reprendre » sur la première, l'étoile sur un favori.
struct PhoneCover: View {
    let title: GameTitle
    let first: Bool
    let favorite: Bool
    let off: Bool
    let open: () -> Void
    let star: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    /// Deux jaquettes portent leur nom en haut : les signes passent en bas.
    private var low: Bool { title.id == "potager" || title.id == "cita" }

    var body: some View {
        let out: CGFloat = title.isApp ? -3 : 6, radius: CGFloat = title.isApp ? 0.22 * 82 : 8
        KNPressable(action: open, radius: 11 * u, focusGap: 4) { _ in
            Cover(title: title, width: 82, radius: radius, off: off)
                .knShadow(RoundedRectangle(cornerRadius: radius * u, style: .circular), KN.color(0x05070A, kn.dark ? 0.36 : 0.32), blur: 22 * u, y: 8 * u) // 0,32 dans la maquette ; sur un fond sombre, le flou du système rend moins
        }
        .overlay(alignment: low ? .bottomLeading : .topLeading) {
            if first {
                KNIcon(.lire, side: KNIcon.side(for: 13) * u, color: kn.onFill, filled: true)
                    .frame(width: 28 * u, height: 28 * u)
                    .background { UnevenRoundedRectangle(topLeadingRadius: 6 * u, bottomLeadingRadius: 6 * u, bottomTrailingRadius: 0, topTrailingRadius: 6 * u, style: .circular).fill(kn.fill) }
                    .padding(out * u)
                    .allowsHitTesting(false)
            }
        }
        .overlay(alignment: low ? .bottomTrailing : .topTrailing) {
            if favorite {
                KNIcon(.etoile, side: KNIcon.side(for: 12) * u, color: .white, filled: true)
                    .frame(width: 24 * u, height: 24 * u)
                    .background { RoundedRectangle(cornerRadius: 6 * u, style: .circular).fill(KN.color(0x05070A, 0.62)) }
                    .padding(out * u)
                    .allowsHitTesting(false)
            }
        }
        .contextMenu { Button(Ecran.link(favorite ? "titles.retirer" : "titles.mettre", ["t": title.name]), action: star) }
        .accessibilityLabel(Text(verbatim: [first ? Ecran.link("titles.reprendre") : nil, title.name, favorite ? Ecran.link("titles.favori") : nil].compactMap { $0 }.joined(separator: ", ")))
    }
}
