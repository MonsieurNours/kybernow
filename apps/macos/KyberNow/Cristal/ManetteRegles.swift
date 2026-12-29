// « Manette vue par les jeux » (docs/dualsense.md) : le choix gardé pour chaque
// ordinateur, et ce que le cœur en dit. Sans interface ; essai : apps/ios/tests/pad-view.

import Foundation

/// Les clés du cœur (`input::PadView`).
enum PadView: String, Codable, CaseIterable {
    /// Une DualSense si l'ordinateur sait en créer une, sinon une manette Xbox.
    case auto
    case dualsense
    case xbox
    /// « Fidèle », le réglage d'avant la 0.90 : chaque manette telle qu'elle est.
    case asis

    /// Les trois choix montrés.
    static let choices: [PadView] = [.auto, .dualsense, .xbox]

    /// Le choix à cocher : « Fidèle » se montre comme « DualSense ».
    var shown: PadView { self == .asis ? .dualsense : self }

    /// Ce que lit une app d'avant : « Xbox 360 », ou « Fidèle ».
    var formerXbox: Bool { self == .auto || self == .xbox }

    /// Le choix gardé. Sans lui (une app d'avant), l'ancien réglage : « Xbox 360 »
    /// était d'office et devient « Auto » ; « Fidèle » était un choix, il reste.
    static func kept(_ key: String?, formerXbox: Bool) -> PadView {
        key.flatMap(PadView.init(rawValue:)) ?? (formerXbox ? .auto : .asis)
    }
}

/// Ce que les jeux voient de chaque manette et ce qui marche ainsi, dit par le
/// cœur pendant la session (`kn_session_pad_choice_json`) : jamais une liste écrite ici.
struct PadReading: Decodable, Equatable {
    struct Feature: Decodable, Equatable {
        /// `gyroscope`, `touchpad`, `adaptiveTriggers`, `lightbar`, `hdRumble`.
        let key: String
        let works: Bool
        /// Sinon : `xbox` (vue comme une Xbox) ou `computer` (l'ordinateur ne sait pas).
        let why: String?
    }
    struct Pad: Decodable, Equatable {
        let id: UInt32
        /// `xbox`, `dualshock4`, `dualsense` ; nil : une Station d'avant, qui ne le dit pas.
        let seen: String?
        let features: [Feature]
        /// Ce que l'on peut en dire : rien tant que l'ordinateur ne s'est pas prononcé.
        var told: [Feature] { seen == nil ? [] : features }
    }
    let pads: [Pad]

    static func read(_ json: String?) -> PadReading? {
        json.flatMap { try? JSONDecoder().decode(PadReading.self, from: Data($0.utf8)) }
    }

    func pad(_ id: UInt32?) -> Pad? { id.flatMap { id in pads.first { $0.id == id } } }
}
