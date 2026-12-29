// Règles de la manette à l'écran (ScreenPadLogic.swift) et du toucher de la
// vue de session (TouchRules.swift), vérifiées sans simulateur : voir run.sh.

import CoreGraphics
import Foundation

var failures = 0
var checks = 0

func check(_ ok: Bool, _ what: String, file: String = #file, line: Int = #line) {
    checks += 1
    if !ok {
        failures += 1
        print("ÉCHEC (ligne \(line)) : \(what)")
    }
}

func polar(_ m: Double, _ degrees: Double) -> (x: Double, y: Double) {
    let a = degrees * .pi / 180
    return (m * cos(a), m * sin(a))
}

// MARK: - Toucher : le clavier se replie, sans clic

check(TouchRules.tap(keyboardShown: true, barOpen: false, touchAsMouse: true) == .foldKeyboard, "clavier sorti : le toucher le replie")
check(TouchRules.tap(keyboardShown: true, barOpen: true, touchAsMouse: false) == .foldKeyboard, "clavier sorti, barre ouverte : d'abord le clavier")
// Clavier ouvert par l'ordinateur sur un champ de texte (docs/clavier-automatique.md).
check(TouchRules.tap(keyboardShown: true, goesThrough: true, barOpen: false, touchAsMouse: true) == .click, "clavier ouvert par l'ordinateur : le toucher lui revient")
check(TouchRules.tap(keyboardShown: true, goesThrough: true, barOpen: true, touchAsMouse: true) == .foldKeyboard, "barre ouverte : le clavier se replie quand même")
check(TouchRules.tap(keyboardShown: true, goesThrough: true, barOpen: false, touchAsMouse: false) == .foldKeyboard, "manette à l'écran : le clavier se replie")
check(TouchRules.tap(keyboardShown: false, barOpen: true, touchAsMouse: true) == .closeBar, "barre ouverte : le toucher la ferme")
check(TouchRules.tap(keyboardShown: false, barOpen: false, touchAsMouse: false) == .nothing, "manette affichée : pas de clic")
check(TouchRules.tap(keyboardShown: false, barOpen: false, touchAsMouse: true) == .click, "sinon : un clic")

// MARK: - Stick : valeurs

do {
    let r = PadStick.raw(offset: CGVector(dx: 200, dy: 0), travel: 50)
    check(abs(r.x - 1) < 1e-9 && r.y == 0, "déviation bornée au cercle")
    let up = PadStick.raw(offset: CGVector(dx: 0, dy: -25), travel: 50)
    check(abs(up.y - 0.5) < 1e-9, "vers le haut : y positif")
    check(PadStick.value((0.1, 0)) == (0, 0), "zone morte : zéro")
    let v = PadStick.value((1, 0))
    check(abs(v.x - 1) < 1e-9, "au bord : pleine déviation")
    let mid = PadStick.value((0.56, 0))
    check(mid.x > 0.45 && mid.x < 0.55, "entre les deux : proportionnel après la zone morte")
}

// MARK: - Stick : secteurs

check(PadStick.sector(x: 1, y: 0, previous: nil) == 0, "à droite : secteur 0")
check(PadStick.sector(x: 0, y: 1, previous: nil) == 2, "en haut : secteur 2")
check(PadStick.sector(x: -1, y: 0, previous: nil) == 4, "à gauche : secteur 4")
check(PadStick.sector(x: 0, y: -1, previous: nil) == 6, "en bas : secteur 6")
check(PadStick.sector(x: 1, y: -0.01, previous: nil) == 0, "juste sous l'horizontale : toujours à droite")
do {
    let p = polar(1, 25)
    check(PadStick.sector(x: p.x, y: p.y, previous: 0) == 0, "25° depuis la droite : l'hystérésis garde le secteur")
    check(PadStick.sector(x: p.x, y: p.y, previous: nil) == 1, "25° sans passé : secteur 1")
    let q = polar(1, 30)
    check(PadStick.sector(x: q.x, y: q.y, previous: 0) == 1, "30° : on change de secteur")
}

