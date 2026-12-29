import Foundation

enum Ecran { static func system(_ key: String, _ values: [String: String] = [:]) -> String { key } }
enum LanguageChoice { static var effective = "fr" }
enum AppSpace { static let isTrial = false }
enum ConsoleError: Error { case http(Int, String), certificateChanged, network(String) }
