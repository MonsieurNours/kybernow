// Où se tient chaque chose, selon la forme de l'écran (maquettes : `phone`,
// `bienvenue.couche`, `bienvenue.tab`, `bienvenue.tabp`). Quatre formes, chacune
// sur sa taille de référence, que `unit` agrandit ou réduit tout ensemble :
//
//     téléphone 390 × 844 · téléphone couché 844 × 390
//     tablette couchée 1180 × 820 · tablette debout 820 × 1180
//
// Une fenêtre étroite d'iPad prend la forme du téléphone. Un texte agrandi par
// la personne grandit l'unité : la place se compte alors en moins de points, et
// un grand texte sur iPad passe de lui-même à la forme du téléphone.

import SwiftUI

struct TouchLayout: Equatable {
    enum Form { case phone, lying, tablet, tabletUp }
    /// Où en est l'écran : ce qui place le bloc.
    enum Page: Equatable {
        /// L'accueil, avec ou sans la rangée des titres. Sur téléphone, la
        /// place du bloc vient de sa zone (`HomePhone`).
        case home(titles: Bool)
        /// La connexion, un échec, un parcours : le bloc face au texte.
        case journey
        /// Le même quand le texte est long : le bloc plus petit.
        case small
        /// Un ordinateur prêté.
        case lend
    }

    let size: CGSize
    let insets: EdgeInsets
    let form: Form
    let unit: CGFloat
    /// Le texte est bien plus grand que d'ordinaire : la page garde sa place pour lui.
    let large: Bool

    init(size: CGSize, insets: EdgeInsets, textScale: CGFloat = 1) {
        self.size = size
        self.insets = insets
        large = textScale >= 1.4
        // La place, en points de texte ordinaire.
        let w = size.width / textScale, h = size.height / textScale
        func fit(_ rw: CGFloat, _ rh: CGFloat) -> CGFloat { min(w / rw, h / rh) }
        let least: CGFloat = 0.78
        if w > h, fit(1180, 820) >= least {
            form = .tablet
            unit = min(1.5, fit(1180, 820)) * textScale
        } else if fit(820, 1180) >= least, w >= 640 {
            form = .tabletUp
            unit = min(1.5, fit(820, 1180)) * textScale
        } else if w > h, h < 560, !large {
            form = .lying
            // Un texte un peu plus grand ne pousse ni le haut ni le bas hors de l'écran.
            let usual = min(1.3, max(0.9, min(size.width / 844, size.height / 390)))
            unit = min(min(1.3, max(0.9, fit(844, 390))) * textScale, max(usual, min(size.width / 680, size.height / 360)))
        } else {
            form = .phone
            // Il reste toujours 220 points des maquettes de large et, couché, 300 de haut : au-delà, plus aucune phrase ne
            // tiendrait. Couché en très grand texte, c'est cette page-ci, qui défile et garde ses boutons.
            unit = min(min(1.2, max(0.82, w / 390)) * textScale, max(size.width / 220, 0.82), size.width > size.height ? max(1, size.height / 300) : .infinity)
        }
    }

    var isPhone: Bool { form == .phone }
    /// La page du téléphone dans un écran couché (très grand texte) : les boutons se mettent côte à côte.
    var flat: Bool { form == .phone && size.width > size.height }
    /// Le texte à gauche du bloc, ou dessous, centré.
    var centered: Bool { form == .phone || form == .tabletUp }

    /// Le coin haut gauche des maquettes dans la fenêtre. La place qui reste se
    /// partage de part et d'autre ; la barre d'état et l'encoche décalent le tout.
    var origin: CGPoint {
        switch form {
        case .phone: CGPoint(x: ((size.width - width) / 2).rounded(), y: insets.top - 47 * unit)
        case .lying: CGPoint(x: max(0, max(insets.leading, insets.trailing) - 47 * unit), y: ((size.height - 390 * unit) / 2).rounded())
        case .tablet: CGPoint(x: ((size.width - 1180 * unit) / 2).rounded(), y: ((size.height - 820 * unit) / 2).rounded())
        case .tabletUp: CGPoint(x: ((size.width - 820 * unit) / 2).rounded(), y: ((size.height - 1180 * unit) / 2).rounded())
        }
    }

    /// Largeur d'une colonne de téléphone : tout l'écran, ou la même au milieu d'une fenêtre large.
    var width: CGFloat { min(size.width, 470 * max(1, unit)) }

    func point(_ x: CGFloat, _ y: CGFloat) -> CGPoint { CGPoint(x: origin.x + x * unit, y: origin.y + y * unit) }

