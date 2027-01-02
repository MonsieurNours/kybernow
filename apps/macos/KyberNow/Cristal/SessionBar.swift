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
    /// PyroWave sans câble : l'image peut saccader, cela se voit.
    var pictureWarns = false
    var sound: String
    var muted = false
    /// nil : cette personne ne l'a pas.
    var controls: String?
    var share: String?
    /// Une demande attend : son texte passe en avant.
    var shareCalls = false
    var recording: String?
    /// Qui regarde cette session de son accueil : l'œil reste, barre ouverte aussi.
    var watchers: String?
    var microphone: Switch?
    var camera: Switch?
    var fullScreen: String?
    var end: String
    /// Une partie sur une console : sa stèle, la souris, la mise en veille.
    var stele = false
    var mouse: Switch?
    var rest: String?
}

/// Les commandes de la barre, dans leur ordre.
enum SessionBarPart: String { case computer, state, picture, sound, controls, share, watchers, recording, microphone, camera, mouse, fullScreen, rest, end }

/// Couleurs du verre des sessions (jetons `session…`), toujours sombres.
extension EnvironmentValues {
    /// Dessiné hors de la fenêtre (tracé dans l'image) : l'encre seule, sans flou.
    @Entry var sessionFlat = false
    /// La barre reste sur l'image pendant qu'on joue (mesures ouvertes) : même encre, sans le
    /// flou, que macOS referait à chaque image du flux.
    @Entry var sessionStill = false
}

enum SessionInk {
    /// Contraste élevé : les traits et les textes discrets ressortent.
    private static var strong: Bool { KNPalette.increased }
    static var line: Color { KN.color(KN.Fixed.sessionLine, strong ? 0.5 : 0.15) }
    static let soft = KN.color(KN.Fixed.sessionLine, 0.075)
    static let medium = KN.color(KN.Fixed.sessionLine, 0.14)
    static var quiet: Color { KN.color(strong ? 0xE3EDF0 : 0xAEBCC4) }
    static let end = KN.color(0xFF9A9A)
    static let live = KN.color(0xFF8C8C)
    static let recording = KN.color(0xFFB4B4)
    static let recordingFill = KN.color(0xFF6B6B, 0.17)
}

/// Le verre d'encre posé sur l'image : l'encre des maquettes à `density`, et
/// l'image floue dessous. Le flou du système éteint et éclaircit ce qu'il
/// montre (mesuré : 23 + 0,54 × l'image) ; l'encre est corrigée d'autant, pour
/// la même couleur que les maquettes sur une image claire, sombre ou vive.
///
/// Sur Mac, jamais de flou : macOS le referait à chaque image du flux, jusqu'à 160 fois par
/// seconde. Un écran à 160 Hz s'est bloqué à l'ouverture d'un tel panneau le 3 novembre 2026,
/// et de nouveau le 29 décembre, où c'est la cause probable, pas prouvée. La même encre à la même densité, sans le flou.
struct SessionGlass<S: Shape>: View {
    let shape: S
    let density: Double
    @Environment(\.sessionFlat) private var flat
    @Environment(\.sessionStill) private var still
    // Sur Apple TV non plus : un flou refait à chaque image de la vidéo prendrait sur le retard.
    #if os(macOS) || os(tvOS)
    private static var blurs: Bool { false }
    #else
    private static var blurs: Bool { true }
    #endif

