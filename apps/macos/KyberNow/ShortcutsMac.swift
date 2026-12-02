// La liste des raccourcis sur le Mac (docs/link-ui.md, « Raccourcis ») : le
// panneau centré sur l'image (session, partie PlayStation) ou sur la
// fenêtre des réglages, qui garde le clavier tant qu'il est ouvert ; l'avis
// bref « ⌃⌥⌘/ : tous les raccourcis » en bas de l'image, à l'arrivée de la
// première image. La liste elle-même : ShortcutsList.swift (commune aux
// trois apps), ses règles et ses textes dans le cœur.

import AppKit
import KyberKit
import SwiftUI

extension ImmersiveChoice {
    /// Le réglage tel que le cœur le lit (`fullscreen`, `always`, `never`).
    var shortcutsCode: String { self == .fullScreen ? "fullscreen" : rawValue }
}

extension Shortcuts {
    /// « ⌃⌥⌘/ » : le raccourci de la liste sur ce Mac.
    static var macShortcut: String { texts(.settings(.mac)).shortcut }

    /// « Raccourcis… » : l'entrée des menus du Mac (menu « Session », menu de
    /// l'icône), qui ouvre un panneau.
    static var menuTitle: String { texts(.settings(.mac)).entry + "…" }
}

/// Le clavier pendant que la liste est ouverte : Échap et ⌃⌥⌘/ la ferment ;
/// en session, rien d'autre ne part (les touches sans ⌘ sont avalées, celles
/// avec ⌘ vont aux menus de l'app, jamais à l'ordinateur : l'image n'a plus
/// le clavier).
@MainActor
final class ShortcutsKeyMonitor {
    private var monitor: Any?

    init(swallow: Bool, close: @escaping @MainActor () -> Void) {
        monitor = NSEvent.addLocalMonitorForEvents(matching: [.keyDown]) { event in
            let escape = event.keyCode == 53
            if escape || StreamView.isShortcutsList(event) {
                if !event.isARepeat { MainActor.assumeIsolated { close() } }
                return nil
            }
            if !swallow || event.modifierFlags.contains(.command) { return event }
            return nil
        }
    }

    func stop() {
        if let monitor { NSEvent.removeMonitor(monitor) }
        monitor = nil
    }

    deinit {
        if let monitor { NSEvent.removeMonitor(monitor) }
    }
}

/// Le panneau sur un voile : centré, deux colonnes quand la place le permet ;
/// un clic à côté le ferme.
struct ShortcutsOverlay: View {
    let sheet: ShortcutSheet
    var shortcut = Shortcuts.macShortcut
    let close: () -> Void

    var body: some View {
        GeometryReader { g in
            let two = g.size.width >= 1000
            ZStack {
                Color.black.opacity(0.45)
                    .contentShape(Rectangle())
                    .onTapGesture(perform: close)
                ShortcutsPanel(sheet: sheet, shortcut: shortcut, style: .mac, columns: two ? 2 : 1, close: close)
                    .frame(width: min(two ? 940 : 540, g.size.width - 32))
                    .frame(maxHeight: max(120, g.size.height - 64))
            }
            .frame(width: g.size.width, height: g.size.height)
        }
        .transition(.opacity)
    }
}

/// « ⌃⌥⌘/ : tous les raccourcis », en bas de l'image : la capsule des avis brefs.
struct ShortcutsReminderToast: View {
    let reminder: ShortcutReminder

    var body: some View {
        HStack(spacing: 10) {
            Icon(reminder.icon == .gamepad ? "game-controller" : "keyboard", size: 14, bold: true)
                .foregroundStyle(Theme.accent)
            Text(verbatim: reminder.text)
        }
        .font(Theme.sans(12.5))
        .foregroundStyle(Theme.text2)
        .padding(.horizontal, 14)
        .toastFrame()
        .accessibilityElement(children: .combine)
    }
}
