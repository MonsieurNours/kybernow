// Ce qu'une manette a au-delà de ses touches (docs/dualsense.md) : la part
// sans session ni pont, essayée sur un Mac sans manette
// (apps/ios/tests/pad-extras).

import GameController

/// Une manette dont l'app lit le pavé tactile : la DualSense et la
/// DualShock 4. Annoncer le pavé et le brancher passent par ce même type : une
/// manette ne peut pas promettre un pavé que rien ne lit.
protocol TouchpadGamepad: AnyObject {
    /// Le clic du pavé.
    var padClick: GCControllerButtonInput? { get }
    /// Les deux doigts.
    var padFingers: [GCControllerDirectionPad] { get }
}

extension GCDualSenseGamepad: TouchpadGamepad {
    var padClick: GCControllerButtonInput? { touchpadButton }
    var padFingers: [GCControllerDirectionPad] { [touchpadPrimary, touchpadSecondary] }
}

extension GCDualShockGamepad: TouchpadGamepad {
    var padClick: GCControllerButtonInput? { touchpadButton }
    var padFingers: [GCControllerDirectionPad] { [touchpadPrimary, touchpadSecondary] }
}

/// Gâchettes et lumière qu'un jeu de l'ordinateur demande à une manette.
/// L'ordinateur ne redit pas ce qui n'a pas changé : le dernier rapport est
/// gardé, et rejoué quand l'app revient au premier plan.
struct GameEffect {
    private var last: [UInt8]?
    private var onPad = false

    /// Un nouveau rapport ; rend ce qu'il faut jouer (rien en arrière-plan).
    mutating func asked(_ report: [UInt8], away: Bool) -> [UInt8]? {
        last = report
        guard !away else { return nil }
        onPad = true
        return report
    }

    /// L'app s'en va ; vrai : la manette est à rendre à elle-même.
    mutating func leave() -> Bool {
        defer { onPad = false }
        return onPad
    }

    /// L'app revient : ce que le jeu demande toujours.
    mutating func back() -> [UInt8]? {
        onPad = last != nil
        return last
    }

    /// Fin de session : oublié ; vrai : la manette est à rendre à elle-même.
    mutating func end() -> Bool {
        last = nil
        return leave()
    }
}
