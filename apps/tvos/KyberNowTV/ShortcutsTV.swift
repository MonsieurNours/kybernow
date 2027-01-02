// La liste des raccourcis, ouverte des réglages de l'app (docs/link-ui.md,
// « Raccourcis ») : la même fenêtre qu'en session. Retour la ferme. Ses lignes :
// ShortcutsList.swift ; ses règles et ses textes, dans le cœur.

import KyberKit
import SwiftUI

struct ShortcutsScreenTV: View {
    let sheet: ShortcutSheet
    let close: () -> Void
    @Environment(\.dynamicTypeSize) private var type

    var body: some View {
        let scale = type.tvScale
        ZStack {
            KN.color(0x05070A)
            ShortcutBoard(facts: ShortcutBoardFacts(sheet), size: CGSize(width: 1920, height: 1080), close: close)
        }
        .frame(width: 1920, height: 1080)
        .ignoresSafeArea()
        .environment(\.kn, KNPalette(dark: true, tint: .spectre))
        .environment(\.knUnit, 26 / 15 * scale)
        .environment(\.sessionSizes, .tele(scale))
        .environment(\.sessionFlat, true)
        .environment(\.colorScheme, .dark)
        .onExitCommand(perform: close)
    }
}
