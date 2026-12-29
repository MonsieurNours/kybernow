// La manette à l'écran (docs/link-ui.md, « Au toucher ») : une manette Xbox
// fixe par-dessus l'image, pour les deux pouces en paysage, en disposition
// Complète ou Simple. Bouton de la barre de session, retenu pour chaque
// ordinateur ; disposition, taille, opacité et retour haptique dans
// Commandes. L'ordinateur la voit comme une manette Xbox 360, à la première
// place de joueur libre (GamepadBridge) ; tant qu'elle est affichée, le reste
// de l'écran ne sert pas de souris (StreamView.touchAsMouse).
//
// UIKit plutôt que SwiftUI : chaque doigt est suivi (deux sticks et des
// boutons en même temps), un stick qui bouge à 120 Hz ne fait que déplacer un
// calque, et le premier appui part vers l'ordinateur sans attendre un rendu
// de SwiftUI. Pas de flou derrière les commandes : un verre sombre sans effet
// sur l'image en direct, lisible sur n'importe quelle image.
//
// Retour : chaque appui s'allume (signal Spectre) et s'enfonce légèrement ;
// le retour haptique suit PadTick (ScreenPadLogic.swift). Les vibrations du
// jeu font vibrer l'appareil par le pont des manettes.

import CoreHaptics
import KyberKit
import SwiftUI
import UIKit

// MARK: - Libellés

extension ScreenPadLayout {
    var label: String { self == .full ? String(localized: "Complète") : String(localized: "Simple") }
}

extension ScreenPadSize {
    var label: String {
        switch self {
        case .small: return String(localized: "Petite")
        case .medium: return String(localized: "Moyenne")
        case .large: return String(localized: "Grande")
        }
    }
}

extension ScreenPadHaptics {
    var label: String {
        switch self {
        case .off: return String(localized: "Désactivé")
        case .light: return String(localized: "Faible")
        case .medium: return String(localized: "Moyen")
        case .strong: return String(localized: "Fort")
        }
    }
}

enum ScreenPadText {
    static var name: String { String(localized: "Manette à l'écran") }
}

// MARK: - Retour haptique

/// Tics de la manette à l'écran : un moteur Core Haptics démarré à
/// l'affichage, et un lecteur préparé pour chaque tic, joué tout de suite ;
/// à défaut, `UIImpactFeedbackGenerator`. Des événements transitoires
/// seulement, jamais de vibration continue. Core Haptics passe par une file à
/// lui (ses appels sont synchrones vers le service haptique), jamais par le
/// fil principal où arrivent les touchers.
final class PadHaptics {
    /// L'iPad n'a pas de moteur haptique : seul le retour visuel reste.
    static let available: Bool = {
        #if DEBUG && targetEnvironment(simulator)
        // Démonstration : le simulateur n'en a pas, l'iPhone si.
        if UserDefaults.standard.bool(forKey: "demo") { return !DeviceDisplay.isPad }
        #endif
        return CHHapticEngine.capabilitiesForHardware().supportsHaptics
    }()

    private let queue = DispatchQueue(label: "fr.leslignesclaires.kybernow.pad-haptics", qos: .userInteractive)
    // Sur la file seulement.
    private var engine: CHHapticEngine?
    private var running = false
    private var players: [PadTick: CHHapticPatternPlayer] = [:]
    private var gain: Float = 0.72
    // Fil principal.
    private var level: ScreenPadHaptics = .medium
    private var useFallback = false
    private var generators: [UIImpactFeedbackGenerator.FeedbackStyle: UIImpactFeedbackGenerator] = [:]

    /// Intensité et netteté de chaque tic, au réglage Fort.
    private static func base(_ tick: PadTick) -> (intensity: Float, sharpness: Float) {
        switch tick {
        case .press: return (1, 0.7)
        case .triggerStart: return (0.45, 0.45)
        case .triggerEnd: return (1, 0.95)
        case .stickLeave: return (0.55, 0.6)
        case .stickSector: return (0.22, 0.35)
        case .stickEdge: return (0.75, 0.85)
        }
    }

    private static func gain(_ level: ScreenPadHaptics) -> Float {
        switch level {
        case .off: return 0
        case .light: return 0.45
        case .medium: return 0.72
        case .strong: return 1
        }
    }

