// Les sons de l'interface (docs/sons.md) : sur une sortie à eux, jamais dans le
// moteur audio d'une session. Rien ne les attend, et un échec se tait.

import AppKit
import AVFoundation
import KyberKit

@MainActor
final class UISounds: ObservableObject {
    static let shared = UISounds()
    private static let key = "interfaceSounds"
    private var rules = SoundRules()
    private let output = SoundOutput()

    /// « Sons de l'interface » : pour ce Mac seulement, allumés d'office.
    @Published var on: Bool { didSet { AppModel.shared.defaults.set(on, forKey: Self.key) } }

    private init() { on = AppModel.shared.defaults.object(forKey: Self.key) as? Bool ?? true }

    /// Au lancement : les fichiers sont lus hors du fil de l'interface.
    func prepare() { output.load() }

    /// `but` : la session qui s'ouvre ou se referme, qui ne compte pas pour elle-même.
    func play(_ s: UISound, id: String? = nil, but me: AnyObject? = nil) {
        if let v = allowed(s, id: id, but: me) { output.play(s, volume: v) }
    }

    private func allowed(_ s: UISound, id: String?, but me: AnyObject?) -> Float? {
        #if DEBUG
        if Vitrine.on { return nil }
        #endif
        let app = AppModel.shared, live = app.sessions.live
        let session = live.contains { $0 !== me && $0.showsPicture } || app.playstation.sessions.values.contains { $0 !== me && $0.revealed }
        return rules.volume(s, on: on, session: session, microphone: live.contains(where: \.sendsMicrophone), id: id, now: ProcessInfo.processInfo.systemUptime)
    }
}

extension UISounds {
    /// Quelqu'un demande à rejoindre ou à emprunter. L'app devant : Toc toc. Derrière : une
    /// notification, avec le même son ; macOS la fait taire avec « Ne pas déranger ».
    func knock(_ id: String, person: String, borrows: Bool, host: Host) {
        guard rules.isNew(id) else { return }
        guard !NSApp.isActive else { return play(.knock, id: id) }
        AppModel.shared.notifier.request(id, person: person, borrows: borrows, host: host, sound: confide(.knock, id: id))
    }

    /// Fin d'un réveil. Au second plan, sa notification porte le son (Notifications.swift).
    func woken(_ online: Bool) { if NSApp.isActive { play(online ? .lamp : .snag) } }

    /// Un son confié à une notification, s'il peut se jouer.
    func confide(_ s: UISound, id: String? = nil) -> UISound? { allowed(s, id: id, but: nil) == nil ? nil : s }

    /// Le micro s'allume : un son déjà parti s'arrête aussi.
    func hush() {
        rules.hush()
        output.fade()
    }
}

/// Les lecteurs, sur leur propre file.
private final class SoundOutput: @unchecked Sendable {
    private let queue = DispatchQueue(label: "fr.leslignesclaires.kybernow.sons", qos: .userInteractive)
    private var players: [UISound: AVAudioPlayer] = [:]
    private var now: AVAudioPlayer?

    func load() {
        queue.async { [self] in
            for s in UISound.allCases {
                guard let url = Bundle.main.url(forResource: s.rawValue, withExtension: "wav"), let p = try? AVAudioPlayer(contentsOf: url) else { continue }
                p.prepareToPlay()
                players[s] = p
            }
        }
    }

    func fade() { queue.async { [self] in end() } }

    /// Fondu de 8 ms, puis prêt pour la fois suivante.
    private func end() {
        guard let old = now, old.isPlaying else { return }
        now = nil
        old.setVolume(0, fadeDuration: 0.008)
        queue.asyncAfter(deadline: .now() + 0.01) { [self] in if old !== now { old.stop(); old.currentTime = 0; old.prepareToPlay() } }
    }

    func play(_ s: UISound, volume: Float) {
        let asked = DispatchTime.now()
        queue.async { [self] in
            // En retard sur ce qu'il accompagne : mieux vaut se taire.
            guard let p = players[s], DispatchTime.now().uptimeNanoseconds - asked.uptimeNanoseconds < 200_000_000 else { return }
            if now !== p { end() }
            now = p
            p.stop()
            p.currentTime = 0
            p.volume = volume
            p.play()
        }
    }
}
