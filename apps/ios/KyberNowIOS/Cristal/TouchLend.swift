// Le prêt vu par l'ami, au doigt (docs/pret.md ; maquettes : « pret.ami.tel ») :
// l'attente de l'hôte, ses réponses, puis la fin, plein cadre sur la dernière
// image. Ce qui s'y dit vient de Pret.swift, comme sur Mac.

import KyberKit
import SwiftUI

/// Un moment du prêt, dans la session de l'ami.
struct TouchLendPage: View {
    let facts: LendFacts
    let layout: TouchLayout
    let stage: StageDirector
    @State private var id = UUID()
    @Environment(\.knUnit) private var u

    var body: some View {
        TouchLendColumn(facts: facts, layout: layout, frame: layout.lend, above: layout.insets.top + 12 * u, bottom: layout.isPhone ? layout.size.height - max(layout.insets.bottom, 16 * u) : layout.lend.maxY) { place, _ in stage.pagePlace(place, owner: id) }
            .onDisappear { stage.pagePlace(nil, owner: id) }
    }
}

/// L'accueil d'un ordinateur prêté : sa page, et de quoi passer aux autres.
struct HomeLent: View {
    let facts: LendFacts
    let board: HomeBoard
    let app: AppModel
    let layout: TouchLayout
    let stage: StageDirector
    @State private var tall: CGFloat = 0
    /// De combien le texte est remonté.
    @State private var raised: CGFloat = 0
    @State private var gate = ListGate()
    @Environment(\.knUnit) private var u

    /// La colonne quand les titres ont leur rangée dessous (maquettes : l'accueil avec ses titres).
    private var beside: CGRect {
        let up = layout.form == .tabletUp, p = layout.point(up ? 60 : 424, up ? 462 : 92)
        return CGRect(x: p.x, y: p.y, width: (up ? 700 : 720) * u, height: (up ? 290 : 368) * u)
    }

    /// Ce qui défile sous le texte : les titres, au téléphone, puis la barre du bas quand la place est comptée.
    private func under(_ shelf: TitleStore.Shelf?, bar: Bool) -> AnyView {
        AnyView(VStack(alignment: .leading, spacing: 0) {
            if let host = board.host, let shelf {
                if layout.isPhone { PhoneTitles(host: host, shelf: shelf, titles: app.titles, off: board.off || app.titlesLent(host.id), app: app).padding(.horizontal, -20 * u).padding(.top, 18 * u) }
                else if layout.form == .lying { LyingTitles(host: host, shelf: shelf, titles: app.titles, off: board.off || app.titlesLent(host.id), app: app).padding(.top, 10 * u) }
            }
            if bar { PhoneBar(app: app).padding(.top, 22 * u).padding(.bottom, 12 * u) }
        })
    }

    /// La hauteur du bloc, quand le texte est remonté de `up`.
    private func zone(_ up: CGFloat) -> CGFloat { max(84 * u, 288 * u - up) }