    var body: some View {
        let through = (1 - density) / 0.54
        func ink(_ shift: UInt32) -> Double {
            // Le matériau du système tire un peu vers le rouge : un niveau de vert, un et demi de bleu.
            // Sur iOS il est plus clair : deux à quatre niveaux de trop au verre du tiroir (0,89), mesurés
            // sur les captures ; d'autant moins que le verre est plus dense.
            #if os(iOS)
            let c = Double(KN.Fixed.sessionGlass >> shift & 0xFF) + (shift == 8 ? -3.4 : shift == 0 ? -1.8 : -2.2) * min(1, through / 0.204)
            #else
            let c = Double(KN.Fixed.sessionGlass >> shift & 0xFF) + (shift == 8 ? 1 : shift == 0 ? 1.6 : 0)
            #endif
            return max(0, (density * c - through * 23) / (1 - through)) / 255
        }
        return ZStack {
            if flat {
                // Sans flou, ce qui est écrit dessous gênerait la lecture.
                shape.fill(KN.color(KN.Fixed.sessionGlass, max(density, 0.97)))
            } else if still || !Self.blurs {
                shape.fill(KN.color(KN.Fixed.sessionGlass, density))
            } else {
                shape.fill(.ultraThinMaterial).environment(\.colorScheme, .dark)
                shape.fill(Color(.sRGB, red: ink(16), green: ink(8), blue: ink(0), opacity: 1 - through))
            }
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
extension EnvironmentValues { @Entry var sessionBarSide = false }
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
    @Environment(\.sessionBarSide) private var side
    @Environment(\.isEnabled) private var enabled
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @State private var hover = false
    func body(content: Content) -> some View {
        content
            .background(open || on ? SessionInk.medium : hover && enabled ? SessionInk.soft : .clear)
            .overlay(alignment: side ? .leading : .bottom) { if open { kn.accent.frame(width: side ? 2 * u : nil, height: side ? nil : 2 * u) } }
            .contentShape(Rectangle())
            #if !os(tvOS)
            .onHover { hover = $0 }
            #endif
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
    /// En colonne, à côté de la pastille.
    var column = false
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var body: some View { if column { stack } else { across } }

    private var across: some View {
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
            SessionGlass(shape: SessionBarShape(radius: 10 * u, chamfer: KN.Chamfer.session * u), density: 0.89)
        }
        .overlay { SessionBarShape(radius: 10 * u, chamfer: KN.Chamfer.session * u).strokeBorder(SessionInk.line, lineWidth: u).allowsHitTesting(false) }
        .overlay { SessionCutEdge(chamfer: KN.Chamfer.session * u) }
        .clipShape(SessionBarShape(radius: 10 * u, chamfer: KN.Chamfer.session * u))
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: Ecran.session("common.sessionBar")))
    }

    // MARK: En colonne

