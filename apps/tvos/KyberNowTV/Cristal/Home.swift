// L'accueil de la télé (maquettes : scènes `tv` et `bienvenue`) : le bloc et
// l'ordinateur choisi, ses jeux et ses apps dessous, les autres ordinateurs en
// bas. La page et la rangée avancent pour que l'élément qui a le focus reste
// entier ; Retour remonte à « Se connecter », puis quitte l'app.

import KyberKit
import SwiftUI

/// Ce qui bouge avec le focus. Chaque vue n'en lit que ce qui la concerne.
@Observable final class TVHomeState {
    /// 0 : l'ordinateur ; 1 : ses titres ; 2 : les autres ordinateurs.
    var level = 0
    /// Le titre qui a le focus.
    var title: String?
    /// La rangée des titres, de combien elle a avancé.
    var shift: CGFloat = 0
    /// L'élément laissé dans la rangée des titres : on y revient.
    var kept: String?
    /// Le dernier qui a eu le focus : une fenêtre fermée le lui rend.
    @ObservationIgnored var last: String?
    /// Une fenêtre est ouverte ou se ferme : l'élément à qui le focus reviendra.
    @ObservationIgnored var back: String?
    /// On rend à la rangée l'élément laissé : le voisin reçu en route ne compte pas.
    @ObservationIgnored var pulling = false
    /// Le dernier à avoir perdu le focus, et quand.
    @ObservationIgnored var lost: (id: String, at: Date)?
}

struct TVHome: View {
    let board: HomeBoard
    let app: AppModel
    @ObservedObject var titles: TitleStore
    @ObservedObject var accounts: AccountStore
    @ObservedObject var welcome: WelcomeStore
    @ObservedObject var auto: AutoTestModel
    let layout: TVLayout
    let stage: StageDirector
    @State private var state = TVHomeState()
    @FocusState private var focus: String?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var shelf: TitleStore.Shelf? { board.shelf }
    private var withTitles: Bool { shelf != nil }
    private var onConsole: Bool { switch board.current { case .console?, .nearbyConsole?: true; default: false } }
    /// Celui d'un ami est choisi.
    private var friend: Bool { if case .borrowed? = board.current { true } else { false } }
    /// Un ordinateur prêté, le sien ou celui d'un ami : où en est le prêt. Un bouton toujours : le focus a sa
    /// place, et l'ordinateur d'un ami se retire d'ici (ailleurs, c'est un appui long sur sa vignette).
    private var lent: LendFacts? {
        // Avec ses titres dessous, l'ordinateur prêté garde l'en-tête ordinaire, qui dit aussi où en est le prêt.
        guard !withTitles, var f = board.lent else { return nil }
        if case let .borrowed(c)? = board.current {
            if f.actions.isEmpty { f.actions = [HomeAction(id: "retry", title: Ecran.link("home.retry"), icon: .update) { Task { await app.borrowed.refresh(c) } }] }
            #if DEBUG
            if TVVitrine.on { return f }
            #endif
            if !f.actions.contains(where: { $0.id == "remove" }) { f.actions.append(HomeAction(id: "remove", title: LendText.removeComputer, kind: .bare) { app.removing = .borrowed(c) }) }
        } else if let h = board.host {
            // Prêté, il se règle encore.
            f.actions.append(HomeAction(id: "settings", title: LinkText.settingsTitle(h.name), kind: .bare) { app.openSettings(h) })
        }
        return f
    }
    private var place: CrystalBlock.Place { layout.block(lent != nil ? .lend : onConsole ? .console : .home(titles: withTitles)) }
    private var hero: HomeHero? {
        guard var h = board.hero else { return nil }
        if let f = lent { h.actions = f.actions }
        return h
    }
    /// Une fenêtre ou une question est ouverte devant : l'accueil ne réclame rien.
    private var covered: Bool { app.homeCovered }

