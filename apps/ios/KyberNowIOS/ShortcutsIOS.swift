// La liste des raccourcis sur l'iPhone et l'iPad (docs/link-ui.md,
// « Raccourcis ») : un panneau centré sur l'image sur l'iPad (deux colonnes
// quand la place le permet, un toucher à côté le ferme), une feuille de la
// hauteur de l'écran sur l'iPhone ; et l'avis bref de l'arrivée de la
// première image, en bas. La liste elle-même : ShortcutsList.swift (commune
// aux trois apps), ses règles et ses textes dans le cœur.

import KyberKit
import SwiftUI

/// iPad : le panneau sur un voile, centré.
struct ShortcutsPadOverlay: View {
    let sheet: ShortcutSheet
    /// « ⌃⌥⌘/ » avec un clavier branché, sinon rien.
    var shortcut = ""
    let close: () -> Void

    var body: some View {
        GeometryReader { g in
            let two = g.size.width >= 900
            ZStack {
                Color.black.opacity(0.45)
                    .contentShape(Rectangle())
                    .onTapGesture(perform: close)
                    .accessibilityHidden(true)
                ShortcutsPanel(sheet: sheet, shortcut: shortcut, style: .pad, columns: two ? 2 : 1, close: close)
                    .frame(width: min(two ? 900 : 540, g.size.width - 32))
                    .frame(maxHeight: max(160, g.size.height - 48))
            }
            .frame(width: g.size.width, height: g.size.height)
        }
        .ignoresSafeArea()
        .transition(.opacity)
    }
}

/// iPhone : la feuille, de la hauteur de l'écran ; la liste défile.
struct ShortcutsPhoneSheet: View {
    let sheet: ShortcutSheet
    let close: () -> Void

    var body: some View {
        ShortcutsPanel(sheet: sheet, style: .phone, framed: false, close: close)
            .frame(maxHeight: .infinity, alignment: .top)
            .presentationDetents([.large])
            .presentationBackground(Theme.bar)
    }
}

/// « ⌃⌥⌘/ : tous les raccourcis » : la capsule des avis brefs, en bas de l'image.
struct ShortcutsReminderCapsule: View {
    let reminder: ShortcutReminder

    var body: some View {
        StateCapsule(icon: reminder.icon == .gamepad ? "game-controller" : "keyboard", tint: Theme.accent,
                     title: reminder.text, detail: nil) { EmptyView() }
            .accessibilityElement(children: .combine)
    }
}
