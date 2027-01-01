#if DEBUG
// La vitrine des réglages de l'Apple TV : les pages de l'app, avec les valeurs
// des maquettes (docs/refonte-0.90/cristal/suite.js). Debug seulement, jamais livrée.

import KyberKit
import SwiftUI

struct TVVitrineSettings: View {
    enum Page { case computer(ComputerDesk, TVSettingsWords?), app(TVAppDesk) }
    let page: Page
    let place: TVSettingsPlace

    var body: some View {
        Group {
            switch page {
            case let .computer(d, test): TVComputerPage(desk: d, own: TVOwn(), place: place, test: test) {}
            case let .app(d): TVAppPage(desk: d, place: place, send: {}, finish: {}) {}
            }
        }
        .environment(\.rgStill, true)
    }

    private static var fr: Bool { LanguageChoice.effective == "fr" }

    @MainActor static func scene(_ full: String, _ data: VitrineData) -> TVVitrineSettings? {
        guard full.hasPrefix("tvset."), !full.hasPrefix("tvset.tel.") else { return nil }
        var parts = full.split(separator: ".").dropFirst().map(String.init)
        let place = TVSettingsPlace()
        func at(_ level: Int, _ section: String, _ setting: String = "", _ pinned: String) {
            (place.level, place.section, place.setting, place.pinned, place.focused) = (level, section, setting, pinned, pinned)
        }
        if parts[0] == "journal" {
            let steps: [String: (TVJournal, String)] = ["dans": (.inside, "voir"), "prep": (.preparing, "annuler"), "envoi": (.uploading, "annuler"), "qr": (.code(url: "https://share.kybernow.app/journal#exemple", minutes: 59), "fini"), "ouvert": (.opened, "fini"),
                                                        "expire": (.expired, "nouveau"), "relais": (.unreachable, "encore"), "vieux": (.oldRelay, "fini"), "trop": (.tooMany, "fini")]
            guard parts.count > 1, let (j, first) = steps[parts[1]] else { return nil }
            at(2, "appareil", "journal", first)
            var d = app()
            d.journal = j
            return .init(page: .app(d), place: place)
        }
        if TVAppSection(rawValue: parts[0]) != nil {
            let d = app(), rows = d.rows(TVAppSection(rawValue: parts[0])!)
            pin(parts, rows, at)
            return .init(page: .app(d), place: place)
        }
        guard var k = VitrineReglages.pose("image", data)?.desk else { return nil }
        k.device = .tv
        (k.here, k.hereInline) = (tvs("thisTv"), tvs("thisTv2"))
        (k.screen, k.link) = (.init(width: 3840, height: 2160, hz: 60), .cable)
        k.refused["av1"] = tvs("thisTvCantDecodeAv1")
        (k.chosenDevice, k.cameraShown) = ("tv", true)
        var test: TVSettingsWords?
        switch parts[0] {
        case "sansdroit":
            k.lock = .untrusted
            parts = ["veille"] + parts.dropFirst().map { _ in "retour" }
        case "eteint":
            (k.alive, k.lock) = (false, .offline)
            let state = parts.count > 1 ? parts[1] : ""
            if let s = ComputerDesk.Wake(rawValue: state) { k.waking = (s, k.wakers.last?.name) }
            parts = ["veille"] + parts.dropFirst().map { _ in "reveiller" }
        case "image" where parts.count > 1 && ["sansagrandir", "test", "choisi"].contains(parts[1]):
            if parts[1] == "sansagrandir" { k.demoUpscale = (false, 40); parts = ["image", "agrandir"] }
            else if parts[1] == "choisi" { k.settings.hdr = false; k.byHandNow { $0.yuv444 = true }; parts = ["image", "couleurs"]; place.told = rg("saved") }
            else if parts.last == "fin" {
                k.settings.autoResult = #"{"at":1798000000,"network":"maison","codec":"pyrowave","yuv444":false,"width":3840,"height":2160,"refresh":60,"mbps":600,"mode_mbps":600,"reliable":false}"#
                k.settings.apply(.auto); parts = ["image", "profil"]; place.told = tvs("chosenByTheTestJust")
            } else {
                test = .init(title: tvs("testRunning"), text: rg("test.etapes.1"), note: "2 / 5")
                at(2, "image", "profil", "o0")
                return .init(page: .computer(k, test), place: place)
            }
        case "commandes": k.settings.mouse = .desktop
        case "invites", "pret": k.share = RgJSON(["share": ["open": true, "guests": [["id": "a", "name": "Sam", "role": "player"]]]])
        default: break
        }
        guard let section = RgSection(rawValue: parts[0]) else { return nil }
        if parts.last == "plus" { parts = ["image", "debit", "choix"]; place.dial = 70 }
        pin(parts, k.tvRows(section, own: TVOwn()), at)
        return .init(page: .computer(k, test), place: place)
    }

