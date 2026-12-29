// Consoles PlayStation à l'accueil de l'iPhone et de l'iPad (textes :
// docs/link-ui.md, « Consoles PlayStation ») : la console en scène (état,
// nom, modèle, jeu en cours, bouton principal, puce du compte, puce « HDR »,
// puce « Auto » / « Personnalisé », engrenage), sa carte dans la rangée des
// ordinateurs, et la carte « Sur le réseau » d'une console pas encore
// associée. Même composition que l'ordinateur en scène (HomeView) ; le
// modèle est celui du Mac (`PlayStationStore`, PlayStation.swift).

import KyberKit
import SwiftUI

// MARK: - Dans la rangée

#if DEBUG
/// Démonstration (simulateur) : `-consoleIndex N` met la console N en scène
/// (avec `-demo YES -demoPlayStation YES`), `-screen consoleSettings` ouvre
/// ses réglages (`-consoleSection picture|controls`).
enum ConsoleDemo {
    @MainActor
    static func apply(_ app: AppModel) {
        let d = UserDefaults.standard
        guard d.bool(forKey: "demoPlayStation") else { return }
        let list = app.playstation.consoles
        if d.object(forKey: "consoleIndex") != nil, list.indices.contains(d.integer(forKey: "consoleIndex")) {
            app.selected = list[d.integer(forKey: "consoleIndex")].id
        }
        if d.string(forKey: "screen") == "consoleSettings", let c = list.first(where: { $0.id == app.selected }) ?? list.first {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { app.openConsoleSettings(c) }
        }
    }
}
#endif
