// La barre de session de la télé (maquettes : scène `session`, télé) : la même
// que sur ordinateur, en bas de l'image, plus haute, et « Reprendre » en tête
// des commandes. Elle se resserre par crans sans perdre une commande.

import KyberKit
import SwiftUI

/// Les commandes de la barre, dans leur ordre.
enum TVBarPart: String { case computer, state, resume, picture, sound, controls, share, sleep, recording, giveBack, end }

struct TVSessionBar: View {
    let facts: SessionBarFacts
    /// L'ordinateur d'un hôte, une console : rien à ouvrir sous son nom.
    var computerOpens = true
    /// « Mettre en veille » (console), « Rendre l'ordinateur » (ami).
    var sleep: String?
    var giveBack: String?
    /// Un invité voit l'enregistrement de l'hôte, sans pouvoir l'arrêter.
    var recordingStops = true
    /// La commande dont le panneau est ouvert.
    var open: TVBarPart?
    /// Où le focus peut aller : dans un panneau, seule sa commande est en dessous.
    var reach: (TVBarPart) -> Bool = { _ in true }
    let focus: FocusState<String?>.Binding
    let press: (TVBarPart) -> Void
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    /// Combien la barre s'est serrée : les états partent d'abord, puis l'air.
    private enum Step { case full, bare, tight }
    /// `measured` : dessinée pour être mesurée, sans rien qui prenne le focus.
    private struct Fit { var step = Step.full; var measured = false }
    static let height: CGFloat = 142
    /// Mesuré à part : changer de cran ne refait pas la commande qui a le focus.
    @State private var step = Step.full

