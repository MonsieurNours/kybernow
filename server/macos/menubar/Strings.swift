// Les messages propres au Mac, en français et en anglais (docs/i18n.md) ; ce
// que montrent l'icône, son panneau et son menu est dans server/tray/view : français si
// la première langue préférée de macOS l'est, anglais sinon. KYBERNOW_LANG
// force la langue pour les essais.

import Foundation

enum Lang { case fr, en }

let lang: Lang = {
    if let forced = ProcessInfo.processInfo.environment["KYBERNOW_LANG"], !forced.isEmpty {
        return forced.lowercased().hasPrefix("fr") ? .fr : .en
    }
    return (Locale.preferredLanguages.first ?? "fr").lowercased().hasPrefix("fr") ? .fr : .en
}()

private let fr: [String: String] = [
    "notify.camera": "La caméra de vos appareils sur ce Mac",
    "notify.cameraText": "Autorisez l'extension caméra de KyberNow Station dans Réglages Système › Général › Ouverture et extensions.",
    "error.noAdmin": "Admin ne répond pas.",
    "error.askFailed": "Admin n'a pas pu répondre ({error}).",
    "error.service": "La Station n'a pas répondu à temps. Réessayez, ou ouvrez Admin pour en voir la raison.",
    "error.update": "La mise à jour n'a pas abouti. KyberNow Station reste dans sa version actuelle ; Admin en donne la raison dans Système.",
    "error.reset": "Le mot de passe n'a pas été réinitialisé.",
    "error.noVideos": "Aucune vidéo pour l'instant : le dossier {path} sera créé au premier enregistrement.",
]

private let en: [String: String] = [
    "notify.camera": "Your devices' camera on this Mac",
    "notify.cameraText": "Allow KyberNow Station's camera extension in System Settings › General › Login Items & Extensions.",
    "error.noAdmin": "Admin isn't answering.",
    "error.askFailed": "Admin could not answer ({error}).",
    "error.service": "The Station did not answer in time. Try again, or open Admin to see why.",
    "error.update": "The update didn't go through. KyberNow Station stays on its current version; Admin gives the reason under System.",
    "error.reset": "The password wasn't reset.",
    "error.noVideos": "No video yet: the {path} folder will be created with the first recording.",
]

/// Texte de `key`, `{nom}` remplacé par sa valeur.
func t(_ key: String, _ vars: [String: CustomStringConvertible] = [:]) -> String {
    var text = (lang == .fr ? fr[key] : en[key]) ?? fr[key] ?? key
    for (name, value) in vars {
        text = text.replacingOccurrences(of: "{\(name)}", with: value.description)
    }
    return text
}

/// Les deux catalogues ont les mêmes clés et les mêmes {variables} (vérifié par `--check-strings`).
func checkStrings() -> Bool {
    let vars = { (s: String) -> [String] in
        let regex = try! NSRegularExpression(pattern: "\\{(\\w+)\\}")
        return regex.matches(in: s, range: NSRange(s.startIndex..., in: s)).map { String(s[Range($0.range(at: 1), in: s)!]) }.sorted()
    }
    var ok = Set(fr.keys) == Set(en.keys)
    for (k, v) in fr where vars(v) != vars(en[k] ?? "") {
        print("variables différentes : \(k)")
        ok = false
    }
    if !ok { print("catalogues fr/en différents") }
    return ok
}