    var body: some View {
        // En très grand texte, la barre du bas a deux rangées.
        let shelf = board.shelf, tablet = layout.form == .tablet || layout.form == .tabletUp
        // Avec ses titres, sur tablette : la colonne de l'accueil, au-dessus de leur rangée.
        let r = tablet && shelf != nil ? beside : layout.lend, loose = layout.isPhone && (layout.large || layout.size.height < 600), bar = loose ? max(12 * u, layout.insets.bottom) : layout.isPhone ? max(55 * u, tall) + 11 * u + max(24 * u, layout.insets.bottom - 10 * u) : layout.form == .lying ? 0 : 110 * u
        let frame = CGRect(x: r.minX, y: r.minY, width: r.width, height: max(0, min(r.maxY, layout.size.height - bar) - r.minY))
        ZStack(alignment: .topLeading) {
            if layout.isPhone {
                PhoneSwipe(board: board, app: app, stage: stage, top: layout.origin.y + 88 * u, height: zone(raised))
                PhoneTop(app: app, accounts: app.accounts).padding(.horizontal, 12 * u).frame(width: layout.width).frame(maxWidth: .infinity).padding(.top, layout.origin.y + 48 * u)
                if !loose { PhoneBar(app: app).onGeometryChange(for: CGFloat.self) { $0.size.height } action: { tall = $0 }.padding(.horizontal, 10 * u).frame(width: layout.width).padding(.bottom, max(24 * u, layout.insets.bottom - 10 * u))
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom) }
            } else {
                if layout.form == .lying { LyingSwipe(board: board, app: app, place: layout.block(.lend)) }
                TabletFrame(board: board, app: app, layout: layout)
                if tablet, let host = board.host, let shelf {
                    let up = layout.form == .tabletUp
                    TabletTitles(host: host, shelf: shelf, titles: app.titles, off: board.off || app.titlesLent(host.id), app: app, up: up)
                        .padding(.leading, layout.point(up ? 44 : 36, 0).x)
                        .padding(.trailing, up ? 0 : layout.size.width - layout.point(1144, 0).x)
                        .padding(.top, layout.point(0, up ? 760 : 468).y)
                }
            }
            TouchLendColumn(facts: facts, layout: layout, frame: frame, above: layout.isPhone ? layout.origin.y + (88 + 100) * u : layout.form == .tabletUp ? layout.point(0, 120).y : r.minY, bottom: layout.isPhone ? layout.size.height - bar : frame.maxY,
                            block: { place, up in
                                guard layout.isPhone else { return stage.homePlace(place) }
                                raised = up
                                // Dès l'arrivée, sa place à lui, pas celle de l'ordinateur d'avant.
                                stage.homePlace(PhoneZone.lent.block(in: CGRect(x: 0, y: layout.origin.y + 88 * u, width: layout.size.width, height: zone(up)), u: u))
                            }, place: tablet && shelf != nil ? .home(titles: true) : .lend, footer: under(shelf, bar: loose))
                .environment(\.listGate, gate)
                // « Reprendre » devient « Reprendre tout de suite » au même endroit : un double appui ne coupe pas l'ami.
                .onChange(of: [facts.title] + facts.actions.map(\.title), initial: true) { _, now in gate.show(now) }
                // Rendu, la rangée répond de nouveau : pas au doigt déjà parti.
                .onChange(of: board.lentOut) { if let id = board.host?.id { app.titles.settles(id) } }
                // « Tout voir », ouvert au moment du prêt, se ferme et ne revient pas.
                .onAppear { if case let .titles(id) = app.panel, app.titlesLent(id) { app.panel = nil } }
        }
    }
}

/// Au téléphone, centré sous le bloc ; ailleurs, à côté.
struct TouchLendColumn: View {
    let facts: LendFacts
    let layout: TouchLayout
    let frame: CGRect
    /// Le plus haut où le texte peut commencer, quand il ne tient pas sous le bloc.
    let above: CGFloat
    /// Le bas de la page, même quand le haut du cadre est déjà sous l'écran.
    let bottom: CGFloat
    /// La place du bloc, qui suit le texte.
    let block: (_ place: CrystalBlock.Place, _ raised: CGFloat) -> Void
    /// La place du bloc quand tout tient.
    var place = TouchLayout.Page.lend
    /// Ce qui suit le texte et défile avec lui : la barre du bas, quand la place est comptée.
    var footer = AnyView(EmptyView())
    @State private var said: CGFloat = 0
    @State private var buttons: CGFloat = 0
    @State private var low: CGFloat = 0
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var center: Bool { layout.centered }