    func setLevel(_ level: ScreenPadHaptics) {
        guard level != self.level else { return }
        self.level = level
        let gain = Self.gain(level)
        queue.async {
            self.gain = gain
            self.players = [:]
            if self.running { self.prepare() }
        }
    }

    /// Manette affichée : le moteur démarre, les tics sont prêts.
    func start() {
        guard Self.available, level != .off else { return }
        queue.async { self.startEngine() }
        prepareFallback()
    }

    /// Manette retirée : le moteur s'arrête.
    func stop() {
        queue.async {
            self.players = [:]
            if self.running { self.engine?.stop(completionHandler: nil) }
            self.running = false
        }
    }

    func play(_ tick: PadTick) {
        guard level != .off, Self.available else { return }
        if useFallback {
            let style = Self.style(tick)
            let g = generators[style] ?? UIImpactFeedbackGenerator(style: style)
            generators[style] = g
            g.impactOccurred(intensity: CGFloat(Self.base(tick).intensity * Self.gain(level)))
            g.prepare()
            return
        }
        queue.async {
            if !self.running { self.startEngine() }
            if self.players[tick] == nil { self.prepare() }
            try? self.players[tick]?.start(atTime: CHHapticTimeImmediate)
        }
    }

    private func startEngine() {
        do {
            let engine = try self.engine ?? CHHapticEngine()
            if self.engine == nil {
                engine.playsHapticsOnly = true
                engine.isAutoShutdownEnabled = false
                engine.stoppedHandler = { [weak self] _ in self?.queue.async { self?.running = false } }
                // Serveur haptique relancé : les lecteurs ne valent plus rien.
                engine.resetHandler = { [weak self] in
                    self?.queue.async {
                        guard let self else { return }
                        self.players = [:]
                        self.running = false
                        self.startEngine()
                    }
                }
                self.engine = engine
            }
            try engine.start()
            running = true
            prepare()
        } catch {
            KyberLog.app.error("manette à l'écran : retour haptique indisponible (\(error.localizedDescription, privacy: .public))")
            DispatchQueue.main.async { self.useFallback = true; self.prepareFallback() }
        }
    }

    private func prepare() {
        guard let engine else { return }
        for tick in [PadTick.press, .triggerStart, .triggerEnd, .stickLeave, .stickSector, .stickEdge] {
            let b = Self.base(tick)
            let event = CHHapticEvent(eventType: .hapticTransient, parameters: [
                CHHapticEventParameter(parameterID: .hapticIntensity, value: b.intensity * gain),
                CHHapticEventParameter(parameterID: .hapticSharpness, value: b.sharpness),
            ], relativeTime: 0)
            players[tick] = try? engine.makePlayer(with: CHHapticPattern(events: [event], parameters: []))
        }
    }

    private static func style(_ tick: PadTick) -> UIImpactFeedbackGenerator.FeedbackStyle {
        switch tick {
        case .press, .triggerEnd, .stickEdge: return .rigid
        case .triggerStart, .stickLeave: return .light
        case .stickSector: return .soft
        }
    }

    private func prepareFallback() {
        guard useFallback else { return }
        for style in [UIImpactFeedbackGenerator.FeedbackStyle.rigid, .light, .soft] {
            let g = generators[style] ?? UIImpactFeedbackGenerator(style: style)
            generators[style] = g
            g.prepare()
        }
    }
}

// MARK: - La vue

final class ScreenPadView: UIView {
    var layout: ScreenPadLayout = .full {
        didSet { if layout != oldValue { layoutChanged() } }
    }
    /// Taille choisie (Petite, Moyenne, Grande).
    var size: ScreenPadSize = .medium {
        didSet { if size != oldValue { setNeedsLayout() } }
    }
    /// Opacité du dessin au repos (0,2 à 1) ; un appui s'affiche toujours franc.
    var padOpacity: CGFloat = 0.6 {
        didSet { if padOpacity != oldValue { refreshAll() } }
    }
    var haptics: ScreenPadHaptics = .medium {
        didSet { feedback.setLevel(haptics) }
    }
    /// Le petit bouton de la manette : passer à l'autre disposition.
    var onToggleLayout: (() -> Void)?
    private let bridge = GamepadBridge.shared
    /// Les signes de la manette PlayStation (✕ ○ □ △, L1, R2…) au lieu de ceux de la Xbox.
    var playstation = false {
        didSet { if playstation != oldValue { rebuildLayers() } }
    }

