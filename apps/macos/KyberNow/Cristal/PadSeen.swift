// « Manette vue par les jeux » (docs/dualsense.md) : les trois choix, et ce que
// le cœur dit qui marche avec chaque manette. La liste vient de lui seul :
// l'app ne sait pas ce que l'ordinateur crée. Commun aux apps Apple ; essayé
// par apps/tvos/tests/pad-seen.

import Foundation

/// Une manette, vue par les jeux de l'ordinateur (`SessionEngine.padChoice`).
struct PadSeen: Equatable {
    struct Feature: Equatable {
        enum Why: String { case xbox, computer }
        let key: String
        let works: Bool
        let why: Why?
    }
    let id: UInt32
    /// `xbox`, `dualshock4`, `dualsense` ; nil : une Station d'avant ne le dit pas, on ne promet rien.
    let seen: String?
    let features: [Feature]

    static func read(_ json: String?) -> [PadSeen] {
        guard let data = json?.data(using: .utf8), let all = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any], let pads = all["pads"] as? [[String: Any]] else { return [] }
        return pads.compactMap { p in
            guard let id = (p["id"] as? NSNumber)?.uint32Value else { return nil }
            let features = (p["features"] as? [[String: Any]] ?? []).compactMap { f -> Feature? in
                guard let key = f["key"] as? String, let works = f["works"] as? Bool else { return nil }
                return Feature(key: key, works: works, why: (f["why"] as? String).flatMap(Feature.Why.init))
            }
            return PadSeen(id: id, seen: p["seen"] as? String, features: features)
        }
    }

    /// Son nom à l'écran : ce que voient les jeux, jamais le choix demandé (« DualSense »
    /// donne une DualShock 4 sur un PC Windows). `word` : les mots du catalogue.
    func shown(_ word: (String) -> String) -> String? {
        switch seen {
        case "xbox"?, "dualsense"?: word("gamepadView.\(seen!)")
        case "dualshock4"?: "DualShock 4"
        default: nil
        }
    }

    /// « Joueur 1 · Vue par les jeux : DualSense » ; une Station muette : sa place seule.
    static func detail(_ place: String, of pad: PadSeen?, french: Bool, _ word: (String) -> String) -> String {
        guard let name = pad?.shown(word) else { return place }
        return "\(place) · \(word("gamepadView.seenByGames"))\(french ? "\u{202F}: " : ": ")\(name)"
    }

    /// Ce qui se montre sous le choix : rien quand la Station ne dit rien.
    var told: [Feature] { seen == nil ? [] : features }
}
