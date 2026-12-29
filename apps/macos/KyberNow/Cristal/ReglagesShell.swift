// La charpente des réglages : le menu de gauche, trié par lieu, la recherche,
// et la page. La même pour un ordinateur et pour l'app.

import KyberKit
import SwiftUI

/// Une ligne du menu.
struct RgNavItem: Identifiable {
    let id: String
    let title: String
    let icon: KN.Icon
    var locked = false
}

struct RgNavGroup: Identifiable {
    let id: Int
    /// Le lieu ; nil : pas de titre (réglages de l'app).
    var title: String?
    var computer = false
    let items: [RgNavItem]
}

struct RgShell<Head: View, Page: View>: View {
    let groups: [RgNavGroup]
    let selection: String
    let admin: (() -> Void)?
    /// Les réglages trouvés ; nil : pas de recherche en cours.
    @Binding var query: String
    let hits: [ComputerDesk.Hit]
    let back: () -> Void
    let go: (String) -> Void
    let aim: (ComputerDesk.Hit) -> Void
    /// Vitrine : la page déjà défilée d'autant.
    var scrolled: RgScroll?
    @ViewBuilder let head: () -> Head
    @ViewBuilder let page: (String) -> Page
    @State private var since: Date?
    @FocusState private var searching: Bool
    @Namespace private var space
    @Environment(\.kn) private var kn
    @Environment(\.rgAim) private var aimed
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        GeometryReader { geo in
            #if os(iOS)
            // Au doigt, jamais plus petit que le dessin.
            let u = min(1.4, max(1, min(geo.size.width / 1280, geo.size.height / 800)))
            #else
            let u = min(1.6, max(0.8, min(geo.size.width / 1280, geo.size.height / 800)))
            #endif
            HStack(spacing: 0) {
                rail(u).frame(width: 286 * u)
                    .overlay(alignment: .trailing) { kn.line.frame(width: 1) }
                    .zIndex(1)
                body(u, geo.size)
            }
            #if os(macOS)
            .overlay(alignment: .top) { TitleText().frame(maxWidth: .infinity).accessibilityHidden(true).allowsHitTesting(false) }
            #endif
            .environment(\.knUnit, u)
            .coordinateSpace(.named(KNStage.space))
        }
        .background(KN.Colors.background.color)
        .ignoresSafeArea()
    }

    // MARK: La page

    @ViewBuilder private func body(_ u: CGFloat, _ size: CGSize) -> some View {
        let high = size.height - 40 * u
        let content = KNPage(id: selection, back: back(selection)) { id in
            page(id).padding(EdgeInsets(top: 10 * u, leading: 36 * u, bottom: 56 * u, trailing: 36 * u)).frame(maxWidth: .infinity, alignment: .topLeading)
        }
        Group {
            if let scrolled {
                // La vitrine photographie la page à un endroit précis.
                content.fixedSize(horizontal: false, vertical: true)
                    .background(GeometryReader { g in Color.clear.preference(key: RgHeight.self, value: g.size.height) })
                    .modifier(RgScrolled(to: scrolled, high: high))
            } else {
                ScrollViewReader { proxy in
                    ScrollView { content.id("rg.top") }
                        .coordinateSpace(.named(RgSticky.space))
                        .onChange(of: selection) { _, _ in if aimed == nil { proxy.scrollTo("rg.top", anchor: .top) } }
                        .onChange(of: aimed) { _, id in
                            guard let id else { return }
                            // La page de ce réglage est d'abord en place.
                            DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { withAnimation(reduce ? nil : .easeOut(duration: 0.25)) { proxy.scrollTo(id, anchor: UnitPoint(x: 0, y: 0.35)) } }
                        }
                }
            }
        }
        .frame(height: high)
        .padding(.top, 40 * u)
        .frame(maxWidth: .infinity)
        .environment(\.rgPageHeight, high / u)
        .environment(\.rgMeasures, scrolled != nil)
    }

    @State private var last = 0
    private func rank(_ id: String) -> Int { groups.flatMap(\.items).firstIndex { $0.id == id } ?? -1 }
    private func back(_ id: String) -> Bool { rank(id) < last }

    // MARK: Le menu

    private func rail(_ u: CGFloat) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 4 * u) {
                RgIconButton(icon: .retour, label: rg("retour"), action: back).keyboardShortcut(query.isEmpty ? KeyboardShortcut.cancelAction : nil)
                search(u)
            }
            head().padding(.top, 4 * u)
            ScrollView(showsIndicators: false) {
                VStack(alignment: .leading, spacing: 0) { if query.trimmingCharacters(in: .whitespaces).isEmpty { nav(u) } else { results(u) } }
                    .padding(.horizontal, 4 * u).padding(.bottom, 4 * u)
            }
            .padding(.horizontal, -4 * u)
            .frame(maxHeight: .infinity)
            if let admin { adminRow(u, admin) }
        }
        .padding(EdgeInsets(top: 42 * u, leading: 14 * u, bottom: 10 * u, trailing: 14 * u))
    }

    private func search(_ u: CGFloat) -> some View {
        TextField("", text: $query)
            .textFieldStyle(.plain).focused($searching).focusEffectDisabled()
            .font(Font(KNStyle.custom(15).scaled(u).font())).foregroundStyle(kn.text)
            .background(alignment: .leading) { if query.isEmpty { KNText(rg("chercheC"), .custom(15), color: kn.muted, maxLines: 1).accessibilityHidden(true) } }
            .padding(.leading, 37 * u).padding(.trailing, 10 * u).frame(height: 44 * u)
            .background { let r = RoundedRectangle(cornerRadius: 9 * u, style: .circular); r.fill(kn.band).overlay { r.strokeBorder(kn.line, lineWidth: 1) } }
            .overlay(alignment: .leading) { KNIcon(.loupe, side: KNIcon.side(for: 14) * u, color: kn.muted).padding(.leading, 12 * u) }
            .overlay(alignment: .trailing) {
                if !query.isEmpty { KNPressable(action: { query = "" }) { s in KNIcon(.non, side: KNIcon.side(for: 12) * u, color: s.hover ? kn.text : kn.textSecond).frame(width: 34 * u, height: 44 * u) }.accessibilityLabel(Text(verbatim: rg("effacer"))) }
            }
            .knFocusRing(searching || scrolled != nil && !query.isEmpty, radius: 9 * u)
            .accessibilityLabel(Text(verbatim: rg("cherche")))
            .onSubmit { if let h = hits.first { choose(h) } }
            .onKeyPress(.escape) { guard !query.isEmpty else { return .ignored }; query = ""; return .handled }
            .background { Button("") { searching = true }.keyboardShortcut("f").opacity(0).accessibilityHidden(true) }
    }

    private func choose(_ h: ComputerDesk.Hit) { query = ""; searching = false; last = rank(selection); aim(h) }

    private func nav(_ u: CGFloat) -> some View {
        ForEach(groups) { g in
            if let title = g.title {
                HStack(spacing: 9 * u) {
                    RgScope(computer: g.computer, side: 16 * u)
                    KNText(title, .custom(14, weight: 620, width: 104, leading: 1.06), color: kn.muted, maxLines: 1)
                }
                .padding(.horizontal, 12 * u).frame(minHeight: 32 * u).padding(.top, 4 * u)
                .accessibilityAddTraits(.isHeader)
            }
            // Sans titre de lieu, un peu d'air sous le nom.
            if g.title == nil { Color.clear.frame(height: 10 * u) }
            ForEach(g.items) { item in row(item, u) }
        }
        .animation(reduce ? nil : KN.Motion.markerCurve.animation(KN.Motion.markerDuration), value: selection)
    }

    private func row(_ item: RgNavItem, _ u: CGFloat) -> some View {
        let on = item.id == selection
        return KNPressable(action: { last = rank(selection); go(item.id) }, radius: 9 * u, focusGap: -2) { s in
            HStack(spacing: 13 * u) {
                KNIcon(item.icon, side: KNIcon.side(for: 18) * u, color: on ? kn.accent : kn.muted)
                KNText(item.title, .custom(15.5, weight: 550), color: on || s.hover ? kn.text : kn.textSecond, maxLines: 1).frame(maxWidth: .infinity, alignment: .leading)
                if item.locked { KNIcon(.cadenas, side: KNIcon.side(for: 14) * u, color: kn.faint) }
            }
            .padding(.horizontal, 12 * u).frame(minHeight: 44 * u)
            .background {
                let r = RoundedRectangle(cornerRadius: 9 * u, style: .circular)
                if on { r.fill(kn.relief).overlay { r.strokeBorder(kn.line, lineWidth: 1) }.matchedGeometryEffect(id: "repere", in: space) } else if s.hover { r.fill(kn.surface) }
            }
        }
        .accessibilityLabel(Text(verbatim: item.title)).accessibilityValue(Text(verbatim: item.locked ? String(localized: "Verrouillée") : "")).accessibilityAddTraits(on ? .isSelected : [])
    }

    @ViewBuilder private func results(_ u: CGFloat) -> some View {
        let q = query.trimmingCharacters(in: .whitespaces)
        KNText(hits.isEmpty ? rg("vide", ["q": q]) : hits.count > 1 ? rg("trouves", ["x": "\(hits.count)"]) : rg("trouve1"), .custom(14.5, leading: 1.35), color: kn.muted)
            .padding(EdgeInsets(top: 12 * u, leading: 12 * u, bottom: 6 * u, trailing: 12 * u))
        ForEach(hits) { h in
            KNPressable(action: { choose(h) }, radius: 9 * u, focusGap: -2) { s in
                VStack(alignment: .leading, spacing: 0) {
                    KNText(h.title, .custom(15.5, weight: 620, leading: 1.25))
                    KNText(h.place, .custom(14, weight: 450, leading: 22.5 / 14), color: kn.muted, maxLines: 1)
                }
                .padding(.horizontal, 12 * u).padding(.vertical, 7 * u).frame(maxWidth: .infinity, minHeight: 52 * u, alignment: .leading)
                .background { RoundedRectangle(cornerRadius: 9 * u, style: .circular).fill(s.hover ? kn.surface : .clear) }
            }
            .accessibilityElement(children: .combine)
        }
    }

    private func adminRow(_ u: CGFloat, _ open: @escaping () -> Void) -> some View {
        KNPressable(action: open, radius: 9 * u) { s in
            HStack(spacing: 13 * u) {
                KNIcon(.security, side: KNIcon.side(for: 18) * u, color: kn.muted)
                VStack(alignment: .leading, spacing: 0) {
                    KNText(rg("admin"), .custom(15, weight: 620, leading: 1.2), color: kn.textSecond, maxLines: 1)
                    RgSmall(rg("adminT"), size: 13.5)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                KNIcon(.biais, side: KNIcon.side(for: 13) * u, color: kn.faint)
            }
            .padding(.horizontal, 12 * u).frame(minHeight: 52 * u)
            .background { RoundedRectangle(cornerRadius: 9 * u, style: .circular).fill(s.hover ? kn.surface : .clear) }
        }
        .accessibilityElement(children: .combine)
    }
}

