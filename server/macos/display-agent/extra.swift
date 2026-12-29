// L'écran en plus (docs/ecran-en-plus.md) : un appareil devient un écran du
// Mac, posé à gauche ou à droite des siens, qui restent comme ils sont.
//
// Ici, sa place et celle des fenêtres. L'écran lui-même est un `CGVirtualDisplay`
// comme les autres (main.swift, rang `extraSlot`).
//
// Les fenêtres : tant que l'écran est là, on note chaque seconde où se trouvent
// celles des autres écrans. Quand il s'en va, celles qui y sont reviennent
// d'abord à leur dernière place ; une fenêtre ouverte sur lui arrive au même
// endroit, en proportion, sur l'écran voisin. macOS n'a ainsi rien à déplacer
// lui-même. Déplacer une fenêtre demande l'autorisation Accessibilité, que la
// Station a déjà pour le clavier et la souris ; sans elle, macOS les range.

import ApplicationServices
import CoreGraphics
import Foundation

/// Le rang de l'écran en plus, hors de ceux d'une session (0 à 3).
let extraSlot = 8

/// L'origine d'un écran de taille `size` collé à gauche ou à droite des
/// `others` : contre le plus à gauche (ou à droite), centré sur lui en
/// hauteur, pour que le pointeur passe au milieu de l'un comme de l'autre.
func beside(_ others: [CGRect], main: CGRect, size: CGSize, left: Bool) -> CGPoint {
    let edge = left ? others.map(\.minX).min() : others.map(\.maxX).max()
    guard let edge else { return .zero }
    let touching = others.filter { left ? $0.minX == edge : $0.maxX == edge }
    let next = touching.contains(main) ? main : touching[0]
    return CGPoint(x: left ? edge - size.width : edge, y: (next.midY - size.height / 2).rounded())
}

/// L'écran contre lequel `extra` est posé.
func neighbour(of extra: CGRect, among others: [CGRect]) -> CGRect? {
    others.max { a, b in
        func shared(_ r: CGRect) -> CGFloat {
            guard abs(r.minX - extra.maxX) < 1 || abs(r.maxX - extra.minX) < 1 else { return -1 }
            return min(r.maxY, extra.maxY) - max(r.minY, extra.minY)
        }
        return shared(a) < shared(b)
    }
}

/// Où va une fenêtre de l'écran `extra` quand il s'en va : à sa dernière place
/// (`home`) si un écran la montre encore, sinon au même endroit en proportion
/// sur `next`, réduite s'il le faut.
func destination(of window: CGRect, home: CGRect?, extra: CGRect, others: [CGRect], next: CGRect) -> CGRect {
    if let home, others.contains(where: { $0.contains(CGPoint(x: home.midX, y: home.midY)) }) { return home }
    let size = CGSize(width: min(window.width, next.width), height: min(window.height, next.height))
    func along(_ at: CGFloat, _ length: CGFloat, _ from: CGFloat, _ room: CGFloat, _ to: CGFloat, _ space: CGFloat, _ fit: CGFloat) -> CGFloat {
        let free = room - length
        let share = free > 1 ? min(max((at - from) / free, 0), 1) : 0
        return (to + share * (space - fit)).rounded()
    }
    return CGRect(origin: CGPoint(x: along(window.minX, window.width, extra.minX, extra.width, next.minX, next.width, size.width),
                                  y: along(window.minY, window.height, extra.minY, extra.height, next.minY, next.height, size.height)),
                  size: size)
}

/// Les places des fenêtres pendant que l'écran en plus est là.
final class WindowKeeper: @unchecked Sendable {
    private struct Window {
        let number: CGWindowID
        let pid: pid_t
        let frame: CGRect
    }

    private let lock = NSLock()
    private var homes: [CGWindowID: CGRect] = [:]
    private var extra: CGDirectDisplayID?

    /// L'écran `id` est là : ses fenêtres ne comptent pas, les autres si.
    func start(_ id: CGDirectDisplayID) {
        lock.withLock { extra = id; homes = [:] }
        note(id)
        Thread.detachNewThread { [weak self] in
            while let self, self.lock.withLock({ self.extra }) == id {
                self.note(id)
                sleep(1)
            }
        }
    }

    private func note(_ id: CGDirectDisplayID) {
        let bounds = CGDisplayBounds(id)
        let seen = Self.windows()
        lock.withLock {
            guard extra == id else { return }
            // Une fenêtre fermée s'oublie.
            let open = Set(seen.map(\.number))
            homes = homes.filter { open.contains($0.key) }
            for w in seen where !bounds.contains(CGPoint(x: w.frame.midX, y: w.frame.midY)) { homes[w.number] = w.frame }
        }
    }

    /// Avant que l'écran s'en aille : ses fenêtres reviennent. Rend combien.
    func bringBack(others: [CGRect]) -> Int {
        let (id, known) = lock.withLock { defer { extra = nil; homes = [:] }; return (extra, homes) }
        guard let id, AXIsProcessTrusted() else { return 0 }
        let bounds = CGDisplayBounds(id)
        guard bounds.width > 0, let next = neighbour(of: bounds, among: others) else { return 0 }
        var moved = 0
        for w in Self.windows() where bounds.contains(CGPoint(x: w.frame.midX, y: w.frame.midY)) {
            let to = destination(of: w.frame, home: known[w.number], extra: bounds, others: others, next: next)
            if Self.move(w, to: to) { moved += 1 }
        }
        return moved
    }

