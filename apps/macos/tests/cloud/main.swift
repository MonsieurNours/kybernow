import Foundation

// De quoi compiler `CloudHost.init` : l'ordinateur, réduit à ce qu'il en publie.
struct RelayInfo: Codable, Equatable {}
struct Host {
    var id = UUID(), name = "PC", address = "192.168.1.42", consolePort: UInt16 = 8787, username = "mac"
    var streamPort: UInt16?, consoleFingerprint: String?, wake: [WakeTarget]?, relay: RelayInfo?
}

let kept = #"[{"mac":"02:4B:4E:00:00:09","kind":"ethernet","pass":{"id":"ab","ticket":"SECRET"}},{"mac":"02:4B:4E:00:00:0A"}]"#
let host = Host(wake: try JSONDecoder().decode([WakeTarget].self, from: Data(kept.utf8)))
precondition(host.wake?.first?.pass != nil, "l'app garde le billet")
let published = String(decoding: try JSONEncoder().encode(CloudHost(host, from: "Mac")), as: UTF8.self)
precondition(!published.contains("SECRET") && !published.contains("pass"), "publié : \(published)")
precondition(published.contains("02:4B:4E:00:00:09") && published.contains("02:4B:4E:00:00:0A"), "les cartes, elles, sont publiées")
print("iCloud : cartes publiées, billet gardé ici")
