// Les réglages d'une console PlayStation, à la télé (docs/link-ui.md, « Consoles
// PlayStation ») : le même cadre que ceux d'un ordinateur. Une liste à gauche ; à
// droite, ce que l'on reçoit et ce que change le choix visé.

import KyberKit
import SwiftUI

struct TVConsoleSettings: View {
    let consoleID: UUID
    /// Ouverts pendant une partie : « Retour » y ramène.
    var close: (() -> Void)?
    @EnvironmentObject private var store: PlayStationStore
    @EnvironmentObject private var app: AppModel
    @State private var place = TVSettingsPlace()
    @State private var removing = false

    private enum Part: String, CaseIterable {
        case picture, pad, console
        var title: String { switch self { case .picture: gm("settings.picture"); case .pad: gm("settings.controller"); case .console: gm("settings.console") } }
        var icon: KN.Icon { switch self { case .picture: .ecran; case .pad: .pad; case .console: .reglages } }
    }

    var body: some View {
        if let c = store.console(consoleID) {
            TVSettingsFrame(place: place, title: { title($0, c) }, alive: nil,
                            groups: [.init(id: 0, title: nil, items: Part.allCases.map { TVSetting(id: $0.rawValue, name: $0.title, help: about($0, c), icon: $0.icon) })],
                            settings: { rows(Part(rawValue: $0) ?? .picture, c) }, words: { words($0, c) }, close: leave) { preview($0, c) } extra: { _ in EmptyView() }
                .knTheme(.rubis, alwaysDark: true)
                .tvAsk(!removing ? nil : TVQuestion(id: "remove", title: PSTVText.removeQuestion(c.name), action: StationText.removeConfirm, cancel: StationText.cancel) { yes in
                    removing = false
                    guard yes else { return }
                    store.remove(c)
                    app.selected = app.store.ordered.first?.id ?? store.consoles.first?.id
                    leave()
                })
        } else { Color.clear.onAppear(perform: leave) }
    }

    private func leave() { if let close { close() } else { app.screen = .home } }

    private func title(_ p: TVSettingsPlace, _ c: PlayStationConsole) -> (String, String) {
        guard let s = Part(rawValue: p.section), p.level > 0 else { return ("\(c.model) · \(store.status(c).text)", c.name) }
        return p.level == 1 ? (c.name, s.title) : (s.title, rows(s, c).first { $0.id == p.setting }?.name ?? "")
    }

    private func about(_ p: Part, _ c: PlayStationConsole) -> String {
        switch p {
        case .picture: gm("settings.theConsoleSends1080pAt")
        case .pad: PSTVText.controllerHelp
        case .console: paired(c).isEmpty ? gm("common.kybernowFoundItAtHome") : PSText.pairedWith(paired(c))
        }
    }

    private func words(_ a: TVAim, _ c: PlayStationConsole) -> TVSettingsWords {
        guard let s = Part(rawValue: a.section) else { return .none }
        guard a.level > 0, let r = rows(s, c).first(where: { $0.id == a.setting }) else { return .init(title: s.title, text: about(s, c)) }
        if a.level == 2, case let .choice(o, now) = r.kind, let i = a.option, let one = o[safe: i] { return .init(title: one.name, text: one.help, note: i == now ? tvs("rightNow") : "") }
        return .init(title: r.name, text: r.help, note: r.note)
    }

    private func paired(_ c: PlayStationConsole) -> [String] { store.pairedAccounts(c).map(store.name) }

    // MARK: Les réglages

