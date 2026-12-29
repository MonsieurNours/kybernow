// Les textes des écrans de la 0.90 : les catalogues communs à toutes les apps
// (apps/core/src/i18n/ecrans, docs/i18n.md), lus tels quels dans le paquet.
//
//     Ecran.link("home.connect")
//     Ecran.link("titles.ouvre", ["t": titre])
//
// Une clé absente se voit : l'essai `tests/textes` refuse une clé écrite dans
// le code et inconnue d'un catalogue.

import Foundation
import KyberKit

enum Ecran {
    static func link(_ key: String, _ values: [String: String] = [:]) -> String { text("link", key, values) }
    static func session(_ key: String, _ values: [String: String] = [:]) -> String { text("session", key, values) }
    static func settings(_ key: String, _ values: [String: String] = [:]) -> String { text("settings", key, values) }
    /// Une clé donnée par le cœur : « domaine:chemin ».
    static func named(_ key: String, _ values: [String: String] = [:]) -> String {
        let parts = key.split(separator: ":", maxSplits: 1).map(String.init)
        return parts.count == 2 ? text(parts[0], parts[1], values) : key
    }
    static func games(_ key: String, _ values: [String: String] = [:]) -> String { text("games", key, values) }
    static func system(_ key: String, _ values: [String: String] = [:]) -> String { text("system", key, values) }

    /// La virgule des nombres écrits à la main dans une session.
    static var comma: String { LanguageChoice.effective == "fr" ? "," : "." }

    private static let lock = NSLock()
    nonisolated(unsafe) private static var catalogs: [String: [String: String]] = [:]

    /// Un texte qui peut manquer (les mots de recherche, une liste de valeurs).
    static func known(_ domain: String, _ key: String) -> String? {
        let name = "\(domain).\(LanguageChoice.effective == "fr" ? "fr" : "en")"
        return lock.withLock {
            if catalogs[name] == nil { catalogs[name] = load(name) }
            return catalogs[name]?[key]
        }
    }

    private static func text(_ domain: String, _ key: String, _ values: [String: String]) -> String {
        let lang = LanguageChoice.effective == "fr" ? "fr" : "en"
        let name = "\(domain).\(lang)"
        let found = lock.withLock { () -> String? in
            if catalogs[name] == nil { catalogs[name] = load(name) }
            return catalogs[name]?[key]
        }
        guard var s = found else {
            assertionFailure("texte absent : \(name) › \(key)")
            return key
        }
        for (k, v) in values {
            if lang == "fr" { s = elided(s, k, v) }
            s = s.replacingOccurrences(of: "{\(k)}", with: v)
        }
        return s
    }

    /// « de {ordinateur} » devient « d'Atelier » (docs/link-ui.md, Principes).
    private static func elided(_ s: String, _ k: String, _ v: String) -> String {
        guard French.elides(v) else { return s }
        return s.replacingOccurrences(of: "de {\(k)}", with: "d’{\(k)}").replacingOccurrences(of: "que {\(k)}", with: "qu’{\(k)}")
    }

    private static func load(_ name: String) -> [String: String] {
        guard let url = Bundle.main.url(forResource: name, withExtension: "json"), let data = try? Data(contentsOf: url),
              let tree = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { return [:] }
        var out: [String: String] = [:]
        func walk(_ o: [String: Any], _ at: String) {
            for (k, v) in o {
                let p = at.isEmpty ? k : "\(at).\(k)"
                if let s = v as? String { out[p] = s } else if let d = v as? [String: Any] { walk(d, p) }
            }
        }
        walk(tree, "")
        return out
    }
}

/// Les textes des jeux et des consoles.
func gm(_ key: String, _ values: [String: String] = [:]) -> String { Ecran.games(key, values) }
