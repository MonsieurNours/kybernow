// Ctrl + clic, Maj + clic… : le modificateur est toujours parti avant le
// clic, quelle que soit la façon dont la vue a pris le clavier. Les
// événements passent par NSApplication, comme en vrai ; rien ne s'affiche.

import AppKit
import SwiftUI

final class KeyWindow: NSWindow {
    var key = true
    override var isKeyWindow: Bool { key }
    override var canBecomeKey: Bool { true }
}

let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
var failures = 0

struct Scene {
    let window = KeyWindow(contentRect: NSRect(x: -4000, y: -4000, width: 400, height: 300), styleMask: [.titled], backing: .buffered, defer: false)
    let view = StreamView(frame: NSRect(x: 0, y: 0, width: 400, height: 200))
    let field = NSTextField(frame: NSRect(x: 10, y: 250, width: 100, height: 24))
    let input: InputPipeline

    init(input: InputPipeline = InputPipeline()) {
        self.input = input
        window.isReleasedWhenClosed = false
        let content = NSView(frame: NSRect(x: 0, y: 0, width: 400, height: 300))
        content.addSubview(view)
        content.addSubview(field)
        window.contentView = content
        view.attach(input: input, hostSize: CGSize(width: 400, height: 200))
        window.orderBack(nil)
        window.makeFirstResponder(view)
        turn()
        input.sent = []
    }

    func turn() { RunLoop.main.run(until: Date() + 0.02) }

    func mouse(_ type: NSEvent.EventType, _ flags: NSEvent.ModifierFlags) {
        let e = NSEvent.mouseEvent(with: type, location: NSPoint(x: 50, y: 50), modifierFlags: flags, timestamp: ProcessInfo.processInfo.systemUptime,
                                   windowNumber: window.windowNumber, context: nil, eventNumber: 1, clickCount: 1, pressure: 1)!
        app.sendEvent(e)
    }

    func click(_ flags: NSEvent.ModifierFlags = []) {
        mouse(.leftMouseDown, flags)
        mouse(.leftMouseUp, flags)
        turn()
    }

    func flags(_ code: UInt16, _ flags: NSEvent.ModifierFlags) {
        let e = NSEvent.keyEvent(with: .flagsChanged, location: .zero, modifierFlags: flags, timestamp: ProcessInfo.processInfo.systemUptime,
                                 windowNumber: window.windowNumber, context: nil, characters: "", charactersIgnoringModifiers: "", isARepeat: false, keyCode: code)!
        // La fenêtre le donne à ce qui a le clavier, comme AppKit.
        (window.firstResponder as? NSView)?.flagsChanged(with: e)
    }
}

func check(_ what: String, _ got: [String], _ want: [String]) {
    let ok = got == want
    print(ok ? "ok   " : "RATÉ ", what, ok ? "" : ": \(got.joined(separator: " ")) ; attendu \(want.joined(separator: " "))")
    if !ok { failures += 1 }
}

let leftCtrl = NSEvent.ModifierFlags(rawValue: NSEvent.ModifierFlags.control.rawValue | 0x1)
let rightCtrl = NSEvent.ModifierFlags(rawValue: NSEvent.ModifierFlags.control.rawValue | 0x2000)
let leftCmd = NSEvent.ModifierFlags(rawValue: NSEvent.ModifierFlags.command.rawValue | 0x8)
let leftShift = NSEvent.ModifierFlags(rawValue: NSEvent.ModifierFlags.shift.rawValue | 0x2)

