// L'écran en plus (docs/ecran-en-plus.md) : un appareil devient un écran du
// Mac, posé à gauche ou à droite des siens, qui restent comme ils sont.
//
// Ici, sa place et celle des fenêtres. L'écran lui-même est un `CGVirtualDisplay`
// comme les autres (main.swift, rang `extraSlot`).
//
// Aucune fenêtre ne doit bouger parce qu'un écran arrive ou part : macOS en
// recale parfois d'autres écrans (essai du 29/12/2026). On relève leurs places
// juste avant, et on remet juste après celles qu'il a changées ([`Settling`]),
// jamais celles que la personne déplace au même moment.
//
// Celles de l'écran en plus : tant qu'il est là, on note chaque seconde où se trouvent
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

/// Le temps que macOS met à finir de ranger, après un changement d'écrans.
let settleSeconds = 1.5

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

/// Ce que macOS change aux fenêtres pendant qu'un écran arrive ou part.
struct Settling {
    /// Les places relevées juste avant.
    let before: [CGWindowID: CGRect]
    private var last: [CGWindowID: CGRect]
    /// Déplacées par la personne : à elle.
    private var hers: Set<CGWindowID> = []

    init(before: [CGWindowID: CGRect]) {
        self.before = before
        last = before
    }

    /// Un relevé de plus. `busy` : un bouton de la souris ou une touche de
    /// raccourci est enfoncé, ce qui bouge en ce moment est à la personne.
    mutating func note(_ now: [CGWindowID: CGRect], busy: Bool) {
        if busy { hers.formUnion(now.filter { last[$0.key] != nil && last[$0.key] != $0.value }.keys) }
        last = now
    }

    /// Les fenêtres à remettre, et leur place. Ni celles qui remplissaient un
    /// écran (plein écran : macOS décide), ni celles dont l'écran n'est plus là.
    func toRestore(screens: [CGRect]) -> [CGWindowID: CGRect] {
        before.filter { id, home in
            guard let now = last[id], now != home, !hers.contains(id), !screens.contains(home) else { return false }
            return screens.contains { $0.contains(CGPoint(x: home.midX, y: home.midY)) }
        }
    }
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

    /// Les places de toutes les fenêtres, à relever juste avant de changer d'écrans.
    func places() -> [CGWindowID: CGRect] {
        Dictionary(Self.windows().map { ($0.number, $0.frame) }, uniquingKeysWith: { a, _ in a })
    }

    /// Suit les fenêtres pendant `seconds`, puis remet celles que macOS a
    /// changées depuis `before`. Un seul essai par fenêtre. `current` devient
    /// faux si l'écran a encore changé : on ne touche alors à rien.
    @discardableResult
    func settle(_ before: [CGWindowID: CGRect], seconds: Double, screens: () -> [CGRect], current: () -> Bool = { true }) -> Int {
        guard !before.isEmpty, AXIsProcessTrusted() else { return 0 }
        var settling = Settling(before: before)
        let end = Date(timeIntervalSinceNow: seconds)
        repeat {
            settling.note(places(), busy: Self.personIsMovingThings())
            usleep(80_000)
        } while Date() < end
        guard current() else { return 0 }
        settling.note(places(), busy: Self.personIsMovingThings())
        let back = settling.toRestore(screens: screens())
        return Self.windows().filter { w in back[w.number].map { Self.move(w, to: $0) } ?? false }.count
    }

    private static func personIsMovingThings() -> Bool {
        let source = CGEventSourceStateID.combinedSessionState
        return CGEventSource.buttonState(source, button: .left) || !CGEventSource.flagsState(source).isDisjoint(with: [.maskCommand, .maskControl, .maskAlternate])
    }

    /// L'écran `id` vient d'arriver ; `before` : les places relevées avant lui.
    func start(_ id: CGDirectDisplayID, before: [CGWindowID: CGRect]) {
        lock.withLock { extra = id; homes = before }
        Thread.detachNewThread { [weak self] in
            guard let self else { return }
            let here = { self.lock.withLock { self.extra } == id }
            self.settle(before, seconds: settleSeconds, screens: { activeDisplays().filter { $0 != id }.map(CGDisplayBounds) }, current: here)
            while here() {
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
    // Ce que macOS a recalé revient ; ce que la personne a bougé reste.
    let sticking = CGRect(x: 234, y: 52, width: 1400, height: 800), grown = CGRect(x: 1512, y: -270, width: 2544, height: 1407)
    var s = Settling(before: [1: sticking, 2: grown, 3: home, 4: home, 5: mac, 6: home, 7: CGRect(x: 9000, y: 0, width: 800, height: 600)])
    let shifted = sticking.offsetBy(dx: -122, dy: 0), larger = CGRect(x: 1512, y: -270, width: 2560, height: 1410)
    s.note([1: shifted, 2: larger, 3: home, 4: home.offsetBy(dx: 40, dy: 0), 5: mac, 6: home, 7: home], busy: false)
    s.note([1: shifted, 2: larger, 3: home.offsetBy(dx: 90, dy: 9), 4: home.offsetBy(dx: 40, dy: 0), 5: home, 7: home], busy: true)
    s.note([1: shifted, 2: larger, 3: home.offsetBy(dx: 95, dy: 9), 4: there, 5: home, 7: home], busy: false)
    let back = s.toRestore(screens: [mac, studio])
    try check(back[1] == sticking, "une fenêtre ramenée dans l'écran")
    try check(back[2] == grown, "une fenêtre agrandie de quelques points")
    try check(back[3] == nil, "déplacée par la personne")
    try check(back[4] == home, "posée par macOS sur le nouvel écran")
    try check(back[5] == nil, "en plein écran : à macOS")
    try check(back[6] == nil, "fermée entre-temps")
    try check(back[7] == nil, "son écran n'est plus là")
    try check(back.count == 3, "et rien d'autre")
    let full = destination(of: extra, home: nil, extra: extra, others: [mac], next: mac)
    try check(full == CGRect(x: 0, y: 0, width: 1376, height: 982), "réduite pour tenir")
}