    var body: some View {
        let shape = KNCutShape(radius: 14 * u, chamfer: 30 * u), width = 1920 - 128 * u
        row(Fit(step: step))
            .frame(width: width, height: Self.height * u)
            .background {
            ViewThatFits(in: .horizontal) {
                ForEach([Step.full, .bare, .tight], id: \.self) { f in
                    row(Fit(step: f, measured: true)).background { Color.clear.onAppear { step = f } }
                }
            }
            .frame(width: width).opacity(0).disabled(true).accessibilityHidden(true)
        }
        .background { SessionGlass(shape: shape, density: 0.88) }
        .overlay { shape.strokeBorder(SessionInk.line, lineWidth: 1).allowsHitTesting(false) }
        .clipShape(shape)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: Ecran.session("common.sessionBar")))
    }

    private func row(_ fit: Fit) -> some View {
        HStack(spacing: 0) {
            HStack(spacing: 0) {
                part(.computer, fit, enabled: computerOpens) { ink in
                    HStack(spacing: 16 * u) {
                        if facts.stele { CrystalBlockImage(shape: .stele, tint: .rubis, side: 62 * u).frame(width: 37.2 * u, height: 62 * u) } else { KNMark(product: .link, side: 57.2 * u) }
                        VStack(alignment: .leading, spacing: 0) {
                            KNText(facts.name, .custom(26, weight: 600, leading: 1.1), color: ink.main, wrap: .balance, maxLines: 2)
                            KNText(facts.place, .custom(22.62, leading: 1.22), color: ink.quiet, maxLines: 1)
                        }
                        .frame(maxWidth: (fit.step == .tight ? 182 : 247) * u, alignment: .leading)
                    }
                }
                part(.state, fit) { ink in
                    HStack(spacing: 16 * u) {
                        light
                        VStack(alignment: .leading, spacing: 0) {
                            KNText(facts.state, .custom(26, weight: 600, leading: 1.22), color: ink.main, maxLines: 1)
                            KNText(facts.latency, .custom(20.8, leading: 1.22, tracking: -0.035, mono: true), color: ink.quiet, maxLines: 1)
                        }
                        .frame(minWidth: 111.8 * u, alignment: .leading)
                    }
                }
            }
            .padding(.leading, 10 * u)
            .frame(height: Self.height * u)
            .background(SessionInk.soft)
            .fixedSize()
            seam.padding(.trailing, -34 * u)
            KNShareRow {
                group(.resume, .lire, Ecran.session("common.resume"), nil, fit)
                group(.picture, .displays, Ecran.session("group.picture"), facts.picture, fit, warns: facts.pictureWarns)
                group(.sound, facts.muted ? .muet : .sound, Ecran.session("group.sound"), facts.sound, fit)
                if let c = facts.controls { group(.controls, .commandes, Ecran.session("group.controls"), c, fit) }
                if let s = facts.share { group(.share, .sessionPartage, Ecran.session("group.share"), s, fit, calls: facts.shareCalls) }
                if let sleep { group(.sleep, .power, sleep, nil, fit) }
                if let time = facts.recording { recording(time, fit) }
                if let giveBack { group(.giveBack, .access, giveBack, nil, fit) }
                group(.end, .sessionFin, facts.end, nil, fit, tint: SessionInk.end)
            }
            .padding(.trailing, 18 * u)
        }
    }

    // MARK: Pièces

    private struct Ink { var main, quiet: Color; var on: Bool }

    private func part<L: View>(_ p: TVBarPart, _ fit: Fit, enabled: Bool = true, side: CGFloat = 20.8, tint: Color? = nil, @ViewBuilder _ label: @escaping (Ink) -> L) -> some View {
        TVBarPress(p, focus, measured: fit.measured, enabled: enabled, action: { press(p) }) { on in
            let dark = KN.color(0x05070A), r = RoundedRectangle(cornerRadius: 12 * u, style: .circular)
            label(on ? Ink(main: dark, quiet: dark, on: true) : Ink(main: tint ?? kn.text, quiet: tint ?? SessionInk.quiet, on: false))
                .padding(.horizontal, side * u)
                .frame(height: 122 * u)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background { on ? r.fill(KN.color(0xF2F5F6)) : r.fill(open == p && p != .end ? SessionInk.medium : .clear) }
        }
        .disabled(!reach(p))
        .accessibilityLabel(Text(verbatim: spoken(p)))
        .accessibilityAddTraits(open == p ? .isSelected : [])
    }

    private func group(_ p: TVBarPart, _ icon: KN.Icon, _ title: String, _ detail: String?, _ fit: Fit, calls: Bool = false, warns: Bool = false, tint: Color? = nil) -> some View {
        part(p, fit, side: fit.step == .full ? 22.1 : fit.step == .bare ? 15.6 : 10.9, tint: tint) { ink in
            VStack(alignment: .leading, spacing: 7.8 * u) {
                KNIcon(icon, side: 40.1 * u, color: ink.quiet)
                VStack(alignment: .leading, spacing: 0) {
                    KNText(title, .custom(26, weight: 600, leading: 1.22), color: ink.main, maxLines: 1).fixedSize()
                    if let detail, fit.step == .full || calls {
                        HStack(spacing: 9 * u) {
                            if calls { RoundedRectangle(cornerRadius: 3 * u).fill(ink.on ? ink.main : kn.accent).frame(width: 12.5 * u, height: 12.5 * u) }
                            KNText(detail, .custom(22.62, weight: calls ? 600 : 400, leading: 1.22), color: ink.on ? ink.main : warns ? kn.warn : calls ? kn.text : ink.quiet, maxLines: 1).fixedSize()
                        }
                    }
                }
            }
        }
    }

    private func recording(_ time: String, _ fit: Fit) -> some View {
        TVBarPress(.recording, focus, measured: fit.measured, enabled: recordingStops, action: { press(.recording) }) { on in
            HStack(spacing: 11.7 * u) {
                Circle().fill(on ? KN.color(0x05070A) : kn.bad).frame(width: 14.4 * u, height: 14.4 * u).frame(width: 31 * u)
                if fit.step != .tight { KNText(time, .custom(21.8, leading: 1.35, tracking: -0.035, mono: true), color: on ? KN.color(0x05070A) : SessionInk.recording, maxLines: 1).fixedSize() }
            }
            .padding(.horizontal, (fit.step == .full ? 20.8 : fit.step == .bare ? 15.6 : 10) * u)
            .frame(minWidth: 62 * u, minHeight: 70 * u)
            .background { RoundedRectangle(cornerRadius: 10 * u, style: .circular).fill(on ? KN.color(0xF2F5F6) : SessionInk.recordingFill) }
            .padding(.horizontal, (fit.step == .full ? 10.4 : 5.2) * u)
            .frame(height: 122 * u)
        }
        .layoutValue(key: KNHeld.self, value: true)
        .disabled(!reach(.recording))
        .accessibilityLabel(Text(verbatim: "\(Ecran.session(recordingStops ? "recording.stopRecording" : "recording.recording")), \(time)"))
    }

    private var light: some View {
        let r = RoundedRectangle(cornerRadius: 3 * u, style: .circular)
        return Group {
            switch facts.link {
            case .ok: r.fill(kn.ok)
            case .weak: r.fill(kn.warn)
            case .lost: r.strokeBorder(kn.bad, lineWidth: 2.5 * u)
            }
        }
        .frame(width: 18.2 * u, height: 18.2 * u)
    }

    /// La couture : le trait de la marque, de l'état vers les commandes ; pointillé quand le réseau faiblit.
    private var seam: some View {
        Canvas { ctx, _ in
            let s = Self.height * u
            ctx.translateBy(x: 10 * u, y: 0)
            ctx.fill(Path { $0.addLines([.zero, CGPoint(x: s, y: 0), CGPoint(x: 0, y: s)]); $0.closeSubpath() }, with: .color(SessionInk.soft))
            let line = Path { $0.move(to: CGPoint(x: 0, y: s)); $0.addLine(to: CGPoint(x: s, y: 0)) }
            if facts.link == .weak {
                ctx.stroke(line, with: .color(kn.warn), style: StrokeStyle(lineWidth: 2 * u, dash: [9 * u, 6 * u]))
            } else if facts.link == .ok {
                ctx.drawLayer { l in l.addFilter(.blur(radius: 3 * u)); l.stroke(line, with: .color(kn.accent), lineWidth: 2 * u) }
                ctx.stroke(line, with: .color(kn.beam), lineWidth: 2 * u)
            }
        }
        .frame(width: (Self.height + 20) * u, height: Self.height * u)
        .padding(.horizontal, -10 * u)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }

    private func spoken(_ p: TVBarPart) -> String {
        func two(_ k: String, _ v: String) -> String { "\(Ecran.session(k)), \(v)" }
        return switch p {
        case .computer: "\(facts.name), \(facts.place)"
        case .state: "\(Ecran.session("group.statistics")), \(facts.state), \(facts.latency)"
        case .resume: Ecran.session("common.resume")
        case .picture: two("group.picture", facts.picture)
        case .sound: two("group.sound", facts.sound)
        case .controls: two("group.controls", facts.controls ?? "")
        case .share: two("group.share", facts.share ?? "")
        case .sleep: sleep ?? ""
        case .recording: Ecran.session("recording.stopRecording")
        case .giveBack: giveBack ?? ""
        case .end: facts.end
        }
    }
}

