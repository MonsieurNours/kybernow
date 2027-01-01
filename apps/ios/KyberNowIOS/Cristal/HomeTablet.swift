// L'accueil sur iPad (maquettes : `bienvenue.tab`, `bienvenue.tabp`) et au
// téléphone couché (`bienvenue.couche`) : les pièces du Mac, posées pour ces
// écrans. Couché, le bloc est à gauche et le texte à droite ; debout, le bloc
// est au-dessus, tout est centré. Les autres ordinateurs sont en bas.

import KyberKit
import SwiftUI

struct HomeTablet: View {
    let board: HomeBoard
    let app: AppModel
    @ObservedObject var titles: TitleStore
    let layout: TouchLayout
    let stage: StageDirector
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var up: Bool { layout.form == .tabletUp }
    private var withTitles: Bool { board.shelf != nil }

    var body: some View {
        if let hero = board.hero {
            ZStack(alignment: .topLeading) {
                column(hero)
                if let host = board.host, let shelf = board.shelf {
                    TabletTitles(host: host, shelf: shelf, titles: titles, off: board.off, app: app, up: up)
                        .onChange(of: host.id, initial: true) { _, id in titles.settles(id) }
                        .padding(.leading, layout.point(up ? 44 : 36, 0).x)
                        .padding(.trailing, up ? 0 : layout.size.width - layout.point(1144, 0).x)
                        .padding(.top, layout.point(0, up ? (hero.banner == nil ? 760 : 790) : 468).y)
                }
                TabletFrame(board: board, app: app, layout: layout)
            }
            .contentShape(Rectangle())
            .onChange(of: layout, initial: true) { _, l in stage.homePlace(l.block(.home(titles: withTitles))) }
            .onChange(of: withTitles) { _, on in stage.homePlace(layout.block(.home(titles: on)), moving: true) }
        }
    }

    // MARK: L'ordinateur choisi

    /// Le haut de la colonne et sa taille de titre, avec ou sans les titres, avec ou sans bandeau.
    private func column(_ hero: HomeHero) -> some View {
        let banner = hero.banner != nil
        let (x, y, w): (CGFloat, CGFloat, CGFloat) = up ? (60, withTitles ? (banner ? 440 : 462) : 580, 700)
            : withTitles ? (424, banner ? 78 : 92, 720) : (544, banner ? 142 : 162, 600)
        let p = layout.point(x, y)
        return TabletColumn(hero: hero, up: up, tight: banner && withTitles, size: withTitles ? 54 : 58, width: w)
            .id(hero.id)
            .frame(width: w * u, alignment: up ? .top : .topLeading)
            .padding(.leading, p.x)
            .padding(.top, p.y)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
}

/// Ce qui entoure la page de l'ordinateur choisi : les autres en bas, les réglages et le compte en haut.
struct TabletFrame: View {
    let board: HomeBoard
    let app: AppModel
    let layout: TouchLayout
    @Environment(\.knUnit) private var u

    private var up: Bool { layout.form == .tabletUp }

    var body: some View {
        if layout.form == .lying {
            TabletHeader(app: app, accounts: app.accounts, small: true, add: true)
                .padding(.top, max(layout.point(0, 14).y, 4))
                .padding(.trailing, max(layout.insets.trailing, 0) + 3 * u)
                .frame(maxWidth: .infinity, alignment: .topTrailing)
        } else {
            bottom
            TabletHeader(app: app, accounts: app.accounts)
                .padding(.top, max(layout.point(0, up ? 58 : 22).y, up ? layout.insets.top + 10 * u : 0))
                .padding(.trailing, layout.size.width - layout.point(up ? 794 : 1158, 0).x)
                .frame(maxWidth: .infinity, alignment: .topTrailing)
        }
    }

