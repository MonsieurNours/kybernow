// Ordinateurs publiés dans iCloud : l'Apple TV, l'iPhone et l'iPad connectés
// au même compte les récupèrent avec leurs accès, sans rien taper (CloudSync
// de l'app Apple TV, repris par l'app iPhone et iPad).
//
// La liste va dans le magasin clé-valeur d'iCloud (clé « hosts », tableau JSON
// de CloudHost), les mots de passe dans le Trousseau iCloud (éléments
// synchronisables, service « fr.leslignesclaires.kybernow.cloud », compte =
// identifiant de l'ordinateur). L'élément local du Trousseau reste la
// référence sur ce Mac ; la copie iCloud le suit.
//
// Les consoles PlayStation vont dans les deux sens, sous le même réglage
// (docs/playstation.md, « Plusieurs appareils ») : `PlayStationCloud`,
// commun aux apps Apple, branché ici.
//
// Il faut les droits iCloud (magasin clé-valeur, groupe du Trousseau), donc un
// profil de provisionnement : une app signée sans eux ne publie rien et le dit
// dans ses réglages.

import AppKit
import Foundation
import KyberKit
import Security
import SystemConfiguration

/// Format partagé avec l'app Apple TV (apps/tvos/KyberNowTV/CloudSync.swift).
struct CloudHost: Codable, Equatable {
    var id: UUID
    var name: String
    var address: String
    var consolePort: UInt16
    var username: String
    var streamPort: UInt16?
    var consoleFingerprint: String?
    /// Cartes réseau pour le réveil par le réseau, apprises par le Mac
    /// (absentes d'une liste publiée par une version précédente).
    var wake: [WakeTarget]?
    /// Le relais de l'ordinateur (`info.relay`, docs/relais.md), appris par le
    /// Mac : l'iPhone et l'iPad s'en servent hors de chez soi sans l'avoir vu
    /// sur ce réseau (absent d'une liste publiée par une version précédente).
    var relay: RelayInfo?
    /// Appareil qui l'a publié (« Mac de Léa »).
    var from: String?

    init(_ h: Host, from: String) {
        id = h.id
        name = h.name
        address = h.address
        consolePort = h.consolePort
        username = h.username
        streamPort = h.streamPort
        consoleFingerprint = h.consoleFingerprint
        // La liste d'iCloud n'est pas le trousseau : le billet de réveil, un
        // secret, reste sur ce Mac. Chaque appareil reçoit le sien de l'ordinateur.
        wake = h.wake?.map { $0.withoutPass }
        relay = h.relay
        self.from = from
    }
}

@MainActor
final class CloudPublisher: ObservableObject {
    enum State: Equatable {
        case off
        /// Version signée sans les droits iCloud.
        case unavailable
        case published(Int)
        case failed(String)
    }

    @Published private(set) var state: State = .off
    /// « Synchroniser avec iCloud », actif par défaut.
    @Published var enabled: Bool {
        didSet {
            guard enabled != oldValue else { return }
            UserDefaults.standard.set(enabled, forKey: Self.enabledKey)
            enabled ? publish(hosts) : withdraw()
            enabled ? consoles?.sync() : consoles?.forget()
        }
    }
    /// Aucun compte iCloud sur ce Mac : la liste attend localement.
    @Published private(set) var signedOut = FileManager.default.ubiquityIdentityToken == nil

    private static let enabledKey = "icloudSync"
    /// Ordinateurs que ce Mac a publiés : les autres, venus d'ailleurs, restent.
    private static let publishedKey = "icloudPublished"
    private static let listKey = "hosts"
    private let store = NSUbiquitousKeyValueStore.default
    private var hosts: [Host] = []
    /// Mots de passe déjà recopiés dans le Trousseau iCloud depuis le lancement.
    private var copied: Set<UUID> = []
    private var observers: [NSObjectProtocol] = []

    /// Les deux droits sont là (profil de provisionnement avec iCloud).
    static let entitled: Bool = {
        guard let task = SecTaskCreateFromSelf(nil) else { return false }
        return ["com.apple.developer.ubiquity-kvstore-identifier", "keychain-access-groups"].allSatisfy {
            SecTaskCopyValueForEntitlement(task, $0 as CFString, nil) != nil
        }
    }()

