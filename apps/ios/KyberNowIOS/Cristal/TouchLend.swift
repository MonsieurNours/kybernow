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

    var body: some View {
        TouchLendColumn(facts: facts, layout: layout, frame: layout.lend)
            .onChange(of: layout, initial: true) { _, l in stage.pagePlace(l.block(.lend), owner: id) }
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
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        let r = layout.lend, bar = layout.isPhone ? (55 + 11) * u + max(24 * u, layout.insets.bottom - 10 * u) : layout.form == .lying ? 0 : 110 * u
        let up = layout.form == .tabletUp, wide = layout.form != .lying && !layout.isPhone, row = board.shelf != nil
        // Avec ses titres dessous, la page prend les places de l'accueil.
        let p = layout.point(up ? 60 : 424, up ? 462 : 92)
        let frame = wide && row ? CGRect(x: p.x, y: p.y, width: (up ? 700 : 720) * u, height: (up ? 288 : 366) * u)
            : CGRect(x: r.minX, y: r.minY, width: r.width, height: max(0, min(r.maxY, layout.size.height - bar) - r.minY))
        ZStack(alignment: .topLeading) {
            if layout.isPhone {
                PhoneSwipe(board: board, app: app, stage: stage, top: layout.origin.y + 88 * u, height: 288 * u)
                PhoneTop(app: app, accounts: app.accounts).padding(.horizontal, 12 * u).frame(width: layout.width).frame(maxWidth: .infinity).padding(.top, layout.origin.y + 48 * u)
                PhoneBar(app: app).padding(.horizontal, 10 * u).frame(width: layout.width).padding(.bottom, max(24 * u, layout.insets.bottom - 10 * u))
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
            } else {
                if layout.form == .lying { LyingSwipe(board: board, app: app, place: layout.block(.lend)) }
                TabletFrame(board: board, app: app, layout: layout)
            }
            TouchLendColumn(facts: facts, layout: layout, frame: frame, under: row && !wide ? AnyView(titles) : nil)
            if row, wide, let host = board.host, let shelf = board.shelf {
                TabletTitles(host: host, shelf: shelf, titles: app.titles, off: board.off, app: app, up: up)
                    .padding(.leading, layout.point(up ? 44 : 36, 0).x)
                    .padding(.trailing, up ? 0 : layout.size.width - layout.point(1144, 0).x)
                    .padding(.top, layout.point(0, up ? 760 : 468).y)
            }
        }
        .onChange(of: layout, initial: true) { _, l in stage.homePlace(l.block(wide && row ? .home(titles: true) : .lend)) }
        // Rendu, la rangée répond de nouveau : pas au doigt déjà parti.
        .onChange(of: board.lentOut) { if let id = board.host?.id { app.titles.settles(id) } }
        .onChange(of: row) { _, on in if wide { stage.homePlace(layout.block(on ? .home(titles: true) : .lend), moving: true) } }
    }

    /// Au téléphone, après les boutons : ses jeux et ses apps ; prêté, pourquoi rien ne s'ouvre.
    @ViewBuilder private var titles: some View {
        if let host = board.host, let shelf = board.shelf {
            VStack(spacing: 0) {
                if board.lentOut || !app.titles.opens(host.id) {
                    KNText(Ecran.link(app.titles.opens(host.id) ? "titles.prete" : "titles.inviteT", ["personne": host.name]), .body(15), color: kn.muted, wrap: .balance, align: .center)
                }
                PhoneTitles(host: host, shelf: shelf, titles: app.titles, off: board.off, app: app, lent: board.lentOut)
            }
            .padding(.top, 26 * u)
        }
    }
}

/// Au téléphone, centré sous le bloc ; ailleurs, à côté.
struct TouchLendColumn: View {
    let facts: LendFacts
    let layout: TouchLayout
    let frame: CGRect
    /// Ce qui suit les boutons, dans la même page.
    var under: AnyView?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var center: Bool { layout.centered }