    private let feedback = PadHaptics()
    private var geometry: PadGeometry?
    private var layers: [PadControl: ControlLayers] = [:]
    private var toggleElement: ToggleElement?

    /// Où mène le bouton de disposition.
    private var toggleWord: String { Ecran.session(layout == .full ? "onScreenPad.simple" : "onScreenPad.full") }

    private var visible: Set<PadControl> {
        layout == .simple ? Set(PadControl.allCases.filter(\.inSimple)) : Set(PadControl.allCases)
    }

    // État des doigts et des commandes (fil principal).
    private struct Track {
        let control: PadControl
        let began: TimeInterval
        /// A, B, X ou Y sous le pouce (il glisse de l'un à l'autre).
        var face: PadControl?
        var maxDeviation = 0.0
        /// L3 ou R3 tenu par ce doigt.
        var clicked = false
        var dpad: Set<PadDirection> = []
        var dpadSector: Int?
    }
    private var tracks: [ObjectIdentifier: (touch: UITouch, track: Track)] = [:]
    /// Appuis par touche : deux doigts sur le même bouton n'en font qu'un.
    private var held: [PadButton: Int] = [:]
    private var stickFeel: [PadControl: StickFeel] = [.leftStick: StickFeel(), .rightStick: StickFeel()]
    private var stickRaw: [PadControl: (x: Double, y: Double)] = [:]
    private var stickTouched: Set<PadControl> = []
    private var lastStickTap: [PadControl: TimeInterval] = [:]
    private var triggerFeel: [PadControl: TriggerFeel] = [.lt: TriggerFeel(), .rt: TriggerFeel()]
    private var triggerValue: [PadControl: Double] = [:]
    private var togglePressed = false

