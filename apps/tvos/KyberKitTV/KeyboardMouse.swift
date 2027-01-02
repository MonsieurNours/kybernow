// Clavier et souris Bluetooth branchés à l'Apple TV (GCKeyboard, GCMouse).
//
// GameController donne les touches en usages HID (page 7), que kynput
// convertit en scancodes ; la souris donne des déplacements bruts : position
// tenue par la couche de pointeur partagée (PointerLayer, sur la même file),
// ou envoyés bruts tels quels quand la souris est relative (jeu en plein écran).
//
// Comme les manettes, tout arrive sur la file des entrées de GamepadBridge
// (`handlerQueue`), pas sur le fil principal ; `input` et les réglages n'y
// sont lus que là.
//
// Clavier Apple ISO (européen) : même échange des usages 0x35 et 0x64 que sur
// Mac (Keymap, partagé) ; tvOS ne dit pas la disposition : réglage « Clavier
// Apple ISO », appliqué aux claviers Apple ou de fabricant inconnu.

import GameController
#if os(iOS)
import UIKit
#endif

final class KeyboardMouse {
    private var queue: DispatchQueue { GamepadBridge.queue }
    /// Sur la file seulement.
    private weak var input: InputPipeline?
    /// Copie du réglage « Clavier Apple ISO », lue sur la file seulement.
    private var iso = false
    /// Copie du réglage « ⌘ envoyée comme Ctrl », lue sur la file seulement.
    private var commandControl = false
    private var activitySent = false
    private var observers: [NSObjectProtocol] = []
    /// Une souris bouge : le pointeur doit s'afficher (fil principal).
    var onMouseActivity: (() -> Void)?
    /// Pointeur tenu par l'app, déplacé en mode bureau. Sur la file seulement.
    private var pointer: PointerLayer?
    /// Réglage « Clavier Apple ISO » : échange des usages 0x35 et 0x64 pour
    /// les claviers Apple.
    var appleISO = false {
        didSet { let v = appleISO; queue.async { self.iso = v } }
    }
    /// Réglage « ⌘ envoyée comme Ctrl » (iPhone et iPad) : ⌘ part comme Ctrl
    /// sur l'ordinateur. L'Apple TV ne le propose pas.
    var commandAsControl = false {
        didSet { let v = commandAsControl; queue.async { self.commandControl = v } }
    }
    /// Une fenêtre de l'app est ouverte devant l'image : la souris est à elle.
    /// Ce qui était enfoncé se relâche encore sur l'ordinateur. Fil principal.
    var keepsMouse = false {
        didSet { let v = keepsMouse; queue.async { self.mouseKept = v } }
    }
    /// Sur la file seulement.
    private var mouseKept = false
    /// Un écran de plus, avant sa première image ou quand il se retire : rien ne part à l'ordinateur, et ce
    /// qui était tenu est relâché. Fil principal.
    var held = false {
        didSet {
            let v = held
            queue.async {
                self.allHeld = v
                if v { self.input?.releaseAll() }
            }
            if !v { inputConnected() }
        }
    }
    private var allHeld = false
    /// Une touche du clavier vient de servir (fil principal).
    private(set) var keyAt = 0.0
    #if os(iOS)
    /// iPad avec un clavier : ⌃⌥⌘ + une de ces lettres reste à l'app
    /// (`onShortcut`, fil principal) au lieu de partir à l'ordinateur
    /// (⌃⌥⌘C, D, P, R, S, V ; « / » : la touche qui écrit « / » dans la
    /// disposition du clavier, liste des raccourcis). Les autres lettres partent.
    var shortcutLetters: Set<String> = [] {
        didSet {
            let v = shortcutLetters
            let slash = Keymap.listKeyUsages
            queue.async { self.letters = v; self.slashes = slash }
        }
    }
    var onShortcut: ((String) -> Void)?
    /// La liste des raccourcis est ouverte : l'app garde tout le clavier
    /// (rien ne part, ce qui était tenu est relâché) ; Échap la ferme
    /// (`onShortcut("escape")`). Fil principal.
    var keepsKeyboard = false {
        didSet {
            let v = keepsKeyboard
            queue.async {
                self.keepAll = v
                if v { self.input?.flushKeys() }
            }
        }
    }
    /// Une touche gardée par l'app vient d'être enfoncée (fil principal).
    var onKept: (() -> Void)?
    /// Sur la file seulement : les lettres gardées, les modificateurs tenus,
    /// les touches gardées (leur relâchement ne part pas non plus), les
    /// usages de « / », tout le clavier gardé.
    private var letters: Set<String> = []
    private var slashes: Set<UInt16> = []
    private var mods: Set<UInt16> = []
    private var kept: Set<UInt16> = []
    private var keepAll = false

