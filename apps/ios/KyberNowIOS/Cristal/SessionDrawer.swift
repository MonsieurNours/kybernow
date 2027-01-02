// La session au doigt (maquettes : `session.telephone`, `session.debout`,
// `session.tablette` ; session.css, « Au pouce ») : une poignée en deux moitiés
// au bord droit, et le tiroir qui en sort. Rien d'autre n'est posé sur l'image.
// Les panneaux sont ceux du Mac (SessionPanels.swift…), dans le tiroir.
//
// Les cotes sont celles des maquettes à la taille de texte de 15 : `u` vaut
// 16/15 au doigt (`TouchBoard`).

import KyberKit
import SwiftUI

private func t(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.session(key, values) }

/// Où se pose le tiroir : le long du bord droit (téléphone couché), au milieu
/// du bord droit (iPad), en bas (téléphone debout, fenêtre étroite).
enum DrawerForm {
    case side, card, sheet
    init(_ size: CGSize) { self = size.width >= 1000 ? .card : size.width <= 600 ? .sheet : .side }
}

/// Ce que dit le tiroir.
struct DrawerFacts {
    /// Une bascule du haut : allumée, éteinte ou refusée.
    struct Toggle { var on: Bool; var help: String; var enabled = true }
    var bar: SessionBarFacts
    /// nil : cette personne ne l'a pas.
    var keyboard: Bool?
    var pad: Bool?
    /// Un ami : « Rendre l'ordinateur ».
    var giveBack: String?
    /// Une console : « Mettre en veille ».
    var rest: String?
}

enum DrawerAction { case close, open(SessionBarPart), keyboard, pad, microphone, camera, stopRecording, giveBack, rest, end }

// MARK: - La poignée

/// Deux moitiés le long de la couture : le tiroir, et le clavier (ou la
/// manette à l'écran, tant qu'elle est là).
struct SessionHandle: View {
    let keyboard: Bool?
    let pad: Bool
    /// Une partie sur console : l'autre moitié montre ou range la manette à l'écran.
    var console = false
    let open: () -> Void
    let toggle: () -> Void

    static let size = CGSize(width: 44, height: 100)

    var body: some View {
        let second = pad || console || keyboard != nil, on = pad || keyboard == true
        ZStack {
            Button(action: open) {
                KNIcon(.retour, side: 21.44, color: KN.color(0xE3EDF0))
                    .padding(.top, second ? 14 : 28)
                    .frame(width: Self.size.width, height: Self.size.height, alignment: .top)
                    .background { half(second ? .top : .whole, ink: 0.62) }
            }
            .contentShape(HandleHalf(part: second ? .top : .whole))
            .accessibilityLabel(Text(verbatim: t("common.openTheSessionBar")))
            if second {
                Button(action: toggle) {
                    KNIcon(pad || console ? .pad : .sessionClavier, side: 21.44, color: on ? KN.color(0x05070A) : KN.color(0xE3EDF0))
                        .padding(.bottom, 14)
                        .frame(width: Self.size.width, height: Self.size.height, alignment: .bottom)
                        .background { if on { HandleHalf(part: .bottom).fill(KN.color(0xE3EDF0)) } else { half(.bottom, ink: 0.5) } }
                }
                .contentShape(HandleHalf(part: .bottom))
                .accessibilityLabel(Text(verbatim: t(pad || console ? "common.controller" : "common.keyboard")))
                .accessibilityAddTraits(on ? .isSelected : [])
            }
        }
        .buttonStyle(.plain)
        .frame(width: Self.size.width, height: Self.size.height)
        // Tirée vers la gauche, elle ouvre le tiroir.
        .simultaneousGesture(DragGesture(minimumDistance: 12).onEnded { if $0.translation.width < -16 { open() } })
        .accessibilityElement(children: .contain)
    }

    /// Le verre de la poignée, sans flou : il serait refait à chaque image du
    /// flux. L'encre est un peu plus dense, pour la même clarté.
    private func half(_ part: HandleHalf.Part, ink: Double) -> some View {
        HandleHalf(part: part).fill(KN.color(KN.Fixed.sessionGlass, ink))
    }
}

struct HandleHalf: Shape {
    enum Part { case top, bottom, whole }
    let part: Part
    func path(in r: CGRect) -> Path {
        let w = r.width, p: [(CGFloat, CGFloat)] = switch part {
        case .top: [(8, 0), (w, 0), (w, 27), (0, 71), (0, 8)]
        case .bottom: [(w, 31), (w, 100), (8, 100), (0, 92), (0, 75)]
        case .whole: [(8, 0), (w, 0), (w, 56), (0, 100), (0, 8)]
        }
        var path = Path()
        path.addLines(p.map { CGPoint(x: r.minX + $0.0, y: r.minY + $0.1) })
        path.closeSubpath()
        return path
    }
}

