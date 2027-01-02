// Ce qui s'ouvre par-dessus l'accueil : une feuille qui monte du bas au
// téléphone, un menu qui naît de son bouton sur iPad, un avis bref. Mouvement :
// docs/mouvement.md, par `KNSurface`.

import KyberKit
import SwiftUI

/// Les feuilles de l'accueil.
enum HomePanel: Equatable {
    case account
    /// « Tout voir » : les jeux et les apps d'un ordinateur.
    case titles(UUID)
    /// Mettre la Station à jour pendant que quelqu'un est connecté.
    case confirm(StationConfirm)
}

// MARK: - La feuille

/// Une feuille : du bas de l'écran au téléphone, au centre ailleurs. Tirée vers
/// le bas par sa poignée ou son titre, elle se ferme.
struct Sheet<Content: View>: View {
    let shown: Bool
    let layout: TouchLayout
    /// Presque tout l'écran, avec sa propre liste qui défile.
    var tall = false
    var gap: CGFloat = 14
    var side: CGFloat = 22
    /// Un contenu qui peut dépasser l'écran : il défile, et reste au-dessus du clavier.
    var scrolls = false
    /// Une question courte : au centre dès que l'écran est couché.
    var card = false
    /// Une fenêtre du prêt : pas de poignée, le titre plus haut, le geste du bas plus loin.
    var plain = false
    let close: () -> Void
    @ViewBuilder let content: () -> Content
    @State private var pulled: CGFloat = 0
    @State private var keyboard: CGFloat = 0
    @State private var needed: CGFloat = 0
    /// Trop haute pour l'écran : ses boutons restent en bas, et leur hauteur.
    @State private var pins = false
    @State private var buttons: CGFloat = 0
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.accessibilityReduceMotion) private var reduce

    private var low: Bool { layout.isPhone || layout.form == .lying && !card }

    var body: some View {
        ZStack(alignment: low ? .bottom : .center) {
            if shown {
                KN.color(0x05070A, kn.dark ? 0.64 : 0.58)
                    .onTapGesture(perform: close)
                    .transition(.opacity.animation(.linear(duration: reduce ? 0.09 : 0.18)))
                    .accessibilityHidden(true)
            }
            KNSurface(shown: shown, from: low ? CGRect(x: 0, y: layout.size.height, width: layout.size.width, height: 0) : nil, radius: low ? 24 : KN.Radius.card, gone: { pulled = 0 }) {
                panel
            }
            .offset(y: pulled)
            .padding(.bottom, scrolls ? keyboard : 0)
        }
        // En bas aussi pendant qu'elle se ferme, son voile déjà parti.
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: low ? .bottom : .center)
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillChangeFrameNotification)) { n in
            guard scrolls, let f = (n.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? NSValue)?.cgRectValue else { return }
            withAnimation(.easeOut(duration: 0.25)) { keyboard = f.height < 80 ? 0 : max(0, layout.size.height - f.minY) }
        }
        .accessibilityAction(.escape, close)
    }

    private var panel: some View {
        let r = (low ? 24 : 16) * u, edge = (low ? side : max(side, 36)) * u
        let shape = UnevenRoundedRectangle(topLeadingRadius: r, bottomLeadingRadius: low ? 0 : r, bottomTrailingRadius: low ? 0 : r, topTrailingRadius: r, style: .circular)
        let most = layout.size.height - keyboard - max(layout.insets.top + 17 * u, 24), under = tall ? 0 : low ? (keyboard > 0 ? 16 * u : max(36 * u, layout.insets.bottom + 2 * u)) : 28 * u
        return Group {
            let inside = VStack(alignment: .leading, spacing: gap * u, content: content)
                .padding(EdgeInsets(top: (plain ? 28 : 34) * u, leading: edge, bottom: pins && buttons > 1 ? 10 * u : plain && keyboard == 0 ? max(under, 42 * u) : under, trailing: edge))
            if scrolls || layout.large {
                // Ses boutons pas encore mesurés en bas : elle reste comme elle est.
                let low = pins ? buttons : 0, over = pins && buttons < 1 || needed + low > most + 1
                ScrollView(.vertical) { inside.onGeometryChange(for: CGFloat.self) { $0.size.height } action: { needed = $0 } }
                    .environment(\.knSheetPins, pins)
                    .scrollBounceBehavior(.basedOnSize).modifier(ScrollHint(on: over))
                    .frame(height: max(0, min(needed > 0 ? needed : most, most - low)))
                    .padding(.bottom, low)
                    .overlayPreferenceValue(SheetButtonsKey.self, alignment: .bottom) { row in
                        if pins, let row {
                            row.padding(EdgeInsets(top: 10 * u, leading: edge, bottom: under, trailing: edge))
                                .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { buttons = $0 }
                        }
                    }
                    .onChange(of: over, initial: true) { _, on in pins = on }
            } else { inside }
        }
            .frame(maxWidth: low ? layout.width : 560 * u, alignment: .leading)
            .frame(height: tall ? layout.size.height - (low ? max(layout.insets.top + 17 * u, 24) : 120 * u) : nil, alignment: .top)
            .overlay(alignment: .top) { if low { handle.opacity(plain ? 0 : 1) } }
            .background {
                shape.fill(kn.surface).overlay { shape.strokeBorder(kn.line, lineWidth: 1) }
                    // Tirée vers le haut, elle ne laisse pas voir dessous.
                    .overlay(alignment: .bottom) { if low { Rectangle().fill(kn.surface).frame(height: 120 * u).offset(y: 120 * u) } }
            }
            .contentShape(Rectangle())
            .accessibilityElement(children: .contain)
            .accessibilityAddTraits(.isModal)
    }

    private var handle: some View {
        Color.clear.frame(height: (tall ? 60 : 72) * u).contentShape(Rectangle())
            .overlay(alignment: .top) { RoundedRectangle(cornerRadius: 3 * u, style: .circular).fill(kn.lineStrong).frame(width: 38 * u, height: 5 * u).padding(.top, 10 * u) }
            .gesture(DragGesture(minimumDistance: 4, coordinateSpace: .global)
                .onChanged { g in pulled = g.translation.height > 0 ? g.translation.height : g.translation.height * 0.18 }
                .onEnded { g in
                    if g.translation.height > 110 || g.predictedEndTranslation.height > 260 { close() }
                    else { withAnimation(reduce ? nil : KN.Curves.out.animation(240)) { pulled = 0 } }
                })
            .accessibilityElement()
            .accessibilityLabel(Text(verbatim: Ecran.link("start.common.close")))
            .accessibilityAddTraits(.isButton)
            .accessibilityAction { close() }
    }
}

