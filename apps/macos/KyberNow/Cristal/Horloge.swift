// Le panneau de l'icône, dans la barre des menus (maquettes : « Près de
// l'horloge », barre.js) : l'essentiel d'abord, le rare une page plus loin.
// Le menu du clic droit dit la même chose, à la façon du système (MenuBar.swift).
// Ici, les vues ; ce qu'elles montrent est dans HorlogeModele.swift.

import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.system("linkMenu." + key, values) }

enum ClockPage: Hashable {
    case root, session(UUID), computer(UUID), add, more
}

struct ClockButton: Equatable {
    let title: String
    var primary = false
    var enabled = true
    var help: String?
    let action: MenuAction?
}

struct ClockComputer: Identifiable, Equatable {
    let id: UUID
    let name: String
    let picture: CGImage?
    let tint: KN.Tint
    let dot: KNDot.State
    let state: String
    /// Éteint : son image aussi.
    var off = false
    let button: ClockButton?
}

struct ClockSession: Equatable {
    let id: UUID
    let title: String
    let metrics: String
    let picture: CGImage?
    /// « 02:14 »
    var recording: String?
    let leave: String
    /// Un invité, un ami : rien à commander d'ici.
    var visitor = false
}

struct ClockTitle: Identifiable, Equatable {
    let id: String
    let title: GameTitle
    let host: UUID
    let on: String
    var name: String { title.name }
}

/// Une carte en tête : une version qui attend.
struct ClockCard: Equatable {
    let title: String
    let text: String
    let buttons: [ClockButton]
    /// Trois réponses : deux côte à côte, la dernière dessous.
    var three = false
}

struct ClockRow: Identifiable, Equatable {
    let id: String
    let icon: KN.Icon
    let title: String
    var small: String?
    var value: String?
    var trailing: KN.Icon?
    /// Un interrupteur.
    var on: Bool?
    var enabled = true
    var help: String?
    var red = false
    var page: ClockPage?
    var action: MenuAction?
}

struct ClockChoice: Equatable {
    let label: String
    let titles: [String]
    let selection: Int?
    let actions: [MenuAction]
}

struct ClockFacts: Equatable {
    var title = ""
    var text: String?
    var session: ClockSession?
    var card: ClockCard?
    var computers: [ClockComputer] = []
    var recents: [ClockTitle] = []
    var choice: ClockChoice?
    var groups: [[ClockRow]] = []
}

struct ClockPanel: View {
    let facts: ClockFacts
    let page: ClockPage
    let act: (MenuAction) -> Void
    let play: (ClockTitle) -> Void
    let go: (ClockPage) -> Void
    @Environment(\.kn) private var kn

