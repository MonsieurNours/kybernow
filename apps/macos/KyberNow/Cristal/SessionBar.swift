// La barre de session de la 0.90 (docs/link-ui.md, « Barre de session ») :
// collée au bord haut, du verre d'encre, une couture à 45° entre l'état et les
// commandes. Une fenêtre étroite retire les états, jamais les commandes.
//
// Le dessin ne connaît que `SessionBarFacts` ; les menus viennent de l'app
// (`SessionBarMenus`), pour que la vitrine montre la même vue sans session.

import KyberKit
import SwiftUI

/// Ce que dit la barre.
struct SessionBarFacts {
    enum Link { case ok, weak, lost }
    /// Un interrupteur de la barre (micro, caméra).
    struct Switch {
        var on: Bool
        var enabled = true
        var help: String
    }

    var name: String
    var place: String
    var link: Link = .ok
    var state: String
    var latency: String
    var picture: String
    var sound: String
    var muted = false
    /// nil : cette personne ne l'a pas.
    var controls: String?
    var share: String?
    /// Une demande attend : son texte passe en avant.
    var shareCalls = false
    var recording: String?
    var microphone: Switch?
    var camera: Switch?
    var fullScreen: String?
    var end: String
}

/// Les commandes de la barre, dans leur ordre.
enum SessionBarPart: String { case computer, state, picture, sound, controls, share, recording, microphone, camera, fullScreen, end }

/// Couleurs du verre des sessions (jetons `session…`), toujours sombres.
enum SessionInk {
    static let line = KN.color(KN.Fixed.sessionLine, 0.15)
    static let soft = KN.color(KN.Fixed.sessionLine, 0.075)
    static let medium = KN.color(KN.Fixed.sessionLine, 0.14)
    static let quiet = KN.color(0xAEBCC4)
    static let end = KN.color(0xFF9A9A)
    static let live = KN.color(0xFF8C8C)
    static let recording = KN.color(0xFFB4B4)
    static let recordingFill = KN.color(0xFF6B6B, 0.17)
}

/// Le verre d'encre posé sur l'image : l'encre des maquettes à `density`, et
/// l'image floue dessous. Le flou du système éteint et éclaircit ce qu'il
/// montre (mesuré : 23 + 0,54 × l'image) ; l'encre est corrigée d'autant, pour
/// la même couleur que les maquettes sur une image claire, sombre ou vive.
struct SessionGlass<S: Shape>: View {
    let shape: S
    let density: Double

    var body: some View {
        let through = (1 - density) / 0.54
        func ink(_ shift: UInt32) -> Double {
            let c = Double(KN.Fixed.sessionGlass >> shift & 0xFF)
            return max(0, (density * c - through * 23) / (1 - through)) / 255
        }
        return ZStack {
            shape.fill(.ultraThinMaterial).environment(\.colorScheme, .dark)
            shape.fill(Color(.sRGB, red: ink(16), green: ink(8), blue: ink(0), opacity: 1 - through))
        }
    }
}

/// La barre : le contour, droit en haut, arrondi en bas à gauche, coupé en bas à droite.
struct SessionBarShape: InsettableShape {
    var radius: CGFloat = 10
    var chamfer: CGFloat = KN.Chamfer.session
    var inset: CGFloat = 0
    func inset(by amount: CGFloat) -> SessionBarShape { var s = self; s.inset += amount; return s }
    func path(in rect: CGRect) -> Path {
        let b = rect.insetBy(dx: inset, dy: inset)
        let r = max(0, radius - inset), c = max(0, chamfer - inset * (2 - 2.squareRoot()))
        var p = Path()
        p.move(to: b.origin)
        p.addLine(to: CGPoint(x: b.maxX, y: b.minY))
        p.addLine(to: CGPoint(x: b.maxX, y: b.maxY - c))
        p.addLine(to: CGPoint(x: b.maxX - c, y: b.maxY))
        p.addLine(to: CGPoint(x: b.minX + r, y: b.maxY))
        p.addArc(center: CGPoint(x: b.minX + r, y: b.maxY - r), radius: r, startAngle: .degrees(90), endAngle: .degrees(180), clockwise: false)
        p.closeSubpath()
        return p
    }
}

/// Le trait clair d'un coin coupé.
struct SessionCutEdge: View {
    let chamfer: CGFloat
    var body: some View {
        Canvas { ctx, size in
            var p = Path()
            p.move(to: CGPoint(x: size.width, y: size.height - chamfer))
            p.addLine(to: CGPoint(x: size.width - chamfer, y: size.height))
            ctx.stroke(p, with: .color(KN.color(KN.Fixed.sessionLine, 0.3)), lineWidth: 2)
        }
        .allowsHitTesting(false)
    }
}

