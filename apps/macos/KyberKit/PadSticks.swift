// Un stick qui bouge tout seul (docs/manettes.md) : la zone de chaque manette
// et la page qui la mesure, tenues par le cœur (apps/apple/src/sticks.rs).
// Mac, iPhone, iPad et Apple TV. La correction de ce qui part à l'ordinateur
// et à la console est déjà faite par le cœur.

import Foundation
@_implementationOnly import CKyberNow

public enum PadSticks {
    public enum Side: Int, Sendable, CaseIterable {
        case left = 1, right = 2
        var isRight: Bool { self == .right }
    }

    /// Position des deux sticks telle que la manette la donne, de −1 à 1, vers
    /// le haut positif (comme GameController).
    public struct Raw: Equatable, Sendable {
        public var left: CGPoint
        public var right: CGPoint
        public init(left: CGPoint, right: CGPoint) {
            self.left = left
            self.right = right
        }
    }

    public enum Measure: Equatable, Sendable {
        /// De 0 à 1 ; `held` : on tenait le stick, la mesure a recommencé.
        case going(done: Double, held: Bool)
        /// La zone est posée (à 0 : rien à corriger).
        case done
        /// Trop décalé pour être corrigé.
        case worn
    }

    /// Ce que montre une image de la page.
    public struct Shown: Equatable, Sendable {
        /// Le stick qui bouge tout seul, à proposer.
        public var drifts: Side?
        public var measure: Measure?
        /// Son cercle vient de grandir, sous les yeux de qui le règle.
        public var grew: Side?
        /// Zones en pour cent.
        public var left = 0
        public var right = 0
        public init() {}

        public func zone(_ side: Side) -> Int { side == .left ? left : right }
    }

    private static let key = "padSticks"

    /// Gardé sur l'appareil seulement ; lu avant la première manette.
    public static func install() { _ = installed }

    private static let installed: Void = {
        kn_sticks_load(UserDefaults.standard.string(forKey: key) ?? "")
    }()

    private static func keep() {
        guard let json = Core.take(kn_sticks_json()) else { return }
        UserDefaults.standard.set(json, forKey: key)
    }

    // MARK: Les zones

    static func plug(_ pad: UInt32, vendor: UInt16?, product: UInt16?, name: String) {
        install()
        kn_sticks_plug(pad, vendor.map(Int32.init) ?? -1, product.map(Int32.init) ?? -1, name)
    }

    static func unplug(_ pad: UInt32) { kn_sticks_unplug(pad) }

    #if DEBUG
    /// Démonstration : une manette qui n'existe pas, sans réglage gardé.
    public static func demo(_ pad: UInt32, name: String) {
        plug(pad, vendor: nil, product: nil, name: "démonstration " + name)
        for s in Side.allCases { set(pad, s, 0) }
    }
    #endif

    public static func zone(_ pad: UInt32, _ side: Side) -> Int { Int(kn_sticks_zone(pad, side.isRight)) }

    /// La barre, ou 0 pour « Remettre comme avant » : vaut tout de suite.
    public static func set(_ pad: UInt32, _ side: Side, _ percent: Int) {
        kn_sticks_set(pad, side.isRight, UInt8(clamping: percent))
        keep()
    }

    /// Le réglage vaut pour cette manette seule ; faux : pour tout son modèle
    /// (toujours sur iPhone, iPad et Apple TV), et la page le dit.
    public static func isOnePad(_ pad: UInt32) -> Bool { kn_sticks_one_pad(pad) }

    /// Un stick corrigé, pour ce que l'app calcule elle-même (souris à la
    /// manette, cadran). Jamais pour ce qui part à l'ordinateur.
    public static func corrected(_ pad: UInt32, _ side: Side, _ at: CGPoint) -> CGPoint {
        var x = axis(at.x), y = axis(-at.y)
        kn_sticks_correct(pad, side.isRight, &x, &y)
        return CGPoint(x: CGFloat(x) / 32767, y: -CGFloat(y) / 32767)
    }

    private static func axis(_ v: CGFloat) -> Int16 { Int16(clamping: Int((max(-1, min(1, v)) * 32767).rounded())) }

    // MARK: La page

