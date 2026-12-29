// Essai de mise à jour (run.sh), jamais livré : le script pose ce fichier dans
// une copie de chaque version. L'ancienne écrit des données comme une vraie
// personne les laisserait, la nouvelle les relit ; les deux disent ce qu'elles
// trouvent, puis s'arrêtent avant d'afficher ou de chercher quoi que ce soit.
// Adresses 192.0.2.x : réservées à la documentation, elles ne mènent nulle part.

import KyberKit
import SwiftUI
import UIKit

@MainActor
enum UpgradeCheck {
    static func run() {
        let env = ProcessInfo.processInfo.environment
        guard let what = env["KYBERNOW_MAJ"], let out = env["KYBERNOW_MAJ_SORTIE"] else { return }
        Core.install()
        if what == "ecris" { write(); settled() }
        let facts = read()
        let data = try! JSONSerialization.data(withJSONObject: facts, options: [.prettyPrinted, .sortedKeys])
        try! data.write(to: URL(fileURLWithPath: out))
        exit(0)
    }

    private static let accountKey = "accounts"
    private static let accountJSON = #"{"relay":"192.0.2.20:9443","token":"jeton-essai","account":{"id":"acc_essai","name":"Camille","email":"camille@example.org"},"device":{"id":"dev_essai","name":"iPhone"}}"#

    private static func write() {
        let store = HostStore()
        var a = Host(name: "PC du bureau", address: "192.0.2.10", consolePort: 31877, username: "essai")
        a.consoleFingerprint = String(repeating: "AB:", count: 31) + "AB"
        a.settings.apply(.bureau)
        a.settings.hdr = true
        a.settings.microphone = true
        a.settings.screenPad = true
        a.lastSession = Date(timeIntervalSince1970: 1_790_000_000)
        store.add(a, password: "mot de passe d'essai é")
        var b = Host(name: "Mac de l'atelier", address: "192.0.2.11", consolePort: 41234, username: "atelier")
        b.settings.profile = nil
        b.settings.bitrateMbps = 87
        b.settings.keepLastImage = true
        b.settings.commandAsControl = false
        store.add(b, password: "deuxieme")

        let size = CGSize(width: 320, height: 180)
        let picture = UIGraphicsImageRenderer(size: size).image { c in UIColor.purple.setFill(); c.fill(CGRect(origin: .zero, size: size)) }
        HostImagery().saveLast(picture.cgImage!, for: a)

        let p = Preferences.shared
        #if os(tvOS)
        (p.menuBack, p.padMouseSpeed, p.rumble, p.menuCombo) = (false, .fast, false, true)
        #else
        (p.directTouch, p.pointerSpeed, p.rumble, p.menuCombo) = (true, 1.75, false, false)
        #endif

        // Le compte, comme `AccountStore` le garde, sans le connecter.
        let account = KyberAccount(json: accountJSON)!
        AccountKeychain.set(accountJSON, for: account.key)
        UserDefaults.standard.set([account.key], forKey: accountKey)

        // Une console associée à un compte PlayStation, comme `PlayStationStore` les garde.
        let who = PSNAccount(name: "camille-psn")
        var ps = PlayStationConsole(name: "PS5 du salon", hostID: "00D9D1AABBCC", model: "PS5", address: "192.0.2.30", target: "ps5_v1")
        (ps.account, ps.hdr) = (who.id, false)
        UserDefaults.standard.set(try! JSONEncoder().encode([ps]), forKey: "playstationConsoles")
        UserDefaults.standard.set(try! JSONEncoder().encode([who]), forKey: "playstationAccounts")
        Keychain.set("identifiant-psn", account: "playstation.account.\(who.id.uuidString)")
        Keychain.set(#"{"target":"ps5_v1","essai":true}"#, account: "playstation.\(ps.id.uuidString).\(who.id.uuidString)")
        UserDefaults.standard.synchronize()
    }

    /// Le système écrit les préférences un peu plus tard : remplacer l'app avant
    /// perdrait les dernières, ce que personne ne fait à la main en une seconde.
    private static func settled() {
        let file = URL(fileURLWithPath: NSHomeDirectory()).appendingPathComponent("Library/Preferences/\(Bundle.main.bundleIdentifier ?? "").plist")
        for _ in 0 ..< 60 {
            let kept = NSDictionary(contentsOf: file)
            if kept?["playstationAccounts"] != nil, kept?["menuCombo"] != nil { return }
            Thread.sleep(forTimeInterval: 0.5)
        }
    }

    private static func read() -> [String: Any] {
        let store = HostStore(), images = HostImagery(), p = Preferences.shared, accounts = AccountStore(hosts: store), play = PlayStationStore(demo: false)
        #if os(tvOS)
        let own: [String: Any] = ["retourOuvre": p.menuBack, "vitesse": p.padMouseSpeed.rawValue]
        #else
        let own: [String: Any] = ["toucherDirect": p.directTouch, "vitesse": p.pointerSpeed]
        #endif
        return [
            "ordinateurs": store.hosts.sorted { $0.name < $1.name }.map { h -> [String: Any] in
                ["id": h.id.uuidString, "nom": h.name, "adresse": h.address, "port": Int(h.consolePort), "compte": h.username, "empreinte": h.consoleFingerprint ?? "",
                 "motDePasse": store.password(for: h) ?? "PERDU", "derniere": Int(h.lastSession?.timeIntervalSince1970 ?? 0), "image": images.pictures[h.id].map { Int($0.image.size.width * $0.image.scale) } ?? 0,
                 "profil": h.settings.profile?.rawValue ?? "personnalisé", "debit": h.settings.bitrateMbps, "codec": h.settings.codec.rawValue, "hdr": h.settings.hdr, "micro": h.settings.microphone,
                 "manette": h.settings.screenPad, "cmd": h.settings.commandAsControl, "444": h.settings.yuv444, "garderImage": h.settings.keepLastImage]
            },
            "comptes": accounts.accounts.map { ["cle": $0.key, "nom": $0.name, "email": $0.email, "relais": $0.relay] },
            "consoles": play.consoles.map { c -> [String: Any] in
                ["id": c.hostID, "nom": c.name, "modele": c.model, "adresse": c.address, "hdr": c.hdr, "compte": play.accounts.first { $0.id == c.account }?.name ?? "PERDU",
                 "associee": c.account.flatMap { Keychain.get(account: "playstation.\(c.id.uuidString).\($0.uuidString)") } ?? "PERDU"]
            },
            "app": own.merging(["vibrations": p.rumble, "combinaison": p.menuCombo]) { $1 },
        ]
    }
}
