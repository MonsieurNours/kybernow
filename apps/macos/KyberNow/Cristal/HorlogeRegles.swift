// L'icône près de l'horloge, sans dessin : lequel des sept états, ce que le panneau
// compte, où il s'ouvre. Essai : apps/macos/tests/clock.

import Foundation
import KyberKit

/// L'état de l'icône : un signe dans l'autre moitié du symbole, jamais une couleur.
/// Plusieurs à la fois : le premier de cette liste.
enum ClockSign: String, CaseIterable {
    case attention, recording, lent, session, update, stopped, idle

    static func of(attention: Bool = false, recording: Bool, lent: Bool, session: Bool, update: Bool, online: [Bool?]) -> ClockSign {
        attention ? .attention : recording ? .recording : lent ? .lent : session ? .session : update ? .update
            : !online.isEmpty && online.allSatisfy { $0 == false } ? .stopped : .idle
    }
}

enum ClockPlace {
    /// Sous l'icône, centré, jamais hors de l'écran.
    static func frame(size: CGSize, anchor: CGRect, area: CGRect) -> CGRect {
        let height = min(size.height, area.height - 12), x = min(max(anchor.midX - size.width / 2, area.minX + 8), area.maxX - size.width - 8)
        return CGRect(x: x.rounded(), y: (anchor.minY - 6 - height).rounded(), width: size.width, height: height)
    }
}

enum ClockWords {
    private static func word(_ n: Int) -> String {
        let f = NumberFormatter()
        f.locale = Locale(identifier: LanguageChoice.effective)
        f.numberStyle = .spellOut
        return n < 10 ? f.string(from: NSNumber(value: n)) ?? "\(n)" : "\(n)"
    }

    /// « Deux ordinateurs autour de vous ».
    static func around(_ n: Int) -> String {
        if n == 2 { return Ecran.system("found.twoComputersNearYou") }
        let s = n == 1 ? String(localized: "Un ordinateur autour de vous") : String(localized: "\(word(n)) ordinateurs autour de vous")
        return s.prefix(1).uppercased() + s.dropFirst()
    }

    /// « Deux en ligne, un hors ligne » ; rien tant qu'on cherche.
    static func count(on: Int, off: Int) -> String? {
        let parts = [on > 0 ? String(localized: "\(word(on)) en ligne") : nil, off > 0 ? String(localized: "\(word(off)) hors ligne") : nil].compactMap { $0 }
        guard !parts.isEmpty else { return nil }
        let s = parts.joined(separator: ", ")
        return s.prefix(1).uppercased() + s.dropFirst()
    }
}