    private var bottom: some View {
        let lists = board.lists
        return HStack(spacing: (up ? 10 : 26) * u) {
            if lists.count > 1, !up || board.tiles.count < 2 {
                KNChoice(label: Ecran.link("home.others"), options: lists.map { .init(id: $0, title: app.homeListName($0)) }, selection: board.shownList) { choice in
                    if let first = app.store.ordered.first(where: { app.homeList($0) == choice }) { app.choose(first.id) }
                }
                .fixedSize()
            }
            HStack(spacing: 26 * u) {
                TileStrip(tiles: board.tiles, spacing: up ? 6 : 6, gap: up ? 16 : 20, trailing: up ? 8 : 18)
                if app.welcome.cardVisible, board.host != nil { AccountInvite(welcome: app.welcome, accounts: app.accounts).fixedSize() }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            KNButton(Ecran.link("titles.plus"), icon: .plus, kind: .bare) { app.menu = app.menu == .add ? nil : .add }
                .fixedSize()
                .knCommand("add")
        }
        .frame(height: 70 * u)
        .padding(.leading, layout.point(up ? 44 : 36, 0).x)
        .padding(.trailing, layout.size.width - layout.point(up ? 788 : 1158, 0).x)
        .padding(.bottom, max((up ? 35 : 19) * u, layout.insets.bottom - 1))
        .frame(maxHeight: .infinity, alignment: .bottom)
        .accessibilityElement(children: .contain)
    }
}

/// Les réglages de l'app et le compte, en haut à droite.
struct TabletHeader: View {
    let app: AppModel
    @ObservedObject var accounts: AccountStore
    var small = false
    /// Couché, pas de barre en bas : l'ajout est ici.
    var add = false
    /// Sans ordinateur, le compte est déjà le premier bouton de la page.
    var account = true
    @Environment(\.knUnit) private var u

    var body: some View {
        let size: CGFloat? = small ? 14.5 : nil, side: CGFloat? = small ? 10 : nil
        HStack(spacing: 2 * u) {
            if add { KNButton(Ecran.link("titles.plus"), icon: .plus, kind: .bare, padding: side, fontSize: size) { app.menu = app.menu == .add ? nil : .add }.knCommand("add") }
            KNButton(Ecran.link("home.settings"), icon: .reglages, kind: .bare, padding: side, fontSize: size) { app.openSettings() }
            if account {
                KNButton(name, icon: .accounts, kind: .bare, padding: side, fontSize: size) {
                    app.menu = app.menu == .account ? nil : .account
                }
                .disabled(accounts.signingIn)
                .knCommand("account")
            }
        }
        .fixedSize()
    }

    private var name: String {
        if accounts.signingIn { return Ecran.link("start.account.signingIn") }
        return accounts.accounts.isEmpty ? accounts.signInTitle : AccountText.buttonName(accounts.accounts)
    }
}

/// État, nom, phrase, boutons, profil, bandeau. Debout, tout est centré.
struct TabletColumn: View {
    let hero: HomeHero
    let up: Bool
    let tight: Bool
    let size: CGFloat
    let width: CGFloat
    /// Au téléphone couché : tout est plus serré.
    var small = false
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.knFrozen) private var frozen
    @Environment(\.accessibilityReduceMotion) private var reduce
    @State private var arrived = false

    var body: some View {
        VStack(alignment: up ? .center : .leading, spacing: 0) {
            HStack(alignment: .firstTextBaseline, spacing: 10 * u) {
                KNDot(state: hero.dot, text: 16 * u).alignmentGuide(.firstTextBaseline) { $0[.bottom] }
                KNText(hero.state, .body(16, weight: 600), maxLines: small ? nil : 1)
                if let system = hero.system { KNText(system, .body(), color: kn.muted, maxLines: 1).padding(.leading, 4 * u) }
            }
            .accessibilityElement(children: .combine)
            .modifier(Rising(index: 0, arrived: arrived))
            Group {
                if up { CenteredName(name: hero.name, size: size, leading: 1, tracking: -0.03).offset(x: -0.03 * size * u / 2) }
                else { ComputerName(hero.name, size: size, width: width) }
            }
            .padding(.top, (small ? 5 : 10) * u).padding(.bottom, (small ? 0 : 12) * u)
            .modifier(Rising(index: 1, arrived: arrived))
            if !small || !hero.detail.isPlain { detail.modifier(Rising(index: 2, arrived: arrived)) }
            HStack(spacing: 10 * u) {
                ForEach(hero.actions) { a in
                    KNButton(a.title, icon: a.icon, kind: a.kind == .primary ? .primary : .outline, size: small ? .regular : .large,
                             padding: small ? 20 : nil, fontSize: small ? 16 : nil, height: small ? 46 : nil, action: a.run)
                        .fixedSize()
                        .disabled(!a.enabled)
                        .modifier(DefaultKey(on: a.kind == .primary))
                }
            }
            .padding(.top, (small ? 14 : tight ? (up ? 14 : 16) : 22) * u)
            .modifier(Rising(index: 3, arrived: arrived))
            if let p = hero.profile {
                ProfileChooser(profile: p).frame(width: 420 * u)
                    .padding(.top, (small ? 14 : tight ? (up ? 12 : 14) : 18) * u)
                    .modifier(Rising(index: 3, arrived: arrived))
            }
            if hero.players.count > 1 {
                KNChoice(label: PSText.legacyAccount, options: hero.players.map { .init(id: $0.id, title: $0.name) }, selection: hero.players.first(where: \.chosen)?.id) { id in
                    hero.players.first { $0.id == id }?.choose()
                }
                .fixedSize()
                .padding(.top, 18 * u)
            }
            if let banner = hero.banner {
                BannerView(banner: small ? banner.short : banner, least: small ? (banner.primary == nil && banner.secondary == nil ? 50 : 54) : 56)
                    .frame(width: (up ? 700 : min(700, width)) * u)
                    .padding(.top, (small ? 8 : 16) * u)
                    .modifier(Rising(index: 3, arrived: arrived))
            }
        }
        .onAppear { arrived = true }
        .environment(\.knArrives, !reduce && frozen == nil)
    }

