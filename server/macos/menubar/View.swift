// Pont vers server/tray/view : l'état de l'icône, son panneau, son menu, ses
// avis et ses demandes, communs aux trois Stations (docs/icone-station.md).

import Foundation

typealias JSON = [String: Any]

func jsonText(_ value: Any) -> String {
    guard let data = try? JSONSerialization.data(withJSONObject: value, options: [.fragmentsAllowed]) else { return "null" }
    return String(decoding: data, as: UTF8.self)
}

private func compute(_ call: (UnsafePointer<CChar>?) -> UnsafeMutablePointer<CChar>?, _ input: Any) -> JSON {
    guard let out = jsonText(input).withCString({ call($0) }) else { return [:] }
    defer { kn_station_free(out) }
    return (try? JSONSerialization.jsonObject(with: Data(bytes: out, count: strlen(out)))) as? JSON ?? [:]
}

enum StationView {
    static func view(_ input: JSON) -> JSON { compute(kn_station_view, input) }
    static func command(_ message: JSON) -> JSON { compute(kn_station_command, message) }
    static func texts() -> JSON { compute(kn_station_texts, lang == .fr ? "fr" : "en") }
}
