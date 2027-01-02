// Comptes KyberNow dans l'app (docs/comptes.md, lot 3 ; textes :
// docs/link-ui.md, « Comptes KyberNow ») : les comptes connectés sur cet
// appareil (plusieurs relais possibles), leurs ordinateurs à l'accueil avec les
// mêmes cartes que les autres, un ordinateur une fois, la pastille d'origine,
// la console et la session d'un ordinateur du compte. Commun au Mac, à
// l'iPhone, à l'iPad et à l'Apple TV ; chaque app dessine ses écrans (accueil
// sans ordinateur, réglages « Comptes », code de l'Apple TV).
//
// - Chaque compte est gardé entier (jeton compris) dans le Trousseau de cet
//   appareil, jamais dans iCloud : c'est la session de l'appareil
//   (`kSecAttrSynchronizable` faux). La dernière liste d'ordinateurs de chaque
//   compte, rien de secret, est dans les préférences (avec les empreintes
//   d'Admin déjà vues : le relais ne les donne que pour une Station connectée).
// - La liste est relue au lancement, au retour au premier plan, après la
//   connexion, et une fois par minute au plus pendant le sondage de l'accueil.
// - Un ordinateur du compte est un `Host` (`account`), sans mot de passe : ses
//   réglages et ses statistiques sont gardés comme ceux des autres ; il ne
//   part ni dans iCloud ni vers l'Apple TV (HostStore.save).
// - Réglages synchronisés (docs/comptes.md, « Réglages synchronisés » ;
//   apps/core/README.md) : le profil, le format, le 4:4:4, le débit, le HDR et,
//   sur Mac, le mode immersif de chaque ordinateur du compte (et d'un appairé
//   qu'un compte donne aussi) suivent la personne. Lus avec la liste des
//   ordinateurs et avant une session, appliqués quand ils sont plus récents
//   que ceux déjà appliqués ; envoyés (les clés changées seulement) quand un
//   de ces réglages change (`HostStore.update`). Interrupteur dans les
//   réglages de l'app, allumé par défaut, gardé sur l'appareil.
// - La création, le mot de passe et la suppression du compte se font sur la
//   page du compte (App Store, règle 5.1.1(v)) : l'app n'en crée pas.

import Combine
import Foundation
import KyberKit
import Security
#if os(macOS)
import AppKit
#else
import UIKit
#endif
#if os(iOS) || os(macOS)
import AuthenticationServices
#endif

/// Un ordinateur d'un compte KyberNow, gardé avec lui (`Host.account`) : le
/// compte qui le donne, son relais et sa Station chez ce relais.
struct AccountLink: Codable, Hashable {
    /// `KyberAccount.key`.
    var key: String
    var relay: String
    var station: String
}

// MARK: - Textes

/// Les textes des comptes (docs/link-ui.md, « Comptes KyberNow ») ; les refus
/// et les pastilles viennent du cœur.
enum AccountText {
    /// Accueil sans ordinateur.
    static var findTitle: String { String(localized: "Retrouvez vos ordinateurs") }
    static var findText: String {
        String(localized: "Avec un compte KyberNow, vos ordinateurs et ceux qu'on vous a ouverts arrivent ici, où que vous soyez.")
    }
    /// « Connecter un compte » : jamais « Se connecter » seul, qui veut dire un ordinateur.
    static var signIn: String { String(localized: "Connecter un compte") }
    /// « Connecter un compte » sur le dernier relais, sans compte, quand ce
    /// n'est pas share.kybernow.app ({relais} : tel que tapé, port compris ;
    /// docs/relais-prive-et-sso.md, 5).
    static func signInTo(_ relay: String) -> String { String(localized: "Se connecter à \(relay)") }
    /// Le titre de l'écran du code (téléviseurs).
    static var codeTitle: String { String(localized: "Connecter un compte KyberNow") }
    /// Aide sous le bouton : la fenêtre du système (iPhone, iPad, Mac).
    static var signInHelpWindow: String {
        String(localized: "La page du relais s'ouvre : mot de passe, passkey ou double authentification s'y font, jamais dans l'app. Pas encore de compte : « Créer un compte » sur cette page.")
    }
    /// Aide sous le bouton : le code (Apple TV).
    static var signInHelpCode: String { String(localized: "Un code s'affiche : vous l'approuvez depuis votre téléphone.") }
    /// Le séparateur, puis « Ajouter un ordinateur » et « Rejoindre avec un code ».
    static var withoutAccount: String { String(localized: "ou sans compte") }
    /// Pendant l'échange du retour de la fenêtre.
    static var signingIn: String { String(localized: "Connexion au compte…") }
    /// L'avis bref ({compte} : le nom, sinon l'e-mail).
    static func signedIn(_ account: String) -> String { String(localized: "Connecté à \(account).") }

    // Le code (Apple TV)
    static var stepScan: String { String(localized: "Scannez le QR code avec votre téléphone,") }
    static func stepOpen(_ address: String) -> String { String(localized: "ou ouvrez \(address) et entrez le code,") }
    static var stepConnect: String { String(localized: "puis touchez « Connecter ».") }
    static var qrLabel: String { String(localized: "QR code de connexion") }
    static func waiting(_ minutes: Int) -> String { String(localized: "En attente de votre téléphone… Le code change dans \(minutes) min.") }
    static func relay(_ relay: String) -> String { String(localized: "Relais : \(relay)") }
    static var newCode: String { String(localized: "Nouveau code") }

    // Un autre relais
    static var otherRelay: String { String(localized: "Un autre relais…") }
    static var otherRelayTitle: String { String(localized: "Un autre relais") }
    static var relayField: String { String(localized: "Relais") }
    /// L'exemple grisé du champ, dans la langue de l'app (TRANS-31).
    static var relayPlaceholder: String { String(localized: "relais.exemple.org:9443") }
    static var relayHelp: String { String(localized: "L'adresse du relais de votre compte, si ce n'est pas share.kybernow.app.") }
    static var continueLabel: String { String(localized: "Continuer") }
    /// Relais sans comptes à appareils approuvés (docs/link-ui.md, « Relais privé »).
    static var requestAccess: String { String(localized: "Demander l'accès") }

    // Code de cet appareil (Réglages de l'app › Comptes, en bas)
    static func deviceCode(_ code: String) -> String { String(localized: "Code de cet appareil : \(code)") }
    static var deviceCodeHelp: String {
        String(localized: "Pour un relais privé : son gestionnaire le compare avant d'accepter cet appareil.")
    }

    // Réglages de l'app
    static var section: String { String(localized: "Comptes") }
    static var sectionHelp: String { String(localized: "Créer un compte, changer son mot de passe ou le supprimer : sur la page du compte.") }
    static var manage: String { String(localized: "Gérer le compte") }
    /// Sous le QR code de « Gérer le compte », sur un téléviseur.
    static var manageScan: String { String(localized: "Scannez ce code avec votre téléphone pour ouvrir la page du compte.") }
    /// « Se déconnecter » d'un compte (« Sign out ») : une autre clé que celui d'une session (« Disconnect »).
    static var signOut: String { String(localized: "Se déconnecter du compte", defaultValue: "Se déconnecter") }
    static func signOutQuestion(_ account: String) -> String {
        String(localized: "Se déconnecter de \(account) ? Ses ordinateurs quittent cet appareil ; ceux que vous avez appairés restent.")
    }
    static var add: String { String(localized: "Ajouter un compte") }
    static var none: String { String(localized: "Aucun compte.") }

    // Le bouton du compte (accueil) et le menu de l'icône (docs/link-ui.md, « Bouton du compte »)
    /// Se déconnecter sans confirmation, puis la connexion sur le même relais.
    static var switchAccount: String { String(localized: "Changer de compte") }
    /// La ligne du menu de l'icône, et le libellé du bouton pour l'accessibilité (iPhone).
    static func menuAccount(_ name: String) -> String { String(localized: "Compte : \(name)") }
    /// Le nom à montrer sur le bouton : celui du compte, ou ceux des comptes.
    static func names(_ accounts: [KyberAccount]) -> String {
        ListFormatter.localizedString(byJoining: accounts.map(\.displayName))
    }
    /// Sur le bouton : les noms, coupés s'ils sont trop longs (le menu et
    /// l'accessibilité les disent en entier).
    static func buttonName(_ accounts: [KyberAccount]) -> String {
        let all = names(accounts)
        return all.count > 32 ? String(all.prefix(31)) + "…" : all
    }

