// Les sons de l'interface sur iPhone et iPad (docs/sons.md), et leur vibration.
// Joués par AudioServices : ils suivent l'interrupteur silencieux et ne
// touchent pas à la session audio, que la session tient en `.playback`. Rien ne
// les attend, et un échec se tait. Quand : SonsRegles.swift, commun aux apps Apple.

import AudioToolbox
import AVFoundation
import KyberKit
import SwiftUI
import UIKit

@MainActor
final class UISounds: ObservableObject {
    static let shared = UISounds()
    private static let key = "interfaceSounds"
    private var rules = SoundRules()
    /// Les mêmes règles pour la vibration : elle reste quand les sons sont coupés ou le micro ouvert.
    private var taps = SoundRules()
    private let output = SoundOutput()

    /// « Sons de l'interface » : pour cet appareil seulement, allumés d'office.
    @Published var on: Bool { didSet { UserDefaults.standard.set(on, forKey: Self.key) } }

    private init() { on = UserDefaults.standard.object(forKey: Self.key) as? Bool ?? true }

    /// Au lancement : les fichiers sont lus hors du fil de l'interface.
    func prepare() { output.load() }

    /// Micro ouvert : aucun son, pas même celui de la session qui s'ouvre ou se referme.
    /// `id` : la demande qui frappe, une fois chacune. `but` : la session qui
    /// s'ouvre ou se referme, qui ne compte pas pour elle-même.
    func play(_ s: UISound, id: String? = nil, but me: AnyObject? = nil) {
        #if DEBUG
        if TouchVitrine.on { return }
        #endif
        let app = AppModel.shared, now = ProcessInfo.processInfo.systemUptime
        let live = app?.session.map { $0 !== me && $0.isLive && $0.revealedAt != nil } ?? false
        let session = live || app?.consoleSession.map { $0 !== me && $0.revealed } ?? false
        if taps.volume(s, on: true, session: session, microphone: false, id: id, now: now) != nil { tap(s) }
        if let v = rules.volume(s, on: on, session: session, microphone: app?.session?.micSending ?? false, id: id, now: now) { output.play(s, low: v < 1) }
    }

    /// Une session qui s'ouvre ou se referme : elle ne compte pas pour elle-même.
    func playOwn(_ s: UISound) { play(s, but: AppModel.shared?.session ?? AppModel.shared?.consoleSession) }

    /// Quelqu'un demande à rejoindre ou à emprunter : une fois par demande, en session comme à l'accueil.
    func knock(_ id: String, person: String, borrows: Bool, host: Host) { play(.knock, id: id) }

    /// Fin d'un réveil : l'ordinateur répond, ou non.
    func woken(_ online: Bool) { play(online ? .lamp : .snag) }

    /// Le micro s'allume : un son déjà parti s'arrête aussi.
    func hush() {
        rules.hush()
        output.stop()
    }

    private func tap(_ s: UISound) {
        guard UIApplication.shared.applicationState == .active else { return }
        switch s {
        case .pass, .back: UIImpactFeedbackGenerator(style: .soft).impactOccurred()
        case .knock:
            let g = UIImpactFeedbackGenerator(style: .rigid)
            g.impactOccurred()
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) { g.impactOccurred() }
        case .key, .lamp: UINotificationFeedbackGenerator().notificationOccurred(.success)
        case .clap: UIImpactFeedbackGenerator(style: .medium).impactOccurred()
        case .snag: UINotificationFeedbackGenerator().notificationOccurred(.error)
        case .notch: break
        }
    }
}

/// Les sons du système, sur leur propre file.
private final class SoundOutput: @unchecked Sendable {
    private let queue = DispatchQueue(label: "fr.leslignesclaires.kybernow.sons", qos: .userInteractive)
    private var ids: [String: SystemSoundID] = [:]
    private var files: [String: URL] = [:]
    private var now: String?

    func load() {
        queue.async { [self] in
            for s in UISound.allCases where s != .notch {
                guard let url = Bundle.main.url(forResource: s.rawValue, withExtension: "wav") else { continue }
                open(s.rawValue, url)
                // Pas de réglage de volume ici : en session, un second fichier, 12 dB plus bas.
                if s == .knock || s == .clap, let low = Self.lowered(url) { open(s.rawValue + ".bas", low) }
            }
        }
    }

    private func open(_ name: String, _ url: URL) {
        var id: SystemSoundID = 0
        guard AudioServicesCreateSystemSoundID(url as CFURL, &id) == kAudioServicesNoError else { return }
        (ids[name], files[name]) = (id, url)
    }

    func stop() { queue.async { [self] in end() } }

    /// Un son du système ne s'arrête qu'en le fermant ; il se rouvre aussitôt.
    private func end() {
        guard let old = now, let id = ids[old], let url = files[old] else { return }
        now = nil
        AudioServicesDisposeSystemSoundID(id)
        open(old, url)
    }

    func play(_ s: UISound, low: Bool) {
        let asked = DispatchTime.now(), name = s.rawValue + (low ? ".bas" : "")
        queue.async { [self] in
            // En retard sur ce qu'il accompagne : mieux vaut se taire.
            guard ids[name] != nil, DispatchTime.now().uptimeNanoseconds - asked.uptimeNanoseconds < 200_000_000 else { return }
            end()
            guard let id = ids[name] else { return }
            now = name
            AudioServicesPlaySystemSoundWithCompletion(id) { [weak self] in self?.queue.async { if self?.now == name { self?.now = nil } } }
        }
    }

    /// Le même son à un quart de son amplitude, écrit une fois dans le dossier temporaire.
    private static func lowered(_ url: URL) -> URL? {
        let out = FileManager.default.temporaryDirectory.appendingPathComponent(url.deletingPathExtension().lastPathComponent + "-bas.wav")
        guard let from = try? AVAudioFile(forReading: url),
              let buffer = AVAudioPCMBuffer(pcmFormat: from.processingFormat, frameCapacity: AVAudioFrameCount(from.length)), (try? from.read(into: buffer)) != nil,
              let samples = buffer.floatChannelData else { return nil }
        for c in 0 ..< Int(buffer.format.channelCount) { for i in 0 ..< Int(buffer.frameLength) { samples[c][i] *= SoundRules.quiet } }
        do {
            let to = try AVAudioFile(forWriting: out, settings: from.fileFormat.settings, commonFormat: .pcmFormatFloat32, interleaved: false)
            try to.write(from: buffer)
        } catch { return nil }
        return out
    }
}