    public static func openPage(_ pad: UInt32) { kn_stick_page_open(pad) }
    public static func closePage() { kn_stick_page_close() }
    /// « Corriger ce stick », « Refaire la mesure ».
    public static func measure(_ side: Side) { kn_stick_page_measure(side.isRight) }
    public static func cancel() { kn_stick_page_cancel() }
    /// Le stick que l'on règle ; nil : la liste.
    public static func adjust(_ side: Side?) { kn_stick_page_adjust(UInt32(side?.rawValue ?? 0)) }

    /// À chaque image, même quand rien ne bouge ; jamais avant que la manette
    /// ait donné sa position. Garde de lui-même une zone qui vient de changer.
    public static func tick(_ raw: Raw) -> Shown {
        let n = kn_stick_page_tick(axis(raw.left.x), axis(-raw.left.y), axis(raw.right.x), axis(-raw.right.y))
        if n & 0x80 != 0 { keep() }
        return Shown(packed: n)
    }
}

extension PadSticks.Shown {
    /// L'ordre des bits est celui de `kn_stick_page_tick`.
    init(packed n: UInt32) {
        self.init()
        drifts = PadSticks.Side(rawValue: Int(n & 0x3))
        grew = PadSticks.Side(rawValue: Int(n >> 5 & 0x3))
        switch n >> 2 & 0x3 {
        case 1: measure = .going(done: Double(n >> 8 & 0xFF) / 200, held: n & 0x10 != 0)
        case 2: measure = .done
        case 3: measure = .worn
        default: measure = nil
        }
        left = Int(n >> 16 & 0xFF)
        right = Int(n >> 24 & 0xFF)
    }
}

#if os(macOS)
/// Les manettes que lit le cœur, pour la page « Manettes » hors session
/// (ailleurs, c'est `GamepadBridge`).
public enum PadReader {
    public struct Pad: Equatable, Sendable, Decodable {
        public let id: UInt32
        public let name: String
        public let vendor: UInt16?
        public let battery: Int?
        public var isSony: Bool { vendor == 0x054C }
    }

    public struct State: Equatable, Sendable {
        /// Aux noms des actions (« cross », « dpad_up »…).
        public var held: Set<String>
        public var raw: PadSticks.Raw
        public var leftTrigger: Double
        public var rightTrigger: Double
        /// Inclinaison en degrés : sur le côté, vers soi.
        public var lean: CGSize?
        public var heard: Bool
    }

    /// Dans l'ordre de `PadButton::ALL`, puis le clic du pavé.
    private static let names = ["cross", "circle", "square", "triangle", "create", "ps", "options", "l3", "r3", "l1", "r1", "dpad_up", "dpad_down", "dpad_left", "dpad_right", "touchpad"]
    private static let queue = DispatchQueue(label: "fr.leslignesclaires.kybernow.manettes", qos: .userInitiated)

    /// À rappeler chaque seconde tant que la page est là. SDL peut avoir à
    /// s'ouvrir : pas sur le fil principal.
    public static func keepReading() async {
        await withCheckedContinuation { c in queue.async { _ = kn_gamepads_keep_reading(); c.resume() } }
    }

    public static func pads() -> [Pad] {
        Core.take(kn_gamepads_json()).flatMap { try? JSONDecoder().decode([Pad].self, from: Data($0.utf8)) } ?? []
    }

    public static func state(_ pad: UInt32) -> State? {
        var s = KnPadState()
        guard kn_gamepad_state(pad, &s) else { return nil }
        func part(_ v: Int16) -> CGFloat { max(-1, CGFloat(v) / 32767) }
        let held = Set(names.enumerated().filter { s.buttons & 1 << UInt32($0.offset) != 0 }.map(\.element)), a = s.axes
        // La page ne penche le dessin que d'un peu : il reste lisible.
        func most(_ v: Float) -> CGFloat { CGFloat(max(-25, min(25, v))) }
        return State(held: held, raw: .init(left: CGPoint(x: part(a.0), y: -part(a.1)), right: CGPoint(x: part(a.2), y: -part(a.3))),
                     leftTrigger: max(0, part(a.4)), rightTrigger: max(0, part(a.5)), lean: s.leans ? CGSize(width: most(s.lean.0), height: most(s.lean.1)) : nil, heard: s.heard)
    }

    /// « Faire vibrer ».
    public static func rumble(_ pad: UInt32) { kn_gamepad_rumble(pad, 0xC000, 0x9000, 400) }
}
#endif
