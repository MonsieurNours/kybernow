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