    var body: some View {
        let needed = said + buttons + low
        let at = center ? layout.lifted(layout.block(place), top: frame.minY, needs: needed, above: above, bottom: bottom) : (top: frame.minY, place: layout.block(place))
        let r = CGRect(x: frame.minX, y: at.top, width: frame.width, height: max(0, bottom - at.top))
        // Trop long : le texte défile, les boutons restent à l'écran, entiers.
        let over = needed > r.height + 1, side: Alignment = center ? .top : .topLeading
        VStack(alignment: center ? .center : .leading, spacing: 0) {
            ScrollView(.vertical) {
                VStack(alignment: center ? .center : .leading, spacing: 0) {
                    Group {
                        if let c = facts.clock { TimelineView(.periodic(from: .now, by: 1)) { words(c, $0.date) } } else { words(nil, .now) }
                    }
                    .modifier(Tallest(height: $said, layout: layout, words: facts.title))
                    if !over { actions }
                    footer.onGeometryChange(for: CGFloat.self) { $0.size.height } action: { low = $0 }
                }
                .frame(width: r.width, alignment: side)
                .frame(minHeight: over ? 0 : r.height, alignment: center ? .top : .leading)
            }
            .knPlainEdges().scrollBounceBehavior(.basedOnSize).modifier(ScrollHint(on: over))
            if over { actions }
        }
        .environment(\.knOutline, kn.lineStrong)
        .frame(width: r.width, height: r.height, alignment: side)
        .offset(x: r.minX, y: r.minY)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .onChange(of: PlaceKey(layout: layout, top: at.top), initial: true) { block(at.place, frame.minY - at.top) }
    }

    private struct PlaceKey: Equatable { let layout: TouchLayout, top: CGFloat }

    @ViewBuilder private var actions: some View {
        if !facts.actions.isEmpty {
            let phone = layout.isPhone
            Group {
                if layout.flat { KNShareRow(spacing: 10 * u, wraps: true, line: 10 * u) { buttonsList } } else if phone { VStack(spacing: 10 * u) { buttonsList } } else {
                    ViewThatFits(in: .horizontal) {
                        HStack(spacing: 10 * u) { buttonsList }
                        VStack(alignment: center ? .center : .leading, spacing: 10 * u) { buttonsList }
                    }
                }
            }
            .padding(.top, (phone ? 22 : 26) * u)
            .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { buttons = $0 }
            .onDisappear { if facts.actions.isEmpty { buttons = 0 } }
        }
    }
    private var buttonsList: some View { ForEach(facts.actions) { JourneyButton(action: $0, layout: layout) } }

    private func words(_ s: String, _ c: LendClock?, _ now: Date) -> String {
        c.map { s.replacingOccurrences(of: "%t", with: LinkFormat.countdown($0.left(now).rounded(.up))) } ?? s
    }

    private func words(_ c: LendClock?, _ now: Date) -> some View {
        let phone = layout.isPhone, align: TextAlignment = center ? .center : .leading, size: CGFloat = phone ? 31 : layout.form == .lying ? 28 : 54
        return VStack(alignment: center ? .center : .leading, spacing: 0) {
            ViewThatFits(in: .horizontal) {
                HStack(alignment: .firstTextBaseline, spacing: 10 * u) {
                    KNDot(state: facts.dot, text: 16 * u).alignmentGuide(.firstTextBaseline) { $0[.bottom] }
                    KNText(facts.state, .body(16, weight: 600), maxLines: 1)
                    if let s = facts.system { KNText(s, .body(), color: kn.muted, maxLines: 1) }
                }
                VStack(alignment: center ? .center : .leading, spacing: 2 * u) {
                    HStack(alignment: .firstTextBaseline, spacing: 10 * u) {
                        KNDot(state: facts.dot, text: 16 * u).alignmentGuide(.firstTextBaseline) { $0[.bottom] }
                        KNText(facts.state, .body(16, weight: 600), align: align)
                    }
                    if let s = facts.system { KNText(s, .body(), color: kn.muted, align: align) }
                }
            }
            .accessibilityElement(children: .combine)
            KNText(words(facts.title, c, now), .title(size, leading: 1.02, tracking: -0.03), wrap: .balance, align: align)
                .padding(.top, 12 * u).padding(.bottom, 14 * u).accessibilityAddTraits(.isHeader)
            if let t = facts.text { KNText(words(t, c, now), .body(phone ? 16.5 : 18), color: kn.textSecond, wrap: center ? .balance : .plain, align: align).frame(maxWidth: 576 * u, alignment: center ? .center : .leading) }
            if let c, facts.bar { LendBar(part: c.part(now), warns: c.warns).frame(maxWidth: (phone ? 260 : 440) * u).frame(height: 12 * u).padding(.top, (phone ? 18 : 22) * u) }
            if facts.working { LendWorking().frame(maxWidth: (phone ? 220 : 300) * u).frame(height: 8 * u).padding(.top, (facts.text == nil ? 14 : 28) * u) }
            if let t = facts.small { KNText(t, .body(), color: kn.muted, align: align).padding(.top, 12 * u) }
        }
        .accessibilityElement(children: .contain)
    }
}

