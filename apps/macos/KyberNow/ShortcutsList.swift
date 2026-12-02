// La liste des raccourcis (docs/link-ui.md, « Raccourcis »), dessinée de la
// même façon par le Mac, l'iPhone, l'iPad et l'Apple TV : les rubriques du
// cœur (`Shortcuts.sheet`, KyberKit), chaque ligne avec ses touches à gauche
// dans une étiquette de touche, ce qu'elles font à droite et, en petit
// dessous, quand ça marche. Chaque app la pose dans son cadre : panneau
// centré sur l'image (Mac, iPad), feuille (iPhone), écran entier à la
// télécommande (Apple TV, ShortcutsScreenTV). Compilé par les trois apps
// (apps/ios/project.yml et apps/tvos/project.yml le reprennent).

import KyberKit
import SwiftUI

/// Les tailles de la liste sur cet appareil.
struct ShortcutsStyle {
    var keys: CGFloat
    var action: CGFloat
    var when: CGFloat
    var note: CGFloat
    /// La colonne des touches (une étiquette plus longue passe à la ligne).
    var keyWidth: CGFloat
    var rowGap: CGFloat
    var sectionGap: CGFloat
    var columnGap: CGFloat
    /// Écran étroit (iPhone) : les touches au-dessus de ce qu'elles font.
    var stacked = false

    static let mac = ShortcutsStyle(keys: 11.5, action: 13, when: 11, note: 12, keyWidth: 200, rowGap: 10, sectionGap: 22, columnGap: 36)
    static let pad = ShortcutsStyle(keys: 13, action: 15, when: 12.5, note: 13.5, keyWidth: 210, rowGap: 12, sectionGap: 26, columnGap: 36)
    static let phone = ShortcutsStyle(keys: 13, action: 15, when: 12.5, note: 13.5, keyWidth: .infinity, rowGap: 14, sectionGap: 26, columnGap: 0, stacked: true)
    static let tv = ShortcutsStyle(keys: 22, action: 26, when: 20, note: 22, keyWidth: 520, rowGap: 6, sectionGap: 48, columnGap: 0)
}

/// Les touches d'une ligne, dans une étiquette de touche.
struct ShortcutKeys: View {
    let keys: String
    var size: CGFloat = 11.5

    var body: some View {
        Text(verbatim: keys)
            .font(Theme.mono(size))
            .foregroundStyle(Theme.text)
            .multilineTextAlignment(.leading)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.horizontal, size * 0.6).padding(.vertical, size * 0.2)
            .background(Color.white.opacity(0.08), in: RoundedRectangle(cornerRadius: size * 0.45, style: .continuous))
    }
}

/// Une ligne : les touches, ce qu'elles font, quand ça marche.
struct ShortcutRowView: View {
    let row: ShortcutSheet.Row
    let style: ShortcutsStyle

    var body: some View {
        if style.stacked {
            VStack(alignment: .leading, spacing: 5) {
                ShortcutKeys(keys: row.keys, size: style.keys)
                action
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        } else {
            HStack(alignment: .firstTextBaseline, spacing: style.keys) {
                ShortcutKeys(keys: row.keys, size: style.keys)
                    .frame(width: style.keyWidth, alignment: .leading)
                action
                Spacer(minLength: 0)
            }
        }
    }

    private var action: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(verbatim: row.action)
                .font(Theme.sans(style.action))
                .foregroundStyle(Theme.text)
            if let when = row.when {
                Text(verbatim: when)
                    .font(Theme.sans(style.when))
                    .foregroundStyle(Theme.muted)
            }
        }
        .multilineTextAlignment(.leading)
        .fixedSize(horizontal: false, vertical: true)
        .accessibilityElement(children: .combine)
    }
}

/// Une rubrique : son titre, son en-tête, ses lignes.
struct ShortcutSectionView: View {
    let section: ShortcutSheet.Section
    let style: ShortcutsStyle

