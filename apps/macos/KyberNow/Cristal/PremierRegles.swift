// Le premier lancement, sans dessin : quelle page, quand chercher sur le réseau,
// et la copie dans Applications. Essai : apps/macos/tests/clock.

import AppKit
import KyberKit

@MainActor
final class FirstRun: ObservableObject {
    enum Page: Equatable { case copy, network, refused, account, computers }

    @Published private(set) var page: Page?
    /// « Continuer » : macOS pose sa question.
    @Published private(set) var asking = false
    /// L'app peut chercher sur le réseau.
    @Published private(set) var searches: Bool
    private let defaults: UserDefaults
    private let demo: Bool
    private static let key = "localNetworkAnnounced"

    init(defaults: UserDefaults, demo: Bool) {
        (self.defaults, self.demo) = (defaults, demo)
        searches = demo || defaults.bool(forKey: Self.key)
    }

    /// Lancée depuis l'image disque, ou d'une copie que macOS isole.
    static func onDiskImage(_ url: URL = Bundle.main.bundleURL) -> Bool {
        url.path.hasPrefix("/Volumes/") && (try? url.resourceValues(forKeys: [.volumeIsReadOnlyKey]))?.volumeIsReadOnly == true || url.path.contains("/AppTranslocation/")
    }

    /// Une app d'essai ne prend jamais la place de l'app de tous les jours : la copie ne se propose pas.
    static func offersCopy(_ url: URL = Bundle.main.bundleURL, trial: Bool = AppSpace.isTrial) -> Bool { !trial && onDiskImage(url) }

    /// Faux : ce n'est pas un premier lancement.
    func begin(fresh: Bool, onDiskImage: Bool) -> Bool {
        if !fresh { announced() }
        guard page == nil, !demo, onDiskImage || !searches else { return page != nil }
        page = onDiskImage ? .copy : .network
        return true
    }

    func go(_ p: Page) { page = p }

    /// Après « Pas maintenant » : la suite, si elle n'a pas été vue.
    func skipCopy() { page = searches ? nil : .network }

    private var waiting: (() -> Void)?

    /// Tout ce qui parle au réseau local à l'accueil : tout de suite, ou dès que la question est annoncée.
    func whenAllowed(_ start: @escaping () -> Void) {
        if searches { start() } else { waiting = start }
    }

    private func announced() {
        searches = true
        if !demo { defaults.set(true, forKey: Self.key) }
        waiting?()
        waiting = nil
    }

    /// `denied` : ce que dit la recherche. Une réponse tarde : on avance, l'écran
    /// suivant ne dépend pas d'elle.
    func ask(start: () -> Void, denied: @escaping () -> Bool, pace: Duration = .milliseconds(500)) {
        guard !asking else { return }
        asking = true
        announced()
        start()
        Task {
            var refusals = 0
            for i in 0 ..< 16 where page == .network {
                try? await Task.sleep(for: pace)
                refusals = denied() ? refusals + 1 : 0
                if refusals == 5 || i >= 2 && refusals == 0 { break }
            }
            asking = false
            if page == .network { page = denied() ? .refused : .account }
        }
    }

    func finish() { page = nil }

    /// Un lien passe devant : ces pages reviennent après lui, si rien n'a été ajouté.
    func leave() { page = nil }

    #if DEBUG
    func pose(_ p: Page?) { page = p }
    #endif
}

/// La part éclairée du bloc, écran par écran.
extension FirstRun.Page {
    var part: Double { switch self { case .copy, .refused: 0.12; case .network: 0.25; case .account: 0.55; case .computers: 1 } }
}