    var body: some View {
        if let hero {
            let place = place
            // Posé ici et non dans un modificateur : SwiftUI n'évalue pas le corps d'un modificateur qui rend son contenu tel quel.
            let _ = tv.changed = { id, on in focused(id, on, hero: hero, place: place) }
            ZStack(alignment: .topLeading) {
                ZStack(alignment: .topLeading) {
                    TVHeader(app: app, accounts: accounts, console: onConsole, focus: $focus)
                        .padding(.trailing, 86 * u).padding(.top, 46 * u)
                        .frame(width: 1920, alignment: .trailing)
                        .focusSection()
                        .modifier(TVGoesUp())
                    Group {
                        if let f = lent { TVLendColumn(facts: f, focus: $focus, home: true) }
                        else { TVHero(hero: hero, board: board, welcome: welcome, app: app, wide: !withTitles, console: onConsole, focus: $focus) }
                    }
                        // « Reprendre ici » ajoute une ligne et un bouton : au plus grand texte, la page rend ce qu'il faut.
                        .tvFits(!withTitles && hero.elsewhere ? 1080 - top(hero) * u - 96 : 4000)
                        .padding(.leading, lent != nil ? TVLayout.lendColumn(u) : (onConsole ? 760 : withTitles ? 706 : 830) * u)
                        .frame(width: 1920 - 84 * u, alignment: .leading)
                        // Sur toute la largeur : haut, depuis les titres ou les ordinateurs, y mène avant le bandeau du haut.
                        .focusSection()
                        .padding(.top, top(hero) * u)
                    if let shelf, let host = board.host {
                        TVTitleRow(host: host, shelf: shelf, titles: titles, off: board.off, layout: layout, app: app, state: state, up: main(hero), focus: $focus)
                            .padding(.top, (banner(hero) == nil ? 586 : 614) * u)
                            .modifier(TVGoesUp())
                    }
                    others.padding(.top, 984 * u).modifier(TVGoesUp())
                }
                .modifier(TVLevel(state: state, layout: layout))
                TVHomeLegend(state: state, solo: board.lentOut || board.host.map { !titles.opens($0.id) } ?? true, hold: withTitles, computer: board.host)
                    .padding(.trailing, 86 * u).padding(.bottom, 30 * u)
                    .frame(width: 1920, height: 1080, alignment: .bottomTrailing)
            }
            .frame(width: 1920, height: 1080, alignment: .topLeading)
            .environment(\.tvFocus, tv)
            .environment(\.tvUp) { focus = main(hero) }
            .defaultFocus($focus, main(hero))
            .tvKeepsFocus($focus, covered ? nil : main(hero), takes: false) { state.last }
            .task(id: covered) { await giveBack(covered) }
            .modifier(TVHomeQuestions(app: app, store: app.store, accounts: accounts, welcome: welcome))
            .onChange(of: hero.actions.map(\.id)) { old, new in
                // « Réveiller » devient « Ne plus attendre » : le bouton parti rend son focus au suivant.
                // « Se connecter » devient « Reprendre la main » derrière « Reprendre ici » : sans rien fermer d'abord.
                guard let gone = old.first, let next = new.first, gone != next, !new.contains(gone) || next == "bring", !covered, state.back == nil,
                      focus == gone || state.lost.map({ $0.id == gone && Date().timeIntervalSince($0.at) < 0.4 }) == true else { return }
                tv.settles()
                state.back = next
                Task { await giveBack(false) }
            }
            .onChange(of: gone, initial: true) { _, g in
                // Prêté, ou plus de liste : « Tout voir » se ferme pour de bon.
                if g { app.allTitles = nil }
            }
            .onChange(of: board.lentOut) { _, lent in
                // « Tout voir » quitte la rangée : son focus passe au dernier titre, à côté.
                guard lent, state.kept == "tout" else { return }
                let near = board.host.flatMap { titles.ordered($0.id).prefix(9).last.map { "ti-\($0.id)" } }
                let here = state.last == "tout"
                state.kept = near
                guard here, !covered, state.back == nil, let near else { return }
                tv.settles()
                state.back = near
                Task { await giveBack(false) }
            }
            // « Reprendre l'ordinateur » devient « Reprendre tout de suite » au même endroit : un second appui
            // déjà parti n'enlève pas ses deux minutes à la personne.
            .onChange(of: hero.actions.first?.title) { _, _ in tv.settles() }
            .onChange(of: board.index, initial: true) { _, i in app.lastIndex = i }
            .onChange(of: board.current?.id) { _, id in
                // Celui que l'on regardait a disparu : le suivant ne prend pas un appui déjà parti.
                if let id, id != app.selected { app.selected = id; tv.settles() }
                state.kept = nil
                state.last = nil
                state.shift = 0
                focus = main(hero)
            }
            // La page a rétréci pour tenir : le bloc aussi, sinon il passerait sous le texte.
            .onChange(of: layout) { _, _ in settle(self.place, facing: state.last ?? main(hero) == main(hero) && hero.actions.first?.kind == .primary, moving: false) }
            .onChange(of: withTitles) { _, _ in
                // Les titres sont partis avec le focus : il revient au bouton principal, et la page aussi.
                if !withTitles, state.level == 1 || state.kept != nil { state.kept = nil; if state.level == 1 { focus = main(hero) } }
                settle(place, facing: false, moving: true)
            }
            .onAppear {
                settle(place, facing: (tv.shown ?? main(hero)) == main(hero) && hero.actions.first?.kind == .primary, moving: false)
                // Un appui parti de la page d'avant ne choisit rien ici.
                tv.settles()
                // Une fenêtre finit de se fermer au-dessus : tvOS donnerait le focus au premier bouton du haut.
                if !covered { state.back = main(hero); Task { await giveBack(false) } }
                welcome.showIfNeeded()
            }
            #if DEBUG
            .onChange(of: "\(app.vitrineFocus ?? "")|\(main(hero))|\(board.index)|\(app.vitrineInstant ?? 0)", initial: true) { _, _ in
                guard TVVitrine.on else { return }
                tv.shown = app.vitrineFocus ?? main(hero)
                (state.level, state.title, state.shift, state.kept, state.back) = (0, nil, 0, nil, nil)
                focused(tv.shown!, true, hero: hero, place: place)
            }
            .onChange(of: withTitles) { _, _ in if TVVitrine.on { state.kept = nil; focused(tv.shown ?? "", true, hero: hero, place: place) } }
            #endif
            .fullScreenCover(isPresented: Binding(get: { app.allTitles != nil }, set: { if !$0 { app.allTitles = nil } })) {
                if let id = app.allTitles, let h = app.store.host(id) {
                    TVAllTitles(host: h, titles: titles, app: app, layout: layout)
                        .environment(\.knUnit, u)
                        .environment(\.kn, kn.solid)
                        .presentationBackground(.clear)
                }
            }
        }
    }