    /// Le texte d'un refus : celui du cœur, en phrase.
    static func text(_ error: Error) -> String {
        let text = (error as? AccountError)?.message ?? error.localizedDescription
        return ShareText.sentence(text)
    }
}

// MARK: - Trousseau

/// Les comptes dans le Trousseau de cet appareil : jamais synchronisés par
/// iCloud (la session d'un appareil ne vaut que pour lui).
enum AccountKeychain {
    /// Le même service pour la clé de cet appareil (`DeviceKey`), sous un autre nom.
    fileprivate static let service = AppSpace.service + ".accounts"

    private static func query(_ key: String) -> [String: Any] {
        [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service, kSecAttrAccount as String: key,
         kSecAttrSynchronizable as String: false]
    }

    static func set(_ secret: String, for key: String) {
        var extra: [String: Any] = [:]
        #if !os(macOS)
        // Ni sauvegarde vers un autre appareil : la session reste à celui-ci.
        extra[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        #endif
        // Mis à jour sans effacer d'abord : un échec garde la session d'avant (MAC-14).
        let status = KeychainWrite.upsert(query(key), data: Data(secret.utf8), label: "KyberNow", extra: extra)
        if status != errSecSuccess { KyberLog.app.error("comptes : Trousseau, \(status, privacy: .public)") }
    }

    static func get(_ key: String) -> String? {
        var q = query(key)
        q[kSecReturnData as String] = true
        q[kSecMatchLimit as String] = kSecMatchLimitOne
        var out: CFTypeRef?
        guard SecItemCopyMatching(q as CFDictionary, &out) == errSecSuccess, let data = out as? Data else { return nil }
        return String(data: data, encoding: .utf8)
    }

    static func delete(_ key: String) {
        SecItemDelete(query(key) as CFDictionary)
    }
}

// MARK: - Clé de cet appareil

/// La clé Ed25519 de cet appareil (docs/relais-prive-et-sso.md, 3) : un
/// relais à appareils approuvés la reconnaît par son code (« KQ7M-4XPA »).
/// Sa graine est tirée une fois par le cœur et gardée dans le Trousseau de
/// cet appareil, à part des comptes, jamais synchronisée par iCloud ni
/// rendue à un autre appareil ; elle est réglée dans le cœur au démarrage de
/// l'app, avant tout relais ou tunnel (`install`).
enum DeviceKey {
    private static let service = AccountKeychain.service
    /// Ne ressemble à aucun compte (`relais|acc_…`).
    private static let item = "device-key"

    private static var query: [String: Any] {
        [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service, kSecAttrAccount as String: item,
         kSecAttrSynchronizable as String: false]
    }

    /// Au démarrage : la graine lue (ou tirée puis gardée), puis réglée dans le
    /// cœur avec le nom de l'appareil, celui que voient les comptes.
    @MainActor
    static func install() {
        guard let seed = seed() else { return }
        if !Accounts.setDeviceKey(seed: seed, name: AccountStore.deviceName) {
            KyberLog.app.error("appareil : clé refusée par le cœur")
        }
    }

    /// La graine gardée ; tirée et gardée la première fois. Un Trousseau
    /// fermé (avant le premier déverrouillage) ne donne pas lieu à une
    /// nouvelle graine : l'appareil garderait sinon deux codes.
    private static func seed() -> String? {
        #if DEBUG
        // Démonstration et essais sans écran : une clé d'un instant, jamais le Trousseau.
        if UserDefaults.standard.bool(forKey: "demo") { return Accounts.newDeviceSeed() }
        #endif
        var q = query
        q[kSecReturnData as String] = true
        q[kSecMatchLimit as String] = kSecMatchLimitOne
        var out: CFTypeRef?
        let status = SecItemCopyMatching(q as CFDictionary, &out)
        if status == errSecSuccess, let data = out as? Data, let seed = String(data: data, encoding: .utf8), !seed.isEmpty {
            return seed
        }
        guard status == errSecItemNotFound else {
            KyberLog.app.error("appareil : clé illisible dans le Trousseau, \(status, privacy: .public)")
            return nil
        }
        guard let seed = Accounts.newDeviceSeed(), !seed.isEmpty else { return nil }
        var extra: [String: Any] = [:]
        #if !os(macOS)
        // Lisible après le premier déverrouillage (lancement en arrière-plan
        // compris), sans sauvegarde vers un autre appareil : le code reste à
        // celui-ci. Sur Mac, le Trousseau de session, comme les comptes.
        extra[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        #endif
        let saved = KeychainWrite.upsert(query, data: Data(seed.utf8), label: "KyberNow", extra: extra)
        if saved != errSecSuccess { KyberLog.app.error("appareil : clé pas gardée dans le Trousseau, \(saved, privacy: .public)") }
        return seed
    }
}

// MARK: - Les comptes

@MainActor
final class AccountStore: ObservableObject {
    /// Les comptes connectés, dans l'ordre de leur connexion.
    @Published private(set) var accounts: [KyberAccount] = []
    /// La dernière liste d'ordinateurs de chaque compte (`KyberAccount.key`).
    @Published private(set) var computers: [String: [AccountComputer]] = [:]
    /// La pastille d'origine de chaque ordinateur de l'accueil, quand un
    /// compte est connecté (« Compte », « Appairé »…) ; vide sans compte.
    @Published private(set) var origins: [UUID: String] = [:]
    /// L'échange du retour de la fenêtre : « Connexion au compte… ».
    @Published private(set) var signingIn = false
    /// « Synchroniser les réglages des ordinateurs » : allumé par défaut,
    /// gardé sur cet appareil (jamais synchronisé). Coupé : ni lecture ni envoi.
    @Published var syncSettings: Bool {
        didSet {
            guard syncSettings != oldValue else { return }
            defaults.set(syncSettings, forKey: Self.syncKey)
            if syncSettings { Task { await refreshAll(force: true) } }
        }
    }
    /// Le relais du dernier compte connecté, sous sa forme normale
    /// (docs/relais-prive-et-sso.md, 5 « Dernier relais ») : noté à chaque
    /// connexion réussie, quel que soit le relais ; gardé dans les préférences
    /// de cet appareil seulement (jamais dans iCloud ; l'adresse seule).
    @Published private(set) var lastRelay: String?
    /// Un avis bref (« Connecté à {compte}. », un refus du cœur) : l'app le montre.
    var onNotice: ((String) -> Void)?
    /// La fin d'une connexion : connecté (vrai), ou fermée, refusée.
    var onSignIn: ((Bool) -> Void)?

    private unowned let hosts: HostStore
    private let defaults = UserDefaults.standard
    /// Les appairés qu'un compte donne aussi : leur pastille est celle du compte.
    private var linked: [UUID: AccountComputer] = [:]
    /// Les ordinateurs du compte vus sur le réseau (Bonjour, même empreinte
    /// d'Admin, ou une adresse connue qui a répondu) : leur adresse.
    private var seen: [UUID: Candidate] = [:]
    /// Ceux de `seen` joints à une adresse connue, sans Bonjour : Bonjour ne
    /// les retire pas, une console muette à cette adresse si (`lostOnNetwork`).
    private var reached: Set<UUID> = []
    /// Un essai des adresses connues en cours, par ordinateur.
    private var reaching: Set<UUID> = []
    /// La dernière adresse sur le réseau de chaque ordinateur du compte (`lanKey`).
    private var lan: [String: String] = [:]
    private var resolving: Set<String> = []
    /// Les dernières annonces Bonjour : revues quand un ordinateur du compte arrive.
    private var lastFound: [Discovery.Found] = []
    private var lastRefresh = Date.distantPast
    private var refreshing = false
    /// L'info d'un ordinateur du compte hors du réseau, demandée par le relais (2 min au plus).
    private var infoAsked: [UUID: Date] = [:]
    private var bag: Set<AnyCancellable> = []
    /// La connexion en cours, de la page du relais à la fin de l'échange.
    private let turn = SignInTurn()

    private static let keysKey = "accounts"
    private static let computersKey = "accountComputers"
    private static let syncKey = "accountSyncSettings"
    private static let syncedKey = "accountSyncedSettings"
    private static let appliedKey = "accountSyncedApplied"
    private static let pendingKey = "accountSyncedPending"
    private static let lastRelayKey = "accountLastRelay"
    /// La dernière adresse où chaque ordinateur du compte a répondu sur le
    /// réseau (`relais|station` → `https://hôte:port`), gardée sur cet appareil
    /// seulement (docs/comptes.md, « Sur le réseau ou « Hors de chez vous » »).
    private static let lanKey = "accountLanAddresses"