// La vue a le clavier : Ctrl tapé, puis le clic.
do {
    let s = Scene()
    s.flags(0x3B, leftCtrl); s.click(leftCtrl); s.flags(0x3B, [])
    check("Ctrl + clic, la vue a le clavier", s.input.sent, ["Ctrl+", "left+", "left-", "Ctrl-"])
}
do {
    let s = Scene()
    s.flags(0x37, leftCmd); s.click(leftCmd); s.flags(0x37, [])
    check("⌘ + clic (⌘ envoyée comme Ctrl)", s.input.sent, ["Ctrl+", "left+", "left-", "Ctrl-"])
}
// Un champ de la barre avait le clavier : Ctrl ne passe pas par la vue, le clic le rattrape.
for (name, code, flags, key) in [("Ctrl", UInt16(0x3B), leftCtrl, "Ctrl"), ("Ctrl droit", 0x3E, rightCtrl, "CtrlD"), ("Maj", 0x38, leftShift, "Maj"), ("⌘", 0x37, leftCmd, "Ctrl")] {
    let s = Scene()
    s.window.makeFirstResponder(s.field)
    s.turn()
    s.input.sent = []
    s.flags(code, flags); s.click(flags); s.flags(code, [])
    check("\(name) + clic, un champ avait le clavier", s.input.sent, ["\(key)+", "left+", "left-", "\(key)-"])
}
// Clavier sans bit de côté (logiciels qui refont les touches) : côté gauche.
do {
    let s = Scene()
    s.window.makeFirstResponder(s.field)
    s.turn()
    s.input.sent = []
    s.flags(0x3B, .control); s.click(.control); s.flags(0x3B, [])
    check("Ctrl sans côté + clic, un champ avait le clavier", s.input.sent, ["Ctrl+", "left+", "left-", "Ctrl-"])
}
// Deuxième écran de la même session : sa fenêtre devient clé au clic, l'autre relâche tout.
do {
    let a = Scene()
    let b = Scene(input: a.input)
    b.window.key = false
    a.input.sent = []
    a.flags(0x3B, leftCtrl)
    a.window.key = false
    NotificationCenter.default.post(name: NSWindow.didResignKeyNotification, object: a.window)
    b.window.key = true
    NotificationCenter.default.post(name: NSWindow.didBecomeKeyNotification, object: b.window)
    b.click(leftCtrl); b.flags(0x3B, [])
    check("Ctrl + clic sur l'autre écran", a.input.sent, ["Ctrl+", "Ctrl-", "Ctrl+", "left+", "left-", "Ctrl-"])
}
// Clic droit et molette aussi.
do {
    let s = Scene()
    s.window.makeFirstResponder(s.field)
    s.turn()
    s.input.sent = []
    s.mouse(.rightMouseDown, leftShift); s.mouse(.rightMouseUp, leftShift)
    check("Maj + clic droit", s.input.sent, ["Maj+", "right+", "right-"])
}
do {
    let s = Scene()
    let cg = CGEvent(scrollWheelEvent2Source: nil, units: .line, wheelCount: 1, wheel1: 1, wheel2: 0, wheel3: 0)!
    cg.flags = CGEventFlags(rawValue: CGEventFlags.maskControl.rawValue | 1)
    s.view.reservedTopBand = -100_000 // un événement sans fenêtre n'a pas de place dans la vue
    s.view.scrollWheel(with: NSEvent(cgEvent: cg)!)
    check("Ctrl + molette", s.input.sent, ["Ctrl+", "molette"])
}
// Rien de tenu : rien de plus ne part ; un modificateur déjà parti ne repart pas.
do {
    let s = Scene()
    s.click()
    check("clic seul", s.input.sent, ["left+", "left-"])
}
do {
    let s = Scene()
    s.flags(0x3B, leftCtrl); s.click(leftCtrl); s.click(leftCtrl)
    check("deux clics avec Ctrl", s.input.sent, ["Ctrl+", "left+", "left-", "left+", "left-"])
}

// La barre a le clavier : ni l'appui ni le relâchement ne partent, puis tout repart.
do {
    func key(_ type: NSEvent.EventType, _ code: UInt16) -> NSEvent {
        NSEvent.keyEvent(with: type, location: .zero, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
                         windowNumber: 0, context: nil, characters: "a", charactersIgnoringModifiers: "a", isARepeat: false, keyCode: code)!
    }
    let s = Scene()
    var bar = true
    s.view.onKeyTaken = { _ in bar }
    s.view.keyDown(with: key(.keyDown, 48))
    bar = false
    s.view.keyUp(with: key(.keyUp, 48))
    let taken = s.input.sent.count
    s.view.keyDown(with: key(.keyDown, 0)); s.view.keyUp(with: key(.keyUp, 0))
    check("touche prise par la barre", ["\(taken)", "\(s.input.sent.count)"], ["0", "2"])
}