    @State private var tv = TVFocus()

    private var gone: Bool {
        guard let id = app.allTitles else { return false }
        return app.store.lends[id]?.isLent == true || titles.shelves[id] == nil
    }

    private func top(_ hero: HomeHero) -> CGFloat {
        if lent != nil { return 253.5 }
        if onConsole { return 261.3 }
        if case .silent = hero.detail { return withTitles ? 112 : 220 }
        return withTitles ? 136 : 300
    }
    private func main(_ hero: HomeHero) -> String { hero.actions.first?.id ?? "add" }
    private func banner(_ hero: HomeHero) -> HomeBanner? { hero.banner ?? TVHero.accountCard(welcome, app: app, board: board) }

    // MARK: Le focus

    private func focused(_ id: String, _ on: Bool, hero: HomeHero, place: CrystalBlock.Place) {
        guard on else {
            if state.title == id { state.title = nil }
            state.lost = (id, Date())
            return
        }
        // Pendant qu'une fenêtre se ferme, tvOS donne le focus au premier venu : la page ne bouge pas pour lui.
        if let back = state.back, back != id { return }
        let title = id.hasPrefix("ti-"), low = id.hasPrefix("pc-"), first = hero.actions.first
        let row = title || id == "tout" || id == "apps"
        if row, state.level != 1, !state.pulling, let k = state.kept, k != id, holds(k) {
            state.pulling = true
            focus = k
            Task {
                try? await Task.sleep(for: .milliseconds(150))
                state.pulling = false
                if focus == id { focused(id, true, hero: hero, place: place) }
            }
            return
        }
        state.last = id
        state.level = low ? 2 : row ? 1 : 0
        state.title = title ? id : nil
        if row { state.kept = id }
        settle(place, facing: id == first?.id && first?.kind == .primary, moving: true)
    }

    /// La rangée a encore cet élément.
    private func holds(_ id: String) -> Bool {
        guard let host = board.host else { return false }
        return id == "tout" ? !board.lentOut && !titles.ordered(host.id).isEmpty : titles.ordered(host.id).prefix(9).contains { "ti-\($0.id)" == id }
    }

    /// Une fenêtre se ferme : le focus revient d'où l'on venait, même si tvOS
    /// l'a posé ailleurs entre-temps ; l'élément parti, au bouton principal.
    private func giveBack(_ covered: Bool) async {
        if covered { state.back = state.last ?? hero.map(main); return }
        guard let wanted = state.back else { return }
        var held = 0
        // L'élément est parti pendant la fenêtre (un titre de moins, un ordinateur retiré).
        if wanted.hasPrefix("ti-") || wanted == "tout", !holds(wanted), let hero { state.back = main(hero) }
        // La fenêtre s'en va en une demi-seconde ou plus : tvOS ne rend rien avant.
        for i in 0 ..< 45 where held < 3 {
            if i == 30, held == 0, let hero { state.back = main(hero) }
            let id = state.back ?? wanted
            if focus == id { held += 1 } else { held = 0; focus = id }
            // Une autre fenêtre s'est ouverte : c'est elle qui rendra le focus.
            do { try await Task.sleep(for: .milliseconds(60)) } catch { return }
        }
        state.back = nil
        // Par la page telle qu'elle est maintenant : elle a pu changer de taille pendant l'attente.
        if let id = focus { tv.changed(id, true) }
    }