// MARK: - Le verre du tiroir

/// Le coin haut gauche est coupé, de la même pente que la couture.
struct DrawerShape: InsettableShape {
    static let cut: CGFloat = 26
    var inset: CGFloat = 0
    func inset(by amount: CGFloat) -> DrawerShape { var s = self; s.inset += amount; return s }
    func path(in rect: CGRect) -> Path {
        let b = rect.insetBy(dx: inset, dy: inset), c = max(0, Self.cut - inset * (2 - 2.squareRoot()))
        var p = Path()
        p.move(to: CGPoint(x: b.minX + c, y: b.minY))
        p.addLine(to: CGPoint(x: b.maxX, y: b.minY))
        p.addLine(to: CGPoint(x: b.maxX, y: b.maxY))
        p.addLine(to: CGPoint(x: b.minX, y: b.maxY))
        p.addLine(to: CGPoint(x: b.minX, y: b.minY + c))
        p.closeSubpath()
        return p
    }
}

struct DrawerGlass: ViewModifier {
    func body(content: Content) -> some View {
        content
            .background { SessionGlass(shape: DrawerShape(), density: 0.89) }
            .overlay { DrawerShape().strokeBorder(SessionInk.line, lineWidth: 1).allowsHitTesting(false) }
            .overlay {
                Canvas { ctx, _ in
                    var p = Path()
                    p.move(to: CGPoint(x: 0, y: DrawerShape.cut))
                    p.addLine(to: CGPoint(x: DrawerShape.cut, y: 0))
                    ctx.stroke(p, with: .color(KN.color(KN.Fixed.sessionLine, 0.3)), lineWidth: 2)
                }
                .allowsHitTesting(false)
            }
            .clipShape(DrawerShape())
    }
}

// MARK: - Le tiroir

/// L'ordinateur et son état, quatre bascules, les commandes, partir.
struct SessionDrawer: View {
    let facts: DrawerFacts
    let form: DrawerForm
    /// Le tiroir remplit le bord : ce qui sert à partir se tient en bas.
    var fills = false
    /// La hauteur qu'il peut prendre : un texte agrandi y défile.
    var room: CGFloat?
    let act: (DrawerAction) -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    private var bar: SessionBarFacts { facts.bar }
    /// Le texte est agrandi : une commande par ligne, deux lignes pour un nom. Aucun mot n'est coupé.
    private var large: Bool { u > 1.25 }
    /// 320 points de large : des marges plus courtes, chaque mot tient sur sa ligne.
    @State private var narrow = false
    /// L'état passe sous le nom : grand texte, ou « Réseau faible » sur 320 points.
    private var under: Bool { large || narrow && bar.link != .ok }

    var body: some View {
        if large, let room { PanelScroll(maxHeight: room) { stack } } else { stack }
    }