    @ViewBuilder private var detail: some View {
        let align: TextAlignment = up ? .center : .leading
        switch hero.detail {
        case .none: EmptyView()
        case let .line(text): KNText(text, .body(), color: kn.muted, align: align)
        case let .problem(text):
            KNPressable(action: { hero.fixProblem?() }) { _ in KNText(text, .body(16, weight: 550), color: kn.warn, align: align) }
                .accessibilityLabel(Text(verbatim: text))
        case let .asked(who, wait):
            VStack(alignment: up ? .center : .leading, spacing: 0) {
                KNText(who, .strong(), align: align)
                KNText(wait, .body(), color: kn.muted, align: align)
            }
            .accessibilityElement(children: .combine)
        case let .silent(text, checks):
            VStack(alignment: .leading, spacing: 10 * u) {
                KNText(text, .body())
                if !checks.isEmpty { CheckList(items: checks, spacing: 5, inset: 20) }
            }
        }
    }
}

private extension HomeBanner {
    /// Couché, la place est comptée : son titre et ses boutons, sans la phrase.
    var short: HomeBanner {
        var b = self
        b.text = nil
        return b
    }
}

/// Le téléphone couché : le bloc à gauche, le reste à droite.
struct HomeLying: View {
    let board: HomeBoard
    let app: AppModel
    @ObservedObject var titles: TitleStore
    let layout: TouchLayout
    let stage: StageDirector
    @Environment(\.knUnit) private var u

    var body: some View {
        if let hero = board.hero {
            // Pas de réponse : ce qu'il faut vérifier prend la place des titres, et « Réessayer » reste à l'écran.
            let shelf = hero.isSilent ? nil : board.shelf
            let p = layout.point(shelf == nil ? 326 : 272, shelf == nil ? 62 : 52)
            ZStack(alignment: .topLeading) {
                ScrollView(.vertical) {
                    TabletColumn(hero: compact(hero), up: false, tight: false, size: 34, width: min(shelf == nil ? 460 : 510, (layout.size.width - p.x - max(layout.insets.trailing, 16 * u)) / u), small: true)
                        .id(hero.id)
                        .padding(.bottom, 16 * u)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .scrollIndicators(.hidden)
                .knPlainEdges()
                .scrollBounceBehavior(.basedOnSize)
                .padding(.leading, p.x)
                .padding(.top, p.y)
                .frame(height: shelf == nil ? layout.size.height : layout.point(0, 236).y, alignment: .top)
                if let host = board.host, let shelf {
                    LyingTitles(host: host, shelf: shelf, titles: titles, off: board.off, app: app)
                        .onChange(of: host.id, initial: true) { _, id in titles.settles(id) }
                        .padding(.leading, layout.point(54, 0).x)
                        .padding(.top, layout.point(0, 236).y)
                }
                LyingSwipe(board: board, app: app, place: layout.block(.home(titles: shelf != nil)))
                TabletHeader(app: app, accounts: app.accounts, small: true, add: true)
                    .padding(.top, max(layout.point(0, 14).y, 4))
                    .padding(.trailing, max(layout.insets.trailing, 0) + 3 * u)
                    .frame(maxWidth: .infinity, alignment: .topTrailing)
            }
            .onChange(of: layout, initial: true) { _, l in stage.homePlace(l.block(.home(titles: shelf != nil))) }
            .onChange(of: shelf != nil) { _, on in stage.homePlace(layout.block(.home(titles: on)), moving: true) }
        }
    }

    /// Avec les titres, la hauteur ne laisse pas la place aux profils : ils sont dans « Votre ordinateur ».
    private func compact(_ hero: HomeHero) -> HomeHero {
        var h = hero
        if board.shelf != nil { h.profile = nil }
        return h
    }
}

/// Couché, le bloc se glisse aussi, d'un ordinateur à l'autre.
struct LyingSwipe: View {
    let board: HomeBoard
    let app: AppModel
    let place: CrystalBlock.Place

