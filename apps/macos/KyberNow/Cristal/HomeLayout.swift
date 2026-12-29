// Où se tient chaque chose sur l'accueil et pendant la connexion. Les maquettes
// sont dessinées sur 1280 × 800 : une fenêtre plus grande grandit tout ensemble
// (`unit`), et ce qui reste de place se partage autour du bloc et de son texte ;
// l'en-tête et la rangée du bas restent contre leurs bords.

import SwiftUI

struct HomeLayout: Equatable {
    /// `small` : un parcours dont la colonne est large ; `first` : le tout premier écran.
    enum Kind { case withTitles, alone, journey, small, first, lend, console }

    static let reference = CGSize(width: 1280, height: 800)
    static let minimum = CGSize(width: 1100, height: 690)

    let size: CGSize
    let kind: Kind

    /// Combien de points réels vaut un point des maquettes.
    var unit: CGFloat {
        guard size.width > 0, size.height > 0 else { return 1 }
        return min(1.6, max(0.8, min(size.width / Self.reference.width, size.height / Self.reference.height)))
    }

    /// Le coin haut gauche des 1280 × 800 dans la fenêtre.
    var origin: CGPoint {
        CGPoint(x: ((size.width - Self.reference.width * unit) / 2).rounded(),
                y: ((size.height - Self.reference.height * unit) / 2).rounded())
    }

    func point(_ x: CGFloat, _ y: CGFloat) -> CGPoint { CGPoint(x: origin.x + x * unit, y: origin.y + y * unit) }

    /// Centre et côté du bloc, des maquettes à la fenêtre.
    private static func block(_ kind: Kind) -> (x: CGFloat, y: CGFloat, side: CGFloat) {
        switch kind {
        case .withTitles: (232, 250, 318)
        case .alone: (296, 334, 430)
        case .journey, .first: (296, 404, 400)
        case .small: (232, 404, 300)
        case .lend: (296, 330, 420)
        case .console: (300, 340, 430)
        }
    }

    var block: CrystalBlock.Place {
        let b = Self.block(kind), p = point(b.x, b.y)
        return .init(x: p.x, y: p.y, side: b.side * unit)
    }

    /// Une console : une stèle, debout ; son côté est sa hauteur.
    var stele: CrystalBlock.Place {
        let p = point(300, 340)
        return .init(x: p.x, y: p.y, side: 430 * unit)
    }

    /// Le coin haut gauche et la largeur de la colonne de texte.
    var column: (x: CGFloat, y: CGFloat, width: CGFloat) {
        switch kind {
        case .withTitles: (474, 104, 760)
        case .alone: (590, 176, 640)
        case .journey: (566, 64, 650)
        case .small: (440, 64, 776)
        case .first: (606, 64, 610)
        case .lend: (566, 196, 658)
        case .console: (536, 186, 704)
        }
    }

    /// Le haut de la colonne pendant la connexion.
    var steps: CGFloat { kind == .withTitles ? 132 : kind == .console ? 206 : 214 }
    /// Et quand la session est finie ; sans les titres, le nom est plus grand.
    var end: CGFloat { kind == .withTitles ? 190 : 176 }
    var endTitle: CGFloat { kind == .withTitles ? 58 : 64 }
}