    init() {
        UserDefaults.standard.register(defaults: [Self.enabledKey: true])
        enabled = UserDefaults.standard.bool(forKey: Self.enabledKey)
        guard Self.entitled else { return }
        let center = NotificationCenter.default
        // Liste réécrite ailleurs (un autre Mac, un changement de compte) : on
        // y remet ce Mac si besoin.
        observers.append(center.addObserver(forName: NSUbiquitousKeyValueStore.didChangeExternallyNotification, object: store, queue: .main) { [weak self] note in
            let reason = note.userInfo?[NSUbiquitousKeyValueStoreChangeReasonKey] as? Int
            Task { @MainActor in
                guard let self else { return }
                if reason == NSUbiquitousKeyValueStoreAccountChange { self.copied = [] }
                // Les consoles : `PlayStationCloud` écoute la même notification.
                if self.enabled { self.publish(self.hosts) }
            }
        })
        observers.append(center.addObserver(forName: .NSUbiquityIdentityDidChange, object: nil, queue: .main) { [weak self] _ in
            Task { @MainActor in
                guard let self else { return }
                self.signedOut = FileManager.default.ubiquityIdentityToken == nil
                self.copied = []
                self.consoles?.forget()
                if self.enabled {
                    self.publish(self.hosts)
                    self.consoles?.schedule()
                }
            }
        })
        store.synchronize()
    }

    /// Nom de ce Mac, montré sur l'Apple TV (« Depuis MacBook Pro de Léa »).
    private var deviceName: String {
        (SCDynamicStoreCopyComputerName(nil, nil) as String?) ?? "Mac"
    }

    /// Après chaque changement des ordinateurs (HostStore.didSave), et au lancement.
    func publish(_ hosts: [Host]) {
        // Les ordinateurs d'un compte restent sur cet appareil, quel que soit
        // l'appelant (au lancement aussi, MAC-04).
        let hosts = hosts.filter { $0.account == nil }
        self.hosts = hosts
        guard enabled else { state = .off; return }
        guard Self.entitled else { state = .unavailable; return }

        let mine = Set(hosts.map(\.id))
        let before = published
        // Retirés de ce Mac : plus dans la liste ni dans le Trousseau iCloud.
        let removed = before.subtracting(mine)
        removed.forEach { copied.remove($0) }
        // Les mots de passe à recopier, lus ici (en mémoire après la première
        // lecture) ; le Trousseau iCloud, synchrone et parfois lent, est écrit
        // sur sa propre file, jamais sur le fil principal (MAC-25).
        let pending = hosts.filter { !copied.contains($0.id) }.compactMap { host in
            Keychain.get(host.id).map { (id: host.id, name: host.name, password: $0) }
        }
        pending.forEach { copied.insert($0.id) }

        let from = deviceName
        let others = cloudList.filter { !mine.contains($0.id) && !before.contains($0.id) }
        write(others + hosts.map { CloudHost($0, from: from) })
        published = mine
        state = .published(hosts.count)
        guard !removed.isEmpty || !pending.isEmpty else { return }
        Self.keychain.async {
            removed.forEach(CloudKeychain.delete)
            // Un mot de passe refusé n'empêche pas la liste de partir : réessayé
            // au prochain changement.
            var refused: [UUID] = []
            var failure: OSStatus?
            for item in pending {
                let status = CloudKeychain.set(item.password, for: item.id)
                guard status != errSecSuccess else { continue }
                KyberLog.app.error("Trousseau iCloud : \(status, privacy: .public) pour \(item.name, privacy: .public)")
                refused.append(item.id)
                failure = status
            }
            guard let failure else { return }
            DispatchQueue.main.async { [weak self] in
                guard let self else { return }
                refused.forEach { self.copied.remove($0) }
                self.state = .failed(CloudKeychain.message(failure))
            }
        }
    }

    /// Écritures dans le Trousseau iCloud, dans l'ordre, hors du fil principal.
    nonisolated static let keychain = DispatchQueue(label: "fr.leslignesclaires.kybernow.icloud-keychain", qos: .utility)

