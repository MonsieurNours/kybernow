// Ce que les vues communes aux apps Apple attendent encore du thème d'avant
// (ShortcutsList.swift, ThemeTokens.swift), à l'échelle du téléviseur. Le dessin de
// la 0.90 est dans `Cristal`.

import KyberKit
import SwiftUI

extension Theme {

    /// Étiquette en capitales (« VOS ORDINATEURS »).
    static func eyebrow(_ text: String, color: Color = muted) -> some View {
        Text(text.uppercased())
            .font(mono(16, .medium))
            .tracking(1.3)
            .foregroundStyle(color)
    }
}

/// La taille des icônes sur cet appareil (`Icon`, ThemeTokens.swift).
extension Icon {
    static let defaultSize: CGFloat = 28
}
