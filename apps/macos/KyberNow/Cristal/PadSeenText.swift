// Les mots de « Manette vue par les jeux », dans le panneau Commandes et les réglages.

import KyberKit

extension PadView {
    static let choices: [PadView] = [.auto, .dualsense, .xbox]

    var title: String { Ecran.session("gamepadView.\(shown.rawValue)") }

    var help: String {
        Ecran.session("gamepadViewHelp." + (shown == .auto ? "theDualsenseForGamesThat" : shown == .dualsense ? "gamesShowTheDualsenseButtons" : "forGamesThatOnlyKnow"))
    }
}

extension PadSeen {
    /// Les rangées du panneau : ce que la manette a, ce qui passe, et pourquoi sinon.
    var rows: [(name: String, note: String?, works: Bool)] {
        told.map { f in
            (f.key == "lightbar" ? String(localized: "Lumière") : Ecran.session("gamepadFeatures.\(f.key)"),
             f.works ? nil : f.why == .xbox ? Ecran.session("gamepadFeatures.notAsXbox") : String(localized: "pas sur cet ordinateur"), f.works)
        }
    }
}
