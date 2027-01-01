// Le dessin du menu d'une partie PlayStation, d'avant la 0.90 : il part avec
// l'étape des consoles (docs/refonte-0.90/APPLE-TV.md).

import SwiftUI

extension View {
    /// Une ligne ou une puce du menu : le verre et le focus de la charte, un
    /// grossissement léger (les lignes se touchent presque).
    func menuRow() -> some View { buttonStyle(GlassButton(radius: 20, scale: 1.04)) }
}

/// « Reprendre » : l'aplat Spectre et son pan coupé, allumé quand il a le focus.
struct ResumeTileStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        Styled(configuration: configuration)
    }

    private struct Styled: View {
        let configuration: Configuration
        @Environment(\.isFocused) private var focused

        var body: some View {
            configuration.label
                .foregroundStyle(.white)
                .background(SignalCorner(radius: 22, chamfer: 18).fill(Theme.accentFill))
                .neon(configuration.isPressed ? .flash : focused ? .lit : .off)
                .scaleEffect(focused ? 1.04 : 1)
                .animation(Theme.focus, value: focused)
        }
    }
}