private struct RgHeight: PreferenceKey {
    static let defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = max(value, nextValue()) }
}

/// Où la vitrine photographie une page : à tant de points, ou une ligne à 90 points du haut.
enum RgScroll: Equatable { case by(CGFloat), row(String) }

/// Le haut de chaque ligne, dans la page (vitrine).
struct RgTops: PreferenceKey {
    static let defaultValue: [String: CGFloat] = [:]
    static func reduce(value: inout [String: CGFloat], nextValue: () -> [String: CGFloat]) { value.merge(nextValue()) { a, _ in a } }
}

/// Une page que la vitrine photographie à un endroit précis.
struct RgStillPage<Content: View>: View {
    let to: RgScroll
    let high: CGFloat
    @ViewBuilder let content: () -> Content
    var body: some View {
        content().fixedSize(horizontal: false, vertical: true)
            .background(GeometryReader { g in Color.clear.preference(key: RgHeight.self, value: g.size.height) })
            .modifier(RgScrolled(to: to, high: high))
    }
}

private struct RgScrolled: ViewModifier {
    let to: RgScroll
    let high: CGFloat
    @State private var full: CGFloat = 0
    @State private var tops: [String: CGFloat] = [:]
    @Environment(\.knUnit) private var u
    func body(content: Content) -> some View {
        let want: CGFloat = switch to { case let .by(y): y * u; case let .row(id): (tops[id] ?? 0) - 90 * u }
        content
            .coordinateSpace(.named("rg.content"))
            .onPreferenceChange(RgHeight.self) { full = $0 }
            .onPreferenceChange(RgTops.self) { tops = $0 }
            .offset(y: -min(max(0, want), max(0, full - high)))
            .frame(height: high, alignment: .top)
            .coordinateSpace(.named(RgSticky.space))
            .clipped()
    }
}

