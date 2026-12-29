// Les comptes et les consoles PlayStation, dans leur feuille d'avant la 0.90 en
// attendant leur dessin. L'ajout d'un ordinateur : Cristal/Parcours.swift.

import KyberKit
import SwiftUI

struct AddConsoleSheet: View {
    @Environment(\.dismiss) private var dismiss
    var body: some View {
        VStack(alignment: .leading, spacing: 22) {
            HStack {
                Text(PSText.tab).font(Theme.display(30)).foregroundStyle(Theme.text)
                Spacer()
                Button { dismiss() } label: { Icon("x", size: 15, bold: true) }.buttonStyle(GhostButton(height: 34)).keyboardShortcut(.cancelAction).accessibilityLabel(StationText.cancel)
            }
            PlayStationTab().frame(minHeight: 320, alignment: .top)
        }
        .padding(.horizontal, 36).padding(.vertical, 32).frame(width: 860)
        .background(Theme.background).preferredColorScheme(.dark)
    }
}

struct LabeledField: View {
    let label: String
    @Binding var text: String
    var prompt = ""
    var mono = false
    var secure = false

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(label).font(Theme.sans(13, .semibold)).foregroundStyle(Theme.text2)
            Group {
                if secure {
                    SecureField(text: $text, prompt: Text(prompt)) { EmptyView() }
                } else {
                    TextField(text: $text, prompt: Text(prompt).foregroundColor(Theme.ghost)) { EmptyView() }
                }
            }
            .textFieldStyle(.plain)
            .font(mono ? Theme.mono(14) : Theme.sans(15))
            .foregroundStyle(Theme.text)
            .padding(.horizontal, 14)
            .frame(height: 46)
            .background(Theme.bar, in: RoundedRectangle(cornerRadius: 11))
            .overlay(RoundedRectangle(cornerRadius: 11).stroke(Theme.line2))
        }
    }
}
