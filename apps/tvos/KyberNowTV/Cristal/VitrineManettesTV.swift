#if DEBUG
// La vitrine des manettes, du réglage du HDR et du test Auto, avec les valeurs
// des maquettes (docs/refonte-0.90/cristal/jeux.js). Debug seulement, jamais livrée.

import KyberKit
import SwiftUI

enum TVVitrinePads {
    private static var fr: Bool { LanguageChoice.effective == "fr" }

    @MainActor static func scene(_ full: String, _ d: VitrineData) -> AnyView? {
        guard full.hasPrefix("manettes.") else { return nil }
        let id = String(full.dropFirst("manettes.".count))
        if id.hasPrefix("h") { return calibration(id).map { AnyView($0.knTheme(.spectre, alwaysDark: true)) } }
        if id.hasPrefix("auto") { return AnyView(auto(id, d.name("main")).knTheme(.spectre, alwaysDark: true)) }
        let usb = Ecran.games("controllers.usb")
        var pads = [TVPadFacts(id: 1, name: fr ? "DualSense de Camille" : "Camille’s DualSense", link: usb, battery: 82, player: 1),
                    TVPadFacts(id: 2, name: fr ? "Manette Xbox" : "Xbox controller", xbox: true, battery: 47, player: 2, buttons: TVPadFacts.common)]
        var live: [UInt32: TVPadLive] = [1: .init(tilt: .zero), 2: .init()]
        switch id {
        case "liste", "xbox", "essai": break
        case "quatre":
            pads += [TVPadFacts(id: 3, name: fr ? "DualSense de Léo" : "Léo’s DualSense", battery: 100, player: 3),
                     TVPadFacts(id: 4, name: fr ? "Manette 8BitDo" : "8BitDo controller", xbox: true, battery: 64, rumbles: false, player: 4),
                     TVPadFacts(id: 5, name: Ecran.games("controllers.switchProController"), xbox: true, player: 0)]
        case "usee": live[1]?.left = CGPoint(x: 0.13, y: 0.05)
        case "aucune": pads = []
        default: return nil
        }
        return AnyView(TVPadsPage(pads: pads, motion: TVPadsMotion(live), tilts: id != "xbox", chosen: id == "xbox" ? 2 : 1, trying: id == "essai", off: id == "usee" ? 14 : nil, hdr: {}, pick: { _ in }, start: {}, buzz: {}, close: {})
            .knTheme(.spectre, alwaysDark: true))
    }

    @MainActor private static func calibration(_ id: String) -> (some View)? {
        guard id == "hf" || ["h1", "h2", "h3", "h4"].contains(id) else { return TVCalibration<HDRPatternView>?.none }
        let model = HDRCalibrationModel(screen: .init())
        var v = model.values
        (v.max, v.fullFrame, v.min, v.sdrWhite) = id == "hf" ? (1590, 360, 0.046, 190) : (610, 160, 0.43, 190)
        for _ in 1 ..< (Int(id.dropFirst()) ?? 1) { model.next() }
        return TVCalibration(step: model.step, values: v, done: id == "hf", turn: { _ in }, next: {}, back: {}, again: {}, automatic: {}, close: {}) { HDRPatternView(model: model) }
    }

    @MainActor private static func auto(_ id: String, _ name: String) -> some View {
        func g(_ k: String) -> String { Ecran.games("autoTest." + k, ["n": name, "debit": "60"]) }
        let done = fr ? ["Câble", "1,2 ms · gigue 0,1 ms", "940 Mbit/s", "HEVC 4K : 120 i/s", "HEVC : 400 Mbit/s"] : ["Cable", "1.2 ms · jitter 0.1 ms", "940 Mbit/s", "HEVC 4K: 120 fps", "HEVC: 400 Mbit/s"]
        func step(_ i: Int, _ s: AutoTestStep.State) -> AutoTestStep { AutoTestStep(key: "\(i)", title: g("\(i)"), state: s) }
        let show: TVAutoTest.Show, before = (0 ..< 5).map { i in step(i, i == 2 || i == 4 ? .skipped(g("saute.\(i)")) : .done(done[i])) }
        switch id {
        case "auto": show = .running((0 ..< 5).map { step($0, $0 < 1 ? .done(done[$0]) : $0 == 1 ? .running : .waiting) })
        case "autos":
            show = .done([("codec", g("r.0"), "HEVC", g("doesntOfferPyrowave")), ("mode", g("r.1"), fr ? "3840 × 2160 à 60 Hz" : "3840 × 2160 at 60 Hz", g("matchesThisTv")),
                          ("bitrate", g("r.2"), "60 Mbit/s", g("basedOnTheConnectionNot")), ("transport", g("r.3"), fr ? "Rapide" : "Fast", g("steadyNetwork"))]
                .map { AutoTestChoice(key: $0.0, title: $0.1, value: $0.2, reason: $0.3) })
        default: show = .failed(g("theTestCouldntReach"))
        }
        return TVAutoTest(show: show, before: before, apply: {}, again: {}, cancel: {})
    }
}
#endif
