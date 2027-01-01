// Les réglages au téléphone (maquettes : scène « phoneset ») : une page qui
// liste les rubriques, et chaque rubrique sur la sienne. Les pages sont celles
// du Mac (Reglages*.swift), dans leur forme à une colonne (`\.rgPhone`). Sur
// un iPad large, la charpente du Mac : le menu à gauche, la page à droite.

import KyberKit
import SwiftUI

struct SettingsFrame<Head: View, Page: View>: View {
    let groups: [RgNavGroup]
    /// Ce que vaut chaque lieu, sous son nom.
    var notes: [Int: String] = [:]
    /// Le nom écrit sur le retour, depuis une rubrique.
    let home: String
    /// nil : la liste des rubriques.
    @Binding var section: String?
    /// Celle qu'ouvre un iPad large, qui montre toujours une page.
    let first: String
    let admin: (() -> Void)?
    @Binding var query: String
    let hits: [ComputerDesk.Hit]
    let aim: (ComputerDesk.Hit) -> Void
    let close: () -> Void
    let size: CGSize
    let insets: EdgeInsets
    var scrolled: RgScroll?
    @ViewBuilder let head: () -> Head
    @ViewBuilder let page: (String) -> Page

    /// Assez de place pour le menu et une page côte à côte.
    static func wide(_ size: CGSize) -> Bool { size.width >= 1000 && size.height >= 560 }

    var body: some View {
        if Self.wide(size) {
            RgShell(groups: groups, selection: section ?? first, admin: admin, query: $query, hits: hits, back: close, go: { section = $0 }, aim: aim, scrolled: scrolled, head: head, page: page)
        } else {
            SettingsList(groups: groups, notes: notes, home: home, section: $section, admin: admin, query: $query, hits: hits, aim: aim, close: close, size: size, insets: insets, scrolled: scrolled, head: head, page: page)
        }
    }
}

private struct SettingsList<Head: View, Page: View>: View {
    let groups: [RgNavGroup]
    let notes: [Int: String]
    let home: String
    @Binding var section: String?
    let admin: (() -> Void)?
    @Binding var query: String
    let hits: [ComputerDesk.Hit]
    let aim: (ComputerDesk.Hit) -> Void
    let close: () -> Void
    let size: CGSize
    let insets: EdgeInsets
    let scrolled: RgScroll?
    let head: () -> Head
    let page: (String) -> Page
    @State private var place: CGFloat = 0
    @StateObject private var inner = RgInner()
    /// Hauteur du bouton gardé en bas.
    @State private var foot: CGFloat = 0
    @FocusState private var searching: Bool
    @AccessibilityFocusState private var spoken: Bool
    @Environment(\.kn) private var kn
    @Environment(\.dynamicTypeSize) private var type
    @Environment(\.rgAim) private var aimed
    @Environment(\.accessibilityReduceMotion) private var reduce

    /// Le texte grandit avec le réglage du système ; les marges restent.
    private var u: CGFloat { min(1.6, max(1, type.knScale)) }
    private static var start: String { "début" }
    /// Une page se lit sur la largeur d'un grand téléphone, même sur iPad.
    private var width: CGFloat { min(size.width - insets.leading - insets.trailing, 640) }

    var body: some View {
        let top = max(insets.top, size.height < 560 ? 12 : 48)
        ZStack(alignment: .top) {
            KNPage(id: section ?? "", back: section == nil) { id in
                sheet(id, high: size.height - top)
            }
            .frame(width: size.width, height: size.height - top, alignment: .top)
            .padding(.top, top)
        }
        .frame(width: size.width, height: size.height, alignment: .top)
        .background(KN.Colors.background.color)
        .environment(\.knUnit, u)
        .environment(\.rgPhone, true)
        .environment(\.rgPageHeight, (size.height - top) / u)
        .environment(\.rgMeasures, scrolled != nil)
        .environmentObject(inner)
        .accessibilityAction(.escape) { goBack() }
        // Le geste du système : du bord gauche, revenir d'une page.
        .simultaneousGesture(DragGesture(minimumDistance: 24).onEnded { g in
            guard g.startLocation.x < 28, g.translation.width > 70, abs(g.translation.height) < 80 else { return }
            goBack()
        })
        .onChange(of: section) { _, _ in spoken = true }
    }

    private func goBack() { if let b = inner.back { b() } else if section == nil { close() } else { section = nil } }