/// Les feuilles de l'accueil, une à la fois ; la dernière garde son contenu le temps de se fermer.
struct PanelLayer: View {
    @ObservedObject var app: AppModel
    let layout: TouchLayout
    @State private var last: HomePanel?

    private var asked: HomePanel? {
        app.panel ?? app.store.stationConfirm.flatMap { $0.home ? .confirm($0) : nil }
    }

    var body: some View {
        let now = asked, shown = now ?? last
        ZStack {
            Sheet(shown: now == .account, layout: layout, gap: 2, side: 14, close: close) { AccountSheet(app: app, accounts: app.accounts, close: close) }
            if case let .titles(id)? = shown, let host = app.store.host(id) {
                Sheet(shown: { if case .titles? = now { true } else { false } }(), layout: layout, tall: true, gap: 0, side: 20, close: close) {
                    AllTitles(host: host, titles: app.titles, layout: layout)
                }
            }
            if case let .confirm(c)? = shown {
                Sheet(shown: { if case .confirm? = now { true } else { false } }(), layout: layout, card: true, close: close) { ConfirmSheet(confirm: c, app: app, phone: layout.isPhone, close: close) }
            }
        }
        .allowsHitTesting(now != nil)
        // Prêté, ou plus de liste : « Tout voir » se ferme pour de bon.
        .onChange(of: gone, initial: true) { _, g in if g { app.panel = nil } }
        .onChange(of: now) { _, n in if let n { last = n } }
    }

    private var gone: Bool {
        guard case let .titles(id)? = app.panel else { return false }
        return app.store.lends[id]?.isLent == true || app.titles.shelves[id] == nil
    }

    private func close() {
        if let c = app.store.stationConfirm, c.home {
            app.store.stationConfirm = nil
            app.store.cancelStationFromBanner(c.hostID)
        }
        app.panel = nil
    }
}

