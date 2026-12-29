// Ce que l'icône sait de la Station : services launchd de la session,
// `kybernow.json`, et l'état que donne Admin (`GET /api/local/state`, avec
// le jeton local et le certificat d'Admin épinglé, comme l'icône Windows).

import CryptoKit
import Foundation

enum Labels {
    static let kyber = "fr.leslignesclaires.kybernow.station.kyber"
    static let admin = "fr.leslignesclaires.kybernow.station.admin"
    static let menubar = "fr.leslignesclaires.kybernow.station.menubar"
    static let all = [kyber, admin, menubar]
}

enum Paths {
    static let home = FileManager.default.homeDirectoryForCurrentUser
    static var station: URL {
        if let dir = ProcessInfo.processInfo.environment["KYBERNOW_STATION_DIR"], !dir.isEmpty { return URL(fileURLWithPath: dir) }
        return home.appendingPathComponent("Library/Application Support/KyberNow/Station")
    }
    static var admin: URL { station.appendingPathComponent("admin") }
    static var record: URL { station.appendingPathComponent("kybernow.json") }
    static func plist(_ label: String) -> URL { home.appendingPathComponent("Library/LaunchAgents/\(label).plist") }
    /// Exécutables de l'app : celle qui contient l'icône.
    static func exe(_ name: String) -> URL { Bundle.main.bundleURL.appendingPathComponent("Contents/MacOS/\(name)") }
}

// MARK: - launchd
//
// Compilée avec ESSAI (server/macos/menubar/essai.sh), l'icône ne touche à
// aucun service : la vraie Station du Mac continue sans elle.

@discardableResult
func launch(_ program: String, _ args: [String]) -> (Int32, String) {
    let p = Process()
    p.executableURL = URL(fileURLWithPath: program)
    p.arguments = args
    let pipe = Pipe()
    p.standardOutput = pipe
    p.standardError = pipe
    do { try p.run() } catch { return (-1, "\(error)") }
    let data = pipe.fileHandleForReading.readDataToEndOfFile()
    p.waitUntilExit()
    return (p.terminationStatus, String(decoding: data, as: UTF8.self))
}

let domain = "gui/\(getuid())"

/// Noms lus par `StationView`.
enum ServiceState: String { case running, stopped, starting, missing }

func serviceState(_ label: String) -> ServiceState {
    #if ESSAI
    return ProcessInfo.processInfo.environment["KYBERNOW_ESSAI_KYBER"].flatMap(ServiceState.init) ?? .running
    #else
    let (code, out) = launch("/bin/launchctl", ["print", "\(domain)/\(label)"])
    if code != 0 { return FileManager.default.fileExists(atPath: Paths.plist(label).path) ? .stopped : .missing }
    let state = out.split(separator: "\n").map { $0.trimmingCharacters(in: .whitespaces) }.first { $0.hasPrefix("state = ") }?.dropFirst(8) ?? ""
    switch state {
    case "running": return .running
    case "spawn scheduled", "xpcproxy": return .starting
    default: return .stopped
    }
    #endif
}

func startService(_ label: String) {
    #if ESSAI
    return
    #else
    if launch("/bin/launchctl", ["print", "\(domain)/\(label)"]).0 != 0 {
        launch("/bin/launchctl", ["bootstrap", domain, Paths.plist(label).path])
    }
    launch("/bin/launchctl", ["kickstart", "\(domain)/\(label)"])
    #endif
}

func stopService(_ label: String) {
    #if ESSAI
    return
    #else
    if launch("/bin/launchctl", ["print", "\(domain)/\(label)"]).0 == 0 {
        launch("/bin/launchctl", ["bootout", "\(domain)/\(label)"])
    }
    #endif
}

func restartService(_ label: String) {
    #if ESSAI
    return
    #else
    if launch("/bin/launchctl", ["print", "\(domain)/\(label)"]).0 == 0 {
        launch("/bin/launchctl", ["kickstart", "-k", "\(domain)/\(label)"])
    } else {
        startService(label)
    }
    #endif
}

/// « Démarrer avec le Mac » : `RunAtLoad` des trois services, et leur
/// `KeepAlive` (`SuccessfulExit` les fait démarrer à lui seul, quoi que dise
/// `RunAtLoad`), comme Admin (`autostart.rs`).
func startsWithMac() -> Bool {
    guard let data = try? Data(contentsOf: Paths.plist(Labels.kyber)),
          let plist = try? PropertyListSerialization.propertyList(from: data, format: nil) as? [String: Any] else { return false }
    return startsAtLoad(plist)
}

func startsAtLoad(_ plist: [String: Any]) -> Bool {
    if plist["RunAtLoad"] as? Bool ?? false { return true }
    if let keep = plist["KeepAlive"] as? [String: Any] { return keep["SuccessfulExit"] != nil }
    return plist["KeepAlive"] as? Bool ?? false
}

/// Coupé : relancé après un plantage seulement, jamais lancé à l'ouverture de session.
func startingAtLoad(_ plist: [String: Any], _ on: Bool) -> [String: Any] {
    var plist = plist
    plist["RunAtLoad"] = on
    if plist["KeepAlive"] != nil { plist["KeepAlive"] = on ? ["SuccessfulExit": false] : ["Crashed": true] }
    return plist
}