// ⌃⌥⌘/ (liste des raccourcis) : la touche qui écrit « / », pas une autre ;
// ⌘/ seul n'est pas un raccourci de l'app.
do {
    func key(_ chars: String, _ flags: NSEvent.ModifierFlags, code: UInt16 = 44) -> NSEvent {
        NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: flags, timestamp: ProcessInfo.processInfo.systemUptime,
                         windowNumber: 0, context: nil, characters: chars, charactersIgnoringModifiers: chars, isARepeat: false, keyCode: code)!
    }
    let app: NSEvent.ModifierFlags = [.control, .option, .command]
    let got = [StreamView.isShortcutsList(key("/", app)), StreamView.isShortcutsList(key("/", app.union(.shift))),
               StreamView.isShortcutsList(key("d", app, code: 2)), StreamView.isShortcutsList(key("/", [.command]))]
    check("⌃⌥⌘/ : liste des raccourcis", got.map { $0 ? "oui" : "non" }, ["oui", "oui", "non", "non"])
}

// Un écran de plus (docs/ecran-en-plus.md) : rien ne part avant sa première image, ni quand il se retire,
// et ce qui était tenu à ce moment-là se relâche.
do {
    func key(_ type: NSEvent.EventType) -> NSEvent {
        NSEvent.keyEvent(with: type, location: .zero, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
                         windowNumber: 0, context: nil, characters: "a", charactersIgnoringModifiers: "a", isARepeat: false, keyCode: 0)!
    }
    let s = Scene()
    func all() { s.view.keyDown(with: key(.keyDown)); s.view.keyUp(with: key(.keyUp)); s.click(); s.flags(0x3B, leftCtrl); s.flags(0x3B, []) }
    s.view.holdsInputs = true
    (s.input.sent, s.input.moves) = ([], 0)
    all()
    check("avant la première image, rien ne part", s.input.sent + ["\(s.input.moves)"], ["0"])
    // L'image repart sur une chaîne neuve pendant la retenue : toujours rien.
    let next = InputPipeline()
    s.view.attach(input: next, hostSize: CGSize(width: 400, height: 200))
    all()
    check("une chaîne neuve non plus", next.sent, [])
    s.view.attach(input: s.input, hostSize: CGSize(width: 400, height: 200))
    s.view.holdsInputs = false
    s.input.sent = []
    s.click()
    check("à la première image, tout part", s.input.sent, ["left+", "left-"])
    // Il se retire, un bouton et une touche enfoncés.
    s.input.sent = []
    s.mouse(.leftMouseDown, []); s.view.keyDown(with: key(.keyDown)); s.turn()
    let held = s.input.sent
    s.view.holdsInputs = true
    let released = Array(s.input.sent.dropFirst(held.count))
    check("au retrait, ce qui est tenu se relâche", released, held.map { $0.dropLast() + "-" })
    s.input.sent = []
    s.mouse(.leftMouseUp, []); s.view.keyUp(with: key(.keyUp)); all()
    check("puis plus rien ne part", s.input.sent, [])
}
// Le stylet posé sur l'image se lève aussi.
do {
    let s = Scene()
    s.input.takesPen = true
    let cg = CGEvent(mouseEventSource: nil, mouseType: .leftMouseDown, mouseCursorPosition: CGPoint(x: 50, y: CGDisplayBounds(CGMainDisplayID()).height - 50), mouseButton: .left)!
    cg.setIntegerValueField(.mouseEventSubtype, value: Int64(NSEvent.EventSubtype.tabletPoint.rawValue))
    s.view.mouseDown(with: NSEvent(cgEvent: cg)!)
    s.view.holdsInputs = true
    check("au retrait, le stylet se lève", s.input.sent, ["stylet+", "stylet-"])
}

// La souris des jeux parle depuis sa propre file pendant que le fil principal retient les commandes, rattache
// ou détache la chaîne : elle ne lit rien de la vue. Le surveillant de fils (run.sh) arrête l'essai sinon.
do {
    let s = Scene()
    let move = RelativeMouse.last!.onMove!
    let done = DispatchGroup()
    DispatchQueue(label: "souris").async(group: done) { for _ in 0 ..< 4000 { move(1, 1) } }
    for i in 0 ..< 400 { s.view.holdsInputs = i % 2 == 0 }
    s.view.detach()
    done.wait()
    print("ok    la souris des jeux, sur sa file, ne lit rien de la vue")
}

print(failures == 0 ? "Modificateurs et clics : tout passe." : "\(failures) essai(s) raté(s).")
exit(failures == 0 ? 0 : 1)