    // Réglages synchronisés, par compte (`KyberAccount.key`) puis par Station.
    /// La dernière liste lue du relais (ou rendue par un envoi).
    private var synced: [String: [SyncedSettings]] = [:]
    /// Le `updated_at` déjà appliqué (ou envoyé) de chaque ordinateur.
    private var applied: [String: [String: Int64]] = [:]
    /// Les changements pas encore reçus par le relais (relais muet) : renvoyés
    /// au rafraîchissement suivant, avant d'appliquer ce qui arrive.
    private var pending: [String: [String: SyncedKeys]] = [:]
    /// Un envoi en cours par ordinateur (`compte\u{1F}station`).
    private var pushing: Set<String> = []
    /// Des réglages reçus sont écrits : `HostStore.update` ne les renvoie pas.
    private var applyingSynced = false

    init(hosts: HostStore) {
        self.hosts = hosts
        syncSettings = UserDefaults.standard.object(forKey: Self.syncKey) as? Bool ?? true
        hosts.accounts = self
        // Démonstration : ni Trousseau ni relais.
        guard !hosts.demo else { return }
        load()
        lastRelay = defaults.string(forKey: Self.lastRelayKey).flatMap { $0.isEmpty ? nil : $0 }
        sync()
        // Un ordinateur appairé, ajouté, retiré ou dont l'empreinte change : l'accueil est refait.
        hosts.$hosts
            .map { $0.filter { $0.account == nil }.map { "\($0.id)|\($0.consoleFingerprint ?? "")|\($0.relay?.id ?? "")" } }
            .removeDuplicates()
            .receive(on: DispatchQueue.main)
            .sink { [weak self] _ in self?.sync() }
            .store(in: &bag)
        // Au retour au premier plan : la liste de chaque compte relue (une fois
        // par minute au plus : le Mac redevient actif à chaque clic dans l'app).
        #if os(macOS)
        let active = NSApplication.didBecomeActiveNotification
        #else
        let active = UIApplication.didBecomeActiveNotification
        #endif
        NotificationCenter.default.publisher(for: active)
            .sink { [weak self] _ in Task { await self?.refreshAll() } }
            .store(in: &bag)
        Task { await refreshAll(force: true) }
    }

    /// Des comptes sur plusieurs relais : « Compte · {relais} ».
    var severalRelays: Bool { Set(accounts.map(\.relay)).count > 1 }

    // MARK: Dernier relais (docs/relais-prive-et-sso.md, 5)

    /// Le dernier relais à proposer, tel qu'on le montre (port compris, sans
    /// empreinte) : sans compte connecté, et seulement quand ce n'est pas
    /// share.kybernow.app ; nil sinon (« Connecter un compte » de toujours).
    var lastRelayOffer: String? {
        guard accounts.isEmpty, !hosts.demo, let relay = lastRelay else { return nil }
        let label = relay.split(separator: "#", maxSplits: 1).first.map(String.init) ?? relay
        guard !label.isEmpty, label.lowercased() != Accounts.defaultRelay.lowercased() else { return nil }
        return label
    }

    /// Le bouton principal sans compte : « Se connecter à {relais} » sur le
    /// dernier relais, sinon « Connecter un compte ».
    #if DEBUG
    /// Vitrine : un compte connecté, sans relais.
    func setDemo(name: String, email: String) {
        let json = #"{"relay":"share.kybernow.app","token":"","account":{"id":"acc_vitrine","name":"\#(name)","email":"\#(email)"},"device":{"id":"dev_vitrine","name":"Mac"}}"#
        accounts = name.isEmpty ? [] : [KyberAccount(json: json)].compactMap { $0 }
    }
    #endif

    var signInTitle: String { lastRelayOffer.map(AccountText.signInTo) ?? AccountText.signIn }

    /// Le relais où mène ce bouton : le dernier relais proposé, sinon vide
    /// (share.kybernow.app). Le choix du relais (« Ajouter un compte »,
    /// « Un autre relais… ») reste dans les réglages de l'app.
    var signInRelay: String { lastRelayOffer == nil ? "" : lastRelay ?? "" }

    func account(_ key: String) -> KyberAccount? {
        accounts.first { $0.key == key }
    }

    /// L'ordinateur du compte de cet ordinateur de l'accueil (le sien, ou
    /// celui d'un appairé qu'un compte donne aussi).
    func computer(for host: Host) -> AccountComputer? {
        if let link = host.account {
            return accounts.lazy.flatMap { self.computers[$0.key] ?? [] }.first { $0.relay == link.relay && $0.station == link.station }
        }
        return linked[host.id]
    }

    // MARK: Garder

    private func load() {
        let keys = defaults.stringArray(forKey: Self.keysKey) ?? []
        accounts = keys.compactMap { AccountKeychain.get($0).flatMap(KyberAccount.init(json:)) }
        if let data = defaults.data(forKey: Self.computersKey), let list = try? JSONDecoder().decode([AccountComputer].self, from: data) {
            computers = Dictionary(grouping: list.filter { c in accounts.contains { $0.key == c.account } }, by: \.account)
        }
        if let raw = defaults.dictionary(forKey: Self.syncedKey) as? [String: [String]] {
            synced = raw.mapValues { $0.compactMap(SyncedSettings.init(json:)) }
        }
        if let data = defaults.data(forKey: Self.appliedKey), let a = try? JSONDecoder().decode([String: [String: Int64]].self, from: data) {
            applied = a
        }
        if let data = defaults.data(forKey: Self.pendingKey), let p = try? JSONDecoder().decode([String: [String: SyncedKeys]].self, from: data) {
            pending = p
        }
        lan = defaults.dictionary(forKey: Self.lanKey) as? [String: String] ?? [:]
    }

    private func saveSynced() {
        defaults.set(synced.mapValues { $0.map(\.json) }, forKey: Self.syncedKey)
        if let data = try? JSONEncoder().encode(applied) { defaults.set(data, forKey: Self.appliedKey) }
        if let data = try? JSONEncoder().encode(pending) { defaults.set(data, forKey: Self.pendingKey) }
    }

    private func saveKeys() {
        defaults.set(accounts.map(\.key), forKey: Self.keysKey)
    }

    private func saveComputers() {
        let list = accounts.flatMap { computers[$0.key] ?? [] }
        if let data = try? JSONEncoder().encode(list) { defaults.set(data, forKey: Self.computersKey) }
    }

    /// Un compte connecté (fenêtre du système, code de l'Apple TV) : gardé
    /// dans le Trousseau, ses ordinateurs demandés tout de suite.
    func add(_ account: KyberAccount) {
        AccountKeychain.set(account.secret, for: account.key)
        if let i = accounts.firstIndex(where: { $0.key == account.key }) {
            accounts[i] = account
        } else {
            accounts.append(account)
        }
        saveKeys()
        // Dernier relais : celui-ci, quel qu'il soit (share.kybernow.app remet « Connecter un compte »).
        if !account.relay.isEmpty {
            lastRelay = account.relay
            defaults.set(account.relay, forKey: Self.lastRelayKey)
        }
        KyberLog.app.notice("comptes : connecté sur \(account.relayLabel, privacy: .public)")
        onNotice?(AccountText.signedIn(account.displayName))
        Task { await refresh(account) }
    }

    /// Le compte oublié sur cet appareil (Trousseau compris) ; ses ordinateurs
    /// quittent l'accueil, les appairés restent.
    func forget(_ account: KyberAccount) {
        AccountKeychain.delete(account.key)
        accounts.removeAll { $0.key == account.key }
        computers[account.key] = nil
        // Ses réglages synchronisés partent avec lui (les réglages locaux restent).
        synced[account.key] = nil
        applied[account.key] = nil
        pending[account.key] = nil
        saveKeys()
        saveComputers()
        saveSynced()
        sync()
    }

    /// « Se déconnecter » (confirmé) : la session de l'appareil est fermée
    /// chez le relais, et le compte oublié même si le relais ne répond pas.
    func signOut(_ account: KyberAccount) {
        forget(account)
        Task {
            do {
                try await Accounts.signOut(account)
            } catch {
                KyberLog.app.notice("comptes : déconnexion sans réponse du relais (\(error.localizedDescription, privacy: .public))")
            }
        }
    }

    // MARK: Les ordinateurs du compte

    /// La liste de chaque compte, relue (une fois par minute au plus, tout de suite avec `force`).
    func refreshAll(force: Bool = false) async {
        guard !hosts.demo, !refreshing, !accounts.isEmpty, force || Date().timeIntervalSince(lastRefresh) > 60 else { return }
        refreshing = true
        lastRefresh = Date()
        for account in accounts { await refresh(account) }
        refreshing = false
    }