    @ViewBuilder private func sheet(_ id: String, high: CGFloat) -> some View {
        let content = VStack(alignment: .leading, spacing: 0) {
            if id.isEmpty { menu } else {
                back(inner.back == nil ? home : rg("section.\(id).title")) { goBack() }
                page(id)
            }
        }
        .padding(EdgeInsets(top: 0, leading: 20, bottom: max(44, insets.bottom + 10), trailing: 20))
        .frame(width: width, alignment: .topLeading)
        .frame(maxWidth: .infinity)
        if let scrolled { RgStillPage(to: scrolled, high: high) { content } } else {
            // Un écran de plus, en grand texte : son bouton principal reste en bas, entier ; le texte défile.
            let pins = inner.back != nil && u > 1
            ScrollViewReader { proxy in
                ScrollView { content.id(Self.start) }
                    .environment(\.knSheetPins, pins)
                    .padding(.bottom, pins ? foot : 0)
                    .overlayPreferenceValue(SheetButtonsKey.self, alignment: .bottom) { row in
                        if pins, let row {
                            row.padding(EdgeInsets(top: 0, leading: 20, bottom: max(12, insets.bottom), trailing: 20)).frame(width: width)
                                .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { foot = $0 }
                        }
                    }
                    .scrollIndicators(.hidden)
                    .scrollDismissesKeyboard(.interactively)
                    .coordinateSpace(.named(RgSticky.space))
                    // Un écran de plus dans la rubrique se lit depuis son début.
                    .onChange(of: inner.back == nil) { _, _ in proxy.scrollTo(Self.start, anchor: .top) }
                    .onAppear {
                        guard !id.isEmpty, let aimed else { return }
                        DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { withAnimation(reduce ? nil : .easeOut(duration: 0.25)) { proxy.scrollTo(aimed, anchor: UnitPoint(x: 0, y: 0.35)) } }
                    }
            }
        }
    }

    // MARK: La liste

    private func back(_ title: String, _ action: @escaping () -> Void) -> some View {
        KNButton(title, icon: .retour, kind: .bare, size: .small, action: action)
            .fixedSize().padding(.leading, -12).padding(.bottom, 2)
            .accessibilityFocused($spoken)
    }

    @ViewBuilder private var menu: some View {
        back(rg("retour"), close)
        head()
        search
        if query.trimmingCharacters(in: .whitespaces).isEmpty { ForEach(groups) { group($0) } } else { results }
        if let admin { adminRow(admin) }
    }

    private var search: some View {
        TextField("", text: $query)
            .textFieldStyle(.plain).focused($searching).submitLabel(.search).autocorrectionDisabled().textInputAutocapitalization(.never)
            .font(Font(KNStyle.custom(17).scaled(u).font())).foregroundStyle(kn.text)
            .background(alignment: .leading) { if query.isEmpty { KNText(rg("cherche"), .custom(17), color: kn.muted, maxLines: 1).accessibilityHidden(true) } }
            .padding(.leading, 37 * u).padding(.trailing, 44 * u).frame(height: 48 * u)
            .background { let r = RoundedRectangle(cornerRadius: 9, style: .circular); r.fill(kn.band).overlay { r.strokeBorder(kn.line, lineWidth: 1) } }
            .overlay(alignment: .leading) { KNIcon(.loupe, side: KNIcon.side(for: 14) * u, color: kn.muted).padding(.leading, 12 * u).offset(y: -1.7 * u) }
            .overlay(alignment: .trailing) {
                if !query.isEmpty { KNPressable(action: { query = "" }) { _ in KNIcon(.non, side: KNIcon.side(for: 13) * u, color: kn.textSecond).frame(width: 44 * u, height: 48 * u) }.accessibilityLabel(Text(verbatim: rg("effacer"))) }
            }
            .knFocusRing(searching, radius: 9)
            .accessibilityLabel(Text(verbatim: rg("cherche")))
            .onSubmit { if let h = hits.first { choose(h) } }
    }

    private func choose(_ h: ComputerDesk.Hit) { query = ""; searching = false; aim(h) }

    @ViewBuilder private func group(_ g: RgNavGroup) -> some View {
        if let title = g.title {
            HStack(spacing: 9 * u) {
                RgScope(computer: g.computer, side: 20 * u)
                KNText(title, .custom(19, weight: 620, width: 112, leading: 20 / 19), maxLines: 1)
            }
            .padding(.top, 20 * u).accessibilityElement(children: .combine).accessibilityAddTraits(.isHeader)
            if let n = notes[g.id] { KNText(n, .custom(15), color: kn.muted).padding(.top, 3 * u).padding(.bottom, 6 * u) }
        } else { Color.clear.frame(height: 10 * u) }
        VStack(spacing: 0) { ForEach(g.items) { row($0) } }
    }