/// Le compte : qui, puis changer, gérer, se déconnecter.
private struct AccountSheet: View {
    let app: AppModel
    @ObservedObject var accounts: AccountStore
    let close: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        if accounts.accounts.isEmpty {
            VStack(alignment: .leading, spacing: 2 * u) {
                KNText(Ecran.link("start.accountHint.findYourComputersEverywhere"), .strong()).accessibilityAddTraits(.isHeader)
                KNText(Ecran.link("start.accountHint.onAllYourDevicesEven"), .body(14.5), color: kn.muted)
            }
            .padding(EdgeInsets(top: 10 * u, leading: 14 * u, bottom: 12 * u, trailing: 14 * u)).knItem()
            KNMenuRow(accounts.signInTitle, icon: .accounts, height: 52) { close(); accounts.signInMain() }
            KNMenuRow(Ecran.link("start.account.createAnAccount"), icon: .plus, height: 52) { close(); app.welcome.createAccount() }
        }
        ForEach(accounts.accounts) { account in
            VStack(alignment: .leading, spacing: 0) {
                KNText(account.displayName, .strong(), maxLines: 1)
                if !account.email.isEmpty, account.email != account.displayName { KNText(account.email, .body(14.5), color: kn.muted, maxLines: 1) }
            }
            .padding(EdgeInsets(top: 10 * u, leading: 14 * u, bottom: 12 * u, trailing: 14 * u))
            .frame(maxWidth: .infinity, alignment: .leading)
            .overlay(alignment: .bottom) { Rectangle().fill(kn.line).frame(height: 1) }
            .padding(.bottom, 4 * u)
            .knItem()
            row(Ecran.link("home.accountMenu.manage"), .reglages, .manageAccount(account.key))
            row(Ecran.link("home.accountMenu.switch"), .accounts, .switchAccount(account.key))
            row(Ecran.link("home.accountMenu.signOut"), .retour, .signOutAccount(account.key))
        }
    }

    private func row(_ title: String, _ icon: KN.Icon, _ action: MenuAction) -> some View {
        KNMenuRow(title, icon: icon, height: 52) { close(); app.perform(action) }
    }
}

/// Quelqu'un est connecté : « Mettre à jour quand même » ?
private struct ConfirmSheet: View {
    let confirm: StationConfirm
    let app: AppModel
    let phone: Bool
    let close: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        let align: TextAlignment = phone ? .center : .leading
        KNText(confirm.title, .title(phone ? 25 : 26), wrap: .balance, align: align).frame(maxWidth: .infinity, alignment: phone ? .center : .leading).accessibilityAddTraits(.isHeader).knItem()
        KNText(confirm.message, .body(), color: kn.textSecond, align: align).frame(maxWidth: .infinity, alignment: phone ? .center : .leading).padding(.top, -4 * u).knItem()
        let rows = phone ? AnyLayout(VStackLayout(spacing: 10 * u)) : AnyLayout(HStackLayout(spacing: 10 * u))
        SheetButtons { rows {
            KNButton(confirm.confirmLabel, kind: .primary, size: .large, wide: phone) {
                app.store.stationConfirm = nil
                if let host = app.store.host(confirm.hostID) { app.store.updateStationFromBanner(host, force: true) }
            }
            KNButton(Ecran.link("start.common.cancel"), size: .large, wide: phone, action: close).keyboardShortcut(.cancelAction)
        }
        .fixedSize(horizontal: !phone, vertical: true) }
        .padding(.top, (phone ? 5.7 : 12) * u)
        .knItem()
    }
}

// MARK: - Tout voir

/// Tous les titres d'un ordinateur : on cherche, on choisit une origine, on met en favori.
private struct AllTitles: View {
    let host: Host
    @ObservedObject var titles: TitleStore
    let layout: TouchLayout
    @State private var query = ""
    @State private var source = ""
    @State private var since: Date?
    @FocusState private var typing: Bool
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var all: [GameTitle] { titles.ordered(host.id) }
    private var marked: Bool {
        #if DEBUG
        TouchVitrine.on && !query.isEmpty
        #else
        false
        #endif
    }

    private var shown: [GameTitle] {
        let q = Self.plain(query)
        return all.filter { (source.isEmpty || $0.origin == source) && (q.isEmpty || Self.plain($0.name).contains(q)) }
    }

    static func plain(_ s: String) -> String {
        s.trimmingCharacters(in: .whitespaces).folding(options: [.diacriticInsensitive, .caseInsensitive], locale: nil)
    }