    static let width: CGFloat = 392

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            header
            if let s = facts.session { live(s) }
            if let c = facts.card { card(c) }
            if !facts.computers.isEmpty {
                line
                VStack(spacing: 0) { ForEach(facts.computers) { ClockComputerRow(computer: $0, act: act, open: go) } }.padding(.vertical, 4)
            }
            if !facts.recents.isEmpty { recents }
            if let c = facts.choice { choice(c) }
            ForEach(Array(facts.groups.enumerated()), id: \.offset) { i, rows in
                if page == .root || i > 0 { line }
                VStack(spacing: 0) { ForEach(rows) { r in ClockLine(row: r) { if let p = r.page { go(p) } else if let a = r.action { act(a) } } } }.padding(.vertical, 4)
            }
        }
        .padding(EdgeInsets(top: 16, leading: 8, bottom: 8, trailing: 8))
        .frame(width: Self.width, alignment: .leading)
        .accessibilityElement(children: .contain)
    }

    private var line: some View { kn.line.frame(height: 1) }

    @ViewBuilder private var header: some View {
        if page == .root {
            HStack(spacing: 14) {
                KNMark(product: .link, side: 34).accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 5) {
                    KNText(facts.title, .title(19, leading: 1.15, tracking: -0.012), wrap: .balance).accessibilityAddTraits(.isHeader)
                    if let text = facts.text {
                        KNText(text, facts.session == nil ? .custom(14, leading: 1.35) : .custom(14 * 0.86, leading: 1.35, tracking: -0.045, mono: true), color: kn.textSecond)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(EdgeInsets(top: 0, leading: 12, bottom: facts.session == nil ? 14.3 : 14, trailing: 12))
        } else {
            HStack(spacing: 4) {
                KNPressable(action: { go(.root) }, radius: 8) { s in
                    KNIcon(.retour, side: 20, color: s.hover ? kn.text : kn.textSecond).frame(width: 44, height: 44)
                }
                .accessibilityLabel(Text(verbatim: Ecran.link("start.common.back")))
                KNText(facts.title, .title(19, leading: 1.15, tracking: -0.012), maxLines: 1).accessibilityAddTraits(.isHeader)
            }
            .padding(EdgeInsets(top: -6, leading: 0, bottom: 8, trailing: 8))
        }
    }

    private func live(_ s: ClockSession) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            if let p = s.picture {
                Image(decorative: p, scale: 1).resizable().interpolation(.high).aspectRatio(contentMode: .fill).frame(width: 352, height: 132)
                    .clipShape(RoundedRectangle(cornerRadius: 8, style: .circular))
                    .overlay(alignment: .topLeading) {
                        if let r = s.recording {
                            HStack(spacing: 9) { Circle().fill(kn.bad).frame(width: 11, height: 11); KNText(r, .custom(13.44, weight: 600, leading: 1.4, mono: true), color: .white, maxLines: 1) }
                                .padding(.horizontal, 9).padding(.vertical, 5)
                                .background(KN.color(0x05070A, 0.8), in: RoundedRectangle(cornerRadius: 6, style: .circular)).padding(8)
                        }
                    }
            }
            HStack(spacing: 8) {
                KNButton(t("show"), kind: .primary, size: .small, padding: 16) { act(.show(s.id)) }
                KNButton(s.leave, size: .small, padding: 16) { act(.disconnect(s.id)) }
            }
            .fixedSize()
        }
        .padding(EdgeInsets(top: 0, leading: 12, bottom: 12, trailing: 12))
    }

    private func card(_ c: ClockCard) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            KNText(c.title, .custom(15, weight: 700, leading: 1.35))
            KNText(c.text, .custom(14, leading: 1.35), color: kn.textSecond).padding(.top, 3.3)
            if c.three {
                VStack(spacing: 8) {
                    HStack(spacing: 8) { ForEach(0 ..< 2, id: \.self) { i in answer(c.buttons[i], wide: true) } }
                    answer(c.buttons[2], wide: true)
                }
                .padding(.top, 12)
            } else { HStack(spacing: 8) { ForEach(Array(c.buttons.enumerated()), id: \.offset) { _, b in answer(b) } }.fixedSize().padding(.top, 12) }
        }
        .padding(14).frame(maxWidth: .infinity, alignment: .leading)
        .background { let r = RoundedRectangle(cornerRadius: 10, style: .circular); r.fill(kn.dark ? kn.relief : kn.background).overlay { r.strokeBorder(kn.line, lineWidth: 1) } }
        .padding(EdgeInsets(top: 0, leading: 4, bottom: 10, trailing: 4))
        .accessibilityElement(children: .contain)
    }

    private func answer(_ b: ClockButton, wide: Bool = false) -> some View {
        KNButton(b.title, kind: b.primary ? .primary : wide ? .outline : .bare, size: .small, padding: b.primary || wide ? 16 : 10, wide: wide) { if let a = b.action { act(a) } }
    }

    private var recents: some View {
        VStack(alignment: .leading, spacing: 0) {
            line
            KNText(t("recentGamesAndApps"), .custom(14, weight: 600, leading: 1.2), color: kn.textSecond, maxLines: 1).padding(.top, 12).padding(.bottom, 9).accessibilityAddTraits(.isHeader)
                .padding(.horizontal, 12)
            HStack(alignment: .top, spacing: 8) {
                ForEach(facts.recents) { r in
                    KNPressable(action: { play(r) }, radius: 6) { s in
                        VStack(alignment: .leading, spacing: 5) {
                            Group { if r.title.cover != nil || r.title.initials.isEmpty { RemotePicture(url: r.title.cover) } else { DrawnCover(initials: r.title.initials, tint: r.title.tint, size: 28).environment(\.knUnit, 1) } }
                                .frame(width: 82, height: 78).clipShape(RoundedRectangle(cornerRadius: 6, style: .circular))
                            KNText(r.name, .custom(13, leading: 1.2), color: s.hover ? kn.accent : kn.text, maxLines: 1)
                        }
                        .frame(width: 82, alignment: .leading)
                    }
                    .accessibilityLabel(Text(verbatim: "\(r.name), \(r.on)"))
                    .help(Text(verbatim: "\(r.name), \(r.on)"))
                }
            }
            .padding(.horizontal, 12).padding(.bottom, 10)
        }
    }

    private func choice(_ c: ClockChoice) -> some View {
        VStack(alignment: .leading, spacing: 7) {
            KNText(c.label, .custom(13.5, leading: 1.35), color: kn.muted, maxLines: 1).accessibilityHidden(true)
            KNChoice(label: c.label, options: c.titles.enumerated().map { .init(id: $0, title: $1) }, selection: c.selection, padding: 11) { act(c.actions[$0]) }
        }
        .padding(EdgeInsets(top: 0, leading: 12, bottom: 14, trailing: 12))
    }
}