    /// Nouveau mot de passe d'un ordinateur : recopié dans le Trousseau
    /// iCloud au lieu d'être tenu pour déjà fait (MAC-13).
    func passwordChanged(_ id: UUID) {
        copied.remove(id)
        if enabled { publish(hosts) }
    }

    /// Synchro coupée : ce Mac retire ses ordinateurs et leurs mots de passe
    /// d'iCloud (l'Apple TV garde ceux qu'elle a déjà ajoutés).
    private func withdraw() {
        state = .off
        guard Self.entitled else { return }
        let mine = published
        Self.keychain.async { mine.forEach(CloudKeychain.delete) }
        write(cloudList.filter { !mine.contains($0.id) })
        published = []
        copied = []
    }

    // MARK: - Consoles PlayStation

    private var consoles: PlayStationCloud?

    /// Les comptes PlayStation et leurs associations, dans les deux sens.
    func attach(playstation store: PlayStationStore) {
        guard Self.entitled else { return }
        let cloud = PlayStationCloud(store: store) { [weak self] in self?.enabled == true }
        cloud.onKeychainError = { [weak self] in self?.state = .failed(CloudKeychain.message($0)) }
        consoles = cloud
        // Le Trousseau iCloud arrive parfois après la liste : revu au retour au premier plan.
        observers.append(NotificationCenter.default.addObserver(forName: NSApplication.didBecomeActiveNotification, object: nil, queue: .main) { [weak self] _ in
            Task { @MainActor in self?.consoles?.schedule() }
        })
        cloud.sync()
    }

    private var cloudList: [CloudHost] {
        guard let data = store.data(forKey: Self.listKey) else { return [] }
        return (try? JSONDecoder().decode([CloudHost].self, from: data)) ?? []
    }

    private func write(_ list: [CloudHost]) {
        guard list != cloudList, let data = try? JSONEncoder().encode(list) else { return }
        store.set(data, forKey: Self.listKey)
        store.synchronize()
    }

    private var published: Set<UUID> {
        get { Set((UserDefaults.standard.stringArray(forKey: Self.publishedKey) ?? []).compactMap(UUID.init)) }
        set { UserDefaults.standard.set(newValue.map(\.uuidString), forKey: Self.publishedKey) }
    }
}

/// Mots de passe dans le Trousseau iCloud (Trousseau à protection des données,
/// éléments synchronisables), lus par l'Apple TV.
enum CloudKeychain {
    private static let service = "fr.leslignesclaires.kybernow.cloud"

    private static func query(_ id: UUID) -> [String: Any] {
        [kSecClass as String: kSecClassGenericPassword,
         kSecAttrService as String: service,
         kSecAttrAccount as String: id.uuidString,
         kSecAttrSynchronizable as String: true,
         kSecUseDataProtectionKeychain as String: true]
    }

    static func get(_ id: UUID) -> String? {
        var q = query(id)
        q[kSecReturnData as String] = true
        q[kSecMatchLimit as String] = kSecMatchLimitOne
        var out: CFTypeRef?
        guard SecItemCopyMatching(q as CFDictionary, &out) == errSecSuccess, let data = out as? Data else { return nil }
        return String(data: data, encoding: .utf8)
    }

    /// Écrit seulement si le mot de passe a changé.
    static func set(_ password: String, for id: UUID) -> OSStatus {
        if let current = get(id) {
            if current == password { return errSecSuccess }
            return SecItemUpdate(query(id) as CFDictionary, [kSecValueData as String: Data(password.utf8)] as CFDictionary)
        }
        var item = query(id)
        item[kSecValueData as String] = Data(password.utf8)
        item[kSecAttrLabel as String] = "KyberNow (iCloud)"
        // Synchronisable : pas d'accès réservé à cet appareil.
        item[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlock
        return SecItemAdd(item as CFDictionary, nil)
    }

    static func delete(_ id: UUID) {
        SecItemDelete(query(id) as CFDictionary)
    }

    static func message(_ status: OSStatus) -> String {
        switch status {
        case errSecMissingEntitlement: return String(localized: "Trousseau iCloud refusé : droit keychain-access-groups absent du profil.")
        case errSecInteractionNotAllowed: return String(localized: "Trousseau verrouillé : les mots de passe partiront à son ouverture.")
        default: return String(localized: "Trousseau iCloud : erreur \(status).")
        }
    }
}