    var body: some View {
        let list = shown
        HStack(spacing: 10 * u) {
            KNText(Ecran.link(all.allSatisfy(\.isApp) ? "titles.apps" : "titles.mixte"), .title(25), maxLines: 1).layoutPriority(1).accessibilityAddTraits(.isHeader)
            Spacer(minLength: 0)
            KNText(list.count == 1 ? Ecran.link("titles.countOne") : Ecran.link("titles.count", ["x": "\(list.count)"]), .body(), color: kn.muted, maxLines: 1)
        }
        .padding(.bottom, 14 * u)
        .knItem()
        #if DEBUG
        .onAppear { if TouchVitrine.on { (query, source) = (TouchVitrineState.query, TouchVitrineState.source) } }
        #endif
        KNField(prompt: Ecran.link("titles.chercher"), text: $query, icon: .loupe, marked: marked)
            .focused($typing)
            .submitLabel(.search)
            .knItem()
        sources.padding(.top, 12 * u).padding(.horizontal, -20 * u).knItem()
        Group { if list.isEmpty { nothing } else { grid(list) } }
            .onChange(of: list.map(\.id)) { titles.settles(host.id) }
    }

    private var sources: some View {
        ScrollView(.horizontal) {
            KNChoice(label: Ecran.link("titles.source"),
                     options: [.init(id: "", title: Ecran.link("titles.sources.tout"))] + origins.map { .init(id: $0, title: Ecran.link("titles.sources.\($0)")) },
                     selection: source) { source = $0; since = .now }
                .fixedSize()
                .padding(.horizontal, 20 * u)
        }
        #if DEBUG
        .modifier(VitrineScroll(offset: TouchVitrineState.sources))
        #endif
        .scrollIndicators(.hidden)
        .knPlainEdges()
    }

    /// Les origines présentes, dans l'ordre des maquettes.
    private var origins: [String] {
        let have = Set(all.map(\.origin))
        return ["steam", "epic", "gog", "ubisoft", "app"].filter(have.contains)
    }

    private func grid(_ list: [GameTitle]) -> some View {
        let columns = max(3, Int((layout.width / u) / 130)), gap: CGFloat = 14
        let width = ((min(layout.width, layout.isPhone ? layout.width : 560 * u) / u - 40) - CGFloat(columns - 1) * gap) / CGFloat(columns)
        return ScrollView(.vertical) {
            VStack(spacing: 0) {
            LazyVGrid(columns: Array(repeating: GridItem(.fixed(width * u), spacing: gap * u, alignment: .bottom), count: columns), alignment: .leading, spacing: 18 * u) {
                ForEach(Array(list.enumerated()), id: \.element.id) { i, t in
                    GridTitle(title: t, width: width, favorite: titles.isFavorite(t, of: host.id), only: !titles.opens(host.id)) { titles.choose(t, host.id) } star: { titles.star(t, of: host.id) }
                        .modifier(OnlySeen(on: !titles.opens(host.id)))
                        .knListItem(i, since: since)
                }
            }
            .padding(EdgeInsets(top: 4 * u, leading: 20 * u, bottom: 0, trailing: 20 * u))
            if let note = titles.note(host.id) {
                KNText(note, .body(15), color: kn.muted).frame(maxWidth: .infinity, alignment: .leading).padding(EdgeInsets(top: 24 * u, leading: 20 * u, bottom: 0, trailing: 20 * u))
            }
            Color.clear.frame(height: max(38.7 * u, layout.insets.bottom))
            }
        }
        #if DEBUG
        .modifier(VitrineScroll(offset: TouchVitrineState.list, axis: .vertical))
        #endif
        .scrollIndicators(.hidden)
        .knPlainEdges()
        .scrollDismissesKeyboard(.immediately)
        .padding(.horizontal, -20 * u)
        .padding(.top, 14 * u)
    }

    private var nothing: some View {
        VStack(spacing: 16 * u) {
            KNText(Ecran.link("titles.aucun", ["q": query]), .strong(), align: .center)
            KNButton(Ecran.link("titles.effacer")) { query = ""; source = "" }.fixedSize()
        }
        .frame(maxWidth: .infinity)
        .padding(.top, 88 * u)
    }
}