    override init(frame: CGRect) {
        super.init(frame: frame)
        isMultipleTouchEnabled = true
        backgroundColor = .clear
        NotificationCenter.default.addObserver(self, selector: #selector(appLeft), name: UIApplication.willResignActiveNotification, object: nil)
        #if DEBUG
        demoPressed = Set((UserDefaults.standard.string(forKey: "demoPadPress") ?? "").split(separator: ",").map(String.init))
        #endif
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    deinit { NotificationCenter.default.removeObserver(self) }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window != nil {
            feedback.start()
            setNeedsLayout()
        } else {
            releaseEverything()
            feedback.stop()
        }
    }

    override func safeAreaInsetsDidChange() {
        super.safeAreaInsetsDidChange()
        setNeedsLayout()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        let insets = window?.safeAreaInsets ?? safeAreaInsets
        let factor = PadGeometry.factor(size.rawValue) * (DeviceDisplay.isPad ? 1.1 : 1)
        let word = CTLineGetTypographicBounds(CTLineCreateWithAttributedString(NSAttributedString(string: toggleWord, attributes: [.font: KNStyle.custom(14, weight: 560).font()])), nil, nil, nil)
        let next = PadGeometry.make(size: bounds.size, insets: PadInsets(top: insets.top, left: insets.left, bottom: insets.bottom, right: insets.right),
                                    factor: factor, simple: layout == .simple, toggle: CGFloat(word).rounded(.up) + 26)
        guard next != geometry else { return }
        // La manette change de forme (rotation, taille) : rien ne reste tenu.
        releaseEverything()
        geometry = next
        rebuildLayers()
    }

    // MARK: Toucher

    override func point(inside point: CGPoint, with event: UIEvent?) -> Bool {
        geometry?.control(at: point, among: visible) != nil
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        guard let geometry else { return }
        let now = CACurrentMediaTime()
        for touch in touches {
            let p = touch.location(in: self)
            guard let control = geometry.control(at: p, among: visible) else { continue }
            var track = Track(control: control, began: now)
            switch control {
            case .leftStick, .rightStick:
                stickTouched.insert(control)
                if PadStickClick.isClick(now: now, lastTap: lastStickTap[control]) {
                    track.clicked = true
                    press(control == .leftStick ? .leftStick : .rightStick)
                    feedback.play(.press)
                }
                lastStickTap[control] = nil
                moveStick(control, to: p, track: &track)
            case .dpad:
                moveDpad(to: p, track: &track)
            case .lt, .rt:
                moveTrigger(control, to: p)
            case .a, .b, .x, .y:
                track.face = control
                press(Self.button(control)!)
                feedback.play(.press)
            case .toggle:
                togglePressed = true
                feedback.play(.press)
            default:
                if let b = Self.button(control) { press(b) }
                feedback.play(.press)
            }
            tracks[ObjectIdentifier(touch)] = (touch, track)
            refresh(control)
        }
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        guard let geometry else { return }
        for touch in touches {
            guard var entry = tracks[ObjectIdentifier(touch)] else { continue }
            let p = touch.location(in: self)
            switch entry.track.control {
            case .leftStick, .rightStick:
                moveStick(entry.track.control, to: p, track: &entry.track)
            case .dpad:
                moveDpad(to: p, track: &entry.track)
            case .lt, .rt:
                moveTrigger(entry.track.control, to: p)
            case .a, .b, .x, .y:
                let next = geometry.faceButton(at: p)
                if next != entry.track.face {
                    if let old = entry.track.face { release(Self.button(old)!); refresh(old) }
                    if let next {
                        press(Self.button(next)!)
                        feedback.play(.press)
                        refresh(next)
                    }
                    entry.track.face = next
                }
            default:
                break
            }
            tracks[ObjectIdentifier(touch)] = entry
        }
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        for touch in touches { end(touch, cancelled: false) }
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        for touch in touches { end(touch, cancelled: true) }
    }

    private func end(_ touch: UITouch, cancelled: Bool) {
        guard let entry = tracks.removeValue(forKey: ObjectIdentifier(touch)) else { return }
        let track = entry.track
        let control = track.control
        switch control {
        case .leftStick, .rightStick:
            if track.clicked { release(control == .leftStick ? .leftStick : .rightStick) }
            // Un toucher bref et immobile : le suivant, s'il vient vite, enfonce le stick.
            let duration = CACurrentMediaTime() - track.began
            lastStickTap[control] = !cancelled && !track.clicked && PadStickClick.isTap(duration: duration, maxDeviation: track.maxDeviation)
                ? CACurrentMediaTime() : nil
            if !tracks.values.contains(where: { $0.track.control == control }) { restStick(control) }
        case .dpad:
            for d in track.dpad { release(Self.button(d)) }
        case .lt, .rt:
            if !tracks.values.contains(where: { $0.track.control == control }) { setTrigger(control, 0) }
        case .a, .b, .x, .y:
            if let face = track.face { release(Self.button(face)!); refresh(face) }
        case .toggle:
            togglePressed = false
            if !cancelled, let item = geometry?.items[.toggle], item.hit.contains(touch.location(in: self)) {
                onToggleLayout?()
            }
        default:
            if let b = Self.button(control) { release(b) }
        }
        refresh(control)
    }

    // MARK: Commandes

    private func press(_ b: PadButton) {
        let n = held[b, default: 0]
        held[b] = n + 1
        if n == 0 { bridge.screenPadButton(b, pressed: true) }
    }

    private func release(_ b: PadButton) {
        let n = held[b, default: 0]
        guard n > 0 else { return }
        held[b] = n - 1
        if n == 1 {
            held[b] = nil
            bridge.screenPadButton(b, pressed: false)
        }
    }

    private func moveStick(_ control: PadControl, to p: CGPoint, track: inout Track) {
        guard let geometry, let item = geometry.items[control] else { return }
        let raw = PadStick.raw(offset: CGVector(dx: p.x - item.frame.midX, dy: p.y - item.frame.midY), travel: geometry.stickTravel)
        track.maxDeviation = max(track.maxDeviation, hypot(raw.x, raw.y))
        let v = PadStick.value(raw)
        bridge.screenPadStick(right: control == .rightStick, x: Float(v.x), y: Float(v.y))
        stickRaw[control] = raw
        for tick in stickFeel[control, default: StickFeel()].update(raw) { feedback.play(tick) }
        refresh(control)
    }

    private func restStick(_ control: PadControl) {
        bridge.screenPadStick(right: control == .rightStick, x: 0, y: 0)
        stickRaw[control] = nil
        stickFeel[control]?.reset()
        stickTouched.remove(control)
    }

    private func moveDpad(to p: CGPoint, track: inout Track) {
        guard let item = geometry?.items[.dpad] else { return }
        let (dirs, sector) = PadDpad.directions(offset: CGVector(dx: p.x - item.frame.midX, dy: p.y - item.frame.midY),
                                                half: item.frame.width / 2, previous: track.dpadSector)
        track.dpadSector = sector
        guard dirs != track.dpad else { return }
        for d in track.dpad.subtracting(dirs) { release(Self.button(d)) }
        let added = dirs.subtracting(track.dpad)
        for d in added { press(Self.button(d)) }
        if !added.isEmpty { feedback.play(.press) }
        track.dpad = dirs
        refresh(.dpad)
    }

    private func moveTrigger(_ control: PadControl, to p: CGPoint) {
        guard let item = geometry?.items[control] else { return }
        setTrigger(control, PadTrigger.value(along: Double((p.y - item.frame.minY) / max(item.frame.height, 1))))
    }

    private func setTrigger(_ control: PadControl, _ value: Double) {
        guard triggerValue[control, default: 0] != value else { return }
        triggerValue[control] = value
        bridge.screenPadTrigger(right: control == .rt, value: Float(value))
        for tick in triggerFeel[control, default: TriggerFeel()].update(value) { feedback.play(tick) }
        refresh(control)
    }

    /// Fin de l'affichage, arrière-plan, nouvelle forme : chaque doigt est
    /// lâché, chaque touche relâchée, sticks et gâchettes au repos.
    func releaseEverything() {
        for entry in Array(tracks.values) { end(entry.touch, cancelled: true) }
        tracks = [:]
        for (b, _) in held { bridge.screenPadButton(b, pressed: false) }
        held = [:]
        for stick in [PadControl.leftStick, .rightStick] where stickRaw[stick] != nil || stickTouched.contains(stick) { restStick(stick) }
        for trigger in [PadControl.lt, .rt] where triggerValue[trigger, default: 0] > 0 { setTrigger(trigger, 0) }
        lastStickTap = [:]
        togglePressed = false
        refreshAll()
    }

    @objc private func appLeft() { releaseEverything() }

    /// Disposition changée : les commandes qui disparaissent sont relâchées,
    /// les autres restent sous les doigts.
    private func layoutChanged() {
        let shown = visible
        for (key, entry) in tracks where !shown.contains(entry.track.control) {
            end(entry.touch, cancelled: true)
            tracks[key] = nil
        }
        // La rangée du bas a une autre largeur.
        setNeedsLayout()
        refreshAll()
    }

    private static func button(_ c: PadControl) -> PadButton? {
        switch c {
        case .a: return .a
        case .b: return .b
        case .x: return .x
        case .y: return .y
        case .lb: return .leftShoulder
        case .rb: return .rightShoulder
        case .view: return .back
        case .menu: return .start
        case .guide: return .guide
        default: return nil
        }
    }

    private static func button(_ d: PadDirection) -> PadButton {
        switch d {
        case .up: return .dpadUp
        case .down: return .dpadDown
        case .left: return .dpadLeft
        case .right: return .dpadRight
        }
    }

    // MARK: Dessin

    #if DEBUG
    /// `-demoPadPress a,lt,dpad,leftStick` (captures) : commandes montrées appuyées.
    private var demoPressed: Set<String> = []
    #endif

    private func isPressed(_ c: PadControl) -> Bool {
        #if DEBUG
        if demoPressed.contains(c.rawValue) { return true }
        #endif
        switch c {
        case .toggle: return togglePressed
        case .leftStick, .rightStick: return stickTouched.contains(c)
        case .lt, .rt: return triggerValue[c, default: 0] > 0
        case .dpad: return !dpadPressed.isEmpty
        default: return Self.button(c).map { held[$0, default: 0] > 0 } ?? false
        }
    }

    private var dpadPressed: Set<PadDirection> {
        #if DEBUG
        if demoPressed.contains("dpad") { return [.up] }
        #endif
        return Set(PadDirection.allCases.filter { held[Self.button($0), default: 0] > 0 })
    }

    private var scale: CGFloat { geometry?.scale ?? 1 }

    private func rebuildLayers() {
        layers.values.forEach { $0.root.removeFromSuperlayer() }
        layers = [:]
        guard let geometry else {
            accessibilityElements = nil
            return
        }
        for (control, item) in geometry.items {
            let l = ControlLayers(control: control, frame: item.frame, scale: geometry.scale, screenScale: window?.screen.scale ?? 3, playstation: playstation)
            layer.addSublayer(l.root)
            layers[control] = l
        }
        let element = ToggleElement(accessibilityContainer: self)
        element.accessibilityTraits = .button
        element.action = { [weak self] in self?.onToggleLayout?() }
        if let item = geometry.items[.toggle] { element.accessibilityFrameInContainerSpace = item.hit }
        toggleElement = element
        accessibilityElements = [element]
        refreshAll()
    }

    private func refreshAll() {
        for c in PadControl.allCases { refresh(c) }
        toggleElement?.accessibilityLabel = layout == .full ? String(localized: "Manette simple") : String(localized: "Manette complète")
    }

    private func refresh(_ c: PadControl) {
        guard let l = layers[c] else { return }
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        defer { CATransaction.commit() }
        guard visible.contains(c) else {
            l.root.isHidden = true
            return
        }
        l.root.isHidden = false
        let pressed = isPressed(c)
        // Un appui se voit toujours, même manette très transparente.
        // Le réglage d'office (60 %) donne le dessin des maquettes.
        l.root.opacity = Float(pressed ? 1 : min(1, padOpacity / 0.6))
        switch c {
        case .leftStick, .rightStick:
            var raw = stickRaw[c] ?? (0, 0)
            #if DEBUG
            if demoPressed.contains(c.rawValue), stickRaw[c] == nil { raw = (0.55, 0.45) }
            #endif
            let clicked = tracks.values.contains { $0.track.control == c && $0.track.clicked }
            l.setStick(touched: pressed, clicked: clicked, raw: raw, travel: geometry?.stickTravel ?? 40)
        case .lt, .rt:
            var value = triggerValue[c, default: 0]
            #if DEBUG
            if demoPressed.contains(c.rawValue), value == 0 { value = 0.7 }
            #endif
            l.setTrigger(value)
        case .dpad:
            l.setDpad(dpadPressed)
        case .toggle:
            l.setToggle(toggleWord, pressed: pressed)
        default:
            l.setPressed(pressed)
        }
    }
}

/// Le bouton de disposition pour VoiceOver.
private final class ToggleElement: UIAccessibilityElement {
    var action: (() -> Void)?
    override func accessibilityActivate() -> Bool {
        action?()
        return true
    }
}

// MARK: - Calques d'une commande

/// Le verre d'encre des sessions, et l'appui en plâtre (maquettes, session.css).
private enum PadInk {
    static func rgb(_ hex: UInt32, _ alpha: CGFloat = 1) -> CGColor {
        UIColor(red: CGFloat((hex >> 16) & 0xFF) / 255, green: CGFloat((hex >> 8) & 0xFF) / 255, blue: CGFloat(hex & 0xFF) / 255, alpha: alpha).cgColor
    }
    static let plate = rgb(0x090D12, 0.5)
    static let line = rgb(0xFFFFFF, 0.55)
    static let stick = rgb(0x090D12, 0.34)
    static let stickLine = rgb(0xFFFFFF, 0.45)
    static let knob = rgb(0xE3EDF0, 0.72)
    static let plaster = rgb(0xE3EDF0)
    static let ink = rgb(0x05070A)
    static let white = rgb(0xFFFFFF)
}

private final class ControlLayers {
    let control: PadControl
    let root = CALayer()
    private let plate = CAShapeLayer()
    private var label: CATextLayer?
    // Stick.
    private var knob: CAShapeLayer?
    // Gâchette : la course, en plâtre.
    private var gauge: CAShapeLayer?
    // Croix : quatre touches et leurs flèches.
    private var arms: [PadDirection: (key: CAShapeLayer, arrow: CATextLayer)] = [:]
    private let s: CGFloat
    private let screenScale: CGFloat