// MARK: - Stick : tics (sortie de la zone morte, changement de secteur, butée)

do {
    var feel = StickFeel()
    check(feel.update(polar(0.05, 0)) == [], "dans la zone morte : rien")
    check(feel.update(polar(0.2, 0)) == [.stickLeave], "le stick quitte le centre : un tic")
    check(feel.update(polar(0.5, 5)) == [], "même direction : rien")
    check(feel.update(polar(0.5, 26)) == [], "frontière du secteur : l'hystérésis évite le tic")
    check(feel.update(polar(0.5, 45)) == [.stickSector], "nouvelle direction : un tic très léger")
    check(feel.update(polar(0.6, 50)) == [], "rien de neuf")
    check(feel.update(polar(1, 50)) == [.stickEdge], "en butée : un tic")
    check(feel.update(polar(1, 52)) == [], "toujours en butée : pas de vibration continue")
    check(feel.update(polar(0.95, 52)) == [], "presque en butée : rien (hystérésis)")
    check(feel.update(polar(1, 52)) == [], "revient en butée sans l'avoir quittée : rien")
    check(feel.update(polar(0.8, 52)) == [], "quitte la butée : rien")
    check(feel.update(polar(1, 52)) == [.stickEdge], "nouvelle butée : un tic")
    check(feel.update(polar(1, 140)) == [.stickSector], "direction changée en butée : un tic de secteur seulement")
    check(feel.update(polar(0.11, 140)) == [], "près du centre, encore dehors : rien")
    check(feel.update(polar(0.13, 140)) == [], "tremblement au bord de la zone morte : pas de nouveau départ")
    check(feel.update(polar(0.05, 140)) == [], "retour au centre : rien")
    check(feel.update(polar(0.3, 270)) == [.stickLeave], "nouveau départ : un tic")
    check(feel.update(polar(1, 270)) == [.stickEdge], "droit en butée : un tic")
    feel.reset()
    check(feel.update(polar(1, 0)) == [.stickLeave, .stickEdge], "d'un coup au bord : départ puis butée")
}

// MARK: - Gâchettes

check(PadTrigger.value(along: 0) == PadTrigger.minimum, "doigt en haut : appui léger")
check(PadTrigger.value(along: 0.65) == 1, "aux deux tiers : bout de course")
check(PadTrigger.value(along: 1.4) == 1, "plus bas : toujours 1")
check(PadTrigger.value(along: 0.3) > PadTrigger.value(along: 0.1), "la valeur suit le doigt")
check(PadTrigger.minimum > 30.0 / 255, "un doigt posé dépasse le seuil de XInput")
do {
    var feel = TriggerFeel()
    check(feel.update(0) == [], "relâchée : rien")
    check(feel.update(0.3) == [.triggerStart], "début de course : clic léger")
    check(feel.update(0.6) == [], "en course : rien")
    check(feel.update(1) == [.triggerEnd], "bout de course : clic franc")
    check(feel.update(0.95) == [], "presque au bout : rien")
    check(feel.update(1) == [], "toujours au bout : rien")
    check(feel.update(0.8) == [], "remonte : rien")
    check(feel.update(1) == [.triggerEnd], "de nouveau au bout : clic franc")
    check(feel.update(0) == [], "lâchée : rien")
    check(feel.update(1) == [.triggerStart, .triggerEnd], "d'un coup au bout : les deux clics")
}

// MARK: - Croix

do {
    let none = PadDpad.directions(offset: CGVector(dx: 5, dy: 5), half: 54, previous: nil)
    check(none.0.isEmpty && none.sector == nil, "centre de la croix : rien")
    check(PadDpad.directions(offset: CGVector(dx: 0, dy: -40), half: 54, previous: nil).0 == [.up], "vers le haut")
    check(PadDpad.directions(offset: CGVector(dx: 40, dy: 0), half: 54, previous: nil).0 == [.right], "à droite")
    check(PadDpad.directions(offset: CGVector(dx: 30, dy: 30), half: 54, previous: nil).0 == [.right, .down], "diagonale : deux directions")
    check(PadDpad.directions(offset: CGVector(dx: -30, dy: -30), half: 54, previous: nil).0 == [.left, .up], "autre diagonale")
}

