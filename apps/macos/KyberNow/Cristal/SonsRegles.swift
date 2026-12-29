// Quand un son de l'interface se joue (docs/sons.md), sans sortie audio.
// Essai : apps/macos/tests/sounds.

import Foundation

/// La famille « Atelier » ; le nom du fichier (brand/v3/produits/sons).
enum UISound: String, CaseIterable {
    /// On entre dans l'image, on en sort ; quelqu'un demande ; l'accès est accepté.
    case pass, back, knock, key
    /// Le choix change à la manette ; l'ordinateur réveillé répond ; l'enregistrement commence ; un échec.
    case notch, lamp, clap, snag

    /// Durée du fichier, en secondes.
    var length: TimeInterval {
        switch self { case .pass: 1.04; case .back: 0.92; case .knock: 0.38; case .key: 0.66; case .notch: 0.058; case .lamp: 0.68; case .clap: 0.3; case .snag: 0.52 }
    }
}

/// Un à la fois, jamais sur une session ni sur un micro ouvert.
struct SoundRules {
    /// 12 dB plus bas pendant une session.
    static let quiet: Float = 0.25
    private var playing: (sound: UISound, until: TimeInterval)?
    private var last: [UISound: TimeInterval] = [:]
    private var knocked: Set<String> = []

    /// Cette demande n'a pas encore été dite.
    func isNew(_ id: String) -> Bool { !knocked.contains(id) }

    /// Le micro s'allume : ce qui sonnait s'arrête.
    mutating func hush() { playing = nil }

    /// Le volume du son, ou rien : se taire. `session` : une image est à l'écran ; `id` : la
    /// demande qui frappe, une seule fois chacune.
    mutating func volume(_ s: UISound, on: Bool, session: Bool, microphone: Bool, id: String? = nil, now: TimeInterval) -> Float? {
        // Retenue même en silence : elle ne frappera pas plus tard.
        if let id, !knocked.insert(id).inserted { return nil }
        guard on, !microphone, !session || s == .knock || s == .clap else { return nil }
        // Toc toc : trois secondes d'écart ; Cran : 60 ms ; les autres : pas deux fois le même geste.
        if let before = last[s], now - before < (s == .knock ? 3 : s == .notch ? 0.06 : 0.3) { return nil }
        // Cran ne coupe pas les autres.
        if s == .notch, let p = playing, p.sound != .notch, now < p.until { return nil }
        last[s] = now
        playing = (s, now + s.length)
        return session ? Self.quiet : 1
    }
}