    private var stack: some View {
        let shape = KNCutShape(radius: 10 * u, chamfer: KN.Chamfer.session * u)
        return ViewThatFits(in: .vertical) {
            rows
            ScrollView(.vertical, showsIndicators: false) { rows }
        }
        .frame(width: 300 * u)
        .background { SessionGlass(shape: shape, density: 0.9) }
        .overlay { shape.strokeBorder(SessionInk.line, lineWidth: u).allowsHitTesting(false) }
        .overlay { SessionCutEdge(chamfer: KN.Chamfer.session * u) }
        .clipShape(shape)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: Ecran.session("common.sessionBar")))
    }

    private var rows: some View {
        VStack(spacing: 0) {
            HStack(spacing: 0) {
                part(.computer, AnyView(columnComputer))
                part(.state, AnyView(columnState))
            }
            .padding(.bottom, u)
            .overlay(alignment: .bottom) { SessionInk.line.frame(height: u) }
            .background(SessionInk.soft)
            part(.picture, AnyView(line(.displays, Ecran.session("group.picture"), facts.picture, warns: facts.pictureWarns)))
            part(.sound, AnyView(line(facts.muted ? .muet : .sound, Ecran.session("group.sound"), facts.sound)))
            if let c = facts.controls { part(.controls, AnyView(line(.commandes, Ecran.session("group.controls"), c))) }
            if let s = facts.share { part(.share, AnyView(line(.sessionPartage, Ecran.session("group.share"), s, calls: facts.shareCalls))) }
            if let who = facts.watchers { part(.watchers, AnyView(line(.oeil, who, Near.word("watches_short")))) }
            SessionInk.line.frame(height: u)
            HStack(spacing: 0) {
                if let time = facts.recording { part(.recording, AnyView(record(time, .full).fixedSize().padding(.vertical, 2 * u))) }
                if let m = facts.microphone { part(.microphone, AnyView(cell(m.on ? .micro : .microno, m))) }
                if let c = facts.camera { part(.camera, AnyView(cell(c.on ? .cam : .camno, c, tint: SessionInk.live))) }
                if let f = facts.fullScreen { part(.fullScreen, AnyView(cell(.plein, .init(on: false, help: f)))) }
            }
            .frame(height: 48 * u)
            SessionInk.line.frame(height: u)
            part(.end, AnyView(columnEnd))
        }
        .environment(\.sessionBarSide, true)
    }

    private var columnComputer: some View {
        HStack(spacing: 9.3 * u) {
            mark
            VStack(alignment: .leading, spacing: 0) {
                KNText(facts.name, .custom(15, weight: 600, leading: 1.22), wrap: .balance, maxLines: 2)
                KNText(facts.place, .custom(13.05, leading: 1.22), color: SessionInk.quiet, maxLines: 1)
            }
        }
        .padding(.leading, 14.25 * u).padding(.trailing, 3 * u)
        .frame(maxWidth: .infinity, minHeight: 60 * u, alignment: .leading)
        .modifier(BarGround())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(verbatim: "\(facts.name), \(facts.place)"))
    }

    private var columnState: some View {
        HStack(spacing: 9.3 * u) {
            light
            two(facts.state, facts.latency, mono: true)
        }
        .padding(.leading, 7.5 * u).padding(.trailing, 13.5 * u)
        .frame(minHeight: 60 * u, maxHeight: .infinity)
        .fixedSize(horizontal: true, vertical: false)
        .modifier(BarGround())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(verbatim: "\(Ecran.session("group.statistics")), \(facts.state), \(facts.latency)"))
    }

    private func line(_ icon: KN.Icon, _ title: String, _ detail: String, calls: Bool = false, warns: Bool = false) -> some View {
        HStack(spacing: 9.3 * u) {
            KNIcon(icon, side: 21.306 * u, color: SessionInk.quiet)
            two(title, detail, calls: calls, warns: warns)
        }
        .padding(.horizontal, 14.25 * u)
        .frame(maxWidth: .infinity, minHeight: 54 * u, alignment: .leading)
        .modifier(BarGround())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(verbatim: "\(title), \(detail)"))
    }

    private func cell(_ icon: KN.Icon, _ s: SessionBarFacts.Switch, tint: Color? = nil) -> some View {
        KNIcon(icon, side: 20.1 * u, color: s.on ? tint ?? kn.text : kn.textSecond)
            .opacity(s.enabled ? 1 : 0.45)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .modifier(BarGround(on: s.on))
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(Text(verbatim: s.help))
            .accessibilityAddTraits(s.on ? .isSelected : [])
    }

    private var columnEnd: some View {
        HStack(spacing: 9.3 * u) {
            KNIcon(.sessionFin, side: 21.306 * u, color: SessionInk.end)
            KNText(facts.end, .custom(15, weight: 620, leading: 1.35), color: SessionInk.end, maxLines: 1)
        }
        .padding(.horizontal, 14.25 * u)
        .frame(maxWidth: .infinity, minHeight: 53 * u, alignment: .leading)
        .modifier(BarGround())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(verbatim: facts.end))
    }

    // MARK: En travers

    private func row(_ fit: SessionBarFit) -> some View {
        HStack(spacing: 0) {
            HStack(spacing: 0) {
                part(.computer, AnyView(computer(fit)))
                part(.state, AnyView(state(fit)))
            }
            .background(SessionInk.soft)
            seam.zIndex(1).padding(.leading, fit >= .icons ? -14 * u : 0).padding(.trailing, (fit >= .icons ? -16 : -10.5) * u)
            HStack(spacing: 0) {
                part(.picture, AnyView(group(.displays, Ecran.session("group.picture"), facts.picture, fit, keeps: true, warns: facts.pictureWarns)))
                part(.sound, AnyView(group(facts.muted ? .muet : .sound, Ecran.session("group.sound"), facts.sound, fit)))
                if let c = facts.controls { part(.controls, AnyView(group(.commandes, Ecran.session("group.controls"), c, fit))) }
                if let s = facts.share { part(.share, AnyView(group(.sessionPartage, Ecran.session("group.share"), s, fit, calls: facts.shareCalls))) }
                if let who = facts.watchers { part(.watchers, AnyView(watching(who, fit))) }
                if let time = facts.recording { part(.recording, AnyView(record(time, fit))) }
                SessionInk.line.frame(width: u, height: 26 * u).padding(.horizontal, 4.5 * u)
                if let m = facts.microphone { part(.microphone, AnyView(toggle(m.on ? .micro : .microno, m, fit))) }
                if let c = facts.camera { part(.camera, AnyView(toggle(c.on ? .cam : .camno, c, fit, tint: SessionInk.live))) }
                if let m = facts.mouse { part(.mouse, AnyView(toggle(.souris2, m, fit))) }
                if let f = facts.fullScreen { part(.fullScreen, AnyView(toggle(.plein, .init(on: false, help: f), fit))) }
                if let r = facts.rest { part(.rest, AnyView(toggle(.power, .init(on: false, help: r), fit))) }
                part(.end, AnyView(end(fit)))
            }
            .padding(.trailing, 3 * u)
        }
        .fixedSize()
    }

    private func part(_ p: SessionBarPart, _ label: AnyView) -> some View {
        slot(p, label).environment(\.sessionBarOpen, open == p && p != .end).knPiece(settles: p == .computer).sessionPart(p)
    }

    // MARK: Pièces

    private func two(_ title: String, _ small: String, mono: Bool = false, calls: Bool = false, warns: Bool = false, limit: CGFloat? = nil, least: CGFloat = 0) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            KNText(title, .custom(15, weight: 600, leading: 1.22), maxLines: 1)
            HStack(spacing: 5.2 * u) {
                if calls { RoundedRectangle(cornerRadius: 2 * u).fill(kn.accent).frame(width: 7.2 * u, height: 7.2 * u) }
                KNText(small, mono ? .custom(12, leading: 1.22, tracking: -0.035, mono: true) : .custom(13.05, weight: calls ? 600 : 400, leading: 1.22),
                       color: warns ? kn.warn : calls ? kn.text : SessionInk.quiet, maxLines: 1)
            }
        }
        .frame(minWidth: least * u, maxWidth: limit.map { $0 * u }, alignment: .leading)
        .fixedSize(horizontal: limit == nil, vertical: false)
    }

    private func pad(_ fit: SessionBarFit) -> CGFloat { (fit >= .icons ? 10.8 : 14.25) * u }

    private func computer(_ fit: SessionBarFit) -> some View {
        HStack(spacing: 9.3 * u) {
            mark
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
            light
            two(facts.state, facts.latency, mono: true, least: 64.5)
        }
        .padding(.horizontal, pad(fit))
        .frame(height: 60 * u)
        .modifier(BarGround())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(verbatim: "\(Ecran.session("group.statistics")), \(facts.state), \(facts.latency)"))
    }

    @ViewBuilder private var mark: some View {
        if facts.stele { CrystalBlockImage(shape: .stele, tint: .rubis, side: 32 * u) } else { KNMark(product: .link, side: 26.25 * u) }
    }

    private var light: some View {
        Group {
            switch facts.link {
            case .ok: RoundedRectangle(cornerRadius: 2 * u).fill(kn.ok)
            case .weak: RoundedRectangle(cornerRadius: 2 * u).fill(kn.warn)
            case .lost: RoundedRectangle(cornerRadius: 2 * u).strokeBorder(kn.bad, lineWidth: 1.5 * u)
            }
        }
        .frame(width: 9.3 * u, height: 9.3 * u)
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

    private func group(_ icon: KN.Icon, _ title: String, _ detail: String, _ fit: SessionBarFit, keeps: Bool = false, calls: Bool = false, warns: Bool = false) -> some View {
        let bare = fit >= .icons && !keeps
        return HStack(spacing: 9.3 * u) {
            KNIcon(icon, side: 21.306 * u, color: SessionInk.quiet)
            if !bare {
                if fit == .tight { KNText(title, .custom(15, weight: 600, leading: 1.22), maxLines: 1) } else { two(title, detail, calls: calls, warns: warns) }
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

    /// L'œil et le nom, à toutes les largeurs : on ne se fait pas regarder sans le voir.
    private func watching(_ who: String, _ fit: SessionBarFit) -> some View {
        HStack(spacing: 6.75 * u) {
            KNIcon(.oeil, side: 20.1 * u, color: kn.text)
            KNText(who, .custom(13.05, weight: 600, leading: 1.22), maxLines: 1).frame(maxWidth: (fit >= .icons ? 84 : 150) * u, alignment: .leading).fixedSize(horizontal: false, vertical: true)
        }
        .padding(.horizontal, 12 * u)
        .frame(minWidth: 44 * u, minHeight: 44 * u)
        .background(SessionInk.medium, in: RoundedRectangle(cornerRadius: 6 * u))
        .contentShape(Rectangle())
        .padding(.horizontal, 6 * u)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(verbatim: Near.word("watches").replacingOccurrences(of: "{device}", with: who)))
    }

    private func record(_ time: String, _ fit: SessionBarFit) -> some View {
        HStack(spacing: 6.75 * u) {
            RecordingDot().frame(width: 18.09 * u, height: 18.09 * u)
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

/// Le point de l'enregistrement, qui bat doucement tant que la barre est ouverte.
private struct RecordingDot: View {
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.knCalm) private var calm
    private var reduce: Bool { reduceMotion || calm }
    @State private var dim = false
    var body: some View {
        Circle().fill(kn.bad).frame(width: 8.3 * u, height: 8.3 * u)
            .opacity(dim ? 0.45 : 1)
            .animation(reduce ? nil : .easeInOut(duration: 1).repeatForever(autoreverses: true), value: dim)
            .onAppear { if !reduce { dim = true } }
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