    var body: some View {
        VStack(alignment: .leading, spacing: style.rowGap) {
            Theme.eyebrow(section.title)
                .accessibilityAddTraits(.isHeader)
            if let note = section.note {
                Text(verbatim: note)
                    .font(Theme.sans(style.note))
                    .foregroundStyle(Theme.text2)
                    .fixedSize(horizontal: false, vertical: true)
            }
            ForEach(Array(section.rows.enumerated()), id: \.offset) { _, row in
                ShortcutRowView(row: row, style: style)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// Les rubriques, en une colonne ou deux (les rubriques réparties pour que
/// les deux colonnes aient à peu près autant de lignes, dans l'ordre).
struct ShortcutsSections: View {
    let sheet: ShortcutSheet
    let style: ShortcutsStyle
    var columns = 1

    var body: some View {
        let split = columns > 1 && sheet.sections.count > 1 ? Self.split(sheet.sections) : nil
        if let split {
            HStack(alignment: .top, spacing: style.columnGap) {
                column(split.0)
                column(split.1)
            }
        } else {
            column(sheet.sections)
        }
    }

    private func column(_ sections: [ShortcutSheet.Section]) -> some View {
        VStack(alignment: .leading, spacing: style.sectionGap) {
            ForEach(sections) { ShortcutSectionView(section: $0, style: style) }
        }
        .frame(maxWidth: .infinity, alignment: .topLeading)
    }

    /// Le point de coupe qui équilibre le mieux les deux colonnes.
    static func split(_ sections: [ShortcutSheet.Section]) -> ([ShortcutSheet.Section], [ShortcutSheet.Section]) {
        let weight = sections.map { $0.rows.count + 2 }
        let total = weight.reduce(0, +)
        var best = 1, bestGap = Int.max, left = 0
        for i in 1..<sections.count {
            left += weight[i - 1]
            let gap = abs(total - 2 * left)
            if gap < bestGap { best = i; bestGap = gap }
        }
        return (Array(sections[..<best]), Array(sections[best...]))
    }
}

#if !os(tvOS)
/// Le panneau de la liste (Mac, iPad ; iPhone dans une feuille) : le titre,
/// le raccourci qui la ferme, la croix « Fermer les raccourcis », puis les
/// rubriques. Il prend la hauteur de son contenu, bornée par la place, puis
/// défile ; sa croix reste à l'écran.
struct ShortcutsPanel: View {
    let sheet: ShortcutSheet
    /// « ⌃⌥⌘/ », à côté de la croix ; vide sans clavier.
    var shortcut = ""
    var style = ShortcutsStyle.mac
    var columns = 1
    /// Le cadre du panneau (fond, bord) ; l'iPhone a déjà celui de sa feuille.
    var framed = true
    let close: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: style.sectionGap * 0.8) {
            header
            ViewThatFits(in: .vertical) {
                sections
                ScrollView(.vertical, showsIndicators: true) { sections }
            }
        }
        .padding(style.stacked ? 20 : 22)
        .background {
            if framed {
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .fill(Theme.background.opacity(0.96))
                    .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).strokeBorder(Color.white.opacity(0.09)))
            }
        }
        .environment(\.colorScheme, .dark)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: sheet.title))
    }

    private var sections: some View {
        ShortcutsSections(sheet: sheet, style: style, columns: columns)
            .fixedSize(horizontal: false, vertical: true)
    }

    private var header: some View {
        HStack(alignment: .center, spacing: 12) {
            Text(verbatim: sheet.title)
                .font(Theme.sans(style.action * 1.45, .semibold))
                .foregroundStyle(Theme.text)
                .lineLimit(1)
                .minimumScaleFactor(0.8)
            Spacer(minLength: 0)
            if !shortcut.isEmpty { ShortcutKeys(keys: shortcut, size: style.keys).opacity(0.8) }
            Button(action: close) {
                Icon("x", size: style.stacked ? 16 : 13, bold: true)
                    .foregroundStyle(Theme.text2)
                    .frame(width: style.stacked ? 44 : 30, height: style.stacked ? 44 : 30)
                    .background(Color.white.opacity(0.07), in: Circle())
                    .contentShape(Circle())
            }
            .buttonStyle(.plain)
            #if os(macOS)
            .help(shortcut.isEmpty ? sheet.close : "\(sheet.close) (\(shortcut))")
            #else
            // Échap d'un clavier branché (hors session : en session, l'app l'a déjà).
            .keyboardShortcut(.cancelAction)
            #endif
            .accessibilityLabel(Text(verbatim: sheet.close))
        }
    }
}
#endif