/// Ce qu'une commande de la barre sait de son menu.
private struct BarOpenKey: EnvironmentKey { static let defaultValue = false }
extension EnvironmentValues {
    var sessionBarOpen: Bool {
        get { self[BarOpenKey.self] }
        set { self[BarOpenKey.self] = newValue }
    }
}

/// L'état d'une commande : survolée, enfoncée, son menu ouvert.
private struct BarGround: ViewModifier {
    var on = false
    @Environment(\.sessionBarOpen) private var open
    @Environment(\.isEnabled) private var enabled
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @State private var hover = false
    func body(content: Content) -> some View {
        content
            .background(open || on ? SessionInk.medium : hover && enabled ? SessionInk.soft : .clear)
            .overlay(alignment: .bottom) { if open { kn.accent.frame(height: 2 * u) } }
            .contentShape(Rectangle())
            .onHover { hover = $0 }
            .animation(.linear(duration: 0.15), value: hover)
    }
}

/// Combien la barre s'est serrée.
enum SessionBarFit: Int, CaseIterable { case full, bareEnd, icons, tight }

struct SessionBarView<Slot: View>: View {
    let facts: SessionBarFacts
    /// Donne à une commande son action ou son menu.
    @ViewBuilder let slot: (SessionBarPart, AnyView) -> Slot
    /// La commande dont le panneau est ouvert.
    var open: SessionBarPart?
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        ViewThatFits(in: .horizontal) {
            row(.full)
            row(.bareEnd)
            row(.icons)
            row(.tight)
            // En dernier recours elle défile : aucune commande ne sort de la fenêtre.
            ScrollView(.horizontal, showsIndicators: false) { row(.tight) }
        }
        .frame(height: 60 * u)
        .background {
            SessionGlass(shape: SessionBarShape(radius: 10 * u, chamfer: KN.Chamfer.session * u), density: 0.9)
        }
        .overlay { SessionBarShape(radius: 10 * u, chamfer: KN.Chamfer.session * u).strokeBorder(SessionInk.line, lineWidth: u).allowsHitTesting(false) }
        .overlay { SessionCutEdge(chamfer: KN.Chamfer.session * u) }
        .clipShape(SessionBarShape(radius: 10 * u, chamfer: KN.Chamfer.session * u))
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: Ecran.session("common.sessionBar")))
    }

    private func row(_ fit: SessionBarFit) -> some View {
        HStack(spacing: 0) {
            HStack(spacing: 0) {
                part(.computer, AnyView(computer(fit)))
                part(.state, AnyView(state(fit)))
            }
            .background(SessionInk.soft)
            seam.zIndex(1).padding(.leading, fit >= .icons ? -14 * u : 0).padding(.trailing, (fit >= .icons ? -16 : -10.5) * u)
            HStack(spacing: 0) {
                part(.picture, AnyView(group(.displays, Ecran.session("group.picture"), facts.picture, fit, keeps: true)))
                part(.sound, AnyView(group(facts.muted ? .muet : .sound, Ecran.session("group.sound"), facts.sound, fit)))
                if let c = facts.controls { part(.controls, AnyView(group(.commandes, Ecran.session("group.controls"), c, fit))) }
                if let s = facts.share { part(.share, AnyView(group(.sessionPartage, Ecran.session("group.share"), s, fit, calls: facts.shareCalls))) }
                if let time = facts.recording { part(.recording, AnyView(record(time, fit))) }
                SessionInk.line.frame(width: u, height: 26 * u).padding(.horizontal, 4.5 * u)
                if let m = facts.microphone { part(.microphone, AnyView(toggle(m.on ? .micro : .microno, m, fit))) }
                if let c = facts.camera { part(.camera, AnyView(toggle(c.on ? .cam : .camno, c, fit, tint: SessionInk.live))) }
                if let f = facts.fullScreen { part(.fullScreen, AnyView(toggle(.plein, .init(on: false, help: f), fit))) }
                part(.end, AnyView(end(fit)))
            }
            .padding(.trailing, 3 * u)
        }
        .fixedSize()
    }

    private func part(_ p: SessionBarPart, _ label: AnyView) -> some View {
        slot(p, label).environment(\.sessionBarOpen, open == p).sessionPart(p)
    }

    // MARK: Pièces

    private func two(_ title: String, _ small: String, mono: Bool = false, calls: Bool = false, limit: CGFloat? = nil, least: CGFloat = 0) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            KNText(title, .custom(15, weight: 600, leading: 1.22), maxLines: 1)
            HStack(spacing: 5.2 * u) {
                if calls { RoundedRectangle(cornerRadius: 2 * u).fill(kn.accent).frame(width: 7.2 * u, height: 7.2 * u) }
                KNText(small, mono ? .custom(12, leading: 1.22, tracking: -0.035, mono: true) : .custom(13.05, weight: calls ? 600 : 400, leading: 1.22),
                       color: calls ? kn.text : SessionInk.quiet, maxLines: 1)
            }
        }
        .frame(minWidth: least * u, maxWidth: limit.map { $0 * u }, alignment: .leading)
        .fixedSize(horizontal: limit == nil, vertical: false)
    }

    private func pad(_ fit: SessionBarFit) -> CGFloat { (fit >= .icons ? 10.8 : 14.25) * u }

    private func computer(_ fit: SessionBarFit) -> some View {
        HStack(spacing: 9.3 * u) {
            KNMark(product: .link, side: 26.25 * u)
            BarName(limit: (fit >= .icons ? 135 : 195) * u) { two(facts.name, facts.place, limit: .infinity) }
        }
        .padding(.horizontal, pad(fit))
        .frame(height: 60 * u)
        .modifier(BarGround())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(verbatim: "\(facts.name), \(facts.place)"))
    }

    private func state(_ fit: SessionBarFit) -> some View {
        HStack(spacing: 9.3 * u) {
            Group {
                switch facts.link {
                case .ok: RoundedRectangle(cornerRadius: 2 * u).fill(kn.ok)
                case .weak: RoundedRectangle(cornerRadius: 2 * u).fill(kn.warn)
                case .lost: RoundedRectangle(cornerRadius: 2 * u).strokeBorder(kn.bad, lineWidth: 1.5 * u)
                }
            }
            .frame(width: 9.3 * u, height: 9.3 * u)
            two(facts.state, facts.latency, mono: true, least: 64.5)
        }
        .padding(.horizontal, pad(fit))
        .frame(height: 60 * u)
        .modifier(BarGround())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(verbatim: "\(Ecran.session("group.statistics")), \(facts.state), \(facts.latency)"))
    }

    /// La couture : le trait de la marque, de l'état vers les commandes ; pointillé quand le réseau faiblit.
    private var seam: some View {
        // Dix points de plus de chaque côté : la lueur du trait déborde sur ses voisins.
        Canvas { ctx, _ in
            let s = 60 * u
            ctx.translateBy(x: 10 * u, y: 0)
            var half = Path()
            half.addLines([.zero, CGPoint(x: s, y: 0), CGPoint(x: 0, y: s)])
            half.closeSubpath()
            ctx.fill(half, with: .color(SessionInk.soft))
            var line = Path()
            line.move(to: CGPoint(x: 0, y: s))
            line.addLine(to: CGPoint(x: s, y: 0))
            if facts.link == .weak {
                ctx.stroke(line, with: .color(kn.warn), style: StrokeStyle(lineWidth: 2 * u, dash: [9 * u, 6 * u]))
            } else {
                ctx.drawLayer { l in
                    l.addFilter(.blur(radius: 3 * u))
                    l.stroke(line, with: .color(kn.accent), lineWidth: 2 * u)
                }
                ctx.stroke(line, with: .color(kn.beam), lineWidth: 2 * u)
            }
        }
        .frame(width: 80 * u, height: 60 * u)
        .padding(.horizontal, -10 * u)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }

    private func group(_ icon: KN.Icon, _ title: String, _ detail: String, _ fit: SessionBarFit, keeps: Bool = false, calls: Bool = false) -> some View {
        let bare = fit >= .icons && !keeps
        return HStack(spacing: 9.3 * u) {
            KNIcon(icon, side: 21.306 * u, color: SessionInk.quiet)
            if !bare {
                if fit == .tight { KNText(title, .custom(15, weight: 600, leading: 1.22), maxLines: 1) } else { two(title, detail, calls: calls) }
            }
        }
        .padding(.horizontal, pad(fit))
        .frame(minWidth: 44 * u)
        .frame(height: 60 * u)
        .overlay(alignment: .topTrailing) {
            if bare, calls { RoundedRectangle(cornerRadius: 2 * u).fill(kn.accent).frame(width: 7.5 * u, height: 7.5 * u).padding(.top, 16.5 * u).padding(.trailing, 6.75 * u) }
        }
        .modifier(BarGround())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(verbatim: "\(title), \(detail)"))
    }

    private func record(_ time: String, _ fit: SessionBarFit) -> some View {
        HStack(spacing: 6.75 * u) {
            Circle().fill(kn.bad).frame(width: 8.3 * u, height: 8.3 * u).frame(width: 18.09 * u, height: 18.09 * u)
            if fit != .tight { KNText(time, .custom(12.6, leading: 1.35, tracking: -0.035, mono: true), color: SessionInk.recording, maxLines: 1).fixedSize() }
        }
        .padding(.horizontal, fit == .tight ? 0 : 12 * u)
        .frame(minWidth: 44 * u, minHeight: 44 * u)
        .background(SessionInk.recordingFill, in: RoundedRectangle(cornerRadius: 6 * u))
        .contentShape(Rectangle())
        .padding(.horizontal, 6 * u)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(verbatim: "\(Ecran.session("recording.stopRecording")), \(time)"))
    }

    private func toggle(_ icon: KN.Icon, _ s: SessionBarFacts.Switch, _ fit: SessionBarFit, tint: Color? = nil) -> some View {
        KNIcon(icon, side: 20.1 * u, color: s.on ? tint ?? kn.text : kn.textSecond)
            .opacity(s.enabled ? 1 : 0.45)
            .frame(width: (fit >= .icons ? 44 : 46) * u, height: 60 * u)
            .modifier(BarGround(on: s.on))
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(Text(verbatim: s.help))
            .accessibilityAddTraits(s.on ? .isSelected : [])
    }

    private func end(_ fit: SessionBarFit) -> some View {
        HStack(spacing: 9.3 * u) {
            KNIcon(.sessionFin, side: 21.306 * u, color: SessionInk.end)
            if fit == .full { KNText(facts.end, .custom(15, weight: 620, leading: 1.35), color: SessionInk.end, maxLines: 1).fixedSize() }
        }
        .padding(.leading, pad(fit))
        .padding(.trailing, (fit == .full ? 20.25 : 22.5) * u)
        .frame(height: 60 * u)
        .modifier(BarGround())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(verbatim: facts.end))
    }
}