/// Où se tient chaque commande : le panneau se centre au-dessus d'elle.
struct TVBarFrames: PreferenceKey {
    static let defaultValue: [TVBarPart: CGRect] = [:]
    static func reduce(value: inout [TVBarPart: CGRect], nextValue: () -> [TVBarPart: CGRect]) { value.merge(nextValue()) { $1 } }
}

/// Une commande de la barre ; mesurée, son dessin seul.
private struct TVBarPress<L: View>: View {
    let part: TVBarPart
    let focus: FocusState<String?>.Binding
    let measured, enabled: Bool
    let action: () -> Void
    @ViewBuilder let label: (Bool) -> L
    init(_ part: TVBarPart, _ focus: FocusState<String?>.Binding, measured: Bool, enabled: Bool, action: @escaping () -> Void, @ViewBuilder label: @escaping (Bool) -> L) {
        (self.part, self.focus, self.measured, self.enabled, self.action, self.label) = (part, focus, measured, enabled, action, label)
    }
    var body: some View {
        if measured { label(false) } else { TVPress(id: part.focusID, focus: focus, enabled: enabled, action: action, label: label).modifier(TVBarPlace(part: part)) }
    }
}

private struct TVBarPlace: ViewModifier {
    let part: TVBarPart
    func body(content: Content) -> some View {
        content.background { GeometryReader { g in Color.clear.preference(key: TVBarFrames.self, value: [part: g.frame(in: .named(SessionBoardSpace.name))]) } }
    }
}

/// Sous la barre : comment fermer, et ce que reçoit le jeu pendant ce temps.
struct TVBarHelp: View {
    /// Un panneau est ouvert : Retour remonte d'un niveau.
    let deep: Bool
    /// Les touches de la combinaison ; nil : coupée dans les réglages.
    let combo: String?
    @Environment(\.knUnit) private var u

    var body: some View {
        // L'anglais, au plus grand texte, ne tient pas : les deux aides rétrécissent ensemble.
        ViewThatFits(in: .horizontal) { helps; helps.environment(\.knUnit, u * 0.84) }
            .frame(width: 1920 - 128 * u)
    }

    private var helps: some View { Helps(deep: deep, combo: combo) }
}

private struct Helps: View {
    let deep: Bool
    let combo: String?
    @Environment(\.knUnit) private var u

    var body: some View {
        HStack(spacing: 0) {
            pill { parts(Ecran.session(deep ? "tv.backPreviousLevelBackTo" : "tv.backOrCloseTheMenu")) }
            Spacer(minLength: 24 * u)
            pill { KNText(Ecran.session("tv.whileTheMenuIsOpen"), .custom(22.88, leading: 1.35), maxLines: 1) }
        }
    }

    private func pill<C: View>(@ViewBuilder _ content: () -> C) -> some View {
        content().padding(.horizontal, 18.3 * u).frame(height: 46.9 * u)
            .background { SessionGlass(shape: RoundedRectangle(cornerRadius: 9 * u, style: .circular), density: 0.88) }
            .fixedSize()
    }

    /// « Retour ou {combo} : fermer le menu » : la combinaison dessinée à sa place.
    private func parts(_ s: String) -> some View {
        let p = s.components(separatedBy: "{c}")
        return HStack(spacing: 7.4 * u) {
            ForEach(Array(p.enumerated()), id: \.offset) { i, t in
                if i > 0, let combo { PadCombo(keys: combo, size: 18.3, plus: 400) }
                KNText(t.trimmingCharacters(in: .whitespaces), .custom(22.88, leading: 1.35), maxLines: 1)
            }
        }
    }
}