    /// ⌃⌥⌘ + une lettre gardée par l'app : rien ne part, `onShortcut` la reçoit.
    private func keepsShortcut(_ usage: UInt16, pressed: Bool) -> Bool {
        if (0xE0...0xE7).contains(usage) {
            if pressed { mods.insert(usage) } else { mods.remove(usage) }
            return keepAll
        }
        if !pressed { return kept.remove(usage) != nil || keepAll }
        let held = { (a: UInt16, b: UInt16) in self.mods.contains(a) || self.mods.contains(b) }
        let chord = held(0xE0, 0xE4) && held(0xE2, 0xE6) && held(0xE3, 0xE7)
        let letter: String? = slashes.contains(usage) ? "/"
            : (0x04...0x1D).contains(usage) ? String(UnicodeScalar(UInt8(0x61 + usage - 0x04))) : nil
        if chord, let letter, letters.contains(letter) {
            kept.insert(usage)
            DispatchQueue.main.async { [weak self] in self?.onShortcut?(letter) }
            return true
        }
        guard keepAll else { return false }
        DispatchQueue.main.async { [weak self] in self?.onKept?() }
        if usage == 0x29 { DispatchQueue.main.async { [weak self] in self?.onShortcut?("escape") } }
        return true
    }

    /// La disposition a pu changer (clavier branché) : la touche « / » relue.
    private func refreshListKey() {
        let slash = Keymap.listKeyUsages
        queue.async { self.slashes = slash }
    }
    #endif

    /// Rappelé à chaque redémarrage de l'image (profil, repli, écran) : les
    /// observateurs précédents sont retirés d'abord, sinon ils s'empileraient
    /// et chaque clavier branché serait réglé autant de fois.
    func attach(_ input: InputPipeline, pointer: PointerLayer) {
        observers.forEach(NotificationCenter.default.removeObserver)
        // Sans attendre la file depuis le fil principal : elle est série, les
        // gestionnaires posés ensuite y passent après.
        queue.async {
            self.input = input
            self.pointer = pointer
            self.activitySent = false
        }
        if let keyboard = GCKeyboard.coalesced { setUp(keyboard) }
        GCMouse.mice().forEach(setUp)
        observers = [
            NotificationCenter.default.addObserver(forName: .GCKeyboardDidConnect, object: nil, queue: .main) { [weak self] note in
                if let k = note.object as? GCKeyboard { self?.setUp(k) }
            },
            NotificationCenter.default.addObserver(forName: .GCMouseDidConnect, object: nil, queue: .main) { [weak self] note in
                if let m = note.object as? GCMouse { self?.setUp(m) }
            },
        ]
    }

    /// `keeping` : la chaîne d'entrées, gardée en vie le temps de tout relâcher.
    func detach(keeping session: InputPipeline? = nil) {
        observers.forEach(NotificationCenter.default.removeObserver)
        observers = []
        GCKeyboard.coalesced?.keyboardInput?.keyChangedHandler = nil
        for mouse in GCMouse.mice() {
            mouse.mouseInput?.mouseMovedHandler = nil
            mouse.mouseInput?.leftButton.pressedChangedHandler = nil
            mouse.mouseInput?.rightButton?.pressedChangedHandler = nil
            mouse.mouseInput?.middleButton?.pressedChangedHandler = nil
            mouse.mouseInput?.scroll.valueChangedHandler = nil
            mouse.mouseInput?.auxiliaryButtons?.forEach { $0.pressedChangedHandler = nil }
        }
        queue.async {
            defer { withExtendedLifetime(session) {} }
            self.input?.flushKeys()
            self.input = nil
            self.pointer = nil
        }
    }

    /// Service d'entrées relancé sur l'ordinateur (il ne tient plus rien) :
    /// les modificateurs encore tenus sur le clavier y repartent (les autres
    /// touches non : un jeu y verrait un nouvel appui). Fil principal.
    func inputConnected() {
        let keys = GCKeyboard.coalesced?.keyboardInput
        let modifiers: [GCKeyCode] = [.leftShift, .rightShift, .leftControl, .rightControl, .leftAlt, .rightAlt, .leftGUI, .rightGUI]
        let down = modifiers.filter { keys?.button(forKeyCode: $0)?.isPressed == true }.map { UInt16(truncatingIfNeeded: $0.rawValue) }
        queue.async {
            guard !self.allHeld, let input = self.input else { return }
            input.forgetModifiers()
            for usage in input.resyncModifiers(held: down) {
                guard let scancode = Keymap.scancode(hid: usage, commandAsControl: self.commandControl, iso: false) else { continue }
                input.key(scancode: scancode, pressed: true)
            }
        }
    }

    private func setUp(_ keyboard: GCKeyboard) {
        #if os(iOS)
        refreshListKey()
        #endif
        keyboard.handlerQueue = queue
        let apple = Keymap.appleKeyboard(vendorName: keyboard.vendorName)
        keyboard.keyboardInput?.keyChangedHandler = { [weak self] _, _, keyCode, pressed in
            guard let self, let input = self.input else { return }
            DispatchQueue.main.async { self.keyAt = ProcessInfo.processInfo.systemUptime }
            guard !self.allHeld else { return }
            let usage = UInt16(truncatingIfNeeded: keyCode.rawValue)
            #if os(iOS)
            if self.keepsShortcut(usage, pressed: pressed) { return }
            #endif
            guard let scancode = Keymap.scancode(hid: usage, commandAsControl: self.commandControl, iso: apple && self.iso) else { return }
            if Keymap.isModifier(usage) { input.modifier(usage, pressed: pressed) }
            input.key(scancode: scancode, pressed: pressed)
        }
    }