    func refresh(_ account: KyberAccount) async {
        do {
            let fresh = try await Accounts.computers(account)
            // Déconnecté entre-temps : rien à garder.
            guard self.account(account.key) != nil else { return }
            computers[account.key] = Accounts.rememberFingerprints(fresh: fresh, known: computers[account.key] ?? [])
            saveComputers()
            sync()
            // Les réglages synchronisés, avec la liste.
            await refreshSettings(account)
        } catch let e as AccountError where e.failure == .signedOut {
            // La session de l'appareil est fermée (page du compte, nouveau mot de passe).
            guard self.account(account.key) != nil else { return }
            forget(account)
            onNotice?(AccountText.text(e))
        } catch {
            // Relais muet : la dernière liste reste.
            KyberLog.app.notice("comptes : liste des ordinateurs non relue (\(error.localizedDescription, privacy: .public))")
        }
    }

    /// L'accueil refait : un ordinateur une fois (les appairés restent, avec la
    /// pastille du compte qui les a aussi), les ordinateurs des comptes
    /// ajoutés, mis à jour ou retirés, et les pastilles.
    func sync() {
        guard !hosts.demo else { return }
        let all = accounts.flatMap { computers[$0.key] ?? [] }
        let paired = hosts.hosts.filter { $0.account == nil }
        let merged = Accounts.merge(paired: paired.map { AccountPaired(id: $0.id.uuidString, fingerprint: $0.consoleFingerprint, station: $0.relay?.id) },
                                    computers: all)
        linked = Dictionary(merged.linked.compactMap { id, c in UUID(uuidString: id).map { ($0, c) } }, uniquingKeysWith: { a, _ in a })
        var list: [Host] = []
        for c in merged.added {
            var h = hosts.hosts.first { $0.account.map { $0.relay == c.relay && $0.station == c.station } ?? false }
                ?? Host(name: c.name, address: "", consolePort: Host.adminPort, username: "")
            if !c.name.isEmpty { h.name = c.name }
            h.account = AccountLink(key: c.account, relay: c.relay, station: c.station)
            if let fp = c.adminFingerprint { h.consoleFingerprint = fp }
            if let candidate = seen[h.id] {
                h.address = candidate.address
                h.consolePort = candidate.port
            }
            list.append(h)
        }
        hosts.setAccountHosts(list)
        // Les pastilles : seulement quand un compte est connecté.
        var next: [UUID: String] = [:]
        if !accounts.isEmpty {
            let several = severalRelays
            let pairedBadge = Accounts.originPaired
            for h in hosts.hosts {
                if let c = computer(for: h) {
                    next[h.id] = Accounts.origin(c, severalRelays: several)
                } else {
                    next[h.id] = pairedBadge
                }
            }
        }
        if next != origins { origins = next }
        // Un ordinateur du compte arrivé alors qu'il était déjà annoncé sur ce réseau.
        if hosts.hosts.contains(where: { $0.account != nil && seen[$0.id] == nil }) { noteNetwork(lastFound) }
    }

    // MARK: Sur le réseau ou par le relais

    /// Vu sur le réseau (Bonjour, même empreinte d'Admin) : la console et la
    /// session y passent d'abord.
    func isOnNetwork(_ host: Host) -> Bool { seen[host.id] != nil }

    /// Les annonces Bonjour du moment (la découverte de l'app) : l'adresse
    /// des ordinateurs du compte qui y sont, avec la même empreinte d'Admin.
    func noteNetwork(_ found: [Discovery.Found]) {
        guard !hosts.demo else { return }
        lastFound = found
        let mine = hosts.hosts.filter { $0.account != nil }
        var still: Set<UUID> = []
        for h in mine {
            guard let fp = h.consoleFingerprint,
                  let f = found.first(where: { $0.fingerprint.map { Fingerprint.same($0, fp) } ?? false }) else { continue }
            still.insert(h.id)
            // Bonjour le voit : c'est lui qui dit quand il part.
            reached.remove(h.id)
            guard seen[h.id] == nil, !resolving.contains(f.id) else { continue }
            resolving.insert(f.id)
            Task {
                let candidate = await Discovery.resolve(f)
                resolving.remove(f.id)
                if let candidate {
                    seen[h.id] = candidate
                    rememberLan(h, address: candidate.address, port: candidate.port)
                    sync()
                }
                // Vu sans pouvoir être résolu : ses adresses connues sont
                // essayées tout de suite (`HostStore.refresh`).
                if let host = hosts.host(h.id) { await hosts.refresh(host) }
            }
        }
        let gone = Set(seen.keys).subtracting(still).subtracting(reached)
        for id in gone { seen[id] = nil }
    }

    /// Un ordinateur du compte que Bonjour ne trouve pas, ou ne résout pas
    /// (docs/comptes.md, « Sur le réseau ou « Hors de chez vous » ») : ses
    /// adresses locales connues (la dernière où il a répondu, gardée ici,
    /// puis celles du relais) essayées avec l'empreinte d'Admin épinglée,
    /// 1,5 s au plus. Vrai s'il est sur le réseau (la première adresse qui
    /// répond devient la sienne). L'appelant lance en même temps la présence
    /// chez le relais (`HostStore.refresh`).
    func reachOnNetwork(_ host: Host) async -> Bool {
        guard !hosts.demo else { return false }
        if seen[host.id] != nil { return true }
        guard let c = computer(for: host), !reaching.contains(host.id) else { return false }
        let fp = c.adminFingerprint ?? host.consoleFingerprint
        let remembered = lan[Self.lanID(c)]
        guard fp != nil, remembered != nil || !c.adminLan.isEmpty else { return false }
        reaching.insert(host.id)
        defer { reaching.remove(host.id) }
        guard let found = await Accounts.reachOnNetwork(c, fingerprint: fp, remembered: remembered) else { return false }
        // Bonjour l'a trouvé entre-temps : son adresse reste.
        if seen[host.id] == nil {
            seen[host.id] = Candidate(name: c.name, address: found.host, port: found.port, expected: fp)
            reached.insert(host.id)
        }
        rememberLan(host, address: found.host, port: found.port)
        sync()
        return true
    }

    /// La console ne répond plus à l'adresse trouvée sans Bonjour : il
    /// redevient « pas vu », et le prochain sondage essaie de nouveau ses
    /// adresses connues en même temps que le relais. L'adresse gardée reste
    /// (le PC peut être éteint).
    func lostOnNetwork(_ host: Host) {
        guard reached.contains(host.id) else { return }
        reached.remove(host.id)
        seen[host.id] = nil
    }

    private static func lanID(_ c: AccountComputer) -> String { "\(c.relay)|\(c.station)" }

    /// Garde l'adresse où cet ordinateur du compte vient de répondre sur le réseau.
    private func rememberLan(_ host: Host, address: String, port: UInt16) {
        guard let c = computer(for: host) else { return }
        let url = Accounts.lanURL(host: address, port: port)
        guard lan[Self.lanID(c)] != url else { return }
        lan[Self.lanID(c)] = url
        // Seulement les ordinateurs des comptes connectés.
        let known = Set(accounts.flatMap { computers[$0.key] ?? [] }.map(Self.lanID))
        lan = lan.filter { known.contains($0.key) }
        defaults.set(lan, forKey: Self.lanKey)
    }

    /// La console d'un ordinateur du compte : sur le réseau s'il y est vu,
    /// sinon (ou `viaRelay`) par le relais ; nil sans empreinte d'Admin connue
    /// hors du réseau (jamais de premier contact par le relais).
    func console(for host: Host, viaRelay: Bool) -> ConsoleClient? {
        guard let c = computer(for: host), let account = account(c.account),
              let access = Accounts.access(account, station: c.station) else { return nil }
        let fp = c.adminFingerprint ?? host.consoleFingerprint
        if !viaRelay, let candidate = seen[host.id] {
            return ConsoleClient(access: access, host: candidate.address, port: candidate.port, fingerprint: fp, relay: nil)
        }
        guard Relay.mode != .off, let route = Accounts.route(c) else { return nil }
        return ConsoleClient(access: access, host: "", port: 0, fingerprint: fp, relay: route)
    }