    private func row(_ i: RgNavItem) -> some View {
        KNPressable(action: { searching = false; section = i.id }, focusGap: -2) { s in
            HStack(spacing: 13 * u) {
                KNIcon(i.icon, side: KNIcon.side(for: 21) * u, color: kn.muted)
                KNText(i.title, .custom(17, weight: 550), maxLines: 2).frame(maxWidth: .infinity, alignment: .leading)
                KNIcon(i.locked ? .cadenas : .suite, side: KNIcon.side(for: i.locked ? 14 : 21) * u, color: kn.faint)
            }
            .padding(.horizontal, 2).frame(minHeight: 54 * u)
            .background(s.pressed ? kn.surface : .clear)
        }
        .padding(.top, 1).overlay(alignment: .top) { kn.line.frame(height: 1) }
        .accessibilityLabel(Text(verbatim: i.title)).accessibilityValue(Text(verbatim: i.locked ? String(localized: "Verrouillée") : ""))
    }

    @ViewBuilder private var results: some View {
        let q = query.trimmingCharacters(in: .whitespaces)
        KNText(hits.isEmpty ? rg("vide", ["q": q]) : hits.count > 1 ? rg("trouves", ["x": "\(hits.count)"]) : rg("trouve1"), .custom(14.5, leading: 1.35), color: kn.muted)
            .padding(EdgeInsets(top: 12 * u, leading: 12 * u, bottom: 6 * u, trailing: 12 * u))
        ForEach(hits.prefix(9)) { h in
            KNPressable(action: { choose(h) }, focusGap: -2) { s in
                VStack(alignment: .leading, spacing: 0) {
                    KNText(h.title, .custom(17, weight: 620, leading: 1.25))
                    KNText(h.place, .custom(14, weight: 450, leading: 1.6), color: kn.muted, maxLines: 1)
                }
                .padding(.horizontal, 12 * u).padding(.vertical, 7 * u).frame(maxWidth: .infinity, minHeight: 54 * u, alignment: .leading)
                .background(s.pressed ? kn.surface : .clear)
            }
            .padding(.top, 1).overlay(alignment: .top) { kn.line.frame(height: 1) }
            .accessibilityElement(children: .combine)
        }
    }

    private func adminRow(_ open: @escaping () -> Void) -> some View {
        KNPressable(action: open) { s in
            HStack(spacing: 13 * u) {
                KNIcon(.security, side: KNIcon.side(for: 18) * u, color: kn.muted)
                VStack(alignment: .leading, spacing: 0) {
                    KNText(rg("admin"), .custom(15, weight: 620, leading: 1.2), color: kn.textSecond, maxLines: 1)
                    RgSmall(rg("adminT"), size: 13.5)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                KNIcon(.biais, side: KNIcon.side(for: 13) * u, color: kn.faint)
            }
            .padding(.horizontal, 2).frame(minHeight: 64 * u).background(s.pressed ? kn.surface : .clear)
        }
        .padding(.top, 1).overlay(alignment: .top) { kn.lineStrong.frame(height: 1) }.padding(.top, 18 * u)
        .accessibilityElement(children: .combine)
    }
}

/// En haut de la liste : l'ordinateur ; le toucher ouvre sa fiche.
struct SettingsComputerHead: View {
    let desk: ComputerDesk
    let open: () -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        KNPressable(action: open) { _ in
            HStack(spacing: 12 * u) {
                KNMiniBlock(side: 78 * u, alive: desk.alive)
                VStack(alignment: .leading, spacing: 0) {
                    KNText(desk.name, .custom(25, weight: 640, width: 110, leading: 1.2, tracking: -0.015), maxLines: 1).frame(maxWidth: .infinity, alignment: .leading)
                    HStack(spacing: 7 * u) {
                        KNDot(state: desk.alive ? .on : .off, text: 15.5 * u)
                        KNText(desk.alive ? desk.os : Ecran.link("home.states.offline"), .custom(15.5, leading: 1.35), color: kn.muted, maxLines: 1)
                    }
                }
                KNIcon(.suite, side: KNIcon.side(for: 13) * u, color: kn.faint)
            }
            .frame(minHeight: 86 * u)
        }
        .padding(.top, 4 * u).padding(.bottom, 6 * u)
        .accessibilityElement(children: .combine).accessibilityHint(Text(verbatim: rg("fiche")))
    }
}

struct SettingsAppHead: View {
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    var body: some View {
        HStack(spacing: 12 * u) {
            KNMark(product: .link, side: 36 * u).padding(.leading, 6 * u).padding(.trailing, 4 * u)
            VStack(alignment: .leading, spacing: 0) {
                KNText(rg("app.titre"), .custom(25, weight: 640, width: 110, leading: 1.2, tracking: -0.015), maxLines: 1)
                KNText(rg("vautApp"), .custom(15.5, leading: 1.35), color: kn.muted, maxLines: 2)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .frame(minHeight: 86 * u).padding(.top, 4 * u).padding(.bottom, 6 * u)
        .accessibilityElement(children: .combine)
    }
}