// MARK: - Stick enfoncé (L3, R3)

check(PadStickClick.isTap(duration: 0.12, maxDeviation: 0.1), "toucher bref et immobile : compte")
check(!PadStickClick.isTap(duration: 0.4, maxDeviation: 0.1), "trop long : non")
check(!PadStickClick.isTap(duration: 0.1, maxDeviation: 0.6), "a dévié : non")
check(PadStickClick.isClick(now: 10.3, lastTap: 10.0), "second toucher dans les 350 ms : enfoncé")
check(!PadStickClick.isClick(now: 10.5, lastTap: 10.0), "trop tard : non")
check(!PadStickClick.isClick(now: 10.0, lastTap: nil), "sans toucher avant : non")

// MARK: - Disposition

struct Screen {
    let name: String
    let size: CGSize
    let insets: PadInsets
    let compact: Bool
}

let screens = [
    Screen(name: "iPhone 16 Pro", size: CGSize(width: 874, height: 402), insets: PadInsets(top: 0, left: 62, bottom: 21, right: 62), compact: true),
    Screen(name: "iPhone SE", size: CGSize(width: 667, height: 375), insets: PadInsets(), compact: true),
    Screen(name: "iPhone 16 Pro Max", size: CGSize(width: 956, height: 440), insets: PadInsets(top: 0, left: 62, bottom: 21, right: 62), compact: true),
    Screen(name: "iPad Pro 13", size: CGSize(width: 1376, height: 1032), insets: PadInsets(top: 0, left: 0, bottom: 20, right: 0), compact: false),
    Screen(name: "iPad Pro 13 en portrait", size: CGSize(width: 1032, height: 1376), insets: PadInsets(top: 0, left: 0, bottom: 20, right: 0), compact: false),
    Screen(name: "iPad mini en portrait", size: CGSize(width: 744, height: 1133), insets: PadInsets(top: 0, left: 0, bottom: 20, right: 0), compact: false),
]