private struct GridTitle: View {
    let title: GameTitle
    let width: CGFloat
    let favorite: Bool
    /// Un invité voit, sans ouvrir ni mettre en favori.
    var only = false
    let open: () -> Void
    let star: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        let radius: CGFloat = title.isApp ? 0.22 * width : 9
        KNPressable(action: open, radius: 11 * u, focusGap: 4) { _ in
            VStack(alignment: .leading, spacing: 0) {
                Cover(title: title, width: width, radius: radius)
                    .knShadow(RoundedRectangle(cornerRadius: radius * u, style: .circular), KN.color(0x05070A, kn.dark ? 0.36 : 0.32), blur: 22 * u, y: 8 * u)
                VStack(alignment: .leading, spacing: 1 * u) {
                    KNText(title.name, .custom(14.5, weight: 600, leading: 1.2), maxLines: 1)
                    KNText(title.source, .body(14), color: kn.muted, maxLines: 1).padding(.trailing, 22 * u)
                }
                .padding(.top, 9 * u)
                .padding(.leading, 2 * u)
            }
            .frame(width: width * u, alignment: .leading)
            .padding(.leading, 0)
        }
        .overlay(alignment: .bottomTrailing) {
            if !only { KNPressable(action: star, radius: 9 * u, focusGap: -8) { _ in
                // Pleine, elle garde son contour : la même taille que vide.
                KNIcon(.etoile, side: KNIcon.side(for: 15) * u, color: favorite ? kn.accent : kn.muted)
                    .background { if favorite { KNIcon(.etoile, side: KNIcon.side(for: 15) * u, color: kn.accent, filled: true) } }
                    .frame(width: 44 * u, height: 44 * u)
            }
            .offset(x: 14 * u, y: 13 * u)
            .accessibilityLabel(Text(verbatim: Ecran.link(favorite ? "titles.retirer" : "titles.mettre", ["t": title.name])))
            .accessibilityAddTraits(favorite ? .isSelected : []) }
        }
        .accessibilityElement(children: .contain)
    }
}

// MARK: - Les menus de l'iPad

/// Le compte et « Ajouter ou rejoindre », chacun né de son bouton.
struct HomeMenus: View {
    @ObservedObject var app: AppModel
    let layout: TouchLayout
    @Environment(\.knCommands) private var commands
    @Environment(\.knUnit) private var u

    var body: some View {
        ZStack(alignment: .topLeading) {
            if app.menu != nil {
                Color.clear.contentShape(Rectangle()).onTapGesture { app.menu = nil }.accessibilityHidden(true)
            }
            menu(.account, "account") { AccountMenu(app: app, accounts: app.accounts) { app.menu = nil } }
            menu(.add, "add") {
                VStack(spacing: 0) {
                    KNMenuRow(Ecran.link("home.add"), icon: .plus) { app.menu = nil; app.add() }
                    KNMenuRow(Ecran.link("home.join"), icon: .code) { app.menu = nil; app.join() }
                    KNMenuRow(Ecran.link("phone.home.scan"), icon: .scan) { app.menu = nil; app.scan() }
                    if !app.near.computers.isEmpty { KNMenuRow(Ecran.link("titles.useAsDisplay.menu"), icon: .ecranplus) { app.menu = nil; app.near.offering = true } }
                }
                .padding(6 * u)
                .frame(width: 326 * u)
                .knPanel()
                .accessibilityElement(children: .contain)
                .accessibilityLabel(Text(verbatim: Ecran.link("titles.plus")))
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .allowsHitTesting(app.menu != nil)
    }

    /// Sous sa commande si elle est en haut, au-dessus sinon ; collé à son bord droit.
    private func menu<C: View>(_ which: HomeMenu, _ name: String, @ViewBuilder _ content: @escaping () -> C) -> some View {
        let from = commands.frames[name] ?? .zero, high = from.midY < layout.size.height / 2
        return KNSurface(shown: app.menu == which, from: from, content: content)
            .shadow(color: KN.color(0x05070A, 0.3), radius: 26 * u, y: 14 * u)
            .padding(.trailing, max(12, layout.size.width - from.maxX))
            .padding(high ? .top : .bottom, high ? from.maxY + 6 * u : layout.size.height - from.minY + 6 * u)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: high ? .topTrailing : .bottomTrailing)
    }
}

enum HomeMenu { case account, add }

// MARK: - L'avis

/// Un mot bref : sous la barre d'état au téléphone, en bas sur iPad.
struct NoticeLayer: View {
    @ObservedObject var app: AppModel
    let layout: TouchLayout
    @Environment(\.knUnit) private var u

    var body: some View {
        let top = layout.isPhone || layout.form == .lying
        KNSurface(shown: app.toast != nil, radius: KN.Radius.window) {
            KNNotice(text: app.toast ?? app.lastToast, icon: app.toastWarning ? .aide : app.toastIcon, warning: app.toastWarning, size: layout.isPhone ? 15 : 16)
        }
        .padding(.horizontal, 20 * u)
        .padding(top ? .top : .bottom, top ? max(layout.point(0, layout.isPhone ? 58 : 14).y, 12) : 104 * u)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: top ? .top : .bottom)
        .allowsHitTesting(false)
    }
}
