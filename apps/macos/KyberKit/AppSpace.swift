// Où l'app range ce qui est à elle. Une app d'essai (identifiant terminé par
// « .essai », apps/macos/scripts/essai.sh) vit à côté de celle de tous les
// jours : son propre trousseau, son propre dossier, ni iCloud, ni mises à
// jour, ni ouverture à la connexion. Elle ne lit ni n'écrit rien de l'autre.

import Foundation

public enum AppSpace {
    /// Une app d'essai, jamais livrée.
    public static let isTrial = Bundle.main.bundleIdentifier?.hasSuffix(".essai") == true
    /// La racine des services du trousseau.
    public static let service = isTrial ? "fr.leslignesclaires.kybernow.essai" : "fr.leslignesclaires.kybernow"
    /// Le dossier dans Application Support.
    public static let folder = isTrial ? "KyberNow essai" : "KyberNow"
}

#if DEBUG
extension AppSpace {
    /// Les préférences de la démonstration (`-demo YES`) ; la vitrine a les siennes, vidées à chaque lancement.
    public static let demoSuite: String = {
        let env = ProcessInfo.processInfo.environment
        guard env["KYBERNOW_VITRINE"] != nil || env["KYBERNOW_VITRINE_LISTE"] != nil else { return "fr.leslignesclaires.kybernow.demo" }
        let name = "fr.leslignesclaires.kybernow.vitrine.\(env["KYBERNOW_VITRINE_LANGUE"] ?? "liste")"
        UserDefaults.standard.removePersistentDomain(forName: name)
        return name
    }()
}
#else
extension AppSpace {
    public static let demoSuite = "fr.leslignesclaires.kybernow.demo"
}
#endif
