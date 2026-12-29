// Où l'app range ce qui est à elle. Une app d'essai (identifiant terminé par
// « .essai », apps/macos/scripts/essai.sh) vit à côté de celle de tous les
// jours : son propre trousseau, son propre dossier, ni iCloud, ni mises à
// jour, ni ouverture à la connexion. Elle ne lit ni n'écrit rien de l'autre.

import Foundation

public enum AppSpace {
    /// Une app d'essai, jamais livrée.
    public static let isTrial = Bundle.main.bundleIdentifier?.hasSuffix(".essai") == true
    /// La racine des services du trousseau.
    /// Une app d'essai a la sienne, d'après son identifiant : deux apps
    /// signées autrement ne se partagent jamais un élément (le système
    /// demanderait le mot de passe du trousseau).
    public static let service = isTrial ? Bundle.main.bundleIdentifier ?? "fr.leslignesclaires.kybernow.essai" : "fr.leslignesclaires.kybernow"
    /// Le nom d'un essai (« 0.90 essai 1 »), écrit dans son Info.plist par
    /// apps/ios/scripts/sideload.sh ; nil dans une version livrée.
    public static let trialName = (Bundle.main.object(forInfoDictionaryKey: "KyberNowTrial") as? String).flatMap { $0.isEmpty ? nil : $0 }
    /// La version à montrer : celle de l'essai, sinon celle de l'app.
    /// Les Stations et le cœur reçoivent toujours le vrai numéro.
    public static var shownVersion: String { trialName ?? Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "—" }
    /// Le dossier dans Application Support.
    public static let folder = isTrial ? service : "KyberNow"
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