extension SessionBarFit: Comparable {
    static func < (a: SessionBarFit, b: SessionBarFit) -> Bool { a.rawValue < b.rawValue }
}

/// Un nom à sa largeur, coupé par « … » au-delà d'une limite.
private struct BarName: Layout {
    let limit: CGFloat
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        guard let v = subviews.first else { return .zero }
        let ideal = v.sizeThatFits(.unspecified)
        return ideal.width <= limit ? ideal : v.sizeThatFits(ProposedViewSize(width: limit, height: nil))
    }
    func placeSubviews(in b: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        subviews.first?.place(at: b.origin, proposal: ProposedViewSize(b.size))
    }
}

// MARK: - Avis

/// L'avis de l'arrivée : où est le menu, les trois premières sessions d'un
/// ordinateur sur cet appareil. Compté à la première image, jamais à une reconnexion.
enum ArrivalNotice {
    static let sessions = 3
    private static let key = "menuNoticeSeen"

    /// Compte cette session ; vrai si l'avis est encore dû.
    static func due(for host: UUID, in defaults: UserDefaults = .standard) -> Bool {
        var seen = defaults.dictionary(forKey: key) as? [String: Int] ?? [:]
        let n = seen[host.uuidString] ?? 0
        guard n < sessions else { return false }
        seen[host.uuidString] = n + 1
        defaults.set(seen, forKey: key)
        return true
    }
}

/// Un court avis, en haut de l'image, au centre : du même verre que la barre.
struct SessionNotice: View {
    var icon: KN.Icon?
    var tint: Color?
    let text: String
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View {
        let shape = KNCutShape(radius: 8 * u, chamfer: 12 * u)
        HStack(spacing: 9 * u) {
            if let icon { KNIcon(icon, side: 22.11 * u, color: tint ?? SessionInk.quiet) }
            KNText(text, .custom(15, leading: 1.3)).padding(.trailing, 6 * u)
        }
        .padding(.leading, 15.75 * u)
        .padding(.trailing, 21 * u)
        .padding(.vertical, 7.5 * u)
        .frame(minHeight: 48 * u)
        .background {
            SessionGlass(shape: shape, density: 0.94)
        }
        .frame(maxWidth: 690 * u)
        .accessibilityElement(children: .combine)
    }
}