    /// L'état d'un ordinateur du compte hors du réseau : « Hors de chez vous »
    /// s'il est connecté au relais (liste du compte) et que l'app connaît son
    /// empreinte d'Admin, sinon « Hors ligne ». Son info (système, écrans) est
    /// demandée par le relais quand l'app ne l'a pas encore.
    func awayStatus(_ host: Host, previous: HostStatus?) async -> HostStatus {
        Task { await refreshAll() }
        var info = previous?.info
        guard let c = computer(for: host), c.online, Relay.mode != .off, Accounts.route(c) != nil else {
            return HostStatus(online: false, info: info)
        }
        if info == nil, Date().timeIntervalSince(infoAsked[host.id] ?? .distantPast) > 120, let console = console(for: host, viaRelay: true) {
            infoAsked[host.id] = Date()
            do {
                info = try await console.info()
            } catch let ConsoleError.account(failure, message) {
                refused(host, failure: failure, message: message)
                return HostStatus(online: false, info: nil)
            } catch {
                KyberLog.app.notice("comptes : info de \(host.name, privacy: .public) par le relais (\(error.localizedDescription, privacy: .public))")
            }
        }
        return HostStatus(online: true, info: info, away: true)
    }

    /// Un refus du cœur pour un ordinateur du compte : la session de
    /// l'appareil fermée (le compte est oublié), ou l'ordinateur qui n'est
    /// plus au compte (il quitte l'accueil) ; le reste se dit à l'ouverture.
    /// `notify` faux : l'appelant montre déjà le texte (la carte de fin de « Regarder »).
    func refused(_ host: Host, failure: AccountFailure, message: String, notify: Bool = true) {
        guard let c = computer(for: host), let account = account(c.account) else { return }
        switch failure {
        case .signedOut:
            forget(account)
            if notify { onNotice?(ShareText.sentence(message)) }
        case .unknownComputer:
            computers[c.account]?.removeAll { $0.same(c) }
            forgetSettings(account: c.account, station: c.station)
            saveComputers()
            sync()
            if notify { onNotice?(ShareText.sentence(message)) }
        default:
            break
        }
    }

    /// La session d'un ordinateur du compte : le compte et la Station, le
    /// réseau d'abord s'il y est vu, sinon le relais.
    func session(for host: Host) -> SessionEngine.AccountSession? {
        guard host.account != nil, let c = computer(for: host), let account = account(c.account),
              let access = Accounts.access(account, station: c.station) else { return nil }
        return SessionEngine.AccountSession(access: access, relay: Relay.mode == .off ? nil : Accounts.route(c), onNetwork: isOnNetwork(host))
    }

    // MARK: Réglages synchronisés (docs/comptes.md, « Réglages synchronisés »)

    /// Les réglages du compte pour cet ordinateur sont lus et appliqués juste
    /// avant sa session (`beforeSession`).
    func syncsBeforeSession(_ host: Host) -> Bool {
        syncSettings && !hosts.demo && computer(for: host) != nil
    }

    /// Juste avant d'ouvrir une session sur un ordinateur du compte : ses
    /// réglages relus et appliqués, 1,5 s au plus ; sans réponse, la session
    /// part avec les réglages locaux (ce qui arrive plus tard s'applique
    /// quand même, pour la suivante).
    func beforeSession(_ host: Host) async {
        guard syncsBeforeSession(host), let c = computer(for: host), let account = account(c.account) else { return }
        let gate = OnceGate()
        await withCheckedContinuation { (done: CheckedContinuation<Void, Never>) in
            Task {
                await self.refreshSettings(account)
                if gate.take() { done.resume() }
            }
            Task {
                try? await Task.sleep(for: .milliseconds(1500))
                if gate.take() { done.resume() }
            }
        }
    }

    /// Lit les réglages du compte (après avoir renvoyé ce qui attendait) et
    /// applique ceux qui sont plus récents que ceux déjà appliqués. Un refus
    /// du relais garde les réglages locaux sans rien dire.
    private func refreshSettings(_ account: KyberAccount) async {
        guard syncSettings, !hosts.demo else { return }
        for station in (pending[account.key] ?? [:]).keys { await push(account, station: station) }
        let list: [SyncedSettings]
        do {
            list = try await Accounts.fetchSettings(account)
        } catch let e as AccountError where e.failure == .signedOut {
            guard self.account(account.key) != nil else { return }
            forget(account)
            onNotice?(AccountText.text(e))
            return
        } catch let e as AccountError where e.failure == .noAccounts {
            // Relais d'avant les réglages synchronisés : rien à dire.
            return
        } catch {
            KyberLog.app.notice("comptes : réglages synchronisés non relus (\(error.localizedDescription, privacy: .public))")
            return
        }
        guard syncSettings, self.account(account.key) != nil else { return }
        synced[account.key] = list
        // Un ordinateur qui n'est plus au compte : ses réglages gardés sont oubliés.
        let known = Set((computers[account.key] ?? []).map(\.station))
        applied[account.key] = applied[account.key]?.filter { known.contains($0.key) }
        pending[account.key] = pending[account.key]?.filter { known.contains($0.key) }
        for s in list where known.contains(s.station) && s.updatedAt > (applied[account.key]?[s.station] ?? .min) {
            // Un changement d'ici pas encore reçu : il part d'abord.
            guard pending[account.key]?[s.station] == nil else { continue }
            applied[account.key, default: [:]][s.station] = s.updatedAt
            apply(s.known, account: account.key, station: s.station)
        }
        saveSynced()
    }

    /// Les clés reçues écrites dans les réglages locaux des ordinateurs de
    /// l'accueil qui sont cette Station de ce compte ; jamais renvoyées (une
    /// valeur que cet appareil ne sait pas prendre reste au relais).
    private func apply(_ keys: SyncedKeys, account: String, station: String) {
        guard !keys.isEmpty else { return }
        for host in hosts.hosts {
            guard let c = computer(for: host), c.account == account, c.station == station else { continue }
            var h = host
            h.settings.applySynced(keys)
            guard h.settings != host.settings else { continue }
            KyberLog.app.notice("comptes : réglages de \(host.name, privacy: .public) reçus du compte")
            applyingSynced = true
            hosts.update(h)
            applyingSynced = false
        }
    }

    /// Un réglage synchronisé changé ici pour un ordinateur du compte
    /// (`HostStore.update`) : les clés changées partent au relais ; la
    /// première fois pour cet ordinateur, toutes.
    func settingsChanged(from old: Host, to new: Host) {
        guard syncSettings, !applyingSynced, !hosts.demo, let c = computer(for: new), let account = account(c.account) else { return }
        let changed = old.settings.syncedChanges(to: new.settings)
        guard !changed.isEmpty else { return }
        var keys = pending[account.key]?[c.station] ?? SyncedKeys()
        if synced[account.key]?.first(where: { $0.station == c.station }) == nil,
           let all = Accounts.allKeys(new.settings.syncedBase, immersive: new.settings.syncedImmersive, pen: new.settings.syncedPen,
                                     menu: new.settings.syncedMenu) {
            keys.merge(all)
        }
        keys.merge(changed)
        pending[account.key, default: [:]][c.station] = keys
        saveSynced()
        Task { await push(account, station: c.station) }
    }

    /// Envoie ce qui attend pour cet ordinateur, un envoi à la fois (un
    /// changement arrivé pendant l'envoi part juste après).
    private func push(_ account: KyberAccount, station: String) async {
        let id = account.key + "\u{1F}" + station
        guard !pushing.contains(id) else { return }
        pushing.insert(id)
        defer { pushing.remove(id) }
        while let keys = pending[account.key]?[station], !keys.isEmpty {
            let last = synced[account.key]?.first { $0.station == station }
            do {
                let fresh = try await Accounts.putSettings(account, station: station, last: last, keys: keys)
                guard self.account(account.key) != nil else { return }
                var list = synced[account.key] ?? []
                list.removeAll { $0.station == station }
                list.append(fresh)
                synced[account.key] = list
                applied[account.key, default: [:]][station] = fresh.updatedAt
                if pending[account.key]?[station] == keys { pending[account.key]?[station] = nil }
            } catch let e as AccountError {
                switch e.failure {
                case .signedOut:
                    guard self.account(account.key) != nil else { return }
                    forget(account)
                    onNotice?(AccountText.text(e))
                    return
                case .unknownComputer:
                    forgetSettings(account: account.key, station: station)
                case .unreachable:
                    // Relais muet : le changement reste, renvoyé au rafraîchissement suivant.
                    KyberLog.app.notice("comptes : réglages pas envoyés, relais muet")
                default:
                    // Relais sans réglages synchronisés, valeurs refusées : les réglages locaux restent.
                    pending[account.key]?[station] = nil
                    if e.failure != .noAccounts {
                        KyberLog.app.notice("comptes : réglages refusés par le relais (\(e.message, privacy: .public))")
                    }
                }
                saveSynced()
                return
            } catch {
                saveSynced()
                return
            }
        }
        saveSynced()
    }

