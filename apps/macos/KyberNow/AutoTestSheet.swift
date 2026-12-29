// Le test du profil Auto sur Mac (docs/link-ui.md, « Profil Auto et débit
// adaptatif ») : une fenêtre posée sur l'accueil ou les réglages, le bloc à
// gauche dont le trait avance avec les étapes, puis les réglages proposés.
// Rien ne change avant « Appliquer ». Le modèle et les textes sont communs aux
// apps Apple (AutoProfile.swift).

import KyberKit
import SwiftUI

/// Présente le test par-dessus l'accueil et les réglages.
struct AutoTestPresenter: ViewModifier {
    @ObservedObject var model: AutoTestModel

    func body(content: Content) -> some View {
        content
            .disabled(model.panel != nil)
            .accessibilityHidden(model.panel != nil)
            .overlay { if model.panel != nil { AutoTestScene(model: model) } }
            .animation(.linear(duration: 0.2), value: model.panel != nil)
    }
}

private struct AutoTestScene: View {
    @ObservedObject var model: AutoTestModel

    #if os(iOS)
    static var here: String { ComputerSettings.hereInline }
    #else
    static var here: String { rg("thisDeviceInline") }
    #endif

    private var facts: AutoTestFacts {
        var f = AutoTestFacts(tint: model.host?.crystal ?? .spectre, name: model.host?.name ?? "")
        switch model.phase {
        case let .running(steps):
            // Les étapes du cœur, avec les noms de cet appareil et de l'ordinateur.
            let named = ["n": f.name, "lemoi": Self.here]
            f.steps = steps.count == 5 ? steps.enumerated().map { i, s in AutoTestStep(key: s.key, title: rg("test.etapes.\(i)", named), state: s.state) } : steps
        case let .done(r, choices):
            // Les choix du cœur, dits comme les réglages d'« Image ».
            f.choices = choices.map { c in
                let on = r.yuv444, id = ["mode": "def", "yuv444": "couleurs", "bitrate": "debit", "transport": "transport", "adaptive": "adaptatif", "codec": "codec"][c.key]
                let value = switch c.key {
                case "mode": "\(r.width) × \(r.height) · \(r.refresh) Hz"
                case "yuv444": rg("value.couleurs.\(on ? 1 : 0)")
                case "adaptive": rg("yes")
                default: c.value
                }
                return .init(id: c.key, title: id.map { rg("setting.\($0).label") } ?? c.title, value: value, reason: c.reason)
            }
        case let .failed(text): f.failed = text
        }
        return f
    }

    private static func picture(_ id: UUID) -> CGImage? {
        #if os(iOS)
        AppModel.shared?.store.imagery.cgImage(id)
        #else
        AppModel.shared.store.imagery.cgImage(id)
        #endif
    }

    var body: some View {
        AutoTestView(facts: facts, here: Self.here, picture: model.host.flatMap { h in Self.picture(h.id) }) { a in
            switch a { case .cancel: model.cancel(); case .again: model.start(); case .apply: model.apply() }
        }
        .knTheme(facts.tint)
    }
}

struct AutoTestFacts {
    struct Choice: Identifiable { var id: String, title: String, value: String, reason: String }
    var tint: KN.Tint = .spectre
    var name = ""
    var steps: [AutoTestStep] = []
    var choices: [Choice]?
    var failed: String?
}

struct AutoTestView: View {
    enum Action { case cancel, again, apply }
    let facts: AutoTestFacts
    var here = rg("thisDeviceInline")
    let picture: CGImage?
    let act: (Action) -> Void
    @Environment(\.kn) private var kn
    @Environment(\.dynamicTypeSize) private var type
    @Environment(\.knFrozen) private var frozen
    @Environment(\.accessibilityReduceMotion) private var reduce

    private var progress: Double {
        guard facts.choices == nil, !facts.steps.isEmpty else { return 1 }
        let done = facts.steps.filter { switch $0.state { case .done, .skipped, .running: true; case .waiting: false } }.count
        return Double(done) / Double(facts.steps.count)
    }

    var body: some View {
        GeometryReader { geo in
            let u = min(1.6, max(0.8, min(geo.size.width / 1280, geo.size.height / 800)))
            #if os(iOS)
            if geo.size.width < 960 || geo.size.height < 560 || type.isAccessibilitySize { tall(geo) } else { window(u) }
            #else
            window(u)
            #endif
        }
    }