    init(control: PadControl, frame: CGRect, scale: CGFloat, screenScale: CGFloat, playstation: Bool = false) {
        self.control = control
        self.s = scale
        self.screenScale = screenScale
        root.frame = frame
        let bounds = CGRect(origin: .zero, size: frame.size), inner = bounds.insetBy(dx: 0.75, dy: 0.75), c = CGPoint(x: bounds.midX, y: bounds.midY)
        plate.frame = bounds
        plate.lineWidth = 1.5
        root.addSublayer(plate)
        switch control {
        case .leftStick, .rightStick:
            plate.path = UIBezierPath(ovalIn: inner).cgPath
            let k = CAShapeLayer(), side = bounds.width - 54 * scale
            k.bounds = CGRect(x: 0, y: 0, width: side, height: side)
            k.path = UIBezierPath(ovalIn: k.bounds).cgPath
            k.fillColor = PadInk.knob
            k.position = c
            root.addSublayer(k)
            knob = k
        case .dpad:
            plate.isHidden = true
            let side = 44 * scale, at = 41 * scale, far = bounds.width - side
            let places: [(PadDirection, CGFloat, CGFloat, String)] = [(.up, at, 0, "↑"), (.left, 0, at, "←"), (.right, far, at, "→"), (.down, at, far, "↓")]
            for (d, x, y, arrow) in places {
                let key = CAShapeLayer()
                key.frame = CGRect(x: x, y: y, width: side, height: side)
                key.path = UIBezierPath(roundedRect: key.bounds.insetBy(dx: 0.75, dy: 0.75), cornerRadius: 7.25 * scale).cgPath
                key.lineWidth = 1.5
                root.addSublayer(key)
                arms[d] = (key, text(arrow, size: 16, at: CGPoint(x: side / 2, y: side / 2), in: key))
            }
        case .lt, .rt, .lb, .rb:
            let path = UIBezierPath(roundedRect: inner, cornerRadius: 8.25 * scale).cgPath
            plate.path = path
            if control == .lt || control == .rt {
                let g = CAShapeLayer(), mask = CAShapeLayer()
                g.frame = bounds
                g.fillColor = PadInk.plaster
                mask.frame = bounds
                mask.path = path
                g.mask = mask
                root.addSublayer(g)
                gauge = g
            }
            let names: [PadControl: (String, String)] = [.lt: ("LT", "L2"), .rt: ("RT", "R2"), .lb: ("LB", "L1"), .rb: ("RB", "R1")]
            label = text(names[control].map { playstation ? $0.1 : $0.0 } ?? "", size: 16, at: c, in: root)
        case .a, .b, .x, .y:
            plate.path = UIBezierPath(ovalIn: inner).cgPath
            // PlayStation : Croix en bas (A), Rond à droite (B), Carré à gauche (X), Triangle en haut (Y).
            let ps: [PadControl: String] = [.a: "✕", .b: "○", .x: "□", .y: "△"]
            label = text(playstation ? ps[control] ?? "" : control.rawValue.uppercased(), size: 16, at: c, in: root)
        case .view, .guide, .menu:
            plate.path = UIBezierPath(ovalIn: inner).cgPath
            label = text(control == .view ? "⧉" : control == .guide ? "◉" : "☰", size: 16, at: c, in: root)
        case .toggle:
            plate.path = UIBezierPath(roundedRect: inner, cornerRadius: 7.25 * scale).cgPath
            label = text("", size: 14, weight: 560, at: c, in: root)
        }
        rest()
    }