    /// Le niveau et l'élément visé que dit le nom de l'écran.
    @MainActor private static func pin(_ p: [String], _ rows: [TVSetting], _ at: (Int, String, String, String) -> Void) {
        guard p.count > 1 else { return at(0, "", "", p[0]) }
        guard p.count > 2 else { return at(1, p[0], "", p[1]) }
        var first = "o0"
        switch rows.first(where: { $0.id == p[1] })?.kind { case let .choice(_, now?)?: first = "o\(now)"; case .dial?: first = "reg"; default: break }
        at(2, p[0], p[1], first)
    }

    private static func app() -> TVAppDesk {
        var d = TVAppDesk()
        d.accounts = [("Camille", fr ? "camille@exemple.org" : "camille@example.org", .spectre), (fr ? "Studio Méridien" : "Studio Meridien", fr ? "camille@meridien.exemple" : "camille@meridien.example", .glacier)]
        d.facts = [(tvs("faits.rows.0.0"), fr ? "3840 × 2160 à 60 Hz, HDR" : "3840 × 2160 at 60 Hz, HDR"), (tvs("faits.rows.1.0"), "HEVC, H.264, PyroWave"), (tvs("faits.rows.2.0"), fr ? "décodé" : "decoded"),
                   (tvs("faits.rows.3.0"), (fr ? "Ampli du salon" : "Living room amp") + " · 5.1"), (tvs("faits.rows.4.0"), "12 ms")]
        d.version = "0.90"
        d.rows = { s in
            let of: [TVAppSection: [String]] = [.comptes: ["icloud"], .general: ["langue", "sons", "accueil"], .appareil: ["hdrcal", "manettes", "journal"], .raccourcis: ["rappel"], .apropos: ["versionapp", "canalapp", "licences"]]
            return (of[s] ?? []).map { id in
                let name = Ecran.known("settings", "tv.setting.\(id).label") ?? rg("setting.\(id).label", ["version": "0.90"])
                let help = TVWords.spoken(Ecran.known("settings", "tv.setting.\(id).help") ?? rg("setting.\(id).help", ["lemoi": tvs("thisTv2")]))
                func pick(_ o: [String], _ now: Int) -> TVSetting { TVSetting(id: id, name: name, help: help, value: o[now], kind: .choice(o.map { .init(name: $0, help: help, extra: nil) }, now)) }
                switch id {
                case "icloud", "sons", "rappel": return TVSetting(id: id, name: name, help: help, value: rg("yes"), kind: .toggle(true))
                case "langue": return pick(["Français", "English"], fr ? 0 : 1)
                case "canalapp": return pick([rg("value.canalapp.0"), rg("value.canalapp.1")], 0)
                default: return TVSetting(id: id, name: name, help: help, value: tvs("button.\(id)"), kind: .button)
                }
            }
        }
        return d
    }
}

private extension ComputerDesk {
    mutating func byHandNow(_ change: (inout ConnectionSettings) -> Void) {
        if let p = settings.profile { (settings.profileBase, settings.profile) = (p, nil) }
        change(&settings)
    }
}
#endif
