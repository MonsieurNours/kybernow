// Les couleurs de la 0.90 dans une vue : le thème, la teinte de l'ordinateur,
// et les variantes posées sur son image (docs/link-ui.md, « Matière »).
// Une vue ne lit que `\.kn` : ni valeur en dur, ni couleur du système.
//
// Ce dossier sert au Mac, à l'iPhone, à l'iPad et à l'Apple TV : rien de
// propre à une plateforme sans `#if`.

import SwiftUI

struct KNPalette: Equatable {
    let dark: Bool
    let tint: KN.Tint
    /// Posé sur la dernière image de l'ordinateur : traits et textes discrets plus francs.
    var overPicture = false
    /// « Augmenter le contraste », dans les réglages du système : ce qui est discret l'est moins.
    var strong = KNPalette.increased

    static var increased: Bool {
        #if os(macOS)
        NSWorkspace.shared.accessibilityDisplayShouldIncreaseContrast
        #else
        UIAccessibility.isDarkerSystemColorsEnabled
        #endif
    }

    private func pick(_ s: KN.Shade) -> Color { s.fixed(dark: dark) }

    // Fonds
    var background: Color { pick(KN.Colors.background) }
    var band: Color { pick(KN.Colors.band) }
    var surface: Color { pick(KN.Colors.surface) }
    var relief: Color { pick(KN.Colors.relief) }
    var choiceActive: Color { pick(KN.Colors.choiceActive) }
    // Traits
    var line: Color { strong ? lineStrong : overPicture ? (dark ? KN.color(0xE3EDF0, 0.16) : KN.color(0x0B1117, 0.16)) : pick(KN.Colors.line) }
    var lineStrong: Color { strong ? text.opacity(0.62) : overPicture ? (dark ? KN.color(0xE3EDF0, 0.30) : KN.color(0x0B1117, 0.26)) : pick(KN.Colors.lineStrong) }
    // Textes
    var text: Color { pick(KN.Colors.text) }
    var textSecond: Color { strong ? text : pick(KN.Colors.textSecond) }
    var muted: Color { strong ? pick(KN.Colors.textSecond) : overPicture ? KN.color(dark ? 0xC2CED3 : 0x3E4B55) : pick(KN.Colors.muted) }
    var faint: Color { strong ? pick(KN.Colors.muted) : pick(KN.Colors.faint) }
    // États
    var ok: Color { pick(KN.Colors.ok) }
    var warn: Color { pick(KN.Colors.warn) }
    var bad: Color { pick(KN.Colors.bad) }
    var plaster: Color { pick(KN.Colors.plaster) }
    // Teinte
    var accent: Color { pick(tint.accent) }
    var fill: Color { pick(tint.fill) }
    var fillHover: Color { pick(tint.fillHover) }
    var fillPress: Color { Self.mix(tint.fill.hex(dark: dark), 0x000000, KN.Mix.fillPress) }
    var onFill: Color { pick(tint.onFill) }
    var sheath: Color { pick(tint.sheath) }
    var beam: Color { pick(tint.beam) }

    /// L'ombre des textes posés sur l'image, en sombre seulement (flou CSS de 14 : rayon de 7).
    var textShadow: (color: Color, radius: CGFloat, y: CGFloat)? {
        overPicture && dark ? (KN.color(0x05070A, 0.45), 7, 1) : nil
    }

    /// `color-mix(in srgb, a part, b)`.
    static func mix(_ a: UInt32, _ b: UInt32, _ part: CGFloat) -> Color {
        func c(_ s: UInt32) -> Double {
            Double(a >> s & 0xFF) / 255 * part + Double(b >> s & 0xFF) / 255 * (1 - part)
        }
        return Color(.sRGB, red: c(16), green: c(8), blue: c(0), opacity: 1)
    }

    func with(tint: KN.Tint) -> KNPalette { KNPalette(dark: dark, tint: tint, overPicture: overPicture) }
    /// Une surface (menu, dialogue) posée par-dessus l'image : les couleurs d'origine reviennent.
    var solid: KNPalette { KNPalette(dark: dark, tint: tint) }
}

private struct KNPaletteKey: EnvironmentKey {
    static let defaultValue = KNPalette(dark: true, tint: .spectre)
}

/// L'unité de l'écran : combien de points réels vaut un point des maquettes.
/// Une fenêtre plus grande ou un texte agrandi par la personne grandissent
/// tout ensemble, comme un zoom, et les lettres restent nettes. 1 d'office.
private struct KNUnitKey: EnvironmentKey {
    static let defaultValue: CGFloat = 1
}

/// L'instant figé d'une animation, en millisecondes : vitrine seulement (tests/maquettes).
private struct KNFrozenKey: EnvironmentKey {
    static let defaultValue: Double? = nil
}

/// Rien ne se redessine à la cadence de l'écran : les gestes deviennent des fondus, comme en
/// mouvement réduit. Sur Mac, ce qui se pose par-dessus la vidéo d'une session.
private struct KNCalmKey: EnvironmentKey {
    static let defaultValue = false
}

/// Dessiné par la passe de la vidéo : elle fait aussi le geste, la vue paraît et part d'un coup.
private struct KNPaintedKey: EnvironmentKey {
    static let defaultValue = false
}

/// Au-dessus de la vidéo, sur un écran qu'une vue changeante peut bloquer : rien ne change tout seul
/// (docs/surimpressions-mac.md). Ce qui suit un clic change encore.
private struct KNStillKey: EnvironmentKey {
    static let defaultValue = false
}

extension EnvironmentValues {
    var knStill: Bool {
        get { self[KNStillKey.self] }
        set { self[KNStillKey.self] = newValue }
    }
    /// L'intervalle d'un compte à rebours : une seconde, ou figé.
    var knSecond: Double { knStill ? 86400 : 1 }
    var knPainted: Bool {
        get { self[KNPaintedKey.self] }
        set { self[KNPaintedKey.self] = newValue }
    }
    var knCalm: Bool {
        get { self[KNCalmKey.self] }
        set { self[KNCalmKey.self] = newValue }
    }
    var kn: KNPalette {
        get { self[KNPaletteKey.self] }
        set { self[KNPaletteKey.self] = newValue }
    }
    var knUnit: CGFloat {
        get { self[KNUnitKey.self] }
        set { self[KNUnitKey.self] = newValue }
    }
    var knFrozen: Double? {
        get { self[KNFrozenKey.self] }
        set { self[KNFrozenKey.self] = newValue }
    }
}

/// Clair, sombre, ou comme le système : le choix de l'app (« Apparence »).
enum KNAppearance: String, CaseIterable, Codable {
    case system, light, dark
    var scheme: ColorScheme? { self == .system ? nil : self == .dark ? .dark : .light }
}

/// Pose la palette pour ce qui suit, d'après le thème de la vue.
struct KNThemed: ViewModifier {
    var tint: KN.Tint
    var overPicture = false
    /// Session et télé : toujours sombre.
    var alwaysDark = false
    @Environment(\.colorScheme) private var scheme
    @Environment(\.colorSchemeContrast) private var contrast

    func body(content: Content) -> some View {
        content.environment(\.kn, KNPalette(dark: alwaysDark || scheme == .dark, tint: tint, overPicture: overPicture, strong: contrast == .increased || KNPalette.increased))
    }
}

extension View {
    func knTheme(_ tint: KN.Tint, overPicture: Bool = false, alwaysDark: Bool = false) -> some View {
        modifier(KNThemed(tint: tint, overPicture: overPicture, alwaysDark: alwaysDark))
    }
}