/// « Copier dans Applications » : la copie, puis elle s'ouvre à la place de celle-ci.
@MainActor
enum AppCopy {
    static func toApplications(from source: URL = Bundle.main.bundleURL, folder: URL = URL(fileURLWithPath: "/Applications"), opens: Bool = true, failed: @escaping (String) -> Void) {
        let target = folder.appendingPathComponent("KyberNow Link.app"), files = FileManager.default
        let open = NSRunningApplication.runningApplications(withBundleIdentifier: Bundle(url: target)?.bundleIdentifier ?? "").contains { $0.bundleURL?.standardizedFileURL == target.standardizedFileURL }
        Task.detached {
            do {
                guard !open else { throw Refusal.open }
                if let v = newer(target, than: source) { throw Refusal.newer(v) }
                guard replaces(source, target) else { throw CocoaError(.fileWriteFileExists, userInfo: [NSFilePathErrorKey: target.path]) }
                // À côté d'abord : une copie interrompue ne laisse pas une app à moitié écrite.
                let part = folder.appendingPathComponent(".KyberNow Link \(UUID().uuidString).app")
                defer { try? files.removeItem(at: part) }
                try files.copyItem(at: source, to: part)
                if signed(part) { release(part) }
                try swap(part, target)
                await MainActor.run {
                    guard opens else { return }
                    let c = NSWorkspace.OpenConfiguration()
                    c.createsNewApplicationInstance = true
                    NSWorkspace.shared.openApplication(at: target, configuration: c) { _, e in
                        DispatchQueue.main.async { if let e { failed(e.localizedDescription) } else { NSApp.terminate(nil) } }
                    }
                }
            } catch { await MainActor.run { failed(error.localizedDescription) } }
        }
    }

    /// Pourquoi l'app d'Applications reste en place.
    enum Refusal: LocalizedError {
        case open, newer(String)
        var errorDescription: String? {
            switch self {
            case .open: String(localized: "KyberNow Link est déjà ouverte depuis Applications. Quittez-la, puis recommencez.")
            case let .newer(v): String(localized: "Applications contient déjà une version plus récente, la \(v). Ouvrez-la à la place de celle-ci.")
            }
        }
    }

    /// La version de `target` si elle dépasse celle de `source`.
    nonisolated static func newer(_ target: URL, than source: URL) -> String? {
        func read(_ u: URL, _ k: String) -> String { NSDictionary(contentsOf: u.appendingPathComponent("Contents/Info.plist"))?[k] as? String ?? "" }
        for k in ["CFBundleShortVersionString", "CFBundleVersion"] {
            switch read(target, k).compare(read(source, k), options: .numeric) {
            case .orderedDescending: return read(target, "CFBundleShortVersionString")
            case .orderedAscending: return nil
            case .orderedSame: continue
            }
        }
        return nil
    }

    /// Celle d'avant va à la Corbeille, jamais effacée ; si la nouvelle ne peut pas prendre sa place, elle y revient.
    nonisolated static func swap(_ part: URL, _ target: URL, move: (URL, URL) throws -> Void = { try FileManager.default.moveItem(at: $0, to: $1) }) throws {
        let files = FileManager.default
        var old: NSURL?
        if files.fileExists(atPath: target.path) { try files.trashItem(at: target, resultingItemURL: &old) }
        do { try move(part, target) } catch {
            if let old = old as URL? { try? files.moveItem(at: old, to: target) }
            throw error
        }
    }

    /// Seulement une app du même identifiant, jamais une app d'essai.
    nonisolated static func replaces(_ source: URL, _ target: URL) -> Bool {
        let mine = Bundle(url: source)?.bundleIdentifier
        if mine?.hasSuffix(".essai") == true { return false }
        return !FileManager.default.fileExists(atPath: target.path) || mine != nil && mine == Bundle(url: target)?.bundleIdentifier
    }

    /// La copie est entière, et signée.
    nonisolated static func signed(_ app: URL) -> Bool {
        var code: SecStaticCode?
        guard SecStaticCodeCreateWithPath(app as CFURL, [], &code) == errSecSuccess, let code else { return false }
        return SecStaticCodeCheckValidity(code, SecCSFlags(rawValue: kSecCSCheckAllArchitectures | kSecCSCheckNestedCode | kSecCSStrictValidate), nil) == errSecSuccess
    }

    /// macOS vient d'accepter cette app, ouverte depuis l'image disque. Gardée, la marque « téléchargée »
    /// ferait ouvrir la copie d'un dossier caché, et la page « Copiez » reviendrait sans fin.
    private nonisolated static func release(_ app: URL) {
        let all = FileManager.default.enumerator(at: app, includingPropertiesForKeys: nil)?.compactMap { ($0 as? URL)?.path } ?? []
        for path in [app.path] + all { removexattr(path, "com.apple.quarantine", XATTR_NOFOLLOW) }
    }
}