    /// Un signe, lisible sur une image claire : une ombre serrée.
    private func text(_ string: String, size: CGFloat, weight: CGFloat = 640, at center: CGPoint, in parent: CALayer) -> CATextLayer {
        let font = KNStyle.custom(size * s, weight: weight).font(), t = CATextLayer()
        t.string = string
        t.font = font
        t.fontSize = CTFontGetSize(font)
        t.alignmentMode = .center
        t.foregroundColor = PadInk.white
        t.contentsScale = screenScale
        t.shadowColor = UIColor.black.cgColor
        t.shadowOpacity = 1
        t.shadowRadius = 1.5
        t.shadowOffset = .zero
        let h = (CTFontGetAscent(font) + CTFontGetDescent(font)).rounded(.up)
        t.frame = CGRect(x: center.x - 60 * s, y: center.y - h / 2, width: 120 * s, height: h)
        parent.addSublayer(t)
        return t
    }

    // MARK: États

    private func paint(_ plate: CAShapeLayer, _ label: CATextLayer?, pressed: Bool) {
        plate.fillColor = pressed ? PadInk.plaster : PadInk.plate
        plate.strokeColor = pressed ? PadInk.plaster : PadInk.line
        label?.foregroundColor = pressed ? PadInk.ink : PadInk.white
        label?.shadowOpacity = pressed ? 0 : 1
    }