private struct ClockComputerRow: View {
    let computer: ClockComputer
    let act: (MenuAction) -> Void
    let open: (ClockPage) -> Void
    @Environment(\.kn) private var kn

    var body: some View {
        let c = computer
        HStack(spacing: 8) {
            KNPressable(action: { open(.computer(c.id)) }, radius: 8) { s in
                HStack(spacing: 12) {
                    Group {
                        if let p = c.picture { Image(decorative: c.off ? KNPicture.dimmed(p, gray: 1, brightness: kn.dark ? 0.5 : 1) : p, scale: 1).resizable().interpolation(.high).aspectRatio(contentMode: .fill).opacity(c.off && !kn.dark ? 0.45 : 1) } else {
                            CrystalBlockImage(shape: .block, tint: c.tint.block, alive: !c.off, side: 44)
                        }
                    }
                    .frame(width: 74, height: 46).clipShape(RoundedRectangle(cornerRadius: 5, style: .circular))
                    VStack(alignment: .leading, spacing: 0) {
                        KNText(c.name, .custom(15, weight: 620, leading: 1.35), maxLines: 1)
                        HStack(alignment: .firstTextBaseline, spacing: 7) {
                            KNDot(state: c.dot, text: 13.5).alignmentGuide(.firstTextBaseline) { $0[.bottom] }
                            KNText(c.state, .custom(13.5, leading: 1.25), color: kn.textSecond, maxLines: 2)
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(EdgeInsets(top: 6, leading: 12, bottom: 6, trailing: 6)).frame(minHeight: 62)
                .background { RoundedRectangle(cornerRadius: 8, style: .circular).fill(s.hover ? kn.text.opacity(0.07) : .clear) }
            }
            .accessibilityLabel(Text(verbatim: "\(c.name), \(c.state)")).accessibilityHint(Text(verbatim: t("computerSettings")))
            if let b = c.button {
                KNButton(b.title, kind: b.primary ? .primary : .outline, size: .small, padding: 13, fontSize: 14) { if let a = b.action { act(a) } }
                    .disabled(!b.enabled).help(Text(verbatim: b.help ?? "")).fixedSize()
                    .accessibilityLabel(Text(verbatim: "\(b.title), \(c.name)"))
            }
        }
        .padding(.trailing, 10)
    }
}

private struct ClockLine: View {
    let row: ClockRow
    let action: () -> Void
    @Environment(\.kn) private var kn

    var body: some View {
        if let on = row.on {
            HStack(spacing: 13) {
                words(kn.text)
                KNToggle(label: row.title, isOn: on) { _ in action() }.disabled(!row.enabled).padding(.trailing, -3)
            }
            .padding(.horizontal, 12).padding(.vertical, 4).frame(minHeight: 44).help(Text(verbatim: row.help ?? ""))
        } else {
            KNPressable(action: action, radius: 8) { s in
                HStack(spacing: 13) {
                    words(row.red ? kn.bad : row.enabled ? kn.text : kn.muted)
                    if let v = row.value { KNText(v, .custom(13.5), color: kn.muted, maxLines: 1) }
                    if let i = row.trailing { KNIcon(i, side: 16, color: kn.faint) }
                }
                .padding(.horizontal, 12).padding(.vertical, 4).frame(minHeight: 44)
                .background { RoundedRectangle(cornerRadius: 8, style: .circular).fill(s.hover && row.enabled ? kn.text.opacity(0.07) : .clear) }
            }
            .disabled(!row.enabled).help(Text(verbatim: row.help ?? ""))
            .accessibilityLabel(Text(verbatim: [row.title, row.small].compactMap { $0 }.joined(separator: ", ")))
        }
    }

    @ViewBuilder private func words(_ ink: Color) -> some View {
        KNIcon(row.icon, side: 20, color: row.red ? kn.bad : kn.muted)
        VStack(alignment: .leading, spacing: 0) {
            KNText(row.title, .custom(15, weight: 550, leading: 1.35), color: ink, maxLines: 1)
            if let s = row.small { KNText(s, .custom(13.5, leading: 1.35), color: kn.muted) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