/// « Camille a repris l'ordinateur. » : plein cadre, sur la dernière image, floue et sombre.
struct TouchFarewell: View {
    let facts: LendFarewell
    let picture: CGImage?
    let layout: TouchLayout
    @State private var said: CGFloat = 0
    @State private var buttons: CGFloat = 0

    private var edge: CGFloat { max(20, layout.insets.top, layout.insets.bottom) }
    private var actions: some View {
        let row = layout.isPhone ? AnyLayout(VStackLayout(spacing: 10 * layout.unit)) : AnyLayout(HStackLayout(spacing: 10 * layout.unit))
        return row { ForEach(facts.actions) { JourneyButton(action: $0, layout: layout) } }.padding(.top, 26 * layout.unit)
            .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { buttons = $0 }
    }

    var body: some View {
        ZStack {
            GeometryReader { g in
                if let picture {
                    Image(decorative: picture, scale: 1).resizable().aspectRatio(contentMode: .fill).frame(width: g.size.width, height: g.size.height).clipped()
                        .blur(radius: 18, opaque: true).colorMultiply(Color(white: 0.42)).scaleEffect(1.06)
                } else { KN.color(0x05070A) }
            }
            .clipped().accessibilityHidden(true)
            let room = layout.size.height - 2 * edge, over = said + buttons > room + 1
            VStack(spacing: 0) {
                ScrollView(.vertical) {
                    VStack(spacing: 0) {
                        Group {
                            if let c = facts.clock { TimelineView(.periodic(from: .now, by: 1)) { Words(facts: facts, clock: c, now: $0.date, layout: layout) } } else { Words(facts: facts, clock: nil, now: .now, layout: layout) }
                        }
                        .modifier(Tallest(height: $said, layout: layout, words: facts.title))
                        if !over { actions }
                    }
                    .frame(maxWidth: .infinity, minHeight: over ? 0 : layout.size.height)
                }
                .scrollBounceBehavior(.basedOnSize).modifier(ScrollHint(on: over))
                if over { actions }
            }
            .padding(.vertical, over ? edge : 0)
            .padding(.horizontal, 24 * layout.unit)
            .environment(\.knOutline, KN.color(0xE3EDF0, 0.42))
        }
        // La scène est sombre dans les deux thèmes.
        .knTheme(.spectre, overPicture: true, alwaysDark: true)
        .environment(\.colorScheme, .dark)
    }

    private struct Words: View {
        let facts: LendFarewell
        let clock: LendClock?
        let now: Date
        let layout: TouchLayout
        @Environment(\.kn) private var kn
        @Environment(\.knUnit) private var u
        var body: some View {
            let phone = layout.isPhone, low = layout.form == .lying
            VStack(spacing: 0) {
                KNLogo(size: 22, product: .share, wedge: KN.color(0x1E2832)).padding(.bottom, (low ? 14 : 34) * u)
                KNText(facts.title, .title(phone ? 34 : low ? 30 : 58, leading: 1.06, tracking: -0.03), wrap: .balance, align: .center).accessibilityAddTraits(.isHeader)
                if let t = facts.text {
                    KNText(clock.map { t.replacingOccurrences(of: "%t", with: LinkFormat.countdown($0.left(now).rounded(.up))) } ?? t, .body(phone ? 17 : low ? 16 : 20), color: kn.textSecond, align: .center)
                        .frame(maxWidth: 600 * u).padding(.top, 16 * u)
                }
                if let c = clock { LendBar(part: c.part(now)).frame(maxWidth: (phone ? 260 : 440) * u).frame(height: 12 * u).padding(.top, 22 * u) }
            }
            .accessibilityElement(children: .contain)
        }
    }
}