    /// Les réglages gardés d'un ordinateur qui n'est plus au compte.
    private func forgetSettings(account: String, station: String) {
        synced[account]?.removeAll { $0.station == station }
        applied[account]?[station] = nil
        pending[account]?[station] = nil
        saveSynced()
    }

    // MARK: Regarder (docs/comptes.md, « Regarder, liens d'accès et groupes d'ordinateurs »)

    /// « Regarder » est proposé pour cet ordinateur (droit `view` de son compte).
    func canWatch(_ host: Host) -> Bool {
        if hosts.demo { return host.account != nil }
        return computer(for: host).map(Accounts.canWatch) ?? false
    }

    /// Le droit « Regarder » seul : la carte propose « Regarder » à la place de « Se connecter ».
    func watchOnly(_ host: Host) -> Bool {
        if hosts.demo { return false }
        return computer(for: host).map(Accounts.watchOnly) ?? false
    }

    /// « Regarder » : la personne entre en spectateur dans le partage de
    /// l'ordinateur, sur le réseau s'il y est vu, sinon par le relais du
    /// compte. Un refus du compte (session de l'appareil fermée, ordinateur
    /// qui n'est plus au compte) change l'accueil comme ailleurs ; son texte
    /// est rendu à l'appelant (la carte de fin).
    func watch(_ host: Host, quality: ShareQuality, screen: ShareScreen) async throws -> ShareFound {
        #if DEBUG
        if hosts.demo {
            try await Task.sleep(for: .milliseconds(800))
            let screens = [ShareWatchScreen(demoID: 1, label: "Écran 1 — 3840 × 2160"), ShareWatchScreen(demoID: 2, label: "Écran 2 — 2560 × 1440")]
            return ShareFound(demoComputer: host.name, host: host.name, role: .spectator, quality: quality, watch: ShareWatch(demoScreens: screens))
        }
        #endif
        guard let c = computer(for: host), let account = account(c.account),
              let access = Accounts.access(account, station: c.station) else {
            throw ShareJoinError.other("")
        }
        let fp = c.adminFingerprint ?? host.consoleFingerprint
        let lan = seen[host.id].map { ShareTarget(host: $0.address, port: $0.port, fingerprint: fp) }
            ?? (host.account == nil && !host.address.isEmpty ? ShareTarget(host: host.address, port: host.consolePort, fingerprint: fp) : nil)
        let route = Relay.mode == .off ? nil : Accounts.route(c)
        do {
            return try await Share.watch(access: access, lan: lan, route: route, quality: quality, screen: screen)
        } catch let ShareJoinError.account(e) {
            refused(host, failure: e.failure, message: e.message, notify: false)
            throw ShareJoinError.account(e)
        }
    }

    // MARK: Se connecter (iPhone, iPad, Mac)

    /// Le nom de cet appareil pour le relais (« iPad de Léa ») : montré sur
    /// la page de connexion et dans « Appareils connectés ».
    static var deviceName: String {
        ConsoleClient.thisDevice["name"] as? String ?? "KyberNow Link"
    }

    #if os(iOS) || os(macOS)
    /// « Connecter un compte » : la page du relais dans la
    /// fenêtre du système (passkeys et session du navigateur gardées) ; son
    /// retour échangé contre le compte (« Connexion au compte… »). « Annuler »
    /// dans la page, fenêtre fermée : rien. `relay` vide : share.kybernow.app.
    /// `switching` : « Changer de compte » (le relais ne reprend pas en
    /// silence la personne encore connectée dans le navigateur).
    func signIn(relay: String = "", switching: Bool = false) {
        guard !hosts.demo, !signingIn, let mine = turn.begin() else { return }
        let request: AccountSignIn
        do {
            request = try Accounts.signIn(relay: relay, device: Self.deviceName, switching: switching)
        } catch {
            turn.end(mine)
            onNotice?(AccountText.text(error))
            onSignIn?(false)
            return
        }
        let web = AccountWebSignIn()
        turn.opened(mine) { web.cancel() }
        web.start(request) { [weak self] callback in
            guard let self, turn.isCurrent(mine) else { return }
            guard let callback else {
                turn.end(mine)
                onSignIn?(false)
                return
            }
            finish(request, callback: callback, turn: mine)
        }
    }

    /// Le bouton principal sans compte (accueil, bouton du compte, accueil
    /// du premier lancement) : la connexion directe sur le dernier relais
    /// (« Se connecter à {relais} »), sinon sur share.kybernow.app.
    func signInMain() {
        signIn(relay: signInRelay)
    }

    #if os(iOS) || os(macOS)
    /// « Annuler », dans l'app : la fenêtre du système se ferme, ou l'échange
    /// final est abandonné. Une autre connexion peut partir tout de suite.
    func cancelSignIn() {
        guard turn.cancel() else { return }
        signingIn = false
        onSignIn?(false)
    }
    #endif

    /// Une connexion est en cours (fenêtre du système ouverte, ou retour en échange).
    var signInBusy: Bool { signingIn || turn.busy }

    /// « Changer de compte » (docs/link-ui.md, « Bouton du compte ») : se
    /// déconnecte du compte sans la confirmation de « Se déconnecter »
    /// (l'action dit déjà ce qu'elle fait), puis ouvre tout de suite la
    /// connexion sur le même relais, sans reprise silencieuse.
    func switchAccount(_ account: KyberAccount) {
        guard !hosts.demo, !signInBusy else { return }
        let relay = account.relay
        signOut(account)
        signIn(relay: relay, switching: true)
    }

    private func finish(_ request: AccountSignIn, callback: URL, turn mine: Int) {
        signingIn = true
        Task {
            do {
                let account = try await Accounts.finishSignIn(request, callback: callback.absoluteString)
                guard turn.end(mine) else {
                    // Annulée entre-temps : l'accès que le relais vient d'ouvrir est refermé.
                    try? await Accounts.signOut(account)
                    return
                }
                signingIn = false
                add(account)
                onSignIn?(true)
            } catch {
                guard turn.end(mine) else { return }
                signingIn = false
                if (error as? AccountError)?.failure != .cancelled { onNotice?(AccountText.text(error)) }
                onSignIn?(false)
            }
        }
    }
    #endif
}

/// Le premier des deux (réponse ou délai) passe, l'autre non.
@MainActor
private final class OnceGate {
    private var done = false

    func take() -> Bool {
        defer { done = true }
        return !done
    }
}

// MARK: - Réglages synchronisés d'un ordinateur

extension ImmersiveChoice {
    /// La valeur du compte (`immersive`) : `fullscreen`, `always`, `never`.
    var syncedKey: String {
        switch self {
        case .fullScreen: return "fullscreen"
        case .always: return "always"
        case .never: return "never"
        }
    }

    init?(syncedKey: String) {
        guard let c = Self.allCases.first(where: { $0.syncedKey == syncedKey }) else { return nil }
        self = c
    }
}

extension ConnectionSettings {
    /// Les réglages de session tels que le cœur les lit (`settings` de
    /// `kn_session_start`), pour les réglages synchronisés.
    var syncedBase: SessionEngine.Settings {
        SessionEngine.Settings(profile: profile?.rawValue, codec: codec, yuv444: yuv444, mbps: bitrateMbps,
                               reliable: transport == .reliable, hdr: hdr, adaptive: adaptive, encoderMax: encoderMax)
    }

    /// Le mode immersif à synchroniser : sur Mac seulement (l'Apple TV,
    /// l'iPhone et l'iPad ne l'envoient ni ne le touchent).
    var syncedImmersive: String? {
        #if os(macOS)
        return immersive.syncedKey
        #else
        return nil
        #endif
    }

    /// « Menu de session » à synchroniser : sur Mac seulement (le bouton
    /// flottant n'existe ni sur l'Apple TV, ni sur l'iPhone, ni sur l'iPad).
    var syncedMenu: String? {
        #if os(macOS)
        return menu.rawValue
        #else
        return nil
        #endif
    }

    /// « Stylet : Pression / Souris » à synchroniser : Mac, iPhone et iPad
    /// (l'Apple TV n'a pas de stylet : elle ne l'envoie ni ne le touche).
    var syncedPen: PenMode? {
        #if os(tvOS)
        return nil
        #else
        return pen
        #endif
    }