    private func settle(_ p: CrystalBlock.Place, facing: Bool, moving: Bool) {
        // À côté d'un prêt, le bloc reste de face.
        let facing = facing && lent == nil
        let lift = TVLevel.lift(state.level, layout)
        stage.homePlace(.init(x: p.x, y: p.y - lift - (facing ? 4 * u : 0), side: p.side * (facing ? 1.04 : 1)), facing: facing, moving: moving)
    }

    // MARK: Les autres

    private var tiles: [HomeTile] {
        let all = board.items.enumerated().filter { $0.offset != board.index }.map { board.tile($0.element) }
        #if DEBUG
        if let t = app.vitrineTile { return all.prefix(app.vitrineOthers) + [t] }
        #endif
        return all
    }

    @ViewBuilder private var others: some View {
        let items = tiles
        if !items.isEmpty {
            VStack(alignment: .leading, spacing: 14 * u) {
                KNText(friend ? lend("yourComputers") : Ecran.link("tv.home.others"), .custom(28, weight: 600, leading: 1.06), color: kn.textSecond, maxLines: 1)
                    .accessibilityAddTraits(.isHeader)
                    .padding(.leading, 110 * u)
                ScrollView(.horizontal) {
                    HStack(spacing: 18 * u) {
                        ForEach(items) { t in TVComputerTile(tile: t, focus: $focus) }
                    }
                    .padding(.horizontal, 94 * u)
                }
                .scrollIndicators(.hidden)
                .scrollClipDisabled()
                .frame(width: 1920)
                .focusSection()
                // Rien à prendre au-dessus (titres en cours de lecture, page très agrandie) : on remonte quand même.
                .onMoveCommand { way in
                    guard way == .up else { return }
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.12) {
                        if state.level == 2, let up = state.kept ?? hero.map(main) { focus = up }
                    }
                }
            }
        }
    }
}

/// La page remonte pour montrer ce qui est en bas.
struct TVLevel: ViewModifier {
    let state: TVHomeState
    let layout: TVLayout
    /// De combien : 330 points pour les autres ordinateurs ; les titres ne
    /// demandent rien, sauf texte agrandi.
    static func lift(_ level: Int, _ l: TVLayout) -> CGFloat {
        let more = 1080 - l.height
        return (level == 2 ? 330 + more : level == 1 ? max(0, 978 - l.height) : 0) * l.unit
    }
    func body(content: Content) -> some View {
        content.offset(y: -Self.lift(state.level, layout)).animation(KN.Curves.out.animation(340), value: state.level)
    }
}

/// Retour, à l'accueil : chaque élément sauf le bouton principal ramène à lui ;
/// de là, rien ne le prend et tvOS quitte l'app. Posé sur les éléments et non
/// allumé ou éteint sur la page : une fois installé, tvOS ne le retire pas.
private struct TVUpKey: EnvironmentKey { static let defaultValue: () -> Void = {} }
extension EnvironmentValues {
    var tvUp: () -> Void {
        get { self[TVUpKey.self] }
        set { self[TVUpKey.self] = newValue }
    }
}

struct TVGoesUp: ViewModifier {
    @Environment(\.tvUp) private var up
    func body(content: Content) -> some View { content.onExitCommand(perform: up) }
}

/// Les manettes branchées, puis ce que fait chaque touche.
private struct TVHomeLegend: View {
    let state: TVHomeState
    /// Un invité voit les titres : rien à mettre en favori.
    let solo: Bool
    let hold: Bool
    let computer: Host?
    @EnvironmentObject private var pads: GamepadBridge
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        HStack(spacing: 36 * u) {
            if let text = controllers {
                HStack(spacing: 12 * u) {
                    KNIcon(.pad, side: KNIcon.side(for: 24) * u, color: kn.muted)
                    KNText(text, .body(24), color: kn.muted, maxLines: 1).fixedSize()
                }
                .accessibilityElement(children: .combine)
            }
            TVLegend(entries: TVLegend.home + (state.title != nil && !solo ? [TVLegend.hold] : []))
        }
    }
    private var controllers: String? {
        #if DEBUG
        if TVVitrine.on { return nil }
        #endif
        if let h = computer, !h.gamepadsAvailable { return LinkText.controllersUnavailable }
        return LinkText.controllers(pads.pads.count)
    }
}

// MARK: - En haut

private struct TVHeader: View {
    let app: AppModel
    @ObservedObject var accounts: AccountStore
    /// Une console est choisie : ses comptes arrivent d'ici, à la place de ce qui ne vaut que pour un ordinateur.
    var console = false
    let focus: FocusState<String?>.Binding
    @Environment(\.knUnit) private var u