    var body: some View {
        Color.clear.contentShape(Rectangle())
            .frame(width: place.side * 1.2, height: place.side * 1.1)
            .gesture(DragGesture(minimumDistance: 12).onEnded { g in
                if abs(g.translation.width) > 64 { go(g.translation.width < 0 ? 1 : -1) }
            })
            .position(x: place.x, y: place.y)
            .accessibilityElement()
            .accessibilityLabel(Text(verbatim: Ecran.link("tel.swipe")))
            .accessibilityAdjustableAction { go($0 == .increment ? 1 : -1) }
    }

    private func go(_ step: Int) {
        if board.items.indices.contains(board.index + step) { app.choose(board.items[board.index + step].id) }
    }
}

// MARK: - Les titres

/// Des places qui respirent, le temps de lire la liste.
private struct ReadingTiles: View {
    let host: Host
    let first: CGSize
    let next: CGSize
    let count: Int
    let gap: CGFloat
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        HStack(spacing: gap * u) {
            ForEach(0 ..< count, id: \.self) { i in
                let r = RoundedRectangle(cornerRadius: 9 * u, style: .circular), size = i == 0 ? first : next
                r.fill(kn.text.opacity(0.09)).overlay { r.strokeBorder(kn.line, lineWidth: 1) }
                    .frame(width: size.width * u, height: size.height * u)
                    .modifier(Waiting(delay: i % 3 == 2 ? 0.36 : i % 2 == 1 ? 0.18 : 0))
            }
        }
        .accessibilityElement()
        .accessibilityLabel(Text(verbatim: Ecran.link("titles.lecture", ["n": host.name])))
    }
}

/// Aucun jeu ni app trouvé sur cet ordinateur.
private struct NoTitles: View {
    let host: Host
    var low = false
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        VStack(alignment: .leading, spacing: 4 * u) {
            KNText(Ecran.link("titles.vide.0"), .strong()).accessibilityAddTraits(.isHeader)
            KNText(Ecran.link("titles.vide.1", ["n": host.name]), .body(low ? 14.5 : 15), color: kn.muted)
        }
        .padding(EdgeInsets(top: (low ? 12 : 22) * u, leading: 24 * u, bottom: (low ? 12 : 22) * u, trailing: 24 * u))
        .frame(maxWidth: 620 * u, alignment: .leading)
        .modifier(FaintCard())
    }
}

