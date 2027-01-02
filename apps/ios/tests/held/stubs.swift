// Le reste de KyberKit vu de StreamView.swift (iPhone, iPad), réduit à ce que
// l'essai regarde : ce qui part à l'ordinateur, dans l'ordre.

import UIKit

public enum MouseMode: Sendable { case auto, desktop, game }
public enum KeyboardKeys { case text, search, password, number, pin }
final class MetalSurface: UIView {}
enum InputQueue { static let device = DispatchQueue(label: "essai") }
enum Keymap { static func scancode(usage: UInt16) -> UInt16? { usage } }
struct MouseModeRules {
    let needsHiddenPointer: Bool
    func wantsRelative(mode: MouseMode, gameFullscreen: Bool, remoteHidden: Bool, visibleFor: TimeInterval, relativeActive: Bool) -> Bool { false }
}

final class PointerLayer {
    struct Shape { let image: CGImage; let hotSpot: CGPoint; var pixels: CGSize { .zero } }
    struct State { var remotePosition: CGPoint?; var shape: Shape? }
    struct Change {}
    var onChanged: ((State, Change) -> Void)?
    init(queue: DispatchQueue, holdsPosition: Bool) {}
    func setHostSize(_ size: CGSize) {}
    func reset() {}
    func resendHeld() {}
    func move(dx: Double, dy: Double) {}
    static func scale(pixels: CGSize, box: CGFloat, maxFactor: CGFloat) -> CGFloat { 1 }
    static func frame(shape: Shape, local: CGPoint, factor: CGFloat) -> CGRect { .zero }
}

/// Clavier et souris de l'iPad : leur retenue est celle de KeyboardMouse.swift.
final class KeyboardMouse {
    var onMouseActivity: (() -> Void)?
    var appleISO = false, commandAsControl = false, keepsMouse = false, keepsKeyboard = false, held = false
    var shortcutLetters: Set<String> = []
    var onShortcut: ((String) -> Void)?
    var onKept: (() -> Void)?
    func attach(_ input: InputPipeline, pointer: PointerLayer) {}
    func detach(keeping session: InputPipeline? = nil) {}
    func inputConnected() {}
}

final class GamepadBridge {
    static let shared = GamepadBridge()
    var captured = false
    func setCaptured(_ on: Bool) { captured = on }
    func setPointer(_ p: PointerLayer?) {}
    func setHostSize(_ s: CGSize) {}
    func attach(_ input: InputPipeline) {}
    func detach(keeping: InputPipeline?) {}
}

final class InputPipeline {
    enum MouseButton { case left, right }
    struct Pen {
        var inRange = true, contact = false, pressure: Float = 0
        var tilt: (x: Float, y: Float)?
        var rotation: Float?
        static func tilt(altitude: CGFloat, azimuth: CGFloat) -> (x: Float, y: Float) { (0, 0) }
    }
    var sent: [String] = []
    private var down: [String] = []
    private func put(_ what: String, _ pressed: Bool) {
        if pressed { down.append(what) } else { down.removeAll { $0 == what } }
        sent.append(what + (pressed ? "+" : "-"))
    }
    func setRelative(_ on: Bool) {}
    func mouse(x: Int16, y: Int16) { sent.append("position") }
    func mouseMove(dx: Int16, dy: Int16) { sent.append("déplacement") }
    func pen(on index: Int?, x: Int16, y: Int16, _ pen: Pen) -> Bool { false }
    func mouseButton(_ b: MouseButton, pressed: Bool) { put("\(b)", pressed) }
    func wheel(dx: Float, dy: Float) { sent.append("molette") }
    func key(scancode: UInt16, pressed: Bool) { put(String(scancode, radix: 16), pressed) }
    func type(_ text: String) { sent.append("« \(text) »") }
    func flushKeys() {}
    func releaseAll() { down.forEach { sent.append($0 + "-") }; down = [] }
}