    /// Les clés changées de `self` à `new` (apps/core/README.md, « Réglages
    /// synchronisés », 4) : un profil → `profile` ; « Personnalisé » → le
    /// profil nul, le format, le 4:4:4 et le débit ; le format, le 4:4:4 ou
    /// le débit d'un réglage personnalisé → la clé et le profil nul ; le HDR ;
    /// le mode immersif et le menu de session (Mac) ; le stylet (sauf Apple TV).
    func syncedChanges(to new: ConnectionSettings) -> SyncedKeys {
        var k = SyncedKeys()
        if new.profile != profile {
            if let p = new.profile {
                k.profile = .some(p.rawValue)
            } else {
                k.profile = .some(nil)
                (k.codec, k.yuv444, k.mbps) = (new.codec, new.yuv444, new.bitrateMbps)
            }
        } else if new.profile == nil {
            if new.codec != codec { k.codec = new.codec }
            if new.yuv444 != yuv444 { k.yuv444 = new.yuv444 }
            if new.bitrateMbps != bitrateMbps { k.mbps = new.bitrateMbps }
            if k.codec != nil || k.yuv444 != nil || k.mbps != nil { k.profile = .some(nil) }
        }
        if new.hdr != hdr { k.hdr = new.hdr }
        #if os(macOS)
        if new.immersive != immersive { k.immersive = new.immersive.syncedKey }
        if new.menu != menu { k.menu = new.menu.rawValue }
        #endif
        #if !os(tvOS)
        if new.pen != pen { k.pen = new.pen.rawValue }
        #endif
        return k
    }

    /// Les clés reçues du compte, ramenées à ce que cet appareil décode (le
    /// cœur, `Accounts.apply`) : un profil prend ses réglages sur cet
    /// appareil (et son transport), sinon le format, le 4:4:4 et le débit ;
    /// le HDR ; le mode immersif et le menu de session sur Mac ; le stylet
    /// (sauf Apple TV).
    mutating func applySynced(_ keys: SyncedKeys) {
        // Auto vient du test de chaque appareil : sans test ici, les réglages de l'image restent.
        let untestedAuto = keys.profile == Profile.auto.rawValue && auto == nil
        if !untestedAuto, keys.profile != nil || keys.codec != nil || keys.yuv444 != nil || keys.mbps != nil || keys.hdr != nil,
           let r = Accounts.apply(keys, to: syncedBase) {
            if let p = r.profile.flatMap(Profile.init(rawValue:)) {
                if keys.profile != nil || profile != p { apply(p) }
            } else {
                profile = nil
            }
            codec = r.codec
            yuv444 = r.yuv444
            bitrateMbps = CoreValues.clampManual(r.mbps, codec: r.codec)
            hdr = r.hdr
        }
        #if os(macOS)
        if let i = keys.immersive.flatMap(ImmersiveChoice.init(syncedKey:)) { immersive = i }
        if let m = keys.menu.flatMap(SessionMenuChoice.init(rawValue:)) { menu = m }
        #endif
        #if !os(tvOS)
        if let p = keys.pen.flatMap(PenMode.init(rawValue:)) { pen = p }
        #endif
    }
}

extension HostStore {
    /// La session d'un ordinateur d'un compte (`SessionEngine.Params.account`) ; nil pour les autres.
    func sessionAccount(for host: Host) -> SessionEngine.AccountSession? {
        host.account == nil ? nil : accounts?.session(for: host)
    }

    /// « Regarder » dans le menu de l'ordinateur (ou sur sa carte, avec `watchOnly`).
    func canWatch(_ host: Host) -> Bool { accounts?.canWatch(host) ?? false }

    /// Le droit « Regarder » seul : « Regarder » à la place de « Se connecter » sur la carte.
    func watchOnly(_ host: Host) -> Bool { accounts?.watchOnly(host) ?? false }
}

// MARK: - Fenêtre du système (iPhone, iPad, Mac)

#if os(iOS) || os(macOS)
/// La page de connexion du relais dans `ASWebAuthenticationSession` : schéma
/// de retour `kybernow`, session du navigateur gardée (passkeys, « rester
/// connecté »). Le retour arrive ici, pas par `onOpenURL`.
final class AccountWebSignIn: NSObject, ASWebAuthenticationPresentationContextProviding {
    private var session: ASWebAuthenticationSession?

    /// `done` reçoit le retour, ou nil (« Annuler », fenêtre fermée, échec).
    @MainActor
    func start(_ request: AccountSignIn, done: @escaping @MainActor (URL?) -> Void) {
        let session = ASWebAuthenticationSession(url: request.url, callbackURLScheme: request.callbackScheme) { url, error in
            Task { @MainActor in done(error == nil ? url : nil) }
        }
        session.prefersEphemeralWebBrowserSession = false
        session.presentationContextProvider = self
        self.session = session
        if !session.start() { done(nil) }
    }

    @MainActor func cancel() { session?.cancel() }

    func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
        MainActor.assumeIsolated { Self.anchor() }
    }

    @MainActor
    private static func anchor() -> ASPresentationAnchor {
        #if os(macOS)
        return NSApp.keyWindow ?? NSApp.windows.first { $0.isVisible } ?? ASPresentationAnchor()
        #else
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        return scenes.flatMap(\.windows).first { $0.isKeyWindow } ?? scenes.first?.windows.first ?? ASPresentationAnchor()
        #endif
    }
}
#endif

// MARK: - Un autre relais

/// « Ajouter un compte » : le relais d'abord. `share.kybernow.app` proposé ;
/// « Un autre relais… » ouvre un champ **vérifié pendant la frappe**
/// (docs/relais-prive-et-sso.md, 1) : 450 ms après la dernière touche, le
/// cœur joint le relais (`Accounts.probe`, hors du fil principal) ; sous le
/// champ, « Vérification… », puis le texte du cœur. « Continuer » n'est actif
/// que pour un relais joint qui a les comptes ; seule la dernière adresse
/// tapée compte (une réponse d'avant est ignorée).
@MainActor
final class AccountRelayModel: ObservableObject {
    /// Ce que dit la vérification, sous le champ.
    enum Check: Equatable {
        /// Rien de tapé.
        case idle
        /// « Vérification… ».
        case checking
        /// Le relais joint : `status`, et `help` pour un relais sans comptes.
        case reached(RelayProbe)
        /// Le refus du cœur (« Le relais ne répond pas. », « Ce n'est pas un
        /// relais KyberNow. », « Adresse du relais illisible. »).
        case refused(String)
    }

    @Published var text = ""
    @Published private(set) var check: Check = .idle
    /// La vérification en cours (attente des 450 ms comprise).
    private var task: Task<Void, Never>?
    /// Chaque frappe en change : une réponse d'une adresse d'avant est ignorée.
    private var generation = 0
    /// Entrée tapée pendant la vérification : la suite, dès le relais joint avec les comptes.
    private var onReady: ((RelayProbe) -> Void)?

    /// Le relais joint, avec les comptes : la connexion peut suivre.
    var probe: RelayProbe? {
        if case let .reached(p) = check, p.accounts { return p }
        return nil
    }

    var canContinue: Bool { probe != nil }

    /// Le texte sous le champ : « Vérification… », l'état du relais, ou le refus ; nil sans rien de tapé.
    var line: String? {
        switch check {
        case .idle: return nil
        case .checking: return Accounts.probeCheckingText
        case let .reached(p): return p.status
        case let .refused(text): return text
        }
    }

    /// L'aide d'un relais joint sans comptes (« Ce relais n'a pas de comptes KyberNow. … »).
    var help: String? {
        if case let .reached(p) = check { return p.help }
        return nil
    }

    /// Un refus, ou un relais sans comptes : le texte se montre en avertissement.
    var isWarning: Bool {
        switch check {
        case .refused: return true
        case let .reached(p): return !p.accounts
        default: return false
        }
    }

    // MARK: Demander l'accès (relais privé, docs/relais-prive-et-sso.md, 3)

    /// La dernière réponse du relais à « Demander l'accès » : son texte se montre sous le bouton.
    @Published private(set) var access: AccessRequest?
    /// Le refus du cœur pendant la demande (relais muet…), à la place du texte.
    @Published private(set) var accessError: String?
    /// La demande part, ou est relue toutes les 5 s : le bouton se cache.
    @Published private(set) var accessBusy = false
    private var accessTask: Task<Void, Never>?
    /// Le moment de la demande : relue 10 minutes au plus.
    private var accessSince: Date?
    private static let accessEvery: Duration = .seconds(5)
    private static let accessFor: TimeInterval = 600

    /// Un relais joint sans comptes, à appareils approuvés : « Demander l'accès » sous l'aide.
    var approvalOnly: Bool {
        if case let .reached(p) = check { return !p.accounts && p.approval }
        return false
    }

