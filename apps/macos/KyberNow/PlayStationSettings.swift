// La touche ou le bouton de la souris qu'on choisit pour une action de la
// manette, dans les réglages d'une console (Cristal/ConsoleReglages.swift).

import AppKit
import KyberKit
import SwiftUI

/// Attend la touche ou le bouton de la souris d'une action : Échap annule,
/// Effacement retire la touche qu'on changeait ; le reste est pris (sans
/// atteindre l'app, pas même le raccourci « Retour »).
@MainActor
final class KeyCatcher: ObservableObject {
    struct Wait: Equatable {
        var action: String
        /// La touche qu'on change (nil : une de plus).
        var replacing: PSInput?
    }

    enum Outcome {
        case input(PSInput)
        case remove
        case cancel
    }

    @Published private(set) var waiting: Wait?
    private var monitor: Any?
    private var done: ((Wait, Outcome) -> Void)?

    func start(_ wait: Wait, done: @escaping (Wait, Outcome) -> Void) {
        stop()
        waiting = wait
        self.done = done
        monitor = NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .flagsChanged, .leftMouseDown, .rightMouseDown, .otherMouseDown]) { [weak self] event in
            MainActor.assumeIsolated { self?.handle(event) ?? event }
        }
    }

    func stop() {
        if let monitor { NSEvent.removeMonitor(monitor) }
        monitor = nil
        waiting = nil
        done = nil
    }

    private func handle(_ event: NSEvent) -> NSEvent? {
        guard let wait = waiting else { return event }
        let outcome: Outcome
        switch event.type {
        case .keyDown:
            if event.isARepeat { return nil }
            switch event.keyCode {
            case 53: outcome = .cancel  // Échap
            case 51: outcome = .remove  // Effacement
            default:
                guard let usage = Keymap.usage(keyCode: event.keyCode) else { return nil }
                outcome = .input(.key(usage))
            }
        case .flagsChanged:
            guard Keymap.modifierPressed(event) == true, let usage = Keymap.usage(keyCode: event.keyCode) else { return nil }
            outcome = .input(.key(usage))
        case .leftMouseDown: outcome = .input(.mouse(0))
        case .rightMouseDown: outcome = .input(.mouse(1))
        case .otherMouseDown: outcome = .input(.mouse(UInt8(min(max(event.buttonNumber, 2), 4))))
        default: return event
        }
        let finish = done
        stop()
        finish?(wait, outcome)
        return nil
    }
}