func setStartsWithMac(_ on: Bool) {
    #if ESSAI
    return
    #else
    for label in Labels.all {
        let url = Paths.plist(label)
        guard let data = try? Data(contentsOf: url),
              let plist = try? PropertyListSerialization.propertyList(from: data, format: nil) as? [String: Any] else { continue }
        if let out = try? PropertyListSerialization.data(fromPropertyList: startingAtLoad(plist, on), format: .xml, options: 0) {
            try? out.write(to: url, options: .atomic)
        }
    }
    // Noté aussi dans kybernow.json (réinstallation).
    if var record = readRecord() {
        record["start_with_mac"] = on
        if let out = try? JSONSerialization.data(withJSONObject: record, options: [.prettyPrinted, .sortedKeys]) {
            try? out.write(to: Paths.record, options: .atomic)
        }
    }
    #endif
}

// MARK: - Admin

func readRecord() -> [String: Any]? {
    guard let data = try? Data(contentsOf: Paths.record) else { return nil }
    return (try? JSONSerialization.jsonObject(with: data)) as? [String: Any]
}

var consolePort: Int? { readRecord()?["console_port"] as? Int }

func adminURL(_ page: String = "") -> URL? {
    guard let port = consolePort else { return nil }
    return URL(string: "https://localhost:\(port)/\(page.isEmpty ? "" : "#/\(page)")")
}

/// Pourquoi une demande n'a pas abouti, en clair.
struct Refusal: Error {
    let text: String
    init(_ text: String) { self.text = text }
}

/// Client d'Admin : n'accepte que le certificat dont l'empreinte est notée
/// dans `kybernow.json` (`console_fingerprint`, « sha256:aa:bb:… »).
final class AdminClient: NSObject, URLSessionDelegate {
    private lazy var session = URLSession(configuration: .ephemeral, delegate: self, delegateQueue: nil)

    private func pinned() -> Data? {
        guard let text = readRecord()?["console_fingerprint"] as? String else { return nil }
        let hex = text.replacingOccurrences(of: "sha256:", with: "").replacingOccurrences(of: ":", with: "")
        var bytes = [UInt8]()
        var i = hex.startIndex
        while i < hex.endIndex, let j = hex.index(i, offsetBy: 2, limitedBy: hex.endIndex) {
            guard let b = UInt8(hex[i..<j], radix: 16) else { return nil }
            bytes.append(b)
            i = j
        }
        return bytes.count == 32 ? Data(bytes) : nil
    }

    func urlSession(_ session: URLSession, didReceive challenge: URLAuthenticationChallenge,
                    completionHandler: @escaping (URLSession.AuthChallengeDisposition, URLCredential?) -> Void) {
        guard challenge.protectionSpace.authenticationMethod == NSURLAuthenticationMethodServerTrust,
              let trust = challenge.protectionSpace.serverTrust,
              let chain = SecTrustCopyCertificateChain(trust) as? [SecCertificate], let leaf = chain.first,
              let expected = pinned() else {
            completionHandler(.cancelAuthenticationChallenge, nil)
            return
        }
        let der = SecCertificateCopyData(leaf) as Data
        if Data(SHA256.hash(data: der)) == expected {
            completionHandler(.useCredential, URLCredential(trust: trust))
        } else {
            completionHandler(.cancelAuthenticationChallenge, nil)
        }
    }

    private var token: String {
        (try? String(contentsOf: Paths.admin.appendingPathComponent("local-token"), encoding: .utf8))?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
    }

    /// L'état de l'ordinateur ; `nil` si Admin ne répond pas. Appel bloquant (fil de fond).
    func state() -> [String: Any]? {
        guard case .success(let value) = ask("GET", "/api/local/state", timeout: 4) else { return nil }
        return value as? [String: Any]
    }

    /// Admin a-t-il un mot de passe ? (`GET /api/session`, sans compte)
    func configured() -> Bool? {
        guard case .success(let value) = ask("GET", "/api/session", timeout: 4) else { return nil }
        return (value as? [String: Any])?["configured"] as? Bool
    }

    /// Une demande à Admin (`StationView.command`), appel bloquant (fil de
    /// fond). Un refus donne son message, déjà dans la langue de l'icône.
    func ask(_ method: String, _ path: String, body: Any? = nil, timeout: TimeInterval = 30) -> Result<Any, Refusal> {
        guard let port = consolePort, let url = URL(string: "https://127.0.0.1:\(port)\(path)") else { return .failure(Refusal(t("error.noAdmin"))) }
        var request = URLRequest(url: url, timeoutInterval: timeout)
        request.httpMethod = method
        request.setValue(token, forHTTPHeaderField: "x-kyber-local")
        // Admin refuse sans lui les appels qui changent quelque chose (comme l'icône Windows).
        request.setValue("1", forHTTPHeaderField: "x-kyber-admin")
        request.setValue(lang == .fr ? "fr" : "en", forHTTPHeaderField: "Accept-Language")
        if let body, let data = try? JSONSerialization.data(withJSONObject: body) {
            request.httpBody = data
            request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        }
        let done = DispatchSemaphore(value: 0)
        var result: Result<Any, Refusal> = .failure(Refusal(t("error.noAdmin")))
        session.dataTask(with: request) { data, response, error in
            let value = data.flatMap { try? JSONSerialization.jsonObject(with: $0, options: [.fragmentsAllowed]) }
            if let code = (response as? HTTPURLResponse)?.statusCode {
                if code < 400 {
                    result = .success(value ?? NSNull())
                } else {
                    result = .failure(Refusal((value as? [String: Any])?["error"] as? String ?? t("error.askFailed", ["error": code])))
                }
            } else if let error {
                result = .failure(Refusal(t("error.askFailed", ["error": error.localizedDescription])))
            }
            done.signal()
        }.resume()
        _ = done.wait(timeout: .now() + timeout + 1)
        return result
    }
}