    var body: some View {
        let r = frame
        ScrollView(.vertical) {
            VStack(spacing: 0) {
                if let c = facts.clock { TimelineView(.periodic(from: .now, by: 1)) { column(c, $0.date) } } else { column(nil, .now) }
                under
            }
            .frame(width: r.width, alignment: center ? .top : .topLeading)
            .frame(minHeight: r.height, alignment: center ? .top : .leading)
        }
        .scrollIndicators(.hidden).knPlainEdges().scrollBounceBehavior(.basedOnSize)
        .frame(width: r.width, height: r.height)
        .offset(x: r.minX, y: r.minY)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    private func words(_ s: String, _ c: LendClock?, _ now: Date) -> String {
        c.map { s.replacingOccurrences(of: "%t", with: LinkFormat.countdown($0.left(now).rounded(.up))) } ?? s
    }

    private func column(_ c: LendClock?, _ now: Date) -> some View {
        let phone = layout.isPhone, align: TextAlignment = center ? .center : .leading, size: CGFloat = phone ? 31 : layout.form == .lying ? 28 : 54
        return VStack(alignment: center ? .center : .leading, spacing: 0) {
            HStack(alignment: .firstTextBaseline, spacing: 10 * u) {
                KNDot(state: facts.dot, text: 16 * u).alignmentGuide(.firstTextBaseline) { $0[.bottom] }
                KNText(facts.state, .body(16, weight: 600), maxLines: 1)
                if let s = facts.system { KNText(s, .body(), color: kn.muted, maxLines: 1) }
            }
            .accessibilityElement(children: .combine)
            KNText(words(facts.title, c, now), .title(size, leading: 1.02, tracking: -0.03), wrap: .balance, align: align)
                .padding(.top, 12 * u).padding(.bottom, 14 * u).accessibilityAddTraits(.isHeader)
            if let t = facts.text { KNText(words(t, c, now), .body(phone ? 16.5 : 18), color: kn.textSecond, wrap: center ? .balance : .plain, align: align).frame(maxWidth: 576 * u) }
            if let c, facts.bar { LendBar(part: c.part(now), warns: c.warns).frame(width: (phone ? 260 : 440) * u, height: 12 * u).padding(.top, (phone ? 18 : 22) * u) }
            if facts.working { LendWorking().frame(width: (phone ? 220 : 300) * u, height: 8 * u).padding(.top, (facts.text == nil ? 14 : 28) * u) }
            if let t = facts.small { KNText(t, .body(), color: kn.muted, align: align).padding(.top, 12 * u) }
            if !facts.actions.isEmpty {
                let row = phone ? AnyLayout(VStackLayout(spacing: 10 * u)) : AnyLayout(HStackLayout(spacing: 10 * u))
                row { ForEach(facts.actions) { JourneyButton(action: $0, layout: layout) } }.padding(.top, (phone ? 22 : 26) * u)
            }
        }
        .environment(\.knOutline, kn.lineStrong)
        .accessibilityElement(children: .contain)
    }
}

/// « Camille a repris l'ordinateur. » : plein cadre, sur la dernière image, floue et sombre.
struct TouchFarewell: View {
    let facts: LendFarewell
    let picture: CGImage?
    let layout: TouchLayout

    var body: some View {
        ZStack {
            GeometryReader { g in
                if let picture {
                    Image(decorative: picture, scale: 1).resizable().aspectRatio(contentMode: .fill).frame(width: g.size.width, height: g.size.height).clipped()
                        .blur(radius: 18, opaque: true).colorMultiply(Color(white: 0.42)).scaleEffect(1.06)
                } else { KN.color(0x05070A) }
            }
            .clipped().accessibilityHidden(true)
            ScrollView(.vertical) {
                Group {
                    if let c = facts.clock { TimelineView(.periodic(from: .now, by: 1)) { Words(facts: facts, clock: c, now: $0.date, layout: layout) } } else { Words(facts: facts, clock: nil, now: .now, layout: layout) }
                }
                .frame(maxWidth: .infinity, minHeight: layout.size.height)
            }
            .scrollIndicators(.hidden).scrollBounceBehavior(.basedOnSize)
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
                if let c = clock { LendBar(part: c.part(now)).frame(width: (phone ? 260 : 440) * u, height: 12 * u).padding(.top, 22 * u) }
                let row = phone ? AnyLayout(VStackLayout(spacing: 10 * u)) : AnyLayout(HStackLayout(spacing: 10 * u))
                row { ForEach(facts.actions) { JourneyButton(action: $0, layout: layout) } }.padding(.top, 26 * u)
            }
            .padding(.horizontal, 24 * u)
            .environment(\.knOutline, KN.color(0xE3EDF0, 0.42))
            .accessibilityElement(children: .contain)
        }
    }
}