    private func setUp(_ mouse: GCMouse) {
        mouse.handlerQueue = queue
        guard let m = mouse.mouseInput else { return }
        #if os(iOS)
        // iPad seulement : l'iPhone n'a pas de pointeur système, la souris n'y
        // passe que par GameController.
        let systemPointer = UIDevice.current.userInterfaceIdiom == .pad
        #endif
        m.mouseMovedHandler = { [weak self] _, dx, dy in
            guard let self, !self.mouseKept, !self.allHeld, let input = self.input else { return }
            if !self.activitySent {
                self.activitySent = true
                DispatchQueue.main.async { self.onMouseActivity?() }
            }
            // Jeu en plein écran (souris relative) : déplacements bruts, tout
            // de suite. Sinon, la couche de pointeur tient la position et
            // l'envoie en absolu, sur cette même file : clics et molette qui
            // suivent restent derrière le déplacement.
            // iPad : hors souris des jeux, le pointeur d'iPadOS sert déjà
            // (survol de la vue, en absolu) ; ses deltas bruts en plus
            // faisaient sauter le curseur entre deux positions.
            #if os(iOS)
            if systemPointer, !input.isRelative { return }
            #endif
            if !input.isRelative, let pointer = self.pointer {
                pointer.move(dx: Double(dx), dy: Double(-dy))
                return
            }
            input.mouseMove(dx: Int16(clamping: Int(dx.rounded())), dy: Int16(clamping: Int((-dy).rounded())))
        }
        m.leftButton.pressedChangedHandler = { [weak self] _, _, pressed in self?.button(.left, pressed) }
        m.rightButton?.pressedChangedHandler = { [weak self] _, _, pressed in self?.button(.right, pressed) }
        m.middleButton?.pressedChangedHandler = { [weak self] _, _, pressed in self?.button(.middle, pressed) }
        // Boutons 4 et 5 (côté du pouce) : précédent et suivant, X1 et X2 sous Windows.
        for (button, kind) in zip(m.auxiliaryButtons ?? [], [InputPipeline.MouseButton.side, .extra]) {
            button.pressedChangedHandler = { [weak self] _, _, pressed in self?.button(kind, pressed) }
        }
        // iPad : la molette arrive déjà par UIKit (défilement de la vue de
        // session) ; la lire ici aussi la faisait défiler deux fois.
        let wheel: GCControllerDirectionPadValueChangedHandler = { [weak self] _, x, y in self?.scrolled(first: x, second: y) }
        #if os(iOS)
        m.scroll.valueChangedHandler = systemPointer ? nil : wheel
        #else
        m.scroll.valueChangedHandler = wheel
        #endif
    }

    private func button(_ b: InputPipeline.MouseButton, _ pressed: Bool) {
        guard !allHeld, !pressed || !mouseKept else { return }
        input?.mouseButton(b, pressed: pressed)
    }

    /// Molette de GameController : premier axe vertical (positif = vers le
    /// bas), second axe horizontal (positif = vers la droite), en crans (1,0 =
    /// un cran de molette, fractions pour un pavé ou une Magic Mouse), comme
    /// le lit SDL sur iOS et tvOS (`SDL_uikitevents.m`). kynput attend la même
    /// unité et les mêmes signes (`MouseWheel` : dx positif = droite, dy
    /// positif = bas), mais au plus un cran par paquet : un grand coup de
    /// molette part en plusieurs paquets. Envoyer x et y tels quels les
    /// échangerait : la molette défilerait de côté.
    private func scrolled(first: Float, second: Float) {
        guard !mouseKept, !allHeld else { return }
        if scrollLogged < 8, first != 0 || second != 0 {
            // Unités à confirmer sur une vraie souris : les premières valeurs au journal.
            scrollLogged += 1
            KyberLog.app.notice("molette Bluetooth : \(first) (vertical), \(second) (horizontal)")
        }
        var dy = first, dx = second
        guard dx.isFinite, dy.isFinite, dx != 0 || dy != 0 else { return }
        // Pas plus de 20 crans d'un coup (valeur aberrante).
        dx = max(-20, min(20, dx))
        dy = max(-20, min(20, dy))
        var steps: [(Float, Float)] = []
        while dx != 0 || dy != 0 {
            let sx = max(-1, min(1, dx)), sy = max(-1, min(1, dy))
            steps.append((sx, sy))
            dx -= sx
            dy -= sy
        }
        guard let input else { return }
        for (sx, sy) in steps { input.wheel(dx: sx, dy: sy) }
    }

    private var scrollLogged = 0
}