    private func rows(_ p: Part, _ c: PlayStationConsole) -> [TVSetting] {
        let s = store.settings(c), ps4 = c.model == "PS4"
        func edit(_ change: (inout PSSettings) -> Void) { var v = store.settings(c); change(&v); store.setSettings(v, for: c) }
        func pick(_ id: String, _ name: String, _ o: [(String, String)], _ now: Int?, off: Bool = false, help: String? = nil, _ set: @escaping (Int) -> Void) -> TVSetting {
            TVSetting(id: id, name: name, help: help ?? now.flatMap { o[safe: $0]?.1 } ?? "", value: now.flatMap { o[safe: $0]?.0 } ?? "", kind: .choice(o.map { .init(name: $0.0, help: $0.1) }, now), off: off, choose: set)
        }
        func flip(_ id: String, _ name: String, _ help: String, _ on: Bool, _ set: @escaping (Bool) -> Void) -> TVSetting {
            TVSetting(id: id, name: name, help: help, value: rg(on ? "yes" : "no"), kind: .toggle(on)) { set($0 == 1) }
        }
        func percent(_ id: String, _ name: String, _ help: String, _ now: Int, _ step: Int, _ set: @escaping (Int) -> Void) -> TVSetting {
            TVSetting(id: id, name: name, help: help, value: PSText.percent(now), kind: .dial(TVDial(steps: Array(stride(from: 0, through: 100, by: step)), now: now, words: PSText.percent, part: { Double($0) / 100 })), choose: set)
        }
        switch p {
        case .picture:
            let sizes = PSSettings.resolutions, codecs = PSSettings.codecs, range = PSSettings.bitrateRange, auto = PSSettings.autoBitrate(s.resolution) / 1000, rate = s.bitrateKbps.map { $0 / 1000 } ?? auto
            var steps = [2, 3, 4, 5, 6, 8, 10, 12, 15, 20, 25, 30, 40, 50, 60, 80, 100].filter(range.contains)
            if !steps.contains(rate) { steps = (steps + [rate]).sorted() }
            var dial = TVDial(steps: steps, now: rate, unit: "Mbit/s", words: { "\($0)" }, part: { max(0, log(Double(max(range.lowerBound, $0)) / Double(range.lowerBound)) / log(Double(range.upperBound) / Double(range.lowerBound))) })
            if s.bitrateKbps != nil { dial.again = (gm("settings.auto") + " · " + gm("settings.mbitS", ["x": "\(auto)"]), { edit { $0.bitrateKbps = nil } }) }
            var r = [
                pick("definition", gm("settings.resolution"), sizes.map { (PSSettings.resolutionLabel($0), gm($0 == "auto" ? "settings.theHighestTheConsoleAccepts" : "settings.lessDetailButLessBitrate")) }, sizes.firstIndex(of: s.resolution)) { i in edit { $0.resolution = sizes[i] } },
                pick("cadence", gm("settings.framesPerSecond"), [60, 30].map { (gm("settings.fps", ["x": "\($0)"]), "") }, s.fps == 30 ? 1 : 0) { i in edit { $0.fps = i == 0 ? 60 : 30 } },
                TVSetting(id: "debit", name: gm("settings.bitrate"), help: gm(s.bitrateKbps == nil ? "settings.followsTheResolution" : "settings.setByHand"),
                          value: s.bitrateKbps == nil ? gm("settings.auto") : gm("settings.mbitS", ["x": "\(rate)"]), kind: .dial(dial)) { v in edit { $0.bitrateKbps = v * 1000 } },
                pick("format", gm("settings.videoFormat"), codecs.map { ($0 == "h264" ? "H.264" : $0 == "h265" ? "H.265" : gm("settings.auto"), gm($0 == "h264" ? "settings.noHdr" : $0 == "h265" ? "settings.sharperThanH264At" : "settings.h265IfThisDevice")) },
                     codecs.firstIndex(of: ps4 ? "h264" : s.codec), off: ps4, help: ps4 ? gm("settings.thePs4OnlySendsH") : nil) { i in edit { $0.codec = codecs[i] } },
            ]
            if c.hasHDR, PlayStationSession.screenIsHDR { r.append(flip("hdr", gm("common.hdr"), "", c.hdr) { store.setHDR($0, for: c) }) }
            if Upscaling.available {
                let tv = TVDisplay.native
                r.append(flip("agrandir", gm("settings.upscaleThePictureToThe"), s.upscaleHeld ?? gm("settings.from19201080ToThis", ["x": LinkFormat.dims(tv.width, tv.height)]), s.upscales) { v in edit { $0.upscale = v } })
                if s.upscales { r.append(percent("nettete", gm("settings.sharpness"), gm("settings.appliesRightAway"), s.sharpness, 5) { v in edit { $0.sharpness = v } }) }
            }
            r.append(flip("garder", rg("setting.garder.label"), String(localized: "Elle sert de fond à cette console sur l’accueil, et reste sur cet appareil."), store.keepsPicture(c.id)) { store.setKeepsPicture($0, for: c) })
            return r
        case .pad:
            return [percent("vibrations", gm("settings.rumble"), PSTVText.controllerHelp, s.rumble, 10) { v in edit { $0.rumble = v } },
                    percent("gachettes", gm("settings.adaptiveTriggers"), String(localized: "Pour la DualSense."), s.triggers, 10) { v in edit { $0.triggers = v } }]
        case .console:
            // Pendant une partie, rien de ce qui la quitterait.
            guard close == nil else { return [TVSetting(id: "comptes", name: gm("settings.pairedAccounts"), help: about(.console, c), value: paired(c).joined(separator: ", "), kind: .fact)] }
            var r: [TVSetting] = []
            func button(_ id: String, _ name: String, _ help: String, _ act: @escaping () -> Void) -> TVSetting { TVSetting(id: id, name: name, help: help, kind: .button, choose: { _ in act() }) }
            if paired(c).isEmpty || !store.unpairedAccounts(hostID: c.hostID).isEmpty {
                r.append(button("associer", paired(c).isEmpty ? gm("pairing.pair2") : gm("settings.pairWithAnotherAccount"), about(.console, c)) { leave(); app.consoles.start(PairTarget(console: c, live: store.live(c))) })
            }
            r.append(button("envoyer", gm("accounts.sendToADevice"), gm("accounts.accountsAndPairedConsolesTravel")) { leave(); app.consoles.openAccounts(.send) })
            r.append(button("comptes", gm("common.accountsAndConsoles"), about(.console, c)) { leave(); app.consoles.openAccounts() })
            r.append(button("retirer", gm("settings.removeThisConsole"), gm("settings.youCanPairItAgain")) { removing = true })
            return r
        }
    }