    #if os(iOS)
    /// Au téléphone : tout l'écran, le bloc en haut, le reste dessous. Couché ou en très grand texte, la page défile.
    private func tall(_ geo: GeometryProxy) -> some View {
        let u = min(1.6, max(1, type.knScale)), i = geo.safeAreaInsets, high = geo.size.height + i.top + i.bottom, wide = min(geo.size.width, 440), short = high < 700 || u > 1.15
        return ZStack(alignment: .top) {
            KN.Colors.background.color
            ScrollView {
                VStack(spacing: 0) {
                    if !short || high > 560 {
                        TestBlock(progress: progress, opening: facts.choices == nil ? 0 : 0.4, tint: facts.tint, picture: picture, area: CGSize(width: 780, height: 488), center: CGPoint(x: 390, y: 244))
                            .environment(\.knUnit, 0.5)
                            .animation(reduce || frozen != nil ? nil : .timingCurve(0.2, 0.9, 0.1, 1, duration: 0.62), value: progress)
                            .animation(reduce || frozen != nil ? nil : .timingCurve(0.5, 0.04, 0.36, 1, duration: 0.62), value: facts.choices != nil)
                            .frame(width: 390, height: 244).clipped().accessibilityHidden(true)
                    } else { Color.clear.frame(height: max(20, i.top)) }
                    content(u, true).padding(.horizontal, 20).padding(.top, 6)
                        .frame(minHeight: max(0, high - 244 - 34), alignment: .top)
                        .padding(.bottom, 34)
                }
                .frame(width: wide).frame(maxWidth: .infinity)
            }
            .scrollBounceBehavior(.basedOnSize).scrollIndicators(.hidden)
        }
        .ignoresSafeArea()
        .accessibilityElement(children: .contain).accessibilityAddTraits(.isModal)
        .environment(\.knUnit, u).environment(\.rgPhone, true)
    }
    #endif