    private func rest() {
        if knob != nil { plate.fillColor = PadInk.stick; plate.strokeColor = PadInk.stickLine } else { paint(plate, label, pressed: false) }
        for a in arms.values { paint(a.key, a.arrow, pressed: false) }
    }

    /// Le bouton s'enfonce légèrement.
    func setPressed(_ pressed: Bool) {
        paint(plate, label, pressed: pressed)
        root.setAffineTransform(pressed ? CGAffineTransform(scaleX: 0.93, y: 0.93) : .identity)
    }

    func setStick(touched: Bool, clicked: Bool, raw: (x: Double, y: Double), travel: CGFloat) {
        plate.strokeColor = clicked ? PadInk.plaster : PadInk.stickLine
        plate.lineWidth = clicked ? 3 : 1.5
        root.setAffineTransform(clicked ? CGAffineTransform(scaleX: 0.95, y: 0.95) : .identity)
        guard let knob else { return }
        knob.fillColor = touched ? PadInk.plaster : PadInk.knob
        let b = root.bounds
        knob.position = CGPoint(x: b.midX + CGFloat(raw.x) * travel, y: b.midY - CGFloat(raw.y) * travel)
    }

    func setTrigger(_ value: Double) {
        root.setAffineTransform(value > 0 ? CGAffineTransform(scaleX: 0.96, y: 0.96) : .identity)
        // La jauge descend avec la course ; le nom change d'encre à mi-chemin.
        let b = root.bounds
        gauge?.path = UIBezierPath(rect: CGRect(x: 0, y: 0, width: b.width, height: b.height * CGFloat(value))).cgPath
        label?.foregroundColor = value > 0.45 ? PadInk.ink : PadInk.white
        label?.shadowOpacity = value > 0.45 ? 0 : 1
    }

