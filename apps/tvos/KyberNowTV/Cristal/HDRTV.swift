// « Réglage du HDR » (docs/hdr.md ; maquettes : manettes.h1 à h4 et hf) :
// quatre mires dessinées en HDR par l'app (`HDRPatternView`, qui passe aussi le
// téléviseur en HDR10 le temps de la page), et sous elles ce qu'il faut
// chercher, en trois dessins. Gauche et droite règlent la valeur, OK passe à la
// suite, Retour revient d'une étape.

import KyberKit
import SwiftUI

private func g(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.games("hdr." + key, values) }

struct HDRCalibrationView: View {
    @EnvironmentObject private var app: AppModel
    @StateObject private var model: HDRCalibrationModel
    @State private var done = false

    init() {
        let model = HDRCalibrationModel(screen: HDRCalibrationStore.ScreenRef.current() ?? .init())
        #if DEBUG
        // `-calibrationStep 0…3` : ouvert sur cette étape (démonstration).
        for _ in 0 ..< min(3, max(0, UserDefaults.standard.integer(forKey: "calibrationStep"))) { model.next() }
        #endif
        _model = StateObject(wrappedValue: model)
    }

    var body: some View {
        TVCalibration(step: model.step, values: model.values, done: done, turn: { model.adjust($0) }, next: next, back: back,
                      again: { while !model.isFirst { model.back() }; done = false }, automatic: { model.resetToAutomatic(); close() }, close: close) {
            HDRPatternView(model: model)
        }
        .knTheme(.spectre, alwaysDark: true)
    }

    private func next() { if model.isLast { model.done(); done = true } else { model.next() } }
    private func back() { if done || model.isFirst { close() } else { model.back() } }
    private func close() { app.screen = app.calibrationReturn }
}

struct TVCalibration<Pattern: View>: View {
    typealias Step = HDRCalibrationModel.Step
    let step: Step
    let values: HDRLuminance
    let done: Bool
    let turn: (Int) -> Void
    let next: () -> Void
    let back: () -> Void
    let again: () -> Void
    let automatic: () -> Void
    let close: () -> Void
    @ViewBuilder let pattern: () -> Pattern
    @FocusState private var focus: String?
    @State private var tv = TVFocus()
    @Environment(\.kn) private var kn

    private var n: Int { step.rawValue + 1 }

    var body: some View {
        ZStack(alignment: .topLeading) {
            if done { kn.background; recap } else {
                pattern()
                panel.frame(width: 1500).frame(maxHeight: .infinity, alignment: .bottom).padding(.leading, 210).padding(.bottom, 44)
            }
        }
        .frame(width: 1920, height: 1080, alignment: .topLeading)
        .ignoresSafeArea()
        .environment(\.tvFocus, tv)
        .defaultFocus($focus, done ? "fini" : "valeur")
        .tvKeepsFocus($focus, done ? "fini" : "valeur")
        // L'étape a changé : la valeur d'abord, et un second appui déjà parti ne saute rien.
        .onChange(of: step) { _, _ in tv.settles(); focus = "valeur" }
        .onChange(of: done) { _, on in tv.settles(); focus = on ? "fini" : "valeur" }
        .onExitCommand(perform: back)
        .onAppear {
            #if DEBUG
            if TVVitrine.on { tv.shown = done ? "fini" : "valeur" }
            #endif
        }
        .accessibilityAddTraits(.isModal)
    }

    // MARK: Une étape

