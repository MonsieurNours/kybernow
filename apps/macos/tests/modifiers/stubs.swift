// Le reste de KyberKit vu de StreamView.swift, réduit à ce que l'essai
// regarde : ce qui part à l'ordinateur, dans l'ordre.

import AppKit
import os

enum KyberLog { static let app = Logger(subsystem: "essai", category: "essai") }
public enum MouseMode: Sendable { case auto, desktop, game }
/// Le pointeur tracé dans l'image : rien à dessiner ici.
/// Le côté de l'écran en plus (NearCore.swift).
public enum NearPlace { case left, right }
public struct OverlayPiece {}
final class OverlayPointer { func piece(_ shape: CGImage, _ frame: CGRect, scale: CGFloat) -> OverlayPiece? { nil } }
final class MetalSurface: NSView { var pointer: OverlayPiece?; var pixelsPerPoint: CGFloat = 1; var overlays: [OverlayPiece] = []; var carries: Bool { false } }

struct MouseModeRules {
    let needsHiddenPointer: Bool
    static let recheckDelay = 0.5
    func wantsRelative(mode: MouseMode, gameFullscreen: Bool, remoteHidden: Bool, visibleFor: TimeInterval, relativeActive: Bool) -> Bool { false }
}

final class RelativeMouse {
    /// La dernière faite : l'essai y joue la souris, sur son propre fil.
    nonisolated(unsafe) static weak var last: RelativeMouse?
    init() { Self.last = self }
    var onMove: ((Int16, Int16) -> Void)?
    var active = false
    func start() {}
    func stop() {}
    func appKitMoved(dx: CGFloat, dy: CGFloat) {}
}

public enum Keymap {
    static func isLock(_ usage: UInt16) -> Bool { usage == 0x39 || usage == 0x53 }
    static func scancode(usage: UInt16) -> UInt16? { usage }
    /// Le code envoyé est l'usage HID, ⌘ en Ctrl comme dans le cœur.
    static func scancode(hid: UInt16, commandAsControl: Bool, iso: @autoclosure () -> Bool) -> UInt16? {
        switch hid {
        case 0xE3 where commandAsControl: return 0xE0
        case 0xE7 where commandAsControl: return 0xE4
        default: return hid
        }
    }
}

final class PointerLayer {
    struct Shape { let image: CGImage; let hotSpot: CGPoint; var pixels: CGSize { .zero } }
    struct State { var remotePosition: CGPoint?; var remoteHidden = false; var visibleFor: TimeInterval = 0; var shape: Shape? }
    struct Change { var visibility = false; var shape = false }
    var onChanged: ((State, Change) -> Void)?
    var state = State()
    init(queue: DispatchQueue, holdsPosition: Bool) {}
    func setHostSize(_ size: CGSize) {}
    func reset() {}
    static func summary(_ layers: [PointerLayer]) -> (hidden: Bool, visibleFor: TimeInterval) { (false, 0) }
    static func scale(pixels: CGSize, box: CGFloat, maxFactor: CGFloat) -> CGFloat { 1 }
    static func frame(shape: Shape, local: CGPoint, factor: CGFloat, flippedHeight: CGFloat? = nil) -> CGRect { .zero }
}

/// La chaîne d'entrées : note ce qui part. Les modificateurs tenus suivent
/// `release_all.rs` (les règles du cœur y sont essayées).
final class InputPipeline {
    enum MouseButton { case left, right, middle, side, extra }
    struct Pen {
        var inRange = true, contact = false, pressure: Float = 0
        var tilt: (x: Float, y: Float)?
        var rotation: Float?
        var eraser = false, barrel = false
    }
    var sent: [String] = []
    private var modifiers: Set<UInt16> = []
    private var keys: Set<UInt16> = []
    private var buttons: Set<MouseButton> = []

    func setRelative(_ on: Bool) {}
    func mouse(x: Int16, y: Int16) { moves += 1 }
    var moves = 0
    func mouse(on index: Int, x: Int16, y: Int16) {}
    func mouseMove(dx: Int16, dy: Int16) {}
    /// L'ordinateur reçoit le stylet.
    var takesPen = false
    func pen(on index: Int?, x: Int16, y: Int16, _ pen: Pen) -> Bool {
        if takesPen { sent.append(pen.contact ? "stylet+" : pen.inRange ? "stylet" : "stylet-") }
        return takesPen
    }
    func mouseButton(_ b: MouseButton, pressed: Bool) {
        if pressed { buttons.insert(b) } else { buttons.remove(b) }
        sent.append("\(b)\(pressed ? "+" : "-")")
    }
    func wheel(dx: Float, dy: Float) { sent.append("molette") }
    func key(scancode: UInt16, pressed: Bool) {
        if pressed { keys.insert(scancode) } else { keys.remove(scancode) }
        sent.append("\(Self.name(scancode))\(pressed ? "+" : "-")")
    }
    func flushKeys() {}
    func releaseAll() {
        for b in buttons { sent.append("\(b)-") }
        for k in keys.sorted() { sent.append("\(Self.name(k))-") }
        buttons = []; keys = []; modifiers = []
    }
    @discardableResult
    func modifier(_ code: UInt16, pressed: Bool) -> Bool {
        pressed ? modifiers.insert(code).inserted : modifiers.remove(code) != nil
    }
    func modifierHeld(_ code: UInt16) -> Bool { modifiers.contains(code) }
    func heldModifiers() -> [UInt16] { Array(modifiers) }
    func forgetModifiers() { modifiers = [] }
    func resyncModifiers(held: [UInt16]) -> [UInt16] { held.filter { modifiers.insert($0).inserted } }

    private static func name(_ code: UInt16) -> String {
        switch code {
        case 0xE0: return "Ctrl"
        case 0xE1: return "Maj"
        case 0xE2: return "Alt"
        case 0xE3: return "Win"
        case 0xE4: return "CtrlD"
        default: return String(code, radix: 16)
        }
    }
}