    func setDpad(_ pressed: Set<PadDirection>) {
        for (d, a) in arms { paint(a.key, a.arrow, pressed: pressed.contains(d)) }
    }

    /// Le mot dit où mène le bouton.
    func setToggle(_ word: String, pressed: Bool) {
        if label?.string as? String != word { label?.string = word }
        setPressed(pressed)
    }
}

/// La manette par-dessus l'image de la session.
struct ScreenPadOverlay: UIViewRepresentable {
    let layout: ScreenPadLayout
    let size: ScreenPadSize
    let opacity: Double
    let haptics: ScreenPadHaptics
    /// Partie sur une console : les signes PlayStation (les appuis vont à la
    /// console par le mode console de GamepadBridge).
    var playstation = false
    let toggle: () -> Void

    func makeUIView(context: Context) -> ScreenPadView {
        let view = ScreenPadView(frame: .zero)
        update(view)
        return view
    }

    func updateUIView(_ view: ScreenPadView, context: Context) { update(view) }

    private func update(_ view: ScreenPadView) {
        view.onToggleLayout = toggle
        view.playstation = playstation
        view.haptics = haptics
        view.size = size
        view.padOpacity = CGFloat(opacity)
        view.layout = layout
    }

    static func dismantleUIView(_ view: ScreenPadView, coordinator: ()) {
        view.releaseEverything()
    }
}