    private var stack: some View {
        VStack(spacing: 0) {
            head.knPiece()
            watchers.knPiece()
            toggles.knPiece()
            groups
            if fills, !large { Spacer(minLength: 0) }
            leave.knPiece()
        }
        .onGeometryChange(for: Bool.self) { $0.size.width < 350 } action: { narrow = $0 }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: t("common.sessionBar")))
    }

    // MARK: L'ordinateur

    private var head: some View {
        let high: CGFloat = form == .card ? 60 : 52
        // En grand texte, l'état passe sous le nom : aucun mot coupé.
        return VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 0) {
                computer(high)
                if !under { state }
                PanelIcon(icon: .non, label: t("common.closeTheSessionBar")) { act(.close) }
            }
            if under { state }
        }
        .padding(EdgeInsets(top: 5.25 * u, leading: 9 * u, bottom: 5.25 * u + 1, trailing: 4.5 * u))
        .background(SessionInk.soft)
        .overlay(alignment: .bottom) { PanelHair(ink: SessionInk.line) }
    }

    private func computer(_ high: CGFloat) -> some View {
        KNPressable(action: { act(.open(.computer)) }, radius: 9, focusGap: -3) { s in
            HStack(spacing: 9.3 * u) {
                if bar.stele { CrystalBlockImage(shape: .stele, tint: .rubis, side: 32 * u) } else { KNMark(product: .link, side: 26.25 * u) }
                VStack(alignment: .leading, spacing: 0) {
                    KNText(bar.name, .custom(15, weight: 600, leading: 1.22), maxLines: large ? 3 : 1)
                    KNText(bar.place, .custom(13.05, leading: 1.22), color: SessionInk.quiet, maxLines: large ? 2 : 1)
                }
            }
            .padding(.horizontal, (narrow ? 3 : 9) * u)
            .frame(maxWidth: .infinity, minHeight: high, alignment: .leading)
            .background(s.pressed ? SessionInk.medium : .clear)
        }
        .accessibilityLabel(Text(verbatim: "\(bar.name), \(bar.place)"))
    }

    private var state: some View {
        KNPressable(action: { act(.open(.state)) }, radius: 8, focusGap: -3) { s in
            HStack(spacing: 9.3 * u) {
                light
                VStack(alignment: .leading, spacing: 0) {
                    KNText(bar.state, .custom(15, weight: 600, leading: 1.22), maxLines: 1).fixedSize()
                    KNText(bar.latency, .custom(12, leading: 1.22, tracking: -0.035, mono: true), color: SessionInk.quiet, maxLines: 1).fixedSize()
                }
            }
            .padding(.horizontal, (narrow ? 4 : 9) * u)
            .frame(minHeight: 52)
            .background(s.pressed ? SessionInk.medium : .clear, in: RoundedRectangle(cornerRadius: 8))
        }
        .accessibilityLabel(Text(verbatim: "\(t("group.statistics")), \(bar.state), \(bar.latency)"))
    }

    @ViewBuilder private var light: some View {
        let r = RoundedRectangle(cornerRadius: 2)
        switch bar.link {
        case .ok: r.fill(kn.ok).frame(width: 9.3 * u, height: 9.3 * u)
        case .weak: r.fill(kn.warn).frame(width: 9.3 * u, height: 9.3 * u)
        case .lost: r.strokeBorder(kn.bad, lineWidth: 1.5).frame(width: 9.3 * u, height: 9.3 * u)
        }
    }

    // MARK: Qui regarde

    /// L'œil et le nom, tiroir ouvert aussi ; un appui mène à « Arrêter ».
    @ViewBuilder private var watchers: some View {
        if let who = bar.watchers {
            KNPressable(action: { act(.open(.computer)) }, radius: 9, focusGap: -3) { s in
                HStack(spacing: 9.3 * u) {
                    KNIcon(.oeil, side: 21.306 * u, color: kn.text)
                    KNText(Near.word("watches").replacingOccurrences(of: "{device}", with: who), .custom(14.1, weight: 560, leading: 1.25), maxLines: large ? 3 : 2).frame(maxWidth: .infinity, alignment: .leading)
                    KNIcon(.suite, side: 16 * u, color: SessionInk.quiet)
                }
                .padding(.horizontal, 12 * u)
                .frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
                .background(s.pressed ? SessionInk.line : SessionInk.medium, in: RoundedRectangle(cornerRadius: 9))
            }
            .padding(EdgeInsets(top: 10.5 * u, leading: 13.5 * u, bottom: 0, trailing: 13.5 * u))
        }
    }

    // MARK: Les bascules

    /// Sur une ligne si tous les noms y tiennent, sinon deux par deux.
    private var toggles: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 6 * u) { quicks }
            LazyVGrid(columns: [GridItem(.flexible(), spacing: 6 * u), GridItem(.flexible())], spacing: 6 * u) { quicks }
        }
        .padding(EdgeInsets(top: 10.5 * u, leading: 13.5 * u, bottom: 3 * u, trailing: 13.5 * u))
    }

    @ViewBuilder private var quicks: some View {
        if let k = facts.keyboard { quick(.sessionClavier, t("common.keyboard"), k) { act(.keyboard) } }
            if let p = facts.pad { quick(.pad, t("common.controller"), p) { act(.pad) } }
            if let r = facts.rest { quick(.power, r, false) { act(.rest) } }
            if let m = bar.microphone { quick(m.on ? .micro : .microno, t("common.microphone"), m.on, dimmed: !m.enabled, help: m.help) { act(.microphone) } }
            if let c = bar.camera { quick(c.on ? .cam : .camno, t("common.camera"), c.on, help: c.help) { act(.camera) } }
    }

    private func quick(_ icon: KN.Icon, _ name: String, _ on: Bool, dimmed: Bool = false, help: String = "", action: @escaping () -> Void) -> some View {
        KNPressable(action: action, radius: 9, focusGap: -3) { s in
            let ink = on ? KN.color(0x05070A) : kn.textSecond
            VStack(spacing: 2.64 * u) {
                KNIcon(icon, side: 21.23 * u, color: ink)
                KNText(name, .custom(13.2, weight: 560, leading: 1.35), color: ink, maxLines: 1).fixedSize()
            }
            .frame(maxWidth: .infinity, minHeight: 62)
            .background(on ? KN.color(0xE3EDF0) : s.pressed ? SessionInk.medium : SessionInk.soft, in: RoundedRectangle(cornerRadius: 9))
            .opacity(dimmed ? 0.45 : 1)
        }
        .accessibilityLabel(Text(verbatim: name))
        .accessibilityHint(Text(verbatim: help))
        .accessibilityAddTraits(on ? [.isToggle, .isSelected] : .isToggle)
    }

    // MARK: Les commandes

    private var groups: some View {
        let all: [(SessionBarPart, KN.Icon, String, String, Bool, Bool)] = [
            (.picture, .displays, t("group.picture"), bar.picture, false, bar.pictureWarns),
            (.sound, bar.muted ? .muet : .sound, t("group.sound"), bar.sound, false, false),
        ] + (bar.controls.map { [(.controls, .commandes, t("group.controls"), $0, false, false)] } ?? [])
            + (bar.share.map { [(.share, .sessionPartage, t("group.share"), $0, bar.shareCalls, false)] } ?? [])
        let columns = form == .card || large ? 1 : 2
        return Grid(horizontalSpacing: 6 * u, verticalSpacing: 6 * u) {
            ForEach(Array(stride(from: 0, to: all.count, by: columns)), id: \.self) { i in
                GridRow {
                    ForEach(all[i ..< min(i + columns, all.count)], id: \.0) { g in group(g.0, g.1, g.2, g.3, calls: g.4, warns: g.5) }
                }
            }
        }
        .padding(.vertical, 7.5 * u).padding(.horizontal, 13.5 * u)
    }

    private func group(_ part: SessionBarPart, _ icon: KN.Icon, _ name: String, _ detail: String, calls: Bool, warns: Bool) -> some View {
        KNPressable(action: { act(.open(part)) }, radius: 9, focusGap: -3) { s in
            HStack(spacing: 9.3 * u) {
                KNIcon(icon, side: 21.306 * u, color: SessionInk.quiet)
                VStack(alignment: .leading, spacing: 0) {
                    KNText(name, .custom(15, weight: 600, leading: 1.22), maxLines: 1)
                    HStack(spacing: 5.2 * u) {
                        if calls { RoundedRectangle(cornerRadius: 2).fill(kn.accent).frame(width: 7.2 * u, height: 7.2 * u) }
                        KNText(detail, .custom(13.05, weight: calls ? 600 : 400, leading: 1.22), color: calls ? kn.text : warns ? kn.warn : SessionInk.quiet, maxLines: large ? 2 : 1)
                    }
                }
            }
            .padding(.horizontal, (narrow ? 5 : 12) * u)
            .frame(maxWidth: .infinity, minHeight: form == .card ? 60 : 58, alignment: .leading)
            .background(s.pressed ? SessionInk.medium : .clear, in: RoundedRectangle(cornerRadius: 9))
        }
        .knPiece()
        .accessibilityLabel(Text(verbatim: "\(name), \(detail)"))
    }

    // MARK: Partir

    /// Côte à côte s'ils tiennent, sinon l'un sous l'autre : aucun mot coupé.
    private var leave: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 7.5 * u) { back(wide: false).layoutPriority(1); recording; end }
            VStack(spacing: 7.5 * u) { back(wide: true); recording; end }
        }
        .padding(EdgeInsets(top: 3 * u, leading: 13.5 * u, bottom: 13.5 * u, trailing: 13.5 * u))
    }

    @ViewBuilder private func back(wide: Bool) -> some View {
        if let back = facts.giveBack { PanelButton(title: back, icon: .lend, wide: wide) { act(.giveBack) } }
    }

    @ViewBuilder private var recording: some View {
        if let time = bar.recording {
            KNPressable(action: { act(.stopRecording) }, radius: 6, focusGap: -3) { _ in
                HStack(spacing: 6.75 * u) {
                    Circle().fill(kn.bad).frame(width: 8.3 * u, height: 8.3 * u).frame(width: 18 * u)
                    KNText(time, .figure(12.6), color: SessionInk.recording, maxLines: 1).fixedSize()
                }
                .padding(.horizontal, 12 * u)
                .frame(minHeight: 44)
                .background(SessionInk.recordingFill, in: RoundedRectangle(cornerRadius: 6))
            }
            .padding(.horizontal, 6 * u)
            .accessibilityLabel(Text(verbatim: "\(t("recording.stopRecording")), \(time)"))
        }
    }

    private var end: some View {
        KNPressable(action: { act(.end) }, radius: 9, focusGap: -3) { s in
            HStack(spacing: 9.3 * u) {
                KNIcon(.sessionFin, side: 21.306 * u, color: SessionInk.end)
                KNText(bar.end, .custom(15, weight: 620, leading: 1.2867), color: SessionInk.end, maxLines: 1).fixedSize()
            }
            .padding(.horizontal, 13.8 * u)
            .frame(maxWidth: .infinity, minHeight: 50)
            .background(KN.color(0xFF6B6B, s.pressed ? 0.22 : 0.13), in: RoundedRectangle(cornerRadius: 9))
        }
        .accessibilityLabel(Text(verbatim: bar.end))
    }
}