/// L'en-tête d'une page : son nom, à qui cela vaut, une phrase.
struct RgHeader<Trailing: View>: View {
    let title: String
    let help: String
    @ViewBuilder let trailing: () -> Trailing
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.rgPhone) private var phone
    var body: some View {
        VStack(alignment: .leading, spacing: (phone ? 4 : 3) * u) {
            HStack(spacing: 14 * u) {
                KNText(title, .title(phone ? 32 : 36, leading: 44 / (phone ? 32 : 36), tracking: -0.028), wrap: .balance, maxLines: phone ? 2 : 1).padding(.leading, (phone ? -0.64 : -0.72) * u).frame(maxWidth: .infinity, minHeight: 44 * u, alignment: .leading).accessibilityAddTraits(.isHeader)
                if !phone { trailing() }
            }
            KNText(help, .custom(16), color: kn.muted)
        }
        .padding(.bottom, 18 * u)
        .knPiece(settles: true)
    }
}

/// À qui vaut la page.
struct RgFor: View {
    let computer: Bool
    let text: String
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        HStack(spacing: 9 * u) {
            RgScope(computer: computer, side: 18 * u)
            KNText(text, .custom(14.5), color: kn.muted, maxLines: 1)
        }
        .fixedSize().accessibilityElement(children: .combine)
    }
}

/// Une page qui ne se règle pas d'ici, et pourquoi.
struct RgLock<Actions: View>: View {
    let title: String
    let text: String
    @ViewBuilder let actions: () -> Actions
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.rgPhone) private var phone
    var body: some View {
        let words = HStack(spacing: (phone ? 12 : 18) * u) {
            KNIcon(.cadenas, side: KNIcon.side(for: 26) * u, color: kn.accent)
            VStack(alignment: .leading, spacing: 2 * u) {
                KNText(title, .strong())
                KNText(text, .custom(15), color: kn.muted).frame(maxWidth: 600 * u, alignment: .leading)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        Group {
            if phone { VStack(alignment: .leading, spacing: 12 * u) { words; RgControls { actions() } } } else { HStack(spacing: 18 * u) { words; HStack(spacing: 10 * u) { actions() }.fixedSize() } }
        }
        .padding(.vertical, 17 * u)
        .overlay(alignment: .top) { kn.lineStrong.frame(height: 1) }.overlay(alignment: .bottom) { kn.lineStrong.frame(height: 1) }
        .padding(.bottom, 20 * u)
        .accessibilityElement(children: .contain)
        .knPiece(settles: true)
    }
}