    /// Les fenêtres ordinaires à l'écran (ni menus, ni barre, ni Dock).
    private static func windows() -> [Window] {
        let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
        return list.compactMap { w in
            guard w[kCGWindowLayer as String] as? Int == 0, let number = w[kCGWindowNumber as String] as? CGWindowID,
                  let pid = w[kCGWindowOwnerPID as String] as? pid_t, let box = w[kCGWindowBounds as String] as? NSDictionary,
                  let frame = CGRect(dictionaryRepresentation: box), frame.width >= 40, frame.height >= 40 else { return nil }
            return Window(number: number, pid: pid, frame: frame)
        }
    }

    private static func move(_ w: Window, to: CGRect) -> Bool {
        let app = AXUIElementCreateApplication(w.pid)
        // Une app qui ne répond pas ne retient pas les autres.
        AXUIElementSetMessagingTimeout(app, 0.4)
        var value: CFTypeRef?
        guard AXUIElementCopyAttributeValue(app, kAXWindowsAttribute as CFString, &value) == .success,
              let windows = value as? [AXUIElement], let window = windows.first(where: { matches($0, w) }) else { return false }
        AXUIElementSetMessagingTimeout(window, 0.4)
        var origin = to.origin, size = to.size
        guard let o = AXValueCreate(.cgPoint, &origin), let s = AXValueCreate(.cgSize, &size) else { return false }
        // Réduite avant d'être déplacée, sinon macOS la retient sur l'écran où elle tient.
        if to.size != w.frame.size { AXUIElementSetAttributeValue(window, kAXSizeAttribute as CFString, s) }
        let placed = AXUIElementSetAttributeValue(window, kAXPositionAttribute as CFString, o) == .success
        if to.size != w.frame.size { AXUIElementSetAttributeValue(window, kAXSizeAttribute as CFString, s) }
        return placed
    }

    /// Par son numéro (`_AXUIElementGetWindow`, privée), sinon par son cadre.
    private static func matches(_ element: AXUIElement, _ w: Window) -> Bool {
        typealias Fn = @convention(c) (AXUIElement, UnsafeMutablePointer<CGWindowID>) -> AXError
        if let sym = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "_AXUIElementGetWindow") {
            var number: CGWindowID = 0
            if unsafeBitCast(sym, to: Fn.self)(element, &number) == .success { return number == w.number }
        }
        var o: CFTypeRef?, s: CFTypeRef?
        guard AXUIElementCopyAttributeValue(element, kAXPositionAttribute as CFString, &o) == .success,
              AXUIElementCopyAttributeValue(element, kAXSizeAttribute as CFString, &s) == .success else { return false }
        var origin = CGPoint.zero, size = CGSize.zero
        AXValueGetValue(o as! AXValue, .cgPoint, &origin)
        AXValueGetValue(s as! AXValue, .cgSize, &size)
        return abs(origin.x - w.frame.minX) < 2 && abs(origin.y - w.frame.minY) < 2 && abs(size.width - w.frame.width) < 2
    }
}

/// Les règles de place, sans écran (`self-test`).
func extraSelfTest() throws {
    func check(_ ok: Bool, _ what: String) throws { if !ok { throw Failure(message: "écran en plus : \(what)") } }
    let mac = CGRect(x: 0, y: 0, width: 1512, height: 982), studio = CGRect(x: 1512, y: -300, width: 2560, height: 1440)
    let ipad = CGSize(width: 1376, height: 1032)
    try check(beside([mac], main: mac, size: ipad, left: false) == CGPoint(x: 1512, y: -25), "à droite du seul écran")
    try check(beside([mac], main: mac, size: ipad, left: true) == CGPoint(x: -1376, y: -25), "à gauche du seul écran")
    try check(beside([mac, studio], main: mac, size: ipad, left: false) == CGPoint(x: 4072, y: -96), "contre l'écran le plus à droite")
    try check(beside([mac, studio], main: mac, size: ipad, left: true) == CGPoint(x: -1376, y: -25), "contre l'écran le plus à gauche")
    // Deux écrans l'un sur l'autre : à côté du principal.
    let above = CGRect(x: 0, y: -982, width: 1512, height: 982)
    try check(beside([above, mac], main: mac, size: ipad, left: false).y == -25, "à côté du principal")

    let extra = CGRect(origin: beside([mac, studio], main: mac, size: ipad, left: false), size: ipad)
    try check(neighbour(of: extra, among: [mac, studio]) == studio, "l'écran voisin")
    let home = CGRect(x: 200, y: 100, width: 800, height: 600)
    let there = CGRect(x: extra.minX + 100, y: extra.minY, width: 800, height: 600)
    try check(destination(of: there, home: home, extra: extra, others: [mac, studio], next: studio) == home, "revient à sa place")
    // Sa place était sur un écran débranché depuis.
    let away = destination(of: there, home: CGRect(x: -3000, y: 0, width: 800, height: 600), extra: extra, others: [mac, studio], next: studio)
    try check(studio.contains(away) && away.minY == studio.minY, "sur un écran encore là")
    let corner = CGRect(x: extra.maxX - 800, y: extra.maxY - 600, width: 800, height: 600)
    try check(destination(of: corner, home: nil, extra: extra, others: [mac], next: mac) == CGRect(x: 712, y: 382, width: 800, height: 600), "même coin")
    let full = destination(of: extra, home: nil, extra: extra, others: [mac], next: mac)
    try check(full == CGRect(x: 0, y: 0, width: 1376, height: 982), "réduite pour tenir")
}