    /// Centre et côté du bloc, des maquettes à l'écran.
    func block(_ page: Page) -> CrystalBlock.Place {
        let b: (x: CGFloat, y: CGFloat, side: CGFloat) = switch (form, page) {
        case (.phone, .home(true)): (195, 200, 196)
        case (.phone, .home(false)): (195, 232, 248)
        case (.phone, .journey): (195, 214, 206)
        case (.phone, .small): (195, 134, 104)
        case (.phone, .lend): (195, 236, 228)
        case (.lying, .home(true)): (146, 132, 168)
        case (.lying, .home(false)), (.lying, .journey), (.lying, .lend): (166, 196, 214)
        case (.lying, .small): (120, 196, 140)
        case (.tablet, .home(true)): (220, 236, 300)
        case (.tablet, .home(false)), (.tablet, .lend): (273, 308, 396)
        case (.tablet, .journey): (276, 404, 360)
        case (.tablet, .small): (214, 404, 280)
        case (.tabletUp, .home(true)): (410, 262, 330)
        case (.tabletUp, .home(false)), (.tabletUp, .lend): (410, 330, 400)
        case (.tabletUp, .journey): (410, 330, 380)
        case (.tabletUp, .small): (410, 210, 220)
        }
        // Sur téléphone, le milieu est celui de l'écran.
        let p = point(b.x, b.y)
        return .init(x: form == .phone ? size.width / 2 : p.x, y: p.y, side: b.side * unit)
    }

    /// Un texte de hauteur `h`, sous le bloc et trop long pour l'écran : il remonte, et le bloc
    /// rapetisse avec lui, puis s'en va. `above` : le plus haut où il peut commencer.
    func lifted(_ p: CrystalBlock.Place, top: CGFloat, needs h: CGFloat, above: CGFloat, bottom: CGFloat) -> (top: CGFloat, place: CrystalBlock.Place) {
        let over = top + h - bottom
        guard over > 1, top > above else { return (top, p) }
        let y = max(above, top - over), k = (y - above) / (top - above)
        return (y, k < 0.35 ? away : .init(x: p.x, y: above + (p.y - above) * k, side: p.side * k))
    }

    /// Le cadre d'un moment du prêt (maquettes : `.h-col`).
    var lend: CGRect {
        switch form {
        case .phone:
            let side = (size.width - width) / 2 + 24 * unit, y = origin.y + 392 * unit
            return CGRect(x: side, y: y, width: size.width - 2 * side, height: max(0, size.height - y - max(insets.bottom, 16 * unit)))
        case .tabletUp:
            let p = point(60, 600)
            return CGRect(x: p.x, y: p.y, width: 700 * unit, height: max(0, size.height - p.y - 40 * unit))
        default: return journey(small: false)
        }
    }

    /// Une page sans le bloc : il attend juste au-dessus de l'écran.
    var away: CrystalBlock.Place { .init(x: size.width / 2, y: -140 * unit, side: 104 * unit) }

    /// Le cadre d'une page sans bloc.
    func alone(_ centered: Bool) -> CGRect {
        var r = journey(small: true)
        let top = form == .phone ? origin.y + 108 * unit : form == .tabletUp ? point(0, 120).y : r.minY, left = form == .phone || form == .tabletUp ? r.minX : point(centered ? 120 : 52, 0).x
        r.size.height += r.minY - top
        r.size.width = centered && form != .phone ? size.width - 2 * left : r.maxX - left
        r.origin = CGPoint(x: left, y: top)
        return r
    }

    /// Le cadre du texte d'un parcours (maquettes : `.q-col`).
    func journey(small: Bool) -> CGRect {
        let r: (x: CGFloat, y: CGFloat, right: CGFloat, bottom: CGFloat) = switch form {
        case .phone: (22, small ? 212 : 338, 22, 34)
        case .lying: (small ? 236 : 326, 40, 56, 16)
        case .tablet: (small ? 400 : 520, 50, 52, 24)
        case .tabletUp: (80, small ? 360 : 560, 80, 70)
        }
        if form == .phone {
            let x = (size.width - width) / 2 + r.x * unit, y = origin.y + r.y * unit
            return CGRect(x: x, y: y, width: size.width - 2 * x, height: max(0, size.height - y - max(insets.bottom, 16 * unit)))
        }
        let ref: CGSize = switch form { case .lying: CGSize(width: 844, height: 390); case .tablet: CGSize(width: 1180, height: 820); default: CGSize(width: 820, height: 1180) }
        let p = point(r.x, r.y)
        let right = form == .lying ? size.width - max(insets.trailing, 0) - 9 * unit : origin.x + (ref.width - r.right) * unit
        // Jamais plus bas que l'écran, quand le texte agrandi déborde des maquettes.
        return CGRect(x: p.x, y: p.y, width: max(0, right - p.x), height: max(0, min((ref.height - r.bottom - r.y) * unit, size.height - p.y - 8)))
    }
}

extension EnvironmentValues {
    /// La forme de l'écran, pour ce qui change de place entre téléphone et tablette.
    @Entry var touchLayout: TouchLayout?
}

extension DynamicTypeSize {
    /// Combien les lettres de l'app grandissent : la courbe du corps de texte du système.
    var knScale: CGFloat {
        switch self {
        case .xSmall, .small, .medium, .large: 1
        case .xLarge: 1.08
        case .xxLarge: 1.16
        case .xxxLarge: 1.26
        case .accessibility1: 1.45
        case .accessibility2: 1.65
        case .accessibility3: 1.9
        case .accessibility4: 2.15
        case .accessibility5: 2.4
        @unknown default: 1
        }
    }
}