    // MARK: La fiche

    @ViewBuilder private func preview(_ a: TVAim, _ c: PlayStationConsole) -> some View {
        let s = store.settings(c), rate = (s.bitrateKbps ?? PSSettings.autoBitrate(s.resolution)) / 1000
        switch Part(rawValue: a.section) ?? .picture {
        case .picture:
            TVFacts(title: c.name, rows: [
                (gm("settings.resolution"), a.setting == "definition" && a.level == 2 ? a.option.flatMap { PSSettings.resolutions[safe: $0] }.map(PSSettings.resolutionLabel) ?? "" : PSSettings.resolutionLabel(s.resolution)),
                (gm("settings.framesPerSecond"), gm("settings.fps", ["x": "\(a.setting == "cadence" && a.level == 2 ? (a.option == 1 ? 30 : 60) : s.fps)"])),
                (gm("settings.bitrate"), gm("settings.mbitS", ["x": "\(a.setting == "debit" && a.level == 2 ? a.option ?? rate : rate)"])),
                (gm("settings.videoFormat"), c.model == "PS4" || s.codec == "h264" ? "H.264" : "H.265"),
            ])
        case .pad: TVFacts(title: gm("settings.controller"), rows: [(gm("settings.rumble"), PSText.percent(a.setting == "vibrations" && a.level == 2 ? a.option ?? s.rumble : s.rumble)), (gm("settings.adaptiveTriggers"), PSText.percent(a.setting == "gachettes" && a.level == 2 ? a.option ?? s.triggers : s.triggers))])
        case .console: TVFacts(title: c.name, rows: [(gm("settings.console"), c.model), (gm("settings.pairedAccounts"), paired(c).isEmpty ? gm("settings.none") : paired(c).joined(separator: ", "))])
        }
    }
}

/// Textes des consoles propres à l'Apple TV (link-ui, « Consoles PlayStation ») ; les autres sont ceux de toutes les apps.
enum PSTVText {
    static var controllerHelp: String { String(localized: "Pour la DualSense. Sur l'Apple TV, les vibrations HD deviennent des vibrations simples.") }
    static func removeQuestion(_ name: String) -> String { String(localized: "Retirer \(name) de cet appareil ?") }
}
