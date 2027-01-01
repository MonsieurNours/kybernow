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

/// La liste, centrée ; un clic à côté la ferme.
struct ShortcutsOverlay: View {
    let sheet: ShortcutSheet
    let close: () -> Void
    @Environment(\.knPainted) private var painted

    var body: some View {
        GeometryReader { g in
            ZStack {
                Color.clear.contentShape(Rectangle()).onTapGesture(perform: close)
                KNSurface(shown: true, space: "kn.raccourcis", radius: 10, chamfer: SessionDialog.chamfer) { ShortcutBoard(facts: ShortcutBoardFacts(sheet), size: g.size, close: close) }
            }
            .frame(width: g.size.width, height: g.size.height)
        }
        .coordinateSpace(.named("kn.raccourcis"))
        .ignoresSafeArea()
        .transition(painted ? .identity : .opacity)
    }
}

/// « ⌃⌥⌘/ : tous les raccourcis », en bas de l'image : la capsule des avis brefs.
struct ShortcutsReminderToast: View {
    let reminder: ShortcutReminder

    var body: some View {
        // « L1 + R1 + Start + Select : … » : les touches de la manette, dessinées.
        if reminder.icon == .gamepad, let cut = reminder.text.firstIndex(of: ":"), PadCombo.parts(String(reminder.text[..<cut])) != nil {
            SessionNotice(icon: .pad, combo: String(reminder.text[..<cut]).trimmingCharacters(in: .whitespaces), text: String(reminder.text[cut...]))
        } else {
            SessionNotice(icon: reminder.icon == .gamepad ? .pad : .sessionClavier, text: reminder.text)
        }
    }
}