/// Une grande tuile et des jaquettes ; debout, la rangée continue sous le doigt.
struct TabletTitles: View {
    let host: Host
    let shelf: TitleStore.Shelf
    @ObservedObject var titles: TitleStore
    let off: Bool
    let app: AppModel
    let up: Bool
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        let all = titles.ordered(host.id)
        VStack(alignment: .leading, spacing: (up ? 0 : 6) * u) {
            HStack(spacing: 16 * u) {
                KNText(Ecran.link(!all.isEmpty && all.allSatisfy(\.isApp) ? "titles.apps" : "titles.mixte"), .custom(17, weight: 620, leading: 1.06, tracking: -0.005), maxLines: 1).accessibilityAddTraits(.isHeader)
                if let note { KNText(note, .body(15), color: kn.muted, maxLines: 2) }
                Spacer(minLength: 0)
                if !all.isEmpty, !lent {
                KNButton(Ecran.link("titles.tout"), kind: .bare, size: .small) { titles.settles(host.id); app.present(.titles(host.id)) }.fixedSize()
                    .padding(.trailing, up ? 20 * u : -12 * u)
                }
            }
            .frame(height: 44 * u)
            if case .reading = shelf {
                ReadingTiles(host: host, first: CGSize(width: 300, height: 171), next: CGSize(width: 114, height: 171), count: up ? 6 : 7, gap: up ? 18 : (1108 - 300 - 6 * 114) / 6).padding(.top, up ? 6 * u : 0)
            } else if all.isEmpty { NoTitles(host: host).padding(.top, 6 * u) } else {
            ScrollView(.horizontal) {
                HStack(spacing: (up ? 18 : (1108 - 300 - 6 * 114) / 6) * u) {
                    let resumes = (opens || lent) && titles.resumes(host.id)
                    if resumes, let first = all.first { Resume(title: first, off: off || lent, width: 300, height: 171, says: opens) { titles.choose(first, host.id) }.modifier(OnlySeen(on: !opens)) }
                    ForEach(all.dropFirst(resumes ? 1 : 0).prefix(up ? 10 : resumes ? 6 : 8)) { t in
                        CoverTile(title: t, favorite: opens && titles.isFavorite(t, of: host.id), off: off || lent, width: 114) { titles.choose(t, host.id) } star: { titles.star(t, of: host.id) }
                        .modifier(OnlySeen(on: !opens))
                    }
                }
                // Debout, la rangée est coupée à ses bords, avec la place de l'ombre.
                .padding(EdgeInsets(top: up ? 6 * u : 0, leading: up ? 4 * u : 0, bottom: up ? 26 * u : 0, trailing: up ? 20 * u : 0))
            }
            .scrollIndicators(.hidden)
            .knPlainEdges()
            .scrollClipDisabled(!up)
            .scrollDisabled(!up && all.count <= 7)
            .padding(.leading, up ? -4 * u : 0)
            }
        }
    }

    private var lent: Bool { app.titlesLent(host.id) }
    private var opens: Bool { app.titlesOpen(host.id) }
    /// À côté du nom de la rangée : ce que l'on attend, ou ce que l'on peut faire.
    private var note: String? {
        switch shelf {
        case .reading: Ecran.link("titles.lecture", ["n": host.name])
        case let .titles(all): all.isEmpty ? nil : app.titlesLent(host.id) ? Ecran.link("titles.prete") : !opens ? Ecran.link("titles.inviteT", ["personne": host.name]) : off ? Ecran.link("titles.eteint") : nil
        }
    }
}

struct LyingTitles: View {
    let host: Host
    let shelf: TitleStore.Shelf
    @ObservedObject var titles: TitleStore
    let off: Bool
    let app: AppModel
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    private var lent: Bool { app.titlesLent(host.id) }
    private var opens: Bool { app.titlesOpen(host.id) }

    var body: some View {
        switch shelf {
        case .reading: ReadingTiles(host: host, first: CGSize(width: 212, height: 120), next: CGSize(width: 80, height: 120), count: 5, gap: 35.6).padding(.top, 6 * u)
        case let .titles(list):
            if list.isEmpty { NoTitles(host: host, low: true).padding(.top, 6 * u) } else {
                VStack(alignment: .leading, spacing: 0) {
                    if app.titlesLent(host.id) { KNText(Ecran.link("titles.prete"), .body(15), color: kn.muted).padding(.top, 4 * u) }
                    row
                }
            }
        }
    }

    private var row: some View {
        let all = titles.ordered(host.id)
        return ScrollView(.horizontal) {
            HStack(spacing: 35.6 * u) {
                let resumes = (opens || lent) && titles.resumes(host.id)
                if resumes, let first = all.first { Resume(title: first, off: off || lent, width: 212, height: 120, plain: true, says: opens) { titles.choose(first, host.id) }.modifier(OnlySeen(on: !opens)) }
                ForEach(all.dropFirst(resumes ? 1 : 0).prefix(8)) { t in
                    CoverTile(title: t, favorite: false, off: off || lent, width: 80) { titles.choose(t, host.id) } star: { titles.star(t, of: host.id) }
                        .modifier(OnlySeen(on: !opens))
                }
                // La hauteur ne laisse pas de ligne de titre : « Tout voir » finit la rangée.
                if !lent { KNButton(Ecran.link("titles.tout"), kind: .outline) { titles.settles(host.id); app.present(.titles(host.id)) }.fixedSize() }
            }
            .padding(EdgeInsets(top: 6 * u, leading: 0, bottom: 16 * u, trailing: 20 * u))
        }
        .scrollIndicators(.hidden)
        .knPlainEdges()
    }
}