    var body: some View {
        HStack(spacing: 6 * u) {
            TVItem(title: Ecran.link("tv.home.add"), id: "add", focus: focus, icon: .plus, look: .bar) { app.add() }
            if shows("join"), !console { TVItem(title: Ecran.link("tv.home.join"), id: "join", focus: focus, icon: .code, look: .bar) { app.join() } }
            if app.near.usable, shows("ecran"), !console {
                TVItem(title: Ecran.link("titles.useAsDisplay.court"), id: "ecran", focus: focus, icon: .ecranplus, look: .bar, label: Ecran.link("titles.useAsDisplay.menu")) { app.near.offering = true }
            }
            TVItem(title: Ecran.link("tv.home.settings"), id: "settings-app", focus: focus, icon: .reglages, look: .bar) { app.screen = .appSettings }
            if shows("compte") {
                TVItem(title: name, id: "compte", focus: focus, icon: .accounts, look: .bar) {
                    accounts.accounts.isEmpty ? app.showMainAccountCode(from: .home) : (app.accountMenu = true)
                }
            }
            if console { TVItem(title: gm("receive.receiveFromAnotherDevice"), id: "recevoir", focus: focus, icon: .telecharger, look: .bar) { app.consoles.openAccounts(.receive) } }
        }
    }

    /// Les deux planches de l'accueil ne montrent pas les mêmes boutons : l'app les a tous, la vitrine ceux de la planche.
    private func shows(_ id: String) -> Bool {
        #if DEBUG
        if TVVitrine.on { return app.vitrineHeader.contains(id) }
        #endif
        return true
    }

    private var name: String { accounts.accounts.isEmpty ? accounts.signInTitle : AccountText.buttonName(accounts.accounts) }
}

// MARK: - L'ordinateur choisi

private extension HomeHero {
    /// Un autre appareil y est en session : « Reprendre ici », ou la demande partie.
    var elsewhere: Bool { actions.contains { $0.id == "bring" || $0.id == "stopbring" } }
}