    private func window(_ u: CGFloat) -> some View {
        Group {
            let shape = KNCutShape(radius: 18 * u, chamfer: 28 * u)
            ZStack {
                KN.Colors.background.color.opacity(0.78).ignoresSafeArea()
                ZStack(alignment: .topLeading) {
                    TestBlock(progress: progress, opening: facts.choices == nil ? 0 : 0.4, tint: facts.tint, picture: picture)
                        .animation(reduce || frozen != nil ? nil : .timingCurve(0.2, 0.9, 0.1, 1, duration: 0.62), value: progress)
                        .animation(reduce || frozen != nil ? nil : .timingCurve(0.5, 0.04, 0.36, 1, duration: 0.62), value: facts.choices != nil)
                        .frame(width: 390 * u, height: 560 * u).clipped().accessibilityHidden(true)
                    content(u).frame(width: 514 * u, height: 498 * u, alignment: .topLeading).offset(x: 390 * u, y: 34 * u)
                }
                .frame(width: 940 * u, height: 560 * u, alignment: .topLeading)
                .background { shape.fill(KN.Colors.background.color) }
                .clipShape(shape)
                .overlay { shape.strokeBorder(kn.lineStrong, lineWidth: 1).allowsHitTesting(false) }
                .accessibilityElement(children: .contain).accessibilityAddTraits(.isModal)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .environment(\.knUnit, u)
        }
    }

    @ViewBuilder private func content(_ u: CGFloat, _ phone: Bool = false) -> some View {
        if let list = facts.choices { proposed(list, u, phone) } else { running(u, phone) }
    }

    private func running(_ u: CGFloat, _ phone: Bool) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            KNText(rg("test.titre"), .title(phone ? 27 : 30)).accessibilityAddTraits(.isHeader)
            KNText(rg("test.intro", ["lemoi": here]), .custom(16), color: kn.muted).frame(maxWidth: 528 * u, alignment: .leading).padding(.top, 8 * u)
            if let failed = facts.failed {
                RgWarn(failed).padding(.top, 20 * u)
            } else {
                VStack(spacing: 0) { ForEach(facts.steps) { step($0, u, phone) } }
                    .padding(.top, 1).overlay(alignment: .top) { kn.line.frame(height: 1) }.padding(.top, 16 * u)
            }
            Spacer(minLength: 14 * u)
            HStack(spacing: 8 * u) {
                if facts.failed != nil { KNButton(rg("test.refaire"), kind: .primary) { act(.again) }.keyboardShortcut(.defaultAction) }
                KNButton(rg("test.annuler")) { act(.cancel) }.keyboardShortcut(.cancelAction)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    private func step(_ s: AutoTestStep, _ u: CGFloat, _ phone: Bool) -> some View {
        var words = rg("test.attente"), ink = kn.muted, mono = false
        var mark = AnyView(RoundedRectangle(cornerRadius: 4 * u, style: .circular).strokeBorder(kn.lineStrong, lineWidth: 1.5 * u))
        switch s.state {
        case .waiting: break
        case .running:
            (words, ink) = (rg("test.encours"), kn.text)
            mark = AnyView(RoundedRectangle(cornerRadius: 4 * u, style: .circular).fill(LinearGradient(stops: [.init(color: kn.accent, location: 0.5), .init(color: .clear, location: 0.5)], startPoint: .topLeading, endPoint: .bottomTrailing)).overlay { RoundedRectangle(cornerRadius: 4 * u, style: .circular).strokeBorder(kn.accent, lineWidth: 1.5 * u) })
        case let .done(t): (words, ink, mono) = (t.replacingOccurrences(of: " :", with: "\u{202F}:"), kn.text, true); mark = AnyView(KNIcon(.ok, side: KNIcon.side(for: 14) * u, color: kn.ok))
        case let .skipped(t): words = t; mark = AnyView(KNIcon(.fleche, side: KNIcon.side(for: 14) * u, color: kn.faint))
        }
        return HStack(spacing: 13 * u) {
            mark.frame(width: 16 * u, height: 16 * u)
            if phone { KNText(s.title, .custom(15, weight: 560), color: ink).frame(maxWidth: .infinity, alignment: .leading) } else { KNText(s.title, .custom(15.5, weight: 560), color: ink, maxLines: 1).fixedSize(); Spacer(minLength: 0) }
            KNText(words, mono ? .custom(phone ? 12 : 13, tracking: -0.02, mono: true) : .custom(14.5), color: ink, maxLines: 2, align: .trailing)
        }
        .frame(minHeight: 49 * u).padding(.bottom, 1).overlay(alignment: .bottom) { kn.line.frame(height: 1) }
        .accessibilityElement(children: .combine)
    }

    private func proposed(_ list: [AutoTestFacts.Choice], _ u: CGFloat, _ phone: Bool) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            KNText(rg("test.propose"), .title(phone ? 27 : 30)).accessibilityAddTraits(.isHeader)
            VStack(spacing: 0) {
                ForEach(list) { c in
                    HStack(spacing: 16 * u) {
                        KNText(c.title, .custom(15), color: kn.muted, wrap: phone ? .plain : .pretty, maxLines: phone ? 3 : 1).frame(width: (phone ? 112 : 172) * u, alignment: .leading)
                        (phone ? AnyLayout(VStackLayout(alignment: .leading, spacing: 0)) : AnyLayout(HStackLayout(alignment: .firstTextBaseline, spacing: 12 * u))) {
                            KNText(c.value, .custom(16, weight: 620, leading: 1.25), maxLines: 1).fixedSize()
                            KNText(c.reason, .custom(14.5, leading: 1.25), color: kn.muted, maxLines: phone ? 3 : 2)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .padding(.top, 1).frame(minHeight: (phone ? 58 : 54) * u).overlay(alignment: .top) { kn.line.frame(height: 1) }
                    .accessibilityElement(children: .combine)
                }
            }
            .padding(.top, 12 * u)
            Spacer(minLength: 14 * u)
            RgControls(spacing: 8) {
                KNButton(rg("test.appliquer"), kind: .primary, size: .large) { act(.apply) }.keyboardShortcut(.defaultAction)
                KNButton(rg("test.annuler"), size: .large) { act(.cancel) }.keyboardShortcut(.cancelAction)
                KNButton(rg("test.refaire"), kind: .bare, size: .small) { act(.again) }
            }
            #if DEBUG
            // Vitrine : la note de la maquette, pour comparer les boutons à leur place.
            if Available.everything { KNText(LanguageChoice.effective == "fr" ? "Mesures d’exemple" : "Example measurements", .custom(14), color: kn.muted).padding(.top, 10 * u) }
            #endif
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
}

/// Le bloc fixe : ses deux moitiés s'écartent sur la dernière image de
/// l'ordinateur, le trait avance avec les étapes. Mesures des maquettes
/// (`moteur.js`, bloc « fixe ») : côté 236, centre 190 × 250.
private struct TestBlock: View, Animatable {
    var progress: Double
    var opening: Double
    let tint: KN.Tint
    let picture: CGImage?
    /// La place où l'image s'ouvre, et le centre du bloc.
    var area = CGSize(width: 390, height: 560)
    var center = CGPoint(x: 190, y: 250)
    @Environment(\.kn) private var kn
    @Environment(\.knUnit) private var u

    var animatableData: AnimatablePair<Double, Double> {
        get { .init(progress, opening) }
        set { (progress, opening) = (newValue.first, newValue.second) }
    }

    var body: some View {
        let f = pow(opening, 1.7), k = 1 + 0.45 * f, half = 364.7 * f, long = 236 * 0.659 * k, away = half / 2.squareRoot()
        let night = kn.dark ? "nuit" : "jour", side = 238 * k * u
        ZStack {
            if opening == 0 {
                KNImage("p-\(tint == .glacier ? "glacier" : "spectre")-\(night)").aspectRatio(contentMode: .fill).frame(width: side * 0.955, height: side * 0.955)
                    .scaleEffect(y: -1).blur(radius: 7 * u).opacity(0.5)
                    .mask { LinearGradient(stops: [.init(color: .black, location: 0), .init(color: .clear, location: 0.2)], startPoint: .top, endPoint: .bottom) }
                    .offset(y: side * 0.96)
            }
            if opening > 0 {
                // Pas encore d'image de cet ordinateur : la lumière de sa teinte.
                Group { if let picture { Image(decorative: picture, scale: 1).resizable().interpolation(.high).aspectRatio(contentMode: .fill) } else { LinearGradient(colors: [kn.sheath.opacity(0.12), kn.sheath.opacity(0.4), kn.sheath.opacity(0.12)], startPoint: .topLeading, endPoint: .bottomTrailing) } }
                    .frame(width: area.width * u, height: area.height * u)
                    .mask { Rectangle().frame(width: 2 * long * u, height: 2 * half * u).rotationEffect(.degrees(-45)) }
                ForEach([-1.0, 1.0], id: \.self) { d in
                    Rectangle().fill(LinearGradient(colors: [kn.sheath.opacity(0.95), kn.sheath.opacity(0.7), kn.sheath.opacity(0)], startPoint: d < 0 ? .top : .bottom, endPoint: d < 0 ? .bottom : .top))
                        .frame(width: 2 * long * u, height: 14 * u).offset(y: d * (half - 3) * u).rotationEffect(.degrees(-45))
                }
            }
            if opening == 0 {
                // La coupe, éteinte : une lueur de la teinte.
                Rectangle().fill(kn.sheath.opacity(0.55)).frame(width: 318 * u, height: 5 * u).blur(radius: 1.5 * u).rotationEffect(.degrees(-45))
            }
            KNImage("g-\(night)").frame(width: side, height: side).offset(x: -away * u, y: -away * u)
            KNImage("d-\(tint == .glacier ? "glacier" : "spectre")-\(night)").frame(width: side, height: side).offset(x: away * u, y: away * u)
            if opening == 0, progress > 0 {
                let reach = 228 * u
                Path { $0.move(to: CGPoint(x: 0, y: reach)); $0.addLine(to: CGPoint(x: reach * progress, y: reach * (1 - progress))) }
                    .stroke(kn.beam, style: StrokeStyle(lineWidth: 1.6 * u, lineCap: .round))
                    .shadow(color: kn.sheath, radius: 2 * u).shadow(color: kn.sheath, radius: 5 * u)
                    .frame(width: reach, height: reach)
            }
        }
        .position(x: center.x * u, y: center.y * u)
    }
}
