// Les anciennes pièces des feuilles (titres, champs, avis), encore employées par
// les écrans des consoles PlayStation en attendant leur refonte. L'ajout d'un
// ordinateur, lui, est dans Cristal/TouchJourney.swift.

import KyberKit
import SwiftUI
import UIKit

/// Vrai dans la colonne de détail de l'iPad : titres plus grands, en-têtes
/// avec leur étiquette (sur iPhone, l'étiquette est dans la barre du haut).
private struct AddHostWideKey: EnvironmentKey {
    static let defaultValue = false
}

extension EnvironmentValues {
    var addHostWide: Bool {
        get { self[AddHostWideKey.self] }
        set { self[AddHostWideKey.self] = newValue }
    }
}

/// Simple enfoncement au toucher.
struct AddHostPressStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? 0.97 : 1)
            .animation(.easeOut(duration: 0.15), value: configuration.isPressed)
    }
}

/// En-tête d'un volet : sur iPhone le titre seul (l'étiquette est dans la
/// barre du haut), sur iPad l'étiquette puis le titre.
struct AddHostHeader<Trailing: View>: View {
    let eyebrow: String
    let compactTitle: String
    let wideTitle: String
    @ViewBuilder var trailing: () -> Trailing
    @Environment(\.addHostWide) private var wide

    var body: some View {
        VStack(alignment: .leading, spacing: wide ? 18 : 14) {
            if wide {
                HStack(spacing: 12) {
                    Theme.eyebrow(eyebrow)
                    trailing()
                }
            }
            Text(wide ? wideTitle : compactTitle)
                .font(Theme.display(wide ? 36 : 34, wide ? 640 : 660))
                .tracking(-(wide ? 36 : 34) * 0.03)
                .foregroundStyle(Theme.text)
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityAddTraits(.isHeader)
        }
    }
}

extension AddHostHeader where Trailing == EmptyView {
    init(eyebrow: String, title: String) {
        self.init(eyebrow: eyebrow, compactTitle: title, wideTitle: title) { EmptyView() }
    }

    init(eyebrow: String, compactTitle: String, wideTitle: String) {
        self.init(eyebrow: eyebrow, compactTitle: compactTitle, wideTitle: wideTitle) { EmptyView() }
    }
}

/// Trois points qui patientent (immobiles si « Réduire les animations »).
struct AddHostWaitingDots: View {
    var size: CGFloat = 6
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var on = false

    var body: some View {
        HStack(spacing: -size * 0.8 + size) {
            ForEach(0 ..< 3) { i in
                Circle().fill(Theme.accent).frame(width: size, height: size)
                    .opacity(reduceMotion ? 0.8 : on ? 1 : 0.25)
                    .animation(reduceMotion ? nil : .easeInOut(duration: 0.7).repeatForever().delay(Double(i) * 0.2), value: on)
            }
        }
        .accessibilityHidden(true)
        .onAppear { on = true }
    }
}

/// Encadré d'avertissement (orangé) ou de refus (rouge) : jamais le signal.
struct AddHostNotice: View {
    enum Kind { case warn, danger }
    let kind: Kind
    let text: String

    var body: some View {
        HStack(alignment: .top, spacing: 12) {
            Icon("warning", size: 20).foregroundStyle(kind == .warn ? Theme.warn : Theme.danger)
            Text(text)
                .font(Theme.sans(14)).foregroundStyle(kind == .warn ? Theme.warnText : Theme.dangerText)
                .fixedSize(horizontal: false, vertical: true)
        }
        .padding(.horizontal, 14).padding(.vertical, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(RoundedRectangle(cornerRadius: 14, style: .continuous).fill((kind == .warn ? Theme.warn : Theme.danger).opacity(0.1)))
        .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).strokeBorder((kind == .warn ? Theme.warn : Theme.danger).opacity(0.35)))
    }
}

/// Champ de saisie : étiquette au-dessus, encre, filet allumé au focus.
struct AddHostField: View {
    let label: String
    @Binding var text: String
    var prompt = ""
    var mono = false
    var secure = false
    var keyboard: UIKeyboardType = .default
    var content: UITextContentType?
    var submit: SubmitLabel = .next
    var onSubmit: () -> Void = {}
    @FocusState private var focused: Bool
    @Environment(\.addHostWide) private var wide

    var body: some View {
        VStack(alignment: .leading, spacing: wide ? 8 : 6) {
            Text(label).font(Theme.sans(wide ? 14 : 13)).foregroundStyle(Theme.muted)
            Group {
                if secure {
                    SecureField(text: $text, prompt: Text(prompt).foregroundStyle(Theme.ghost)) { Text(label) }
                } else {
                    TextField(text: $text, prompt: Text(prompt).foregroundStyle(Theme.ghost)) { Text(label) }
                }
            }
            .textContentType(content)
            .keyboardType(keyboard)
            .textInputAutocapitalization(.never)
            .autocorrectionDisabled()
            .submitLabel(submit)
            .onSubmit(onSubmit)
            .focused($focused)
            .font(mono ? Theme.mono(wide ? 16 : 15) : Theme.sans(wide ? 17 : 16))
            .foregroundStyle(Theme.text)
            .tint(Theme.accent)
            .padding(.horizontal, wide ? 18 : 16)
            .frame(height: wide ? 52 : 50)
            .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(Theme.surface))
            .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(focused ? Theme.accent : Theme.line2))
            .background(
                RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .stroke(Theme.accent.opacity(focused ? 0.18 : 0), lineWidth: 3)
                    .padding(-2)
            )
            .contentShape(Rectangle())
            .onTapGesture { focused = true }
            .animation(.easeOut(duration: 0.15), value: focused)
        }
    }
}

/// Le bouton principal, pleine largeur sur iPhone, à sa taille sur iPad.
private struct AddHostPrimary: ViewModifier {
    @Environment(\.addHostWide) private var wide
    @Environment(\.isEnabled) private var enabled

    func body(content: Content) -> some View {
        content
            .buttonStyle(PrimaryButton(height: 54, fontSize: 17))
            .frame(maxWidth: wide ? 360 : .infinity)
            .opacity(enabled ? 1 : 0.45)
            .saturation(enabled ? 1 : 0.6)
    }
}

extension View {
    func addHostPrimary() -> some View { modifier(AddHostPrimary()) }
}