    private var panel: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .firstTextBaseline) {
                KNText(g("\(n)"), .title(44), maxLines: 1).accessibilityAddTraits(.isHeader)
                Spacer(minLength: 20)
                KNText(g("of4", ["x": "\(n)"]), .body(28), color: kn.muted, maxLines: 1).fixedSize()
            }
            KNText(g(quest), .custom(33, weight: 600), maxLines: 2).padding(.top, 12)
            KNText(g(about), .body(26), color: kn.textSecond, maxLines: 2).padding(.top, 6)
            signs
            HStack(spacing: 22) {
                KNIcon(.retour, side: 37, color: kn.muted)
                TVPress(id: "valeur", focus: $focus, action: next) { on in
                    GeometryReader { geo in
                        ZStack(alignment: .leading) {
                            RoundedRectangle(cornerRadius: 6, style: .circular).fill(kn.lineStrong)
                            RoundedRectangle(cornerRadius: 6, style: .circular).fill(kn.accent).frame(width: geo.size.width * part)
                                .overlay(alignment: .trailing) { RoundedRectangle(cornerRadius: 7, style: .circular).fill(kn.text).frame(width: 26, height: 42).offset(x: 13) }
                        }
                    }
                    .frame(height: 12).padding(.horizontal, 14).frame(height: 64)
                    .overlay { if on { RoundedRectangle(cornerRadius: 14, style: .circular).stroke(kn.text, lineWidth: 4).padding(-2) } }
                }
                .onMoveCommand { way in if way == .left { turn(-1) } else if way == .right { turn(1) } }
                .accessibilityLabel(Text(verbatim: g("\(n)"))).accessibilityValue(Text(verbatim: light(step)))
                .accessibilityAdjustableAction { turn($0 == .increment ? 1 : -1) }
                KNIcon(.suite, side: 37, color: kn.muted)
                KNText(light(step), .custom(26, mono: true), color: kn.textSecond, maxLines: 1).fixedSize().frame(width: 190, alignment: .trailing)
            }
            .padding(.bottom, 26)
            .focusSection()
            HStack(spacing: 18) {
                TVItem(title: g(step == .desktopWhite ? "done" : "next"), id: "suivant", focus: $focus, look: .primary, action: next)
                TVItem(title: step == .peak ? Ecran.link("connection.cancel") : g("back"), id: "recule", focus: $focus, action: back)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .focusSection()
            .defaultFocus($focus, "suivant", priority: .userInitiated)
        }
        .padding(EdgeInsets(top: 38, leading: 56, bottom: 36, trailing: 56))
        .background { KNCutShape(radius: 24, chamfer: 34).fill(KN.color(0x0B0F15, 0.97)) }
        .overlay { KNCutShape(radius: 24, chamfer: 34).strokeBorder(kn.line, lineWidth: 2) }
    }

    private var quest: String { switch step { case .peak, .fullFrame: "raiseItUntilTheSymbol"; case .black: "lowerItUntilTheSymbol"; case .desktopWhite: "pickAWhitePageThat" } }
    private var about: String { switch step { case .peak: "aSunASparkBeyond"; case .fullFrame: "aFieldOfSnowA"; case .black: "aCellarAtNightToo"; case .desktopWhite: "yourDocumentsAndMenusGames" } }

    @ViewBuilder private var signs: some View {
        if step == .desktopWhite {
            HStack(spacing: 0) {
                ForEach(Array(["softLight", "officeLight", "veryBrightRoom"].enumerated()), id: \.offset) { i, k in
                    if i > 0 { Spacer(minLength: 20) }
                    KNText(g(k), .custom(25, weight: 500, leading: 1.25), color: kn.textSecond, maxLines: 1).fixedSize()
                }
            }
            .padding(.leading, 60).padding(.trailing, 190).padding(.top, 20).padding(.bottom, 12)
        } else {
            let inks: [UInt32] = step == .black ? [0x6A747C, 0x1B2024, 0x030405] : [0xAAB4BA, 0xEEF1F2, 0xFFFFFF]
            HStack(spacing: 44) {
                ForEach(Array(["visibleKeepGoing", "barelyVisibleThatsIt", "goneGoBackALittle"].enumerated()), id: \.offset) { i, k in
                    HStack(spacing: 18) {
                        RoundedRectangle(cornerRadius: 8, style: .circular).fill(KN.color(step == .black ? 0x030405 : 0xFFFFFF))
                            .overlay { TVSign().fill(KN.color(inks[i])).frame(width: 42, height: 42) }
                            .frame(width: 112, height: 70)
                            .overlay { RoundedRectangle(cornerRadius: 9, style: .circular).stroke(i == 1 ? kn.accent : kn.lineStrong, lineWidth: i == 1 ? 4 : 2).padding(i == 1 ? -2 : -1) }
                        KNText(g(k), .custom(25, weight: i == 1 ? 620 : 400, leading: 1.25), maxLines: 2)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            .padding(.top, 24).padding(.bottom, 22)
        }
    }

    private func value(_ s: Step) -> Double { switch s { case .peak: values.max; case .fullFrame: values.fullFrame; case .black: values.min; case .desktopWhite: values.sdrWhite } }

    /// La place de la valeur : chaque cran compte autant à l'œil, en bas comme en haut.
    private var part: Double {
        let (low, high): (Double, Double) = switch step { case .peak, .fullFrame: (100, 10000); case .black: (0.005, 1); case .desktopWhite: (80, 480) }
        return min(1, max(0, log(max(value(step), low) / low) / log(high / low)))
    }

    private func light(_ s: Step) -> String {
        let v = value(s)
        guard s == .black else { return g("nits", ["x": TVNumbers.grouped(Int(v.rounded()))]) }
        return g("nits2", ["x": String(format: v < 0.1 ? "%.3f" : "%.2f", locale: Locale(identifier: LanguageChoice.effective), v)])
    }

    // MARK: C'est réglé

    private var recap: some View {
        VStack(alignment: .leading, spacing: 0) {
            KNText(g("thisScreenIsCalibrated"), .title(64, tracking: -0.03), maxLines: 1).accessibilityAddTraits(.isHeader)
            KNText(g("gamesNowKnowItsReal"), .body(32), color: kn.textSecond).padding(.top, 20).padding(.bottom, 40)
            ForEach(Step.allCases, id: \.rawValue) { s in
                HStack {
                    KNText(g("\(s.rawValue + 1)"), .custom(30, weight: 620), maxLines: 1)
                    Spacer(minLength: 20)
                    KNText(light(s), .custom(28, mono: true), maxLines: 1).fixedSize()
                }
                .frame(height: 84)
                .overlay(alignment: .top) { kn.line.frame(height: 2) }
                .accessibilityElement(children: .combine)
            }
            HStack(spacing: 18) {
                TVItem(title: g("done"), id: "fini", focus: $focus, look: .primary, action: close)
                TVItem(title: g("startAgain"), id: "refait", focus: $focus, action: again)
                TVItem(title: g("backToAutomatic"), id: "auto", focus: $focus, look: .bar, action: automatic)
            }
            .padding(.top, 44)
            .focusSection()
        }
        .frame(width: 1160, alignment: .leading)
        .padding(.leading, 380).padding(.top, 150)
    }
}

/// Le symbole de KyberNow, celui de la mire.
struct TVSign: Shape {
    static let path: Path = { var p = KN.path(KN.Mark.topLeft); p.addPath(KN.path(KN.Mark.bottomRight)); return p }()
    func path(in r: CGRect) -> Path { Self.path.applying(CGAffineTransform(translationX: r.minX, y: r.minY).scaledBy(x: r.width / 48, y: r.height / 48)) }
}
