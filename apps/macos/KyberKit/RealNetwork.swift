// Une démonstration (`-demo YES`) et la vitrine n'ouvrent aucune connexion : ni
// recherche, ni ordinateur, ni relais, ni compte, ni console. Un clic d'essai
// enverrait sinon une vraie demande à un vrai ordinateur (arrivé le 29/12/2026).
// Le verrou est ici, dans les appels communs aux apps Mac, iPhone, iPad et Apple
// TV ; `apps/macos/tests/demo-network` échoue si l'un d'eux l'oublie.

import Foundation

public enum RealNetwork {
    #if DEBUG
    /// La Station d'essai déclarée (`KN_ESSAI_STATION=hôte:port`) : la seule qu'une
    /// démonstration peut joindre.
    public static let trial = ProcessInfo.processInfo.environment["KN_ESSAI_STATION"]?.split(separator: ":").first.map(String.init)
    /// Tout le réseau. Faux en démonstration.
    public static var allowed: Bool {
        !UserDefaults.standard.bool(forKey: "demo") && ProcessInfo.processInfo.environment["KYBERNOW_VITRINE"] == nil && ProcessInfo.processInfo.environment["KYBERNOW_VITRINE_LISTE"] == nil
            && ProcessInfo.processInfo.environment["KYBERNOW_VITRINE_SUITE"] == nil
    }
    #else
    static let trial: String? = nil
    public static let allowed = true
    #endif

    /// Cet ordinateur-là.
    public static func reaches(_ host: String) -> Bool { allowed || host == trial }

    /// Un nom qui ne mène nulle part (RFC 6761) : il ne sort pas de cet appareil.
    static let nowhere = "demonstration.invalid"
    /// Ce que dit un appel refusé ; jamais montré par une app livrée.
    static let refusal = "Démonstration : aucune connexion."
}
