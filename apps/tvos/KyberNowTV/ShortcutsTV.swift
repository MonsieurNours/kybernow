// La liste des raccourcis sur l'Apple TV (docs/link-ui.md, « Raccourcis ») :
// l'écran entier, une ligne par raccourci, le focus de ligne en ligne (la
// liste défile avec lui) ; Retour (télécommande, B de la manette) la ferme.
// Ouverte depuis le menu de session (ligne « Raccourcis »), celui d'une
// partie PlayStation, ou les Réglages de l'app (« Voir les raccourcis »).
// Ses lignes : ShortcutsList.swift (commune aux trois apps), ses règles et ses
// textes dans le cœur. Et l'avis bref de l'arrivée de la première image.

import KyberKit
import SwiftUI

struct ShortcutsScreenTV: View {
    let sheet: ShortcutSheet
    let close: () -> Void

    var body: some View {
        ZStack(alignment: .topLeading) {
            Theme.background.opacity(0.97)
            ScrollView(.vertical, showsIndicators: false) {
                VStack(alignment: .leading, spacing: 10) {
                    Text(verbatim: sheet.title)
                        .font(Theme.display(64, 660)).tracking(-64 * 0.035)
                        .foregroundStyle(Theme.text)
                        .padding(.bottom, 8)
                    ForEach(sheet.sections) { section in
                        VStack(alignment: .leading, spacing: ShortcutsStyle.tv.rowGap) {
                            Theme.eyebrow(section.title)
                                .padding(.leading, 24)
                                .accessibilityAddTraits(.isHeader)
                            if let note = section.note {
                                Text(verbatim: note)
                                    .font(Theme.sans(ShortcutsStyle.tv.note)).foregroundStyle(Theme.text2)
                                    .fixedSize(horizontal: false, vertical: true)
                                    .padding(.leading, 24).padding(.bottom, 4)
                            }
                            ForEach(Array(section.rows.enumerated()), id: \.offset) { _, row in
                                ShortcutRowTV(row: row)
                            }
                        }
                        .padding(.top, 30)
                        .focusSection()
                    }
                }
                .frame(width: 1920 - 2 * 160, alignment: .leading)
                .padding(.leading, 160 - 24).padding(.top, 72).padding(.bottom, 140)
            }
            // En bas : comment fermer.
            HStack(spacing: 12) {
                Glyph(kind: .remote, role: .back, size: 28)
                Text(verbatim: sheet.close)
            }
            .font(Theme.sans(19))
            .foregroundStyle(Theme.muted)
            .padding(.horizontal, 26)
            .frame(height: 56)
            .glass(28, tint: 0.6)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
            .padding(.bottom, 40)
            .accessibilityHidden(true)
        }
        .frame(width: 1920, height: 1080)
        .ignoresSafeArea()
        .onExitCommand(perform: close)
    }
}

/// Une ligne : prise par le focus (la liste défile de ligne en ligne).
private struct ShortcutRowTV: View {
    let row: ShortcutSheet.Row
    @FocusState private var focused: Bool

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 18, style: .continuous)
        ShortcutRowView(row: row, style: .tv)
            .padding(.horizontal, 24).padding(.vertical, 14)
            .background(shape.fill(Color.white.opacity(focused ? 0.1 : 0)))
            .overlay(shape.strokeBorder(focused ? Theme.neonCore.opacity(0.92) : .clear, lineWidth: 2.5))
            .shadow(color: Theme.accentFill.opacity(focused ? 0.45 : 0), radius: 22)
            .scaleEffect(focused ? 1.015 : 1, anchor: .leading)
            .animation(Theme.focus, value: focused)
            .focusable()
            .focused($focused)
            .accessibilityElement(children: .combine)
    }
}

/// L'avis bref en bas de l'image : « Retour : menu et raccourcis », ou la
/// combinaison de la manette ; une capsule des rappels (`MenuHint`).
struct ShortcutsReminderTV: View {
    let reminder: ShortcutReminder

    var body: some View {
        switch reminder.icon {
        case .remote: MenuHint(text: reminder.text)
        case .gamepad: MenuHint(text: reminder.text, icon: "game-controller")
        case .keyboard: MenuHint(text: reminder.text, icon: "keyboard")
        }
    }
}
