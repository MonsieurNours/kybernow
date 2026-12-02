// La liste des raccourcis (docs/link-ui.md, « Raccourcis »), tenue par le
// cœur (`kybernow_rules::shortcuts`, pont apps/apple/src/shortcuts.rs) : la
// liste elle-même, l'avis bref de l'arrivée de la première image et les
// textes autour (entrée, infobulle, rubrique des réglages), dans la langue de
// l'app. Chaque app la demande avec ce qu'elle est (`ShortcutContext`) et la
// dessine avec ses composants. Mac, iPhone, iPad et Apple TV.

import Foundation
@_implementationOnly import CKyberNow

/// Ce qu'est l'app au moment où elle demande la liste.
public struct ShortcutContext: Equatable, Sendable {
    public enum Device: String, Sendable {
        case mac, ios, appletv
    }

    public var device: Device
    /// En session (sinon : depuis les réglages de l'app, toute la liste).
    public var session = false
    /// Un clavier est là (Mac : toujours ; iPad : un clavier branché).
    public var keyboard: Bool?
    /// Une manette est branchée.
    public var pad: Bool?
    /// Une partie sur une console PlayStation.
    public var console = false
    /// Face à une Station Mac.
    public var macStation = false
    /// Le réglage « Mode immersif » de l'ordinateur (`fullscreen`, `always`, `never`).
    public var immersive: String?
    /// Retour ouvre le menu (Apple TV).
    public var backMenu: Bool?
    /// La combinaison de la manette ouvre la barre ou le menu.
    public var combo: Bool?

    public init(device: Device, session: Bool = false, keyboard: Bool? = nil, pad: Bool? = nil, console: Bool = false,
                macStation: Bool = false, immersive: String? = nil, backMenu: Bool? = nil, combo: Bool? = nil) {
        self.device = device
        self.session = session
        self.keyboard = keyboard
        self.pad = pad
        self.console = console
        self.macStation = macStation
        self.immersive = immersive
        self.backMenu = backMenu
        self.combo = combo
    }

    /// Depuis les réglages de l'app : seulement l'appareil (toute la liste).
    public static func settings(_ device: Device) -> ShortcutContext { ShortcutContext(device: device) }

    /// Le contexte en JSON, tel que le cœur le lit (champs absents : ceux des réglages).
    var json: String {
        var v: [String: Any] = ["device": device.rawValue]
        if session { v["session"] = true }
        if let keyboard { v["keyboard"] = keyboard }
        if let pad { v["pad"] = pad }
        if console { v["console"] = true }
        if macStation { v["mac_station"] = true }
        if let immersive { v["immersive"] = immersive }
        if let backMenu { v["back_menu"] = backMenu }
        if let combo { v["combo"] = combo }
        let data = (try? JSONSerialization.data(withJSONObject: v, options: [.sortedKeys])) ?? Data()
        return String(data: data, encoding: .utf8) ?? "{}"
    }
}

/// La liste : son titre, sa croix, ses rubriques (jamais vides).
public struct ShortcutSheet: Decodable, Equatable, Sendable {
    public struct Row: Decodable, Equatable, Sendable {
        /// Les touches : « ⌃⌥⌘D », « L1 + R1 + Start + Select (tenus) ».
        public let keys: String
        /// Ce qu'elles font.
        public let action: String
        /// Quand ça marche, en petit dessous.
        public let when: String?
    }

    public struct Section: Decodable, Equatable, Sendable, Identifiable {
        /// `keyboard`, `immersive`, `controller`, `pad_mouse`, `remote`, `playstation`, `home`.
        public let id: String
        public let title: String
        /// L'en-tête de la rubrique (« Ces touches restent à l'app… »).
        public let note: String?
        public let rows: [Row]
    }

    public let title: String
    /// « Fermer les raccourcis ».
    public let close: String
    public let sections: [Section]
}

/// L'avis bref en bas de l'image, à l'arrivée de la première image.
public struct ShortcutReminder: Decodable, Equatable, Sendable {
    public enum Icon: String, Decodable, Sendable {
        case keyboard, gamepad, remote
    }

    public let text: String
    public let icon: Icon
}

/// Les textes autour de la liste.
public struct ShortcutTexts: Decodable, Equatable, Sendable {
    /// « Raccourcis » (menus, tuiles, rubrique des réglages).
    public let entry: String
    /// « Raccourcis (⌃⌥⌘/) » ; sans clavier : « Raccourcis ».
    public let tooltip: String
    /// « ⌃⌥⌘/ » ; vide sans clavier.
    public let shortcut: String
    /// « Voir les raccourcis ».
    public let see: String
    /// « Rappel à chaque session » et son aide.
    public let reminder: String
    public let reminderHelp: String
    public let title: String
    public let close: String

    enum CodingKeys: String, CodingKey {
        case entry, tooltip, shortcut, see, reminder, title, close
        case reminderHelp = "reminder_help"
    }
}

public enum Shortcuts {
    /// La touche qui ouvre la liste : celle qui écrit « / » dans la
    /// disposition du clavier, avec ou sans Maj (`LIST_KEY` du cœur).
    public static let listKey: Character = "/"

    /// La préférence « Rappel à chaque session » (Réglages de l'app, sur cet
    /// appareil), allumée par défaut.
    public static let reminderKey = "shortcutsReminder"

    public static var reminderOn: Bool {
        UserDefaults.standard.object(forKey: reminderKey) as? Bool ?? true
    }

    /// La liste pour ce contexte ; nil si le cœur ne la lit pas.
    public static func sheet(_ context: ShortcutContext) -> ShortcutSheet? {
        decode(Core.take(kn_shortcuts_sheet_json(context.json)))
    }

    /// L'avis de l'arrivée de la première image ; nil : rien à dire (téléphone
    /// sans clavier ni manette), ou rappel coupé dans les réglages (sauf
    /// `always` : le texte seul, pour le dire ailleurs).
    public static func reminder(_ context: ShortcutContext, always: Bool = false) -> ShortcutReminder? {
        guard always || reminderOn else { return nil }
        return decode(Core.take(kn_shortcuts_reminder_json(context.json)))
    }

    /// Les textes autour de la liste (toujours là : le cœur rend au moins
    /// l'entrée). Gardés pour chaque contexte : les barres les relisent à
    /// chaque rendu, et la langue de l'app ne change qu'à la relance.
    public static func texts(_ context: ShortcutContext) -> ShortcutTexts {
        let key = context.json
        textsLock.lock()
        let kept = textsKept[key]
        textsLock.unlock()
        if let kept { return kept }
        guard let texts: ShortcutTexts = decode(Core.take(kn_shortcuts_texts_json(key))) else {
            return ShortcutTexts(entry: "", tooltip: "", shortcut: "", see: "", reminder: "", reminderHelp: "", title: "", close: "")
        }
        textsLock.lock()
        textsKept[key] = texts
        textsLock.unlock()
        return texts
    }

    private static let textsLock = NSLock()
    nonisolated(unsafe) private static var textsKept: [String: ShortcutTexts] = [:]

    private static func decode<T: Decodable>(_ json: String?) -> T? {
        guard let json, json != "null" else { return nil }
        return try? JSONDecoder().decode(T.self, from: Data(json.utf8))
    }
}
