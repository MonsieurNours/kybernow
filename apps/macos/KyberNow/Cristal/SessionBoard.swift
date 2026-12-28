// La barre et son panneau, posés sur l'image : le panneau se centre sous sa
// commande et reste à douze points des bords. La même mise en place sert à
// l'app et à la vitrine.

import KyberKit
import SwiftUI

enum SessionBoardSpace { static let name = "kn.session" }

/// Où se tient chaque commande de la barre.
struct SessionPartFrames: PreferenceKey {
    static let defaultValue: [SessionBarPart: CGRect] = [:]
    static func reduce(value: inout [SessionBarPart: CGRect], nextValue: () -> [SessionBarPart: CGRect]) { value.merge(nextValue()) { $1 } }
}

extension View {
    func sessionPart(_ part: SessionBarPart) -> some View {
        background(GeometryReader { g in Color.clear.preference(key: SessionPartFrames.self, value: [part: g.frame(in: .named(SessionBoardSpace.name))]) })
    }
}

/// Pose un panneau sous (ou à côté de) sa commande.
struct SessionPanelPlace: Layout {
    /// Le cadre de la commande.
    let from: CGRect
    /// La colonne du bouton flottant, quand c'est elle qui l'ouvre.
    var column: CGRect?
    /// La largeur de la barre. Les maquettes validées comptent la place d'une
    /// commande depuis le milieu de l'image : le panneau s'ouvre une demi-barre
    /// plus à droite qu'elle.
    var bar: CGFloat = 0
    static let margin: CGFloat = 12
    static let top: CGFloat = 66

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize { proposal.replacingUnspecifiedDimensions() }

    func placeSubviews(in b: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        guard let v = subviews.first else { return }
        let size = v.sizeThatFits(.unspecified), m = Self.margin
        func clamp(_ x: CGFloat, _ lo: CGFloat, _ hi: CGFloat) -> CGFloat { min(max(x, lo), max(lo, hi)) }
        var at = CGPoint(x: from.midX + bar / 2 - size.width / 2, y: Self.top)
        if let c = column {
            let free = b.width - c.maxX - 8 - m, right = free >= size.width || free >= c.minX - 8 - m
            at.x = right ? c.maxX + 8 : c.minX - size.width - 8
            at.y = clamp(max(from.minY - 10, c.minY), m, b.height - size.height - m)
        }
        at.x = clamp(at.x, m, b.width - size.width - m)
        v.place(at: CGPoint(x: b.minX + at.x, y: b.minY + at.y), proposal: ProposedViewSize(size))
    }
}

/// Le panneau qu'une commande ouvre.
extension SessionBarPart {
    /// De gauche à droite : passer à un panneau plus loin, ou revenir.
    var rank: Int { [.computer, .state, .picture, .sound, .controls, .share, .end].firstIndex(of: self) ?? 0 }
    var hasPanel: Bool { [.computer, .state, .picture, .sound, .controls, .share, .end].contains(self) }
}