private struct TVHero: View {
    let hero: HomeHero
    let board: HomeBoard
    @ObservedObject var welcome: WelcomeStore
    let app: AppModel
    let wide: Bool
    /// Une console : son nom plus grand, à côté de sa stèle.
    var console = false
    let focus: FocusState<String?>.Binding
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 16 * u) {
                KNDot(state: hero.dot, text: 32 * u)
                KNText(hero.state, .custom(32, weight: 620), maxLines: 1)
                if let s = hero.system { KNText(s, .body(32), color: kn.muted, maxLines: 1) }
            }
            .frame(height: 46.4 * u)
            .accessibilityElement(children: .combine)
            ComputerName(hero.name, size: console ? 92 : 84, width: console ? 1066 : wide ? 994 : 1118, leading: console ? 1.06 : 1, tracking: -0.032)
                .padding(.top, (console ? 16.5 : 14) * u)
            detail
            Flow(spacing: 18 * u, line: 18 * u) {
                ForEach(Array(actions.enumerated()), id: \.element.id) { i, a in
                    if i == 0 { TVActionItem(item: a, focus: focus) } else { TVActionItem(item: a, focus: focus).modifier(TVGoesUp()) }
                }
            }
            .padding(.top, (silent ? 20 : console ? 40 : 34) * u)
            // Chaque ligne va jusqu'au bord : haut et bas passent de l'une à l'autre sans en sauter.
            .frame(maxWidth: .infinity, alignment: .leading)
            .focusSection()
            choices
            if let b = hero.banner ?? Self.accountCard(welcome, app: app, board: board) {
                TVBanner(banner: b, focus: focus).padding(.top, 14 * u).frame(maxWidth: .infinity, alignment: .leading).focusSection().modifier(TVGoesUp())
            }
        }
    }

    private var silent: Bool { if case .silent = hero.detail { true } else { false } }

    /// « Regarder » à côté de « Se connecter », quand le compte a les deux droits.
    private var actions: [HomeAction] {
        guard let h = board.host, !board.off, hero.actions.contains(where: { $0.id == "connect" }), app.store.canWatch(h), !app.store.watchOnly(h) else { return hero.actions }
        return hero.actions + [HomeAction(id: "watch", title: Share.watchWord(.action), icon: .oeil) { app.watch(h) }]
    }

    @ViewBuilder private var detail: some View {
        switch hero.detail {
        case .none: EmptyView()
        // L'écran demandé est dans « Votre ordinateur » ; ici, seulement ce qui n'est nulle part ailleurs.
        // Sauf qui est en session dessus : « Reprendre ici » en dépend.
        case let .line(text): if board.host == nil || hero.elsewhere { KNText(text, .body(console ? 30 : 28), color: kn.muted, maxLines: 1).padding(.top, (console ? 14 : 20) * u) }
        // Son bouton, plus à droite que ceux d'en dessous, s'atteint aussi par le haut.
        case let .problem(text): problem(text).padding(.top, 20 * u).frame(maxWidth: .infinity, alignment: .leading).focusSection().modifier(TVGoesUp())
        case let .asked(who, wait):
            VStack(alignment: .leading, spacing: 0) {
                KNText(who, .custom(28, weight: 620), maxLines: 1)
                KNText(wait, .body(28), color: kn.muted, maxLines: 1)
            }
            .padding(.top, 20 * u)
            .accessibilityElement(children: .combine)
        case let .silent(text, checks):
            VStack(alignment: .leading, spacing: 6 * u) {
                KNText(text, .body(27), maxLines: 2)
                if !checks.isEmpty { TVCheckList(items: checks, size: 27, spacing: 3, inset: 32, box: 14) }
            }
            .padding(.top, 12 * u)
        }
    }

    private func problem(_ text: String) -> some View {
        let wide: CGFloat = 760 * u
        let key: String = password ? "errors.password.action" : "start.reinstalled.compareBeforeAndNow"
        return HStack(spacing: 24 * u) {
            KNText(text, .body(28, weight: 550), color: kn.warn)
                .frame(maxWidth: wide, alignment: .leading)
                .fixedSize(horizontal: false, vertical: true)
            if let fix = hero.fixProblem {
                TVItem(title: Ecran.link(key), id: "fix", focus: focus, look: .boxed, action: fix)
            }
        }
    }

    private var password: Bool { board.host.flatMap { app.store.status[$0.id]?.problem } == .passwordRefused }

    /// Les profils ; pour une console associée avec plusieurs comptes, celui de la partie.
    @ViewBuilder private var choices: some View {
        if let p = hero.profile {
            HStack(spacing: 4 * u) {
                ForEach(Profile.allCases) { x in
                    TVItem(title: x.label, id: "p-\(x.rawValue)", focus: focus, look: .choice(on: x == p.selection)) { p.choose(x) }
                }
                if p.selection == nil, let h = board.host {
                    TVItem(title: Ecran.link("home.profiles.custom.name"), id: "p-custom", focus: focus, look: .choice(on: true)) { app.openSettings(h) }
                }
            }
            .modifier(TVChoices(label: Ecran.link("home.profileLabel")))
        } else if !hero.players.isEmpty {
            HStack(spacing: 4 * u) {
                ForEach(hero.players) { x in TVItem(title: x.name, id: "j-\(x.id)", focus: focus, look: .choice(on: x.chosen), action: x.choose) }
            }
            .modifier(TVChoices(label: PSText.whichAccount))
        }
    }

    /// Sans compte, la carte du compte prend la place du bandeau quand elle est libre.
    static func accountCard(_ welcome: WelcomeStore, app: AppModel, board: HomeBoard) -> HomeBanner? {
        guard board.host != nil, welcome.cardVisible else { return nil }
        return HomeBanner(icon: .account, title: Ecran.link("start.accountHint.findYourComputersEverywhere"), text: Ecran.link("start.accountHint.onAllYourDevicesEven"),
                          primary: .init(id: "account", title: app.accounts.signInTitle) { app.journey.signIn() },
                          secondary: .init(id: "notnow", title: Ecran.link(welcome.cardCloseIsFinal ? "start.accountHint.dontShowAgain" : "start.common.later")) { welcome.closeCard() })
    }
}

/// Une action de l'accueil ou d'une page : le bouton principal, ou un autre.
struct TVActionItem: View {
    let item: HomeAction
    let focus: FocusState<String?>.Binding
    var body: some View {
        let look: TVItem.Look = switch item.kind { case .primary: .primary; case .plain: .plain; case .bare: .bar }
        TVItem(title: item.title, id: item.id, focus: focus, icon: item.icon, look: look, enabled: item.enabled, action: item.run)
    }
}

private struct TVChoices: ViewModifier {
    let label: String
    @Environment(\.knUnit) private var u
    func body(content: Content) -> some View {
        content.padding(.top, 20 * u).padding(.leading, -4 * u).frame(maxWidth: .infinity, alignment: .leading).focusSection().modifier(TVGoesUp())
            .accessibilityElement(children: .contain).accessibilityLabel(Text(verbatim: label))
    }
}

