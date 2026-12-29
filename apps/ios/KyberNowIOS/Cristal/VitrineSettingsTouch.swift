#if DEBUG
// La vitrine des réglages au téléphone (maquettes : scène « phoneset ») : les
// pages de l'app avec les valeurs communes. Debug seulement, jamais livrée.

import KyberKit
import SwiftUI

struct TouchVitrineSettings {
    var pose: VitrineReglages.Pose
    /// nil : la liste des rubriques.
    var section: String?
    var test: AutoTestFacts?
    var picture: CGImage?

    /// Où la maquette est défilée (`defile` de ses relevés) ; ailleurs, en haut.
    private static let places: [String: CGFloat] = [
        "apps.2": 500, "apps.bas": 1059, "apps.cache": 402, "apps.toutes": 703, "commandes.2": 500, "commandes.bas": 565, "commandes.manette": 63, "connexion.bas": 249,
        "ecrans.bas": 401, "image.2": 600, "image.3": 1200, "image.30": 2174, "image.4": 1800, "image.5": 2350, "image.agrandi": 2388, "image.agrandir": 1596,
        "image.bas": 2627, "image.cable": 227, "image.debit": 765, "image.etire": 2388, "image.exces": 1293, "image.faible": 765, "image.fiable": 1179, "image.fiable.2": 1769,
        "image.limite": 1232, "image.net": 787, "image.pyrowave": 569, "image.relais": 1227, "image.relais.2": 1209, "image.standard": 991, "image.sur": 1476, "invites.accepte.bas": 78,
        "pret.2": 500, "pret.bas": 563, "veille.bas": 158,
    ]

    @MainActor static func scene(_ full: String, _ d: VitrineData) -> TouchVitrineSettings? {
        var id = String(full.dropFirst("phoneset.".count))
        if id == "liste" || id == "liste.bas" {
            guard var p = VitrineReglages.pose("image", d, phone: true) else { return nil }
            p.scroll = .by(id == "liste" ? 0 : 9999)
            return .init(pose: p, section: nil)
        }
        if id.hasPrefix("test"), id != "test.applique" {
            guard let p = VitrineReglages.pose("image", d, phone: true) else { return nil }
            return .init(pose: p, section: "image", test: VitrineReglages.testFacts(id, d, phone: true), picture: d.picture("main"))
        }
        let place = places[id]
        if ["image.4", "image.5"].contains(id) { id = "image" }
        if id == "pret.2" { id = "pret" }
        guard var p = VitrineReglages.pose(id, d, phone: true) else { return nil }
        p.scroll = .by(place ?? 0)
        return .init(pose: p, section: id.hasPrefix("recherche") ? nil : p.section.rawValue)
    }
}

struct TouchVitrineSettingsView: View {
    let s: TouchVitrineSettings
    let size: CGSize
    let insets: EdgeInsets

    var body: some View {
        let k = s.pose.desk
        let groups = [(0, k.here, RgSection.device), (1, k.name, RgSection.computer)].map { i, t, l in
            RgNavGroup(id: i, title: t, computer: i == 1, items: l.map { .init(id: $0.rawValue, title: k.t("section.\($0.rawValue).title"), icon: $0.icon, locked: k.lock($0) != nil) })
        }
        ZStack {
            SettingsFrame(groups: groups, notes: [0: rg("vautMoi"), 1: rg("vautPc")], home: k.name, section: .constant(s.section), first: "image", admin: {}, query: .constant(s.pose.query),
                          hits: k.search(s.pose.query), aim: { _ in }, close: {}, size: size, insets: insets, scrolled: s.pose.scroll) {
                SettingsComputerHead(desk: k) {}
            } page: { _ in RgComputerPage(desk: k, section: s.pose.section) }
            if let t = s.test { AutoTestView(facts: t, here: rg("thisPhoneInline"), picture: s.picture) { _ in } }
        }
        .environment(\.rgStill, true)
        .knTheme(k.tint)
    }
}
#endif