for screen in screens {
    var scales: [CGFloat] = []
    for size in ["small", "medium", "large"] {
        let factor = PadGeometry.factor(size) * (screen.compact ? 1 : 1.1)
        for simple in [false, true] {
            let what = "\(screen.name), \(size)\(simple ? ", simple" : "")"
            guard let g = PadGeometry.make(size: screen.size, insets: screen.insets, factor: factor, simple: simple, toggle: simple ? 88 : 70) else {
                check(false, "\(what) : pas de manette")
                continue
            }
            if !simple { scales.append(g.scale) }
            let safe = CGRect(x: screen.insets.left, y: screen.insets.top, width: screen.size.width - screen.insets.left - screen.insets.right,
                              height: screen.size.height - screen.insets.top - screen.insets.bottom)
            // La poignée du tiroir, en haut du bord droit tant que la manette est là.
            let handle = CGRect(x: screen.size.width - 44, y: 12, width: 44, height: 100)
            let shown = Set(PadControl.allCases.filter { !simple || $0.inSimple })
            let all = Array(g.items.values.filter { shown.contains($0.control) })
            check(all.count == shown.count, "\(what) : toutes les commandes")
            for item in all {
                check(safe.contains(item.frame), "\(what) : \(item.control) dans la zone sûre (\(item.frame))")
                check(!item.frame.intersects(handle), "\(what) : \(item.control) laisse la poignée du tiroir")
                check(item.hit.contains(item.frame), "\(what) : zone de toucher de \(item.control) plus grande que le dessin")
                check(g.control(at: CGPoint(x: item.frame.midX, y: item.frame.midY), among: shown) == item.control, "\(what) : le centre de \(item.control) le touche")
            }
            for (i, a) in all.enumerated() {
                for b in all[(i + 1)...] {
                    let apart: Bool
                    if a.control == .dpad || b.control == .dpad {
                        // La croix n'est que ses quatre touches : ses coins sont libres.
                        let (cross, other) = a.control == .dpad ? (a.frame, b) : (b.frame, a), k = cross.width / 126
                        apart = [(41.0, 0.0), (0, 41), (82, 41), (41, 82)].allSatisfy {
                            let key = CGRect(x: cross.minX + $0.0 * k, y: cross.minY + $0.1 * k, width: 44 * k, height: 44 * k)
                            guard other.round else { return !key.insetBy(dx: -1, dy: -1).intersects(other.frame) }
                            let dx = max(key.minX - other.frame.midX, 0, other.frame.midX - key.maxX), dy = max(key.minY - other.frame.midY, 0, other.frame.midY - key.maxY)
                            return hypot(dx, dy) >= other.frame.width / 2
                        }
                    } else if a.round, b.round {
                        apart = hypot(a.frame.midX - b.frame.midX, a.frame.midY - b.frame.midY) - a.frame.width / 2 - b.frame.width / 2 >= 2
                    } else if a.round || b.round {
                        // Un rond et une plaque : du centre du rond au bord de la plaque.
                        let (disc, plate) = a.round ? (a.frame, b.frame) : (b.frame, a.frame)
                        let dx = max(plate.minX - disc.midX, 0, disc.midX - plate.maxX), dy = max(plate.minY - disc.midY, 0, disc.midY - plate.maxY)
                        apart = hypot(dx, dy) >= disc.width / 2 - 0.5
                    } else {
                        apart = !a.frame.insetBy(dx: -2, dy: -2).intersects(b.frame)
                    }
                    check(apart, "\(what) : \(a.control) et \(b.control) ne se chevauchent pas (\(a.frame), \(b.frame))")
                }
            }
            if simple {
                check(!g.items.keys.contains(.guide) && !g.items.keys.contains(.view), "\(what) : ni Guide ni Affichage")
                if let rt = g.items[.rt] { check(g.control(at: CGPoint(x: rt.frame.midX, y: rt.frame.midY), among: shown) == nil, "\(what) : RT ne répond pas") }
            }
            if let a = g.items[.a] { check(g.faceButton(at: CGPoint(x: a.frame.midX, y: a.frame.midY + 4)) == .a, "\(what) : le pouce sur A") }
        }
        // Passer d'une disposition à l'autre ne déplace rien sous les pouces.
        if let f = PadGeometry.make(size: screen.size, insets: screen.insets, factor: factor), let s = PadGeometry.make(size: screen.size, insets: screen.insets, factor: factor, simple: true) {
            check([.leftStick, .dpad, .a, .b, .x, .y].allSatisfy { f.items[$0] == s.items[$0] }, "\(screen.name), \(size) : rien ne bouge sous les pouces")
        }
    }
    check(scales == scales.sorted() && scales.first! < scales.last!, "\(screen.name) : Petite < Moyenne ≤ Grande (\(scales))")
}
// La maquette, au point près (session.telephone.manette, 844 × 390).
if let g = PadGeometry.make(size: CGSize(width: 844, height: 390), insets: PadInsets(), factor: 1, toggle: 70) {
    check(g.scale == 1, "844 × 390 : taille Moyenne sans réduction (\(g.scale))")
    check(g.items[.leftStick]?.frame == CGRect(x: 56, y: 146, width: 112, height: 112), "stick gauche (\(g.items[.leftStick]?.frame ?? .zero))")
    check(g.items[.lt]?.frame == CGRect(x: 56, y: 34, width: 78, height: 44), "LT (\(g.items[.lt]?.frame ?? .zero))")
    check(g.items[.rightStick]?.frame == CGRect(x: 540, y: 252, width: 112, height: 112), "stick droit (\(g.items[.rightStick]?.frame ?? .zero))")
    check(g.items[.menu]?.frame.minY == 330, "rangée du bas (\(g.items[.menu]?.frame ?? .zero))")
}
check(PadGeometry.make(size: CGSize(width: 320, height: 240), insets: PadInsets(), factor: 1) == nil, "trop petit : pas de manette")

print(failures == 0 ? "\(checks) vérifications : tout est bon" : "\(failures) échec(s) sur \(checks)")
exit(failures == 0 ? 0 : 1)