/// « À vérifier » : une case vide devant chaque ligne.
struct TVCheckList: View {
    let items: [String]
    var size: CGFloat = 28
    var spacing: CGFloat = 12
    var inset: CGFloat = 36
    var box: CGFloat = 15
    var color: Color?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        VStack(alignment: .leading, spacing: spacing * u) {
            ForEach(items, id: \.self) { item in
                KNText(item, .body(size), color: color ?? kn.textSecond, wrap: .plain)
                    .padding(.leading, inset * u)
                    .overlay(alignment: .topLeading) {
                        RoundedRectangle(cornerRadius: 2 * u, style: .circular).strokeBorder(kn.muted, lineWidth: 2 * u)
                            .frame(width: (box + 4) * u, height: (box + 4) * u)
                            .offset(x: u, y: 0.42 * size * u)
                    }
            }
        }
    }
}

/// Le bandeau : mise à jour de la Station, compte. Un seul à la fois.
private struct TVBanner: View {
    let banner: HomeBanner
    let focus: FocusState<String?>.Binding
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        // Sur une ligne tant qu'il tient ; sinon le texte passe dessous, jamais les boutons hors du bandeau.
        ViewThatFits(in: .horizontal) {
            content(lines: 1).fixedSize()
            content(lines: 3)
        }
        .frame(maxWidth: 1130 * u, alignment: .leading)
    }

    private func content(lines: Int) -> some View {
        let r = RoundedRectangle(cornerRadius: 18 * u, style: .circular)
        return HStack(spacing: 22 * u) {
            icon
            VStack(alignment: .leading, spacing: 0) {
                KNText(banner.title, .custom(27, weight: 620, leading: 1.3), maxLines: lines)
                if let t = banner.text, !t.isEmpty { KNText(t, .body(23, leading: 1.3), color: kn.muted, maxLines: lines) }
            }
            .padding(.vertical, lines == 1 ? 0 : 12 * u)
            .padding(.trailing, 20 * u)
            if let b = banner.primary { TVItem(title: b.title, id: "ban-\(b.id)", focus: focus, look: .boxed, action: b.run) }
            if let b = banner.secondary { TVItem(title: b.title, id: "ban-\(b.id)", focus: focus, look: .bar, action: b.run) }
        }
        .padding(.leading, 28 * u).padding(.trailing, 12 * u)
        .frame(minHeight: 84 * u)
        .background { r.fill(kn.surface.opacity(0.86)).overlay { r.strokeBorder(kn.lineStrong, lineWidth: 1) } }
        .environment(\.knTextShadowOff, true)
        .accessibilityElement(children: .contain)
    }

    @ViewBuilder private var icon: some View {
        let side = KNIcon.side(for: 30) * u
        switch banner.icon {
        case .update:
            RoundedRectangle(cornerRadius: 8 * u, style: .circular).fill(kn.fill)
                .overlay {
                    Path { p in p.move(to: CGPoint(x: 11, y: 23)); p.addLine(to: CGPoint(x: 19, y: 15)); p.addLine(to: CGPoint(x: 27, y: 23)) }
                        .applying(CGAffineTransform(scaleX: u, y: u)).stroke(kn.onFill, style: StrokeStyle(lineWidth: 3 * u, lineCap: .square))
                }
                .frame(width: 38 * u, height: 38 * u)
                .accessibilityHidden(true)
        case .working: Spinner(side: side, color: kn.accent)
        case .done: KNIcon(.ok, side: side, color: kn.ok)
        case .failed: KNIcon(.non, side: side, color: kn.bad)
        case .account: KNIcon(.accounts, side: side, color: kn.accent)
        }
    }
}

// MARK: - Un autre ordinateur

