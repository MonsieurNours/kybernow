// Le menu de session d'un téléviseur (docs/link-ui.md, « Menu de session de
// l'Apple TV ») : à gauche « Reprendre » et de quoi partir, à droite des
// rubriques en colonnes, une ligne par action. Commun à une session
// d'ordinateur (SessionMenu) et à une partie de console (PlayStationScreens).
//
// Les lignes s'empilent, elles ne se partagent pas une largeur : une action de
// plus ne rétrécit plus les autres (avant, douze tuiles sur une rangée
// débordaient de l'écran et coupaient leurs textes).

import KyberKit
import SwiftUI

enum MenuLayout {
    static let width: CGFloat = 1920 - 192
    /// Colonne de gauche : « Reprendre », « Se déconnecter ».
    static let leaveWidth: CGFloat = 372
    static let columnGap: CGFloat = 32
    /// Trois rubriques au plus, toujours de la même largeur.
    static let columnWidth: CGFloat = (width - leaveWidth - 3 * columnGap) / 3
    static let rowHeight: CGFloat = 94
    static let rowGap: CGFloat = 12
    static let headerHeight: CGFloat = 24
    static let headerGap: CGFloat = 14
    /// Quatre lignes : la rubrique la plus longue.
    static let rows = 4
    static let columnHeight: CGFloat = headerHeight + headerGap + CGFloat(rows) * rowHeight + CGFloat(rows - 1) * rowGap
    static let bottom: CGFloat = 60
}

/// Une rubrique : son titre, ses lignes. La croix y entre et en sort par le côté.
struct MenuGroup<Rows: View>: View {
    let title: String
    @ViewBuilder let rows: Rows

    var body: some View {
        VStack(alignment: .leading, spacing: MenuLayout.rowGap) {
            Theme.eyebrow(title)
                .frame(height: MenuLayout.headerHeight)
                .padding(.bottom, MenuLayout.headerGap - MenuLayout.rowGap)
            rows
            Spacer(minLength: 0)
        }
        .frame(width: MenuLayout.columnWidth, height: MenuLayout.columnHeight, alignment: .topLeading)
        .focusSection()
    }
}

/// Une ligne du menu : l'icône, le titre sur une ligne, l'état dessous (deux
/// lignes au plus), et l'interrupteur de ce qui s'allume et s'éteint.
struct MenuRowLabel<Mark: View>: View {
    let title: String
    let detail: String
    var titleColor: Color = Theme.text
    var detailColor: Color = Theme.muted
    /// Un temps qui court (« 02:14 ») : chiffres de même largeur.
    var mono = false
    var toggle: Bool?
    @ViewBuilder let mark: Mark

    var body: some View {
        HStack(spacing: 18) {
            mark.frame(width: 36, height: 36)
            VStack(alignment: .leading, spacing: 3) {
                Text(verbatim: title).font(Theme.sans(24, .semibold)).foregroundStyle(titleColor)
                    .lineLimit(1).minimumScaleFactor(0.75)
                if !detail.isEmpty {
                    Text(verbatim: detail).font(mono ? Theme.mono(17) : Theme.sans(17)).foregroundStyle(detailColor)
                        .lineLimit(2).minimumScaleFactor(0.85)
                }
            }
            .multilineTextAlignment(.leading)
            Spacer(minLength: 0)
            if let toggle { Toggle2(on: toggle) }
        }
        .padding(.leading, 22).padding(.trailing, 18)
        .frame(maxWidth: .infinity, alignment: .leading)
        .frame(height: MenuLayout.rowHeight)
        .contentShape(Rectangle())
    }
}

extension MenuRowLabel where Mark == MenuRowIcon {
    init(icon: String, iconColor: Color = Theme.accent, title: String, detail: String,
         titleColor: Color = Theme.text, detailColor: Color = Theme.muted, toggle: Bool? = nil) {
        self.init(title: title, detail: detail, titleColor: titleColor, detailColor: detailColor, toggle: toggle) {
            MenuRowIcon(name: icon, color: iconColor)
        }
    }
}

struct MenuRowIcon: View {
    let name: String
    let color: Color

    var body: some View {
        Icon(name, size: 34).foregroundStyle(color)
    }
}

/// « Reprendre » : la seule tuile, sur la hauteur que laissent les lignes de
/// départ ; quand elles en laissent peu (un ami : « Raccourcis », « Se
/// déconnecter », « Rendre l'ordinateur »), sur une ligne, sans sous-titre.
struct MenuResumeLabel: View {
    var body: some View {
        ViewThatFits(in: .vertical) {
            VStack(alignment: .leading) {
                Icon("play", size: 48, bold: true)
                Spacer(minLength: 12)
                VStack(alignment: .leading, spacing: 6) {
                    title
                    Text("La manette repart vers le jeu").font(Theme.sans(20)).foregroundStyle(.white.opacity(0.8)).lineLimit(2)
                }
            }
            .padding(30)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
            HStack(spacing: 18) {
                Icon("play", size: 36, bold: true)
                title
            }
            .padding(.horizontal, 26)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
        }
    }

    private var title: some View {
        Text("Reprendre").font(Theme.sans(36, .bold)).lineLimit(1).minimumScaleFactor(0.8)
    }
}

/// Ce que la session propose de régler (PyroWave en Wi-Fi, « Refaire le
/// test », « Remettre 2560 × 1440 ») : une puce au-dessus des rubriques, là
/// seulement quand il y a lieu.
struct MenuAlertLabel: View {
    let icon: String
    let color: Color
    let title: String
    var action: String?

    var body: some View {
        HStack(spacing: 14) {
            Icon(icon, size: 28).foregroundStyle(color)
            Text(verbatim: title).foregroundStyle(Theme.text2)
            if let action {
                Text(verbatim: action).fontWeight(.semibold).foregroundStyle(Theme.text)
            }
        }
        .font(Theme.sans(21))
        .lineLimit(1)
        .padding(.horizontal, 24)
        .frame(height: 64)
    }
}

/// L'ossature : la colonne de gauche, les rubriques, l'aide en bas.
struct MenuFrame<Alerts: View, Leave: View, Groups: View, Help: View>: View {
    @ViewBuilder let alerts: Alerts
    @ViewBuilder let leave: Leave
    @ViewBuilder let groups: Groups
    @ViewBuilder let help: Help

    var body: some View {
        VStack(alignment: .leading, spacing: 22) {
            // Sur toute la largeur : monter depuis n'importe quelle rubrique y mène.
            HStack(spacing: 16) {
                alerts
                Spacer(minLength: 0)
            }
            .focusSection()
            HStack(alignment: .bottom, spacing: MenuLayout.columnGap) {
                VStack(spacing: MenuLayout.rowGap) { leave }
                    .frame(width: MenuLayout.leaveWidth,
                           height: MenuLayout.columnHeight - MenuLayout.headerHeight - MenuLayout.headerGap)
                    .focusSection()
                groups
                Spacer(minLength: 0)
            }
            HStack(spacing: 12) { help }
                .font(Theme.sans(19))
                .foregroundStyle(Theme.muted)
                .lineLimit(1)
                .frame(height: 28)
        }
        .frame(width: MenuLayout.width, alignment: .leading)
        .padding(.leading, 96).padding(.bottom, MenuLayout.bottom)
        .frame(width: 1920, height: 1080, alignment: .bottomLeading)
    }
}
