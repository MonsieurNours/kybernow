// Les étapes d'une connexion (docs/plongee.md, « Les étapes ») : ce que montre
// l'écran, calculé par kybernow_rules::steps. L'app dit ce que le cœur annonce ;
// le trait et la lueur du grand bloc suivent tout seuls, à la même heure.
//
//     let steps = CrystalSteps(.computer, block: block)
//     steps.at(.connecting)                   // Status du cœur
//     CrystalStepsReader(steps) { view in     // redessine quand il le faut, jamais plus
//         ForEach(view.rows) { Ligne($0) }    // KNStepMark($0, …) pour la marque
//     }
//     steps.picture(); block.open()           // l'image est là : elle n'attend pas
//     steps.stop(); block.close()             // annulée, ou en échec ; une nouvelle connexion : un nouvel objet

import KyberNowBlock
import QuartzCore
import SwiftUI

@MainActor
final class CrystalSteps: ObservableObject {
    enum Route: UInt8 { case computer, console, consoleAsleep }
    enum Stage: UInt8 { case preparing, connecting, firstImages, restarting }

    struct Row: Identifiable {
        enum State: UInt8 { case todo, now, done }
        let id: Int
        fileprivate let raw: KnStepRow
        var state: State { State(rawValue: raw.state) ?? .todo }
        /// Clés des textes, « domaine:chemin » (apps/core/src/i18n/ecrans).
        var labelKey: String { String(cString: kn_steps_label_key(raw.label)) }
        /// La phrase écrite dessous. Sa place reste réservée quand `noteAlpha` est à 0.
        var noteKey: String { String(cString: kn_steps_note_key(raw.note)) }
        var noteAlpha: Double { Double(raw.note_alpha) }
        /// La couleur du texte : de « à venir » à « en cours », puis « faite ».
        var now: Double { Double(raw.now) }
        var done: Double { Double(raw.done) }
        var plaster: (accent: Double, fill: Double) { (Double(raw.plaster_accent), Double(raw.plaster_fill)) }
        var crystal: (accent: Double, fill: Double) { (Double(raw.crystal_accent), Double(raw.crystal_fill)) }
        var line: Double { Double(raw.line) }
        /// La lumière : son opacité, et le morceau éclairé de la coupe.
        var light: (alpha: Double, from: Double, to: Double) { (Double(raw.light), Double(raw.from), Double(raw.to)) }
    }

    struct Moment {
        let rows: [Row]
        /// À partir de 0.
        let current: Int
        let restarting: Bool
    }

    /// L'étape affichée change, ou la Station redémarre : l'annonce du lecteur d'écran (`spokenKey` : {i}, {n}, {t}).
    var onStep: ((Moment) -> Void)?
    static var spokenKey: String { String(cString: kn_steps_spoken_key()) }

    /// Vrai : redessiner à chaque image. Suivi par `CrystalStepsReader`.
    @Published fileprivate(set) var moving = true

    private let state: OpaquePointer
    private weak var block: CrystalBlock?
    private var told: (Int, Bool)?
    private var alarm = 0

    /// `block` : le grand bloc de l'écran, dont le trait suit les étapes.
    init(_ route: Route, block: CrystalBlock? = nil, reduced: Bool = false) {
        state = kn_steps_new(route.rawValue, reduced)
        self.block = block
    }

    deinit { kn_steps_free(state) }

    /// Le cœur annonce une étape ; dans n'importe quel ordre.
    func at(_ stage: Stage) { kn_steps_at(state, stage.rawValue); wake() }
    /// L'image est là. À appeler avec `CrystalBlock.open`.
    func picture() { stop() }
    /// La connexion est annulée ou a échoué. À appeler avec `CrystalBlock.close`, avant ou après : l'écran peut encore
    /// se dessiner en partant, il ne rallume plus le bloc. Une nouvelle connexion demande un nouvel objet.
    func stop() {
        block = nil
        onStep = nil
        kn_steps_picture(state)
        wake()
    }
    func setReduced(_ on: Bool) { kn_steps_set_reduced(state, on); wake() }

    /// Redessiner dès maintenant : ce qu'avait prévu la dernière image ne compte plus.
    private func wake() {
        alarm += 1
        if !moving { moving = true }
    }

    /// Ce qu'il faut montrer maintenant. `CrystalStepsReader` l'appelle ; `now` : pour une capture.
    func moment(at now: Double = CACurrentMediaTime() * 1000) -> Moment {
        var v = KnStepsView()
        kn_steps_tick(state, now, &v)
        let r = v.rows
        let m = Moment(rows: [r.0, r.1, r.2].prefix(Int(v.count)).enumerated().map { Row(id: $0.offset, raw: $0.element) }, current: Int(v.current), restarting: v.restarting)
        let changed = told.map { $0 != (m.current, m.restarting) } ?? true
        told = (m.current, m.restarting)
        alarm += 1
        let turn = alarm
        // Une vue en train de se dessiner ne change rien : la suite attend son tour.
        if changed {
            block?.step(m.current + 1, of: m.rows.count)
            DispatchQueue.main.async { [weak self] in self?.onStep?(m) }
        }
        if v.next > 0 {
            DispatchQueue.main.async { [weak self] in if let self, self.alarm == turn, self.moving { self.moving = false } }
            if v.next.isFinite {
                DispatchQueue.main.asyncAfter(deadline: .now() + v.next / 1000) { [weak self] in if let self, self.alarm == turn, !self.moving { self.moving = true } }
            }
        }
        return m
    }
}

/// Redessine `content` pendant qu'une étape avance, et se tait le reste du temps ou quand la fenêtre est cachée.
struct CrystalStepsReader<Content: View>: View {
    @ObservedObject private var steps: CrystalSteps
    @Environment(\.accessibilityReduceMotion) private var calm
    private let content: (CrystalSteps.Moment) -> Content

    init(_ steps: CrystalSteps, @ViewBuilder content: @escaping (CrystalSteps.Moment) -> Content) {
        self.steps = steps
        self.content = content
    }

    var body: some View {
        TimelineView(.animation(paused: !steps.moving)) { _ in content(steps.moment()) }
            .onAppear { steps.setReduced(calm) }
            .onChange(of: calm) { _, on in steps.setReduced(on) }
    }
}