private struct TVComputerTile: View {
    let tile: HomeTile
    let focus: FocusState<String?>.Binding
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        TVPress(id: "pc-\(tile.id)", focus: focus, action: tile.choose) { on in
            VStack(alignment: .leading, spacing: 0) {
                picture
                KNText(tile.name, .custom(24, weight: 600, leading: 1.15, tracking: -0.015), maxLines: 1).padding(.top, 22 * u)
                HStack(spacing: 10 * u) {
                    KNDot(state: tile.dot, text: 23 * u)
                    KNText(tile.state, .custom(23, weight: 450), color: kn.muted, maxLines: 1)
                }
                .padding(.top, 4 * u)
            }
            .padding(EdgeInsets(top: 20 * u, leading: 16 * u, bottom: 18 * u, trailing: 16 * u))
            .frame(width: 260 * u, alignment: .leading)
            .background { if on { RoundedRectangle(cornerRadius: 20 * u, style: .circular).strokeBorder(KN.color(0xE3EDF0), lineWidth: 3 * u) } }
        }
        // Régler, retirer : OK maintenu.
        .contextMenu { ForEach(tile.menu) { a in Button(a.title, action: a.run).disabled(!a.enabled) } }
        .accessibilityLabel(Text(verbatim: "\(tile.name), \(tile.state)"))
    }

    @ViewBuilder private var picture: some View {
        let r = RoundedRectangle(cornerRadius: 14 * u, style: .circular)
        if let cg = tile.picture {
            KNDimmedPicture(image: cg, dim: tile.alive ? nil : (0.85, 0.5))
                .frame(width: 228 * u, height: 128 * u)
                .clipShape(r)
                .overlay { r.inset(by: -0.5).stroke(KN.color(0xE3EDF0, 0.1), lineWidth: 1) }
                .knShadow(r, KN.color(0x05070A, 0.28), blur: 18 * u, y: 6 * u)
                .overlay(alignment: .bottomTrailing) {
                    if tile.kind == .computer || tile.kind == .borrowed {
                        CrystalBlockImage(tint: tile.tint.block, alive: tile.alive, side: 58 * u)
                            .shadow(color: KN.color(0x05070A, 0.5), radius: 6 * u, y: 2 * u)
                            .padding(.trailing, -10 * u).padding(.bottom, -14 * u)
                    }
                }
        } else {
            // Sans dernière image : son bloc, ou sa stèle, prend la place.
            CrystalBlockImage(shape: tile.kind == .console || tile.kind == .nearbyConsole ? .stele : .block, tint: tile.tint.block, alive: tile.alive, side: 128 * u)
                .frame(width: 228 * u, height: 128 * u)
        }
    }
}

// MARK: - Questions posées par le système

/// Le menu du compte, et ce qui se confirme.
private struct TVHomeQuestions: ViewModifier {
    @ObservedObject var app: AppModel
    @ObservedObject var store: HostStore
    @ObservedObject var accounts: AccountStore
    @ObservedObject var welcome: WelcomeStore

    private var confirm: StationConfirm? { store.stationConfirm.flatMap { $0.home ? $0 : nil } }

    /// Retirer, se déconnecter, ou « {appareil} est connecté » après « Mettre à jour » du bandeau.
    private var question: TVQuestion? {
        if let r = app.removing {
            return TVQuestion(id: "remove", title: r.question, action: StationText.removeConfirm, cancel: StationText.cancel) { yes in
                app.removing = nil
                if yes { app.remove(r) }
            }
        }
        if let a = app.signingOut {
            return TVQuestion(id: "signout", title: AccountText.signOutQuestion(a.displayName), action: AccountText.signOut, cancel: StationText.cancel) { yes in
                app.signingOut = nil
                if yes { accounts.signOut(a) }
            }
        }
        if let c = confirm {
            return TVQuestion(id: "station", title: c.title, message: c.message, action: c.confirmLabel, cancel: StationText.cancel) { yes in
                store.stationConfirm = nil
                if yes, let host = store.host(c.hostID) { store.updateStationFromBanner(host, force: true) } else { store.cancelStationFromBanner(c.hostID) }
            }
        }
        return nil
    }

    func body(content: Content) -> some View {
        content
            .confirmationDialog(AccountText.buttonName(accounts.accounts), isPresented: $app.accountMenu, titleVisibility: .visible) {
                ForEach(accounts.accounts) { a in
                    let more = accounts.accounts.count > 1 ? " · \(a.displayName)" : ""
                    // Le premier a le focus : celui qui ne change rien.
                    Button(AccountText.manage + more) { app.perform(.manageAccount(a.key)) }
                    Button(AccountText.switchAccount + more) { app.perform(.switchAccount(a.key)) }
                    Button(AccountText.signOut + more, role: .destructive) { app.perform(.signOutAccount(a.key)) }
                }
                Button(StationText.cancel, role: .cancel) {}
            }
            .tvAsk(question)
            // « Hors de chez vous ? » : sans navigateur, « Connecter un compte » ouvre le code.
            .alert(WelcomeText.awayTitle, isPresented: Binding(get: { welcome.away != nil }, set: { if !$0 { welcome.away = nil } }), presenting: welcome.away) { _ in
                Button(accounts.signInTitle) { app.showMainAccountCode(from: .home) }
                Button(WelcomeText.notNow, role: .cancel) {}
            } message: { Text(WelcomeText.awayText($0.name)) }
            // Le bandeau après un appairage, quand sa place est libre.
            .task(id: "\(welcome.pairedPending?.uuidString ?? "")|\(app.selected?.uuidString ?? "")") {
                if let h = app.selected.flatMap(store.host) { welcome.revealPaired(h, stationBanner: store.stationBanner(h) != nil) }
            }
    }
}