    /// Le bouton se montre : rien n'est en cours, et l'accès n'est ni accordé ni refusé.
    var canRequestAccess: Bool {
        approvalOnly && !accessBusy && (access == nil || access?.status == .pending)
    }

    /// Ce qui se montre sous le bouton : le texte du cœur (attente, accordé,
    /// refusé), ou le refus de la demande.
    var accessLine: String? {
        guard approvalOnly else { return nil }
        return accessError ?? access?.text
    }

    /// « Demander l'accès » : la demande, hors du fil principal, puis relue
    /// toutes les 5 s pendant 10 minutes au plus, tant que l'écran est là.
    func requestAccess() {
        guard case let .reached(p) = check, !p.accounts, p.approval, !accessBusy else { return }
        stopAccess()
        accessError = nil
        accessBusy = true
        let current = generation
        accessTask = Task { [weak self] in
            let first: AccessRequest
            do {
                first = try await Accounts.requestAccess(p.relay)
            } catch {
                guard let self, !Task.isCancelled, self.generation == current else { return }
                self.accessError = AccountText.text(error)
                self.accessBusy = false
                return
            }
            guard let self, !Task.isCancelled, self.generation == current else { return }
            self.access = first
            self.accessSince = Date()
            await self.pollAccess(generation: current)
        }
    }

    /// L'écran revient : la relecture reprend si la demande attend encore et a moins de 10 minutes.
    func resumeAccess() {
        guard !accessBusy, approvalOnly, access?.status == .pending, let since = accessSince,
              Date().timeIntervalSince(since) < Self.accessFor else { return }
        accessBusy = true
        let current = generation
        accessTask = Task { [weak self] in await self?.pollAccess(generation: current) }
    }

    /// L'écran s'en va : plus de relecture (la réponse gardée reste).
    func stopAccess() {
        accessTask?.cancel()
        accessTask = nil
        accessBusy = false
    }

    /// Relit la demande toutes les 5 s, jusqu'à « Accès accordé. », au
    /// refus, aux 10 minutes, ou à l'écran quitté. Un relais muet un moment
    /// le dit sans arrêter ; un autre refus du cœur arrête.
    private func pollAccess(generation current: Int) async {
        defer {
            if generation == current, !Task.isCancelled { accessBusy = false }
        }
        while let request = access, request.status == .pending, !Task.isCancelled {
            guard let since = accessSince, Date().timeIntervalSince(since) < Self.accessFor else { return }
            try? await Task.sleep(for: Self.accessEvery)
            guard !Task.isCancelled, generation == current else { return }
            do {
                let next = try await Accounts.accessStatus(request)
                guard !Task.isCancelled, generation == current else { return }
                access = next
                accessError = nil
            } catch let e as AccountError where e.failure == .unreachable {
                guard !Task.isCancelled, generation == current else { return }
                accessError = AccountText.text(e)
            } catch {
                guard !Task.isCancelled, generation == current else { return }
                accessError = AccountText.text(error)
                return
            }
        }
    }

    /// Une autre adresse : la demande d'avant est oubliée.
    private func forgetAccess() {
        stopAccess()
        access = nil
        accessError = nil
        accessSince = nil
    }

    /// À chaque frappe : « Vérification… », puis le relais joint 450 ms après la dernière touche.
    func changed() {
        task?.cancel()
        generation += 1
        onReady = nil
        forgetAccess()
        let typed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !typed.isEmpty else {
            check = .idle
            return
        }
        check = .checking
        let current = generation
        task = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(450))
            guard !Task.isCancelled else { return }
            let result: Check
            do {
                result = .reached(try await Accounts.probe(typed))
            } catch {
                result = .refused(AccountText.text(error))
            }
            guard let self, !Task.isCancelled, self.generation == current else { return }
            self.check = result
            let ready = self.onReady
            self.onReady = nil
            if let ready, let probe = self.probe { ready(probe) }
        }
    }

    /// Entrée dans le champ : la suite tout de suite si le relais est joint
    /// avec les comptes, ou dès la fin de la vérification en cours.
    func submit(_ go: @escaping (RelayProbe) -> Void) {
        if let probe {
            go(probe)
        } else if check == .checking {
            onReady = go
        }
    }

    #if DEBUG
    /// Vitrine : ce que dit la vérification, et la demande d'accès.
    func pose(_ typed: String, _ c: Check, _ a: AccessRequest? = nil) { (text, check, access) = (typed, c, a) }
    #endif

    /// « Annuler », ou le relais choisi : le champ vidé, la vérification arrêtée.
    func reset() {
        task?.cancel()
        generation += 1
        onReady = nil
        forgetAccess()
        text = ""
        check = .idle
    }
}

// MARK: - Le code (Apple TV)

/// L'écran du code : un code et son QR code, une demande toutes les
/// `interval` secondes jusqu'à l'approbation sur le téléphone ; échu, un
/// nouveau code s'affiche de lui-même ; refusé, « Nouveau code ». `run()` vit
/// le temps de l'écran (`.task`) : quitter l'écran l'annule.
@MainActor
final class AccountCodeModel: ObservableObject {
    enum State: Equatable {
        case loading
        case showing(AccountTVCode)
        /// « Connexion refusée sur le téléphone. » (texte du cœur), et « Nouveau code ».
        case denied(String)
        /// Le relais refuse (sans comptes, muet, adresse illisible) : son texte.
        case failed(String)
    }

    @Published private(set) var state: State = .loading
    @Published private(set) var minutesLeft = 10
    /// Change à chaque « Nouveau code » : l'écran relance `run()`.
    @Published private(set) var attempt = 0
    /// Le relais du code ; vide : share.kybernow.app.
    @Published private(set) var relay: String
    let accounts: AccountStore
    /// Appelé une fois, le compte connecté.
    var onDone: (() -> Void)?

    init(accounts: AccountStore, relay: String = "") {
        self.accounts = accounts
        self.relay = relay
    }

    #if DEBUG
    /// Vitrine et démonstration : le code affiché, ou refusé sur le téléphone.
    func demo(denied: Bool = false) {
        minutesLeft = 9
        state = denied ? .denied("") : .showing(AccountTVCode(demo: "KQ7M-4XPA"))
    }
    #endif

    /// Le relais à montrer : « Relais : {relais} ».
    var relayLabel: String {
        if case let .showing(code) = state, !code.urlLabel.isEmpty {
            return code.urlLabel.split(separator: "/").first.map(String.init) ?? code.urlLabel
        }
        return relay.isEmpty ? Accounts.defaultRelay : relay.split(separator: "#").first.map(String.init) ?? relay
    }

    /// « Nouveau code », ou un autre relais choisi.
    func restart(relay: String? = nil) {
        if let relay { self.relay = relay }
        state = .loading
        attempt += 1
    }

    func run() async {
        while !Task.isCancelled {
            let code: AccountTVCode
            do {
                code = try await Accounts.tvCode(relay: relay, device: AccountStore.deviceName)
            } catch {
                guard !Task.isCancelled else { return }
                state = .failed(AccountText.text(error))
                return
            }
            guard !Task.isCancelled else { return }
            state = .showing(code)
            minutesLeft = max(1, code.minutesLeft)
            // Les demandes, jusqu'à l'échéance ; échu : un nouveau code, de lui-même.
            guard await poll(code) == true else { return }
        }
    }

    /// Demande toutes les `interval` secondes : nil (fini : connecté, refusé,
    /// écran quitté), `true` pour un nouveau code (échu).
    private func poll(_ code: AccountTVCode) async -> Bool? {
        var wait = code.interval
        while !Task.isCancelled {
            try? await Task.sleep(for: .seconds(wait))
            guard !Task.isCancelled else { return nil }
            wait = code.interval
            minutesLeft = code.minutesLeft
            if minutesLeft == 0 { return true }
            do {
                if let account = try await Accounts.tvPoll(code) {
                    guard !Task.isCancelled else {
                        // Page quittée entre-temps : l'accès que le relais vient d'ouvrir est refermé.
                        Task { try? await Accounts.signOut(account) }
                        return nil
                    }
                    accounts.add(account)
                    onDone?()
                    return nil
                }
            } catch let e as AccountError {
                guard !Task.isCancelled else { return nil }
                switch e.failure {
                case .expired: return true
                case .denied:
                    state = .denied(AccountText.text(e))
                    return nil
                case .tooMany: wait = max(30, code.interval)
                case .unreachable: break
                default:
                    state = .failed(AccountText.text(e))
                    return nil
                }
            } catch {
                return nil
            }
        }
        return nil
    }
}
